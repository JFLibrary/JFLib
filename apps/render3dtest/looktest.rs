// looktest -- (GAME2 wave 2b) the picture of style 1 (lib/render3d look.rs, hdr.rs; docs/RENDER3D.md "Das Bild von Stil 1")
// against references of its own on the CPU:
//   ao         GTAO against ambient occlusion ray-traced on the CPU (cosine-weighted rays, the same fade over the radius) in
//              a corner, a box on a plane and a row of columns: the means of 16 x 16 cells within stated bounds, at full
//              and at half resolution; an open floor keeps its light
//   soft       the soft shadow's penumbra against a Monte-Carlo sun disc on the CPU: the profile across a wall's shadow edge
//              at two heights (the penumbra widens with the blocker's distance), its 10-90 width
//   cascades   a shadow edge receding over the cascades' borders: its middle and width row by row, without a jump where a
//              cascade gives way to the next (with the band) and with one without it (the test can tell)
//   bloom      the light's sum kept (with bloom against without), nothing changed below the threshold (bit for bit), the
//              light spread around bright spots
//   grading    a table of the identity changes no pixel; a known table against the same lookup on the CPU over the image
//              without it, and against its function
//   exposure   the histogram's mean against the same bins on the CPU over the scene's image, the goal, the first frame at
//              once, then the approach frame by frame against the CPU's steps
//   detail     a detail albedo's strength on plates at distances against 1 + strength (2 a - 1) w(d) with w the fade; a detail
//              normal changes near plates only
//   sky        the sky light on a ball: up the sky, down the ground, the side half of each and the glow towards the sun
//   look       a scene with the features turned off again is the old picture byte for byte; look.wgsl's terrain with
//              triplanar projection changes steep slopes only; Voll against Basis; what the API refuses
// Bounds and the numbers they held are in docs/RENDER3D.md.  render3dtest --look-shots DIR draws the test street for the user,
// --bench-look measures the features' cost.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use gpu::*;
use render3d::{Ao, AutoExposure, Bloom, Camera, Detail, Instance, Lut, Material, MaterialDesc, MaterialId, MeshId, Renderer, RendererDesc, Scene, Shadows,
               SkyLight, SoftShadows, Sun, TextureData, TextureRef, Tonemap, Transform};

use crate::common::*;
use crate::cpu;
use crate::tests::{T, on_levels, out, shot};

type V = [f64; 3];

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn mul(a: V, k: f64) -> V {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn norm(a: V) -> V {
    let l = cpu::sqrt(dot(a, a));
    if l > 0.0 { mul(a, 1.0 / l) } else { a }
}

/// (the settings are #[non_exhaustive]: made with new, changed field by field)
fn ao_with(radius: f32, falloff: f32, half: bool) -> Ao {
    let mut a = Ao::new(radius);
    a.falloff = falloff;
    a.half = half;
    a
}

fn soft_with(sun_angle: f32, taps: u32, search: u32, max_texels: f32, blend: f32) -> SoftShadows {
    let mut s = SoftShadows::new(sun_angle);
    s.taps = taps;
    s.search = search;
    s.max_texels = max_texels;
    s.blend = blend;
    s
}

fn bloom_with(threshold: f32, knee: f32, strength: f32, radius: f32, levels: u32) -> Bloom {
    let mut b = Bloom::new(strength);
    b.threshold = threshold;
    b.knee = knee;
    b.radius = radius;
    b.levels = levels;
    b
}

fn auto_with(key: f32, min: f32, max: f32, speed_up: f32, speed_down: f32) -> AutoExposure {
    let mut a = AutoExposure::new(key);
    a.min = min;
    a.max = max;
    a.speed_up = speed_up;
    a.speed_down = speed_down;
    a
}

// ---------------------------------------------------------------- a scene of convex blocks, for the GPU and for rays

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Box,
    /// k sides about y (common::prism)
    Prism(u32),
}

/// a block: its centre and half sizes (a prism: radius in x and z, half its height in y), its colour
#[derive(Clone, Copy)]
struct Block {
    shape: Shape,
    c: V,
    h: V,
    color: [f32; 3],
}

impl Block {
    fn new(shape: Shape, c: V, h: V) -> Block {
        Block { shape, c, h, color: [1.0; 3] }
    }

    /// its faces as half-spaces n . p <= d
    fn planes(&self) -> Vec<(V, f64)> {
        let mut out = Vec::new();
        let (c, h) = (self.c, self.h);
        out.push(([0.0, 1.0, 0.0], c[1] + h[1]));
        out.push(([0.0, -1.0, 0.0], -(c[1] - h[1])));
        match self.shape {
            Shape::Box => {
                out.push(([1.0, 0.0, 0.0], c[0] + h[0]));
                out.push(([-1.0, 0.0, 0.0], -(c[0] - h[0])));
                out.push(([0.0, 0.0, 1.0], c[2] + h[2]));
                out.push(([0.0, 0.0, -1.0], -(c[2] - h[2])));
            }
            Shape::Prism(k) => {
                // the side between corners i and i + 1 (angles from +z towards +x): its normal at the middle angle, at
                // r cos(pi / k) from the axis
                let (_, ck) = cpu::sincos(core::f64::consts::PI / k as f64);
                for i in 0..k {
                    let (s, co) = cpu::sincos((i as f64 + 0.5) / k as f64 * core::f64::consts::TAU);
                    let n = [s, 0.0, co];
                    out.push((n, dot(n, c) + h[0] * ck));
                }
            }
        }
        out
    }
}

/// the blocks with their faces ready for rays
struct Rays {
    blocks: Vec<Vec<(V, f64)>>,
}

impl Rays {
    fn new(b: &[Block]) -> Rays {
        Rays { blocks: b.iter().map(|x| x.planes()).collect() }
    }

    /// the nearest entry along o + t d with tmin < t < tmax: (t, the face's normal, block, face)
    fn hit(&self, o: V, d: V, tmin: f64, tmax: f64) -> Option<(f64, V, usize, usize)> {
        let mut best: Option<(f64, V, usize, usize)> = None;
        for (bi, planes) in self.blocks.iter().enumerate() {
            let (mut t0, mut t1, mut face) = (f64::NEG_INFINITY, f64::INFINITY, usize::MAX);
            let mut miss = false;
            for (fi, (n, dd)) in planes.iter().enumerate() {
                let den = dot(*n, d);
                let dist = dd - dot(*n, o);
                if den.abs() < 1e-15 {
                    if dist < 0.0 {
                        miss = true;
                        break;
                    }
                    continue;
                }
                let t = dist / den;
                if den < 0.0 {
                    if t > t0 {
                        t0 = t;
                        face = fi;
                    }
                } else if t < t1 {
                    t1 = t;
                }
            }
            if miss || t0 > t1 || face == usize::MAX || t0 <= tmin || t0 >= tmax {
                continue;
            }
            if best.is_none_or(|b| t0 < b.0) {
                best = Some((t0, planes[face].0, bi, face));
            }
        }
        best
    }

    /// some entry along o + t d with tmin < t < tmax (a shadow ray)
    fn blocked(&self, o: V, d: V, tmin: f64, tmax: f64) -> bool {
        self.hit(o, d, tmin, tmax).is_some()
    }
}

/// the ray through the centre of pixel (x, y) of a perspective camera
fn pixel_ray(cam: &Camera, w: u32, h: u32, x: f64, y: f64) -> V {
    let r = cross(cam.forward, cam.up);
    let ty = {
        let (s, c) = cpu::sincos(cam.fov_y * 0.5);
        s / c
    };
    let nx = (x + 0.5) / w as f64 * 2.0 - 1.0;
    let ny = 1.0 - (y + 0.5) / h as f64 * 2.0;
    norm(add(add(cam.forward, mul(r, nx * ty * cam.aspect)), mul(cam.up, ny * ty)))
}

/// the meshes of the blocks (a cube, prisms of their sides) and their instances in a scene; materials per colour
fn blocks_in(r: &mut Renderer, s: &mut Scene, b: &[Block]) -> Result<Vec<MaterialId>> {
    let cube = r.add_mesh(&cube().data())?;
    let mut prisms: Vec<(u32, MeshId)> = Vec::new();
    let mut mats = Vec::new();
    for x in b {
        let mesh = match x.shape {
            Shape::Box => cube,
            Shape::Prism(k) => match prisms.iter().find(|p| p.0 == k) {
                Some(p) => p.1,
                None => {
                    let m = r.add_mesh(&prism(k, 1.0).data())?;
                    prisms.push((k, m));
                    m
                }
            },
        };
        let mat = r.add_material(&Material::color(x.color[0], x.color[1], x.color[2]))?;
        mats.push(mat);
        let t = Transform { pos: x.c, rot: [0.0, 0.0, 0.0, 1.0], scale: [x.h[0] as f32, x.h[1] as f32, x.h[2] as f32] };
        s.add(Instance { mesh, material: mat, transform: t })?;
    }
    Ok(mats)
}

/// RGBA rows as a PNG (img_png takes B, G, R, x)
pub fn png(rgba: &[u8], w: u32, h: u32) -> Vec<u8> {
    let mut bgrx = Vec::with_capacity(rgba.len());
    for p in rgba.chunks_exact(4) {
        bgrx.extend_from_slice(&[p[2], p[1], p[0], 255]);
    }
    img_png::encode(&bgrx, w as usize, h as usize, w as usize * 4, false)
}

/// the floats of a read-back Rgba32Float image
pub(crate) fn floats(px: &[u8]) -> Vec<f32> {
    px.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

/// a scene lit by a uniform ambient light of 1 alone (white matte surfaces then show 1: the white furnace), no tone mapper
fn ambient_only(s: &mut Scene) {
    s.set_sun(&Sun { direction: [0.3, 0.8, 0.5], color: [0.0; 3], ambient: [1.0; 3] });
    s.set_tonemap(Tonemap::None);
}

// ---------------------------------------------------------------- ambient occlusion

/// (radius, falloff) of the test's occlusion
const AO_R: f64 = 1.0;
const AO_FALLOFF: f64 = 0.05;

/// cosine-weighted ambient occlusion at p (normal n) against the blocks: M rays (a Hammersley set turned per point by `turn`),
/// each a hit at distance t occluding clamp((R - t) / (falloff R), 0, 1) as fs_ao's samples fade
fn ao_ref(rays: &Rays, p: V, n: V, hemi: &Hemi, turn: f64) -> f64 {
    let mut occ = 0.0;
    let m = hemi.pts.len() as u32;
    for d in hemi.about(n, turn) {
        if let Some((t, _, _, _)) = rays.hit(add(p, mul(n, 1e-6)), d, 1e-6, AO_R) {
            occ += ((AO_R - t) / (AO_FALLOFF * AO_R)).clamp(0.0, 1.0);
        }
    }
    1.0 - occ / m as f64
}

/// the three scenes of the occlusion test: (name, blocks, camera eye, target)
fn ao_scenes() -> Vec<(&'static str, Vec<Block>, V, V)> {
    let floor = Block::new(Shape::Box, [0.0, -0.5, 0.0], [12.0, 0.5, 12.0]);
    let corner = vec![floor, Block::new(Shape::Box, [-0.5, 2.0, 0.0], [0.5, 2.0, 12.0]), Block::new(Shape::Box, [4.0, 2.0, -0.5], [4.0, 2.0, 0.5])];
    let boxed = vec![floor, Block::new(Shape::Box, [0.0, 0.4, 0.0], [0.7, 0.4, 0.6])];
    let mut columns = vec![floor, Block::new(Shape::Box, [0.0, 1.5, -1.6], [5.0, 1.5, 0.3])];
    for i in 0..5 {
        columns.push(Block::new(Shape::Prism(16), [-2.4 + 1.2 * i as f64, 1.1, 0.0], [0.22, 1.1, 0.22]));
    }
    vec![("a corner", corner, [3.4, 2.2, 3.8], [0.4, 0.4, 0.4]), ("a box on a plane", boxed, [2.2, 2.0, 3.0], [0.0, 0.25, 0.0]),
         ("a row of columns", columns, [0.6, 1.9, 4.6], [0.0, 0.7, -0.3])]
}

/// the screen's view of a scene for ambient occlusion: per pixel the first hit (point, normal, block and face; NaN where
/// none) of a camera's rays, its distance along the view
struct Screen {
    cam: Camera,
    w: u32,
    h: u32,
    pts: Vec<V>,
    nrm: Vec<V>,
    face: Vec<(usize, usize)>,
    z: Vec<f64>,
    /// tan of half the vertical field of view, the camera's right
    ty: f64,
    right: V,
}

impl Screen {
    fn new(rays: &Rays, cam: Camera, w: u32, h: u32) -> Screen {
        let n = (w * h) as usize;
        let ty = {
            let (s, co) = cpu::sincos(cam.fov_y * 0.5);
            s / co
        };
        let mut s = Screen { cam, w, h, pts: vec![[f64::NAN; 3]; n], nrm: vec![[0.0; 3]; n], face: vec![(usize::MAX, usize::MAX); n], z: vec![f64::INFINITY; n],
                             ty, right: cross(cam.forward, cam.up) };
        for y in 0..h {
            for x in 0..w {
                let d = pixel_ray(&cam, w, h, x as f64, y as f64);
                if let Some((tt, nn, b, f)) = rays.hit(cam.eye, d, 1e-4, 1e9) {
                    let i = (y * w + x) as usize;
                    s.pts[i] = add(cam.eye, mul(d, tt));
                    s.nrm[i] = nn;
                    s.face[i] = (b, f);
                    s.z[i] = dot(sub(s.pts[i], cam.eye), cam.forward);
                }
            }
        }
        s
    }

    /// the screen's surface under a point: (the point's distance along the view, the surface's there, the surface's point,
    /// how far on the screen from pixel `from`), the surface's 1 / z bilinear between the four nearest pixel centres where
    /// they lie on one face (exact on planes), else the nearest pixel's; None outside the image or behind the eye
    fn under(&self, q: V, from: usize) -> Option<(f64, f64, V, f64)> {
        let c = &self.cam;
        let rel = sub(q, c.eye);
        let z = dot(rel, c.forward);
        if z <= 1e-6 {
            return None;
        }
        let nx = dot(rel, self.right) / (z * self.ty * c.aspect);
        let ny = dot(rel, c.up) / (z * self.ty);
        let px = (nx + 1.0) * 0.5 * self.w as f64;
        let py = (1.0 - ny) * 0.5 * self.h as f64;
        if px < 0.0 || py < 0.0 || px >= self.w as f64 || py >= self.h as f64 {
            return None;
        }
        let (fx, fy) = (px - (from % self.w as usize) as f64 - 0.5, py - (from / self.w as usize) as f64 - 0.5);
        let away = cpu::sqrt(fx * fx + fy * fy);
        let (x0, y0) = (cpu::floor(px - 0.5), cpu::floor(py - 0.5));
        let (tx, ty) = (px - 0.5 - x0, py - 0.5 - y0);
        let at = |x: f64, y: f64| -> Option<usize> {
            let (xi, yi) = (x.clamp(0.0, self.w as f64 - 1.0) as usize, y.clamp(0.0, self.h as f64 - 1.0) as usize);
            Some(yi * self.w as usize + xi)
        };
        let ids = [at(x0, y0)?, at(x0 + 1.0, y0)?, at(x0, y0 + 1.0)?, at(x0 + 1.0, y0 + 1.0)?];
        let one = ids.iter().all(|&k| self.face[k] == self.face[ids[0]] && self.face[k].0 != usize::MAX);
        let zs = if one {
            let iz = |k: usize| 1.0 / self.z[ids[k]];
            let a = iz(0) + (iz(1) - iz(0)) * tx;
            let b = iz(2) + (iz(3) - iz(2)) * tx;
            1.0 / (a + (b - a) * ty)
        } else {
            let k = (py as usize) * self.w as usize + px as usize;
            self.z[k]
        };
        if !zs.is_finite() {
            return Some((z, f64::INFINITY, [f64::NAN; 3], away));
        }
        // the surface's point on the ray through q's place on the screen
        let s = add(c.eye, mul(rel, zs / z));
        Some((z, zs, s, away))
    }

    /// the pixel a point falls on, its distance along the view (None: outside the image or behind the eye)
    #[allow(dead_code)]
    fn project(&self, q: V) -> Option<(usize, f64)> {
        let c = &self.cam;
        let rel = sub(q, c.eye);
        let z = dot(rel, c.forward);
        if z <= 1e-6 {
            return None;
        }
        let nx = dot(rel, self.right) / (z * self.ty * c.aspect);
        let ny = dot(rel, c.up) / (z * self.ty);
        let px = (nx + 1.0) * 0.5 * self.w as f64;
        let py = (1.0 - ny) * 0.5 * self.h as f64;
        if px < 0.0 || py < 0.0 || px >= self.w as f64 || py >= self.h as f64 {
            return None;
        }
        Some(((py as usize) * self.w as usize + px as usize, z))
    }
}

/// a Hammersley set of m cosine-weighted directions (Malley: uniform on the disc, lifted): per point its radius on the disc,
/// cos and sin of its angle, its height
struct Hemi {
    pts: Vec<(f64, f64, f64, f64)>,
}

impl Hemi {
    fn new(m: u32) -> Hemi {
        let pts = (0..m)
            .map(|i| {
                let mut bits = i;
                let mut rv = 0.0;
                let mut f = 0.5;
                while bits > 0 {
                    if bits & 1 == 1 {
                        rv += f;
                    }
                    bits >>= 1;
                    f *= 0.5;
                }
                let u = (i as f64 + 0.5) / m as f64;
                let (s, c) = cpu::sincos(rv * core::f64::consts::TAU);
                (cpu::sqrt(u), c, s, cpu::sqrt((1.0 - u).max(0.0)))
            })
            .collect();
        Hemi { pts }
    }

    /// the directions about n, the set turned by `turn` of a full turn
    fn about(&self, n: V, turn: f64) -> Vec<V> {
        let a = if n[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
        let tx = norm(cross(a, n));
        let ty = cross(n, tx);
        let (st, ct) = cpu::sincos(turn * core::f64::consts::TAU);
        self.pts.iter().map(|&(r, c, s, z)| {
            let (c2, s2) = (c * ct - s * st, s * ct + c * st);
            add(add(mul(tx, r * c2), mul(ty, r * s2)), mul(n, z))
        }).collect()
    }
}

/// occlusion as the screen sees it (GTAO's model, by another way): the same rays, each marched in 48 steps up to the radius;
/// blocked where a step lies behind the surface the screen shows at its pixel and that surface lies within the radius (the
/// depth buffer as a height field, everything behind it solid; nothing known outside the image)
fn ao_screen(sc: &Screen, i: usize, hemi: &Hemi, turn: f64) -> f64 {
    let (p, n) = (sc.pts[i], sc.nrm[i]);
    let mut blocked = 0u32;
    let m = hemi.pts.len() as u32;
    for d in hemi.about(n, turn) {
        for k in 0..48 {
            let q = add(p, mul(d, AO_R * (k as f64 + 0.5) / 48.0));
            let Some((z, zs, s, away)) = sc.under(q, i) else { continue };
            // (not within 1.3 pixels of the point's own: GTAO's nearest samples lie that far)
            if away < 1.3 {
                continue;
            }
            if z > zs * (1.0 + 1e-6) && dot(sub(s, p), sub(s, p)) <= AO_R * AO_R {
                blocked += 1;
                break;
            }
        }
    }
    1.0 - blocked as f64 / m as f64
}

/// the means of the GPU's occlusion and of a reference over the 16 x 16 cells where one face of one block holds most pixels,
/// not along the image's edge: (cells, mean difference, largest, its cell and values, the darkest GPU mean where the
/// reference is open)
fn ao_cells(img: &[f32], reference: &[f64], face: &[(usize, usize)], w: u32, h: u32) -> (u32, f64, f64, (u32, u32, f64, f64), f64) {
    let (mut cells, mut worst, mut sum, mut open_min) = (0u32, 0.0f64, 0.0, 1.0f64);
    let mut worst_at = (0u32, 0u32, 0.0f64, 0.0f64);
    for cy in 1..h / 16 - 1 {
        for cx in 1..w / 16 - 1 {
            let mut by: Vec<((usize, usize), u32)> = Vec::new();
            for y in cy * 16..cy * 16 + 16 {
                for x in cx * 16..cx * 16 + 16 {
                    let f = face[(y * w + x) as usize];
                    match by.iter_mut().find(|e| e.0 == f) {
                        Some(e) => e.1 += 1,
                        None => by.push((f, 1)),
                    }
                }
            }
            let Some(&(f, count)) = by.iter().max_by_key(|e| e.1) else { continue };
            if f.0 == usize::MAX || count < 230 {
                continue;
            }
            let (mut g, mut r, mut n) = (0.0, 0.0, 0.0);
            for y in cy * 16..cy * 16 + 16 {
                for x in cx * 16..cx * 16 + 16 {
                    let i = (y * w + x) as usize;
                    if face[i] == f {
                        g += img[i * 4] as f64;
                        r += reference[i];
                        n += 1.0;
                    }
                }
            }
            let (g, r) = (g / n, r / n);
            cells += 1;
            if (g - r).abs() > worst {
                worst_at = (cx, cy, g, r);
            }
            worst = worst.max((g - r).abs());
            sum += (g - r).abs();
            if r > 0.995 {
                open_min = open_min.min(g);
            }
        }
    }
    (cells, sum / cells.max(1) as f64, worst, worst_at, open_min)
}

pub fn ao(t: &mut T) {
    let (w, h) = (256u32, 144u32);
    let scenes = ao_scenes();
    // the references once: per pixel ray-traced occlusion (the blocks themselves) and the screen's (the depth buffer as a
    // height field), the faces (NaN where the ray meets nothing)
    let mut refs: Vec<(Vec<f64>, Vec<f64>, Vec<(usize, usize)>)> = Vec::new();
    let (h256, h96) = (Hemi::new(256), Hemi::new(96));
    for (_, blocks, eye, at) in &scenes {
        let cam = Camera::look_at(*eye, *at, [0.0, 1.0, 0.0], 0.9, w as f64 / h as f64, 0.05, f64::INFINITY);
        let rays = Rays::new(blocks);
        let sc = Screen::new(&rays, cam, w, h);
        let mut traced = vec![f64::NAN; (w * h) as usize];
        let mut screen = vec![f64::NAN; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                if sc.pts[i][0].is_finite() {
                    // (a turn per pixel decorrelates the neighbours' rays, as the GPU's tile turns its slices)
                    let turn = ((x * 7 + y * 13) % 32) as f64 / 32.0;
                    traced[i] = ao_ref(&rays, sc.pts[i], sc.nrm[i], &h256, turn);
                    screen[i] = ao_screen(&sc, i, &h96, turn);
                }
            }
        }
        refs.push((traced, screen, sc.face));
    }
    on_levels(t, &mut |t, dev, level| {
        for half in [false, true] {
            for ((name, blocks, eye, at), (traced, screen, face)) in scenes.iter().zip(refs.iter()) {
                let res = if half { "half" } else { "full" };
                let Some(img) = ao_image(t, dev, blocks, *eye, *at, w, h, half) else { return };
                // (--dump-dir DIR: the GPU's occlusion and the references as grey PNGs, for a look)
                if let Some(dir) = plat::arg_value("--dump-dir") {
                    let grey = |v: &dyn Fn(usize) -> f64| -> Vec<u8> {
                        let mut o = Vec::with_capacity((w * h * 4) as usize);
                        for i in 0..(w * h) as usize {
                            let g = v(i);
                            let c = if g.is_finite() { (g.clamp(0.0, 1.0) * 255.0 + 0.5) as u8 } else { 0 };
                            o.extend_from_slice(&[c, if g.is_finite() { c } else { 60 }, c, 255]);
                        }
                        o
                    };
                    let tag = format!("{dir}/ao_{level}_{}_{res}", name.replace(' ', "_"));
                    let _ = plat::write_file(&format!("{tag}_gpu.png"), &png(&grey(&|i| img[i * 4] as f64), w, h));
                    let _ = plat::write_file(&format!("{tag}_ref.png"), &png(&grey(&|i| traced[i]), w, h));
                    let _ = plat::write_file(&format!("{tag}_screen.png"), &png(&grey(&|i| screen[i]), w, h));
                    let _ = plat::write_file(&format!("{tag}_diff.png"), &png(&grey(&|i| 0.5 + 2.0 * (img[i * 4] as f64 - traced[i])), w, h));
                }
                // against the screen's model: GTAO's way of integrating it (slices, horizons, the blur)
                let (cells, mean, worst, at_s, _) = ao_cells(&img, screen, face, w, h);
                let (tw, tm) = if half { (0.10, 0.025) } else { (0.08, 0.02) };
                t.ok(cells >= 30 && worst <= tw && mean <= tm,
                     &format!("{level}: {name}, {res} resolution: GTAO against the depth buffer's occlusion marched on the CPU in {cells} cells of 16 x 16: mean difference {mean:.4} (at most {tm}), largest {worst:.4} (at most {tw}; cell {} {}: {:.3} against {:.3})",
                              at_s.0, at_s.1, at_s.2, at_s.3));
                // against the blocks themselves: also what the screen cannot know (occluders hidden behind others, the
                // back of thin things)
                let (cells, mean, worst, at_t, open_min) = ao_cells(&img, traced, face, w, h);
                let (tw, tm) = if half { (0.15, 0.03) } else { (0.12, 0.025) };
                t.ok(cells >= 30 && worst <= tw && mean <= tm,
                     &format!("{level}: {name}, {res} resolution: GTAO against ray-traced occlusion in {cells} cells of 16 x 16: mean difference {mean:.4} (at most {tm}), largest {worst:.4} (at most {tw}; cell {} {}: {:.3} against {:.3})",
                              at_t.0, at_t.1, at_t.2, at_t.3));
                t.ok(open_min >= 0.96, &format!("{level}: {name}, {res}: where nothing occludes (reference above 0.995) the darkest cell keeps {open_min:.4} (at least 0.96)"));
            }
        }
    });
}

/// a scene of blocks under the ambient light alone with ambient occlusion, its image as floats (r = the occlusion)
#[allow(clippy::too_many_arguments)]
fn ao_image(t: &mut T, dev: &Device, blocks: &[Block], eye: V, at: V, w: u32, h: u32, half: bool) -> Option<Vec<f32>> {
    let mut r = t.res(Renderer::new(dev, &RendererDesc::new(Format::Rgba32Float)), "Renderer::new")?;
    let mut s = t.res(Scene::new(&r), "Scene::new")?;
    t.res(blocks_in(&mut r, &mut s, blocks), "blocks")?;
    s.set_camera(&Camera::look_at(eye, at, [0.0, 1.0, 0.0], 0.9, w as f64 / h as f64, 0.05, f64::INFINITY));
    ambient_only(&mut s);
    let a = ao_with(AO_R as f32, AO_FALLOFF as f32, half);
    t.res(s.set_ao(Some(&a)), "set_ao")?;
    let mut off = t.res(Off::new(dev, w, h, Format::Rgba32Float), "target")?;
    let px = shot(t, dev, &mut off, &mut r, &mut s, "occlusion")?;
    t.ok(s.look_path() == 3, &format!("a scene with ambient occlusion is drawn with the light apart (path {})", s.look_path()));
    Some(floats(&px))
}

// ---------------------------------------------------------------- soft shadows

/// the visible share of the sun's disc (angular radius alpha about sun) at p: n directions spread evenly over the disc
/// (concentric rings), each a shadow ray
fn disc_ref(rays: &Rays, p: V, sun: V, alpha: f64, n: u32) -> f64 {
    let a = if sun[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let tx = norm(cross(a, sun));
    let ty = cross(sun, tx);
    let ta = {
        let (s, c) = cpu::sincos(alpha);
        s / c
    };
    let mut seen = 0u32;
    for i in 0..n {
        // a Vogel disc (uniform over the disc's area)
        let r = cpu::sqrt((i as f64 + 0.5) / n as f64) * ta;
        let (s, c) = cpu::sincos(i as f64 * 2.399_963_229_728_653);
        let d = norm(add(sun, add(mul(tx, r * c), mul(ty, r * s))));
        if !rays.blocked(p, d, 1e-6, 1e6) {
            seen += 1;
        }
    }
    seen as f64 / n as f64
}

/// a wall of height `h` along z at x = 0 under a sun from -x at 45 degrees: the ground behind it, seen from above
fn wall_scene(h: f64) -> (Vec<Block>, V, V) {
    let floor = Block::new(Shape::Box, [0.0, -0.5, 0.0], [40.0, 0.5, 40.0]);
    let wall = Block::new(Shape::Box, [0.0, h * 0.5, 0.0], [0.05, h * 0.5, 30.0]);
    let sun = norm([-1.0, 1.0, 0.0]);
    (vec![floor, wall], sun, [h + 0.05, 0.0, 0.0])
}

/// the ground's light without shadows and with them, as floats, for blocks under a sun (no ambient light)
#[allow(clippy::too_many_arguments)]
fn sun_images(t: &mut T, dev: &Device, blocks: &[Block], sun: V, cam: &Camera, w: u32, h: u32, sh: &Shadows, soft: Option<&SoftShadows>) -> Option<(Vec<f32>, Vec<f32>)> {
    let mut out = Vec::new();
    for shadows in [false, true] {
        let mut r = t.res(Renderer::new(dev, &RendererDesc::new(Format::Rgba32Float)), "Renderer::new")?;
        let mut s = t.res(Scene::new(&r), "Scene::new")?;
        t.res(blocks_in(&mut r, &mut s, blocks), "blocks")?;
        s.set_camera(cam);
        s.set_sun(&Sun { direction: sun, color: [core::f32::consts::PI; 3], ambient: [0.0; 3] });
        s.set_tonemap(Tonemap::None);
        if shadows {
            t.res(s.set_shadows(Some(sh)), "set_shadows")?;
        }
        // (with the soft filter on in both: the same pipelines, the shadow alone differs)
        t.res(s.set_soft_shadows(soft), "set_soft_shadows")?;
        let mut off = t.res(Off::new(dev, w, h, Format::Rgba32Float), "target")?;
        let px = shot(t, dev, &mut off, &mut r, &mut s, "sun")?;
        out.push(floats(&px));
    }
    let b = out.pop()?;
    let a = out.pop()?;
    Some((a, b))
}

/// the visibility per pixel: lit with shadows over lit without (NaN where it is dark anyway)
fn visibility(lit: &[f32], shadowed: &[f32]) -> Vec<f64> {
    lit.chunks_exact(4).zip(shadowed.chunks_exact(4)).map(|(a, b)| if a[0] > 1e-3 { (b[0] / a[0]) as f64 } else { f64::NAN }).collect()
}

/// a profile's 10 % and 90 % crossings along x (increasing visibility), interpolated: their distance
fn width_10_90(xs: &[f64], v: &[f64]) -> Option<f64> {
    let cross_at = |lv: f64| -> Option<f64> {
        for i in 1..xs.len() {
            if v[i - 1] < lv && v[i] >= lv {
                return Some(xs[i - 1] + (xs[i] - xs[i - 1]) * (lv - v[i - 1]) / (v[i] - v[i - 1]));
            }
        }
        None
    };
    Some(cross_at(0.9)? - cross_at(0.1)?)
}

pub fn soft(t: &mut T) {
    let (w, h) = (320u32, 180u32);
    let alpha = 0.025f64;
    let sh = Shadows { cascades: 2, size: 2048, distance: 30.0, split: 0.75, reach: 40.0 };
    let soft = soft_with((2.0 * alpha) as f32, 32, 16, 64.0, 0.15);
    on_levels(t, &mut |t, dev, level| {
        let mut widths = Vec::new();
        for hgt in [1.0f64, 3.0] {
            let (blocks, sun, edge) = wall_scene(hgt);
            // looking down at the ground around the edge of the shadow, along the wall
            let eye = [edge[0] + 0.3, 3.0, edge[2] + 2.0];
            let cam = Camera::look_at(eye, [edge[0], 0.0, edge[2] - 0.2], [0.0, 1.0, 0.0], 0.6, w as f64 / h as f64, 0.05, f64::INFINITY);
            let Some((lit, sha)) = sun_images(t, dev, &blocks, sun, &cam, w, h, &sh, Some(&soft)) else { return };
            let vis = visibility(&lit, &sha);
            let rays = Rays::new(&blocks);
            // the profile across the edge: per bin of world x (1/40 of the expected penumbra), the GPU's mean and the
            // reference's
            let pen = 2.0 * hgt * cpu::sqrt(2.0) * alpha;
            let bin = pen / 24.0;
            let nb = 120usize;
            let x0 = edge[0] - bin * nb as f64 * 0.5;
            let (mut gs, mut rs, mut ns) = (vec![0.0; nb], vec![0.0; nb], vec![0.0; nb]);
            for y in 0..h {
                for x in 0..w {
                    let d = pixel_ray(&cam, w, h, x as f64, y as f64);
                    let Some((tt, n, _, _)) = rays.hit(eye, d, 1e-4, 1e9) else { continue };
                    if n[1] < 0.99 {
                        continue;
                    }
                    let p = add(eye, mul(d, tt));
                    if p[2].abs() > 1.5 {
                        continue;
                    }
                    let k = ((p[0] - x0) / bin) as i64;
                    let v = vis[(y * w + x) as usize];
                    if k < 0 || k >= nb as i64 || !v.is_finite() {
                        continue;
                    }
                    let k = k as usize;
                    gs[k] += v;
                    rs[k] += disc_ref(&rays, p, sun, alpha, 256);
                    ns[k] += 1.0;
                }
            }
            let (mut xs, mut gv, mut rv) = (Vec::new(), Vec::new(), Vec::new());
            for k in 0..nb {
                if ns[k] >= 3.0 {
                    xs.push(x0 + (k as f64 + 0.5) * bin);
                    gv.push(gs[k] / ns[k]);
                    rv.push(rs[k] / ns[k]);
                }
            }
            let worst = gv.iter().zip(rv.iter()).fold(0.0f64, |m, (a, b)| m.max((a - b).abs()));
            let mean = gv.iter().zip(rv.iter()).map(|(a, b)| (a - b).abs()).sum::<f64>() / gv.len().max(1) as f64;
            let (gw, rw) = (width_10_90(&xs, &gv), width_10_90(&xs, &rv));
            let fine = match (gw, rw) {
                (Some(g), Some(r)) => (g / r - 1.0).abs() <= 0.15,
                _ => false,
            };
            t.ok(xs.len() >= 40 && worst <= 0.12 && mean <= 0.03,
                 &format!("{level}: a wall {hgt} m high, sun disc {:.1} degrees: the penumbra's profile in {} bins against a Monte-Carlo disc of 256 rays: mean difference {mean:.4} (at most 0.03), largest {worst:.4} (at most 0.12)",
                          (2.0 * alpha).to_degrees(), xs.len()));
            t.ok(fine, &format!("{level}: a wall {hgt} m high: the penumbra 10-90 % {:.4} m wide against the reference's {:.4} m (within 15 %)", gw.unwrap_or(-1.0), rw.unwrap_or(-1.0)));
            widths.push(gw.unwrap_or(0.0));
        }
        if widths.len() == 2 {
            t.ok(widths[1] > 2.2 * widths[0], &format!("{level}: the penumbra widens with the blocker's distance: {:.4} m at 3 m, {:.4} m at 1 m (more than 2.2 times)", widths[1], widths[0]));
        }
    });
}

/// a shadow edge receding over the cascades: per screen row (a band of distance) the edge's middle (50 %) and width (10-90 %)
/// in world units, from a camera looking along the edge
fn edge_rows(t: &mut T, dev: &Device, soft: &SoftShadows, w: u32, h: u32) -> Option<(Vec<(f64, f64, f64)>, Vec<render3d::Cascade>)> {
    // a long wall along z (to -60), 2 m high, the sun from -x at 45 degrees: the edge at x = 2.05 runs away from the camera
    let floor = Block::new(Shape::Box, [0.0, -0.5, -20.0], [40.0, 0.5, 60.0]);
    let wall = Block::new(Shape::Box, [0.0, 1.0, -30.0], [0.05, 1.0, 40.0]);
    let blocks = vec![floor, wall];
    let sun = norm([-1.0, 1.0, 0.0]);
    let eye = [2.05, 2.5, 6.0];
    let cam = Camera::look_at(eye, [2.05, 0.0, -10.0], [0.0, 1.0, 0.0], 0.5, w as f64 / h as f64, 0.05, f64::INFINITY);
    let sh = Shadows { cascades: 3, size: 1024, distance: 40.0, split: 0.75, reach: 40.0 };
    let (lit, sha) = sun_images(t, dev, &blocks, sun, &cam, w, h, &sh, Some(soft))?;
    let vis = visibility(&lit, &sha);
    let rays = Rays::new(&blocks);
    // the cascades the scene computed (for the borders)
    let mut r = t.res(Renderer::new(dev, &RendererDesc::new(Format::Rgba32Float)), "Renderer::new")?;
    let mut s = t.res(Scene::new(&r), "Scene::new")?;
    s.set_camera(&cam);
    s.set_sun(&Sun { direction: sun, ..Sun::DEFAULT });
    t.res(s.set_shadows(Some(&sh)), "set_shadows")?;
    t.res(s.prepare(&mut r), "prepare")?;
    let cascades = s.cascades().to_vec();
    let mut rows = Vec::new();
    for y in 0..h {
        // the row's world points and visibilities along x, in order of world x
        let mut pts: Vec<(f64, f64, f64)> = Vec::new();
        for x in 0..w {
            let d = pixel_ray(&cam, w, h, x as f64, y as f64);
            let Some((tt, n, _, _)) = rays.hit(eye, d, 1e-4, 1e9) else { continue };
            let v = vis[(y * w + x) as usize];
            if n[1] < 0.99 || !v.is_finite() {
                continue;
            }
            let p = add(eye, mul(d, tt));
            pts.push((p[0], v, p[2]));
        }
        pts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let xs: Vec<f64> = pts.iter().map(|p| p.0).collect();
        let vs: Vec<f64> = pts.iter().map(|p| p.1).collect();
        let mid = (|| {
            for i in 1..xs.len() {
                if vs[i - 1] < 0.5 && vs[i] >= 0.5 {
                    return Some(xs[i - 1] + (xs[i] - xs[i - 1]) * (0.5 - vs[i - 1]) / (vs[i] - vs[i - 1]));
                }
            }
            None
        })();
        if let (Some(m), Some(wd), Some(z)) = (mid, width_10_90(&xs, &vs), pts.first().map(|p| p.2)) {
            rows.push((-(z - eye[2]), m, wd));
        }
    }
    Some((rows, cascades))
}

pub fn cascades(t: &mut T) {
    let (w, h) = (480u32, 360u32);
    on_levels(t, &mut |t, dev, level| {
        let mut steps = Vec::new();
        for band in [0.25f32, 0.0] {
            // a small sun disc: the penumbra is the filter's least radius, a texel of each cascade (what differs between them)
            let soft = soft_with(0.0, 32, 16, 8.0, band);
            let Some((rows, cs)) = edge_rows(t, dev, &soft, w, h) else { return };
            // rows from near to far; the largest change of the edge's middle between neighbouring rows against the edge's width there
            let mut worst = 0.0f64;
            let mut at = 0.0;
            for k in 1..rows.len() {
                let (d0, m0, w0) = rows[k - 1];
                let (_, m1, w1) = rows[k];
                let jump = (m1 - m0).abs() / w0.max(w1).max(1e-4);
                if jump > worst {
                    worst = jump;
                    at = d0;
                }
            }
            let far: Vec<String> = cs.iter().map(|c| format!("{:.1}", c.far)).collect();
            steps.push(worst);
            if band > 0.0 {
                t.ok(rows.len() >= 150 && worst <= 0.35,
                     &format!("{level}: a shadow edge over the cascades' borders (they end at {} m along the view), blended over a band of {band}: in {} rows the edge's middle moves at most {worst:.3} of its width from row to row (at most 0.35; at {at:.1} m)",
                              far.join(", "), rows.len()));
            } else {
                out(&format!("  note: {level}: without the band the edge's middle jumps {worst:.3} of its width (at {at:.1} m)"));
            }
        }
        if steps.len() == 2 {
            t.ok(steps[1] > 1.5 * steps[0], &format!("{level}: without the band the jump is larger ({:.3} against {:.3}): the test sees the seam", steps[1], steps[0]));
        }
    });
}

// ---------------------------------------------------------------- bloom, grading, exposure

/// an automatic exposure held at 1 (min = max = 1): the HDR passes without changing the light
fn exposure_one() -> AutoExposure {
    auto_with(0.18, 1.0, 1.0, 3.0, 1.5)
}

/// a dark floor and bright balls (emissive radiance `glow`) in the middle of the view, the ambient light at `ambient`
fn glow_scene(r: &mut Renderer, s: &mut Scene, glow: f32, ambient: f32) -> Result<()> {
    let cube = r.add_mesh(&cube().data())?;
    let ball = r.add_mesh(&ball(16, 24).data())?;
    let floor = r.add_material(&Material::color(0.18, 0.2, 0.22))?;
    let mut lamp = Material::color(0.0, 0.0, 0.0);
    lamp.emissive = [glow, glow * 0.8, glow * 0.5];
    let lamp = r.add_material(&lamp)?;
    s.add(Instance { mesh: cube, material: floor, transform: Transform { pos: [0.0, -0.5, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [8.0, 0.5, 8.0] } })?;
    for (k, x) in [-0.8f64, 0.0, 0.8].iter().enumerate() {
        let sc = 0.06 + 0.03 * k as f32;
        s.add(Instance { mesh: ball, material: lamp, transform: Transform { pos: [*x, 0.4, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [sc; 3] } })?;
    }
    s.set_camera(&Camera::look_at([0.0, 1.4, 3.4], [0.0, 0.3, 0.0], [0.0, 1.0, 0.0], 0.8, 16.0 / 9.0, 0.05, f64::INFINITY));
    s.set_sun(&Sun { direction: [0.3, 0.8, 0.5], color: [0.0; 3], ambient: [ambient; 3] });
    s.set_tonemap(Tonemap::None);
    Ok(())
}

/// the glow scene's image (floats) with a bloom or none, through the HDR passes either way
fn glow_image(t: &mut T, dev: &Device, glow: f32, bloom: Option<&Bloom>) -> Option<Vec<f32>> {
    let (w, h) = (320u32, 180u32);
    let mut r = t.res(Renderer::new(dev, &RendererDesc::new(Format::Rgba32Float)), "Renderer::new")?;
    let mut s = t.res(Scene::new(&r), "Scene::new")?;
    t.res(glow_scene(&mut r, &mut s, glow, 0.3), "scene")?;
    t.res(s.set_auto_exposure(Some(&exposure_one())), "set_auto_exposure")?;
    t.res(s.set_bloom(bloom), "set_bloom")?;
    let mut off = t.res(Off::new(dev, w, h, Format::Rgba32Float), "target")?;
    let px = shot(t, dev, &mut off, &mut r, &mut s, "bloom")?;
    Some(floats(&px))
}

pub fn bloom(t: &mut T) {
    on_levels(t, &mut |t, dev, level| {
        let b = bloom_with(1.0, 0.5, 0.6, 0.75, 5);
        let (Some(a), Some(c)) = (glow_image(t, dev, 12.0, None), glow_image(t, dev, 12.0, Some(&b))) else { return };
        let sum = |v: &[f32]| v.chunks_exact(4).map(|p| p[0] as f64 + p[1] as f64 + p[2] as f64).sum::<f64>();
        let (sa, sc) = (sum(&a), sum(&c));
        let rel = (sc - sa).abs() / sa;
        let changed = a.chunks_exact(4).zip(c.chunks_exact(4)).filter(|(p, q)| p[..3] != q[..3]).count();
        t.ok(rel <= 0.01, &format!("{level}: bloom keeps the light's sum: {sc:.1} against {sa:.1} without it ({:.3} %, at most 1 %; {changed} pixels changed)", rel * 100.0));
        // the light spread: the pixels within a few of a ball's but not on it are brighter
        let (w, h) = (320usize, 180usize);
        let bright: Vec<bool> = a.chunks_exact(4).map(|p| 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2] > 1.0).collect();
        let (mut ring, mut up) = (0u32, 0u32);
        for y in 2..h - 2 {
            for x in 2..w - 2 {
                let i = y * w + x;
                if bright[i] {
                    continue;
                }
                let near = (0..25).any(|k| bright[(y + k / 5 - 2) * w + x + k % 5 - 2]);
                if near {
                    ring += 1;
                    if c[i * 4] > a[i * 4] {
                        up += 1;
                    }
                }
            }
        }
        t.ok(ring > 50 && up * 10 >= ring * 9, &format!("{level}: around the bright balls {up} of {ring} pixels brighter (at least 90 %)"));
        // below the threshold (luminance at most 0.5 everywhere: the balls 0.4) nothing changes, bit for bit
        let (Some(a2), Some(c2)) = (glow_image(t, dev, 0.4, None), glow_image(t, dev, 0.4, Some(&b))) else { return };
        let most = a2.chunks_exact(4).map(|p| 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]).fold(0.0f32, f32::max);
        let diff = a2.iter().zip(c2.iter()).filter(|(p, q)| p.to_bits() != q.to_bits()).count();
        t.ok(diff == 0 && most < 0.5, &format!("{level}: below the threshold (luminance at most {most:.3}, the knee begins at 0.5) bloom changes {diff} values (none)"));
    });
}

/// the glow scene in a renderer of `format` with a grading table (or none), the HDR passes either way
fn graded(t: &mut T, dev: &Device, format: Format, lut: Option<&Lut>) -> Option<Vec<u8>> {
    let mut r = t.res(Renderer::new(dev, &RendererDesc::new(format)), "Renderer::new")?;
    let mut s = t.res(Scene::new(&r), "Scene::new")?;
    t.res(glow_scene(&mut r, &mut s, 3.0, 0.9), "scene")?;
    s.set_tonemap(Tonemap::Neutral);
    t.res(s.set_auto_exposure(Some(&exposure_one())), "set_auto_exposure")?;
    t.res(s.set_grading(lut), "set_grading")?;
    let mut off = t.res(Off::new(dev, 320, 180, format), "target")?;
    shot(t, dev, &mut off, &mut r, &mut s, "grading")
}

pub fn grading(t: &mut T) {
    on_levels(t, &mut |t, dev, level| {
        let Ok(id) = Lut::identity(33) else { return };
        for format in [Format::Rgba8Unorm, Format::Rgba8Srgb, Format::Rgba32Float] {
            let (Some(a), Some(b)) = (graded(t, dev, format, None), graded(t, dev, format, Some(&id))) else { return };
            let n = a.iter().zip(b.iter()).filter(|(p, q)| p != q).count();
            t.ok(n == 0, &format!("{level}: {format:?}: a table of the identity (33 points a side) changes {n} bytes of the image (none)"));
        }
        // a known table: channels turned and bent; the GPU against Lut::apply on the CPU over the image without it
        let f = |c: [f32; 3]| [0.05 + 0.9 * c[1] * c[1], 0.1 + 0.8 * cpu::sqrt(c[2] as f64) as f32, 1.0 - 0.7 * c[0]];
        for size in [17u32, 33] {
            let Ok(lut) = Lut::from_fn(size, &f) else { return };
            let (Some(a), Some(b)) = (graded(t, dev, Format::Rgba32Float, None), graded(t, dev, Format::Rgba32Float, Some(&lut))) else { return };
            let (a, b) = (floats(&a), floats(&b));
            let (mut worst, mut worst_fn) = (0.0f32, 0.0f32);
            for (p, q) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
                let want = lut.apply([p[0], p[1], p[2]]);
                let exact = f([p[0].clamp(0.0, 1.0), p[1].clamp(0.0, 1.0), p[2].clamp(0.0, 1.0)]);
                for k in 0..3 {
                    worst = worst.max((q[k] - want[k]).abs());
                    worst_fn = worst_fn.max((q[k] - exact[k]).abs());
                }
            }
            t.ok(worst <= 2e-5, &format!("{level}: a known table of {size} points a side against the same lookup on the CPU: largest difference {worst:.2e} (at most 2e-5)"));
            let bound = if size == 17 { 0.02 } else { 0.006 };
            t.ok(worst_fn <= bound, &format!("{level}: against its function itself: {worst_fn:.4} (the table's interpolation; at most {bound})"));
        }
    });
}

/// a scene of a wall filling the view under the ambient light `light` (albedo patches of 0.1 ..= 0.9; no clear colour seen)
fn wall_of(r: &mut Renderer, s: &mut Scene, light: f32) -> Result<()> {
    let cube = r.add_mesh(&cube().data())?;
    for i in 0..9 {
        let g = 0.1 + 0.1 * i as f32;
        let m = r.add_material(&Material::color(g, g, g))?;
        let x = -5.6 + 1.4 * i as f64;
        s.add(Instance { mesh: cube, material: m, transform: Transform { pos: [x, 0.0, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.7, 3.5, 0.2] } })?;
    }
    s.set_camera(&Camera::look_at([0.0, 0.0, 4.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1.2, 16.0 / 9.0, 0.05, f64::INFINITY));
    s.set_sun(&Sun { direction: [0.3, 0.8, 0.5], color: [0.0; 3], ambient: [light; 3] });
    s.set_tonemap(Tonemap::None);
    Ok(())
}

/// the exposure's state read back: exposure, goal, mean log2, frames
pub(crate) fn read_expo(t: &mut T, dev: &Device, s: &Scene) -> Option<(f32, f32, f32, u32)> {
    let src = s.exposure_buffer()?;
    let rb = t.res(dev.create_buffer(&BufferDesc { size: 16, usage: BufferUsage::NONE, memory: MemoryKind::Readback }), "read-back")?;
    let mut e = t.res(dev.encoder(), "encoder")?;
    e.copy_buffer(src, 0, &rb, 0, 16);
    e.barrier(Access::COPY_WRITE, Access::HOST_READ);
    let cb = t.res(e.finish(), "finish")?;
    let id = t.res(dev.queue().submit([cb]), "submit")?;
    t.res(dev.wait(id, 10_000_000_000), "wait")?;
    let mut w = [0u32; 4];
    t.res(rb.read(0, &mut w), "read")?;
    Some((f32::from_bits(w[0]), f32::from_bits(w[1]), f32::from_bits(w[2]), w[3]))
}

/// hdr.wgsl's bins on the CPU: 8 an octave from 2^-10 (the exponent and the mantissa's top three bits)
fn lum_bin(l: f32) -> usize {
    if !(l > 0.0) {
        return 0;
    }
    let b = l.to_bits();
    let i = ((b >> 23) as i32 - 117) * 8 + ((b >> 20) & 7) as i32;
    i.clamp(0, 127) as usize
}

pub fn exposure(t: &mut T) {
    let (w, h) = (320u32, 180u32);
    on_levels(t, &mut |t, dev, level| {
        let Some(mut r) = t.res(Renderer::new(dev, &RendererDesc::new(Format::Rgba32Float)), "Renderer::new") else { return };
        let Some(mut s) = t.res(Scene::new(&r), "Scene::new") else { return };
        if t.res(wall_of(&mut r, &mut s, 0.5), "scene").is_none() {
            return;
        }
        let Some(mut off) = t.res(Off::new(dev, w, h, Format::Rgba32Float), "target") else { return };
        // the scene's image in linear light (the exposure held at 1): the samples the histogram takes
        let _ = s.set_auto_exposure(Some(&exposure_one()));
        let Some(base) = shot(t, dev, &mut off, &mut r, &mut s, "the scene's light") else { return };
        let base = floats(&base);
        let a = auto_with(0.18, 1.0 / 64.0, 64.0, 3.0, 1.5);
        let mut bins = [0u64; 128];
        for y in (0..h).step_by(2) {
            for x in (0..w).step_by(2) {
                let p = &base[((y * w + x) * 4) as usize..];
                bins[lum_bin(0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2])] += 1;
            }
        }
        let total: u64 = bins.iter().sum();
        let (lo, hi) = (total as f64 * a.low as f64, total as f64 * (1.0 - a.high as f64));
        let (mut cum, mut sum, mut ws) = (0.0f64, 0.0f64, 0.0f64);
        for (i, &c) in bins.iter().enumerate() {
            let (x0, x1) = (cum.max(lo), (cum + c as f64).min(hi));
            if x1 > x0 {
                let e = (i as i32 >> 3) as f64 - 10.0;
                sum += (x1 - x0) * (e + cpu::log2(1.0 + ((i & 7) as f64 + 0.5) * 0.125));
                ws += x1 - x0;
            }
            cum += c as f64;
        }
        let mean = sum / ws;
        let goal = (0.18 / cpu::exp(mean * core::f64::consts::LN_2)).clamp(1.0 / 64.0, 64.0);
        // the first frame takes the goal at once
        let _ = s.set_auto_exposure(None);
        let _ = s.set_auto_exposure(Some(&a));
        s.set_time(0.0);
        if shot(t, dev, &mut off, &mut r, &mut s, "first frame").is_none() {
            return;
        }
        let Some((e, g, m, frames)) = read_expo(t, dev, &s) else { return };
        t.ok((m as f64 - mean).abs() <= 2e-4, &format!("{level}: the histogram's mean log2 luminance {m:.5} against the CPU's {mean:.5} over the same bins"));
        t.ok(((g as f64) / goal - 1.0).abs() <= 2e-4 && (e - g).abs() <= 1e-6 * g && frames == 1,
             &format!("{level}: the goal {g:.5} against the CPU's {goal:.5} (key 0.18), the first frame takes it ({e:.5}, frame {frames})"));
        // the light goes up four times: the exposure approaches the new goal frame by frame at the rate 1 - e^(-dt speed_down)
        let mut r2 = r;
        let mut s2 = s;
        s2.set_sun(&Sun { direction: [0.3, 0.8, 0.5], color: [0.0; 3], ambient: [2.0; 3] });
        let dt = 1.0 / 60.0;
        let rate = 1.0 - cpu::exp(-dt * a.speed_down as f64);
        let mut want = e as f64;
        let (mut worst, mut last, mut goal2) = (0.0f64, 0.0f32, 0.0f32);
        let mut monotone = true;
        for k in 1..=240 {
            s2.set_time(k as f64 * dt);
            if shot(t, dev, &mut off, &mut r2, &mut s2, "approach").is_none() {
                return;
            }
            let Some((e, g, _, _)) = read_expo(t, dev, &s2) else { return };
            want += (g as f64 - want) * rate;
            worst = worst.max((e as f64 / want - 1.0).abs());
            if k > 1 && e > last + 1e-7 {
                monotone = false;
            }
            last = e;
            goal2 = g;
        }
        t.ok(((goal2 as f64) / (goal / 4.0) - 1.0).abs() <= 2e-3, &format!("{level}: four times the light: the goal {goal2:.5} (a quarter of {goal:.5})"));
        t.ok(worst <= 1e-4 && monotone, &format!("{level}: 240 frames of 1/60 s: the exposure follows the CPU's steps within {worst:.2e} (at most 1e-4), falling all the way"));
        t.ok((last / goal2 - 1.0).abs() <= 0.01, &format!("{level}: after 4 s at 1.5 per second {last:.5} against the goal {goal2:.5} (within 1 %)"));
    });
}

// ---------------------------------------------------------------- detail textures, the sky light

pub fn detail(t: &mut T) {
    let (w, h) = (480u32, 160u32);
    on_levels(t, &mut |t, dev, level| {
        let fade = [5.0f32, 15.0];
        let dists = [2.0f64, 4.0, 7.0, 10.0, 13.0, 18.0];
        // a uniform detail albedo of 0.75 (linear): 1 + strength (2 a - 1) w = 1 + 0.5 w
        let mut imgs = Vec::new();
        for with in [false, true] {
            let Some(mut r) = t.res(Renderer::new(dev, &RendererDesc::new(Format::Rgba32Float)), "Renderer::new") else { return };
            let Some(mut s) = t.res(Scene::new(&r), "Scene::new") else { return };
            let px = vec![191u8, 191, 191, 255];
            let Some(tex) = t.res(r.add_texture(&TextureData { width: 1, height: 1, rgba: &px, srgb: false, nearest: false }), "texture") else { return };
            let mut d = Detail::new(8.0);
            d.albedo = Some(TextureRef { texture: tex, sampling: render3d::Sampling::LINEAR });
            d.fade = fade;
            let mut md = MaterialDesc::new(Material::color(0.5, 0.5, 0.5));
            if with {
                md.detail = Some(d);
            }
            let Some(m) = t.res(r.add_material_desc(&md), "material") else { return };
            let Some(plate) = t.res(r.add_mesh(&plate().data()), "mesh") else { return };
            for (k, dd) in dists.iter().enumerate() {
                // a plate facing the eye at distance dd, its size growing with it (the same on the screen)
                let x = (k as f64 - 2.5) * 0.3;
                let sc = (0.1 * dd) as f32;
                let pos = [x * dd, 0.0, -dd];
                let _ = s.add(Instance { mesh: plate, material: m, transform: Transform { pos, rot: [0.0, 0.0, 0.0, 1.0], scale: [sc, sc, 1.0] } });
            }
            s.set_camera(&Camera::look_at([0.0; 3], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], 0.5, w as f64 / h as f64, 0.05, f64::INFINITY));
            ambient_only(&mut s);
            let Some(mut off) = t.res(Off::new(dev, w, h, Format::Rgba32Float), "target") else { return };
            let Some(img) = shot(t, dev, &mut off, &mut r, &mut s, "detail") else { return };
            t.ok(s.look_path() == if with { 1 } else { 0 }, &format!("{level}: a renderer with a detail material draws its scenes with look.wgsl (path {})", s.look_path()));
            imgs.push(floats(&img));
        }
        // each plate's centre: spec + c F (1 - spec) with spec from the image without detail (spec + c (1 - spec), c 0.5)
        let cam = Camera::look_at([0.0; 3], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], 0.5, w as f64 / h as f64, 0.05, f64::INFINITY);
        let mut worst = 0.0f64;
        let mut seen = Vec::new();
        for (k, dd) in dists.iter().enumerate() {
            let x = (k as f64 - 2.5) * 0.3;
            // the centre's pixel: project (x dd, 0, -dd)
            let ty = {
                let (s, c) = cpu::sincos(cam.fov_y * 0.5);
                s / c
            };
            let nx = x / (ty * cam.aspect);
            let px = ((nx + 1.0) * 0.5 * w as f64) as usize;
            let py = (h / 2) as usize;
            let i = (py * w as usize + px) * 4;
            let (v0, v1) = (imgs[0][i] as f64, imgs[1][i] as f64);
            let spec = (v0 - 0.5) / 0.5;
            let f_gpu = (v1 - spec) / (0.5 * (1.0 - spec));
            // the distance from the eye of that pixel's point on the plate
            let dpt = cpu::sqrt(dd * dd + (x * dd) * (x * dd));
            let s = ((dpt - fade[0] as f64) / (fade[1] - fade[0]) as f64).clamp(0.0, 1.0);
            let wfade = 1.0 - s * s * (3.0 - 2.0 * s);
            let f_want = 1.0 + 0.5 * wfade;
            worst = worst.max((f_gpu - f_want).abs());
            seen.push(format!("{dpt:.1} m: {f_gpu:.3}/{f_want:.3}"));
        }
        t.ok(worst <= 0.01, &format!("{level}: a detail albedo of 0.75 at strength 1 fading over 5 ..= 15 m: factor (GPU/expected) {} (within 0.01)", seen.join(", ")));
        // (the terrain wave) Detail::flow: a normal map of ribs across v, eight tiles on the plate.  After the time of a whole tile the picture is
        // the one of time 0 again, after half of one it is another; without a flow it never changes
        let mut b = Vec::new();
        for (flow, zeit) in [(0.25f32, 0.0f64), (0.25, 0.25), (0.25, 0.5), (0.0, 0.25)] {
            let Some(mut r) = t.res(Renderer::new(dev, &RendererDesc::new(Format::Rgba32Float)), "Renderer::new") else { return };
            let Some(mut s) = t.res(Scene::new(&r), "Scene::new") else { return };
            let px: Vec<u8> = (0..64u32).flat_map(|i| { let y = [128u8, 190, 218, 190, 128, 66, 38, 66][(i / 8) as usize]; [128, y, 230, 255] }).collect();
            let Some(tex) = t.res(r.add_texture(&TextureData { width: 8, height: 8, rgba: &px, srgb: false, nearest: false }), "texture") else { return };
            let mut d = Detail::new(8.0);
            d.normal = Some(TextureRef { texture: tex, sampling: render3d::Sampling::LINEAR });
            (d.fade, d.flow) = (fade, flow);
            let mut md = MaterialDesc::new(Material { roughness: 0.6, ..Material::color(0.5, 0.5, 0.5) });
            md.detail = Some(d);
            let Some(m) = t.res(r.add_material_desc(&md), "material") else { return };
            let Some(plate) = t.res(r.add_mesh(&plate().data()), "mesh") else { return };
            let _ = s.add(Instance { mesh: plate, material: m, transform: Transform { pos: [0.0, 0.0, -2.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.5, 0.5, 1.0] } });
            s.set_camera(&Camera::look_at([0.0; 3], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], 0.5, w as f64 / h as f64, 0.05, f64::INFINITY));
            s.set_sun(&Sun { direction: [0.0, 0.8, 0.6], color: [2.0; 3], ambient: [0.05; 3] });
            s.set_time(zeit);
            let Some(mut off) = t.res(Off::new(dev, w, h, Format::Rgba32Float), "target") else { return };
            let Some(img) = shot(t, dev, &mut off, &mut r, &mut s, "flow") else { return };
            b.push(floats(&img));
        }
        let weit = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
        let (halb, ganz, ohne) = (weit(&b[0], &b[1]), weit(&b[0], &b[2]), weit(&b[0], &b[3]));
        t.ok(halb > 0.05 && ganz < 0.002 && ohne < 1e-6, &format!("{level}: a detail that flows by half a tile {halb:.3} from the picture at rest, by a whole one {ganz:.5}; one that does not {ohne:.6}"));
        // the same waves lying flat, black, seen from close above them under a dark sky over a red ground: those that lean away mirror the
        // ground below the horizon; flowing ones are water, which has water beside it, and mirror the sky there
        let mut rot = Vec::new();
        for flow in [0.0f32, 0.25] {
            let Some(mut r) = t.res(Renderer::new(dev, &RendererDesc::new(Format::Rgba32Float)), "Renderer::new") else { return };
            let Some(mut s) = t.res(Scene::new(&r), "Scene::new") else { return };
            let px: Vec<u8> = (0..64u32).flat_map(|i| { let y = [128u8, 150, 160, 150, 128, 106, 96, 106][(i / 8) as usize]; [128, y, 250, 255] }).collect();
            let Some(tex) = t.res(r.add_texture(&TextureData { width: 8, height: 8, rgba: &px, srgb: false, nearest: false }), "texture") else { return };
            let mut d = Detail::new(4.0);
            d.normal = Some(TextureRef { texture: tex, sampling: render3d::Sampling::LINEAR });
            (d.fade, d.flow) = ([50.0, 60.0], flow);
            let mut md = MaterialDesc::new(Material { roughness: 0.1, ..Material::color(0.0, 0.0, 0.0) });
            md.detail = Some(d);
            let Some(m) = t.res(r.add_material_desc(&md), "material") else { return };
            let Some(plate) = t.res(r.add_mesh(&plate().data()), "mesh") else { return };
            let q = core::f32::consts::FRAC_1_SQRT_2;
            let _ = s.add(Instance { mesh: plate, material: m, transform: Transform { pos: [0.0, -0.3, -4.0], rot: [-q, 0.0, 0.0, q], scale: [3.0, 3.0, 1.0] } });
            s.set_camera(&Camera::look_at([0.0; 3], [0.0, -0.1, -1.0], [0.0, 1.0, 0.0], 0.5, w as f64 / h as f64, 0.05, f64::INFINITY));
            let _ = s.set_sky_light(Some(&SkyLight::new([0.0, 0.0, 0.2], [1.0, 0.0, 0.0])));
            let Some(mut off) = t.res(Off::new(dev, w, h, Format::Rgba32Float), "target") else { return };
            let Some(img) = shot(t, dev, &mut off, &mut r, &mut s, "water") else { return };
            // (from the plate's far edge towards the eye: plate all over)
            let f = floats(&img);
            rot.push((h * 2 / 5..h * 5 / 8).flat_map(|y| (w / 4..w * 3 / 4).map(move |x| ((y * w + x) * 4) as usize)).map(|i| f[i]).fold(0.0f32, f32::max));
        }
        t.ok(rot[0] > 0.05 && rot[1] < 0.6 * rot[0], &format!("{level}: waves seen flat mirror {:.3} of a red ground, flowing ones {:.3}", rot[0], rot[1]));
    });
}

pub fn sky(t: &mut T) {
    let (w, h) = (200u32, 200u32);
    on_levels(t, &mut |t, dev, level| {
        let Some(mut r) = t.res(Renderer::new(dev, &RendererDesc::new(Format::Rgba32Float)), "Renderer::new") else { return };
        let Some(mut s) = t.res(Scene::new(&r), "Scene::new") else { return };
        let Some(ballm) = t.res(r.add_mesh(&ball(48, 64).data()), "mesh") else { return };
        let Some(m) = t.res(r.add_material(&Material::color(1.0, 1.0, 1.0)), "material") else { return };
        let _ = s.add(Instance { mesh: ballm, material: m, transform: Transform::at([0.0; 3]) });
        // the camera looks along -z: the ball's top, bottom, and its side towards +x and -x
        s.set_camera(&Camera::look_at([0.0, 0.0, 4.0], [0.0; 3], [0.0, 1.0, 0.0], 0.6, 1.0, 0.05, f64::INFINITY));
        s.set_sun(&Sun { direction: [1.0, 0.3, 0.0], color: [0.0; 3], ambient: [0.0; 3] });
        s.set_tonemap(Tonemap::None);
        let mut sl = SkyLight::new([0.6, 0.7, 0.9], [0.2, 0.15, 0.1]);
        sl.glow = [0.3, 0.2, 0.1];
        if t.res(s.set_sky_light(Some(&sl)), "set_sky_light").is_none() {
            return;
        }
        let Some(mut off) = t.res(Off::new(dev, w, h, Format::Rgba32Float), "target") else { return };
        let Some(img) = shot(t, dev, &mut off, &mut r, &mut s, "sky") else { return };
        let img = floats(&img);
        let cam = Camera::look_at([0.0, 0.0, 4.0], [0.0; 3], [0.0, 1.0, 0.0], 0.6, 1.0, 0.05, f64::INFINITY);
        // a white rough ball: per pixel its point on the sphere (a ray from the eye), the sky light's irradiance at its
        // normal times what the specular lobe leaves, and the sky's radiance along the reflection times the lobe (the
        // split-sum's (A, B) bilinear from render3d's table, data like a texture; roughness 1, f0 0.04)
        let sh = |n: V| {
            let up = 0.5 + 0.5 * n[1];
            let side = 0.5 + 0.5 * n[0];
            [0, 1, 2].map(|k| sl.sky[k] as f64 * up + sl.ground[k] as f64 * (1.0 - up) + sl.glow[k] as f64 * side)
        };
        let ab = |nv: f64| {
            let x = nv.clamp(0.0, 1.0) * 31.0;
            let i = (x as usize).min(30);
            let fx = x - i as f64;
            let j = 30usize;
            let k = j * 32 + i;
            let d = render3d::DFG;
            let row = |k: usize| [d[k][0] as f64 + (d[k + 1][0] as f64 - d[k][0] as f64) * fx, d[k][1] as f64 + (d[k + 1][1] as f64 - d[k][1] as f64) * fx];
            let (a, b) = (row(k), row(k + 32));
            [a[0] + (b[0] - a[0]) * 1.0, a[1] + (b[1] - a[1]) * 1.0]
        };
        let (mut worst, mut n_px) = (0.0f64, 0u32);
        for y in 0..h {
            for x in 0..w {
                let d = pixel_ray(&cam, w, h, x as f64, y as f64);
                // |eye + t d| = 1
                let b = dot(cam.eye, d);
                let c = dot(cam.eye, cam.eye) - 1.0;
                let disc = b * b - c;
                if disc <= 0.0 {
                    continue;
                }
                let tt = -b - cpu::sqrt(disc);
                let n = norm(add(cam.eye, mul(d, tt)));
                let v = mul(d, -1.0);
                let nv = dot(n, v);
                // (away from the silhouette, where a pixel mixes the edge's triangles)
                if nv < 0.3 {
                    continue;
                }
                let r = sub(mul(n, 2.0 * nv), v);
                let e = sh(n);
                let l = sh(r);
                let f = ab(nv);
                let spec = 0.04 * f[0] + f[1];
                let i = ((y * w + x) * 4) as usize;
                for k in 0..3 {
                    let want = l[k] * spec + e[k] * (1.0 - spec);
                    worst = worst.max((img[i + k] as f64 / want - 1.0).abs());
                }
                n_px += 1;
            }
        }
        t.ok(n_px > 10_000 && worst <= 0.02,
             &format!("{level}: the sky light on a white rough ball against its hemispheres on the CPU (irradiance at the normal, radiance along the reflection): {n_px} pixels within {:.2} % (at most 2 %; the ball has facets)", worst * 100.0));
        // towards the sun's side brighter than away from it (the glow)
        let row = (h / 2) as usize;
        let l = img[(row * w as usize + (w as usize * 3) / 10) * 4] as f64;
        let rr = img[(row * w as usize + (w as usize * 7) / 10) * 4] as f64;
        t.ok(rr > l * 1.15, &format!("{level}: the side towards the sun's azimuth {rr:.3}, away from it {l:.3} (brighter by the glow)"));
    });
}

// ---------------------------------------------------------------- the look's switches

/// (GAME2, the terrain wave) Scene::set_mask_first: leaves with holes behind each other, one-sided, double-sided, mirrored, some between two
/// detail levels (the cross-fade's pattern), before and after balls: on each of look.wgsl's three paths the picture is the same to the
/// last bit whether they are drawn in one go or their coverage first
fn leaves(t: &mut T) {
    let (w, h) = (320u32, 180u32);
    on_levels(t, &mut |t, dev, level| {
        let Some(mut r) = t.res(Renderer::new(dev, &RendererDesc::new(Format::Rgba8Unorm)), "Renderer::new") else { return };
        let Some(mut s) = t.res(Scene::new(&r), "Scene::new") else { return };
        // a leaf: a disc with a soft edge, so that its coverage depends on where the texture is sampled
        let mut px = Vec::new();
        for y in 0..64i32 {
            for x in 0..64i32 {
                let d = ((2 * x - 63) * (2 * x - 63) + (2 * y - 63) * (2 * y - 63)) as f32 / 3969.0;
                px.extend([(90 + 2 * x) as u8, (180 - y) as u8, 60, ((1.35 - d) * 200.0).clamp(0.0, 255.0) as u8]);
            }
        }
        let made = (|| -> gpu::Result<()> {
            let tex = r.add_texture(&TextureData { width: 64, height: 64, rgba: &px, srgb: true, nearest: false })?;
            let mut stoffe = Vec::new();
            for double in [false, true] {
                let mut m = Material { roughness: 0.7, alpha_cutoff: Some(0.5), ..Material::color(1.0, 1.0, 1.0) };
                m.base_color_texture = Some(TextureRef { texture: tex, sampling: render3d::Sampling::LINEAR });
                let mut d = MaterialDesc::new(m);
                d.double_sided = double;
                stoffe.push(r.add_material_desc(&d)?);
            }
            let red = r.add_material(&Material::color(0.8, 0.2, 0.15))?;
            let (leaf, coarse, round) = (r.add_mesh(&plate().data())?, r.add_mesh(&cube().data())?, r.add_mesh(&ball(12, 18).data())?);
            r.set_lods(leaf, &[render3d::Lod { mesh: Some(coarse), below: 0.10 }])?;
            for k in 0..400u32 {
                let q = |n: u32| {
                    let mut x = (k * 8 + n + 1).wrapping_mul(2_654_435_761);
                    x = (x ^ x >> 15).wrapping_mul(2_246_822_519);
                    x = (x ^ x >> 13).wrapping_mul(3_266_489_917);
                    (x ^ x >> 16) as f64 / 4_294_967_296.0
                };
                let (sn, c) = cpu::sincos(3.1 * (q(3) - 0.5));
                let pos = [6.0 * (q(0) - 0.5), 3.4 * (q(1) - 0.5), -3.0 - 9.0 * q(2)];
                let g = (0.22 + 0.2 * q(4)) as f32;
                let (mesh, material) = if k % 25 == 0 { (round, red) } else { (leaf, stoffe[(k % 2) as usize]) };
                s.add(Instance { mesh, material, transform: Transform { pos, rot: [0.0, sn as f32, 0.0, c as f32], scale: [if k % 3 == 0 { -g } else { g }, g, g] } })?;
            }
            Ok(())
        })();
        if t.res(made, "leaves").is_none() {
            return;
        }
        s.set_lod_fade(0.5);
        s.set_sun(&crate::tests::sun_of());
        s.set_camera(&Camera::look_at([0.0; 3], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], 0.8, w as f64 / h as f64, 0.05, f64::INFINITY));
        let Some(mut off) = t.res(Off::new(dev, w, h, Format::Rgba8Unorm), "target") else { return };
        let _ = s.set_shadows(Some(&Shadows { cascades: 2, size: 512, distance: 20.0, ..Shadows::DEFAULT }));
        let _ = s.set_sky_light(Some(&SkyLight::new([0.5, 0.6, 0.8], [0.3, 0.3, 0.25])));
        for (path, name) in [(1, "plain"), (2, "HDR"), (3, "HDR and occlusion")] {
            if path == 2 {
                let _ = s.set_bloom(Some(&Bloom::new(0.2)));
            }
            if path == 3 {
                let _ = s.set_ao(Some(&Ao::new(0.6)));
            }
            s.set_mask_first(false);
            let Some(one) = shot(t, dev, &mut off, &mut r, &mut s, "leaves in one go") else { return };
            s.set_mask_first(true);
            let Some(two) = shot(t, dev, &mut off, &mut r, &mut s, "leaves, coverage first") else { return };
            let (n, m) = diff(&one, &two);
            let green = one.chunks_exact(4).filter(|p| p[1] > p[0].saturating_add(10) && p[1] > p[2].saturating_add(10)).count();
            t.ok(n == 0 && green > 8000 && s.look_path() == path && s.mask_first(), &format!("{level}: leaves behind each other ({name}, path {}): {n} pixels differ (by up to {m}) with their coverage drawn first; {green} pixels of leaves", s.look_path()));
        }
    });
}

pub fn look(t: &mut T) {
    leaves(t);
    on_levels(t, &mut |t, dev, level| {
        // features on and off again: the old picture byte for byte (Rgba8Unorm with the shader's sRGB)
        let Some(mut r) = t.res(Renderer::new(dev, &RendererDesc::new(Format::Rgba8Unorm)), "Renderer::new") else { return };
        let Some(mut s) = t.res(Scene::new(&r), "Scene::new") else { return };
        let (blocks, eye, at) = {
            let sc = ao_scenes();
            (sc[2].1.clone(), sc[2].2, sc[2].3)
        };
        if t.res(blocks_in(&mut r, &mut s, &blocks), "blocks").is_none() {
            return;
        }
        s.set_camera(&Camera::look_at(eye, at, [0.0, 1.0, 0.0], 0.9, 16.0 / 9.0, 0.05, f64::INFINITY));
        let _ = s.set_shadows(Some(&Shadows { cascades: 2, size: 1024, ..Shadows::DEFAULT }));
        let Some(mut off) = t.res(Off::new(dev, 320, 180, Format::Rgba8Unorm), "target") else { return };
        let Some(before) = shot(t, dev, &mut off, &mut r, &mut s, "before") else { return };
        let _ = s.set_ao(Some(&Ao::new(1.0)));
        let _ = s.set_soft_shadows(Some(&SoftShadows::new(0.03)));
        let _ = s.set_bloom(Some(&Bloom::new(0.3)));
        let _ = s.set_sky_light(Some(&SkyLight::new([0.5, 0.6, 0.8], [0.2, 0.2, 0.2])));
        let _ = s.set_auto_exposure(Some(&AutoExposure::new(0.18)));
        let Some(mid) = shot(t, dev, &mut off, &mut r, &mut s, "with everything") else { return };
        let path = s.look_path();
        let _ = s.set_ao(None);
        let _ = s.set_soft_shadows(None);
        let _ = s.set_bloom(None);
        let _ = s.set_sky_light(None);
        let _ = s.set_auto_exposure(None);
        let Some(after) = shot(t, dev, &mut off, &mut r, &mut s, "after") else { return };
        let (n, _) = diff(&before, &after);
        let (m, _) = diff(&before, &mid);
        t.ok(n == 0 && m > 1000 && path == 3 && s.look_path() == 0,
             &format!("{level}: with every feature on the picture changes ({m} pixels, path {path}); off again it is the old one ({n} pixels differ, path {})", s.look_path()));
        // the renderer makes a variant's pipelines as the scene's lists need them: on again, then instances that need others
        // (blended, double-sided with a cutoff, mirrored), each drawn
        let _ = s.set_ao(Some(&Ao::new(1.0)));
        let _ = s.set_bloom(Some(&Bloom::new(0.3)));
        let Some(again) = shot(t, dev, &mut off, &mut r, &mut s, "on again") else { return };
        let more = (|| -> gpu::Result<()> {
            let mesh = r.add_mesh(&cube().data())?;
            let mut glass = Material::color(0.2, 0.5, 0.9);
            glass.base_color[3] = 0.5;
            let mut gd = MaterialDesc::new(glass);
            gd.blend = true;
            let mut cut = Material::color(0.9, 0.3, 0.2);
            cut.alpha_cutoff = Some(0.5);
            let mut cd = MaterialDesc::new(cut);
            cd.double_sided = true;
            let glass = r.add_material_desc(&gd)?;
            let cut = r.add_material_desc(&cd)?;
            let plain = r.add_material(&Material::color(0.3, 0.8, 0.3))?;
            let place = |x: f64, k: f32| Transform { pos: [at[0] + x, 0.3, at[2] + 1.4], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.3 * k, 0.3, 0.3] };
            s.add(Instance { mesh, material: glass, transform: place(-0.9, 1.0) })?;
            s.add(Instance { mesh, material: cut, transform: place(0.0, 1.0) })?;
            s.add(Instance { mesh, material: plain, transform: place(0.9, -1.0) })?;
            Ok(())
        })();
        if t.res(more, "instances that need other pipelines").is_none() {
            return;
        }
        let Some(with) = shot(t, dev, &mut off, &mut r, &mut s, "with them") else { return };
        let (k, _) = diff(&again, &with);
        t.ok(k > 600, &format!("{level}: a blended, a double-sided and a mirrored instance after the first frames: their pipelines made then, {k} pixels drawn"));
        // refusals
        let bad: [(&str, bool); 9] = [
            ("Ao radius 0", s.set_ao(Some(&Ao::new(0.0))).is_err()),
            ("Ao 9 steps", s.set_ao(Some(&{
                let mut a = Ao::new(1.0);
                a.steps = 9;
                a
            })).is_err()),
            ("SoftShadows 40 taps", s.set_soft_shadows(Some(&soft_with(0.01, 40, 12, 24.0, 0.1))).is_err()),
            ("SoftShadows blend 0.6", s.set_soft_shadows(Some(&soft_with(0.01, 16, 12, 24.0, 0.6))).is_err()),
            ("Bloom knee above threshold", s.set_bloom(Some(&bloom_with(1.0, 2.0, 0.2, 0.7, 5))).is_err()),
            ("AutoExposure min above max", s.set_auto_exposure(Some(&auto_with(0.18, 2.0, 1.0, 3.0, 1.5))).is_err()),
            ("SkyLight negative", s.set_sky_light(Some(&SkyLight::new([-1.0; 3], [0.0; 3]))).is_err()),
            ("Lut of 7 colours", Lut::new(2, vec![[0.0; 3]; 7]).is_err()),
            ("Detail fade backwards", {
                let mut d = Detail::new(4.0);
                d.fade = [10.0, 5.0];
                let mut md = MaterialDesc::new(Material::color(1.0, 1.0, 1.0));
                md.detail = Some(d);
                r.add_material_desc(&md).is_err()
            }),
        ];
        let failed: Vec<&str> = bad.iter().filter(|b| !b.1).map(|b| b.0).collect();
        t.ok(failed.is_empty(), &format!("{level}: {} of {} refused ({})", bad.len() - failed.len(), bad.len(), if failed.is_empty() { String::from("all") } else { failed.join(", ") }));
        // ambient occlusion needs a depth buffer that can be read
        let _ = s.set_ao(Some(&Ao::new(1.0)));
        if t.res(s.prepare(&mut r), "prepare").is_some() {
            let Some(depth) = t.res(dev.create_texture(&TextureDesc::d2(320, 180, Format::Depth32Float, TextureUsage::DEPTH_TARGET)), "depth") else { return };
            let Some(mut e) = t.res(dev.encoder(), "encoder") else { return };
            let ca = ColorAttachment { view: off.color.view(), load: Load::Clear, clear: CLEAR, store: true, before: Layout::CopySrc, after: Layout::CopySrc };
            let da = DepthAttachment { view: depth.view(), load: Load::Clear, clear: render3d::DEPTH_CLEAR, store: false, before: Layout::Undefined, after: Layout::DepthTarget };
            t.ok(matches!(r.record(&mut e, &s, ca, Some(da)), Err(GpuError::Invalid(_))), &format!("{level}: ambient occlusion with a depth attachment that cannot be sampled: Invalid"));
        }
    });
}

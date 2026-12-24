// terraintest -- (GAME2 wave 1c) lib/geom's heightfields and render3d's terrain (geometry clipmaps), against references of
// their own:
//
//   landscape   (no GPU) Heightfield: the bilinear height and normal against corner weights written out and finite
//               differences, the triangles' surface against the mesh of the region (its triangles found by search), the
//               halving against a tent filter of its own; the test landscape's features and its checksum (the same on
//               every target: Windows, Linux, macOS, the browser and Node)
//   terrain     the clipmap drawn against a reference of its own on the CPU (RefClip: the windows, the pieces' surface with
//               the morph, rays through the levels' cells): colours (the layers' weights) and depth at eye height, from
//               above and straight down; no clear colour where the rays meet the terrain (cracks between the levels); the
//               heights the GPU holds (read back) and draws (an orthographic depth image) against the source; a flight
//               with frame-to-frame differences of the heights (popping); the same image at the origin, 10 km and 1e7 away;
//               the sun's shadows on the terrain and of boxes on it against exact shadow rays; Voll against Basis; a
//               window moving by whole steps sends only its strips; invalidated regions; what is refused
//
// Pictures (--terrain-shots DIR) and the measurement (--bench-terrain) are at the end.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use geom::height::{Heightfield, Landscape};
use gpu::*;
use render3d::{Camera, Material, MaterialDesc, MaterialId, Renderer, Scene, Sun, TerrainDesc, TerrainLayer, TerrainSource, Toon};
#[cfg(not(target_arch = "wasm32"))]
use render3d::{RendererDesc, Tonemap};

use crate::common::*;
use crate::cpu::{self, RefCamera};
#[cfg(not(target_arch = "wasm32"))]
use crate::tests::{T, on_levels, out, read_depth, setup, shot_clear};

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
fn floor(x: f64) -> f64 {
    let t = x as i64 as f64;
    if t > x { t - 1.0 } else { t }
}

// ---------------------------------------------------------------- sources

/// a level's sample (height, weights), the same for the GPU (through Fed) and the reference
pub trait Samples {
    fn sample(&self, k: u32, x: i64, z: i64) -> (f32, [u8; 4]);
    /// above every sample (rays going up beyond it meet nothing)
    fn top(&self) -> f64;
    /// (the terrain wave) the land's own colour there, 128: none
    fn tint(&self, _k: u32, _x: i64, _z: i64) -> [u8; 4] {
        [128; 4]
    }
}

/// a Samples as render3d's TerrainSource
pub struct Fed<'a>(pub &'a dyn Samples);

impl TerrainSource for Fed<'_> {
    fn samples(&self, level: u32, x0: i64, z0: i64, w: u32, h: u32, heights: &mut [f32], weights: &mut [[u8; 4]]) {
        for j in 0..h as usize {
            for i in 0..w as usize {
                let (hh, ww) = self.0.sample(level, x0 + i as i64, z0 + j as i64);
                heights[j * w as usize + i] = hh;
                weights[j * w as usize + i] = ww;
            }
        }
    }
    fn tints(&self, level: u32, x0: i64, z0: i64, w: u32, h: u32, tints: &mut [[u8; 4]]) {
        for j in 0..h as usize {
            for i in 0..w as usize {
                tints[j * w as usize + i] = self.0.tint(level, x0 + i as i64, z0 + j as i64);
            }
        }
    }
}

/// a land with colours of its own: fields of 13 m, each a tint by its place, over another source
pub struct Tinted<'a>(pub &'a dyn Samples, pub Option<[u8; 3]>);

impl Samples for Tinted<'_> {
    fn sample(&self, k: u32, x: i64, z: i64) -> (f32, [u8; 4]) {
        self.0.sample(k, x, z)
    }
    fn top(&self) -> f64 {
        self.0.top()
    }
    fn tint(&self, k: u32, x: i64, z: i64) -> [u8; 4] {
        if let Some([r, g, b]) = self.1 {
            return [r, g, b, 128];
        }
        let (a, b) = (div_floor(x << k, 13), div_floor(z << k, 13));
        let h = (a as u32).wrapping_mul(0x9e37_79b1) ^ (b as u32).wrapping_mul(0x85eb_ca77);
        let h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
        // (30 ..= 157: no channel of PRIMARY goes over 1)
        let c = |s: u32| 30 + (h >> s & 127) as u8;
        [c(3), c(11), c(19), 7]
    }
}

/// a heightfield and its halvings: level k of the terrain is the k-th (beyond the last, its samples spread out)
pub struct Pyramid {
    pub levels: Vec<Heightfield>,
    top: f64,
}

impl Pyramid {
    pub fn new(hf: Heightfield) -> Pyramid {
        let top = hf.heights().iter().fold(f32::MIN, |a, &b| a.max(b)) as f64;
        let mut levels = vec![hf];
        while let Some(d) = levels.last().and_then(|l| l.downsampled()) {
            levels.push(d);
        }
        Pyramid { levels, top }
    }
}

impl Samples for Pyramid {
    fn sample(&self, k: u32, x: i64, z: i64) -> (f32, [u8; 4]) {
        let kk = (k as usize).min(self.levels.len() - 1);
        let sh = k as usize - kk;
        let hf = &self.levels[kk];
        let (i, j) = (x << sh, z << sh);
        (hf.at(i, j) as f32, [hf.weight_at(i, j, 0), hf.weight_at(i, j, 1), hf.weight_at(i, j, 2), hf.weight_at(i, j, 3)])
    }
    fn top(&self) -> f64 {
        self.top
    }
}

/// rough ground for the morph and the cracks: value noise of 24 and 5 m, metres high, the layers by height and noise;
/// level k is the finest's samples spread out (point samples)
pub struct Rough {
    pub seed: u32,
    pub amp: f64,
}

impl Samples for Rough {
    fn sample(&self, k: u32, x: i64, z: i64) -> (f32, [u8; 4]) {
        let (fx, fz) = ((x << k) as f64, (z << k) as f64);
        let n = geom::height::noise2;
        let h = self.amp * (n(fx / 24.0, fz / 24.0, self.seed) + 0.35 * n(fx / 5.0, fz / 5.0, self.seed ^ 7)) + 0.02 * fx;
        let a = n(fx / 17.0, fz / 17.0, self.seed ^ 11);
        let b = |v: f64| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let w = [b(0.5 + a), b(0.5 - a), b(h / self.amp - 0.3), b(0.4 - h / self.amp)];
        (h as f32, w)
    }
    fn top(&self) -> f64 {
        self.amp * 1.4 + 0.02 * 1e6
    }
}

// ---------------------------------------------------------------- the reference clipmap

/// the terrain as its description says, on the CPU in f64: its own windows for the camera, the pieces' vertices with the
/// morph, the cells' two triangles split along (x, z) - (x + 1, z + 1)
pub struct RefClip<'a> {
    o: V,
    s0: f64,
    s: i64,
    n: usize,
    start: f64,
    width: f64,
    pub starts: Vec<[i64; 2]>,
    cam: [f64; 2],
    src: &'a dyn Samples,
    /// (break test of the reference) the morph switched off: only the window's edge goes over
    pub morph: bool,
    /// per level its window's (S + 1)^2 vertices and per cell the highest of its four corners (made by `fill`)
    verts: Vec<Vec<RefVertex>>,
    tops: Vec<Vec<f64>>,
}

/// a vertex of the reference: its place (world), slopes (dh/dx, dh/dz), weights 0 ..= 1
#[derive(Clone, Copy)]
struct RefVertex {
    p: V,
    g: [f64; 2],
    w: [f64; 4],
    c: V,
}

/// where a ray meets the reference: its parameter, place, level, slopes and weights there
#[derive(Clone, Copy)]
pub struct RefHit {
    pub t: f64,
    pub p: V,
    pub level: usize,
    pub g: [f64; 2],
    pub w: [f64; 4],
    /// the land's own colour, 1: none
    pub c: V,
}

fn div_floor(a: i64, b: i64) -> i64 {
    let q = a / b;
    if a % b != 0 && a < 0 { q - 1 } else { q }
}

impl<'a> RefClip<'a> {
    pub fn new(d: &TerrainDesc, cam: V, src: &'a dyn Samples) -> RefClip<'a> {
        let m = d.block as i64;
        let s = 4 * m + 2;
        // level 0: the camera within [2M, 2M + 2) cells of the start (even); level k + 1: the even start at or below the
        // finer one's halved minus M
        let c0 = [(cam[0] - d.origin[0]) / d.spacing, (cam[2] - d.origin[2]) / d.spacing];
        let even = |v: f64| 2 * floor((v - 2.0 * m as f64) / 2.0) as i64;
        let mut e = [even(c0[0]), even(c0[1])];
        let mut starts = Vec::new();
        for _ in 0..d.levels {
            starts.push(e);
            e = [2 * div_floor(e[0] / 2 - m, 2), 2 * div_floor(e[1] / 2 - m, 2)];
        }
        let w = if d.morph == 0 { (d.block / 2).max(2) } else { d.morph } as f64;
        let mut r = RefClip { o: d.origin, s0: d.spacing, s, n: d.levels as usize, start: 2.0 * m as f64 - w, width: w - 1.0, starts, cam: [cam[0], cam[2]], src, morph: true,
                              verts: Vec::new(), tops: Vec::new() };
        r.fill();
        r
    }

    /// (the morph switched off)
    pub fn without_morph(mut self) -> RefClip<'a> {
        self.morph = false;
        self.fill();
        self
    }

    /// every window's vertices and its cells' highest points
    fn fill(&mut self) {
        let row = (self.s + 1) as usize;
        self.verts.clear();
        self.tops.clear();
        for k in 0..self.n {
            let e = self.starts[k];
            let mut v = Vec::with_capacity(row * row);
            for z in 0..row as i64 {
                for x in 0..row as i64 {
                    v.push(self.compute(k, e[0] + x, e[1] + z));
                }
            }
            let mut tops = Vec::with_capacity((row - 1) * (row - 1));
            for z in 0..row - 1 {
                for x in 0..row - 1 {
                    let a = z * row + x;
                    tops.push(v[a].p[1].max(v[a + 1].p[1]).max(v[a + row].p[1]).max(v[a + row + 1].p[1]));
                }
            }
            self.verts.push(v);
            self.tops.push(tops);
        }
    }

    fn sk(&self, k: usize) -> f64 {
        self.s0 * (1u64 << k) as f64
    }

    fn alpha(&self, k: usize, x: i64, z: i64) -> f64 {
        if k + 1 >= self.n {
            return 0.0;
        }
        let e = self.starts[k];
        let (lx, lz) = (x - e[0], z - e[1]);
        if lx <= 0 || lz <= 0 || lx >= self.s || lz >= self.s {
            return 1.0;
        }
        if !self.morph {
            return 0.0;
        }
        let sk = self.sk(k);
        let c = [(self.cam[0] - self.o[0]) / sk - e[0] as f64, (self.cam[1] - self.o[2]) / sk - e[1] as f64];
        let d = (lx as f64 - c[0]).abs().max((lz as f64 - c[1]).abs());
        ((d - self.start) / self.width).clamp(0.0, 1.0)
    }

    fn raw(&self, k: usize, x: i64, z: i64) -> (f64, [f64; 2], [f64; 4], V) {
        let h = |a: i64, b: i64| self.src.sample(k as u32, a, b).0 as f64;
        let (hh, w) = self.src.sample(k as u32, x, z);
        let sk = self.sk(k);
        let g = [(h(x + 1, z) - h(x - 1, z)) / (2.0 * sk), (h(x, z + 1) - h(x, z - 1)) / (2.0 * sk)];
        let c = self.src.tint(k as u32, x, z);
        (hh as f64, g, w.map(|v| v as f64 / 255.0), [c[0], c[1], c[2]].map(|v| v as f64 / 128.0))
    }

    /// a vertex of level k's window (made by fill)
    fn vertex(&self, k: usize, x: i64, z: i64) -> RefVertex {
        let e = self.starts[k];
        let row = self.s + 1;
        self.verts[k][((z - e[1]) * row + (x - e[0])) as usize]
    }

    fn compute(&self, k: usize, x: i64, z: i64) -> RefVertex {
        let (mut h, mut g, mut w, mut c) = self.raw(k, x, z);
        let a = self.alpha(k, x, z);
        if a > 0.0 {
            let (cx, cz) = (div_floor(x, 2), div_floor(z, 2));
            let (ex, ez) = (cx + (x - 2 * cx), cz + (z - 2 * cz));
            let (h1, g1, w1, c1) = self.raw(k + 1, cx, cz);
            let (h2, g2, w2, c2) = self.raw(k + 1, ex, ez);
            for i in 0..3 {
                c[i] = c[i] * (1.0 - a) + 0.5 * (c1[i] + c2[i]) * a;
            }
            h = h * (1.0 - a) + 0.5 * (h1 + h2) * a;
            for i in 0..2 {
                g[i] = g[i] * (1.0 - a) + 0.5 * (g1[i] + g2[i]) * a;
            }
            for i in 0..4 {
                w[i] = w[i] * (1.0 - a) + 0.5 * (w1[i] + w2[i]) * a;
            }
        }
        let sk = self.sk(k);
        RefVertex { p: [self.o[0] + x as f64 * sk, self.o[1] + h, self.o[2] + z as f64 * sk], g, w, c }
    }

    /// the finest level whose window holds (x, z) (world), None beyond the last
    fn owner(&self, x: f64, z: f64) -> Option<usize> {
        (0..self.n).find(|&k| {
            let (e, sk) = (self.starts[k], self.sk(k));
            let (lx, lz) = ((x - self.o[0]) / sk - e[0] as f64, (z - self.o[2]) / sk - e[1] as f64);
            lx >= 0.0 && lz >= 0.0 && lx < self.s as f64 && lz < self.s as f64
        })
    }

    /// the first meeting of the ray from `eye` along `d` (any length; t counts in units of d) after tmin with the surface
    pub fn trace(&self, eye: V, d: V, tmin: f64, tmax: f64) -> Option<RefHit> {
        let top = self.src.top() + self.o[1];
        let flat = cpu::sqrt(d[0] * d[0] + d[2] * d[2]);
        let mut t = tmin;
        let mut guard = 0;
        while t <= tmax && guard < 64 {
            guard += 1;
            let p = add(eye, mul(d, t));
            if d[1] >= 0.0 && p[1] > top {
                return None;
            }
            // which level owns the point: a hair along the ray, so that a point on a border takes the cell ahead
            let nudge = if flat > 0.0 { 1e-6 * self.s0 / flat } else { 0.0 };
            let q = add(p, mul(d, nudge));
            let k = self.owner(q[0], q[2])?;
            let sk = self.sk(k);
            let mut ix = floor((q[0] - self.o[0]) / sk) as i64;
            let mut iz = floor((q[2] - self.o[2]) / sk) as i64;
            loop {
                // the cell's exit along x and z
                let ex = if d[0] > 0.0 { (self.o[0] + (ix + 1) as f64 * sk - eye[0]) / d[0] } else if d[0] < 0.0 { (self.o[0] + ix as f64 * sk - eye[0]) / d[0] } else { f64::INFINITY };
                let ez = if d[2] > 0.0 { (self.o[2] + (iz + 1) as f64 * sk - eye[2]) / d[2] } else if d[2] < 0.0 { (self.o[2] + iz as f64 * sk - eye[2]) / d[2] } else { f64::INFINITY };
                let te = ex.min(ez);
                // over the cell the ray stays above its highest corner: nothing to meet (a margin for the rounding)
                let e = self.starts[k];
                let top_c = self.tops[k][((iz - e[1]) * self.s + (ix - e[0])) as usize];
                let lowest = (eye[1] + d[1] * t).min(eye[1] + d[1] * te.min(tmax));
                if !(lowest > top_c + 1e-6 * top_c.abs().max(1.0)) || flat == 0.0 {
                    if let Some(h) = self.cell_hit(k, ix, iz, eye, d, t - 1e-9 * t.abs().max(1.0)) {
                        return (h.t <= tmax).then_some(h);
                    }
                }
                if flat == 0.0 {
                    return None;
                }
                if te > tmax {
                    return None;
                }
                if ex <= ez {
                    ix += if d[0] > 0.0 { 1 } else { -1 };
                }
                if ez <= ex {
                    iz += if d[2] > 0.0 { 1 } else { -1 };
                }
                t = te;
                let pe = add(eye, mul(d, te));
                if d[1] >= 0.0 && pe[1] > top {
                    return None;
                }
                // the next cell's middle: still this level's (inside its window, outside the finer one)?
                let (mx, mz) = (self.o[0] + (ix as f64 + 0.5) * sk, self.o[2] + (iz as f64 + 0.5) * sk);
                if self.owner(mx, mz) != Some(k) {
                    break;
                }
            }
        }
        None
    }

    /// the ray against the two triangles of cell (ix, iz) of level k
    fn cell_hit(&self, k: usize, ix: i64, iz: i64, eye: V, d: V, tmin: f64) -> Option<RefHit> {
        let v00 = self.vertex(k, ix, iz);
        let v10 = self.vertex(k, ix + 1, iz);
        let v01 = self.vertex(k, ix, iz + 1);
        let v11 = self.vertex(k, ix + 1, iz + 1);
        let mut best: Option<RefHit> = None;
        for tri in [[v00, v11, v10], [v00, v01, v11]] {
            if let Some((t, b1, b2)) = meet(eye, d, tri[0].p, tri[1].p, tri[2].p) {
                if t >= tmin && best.is_none_or(|h| t < h.t) {
                    let b0 = 1.0 - b1 - b2;
                    let g = [b0 * tri[0].g[0] + b1 * tri[1].g[0] + b2 * tri[2].g[0], b0 * tri[0].g[1] + b1 * tri[1].g[1] + b2 * tri[2].g[1]];
                    let mut w = [0.0; 4];
                    for (i, wi) in w.iter_mut().enumerate() {
                        *wi = b0 * tri[0].w[i] + b1 * tri[1].w[i] + b2 * tri[2].w[i];
                    }
                    let c = add(add(mul(tri[0].c, b0), mul(tri[1].c, b1)), mul(tri[2].c, b2));
                    best = Some(RefHit { t, p: add(eye, mul(d, t)), level: k, g, w, c });
                }
            }
        }
        best
    }

    /// the surface straight under (x, z) (world): the ray from high above
    pub fn under(&self, x: f64, z: f64) -> Option<RefHit> {
        let top = self.src.top() + self.o[1] + 10.0;
        self.trace([x, top, z], [0.0, -1.0, 0.0], 0.0, 1e7)
    }

    pub fn height(&self, x: f64, z: f64) -> Option<f64> {
        self.under(x, z).map(|h| h.p[1])
    }
}

/// Moeller-Trumbore, both sides: (t, b1, b2) with the point a + b1 (b - a) + b2 (c - a)
fn meet(o: V, d: V, a: V, b: V, c: V) -> Option<(f64, f64, f64)> {
    let (e1, e2) = (sub(b, a), sub(c, a));
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det.abs() < 1e-300 {
        return None;
    }
    let inv = 1.0 / det;
    let s = sub(o, a);
    let u = dot(s, p) * inv;
    let eps = 1e-12;
    if u < -eps || u > 1.0 + eps {
        return None;
    }
    let q = cross(s, e1);
    let v = dot(d, q) * inv;
    if v < -eps || u + v > 1.0 + eps {
        return None;
    }
    Some((dot(e2, q) * inv, u, v))
}

// ---------------------------------------------------------------- scenes

/// the layers' colours of the flat look (one per layer, far apart)
const PRIMARY: [[f32; 3]; 4] = [[0.85, 0.1, 0.1], [0.1, 0.8, 0.15], [0.1, 0.15, 0.85], [0.55, 0.55, 0.5]];

/// a sun whose light on a white face with the flat look (one band) and its ambient makes exactly 1: the image shows the
/// blended base colour as it is
fn flat_sun() -> Sun {
    Sun { direction: [0.3, 0.8, 0.5], color: [0.7 * core::f32::consts::PI; 3], ambient: [0.3; 3] }
}

/// four materials of the layers: the cartoon look with `bands`
fn layer_materials(r: &mut Renderer, colors: &[[f32; 3]; 4], bands: u32) -> gpu::Result<[MaterialId; 4]> {
    let mut out = [MaterialId(0); 4];
    for (k, c) in colors.iter().enumerate() {
        let mut d = MaterialDesc::new(Material::color(c[0], c[1], c[2]));
        d.toon = Some(Toon::new(bands));
        out[k] = r.add_material_desc(&d)?;
    }
    Ok(out)
}

/// a description: block m, n levels, 1 m, the four layers (uv over 8 m)
fn desc_of(m: u32, n: u32, mats: &[MaterialId; 4], origin: V) -> TerrainDesc {
    let mut d = TerrainDesc::new(TerrainLayer::new(mats[0], 8.0));
    d.block = m;
    d.levels = n;
    d.origin = origin;
    for k in 1..4 {
        d.layers[k] = Some(TerrainLayer::new(mats[k], 8.0));
    }
    d
}

/// the reference camera of a camera
fn ref_cam(c: &Camera) -> RefCamera {
    match c.ortho {
        Some(h) => RefCamera::ortho(c.eye, c.forward, c.up, h, c.aspect, c.near, c.far),
        None => RefCamera::new(c.eye, c.forward, c.up, c.fov_y, c.aspect, c.near, c.far),
    }
}

/// an image of the flat look against the reference: colours (the weights), depth, clear colour where it meets the terrain
struct Flat {
    terrain: u32,
    /// pixels per level the rays meet
    per_level: [u32; 16],
    edges: u32,
    /// pixels that show the surface within half a pixel of their centre (an edge the rays' samples missed)
    slivers: u32,
    wrong: u32,
    worst: u8,
    holes: u32,
    depth_bad: u32,
    depth_worst: f64,
    first_wrong: Option<(u32, u32, [u8; 3], [u8; 3])>,
}

impl Flat {
    fn text(&self) -> String {
        let fw = self.first_wrong.map_or(String::new(), |(x, y, g, e)| format!(", first at ({x}, {y}): {g:?} instead of {e:?}"));
        let last = self.per_level.iter().rposition(|&n| n > 0).map_or(0, |k| k + 1);
        let levels: Vec<String> = self.per_level[..last].iter().map(|n| format!("{n}")).collect();
        format!("{} terrain pixels (by level {}), {} at edges, {} slivers, {} wrong (largest difference {}), {} with the clear colour, depth {} off (largest {:.2} of what is allowed: 2e-5, a mm along grazing rays and the snapping of corners to 1/256 pixel more){fw}",
                self.terrain, levels.join(" / "), self.edges, self.slivers, self.wrong, self.worst, self.holes, self.depth_bad, self.depth_worst)
    }
}

fn expected_flat(h: &RefHit, colors: &[[f32; 3]; 4], sharp: f64) -> [u8; 3] {
    let mut w = h.w.map(|v| v.max(0.0));
    let top = w.iter().fold(0.0f64, |a, &b| a.max(b));
    w = w.map(|v| (v - top * sharp).max(0.0));
    let s: f64 = w.iter().sum();
    w = if s > 0.0 { w.map(|v| v / s) } else { [1.0, 0.0, 0.0, 0.0] };
    let mut c = [0.0; 3];
    for (k, wk) in w.iter().enumerate() {
        for i in 0..3 {
            c[i] += wk * colors[k][i] as f64 * h.c[i];
        }
    }
    c.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
}

fn compare_flat(rc: &RefClip, cam: &RefCamera, w: u32, h: u32, img: &[u8], depth: Option<&[f32]>, colors: &[[f32; 3]; 4], tol: u8) -> Flat {
    let mut f = Flat { terrain: 0, per_level: [0; 16], edges: 0, slivers: 0, wrong: 0, worst: 0, holes: 0, depth_bad: 0, depth_worst: 0.0, first_wrong: None };
    let (near, far) = cam.span();
    let o = 1.0 / 64.0;
    for y in 0..h {
        for x in 0..w {
            let ray = |dx: f64, dy: f64| {
                let (px, py) = (x as f64 + 0.5 + dx, y as f64 + 0.5 + dy);
                rc.trace(cam.origin(px, py, w, h), cam.ray(px, py, w, h), near, far)
            };
            let c = ray(0.0, 0.0);
            let subs = [ray(-o, -o), ray(o, -o), ray(-o, o), ray(o, o)];
            let at = ((y * w + x) * 4) as usize;
            let g = [img[at], img[at + 1], img[at + 2]];
            let all = c.is_some() && subs.iter().all(|s| s.is_some());
            let none = c.is_none() && subs.iter().all(|s| s.is_none());
            let Some(hc) = c else {
                continue;
            };
            f.terrain += 1;
            f.per_level[hc.level.min(15)] += 1;
            // an edge: some rays miss, or meet the terrain at very different depths (a ridge before the land behind it)
            let edge = !all || none || subs.iter().flatten().any(|s| (s.t - hc.t).abs() > 0.01 * hc.t + 0.05);
            if all && g == CLEAR8 {
                f.holes += 1;
            }
            if edge {
                f.edges += 1;
                continue;
            }
            let got_depth = depth.map(|dd| dd[(y * w + x) as usize] as f64);
            // the colour and depth of a meeting against the pixel's: (colour off by more than tol, depth beyond what is allowed)
            let judge = |hit: &RefHit, dx: f64, dy: f64| -> (u8, f64) {
                let e = expected_flat(hit, colors, 0.0);
                let dev = (0..3).map(|i| g[i].abs_diff(e[i])).max().unwrap_or(0);
                let Some(got) = got_depth else { return (dev, 0.0) };
                let want = cam.depth(hit.t);
                let rel = (got - want).abs() / want.abs().max(1e-30);
                // a surface off by 1 mm (what f32 positions round to, far out) moves the meeting along a grazing ray by 1 mm
                // over the sine of the angle between them; and the GPU snaps corners to 1/256 pixel: the depth may move by
                // what it changes over a fraction of a pixel, measured by the rays 1/64 pixel off the centre (their spread
                // spans 1/32 pixel)
                let d = cam.ray(x as f64 + 0.5 + dx, y as f64 + 0.5 + dy, w, h);
                let n = cpu::norm([-hit.g[0], 1.0, -hit.g[1]]);
                let sin = (dot(n, d) / cpu::sqrt(dot(d, d))).abs().max(1e-3);
                let spread = subs.iter().flatten().fold(0.0f64, |a, s| a.max((s.t - hc.t).abs()));
                let allowed = 2e-5 + (1e-3 / sin + 0.5 * spread) / hit.t.abs().max(1e-3);
                (dev, rel / allowed)
            };
            let (dev, depth_ratio) = judge(&hc, 0.0, 0.0);
            if dev <= tol && depth_ratio <= 1.0 {
                f.worst = f.worst.max(dev);
                f.depth_worst = f.depth_worst.max(depth_ratio);
                continue;
            }
            // a steep place or a sliver: the colour and depth lie within what the surface shows within half a pixel of the
            // centre (the rays at the centre and half a pixel around it; where a grazing surface's colour changes fast the
            // GPU's snapping of corners shifts what a pixel shows); allowed rarely
            let mut lo = [255u8; 3];
            let mut hi = [0u8; 3];
            let (mut dlo, mut dhi) = (f64::MAX, f64::MIN);
            for &(dx, dy) in &[(0.0, 0.0), (-0.5, 0.0), (0.5, 0.0), (0.0, -0.5), (0.0, 0.5), (-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)] {
                if let Some(hn) = ray(dx, dy) {
                    let e = expected_flat(&hn, colors, 0.0);
                    for i in 0..3 {
                        lo[i] = lo[i].min(e[i]);
                        hi[i] = hi[i].max(e[i]);
                    }
                    let dv = cam.depth(hn.t);
                    dlo = dlo.min(dv);
                    dhi = dhi.max(dv);
                }
            }
            let colour_in = (0..3).all(|i| g[i] as i32 >= lo[i] as i32 - tol as i32 && g[i] as i32 <= hi[i] as i32 + tol as i32);
            let depth_in = got_depth.is_none_or(|d| d >= dlo * (1.0 - 1e-5) && d <= dhi * (1.0 + 1e-5));
            let near_edge = colour_in && depth_in;
            if near_edge {
                f.slivers += 1;
                continue;
            }
            f.worst = f.worst.max(dev);
            f.depth_worst = f.depth_worst.max(depth_ratio);
            if dev > tol {
                f.wrong += 1;
                if f.first_wrong.is_none() {
                    f.first_wrong = Some((x, y, g, expected_flat(&hc, colors, 0.0)));
                }
            }
            if depth_ratio > 1.0 {
                f.depth_bad += 1;
            }
        }
    }
    f
}

#[cfg(not(target_arch = "wasm32"))]
/// a renderer and a scene with the terrain of `src`, the flat look
struct Built {
    r: Renderer,
    s: Scene,
    mats: [MaterialId; 4],
}

#[cfg(not(target_arch = "wasm32"))]
fn build(t: &mut T, dev: &Device, d: impl Fn(&[MaterialId; 4]) -> TerrainDesc, cam: &Camera, src: &dyn Samples, bands: u32) -> Option<Built> {
    let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new")?;
    let mats = t.res(layer_materials(&mut r, &PRIMARY, bands), "materials")?;
    let mut s = t.res(Scene::new(&r), "Scene::new")?;
    s.set_sun(&flat_sun());
    s.set_tonemap(Tonemap::None);
    s.set_camera(cam);
    s.set_origin(cam.eye);
    t.res(s.set_terrain(Some(&d(&mats))), "set_terrain")?;
    t.res(s.update_terrain(&Fed(src)), "update_terrain")?;
    Some(Built { r, s, mats })
}

/// the gallery's landscape: 512 m at 1 m
pub fn gallery_land() -> Pyramid {
    let mut l = Landscape::new(7);
    l.size = 512.0;
    Pyramid::new(l.generate().unwrap_or_else(|_| Heightfield::new(2, 2, 1.0, [0.0; 2], 4).unwrap()))
}

/// the small landscape of the tests: 1024 m at 1 m
fn small_landscape() -> Pyramid {
    let mut l = Landscape::new(7);
    l.size = 1024.0;
    Pyramid::new(l.generate().unwrap_or_else(|_| Heightfield::new(2, 2, 1.0, [0.0; 2], 4).unwrap()))
}

// ---------------------------------------------------------------- landscape (no GPU)

/// the checksums of the test landscapes (seed 7, 512 m at 1 m; seed 3, 3072 m at 4 m), the same on every target
pub const LANDSCAPE_SUMS: [u64; 2] = [0xc632_31f8_786f_f369, 0x670d_d230_7ac1_9191];

#[cfg(not(target_arch = "wasm32"))]
pub fn landscape(t: &mut T) {
    let mut rng = Rng(0x7e44a);
    // a heightfield of random heights
    let Ok(mut hf) = Heightfield::new(37, 23, 0.5, [-3.25, 11.0], 3) else {
        t.ok(false, "Heightfield::new");
        return;
    };
    for j in 0..23 {
        for i in 0..37 {
            hf.set(i, j, rng.range(-4.0, 9.0));
            let w = [rng.below(256) as u8, rng.below(256) as u8, rng.below(256) as u8];
            hf.set_weights(i, j, &w);
        }
    }
    let (ox, oz, sp) = (-3.25, 11.0, 0.5);
    // bilinear height and weights against the corners' areas, inside and outside (clamped)
    let (mut worst_h, mut worst_w, mut worst_n, mut worst_s) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for _ in 0..4000 {
        let (x, z) = (rng.range(ox - 3.0, ox + 36.0 * sp + 3.0), rng.range(oz - 3.0, oz + 22.0 * sp + 3.0));
        let fx = ((x - ox) / sp).clamp(0.0, 36.0);
        let fz = ((z - oz) / sp).clamp(0.0, 22.0);
        let (i, j) = ((floor(fx) as i64).min(35), (floor(fz) as i64).min(21));
        let (tx, tz) = (fx - i as f64, fz - j as f64);
        let corner = |a: i64, b: i64, wt: f64| wt * hf.at(a, b);
        let want = corner(i, j, (1.0 - tx) * (1.0 - tz)) + corner(i + 1, j, tx * (1.0 - tz)) + corner(i, j + 1, (1.0 - tx) * tz) + corner(i + 1, j + 1, tx * tz);
        worst_h = worst_h.max((hf.height(x, z) - want).abs());
        let lw = hf.layer_weights(x, z);
        for l in 0..3 {
            let c = |a: i64, b: i64, wt: f64| wt * hf.weight_at(a, b, l) as f64 / 255.0;
            let want = c(i, j, (1.0 - tx) * (1.0 - tz)) + c(i + 1, j, tx * (1.0 - tz)) + c(i, j + 1, (1.0 - tx) * tz) + c(i + 1, j + 1, tx * tz);
            worst_w = worst_w.max((lw[l] - want).abs());
        }
        // the normal against finite differences inside a cell (away from its borders)
        if (0.05..0.95).contains(&tx) && (0.05..0.95).contains(&tz) && fx == (x - ox) / sp && fz == (z - oz) / sp {
            let e = 1e-6;
            let gx = (hf.height(x + e, z) - hf.height(x - e, z)) / (2.0 * e);
            let gz = (hf.height(x, z + e) - hf.height(x, z - e)) / (2.0 * e);
            let l = cpu::sqrt(gx * gx + 1.0 + gz * gz);
            let n = hf.normal(x, z);
            worst_n = worst_n.max((n.x + gx / l).abs().max((n.y - 1.0 / l).abs()).max((n.z + gz / l).abs()));
            // the triangles' surface: the plane of the three corners of its triangle
            let (a, b, c) = if tx >= tz { ([0.0, 0.0], [1.0, 1.0], [1.0, 0.0]) } else { ([0.0, 0.0], [0.0, 1.0], [1.0, 1.0]) };
            // (in metres: the corners at their places)
            let hv = |p: [f64; 2]| hf.at(i + p[0] as i64, j + p[1] as i64);
            let (pa, pb, pc) = ([a[0] * sp, hv(a), a[1] * sp], [b[0] * sp, hv(b), b[1] * sp], [c[0] * sp, hv(c), c[1] * sp]);
            let nrm = cross(sub(pb, pa), sub(pc, pa));
            let hy = pa[1] - (nrm[0] * (tx * sp - pa[0]) + nrm[2] * (tz * sp - pa[2])) / nrm[1];
            let (sh, sn) = hf.surface(x, z);
            let nl = cpu::sqrt(dot(nrm, nrm));
            worst_s = worst_s.max((sh - hy).abs()).max((sn.x - nrm[0] / nl).abs()).max((sn.y - nrm[1] / nl).abs()).max((sn.z - nrm[2] / nl).abs());
        }
    }
    t.ok(worst_h < 1e-12 && worst_w < 1e-12, &format!("Heightfield: the bilinear height and weights against the corners' areas, 4000 points (also outside, clamped): largest deviation {worst_h:.1e} m, {worst_w:.1e}"));
    t.ok(worst_n < 1e-6, &format!("Heightfield: the bilinear normal against finite differences: largest deviation {worst_n:.1e}"));
    t.ok(worst_s < 1e-9, &format!("Heightfield: the triangles' surface against the plane of its triangle's corners: largest deviation {worst_s:.1e} m"));
    // the mesh of a region: vertices on the samples, triangles counter-clockwise from above, the surface found by search
    match hf.mesh(3, 2, 30, 19) {
        Ok(m) => {
            let r = m.check();
            let on = m.positions.iter().all(|p| {
                let (i, j) = (((p.x - ox) / sp + 0.5) as i64, ((p.z - oz) / sp + 0.5) as i64);
                p.y == hf.at(i, j)
            });
            let up = (0..m.triangle_count()).all(|k| {
                let c = m.corners(k);
                (c[1] - c[0]).cross(c[2] - c[0]).y > 0.0
            });
            let mut worst = 0.0f64;
            let mut found = 0;
            for _ in 0..2000 {
                let (x, z) = (rng.range(ox + 3.0 * sp, ox + 30.0 * sp), rng.range(oz + 2.0 * sp, oz + 19.0 * sp));
                for k in 0..m.triangle_count() {
                    let c = m.corners(k);
                    let (a, b, cc) = ([c[0].x, c[0].y, c[0].z], [c[1].x, c[1].y, c[1].z], [c[2].x, c[2].y, c[2].z]);
                    if let Some((tt, _, _)) = meet([x, 100.0, z], [0.0, -1.0, 0.0], a, b, cc) {
                        worst = worst.max((100.0 - tt - hf.surface(x, z).0).abs());
                        found += 1;
                        break;
                    }
                }
            }
            t.ok(m.validate().is_ok() && m.triangle_count() == 27 * 17 * 2 && m.vertex_count() == 28 * 18 && on && up && r.open_edges > 0 && r.nonmanifold_edges == 0 && found == 2000 && worst < 1e-9,
                 &format!("Heightfield::mesh of 27 x 17 cells: {} triangles, {} vertices, on the samples {on}, all counter-clockwise from above {up}, {} open edges (its border), 2000 points on its triangles found by search, their height against surface(): {worst:.1e} m",
                          m.triangle_count(), m.vertex_count(), r.open_edges));
        }
        Err(e) => {
            t.ok(false, &format!("Heightfield::mesh: {}", e.message()));
        }
    }
    t.ok(hf.mesh(5, 5, 5, 9).is_err() && hf.mesh(0, 0, 37, 2).is_err() && Heightfield::new(1, 5, 1.0, [0.0; 2], 0).is_err() && Heightfield::new(5, 5, 0.0, [0.0; 2], 0).is_err()
         && Heightfield::new(5, 5, 1.0, [0.0; 2], 9).is_err(), "Heightfield: an empty or outside region, too few samples, spacing 0, 9 layers are refused");
    // halving against a tent filter of its own
    if let Some(dn) = hf.downsampled() {
        let mut worst = 0.0f64;
        for j in 0..dn.nz() as i64 {
            for i in 0..dn.nx() as i64 {
                let mut sum = 0.0;
                for (dj, wj) in [(-1, 1.0), (0, 2.0), (1, 1.0)] {
                    for (di, wi) in [(-1, 1.0), (0, 2.0), (1, 1.0)] {
                        sum += wi * wj * hf.at(2 * i + di, 2 * j + dj);
                    }
                }
                worst = worst.max((dn.at(i, j) - (sum / 16.0) as f32 as f64).abs());
            }
        }
        t.ok(dn.nx() == 19 && dn.nz() == 12 && dn.spacing() == 1.0 && dn.origin() == hf.origin() && worst == 0.0,
             &format!("Heightfield::downsampled: {} x {} samples of 1 m, the tent filter of its own: largest deviation {worst}", dn.nx(), dn.nz()));
    } else {
        t.ok(false, "Heightfield::downsampled");
    }
    // the test landscape: deterministic, its features, its checksum
    let mut l = Landscape::new(7);
    l.size = 512.0;
    let t0 = plat::time_us();
    let Ok(a) = l.generate() else {
        t.ok(false, "Landscape::generate");
        return;
    };
    let ms = (plat::time_us() - t0) as f64 * 1e-3;
    let b = l.generate().ok();
    let sum = a.checksum();
    out(&format!("  landscape seed 7, 512 m at 1 m: {} x {} samples in {ms:.0} ms, checksum {sum:016x}", a.nx(), a.nz()));
    t.ok(b.as_ref().is_some_and(|b| b.checksum() == sum && b == &a), "Landscape: two runs, the same bits");
    let rx = l.river_x(256.0);
    let (c, r, hh) = l.hill();
    let bed = a.height(rx, 256.0);
    let bank = a.height(rx + 40.0, 256.0);
    let top = a.height(c[0], c[1]);
    // (its feet in four directions: the valley's side rises under it)
    let foot = (a.height(c[0] + 1.3 * r, c[1]) + a.height(c[0] - 1.3 * r, c[1]) + a.height(c[0], c[1] + 1.3 * r) + a.height(c[0], c[1] - 1.3 * r)) * 0.25;
    let sums_ok = (0..a.nz()).step_by(7).all(|j| (0..a.nx()).step_by(7).all(|i| {
        let s: u32 = (0..4).map(|k| a.weight_at(i as i64, j as i64, k) as u32).sum();
        (250..=260).contains(&s)
    }));
    let wr = a.layer_weights(rx, 256.0);
    t.ok(bed < bank - 1.5 && top > foot + 0.6 * hh && sums_ok && wr[1] > 0.9,
         &format!("Landscape: the river's bed {bed:.2} m below its bank {bank:.2} m, the hill's top {top:.1} m over its feet {foot:.1} m (its height {hh:.1} m), the weights add up to 255 (+-5), the bed is path ({:.2})", wr[1]));
    t.ok(LANDSCAPE_SUMS[0] == sum, &format!("Landscape: checksum {sum:016x} as on every target ({:016x})", LANDSCAPE_SUMS[0]));
    let mut l3 = Landscape::new(3);
    l3.spacing = 4.0;
    let t0 = plat::time_us();
    if let Ok(big) = l3.generate() {
        let ms = (plat::time_us() - t0) as f64 * 1e-3;
        let s3 = big.checksum();
        out(&format!("  landscape seed 3, 3072 m at 4 m: {} x {} samples in {ms:.0} ms, checksum {s3:016x}", big.nx(), big.nz()));
        t.ok(LANDSCAPE_SUMS[1] == s3, &format!("Landscape: checksum {s3:016x} as on every target ({:016x})", LANDSCAPE_SUMS[1]));
    } else {
        t.ok(false, "Landscape 3072 m at 4 m");
    }
}

// ---------------------------------------------------------------- terrain (GPU)

#[cfg(not(target_arch = "wasm32"))]
pub fn terrain(t: &mut T) {
    let land = small_landscape();
    let rough = Rough { seed: 5, amp: 6.0 };
    on_levels(t, &mut |t, dev, level| {
        let _ = images(t, dev, level, &land, &rough);
        let _ = heights(t, dev, level, &rough);
        let _ = flight(t, dev, level, &rough);
        let _ = far_away(t, dev, level, &land);
        let _ = shadows(t, dev, level, &land);
        let _ = updates(t, dev, level, &rough);
    });
    let _ = levels_same(t, &land);
    errors(t);
}

/// the cameras of the flat images: at eye height on a field along the valley, from above at an angle, a hill's flank
fn views(land: &Pyramid) -> Vec<(&'static str, Camera)> {
    let hf = &land.levels[0];
    let a = (hf.nx() as f64 - 1.0) * hf.spacing();
    let aspect = 400.0 / 225.0;
    let gh = |x: f64, z: f64| hf.height(x, z);
    let (ex, ez) = (0.3 * a, 0.7 * a);
    vec![
        ("at eye height", Camera::look_at([ex, gh(ex, ez) + 1.7, ez], [ex + 300.0, gh(ex, ez) + 10.0, ez - 500.0], [0.0, 1.0, 0.0], 1.0, aspect, 0.1, f64::INFINITY)),
        ("from above", Camera::look_at([0.5 * a, gh(0.5 * a, 0.5 * a) + 140.0, 0.62 * a], [0.5 * a, gh(0.5 * a, 0.4 * a), 0.4 * a], [0.0, 1.0, 0.0], 1.1, aspect, 0.5, f64::INFINITY)),
        ("down the hill", Camera::look_at([0.66 * a, gh(0.66 * a, 0.36 * a) + 3.0, 0.36 * a], [0.3 * a, gh(0.3 * a, 0.5 * a), 0.5 * a], [0.0, 1.0, 0.0], 0.9, aspect, 0.1, f64::INFINITY)),
    ]
}

#[cfg(not(target_arch = "wasm32"))]
fn images(t: &mut T, dev: &Device, level: &str, land: &Pyramid, rough: &Rough) -> Option<()> {
    let (w, h) = (400u32, 225u32);
    let mut off = t.res(Off::new(dev, w, h, Format::Rgba8Unorm), "target")?;
    let magenta = [1.0, 0.0, 1.0, 1.0];
    for (name, cam) in views(land) {
        let mut b = build(t, dev, |m| desc_of(16, 5, m, [0.0; 3]), &cam, land, 1)?;
        let img = shot_clear(t, dev, &mut off, &mut b.r, &mut b.s, name, magenta)?;
        let depth = read_depth(t, dev, &off)?;
        let info = b.s.terrain_info()?;
        let rc = RefClip::new(&b.s.terrain()?, cam.eye, land);
        t.ok(rc.starts == info.starts, &format!("{level}, {name}: the windows' starts as the reference puts them ({:?})", &info.starts[..2]));
        let f = compare_flat(&rc, &ref_cam(&cam), w, h, &img, Some(&depth), &PRIMARY, 2);
        t.ok(f.wrong == 0 && f.holes == 0 && f.depth_bad == 0 && f.terrain > 20_000 && f.slivers * 5000 <= f.terrain,
             &format!("{level}, {name}: the landscape against the reference (colours = the layers' weights): {}; drawn {} patches, {} triangles", f.text(), info.patches[0], info.triangles[0]));
    }
    // rough ground across the rings, from above (every window's edge in view) and straight down: no crack, the morph
    for (name, cam) in [("rough ground from above", Camera::look_at([30.0, 60.0, 40.0], [30.0, 0.0, -90.0], [0.0, 1.0, 0.0], 1.2, w as f64 / h as f64, 0.5, f64::INFINITY)),
                        ("rough ground straight down", Camera::ortho_at([30.0, 80.0, 40.0], [30.0, 0.0, 40.0], [0.0, 0.0, -1.0], 300.0, w as f64 / h as f64, 0.0, 200.0))] {
        let mut b = build(t, dev, |m| desc_of(8, 5, m, [0.0; 3]), &cam, rough, 1)?;
        let img = shot_clear(t, dev, &mut off, &mut b.r, &mut b.s, name, magenta)?;
        let depth = read_depth(t, dev, &off)?;
        let rc = RefClip::new(&b.s.terrain()?, cam.eye, rough);
        let f = compare_flat(&rc, &ref_cam(&cam), w, h, &img, Some(&depth), &PRIMARY, 2);
        t.ok(f.wrong == 0 && f.holes == 0 && f.depth_bad == 0 && f.terrain > 20_000 && f.slivers * 5000 <= f.terrain, &format!("{level}, {name}: block 8, five levels: {}", f.text()));
        // the test can tell: the same image against the reference without the morph
        let nm = RefClip::new(&b.s.terrain()?, cam.eye, rough).without_morph();
        let g = compare_flat(&nm, &ref_cam(&cam), w, h, &img, Some(&depth), &PRIMARY, 2);
        t.ok(g.wrong > 500, &format!("{level}, {name}: the test can tell: against the reference without the morph {} pixels wrong", g.wrong));
        // (the terrain wave) the same land with colours of its own; asked for by its description alone; the camera then goes on: the strips
        // that come in bring theirs
        let bunt = Tinted(rough, None);
        for (how, tints) in [("colours of its own", true), ("colours of its own that nobody asked for", false)] {
            let mut b = build(t, dev, |m| { let mut d = desc_of(8, 5, m, [0.0; 3]); d.tints = tints; d }, &cam, &bunt, 1)?;
            for (where_, step) in [("", 0.0), (", the camera 37 m on", 37.0)] {
                let mut cam = cam;
                cam.eye[0] += step;
                cam.eye[2] -= step;
                b.s.set_camera(&cam);
                t.res(b.s.update_terrain(&Fed(&bunt)), "update_terrain")?;
                let img = shot_clear(t, dev, &mut off, &mut b.r, &mut b.s, name, magenta)?;
                let src: &dyn Samples = if tints { &bunt } else { rough };
                let f = compare_flat(&RefClip::new(&b.s.terrain()?, cam.eye, src), &ref_cam(&cam), w, h, &img, None, &PRIMARY, 2);
                t.ok(f.wrong == 0 && f.holes == 0 && f.terrain > 20_000 && f.slivers * 5000 <= f.terrain, &format!("{level}, {name}, {how}{where_}: {}", f.text()));
                if tints {
                    let g = compare_flat(&RefClip::new(&b.s.terrain()?, cam.eye, rough), &ref_cam(&cam), w, h, &img, None, &PRIMARY, 2);
                    t.ok(g.wrong > 5000, &format!("{level}, {name}, {how}{where_}: the test can tell: against a land without them {} pixels wrong", g.wrong));
                }
            }
        }
    }
    Some(())
}

#[cfg(not(target_arch = "wasm32"))]
/// the heights the GPU holds (read back) and those it draws (an orthographic depth image) against the source
fn heights(t: &mut T, dev: &Device, level: &str, rough: &Rough) -> Option<()> {
    let (w, h) = (320u32, 320u32);
    let cam = Camera::ortho_at([12.5, 60.0, -7.25], [12.5, 0.0, -7.25], [0.0, 0.0, -1.0], 160.0, 1.0, 0.0, 120.0);
    let mut b = build(t, dev, |m| desc_of(12, 4, m, [0.0; 3]), &cam, rough, 1)?;
    let mut off = t.res(Off::new(dev, w, h, Format::Rgba8Unorm), "target")?;
    shot_clear(t, dev, &mut off, &mut b.r, &mut b.s, "heights", [1.0, 0.0, 1.0, 1.0])?;
    let depth = read_depth(t, dev, &off)?;
    let rc = RefClip::new(&b.s.terrain()?, cam.eye, rough);
    let info = b.s.terrain_info()?;
    // the textures read back: every level's window with its border, bit for bit what the source gave
    let (ht, wt) = b.s.terrain_textures()?;
    let n = info.texture as usize;
    let layers = info.starts.len();
    let read = |t: &mut T, tex: &Texture| -> Option<Vec<u8>> {
        let size = (n * n * 4 * layers) as u64;
        let rb = t.res(dev.create_buffer(&BufferDesc { size, usage: BufferUsage::NONE, memory: MemoryKind::Readback }), "read-back")?;
        let mut e = t.res(dev.encoder(), "encoder")?;
        e.texture_barrier(tex, Layout::Sampled, Layout::CopySrc);
        e.copy_texture_to_buffer(TextureRegion::mip(tex, 0), &rb, DataLayout { offset: 0, bytes_per_row: (n * 4) as u32, rows_per_image: n as u32 });
        e.texture_barrier(tex, Layout::CopySrc, Layout::Sampled);
        e.barrier(Access::COPY_WRITE, Access::HOST_READ);
        let cmd = t.res(e.finish(), "finish")?;
        let id = t.res(dev.queue().submit([cmd]), "submit")?;
        t.res(dev.wait(id, 10_000_000_000), "wait")?;
        let mut v = vec![0u8; size as usize];
        t.res(rb.read(0, &mut v), "read")?;
        Some(v)
    };
    let hb = read(t, ht)?;
    let wb = read(t, wt)?;
    let (mut checked, mut wrong) = (0u64, 0u64);
    let s = info.window as i64;
    for (k, e) in info.starts.iter().enumerate() {
        for z in e[1] - 1..e[1] + s + 2 {
            for x in e[0] - 1..e[0] + s + 2 {
                let at = k * n * n + ((z as usize) & (n - 1)) * n + ((x as usize) & (n - 1));
                let got = f32::from_le_bytes([hb[at * 4], hb[at * 4 + 1], hb[at * 4 + 2], hb[at * 4 + 3]]);
                let (wh, ww) = rough.sample(k as u32, x, z);
                checked += 1;
                if got.to_bits() != wh.to_bits() || wb[at * 4..at * 4 + 4] != ww {
                    wrong += 1;
                }
            }
        }
    }
    t.ok(wrong == 0 && checked > 0, &format!("{level}: the textures read back: {checked} samples of {layers} windows with their border, {wrong} not the source's bits"));
    // the depth image straight down: the drawn height under each pixel's centre against the reference's surface
    let rcam = ref_cam(&cam);
    let (mut n_px, mut worst, mut bad) = (0u32, 0.0f64, 0u32);
    for y in 0..h {
        for x in 0..w {
            let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
            let o = rcam.origin(px, py, w, h);
            let Some(want) = rc.height(o[0], o[2]) else { continue };
            let d = depth[(y * w + x) as usize] as f64;
            // orthographic: depth falls linearly from 1 at near to 0 at far, along forward (down)
            let along = cam.near + (1.0 - d) * (cam.far - cam.near);
            let got = cam.eye[1] - along;
            n_px += 1;
            let dev = (got - want).abs();
            worst = worst.max(dev);
            if dev > 2e-3 {
                bad += 1;
            }
        }
    }
    t.ok(bad == 0 && n_px > 90_000, &format!("{level}: the heights drawn straight down (an orthographic depth image, {n_px} pixels) against the reference's surface: {bad} more than 2 mm off, largest {worst:.1e} m"));
    Some(())
}

#[cfg(not(target_arch = "wasm32"))]
/// A flight straight down, 1 m along x a frame and 1 m along z every other frame (one pixel is 1 m): in every frame the
/// heights drawn at 4096 fixed places of the world against the morphing reference there, and how much they change from
/// frame to frame (popping would be a jump of the whole difference between a level and the coarser one; the reference
/// without the morph shows that size)
fn flight(t: &mut T, dev: &Device, level: &str, rough: &Rough) -> Option<()> {
    let (w, h) = (256u32, 256u32);
    let at = |f: usize| [3.0 + f as f64, 60.0, -2.0 + (f / 2) as f64];
    let cam_of = |f: usize| Camera::ortho_at(at(f), [at(f)[0], 0.0, at(f)[2]], [0.0, 0.0, -1.0], 256.0, 1.0, 0.0, 120.0);
    let mut b = build(t, dev, |m| desc_of(16, 4, m, [0.0; 3]), &cam_of(0), rough, 1)?;
    let mut off = t.res(Off::new(dev, w, h, Format::Rgba8Unorm), "target")?;
    let frames = 24usize;
    // the places: every 4th pixel centre of frame 0 within the middle 160 pixels
    let e0 = at(0);
    let places: Vec<[f64; 2]> = (0..40).flat_map(|j| (0..40).map(move |i| [e0[0] - 80.0 + 4.0 * i as f64 + 0.5, e0[2] - 80.0 + 4.0 * j as f64 + 0.5])).collect();
    let (mut prev_gpu, mut prev_ref, mut prev_nm): (Vec<f64>, Vec<f64>, Vec<f64>) = (Vec::new(), Vec::new(), Vec::new());
    let (mut off_ref, mut pop_gpu, mut pop_ref, mut pop_nm) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for f in 0..frames {
        let cam = cam_of(f);
        b.s.set_camera(&cam);
        t.res(b.s.update_terrain(&Fed(rough)), "update_terrain")?;
        shot_clear(t, dev, &mut off, &mut b.r, &mut b.s, "flight", [1.0, 0.0, 1.0, 1.0])?;
        let depth = read_depth(t, dev, &off)?;
        let rc = RefClip::new(&b.s.terrain()?, cam.eye, rough);
        let nm = RefClip::new(&b.s.terrain()?, cam.eye, rough).without_morph();
        let (mut g, mut r, mut n) = (Vec::new(), Vec::new(), Vec::new());
        for p in &places {
            // the pixel whose centre is this place
            let (x, y) = ((p[0] - cam.eye[0] + 128.0 - 0.5) as i64, (p[1] - cam.eye[2] + 128.0 - 0.5) as i64);
            let d = depth[(y as u32 * w + x as u32) as usize] as f64;
            g.push(cam.eye[1] - (cam.near + (1.0 - d) * (cam.far - cam.near)));
            r.push(rc.height(p[0], p[1]).unwrap_or(f64::NAN));
            n.push(nm.height(p[0], p[1]).unwrap_or(f64::NAN));
        }
        for i in 0..places.len() {
            off_ref = off_ref.max((g[i] - r[i]).abs());
            if f > 0 {
                pop_gpu = pop_gpu.max((g[i] - prev_gpu[i]).abs());
                pop_ref = pop_ref.max((r[i] - prev_ref[i]).abs());
                pop_nm = pop_nm.max((n[i] - prev_nm[i]).abs());
            }
        }
        (prev_gpu, prev_ref, prev_nm) = (g, r, n);
    }
    t.ok(off_ref < 2e-3 && pop_gpu <= pop_ref + 2e-3 && pop_nm > 3.0 * pop_ref,
         &format!("{level}: a flight of {frames} frames over rough ground, 1600 places: drawn against the morphing reference {off_ref:.1e} m at most; from frame to frame they move {pop_gpu:.3} m at most (the reference {pop_ref:.3} m, without the morph it jumps {pop_nm:.3} m)"));
    Some(())
}

#[cfg(not(target_arch = "wasm32"))]
/// the same image with the camera at the origin, 10 km away and 1e7 away (the world shifted by whole coarsest cells, the
/// scene's origin with the camera); without moving the origin the image falls apart a little
fn far_away(t: &mut T, dev: &Device, level: &str, land: &Pyramid) -> Option<()> {
    let (w, h) = (320u32, 180u32);
    let mut off = t.res(Off::new(dev, w, h, Format::Rgba8Unorm), "target")?;
    let (_, cam) = views(land).into_iter().next()?;
    let mut images = Vec::new();
    for shift in [0.0, 10240.0, 1e7 - (1e7 % 512.0)] {
        let c = Camera { eye: [cam.eye[0] + shift, cam.eye[1], cam.eye[2] + shift], ..cam };
        let mut b = build(t, dev, |m| desc_of(16, 5, m, [shift, 0.0, shift]), &c, land, 4)?;
        images.push(shot_clear(t, dev, &mut off, &mut b.r, &mut b.s, "far", [1.0, 0.0, 1.0, 1.0])?);
        if shift == 10240.0 {
            b.s.set_origin([0.0; 3]);
            let img = shot_clear(t, dev, &mut off, &mut b.r, &mut b.s, "far, origin at 0", [1.0, 0.0, 1.0, 1.0])?;
            let (n, m) = diff(&images[0], &img);
            out(&format!("  {level}: 10 km away with the origin at 0: {n} pixels differ (largest {m})"));
        }
    }
    let (n1, m1) = diff(&images[0], &images[1]);
    let (n2, m2) = diff(&images[0], &images[2]);
    t.ok(n1 == 0 && n2 == 0, &format!("{level}: the same image at the origin, 10 km and 1e7 away (the origin with the camera): {n1} and {n2} pixels differ (largest {m1}, {m2})"));
    Some(())
}

#[cfg(not(target_arch = "wasm32"))]
/// the sun's shadows: the terrain's own (a hill on the valley, low sun), boxes on it casting and receiving, against exact
/// shadow rays through the reference (two bands, hard: lit or not)
fn shadows(t: &mut T, dev: &Device, level: &str, land: &Pyramid) -> Option<()> {
    let (w, h) = (400u32, 225u32);
    let hf = &land.levels[0];
    let gh = |x: f64, z: f64| hf.height(x, z);
    let mut l = Landscape::new(7);
    l.size = 1024.0;
    let (c, r, _) = l.hill();
    // a low sun (about 11 degrees); the camera beside the hill, looking over the ground its shadow falls on (behind it, away
    // from the sun): the shadow's edge runs through the view
    let sun_dir = [0.6, 0.2, -0.77];
    let sl = cpu::sqrt(sun_dir[0] * sun_dir[0] + sun_dir[2] * sun_dir[2]);
    let (ux, uz) = (sun_dir[0] / sl, sun_dir[2] / sl);
    let (ex, ez) = (c[0] - 1.6 * r * uz - 0.6 * r * ux, c[1] + 1.6 * r * ux - 0.6 * r * uz);
    let (tx, tz) = (c[0] - 1.3 * r * ux, c[1] - 1.3 * r * uz);
    let cam = Camera::look_at([ex, gh(ex, ez) + 8.0, ez], [tx, gh(tx, tz), tz], [0.0, 1.0, 0.0], 1.1, w as f64 / h as f64, 0.1, f64::INFINITY);
    let sun = Sun { direction: sun_dir, color: [0.7 * core::f32::consts::PI; 3], ambient: [0.3; 3] };
    let mut b = build(t, dev, |m| desc_of(16, 5, m, [0.0; 3]), &cam, land, 2)?;
    b.s.set_sun(&sun);
    t.res(b.s.set_shadows(Some(&render3d::Shadows { cascades: 3, size: 2048, distance: 200.0, ..render3d::Shadows::DEFAULT })), "set_shadows")?;
    // boxes on the ground between the camera and the hill (2 x 3 x 2 m), white, the same look
    let cube = cube();
    let mesh = t.res(b.r.add_mesh(&cube.data()), "add_mesh")?;
    let mut md = MaterialDesc::new(Material::color(0.9, 0.9, 0.9));
    md.toon = Some(Toon::new(2));
    let white = t.res(b.r.add_material_desc(&md), "material")?;
    let mut boxes: Vec<(V, V)> = Vec::new();
    for k in 0..6 {
        let f = 0.25 + 0.1 * k as f64;
        let (x, z) = (ex + (tx - ex) * f + 6.0 * (k as f64 - 2.5), ez + (tz - ez) * f);
        let y = gh(x, z) - 0.5;
        let tr = render3d::Transform { pos: [x, y + 1.5, z], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0, 1.5, 1.0] };
        t.res(b.s.add(render3d::Instance { mesh, material: white, transform: tr }), "add")?;
        boxes.push(([x - 1.0, y, z - 1.0], [x + 1.0, y + 3.0, z + 1.0]));
    }
    let mut off = t.res(Off::new(dev, w, h, Format::Rgba8Unorm), "target")?;
    let img = shot_clear(t, dev, &mut off, &mut b.r, &mut b.s, "shadows", [1.0, 0.0, 1.0, 1.0])?;
    let cascades: Vec<render3d::Cascade> = b.s.cascades().to_vec();
    let rc = RefClip::new(&b.s.terrain()?, cam.eye, land);
    let rcam = ref_cam(&cam);
    let ls = cpu::norm(sun_dir);
    // inside a cascade's map with the filter's reach: the GPU tests the sun there, beyond all of them it is sun
    let mapped = |p: V| cascades.iter().any(|q| {
        let d = sub(p, q.center);
        let lim = q.radius - 4.0 * q.texel;
        dot(d, q.axes[0]).abs() <= lim && dot(d, q.axes[1]).abs() <= lim
    });
    // per pixel: the reference's decision (lit or not) by a ray to the sun; the GPU's: nearer its lit or its dark colour
    let (near, far) = rcam.span();
    let mut decided = vec![0i8; (w * h) as usize];
    let mut gpu_lit = vec![0i8; (w * h) as usize];
    // the pixels facing the sun that something shades, and their colours lit and dark
    let mut occl: Vec<(usize, [f64; 3])> = Vec::new();
    let (mut on, mut shadowed) = (0u32, 0u32);
    for y in 0..h {
        for x in 0..w {
            let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
            let (o, d) = (rcam.origin(px, py, w, h), rcam.ray(px, py, w, h));
            let th = rc.trace(o, d, near, far);
            let tb = boxes.iter().filter_map(|bx| box_hit(o, d, bx.0, bx.1)).fold(None, |a: Option<(f64, V)>, b| if a.is_none_or(|a| b.0 < a.0) { Some(b) } else { a });
            let (p, n, base) = match (th, tb) {
                (Some(hh), Some(bb)) if bb.0 < hh.t => (add(o, mul(d, bb.0)), bb.1, [0.9, 0.9, 0.9]),
                (None, Some(bb)) => (add(o, mul(d, bb.0)), bb.1, [0.9, 0.9, 0.9]),
                (Some(hh), _) => {
                    let e = expected_flat(&hh, &PRIMARY, 0.0);
                    (hh.p, cpu::norm([-hh.g[0], 1.0, -hh.g[1]]), [e[0] as f64 / 255.0, e[1] as f64 / 255.0, e[2] as f64 / 255.0])
                }
                (None, None) => continue,
            };
            on += 1;
            let nl = dot(n, ls);
            let start = add(p, mul(n, 0.02));
            let hidden = nl > 0.0 && mapped(p) && (rc.trace(start, ls, 0.0, 1e5).is_some() || boxes.iter().any(|bx| box_hit(start, ls, bx.0, bx.1).is_some()));
            let blocked = nl <= 0.0 || hidden;
            let i = (y * w + x) as usize;
            if hidden {
                occl.push((i, base));
            }
            decided[i] = if blocked { -1 } else { 1 };
            if blocked {
                shadowed += 1;
            }
            let at = i * 4;
            let g = [img[at] as f64 / 255.0, img[at + 1] as f64 / 255.0, img[at + 2] as f64 / 255.0];
            let dark = base.map(|v| v * 0.3);
            let dl: f64 = (0..3).map(|k| (g[k] - base[k]).abs()).sum();
            let dd: f64 = (0..3).map(|k| (g[k] - dark[k]).abs()).sum();
            gpu_lit[i] = if dl < dd { 1 } else { -1 };
        }
    }
    // against the rays: the other side only within 3 pixels of a ray decided the other way (a shadow's edge)
    let (mut other, mut inside) = (0u32, 0u32);
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            let i = (y * w as i64 + x) as usize;
            if decided[i] == 0 || gpu_lit[i] == decided[i] {
                continue;
            }
            other += 1;
            let near_edge = (-3..=3).any(|dy: i64| (-3..=3).any(|dx: i64| {
                let (xx, yy) = (x + dx, y + dy);
                xx >= 0 && yy >= 0 && xx < w as i64 && yy < h as i64 && decided[(yy * w as i64 + xx) as usize] == -decided[i]
            }));
            if !near_edge {
                inside += 1;
            }
        }
    }
    t.ok(inside * 2000 <= on && shadowed > 4000 && on - shadowed > 4000 && other * 50 <= on,
         &format!("{level}: the sun's shadows on the terrain (a hill against a low sun, three cascades to 200 m) and of six boxes on it against exact shadow rays: {on} pixels, {shadowed} in shadow, {other} on the other side, {inside} of them away from a shadow's edge"));
    // the test can tell: without shadows the pixels something shades come out lit (those not at a shadow's edge)
    t.res(b.s.set_shadows(None), "set_shadows")?;
    let img = shot_clear(t, dev, &mut off, &mut b.r, &mut b.s, "no shadows", [1.0, 0.0, 1.0, 1.0])?;
    let lit = occl.iter().filter(|(i, base)| {
        let at = i * 4;
        let g = [img[at] as f64 / 255.0, img[at + 1] as f64 / 255.0, img[at + 2] as f64 / 255.0];
        let dl: f64 = (0..3).map(|k| (g[k] - base[k]).abs()).sum();
        let dd: f64 = (0..3).map(|k| (g[k] - base[k] * 0.3).abs()).sum();
        dl < dd
    }).count();
    t.ok(occl.len() > 500 && lit * 10 >= occl.len() * 9, &format!("{level}: the test can tell: without shadows {lit} of the {} pixels something shades come out lit", occl.len()));
    Some(())
}

#[cfg(not(target_arch = "wasm32"))]
/// a window moved by whole steps sends only its strips; an invalidated region is pulled again
fn updates(t: &mut T, dev: &Device, level: &str, rough: &Rough) -> Option<()> {
    let cam = Camera::look_at([0.0, 20.0, 0.0], [50.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1.0, 1.0, 0.1, f64::INFINITY);
    let mut b = build(t, dev, |m| desc_of(16, 4, m, [0.0; 3]), &cam, rough, 1)?;
    let info = b.s.terrain_info()?;
    let s = info.window as u64 + 3;
    // standing still: nothing; 2 m along x: two columns of level 0, one of level 1 (its cells are 2 m); then 64 m
    let still = t.res(b.s.update_terrain(&Fed(rough)), "update")?;
    b.s.set_camera(&Camera { eye: [2.0, 20.0, 0.0], ..cam });
    let step = t.res(b.s.update_terrain(&Fed(rough)), "update")?;
    b.s.set_camera(&Camera { eye: [400.0, 20.0, 0.0], ..cam });
    let jump = t.res(b.s.update_terrain(&Fed(rough)), "update")?;
    b.s.invalidate_terrain([410.0, 3.0], [411.0, 4.0]);
    let again = t.res(b.s.update_terrain(&Fed(rough)), "update")?;
    t.ok(still.samples == 0 && step.samples > 0 && step.samples <= 4 * 2 * s && jump.samples >= 2 * s * s && again.rects == 4 && again.samples < 4 * 64,
         &format!("{level}: still {} samples, 2 m further {} samples in {} strips, 400 m further {} samples, a region of 1 m invalidated {} samples in {} rectangles (one per level)",
                  still.samples, step.samples, step.rects, jump.samples, again.samples, again.rects));
    // the image after the moves = the image of a fresh scene there
    let (w, h) = (256u32, 144u32);
    let mut off = t.res(Off::new(dev, w, h, Format::Rgba8Unorm), "target")?;
    let c = Camera { eye: [400.0, 20.0, 0.0], aspect: w as f64 / h as f64, ..cam };
    b.s.set_camera(&c);
    b.s.set_origin(c.eye);
    t.res(b.s.update_terrain(&Fed(rough)), "update")?;
    let a = shot_clear(t, dev, &mut off, &mut b.r, &mut b.s, "moved", CLEAR)?;
    let mut f = build(t, dev, |m| desc_of(16, 4, m, [0.0; 3]), &c, rough, 1)?;
    let bb = shot_clear(t, dev, &mut off, &mut f.r, &mut f.s, "fresh", CLEAR)?;
    let (n, _) = diff(&a, &bb);
    t.ok(n == 0, &format!("{level}: after the moves the image of a fresh scene there: {n} pixels differ"));
    let _ = b.mats;
    Some(())
}

#[cfg(not(target_arch = "wasm32"))]
/// Voll and Basis draw the same image
fn levels_same(t: &mut T, land: &Pyramid) -> Option<()> {
    let g = setup(t)?;
    if g.adapter.level() != Level::Voll {
        return Some(());
    }
    let (w, h) = (320u32, 180u32);
    let (_, cam) = views(land).into_iter().nth(1)?;
    let mut imgs = Vec::new();
    for max_level in [Level::Voll, Level::Basis] {
        let dev = t.res(g.adapter.create_device(&DeviceDesc { max_level }), "device")?;
        let mut off = t.res(Off::new(&dev, w, h, Format::Rgba8Unorm), "target")?;
        let mut b = build(t, &dev, |m| desc_of(16, 5, m, [0.0; 3]), &cam, land, 4)?;
        t.res(b.s.set_shadows(Some(&render3d::Shadows::BASIS)), "set_shadows")?;
        imgs.push(shot_clear(t, &dev, &mut off, &mut b.r, &mut b.s, "levels", CLEAR)?);
    }
    let (n, m) = diff(&imgs[0], &imgs[1]);
    t.ok(n == 0, &format!("Voll against Basis, the terrain with four bands and shadows: {n} pixels differ (largest {m})"));
    Some(())
}

#[cfg(not(target_arch = "wasm32"))]
fn errors(t: &mut T) {
    let Some(g) = setup(t) else { return };
    let Some(dev) = t.res(g.adapter.create_device(&DeviceDesc::DEFAULT), "device") else { return };
    let Some(mut r) = t.res(Renderer::new(&dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new") else { return };
    let Some(mats) = t.res(layer_materials(&mut r, &PRIMARY, 1), "materials") else { return };
    let Some(mut s) = t.res(Scene::new(&r), "Scene::new") else { return };
    let base = desc_of(16, 4, &mats, [0.0; 3]);
    let with = |f: &dyn Fn(&mut TerrainDesc)| {
        let mut d = base;
        f(&mut d);
        d
    };
    let bad = [with(&|d| d.block = 63), with(&|d| d.block = 3), with(&|d| d.levels = 0), with(&|d| d.levels = 17), with(&|d| d.spacing = 0.75),
               with(&|d| d.spacing = 128.0), with(&|d| d.morph = 16), with(&|d| d.sharpness = 1.5), with(&|d| d.layers = [None; 4]),
               with(&|d| d.origin = [f64::NAN, 0.0, 0.0])];
    let refused = bad.iter().filter(|d| matches!(s.set_terrain(Some(d)), Err(GpuError::Invalid(_)))).count();
    let no = matches!(s.update_terrain(&Fed(&Rough { seed: 1, amp: 1.0 })), Err(GpuError::Invalid(_)));
    t.ok(refused == bad.len() && no, &format!("errors: {refused} of {} descriptions refused (block 63 and 3, 0 and 17 levels, spacing 0.75 and 128, morph 16, sharpness 1.5, no layer, NaN), update without a terrain {no}", bad.len()));
    // a material removed: prepare refuses
    let Some(()) = t.res(s.set_terrain(Some(&base)), "set_terrain") else { return };
    let cam = Camera::look_at([0.0, 20.0, 0.0], [50.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1.0, 1.0, 0.1, f64::INFINITY);
    s.set_camera(&cam);
    let _ = s.update_terrain(&Fed(&Rough { seed: 1, amp: 1.0 }));
    let _ = r.remove_material(mats[3]);
    let gone = matches!(s.prepare(&mut r), Err(GpuError::Invalid(_)));
    t.ok(gone, "errors: a layer's material removed: Scene::prepare is Invalid");
    // far from the terrain's origin
    s.set_camera(&Camera { eye: [1e12, 20.0, 0.0], ..cam });
    let far = matches!(s.update_terrain(&Fed(&Rough { seed: 1, amp: 1.0 })), Err(GpuError::Unsupported(_)));
    t.ok(far, "errors: a camera 1e12 from the terrain's origin: Unsupported");
}

/// the ray against an axis-aligned box: (t, the face's normal)
fn box_hit(o: V, d: V, lo: V, hi: V) -> Option<(f64, V)> {
    let (mut t0, mut t1) = (1e-9f64, f64::INFINITY);
    let mut n = [0.0; 3];
    for a in 0..3 {
        if d[a].abs() < 1e-300 {
            if o[a] < lo[a] || o[a] > hi[a] {
                return None;
            }
            continue;
        }
        let (mut ta, mut tb) = ((lo[a] - o[a]) / d[a], (hi[a] - o[a]) / d[a]);
        let mut na = [0.0; 3];
        na[a] = -d[a].signum();
        if ta > tb {
            core::mem::swap(&mut ta, &mut tb);
        }
        if ta > t0 {
            t0 = ta;
            n = na;
        }
        t1 = t1.min(tb);
        if t0 > t1 {
            return None;
        }
    }
    (n != [0.0; 3]).then_some((t0, n))
}

// ---------------------------------------------------------------- the gallery's terrain (the browser's test too)

/// the gallery's terrain: the small landscape from above, four bands, shadows (common::G7F2-like, drawn by --dump and in the
/// browser)
/// common.rs's later_gallery_in and the terrain's gallery (TERRAIN): common.rs is included by uigputest too, which has no
/// terraintest, so the name "terrain" is drawn here
pub fn gallery_in(name: &str, r: &mut Renderer, format: Format) -> gpu::Result<Scene> {
    match name {
        "terrain" => terrain_gallery(r, &gallery_land()),
        // (GAME2 wave 2a) posed limbs (skinlimb.rs)
        "skin" => crate::skinlimb::skin_gallery(r),
        // (GAME2 wave 2b) the picture of style 1
        "look" => crate::lookgallery::look_gallery(r),
        // (engine wave 1) smoke, dust and fire
        "smoke" | "puffs" => crate::lookgallery::smoke_gallery(name, r, format),
        // (engine wave 1) the air
        "air" => crate::lookgallery::air_gallery(r),
        // (GAME2 L3) meshes of 16 and of 32 bytes a vertex beside each other
        "compact" => crate::compactscene::compact_gallery(r),
        _ => later_gallery_in(name, r, format),
    }
}

pub fn terrain_gallery(r: &mut Renderer, land: &Pyramid) -> gpu::Result<Scene> {
    let mats = layer_materials(r, &[[0.25, 0.55, 0.15], [0.55, 0.42, 0.25], [0.72, 0.6, 0.25], [0.45, 0.45, 0.47]], 4)?;
    let (_, cam) = views(land).into_iter().nth(1).ok_or(GpuError::Invalid("views"))?;
    let cam = Camera { aspect: GALLERY_W as f64 / GALLERY_H as f64, ..cam };
    let mut s = Scene::new(r)?;
    s.set_sun(&Sun::DEFAULT);
    s.set_camera(&cam);
    s.set_origin(cam.eye);
    let mut d = desc_of(16, 5, &mats, [0.0; 3]);
    d.sharpness = 0.3;
    s.set_terrain(Some(&d))?;
    s.update_terrain(&Fed(land))?;
    s.set_shadows(Some(&render3d::Shadows { cascades: 2, size: 1024, distance: 120.0, ..render3d::Shadows::DEFAULT }))?;
    Ok(s)
}

// ---------------------------------------------------------------- pictures and measurement

/// the landscape of the pictures and the measurement: seed 3, 3072 m at 1 m
const WORLD_SEED: u32 = 3;

/// value noise that repeats every `period` lattice cells (a texture that tiles)
fn tile_noise(x: f64, y: f64, period: i64, seed: u32) -> f64 {
    let (fx, fy) = (floor(x), floor(y));
    let (ix, iy) = (fx as i64, fy as i64);
    let fade = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (tx, ty) = (fade(x - fx), fade(y - fy));
    let v = |a: i64, b: i64| geom::height::hash(a.rem_euclid(period), b.rem_euclid(period), seed) as f64 / 4_294_967_296.0 * 2.0 - 1.0;
    let a = v(ix, iy) * (1.0 - tx) + v(ix + 1, iy) * tx;
    let b = v(ix, iy + 1) * (1.0 - tx) + v(ix + 1, iy + 1) * tx;
    a * (1.0 - ty) + b * ty
}

/// a ground texture of 256 x 256 texels (sRGB codes) that tiles: a colour varied by noise of 32, 8 and 2 texels, darker
/// rows every 16 texels along v (`rows`: how much darker), specks of another colour
fn ground_texture(base: [f64; 3], vary: f64, rows: f64, specks: (f64, [f64; 3]), seed: u32) -> Vec<u8> {
    let n = 256usize;
    let mut px = vec![255u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = (x as f64, y as f64);
            let v = 0.55 * tile_noise(fx / 32.0, fy / 32.0, 8, seed) + 0.3 * tile_noise(fx / 8.0, fy / 8.0, 32, seed ^ 1) + 0.15 * tile_noise(fx / 2.0, fy / 2.0, 128, seed ^ 2);
            let mut k = 1.0 + vary * v;
            if rows > 0.0 && (y % 16) < 3 {
                k *= 1.0 - rows;
            }
            let h = geom::height::hash(x as i64, y as i64, seed ^ 3) as f64 / 4_294_967_296.0;
            let c = if h < specks.0 { specks.1 } else { base.map(|b| b * k) };
            let at = (y * n + x) * 4;
            for i in 0..3 {
                px[at + i] = c[i].clamp(0.0, 255.0) as u8;
            }
        }
    }
    px
}

/// the cartoon look of the world (game 1's variant C without the rim: four soft bands)
fn world_look() -> Toon {
    let mut k = Toon::new(4);
    k.softness = 0.5;
    k
}

/// the four layers of the world: meadow, path, field, rock, textured; and the metres their textures take
fn world_layers(r: &mut Renderer) -> gpu::Result<([MaterialId; 4], [f32; 4])> {
    let looks = [([88.0, 138.0, 52.0], 0.16, 0.0, (0.04, [120.0, 152.0, 62.0]), 11), ([160.0, 136.0, 100.0], 0.12, 0.0, (0.08, [192.0, 176.0, 150.0]), 12),
                 ([206.0, 178.0, 96.0], 0.1, 0.22, (0.02, [150.0, 120.0, 60.0]), 13), ([128.0, 124.0, 118.0], 0.2, 0.0, (0.05, [92.0, 90.0, 88.0]), 14)];
    let mut out = [MaterialId(0); 4];
    for (k, (base, vary, rows, specks, seed)) in looks.into_iter().enumerate() {
        let rgba = ground_texture(base, vary, rows, specks, seed);
        let tex = r.add_texture(&render3d::TextureData { width: 256, height: 256, rgba: &rgba, srgb: true, nearest: false })?;
        let mut d = MaterialDesc::new(Material::textured(render3d::TextureRef { texture: tex, sampling: render3d::Sampling::LINEAR }));
        d.toon = Some(world_look());
        out[k] = r.add_material_desc(&d)?;
    }
    Ok((out, [6.0, 3.0, 8.0, 5.0]))
}

/// a gable roof: its ridge along z at y 1 over x 0, its eaves at x -1 and 1 at y 0, z -1 ..= 1
fn roof() -> Geo {
    let mut g = Geo { pos: Vec::new(), nrm: Vec::new(), uv: Vec::new(), idx: Vec::new() };
    let s = core::f32::consts::FRAC_1_SQRT_2;
    let quads: [([f32; 3], [[f32; 3]; 4]); 2] = [([s, s, 0.0], [[1.0, 0.0, 1.0], [1.0, 0.0, -1.0], [0.0, 1.0, -1.0], [0.0, 1.0, 1.0]]),
                                                 ([-s, s, 0.0], [[-1.0, 0.0, -1.0], [-1.0, 0.0, 1.0], [0.0, 1.0, 1.0], [0.0, 1.0, -1.0]])];
    for (n, q) in quads {
        let b = g.pos.len() as u32;
        g.pos.extend_from_slice(&q);
        g.nrm.extend_from_slice(&[n; 4]);
        g.uv.extend_from_slice(&[[0.0; 2]; 4]);
        g.idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    for (n, t) in [([0.0f32, 0.0, 1.0], [[-1.0f32, 0.0, 1.0], [1.0, 0.0, 1.0], [0.0, 1.0, 1.0]]), ([0.0, 0.0, -1.0], [[1.0, 0.0, -1.0], [-1.0, 0.0, -1.0], [0.0, 1.0, -1.0]])] {
        let b = g.pos.len() as u32;
        g.pos.extend_from_slice(&t);
        g.nrm.extend_from_slice(&[n; 3]);
        g.uv.extend_from_slice(&[[0.0; 2]; 3]);
        g.idx.extend_from_slice(&[b, b + 1, b + 2]);
    }
    g
}

/// what stands in the world (placeholders for the pictures and the measurement, until the town of wave 2): houses with
/// roofs in the town, a castle on the hill, trees in woods on the valley's sides, the river's water
struct World {
    land: Landscape,
    pyramid: Pyramid,
    /// (mesh: 0 cube, 1 roof, 2 ball, 3 prism; colour; transform)
    things: Vec<(usize, [f32; 3], render3d::Transform)>,
}

fn world(trees_max: usize) -> World {
    let land = Landscape::new(WORLD_SEED);
    let hf = land.generate().unwrap_or_else(|_| Heightfield::new(2, 2, 1.0, [0.0; 2], 4).unwrap());
    let mut things = Vec::new();
    let gh = |x: f64, z: f64| hf.height(x, z);
    let rot_y = |turn: bool| if turn { quat([0.0, 1.0, 0.0], core::f64::consts::FRAC_PI_2) } else { [0.0, 0.0, 0.0, 1.0] };
    let tr = |pos: V, rot: [f32; 4], scale: [f32; 3]| render3d::Transform { pos, rot, scale };
    let roads = land.roads();
    let near_road = |x: f64, z: f64, d: f64| {
        roads.iter().any(|r| r.windows(2).any(|w| {
            let (ax, az, bx, bz) = (w[0][0], w[0][1], w[1][0], w[1][1]);
            let (ex, ez) = (bx - ax, bz - az);
            let l2 = ex * ex + ez * ez;
            let t = if l2 > 0.0 { (((x - ax) * ex + (z - az) * ez) / l2).clamp(0.0, 1.0) } else { 0.0 };
            let (dx, dz) = (x - ax - t * ex, z - az - t * ez);
            dx * dx + dz * dz < d * d
        }))
    };
    // the town: houses on a grid with jitter, away from the river and the roads
    let (tc, tr_) = land.town();
    let walls = [[0.86, 0.82, 0.72], [0.9, 0.85, 0.64], [0.8, 0.78, 0.76], [0.84, 0.74, 0.62]];
    let roofs = [[0.55, 0.18, 0.1], [0.45, 0.2, 0.12], [0.5, 0.26, 0.16]];
    let step = 21.0;
    let mut k = 0u32;
    let (mut gz, end) = (tc[1] - tr_, tc[1] + tr_);
    while gz < end {
        let mut gx = tc[0] - tr_;
        while gx < tc[0] + tr_ {
            k += 1;
            let hsh = geom::height::hash(gx as i64, gz as i64, 77);
            let (jx, jz) = ((hsh & 255) as f64 / 255.0 * 5.0 - 2.5, ((hsh >> 8) & 255) as f64 / 255.0 * 5.0 - 2.5);
            let (x, z) = (gx + jx, gz + jz);
            let dc = cpu::sqrt((x - tc[0]) * (x - tc[0]) + (z - tc[1]) * (z - tc[1]));
            let river = (x - land.river_x(z)).abs();
            if dc < tr_ * (0.75 + 0.25 * ((hsh >> 16) & 255) as f64 / 255.0) && river > 28.0 && !near_road(x, z, 7.0) {
                let (sx, sz) = (4.0 + ((hsh >> 4) & 3) as f32, 5.0 + ((hsh >> 6) & 3) as f32);
                let wh = 6.0 + ((hsh >> 10) & 3) as f32;
                let turn = (hsh >> 12) & 1 == 1;
                let y = gh(x, z) - 0.5;
                things.push((0, walls[(k % 4) as usize], tr([x, y + wh as f64 * 0.5, z], rot_y(turn), [sx, wh * 0.5, sz])));
                things.push((1, roofs[(k % 3) as usize], tr([x, y + wh as f64, z], rot_y(turn), [sx + 0.5, 3.5, sz + 0.5])));
            }
            gx += step;
        }
        gz += step;
    }
    // a church in the middle
    let y = gh(tc[0], tc[1]) - 0.5;
    things.push((0, [0.82, 0.8, 0.76], tr([tc[0], y + 7.0, tc[1]], [0.0, 0.0, 0.0, 1.0], [7.0, 7.0, 15.0])));
    things.push((1, [0.35, 0.36, 0.4], tr([tc[0], y + 14.0, tc[1]], [0.0, 0.0, 0.0, 1.0], [7.5, 6.0, 15.5])));
    things.push((0, [0.82, 0.8, 0.76], tr([tc[0], y + 16.0, tc[1] + 17.0], [0.0, 0.0, 0.0, 1.0], [3.5, 16.0, 3.5])));
    // the castle on the hill: a keep, walls, towers
    let (c, r, _) = land.hill();
    let y = gh(c[0], c[1]) - 1.0;
    let stone = [0.64, 0.62, 0.58];
    things.push((0, stone, tr([c[0], y + 14.0, c[1]], [0.0, 0.0, 0.0, 1.0], [9.0, 14.0, 9.0])));
    things.push((1, [0.3, 0.32, 0.36], tr([c[0], y + 28.0, c[1]], [0.0, 0.0, 0.0, 1.0], [9.5, 6.0, 9.5])));
    let half = 0.3 * r;
    for (dx, dz, sx, sz) in [(0.0, -half, half, 1.2), (0.0, half, half, 1.2), (-half, 0.0, 1.2, half), (half, 0.0, 1.2, half)] {
        let (x, z) = (c[0] + dx, c[1] + dz);
        things.push((0, stone, tr([x, gh(x, z) + 3.0, z], [0.0, 0.0, 0.0, 1.0], [sx as f32, 4.5, sz as f32])));
    }
    for (dx, dz) in [(-half, -half), (half, -half), (-half, half), (half, half)] {
        let (x, z) = (c[0] + dx, c[1] + dz);
        things.push((3, stone, tr([x, gh(x, z) + 5.0, z], [0.0, 0.0, 0.0, 1.0], [3.0, 6.0, 3.0])));
    }
    // the river's water: a plate per 16 m along the valley, turned along the river, 1.8 m above its bed
    let mut z = 0.0;
    while z <= land.size {
        let x = land.river_x(z);
        let dx = land.river_x(z + 8.0) - land.river_x(z - 8.0);
        // (flat: turned about x by -90 degrees, then about y along the river)
        let along = quat([0.0, 1.0, 0.0], (dx / 16.0).atan2_approx());
        let flat = quat([1.0, 0.0, 0.0], -core::f64::consts::FRAC_PI_2);
        things.push((4, [0.16, 0.34, 0.5], tr([x, gh(x, z) + 1.8, z], mul_quat(along, flat), [7.5, 11.0, 1.0])));
        z += 16.0;
    }
    // woods on the valley's sides: trees on a grid of 8 m where a slow noise says wood, on meadow, away from town and roads
    let mut trees = 0;
    let mut gz = 4.0;
    'rows: while gz < land.size - 4.0 {
        let mut gx = 4.0;
        while gx < land.size - 4.0 {
            let hsh = geom::height::hash(gx as i64, gz as i64, 91);
            let (x, z) = (gx + (hsh & 255) as f64 / 255.0 * 6.0 - 3.0, gz + ((hsh >> 8) & 255) as f64 / 255.0 * 6.0 - 3.0);
            let wood = geom::height::noise2(x / 260.0, z / 260.0, 99) > 0.22 || (hsh >> 20) & 1023 < 3;
            if wood {
                let w = hf.layer_weights(x, z);
                let dt = cpu::sqrt((x - tc[0]) * (x - tc[0]) + (z - tc[1]) * (z - tc[1]));
                let dh = cpu::sqrt((x - c[0]) * (x - c[0]) + (z - c[1]) * (z - c[1]));
                if w[0] > 0.9 && dt > tr_ * 1.05 && dh > 0.45 * r && (x - land.river_x(z)).abs() > 30.0 && !near_road(x, z, 6.0) {
                    let size = 0.8 + ((hsh >> 12) & 255) as f32 / 255.0 * 0.5;
                    let y = gh(x, z);
                    things.push((3, [0.36, 0.24, 0.14], tr([x, y + 1.5 * size as f64, z], [0.0, 0.0, 0.0, 1.0], [0.35 * size, 1.5 * size, 0.35 * size])));
                    things.push((2, [0.18 + 0.06 * ((hsh >> 24) & 3) as f32 * 0.3, 0.4, 0.14], tr([x, y + 5.0 * size as f64, z], [0.0, 0.0, 0.0, 1.0], [3.0 * size, 3.8 * size, 3.0 * size])));
                    trees += 1;
                    if trees >= trees_max {
                        break 'rows;
                    }
                }
            }
            gx += 8.0;
        }
        gz += 8.0;
    }
    World { land, pyramid: Pyramid::new(hf), things }
}

/// the angle of a slope (small slopes: the series of atan, good to 1e-6 below 0.5)
trait Atan {
    fn atan2_approx(self) -> f64;
}

impl Atan for f64 {
    fn atan2_approx(self) -> f64 {
        let x = self.clamp(-0.5, 0.5);
        let x2 = x * x;
        x * (1.0 - x2 * (1.0 / 3.0 - x2 * (1.0 / 5.0 - x2 * (1.0 / 7.0 - x2 / 9.0))))
    }
}

/// the product a b of two quaternions (b first, then a)
fn mul_quat(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let (ax, ay, az, aw) = (a[0], a[1], a[2], a[3]);
    let (bx, by, bz, bw) = (b[0], b[1], b[2], b[3]);
    [aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx, aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz]
}

/// the world's renderer content: its layers' materials, a terrain of block 62 (or `block`), its things as instances
fn world_scene(r: &mut Renderer, w: &World, block: Option<u32>, class: render3d::GpuClass, things: bool, terrain: bool) -> gpu::Result<Scene> {
    let (mats, scales) = world_layers(r)?;
    let mut s = Scene::new(r)?;
    if terrain {
        let mut d = TerrainDesc::new(TerrainLayer::new(mats[0], scales[0]));
        for k in 1..4 {
            d.layers[k] = Some(TerrainLayer::new(mats[k], scales[k]));
        }
        d.sharpness = 0.35;
        d = d.for_class(class);
        if let Some(b) = block {
            // (as far as the default reaches: block 62, six levels, 4 km)
            let reach = TerrainDesc::new(TerrainLayer::new(mats[0], 1.0)).reach();
            d.block = b;
            d.levels = 1;
            while d.reach() < reach && d.levels < 16 {
                d.levels += 1;
            }
        }
        s.set_terrain(Some(&d))?;
    } else {
        // a flat ground at the valley's floor instead (the measurement without the terrain)
        let plate = plate();
        let m = r.add_mesh(&plate.data())?;
        let mut md = MaterialDesc::new(Material::color(0.3, 0.5, 0.2));
        md.toon = Some(world_look());
        let mat = r.add_material_desc(&md)?;
        let flat = quat([1.0, 0.0, 0.0], -core::f64::consts::FRAC_PI_2);
        s.add(render3d::Instance { mesh: m, material: mat, transform: render3d::Transform { pos: [1536.0, 96.0, 1536.0], rot: flat, scale: [4000.0, 4000.0, 1.0] } })?;
    }
    if things {
        let geos = [cube(), roof(), ball(6, 10), prism(8, 1.0), plate()];
        let mut meshes = Vec::new();
        for g in &geos {
            meshes.push(r.add_mesh(&g.data())?);
        }
        let mut mats: Vec<([f32; 3], MaterialId)> = Vec::new();
        for (mesh, color, t) in &w.things {
            let id = match mats.iter().find(|m| m.0 == *color) {
                Some(m) => m.1,
                None => {
                    let mut md = MaterialDesc::new(Material::color(color[0], color[1], color[2]));
                    md.toon = Some(world_look());
                    let id = r.add_material_desc(&md)?;
                    mats.push((*color, id));
                    id
                }
            };
            s.add(render3d::Instance { mesh: meshes[*mesh], material: id, transform: *t })?;
        }
    }
    Ok(s)
}

/// the four pictures of the user: (file, camera, sun, shadows' distance)
fn world_views(w: &World, aspect: f64) -> Vec<(&'static str, Camera, Sun, f64)> {
    let hf = &w.pyramid.levels[0];
    let gh = |x: f64, z: f64| hf.height(x, z);
    let (tc, _) = w.land.town();
    let (c, r, _) = w.land.hill();
    let day = Sun { direction: [0.35, 0.8, 0.45], color: [0.75 * core::f32::consts::PI; 3], ambient: [0.25, 0.27, 0.3] };
    // (low from the south-west, along the valley: the town in the light, long shadows towards the north-east)
    let evening = Sun { direction: [-0.5, 0.24, 0.83], color: [0.95 * core::f32::consts::PI, 0.72 * core::f32::consts::PI, 0.48 * core::f32::consts::PI], ambient: [0.16, 0.17, 0.25] };
    // in a field south of the town, all field 30 m ahead towards the hill too
    let mut field = [tc[0] + 300.0, tc[1] + 300.0];
    'f: for k in 0..300 {
        for j in 0..60 {
            let (x, z) = (tc[0] - 200.0 + 9.0 * j as f64, tc[1] + 420.0 + 4.0 * k as f64);
            let (dx, dz) = (c[0] - x, c[1] - z);
            let l = cpu::sqrt(dx * dx + dz * dz);
            let (ax, az) = (x + 30.0 * dx / l, z + 30.0 * dz / l);
            if hf.layer_weights(x, z)[2] > 0.95 && hf.layer_weights(ax, az)[2] > 0.95 {
                field = [x, z];
                break 'f;
            }
        }
    }
    let up = [0.0, 1.0, 0.0];
    vec![
        ("valley_from_above", Camera::look_at([tc[0] - 700.0, gh(tc[0], tc[1]) + 520.0, tc[1] + 950.0], [tc[0] + 250.0, gh(tc[0], tc[1]), tc[1] - 350.0], up, 0.9, aspect, 1.0, f64::INFINITY), day, 1500.0),
        ("from_castle_hill", Camera::look_at([c[0] - 0.33 * r, gh(c[0], c[1]) + 9.0, c[1] + 0.33 * r], [tc[0], gh(tc[0], tc[1]), tc[1]], up, 1.0, aspect, 0.3, f64::INFINITY), day, 800.0),
        ("field_eye_height", Camera::look_at([field[0], gh(field[0], field[1]) + 1.7, field[1]], [c[0], gh(c[0], c[1]) + 20.0, c[1]], up, 1.0, aspect, 0.1, f64::INFINITY), day, 300.0),
        ("evening_shadows", Camera::look_at([tc[0] + 260.0, gh(tc[0] + 260.0, tc[1] - 380.0) + 70.0, tc[1] - 380.0], [tc[0] - 40.0, gh(tc[0] - 40.0, tc[1] + 60.0), tc[1] + 60.0], up, 0.95, aspect, 0.3, f64::INFINITY), evening, 700.0),
    ]
}

#[cfg(not(target_arch = "wasm32"))]
/// --terrain-shots DIR [--res WxH] [--outline C]: the four pictures as PNGs (Voll, the sRGB of the shader, FXAA; outlines with
/// crease C)
pub fn terrain_shots(dir: &str) -> i32 {
    let mut t = T { fails: 0, validate: false, inst: None };
    let Some(g) = setup(&mut t) else { return 0 };
    let (w, h) = plat::arg_value("--res")
        .and_then(|r| {
            let mut p = r.split('x').filter_map(|x| x.parse::<u32>().ok());
            Some((p.next()?, p.next()?))
        })
        .unwrap_or((1920, 1080));
    let Some(dev) = t.res(g.adapter.create_device(&DeviceDesc::DEFAULT), "device") else { return 1 };
    let t0 = plat::time_us();
    let wd = world(60_000);
    out(&format!("the world: {:.1} s, {} things", (plat::time_us() - t0) as f64 * 1e-6, wd.things.len()));
    let Some(mut r) = t.res(Renderer::new(&dev, &RendererDesc::new(Format::Rgba8Unorm)), "Renderer::new") else { return 1 };
    let Some(mut s) = t.res(world_scene(&mut r, &wd, None, render3d::GpuClass::High, true, true), "the world") else { return 1 };
    // --outline C: outlines of 1 pixel with crease C (the files get "_outline"); else none
    let crease = plat::arg_value("--outline").and_then(|v| v.parse::<f32>().ok());
    if let Some(c) = crease {
        let mut o = render3d::Outline::new(1, [0.05, 0.05, 0.06, 1.0]);
        o.crease = c;
        let _ = s.set_outline(Some(&o));
    }
    s.set_antialias(render3d::Antialias::Fxaa);
    let Some(mut off) = t.res(Off::new(&dev, w, h, Format::Rgba8Unorm), "target") else { return 1 };
    for (name, cam, sun, dist) in world_views(&wd, w as f64 / h as f64) {
        s.set_camera(&cam);
        s.set_origin(cam.eye);
        s.set_sun(&sun);
        let _ = s.set_shadows(Some(&render3d::Shadows { cascades: 4, size: 2048, distance: dist, split: 0.8, reach: 400.0 }));
        if t.res(s.update_terrain(&Fed(&wd.pyramid)), "update_terrain").is_none() {
            return 1;
        }
        let sky = [0.42, 0.6, 0.85, 1.0];
        let Some(px) = shot_clear(&mut t, &dev, &mut off, &mut r, &mut s, name, sky) else { return 1 };
        let mut bgrx = vec![0u8; px.len()];
        for (a, b) in px.chunks_exact(4).zip(bgrx.chunks_exact_mut(4)) {
            b.copy_from_slice(&[a[2], a[1], a[0], 255]);
        }
        let file = format!("{dir}/{name}{}.png", if crease.is_some() { "_outline" } else { "" });
        let png = img_png::encode(&bgrx, w as usize, h as usize, w as usize * 4, false);
        t.ok(plat::write_file(&file, &png), &format!("write {file}: {w} x {h}, the camera at ({:.0}, {:.0}, {:.0})", cam.eye[0], cam.eye[1], cam.eye[2]));
    }
    out(&format!("adapter: {}", g.adapter.info().name));
    (t.fails > 0) as i32
}

#[cfg(not(target_arch = "wasm32"))]
/// --bench-terrain [--res 1080p|720p|WxH] [--frames F] [--warmup W] [--basis] [--block M] [--things] [--flat] [--plain]
/// [--no-shadows]: a drive along the valley's road (0.3 m a frame, 2 m above the ground, turning a little), the GPU's time
/// per frame; --things: the world's houses and trees (about 9000 instances near the road), --flat: a plate instead of the
/// terrain, --plain: no outlines and no FXAA; shadows and the terrain's block as Quality::of(device) says
pub fn bench_terrain() -> i32 {
    let mut t = T { fails: 0, validate: false, inst: None };
    let Some(g) = setup(&mut t) else { return 0 };
    let args = plat::args();
    let has = |a: &str| args.iter().any(|x| x == a);
    let num = |name: &str, d: usize| plat::arg_value(name).and_then(|v| v.parse::<usize>().ok()).unwrap_or(d);
    let (mut w, mut h) = (1920u32, 1080u32);
    if let Some(r) = plat::arg_value("--res") {
        (w, h) = match r.as_str() {
            "1080p" => (1920, 1080),
            "720p" => (1280, 720),
            "4k" => (3840, 2160),
            s => {
                let mut p = s.split('x').filter_map(|x| x.parse::<u32>().ok());
                (p.next().unwrap_or(1920), p.next().unwrap_or(1080))
            }
        };
    }
    let (frames, warmup) = (num("--frames", 300), num("--warmup", 60));
    let max_level = if has("--basis") { Level::Basis } else { Level::Voll };
    let Some(dev) = t.res(g.adapter.create_device(&DeviceDesc { max_level }), "device") else { return 1 };
    let q = render3d::Quality::of(&dev);
    let block = plat::arg_value("--block").and_then(|v| v.parse::<u32>().ok());
    let (things, flat) = (has("--things"), has("--flat"));
    let t0 = plat::time_us();
    let wd = world(if things { 60_000 } else { 0 });
    let gen_s = (plat::time_us() - t0) as f64 * 1e-6;
    let Some(mut r) = t.res(Renderer::new(&dev, &RendererDesc::new(Format::Rgba8Unorm)), "Renderer::new") else { return 1 };
    let Some(mut s) = t.res(world_scene(&mut r, &wd, block, q.class, things, !flat), "the world") else { return 1 };
    let shadows = if has("--no-shadows") { None } else { q.shadows };
    if t.res(s.set_shadows(shadows.as_ref()), "set_shadows").is_none() {
        return 1;
    }
    if !has("--plain") {
        let mut o = render3d::Outline::new(1, [0.05, 0.05, 0.06, 1.0]);
        o.crease = 3.0;
        let _ = s.set_outline(Some(&o));
        s.set_antialias(render3d::Antialias::Fxaa);
    }
    s.set_stats(true);
    if t.res(r.set_size(w, h), "set_size").is_none() {
        return 1;
    }
    let color = match t.res(dev.create_texture(&TextureDesc::d2(w, h, Format::Rgba8Unorm, TextureUsage::COLOR_TARGET | TextureUsage::COPY_SRC)), "target") {
        Some(c) => c,
        None => return 1,
    };
    let hf = &wd.pyramid.levels[0];
    let road: Vec<[f64; 2]> = wd.land.roads().into_iter().next().unwrap_or_default();
    let along = |u: f64| -> [f64; 2] {
        let f = (u * (road.len() - 1) as f64).clamp(0.0, (road.len() - 1) as f64 - 1e-9);
        let i = f as usize;
        let k = f - i as f64;
        [road[i][0] + (road[i + 1][0] - road[i][0]) * k, road[i][1] + (road[i + 1][1] - road[i][1]) * k]
    };
    let total = warmup + frames;
    let length = wd.land.size;
    let (mut upd, mut prep, mut pulled) = (Vec::new(), Vec::new(), 0u64);
    // (the frames' interval on the clock: with two frames in flight the GPU's time per frame where it is the bottleneck;
    // Metal has no timestamps)
    let mut interval = Vec::new();
    let mut last = 0u64;
    let mut origin = [f64::MAX; 3];
    for f in 0..total {
        if t.res(s.wait_slot(), "wait").is_none() {
            return 1;
        }
        let now = plat::time_us();
        if f > warmup {
            interval.push((now - last) as f64 / 1000.0);
        }
        last = now;
        let u = 0.25 + 0.3 * f as f64 / length;
        let p = along(u);
        let ahead = along(u + 40.0 / length);
        let (s1, c1) = cpu::sincos(f as f64 * 0.01);
        let eye = [p[0], hf.height(p[0], p[1]) + 2.0, p[1]];
        let look = [ahead[0] + 30.0 * s1, hf.height(ahead[0], ahead[1]) + 1.0 + 3.0 * c1, ahead[1]];
        let cam = Camera::look_at(eye, look, [0.0, 1.0, 0.0], 1.0, w as f64 / h as f64, 0.1, f64::INFINITY);
        s.set_camera(&cam);
        if (eye[0] - origin[0]).abs().max((eye[2] - origin[2]).abs()) > 64.0 {
            origin = eye;
            s.set_origin(eye);
        }
        let ta = plat::time_us();
        if !flat {
            match t.res(s.update_terrain(&Fed(&wd.pyramid)), "update_terrain") {
                Some(up) => pulled += if f >= warmup { up.samples } else { 0 },
                None => return 1,
            }
        }
        let tb = plat::time_us();
        if t.res(s.prepare(&mut r), "prepare").is_none() {
            return 1;
        }
        let tc = plat::time_us();
        let Some(mut e) = t.res(dev.encoder(), "encoder") else { return 1 };
        let first = f == 0;
        let ca = ColorAttachment { view: color.view(), load: Load::Clear, clear: [0.42, 0.6, 0.85, 1.0], store: true,
                                   before: if first { Layout::Undefined } else { Layout::ColorTarget }, after: Layout::ColorTarget };
        if t.res(r.record(&mut e, &s, ca, None), "record").is_none() {
            return 1;
        }
        let Some(cmd) = t.res(e.finish(), "finish") else { return 1 };
        let Some(id) = t.res(dev.queue().submit([cmd]), "submit") else { return 1 };
        s.submitted(id);
        if f >= warmup {
            upd.push((tb - ta) as f64 / 1000.0);
            prep.push((tc - tb) as f64 / 1000.0);
        }
    }
    let _ = t.res(dev.wait_idle(), "wait_idle");
    s.collect_stats();
    let st = s.take_stats();
    let m: Vec<_> = st.iter().filter(|x| x.frame as usize >= warmup).collect();
    let med = |mut v: Vec<f64>| -> (f64, f64) {
        if v.is_empty() {
            return (0.0, 0.0);
        }
        v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
        (v[v.len() / 2], v[(v.len() * 95 / 100).min(v.len() - 1)])
    };
    let gpu = med(m.iter().filter_map(|x| x.stamps.map(|a| a[3] - a[0])).collect());
    let draw = med(m.iter().filter_map(|x| x.stamps.map(|_| x.draw)).collect());
    let depth = med(m.iter().filter_map(|x| x.stamps.map(|_| x.cascades.iter().map(|c| c[1]).sum::<f64>())).collect());
    let (u, p, iv) = (med(upd), med(prep), med(interval));
    let info = s.terrain_info();
    out(&format!("bench-terrain: {} ({:?}, class {:?}), {w} x {h}, {frames} frames after {warmup}; the world in {gen_s:.1} s, {} instances; {}{}{}",
                 g.adapter.info().name, dev.level(), q.class, s.len(), if flat { "a plate instead of the terrain" } else { "the terrain" },
                 shadows.map_or(String::from(", no shadows"), |sh| format!(", shadows {} x {}", sh.cascades, sh.size)), if has("--plain") { ", no outlines, no FXAA" } else { ", outlines and FXAA" }));
    if let Some(i) = &info {
        let d = s.terrain().unwrap_or(TerrainDesc::new(TerrainLayer::new(MaterialId(0), 1.0)));
        out(&format!("  terrain: block {} ({} cells a window, {} levels, reach {:.0} m), on the GPU {:.1} MiB; last frame {} patches / {} triangles for the camera, {} / {} in the cascades",
                     d.block, i.window, d.levels, d.reach(), i.gpu_bytes as f64 / 1048576.0, i.patches[0], i.triangles[0], i.patches[1..].iter().sum::<u32>(), i.triangles[1..].iter().sum::<u64>()));
    }
    out(&format!("  GPU per frame: {:.3} ms median, {:.3} p95; main pass {:.3} ms, the cascades' depth passes {:.3} ms (medians); frame interval {:.3} ms median, {:.3} p95",
                 gpu.0, gpu.1, draw.0, depth.0, iv.0, iv.1));
    out(&format!("  CPU: update_terrain {:.3} ms median ({:.3} p95), {:.0} samples a frame; prepare {:.3} ms median", u.0, u.1, pulled as f64 / frames as f64, p.0));
    (t.fails > 0) as i32
}

/// (GAME2 wave 1c) the test landscapes' checksums without a GPU (`--landscape`; in the browser's build too, which
/// tests/landscape_node.mjs runs in Node): exit 0 when both are LANDSCAPE_SUMS
pub fn landscape_sums() -> i32 {
    let say = |s: &str| {
        plat::write_stdout(s.as_bytes());
        plat::write_stdout(b"\n");
    };
    let mut l = Landscape::new(7);
    l.size = 512.0;
    let a = l.generate().map(|h| h.checksum()).unwrap_or(0);
    let mut l3 = Landscape::new(3);
    l3.spacing = 4.0;
    let b = l3.generate().map(|h| h.checksum()).unwrap_or(0);
    let good = [a, b] == LANDSCAPE_SUMS;
    say(&format!("landscape checksums {a:016x} {b:016x}: {}", if good { "as on every target" } else { "FAIL, not LANDSCAPE_SUMS" }));
    if good { 0 } else { 1 }
}

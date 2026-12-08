// lookscene -- (GAME2 wave 2b) the test street of the picture of style 1, for the user's pictures and the measurements
// (render3dtest --look-shots DIR, --bench-look): three houses with plastered ground floors, half-timbered upper floors,
// recessed windows with frames, sills and shutters, tiled gable roofs with chimneys; an arcade of four columns; a street of
// a made-up cobble pavement and a kerb of slabs; a figure of balls and capsules; a lantern; hills of the terrain beyond.
// Every texture is made here (value noise, no file): cobbles, plaster, timber, roof tiles, sandstone, shutters, grass,
// rock, a field, and the fine detail textures; normal maps from heights.  Placeholders for the style sample's real models
// (wave 2c), which are made in modeltool.

use alloc::vec;
use alloc::vec::Vec;

use gpu::*;
use render3d::{Ao, AutoExposure, Bloom, Camera, Detail, Grade, Instance, Light, Lut, Material, MaterialDesc, MaterialId, MeshData, Renderer, Scene,
               Shadows, SkyLight, SoftShadows, Sun, TerrainDesc, TerrainLayer, TerrainSource, TextureData, TextureRef, Tonemap, Transform};

use crate::cpu;

type V = [f64; 3];

// ---------------------------------------------------------------- noise and textures

/// a hash of a lattice point to 0 ..= 1
fn hash(x: i32, y: i32, seed: u32) -> f64 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0x00ff_ffff) as f64 / 16_777_215.0
}

/// value noise of period p (lattice cells) at (x, y) in cells, smooth (quintic), 0 ..= 1
fn vnoise(x: f64, y: f64, p: i32, seed: u32) -> f64 {
    let (fx, fy) = (cpu::floor(x), cpu::floor(y));
    let (ix, iy) = (fx as i32, fy as i32);
    let (tx, ty) = (x - fx, y - fy);
    let s = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (sx, sy) = (s(tx), s(ty));
    let m = |v: i32| v.rem_euclid(p);
    let a = hash(m(ix), m(iy), seed);
    let b = hash(m(ix + 1), m(iy), seed);
    let c = hash(m(ix), m(iy + 1), seed);
    let d = hash(m(ix + 1), m(iy + 1), seed);
    let top = a + (b - a) * sx;
    let bot = c + (d - c) * sx;
    top + (bot - top) * sy
}

/// octaves of value noise over the unit square (tiling), base period p, 0 ..= 1
fn fbm(u: f64, v: f64, p: i32, octaves: u32, seed: u32) -> f64 {
    let (mut sum, mut amp, mut norm, mut per) = (0.0, 0.5, 0.0, p);
    for o in 0..octaves {
        sum += amp * vnoise(u * per as f64, v * per as f64, per, seed + o * 101);
        norm += amp;
        amp *= 0.5;
        per *= 2;
    }
    sum / norm
}

/// a texture of n x n from a function of (u, v) to (rgb 0 ..= 1, height 0 ..= 1)
struct Tex {
    n: u32,
    rgb: Vec<[f64; 3]>,
    height: Vec<f64>,
}

impl Tex {
    fn make(n: u32, f: &dyn Fn(f64, f64) -> ([f64; 3], f64)) -> Tex {
        let mut rgb = Vec::with_capacity((n * n) as usize);
        let mut height = Vec::with_capacity((n * n) as usize);
        for y in 0..n {
            for x in 0..n {
                let (c, h) = f((x as f64 + 0.5) / n as f64, (y as f64 + 0.5) / n as f64);
                rgb.push(c);
                height.push(h);
            }
        }
        Tex { n, rgb, height }
    }

    /// the colour as sRGB bytes
    fn albedo(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.rgb.len() * 4);
        for c in &self.rgb {
            out.extend_from_slice(&[cpu::srgb_encode(c[0]), cpu::srgb_encode(c[1]), cpu::srgb_encode(c[2]), 255]);
        }
        out
    }

    /// the colour as linear bytes (a detail albedo: 0.5 changes nothing)
    fn linear(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.rgb.len() * 4);
        for c in &self.rgb {
            let b = |v: f64| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            out.extend_from_slice(&[b(c[0]), b(c[1]), b(c[2]), 255]);
        }
        out
    }

    /// a tangent-space normal map from the heights (strength: height units per texel's width), wrapping
    fn normals(&self, strength: f64) -> Vec<u8> {
        let n = self.n as i32;
        let at = |x: i32, y: i32| self.height[(y.rem_euclid(n) * n + x.rem_euclid(n)) as usize];
        let mut out = Vec::with_capacity(self.height.len() * 4);
        for y in 0..n {
            for x in 0..n {
                let dx = (at(x + 1, y) - at(x - 1, y)) * 0.5 * strength;
                // (v grows down the image, glTF's +y is up: the slope in -v)
                let dy = (at(x, y - 1) - at(x, y + 1)) * 0.5 * strength;
                let l = cpu::sqrt(dx * dx + dy * dy + 1.0);
                let e = |v: f64| ((v * 0.5 + 0.5) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
                out.extend_from_slice(&[e(-dx / l), e(-dy / l), e(1.0 / l), 255]);
            }
        }
        out
    }
}

fn lerp3(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn scale3(a: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// cobbles: rows of rounded stones, staggered, mortar between, each stone its own shade
fn cobbles() -> Tex {
    Tex::make(512, &|u, v| {
        let rows = 8.0;
        let row = cpu::floor(v * rows);
        let fv = v * rows - row;
        let shift = if (row as i64) % 2 == 0 { 0.0 } else { 0.5 };
        let cols = 6.0;
        let uu = u * cols + shift;
        let col = cpu::floor(uu);
        let fu = uu - col;
        let id = ((col as i32).rem_euclid(cols as i32), row as i32);
        let jit = hash(id.0, id.1, 7);
        // the stone: a rounded rectangle, a little smaller than its cell, its edges wavy
        let wob = 0.04 * (fbm(u, v, 16, 2, 3) - 0.5);
        let ex = (fu - 0.5).abs() * 2.0;
        let ey = (fv - 0.5).abs() * 2.0;
        let d = cpu::sqrt(cpu::sqrt(ex * ex * ex * ex + ey * ey * ey * ey)) + wob;
        let stone = 1.0 - smooth(0.78 + 0.06 * jit, 0.92, d);
        let dome = stone * (1.0 - 0.35 * d * d) + 0.08 * fbm(u, v, 32, 3, 11);
        let base = lerp3([0.42, 0.40, 0.37], [0.58, 0.52, 0.45], jit);
        let tint = 0.82 + 0.3 * fbm(u, v, 24, 4, 5);
        let mortar = [0.36, 0.33, 0.28];
        let c = lerp3(scale3(mortar, 0.8 + 0.3 * fbm(u, v, 64, 2, 9)), scale3(base, tint), stone);
        (c, dome)
    })
}

/// plaster: warm off-white, mottled, a fine grain
fn plaster(seed: u32, tint: [f64; 3]) -> Tex {
    Tex::make(512, &|u, v| {
        let low = fbm(u, v, 4, 4, seed);
        let fine = fbm(u, v, 64, 3, seed + 50);
        let c = scale3(tint, 0.86 + 0.16 * low + 0.06 * (fine - 0.5));
        (c, 0.6 * fine + 0.4 * low)
    })
}

/// timber: dark oak along u, a grain of stretched noise, cracks
fn timber() -> Tex {
    Tex::make(256, &|u, v| {
        let grain = fbm(u * 0.25 + 0.03 * fbm(u, v, 4, 2, 21), v * 4.0, 8, 4, 23);
        let ring = (grain * 18.0) - cpu::floor(grain * 18.0);
        let crack = smooth(0.0, 0.08, ring);
        let c = scale3([0.27, 0.17, 0.10], 0.75 + 0.35 * grain * crack);
        (c, 0.5 * grain + 0.5 * crack)
    })
}

/// roof tiles: rows of round tiles, each overlapping the row below, terracotta of varied firing
fn tiles() -> Tex {
    Tex::make(512, &|u, v| {
        let rows = 8.0;
        let row = cpu::floor(v * rows);
        let fv = v * rows - row;
        let shift = if (row as i64) % 2 == 0 { 0.0 } else { 0.5 };
        let cols = 8.0;
        let uu = u * cols + shift;
        let col = cpu::floor(uu);
        let fu = uu - col;
        let jit = hash((col as i32).rem_euclid(cols as i32), row as i32, 31);
        // round across, thicker towards the lower edge (fv 1), a shadow line where the next row lies on it
        let round = (fu * core::f64::consts::PI).sin_cos_free();
        let h = round * (0.4 + 0.6 * fv) - 0.25 * smooth(0.0, 0.12, 0.12 - fv);
        let base = lerp3([0.52, 0.22, 0.13], [0.64, 0.33, 0.20], jit);
        let c = scale3(base, (0.7 + 0.35 * round) * (0.8 + 0.25 * fbm(u, v, 32, 3, 37)) * (0.75 + 0.25 * smooth(0.0, 0.2, fv)));
        (c, h)
    })
}

/// sandstone: warm, banded, grainy
fn sandstone() -> Tex {
    Tex::make(512, &|u, v| {
        let band = fbm(u * 0.5, v * 2.0, 4, 3, 41);
        let grain = fbm(u, v, 64, 3, 43);
        let c = scale3([0.70, 0.61, 0.46], 0.85 + 0.15 * band + 0.1 * (grain - 0.5));
        (c, 0.5 * band + 0.5 * grain)
    })
}

/// shutters: green painted planks
fn shutters() -> Tex {
    Tex::make(256, &|u, v| {
        let planks = 6.0;
        let f = u * planks - cpu::floor(u * planks);
        let gap = smooth(0.0, 0.06, f) * smooth(0.0, 0.06, 1.0 - f);
        let wear = fbm(u, v, 16, 3, 51);
        let c = scale3(lerp3([0.20, 0.33, 0.24], [0.30, 0.42, 0.30], wear), 0.6 + 0.4 * gap);
        (c, gap)
    })
}

/// grass, rock and a field for the terrain
fn grass() -> Tex {
    Tex::make(256, &|u, v| {
        let a = fbm(u, v, 8, 4, 61);
        let b = fbm(u, v, 64, 2, 63);
        (lerp3([0.20, 0.33, 0.10], [0.36, 0.46, 0.16], a * 0.7 + b * 0.3), 0.4 * a + 0.6 * b)
    })
}

fn rock() -> Tex {
    Tex::make(256, &|u, v| {
        let a = fbm(u, v, 8, 5, 71);
        (scale3([0.48, 0.45, 0.41], 0.7 + 0.5 * a), a)
    })
}

fn field() -> Tex {
    Tex::make(256, &|u, v| {
        let rows = (v * 16.0 - cpu::floor(v * 16.0) - 0.5).abs();
        let a = fbm(u, v, 16, 3, 81);
        (scale3([0.56, 0.47, 0.30], 0.75 + 0.3 * a + 0.1 * rows), 1.0 - rows)
    })
}

/// the fine detail: an albedo about 0.5 (linear) and bumps
fn fine() -> Tex {
    Tex::make(256, &|u, v| {
        let a = fbm(u, v, 32, 3, 91);
        let g = 0.5 + 0.22 * (a - 0.5);
        ([g, g, g], a)
    })
}

/// (sin without the library's: cpu::sincos)
trait SinFree {
    fn sin_cos_free(self) -> f64;
}

impl SinFree for f64 {
    fn sin_cos_free(self) -> f64 {
        cpu::sincos(self).0
    }
}

// ---------------------------------------------------------------- meshes

/// a mesh being built
#[derive(Default)]
struct Mesh {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
}

fn f3(v: V) -> [f32; 3] {
    [v[0] as f32, v[1] as f32, v[2] as f32]
}

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn mul(a: V, k: f64) -> V {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn norm(a: V) -> V {
    let l = cpu::sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2]);
    if l > 0.0 { mul(a, 1.0 / l) } else { a }
}

impl Mesh {
    fn data(&self) -> MeshData<'_> {
        MeshData { positions: &self.pos, normals: &self.nrm, uvs: &self.uv, indices: &self.idx }
    }

    /// a quad o, o + a, o + a + b, o + b (counter-clockwise from the side a x b points to), uv in world units over `uvs`
    fn quad(&mut self, o: V, a: V, b: V, uvs: f64, uv0: [f64; 2]) {
        let n = norm(cross(a, b));
        let (la, lb) = (cpu::sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2]), cpu::sqrt(b[0] * b[0] + b[1] * b[1] + b[2] * b[2]));
        let k = self.pos.len() as u32;
        for (p, t) in [(o, [0.0, 0.0]), (add(o, a), [la, 0.0]), (add(add(o, a), b), [la, lb]), (add(o, b), [0.0, lb])] {
            self.pos.push(f3(p));
            self.nrm.push(f3(n));
            // (v grows downwards in an image: up the quad is -v)
            self.uv.push([((uv0[0] + t[0]) / uvs) as f32, ((uv0[1] - t[1]) / uvs) as f32]);
        }
        self.idx.extend_from_slice(&[k, k + 1, k + 2, k, k + 2, k + 3]);
    }

    /// a box between lo and hi, its faces' uv in world units over uvs
    fn cuboid(&mut self, lo: V, hi: V, uvs: f64) {
        self.oriented(mul(add(lo, hi), 0.5), mul(sub(hi, lo), 0.5), [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], uvs);
    }

    /// a box turned about its centre: centre c, half sizes h, its axes ax (unit, at right angles)
    fn oriented(&mut self, c: V, h: V, ax: [V; 3], uvs: f64) {
        let p = |sx: f64, sy: f64, sz: f64| add(add(add(c, mul(ax[0], sx * h[0])), mul(ax[1], sy * h[1])), mul(ax[2], sz * h[2]));
        let (ex, ey, ez) = (mul(ax[0], 2.0 * h[0]), mul(ax[1], 2.0 * h[1]), mul(ax[2], 2.0 * h[2]));
        self.quad(p(-1.0, -1.0, 1.0), ex, ey, uvs, [0.0, 0.0]);
        self.quad(p(1.0, -1.0, -1.0), mul(ex, -1.0), ey, uvs, [0.0, 0.0]);
        self.quad(p(1.0, -1.0, 1.0), mul(ez, -1.0), ey, uvs, [0.0, 0.0]);
        self.quad(p(-1.0, -1.0, -1.0), ez, ey, uvs, [0.0, 0.0]);
        self.quad(p(-1.0, 1.0, 1.0), ex, mul(ez, -1.0), uvs, [0.0, 0.0]);
        self.quad(p(-1.0, -1.0, -1.0), ex, ez, uvs, [0.0, 0.0]);
    }

    /// a cylinder about y from y0 to y1 at (x, z), radius r, k sides, smooth normals, uv around and up in world units / uvs
    fn cylinder(&mut self, x: f64, z: f64, y0: f64, y1: f64, r: f64, k: u32, uvs: f64) {
        let base = self.pos.len() as u32;
        for i in 0..=k {
            let a = i as f64 / k as f64 * core::f64::consts::TAU;
            let (s, c) = cpu::sincos(a);
            for y in [y0, y1] {
                self.pos.push(f3([x + r * s, y, z + r * c]));
                self.nrm.push(f3([s, 0.0, c]));
                self.uv.push([(a * r / uvs) as f32, (-y / uvs) as f32]);
            }
        }
        for i in 0..k {
            let a = base + 2 * i;
            self.idx.extend_from_slice(&[a, a + 2, a + 3, a, a + 3, a + 1]);
        }
    }

    /// a ball at c of radius r (smooth)
    fn sphere(&mut self, c: V, r: f64, stacks: u32, slices: u32) {
        let base = self.pos.len() as u32;
        for j in 0..=stacks {
            let (sj, cj) = cpu::sincos(j as f64 / stacks as f64 * core::f64::consts::PI);
            for i in 0..=slices {
                let (si, ci) = cpu::sincos(i as f64 / slices as f64 * core::f64::consts::TAU);
                let n = [sj * si, cj, sj * ci];
                self.pos.push(f3(add(c, mul(n, r))));
                self.nrm.push(f3(n));
                self.uv.push([i as f32 / slices as f32, j as f32 / stacks as f32]);
            }
        }
        let row = slices + 1;
        for j in 0..stacks {
            for i in 0..slices {
                let (a, b, cc, d) = (base + j * row + i, base + j * row + i + 1, base + (j + 1) * row + i, base + (j + 1) * row + i + 1);
                self.idx.extend_from_slice(&[a, cc, d, a, d, b]);
            }
        }
    }

    /// a capsule from a to b of radius r: a cylinder and two half balls (smooth)
    fn capsule(&mut self, a: V, b: V, r: f64) {
        let axis = norm(sub(b, a));
        let t = if axis[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
        let e1 = norm(cross(t, axis));
        let e2 = cross(axis, e1);
        let (k, st) = (20u32, 8u32);
        let base = self.pos.len() as u32;
        // rings from the half ball at a over the cylinder to the half ball at b
        let mut rings = 0u32;
        for j in 0..=2 * st + 1 {
            let (c, off) = if j <= st {
                let ang = core::f64::consts::FRAC_PI_2 * (1.0 - j as f64 / st as f64);
                (a, -ang)
            } else {
                let ang = core::f64::consts::FRAC_PI_2 * ((j - st - 1) as f64 / st as f64);
                (b, ang)
            };
            let (so, co) = cpu::sincos(off);
            for i in 0..=k {
                let (s, cc) = cpu::sincos(i as f64 / k as f64 * core::f64::consts::TAU);
                let n = add(add(mul(e1, cc * co), mul(e2, s * co)), mul(axis, so));
                self.pos.push(f3(add(c, mul(n, r))));
                self.nrm.push(f3(n));
                self.uv.push([i as f32 / k as f32, j as f32 / (2 * st + 1) as f32]);
            }
            rings += 1;
        }
        let row = k + 1;
        for j in 0..rings - 1 {
            for i in 0..k {
                let (p, q, s, u) = (base + j * row + i, base + j * row + i + 1, base + (j + 1) * row + i, base + (j + 1) * row + i + 1);
                self.idx.extend_from_slice(&[p, q, u, p, u, s]);
            }
        }
    }
}

// ---------------------------------------------------------------- the houses

/// a wall in its own frame: o its lower left corner, u along it (unit), n outwards; w wide, h high, holes (u0, u1, v0, v1)
/// recessed by `depth` with the glass at the back; into `wall` (the face and the reveals) and `glass`
#[allow(clippy::too_many_arguments)]
fn wall_with_holes(wall: &mut Mesh, glass: &mut Mesh, o: V, u: V, n: V, w: f64, h: f64, holes: &[[f64; 4]], depth: f64, uvs: f64) {
    let up = [0.0, 1.0, 0.0];
    let at = |a: f64, b: f64| add(add(o, mul(u, a)), mul(up, b));
    let mut xs = vec![0.0, w];
    let mut ys = vec![0.0, h];
    for hl in holes {
        xs.extend_from_slice(&[hl[0], hl[1]]);
        ys.extend_from_slice(&[hl[2], hl[3]]);
    }
    xs.sort_by(|a, b| a.total_cmp(b));
    ys.sort_by(|a, b| a.total_cmp(b));
    xs.dedup();
    ys.dedup();
    // the uv's origin along the wall: its place along u (a world measure, so neighbouring walls continue)
    let u_at = dotv(o, u);
    for j in 0..ys.len() - 1 {
        for i in 0..xs.len() - 1 {
            let (cx, cy) = ((xs[i] + xs[i + 1]) * 0.5, (ys[j] + ys[j + 1]) * 0.5);
            if holes.iter().any(|hl| cx > hl[0] && cx < hl[1] && cy > hl[2] && cy < hl[3]) {
                continue;
            }
            wall.quad(at(xs[i], ys[j]), mul(u, xs[i + 1] - xs[i]), [0.0, ys[j + 1] - ys[j], 0.0], uvs, [u_at + xs[i], -ys[j]]);
        }
    }
    let back = mul(n, -depth);
    for hl in holes {
        let (a, b, c, d) = (hl[0], hl[1], hl[2], hl[3]);
        // the reveals: bottom (facing up), top (down), left (towards +u), right (towards -u)
        wall.quad(at(a, c), mul(u, b - a), back, uvs, [0.0, 0.0]);
        wall.quad(at(a, d), back, mul(u, b - a), uvs, [0.0, 0.0]);
        wall.quad(at(a, c), back, [0.0, d - c, 0.0], uvs, [0.0, 0.0]);
        wall.quad(at(b, c), [0.0, d - c, 0.0], back, uvs, [0.0, 0.0]);
        glass.quad(add(at(a, c), back), mul(u, b - a), [0.0, d - c, 0.0], 1.0, [0.0, 0.0]);
    }
}

pub(crate) fn dotv(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// the meshes of the street by material
#[derive(Default)]
struct Parts {
    plaster: Mesh,
    plaster2: Mesh,
    timber: Mesh,
    stone: Mesh,
    glass: Mesh,
    frame: Mesh,
    shutter: Mesh,
    roof: Mesh,
    paving: Mesh,
    kerb: Mesh,
    jacket: Mesh,
    trousers: Mesh,
    skin: Mesh,
    hat: Mesh,
    iron: Mesh,
    lamp: Mesh,
}

/// a house of `floors` floors along the street (x), its front at z = z0 facing +z: w wide, d deep; at x0
fn house(p: &mut Parts, x0: f64, z0: f64, w: f64, d: f64, floors: u32, tint2: bool) {
    let fh = 3.0;
    let h = fh * floors as f64;
    let front_o = [x0, 0.0, z0];
    let side_o = [x0 + w, 0.0, z0];
    // windows: per floor a row, the ground floor a door in the middle
    let per = ((w - 1.0) / 1.7) as u32;
    let mut holes = Vec::new();
    for f in 0..floors {
        for i in 0..per {
            let cx = 0.5 + (w - 1.0) * (i as f64 + 0.5) / per as f64;
            if f == 0 && i == per / 2 {
                holes.push([cx - 0.55, cx + 0.55, 0.0, 2.3]);
            } else {
                let y0 = f as f64 * fh + if f == 0 { 0.9 } else { 0.85 };
                holes.push([cx - 0.45, cx + 0.45, y0, y0 + 1.35]);
            }
        }
    }
    let body = if tint2 { &mut p.plaster2 } else { &mut p.plaster };
    wall_with_holes(body, &mut p.glass, front_o, [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], w, h, &holes, 0.22, 2.0);
    // the side towards +x: two windows a floor
    let mut side = Vec::new();
    for f in 1..floors {
        for i in 0..2 {
            let cx = 1.0 + (d - 2.0) * (i as f64 + 0.5) / 2.0;
            let y0 = f as f64 * fh + 0.85;
            side.push([cx - 0.4, cx + 0.4, y0, y0 + 1.3]);
        }
    }
    wall_with_holes(body, &mut p.glass, side_o, [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], d, h, &side, 0.22, 2.0);
    // (the left side and the back, plain)
    body.quad([x0, 0.0, z0 - d], [0.0, 0.0, d], [0.0, h, 0.0], 2.0, [0.0, 0.0]);
    body.quad([x0 + w, 0.0, z0 - d], [-w, 0.0, 0.0], [0.0, h, 0.0], 2.0, [0.0, 0.0]);
    // window frames, sills, shutters (not the door)
    for hl in &holes {
        let (a, b, c, dd) = (hl[0], hl[1], hl[2], hl[3]);
        if c < 0.1 {
            // the door: a dark timber leaf in the recess
            p.timber.cuboid([x0 + a + 0.05, 0.0, z0 - 0.2], [x0 + b - 0.05, dd - 0.05, z0 - 0.14], 1.0);
            continue;
        }
        let zf = z0 - 0.17;
        let t = 0.06;
        p.frame.cuboid([x0 + a, c, zf], [x0 + b, c + t, zf + 0.06], 1.0);
        p.frame.cuboid([x0 + a, dd - t, zf], [x0 + b, dd, zf + 0.06], 1.0);
        p.frame.cuboid([x0 + a, c, zf], [x0 + a + t, dd, zf + 0.06], 1.0);
        p.frame.cuboid([x0 + b - t, c, zf], [x0 + b, dd, zf + 0.06], 1.0);
        let mid = (a + b) * 0.5;
        p.frame.cuboid([x0 + mid - 0.025, c, zf], [x0 + mid + 0.025, dd, zf + 0.05], 1.0);
        let my = c + (dd - c) * 0.62;
        p.frame.cuboid([x0 + a, my - 0.025, zf], [x0 + b, my + 0.025, zf + 0.05], 1.0);
        p.stone.cuboid([x0 + a - 0.08, c - 0.08, z0 - 0.05], [x0 + b + 0.08, c, z0 + 0.08], 1.0);
        // shutters, opened against the wall
        let sw = (b - a) * 0.5;
        p.shutter.cuboid([x0 + a - sw - 0.04, c, z0 + 0.0], [x0 + a - 0.04, dd, z0 + 0.04], 1.0);
        p.shutter.cuboid([x0 + b + 0.04, c, z0 + 0.0], [x0 + b + sw + 0.04, dd, z0 + 0.04], 1.0);
    }
    // half-timbering on the upper floors: sills and plates at the floors, posts, braces
    let bt = 0.09;
    for f in 1..=floors {
        let y = f as f64 * fh;
        p.timber.cuboid([x0 - 0.02, y - 0.22, z0 - 0.02], [x0 + w + 0.02, y - 0.02, z0 + bt], 0.8);
        if f < floors {
            p.timber.cuboid([x0 - 0.02, y + 0.0, z0 - 0.02], [x0 + w + 0.02, y + 0.18, z0 + bt], 0.8);
        }
    }
    for f in 1..floors {
        let y0 = f as f64 * fh + 0.18;
        let y1 = (f + 1) as f64 * fh - 0.22;
        let mut posts = vec![0.0, w - 0.18];
        for hl in &holes {
            if hl[2] > f as f64 * fh && hl[2] < (f + 1) as f64 * fh {
                posts.push(hl[0] - 0.2);
                posts.push(hl[1] + 0.02);
            }
        }
        for px in &posts {
            p.timber.cuboid([x0 + px, y0, z0 - 0.02], [x0 + px + 0.18, y1, z0 + bt], 0.8);
        }
        // braces at both ends, diagonal from the sill to the post
        for (xa, xb) in [(0.18, 1.0), (w - 0.18, w - 1.0)] {
            let a3 = [x0 + xa, y0 + 0.1, z0 + bt * 0.5 - 0.01];
            let b3 = [x0 + xb, y1 - 0.4, z0 + bt * 0.5 - 0.01];
            let along = norm(sub(b3, a3));
            let len = cpu::sqrt(dotv(sub(b3, a3), sub(b3, a3)));
            let c = mul(add(a3, b3), 0.5);
            let side = norm(cross([0.0, 0.0, 1.0], along));
            p.timber.oriented(c, [len * 0.5, 0.08, bt * 0.5 + 0.01], [along, side, [0.0, 0.0, 1.0]], 0.8);
        }
    }
    // the roof: a gable along x, its slopes 45 degrees, an overhang
    let oh = 0.45;
    let rh = d * 0.5;
    let ridge = [0.0, h + rh, z0 - d * 0.5];
    let eave_f = [0.0, h - oh, z0 + oh];
    let eave_b = [0.0, h - oh, z0 - d - oh];
    let (xa, xb) = (x0 - oh * 0.6, x0 + w + oh * 0.6);
    for (eave, sign) in [(eave_f, 1.0), (eave_b, -1.0)] {
        let down = sub(eave, ridge);
        let along = [xb - xa, 0.0, 0.0];
        let o = [xa, ridge[1], ridge[2]];
        if sign > 0.0 {
            p.roof.quad(o, down, along, 2.0, [0.0, 0.0]);
            // (its underside)
            p.timber.quad(add(add(o, along), [0.0, -0.08, 0.0]), down, mul(along, -1.0), 2.0, [0.0, 0.0]);
        } else {
            p.roof.quad(add(o, along), down, mul(along, -1.0), 2.0, [0.0, 0.0]);
            p.timber.quad(add(o, [0.0, -0.08, 0.0]), down, along, 2.0, [0.0, 0.0]);
        }
    }
    // the gables: triangles of plaster at both ends
    for (x, dir) in [(x0, -1.0), (x0 + w, 1.0)] {
        let k = body.pos.len() as u32;
        let tri = [[x, h, z0], [x, h, z0 - d], [x, h + rh - 0.05, z0 - d * 0.5]];
        for q in tri {
            body.pos.push(f3(q));
            body.nrm.push([dir as f32, 0.0, 0.0]);
            body.uv.push([(-q[2] / 2.0) as f32, (-q[1] / 2.0) as f32]);
        }
        if dir > 0.0 {
            body.idx.extend_from_slice(&[k, k + 1, k + 2]);
        } else {
            body.idx.extend_from_slice(&[k, k + 2, k + 1]);
        }
    }
    // a chimney
    p.stone.cuboid([x0 + w * 0.7, h + rh * 0.4, z0 - d * 0.55], [x0 + w * 0.7 + 0.55, h + rh + 0.9, z0 - d * 0.55 + 0.55], 1.0);
    // the ground floor's plinth of sandstone
    p.stone.cuboid([x0 - 0.03, 0.0, z0 - 0.03], [x0 + w + 0.03, 0.4, z0 + 0.05], 1.0);
}

/// the street's parts: three houses, an arcade, the pavement and kerb, a figure, a lantern
fn street_parts() -> Parts {
    let mut p = Parts::default();
    house(&mut p, -14.0, -3.0, 8.2, 8.0, 3, false);
    house(&mut p, -5.6, -2.6, 7.0, 7.5, 3, true);
    house(&mut p, 1.6, -3.2, 9.0, 8.0, 2, false);
    // an arcade before the third house: four columns of sandstone, bases, capitals, an architrave
    for i in 0..4 {
        let x = 2.4 + 2.5 * i as f64;
        let z = 0.4;
        p.stone.cylinder(x, z, 0.3, 2.9, 0.22, 24, 1.0);
        p.stone.cuboid([x - 0.36, 0.0, z - 0.36], [x + 0.36, 0.3, z + 0.36], 1.0);
        p.stone.cuboid([x - 0.33, 2.9, z - 0.33], [x + 0.33, 3.1, z + 0.33], 1.0);
    }
    p.stone.cuboid([2.0, 3.1, 0.05], [10.3, 3.55, 0.75], 1.0);
    p.timber.cuboid([2.0, 3.55, -3.2], [10.3, 3.65, 0.75], 1.0);
    // the pavement: the street and a kerb of slabs along the houses
    p.paving.quad([-30.0, 0.0, 30.0], [60.0, 0.0, 0.0], [0.0, 0.0, -32.0], 1.6, [0.0, 0.0]);
    p.kerb.cuboid([-30.0, 0.0, -2.0], [30.0, 0.12, 1.6], 1.2);
    p.stone.cuboid([-30.0, 0.0, 1.6], [30.0, 0.13, 1.85], 1.0);
    // a figure on the kerb: legs, body, arms, head, a hat
    let fx = -2.2;
    let fz = 3.0;
    p.trousers.capsule([fx - 0.1, 0.2, fz], [fx - 0.1, 0.85, fz], 0.075);
    p.trousers.capsule([fx + 0.1, 0.2, fz + 0.05], [fx + 0.1, 0.85, fz], 0.075);
    p.iron.cuboid([fx - 0.18, 0.0, fz - 0.06], [fx - 0.02, 0.1, fz + 0.16], 1.0);
    p.iron.cuboid([fx + 0.02, 0.0, fz - 0.02], [fx + 0.18, 0.1, fz + 0.2], 1.0);
    p.jacket.capsule([fx, 0.95, fz], [fx, 1.38, fz], 0.19);
    p.jacket.capsule([fx - 0.27, 1.4, fz], [fx - 0.33, 0.95, fz + 0.08], 0.06);
    p.jacket.capsule([fx + 0.27, 1.4, fz], [fx + 0.36, 1.0, fz + 0.12], 0.06);
    p.skin.sphere([fx - 0.34, 0.9, fz + 0.09], 0.055, 8, 12);
    p.skin.sphere([fx + 0.37, 0.95, fz + 0.13], 0.055, 8, 12);
    p.skin.sphere([fx, 1.66, fz], 0.115, 16, 24);
    p.hat.cylinder(fx, fz, 1.72, 1.86, 0.11, 20, 1.0);
    p.hat.cylinder(fx, fz, 1.70, 1.72, 0.19, 24, 1.0);
    // a lantern on a post
    let (lx, lz) = (-8.0, 2.2);
    p.iron.cylinder(lx, lz, 0.0, 3.2, 0.05, 12, 1.0);
    p.iron.cuboid([lx - 0.16, 3.2, lz - 0.16], [lx + 0.16, 3.25, lz + 0.16], 1.0);
    p.lamp.cuboid([lx - 0.12, 3.25, lz - 0.12], [lx + 0.12, 3.6, lz + 0.12], 1.0);
    p.iron.cuboid([lx - 0.18, 3.6, lz - 0.18], [lx + 0.18, 3.66, lz + 0.18], 1.0);
    p
}

// ---------------------------------------------------------------- the terrain beyond

/// hills around a flat floor of 120 m: grass, rock on the steep parts, fields
struct Hills;

impl Hills {
    fn height(x: f64, z: f64) -> f64 {
        let r = cpu::sqrt(x * x + z * z);
        let rise = smooth(70.0, 420.0, r);
        let n = fbm(x / 2048.0 + 0.5, z / 2048.0 + 0.5, 8, 5, 101);
        -0.05 + rise * (25.0 + 110.0 * n * n)
    }
}

impl TerrainSource for Hills {
    fn samples(&self, level: u32, x0: i64, z0: i64, w: u32, h: u32, heights: &mut [f32], weights: &mut [[u8; 4]]) {
        let s = (1u64 << level) as f64;
        for j in 0..h as i64 {
            for i in 0..w as i64 {
                let (x, z) = ((x0 + i) as f64 * s, (z0 + j) as f64 * s);
                let y = Hills::height(x, z);
                let gx = (Hills::height(x + 1.0, z) - Hills::height(x - 1.0, z)) * 0.5;
                let gz = (Hills::height(x, z + 1.0) - Hills::height(x, z - 1.0)) * 0.5;
                let steep = smooth(0.45, 0.8, cpu::sqrt(gx * gx + gz * gz));
                let fieldy = smooth(0.55, 0.62, fbm(x / 1024.0 + 0.5, z / 1024.0 + 0.5, 4, 2, 111)) * (1.0 - steep);
                let k = (j * w as i64 + i) as usize;
                heights[k] = y as f32;
                let g = ((1.0 - steep) * (1.0 - fieldy) * 255.0) as u8;
                weights[k] = [g, (steep * 255.0) as u8, (fieldy * 255.0) as u8, 0];
            }
        }
    }
}

// ---------------------------------------------------------------- the street in a renderer

/// the light of a picture
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Daylight {
    Morning,
    Evening,
}

/// which parts of the picture are on
#[derive(Clone, Copy, Default)]
pub struct Features {
    pub ao: bool,
    pub soft: bool,
    pub sky: bool,
    pub detail: bool,
    pub hdr: bool,
}

impl Features {
    pub const ALL: Features = Features { ao: true, soft: true, sky: true, detail: true, hdr: true };
}

/// what the street keeps: the detail materials' plain twins (Features::detail off), the terrain
pub struct Street {
    pub r: Renderer,
    pub s: Scene,
    /// per material with details: (with, without, instances)
    swaps: Vec<(MaterialId, MaterialId, Vec<render3d::InstanceId>)>,
    detail_on: bool,
}

fn texture(r: &mut Renderer, n: u32, rgba: &[u8], srgb: bool) -> Result<TextureRef> {
    let t = r.add_texture(&TextureData { width: n, height: n, rgba, srgb, nearest: false })?;
    Ok(TextureRef { texture: t, sampling: render3d::Sampling::LINEAR })
}

/// a textured material: albedo and normal map of a Tex, roughness
fn textured(r: &mut Renderer, t: &Tex, normal: f64, roughness: f32) -> Result<Material> {
    let mut m = Material::textured(texture(r, t.n, &t.albedo(), true)?);
    m.normal_texture = Some(texture(r, t.n, &t.normals(normal), false)?);
    m.roughness = roughness;
    Ok(m)
}

impl Street {
    /// the street in a renderer of this format
    pub fn new(dev: &Device, desc: &render3d::RendererDesc) -> Result<Street> {
        let mut r = Renderer::new(dev, desc)?;
        let mut s = Scene::new(&r)?;
        let parts = street_parts();
        let fine_t = fine();
        let fine_alb = texture(&mut r, fine_t.n, &fine_t.linear(), false)?;
        let fine_nrm = texture(&mut r, fine_t.n, &fine_t.normals(3.0), false)?;
        let detail = |scale: f32, strength: f32| {
            let mut d = Detail::new(scale);
            d.albedo = Some(fine_alb);
            d.normal = Some(fine_nrm);
            d.strength = strength;
            d.normal_scale = 0.6;
            d.fade = [3.0, 14.0];
            d
        };
        let pl = plaster(13, [0.88, 0.82, 0.70]);
        let pl2 = plaster(17, [0.84, 0.74, 0.60]);
        let ss = sandstone();
        let mut mats: Vec<(Material, Option<Detail>, &Mesh)> = vec![
            (textured(&mut r, &pl, 1.5, 0.9)?, Some(detail(3.0, 0.6)), &parts.plaster),
            (textured(&mut r, &pl2, 1.5, 0.9)?, Some(detail(3.0, 0.6)), &parts.plaster2),
            (textured(&mut r, &timber(), 2.0, 0.75)?, Some(detail(4.0, 0.4)), &parts.timber),
            (textured(&mut r, &ss, 2.0, 0.85)?, Some(detail(3.0, 0.5)), &parts.stone),
            (textured(&mut r, &cobbles(), 6.0, 0.8)?, Some(detail(6.0, 0.7)), &parts.paving),
            (textured(&mut r, &ss, 2.0, 0.9)?, Some(detail(4.0, 0.6)), &parts.kerb),
            (textured(&mut r, &tiles(), 5.0, 0.7)?, None, &parts.roof),
            (textured(&mut r, &shutters(), 2.0, 0.6)?, None, &parts.shutter),
        ];
        let mut glass = Material::color(0.03, 0.04, 0.05);
        glass.roughness = 0.12;
        let mut frame = Material::color(0.82, 0.80, 0.74);
        frame.roughness = 0.45;
        let mut iron = Material::color(0.06, 0.06, 0.06);
        iron.roughness = 0.5;
        iron.metallic = 0.6;
        let mut lamp = Material::color(1.0, 0.85, 0.6);
        lamp.emissive = [0.0; 3];
        let plain = [(glass, &parts.glass), (frame, &parts.frame), (Material::color(0.13, 0.18, 0.32), &parts.jacket), (Material::color(0.12, 0.10, 0.09), &parts.trousers),
                     (Material::color(0.80, 0.58, 0.45), &parts.skin), (Material::color(0.08, 0.07, 0.07), &parts.hat), (iron, &parts.iron), (lamp, &parts.lamp)];
        for (m, mesh) in plain {
            mats.push((m, None, mesh));
        }
        let mut swaps = Vec::new();
        for (m, d, mesh) in mats {
            if mesh.idx.is_empty() {
                continue;
            }
            let id = r.add_mesh(&mesh.data())?;
            let plain_m = r.add_material(&m)?;
            let inst = s.add(Instance { mesh: id, material: plain_m, transform: Transform::at([0.0; 3]) })?;
            if let Some(d) = d {
                let mut md = MaterialDesc::new(m);
                md.detail = Some(d);
                let with = r.add_material_desc(&md)?;
                swaps.push((with, plain_m, vec![inst]));
            }
        }
        // the terrain: grass, rock (triplanar on steep slopes), fields
        let (g, rk, fd) = (grass(), rock(), field());
        let gm = textured(&mut r, &g, 2.0, 0.95)?;
        let gm = r.add_material(&gm)?;
        let rm = textured(&mut r, &rk, 4.0, 0.85)?;
        let rm = r.add_material(&rm)?;
        let fm = textured(&mut r, &fd, 2.0, 0.95)?;
        let fm = r.add_material(&fm)?;
        let mut td = TerrainDesc::new(TerrainLayer::new(gm, 6.0));
        td.layers[1] = Some(TerrainLayer::new(rm, 9.0));
        td.layers[2] = Some(TerrainLayer::new(fm, 12.0));
        td.spacing = 2.0;
        td.levels = 6;
        td.triplanar = true;
        td.normals = true;
        s.set_terrain(Some(&td))?;
        Ok(Street { r, s, swaps, detail_on: false })
    }

    /// the camera of a view: 0 along the street, 1 close to the arcade and the figure
    pub fn camera(view: u32, aspect: f64) -> Camera {
        match view {
            0 => Camera::look_at([-15.5, 1.75, 9.5], [-2.0, 3.2, -1.5], [0.0, 1.0, 0.0], 0.95, aspect, 0.1, f64::INFINITY),
            _ => Camera::look_at([-4.0, 1.6, 6.4], [1.0, 1.6, 0.2], [0.0, 1.0, 0.0], 0.85, aspect, 0.05, f64::INFINITY),
        }
    }

    /// the light, the shadows and the parts of the picture
    pub fn configure(&mut self, light: Daylight, f: Features, view: u32, aspect: f64) -> Result<()> {
        let s = &mut self.s;
        s.set_camera(&Street::camera(view, aspect));
        let (sun, sky, ground, glow) = match light {
            Daylight::Morning => (Sun { direction: [0.80, 0.45, 0.30], color: [3.3, 3.1, 2.8], ambient: [0.0; 3] }, [0.22, 0.27, 0.37], [0.14, 0.12, 0.10], [0.07, 0.05, 0.035]),
            Daylight::Evening => (Sun { direction: [-0.82, 0.24, 0.40], color: [3.2, 1.95, 1.0], ambient: [0.0; 3] }, [0.13, 0.14, 0.21], [0.10, 0.08, 0.06], [0.10, 0.06, 0.03]),
        };
        // without the sky light the old uniform ambient light: the sky's and the ground's mean
        let mut sn = sun;
        if !f.sky {
            sn.ambient = [0.5 * (sky[0] + ground[0]) as f32, 0.5 * (sky[1] + ground[1]) as f32, 0.5 * (sky[2] + ground[2]) as f32];
        }
        s.set_sun(&sn);
        let mut sl = SkyLight::new(sky.map(|v: f64| v as f32), ground.map(|v: f64| v as f32));
        sl.glow = glow.map(|v: f64| v as f32);
        s.set_sky_light(if f.sky { Some(&sl) } else { None })?;
        s.set_shadows(Some(&Shadows { cascades: 4, size: 2048, distance: 90.0, split: 0.75, reach: 100.0 }))?;
        let mut soft = SoftShadows::new(0.02);
        soft.taps = 24;
        soft.max_texels = 32.0;
        s.set_soft_shadows(if f.soft { Some(&soft) } else { None })?;
        let mut ao = Ao::new(1.2);
        ao.strength = 1.2;
        s.set_ao(if f.ao { Some(&ao) } else { None })?;
        // the lantern in the evening
        let lights = match light {
            Daylight::Evening => vec![Light::point([-8.0, 3.42, 2.2], [1.0, 0.7, 0.4], 6.0, Some(14.0))],
            Daylight::Morning => Vec::new(),
        };
        s.set_lights(&lights)?;
        s.set_tonemap(Tonemap::Neutral);
        s.set_exposure(1.0);
        if f.hdr {
            let mut b = Bloom::new(0.1);
            b.threshold = 0.95;
            b.knee = 0.45;
            s.set_bloom(Some(&b))?;
            // (the evening a little darker than the morning: a lower key)
            let mut a = AutoExposure::new(if light == Daylight::Evening { 0.28 } else { 0.36 });
            a.min = 0.8;
            a.max = 1.4;
            s.set_auto_exposure(Some(&a))?;
            let mut g = Grade::NEUTRAL;
            g.lift = [0.005, 0.004, 0.0];
            g.saturation = 1.1;
            g.contrast = 1.06;
            g.warmth = if light == Daylight::Evening { 0.12 } else { 0.06 };
            s.set_grading(Some(&g.lut(Lut::SIZE)?))?;
        } else {
            s.set_bloom(None)?;
            s.set_auto_exposure(None)?;
            s.set_grading(None)?;
        }
        if f.detail != self.detail_on {
            for (with, without, insts) in &self.swaps {
                for i in insts {
                    s.set_material(*i, if f.detail { *with } else { *without })?;
                }
            }
            self.detail_on = f.detail;
        }
        Ok(())
    }

    /// after set_camera, before prepare: the terrain's samples
    pub fn update(&mut self) -> Result<()> {
        self.s.update_terrain(&Hills)?;
        Ok(())
    }

    /// the terrain's look (triplanar rock, the layers' normal maps) on or off (on: look.wgsl's pipelines for the scene)
    pub fn terrain_look(&mut self, on: bool) -> Result<()> {
        if let Some(mut d) = self.s.terrain() {
            d.triplanar = on;
            d.normals = on;
            self.s.set_terrain(Some(&d))?;
        }
        Ok(())
    }
}

/// (the clear colour of the sky behind, linear)
pub fn sky_clear(light: Daylight) -> [f32; 4] {
    match light {
        Daylight::Morning => [0.45, 0.62, 0.86, 1.0],
        Daylight::Evening => [0.42, 0.38, 0.46, 1.0],
    }
}


// ---------------------------------------------------------------- the pictures and the measurement

use alloc::format;
use alloc::string::String;

use crate::common::Off;
use crate::tests::{T, out, setup, shot};

/// the pictures' parts: none (the old picture), each one alone, all of them
const SHOTS: [(&str, Features); 7] = [
    ("0_old", Features { ao: false, soft: false, sky: false, detail: false, hdr: false }),
    ("1_ao", Features { ao: true, soft: false, sky: false, detail: false, hdr: false }),
    ("2_soft", Features { ao: false, soft: true, sky: false, detail: false, hdr: false }),
    ("3_sky", Features { ao: false, soft: false, sky: true, detail: false, hdr: false }),
    ("4_detail", Features { ao: false, soft: false, sky: false, detail: true, hdr: false }),
    ("5_hdr", Features { ao: false, soft: false, sky: false, detail: false, hdr: true }),
    ("6_all", Features::ALL),
];

fn res() -> (u32, u32) {
    match plat::arg_value("--res").as_deref() {
        None | Some("1080p") => (1920, 1080),
        Some("4k") => (3840, 2160),
        Some(s) => {
            let mut p = s.split('x').filter_map(|x| x.parse::<u32>().ok());
            (p.next().unwrap_or(1920), p.next().unwrap_or(1080))
        }
    }
}

/// the street in a renderer, with its detail materials or without (a renderer with them draws every scene of it with
/// look.wgsl: the old picture needs one without)
fn street_for(t: &mut T, dev: &Device, details: bool) -> Option<Street> {
    let mut desc = render3d::RendererDesc::new(Format::Rgba8Srgb);
    desc.frames_in_flight = 2;
    let st = t.res(Street::new(dev, &desc), "the street")?;
    if details {
        return Some(st);
    }
    // the same street with the detail materials swapped out and taken away again, the terrain as before
    let mut st = st;
    t.res(st.terrain_look(false), "terrain")?;
    for (with, without, insts) in core::mem::take(&mut st.swaps) {
        for i in &insts {
            t.res(st.s.set_material(*i, without), "set_material")?;
        }
        t.res(st.r.remove_material(with), "remove_material")?;
    }
    Some(st)
}

/// render3dtest --look-shots DIR [--res WxH]: the test street in the morning and in the evening light, without the picture's
/// parts (as before), with each one alone and with all of them, from two places: DIR/{morning,evening}_{view}_{name}.png
pub fn look_shots(dir: &str) -> i32 {
    let mut t = T { fails: 0, validate: false, inst: None };
    let Some(g) = setup(&mut t) else { return 0 };
    let (w, h) = res();
    let Some(dev) = t.res(g.adapter.create_device(&DeviceDesc::DEFAULT), "device") else { return 1 };
    let views: Vec<u32> = plat::arg_value("--views").map_or(vec![0, 1], |v| v.split(',').filter_map(|x| x.parse().ok()).collect());
    for details in [false, true] {
        let Some(mut st) = street_for(&mut t, &dev, details) else { return 1 };
        let Some(mut off) = t.res(Off::new(&dev, w, h, Format::Rgba8Srgb), "target") else { return 1 };
        if t.res(st.r.set_size(w, h), "set_size").is_none() {
            return 1;
        }
        for light in [Daylight::Morning, Daylight::Evening] {
            for &view in &views {
                for (name, f) in SHOTS {
                    if f.detail != details {
                        continue;
                    }
                    if t.res(st.configure(light, f, view, w as f64 / h as f64), name).is_none() {
                        return 1;
                    }
                    st.s.set_antialias(render3d::Antialias::Fxaa);
                    let mut px = None;
                    for k in 0..3 {
                        st.s.set_time(k as f64 / 30.0);
                        if t.res(st.update(), "update_terrain").is_none() {
                            return 1;
                        }
                        px = crate::tests::shot_clear(&mut t, &dev, &mut off, &mut st.r, &mut st.s, name, sky_clear(light));
                    }
                    let Some(px) = px else { return 1 };
                    let l = if light == Daylight::Morning { "morning" } else { "evening" };
                    let file = format!("{dir}/{l}_{view}_{name}.png");
                    let e = if f.hdr { crate::looktest::read_expo(&mut t, &dev, &st.s).map_or(String::new(), |x| format!(", exposure {:.3} (goal {:.3})", x.0, x.1)) } else { String::new() };
                    t.ok(plat::write_file(&file, &crate::looktest::png(&px, w, h)), &format!("write {file} (path {}{e})", st.s.look_path()));
                }
            }
        }
    }
    out(&format!("adapter: {}", g.adapter.info().name));
    let _ = shot;
    (t.fails > 0) as i32
}

/// render3dtest --bench-look [--res 1080p] [--frames F] [--warmup W] [--basis]: the GPU's time per frame of the test street
/// (morning, the first view) with each part of the picture and all of them; median and 95th percentile of the timestamps,
/// the frames' interval where there are none (Metal)
pub fn bench_look() -> i32 {
    let mut t = T { fails: 0, validate: false, inst: None };
    let Some(g) = setup(&mut t) else { return 0 };
    let (w, h) = res();
    let num = |k: &str, d: usize| plat::arg_value(k).and_then(|v| v.parse::<usize>().ok()).unwrap_or(d);
    let (frames, warmup) = (num("--frames", 200), num("--warmup", 40));
    let max_level = if plat::args().iter().any(|a| a == "--basis") { Level::Basis } else { Level::Voll };
    let Some(dev) = t.res(g.adapter.create_device(&DeviceDesc { max_level }), "device") else { return 1 };
    let q = render3d::Quality::of(&dev);
    let mut cases: Vec<(String, Features, bool)> = Vec::new();
    for (name, f) in SHOTS {
        cases.push((String::from(name), f, false));
    }
    cases.push((String::from("7_ao_half"), Features { ao: true, ..Features::default() }, true));
    cases.push((String::from("8_all_ao_half"), Features::ALL, true));
    out(&format!("bench-look: {} ({:?}, class {:?}), {w} x {h}, {frames} frames after {warmup}, shadows 4 x 2048, FXAA", g.adapter.info().name, dev.level(), q.class));
    for details in [false, true] {
        let Some(mut st) = street_for(&mut t, &dev, details) else { return 1 };
        if t.res(st.r.set_size(w, h), "set_size").is_none() {
            return 1;
        }
        let color = match t.res(dev.create_texture(&TextureDesc::d2(w, h, Format::Rgba8Srgb, TextureUsage::COLOR_TARGET | TextureUsage::COPY_SRC)), "target") {
            Some(c) => c,
            None => return 1,
        };
        let mut first = true;
        for (name, f, half) in &cases {
            if f.detail != details {
                continue;
            }
            if t.res(st.configure(Daylight::Morning, *f, 0, w as f64 / h as f64), name).is_none() {
                return 1;
            }
            if *half {
                if let Some(mut a) = st.s.ao() {
                    a.half = true;
                    a.slices = 2;
                    a.steps = 3;
                    let _ = st.s.set_ao(Some(&a));
                }
            }
            st.s.set_antialias(render3d::Antialias::Fxaa);
            st.s.set_stats(true);
            let _ = st.s.take_stats();
            let mut interval = Vec::new();
            let mut last = 0u64;
            for k in 0..warmup + frames {
                if t.res(st.s.wait_slot(), "wait").is_none() {
                    return 1;
                }
                let now = plat::time_us();
                if k > warmup {
                    interval.push((now - last) as f64 / 1000.0);
                }
                last = now;
                st.s.set_time(k as f64 / 60.0);
                if t.res(st.update(), "update").is_none() || t.res(st.s.prepare(&mut st.r), "prepare").is_none() {
                    return 1;
                }
                let Some(mut e) = t.res(dev.encoder(), "encoder") else { return 1 };
                let ca = ColorAttachment { view: color.view(), load: Load::Clear, clear: sky_clear(Daylight::Morning), store: true,
                                           before: if first { Layout::Undefined } else { Layout::ColorTarget }, after: Layout::ColorTarget };
                first = false;
                if t.res(st.r.record(&mut e, &st.s, ca, None), "record").is_none() {
                    return 1;
                }
                let Some(cmd) = t.res(e.finish(), "finish") else { return 1 };
                let Some(id) = t.res(dev.queue().submit([cmd]), "submit") else { return 1 };
                st.s.submitted(id);
            }
            let _ = t.res(dev.wait_idle(), "wait_idle");
            st.s.collect_stats();
            let stats = st.s.take_stats();
            let mut v: Vec<f64> = stats.iter().filter(|x| x.frame as usize >= warmup).filter_map(|x| x.stamps.map(|a| a[3] - a[0])).collect();
            let what = if v.is_empty() {
                v = interval;
                "interval"
            } else {
                "GPU"
            };
            v.sort_by(|a, b| a.total_cmp(b));
            let (m, p95) = if v.is_empty() { (0.0, 0.0) } else { (v[v.len() / 2], v[(v.len() * 95 / 100).min(v.len() - 1)]) };
            out(&format!("  {name:<14} {what} {m:7.3} ms median, {p95:7.3} ms 95th (path {})", st.s.look_path()));
        }
    }
    (t.fails > 0) as i32
}

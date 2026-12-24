// planttest -- (GAME2 engine wave 1) render3d's plants as fields against a reference of its own on the CPU: every place of the
// lattices around the camera in f64 (the hash and the rules as docs/RENDER3D.md states them), the ground under it by rays through
// terraintest's reference clipmap, the view by cpu.rs's camera; what the GPU placed is read back and held against it
//
//   places    each plant the reference has stands there (its size, its level, the fading pairs), no other does; the view's test
//             against the reference's, the mask (also a changed rectangle), the ground's layers, the steepness, the edge of the land
//   calm      the same plants after the camera went away and came back, bit for bit; in a flight nothing appears or goes at
//             once; the wind's bend of the last frame is the one the frame before had, and nothing moves at a stopped clock
//   beds      (the region's fields) what is sown stands in its rows, up to the outline and no farther, not in the lanes; broader where it thins out;
//             what was rolled over lies the way it went, where it is worn down nothing is left
//   pictures  with and without the occlusion test the same picture (and fewer plants behind a hill); Voll and Basis; without
//             plants as before byte for byte; shadows; the parts of a kind; what is refused

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use gpu::*;
use render3d::{Antialias, Camera, GroundTracks, Instance, Material, MaterialDesc, MaterialId, MeshData, MeshId, PlantBed, PlantKind, PlantLanes, PlantLevel, PlantMask, PlantRows, Renderer, Scene, Shadows, SkyLight, TerrainDesc, TerrainLayer, Tonemap, Transform};

use crate::common::*;
use crate::cpu::{self, dot, exp2, floor, sqrt};
use crate::terraintest::{Fed, RefClip, Rough, Samples, Tinted};
use crate::tests::{T, on_levels, ref_camera, shot_clear, sun_of};

type V = [f64; 3];

fn step(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// ---------------------------------------------------------------- the reference

fn hash(x: i64, z: i64, s: u32) -> u32 {
    let mut h = (x as i32 as u32).wrapping_mul(0x8da6_b343) ^ (z as i32 as u32).wrapping_mul(0xd816_3841) ^ s.wrapping_mul(0xcb1a_b31f);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb_352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846c_a68b);
    h ^ (h >> 16)
}

fn low(h: u32) -> f64 {
    (h & 0xffff) as f64 / 65536.0
}

fn high(h: u32) -> f64 {
    (h >> 16) as f64 / 65536.0
}

fn noise(x: f64, z: f64, seed: u32) -> f64 {
    let (i, k) = (floor(x), floor(z));
    let w = |t: f64| t * t * (3.0 - 2.0 * t);
    let (a, b) = (w(x - i), w(z - k));
    let q = |di: i64, dk: i64| low(hash((i as i64 + di) & 255, (k as i64 + dk) & 255, seed));
    let oben = q(0, 0) + (q(1, 0) - q(0, 0)) * a;
    let unten = q(0, 1) + (q(1, 1) - q(0, 1)) * a;
    oben + (unten - oben) * b
}

/// a plant the reference has
#[derive(Clone, Copy, Debug)]
struct Want {
    pos: V,
    scale: f64,
    /// its distance times its own factor: what its level is picked by
    dl: f64,
    /// some rule was met by less than what f32 rounds: it may be there or not
    doubt: bool,
}

/// a mask: its samples, the first one's place, their spacing, how many a side
type Mask<'a> = (&'a [[u8; 2]], [f64; 2], f64, usize);

/// what the two have
struct World<'a> {
    kinds: &'a [PlantKind],
    radius: Vec<f64>,
    mask: Option<Mask<'a>>,
    share: f64,
}

/// the mask at a place, bilinear between its samples, None beyond it
fn mask_at(m: &Mask, x: f64, z: f64) -> Option<f64> {
    let (d, min, s, n) = *m;
    let (u, v) = ((x - min[0]) / s, (z - min[1]) / s);
    let end = n as f64 - 0.5;
    if u < -0.5 || v < -0.5 || u > end || v > end {
        return None;
    }
    let q = |i: f64, j: f64| d[j.clamp(0.0, n as f64 - 1.0) as usize * n + i.clamp(0.0, n as f64 - 1.0) as usize][0] as f64 / 255.0;
    let (i, j) = (floor(u), floor(v));
    let (a, b) = (u - i, v - j);
    Some((q(i, j) * (1.0 - a) + q(i + 1.0, j) * a) * (1.0 - b) + (q(i, j + 1.0) * (1.0 - a) + q(i + 1.0, j + 1.0) * a) * b)
}

/// the plants of kind k the reference has in the camera's view, by their place on the lattice
fn reference(w: &World, clip: &RefClip, k: usize, cam: &Camera) -> BTreeMap<(i64, i64), Want> {
    let (d, eye, view) = (&w.kinds[k], cam.eye, ref_camera(cam));
    let (full, reach, s) = (d.full as f64 * w.share, d.reach as f64 * w.share, d.spacing as f64);
    let mut top = 0;
    while top < 10 && full * ((1u32 << top) as f64) < reach {
        top += 1;
    }
    let mut out = BTreeMap::new();
    let range = |c: f64| (floor((c - reach) / s) as i64 - 1, floor((c + reach) / s) as i64 + 1);
    let ((x0, x1), (z0, z1)) = (range(eye[0]), range(eye[2]));
    for z in z0..=z1 {
        for x in x0..=x1 {
            // its rank: how often it was the chosen one of four
            let (mut rank, mut a) = (0u32, (x, z));
            while rank < top {
                let p = (a.0 >> 1, a.1 >> 1);
                let h = hash(p.0, p.1, d.seed + 101 * (rank + 1));
                if (2 * p.0 + (h & 1) as i64, 2 * p.1 + (h >> 1 & 1) as i64) != a {
                    break;
                }
                a = p;
                rank += 1;
            }
            let (h0, h1, h2) = (hash(x, z, d.seed + 1), hash(x, z, d.seed + 2), hash(x, z, d.seed + 3));
            let (own, luck) = (low(h0), high(h0));
            let gone = (full * exp2(rank as f64 + own)).min(reach * (0.75 + 0.25 * own));
            let (px, pz) = ((x as f64 + low(h1)) * s, (z as f64 + high(h1)) * s);
            let (ex, ez) = (px - eye[0], pz - eye[2]);
            if sqrt(ex * ex + ez * ez) >= gone + 0.01 {
                continue;
            }
            let mut grows = d.density as f64;
            if let Some(a) = w.mask.as_ref().and_then(|m| mask_at(m, px, pz)) {
                grows *= a;
            }
            if d.patch > 0.0 {
                let n = noise(x as f64 * s / d.patch as f64, z as f64 * s / d.patch as f64, d.seed + 9);
                grows *= step(1.0 - d.patches as f64, 1.0 - 0.6 * d.patches as f64, n);
            }
            if luck >= grows + 4e-3 {
                continue;
            }
            let Some(under) = clip.under(px, pz) else { continue };
            let (y, l) = (under.p[1], under.w);
            // (the band of heights it keeps to, thinner in a tenth of it at both ends, no more than 25 cm)
            let [low_y, high_y] = d.heights.map(|v| f64::from(v).clamp(-1e9, 1e9));
            let soft = (0.1 * (high_y - low_y)).min(0.25);
            grows *= ((y - low_y) / soft).clamp(0.0, 1.0) * ((high_y - y) / soft).clamp(0.0, 1.0);
            // (the slope: the plane of the triangle, by two steps within it)
            let e = 1e-4;
            let slope = |dx: f64, dz: f64| match (clip.height(px + dx, pz + dz), clip.height(px - dx, pz - dz)) {
                (Some(a), Some(b)) => (a - b) / (2.0 * e),
                _ => 0.0,
            };
            let (gx, gz) = (slope(e, 0.0), slope(0.0, e));
            let likes: f64 = (0..4).map(|i| l[i] * d.layers[i] as f64).sum();
            grows *= step(d.from as f64, d.to as f64, likes) * (1.0 - step(0.75 * d.steepest as f64, d.steepest as f64, sqrt(gx * gx + gz * gz)));
            let pos = [px, y, pz];
            let dist = sqrt(ex * ex + ez * ez + (y - eye[1]) * (y - eye[1]));
            if luck >= grows + 4e-3 || dist >= gone + 0.01 {
                continue;
            }
            let seen = ((gone - dist) / (0.25 * gone)).clamp(0.0, 1.0);
            let there = ((dist - full) / (reach - full).max(1e-3)).clamp(0.0, 1.0);
            let scale = (d.size[0] as f64 + (d.size[1] - d.size[0]) as f64 * low(h2)) * (1.0 + (d.grow as f64 - 1.0) * there)
                * { let l = ((grows - luck) / (d.density as f64).max(1e-3)).clamp(0.0, 1.0); (0.55 + 0.9 * l).min(1.0) * (16.0 * l).min(1.0) } * seen * seen * (3.0 - 2.0 * seen);
            // the view: the sphere around it against the six planes
            // (right before the eye it draws back)
            let near = d.near as f64;
            let clear = if near > 0.0 { step(near, 2.0 * near + 1e-3, sqrt(ex * ex + ez * ez)) } else { 1.0 };
            if near > 0.0 && clear <= 0.0 {
                continue;
            }
            let scale = scale * clear;
            let r = w.radius[k] * scale + 0.5 * d.sway as f64;
            let inside = view.distances(pos).iter().fold(f64::INFINITY, |a, v| a.min(*v)) + r;
            if inside < -0.01 {
                continue;
            }
            let doubt = (luck - grows).abs() < 4e-3 || (dist - gone).abs() < 0.02 || inside < 0.01;
            out.insert((x, z), Want { pos, scale, dl: dist * (0.92 + 0.16 * own), doubt });
        }
    }
    out
}

// ---------------------------------------------------------------- the GPU's

/// a plant as the GPU has it
#[derive(Clone, Copy, Debug, PartialEq)]
struct Got {
    words: [u32; 16],
    kind: u32,
    /// 2 x level, plus 1 in a fading pair; the last: the shadows'
    list: u32,
}

impl Got {
    fn f(&self, k: usize) -> f64 {
        f32::from_bits(self.words[k]) as f64
    }
}

/// a 16-bit float
fn half(v: u32) -> f64 {
    let (s, e, m) = (v >> 15 & 1, (v >> 10 & 31) as f64, (v & 1023) as f64 / 1024.0);
    let a = if e == 0.0 { m * exp2(-14.0) } else { (1.0 + m) * exp2(e - 15.0) };
    if s == 1 { -a } else { a }
}

/// a frame, then its plants read back
fn placed(t: &mut T, dev: &Device, off: &mut Off, r: &mut Renderer, s: &mut Scene) -> Option<Vec<Got>> {
    let id = t.res(off.submit(r, s), "frame")?;
    t.res(dev.wait(id, 10_000_000_000), "wait")?;
    let Some((plants, draws, of)) = s.plant_buffers() else { return Some(Vec::new()) };
    let back = |b: &Buffer| dev.create_buffer(&BufferDesc { size: b.size(), usage: BufferUsage::NONE, memory: MemoryKind::Readback });
    let (rp, rd) = (t.res(back(plants), "read-back")?, t.res(back(draws), "read-back")?);
    let mut e = t.res(dev.encoder(), "encoder")?;
    e.barrier(Access::INDIRECT | Access::GRAPHICS_READ, Access::COPY_READ);
    e.copy_buffer(plants, 0, &rp, 0, plants.size());
    e.copy_buffer(draws, 0, &rd, 0, draws.size());
    e.barrier(Access::COPY_WRITE, Access::HOST_READ);
    let cmd = t.res(e.finish(), "finish")?;
    let id = t.res(dev.queue().submit([cmd]), "submit")?;
    t.res(dev.wait(id, 10_000_000_000), "wait")?;
    let (mut p, mut d) = (vec![0u32; plants.size() as usize / 4], vec![0u32; draws.size() as usize / 4]);
    t.res(rp.read(0, &mut p), "read plants")?;
    t.res(rd.read(0, &mut d), "read draws")?;
    let mut got = Vec::new();
    let mut seen: Vec<(u32, u32)> = Vec::new();
    for (i, &(first, kind, list)) in of.iter().enumerate() {
        // (the parts of a level draw the same list)
        if seen.contains(&(kind, list)) {
            continue;
        }
        seen.push((kind, list));
        for k in 0..d[5 * i + 1] {
            let at = 16 * (first + k) as usize;
            let mut words = [0u32; 16];
            words.copy_from_slice(&p[at..at + 16]);
            got.push(Got { words, kind, list });
        }
    }
    Some(got)
}

/// the plants in an order of their own (the GPU's lists fill in any)
fn sorted(mut g: Vec<Got>) -> Vec<Got> {
    g.sort_unstable_by_key(|g| (g.kind, g.list, g.words));
    g
}

// ---------------------------------------------------------------- the scene

/// crossed blades half a metre high, a box of a foot; materials: plain, with holes
struct Stuff {
    blades: MeshId,
    foot: MeshId,
    plain: MaterialId,
    holes: MaterialId,
    layers: [MaterialId; 4],
}

fn stuff(r: &mut Renderer) -> gpu::Result<Stuff> {
    let (mut p, mut n, mut uv, mut ix): (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) = Default::default();
    for (dx, dz) in [(0.12f32, 0.0f32), (0.0, 0.12)] {
        let o = p.len() as u32;
        for (a, y) in [(-1.0f32, 0.0f32), (1.0, 0.0), (1.0, 0.5), (-1.0, 0.5)] {
            p.push([dx * a, y, dz * a]);
            n.push([dz / 0.12, 0.0, dx / 0.12]);
            uv.push([0.5 + 0.5 * a, 1.0 - 2.0 * y]);
        }
        ix.extend([o, o + 1, o + 2, o, o + 2, o + 3]);
    }
    let blades = r.add_mesh(&MeshData { positions: &p, normals: &n, uvs: &uv, indices: &ix })?;
    let (mut p, mut n, mut ix): (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u32>) = Default::default();
    for (a, b) in [([1.0f32, 0.0, 0.0], [0.0f32, 0.0, 1.0]), ([-1.0, 0.0, 0.0], [0.0, 0.0, -1.0]), ([0.0, 0.0, 1.0], [-1.0, 0.0, 0.0]), ([0.0, 0.0, -1.0], [1.0, 0.0, 0.0])] {
        let o = p.len() as u32;
        for (s, y) in [(-1.0f32, 0.0f32), (1.0, 0.0), (1.0, 1.0), (-1.0, 1.0)] {
            p.push([0.08 * (a[0] + s * b[0]), 0.12 * y, 0.08 * (a[2] + s * b[2])]);
            n.push(a);
        }
        ix.extend([o, o + 2, o + 1, o, o + 3, o + 2]);
    }
    let uv = vec![[0.0f32; 2]; p.len()];
    let foot = r.add_mesh(&MeshData { positions: &p, normals: &n, uvs: &uv, indices: &ix })?;
    let mut d = MaterialDesc::new(Material { roughness: 0.9, ..Material::color(0.30, 0.45, 0.12) });
    d.double_sided = true;
    let plain = r.add_material_desc(&d)?;
    let holes = r.add_material(&Material { roughness: 0.9, alpha_cutoff: Some(0.5), ..Material::color(0.5, 0.2, 0.4) })?;
    let mut layers = [plain; 4];
    for (l, c) in layers.iter_mut().zip([[0.30f32, 0.35, 0.15], [0.40, 0.33, 0.20], [0.22, 0.17, 0.12], [0.45, 0.44, 0.40]]) {
        *l = r.add_material(&Material { roughness: 0.95, ..Material::color(c[0], c[1], c[2]) })?;
    }
    Ok(Stuff { blades, foot, plain, holes, layers })
}

/// three kinds: one everywhere, one on a layer with patches and levels, one with a steepness
fn kinds(s: &Stuff) -> Vec<PlantKind> {
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(s.blades, s.plain)], 0.0)], 0.5);
    (a.spacing, a.density, a.full, a.reach, a.grow, a.seed, a.shadow) = (0.7, 0.8, 9.0, 60.0, 1.7, 3, Some(0));
    let mut b = PlantKind::new(vec![PlantLevel::new(&[(s.foot, s.plain), (s.blades, s.holes)], 12.0), PlantLevel::new(&[(s.blades, s.holes)], 26.0), PlantLevel::new(&[(s.foot, s.plain)], 0.0)], 0.5);
    (b.spacing, b.density, b.full, b.reach, b.seed, b.patch, b.patches) = (0.5, 1.0, 14.0, 70.0, 8, 6.0, 0.6);
    (b.layers, b.from, b.to) = ([1.0, 0.0, 0.3, 0.0], 0.15, 0.5);
    let mut c = PlantKind::new(vec![PlantLevel::new(&[(s.foot, s.holes)], 0.0)], 0.12);
    (c.spacing, c.density, c.full, c.reach, c.seed, c.steepest, c.size) = (1.3, 1.0, 40.0, 40.0, 21, 0.35, [1.0, 2.0]);
    // (the second keeps to a band of heights)
    b.heights = [-1.5, 9.0];
    b.near = 3.0;
    vec![a, b, c]
}

fn camera(eye: V, yaw: f64, down: f64) -> Camera {
    let ((s, c), (sd, cd)) = (cpu::sincos(yaw), cpu::sincos(down));
    Camera { eye, forward: [s * cd, -sd, -c * cd], up: [s * sd, cd, -c * sd], fov_y: 1.0, aspect: 1.6, near: 0.1, far: f64::INFINITY, ortho: None }
}

struct Ready {
    r: Renderer,
    s: Scene,
    st: Stuff,
    desc: TerrainDesc,
    off: Off,
}

const CLEAR: [f32; 4] = [0.3, 0.5, 0.8, 1.0];

fn ready(t: &mut T, dev: &Device) -> Option<Ready> {
    let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new")?;
    let st = t.res(stuff(&mut r), "meshes")?;
    let mut s = t.res(Scene::new(&r), "Scene::new")?;
    s.set_sun(&sun_of());
    s.set_tonemap(Tonemap::None);
    t.res(s.set_sky_light(Some(&SkyLight::new([0.3, 0.35, 0.45], [0.2, 0.18, 0.12]))), "sky")?;
    let mut desc = TerrainDesc::new(TerrainLayer::new(st.layers[0], 4.0));
    for k in 1..4 {
        desc.layers[k] = Some(TerrainLayer::new(st.layers[k], 4.0));
    }
    (desc.block, desc.levels, desc.sharpness, desc.origin) = (14, 4, 0.2, [3.0, -1.5, 40.0]);
    t.res(s.set_terrain(Some(&desc)), "set_terrain")?;
    t.res(s.set_shadows(None), "no shadows")?;
    let off = t.res(Off::new(dev, 320, 200, Format::Rgba8Unorm), "target")?;
    t.res(r.set_size(320, 200), "size")?;
    Some(Ready { r, s, st, desc, off })
}

impl Ready {
    /// the camera, the land under it, the scene's origin near it
    fn look(&mut self, t: &mut T, land: &dyn Samples, cam: &Camera) -> Option<()> {
        self.s.set_camera(cam);
        self.s.set_origin([floor(cam.eye[0]), 0.0, floor(cam.eye[2])]);
        t.res(self.s.update_terrain(&Fed(land)), "update_terrain").map(|_| ())
    }

    fn placed(&mut self, t: &mut T, dev: &Device) -> Option<Vec<Got>> {
        placed(t, dev, &mut self.off, &mut self.r, &mut self.s)
    }

    fn shot(&mut self, t: &mut T, dev: &Device, what: &str) -> Option<Vec<u8>> {
        shot_clear(t, dev, &mut self.off, &mut self.r, &mut self.s, what, CLEAR)
    }
}

/// how many pixels of two pictures differ
fn differ(a: &[u8], b: &[u8]) -> usize {
    a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(a, b)| a != b).count()
}

// ---------------------------------------------------------------- the tests

pub fn plants(t: &mut T) {
    on_levels(t, &mut |t, dev, level| {
        let _ = places(t, dev, level);
        let _ = calm(t, dev, level);
        let _ = beds(t, dev, level);
        let _ = pictures(t, dev, level);
        let _ = coloured(t, dev, level);
    });
    both(t);
}

/// what the GPU placed against the reference
fn compare(t: &mut T, what: &str, w: &World, clip: &RefClip, cam: &Camera, origin: V, got: &[Got]) {
    for (k, d) in w.kinds.iter().enumerate() {
        let soll = reference(w, clip, k, cam);
        // (a fading plant is in two lists)
        let mut ist: BTreeMap<(i64, i64), Vec<Got>> = BTreeMap::new();
        for g in got.iter().filter(|g| g.kind == k as u32 && g.list < 2 * d.levels.len() as u32) {
            // (its place on the lattice; a plant within a hair of its square's border may round into the next one)
            let at = |v: f64, o: f64| floor((v + o) / d.spacing as f64) as i64;
            let (x, z) = (at(g.f(0), origin[0]), at(g.f(2), origin[2]));
            let here = |p: &(i64, i64)| soll.get(p).is_some_and(|s| (s.pos[0] - origin[0] - g.f(0)).abs() < 2e-3 && (s.pos[2] - origin[2] - g.f(2)).abs() < 2e-3);
            let place = [(x, z), (x - 1, z), (x, z - 1), (x + 1, z), (x, z + 1)].into_iter().find(here).unwrap_or((x, z));
            ist.entry(place).or_default().push(*g);
        }
        let missing: Vec<_> = soll.iter().filter(|(p, s)| !s.doubt && !ist.contains_key(p)).map(|(p, s)| (*p, s.pos, s.scale)).collect();
        let extra: Vec<_> = ist.iter().filter(|(p, _)| !soll.contains_key(p)).map(|(p, g)| (*p, g[0].f(0) + origin[0], g[0].f(1), g[0].f(2) + origin[2], g[0].f(3))).collect();
        let (mut high, mut size, mut level) = (0.0f64, 0.0f64, 0);
        for (p, g) in &ist {
            let Some(s) = soll.get(p) else { continue };
            high = high.max((s.pos[1] - origin[1] - g[0].f(1)).abs());
            size = size.max((s.scale - g[0].f(3)).abs());
            // its level: the first whose end lies beyond its own distance, the pair in the band before an end
            let n = d.levels.len();
            let end = |i: usize| if i + 1 < n { d.levels[i].until as f64 } else { f64::INFINITY };
            let l = (0..n).find(|&i| s.dl < end(i)).unwrap_or(n - 1);
            let q = if l + 1 < n { 128.0 * (s.dl - 0.88 * end(l)) / (0.12 * end(l)) } else { -1.0 };
            let near = (0..n).any(|i| (s.dl - end(i)).abs() < 0.05) || (q - 1.0).abs() < 0.5;
            let want = if q >= 1.0 { vec![2 * l as u32 + 1, 2 * l as u32 + 3] } else { vec![2 * l as u32] };
            let mut lists: Vec<u32> = g.iter().map(|g| g.list).collect();
            lists.sort_unstable();
            level += u32::from(!near && lists != want);
        }
        t.ok(missing.is_empty() && extra.is_empty() && !soll.is_empty(),
             &format!("{what}, kind {k}: {} plants, the reference has {} ({} in doubt); {} missing {:?}, {} too many {:?}", ist.len(), soll.len(), soll.values().filter(|s| s.doubt).count(), missing.len(),
                      missing.first(), extra.len(), extra.first()));
        // (the mask comes through a sampler whose fractions have 8 bits; a plant that only just grows is small by 16 times that)
        t.ok(high < 2e-3 && size < if w.mask.is_some() { 0.07 } else { 2e-3 } && level == 0, &format!("{what}, kind {k}: the ground within {:.2} mm, the size within {size:.4}, {level} on another level", 1000.0 * high));
    }
}

fn places(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut g = ready(t, dev)?;
    let land = Rough { seed: 5, amp: 4.0 };
    let all = kinds(&g.st);
    let radius: Vec<f64> = all.iter().map(|k| k.levels.iter().flat_map(|l| &l.parts).filter_map(|p| g.r.cull_sphere(p.0)).map(|(c, m)| sqrt(dot(c, c)) + m).fold(0.0, f64::max)).collect();
    t.res(g.s.set_plants(&all), "set_plants")?;
    g.s.set_occlusion(false);
    // the mask: 40 x 40 samples of 1.5 m, a checkerboard of 6 m with smooth edges, nothing in one corner
    let n = 40usize;
    let sample = |x: usize, z: usize| [if x < 8 && z < 8 { 0u8 } else if (x / 4 + z / 4) % 2 == 0 { 255 } else { 90 }, if x > 30 { 255 } else { 0 }];
    let mask: Vec<[u8; 2]> = (0..n * n).map(|i| sample(i % n, i / n)).collect();
    // (and with bare earth before the camera)
    let mut after = mask.clone();
    for z in 5..14 {
        after[z * n + 14..z * n + 26].fill([0, 0]);
    }
    let min = [-30.0, -20.0];
    for (c, cam) in [camera([0.0, 7.0, 0.0], 0.4, 0.15), camera([-11.3, 13.0, 22.7], 2.5, 0.5), camera([512.6, 22.0, -300.2], 4.0, 0.1), camera([0.3, 6.2, 0.1], 1.0, 1.5)].iter().enumerate() {
        g.look(t, &land, cam)?;
        let clip = RefClip::new(&g.desc, cam.eye, &land);
        let origin = g.s.origin();
        let mut w = World { kinds: &all, radius: radius.clone(), mask: None, share: 1.0 };
        t.res(g.s.set_plant_mask(None), "no mask")?;
        let got = g.placed(t, dev)?;
        compare(t, &format!("{level}, camera {c}"), &w, &clip, cam, origin, &got);
        if c > 0 {
            continue;
        }
        t.res(g.s.set_plant_mask(Some(&PlantMask::new(min, 1.5, n as u32, n as u32, &mask))), "set_plant_mask")?;
        let got = g.placed(t, dev)?;
        w.mask = Some((&mask, min, 1.5, n));
        compare(t, &format!("{level}, with a mask"), &w, &clip, cam, origin, &got);
        let bare = |g: &Got| (0..2).all(|k| { let v = g.f(2 * k) + origin[2 * k] - min[k]; v > 0.0 && v < 7.0 * 1.5 });
        t.ok(!got.iter().any(bare), &format!("{level}: nothing grows where the mask says 0"));
        // (trodden flat from its sample 31 on; a cushion asks around it too)
        let flat = |p: &Got| (p.words[10] & 0xffff, p.f(0) + origin[0] - min[0] - 30.5 * 1.5, p.f(2) + origin[2] - min[1]);
        let (mut lies, mut stands, mut other) = (0, 0, 0);
        for (f, x, _) in got.iter().map(flat).filter(|q| q.2 > 0.0 && q.2 < 60.0 && q.1 < 14.0) {
            lies += u32::from(x > 1.0 && f == 0xffff);
            stands += u32::from(x < -3.0 && f == 0);
            other += u32::from((x > 1.0 && f != 0xffff) || (x < -3.0 && f != 0));
        }
        t.ok(lies > 20 && stands > 20 && other == 0, &format!("{level}: {lies} plants lie flat where the mask says so, {stands} stand, {other} do neither"));
        // a rectangle of it changes
        t.res(g.s.update_plant_mask([14, 5], [12, 9], &[[0u8, 0u8]; 12 * 9]), "update_plant_mask")?;
        let got = g.placed(t, dev)?;
        w.mask = Some((&after, min, 1.5, n));
        compare(t, &format!("{level}, the mask changed"), &w, &clip, cam, origin, &got);
        for (at, size, l) in [([39u32, 0u32], [2u32, 1u32], 2usize), ([0, 0], [2, 2], 3), ([0, 0], [0, 1], 0), ([u32::MAX, 0], [2, 1], 2)] {
            t.ok(g.s.update_plant_mask(at, size, &vec![[0, 0]; l]).is_err(), &format!("{level}: a rectangle that does not fit the mask: {at:?} {size:?}"));
        }
        t.ok(g.s.set_plant_mask(Some(&PlantMask::new(min, 1.5, 3, 3, &mask[..8]))).is_err(), &format!("{level}: a mask with a sample too few"));
        // fewer for a weaker GPU
        t.res(g.s.set_plant_share(0.5), "share")?;
        let got = g.placed(t, dev)?;
        w.share = 0.5;
        compare(t, &format!("{level}, half the distances"), &w, &clip, cam, origin, &got);
        t.res(g.s.set_plant_share(1.0), "share")?;
    }
    // beyond the land's last window none
    let mut wide = all.clone();
    wide.truncate(1);
    (wide[0].full, wide[0].reach, wide[0].spacing) = (300.0, 900.0, 8.0);
    t.res(g.s.set_plants(&wide), "set_plants")?;
    let cam = camera([0.0, 12.0, 0.0], 0.0, 0.2);
    g.look(t, &land, &cam)?;
    let got = g.placed(t, dev)?;
    let w = World { kinds: &wide, radius, mask: None, share: 1.0 };
    compare(t, &format!("{level}, to the end of the land"), &w, &RefClip::new(&g.desc, cam.eye, &land), &cam, g.s.origin(), &got);
    Some(())
}

/// nothing pops: the plants depend on the camera's place alone and change little when it moves a little; the wind
fn calm(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut g = ready(t, dev)?;
    let land = Rough { seed: 9, amp: 3.0 };
    let all = kinds(&g.st);
    t.res(g.s.set_plants(&all), "set_plants")?;
    g.s.set_occlusion(false);
    let home = camera([4.0, 6.0, 3.0], 0.7, 0.3);
    g.look(t, &land, &home)?;
    let first = sorted(g.placed(t, dev)?);
    for c in [camera([200.0, 20.0, -90.0], 3.0, 0.2), camera([4.0, 6.0, 3.0], 2.9, 0.1), camera([8.0, 3.0, 5.0], 0.7, 0.3)] {
        g.look(t, &land, &c)?;
        g.placed(t, dev)?;
    }
    g.look(t, &land, &home)?;
    let again = sorted(g.placed(t, dev)?);
    t.ok(first.len() > 1000 && first == again, &format!("{level}: the camera came back: the same {} plants, bit for bit ({})", first.len(), again.len()));
    // a flight of 5 cm a frame, a turn with it: what comes or goes well inside the view is next to nothing in size
    type Seen = BTreeMap<(u32, i64, i64), (f64, V)>;
    let (mut before, mut worst, mut fresh): (Option<Seen>, f64, usize) = (None, 0.0, 0);
    for f in 0..14 {
        let cam = camera([4.0 + 0.04 * f as f64, 6.0, 3.0 - 0.03 * f as f64], 0.7 + 0.004 * f as f64, 0.3);
        g.look(t, &land, &cam)?;
        g.s.set_origin([0.0; 3]);
        let got = g.placed(t, dev)?;
        let view = ref_camera(&cam);
        let now: Seen = got.iter().filter(|g| g.list < 2 * all[g.kind as usize].levels.len() as u32)
            .map(|p| { let at = |v: f64| floor(v / all[p.kind as usize].spacing as f64) as i64; ((p.kind, at(p.f(0)), at(p.f(2))), (p.f(3), [p.f(0), p.f(1), p.f(2)])) }).collect();
        if let Some(v) = &before {
            let inside = |p: &V| view.distances(*p).iter().all(|d| *d > 0.6);
            for (k, (s, p)) in now.iter().filter(|x| inside(&x.1.1)) {
                let was = v.get(k).map_or(0.0, |x| x.0);
                fresh += usize::from(was == 0.0);
                worst = worst.max((s - was).abs());
                if (s - was).abs() > 0.1 {
                    crate::tests::out(&format!("    {k:?} {s:.3} war {was:.3} bei {p:?}, Bild {f}"));
                }
            }
            for (k, (s, p)) in v.iter().filter(|(k, (_, p))| inside(p) && !now.contains_key(k)) {
                fresh += 1;
                worst = worst.max(*s);
                if *s > 0.1 {
                    crate::tests::out(&format!("    {k:?} {s:.3} ist weg bei {p:?}, Bild {f}"));
                }
            }
        }
        before = Some(now);
    }
    t.ok(fresh > 0 && worst < 0.08, &format!("{level}: in a flight {fresh} plants come or go within the view; the largest change of a size from frame to frame {worst:.4}"));
    // the wind: the bend of the last frame is what that frame had, and none moves at a stopped clock
    let mut one = all.clone();
    one.truncate(1);
    one[0].sway = 0.4;
    t.res(g.s.set_plants(&one), "set_plants")?;
    g.s.set_wind([6.0, -3.0]);
    g.look(t, &land, &home)?;
    let (mut off, mut far, mut last): (f64, f64, Option<BTreeMap<[u32; 2], u32>>) = (0.0, 0.0, None);
    for f in 0..5 {
        g.s.set_time(10.0 + f as f64 / 60.0);
        let got = g.placed(t, dev)?;
        for p in &got {
            let b = [half(p.words[6] & 0xffff), half(p.words[6] >> 16)];
            far = far.max(sqrt(b[0] * b[0] + b[1] * b[1]));
            if let Some(v) = last.as_ref().and_then(|z| z.get(&[p.words[0], p.words[2]])) {
                for s in [0, 16] {
                    off = off.max((half(v >> s & 0xffff) - half(p.words[7] >> s & 0xffff)).abs());
                }
            }
        }
        last = Some(got.iter().map(|p| ([p.words[0], p.words[2]], p.words[6])).collect());
    }
    t.ok(far > 0.1 && far < 1.0 && off < 2e-3, &format!("{level}: in a wind of 6.7 m/s the tips go up to {far:.2} m, the last frame's bend within {off:.4} m"));
    let got = g.placed(t, dev)?;
    t.ok(!got.is_empty() && got.iter().all(|p| p.words[6] == p.words[7]), &format!("{level}: the clock stands: no plant moves"));
    g.s.set_wind([0.0; 2]);
    g.placed(t, dev)?;
    let got = g.placed(t, dev)?;
    t.ok(got.iter().all(|p| p.words[6] & 0x7fff_7fff == 0), &format!("{level}: without a wind they stand straight"));
    Some(())
}

/// a signed 16-bit fraction
fn snorm(v: u32) -> f64 {
    ((v & 0xffff) as u16 as i16 as f64 / 32767.0).max(-1.0)
}

/// fields: two beds side by side, one of them turned, with a tractor's lanes; a track through the first
fn beds(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut g = ready(t, dev)?;
    let land = Rough { seed: 5, amp: 2.0 };
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(g.st.blades, g.st.plain)], 0.0)], 0.5);
    (a.spacing, a.density, a.full, a.reach, a.grow, a.seed, a.falls, a.broad, a.size) = (0.4, 1.0, 20.0, 300.0, 1.0, 5, 1.0, 0.12, [1.0, 1.0]);
    (a.from, a.to, a.steepest) = (-1.0, 0.0, 4.0);
    let mut rows = PlantRows::new(1 << 3, 0.8);
    rows.loose = [0.5, 0.1];
    a.rows = Some(rows);
    t.res(g.s.set_plants(&[a.clone()]), "set_plants")?;
    g.s.set_occlusion(false);
    // the first straight, corners the other way round; the second turned by 30 degrees; a third of another crop
    let (sn, cs) = cpu::sincos(0.5236);
    let mut one = PlantBed::new(3, [-20.0, -8.0], vec![[-14.0, -9.0], [-14.0, 9.0], [15.0, 11.0], [15.0, -9.0]], [1.0, 0.0]);
    (one.margin, one.seed) = (0.3, 7);
    one.lanes = Some(PlantLanes { every: 9.0, first: -1.5, gauge: 1.0, wheel: 0.25 });
    let two = PlantBed::new(3, [16.0, 6.0], vec![[-8.0, -10.0], [9.0, -7.0], [12.0, 6.0], [0.0, 12.0]], [cs as f32, sn as f32]);
    let three = PlantBed::new(4, [0.0, 40.0], vec![[-8.0, -8.0], [8.0, -8.0], [0.0, 8.0]], [1.0, 0.0]);
    let all = [one.clone(), two.clone(), three];
    t.res(g.s.set_plant_beds(&all), "set_plant_beds")?;
    // how far a place lies within a bed (its margin off), where it lies along and across its rows
    let within = |b: &PlantBed, x: f64, z: f64| -> f64 {
        let p = [x - b.at[0], z - b.at[1]];
        let n = b.corners.len();
        let turn: f64 = (0..n).map(|i| { let (a, c) = (b.corners[i], b.corners[(i + 1) % n]); (a[0] * c[1] - c[0] * a[1]) as f64 }).sum();
        (0..n).map(|i| {
            let (a, c) = (b.corners[i].map(f64::from), b.corners[(i + 1) % n].map(f64::from));
            let (dx, dz) = (c[0] - a[0], c[1] - a[1]);
            (dx * (p[1] - a[1]) - dz * (p[0] - a[0])) / sqrt(dx * dx + dz * dz) * if turn < 0.0 { -1.0 } else { 1.0 }
        }).fold(f64::INFINITY, f64::min) - b.margin as f64
    };
    let frame = |b: &PlantBed, x: f64, z: f64| { let (p, q) = (x - b.at[0], z - b.at[1]); let (c, s) = (b.along[0] as f64, b.along[1] as f64); [p * c + q * s, q * c - p * s] };
    let cam = camera([-4.0, 30.0, 0.0], 0.0, 1.5607);
    g.look(t, &land, &cam)?;
    let got = g.placed(t, dev)?;
    let origin = g.s.origin();
    let (mut n, mut aus, mut neben, mut gasse) = ([0usize; 2], 0, 0.0f64, 0);
    for p in &got {
        let (x, z) = (p.f(0) + origin[0], p.f(2) + origin[2]);
        let k = usize::from(within(&two, x, z) > within(&one, x, z));
        let b = [&one, &two][k];
        aus += usize::from(within(b, x, z) < -1e-3);
        n[k] += 1;
        let q = frame(b, x, z);
        // (a row's middle lies half a row's breadth from the bed's `at`)
        let r = q[1] / 0.8 - floor(q[1] / 0.8) - 0.5;
        neben = neben.max((r * 0.8).abs());
        if k == 0 {
            let v = (q[1] + 1.5) / 9.0;
            let v = (v - floor(v + 0.5)).abs() * 9.0;
            gasse += usize::from((v - 1.0).abs() < 0.249);
        }
    }
    // (from 30 m up all of them are thinned the same way: by their distance; only that there are many counts here)
    t.ok(n[0] > 200 && n[1] > 200 && aus == 0 && neben < 0.0405 && gasse == 0, &format!("{level}: {n:?} plants in two beds, {aus} beyond an outline, at most {neben:.3} m beside their row, {gasse} in a lane"));
    // ---- near by all of them, one for each place
    let cam = camera([-22.0, 4.0, -8.0], 0.0, 1.5607);
    g.look(t, &land, &cam)?;
    let there = |got: &[Got], o: V| -> usize { got.iter().filter(|p| { let (x, z) = (p.f(0) + o[0] + 22.0, p.f(2) + o[2] + 8.0); x.abs() < 1.6 && z.abs() < 0.9 }).count() };
    let got = g.placed(t, dev)?;
    let o = g.s.origin();
    let dicht = there(&got, o);
    t.ok((8..=20).contains(&dicht), &format!("{level}: {dicht} plants on 3.2 x 1.8 m, one on 0.4 x 0.8 m (but for a lane)"));
    // ---- the same bed later, among others: the same plants
    let first = sorted(got);
    t.res(g.s.set_plant_beds(&[two.clone(), one.clone()]), "set_plant_beds")?;
    let again = sorted(g.placed(t, dev)?);
    t.ok(first == again && !first.is_empty(), &format!("{level}: the beds in another order: the same {} plants, bit for bit ({})", first.len(), again.len()));
    // ---- a track along x through the first bed, two metres broad, worn down in its middle; a tile of 16 m a side
    let mut tr = GroundTracks::new(0.125, 2);
    tr.relief = 0.0;
    t.res(g.s.set_ground_tracks(Some(&tr)), "set_ground_tracks")?;
    for k in 0..2u32 {
        let je = 0.125 * (1u32 << k) as f64;
        let tile = tr.tile(k);
        let start = [-22.0f64, -8.0].map(|v| floor(v / tile + 0.5) as i64 - render3d::TRACK_TILES as i64 / 2);
        t.res(g.s.move_tracks(k, start), "move_tracks")?;
        for i in 0..render3d::TRACK_TILES as i64 {
            let at = [start[0] + i, floor(-8.5 / tile) as i64];
            let texels: Vec<[u8; 4]> = (0..128 * 128).map(|q| {
                let z = (at[1] as f64 + ((q / 128) as f64 + 0.5) / 128.0) * tile;
                let d = (z + 8.5).abs();
                let c = ((1.0 - d) / je + 0.5).clamp(0.0, 1.0);
                let flat = if d < 0.3 { 1.0 } else { 0.62 };
                [(128.0 + 127.0 * c * flat) as u8, 128, (255.0 * c * flat) as u8, 0]
            }).collect();
            t.res(g.s.put_tracks(k, at, [0, 0], [128, 128], &texels), "put_tracks")?;
        }
    }
    let got = g.placed(t, dev)?;
    let (mut liegt, mut falsch, mut steht, mut mitte) = (0, 0, 0, 0);
    for p in &got {
        let (x, z) = (p.f(0) + o[0], p.f(2) + o[2]);
        if (x + 22.0).abs() > 3.0 || (z + 8.0).abs() > 3.0 {
            continue;
        }
        let d = (z + 8.5).abs();
        let lean = [snorm(p.words[13]), snorm(p.words[13] >> 16)];
        let l = sqrt(lean[0] * lean[0] + lean[1] * lean[1]);
        if d < 0.15 {
            mitte += 1;
        } else if d > 0.45 && d < 0.85 {
            // (it lies the way it went, give or take what a stalk does)
            if l > 0.8 && lean[0] > 0.85 * l { liegt += 1 } else { falsch += 1 }
        } else if d > 1.2 && within(&one, x, z) > 0.6 {
            // (at a lane's edge some lean out)
            if l < 0.36 { steht += 1 } else { falsch += 1 }
        }
    }
    t.ok(liegt >= 3 && steht >= 8 && falsch == 0 && mitte == 0, &format!("{level}: a track: {liegt} plants lie the way it went, {steht} beside it stand, {falsch} do neither, {mitte} are left where it is worn"));
    g.s.clear_tracks();
    let again = sorted(g.placed(t, dev)?);
    t.ok(first == again, &format!("{level}: without the track they stand as before"));
    // ---- refused
    let mut n = 0;
    for f in [&|b: &mut PlantBed| b.crop = 40, &|b: &mut PlantBed| b.corners.truncate(2), &|b: &mut PlantBed| b.along = [1.0, 1.0], &|b: &mut PlantBed| b.margin = -1.0] as [&dyn Fn(&mut PlantBed); 4] {
        let mut b = one.clone();
        f(&mut b);
        n += u32::from(g.s.set_plant_beds(&[b]).is_err());
    }
    n += u32::from(g.s.put_tracks(0, [900, 900], [3, 0], [2, 2], &[[0; 4]; 4]).is_err()) + u32::from(g.s.put_tracks(4, [0, 0], [0, 0], [128, 128], &vec![[0; 4]; 128 * 128]).is_err());
    n += u32::from(g.s.set_ground_tracks(Some(&GroundTracks::new(0.0, 3))).is_err());
    t.ok(n == 7, &format!("{level}: beds and tracks out of range are refused: {n} of 7"));
    Some(())
}

fn pictures(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut g = ready(t, dev)?;
    let land = Rough { seed: 5, amp: 5.0 };
    let all = kinds(&g.st);
    // a man's height over the land, hills around, a box to stand behind some of it (the occlusion test needs an instance)
    let eye = |y: f64| [2.0, y, 1.0];
    let y = RefClip::new(&g.desc, eye(0.0), &land).height(2.0, 1.0)? + 1.7;
    g.look(t, &land, &camera(eye(y), 0.4, 0.12))?;
    t.res(g.s.add(Instance { mesh: g.st.foot, material: g.st.layers[3], transform: Transform { pos: [4.0, y - 2.0, -5.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [20.0; 3] } }), "a box")?;
    t.res(g.s.set_shadows(Some(&Shadows { distance: 40.0, size: 1024, cascades: 3, ..Shadows::DEFAULT })), "shadows")?;
    let bare = g.shot(t, dev, "no plants")?;
    t.res(g.s.set_plants(&all), "set_plants")?;
    // with and without the occlusion test: a few frames, the same picture, fewer plants
    g.s.set_occlusion(false);
    let a = g.shot(t, dev, "plants")?;
    let every = g.placed(t, dev)?.iter().filter(|p| p.kind != 0 || p.list < 2).count();
    g.s.set_occlusion(true);
    g.shot(t, dev, "plants")?;
    let b = g.shot(t, dev, "plants")?;
    let there = g.placed(t, dev)?;
    let seen = there.iter().filter(|p| p.kind != 0 || p.list < 2).count();
    let casting = there.len() - seen;
    t.ok(differ(&a, &b) <= 2 && differ(&a, &bare) > 4000, &format!("{level}: with and without the occlusion test {} pixels differ; the plants change {} of {}", differ(&a, &b), differ(&a, &bare), a.len() / 4));
    t.ok(seen < every * 9 / 10, &format!("{level}: the occlusion test leaves {seen} of {every} plants"));
    // their shadows
    let stats = g.s.plant_stats();
    let mut k = all.clone();
    k[0].shadow = None;
    t.res(g.s.set_plants(&k), "set_plants")?;
    let c = g.shot(t, dev, "without their shadows")?;
    let darker = b.chunks_exact(4).zip(c.chunks_exact(4)).filter(|(a, b)| a[1] < b[1]).count();
    t.ok(darker > 200 && g.s.plant_stats().shadow_draws == 0, &format!("{level}: the shadows of a kind darken {darker} pixels: {casting} plants, {} draws", stats.shadow_draws));
    // the anti-aliasing over time, where they write their own motion
    t.res(g.s.set_plants(&all), "set_plants")?;
    g.s.set_antialias(Antialias::Temporal);
    g.s.set_wind([5.0, 2.0]);
    let mut last = Vec::new();
    for f in 0..6 {
        g.s.set_time(3.0 + f as f64 / 60.0);
        last = g.shot(t, dev, "over time")?;
    }
    t.ok(differ(&last, &bare) > 4000, &format!("{level}: the anti-aliasing over time with plants in the wind"));
    g.s.set_antialias(Antialias::None);
    g.s.set_wind([0.0; 2]);
    // taken away: as before
    t.res(g.s.set_plants(&[]), "no plants")?;
    let d = g.shot(t, dev, "no plants again")?;
    t.ok(d == bare && g.s.plants().is_empty(), &format!("{level}: without plants as before, byte for byte"));
    // refusals
    let mut bad = all[0].clone();
    bad.from = bad.to;
    t.ok(g.s.set_plants(&[bad]).is_err(), &format!("{level}: from = to is refused"));
    let mut bad = kinds(&g.st).remove(0);
    bad.heights = [2.0, 2.0];
    t.ok(g.s.set_plants(&[bad]).is_err(), &format!("{level}: a band of no height is refused"));
    let mut bad = kinds(&g.st).remove(0);
    bad.near = 11.0;
    t.ok(g.s.set_plants(&[bad]).is_err(), &format!("{level}: drawn back farther than 10 m is refused"));
    let mut bad = all[0].clone();
    bad.levels[0].parts[0].0 = MeshId(9999);
    t.ok(g.s.set_plants(&[all[0].clone(), bad]).is_err() && g.s.plants().is_empty(), &format!("{level}: a mesh the renderer does not have"));
    t.ok(g.s.set_plants(&vec![all[0].clone(); render3d::PLANT_KINDS_MAX + 1]).is_err(), &format!("{level}: too many kinds"));
    t.res(g.s.set_plants(&all), "set_plants")?;
    t.ok(g.r.remove_mesh(g.st.blades).is_err(), &format!("{level}: a mesh that plants use is not removed"));
    t.res(g.s.set_plants(&[]), "no plants")?;
    t.ok(g.r.remove_mesh(g.st.blades).is_ok(), &format!("{level}: ... and goes when they do not any more"));
    Some(())
}

/// (the terrain wave) a land with colours of its own: a plant takes its share of them, its foot all of the ground's.  Against the same
/// plants in that colour on a ground of that colour, without any land's colours
fn coloured(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let rough = Rough { seed: 5, amp: 4.0 };
    let tint = [96u8, 160, 64];
    let of = |share: f32| tint.map(|c| 1.0 + share * (c as f32 / 128.0 - 1.0));
    let shot = |t: &mut T, tints: bool, land: f32, own: [f32; 3], ground: [f32; 3]| -> Option<Vec<u8>> {
        let mut g = ready(t, dev)?;
        let mut kind = kinds(&g.st).remove(0);
        (kind.land, kind.foot, kind.ground, kind.tints) = (land, 0.0, 0.5, [own; 2]);
        if !tints {
            for (l, c) in g.st.layers.iter_mut().zip([[0.30f32, 0.35, 0.15], [0.40, 0.33, 0.20], [0.22, 0.17, 0.12], [0.45, 0.44, 0.40]]) {
                *l = t.res(g.r.add_material(&Material { roughness: 0.95, ..Material::color(c[0] * ground[0], c[1] * ground[1], c[2] * ground[2]) }), "material")?;
            }
            for k in 0..4 {
                g.desc.layers[k] = Some(TerrainLayer::new(g.st.layers[k], 4.0));
            }
        }
        g.desc.tints = tints;
        t.res(g.s.set_terrain(Some(&g.desc)), "set_terrain")?;
        t.res(g.s.set_plants(&[kind]), "set_plants")?;
        g.look(t, &Tinted(&rough, Some(tint)), &camera([2.0, 7.0, 0.0], 1.0, 0.25))?;
        g.shot(t, dev, "plants")
    };
    let worst = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
    let plain = shot(t, false, 0.0, [1.0; 3], [1.0; 3])?;
    for share in [0.0f32, 0.6, 1.0] {
        let a = shot(t, true, share, [1.0; 3], [1.0; 3])?;
        let b = shot(t, false, 0.0, of(share), of(1.0))?;
        t.ok(worst(&a, &b) <= 1 && differ(&a, &plain) > 10_000, &format!("{level}: plants that take {share} of the land's colour: within {} of 255 of plants of that colour on a ground of that colour; {} pixels of the land without colours differ", worst(&a, &b), differ(&a, &plain)));
    }
    let (a, b) = (shot(t, true, 0.0, [1.0; 3], [1.0; 3])?, shot(t, true, 1.0, [1.0; 3], [1.0; 3])?);
    t.ok(differ(&a, &b) > 2000, &format!("{level}: the test can tell: a share of 0 and of 1 differ in {} pixels", differ(&a, &b)));
    Some(())
}

/// Voll and Basis draw the same
fn both(t: &mut T) {
    let mut shots: Vec<Vec<u8>> = Vec::new();
    on_levels(t, &mut |t, dev, _| {
        let one = |t: &mut T| -> Option<Vec<u8>> {
            let mut g = ready(t, dev)?;
            let all = kinds(&g.st);
            t.res(g.s.set_plants(&all), "set_plants")?;
            t.res(g.s.set_shadows(Some(&Shadows { distance: 40.0, size: 1024, cascades: 2, ..Shadows::DEFAULT })), "shadows")?;
            g.look(t, &Rough { seed: 12, amp: 5.0 }, &camera([2.0, 7.0, 0.0], 1.0, 0.25))?;
            g.shot(t, dev, "plants")
        };
        shots.extend(one(t));
    });
    if let [a, b] = &shots[..] {
        t.ok(differ(a, b) <= 12, &format!("Voll and Basis: {} pixels differ (a tie of two depths goes by the order of the lists)", differ(a, b)));
    }
}

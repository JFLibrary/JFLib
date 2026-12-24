// ground_map -- (GAME2, the region) one picture of the whole land from above, laid on a terrain: what colour each place has, how its face stands,
// how high what grows or stands there is, how wet it is, what it is made of and what grows on it (look_ground.wgsl, plants.wgsl).
// Scene::set_ground_map; docs/RENDER3D.md "Bodenkarte"
//
// A clipmap: `levels` squares of texels about the eye, one within the other, each twice as coarse as the one before it, from a few centimetres to
// some dozen metres a texel.  Each is a layer of texture arrays that wrap: tile (i, k) of level k (GROUND_TILE texels a side) lies at (i, k) modulo
// the tiles a side, so when the eye moves on only the tiles that came in are written.  The app works a tile out when and where it likes (on other
// threads), packs it there (GroundTile::pack: four mip levels, block compressed where the GPU reads that), puts it (Scene::put_ground_tile: it goes up
// with the next frame) and says how much of it counts (Scene::fade_ground_tile).  Where a tile is missing or fading in, the next coarser level shows
// instead: a place grows sharper, it never changes its colour.
//
// In the picture (look_ground.wgsl) a point takes the level whose texels are about as large as its pixels, going over into the next one before the
// pixels outgrow it.  The colour is what the ground looks like there on the whole.  Near by its materials (GroundMaterial) give it their pattern, their
// relief and their roughness, meeting in ragged edges where one is higher than the other; as far as they are seen they are the same colour.  Beyond the
// cascades of the sun's shadows the heights throw them (`shadows`): a wood's edge, a house, an avenue.
//
// A texel with share 0 is not the map's: the terrain's own four layers show.

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

use gpu::*;

use crate::math::{self, V3};
use crate::{MaterialId, Renderer};

/// texels a side of a tile; of a tile's kinds half as many
pub const GROUND_TILE: usize = 128;
pub const GROUND_KINDS: usize = GROUND_TILE / 2;
/// the most levels, the most tiles a side, the materials
pub const GROUND_LEVELS_MAX: usize = 12;
pub const GROUND_TILES_MAX: usize = 16;
pub const GROUND_MATERIALS: usize = 16;
/// heights are kept up to here (m)
pub const GROUND_HIGH: f32 = 64.0;
/// tiles that go up with one frame at the most
pub const GROUND_TILES_A_FRAME: usize = 96;
const MIPS: u32 = 4;

/// what the ground is made of near by: a material of the renderer (its base colour's pattern about its own mean, the alpha how high each texel stands
/// against its neighbours; its normal map; its roughness)
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct GroundMaterial {
    pub material: MaterialId,
    /// metres a repeat of its textures
    pub scale: f32,
    /// 0 ..= 1: how much of its own colour it has near by instead of the map's (a field from afar has the colour of its crop, near by one sees the soil)
    pub own: f32,
    /// its v runs along the direction of the kinds' texel (furrows, setts)
    pub along: bool,
    /// 0 ..= 1: how strong its pattern is
    pub strength: f32,
}

impl GroundMaterial {
    pub const fn new(material: MaterialId, scale: f32) -> GroundMaterial {
        GroundMaterial { material, scale, own: 0.0, along: false, strength: 1.0 }
    }
}

/// a terrain's map (Scene::set_ground_map).  Made with `new`, changed field by field (it may grow)
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct GroundMap {
    /// tiles a side of every level (4, 8 or 16)
    pub tiles: u32,
    /// metres from texel to texel of the finest level, how many levels
    pub spacing: f64,
    pub levels: u32,
    /// so many of the finest levels have kinds (GroundTexels::what)
    pub kinds: u32,
    /// 1 ..: numbers in the kinds' first channel; 0: none, the colour alone
    pub materials: [Option<GroundMaterial>; GROUND_MATERIALS],
    /// between these distances from the eye (m) a material's own colour goes over into the map's
    pub own: [f32; 2],
    /// between these distances the heights begin to throw the sun's shadows; INFINITY: never
    pub shadows: [f32; 2],
    /// the finest level that knows how high things stand (finer ones show the ground between them)
    pub shadow_level: u32,
    /// texels a pixel takes across (0.5: twice as sharp as needed, 1: as sharp as the pixels)
    pub sharp: f32,
    /// what woods look like from far away; None: all of it is ground
    pub crowns: Option<GroundCrowns>,
}

/// (GroundMap::crowns) woods from far away: where a green texel stands higher than some three metres it is lit as leaves are, without any gloss and with what
/// comes through them (as Leaves::through); and where the terrain itself is raised by a wood (a TerrainSource that adds its height), its steep sides
/// have the colour of a wood's edge, not that of the field before it
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundCrowns {
    pub through: f32,
    /// a wood's edge from beside (linear)
    pub side: [f32; 3],
    /// between these distances from the eye (m) the caller's own trees end.  Seen from beside a wood is lighter or darker than from above (its crowns' lit or
    /// shaded sides); nearer than this only closed woods are, not the crowns under single trees
    pub from: [f32; 2],
}

impl GroundMap {
    pub const fn new(spacing: f64, levels: u32) -> GroundMap {
        GroundMap { tiles: 16, spacing, levels, kinds: 0, materials: [None; GROUND_MATERIALS], own: [45.0, 120.0], shadows: [f32::INFINITY; 2], shadow_level: 0, sharp: 0.8, crowns: None }
    }

    /// texels a side of a level
    pub const fn size(&self) -> u32 {
        self.tiles * GROUND_TILE as u32
    }

    /// metres a tile of a level is wide
    pub fn tile(&self, level: u32) -> f64 {
        GROUND_TILE as f64 * self.spacing * (1u64 << level) as f64
    }

    fn check(&self) -> Result<()> {
        let fine = matches!(self.tiles, 4 | 8 | 16) && self.spacing.is_finite() && self.spacing > 0.0 && (1..=GROUND_LEVELS_MAX as u32).contains(&self.levels) && self.kinds <= self.levels
            && self.materials[0].is_none() && self.materials.iter().flatten().all(|m| m.scale.is_finite() && m.scale > 0.0) && self.own[0] < self.own[1] && self.shadows[0] >= 0.0
            && (self.shadows[0] < self.shadows[1] || self.shadows[0] == f32::INFINITY) && self.sharp > 0.0 && self.sharp.is_finite()
            && self.crowns.is_none_or(|c| (0.0..=1.0).contains(&c.through) && c.side.iter().all(|v| (0.0..=1.0).contains(v)) && c.from[0] >= 0.0 && c.from[0] < c.from[1] && c.from[1].is_finite());
        if fine { Ok(()) } else { Err(GpuError::Invalid("GroundMap: 4, 8 or 16 tiles, 1 ..= 12 levels, kinds no more than levels, materials from number 1 on, own and shadows rising")) }
    }
}

/// a tile's texels, row by row (x runs first), GROUND_TILE a side
pub struct GroundTexels<'a> {
    /// the colour (linear), the map's share (0: the terrain's layers)
    pub color: &'a [[f32; 4]],
    /// the face's normal (x, z; its y is up), how high over the ground what is seen there lies (m), how wet it is (1: water)
    pub shape: &'a [[f32; 4]],
    /// (levels with kinds; GROUND_KINDS a side) the material's number, what grows (0 ..= 31: PlantKind::on), how much of it, the direction of its rows
    /// (0 ..= 255: half a turn from +x towards +z)
    pub what: Option<&'a [[u8; 4]]>,
}

/// a tile ready to go up
pub struct GroundTile {
    data: Vec<u8>,
    blocks: bool,
    kinds: bool,
}

/// an image of a packed tile: which (0 the colour, 1 the normals, 2 heights and wetness), its mip, where it begins, bytes a row
struct Part {
    image: u32,
    mip: u32,
    at: u64,
    row: u32,
}

/// how a packed tile lies: its images, where the kinds begin, its bytes with them
fn layout(blocks: bool) -> (Vec<Part>, u64, u64) {
    let mut v = Vec::with_capacity(3 * MIPS as usize);
    let mut at = 0u64;
    for image in 0..3 {
        for mip in 0..MIPS {
            let n = GROUND_TILE as u32 >> mip;
            let (bytes, rows) = if blocks { (n / 4 * 16, n / 4) } else { (n * if image == 0 { 4 } else { 2 }, n) };
            // (WebGPU wants a row's bytes a multiple of 256)
            let row = bytes.next_multiple_of(256);
            v.push(Part { image, mip, at, row });
            at += row as u64 * rows as u64;
        }
    }
    (v, at, at + (GROUND_KINDS * GROUND_KINDS * 4) as u64)
}

impl GroundTile {
    /// `blocks`: as Renderer::compressed_textures says.  Panics for slices that are not a tile's
    pub fn pack(t: &GroundTexels, blocks: bool) -> GroundTile {
        assert!(t.color.len() == GROUND_TILE * GROUND_TILE && t.shape.len() == t.color.len() && t.what.is_none_or(|w| w.len() == GROUND_KINDS * GROUND_KINDS));
        let (parts, kinds, all) = layout(blocks);
        let mut data = vec![0u8; if t.what.is_some() { all } else { kinds } as usize];
        let (mut color, mut shape) = (t.color.to_vec(), t.shape.to_vec());
        let table = srgb_table();
        for mip in 0..MIPS {
            let n = GROUND_TILE >> mip;
            if mip > 0 {
                halve(&mut color, 2 * n, true);
                halve(&mut shape, 2 * n, false);
            }
            // ---- in 8 bits (the shape's to a fraction of one: its blocks keep that)
            let c: Vec<[u8; 4]> = color[..n * n].iter().map(|c| [srgb(&table, c[0]), srgb(&table, c[1]), srgb(&table, c[2]), (c[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u8]).collect();
            for p in parts.iter().filter(|p| p.mip == mip) {
                let out = &mut data[p.at as usize..];
                let row = p.row as usize;
                let two = |s: &[f32; 4]| if p.image == 1 { [s[0].clamp(-1.0, 1.0) * 127.5 + 127.5, s[1].clamp(-1.0, 1.0) * 127.5 + 127.5] } else { [(s[2] * (255.0 / GROUND_HIGH)).clamp(0.0, 255.0), s[3].clamp(0.0, 1.0) * 255.0] };
                match (blocks, p.image) {
                    (false, 0) => for (y, l) in c.chunks_exact(n).enumerate() {
                        for (x, c) in l.iter().enumerate() {
                            out[y * row + 4 * x..y * row + 4 * x + 4].copy_from_slice(c);
                        }
                    },
                    (false, _) => for (y, l) in shape[..n * n].chunks_exact(n).enumerate() {
                        for (x, s) in l.iter().enumerate() {
                            let v = two(s);
                            out[y * row + 2 * x..y * row + 2 * x + 2].copy_from_slice(&[(v[0] + 0.5) as u8, (v[1] + 0.5) as u8]);
                        }
                    },
                    (true, _) => for by in 0..n / 4 {
                        for bx in 0..n / 4 {
                            let o = by * row + 16 * bx;
                            let place = |i: usize| (4 * by + i / 4) * n + 4 * bx + i % 4;
                            if p.image == 0 {
                                out[o..o + 16].copy_from_slice(&bc7(&core::array::from_fn(|i| c[place(i)])));
                            } else {
                                let v: [[f32; 2]; 16] = core::array::from_fn(|i| two(&shape[place(i)]));
                                out[o..o + 8].copy_from_slice(&bc4(&v.map(|v| v[0])));
                                out[o + 8..o + 16].copy_from_slice(&bc4(&v.map(|v| v[1])));
                            }
                        }
                    },
                }
            }
        }
        if let Some(w) = t.what {
            for (o, w) in data[kinds as usize..].chunks_exact_mut(4).zip(w) {
                o.copy_from_slice(w);
            }
        }
        GroundTile { data, blocks, kinds: t.what.is_some() }
    }

    /// its bytes (what keeping it costs)
    pub fn bytes(&self) -> usize {
        self.data.len()
    }
}

/// a square of n x n texels to half its side, in place; `weigh`: by the fourth channel (a colour that has no share does not count)
fn halve(v: &mut Vec<[f32; 4]>, n: usize, weigh: bool) {
    let h = n / 2;
    for y in 0..h {
        for x in 0..h {
            let q = [v[2 * y * n + 2 * x], v[2 * y * n + 2 * x + 1], v[(2 * y + 1) * n + 2 * x], v[(2 * y + 1) * n + 2 * x + 1]];
            let all = q[0][3] + q[1][3] + q[2][3] + q[3][3];
            v[y * h + x] = if weigh && all > 1e-4 && all < 3.999 {
                let c = |k: usize| q.iter().map(|q| q[k] * q[3]).sum::<f32>() / all;
                [c(0), c(1), c(2), 0.25 * all]
            } else {
                core::array::from_fn(|k| 0.25 * (q[0][k] + q[1][k] + q[2][k] + q[3][k]))
            };
        }
    }
    v.truncate(h * h);
}

/// sRGB by the root of the linear value, in 1023rds
fn srgb_table() -> Vec<u8> {
    (0..1024).map(|i| {
        let r = i as f64 / 1023.0;
        let v = r * r;
        let e = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * math::pow(v, 1.0 / 2.4) - 0.055 };
        (e * 255.0 + 0.5) as u8
    }).collect()
}

#[inline]
fn srgb(t: &[u8], v: f32) -> u8 {
    t[(math::sqrt(v.clamp(0.0, 1.0) as f64) as f32 * 1023.0 + 0.5) as usize]
}

/// the 4-bit indices' weights of BC7, in 64ths
const W4: [i32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];

/// a block of BC7, always mode 6: one line through the colours (with the alpha), 16 steps along it
fn bc7(p: &[[u8; 4]; 16]) -> [u8; 16] {
    let f: [[f32; 4]; 16] = p.map(|p| p.map(|v| v as f32));
    let mut m = [0.0f32; 4];
    for q in &f {
        for k in 0..4 {
            m[k] += q[k] * (1.0 / 16.0);
        }
    }
    // ---- the line's direction: the largest spread's, twice through the covariance
    let mut c = [[0.0f32; 4]; 4];
    for q in &f {
        let d: [f32; 4] = core::array::from_fn(|k| q[k] - m[k]);
        for i in 0..4 {
            for k in 0..4 {
                c[i][k] += d[i] * d[k];
            }
        }
    }
    let widest = (0..4).max_by(|a, b| c[*a][*a].total_cmp(&c[*b][*b])).unwrap_or(0);
    let mut a = c[widest];
    for _ in 0..3 {
        let b: [f32; 4] = core::array::from_fn(|i| (0..4).map(|k| c[i][k] * a[k]).sum());
        let most = b.iter().fold(0.0f32, |s, v| s.max(v.abs()));
        if most < 1e-6 {
            break;
        }
        a = b.map(|v| v / most);
    }
    let long: f32 = a.iter().map(|v| v * v).sum();
    let (mut lo, mut hi) = (0.0f32, 0.0f32);
    if long > 1e-9 {
        for q in &f {
            let t = (0..4).map(|k| (q[k] - m[k]) * a[k]).sum::<f32>() / long;
            (lo, hi) = (lo.min(t), hi.max(t));
        }
    }
    // ---- its ends in 7 bits and a common last one each
    let end = |t: f32| -> ([i32; 4], i32) {
        let e: [f32; 4] = core::array::from_fn(|k| (m[k] + a[k] * t).clamp(0.0, 255.0));
        let mut best = (f32::MAX, [0i32; 4], 0i32);
        for bit in 0..2 {
            let q: [i32; 4] = core::array::from_fn(|k| (((e[k] - bit as f32) * 0.5 + 0.5) as i32).clamp(0, 127));
            let err: f32 = (0..4).map(|k| { let d = (2 * q[k] + bit) as f32 - e[k]; d * d }).sum();
            if err < best.0 {
                best = (err, q, bit);
            }
        }
        (best.1, best.2)
    };
    let (mut e0, mut e1) = (end(lo), end(hi));
    let full = |e: &([i32; 4], i32)| -> [f32; 4] { core::array::from_fn(|k| (2 * e.0[k] + e.1) as f32) };
    let (g0, g1) = (full(&e0), full(&e1));
    let d: [f32; 4] = core::array::from_fn(|k| g1[k] - g0[k]);
    let l: f32 = d.iter().map(|v| v * v).sum();
    let mut ix = [0u8; 16];
    if l > 0.5 {
        for (i, q) in ix.iter_mut().zip(&f) {
            let t = (0..4).map(|k| (q[k] - g0[k]) * d[k]).sum::<f32>() * (64.0 / l);
            // (the weights are 4.27 apart)
            let mut n = ((t * (15.0 / 64.0) + 0.5) as i32).clamp(0, 15);
            let far = |n: i32| (W4[n as usize] as f32 - t).abs();
            if n > 0 && far(n - 1) < far(n) {
                n -= 1;
            } else if n < 15 && far(n + 1) < far(n) {
                n += 1;
            }
            *i = n as u8;
        }
    }
    // (the first index has three bits only)
    if ix[0] > 7 {
        core::mem::swap(&mut e0, &mut e1);
        for i in &mut ix {
            *i = 15 - *i;
        }
    }
    let mut out = 0x40u128;
    let mut at = 7;
    for k in 0..4 {
        out |= (e0.0[k] as u128) << at | (e1.0[k] as u128) << (at + 7);
        at += 14;
    }
    out |= (e0.1 as u128) << 63 | (e1.1 as u128) << 64;
    at = 65;
    for (n, i) in ix.iter().enumerate() {
        out |= (*i as u128) << at;
        at += if n == 0 { 3 } else { 4 };
    }
    out.to_le_bytes()
}

/// a channel's block (BC4; two of them are BC5): 8 steps between two values, `v` in 0 ..= 255 with its fraction
fn bc4(v: &[f32; 16]) -> [u8; 8] {
    let (lo, hi) = v.iter().fold((f32::MAX, f32::MIN), |s, v| (s.0.min(*v), s.1.max(*v)));
    let mut b = lo as i32;
    let mut a = (hi as i32 + i32::from(hi > hi as i32 as f32)).min(255);
    if a <= b {
        (a, b) = if b < 255 { (b + 1, b) } else { (255, 254) };
    }
    let mal = 7.0 / (a - b) as f32;
    let mut out = a as u64 | (b as u64) << 8;
    for (n, v) in v.iter().enumerate() {
        let t = (((a as f32 - v) * mal + 0.5) as u64).min(7);
        out |= (match t { 0 => 0, 7 => 1, t => t + 1 }) << (16 + 3 * n);
    }
    out.to_le_bytes()
}

/// TerrainU's part (terrain.wgsl): per level where its window begins, how it wraps; the settings; the materials; the tiles' weights
pub(crate) const MAP_WORDS: usize = 4 * (2 * GROUND_LEVELS_MAX + 3 + 2 * GROUND_MATERIALS + 4 + WEIGHTS / 16);
const WEIGHTS: usize = GROUND_LEVELS_MAX * GROUND_TILES_MAX * GROUND_TILES_MAX;

struct Level {
    /// the window's first tile
    start: Option<[i64; 2]>,
    /// per place in the ring the tile that lies there, how much it counts
    held: Vec<(Option<[i64; 2]>, u8)>,
}

pub(crate) struct Map {
    pub desc: GroundMap,
    pub on: bool,
    color: Texture,
    shape: Texture,
    what: Buffer,
    pub color_view: TextureView,
    pub shape_view: TextureView,
    blocks: bool,
    levels: Vec<Level>,
    /// on their way up with the next frame: level, place in the ring, the bytes' place in the stage
    coming: Vec<(u32, [u32; 2], u64, bool)>,
    waiting: Vec<u8>,
    stage: Vec<Option<Buffer>>,
    parts: Vec<Part>,
    kinds_at: u64,
    all: u64,
}

impl Map {
    /// `desc` None: no map (the bindings want something)
    pub(crate) fn new(dev: &Device, desc: Option<&GroundMap>, blocks: bool, frames: usize) -> Result<Map> {
        let d = match desc {
            Some(d) => {
                d.check()?;
                *d
            }
            None => GroundMap::new(1.0, 1),
        };
        let on = desc.is_some();
        let (n, k, mips) = if on { (d.size(), d.levels, MIPS) } else { (4, 1, 1) };
        let tex = |format, layers| dev.create_texture(&TextureDesc { width: n, height: n, depth: 1, layers, mips, format, usage: TextureUsage::SAMPLED | TextureUsage::COPY_DST, cube: false });
        let color = tex(if blocks { Format::Bc7Srgb } else { Format::Rgba8Srgb }, k)?;
        let shape = tex(if blocks { Format::Bc5Unorm } else { Format::Rg8Unorm }, 2 * k)?;
        // (defined from the start: every later write goes from Sampled to Sampled)
        for t in [&color, &shape] {
            let f = t.format();
            for mip in 0..mips {
                let side = (n >> mip).div_ceil(f.block_dim()) as usize;
                let zeros = vec![0u8; side * side * f.block_bytes() as usize];
                for layer in 0..t.layers() {
                    let r = TextureRegion { texture: t, mip, origin: [0; 3], size: [n >> mip, n >> mip, 1], base_layer: layer, layers: 1 };
                    dev.queue().write_texture(&r, &zeros, DataLayout::default(), Layout::Undefined, Layout::Sampled)?;
                }
            }
        }
        let what = dev.create_buffer(&BufferDesc { size: (d.kinds.max(1) as u64 * if on { (d.tiles * d.tiles) as u64 } else { 1 }) * (GROUND_KINDS * GROUND_KINDS * 4) as u64, usage: BufferUsage::STORAGE, memory: MemoryKind::Device })?;
        let view = |t: &Texture| t.create_view(&ViewDesc { dim: ViewDim::D2Array, base_mip: 0, mips: 0, base_layer: 0, layers: 0 });
        let (color_view, shape_view) = (view(&color)?, view(&shape)?);
        let (parts, kinds_at, all) = layout(blocks);
        let levels = (0..d.levels).map(|_| Level { start: None, held: vec![(None, 0); (d.tiles * d.tiles) as usize] }).collect();
        Ok(Map { desc: d, on, color, shape, what, color_view, shape_view, blocks, levels, coming: Vec::new(), waiting: Vec::new(), stage: (0..frames).map(|_| None).collect(), parts, kinds_at, all })
    }

    pub(crate) fn what(&self) -> &Buffer {
        &self.what
    }

    fn place(&self, level: u32, tile: [i64; 2]) -> Result<([u32; 2], usize)> {
        if !self.on || level >= self.desc.levels {
            return Err(GpuError::Invalid("a ground map's tile: a map there is (Scene::set_ground_map), a level of it"));
        }
        let m = self.desc.tiles as i64 - 1;
        let p = [(tile[0] & m) as u32, (tile[1] & m) as u32];
        Ok((p, (p[1] * self.desc.tiles + p[0]) as usize))
    }

    pub(crate) fn start(&mut self, level: u32, start: [i64; 2]) -> Result<()> {
        self.place(level, start)?;
        let n = self.desc.tiles as i64;
        let l = &mut self.levels[level as usize];
        l.start = Some(start);
        for h in &mut l.held {
            if h.0.is_some_and(|t| t[0] < start[0] || t[1] < start[1] || t[0] >= start[0] + n || t[1] >= start[1] + n) {
                *h = (None, 0);
            }
        }
        Ok(())
    }

    pub(crate) fn room(&self) -> usize {
        GROUND_TILES_A_FRAME - self.coming.len().min(GROUND_TILES_A_FRAME)
    }

    pub(crate) fn put(&mut self, dev: &Device, level: u32, tile: [i64; 2], t: &GroundTile, now: bool) -> Result<bool> {
        let (p, i) = self.place(level, tile)?;
        let kinds = level < self.desc.kinds;
        if t.blocks != self.blocks || t.kinds != kinds {
            return Err(GpuError::Invalid("Scene::put_ground_tile: packed for another GPU (Renderer::compressed_textures), or kinds missing or too many for its level"));
        }
        if !now && self.room() == 0 {
            return Ok(false);
        }
        // (one that waits for the same place is out of date)
        if now {
            let n = GROUND_TILE as u32;
            for q in &self.parts {
                let (tex, layer) = if q.image == 0 { (&self.color, level) } else { (&self.shape, level + (q.image - 1) * self.desc.levels) };
                let r = TextureRegion { texture: tex, mip: q.mip, origin: [(p[0] * n) >> q.mip, (p[1] * n) >> q.mip, 0], size: [n >> q.mip, n >> q.mip, 1], base_layer: layer, layers: 1 };
                dev.queue().write_texture(&r, &t.data, DataLayout { offset: q.at, bytes_per_row: q.row, rows_per_image: 0 }, Layout::Sampled, Layout::Sampled)?;
            }
            if kinds {
                dev.queue().write_buffer(&self.what, self.kinds_offset(level, p), &t.data[self.kinds_at as usize..])?;
            }
        } else {
            self.coming.retain(|c| (c.0, c.1) != (level, p));
            self.coming.push((level, p, self.waiting.len() as u64, kinds));
            self.waiting.extend_from_slice(&t.data);
        }
        self.levels[level as usize].held[i] = (Some(tile), 0);
        Ok(true)
    }

    fn kinds_offset(&self, level: u32, p: [u32; 2]) -> u64 {
        ((level * self.desc.tiles + p[1]) * self.desc.tiles + p[0]) as u64 * (GROUND_KINDS * GROUND_KINDS * 4) as u64
    }

    pub(crate) fn fade(&mut self, level: u32, tile: [i64; 2], weight: f32) -> Result<()> {
        let (_, i) = self.place(level, tile)?;
        let h = &mut self.levels[level as usize].held[i];
        if h.0 == Some(tile) {
            h.1 = (weight.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
        Ok(())
    }

    /// Scene::prepare: what waits into this frame's stage
    pub(crate) fn upload(&mut self, dev: &Device, slot: usize) -> Result<u64> {
        if self.coming.is_empty() {
            return Ok(0);
        }
        let s = &mut self.stage[slot];
        if s.is_none() {
            *s = Some(dev.create_buffer(&BufferDesc { size: self.all * GROUND_TILES_A_FRAME as u64, usage: BufferUsage::NONE, memory: MemoryKind::Upload })?);
        }
        if let Some(s) = s {
            s.write(0, &self.waiting)?;
        }
        Ok(self.waiting.len() as u64)
    }

    /// Renderer::record, before anything reads it: the tiles' copies
    pub(crate) fn copies<'a>(&'a self, e: &mut CommandEncoder<'a>, slot: usize) {
        let Some(s) = self.stage[slot].as_ref().filter(|_| !self.coming.is_empty()) else { return };
        for t in [&self.color, &self.shape] {
            e.texture_barrier(t, Layout::Sampled, Layout::CopyDst);
        }
        let n = GROUND_TILE as u32;
        for &(level, p, at, kinds) in &self.coming {
            for q in &self.parts {
                let (tex, layer) = if q.image == 0 { (&self.color, level) } else { (&self.shape, level + (q.image - 1) * self.desc.levels) };
                let r = TextureRegion { texture: tex, mip: q.mip, origin: [(p[0] * n) >> q.mip, (p[1] * n) >> q.mip, 0], size: [n >> q.mip, n >> q.mip, 1], base_layer: layer, layers: 1 };
                e.copy_buffer_to_texture(s, DataLayout { offset: at + q.at, bytes_per_row: q.row, rows_per_image: 0 }, r);
            }
            if kinds {
                e.copy_buffer(s, at + self.kinds_at, &self.what, self.kinds_offset(level, p), (GROUND_KINDS * GROUND_KINDS * 4) as u64);
            }
        }
        for t in [&self.color, &self.shape] {
            e.texture_barrier(t, Layout::CopyDst, Layout::Sampled);
        }
    }

    /// (Scene::submitted) they are there
    pub(crate) fn gone_up(&mut self) {
        self.coming.clear();
        self.waiting.clear();
    }

    /// bytes on the GPU
    pub(crate) fn gpu_bytes(&self) -> u64 {
        let t = |t: &Texture| {
            let f = t.format();
            (0..t.mips()).map(|m| { let n = (t.width() >> m).div_ceil(f.block_dim()) as u64; n * n * f.block_bytes() as u64 }).sum::<u64>() * t.layers() as u64
        };
        t(&self.color) + t(&self.shape) + self.what.size()
    }

    /// TerrainU's words from ground_at on.  o: the scene's origin; pixel: how wide a pixel is at a distance of one; mean: the terrain's layers' mean colours
    pub(crate) fn words(&self, r: &Renderer, o: V3, pixel: f64, mean: [[f32; 3]; 4]) -> [u32; MAP_WORDS] {
        let mut w = [0u32; MAP_WORDS];
        let f = |v: f64| (v as f32).to_bits();
        let n = self.desc.tiles as i64;
        let size = n * GROUND_TILE as i64;
        for (k, l) in self.levels.iter().enumerate() {
            let Some(s) = l.start.filter(|_| self.on) else { continue };
            let je = self.desc.spacing * (1u64 << k) as f64;
            let tile = je * GROUND_TILE as f64;
            w[4 * k..4 * k + 4].copy_from_slice(&[f(s[0] as f64 * tile - o[0]), f(s[1] as f64 * tile - o[2]), f(1.0 / je), f(je)]);
            // (where in the texture its first texel lies; in the ring its first tile)
            let ring = [s[0] & (n - 1), s[1] & (n - 1)];
            let at = 4 * (GROUND_LEVELS_MAX + k);
            w[at..at + 4].copy_from_slice(&[f((ring[0] * GROUND_TILE as i64) as f64 / size as f64), f((ring[1] * GROUND_TILE as i64) as f64 / size as f64), ring[0] as u32, ring[1] as u32]);
            let at = MAP_WORDS - WEIGHTS / 4 + k * GROUND_TILES_MAX * GROUND_TILES_MAX / 4;
            for (i, h) in l.held.iter().enumerate() {
                w[at + i / 4] |= (h.1 as u32) << (8 * (i % 4));
            }
        }
        let at = 8 * GROUND_LEVELS_MAX;
        let d = &self.desc;
        w[at..at + 4].copy_from_slice(&[if self.on { d.levels } else { 0 }, n as u32, d.kinds, d.shadow_level]);
        w[at + 4..at + 8].copy_from_slice(&[f(pixel * d.sharp as f64 / d.spacing), f(1.0 / size as f64), d.own[0].to_bits(), d.own[1].to_bits()]);
        w[at + 8..at + 12].copy_from_slice(&[if d.shadows[0].is_finite() { d.shadows[0] } else { 1e9 }.to_bits(), if d.shadows[1].is_finite() { d.shadows[1] } else { 2e9 }.to_bits(), f(pixel), f(size as f64)]);
        let at = at + 12;
        for (k, m) in d.materials.iter().enumerate() {
            let Some(m) = m.filter(|m| r.has_material(m.material)) else {
                w[at + 4 * k] = u32::MAX;
                continue;
            };
            w[at + 4 * k..at + 4 * k + 4].copy_from_slice(&[crate::slot(m.material.0) as u32, (1.0 / m.scale).to_bits(), m.own.to_bits(), if m.along { -m.strength } else { m.strength }.to_bits()]);
            let c = r.mean_color(m.material);
            let a = at + 4 * (GROUND_MATERIALS + k);
            w[a..a + 4].copy_from_slice(&[c[0].to_bits(), c[1].to_bits(), c[2].to_bits(), 0]);
        }
        // (number 0 is no material: the woods)
        if let Some(c) = d.crowns {
            let a = at + 4 * GROUND_MATERIALS;
            w[a..a + 4].copy_from_slice(&[c.side[0].to_bits(), c.side[1].to_bits(), c.side[2].to_bits(), c.through.to_bits()]);
        }
        let at = at + 8 * GROUND_MATERIALS;
        for (k, m) in mean.iter().enumerate() {
            w[at + 4 * k..at + 3 + 4 * k].copy_from_slice(&m.map(f32::to_bits));
        }
        // (the origin itself, for the materials' places)
        w[at + 3] = f(o[0]);
        w[at + 7] = f(o[2]);
        let from = d.crowns.map_or([1e9, 2e9], |c| c.from);
        (w[at + 11], w[at + 15]) = (from[0].to_bits(), from[1].to_bits());
        w
    }
}

/// (tests) a block of each kind back to its texels, as the GPU does it
#[doc(hidden)]
pub fn ground_blocks(p: &[[u8; 4]; 16], v: &[f32; 16]) -> ([u8; 16], [u8; 8]) {
    (bc7(p), bc4(v))
}

pub(crate) type Boxed = Box<Map>;

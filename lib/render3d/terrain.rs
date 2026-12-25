// terrain -- (GAME2 wave 1c, the first part of G7j; docs/RENDER3D.md "Gelände (G7j)") a heightfield drawn as geometry
// clipmaps (Losasso and Hoppe 2004, in the GPU form of Asirvatham and Hoppe 2005): around the camera `levels` square
// windows of S = 4 block + 2 cells, the cells of level k spacing 2^k times the finest; level k + 1 has a hole where level k
// lies.  Each level's samples (a height and four layer weights) lie in layer k of two texture arrays of T x T texels that
// wrap (texel = sample & (T - 1)): when the camera moves, a window moves by two of its cells and only the strips that came
// in are asked for (TerrainSource) and written.  The shaders (terrain.wgsl, appended to draw.wgsl) build every vertex from
// a patch and its vertex index; the morph towards a window's edge, the seam of zero-area triangles and the exact positions
// are explained there.
//
//   Scene::set_terrain(Some(&TerrainDesc))      the windows, textures and buffers (pipelines: the renderer's, made with the
//                                               first terrain); None: no terrain
//   Scene::update_terrain(&source)              after set_camera: the windows follow the camera, what came in is pulled
//   Scene::invalidate_terrain(min, max)         a region of the world changed: pulled again by the next update
//   Scene::prepare                              per view (camera, cascades) the patches in it (frustum, on the CPU against
//                                               each patch's box: its cells, its heights and the coarser level's), the
//                                               uniform block; Renderer::record draws them after the camera's lists in
//                                               the first pass (they are in the occlusion test's pyramid) and in every
//                                               cascade's depth pass
//
// A window's pieces (in its cells; M = block): the columns and rows [0, M), [M, 2M), [2M, 2M + 2), [2M + 2, 3M + 2),
// [3M + 2, 4M + 2) cut it into blocks of M x M, fix-ups of 2 x M and M x 2 and a centre of 2 x 2.  The finest level draws
// all 25 of them; a coarser one the 16 outer ones and an L-shaped trim one cell wide around the hole (its side depends on
// how the finer window lies in it: one column, one row).  Each level but the last has a seam: degenerate triangles along
// its outer edge, both windings (one of them is front-facing wherever rounding makes them a sliver).  One instanced draw
// per kind of piece and view; a patch is 16 bytes (first sample x, z; level; vertices per row).

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

use gpu::*;

use crate::math::{self, V3};
use crate::quality::GpuClass;
use crate::shadow::CASCADES_MAX;
use crate::{MaterialId, Renderer, slot};

/// the most levels of a terrain
pub const TERRAIN_LEVELS_MAX: usize = 16;
/// the layers a terrain blends
pub const TERRAIN_LAYERS: usize = 4;
/// the largest block (cells a side): the window (4 block + 2) and its border of one sample fit 256 texels, and its
/// vertices 16-bit indices
pub const TERRAIN_BLOCK_MAX: u32 = 62;
/// the smallest block
pub const TERRAIN_BLOCK_MIN: u32 = 4;

/// views a terrain is drawn in: the camera and the sun's cascades
const VIEWS: usize = 1 + CASCADES_MAX;
/// (GAME2 engine wave 1) the far shadows' view from above (far_shadow.rs), after them; all views
pub(crate) const FAR_VIEW: usize = VIEWS;
const VIEWS_ALL: usize = VIEWS + 1;
/// kinds of pieces: block, vertical and horizontal fix-up, vertical and horizontal trim, centre, seam
const KINDS: usize = 7;
const BLOCK: usize = 0;
const VFIX: usize = 1;
const HFIX: usize = 2;
const VTRIM: usize = 3;
const HTRIM: usize = 4;
const CENTER: usize = 5;
const SEAM: usize = 6;
/// terrain.wgsl's TerrainU
const UBO_BYTES: u64 = 16 * 3 + 16 * TERRAIN_LAYERS as u64 + 16 * TERRAIN_LEVELS_MAX as u64 + 16 * (1 + 3 * TERRAIN_HOLES_MAX) as u64 + 4 * (crate::ground_map::MAP_WORDS + crate::tracks::TRACK_WORDS) as u64;
/// (GAME2, the region) the most boxes in which a terrain's faces are left out (Scene::set_terrain_holes)
pub const TERRAIN_HOLES_MAX: usize = 8;
const PATCH_BYTES: u64 = 16;
/// the side of the cells of the boxes' heights (samples)
const CELL: i64 = 8;

/// a layer of a terrain: a material of the renderer (its base colour and texture; the first layer's material also says
/// how the terrain is shaded) and how many metres its texture's uv take
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct TerrainLayer {
    pub material: MaterialId,
    /// metres of the world per unit of uv (finite, above 0)
    pub scale: f32,
}

impl TerrainLayer {
    pub const fn new(material: MaterialId, scale: f32) -> TerrainLayer {
        TerrainLayer { material, scale }
    }
}

/// (GAME2, the region) a box in which a terrain's faces are left out, a tunnel's mouth (Scene::set_terrain_holes).  Whatever asks for its heights goes on
/// as before; its shadows are still cast.  Drawn with look.wgsl's pipelines (a scene with the picture of style 1); without one there is no hole
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerrainHole {
    pub middle: [f64; 3],
    /// the ways its edges run (units, square to each other), half its lengths along them
    pub axes: [[f64; 3]; 3],
    pub half: [f64; 3],
}

impl TerrainHole {
    pub(crate) fn fine(&self) -> bool {
        self.half.iter().all(|v| *v > 0.0)
    }

    /// its three axes for the uniform block: the middle's and each place's share along them, relative to an origin
    fn words(&self, o: V3) -> [u32; 12] {
        let mut w = [0u32; 12];
        for a in 0..3 {
            let n = self.axes[a].map(|v| v / self.half[a]);
            let d = -(0..3).map(|i| n[i] * (self.middle[i] - o[i])).sum::<f64>();
            for (q, v) in [n[0], n[1], n[2], d].into_iter().enumerate() {
                w[4 * a + q] = (v as f32).to_bits();
            }
        }
        w
    }
}

/// a terrain (Scene::set_terrain).  Made with `new` and changed field by field (it may grow)
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct TerrainDesc {
    /// where sample (0, 0) of every level lies; heights add to its y
    pub origin: [f64; 3],
    /// the finest level's spacing in metres: a power of two from 1/16 to 64
    pub spacing: f64,
    /// levels, 1 ..= TERRAIN_LEVELS_MAX: level k's spacing is spacing 2^k, its window (4 block + 2) cells of it
    pub levels: u32,
    /// cells a side of a block, TERRAIN_BLOCK_MIN ..= TERRAIN_BLOCK_MAX (the window: 4 block + 2 cells)
    pub block: u32,
    /// cells of the morph towards a window's edge, 2 ..= block - 1 (0: block / 2)
    pub morph: u32,
    /// 0 ..= 1: how much of the strongest weight the other layers lose before the weights are normalised (0: the weights
    /// as they come, smooth; towards 1: the strongest layer alone, hard edges)
    pub sharpness: f32,
    /// the layers; the first one is needed, a missing one is drawn as the first
    pub layers: [Option<TerrainLayer>; TERRAIN_LAYERS],
    /// (GAME2 wave 2b) on steep slopes the layers' textures are projected from the sides too (along x and z), blended by the
    /// normal (triplanar): rock faces without stretched texels.  Drawn with look.wgsl (look_terrain.wgsl)
    pub triplanar: bool,
    /// (GAME2 wave 2b) the layers' materials' normal maps (on each projection)
    pub normals: bool,
    /// (GAME2, the terrain wave) the land has colours of its own: TerrainSource::tints is asked for them, and each layer's colour is
    /// multiplied by what it gives (fields of one texture in many colours, damp and dry places, the shade under a wood)
    pub tints: bool,
}

impl TerrainDesc {
    /// one layer, the finest level 1 m, 6 levels of block 62 (windows of 250 m to 8 km), the morph over 31 cells
    pub const fn new(layer: TerrainLayer) -> TerrainDesc {
        TerrainDesc { origin: [0.0; 3], spacing: 1.0, levels: 6, block: 62, morph: 0, sharpness: 0.0, layers: [Some(layer), None, None, None], triplanar: false, normals: false, tints: false }
    }

    /// (G7h) the block for a GPU's class, with as many levels as reach as far as before (see docs/RENDER3D.md "Gelände"):
    /// High 62, Medium 46, Low and Software 30; the morph back to its default
    pub fn for_class(self, class: GpuClass) -> TerrainDesc {
        let reach = self.reach();
        let block = match class {
            GpuClass::High => 62,
            GpuClass::Medium => 46,
            _ => 30,
        };
        let mut d = TerrainDesc { block, morph: 0, ..self };
        d.levels = 1;
        while d.reach() < reach && (d.levels as usize) < TERRAIN_LEVELS_MAX {
            d.levels += 1;
        }
        d
    }

    /// cells a side of a window
    pub const fn window(&self) -> u32 {
        4 * self.block + 2
    }

    /// how far the outermost window reaches from its middle (metres)
    pub fn reach(&self) -> f64 {
        (2 * self.block + 1) as f64 * self.spacing * (1u64 << self.levels.saturating_sub(1).min(62)) as f64
    }

    /// texels a side of the textures: the window and a border of one sample, rounded up to a power of two
    pub const fn texture_size(&self) -> u32 {
        (self.window() + 3).next_power_of_two()
    }

    /// the morph's width in cells (TerrainDesc::morph, or block / 2)
    pub const fn morph_width(&self) -> u32 {
        if self.morph == 0 { if self.block / 2 > 2 { self.block / 2 } else { 2 } } else { self.morph }
    }

    pub(crate) fn check(&self) -> Result<()> {
        let pow2 = {
            let mut s = self.spacing;
            let ok = s.is_finite() && s > 0.0;
            while ok && s < 1.0 {
                s *= 2.0;
            }
            while ok && s > 1.0 {
                s *= 0.5;
            }
            ok && s == 1.0
        };
        let fine = self.origin.iter().all(|v| v.is_finite()) && pow2 && (0.0625..=64.0).contains(&self.spacing)
            && (1..=TERRAIN_LEVELS_MAX as u32).contains(&self.levels) && (TERRAIN_BLOCK_MIN..=TERRAIN_BLOCK_MAX).contains(&self.block)
            && (self.morph == 0 || (2..self.block).contains(&self.morph)) && self.sharpness.is_finite() && (0.0..=1.0).contains(&self.sharpness)
            && self.layers[0].is_some() && self.layers.iter().flatten().all(|l| l.scale.is_finite() && l.scale > 0.0);
        if fine {
            Ok(())
        } else {
            Err(GpuError::Invalid("TerrainDesc: spacing a power of two 1/16 ..= 64, 1 ..= 16 levels, block 4 ..= 62, morph 0 or 2 ..= block - 1, sharpness 0 ..= 1, the first layer, scales above 0"))
        }
    }
}

/// where a terrain's samples come from (Scene::update_terrain): the cell system of a game, a heightfield, a test
pub trait TerrainSource {
    /// The heights (metres, added to the terrain's origin y) and the four layers' weights (0 ..= 255) of the samples
    /// (x0 + i, z0 + j) of `level`, i < w, j < h, row by row (j outer): sample (x, z) of level k lies at the terrain's origin
    /// plus (x, z) spacing 2^k.  `heights` and `weights` hold w h entries.  Coarser levels may be point samples of the
    /// finest or filtered (the morph takes the coarser level's own samples)
    fn samples(&self, level: u32, x0: i64, z0: i64, w: u32, h: u32, heights: &mut [f32], weights: &mut [[u8; 4]]);

    /// (GAME2, the terrain wave; TerrainDesc::tints) The land's own colour of the same samples, asked right after `samples`: what the
    /// layers' colours are multiplied by, per channel in 128ths (128: as they are, 0: black, 255: nearly twice as light; linear light);
    /// the fourth byte is kept for later.  Without it every sample has 128
    fn tints(&self, level: u32, x0: i64, z0: i64, w: u32, h: u32, tints: &mut [[u8; 4]]) {
        let _ = (level, x0, z0, w, h);
        tints.fill([128; 4]);
    }
}

/// what an update pulled and wrote
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct TerrainUpdate {
    /// rectangles asked for
    pub rects: u32,
    /// samples asked for
    pub samples: u64,
    /// bytes written to the textures
    pub bytes: u64,
}

/// (tests, tools) a terrain as the last update and prepare left it
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TerrainInfo {
    /// cells a side of a window, texels a side of the textures
    pub window: u32,
    pub texture: u32,
    /// the morph: from start cells from the camera (Chebyshev) over width cells to 1
    pub morph_start: f64,
    pub morph_width: f64,
    /// per level the window's first sample (x, z) on its level; empty before the first update
    pub starts: Vec<[i64; 2]>,
    /// per view (the camera, cascade 0 ..) the patches and triangles the last prepare drew
    pub patches: [u32; VIEWS],
    pub triangles: [u64; VIEWS],
    /// bytes of the textures and buffers on the GPU
    pub gpu_bytes: u64,
}

/// a level on the CPU: its window, the samples in its texture, their copy, the boxes' heights, what to pull again
struct Level {
    start: Option<[i64; 2]>,
    /// [x0, z0, x1, z1) of the samples the texture holds
    valid: Option<[i64; 4]>,
    heights: Vec<f32>,
    weights: Vec<[u8; 4]>,
    /// per cell of CELL x CELL samples (wrapping like the texture): the cell it holds (x, z), its least and greatest height
    cells: Vec<(i64, i64, f32, f32)>,
    stale: Vec<[i64; 4]>,
}

/// the GPU's part of a scene's terrain
struct Gpu {
    heights: Texture,
    weights: Texture,
    heights_view: TextureView,
    weights_view: TextureView,
    /// (one texel of 128 a level without TerrainDesc::tints)
    tints: Texture,
    tints_view: TextureView,
    indices: Buffer,
    ubo: Buffer,
    patches: Buffer,
    stage: Vec<Buffer>,
    /// per view: group 0 of the terrain's pipelines (the view's uniform block), and what it was made with
    groups: Vec<BindGroup>,
    far: Option<BindGroup>,
    seen: Option<(u32, u32, usize, bool)>,
}

/// a scene's terrain
pub(crate) struct Terrain {
    pub desc: TerrainDesc,
    levels: Vec<Level>,
    gpu: Gpu,
    /// per kind of piece: first index and indices in the index buffer
    meshes: [(u32, u32); KINDS],
    /// per view and kind: first patch and patches of the last prepare; whether it draws
    pub draws: [[(u32, u32); KINDS]; VIEWS_ALL],
    pub drawn: bool,
    patches_info: [u32; VIEWS],
    triangles: [u64; VIEWS],
    /// (GAME2 wave 2b) how its scene is drawn this frame (look.rs): look.wgsl's pipeline of that variant in the camera's pass
    pub look: Option<crate::look::Variant>,
    /// (GAME2, the region) where it is not drawn
    pub holes: Vec<TerrainHole>,
    /// the least and the greatest height its windows ever held (the first above the second: none yet)
    pub held: (f32, f32),
    /// (GAME2, the region) the map that lies on it (one of nothing: none)
    pub map: crate::ground_map::Boxed,
    /// (GAME2, the region) what was pressed into it
    pub tracks: Box<crate::tracks::Tracks>,
}

/// the cells (w, h) of a kind of piece of block m and window s
fn dims(kind: usize, m: i64, s: i64) -> (i64, i64) {
    match kind {
        BLOCK => (m, m),
        VFIX => (2, m),
        HFIX => (m, 2),
        VTRIM => (1, 2 * m + 2),
        HTRIM => (2 * m + 1, 1),
        CENTER => (2, 2),
        _ => (s, s),
    }
}

/// the indices of the pieces of block m (16-bit vertices of each piece's own grid; the seam's of the window's grid)
fn meshes(m: i64) -> (Vec<u16>, [(u32, u32); KINDS]) {
    let s = 4 * m + 2;
    let mut idx: Vec<u16> = Vec::new();
    let mut at = [(0u32, 0u32); KINDS];
    for (kind, a) in at.iter_mut().enumerate() {
        let first = idx.len() as u32;
        if kind == SEAM {
            let row = s + 1;
            let v = |x: i64, z: i64| (z * row + x) as u16;
            for t in 0..s / 2 {
                let i = 2 * t;
                for side in [[v(i, 0), v(i + 1, 0), v(i + 2, 0)], [v(s, i), v(s, i + 1), v(s, i + 2)], [v(i, s), v(i + 1, s), v(i + 2, s)], [v(0, i), v(0, i + 1), v(0, i + 2)]] {
                    idx.extend_from_slice(&[side[0], side[1], side[2], side[0], side[2], side[1]]);
                }
            }
        } else {
            let (w, h) = dims(kind, m, s);
            let row = w + 1;
            for j in 0..h {
                for i in 0..w {
                    let a = j * row + i;
                    let (b, c, d) = (a + 1, a + row, a + row + 1);
                    idx.extend_from_slice(&[a as u16, d as u16, b as u16, a as u16, c as u16, d as u16]);
                }
            }
        }
        *a = (first, idx.len() as u32 - first);
    }
    (idx, at)
}

/// the pieces of level k's window starting at e (cells), as (kind, first cell x, z): all of them on the finest level,
/// on a coarser one the outer ones and the trim around `hole` (the finer window's start in this level's cells), the seam
/// but on the last level
fn pieces(e: [i64; 2], m: i64, hole: Option<[i64; 2]>, seam: bool, out: &mut Vec<(usize, i64, i64)>) {
    let cuts = [0, m, 2 * m, 2 * m + 2, 3 * m + 2];
    let size = |i: usize| if i == 2 { 2 } else { m };
    for (jz, &z0) in cuts.iter().enumerate() {
        for (ix, &x0) in cuts.iter().enumerate() {
            if hole.is_some() && (1..=3).contains(&ix) && (1..=3).contains(&jz) {
                continue;
            }
            let kind = match (size(ix), size(jz)) {
                (2, 2) => CENTER,
                (2, _) => VFIX,
                (_, 2) => HFIX,
                _ => BLOCK,
            };
            out.push((kind, e[0] + x0, e[1] + z0));
        }
    }
    if let Some(h) = hole {
        let (a, b) = (h[0] - e[0] - m, h[1] - e[1] - m);
        let xt = if a == 1 { m } else { 3 * m + 1 };
        let zt = if b == 1 { m } else { 3 * m + 1 };
        let xh = if a == 1 { m + 1 } else { m };
        out.push((VTRIM, e[0] + xt, e[1] + m));
        out.push((HTRIM, e[0] + xh, e[1] + zt));
    }
    if seam {
        out.push((SEAM, e[0], e[1]));
    }
}

/// floor(a / b) for b > 0
fn div_floor(a: i64, b: i64) -> i64 {
    let q = a / b;
    if (a % b != 0) && (a < 0) { q - 1 } else { q }
}

/// the windows' starts for a camera at (x, z) relative to the terrain's origin, in cells of each level: level 0's puts the
/// camera within [2M, 2M + 2) of its start (one cell of its middle), level k + 1's is the even start at or before the finer
/// one's halved minus M, so the finer window is its hole one cell off its middle at most
pub(crate) fn window_starts(d: &TerrainDesc, cam: [f64; 2]) -> Vec<[i64; 2]> {
    let m = d.block as i64;
    let mut out = Vec::with_capacity(d.levels as usize);
    let first = |c: f64| 2 * math::floor((c / d.spacing - 2.0 * m as f64) * 0.5) as i64;
    let mut e = [first(cam[0]), first(cam[1])];
    for _ in 0..d.levels {
        out.push(e);
        e = [2 * div_floor(e[0] / 2 - m, 2), 2 * div_floor(e[1] / 2 - m, 2)];
    }
    out
}

/// what is in `a` [x0, z0, x1, z1) and not in `b`: up to four rectangles
fn minus(a: [i64; 4], b: [i64; 4]) -> Vec<[i64; 4]> {
    let i = [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])];
    if i[0] >= i[2] || i[1] >= i[3] {
        return vec![a];
    }
    let mut out = Vec::new();
    if a[0] < i[0] {
        out.push([a[0], a[1], i[0], a[3]]);
    }
    if i[2] < a[2] {
        out.push([i[2], a[1], a[2], a[3]]);
    }
    if a[1] < i[1] {
        out.push([i[0], a[1], i[2], i[1]]);
    }
    if i[3] < a[3] {
        out.push([i[0], i[3], i[2], a[3]]);
    }
    out
}

fn intersect(a: [i64; 4], b: [i64; 4]) -> Option<[i64; 4]> {
    let i = [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])];
    (i[0] < i[2] && i[1] < i[3]).then_some(i)
}

impl Terrain {
    pub(crate) fn new(dev: &Device, desc: &TerrainDesc, frames: usize) -> Result<Terrain> {
        desc.check()?;
        let n = desc.levels as usize;
        let t = desc.texture_size();
        let tt = (t * t) as usize;
        let c = (t as usize / CELL as usize).max(1);
        let levels = (0..n)
            .map(|_| Level { start: None, valid: None, heights: vec![0.0; tt], weights: vec![[0; 4]; tt], cells: vec![(i64::MIN, i64::MIN, 0.0, 0.0); c * c], stale: Vec::new() })
            .collect();
        let tex = |format| dev.create_texture(&TextureDesc { width: t, height: t, depth: 1, layers: n as u32, mips: 1, format, usage: TextureUsage::SAMPLED | TextureUsage::COPY_DST | TextureUsage::COPY_SRC, cube: false });
        let (heights, weights) = (tex(Format::R32Float)?, tex(Format::Rgba8Unorm)?);
        // defined from the start (Undefined -> Sampled), so that every later write goes from Sampled to Sampled
        let zeros = vec![0u8; tt * 4 * n];
        for tx in [&heights, &weights] {
            dev.queue().write_texture(&TextureRegion::mip(tx, 0), &zeros, DataLayout::default(), Layout::Undefined, Layout::Sampled)?;
        }
        let ts = if desc.tints { t } else { 1 };
        let tints = dev.create_texture(&TextureDesc { width: ts, height: ts, depth: 1, layers: n as u32, mips: 1, format: Format::Rgba8Unorm, usage: TextureUsage::SAMPLED | TextureUsage::COPY_DST | TextureUsage::COPY_SRC, cube: false })?;
        dev.queue().write_texture(&TextureRegion::mip(&tints, 0), &vec![128u8; (ts * ts) as usize * 4 * n], DataLayout::default(), Layout::Undefined, Layout::Sampled)?;
        let view = |tx: &Texture| tx.create_view(&ViewDesc { dim: ViewDim::D2Array, base_mip: 0, mips: 1, base_layer: 0, layers: 0 });
        let (heights_view, weights_view, tints_view) = (view(&heights)?, view(&weights)?, view(&tints)?);
        let (mut idx, meshes) = meshes(desc.block as i64);
        if idx.len() % 2 == 1 {
            idx.push(0);
        }
        let indices = dev.create_buffer(&BufferDesc { size: idx.len() as u64 * 2, usage: BufferUsage::INDEX, memory: MemoryKind::Device })?;
        dev.queue().write_buffer(&indices, 0, &idx)?;
        let ubo = dev.create_buffer(&BufferDesc { size: UBO_BYTES, usage: BufferUsage::UNIFORM, memory: MemoryKind::Device })?;
        let cap = Terrain::patch_cap(desc);
        let patches = dev.create_buffer(&BufferDesc { size: cap * PATCH_BYTES, usage: BufferUsage::STORAGE, memory: MemoryKind::Device })?;
        let mut stage = Vec::with_capacity(frames);
        for _ in 0..frames {
            stage.push(dev.create_buffer(&BufferDesc { size: UBO_BYTES + cap * PATCH_BYTES, usage: BufferUsage::NONE, memory: MemoryKind::Upload })?);
        }
        Ok(Terrain {
            desc: *desc,
            levels,
            gpu: Gpu { heights, weights, heights_view, weights_view, tints, tints_view, indices, ubo, patches, stage, groups: Vec::new(), far: None, seen: None },
            meshes,
            draws: [[(0, 0); KINDS]; VIEWS_ALL],
            drawn: false,
            patches_info: [0; VIEWS],
            triangles: [0; VIEWS],
            look: None,
            holes: Vec::new(),
            held: (f32::INFINITY, f32::NEG_INFINITY),
            map: Box::new(crate::ground_map::Map::new(dev, None, false, frames)?),
            tracks: Box::new(crate::tracks::Tracks::new(dev, None, frames)?),
        })
    }

    /// the most patches of all views together
    fn patch_cap(d: &TerrainDesc) -> u64 {
        (26 + 19 * (d.levels as u64 - 1)) * VIEWS_ALL as u64
    }

    pub(crate) fn textures(&self) -> (&Texture, &Texture) {
        (&self.gpu.heights, &self.gpu.weights)
    }

    pub(crate) fn info(&self) -> TerrainInfo {
        let d = &self.desc;
        let m = d.block as f64;
        let w = d.morph_width() as f64;
        let t = d.texture_size() as u64;
        let (idx, _) = meshes(d.block as i64);
        TerrainInfo {
            window: d.window(),
            texture: d.texture_size(),
            morph_start: 2.0 * m - w,
            morph_width: w - 1.0,
            starts: self.levels.iter().filter_map(|l| l.start).collect(),
            patches: self.patches_info,
            triangles: self.triangles,
            gpu_bytes: t * t * if d.tints { 12 } else { 8 } * d.levels as u64 + idx.len() as u64 * 2 + UBO_BYTES + Terrain::patch_cap(d) * PATCH_BYTES,
        }
    }

    /// a region of the world (x, z) changed: every level pulls the samples around it again with the next update
    pub(crate) fn invalidate(&mut self, min: [f64; 2], max: [f64; 2]) {
        let d = self.desc;
        for (k, l) in self.levels.iter_mut().enumerate() {
            let s = d.spacing * (1u64 << k) as f64;
            let lo = |v: f64, o: f64| math::floor((v - o) / s) as i64 - 1;
            let hi = |v: f64, o: f64| math::floor((v - o) / s) as i64 + 3;
            l.stale.push([lo(min[0], d.origin[0]), lo(min[1], d.origin[2]), hi(max[0], d.origin[0]), hi(max[1], d.origin[2])]);
        }
    }

    /// the windows follow the camera (x, z): what came into a window, and what was invalidated in it, is pulled from the
    /// source and written
    pub(crate) fn update(&mut self, dev: &Device, cam: V3, src: &dyn TerrainSource) -> Result<TerrainUpdate> {
        let d = self.desc;
        let starts = window_starts(&d, [cam[0] - d.origin[0], cam[2] - d.origin[2]]);
        // (a vertex's place is (x 2^k - anchor) in i32 and its level's cells are i32 in the uniform block: the finest level's
        // cells within 2^30 leave room for a window of every level)
        let limit = 1i64 << 30;
        if starts[0].iter().any(|v| v.abs() > limit) {
            return Err(GpuError::Unsupported("Scene::update_terrain: the camera is too far from the terrain's origin"));
        }
        let s = d.window() as i64;
        let mut up = TerrainUpdate::default();
        for k in 0..self.levels.len() {
            let e = starts[k];
            let need = [e[0] - 1, e[1] - 1, e[0] + s + 2, e[1] + s + 2];
            let l = &mut self.levels[k];
            let mut rects = match l.valid {
                Some(v) => minus(need, v),
                None => vec![need],
            };
            for st in core::mem::take(&mut l.stale) {
                if let Some(r) = intersect(st, need) {
                    rects.push(r);
                }
            }
            l.valid = Some(need);
            l.start = Some(e);
            for r in rects {
                self.pull(dev, k, r, src, &mut up)?;
            }
        }
        Ok(up)
    }

    /// the samples of rectangle r of level k from the source into the copy and the textures
    fn pull(&mut self, dev: &Device, k: usize, r: [i64; 4], src: &dyn TerrainSource, up: &mut TerrainUpdate) -> Result<()> {
        let (w, h) = ((r[2] - r[0]) as usize, (r[3] - r[1]) as usize);
        let mut hs = vec![0f32; w * h];
        let mut ws = vec![[0u8; 4]; w * h];
        src.samples(k as u32, r[0], r[1], w as u32, h as u32, &mut hs, &mut ws);
        let mut cs = if self.desc.tints { vec![[128u8; 4]; w * h] } else { Vec::new() };
        if self.desc.tints {
            src.tints(k as u32, r[0], r[1], w as u32, h as u32, &mut cs);
        }
        up.rects += 1;
        up.samples += (w * h) as u64;
        let t = self.desc.texture_size() as i64;
        let mask = t - 1;
        let l = &mut self.levels[k];
        for j in 0..h {
            for i in 0..w {
                let at = (((r[1] + j as i64) & mask) * t + ((r[0] + i as i64) & mask)) as usize;
                let y = if hs[j * w + i].is_finite() { hs[j * w + i] } else { 0.0 };
                self.held = (self.held.0.min(y), self.held.1.max(y));
                l.heights[at] = y;
                l.weights[at] = ws[j * w + i];
            }
        }
        // the boxes' cells it touches are computed again when asked for
        let c = t / CELL;
        for cz in div_floor(r[1], CELL)..=div_floor(r[3] - 1, CELL) {
            for cx in div_floor(r[0], CELL)..=div_floor(r[2] - 1, CELL) {
                l.cells[((cz & (c - 1)) * c + (cx & (c - 1))) as usize].0 = i64::MIN;
            }
        }
        // into the textures, in up to four rectangles where it wraps
        let mut x = r[0];
        while x < r[2] {
            let tx = x & mask;
            let xe = r[2].min(x + (t - tx));
            let mut z = r[1];
            while z < r[3] {
                let tz = z & mask;
                let ze = r[3].min(z + (t - tz));
                let (rw, rh) = ((xe - x) as usize, (ze - z) as usize);
                let mut hb: Vec<f32> = Vec::with_capacity(rw * rh);
                let mut wb: Vec<u8> = Vec::with_capacity(rw * rh * 4);
                for j in 0..rh {
                    let at = ((tz + j as i64) * t + tx) as usize;
                    hb.extend_from_slice(&l.heights[at..at + rw]);
                    for v in &l.weights[at..at + rw] {
                        wb.extend_from_slice(v);
                    }
                }
                let region = |tex| TextureRegion { texture: tex, mip: 0, origin: [tx as u32, tz as u32, 0], size: [rw as u32, rh as u32, 1], base_layer: k as u32, layers: 1 };
                dev.queue().write_texture(&region(&self.gpu.heights), bytes_of(&hb), DataLayout::default(), Layout::Sampled, Layout::Sampled)?;
                dev.queue().write_texture(&region(&self.gpu.weights), &wb, DataLayout::default(), Layout::Sampled, Layout::Sampled)?;
                up.bytes += (rw * rh * 8) as u64;
                // (no copy on the CPU: nothing asks for them again)
                if self.desc.tints {
                    let mut cb: Vec<u8> = Vec::with_capacity(rw * rh * 4);
                    for j in 0..rh as i64 {
                        let at = ((z + j - r[1]) * w as i64 + (x - r[0])) as usize;
                        for v in &cs[at..at + rw] {
                            cb.extend_from_slice(v);
                        }
                    }
                    dev.queue().write_texture(&region(&self.gpu.tints), &cb, DataLayout::default(), Layout::Sampled, Layout::Sampled)?;
                    up.bytes += (rw * rh * 4) as u64;
                }
                z = ze;
            }
            x = xe;
        }
        Ok(())
    }

    /// the least and greatest height of level k's samples x0 ..= x1, z0 ..= z1 (as far as its texture holds them), by the
    /// cells around them (larger than asked: a box from it holds the surface)
    fn range(&mut self, k: usize, x0: i64, z0: i64, x1: i64, z1: i64) -> Option<(f32, f32)> {
        let t = self.desc.texture_size() as i64;
        let (mask, c) = (t - 1, t / CELL);
        let l = &mut self.levels[k];
        let v = l.valid?;
        let mut out: Option<(f32, f32)> = None;
        for cz in div_floor(z0, CELL)..=div_floor(z1, CELL) {
            for cx in div_floor(x0, CELL)..=div_floor(x1, CELL) {
                let at = ((cz & (c - 1)) * c + (cx & (c - 1))) as usize;
                let e = l.cells[at];
                let mm = if e.0 == cx && e.1 == cz {
                    Some((e.2, e.3))
                } else {
                    // over the cell's samples the texture holds
                    let r = intersect([cx * CELL, cz * CELL, cx * CELL + CELL, cz * CELL + CELL], v);
                    let mut got: Option<(f32, f32)> = None;
                    if let Some(r) = r {
                        for z in r[1]..r[3] {
                            for x in r[0]..r[2] {
                                let hgt = l.heights[((z & mask) * t + (x & mask)) as usize];
                                got = Some(got.map_or((hgt, hgt), |(a, b)| (a.min(hgt), b.max(hgt))));
                            }
                        }
                        if let Some(g) = got {
                            if r == [cx * CELL, cz * CELL, cx * CELL + CELL, cz * CELL + CELL] {
                                l.cells[at] = (cx, cz, g.0, g.1);
                            }
                        }
                    }
                    got
                };
                if let Some((a, b)) = mm {
                    out = Some(out.map_or((a, b), |(p, q)| (p.min(a), q.max(b))));
                }
            }
        }
        out
    }

    /// (GAME2 engine wave 1) the textures' views and the uniform block, for the plants
    pub(crate) fn parts(&self) -> (&TextureView, &TextureView, &TextureView, &Buffer) {
        (&self.gpu.heights_view, &self.gpu.weights_view, &self.gpu.tints_view, &self.gpu.ubo)
    }

    /// (GAME2, the region) another map: the groups name its textures
    pub(crate) fn set_map(&mut self, m: crate::ground_map::Map) {
        *self.map = m;
        self.gpu.seen = None;
    }

    /// (GAME2, the region) other tracks
    pub(crate) fn set_tracks(&mut self, t: crate::tracks::Tracks) {
        *self.tracks = t;
        self.gpu.seen = None;
    }

    /// (GAME2, the region) it is drawn by look_ground.wgsl: with a map on it, or holes in it
    pub(crate) fn grounded(&self) -> bool {
        self.map.on || !self.holes.is_empty()
    }

    /// (GAME2 engine wave 1) the least and the greatest height about the rectangle min ..= max (x, z from the terrain's origin),
    /// by a level that has some ten samples along it and the next coarser one (the morph lies between the two); None beyond the
    /// windows
    pub(crate) fn heights_over(&mut self, min: [f64; 2], max: [f64; 2]) -> Option<(f32, f32)> {
        let s = self.desc.window() as i64;
        let long = (max[0] - min[0]).max(max[1] - min[1]);
        let n = self.levels.len();
        let mut out: Option<(f32, f32)> = None;
        for k in 0..n {
            let sk = self.desc.spacing * (1u64 << k) as f64;
            if long > 16.0 * sk && k + 1 < n {
                continue;
            }
            let Some(e) = self.levels[k].start else { continue };
            let f = |v: f64| math::floor(v / sk) as i64;
            let (x0, z0, x1, z1) = (f(min[0]), f(min[1]), f(max[0]) + 1, f(max[1]) + 1);
            if x1 < e[0] || z1 < e[1] || x0 > e[0] + s || z0 > e[1] + s {
                continue;
            }
            let inside = x0 >= e[0] && z0 >= e[1] && x1 <= e[0] + s && z1 <= e[1] + s;
            if let Some((a, b)) = self.range(k, x0.max(e[0]), z0.max(e[1]), x1.min(e[0] + s), z1.min(e[1] + s)) {
                out = Some(out.map_or((a, b), |(p, q)| (p.min(a), q.max(b))));
            }
            // (a level that holds all of it, and the one after it)
            if inside && k > 0 && out.is_some() || inside && k + 1 == n {
                break;
            }
        }
        out
    }

    /// group 0 of the terrain's pipelines per view (the camera's uniform block, then each cascade's), made again when the
    /// renderer's materials, the scene's point lights or its cascades are in other buffers
    pub(crate) fn groups(&mut self, r: &Renderer, ubos: &[&Buffer], far: Option<&Buffer>, lights: &Buffer, punctual: &Buffer, punctual_cap: u32) -> Result<()> {
        let seen = (r.bindings_gen, punctual_cap, ubos.len(), far.is_some());
        if self.gpu.seen == Some(seen) {
            return Ok(());
        }
        let Some(p) = &r.terrain else { return Err(GpuError::Invalid("terrain: no pipelines")) };
        let make = |u: &Buffer| {
            r.dev.create_bind_group(&BindGroupDesc {
                layout: &p.layout,
                entries: &[e(0, u), e(2, lights), e(3, &r.material_buf), e(6, punctual), BindEntry { binding: 11, resource: Resource::Texture(&self.gpu.heights_view) },
                           BindEntry { binding: 12, resource: Resource::Texture(&self.gpu.weights_view) }, e(13, &self.gpu.ubo), e(14, &self.gpu.patches),
                           BindEntry { binding: 15, resource: Resource::Texture(&self.gpu.tints_view) }, crate::scene::look_entry(lights), BindEntry { binding: 24, resource: Resource::Texture(&self.map.color_view) },
                           BindEntry { binding: 25, resource: Resource::Texture(&self.map.shape_view) }, e(26, self.map.what()),
                           BindEntry { binding: 27, resource: Resource::Texture(&self.tracks.view) }, BindEntry { binding: 28, resource: Resource::Sampler(&self.tracks.smp) }],
            })
        };
        let mut groups = Vec::with_capacity(ubos.len());
        for u in ubos {
            groups.push(make(u)?);
        }
        let far = far.map(make).transpose()?;
        self.gpu.groups = groups;
        self.gpu.far = far;
        self.gpu.seen = Some(seen);
        Ok(())
    }

    /// this frame's uniform block and every view's patches (frustum against each patch's box) into the slot's upload
    /// buffer.  planes: per view (the camera, the cascades) its inside half-spaces n.p + d >= 0 relative to origin; far: the
    /// far shadows' view from above, in a frame that draws it; pixel: how wide a pixel of the camera's picture is at a
    /// distance of one
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare(&mut self, r: &Renderer, frame: usize, cam: V3, origin: V3, pixel: f64, planes: &[[[f32; 4]; 6]], far: Option<&[[f32; 4]; 6]>) -> Result<()> {
        let d = self.desc;
        self.drawn = false;
        self.draws = [[(0, 0); KINDS]; VIEWS_ALL];
        self.patches_info = [0; VIEWS];
        self.triangles = [0; VIEWS];
        let Some(e0) = self.levels[0].start else { return Ok(()) };
        // the layers: material slot, 1 / scale, the uv's offset (the origin's place in the texture's repeat); a missing layer
        // is the first
        let mut layers = [[0u32; 4]; TERRAIN_LAYERS];
        let first = d.layers[0].ok_or(GpuError::Invalid("TerrainDesc: the first layer"))?;
        for (k, l) in d.layers.iter().enumerate() {
            let l = l.unwrap_or(first);
            if !r.has_material(l.material) {
                return Err(GpuError::Invalid("Scene::prepare: a terrain's layer names a material the renderer does not have"));
            }
            let s = l.scale as f64;
            let fr = |v: f64| (v / s - math::floor(v / s)) as f32;
            layers[k] = [slot(l.material.0) as u32, ((1.0 / s) as f32).to_bits(), fr(origin[0]).to_bits(), fr(origin[2]).to_bits()];
        }
        let n = self.levels.len();
        let m = d.block as i64;
        let s = d.window() as i64;
        let t = d.texture_size() as i32;
        let w = d.morph_width() as f64;
        let mut words = [0u32; (UBO_BYTES / 4) as usize];
        let f = |v: f64| (v as f32).to_bits();
        let base = [d.origin[0] + e0[0] as f64 * d.spacing - origin[0], d.origin[1] - origin[1], d.origin[2] + e0[1] as f64 * d.spacing - origin[2]];
        words[..4].copy_from_slice(&[f(base[0]), f(base[1]), f(base[2]), f(d.spacing)]);
        words[4..8].copy_from_slice(&[e0[0] as i32 as u32, e0[1] as i32 as u32, (t - 1) as u32, n as u32]);
        words[8..12].copy_from_slice(&[f(2.0 * m as f64 - w), f(1.0 / (w - 1.0)), f(s as f64), d.sharpness.to_bits()]);
        for (k, l) in layers.iter().enumerate() {
            words[12 + 4 * k..16 + 4 * k].copy_from_slice(l);
        }
        let mut starts = Vec::with_capacity(n);
        for (k, l) in self.levels.iter().enumerate() {
            let Some(e) = l.start else { return Ok(()) };
            let sk = d.spacing * (1u64 << k) as f64;
            let c = [(cam[0] - d.origin[0]) / sk - e[0] as f64, (cam[2] - d.origin[2]) / sk - e[1] as f64];
            words[28 + 4 * k..32 + 4 * k].copy_from_slice(&[e[0] as i32 as u32, e[1] as i32 as u32, f(c[0]), f(c[1])]);
            starts.push(e);
        }
        let at = 28 + 4 * TERRAIN_LEVELS_MAX;
        words[at] = self.holes.len() as u32;
        for (k, h) in self.holes.iter().enumerate() {
            words[at + 4 + 12 * k..at + 16 + 12 * k].copy_from_slice(&h.words(origin));
        }
        let mean = core::array::from_fn(|k| r.mean_color(d.layers[k].unwrap_or(first).material));
        let at = words.len() - crate::ground_map::MAP_WORDS - crate::tracks::TRACK_WORDS;
        words[at..at + crate::ground_map::MAP_WORDS].copy_from_slice(&self.map.words(r, origin, pixel, mean));
        words[at + crate::ground_map::MAP_WORDS..].copy_from_slice(&self.tracks.words(origin));
        // the pieces of every level with their boxes (relative to origin)
        let mut all: Vec<(usize, [i32; 4], [f64; 6])> = Vec::new();
        let mut list = Vec::new();
        for k in 0..n {
            list.clear();
            let hole = (k > 0).then(|| [starts[k - 1][0] / 2, starts[k - 1][1] / 2]);
            pieces(starts[k], m, hole, k + 1 < n, &mut list);
            let sk = d.spacing * (1u64 << k) as f64;
            for &(kind, x0, z0) in &list {
                let (pw, ph) = dims(kind, m, s);
                let mut range = self.range(k, x0, z0, x0 + pw, z0 + ph);
                if k + 1 < n {
                    if let Some((a, b)) = self.range(k + 1, div_floor(x0, 2), div_floor(z0, 2), div_floor(x0 + pw, 2) + 1, div_floor(z0 + ph, 2) + 1) {
                        range = Some(range.map_or((a, b), |(p, q)| (p.min(a), q.max(b))));
                    }
                }
                let (lo, hi) = range.unwrap_or((0.0, 0.0));
                let bx = [d.origin[0] + x0 as f64 * sk - origin[0], d.origin[1] + lo as f64 - origin[1], d.origin[2] + z0 as f64 * sk - origin[2],
                          d.origin[0] + (x0 + pw) as f64 * sk - origin[0], d.origin[1] + hi as f64 - origin[1], d.origin[2] + (z0 + ph) as f64 * sk - origin[2]];
                let row = if kind == SEAM { s + 1 } else { pw + 1 };
                all.push((kind, [x0 as i32, z0 as i32, k as i32, row as i32], bx));
            }
        }
        // per view and kind the patches in its frustum, in the order of the levels (near first)
        let mut out: Vec<[i32; 4]> = Vec::new();
        for (v, pl) in planes.iter().enumerate().take(VIEWS).chain(far.map(|p| (FAR_VIEW, p))) {
            for kind in 0..KINDS {
                let first = out.len() as u32;
                for (kd, p, bx) in &all {
                    if *kd == kind && in_planes(pl, bx) {
                        out.push(*p);
                    }
                }
                let count = out.len() as u32 - first;
                self.draws[v][kind] = (first, count);
                if v < VIEWS {
                    self.patches_info[v] += count;
                    self.triangles[v] += count as u64 * (self.meshes[kind].1 / 3) as u64;
                }
            }
        }
        let stage = &self.gpu.stage[frame];
        stage.write(0, &words)?;
        if !out.is_empty() {
            stage.write(UBO_BYTES, &out)?;
        }
        self.drawn = true;
        Ok(())
    }

    /// (Renderer::record, before the barrier after the copies) the uniform block and the patches of this frame
    pub(crate) fn copies<'a>(&'a self, e: &mut CommandEncoder<'a>, slot: usize) {
        self.map.copies(e, slot);
        self.tracks.copies(e, slot);
        if !self.drawn {
            return;
        }
        let n: u64 = self.draws.iter().map(|v| v.iter().map(|k| k.1 as u64).sum::<u64>()).sum();
        e.copy_buffer(&self.gpu.stage[slot], 0, &self.gpu.ubo, 0, UBO_BYTES);
        if n > 0 {
            e.copy_buffer(&self.gpu.stage[slot], UBO_BYTES, &self.gpu.patches, 0, n * PATCH_BYTES);
        }
    }

    /// one view's patches into the running pass (view 0: the camera, 1 + k: cascade k, FAR_VIEW), one instanced draw per kind
    pub(crate) fn draw<'a>(&'a self, e: &mut CommandEncoder<'a>, r: &'a Renderer, view: usize, depth: bool) {
        let group = if view == FAR_VIEW { self.gpu.far.as_ref() } else { self.gpu.groups.get(view) };
        let (true, Some(p), Some(g)) = (self.drawn, &r.terrain, group) else { return };
        if self.draws[view].iter().all(|k| k.1 == 0) {
            return;
        }
        if depth {
            e.set_render_pipeline(&p.depth);
            e.set_bind_group(0, g);
        } else {
            // (GAME2 wave 2b) look.wgsl's for a scene with the picture of style 1
            let main = self.look.and_then(|v| r.look.pipes(v)).and_then(|l| if self.grounded() { l.terrain_ground.as_ref() } else { l.terrain.as_ref() }).unwrap_or(&p.main);
            e.set_render_pipeline(main);
            e.set_bind_group(0, g);
            e.set_bind_group(1, &r.textures.group);
            e.set_bind_group(2, &r.shadow.group);
        }
        self.patches(e, view);
    }
}

impl Terrain {
    /// (GAME2, the region) the camera's depth alone, where its light comes later (hdr.rs `late`)
    pub(crate) fn draw_first<'a>(&'a self, e: &mut CommandEncoder<'a>, r: &'a Renderer) {
        let (true, Some(p), Some(g)) = (self.drawn, &r.terrain, self.gpu.groups.first()) else { return };
        e.set_render_pipeline(&p.first);
        e.set_bind_group(0, g);
        self.patches(e, 0);
    }

    fn patches<'a>(&'a self, e: &mut CommandEncoder<'a>, view: usize) {
        e.set_index_buffer(&self.gpu.indices, 0, IndexFormat::U16);
        for (kind, &(first, count)) in self.draws[view].iter().enumerate() {
            if count > 0 {
                let (fi, ni) = self.meshes[kind];
                e.push_constants(0, &[first]);
                e.draw_indexed(ni, count, fi, 0, 0);
            }
        }
    }
}

/// a binding of a whole buffer
fn e(binding: u32, buffer: &Buffer) -> BindEntry<'_> {
    BindEntry { binding, resource: Resource::Buffer { buffer, offset: 0, size: 0 } }
}

/// a box (min xyz, max xyz) is not wholly outside one of the planes
fn in_planes(planes: &[[f32; 4]; 6], b: &[f64; 6]) -> bool {
    // (a little larger: what the planes' and the heights' rounding to f32 cost)
    let pad = 0.05 + 1e-6 * b.iter().fold(0.0f64, |a, v| a.max(v.abs()));
    for p in planes {
        let n = [p[0] as f64, p[1] as f64, p[2] as f64];
        let x = if n[0] >= 0.0 { b[3] + pad } else { b[0] - pad };
        let y = if n[1] >= 0.0 { b[4] + pad } else { b[1] - pad };
        let z = if n[2] >= 0.0 { b[5] + pad } else { b[2] - pad };
        if n[0] * x + n[1] * y + n[2] * z + (p[3] as f64) < 0.0 {
            return false;
        }
    }
    true
}

/// the renderer's pipelines of terrains (made with the first terrain a scene of it prepares)
pub(crate) struct Pipelines {
    pub layout: BindGroupLayout,
    pub main: RenderPipeline,
    pub depth: RenderPipeline,
    /// the camera's depth alone, the faces `main` draws
    pub first: RenderPipeline,
}

impl Pipelines {
    pub(crate) fn new(r: &Renderer) -> Result<Box<Pipelines>> {
        let dev = &r.dev;
        let b = |binding, kind, stages| Binding { binding, kind, stages };
        let (v, f) = (Stages::VERTEX, Stages::FRAGMENT);
        let layout = dev.create_bind_group_layout(&[
            b(0, BindingKind::UniformBuffer, v | f),
            b(2, BindingKind::UniformBuffer, f),
            b(3, BindingKind::StorageBufferRead, f),
            b(6, BindingKind::StorageBufferRead, f),
            b(11, BindingKind::Texture, v),
            b(12, BindingKind::Texture, v),
            b(13, BindingKind::UniformBuffer, v | f),
            b(14, BindingKind::StorageBufferRead, v),
            b(15, BindingKind::Texture, v),
            // (GAME2 wave 2b) look.wgsl's Look
            b(8, BindingKind::UniformBuffer, f),
            // (GAME2, the region) the map
            b(24, BindingKind::Texture, f),
            b(25, BindingKind::Texture, f),
            b(26, BindingKind::StorageBufferRead, f),
            // (GAME2, the region) the tracks
            b(27, BindingKind::Texture, f),
            b(28, BindingKind::Sampler, f),
        ])?;
        let (vs, fs, vd) = modules(dev)?;
        let main_pl = dev.create_pipeline_layout(&PipelineLayoutDesc { groups: &[&layout, &r.textures.layout, &r.shadow.layout], push_constants: 4 })?;
        let depth_pl = dev.create_pipeline_layout(&PipelineLayoutDesc { groups: &[&layout], push_constants: 4 })?;
        let encode: &[Constant] = if r.desc.encodes_srgb() { &[Constant { id: 0, value: 1.0 }] } else { &[] };
        let main = dev.create_render_pipeline(&RenderPipelineDesc {
            layout: &main_pl,
            vertex: ShaderStage::new(&vs, "vs_terrain"),
            fragment: Some(ShaderStage { module: &fs, entry: "fs_terrain", constants: encode }),
            buffers: &[],
            topology: Topology::Triangles,
            cull: Cull::Back,
            front_cw: false,
            targets: &[ColorTarget { format: r.desc.color, blend: None, write_mask: 0xF }],
            depth: Some(DepthState { format: Format::Depth32Float, write: true, compare: Compare::Greater }),
        })?;
        // (both sides cast, as every caster does)
        let alone = |cull: Cull| dev.create_render_pipeline(&RenderPipelineDesc {
            layout: &depth_pl,
            vertex: ShaderStage::new(&vd, "vs_terrain_depth"),
            fragment: None,
            buffers: &[],
            topology: Topology::Triangles,
            cull,
            front_cw: false,
            targets: &[],
            depth: Some(DepthState { format: Format::Depth32Float, write: true, compare: Compare::Greater }),
        });
        let (depth, first) = (alone(Cull::None)?, alone(Cull::Back)?);
        Ok(Box::new(Pipelines { layout, main, depth, first }))
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn modules(dev: &Device) -> Result<(ShaderModule, ShaderModule, ShaderModule)> {
    let m = |w: &[u32]| ShaderModule::from_spirv(dev, w);
    Ok((m(crate::VS_TERRAIN_SPV)?, m(crate::FS_TERRAIN_SPV)?, m(crate::VS_TERRAIN_DEPTH_SPV)?))
}

#[cfg(target_arch = "wasm32")]
fn modules(dev: &Device) -> Result<(ShaderModule, ShaderModule, ShaderModule)> {
    let m = ShaderModule::from_wgsl(dev, crate::TERRAIN_WGSL)?;
    Ok((m.clone(), m.clone(), m))
}

// plants -- (GAME2 engine wave 1) heather, grass and flowers as fields on the terrain (plants.wgsl; docs/RENDER3D.md "Pflanzen"):
// Scene::set_plants says what grows where, the GPU places it, frame by frame, out of a hash of each place.  The CPU only says
// which squares of the land the camera sees (a quadtree per kind, coarse squares far away: some hundred of them).
//
//   copies       the frame's block, its squares, the lists' numbers at zero
//   shadows      the squares around the camera in the view of the last cascade that takes plants, their lists, drawn into that
//                cascade and those before it (the coarsest level of each kind that has one)
//   place        after the first phase of the occlusion test: every place of the squares in view (cs_plants), what grows there,
//                against the view and this frame's pyramid, into a list per kind and level; the lists into their draws
//   draw         a pass of its own over the scene's images: an indirect draw per part of a level; with the anti-aliasing over
//                time it writes the motion too
//
// Where they are does not depend on the frame before.  The lists never overflow: a square has 64 places, and the CPU gives a
// list room for every place of the squares that can be at its distance.

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

use gpu::*;

use crate::look::Variant;
use crate::math::{self, V3};
use crate::terrain::Terrain;
use crate::{AlphaClass, DRAW_BYTES, MaterialId, MeshId, Renderer, Scene, slot};

/// the most kinds of a scene's plants, levels of a kind, meshes of a level
pub const PLANT_KINDS_MAX: usize = 32;
pub const PLANT_LEVELS_MAX: usize = 4;
pub const PLANT_PARTS_MAX: usize = 2;

/// plants.wgsl: per kind a solid and a fading list per level, and the shadows'
const LISTS_A_KIND: usize = 2 * PLANT_LEVELS_MAX + 1;
const LISTS: usize = PLANT_KINDS_MAX * LISTS_A_KIND;
const DRAWS: usize = LISTS * PLANT_PARTS_MAX;
const KIND_WORDS: usize = 52;
const HEAD_WORDS: usize = 56;
/// plants.wgsl PlantsU
const BLOCK_WORDS: usize = HEAD_WORDS + PLANT_KINDS_MAX * KIND_WORDS + 4 * LISTS + 8 * DRAWS;
const BLOCK_BYTES: u64 = BLOCK_WORDS as u64 * 4;
const CELL_WORDS: usize = 8;
const CELL_BYTES: u64 = CELL_WORDS as u64 * 4;
const PLANT_BYTES: u64 = 64;
/// corners of a bed's outline at the most
pub const PLANT_BED_CORNERS_MAX: usize = 16;
/// places a side of a square
const SIDE: f64 = 8.0;
/// the highest rank of a place (a lattice 2^10 times as wide as the finest)
const RANK_MAX: u32 = 10;
/// the cascades plants cast into
const CASCADES: usize = 2;
/// the gusts' pattern repeats after this (m): plants.wgsl plant_wind's two lattices of 256
const GUSTS: f64 = 1024.0;
/// the flutter (rad/s)
const FLUTTER: f64 = 5.5;

/// the meshes of a level of a kind (at most [`PLANT_PARTS_MAX`]), each with its material, and where it ends
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PlantLevel {
    pub parts: Vec<(MeshId, MaterialId)>,
    /// metres from the eye up to which the level is drawn (the last level's is not used: the kind's reach ends it)
    pub until: f32,
}

impl PlantLevel {
    pub fn new(parts: &[(MeshId, MaterialId)], until: f32) -> PlantLevel {
        PlantLevel { parts: parts.to_vec(), until }
    }
}

/// A kind of plant (Scene::set_plants).  Made with `new` and changed field by field (it may grow).  Its meshes stand on
/// y = 0 and grow along +y; their material's base colour and texture count (an alpha cutoff too), its colour times `tints`
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PlantKind {
    /// 1 ..= PLANT_LEVELS_MAX, the finest first
    pub levels: Vec<PlantLevel>,
    /// the model's height (m): the wind bends it the more the higher up
    pub height: f32,
    /// metres between two places, and the share of the places that grow one where the land suits it (0 ..= 1)
    pub spacing: f32,
    pub density: f32,
    /// all of them stand up to `full` metres from the eye; from there on they thin out, a quarter is left at twice the
    /// distance, and beyond `reach` there are none
    pub full: f32,
    pub reach: f32,
    /// how much larger the last ones are at the reach (1: as they are)
    pub grow: f32,
    /// how much each of the terrain's layers counts (its weight 0 ..= 1 times this); none grow where the sum is below
    /// `from`, all from `to` on
    pub layers: [f32; 4],
    pub from: f32,
    pub to: f32,
    /// the steepest land they grow on (m a metre), and how far they stand upright there (0: square to it, 1: plumb)
    pub steepest: f32,
    pub upright: f32,
    /// the least and the greatest size (times the model's)
    pub size: [f32; 2],
    /// two colours each plant lies between (times its material's)
    pub tints: [[f32; 3]; 2],
    /// how far a plant's tip goes in a wind of 10 m/s (m)
    pub sway: f32,
    /// the share of the sun's light its leaves let through (0 ..= 1)
    pub through: f32,
    /// how much darker its foot is (0 ..= 1); how far its normals point up as the ground's do (0 ..= 1: a calm meadow)
    pub foot: f32,
    pub soft: f32,
    /// patches: their size (m; 0: everywhere) and the share of the land they take
    pub patch: f32,
    pub patches: f32,
    /// the share of the ground's colour and light it has at its reach (0 ..= 1): a field without an end one can see
    pub ground: f32,
    /// (the terrain wave) the share of the land's own colour (TerrainSource::tints) its leaves take on (0 ..= 1): a field of green oats
    /// beside one of ripe rye, both of the same straws
    pub land: f32,
    /// how far it lies down where the mask's second channel says so (0 ..= 1)
    pub lies: f32,
    /// the least and the greatest height of the ground (world y, m) they grow at (-inf and inf: any), thinner in a tenth of the band at
    /// both ends (at most 25 cm): reeds in shallow water
    pub heights: [f32; 2],
    /// so near the eye (m, across the ground; 0 ..= 10) none of it is seen, at twice that all of it (0: it stands there too): what is as
    /// tall as a man would hide everything
    pub near: f32,
    /// it casts into the first two cascades of the sun, with this level: with its parts without holes alone when it has such
    /// (None: no shadow)
    pub shadow: Option<u32>,
    /// the hash's own number: another one, other places
    pub seed: u32,
    /// (GAME2, the region) where a terrain has a map (Scene::set_ground_map): a bit for each number of its kinds' second channel it grows on (what is not
    /// painted counts as kind 0)
    pub on: u32,
    /// (GAME2, the region) 0 ..= 1: how much of its colour is the ground's map's about it (over some two metres; `tints` are times that then): it has the
    /// colour its land has from afar, whatever that is
    pub toned: f32,
    /// half its model's breadth (m) when it grows broader, not higher, where it thins out with the distance (0: it grows as `grow` says): what has to stay
    /// closed from above, a crop.  In a bed up to nine times; what grows by itself four times along the ground and 1.6 times seen from above, and the ground's
    /// colour fills in for the rest (set `full` so far that this is out of the way)
    pub broad: f32,
    /// how a track leaves it (Scene::put_tracks): 0 it is pressed down where it stands (a cushion), 1 it falls over in the way of what rolled over it (stalks)
    pub falls: f32,
    /// it is sown: it grows in the scene's beds of its crop alone (Scene::set_plant_beds), `spacing` metres from plant to plant along a row
    pub rows: Option<PlantRows>,
}

/// (PlantKind::rows) how a crop stands in its beds
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct PlantRows {
    /// a bit for each crop (PlantBed::crop) it grows among
    pub crops: u32,
    /// metres from row to row
    pub across: f32,
    /// how far it stands off its place along the row and across it (0 ..= 1: anywhere in its share of the bed)
    pub loose: [f32; 2],
    /// its model's x runs along the row (else it is turned any way)
    pub along: bool,
    /// only so near the bed's edge (m; 0: all over it)
    pub edge: f32,
}

impl PlantRows {
    pub const fn new(crops: u32, across: f32) -> PlantRows {
        PlantRows { crops, across, loose: [1.0; 2], along: false, edge: 0.0 }
    }
}

/// (GAME2, the region) a field with its rows (Scene::set_plant_beds)
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PlantBed {
    /// its crop's number, 0 ..= 31
    pub crop: u32,
    /// a place of the world (x, z), and its corners from there (m): convex, either way round, 3 ..= PLANT_BED_CORNERS_MAX of them
    pub at: [f64; 2],
    pub corners: Vec<[f32; 2]>,
    /// the way its rows run (a unit)
    pub along: [f32; 2],
    /// so far its plants keep off its edge (m)
    pub margin: f32,
    /// where a tractor drives nothing stands
    pub lanes: Option<PlantLanes>,
    pub seed: u32,
}

/// (PlantBed::lanes) a tractor's two wheels along the rows, again and again: metres from lane to lane, where across the rows (from the bed's `at`, to the
/// right of its way as one looks with +z down) the first one's middle lies, half their gauge, half a wheel's breadth
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlantLanes {
    pub every: f32,
    pub first: f32,
    pub gauge: f32,
    pub wheel: f32,
}

impl PlantBed {
    pub const fn new(crop: u32, at: [f64; 2], corners: Vec<[f32; 2]>, along: [f32; 2]) -> PlantBed {
        PlantBed { crop, at, corners, along, margin: 0.0, lanes: None, seed: 0 }
    }

    fn check(&self) -> Result<()> {
        let fine = self.crop < 32 && self.at.iter().all(|v| v.is_finite()) && (3..=PLANT_BED_CORNERS_MAX).contains(&self.corners.len()) && self.corners.iter().flatten().all(|v| v.is_finite() && v.abs() < 1e5)
            && (self.along[0] * self.along[0] + self.along[1] * self.along[1] - 1.0).abs() < 1e-3 && self.margin.is_finite() && self.margin >= 0.0
            && self.lanes.is_none_or(|l| l.every.is_finite() && l.every > 0.0 && l.first.is_finite() && l.gauge.is_finite() && l.wheel.is_finite());
        if fine { Ok(()) } else { Err(GpuError::Invalid("PlantBed: a crop below 32, 3 ..= 16 corners, a unit along its rows")) }
    }

    /// a place from `at` in the bed's own frame: along its rows, across them
    fn frame(&self, p: [f32; 2]) -> [f64; 2] {
        let (c, s) = (self.along[0] as f64, self.along[1] as f64);
        [p[0] as f64 * c + p[1] as f64 * s, p[1] as f64 * c - p[0] as f64 * s]
    }

    /// its edges there: (n, d): a point p lies n.p + d within one
    fn edges(&self) -> Vec<[f64; 3]> {
        let p: Vec<[f64; 2]> = self.corners.iter().map(|c| self.frame(*c)).collect();
        let turn: f64 = (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a[0] * b[1] - b[0] * a[1] }).sum();
        let way = if turn < 0.0 { -1.0 } else { 1.0 };
        (0..p.len()).filter_map(|i| {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            let (x, y) = (b[0] - a[0], b[1] - a[1]);
            let l = math::sqrt(x * x + y * y);
            if l < 1e-4 {
                return None;
            }
            let n = [-y / l * way, x / l * way];
            Some([n[0], n[1], -(n[0] * a[0] + n[1] * a[1])])
        }).collect()
    }
}

impl PlantKind {
    /// a kind of these levels, its models `height` metres high: a place each half metre, on every layer, all of them up to
    /// 25 m, none beyond 120 m
    pub fn new(levels: Vec<PlantLevel>, height: f32) -> PlantKind {
        PlantKind { levels, height, spacing: 0.5, density: 1.0, full: 25.0, reach: 120.0, grow: 1.5, layers: [1.0; 4], from: 0.0, to: 0.2, steepest: 1.0, upright: 0.5, size: [0.8, 1.2],
                    tints: [[1.0; 3]; 2], sway: 0.15, through: 0.4, foot: 0.5, soft: 0.4, patch: 0.0, patches: 0.5, ground: 0.8, land: 0.0, lies: 0.8, heights: [f32::NEG_INFINITY, f32::INFINITY], near: 0.0, shadow: None, seed: 1, on: u32::MAX, toned: 0.0, broad: 0.0, falls: 0.0, rows: None }
    }

    fn check(&self) -> Result<()> {
        let pos = |v: f32| v.is_finite() && v > 0.0;
        let part = |v: f32| (0.0..=1.0).contains(&v);
        let fine = (1..=PLANT_LEVELS_MAX).contains(&self.levels.len())
            && self.levels.iter().all(|l| (1..=PLANT_PARTS_MAX).contains(&l.parts.len()))
            && self.levels[..self.levels.len() - 1].iter().all(|l| pos(l.until))
            && self.levels[..self.levels.len() - 1].windows(2).all(|w| w[0].until < w[1].until)
            && pos(self.height) && (0.05..=100.0).contains(&self.spacing) && part(self.density) && pos(self.full) && self.full <= self.reach && self.reach <= 4000.0
            && (0.1..=20.0).contains(&self.grow) && self.layers.iter().all(|v| v.is_finite()) && self.from.is_finite() && self.to.is_finite() && self.from < self.to && pos(self.steepest)
            && part(self.upright) && self.size.iter().all(|v| pos(*v)) && self.size[0] <= self.size[1] && self.tints.iter().flatten().all(|v| (0.0..=4.0).contains(v))
            && (0.0..=10.0).contains(&self.sway) && part(self.through) && part(self.foot) && part(self.soft) && self.patch.is_finite() && self.patch >= 0.0 && part(self.patches)
            && part(self.toned) && part(self.falls) && (0.0..=20.0).contains(&self.broad)
            && self.rows.is_none_or(|r| (0.05..=100.0).contains(&r.across) && r.loose.iter().all(|v| part(*v)) && r.edge.is_finite() && r.edge >= 0.0)
            && part(self.ground) && part(self.land) && (0.0..=0.98).contains(&self.lies) && self.heights[0] < self.heights[1] && (0.0..=10.0).contains(&self.near) && self.shadow.is_none_or(|l| (l as usize) < self.levels.len());
        if fine { Ok(()) } else { Err(GpuError::Invalid("PlantKind: a field out of its range")) }
    }
}

/// where plants grow and where they lie flat (Scene::set_plant_mask): `width` x `height` samples `spacing` metres apart, the first
/// at `min` (world x, z), row by row; a sample's first byte: how many grow there (255: all), its second: how flat they are
/// trodden.  Beyond it everything grows
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct PlantMask<'a> {
    pub min: [f64; 2],
    pub spacing: f64,
    pub width: u32,
    pub height: u32,
    pub samples: &'a [[u8; 2]],
}

impl<'a> PlantMask<'a> {
    pub fn new(min: [f64; 2], spacing: f64, width: u32, height: u32, samples: &'a [[u8; 2]]) -> PlantMask<'a> {
        PlantMask { min, spacing, width, height, samples }
    }
}

/// what the last prepare asked the GPU to place (Scene::plant_stats)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct PlantStats {
    /// squares of 64 places: the camera's, the shadows'
    pub cells: u32,
    pub shadow_cells: u32,
    /// plants there is room for
    pub room: u32,
    /// indirect draws: the camera's, the shadows' (in each cascade)
    pub draws: u32,
    pub shadow_draws: u32,
}

struct Mask {
    tex: Texture,
    min: [f64; 2],
    spacing: f64,
    size: [u32; 2],
}

/// a draw of the last prepare: its pipeline, its indices' width
#[derive(Clone, Copy)]
struct Draw {
    holes: bool,
    double: bool,
    wide: bool,
}

struct Gpu {
    ubo: Buffer,
    counts: Buffer,
    draws: Buffer,
    stage: Vec<Option<Buffer>>,
    cells: Buffer,
    cell_cap: u64,
    plants: Buffer,
    plant_cap: u64,
    /// the beds as the shader has them, how many vec4 fit, whether they are to be sent
    beds: Buffer,
    bed_cap: u64,
    beds_new: bool,
    smp: Sampler,
    smp_cmp: Sampler,
    none: Texture,
    none_pyramid: Option<BindGroup>,
    /// group 0 of cs_plants: the camera's, the shadows'; of the pictures': the camera's, the cascades'; group 2 of vs_plant
    place: Vec<BindGroup>,
    render: Vec<BindGroup>,
    sun: Option<BindGroup>,
    far: Option<BindGroup>,
    seen: Option<(u32, u64, u64, u64, u32, usize, u64, u32)>,
}

/// a scene's plants
pub(crate) struct Plants {
    kinds: Vec<PlantKind>,
    beds: Vec<Bed>,
    share: f32,
    mask: Option<Mask>,
    /// counts what its groups bind anew: the mask, the buffers
    generation: u64,
    gpu: Gpu,
    /// where the gusts have gone with the wind (m), the flutter's phase, and the time that was
    drift: [f64; 2],
    phase: f64,
    last: Option<(f64, [f32; 2], [f64; 2], f64)>,
    now: (f64, [f32; 2], [f64; 2], f64),
    /// the last prepare's: the squares (first, count) of the camera and the shadows, the draws (first, count) of both
    cells: [(u32, u32); 2],
    draws: [(u32, u32); 2],
    list: Vec<Draw>,
    on: bool,
    cascades: usize,
    stats: PlantStats,
    /// per draw its list's first place, material, kind, list (tests)
    firsts: Vec<[u32; 4]>,
    /// so many bytes of beds go up with this frame
    bed_bytes: u64,
    /// squares in the camera's view of kinds that close over the ground (PlantKind::broad)
    close: usize,
}

/// a kind that thins out by growing broader does so sooner where it only casts a shadow (plants.wgsl plant_full)
const SHADOW_FULL: f32 = 0.5;

fn frac(v: f64, m: f64) -> f64 {
    v - math::floor(v / m) * m
}

/// a bed as the CPU looks for its squares: its edges in its own frame, its box there
struct Bed {
    of: PlantBed,
    edges: Vec<[f64; 3]>,
    min: [f64; 2],
    max: [f64; 2],
}

/// the beds' words (plants.wgsl plant_beds), and where each begins (in vec4)
fn bed_words(beds: &[Bed]) -> (Vec<[u32; 4]>, Vec<u32>) {
    let (mut w, mut at) = (Vec::new(), Vec::new());
    for b in beds {
        let first = w.len() as u32;
        at.push(first);
        let l = b.of.lanes.unwrap_or(PlantLanes { every: 0.0, first: 0.0, gauge: 0.0, wheel: 0.0 });
        w.push([first + 3, b.edges.len() as u32, b.of.margin.to_bits(), b.of.seed]);
        w.push([b.of.along[0].to_bits(), b.of.along[1].to_bits(), l.every.to_bits(), l.first.to_bits()]);
        w.push([l.gauge.to_bits(), l.wheel.to_bits(), 0, 0]);
        w.extend(b.edges.iter().map(|e| [(e[0] as f32).to_bits(), (e[1] as f32).to_bits(), (e[2] as f32).to_bits(), 0]));
    }
    (w, at)
}

/// a square the GPU looks at, as it came out of the quadtree
#[derive(Clone, Copy)]
struct Square {
    /// its corner on the lattice of its rank, its rank, its corner in the world
    q: [i64; 2],
    rank: u32,
    at: [f64; 2],
    near: f64,
    far: f64,
}

/// what one look for squares needs
struct Look<'a> {
    planes: [[f32; 4]; 6],
    /// the eye; in a bed's frame (along, across)
    eye: V3,
    flat: [f64; 2],
    origin: V3,
    terrain: &'a mut Terrain,
    /// a plant's reach beyond its place, its height (m), how much farther it reaches for each `full` it is farther off
    wide: f64,
    high: f64,
    broad: f64,
    /// metres between two places along and across
    spacing: [f64; 2],
    full: f64,
    reach: f64,
    /// (a bed) the way of its rows, where its frame begins, its edges
    bed: Option<(&'a Bed, [f64; 2], [f64; 2])>,
    /// (a kind that keeps to a band of heights, PlantKind::heights) the band in the world: land that lies above or below it need not be looked at
    band: Option<[f64; 2]>,
    /// the highest rank of a square that is handed on (what the walk begins with may be larger)
    top: u32,
    out: Vec<Square>,
}

/// a box (min xyz, max xyz) against the view's planes: None outside one of them, else whether it lies inside them all
fn in_view(planes: &[[f32; 4]; 6], b: &[f64; 6]) -> Option<bool> {
    // (a little larger: what the planes' and the heights' rounding to f32 cost)
    let pad = 0.05 + 1e-6 * b.iter().fold(0.0f64, |a, v| a.max(v.abs()));
    let mut whole = true;
    for p in planes {
        let (mut far, mut near) = (p[3] as f64, p[3] as f64);
        for k in 0..3 {
            let n = p[k] as f64;
            let (lo, hi) = (n * (b[k] - pad), n * (b[k + 3] + pad));
            far += lo.max(hi);
            near += lo.min(hi);
        }
        if far < 0.0 {
            return None;
        }
        whole &= near >= 0.0;
    }
    Some(whole)
}

impl Look<'_> {
    /// `about`: the least and greatest height of the square around it, and whether all of that one is in view
    fn walk(&mut self, q: [i64; 2], rank: u32, about: Option<((f32, f32), bool)>) {
        let size = self.spacing.map(|s| SIDE * s * (1u64 << rank) as f64);
        let side = size[0].max(size[1]);
        let at = [q[0] as f64 * size[0], q[1] as f64 * size[1]];
        let o = self.terrain.desc.origin;
        let gap = |a: f64, b: f64, v: f64| (a - v).max(v - b).max(0.0);
        let (gx, gz) = (gap(at[0], at[0] + size[0], self.flat[0]), gap(at[1], at[1] + size[1], self.flat[1]));
        if gx * gx + gz * gz >= self.reach * self.reach {
            return;
        }
        // its box in the world (of a bed: of its turned square), if any of it lies within the bed
        let mut lo = at;
        let mut hi = [at[0] + size[0], at[1] + size[1]];
        if let Some((b, along, from)) = &self.bed {
            for e in &b.edges {
                let far = e[0] * if e[0] > 0.0 { hi[0] } else { lo[0] } + e[1] * if e[1] > 0.0 { hi[1] } else { lo[1] } + e[2];
                if far <= 0.0 {
                    return;
                }
            }
            let (mut a, mut z) = ([f64::MAX; 2], [f64::MIN; 2]);
            for (u, v) in [(lo[0], lo[1]), (hi[0], lo[1]), (lo[0], hi[1]), (hi[0], hi[1])] {
                let p = [from[0] + u * along[0] - v * along[1], from[1] + u * along[1] + v * along[0]];
                for k in 0..2 {
                    (a[k], z[k]) = (a[k].min(p[k]), z[k].max(p[k]));
                }
            }
            (lo, hi) = (a, z);
        }
        // (the finer ground under a coarse sample: a little room)
        let room = 0.3 + 0.03 * side;
        let wide = self.wide + self.broad * ((math::sqrt(gx * gx + gz * gz) + 1.5 * side) / self.full).min(self.reach / self.full);
        let seen = |(least, most): (f32, f32)| {
            let (y0, y1) = (o[1] + least as f64 - room, o[1] + most as f64 + room + self.high);
            let b = [lo[0] - wide - self.origin[0], y0 - self.origin[1], lo[1] - wide - self.origin[2], hi[0] + wide - self.origin[0], y1 - self.origin[1], hi[1] + wide - self.origin[2]];
            in_view(&self.planes, &b).map(|whole| (y0, y1, whole))
        };
        // (one of the first beside the view whatever the land's height there)
        let held = self.terrain.held;
        if about.is_none() && (held.0 > held.1 || seen(held).is_none()) {
            return;
        }
        // (most lie beside the view whatever their height; a small one takes the heights of what it is a part of: looking them up is
        // what this walk costs)
        let mut own = about.map(|a| a.0);
        let mut y = match about {
            Some(((lo, hi), true)) => Some((o[1] + lo as f64 - room, o[1] + hi as f64 + room + self.high, true)),
            Some((h, false)) => seen(h),
            None => None,
        };
        if about.is_some() && y.is_none() {
            return;
        }
        // (a kind that keeps to a band of heights: how the land lies says more than the view does.  Its shore is a small part of the land about)
        if about.is_none() || (side > 30.0 && !y.is_some_and(|y| y.2)) || (self.band.is_some() && side > 5.0) {
            own = self.terrain.heights_over([lo[0] - o[0], lo[1] - o[2]], [hi[0] - o[0], hi[1] - o[2]]);
            y = own.and_then(&seen);
            if let (Some([from, to]), Some((least, most))) = (self.band, own) {
                // (a coarse sample may lie beside a ditch: the more room the larger the square)
                let room = 0.3 + 0.1 * side;
                if o[1] + most as f64 + room < from || o[1] + least as f64 - room > to {
                    return;
                }
            }
        }
        let (Some((y0, y1, whole)), Some(own)) = (y, own) else { return };
        let gy = gap(y0, y1, self.eye[1]);
        let near = math::sqrt(gx * gx + gy * gy + gz * gz);
        if near >= self.reach {
            return;
        }
        if rank > self.top || rank > 0 && near < self.full * (1u64 << rank) as f64 {
            // its four quarters, the nearest first
            let (a, c) = ((self.flat[0] > at[0] + 0.5 * size[0]) as i64, (self.flat[1] > at[1] + 0.5 * size[1]) as i64);
            for (i, k) in [(a, c), (1 - a, c), (a, 1 - c), (1 - a, 1 - c)] {
                self.walk([2 * q[0] + i, 2 * q[1] + k], rank - 1, Some((own, whole)));
            }
            return;
        }
        let far = |a: f64, s: f64, v: f64| (v - a).max(a + s - v);
        let (fx, fz, fy) = (far(at[0], size[0], self.flat[0]), far(at[1], size[1], self.flat[1]), (self.eye[1] - y0).max(y1 - self.eye[1]));
        // (its corner in the world)
        let at = match &self.bed {
            Some((_, along, from)) => [from[0] + at[0] * along[0] - at[1] * along[1], from[1] + at[0] * along[1] + at[1] * along[0]],
            None => at,
        };
        self.out.push(Square { q, rank, at, near, far: math::sqrt(fx * fx + fy * fy + fz * fz) });
    }

    /// every square within reach and in view, those near the eye about first
    fn all(&mut self) {
        // (with a band of heights in larger steps: whole hills are out of it)
        let highest = self.top + if self.band.is_some() { 2 } else { 0 };
        let size = self.spacing.map(|s| SIDE * s * (1u64 << highest) as f64);
        let cell = |k: usize, v: f64| math::floor(v / size[k]) as i64;
        let (x0, x1) = (cell(0, self.flat[0] - self.reach), cell(0, self.flat[0] + self.reach));
        let (z0, z1) = (cell(1, self.flat[1] - self.reach), cell(1, self.flat[1] + self.reach));
        // (a bed: those it has)
        if let Some((b, ..)) = &self.bed {
            let (x0, x1, z0, z1) = (x0.max(cell(0, b.min[0])), x1.min(cell(0, b.max[0])), z0.max(cell(1, b.min[1])), z1.min(cell(1, b.max[1])));
            for z in z0..=z1 {
                for x in x0..=x1 {
                    self.walk([x, z], highest, None);
                }
            }
            return;
        }
        let (cx, cz) = (cell(0, self.flat[0]), cell(1, self.flat[1]));
        // (rings around the eye's square)
        let rings = (x1 - cx).max(cx - x0).max(z1 - cz).max(cz - z0);
        for r in 0..=rings {
            for z in (cz - r).max(z0)..=(cz + r).min(z1) {
                let edge = (z - cz).abs() == r;
                let mut x = (cx - r).max(x0);
                while x <= (cx + r).min(x1) {
                    if edge || (x - cx).abs() == r {
                        self.walk([x, z], highest, None);
                        x += 1;
                    } else {
                        x = (cx + r).max(x + 1);
                    }
                }
            }
        }
    }
}

impl Plants {
    pub(crate) fn new(dev: &Device, frames: usize) -> Result<Plants> {
        let buffer = |size, usage| dev.create_buffer(&BufferDesc { size, usage, memory: MemoryKind::Device });
        let none = dev.create_texture(&TextureDesc { width: 1, height: 1, depth: 1, layers: 1, mips: 1, format: Format::Rg8Unorm, usage: TextureUsage::SAMPLED | TextureUsage::COPY_DST, cube: false })?;
        dev.queue().write_texture(&TextureRegion::mip(&none, 0), &[255u8, 0], DataLayout::default(), Layout::Undefined, Layout::Sampled)?;
        let (cell_cap, plant_cap) = (1024, 1 << 14);
        Ok(Plants {
            kinds: Vec::new(),
            beds: Vec::new(),
            share: 1.0,
            mask: None,
            generation: 0,
            gpu: Gpu {
                ubo: buffer(BLOCK_BYTES, BufferUsage::UNIFORM)?,
                counts: buffer(LISTS as u64 * 4, BufferUsage::STORAGE)?,
                draws: buffer(DRAWS as u64 * DRAW_BYTES, BufferUsage::STORAGE | BufferUsage::INDIRECT)?,
                stage: (0..frames).map(|_| None).collect(),
                cells: buffer(cell_cap * CELL_BYTES, BufferUsage::STORAGE)?,
                cell_cap,
                plants: buffer(plant_cap * PLANT_BYTES, BufferUsage::STORAGE)?,
                plant_cap,
                beds: buffer(16 * 16, BufferUsage::STORAGE)?,
                bed_cap: 16,
                beds_new: false,
                smp: dev.create_sampler(&SamplerDesc { mip: Filter::Nearest, ..SamplerDesc::LINEAR })?,
                smp_cmp: dev.create_sampler(&SamplerDesc { compare: Some(Compare::GreaterEqual), mip: Filter::Nearest, ..SamplerDesc::LINEAR })?,
                none,
                none_pyramid: None,
                place: Vec::new(),
                render: Vec::new(),
                sun: None,
                far: None,
                seen: None,
            },
            drift: [0.0; 2],
            phase: 0.0,
            last: None,
            now: (0.0, [0.0; 2], [0.0; 2], 0.0),
            cells: [(0, 0); 2],
            draws: [(0, 0); 2],
            list: Vec::new(),
            on: false,
            cascades: 0,
            stats: PlantStats::default(),
            firsts: Vec::new(),
            bed_bytes: 0,
            close: 0,
        })
    }

    /// there are kinds, and the GPU affords them
    pub(crate) fn wanted(&self) -> bool {
        !self.kinds.is_empty() && self.share > 0.0
    }

    /// (Scene::submitted) the frame went out: its wind is the last one's
    pub(crate) fn submitted(&mut self) {
        self.last = Some(self.now);
        if self.on && self.bed_bytes > 0 {
            self.gpu.beds_new = false;
            self.bed_bytes = 0;
        }
    }

    /// the wind's way since the last frame: at the same time the same, a step of a second and more counts as none
    fn blow(&mut self, time: f64, wind: [f32; 2]) {
        let step = match self.last {
            Some((t, ..)) if time > t && time - t < 1.0 => time - t,
            Some((t, ..)) if time == t => 0.0,
            // (a first frame, a jump: where a steady wind would have brought them)
            _ => {
                self.drift = [frac(wind[0] as f64 * time, GUSTS), frac(wind[1] as f64 * time, GUSTS)];
                self.phase = frac(FLUTTER * time, core::f64::consts::TAU);
                self.now = (time, wind, self.drift, self.phase);
                self.last = Some(self.now);
                return;
            }
        };
        if let Some((_, _, drift, phase)) = self.last {
            self.drift = [0, 1].map(|k| frac(drift[k] + wind[k] as f64 * step, GUSTS));
            self.phase = phase + FLUTTER * step;
        }
        self.now = (time, wind, self.drift, self.phase);
        // (a turn taken from both: the two stay near each other)
        if self.phase > 64.0 * core::f64::consts::TAU {
            self.phase -= 64.0 * core::f64::consts::TAU;
            self.now.3 = self.phase;
            if let Some(l) = &mut self.last {
                l.3 -= 64.0 * core::f64::consts::TAU;
            }
        }
    }
}

/// what Scene::prepare hands over
pub(crate) struct Frame<'a> {
    pub slot: usize,
    pub origin: V3,
    pub eye: V3,
    pub time: f64,
    pub wind: [f32; 2],
    /// the camera's planes; per cascade its planes and how far it reaches along the view
    pub planes: [[f32; 4]; 6],
    pub cascades: Vec<([[f32; 4]; 6], f64)>,
    pub size: (u32, u32),
    /// this frame's shift (NDC) and the last frame's view_proj (columns), when the anti-aliasing over time is on
    pub shift: [f64; 2],
    pub before: Option<[f32; 16]>,
    /// the scene's blocks: the camera's view, the cascades', the lights
    pub view: &'a Buffer,
    pub cascade_ubos: Vec<&'a Buffer>,
    pub lights: &'a Buffer,
    pub terrain_gen: u64,
}

/// (Scene::prepare, after the terrain's part) the squares, the lists' room, the block, the groups
pub(crate) fn prepare(p: &mut Plants, r: &mut Renderer, terrain: Option<&mut Terrain>, f: &Frame) -> Result<()> {
    p.on = false;
    p.cells = [(0, 0); 2];
    p.draws = [(0, 0); 2];
    p.list.clear();
    p.stats = PlantStats::default();
    p.blow(f.time, f.wind);
    let Some(terrain) = terrain else { return Ok(()) };
    if p.kinds.is_empty() || !(p.share > 0.0) || !terrain.drawn {
        return Ok(());
    }
    let mut words = vec![0u32; BLOCK_WORDS];
    // ---- the kinds
    let mut radius = [0.0f64; PLANT_KINDS_MAX];
    for (k, d) in p.kinds.iter().enumerate() {
        for &(mesh, material) in d.levels.iter().flat_map(|l| &l.parts) {
            let Some((c, m)) = r.cull_sphere(mesh) else { return Err(GpuError::Invalid("Scene::prepare: a plant's mesh is gone")) };
            if !r.has_material(material) {
                return Err(GpuError::Invalid("Scene::prepare: a plant's material is gone"));
            }
            radius[k] = radius[k].max(math::len(c) + m);
        }
        let b = |v: f32| v.to_bits();
        let (full, reach) = (d.full * p.share, d.reach * p.share);
        let ends: [f32; 3] = core::array::from_fn(|i| if i + 1 < d.levels.len() { d.levels[i].until } else { f32::MAX });
        let rows: [[u32; 4]; KIND_WORDS / 4] = [
            d.layers.map(b),
            [b(d.spacing), b(full), b(reach), b(d.density)],
            [b(d.from), b(d.to), b(d.steepest), b(d.upright)],
            [b(d.size[0]), b(d.size[1]), b(d.grow), b(d.height)],
            [b(d.tints[0][0]), b(d.tints[0][1]), b(d.tints[0][2]), b(d.sway)],
            [b(d.tints[1][0]), b(d.tints[1][1]), b(d.tints[1][2]), b(d.through)],
            [d.levels.len() as u32 | ((d.near * 100.0 + 0.5) as u32) << 8, (k * LISTS_A_KIND) as u32, d.seed, highest(full, reach)],
            [b(ends[0]), b(ends[1]), b(ends[2]), b(d.ground)],
            [b(if d.patch > 0.0 { 1.0 / d.patch } else { 0.0 }), b(d.patches), b(radius[k] as f32), b(d.soft)],
            [b(d.foot), b(d.lies), b((d.heights[0] as f64 - f.origin[1]).clamp(-1e9, 1e9) as f32), b((d.heights[1] as f64 - f.origin[1]).clamp(-1e9, 1e9) as f32)],
            [d.on, d.rows.is_some() as u32, d.rows.is_some_and(|r| r.along) as u32, 0],
            d.rows.map_or([0; 4], |r| [b(r.across), b(r.loose[0]), b(r.loose[1]), b(r.edge)]),
            [b(d.toned), b(d.falls), b(d.broad), b(d.land)],
        ];
        for (i, row) in rows.iter().enumerate() {
            let at = HEAD_WORDS + k * KIND_WORDS + 4 * i;
            words[at..at + 4].copy_from_slice(row);
        }
    }
    // ---- the squares of the camera, then of the shadows; per list the places it needs
    let mut cells: Vec<[u32; CELL_WORDS]> = Vec::new();
    let mut need = [0u32; LISTS];
    let (beds, begins) = bed_words(&p.beds);
    let shadows = f.cascades.len().min(CASCADES);
    p.close = 0;
    for pass in 0..2 {
        let first = cells.len() as u32;
        if pass == 1 && shadows == 0 {
            break;
        }
        for (k, d) in p.kinds.iter().enumerate() {
            if pass == 1 && d.shadow.is_none() {
                continue;
            }
            let sooner = if pass == 1 && d.broad > 0.0 { SHADOW_FULL } else { 1.0 };
            let (full, mut reach) = ((d.full * p.share * sooner) as f64, (d.reach * p.share) as f64);
            let top = highest(d.full * p.share, reach as f32);
            let most = d.size[1] as f64 * d.grow.max(1.0) as f64;
            let mut planes = f.planes;
            if pass == 1 {
                planes = f.cascades[shadows - 1].0;
                reach = reach.min(1.2 * f.cascades[shadows - 1].1);
            }
            let wide = radius[k] * most + d.sway as f64;
            let band = d.heights.iter().any(|h| h.is_finite()).then(|| d.heights.map(f64::from));
            // (each square with its bed's number)
            let mut found: Vec<(Square, u32)> = Vec::new();
            if let Some(rows) = d.rows {
                for (b, first) in p.beds.iter().zip(&begins).filter(|b| rows.crops >> b.0.of.crop & 1 == 1) {
                    let along = b.of.along.map(f64::from);
                    let (x, z) = (f.eye[0] - b.of.at[0], f.eye[2] - b.of.at[1]);
                    let flat = [x * along[0] + z * along[1], z * along[0] - x * along[1]];
                    // (a field that is out of reach altogether)
                    let gap = |k: usize| (b.min[k] - flat[k]).max(flat[k] - b.max[k]).max(0.0);
                    if gap(0) * gap(0) + gap(1) * gap(1) >= reach * reach {
                        continue;
                    }
                    let mut look = Look { planes, eye: f.eye, flat, origin: f.origin, terrain: &mut *terrain, wide, high: wide, broad: (d.broad * d.size[1]) as f64, spacing: [d.spacing as f64, rows.across as f64], full, reach,
                                          bed: Some((b, along, b.of.at)), band, top, out: Vec::new() };
                    look.all();
                    found.extend(look.out.into_iter().map(|s| (s, first + 1)));
                }
            } else {
                let mut look = Look { planes, eye: f.eye, flat: [f.eye[0], f.eye[2]], origin: f.origin, terrain: &mut *terrain, wide, high: wide, broad: (d.broad * d.size[1]) as f64, spacing: [d.spacing as f64; 2], full, reach, bed: None,
                                      band, top, out: Vec::new() };
                look.all();
                found.extend(look.out.into_iter().map(|s| (s, 0)));
            }
            if pass == 0 && d.broad > 0.0 {
                p.close += found.len();
            }
            let lists = k * LISTS_A_KIND;
            let n = d.levels.len();
            for (c, bed) in &found {
                cells.push([((c.at[0] - f.origin[0]) as f32).to_bits(), ((c.at[1] - f.origin[2]) as f32).to_bits(), k as u32, c.rank, (c.q[0] * SIDE as i64) as i32 as u32, (c.q[1] * SIDE as i64) as i32 as u32, pass as u32, *bed]);
                if pass == 1 {
                    need[lists + 2 * n] += 64;
                    continue;
                }
                // (plants.wgsl: a plant's own distance is 0.92 to 1.08 of the true one; from 0.88 of a level's end on it fades)
                let (a, b) = (0.91 * c.near, 1.09 * c.far);
                let end = |i: usize| if i + 1 < n { d.levels[i].until as f64 } else { f64::INFINITY };
                for i in 0..n {
                    let from = if i > 0 { end(i - 1) } else { 0.0 };
                    need[lists + 2 * i] += if b >= from && a < end(i) { 64 } else { 0 };
                    let fades = |e: f64| e.is_finite() && b >= 0.87 * e && a < e;
                    need[lists + 2 * i + 1] += if fades(end(i)) || (i > 0 && fades(from)) { 64 } else { 0 };
                }
            }
        }
        p.cells[pass] = (first, cells.len() as u32 - first);
    }
    if cells.is_empty() {
        return Ok(());
    }
    // ---- the lists' places, the draws: what is solid first (the finest level first), then what has holes or fades
    let mut first = 0u32;
    for (l, n) in need.iter().enumerate() {
        words[HEAD_WORDS + PLANT_KINDS_MAX * KIND_WORDS + 4 * l] = first;
        first += n;
    }
    let room = first;
    let start = |l: usize| words[HEAD_WORDS + PLANT_KINDS_MAX * KIND_WORDS + 4 * l];
    let mut made: Vec<([u32; 4], [u32; 4])> = Vec::new();
    let has_holes = |m: MaterialId| r.kind_of(m.0).class == AlphaClass::Mask;
    let mut add = |list: &mut Vec<Draw>, k: usize, l: usize, level: usize, fading: bool, holes_wanted: bool| {
        if need[l] == 0 {
            return;
        }
        for &(mesh, material) in &p.kinds[k].levels[level].parts {
            let kind = r.kind_of(material.0);
            let mask = kind.class == AlphaClass::Mask;
            if (mask || fading) != holes_wanted {
                continue;
            }
            let Some(m) = r.mesh_info(mesh) else { continue };
            made.push(([start(l), slot(material.0) as u32, k as u32, l as u32], [m.indices, m.first_index, m.base_vertex, 0]));
            list.push(Draw { holes: holes_wanted, double: mask || kind.double, wide: m.wide });
        }
    };
    let mut list = core::mem::take(&mut p.list);
    for holes in [false, true] {
        for level in 0..PLANT_LEVELS_MAX {
            for (k, d) in p.kinds.iter().enumerate() {
                if level < d.levels.len() {
                    add(&mut list, k, k * LISTS_A_KIND + 2 * level, level, false, holes);
                    add(&mut list, k, k * LISTS_A_KIND + 2 * level + 1, level, true, holes);
                }
            }
        }
    }
    let camera = list.len() as u32;
    for holes in [false, true] {
        for (k, d) in p.kinds.iter().enumerate() {
            if let Some(level) = d.shadow {
                if holes && d.levels[level as usize].parts.iter().any(|p| !has_holes(p.1)) {
                    continue;
                }
                add(&mut list, k, k * LISTS_A_KIND + 2 * d.levels.len(), level as usize, false, holes);
            }
        }
    }
    let counts = [(0, camera), (camera, list.len() as u32 - camera)];
    let at = HEAD_WORDS + PLANT_KINDS_MAX * KIND_WORDS + 4 * LISTS;
    for (i, (a, b)) in made.iter().enumerate() {
        words[at + 4 * i..at + 4 * i + 4].copy_from_slice(a);
        words[at + 4 * DRAWS + 4 * i..at + 4 * DRAWS + 4 * i + 4].copy_from_slice(b);
    }
    p.draws = counts;
    p.list = list;
    p.firsts = made.iter().map(|m| m.0).collect();
    // ---- the head
    let b = |v: f32| v.to_bits();
    if let Some(m) = &f.before {
        for (i, v) in m.iter().enumerate() {
            words[i] = b(*v);
        }
    }
    let (w, h) = (f.size.0.max(1) as f32, f.size.1.max(1) as f32);
    words[16..20].copy_from_slice(&[b(w), b(h), b(1.0 / w), b(1.0 / h)]);
    words[20..24].copy_from_slice(&[b(f.shift[0] as f32), b(f.shift[1] as f32), 0, 0]);
    let before = p.last.unwrap_or(p.now);
    let gusts = |d: &[f64; 2]| [frac(f.origin[0] - d[0], GUSTS) as f32, frac(f.origin[2] - d[1], GUSTS) as f32];
    let (g0, mut g1) = (gusts(&p.now.2), gusts(&before.2));
    // (the two in the same copy of the pattern)
    for k in 0..2 {
        if g1[k] - g0[k] > 0.5 * GUSTS as f32 {
            g1[k] -= GUSTS as f32;
        } else if g0[k] - g1[k] > 0.5 * GUSTS as f32 {
            g1[k] += GUSTS as f32;
        }
    }
    words[24..28].copy_from_slice(&[b(g0[0]), b(g0[1]), b(g1[0]), b(g1[1])]);
    words[28..32].copy_from_slice(&[b(p.now.1[0]), b(p.now.1[1]), b(before.1[0]), b(before.1[1])]);
    words[32..36].copy_from_slice(&[b(p.now.3 as f32), b(before.3 as f32), 0, 0]);
    if let Some(m) = &p.mask {
        // (a sample lies in the middle of its texel)
        let side = |n: u32| m.spacing * n as f64;
        let min = |k: usize, o: f64| (m.min[k] - 0.5 * m.spacing - o) as f32;
        words[36..40].copy_from_slice(&[b(min(0, f.origin[0])), b(min(1, f.origin[2])), b((1.0 / side(m.size[0])) as f32), b((1.0 / side(m.size[1])) as f32)]);
    }
    let layers = terrain.desc.layers;
    for k in 0..4 {
        let Some(l) = layers[k].or(layers[0]) else { continue };
        // (a rough ground is darker than its colour: its faces lean away from the light, the less the farther they are seen.  Its normal map's
        // last level says how much: the mean of its normals is as much shorter than 1)
        let k1 = if terrain.desc.normals { 0.35 + 0.65 * r.mean_normal(l.material) } else { 1.0 };
        let c = r.mean_color(l.material).map(|v| v * k1);
        words[40 + 4 * k..44 + 4 * k].copy_from_slice(&[b(c[0]), b(c[1]), b(c[2]), 0]);
    }
    // ---- the buffers
    let dev = r.dev.clone();
    let g = &mut p.gpu;
    let grow = |want: u64, cap: u64| want.next_power_of_two().max(cap);
    if cells.len() as u64 > g.cell_cap {
        g.cell_cap = grow(cells.len() as u64, g.cell_cap);
        g.cells = dev.create_buffer(&BufferDesc { size: g.cell_cap * CELL_BYTES, usage: BufferUsage::STORAGE, memory: MemoryKind::Device })?;
        p.generation += 1;
    }
    if room as u64 > g.plant_cap {
        g.plant_cap = grow(room as u64, g.plant_cap);
        g.plants = dev.create_buffer(&BufferDesc { size: g.plant_cap * PLANT_BYTES, usage: BufferUsage::STORAGE, memory: MemoryKind::Device })?;
        p.generation += 1;
    }
    if beds.len() as u64 > g.bed_cap {
        g.bed_cap = grow(beds.len() as u64, g.bed_cap);
        g.beds = dev.create_buffer(&BufferDesc { size: g.bed_cap * 16, usage: BufferUsage::STORAGE, memory: MemoryKind::Device })?;
        g.beds_new = true;
        p.generation += 1;
    }
    let sent = if g.beds_new { beds.len() as u64 * 16 } else { 0 };
    p.bed_bytes = sent;
    let want = BLOCK_BYTES + cells.len() as u64 * CELL_BYTES + sent;
    let stage = &mut g.stage[f.slot];
    if stage.as_ref().is_none_or(|b| b.size() < want) {
        *stage = Some(dev.create_buffer(&BufferDesc { size: want.next_power_of_two(), usage: BufferUsage::NONE, memory: MemoryKind::Upload })?);
    }
    if let Some(s) = stage {
        s.write(0, &words)?;
        s.write(BLOCK_BYTES, &cells)?;
        if sent > 0 {
            s.write(BLOCK_BYTES + cells.len() as u64 * CELL_BYTES, &beds)?;
        }
    }
    p.cascades = if p.draws[1].1 > 0 { shadows } else { 0 };
    p.stats = PlantStats { cells: p.cells[0].1, shadow_cells: p.cells[1].1, room, draws: p.draws[0].1, shadow_draws: p.draws[1].1 };
    groups(p, r, terrain, f)?;
    p.on = true;
    Ok(())
}

/// the highest rank a place of a kind needs: beyond the last doubling of its full distance nothing is left
fn highest(full: f32, reach: f32) -> u32 {
    let mut k = 0;
    while k < RANK_MAX && full * ((1u32 << k) as f32) < reach {
        k += 1;
    }
    k
}

fn whole(binding: u32, buffer: &Buffer) -> BindEntry<'_> {
    BindEntry { binding, resource: Resource::Buffer { buffer, offset: 0, size: 0 } }
}

/// the bind groups, when something they name is another than it was
fn groups(p: &mut Plants, r: &mut Renderer, terrain: &Terrain, f: &Frame) -> Result<()> {
    r.plant_pipelines()?;
    let seen = (r.bindings_gen, f.terrain_gen, p.generation, r.shadow.size as u64, f.cascades.len() as u32, f.cascade_ubos.len(), r.shadow.far_gen, r.shadow.version);
    if p.gpu.seen == Some(seen) {
        return Ok(());
    }
    let Some(pl) = r.plants.as_deref() else { return Err(GpuError::Invalid("plants: no pipelines")) };
    let dev = &r.dev;
    let g = &mut p.gpu;
    let tex = |binding, view| BindEntry { binding, resource: Resource::Texture(view) };
    let (heights, weights, tints, ground) = terrain.parts();
    let mask = p.mask.as_ref().map_or(&g.none, |m| &m.tex);
    let shadows = f.cascade_ubos.len().min(CASCADES);
    let mut place = Vec::new();
    for view in core::iter::once(f.view).chain(f.cascade_ubos.get(shadows.wrapping_sub(1)).copied()) {
        place.push(dev.create_bind_group(&BindGroupDesc {
            layout: &pl.place_layout,
            entries: &[whole(0, view), tex(11, heights), tex(12, weights), whole(13, ground), tex(15, tints), whole(16, &g.ubo), whole(17, &g.cells), whole(18, &g.plants), whole(19, &g.counts), whole(20, &g.draws),
                       tex(21, mask.view()), BindEntry { binding: 22, resource: Resource::Sampler(&g.smp) }, tex(24, &terrain.map.color_view), whole(26, terrain.map.what()),
                       tex(27, &terrain.tracks.view), BindEntry { binding: 28, resource: Resource::Sampler(&terrain.tracks.smp) }, whole(29, &g.beds)],
        })?);
    }
    let mut render = Vec::new();
    for view in core::iter::once(f.view).chain(f.cascade_ubos[..shadows].iter().copied()) {
        render.push(dev.create_bind_group(&BindGroupDesc {
            layout: &pl.draw_layout,
            entries: &[whole(0, view), whole(2, f.lights), whole(3, &r.material_buf), whole(5, &r.vertices.buf), crate::scene::look_entry(f.lights), whole(16, &g.ubo), tex(21, mask.view()),
                       BindEntry { binding: 22, resource: Resource::Sampler(&g.smp) }, whole(23, &g.plants), whole(13, ground), tex(27, &terrain.tracks.view),
                       BindEntry { binding: 28, resource: Resource::Sampler(&terrain.tracks.smp) }],
        })?);
    }
    g.sun = Some(dev.create_bind_group(&BindGroupDesc { layout: &pl.sun_layout, entries: &[tex(0, r.shadow.map()), BindEntry { binding: 1, resource: Resource::Sampler(&g.smp_cmp) }] })?);
    g.far = Some(dev.create_bind_group(&BindGroupDesc { layout: &pl.far_layout, entries: &[whole(5, &r.shadow.air.ubo), tex(6, r.shadow.air.noise.view()), BindEntry { binding: 7, resource: Resource::Sampler(&r.shadow.air.rep) },
                                                                                                  tex(8, &r.shadow.far.array), whole(10, &r.shadow.far.ubo)] })?);
    if g.none_pyramid.is_none() {
        let t = dev.create_texture(&TextureDesc { width: 1, height: 1, depth: 1, layers: 1, mips: 1, format: Format::R32Float, usage: TextureUsage::SAMPLED | TextureUsage::COPY_DST, cube: false })?;
        dev.queue().write_texture(&TextureRegion::mip(&t, 0), &[0u8; 4], DataLayout::default(), Layout::Undefined, Layout::Sampled)?;
        g.none_pyramid = Some(dev.create_bind_group(&BindGroupDesc { layout: r.hiz_layout(), entries: &[tex(0, t.view())] })?);
    }
    g.place = place;
    g.render = render;
    g.seen = Some(seen);
    Ok(())
}

// ---------------------------------------------------------------- the renderer's part

/// the layouts and pipelines of plants (made with the first plants a scene of the renderer prepares); the pictures' by variant
/// of the look, motion, holes and sides, each when it is first drawn
pub(crate) struct Pipelines {
    place_layout: BindGroupLayout,
    /// the far shadows' maps and their block, the clouds' (look.wgsl's bindings)
    far_layout: BindGroupLayout,
    draw_layout: BindGroupLayout,
    sun_layout: BindGroupLayout,
    place: ComputePipeline,
    end: ComputePipeline,
    /// [holes]
    shadow: [RenderPipeline; 2],
    /// [variant][moved][holes][double]
    main: [[[[Option<RenderPipeline>; 2]; 2]; 2]; 3],
    draw_pl: PipelineLayout,
    md: Modules,
}

struct Modules {
    cs: [ShaderModule; 2],
    vs: ShaderModule,
    /// fs_plant, fs_plant_moved, fs_plant_split, fs_plant_split_moved
    fs: [ShaderModule; 4],
    shadow: [ShaderModule; 2],
}

const FS: [&str; 4] = ["fs_plant", "fs_plant_moved", "fs_plant_split", "fs_plant_split_moved"];

#[cfg(not(target_arch = "wasm32"))]
fn modules(dev: &Device) -> Result<Modules> {
    let m = |w: &[u32]| ShaderModule::from_spirv(dev, w);
    Ok(Modules { cs: [m(crate::CS_PLANTS_SPV)?, m(crate::CS_PLANTS_END_SPV)?], vs: m(crate::VS_PLANT_SPV)?,
                 fs: [m(crate::FS_PLANT_SPV)?, m(crate::FS_PLANT_MOVED_SPV)?, m(crate::FS_PLANT_SPLIT_SPV)?, m(crate::FS_PLANT_SPLIT_MOVED_SPV)?],
                 shadow: [m(crate::VS_PLANT_SHADOW_SPV)?, m(crate::FS_PLANT_SHADOW_SPV)?] })
}

#[cfg(target_arch = "wasm32")]
fn modules(dev: &Device) -> Result<Modules> {
    let m = ShaderModule::from_wgsl(dev, crate::PLANTS_WGSL)?;
    Ok(Modules { cs: [m.clone(), m.clone()], vs: m.clone(), fs: [m.clone(), m.clone(), m.clone(), m.clone()], shadow: [m.clone(), m] })
}

impl Pipelines {
    fn new(r: &Renderer) -> Result<Pipelines> {
        let dev = &r.dev;
        let md = modules(dev)?;
        let b = |binding, kind, stages| Binding { binding, kind, stages };
        let (cs, v, f) = (Stages::COMPUTE, Stages::VERTEX, Stages::FRAGMENT);
        let place_layout = dev.create_bind_group_layout(&[
            b(0, BindingKind::UniformBuffer, cs),
            b(11, BindingKind::Texture, cs),
            b(12, BindingKind::Texture, cs),
            b(13, BindingKind::UniformBuffer, cs),
            b(15, BindingKind::Texture, cs),
            b(16, BindingKind::UniformBuffer, cs),
            b(17, BindingKind::StorageBufferRead, cs),
            b(18, BindingKind::StorageBuffer, cs),
            b(19, BindingKind::StorageBuffer, cs),
            b(20, BindingKind::StorageBuffer, cs),
            b(21, BindingKind::Texture, cs),
            b(22, BindingKind::Sampler, cs),
            b(24, BindingKind::Texture, cs),
            b(26, BindingKind::StorageBufferRead, cs),
            b(27, BindingKind::Texture, cs),
            b(28, BindingKind::Sampler, cs),
            b(29, BindingKind::StorageBufferRead, cs),
        ])?;
        let draw_layout = dev.create_bind_group_layout(&[
            b(0, BindingKind::UniformBuffer, v | f),
            b(2, BindingKind::UniformBuffer, v | f),
            b(3, BindingKind::StorageBufferRead, f),
            b(5, BindingKind::StorageBufferRead, v),
            b(8, BindingKind::UniformBuffer, v | f),
            b(16, BindingKind::UniformBuffer, v | f),
            b(21, BindingKind::Texture, v),
            b(22, BindingKind::Sampler, v),
            b(23, BindingKind::StorageBufferRead, v),
            b(13, BindingKind::UniformBuffer, v | f),
            b(27, BindingKind::Texture, v | f),
            b(28, BindingKind::Sampler, v | f),
        ])?;
        let sun_layout = dev.create_bind_group_layout(&[b(0, BindingKind::Texture, v), b(1, BindingKind::Sampler, v)])?;
        let far_layout = dev.create_bind_group_layout(&[b(5, BindingKind::UniformBuffer, cs), b(6, BindingKind::Texture, cs), b(7, BindingKind::Sampler, cs), b(8, BindingKind::Texture, cs), b(10, BindingKind::UniformBuffer, cs)])?;
        let place_pl = dev.create_pipeline_layout(&PipelineLayoutDesc { groups: &[&place_layout, r.hiz_layout(), &far_layout], push_constants: 4 })?;
        let draw_pl = dev.create_pipeline_layout(&PipelineLayoutDesc { groups: &[&draw_layout, &r.textures.layout, &sun_layout], push_constants: 4 })?;
        let shadow_pl = dev.create_pipeline_layout(&PipelineLayoutDesc { groups: &[&draw_layout, &r.textures.layout], push_constants: 4 })?;
        let place = dev.create_compute_pipeline(&ComputePipelineDesc { layout: &place_pl, shader: ShaderStage::new(&md.cs[0], "cs_plants") })?;
        let end = dev.create_compute_pipeline(&ComputePipelineDesc { layout: &place_pl, shader: ShaderStage::new(&md.cs[1], "cs_plants_end") })?;
        let shadow = |holes: bool| dev.create_render_pipeline(&RenderPipelineDesc {
            layout: &shadow_pl,
            vertex: ShaderStage::new(&md.shadow[0], "vs_plant_shadow"),
            fragment: holes.then(|| ShaderStage::new(&md.shadow[1], "fs_plant_shadow")),
            buffers: &[],
            topology: Topology::Triangles,
            cull: Cull::None,
            front_cw: false,
            targets: &[],
            depth: Some(DepthState { format: Format::Depth32Float, write: true, compare: Compare::Greater }),
        });
        let shadow = [shadow(false)?, shadow(true)?];
        Ok(Pipelines { place_layout, far_layout, draw_layout, sun_layout, place, end, shadow, main: Default::default(), draw_pl, md })
    }
}

fn variant_index(v: Variant) -> usize {
    match v {
        Variant::Plain => 0,
        Variant::Hdr => 1,
        Variant::Split => 2,
    }
}

impl Renderer {
    fn plant_pipelines(&mut self) -> Result<()> {
        if self.plants.is_none() {
            self.plants = Some(Box::new(Pipelines::new(self)?));
        }
        Ok(())
    }

    /// (Scene::prepare) the pipelines the scene's plants may draw with: all of them with the first frame, also when none is in sight yet (else the frame
    /// in which one comes down to them waits for the driver)
    pub(crate) fn plant_variant(&mut self, p: &Plants, v: Variant, moved: bool) -> Result<()> {
        if p.kinds.is_empty() {
            return Ok(());
        }
        self.plant_pipelines()?;
        let (dev, color, encode) = (self.dev.clone(), self.desc.color, self.desc.encodes_srgb());
        let Some(pl) = self.plants.as_deref_mut() else { return Ok(()) };
        for d in (0..4).map(|k| Draw { holes: k & 1 != 0, double: k & 2 != 0, wide: false }) {
            let at = &mut pl.main[variant_index(v)][moved as usize][d.holes as usize][d.double as usize];
            if at.is_some() {
                continue;
            }
            let k = (v == Variant::Split) as usize * 2 + moved as usize;
            let mut constants: Vec<Constant> = Vec::new();
            if v == Variant::Plain && encode {
                constants.push(Constant { id: 0, value: 1.0 });
            }
            if d.holes {
                constants.push(Constant { id: 2, value: 1.0 });
            }
            let t = |format| ColorTarget { format, blend: None, write_mask: 0xF };
            let mut targets: Vec<ColorTarget> = match v {
                Variant::Plain => vec![t(color)],
                Variant::Hdr => vec![t(Format::Rgba16Float)],
                Variant::Split => vec![t(Format::Rgba16Float); 2],
            };
            if moved {
                targets.push(t(crate::temporal::MOTION));
            }
            *at = Some(dev.create_render_pipeline(&RenderPipelineDesc {
                layout: &pl.draw_pl,
                vertex: ShaderStage::new(&pl.md.vs, "vs_plant"),
                fragment: Some(ShaderStage { module: &pl.md.fs[k], entry: FS[k], constants: &constants }),
                buffers: &[],
                topology: Topology::Triangles,
                cull: if d.double { Cull::None } else { Cull::Back },
                front_cw: false,
                targets: &targets,
                depth: Some(DepthState { format: Format::Depth32Float, write: true, compare: Compare::Greater }),
            })?);
        }
        Ok(())
    }

    /// (record, with the frame's copies) the block, the squares, the lists' numbers
    pub(crate) fn plant_copies<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene) {
        let Some(p) = s.plants.as_deref().filter(|p| p.on) else { return };
        let Some(stage) = &p.gpu.stage[s.slot] else { return };
        e.copy_buffer(stage, 0, &p.gpu.ubo, 0, BLOCK_BYTES);
        let n = p.cells[0].1 + p.cells[1].1;
        e.copy_buffer(stage, BLOCK_BYTES, &p.gpu.cells, 0, n as u64 * CELL_BYTES);
        if p.bed_bytes > 0 {
            e.copy_buffer(stage, BLOCK_BYTES + n as u64 * CELL_BYTES, &p.gpu.beds, 0, p.bed_bytes);
        }
        e.fill_buffer(&p.gpu.counts, 0, p.gpu.counts.size(), 0);
    }

    /// the squares of the shadows (before the cascades' passes) or of the camera (after the pyramid: `hiz`, its levels) into their
    /// lists, the lists into their draws.  Outside a pass; afterwards the caller's barrier from the compute shaders' writes to
    /// the indirect draws and the vertex shaders
    pub(crate) fn plant_place<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene, shadows: bool, hiz: Option<(&'a BindGroup, u32)>) {
        let (Some(p), Some(pl)) = (s.plants.as_deref().filter(|p| p.on), self.plants.as_deref()) else { return };
        let k = shadows as usize;
        let ((first, n), (d0, dn)) = (p.cells[k], p.draws[k]);
        let (Some(g), Some(none), Some(far)) = (p.gpu.place.get(k), &p.gpu.none_pyramid, &p.gpu.far) else { return };
        if n == 0 || dn == 0 {
            return;
        }
        let (pyramid, levels) = hiz.unwrap_or((none, 0));
        e.set_compute_pipeline(&pl.place);
        e.set_bind_group(0, g);
        e.set_bind_group(1, pyramid);
        e.set_bind_group(2, far);
        // (65 535 workgroups at most in a dispatch: far more squares than a view has)
        e.push_constants(0, &[first | levels << 24]);
        e.dispatch(n.min(65_535), 1, 1);
        e.barrier(Access::COMPUTE_WRITE, Access::COMPUTE_READ | Access::COMPUTE_WRITE);
        e.set_compute_pipeline(&pl.end);
        e.set_bind_group(0, g);
        e.set_bind_group(1, pyramid);
        e.set_bind_group(2, far);
        e.push_constants(0, &[d0]);
        e.dispatch(dn.div_ceil(64), 1, 1);
    }

    /// the camera's plants, with the barriers around it: the shadows' passes have read the same buffers, the next pass reads them
    pub(crate) fn plant_place_now<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene, pyramid: Option<&'a crate::hiz::Pyramid>) {
        e.barrier(Access::INDIRECT | Access::GRAPHICS_READ, Access::COMPUTE_READ | Access::COMPUTE_WRITE);
        self.plant_place(e, s, false, pyramid.map(|p| (&p.read, p.levels)));
        e.barrier(Access::COMPUTE_WRITE, Access::INDIRECT | Access::GRAPHICS_READ);
    }

    /// (set_stats) the k-th of the stamps around them
    pub(crate) fn plant_stamp<'a>(&'a self, e: &mut CommandEncoder<'a>, ts: Option<&'a Timestamps>, base: u32, k: u32) {
        if let Some(ts) = ts {
            e.timestamp(ts, base + crate::STAMP_PLANTS + k);
        }
    }

    /// the visibility's layout of the pyramid
    fn hiz_layout(&self) -> &BindGroupLayout {
        &self.hiz_maker.read
    }

    /// (GAME2 engine wave 1) a material's mean colour: its base colour times its texture's last level (linear light); an unknown
    /// material: a middle grey
    pub fn mean_color(&self, id: MaterialId) -> [f32; 3] {
        let Some(c) = self.material_ids.get(id.0).map(|i| self.materials[i]) else { return [0.5; 3] };
        let t = self.material_ids.get(id.0).and_then(|i| self.textures.mean_of(crate::TextureId(self.material_tex[i][0]))).unwrap_or([1.0; 4]);
        [0, 1, 2].map(|k| f32::from_bits(c[k]) * t[k])
    }

    /// (GAME2 engine wave 1) how long the mean of a material's normals is (its normal map's last level; 1 without one)
    pub(crate) fn mean_normal(&self, id: MaterialId) -> f32 {
        let t = self.material_ids.get(id.0).map(|i| self.material_tex[i][2]).and_then(|t| self.textures.mean_of(crate::TextureId(t)));
        t.map_or(1.0, |t| {
            let n = [0, 1, 2].map(|k| (2.0 * t[k] - 1.0) as f64);
            math::sqrt(n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).clamp(0.3, 1.0) as f32
        })
    }

    /// the plants' draws into the running pass: the camera's
    pub(crate) fn draw_plants<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene, v: Variant, moved: bool) {
        let (Some(p), Some(pl)) = (s.plants.as_deref().filter(|p| p.on), self.plants.as_deref()) else { return };
        let (Some(g), Some(sun)) = (p.gpu.render.first(), &p.gpu.sun) else { return };
        let mut bound: Option<(bool, bool)> = None;
        let mut wide = None;
        for i in p.draws[0].0..p.draws[0].0 + p.draws[0].1 {
            let d = p.list[i as usize];
            if bound != Some((d.holes, d.double)) {
                let Some(pipe) = &pl.main[variant_index(v)][moved as usize][d.holes as usize][d.double as usize] else { continue };
                e.set_render_pipeline(pipe);
                e.set_bind_group(0, g);
                e.set_bind_group(1, &self.textures.group);
                e.set_bind_group(2, sun);
                bound = Some((d.holes, d.double));
                wide = None;
            }
            if wide != Some(d.wide) {
                self.bind_indices(e, d.wide);
                wide = Some(d.wide);
            }
            e.push_constants(0, &[i]);
            e.draw_indexed_indirect(&p.gpu.draws, i as u64 * DRAW_BYTES);
        }
    }

    /// the plants' shadows into the running depth pass of cascade k
    pub(crate) fn draw_plant_shadows<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene, k: usize) {
        let (Some(p), Some(pl)) = (s.plants.as_deref().filter(|p| p.on), self.plants.as_deref()) else { return };
        if k >= p.cascades {
            return;
        }
        let Some(g) = p.gpu.render.get(1 + k) else { return };
        let mut bound = None;
        for i in p.draws[1].0..p.draws[1].0 + p.draws[1].1 {
            let d = p.list[i as usize];
            if bound != Some(d.holes) {
                e.set_render_pipeline(&pl.shadow[d.holes as usize]);
                e.set_bind_group(0, g);
                e.set_bind_group(1, &self.textures.group);
                bound = Some(d.holes);
            }
            self.bind_indices(e, d.wide);
            e.push_constants(0, &[i]);
            e.draw_indexed_indirect(&p.gpu.draws, i as u64 * DRAW_BYTES);
        }
    }
}

// ---------------------------------------------------------------- the scene's setters

impl Scene {
    /// (GAME2 engine wave 1) Heather, grass, flowers as fields on the scene's terrain (set_terrain): what grows (at most
    /// PLANT_KINDS_MAX kinds), placed by the GPU around the camera, the same plants at the same places always, thinning out with
    /// the distance and bent by the wind (set_wind, by the scene's time: set_time).  None grow where the terrain is not.  Empty:
    /// no plants.  Invalid for a field out of its range (PlantKind) and a mesh or material the renderer does not have
    pub fn set_plants(&mut self, kinds: &[PlantKind]) -> Result<()> {
        if kinds.len() > PLANT_KINDS_MAX {
            return Err(GpuError::Invalid("Scene::set_plants: too many kinds"));
        }
        for k in kinds {
            k.check()?;
        }
        // (their meshes and materials are used: they cannot be removed meanwhile)
        let mut taken: Vec<(MeshId, MaterialId)> = Vec::new();
        for &(mesh, material) in kinds.iter().flat_map(|k| &k.levels).flat_map(|l| &l.parts) {
            if let Err(e) = self.use_for_plants(mesh, material) {
                for (m, t) in taken {
                    self.unuse_for_plants(m, t);
                }
                return Err(e);
            }
            taken.push((mesh, material));
        }
        let old: Vec<(MeshId, MaterialId)> = self.plants.iter().flat_map(|p| &p.kinds).flat_map(|k| &k.levels).flat_map(|l| l.parts.iter().copied()).collect();
        for (m, t) in old {
            self.unuse_for_plants(m, t);
        }
        if let Some(p) = self.plants_mut(!kinds.is_empty())? {
            p.kinds = kinds.to_vec();
        }
        Ok(())
    }

    /// (GAME2, the region) the fields the kinds with rows grow in (PlantKind::rows, PlantBed): all of them at once, from the next frame on; they need only be
    /// those within the kinds' reach.  The same bed always has the same plants.  Invalid for one out of its range
    pub fn set_plant_beds(&mut self, beds: &[PlantBed]) -> Result<()> {
        for b in beds {
            b.check()?;
        }
        if let Some(p) = self.plants_mut(!beds.is_empty())? {
            p.beds = beds.iter().map(|b| {
                let edges = b.edges();
                let (mut min, mut max) = ([f64::MAX; 2], [f64::MIN; 2]);
                for c in &b.corners {
                    let q = b.frame(*c);
                    for k in 0..2 {
                        (min[k], max[k]) = (min[k].min(q[k]), max[k].max(q[k]));
                    }
                }
                Bed { of: b.clone(), edges, min, max }
            }).collect();
            p.gpu.beds_new = true;
        }
        Ok(())
    }

    /// the last prepare has plants to place and draw
    pub(crate) fn plants_on(&self) -> bool {
        self.plants.as_deref().is_some_and(|p| p.on)
    }

    /// (GAME2, the region) so many of them close over the ground in the view that it is worth drawing them before it (hdr.rs)
    pub(crate) fn plants_close(&self) -> bool {
        self.plants.as_deref().is_some_and(|p| p.on && p.close >= 48)
    }

    pub fn plants(&self) -> &[PlantKind] {
        self.plants.as_deref().map_or(&[], |p| &p.kinds)
    }

    /// (GAME2 engine wave 1) how many of them a GPU affords (0 ..= 1; 1 at first; Quality::plants): the distances up to which all of them
    /// stand and up to which there are any, times this
    pub fn set_plant_share(&mut self, share: f32) -> Result<()> {
        let share = if share.is_finite() { share.clamp(0.0, 1.0) } else { 0.0 };
        if let Some(p) = self.plants_mut(share != 1.0)? {
            p.share = share;
        }
        Ok(())
    }

    /// (GAME2 engine wave 1) Where they grow and where they lie flat (PlantMask: concrete, houses, dug earth, the tracks of
    /// vehicles); None: everywhere.  Invalid for more than 8192 samples a side or a number of them that does not fit
    pub fn set_plant_mask(&mut self, mask: Option<&PlantMask>) -> Result<()> {
        let made = match mask {
            Some(m) => {
                if !(1..=8192).contains(&m.width) || !(1..=8192).contains(&m.height) || m.samples.len() != m.width as usize * m.height as usize || !(m.spacing.is_finite() && m.spacing > 0.0)
                    || !m.min.iter().all(|v| v.is_finite())
                {
                    return Err(GpuError::Invalid("Scene::set_plant_mask: 1 ..= 8192 samples a side, as many as it says, a spacing above 0"));
                }
                let dev = self.device().clone();
                let tex = dev.create_texture(&TextureDesc { width: m.width, height: m.height, depth: 1, layers: 1, mips: 1, format: Format::Rg8Unorm, usage: TextureUsage::SAMPLED | TextureUsage::COPY_DST,
                                                            cube: false })?;
                dev.queue().write_texture(&TextureRegion::mip(&tex, 0), bytes_of(m.samples), DataLayout::default(), Layout::Undefined, Layout::Sampled)?;
                Some(Mask { tex, min: m.min, spacing: m.spacing, size: [m.width, m.height] })
            }
            None => None,
        };
        if let Some(p) = self.plants_mut(made.is_some())? {
            p.mask = made;
            p.generation += 1;
        }
        Ok(())
    }

    /// (GAME2 engine wave 1) new samples for a rectangle of the mask (`at`: its first sample, row by row): earth dug, a track
    /// driven.  The next frame shows it.  Invalid without a mask and for a rectangle that does not lie in it
    pub fn update_plant_mask(&mut self, at: [u32; 2], size: [u32; 2], samples: &[[u8; 2]]) -> Result<()> {
        let dev = self.device().clone();
        let Some(m) = self.plants.as_deref().and_then(|p| p.mask.as_ref()) else { return Err(GpuError::Invalid("Scene::update_plant_mask: no mask")) };
        let fits = |k: usize| size[k] > 0 && at[k].checked_add(size[k]).is_some_and(|e| e <= m.size[k]);
        if !fits(0) || !fits(1) || samples.len() != size[0] as usize * size[1] as usize {
            return Err(GpuError::Invalid("Scene::update_plant_mask: a rectangle within the mask, with its samples"));
        }
        let region = TextureRegion { texture: &m.tex, mip: 0, origin: [at[0], at[1], 0], size: [size[0], size[1], 1], base_layer: 0, layers: 1 };
        dev.queue().write_texture(&region, bytes_of(samples), DataLayout::default(), Layout::Sampled, Layout::Sampled)
    }

    /// (GAME2 engine wave 1) what the last prepare asked the GPU to place
    pub fn plant_stats(&self) -> PlantStats {
        self.plants.as_deref().map_or(PlantStats::default(), |p| p.stats)
    }

    /// (tests) the GPU's plants (64 bytes each: f32 x, y, z relative to the origin, scale; u32: cos and sin of its turn (snorm16),
    /// the slope's normal (snorm16 x, z), the wind's bend now and in the last frame (f16 x, z), its colour with the cross-fade's
    /// byte, the ground's colour, state, the clouds' light (f32), its breadth (f16 x, z), how it leans (snorm16 x, z), 0, 0), the draws
    /// (DrawIndexedIndirect), and per draw its first plant, kind, level (the last one: the shadows')
    #[allow(clippy::type_complexity)]
    pub fn plant_buffers(&self) -> Option<(&Buffer, &Buffer, Vec<(u32, u32, u32)>)> {
        let p = self.plants.as_deref().filter(|p| p.on)?;
        let mut of = Vec::new();
        for w in &p.firsts {
            of.push((w[0], w[2], w[3] - w[2] * LISTS_A_KIND as u32));
        }
        Some((&p.gpu.plants, &p.gpu.draws, of))
    }
}

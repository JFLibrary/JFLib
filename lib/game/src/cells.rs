// cells -- (GAME2 wave 3a, G7j) a large world in square cells that are loaded around the player and dropped behind
// him, and a drawing origin that follows the camera (docs/GAMECORE.md "Zellen und Nachladen")
//
//   CellId, Grid       cell (x, z) covers x * size <= X < (x + 1) * size and the same along Z (128 m unless set; any
//                      height); cell_of, origin, distance (horizontal, to the cell's square), cells_within
//   Origin             where the GPU's coordinates start: world positions stay f64 (Pose), the drawing origin moves in
//                      whole steps (512 m unless set) once the eye is more than a step away on an axis, and update()
//                      says so with a Rebase (from, to); what the GPU sees is relative to it (relative() -> f32)
//   Streamer           the cells of a Pack (cellfile.rs) around one or more focus points: within load_radius they are
//                      loaded, beyond unload_radius (larger: hysteresis) dropped, in between kept; loads start nearest
//                      first, a few per update; decoded on lib/game's Assets (Loading::Background: worker threads,
//                      Frames: in update) into a Cell, the collision meshes built there too; handed over nearest first
//                      within a budget per update (cells and triangles) -> CellEvent::Show / Hide / Failed
//   Cell               a decoded cell (the Asset): its CellData and its static colliders as physics shapes (a version-2
//                      file's meshes from their stored trees, not built)
//   CellColliders      a shown cell's colliders into a physics::World and out again on Hide; bodies of other cells and
//                      the rest of the world are not touched (World::add / remove change no other body's results)
//   (GAME2 before wave 5, S31) Streamer::set_retry_failed(n): a cell that failed is read again n updates later while it
//                      stays in reach (a file that was not readable for a moment); Streamer::cell_mut and
//                      Cell::release_meshes: the CPU copy of a shown cell's meshes freed once a scene has them on the GPU
//
// Nothing here moves physics: positions stay f64 in the world's frame, a collider sits at its cell's origin with its
// f32 vertices relative to it (the same precision everywhere in the world), and a Rebase only tells what the GPU sees.
// So a figure walks the same bits across cell borders and rebases as in one world that holds every cell at once
// (gametest's group cells).  Deterministic as the rest of lib/game; with Loading::Background only the update a cell
// becomes Ready in depends on the machine: a game keeps its simulation waiting while ready_around(p, r) is false.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use physics::math::sqrt;
use physics::{BodyId, Iso, Quat, Shape, TriMesh, Vec3};

use crate::assets::{Asset, AssetId, Assets, Change, Handle, Loading, State};
use crate::cellfile::{CellData, CellMesh, ColliderShape, FormatError, Pack, PackCell, cell_path};

/// a cell's side unless set (metres; docs/GAMECORE.md: why 128)
pub const CELL_SIZE: f64 = 128.0;
/// the drawing origin's step unless set (metres): the same as game_render3d's ORIGIN_STEP
pub const ORIGIN_STEP: f64 = 512.0;

/// a cell: its column (x) and row (z); ordered by x, then z
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct CellId {
    pub x: i32,
    pub z: i32,
}

impl CellId {
    pub const fn new(x: i32, z: i32) -> CellId {
        CellId { x, z }
    }

    /// the cell as one number (physics::World's user value of its colliders): x in the high 32 bits, z in the low
    pub const fn key(self) -> u64 {
        (self.x as u32 as u64) << 32 | self.z as u32 as u64
    }

    /// the cell of a key
    pub const fn from_key(k: u64) -> CellId {
        CellId { x: (k >> 32) as u32 as i32, z: k as u32 as i32 }
    }
}

/// x rounded down to a whole number, as i32 (beyond its range: its end)
fn floor_i32(x: f64) -> i32 {
    if x.is_nan() {
        return 0;
    }
    if x >= i32::MAX as f64 {
        return i32::MAX;
    }
    if x <= i32::MIN as f64 {
        return i32::MIN;
    }
    let t = x as i64;
    (if (t as f64) > x { t - 1 } else { t }) as i32
}

/// the square cells of a world (see the module header)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    size: f64,
}

impl Default for Grid {
    fn default() -> Grid {
        Grid { size: CELL_SIZE }
    }
}

impl Grid {
    /// cells of `size` metres (None unless finite and positive; a power of two keeps origins exact)
    pub fn new(size: f64) -> Option<Grid> {
        (size.is_finite() && size > 0.0).then_some(Grid { size })
    }

    /// a cell's side
    pub fn size(&self) -> f64 {
        self.size
    }

    /// the cell a point lies in (its x and z)
    pub fn cell_of(&self, p: Vec3) -> CellId {
        CellId::new(floor_i32(p.x / self.size), floor_i32(p.z / self.size))
    }

    /// the corner the cell's positions are relative to: (x * size, 0, z * size)
    pub fn origin(&self, id: CellId) -> Vec3 {
        Vec3::new(id.x as f64 * self.size, 0.0, id.z as f64 * self.size)
    }

    /// the squared horizontal distance from p to the cell's square (0 inside it)
    pub fn distance_sq(&self, id: CellId, p: Vec3) -> f64 {
        let (x0, z0) = (id.x as f64 * self.size, id.z as f64 * self.size);
        let (x1, z1) = (x0 + self.size, z0 + self.size);
        let dx = if p.x < x0 { x0 - p.x } else if p.x > x1 { p.x - x1 } else { 0.0 };
        let dz = if p.z < z0 { z0 - p.z } else if p.z > z1 { p.z - z1 } else { 0.0 };
        dx * dx + dz * dz
    }

    /// the horizontal distance from p to the cell's square (0 inside it)
    pub fn distance(&self, id: CellId, p: Vec3) -> f64 {
        sqrt(self.distance_sq(id, p))
    }

    /// the cells whose square comes within r of p (horizontally), by id
    pub fn cells_within(&self, p: Vec3, r: f64) -> Vec<CellId> {
        let mut out = Vec::new();
        if !(r >= 0.0) || !p.is_finite() {
            return out;
        }
        let lo = self.cell_of(Vec3::new(p.x - r, 0.0, p.z - r));
        let hi = self.cell_of(Vec3::new(p.x + r, 0.0, p.z + r));
        let r2 = r * r;
        let mut x = lo.x;
        loop {
            let mut z = lo.z;
            loop {
                let id = CellId::new(x, z);
                if self.distance_sq(id, p) <= r2 {
                    out.push(id);
                }
                if z == hi.z {
                    break;
                }
                z += 1;
            }
            if x == hi.x {
                break;
            }
            x += 1;
        }
        out
    }
}

// ---------------------------------------------------------------- the drawing origin

/// the drawing origin moved (Origin::update): what was relative to `from` is relative to `to` now (to - from is a
/// whole number of steps on each axis)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rebase {
    pub from: Vec3,
    pub to: Vec3,
}

/// where the GPU's coordinates start (see the module header)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Origin {
    at: Vec3,
    step: f64,
    rebases: u64,
}

impl Default for Origin {
    fn default() -> Origin {
        Origin::new(ORIGIN_STEP)
    }
}

/// x rounded to the nearest whole number, halves away from 0 (as game_render3d's Bridge::follow)
fn round(x: f64) -> f64 {
    if !(x.abs() < 4.0e15) {
        return x;
    }
    let t = x as i64 as f64;
    let d = x - t;
    if d >= 0.5 {
        t + 1.0
    } else if d <= -0.5 {
        t - 1.0
    } else {
        t
    }
}

impl Origin {
    /// at the world's origin, moving in steps of `step` metres (at least 1; a power of two keeps every multiple exact)
    pub fn new(step: f64) -> Origin {
        let step = if step.is_finite() && step >= 1.0 { step } else { ORIGIN_STEP };
        Origin { at: Vec3::ZERO, step, rebases: 0 }
    }

    /// where it is
    pub fn at(&self) -> Vec3 {
        self.at
    }

    /// its step
    pub fn step(&self) -> f64 {
        self.step
    }

    /// how often it moved
    pub fn rebases(&self) -> u64 {
        self.rebases
    }

    /// p rounded to the step on each axis
    pub fn snap(&self, p: Vec3) -> Vec3 {
        let s = self.step;
        Vec3::new(round(p.x / s) * s, round(p.y / s) * s, round(p.z / s) * s)
    }

    /// the eye this frame: once it is more than a step from the origin on an axis, the origin moves to the eye rounded to
    /// the step -> the Rebase (as game_render3d's Bridge::follow decides for a render3d scene)
    pub fn update(&mut self, eye: Vec3) -> Option<Rebase> {
        if !eye.is_finite() {
            return None;
        }
        let d = (eye - self.at).abs();
        if d.x <= self.step && d.y <= self.step && d.z <= self.step {
            return None;
        }
        Some(self.set(eye))
    }

    /// move it to p rounded to the step (a teleport, a loaded game) -> the Rebase
    pub fn set(&mut self, p: Vec3) -> Rebase {
        let from = self.at;
        self.at = self.snap(p);
        if self.at != from {
            self.rebases += 1;
        }
        Rebase { from, to: self.at }
    }

    /// a world position as the GPU sees it: relative to the origin, in f32
    pub fn relative(&self, p: Vec3) -> [f32; 3] {
        [(p.x - self.at.x) as f32, (p.y - self.at.y) as f32, (p.z - self.at.z) as f32]
    }
}

// ---------------------------------------------------------------- a decoded cell

/// a static collider of a decoded cell: its shape (a mesh's tree built while decoding), where it is in the world, its
/// layers
#[derive(Clone, Debug)]
pub struct CellBody {
    pub shape: Shape,
    pub iso: Iso,
    pub layers: u32,
}

/// a decoded cell (the Asset of a cell file): its data (the colliders' raw data left out: they are `bodies`) and its
/// colliders ready for a physics::World
#[derive(Clone, Debug)]
pub struct Cell {
    pub data: CellData,
    pub bodies: Vec<CellBody>,
    /// the file's bytes
    pub file_bytes: usize,
}

impl Cell {
    /// a cell's data -> its bodies built (a mesh's tree, its edges as the file gives them), the raw collider data dropped
    pub fn build(data: CellData, file_bytes: usize) -> Result<Cell, FormatError> {
        Cell::build_with_trees(data, Vec::new(), file_bytes)
    }

    /// (GAME2 round after wave 4) a cell's data and the meshes CellData::decode_with_trees made from the trees its file
    /// stores (per collider; None or missing: built here as Cell::build does) -> its bodies, the raw collider data dropped.
    /// A mesh from its tree is the one Cell::build makes, bit for bit, without building it (a compact cell's collision in
    /// linear time)
    pub fn build_with_trees(mut data: CellData, trees: Vec<Option<TriMesh>>, file_bytes: usize) -> Result<Cell, FormatError> {
        let o = Vec3::from(data.origin());
        let mut bodies = Vec::with_capacity(data.colliders.len());
        let mut trees = trees.into_iter();
        for c in &mut data.colliders {
            let rot = Quat::new(c.rot[0], c.rot[1], c.rot[2], c.rot[3]);
            let iso = Iso::new(o + Vec3::from(c.pos), rot);
            let given = trees.next().flatten();
            let shape = match (&mut c.shape, given) {
                (ColliderShape::Mesh { positions, indices, flags }, Some(m)) => {
                    *positions = Vec::new();
                    *indices = Vec::new();
                    *flags = Vec::new();
                    Shape::mesh(m)
                }
                (ColliderShape::Mesh { positions, indices, flags }, None) => {
                    let opt = physics::MeshOptions::default();
                    let m = if flags.is_empty() { TriMesh::with_options(positions, indices, &opt) } else { TriMesh::with_edge_flags(positions, indices, flags, &opt) };
                    let m = m.map_err(|e| FormatError::Invalid(alloc::format!("a collision mesh: {e:?}")))?;
                    *positions = Vec::new();
                    *indices = Vec::new();
                    *flags = Vec::new();
                    Shape::mesh(m)
                }
                (ColliderShape::Box { half }, _) => Shape::cuboid(Vec3::from(*half)),
            };
            bodies.push(CellBody { shape, iso, layers: c.layers });
        }
        Ok(Cell { data, bodies, file_bytes })
    }

    /// the bytes it holds in memory: its meshes' vectors and its colliders (a mesh's vertices, triangles and tree)
    pub fn memory_bytes(&self) -> usize {
        let mut n = core::mem::size_of::<Cell>();
        for m in &self.data.meshes {
            n += m.positions.capacity() * 12 + m.normals.capacity() * 12 + m.uvs.capacity() * 8 + m.indices.capacity() * 4;
        }
        n += self.data.instances.capacity() * core::mem::size_of::<crate::cellfile::CellInstance>();
        for b in &self.bodies {
            n += core::mem::size_of::<CellBody>();
            if let Shape::Mesh(m) = &b.shape {
                n += m.memory_bytes();
            }
        }
        n
    }

    /// (GAME2 before wave 5, S31) the CPU copy of its meshes freed (once a scene has put them on the GPU: game_render3d's
    /// CellScene::release_meshes): data.meshes becomes empty, the instances, the colliders (bodies) and the file's size stay
    /// -> the bytes the meshes' vectors held.  A dense cell of game 2's town held about half of its memory in them (the other
    /// half is its collision).  After this the cell cannot be put into a scene again from its data: a scene that needs its
    /// meshes again (a new device) reads its file anew (CellScene does).  Its data's bounds() and counts() no longer see the
    /// meshes; the pack's PackCell has both as the bake wrote them
    pub fn release_meshes(&mut self) -> usize {
        let (meshes, n) = self.take_meshes();
        drop(meshes);
        n
    }

    /// (S31) release_meshes without the freeing: the meshes taken out of the cell, for the caller to drop where it likes
    /// (Streamer::release_meshes on a worker thread) -> them and the bytes their vectors hold
    pub fn take_meshes(&mut self) -> (Vec<CellMesh>, usize) {
        let n = self.data.meshes.iter().map(|m| m.positions.capacity() * 12 + m.normals.capacity() * 12 + m.uvs.capacity() * 8 + m.indices.capacity() * 4).sum();
        (core::mem::take(&mut self.data.meshes), n)
    }

    /// (S31) its meshes were freed (release_meshes): it has instances, but no meshes for them
    pub fn meshes_released(&self) -> bool {
        self.data.meshes.is_empty() && !self.data.instances.is_empty()
    }
}

impl Asset for Cell {
    fn decode(bytes: &[u8], _files: &mut dyn FnMut(&str) -> Option<Vec<u8>>) -> Result<Cell, String> {
        // (a version-2 file's colliders come with their trees: nothing to build)
        let (data, trees) = CellData::decode_with_trees(bytes).map_err(|e| alloc::format!("{e}"))?;
        Cell::build_with_trees(data, trees, bytes.len()).map_err(|e| alloc::format!("{e}"))
    }
}

// ---------------------------------------------------------------- the streamer

/// how far around the focus points cells are kept and how fast they come (metres, per update)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StreamParams {
    /// a cell whose square comes within this of a focus point is loaded
    pub load_radius: f64,
    /// a loaded cell farther than this from every focus point is dropped (at least load_radius: in between a cell stays
    /// as it is, so walking along a border does not load and drop the same cells again and again)
    pub unload_radius: f64,
    /// loads started per update, nearest first
    pub requests_per_update: u32,
    /// cells handed over per update (Show), nearest first; at least one when one is ready
    pub shows_per_update: u32,
    /// and the triangles they may bring (their instances' and colliders'): the next cell waits for the next update once
    /// this is reached (the first always goes)
    pub show_triangles: u64,
}

impl Default for StreamParams {
    /// load within 320 m, drop beyond 448 m (one cell of 128 m more), 4 loads and 2 cells (at most 600 000 triangles)
    /// per update
    fn default() -> StreamParams {
        StreamParams { load_radius: 320.0, unload_radius: 448.0, requests_per_update: 4, shows_per_update: 2, show_triangles: 600_000 }
    }
}

/// where a cell of the streamer is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellState {
    /// its file is read and decoded
    Loading,
    /// decoded, waiting to be handed over
    Ready,
    /// handed over (Show): its colliders and instances belong in the world
    Live,
    /// not read or not decoded (Failed): it stays so until it is dropped
    Failed,
}

/// what an update asks of the caller
#[derive(Clone, Debug, PartialEq)]
pub enum CellEvent {
    /// the cell is ready: put its colliders into the physics world and its instances into the scene (Streamer::cell)
    Show(CellId),
    /// the cell goes: take them out (its data may be gone after the next update)
    Hide(CellId),
    /// the cell's file could not be read or decoded
    Failed(CellId, String),
}

/// what a streamer did so far and holds now
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StreamStats {
    pub loading: u32,
    pub ready: u32,
    pub live: u32,
    pub failed: u32,
    /// loads started, cells shown, hidden, failed so far
    pub requested: u64,
    pub shown: u64,
    pub hidden: u64,
    pub failures: u64,
    /// the bytes of the cell files decoded so far
    pub bytes_read: u64,
}

struct Slot {
    handle: Handle<Cell>,
    state: CellState,
    /// the squared distance to the nearest focus point at the last update
    near: f64,
    /// (GAME2 before wave 5, S31) the update in which it failed last (set_retry_failed)
    failed_at: u64,
}

/// the cells of a world around focus points (see the module header)
pub struct Streamer {
    grid: Grid,
    params: StreamParams,
    /// the pack's folder, with its slash
    base: String,
    /// the cells the pack lists
    listed: BTreeMap<CellId, PackCell>,
    assets: Assets<Cell>,
    slots: BTreeMap<CellId, Slot>,
    stats: StreamStats,
    /// what wait_loaded took from the store, for the next update
    pending: Vec<Change>,
    /// (GAME2 before wave 5, S31) updates so far; a failed cell in reach is read again after this many updates (0: never)
    updates: u64,
    retry_after: u32,
}

impl Streamer {
    /// the cells of `pack`, whose files lie in `base` (a folder of the VFS: app://, data://, mem://, a path; cells/X_Z.cell
    /// beside the pack), decoded as `mode` says
    pub fn new(pack: &Pack, base: &str, params: StreamParams, mode: Loading) -> Streamer {
        let mut base = String::from(base);
        if !base.is_empty() && !base.ends_with('/') && !base.ends_with('\\') {
            base.push('/');
        }
        let mut params = params;
        if !(params.unload_radius >= params.load_radius) {
            params.unload_radius = params.load_radius;
        }
        Streamer {
            grid: Grid::new(pack.cell_size).unwrap_or_default(),
            params,
            base,
            listed: pack.cells.iter().map(|c| (c.id, *c)).collect(),
            assets: Assets::new(mode),
            slots: BTreeMap::new(),
            stats: StreamStats::default(),
            pending: Vec::new(),
            updates: 0,
            retry_after: 0,
        }
    }

    /// (GAME2 before wave 5, S31) a cell that failed (its file not readable now, its decode refused) is read again `updates`
    /// updates after its failure while it stays within reach, and reports Failed again when that fails too; 0, the default:
    /// as before, it stays failed until it is dropped.  A failure can pass: plat::read_file gives None when the memory for
    /// the file is not there at the moment (a probe reservation; a dense cell of game 2's town is a file of 20 MB), or the
    /// file is held by another program; a flight over the town then lost every dense cell for the whole of its pass
    /// (docs/GAME2.md, "Vor Welle 5: die ganze Stadt")
    pub fn set_retry_failed(&mut self, updates: u32) {
        self.retry_after = updates;
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    pub fn params(&self) -> &StreamParams {
        &self.params
    }

    /// change the radii and budgets (they act from the next update)
    pub fn set_params(&mut self, p: StreamParams) {
        self.params = p;
        if !(self.params.unload_radius >= self.params.load_radius) {
            self.params.unload_radius = self.params.load_radius;
        }
    }

    /// (GAME2 before wave 5) with Background loading, a dropped cell's data (its meshes and colliders, up to 300 MB for a
    /// dense cell of game 2's town) is freed on a worker thread, not in the update that drops it (Assets::set_drop_off_thread;
    /// false, the default: in update)
    pub fn set_drop_off_thread(&mut self, on: bool) {
        self.assets.set_drop_off_thread(on);
    }

    /// whether the pack lists a cell
    pub fn is_listed(&self, id: CellId) -> bool {
        self.listed.contains_key(&id)
    }

    /// the squared distance from the nearest focus point (inf without any)
    fn nearest(&self, id: CellId, foci: &[Vec3]) -> f64 {
        foci.iter().map(|&p| self.grid.distance_sq(id, p)).fold(f64::INFINITY, |a, b| if b < a { b } else { a })
    }

    /// once a frame (or a tick): drop what is beyond unload_radius of every focus point, start loads within load_radius,
    /// take decodes that finished, hand over what is ready within the budget -> what the caller must do, in this order
    pub fn update(&mut self, foci: &[Vec3]) -> Vec<CellEvent> {
        let mut out = Vec::new();
        self.updates += 1;
        let (load2, unload2) = (self.params.load_radius * self.params.load_radius, self.params.unload_radius * self.params.unload_radius);
        // ---- drop: beyond unload_radius of every focus point (a live one is hidden)
        let ids: Vec<CellId> = self.slots.keys().copied().collect();
        for id in ids {
            let near = self.nearest(id, foci);
            if near > unload2 {
                if let Some(s) = self.slots.remove(&id) {
                    if s.state == CellState::Live {
                        out.push(CellEvent::Hide(id));
                        self.stats.hidden += 1;
                    }
                }
            } else if let Some(s) = self.slots.get_mut(&id) {
                s.near = near;
            }
        }
        // ---- (S31) read a failed cell again, retry_after updates after its failure (set_retry_failed)
        if self.retry_after > 0 {
            let (n, after) = (self.updates, self.retry_after as u64);
            for s in self.slots.values_mut() {
                if s.state == CellState::Failed && n.saturating_sub(s.failed_at) >= after {
                    self.assets.reload(&s.handle);
                    if self.assets.state(&s.handle) == State::Loading {
                        s.state = CellState::Loading;
                        self.stats.requested += 1;
                    }
                }
            }
        }
        // ---- load: the listed cells within load_radius without a slot, nearest first
        let mut want: Vec<(f64, CellId)> = Vec::new();
        for &p in foci {
            for id in self.grid.cells_within(p, self.params.load_radius) {
                if self.listed.contains_key(&id) && !self.slots.contains_key(&id) && !want.iter().any(|w| w.1 == id) {
                    let near = self.nearest(id, foci);
                    if near <= load2 {
                        want.push((near, id));
                    }
                }
            }
        }
        want.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for &(near, id) in want.iter().take(self.params.requests_per_update as usize) {
            let handle = self.assets.load(&alloc::format!("{}{}", self.base, cell_path(id)));
            // (a load of a path still held while it lingers takes it as it is)
            let state = match self.assets.state(&handle) {
                State::Ready => CellState::Ready,
                State::Failed => CellState::Failed,
                State::Loading => CellState::Loading,
            };
            self.slots.insert(id, Slot { handle, state, near, failed_at: self.updates });
            self.stats.requested += 1;
        }
        // ---- decodes that finished
        let mut changes = core::mem::take(&mut self.pending);
        changes.extend(self.assets.update());
        for c in changes {
            let (aid, ok) = match c {
                Change::Ready(a) => (a, true),
                Change::Failed(a) => (a, false),
                Change::Unloaded(_) => continue,
            };
            let Some((&id, s)) = self.slots.iter_mut().find(|(_, s)| s.handle.id() == aid) else { continue };
            if s.state != CellState::Loading {
                continue;
            }
            if ok {
                s.state = CellState::Ready;
                if let Some(c) = self.assets.get(&s.handle) {
                    self.stats.bytes_read += c.file_bytes as u64;
                }
            } else {
                s.state = CellState::Failed;
                s.failed_at = self.updates;
                self.stats.failures += 1;
                out.push(CellEvent::Failed(id, String::from(self.assets.error(&s.handle).unwrap_or("failed"))));
            }
        }
        // ---- hand over: the ready ones, nearest first, within the budget (the first always)
        let mut ready: Vec<(f64, CellId)> = self.slots.iter().filter(|(_, s)| s.state == CellState::Ready).map(|(&id, s)| (s.near, id)).collect();
        ready.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let (mut n, mut tris) = (0u32, 0u64);
        for (_, id) in ready {
            let t = self.listed.get(&id).map_or(0, |c| c.counts.instance_triangles + c.counts.collision_triangles);
            if n > 0 && (n >= self.params.shows_per_update || tris + t > self.params.show_triangles) {
                break;
            }
            if let Some(s) = self.slots.get_mut(&id) {
                s.state = CellState::Live;
            }
            out.push(CellEvent::Show(id));
            self.stats.shown += 1;
            n += 1;
            tris += t;
        }
        out
    }

    /// a decoded cell (Ready or Live)
    pub fn cell(&self, id: CellId) -> Option<&Cell> {
        self.slots.get(&id).and_then(|s| self.assets.get(&s.handle))
    }

    /// (GAME2 before wave 5, S31) a decoded cell to change in place (Cell::release_meshes once a scene has its meshes)
    pub fn cell_mut(&mut self, id: CellId) -> Option<&mut Cell> {
        let s = self.slots.get(&id)?;
        self.assets.get_mut(&s.handle)
    }

    /// (S31) Cell::release_meshes of a held cell, its vectors freed on a worker thread when set_drop_off_thread is on (with
    /// Background loading), else here -> the bytes freed (0: not held).  A dense cell of game 2's town with its levels of
    /// detail has some 200 MB of meshes: freeing them in the frame that put it into the scene took 50 to 100 ms
    pub fn release_meshes(&mut self, id: CellId) -> usize {
        let off = self.assets.drops_off_thread();
        let Some(c) = self.cell_mut(id) else { return 0 };
        let (meshes, n) = c.take_meshes();
        if off && !meshes.is_empty() {
            drop(plat::task::spawn_blocking(move || drop(meshes)));
        } else {
            drop(meshes);
        }
        n
    }

    /// where a cell is (None: not held)
    pub fn state(&self, id: CellId) -> Option<CellState> {
        self.slots.get(&id).map(|s| s.state)
    }

    /// the cells handed over, by id
    pub fn live(&self) -> Vec<CellId> {
        self.slots.iter().filter(|(_, s)| s.state == CellState::Live).map(|(&id, _)| id).collect()
    }

    /// every cell the pack lists within r of p is live: the figure at p has its ground and walls (a game holds its
    /// simulation while this is false, a loading screen; a cell that failed keeps it false)
    pub fn ready_around(&self, p: Vec3, r: f64) -> bool {
        self.grid.cells_within(p, r).iter().filter(|id| self.listed.contains_key(id)).all(|id| self.state(*id) == Some(CellState::Live))
    }

    /// what it holds now and did so far
    pub fn stats(&self) -> StreamStats {
        let mut s = self.stats;
        s.loading = 0;
        s.ready = 0;
        s.live = 0;
        s.failed = 0;
        for slot in self.slots.values() {
            match slot.state {
                CellState::Loading => s.loading += 1,
                CellState::Ready => s.ready += 1,
                CellState::Live => s.live += 1,
                CellState::Failed => s.failed += 1,
            }
        }
        s
    }

    /// Background: wait until no cell is loading (at most timeout_us; tests, a loading screen) -> none is.  The cells
    /// that became ready meanwhile are handed over by the next updates as usual
    pub fn wait_loaded(&mut self, timeout_us: u64) -> bool {
        let mut changes = Vec::new();
        let ok = self.assets.wait_idle(timeout_us, &mut changes);
        self.pending.extend(changes);
        ok
    }

    /// the asset store of the cells (its stats: what is decoded and held)
    pub fn assets(&self) -> &Assets<Cell> {
        &self.assets
    }

    /// the id of a cell's asset (None: not held)
    pub fn asset_of(&self, id: CellId) -> Option<AssetId> {
        self.slots.get(&id).map(|s| s.handle.id())
    }
}

// ---------------------------------------------------------------- the colliders of shown cells

/// where a cell's colliders go: a physics::World (the queries, the character controller) or a physics::Simulation (rigid
/// bodies: a collider becomes a fixed body there)
pub trait StaticBodies {
    /// a static body -> its id (None: refused)
    fn add_static(&mut self, shape: Shape, iso: Iso, layers: u32, user: u64) -> Option<BodyId>;
    /// a body out again -> it was there
    fn remove_static(&mut self, id: BodyId) -> bool;
}

impl StaticBodies for physics::World {
    fn add_static(&mut self, shape: Shape, iso: Iso, layers: u32, user: u64) -> Option<BodyId> {
        let id = self.add_with_layers(shape, iso, layers);
        self.set_user(id, user);
        Some(id)
    }

    fn remove_static(&mut self, id: BodyId) -> bool {
        self.remove(id).is_some()
    }
}

impl StaticBodies for physics::Simulation {
    fn add_static(&mut self, shape: Shape, iso: Iso, layers: u32, user: u64) -> Option<BodyId> {
        self.add(physics::RigidBody::fixed(shape, iso).with_layers(layers, u32::MAX).with_user(user)).ok()
    }

    fn remove_static(&mut self, id: BodyId) -> bool {
        self.remove(id)
    }
}

/// the colliders of the shown cells in a physics::World or Simulation (see the module header)
#[derive(Clone, Debug, Default)]
pub struct CellColliders {
    bodies: BTreeMap<CellId, Vec<BodyId>>,
}

impl CellColliders {
    pub fn new() -> CellColliders {
        CellColliders::default()
    }

    /// a cell's colliders into the world (static bodies at their place, in their layers, the cell's key as their user
    /// value) -> how many; a cell already in is left as it is (0)
    pub fn add(&mut self, id: CellId, cell: &Cell, world: &mut dyn StaticBodies) -> usize {
        if self.bodies.contains_key(&id) {
            return 0;
        }
        let mut ids = Vec::with_capacity(cell.bodies.len());
        for b in &cell.bodies {
            if let Some(bid) = world.add_static(b.shape.clone(), b.iso, b.layers, id.key()) {
                ids.push(bid);
            }
        }
        let n = ids.len();
        self.bodies.insert(id, ids);
        n
    }

    /// a cell's colliders out of the world -> how many went
    pub fn remove(&mut self, id: CellId, world: &mut dyn StaticBodies) -> usize {
        let Some(ids) = self.bodies.remove(&id) else { return 0 };
        ids.into_iter().filter(|b| world.remove_static(*b)).count()
    }

    /// the bodies of a cell in the world
    pub fn bodies(&self, id: CellId) -> &[BodyId] {
        self.bodies.get(&id).map_or(&[], |v| v.as_slice())
    }

    /// the cells whose colliders are in, by id
    pub fn cells(&self) -> Vec<CellId> {
        self.bodies.keys().copied().collect()
    }

    /// a Show or Hide of the streamer applied to the world (Failed: nothing) -> bodies added or removed
    pub fn apply(&mut self, ev: &CellEvent, streamer: &Streamer, world: &mut dyn StaticBodies) -> usize {
        match ev {
            CellEvent::Show(id) => match streamer.cell(*id) {
                Some(c) => self.add(*id, c, world),
                None => 0,
            },
            CellEvent::Hide(id) => self.remove(*id, world),
            CellEvent::Failed(..) => 0,
        }
    }
}

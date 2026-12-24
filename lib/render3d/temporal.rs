// temporal -- (GAME2 wave 5, the calm picture) anti-aliasing over time (temporal.wgsl; docs/RENDER3D.md "Zeitliche
// Kantenglättung"): Scene::set_antialias(Antialias::Temporal).  The scene is drawn in linear light (look.rs, the variant Hdr or
// Split), each frame shifted by a part of a pixel; after its passes and before the exposure, the bloom and the last pass:
//
//   motion     the instances that moved since the last frame once more: where each point was (their transform of the last frame,
//              a posed mesh's vertices of the last frame) minus where it is, into an Rgba16Float image (z: whether smoke says it)
//   resolve    the frame averaged with the history, which is taken where the pixel's surface was (from the depth and the last
//              camera, or from the motion image), drawn towards the colours around the pixel where it does not belong; and how far
//              away the nearest of the 3 x 3 pixels is, into an R16Float image: the next frame's resolve sees by it what was uncovered
//   sharpen    into the scene's image, which the passes after it read as before
//
// The scene keeps (SceneTemporal): the last frame's camera, the transforms of what moved (set_transform notes the old one of an
// instance that takes another), whose joints changed (set_joints), a copy of the posed meshes' vertices of the last frame (copied
// at the start of the frame, before the skinning pass writes the new ones).  The renderer keeps the pipelines (Post) and per
// depth attachment the images (Set, in hdr.rs's node): two histories and two distances that take turns, the motion.  A history belongs to one
// scene and its frame before: another scene, a frame that never went out, another size, set_temporal_cut start a new one.

use alloc::vec::Vec;
use core::cell::Cell;
use core::sync::atomic::{AtomicU64, Ordering};

use gpu::*;

use crate::math::{self, V3};
use crate::scene::{Camera, InstanceId, Scene, Transform, Viewmodel};
use crate::{AlphaClass, Renderer, slot};

/// (GAME2 wave 5) what Antialias::Temporal does (Scene::set_temporal).  Made with `new` and changed field by field (it may grow)
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Temporal {
    /// how many places of a pixel take turns (2 ..= 64; a Halton sequence)
    pub phases: u32,
    /// the most frames a pixel's mean holds: standing still, and moving by a pixel a frame and more (1 ..= 100)
    pub still: u32,
    pub moving: u32,
    /// how far from the mean of the pixels around it the history may lie, in their standard deviations (0.5 ..= 8): smaller, less
    /// ghosting and more flicker
    pub clamp: f32,
    /// 0 ..= 1: the sharpening after it
    pub sharpness: f32,
    /// the textures' mip levels shifted by this (-3 ..= 0) while the camera stands: a pixel sees several places of its square, so finer
    /// levels settle
    pub mip_bias: f32,
    /// (2026-12-23) the same while the camera moves: a pixel's mean holds few frames then (`moving`), finer levels shimmer
    pub mip_moving: f32,
    /// how fast a sample's weight falls with its distance from the pixel's middle (1 ..= 50: exp(-filter d^2), d in pixels): small,
    /// a soft picture with the calmest edges; large, each pixel the mean of its own square
    pub filter: f32,
    /// (2026-12-23) after how many frames in a row outside the colours around its pixel the history is drawn in whole, standing still and moving
    /// by a pixel a frame and more (1 ..= 7)
    pub row_still: u32,
    pub row_moving: u32,
}

impl Temporal {
    /// 16 places, 64 frames standing and 8 moving, 1.25 deviations, a sharpening of 0.7, one mip level finer, samples weighted by
    /// exp(-8 d^2): measured in game 2's town against pictures with 36 samples a pixel (game2 --ruhe)
    pub const fn new() -> Temporal {
        Temporal { phases: 16, still: 64, moving: 4, clamp: 1.25, sharpness: 0.7, mip_bias: -1.0, mip_moving: 0.0, filter: 8.0, row_still: 7, row_moving: 3 }
    }

    fn check(&self) -> Result<()> {
        let fine = (2..=64).contains(&self.phases) && (1..=100).contains(&self.still) && (1..=100).contains(&self.moving) && self.clamp.is_finite() && (0.5..=8.0).contains(&self.clamp)
            && (0.0..=1.0).contains(&self.sharpness) && (-3.0..=0.0).contains(&self.mip_bias) && (-3.0..=0.0).contains(&self.mip_moving) && (1.0..=50.0).contains(&self.filter)
            && (1..=7).contains(&self.row_still) && (1..=7).contains(&self.row_moving);
        if fine { Ok(()) } else { Err(GpuError::Invalid("Temporal: phases 2 ..= 64, still and moving 1 ..= 100, clamp 0.5 ..= 8, sharpness 0 ..= 1, mip_bias and mip_moving -3 ..= 0, filter 1 ..= 50, row_still and row_moving 1 ..= 7")) }
    }
}

impl Default for Temporal {
    fn default() -> Temporal {
        Temporal::new()
    }
}

/// (GAME2 wave 5; tests and measurements) what the last prepare gave the temporal anti-aliasing (Scene::temporal_stats)
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct TemporalStats {
    /// instances drawn into the motion image, their triangles, the vertices of posed meshes copied for it
    pub movers: u32,
    pub triangles: u64,
    pub vertices: u64,
    /// this frame's shift in pixels (x right, y down)
    pub shift: [f32; 2],
    /// (2026-12-23) how many of the scene's pictures so far had no history (the first one, after a cut, after a picture that was drawn elsewhere or
    /// never went out): a game that plays on has one
    pub starts: u32,
}

/// bytes of temporal.wgsl's Temporal and of a Mover
const BLOCK_BYTES: u64 = 304;
const MOVER_BYTES: u64 = 112;
const MOVER_WORDS: usize = (MOVER_BYTES / 4) as usize;
/// the motion image's clear (temporal.wgsl STILL)
const STILL: f32 = 64.0;
/// the motion image: where a point was minus where it is (uv), z 1 where smoke says it (smoke.rs writes it, too)
pub(crate) const MOTION: Format = Format::Rgba16Float;
/// a viewmodel of which a part came or went, or was posed anew, has moved by so many pixels
const FAR_MOVED: f32 = 64.0;
/// a history that had to be drawn in from far outside counts this many frames
const DRAWN_IN: f32 = 4.0;

/// temporal.wgsl's entry points in the order of Modules
pub(crate) const ENTRIES: [&str; 4] = ["vs_motion", "fs_motion", "fs_resolve", "fs_sharpen"];

/// the radical inverse of i in base b
pub(crate) fn halton(mut i: u32, b: u32) -> f64 {
    let (mut f, mut r) = (1.0, 0.0);
    while i > 0 {
        f /= b as f64;
        r += f * (i % b) as f64;
        i /= b;
    }
    r
}

/// a frame's picture in what the next one needs of it
#[derive(Clone, Copy)]
struct Seen {
    camera: Camera,
    exposure: f32,
    viewmodel: Option<Viewmodel>,
}

/// an instance that takes another transform or other joints in this frame
#[derive(Clone, Copy)]
struct Moved {
    id: InstanceId,
    /// its transform of the last frame (None: it came in this one)
    was: Option<Transform>,
    joints: bool,
}

/// a draw into the motion image
pub(crate) struct Draw {
    first_index: u32,
    indices: u32,
    base_vertex: u32,
    wide: bool,
}

/// the scene's part
pub(crate) struct SceneTemporal {
    pub settings: Temporal,
    pub on: bool,
    /// the target's size prepare worked with
    pub size: (u32, u32),
    /// (tests, tools) the picture shifted by this many pixels (x right, y down) without the temporal anti-aliasing
    subpixel: Option<[f64; 2]>,
    /// how often it was set: the noise's turn then
    shifts: u32,
    /// this scene's own number (a history belongs to one)
    pub uid: u64,
    /// pictures without a history so far
    starts: Cell<u32>,
    /// frames since the last cut; the next frame starts a new history
    index: u32,
    cut: bool,
    last: Option<Seen>,
    now: Option<Seen>,
    /// how far the camera moves, 0 (it stands) ..= 1 (a pixel a frame and more), following over some frames
    pace: f32,
    moved: Vec<Moved>,
    /// an instance of the viewmodel came or went in this frame
    arms_changed: bool,
    /// per slot its place in `moved` plus one (0: none)
    place: Vec<u32>,
    /// slots whose meshes were posed in the last frame that went out, and in this one
    posed: Vec<u32>,
    posed_now: Vec<u32>,
    /// (L2) prepare's: a bit per slot of `posed` (set and cleared again in each prepare), the movers' words (kept for their room)
    posed_bits: Vec<u64>,
    words: Vec<[u32; MOVER_WORDS]>,
    /// per frame slot its upload buffer; the GPU's movers, the posed meshes' vertices of the last frame
    up: Vec<Option<Buffer>>,
    movers: Option<Buffer>,
    before: Option<Buffer>,
    group: Option<BindGroup>,
    group_of: u32,
    /// this frame: its draws, the vertices to copy (from, to, how many), bytes of the movers
    pub draws: Vec<Draw>,
    copies: Vec<(u32, u32, u32)>,
    mover_bytes: u64,
    pub stats: TemporalStats,
    /// (engine wave 1) the last frame's view_proj without its shift, relative to this frame's origin (smoke.rs)
    pub before_now: Option<[f32; 16]>,
}

impl SceneTemporal {
    pub(crate) fn new() -> SceneTemporal {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        SceneTemporal { settings: Temporal::new(), on: false, size: (0, 0), subpixel: None, shifts: 0, starts: Cell::new(0), uid: NEXT.fetch_add(1, Ordering::Relaxed), index: 0, cut: true, last: None, now: None, pace: 0.0, moved: Vec::new(), arms_changed: false,
                        place: Vec::new(), posed: Vec::new(), posed_now: Vec::new(), posed_bits: Vec::new(), words: Vec::new(), up: Vec::new(), movers: None, before: None, group: None, group_of: 0, draws: Vec::new(),
                        copies: Vec::new(), mover_bytes: 0, stats: TemporalStats::default(), before_now: None }
    }

    /// (Scene::set_antialias) on or off: from nothing
    pub(crate) fn switch(&mut self, on: bool) {
        if on == self.on {
            return;
        }
        self.on = on;
        self.moved.clear();
        self.arms_changed = false;
        self.place.clear();
        self.posed.clear();
        self.posed_now.clear();
        self.draws.clear();
        (self.last, self.now, self.index, self.cut) = (None, None, 0, true);
    }

    fn note(&mut self, id: InstanceId, i: usize, was: Option<Transform>, joints: bool) {
        if self.place.len() <= i {
            self.place.resize(i + 1, 0);
        }
        // (the first note of a frame holds the transform of the last)
        if let Some(m) = self.place[i].checked_sub(1).and_then(|k| self.moved.get_mut(k as usize)) {
            if m.id == id {
                m.joints |= joints;
            } else {
                *m = Moved { id, was, joints };
            }
            return;
        }
        self.moved.push(Moved { id, was, joints });
        self.place[i] = self.moved.len() as u32;
    }

    /// (Scene::set_transform) an instance takes another transform
    pub(crate) fn moves(&mut self, id: InstanceId, i: usize, was: &Transform, new: &Transform) {
        if self.on && was != new {
            self.note(id, i, Some(*was), false);
        }
    }

    /// (Scene::add) an instance comes: it has no last frame
    pub(crate) fn comes(&mut self, id: InstanceId, i: usize) {
        if self.on {
            self.note(id, i, None, false);
        }
    }

    /// (Scene::add_viewmodel, remove) an instance of the viewmodel comes or goes
    pub(crate) fn arms(&mut self) {
        self.arms_changed = self.on;
    }

    /// (Scene::set_joints) other joints
    pub(crate) fn poses(&mut self, id: InstanceId, i: usize, was: &Transform) {
        if self.on {
            self.note(id, i, Some(*was), true);
        }
    }

    /// (prepare, before the look's block) the shift of the textures' mip levels in this frame, by the way of the camera since the last one: how
    /// far it turned, and how far what is four metres away moved past it, in pixels of a picture of this height.  It goes from one to the other
    /// over some frames, so no texture jumps
    pub(crate) fn mip_shift(&mut self, camera: &Camera, height: u32) -> f32 {
        if !self.on {
            return 0.0;
        }
        if let Some(l) = self.last.filter(|_| self.continues()) {
            let turned = math::len(math::sub(camera.forward, l.camera.forward)).max(math::len(math::sub(camera.up, l.camera.up)));
            let gone = math::len(math::sub(camera.eye, l.camera.eye)) / 4.0;
            let pixels = (turned + gone) * 0.5 * height as f64 / math::tan(0.5 * camera.fov_y.clamp(0.01, 3.0));
            let goal = pixels.min(1.0) as f32;
            self.pace += (goal - self.pace) * if goal > self.pace { 0.4 } else { 0.1 };
        }
        self.settings.mip_bias + (self.settings.mip_moving - self.settings.mip_bias) * self.pace
    }

    /// (Scene::submitted) the frame went out
    pub(crate) fn submitted(&mut self) {
        if !self.on {
            return;
        }
        for m in self.moved.drain(..) {
            if let Some(p) = self.place.get_mut(m.id.slot_index()) {
                *p = 0;
            }
        }
        self.arms_changed = false;
        self.last = self.now.take();
        core::mem::swap(&mut self.posed, &mut self.posed_now);
        self.index = self.index.wrapping_add(1);
        self.cut = false;
    }

    /// this frame's history is the last frame's
    pub(crate) fn continues(&self) -> bool {
        !self.cut && self.last.is_some()
    }

    /// many frames are averaged: by the anti-aliasing over time, or by who shifts them by parts of a pixel (set_subpixel)
    pub(crate) fn averaged(&self) -> bool {
        self.on || self.subpixel.is_some()
    }

    /// the frame's number since the last cut (the noise of shadows, occlusion and cross-fades takes another turn with it)
    pub(crate) fn turn(&self) -> u32 {
        match self.subpixel {
            _ if self.on => self.index,
            Some(_) => self.shifts,
            None => 0,
        }
    }
}

// ---------------------------------------------------------------- matrices (f64, row vectors in columns as WGSL's)

/// clip = fx r.(p - e), fy u.(p - e), depth, w for a world point p (relative to origin): rows
pub(crate) fn clip_rows(c: &Camera, origin: V3, b: &[f32; 60]) -> [[f64; 4]; 4] {
    let e = math::sub(c.eye, origin);
    let (f, u) = (c.forward, c.up);
    let r = math::cross(f, u);
    let (fx, fy, zz, zw) = (b[44] as f64, b[45] as f64, b[46] as f64, b[47] as f64);
    let row = |a: V3, k: f64, at: f64| [a[0] * k, a[1] * k, a[2] * k, -math::dot(a, e) * k + at];
    if c.ortho.is_some() {
        [row(r, fx, 0.0), row(u, fy, 0.0), row(f, zw, zz), [0.0, 0.0, 0.0, 1.0]]
    } else {
        [row(r, fx, 0.0), row(u, fy, 0.0), row(f, zz, zw), row(f, 1.0, 0.0)]
    }
}

/// the world point (relative to origin, times its w) of (ndc x, ndc y, depth, 1): rows
fn world_rows(c: &Camera, origin: V3, b: &[f32; 60]) -> [[f64; 4]; 4] {
    let e = math::sub(c.eye, origin);
    let (f, u) = (c.forward, c.up);
    let r = math::cross(f, u);
    let (fx, fy, zz, zw) = (b[44] as f64, b[45] as f64, b[46] as f64, b[47] as f64);
    let mut m = [[0.0; 4]; 4];
    for k in 0..3 {
        m[k] = if c.ortho.is_some() {
            // z = (depth - zz) / zw
            [r[k] / fx, u[k] / fy, f[k] / zw, e[k] - f[k] * zz / zw]
        } else {
            // times 1 / z = (depth - zz) / zw
            [r[k] / fx, u[k] / fy, e[k] / zw, f[k] - e[k] * zz / zw]
        };
    }
    m[3] = if c.ortho.is_some() { [0.0, 0.0, 0.0, 1.0] } else { [0.0, 0.0, 1.0 / zw, -zz / zw] };
    m
}

fn product(a: &[[f64; 4]; 4], b: &[[f64; 4]; 4]) -> [[f64; 4]; 4] {
    let mut m = [[0.0; 4]; 4];
    for (i, row) in m.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j] + a[i][3] * b[3][j];
        }
    }
    m
}

/// rows as a WGSL matrix (columns)
pub(crate) fn columns(m: &[[f64; 4]; 4]) -> [f32; 16] {
    let mut out = [0.0; 16];
    for c in 0..4 {
        for (r, row) in m.iter().enumerate() {
            out[c * 4 + r] = row[c] as f32;
        }
    }
    out
}

/// an instance's rows (3 x 4) relative to origin
fn rows_of(t: &Transform, origin: V3) -> [[f32; 4]; 3] {
    let rot = math::rotation(t.rot);
    let p = math::sub(t.pos, origin);
    core::array::from_fn(|k| [(rot[0][k] * t.scale[0] as f64) as f32, (rot[1][k] * t.scale[1] as f64) as f32, (rot[2][k] * t.scale[2] as f64) as f32, p[k] as f32])
}

/// by how many pixels an instance of the viewmodel moved at most: six points of its sphere, `n` and `b` its rows (rows_of, into the camera's
/// space, z forward) now and in the last frame, `p` and `q` the viewmodel's blocks then
fn moved_by(n: &[[f32; 4]; 3], b: &[[f32; 4]; 3], center: &[f64; 3], radius: f64, p: &[f32; 60], q: &[f32; 60], size: (u32, u32)) -> f32 {
    let at = |m: &[[f32; 4]; 3], l: &[f32; 60], v: &[f64; 3]| {
        let c = m.map(|r| r[0] as f64 * v[0] + r[1] as f64 * v[1] + r[2] as f64 * v[2] + r[3] as f64);
        // (what lies at the eye or behind it: as at a decimetre)
        let z = c[2].max(0.1);
        [l[44] as f64 * c[0] / z * 0.5 * size.0 as f64, l[45] as f64 * c[1] / z * 0.5 * size.1 as f64]
    };
    (0..6).map(|k| {
        let mut v = *center;
        v[k / 2] += if k & 1 == 0 { radius } else { -radius };
        let (x, y) = (at(n, p, &v), at(b, q, &v));
        math::sqrt((x[0] - y[0]) * (x[0] - y[0]) + (x[1] - y[1]) * (x[1] - y[1])).min(FAR_MOVED as f64) as f32
    }).fold(0.0, f32::max)
}

// ---------------------------------------------------------------- the renderer's part

/// the passes' layouts and pipelines, made with the first scene that wants them
pub(crate) struct Post {
    motion_layout: BindGroupLayout,
    depth_layout: BindGroupLayout,
    image_layout: BindGroupLayout,
    motion: RenderPipeline,
    resolve: RenderPipeline,
    sharpen: RenderPipeline,
    smp: Sampler,
    /// the uniform block: every frame copies its scene's into it
    ubo: Buffer,
    /// what stands for the posed meshes' vertices of the last frame when there are none
    none: Buffer,
}

#[cfg(not(target_arch = "wasm32"))]
fn modules(dev: &Device) -> Result<[ShaderModule; 4]> {
    let m = |w: &[u32]| ShaderModule::from_spirv(dev, w);
    Ok([m(crate::VS_MOTION_SPV)?, m(crate::FS_MOTION_SPV)?, m(crate::FS_RESOLVE_SPV)?, m(crate::FS_SHARPEN_SPV)?])
}

#[cfg(target_arch = "wasm32")]
fn modules(dev: &Device) -> Result<[ShaderModule; 4]> {
    let m = ShaderModule::from_wgsl(dev, crate::TEMPORAL_WGSL)?;
    Ok([m.clone(), m.clone(), m.clone(), m])
}

impl Post {
    /// hdr: the HDR passes' (their triangle, their group of the exposure)
    pub(crate) fn new(r: &Renderer, vs_full: &ShaderModule, frag1: &BindGroupLayout) -> Result<Post> {
        let dev = &r.dev;
        let m = modules(dev)?;
        let b = |binding, kind, stages| Binding { binding, kind, stages };
        let (vs, fs) = (Stages::VERTEX, Stages::FRAGMENT);
        let motion_layout = dev.create_bind_group_layout(&[b(0, BindingKind::UniformBuffer, vs | fs), b(1, BindingKind::StorageBufferRead, vs), b(2, BindingKind::StorageBufferRead, vs),
                                                           b(3, BindingKind::StorageBufferRead, vs)])?;
        let depth_layout = dev.create_bind_group_layout(&[b(0, BindingKind::Texture, fs)])?;
        let image_layout = dev.create_bind_group_layout(&[b(0, BindingKind::UniformBuffer, fs), b(4, BindingKind::Texture, fs), b(5, BindingKind::Texture, fs), b(6, BindingKind::Texture, fs),
                                                          b(7, BindingKind::Texture, fs), b(8, BindingKind::Sampler, fs), b(9, BindingKind::Texture, fs)])?;
        let pl = |g: &[&BindGroupLayout]| dev.create_pipeline_layout(&PipelineLayoutDesc { groups: g, push_constants: 4 });
        let (pm, pi) = (pl(&[&motion_layout, &depth_layout])?, pl(&[&image_layout, frag1])?);
        // (both faces: a double-sided mesh moves too, and the depth says what is seen)
        let pipe = |layout: &PipelineLayout, v: ShaderStage, k: usize, formats: &[Format]| dev.create_render_pipeline(&RenderPipelineDesc {
            layout,
            vertex: v,
            fragment: Some(ShaderStage::new(&m[k], ENTRIES[k])),
            buffers: &[],
            topology: Topology::Triangles,
            cull: Cull::None,
            front_cw: false,
            targets: &formats.iter().map(|&format| ColorTarget { format, blend: None, write_mask: 0xF }).collect::<Vec<_>>(),
            depth: None,
        });
        let motion = pipe(&pm, ShaderStage::new(&m[0], ENTRIES[0]), 1, &[MOTION])?;
        let full = ShaderStage::new(vs_full, crate::look::HDR_ENTRIES[0]);
        let resolve = pipe(&pi, full, 2, &[Format::Rgba16Float, Format::R16Float])?;
        let sharpen = pipe(&pi, full, 3, &[Format::Rgba16Float])?;
        let smp = dev.create_sampler(&SamplerDesc { mip: Filter::Nearest, ..SamplerDesc::LINEAR })?;
        let ubo = dev.create_buffer(&BufferDesc { size: BLOCK_BYTES, usage: BufferUsage::UNIFORM, memory: MemoryKind::Device })?;
        let none = dev.create_buffer(&BufferDesc { size: 32, usage: BufferUsage::STORAGE, memory: MemoryKind::Device })?;
        Ok(Post { motion_layout, depth_layout, image_layout, motion, resolve, sharpen, smp, ubo, none })
    }
}

fn tex(binding: u32, t: &Texture) -> BindEntry<'_> {
    BindEntry { binding, resource: Resource::Texture(t.view()) }
}

/// a depth attachment's images: the two histories, the motion, and the groups (the resolve of a first frame, then into history k
/// from the other; the sharpening from history k)
pub(crate) struct Set {
    hist: [Texture; 2],
    /// how far away the nearest around each pixel was, with either history
    stood: [Texture; 2],
    motion: Texture,
    g_depth: BindGroup,
    g_first: BindGroup,
    g_resolve: [BindGroup; 2],
    g_sharpen: [BindGroup; 2],
    /// the history that the last frame wrote, whose it is (the scene's number, its frame)
    last: Cell<usize>,
    of: Cell<(u64, u64)>,
}

impl Set {
    pub(crate) fn new(dev: &Device, p: &Post, comp: &Texture, depth: &TextureView) -> Result<Set> {
        let (w, h) = depth.size();
        let image = |f| dev.create_texture(&TextureDesc::d2(w, h, f, TextureUsage::COLOR_TARGET | TextureUsage::SAMPLED));
        let hist = [image(Format::Rgba16Float)?, image(Format::Rgba16Float)?];
        let stood = [image(Format::R16Float)?, image(Format::R16Float)?];
        let motion = image(MOTION)?;
        let group = |src: &Texture, old: &Texture, stood: &Texture| {
            // (`old`, `motion` and `stood` of the sharpening are not read, nor the first frame's `old` and `stood`; they are in Layout::Sampled then)
            dev.create_bind_group(&BindGroupDesc { layout: &p.image_layout, entries: &[BindEntry { binding: 0, resource: Resource::Buffer { buffer: &p.ubo, offset: 0, size: 0 } }, tex(4, src),
                                                                                       tex(5, old), tex(6, &motion), BindEntry { binding: 7, resource: Resource::Texture(depth) },
                                                                                       BindEntry { binding: 8, resource: Resource::Sampler(&p.smp) }, tex(9, stood)] })
        };
        let g_depth = dev.create_bind_group(&BindGroupDesc { layout: &p.depth_layout, entries: &[BindEntry { binding: 0, resource: Resource::Texture(depth) }] })?;
        let g_first = group(comp, comp, &motion)?;
        let g_resolve = [group(comp, &hist[1], &stood[1])?, group(comp, &hist[0], &stood[0])?];
        let g_sharpen = [group(&hist[0], &hist[0], &motion)?, group(&hist[1], &hist[1], &motion)?];
        Ok(Set { hist, stood, motion, g_depth, g_first, g_resolve, g_sharpen, last: Cell::new(0), of: Cell::new((0, 0)) })
    }
}

impl Set {
    /// (GAME2 engine wave 1) the motion image as a target of a pass of the scene that writes what it draws' motion itself (the
    /// plants): cleared to nothing that moves, left in Layout::Sampled
    pub(crate) fn motion_target(&self) -> ColorAttachment<'_> {
        ColorAttachment { view: self.motion.view(), load: Load::Clear, clear: [STILL, STILL, 0.0, 0.0], store: true, before: Layout::Undefined, after: Layout::Sampled }
    }
}

impl Renderer {
    /// (record, with the frame's copies) the block, the movers, the posed meshes' vertices before the skinning pass writes them
    pub(crate) fn temporal_copies<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene) {
        let k = &s.temporal;
        let (true, Some(p), Some(Some(up))) = (k.on, self.look.temporal.as_deref(), k.up.get(s.slot)) else { return };
        e.copy_buffer(up, 0, &p.ubo, 0, BLOCK_BYTES);
        if let (true, Some(m)) = (k.mover_bytes > 0, &k.movers) {
            e.copy_buffer(up, BLOCK_BYTES, m, 0, k.mover_bytes);
        }
        if let Some(b) = &k.before {
            for &(from, to, n) in &k.copies {
                e.copy_buffer(&self.vertices.buf, from as u64 * 32, b, to as u64 * 32, n as u64 * 32);
            }
        }
    }

    /// (record_hdr) the passes over the finished scene's image `comp` (Layout::Sampled before and after); the depth buffer is in
    /// Layout::Sampled.  moved: something of the scene wrote its motion already (Set::motion_target)
    pub(crate) fn temporal_passes<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene, set: &'a Set, comp: &'a Texture, frag: &'a BindGroup, (smoke, water, clouds): (Option<&crate::smoke::Now<'a>>, Option<&crate::water::Now<'a>>, Option<Clouds<'a>>), moved: bool) -> Result<()> {
        let k = &s.temporal;
        let Some(p) = self.look.temporal.as_deref() else { return Err(GpuError::Invalid("record: no temporal pipelines (Scene::prepare comes first)")) };
        let at = |t: &'a Texture, load: Load, before: Layout| ColorAttachment { view: t.view(), load, clear: [STILL, STILL, 0.0, 0.0], store: true, before, after: Layout::Sampled };
        let (load, before) = if moved { (Load::Keep, Layout::Sampled) } else { (Load::Clear, Layout::Undefined) };
        e.begin_render(&RenderPassDesc { color: &[at(&set.motion, load, before)], depth: None });
        if let (false, Some(g)) = (k.draws.is_empty(), &k.group) {
            e.set_render_pipeline(&p.motion);
            e.set_bind_group(0, g);
            e.set_bind_group(1, &set.g_depth);
            let mut wide = None;
            for (i, d) in k.draws.iter().enumerate() {
                if wide != Some(d.wide) {
                    self.bind_indices(e, d.wide);
                    wide = Some(d.wide);
                }
                e.push_constants(0, &[i as u32]);
                e.draw_indexed(d.indices, 1, d.first_index, d.base_vertex as i32, 0);
            }
        }
        // (GAME2, the river) the water's surface, under the smoke over it
        if let Some(n) = water {
            self.water_moved(e, n);
        }
        // (GAME2, the region) clouds with a body, near by: they pass the eye
        if let Some((a, ap, d)) = clouds {
            a.body_motion(self, e, ap, d);
        }
        // (engine wave 1) the puffs move by themselves too
        if let Some(n) = smoke {
            self.smoke_moved(e, n);
        }
        e.end_render();
        // the history of this scene's frame before, else a first frame
        let kept = k.continues() && s.frame_number() > 0 && set.of.get() == (k.uid, s.frame_number() - 1);
        let to = 1 - set.last.get();
        set.last.set(to);
        set.of.set((k.uid, s.frame_number()));
        k.starts.set(k.starts.get().wrapping_add(!kept as u32));
        e.begin_render(&RenderPassDesc { color: &[at(&set.hist[to], Load::Discard, Layout::Undefined), at(&set.stood[to], Load::Discard, Layout::Undefined)], depth: None });
        e.set_render_pipeline(&p.resolve);
        e.set_bind_group(0, if kept { &set.g_resolve[to] } else { &set.g_first });
        e.set_bind_group(1, frag);
        e.push_constants(0, &[kept as u32]);
        e.draw(3, 1, 0, 0);
        e.end_render();
        e.begin_render(&RenderPassDesc { color: &[at(comp, Load::Discard, Layout::Sampled)], depth: None });
        e.set_render_pipeline(&p.sharpen);
        e.set_bind_group(0, &set.g_sharpen[to]);
        e.set_bind_group(1, frag);
        e.push_constants(0, &[0u32]);
        e.draw(3, 1, 0, 0);
        e.end_render();
        Ok(())
    }
}

// ---------------------------------------------------------------- the scene's part of a frame

/// the scene's air, its passes, the depth buffer's group: for the clouds' motion
pub(crate) type Clouds<'a> = (&'a crate::air::SceneAir, &'a crate::air::Post, &'a BindGroup);

/// what Scene::prepare hands over: the view's block before its shift, the target's size in pixels
pub(crate) struct Frame {
    pub block: [f32; 60],
    pub size: (u32, u32),
    pub viewmodel: Option<Viewmodel>,
    pub exposure: f32,
}

impl Scene {
    /// this frame's shift in NDC (x right, y up) for a target of this size, (0, 0) without one
    pub(crate) fn shift(&self, size: (u32, u32)) -> [f64; 2] {
        let k = &self.temporal;
        let px = match k.subpixel {
            Some(p) if !k.on => p,
            _ if k.on => {
                let i = k.index % k.settings.phases + 1;
                [halton(i, 2) - 0.5, halton(i, 3) - 0.5]
            }
            _ => return [0.0; 2],
        };
        if size.0 == 0 || size.1 == 0 {
            return [0.0; 2];
        }
        [2.0 * px[0] / size.0 as f64, -2.0 * px[1] / size.1 as f64]
    }

    /// a view's block drawn shifted by `s` (NDC): clip x and y + s w
    pub(crate) fn shifted(block: &mut [f32; 60], s: [f64; 2]) {
        for c in 0..4 {
            let w = block[c * 4 + 3] as f64;
            block[c * 4] = (block[c * 4] as f64 + s[0] * w) as f32;
            block[c * 4 + 1] = (block[c * 4 + 1] as f64 + s[1] * w) as f32;
        }
    }

    /// (prepare, after the spheres and the skinning pass's jobs are settled) the frame's block, its movers and their draws, the
    /// vertices to keep; fr.block: the camera's as it is drawn but for the shift
    pub(crate) fn prepare_temporal(&mut self, r: &mut Renderer, frame: usize, fr: &Frame) -> Result<()> {
        let shift = self.shift(fr.size);
        self.temporal.stats = TemporalStats { shift: [(shift[0] * 0.5 * fr.size.0 as f64) as f32, (-shift[1] * 0.5 * fr.size.1 as f64) as f32], ..TemporalStats::default() };
        self.temporal.size = fr.size;
        self.temporal.before_now = None;
        if !self.temporal.on {
            return Ok(());
        }
        if fr.size.0 == 0 || fr.size.1 == 0 {
            return Err(GpuError::Invalid("Scene::prepare: Antialias::Temporal needs the target's size (Renderer::set_size)"));
        }
        let (camera, origin) = (*self.camera(), self.origin());
        let seen = Seen { camera, exposure: fr.exposure, viewmodel: fr.viewmodel };
        let arms_now = fr.viewmodel.map(|v| v.camera(&camera));
        self.temporal.now = Some(seen);
        let last = self.temporal.last.filter(|l| !self.temporal.cut && l.camera.ortho.is_some() == camera.ortho.is_some() && l.viewmodel.is_some() == fr.viewmodel.is_some()).unwrap_or(seen);
        let arms_then = last.viewmodel.map(|v| v.camera(&last.camera));
        let depth = if fr.viewmodel.is_some() { (0.5, 0.0) } else { (1.0, 0.0) };
        let last_block = last.camera.view_block(origin, depth);
        let before = clip_rows(&last.camera, origin, &last_block);
        let again = product(&before, &world_rows(&camera, origin, &fr.block));
        let mut now = fr.block;
        Scene::shifted(&mut now, shift);
        let mut w = [0.0f32; (BLOCK_BYTES / 4) as usize];
        w[..16].copy_from_slice(&columns(&again));
        w[16..32].copy_from_slice(&now[..16]);
        w[32..48].copy_from_slice(&columns(&before));
        self.temporal.before_now = Some(columns(&before));
        let (pw, ph) = (fr.size.0 as f32, fr.size.1 as f32);
        w[48..52].copy_from_slice(&[pw, ph, 1.0 / pw, 1.0 / ph]);
        w[52..56].copy_from_slice(&[shift[0] as f32, shift[1] as f32, fr.viewmodel.is_some() as u32 as f32, camera.ortho.is_some() as u32 as f32]);
        let st = self.temporal.settings;
        w[56..60].copy_from_slice(&[st.still as f32, st.moving as f32, st.clamp, DRAWN_IN]);
        let ratio = if last.exposure > 0.0 { fr.exposure / last.exposure } else { 1.0 };
        w[60..64].copy_from_slice(&[st.sharpness, ratio, self.auto_exposure().is_some() as u32 as f32, st.filter]);
        w[64..68].copy_from_slice(&[fr.block[46], fr.block[47], st.row_still as f32, st.row_moving as f32]);
        // the viewmodel's lens now and in the last frame
        let arms = arms_now.map(|c| (c.view_block(origin, (0.5, 0.5)), arms_then.unwrap_or(c).view_block(origin, (0.5, 0.5))));
        let mut arms_moved = if self.temporal.arms_changed { FAR_MOVED } else { 0.0 };
        if let Some((n, b)) = &arms {
            w[68..72].copy_from_slice(&n[44..48]);
            w[72..74].copy_from_slice(&b[44..46]);
        }
        // what moved by itself and can be seen
        let mut words = core::mem::take(&mut self.temporal.words);
        words.clear();
        let mut draws = core::mem::take(&mut self.temporal.draws);
        let mut copies = core::mem::take(&mut self.temporal.copies);
        draws.clear();
        copies.clear();
        let mut kept = 0u32;
        // ((L2) the slots posed in the last frame as bits: a set of them was made anew in every prepare)
        let mut was_posed = core::mem::take(&mut self.temporal.posed_bits);
        for &i in &self.temporal.posed {
            let w = i as usize >> 6;
            if was_posed.len() <= w {
                was_posed.resize(w + 1, 0);
            }
            was_posed[w] |= 1 << (i & 63);
        }
        let posed_then = |i: usize| was_posed.get(i >> 6).is_some_and(|w| (w >> (i & 63)) & 1 != 0);
        if self.temporal.continues() {
            for k in 0..self.temporal.moved.len() {
                let m = self.temporal.moved[k];
                let i = m.id.slot_index();
                let Some(was) = m.was else { continue };
                let Some(v) = self.seen_as(r, m.id) else { continue };
                // (the sphere outside the view in this frame: nothing of it to see; the viewmodel's view has other planes, it has few instances)
                let out = !v.arms && (0..6).any(|p| {
                    let q = &fr.block[16 + 4 * p..20 + 4 * p];
                    q[0] * v.sphere[0] + q[1] * v.sphere[1] + q[2] * v.sphere[2] + q[3] < -v.sphere[3]
                });
                if out {
                    continue;
                }
                // the detail level the camera sees (cull.wgsl pick)
                let mut mesh = v.mesh;
                if v.lod_scale > 0.0 {
                    let e = [fr.block[48], fr.block[49], fr.block[50]];
                    let d = if fr.block[56] != 0.0 && !v.arms { 1.0 } else { math::len([0, 1, 2].map(|a| (v.sphere[a] - e[a]) as f64)).max(1e-30) };
                    let size = v.sphere[3] as f64 * v.lod_scale / d;
                    let mut gone = false;
                    for l in &r.lods[mesh] {
                        if size >= l.below as f64 {
                            break;
                        }
                        match l.mesh {
                            Some(x) => mesh = slot(x.0),
                            None => gone = true,
                        }
                    }
                    if gone {
                        continue;
                    }
                }
                let info = r.meshes[mesh];
                if r.imp.get(mesh).copied().unwrap_or(false) {
                    continue;
                }
                let mut x = [0u32; MOVER_WORDS];
                let (n, b) = if v.arms {
                    // (its place is in the camera's space: -z forward there, the rows' z forward)
                    x[26] = 1;
                    let [mut n, mut b] = [&v.transform, &was].map(|t| rows_of(t, [0.0; 3]));
                    for f in n[2].iter_mut().chain(b[2].iter_mut()) {
                        *f = -*f;
                    }
                    if let Some((p, q)) = &arms {
                        arms_moved = f32::max(arms_moved, if m.joints { FAR_MOVED } else { moved_by(&n, &b, &info.center, info.radius, p, q, fr.size) });
                    }
                    (n, b)
                } else {
                    (rows_of(&v.transform, origin), rows_of(&was, origin))
                };
                for (a, row) in n.iter().chain(b.iter()).enumerate() {
                    for (c, f) in row.iter().enumerate() {
                        x[a * 4 + c] = f.to_bits();
                    }
                }
                if m.joints && r.skins.posed_source(mesh).is_some() && posed_then(i) {
                    x[24] = 1;
                    x[25] = (kept as i64 - info.base_vertex as i64) as i32 as u32;
                    // (neighbours in the pool in one copy)
                    match copies.last_mut() {
                        Some((from, to, n)) if *from + *n == info.base_vertex && *to + *n == kept => *n += info.vertices,
                        _ => copies.push((info.base_vertex, kept, info.vertices)),
                    }
                    kept += info.vertices;
                }
                words.push(x);
                self.temporal.stats.triangles += info.indices as u64 / 3;
                draws.push(Draw { first_index: info.first_index, indices: info.indices, base_vertex: info.base_vertex, wide: info.wide });
            }
        }
        w[74] = arms_moved;
        for &i in &self.temporal.posed {
            if let Some(w) = was_posed.get_mut(i as usize >> 6) {
                *w = 0;
            }
        }
        self.temporal.posed_bits = was_posed;
        self.temporal.stats.movers = draws.len() as u32;
        self.temporal.stats.vertices = kept as u64;
        self.temporal.draws = draws;
        self.temporal.copies = copies;
        self.temporal.posed_now.clear();
        self.temporal.posed_now.extend_from_slice(self.skin.posed_slots());
        // the buffers: the frame's upload, the movers, the kept vertices; their group
        let dev = r.dev.clone();
        let k = &mut self.temporal;
        let mover_bytes = words.len() as u64 * MOVER_BYTES;
        k.mover_bytes = mover_bytes;
        if k.up.len() <= frame {
            k.up.resize_with(frame + 1, || None);
        }
        let want = BLOCK_BYTES + mover_bytes;
        if k.up[frame].as_ref().is_none_or(|b| b.size() < want) {
            k.up[frame] = Some(dev.create_buffer(&BufferDesc { size: want.next_power_of_two().max(4096), usage: BufferUsage::NONE, memory: MemoryKind::Upload })?);
        }
        if let Some(up) = &k.up[frame] {
            up.write(0, &w)?;
            if !words.is_empty() {
                up.write(BLOCK_BYTES, &words)?;
            }
        }
        k.words = words;
        let Some(p) = r.look.temporal.as_deref() else { return Err(GpuError::Invalid("Scene::prepare: no temporal pipelines")) };
        if k.movers.as_ref().is_none_or(|b| b.size() < mover_bytes) {
            k.movers = Some(dev.create_buffer(&BufferDesc { size: mover_bytes.next_power_of_two().max(4096), usage: BufferUsage::STORAGE, memory: MemoryKind::Device })?);
            k.group = None;
        }
        let bytes = kept as u64 * 32;
        if bytes > 0 && k.before.as_ref().is_none_or(|b| b.size() < bytes) {
            k.before = Some(dev.create_buffer(&BufferDesc { size: bytes.next_power_of_two().max(1 << 16), usage: BufferUsage::STORAGE, memory: MemoryKind::Device })?);
            k.group = None;
        }
        if k.group.is_none() || k.group_of != r.bindings_gen {
            let Some(movers) = &k.movers else { return Err(GpuError::Invalid("Scene::prepare: no movers")) };
            let buf = |binding, buffer| BindEntry { binding, resource: Resource::Buffer { buffer, offset: 0, size: 0 } };
            k.group = Some(dev.create_bind_group(&BindGroupDesc { layout: &p.motion_layout, entries: &[buf(0, &p.ubo), buf(1, movers), buf(2, &r.vertices.buf),
                                                                                                        buf(3, k.before.as_ref().unwrap_or(&p.none))] })?);
            k.group_of = r.bindings_gen;
        }
        Ok(())
    }

    // ------------------------------------------------------------ the setters

    /// (GAME2 wave 5) the temporal anti-aliasing's settings (for Antialias::Temporal).  Invalid for values out of range
    pub fn set_temporal(&mut self, t: &Temporal) -> Result<()> {
        t.check()?;
        self.temporal.settings = *t;
        Ok(())
    }

    pub fn temporal(&self) -> Temporal {
        self.temporal.settings
    }

    /// (GAME2 wave 5) the next frame shows something else (the camera jumped, another place): it starts a new history instead of
    /// blending out of the old picture, from the first of its phases on: the same frames after it give the same picture whatever was drawn before
    pub fn set_temporal_cut(&mut self) {
        // ((2026-12-22) the phases went on where they were)
        (self.temporal.cut, self.temporal.index) = (true, 0);
    }

    /// (GAME2 wave 5; tests and measurements) what the last prepare gave the temporal anti-aliasing
    pub fn temporal_stats(&self) -> TemporalStats {
        TemporalStats { starts: self.temporal.starts.get(), ..self.temporal.stats }
    }

    /// (GAME2 wave 5; tests, pictures of reference) the picture drawn shifted by a part of a pixel (x right, y down), for a target
    /// of the renderer's own size (Renderer::set_size): the mean of many such pictures is one with many samples a pixel.  Not
    /// together with Antialias::Temporal, which shifts by itself; the noise of shadows, occlusion and cross-fades takes another
    /// turn with each call.  None: not shifted, the noise as ever
    pub fn set_subpixel(&mut self, p: Option<[f64; 2]>) {
        self.temporal.subpixel = p.filter(|p| p[0].is_finite() && p[1].is_finite());
        self.temporal.shifts = self.temporal.shifts.wrapping_add(1);
    }
}

/// what prepare needs of an instance that moved
pub(crate) struct SeenAs {
    pub transform: Transform,
    /// the viewmodel's: its transform is in the camera's space
    pub arms: bool,
    pub mesh: usize,
    /// the sphere relative to the origin, what its size is times its distance (0: no detail levels)
    pub sphere: [f32; 4],
    pub lod_scale: f64,
}

/// whether a material's instances leave the motion image alone (blended ones write no depth)
pub(crate) fn writes_depth(class: AlphaClass) -> bool {
    class != AlphaClass::Blend
}

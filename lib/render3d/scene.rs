// scene -- a scene's instances, camera and sun (lib.rs has the overview, docs/RENDER3D.md the reasons)
//
// On the CPU: one Slot per instance with its f64 position; free places on a list, used again first.
// On the GPU, per slot: spheres (16 bytes, read by cull), list_of (4 bytes, read by cull only for what
// is visible), instances (64 bytes, the finished matrix, read by the vertex shader).  Per list (one per
// mesh, side and alpha class in use: a mirrored instance, its scales' product negative, turns its faces round and
// is drawn by the pipelines whose front faces are clockwise; an instance of a MASK material is drawn by the pipelines
// with a discard): a draw record, a first place in the visible list.  Which list an instance is in is settled by
// prepare (the class is its material's, which the renderer holds).  The draw records lie by width of indices, class
// and side, so each combination is one multi-draw; a list's record is the fourth word of its entry in list_first.
// Capacities double, a list keeps room for its instances, so frames with instances coming and going rewrite no list
// layout.
//
// What a frame sends (prepare, then Renderer::record copies it inside the frame's commands, behind the
// barrier against the frame before): always the view and the lights of this frame's slot; the changed
// slots through the scatter shader (a run of (slot, record) in the slot's own Upload buffer); more than
// 4096 changes and an eighth of the slots at once, a new origin, new capacities: everything, from a
// temporary buffer.  Queue::write_buffer would not do for this: its copies run ahead of the frame's
// commands without a barrier against the frames still on the GPU.
//
// (G7f) Removal (store.rs): a scene counts its instances per mesh and material and tells the renderer's shared table
// when it has the first or no longer any of one (and when it goes); lists belong to a mesh's slot, so a removed mesh's
// lists serve the next mesh in that slot.  Lists per side, class and faces: double-sided materials have lists of their
// own (drawn without culling).  Blended instances (class Blend) have lists for their mesh like the others, without room in
// the visible lists: the camera's culling puts them into one list for all of them (`blend`), sort.wgsl sorts it, blocks.wgsl
// cuts it into blocks of one number of vertices (blend_k, block_vertices below), one draw draws them (lib.rs draw_blend).

use alloc::boxed::Box;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;


use gpu::*;

use crate::math::{self, V3};
use crate::particles::{self, Emitter, EmitterId, PARTICLE_BYTES, PARTICLE_WORDS};
use crate::ring::Ring;
use crate::smoke::{Emission, SmokeDetail};
use crate::post::{Antialias, OUTLINE_BYTES, Outline};
use crate::shadow::{self, CASCADES_MAX, Cascade, Shadows};
use crate::store::{Use, give, give_all, take};
use crate::ground_map::{GroundMap, GroundTile};
use crate::tracks::GroundTracks;
use crate::terrain::{Terrain, TerrainDesc, TerrainHole, TerrainInfo, TerrainSource, TerrainUpdate};

// (GAME2 wave 2a) skinning: a child of scene, it reads the slots
#[path = "skin.rs"]
pub(crate) mod skin;
use crate::{ALPHA_CLASSES, AlphaClass, BLEND_ARGS, BLEND_AT, BLEND_HEAD, BLEND_ITEM, BLOCK_BYTES, BLOCK_TILE, CASCADE_AT, CASCADE_STRIDE, CHANGE_WORDS, Counts, DRAW_BYTES, INSTANCE_WORDS, Kind, MaterialId,
            LIGHTS_AT, MeshId, PFRAME_AT, PFRAME_BYTES, PHEAD_AT, POST_AT, Renderer, SORT_TILE, STAGE_BYTES, STAMPS, VM_AT, slot};

/// where an instance is: position in the world (f64), rotation (quaternion x, y, z, w), scale per axis.
/// Negative scales mirror: an odd number of them turns the winding round, the instance goes to its mesh's
/// lists of mirrored instances and keeps its outside in front.  0 on some of the axes leaves faces without
/// a normal, they come out black
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub pos: [f64; 3],
    pub rot: [f32; 4],
    pub scale: [f32; 3],
}

impl Transform {
    pub const fn at(pos: [f64; 3]) -> Transform {
        Transform { pos, rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] }
    }

    /// the determinant is negative: the faces turn round
    pub fn mirrored(&self) -> bool {
        (self.scale[0] as f64) * (self.scale[1] as f64) * (self.scale[2] as f64) < 0.0
    }
}

/// what Scene::add takes
#[derive(Clone, Copy, Debug)]
pub struct Instance {
    pub mesh: MeshId,
    pub material: MaterialId,
    pub transform: Transform,
}

/// an instance of a Scene; dead after remove, also when its place has gone to another one
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstanceId {
    /// the place in the instance arrays
    pub slot: u32,
    era: u32,
}

/// a right-handed camera, perspective or (G7f) orthographic; reverse Z
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub eye: [f64; 3],
    /// unit vectors: where it looks, and up (at right angles)
    pub forward: [f64; 3],
    pub up: [f64; 3],
    /// the vertical field of view in radians (perspective), width / height
    pub fov_y: f64,
    pub aspect: f64,
    /// distances along forward; (G7f) an orthographic camera's near may be 0 or below
    pub near: f64,
    /// f64::INFINITY: no far plane (perspective only: an orthographic camera needs a finite one)
    pub far: f64,
    /// (G7f) Some(h): orthographic, the view h world units high and h * aspect wide, fov_y unused (top, front and side
    /// views, editors); depth falls linearly from 1 at near to 0 at far.  Culling, the occlusion test, detail levels (the
    /// size of an instance is its sphere's diameter over h, at any distance) and the sun's shadows (the cascades split the
    /// view's box uniformly) work as for a perspective camera.  None: perspective
    pub ortho: Option<f64>,
}

impl Camera {
    /// at eye looking at target; `up` says which way is up on the screen
    pub fn look_at(eye: [f64; 3], target: [f64; 3], up: [f64; 3], fov_y: f64, aspect: f64, near: f64, far: f64) -> Camera {
        let f = math::norm(math::sub(target, eye));
        let r = math::norm(math::cross(f, up));
        Camera { eye, forward: f, up: math::cross(r, f), fov_y, aspect, near, far, ortho: None }
    }

    /// (G7f) an orthographic camera at eye looking at target, the view `height` world units high; near and far along
    /// the view (far finite)
    pub fn ortho_at(eye: [f64; 3], target: [f64; 3], up: [f64; 3], height: f64, aspect: f64, near: f64, far: f64) -> Camera {
        Camera { ortho: Some(height), ..Camera::look_at(eye, target, up, 1.0, aspect, near, far) }
    }

    /// (G7f) Scene::prepare: what an orthographic camera needs (a height above 0, a finite far plane beyond near)
    pub(crate) fn check(&self) -> Result<()> {
        match self.ortho {
            Some(h) if !(h.is_finite() && h > 0.0 && self.near.is_finite() && self.far.is_finite() && self.far > self.near && self.aspect > 0.0) => {
                Err(GpuError::Invalid("Camera: an orthographic camera needs a height above 0, finite near and far, far beyond near"))
            }
            _ => Ok(()),
        }
    }

    /// the 60 floats of the view's uniform block, relative to origin: view_proj, the six planes (inside:
    /// dot(n, p) + d >= 0; left, right, bottom, top, near, far), the eye, (G5d) the projection's scales for the
    /// occlusion test (clip x = fx x, clip y = fy y, depth = zz + zw / z in the camera's space; G7f orthographic: depth =
    /// zz + zw z), the eye and fy for the detail levels, (G7f) forward and whether the view is orthographic, whether the
    /// detail levels' camera is.  depth: (a, b), the depth becomes a depth + b (G7f: (0.5, 0) for the world with a viewmodel,
    /// (0.5, 0.5) for the viewmodel; 0.5 is an exact power of two, the order of depths stays; (1, 0): as it is)
    pub(crate) fn view_block(&self, origin: V3, depth: (f64, f64)) -> [f32; 60] {
        if let Some(h) = self.ortho {
            return self.ortho_block(origin, h, depth);
        }
        let e = math::sub(self.eye, origin);
        let (f, u) = (self.forward, self.up);
        let r = math::cross(f, u);
        let fy = 1.0 / math::tan(self.fov_y * 0.5);
        let fx = fy / self.aspect;
        // clip.z from the distance along forward (z): near / z at infinity, near (far - z) / (z (far - near))
        let (n, fa) = (self.near, self.far);
        let (zz, zw) = if fa.is_finite() { (-n / (fa - n), n * fa / (fa - n)) } else { (0.0, n) };
        let (zz, zw) = (zz * depth.0 + depth.1, zw * depth.0);
        // rows of the view matrix: x along r, y along u, z along forward
        let view = [[r[0], r[1], r[2], -math::dot(r, e)], [u[0], u[1], u[2], -math::dot(u, e)], [f[0], f[1], f[2], -math::dot(f, e)]];
        let mut out = [0.0f32; 60];
        for c in 0..4 {
            let w = if c == 3 { 1.0 } else { 0.0 };
            out[c * 4] = (fx * view[0][c]) as f32;
            out[c * 4 + 1] = (fy * view[1][c]) as f32;
            out[c * 4 + 2] = (zz * view[2][c] + zw * w) as f32;
            out[c * 4 + 3] = view[2][c] as f32;
        }
        let (tx, ty) = (1.0 / fx, 1.0 / fy);
        let plane = |x: f64, y: f64, z: f64, at: f64| -> [f32; 4] {
            let d = math::add(math::add(math::mul(r, x), math::mul(u, y)), math::mul(f, z));
            let m = math::norm(d);
            let (a, b) = (-math::dot(m, e), at / math::len(d));
            // (a little outwards: what rounding to f32 costs here must not cost a visible object)
            [m[0] as f32, m[1] as f32, m[2] as f32, (a + b + (a.abs() + b.abs()) * 5e-7) as f32]
        };
        let planes = [plane(1.0, 0.0, tx, 0.0), plane(-1.0, 0.0, tx, 0.0), plane(0.0, 1.0, ty, 0.0), plane(0.0, -1.0, ty, 0.0), plane(0.0, 0.0, 1.0, -n),
                      if fa.is_finite() { plane(0.0, 0.0, -1.0, fa) } else { [0.0, 0.0, 0.0, 1.0] }];
        for (k, p) in planes.iter().enumerate() {
            out[16 + k * 4..20 + k * 4].copy_from_slice(p);
        }
        out[40] = e[0] as f32;
        out[41] = e[1] as f32;
        out[42] = e[2] as f32;
        out[44] = fx as f32;
        out[45] = fy as f32;
        out[46] = zz as f32;
        out[47] = zw as f32;
        out[48..52].copy_from_slice(&[e[0] as f32, e[1] as f32, e[2] as f32, fy as f32]);
        out[52..55].copy_from_slice(&[f[0] as f32, f[1] as f32, f[2] as f32]);
        out
    }

    /// (G7f) view_block of an orthographic camera h high: clip x = sx x, clip y = sy y, depth = zz + zw z (1 at near, 0 at
    /// far), w = 1; the planes are the box's six sides
    fn ortho_block(&self, origin: V3, h: f64, depth: (f64, f64)) -> [f32; 60] {
        let e = math::sub(self.eye, origin);
        let (f, u) = (self.forward, self.up);
        let r = math::cross(f, u);
        let sy = 2.0 / h;
        let sx = sy / self.aspect;
        let (n, fa) = (self.near, self.far);
        let (zz, zw) = (fa / (fa - n) * depth.0 + depth.1, -1.0 / (fa - n) * depth.0);
        let view = [[r[0], r[1], r[2], -math::dot(r, e)], [u[0], u[1], u[2], -math::dot(u, e)], [f[0], f[1], f[2], -math::dot(f, e)]];
        let mut out = [0.0f32; 60];
        for c in 0..4 {
            let w = if c == 3 { 1.0 } else { 0.0 };
            out[c * 4] = (sx * view[0][c]) as f32;
            out[c * 4 + 1] = (sy * view[1][c]) as f32;
            out[c * 4 + 2] = (zw * view[2][c] + zz * w) as f32;
            out[c * 4 + 3] = w as f32;
        }
        // inside: dot(m, p) + d >= 0 with m along an axis and d = at - dot(m, e) (a little outwards for what f32 rounds)
        let plane = |m: V3, at: f64| -> [f32; 4] {
            let a = -math::dot(m, e);
            [m[0] as f32, m[1] as f32, m[2] as f32, (a + at + (a.abs() + at.abs()) * 5e-7) as f32]
        };
        let (hw, hh) = (1.0 / sx, 1.0 / sy);
        let planes = [plane(r, hw), plane(math::mul(r, -1.0), hw), plane(u, hh), plane(math::mul(u, -1.0), hh), plane(f, -n), plane(math::mul(f, -1.0), fa)];
        for (k, p) in planes.iter().enumerate() {
            out[16 + k * 4..20 + k * 4].copy_from_slice(p);
        }
        out[40..43].copy_from_slice(&[e[0] as f32, e[1] as f32, e[2] as f32]);
        out[44..48].copy_from_slice(&[sx as f32, sy as f32, zz as f32, zw as f32]);
        // (the detail levels: an instance's size is r sy at any distance)
        out[48..52].copy_from_slice(&[e[0] as f32, e[1] as f32, e[2] as f32, sy as f32]);
        out[52..56].copy_from_slice(&[f[0] as f32, f[1] as f32, f[2] as f32, 1.0]);
        out[56] = 1.0;
        out
    }
}

/// (G7f) the viewmodel's lens (Scene::set_viewmodel): the instances of Scene::add_viewmodel (a weapon before the camera) are
/// drawn with this field of view and depth range after the world, in front of all of it (the world's depth takes 0 ..= 0.5,
/// the viewmodel's 0.5 ..= 1), lit by the scene's sun, shadows, lights and environment.  Made with `new` and changed field
/// by field (it may grow)
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Viewmodel {
    /// the vertical field of view in radians
    pub fov_y: f64,
    /// its own near and far planes (finite, 0 < near < far), distances along the camera's forward
    pub near: f64,
    pub far: f64,
}

impl Viewmodel {
    pub const fn new(fov_y: f64, near: f64, far: f64) -> Viewmodel {
        Viewmodel { fov_y, near, far }
    }

    fn check(&self) -> Result<()> {
        let fine = self.fov_y.is_finite() && self.fov_y > 0.0 && self.fov_y < 3.1 && self.near.is_finite() && self.near > 0.0 && self.far.is_finite() && self.far > self.near;
        if fine { Ok(()) } else { Err(GpuError::Invalid("Viewmodel: 0 < fov_y < pi, 0 < near < far, finite")) }
    }

    /// the camera of the viewmodel's view: the scene's eye and axes, its own lens (always perspective)
    pub(crate) fn camera(&self, c: &Camera) -> Camera {
        Camera { fov_y: self.fov_y, near: self.near, far: self.far, ortho: None, ..*c }
    }
}

/// one sun and an ambient light, linear, in the units of KHR_lights_punctual: a white matte surface facing
/// the sun shows color / pi, one under the ambient light alone shows ambient (before the exposure)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sun {
    /// towards the sun, any length
    pub direction: [f64; 3],
    /// illuminance per channel (lux)
    pub color: [f32; 3],
    /// the radiance of a uniform environment around the scene
    pub ambient: [f32; 3],
}

impl Sun {
    /// a white matte face towards the sun shows 0.75 + 0.25 (0.75 pi lux, ambient 0.25)
    pub const DEFAULT: Sun = Sun { direction: [0.3, 0.8, 0.5], color: [0.75 * core::f32::consts::PI; 3], ambient: [0.25; 3] };
}

/// (G5c) a point or spot light (KHR_lights_punctual): no shadows
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LightKind {
    Point,
    /// cone angles from the axis in radians, 0 <= inner < outer <= pi / 2: full inside inner, nothing beyond outer
    Spot { inner: f32, outer: f32 },
}

/// (G5c) a point or spot light of a Scene
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub kind: LightKind,
    pub pos: [f64; 3],
    /// a spot light's axis, the way it shines (any length but 0)
    pub direction: [f64; 3],
    /// linear colour, and the intensity in candela: color * intensity / d^2 reaches a surface d away
    pub color: [f32; 3],
    pub intensity: f32,
    /// where it ends, KHR_lights_punctual's window clamp(1 - (d / range)^4, 0, 1); None: never
    pub range: Option<f32>,
}

impl Light {
    /// a point light of colour times intensity at pos
    pub const fn point(pos: [f64; 3], color: [f32; 3], intensity: f32, range: Option<f32>) -> Light {
        Light { kind: LightKind::Point, pos, direction: [0.0, 0.0, -1.0], color, intensity, range }
    }

    fn check(&self) -> Result<()> {
        let finite = self.pos.iter().chain(self.direction.iter()).all(|v| v.is_finite()) && self.color.iter().all(|v| v.is_finite() && *v >= 0.0)
            && self.intensity.is_finite() && self.intensity >= 0.0 && self.range.is_none_or(|r| r.is_finite() && r > 0.0);
        let cone = match self.kind {
            LightKind::Point => true,
            LightKind::Spot { inner, outer } => inner >= 0.0 && inner < outer && outer <= core::f32::consts::FRAC_PI_2 && math::len(self.direction) > 0.0,
        };
        if finite && cone { Ok(()) } else { Err(GpuError::Invalid("Light: finite values, colour and intensity not negative, range above 0, 0 <= inner < outer <= pi / 2")) }
    }

    /// draw.wgsl's Punctual relative to origin: position and range (0: none), colour times intensity and the
    /// kind (1: spot), the axis, the cone as scale and offset of cos (KHR_lights_punctual)
    fn words(&self, origin: V3) -> [f32; 16] {
        let p = math::sub(self.pos, origin);
        let c = self.color;
        let k = self.intensity;
        let (spot, d, scale, offset) = match self.kind {
            LightKind::Point => (0.0, [0.0; 3], 0.0, 0.0),
            LightKind::Spot { inner, outer } => {
                let (ci, co) = (math::sincos(inner as f64).1, math::sincos(outer as f64).1);
                let scale = 1.0 / (ci - co).max(0.001);
                (1.0, math::norm(self.direction), scale, -co * scale)
            }
        };
        [p[0] as f32, p[1] as f32, p[2] as f32, self.range.unwrap_or(0.0), c[0] * k, c[1] * k, c[2] * k, spot, d[0] as f32, d[1] as f32, d[2] as f32, 0.0,
         scale as f32, offset as f32, 0.0, 0.0]
    }
}

/// bytes of a light on the GPU
pub(crate) const PUNCTUAL_BYTES: u64 = 64;

/// what the fragment shader does with the light it computed (times the exposure)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tonemap {
    /// Khronos PBR Neutral: base colours stay up to 0.76, highlights are compressed towards white
    Neutral,
    /// none: linear values, clamped by the target's format (HDR targets such as Rgba16Float keep them)
    None,
}

/// what prepare sent for this frame
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UploadInfo {
    /// slots through the scatter shader
    pub changed: u32,
    /// every slot, from a temporary buffer
    pub full: bool,
    /// the lists' layout changed
    pub lists: bool,
    /// everything prepare wrote for the GPU, view and lights included
    pub bytes: u64,
}

/// (G7f) what ListInfo cannot say (it is not #[non_exhaustive]): more about a list, in the order of Scene::lists
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ListKind {
    /// its instances' materials are double-sided: drawn without culling, back faces lit with their normal turned round
    pub double_sided: bool,
}

/// a list of the scene
#[derive(Clone, Copy, Debug)]
pub struct ListInfo {
    pub mesh: MeshId,
    /// its instances are mirrored (drawn with clockwise front faces)
    pub mirrored: bool,
    /// the alpha class of its instances' materials (drawn with or without a discard)
    pub class: AlphaClass,
    /// the instances of this mesh, side and class, and the room for them in the visible list (G7f: none for blended
    /// instances, they go into the blended instances' list)
    pub count: u32,
    pub capacity: u32,
    /// (G5d) the instances that may land here: its own and those of meshes that take it as a detail level
    pub room: u32,
    /// its first place in the visible list
    pub first: u32,
    /// its draw record (draws_buffer, late_buffers, cascade_buffers: 5 u32 each); the records lie by width of indices,
    /// class and side
    pub record: u32,
}

/// (GAME2 engine wave 1) the passes of a finished frame that FrameStats does not tell apart (Scene::take_pass_times; ms)
#[derive(Clone, Copy, Debug, Default)]
#[non_exhaustive]
pub struct PassTimes {
    /// as FrameStats::frame
    pub frame: u64,
    /// the plants: placing them, drawing them (both are part of what FrameStats counts after phase 2)
    pub plants: [f64; 2],
    /// the far shadows' maps, in a frame that makes a part of them (part of FrameStats' main pass)
    pub far: f64,
}

/// what a finished frame measured (Scene::set_stats)
#[derive(Clone, Copy, Debug)]
pub struct FrameStats {
    /// counts the scene's frames from 0
    pub frame: u64,
    /// instances the compute shader found visible (with the occlusion test: drawn in phase 1 or 2)
    pub visible: u64,
    /// (G5d) of them, those phase 2 of the occlusion test drew (0 without it)
    pub late: u64,
    /// the GPU's clock (ms) at the start, after the uploads, after the camera's culling (phase 1), after the frame
    /// (no timestamps here: None)
    pub stamps: Option<[f64; 4]>,
    /// (G5c) per cascade of the sun, ms: its culling, its depth pass (0 for cascades not drawn)
    pub cascades: [[f64; 2]; CASCADES_MAX],
    /// (G5c) the main render pass, ms (G5d: both phases' passes)
    pub draw: f64,
    /// (G5d) the occlusion test, ms: building the pyramid, phase 2's culling, phase 2's pass (0 without it)
    pub occlusion: [f64; 3],
}

#[derive(Clone, Copy)]
pub(crate) struct Slot {
    t: Transform,
    mesh: u32,
    material: u32,
    /// the list prepare settled (NO_LIST: none yet), how often the place has been left (the ids of those before are
    /// dead), alive, among the changes
    list: u32,
    era: u32,
    live: bool,
    dirty: bool,
    mirrored: bool,
    /// (G7f) the viewmodel's (its transform in the camera's space)
    vm: bool,
    /// (GAME2 wave 2a) the sphere in place of its mesh's (centre, radius in its own coordinates): the caller's or its joints'
    bounds: Option<([f64; 3], f64)>,
}

pub(crate) struct List {
    /// (G7f) its mesh's slot, and the mesh's id (the last one seen there)
    mesh: u32,
    id: u32,
    pub mirrored: bool,
    pub class: AlphaClass,
    /// (G7f) for double-sided materials
    pub double: bool,
    /// (G7f) of the viewmodel's instances (drawn by its view only)
    pub vm: bool,
    pub count: u32,
    /// (G5d) its own instances and those that may pick its mesh as a detail level
    pub room: u32,
    cap: u32,
    pub first: u32,
    /// its mesh's indices have 32 bits
    pub wide: bool,
    /// its draw record
    pub record: u32,
    /// (GAME2 wave 4b) its mesh is an impostor: drawn by the impostor pipelines
    pub imp: bool,
    /// (GAME2 before wave 5, S32) the instances the rooms count for it (its own, its detail levels', the fade's lists'), its
    /// detail levels in Scene::levels (first, number), whether it is among the lists to look at again (Scene::touched)
    given: u32,
    levels_at: u32,
    levels_n: u32,
    touched: bool,
}

/// (GAME2 before wave 5, S32) the runs of the draw records by width of indices, class, faces, side, impostors and layer: the
/// number of a list's run, in the order of the records (RUNS of them)
const RUNS: usize = 96;

impl List {
    fn run(&self) -> usize {
        ((((self.vm as usize * 2 + self.imp as usize) * 2 + self.wide as usize) * 3 + self.class.index()) * 2 + self.double as usize) * 2 + self.mirrored as usize
    }
}

/// a slot in no list (none settled yet)
const NO_LIST: u32 = u32::MAX;

/// (GAME2 wave 4b) a faded entry of a visible list keeps its slot in the low 24 bits (the fade in the high 8: cull.wgsl)
pub(crate) const FADE_SLOTS: u32 = 1 << 24;

/// a run of draw records side by side with the same width of indices, side and alpha class: one multi-draw on Voll.
/// room: one of its lists has room (instances may land there)
#[derive(Clone, Copy, Debug)]
pub(crate) struct Run {
    pub first: u32,
    pub count: u32,
    pub wide: bool,
    pub mirrored: bool,
    pub class: AlphaClass,
    pub double: bool,
    /// (G7f) the viewmodel's
    pub vm: bool,
    pub room: bool,
    /// (GAME2 wave 4b) of impostors
    pub imp: bool,
    /// (GAME2 before wave 5, S32) its number (List::run)
    of: u32,
}

/// (G7f) the blended instances' list: draw record and entries (BLEND_HEAD + cap * BLEND_ITEM bytes, cap a power of two
/// and a multiple of SORT_TILE), its group for the draw and for the sort
pub(crate) struct BlendList {
    pub buf: Buffer,
    pub cap: u32,
    pub render: Option<BindGroup>,
    pub sort: Option<BindGroup>,
}

/// (third review) the blended instances' blocks (blocks.wgsl): room for cap of them, the arguments of the dispatch that
/// makes them and of their draw (BLEND_ARGS), the sums (per place of the sorted list and per tile of them), their groups
pub(crate) struct Blocks {
    pub buf: Buffer,
    pub cap: u32,
    pub args: Buffer,
    pub sums: Buffer,
    pub sums_group: BindGroup,
    pub expand_group: BindGroup,
}

/// (third review) what a block costs besides its vertices, in vertices (docs/RENDER3D.md "Durchsichtiges")
const BLOCK_COST: u64 = 16;
const BLOCK_MIN: u32 = 36;

/// (third review) the vertices per block, and the blocks there must be room for, with at most `room` of them, for blended
/// instances of these meshes: (instances, indices of their mesh, most indices of it and its detail levels).  Of a ladder (3,
/// 6, 12 ... and 9, 18, 36 ...) and the largest mesh's indices the smallest that costs at most a quarter more than the
/// cheapest, by what the draw runs through with every instance in view; not below BLOCK_MIN unless the cheapest is (smaller
/// blocks measured slower).  The cheapest alone would be a large mesh's indices when there are many of it, and small ones
/// would run through them again when only they are in view.  The largest mesh's always has room (a block per instance)
fn block_vertices(meshes: &[(u64, u32, u32)], room: u64) -> (u32, u64) {
    // (a block's number of indices has 29 bits)
    const K_MAX: u32 = 3 << 26;
    let top = meshes.iter().map(|m| m.2).max().unwrap_or(3).min(K_MAX);
    let need = |k: u32| meshes.iter().fold(0u64, |n, m| n.saturating_add(m.0.saturating_mul(m.2.div_ceil(k) as u64)));
    let cost = |k: u32| meshes.iter().fold(0u64, |n, m| n.saturating_add(m.0.saturating_mul(m.1.div_ceil(k) as u64))).saturating_mul(k as u64 + BLOCK_COST);
    let mut all: Vec<(u32, u64)> = vec![(top, cost(top))];
    for step in [3u32, 9] {
        let mut k = step;
        while k < top {
            if need(k) <= room {
                all.push((k, cost(k)));
            }
            k *= 2;
        }
    }
    let (cheapest, least) = all.iter().copied().min_by_key(|x| (x.1, x.0)).unwrap_or((top, 0));
    let k = all.iter().filter(|x| x.1 <= least.saturating_add(least / 4) && x.0 >= BLOCK_MIN.min(cheapest)).map(|x| x.0).min().unwrap_or(top);
    (k, need(k))
}

/// one view's data of a frame: its uniform block, its lists, its bind groups for culling and drawing.  The
/// camera's, one per shadow cascade (G5c), phase 2 of the occlusion test (G5d; the camera's uniform block); the
/// layout of the lists is the scene's
pub(crate) struct ViewLists {
    pub ubo: Buffer,
    pub draws: Buffer,
    pub visible: Buffer,
    pub group: BindGroup,
    pub render: BindGroup,
}

/// a frame in flight's own data
pub(crate) struct FrameSlot {
    pub stage: Buffer,
    /// (G5c) the point and spot lights of a frame that sends them
    pub punctual: Option<Buffer>,
    changes: Option<Buffer>,
    /// (GAME2 before wave 5, S32) the lists' places, levels and draw records of a frame that sends them
    lists: Option<Buffer>,
    pub scatter_group: Option<BindGroup>,
    pub readback: Option<Buffer>,
    last: Option<(SubmitId, u64)>,
    /// (G7f) the particles born for this frame
    pub spawn: Option<Buffer>,
}

/// instances, camera and sun of one scene of a Renderer
pub struct Scene {
    pub(crate) dev: Device,
    pub(crate) counts: Arc<Counts>,
    pub(crate) slots: Vec<Slot>,
    free: Vec<u32>,
    dirty: Vec<u32>,
    full_dirty: bool,
    /// (GAME2, the region's woods) all of them only because the origin moved
    full_moved: bool,
    pub(crate) lists: Vec<List>,
    /// the lists in the order of their draw records, and the runs of those records (Run)
    pub(crate) order: Vec<u32>,
    pub(crate) runs: Vec<Run>,
    /// the list of each mesh's slot per side (as it is, mirrored), alpha class, (G7f) faces (single, double-sided) and
    /// layer (the world, the viewmodel)
    list_of_mesh: Vec<[[[[u32; 2]; 2]; ALPHA_CLASSES]; 2]>,
    /// (G7f) its instances per slot of a mesh and of a material (store.rs)
    mesh_use: Vec<Use>,
    material_use: Vec<Use>,
    /// (G7f) the renderer's removals, as the last prepare saw them
    pub(crate) seen_removals: u32,
    /// (third review) the blended instances' blocks (made with the first ones), how many there must be room for
    pub(crate) blocks: Option<Blocks>,
    blocks_need: u64,
    /// (third review) every blended mesh fits into one block
    pub(crate) blocks_one: bool,
    /// the blended lists blend_k, blocks_need and blocks_one are for (block_vertices)
    blend_meshes: Vec<(u64, u32, u32)>,
    /// (G7f) the blended instances: their list, it is drawn this frame (a list of them has room), vertices per block
    pub(crate) blend: BlendList,
    pub(crate) blend_on: bool,
    pub(crate) blend_k: u32,
    blend_need: u32,
    lists_dirty: bool,
    /// (GAME2 before wave 5, S32) what fit_lists keeps from one prepare to the next (docs/RENDER3D.md "Listen von Bild zu
    /// Bild"): the lists whose instances or levels changed since, whether all are to be worked out anew, the fade it counted
    /// with, how far it has read the renderer's log of changed meshes
    touched: Vec<u32>,
    refit: bool,
    fit_fade: bool,
    seen_log: u64,
    /// (GAME2 foundation round, S35) Renderer::views_gen at the last look
    seen_views: u64,
    /// the detail levels of the lists with instances (threshold, list, the fade's lists: cull.wgsl), those no list names any
    /// more, every list's indices (number, first, base vertex), the blended lists, the viewmodel's
    levels: Vec<[u32; 4]>,
    levels_unused: usize,
    shapes: Vec<[u32; 3]>,
    blend_lists: Vec<u32>,
    vm_blend: bool,
    /// lists whose room outgrew their capacity in this prepare
    grown: Vec<u32>,
    /// the room of all visible lists, per run (List::run) its lists and those with room, whether one of them changed since
    /// mark_runs
    room_all: u64,
    run_n: [u32; RUNS],
    run_live: [u32; RUNS],
    runs_dirty: bool,
    /// the renderer's count of materials that changed their class, as the last prepare saw it
    seen_classes: u32,
    live: u32,
    camera: Camera,
    sun: Sun,
    shadows: Option<Shadows>,
    cascade_info: Vec<Cascade>,
    /// (G5c) the renderer's environment times this instead of Sun::ambient
    environment: Option<f32>,
    /// (G5c) the point and spot lights; their buffer, its room, whether they go up with the next frame
    punctual: Vec<Light>,
    pub(crate) punctual_buf: Buffer,
    punctual_cap: u32,
    punctual_dirty: bool,
    /// lights this frame copies from its slot's buffer
    pub(crate) punctual_up: u32,
    exposure: f32,
    /// (engine wave 1) the wind, along x and z (m/s)
    wind: [f32; 2],
    /// (2026-12-22) how restless it is, what stirs the smoke
    gusts: Option<crate::smoke::Gusts>,
    stirs: Vec<crate::smoke::Stir>,
    /// (GAME2 engine wave 1) heather, grass, flowers as fields (plants.rs); counts the terrains (their textures are others)
    pub(crate) plants: Option<alloc::boxed::Box<crate::plants::Plants>>,
    terrain_gen: u64,
    /// (GAME2 engine wave 1) the sun's shadows beyond the cascades (far_shadow.rs)
    pub(crate) far: Option<alloc::boxed::Box<crate::far_shadow::Far>>,
    /// (GAME2 engine wave 1) what the finished frames' own passes took (take_pass_times)
    passes: Vec<PassTimes>,
    tonemap: Tonemap,
    origin: V3,
    pub(crate) culling: bool,
    pub(crate) stats_on: bool,
    cap: u32,
    /// (reserve_instances) as many as there is to be room for
    cap_wanted: u32,
    list_cap: u32,
    visible_cap: u32,
    pub(crate) spheres: Buffer,
    pub(crate) list_of: Buffer,
    pub(crate) instances: Buffer,
    pub(crate) lights: Buffer,
    pub(crate) template: Buffer,
    /// per list (first place in the visible list, its first detail level, their number), then (G5d) the detail levels
    /// (threshold, list): 16 bytes each, info_len of them in use, room for info_cap
    pub(crate) list_first: Buffer,
    pub(crate) info_len: u32,
    info_cap: u32,
    pub(crate) view: ViewLists,
    /// (G5d) phase 2 of the camera's occlusion test: its lists (the camera's uniform block)
    pub(crate) late: ViewLists,
    /// (G5d) a bit per slot, phase 2 found it hidden; whether this frame clears them all (a new buffer, every slot
    /// sent anew), whether the buffer is new; the occlusion test on
    pub(crate) hidden: Buffer,
    pub(crate) reset_hidden: bool,
    hidden_fresh: bool,
    pub(crate) occlusion: bool,
    /// (GAME2 wave 4b) the detail levels' cross-fade: the band above a threshold over which an instance fades from the finer
    /// level into the coarser one (a share of the threshold; 0: none, the levels switch at their thresholds)
    lod_fade: f32,
    /// (GAME2 before wave 5, S31) the detail levels see every instance this much its size (set_lod_bias; 1: as it is)
    lod_bias: f32,
    /// (GAME2, the terrain wave) the MASK lists' coverage before their light (set_mask_first)
    pub(crate) mask_first: bool,
    /// (GAME2 wave 4b) the cascades leave out casters whose shadow cannot fall into the camera's view (set_shadow_casters)
    casters: bool,
    /// (G5c) one per cascade of the sun, made when shadows want them
    pub(crate) cascades: Vec<ViewLists>,
    pub(crate) frames: Vec<FrameSlot>,
    pub(crate) ts: Option<Timestamps>,
    seen_materials: u32,
    frame: u64,
    pub(crate) slot: usize,
    pub(crate) prepared: bool,
    /// a prepare has run since the last submission (what it sent has not reached the GPU)
    sent: bool,
    /// instances came or changed their mesh since prepare
    pub(crate) stale: bool,
    waited: bool,
    patience: crate::Patience,
    pub(crate) changed: u32,
    pub(crate) full_up: Option<Buffer>,
    pub(crate) lists_up: Option<Buffer>,
    upload: UploadInfo,
    finished: Vec<FrameStats>,
    /// the words of the changes, kept between frames; (GAME2 before wave 5, S32) of the lists' places and draw records
    scratch: Vec<[u32; CHANGE_WORDS]>,
    scratch_places: Vec<[u32; 4]>,
    scratch_draws: Vec<[u32; 5]>,
    /// (G7f) the viewmodel's lens, its view (made with the first frame that has one), its slots, the camera their records
    /// were computed with
    viewmodel: Option<Viewmodel>,
    pub(crate) vm: Option<ViewLists>,
    vm_slots: Vec<u32>,
    vm_camera: Option<Camera>,
    /// (G7f) outlines and anti-aliasing
    pub(crate) outline: Option<Outline>,
    pub(crate) antialias: Antialias,
    /// (G7f) the particles: their emitters, the clock, the ring and its list
    emitters: Vec<EmitterSlot>,
    time: f64,
    pub(crate) particles: Option<Particles>,
    /// (engine wave 1) smoke, dust and fire (smoke.rs): the room for it is made with the first emitter of a Puff that emits
    pub(crate) smoke: Option<alloc::boxed::Box<crate::smoke::SceneSmoke>>,
    /// (GAME2, the river) water.rs
    pub(crate) water: Option<alloc::boxed::Box<crate::water::SceneWater>>,
    pub(crate) ripples: Vec<crate::water::Ripple>,
    /// (GAME2, the region) the larger sheets round it; those on their way up
    pub(crate) water_far: Vec<Option<alloc::boxed::Box<crate::water::SceneWater>>>,
    pub(crate) water_next: Vec<crate::water::Coming>,
    smoke_set: crate::smoke::Settings,
    /// (GAME2 wave 1c) the terrain around the camera
    pub(crate) terrain: Option<alloc::boxed::Box<Terrain>>,
    /// (GAME2 wave 2a) the joints and bounds of its instances, the skinning pass's jobs (skin.rs)
    pub(crate) skin: skin::SceneSkin,
    /// (GAME2 wave 2b) the picture of style 1: what the scene chose of look.rs and keeps for it
    pub(crate) look: crate::look::SceneLook,
    /// (GAME2 wave 5) the anti-aliasing over time: the last frame's camera, what moved since (temporal.rs)
    pub(crate) temporal: crate::temporal::SceneTemporal,
    /// (L1) the finer marks of the passes and the views' draw records (set_pass_detail; detail.rs)
    pub(crate) detail: crate::detail::SceneDetail,
    /// (L2) the CPU's prepare by part (set_cpu_clock, cpu_parts): the app's clock, the last prepare's parts
    cpu_clock: Option<fn() -> u64>,
    /// (set_hands)
    hands: Option<Hands>,
    cpu_parts: Vec<(&'static str, u64)>,
    /// (L1 prototype) cascade k is drawn every cascade_every[k]-th frame; between, it keeps its map and the cascade it was drawn
    /// for (cascade_held, with the sun of then); the cascades this frame does not draw
    cascade_every: [u32; CASCADES_MAX],
    cascade_held: [Option<(Cascade, [f64; 3])>; CASCADES_MAX],
    pub(crate) cascade_skip: [bool; CASCADES_MAX],
}

/// (G7f) an emitter of a scene: its description, its particles' next serial number, how often its place was left, alive
#[derive(Clone, Copy)]
struct EmitterSlot {
    e: Emitter,
    serial: u32,
    era: u32,
    live: bool,
}

/// (G7f) a scene's particles: the ring of records (ring.rs) and the frame's list (room for cap, a power of two of the sort's tiles),
/// their groups
pub(crate) struct Particles {
    pub ring: Ring<PARTICLE_WORDS>,
    pub list: BlendList,
    pub cs_group: Option<BindGroup>,
    pub render: Option<BindGroup>,
    pub frame_ubo: Buffer,
}

fn storage(dev: &Device, size: u64, more: BufferUsage) -> Result<Buffer> {
    dev.create_buffer(&BufferDesc { size, usage: BufferUsage::STORAGE | more, memory: MemoryKind::Device })
}

fn entry(binding: u32, buffer: &Buffer) -> BindEntry<'_> {
    BindEntry { binding, resource: Resource::Buffer { buffer, offset: 0, size: 0 } }
}

#[allow(clippy::too_many_arguments)]
fn cull_group(dev: &Device, r: &Renderer, ubo: &Buffer, spheres: &Buffer, list_of: &Buffer, first: &Buffer, draws: &Buffer, visible: &Buffer, hidden: &Buffer,
              blend: &Buffer) -> Result<BindGroup> {
    dev.create_bind_group(&BindGroupDesc {
        layout: &r.cull_layout,
        entries: &[entry(0, ubo), entry(1, spheres), entry(2, list_of), entry(3, first), entry(4, draws), entry(5, visible), entry(6, hidden), entry(7, blend)],
    })
}

/// (G7f) a blended instances' list of room for cap of them
fn blend_buf(dev: &Device, cap: u32) -> Result<Buffer> {
    dev.create_buffer(&BufferDesc { size: BLEND_HEAD + cap as u64 * BLEND_ITEM, usage: BufferUsage::STORAGE | BufferUsage::INDIRECT, memory: MemoryKind::Device })
}

#[allow(clippy::too_many_arguments)]
fn render_group(dev: &Device, r: &Renderer, ubo: &Buffer, instances: &Buffer, lights: &Buffer, visible: &Buffer, punctual: &Buffer) -> Result<BindGroup> {
    dev.create_bind_group(&BindGroupDesc {
        layout: &r.draw_layout,
        entries: &[entry(0, ubo), entry(1, instances), entry(2, lights), entry(3, &r.material_buf), entry(4, visible),
                   entry(5, &r.vertices.buf), entry(6, punctual), look_entry(lights)],
    })
}

/// (GAME2 wave 2b) binding 8: look.wgsl's Look in the scene's lights buffer
pub(crate) fn look_entry(lights: &Buffer) -> BindEntry<'_> {
    BindEntry { binding: 8, resource: Resource::Buffer { buffer: lights, offset: crate::look::LOOK_OFFSET, size: crate::look::LOOK_BYTES } }
}

/// the buffers of a view of the scene's sizes, and its groups (ubo: another view's uniform block, else its own)
#[allow(clippy::too_many_arguments)]
fn view_lists(dev: &Device, r: &Renderer, list_cap: u32, visible_cap: u32, spheres: &Buffer, list_of: &Buffer, list_first: &Buffer, instances: &Buffer,
              lights: &Buffer, punctual: &Buffer, hidden: &Buffer, blend: &Buffer, ubo: Option<&Buffer>) -> Result<ViewLists> {
    let ubo = match ubo {
        Some(u) => u.clone(),
        // ((GAME2 wave 4b) room for a cascade's casters' planes in every view: cull.wgsl declares them)
        None => dev.create_buffer(&BufferDesc { size: crate::CASCADE_VIEW_BYTES, usage: BufferUsage::UNIFORM, memory: MemoryKind::Device })?,
    };
    let draws = storage(dev, list_cap as u64 * DRAW_BYTES, BufferUsage::INDIRECT)?;
    let visible = storage(dev, visible_cap as u64 * 4, BufferUsage::NONE)?;
    let group = cull_group(dev, r, &ubo, spheres, list_of, list_first, &draws, &visible, hidden, blend)?;
    let render = render_group(dev, r, &ubo, instances, lights, &visible, punctual)?;
    Ok(ViewLists { ubo, draws, visible, group, render })
}

/// the same transform bit for bit
fn same_bits(a: &Transform, b: &Transform) -> bool {
    (0..3).all(|k| a.pos[k].to_bits() == b.pos[k].to_bits() && a.scale[k].to_bits() == b.scale[k].to_bits()) && (0..4).all(|k| a.rot[k].to_bits() == b.rot[k].to_bits())
}

/// the record of a slot: its bounding sphere relative to origin, safe against what f32 rounds (nothing
/// visible may go missing), and its instance words.  (G7f) A viewmodel's slot: its transform in the camera's space (x
/// right, y up, -z forward) taken to the world
fn records(s: &Slot, bounds: &[([f64; 3], f64)], origin: V3, cam: &Camera) -> ([f32; 4], [u32; INSTANCE_WORDS]) {
    // (G5d) the sphere grown to hold the mesh's detail levels
    let (mc, mr) = s.bounds.unwrap_or(bounds[slot(s.mesh)]);
    let t = &s.t;
    let rot = math::rotation(t.rot);
    let (sx, sy, sz) = (t.scale[0] as f64, t.scale[1] as f64, t.scale[2] as f64);
    let mut p = math::sub(t.pos, origin);
    let mut c = [rot[0], rot[1], rot[2]];
    if s.vm {
        let (f, u) = (cam.forward, cam.up);
        let rr = math::cross(f, u);
        let to_world = |v: V3| math::add(math::add(math::mul(rr, v[0]), math::mul(u, v[1])), math::mul(f, -v[2]));
        p = math::add(math::sub(cam.eye, origin), to_world(t.pos));
        c = [to_world(rot[0]), to_world(rot[1]), to_world(rot[2])];
    }
    // rows of rotation * scale, then the place
    let row = |k: usize| [(c[0][k] * sx) as f32, (c[1][k] * sy) as f32, (c[2][k] * sz) as f32, p[k] as f32];
    let (r0, r1, r2) = (row(0), row(1), row(2));
    // (a mirror's sign stays in the matrix: m * (n / s^2) = r * (n / s), the inverse transpose)
    let inv = |v: f64| if v != 0.0 { (1.0 / (v * v)) as f32 } else { 0.0 };
    let b = |v: f32| v.to_bits();
    let words = [b(r0[0]), b(r0[1]), b(r0[2]), b(r0[3]), b(r1[0]), b(r1[1]), b(r1[2]), b(r1[3]), b(r2[0]), b(r2[1]), b(r2[2]), b(r2[3]),
                 b(inv(sx)), b(inv(sy)), b(inv(sz)), slot(s.material) as u32];
    let center = math::add(p, [c[0][0] * sx * mc[0] + c[1][0] * sy * mc[1] + c[2][0] * sz * mc[2],
                               c[0][1] * sx * mc[0] + c[1][1] * sy * mc[1] + c[2][1] * sz * mc[2],
                               c[0][2] * sx * mc[0] + c[1][2] * sy * mc[1] + c[2][2] * sz * mc[2]]);
    let big = center[0].abs().max(center[1].abs()).max(center[2].abs());
    let radius = mr * sx.abs().max(sy.abs()).max(sz.abs()) * (1.0 + 2e-6) + big * 5e-7;
    ([center[0] as f32, center[1] as f32, center[2] as f32, radius as f32], words)
}

/// runs jobs side by side and returns when all are done (Scene::set_hands)
pub type Hands = &'static (dyn Fn(Vec<Box<dyn FnOnce() + Send + '_>>) + Sync);

/// some slots' spheres, lists, matrices on their way up
type Part = (Vec<[f32; 4]>, Vec<u32>, Vec<[u32; INSTANCE_WORDS]>);

/// the sphere of a free slot: its first plane test rejects it
const FREE_SPHERE: [f32; 4] = [0.0, 0.0, 0.0, -f32::MAX];

/// (G5d) the bits of hidden slots: a word per 32
fn hidden_bytes(cap: u32) -> u64 {
    cap.div_ceil(32) as u64 * 4
}

impl Scene {
    pub fn new(r: &Renderer) -> Result<Scene> {
        let dev = r.dev.clone();
        let (cap, list_cap, visible_cap) = (1024u32, 16u32, 1024u32);
        let none = BufferUsage::NONE;
        let spheres = storage(&dev, cap as u64 * 16, none)?;
        let list_of = storage(&dev, cap as u64 * 4, none)?;
        let instances = storage(&dev, cap as u64 * 64, none)?;
        // ((GAME2 wave 2b) and look.wgsl's Look behind draw.wgsl's Lights)
        let lights = dev.create_buffer(&BufferDesc { size: crate::look::LIGHTS_SIZE, usage: BufferUsage::UNIFORM, memory: MemoryKind::Device })?;
        let template = dev.create_buffer(&BufferDesc { size: list_cap as u64 * DRAW_BYTES, usage: none, memory: MemoryKind::Device })?;
        let list_first = storage(&dev, list_cap as u64 * 16, none)?;
        let punctual_cap = 16u32;
        let punctual_buf = storage(&dev, punctual_cap as u64 * PUNCTUAL_BYTES, none)?;
        let hidden = storage(&dev, hidden_bytes(cap), none)?;
        let blend = BlendList { buf: blend_buf(&dev, SORT_TILE)?, cap: SORT_TILE, render: None, sort: None };
        let view = view_lists(&dev, r, list_cap, visible_cap, &spheres, &list_of, &list_first, &instances, &lights, &punctual_buf, &hidden, &blend.buf, None)?;
        let late = view_lists(&dev, r, list_cap, visible_cap, &spheres, &list_of, &list_first, &instances, &lights, &punctual_buf, &hidden, &blend.buf, Some(&view.ubo))?;
        let mut frames = Vec::new();
        for _ in 0..r.desc.frames_in_flight {
            let stage = dev.create_buffer(&BufferDesc { size: STAGE_BYTES, usage: none, memory: MemoryKind::Upload })?;
            frames.push(FrameSlot { stage, punctual: None, changes: None, lists: None, scatter_group: None, readback: None, last: None, spawn: None });
        }
        Ok(Scene {
            counts: r.counts.clone(),
            slots: Vec::new(),
            free: Vec::new(),
            dirty: Vec::new(),
            full_dirty: false,
            full_moved: false,
            lists: Vec::new(),
            order: Vec::new(),
            runs: Vec::new(),
            list_of_mesh: Vec::new(),
            mesh_use: Vec::new(),
            material_use: Vec::new(),
            seen_removals: r.removals,
            blend,
            blocks: None,
            blocks_need: 0,
            blocks_one: false,
            blend_meshes: Vec::new(),
            blend_on: false,
            blend_k: 0,
            blend_need: 0,
            lists_dirty: false,
            touched: Vec::new(),
            refit: false,
            fit_fade: false,
            seen_log: r.mesh_log_at + r.mesh_log.len() as u64,
            seen_views: r.views_gen,
            levels: Vec::new(),
            levels_unused: 0,
            shapes: Vec::new(),
            blend_lists: Vec::new(),
            vm_blend: false,
            grown: Vec::new(),
            room_all: 0,
            run_n: [0; RUNS],
            run_live: [0; RUNS],
            runs_dirty: false,
            seen_classes: r.class_gen,
            live: 0,
            camera: Camera::look_at([0.0, 0.0, 5.0], [0.0; 3], [0.0, 1.0, 0.0], 1.0, 1.0, 0.1, f64::INFINITY),
            sun: Sun::DEFAULT,
            shadows: None,
            cascade_info: Vec::new(),
            environment: None,
            punctual: Vec::new(),
            punctual_buf,
            punctual_cap,
            punctual_dirty: false,
            punctual_up: 0,
            exposure: 1.0,
            wind: [0.0; 2],
            gusts: None,
            stirs: Vec::new(),
            plants: None,
            terrain_gen: 0,
            far: None,
            passes: Vec::new(),
            tonemap: Tonemap::Neutral,
            origin: [0.0; 3],
            culling: true,
            stats_on: false,
            cap,
            cap_wanted: 0,
            list_cap,
            visible_cap,
            spheres,
            list_of,
            instances,
            lights,
            template,
            list_first,
            info_len: 0,
            info_cap: list_cap,
            view,
            late,
            hidden,
            reset_hidden: false,
            hidden_fresh: true,
            occlusion: true,
            lod_fade: 0.0,
            lod_bias: 1.0,
            mask_first: true,
            casters: false,
            cascades: Vec::new(),
            frames,
            ts: None,
            detail: Default::default(),
            cpu_clock: None,
            hands: None,
            cpu_parts: Vec::new(),
            cascade_every: [1; CASCADES_MAX],
            cascade_held: [None; CASCADES_MAX],
            cascade_skip: [false; CASCADES_MAX],
            seen_materials: r.bindings_gen,
            frame: 0,
            slot: 0,
            prepared: false,
            sent: false,
            stale: false,
            waited: false,
            patience: r.patience,
            changed: 0,
            full_up: None,
            lists_up: None,
            upload: UploadInfo::default(),
            finished: Vec::new(),
            scratch: Vec::new(),
            scratch_places: Vec::new(),
            scratch_draws: Vec::new(),
            viewmodel: None,
            vm: None,
            vm_slots: Vec::new(),
            vm_camera: None,
            outline: None,
            antialias: Antialias::None,
            emitters: Vec::new(),
            time: 0.0,
            particles: None,
            smoke: None,
            water: None,
            water_far: Vec::new(),
            water_next: Vec::new(),
            ripples: Vec::new(),
            smoke_set: crate::smoke::Settings::new(),
            terrain: None,
            skin: skin::SceneSkin::default(),
            look: crate::look::SceneLook::new(),
            temporal: crate::temporal::SceneTemporal::new(),
            dev,
        })
    }

    // ------------------------------------------------------------ instances

    fn check_transform(t: &Transform) -> Result<()> {
        let fine = t.pos.iter().all(|v| v.is_finite()) && t.rot.iter().all(|v| v.is_finite()) && t.scale.iter().all(|v| v.is_finite());
        if !fine {
            return Err(GpuError::Invalid("Transform: finite values"));
        }
        if t.rot == [0.0; 4] {
            return Err(GpuError::Invalid("Transform: a quaternion of length 0"));
        }
        Ok(())
    }

    /// (G7f) the list of a mesh (its id), side, alpha class, faces and layer (the world's, the viewmodel's)
    fn list_for(&mut self, r: &Renderer, mesh: u32, mirrored: bool, class: AlphaClass, double: bool, vm: bool) -> u32 {
        let m = slot(mesh);
        if self.list_of_mesh.len() <= m {
            self.list_of_mesh.resize(m + 1, [[[[NO_LIST; 2]; 2]; ALPHA_CLASSES]; 2]);
        }
        let (side, c, d, v) = (mirrored as usize, class.index(), double as usize, vm as usize);
        let l = self.list_of_mesh[m][side][c][d][v];
        if l != NO_LIST {
            self.lists[l as usize].id = mesh;
            return l;
        }
        let l = self.lists.len() as u32;
        self.list_of_mesh[m][side][c][d][v] = l;
        let info = &r.meshes[m];
        self.lists.push(List { mesh: m as u32, id: mesh, mirrored, class, double, vm, count: 0, room: 0, cap: 0, first: 0, wide: info.wide, record: 0, imp: r.imp[m], given: 0,
                               levels_at: 0, levels_n: 0, touched: false });
        self.run_n[self.lists[l as usize].run()] += 1;
        self.shapes.push([info.indices, info.first_index, info.base_vertex]);
        if class == AlphaClass::Blend {
            self.blend_lists.push(l);
        }
        self.lists_dirty = true;
        l
    }

    /// (GAME2 before wave 5, S32) a list whose instances or detail levels changed: fit_lists looks at it
    fn touch(&mut self, list: u32) {
        let l = &mut self.lists[list as usize];
        if !l.touched {
            l.touched = true;
            self.touched.push(list);
        }
    }

    /// every changed slot into the list of its mesh, side and its material's alpha class (out of the one it was in);
    /// when a material changed its class, every slot is looked at, and those that move go up again.  (The room of the
    /// lists follows: fit_lists)
    fn settle_lists(&mut self, r: &Renderer) {
        let all = self.seen_classes != r.class_gen;
        self.seen_classes = r.class_gen;
        let n = if all { self.slots.len() } else { self.dirty.len() };
        for k in 0..n {
            let i = if all { k } else { self.dirty[k] as usize };
            let s = self.slots[i];
            if !s.live {
                if s.list != NO_LIST {
                    self.lists[s.list as usize].count -= 1;
                    self.touch(s.list);
                    self.slots[i].list = NO_LIST;
                }
                continue;
            }
            let mut k = r.kind_of(s.material);
            // (GAME2 wave 4b) an impostor's instances are MASK (the pictures' coverage), whatever their material
            if r.imp.get(slot(s.mesh)).copied().unwrap_or(false) {
                k.class = AlphaClass::Mask;
            }
            if s.list != NO_LIST {
                let l = &self.lists[s.list as usize];
                if l.mesh as usize == slot(s.mesh) && l.mirrored == s.mirrored && l.class == k.class && l.double == k.double && l.vm == s.vm {
                    continue;
                }
                self.lists[s.list as usize].count -= 1;
                self.touch(s.list);
            }
            let to = self.list_for(r, s.mesh, s.mirrored, k.class, k.double, s.vm);
            self.lists[to as usize].count += 1;
            self.touch(to);
            self.slots[i].list = to;
            // (list_of changes: up again)
            if all {
                self.mark(i as u32);
            }
        }
    }

    /// (GAME2 before wave 5, S32) a list's room grows or shrinks by `n`: its capacity doubles when the room does not fit (the
    /// blended lists have none: their instances go into one list for all of them)
    fn room(&mut self, list: usize, n: u32, more: bool) {
        let l = &mut self.lists[list];
        let was = l.room;
        l.room = if more { l.room + n } else { l.room - n };
        if l.room > l.cap && l.class != AlphaClass::Blend {
            self.grown.push(list as u32);
        }
        let (live, run) = (l.room > 0, l.run());
        if live != (was > 0) {
            if live {
                self.run_live[run] += 1;
            } else {
                self.run_live[run] -= 1;
            }
            self.runs_dirty = true;
        }
    }

    /// (GAME2 before wave 5, S32) what list i gave to the rooms of others and its own, taken back (its levels stay until new
    /// ones take their place); without instances it needs no levels
    fn take_back(&mut self, i: usize) {
        let (given, at, n) = (self.lists[i].given, self.lists[i].levels_at as usize, self.lists[i].levels_n as usize);
        if given > 0 {
            self.room(i, given, false);
            for k in at..at + n {
                let [_, to, mask, before] = self.levels[k];
                if to != NO_LIST {
                    self.room(to as usize, given, false);
                }
                // (the fade's: of the list's own mesh with the first level, of each level's mesh)
                if k == at && before != NO_LIST {
                    self.room(before as usize, given, false);
                }
                if mask != NO_LIST {
                    self.room(mask as usize, given, false);
                }
            }
            self.lists[i].given = 0;
        }
        if self.lists[i].count == 0 {
            self.levels_unused += n;
            self.lists[i].levels_n = 0;
        }
    }

    /// (G5d) every list's room: its own instances and those of meshes that may pick it as a detail level (lists of
    /// detail levels are made here, of the same side and alpha class); capacities double when the room does not fit.
    /// (GAME2 before wave 5, S32) Only the lists whose instances or levels changed since the last prepare are worked out
    /// again: what each gave is taken back, what it has now given
    fn fit_lists(&mut self, r: &Renderer) {
        // ((GAME2, the region's trees) in the scene's band all of them, else those with a band of their own)
        let fade = self.fading(r);
        let every = self.lod_fade > 0.0;
        // the meshes that changed (a new one in an old slot, other detail levels): their lists
        let end = r.mesh_log_at + r.mesh_log.len() as u64;
        if fade != self.fit_fade || self.seen_log < r.mesh_log_at {
            self.refit = true;
            self.fit_fade = fade;
        }
        if self.seen_log < end || self.refit {
            let from = if self.refit { 0 } else { (self.seen_log - r.mesh_log_at) as usize };
            let all = 0..self.list_of_mesh.len() as u32;
            if self.refit {
                for m in all {
                    self.mesh_changed(r, m as usize);
                }
            } else {
                for &m in &r.mesh_log[from..] {
                    self.mesh_changed(r, m as usize & !crate::VIEWS_ONLY);
                }
            }
            self.seen_log = end;
            // ((GAME2 foundation round, S35) the views a mesh is left out of are in its lists' words)
            if self.seen_views != r.views_gen {
                self.seen_views = r.views_gen;
                self.lists_dirty = true;
            }
        }
        if self.refit {
            self.refit = false;
            for i in 0..self.lists.len() {
                if self.lists[i].count > 0 || self.lists[i].given > 0 {
                    self.touch(i as u32);
                }
            }
            self.lists_dirty = true;
        }
        if self.touched.is_empty() {
            return;
        }
        // (in the order of the lists: those made here get the numbers they had when every list was gone through)
        let mut touched = core::mem::take(&mut self.touched);
        touched.sort_unstable();
        for &i in &touched {
            self.lists[i as usize].touched = false;
            self.take_back(i as usize);
        }
        // (the levels no list names: when they are more than half, all anew)
        if self.levels_unused > 1024 && self.levels_unused * 2 > self.levels.len() {
            let mut kept = Vec::with_capacity(self.levels.len() - self.levels_unused);
            // (every list, one without levels too: a place beyond their end would fail the prepare that next gives it
            // instances of a mesh without levels)
            for l in self.lists.iter_mut() {
                let (at, n) = (l.levels_at as usize, l.levels_n as usize);
                l.levels_at = kept.len() as u32;
                if n > 0 {
                    kept.extend_from_slice(&self.levels[at..at + n]);
                }
            }
            self.levels = kept;
            self.levels_unused = 0;
            self.lists_dirty = true;
        }
        for &i in &touched {
            let i = i as usize;
            let (mesh, mirrored, class, double, count) = (self.lists[i].mesh as usize, self.lists[i].mirrored, self.lists[i].class, self.lists[i].double, self.lists[i].count);
            let vm = self.lists[i].vm;
            if count == 0 {
                continue;
            }
            self.room(i, count, true);
            self.lists[i].given = count;
            let n = r.lods[mesh].len();
            let mut new = [[0u32; 4]; crate::LODS_MAX];
            for (k, d) in r.lods[mesh].iter().enumerate() {
                // ((GAME2 wave 4b) an impostor level: its MASK list)
                let to = d.mesh.map_or(NO_LIST, |t| self.list_for(r, t.0, mirrored, if r.imp[slot(t.0)] { AlphaClass::Mask } else { class }, double, vm));
                if to != NO_LIST {
                    self.room(to as usize, count, true);
                }
                new[k] = [d.below.to_bits(), to, NO_LIST, NO_LIST];
            }
            // (GAME2 wave 4b) a fading instance goes into the MASK lists of its mesh and of each level's mesh (two of them at
            // a time, a list's own instances at most once each): each level names its mesh's and that of the level before (the
            // list's own mesh's before the first)
            if fade && (every || r.lod_bands.get(mesh).is_some_and(|b| *b > 0)) && !vm && class != AlphaClass::Blend && n > 0 {
                let id = self.lists[i].id;
                let mut before = self.list_for(r, id, mirrored, AlphaClass::Mask, double, vm);
                self.room(before as usize, count, true);
                for (k, d) in r.lods[mesh].iter().enumerate() {
                    let mask = d.mesh.map_or(NO_LIST, |t| self.list_for(r, t.0, mirrored, AlphaClass::Mask, double, vm));
                    if mask != NO_LIST {
                        self.room(mask as usize, count, true);
                    }
                    new[k][2] = mask;
                    new[k][3] = before;
                    before = mask;
                }
            }
            // (in the place of those it had when as many, else at the end)
            let (at, had) = (self.lists[i].levels_at as usize, self.lists[i].levels_n as usize);
            if had == n {
                if self.levels[at..at + n] != new[..n] {
                    self.levels[at..at + n].copy_from_slice(&new[..n]);
                    self.lists_dirty = true;
                }
            } else {
                self.levels_unused += had;
                self.lists[i].levels_at = self.levels.len() as u32;
                self.lists[i].levels_n = n as u32;
                self.levels.extend_from_slice(&new[..n]);
                self.lists_dirty = true;
            }
        }
        touched.clear();
        self.touched = touched;
        // ---- the capacities ((G7f) blended instances have no room in the visible lists: they are counted for their own list)
        for k in 0..self.grown.len() {
            let l = &mut self.lists[self.grown[k] as usize];
            if l.room > l.cap {
                let cap = l.room.max(l.cap * 2).max(16);
                self.room_all += (cap - l.cap) as u64;
                l.cap = cap;
                self.lists_dirty = true;
            }
        }
        self.grown.clear();
        if !self.blend_lists.is_empty() {
            self.fit_blended(r);
        }
    }

    /// (GAME2 before wave 5, S32) the lists of a mesh slot whose mesh or detail levels changed: what they draw, their run, and
    /// those with instances to look at again
    fn mesh_changed(&mut self, r: &Renderer, m: usize) {
        let Some(of) = self.list_of_mesh.get(m).copied() else { return };
        let info = &r.meshes[m];
        let shape = [info.indices, info.first_index, info.base_vertex];
        let id = r.mesh_ids.id(m);
        for l in of.iter().flatten().flatten().flatten().copied().filter(|&l| l != NO_LIST) {
            let i = l as usize;
            let was = self.lists[i].run();
            // (G7f) the id in its slot now (a removed mesh's list serves the next one there); (GAME2 wave 4b) impostors apart
            self.lists[i].id = id;
            self.lists[i].wide = info.wide;
            self.lists[i].imp = r.imp[m];
            let now = self.lists[i].run();
            if now != was {
                self.run_n[was] -= 1;
                self.run_n[now] += 1;
                if self.lists[i].room > 0 {
                    self.run_live[was] -= 1;
                    self.run_live[now] += 1;
                }
            }
            if now != was || self.shapes[i] != shape {
                self.shapes[i] = shape;
                self.lists_dirty = true;
            }
            if self.lists[i].count > 0 || self.lists[i].given > 0 {
                self.touch(l);
            }
        }
    }

    /// (G7f) the blended instances: how many, their lists' block (third review); whether the viewmodel has some
    fn fit_blended(&mut self, r: &Renderer) {
        let lists = &self.lists;
        let mine = || self.blend_lists.iter().map(|&l| &lists[l as usize]).filter(|l| l.count > 0);
        let blended: u64 = mine().map(|l| l.count as u64).sum();
        self.vm_blend = mine().any(|l| l.vm);
        // (third review) a block's vertices, and the blocks if every blended instance is in view, with the detail level
        // that has the most
        if blended > 0 {
            let of = |m: u32| r.meshes[m as usize].indices;
            let most = |m: u32| r.lods[m as usize].iter().filter_map(|d| d.mesh).map(|t| of(slot(t.0) as u32)).fold(of(m), u32::max);
            let mut now = mine().map(|l| (l.count as u64, of(l.mesh), most(l.mesh)));
            // (only when they changed: a ladder of sizes over every list)
            if !now.clone().eq(self.blend_meshes.iter().copied()) {
                let meshes: Vec<(u64, u32, u32)> = now.by_ref().collect();
                self.blend_meshes = meshes;
                (self.blend_k, self.blocks_need) = block_vertices(&self.blend_meshes, r.max_blocks);
                self.blocks_one = self.blocks_need == blended;
            }
        }
        self.blend_on = blended > 0;
        self.blend_need = blended.min(u32::MAX as u64) as u32;
    }

    /// (GAME2 before wave 5, S32) the instances of meshes that got other detail levels go up again: the sphere the culling
    /// takes holds them.  (A streamed cell sets its meshes' levels and then adds their instances: all of them are among the
    /// changes already, and nothing is looked for)
    fn mark_levels(&mut self, r: &Renderer) {
        if self.seen_log < r.mesh_log_at {
            self.full_dirty = true;
            self.full_moved = false;
            return;
        }
        let log = &r.mesh_log[(self.seen_log - r.mesh_log_at) as usize..];
        // (views alone do not change what an instance's record says)
        let mut meshes: Vec<u32> = log.iter().copied().filter(|&m| m as usize & crate::VIEWS_ONLY == 0).filter(|&m| self.mesh_use.get(m as usize).is_some_and(|u| u.n > 0)).collect();
        meshes.sort_unstable();
        meshes.dedup();
        if meshes.is_empty() {
            return;
        }
        if self.full_dirty {
            self.full_moved = false;
            return;
        }
        let of = |s: &Slot| s.live && meshes.binary_search(&(slot(s.mesh) as u32)).is_ok();
        let all: u64 = meshes.iter().map(|&m| self.mesh_use[m as usize].n as u64).sum();
        let sent = self.dirty.iter().filter(|&&i| of(&self.slots[i as usize])).count() as u64;
        if sent < all {
            let more: Vec<u32> = (0..self.slots.len() as u32).filter(|&i| !self.slots[i as usize].dirty && of(&self.slots[i as usize])).collect();
            for i in more {
                self.mark(i);
            }
        }
    }

    fn mark(&mut self, slot: u32) {
        let s = &mut self.slots[slot as usize];
        if !s.dirty {
            s.dirty = true;
            self.dirty.push(slot);
        }
    }

    /// a new instance, on a place that came free if there is one (its list: with the next prepare)
    pub fn add(&mut self, i: Instance) -> Result<InstanceId> {
        self.add_in(i, false)
    }

    /// (G7f) an instance of the viewmodel (Scene::set_viewmodel; without one it is not drawn): its transform is in the camera's
    /// space (x right, y up, -z forward, as glTF's cameras), it follows the camera, is drawn with the viewmodel's lens in
    /// front of the world, lit by the scene's sun, shadows and lights (it casts no shadows and hides nothing from the
    /// occlusion test).  set_transform, set_material, set_mesh and remove work as for the others.  Its material may not be
    /// blended (prepare: Invalid)
    pub fn add_viewmodel(&mut self, i: Instance) -> Result<InstanceId> {
        self.add_in(i, true)
    }

    fn add_in(&mut self, i: Instance, vm: bool) -> Result<InstanceId> {
        Scene::check_transform(&i.transform)?;
        // (G7f) the ids alive, and counted: a mesh or material a scene uses is not removed
        take(&self.counts, &mut self.mesh_use, Kind::Mesh, i.mesh.0)?;
        if let Err(e) = take(&self.counts, &mut self.material_use, Kind::Material, i.material.0) {
            give(&self.counts, &mut self.mesh_use, Kind::Mesh, i.mesh.0);
            return Err(e);
        }
        self.stale = true;
        let mirrored = i.transform.mirrored();
        let slot = match self.free.pop() {
            Some(f) => f,
            None => {
                let f = self.slots.len() as u32;
                self.slots.push(Slot { t: i.transform, mesh: 0, material: 0, list: NO_LIST, era: 0, live: false, dirty: false, mirrored: false, vm: false, bounds: None });
                f
            }
        };
        // (a place that came free keeps its old list until prepare settles it)
        let s = &mut self.slots[slot as usize];
        s.t = i.transform;
        s.mesh = i.mesh.0;
        s.material = i.material.0;
        s.live = true;
        s.mirrored = mirrored;
        s.vm = vm;
        s.bounds = None;
        let era = s.era;
        if vm {
            self.vm_slots.push(slot);
            self.temporal.arms();
        }
        self.live += 1;
        self.mark(slot);
        self.temporal.comes(InstanceId { slot, era }, slot as usize);
        Ok(InstanceId { slot, era })
    }

    fn get(&self, id: InstanceId) -> Result<usize> {
        match self.slots.get(id.slot as usize) {
            Some(s) if s.live && s.era == id.era => Ok(id.slot as usize),
            _ => Err(GpuError::Invalid("Scene: this instance was removed")),
        }
    }

    /// the instance goes; its place comes free (and its list loses it with the next prepare)
    pub fn remove(&mut self, id: InstanceId) -> Result<()> {
        let i = self.get(id)?;
        let (mesh, material) = (self.slots[i].mesh, self.slots[i].material);
        give(&self.counts, &mut self.mesh_use, Kind::Mesh, mesh);
        give(&self.counts, &mut self.material_use, Kind::Material, material);
        let s = &mut self.slots[i];
        s.live = false;
        s.era = s.era.wrapping_add(1);
        if s.vm {
            self.vm_slots.retain(|&x| x != id.slot);
            self.temporal.arms();
        }
        self.free.push(id.slot);
        self.live -= 1;
        self.mark(id.slot);
        // (GAME2 wave 2a) its joints and bounds go with it
        self.skin.forget(i);
        Ok(())
    }

    /// a new transform; one that mirrors where the old did not (or the other way round) moves the instance
    /// to its mesh's list of the other side, as set_mesh does (with the next prepare)
    pub fn set_transform(&mut self, id: InstanceId, t: &Transform) -> Result<()> {
        Scene::check_transform(t)?;
        let i = self.get(id)?;
        // ((GAME2 engine wave 1) where it is already: nothing to send.  Games set what stands still with what moves)
        if same_bits(&self.slots[i].t, t) {
            return Ok(());
        }
        let mirrored = t.mirrored();
        if mirrored != self.slots[i].mirrored {
            self.stale = true;
            self.slots[i].mirrored = mirrored;
        }
        self.temporal.moves(id, i, &self.slots[i].t, t);
        self.slots[i].t = *t;
        self.mark(id.slot);
        Ok(())
    }

    pub fn transform(&self, id: InstanceId) -> Result<Transform> {
        Ok(self.slots[self.get(id)?].t)
    }

    /// a material of another alpha class moves the instance to the list of that class with the next prepare (until then
    /// a frame shows the old material: it goes up with prepare too)
    pub fn set_material(&mut self, id: InstanceId, m: MaterialId) -> Result<()> {
        let i = self.get(id)?;
        take(&self.counts, &mut self.material_use, Kind::Material, m.0)?;
        give(&self.counts, &mut self.material_use, Kind::Material, self.slots[i].material);
        self.slots[i].material = m.0;
        self.mark(id.slot);
        Ok(())
    }

    /// the instance's list of the new mesh, with the next prepare
    pub fn set_mesh(&mut self, id: InstanceId, m: MeshId) -> Result<()> {
        let i = self.get(id)?;
        take(&self.counts, &mut self.mesh_use, Kind::Mesh, m.0)?;
        give(&self.counts, &mut self.mesh_use, Kind::Mesh, self.slots[i].mesh);
        self.stale = true;
        self.slots[i].mesh = m.0;
        self.mark(id.slot);
        Ok(())
    }

    /// every instance there is (without the viewmodel's), in the order of their places: what they are and where; e.g. to put the
    /// same things somewhere else again
    pub fn instances(&self) -> impl Iterator<Item = (InstanceId, Instance)> + '_ {
        self.slots.iter().enumerate().filter(|(_, s)| s.live && !s.vm).map(|(i, s)| (InstanceId { slot: i as u32, era: s.era }, Instance { mesh: MeshId(s.mesh), material: MaterialId(s.material), transform: s.t }))
    }

    /// instances alive
    pub fn len(&self) -> u32 {
        self.live
    }

    pub fn is_empty(&self) -> bool {
        self.live == 0
    }

    pub fn set_camera(&mut self, c: &Camera) {
        self.camera = *c;
    }

    pub fn camera(&self) -> &Camera {
        &self.camera
    }

    pub fn set_sun(&mut self, s: &Sun) {
        self.sun = *s;
    }

    /// what the light is multiplied by before the tone mapper (1 at first; not finite: 1)
    pub fn set_exposure(&mut self, e: f32) {
        self.exposure = if e.is_finite() { e } else { 1.0 };
    }

    pub fn exposure(&self) -> f32 {
        self.exposure
    }

    /// (engine wave 1) the wind along x and z in metres a second (none at first; not finite: none, at most 100 m/s): what
    /// moves with the air -- clouds, plants, smoke -- takes it from here.  Nothing else changes by it
    pub fn set_wind(&mut self, w: [f32; 2]) {
        self.wind = if w.iter().all(|v| v.is_finite()) { w.map(|v| v.clamp(-100.0, 100.0)) } else { [0.0; 2] };
    }

    pub fn wind(&self) -> [f32; 2] {
        self.wind
    }

    /// (2026-12-22) how restless the wind is for puffs of smoke and dust born from now on (Emitter::puff; None, as at first: it blows evenly, as
    /// strongly high up as at the ground).  Invalid for values out of range
    pub fn set_gusts(&mut self, g: Option<&crate::smoke::Gusts>) -> Result<()> {
        if let Some(g) = g {
            g.check()?;
        }
        self.gusts = g.copied();
        Ok(())
    }

    pub fn gusts(&self) -> Option<crate::smoke::Gusts> {
        self.gusts
    }

    /// (2026-12-22) what stirs the puffs in the next frames, at most smoke::STIRS_MAX (none at first).  A puff is where it would be without them,
    /// driven apart by what is there now: one that grows and fades softly is seen as air that blows and calms down.  Invalid for values out of
    /// range and for too many
    pub fn set_stirs(&mut self, v: &[crate::smoke::Stir]) -> Result<()> {
        if v.len() > crate::smoke::STIRS_MAX {
            return Err(GpuError::Invalid("Scene::set_stirs: at most smoke::STIRS_MAX"));
        }
        for s in v {
            s.check()?;
        }
        self.stirs.clear();
        self.stirs.extend_from_slice(v);
        Ok(())
    }

    pub fn stirs(&self) -> &[crate::smoke::Stir] {
        &self.stirs
    }

    /// Tonemap::Neutral at first
    pub fn set_tonemap(&mut self, t: Tonemap) {
        self.tonemap = t;
    }

    /// (G5c) the sun's shadows, None (at first) for none; Invalid for values out of range
    pub fn set_shadows(&mut self, s: Option<&Shadows>) -> Result<()> {
        if let Some(s) = s {
            s.check()?;
        }
        self.shadows = s.copied();
        Ok(())
    }

    pub fn shadows(&self) -> Option<Shadows> {
        self.shadows
    }

    /// (G5c) Some(k): the renderer's environment (Renderer::set_environment) times k lights the scene in place of
    /// Sun::ambient (until it has one, Sun::ambient does); None (at first): Sun::ambient
    pub fn set_environment(&mut self, k: Option<f32>) {
        self.environment = k.filter(|v| v.is_finite() && *v >= 0.0);
    }

    /// (G5c) the point and spot lights (all of them: they go up with the next frame); Invalid for values out of
    /// range, and nothing changes then
    pub fn set_lights(&mut self, lights: &[Light]) -> Result<()> {
        for l in lights {
            l.check()?;
        }
        self.punctual.clear();
        self.punctual.extend_from_slice(lights);
        self.punctual_dirty = true;
        Ok(())
    }

    pub fn lights(&self) -> &[Light] {
        &self.punctual
    }

    /// (G5c; tests, tools) the cascades the last prepare computed
    pub fn cascades(&self) -> &[Cascade] {
        &self.cascade_info
    }

    /// (G5c; tests, tools) a cascade's draw records and visible list after a frame's culling
    pub fn cascade_buffers(&self, k: usize) -> Option<(&Buffer, &Buffer)> {
        self.cascades.get(k).map(|v| (&v.draws, &v.visible))
    }

    /// the point of the world that is (0, 0, 0) on the GPU.  Keep it near the camera: f32 has seven
    /// digits.  Moving it uploads every instance once
    pub fn set_origin(&mut self, origin: [f64; 3]) {
        if origin != self.origin {
            self.origin = origin;
            // (where things stand in the world is the same: the far shadows' casters are not looked through again)
            self.full_moved |= !self.full_dirty;
            self.full_dirty = true;
            self.punctual_dirty = true;
            // (G7f) the particles die: their places are relative to it ((engine wave 1) the puffs live on: they keep the old one)
            if let Some(p) = &mut self.particles {
                p.ring.clear(self.time);
            }
        }
    }

    pub fn origin(&self) -> [f64; 3] {
        self.origin
    }

    /// false: every live instance is drawn (a test's comparison, a debugging aid)
    pub fn set_culling(&mut self, on: bool) {
        self.culling = on;
    }

    /// (GAME2, the region's trees) room for so many instances made with the next frame (84 bytes each on the GPU): else it doubles whenever it runs out,
    /// and that frame sends every instance anew (a million: some 60 ms).  Less than there is now changes nothing
    pub fn reserve_instances(&mut self, n: u32) {
        self.cap_wanted = n;
    }

    /// (G5d) the camera's occlusion test against a depth pyramid in two phases (docs/RENDER3D.md "Verdeckung"): true
    /// at first.  It runs when the depth attachment can be sampled (the renderer's own can) and culling is on
    pub fn set_occlusion(&mut self, on: bool) {
        self.occlusion = on;
    }

    pub fn occlusion(&self) -> bool {
        self.occlusion
    }

    /// (GAME2 wave 4b) the detail levels cross-fade (docs/RENDER3D.md "Detailstufen überblenden"): an instance whose projected
    /// size lies within `band` (a share, 0 to 1) above a level's threshold is drawn with both levels, the finer one in the
    /// pixels of a fixed 8 x 8 pattern the coarser one leaves out, the coarser one's share growing toward its threshold; below
    /// it only the coarser level, as without a band.  Fading instances draw through the MASK pipelines of their lists' meshes
    /// (lists made here, with room for them); the shadow cascades take the camera's level as without a band.  0 (the
    /// default): no fade, every picture as before.  Not for blended materials, the viewmodel or a scene of 2^24 slots or more
    /// (they switch at the threshold)
    pub fn set_lod_fade(&mut self, band: f32) {
        let band = if band.is_finite() { band.clamp(0.0, 1.0) } else { 0.0 };
        if band != self.lod_fade {
            // (the MASK lists of the levels come with the next prepare, so does their place in the table)
            if (band > 0.0) != (self.lod_fade > 0.0) {
                self.lists_dirty = true;
            }
            self.lod_fade = band;
        }
    }

    /// (GAME2 wave 4b) the band of the detail levels' cross-fade (0: none)
    pub fn lod_fade(&self) -> f32 {
        self.lod_fade
    }

    /// (GAME2 before wave 5, S31) the detail levels take an instance's projected size times `k` (finite, above 0; else 1):
    /// below 1 every level comes nearer by 1 / k, as if its error were 1 / k pixels where it was baked for one (a world baked
    /// for an error of a pixel, modeltool --stufen, at 0.5: two pixels, fewer triangles); above 1 farther.  The cascades take
    /// the camera's levels as before, the cross-fade its band of the biased size.  1 (the default): every picture as before
    pub fn set_lod_bias(&mut self, k: f32) {
        self.lod_bias = if k.is_finite() && k > 0.0 { k } else { 1.0 };
    }

    /// (S31) the detail levels' bias (1: none)
    pub fn lod_bias(&self) -> f32 {
        self.lod_bias
    }

    /// (GAME2, the terrain wave) the picture of style 1 draws the camera's MASK lists twice: first what they cover into the depth buffer
    /// alone, then their light where they are the nearest.  The picture is the same; in a wood, where a dozen leaves lie behind
    /// every pixel, each is lit once instead of a dozen times, elsewhere it costs the vertices twice.  May change with every frame.
    /// true (the default); false: in one go
    pub fn set_mask_first(&mut self, on: bool) {
        self.mask_first = on;
    }

    /// whether the MASK lists' coverage comes first
    pub fn mask_first(&self) -> bool {
        self.mask_first
    }

    /// (GAME2 wave 4b) the shadow cascades leave out casters whose shadow cannot fall on anything the camera can see
    /// (docs/RENDER3D.md "Werfer der Schatten"): the camera's view swept toward the sun as up to 12 planes, each caster's
    /// sphere grown by what the filters of its cascade reach (the normal's offset, PCF, the soft shadows' search); exact:
    /// what is left out shadows no pixel, the picture stays the same, the cascades draw less.  false (the default): every
    /// caster in a cascade's box, as before
    pub fn set_shadow_casters(&mut self, on: bool) {
        self.casters = on;
    }

    /// (GAME2 wave 4b) whether the cascades test their casters against the swept view
    pub fn shadow_casters(&self) -> bool {
        self.casters
    }

    /// (engine performance research L1, a prototype) cascade k of the sun is culled and drawn only every `every[k]`-th frame (the
    /// cascades in turn, k frames apart); in the frames between, its layer of the map keeps what it was drawn with and the
    /// receivers look it up with the cascade of then.  What stands still keeps its shadow exactly (the map is the same world);
    /// what moves casts where it was up to every[k] - 1 frames ago.  A new sun, another size or a cascade that moved more
    /// than a quarter of its radius draws at once.  All 1 (the default): every cascade every frame, as before
    pub fn set_cascade_every(&mut self, every: [u32; CASCADES_MAX]) {
        self.cascade_every = every.map(|n| n.max(1));
        if self.cascade_every == [1; CASCADES_MAX] {
            self.cascade_held = [None; CASCADES_MAX];
        }
    }

    /// (GAME2 wave 4b) the casters' test runs this frame (it is on and the sun casts)
    pub(crate) fn casters_on(&self) -> bool {
        self.casters && !self.cascade_info.is_empty()
    }

    /// (GAME2 wave 4b) the cross-fade is on and every slot fits the 24 bits a faded entry of a visible list keeps for it
    fn fading(&self, r: &Renderer) -> bool {
        (self.lod_fade > 0.0 || r.banded) && self.slots.len() < FADE_SLOTS as usize
    }

    /// (G5d; tests, tools) phase 2's draw records and visible list after a frame (laid out as draws_buffer and
    /// visible_buffer, which hold phase 1's with the occlusion test)
    pub fn late_buffers(&self) -> (&Buffer, &Buffer) {
        (&self.late.draws, &self.late.visible)
    }

    /// FrameStats of each frame: the instances found visible (a small copy per frame), the GPU's times
    pub fn set_stats(&mut self, on: bool) {
        self.stats_on = on;
    }

    /// (engine performance research L1) with set_stats(true) also a PassDetail of each frame: a GPU timestamp after every pass and,
    /// on Vulkan, after each kind of thing in the main passes (instances, impostors, plants, terrain), and the triangles of the
    /// camera's and the cascades' draw records (a copy of the cascades' records per frame).  Off (the default): the frame records
    /// what it recorded before.  The timestamps inside render passes may cost a little GPU time themselves
    pub fn set_pass_detail(&mut self, on: bool) {
        self.detail.on = on;
    }

    /// (L1) the finished frames' PassDetail since the last call (with set_stats and set_pass_detail on; as take_stats, the
    /// frames still in flight after collect_stats)
    pub fn take_pass_detail(&mut self) -> Vec<crate::detail::PassDetail> {
        self.detail.take()
    }

    /// (GAME2, the region) who runs many small jobs at once and comes back when all are done (the crate has no threads of its own): where a scene of
    /// a million instances sends them all anew, as for a new origin, they share the work.  None (the default): one thread does it
    pub fn set_hands(&mut self, hands: Option<Hands>) {
        self.hands = hands;
    }

    /// (L2) prepare's CPU time by part, measured with `clock` (microseconds; the crate has no clock of its own); None (the default):
    /// not measured
    pub fn set_cpu_clock(&mut self, clock: Option<fn() -> u64>) {
        self.cpu_clock = clock;
        self.cpu_parts.clear();
    }

    /// (L2) the last prepare's CPU time by part (set_cpu_clock), in its order: warten (the wait for this slot's frame before), listen
    /// (detail levels, lists, their records), haut (the posed figures' joints and spheres), fern (the far shadows' casters), hoch (the
    /// changed instances' rows or all of them), licht (lights, cascades, the look's blocks), zeit (the anti-aliasing over time, smoke),
    /// sichten (the views' blocks, air, particles, the far shadows' maps), gelaende, pflanzen; microseconds
    pub fn cpu_parts(&self) -> &[(&'static str, u64)] {
        &self.cpu_parts
    }

    /// (L2) a part of prepare ends (set_cpu_clock)
    fn cpu_lap(&mut self, at: &mut u64, name: &'static str) {
        if let Some(c) = self.cpu_clock {
            let now = c();
            self.cpu_parts.push((name, now.saturating_sub(*at)));
            *at = now;
        }
    }

    /// what the last prepare sent
    pub fn upload_info(&self) -> UploadInfo {
        self.upload
    }

    /// the lists as the last prepare settled them, in order (list i is what list_of holds for its instances; its draw
    /// record: ListInfo::record)
    pub fn lists(&self) -> Vec<ListInfo> {
        self.lists.iter().map(|l| ListInfo { mesh: MeshId(l.id), mirrored: l.mirrored, class: l.class, count: l.count, capacity: l.cap, room: l.room, first: l.first,
                                             record: l.record }).collect()
    }

    /// (G7f) more about the lists, in the order of lists(): double-sided or not
    pub fn list_kinds(&self) -> Vec<ListKind> {
        self.lists.iter().map(|l| ListKind { double_sided: l.double }).collect()
    }

    /// (G7f; tests, tools) the blended instances' list after a frame: 4 u32 (the vertices of a block, the instances, 0, 0),
    /// then per instance 4 u32: the bits of !(distance squared from the eye; f32), its slot, the draw record of its list
    /// (lists().record), the list's flags (1: 32-bit indices, 2: double-sided, 4: mirrored); sorted, farthest first.  Its
    /// draw: blend_drawn() and blend_blocks()
    pub fn blend_buffer(&self) -> &Buffer {
        &self.blend.buf
    }

    /// (third review; tests, tools) what the blended instances' draw reads after a frame (None before the first blended
    /// instance).  Its arguments: at byte 16 a VkDrawIndirectCommand, the vertices of a block and the blocks of all blended
    /// instances in view (before it the dispatch that made them).  The blocks, 4 u32 each: the instance's slot, the first
    /// index in its pool, the mesh's base vertex, the number of indices and from bit 29 the list's flags; instance after
    /// instance in the order of blend_buffer()
    pub fn blend_blocks(&self) -> Option<[&Buffer; 2]> {
        self.blocks.as_ref().map(|b| [&b.args, &b.buf])
    }

    /// (G7f) the last prepare found blended instances that may be drawn (a list of them has room)
    pub fn blend_drawn(&self) -> bool {
        self.blend_on
    }

    /// (tests, tools) the camera's draw records after a frame's culling: 5 u32 per list at ListInfo::record,
    /// instance_count second
    pub fn draws_buffer(&self) -> &Buffer {
        &self.view.draws
    }

    /// (tests, tools) the camera's visible list after a frame's culling: slots, a list's at ListInfo::first
    pub fn visible_buffer(&self) -> &Buffer {
        &self.view.visible
    }

    // ------------------------------------------------------------ (G7f) viewmodel, outlines, anti-aliasing

    /// (G7f) the viewmodel's lens (None at first: its instances are not drawn, the world's depth is as it was); Invalid for
    /// values out of range.  With one the world's depth takes 0 ..= 0.5 (halved: the image stays the same but where two
    /// depths tie, as GPUs interpolate depth in steps of their own), the
    /// viewmodel's 0.5 ..= 1
    pub fn set_viewmodel(&mut self, v: Option<&Viewmodel>) -> Result<()> {
        if let Some(v) = v {
            v.check()?;
        }
        self.viewmodel = v.copied();
        Ok(())
    }

    pub fn viewmodel(&self) -> Option<Viewmodel> {
        self.viewmodel
    }

    /// (G7f; tests, tools) the viewmodel's draw records and visible list after a frame (as draws_buffer, visible_buffer)
    pub fn viewmodel_buffers(&self) -> Option<(&Buffer, &Buffer)> {
        self.vm.as_ref().map(|v| (&v.draws, &v.visible))
    }

    /// (G7f) lines on the edges of the depth buffer, over the opaque image (None at first); Invalid for values out of
    /// range.  They need a depth attachment with TextureUsage::SAMPLED (the renderer's own has it): record says Invalid
    /// otherwise
    pub fn set_outline(&mut self, o: Option<&Outline>) -> Result<()> {
        if let Some(o) = o {
            o.check()?;
        }
        self.outline = o.copied();
        Ok(())
    }

    pub fn outline(&self) -> Option<Outline> {
        self.outline
    }

    /// (G7f) anti-aliasing over the finished image (Antialias::None at first)
    pub fn set_antialias(&mut self, a: Antialias) {
        // (GAME2 wave 5) over time: from its first frame on the scene notes what moves
        self.temporal.switch(a == Antialias::Temporal);
        self.antialias = a;
    }

    pub fn antialias(&self) -> Antialias {
        self.antialias
    }

    // ------------------------------------------------------------ (G7f) particles

    /// (G7f) room for this many particles (0, at first: none); a new capacity starts with none alive.  Unsupported beyond what
    /// a binding reaches
    pub fn set_particles(&mut self, capacity: u32) -> Result<()> {
        if self.particles.as_ref().map_or(0, |p| p.ring.cap) == capacity {
            return Ok(());
        }
        self.smoke = None;
        if capacity == 0 {
            self.particles = None;
            return Ok(());
        }
        if capacity as u64 * PARTICLE_BYTES > self.dev.limits().max_storage_binding as u64 || capacity > 1 << 22 {
            return Err(GpuError::Unsupported("Scene::set_particles: more than a binding reaches or one dispatch (at most 2^22)"));
        }
        let room = capacity.checked_next_power_of_two().unwrap_or(1 << 24).max(SORT_TILE);
        let list = BlendList { buf: blend_buf(&self.dev, room)?, cap: room, render: None, sort: None };
        let frame_ubo = self.dev.create_buffer(&BufferDesc { size: PFRAME_BYTES, usage: BufferUsage::UNIFORM, memory: MemoryKind::Device })?;
        self.particles = Some(Particles { ring: Ring::new(&self.dev, capacity, self.time)?, list, cs_group: None, render: None, frame_ubo });
        Ok(())
    }

    /// (G7f) the particles' room (0: none)
    pub fn particle_capacity(&self) -> u32 {
        self.particles.as_ref().map_or(0, |p| p.ring.cap)
    }

    /// (G7f) the particles' clock in seconds (the game's time; 0 at first): births and ages are read from it, so the same
    /// times give the same frames.  It should not go back
    pub fn set_time(&mut self, t: f64) {
        if !t.is_finite() {
            return;
        }
        self.time = t;
        // (the clock counts microseconds in 32 bits on the GPU: ring.rs)
        if let Some(p) = &mut self.particles {
            p.ring.set_time(t);
        }
        if let Some(p) = &mut self.smoke {
            p.ring.set_time(t);
        }
    }

    pub fn time(&self) -> f64 {
        self.time
    }

    /// (G7f) an emitter: what its particles look like and how they move; Invalid for values out of range
    pub fn add_emitter(&mut self, e: &Emitter) -> Result<EmitterId> {
        e.check()?;
        self.smoke_set.add(e);
        if let Some(k) = self.emitters.iter().position(|x| !x.live) {
            let x = &mut self.emitters[k];
            *x = EmitterSlot { e: *e, serial: 0, era: x.era, live: true };
            return Ok(EmitterId::new(k as u32, x.era));
        }
        self.emitters.push(EmitterSlot { e: *e, serial: 0, era: 0, live: true });
        Ok(EmitterId::new(self.emitters.len() as u32 - 1, 0))
    }

    fn emitter(&self, id: EmitterId) -> Result<usize> {
        match self.emitters.get(id.slot as usize) {
            Some(x) if x.live && x.era == id.era() => Ok(id.slot as usize),
            _ => Err(GpuError::Invalid("Scene: this emitter was removed")),
        }
    }

    /// (G7f) a new description (its next particles take it; the living keep theirs); its serial numbers go on
    pub fn set_emitter(&mut self, id: EmitterId, e: &Emitter) -> Result<()> {
        e.check()?;
        let k = self.emitter(id)?;
        self.smoke_set.add(e);
        self.emitters[k].e = *e;
        Ok(())
    }

    /// (G7f) the emitter goes (its living particles stay until they die)
    pub fn remove_emitter(&mut self, id: EmitterId) -> Result<()> {
        let k = self.emitter(id)?;
        let x = &mut self.emitters[k];
        x.live = false;
        x.era = x.era.wrapping_add(1);
        Ok(())
    }

    /// (G7f) `count` particles of an emitter, born now (Scene::set_time) at a point in a cone around a direction (the world's,
    /// or for a viewmodel emitter the camera's space).  They take the next places of the ring, the oldest are overwritten.
    /// Invalid without room for particles (set_particles) or for values not finite
    pub fn emit(&mut self, id: EmitterId, at: [f64; 3], dir: [f64; 3], count: u32) -> Result<()> {
        let k = self.emitter(id)?;
        if self.emitters[k].e.puff.is_some() {
            return self.emit_as(id, &Emission::new(at, dir, count));
        }
        if !(at.iter().chain(dir.iter()).all(|v| v.is_finite())) {
            return Err(GpuError::Invalid("Scene::emit: finite values"));
        }
        let origin = self.origin;
        let time = self.time;
        let Some(p) = &mut self.particles else { return Err(GpuError::Invalid("Scene::emit: no room for particles (Scene::set_particles)")) };
        let x = &mut self.emitters[k];
        let e = x.e;
        let aim = particles::Aim::new(&e, dir);
        let place = if e.viewmodel { at } else { math::sub(at, origin) };
        let serial = x.serial;
        p.ring.births(count, time, time + e.life[1] as f64, &mut |j, birth| particles::spawn(&e, &aim, serial.wrapping_add(j), place, birth));
        x.serial = x.serial.wrapping_add(count);
        Ok(())
    }

    /// (engine wave 1) `emit` with more to it: born along a way and over a span of time, carried along, larger or thinner than their emitter
    /// says, the ground under them (Emission; emitters without a Puff take all but the ground).  Invalid as emit
    pub fn emit_as(&mut self, id: EmitterId, m: &Emission) -> Result<()> {
        let k = self.emitter(id)?;
        m.check()?;
        let (origin, time) = (self.origin, self.time);
        let cap = match &self.particles {
            Some(p) if m.count > 0 => p.ring.cap,
            Some(_) => return Ok(()),
            None => return Err(GpuError::Invalid("Scene::emit: no room for particles (Scene::set_particles)")),
        };
        let x = &mut self.emitters[k];
        let (e, serial) = (x.e, x.serial);
        x.serial = x.serial.wrapping_add(m.count);
        let until = time + (e.life[1] * m.life.max(1.0)) as f64;
        let Some(puff) = &e.puff else {
            // a plain disc or streak: its emitter scaled, each from its own place and time
            let mut f = e;
            f.size = e.size.map(|v| (v * m.size).min(60000.0));
            f.radius = e.radius * m.size;
            f.speed = e.speed.map(|v| v * m.speed);
            f.life = e.life.map(|v| (v * m.life).min(particles::LIFE_MAX));
            for c in &mut f.color {
                for (v, t) in c.iter_mut().zip(m.tint) {
                    *v = (*v * t).min(60000.0);
                }
                c[3] = (c[3] * m.strength).min(1.0);
            }
            let aim = particles::Aim::new(&f, m.dir);
            let rel = |p: [f64; 3]| if e.viewmodel { p } else { math::sub(p, origin) };
            let (at, to) = (rel(m.at), rel(m.to.unwrap_or(m.at)));
            let Some(p) = &mut self.particles else { return Ok(()) };
            p.ring.births(m.count, time, until, &mut |j, birth| {
                let u = (j as f64 + 0.5) / m.count as f64;
                let place = math::add(at, math::mul(math::sub(to, at), 1.0 - u));
                let mut w = particles::spawn(&f, &aim, serial.wrapping_add(j), place, birth.wrapping_sub((u * m.over * 1e6) as u32));
                for (a, v) in w[4..7].iter_mut().zip(m.carried) {
                    *a = (f32::from_bits(*a) + v as f32).to_bits();
                }
                w
            });
            return Ok(());
        };
        if self.smoke.is_none() {
            self.smoke = Some(alloc::boxed::Box::new(crate::smoke::SceneSmoke::new(&self.dev, cap, time, self.frames.len())?));
        }
        let Some(p) = &mut self.smoke else { return Ok(()) };
        if !p.ring.alive(time) {
            p.origin = origin;
        }
        let o = p.origin;
        let g = self.gusts.unwrap_or(crate::smoke::Gusts { strength: 0.0, rise: 0.0, clock: 0.0 });
        let gust_at = if g.strength > 0.0 { crate::smoke::gust_at(&g, self.wind, m.at, p.ring.epoch) } else { 0 };
        let b = crate::smoke::Birth { gusts: [g.strength, g.rise], gust_at, emitter: &e, puff, aim: particles::Aim::new(&e, m.dir), emission: m, at: math::sub(m.at, o), to: math::sub(m.to.unwrap_or(m.at), o),
                                      ground: m.ground.map(|g| g - o[1]), wind: self.wind, time };
        p.ring.births(m.count, time, until, &mut |j, birth| crate::smoke::spawn(&b, serial.wrapping_add(j), j, birth));
        Ok(())
    }

    /// (engine wave 1) how fine smoke, dust and fire are drawn (Quality::smoke; SmokeDetail::new at first); None: not at all (their
    /// particles go on living).  Invalid for values out of range
    pub fn set_smoke(&mut self, d: Option<&SmokeDetail>) -> Result<()> {
        if let Some(d) = d {
            d.check()?;
        }
        self.smoke_set.detail = d.copied();
        Ok(())
    }

    pub fn smoke(&self) -> Option<SmokeDetail> {
        self.smoke_set.detail
    }

    /// (engine wave 1; tests, tools) the list of the last frame's puffs and streaks (a VkDrawIndirectCommand, then per puff 4 u32: its key,
    /// its place in the ring, 1 for a streak, 0; sorted), the ring of their records (32 u32 each; smoke::place reads one) and what was made
    /// ready to draw of each (40 f32: smoke.wgsl's Ready, first its place and its radius)
    pub fn smoke_buffers(&self) -> Option<(&Buffer, &Buffer, &Buffer)> {
        self.smoke.as_ref().map(|p| (p.list(), &p.ring.buf, p.ready()))
    }

    /// (engine wave 1; tests, tools) what the puffs' places are relative to (it stays while something lives, wherever the scene's goes)
    pub fn smoke_origin(&self) -> [f64; 3] {
        self.smoke.as_ref().map_or([0.0; 3], |p| p.origin)
    }

    /// (engine wave 1; tests, tools) the epoch of the puffs' clock: a record's birth counts microseconds from it
    pub fn smoke_epoch(&self) -> f64 {
        self.smoke.as_ref().map_or(0.0, |p| p.ring.epoch)
    }

    /// (G7f) every particle dies now
    pub fn clear_particles(&mut self) {
        if let Some(p) = &mut self.particles {
            p.ring.clear(self.time);
        }
        if let Some(p) = &mut self.smoke {
            p.ring.clear(self.time);
        }
    }

    /// (G7f; tests, tools) the particles' list after a frame: a VkDrawIndirectCommand (6 vertices per particle, the particles
    /// alive), then per particle 4 u32: its key (farthest first), its place in the ring, 0, 0; sorted.  None without room
    pub fn particle_buffer(&self) -> Option<&Buffer> {
        self.particles.as_ref().map(|p| &p.list.buf)
    }

    /// (G7f; tests, tools) the ring of records (particles.rs: 16 u32 each; particles::motion reads one)
    pub fn particle_records(&self) -> Option<&Buffer> {
        self.particles.as_ref().map(|p| &p.ring.buf)
    }

    /// (G7f; tests, tools) the epoch of the particles' clock: a record's birth counts microseconds from it
    pub fn particle_epoch(&self) -> f64 {
        self.particles.as_ref().map_or(0.0, |p| p.ring.epoch)
    }

    // ------------------------------------------------------------ a frame

    /// wait for the frame that last used this frame's slot, so its data can be written (the window's
    /// acquire has usually done so).  prepare does it too; call it first to tell the wait from the work.
    /// The browser cannot wait, and needs not: its writes go in queue order
    pub fn wait_slot(&mut self) -> Result<()> {
        if self.waited {
            return Ok(());
        }
        let slot = (self.frame % self.frames.len() as u64) as usize;
        if let Some((id, f)) = self.frames[slot].last {
            let done = self.patience.wait(&self.dev, id)?;
            if !done && !cfg!(target_arch = "wasm32") {
                // not marked as waited: the next call waits again (it went on writing into the
                // slot the GPU still used)
                return Err(GpuError::Timeout);
            }
            if done {
                self.collect(slot, f);
            }
            self.frames[slot].last = None;
        }
        self.waited = true;
        Ok(())
    }

    fn collect(&mut self, slot: usize, frame: u64) {
        if !self.stats_on {
            return;
        }
        let Some(rb) = &self.frames[slot].readback else { return };
        // phase 1's records, phase 2's in the second half, (G7f) the blended instances' draw last (drawn with phase 2).
        // ((GAME2 before wave 5, S32) read in lots of 2048 records: the town has 10 MB of them, and a buffer that large made
        // anew for every frame cost more than the sum; the browser answers for a buffer once, whole)
        let words = rb.size() as usize / 4 - (BLEND_HEAD / 4) as usize;
        let half = words / 2;
        let n = self.lists.len().min(half / 5);
        let mut whole = Vec::new();
        if cfg!(target_arch = "wasm32") {
            whole.resize(rb.size() as usize / 4, 0u32);
            if rb.read(0, &mut whole).is_err() {
                return;
            }
        }
        let read = |at: usize, out: &mut [u32]| -> bool {
            if whole.is_empty() {
                return rb.read(at as u64 * 4, out).is_ok();
            }
            out.copy_from_slice(&whole[at..at + out.len()]);
            true
        };
        const LOT: usize = 2048;
        let mut part = [0u32; LOT * 5];
        let mut sum = |from: usize| -> Option<u64> {
            let mut sum = 0u64;
            for at in (0..n).step_by(LOT) {
                let m = LOT.min(n - at) * 5;
                if !read(from + at * 5, &mut part[..m]) {
                    return None;
                }
                sum += part[..m].chunks_exact(5).map(|r| r[1] as u64).sum::<u64>();
            }
            Some(sum)
        };
        let mut head = [0u32; BLEND_HEAD as usize / 4];
        let (Some(early), Some(late), true) = (sum(0), sum(half), read(words, &mut head)) else { return };
        let late = late + head[1] as u64;
        let v = self.ts.as_ref().and_then(|ts| ts.read_ms(slot as u32 * STAMPS, STAMPS).ok());
        if let Some(v) = &v {
            let p = crate::STAMP_PLANTS as usize;
            // (nobody asks: the last few hundred stay)
            if self.passes.len() >= 512 {
                self.passes.remove(0);
            }
            self.passes.push(PassTimes { frame, plants: [v[p + 1] - v[p], v[p + 2] - v[p + 1]], far: v[p + 4] - v[p + 3] });
        }
        let mut cascades = [[0.0; 2]; CASCADES_MAX];
        let (mut draw, mut occlusion) = (0.0, [0.0; 3]);
        if let Some(v) = &v {
            // stamps: 0 start, 1 uploads, 2 the camera's culling, 3 + k cascade k's culling, 7 + k its pass, 11 the
            // (phase 1) main pass, 12 the pyramid, 13 phase 2's culling, 14 its pass
            for (k, c) in cascades.iter_mut().enumerate() {
                *c = [v[3 + k] - v[2 + k], v[7 + k] - v[6 + k]];
            }
            occlusion = [v[12] - v[11], v[13] - v[12], v[14] - v[13]];
            draw = v[11] - v[10] + occlusion[2];
        }
        let stamps = v.map(|v| [v[0], v[1], v[2], v[14]]);
        self.finished.push(FrameStats { frame, visible: early + late, late, stamps, cascades, draw, occlusion });
        // (L1) the pass detail of the same frame
        if self.detail.on {
            self.detail.collect(slot, frame, rb, half);
        }
    }

    /// the finished frames' stats since the last call
    pub fn take_stats(&mut self) -> Vec<FrameStats> {
        core::mem::take(&mut self.finished)
    }

    /// after Device::wait_idle: the stats of what was still in flight
    pub fn collect_stats(&mut self) {
        for slot in 0..self.frames.len() {
            if let Some((_, f)) = self.frames[slot].last.take() {
                self.collect(slot, f);
            }
        }
        self.finished.sort_by_key(|s| s.frame);
    }

    /// new capacities: new buffers, then every slot again
    fn grow(&mut self, r: &Renderer) -> Result<()> {
        let res = self.grow_buffers(r);
        if res.is_err() {
            // a buffer that could not be made: the capacities raised before it no longer fit
            // the buffers there are -- they all start again at the next frame (everything made
            // anew and uploaded whole)
            (self.cap, self.list_cap, self.info_cap, self.visible_cap, self.punctual_cap) = (0, 0, 0, 0, 0);
            self.full_dirty = true;
            self.lists_dirty = true;
            self.punctual_dirty = true;
        }
        res
    }

    /// (third review) the blended instances' blocks with room for blocks_need of them and the sums over the sorted list's
    /// places; the buffers stay while they are large enough, the groups are new
    fn make_blocks(&self, r: &Renderer) -> Result<Blocks> {
        let dev = &self.dev;
        let cap = self.blocks_need.checked_next_power_of_two().filter(|&c| c <= r.max_blocks).unwrap_or(self.blocks_need).max(BLOCK_TILE as u64);
        let Ok(cap) = u32::try_from(cap) else { return Err(GpuError::Unsupported("Scene: too many blended instances")) };
        let (n, n1) = (self.blend.cap as u64, self.blend.cap.div_ceil(BLOCK_TILE));
        let words = n + n1 as u64 + n1.div_ceil(BLOCK_TILE) as u64;
        let old = self.blocks.as_ref();
        let (buf, cap) = match old.filter(|b| b.cap as u64 >= self.blocks_need) {
            Some(b) => (b.buf.clone(), b.cap),
            None => (storage(dev, cap as u64 * BLOCK_BYTES, BufferUsage::NONE)?, cap),
        };
        let args = match old {
            Some(b) => b.args.clone(),
            None => storage(dev, BLEND_ARGS, BufferUsage::INDIRECT)?,
        };
        let sums = match old.filter(|b| b.sums.size() >= words * 4) {
            Some(b) => b.sums.clone(),
            None => storage(dev, words * 4, BufferUsage::NONE)?,
        };
        let sums_group = dev.create_bind_group(&BindGroupDesc {
            layout: &r.blocks_layout,
            entries: &[entry(0, &self.blend.buf), entry(1, &self.late.draws), entry(2, &sums), entry(3, &args)],
        })?;
        let expand_group = dev.create_bind_group(&BindGroupDesc {
            layout: &r.expand_layout,
            entries: &[entry(0, &self.blend.buf), entry(1, &self.late.draws), entry(4, &buf), entry(5, &sums)],
        })?;
        Ok(Blocks { buf, cap, args, sums, sums_group, expand_group })
    }

    fn grow_buffers(&mut self, r: &Renderer) -> Result<()> {
        let dev = self.dev.clone();
        let none = BufferUsage::NONE;
        let mut groups = false;
        let need = self.slots.len() as u32;
        if need > r.max_instances {
            return Err(GpuError::Unsupported("Scene: more instances than this device's bindings and one dispatch reach"));
        }
        if need.max(self.cap_wanted.min(r.max_instances)) > self.cap {
            self.cap = need.max(if self.cap_wanted > self.cap { self.cap_wanted } else { self.cap.saturating_mul(2) }).min(r.max_instances);
            self.spheres = storage(&dev, self.cap as u64 * 16, none)?;
            self.list_of = storage(&dev, self.cap as u64 * 4, none)?;
            self.instances = storage(&dev, self.cap as u64 * 64, none)?;
            // (G5d) (cleared with the full upload that follows)
            self.hidden = storage(&dev, hidden_bytes(self.cap), none)?;
            self.full_dirty = true;
            groups = true;
        }
        let lists = self.lists.len() as u32;
        let mut draws_new = false;
        if lists > self.list_cap {
            self.list_cap = lists.max(self.list_cap * 2);
            self.template = dev.create_buffer(&BufferDesc { size: self.list_cap as u64 * DRAW_BYTES, usage: none, memory: MemoryKind::Device })?;
            draws_new = true;
            self.lists_dirty = true;
            // (G7f) the culling's groups bind the draw records: new ones with them.  Until G7f only a list_first that grew at
            // the same time made them anew; once detail levels had grown it earlier, the culling counted into the old
            // records and the frame drew nothing (found by the random sequence of the test `remove`)
            groups = true;
        }
        // (G5d) the lists' records and their detail levels
        let info = lists + self.levels.len() as u32;
        if info > self.info_cap {
            self.info_cap = info.max(self.info_cap * 2);
            self.list_first = storage(&dev, self.info_cap as u64 * 16, none)?;
            self.lists_dirty = true;
            groups = true;
        }
        let room = self.room_all;
        if room > u32::MAX as u64 {
            return Err(GpuError::Unsupported("Scene: the visible lists have grown too large"));
        }
        // (G7f) room for every blended instance in the blended instances' list (a power of two of tiles: the sort's)
        let mut blend_new = false;
        if self.blend_need > self.blend.cap {
            let cap = self.blend_need.checked_next_power_of_two().ok_or(GpuError::Unsupported("Scene: too many blended instances"))?.max(SORT_TILE);
            self.blend = BlendList { buf: blend_buf(&dev, cap)?, cap, render: None, sort: None };
            blend_new = true;
            groups = true;
        }
        // (third review) room for their blocks (blocks_need is at most the device's, or a block per instance), and for the
        // sums over the list
        let blocks_new = blend_new || self.blocks.as_ref().is_none_or(|b| self.blocks_need > b.cap as u64);
        let mut visible_new = false;
        if room as u32 > self.visible_cap {
            self.visible_cap = (room as u32).max(self.visible_cap.saturating_mul(2));
            visible_new = true;
            groups = true;
        }
        // (G5c) room for the point and spot lights
        let mut punctual_new = false;
        if self.punctual.len() as u32 > self.punctual_cap {
            self.punctual_cap = (self.punctual.len() as u32).max(self.punctual_cap * 2);
            self.punctual_buf = storage(&dev, self.punctual_cap as u64 * PUNCTUAL_BYTES, none)?;
            self.punctual_dirty = true;
            punctual_new = true;
        }
        // (G5c) a view per cascade of the sun's shadows
        let want = self.shadows.map_or(0, |s| s.cascades as usize);
        while self.cascades.len() < want {
            let v = view_lists(&dev, r, self.list_cap, self.visible_cap, &self.spheres, &self.list_of, &self.list_first, &self.instances, &self.lights, &self.punctual_buf,
                               &self.hidden, &self.blend.buf, None)?;
            self.cascades.push(v);
        }
        // (G7f) the viewmodel's view
        let mut vm_new = false;
        if self.viewmodel.is_some() && self.vm.is_none() {
            self.vm = Some(view_lists(&dev, r, self.list_cap, self.visible_cap, &self.spheres, &self.list_of, &self.list_first, &self.instances, &self.lights,
                                      &self.punctual_buf, &self.hidden, &self.blend.buf, None)?);
            vm_new = true;
        }
        // (GAME2 engine wave 1) the far shadows' view from above
        if let Some(f) = self.far.as_mut().filter(|f| f.view.is_none()) {
            f.view = Some(view_lists(&dev, r, self.list_cap, self.visible_cap, &self.spheres, &self.list_of, &self.list_first, &self.instances, &self.lights, &self.punctual_buf,
                                     &self.hidden, &self.blend.buf, None)?);
        }
        let (list_cap, visible_cap) = (self.list_cap, self.visible_cap);
        let far = self.far.iter_mut().filter_map(|f| f.view.as_mut());
        for v in [&mut self.view, &mut self.late].into_iter().chain(self.cascades.iter_mut()).chain(self.vm.iter_mut()).chain(far) {
            if draws_new {
                v.draws = storage(&dev, list_cap as u64 * DRAW_BYTES, BufferUsage::INDIRECT)?;
            }
            if visible_new {
                v.visible = storage(&dev, visible_cap as u64 * 4, BufferUsage::NONE)?;
            }
            if groups {
                v.group = cull_group(&dev, r, &v.ubo, &self.spheres, &self.list_of, &self.list_first, &v.draws, &v.visible, &self.hidden, &self.blend.buf)?;
            }
            if groups || punctual_new || self.seen_materials != r.bindings_gen {
                v.render = render_group(&dev, r, &v.ubo, &self.instances, &self.lights, &v.visible, &self.punctual_buf)?;
            }
        }
        // (third review) the blended instances' blocks and their groups (the list, phase 2's draw records: the meshes)
        if self.blend_on && (blocks_new || groups || draws_new) {
            self.blocks = Some(self.make_blocks(r)?);
        }
        // (G7f) the blended instances' groups: their draw (the camera's uniform block, instances, lights, materials, their
        // blocks, vertices, both index pools) and their sort, when something in them changed
        if let (true, Some(b)) = (self.blend_on && (self.blend.render.is_none() || groups || draws_new || blocks_new || punctual_new || self.seen_materials != r.bindings_gen), &self.blocks) {
            self.blend.render = Some(dev.create_bind_group(&BindGroupDesc {
                layout: &r.blend_layout,
                entries: &[entry(0, &self.view.ubo), entry(1, &self.instances), entry(2, &self.lights), entry(3, &r.material_buf), entry(5, &r.vertices.buf),
                           entry(6, &self.punctual_buf), entry(7, &b.buf), entry(9, &r.indices16.buf), entry(10, &r.indices32.buf), look_entry(&self.lights)],
            })?);
        }
        if self.blend_on && (self.blend.sort.is_none() || blend_new) {
            self.blend.sort = Some(dev.create_bind_group(&BindGroupDesc { layout: &r.sort_layout, entries: &[entry(0, &self.blend.buf)] })?);
        }
        // (G7f) the particles' groups: their motion (the frame, the ring, the list), their sort, their draw (the camera's and
        // the viewmodel's uniform blocks, the lights)
        if let Some(p) = &mut self.particles {
            if p.cs_group.is_none() {
                p.cs_group = Some(dev.create_bind_group(&BindGroupDesc { layout: &r.post.particles_cs_layout, entries: &[entry(0, &p.frame_ubo), entry(1, &p.ring.buf), entry(2, &p.list.buf)] })?);
                p.list.sort = Some(dev.create_bind_group(&BindGroupDesc { layout: &r.sort_layout, entries: &[entry(0, &p.list.buf)] })?);
                p.render = None;
            }
            if p.render.is_none() || vm_new {
                let vm_ubo = self.vm.as_ref().map_or(&self.view.ubo, |v| &v.ubo);
                p.render = Some(dev.create_bind_group(&BindGroupDesc {
                    layout: &r.post.particles_layout,
                    entries: &[entry(0, &p.frame_ubo), entry(1, &p.ring.buf), entry(3, &self.view.ubo), entry(4, vm_ubo), entry(5, &self.lights), entry(6, &p.list.buf)],
                })?);
            }
        }
        if groups {
            for f in &mut self.frames {
                f.scatter_group = None;
            }
        }
        self.seen_materials = r.bindings_gen;
        Ok(())
    }

    /// the lists' places and draw records, when their layout changed
    fn upload_lists(&mut self, r: &Renderer, slot: usize) -> Result<()> {
        self.lists_up = None;
        if !self.lists_dirty || self.lists.is_empty() {
            return Ok(());
        }
        let n = self.lists.len();
        // the draw records by width of indices, alpha class and side: each combination's lists side by side (one
        // multi-draw per side and class in the main pass, and the shadow passes' pipelines take both sides), in a run the
        // lists in their order.  ((G7f) the viewmodel's after the world's, (GAME2 wave 4b) impostors apart: List::run)
        let mut next = [0u32; RUNS];
        let mut at = 0;
        self.runs.clear();
        for k in 0..RUNS {
            next[k] = at;
            let count = self.run_n[k];
            if count > 0 {
                let (mirrored, double, rest) = (k % 2 == 1, k / 2 % 2 == 1, k / 4);
                let (class, rest) = ([AlphaClass::Opaque, AlphaClass::Mask, AlphaClass::Blend][rest % 3], rest / 3);
                self.runs.push(Run { first: at, count, wide: rest % 2 == 1, mirrored, class, double, vm: rest / 4 == 1, room: false, imp: rest / 2 % 2 == 1, of: k as u32 });
            }
            at += count;
        }
        self.runs_dirty = true;
        let (places, draws) = (&mut self.scratch_places, &mut self.scratch_draws);
        places.clear();
        places.reserve(n + self.levels.len());
        draws.resize(n, [0; 5]);
        self.order.resize(n, 0);
        let mut first = 0u32;
        for (i, l) in self.lists.iter_mut().enumerate() {
            l.first = first;
            let run = l.run();
            l.record = next[run];
            next[run] += 1;
            self.order[l.record as usize] = i as u32;
            // (G5d) its detail levels: threshold and list (u32::MAX: not drawn), after the lists: the lists of the
            // same side and class
            // (G7f) the number of levels and the list's flags (cull.wgsl: 32-bit indices, double-sided, mirrored, blended)
            let flags = (l.vm as u32) << 27 | (l.wide as u32) << 28 | (l.double as u32) << 29 | (l.mirrored as u32) << 30 | ((l.class == AlphaClass::Blend) as u32) << 31;
            // ((GAME2 foundation round, S35) bits 16 to 20: the views the mesh is left out of)
            let v = r.views.get(l.mesh as usize).copied().unwrap_or(0);
            // ((GAME2 engine wave 1) bit 21: no caster of the far shadows)
            let views = ((v & !crate::VIEWS_FAR) as u32) << 16 | if v & crate::VIEWS_FAR == 0 { crate::far_shadow::FAR_BIT } else { 0 };
            // ((GAME2, the region's trees) bits 22 to 26: the mesh's own band)
            let views = views | (r.lod_bands.get(l.mesh as usize).copied().unwrap_or(0) as u32) << 22;
            places.push([first, n as u32 + l.levels_at, l.levels_n | views | flags, l.record]);
            // (Basis: no first instance is sure to work: the list's start is an offset of the vertex buffer)
            let [indices, first_index, base_vertex] = self.shapes[i];
            draws[l.record as usize] = [indices, 0, first_index, base_vertex, if r.multi { first } else { 0 }];
            first += l.cap;
        }
        places.extend_from_slice(&self.levels);
        self.info_len = places.len() as u32;
        let info = self.info_len as u64 * 16;
        let size = info + n as u64 * DRAW_BYTES;
        // (the frame's own buffer: its last frame is done)
        let f = &mut self.frames[slot];
        if f.lists.as_ref().is_none_or(|b| b.size() < size) {
            f.lists = Some(self.dev.create_buffer(&BufferDesc { size: size.next_power_of_two().max(1 << 14), usage: BufferUsage::NONE, memory: MemoryKind::Upload })?);
        }
        let Some(up) = &f.lists else { return Ok(()) };
        up.write(0, places)?;
        up.write(info, draws)?;
        self.lists_dirty = false;
        self.upload.lists = true;
        self.upload.bytes += size;
        self.lists_up = Some(up.clone());
        Ok(())
    }

    /// which runs have room this frame (rooms change with the lists' instances, the runs only with the lists' layout)
    fn mark_runs(&mut self) {
        if core::mem::take(&mut self.runs_dirty) {
            for run in &mut self.runs {
                run.room = self.run_live[run.of as usize] > 0;
            }
        }
    }

    /// every slot, from a temporary buffer: spheres, list_of, instances
    fn upload_all(&mut self, r: &Renderer) -> Result<()> {
        let n = self.slots.len();
        if n == 0 {
            self.full_dirty = false;
            return Ok(());
        }
        const CHUNK: usize = 4096;
        let size = n as u64 * 84;
        let up = self.dev.create_buffer(&BufferDesc { size, usage: BufferUsage::NONE, memory: MemoryKind::Upload })?;
        let (origin, cam, bounds) = (self.origin, self.camera, &r.bounds[..]);
        let work = |chunk: &mut [Slot], (spheres, lists, words): &mut Part| {
            spheres.clear();
            lists.clear();
            words.clear();
            for s in chunk.iter_mut() {
                s.dirty = false;
                if s.live {
                    let (sphere, w) = records(s, bounds, origin, &cam);
                    spheres.push(sphere);
                    lists.push(s.list);
                    words.push(w);
                } else {
                    spheres.push(FREE_SPHERE);
                    lists.push(0);
                    words.push([0; INSTANCE_WORDS]);
                }
            }
        };
        let send = |k: usize, (spheres, lists, words): &Part| -> Result<()> {
            let at = (k * CHUNK) as u64;
            up.write(at * 16, spheres)?;
            up.write(n as u64 * 16 + at * 4, lists)?;
            up.write(n as u64 * 20 + at * 64, words)
        };
        let part = || -> Part { (Vec::with_capacity(CHUNK), Vec::with_capacity(CHUNK), Vec::with_capacity(CHUNK)) };
        // (many hands: so many chunks to a job.  In the browser a buffer belongs to its thread)
        #[cfg(not(target_arch = "wasm32"))]
        let hands = self.hands.filter(|_| n > 8 * CHUNK);
        #[cfg(target_arch = "wasm32")]
        let hands: Option<Hands> = None;
        match hands {
            #[cfg(not(target_arch = "wasm32"))]
            Some(run) => {
                const JOB: usize = 4;
                let failed = core::sync::atomic::AtomicBool::new(false);
                let (work, send, part, failed) = (&work, &send, &part, &failed);
                run(self.slots.chunks_mut(CHUNK * JOB).enumerate().map(|(j, many)| {
                    Box::new(move || {
                        let mut p = part();
                        for (i, chunk) in many.chunks_mut(CHUNK).enumerate() {
                            work(chunk, &mut p);
                            if send(j * JOB + i, &p).is_err() {
                                failed.store(true, core::sync::atomic::Ordering::Relaxed);
                            }
                        }
                    }) as Box<dyn FnOnce() + Send + '_>
                }).collect());
                if failed.load(core::sync::atomic::Ordering::Relaxed) {
                    return Err(GpuError::Invalid("Scene: the instances' way to the GPU"));
                }
            }
            _ => {
                let mut p = part();
                for (k, chunk) in self.slots.chunks_mut(CHUNK).enumerate() {
                    work(chunk, &mut p);
                    send(k, &p)?;
                }
            }
        }
        self.dirty.clear();
        self.full_dirty = false;
        self.full_moved = false;
        // (G5d) every slot counts as seen again
        self.reset_hidden = true;
        self.upload.full = true;
        self.upload.bytes += size;
        self.full_up = Some(up);
        Ok(())
    }

    /// the changed slots, for the scatter shader
    fn upload_changes(&mut self, r: &Renderer, slot: usize) -> Result<()> {
        let k = self.dirty.len();
        self.changed = k as u32;
        if k == 0 {
            return Ok(());
        }
        let mut rows = core::mem::take(&mut self.scratch);
        rows.clear();
        let (origin, cam) = (self.origin, self.camera);
        for &i in &self.dirty {
            let s = &mut self.slots[i as usize];
            s.dirty = false;
            let mut row = [0u32; CHANGE_WORDS];
            row[0] = i;
            if s.live {
                let (sphere, w) = records(s, &r.bounds, origin, &cam);
                row[1] = s.list;
                for j in 0..4 {
                    row[4 + j] = sphere[j].to_bits();
                }
                row[8..8 + INSTANCE_WORDS].copy_from_slice(&w);
            } else {
                for j in 0..4 {
                    row[4 + j] = FREE_SPHERE[j].to_bits();
                }
            }
            rows.push(row);
        }
        self.dirty.clear();
        let bytes = k as u64 * CHANGE_WORDS as u64 * 4;
        let f = &mut self.frames[slot];
        if f.changes.as_ref().is_none_or(|b| b.size() < bytes) {
            let size = bytes.next_power_of_two().max(1 << 14);
            f.changes = Some(self.dev.create_buffer(&BufferDesc { size, usage: BufferUsage::STORAGE, memory: MemoryKind::Upload })?);
            f.scatter_group = None;
        }
        let Some(buf) = &f.changes else { return Ok(()) };
        buf.write(0, &rows)?;
        if f.scatter_group.is_none() {
            f.scatter_group = Some(self.dev.create_bind_group(&BindGroupDesc {
                layout: &r.scatter_layout,
                entries: &[entry(0, buf), entry(1, &self.spheres), entry(2, &self.list_of), entry(3, &self.instances), entry(4, &self.hidden)],
            })?);
        }
        self.scratch = rows;
        self.upload.changed = k as u32;
        self.upload.bytes += bytes;
        Ok(())
    }

    /// (GAME2 engine wave 1; prepare, before the changed slots go up) the casters that came, went or moved
    pub(crate) fn far_changes(&mut self, r: &Renderer) {
        let Some(mut f) = self.far.take() else { return };
        // (a mesh whose instances are all new is looked at with what is new: going through every instance took 10 ms in a land full of trees)
        let all = self.full_dirty && !self.full_moved || f.seen_gen != r.far_gen && {
            let n = r.far_gen.wrapping_sub(f.seen_gen);
            n > r.far_log.len() as u64 || {
                let mut meshes: Vec<u32> = r.far_log[r.far_log.len() - n as usize..].to_vec();
                meshes.sort_unstable();
                meshes.dedup();
                let live: u64 = meshes.iter().map(|&m| self.mesh_use.get(m as usize).map_or(0, |u| u.n as u64)).sum();
                let new = self.dirty.iter().filter(|&&i| { let s = &self.slots[i as usize]; s.live && meshes.binary_search(&(slot(s.mesh) as u32)).is_ok() }).count() as u64;
                new < live
            }
        };
        f.seen_gen = r.far_gen;
        let place = |s: &Scene, i: usize| -> Option<[f32; 4]> {
            let q = &s.slots[i];
            if !q.live || !r.casts_far(slot(q.mesh)) {
                return None;
            }
            let (c, rad) = r.bounds[slot(q.mesh)];
            let k = q.t.scale.iter().fold(0.0f64, |a, v| a.max(v.abs() as f64));
            let m = math::rotation(q.t.rot);
            let v = [c[0] * q.t.scale[0] as f64, c[1] * q.t.scale[1] as f64, c[2] * q.t.scale[2] as f64];
            let p = [0, 1, 2].map(|a| q.t.pos[a] + m[0][a] * v[0] + m[1][a] * v[1] + m[2][a] * v[2]);
            Some([p[0] as f32, p[1] as f32, p[2] as f32, (rad * k) as f32])
        };
        if all {
            for i in 0..self.slots.len() {
                let now = place(self, i);
                f.look(i, now);
            }
        } else {
            for k in 0..self.dirty.len() {
                let i = self.dirty[k] as usize;
                let now = place(self, i);
                f.look(i, now);
            }
        }
        self.far = Some(f);
    }

    /// the frame's data for Renderer::record: waits for this slot's last frame, sends what changed
    pub fn prepare(&mut self, r: &mut Renderer) -> Result<()> {
        if !Arc::ptr_eq(&self.counts, &r.counts) {
            return Err(GpuError::Invalid("Scene::prepare: another Renderer than its own"));
        }
        // (G7f) an orthographic camera's values
        self.camera.check()?;
        self.cpu_parts.clear();
        let mut lap = self.cpu_clock.map_or(0, |c| c());
        self.wait_slot()?;
        self.cpu_lap(&mut lap, "warten");
        self.seen_removals = r.removals;
        // (G5d) new detail levels: new spheres of their meshes' instances ((GAME2 before wave 5, S32) the lists' tables, and the
        // draw records of a new mesh in an old slot: fit_lists)
        self.mark_levels(r);
        // the last prepare never reached a submission, or failed half way: what it sent is lost
        if self.sent {
            self.full_dirty = true;
            self.full_moved = false;
            self.lists_dirty = true;
            self.punctual_dirty = true;
            r.resend_materials();
            // (G7f) the particles it sent are born again
            if let Some(p) = &mut self.particles {
                p.ring.again();
            }
            if let Some(p) = &mut self.smoke {
                p.ring.again();
            }
        }
        // (G7f) the viewmodel's instances follow the camera: their records again when it moved
        if self.viewmodel.is_some() && !self.vm_slots.is_empty() && self.vm_camera != Some(self.camera) {
            self.vm_camera = Some(self.camera);
            for k in 0..self.vm_slots.len() {
                let i = self.vm_slots[k];
                self.mark(i);
            }
        }
        self.sent = true;
        self.prepared = false;
        self.stale = false;
        let slot = (self.frame % self.frames.len() as u64) as usize;
        self.slot = slot;
        self.upload = UploadInfo::default();
        // (G5d) a new buffer of bits is cleared by the frame that first uses it (and by every full upload)
        self.reset_hidden = core::mem::take(&mut self.hidden_fresh);
        self.full_up = None;
        self.changed = 0;
        self.upload.bytes += r.prepare_materials()?;
        self.settle_lists(r);
        self.fit_lists(r);
        // (G7f) the viewmodel draws no blended instances
        if self.vm_blend {
            return Err(GpuError::Invalid("Scene::prepare: an instance of the viewmodel has a blended material"));
        }
        self.grow(r)?;
        self.upload_lists(r, slot)?;
        self.mark_runs();
        // this device's stats need a read-back per frame and timestamps
        if self.stats_on {
            if self.ts.is_none() && self.dev.features().timestamps {
                self.ts = Some(self.dev.create_timestamps(STAMPS * self.frames.len() as u32)?);
            }
            // (G5d) phase 1's records, then phase 2's, (G7f) then the blended instances' draw
            let size = 2 * self.list_cap as u64 * DRAW_BYTES + BLEND_HEAD;
            let f = &mut self.frames[slot];
            if f.readback.as_ref().is_none_or(|b| b.size() < size) {
                f.readback = Some(self.dev.create_buffer(&BufferDesc { size, usage: BufferUsage::NONE, memory: MemoryKind::Readback })?);
            }
            // (L1) the pass detail's timestamps and the cascades' read-back
            if self.detail.on {
                let imp: Vec<(u32, u32)> = self.runs.iter().filter(|r| r.imp).map(|r| (r.first, r.count)).collect();
                let c = self.cascades().len();
                self.detail.prepare(&self.dev, slot, self.frames.len(), self.list_cap, self.lists.len(), imp, c)?;
            }
        }
        self.cpu_lap(&mut lap, "listen");
        // (GAME2 wave 2a) the spheres of posed instances, the skinning pass's jobs and palettes (skin.rs)
        self.prepare_skin(r, slot)?;
        self.cpu_lap(&mut lap, "haut");
        // (GAME2 engine wave 1) what casts far shadows and came, went or moved
        self.far_changes(r);
        self.cpu_lap(&mut lap, "fern");
        let k = self.dirty.len();
        if self.full_dirty || (k > 4096 && k * 8 > self.slots.len()) {
            self.upload_all(r)?;
        } else {
            self.upload_changes(r, slot)?;
        }
        self.cpu_lap(&mut lap, "hoch");
        let s = &self.sun;
        let d = math::norm(s.direction);
        let tm = if self.tonemap == Tonemap::Neutral { 1.0 } else { 0.0 };
        let mut lights = [0.0f32; crate::LIGHTS_BYTES as usize / 4];
        lights[..12].copy_from_slice(&[d[0] as f32, d[1] as f32, d[2] as f32, self.exposure, s.color[0], s.color[1], s.color[2], tm, s.ambient[0], s.ambient[1], s.ambient[2], 0.0]);
        // (G5c) the sun's cascades
        self.cascade_info = match &self.shadows {
            Some(sh) => {
                r.shadow.ensure(&self.dev, sh.size)?;
                shadow::cascades(&self.camera, s.direction, sh)
            }
            None => Vec::new(),
        };
        // (L1 prototype) the cascades not drawn this frame keep the cascade of their map (set_cascade_every)
        self.cascade_skip = [false; CASCADES_MAX];
        if self.cascade_every != [1; CASCADES_MAX] {
            let sun = self.sun.direction;
            for (k, c) in self.cascade_info.iter_mut().enumerate().take(CASCADES_MAX) {
                let n = self.cascade_every[k] as u64;
                let keep = match self.cascade_held[k] {
                    Some((h, d)) => {
                        let moved = math::len(math::sub(h.center, c.center));
                        n > 1 && (self.frame + k as u64) % n != 0 && d == sun && h.radius == c.radius && h.texel == c.texel && moved < 0.25 * c.radius
                    }
                    None => false,
                };
                if keep {
                    *c = self.cascade_held[k].map_or(*c, |h| h.0);
                    self.cascade_skip[k] = true;
                } else {
                    self.cascade_held[k] = Some((*c, sun));
                }
            }
        }
        lights[12] = self.cascade_info.len() as f32;
        lights[13] = self.shadows.map_or(1.0, |sh| sh.size as f32);
        // (G5c) the environment: on (its strength), its cube's top level, the harmonics
        if let (Some(k), Some(env)) = (self.environment, &r.env) {
            lights[80] = k.max(1e-30);
            lights[81] = (env.levels.len() - 1) as f32;
            for (i, c) in env.sh.iter().enumerate() {
                lights[84 + i * 4..87 + i * 4].copy_from_slice(c);
            }
        }
        // (G5c) the point and spot lights, when they changed (or the origin did, or what went up was lost)
        lights[14] = self.punctual.len() as f32;
        self.punctual_up = 0;
        if self.punctual_dirty && !self.punctual.is_empty() {
            let n = self.punctual.len();
            let bytes = n as u64 * PUNCTUAL_BYTES;
            let f = &mut self.frames[slot];
            if f.punctual.as_ref().is_none_or(|b| b.size() < bytes) {
                f.punctual = Some(self.dev.create_buffer(&BufferDesc { size: bytes.next_power_of_two().max(1024), usage: BufferUsage::NONE, memory: MemoryKind::Upload })?);
            }
            let words: Vec<[f32; 16]> = self.punctual.iter().map(|l| l.words(self.origin)).collect();
            if let Some(b) = &f.punctual {
                b.write(0, &words)?;
            }
            self.punctual_up = n as u32;
            self.upload.bytes += bytes;
        }
        self.punctual_dirty = false;
        // (G7f) the particles born since the last prepare, into this frame's upload buffer
        if let Some(p) = &mut self.particles {
            self.upload.bytes += p.ring.upload(&self.dev, &mut self.frames[slot].spawn)?;
        }
        // (GAME2 wave 2b) the picture of style 1: how the scene is drawn this frame, its pipelines, its blocks in the stage
        let terrain = self.terrain.as_ref().map(|t| {
            let d = &t.desc;
            let first = d.layers[0].map_or(1.0, |l| l.scale as f64);
            ([d.triplanar, d.normals], core::array::from_fn(|k| d.layers[k].map_or(first, |l| l.scale as f64)))
        });
        // (the look's pipelines its lists draw with: the renderer makes those it lacks)
        let ground = self.terrain.as_ref().is_some_and(|t| t.grounded());
        let mut need = crate::look::Need { blend: self.blend_on, terrain: self.terrain.is_some() && !ground, terrain_ground: ground, ..Default::default() };
        for run in &self.runs {
            // (GAME2 wave 4b) impostors: their own pipeline
            if run.imp {
                need.impostor = true;
            } else if run.class != AlphaClass::Blend {
                need.main[run.double as usize][run.class.index().min(1)][run.mirrored as usize] = true;
            }
        }
        let mip_bias = self.temporal.mip_shift(&self.camera, r.depth.as_ref().map_or(0, |d| d.height()));
        let fr = crate::look::Frame { camera: &self.camera, sun: &self.sun, origin: self.origin, time: self.time, viewmodel: self.viewmodel.is_some(),
                                      tonemap: self.tonemap == Tonemap::Neutral, terrain, stage: &self.frames[slot].stage, need,
                                      temporal: self.temporal.on, turn: self.temporal.turn(), mip_bias,
                                      plants: self.terrain.is_some() && self.plants.as_ref().is_some_and(|p| p.wanted()), far: self.far.is_some() };
        crate::look::prepare(&mut self.look, r, &fr, &mut lights)?;
        if let Some(t) = &mut self.terrain {
            t.look = self.look.variant;
        }
        self.cpu_lap(&mut lap, "licht");
        // (GAME2 wave 5) the anti-aliasing over time: this frame's shift, what moved since the last one
        let size = r.depth.as_ref().map_or((0, 0), |d| (d.width(), d.height()));
        let shift = self.shift(size);
        let depth = if self.viewmodel.is_some() { (0.5, 0.0) } else { (1.0, 0.0) };
        {
            let mut block = self.camera.view_block(self.origin, depth);
            block[51] *= self.lod_bias;
            let fr = crate::temporal::Frame { block, size, viewmodel: self.viewmodel, exposure: self.exposure };
            self.prepare_temporal(r, slot, &fr)?;
            // (engine wave 1) smoke, dust and fire: the renderer's part with the first emitter that wants it, then this frame's
            let hdr = self.look.variant.is_some_and(|v| v != crate::look::Variant::Plain);
            r.smoke_ready(&self.smoke_set, hdr)?;
            if let Some(p) = &mut self.smoke {
                let s = &self.sun;
                let fr = crate::smoke::Frame { stirs: &self.stirs, settings: self.smoke_set, time: self.time, camera: &self.camera, origin: self.origin, sun: math::norm(s.direction), ambient: s.ambient, sky: self.look.sky,
                                               block: &block, shift, before: self.temporal.before_now, size, viewmodel: self.viewmodel.is_some(), air: self.look.air.is_some(), lights: &self.lights,
                                               punctual: (&self.punctual_buf, self.punctual_cap) };
                self.upload.bytes += p.prepare(r, slot, &fr)?;
            }
        }
        self.cpu_lap(&mut lap, "zeit");
        // (GAME2, the region) sheets of water on their way up
        if !self.water_next.is_empty() {
            r.water_ready()?;
            self.upload.bytes += self.water_coming(r)?;
        }
        let f = &self.frames[slot];
        // (G5d) the cascades take the camera's detail levels; (G7f) with a viewmodel the world's depth takes 0 ..= 0.5
        let mut view = self.camera.view_block(self.origin, depth);
        if shift != [0.0; 2] {
            Scene::shifted(&mut view, shift);
        }
        // (GAME2 wave 4b) the cross-fade's band (the camera's views only: the cascades take the levels without it)
        // ((GAME2, the region's trees) next to nothing: the meshes' own bands alone)
        if self.fading(r) {
            view[57] = self.lod_fade.max(1e-9);
        }
        // ((S31) the levels' bias: the size every view's levels compute (view.lod.w, fy or the orthographic scale) scaled)
        if self.lod_bias != 1.0 {
            view[51] *= self.lod_bias;
        }
        let lod = [view[48], view[49], view[50], view[51]];
        // (GAME2 wave 4b) the casters' test: the swept view's planes, per cascade the reach of its filters (in its texels: the
        // normal's offset 2, the receiver's bias, PCF's tent 2, the soft shadows' search, a few for rounding)
        let swept = if self.casters_on() { shadow::caster_planes(&self.camera, self.sun.direction) } else { Vec::new() };
        let reach = 8.0 + self.look.soft.map_or(0.0, |s| s.max_texels as f64);
        for (k, c) in self.cascade_info.iter().enumerate() {
            lights[16 + k * 16..32 + k * 16].copy_from_slice(&c.receiver(self.origin));
            let mut block = c.view_block(self.origin, lod, view[56]);
            // ((L1 prototype) a cascade kept over frames casts everything in its box: the camera may turn before it is drawn again)
            if self.casters_on() && self.cascade_every[k] == 1 {
                block[58] = swept.len() as f32;
                block[59] = (reach * c.texel) as f32;
                f.stage.write(CASCADE_AT + k as u64 * CASCADE_STRIDE + crate::VIEW_BYTES, &shadow::caster_block(&swept, self.origin))?;
            }
            f.stage.write(CASCADE_AT + k as u64 * CASCADE_STRIDE, &block)?;
        }
        f.stage.write(0, &view)?;
        f.stage.write(LIGHTS_AT, &lights)?;
        // (engine wave 1) the air: its tables, its block (the clouds' and the fog's drift with the wind)
        if let Some(a) = &mut self.look.air {
            let turn = self.temporal.averaged().then(|| self.temporal.turn());
            let fr = crate::air::Frame { camera: &self.camera, sun: self.sun.direction, origin: self.origin, exposure: self.exposure, time: self.time, wind: self.wind, size, shift, turn, cut: self.temporal.on && !self.temporal.continues(),
                                         viewmodel: self.viewmodel.is_some(), cascades: &self.cascade_info, map: self.shadows.map_or(1, |s| s.size), stage: &f.stage };
            a.prepare(r, &fr)?;
        }
        // (GAME2, the river) the water: the air's sky and light are settled
        if self.water.is_some() {
            r.water_ready()?;
            let mut block = self.camera.view_block(self.origin, depth);
            block[51] *= self.lod_bias;
            let fr = crate::water::Frame { ripples: &self.ripples, camera: &self.camera, origin: self.origin, time: self.time, exposure: self.exposure, sun: (self.sun.color, self.sun.direction), sky: self.look.sky,
                                           block: &block, shift, before: self.temporal.before_now, size };
            let mut hidden = None;
            for w in self.water.iter_mut().chain(self.water_far.iter_mut().flatten()) {
                self.upload.bytes += w.prepare(r, slot, &fr, hidden)?;
                hidden = Some(w.area());
            }
        }
        // (G7f) the blended instances' list: a block's vertices, none counted yet; (third review) their blocks' arguments: the
        // dispatch that makes them (0, 1, 1), their draw
        if self.blend_on {
            f.stage.write(BLEND_AT, &[self.blend_k, 0u32, 0, 0, 0, 1, 1, 0, self.blend_k, 0, 0, 0])?;
        }
        // (G7f) the viewmodel's view: the camera's eye and axes, its lens, its depth 0.5 ..= 1
        let vm_cam = self.viewmodel.map(|v| v.camera(&self.camera));
        if let Some(c) = &vm_cam {
            let mut b = c.view_block(self.origin, (0.5, 0.5));
            if shift != [0.0; 2] {
                Scene::shifted(&mut b, shift);
            }
            f.stage.write(VM_AT, &b)?;
            self.upload.bytes += crate::VIEW_BYTES;
        }
        // (G7f) the outline's uniform block: colour, width, crease, the lenses (post.wgsl Outline)
        if let Some(o) = &self.outline {
            let lens = |b: &[f32; 60]| [b[46], b[47], b[45], b[55]];
            let world = lens(&view);
            let vm = vm_cam.map_or([0.0; 4], |c| lens(&c.view_block(self.origin, (0.5, 0.5))));
            let mut words = [0.0f32; OUTLINE_BYTES as usize / 4];
            words[..4].copy_from_slice(&o.color);
            words[4..8].copy_from_slice(&[o.width as f32, o.crease, if vm_cam.is_some() { 1.0 } else { 0.0 }, 0.0]);
            words[8..12].copy_from_slice(&world);
            words[12..16].copy_from_slice(&vm);
            f.stage.write(POST_AT, &words)?;
        }
        // (G7f) the particles' frame (particles.wgsl Frame) and their list's head (6 vertices per particle, none counted)
        if let Some(p) = &self.particles {
            let e = math::sub(self.camera.eye, self.origin);
            let (fw, u) = (self.camera.forward, self.camera.up);
            let rr = math::cross(fw, u);
            let now = particles::micros(self.time - p.ring.epoch);
            let v = |a: V3, w: f64| [(a[0] as f32).to_bits(), (a[1] as f32).to_bits(), (a[2] as f32).to_bits(), (w as f32).to_bits()];
            let mut words = [0u32; PFRAME_BYTES as usize / 4];
            words[..4].copy_from_slice(&[now, p.ring.cap, self.camera.ortho.is_some() as u32, 0]);
            words[4..8].copy_from_slice(&v(e, 0.0));
            words[8..12].copy_from_slice(&v(fw, self.camera.near));
            words[12..16].copy_from_slice(&v(rr, 0.0));
            words[16..20].copy_from_slice(&v(u, 0.0));
            f.stage.write(PFRAME_AT, &words)?;
            f.stage.write(PHEAD_AT, &[6u32, 0, 0, 0])?;
        }
        // (GAME2 engine wave 1) the far shadows: what this frame makes of their maps, the block look.wgsl reads
        let mut above = None;
        let mut block = [0.0f32; crate::far_shadow::FAR_BYTES as usize / 4];
        if let Some(mut fs) = self.far.take() {
            let made = crate::far_shadow::prepare(&mut fs, r, self.camera.eye, self.sun.direction, self.origin);
            let tops = fs.tops;
            self.far = Some(fs);
            let (view, b) = made?;
            block = b;
            if tops {
                self.frames[slot].stage.write(crate::far_shadow::FAR_AT, &view)?;
                above = Some(view);
            }
        }
        if self.look.variant.is_some() {
            self.frames[slot].stage.write(crate::far_shadow::FAR_AT + crate::CASCADE_VIEW_BYTES, &block)?;
        }
        self.cpu_lap(&mut lap, "sichten");
        // (GAME2 wave 1c) the terrain: its pipelines, its groups, its uniform block and every view's patches (the frustum of
        // the camera and of each cascade, relative to the origin)
        if self.terrain.is_some() {
            r.terrain_pipelines()?;
            let planes_of = |b: &[f32; 60]| {
                let mut p = [[0f32; 4]; 6];
                for (k, q) in p.iter_mut().enumerate() {
                    q.copy_from_slice(&b[16 + 4 * k..20 + 4 * k]);
                }
                p
            };
            let mut planes = vec![planes_of(&view)];
            for c in &self.cascade_info {
                planes.push(planes_of(&c.view_block(self.origin, lod, view[56])));
            }
            let ubos: Vec<&Buffer> = core::iter::once(&self.view.ubo).chain(self.cascades.iter().map(|v| &v.ubo)).collect();
            let far = self.far.as_ref().and_then(|f| f.view.as_ref()).map(|v| &v.ubo);
            if let Some(t) = &mut self.terrain {
                t.groups(r, &ubos, far, &self.lights, &self.punctual_buf, self.punctual_cap)?;
                // (how wide a pixel is at a distance of one: the block's scale of the view's height)
                let pixel = if view[45] > 0.0 && size.1 > 0 { 2.0 / (view[45] as f64 * size.1 as f64) } else { 0.001 };
                self.upload.bytes += t.map.upload(&self.dev, slot)? + t.tracks.upload(&self.dev, slot)?;
                t.prepare(r, slot, self.camera.eye, self.origin, pixel, &planes, above.as_ref().map(planes_of).as_ref())?;
            }
        }
        self.cpu_lap(&mut lap, "gelaende");
        // (GAME2 engine wave 1) the plants: the squares of land the camera and the first cascades see, their block
        if let Some(mut p) = self.plants.take() {
            let planes_of = |b: &[f32; 60]| core::array::from_fn(|k| [b[16 + 4 * k], b[17 + 4 * k], b[18 + 4 * k], b[19 + 4 * k]]);
            let fr = crate::plants::Frame {
                slot,
                origin: self.origin,
                eye: self.camera.eye,
                time: self.time,
                wind: self.wind,
                planes: planes_of(&view),
                cascades: self.cascade_info.iter().map(|c| (planes_of(&c.view_block(self.origin, lod, view[56])), c.far)).collect(),
                size,
                shift,
                before: self.temporal.before_now,
                view: &self.view.ubo,
                cascade_ubos: self.cascades[..self.cascade_info.len()].iter().map(|v| &v.ubo).collect(),
                lights: &self.lights,
                terrain_gen: self.terrain_gen,
            };
            let made = crate::plants::prepare(&mut p, r, self.terrain.as_deref_mut(), &fr);
            self.cpu_lap(&mut lap, "pflanzen");
            let drawn = made.and_then(|()| r.plant_variant(&p, self.look.variant.unwrap_or(crate::look::Variant::Plain), self.temporal.on));
            self.plants = Some(p);
            drawn?;
        }
        self.cpu_lap(&mut lap, "pflanzen_pipelines");
        self.upload.bytes += crate::VIEW_BYTES * (1 + self.cascade_info.len() as u64) + crate::LIGHTS_BYTES;
        if self.casters_on() {
            self.upload.bytes += (crate::CASCADE_VIEW_BYTES - crate::VIEW_BYTES) * self.cascade_info.len() as u64;
        }
        self.prepared = true;
        Ok(())
    }

    // ------------------------------------------------------------ the terrain (GAME2 wave 1c)

    /// A terrain around the camera (docs/RENDER3D.md "Gelände (G7j)"): geometry clipmaps of `levels` windows, its
    /// samples pulled from a TerrainSource by update_terrain, drawn in the camera's first pass (after its lists; in the
    /// occlusion test's pyramid) and in the cascades of the sun.  Textures and buffers are made here (on the GPU: two texture
    /// arrays of texture_size() squared texels per level, 8 bytes each); None: no terrain.  Invalid for a description out of
    /// range (TerrainDesc's fields)
    pub fn set_terrain(&mut self, desc: Option<&TerrainDesc>) -> Result<()> {
        self.terrain = match desc {
            Some(d) => Some(alloc::boxed::Box::new(Terrain::new(&self.dev, d, self.frames.len())?)),
            None => None,
        };
        self.terrain_gen += 1;
        self.invalidate_far_shadows([f64::NEG_INFINITY; 2], [f64::INFINITY; 2]);
        Ok(())
    }

    /// (GAME2, the region) boxes in which the terrain's faces are left out from the next frame on, at most TERRAIN_HOLES_MAX (TerrainHole); none: all of it
    /// is drawn.  Invalid without a terrain, for more of them or one without an extent
    pub fn set_terrain_holes(&mut self, holes: &[TerrainHole]) -> Result<()> {
        let Some(t) = &mut self.terrain else { return Err(GpuError::Invalid("Scene::set_terrain_holes: no terrain (set_terrain)")) };
        if holes.len() > crate::terrain::TERRAIN_HOLES_MAX || !holes.iter().all(|h| h.fine()) {
            return Err(GpuError::Invalid("Scene::set_terrain_holes: at most 8 boxes, each with an extent"));
        }
        t.holes.clear();
        t.holes.extend_from_slice(holes);
        Ok(())
    }

    /// (GAME2, the region) a map for the terrain (ground_map.rs, docs/RENDER3D.md "Bodenkarte"): colour, relief, wetness, materials and what grows, in levels
    /// about the eye.  None: the layers alone.  Nothing of it is there at first (move_ground, put_ground_tile, fade_ground_tile).  Invalid without a terrain;
    /// set_terrain takes it away
    pub fn set_ground_map(&mut self, r: &Renderer, m: Option<&GroundMap>) -> Result<()> {
        let frames = self.frames.len();
        let Some(t) = &mut self.terrain else { return Err(GpuError::Invalid("Scene::set_ground_map: no terrain (set_terrain)")) };
        t.set_map(crate::ground_map::Map::new(&self.dev, m, r.compressed_textures(), frames)?);
        self.terrain_gen += 1;
        Ok(())
    }

    /// (GAME2, the region) the window of a level begins with this tile (x, z; tile (i, k) lies at the world's (i, k) GroundMap::tile m): what lies outside
    /// of it now is gone
    pub fn move_ground(&mut self, level: u32, first: [i64; 2]) -> Result<()> {
        let Some(t) = &mut self.terrain else { return Err(GpuError::Invalid("Scene::move_ground: no terrain (set_terrain)")) };
        t.map.start(level, first)
    }

    /// (GAME2, the region) a tile goes up with the next frame, `now`: at once (before the next submission, any number of them); it does not count yet
    /// (fade_ground_tile).  false: this frame takes no more (GROUND_TILES_A_FRAME, ground_room)
    pub fn put_ground_tile(&mut self, level: u32, tile: [i64; 2], t: &GroundTile, now: bool) -> Result<bool> {
        let Some(n) = &mut self.terrain else { return Err(GpuError::Invalid("Scene::put_ground_tile: no terrain (set_terrain)")) };
        n.map.put(&self.dev, level, tile, t, now)
    }

    /// (GAME2, the region) how much a tile counts against the next coarser level (0 ..= 1); nothing for one that is not there
    pub fn fade_ground_tile(&mut self, level: u32, tile: [i64; 2], weight: f32) -> Result<()> {
        let Some(t) = &mut self.terrain else { return Err(GpuError::Invalid("Scene::fade_ground_tile: no terrain (set_terrain)")) };
        t.map.fade(level, tile, weight)
    }

    /// (GAME2, the region) how many tiles the next frame still takes
    pub fn ground_room(&self) -> usize {
        self.terrain.as_ref().map_or(0, |t| t.map.room())
    }

    /// (GAME2, the region) the map as it was set, its bytes on the GPU
    pub fn ground_map(&self) -> Option<(GroundMap, u64)> {
        self.terrain.as_ref().filter(|t| t.map.on).map(|t| (t.map.desc, t.map.gpu_bytes()))
    }

    /// (GAME2, the region) what was pressed into the terrain's ground (tracks.rs, docs/RENDER3D.md "Spuren"), in levels about the eye; None: nothing.  There
    /// is nothing at first (move_tracks, put_tracks).  Invalid without a terrain; set_terrain takes it away
    pub fn set_ground_tracks(&mut self, t: Option<&GroundTracks>) -> Result<()> {
        let frames = self.frames.len();
        let Some(n) = &mut self.terrain else { return Err(GpuError::Invalid("Scene::set_ground_tracks: no terrain (set_terrain)")) };
        n.set_tracks(crate::tracks::Tracks::new(&self.dev, t, frames)?);
        self.terrain_gen += 1;
        Ok(())
    }

    /// (GAME2, the region) the window of a level begins with this tile (x, z; tile (i, k) lies at the world's (i, k) GroundTracks::tile m): what lies
    /// outside of it now is gone, what came in is empty until it is put
    pub fn move_tracks(&mut self, level: u32, first: [i64; 2]) -> Result<()> {
        let Some(t) = &mut self.terrain else { return Err(GpuError::Invalid("Scene::move_tracks: no terrain (set_terrain)")) };
        t.tracks.start(level, first)
    }

    /// (GAME2, the region) new texels for a rectangle of a tile (`at`: its first texel, row by row), with the next frame; the first of a tile is all of
    /// it.  A texel: the way it went times how flat it is (x, z; 128: 0, 255: 1), how flat (about 160: rolled over once, 255: worn down to the soil), how
    /// much it was only brushed
    pub fn put_tracks(&mut self, level: u32, tile: [i64; 2], at: [u32; 2], size: [u32; 2], texels: &[[u8; 4]]) -> Result<()> {
        let Some(t) = &mut self.terrain else { return Err(GpuError::Invalid("Scene::put_tracks: no terrain (set_terrain)")) };
        t.tracks.put(level, tile, at, size, texels)
    }

    /// (GAME2, the region) nothing was ever there
    pub fn clear_tracks(&mut self) {
        if let Some(t) = &mut self.terrain {
            t.tracks.clear();
        }
    }

    /// (GAME2, the region) the tracks as they were set, their bytes on the GPU
    pub fn ground_tracks(&self) -> Option<(GroundTracks, u64)> {
        self.terrain.as_ref().filter(|t| t.tracks.on).map(|t| (t.tracks.desc, t.tracks.gpu_bytes()))
    }

    /// (GAME2 wave 1c) the terrain's description
    pub fn terrain(&self) -> Option<TerrainDesc> {
        self.terrain.as_ref().map(|t| t.desc)
    }

    /// (GAME2 wave 1c) After set_camera, before prepare: the terrain's windows follow the camera; the samples that came into
    /// a window, and those invalidated in it, are asked from `source` and written to the textures (before the next
    /// submission; frames still on the GPU finish first).  The first call fills every window.  Invalid without a terrain;
    /// Unsupported for a camera so far from the terrain's origin that a level's cells leave 32-bit integers
    pub fn update_terrain(&mut self, source: &dyn TerrainSource) -> Result<TerrainUpdate> {
        let Some(t) = &mut self.terrain else { return Err(GpuError::Invalid("Scene::update_terrain: no terrain (set_terrain)")) };
        t.update(&self.dev, self.camera.eye, source)
    }

    /// (GAME2 wave 1c) the samples in the world's rectangle min ..= max (x, z) changed (a cell came in, an editor drew): every
    /// level asks the source for them again with the next update_terrain
    pub fn invalidate_terrain(&mut self, min: [f64; 2], max: [f64; 2]) {
        if let Some(t) = &mut self.terrain {
            t.invalidate(min, max);
        }
        self.far_land(min, max);
    }

    /// (GAME2 wave 1c; tests, tools) the windows, the morph and what the last prepare drew
    pub fn terrain_info(&self) -> Option<TerrainInfo> {
        self.terrain.as_ref().map(|t| t.info())
    }

    /// (GAME2 wave 1c; tests) the heights (R32Float) and the weights (Rgba8Unorm): one layer per level, sample (x, z) at texel
    /// (x, z) modulo the size, in Layout::Sampled (they can be copied from: TextureUsage::COPY_SRC)
    pub fn terrain_textures(&self) -> Option<(&Texture, &Texture)> {
        self.terrain.as_ref().map(|t| t.textures())
    }

    /// the frame went to the GPU: Queue::submit's or Swapchain::present's answer
    pub fn submitted(&mut self, id: SubmitId) {
        let slot = self.slot;
        self.frames[slot].last = Some((id, self.frame));
        self.frame += 1;
        self.prepared = false;
        self.sent = false;
        self.waited = false;
        // (GAME2 wave 2b) the frame zeroed a new exposure state
        self.look.submitted();
        self.temporal.submitted();
        if let Some(t) = &mut self.terrain {
            t.map.gone_up();
            t.tracks.gone_up();
        }
        if let Some(p) = &mut self.plants {
            p.submitted();
        }
        if let Some(f) = &mut self.far {
            f.submitted();
        }
        // (G7f) the frame cleared a new ring and took the particles born for it
        if let Some(p) = &mut self.particles {
            p.ring.submitted();
        }
        if let Some(p) = &mut self.smoke {
            p.submitted();
        }
        for w in self.water.iter_mut().chain(self.water_far.iter_mut().flatten()) {
            w.submitted();
        }
    }
}

/// (GAME2 wave 5) what temporal.rs asks of the slots
impl InstanceId {
    pub(crate) fn slot_index(&self) -> usize {
        self.slot as usize
    }
}

impl Scene {
    pub(crate) fn device(&self) -> &Device {
        &self.dev
    }

    /// (plants.rs) the scene's plants, made when `make`
    pub(crate) fn plants_mut(&mut self, make: bool) -> Result<Option<&mut crate::plants::Plants>> {
        if self.plants.is_none() && make {
            self.plants = Some(alloc::boxed::Box::new(crate::plants::Plants::new(&self.dev, self.frames.len())?));
        }
        Ok(self.plants.as_deref_mut())
    }

    /// (plants.rs) a kind of plants uses a mesh and a material, as an instance does
    pub(crate) fn use_for_plants(&mut self, mesh: MeshId, material: MaterialId) -> Result<()> {
        take(&self.counts, &mut self.mesh_use, Kind::Mesh, mesh.0)?;
        if let Err(e) = take(&self.counts, &mut self.material_use, Kind::Material, material.0) {
            give(&self.counts, &mut self.mesh_use, Kind::Mesh, mesh.0);
            return Err(e);
        }
        Ok(())
    }

    pub(crate) fn unuse_for_plants(&mut self, mesh: MeshId, material: MaterialId) {
        give(&self.counts, &mut self.mesh_use, Kind::Mesh, mesh.0);
        give(&self.counts, &mut self.material_use, Kind::Material, material.0);
    }

    /// (GAME2 engine wave 1) what the finished frames' own passes took since the last call (with set_stats, as take_stats)
    pub fn take_pass_times(&mut self) -> Vec<PassTimes> {
        core::mem::take(&mut self.passes)
    }

    /// the frames that went out
    pub(crate) fn frame_number(&self) -> u64 {
        self.frame
    }

    /// a live instance that is drawn and writes depth: its transform, mesh, sphere and the scale of its detail levels, whether it is the viewmodel's
    pub(crate) fn seen_as(&self, r: &Renderer, id: InstanceId) -> Option<crate::temporal::SeenAs> {
        let i = self.get(id).ok()?;
        let s = &self.slots[i];
        if s.vm && self.viewmodel.is_none() || !crate::temporal::writes_depth(r.kind_of(s.material).class) {
            return None;
        }
        let (sphere, _) = records(s, &r.bounds, self.origin, &self.camera);
        let mesh = slot(s.mesh);
        let levels = r.lods.get(mesh).is_some_and(|l| !l.is_empty());
        let camera = self.viewmodel.filter(|_| s.vm).map_or(self.camera, |v| v.camera(&self.camera));
        let scale = match camera.ortho {
            Some(h) => 2.0 / h,
            None => 1.0 / math::tan(camera.fov_y * 0.5),
        };
        Some(crate::temporal::SeenAs { transform: s.t, arms: s.vm, mesh, sphere, lod_scale: if levels { scale * self.lod_bias as f64 } else { 0.0 } })
    }
}

/// (G7f) a scene that goes uses no mesh or material any more
impl Drop for Scene {
    fn drop(&mut self) {
        give_all(&self.counts, &self.mesh_use, &self.material_use);
    }
}

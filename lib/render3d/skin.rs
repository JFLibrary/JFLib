// skin -- (GAME2 wave 2a, G7i) skinning on the GPU (docs/RENDER3D.md "Skinning (G7i)"): figures as smooth meshes whose
// vertices follow up to four joints each, by linear blend skinning in a compute pass at the start of a frame (skin.wgsl).
//
//   Renderer::add_skinned_mesh(&MeshData, &SkinData)   a mesh with four joints and weights per vertex (weights checked and
//                                                      normalised, unorm16 on the GPU): drawn as it is in its bind pose, and
//                                                      the source of posed meshes
//   Renderer::add_posed_mesh(skinned)                  a mesh of vertices of its own and the skinned mesh's indices: the
//                                                      skinning pass writes its vertices every frame from the bind pose and the
//                                                      joints of its instance (one instance per scene: one per figure)
//   Scene::set_joints(id, &[[f32; 12]])                an instance's palette: per joint the 3 x 4 matrix (rows) from the bind
//                                                      pose to the instance's own coordinates, the joint's model placement times
//                                                      its inverse bind matrix; empty: the bind pose
//   Scene::set_bounds(id, Some((centre, radius)))      the sphere culling takes for an instance in place of its mesh's
//   Renderer::posed_bounds(mesh, &joints)              the sphere the scene takes for a posed instance with these joints
//
// A posed mesh is a mesh like any other to everything after the skinning pass: its instance has a list of its own, the
// camera's visibility, the occlusion test's two phases, the sun's cascades and blended instances draw it with draw.wgsl's
// vertex shaders unchanged.  Its bounding sphere comes from the posed joints: per joint the sphere of the vertices it moves
// (in the bind pose, made once), through the joint's matrix (the radius times a bound of the matrix's largest stretch); a
// vertex is a mix of its joints' images of it, so it lies in the sphere around all of them.
//
// The scene's part (a child module of scene: it reads the slots): per slot the joints and the caller's bounds, the live
// slots of posed meshes; per frame the jobs (one per posed mesh) and the palettes in the frame's upload buffer, copied with
// the frame's other copies, the pass right after (Renderer::record).

use alloc::vec;
use alloc::vec::Vec;

use gpu::*;

use super::{InstanceId, Scene, entry};
use crate::math;
use crate::store::{Pool, slot};
use crate::{MeshData, MeshId, Renderer};

/// (GAME2 wave 2a) the most joints of a skin (the palette of an instance)
pub const SKIN_JOINTS_MAX: u32 = 1024;

/// bytes of a vertex's joints and weights on the GPU
const ATTR_BYTES: u64 = 16;
/// words of a job (skin.wgsl): two vec4u
const JOB_WORDS: usize = 8;
/// a palette whose instance has no joints: the skinning pass copies the bind pose
const BIND_POSE: u32 = u32::MAX;
/// skin.wgsl's workgroup
const WG_SKIN: u32 = 64;

/// (GAME2 wave 2a) the skin of a mesh (Renderer::add_skinned_mesh): per vertex four joints and their weights.  Like
/// MeshData, copied to the GPU; the renderer keeps no copy
#[derive(Clone, Copy, Debug)]
pub struct SkinData<'a> {
    /// per vertex four joints: places in an instance's palette, below joint_count (a joint of weight 0 moves nothing)
    pub joints: &'a [[u16; 4]],
    /// per vertex the four joints' weights: finite, not negative, not all 0; normalised here (they need not sum to 1), and
    /// rounded to 16 bits that sum to exactly 1 (the largest remainders round up)
    pub weights: &'a [[f32; 4]],
    /// the joints of the skin, 1 ..= SKIN_JOINTS_MAX: an instance's palette has this many matrices
    pub joint_count: u32,
}

/// (GAME2 wave 2a) what a mesh is to skinning (Renderer::skin_info)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SkinInfo {
    /// the skinned mesh: the mesh itself, or the one a posed mesh takes its bind pose and indices from
    pub skinned: MeshId,
    /// a posed mesh: the skinning pass writes its vertices
    pub posed: bool,
    /// the joints of the skin
    pub joint_count: u32,
    /// the posed meshes of the skinned mesh that are alive
    pub posed_meshes: u32,
}

/// (GAME2 wave 2a) what the last prepare of a scene gave the skinning pass (Scene::skin_stats)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct SkinStats {
    /// posed instances, of them with joints (the others copy the bind pose)
    pub instances: u32,
    pub posed: u32,
    /// vertices the pass writes
    pub vertices: u64,
    /// joints of the palettes
    pub joints: u32,
    /// bytes the frame copies for it (jobs and palettes)
    pub bytes: u64,
}

/// the sphere of the vertices a joint moves, in the bind pose
#[derive(Clone, Copy, Debug)]
struct JointSphere {
    joint: u32,
    center: [f64; 3],
    radius: f64,
}

#[derive(Clone, Debug)]
struct Skinned {
    /// the first of its vertices' attributes, how many
    attrs: u32,
    vertices: u32,
    joints: u32,
    spheres: Vec<JointSphere>,
    /// its posed meshes alive
    posed: u32,
}

/// what a mesh slot is to skinning
#[derive(Clone, Debug, Default)]
enum SkinOf {
    #[default]
    Plain,
    Skinned(Skinned),
    /// a posed mesh and its skinned mesh's slot
    Posed(usize),
}

/// the renderer's part: the attributes of skinned meshes, per mesh slot what it is, the pass
#[derive(Default)]
pub(crate) struct Skins {
    /// the vertices' joints and weights (ATTR_BYTES each), made with the first skinned mesh
    attrs: Option<Pool>,
    of: Vec<SkinOf>,
    /// counts the times `attrs` was made or grew (scenes make their groups again)
    attrs_gen: u32,
    /// the pass's group layout and pipeline, made with the first frame that skins
    pass: Option<(BindGroupLayout, ComputePipeline)>,
    /// attributes of removed skinned meshes: free once the submission is done (None: at once)
    fenced: Vec<(Option<SubmitId>, u32, u32)>,
}

impl Skins {
    fn get(&self, m: usize) -> &SkinOf {
        static PLAIN: SkinOf = SkinOf::Plain;
        self.of.get(m).unwrap_or(&PLAIN)
    }

    /// the skinned mesh's slot of a posed mesh's slot
    pub(crate) fn posed_source(&self, m: usize) -> Option<usize> {
        match self.get(m) {
            SkinOf::Posed(s) => Some(*s),
            _ => None,
        }
    }

    fn skinned(&self, m: usize) -> Option<&Skinned> {
        match self.get(m) {
            SkinOf::Skinned(s) => Some(s),
            _ => None,
        }
    }

    /// (Renderer::remove_mesh, before anything changes) a skinned mesh with posed meshes stays
    pub(crate) fn check_remove(&self, m: usize) -> Result<()> {
        match self.skinned(m) {
            Some(s) if s.posed > 0 => Err(GpuError::Invalid("remove_mesh: posed meshes take their vertices from it (remove them first)")),
            _ => Ok(()),
        }
    }

    /// (Renderer::remove_mesh) a skinned mesh's attributes come free after the fence; a posed mesh's skinned mesh has one less
    pub(crate) fn removed(&mut self, m: usize, fence: Option<SubmitId>) {
        let Some(e) = self.of.get_mut(m) else { return };
        match core::mem::take(e) {
            SkinOf::Skinned(s) => self.fenced.push((fence, s.attrs, s.vertices)),
            SkinOf::Posed(src) => {
                if let Some(SkinOf::Skinned(s)) = self.of.get_mut(src) {
                    s.posed = s.posed.saturating_sub(1);
                }
            }
            SkinOf::Plain => {}
        }
    }

    fn set(&mut self, m: usize, v: SkinOf) {
        if self.of.len() <= m {
            self.of.resize(m + 1, SkinOf::Plain);
        }
        self.of[m] = v;
    }

    /// the joints' weights as 16-bit integers that sum to 65535: the largest remainders round up (the lower joint first)
    fn quantize(w: [f32; 4]) -> Option<[u32; 4]> {
        if w.iter().any(|v| !(v.is_finite() && *v >= 0.0)) {
            return None;
        }
        let sum = w.iter().fold(0.0f64, |a, &v| a + v as f64);
        if sum <= 0.0 {
            return None;
        }
        let exact = w.map(|v| v as f64 / sum * 65535.0);
        let mut q = exact.map(|v| (v as u32).min(65535));
        let mut rest = 65535u32.saturating_sub(q.iter().sum());
        while rest > 0 {
            let mut best = 0;
            for k in 1..4 {
                if exact[k] - q[k] as f64 > exact[best] - q[best] as f64 {
                    best = k;
                }
            }
            q[best] += 1;
            rest -= 1;
        }
        Some(q)
    }
}

/// the bound of a sphere of radius r through a 3 x 4 matrix (rows): its centre's image, r times the largest stretch of the
/// matrix's 3 x 3 part (the square root of a Gershgorin bound of the largest eigenvalue of AᵀA: exact for a rotation times
/// a scale), and how large the numbers in the product are (for f32's rounding)
fn sphere_through(m: &[f32; 12], c: [f64; 3], r: f64) -> ([f64; 3], f64, f64) {
    let a = |i: usize, j: usize| m[i * 4 + j] as f64;
    let center = [a(0, 0) * c[0] + a(0, 1) * c[1] + a(0, 2) * c[2] + a(0, 3), a(1, 0) * c[0] + a(1, 1) * c[1] + a(1, 2) * c[2] + a(1, 3),
                  a(2, 0) * c[0] + a(2, 1) * c[1] + a(2, 2) * c[2] + a(2, 3)];
    let ata = |i: usize, j: usize| a(0, i) * a(0, j) + a(1, i) * a(1, j) + a(2, i) * a(2, j);
    let mut most = 0.0f64;
    for i in 0..3 {
        most = most.max(ata(i, 0).abs() + ata(i, 1).abs() + ata(i, 2).abs());
    }
    let stretch = math::sqrt(most);
    let big = c[0].abs().max(c[1].abs()).max(c[2].abs()) + r;
    let size = (0..3).fold(0.0f64, |s, i| s.max(a(i, 0).abs() * big + a(i, 1).abs() * big + a(i, 2).abs() * big + a(i, 3).abs()));
    (center, r * stretch, size)
}

/// (L2) the joints' spheres posed_sphere keeps on the stack
const POSED_FEW: usize = 64;

/// the sphere around the joints' spheres through their matrices (None: no joint moves a vertex), widened by what f32's
/// rounding in the skinning pass can cost
fn posed_sphere(spheres: &[JointSphere], joints: &[[f32; 12]]) -> Option<([f64; 3], f64)> {
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    // ((L2) a figure's spheres on the stack: prepare took a heap allocation per posed instance and frame)
    let mut few = [([0.0f64; 3], 0.0f64); POSED_FEW];
    let mut many = Vec::new();
    if spheres.len() > POSED_FEW {
        many.reserve(spheres.len());
    }
    let mut n = 0;
    let mut size = 0.0f64;
    for s in spheres {
        let m = joints.get(s.joint as usize)?;
        let (c, r, big) = sphere_through(m, s.center, s.radius);
        for k in 0..3 {
            lo[k] = lo[k].min(c[k] - r);
            hi[k] = hi[k].max(c[k] + r);
        }
        size = size.max(big);
        if spheres.len() > POSED_FEW {
            many.push((c, r));
        } else {
            few[n] = (c, r);
        }
        n += 1;
    }
    if n == 0 {
        return None;
    }
    let moved = if spheres.len() > POSED_FEW { &many[..] } else { &few[..n] };
    let center = [0.5 * (lo[0] + hi[0]), 0.5 * (lo[1] + hi[1]), 0.5 * (lo[2] + hi[2])];
    let radius = moved.iter().fold(0.0f64, |a, &(c, r)| a.max(math::len(math::sub(c, center)) + r));
    // (a blend of four matrices and a dot product in f32: a few units of 6e-8 of the numbers involved; 1e-5 of them)
    let radius = radius * (1.0 + 1e-6) + 1e-5 * size;
    (center.iter().all(|v| v.is_finite()) && radius.is_finite()).then_some((center, radius))
}

#[cfg(not(target_arch = "wasm32"))]
fn skin_module(dev: &Device) -> Result<ShaderModule> {
    ShaderModule::from_spirv(dev, crate::CS_SKIN_SPV)
}

#[cfg(target_arch = "wasm32")]
fn skin_module(dev: &Device) -> Result<ShaderModule> {
    ShaderModule::from_wgsl(dev, crate::SKIN_WGSL)
}

impl Renderer {
    /// (GAME2 wave 2a) a mesh with a skin: per vertex four joints and weights (SkinData).  Drawn as any mesh in its bind pose
    /// (the positions given); posed meshes made from it (add_posed_mesh) follow the joints of their instances.  Invalid as
    /// add_mesh, and for joints and weights not one per vertex, a joint at or beyond joint_count, weights that are not finite,
    /// negative or all 0, joint_count 0 or above SKIN_JOINTS_MAX
    pub fn add_skinned_mesh(&mut self, m: &MeshData, s: &SkinData) -> Result<MeshId> {
        let n = m.positions.len();
        if s.joints.len() != n || s.weights.len() != n {
            return Err(GpuError::Invalid("add_skinned_mesh: one set of joints and weights per vertex"));
        }
        if !(1..=SKIN_JOINTS_MAX).contains(&s.joint_count) {
            return Err(GpuError::Invalid("add_skinned_mesh: joint_count 1 ..= SKIN_JOINTS_MAX"));
        }
        let jc = s.joint_count as usize;
        let mut words: Vec<[u32; 4]> = Vec::with_capacity(n);
        // per joint the box of the vertices it moves
        let (mut lo, mut hi) = (vec![[f64::MAX; 3]; jc], vec![[f64::MIN; 3]; jc]);
        for i in 0..n {
            let j = s.joints[i];
            if j.iter().any(|&x| x as usize >= jc) {
                return Err(GpuError::Invalid("add_skinned_mesh: a joint at or beyond joint_count"));
            }
            let Some(q) = Skins::quantize(s.weights[i]) else {
                return Err(GpuError::Invalid("add_skinned_mesh: weights finite, not negative, not all 0"));
            };
            words.push([j[0] as u32 | (j[1] as u32) << 16, j[2] as u32 | (j[3] as u32) << 16, q[0] | q[1] << 16, q[2] | q[3] << 16]);
            let p = m.positions[i].map(|v| v as f64);
            for k in 0..4 {
                if q[k] > 0 {
                    let b = j[k] as usize;
                    for a in 0..3 {
                        lo[b][a] = lo[b][a].min(p[a]);
                        hi[b][a] = hi[b][a].max(p[a]);
                    }
                }
            }
        }
        let mut spheres: Vec<JointSphere> = Vec::new();
        let mut at = vec![usize::MAX; jc];
        for b in 0..jc {
            if lo[b][0] <= hi[b][0] {
                at[b] = spheres.len();
                let center = [0.5 * (lo[b][0] + hi[b][0]), 0.5 * (lo[b][1] + hi[b][1]), 0.5 * (lo[b][2] + hi[b][2])];
                spheres.push(JointSphere { joint: b as u32, center, radius: 0.0 });
            }
        }
        for i in 0..n {
            let p = m.positions[i].map(|v| v as f64);
            for k in 0..4 {
                let b = s.joints[i][k] as usize;
                if words[i][2 + k / 2] >> (16 * (k % 2)) & 0xffff > 0 {
                    let sp = &mut spheres[at[b]];
                    sp.radius = sp.radius.max(math::len(math::sub(p, sp.center)));
                }
            }
        }
        // the attributes' room first (rather than a mesh to take back), then the mesh
        let dev = self.dev.clone();
        self.skins.reclaim(&dev)?;
        let made = self.skins.attrs.is_none();
        if made {
            self.skins.attrs = Some(Pool::new(&dev, BufferUsage::STORAGE, ATTR_BYTES, 1 << 12)?);
        }
        let Some(pool) = &mut self.skins.attrs else { return Err(GpuError::Invalid("add_skinned_mesh: no pool")) };
        let cap = pool.cap;
        let first = pool.alloc(&dev, n as u32)?;
        if made || cap != pool.cap {
            self.skins.attrs_gen = self.skins.attrs_gen.wrapping_add(1);
        }
        let id = match self.add_mesh(m) {
            Ok(id) => id,
            Err(e) => {
                if let Some(p) = &mut self.skins.attrs {
                    p.release(first, n as u32);
                }
                return Err(e);
            }
        };
        if let Some(p) = &self.skins.attrs {
            self.dev.queue().write_buffer(&p.buf, first as u64 * ATTR_BYTES, &words)?;
        }
        self.skins.set(slot(id.0), SkinOf::Skinned(Skinned { attrs: first, vertices: n as u32, joints: s.joint_count, spheres, posed: 0 }));
        Ok(id)
    }

    /// (GAME2 wave 2a) a posed mesh of a skinned mesh: vertices of its own (as many as the skinned mesh's) and the skinned
    /// mesh's indices.  The skinning pass of a scene writes its vertices every frame, before anything is drawn, from the
    /// skinned mesh's bind pose and the joints of its instance (Scene::set_joints; none: the bind pose).  One instance per
    /// scene (prepare: Invalid otherwise): a posed mesh per figure.  No detail levels.  Its bounding sphere is the bind pose's
    /// until joints are set; then the posed joints' (posed_bounds).  remove_mesh takes it away; the skinned mesh stays until
    /// its posed meshes are gone.  Invalid for a mesh that is not a skinned mesh of this renderer
    pub fn add_posed_mesh(&mut self, skinned: MeshId) -> Result<MeshId> {
        let Some(src) = self.mesh_ids.get(skinned.0) else { return Err(GpuError::Invalid("add_posed_mesh: a mesh the renderer does not have")) };
        if self.skins.skinned(src).is_none() {
            return Err(GpuError::Invalid("add_posed_mesh: not a skinned mesh (add_skinned_mesh)"));
        }
        let info = self.meshes[src];
        let nv = info.vertices;
        let dev = self.dev.clone();
        self.reclaim(false)?;
        if !self.vertices.fits(nv) && !self.fenced.is_empty() {
            self.reclaim(true)?;
        }
        let cap = self.vertices.cap;
        let base = self.vertices.alloc(&dev, nv)?;
        let Some((m, id)) = self.mesh_ids.make() else {
            self.vertices.release(base, nv);
            return Err(GpuError::Unsupported("add_posed_mesh: no place left for a mesh (2^24)"));
        };
        if cap != self.vertices.cap {
            self.bindings_gen += 1;
        }
        // (no room of indices of its own: remove_mesh releases none)
        self.set_mesh_slot(m, id, crate::MeshInfo { base_vertex: base, ..info }, 0);
        self.skins.set(m, SkinOf::Posed(src));
        if let SkinOf::Skinned(s) = &mut self.skins.of[src] {
            s.posed += 1;
        }
        Ok(MeshId(id))
    }

    /// (GAME2 wave 2a) what a mesh is to skinning: None for a mesh without a skin (and one the renderer does not have)
    pub fn skin_info(&self, mesh: MeshId) -> Option<SkinInfo> {
        let m = self.mesh_ids.get(mesh.0)?;
        let (src, posed) = match self.skins.get(m) {
            SkinOf::Plain => return None,
            SkinOf::Skinned(_) => (m, false),
            SkinOf::Posed(s) => (*s, true),
        };
        let s = self.skins.skinned(src)?;
        Some(SkinInfo { skinned: MeshId(self.mesh_ids.id(src)), posed, joint_count: s.joints, posed_meshes: s.posed })
    }

    /// (GAME2 wave 2a) the bounding sphere (centre, radius in the mesh's coordinates) a scene takes for an instance of a
    /// skinned or posed mesh with these joints: around each joint's sphere of the vertices it moves (bind pose) through
    /// the joint's matrix, widened for f32's rounding.  Every vertex the skinning pass writes lies inside.  None for a mesh
    /// without a skin and for joints not as many as the skin's
    pub fn posed_bounds(&self, mesh: MeshId, joints: &[[f32; 12]]) -> Option<([f64; 3], f64)> {
        let m = self.mesh_ids.get(mesh.0)?;
        let src = self.skins.posed_source(m).unwrap_or(m);
        let s = self.skins.skinned(src)?;
        if joints.len() != s.joints as usize {
            return None;
        }
        posed_sphere(&s.spheres, joints)
    }

    /// (GAME2 wave 2a; tests) the pool of every mesh's vertices: 32 bytes each (position and u, normal and v), a mesh's from
    /// MeshInfo::base_vertex ((GAME2 L3) a compact one's 16 bytes each: compact.rs); a posed mesh's as the last skinning pass wrote them
    pub fn vertex_buffer(&self) -> &Buffer {
        &self.vertices.buf
    }

    /// (Scene::prepare) the skinning pass, made with the first frame that skins
    pub(crate) fn skin_pipeline(&mut self) -> Result<()> {
        if self.skins.pass.is_some() {
            return Ok(());
        }
        let b = |binding, kind| Binding { binding, kind, stages: Stages::COMPUTE };
        let layout = self.dev.create_bind_group_layout(&[b(0, BindingKind::StorageBuffer), b(1, BindingKind::StorageBufferRead), b(2, BindingKind::StorageBufferRead)])?;
        let pl = self.dev.create_pipeline_layout(&PipelineLayoutDesc { groups: &[&layout], push_constants: 12 })?;
        let module = skin_module(&self.dev)?;
        let pipe = self.dev.create_compute_pipeline(&ComputePipelineDesc { layout: &pl, shader: ShaderStage::new(&module, "skin") })?;
        self.skins.pass = Some((layout, pipe));
        Ok(())
    }

    /// (record, with the frame's copies) the jobs and palettes from the frame's upload buffer
    pub(crate) fn skin_copies<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene) {
        let k = &s.skin;
        if k.jobs == 0 {
            return;
        }
        if let (Some(Some(up)), Some(data)) = (k.up.get(s.slot), &k.data) {
            e.copy_buffer(up, 0, data, 0, k.bytes);
        }
    }

    /// (record, after the barrier behind the copies; the one behind the visibility makes its vertices visible to the vertex
    /// shaders) the skinning pass: as many dispatches as the device's workgroups per dimension need
    pub(crate) fn skin_dispatch<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene) {
        let k = &s.skin;
        let (true, Some((_, pipe)), Some(group)) = (k.jobs > 0, &self.skins.pass, &k.group) else { return };
        e.set_compute_pipeline(pipe);
        e.set_bind_group(0, group);
        let most = self.dev.limits().max_compute_workgroups[0].max(1);
        let mut first = 0u32;
        while first < k.groups {
            let n = (k.groups - first).min(most);
            e.push_constants(0, &[k.jobs, first, k.palettes]);
            e.dispatch(n, 1, 1);
            first += n;
        }
    }
}

impl Skins {
    /// the attributes of removed skinned meshes whose submission is done go back to the pool
    fn reclaim(&mut self, dev: &Device) -> Result<()> {
        let Some(pool) = &mut self.attrs else { return Ok(()) };
        let mut k = 0;
        while k < self.fenced.len() {
            let (fence, first, n) = self.fenced[k];
            if fence.is_none_or(|id| dev.is_done(id)) {
                pool.release(first, n);
                self.fenced.remove(k);
            } else {
                k += 1;
            }
        }
        Ok(())
    }
}

/// the scene's part: per slot the joints and the caller's bounds; the live slots of posed meshes; this frame's jobs
#[derive(Default)]
pub(crate) struct SceneSkin {
    joints: Vec<Vec<[f32; 12]>>,
    user: Vec<Option<([f64; 3], f64)>>,
    /// slots whose joints changed since the last prepare (their spheres go up again), flagged per slot
    changed: Vec<u32>,
    flagged: Vec<bool>,
    /// the live slots of posed meshes as prepare saw them, and each slot's place in that list (u32::MAX: none)
    posed: Vec<u32>,
    posed_at: Vec<u32>,
    /// per frame slot its upload buffer; the GPU's copy, its group and what it was made with (the renderer's counts of
    /// bindings and attribute pools)
    up: Vec<Option<Buffer>>,
    data: Option<Buffer>,
    group: Option<BindGroup>,
    group_of: (u32, u32),
    /// this frame: jobs, workgroups, where the palettes begin (vec4u), bytes to copy
    pub(crate) jobs: u32,
    groups: u32,
    palettes: u32,
    bytes: u64,
    stats: SkinStats,
}

impl SceneSkin {
    fn joints_of(&self, i: usize) -> &[[f32; 12]] {
        self.joints.get(i).map_or(&[], |v| &v[..])
    }

    /// (GAME2 wave 5) the live slots of posed meshes as prepare saw them
    pub(crate) fn posed_slots(&self) -> &[u32] {
        &self.posed
    }

    fn user_of(&self, i: usize) -> Option<([f64; 3], f64)> {
        self.user.get(i).copied().flatten()
    }

    /// (Scene::remove) the slot's joints and bounds go with its instance
    pub(crate) fn forget(&mut self, i: usize) {
        if let Some(v) = self.joints.get_mut(i) {
            *v = Vec::new();
        }
        if let Some(u) = self.user.get_mut(i) {
            *u = None;
        }
    }

    fn note(&mut self, i: usize) {
        if self.flagged.len() <= i {
            self.flagged.resize(i + 1, false);
        }
        if !self.flagged[i] {
            self.flagged[i] = true;
            self.changed.push(i as u32);
        }
    }

    /// the slot is (or is no longer) an instance of a posed mesh
    fn set_posed(&mut self, i: usize, on: bool) {
        if self.posed_at.len() <= i {
            self.posed_at.resize(i + 1, u32::MAX);
        }
        let at = self.posed_at[i];
        if on && at == u32::MAX {
            self.posed_at[i] = self.posed.len() as u32;
            self.posed.push(i as u32);
        } else if !on && at != u32::MAX {
            let last = *self.posed.last().unwrap_or(&0);
            self.posed.swap_remove(at as usize);
            if last as usize != i {
                self.posed_at[last as usize] = at;
            }
            self.posed_at[i] = u32::MAX;
        }
    }
}

impl Scene {
    /// (GAME2 wave 2a) an instance's joints: per joint of its skin the 3 x 4 matrix (three rows) that takes a vertex of the
    /// bind pose (the skinned mesh's coordinates) to the instance's own coordinates, the joint's model placement times its
    /// inverse bind matrix (game_render3d::SkinnedFigure makes them from an anim pose).  The skinning pass blends a vertex's
    /// four by its weights; the instance's transform places the result in the world (large coordinates stay in the
    /// transform's f64).  Empty: none, the bind pose.  With the next prepare, which checks that the instance's mesh is posed
    /// (Renderer::add_posed_mesh) and that there are as many as its skin has joints (Invalid otherwise).  Invalid for a
    /// removed instance, values that are not finite and more than SKIN_JOINTS_MAX
    pub fn set_joints(&mut self, id: InstanceId, joints: &[[f32; 12]]) -> Result<()> {
        let i = self.get(id)?;
        if joints.len() > SKIN_JOINTS_MAX as usize || joints.iter().any(|m| m.iter().any(|v| !v.is_finite())) {
            return Err(GpuError::Invalid("Scene::set_joints: at most SKIN_JOINTS_MAX joints, finite"));
        }
        // (GAME2 wave 5) other joints than in the last frame: it moves (temporal.rs)
        if self.skin.joints_of(i) != joints {
            self.temporal.poses(id, i, &self.slots[i].t);
        }
        let k = &mut self.skin;
        if k.joints.len() <= i {
            k.joints.resize(i + 1, Vec::new());
        }
        let v = &mut k.joints[i];
        v.clear();
        v.extend_from_slice(joints);
        k.note(i);
        Ok(())
    }

    /// (GAME2 wave 2a) an instance's joints (empty: none)
    pub fn joints(&self, id: InstanceId) -> Result<&[[f32; 12]]> {
        Ok(self.skin.joints_of(self.get(id)?))
    }

    /// (GAME2 wave 2a) the bounding sphere the visibility takes for an instance (centre and radius in its own coordinates,
    /// through its transform as a mesh's sphere goes) in place of its mesh's or its joints' (Renderer::posed_bounds); None:
    /// those again.  For meshes whose vertices move by other means, and for tests (a sphere too small cuts what lies
    /// outside it).  With the next prepare.  Invalid for a removed instance and values that are not finite or a negative
    /// radius
    pub fn set_bounds(&mut self, id: InstanceId, bounds: Option<([f64; 3], f64)>) -> Result<()> {
        let i = self.get(id)?;
        if let Some((c, r)) = bounds {
            if !(c.iter().all(|v| v.is_finite()) && r.is_finite() && r >= 0.0) {
                return Err(GpuError::Invalid("Scene::set_bounds: a finite centre, a finite radius not below 0"));
            }
        }
        let k = &mut self.skin;
        if k.user.len() <= i {
            k.user.resize(i + 1, None);
        }
        k.user[i] = bounds;
        k.note(i);
        Ok(())
    }

    /// (GAME2 wave 2a; tests) the sphere the last prepare took for an instance in place of its mesh's (the caller's
    /// set_bounds, else its joints'); None: its mesh's
    pub fn instance_bounds(&self, id: InstanceId) -> Result<Option<([f64; 3], f64)>> {
        Ok(self.slots[self.get(id)?].bounds)
    }

    /// (GAME2 wave 2a) what the last prepare gave the skinning pass
    pub fn skin_stats(&self) -> SkinStats {
        self.skin.stats
    }

    /// (prepare, before the slots go up) the slots whose joints or bounds changed into the dirty list; for every dirty slot
    /// whether it is posed and its sphere; the checks; this frame's jobs and palettes into its upload buffer
    pub(crate) fn prepare_skin(&mut self, r: &mut Renderer, frame: usize) -> Result<()> {
        let changed = core::mem::take(&mut self.skin.changed);
        for &i in &changed {
            self.skin.flagged[i as usize] = false;
            if self.slots[i as usize].live {
                self.mark(i);
            }
        }
        for k in 0..self.dirty.len() {
            let i = self.dirty[k] as usize;
            let s = self.slots[i];
            let src = if s.live { r.skins.posed_source(slot(s.mesh)) } else { None };
            self.skin.set_posed(i, src.is_some());
            if !s.live {
                continue;
            }
            let joints = self.skin.joints_of(i);
            let mut bounds = self.skin.user_of(i);
            if !joints.is_empty() {
                let Some(sk) = src.and_then(|m| r.skins.skinned(m)) else {
                    return Err(GpuError::Invalid("Scene::prepare: joints on an instance whose mesh is not posed (Renderer::add_posed_mesh)"));
                };
                if joints.len() != sk.joints as usize {
                    return Err(GpuError::Invalid("Scene::prepare: an instance's joints are not as many as its skin's"));
                }
                if bounds.is_none() {
                    bounds = posed_sphere(&sk.spheres, joints);
                }
            }
            self.slots[i].bounds = bounds;
        }
        let k = &mut self.skin;
        k.jobs = 0;
        k.stats = SkinStats::default();
        if k.posed.is_empty() {
            return Ok(());
        }
        // one instance per posed mesh: two jobs would write the same vertices
        for &i in &k.posed {
            let m = slot(self.slots[i as usize].mesh);
            if self.mesh_use.get(m).is_some_and(|u| u.n > 1) {
                return Err(GpuError::Invalid("Scene::prepare: a posed mesh with more than one instance (Renderer::add_posed_mesh: one per figure)"));
            }
        }
        r.skin_pipeline()?;
        let mut jobs: Vec<[u32; JOB_WORDS]> = Vec::with_capacity(k.posed.len());
        let (mut joints, mut groups, mut vertices, mut with) = (0u32, 0u32, 0u64, 0u32);
        for &i in &k.posed {
            let m = slot(self.slots[i as usize].mesh);
            let Some(src) = r.skins.posed_source(m) else { continue };
            let Some(sk) = r.skins.skinned(src) else { continue };
            let (pm, sm) = (r.meshes[m], r.meshes[src]);
            let own = k.joints.get(i as usize).is_some_and(|v| !v.is_empty());
            let palette = if own { joints } else { BIND_POSE };
            if own {
                joints += sk.joints;
                with += 1;
            }
            jobs.push([sm.base_vertex, pm.base_vertex, pm.vertices, sk.attrs, palette, sk.joints, groups, 0]);
            groups += pm.vertices.div_ceil(WG_SKIN);
            vertices += pm.vertices as u64;
        }
        let jb = jobs.len() as u64 * JOB_WORDS as u64 * 4;
        let bytes = jb + joints as u64 * 48;
        if k.up.len() <= frame {
            k.up.resize_with(frame + 1, || None);
        }
        if k.up[frame].as_ref().is_none_or(|b| b.size() < bytes) {
            k.up[frame] = Some(self.dev.create_buffer(&BufferDesc { size: bytes.next_power_of_two().max(4096), usage: BufferUsage::NONE, memory: MemoryKind::Upload })?);
        }
        if k.data.as_ref().is_none_or(|b| b.size() < bytes) {
            k.data = Some(self.dev.create_buffer(&BufferDesc { size: bytes.next_power_of_two().max(4096), usage: BufferUsage::STORAGE, memory: MemoryKind::Device })?);
            k.group = None;
        }
        if let Some(up) = &k.up[frame] {
            up.write(0, &jobs)?;
            let mut at = jb;
            for &i in &k.posed {
                let v = k.joints_of(i as usize);
                if !v.is_empty() {
                    up.write(at, v)?;
                    at += v.len() as u64 * 48;
                }
            }
        }
        let of = (r.bindings_gen, r.skins.attrs_gen);
        if k.group.is_none() || k.group_of != of {
            let (Some((layout, _)), Some(attrs), Some(data)) = (&r.skins.pass, &r.skins.attrs, &k.data) else { return Err(GpuError::Invalid("Scene::prepare: no skinning pass")) };
            k.group = Some(self.dev.create_bind_group(&BindGroupDesc { layout, entries: &[entry(0, &r.vertices.buf), entry(1, &attrs.buf), entry(2, data)] })?);
            k.group_of = of;
        }
        k.jobs = jobs.len() as u32;
        k.groups = groups;
        k.palettes = jobs.len() as u32 * 2;
        k.bytes = bytes;
        k.stats = SkinStats { instances: k.jobs, posed: with, vertices, joints, bytes };
        self.upload.bytes += bytes;
        Ok(())
    }
}

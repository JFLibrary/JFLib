// far_shadow -- (GAME2 engine wave 1) the sun's shadows beyond the cascades: hills, woods and houses as far as one sees
// (docs/RENDER3D.md "Ferne Schatten"; far_shadow.wgsl makes the maps, look.wgsl far_shadow reads them).
//
// Two square windows of the land around the camera, a fine one and one four times as wide, each a map of how high the sun's
// shadow stands over every place (and how far away what throws it stands).  A map is made in steps: what casts is drawn from
// straight above into a depth buffer (the terrain, and the meshes Renderer::set_far_caster names), then about ten small passes
// carry its heights along the sun's way over the land.  The steps are spread over frames into the layer nobody reads, then the
// layers change places: the map is only made anew when the camera has gone an eighth of it, when the sun has moved, or when
// something that casts came or went, never from frame to frame.  Its texels lie fast on the world, so a new one says the same of
// the same place, and nothing flickers while the camera moves or turns.
//
// The maps belong to the Renderer (group 2 binds them), the Scene whose frames it draws fills them; two scenes drawn in turn by
// one renderer make them anew each time.

use alloc::boxed::Box;
use alloc::vec::Vec;

use gpu::*;

use crate::math::{self, V3};
use crate::scene::ViewLists;
use crate::{DEPTH_CLEAR, GpuClass, MeshId, Renderer, Scene};

/// the near map and the far one
const MAPS: usize = 2;
/// bytes of look.wgsl's FarMap
pub(crate) const FAR_BYTES: u64 = 64;
/// where a frame's stage holds the view from above, and FarMap behind it
pub(crate) const FAR_AT: u64 = crate::look::STAGE_END;
pub(crate) const FAR_STAGE: u64 = crate::CASCADE_VIEW_BYTES + FAR_BYTES;
/// the view's bit in cull.wgsl's lists[l].z: set for a mesh that does not cast into the far maps
pub(crate) const FAR_BIT: u32 = 1 << 21;
/// the passes a frame runs of a map that is made anew while the old one is still read
const PASSES_A_FRAME: u32 = 2;
/// how far the sun may have moved from a map's (the cosine: 0.15 degrees)
const SUN_MOVED: f64 = 0.999_996_573;

/// the sun's shadows beyond the cascades (Scene::set_far_shadows)
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct FarShadows {
    /// texels a side of each of the two maps (256 ..= 4096, a power of two)
    pub size: u32,
    /// metres a texel of the near map and of the far one, which is at least twice as wide
    pub spacing: [f64; 2],
    /// the lowest ground and the highest top of all that casts (world coordinates; what lies outside is cut off there)
    pub heights: [f64; 2],
    /// the sun's disc (radians across): how fast a shadow's edge softens with the distance from what throws it
    pub sun_angle: f32,
    /// how far a point may lie under the shadow's height and still be lit (metres), and how much farther per metre from the eye:
    /// the land is drawn coarser far away than it was when the map was made
    pub bias: f32,
    pub bias_far: f32,
}

impl FarShadows {
    /// 1024 texels of 1 m and of 4 m (2 km to each side) for a land between `lowest` and `highest`
    pub const fn new(lowest: f64, highest: f64) -> FarShadows {
        FarShadows { size: 1024, spacing: [1.0, 4.0], heights: [lowest, highest], sun_angle: 0.02, bias: 0.2, bias_far: 0.001 }
    }

    /// the same land with maps of another size, their texels as much larger or smaller
    pub fn with_size(self, size: u32) -> FarShadows {
        let k = self.size as f64 / size.max(1) as f64;
        FarShadows { size, spacing: self.spacing.map(|s| s * k), ..self }
    }

    /// the same maps with texels of other sizes (metres: the near one's, the far one's)
    pub fn with_spacing(self, spacing: [f64; 2]) -> FarShadows {
        FarShadows { spacing, ..self }
    }

    /// what a GPU of this class should have: High as it is, Medium half the texels, Low and Software none
    pub fn for_class(self, class: GpuClass) -> Option<FarShadows> {
        match class {
            GpuClass::High => Some(self),
            GpuClass::Medium => Some(self.with_size((self.size / 2).max(256))),
            _ => None,
        }
    }

    fn check(&self) -> Result<()> {
        let [a, b] = self.spacing;
        let [lo, hi] = self.heights;
        let fine = (256..=4096).contains(&self.size) && self.size.is_power_of_two() && a.is_finite() && b.is_finite() && a > 0.0 && b >= 2.0 * a && lo.is_finite() && hi.is_finite()
            && hi > lo && hi - lo <= 8192.0 && self.sun_angle >= 0.0 && self.sun_angle <= 0.5 && (0.0..=1000.0).contains(&self.bias) && (0.0..=1.0).contains(&self.bias_far);
        if fine { Ok(()) } else { Err(GpuError::Invalid("FarShadows: 256 ..= 4096 texels (a power of two), the far map's at least twice the near one's, lowest < highest (8192 m at most), sun_angle 0 ..= 0.5, bias 0 ..= 1000, bias_far 0 ..= 1")) }
    }
}

/// (tests, tools) what the far maps are doing
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct FarShadowStats {
    /// per map: how often it was made, whether it is read
    pub made: [u32; 2],
    pub ready: [bool; 2],
    /// a map is being made
    pub busy: bool,
    /// passes of the last prepared frame (the view from above counts as one)
    pub passes: u32,
}

/// a map that was made: its first texel (world / spacing), the sun it was made for, its layer
#[derive(Clone, Copy, Debug)]
struct Made {
    start: [i64; 2],
    sun: V3,
    layer: u32,
}

/// a map in the making: what it will be, whether the view from above is drawn, the passes it takes, how many are done
#[derive(Clone, Copy, Debug)]
struct Job {
    map: usize,
    made: Made,
    seen: bool,
    passes: u32,
    done: u32,
    outer: Option<Made>,
}

/// what the frames that went out have done
#[derive(Clone, Copy, Debug, Default)]
struct State {
    maps: [Option<Made>; MAPS],
    stale: [bool; MAPS],
    job: Option<Job>,
    count: [u32; MAPS],
}

/// a pass of this frame: the source it reads (Build::temp), the far map's layer it goes on in, where it writes
#[derive(Clone, Copy, Debug)]
struct Pass {
    first: bool,
    src: usize,
    outer: usize,
    to: To,
    push: [f32; 12],
}

#[derive(Clone, Copy, Debug)]
enum To {
    Temp(usize),
    Layer(usize),
}

/// a scene's far shadows
pub(crate) struct Far {
    pub desc: FarShadows,
    /// whose maps the renderer holds (FarMap::owner)
    id: u64,
    /// the view from above (Scene::grow makes it)
    pub view: Option<ViewLists>,
    state: State,
    /// after this frame, if it goes out
    next: State,
    /// this frame draws the view from above, then these passes; it has its block in the stage
    pub tops: bool,
    passes: Vec<Pass>,
    /// per slot the sphere of a caster in the maps (world; radius below 0: none)
    seen: Vec<[f32; 4]>,
    /// Renderer::far_gen at the last look at all slots
    pub seen_gen: u64,
}

impl Far {
    fn new(desc: FarShadows) -> Far {
        Far { desc, id: 0, view: None, state: State::default(), next: State::default(), tops: false, passes: Vec::new(), seen: Vec::new(), seen_gen: u64::MAX }
    }

    /// something that casts changed over min ..= max (x, z)
    fn stale(&mut self, min: [f64; 2], max: [f64; 2]) {
        for k in 0..MAPS {
            // (a map not made yet, or one in the making, takes it as it is when it is drawn)
            let s = self.desc.spacing[k];
            let n = self.desc.size as f64;
            let near = |m: &Made| (0..2).all(|a| max[a] >= m.start[a] as f64 * s && min[a] <= (m.start[a] as f64 + n) * s);
            if self.state.maps[k].as_ref().is_some_and(near) || self.state.job.is_some_and(|j| j.map == k && near(&j.made)) {
                self.state.stale[k] = true;
            }
        }
    }

    /// the frame went to the GPU
    pub fn submitted(&mut self) {
        self.state = self.next;
        self.tops = false;
        self.passes.clear();
    }

    /// the place of a caster in slot i (None: it casts no more): the maps over it are to be made anew when it moved by more than a
    /// part of a texel
    pub fn look(&mut self, i: usize, now: Option<[f32; 4]>) {
        const NONE: [f32; 4] = [0.0, 0.0, 0.0, -1.0];
        if self.seen.len() <= i {
            if now.is_none() {
                return;
            }
            self.seen.resize(i + 1, NONE);
        }
        let was = self.seen[i];
        let is = now.unwrap_or(NONE);
        if was[3] < 0.0 && is[3] < 0.0 {
            return;
        }
        let slack = (0.4 * self.desc.spacing[0]) as f32;
        if was[3] >= 0.0 && is[3] >= 0.0 && (0..4).all(|k| (was[k] - is[k]).abs() <= slack) {
            return;
        }
        self.seen[i] = is;
        for q in [was, is] {
            if q[3] >= 0.0 {
                let (x, z, r) = (q[0] as f64, q[2] as f64, q[3] as f64);
                self.stale([x - r, z - r], [x + r, z + r]);
            }
        }
    }
}

/// where a map's window should lie around the eye: whole sixteenths of it, so that going to and fro does not make it anew
fn window(eye: V3, spacing: f64, size: u32) -> [i64; 2] {
    let step = size as f64 / 16.0;
    let at = |v: f64| (math::floor(v / (spacing * step) + 0.5) * step) as i64 - size as i64 / 2;
    [at(eye[0]), at(eye[2])]
}

/// the way towards the sun over the land in a map of this spacing: per step (a texel along the axis it goes farther along) the texels
/// in x and z, the height the ray gains, its length (m); and how many doublings of the step reach across `range` metres of height
fn steps(sun: V3, spacing: f64, size: u32, range: f64) -> ([f64; 4], u32) {
    let flat = math::len([sun[0], 0.0, sun[2]]);
    let (x, z) = if flat > 1e-6 { (sun[0] / flat, sun[2] / flat) } else { (1.0, 0.0) };
    let tan = (sun[1] / flat.max(1e-6)).clamp(0.02, 200.0);
    let m = x.abs().max(z.abs());
    let length = spacing / m;
    let gain = tan * length;
    let mut doublings = 0;
    while (1u32 << doublings) < size && gain * ((1u64 << doublings) as f64) < range {
        doublings += 1;
    }
    ([x / m, z / m, gain, length], doublings)
}

/// Scene::prepare: what this frame does of the maps, its view from above and its block into the stage.  None: no far shadows this
/// frame (look.wgsl gets zeros)
pub(crate) fn prepare(f: &mut Far, r: &mut Renderer, eye: V3, sun: V3, origin: V3) -> Result<([f32; 60], [f32; FAR_BYTES as usize / 4])> {
    let d = f.desc;
    r.far_maps(d.size)?;
    if f.id == 0 {
        r.far_ids += 1;
        f.id = r.far_ids;
    }
    if r.shadow.far.owner != f.id {
        r.shadow.far.owner = f.id;
        f.state = State { count: f.state.count, ..State::default() };
    }
    f.tops = false;
    f.passes.clear();
    let mut next = f.state;
    let mut view = [0.0f32; 60];
    let l = math::norm(sun);
    let low = !(l[1] > 0.01);
    let range = d.heights[1] - d.heights[0];
    if next.job.is_none() && !low {
        // the far map first: the near one goes on in it beyond its edge
        for map in (0..MAPS).rev() {
            let s = d.spacing[map];
            let want = match &next.maps[map] {
                None => true,
                Some(m) => {
                    let off = |k: usize, e: f64| (e / s - (m.start[k] as f64 + d.size as f64 * 0.5)).abs() > d.size as f64 * 0.125;
                    next.stale[map] || math::dot(m.sun, l) < SUN_MOVED || off(0, eye[0]) || off(1, eye[2])
                }
            };
            if want {
                let layer = match &next.maps[map] {
                    Some(m) => m.layer ^ 1,
                    None => 2 * map as u32,
                };
                let (_, doublings) = steps(l, s, d.size, range);
                next.job = Some(Job { map, made: Made { start: window(eye, s, d.size), sun: l, layer }, seen: false, passes: 1 + doublings, done: 0, outer: if map == 0 { next.maps[1] } else { None } });
                next.stale[map] = false;
                break;
            }
        }
    }
    if let Some(mut j) = next.job {
        let s = d.spacing[j.map];
        let n = d.size as f64;
        let (step, _) = steps(j.made.sun, s, d.size, range);
        let fresh = next.maps[j.map].is_none();
        let first = !j.seen;
        if first {
            // from straight above: x to the right, z down, the floor at depth 0 and the top at 1.  The detail levels are those of a view
            // 280 texels high, at any distance: the map's texels, not the camera, say how fine what casts must be
            f.tops = true;
            j.seen = true;
            let side = n * s;
            let c = [(j.made.start[0] as f64) * s + 0.5 * side, 0.0, (j.made.start[1] as f64) * s + 0.5 * side];
            let above = crate::Cascade { near: 0.0, far: 0.0, center: c, radius: 0.5 * side, texel: s, axes: [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]], z_far: d.heights[0], z_near: d.heights[1] };
            view = above.view_block(origin, [0.0, 0.0, 0.0, (2.0 / (280.0 * s)) as f32], 1.0);
        }
        // (the first time all of it at once; later the view from above in a frame of its own, then a few passes a frame)
        let todo = if fresh { j.passes } else if first { 0 } else { PASSES_A_FRAME };
        let until = (j.done + todo).min(j.passes);
        let (outer, on) = match &j.outer {
            Some(o) => {
                let k = s / d.spacing[1];
                (o.layer as usize, [(j.made.start[0] as f64 * k - o.start[0] as f64) as f32, (j.made.start[1] as f64 * k - o.start[1] as f64) as f32, k as f32, 1.0])
            }
            // (nothing read there: a layer this pass does not write)
            None => (0, [0.0; 4]),
        };
        for k in j.done..until {
            let far = if k == 0 { 1.0 } else { (1u64 << (k - 1)) as f64 };
            let push = [(step[0] * far) as f32, (step[1] * far) as f32, (step[2] * far) as f32, (step[3] * far) as f32, range as f32, d.size as f32, on[3], if j.map == 0 { 1.0 } else { 0.0 }, on[0], on[1], on[2], 0.0];
            let to = if k + 1 == j.passes { To::Layer(j.made.layer as usize) } else { To::Temp(k as usize % 2) };
            f.passes.push(Pass { first: k == 0, src: (k as usize + 1) % 2, outer, to, push });
        }
        j.done = until;
        if j.done == j.passes {
            next.maps[j.map] = Some(j.made);
            next.count[j.map] += 1;
            next.job = None;
        } else {
            next.job = Some(j);
        }
    }
    f.next = next;
    // the block: what this frame reads
    let mut w = [0.0f32; FAR_BYTES as usize / 4];
    if low {
        return Ok((view, w));
    }
    for k in 0..MAPS {
        let s = d.spacing[k];
        w[4 * k + 3] = -1.0;
        if let Some(m) = &next.maps[k] {
            w[4 * k..4 * k + 4].copy_from_slice(&[(origin[0] / s - m.start[0] as f64) as f32, (origin[2] / s - m.start[1] as f64) as f32, (1.0 / s) as f32, m.layer as f32]);
        }
    }
    let cos2 = (l[0] * l[0] + l[2] * l[2]).max(0.01);
    w[8..12].copy_from_slice(&[(d.heights[0] - origin[1]) as f32, d.size as f32, (d.sun_angle as f64 / cos2) as f32, d.bias]);
    w[12] = d.bias_far;
    Ok((view, w))
}

// ---------------------------------------------------------------- the renderer's part

/// the maps and what group 2 binds of them
pub(crate) struct FarMap {
    size: u32,
    /// layers 0 and 1 the near map, 2 and 3 the far one: one of each is read while the other is made
    layers: Vec<TextureView>,
    pub array: TextureView,
    pub ubo: Buffer,
    owner: u64,
    build: Option<Box<Build>>,
}

/// what the maps are made with
struct Build {
    tops: Texture,
    temp: [Texture; 2],
    first: RenderPipeline,
    step: RenderPipeline,
    /// by the source (temp) and the layer of the far map
    groups: Vec<[BindGroup; 2 * MAPS]>,
    /// impostors seen from above
    impostors: RenderPipeline,
}

const FORMAT: Format = Format::Rg16Float;

impl FarMap {
    pub fn new(dev: &Device) -> Result<FarMap> {
        let ubo = dev.create_buffer(&BufferDesc { size: FAR_BYTES, usage: BufferUsage::UNIFORM, memory: MemoryKind::Device })?;
        dev.queue().write_buffer(&ubo, 0, &[0u32; FAR_BYTES as usize / 4])?;
        let (layers, array) = FarMap::textures(dev, 1)?;
        Ok(FarMap { size: 1, layers, array, ubo, owner: 0, build: None })
    }

    /// the four layers, cleared and left in Layout::Sampled (their own submission)
    fn textures(dev: &Device, size: u32) -> Result<(Vec<TextureView>, TextureView)> {
        let n = 2 * MAPS as u32;
        let tex = dev.create_texture(&TextureDesc { width: size, height: size, depth: 1, layers: n, mips: 1, format: FORMAT, usage: TextureUsage::COLOR_TARGET | TextureUsage::SAMPLED, cube: false })?;
        let mut layers = Vec::with_capacity(n as usize);
        for k in 0..n {
            layers.push(tex.create_view(&ViewDesc { dim: ViewDim::D2, base_mip: 0, mips: 1, base_layer: k, layers: 1 })?);
        }
        let array = tex.create_view(&ViewDesc { dim: ViewDim::D2Array, base_mip: 0, mips: 1, base_layer: 0, layers: 0 })?;
        let mut e = dev.encoder()?;
        for v in &layers {
            e.begin_render(&RenderPassDesc { color: &[target(v, Load::Clear, Layout::Undefined)], depth: None });
            e.end_render();
        }
        dev.queue().submit([e.finish()?])?;
        Ok((layers, array))
    }
}

/// a pass's colour target, left in Layout::Sampled
fn target(view: &TextureView, load: Load, before: Layout) -> ColorAttachment<'_> {
    ColorAttachment { view, load, clear: [-1000.0, 0.0, 0.0, 0.0], store: true, before, after: Layout::Sampled }
}

#[cfg(not(target_arch = "wasm32"))]
fn modules(dev: &Device) -> Result<[ShaderModule; 5]> {
    let m = |w: &[u32]| ShaderModule::from_spirv(dev, w);
    Ok([m(crate::VS_FAR_SPV)?, m(crate::FS_FAR_FIRST_SPV)?, m(crate::FS_FAR_STEP_SPV)?, m(crate::VS_IMPOSTOR_FAR_SPV)?, m(crate::FS_IMPOSTOR_SHADOW_SPV)?])
}

#[cfg(target_arch = "wasm32")]
fn modules(dev: &Device) -> Result<[ShaderModule; 5]> {
    let m = ShaderModule::from_wgsl(dev, crate::FAR_SHADOW_WGSL)?;
    let d = ShaderModule::from_wgsl(dev, crate::DRAW_WGSL)?;
    Ok([m.clone(), m.clone(), m, d.clone(), d])
}

impl Build {
    fn new(r: &Renderer, size: u32, layers: &[TextureView]) -> Result<Build> {
        let dev = &r.dev;
        let f = Stages::FRAGMENT;
        let layout = dev.create_bind_group_layout(&[Binding { binding: 0, kind: BindingKind::Texture, stages: f }, Binding { binding: 1, kind: BindingKind::Texture, stages: f },
                                                    Binding { binding: 2, kind: BindingKind::Texture, stages: f }])?;
        let pl = dev.create_pipeline_layout(&PipelineLayoutDesc { groups: &[&layout], push_constants: 48 })?;
        let [vs, first, step, vi, fi] = modules(dev)?;
        let pass = |module: &ShaderModule, entry: &'static str| {
            dev.create_render_pipeline(&RenderPipelineDesc {
                layout: &pl,
                vertex: ShaderStage::new(&vs, "vs_far"),
                fragment: Some(ShaderStage::new(module, entry)),
                buffers: &[],
                topology: Topology::Triangles,
                cull: Cull::None,
                front_cw: false,
                targets: &[ColorTarget { format: FORMAT, blend: None, write_mask: 0xF }],
                depth: None,
            })
        };
        let (first, step) = (pass(&first, "fs_far_first")?, pass(&step, "fs_far_step")?);
        let impostors = dev.create_render_pipeline(&RenderPipelineDesc {
            layout: &r.shadow_pl,
            vertex: ShaderStage::new(&vi, "vs_impostor_far"),
            fragment: Some(ShaderStage::new(&fi, "fs_impostor_shadow")),
            buffers: &[],
            topology: Topology::Triangles,
            cull: Cull::None,
            front_cw: false,
            targets: &[],
            depth: Some(DepthState { format: Format::Depth32Float, write: true, compare: Compare::Greater }),
        })?;
        let tex = |format, usage| dev.create_texture(&TextureDesc { width: size, height: size, depth: 1, layers: 1, mips: 1, format, usage: usage | TextureUsage::SAMPLED, cube: false });
        let tops = tex(Format::Depth32Float, TextureUsage::DEPTH_TARGET)?;
        let temp = [tex(FORMAT, TextureUsage::COLOR_TARGET)?, tex(FORMAT, TextureUsage::COLOR_TARGET)?];
        let mut e = dev.encoder()?;
        e.begin_render(&RenderPassDesc { color: &[], depth: Some(DepthAttachment { view: tops.view(), load: Load::Clear, clear: DEPTH_CLEAR, store: true, before: Layout::Undefined, after: Layout::Sampled }) });
        e.end_render();
        for t in &temp {
            e.begin_render(&RenderPassDesc { color: &[target(t.view(), Load::Clear, Layout::Undefined)], depth: None });
            e.end_render();
        }
        dev.queue().submit([e.finish()?])?;
        let tex = |binding, v| BindEntry { binding, resource: Resource::Texture(v) };
        let group = |src: usize, outer: usize| dev.create_bind_group(&BindGroupDesc { layout: &layout, entries: &[tex(0, tops.view()), tex(1, temp[src].view()), tex(2, &layers[outer])] });
        let mut groups = Vec::with_capacity(2);
        for src in 0..2 {
            groups.push([group(src, 0)?, group(src, 1)?, group(src, 2)?, group(src, 3)?]);
        }
        Ok(Build { tops, temp, first, step, groups, impostors })
    }
}

impl Renderer {
    /// (GAME2 engine wave 1) a mesh's instances cast into the far maps (Scene::set_far_shadows), or not (a new mesh does not): for what
    /// stands fast, houses, trees, stand-ins of streamed land.  What moves would have them made anew all the time.  It does not
    /// matter which views draw the mesh (set_mesh_views): a stand-in that no camera sees can throw the far shadow of what it
    /// stands for.  Invalid for a mesh the renderer does not have
    pub fn set_far_caster(&mut self, mesh: MeshId, on: bool) -> Result<()> {
        let Some(m) = self.mesh_ids.get(mesh.0) else { return Err(GpuError::Invalid("set_far_caster: a mesh the renderer does not have")) };
        if self.views.len() <= m {
            self.views.resize(m + 1, 0);
        }
        if (self.views[m] & crate::VIEWS_FAR != 0) != on {
            self.views[m] ^= crate::VIEWS_FAR;
            self.views_gen += 1;
            self.far_gen += 1;
            self.log_mesh(m);
        }
        Ok(())
    }

    /// (GAME2 engine wave 1) whether a mesh casts into the far maps
    pub fn is_far_caster(&self, mesh: MeshId) -> bool {
        self.mesh_ids.get(mesh.0).is_some_and(|m| self.casts_far(m))
    }

    pub(crate) fn casts_far(&self, slot: usize) -> bool {
        self.views.get(slot).is_some_and(|v| v & crate::VIEWS_FAR != 0)
    }

    /// maps of this size and what they are made with
    fn far_maps(&mut self, size: u32) -> Result<()> {
        if self.shadow.far.size == size && self.shadow.far.build.is_some() {
            return Ok(());
        }
        let dev = self.dev.clone();
        let (layers, array) = FarMap::textures(&dev, size)?;
        let build = Build::new(self, size, &layers)?;
        let m = &mut self.shadow.far;
        (m.size, m.layers, m.array, m.owner, m.build) = (size, layers, array, 0, Some(Box::new(build)));
        self.shadow.far_gen += 1;
        self.shadow.regroup(&dev)
    }

    /// (record, with the frame's copies) the view from above and look.wgsl's block
    pub(crate) fn far_copies<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene) {
        let stage = &s.frames[s.slot].stage;
        if let Some(v) = s.far.as_ref().filter(|f| f.tops).and_then(|f| f.view.as_ref()) {
            e.copy_buffer(stage, FAR_AT, &v.ubo, 0, crate::VIEW_BYTES);
        }
        // (a scene without them draws with zeros there: another one of this renderer may have had some)
        if s.look.variant.is_some() {
            e.copy_buffer(stage, FAR_AT + crate::CASCADE_VIEW_BYTES, &self.shadow.far.ubo, 0, FAR_BYTES);
        }
    }

    /// (record, between the cascades' passes and the picture's) this frame's part of the maps
    pub(crate) fn far_passes<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene) {
        let (Some(f), Some(b)) = (s.far.as_ref(), self.shadow.far.build.as_ref()) else { return };
        if let Some(v) = f.view.as_ref().filter(|_| f.tops) {
            let depth = DepthAttachment { view: b.tops.view(), load: Load::Clear, clear: DEPTH_CLEAR, store: true, before: Layout::Sampled, after: Layout::Sampled };
            e.begin_render(&RenderPassDesc { color: &[], depth: Some(depth) });
            self.draw_shadow(e, s, v);
            self.draw_impostors(e, s, v, &b.impostors, false);
            if let Some(t) = &s.terrain {
                t.draw(e, self, crate::terrain::FAR_VIEW, true);
            }
            e.end_render();
        }
        for p in &f.passes {
            let view = match p.to {
                To::Temp(k) => b.temp[k].view(),
                To::Layer(k) => &self.shadow.far.layers[k],
            };
            e.begin_render(&RenderPassDesc { color: &[target(view, Load::Discard, Layout::Sampled)], depth: None });
            e.set_render_pipeline(if p.first { &b.first } else { &b.step });
            e.set_bind_group(0, &b.groups[p.src][p.outer]);
            e.push_constants(0, &p.push);
            e.draw(3, 1, 0, 0);
            e.end_render();
        }
    }
}

// ---------------------------------------------------------------- the scene's part

impl Scene {
    /// (GAME2 engine wave 1) The sun's shadows beyond the last cascade (or without any cascade, everywhere): the terrain and the
    /// meshes Renderer::set_far_caster names throw them, as far as the far map reaches.  They are drawn by look.wgsl's pictures
    /// (the scene gets its Plain one at least).  None: none, the picture as before.  Invalid for a description out of range
    pub fn set_far_shadows(&mut self, d: Option<&FarShadows>) -> Result<()> {
        let Some(d) = d else {
            self.far = None;
            return Ok(());
        };
        d.check()?;
        if self.far.as_ref().is_none_or(|f| f.desc.size != d.size || f.desc.spacing != d.spacing || f.desc.heights != d.heights) {
            let view = self.far.take().and_then(|f| f.view);
            self.far = Some(Box::new(Far { view, ..Far::new(*d) }));
        }
        if let Some(f) = &mut self.far {
            f.desc = *d;
        }
        Ok(())
    }

    pub fn far_shadows(&self) -> Option<FarShadows> {
        self.far.as_ref().map(|f| f.desc)
    }

    /// (GAME2 engine wave 1) something that casts changed over the world's rectangle min ..= max (x, z): the maps over it are made
    /// anew in the next frames.  Instances of far casters that come, go or move, and invalidate_terrain for a piece of land larger
    /// than 16 texels, say it themselves
    pub fn invalidate_far_shadows(&mut self, min: [f64; 2], max: [f64; 2]) {
        if let Some(f) = &mut self.far {
            f.stale(min, max);
        }
    }

    /// (tests, tools) what the far maps are doing
    pub fn far_shadow_stats(&self) -> FarShadowStats {
        self.far.as_ref().map_or(FarShadowStats::default(), |f| FarShadowStats {
            made: f.next.count,
            ready: f.next.maps.map(|m| m.is_some()),
            busy: f.next.job.is_some(),
            passes: f.passes.len() as u32 + f.tops as u32,
        })
    }

    /// (invalidate_terrain) a piece of land changed
    pub(crate) fn far_land(&mut self, min: [f64; 2], max: [f64; 2]) {
        if let Some(f) = &mut self.far {
            if (max[0] - min[0]).max(max[1] - min[1]) > 16.0 * f.desc.spacing[0] {
                f.stale(min, max);
            }
        }
    }
}

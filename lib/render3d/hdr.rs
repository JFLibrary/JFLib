// hdr -- (GAME2 wave 2b) a scene drawn in linear light and the passes after it (hdr.wgsl; look.rs says when; docs/RENDER3D.md
// "Das Bild von Stil 1").  Per depth attachment the renderer keeps, in a chain a shared borrow can grow (as post.rs), the
// scene's image (Rgba16Float, the attachment's size), with ambient occlusion the two images of the direct and the ambient
// light, the occlusion's raw and blurred images (full or half size), the bloom's chain; and their groups.
//
// A frame of a scene in linear light (Renderer::record_hdr; the culling and the shadows before it are record's):
//   Hdr:   the scene's passes as record has them (phase 1, phase 2, the outline, the blended instances and particles), into
//          the scene's image instead of the target, then the passes below
//   Split: phase 1 and phase 2 into the two images (the direct light, the ambient light; the normal in their alphas), the
//          occlusion (fs_ao), its blur, the composition into the scene's image; the outline; a pass of the blended instances
//          and particles over it (the depth tested); then the passes below
//   then:  the automatic exposure (the histogram and the exposure: compute), the bloom (down 1 ..= n, up n - 1 ..= 1), the
//          last pass into the target (or FXAA's image, FXAA after it)
// Barriers: images go Undefined -> ColorTarget -> Sampled through their passes (fully drawn every frame, their old contents
// not kept); the depth buffer stays Sampled between the passes that read it (as with the outline); the histogram's and the
// exposure's writes go before the exposure's and the last passes' reads by barriers here; the frame before's reads of the
// exposure's state are behind record's first barrier (graphics reads before compute).

use alloc::boxed::Box;
use alloc::vec::Vec;
use core::cell::{Cell, OnceCell};

use gpu::*;

use crate::detail::{M_AO, M_BLEND, M_BLOOM, M_COMPOSE, M_CULL_LATE, M_EXPOSURE, M_LAST, M_OUTLINE, M_P1_IMPOSTORS, M_P1_LISTS, M_P1_REST, M_P1_TERRAIN, M_P2_LISTS, M_P2_REST,
                    M_PLANTS_DRAW, M_PLANTS_PLACE, M_PYRAMID, M_SKY, M_SMOKE, M_SPARKS, M_TEMPORAL, M_WATER};
use crate::look::{self, EXPO_BYTES, HDR_BYTES, Modules, Variant};
use crate::scene::{Particles, ViewLists};
use crate::{BLEND_HEAD, DRAW_BYTES, Renderer, Scene};

/// the HDR passes' layouts and pipelines (the renderer's, made with the first scene in linear light)
pub(crate) struct Post {
    /// group 0 of the occlusion's passes (the uniform block, depth, the direct and the ambient image, an occlusion image), of
    /// the image passes (the uniform block, a sampler, two images), of the histogram (the uniform block, the scene's image);
    /// group 1 of fs_down0 and fs_final (the grading's table, the exposure) and of the compute shaders (the exposure)
    pub layout_ao: BindGroupLayout,
    pub layout_img: BindGroupLayout,
    pub layout_cs: BindGroupLayout,
    pub frag1: BindGroupLayout,
    pub cs1: BindGroupLayout,
    pub ao: RenderPipeline,
    pub ao_blur: RenderPipeline,
    pub compose: RenderPipeline,
    pub down0: RenderPipeline,
    pub down: RenderPipeline,
    pub up: RenderPipeline,
    /// into the renderer's colour format (sRGB encoded for 8-bit targets as RendererDesc says)
    pub last: RenderPipeline,
    pub histogram: ComputePipeline,
    pub exposure: ComputePipeline,
    /// the particles' and the outline's pipelines into the scene's image (Rgba16Float, no sRGB)
    pub particles: RenderPipeline,
    pub outline: RenderPipeline,
    pub sampler: Sampler,
    /// the uniform block: every frame copies its scene's into it
    pub ubo: Buffer,
}

impl Post {
    pub(crate) fn new(r: &Renderer, m: &Modules) -> Result<Post> {
        let dev = &r.dev;
        let b = |binding, kind, stages| Binding { binding, kind, stages };
        let (fs, cs) = (Stages::FRAGMENT, Stages::COMPUTE);
        let layout_ao = dev.create_bind_group_layout(&[b(0, BindingKind::UniformBuffer, fs), b(1, BindingKind::Texture, fs), b(2, BindingKind::Texture, fs),
                                                       b(3, BindingKind::Texture, fs), b(4, BindingKind::Texture, fs)])?;
        let layout_img = dev.create_bind_group_layout(&[b(0, BindingKind::UniformBuffer, fs), b(5, BindingKind::Sampler, fs), b(6, BindingKind::Texture, fs),
                                                        b(7, BindingKind::Texture, fs)])?;
        let layout_cs = dev.create_bind_group_layout(&[b(0, BindingKind::UniformBuffer, cs), b(6, BindingKind::Texture, cs)])?;
        let frag1 = dev.create_bind_group_layout(&[b(1, BindingKind::StorageBufferRead, fs), b(2, BindingKind::StorageBufferRead, fs)])?;
        let cs1 = dev.create_bind_group_layout(&[b(0, BindingKind::StorageBuffer, cs)])?;
        let pl = |g: &[&BindGroupLayout]| dev.create_pipeline_layout(&PipelineLayoutDesc { groups: g, push_constants: 0 });
        let (pl_ao, pl_img, pl_img1, pl_cs) = (pl(&[&layout_ao])?, pl(&[&layout_img])?, pl(&[&layout_img, &frag1])?, pl(&[&layout_cs, &cs1])?);
        let h = &m.hdr;
        let full = |layout: &PipelineLayout, k: usize, format: Format, constants: &[Constant]| dev.create_render_pipeline(&RenderPipelineDesc {
            layout,
            vertex: ShaderStage::new(&h[0], look::HDR_ENTRIES[0]),
            fragment: Some(ShaderStage { module: &h[k], entry: look::HDR_ENTRIES[k], constants }),
            buffers: &[],
            topology: Topology::Triangles,
            cull: Cull::None,
            front_cw: false,
            targets: &[ColorTarget { format, blend: None, write_mask: 0xF }],
            depth: None,
        });
        let f16 = Format::Rgba16Float;
        let enc = [Constant { id: 0, value: 1.0 }];
        let encode: &[Constant] = if r.desc.encodes_srgb() { &enc } else { &[] };
        let ao = full(&pl_ao, 1, Format::R8Unorm, &[])?;
        let ao_blur = full(&pl_ao, 2, Format::R8Unorm, &[])?;
        let compose = full(&pl_ao, 3, f16, &[])?;
        let down0 = full(&pl_img1, 4, f16, &[])?;
        let down = full(&pl_img, 5, f16, &[])?;
        let up = full(&pl_img, 6, f16, &[])?;
        let last = full(&pl_img1, 7, r.desc.color, encode)?;
        let histogram = dev.create_compute_pipeline(&ComputePipelineDesc { layout: &pl_cs, shader: ShaderStage::new(&h[8], look::HDR_ENTRIES[8]) })?;
        let exposure = dev.create_compute_pipeline(&ComputePipelineDesc { layout: &pl_cs, shader: ShaderStage::new(&h[9], look::HDR_ENTRIES[9]) })?;
        // the particles and the outline into the scene's image: post.rs's pipelines for Rgba16Float
        let pm = &r.md.post;
        let ppl = dev.create_pipeline_layout(&PipelineLayoutDesc { groups: &[&r.post.particles_layout], push_constants: 0 })?;
        let particles = dev.create_render_pipeline(&RenderPipelineDesc {
            layout: &ppl,
            vertex: ShaderStage::new(&pm.vs_particle, "vs_particle"),
            fragment: Some(ShaderStage::new(&pm.fs_particle, "fs_particle")),
            buffers: &[],
            topology: Topology::Triangles,
            cull: Cull::None,
            front_cw: false,
            targets: &[ColorTarget { format: f16, blend: Some(Blend::PREMULTIPLIED), write_mask: 0xF }],
            depth: Some(DepthState { format: Format::Depth32Float, write: false, compare: Compare::Greater }),
        })?;
        let opl = dev.create_pipeline_layout(&PipelineLayoutDesc { groups: &[&r.post.outline_layout], push_constants: 0 })?;
        let outline = dev.create_render_pipeline(&RenderPipelineDesc {
            layout: &opl,
            vertex: ShaderStage::new(&pm.vs_full, "vs_full"),
            fragment: Some(ShaderStage::new(&pm.fs_outline, "fs_outline")),
            buffers: &[],
            topology: Topology::Triangles,
            cull: Cull::None,
            front_cw: false,
            targets: &[ColorTarget { format: f16, blend: Some(Blend::PREMULTIPLIED), write_mask: 0xF }],
            depth: None,
        })?;
        let sampler = dev.create_sampler(&SamplerDesc { mip: Filter::Nearest, ..SamplerDesc::LINEAR })?;
        let ubo = dev.create_buffer(&BufferDesc { size: HDR_BYTES, usage: BufferUsage::UNIFORM, memory: MemoryKind::Device })?;
        Ok(Post { layout_ao, layout_img, layout_cs, frag1, cs1, ao, ao_blur, compose, down0, down, up, last, histogram, exposure, particles, outline, sampler, ubo })
    }
}

/// the most levels of the bloom's chain
const LEVELS_MAX: usize = 7;

fn target(dev: &Device, w: u32, h: u32, format: Format) -> Result<Texture> {
    dev.create_texture(&TextureDesc::d2(w, h, format, TextureUsage::COLOR_TARGET | TextureUsage::SAMPLED))
}

fn buf(binding: u32, buffer: &Buffer) -> BindEntry<'_> {
    BindEntry { binding, resource: Resource::Buffer { buffer, offset: 0, size: 0 } }
}

fn tex(binding: u32, t: &Texture) -> BindEntry<'_> {
    BindEntry { binding, resource: Resource::Texture(t.view()) }
}

/// the occlusion's images at one resolution and the groups of its three passes
pub(crate) struct AoSet {
    pub raw: Texture,
    pub blur: Texture,
    pub g_ao: BindGroup,
    pub g_blur: BindGroup,
    pub g_compose: BindGroup,
}

/// the bloom's chain: levels 1 ..= LEVELS_MAX going down, 1 ..= LEVELS_MAX - 1 going up; groups: level 1 from the scene's
/// image, level k from k - 1, per number of levels n the way up (U k from L k and U k + 1, or L n), the last pass with it
pub(crate) struct BloomSet {
    pub l: Vec<Texture>,
    pub u: Vec<Texture>,
    pub g_down0: BindGroup,
    pub g_down: Vec<BindGroup>,
    g_up: [OnceCell<Vec<BindGroup>>; LEVELS_MAX + 1],
    pub g_last: BindGroup,
}

/// a link of the chain: the depth attachment's view (it keeps it alive), what lies at its size, when it was last used
pub(crate) struct Node {
    depth: TextureView,
    comp: OnceCell<Texture>,
    split: OnceCell<(Texture, Texture)>,
    ao: [OnceCell<AoSet>; 2],
    bloom: OnceCell<BloomSet>,
    /// the last pass without bloom, the histogram's group
    g_last: OnceCell<BindGroup>,
    g_cs: OnceCell<BindGroup>,
    /// (GAME2 wave 5) the histories and the motion (temporal.rs)
    temporal: OnceCell<crate::temporal::Set>,
    /// (engine wave 1) the depth buffer for the air's passes
    air: OnceCell<BindGroup>,
    /// (GAME2, the river) the copy of the picture the water reads
    water: OnceCell<crate::water::Set>,
    used: Cell<u64>,
    next: OnceCell<Box<Node>>,
}

impl Node {
    fn size(&self) -> (u32, u32) {
        self.depth.size()
    }

    fn comp(&self, dev: &Device) -> Result<&Texture> {
        if let Some(t) = self.comp.get() {
            return Ok(t);
        }
        let (w, h) = self.size();
        let _ = self.comp.set(target(dev, w, h, Format::Rgba16Float)?);
        self.comp.get().ok_or(GpuError::Invalid("hdr: no image"))
    }

    fn split(&self, dev: &Device) -> Result<&(Texture, Texture)> {
        if let Some(t) = self.split.get() {
            return Ok(t);
        }
        let (w, h) = self.size();
        let _ = self.split.set((target(dev, w, h, Format::Rgba16Float)?, target(dev, w, h, Format::Rgba16Float)?));
        self.split.get().ok_or(GpuError::Invalid("hdr: no images"))
    }

    fn ao(&self, dev: &Device, p: &Post, half: bool) -> Result<&AoSet> {
        let cell = &self.ao[half as usize];
        if let Some(a) = cell.get() {
            return Ok(a);
        }
        let (w, h) = self.size();
        let (aw, ah) = if half { (w.div_ceil(2), h.div_ceil(2)) } else { (w, h) };
        let raw = target(dev, aw, ah, Format::R8Unorm)?;
        let blur = target(dev, aw, ah, Format::R8Unorm)?;
        let (d, a) = self.split(dev)?;
        let comp = self.comp(dev)?;
        let _ = comp;
        let depth = BindEntry { binding: 1, resource: Resource::Texture(&self.depth) };
        let group = |ao: &Texture| dev.create_bind_group(&BindGroupDesc { layout: &p.layout_ao, entries: &[buf(0, &p.ubo), depth, tex(2, d), tex(3, a), tex(4, ao)] });
        // (each pass binds an image other than its target)
        let (g_ao, g_blur, g_compose) = (group(&blur)?, group(&raw)?, group(&blur)?);
        let _ = cell.set(AoSet { raw, blur, g_ao, g_blur, g_compose });
        cell.get().ok_or(GpuError::Invalid("hdr: no occlusion"))
    }

    fn bloom(&self, dev: &Device, p: &Post) -> Result<&BloomSet> {
        if let Some(b) = self.bloom.get() {
            return Ok(b);
        }
        let comp = self.comp(dev)?;
        let (mut w, mut h) = self.size();
        let mut l = Vec::with_capacity(LEVELS_MAX);
        let mut u = Vec::with_capacity(LEVELS_MAX - 1);
        for k in 0..LEVELS_MAX {
            w = w.div_ceil(2);
            h = h.div_ceil(2);
            l.push(target(dev, w, h, Format::Rgba16Float)?);
            if k + 1 < LEVELS_MAX {
                u.push(target(dev, w, h, Format::Rgba16Float)?);
            }
        }
        let smp = BindEntry { binding: 5, resource: Resource::Sampler(&p.sampler) };
        let group = |a: &Texture, b: &Texture| dev.create_bind_group(&BindGroupDesc { layout: &p.layout_img, entries: &[buf(0, &p.ubo), smp, tex(6, a), tex(7, b)] });
        let g_down0 = group(comp, comp)?;
        let mut g_down = Vec::with_capacity(LEVELS_MAX - 1);
        for k in 1..LEVELS_MAX {
            g_down.push(group(&l[k - 1], &l[k - 1])?);
        }
        let g_last = group(comp, &u[0])?;
        let _ = self.bloom.set(BloomSet { l, u, g_down0, g_down, g_up: Default::default(), g_last });
        self.bloom.get().ok_or(GpuError::Invalid("hdr: no bloom"))
    }

    fn last_plain(&self, dev: &Device, p: &Post) -> Result<&BindGroup> {
        if let Some(g) = self.g_last.get() {
            return Ok(g);
        }
        let comp = self.comp(dev)?;
        let smp = BindEntry { binding: 5, resource: Resource::Sampler(&p.sampler) };
        let _ = self.g_last.set(dev.create_bind_group(&BindGroupDesc { layout: &p.layout_img, entries: &[buf(0, &p.ubo), smp, tex(6, comp), tex(7, comp)] })?);
        self.g_last.get().ok_or(GpuError::Invalid("hdr: no group"))
    }

    fn cs(&self, dev: &Device, p: &Post) -> Result<&BindGroup> {
        if let Some(g) = self.g_cs.get() {
            return Ok(g);
        }
        let comp = self.comp(dev)?;
        let _ = self.g_cs.set(dev.create_bind_group(&BindGroupDesc { layout: &p.layout_cs, entries: &[buf(0, &p.ubo), tex(6, comp)] })?);
        self.g_cs.get().ok_or(GpuError::Invalid("hdr: no group"))
    }
}

impl Node {
    /// (GAME2 wave 5) the images of the anti-aliasing over time
    fn temporal(&self, dev: &Device, p: &crate::temporal::Post) -> Result<&crate::temporal::Set> {
        if let Some(t) = self.temporal.get() {
            return Ok(t);
        }
        let comp = self.comp(dev)?;
        let _ = self.temporal.set(crate::temporal::Set::new(dev, p, comp, &self.depth)?);
        self.temporal.get().ok_or(GpuError::Invalid("hdr: no history"))
    }
}

impl BloomSet {
    /// the way up with n levels: [U n-1 from L n-1 and L n, ..., U 1 from L 1 and U 2]
    fn up(&self, dev: &Device, p: &Post, n: usize) -> Result<&[BindGroup]> {
        let cell = &self.g_up[n];
        if let Some(v) = cell.get() {
            return Ok(v);
        }
        let smp = BindEntry { binding: 5, resource: Resource::Sampler(&p.sampler) };
        let mut v = Vec::with_capacity(n - 1);
        for k in (1..n).rev() {
            // (levels counted from 1: L k is l[k - 1], U k is u[k - 1])
            let coarser = if k + 1 == n { &self.l[n - 1] } else { &self.u[k] };
            v.push(dev.create_bind_group(&BindGroupDesc { layout: &p.layout_img, entries: &[buf(0, &p.ubo), smp, tex(6, &self.l[k - 1]), tex(7, coarser)] })?);
        }
        let _ = cell.set(v);
        cell.get().map(|v| &v[..]).ok_or(GpuError::Invalid("hdr: no groups"))
    }
}

/// the node of a depth attachment: found in the chain, or made and put at its end
pub(crate) fn find<'a>(head: &'a OnceCell<Box<Node>>, depth: &TextureView, now: u64) -> &'a Node {
    let mut at = head;
    loop {
        match at.get() {
            Some(n) if n.depth.same(depth) => {
                n.used.set(now);
                return n;
            }
            Some(n) => at = &n.next,
            None => {
                let _ = at.set(Box::new(Node { depth: depth.clone(), comp: OnceCell::new(), split: OnceCell::new(), ao: Default::default(), bloom: OnceCell::new(),
                                               g_last: OnceCell::new(), g_cs: OnceCell::new(), temporal: OnceCell::new(), air: OnceCell::new(), water: OnceCell::new(), used: Cell::new(now), next: OnceCell::new() }));
                if let Some(n) = at.get() {
                    return n;
                }
            }
        }
    }
}

/// keep the nodes used at or after `since` (the others go when the GPU is done with them)
pub(crate) fn prune(head: &mut OnceCell<Box<Node>>, since: u64) {
    let mut keep = Vec::new();
    let mut cur = head.take();
    while let Some(mut n) = cur {
        cur = n.next.take();
        if n.used.get() >= since {
            keep.push(n);
        }
    }
    let mut next = OnceCell::new();
    while let Some(mut n) = keep.pop() {
        n.next = next;
        next = OnceCell::new();
        let _ = next.set(n);
    }
    *head = next;
}

/// what record has settled before the scene's passes (its locals)
pub(crate) struct Ctx<'a> {
    pub color: ColorAttachment<'a>,
    /// the clear colour as the caller gave it (linear light: the background's radiance in the scene's image)
    pub clear: [f32; 4],
    pub depth: DepthAttachment<'a>,
    pub pyramid: Option<&'a crate::hiz::Pyramid>,
    pub outline: Option<&'a BindGroup>,
    pub image: Option<&'a crate::post::Image>,
    pub vm: Option<&'a ViewLists>,
    pub parts: Option<&'a Particles>,
    /// (engine wave 1) the frame's smoke
    pub smoke: Option<crate::smoke::Now<'a>>,
    pub ts: Option<&'a Timestamps>,
    pub base: u32,
    pub now: u64,
    /// (L1) the finer marks of Scene::set_pass_detail
    pub marks: crate::detail::Marks<'a>,
}

impl Renderer {
    /// (L2) a view's impostors into the running pass with look.wgsl's pipelines of variant v: their coverage into the depth buffer, then
    /// their light where they are the nearest (look.rs Pipes::impostor_cover); the one pass of before when those are not there
    fn look_impostors<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene, v: Variant, lists: &'a ViewLists) {
        let Some(p) = self.look.pipes(v) else { return };
        match (&p.impostor_cover, &p.impostor_lit, &p.impostor) {
            (Some(cover), Some(lit), _) => {
                self.draw_impostors(e, s, lists, cover, true);
                self.draw_impostors(e, s, lists, lit, true);
            }
            (_, _, Some(one)) => self.draw_impostors(e, s, lists, one, true),
            _ => {}
        }
    }

    /// (GAME2 wave 2b) a scene in linear light from its first pass on (record has culled it and drawn the shadows): its passes
    /// into the scene's image(s), the occlusion and the composition (Split), the HDR passes, FXAA (module comment)
    pub(crate) fn record_hdr<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene, v: Variant, c: Ctx<'a>) -> Result<()> {
        let dev = &self.dev;
        let Some(p) = self.look.post.as_deref() else { return Err(GpuError::Invalid("record: no HDR pipelines (Scene::prepare comes first)")) };
        let (Some(fg), Some(cg), Some(expo)) = (&s.look.frag_group, &s.look.cs_group, &s.look.expo) else { return Err(GpuError::Invalid("record: Scene::prepare comes first")) };
        let split = v == Variant::Split;
        if split && !c.depth.view.usage().contains(TextureUsage::SAMPLED) {
            return Err(GpuError::Invalid("record: ambient occlusion needs a depth attachment with TextureUsage::SAMPLED"));
        }
        let node = find(&self.look.nodes, c.depth.view, c.now);
        let comp = node.comp(dev)?;
        let ao = match &s.look.ao {
            Some(a) if split => Some(node.ao(dev, p, a.half)?),
            _ => None,
        };
        let bloom = match &s.look.bloom {
            Some(b) => Some((node.bloom(dev, p)?, b.levels as usize)),
            None => None,
        };
        let last_group = match bloom {
            Some((b, _)) => &b.g_last,
            None => node.last_plain(dev, p)?,
        };
        let cs_group = node.cs(dev, p)?;
        // (GAME2 wave 5) the anti-aliasing over time reads the depth buffer after the scene's passes
        let temporal = match (s.temporal.on, self.look.temporal.as_deref()) {
            (true, Some(tp)) => {
                if !c.depth.view.usage().contains(TextureUsage::SAMPLED) {
                    return Err(GpuError::Invalid("record: Antialias::Temporal needs a depth attachment with TextureUsage::SAMPLED"));
                }
                if s.temporal.size != c.depth.view.size() {
                    return Err(GpuError::Invalid("record: Antialias::Temporal: the target is not as large as Renderer::set_size says"));
                }
                Some(node.temporal(dev, tp)?)
            }
            (true, None) => return Err(GpuError::Invalid("record: no temporal pipelines (Scene::prepare comes first)")),
            _ => None,
        };
        // (engine wave 1) the air: its pass reads the depth buffer after the opaque passes
        let air = match (s.look.air.as_deref(), self.look.air.as_deref()) {
            (Some(a), Some(ap)) => {
                if !c.depth.view.usage().contains(TextureUsage::SAMPLED) {
                    return Err(GpuError::Invalid("record: Scene::set_air needs a depth attachment with TextureUsage::SAMPLED"));
                }
                if node.air.get().is_none() {
                    let _ = node.air.set(self.air_depth(c.depth.view)?);
                }
                match (node.air.get(), a.pass()) {
                    (Some(d), Some(g)) => Some((ap, d, g)),
                    _ => return Err(GpuError::Invalid("record: Scene::prepare comes first")),
                }
            }
            (Some(_), None) => return Err(GpuError::Invalid("record: Scene::prepare comes first")),
            _ => None,
        };
        let up_groups = match bloom {
            Some((b, n)) => Some(b.up(dev, p, n)?),
            None => None,
        };
        // the exposure's state: zeroed by the first frame (before the histogram adds to it)
        if s.look.expo_fresh {
            e.fill_buffer(expo, 0, EXPO_BYTES, 0);
            e.barrier(Access::COPY_WRITE, Access::COMPUTE_READ | Access::COMPUTE_WRITE | Access::GRAPHICS_READ);
        }
        let ts = c.ts;
        let base = c.base;
        let depth = c.depth;
        let mut mk = c.marks;
        let pyramid = c.pyramid;
        let outline = c.outline.is_some();
        // (passes over the opaque image before the blended instances: those then have a pass of their own)
        let over = outline || air.is_some();
        if let Some((_, d, _)) = air {
            self.air_sky(e, s, d);
        }
        mk.at(e, M_SKY);
        let full = |view: &'a TextureView, clear: [f32; 4], first: bool, last: bool, after_last: Layout| ColorAttachment {
            view,
            load: if first { Load::Clear } else { Load::Keep },
            clear,
            store: true,
            before: if first { Layout::Undefined } else { Layout::ColorTarget },
            after: if last { after_last } else { Layout::ColorTarget },
        };
        // the passes with the depth buffer: phase 1, phase 2, with the outline or the light apart one for the blended instances
        // and particles; between them the depth buffer stays Layout::Sampled
        // (GAME2 wave 5: with the anti-aliasing over time one more at the end, empty: the depth buffer as the caller wants it; engine wave 1:
        // with smoke too; after the instances' passes one for the plants)
        let plants = s.plants_on();
        let after = temporal.is_some() || c.smoke.is_some();
        // (the region) where plants close over the ground (fields, heath) they are drawn before its light: phase 1 gets the terrain's depth alone, a hair
        // farther off than it is (for the pyramid and what stands behind a hill), its light comes in a pass after the plants, only where one sees it
        let late = plants && s.plants_close() && s.terrain.as_ref().is_some_and(|t| t.grounded() && t.holes.is_empty());
        let n_depth = 1 + pyramid.is_some() as usize + plants as usize + 2 * late as usize + (over || split || plants) as usize + after as usize;
        let dat = |k: usize| {
            let (first, last) = (k == 0, k + 1 == n_depth);
            DepthAttachment { load: if first { depth.load } else { Load::Keep }, before: if first { depth.before } else { Layout::Sampled },
                              store: if last { depth.store } else { true }, after: if last { depth.after } else { Layout::Sampled }, ..depth }
        };
        let n_ops = 1 + pyramid.is_some() as usize + plants as usize + late as usize;
        // the scene's colour passes: split: the two images in phase 1 and 2; else the scene's image in phase 1, 2, the air, the
        // outline and the blended instances' pass after them
        let n_comp = if split { 0 } else { n_ops + air.is_some() as usize + outline as usize + (over || plants) as usize };
        let pair = split.then(|| node.split.get()).flatten();
        let ops = |k: usize| -> ([ColorAttachment<'a>; 2], usize) {
            let (first, last) = (k == 0, k + 1 == n_ops);
            match pair {
                Some((d, a)) => ([full(d.view(), c.clear, first, last, Layout::Sampled), full(a.view(), [0.0; 4], first, last, Layout::Sampled)], 2),
                None => {
                    let one = full(comp.view(), c.clear, first, k + 1 == n_comp, Layout::Sampled);
                    ([one, one], 1)
                }
            }
        };
        let blend_here = !split && !over && !plants;
        let (att, n) = ops(0);
        e.begin_render(&RenderPassDesc { color: &att[..n], depth: Some(dat(0)) });
        self.draw_lists(e, s, &s.view, false);
        mk.at(e, M_P1_LISTS);
        // (GAME2 wave 4b) impostors with look.wgsl's pipeline of this variant; (L2) their coverage first, then their light
        self.look_impostors(e, s, v, &s.view);
        mk.at(e, M_P1_IMPOSTORS);
        if let Some(t) = s.terrain.as_ref().filter(|_| !late) {
            t.draw(e, self, 0, false);
        }
        mk.at(e, M_P1_TERRAIN);
        if let Some(vm) = c.vm {
            self.draw_lists(e, s, vm, true);
        }
        if pyramid.is_none() && blend_here {
            self.draw_blend(e, s);
            self.draw_particles(e, s, c.parts);
        }
        e.end_render();
        if let Some(t) = s.terrain.as_ref().filter(|_| late) {
            e.begin_render(&RenderPassDesc { color: &[], depth: Some(dat(1)) });
            e.set_viewport(0.0, 0.0, comp.width() as f32, comp.height() as f32, 0.0, 1.0 - 1e-5);
            t.draw_first(e, self);
            e.end_render();
        }
        if let Some(ts) = ts {
            e.timestamp(ts, base + 11);
        }
        mk.at(e, M_P1_REST);
        let f = &s.frames[s.slot];
        let lists = s.lists.len() as u64;
        if let Some(py) = pyramid {
            py.record(e, &self.hiz_maker);
            if let Some(ts) = ts {
                e.timestamp(ts, base + 12);
            }
            mk.at(e, M_PYRAMID);
            // phase 2 (as record): every instance in the view against the pyramid, the blended instances sorted
            let n_slots = s.slots.len() as u32;
            self.cull(e, s, &s.late, &self.cull_late, &[n_slots, 0, py.w, py.h, py.levels], Some(&py.read));
            if s.blend_on {
                self.sort(e, s);
            }
            if let Some(ts) = ts {
                e.timestamp(ts, base + 13);
            }
            mk.at(e, M_CULL_LATE);
            e.barrier(Access::COMPUTE_WRITE, Access::INDIRECT | Access::GRAPHICS_READ | Access::COPY_READ);
            if let (true, Some(rb)) = (s.stats_on, &f.readback) {
                e.copy_buffer(&s.late.draws, 0, rb, (rb.size() - BLEND_HEAD) / 2, lists * DRAW_BYTES);
                if s.blend_on {
                    e.copy_buffer(&s.blend.buf, 0, rb, rb.size() - BLEND_HEAD, BLEND_HEAD);
                }
            }
            let (att, n) = ops(1);
            e.begin_render(&RenderPassDesc { color: &att[..n], depth: Some(dat(1 + late as usize)) });
            self.draw_lists(e, s, &s.late, false);
            mk.at(e, M_P2_LISTS);
            self.look_impostors(e, s, v, &s.late);
            if blend_here {
                self.draw_blend(e, s);
                self.draw_particles(e, s, c.parts);
            }
            e.end_render();
        } else if let Some(ts) = ts {
            e.timestamp(ts, base + 12);
            e.timestamp(ts, base + 13);
        }
        mk.at(e, M_P2_REST);
        // (GAME2 engine wave 1) the plants: placed against this frame's pyramid, drawn into the same images, their motion into the
        // anti-aliasing's
        self.plant_stamp(e, ts, base, 0);
        if plants {
            self.plant_place_now(e, s, pyramid);
            self.plant_stamp(e, ts, base, 1);
            mk.at(e, M_PLANTS_PLACE);
            let k = 1 + pyramid.is_some() as usize;
            let (att, n) = ops(k);
            let moved = temporal.map(|t| t.motion_target());
            let m = moved.unwrap_or(att[0]);
            let all = if n == 2 { [att[0], att[1], m] } else { [att[0], m, m] };
            e.begin_render(&RenderPassDesc { color: &all[..n + moved.is_some() as usize], depth: Some(dat(k + late as usize)) });
            self.draw_plants(e, s, v, moved.is_some());
            e.end_render();
            if let Some(t) = s.terrain.as_ref().filter(|_| late) {
                let (att, n) = ops(k + 1);
                e.begin_render(&RenderPassDesc { color: &att[..n], depth: Some(dat(k + 2)) });
                t.draw(e, self, 0, false);
                e.end_render();
            }
        } else {
            self.plant_stamp(e, ts, base, 1);
        }
        self.plant_stamp(e, ts, base, 2);
        mk.at(e, M_PLANTS_DRAW);
        // (GAME2, the region) the image of clouds with a body, for the composition
        if let (Some((ap, d, _)), Some(a)) = (air, s.look.air.as_deref()) {
            a.body_record(self, e, ap, d);
        }
        // (Split) the occlusion, its blur, the composition into the scene's image
        if let Some(a) = ao {
            let pass = |e: &mut CommandEncoder<'a>, t: &'a Texture, pipe: &'a RenderPipeline, g: &'a BindGroup, more: Option<&'a BindGroup>, after: Layout| {
                e.begin_render(&RenderPassDesc { color: &[ColorAttachment { view: t.view(), load: Load::Discard, clear: [0.0; 4], store: true, before: Layout::Undefined, after }],
                                                 depth: None });
                e.set_render_pipeline(pipe);
                e.set_bind_group(0, g);
                if let Some(m) = more {
                    e.set_bind_group(1, m);
                }
                e.draw(3, 1, 0, 0);
                e.end_render();
            };
            pass(e, &a.raw, &p.ao, &a.g_ao, None, Layout::Sampled);
            pass(e, &a.blur, &p.ao_blur, &a.g_blur, None, Layout::Sampled);
            mk.at(e, M_AO);
            // (engine wave 1: the composition and the air in one)
            match air {
                Some((ap, _, g)) => pass(e, comp, &ap.compose, &a.g_compose, Some(g), Layout::ColorTarget),
                None => pass(e, comp, &p.compose, &a.g_compose, None, Layout::ColorTarget),
            }
        }
        // (engine wave 1) without the occlusion the air over the scene's image, blended
        if let (Some((ap, d, g)), false) = (air, split) {
            e.begin_render(&RenderPassDesc { color: &[full(comp.view(), c.clear, false, false, Layout::ColorTarget)], depth: None });
            e.set_render_pipeline(&ap.air);
            e.set_bind_group(0, d);
            e.set_bind_group(1, g);
            e.draw(3, 1, 0, 0);
            e.end_render();
        }
        mk.at(e, M_COMPOSE);
        // the outline over the opaque image, then the blended instances and the particles (the depth buffer back for their test)
        let k_after = n_ops + late as usize;
        if let Some(g) = c.outline {
            let k = n_ops + (air.is_some() && !split) as usize;
            let at = if split { ColorAttachment { view: comp.view(), load: Load::Keep, clear: [0.0; 4], store: true, before: Layout::ColorTarget, after: Layout::ColorTarget } }
                     else { full(comp.view(), c.clear, false, k + 1 == n_comp, Layout::Sampled) };
            e.begin_render(&RenderPassDesc { color: &[at], depth: None });
            e.set_render_pipeline(&p.outline);
            e.set_bind_group(0, g);
            e.draw(3, 1, 0, 0);
            e.end_render();
        }
        mk.at(e, M_OUTLINE);
        // (GAME2, the river) the water over everything solid, under what one sees through
        let water = match air {
            Some((_, d, g)) => self.water_now(s, &node.water, comp, d, g)?,
            None => None,
        };
        if let Some(n) = &water {
            self.water_passes(e, n, comp);
        }
        mk.at(e, M_WATER);
        if split || over || plants {
            let at = ColorAttachment { view: comp.view(), load: Load::Keep, clear: [0.0; 4], store: true, before: Layout::ColorTarget, after: Layout::Sampled };
            e.begin_render(&RenderPassDesc { color: &[at], depth: Some(dat(k_after)) });
            self.draw_blend(e, s);
            self.draw_particles(e, s, c.parts);
            e.end_render();
        }
        mk.at(e, M_BLEND);
        // (engine wave 1) the smoke over the finished image, before the anti-aliasing over time: where something stands before it the edge
        // settles like every other; its motion goes along
        let over = || ColorAttachment { view: comp.view(), load: Load::Keep, clear: [0.0; 4], store: true, before: Layout::Sampled, after: Layout::Sampled };
        if let Some(n) = &c.smoke {
            self.smoke_layer(e, n);
            e.begin_render(&RenderPassDesc { color: &[over()], depth: None });
            self.smoke_over(e, n, true);
            e.end_render();
        }
        mk.at(e, M_SMOKE);
        // (GAME2 wave 5) the anti-aliasing over time: the scene's image replaced by its mean with the frames before
        if let Some(set) = temporal {
            let clouds = match (air, s.look.air.as_deref()) {
                (Some((ap, d, _)), Some(a)) => Some((a, ap, d)),
                _ => None,
            };
            self.temporal_passes(e, s, set, comp, fg, (c.smoke.as_ref(), water.as_ref(), clouds), plants)?;
        }
        mk.at(e, M_TEMPORAL);
        // (engine wave 1) sparks after it: they cross the picture in a few frames, the mean over time would swallow them
        if let Some(n) = c.smoke.as_ref().filter(|n| n.streaks()) {
            e.begin_render(&RenderPassDesc { color: &[over()], depth: None });
            self.smoke_sparks(e, n, true);
            e.end_render();
        }
        if after {
            e.begin_render(&RenderPassDesc { color: &[], depth: Some(dat(n_depth - 1)) });
            e.end_render();
        }
        mk.at(e, M_SPARKS);
        // the automatic exposure: the histogram of the scene's image, then the exposure (before the passes that read it)
        if s.look.auto.is_some() {
            let (w, h) = node.size();
            e.set_compute_pipeline(&p.histogram);
            e.set_bind_group(0, cs_group);
            e.set_bind_group(1, cg);
            e.dispatch(w.div_ceil(2).div_ceil(16), h.div_ceil(2).div_ceil(16), 1);
            e.barrier(Access::COMPUTE_WRITE, Access::COMPUTE_READ | Access::COMPUTE_WRITE);
            e.set_compute_pipeline(&p.exposure);
            e.set_bind_group(0, cs_group);
            e.set_bind_group(1, cg);
            e.dispatch(1, 1, 1);
            e.barrier(Access::COMPUTE_WRITE, Access::GRAPHICS_READ);
        }
        mk.at(e, M_EXPOSURE);
        // the bloom: down from the scene's image, back up
        if let (Some((b, n)), Some(ups)) = (bloom, up_groups) {
            let mut pass = |t: &'a Texture, pipe: &'a RenderPipeline, g: &'a BindGroup, with_frag: bool| {
                e.begin_render(&RenderPassDesc { color: &[ColorAttachment { view: t.view(), load: Load::Discard, clear: [0.0; 4], store: true, before: Layout::Undefined,
                                                                            after: Layout::Sampled }], depth: None });
                e.set_render_pipeline(pipe);
                e.set_bind_group(0, g);
                if with_frag {
                    e.set_bind_group(1, fg);
                }
                e.draw(3, 1, 0, 0);
                e.end_render();
            };
            pass(&b.l[0], &p.down0, &b.g_down0, true);
            for k in 1..n {
                pass(&b.l[k], &p.down, &b.g_down[k - 1], false);
            }
            for (i, k) in (1..n).rev().enumerate() {
                pass(&b.u[k - 1], &p.up, &ups[i], false);
            }
        }
        mk.at(e, M_BLOOM);
        // the last pass: exposure, bloom, tone mapper, grading, sRGB; into FXAA's image or the target (every pixel)
        let out = match c.image {
            Some(im) => ColorAttachment { view: im.tex.view(), load: Load::Discard, clear: c.clear, store: true, before: Layout::Undefined, after: Layout::Sampled },
            None => ColorAttachment { load: Load::Discard, ..c.color },
        };
        e.begin_render(&RenderPassDesc { color: &[out], depth: None });
        // (engine wave 1: a sky's slow gradients without bands)
        e.set_render_pipeline(air.map_or(&p.last, |(ap, _, _)| &ap.last));
        e.set_bind_group(0, last_group);
        e.set_bind_group(1, fg);
        e.draw(3, 1, 0, 0);
        e.end_render();
        if let Some(im) = c.image {
            e.begin_render(&RenderPassDesc { color: &[ColorAttachment { load: Load::Discard, ..c.color }], depth: None });
            e.set_render_pipeline(&self.post.fxaa);
            e.set_bind_group(0, &im.group);
            e.draw(3, 1, 0, 0);
            e.end_render();
        }
        if let Some(ts) = ts {
            e.timestamp(ts, base + 14);
        }
        mk.at(e, M_LAST);
        mk.end(e);
        if s.stats_on {
            e.barrier(Access::COPY_WRITE, Access::HOST_READ);
        }
        Ok(())
    }
}

// upscale -- the setting "Auflösung": the scene drawn into a smaller image of its own and that image over the whole
// target, bilinear (upscale.wgsl), for GPUs that cannot fill the window in time.  render3d draws into any colour target of
// its format: nothing of it changes
//
//   Upscale::new(dev)        the pipeline (for ui::GPU_VIEW_FORMAT)
//   image(dev, w, h)         the image of this size (kept until the size changes)
//   target()                 what render3d draws into; draw(e, to) puts it over the target

use gpu::{Binding, BindingKind, BindGroup, BindGroupDesc, BindGroupLayout, BindEntry, ColorAttachment, ColorTarget, CommandEncoder, Cull, Device, Layout, Load, PipelineLayoutDesc,
          RenderPassDesc, RenderPipeline, RenderPipelineDesc, Resource, Sampler, SamplerDesc, ShaderModule, ShaderStage, Stages, Texture, TextureDesc, TextureUsage, Topology};

#[cfg(not(target_arch = "wasm32"))]
mod spv {
    include!("upscale_spv.rs");
}

/// the smaller image and the pass that shows it (see the module header)
pub struct Upscale {
    layout: BindGroupLayout,
    pipeline: RenderPipeline,
    sampler: Sampler,
    image: Option<(Texture, BindGroup)>,
}

#[cfg(not(target_arch = "wasm32"))]
fn modules(dev: &Device) -> gpu::Result<(ShaderModule, ShaderModule)> {
    Ok((ShaderModule::from_spirv(dev, spv::VS_UP)?, ShaderModule::from_spirv(dev, spv::FS_UP)?))
}

#[cfg(target_arch = "wasm32")]
fn modules(dev: &Device) -> gpu::Result<(ShaderModule, ShaderModule)> {
    let m = ShaderModule::from_wgsl(dev, include_str!("upscale.wgsl"))?;
    Ok((m.clone(), m))
}

impl Upscale {
    pub fn new(dev: &Device) -> gpu::Result<Upscale> {
        let fs = Stages::FRAGMENT;
        let layout = dev.create_bind_group_layout(&[Binding { binding: 0, kind: BindingKind::Texture, stages: fs }, Binding { binding: 1, kind: BindingKind::Sampler, stages: fs }])?;
        let pl = dev.create_pipeline_layout(&PipelineLayoutDesc { groups: &[&layout], push_constants: 0 })?;
        let (vs, frag) = modules(dev)?;
        let pipeline = dev.create_render_pipeline(&RenderPipelineDesc {
            layout: &pl,
            vertex: ShaderStage::new(&vs, "vs_up"),
            fragment: Some(ShaderStage::new(&frag, "fs_up")),
            buffers: &[],
            topology: Topology::Triangles,
            cull: Cull::None,
            front_cw: false,
            targets: &[ColorTarget { format: ui::GPU_VIEW_FORMAT, blend: None, write_mask: 0xF }],
            depth: None,
        })?;
        Ok(Upscale { layout, pipeline, sampler: dev.create_sampler(&SamplerDesc::LINEAR)?, image: None })
    }

    /// the image of w x h from now on
    pub fn image(&mut self, dev: &Device, w: u32, h: u32) -> gpu::Result<()> {
        if self.image.as_ref().is_some_and(|(t, _)| (t.width(), t.height()) == (w, h)) {
            return Ok(());
        }
        let tex = dev.create_texture(&TextureDesc::d2(w, h, ui::GPU_VIEW_FORMAT, TextureUsage::COLOR_TARGET | TextureUsage::SAMPLED))?;
        let group = dev.create_bind_group(&BindGroupDesc {
            layout: &self.layout,
            entries: &[BindEntry { binding: 0, resource: Resource::Texture(tex.view()) }, BindEntry { binding: 1, resource: Resource::Sampler(&self.sampler) }],
        })?;
        self.image = Some((tex, group));
        Ok(())
    }

    /// what the scene is drawn into (its old contents are nobody's: cleared)
    pub fn target(&self) -> Option<ColorAttachment<'_>> {
        self.image.as_ref().map(|(t, _)| ColorAttachment { view: t.view(), load: Load::Clear, clear: [0.0; 4], store: true, before: Layout::Undefined, after: Layout::Sampled })
    }

    /// the image over all of `to`
    pub fn draw<'a>(&'a self, e: &mut CommandEncoder<'a>, to: ColorAttachment<'a>) {
        let Some((_, group)) = &self.image else { return };
        e.begin_render(&RenderPassDesc { color: &[ColorAttachment { load: Load::Discard, ..to }], depth: None });
        e.set_render_pipeline(&self.pipeline);
        e.set_bind_group(0, group);
        e.draw(3, 1, 0, 0);
        e.end_render();
    }
}

// smoke_sheet -- (engine wave 1) the pictures of the puffs (smoke.rs), made on the GPU when the first scene wants them (smoke_sheet.wgsl;
// docs/RENDER3D.md "Rauch, Staub, Feuer"): per kind of Sheet two that differ, each a series of pictures over a puff's life, in three array
// textures (the light from six sides, the opacity, the heat; the motion between two pictures at half the size), a layer per picture,
// with their mip levels.  Nothing of it is a file: a cube of noise, a flow, a small volume per picture, light through it.  The same
// calls give the same bytes on the same GPU; another may round a last bit its own way.

use alloc::vec::Vec;

use gpu::*;

/// (engine wave 1) what a puff's pictures show (Puff::sheet)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Sheet {
    /// dense, in round lumps that roll over each other: the smoke of a fire, of powder, a smoke screen
    Smoke,
    /// thin, in threads and folds: a chimney's smoke, steam, what is left of a cloud
    Wisp,
    /// soft and low in contrast: dust, earth
    Dust,
    /// tongues of flame, upright
    Fire,
    /// a ball of fire in lumps of soot: hot inside and in the folds
    Blast,
    /// drops of water
    Spray,
}

impl Sheet {
    pub const ALL: [Sheet; 6] = [Sheet::Smoke, Sheet::Wisp, Sheet::Dust, Sheet::Fire, Sheet::Blast, Sheet::Spray];

    pub(crate) const fn index(self) -> usize {
        self as usize
    }
}

/// sheets of a kind that differ
pub(crate) const VARIANTS: u32 = 2;
/// rows of a level in the buffers are at least this many texels long (256 bytes: what a copy wants)
const ROW: u32 = 64;
/// the noise's cube and the flow's, texels a side; the flow's steps from one picture to the next
const NOISE: u32 = 64;
const FLOW: u32 = 32;
const STEPS: u32 = 3;

/// smoke_sheet.wgsl's entry points in the order of their modules
pub(crate) const ENTRIES: [&str; 6] = ["cs_noise", "cs_flow", "cs_density", "cs_sum", "cs_project", "cs_mip"];

/// the sheets of some kinds
pub(crate) struct Sheets {
    /// a bit per Sheet that is in them
    pub kinds: u32,
    /// texels a side of a picture, pictures of a sheet
    pub tile: u32,
    pub frames: u32,
    /// per Sheet the layer of its first sheet's first picture (the others follow)
    pub first: [u32; Sheet::ALL.len()],
    pub a: Texture,
    pub b: Texture,
    pub m: Texture,
}

/// the levels of a picture down to 4 texels a side: (texels a side, where it begins), and the texels of them all (a multiple of the
/// longest row: the buffer's pictures lie behind one another)
fn levels(tile: u32) -> (Vec<(u32, u32)>, u32) {
    let (mut n, mut at) = (tile, 0);
    let mut v = Vec::new();
    while n >= 4 {
        v.push((n, at));
        at += n * n.max(ROW);
        n /= 2;
    }
    (v, at.next_multiple_of(tile.max(ROW)))
}

/// smoke_sheet.wgsl's Bake
#[derive(Clone, Copy)]
struct Bake {
    kind: u32,
    seed: u32,
    frame: u32,
    frames: u32,
    tile: u32,
    depth: u32,
    level: u32,
    from_at: u32,
    to_at: u32,
}

impl Bake {
    fn words(&self) -> [u32; 10] {
        [self.kind, self.seed, self.frame, self.frames, self.tile, self.depth, self.level, 0, self.from_at, self.to_at]
    }
}

/// the sheets of `kinds` (a bit per Sheet), `frames` pictures of `tile` texels each; the work goes to the GPU here, a submission per sheet
pub(crate) fn bake(dev: &Device, m: &[ShaderModule; 6], kinds: u32, tile: u32, frames: u32) -> Result<Sheets> {
    let depth = tile / 8 * 3;
    let cs = Stages::COMPUTE;
    let b = |binding, kind| Binding { binding, kind, stages: cs };
    let l_noise = dev.create_bind_group_layout(&[b(0, BindingKind::StorageTexture)])?;
    let l_read = dev.create_bind_group_layout(&[b(1, BindingKind::Texture), b(2, BindingKind::Sampler), b(3, BindingKind::Texture), b(4, BindingKind::Sampler)])?;
    let l_flow = dev.create_bind_group_layout(&[b(0, BindingKind::StorageTexture), b(1, BindingKind::StorageTexture)])?;
    let l_vol = dev.create_bind_group_layout(&[b(2, BindingKind::Texture), b(3, BindingKind::StorageBuffer), b(4, BindingKind::StorageBuffer), b(5, BindingKind::StorageBuffer),
                                               b(6, BindingKind::StorageBuffer), b(7, BindingKind::StorageBuffer)])?;
    let pl = |g: &[&BindGroupLayout]| dev.create_pipeline_layout(&PipelineLayoutDesc { groups: g, push_constants: 40 });
    let (p_noise, p_flow, p_vol) = (pl(&[&l_noise])?, pl(&[&l_read, &l_flow])?, pl(&[&l_read, &l_vol])?);
    let pipe = |layout: &PipelineLayout, k: usize| dev.create_compute_pipeline(&ComputePipelineDesc { layout, shader: ShaderStage::new(&m[k], ENTRIES[k]) });
    let (noise_pipe, flow_pipe) = (pipe(&p_noise, 0)?, pipe(&p_flow, 1)?);
    let [density, sum, project, mip] = [pipe(&p_vol, 2)?, pipe(&p_vol, 3)?, pipe(&p_vol, 4)?, pipe(&p_vol, 5)?];
    // ---- the cubes, the volume, a sheet's pictures
    let cube = |n: u32| dev.create_texture(&TextureDesc { width: n, height: n, depth: n, layers: 1, mips: 1, format: Format::Rgba16Float, usage: TextureUsage::STORAGE | TextureUsage::SAMPLED, cube: false });
    let noise = cube(NOISE)?;
    let flow = [cube(FLOW)?, cube(FLOW)?];
    let speed = cube(FLOW)?;
    let buffer = |texels: u64| dev.create_buffer(&BufferDesc { size: texels * 4, usage: BufferUsage::STORAGE, memory: MemoryKind::Device });
    let (volume, sums) = (buffer((tile * tile * depth) as u64)?, buffer((tile * tile * depth) as u64)?);
    let (lev, all) = levels(tile);
    let out = [buffer(all as u64 * frames as u64)?, buffer(all as u64 * frames as u64)?, buffer(all as u64 * frames as u64)?];
    // ---- the textures
    let mut first = [0; Sheet::ALL.len()];
    let mut layers = 0;
    for (k, f) in first.iter_mut().enumerate() {
        if kinds & 1 << k != 0 {
            *f = layers;
            layers += VARIANTS * frames;
        }
    }
    let array = |n: u32, mips: u32| dev.create_texture(&TextureDesc { width: n, height: n, depth: 1, layers: layers.max(1), mips, format: Format::Rgba8Unorm,
                                                                     usage: TextureUsage::SAMPLED | TextureUsage::COPY_DST | TextureUsage::COPY_SRC, cube: false });
    let mips = lev.len() as u32;
    let sheets = Sheets { kinds, tile, frames, first, a: array(tile, mips)?, b: array(tile, mips)?, m: array(tile / 2, mips - 1)? };
    // ---- the groups
    let repeat = dev.create_sampler(&SamplerDesc { mip: Filter::Nearest, address: [AddressMode::Repeat; 3], ..SamplerDesc::LINEAR })?;
    let clamp = dev.create_sampler(&SamplerDesc { mip: Filter::Nearest, ..SamplerDesc::LINEAR })?;
    fn tex(binding: u32, t: &Texture) -> BindEntry<'_> {
        BindEntry { binding, resource: Resource::Texture(t.view()) }
    }
    fn stex(binding: u32, t: &Texture) -> BindEntry<'_> {
        BindEntry { binding, resource: Resource::StorageTexture(t.view()) }
    }
    fn buf(binding: u32, buffer: &Buffer) -> BindEntry<'_> {
        BindEntry { binding, resource: Resource::Buffer { buffer, offset: 0, size: 0 } }
    }
    fn smp(binding: u32, s: &Sampler) -> BindEntry<'_> {
        BindEntry { binding, resource: Resource::Sampler(s) }
    }
    let g_noise = dev.create_bind_group(&BindGroupDesc { layout: &l_noise, entries: &[stex(0, &noise)] })?;
    // (group k reads the flow k, writes the other)
    let read = |k: usize| dev.create_bind_group(&BindGroupDesc { layout: &l_read, entries: &[tex(1, &noise), smp(2, &repeat), tex(3, &flow[k]), smp(4, &clamp)] });
    let write = |k: usize| dev.create_bind_group(&BindGroupDesc { layout: &l_flow, entries: &[stex(0, &flow[1 - k]), stex(1, &speed)] });
    let (g_read, g_write) = ([read(0)?, read(1)?], [write(0)?, write(1)?]);
    let g_vol = dev.create_bind_group(&BindGroupDesc { layout: &l_vol, entries: &[tex(2, &speed), buf(3, &volume), buf(4, &sums), buf(5, &out[0]), buf(6, &out[1]), buf(7, &out[2])] })?;
    let wait = |e: &mut CommandEncoder| e.barrier(Access::COMPUTE_WRITE, Access::COMPUTE_READ | Access::COMPUTE_WRITE);
    let mut begun = false;
    for (k, f0) in first.iter().enumerate() {
        if kinds & 1 << k == 0 {
            continue;
        }
        for v in 0..VARIANTS {
            let mut e = dev.encoder()?;
            if !begun {
                begun = true;
                e.texture_barrier(&noise, Layout::Undefined, Layout::General);
                e.set_compute_pipeline(&noise_pipe);
                e.set_bind_group(0, &g_noise);
                e.push_constants(0, &Bake { kind: 0, seed: 0, frame: 0, frames, tile: NOISE, depth: 0, level: 0, from_at: 0, to_at: 0 }.words());
                e.dispatch(NOISE / 4, NOISE / 4, NOISE / 4);
                e.texture_barrier(&noise, Layout::General, Layout::Sampled);
            }
            // (the flows' old contents are no use to a new sheet; the sheet before may still read and write all of these)
            wait(&mut e);
            e.texture_barrier(&flow[0], Layout::Undefined, Layout::Sampled);
            let mut at = 0;
            let mut step = 0;
            for frame in 0..frames {
                let bake = Bake { kind: k as u32, seed: 1 + v + VARIANTS * k as u32, frame, frames, tile, depth, level: 0, from_at: 0, to_at: frame * all };
                // the flow up to this picture
                e.set_compute_pipeline(&flow_pipe);
                for _ in 0..if frame == 0 { 1 } else { STEPS } {
                    e.texture_barrier(&flow[1 - at], Layout::Undefined, Layout::General);
                    e.texture_barrier(&speed, Layout::Undefined, Layout::General);
                    e.set_bind_group(0, &g_read[at]);
                    e.set_bind_group(1, &g_write[at]);
                    e.push_constants(0, &Bake { tile: FLOW, level: step, ..bake }.words());
                    e.dispatch(FLOW / 4, FLOW / 4, FLOW / 4);
                    e.texture_barrier(&flow[1 - at], Layout::General, Layout::Sampled);
                    e.texture_barrier(&speed, Layout::General, Layout::Sampled);
                    at = 1 - at;
                    step += 1;
                }
                let mut pass = |p, push: Bake, x: u32, y: u32, z: u32| {
                    wait(&mut e);
                    e.set_compute_pipeline(p);
                    e.set_bind_group(0, &g_read[at]);
                    e.set_bind_group(1, &g_vol);
                    e.push_constants(0, &push.words());
                    e.dispatch(x, y, z);
                };
                pass(&density, bake, tile / 8, tile / 8, depth / 4);
                pass(&sum, bake, tile / 16, depth / 4, 1);
                pass(&sum, Bake { level: 1, ..bake }, tile / 16, depth / 4, 1);
                pass(&project, bake, tile / 8, tile / 8, 1);
                for i in 1..lev.len() {
                    pass(&mip, Bake { level: i as u32, from_at: frame * all + lev[i - 1].1, to_at: frame * all + lev[i].1, ..bake }, lev[i].0.div_ceil(8), lev[i].0.div_ceil(8), 1);
                }
            }
            // ---- into the textures
            e.barrier(Access::COMPUTE_WRITE, Access::COPY_READ);
            let base = f0 + v * frames;
            for (t, o, skip) in [(&sheets.a, &out[0], 0), (&sheets.b, &out[1], 0), (&sheets.m, &out[2], 1)] {
                e.texture_barrier_range(t, 0, mips - skip, base, frames, Layout::Undefined, Layout::CopyDst);
                for (i, &(n, begin)) in lev.iter().enumerate().skip(skip as usize) {
                    let row = n.max(ROW);
                    e.copy_buffer_to_texture(o, DataLayout { offset: begin as u64 * 4, bytes_per_row: row * 4, rows_per_image: all / row },
                                             TextureRegion { texture: t, mip: i as u32 - skip, origin: [0; 3], size: [n, n, 1], base_layer: base, layers: frames });
                }
                e.texture_barrier_range(t, 0, mips - skip, base, frames, Layout::CopyDst, Layout::Sampled);
            }
            // (the next sheet writes the buffers this one's copies read)
            e.barrier(Access::COPY_READ, Access::COMPUTE_WRITE);
            let c = e.finish()?;
            dev.queue().submit([c])?;
        }
    }
    Ok(sheets)
}

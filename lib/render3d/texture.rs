// texture -- the textures of a Renderer (G5b; docs/RENDER3D.md "Texturen"): one texture array per size class
// and colour space, chosen per instance through its material in the fragment shader (a switch over the five
// classes), one repeating trilinear sampler for everything.  The same binding model on Vulkan Voll, Basis and
// WebGPU, from the same WGSL: lib/wgsl has no binding arrays and WebGPU none in its core.
//
// Classes are squares of 128, 256, 512, 1024 and 2048 texels with every mip level.  A texture of another
// size goes into the class of its next power of two (128 at least, 2048 at most), resampled on the CPU:
// nearest for textures drawn with a nearest filter (a small one is repeated texel for texel), else
// bilinear upwards and a box downwards, in linear light for sRGB.  The mip levels are 2 x 2 box filters on
// the CPU, sRGB decoded by a table, averaged, encoded again (exactly rounded through a table of thresholds).
// Wrap modes and nearest filtering happen in the shader (draw.wgsl: wrap_coord), exactly, because the
// classes are powers of two.
//
// An array grows by doubling its layers: a new texture, the old layers copied through a buffer, the old one
// dropped once the GPU is done with it.  Uploads go through Queue::write_texture (staged before the next
// submission, after a barrier from Sampled: frames still reading the array finish first).
//
// (G7f) Removing a texture: its id becomes invalid (store.rs: a slot and a generation), its layer goes on its array's
// list of free layers and the next texture of that class and colour space takes it (the barrier from Sampled above is
// what makes that safe against frames in flight).  Refused while a material names it: each texture counts the material
// rows that do.
//
// (GAME2 wave 3a) Compressed textures: a renderer made with RendererDesc::compressed_textures on a device with BC
// textures keeps every array in BC7 (Bc7Srgb, Bc7Unorm: a byte a texel instead of four); the shaders and the binding
// model stay as they are (an array's format is not the shader's business, and WebGPU allows 16 sampled textures a stage:
// a second set of ten arrays would not fit).  add_texture_levels takes a texture with its levels given (a KTX2 file's,
// ktx2.rs): BC7 blocks go up as they are, or are decoded on the CPU into RGBA8 where the arrays are RGBA8 (no BC on the
// device, the browser without it, iOS, Android); RGBA8 levels go up as they are, or are encoded (img_dds, the fast mode)
// into BC7 arrays, as add_texture's texels are there.

use alloc::vec;
use alloc::vec::Vec;

use gpu::*;

use crate::math;
use crate::store::{Ids, slot};

/// the size classes: 128 << k texels square
pub const CLASSES: usize = 5;
pub const CLASS_MIN: u32 = 128;
pub const CLASS_MAX: u32 = CLASS_MIN << (CLASSES - 1);
/// the texture word of a material slot without a texture
pub(crate) const NO_TEXTURE: u32 = u32::MAX;
/// group 1's binding of the split-sum's table (draw.wgsl dfg)
const DFG_BINDING: u32 = 11;
/// bytes of the buffer a growing array's layers pass through, at most (a 2048 layer is about 22 MB)
const GROW_CHUNK: u64 = 64 << 20;

/// what add_texture takes: rows from the top, 4 bytes per texel, r g b a with straight alpha
#[derive(Clone, Copy, Debug)]
pub struct TextureData<'a> {
    pub width: u32,
    pub height: u32,
    pub rgba: &'a [u8],
    /// colour (base colour, emissive): sRGB; data (metallic-roughness, normals, occlusion): linear
    pub srgb: bool,
    /// it is drawn with a nearest filter: a resampling to its class keeps the texels (else bilinear)
    pub nearest: bool,
}

/// (GAME2 wave 3a) how the texels of TextureLevels are stored
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TexelFormat {
    /// 4 bytes a texel: r g b a, straight alpha
    Rgba8,
    /// BC7 blocks: 16 bytes for 4 x 4 texels (a level under 4 texels a side: one block)
    Bc7,
}

/// (GAME2 wave 3a) a texture with every mip level given (Renderer::add_texture_levels; a KTX2 file's levels): a square of a
/// class's size (128, 256, 512, 1024 or 2048), level k (size >> k) texels a side down to 1 x 1, rows from the top (BC7:
/// rows of blocks)
#[derive(Clone, Copy, Debug)]
pub struct TextureLevels<'a> {
    pub size: u32,
    pub format: TexelFormat,
    /// colour (sRGB) or data (linear), as TextureData::srgb
    pub srgb: bool,
    pub levels: &'a [&'a [u8]],
}

impl TextureLevels<'_> {
    /// the bytes level k of a texture of `size` texels takes in `format`
    pub fn level_bytes(size: u32, k: u32, format: TexelFormat) -> usize {
        let n = (size >> k).max(1) as usize;
        match format {
            TexelFormat::Rgba8 => n * n * 4,
            TexelFormat::Bc7 => n.div_ceil(4) * n.div_ceil(4) * 16,
        }
    }

    /// the levels a texture of `size` has (1 x 1 the last)
    pub fn level_count(size: u32) -> u32 {
        32 - size.max(1).leading_zeros()
    }
}

/// (GAME2 wave 3a) BC7 blocks of an n x n level as RGBA8 texels (img_dds's decoder; BC7 decodes exactly as the GPU's);
/// None when the blocks are too few
pub fn bc7_to_rgba(blocks: &[u8], n: u32) -> Option<Vec<u8>> {
    let n = n.max(1);
    let mut px = vec![0u8; n as usize * n as usize * 4];
    if img_dds::decode_to(blocks, img_dds::BCF_BC7, &mut px, n as usize * 4, n, n, None) != 0 {
        return None;
    }
    // (img_dds gives b g r a)
    for p in px.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    Some(px)
}

/// (GAME2 wave 3a) RGBA8 texels of an n x n level as BC7 blocks (img_dds's encoder at `quality`: img_dds::BCQ_FAST, BCQ_NORMAL
/// or BCQ_SLOW; block rows on plat's thread pool), None when the texels are too few
pub fn rgba_to_bc7(rgba: &[u8], n: u32, quality: u32) -> Option<Vec<u8>> {
    let n = n.max(1);
    if (rgba.len() as u64) < n as u64 * n as u64 * 4 {
        return None;
    }
    let mut sf = gfx::Surface::new(n as i32, n as i32, gfx::FMT_ARGB);
    if sf.px.is_empty() {
        return None;
    }
    let stride = sf.stride as usize;
    for y in 0..n as usize {
        let src = &rgba[y * n as usize * 4..(y + 1) * n as usize * 4];
        let dst = &mut sf.px[y * stride..y * stride + n as usize * 4];
        for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
            d.copy_from_slice(&[s[2], s[1], s[0], s[3]]);
        }
    }
    img_dds::bc_encode(&sf, img_dds::BCF_BC7, quality).ok()
}

/// a texture of a Renderer.  (G7f) As MeshId: a place and how often it was used before (Renderer::remove_texture)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureId(pub u32);

/// where a texture lies
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureInfo {
    /// its class (0 ..), the class's size, its layer in the class's array
    pub class: u32,
    pub size: u32,
    pub layer: u32,
    pub srgb: bool,
    /// the size it was given; resampled: it was not the class's size
    pub width: u32,
    pub height: u32,
    pub resampled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrap {
    Repeat,
    Clamp,
    Mirror,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mip {
    /// level 0 only
    None,
    Nearest,
    Linear,
}

/// how a material samples a texture (glTF's samplers)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sampling {
    pub mag_nearest: bool,
    pub min_nearest: bool,
    pub mip: Mip,
    pub wrap_u: Wrap,
    pub wrap_v: Wrap,
}

impl Sampling {
    /// repeating, trilinear: the sampler's own path in the shader
    pub const LINEAR: Sampling = Sampling { mag_nearest: false, min_nearest: false, mip: Mip::Linear, wrap_u: Wrap::Repeat, wrap_v: Wrap::Repeat };
    /// repeating, nearest texels of the nearest level
    pub const NEAREST: Sampling = Sampling { mag_nearest: true, min_nearest: true, mip: Mip::Nearest, wrap_u: Wrap::Repeat, wrap_v: Wrap::Repeat };

    /// the mode byte of a texture word: wrap u (bits 0-1), wrap v (2-3), mag nearest (4), min nearest (5),
    /// mip (6-7: none, nearest, linear); draw.wgsl reads it
    pub(crate) fn bits(&self) -> u32 {
        let w = |w: Wrap| match w {
            Wrap::Repeat => 0,
            Wrap::Clamp => 1,
            Wrap::Mirror => 2,
        };
        let mip = match self.mip {
            Mip::None => 0,
            Mip::Nearest => 1,
            Mip::Linear => 2,
        };
        w(self.wrap_u) | w(self.wrap_v) << 2 | (self.mag_nearest as u32) << 4 | (self.min_nearest as u32) << 5 | mip << 6
    }
}

/// a texture of a material: which, sampled how (uv set 0)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureRef {
    pub texture: TextureId,
    pub sampling: Sampling,
}

// ---------------------------------------------------------------- sRGB

/// sRGB as tables: the linear value of each code, the linear values where codes 1 ..= 255 begin, and the
/// code at k / 4096 (encode starts there and steps up past the starts below its value: one step at most)
pub(crate) struct Srgb {
    pub decode: [f32; 256],
    pub starts: [f32; 255],
    near: [u8; 4097],
}

fn to_linear(c: f64) -> f64 {
    if c <= 0.04045 { c / 12.92 } else { math::pow((c + 0.055) / 1.055, 2.4) }
}

impl Srgb {
    pub fn new() -> Srgb {
        let mut s = Srgb { decode: [0.0; 256], starts: [0.0; 255], near: [0; 4097] };
        for k in 0..256 {
            s.decode[k] = to_linear(k as f64 / 255.0) as f32;
        }
        for k in 0..255 {
            s.starts[k] = to_linear((k as f64 + 0.5) / 255.0) as f32;
        }
        for k in 0..4097 {
            let v = k as f32 / 4096.0;
            s.near[k] = s.starts.partition_point(|&t| t <= v) as u8;
        }
        s
    }

    /// the code of a linear value, rounded to the nearest: the number of starts at or below it
    pub fn encode(&self, v: f32) -> u8 {
        let k = (v * 4096.0).clamp(0.0, 4096.0) as usize;
        let mut c = self.near[k] as usize;
        // (v * 4096 may round up into the next bin)
        while c > 0 && self.starts[c - 1] > v {
            c -= 1;
        }
        while c < 255 && self.starts[c] <= v {
            c += 1;
        }
        c as u8
    }
}

// ---------------------------------------------------------------- the CPU's part: class, resampling, mips

/// the class of a texture of w x h: its next power of two, 128 ..= 2048
pub fn class_of(w: u32, h: u32) -> u32 {
    let s = w.max(h).max(1).checked_next_power_of_two().unwrap_or(CLASS_MAX).clamp(CLASS_MIN, CLASS_MAX);
    s.trailing_zeros() - CLASS_MIN.trailing_zeros()
}

/// floor for the resampler's coordinates (no libm)
fn floor(x: f64) -> f64 {
    let t = x as i64 as f64;
    if t > x { t - 1.0 } else { t }
}

/// the taps of one axis from n texels to m: (first source texel, weights)
fn taps(n: u32, m: u32, nearest: bool) -> Vec<(u32, Vec<f32>)> {
    let r = n as f64 / m as f64;
    (0..m)
        .map(|i| {
            if nearest {
                ((((i as f64 + 0.5) * r) as u32).min(n - 1), vec![1.0])
            } else if m >= n {
                // bilinear, the edges clamped
                let x = (i as f64 + 0.5) * r - 0.5;
                let x0 = floor(x);
                let f = (x - x0) as f32;
                let a = (x0.max(0.0) as u32).min(n - 1);
                let b = ((x0 + 1.0).max(0.0) as u32).min(n - 1);
                if a == b { (a, vec![1.0]) } else { (a, vec![1.0 - f, f]) }
            } else {
                // a box: the source texels the target texel covers, by how much
                let (lo, hi) = (i as f64 * r, (i as f64 + 1.0) * r);
                let first = floor(lo) as u32;
                let mut w = Vec::new();
                let mut k = first;
                while (k as f64) < hi && k < n {
                    let cover = (hi.min(k as f64 + 1.0) - lo.max(k as f64)) / r;
                    w.push(cover as f32);
                    k += 1;
                }
                (first, w)
            }
        })
        .collect()
}

/// the texels resampled to size x size; sRGB in linear light
pub(crate) fn fit(d: &TextureData, size: u32, srgb: &Srgb) -> Vec<u8> {
    let (w, h) = (d.width, d.height);
    if (w, h) == (size, size) {
        return d.rgba[..(size * size * 4) as usize].to_vec();
    }
    let (tx, ty) = (taps(w, size, d.nearest), taps(h, size, d.nearest));
    if d.nearest {
        let mut out = Vec::with_capacity((size * size * 4) as usize);
        for (y, _) in &ty {
            for (x, _) in &tx {
                let at = ((y * w + x) * 4) as usize;
                out.extend_from_slice(&d.rgba[at..at + 4]);
            }
        }
        return out;
    }
    let lin = |c: u8, k: usize| if d.srgb && k < 3 { srgb.decode[c as usize] } else { c as f32 / 255.0 };
    let enc = |acc: f32, k: usize| if d.srgb && k < 3 { srgb.encode(acc) } else { (acc.clamp(0.0, 1.0) * 255.0 + 0.5) as u8 };
    if h > w {
        // a tall image: columns first, size x w, then rows -- rows first would hold h x size
        // (1 x 32768 at 2048: 1 GiB for 128 KB of texels)
        let (w, sz) = (w as usize, size as usize);
        let mut cols = vec![0f32; sz * w * 4];
        for (y, (first, wts)) in ty.iter().enumerate() {
            for x in 0..w {
                for k in 0..4 {
                    let mut acc = 0.0;
                    for (j, wt) in wts.iter().enumerate() {
                        acc += wt * lin(d.rgba[((*first as usize + j) * w + x) * 4 + k], k);
                    }
                    cols[(y * w + x) * 4 + k] = acc;
                }
            }
        }
        let mut out = vec![0u8; sz * sz * 4];
        for y in 0..sz {
            for (x, (first, wts)) in tx.iter().enumerate() {
                for k in 0..4 {
                    let mut acc = 0.0;
                    for (j, wt) in wts.iter().enumerate() {
                        acc += wt * cols[(y * w + *first as usize + j) * 4 + k];
                    }
                    out[(y * sz + x) * 4 + k] = enc(acc, k);
                }
            }
        }
        return out;
    }
    // rows first: h x size, then columns
    let mut rows = vec![0f32; (h * size * 4) as usize];
    for y in 0..h as usize {
        for (x, (first, wts)) in tx.iter().enumerate() {
            for k in 0..4 {
                let mut acc = 0.0;
                for (j, wt) in wts.iter().enumerate() {
                    acc += wt * lin(d.rgba[((y * w as usize) + *first as usize + j) * 4 + k], k);
                }
                rows[(y * size as usize + x) * 4 + k] = acc;
            }
        }
    }
    let mut out = vec![0u8; (size * size * 4) as usize];
    for (y, (first, wts)) in ty.iter().enumerate() {
        for x in 0..size as usize {
            for k in 0..4 {
                let mut acc = 0.0;
                for (j, wt) in wts.iter().enumerate() {
                    acc += wt * rows[((*first as usize + j) * size as usize + x) * 4 + k];
                }
                out[(y * size as usize + x) * 4 + k] = enc(acc, k);
            }
        }
    }
    out
}

/// the next level of an n x n level: 2 x 2 boxes, sRGB in linear light
pub(crate) fn half(level: &[u8], n: u32, srgb_on: bool, srgb: &Srgb) -> Vec<u8> {
    let m = (n / 2).max(1);
    let n = n as usize;
    let mut out = vec![0u8; m as usize * m as usize * 4];
    for y in 0..m as usize {
        for x in 0..m as usize {
            let at = |dx: usize, dy: usize| ((y * 2 + dy).min(n - 1) * n + (x * 2 + dx).min(n - 1)) * 4;
            let p = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
            for k in 0..4 {
                let o = (y * m as usize + x) * 4 + k;
                out[o] = if srgb_on && k < 3 {
                    let s: f32 = p.iter().map(|&a| srgb.decode[level[a + k] as usize]).sum();
                    srgb.encode(s * 0.25)
                } else {
                    let s: u32 = p.iter().map(|&a| level[a + k] as u32).sum();
                    ((s + 2) / 4) as u8
                };
            }
        }
    }
    out
}

/// the texels at the class's size and every level below
fn levels(d: &TextureData, srgb: &Srgb) -> Vec<Vec<u8>> {
    let size = CLASS_MIN << class_of(d.width, d.height);
    let mut out = vec![fit(d, size, srgb)];
    let mut n = size;
    while n > 1 {
        let next = half(&out[out.len() - 1], n, d.srgb, srgb);
        out.push(next);
        n /= 2;
    }
    out
}

/// what add_texture uploads, without a device (tools, measurements): the texels resampled to their class's
/// size, then each mip level down to 1 x 1; rows of 4 bytes per texel.  Empty when the data is too short
pub fn mip_chain(d: &TextureData) -> Vec<Vec<u8>> {
    if d.width == 0 || d.height == 0 || d.width > 1 << 15 || d.height > 1 << 15 || (d.rgba.len() as u64) < d.width as u64 * d.height as u64 * 4 {
        return Vec::new();
    }
    levels(d, &Srgb::new())
}

// ---------------------------------------------------------------- the GPU's part: arrays per class

/// one class's array in one colour space; (G7f) the layers removed textures left
struct ClassArray {
    tex: Option<Texture>,
    view: TextureView,
    used: u32,
    cap: u32,
    free: Vec<u32>,
}

/// a renderer's textures: the arrays, the sampler, the bind group of draw.wgsl's group 1
pub(crate) struct Textures {
    /// [srgb as index][class]
    arrays: [[ClassArray; CLASSES]; 2],
    pub layout: BindGroupLayout,
    sampler: Sampler,
    /// the split-sum's table (G5c)
    dfg: Buffer,
    pub group: BindGroup,
    /// per slot (store.rs): where its texture lies, (G7f) the material rows that name it
    info: Vec<TextureInfo>,
    /// (GAME2 engine wave 1) its last level's one texel: the mean colour
    mean: Vec<[u8; 4]>,
    users: Vec<u32>,
    ids: Ids,
    pub srgb: Srgb,
    max_layers: u32,
    /// (GAME2 wave 3a) the arrays are BC7
    compressed: bool,
    /// (GAME2 wave 5) samples along a slanted print
    pub anisotropy: u16,
}

fn format_of(srgb: bool) -> Format {
    if srgb { Format::Rgba8Srgb } else { Format::Rgba8Unorm }
}

/// (GAME2 wave 3a) an array's format: BC7 for a renderer with compressed textures
fn array_format(srgb: bool, compressed: bool) -> Format {
    match (compressed, srgb) {
        (false, _) => format_of(srgb),
        (true, true) => Format::Bc7Srgb,
        (true, false) => Format::Bc7Unorm,
    }
}

fn array_view(t: &Texture) -> Result<TextureView> {
    t.create_view(&ViewDesc { dim: ViewDim::D2Array, base_mip: 0, mips: 0, base_layer: 0, layers: 0 })
}

/// a 1 x 1 array for a class without textures (every binding must hold one)
fn placeholder(dev: &Device, srgb: bool) -> Result<ClassArray> {
    let t = dev.create_texture(&TextureDesc { width: 1, height: 1, depth: 1, layers: 1, mips: 1, format: format_of(srgb),
                                              usage: TextureUsage::SAMPLED | TextureUsage::COPY_DST, cube: false })?;
    dev.queue().write_texture(&TextureRegion::mip(&t, 0), &[255u8; 4], DataLayout::default(), Layout::Undefined, Layout::Sampled)?;
    Ok(ClassArray { view: array_view(&t)?, tex: Some(t), used: 0, cap: 0, free: Vec::new() })
}

impl Textures {
    /// the arrays in RGBA8, or (GAME2 wave 3a) BC7 with `compressed` (the device must have BC textures)
    pub fn new(dev: &Device, compressed: bool) -> Result<Textures> {
        let mut bindings = Vec::new();
        for b in 0..(2 * CLASSES as u32) {
            bindings.push(Binding { binding: b, kind: BindingKind::Texture, stages: Stages::FRAGMENT });
        }
        bindings.push(Binding { binding: 2 * CLASSES as u32, kind: BindingKind::Sampler, stages: Stages::FRAGMENT });
        // (G5c) the split-sum's table (dfg.rs), written once (the upload's barrier precedes every frame)
        bindings.push(Binding { binding: DFG_BINDING, kind: BindingKind::StorageBufferRead, stages: Stages::FRAGMENT });
        let layout = dev.create_bind_group_layout(&bindings)?;
        let sampler = dev.create_sampler(&SamplerDesc { address: [AddressMode::Repeat; 3], ..SamplerDesc::LINEAR })?;
        let mk = |srgb| -> Result<[ClassArray; CLASSES]> {
            Ok([placeholder(dev, srgb)?, placeholder(dev, srgb)?, placeholder(dev, srgb)?, placeholder(dev, srgb)?, placeholder(dev, srgb)?])
        };
        let arrays = [mk(false)?, mk(true)?];
        let dfg = dev.create_buffer(&BufferDesc { size: (crate::DFG.len() * 8) as u64, usage: BufferUsage::STORAGE, memory: MemoryKind::Device })?;
        dev.queue().write_buffer(&dfg, 0, &crate::DFG)?;
        let group = Textures::make_group(dev, &layout, &arrays, &sampler, &dfg)?;
        Ok(Textures { arrays, layout, sampler, dfg, group, info: Vec::new(), mean: Vec::new(), users: Vec::new(), ids: Ids::new(), srgb: Srgb::new(),
                      max_layers: dev.limits().max_texture_layers.clamp(1, 1 << 16), compressed, anisotropy: 1 })
    }

    /// (GAME2 wave 5) the sampler with so many samples along a slanted print, at most the device's -> how many
    pub fn set_anisotropy(&mut self, dev: &Device, samples: u16) -> Result<u16> {
        let most = if dev.features().anisotropy { dev.limits().max_anisotropy as u16 } else { 1 };
        let n = samples.clamp(1, most.max(1));
        if n != self.anisotropy {
            let sampler = dev.create_sampler(&SamplerDesc { address: [AddressMode::Repeat; 3], anisotropy: n, ..SamplerDesc::LINEAR })?;
            self.group = Textures::make_group(dev, &self.layout, &self.arrays, &sampler, &self.dfg)?;
            self.sampler = sampler;
            self.anisotropy = n;
        }
        Ok(n)
    }

    /// (GAME2 wave 3a) the arrays are BC7
    pub fn compressed(&self) -> bool {
        self.compressed
    }

    fn make_group(dev: &Device, layout: &BindGroupLayout, arrays: &[[ClassArray; CLASSES]; 2], sampler: &Sampler, dfg: &Buffer) -> Result<BindGroup> {
        let mut entries = Vec::new();
        // bindings 0 .. 4 sRGB, 5 .. 9 linear
        for (s, srgb) in [true, false].iter().enumerate() {
            for c in 0..CLASSES {
                entries.push(BindEntry { binding: (s * CLASSES + c) as u32, resource: Resource::Texture(&arrays[*srgb as usize][c].view) });
            }
        }
        entries.push(BindEntry { binding: 2 * CLASSES as u32, resource: Resource::Sampler(sampler) });
        entries.push(BindEntry { binding: DFG_BINDING, resource: Resource::Buffer { buffer: dfg, offset: 0, size: 0 } });
        dev.create_bind_group(&BindGroupDesc { layout, entries: &entries })
    }

    /// a texture into its class's array, with every mip level
    pub fn add(&mut self, dev: &Device, d: &TextureData) -> Result<TextureId> {
        if d.width == 0 || d.height == 0 || d.width > 1 << 15 || d.height > 1 << 15 {
            return Err(GpuError::Invalid("add_texture: 1 ..= 32768 texels a side"));
        }
        if (d.rgba.len() as u64) < d.width as u64 * d.height as u64 * 4 {
            return Err(GpuError::Invalid("add_texture: fewer bytes than width x height x 4"));
        }
        let class = class_of(d.width, d.height);
        let size = CLASS_MIN << class;
        let (s, c) = (d.srgb as usize, class as usize);
        // (G7f) a layer a removed texture left, else the next one
        let reuse = self.arrays[s][c].free.last().copied();
        if reuse.is_none() && self.arrays[s][c].used >= self.max_layers {
            return Err(GpuError::Unsupported("add_texture: more textures of one size class than the device's array layers"));
        }
        let mips = class + 8;
        if reuse.is_none() && self.arrays[s][c].used == self.arrays[s][c].cap {
            self.grow(dev, s, c, size, mips)?;
        }
        let layer = reuse.unwrap_or(self.arrays[s][c].used);
        let Some(tex) = self.arrays[s][c].tex.clone() else { return Err(GpuError::Invalid("add_texture: no array")) };
        let levels = levels(d, &self.srgb);
        for (mip, level) in levels.iter().enumerate() {
            let n = (size >> mip).max(1);
            let region = TextureRegion { texture: &tex, mip: mip as u32, origin: [0; 3], size: [n, n, 1], base_layer: layer, layers: 1 };
            if self.compressed {
                // (GAME2 wave 3a) the arrays are BC7: encoded here, img_dds's fast mode
                let Some(blocks) = rgba_to_bc7(level, n, img_dds::BCQ_FAST) else { return Err(GpuError::Invalid("add_texture: BC7 encoding failed")) };
                dev.queue().write_texture(&region, &blocks, DataLayout::default(), Layout::Sampled, Layout::Sampled)?;
            } else {
                dev.queue().write_texture(&region, level, DataLayout::default(), Layout::Sampled, Layout::Sampled)?;
            }
        }
        let Some((t, id)) = self.ids.make() else { return Err(GpuError::Unsupported("add_texture: no place left for a texture (2^24)")) };
        if reuse.is_some() {
            self.arrays[s][c].free.pop();
        } else {
            self.arrays[s][c].used += 1;
        }
        let info = TextureInfo { class, size, layer, srgb: d.srgb, width: d.width, height: d.height, resampled: (d.width, d.height) != (size, size) };
        self.note(t, info, levels.last().map(|l| &l[..]));
        Ok(TextureId(id))
    }

    /// (GAME2 wave 3a) a texture with its levels given (see TextureLevels): into its class's array as it is, decoded into
    /// RGBA8 or encoded into BC7 when the arrays are the other format
    pub fn add_levels(&mut self, dev: &Device, d: &TextureLevels) -> Result<TextureId> {
        let (info, texel) = self.put_levels(dev, d)?;
        let Some((t, id)) = self.ids.make() else {
            // (its layer free again)
            self.arrays[info.srgb as usize][info.class as usize].free.push(info.layer);
            return Err(GpuError::Unsupported("add_texture_levels: no place left for a texture (2^24)"));
        };
        self.note(t, info, Some(&texel));
        Ok(TextureId(id))
    }

    /// (GAME2 L2, R4) the texture `id` from now on these levels: another size goes into another class's array, the layer it had
    /// comes free; its id stays (Renderer::replace_texture_levels writes the material rows that name it anew) -> where it lay
    pub fn replace_levels(&mut self, dev: &Device, id: TextureId, d: &TextureLevels) -> Result<TextureInfo> {
        let Some(t) = self.ids.get(id.0) else { return Err(GpuError::Invalid("replace_texture_levels: no such texture")) };
        let old = self.info[t];
        if old.srgb != d.srgb {
            return Err(GpuError::Invalid("replace_texture_levels: another colour space"));
        }
        let (info, texel) = self.put_levels(dev, d)?;
        self.arrays[old.srgb as usize][old.class as usize].free.push(old.layer);
        self.info[t] = info;
        self.mean[t] = [texel[0], texel[1], texel[2], texel[3]];
        Ok(old)
    }

    /// (GAME2 L2, from add_levels) the levels into a free layer of their class's array -> where they lie, the texel of the last
    /// level (RGBA8)
    fn put_levels(&mut self, dev: &Device, d: &TextureLevels) -> Result<(TextureInfo, [u8; 4])> {
        let size = d.size;
        if !size.is_power_of_two() || !(CLASS_MIN..=CLASS_MAX).contains(&size) {
            return Err(GpuError::Invalid("add_texture_levels: a square of 128, 256, 512, 1024 or 2048 texels"));
        }
        let class = class_of(size, size);
        let mips = class + 8;
        if d.levels.len() != mips as usize {
            return Err(GpuError::Invalid("add_texture_levels: every level down to 1 x 1"));
        }
        for (k, l) in d.levels.iter().enumerate() {
            if l.len() != TextureLevels::level_bytes(size, k as u32, d.format) {
                return Err(GpuError::Invalid("add_texture_levels: a level of the wrong length"));
            }
        }
        let (s, c) = (d.srgb as usize, class as usize);
        let reuse = self.arrays[s][c].free.last().copied();
        if reuse.is_none() && self.arrays[s][c].used >= self.max_layers {
            return Err(GpuError::Unsupported("add_texture_levels: more textures of one size class than the device's array layers"));
        }
        // the levels in the arrays' format (checked before the array grows)
        let mut conv: Vec<Vec<u8>> = Vec::new();
        match (d.format, self.compressed) {
            (TexelFormat::Bc7, false) => {
                for (k, l) in d.levels.iter().enumerate() {
                    conv.push(bc7_to_rgba(l, (size >> k).max(1)).ok_or(GpuError::Invalid("add_texture_levels: BC7 decoding failed"))?);
                }
            }
            (TexelFormat::Rgba8, true) => {
                for (k, l) in d.levels.iter().enumerate() {
                    conv.push(rgba_to_bc7(l, (size >> k).max(1), img_dds::BCQ_FAST).ok_or(GpuError::Invalid("add_texture_levels: BC7 encoding failed"))?);
                }
            }
            _ => {}
        }
        if reuse.is_none() && self.arrays[s][c].used == self.arrays[s][c].cap {
            self.grow(dev, s, c, size, mips)?;
        }
        let layer = reuse.unwrap_or(self.arrays[s][c].used);
        let Some(tex) = self.arrays[s][c].tex.clone() else { return Err(GpuError::Invalid("add_texture_levels: no array")) };
        for mip in 0..mips as usize {
            let n = (size >> mip).max(1);
            let region = TextureRegion { texture: &tex, mip: mip as u32, origin: [0; 3], size: [n, n, 1], base_layer: layer, layers: 1 };
            let data: &[u8] = if conv.is_empty() { d.levels[mip] } else { &conv[mip] };
            dev.queue().write_texture(&region, data, DataLayout::default(), Layout::Sampled, Layout::Sampled)?;
        }
        if reuse.is_some() {
            self.arrays[s][c].free.pop();
        } else {
            self.arrays[s][c].used += 1;
        }
        let info = TextureInfo { class, size, layer, srgb: d.srgb, width: size, height: size, resampled: false };
        let last = d.levels[mips as usize - 1];
        let texel = if d.format == TexelFormat::Bc7 { bc7_to_rgba(last, 1) } else { None };
        let texel = texel.as_deref().unwrap_or(last);
        let texel = if texel.len() >= 4 { [texel[0], texel[1], texel[2], texel[3]] } else { [128, 128, 128, 255] };
        Ok((info, texel))
    }

    /// (GAME2 L2, R4) the texture word of a material slot for a texture that moved: its layer and class from `info`, its mode and
    /// colour space as they were
    pub fn moved_word(word: u32, info: &TextureInfo) -> u32 {
        (word & !0xF_FFFF) | info.layer | info.class << 16
    }

    /// a new texture's row: where it lies, its mean colour (the texel of its last level)
    fn note(&mut self, t: usize, info: TextureInfo, last: Option<&[u8]>) {
        let mean = last.and_then(|l| l.get(..4)).map_or([128, 128, 128, 255], |l| [l[0], l[1], l[2], l[3]]);
        if t == self.info.len() {
            self.info.push(info);
            self.mean.push(mean);
            self.users.push(0);
        } else {
            self.info[t] = info;
            self.mean[t] = mean;
            self.users[t] = 0;
        }
    }

    /// (GAME2 engine wave 1) a live texture's mean colour in linear light
    pub fn mean_of(&self, id: TextureId) -> Option<[f32; 4]> {
        let t = self.ids.get(id.0)?;
        let (m, srgb) = (self.mean[t], self.info[t].srgb);
        let l = |v: u8| {
            let c = v as f64 / 255.0;
            (if !srgb { c } else if c <= 0.04045 { c / 12.92 } else { crate::math::pow((c + 0.055) / 1.055, 2.4) }) as f32
        };
        Some([l(m[0]), l(m[1]), l(m[2]), m[3] as f32 / 255.0])
    }

    /// (G7f) a texture goes: Invalid when it is not there or a material names it; its layer comes free
    pub fn remove(&mut self, id: TextureId) -> Result<()> {
        let Some(t) = self.ids.get(id.0) else { return Err(GpuError::Invalid("remove_texture: no such texture")) };
        if self.users[t] > 0 {
            return Err(GpuError::Invalid("remove_texture: a material names it"));
        }
        let i = self.info[t];
        self.arrays[i.srgb as usize][i.class as usize].free.push(i.layer);
        self.ids.kill(t);
        Ok(())
    }

    /// (G7f) where a live texture lies
    pub fn info_of(&self, id: TextureId) -> Option<TextureInfo> {
        self.ids.get(id.0).map(|t| self.info[t])
    }

    /// (G7f) live textures
    pub fn count(&self) -> u32 {
        self.ids.count()
    }

    /// (G7f) a material row names these textures (u32::MAX: none) or no longer does (they are alive: its words checked them)
    pub fn use_all(&mut self, ids: &[u32; 5], add: bool) {
        for &id in ids {
            if id != u32::MAX {
                if let Some(u) = self.users.get_mut(slot(id)) {
                    *u = if add { *u + 1 } else { u.saturating_sub(1) };
                }
            }
        }
    }

    /// (GAME2 wave 4b) room for `layers` textures of a class and colour space at once (one growth now instead of several while
    /// textures stream in: each copies every layer there is); nothing when the array has the room
    pub fn reserve(&mut self, dev: &Device, size: u32, srgb: bool, layers: u32) -> Result<()> {
        if !size.is_power_of_two() || !(CLASS_MIN..=CLASS_MAX).contains(&size) {
            return Err(GpuError::Invalid("reserve_textures: a square of 128, 256, 512, 1024 or 2048 texels"));
        }
        let class = class_of(size, size);
        let (s, c) = (srgb as usize, class as usize);
        let want = layers.min(self.max_layers);
        if self.arrays[s][c].cap >= want {
            return Ok(());
        }
        self.grow_to(dev, s, c, size, class + 8, want)
    }

    /// twice the layers (4 at first): a new array, the old layers copied across through a buffer
    fn grow(&mut self, dev: &Device, s: usize, c: usize, size: u32, mips: u32) -> Result<()> {
        self.grow_to(dev, s, c, size, mips, 0)
    }

    /// (GAME2 L2) every array that has more room than what it holds and an eighth more (4 layers at least) made that small:
    /// a new array, the layers in use copied across (Renderer::trim) -> bytes freed
    pub fn trim(&mut self, dev: &Device) -> Result<u64> {
        let before = self.bytes();
        // ((the region) the small ones first, each old array gone before the next is made: the largest needs the most room beside itself)
        let mut list: Vec<(u64, usize, usize, u32)> = Vec::new();
        for s in 0..2 {
            for c in 0..CLASSES {
                let (used, cap) = (self.arrays[s][c].used, self.arrays[s][c].cap);
                let keep = used.saturating_add((used / 8).max(4)).min(self.max_layers);
                if cap > keep {
                    list.push(((keep as u64) << (2 * c), s, c, keep));
                }
            }
        }
        list.sort_unstable();
        for (_, s, c, keep) in list {
            self.remake(dev, s, c, CLASS_MIN << c, c as u32 + 8, keep)?;
            Textures::settle(dev)?;
        }
        Ok(before.saturating_sub(self.bytes()))
    }

    /// what was let go of is freed now: the GPU has finished with it (the browser frees on its own and cannot wait)
    pub(crate) fn settle(dev: &Device) -> Result<()> {
        match dev.wait_idle() {
            Err(GpuError::Unsupported(_)) => Ok(()),
            r => r,
        }
    }

    /// (GAME2 wave 4b) grow: twice the layers or `want`, whichever is more
    fn grow_to(&mut self, dev: &Device, s: usize, c: usize, size: u32, mips: u32, want: u32) -> Result<()> {
        let old_cap = self.arrays[s][c].cap;
        let mut cap = if old_cap == 0 { 4 } else { old_cap.saturating_mul(2) }.max(want).min(self.max_layers);
        // (the old one is still there beside the new one: where twice the layers are refused, a few more than there are may do)
        let need = old_cap.saturating_add(1).max(want).min(self.max_layers);
        for less in [need.saturating_add(need / 8).min(self.max_layers), need] {
            match self.remake(dev, s, c, size, mips, cap) {
                Err(GpuError::OutOfMemory) if less < cap => cap = less,
                r => return r,
            }
        }
        self.remake(dev, s, c, size, mips, cap)
    }

    /// (GAME2 L2, from grow_to) the array of a class and colour space anew with `cap` layers (at least those in use), the layers
    /// in use copied across through a buffer
    fn remake(&mut self, dev: &Device, s: usize, c: usize, size: u32, mips: u32, cap: u32) -> Result<()> {
        let used = self.arrays[s][c].used;
        let cap = cap.max(used).max(1);
        let format = array_format(s == 1, self.compressed);
        let t = dev.create_texture(&TextureDesc { width: size, height: size, depth: 1, layers: cap, mips, format,
                                                  usage: TextureUsage::SAMPLED | TextureUsage::COPY_DST | TextureUsage::COPY_SRC, cube: false })?;
        let old = if used > 0 { self.arrays[s][c].tex.clone() } else { None };
        // rows of 256 bytes at least (WebGPU's copies want them), every level's place aligned to 256; (GAME2 wave 3a) rows
        // of blocks for BC7 (RGBA8: a block is a texel of 4 bytes)
        let (bw, bb) = (format.block_dim(), format.block_bytes());
        let blocks = |l: u32| (size >> l).max(1).div_ceil(bw);
        let row = |l: u32| (blocks(l) * bb).div_ceil(256) * 256;
        let place: Vec<u64> = (0..mips).scan(0u64, |at, l| { let p = *at; *at += row(l) as u64 * blocks(l) as u64; Some(p) }).collect();
        let per_layer = place[mips as usize - 1] + row(mips - 1) as u64;
        let chunk = (GROW_CHUNK / per_layer).clamp(1, used.max(1) as u64) as u32;
        let buf = match old {
            Some(_) => Some(dev.create_buffer(&BufferDesc { size: per_layer * chunk as u64, usage: BufferUsage::NONE, memory: MemoryKind::Device })?),
            None => None,
        };
        let mut e = dev.encoder()?;
        e.texture_barrier(&t, Layout::Undefined, Layout::CopyDst);
        if let (Some(old), Some(buf)) = (&old, &buf) {
            // (frames still reading the old array finish first)
            e.texture_barrier(old, Layout::Sampled, Layout::CopySrc);
            let mut first = 0;
            while first < used {
                let n = chunk.min(used - first);
                let side = |l: u32| (size >> l).max(1);
                let lay = |l: u32| DataLayout { offset: place[l as usize] * chunk as u64, bytes_per_row: row(l), rows_per_image: blocks(l) };
                let region = |tex, l: u32| TextureRegion { texture: tex, mip: l, origin: [0; 3], size: [side(l), side(l), 1], base_layer: first, layers: n };
                for l in 0..mips {
                    e.copy_texture_to_buffer(region(old, l), buf, lay(l));
                }
                e.barrier(Access::COPY_WRITE, Access::COPY_READ);
                for l in 0..mips {
                    e.copy_buffer_to_texture(buf, lay(l), region(&t, l));
                }
                // (the next chunk writes the buffer again)
                e.barrier(Access::COPY_READ, Access::COPY_WRITE);
                first += n;
            }
        }
        e.texture_barrier(&t, Layout::CopyDst, Layout::Sampled);
        dev.queue().submit([e.finish()?])?;
        let free = core::mem::take(&mut self.arrays[s][c].free);
        self.arrays[s][c] = ClassArray { view: array_view(&t)?, tex: Some(t), used, cap, free };
        self.group = Textures::make_group(dev, &self.layout, &self.arrays, &self.sampler, &self.dfg)?;
        Ok(())
    }

    /// the texture word of a material slot: layer | class << 16 | mode << 20 | linear << 28
    pub fn word(&self, r: &Option<TextureRef>) -> Result<u32> {
        let Some(r) = r else { return Ok(NO_TEXTURE) };
        let Some(i) = self.ids.get(r.texture.0).map(|t| &self.info[t]) else { return Err(GpuError::Invalid("Material: a texture the renderer does not have")) };
        Ok(i.layer | i.class << 16 | r.sampling.bits() << 20 | (!i.srgb as u32) << 28)
    }

    /// bytes of GPU memory the arrays take (placeholders not counted); (GAME2 wave 3a) a byte a texel in BC7
    pub fn bytes(&self) -> u64 {
        let texel = if self.compressed { 1 } else { 4 };
        let mut total = 0;
        for side in &self.arrays {
            for (c, a) in side.iter().enumerate() {
                let size = (CLASS_MIN << c) as u64;
                total += a.cap as u64 * size * size * texel * 4 / 3;
            }
        }
        total
    }

    /// (GAME2 foundation round, S35) per size class and colour space that has an array: (texels a side, sRGB, layers in use, layers,
    /// bytes)
    pub fn classes(&self) -> Vec<(u32, bool, u32, u32, u64)> {
        let texel = if self.compressed { 1 } else { 4 };
        let mut v = Vec::new();
        for (s, side) in self.arrays.iter().enumerate() {
            for (c, a) in side.iter().enumerate().filter(|(_, a)| a.cap > 0) {
                let size = CLASS_MIN << c;
                v.push((size, s == 1, a.used - a.free.len() as u32, a.cap, a.cap as u64 * size as u64 * size as u64 * texel * 4 / 3));
            }
        }
        v
    }

    /// (tests) the array of a class and colour space, None while it has no texture
    pub fn array(&self, class: u32, srgb: bool) -> Option<&Texture> {
        let a = self.arrays[srgb as usize].get(class as usize)?;
        if a.cap > 0 { a.tex.as_ref() } else { None }
    }
}

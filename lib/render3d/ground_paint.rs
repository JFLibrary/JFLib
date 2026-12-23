// ground_paint -- (GAME2, the region) what lies on a terrain beyond its four layers: a colour for each place about the eye, and what kind of growth it is
// for the plants (terrain.wgsl ground_at, look_terrain.wgsl, plants.wgsl).  Scene::set_ground_paint
//
// Two squares of texels that follow the eye, a fine and a coarse one (GroundPaint::spacing), each a texture that wraps: the texel of the place
// (i, k) times the spacing lies at (i, k) modulo the side.  The app works out what comes into a square when and where it likes (on other threads,
// a strip at a time), writes it (Scene::paint_ground) and says which rectangle is whole now (Scene::show_ground_paint); at its edge the paint
// fades into the coarser one, beyond that the layers stay as they are.
//
// The colour is what the ground looks like there on the whole: the layers' textures keep their pattern, their mean becomes that colour.

use alloc::vec::Vec;

use gpu::*;

use crate::math::V3;

/// the squares
pub const GROUND_LEVELS: usize = 2;

/// a terrain's paint (Scene::set_ground_paint).  Made with `new`, changed field by field (it may grow)
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct GroundPaint {
    /// texels a side of each square (a power of two, 64 ..= 4096)
    pub size: u32,
    /// metres from texel to texel, the finer square first
    pub spacing: [f64; GROUND_LEVELS],
    /// between these distances from the eye (m) a place's `near` goes over into 1
    pub far: [f32; 2],
}

impl GroundPaint {
    pub const fn new(size: u32, spacing: [f64; GROUND_LEVELS]) -> GroundPaint {
        GroundPaint { size, spacing, far: [45.0, 120.0] }
    }
}

/// a place's paint
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GroundTexel {
    /// the square root of the linear colour, in 255ths
    pub color: [u8; 3],
    /// how much of it (0: the layers alone)
    pub share: u8,
    /// what grows there: a number below 32 (PlantKind::on), and how much of it (255: all)
    pub kind: u8,
    pub grow: u8,
    /// how much of the colour one sees near by (what stands there covers the ground from afar, not from above it)
    pub near: u8,
}

pub(crate) struct Paint {
    pub desc: GroundPaint,
    pub color: Texture,
    pub what: Texture,
    pub color_view: TextureView,
    pub what_view: TextureView,
    valid: [Option<[i64; 4]>; GROUND_LEVELS],
}

/// words of TerrainU
pub(crate) const PAINT_WORDS: usize = 4 * (2 * GROUND_LEVELS + 1 + 4);

impl Paint {
    /// `size` 1: nothing painted (the bindings want a texture)
    pub(crate) fn new(dev: &Device, desc: &GroundPaint) -> Result<Paint> {
        let n = desc.size;
        let fine = n == 1 || n.is_power_of_two() && (64..=4096).contains(&n) && desc.spacing.iter().all(|s| s.is_finite() && *s > 0.0) && desc.far[0] < desc.far[1];
        if !fine {
            return Err(GpuError::Invalid("GroundPaint: a power of two from 64 to 4096 texels, spacings above 0, far[0] < far[1]"));
        }
        let tex = || dev.create_texture(&TextureDesc { width: n, height: n, depth: 1, layers: GROUND_LEVELS as u32, mips: 1, format: Format::Rgba8Unorm, usage: TextureUsage::SAMPLED | TextureUsage::COPY_DST, cube: false });
        let (color, what) = (tex()?, tex()?);
        let zeros = alloc::vec![0u8; n as usize * n as usize * 4 * GROUND_LEVELS];
        for t in [&color, &what] {
            dev.queue().write_texture(&TextureRegion::mip(t, 0), &zeros, DataLayout::default(), Layout::Undefined, Layout::Sampled)?;
        }
        let view = |t: &Texture| t.create_view(&ViewDesc { dim: ViewDim::D2Array, base_mip: 0, mips: 1, base_layer: 0, layers: 0 });
        let (color_view, what_view) = (view(&color)?, view(&what)?);
        Ok(Paint { desc: *desc, color, what, color_view, what_view, valid: [None; GROUND_LEVELS] })
    }

    /// texels from the place `at` on into a square, wrapped
    pub(crate) fn write(&mut self, dev: &Device, level: u32, at: [i64; 2], size: [u32; 2], texels: &[GroundTexel]) -> Result<()> {
        let n = self.desc.size as i64;
        let (w, h) = (size[0] as usize, size[1] as usize);
        if level as usize >= GROUND_LEVELS || size[0] as i64 > n || size[1] as i64 > n || texels.len() != w * h {
            return Err(GpuError::Invalid("Scene::paint_ground: a level there is, at most a square's texels, as many as size says"));
        }
        let mask = n - 1;
        let mut j = 0usize;
        while j < h {
            let tz = (at[1] + j as i64) & mask;
            let rh = (h - j).min((n - tz) as usize);
            let mut i = 0usize;
            while i < w {
                let tx = (at[0] + i as i64) & mask;
                let rw = (w - i).min((n - tx) as usize);
                let (mut c, mut q) = (Vec::with_capacity(rw * rh * 4), Vec::with_capacity(rw * rh * 4));
                for y in j..j + rh {
                    for t in &texels[y * w + i..y * w + i + rw] {
                        // (times its share: what is not painted has no colour to mix in)
                        let s = t.share as u32;
                        c.extend([t.color[0], t.color[1], t.color[2]].map(|v| ((v as u32 * s + 127) / 255) as u8));
                        c.push(t.share);
                        q.extend([t.kind, t.grow, t.near, 0]);
                    }
                }
                let region = |tex| TextureRegion { texture: tex, mip: 0, origin: [tx as u32, tz as u32, 0], size: [rw as u32, rh as u32, 1], base_layer: level, layers: 1 };
                dev.queue().write_texture(&region(&self.color), &c, DataLayout::default(), Layout::Sampled, Layout::Sampled)?;
                dev.queue().write_texture(&region(&self.what), &q, DataLayout::default(), Layout::Sampled, Layout::Sampled)?;
                i += rw;
            }
            j += rh;
        }
        Ok(())
    }

    pub(crate) fn show(&mut self, level: u32, valid: Option<[i64; 4]>) -> Result<()> {
        let n = self.desc.size as i64;
        if level as usize >= GROUND_LEVELS || valid.is_some_and(|v| v[2] <= v[0] || v[3] <= v[1] || v[2] - v[0] > n || v[3] - v[1] > n) {
            return Err(GpuError::Invalid("Scene::show_ground_paint: a level there is, a rectangle no larger than a square"));
        }
        self.valid[level as usize] = valid;
        Ok(())
    }

    /// TerrainU's words from paint_at on; `mean`: the layers' mean colours
    pub(crate) fn words(&self, o: V3, mean: [[f32; 3]; 4]) -> [u32; PAINT_WORDS] {
        let mut w = [0u32; PAINT_WORDS];
        let f = |v: f64| (v as f32).to_bits();
        let mask = self.desc.size as i64 - 1;
        for (k, v) in self.valid.iter().enumerate() {
            let (Some(v), s) = (v, self.desc.spacing[k]) else { continue };
            w[4 * k..4 * k + 4].copy_from_slice(&[f(v[0] as f64 * s - o[0]), f(v[1] as f64 * s - o[2]), f(1.0 / s), 0]);
            let at = 4 * (GROUND_LEVELS + k);
            w[at..at + 4].copy_from_slice(&[f((v[2] - v[0] - 1) as f64), f((v[3] - v[1] - 1) as f64), f((v[0] & mask) as f64), f((v[1] & mask) as f64)]);
        }
        let at = 8 * GROUND_LEVELS;
        w[at..at + 4].copy_from_slice(&[f(self.desc.size as f64), self.desc.far[0].to_bits(), self.desc.far[1].to_bits(), 0]);
        for (k, m) in mean.iter().enumerate() {
            w[at + 4 + 4 * k..at + 7 + 4 * k].copy_from_slice(&m.map(f32::to_bits));
        }
        w
    }
}

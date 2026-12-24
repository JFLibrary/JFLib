// tracks -- (GAME2, the region) what was pressed into the ground of a terrain: where tracks and wheels rolled, where somebody walked, where something
// burst.  Scene::set_ground_tracks; docs/RENDER3D.md "Spuren"
//
// A clipmap about the eye as the ground's map is (ground_map.rs): `levels` squares of TRACK_SIZE texels, each twice as coarse as the one before it, in
// tiles of GROUND_TILE texels that wrap.  A texel has the way it went times how flat it is, how flat (a half: rolled over once; one: worn down to the
// soil), how much it was only brushed (a hull over it, a man's legs).  The app draws them, each edge by how much of a texel it covers, and puts the
// rectangles that changed (put_tracks); a tile nobody ever put is empty and costs nothing.
//
// Three things read it: the plants (plants.wgsl: what is rolled over lies in the way it went, stalk by stalk, and a pixel of a plant far away that
// stands over a track is left out), the ground (look_ground.wgsl: lying stalks, soil, ruts), whatever is seen of it from the air.

use alloc::vec;
use alloc::vec::Vec;

use gpu::*;

use crate::ground_map::GROUND_TILE;
use crate::math::V3;

/// tiles a side of a level, texels a side, the most levels
pub const TRACK_TILES: usize = 8;
pub const TRACK_SIZE: usize = TRACK_TILES * GROUND_TILE;
pub const TRACK_LEVELS_MAX: usize = 8;

/// a terrain's tracks (Scene::set_ground_tracks)
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct GroundTracks {
    /// metres from texel to texel of the finest level, how many levels
    pub spacing: f64,
    pub levels: u32,
    /// the soil that comes out where it is worn (linear), how deep a rut looks (m)
    pub soil: [f32; 3],
    pub relief: f32,
}

impl GroundTracks {
    pub const fn new(spacing: f64, levels: u32) -> GroundTracks {
        GroundTracks { spacing, levels, soil: [0.16, 0.112, 0.068], relief: 0.05 }
    }

    /// metres a tile of a level is wide
    pub fn tile(&self, level: u32) -> f64 {
        GROUND_TILE as f64 * self.spacing * (1u64 << level) as f64
    }

    fn check(&self) -> Result<()> {
        let fine = self.spacing.is_finite() && self.spacing > 0.0 && (1..=TRACK_LEVELS_MAX as u32).contains(&self.levels) && self.soil.iter().all(|v| (0.0..=1.0).contains(v)) && (0.0..=1.0).contains(&self.relief);
        if fine { Ok(()) } else { Err(GpuError::Invalid("GroundTracks: a spacing above 0, 1 ..= 8 levels, a soil and a relief of 0 ..= 1")) }
    }
}

/// TerrainU's last part (terrain.wgsl)
pub(crate) const TRACK_WORDS: usize = 4 * (2 + 2 * TRACK_LEVELS_MAX + TRACK_LEVELS_MAX * TRACK_TILES * TRACK_TILES / 128);

struct Level {
    start: Option<[i64; 2]>,
    /// per place in the ring the tile that has something there
    held: Vec<Option<[i64; 2]>>,
}

/// a rectangle on its way up: its level, where in the texture, how large, its bytes in the stage, bytes a row
struct Coming {
    level: u32,
    at: [u32; 2],
    size: [u32; 2],
    from: u64,
    row: u32,
}

pub(crate) struct Tracks {
    pub desc: GroundTracks,
    pub on: bool,
    tex: Texture,
    pub view: TextureView,
    pub smp: Sampler,
    levels: Vec<Level>,
    coming: Vec<Coming>,
    waiting: Vec<u8>,
    stage: Vec<Option<Buffer>>,
}

impl Tracks {
    /// `desc` None: there are none (the bindings want something)
    pub(crate) fn new(dev: &Device, desc: Option<&GroundTracks>, frames: usize) -> Result<Tracks> {
        let d = match desc {
            Some(d) => {
                d.check()?;
                *d
            }
            None => GroundTracks::new(1.0, 1),
        };
        let on = desc.is_some();
        let (n, layers) = if on { (TRACK_SIZE as u32, d.levels) } else { (1, 1) };
        let tex = dev.create_texture(&TextureDesc { width: n, height: n, depth: 1, layers, mips: 1, format: Format::Rgba8Unorm, usage: TextureUsage::SAMPLED | TextureUsage::COPY_DST, cube: false })?;
        // (defined from the start: every later write goes from Sampled to Sampled.  What is in it does not matter before its tile is put)
        let zeros = vec![0u8; (n * n * 4) as usize];
        for layer in 0..layers {
            let r = TextureRegion { texture: &tex, mip: 0, origin: [0; 3], size: [n, n, 1], base_layer: layer, layers: 1 };
            dev.queue().write_texture(&r, &zeros, DataLayout::default(), Layout::Undefined, Layout::Sampled)?;
        }
        let view = tex.create_view(&ViewDesc { dim: ViewDim::D2Array, base_mip: 0, mips: 0, base_layer: 0, layers: 0 })?;
        let smp = dev.create_sampler(&SamplerDesc { address: [AddressMode::Repeat; 3], mip: Filter::Nearest, ..SamplerDesc::LINEAR })?;
        let levels = (0..d.levels).map(|_| Level { start: None, held: vec![None; TRACK_TILES * TRACK_TILES] }).collect();
        Ok(Tracks { desc: d, on, tex, view, smp, levels, coming: Vec::new(), waiting: Vec::new(), stage: (0..frames).map(|_| None).collect() })
    }

    fn place(&self, level: u32, tile: [i64; 2]) -> Result<([u32; 2], usize)> {
        if !self.on || level >= self.desc.levels {
            return Err(GpuError::Invalid("a tile of tracks: there are some (Scene::set_ground_tracks), a level of them"));
        }
        let m = TRACK_TILES as i64 - 1;
        let p = [(tile[0] & m) as u32, (tile[1] & m) as u32];
        Ok((p, p[1] as usize * TRACK_TILES + p[0] as usize))
    }

    pub(crate) fn start(&mut self, level: u32, start: [i64; 2]) -> Result<()> {
        self.place(level, start)?;
        let n = TRACK_TILES as i64;
        let l = &mut self.levels[level as usize];
        l.start = Some(start);
        for h in &mut l.held {
            if h.is_some_and(|t| t[0] < start[0] || t[1] < start[1] || t[0] >= start[0] + n || t[1] >= start[1] + n) {
                *h = None;
            }
        }
        Ok(())
    }

    pub(crate) fn clear(&mut self) {
        for l in &mut self.levels {
            l.held.fill(None);
        }
        self.coming.clear();
        self.waiting.clear();
    }

    pub(crate) fn put(&mut self, level: u32, tile: [i64; 2], at: [u32; 2], size: [u32; 2], texels: &[[u8; 4]]) -> Result<()> {
        let (p, i) = self.place(level, tile)?;
        let n = GROUND_TILE as u32;
        let fits = |k: usize| size[k] > 0 && at[k].checked_add(size[k]).is_some_and(|e| e <= n);
        if !fits(0) || !fits(1) || texels.len() != size[0] as usize * size[1] as usize {
            return Err(GpuError::Invalid("Scene::put_tracks: a rectangle within a tile, with its texels"));
        }
        let l = &mut self.levels[level as usize];
        let whole = size == [n, n];
        if l.held[i] != Some(tile) && !whole {
            return Err(GpuError::Invalid("Scene::put_tracks: the first of a tile is all of it"));
        }
        l.held[i] = Some(tile);
        // (WebGPU wants a row's bytes a multiple of 256)
        let row = (size[0] * 4).next_multiple_of(256);
        let from = self.waiting.len() as u64;
        self.waiting.resize(self.waiting.len() + (row * size[1]) as usize, 0);
        for (y, t) in texels.chunks_exact(size[0] as usize).enumerate() {
            let o = from as usize + y * row as usize;
            self.waiting[o..o + 4 * t.len()].copy_from_slice(bytes_of(t));
        }
        self.coming.push(Coming { level, at: [p[0] * n + at[0], p[1] * n + at[1]], size, from, row });
        Ok(())
    }

    /// Scene::prepare: what waits into this frame's stage
    pub(crate) fn upload(&mut self, dev: &Device, slot: usize) -> Result<u64> {
        if self.coming.is_empty() {
            return Ok(0);
        }
        let want = self.waiting.len() as u64;
        let s = &mut self.stage[slot];
        if s.as_ref().is_none_or(|b| b.size() < want) {
            *s = Some(dev.create_buffer(&BufferDesc { size: want.next_power_of_two().max(1 << 16), usage: BufferUsage::NONE, memory: MemoryKind::Upload })?);
        }
        if let Some(s) = s {
            s.write(0, &self.waiting)?;
        }
        Ok(want)
    }

    /// Renderer::record, before anything reads it
    pub(crate) fn copies<'a>(&'a self, e: &mut CommandEncoder<'a>, slot: usize) {
        let Some(s) = self.stage[slot].as_ref().filter(|_| !self.coming.is_empty()) else { return };
        e.texture_barrier(&self.tex, Layout::Sampled, Layout::CopyDst);
        let mut since = 0;
        for (k, c) in self.coming.iter().enumerate() {
            // (one that lies over an earlier one comes after it)
            let over = |b: &Coming| b.level == c.level && (0..2).all(|i| b.at[i] < c.at[i] + c.size[i] && c.at[i] < b.at[i] + b.size[i]);
            if self.coming[since..k].iter().any(over) {
                e.texture_barrier(&self.tex, Layout::CopyDst, Layout::Sampled);
                e.texture_barrier(&self.tex, Layout::Sampled, Layout::CopyDst);
                since = k;
            }
            let r = TextureRegion { texture: &self.tex, mip: 0, origin: [c.at[0], c.at[1], 0], size: [c.size[0], c.size[1], 1], base_layer: c.level, layers: 1 };
            e.copy_buffer_to_texture(s, DataLayout { offset: c.from, bytes_per_row: c.row, rows_per_image: 0 }, r);
        }
        e.texture_barrier(&self.tex, Layout::CopyDst, Layout::Sampled);
    }

    /// (Scene::submitted) they are there
    pub(crate) fn gone_up(&mut self) {
        self.coming.clear();
        self.waiting.clear();
    }

    pub(crate) fn gpu_bytes(&self) -> u64 {
        self.tex.width() as u64 * self.tex.height() as u64 * 4 * self.tex.layers() as u64
    }

    /// TerrainU's words from track_n on (o: the scene's origin)
    pub(crate) fn words(&self, o: V3) -> [u32; TRACK_WORDS] {
        let mut w = [0u32; TRACK_WORDS];
        let f = |v: f64| (v as f32).to_bits();
        let n = TRACK_TILES as i64;
        let any = self.on && self.levels.iter().any(|l| l.start.is_some() && l.held.iter().any(|h| h.is_some()));
        w[0] = if any { self.desc.levels } else { 0 };
        w[4..8].copy_from_slice(&[self.desc.soil[0].to_bits(), self.desc.soil[1].to_bits(), self.desc.soil[2].to_bits(), self.desc.relief.to_bits()]);
        for (k, l) in self.levels.iter().enumerate() {
            let Some(s) = l.start.filter(|_| self.on) else { continue };
            let je = self.desc.spacing * (1u64 << k) as f64;
            let tile = je * GROUND_TILE as f64;
            w[8 + 4 * k..12 + 4 * k].copy_from_slice(&[f(s[0] as f64 * tile - o[0]), f(s[1] as f64 * tile - o[2]), f(1.0 / je), f(je)]);
            let ring = [s[0] & (n - 1), s[1] & (n - 1)];
            let at = 8 + 4 * (TRACK_LEVELS_MAX + k);
            w[at..at + 4].copy_from_slice(&[f(ring[0] as f64 / n as f64), f(ring[1] as f64 / n as f64), ring[0] as u32, ring[1] as u32]);
            let at = 8 + 8 * TRACK_LEVELS_MAX;
            for (i, _) in l.held.iter().enumerate().filter(|h| h.1.is_some()) {
                let bit = k * TRACK_TILES * TRACK_TILES + i;
                w[at + bit / 32] |= 1 << (bit % 32);
            }
        }
        w
    }
}

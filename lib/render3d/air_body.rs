// air_body -- (GAME2, the region) clouds with a body: Clouds::body (air_body.wgsl, air_trace.wgsl; docs/RENDER3D.md "Wolken mit Körper").
//
//   CloudBody   what a scene chooses: how the clouds stand together, how high they grow against their width, the veil above them
//   map_level   the map of the clouds: 512 x 512 places of a square that comes again, how high the clouds stand over their base there, below 0 how
//               far beside one (it falls by 0.6 m a metre): heaps of domes set one after the other, large ones first, in groups and along the wind,
//               until they cover their share of the sky.  Made anew when the clouds change (10 to 30 ms)
//   shape       a tile of 3D noise, 128^3: round billows in three sizes, a soft swell (some 0.3 s, once a renderer)
//   Images      a scene's image of its clouds: this frame's, and two that take turns as the mean of the frames before
//
// A frame (Renderer::body_passes, before the composition): the rays into the small image, its mean with the frames before; the composition, the water and
// the anti-aliasing over time (body_moved) read that.  Barriers: the images go Undefined -> ColorTarget -> Sampled through their pass, each fully drawn.

use alloc::vec;
use alloc::vec::Vec;
use core::f64::consts::PI;

use gpu::*;

use crate::Renderer;
use crate::air::{Clouds, texture};
use crate::math;

/// (GAME2, the region) clouds with a body (Clouds::body): one sees them from below, from beside and from above, and flies through them.  Clouds::cover,
/// height (their flat base), thickness (how high the highest grow), size (how wide a large one is), shadow, light and drift count as for the plain layer,
/// sharpness does not.  They need no depth buffer of their own and stay calm with any anti-aliasing.  Made with `new` and changed field by field
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct CloudBody {
    /// another number, other clouds
    pub seed: u32,
    /// a side of the square after which they come again (m)
    pub tile: f32,
    /// 0 ..= 1: how much they gather in groups with clear sky between, how much in rows along `along` (radians from +x towards +z)
    pub groups: f32,
    pub rows: f32,
    pub along: f32,
    /// 0 ..= 1: how high they grow against their width (0: flat cakes, 1: towers)
    pub towers: f32,
    /// how large the heaps on them are (1; 0: smooth domes)
    pub heaps: f32,
    /// how fast light goes out in them (1/m), and how soft their edge is (m)
    pub dense: f32,
    pub soft: f32,
    /// 0 ..= 1: a veil of ice clouds high above, `veil_height` metres over the land
    pub veil: f32,
    pub veil_height: f32,
    /// how far they are seen (m)
    pub far: f32,
    /// metres added to their height everywhere: they grow, or (below 0) melt away, without other clouds coming; by so many metres they do so of themselves,
    /// up and down over some ten minutes (Scene::set_time)
    pub grown: f32,
    pub breath: f32,
    /// 0 ..= 1: grey curtains of rain under the heaviest of them
    pub rain: f32,
}

impl CloudBody {
    /// a summer's day's heaped clouds
    pub const fn new() -> CloudBody {
        CloudBody { seed: 1, tile: 48_000.0, groups: 0.6, rows: 0.35, along: 0.0, towers: 0.6, heaps: 1.0, dense: 0.045, soft: 34.0, veil: 0.0, veil_height: 8500.0, far: 70_000.0, grown: 0.0, breath: 0.0, rain: 0.0 }
    }

    pub(crate) fn fine(&self) -> bool {
        let part = |v: f32| (0.0..=1.0).contains(&v);
        (1000.0..=1.0e6).contains(&self.tile) && part(self.groups) && part(self.rows) && self.along.is_finite() && part(self.towers) && (0.0..=3.0).contains(&self.heaps)
            && (0.0..=1.0).contains(&self.dense) && (1.0..=1000.0).contains(&self.soft) && part(self.veil) && (100.0..=30_000.0).contains(&self.veil_height) && (1000.0..=200_000.0).contains(&self.far)
            && self.grown.abs() <= 10_000.0 && self.breath.abs() <= 10_000.0 && part(self.rain)
    }
}

impl Default for CloudBody {
    fn default() -> CloudBody {
        CloudBody::new()
    }
}

/// a side of the map and of the noise's tile
pub(crate) const MAP: usize = 512;
const SHAPE: usize = 128;
/// the map beside a cloud falls by so many metres a metre (air_body.wgsl strides by it)
const FALL: f32 = 0.6;

/// a small generator (the same numbers everywhere)
struct Dice(u32);

impl Dice {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(0x915F_77F5).wrapping_add(0x6C8E_9CF5);
        let mut h = self.0;
        h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
        h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
        h ^= h >> 15;
        (h >> 8) as f32 * (1.0 / 16_777_216.0)
    }
}

/// what the map depends on
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct MapKey {
    cover: f32,
    thickness: f32,
    size: f32,
    body: CloudBody,
}

impl MapKey {
    pub(crate) fn of(c: &Clouds, b: &CloudBody) -> MapKey {
        // (what the shader takes for itself does not make a new map)
        MapKey { cover: c.cover, thickness: c.thickness, size: c.size, body: CloudBody { heaps: 0.0, dense: 0.0, soft: 1.0, veil: 0.0, veil_height: 0.0, far: 0.0, grown: 0.0, breath: 0.0, rain: 0.0, ..*b } }
    }
}

/// a soft noise that comes again after `n` cells, 0 ..= 1, at x, y in 0 ..= 1 (its own lattice from the generator)
struct Swell {
    n: usize,
    v: Vec<f32>,
}

impl Swell {
    fn new(n: usize, dice: &mut Dice) -> Swell {
        Swell { n, v: (0..n * n).map(|_| dice.next()).collect() }
    }

    fn at(&self, x: f32, y: f32) -> f32 {
        let n = self.n as f32;
        let (x, y) = ((x - floor(x)) * n, (y - floor(y)) * n);
        let (i, j) = ((x as usize).min(self.n - 1), (y as usize).min(self.n - 1));
        let s = |f: f32| f * f * (3.0 - 2.0 * f);
        let (u, v) = (s(x - i as f32), s(y - j as f32));
        let at = |i: usize, j: usize| self.v[(j % self.n) * self.n + i % self.n];
        let (a, b) = (at(i, j) + (at(i + 1, j) - at(i, j)) * u, at(i, j + 1) + (at(i + 1, j + 1) - at(i, j + 1)) * u);
        a + (b - a) * v
    }
}

fn floor(x: f32) -> f32 {
    math::floor(x as f64) as f32
}

fn root(x: f32) -> f32 {
    math::sqrt(x.max(0.0) as f64) as f32
}

/// the map's texels: x the height (0.5: the base, 1: Clouds::thickness over it, 0 as far under it), y how heavy the cloud is, z how much veil there is, w how flat it lies
pub(crate) fn map_level(k: &MapKey) -> Vec<u8> {
    let b = &k.body;
    let n = MAP as i32;
    let texel = b.tile / MAP as f32;
    let mut top = vec![-k.thickness; MAP * MAP];
    let mut heavy = vec![0.0f32; MAP * MAP];
    let mut dice = Dice(b.seed.wrapping_mul(0x9E37_79B1) ^ 0x5EED);
    let (wide, small, bend) = (Swell::new(4, &mut dice), Swell::new(9, &mut dice), Swell::new(5, &mut dice));
    let veil = [Swell::new(3, &mut dice), Swell::new(8, &mut dice)];
    let (sn, cs) = math::sincos(b.along as f64);
    let (sn, cs) = (sn as f32, cs as f32);
    // rows some three clouds apart: as many whole ones as fit the square in either direction, so that it comes again
    let per = (b.tile / (3.4 * k.size.max(200.0))).max(1.0);
    let (ra, rb) = (floor(-sn * per + 0.5), floor(cs * per + 0.5));
    let liking = |x: f32, y: f32| {
        let g = 0.62 * wide.at(x, y) + 0.38 * small.at(x, y);
        let g = ((g - 0.36) * 3.4).clamp(0.0, 1.0);
        let phase = x * ra + y * rb + 0.55 * bend.at(x, y);
        let w = phase - floor(phase);
        let r = 1.0 - (2.0 * w - 1.0).abs();
        let r = ((r - 0.30) * 2.4).clamp(0.0, 1.0);
        (1.0 - b.groups * (1.0 - g)) * (1.0 - b.rows * (1.0 - r))
    };
    let want = (k.cover.clamp(0.0, 1.0) * (MAP * MAP) as f32) as usize;
    let mut covered = 0usize;
    // a dome at (x, y) in texels, r its radius in metres, h its height
    let dome = |top: &mut Vec<f32>, heavy: &mut Vec<f32>, covered: &mut usize, x: f32, y: f32, r: f32, h: f32, weight: f32| {
        let reach = ((r + k.thickness / FALL).min(r + 1600.0) / texel) as i32 + 2;
        let reach = reach.min(n / 2 - 1);
        let (ci, cj) = (floor(x) as i32, floor(y) as i32);
        for j in cj - reach..=cj + reach {
            for i in ci - reach..=ci + reach {
                let (dx, dy) = ((i as f32 + 0.5 - x) * texel, (j as f32 + 0.5 - y) * texel);
                let d = root(dx * dx + dy * dy);
                let v = if d < r { h * root(1.0 - (d / r) * (d / r)) } else { -(d - r) * FALL };
                let at = (j.rem_euclid(n) * n + i.rem_euclid(n)) as usize;
                if v > top[at] {
                    *covered += (top[at] <= 0.0 && v > 0.0) as usize;
                    top[at] = v;
                }
                if d < r {
                    let c = weight * (1.0 - (d / r) * (d / r));
                    heavy[at] = heavy[at].max(c);
                }
            }
        }
    };
    // ---- the clouds: large ones first, then ever smaller; each a few domes that lean on each other
    let mut tries = 0u32;
    let least = 1.1 * texel;
    while covered < want && tries < 60_000 {
        tries += 1;
        let (x, y) = (dice.next(), dice.next());
        let like = liking(x, y);
        if dice.next() * 1.02 > like * like + 0.02 {
            continue;
        }
        // (as in the sky: many small, few large; the large where they like to be)
        let u = dice.next();
        let t = 1.0 - 0.75 * (tries as f32 / 900.0).min(1.0);
        let r = (0.5 * k.size * (0.20 + 0.95 * u * u * like) * (0.45 + 0.75 * t)).max(least);
        let steep = 0.45 + 0.95 * b.towers;
        let high = (r * steep * (0.7 + 0.6 * dice.next())).min(k.thickness * (0.50 + 0.42 * dice.next()));
        let weight = ((high / k.thickness.max(1.0)) * 1.2).min(1.0);
        let (x, y) = (x * MAP as f32, y * MAP as f32);
        dome(&mut top, &mut heavy, &mut covered, x, y, r, high, weight);
        let more = 2 + (dice.next() * 5.0) as u32;
        for _ in 0..more {
            let (s, c) = math::sincos(dice.next() as f64 * 2.0 * PI);
            // (longer along the wind)
            let (a, q) = (c as f32 * (1.0 + 0.8 * b.rows), s as f32);
            let off = r * (0.55 + 0.55 * dice.next()) / texel;
            let size = r * (0.38 + 0.40 * dice.next());
            if size < least {
                continue;
            }
            dome(&mut top, &mut heavy, &mut covered, x + (a * cs - q * sn) * off, y + (a * sn + q * cs) * off, size, (high * (0.35 + 0.60 * dice.next())).min(1.35 * steep * size), weight * 0.7);
        }
    }
    // ---- bent, so that no dome stays round, and uneven: some of it stands higher, some lower
    let scale = |m: f32| ((b.tile / m) as usize).clamp(3, MAP / 3);
    let bends = [Swell::new(scale(1500.0), &mut dice), Swell::new(scale(1500.0), &mut dice), Swell::new(scale(620.0), &mut dice), Swell::new(scale(620.0), &mut dice)];
    let uneven = [Swell::new(scale(900.0), &mut dice), Swell::new(scale(380.0), &mut dice)];
    let mut high = vec![0.0f32; MAP * MAP];
    for (i, o) in high.iter_mut().enumerate() {
        let (x, y) = ((i % MAP) as f32 / MAP as f32, (i / MAP) as f32 / MAP as f32);
        let by = |k: usize| ((bends[k].at(x, y) - 0.5) * 560.0 + (bends[k + 2].at(x, y) - 0.5) * 260.0) / texel;
        let (u, w) = ((i % MAP) as f32 + by(0), (i / MAP) as f32 + by(1));
        let (iu, iw) = (floor(u), floor(w));
        let at = |a: i32, c: i32| top[((iw as i32 + c).rem_euclid(n) * n + (iu as i32 + a).rem_euclid(n)) as usize];
        let (a, c) = (at(0, 0) + (at(1, 0) - at(0, 0)) * (u - iu), at(0, 1) + (at(1, 1) - at(0, 1)) * (u - iu));
        let mut t = a + (c - a) * (w - iw);
        if t > 0.0 {
            t *= 0.70 + 0.42 * uneven[0].at(x, y) + 0.22 * uneven[1].at(x, y);
        }
        *o = t;
    }
    let mut px = vec![0u8; MAP * MAP * 4];
    for (i, p) in px.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i % MAP) as f32 / MAP as f32, (i / MAP) as f32 / MAP as f32);
        // (half a step of 8 bits up or down by chance: no terraces)
        let v = 0.5 + 0.5 * high[i] / k.thickness.max(1.0) + (dice.next() - 0.5) / 255.0;
        // how steep it is there, over two texels
        let at = |a: usize, c: usize| high[((i / MAP + c) % MAP) * MAP + (i + a) % MAP];
        let (gx, gy) = ((at(1, 0) - at(MAP - 1, 0)) / (2.0 * texel), (at(0, 1) - at(0, MAP - 1)) / (2.0 * texel));
        let flat = 1.0 / root(1.0 + gx * gx + gy * gy);
        let z = 0.65 * veil[0].at(x, y) + 0.35 * veil[1].at(x, y);
        p.copy_from_slice(&[(v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8, (heavy[i].clamp(0.0, 1.0) * 255.0 + 0.5) as u8, (z.clamp(0.0, 1.0) * 255.0 + 0.5) as u8, (flat * 255.0 + 0.5) as u8]);
    }
    px
}

/// the billows: 1 at the middles of round heaps, falling to the creases between them (Worley's noise turned over): cells a side, over SHAPE^3
fn billows(cells: usize, dice: &mut Dice) -> Vec<f32> {
    const N: i32 = SHAPE as i32;
    let cell = SHAPE as f32 / cells as f32;
    let mut far = vec![9.0f32; SHAPE * SHAPE * SHAPE];
    let reach = (1.35 * cell) as i32 + 1;
    for z in 0..cells {
        for y in 0..cells {
            for x in 0..cells {
                let p = [x, y, z].map(|c| (c as f32 + 0.08 + 0.84 * dice.next()) * cell);
                let c = p.map(|v| v as i32);
                for k in c[2] - reach..=c[2] + reach {
                    let dz = (k as f32 + 0.5 - p[2]) / cell;
                    for j in c[1] - reach..=c[1] + reach {
                        let dy = (j as f32 + 0.5 - p[1]) / cell;
                        let base = dz * dz + dy * dy;
                        if base > 1.9 {
                            continue;
                        }
                        let row = ((k.rem_euclid(N) * N + j.rem_euclid(N)) * N) as usize;
                        let row = &mut far[row..row + SHAPE];
                        // (the row in up to three pieces: each inside the tile)
                        let (mut i, end) = (c[0] - reach, c[0] + reach + 1);
                        while i < end {
                            let from = i.rem_euclid(N);
                            let len = (N - from).min(end - i);
                            for (q, v) in row[from as usize..(from + len) as usize].iter_mut().enumerate() {
                                let dx = ((i + q as i32) as f32 + 0.5 - p[0]) / cell;
                                let d = base + dx * dx;
                                *v = if d < *v { d } else { *v };
                            }
                            i += len;
                        }
                    }
                }
            }
        }
    }
    for v in &mut far {
        *v = 1.0 - v.min(1.0);
    }
    far
}

/// a soft noise over SHAPE^3: values of a lattice of `cells` a side, smooth between them
fn swell(cells: usize, dice: &mut Dice) -> Vec<f32> {
    let v: Vec<f32> = (0..cells * cells * cells).map(|_| dice.next()).collect();
    let axis: Vec<(usize, usize, f32)> = (0..SHAPE)
        .map(|i| {
            let x = (i as f32 + 0.5) * cells as f32 / SHAPE as f32;
            let k = x as usize;
            let f = x - k as f32;
            (k % cells, (k + 1) % cells, f * f * (3.0 - 2.0 * f))
        })
        .collect();
    let mut out = Vec::with_capacity(SHAPE * SHAPE * SHAPE);
    for &(z0, z1, fz) in &axis {
        for &(y0, y1, fy) in &axis {
            let line = |x: usize| {
                let at = |y: usize, z: usize| v[(z * cells + y) * cells + x];
                let a = at(y0, z0) + (at(y1, z0) - at(y0, z0)) * fy;
                let b = at(y0, z1) + (at(y1, z1) - at(y0, z1)) * fy;
                a + (b - a) * fz
            };
            for &(x0, x1, fx) in &axis {
                let (a, b) = (line(x0), line(x1));
                out.push(a + (b - a) * fx);
            }
        }
    }
    out
}

/// the tile of 3D noise with its mips
fn shape_levels() -> Vec<Vec<u8>> {
    let mut dice = Dice(77);
    let mix = |parts: &[(Vec<f32>, f32)]| -> Vec<f32> {
        let mut out = vec![0.0f32; SHAPE * SHAPE * SHAPE];
        for (p, w) in parts {
            for (o, v) in out.iter_mut().zip(p) {
                *o += v * w;
            }
        }
        // (their mean at 0.5, two and a half deviations from 0 to 1)
        let n = out.len() as f64;
        let mean = out.iter().map(|v| *v as f64).sum::<f64>() / n;
        let var = out.iter().map(|v| (*v as f64 - mean) * (*v as f64 - mean)).sum::<f64>() / n;
        let k = 0.2 / math::sqrt(var.max(1e-9));
        for v in &mut out {
            *v = (0.5 + (*v as f64 - mean) * k).clamp(0.0, 1.0) as f32;
        }
        out
    };
    let x = mix(&[(billows(4, &mut dice), 1.0)]);
    let y = mix(&[(billows(9, &mut dice), 1.0)]);
    let z = mix(&[(swell(3, &mut dice), 0.6), (swell(7, &mut dice), 0.4)]);
    let w = mix(&[(billows(20, &mut dice), 1.0)]);
    let mut px = Vec::with_capacity(SHAPE * SHAPE * SHAPE * 4);
    for i in 0..SHAPE * SHAPE * SHAPE {
        px.extend_from_slice(&[x[i], y[i], z[i], w[i]].map(|v| (v * 255.0 + 0.5) as u8));
    }
    let mut out = vec![px];
    let mut n = SHAPE;
    while n > 1 {
        let Some(fine) = out.last() else { break };
        let h = n / 2;
        let mut next = Vec::with_capacity(h * h * h * 4);
        for z in 0..h {
            for y in 0..h {
                for x in 0..h {
                    for k in 0..4 {
                        let mut sum = 4u32;
                        for q in 0..8 {
                            sum += fine[(((2 * z + (q >> 2)) * n + 2 * y + ((q >> 1) & 1)) * n + 2 * x + (q & 1)) * 4 + k] as u32;
                        }
                        next.push((sum / 8) as u8);
                    }
                }
            }
        }
        out.push(next);
        n = h;
    }
    out
}

/// a 3D texture of these levels, in Layout::Sampled
fn texture3(dev: &Device, levels: &[Vec<u8>], n: u32) -> Result<Texture> {
    let t = dev.create_texture(&TextureDesc { depth: n, mips: levels.len() as u32, ..TextureDesc::d2(n, n, Format::Rgba8Unorm, TextureUsage::COPY_DST | TextureUsage::SAMPLED) })?;
    for (k, l) in levels.iter().enumerate() {
        dev.queue().write_texture(&TextureRegion::mip(&t, k as u32), l, DataLayout::default(), Layout::Undefined, Layout::Sampled)?;
    }
    Ok(t)
}

/// the renderer's part: the shape (a stand-in until a scene has such clouds), what stands for a scene's image without them
pub(crate) struct Shared {
    pub shape: Texture,
    pub made: bool,
    pub none: Texture,
    /// the clouds whose map lies in the noise's second layer
    pub map: Option<MapKey>,
}

impl Shared {
    pub(crate) fn new(dev: &Device) -> Result<Shared> {
        Ok(Shared { shape: texture3(dev, &[vec![0; 2 * 2 * 2 * 4]], 2)?, made: false, none: texture(dev, &[vec![0; 4]], 1, 1, Format::Rgba8Unorm)?, map: None })
    }

    /// the real shape
    pub(crate) fn make(&mut self, dev: &Device) -> Result<()> {
        if !self.made {
            self.shape = texture3(dev, &shape_levels(), SHAPE as u32)?;
            self.made = true;
        }
        Ok(())
    }
}

const COLOR: Format = Format::Rgba16Float;
/// how many frames the clouds' mean holds
pub(crate) const FRAMES: f64 = 20.0;

/// the pipelines of the clouds' image
pub(crate) struct Post {
    layout: BindGroupLayout,
    trace: RenderPipeline,
    resolve: RenderPipeline,
    moved: RenderPipeline,
}

#[cfg(not(target_arch = "wasm32"))]
fn modules(dev: &Device) -> Result<[ShaderModule; 3]> {
    let m = |w: &[u32]| ShaderModule::from_spirv(dev, w);
    Ok([m(crate::FS_BODY_TRACE_SPV)?, m(crate::FS_BODY_RESOLVE_SPV)?, m(crate::FS_BODY_MOVED_SPV)?])
}

#[cfg(target_arch = "wasm32")]
fn modules(dev: &Device) -> Result<[ShaderModule; 3]> {
    let m = ShaderModule::from_wgsl(dev, crate::AIR_WGSL)?;
    Ok([m.clone(), m.clone(), m])
}

impl Post {
    /// depth, pass: the layouts of group 0 (the depth buffer) and 1 of the air's passes
    pub(crate) fn new(dev: &Device, vs_full: &ShaderModule, depth: &BindGroupLayout, pass: &BindGroupLayout) -> Result<Post> {
        let m = modules(dev)?;
        let b = |binding| Binding { binding, kind: BindingKind::Texture, stages: Stages::FRAGMENT };
        let layout = dev.create_bind_group_layout(&[b(0), b(1)])?;
        let two = dev.create_pipeline_layout(&PipelineLayoutDesc { groups: &[depth, pass], push_constants: 0 })?;
        let three = dev.create_pipeline_layout(&PipelineLayoutDesc { groups: &[depth, pass, &layout], push_constants: 0 })?;
        let plain = |format| ColorTarget { format, blend: None, write_mask: 0xF };
        let pipe = |layout: &PipelineLayout, k: usize, entry: &'static str, targets: &[ColorTarget]| dev.create_render_pipeline(&RenderPipelineDesc {
            layout,
            vertex: ShaderStage::new(vs_full, crate::look::HDR_ENTRIES[0]),
            fragment: Some(ShaderStage::new(&m[k], entry)),
            buffers: &[],
            topology: Topology::Triangles,
            cull: Cull::None,
            front_cw: false,
            targets,
            depth: None,
        });
        let trace = pipe(&two, 0, "fs_body_trace", &[plain(COLOR), plain(COLOR)])?;
        let resolve = pipe(&three, 1, "fs_body_resolve", &[plain(COLOR), plain(COLOR)])?;
        let moved = pipe(&three, 2, "fs_body_moved", &[plain(crate::temporal::MOTION)])?;
        Ok(Post { layout, trace, resolve, moved })
    }
}

/// a scene's image of its clouds
pub(crate) struct Images {
    pub size: (u32, u32),
    pub now: [Texture; 2],
    pub mean: [[Texture; 2]; 2],
    g_now: BindGroup,
    /// group 2 with either mean
    g_mean: [BindGroup; 2],
}

impl Images {
    pub(crate) fn new(dev: &Device, p: &Post, size: (u32, u32)) -> Result<Images> {
        let pair = || -> Result<[Texture; 2]> {
            let t = || dev.create_texture(&TextureDesc::d2(size.0, size.1, COLOR, TextureUsage::COLOR_TARGET | TextureUsage::SAMPLED));
            Ok([t()?, t()?])
        };
        let now = pair()?;
        let group = |t: &[Texture; 2]| dev.create_bind_group(&BindGroupDesc { layout: &p.layout, entries: &[BindEntry { binding: 0, resource: Resource::Texture(t[0].view()) },
                                                                                                          BindEntry { binding: 1, resource: Resource::Texture(t[1].view()) }] });
        let mean = [pair()?, pair()?];
        let (g_now, g_mean) = (group(&now)?, [group(&mean[0])?, group(&mean[1])?]);
        Ok(Images { size, now, mean, g_now, g_mean })
    }
}

impl Renderer {
    /// (record_hdr, before the composition; the depth buffer is in Layout::Sampled) the clouds' image of this frame.  depth: group 0; before: group 1 with the
    /// mean of the frames before (or with nothing, for a first frame)
    pub(crate) fn body_passes<'a>(&'a self, e: &mut CommandEncoder<'a>, p: &'a Post, i: &'a Images, to: usize, depth: &'a BindGroup, plain: &'a BindGroup, before: &'a BindGroup) {
        let at = |t: &'a Texture| ColorAttachment { view: t.view(), load: Load::Discard, clear: [0.0; 4], store: true, before: Layout::Undefined, after: Layout::Sampled };
        e.begin_render(&RenderPassDesc { color: &[at(&i.now[0]), at(&i.now[1])], depth: None });
        e.set_render_pipeline(&p.trace);
        e.set_bind_group(0, depth);
        e.set_bind_group(1, plain);
        e.draw(3, 1, 0, 0);
        e.end_render();
        e.begin_render(&RenderPassDesc { color: &[at(&i.mean[to][0]), at(&i.mean[to][1])], depth: None });
        e.set_render_pipeline(&p.resolve);
        e.set_bind_group(0, depth);
        e.set_bind_group(1, before);
        e.set_bind_group(2, &i.g_now);
        e.draw(3, 1, 0, 0);
        e.end_render();
    }

    /// (temporal.rs, inside the pass into the motion image) where the clouds were in the last frame, what they have uncovered since; last: which mean is that frame's
    pub(crate) fn body_moved<'a>(&'a self, e: &mut CommandEncoder<'a>, p: &'a Post, i: &'a Images, last: usize, depth: &'a BindGroup, pass: &'a BindGroup) {
        e.set_render_pipeline(&p.moved);
        e.set_bind_group(0, depth);
        e.set_bind_group(1, pass);
        e.set_bind_group(2, &i.g_mean[last]);
        e.draw(3, 1, 0, 0);
    }
}

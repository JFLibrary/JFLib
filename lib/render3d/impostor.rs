// impostor -- (GAME2 wave 4b) impostors: a mesh (or the parts of a tree) baked into pictures from a hemisphere of directions,
// drawn far away as one quad facing the camera (draw.wgsl vs_impostor, the fragment shaders after it; docs/RENDER3D.md
// "Impostoren").
//
//   bake(&parts, frames, size)        on the CPU: frames x frames pictures of `size` texels on a hemi-octahedral grid of
//                                     directions (the upper hemisphere: a tree is seen from the side and above), each an
//                                     orthographic view of the parts' sphere along its direction: albedo (sRGB, alpha the
//                                     coverage of 2 x 2 samples per texel), normals in the parts' frame (0 ..= 1; alpha the
//                                     depth), MASK parts with their holes; empty texels take the colour of the nearest covered
//                                     ones (bilinear filtering at an edge fetches no black)
//   bake_fine(&parts, frames, size, samples)   (the region's trees) the same with finer samples and depths everywhere, for
//                                     Renderer::add_impostor_deep
//   ImpostorBake::levels(compressed)  its atlases' mip levels, encoded: the slow part of add_impostor, on any thread
//   Renderer::add_impostor(&bake)     both atlases as textures, a quad of four vertices carrying the impostor (lib.rs): a mesh
//                                     like any other for instances and detail levels (the last level of a tree), its lists
//                                     drawn by the impostor pipelines
//
// The directions: a point p of the square -1 ..= 1 is the direction (a, 1 - |a| - |b|, b) normalized with a = (p.x + p.y) / 2,
// b = (p.x - p.y) / 2; frame (i, j) is p = (i, j) / (frames - 1) * 2 - 1.  A frame's camera looks along -d with right =
// normalize(y x d) (x x d for d along y) and up = d x right; a point q (relative to the centre, in units of the radius) is at
// (q.right, -q.up) / 2 + 1/2 of the frame's picture (rows from the top).  The shaders use the same conventions.
// Deterministic: + - * / and square roots in f32 and f64, the same bytes on every target.

use alloc::vec;
use alloc::vec::Vec;

use crate::math;
use crate::texture::{Srgb, TexelFormat, TextureData, TextureLevels, mip_chain, rgba_to_bc7};

/// a part of what an impostor shows: triangles with normals and uv in the parts' common frame, its colour (linear RGBA) times
/// an optional texture (RGBA, sRGB colour, repeating, sampled nearest), below `alpha_cutoff` a hole (MASK)
pub struct ImpostorPart<'a> {
    pub positions: &'a [[f32; 3]],
    pub normals: &'a [[f32; 3]],
    pub uvs: &'a [[f32; 2]],
    pub indices: &'a [u32],
    pub base_color: [f32; 4],
    pub texture: Option<TextureData<'a>>,
    pub alpha_cutoff: Option<f32>,
}

/// the baked pictures of an impostor (bake): `frames` x `frames` pictures of `size` texels in two square atlases of
/// frames * size texels (rows from the top, 4 bytes a texel), the sphere they show (centre and radius in the parts' frame)
#[derive(Clone, Debug, PartialEq)]
pub struct ImpostorBake {
    pub frames: u32,
    pub size: u32,
    /// sRGB colour, alpha the coverage
    pub albedo: Vec<u8>,
    /// the normal in the parts' frame as n / 2 + 1/2, alpha the depth toward the camera (0 the far side of the sphere, 1 the near)
    pub normal: Vec<u8>,
    pub center: [f32; 3],
    pub radius: f32,
}

impl ImpostorBake {
    /// the side of the atlases in texels
    pub fn atlas(&self) -> u32 {
        self.frames * self.size
    }

    /// (GAME2, the region's woods) how broad what it shows is at most, seen from any side (a share of the radius to each side of the middle, two
    /// texels more; 1 for a bake without its texels): a tree is a post, not a ball, and an impostor's quad is no broader than that
    pub fn broad(&self) -> f32 {
        let (n, s) = (self.atlas() as usize, self.size as usize);
        if self.albedo.len() < n * n * 4 {
            return 1.0;
        }
        let mut far = 0usize;
        for y in 0..n {
            for x in 0..n {
                if self.albedo[(y * n + x) * 4 + 3] > 0 {
                    // (texels from the frame's middle column, its far side with it)
                    let (a, m) = (x % s, s / 2);
                    far = far.max(if a >= m { a + 1 - m } else { m - a });
                }
            }
        }
        ((far + 2) as f32 / (0.5 * s as f32)).min(1.0)
    }

    /// (GAME2, the terrain wave) the atlases with their mip levels as add_impostor uploads them, `compressed` for a renderer whose texture
    /// arrays are BC7 (Renderer::compressed_textures): the slow part of adding an impostor, without a renderer, so on any thread
    /// (Renderer::add_impostor_ready takes them).  None when the atlases are too short
    pub fn levels(&self, compressed: bool) -> Option<ImpostorLevels> {
        let n = self.atlas();
        let of = |rgba: &[u8], srgb: bool| -> Option<Vec<Vec<u8>>> {
            let mut l = mip_chain(&TextureData { width: n, height: n, rgba, srgb, nearest: false });
            if l.is_empty() {
                return None;
            }
            let size = 1u32 << (l.len() - 1);
            if compressed {
                for (k, x) in l.iter_mut().enumerate() {
                    *x = rgba_to_bc7(x, (size >> k).max(1), img_dds::BCQ_FAST)?;
                }
            }
            Some(l)
        };
        let (albedo, normal) = (of(&self.albedo, true)?, of(&self.normal, false)?);
        let format = if compressed { TexelFormat::Bc7 } else { TexelFormat::Rgba8 };
        Some(ImpostorLevels { size: 1 << (albedo.len() - 1), broad: self.broad(), format, albedo, normal })
    }
}

/// (GAME2, the terrain wave) an impostor's two atlases with every mip level (ImpostorBake::levels)
#[derive(Clone, Debug, PartialEq)]
pub struct ImpostorLevels {
    /// the side of level 0 in texels: a texture class's size
    pub size: u32,
    /// how broad what it shows is (ImpostorBake::broad)
    pub broad: f32,
    pub format: TexelFormat,
    pub albedo: Vec<Vec<u8>>,
    pub normal: Vec<Vec<u8>>,
}

impl ImpostorLevels {
    /// one atlas as Renderer::add_texture_levels takes it
    pub(crate) fn with<R>(&self, srgb: bool, f: impl FnOnce(&TextureLevels) -> R) -> R {
        let l: Vec<&[u8]> = if srgb { &self.albedo } else { &self.normal }.iter().map(|x| &x[..]).collect();
        f(&TextureLevels { size: self.size, format: self.format, srgb, levels: &l })
    }
}

/// the most frames a side and texels a frame (an atlas of at most 2048 texels: render3d's largest class)
pub const IMPOSTOR_ATLAS_MAX: u32 = 2048;

type V3 = [f64; 3];

/// the direction of a point of the square (see the module header)
pub fn hemi_oct_dir(px: f64, py: f64) -> [f64; 3] {
    let a = 0.5 * (px + py);
    let b = 0.5 * (px - py);
    math::norm([a, 1.0 - a.abs() - b.abs(), b])
}

/// a frame's camera: (right, up) across its direction d
pub fn frame_axes(d: V3) -> (V3, V3) {
    let up0 = if d[1].abs() > 0.999 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let right = math::norm(math::cross(up0, d));
    (right, math::cross(d, right))
}

/// the direction of frame (i, j) of `frames` a side
pub fn frame_dir(i: u32, j: u32, frames: u32) -> V3 {
    let n = (frames.max(2) - 1) as f64;
    hemi_oct_dir(i as f64 / n * 2.0 - 1.0, j as f64 / n * 2.0 - 1.0)
}

/// a sample of a part's colour: the texture (nearest, repeating) times the colour, linear; its alpha
fn shade_sample(p: &ImpostorPart, uv: [f64; 2], srgb: &Srgb) -> [f32; 4] {
    let mut c = p.base_color;
    if let Some(t) = &p.texture {
        if t.width > 0 && t.height > 0 && t.rgba.len() >= (t.width * t.height * 4) as usize {
            let wrap = |u: f64, n: u32| -> usize {
                let x = math::floor(u * n as f64) as i64;
                x.rem_euclid(n as i64) as usize
            };
            let (x, y) = (wrap(uv[0], t.width), wrap(uv[1], t.height));
            let k = (y * t.width as usize + x) * 4;
            let px = &t.rgba[k..k + 4];
            let lin = |b: u8| if t.srgb { srgb.decode[b as usize] } else { b as f32 / 255.0 };
            c = [c[0] * lin(px[0]), c[1] * lin(px[1]), c[2] * lin(px[2]), c[3] * px[3] as f32 / 255.0];
        }
    }
    c
}

/// the impostor of `parts`: `frames` x `frames` pictures of `size` texels (frames 2 ..= 32, frames * size at most
/// IMPOSTOR_ATLAS_MAX, size at least 8); None for nothing to bake (no triangles) or sizes out of range
pub fn bake(parts: &[ImpostorPart], frames: u32, size: u32) -> Option<ImpostorBake> {
    if !(2..=32).contains(&frames) || size < 8 || frames * size > IMPOSTOR_ATLAS_MAX {
        return None;
    }
    // the sphere: around the middle of the box, as far as the farthest vertex (as add_mesh's)
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    let mut any = false;
    for p in parts {
        for &i in p.indices {
            let v = p.positions.get(i as usize)?;
            any = true;
            for k in 0..3 {
                lo[k] = lo[k].min(v[k] as f64);
                hi[k] = hi[k].max(v[k] as f64);
            }
        }
    }
    if !any {
        return None;
    }
    let c = [0.5 * (lo[0] + hi[0]), 0.5 * (lo[1] + hi[1]), 0.5 * (lo[2] + hi[2])];
    let mut r2 = 0.0f64;
    for p in parts {
        for &i in p.indices {
            let v = p.positions[i as usize];
            let d = math::sub([v[0] as f64, v[1] as f64, v[2] as f64], c);
            r2 = r2.max(math::dot(d, d));
        }
    }
    // (a little larger: the outermost texels stay empty, bilinear filtering at the frame's edge fetches no neighbour)
    let radius = math::sqrt(r2) * 1.02 + 1e-9;
    let srgb = Srgb::new();
    let n = frames * size;
    let mut albedo = vec![0u8; (n * n * 4) as usize];
    let mut normal = vec![0u8; (n * n * 4) as usize];
    // per frame: 2 x 2 samples a texel, depth (larger: nearer the camera), colour, normal
    let ss = (size * 2) as usize;
    let mut depth = vec![f64::NEG_INFINITY; ss * ss];
    let mut col = vec![[0.0f32; 4]; ss * ss];
    let mut nrm = vec![[0.0f64; 3]; ss * ss];
    for fj in 0..frames {
        for fi in 0..frames {
            let d = frame_dir(fi, fj, frames);
            let (right, up) = frame_axes(d);
            depth.iter_mut().for_each(|x| *x = f64::NEG_INFINITY);
            // a point to the sample grid: x along right, y down along -up, z toward the camera
            let to = |v: [f32; 3]| -> V3 {
                let q = math::mul(math::sub([v[0] as f64, v[1] as f64, v[2] as f64], c), 1.0 / radius);
                [(math::dot(q, right) * 0.5 + 0.5) * ss as f64, (-math::dot(q, up) * 0.5 + 0.5) * ss as f64, math::dot(q, d)]
            };
            for p in parts {
                for t in p.indices.chunks_exact(3) {
                    let (a, b, e) = (t[0] as usize, t[1] as usize, t[2] as usize);
                    let (pa, pb, pc) = (to(p.positions[a]), to(p.positions[b]), to(p.positions[e]));
                    let area = (pb[0] - pa[0]) * (pc[1] - pa[1]) - (pb[1] - pa[1]) * (pc[0] - pa[0]);
                    if area.abs() < 1e-12 {
                        continue;
                    }
                    let x0 = math::floor(pa[0].min(pb[0]).min(pc[0])).max(0.0) as usize;
                    let x1 = (math::floor(pa[0].max(pb[0]).max(pc[0])) as i64).min(ss as i64 - 1);
                    let y0 = math::floor(pa[1].min(pb[1]).min(pc[1])).max(0.0) as usize;
                    let y1 = (math::floor(pa[1].max(pb[1]).max(pc[1])) as i64).min(ss as i64 - 1);
                    if x1 < 0 || y1 < 0 {
                        continue;
                    }
                    for y in y0..=y1 as usize {
                        for x in x0..=x1 as usize {
                            let (sx, sy) = (x as f64 + 0.5, y as f64 + 0.5);
                            // barycentric weights (either winding: both sides seen)
                            let w0 = ((pb[0] - sx) * (pc[1] - sy) - (pb[1] - sy) * (pc[0] - sx)) / area;
                            let w1 = ((pc[0] - sx) * (pa[1] - sy) - (pc[1] - sy) * (pa[0] - sx)) / area;
                            let w2 = 1.0 - w0 - w1;
                            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                                continue;
                            }
                            let z = w0 * pa[2] + w1 * pb[2] + w2 * pc[2];
                            let k = y * ss + x;
                            if z <= depth[k] {
                                continue;
                            }
                            let uv = |i: usize| [p.uvs[i][0] as f64, p.uvs[i][1] as f64];
                            let (ua, ub, uc) = (uv(a), uv(b), uv(e));
                            let s = shade_sample(p, [w0 * ua[0] + w1 * ub[0] + w2 * uc[0], w0 * ua[1] + w1 * ub[1] + w2 * uc[1]], &srgb);
                            if p.alpha_cutoff.is_some_and(|cut| s[3] < cut) {
                                continue;
                            }
                            let nv = |i: usize| [p.normals[i][0] as f64, p.normals[i][1] as f64, p.normals[i][2] as f64];
                            let mut nn = math::add(math::add(math::mul(nv(a), w0), math::mul(nv(b), w1)), math::mul(nv(e), w2));
                            // (the side facing the camera: a thin card's back face shows its front's normal turned)
                            if math::dot(nn, d) < 0.0 {
                                nn = math::mul(nn, -1.0);
                            }
                            depth[k] = z;
                            col[k] = s;
                            nrm[k] = math::norm(nn);
                        }
                    }
                }
            }
            // resolve: 2 x 2 samples a texel
            for y in 0..size as usize {
                for x in 0..size as usize {
                    let (mut cov, mut cs, mut ns, mut zs) = (0u32, [0.0f32; 3], [0.0f64; 3], 0.0f64);
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let k = (2 * y + dy) * ss + 2 * x + dx;
                        if depth[k] > f64::NEG_INFINITY {
                            cov += 1;
                            for q in 0..3 {
                                cs[q] += col[k][q];
                            }
                            ns = math::add(ns, nrm[k]);
                            zs += depth[k];
                        }
                    }
                    let at = (((fj * size + y as u32) * n + fi * size + x as u32) * 4) as usize;
                    if cov > 0 {
                        let f = 1.0 / cov as f32;
                        albedo[at..at + 4].copy_from_slice(&[srgb.encode(cs[0] * f), srgb.encode(cs[1] * f), srgb.encode(cs[2] * f), (cov * 255 / 4) as u8]);
                        let nn = math::norm(ns);
                        let b = |v: f64| ((v * 0.5 + 0.5) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
                        let zz = zs / cov as f64;
                        normal[at..at + 4].copy_from_slice(&[b(nn[0]), b(nn[1]), b(nn[2]), b(zz)]);
                    }
                }
            }
        }
    }
    dilate(&mut albedo, &mut normal, n, size);
    Some(ImpostorBake { frames, size, albedo, normal, center: [c[0] as f32, c[1] as f32, c[2] as f32], radius: radius as f32 })
}

/// (GAME2, the region's trees) `bake` for a deep impostor (Renderer::add_impostor_deep): `samples` x `samples` (1 ..= 4) a texel; parts with holes keep their
/// normals as they are given (a crown's outside, whichever face of a leaf one sees), the others turn theirs to the eye; where a picture shows nothing its
/// colour, normal and depth go over smoothly from what it shows round about (a depth's error there would move a crown's edge)
pub fn bake_fine(parts: &[ImpostorPart], frames: u32, size: u32, samples: u32) -> Option<ImpostorBake> {
    if !(2..=32).contains(&frames) || size < 8 || frames * size > IMPOSTOR_ATLAS_MAX || !(1..=4).contains(&samples) {
        return None;
    }
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    let mut any = false;
    for p in parts {
        for &i in p.indices {
            let v = p.positions.get(i as usize)?;
            any = true;
            for k in 0..3 {
                lo[k] = lo[k].min(v[k]);
                hi[k] = hi[k].max(v[k]);
            }
        }
    }
    if !any {
        return None;
    }
    let c: [f32; 3] = core::array::from_fn(|k| 0.5 * (lo[k] + hi[k]));
    let mut r2 = 0.0f64;
    for p in parts {
        for &i in p.indices {
            let v = p.positions[i as usize];
            let d = [(v[0] - c[0]) as f64, (v[1] - c[1]) as f64, (v[2] - c[2]) as f64];
            r2 = r2.max(math::dot(d, d));
        }
    }
    let radius = math::sqrt(r2) * 1.02 + 1e-9;
    let srgb = Srgb::new();
    let n = frames * size;
    let mut albedo = vec![0u8; (n * n * 4) as usize];
    let mut normal = vec![0u8; (n * n * 4) as usize];
    let ss = (size * samples) as usize;
    // per sample: depth, the part and its corner's place in `col`
    let mut depth = vec![f32::NEG_INFINITY; ss * ss];
    let mut col = vec![[0.0f32; 3]; ss * ss];
    let mut nrm = vec![[0.0f32; 3]; ss * ss];
    // (each part's points on the sample grid: one after the other)
    let mut at: Vec<[f32; 3]> = Vec::new();
    for fj in 0..frames {
        for fi in 0..frames {
            let d = frame_dir(fi, fj, frames);
            let (right, up) = frame_axes(d);
            let f = |v: V3| [v[0] as f32, v[1] as f32, v[2] as f32];
            let (d, right, up, one) = (f(d), f(right), f(up), (1.0 / radius) as f32);
            depth.iter_mut().for_each(|x| *x = f32::NEG_INFINITY);
            let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
            for p in parts {
                at.clear();
                at.extend(p.positions.iter().map(|v| {
                    let q = [(v[0] - c[0]) * one, (v[1] - c[1]) * one, (v[2] - c[2]) * one];
                    [(dot(q, right) * 0.5 + 0.5) * ss as f32, (-dot(q, up) * 0.5 + 0.5) * ss as f32, dot(q, d)]
                }));
                let tex = p.texture.as_ref().filter(|t| t.width > 0 && t.height > 0 && t.rgba.len() >= (t.width * t.height * 4) as usize);
                for t in p.indices.chunks_exact(3) {
                    let (a, b, e) = (t[0] as usize, t[1] as usize, t[2] as usize);
                    let (pa, pb, pc) = (at[a], at[b], at[e]);
                    let area = (pb[0] - pa[0]) * (pc[1] - pa[1]) - (pb[1] - pa[1]) * (pc[0] - pa[0]);
                    if area.abs() < 1e-9 {
                        continue;
                    }
                    let inv = 1.0 / area;
                    let x0 = pa[0].min(pb[0]).min(pc[0]).max(0.0) as usize;
                    let x1 = (pa[0].max(pb[0]).max(pc[0]).max(0.0) as usize).min(ss - 1);
                    let y0 = pa[1].min(pb[1]).min(pc[1]).max(0.0) as usize;
                    let y1 = (pa[1].max(pb[1]).max(pc[1]).max(0.0) as usize).min(ss - 1);
                    // (the weights go up by the same from sample to sample)
                    let (gx0, gx1) = ((pb[1] - pc[1]) * inv, (pc[1] - pa[1]) * inv);
                    let (gy0, gy1) = ((pc[0] - pb[0]) * inv, (pa[0] - pc[0]) * inv);
                    let (sx, sy) = (x0 as f32 + 0.5, y0 as f32 + 0.5);
                    let mut r0 = ((pb[0] - sx) * (pc[1] - sy) - (pb[1] - sy) * (pc[0] - sx)) * inv;
                    let mut r1 = ((pc[0] - sx) * (pa[1] - sy) - (pc[1] - sy) * (pa[0] - sx)) * inv;
                    for y in y0..=y1 {
                        let (mut w0, mut w1) = (r0, r1);
                        for x in x0..=x1 {
                            let w2 = 1.0 - w0 - w1;
                            if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
                                let z = w0 * pa[2] + w1 * pb[2] + w2 * pc[2];
                                let k = y * ss + x;
                                if z > depth[k] {
                                    let mut s = p.base_color;
                                    if let Some(t) = tex {
                                        let m = |q: usize| w0 * p.uvs[a][q] + w1 * p.uvs[b][q] + w2 * p.uvs[e][q];
                                        let wrap = |u: f32, n: u32| { let f = u - (u as i32) as f32; (((if f < 0.0 { f + 1.0 } else { f }) * n as f32) as usize).min(n as usize - 1) };
                                        let o = (wrap(m(1), t.height) * t.width as usize + wrap(m(0), t.width)) * 4;
                                        let px = &t.rgba[o..o + 4];
                                        let lin = |b: u8| if t.srgb { srgb.decode[b as usize] } else { b as f32 / 255.0 };
                                        s = [s[0] * lin(px[0]), s[1] * lin(px[1]), s[2] * lin(px[2]), s[3] * px[3] as f32 / 255.0];
                                    }
                                    if p.alpha_cutoff.is_none_or(|cut| s[3] >= cut) {
                                        let q = |i: usize| w0 * p.normals[a][i] + w1 * p.normals[b][i] + w2 * p.normals[e][i];
                                        let mut nn = [q(0), q(1), q(2)];
                                        if p.alpha_cutoff.is_none() && dot(nn, d) < 0.0 {
                                            nn = nn.map(|v| -v);
                                        }
                                        depth[k] = z;
                                        col[k] = [s[0], s[1], s[2]];
                                        nrm[k] = nn;
                                    }
                                }
                            }
                            w0 += gx0;
                            w1 += gx1;
                        }
                        r0 += gy0;
                        r1 += gy1;
                    }
                }
            }
            resolve_fine(&depth, &col, &nrm, size as usize, samples as usize, &srgb, &mut |x, y, a, b| {
                let o = (((fj as usize * size as usize + y) * n as usize) + fi as usize * size as usize + x) * 4;
                albedo[o..o + 4].copy_from_slice(&a);
                normal[o..o + 4].copy_from_slice(&b);
            });
        }
    }
    Some(ImpostorBake { frames, size, albedo, normal, center: c, radius: radius as f32 })
}

/// a frame's samples to its texels: each the mean of what covers it; empty ones from the finest of the coarser means round them that has something
fn resolve_fine(depth: &[f32], col: &[[f32; 3]], nrm: &[[f32; 3]], size: usize, s: usize, srgb: &Srgb, put: &mut dyn FnMut(usize, usize, [u8; 4], [u8; 4])) {
    // (colour, normal, depth, how much of it is there), level by level
    let mut levels: Vec<(usize, Vec<[f32; 8]>)> = Vec::new();
    let mut first = vec![[0.0f32; 8]; size * size];
    for y in 0..size {
        for x in 0..size {
            let q = &mut first[y * size + x];
            for j in 0..s {
                for i in 0..s {
                    let k = (y * s + j) * size * s + x * s + i;
                    if depth[k] > f32::NEG_INFINITY {
                        let (c, n) = (col[k], nrm[k]);
                        for (a, b) in q.iter_mut().zip([c[0], c[1], c[2], n[0], n[1], n[2], depth[k], 1.0]) {
                            *a += b;
                        }
                    }
                }
            }
        }
    }
    levels.push((size, first));
    while let Some((m, l)) = levels.last() && *m > 1 {
        let h = m.div_ceil(2);
        let mut v = vec![[0.0f32; 8]; h * h];
        for y in 0..*m {
            for x in 0..*m {
                let q = &l[y * m + x];
                if q[7] > 0.0 {
                    let o = &mut v[y / 2 * h + x / 2];
                    for k in 0..8 {
                        o[k] += q[k] / q[7];
                    }
                }
            }
        }
        // (a mean of means: each square that has something counts once)
        levels.push((h, v));
    }
    let byte = |v: f32| ((v * 0.5 + 0.5) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
    // (as many texels over the half as the parts cover: thin boughs that fill none of them would be gone)
    let mut hist = [0u32; 256];
    let mut all = 0.0f64;
    let share = |q: &[f32; 8]| q[7] / (s * s) as f32;
    for q in &levels[0].1 {
        hist[(share(q) * 255.0 + 0.5) as usize & 255] += 1;
        all += share(q) as f64;
    }
    let mut over = 0u32;
    let mut cut = 255usize;
    while cut > 40 && (over + hist[cut]) as f64 <= all {
        over += hist[cut];
        cut -= 1;
    }
    let gain = (127.5 / (cut as f32 + 0.5)).max(1.0);
    for y in 0..size {
        for x in 0..size {
            let here = levels[0].1[y * size + x];
            let mut q = here;
            if q[7] <= 0.0 {
                // (between the four of a coarser level about it, as far as they have something)
                for (l, (m, v)) in levels.iter().enumerate().skip(1) {
                    let je = (1usize << l) as f32;
                    let (fx, fy) = ((x as f32 + 0.5) / je - 0.5, (y as f32 + 0.5) / je - 0.5);
                    let (ix, iy) = (if fx < 0.0 { -1 } else { fx as i32 }, if fy < 0.0 { -1 } else { fy as i32 });
                    let (tx, ty) = (fx - ix as f32, fy - iy as f32);
                    for (dx, dy, w) in [(0, 0, (1.0 - tx) * (1.0 - ty)), (1, 0, tx * (1.0 - ty)), (0, 1, (1.0 - tx) * ty), (1, 1, tx * ty)] {
                        let (a, b) = (ix + dx, iy + dy);
                        if a >= 0 && b >= 0 && (a as usize) < *m && (b as usize) < *m {
                            let o = v[b as usize * m + a as usize];
                            if o[7] > 0.0 {
                                for k in 0..8 {
                                    q[k] += w.max(1e-4) * o[k] / o[7];
                                }
                            }
                        }
                    }
                    if q[7] > 0.0 {
                        break;
                    }
                }
            }
            let g = 1.0 / q[7].max(1e-9);
            let l = math::sqrt((q[3] * q[3] + q[4] * q[4] + q[5] * q[5]) as f64).max(1e-9) as f32;
            let a = (share(&here) * gain * 255.0 + 0.5).min(255.0) as u8;
            put(x, y, [srgb.encode(q[0] * g), srgb.encode(q[1] * g), srgb.encode(q[2] * g), a], [byte(q[3] / l), byte(q[4] / l), byte(q[5] / l), byte(if q[7] > 0.0 { q[6] * g } else { 0.0 })]);
        }
    }
}

/// empty texels take the colour and normal of a covered neighbour (four passes, inside each frame), alpha stays 0
fn dilate(albedo: &mut [u8], normal: &mut [u8], n: u32, size: u32) {
    let n = n as usize;
    let size = size as usize;
    for _ in 0..4 {
        let (a0, n0) = (albedo.to_vec(), normal.to_vec());
        let mut filled = vec![false; n * n];
        for y in 0..n {
            for x in 0..n {
                let k = y * n + x;
                if a0[k * 4 + 3] > 0 || filled[k] {
                    continue;
                }
                // a neighbour in the same frame that has a colour (covered, or filled in an earlier pass)
                let has = |k: usize| a0[k * 4 + 3] > 0 || a0[k * 4] | a0[k * 4 + 1] | a0[k * 4 + 2] != 0;
                let (fx, fy) = (x / size, y / size);
                let mut best = None;
                for (dx, dy) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
                    let (xx, yy) = (x as i64 + dx, y as i64 + dy);
                    if xx < 0 || yy < 0 || xx >= n as i64 || yy >= n as i64 || xx as usize / size != fx || yy as usize / size != fy {
                        continue;
                    }
                    let j = yy as usize * n + xx as usize;
                    if has(j) {
                        best = Some(j);
                        break;
                    }
                }
                if let Some(j) = best {
                    albedo[k * 4..k * 4 + 3].copy_from_slice(&a0[j * 4..j * 4 + 3]);
                    normal[k * 4..k * 4 + 3].copy_from_slice(&n0[j * 4..j * 4 + 3]);
                    filled[k] = true;
                }
            }
        }
    }
}

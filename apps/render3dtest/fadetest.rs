// fadetest -- (GAME2 wave 4b) render3dtest --test fade: the detail levels' cross-fade (Scene::set_lod_fade, docs/RENDER3D.md
// "Detailstufen überblenden").  Two plates at the same place, the finer level covering the left four fifths, the coarser one
// the right four fifths, red and green by a texture (each its own UV): within the band above the threshold both are drawn,
// the coarser level in the cells of an 8 x 8 Bayer pattern below its share q / 128, the finer one in the others.  Against
// the reference on the CPU pixel for pixel (where both plates lie every pixel is one of the two, where one lies its own cells
// or the background); q from the size as the CPU computes it (sizes whose q is within 1 % of a step are not placed); above
// the band only the finer plate and below the threshold only the coarser one, as without a band; without a band the
// picture of the plain levels byte for byte; the visible lists' entries (slot, the fade's byte) against the CPU; phase 1 and
// 2 of the occlusion test and the plain culling; mirrored, MASK; the cascades without a faded entry; a flight from near to
// far whose coarse share never falls.

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use gpu::*;
use render3d::{Camera, Instance, Lod, Material, Renderer, Sampling, Scene, TextureData, TextureRef, Transform};

use crate::common::*;
use crate::cpu;
use crate::tests::{T, on_levels, shot, sun_of};

pub fn fade(t: &mut T) {
    on_levels(t, &mut |t, dev, level| { let _ = fade_on(t, dev, level); });
}

const W: u32 = 320;
const H: u32 = 240;
/// the threshold of the coarser level and the band
const BELOW: f64 = 0.5;
const BAND: f64 = 0.4;
/// the plates: the finer one x -1 ..= 0.6, the coarser one -0.6 ..= 1, both y -0.8 ..= 0.8 at z = 0
const FINE_X: [f64; 2] = [-1.0, 0.6];
const COARSE_X: [f64; 2] = [-0.6, 1.0];
const PLATE_Y: f64 = 0.8;

/// a plate from x0 to x1, -PLATE_Y ..= PLATE_Y, facing +z, every uv (u, 0.5)
fn plate(x0: f64, x1: f64, u: f32) -> Geo {
    let (a, b, y) = (x0 as f32, x1 as f32, PLATE_Y as f32);
    Geo {
        pos: vec![[a, -y, 0.0], [b, -y, 0.0], [b, y, 0.0], [a, y, 0.0]],
        nrm: vec![[0.0, 0.0, 1.0]; 4],
        uv: vec![[u, 0.5]; 4],
        idx: vec![0, 1, 2, 0, 2, 3],
    }
}

/// the 8 x 8 Bayer index of a pixel (as draw.wgsl's faded)
pub fn bayer(x: u32, y: u32) -> u32 {
    let (x, y) = (x & 7, y & 7);
    let a = x ^ y;
    ((a & 1) << 5) | ((y & 1) << 4) | ((a & 2) << 2) | ((y & 2) << 1) | ((a & 4) >> 1) | ((y & 4) >> 2)
}

/// the coarser level's share in 128ths for a size (None: no fade; Some(None): q too near a step to place)
fn share(size: f64, band: f64) -> Option<Option<u32>> {
    let top = BELOW * (1.0 + band);
    if band <= 0.0 || size < BELOW || size >= top {
        return None;
    }
    let f = (top - size) / (BELOW * band) * 128.0;
    let frac = f - cpu::floor(f);
    if !(0.01..=0.99).contains(&frac) {
        return Some(None);
    }
    Some(Some((f as u32).clamp(1, 127)))
}

/// what a pixel shows: 0 background, 1 the finer plate (red), 2 the coarser one (green); 3 something else
fn class(px: &[u8]) -> u8 {
    if px[0] == CLEAR8[0] && px[1] == CLEAR8[1] && px[2] == CLEAR8[2] {
        0
    } else if px[0] > px[1] && px[0] > 40 {
        1
    } else if px[1] > px[0] && px[1] > 40 {
        2
    } else {
        3
    }
}

/// the reference: per pixel 0, 1 or 2, or 255 where a pixel lies within one of a plate's edge (not compared).  The camera
/// looks along -z from (ex, 0, d) with fy; `mirror`: the instance's x is mirrored (the plates swap sides)
#[allow(clippy::too_many_arguments)]
fn expect(ex: f64, d: f64, fy: f64, mirror: bool, level: Level) -> Vec<u8> {
    let fx = fy * H as f64 / W as f64;
    let sx = |x: f64| (x - ex) * fx / d * (W as f64 * 0.5) + W as f64 * 0.5;
    let sy = |y: f64| H as f64 * 0.5 - y * fy / d * (H as f64 * 0.5);
    let span = |r: [f64; 2]| if mirror { [-r[1], -r[0]] } else { r };
    let (f, c) = (span(FINE_X), span(COARSE_X));
    let (y0, y1) = (sy(PLATE_Y), sy(-PLATE_Y));
    let mut out = vec![0u8; (W * H) as usize];
    for py in 0..H {
        for px in 0..W {
            let (x, y) = (px as f64 + 0.5, py as f64 + 0.5);
            let near = |a: f64| (x - a).abs() < 1.5;
            let near_y = (y - y0).abs() < 1.5 || (y - y1).abs() < 1.5;
            let edges = [sx(f[0]), sx(f[1]), sx(c[0]), sx(c[1])];
            let k = (py * W + px) as usize;
            let in_y = y > y0 && y < y1;
            if (in_y && edges.iter().any(|&e| near(e))) || (near_y && x > edges[0].min(edges[2]) - 1.5 && x < edges[1].max(edges[3]) + 1.5) {
                out[k] = 255;
                continue;
            }
            if !in_y {
                continue;
            }
            let in_f = x > sx(f[0]) && x < sx(f[1]);
            let in_c = x > sx(c[0]) && x < sx(c[1]);
            let coarse_cell = match level {
                Level::Fine => false,
                Level::Coarse => true,
                Level::Fade(q) => bayer(px, py) * 2 < q,
            };
            out[k] = if in_c && coarse_cell {
                2
            } else if in_f && !coarse_cell {
                1
            } else {
                0
            };
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Level {
    Fine,
    Coarse,
    Fade(u32),
}

fn fade_on(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new")?;
    let fine = t.res(r.add_mesh(&plate(FINE_X[0], FINE_X[1], 0.25).data()), "add_mesh")?;
    let coarse = t.res(r.add_mesh(&plate(COARSE_X[0], COARSE_X[1], 0.75).data()), "add_mesh")?;
    // red | green, nearest
    let px = [255u8, 0, 0, 255, 0, 255, 0, 255];
    let tex = t.res(r.add_texture(&TextureData { width: 2, height: 1, rgba: &px, srgb: false, nearest: true }), "add_texture")?;
    let mut m = Material::textured(TextureRef { texture: tex, sampling: Sampling::NEAREST });
    m.base_color = [1.0, 1.0, 1.0, 1.0];
    let opaque = t.res(r.add_material(&m), "add_material")?;
    m.alpha_cutoff = Some(0.5);
    let mask = t.res(r.add_material(&m), "add_material")?;
    t.res(r.set_lods(fine, &[Lod { mesh: Some(coarse), below: BELOW as f32 }]), "set_lods")?;
    let (centre, radius) = r.cull_sphere(fine).unwrap_or(([0.0; 3], 1.0));
    let fov = 0.8f64;
    let fy = 1.0 / (cpu::sincos(fov * 0.5).0 / cpu::sincos(fov * 0.5).1);
    let mut off = t.res(Off::new(dev, W, H, Format::Rgba8Unorm), "target")?;
    // sizes: above the band, in it at three shares, below the threshold
    let sizes = [0.78, 0.66, 0.6, 0.53, 0.45];
    for (mirror, material, mname) in [(false, opaque, "opaque"), (true, opaque, "mirrored"), (false, mask, "MASK")] {
        let mut s = t.res(Scene::new(&r), "Scene::new")?;
        s.set_sun(&sun_of());
        let scale = if mirror { [-1.0f32, 1.0, 1.0] } else { [1.0; 3] };
        // (the sphere's centre mirrored with the instance)
        let cx = if mirror { -centre[0] } else { centre[0] };
        t.res(s.add(Instance { mesh: fine, material, transform: Transform { pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], scale } }), "add")?;
        for &size in &sizes {
            let d = radius * fy / size;
            let cam = Camera::look_at([cx, 0.0, d], [cx, 0.0, 0.0], [0.0, 1.0, 0.0], fov, W as f64 / H as f64, 0.05, f64::INFINITY);
            s.set_camera(&cam);
            // without a band: the plain levels; with it, the fade
            s.set_lod_fade(0.0);
            s.set_occlusion(false);
            let plain = shot(t, dev, &mut off, &mut r, &mut s, "plain")?;
            let want_plain = if size < BELOW { Level::Coarse } else { Level::Fine };
            let e = expect(cx, d, fy, mirror, want_plain);
            let bad = compare(&plain, &e);
            t.ok(bad == 0, &format!("{level}: {mname}, size {size}, no band: {:?} against the CPU, {bad} pixels wrong", want_plain));
            let want = match share(size, BAND) {
                None => want_plain,
                Some(None) => continue,
                Some(Some(q)) => Level::Fade(q),
            };
            s.set_lod_fade(BAND as f32);
            for occl in [false, true] {
                s.set_occlusion(occl);
                // (two frames: the occlusion test's second sees what the first found)
                shot(t, dev, &mut off, &mut r, &mut s, "fade")?;
                let img = shot(t, dev, &mut off, &mut r, &mut s, "fade")?;
                let e = expect(cx, d, fy, mirror, want);
                let bad = compare(&img, &e);
                t.ok(bad == 0, &format!("{level}: {mname}, size {size}, band {BAND}, {}: {want:?} against the CPU, {bad} pixels wrong", if occl { "occlusion test" } else { "plain culling" }));
                if want == want_plain {
                    let (n, mx) = diff(&img, &plain);
                    t.ok(n == 0, &format!("{level}: {mname}, size {size} outside the band: the picture without a band ({n} pixels differ, largest {mx})"));
                }
                // the entries: slot 0 in the low 24 bits; the fade's byte as the CPU's q
                if !occl {
                    let (d_buf, v_buf) = (s.draws_buffer(), s.visible_buffer());
                    let entries = entries(t, dev, &s, d_buf, v_buf)?;
                    // (a fading instance goes into the MASK lists; else its material's class decides)
                    let plain_mask = material == mask;
                    let mut w: Vec<(u32, u32, bool)> = match want {
                        Level::Fade(q) => vec![(coarse.0, q, true), (fine.0, 0x80 | q, true)],
                        Level::Fine => vec![(fine.0, 0, plain_mask)],
                        Level::Coarse => vec![(coarse.0, 0, plain_mask)],
                    };
                    w.sort_unstable();
                    let mut got: Vec<(u32, u32, bool)> = entries.iter().map(|&(e, mesh, l_mask)| (mesh, e >> 24, l_mask)).collect();
                    got.sort_unstable();
                    let slots_ok = entries.iter().all(|&(e, _, _)| e & 0xff_ffff == 0);
                    t.ok(got == w && slots_ok, &format!("{level}: {mname}, size {size}: the visible entries {got:?} (mesh, fade byte, MASK list), want {w:?}"));
                }
            }
        }
        // a flight from near to far through the band: the coarser plate's pixels never fewer
        s.set_lod_fade(BAND as f32);
        s.set_occlusion(true);
        let (mut last, mut falls, mut seen) = (0u32, 0u32, 0u32);
        for k in 0..24 {
            let size = 0.75 - 0.012 * k as f64;
            let d = radius * fy / size;
            s.set_camera(&Camera::look_at([cx, 0.0, d], [cx, 0.0, 0.0], [0.0, 1.0, 0.0], fov, W as f64 / H as f64, 0.05, f64::INFINITY));
            let img = shot(t, dev, &mut off, &mut r, &mut s, "flight")?;
            // the share of green among the plates' pixels in the overlap (both plates there: every pixel one of them)
            let e = expect(cx, d, fy, mirror, Level::Fade(64));
            let (mut g, mut n) = (0u32, 0u32);
            for (i, p) in img.chunks_exact(4).enumerate() {
                if e[i] != 255 && e[i] != 0 && expect_both(i, cx, d, fy, mirror) {
                    n += 1;
                    if class(p) == 2 {
                        g += 1;
                    }
                }
            }
            let share = if n > 0 { g * 1000 / n } else { 0 };
            if share < last {
                falls += 1;
            }
            if share > 0 && share < 1000 {
                seen += 1;
            }
            last = share;
        }
        t.ok(falls == 0 && seen >= 6, &format!("{level}: {mname}, a flight from near to far: the coarser plate's share never falls ({falls} times), {seen} frames in between"));
        // the cascades take the camera's level and never a faded entry
        let sh = render3d::Shadows { cascades: 2, size: 512, distance: 30.0, ..render3d::Shadows::DEFAULT };
        t.res(s.set_shadows(Some(&sh)), "set_shadows")?;
        s.set_occlusion(false);
        let size = 0.6;
        let d = radius * fy / size;
        s.set_camera(&Camera::look_at([cx, 0.0, d], [cx, 0.0, 0.0], [0.0, 1.0, 0.0], fov, W as f64 / H as f64, 0.05, f64::INFINITY));
        shot(t, dev, &mut off, &mut r, &mut s, "shadows")?;
        let mut faded = 0usize;
        let mut total = 0usize;
        for k in 0..2 {
            let Some((dk, vk)) = s.cascade_buffers(k) else { continue };
            for (e, mesh, _) in entries(t, dev, &s, dk, vk)? {
                total += 1;
                if e >> 24 != 0 || mesh != fine.0 {
                    faded += 1;
                }
            }
        }
        t.ok(faded == 0 && total > 0, &format!("{level}: {mname}: the cascades' entries ({total}) take the finer level unfaded: {faded} not"));
        t.res(s.set_shadows(None), "set_shadows")?;
    }
    // a band on a scene without levels: nothing changes
    let mut s = t.res(Scene::new(&r), "Scene::new")?;
    s.set_sun(&sun_of());
    t.res(s.add(Instance { mesh: coarse, material: opaque, transform: Transform::at([0.0; 3]) }), "add")?;
    s.set_camera(&Camera::look_at([0.0, 0.0, 6.0], [0.0; 3], [0.0, 1.0, 0.0], fov, W as f64 / H as f64, 0.05, f64::INFINITY));
    let a = shot(t, dev, &mut off, &mut r, &mut s, "no levels")?;
    s.set_lod_fade(BAND as f32);
    let b = shot(t, dev, &mut off, &mut r, &mut s, "no levels, band")?;
    let (n, mx) = diff(&a, &b);
    t.ok(n == 0 && s.lod_fade() == BAND as f32, &format!("{level}: a band on a mesh without levels: {n} pixels differ (largest {mx})"));
    s.set_lod_fade(f32::NAN);
    t.ok(s.lod_fade() == 0.0, &format!("{level}: set_lod_fade(NaN) is no band"));
    Some(())
}

/// whether pixel i lies where both plates do
fn expect_both(i: usize, ex: f64, d: f64, fy: f64, mirror: bool) -> bool {
    let fx = fy * H as f64 / W as f64;
    let (px, _) = ((i as u32 % W) as f64 + 0.5, i as u32 / W);
    let x = (px - W as f64 * 0.5) / (W as f64 * 0.5) * d / fx + ex;
    let x = if mirror { -x } else { x };
    x > COARSE_X[0] + 0.05 && x < FINE_X[1] - 0.05
}

/// pixels whose class is not the reference's (outside the edges)
fn compare(img: &[u8], e: &[u8]) -> usize {
    img.chunks_exact(4).zip(e).filter(|(p, w)| **w != 255 && class(p) != **w).count()
}

/// every entry of a view's lists: (entry, the list's mesh id, the list is MASK)
fn entries(t: &mut T, dev: &Device, s: &Scene, draws: &Buffer, visible: &Buffer) -> Option<Vec<(u32, u32, bool)>> {
    let lists = s.lists();
    let mut d = vec![0u32; draws.size() as usize / 4];
    let mut v = vec![0u32; visible.size() as usize / 4];
    t.res(dev.queue().read_buffer(draws, 0, &mut d), "read draws")?;
    t.res(dev.queue().read_buffer(visible, 0, &mut v), "read visible")?;
    let mut out = Vec::new();
    for l in lists.iter() {
        let c = d[l.record as usize * 5 + 1].min(l.capacity);
        for k in 0..c {
            out.push((v[(l.first + k) as usize], l.mesh.0, l.class == render3d::AlphaClass::Mask));
        }
    }
    Some(out)
}


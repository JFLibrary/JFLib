// castertest -- (GAME2 wave 4b) render3dtest --test casters: the shadow cascades leave out casters whose shadow cannot fall
// into the camera's view (Scene::set_shadow_casters, docs/RENDER3D.md "Werfer der Schatten").  A town of boxes and poles on a
// ground of 400 x 400 m, cameras at eye height and above looking every way, perspective and orthographic, a sun high, low,
// behind and in front of the camera, at 1e6 from the origin too; with the plain 3 x 3 filter and with soft shadows (their
// search 24 texels).  Every picture with the test byte for byte the one without (what it leaves out shadows no pixel), and
// the cascades draw fewer casters (counted from their lists); over all pictures at least a fifth fewer.  Mutation: the
// reach of the filters left off (render3d's margin 0) changes pixels near shadow edges (checked by hand, docs).

use alloc::format;
use alloc::vec::Vec;

use gpu::*;
use render3d::{Camera, Instance, Material, Renderer, Scene, Shadows, SoftShadows, Sun, Transform};

use crate::common::*;
use crate::tests::{T, on_levels, shot};

pub fn casters(t: &mut T) {
    on_levels(t, &mut |t, dev, level| { let _ = casters_on(t, dev, level); });
}

const W: u32 = 400;
const H: u32 = 225;

/// the casters in the cascades' lists of the last frame
fn listed(t: &mut T, dev: &Device, s: &Scene) -> Option<u64> {
    let mut n = 0u64;
    for k in 0..4 {
        let Some((d, _)) = s.cascade_buffers(k) else { continue };
        let mut words = alloc::vec![0u32; d.size() as usize / 4];
        t.res(dev.queue().read_buffer(d, 0, &mut words), "read draws")?;
        for l in s.lists() {
            n += words[l.record as usize * 5 + 1].min(l.capacity) as u64;
        }
    }
    Some(n)
}

fn casters_on(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new")?;
    let cube_m = t.res(r.add_mesh(&cube().data()), "add_mesh")?;
    let pole_m = t.res(r.add_mesh(&prism(8, 1.0).data()), "add_mesh")?;
    let plate_m = t.res(r.add_mesh(&plate().data()), "add_mesh")?;
    let colors = gallery_colors(8);
    let mut mats = Vec::new();
    for c in &colors {
        mats.push(t.res(r.add_material(&Material { roughness: 0.7, ..Material::color(c[0], c[1], c[2]) }), "add_material")?);
    }
    let ground = t.res(r.add_material(&Material::color(0.75, 0.73, 0.68)), "add_material")?;
    let mut off = t.res(Off::new(dev, W, H, Format::Rgba8Unorm), "target")?;
    let flat = quat([1.0, 0.0, 0.0], -core::f64::consts::FRAC_PI_2);
    let (mut pictures, mut same, mut with, mut without) = (0u32, 0u32, 0u64, 0u64);
    for &far in &[false, true] {
        let at = if far { [1.0e6, 0.0, -1.0e6] } else { [0.0; 3] };
        let mut s = t.res(Scene::new(&r), "Scene::new")?;
        if far {
            s.set_origin(at);
        }
        t.res(s.add(Instance { mesh: plate_m, material: ground, transform: Transform { pos: at, rot: flat, scale: [200.0, 200.0, 1.0] } }), "add")?;
        // a town: houses of boxes on a grid with streets, poles between them
        let mut rng = Rng(4242);
        for gz in -9..=9i32 {
            for gx in -9..=9i32 {
                if rng.below(5) == 0 {
                    continue;
                }
                let (w, h, d) = (rng.range(3.0, 8.0) as f32, rng.range(2.0, 9.0) as f32, rng.range(3.0, 8.0) as f32);
                let p = [at[0] + gx as f64 * 20.0 + rng.range(-3.0, 3.0), at[1] + h as f64, at[2] + gz as f64 * 20.0 + rng.range(-3.0, 3.0)];
                let m = mats[rng.below(8) as usize];
                t.res(s.add(Instance { mesh: cube_m, material: m, transform: Transform { pos: p, rot: quat([0.0, 1.0, 0.0], rng.range(0.0, 1.5)), scale: [w, h, d] } }), "add")?;
                if rng.below(3) == 0 {
                    let q = [p[0] + 10.0, at[1] + 3.0, p[2] + 10.0];
                    t.res(s.add(Instance { mesh: pole_m, material: m, transform: Transform { pos: q, rot: [0.0, 0.0, 0.0, 1.0], scale: [0.15, 3.0, 0.15] } }), "add")?;
                }
            }
        }
        // suns: high, low from the side, low from behind the cameras, low in front of them
        let suns = [[0.3, 0.9, 0.2], [1.0, 0.25, 0.1], [0.1, 0.3, 1.0], [-0.2, 0.35, -1.0]];
        // cameras: eye height looking north, east, south-west; above looking down at a slant; orthographic from above
        let cams = [([0.0, 1.7, 30.0], [0.0, 1.5, -30.0], None), ([-25.0, 1.7, 5.0], [40.0, 3.0, 0.0], None), ([10.0, 1.7, -10.0], [-30.0, 2.0, 30.0], None),
                    ([0.0, 40.0, 60.0], [0.0, 0.0, 0.0], None), ([0.0, 80.0, 0.1], [0.0, 0.0, 0.0], Some(70.0))];
        for soft in [false, true] {
            if soft {
                let mut sft = SoftShadows::new(0.02);
                sft.max_texels = 24.0;
                t.res(s.set_soft_shadows(Some(&sft)), "soft")?;
            } else {
                t.res(s.set_soft_shadows(None), "soft")?;
            }
            for (k, sun) in suns.iter().enumerate() {
                s.set_sun(&Sun { direction: *sun, color: [0.7 * core::f32::consts::PI; 3], ambient: [0.3; 3] });
                for (c, &(eye, target, ortho)) in cams.iter().enumerate() {
                    let e = [at[0] + eye[0], at[1] + eye[1], at[2] + eye[2]];
                    let g = [at[0] + target[0], at[1] + target[1], at[2] + target[2]];
                    let mut cam = Camera::look_at(e, g, [0.0, 1.0, 0.0], 1.0, W as f64 / H as f64, 0.1, f64::INFINITY);
                    if let Some(h) = ortho {
                        cam = Camera::ortho_at(e, g, [0.0, 0.0, -1.0], h, W as f64 / H as f64, 0.1, 200.0);
                    }
                    s.set_camera(&cam);
                    let sh = Shadows { cascades: 4, size: 1024, distance: if ortho.is_some() { 150.0 } else { 90.0 }, split: 0.75, reach: 60.0 };
                    t.res(s.set_shadows(Some(&sh)), "set_shadows")?;
                    s.set_shadow_casters(false);
                    let a = shot(t, dev, &mut off, &mut r, &mut s, "all casters")?;
                    let na = listed(t, dev, &s)?;
                    s.set_shadow_casters(true);
                    let b = shot(t, dev, &mut off, &mut r, &mut s, "swept view")?;
                    let nb = listed(t, dev, &s)?;
                    let (n, m) = diff(&a, &b);
                    pictures += 1;
                    if n == 0 {
                        same += 1;
                    }
                    with += nb;
                    without += na;
                    t.ok(n == 0 && nb <= na, &format!("{level}: {}{}, sun {k}, camera {c}: {n} pixels differ (largest {m}); casters in the cascades {nb} of {na}",
                                                     if far { "at 1e6, " } else { "" }, if soft { "soft" } else { "3 x 3" }));
                }
            }
        }
    }
    // the filters' reach: a small box on the ground just outside the left edge of the view (its sphere 3 cm beyond the view's
    // side), its shadow falling further left (the sun high from the right): no part of it lies in the view swept toward the sun,
    // but the soft shadows' search from the pixels at the edge (24 texels, about 24 cm there) may reach its shadow: it stays
    // (render3d grows a caster's sphere by the reach of its cascade's filters; with the reach left off the box is left out, 4
    // of 7 casters, though this picture happens not to change)
    {
        let mut s = t.res(Scene::new(&r), "Scene::new")?;
        t.res(s.add(Instance { mesh: plate_m, material: ground, transform: Transform { pos: [0.0; 3], rot: flat, scale: [60.0, 60.0, 1.0] } }), "add")?;
        let cam = Camera::look_at([0.0, 1.7, 0.0], [0.0, 1.7, -10.0], [0.0, 1.0, 0.0], 1.0, W as f64 / H as f64, 0.1, f64::INFINITY);
        // the view's left side: inward normal (1, 0, -tx) through the eye, tx = tan(fov/2) aspect; the box's centre 0.2 m
        // outside it at 6 m, its sphere (radius sqrt(3) 0.1) 0.027 m outside
        let tx = crate::cpu::sincos(0.5).0 / crate::cpu::sincos(0.5).1 * W as f64 / H as f64;
        let x = -6.0 * tx - 0.2 * crate::cpu::sqrt(1.0 + tx * tx);
        t.res(s.add(Instance { mesh: cube_m, material: mats[0], transform: Transform { pos: [x, 0.1, -6.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.1; 3] } }), "add")?;
        s.set_camera(&cam);
        s.set_sun(&Sun { direction: [0.25, 1.0, 0.0], color: [0.7 * core::f32::consts::PI; 3], ambient: [0.3; 3] });
        t.res(s.set_shadows(Some(&Shadows { cascades: 4, size: 1024, distance: 40.0, split: 0.75, reach: 30.0 })), "set_shadows")?;
        let mut sft = SoftShadows::new(0.05);
        sft.max_texels = 24.0;
        t.res(s.set_soft_shadows(Some(&sft)), "soft")?;
        s.set_shadow_casters(false);
        let a = shot(t, dev, &mut off, &mut r, &mut s, "box, all casters")?;
        let na = listed(t, dev, &s)?;
        s.set_shadow_casters(true);
        let b = shot(t, dev, &mut off, &mut r, &mut s, "box, swept view")?;
        let nb = listed(t, dev, &s)?;
        let (n, m) = diff(&a, &b);
        t.ok(n == 0 && nb == na, &format!("{level}: a box just outside the view whose soft shadow the edge's pixels search: {n} pixels differ (largest {m}), casters {nb} of {na}"));
    }
    let share = if without > 0 { with as f64 / without as f64 } else { 1.0 };
    t.ok(same == pictures && share < 0.8, &format!("{level}: {same} of {pictures} pictures the same; the cascades drew {with} of {without} casters ({:.0} %)", share * 100.0));
    Some(())
}

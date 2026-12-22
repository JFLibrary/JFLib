// imptest -- (GAME2 wave 4b) render3dtest --test impostor: impostors (render3d::impostor::bake, Renderer::add_impostor;
// docs/RENDER3D.md "Impostoren").  The object: a red ball with a green box on its side and a blue post on top (each its
// colour, a texture with holes on the box: MASK).  Its impostor against the object itself drawn by render3d as meshes:
// orthographic views along a frame's direction (the coverage the same within a pixel's edge, the colour within a few
// steps), perspective views between the frames (the coverage within 6 %), the normals (a side lit and a side in shade the
// same way round), turned and scaled instances, the sun's shadow on a ground (the dark area within 12 %), the cross-fade
// from the object to its impostor as a detail level; the look path (sky light, soft shadows, HDR, occlusion) draws it;
// the bake twice the same bytes, its conventions against formulas of the test, what add_impostor refuses.

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use gpu::*;
use render3d::impostor::{ImpostorBake, ImpostorPart, bake, frame_axes, frame_dir, hemi_oct_dir};
use render3d::{Camera, Instance, Lod, Material, MeshId, Renderer, Scene, Sun, TextureData, Transform};

use crate::common::*;
use crate::cpu;
use crate::tests::{T, on_levels, shot};

pub fn impostor(t: &mut T) {
    // the conventions, without a GPU: the square's corners lie on the horizon, its middle points up, the frames' axes
    // across their direction
    let up = hemi_oct_dir(0.0, 0.0);
    let corners = [hemi_oct_dir(1.0, 1.0), hemi_oct_dir(-1.0, 1.0), hemi_oct_dir(1.0, -1.0), hemi_oct_dir(-1.0, -1.0)];
    let (mut worst, mut axes) = (0.0f64, 0.0f64);
    for j in 0..8 {
        for i in 0..8 {
            let d = frame_dir(i, j, 8);
            let (r, u) = frame_axes(d);
            axes = axes.max(cpu::dot(r, d).abs()).max(cpu::dot(u, d).abs()).max((cpu::dot(r, r) - 1.0).abs()).max((cpu::dot(u, u) - 1.0).abs());
            worst = worst.max((cpu::dot(d, d) - 1.0).abs());
            // (independent: the square's point of d by the formula of the shader, back to i, j)
            let s = d[0].abs() + d[1].abs() + d[2].abs();
            let (a, b) = (d[0] / s, d[2] / s);
            let (px, py) = (a + b, a - b);
            let (ii, jj) = ((px + 1.0) * 0.5 * 7.0, (py + 1.0) * 0.5 * 7.0);
            worst = worst.max((ii - i as f64).abs()).max((jj - j as f64).abs());
        }
    }
    t.ok(up[1] > 0.999999 && corners.iter().all(|c| c[1].abs() < 1e-12) && worst < 1e-9 && axes < 1e-9,
         &format!("frames: the square's middle up, its corners on the horizon, 64 directions back to their frames ({worst:.1e}), axes across them ({axes:.1e})"));
    on_levels(t, &mut |t, dev, level| { let _ = impostor_on(t, dev, level); });
}

const W: u32 = 256;
const H: u32 = 256;

/// the object: a ball of radius 1 at the origin (red), a box beside it (green, a texture with square holes: MASK), a post on
/// top (blue); (geometry, colour, texture)
fn object() -> Vec<(Geo, [f32; 4], bool)> {
    let mut b = ball(16, 24);
    for p in b.pos.iter_mut() {
        p[1] += 0.2;
    }
    let mut c = cube();
    for p in c.pos.iter_mut() {
        *p = [p[0] * 0.45 + 1.2, p[1] * 0.45 + 0.1, p[2] * 0.45];
    }
    let mut post = prism(8, 1.0);
    for p in post.pos.iter_mut() {
        *p = [p[0] * 0.12, p[1] * 0.8 + 1.9, p[2] * 0.12];
    }
    vec![(b, [0.8, 0.15, 0.1, 1.0], false), (c, [0.15, 0.7, 0.2, 1.0], true), (post, [0.15, 0.25, 0.85, 1.0], false)]
}

/// 32 x 32 texels, white, square holes of 8 texels on a grid of 16 (alpha 0)
fn holes() -> Vec<u8> {
    (0..32u32 * 32).flat_map(|i| {
        let (x, y) = (i % 32, i / 32);
        [255u8, 255, 255, if x % 16 < 8 && y % 16 < 8 { 0 } else { 255 }]
    }).collect()
}

fn baked() -> Option<ImpostorBake> {
    baked_as([1.0; 3])
}

/// the object with its colours times `tint`
fn baked_as(tint: [f32; 3]) -> Option<ImpostorBake> {
    let obj = object();
    let px = holes();
    let parts: Vec<ImpostorPart> = obj.iter().map(|(g, c, tex)| ImpostorPart {
        positions: &g.pos,
        normals: &g.nrm,
        uvs: &g.uv,
        indices: &g.idx,
        base_color: [c[0] * tint[0], c[1] * tint[1], c[2] * tint[2], c[3]],
        texture: tex.then(|| TextureData { width: 32, height: 32, rgba: &px, srgb: true, nearest: true }),
        alpha_cutoff: tex.then_some(0.5),
    }).collect();
    bake(&parts, 8, 64)
}

/// pixels that are not the clear colour
fn covered(img: &[u8]) -> Vec<bool> {
    img.chunks_exact(4).map(|p| !(p[0] == CLEAR8[0] && p[1] == CLEAR8[1] && p[2] == CLEAR8[2])).collect()
}

/// (pixels covered by one image only, by both, the mean absolute difference of the colours where both are)
fn compare(a: &[u8], b: &[u8]) -> (u32, u32, f64) {
    let (ca, cb) = (covered(a), covered(b));
    let (mut only, mut both, mut d) = (0u32, 0u32, 0.0f64);
    for k in 0..ca.len() {
        match (ca[k], cb[k]) {
            (true, true) => {
                both += 1;
                for q in 0..3 {
                    d += (a[k * 4 + q] as f64 - b[k * 4 + q] as f64).abs() / 3.0;
                }
            }
            (true, false) | (false, true) => only += 1,
            _ => {}
        }
    }
    (only, both, if both > 0 { d / both as f64 } else { 0.0 })
}

/// pixels within `reach` of an edge of the coverage (where a pixel's coverage legitimately differs: an atlas texel is
/// several pixels here, its coverage filtered bilinearly)
fn edge(c: &[bool], reach: i64) -> Vec<bool> {
    let mut e = vec![false; c.len()];
    for y in 0..H as i64 {
        for x in 0..W as i64 {
            let k = (y * W as i64 + x) as usize;
            'near: for dy in -reach..=reach {
                for dx in -reach..=reach {
                    let (xx, yy) = (x + dx, y + dy);
                    if xx >= 0 && yy >= 0 && xx < W as i64 && yy < H as i64 && c[(yy * W as i64 + xx) as usize] != c[k] {
                        e[k] = true;
                        break 'near;
                    }
                }
            }
        }
    }
    e
}

fn impostor_on(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let Some(b) = baked() else {
        t.ok(false, &format!("{level}: the bake"));
        return None;
    };
    let again = baked()?;
    t.ok(again == b, &format!("{level}: baked twice: the same bytes ({} x {} frames of {} texels, radius {:.4})", b.frames, b.frames, b.size, b.radius));
    let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new")?;
    // what add_impostor refuses
    let inv = |x: gpu::Result<MeshId>| matches!(x, Err(GpuError::Invalid(_)));
    let mut short = b.clone();
    short.albedo.pop();
    let mut big = b.clone();
    big.frames = 64;
    let mut nan = b.clone();
    nan.radius = f32::NAN;
    let refused = [inv(r.add_impostor(&short)), inv(r.add_impostor(&big)), inv(r.add_impostor(&nan))];
    t.ok(refused.iter().all(|&x| x), &format!("{level}: add_impostor refuses {} of 3 (atlas short, too many frames, no radius)", refused.iter().filter(|&&x| x).count()));
    let imp = t.res(r.add_impostor(&b), "add_impostor")?;
    t.ok(r.is_impostor(imp) && r.mesh_info(imp).is_some_and(|m| (m.radius - b.radius as f64).abs() < 1e-6), &format!("{level}: an impostor mesh with the baked sphere"));
    // the object as meshes, a material each (the box's with the texture and its cutoff)
    let obj = object();
    let px = holes();
    let tex = t.res(r.add_texture(&TextureData { width: 32, height: 32, rgba: &px, srgb: true, nearest: true }), "add_texture")?;
    let mut parts = Vec::new();
    for (g, c, textured) in &obj {
        let mesh = t.res(r.add_mesh(&g.data()), "add_mesh")?;
        let mut m = Material::color(c[0], c[1], c[2]);
        m.roughness = 0.85;
        if *textured {
            m.base_color_texture = Some(render3d::TextureRef { texture: tex, sampling: render3d::Sampling::NEAREST });
            m.alpha_cutoff = Some(0.5);
        }
        parts.push((mesh, t.res(r.add_material(&m), "add_material")?));
    }
    let white = t.res(r.add_material(&Material { roughness: 0.85, ..Material::color(1.0, 1.0, 1.0) }), "add_material")?;
    let mut off = t.res(Off::new(dev, W, H, Format::Rgba8Unorm), "target")?;
    let sun = Sun { direction: [0.4, 0.8, 0.45], color: [0.7 * core::f32::consts::PI; 3], ambient: [0.3; 3] };
    let mut meshes = t.res(Scene::new(&r), "Scene::new")?;
    let mut card = t.res(Scene::new(&r), "Scene::new")?;
    meshes.set_sun(&sun);
    card.set_sun(&sun);
    for &(mesh, material) in &parts {
        t.res(meshes.add(Instance { mesh, material, transform: Transform::at([0.0; 3]) }), "add")?;
    }
    let ci = t.res(card.add(Instance { mesh: imp, material: white, transform: Transform::at([0.0; 3]) }), "add")?;
    let c = [b.center[0] as f64, b.center[1] as f64, b.center[2] as f64];
    // orthographic views along frames: (i, j) of 8
    let (mut worst_only, mut worst_d) = (0.0f64, 0.0f64);
    for (i, j) in [(0u32, 0u32), (7, 0), (3, 4), (5, 2), (7, 7), (2, 6)] {
        let d = frame_dir(i, j, 8);
        let (_, upv) = frame_axes(d);
        let eye = [c[0] + d[0] * 10.0, c[1] + d[1] * 10.0, c[2] + d[2] * 10.0];
        let cam = Camera::ortho_at(eye, c, upv, 2.2 * b.radius as f64, 1.0, 0.1, 30.0);
        meshes.set_camera(&cam);
        card.set_camera(&cam);
        let a = shot(t, dev, &mut off, &mut r, &mut meshes, "meshes")?;
        let p = shot(t, dev, &mut off, &mut r, &mut card, "impostor")?;
        // (a frame's 64 texels over the 2.2 radii of the view's 256 pixels: a texel is 3.6 pixels)
        let e = edge(&covered(&a), 4);
        let (ca, cp) = (covered(&a), covered(&p));
        let only = (0..ca.len()).filter(|&k| ca[k] != cp[k] && !e[k]).count();
        let (_, both, md) = compare(&a, &p);
        let share = only as f64 / both.max(1) as f64;
        worst_only = worst_only.max(share);
        worst_d = worst_d.max(md);
        t.ok(share < 0.01 && md < 14.0, &format!("{level}: along frame ({i}, {j}): {only} pixels covered by one alone off the edges ({:.2} % of {both}), colours {md:.1} steps apart", share * 100.0));
    }
    // perspective views between frames, an instance turned and scaled
    let turn = quat([0.3, 1.0, 0.1], 0.9);
    for (k, (az, el)) in [(20.0f64, 10.0f64), (75.0, 35.0), (160.0, 55.0), (250.0, 3.0)].iter().enumerate() {
        let (sa, ca_) = cpu::sincos(az.to_radians());
        let (se, ce) = cpu::sincos(el.to_radians());
        let dir = [sa * ce, se, ca_ * ce];
        let at = [5.0, 1.0, -3.0];
        let sc = 1.7f32;
        let (centre, _) = cpu::world_sphere(c, 1.0, at, turn, [sc; 3]);
        let eye = [centre[0] + dir[0] * 14.0, centre[1] + dir[1] * 14.0, centre[2] + dir[2] * 14.0];
        let cam = Camera::look_at(eye, centre, [0.0, 1.0, 0.0], 0.5, 1.0, 0.1, f64::INFINITY);
        let tr = Transform { pos: at, rot: turn, scale: [sc; 3] };
        let mut m2 = t.res(Scene::new(&r), "Scene::new")?;
        m2.set_sun(&sun);
        for &(mesh, material) in &parts {
            t.res(m2.add(Instance { mesh, material, transform: tr }), "add")?;
        }
        t.res(card.set_transform(ci, &tr), "set_transform")?;
        m2.set_camera(&cam);
        card.set_camera(&cam);
        let a = shot(t, dev, &mut off, &mut r, &mut m2, "meshes")?;
        let p = shot(t, dev, &mut off, &mut r, &mut card, "impostor")?;
        let (ca, cp) = (covered(&a), covered(&p));
        let (na, np) = (ca.iter().filter(|&&x| x).count(), cp.iter().filter(|&&x| x).count());
        let inter = (0..ca.len()).filter(|&q| ca[q] && cp[q]).count();
        let iou = inter as f64 / (na + np - inter).max(1) as f64;
        // the lit side and the side in shade the same way round: the mean brightness of the left and right halves
        let half = |img: &[u8], c: &[bool], left: bool| -> f64 {
            let (mut s, mut n) = (0.0f64, 0.0f64);
            for (q, px) in img.chunks_exact(4).enumerate() {
                if c[q] && ((q as u32 % W) < W / 2) == left {
                    s += px[0] as f64 + px[1] as f64 + px[2] as f64;
                    n += 1.0;
                }
            }
            s / n.max(1.0)
        };
        let ga = half(&a, &ca, true) - half(&a, &ca, false);
        let gp = half(&p, &cp, true) - half(&p, &cp, false);
        // (between frames four pictures blend: their silhouettes differ a little)
        t.ok(iou > 0.8 && (ga * gp > 0.0 || ga.abs() < 15.0), &format!("{level}: view {k} between frames, turned and scaled 1.7: coverage {na} meshes, {np} impostor, overlap {:.1} %; light left minus right {ga:.0} and {gp:.0}", iou * 100.0));
        drop(m2);
    }
    t.res(card.set_transform(ci, &Transform::at([0.0; 3])), "set_transform")?;
    // the sun's shadow on a ground
    let plate_m = t.res(r.add_mesh(&plate().data()), "add_mesh")?;
    let flat = quat([1.0, 0.0, 0.0], -core::f64::consts::FRAC_PI_2);
    let ground = Instance { mesh: plate_m, material: white, transform: Transform { pos: [0.0, -0.9, 0.0], rot: flat, scale: [8.0, 8.0, 1.0] } };
    t.res(meshes.add(ground), "add")?;
    t.res(card.add(ground), "add")?;
    let sh = render3d::Shadows { cascades: 2, size: 1024, distance: 30.0, ..render3d::Shadows::DEFAULT };
    let top = Camera::ortho_at([0.0, 15.0, 0.01], [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], 12.0, 1.0, 0.1, 40.0);
    let mut darks = [0usize; 2];
    for (k, s) in [&mut meshes, &mut card].into_iter().enumerate() {
        t.res(s.set_shadows(Some(&sh)), "set_shadows")?;
        s.set_camera(&top);
        let img = shot(t, dev, &mut off, &mut r, s, "shadow")?;
        // the ground's shaded pixels outside the object's own (near-white plate: dark where the sun is blocked)
        darks[k] = img.chunks_exact(4).filter(|p| p[0] == p[1] && p[1] == p[2] && p[0] < 150).count();
    }
    let ratio = darks[1] as f64 / darks[0].max(1) as f64;
    t.ok((0.88..=1.12).contains(&ratio) && darks[0] > 200, &format!("{level}: the shadow on the ground: {} pixels of the meshes', {} of the impostor's ({:.0} %)", darks[0], darks[1], ratio * 100.0));
    for s in [&mut meshes, &mut card] {
        t.res(s.set_shadows(None), "set_shadows")?;
    }
    // the cross-fade from the object to its impostor: the ball's last level the impostor, the box's and the post's none, their
    // thresholds scaled by their spheres against the ball's (far away the distances are alike: they switch together)
    let below = 0.3f32;
    t.res(r.set_lods(parts[0].0, &[Lod { mesh: Some(imp), below }]), "set_lods")?;
    let rb = r.cull_sphere(parts[0].0).map_or(1.0, |x| x.1);
    for k in 1..3 {
        let rk = r.mesh_info(parts[k].0).map_or(1.0, |m| m.radius);
        t.res(r.set_lods(parts[k].0, &[Lod { mesh: None, below: below * (rk / rb) as f32 }]), "set_lods")?;
    }
    meshes.set_lod_fade(0.4);
    meshes.set_occlusion(false);
    let (cc, rad) = r.cull_sphere(parts[0].0).unwrap_or(([0.0; 3], 1.0));
    let fy = 1.0 / (cpu::sincos(0.25).0 / cpu::sincos(0.25).1);
    let mut seen = Vec::new();
    for size in [0.5f64, 0.36, 0.25] {
        let d = rad * fy / size;
        let cam = Camera::look_at([cc[0] + 0.3 * d, cc[1] + 0.2 * d, cc[2] + d], cc, [0.0, 1.0, 0.0], 0.5, 1.0, 0.1, f64::INFINITY);
        meshes.set_camera(&cam);
        let img = shot(t, dev, &mut off, &mut r, &mut meshes, "fade")?;
        let lists = meshes.lists();
        let got = crate::lodtest::read(t, dev, &meshes, meshes.draws_buffer(), meshes.visible_buffer())?;
        let on_imp = got.iter().filter(|(_, l)| lists[*l as usize].mesh == imp).count();
        let on_ball = got.iter().filter(|(_, l)| lists[*l as usize].mesh == parts[0].0).count();
        seen.push((size, on_ball, on_imp, covered(&img).iter().filter(|&&x| x).count()));
    }
    let ok = seen[0].1 == 1 && seen[0].2 == 0 && seen[1].1 == 1 && seen[1].2 == 1 && seen[2].1 == 0 && seen[2].2 == 1 && seen.iter().all(|s| s.3 > 100);
    t.ok(ok, &format!("{level}: the object fades into its impostor: (size, ball listed, impostor listed, pixels) {seen:?}"));
    // the look path draws impostors: sky light, soft shadows, HDR with exposure, occlusion
    t.res(card.set_sky_light(Some(&render3d::SkyLight::new([0.55, 0.7, 0.95], [0.35, 0.33, 0.3]))), "sky")?;
    t.res(card.set_soft_shadows(Some(&render3d::SoftShadows::new(0.02))), "soft")?;
    t.res(card.set_shadows(Some(&sh)), "set_shadows")?;
    t.res(card.set_ao(Some(&render3d::Ao::new(1.2))), "ao")?;
    let cam = Camera::look_at([4.0, 2.0, 6.0], c, [0.0, 1.0, 0.0], 0.6, 1.0, 0.1, f64::INFINITY);
    card.set_camera(&cam);
    let img = shot(t, dev, &mut off, &mut r, &mut card, "look")?;
    let lit = img.chunks_exact(4).filter(|p| p[0] > p[1] + 20 && p[0] > p[2] + 20).count();
    t.ok(lit > 500 && card.look_path() >= 2, &format!("{level}: in the picture of style 1 (path {}): {lit} red pixels of the ball", card.look_path()));
    // (GAME2, the terrain wave) add_impostor_tinted: its material's colour on it = the object baked in that colour; add_impostor's has none
    let tint = [0.35f32, 0.9, 0.55];
    let coloured = t.res(r.add_material(&Material { roughness: 0.85, ..Material::color(tint[0], tint[1], tint[2]) }), "add_material")?;
    let bt = baked_as(tint)?;
    let (ti, bi) = (t.res(r.add_impostor_tinted(&b), "add_impostor_tinted")?, t.res(r.add_impostor(&bt), "add_impostor")?);
    for look in [false, true] {
        let mut shots = Vec::new();
        for (mesh, material) in [(ti, coloured), (bi, white), (imp, coloured), (imp, white)] {
            let mut s = t.res(Scene::new(&r), "Scene::new")?;
            s.set_sun(&sun);
            if look {
                t.res(s.set_sky_light(Some(&render3d::SkyLight::new([0.55, 0.7, 0.95], [0.35, 0.33, 0.3]))), "sky")?;
            }
            t.res(s.add(Instance { mesh, material, transform: Transform::at([0.0; 3]) }), "add")?;
            s.set_camera(&cam);
            shots.push(shot(t, dev, &mut off, &mut r, &mut s, "tint")?);
        }
        let worst = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(255);
        let (same, untouched, tells) = (worst(&shots[0], &shots[1]), worst(&shots[2], &shots[3]), worst(&shots[0], &shots[3]));
        t.ok(same <= 3 && untouched == 0 && tells > 40, &format!("{level}: a tinted impostor{}: {same} of 255 from one baked in that colour, an untinted one the same whatever its material ({untouched}); the test can tell ({tells})", if look { " in the picture of style 1" } else { "" }));
    }
    // (GAME2, the terrain wave) the levels worked out before: the same impostor
    let leer = render3d::impostor::ImpostorBake { albedo: Vec::new(), normal: Vec::new(), ..b.clone() };
    let mut shots = Vec::new();
    let levels = |c: bool| b.levels(c);
    let (Some(own), Some(other)) = (levels(r.compressed_textures()), levels(!r.compressed_textures())) else {
        t.ok(false, &format!("{level}: ImpostorBake::levels gives none"));
        return None;
    };
    let mut meshes = vec![ti];
    for l in [&own, &other] {
        meshes.push(t.res(r.add_impostor_levels(&leer, l, true), "add_impostor_levels")?);
    }
    for mesh in meshes {
        let mut s = t.res(Scene::new(&r), "Scene::new")?;
        s.set_sun(&sun);
        t.res(s.add(Instance { mesh, material: coloured, transform: Transform::at([0.0; 3]) }), "add")?;
        s.set_camera(&cam);
        shots.push(shot(t, dev, &mut off, &mut r, &mut s, "levels")?);
    }
    let worst = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(255);
    // (BC7 moves the coverage a little: a few pixels of the outline come or go)
    let far = shots[0].chunks_exact(4).zip(shots[2].chunks_exact(4)).filter(|(x, y)| worst(x, y) > 24).count();
    let (same, all) = (worst(&shots[0], &shots[1]), shots[0].len() / 4);
    let inv = matches!(r.add_impostor(&leer), Err(gpu::GpuError::Invalid(_)));
    t.ok(same == 0 && far * 200 < all && inv && levels(true) != levels(false), &format!("{level}: with its levels worked out before the same impostor ({same}), with the other format's {far} of {all} pixels another; without levels an empty bake is refused"));
    Some(())
}

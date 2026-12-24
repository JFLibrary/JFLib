// leaftest -- (GAME2, the region's trees) render3dtest --test leaves: what makes a tree change with the distance as smoothly as the distance does
// (docs/RENDER3D.md "Bäume ohne sichtbare Stufen").  Cards that thin out (Leaves::cards): together they cover as much whatever their share, a card
// never grows or shrinks by a step, the shader has each as large as Leaves::card_size says (against a mesh of cards made that large, both looks);
// a deep impostor (impostor::bake_fine, Renderer::add_impostor_deep) against its object from near by, where a flat one's four pictures lie apart; a
// mesh's own band of the levels' cross-fade (Renderer::set_lod_band) in a scene that has none.

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use gpu::*;
use render3d::impostor::{bake_fine, ImpostorBake, ImpostorPart};
use render3d::{Camera, Instance, Leaves, Lod, Material, MaterialDesc, MeshData, MeshId, Renderer, Scene, Sun, TexelFormat, TextureData, TextureLevels, Transform};

use crate::common::*;
use crate::cpu;
use crate::tests::{on_levels, shot, T};

const W: u32 = 320;
const H: u32 = 320;
/// cards a side, metres from one to the next, a card's side
const N: usize = 8;
const JE: f32 = 0.5;
const SEITE: f32 = 0.4;

pub fn leaves(t: &mut T) {
    // ---- without a GPU: what they cover together, how smoothly a card goes
    let (mut lo, mut hi, mut sprung) = (f32::MAX, 0.0f32, 0.0f32);
    for k in 0..=200 {
        let share = Leaves::CARD_LEAST + (1.0 - Leaves::CARD_LEAST) * k as f32 / 200.0;
        let all: f32 = (0..64).map(|r| { let s = Leaves::card_size(r, share); s * s }).sum::<f32>() / 64.0;
        (lo, hi) = (lo.min(all), hi.max(all));
        for r in 0..64 {
            sprung = sprung.max((Leaves::card_size(r, share) - Leaves::card_size(r, (share - 0.001).max(Leaves::CARD_LEAST))).abs());
        }
    }
    t.ok(lo > 0.97 && hi < 1.03, &format!("64 cards cover {lo:.3} to {hi:.3} of what they are, whatever their share"));
    t.ok(sprung < 0.02, &format!("a thousandth of the share changes no card by more than {sprung:.4} of its size"));
    on_levels(t, &mut |t, dev, level| { let _ = leaves_on(t, dev, level); });
}

/// the cards in the plane z = 0, facing +z, each so many times as large about its middle; `marked`: with what Leaves::cards reads from the corners
fn cards(size: &dyn Fn(u32) -> f32, marked: bool) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) {
    let (mut p, mut n, mut u, mut i) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for k in 0..N * N {
        // (their turns mixed)
        let turn = (k * 29 % 64) as u32;
        let (x, y) = (((k % N) as f32 - 0.5 * (N as f32 - 1.0)) * JE, ((k / N) as f32 - 0.5 * (N as f32 - 1.0)) * JE);
        let h = 0.5 * SEITE * size(turn);
        let e = p.len() as u32;
        for (c, (a, b)) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].into_iter().enumerate() {
            p.push([x + a * h, y + b * h, 0.0]);
            n.push([0.0, 0.0, 1.0]);
            let (tu, tv) = (0.5 + 0.4 * a, 0.5 - 0.4 * b);
            u.push(if marked { [tu + 8.0 * c as f32, tv + turn as f32] } else { [tu, tv] });
        }
        i.extend([e, e + 1, e + 2, e, e + 2, e + 3]);
    }
    (p, n, u, i)
}

fn not_clear(img: &[u8]) -> Vec<bool> {
    img.chunks_exact(4).map(|p| (0..3).any(|k| p[k].abs_diff(CLEAR8[k]) > 2)).collect()
}

/// a ball with three arms, one straight at some of the frames
fn object() -> Vec<(Geo, [f32; 4])> {
    let mut ball = ball(16, 24);
    for p in ball.pos.iter_mut() {
        *p = p.map(|v| 0.7 * v);
    }
    let mut v = vec![(ball, [0.8, 0.15, 0.1, 1.0])];
    for (d, c) in [([0.0f32, 0.0f32, 1.0f32], [0.15, 0.7, 0.2, 1.0]), ([0.94, 0.0, -0.34], [0.15, 0.25, 0.85, 1.0]), ([-0.8, 0.5, -0.33], [0.8, 0.7, 0.1, 1.0])] {
        let mut a = cube();
        for p in a.pos.iter_mut() {
            *p = [p[0] * 0.18 + 1.0 * d[0], p[1] * 0.18 + 1.0 * d[1], p[2] * 0.18 + 1.0 * d[2]];
        }
        v.push((a, c));
    }
    v
}

fn fine() -> Option<ImpostorBake> {
    let obj = object();
    let parts: Vec<ImpostorPart> = obj.iter().map(|(g, c)| ImpostorPart { positions: &g.pos, normals: &g.nrm, uvs: &g.uv, indices: &g.idx, base_color: *c, texture: None, alpha_cutoff: None }).collect();
    bake_fine(&parts, 8, 64, 4)
}

/// an atlas with its smaller levels, each the mean of four
fn levels(px: &[u8], n: u32) -> Vec<Vec<u8>> {
    let mut v = vec![px.to_vec()];
    let mut n = n as usize;
    while n > 1 {
        let (a, h) = (&v[v.len() - 1], n / 2);
        let mut b = Vec::with_capacity(h * h * 4);
        for y in 0..h {
            for x in 0..h {
                for k in 0..4 {
                    let s: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(i, j)| a[((2 * y + j) * n + 2 * x + i) * 4 + k] as u32).sum();
                    b.push((s / 4) as u8);
                }
            }
        }
        v.push(b);
        n = h;
    }
    v
}

/// (as many hands as one, the last job first)
fn rueckwaerts(jobs: Vec<alloc::boxed::Box<dyn FnOnce() + Send + '_>>) {
    for f in jobs.into_iter().rev() {
        f()
    }
}

fn leaves_on(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new")?;
    let mut off = t.res(Off::new(dev, W, H, Format::Rgba8Unorm), "target")?;
    let sun = Sun { direction: [0.3, 0.5, 0.8], color: [0.7 * core::f32::consts::PI; 3], ambient: [0.3; 3] };
    // ---- the shader's cards against cards made as large
    let px = [255u8; 8 * 8 * 4];
    let tex = t.res(r.add_texture(&TextureData { width: 8, height: 8, rgba: &px, srgb: true, nearest: true }), "add_texture")?;
    let mut stoff = |cards: bool| {
        let mut d = MaterialDesc::new(Material { roughness: 1.0, alpha_cutoff: Some(0.5), base_color_texture: Some(render3d::TextureRef { texture: tex, sampling: render3d::Sampling::NEAREST }), ..Material::color(0.4, 0.6, 0.2) });
        let mut l = Leaves::new(0.4, 0.0);
        l.cards = cards;
        (d.double_sided, d.leaves) = (true, Some(l));
        r.add_material_desc(&d)
    };
    let (mit, ohne) = (t.res(stoff(true), "add_material")?, t.res(stoff(false), "add_material")?);
    let g = cards(&|_| 1.0, true);
    let mesh = t.res(r.add_mesh(&MeshData { positions: &g.0, normals: &g.1, uvs: &g.2, indices: &g.3 }), "add_mesh")?;
    let fov = 0.6f64;
    let fy = { let (s, c) = cpu::sincos(0.5 * fov); c / s };
    for look in [false, true] {
        let (mut worst, mut seen) = (0.0f64, Vec::new());
        for d in [12.0f64, 26.0, 40.0, 80.0] {
            // (a card's own distance and diagonal: they lie in a plane before the eye, those at the rim a little farther)
            let von = |k: usize| { let (x, y) = (((k % N) as f64 - 0.5 * (N as f64 - 1.0)) * JE as f64, ((k / N) as f64 - 0.5 * (N as f64 - 1.0)) * JE as f64); cpu::sqrt(x * x + y * y + d * d) };
            let gross = |turn: u32| {
                let k = (0..N * N).find(|k| (k * 29 % 64) as u32 == turn).unwrap_or(0);
                Leaves::card_size(turn, Leaves::card_share((SEITE as f64 * core::f64::consts::SQRT_2 * fy / von(k)) as f32))
            };
            let s = cards(&gross, false);
            let soll = t.res(r.add_mesh(&MeshData { positions: &s.0, normals: &s.1, uvs: &s.2, indices: &s.3 }), "add_mesh")?;
            // (as large in the picture whatever the distance: the eye stays, the view narrows by a crop is not to be had here; so fewer pixels far away)
            let cam = Camera::look_at([0.0, 0.0, d], [0.0; 3], [0.0, 1.0, 0.0], fov, 1.0, 0.1, f64::INFINITY);
            let mut img = Vec::new();
            for (mesh, material) in [(mesh, mit), (soll, ohne)] {
                let mut sc = t.res(Scene::new(&r), "Scene::new")?;
                sc.set_sun(&sun);
                sc.set_occlusion(false);
                if look {
                    t.res(sc.set_sky_light(Some(&render3d::SkyLight::new([0.55, 0.7, 0.95], [0.35, 0.33, 0.3]))), "sky")?;
                }
                sc.set_camera(&cam);
                t.res(sc.add(Instance { mesh, material, transform: Transform::at([0.0; 3]) }), "add")?;
                img.push(shot(t, dev, &mut off, &mut r, &mut sc, "cards")?);
            }
            let (a, b) = (not_clear(&img[0]), not_clear(&img[1]));
            let (na, nb) = (a.iter().filter(|x| **x).count(), b.iter().filter(|x| **x).count());
            let only = a.iter().zip(&b).filter(|(a, b)| a != b).count();
            worst = worst.max(only as f64 / nb.max(1) as f64);
            seen.push((d as u32, na, nb, only));
            t.res(r.remove_mesh(soll), "remove_mesh")?;
        }
        t.ok(worst < 0.02 && seen.iter().all(|s| s.2 > 60), &format!("{level}: the shader's cards as large as Leaves::card_size says{}: (metres, pixels, pixels of cards made so, of one alone) {seen:?}", if look { ", the look of style 1" } else { "" }));
    }
    // ---- a deep impostor from near by, between its frames
    let Some(b) = fine() else {
        t.ok(false, &format!("{level}: bake_fine"));
        return None;
    };
    let n = b.atlas();
    let (la, ln) = (levels(&b.albedo, n), levels(&b.normal, n));
    let (ra, rn): (Vec<&[u8]>, Vec<&[u8]>) = (la.iter().map(|l| &l[..]).collect(), ln.iter().map(|l| &l[..]).collect());
    let (ta, tn) = (TextureLevels { size: n, format: TexelFormat::Rgba8, srgb: true, levels: &ra }, TextureLevels { size: n, format: TexelFormat::Rgba8, srgb: false, levels: &rn });
    let bad = r.add_impostor_deep(&b, 1.0, &tn, &ta);
    t.ok(matches!(bad, Err(GpuError::Invalid(_))), &format!("{level}: add_impostor_deep refuses colours that are not sRGB"));
    let tief = t.res(r.add_impostor_deep(&b, 1.0, &ta, &tn), "add_impostor_deep")?;
    let flach = t.res(r.add_impostor_levels(&b, 1.0, &ta, &tn), "add_impostor_levels")?;
    let weiss = t.res(r.add_material(&Material { roughness: 0.9, ..Material::color(1.0, 1.0, 1.0) }), "add_material")?;
    let mut teile = Vec::new();
    for (g, c) in object() {
        let m = t.res(r.add_mesh(&g.data()), "add_mesh")?;
        teile.push((m, t.res(r.add_material(&Material { roughness: 0.9, ..Material::color(c[0], c[1], c[2]) }), "add_material")?));
    }
    let mitte = b.center.map(|v| v as f64);
    let mut summe = [0.0f64; 2];
    let mut schlecht = 1.0f64;
    let blicke = [(23.0f64, 9.0f64), (71.0, 20.0), (130.0, 34.0), (200.0, 6.0), (287.0, 48.0), (341.0, 15.0)];
    for (az, el) in blicke {
        let ((sa, ca), (se, ce)) = (cpu::sincos(az.to_radians()), cpu::sincos(el.to_radians()));
        let weit = 3.2 * b.radius as f64;
        let auge = [mitte[0] + sa * ce * weit, mitte[1] + se * weit, mitte[2] + ca * ce * weit];
        let cam = Camera::look_at(auge, mitte, [0.0, 1.0, 0.0], 0.8, 1.0, 0.1, f64::INFINITY);
        let mut bild = |liste: &[(MeshId, render3d::MaterialId)]| -> Option<Vec<bool>> {
            let mut sc = t.res(Scene::new(&r), "Scene::new")?;
            sc.set_sun(&sun);
            sc.set_occlusion(false);
            sc.set_camera(&cam);
            for (mesh, material) in liste {
                t.res(sc.add(Instance { mesh: *mesh, material: *material, transform: Transform::at([0.0; 3]) }), "add")?;
            }
            Some(not_clear(&shot(t, dev, &mut off, &mut r, &mut sc, "deep")?))
        };
        let soll = bild(&teile)?;
        for (k, m) in [tief, flach].into_iter().enumerate() {
            let ist = bild(&[(m, weiss)])?;
            let (und, oder) = soll.iter().zip(&ist).fold((0u32, 0u32), |s, (a, b)| (s.0 + u32::from(*a && *b), s.1 + u32::from(*a || *b)));
            let gleich = und as f64 / oder.max(1) as f64;
            summe[k] += gleich / blicke.len() as f64;
            if k == 0 {
                schlecht = schlecht.min(gleich);
            }
        }
    }
    t.ok(summe[0] > 0.90 && schlecht > 0.85 && summe[0] > summe[1] + 0.02, &format!("{level}: from 3.2 radii away, between the frames, a deep impostor covers the same as its object by {:.1} % (at worst {:.1} %), a flat one by {:.1} %", 100.0 * summe[0], 100.0 * schlecht, 100.0 * summe[1]));
    // ---- many hands send a large scene anew: the same picture as one thread's, whoever does which part first
    let mut paar = Vec::new();
    for hands in [None, Some(&rueckwaerts as render3d::Hands)] {
        let mut sc = t.res(Scene::new(&r), "Scene::new")?;
        sc.set_hands(hands);
        sc.set_sun(&sun);
        for k in 0..40_000 {
            let (x, z) = ((k % 200) as f64 * 3.0 - 300.0, (k / 200) as f64 * 3.0 - 300.0);
            t.res(sc.add(Instance { mesh: teile[k % 4].0, material: teile[k * 7 % 4].1, transform: Transform::at([x + 5000.0, 0.0, z]) }), "add")?;
        }
        sc.set_camera(&Camera::look_at([5000.0, 60.0, 90.0], [5000.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.9, 1.0, 0.1, f64::INFINITY));
        shot(t, dev, &mut off, &mut r, &mut sc, "hands")?;
        sc.set_origin([4096.0, 0.0, 0.0]);
        paar.push(shot(t, dev, &mut off, &mut r, &mut sc, "hands")?);
    }
    t.ok(paar[0] == paar[1] && not_clear(&paar[0]).iter().filter(|x| **x).count() > 5000, &format!("{level}: 40000 instances sent anew by many hands for a new origin: the same picture"));
    // ---- a mesh's own band in a scene without one
    let (kugel, stoff) = teile[0];
    t.ok(r.set_lod_band(kugel, 2.5).is_err() && r.set_lod_band(kugel, 0.6).is_ok() && r.lod_band(kugel) > 0.55 && r.lod_band(tief) == 0.0, &format!("{level}: set_lod_band 0.6 (2.5 refused)"));
    t.res(r.set_lods(kugel, &[Lod { mesh: Some(tief), below: 0.3 }]), "set_lods")?;
    let mut sc = t.res(Scene::new(&r), "Scene::new")?;
    // (and room for more than there are, made at once)
    sc.reserve_instances(20_000);
    sc.set_sun(&sun);
    sc.set_occlusion(false);
    t.res(sc.add(Instance { mesh: kugel, material: stoff, transform: Transform::at([0.0; 3]) }), "add")?;
    let (c, rad) = r.cull_sphere(kugel).unwrap_or(([0.0; 3], 1.0));
    let fy = { let (s, c) = cpu::sincos(0.25); c / s };
    let mut seen = Vec::new();
    for size in [0.60f64, 0.40, 0.25] {
        let d = rad * fy / size;
        sc.set_camera(&Camera::look_at([c[0], c[1], c[2] + d], c, [0.0, 1.0, 0.0], 0.5, 1.0, 0.1, f64::INFINITY));
        shot(t, dev, &mut off, &mut r, &mut sc, "band")?;
        let lists = sc.lists();
        let got = crate::lodtest::read(t, dev, &sc, sc.draws_buffer(), sc.visible_buffer())?;
        let on = |m: MeshId| got.iter().filter(|(_, l)| lists[*l as usize].mesh == m).count();
        seen.push((size, on(kugel), on(tief)));
    }
    t.ok(seen.iter().map(|s| (s.1, s.2)).eq([(1, 0), (1, 1), (0, 1)]), &format!("{level}: a mesh's own band fades it where the scene has none: (size, itself, its level) {seen:?}"));
    Some(())
}

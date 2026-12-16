// lodbiastest -- (GAME2 before wave 5, S31) render3dtest --test lodbias: Scene::set_lod_bias, the detail levels' choice by an
// instance's projected size times a bias (docs/RENDER3D.md "Detailstufen").  A cube with one level, a ball, below a threshold;
// cubes in a row at distances where their size lies at 1.25, 1.8 and 3 times the threshold, and 0.7 times it:
//   - bias 1 (the default) draws them as a scene without the bias does, pixel for pixel (and as the cube and the ball placed
//     directly by the CPU's pick: the first three cubes, the last a ball);
//   - bias 0.5 draws the first two as balls (their size halved is below the threshold), the third still a cube: the same
//     picture as the CPU's pick for half the size, placed directly;
//   - bias 2 draws all four as cubes;
//   - a bias that is not finite or not above 0 is 1.
// Voll and Basis.

use alloc::format;
use alloc::vec::Vec;

use gpu::*;
use render3d::{Camera, Instance, Lod, Material, MeshId, Renderer, Scene, Transform};

use crate::common::*;
use crate::tests::{T, on_levels, shot, sun_of};

pub fn lodbias(t: &mut T) {
    on_levels(t, &mut |t, dev, level| {
        let _ = run(t, dev, level);
    });
}

const BELOW: f32 = 0.2;

/// the cubes' places along -z and the sizes (r fy / d) they have there, for the camera at the origin looking along -z
fn places(r: &Renderer, cam: &Camera) -> Vec<([f64; 3], f64)> {
    let (_, rad) = r.cull_sphere(MeshId(0)).unwrap_or(([0.0; 3], 1.0));
    let (s, c) = crate::cpu::sincos(cam.fov_y * 0.5);
    let fy = c / s;
    let mut v = Vec::new();
    for (k, factor) in [1.25f64, 1.8, 3.0, 0.7].iter().enumerate() {
        let size = BELOW as f64 * factor;
        let d = rad * fy / size;
        let x = (k as f64 - 1.5) * 0.12 * d;
        // (the sphere's centre at distance d: x and z so that it is d from the eye)
        let z = -crate::cpu::sqrt(d * d - x * x);
        v.push(([x, 0.0, z], size));
    }
    v
}

fn run(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let (w, h) = (320u32, 180u32);
    let mut off = t.res(Off::new(dev, w, h, Format::Rgba8Unorm), "target")?;
    let cam = Camera::look_at([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], 0.8, w as f64 / h as f64, 0.05, f64::INFINITY);
    // a renderer: the cube (0) with its level the ball (1), a material
    let stage = |t: &mut T, levels: bool| -> Option<(Renderer, Scene, render3d::MaterialId)> {
        let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new")?;
        t.res(r.add_mesh(&cube().data()), "add_mesh")?;
        t.res(r.add_mesh(&ball(8, 12).data()), "add_mesh")?;
        let mat = t.res(r.add_material(&Material::color(0.8, 0.5, 0.3)), "add_material")?;
        if levels {
            t.res(r.set_lods(MeshId(0), &[Lod { mesh: Some(MeshId(1)), below: BELOW }]), "set_lods")?;
        }
        let mut s = t.res(Scene::new(&r), "Scene::new")?;
        s.set_sun(&sun_of());
        s.set_camera(&cam);
        Some((r, s, mat))
    };
    let (mut r, mut s, mat) = stage(t, true)?;
    let list = places(&r, &cam);
    for (p, _) in &list {
        t.res(s.add(Instance { mesh: MeshId(0), material: mat, transform: Transform::at(*p) }), "add")?;
    }
    // the CPU's pick for a bias k, placed directly on a renderer without levels
    let mut direct = |t: &mut T, k: f64| -> Option<Vec<u8>> {
        let (mut r2, mut s2, m2) = stage(t, false)?;
        for (p, size) in &list {
            let mesh = if size * k < BELOW as f64 { MeshId(1) } else { MeshId(0) };
            t.res(s2.add(Instance { mesh, material: m2, transform: Transform::at(*p) }), "add")?;
        }
        shot(t, dev, &mut off, &mut r2, &mut s2, "direct")
    };
    let want1 = direct(t, 1.0)?;
    let want_half = direct(t, 0.5)?;
    let want2 = direct(t, 2.0)?;
    let got1 = shot(t, dev, &mut off, &mut r, &mut s, "bias 1")?;
    s.set_lod_bias(0.5);
    let got_half = shot(t, dev, &mut off, &mut r, &mut s, "bias 0.5")?;
    s.set_lod_bias(2.0);
    let got2 = shot(t, dev, &mut off, &mut r, &mut s, "bias 2")?;
    for (name, a, b) in [("1", &got1, &want1), ("0.5", &got_half, &want_half), ("2", &got2, &want2)] {
        let (n, m) = diff(a, b);
        t.ok(n == 0, &format!("{level}: bias {name}: {n} pixels differ from the CPU's pick placed directly (by up to {m})"));
    }
    let (n_diff, _) = diff(&want1, &want_half);
    t.ok(n_diff > 0, &format!("{level}: bias 0.5 changes the picture ({n_diff} pixels)"));
    // refused values are 1
    let mut ok = true;
    for k in [0.0f32, -1.0, f32::NAN, f32::INFINITY] {
        s.set_lod_bias(k);
        ok &= s.lod_bias() == 1.0;
    }
    t.ok(ok, &format!("{level}: a bias not finite or not above 0 is 1"));
    let back = shot(t, dev, &mut off, &mut r, &mut s, "bias back")?;
    let (n, _) = diff(&back, &want1);
    t.ok(n == 0, &format!("{level}: the bias back at 1: {n} pixels differ"));
    Some(())
}

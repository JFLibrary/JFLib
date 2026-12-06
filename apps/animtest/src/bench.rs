// bench -- what posing costs on the CPU: 100 demo figures of 17 parts, each with its own speed and phase, stepped
// frame by frame like the checksum's walker (the machine: sampling and blending a blend space or a clip, the fades; the
// wave layer on a third of them; the feet planted on uneven ground and the head looking at a point: two-bone IK twice,
// aligning the feet, look_chain), then the parts' transforms (Figure::transforms) and, with a GPU, render3d's
// set_transform for every part that moved (Figure::update).  Medians of `runs` runs of 120 frames.

use alloc::format;
use alloc::vec::Vec;

use anim::{Transform, Vec3};
use game_render3d::Figure;
use render3d::{Renderer, RendererDesc, Scene};

use crate::figure::{self, Walker};
use crate::{Rng, out};

const FIGURES: usize = 100;
const FRAMES: usize = 120;

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn walkers() -> Vec<Walker> {
    let mut r = Rng::new(12);
    (0..FIGURES)
        .map(|i| {
            let mut w = Walker::new();
            w.params[figure::P_SPEED] = [0.0, 0.8, 1.4, 2.5, 4.0][i % 5];
            w.wave = if i % 3 == 0 { 1.0 } else { 0.0 };
            w.look = Some(Vec3::new(r.range(-5.0, 5.0), 1.7, r.range(-5.0, 5.0)));
            w.pos = Vec3::new(r.range(-20.0, 20.0), 0.0, r.range(-20.0, 20.0));
            w.heading = r.range(-3.0, 3.0);
            // different phases
            for _ in 0..r.below(60) {
                w.step(1.0 / 60.0);
            }
            w
        })
        .collect()
}

pub fn run(runs: usize) {
    let dt = 1.0 / 60.0;
    // the CPU side: the machine and the layer (sampling, blending), IK, the model placements, the parts' transforms
    let (mut t_pose, mut t_ik, mut t_parts) = (Vec::new(), Vec::new(), Vec::new());
    let mut parts_out = Vec::new();
    let place_parts: Vec<game_render3d::FigurePart> = figure::parts()
        .iter()
        .map(|p| game_render3d::FigurePart { mesh: render3d::MeshId(0), material: render3d::MaterialId(0), bone: p.bone, offset: Transform::at(p.centre).scaled(p.size) })
        .collect();
    for _ in 0..runs {
        let mut ws = walkers();
        for w in ws.iter_mut() {
            w.plant = false;
            w.look = None;
        }
        // without IK: what the machine, the layer and the model placements cost
        let t0 = plat::time_us();
        for _ in 0..FRAMES {
            for w in ws.iter_mut() {
                w.step(dt);
            }
        }
        let pose_us = (plat::time_us() - t0) as f64 / FRAMES as f64;
        let mut ws = walkers();
        let t0 = plat::time_us();
        for _ in 0..FRAMES {
            for w in ws.iter_mut() {
                w.step(dt);
            }
        }
        let all_us = (plat::time_us() - t0) as f64 / FRAMES as f64;
        t_pose.push(pose_us);
        t_ik.push(all_us - pose_us);
        // the parts' transforms (what Figure::update writes) without a scene
        let t0 = plat::time_us();
        for _ in 0..FRAMES {
            for w in &ws {
                let place = game::Transform::new(w.pos, anim::from_yaw(w.heading));
                transforms(&place_parts, &place, &w.model, &mut parts_out);
            }
        }
        t_parts.push((plat::time_us() - t0) as f64 / FRAMES as f64);
    }
    let (p, i, q) = (median(&mut t_pose), median(&mut t_ik), median(&mut t_parts));
    out(&format!(
        "pose: {FIGURES} figures of {} parts per frame: machine + layer + model {:.0} us, IK (feet, look) {:.0} us, part transforms {:.0} us; together {:.0} us ({:.2} us per figure)\n",
        place_parts.len(),
        p,
        i,
        q,
        p + i + q,
        (p + i + q) / FIGURES as f64
    ));
    // with a GPU: render3d's set_transform of every part that moved
    match crate::pictures::device() {
        Ok((dev, name)) => match gpu_part(&dev, runs) {
            Ok((us, prep)) => out(&format!(
                "render3d ({name}): Figure::update of {FIGURES} figures {:.0} us per frame ({:.3} us per part), then Scene::prepare {:.0} us\n",
                us,
                us / (FIGURES * place_parts.len()) as f64,
                prep
            )),
            Err(e) => out(&format!("render3d: {e}\n")),
        },
        Err(e) => out(&format!("render3d: SKIP (keine GPU: {e})\n")),
    }
}

/// Figure::transforms without a Figure (the same composition: game_render3d::part_transform)
fn transforms(parts: &[game_render3d::FigurePart], place: &game::Transform, model: &[Transform], out: &mut Vec<render3d::Transform>) {
    let pl = game_render3d::placement(place);
    out.clear();
    out.extend(parts.iter().map(|p| game_render3d::part_transform(&pl, model.get(p.bone).unwrap_or(&Transform::IDENTITY), &p.offset)));
}

/// -> (Figure::update of every figure, then Scene::prepare: microseconds per frame); each frame drawn at 64 x 64
fn gpu_part(dev: &gpu::Device, runs: usize) -> gpu::Result<(f64, f64)> {
    let mut r = Renderer::new(dev, &RendererDesc::new(gpu::Format::Rgba8Unorm))?;
    r.set_size(64, 64)?;
    let mut off = crate::pictures::Off::new(dev, 64, 64)?;
    let cube = crate::pictures::cube(&mut r)?;
    let parts = crate::pictures::figure_parts(&mut r, cube)?;
    let (mut v, mut vp) = (Vec::new(), Vec::new());
    for _ in 0..runs {
        let mut s = Scene::new(&r)?;
        let mut ws = walkers();
        let mut figs: Vec<Figure> = ws
            .iter()
            .map(|w| Figure::add(&mut s, parts.clone(), &game::Transform::new(w.pos, anim::from_yaw(w.heading)), &w.model))
            .collect::<gpu::Result<_>>()?;
        s.set_camera(&render3d::Camera::look_at([0.0, 30.0, -40.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1.0, 1.0, 0.1, 200.0));
        s.prepare(&mut r)?;
        off.draw(&mut r, &mut s)?;
        let (mut us, mut prep) = (0.0, 0.0);
        for _ in 0..FRAMES {
            for w in ws.iter_mut() {
                w.step(1.0 / 60.0);
            }
            let t0 = plat::time_us();
            for (f, w) in figs.iter_mut().zip(ws.iter()) {
                f.update(&mut s, &game::Transform::new(w.pos, anim::from_yaw(w.heading)), &w.model);
            }
            let t1 = plat::time_us();
            s.prepare(&mut r)?;
            let t2 = plat::time_us();
            off.draw(&mut r, &mut s)?;
            us += (t1 - t0) as f64;
            prep += (t2 - t1) as f64;
        }
        v.push(us / FRAMES as f64);
        vp.push(prep / FRAMES as f64);
    }
    Ok((median(&mut v), median(&mut vp)))
}

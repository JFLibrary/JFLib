// t_figure -- the group "figure": lib/game_render3d's figures of rigid parts.  Without a GPU: part_transform against
// the 4 x 4 product place * bone * offset (refs.rs), the demo figure's 17 parts against the corners of their boxes
// computed bone by bone.  With a GPU (else SKIP): the figure in a render3d scene, its instances' transforms read back
// (Scene::transform) equal to what part_transform says, an update writing only the parts that moved, remove.

use alloc::format;
use alloc::vec::Vec;

use anim::{Quat, Transform, Vec3};
use game_render3d::{Figure, FigurePart, part_transform, placement};
use render3d::{MaterialId, MeshId, Renderer, RendererDesc, Scene};

use crate::figure::{self, Walker};
use crate::refs;
use crate::{Ctx, Rng, out};

fn rot_close(a: [f32; 4], q: Quat) -> bool {
    refs::qdist(Quat::new(a[0] as f64, a[1] as f64, a[2] as f64, a[3] as f64), q) < 1e-6
}

pub fn run(c: &mut Ctx) {
    let mut r = Rng::new(13);
    // part_transform against the matrix product (uniform scales: the composition is exact)
    for i in 0..c.n(2000) {
        let s = r.range(0.5, 2.0);
        let place = game::Transform { pos: r.vec(-1000.0, 1000.0), rot: r.quat(), scale: [s as f32; 3] };
        let bs = r.range(0.5, 2.0);
        let bone = Transform { pos: r.vec(-2.0, 2.0), rot: r.quat(), scale: Vec3::splat(bs) };
        let offset = Transform { pos: r.vec(-0.5, 0.5), rot: r.quat(), scale: Vec3::new(r.range(0.05, 1.0), r.range(0.05, 1.0), r.range(0.05, 1.0)) };
        let t = part_transform(&placement(&place), &bone, &offset);
        let m = refs::mul(&refs::mul(&refs::trs(place.pos, place.rot, Vec3::splat(place.scale[0] as f64)), &refs::trs(bone.pos, bone.rot, bone.scale)), &refs::trs(offset.pos, offset.rot, offset.scale));
        // the transform's own matrix (from the f64 position and the f32 rotation and scale) against the product
        let mine = refs::trs(Vec3::from(t.pos), Quat::new(t.rot[0] as f64, t.rot[1] as f64, t.rot[2] as f64, t.rot[3] as f64), Vec3::from(t.scale));
        let d = refs::diff(&mine, &m);
        c.check(d < 1e-5 * (1.0 + s * bs * 4.0), || format!("case {i}: part_transform against place * bone * offset: {d:e}"));
        let p = Vec3::new(m[0][3], m[1][3], m[2][3]);
        c.check((Vec3::from(t.pos) - p).length() < 1e-9, || format!("case {i}: the position stays f64"));
    }
    // the demo figure: each part's box corners where the bones put them
    let mut w = Walker::new();
    w.params[figure::P_SPEED] = 2.0;
    w.look = Some(Vec3::new(1.0, 1.7, 3.0));
    for _ in 0..37 {
        w.step(1.0 / 60.0);
    }
    let parts = figure::parts();
    let fparts: Vec<FigurePart> = parts.iter().map(|p| FigurePart { mesh: MeshId(0), material: MaterialId(0), bone: p.bone, offset: Transform::at(p.centre).scaled(p.size) }).collect();
    let place = game::Transform::new(w.pos, anim::from_yaw(w.heading));
    for (k, p) in parts.iter().enumerate() {
        let t = part_transform(&placement(&place), &w.model[p.bone], &fparts[k].offset);
        // the box's corner (+x +y +z of the unit cube) through the chain of local placements, bone by bone
        let mut chain = Vec::new();
        let mut at = Some(p.bone);
        while let Some(b) = at {
            chain.push(b);
            at = w.sk.parent(b);
        }
        let mut m = refs::trs(place.pos, place.rot, Vec3::splat(1.0));
        for &b in chain.iter().rev() {
            let l = w.pose.local[b];
            m = refs::mul(&m, &refs::trs(l.pos, l.rot, l.scale));
        }
        let corner = refs::apply(&m, p.centre + p.size * 0.5);
        let mine = Vec3::from(t.pos) + Quat::new(t.rot[0] as f64, t.rot[1] as f64, t.rot[2] as f64, t.rot[3] as f64).rotate(Vec3::new(t.scale[0] as f64, t.scale[1] as f64, t.scale[2] as f64) * 0.5);
        c.check((mine - corner).length() < 1e-5, || format!("part {} ({}): a corner {:e} m away", k, p.name, (mine - corner).length()));
    }
    // with a GPU: a figure in a scene
    match crate::pictures::device() {
        Ok((dev, name)) => {
            out(&format!("  figure: {name}\n"));
            if let Err(e) = gpu_part(c, &dev, &mut w) {
                c.check(false, || format!("figure on the GPU: {e}"));
            }
        }
        Err(e) => out(&format!("  figure: SKIP the GPU part: {e}\n")),
    }
}

fn gpu_part(c: &mut Ctx, dev: &gpu::Device, w: &mut Walker) -> gpu::Result<()> {
    let mut r = Renderer::new(dev, &RendererDesc::new(gpu::Format::Rgba8Unorm))?;
    let cube = crate::pictures::cube(&mut r)?;
    let parts = crate::pictures::figure_parts(&mut r, cube)?;
    let mut s = Scene::new(&r)?;
    let place = game::Transform::new(w.pos, anim::from_yaw(w.heading));
    let mut fig = Figure::add(&mut s, parts.clone(), &place, &w.model)?;
    c.check(fig.instances().len() == parts.len() && s.len() as usize == parts.len(), || format!("one instance per part"));
    let mut want = Vec::new();
    fig.transforms(&place, &w.model, &mut want);
    let back: Vec<render3d::Transform> = fig.instances().iter().map(|&i| s.transform(i)).collect::<gpu::Result<_>>()?;
    c.check(back == want, || format!("the instances' transforms as written"));
    for (k, t) in want.iter().enumerate() {
        let p = &parts[k];
        let m = game_render3d::placement(&place).mul(&w.model[p.bone]).mul(&p.offset);
        c.check(rot_close(t.rot, m.rot) && (Vec3::from(t.pos) - m.pos).length() < 1e-12, || format!("part {k}: place * bone * offset"));
    }
    // the same pose again: nothing written; one bone moved: only its parts (and those below it)
    let st = fig.update(&mut s, &place, &w.model);
    c.check(st.moved == 0 && st.failed == 0, || format!("an update without a change wrote {}", st.moved));
    let mut model = w.model.clone();
    model[figure::HAND_L].pos.x += 0.01;
    let st = fig.update(&mut s, &place, &model);
    let hand_parts = parts.iter().filter(|p| p.bone == figure::HAND_L).count() as u32;
    c.check(st.moved == hand_parts, || format!("one bone moved: {} written, {hand_parts} expected", st.moved));
    // a step of the walker: what changed is written, read back equal
    w.step(1.0 / 60.0);
    let place = game::Transform::new(w.pos, anim::from_yaw(w.heading));
    let st = fig.update(&mut s, &place, &w.model);
    fig.transforms(&place, &w.model, &mut want);
    let back: Vec<render3d::Transform> = fig.instances().iter().map(|&i| s.transform(i)).collect::<gpu::Result<_>>()?;
    c.check(back == want && st.moved as usize == parts.len(), || format!("a step: {} written, read back equal {}", st.moved, back == want));
    // a part with a bone beyond the model hangs at the place
    let mut odd = parts[0];
    odd.bone = 999;
    let f2 = Figure::add(&mut s, alloc::vec![odd], &place, &w.model)?;
    let t = s.transform(f2.instances()[0])?;
    let m = game_render3d::placement(&place).mul(&odd.offset);
    c.check((Vec3::from(t.pos) - m.pos).length() < 1e-12, || format!("a bone beyond the model: at the place"));
    let ids: Vec<render3d::InstanceId> = fig.instances().to_vec();
    fig.remove(&mut s)?;
    f2.remove(&mut s)?;
    c.check(s.is_empty() && ids.iter().all(|&i| s.transform(i).is_err()), || format!("remove takes every instance out"));
    // NaN: refused by render3d, counted, the rest written
    let mut fig = Figure::add(&mut s, parts.clone(), &place, &w.model)?;
    let mut bad = w.model.clone();
    bad[figure::HEAD].pos.x = f64::NAN;
    bad[figure::FOOT_R].pos.y += 0.1;
    let st = fig.update(&mut s, &place, &bad);
    let head_parts = parts.iter().filter(|p| p.bone == figure::HEAD).count() as u32;
    let foot_parts = parts.iter().filter(|p| p.bone == figure::FOOT_R).count() as u32;
    c.check(st.failed == head_parts && st.moved == foot_parts, || format!("a NaN bone: {} failed, {} moved", st.failed, st.moved));
    fig.remove(&mut s)?;
    Ok(())
}

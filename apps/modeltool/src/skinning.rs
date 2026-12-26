// skinning -- (GAME2 wave 2c) the skins of a model after its run and its pose: model.skin's requests become weights
// on the parts' final meshes (bone heat over the parts of one request welded into one surface, so two garments that
// meet get the same weights along their seam; carried from other parts; or one bone), and model.pose turns the
// skeleton through lib/anim (the bones' rest placements are their heads, not turned, in the figure's frame; a pose
// turns each bone about its head: x first, then y, then z) into the matrices that deform the parts on the CPU for
// the pictures (linear blend skinning, geom::skin::deform).  The final pictures with GPU skinning come after the
// merge of game 2's wave 2 (wave 2a): the glTF of the model carries the joints, weights and the pose for that.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use geom::skin::{self, Weights};
use geom::{Affine, Mesh, Vec3};

use crate::host::{Model, PartSkin, PoseRot, SkelObj, SkinMode, parts_named};

/// the parts' weights for every model.skin, in order; Err(where, why)
pub fn apply(model: &mut Model) -> Result<(), (script::Position, String)> {
    let reqs = model.skins.clone();
    for r in &reqs {
        let ids = parts_named(&model.parts, &r.parts).map_err(|n| (r.at.clone(), format!("model.skin: ein Teil \"{}\" gibt es nicht", n)))?;
        if ids.is_empty() {
            return Err((r.at.clone(), String::from("model.skin: keine Teile genannt")));
        }
        let world = model.skeletons[r.skel].world();
        let meshes: Vec<&Mesh> = ids.iter().map(|&i| &model.parts[i].mesh).collect();
        let merged = Mesh::merge(&meshes).map_err(|e| (r.at.clone(), format!("model.skin: {}", e.message())))?;
        let w: Weights = match &r.mode {
            SkinMode::Heat(opt) => skin::weights(&merged.weld(0.0), &world, opt).map_err(|e| (r.at.clone(), format!("model.skin: {}", e.message())))?,
            SkinMode::Bone(b) => skin::rigid(&merged, *b),
            SkinMode::Orte(orte) => {
                let [m] = meshes[..] else { return Err((r.at.clone(), String::from("model.skin: weights gilt für ein Teil"))) };
                if m.points.iter().max().map_or(0, |p| *p as usize + 1) != orte.len() {
                    return Err((r.at.clone(), format!("model.skin: das Teil \"{}\" ist nicht das, für das die Gewichte sind ({} Orte, nicht {})", r.parts.join(", "), m.points.iter().max().map_or(0, |p| *p + 1), orte.len())));
                }
                let (joints, weights) = m.points.iter().map(|&p| orte[p as usize]).unzip();
                Weights { joints, weights }
            }
            SkinMode::From(names) => {
                let src = parts_named(&model.parts, names).map_err(|n| (r.at.clone(), format!("model.skin: ein Teil \"{}\" gibt es nicht", n)))?;
                let mut sm: Vec<&Mesh> = Vec::new();
                let mut sw = Weights::default();
                for &i in &src {
                    let Some(ps) = &model.parts[i].skin else {
                        return Err((r.at.clone(), format!("model.skin: das Teil \"{}\" hat noch keine Gewichte (erst model.skin dafür)", model.parts[i].name)));
                    };
                    if ps.skel != r.skel {
                        return Err((r.at.clone(), format!("model.skin: das Teil \"{}\" hängt an einem anderen Skelett", model.parts[i].name)));
                    }
                    sm.push(&model.parts[i].mesh);
                    sw.joints.extend_from_slice(&ps.weights.joints);
                    sw.weights.extend_from_slice(&ps.weights.weights);
                }
                let source = Mesh::merge(&sm).map_err(|e| (r.at.clone(), format!("model.skin: {}", e.message())))?;
                skin::transfer(&merged, &source, &sw, skin::MAX_INFLUENCES).map_err(|e| (r.at.clone(), format!("model.skin: {}", e.message())))?
            }
        };
        let mut at = 0;
        for &i in &ids {
            let n = model.parts[i].mesh.vertex_count();
            model.parts[i].skin = Some(PartSkin { skel: r.skel, weights: w.range(at, at + n) });
            at += n;
        }
    }
    Ok(())
}

fn pv(v: Vec3) -> anim::Vec3 {
    anim::Vec3::new(v.x, v.y, v.z)
}

fn gv(v: anim::Vec3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

/// the skeleton of lib/anim for a skeleton object: in the figure's frame, every bone at its head relative to its
/// parent's, not turned (so a pose's angles are about the figure's axes)
pub fn anim_skeleton(s: &SkelObj) -> Result<anim::Skeleton, String> {
    let bones = s
        .local
        .bones
        .iter()
        .map(|b| {
            let rel = match b.parent {
                Some(p) => b.head - s.local.bones[p].head,
                None => b.head,
            };
            anim::Bone::new(&b.name, b.parent, anim::Transform::at(pv(rel)))
        })
        .collect();
    anim::Skeleton::new(bones).map_err(|e| format!("{:?}", e))
}

/// a rotation of x, then y, then z degrees as a quaternion
pub fn euler(d: [f64; 3]) -> anim::Quat {
    let r = |deg: f64| deg * (core::f64::consts::PI / 180.0);
    let qx = anim::Quat::from_axis_angle(anim::Vec3::X, r(d[0]));
    let qy = anim::Quat::from_axis_angle(anim::Vec3::Y, r(d[1]));
    let qz = anim::Quat::from_axis_angle(anim::Vec3::Z, r(d[2]));
    qz.mul(qy.mul(qx))
}

/// the pose of the model's skeleton `k` as lib/anim's (the rest pose when the model has none for it): Euler angles
/// relative to the parent; an aim turns the bone (head to tail at rest) by the shortest arc into the direction, then
/// about it by the twist, in the figure's frame, so the local rotation is the parent's posed rotation undone
pub fn pose_of(model: &Model, k: usize, sk: &anim::Skeleton) -> anim::Pose {
    let Some(p) = model.poses.iter().find(|p| p.skel == k) else { return sk.rest_pose() };
    pose_from(&model.skeletons[k].local.bones, &p.rot, p.root, sk)
}

/// (GAME2 quality round 2) a pose of model.pose's form (the rotations by bone, a move of the root) as lib/anim's, for
/// the bones of a skeleton in the figure's frame: what pose_of does with the model's pose, the motion check
/// (motion.rs) with its own
pub fn pose_from(bones: &[geom::skin::Bone], rot: &[(usize, PoseRot)], root: Vec3, sk: &anim::Skeleton) -> anim::Pose {
    let mut pose = sk.rest_pose();
    // the posed world rotation of every bone, parents first
    let mut world: Vec<anim::Quat> = Vec::with_capacity(bones.len());
    for (b, bone) in bones.iter().enumerate() {
        let parent = bone.parent.map_or(anim::Quat::IDENTITY, |q| world[q]);
        let entry = rot.iter().find(|r| r.0 == b).map(|r| r.1);
        let local = match entry {
            Some(PoseRot::Euler(e)) => euler(e),
            Some(PoseRot::Aim(dir, twist)) => {
                let rest = pv(bone.tail - bone.head).normalize_or_zero();
                let to = pv(dir).normalize_or_zero();
                let arc = anim::Quat::from_rotation_arc(rest, to);
                let tw = anim::Quat::from_axis_angle(to, twist * (core::f64::consts::PI / 180.0));
                let want = tw.mul(arc);
                parent.conjugate().mul(want)
            }
            None => anim::Quat::IDENTITY,
        };
        pose.local[b].rot = local;
        world.push(parent.mul(local));
    }
    if !pose.local.is_empty() {
        pose.local[0].pos = pose.local[0].pos + pv(root);
    }
    pose
}

/// a placement as an affine map
pub fn affine_of(t: &anim::Transform) -> Affine {
    let (x, y, z) = (t.rot.rotate(anim::Vec3::X), t.rot.rotate(anim::Vec3::Y), t.rot.rotate(anim::Vec3::Z));
    Affine { m: [[x.x * t.scale.x, y.x * t.scale.y, z.x * t.scale.z], [x.y * t.scale.x, y.y * t.scale.y, z.y * t.scale.z], [x.z * t.scale.x, y.z * t.scale.y, z.z * t.scale.z]], t: gv(t.pos) }
}

/// the inverse of a rigid map (rotation and move)
pub fn rigid_inverse(a: &Affine) -> Affine {
    let m = a.m;
    let mt = [[m[0][0], m[1][0], m[2][0]], [m[0][1], m[1][1], m[2][1]], [m[0][2], m[1][2], m[2][2]]];
    let inv = Affine { m: mt, t: Vec3::ZERO };
    Affine { m: mt, t: -inv.apply_vector(a.t) }
}

/// the skin matrices of the model's skeleton `k` in its pose, in the world: placement ∘ posed bone ∘ (rest bone)⁻¹ ∘
/// placement⁻¹; None when it has no pose
pub fn skin_matrices(model: &Model, k: usize) -> Option<Vec<Affine>> {
    model.poses.iter().find(|p| p.skel == k)?;
    let s = &model.skeletons[k];
    let sk = anim_skeleton(s).ok()?;
    let pose = pose_of(model, k, &sk);
    let mut posed = Vec::new();
    sk.model(&pose, &mut posed);
    Some(matrices_of(s, &posed))
}

/// (GAME2 quality round 2) the skin matrices in the world of a skeleton whose bones lib/anim placed (`posed`:
/// Skeleton::model of a pose, in the figure's frame): what skin_matrices gives for the model's pose
pub fn matrices_of(s: &SkelObj, posed: &[anim::Transform]) -> Vec<Affine> {
    let place = s.place;
    let back = rigid_inverse(&place);
    s.local
        .bones
        .iter()
        .enumerate()
        .map(|(j, b)| {
            let m = affine_of(&posed[j]).then_after(&Affine::translation(-b.head));
            place.then_after(&m).then_after(&back)
        })
        .collect()
}

/// the parts as the pictures show them: posed where the model has a pose for their skin's skeleton
pub fn posed_meshes(model: &Model) -> Vec<Mesh> {
    let mats: Vec<Option<Vec<Affine>>> = (0..model.skeletons.len()).map(|k| skin_matrices(model, k)).collect();
    model
        .parts
        .iter()
        .map(|p| match &p.skin {
            Some(s) => match mats.get(s.skel).and_then(|m| m.as_ref()) {
                Some(m) => skin::deform(&p.mesh, &s.weights, m).unwrap_or_else(|_| p.mesh.clone()),
                None => p.mesh.clone(),
            },
            None => p.mesh.clone(),
        })
        .collect()
}

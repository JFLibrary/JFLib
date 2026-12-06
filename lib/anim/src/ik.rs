// ik -- inverse kinematics on a posed skeleton, in model space, writing the bones' local rotations:
//
//   two_bone   a chain upper -> lower -> end (a thigh, a shin, a foot; an upper arm, a forearm, a hand): the end on a
//              target, the middle joint bent toward a pole.  The law of cosines gives where the middle joint must
//              be; each bone turns by the shortest arc to its new direction, so its twist stays the animation's.
//              Beyond reach the chain points at the target, stretched; closer than |upper - lower| it folds
//   look_at    a bone's forward axis toward a point, with limits on yaw (about its up axis) and pitch, measured from
//              the animated pose; look_chain shares a look between neck and head
//   align      a bone turned by the shortest arc so a local axis points along a direction (a foot on a slope)
//
// The model placements must be those of the pose (Skeleton::model); each function updates them for the bones it
// changed and every bone after them.  Rotations only: lengths come from the pose.  Exact for uniform scales.

use alloc::vec::Vec;

use physics::math::{atan2, clamp, sqrt};
use physics::{Quat, Vec3};

use crate::skeleton::{Pose, Skeleton};
use crate::xform::{Transform, nlerp};
use crate::Error;

/// a chain of three bones: `lower` a child of `upper`, `end` a child of `lower`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TwoBone {
    pub upper: usize,
    pub lower: usize,
    pub end: usize,
}

/// what two_bone did
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IkResult {
    /// the target was within reach (between |upper - lower| and upper + lower)
    pub reached: bool,
    /// the end's distance to the target afterwards (metres)
    pub error: f64,
}

/// a bone that looks: its forward and up axes in its own frame, the largest turns from the animated pose (radians)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LookAt {
    pub bone: usize,
    pub forward: Vec3,
    pub up: Vec3,
    pub max_yaw: f64,
    pub max_pitch: f64,
}

/// what look_at turned (radians, after the limits and the weight) and whether a limit held it
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LookResult {
    pub yaw: f64,
    pub pitch: f64,
    pub limited: bool,
}

fn rot_of(model: &[Transform], bone: Option<usize>) -> Quat {
    bone.and_then(|b| model.get(b)).map_or(Quat::IDENTITY, |t| t.rot)
}

/// the end of the chain on `target` (model space), the middle joint toward `pole` (a point: the side the knee or
/// elbow bends to), blended with the pose by `weight` (0 ..= 1).  Err when the bones are not a chain, the pose or
/// the model placements do not fit the skeleton, or a bone has length 0
#[allow(clippy::too_many_arguments)]
pub fn two_bone(sk: &Skeleton, pose: &mut Pose, model: &mut [Transform], chain: TwoBone, target: Vec3, pole: Vec3, weight: f64) -> Result<IkResult, Error> {
    let TwoBone { upper, lower, end } = chain;
    if end >= sk.len() || sk.parent(lower) != Some(upper) || sk.parent(end) != Some(lower) || pose.len() < sk.len() || model.len() < sk.len() {
        return Err(Error::Ik(alloc::format!("bones {upper}, {lower}, {end} are not a chain of the pose")));
    }
    let (a, b, c) = (model[upper].pos, model[lower].pos, model[end].pos);
    let (l1, l2) = ((b - a).length(), (c - b).length());
    if !(l1 > 0.0 && l2 > 0.0) || !target.is_finite() || !pole.is_finite() {
        return Err(Error::Ik(alloc::format!("a bone of length 0 or a target that is not finite")));
    }
    let d = target - a;
    let dist = d.length();
    let u = match d.try_normalize() {
        Some(u) => u,
        None => (c - a).try_normalize().unwrap_or(Vec3::Y),
    };
    let (lo, hi) = (if l1 > l2 { l1 - l2 } else { l2 - l1 }, l1 + l2);
    let reached = dist >= lo && dist <= hi;
    let dd = clamp(dist, lo, hi);
    // the bend direction: the pole's part across the target line (else the knee's present one, else any)
    let across = |p: Vec3| p - u * p.dot(u);
    let v = across(pole - a)
        .try_normalize()
        .or_else(|| across(b - a).try_normalize())
        .unwrap_or_else(|| u.any_perpendicular());
    // the angle at the upper joint by the law of cosines
    let cos_a = if dd > 0.0 { clamp((l1 * l1 + dd * dd - l2 * l2) / (2.0 * l1 * dd), -1.0, 1.0) } else { 1.0 };
    let sin_a = sqrt(1.0 - cos_a * cos_a);
    let b2 = a + u * (l1 * cos_a) + v * (l1 * sin_a);
    let c2 = a + u * dd;
    // each bone by the shortest arc to its new direction (model space), then into its parent's frame
    let r1 = Quat::from_rotation_arc((b - a) / l1, (b2 - a).normalize_or_zero());
    let up_model = r1.mul(model[upper].rot).normalize();
    let c_dir = r1.rotate(c - b) / l2;
    let r2 = Quat::from_rotation_arc(c_dir.normalize_or_zero(), (c2 - b2).normalize_or_zero());
    let low_model = r2.mul(r1).mul(model[lower].rot).normalize();
    let up_local = rot_of(model, sk.parent(upper)).conjugate().mul(up_model).normalize();
    let low_local = up_model.conjugate().mul(low_model).normalize();
    let w = clamp(weight, 0.0, 1.0);
    let lu = &mut pose.local[upper];
    lu.rot = if w >= 1.0 { up_local } else { nlerp(lu.rot, up_local, w) };
    let ll = &mut pose.local[lower];
    ll.rot = if w >= 1.0 { low_local } else { nlerp(ll.rot, low_local, w) };
    sk.model_from(pose, upper, model);
    Ok(IkResult { reached, error: (model[end].pos - target).length() })
}

/// the look's yaw and pitch toward `target` in the bone's frame, before limits
fn look_angles(m: &Transform, look: &LookAt, target: Vec3) -> Option<(f64, f64, Vec3, Vec3)> {
    let f = look.forward.try_normalize()?;
    let u = (look.up - f * look.up.dot(f)).try_normalize()?;
    let s = u.cross(f);
    let d = m.rot.inverse_rotate(target - m.pos);
    let (x, y, z) = (d.dot(s), d.dot(u), d.dot(f));
    if x == 0.0 && y == 0.0 && z == 0.0 {
        return None;
    }
    Some((atan2(x, z), atan2(y, sqrt(x * x + z * z)), u, s))
}

/// turn `look.bone` so its forward axis points at `target` (model space), the turn limited to max_yaw about its up
/// axis and max_pitch up or down, both measured from the animated pose, then scaled by `weight`.  The model
/// placements are updated from the bone on.  Err when the bone is not in the pose or the axes are zero or parallel
pub fn look_at(sk: &Skeleton, pose: &mut Pose, model: &mut [Transform], look: &LookAt, target: Vec3, weight: f64) -> Result<LookResult, Error> {
    let i = look.bone;
    if i >= sk.len() || pose.len() < sk.len() || model.len() < sk.len() {
        return Err(Error::Ik(alloc::format!("bone {i} is not in the pose")));
    }
    if look.forward.try_normalize().is_none() || (look.up - look.forward * look.up.dot(look.forward)).try_normalize().is_none() {
        return Err(Error::Ik(alloc::format!("bone {i}: forward and up are zero or parallel")));
    }
    let Some((yaw, pitch, u, s)) = look_angles(&model[i], look, target) else {
        return Ok(LookResult { yaw: 0.0, pitch: 0.0, limited: false });
    };
    let (my, mp) = (look.max_yaw.max(0.0), look.max_pitch.max(0.0));
    let (cy, cp) = (clamp(yaw, -my, my), clamp(pitch, -mp, mp));
    let limited = cy != yaw || cp != pitch;
    let w = clamp(weight, 0.0, 1.0);
    let (yw, pw) = (cy * w, cp * w);
    // forward -> cos(p) (sin(y) s + cos(y) f) + sin(p) u: first about s by -p (f toward u), then about u by y
    let delta = Quat::from_axis_angle(u, yw).mul(Quat::from_axis_angle(s, -pw));
    let l = &mut pose.local[i];
    l.rot = l.rot.mul(delta).normalize();
    sk.model_from(pose, i, model);
    Ok(LookResult { yaw: yw, pitch: pw, limited })
}

/// look_at along a chain (neck, then head): each link turns by its share (0 ..= 1) of what is left after the links
/// before it, the last link by all of it; each within its own limits.  -> the last link's result
pub fn look_chain(sk: &Skeleton, pose: &mut Pose, model: &mut [Transform], links: &[(LookAt, f64)], target: Vec3, weight: f64) -> Result<LookResult, Error> {
    let mut last = LookResult { yaw: 0.0, pitch: 0.0, limited: false };
    for (k, (look, share)) in links.iter().enumerate() {
        let share = if k + 1 == links.len() { 1.0 } else { clamp(*share, 0.0, 1.0) };
        last = look_at(sk, pose, model, look, target, weight * share)?;
    }
    Ok(last)
}

/// turn `bone` by the shortest arc so its local `axis` points along `dir` (model space), blended by `weight`; the
/// model placements are updated from the bone on.  Err when the bone is not in the pose or a vector is zero
pub fn align(sk: &Skeleton, pose: &mut Pose, model: &mut [Transform], bone: usize, axis: Vec3, dir: Vec3, weight: f64) -> Result<(), Error> {
    if bone >= sk.len() || pose.len() < sk.len() || model.len() < sk.len() {
        return Err(Error::Ik(alloc::format!("bone {bone} is not in the pose")));
    }
    let (Some(a), Some(d)) = (axis.try_normalize(), dir.try_normalize()) else {
        return Err(Error::Ik(alloc::format!("bone {bone}: a zero axis or direction")));
    };
    let m = model[bone].rot;
    let now = m.rotate(a);
    let r = Quat::from_rotation_arc(now.normalize_or_zero(), d);
    let target = r.mul(m).normalize();
    let local = rot_of(model, sk.parent(bone)).conjugate().mul(target).normalize();
    let w = clamp(weight, 0.0, 1.0);
    let l = &mut pose.local[bone];
    l.rot = if w >= 1.0 { local } else { nlerp(l.rot, local, w) };
    sk.model_from(pose, bone, model);
    Ok(())
}

/// the model placements as a fresh Vec (for callers without one): Skeleton::model
pub fn model_of(sk: &Skeleton, pose: &Pose) -> Vec<Transform> {
    let mut v = Vec::with_capacity(sk.len());
    sk.model(pose, &mut v);
    v
}

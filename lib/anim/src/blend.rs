// blend -- poses mixed: two by a weight (positions and scales straight, rotations by nlerp on the shorter way), many
// by their weights (sums, rotations aligned to the first and normalised), only some bones (a Mask: the upper body),
// an additive layer (the difference of a pose to a reference, added with a weight), and a 1D blend space (clips at
// values of a parameter such as the speed: the two neighbours of a value and the weight between them).
// Nothing here allocates once the output pose has its size.

use alloc::format;
use alloc::vec::Vec;

use physics::{Quat, Vec3};

use crate::skeleton::{Pose, Skeleton};
use crate::xform::{Transform, nlerp};
use crate::Error;

/// how much each bone takes of a layer: 0 ..= 1 per bone
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mask {
    pub weights: Vec<f64>,
}

impl Mask {
    /// every bone 0
    pub fn none(bones: usize) -> Mask {
        Mask { weights: alloc::vec![0.0; bones] }
    }

    /// every bone 1
    pub fn all(bones: usize) -> Mask {
        Mask { weights: alloc::vec![1.0; bones] }
    }

    /// `bone` and every bone below it 1, the others 0 (the upper body: the spine's first bone)
    pub fn subtree(sk: &Skeleton, bone: usize) -> Mask {
        Mask { weights: (0..sk.len()).map(|i| if sk.is_ancestor(bone, i) { 1.0 } else { 0.0 }).collect() }
    }

    /// bone i's weight (0 beyond the mask)
    pub fn get(&self, i: usize) -> f64 {
        self.weights.get(i).copied().unwrap_or(0.0)
    }

    /// set bone i's weight (the mask grows with zeros)
    pub fn set(&mut self, i: usize, w: f64) {
        if self.weights.len() <= i {
            self.weights.resize(i + 1, 0.0);
        }
        self.weights[i] = w;
    }
}

/// out = the blend of a (0) and b (1) at w: positions and scales (1 - w) a + w b, rotations by nlerp.  Bones beyond
/// the shorter pose come from a
pub fn blend(a: &Pose, b: &Pose, w: f64, out: &mut Pose) {
    out.copy_from(a);
    blend_into(out, b, w);
}

/// pose = the blend of pose (0) and b (1) at w, in place
pub fn blend_into(pose: &mut Pose, b: &Pose, w: f64) {
    for (l, r) in pose.local.iter_mut().zip(b.local.iter()) {
        *l = l.lerp(r, w);
    }
}

/// pose = the blend of pose and layer, bone i at w times mask(i) (bones the mask leaves at 0 keep pose's)
pub fn blend_masked(pose: &mut Pose, layer: &Pose, w: f64, mask: &Mask) {
    for (i, (l, r)) in pose.local.iter_mut().zip(layer.local.iter()).enumerate() {
        let k = w * mask.get(i);
        if k != 0.0 {
            *l = l.lerp(r, k);
        }
    }
}

/// out = the poses mixed by their weights (sum: 1 or anything above 0): positions and scales the weighted means,
/// rotations the weighted sum of the quaternions (each turned to the side of the first input's), normalised.  Two
/// inputs with weights 1 - w and w give what blend gives.  No inputs or a sum not above 0: out keeps what it had
pub fn blend_weighted(inputs: &[(&Pose, f64)], out: &mut Pose) {
    let total: f64 = inputs.iter().fold(0.0, |a, x| a + x.1);
    let Some(first) = inputs.first() else { return };
    if !(total > 0.0) {
        return;
    }
    out.copy_from(first.0);
    for i in 0..out.local.len() {
        let q0 = first.0.local[i].rot;
        let (mut p, mut s) = (Vec3::ZERO, Vec3::ZERO);
        let mut q = [0.0f64; 4];
        for (pose, w) in inputs {
            let Some(t) = pose.local.get(i) else { continue };
            let k = w / total;
            p += t.pos * k;
            s += t.scale * k;
            let sign = if q0.dot(t.rot) < 0.0 { -k } else { k };
            q[0] += t.rot.x * sign;
            q[1] += t.rot.y * sign;
            q[2] += t.rot.z * sign;
            q[3] += t.rot.w * sign;
        }
        out.local[i] = Transform { pos: p, rot: Quat::new(q[0], q[1], q[2], q[3]).normalize(), scale: s };
    }
}

/// delta = what `pose` adds to `reference`, bone by bone: the translation's difference, the rotation reference^-1 *
/// pose (in the bone's frame), the scale's ratio (1 where the reference's is 0)
pub fn additive_delta(pose: &Pose, reference: &Pose, delta: &mut Pose) {
    delta.local.clear();
    for (p, r) in pose.local.iter().zip(reference.local.iter()) {
        let ratio = |a: f64, b: f64| if b != 0.0 { a / b } else { 1.0 };
        delta.local.push(Transform {
            pos: p.pos - r.pos,
            rot: r.rot.conjugate().mul(p.rot).normalize(),
            scale: Vec3::new(ratio(p.scale.x, r.scale.x), ratio(p.scale.y, r.scale.y), ratio(p.scale.z, r.scale.z)),
        });
    }
}

/// pose += delta (from additive_delta) at w, bone i times mask(i) without a mask 1: translation + w * d, rotation
/// rot * nlerp(identity, d, w), scale * (1 + w (d - 1))
pub fn add_layer(pose: &mut Pose, delta: &Pose, w: f64, mask: Option<&Mask>) {
    for (i, (l, d)) in pose.local.iter_mut().zip(delta.local.iter()).enumerate() {
        let k = w * mask.map_or(1.0, |m| m.get(i));
        if k == 0.0 {
            continue;
        }
        l.pos += d.pos * k;
        l.rot = l.rot.mul(nlerp(Quat::IDENTITY, d.rot, k)).normalize();
        l.scale = l.scale.mul_elem(Vec3::new(1.0 + k * (d.scale.x - 1.0), 1.0 + k * (d.scale.y - 1.0), 1.0 + k * (d.scale.z - 1.0)));
    }
}

/// clips at values of one parameter (idle at speed 0, walk at 1.4, run at 4): between two values the two clips
/// blend, beyond the ends the end's clip alone
#[derive(Clone, Debug, PartialEq)]
pub struct BlendSpace1D {
    /// (value of the parameter, clip) strictly ascending by value
    points: Vec<(f64, usize)>,
}

impl BlendSpace1D {
    /// points (value, clip index) -> Err when there is none, a value is not finite or they do not ascend strictly
    pub fn new(points: Vec<(f64, usize)>) -> Result<BlendSpace1D, Error> {
        if points.is_empty() || points.iter().any(|p| !p.0.is_finite()) || points.windows(2).any(|p| !(p[1].0 > p[0].0)) {
            return Err(Error::Machine(format!("a blend space needs points whose values ascend strictly ({} given)", points.len())));
        }
        Ok(BlendSpace1D { points })
    }

    pub fn points(&self) -> &[(f64, usize)] {
        &self.points
    }

    /// at value x: (point a, point b, the weight of b); a == b with weight 0 at or beyond an end
    pub fn weights(&self, x: f64) -> (usize, usize, f64) {
        let n = self.points.len();
        if !(x > self.points[0].0) {
            return (0, 0, 0.0);
        }
        if x >= self.points[n - 1].0 {
            return (n - 1, n - 1, 0.0);
        }
        let b = self.points.partition_point(|p| p.0 <= x);
        let a = b - 1;
        let (xa, xb) = (self.points[a].0, self.points[b].0);
        (a, b, (x - xa) / (xb - xa))
    }

    /// the clip of point i
    pub fn clip(&self, i: usize) -> usize {
        self.points[i].1
    }
}

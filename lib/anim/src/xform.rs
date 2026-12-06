// xform -- a bone's placement (Transform: translation, rotation, scale per axis, glTF's T * R * S) and the rotation
// math of the crate: nlerp and slerp on the shorter way, the yaw of a rotation, a turn about +Y.  Everything is + - *
// / with lib/physics' correctly rounded square root and rt's portable sin, cos and atan2: the same bits on every
// target.

use physics::math::{atan2, sincos, sqrt};
use physics::{Quat, Vec3};

/// A placement relative to a parent: scale (per axis), then rotate, then move -- glTF's T * R * S.  Two placements
/// compose without shear (`mul`): exact when the outer one's scale is uniform; a non-uniform scale above a rotated
/// child would need shear, which this keeps out (as render3d and lib/game_render3d do).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    /// where the origin lies (metres)
    pub pos: Vec3,
    /// the rotation, a unit quaternion
    pub rot: Quat,
    /// the scale along the local axes (1 1 1: none)
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Transform {
        Transform::IDENTITY
    }
}

impl Transform {
    /// at the origin, not rotated, scale 1
    pub const IDENTITY: Transform = Transform { pos: Vec3::ZERO, rot: Quat::IDENTITY, scale: Vec3::splat(1.0) };

    /// at pos with rotation rot, scale 1
    #[inline]
    pub const fn new(pos: Vec3, rot: Quat) -> Transform {
        Transform { pos, rot, scale: Vec3::splat(1.0) }
    }

    /// at pos, not rotated, scale 1
    #[inline]
    pub const fn at(pos: Vec3) -> Transform {
        Transform { pos, rot: Quat::IDENTITY, scale: Vec3::splat(1.0) }
    }

    /// the same with another scale
    #[inline]
    pub const fn scaled(self, scale: Vec3) -> Transform {
        Transform { scale, ..self }
    }

    /// self * c: first c, then self (a child's placement in its parent's space -> in the grandparent's)
    #[allow(clippy::should_implement_trait)] // the composition of placements, not a product of numbers
    #[inline]
    pub fn mul(&self, c: &Transform) -> Transform {
        Transform { pos: self.pos + self.rot.rotate(self.scale.mul_elem(c.pos)), rot: self.rot.mul(c.rot), scale: self.scale.mul_elem(c.scale) }
    }

    /// a local point in the parent's space
    #[inline]
    pub fn transform_point(&self, p: Vec3) -> Vec3 {
        self.pos + self.rot.rotate(self.scale.mul_elem(p))
    }

    /// a local direction (scaled and rotated, not moved)
    #[inline]
    pub fn transform_vector(&self, v: Vec3) -> Vec3 {
        self.rot.rotate(self.scale.mul_elem(v))
    }

    /// the 4 x 4 matrix T * R * S, column-major (glTF's layout)
    pub fn to_matrix(&self) -> [f64; 16] {
        let r = self.rot.to_mat3();
        let s = self.scale;
        let c = [r.cols[0] * s.x, r.cols[1] * s.y, r.cols[2] * s.z];
        [
            c[0].x, c[0].y, c[0].z, 0.0, c[1].x, c[1].y, c[1].z, 0.0, c[2].x, c[2].y, c[2].z, 0.0, self.pos.x, self.pos.y, self.pos.z, 1.0,
        ]
    }

    /// a column-major matrix taken apart (gltf::decompose): translation, rotation, scale (a mirror: x negative); a
    /// shear is dropped
    pub fn from_matrix(m: &[f64; 16]) -> Transform {
        let t = gltf::decompose(m);
        Transform {
            pos: Vec3::from(t.translation),
            rot: Quat::new(t.rotation[0], t.rotation[1], t.rotation[2], t.rotation[3]),
            scale: Vec3::from(t.scale),
        }
    }

    /// the state w of the way from self (0) to b (1): positions and scales straight ((1 - w) a + w b), the rotation
    /// by nlerp; w = 0 and w = 1 give self and b (the rotation up to its normalisation)
    pub fn lerp(&self, b: &Transform, w: f64) -> Transform {
        let v = 1.0 - w;
        Transform { pos: self.pos * v + b.pos * w, rot: nlerp(self.rot, b.rot, w), scale: self.scale * v + b.scale * w }
    }

    /// every number finite
    pub fn is_finite(&self) -> bool {
        self.pos.is_finite() && self.rot.is_finite() && self.scale.is_finite()
    }
}

/// -q (the same rotation)
#[inline]
pub(crate) fn neg(q: Quat) -> Quat {
    Quat::new(-q.x, -q.y, -q.z, -q.w)
}

/// the length of a quaternion as a 4-vector
#[inline]
pub(crate) fn len4(q: Quat) -> f64 {
    sqrt(q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w)
}

/// the straight blend of two unit quaternions on the shorter of the two ways (b's sign flipped when a . b < 0),
/// normalised: ((1 - t) a + t b) / |...|
pub fn nlerp(a: Quat, b: Quat, t: f64) -> Quat {
    let b = if a.dot(b) < 0.0 { neg(b) } else { b };
    let v = 1.0 - t;
    Quat::new(a.x * v + b.x * t, a.y * v + b.y * t, a.z * v + b.z * t, a.w * v + b.w * t).normalize()
}

/// spherical linear interpolation on the shorter way, as glTF defines it for rotations (its Appendix
/// "Interpolation": the angle of |a . b|, b's sign that of a . b), normalised.  The angle is taken as
/// 2 atan2(|a - b|, |a + b|), which stays accurate for close rotations; below 1e-7 rad it is nlerp (the difference
/// is far below the last bit)
pub fn slerp(a: Quat, b: Quat, t: f64) -> Quat {
    let b = if a.dot(b) < 0.0 { neg(b) } else { b };
    let diff = len4(Quat::new(a.x - b.x, a.y - b.y, a.z - b.z, a.w - b.w));
    let sum = len4(Quat::new(a.x + b.x, a.y + b.y, a.z + b.z, a.w + b.w));
    let half = atan2(diff, sum);
    let angle = half + half;
    if !(angle > 1e-7) {
        return nlerp(a, b, t);
    }
    let (s, _) = sincos(angle);
    let (s0, _) = sincos((1.0 - t) * angle);
    let (s1, _) = sincos(t * angle);
    let (k0, k1) = (s0 / s, s1 / s);
    Quat::new(a.x * k0 + b.x * k1, a.y * k0 + b.y * k1, a.z * k0 + b.z * k1, a.w * k0 + b.w * k1).normalize()
}

/// the heading of a rotation: the angle about +Y (radians, -pi ..= pi) from +Z to the rotated +Z seen from above;
/// 0 when the rotated +Z points straight up or down
pub fn yaw(q: Quat) -> f64 {
    let f = q.rotate(Vec3::Z);
    if f.x == 0.0 && f.z == 0.0 {
        return 0.0;
    }
    atan2(f.x, f.z)
}

/// the rotation by `angle` radians about +Y (+Z turns toward +X)
pub fn from_yaw(angle: f64) -> Quat {
    Quat::from_axis_angle(Vec3::Y, angle)
}

/// v turned by `angle` radians about +Y (+Z toward +X), exactly as from_yaw(angle).rotate(v) up to rounding
#[inline]
pub fn turn_y(v: Vec3, angle: f64) -> Vec3 {
    let (s, c) = sincos(angle);
    Vec3::new(v.x * c + v.z * s, v.y, v.z * c - v.x * s)
}

/// an angle brought into (-pi, pi]
pub fn wrap_angle(a: f64) -> f64 {
    const PI: f64 = core::f64::consts::PI;
    const TAU: f64 = core::f64::consts::TAU;
    if a > -PI && a <= PI {
        return a;
    }
    if !a.is_finite() {
        return 0.0;
    }
    let r = a - floor(a / TAU) * TAU; // [0, 2 pi)
    if r > PI { r - TAU } else { r }
}

/// the largest whole number not above x (core has no f64::floor without std); x itself when it is beyond 2^52
/// (already whole) or not finite
pub fn floor(x: f64) -> f64 {
    if !(x.abs() < 4_503_599_627_370_496.0) {
        return x;
    }
    let t = x as i64 as f64;
    if t > x { t - 1.0 } else { t }
}

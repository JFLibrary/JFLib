// refs -- the references of the tests, sharing no code with lib/anim: 4 x 4 matrices (row by row) from translation,
// rotation and scale and their products; the arc cosine by bisection on the cosine; slerp through the relative
// rotation's axis and angle; the cubic Hermite spline as a Bezier curve evaluated by de Casteljau

use anim::{Quat, Vec3};
use physics::math::{cos, sin, sqrt};

/// a 4 x 4 matrix by rows
pub type M4 = [[f64; 4]; 4];

/// T * R * S, written out from the quaternion (rows)
pub fn trs(t: Vec3, q: Quat, s: Vec3) -> M4 {
    let (x, y, z, w) = (q.x, q.y, q.z, q.w);
    let r = [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - w * z), 2.0 * (x * z + w * y)],
        [2.0 * (x * y + w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - w * x)],
        [2.0 * (x * z - w * y), 2.0 * (y * z + w * x), 1.0 - 2.0 * (x * x + y * y)],
    ];
    let sc = [s.x, s.y, s.z];
    let tt = [t.x, t.y, t.z];
    let mut m = [[0.0; 4]; 4];
    for row in 0..3 {
        for col in 0..3 {
            m[row][col] = r[row][col] * sc[col];
        }
        m[row][3] = tt[row];
    }
    m[3][3] = 1.0;
    m
}

pub fn mul(a: &M4, b: &M4) -> M4 {
    let mut m = [[0.0; 4]; 4];
    for (i, row) in m.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            let mut s = 0.0;
            for k in 0..4 {
                s += a[i][k] * b[k][j];
            }
            *v = s;
        }
    }
    m
}

pub fn apply(m: &M4, p: Vec3) -> Vec3 {
    Vec3::new(
        m[0][0] * p.x + m[0][1] * p.y + m[0][2] * p.z + m[0][3],
        m[1][0] * p.x + m[1][1] * p.y + m[1][2] * p.z + m[1][3],
        m[2][0] * p.x + m[2][1] * p.y + m[2][2] * p.z + m[2][3],
    )
}

/// the largest difference of two matrices
pub fn diff(a: &M4, b: &M4) -> f64 {
    let mut d: f64 = 0.0;
    for i in 0..4 {
        for j in 0..4 {
            let x = (a[i][j] - b[i][j]).abs();
            if !(x <= d) {
                d = x;
            }
        }
    }
    d
}

/// a column-major array (glTF's) as rows
pub fn from_cols(c: &[f64; 16]) -> M4 {
    let mut m = [[0.0; 4]; 4];
    for (i, row) in m.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = c[j * 4 + i];
        }
    }
    m
}

/// arccos by bisection on the cosine (60 halvings: below 3e-18 of pi)
pub fn acos(x: f64) -> f64 {
    let x = x.clamp(-1.0, 1.0);
    let (mut lo, mut hi) = (0.0f64, core::f64::consts::PI);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if cos(mid) > x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// the angle between two rotations (radians, 0 ..= pi)
pub fn angle(a: Quat, b: Quat) -> f64 {
    let d = (a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w).abs();
    2.0 * acos(d)
}

/// the distance of two rotations as 4-vectors, up to the sign
pub fn qdist(a: Quat, b: Quat) -> f64 {
    let sq = |x: f64| x * x;
    let m = sqrt(sq(a.x - b.x) + sq(a.y - b.y) + sq(a.z - b.z) + sq(a.w - b.w));
    let p = sqrt(sq(a.x + b.x) + sq(a.y + b.y) + sq(a.z + b.z) + sq(a.w + b.w));
    m.min(p)
}

/// slerp as a turn from a: a * (the rotation about the axis of a^-1 b by t times its angle), on the shorter way
pub fn slerp(a: Quat, b: Quat, t: f64) -> Quat {
    let mut r = a.conjugate().mul(b);
    if r.w < 0.0 {
        r = Quat::new(-r.x, -r.y, -r.z, -r.w);
    }
    let v = Vec3::new(r.x, r.y, r.z);
    let l = v.length();
    if l < 1e-15 {
        return a;
    }
    let phi = 2.0 * acos(r.w.min(1.0));
    let half = 0.5 * t * phi;
    let axis = v / l;
    let step = Quat::new(axis.x * sin(half), axis.y * sin(half), axis.z * sin(half), cos(half));
    a.mul(step)
}

/// the cubic Hermite segment from v0 (out-tangent b0) to v1 (in-tangent a1) over td seconds at s (0 ..= 1), as the
/// Bezier curve with control points v0, v0 + b0 td / 3, v1 - a1 td / 3, v1 by de Casteljau
pub fn hermite(v0: f64, b0: f64, v1: f64, a1: f64, td: f64, s: f64) -> f64 {
    let p = [v0, v0 + b0 * td / 3.0, v1 - a1 * td / 3.0, v1];
    let l = |a: f64, b: f64| a + (b - a) * s;
    let q = [l(p[0], p[1]), l(p[1], p[2]), l(p[2], p[3])];
    let r = [l(q[0], q[1]), l(q[1], q[2])];
    l(r[0], r[1])
}

/// v turned about +Y by a (written out)
pub fn yaw_turn(v: Vec3, a: f64) -> Vec3 {
    let (s, c) = (sin(a), cos(a));
    Vec3::new(c * v.x + s * v.z, v.y, -s * v.x + c * v.z)
}

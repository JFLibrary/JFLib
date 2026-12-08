// motiongeom -- (GAME2 quality round 2) the geometry under the motion check (motion.rs): conversions between geom's and
// lib/anim's vectors, rotations as angles, the swing and twist of a rotation about an axis, the cross-section of a
// ring of points as a polygon's area, whether two triangles cross, and the pairs of triangles of one surface that
// cross (a box hierarchy over their boxes, fitgeom's Tree; triangles that share a point are neighbours and never
// count).  f64 throughout, square roots and angles through geom::math: the same answers on every target.

use alloc::vec;
use alloc::vec::Vec;

use geom::Vec3;
use geom::math::{abs, atan2, sqrt};

use crate::fitgeom::{self, Tree, Tri};

pub fn pv(v: Vec3) -> anim::Vec3 {
    anim::Vec3::new(v.x, v.y, v.z)
}

pub fn gv(v: anim::Vec3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

pub const DEG: f64 = 180.0 / core::f64::consts::PI;

/// the distance from p to the segment a-b and the parameter of the closest point (0 at a, 1 at b)
pub fn seg_dist(p: Vec3, a: Vec3, b: Vec3) -> (f64, f64) {
    let d = b - a;
    let l2 = d.length_sq();
    let t = if l2 > 0.0 { ((p - a).dot(d) / l2).clamp(0.0, 1.0) } else { 0.0 };
    ((p - (a + d * t)).length(), t)
}

/// the angle of a unit quaternion's rotation in degrees (0 ..= 180)
pub fn quat_deg(q: anim::Quat) -> f64 {
    let v = sqrt(q.x * q.x + q.y * q.y + q.z * q.z);
    2.0 * atan2(v, abs(q.w)) * DEG
}

/// the twist of a unit quaternion about the unit axis a in degrees (-180 ..= 180): the angle of its rotation about a
/// when it is split into a twist about a and a swing of a
pub fn twist_deg(q: anim::Quat, a: Vec3) -> f64 {
    let p = q.x * a.x + q.y * a.y + q.z * a.z;
    let (mut p, mut w) = (p, q.w);
    if w < 0.0 {
        p = -p;
        w = -w;
    }
    2.0 * atan2(p, w) * DEG
}

/// the swing part of q about the unit axis a: the rotation that turns a where q turns it, by the shortest arc
pub fn swing_deg(q: anim::Quat, a: Vec3) -> f64 {
    let b = gv(q.rotate(pv(a)));
    atan2(a.cross(b).length(), a.dot(b)) * DEG
}

/// a right-handed frame perpendicular to the unit vector a: (e1, e2) with e1 x e2 = a
pub fn frame(a: Vec3) -> (Vec3, Vec3) {
    let helper = if abs(a.x) < 0.6 { Vec3::new(1.0, 0.0, 0.0) } else { Vec3::new(0.0, 1.0, 0.0) };
    let e1 = (helper - a * helper.dot(a)).normalize_or_zero();
    let e2 = a.cross(e1);
    (e1, e2)
}

/// the signed area of a closed polygon (counter-clockwise positive)
pub fn area2(pts: &[(f64, f64)]) -> f64 {
    let n = pts.len();
    let mut s = 0.0;
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        s += a.0 * b.1 - b.0 * a.1;
    }
    s * 0.5
}

/// how far two surfaces must pass through each other to cross (metres): a touch, or a crossing the rounding of a
/// turned figure makes or unmakes, is none
pub const CROSS_EPS: f64 = 1e-9;

/// whether two triangles cross properly: an edge of one passes through the inside of the other, its ends more than
/// CROSS_EPS on either side of the other's plane, the crossing more than CROSS_EPS inside each of its edges (a touch,
/// an edge in the other's plane or through its edge, is no crossing: it comes and goes with the rounding)
pub fn tris_cross(a: &Tri, b: &Tri) -> bool {
    for (x, y) in [(a, b), (b, a)] {
        let n = (y[1] - y[0]).cross(y[2] - y[0]);
        let nl = n.length();
        if !(nl > 0.0) {
            continue;
        }
        let n = n * (1.0 / nl);
        for k in 0..3 {
            let (p, q) = (x[k], x[(k + 1) % 3]);
            let (dp, dq) = ((p - y[0]).dot(n), (q - y[0]).dot(n));
            if !((dp > CROSS_EPS && dq < -CROSS_EPS) || (dp < -CROSS_EPS && dq > CROSS_EPS)) {
                continue;
            }
            let c = p + (q - p) * (dp / (dp - dq));
            // (inside each edge of y by more than CROSS_EPS: the distance to the edge's line on y's side)
            let inside = (0..3).all(|e| {
                let (u, w) = (y[e], y[(e + 1) % 3]);
                let d = w - u;
                let dl = d.length();
                dl > 0.0 && n.cross(d).dot(c - u) / dl > CROSS_EPS
            });
            if inside {
                return true;
            }
        }
    }
    false
}

/// The pairs of triangles (t, u), t < u, of the same surface that cross and share no point, in ascending order:
/// `tris` over the points `pts`, `surface` the surface of each triangle.  With `moved` (per point) only the pairs with
/// a triangle that has a moved point: two triangles that kept their places cross as they did.
pub fn crossing_pairs(tris: &[[u32; 3]], surface: &[u32], pts: &[Vec3], moved: Option<&[bool]>) -> Vec<(u32, u32)> {
    let corners = |t: usize| -> Tri { [pts[tris[t][0] as usize], pts[tris[t][1] as usize], pts[tris[t][2] as usize]] };
    let boxes: Vec<(Vec3, Vec3)> = (0..tris.len()).map(|t| fitgeom::tri_box(&corners(t))).collect();
    let tree = Tree::new(&boxes);
    let mut out = Vec::new();
    let mut cand: Vec<u32> = Vec::new();
    let tri_moved: Vec<bool> = match moved {
        Some(m) => tris.iter().map(|t| t.iter().any(|&c| m[c as usize])).collect(),
        None => vec![true; tris.len()],
    };
    for t in 0..tris.len() {
        let (lo, hi) = boxes[t];
        // (a triangle collapsed to a point crosses nothing anyone sees)
        if !tri_moved[t] || (hi - lo).length_sq() == 0.0 {
            continue;
        }
        tree.query(lo, hi, &mut cand);
        let ct = corners(t);
        // (each pair once: from its lower triangle when both moved, else from the moved one)
        for &u in cand.iter().filter(|&&u| u as usize > t || !tri_moved[u as usize]) {
            let u = u as usize;
            if u == t {
                continue;
            }
            if surface[u] != surface[t] {
                continue;
            }
            let (a, b) = (tris[t], tris[u]);
            if a.iter().any(|p| b.contains(p)) {
                continue;
            }
            if tris_cross(&ct, &corners(u)) {
                out.push(((t.min(u)) as u32, (t.max(u)) as u32));
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// the pairs of `now` that are not in `before` (both ascending)
pub fn new_pairs(now: &[(u32, u32)], before: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let mut j = 0;
    for &p in now {
        while j < before.len() && before[j] < p {
            j += 1;
        }
        if j < before.len() && before[j] == p {
            continue;
        }
        out.push(p);
    }
    out
}

/// the median of a list (sorted in place); 0 for none
pub fn median(v: &mut [f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

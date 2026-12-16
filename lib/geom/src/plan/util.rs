// util -- the small geometry of plan: vectors as [f64; 2], the location of a point in contours (exact), distances,
// arcs as chords, an interior point of a polygon, and the queries on polygons (area, distance, overlap)

use alloc::vec::Vec;

use super::Pt;
use crate::Error;
use crate::exact::orient2d;
pub(crate) use crate::math::{abs, atan2, cos, max, min, sin, sqrt};
use crate::region::{self, FillRule, Operand};

#[inline]
pub(crate) fn sub(a: Pt, b: Pt) -> Pt {
    [a[0] - b[0], a[1] - b[1]]
}

#[inline]
pub(crate) fn add(a: Pt, b: Pt) -> Pt {
    [a[0] + b[0], a[1] + b[1]]
}

#[inline]
pub(crate) fn mul(a: Pt, s: f64) -> Pt {
    [a[0] * s, a[1] * s]
}

#[inline]
pub(crate) fn dot(a: Pt, b: Pt) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

#[inline]
pub(crate) fn cross(a: Pt, b: Pt) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

#[inline]
pub(crate) fn norm(a: Pt) -> f64 {
    sqrt(a[0] * a[0] + a[1] * a[1])
}

#[inline]
pub(crate) fn dist(a: Pt, b: Pt) -> f64 {
    norm(sub(a, b))
}

/// a unit vector (None for a zero one)
#[inline]
pub(crate) fn unit(a: Pt) -> Option<Pt> {
    let l = norm(a);
    if l > 0.0 && l.is_finite() { Some([a[0] / l, a[1] / l]) } else { None }
}

/// turned a quarter counter-clockwise: the left normal of a direction
#[inline]
pub(crate) fn left(a: Pt) -> Pt {
    [-a[1], a[0]]
}

/// a + (b - a) t
#[inline]
pub(crate) fn lerp(a: Pt, b: Pt, t: f64) -> Pt {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// signed zeros as +0 (bit-equal output however a point was reached)
#[inline]
pub(crate) fn clean(p: Pt) -> Pt {
    [p[0] + 0.0, p[1] + 0.0]
}

/// the distance from p to segment a-b and the parameter of the nearest point (0..=1)
pub(crate) fn seg_dist(p: Pt, a: Pt, b: Pt) -> (f64, f64) {
    let d = sub(b, a);
    let l2 = dot(d, d);
    let t = if l2 > 0.0 { max(0.0, min(1.0, dot(sub(p, a), d) / l2)) } else { 0.0 };
    (dist(p, lerp(a, b, t)), t)
}

/// the box [x0, y0, x1, y1] of points
pub(crate) fn bbox<'a>(pts: impl IntoIterator<Item = &'a Pt>) -> [f64; 4] {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for p in pts {
        b[0] = min(b[0], p[0]);
        b[1] = min(b[1], p[1]);
        b[2] = max(b[2], p[0]);
        b[3] = max(b[3], p[1]);
    }
    b
}

/// the box of contours
pub(crate) fn bbox_of(contours: &[Vec<Pt>]) -> [f64; 4] {
    bbox(contours.iter().flatten())
}

/// whether two boxes overlap or come within `pad` of each other
#[inline]
pub(crate) fn boxes_meet(a: &[f64; 4], b: &[f64; 4], pad: f64) -> bool {
    a[0] <= b[2] + pad && b[0] <= a[2] + pad && a[1] <= b[3] + pad && b[1] <= a[3] + pad
}

/// the signed area of one closed contour (shoelace about its first point)
pub(crate) fn ring_area(c: &[Pt]) -> f64 {
    let Some(&o) = c.first() else { return 0.0 };
    let n = c.len();
    let mut a = 0.0;
    for i in 0..n {
        let (p, q) = (sub(c[i], o), sub(c[(i + 1) % n], o));
        a += p[0] * q[1] - q[0] * p[1];
    }
    a * 0.5
}

/// the length of a closed contour
pub(crate) fn ring_length(c: &[Pt]) -> f64 {
    let n = c.len();
    (0..n).fold(0.0, |s, i| s + dist(c[i], c[(i + 1) % n]))
}

/// the length of an open polyline
pub(crate) fn path_length(c: &[Pt]) -> f64 {
    c.windows(2).fold(0.0, |s, w| s + dist(w[0], w[1]))
}

/// Points on an arc about `c` of radius `r0` at the start and `r1` at the end, from angle `a0` (radians) turning
/// by `sweep` (positive counter-clockwise): the inner points only (the ends are the caller's), as many chords as
/// keep within `tol` of a circle of the larger radius.
pub(crate) fn arc_inner(c: Pt, r0: f64, r1: f64, a0: f64, sweep: f64, tol: f64) -> Vec<Pt> {
    let r = max(r0, r1);
    if !(r > 0.0 && sweep.is_finite()) || abs(sweep) < 1e-9 {
        return Vec::new();
    }
    // the angle of one chord: 2 acos(1 - tol / r), acos(x) as atan2(sqrt(1 - x^2), x)
    let x = max(-1.0, 1.0 - tol / r);
    let step = 2.0 * atan2(sqrt(max(0.0, 1.0 - x * x)), x);
    let n = if step > 0.0 { (abs(sweep) / step) as usize + 1 } else { 64 };
    let n = n.clamp(1, 256);
    (1..n)
        .map(|k| {
            let t = k as f64 / n as f64;
            let a = a0 + sweep * t;
            let rr = r0 + (r1 - r0) * t;
            clean([c[0] + rr * cos(a), c[1] + rr * sin(a)])
        })
        .collect()
}

/// the angle of a vector (radians, -pi..pi)
#[inline]
pub(crate) fn angle(v: Pt) -> f64 {
    atan2(v[1], v[0])
}

/// the turn from angle a to angle b counter-clockwise, in (0, 2 pi]
pub(crate) fn ccw_sweep(a: f64, b: f64) -> f64 {
    let tau = core::f64::consts::TAU;
    let mut s = b - a;
    while s <= 0.0 {
        s += tau;
    }
    while s > tau {
        s -= tau;
    }
    s
}

// ---------------------------------------------------------------- location and queries

/// Where a point lies in a region given by closed contours (outer contours and holes, filled where the winding
/// number is not 0).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Location {
    Inside,
    Boundary,
    Outside,
}

/// The location of `p` in the contours (non-zero winding), decided exactly: on an edge is Boundary.
pub fn locate(contours: &[Vec<Pt>], p: Pt) -> Location {
    let mut w = 0i64;
    for c in contours {
        let n = c.len();
        if n == 0 {
            continue;
        }
        for i in 0..n {
            let (a, b) = (c[i], c[(i + 1) % n]);
            if a == p {
                return Location::Boundary;
            }
            let o = orient2d(a, b, p);
            if o == 0 && min(a[0], b[0]) <= p[0] && p[0] <= max(a[0], b[0]) && min(a[1], b[1]) <= p[1] && p[1] <= max(a[1], b[1]) {
                return Location::Boundary;
            }
            if a[1] <= p[1] {
                if b[1] > p[1] && o > 0 {
                    w += 1;
                }
            } else if b[1] <= p[1] && o < 0 {
                w -= 1;
            }
        }
    }
    if w != 0 { Location::Inside } else { Location::Outside }
}

/// The area of contours: the sum of their signed areas (outer contours counter-clockwise count positive, holes
/// clockwise negative).
pub fn area(contours: &[Vec<Pt>]) -> f64 {
    contours.iter().fold(0.0, |s, c| s + ring_area(c))
}

/// whether segments a-b and c-d meet (cross, touch or overlap), exactly
pub(crate) fn segments_meet(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    let (o1, o2) = (orient2d(a, b, c), orient2d(a, b, d));
    let (o3, o4) = (orient2d(c, d, a), orient2d(c, d, b));
    if o1 * o2 < 0 && o3 * o4 < 0 {
        return true;
    }
    let on = |p: Pt, q: Pt, r: Pt| min(p[0], q[0]) <= r[0] && r[0] <= max(p[0], q[0]) && min(p[1], q[1]) <= r[1] && r[1] <= max(p[1], q[1]);
    (o1 == 0 && on(a, b, c)) || (o2 == 0 && on(a, b, d)) || (o3 == 0 && on(c, d, a)) || (o4 == 0 && on(c, d, b))
}

/// the distance between segments a-b and c-d
pub(crate) fn seg_seg_dist(a: Pt, b: Pt, c: Pt, d: Pt) -> f64 {
    if segments_meet(a, b, c, d) {
        return 0.0;
    }
    min(min(seg_dist(a, c, d).0, seg_dist(b, c, d).0), min(seg_dist(c, a, b).0, seg_dist(d, a, b).0))
}

/// The distance between two regions given by contours (0 when they overlap or touch): the nearest pair of
/// edges, or 0 when a point of one lies in the other.
pub fn polygon_distance(a: &[Vec<Pt>], b: &[Vec<Pt>]) -> f64 {
    let first = |cs: &[Vec<Pt>]| cs.iter().find_map(|c| c.first().copied());
    if let Some(p) = first(a) {
        if locate(b, p) != Location::Outside {
            return 0.0;
        }
    }
    if let Some(p) = first(b) {
        if locate(a, p) != Location::Outside {
            return 0.0;
        }
    }
    let mut best = f64::INFINITY;
    for ca in a {
        let na = ca.len();
        for i in 0..na {
            let (p, q) = (ca[i], ca[(i + 1) % na]);
            for cb in b {
                let nb = cb.len();
                for j in 0..nb {
                    let d = seg_seg_dist(p, q, cb[j], cb[(j + 1) % nb]);
                    if d < best {
                        best = d;
                        if d == 0.0 {
                            return 0.0;
                        }
                    }
                }
            }
        }
    }
    best
}

/// whether two regions come within `tol` of each other (a parcel touches a street: tol a few centimetres)
pub fn touches(a: &[Vec<Pt>], b: &[Vec<Pt>], tol: f64) -> bool {
    polygon_distance(a, b) <= tol
}

/// The area two regions share (each filled non-zero), through region's exact intersection.
pub fn overlap_area(a: &[Vec<Pt>], b: &[Vec<Pt>]) -> Result<f64, Error> {
    let ops = [Operand::closed(a.to_vec()), Operand::closed(b.to_vec())];
    Ok(region::area(&region::intersection(&ops, FillRule::NonZero)?))
}

/// A point inside the region (an outer contour and its holes): the centroid of the largest ear of the outer
/// contour's triangulation that is inside, else the middle of a short step inward from the longest edge.
pub(crate) fn interior_point(contours: &[Vec<Pt>]) -> Option<Pt> {
    let outer = contours.iter().filter(|c| c.len() >= 3).max_by(|a, b| ring_area(a).total_cmp(&ring_area(b)))?;
    let mut ring = outer.clone();
    if ring_area(&ring) < 0.0 {
        ring.reverse();
    }
    if let Ok(tris) = crate::poly::triangulate(&ring) {
        let mut cand: Vec<(f64, usize)> = tris
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let (a, b, c) = (ring[t[0] as usize], ring[t[1] as usize], ring[t[2] as usize]);
                (abs(cross(sub(b, a), sub(c, a))), i)
            })
            .collect();
        cand.sort_by(|x, y| y.0.total_cmp(&x.0).then(x.1.cmp(&y.1)));
        for &(_, i) in &cand {
            let t = tris[i];
            let (a, b, c) = (ring[t[0] as usize], ring[t[1] as usize], ring[t[2] as usize]);
            let p = [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0];
            if locate(contours, p) == Location::Inside {
                return Some(p);
            }
        }
    }
    // a step inward from the middle of each edge, longest first
    let n = ring.len();
    let mut edges: Vec<(f64, usize)> = (0..n).map(|i| (dist(ring[i], ring[(i + 1) % n]), i)).collect();
    edges.sort_by(|x, y| y.0.total_cmp(&x.0).then(x.1.cmp(&y.1)));
    for &(l, i) in &edges {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        let Some(d) = unit(sub(b, a)) else { continue };
        let m = lerp(a, b, 0.5);
        for f in [1e-3, 1e-5, 1e-7] {
            let p = add(m, mul(left(d), l * f));
            if locate(contours, p) == Location::Inside {
                return Some(p);
            }
        }
    }
    None
}

/// Contours without the slivers a region operation can leave where two shapes nearly coincide: an area under
/// 1e-6 m², or under the perimeter times 1e-5 m (thinner than a hundredth of a millimetre on average).
pub(crate) fn drop_slivers(contours: Vec<region::Contour>) -> Vec<region::Contour> {
    contours
        .into_iter()
        .map(|mut c| {
            unspike(&mut c.points, Some(&mut c.marks));
            c
        })
        .filter(|c| c.points.len() >= 3)
        .filter(|c| {
            let a = abs(c.area());
            a >= 1e-6 && a >= ring_length(&c.points) * 1e-5
        })
        .collect()
}

/// A contour without the slits rounding can leave (the boundary running out to a point and straight back): a vertex
/// where it turns back on itself, or one closer than 10 µm to its neighbour, is removed until none is left; `facing`, when given, loses
/// the entry of each removed vertex (the merged edge keeps the facing of the edge before it).
pub(crate) fn unspike<T>(c: &mut Vec<Pt>, mut facing: Option<&mut Vec<T>>) {
    let mut i = 0;
    let mut guard = 0;
    while c.len() >= 3 && guard < 4 * c.len() + 16 {
        let n = c.len();
        if i >= n {
            i = 0;
            guard += 1;
            continue;
        }
        let (a, b, d) = (c[(i + n - 1) % n], c[i], c[(i + 1) % n]);
        let (u, v) = (sub(b, a), sub(d, b));
        let (lu, lv) = (norm(u), norm(v));
        // points closer than 10 µm are one (the grid's steps), and a turn straight back goes
        let back = lu < 1e-5 || lv < 1e-5 || (dot(u, v) < 0.0 && abs(cross(u, v)) <= 1e-9 * lu * lv);
        if back {
            c.remove(i);
            if let Some(f) = facing.as_deref_mut() {
                if i < f.len() {
                    f.remove(i);
                }
            }
            i = i.saturating_sub(1);
            guard += 1;
        } else {
            i += 1;
            if i == n {
                break;
            }
        }
    }
}

/// a deterministic generator (xorshift64*), the widths of parcels
pub(crate) struct Rng(u64);

impl Rng {
    pub(crate) fn new(seed: u64) -> Rng {
        // a zero state would stay zero; mix the seed so that small seeds differ at once
        let mut s = seed ^ 0x9E37_79B9_7F4A_7C15;
        s = (s ^ (s >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        s = (s ^ (s >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        s ^= s >> 31;
        Rng(if s == 0 { 1 } else { s })
    }

    pub(crate) fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// uniform in [a, b]
    pub(crate) fn range(&mut self, a: f64, b: f64) -> f64 {
        let u = (self.next() >> 11) as f64 / (1u64 << 53) as f64;
        a + (b - a) * u
    }
}

/// whether the point lies in the box
#[inline]
pub(crate) fn in_box(b: &[f64; 4], p: Pt) -> bool {
    b[0] <= p[0] && p[0] <= b[2] && b[1] <= p[1] && p[1] <= b[3]
}

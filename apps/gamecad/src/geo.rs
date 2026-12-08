// geo -- the plane geometry the checks and the tools need, in f64 with + - * / and the square root only (the same
// answers on every target): distances between points, segments and polylines, crossings, points in polygons, areas,
// lengths along a line, a river's outline from its widths.  The derived geometry of GC3 (street areas, blocks, parcels)
// is lib/geom's, not this.

use alloc::vec::Vec;

pub type P = [f64; 2];

pub fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}

pub fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}

pub fn mul(a: P, k: f64) -> P {
    [a[0] * k, a[1] * k]
}

pub fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

pub fn cross(a: P, b: P) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

pub fn sqrt(x: f64) -> f64 {
    geom::math::sqrt(x)
}

pub fn len(a: P) -> f64 {
    sqrt(dot(a, a))
}

pub fn dist(a: P, b: P) -> f64 {
    len(sub(a, b))
}

pub fn lerp(a: P, b: P, t: f64) -> P {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// the closest point of segment ab to p and its parameter t in [0, 1]
pub fn closest_on_seg(p: P, a: P, b: P) -> (P, f64) {
    let d = sub(b, a);
    let l2 = dot(d, d);
    if l2 <= 0.0 {
        return (a, 0.0);
    }
    let t = (dot(sub(p, a), d) / l2).clamp(0.0, 1.0);
    (lerp(a, b, t), t)
}

pub fn dist_seg(p: P, a: P, b: P) -> f64 {
    dist(p, closest_on_seg(p, a, b).0)
}

/// where segments ab and cd cross: (the point, t on ab, u on cd), touching ends included
pub fn seg_cross(a: P, b: P, c: P, d: P) -> Option<(P, f64, f64)> {
    let r = sub(b, a);
    let s = sub(d, c);
    let den = cross(r, s);
    if den == 0.0 {
        return None;
    }
    let qp = sub(c, a);
    let t = cross(qp, s) / den;
    let u = cross(qp, r) / den;
    if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
        Some((lerp(a, b, t), t, u))
    } else {
        None
    }
}

/// the closest points of segments ab and cd: (distance, the point on ab, the point on cd)
pub fn seg_seg(a: P, b: P, c: P, d: P) -> (f64, P, P) {
    if let Some((x, _, _)) = seg_cross(a, b, c, d) {
        return (0.0, x, x);
    }
    let mut best = (f64::MAX, a, c);
    for (p, s0, s1, other) in [(a, c, d, true), (b, c, d, true), (c, a, b, false), (d, a, b, false)] {
        let (q, _) = closest_on_seg(p, s0, s1);
        let dd = dist(p, q);
        if dd < best.0 {
            best = if other { (dd, p, q) } else { (dd, q, p) };
        }
    }
    best
}

/// the segments of a polyline (closed: the last joins the first)
pub fn segs(pts: &[P], closed: bool) -> Vec<(P, P)> {
    let mut v = Vec::with_capacity(pts.len());
    for w in pts.windows(2) {
        v.push((w[0], w[1]));
    }
    if closed && pts.len() > 2 {
        v.push((pts[pts.len() - 1], pts[0]));
    }
    v
}

/// the closest point of a polyline to p: (distance, the point, the segment's index, the length along the line there)
pub fn closest_on_line(p: P, pts: &[P], closed: bool) -> (f64, P, usize, f64) {
    let mut best = (f64::MAX, p, 0usize, 0.0);
    let mut along = 0.0;
    for (i, (a, b)) in segs(pts, closed).into_iter().enumerate() {
        let (q, t) = closest_on_seg(p, a, b);
        let d = dist(p, q);
        let l = dist(a, b);
        if d < best.0 {
            best = (d, q, i, along + t * l);
        }
        along += l;
    }
    best
}

/// the length of a polyline
pub fn length(pts: &[P], closed: bool) -> f64 {
    segs(pts, closed).iter().map(|(a, b)| dist(*a, *b)).sum()
}

/// the point at length s along a polyline (clamped to its ends)
pub fn at_length(pts: &[P], s: f64) -> P {
    let mut left = s.max(0.0);
    for w in pts.windows(2) {
        let l = dist(w[0], w[1]);
        if left <= l && l > 0.0 {
            return lerp(w[0], w[1], left / l);
        }
        left -= l;
    }
    pts.last().copied().unwrap_or([0.0, 0.0])
}

/// twice the signed area of a ring (counter-clockwise positive)
pub fn area2(pts: &[P]) -> f64 {
    let n = pts.len();
    let mut s = 0.0;
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        s += a[0] * b[1] - b[0] * a[1];
    }
    s
}

pub fn area(pts: &[P]) -> f64 {
    (0.5 * area2(pts)).abs()
}

/// the centre of a ring's area (its mean point for a degenerate one)
pub fn centroid(pts: &[P]) -> P {
    let n = pts.len();
    if n == 0 {
        return [0.0, 0.0];
    }
    let o = pts[0];
    let (mut cx, mut cy, mut a) = (0.0, 0.0, 0.0);
    for i in 0..n {
        let (p, q) = (sub(pts[i], o), sub(pts[(i + 1) % n], o));
        let c = p[0] * q[1] - q[0] * p[1];
        a += c;
        cx += (p[0] + q[0]) * c;
        cy += (p[1] + q[1]) * c;
    }
    if a.abs() < 1e-9 {
        let mut m = [0.0, 0.0];
        for p in pts {
            m = add(m, *p);
        }
        return mul(m, 1.0 / n as f64);
    }
    [o[0] + cx / (3.0 * a), o[1] + cy / (3.0 * a)]
}

/// p inside a ring (even-odd; on the edge counts as either)
pub fn inside(p: P, pts: &[P]) -> bool {
    let n = pts.len();
    let mut c = false;
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        let (a, b) = (pts[i], pts[j]);
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let x = a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
            if p[0] < x {
                c = !c;
            }
        }
        j = i;
    }
    c
}


/// boxes [x0, y0, x1, y1] overlapping by more than `by`
pub fn boxes_meet(a: [f64; 4], b: [f64; 4], by: f64) -> bool {
    a[0] < b[2] - by && b[0] < a[2] - by && a[1] < b[3] - by && b[1] < a[3] - by
}

/// the unit normal to the left of direction d (zero for a zero d)
pub fn left(d: P) -> P {
    let l = len(d);
    if l <= 0.0 { [0.0, 0.0] } else { [-d[1] / l, d[0] / l] }
}

/// the outline of a band of varying width along a polyline (a river): the left side forwards, the right side back;
/// the offsets meet at the bisector of each corner, limited to twice the half width
pub fn band_outline(pts: &[P], widths: &[f64]) -> Vec<P> {
    let n = pts.len();
    let mut l = Vec::with_capacity(n);
    let mut r = Vec::with_capacity(n);
    for i in 0..n {
        let h = 0.5 * widths.get(i).copied().unwrap_or(1.0);
        let din = if i > 0 { left(sub(pts[i], pts[i - 1])) } else { [0.0, 0.0] };
        let dout = if i + 1 < n { left(sub(pts[i + 1], pts[i])) } else { [0.0, 0.0] };
        let s = add(din, dout);
        let sl = len(s);
        let nrm = if sl <= 1e-12 { if i > 0 { din } else { dout } } else { mul(s, 1.0 / sl) };
        // the miter's length: h / cos(half the turn), at most 2 h
        let c = if i > 0 && i + 1 < n { dot(nrm, din) } else { 1.0 };
        let k = if c > 0.5 { h / c } else { 2.0 * h };
        l.push(add(pts[i], mul(nrm, k)));
        r.push(sub(pts[i], mul(nrm, k)));
    }
    r.reverse();
    l.extend(r);
    l
}

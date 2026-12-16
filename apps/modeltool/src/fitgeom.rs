// fitgeom -- (GAME2 quality round) the geometry under the fit check (fit.rs): a bounding volume hierarchy over the
// triangles of one piece, the closest point of a piece to a point, the distance between two pieces (exact, triangle
// against triangle), whether a point lies inside a closed piece (the parity of three rays, the majority wins), a
// triangle cut to a box and sampled on a grid, the box hierarchy over the pieces themselves.  Every tree is built by
// splitting at the median of the middles along the longest axis with the index as the tie-break, every search walks
// it in a fixed order: the same answers on every target.  f64 throughout, square roots through geom::math.

use alloc::vec::Vec;

use geom::Vec3;
use geom::math::{abs, sqrt};

pub type Tri = [Vec3; 3];

/// leaves hold at most this many triangles (or boxes)
const LEAF: usize = 4;

#[derive(Clone, Copy, Debug)]
struct Node {
    lo: Vec3,
    hi: Vec3,
    /// a leaf: first entry in `order` and count; an inner node: the first child (the second at `right`), count 0
    first: u32,
    count: u32,
    right: u32,
}

/// a box hierarchy over items given by their boxes (the triangles of a piece, or the pieces of a model)
#[derive(Clone, Debug, Default)]
pub struct Tree {
    order: Vec<u32>,
    nodes: Vec<Node>,
}

impl Tree {
    /// over the boxes (lo, hi) of the items 0 .. n
    pub fn new(boxes: &[(Vec3, Vec3)]) -> Tree {
        let n = boxes.len();
        let mut t = Tree { order: (0..n as u32).collect(), nodes: Vec::new() };
        if n > 0 {
            let mids: Vec<Vec3> = boxes.iter().map(|b| (b.0 + b.1) * 0.5).collect();
            t.build(0, n, boxes, &mids);
        }
        t
    }

    fn build(&mut self, from: usize, to: usize, boxes: &[(Vec3, Vec3)], mids: &[Vec3]) -> u32 {
        let first = boxes[self.order[from] as usize];
        let (mut lo, mut hi) = first;
        for &i in &self.order[from..to] {
            lo = lo.min(boxes[i as usize].0);
            hi = hi.max(boxes[i as usize].1);
        }
        let me = self.nodes.len() as u32;
        self.nodes.push(Node { lo, hi, first: from as u32, count: (to - from) as u32, right: 0 });
        if to - from <= LEAF {
            return me;
        }
        // (split along the middles' spread, which stays meaningful when one item is much larger than the others)
        let (mut mlo, mut mhi) = (mids[self.order[from] as usize], mids[self.order[from] as usize]);
        for &i in &self.order[from..to] {
            mlo = mlo.min(mids[i as usize]);
            mhi = mhi.max(mids[i as usize]);
        }
        let s = mhi - mlo;
        let axis = if s.x >= s.y && s.x >= s.z { 0 } else if s.y >= s.z { 1 } else { 2 };
        self.order[from..to].sort_unstable_by(|&a, &b| mids[a as usize][axis].total_cmp(&mids[b as usize][axis]).then(a.cmp(&b)));
        let mid = (from + to) / 2;
        let left = self.build(from, mid, boxes, mids);
        let right = self.build(mid, to, boxes, mids);
        let node = &mut self.nodes[me as usize];
        node.first = left;
        node.count = 0;
        node.right = right;
        me
    }

    /// the items whose boxes meet the box (lo, hi), in ascending order
    pub fn query(&self, lo: Vec3, hi: Vec3, out: &mut Vec<u32>) {
        out.clear();
        if self.nodes.is_empty() {
            return;
        }
        let mut stack: Vec<u32> = Vec::with_capacity(64);
        stack.push(0);
        while let Some(i) = stack.pop() {
            let n = self.nodes[i as usize];
            if !boxes_meet(lo, hi, n.lo, n.hi) {
                continue;
            }
            if n.count > 0 {
                out.extend_from_slice(&self.order[n.first as usize..(n.first + n.count) as usize]);
            } else {
                stack.push(n.right);
                stack.push(n.first);
            }
        }
        out.sort_unstable();
    }
}

/// whether two boxes meet (touching counts)
pub fn boxes_meet(alo: Vec3, ahi: Vec3, blo: Vec3, bhi: Vec3) -> bool {
    alo.x <= bhi.x && blo.x <= ahi.x && alo.y <= bhi.y && blo.y <= ahi.y && alo.z <= bhi.z && blo.z <= ahi.z
}

/// the box around a triangle
pub fn tri_box(t: &Tri) -> (Vec3, Vec3) {
    (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]))
}

/// the triangles of one piece with their hierarchy
#[derive(Clone, Debug, Default)]
pub struct Mesh3 {
    pub tris: Vec<Tri>,
    tree: Tree,
    pub lo: Vec3,
    pub hi: Vec3,
    /// the sign of its volume: +1 when its faces point outward (the normal of a face says which side is outside), -1
    /// inside out
    orient: f64,
}

/// the squared distance from p to the box (0 inside)
fn box_dist2(p: Vec3, lo: Vec3, hi: Vec3) -> f64 {
    let mut s = 0.0;
    for k in 0..3 {
        let x = p[k];
        let d = if x < lo[k] { lo[k] - x } else if x > hi[k] { x - hi[k] } else { 0.0 };
        s += d * d;
    }
    s
}

/// the squared distance between two boxes (0 when they meet)
fn box_box_dist2(alo: Vec3, ahi: Vec3, blo: Vec3, bhi: Vec3) -> f64 {
    let mut s = 0.0;
    for k in 0..3 {
        let d = if ahi[k] < blo[k] { blo[k] - ahi[k] } else if bhi[k] < alo[k] { alo[k] - bhi[k] } else { 0.0 };
        s += d * d;
    }
    s
}

/// three ray directions for the inside test: no simple ratios, so a ray from a point of a grid on an axis-aligned
/// model does not run through edges or along faces
const RAYS: [Vec3; 3] = [Vec3::new(0.5413, 0.6239, 0.5636), Vec3::new(-0.6847, 0.3029, 0.6629), Vec3::new(0.2719, -0.8124, 0.5158)];

impl Mesh3 {
    pub fn new(tris: Vec<Tri>) -> Mesh3 {
        let boxes: Vec<(Vec3, Vec3)> = tris.iter().map(tri_box).collect();
        let (mut lo, mut hi) = boxes.first().copied().unwrap_or((Vec3::ZERO, Vec3::ZERO));
        for b in &boxes {
            lo = lo.min(b.0);
            hi = hi.max(b.1);
        }
        let mut vol = 0.0;
        for t in &tris {
            vol += t[0].dot(t[1].cross(t[2]));
        }
        Mesh3 { tree: Tree::new(&boxes), tris, lo, hi, orient: if vol < 0.0 { -1.0 } else { 1.0 } }
    }

    /// Whether p, whose closest point of the surface is q on triangle t, lies inside (a closed surface): where q lies
    /// inside the face (not on an edge or a corner) the face's normal says it, else the rays of `inside`.
    pub fn inside_near(&self, p: Vec3, t: u32, q: Vec3) -> bool {
        let tri = &self.tris[t as usize];
        let n = (tri[1] - tri[0]).cross(tri[2] - tri[0]);
        let nl = sqrt(n.length_sq());
        if nl > 0.0 {
            // q inside the face: more than a micrometre from each edge's line (e x (q - a) . n = |e| |n| times that
            // distance; a closest point on an edge or a corner lies on it up to rounding)
            let interior = (0..3).all(|k| {
                let (a, b) = (tri[k], tri[(k + 1) % 3]);
                let e = b - a;
                e.cross(q - a).dot(n) > 1e-6 * sqrt(e.length_sq()) * nl
            });
            let s = (p - q).dot(n) * self.orient;
            if interior && s != 0.0 {
                return s < 0.0;
            }
        }
        self.inside(p)
    }

    /// The closest point of the surface to `p` when it is nearer than `limit` (metres): (triangle, the point, the
    /// distance); None when every triangle lies at `limit` or farther.  `stop`: a triangle nearer than this ends the
    /// search at once (the answer is then that triangle, not necessarily the closest).  Ties go to the lower
    /// triangle.
    pub fn closest(&self, p: Vec3, limit: f64, stop: f64) -> Option<(u32, Vec3, f64)> {
        let nodes = &self.tree.nodes;
        if nodes.is_empty() {
            return None;
        }
        let mut best_d2 = limit * limit;
        let stop2 = stop * stop;
        let mut best: Option<(u32, Vec3)> = None;
        let mut stack: Vec<u32> = Vec::with_capacity(64);
        stack.push(0);
        while let Some(i) = stack.pop() {
            let n = nodes[i as usize];
            if box_dist2(p, n.lo, n.hi) >= best_d2 {
                continue;
            }
            if n.count > 0 {
                for &t in &self.tree.order[n.first as usize..(n.first + n.count) as usize] {
                    let (q, d2) = closest_on_triangle(p, &self.tris[t as usize]);
                    let better = d2 < best_d2 || (d2 == best_d2 && best.is_some_and(|b| t < b.0));
                    if better {
                        best_d2 = d2;
                        best = Some((t, q));
                        if d2 < stop2 {
                            return Some((t, q, sqrt(d2)));
                        }
                    }
                }
            } else {
                let (l, r) = (nodes[n.first as usize], nodes[n.right as usize]);
                if box_dist2(p, l.lo, l.hi) <= box_dist2(p, r.lo, r.hi) {
                    stack.push(n.right);
                    stack.push(n.first);
                } else {
                    stack.push(n.first);
                    stack.push(n.right);
                }
            }
        }
        best.map(|(t, q)| (t, q, sqrt(best_d2)))
    }

    /// how many triangles the ray p + s d (s > 0) crosses (interiors only: a ray through an edge counts in neither)
    fn crossings(&self, p: Vec3, d: Vec3) -> u32 {
        let nodes = &self.tree.nodes;
        if nodes.is_empty() {
            return 0;
        }
        let mut count = 0;
        let mut stack: Vec<u32> = Vec::with_capacity(64);
        stack.push(0);
        let inv = Vec3::new(1.0 / d.x, 1.0 / d.y, 1.0 / d.z);
        while let Some(i) = stack.pop() {
            let n = nodes[i as usize];
            if !ray_box(p, inv, n.lo, n.hi) {
                continue;
            }
            if n.count > 0 {
                for &t in &self.tree.order[n.first as usize..(n.first + n.count) as usize] {
                    if ray_triangle(p, d, &self.tris[t as usize]).is_some() {
                        count += 1;
                    }
                }
            } else {
                stack.push(n.right);
                stack.push(n.first);
            }
        }
        count
    }

    /// whether p lies inside the closed surface: the parity of three rays, two of three decide
    pub fn inside(&self, p: Vec3) -> bool {
        if box_dist2(p, self.lo, self.hi) > 0.0 {
            return false;
        }
        let mut votes = 0;
        for (k, d) in RAYS.iter().enumerate() {
            if self.crossings(p, *d) % 2 == 1 {
                votes += 1;
            }
            // (two equal answers decide)
            if votes >= 2 || votes + (2 - k as i32) < 2 {
                break;
            }
        }
        votes >= 2
    }

    /// the nearest hit of the ray p + s d with s in (0, s_max] (d a unit vector): (s, triangle); ties to the lower
    /// triangle
    pub fn ray_hit(&self, p: Vec3, d: Vec3, s_max: f64) -> Option<(f64, u32)> {
        let nodes = &self.tree.nodes;
        if nodes.is_empty() {
            return None;
        }
        let seg = d * s_max;
        let mut best: Option<(f64, u32)> = None;
        let mut stack: Vec<u32> = Vec::with_capacity(64);
        stack.push(0);
        let inv = Vec3::new(1.0 / d.x, 1.0 / d.y, 1.0 / d.z);
        while let Some(i) = stack.pop() {
            let n = nodes[i as usize];
            if !ray_box(p, inv, n.lo, n.hi) {
                continue;
            }
            if n.count > 0 {
                for &t in &self.tree.order[n.first as usize..(n.first + n.count) as usize] {
                    if let Some(r) = segment_triangle(p, seg, &self.tris[t as usize]) {
                        let s = r * s_max;
                        if s > 0.0 && best.is_none_or(|b| s < b.0 || (s == b.0 && t < b.1)) {
                            best = Some((s, t));
                        }
                    }
                }
            } else {
                stack.push(n.right);
                stack.push(n.first);
            }
        }
        best
    }
}

/// The distance between the surfaces of two pieces when it is below `limit`: (distance, the point on a, the point
/// on b); 0 when they cross.  `stop`: a pair of triangles nearer than this ends the search (the answer is then at
/// most `stop`, not necessarily the smallest).  None when they are `limit` or farther apart.
pub fn distance(a: &Mesh3, b: &Mesh3, limit: f64, stop: f64) -> Option<(f64, Vec3, Vec3)> {
    let (na, nb) = (&a.tree.nodes, &b.tree.nodes);
    if na.is_empty() || nb.is_empty() {
        return None;
    }
    let mut best_d2 = limit * limit;
    let stop2 = stop * stop;
    let mut best: Option<(Vec3, Vec3)> = None;
    let mut stack: Vec<(u32, u32)> = Vec::with_capacity(128);
    stack.push((0, 0));
    while let Some((i, j)) = stack.pop() {
        let (x, y) = (na[i as usize], nb[j as usize]);
        if box_box_dist2(x.lo, x.hi, y.lo, y.hi) >= best_d2 {
            continue;
        }
        match (x.count > 0, y.count > 0) {
            (true, true) => {
                for &s in &a.tree.order[x.first as usize..(x.first + x.count) as usize] {
                    let ta = &a.tris[s as usize];
                    for &t in &b.tree.order[y.first as usize..(y.first + y.count) as usize] {
                        let tb = &b.tris[t as usize];
                        let (blo, bhi) = tri_box(tb);
                        let (alo, ahi) = tri_box(ta);
                        if box_box_dist2(alo, ahi, blo, bhi) >= best_d2 {
                            continue;
                        }
                        let (d2, p, q) = tri_tri_dist2(ta, tb);
                        if d2 < best_d2 {
                            best_d2 = d2;
                            best = Some((p, q));
                            if d2 <= stop2 {
                                return Some((sqrt(d2), p, q));
                            }
                        }
                    }
                }
            }
            // descend into the larger box (by its diagonal), the nearer pair first
            (xl, yl) => {
                let split_a = !xl && (yl || (x.hi - x.lo).length_sq() >= (y.hi - y.lo).length_sq());
                if split_a {
                    let (l, r) = (na[x.first as usize], na[x.right as usize]);
                    let (dl, dr) = (box_box_dist2(l.lo, l.hi, y.lo, y.hi), box_box_dist2(r.lo, r.hi, y.lo, y.hi));
                    if dl <= dr {
                        stack.push((x.right, j));
                        stack.push((x.first, j));
                    } else {
                        stack.push((x.first, j));
                        stack.push((x.right, j));
                    }
                } else {
                    let (l, r) = (nb[y.first as usize], nb[y.right as usize]);
                    let (dl, dr) = (box_box_dist2(x.lo, x.hi, l.lo, l.hi), box_box_dist2(x.lo, x.hi, r.lo, r.hi));
                    if dl <= dr {
                        stack.push((i, y.right));
                        stack.push((i, y.first));
                    } else {
                        stack.push((i, y.first));
                        stack.push((i, y.right));
                    }
                }
            }
        }
    }
    best.map(|(p, q)| (sqrt(best_d2), p, q))
}

/// the closest point of a triangle to p (Ericson, Real-Time Collision Detection 5.1.5) and its squared distance
pub fn closest_on_triangle(p: Vec3, t: &Tri) -> (Vec3, f64) {
    let (a, b, c) = (t[0], t[1], t[2]);
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    let at = |q: Vec3| -> (Vec3, f64) { (q, (p - q).length_sq()) };
    if d1 <= 0.0 && d2 <= 0.0 {
        return at(a);
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return at(b);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return at(a + ab * v);
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return at(c);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return at(a + ac * w);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return at(b + (c - b) * w);
    }
    let denom = 1.0 / (va + vb + vc);
    let (v, w) = (vb * denom, vc * denom);
    at(a + ab * v + ac * w)
}

/// the closest points of the segments p1 q1 and p2 q2 (Ericson 5.1.9): (squared distance, on the first, on the
/// second)
pub fn segment_segment(p1: Vec3, q1: Vec3, p2: Vec3, q2: Vec3) -> (f64, Vec3, Vec3) {
    let (d1, d2, r) = (q1 - p1, q2 - p2, p1 - p2);
    let (a, e, f) = (d1.length_sq(), d2.length_sq(), d2.dot(r));
    const EPS: f64 = 1e-30;
    let (s, t);
    if a <= EPS && e <= EPS {
        return ((p1 - p2).length_sq(), p1, p2);
    }
    if a <= EPS {
        s = 0.0;
        t = (f / e).clamp(0.0, 1.0);
    } else {
        let c = d1.dot(r);
        if e <= EPS {
            t = 0.0;
            s = (-c / a).clamp(0.0, 1.0);
        } else {
            let b = d1.dot(d2);
            let denom = a * e - b * b;
            let mut s0 = if denom > 0.0 { ((b * f - c * e) / denom).clamp(0.0, 1.0) } else { 0.0 };
            let mut t0 = (b * s0 + f) / e;
            if t0 < 0.0 {
                t0 = 0.0;
                s0 = (-c / a).clamp(0.0, 1.0);
            } else if t0 > 1.0 {
                t0 = 1.0;
                s0 = ((b - c) / a).clamp(0.0, 1.0);
            }
            s = s0;
            t = t0;
        }
    }
    let (c1, c2) = (p1 + d1 * s, p2 + d2 * t);
    ((c1 - c2).length_sq(), c1, c2)
}

/// the parameter s in [0, 1] where the segment a + s d crosses the triangle (closed: edges count), None when it
/// misses or runs parallel to it
pub fn segment_triangle(a: Vec3, d: Vec3, t: &Tri) -> Option<f64> {
    let (e1, e2) = (t[1] - t[0], t[2] - t[0]);
    let p = d.cross(e2);
    let det = e1.dot(p);
    let scale = e1.length_sq().max(e2.length_sq()) * sqrt(d.length_sq());
    if !(abs(det) > 1e-14 * scale) {
        return None;
    }
    let inv = 1.0 / det;
    let s = a - t[0];
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = d.dot(q) * inv;
    if !(v >= 0.0 && u + v <= 1.0) {
        return None;
    }
    let r = e2.dot(q) * inv;
    if (0.0..=1.0).contains(&r) { Some(r) } else { None }
}

/// the parameter s > 0 where the ray p + s d crosses the open triangle (its interior: a ray through an edge or a
/// corner hits neither of the triangles there, so the parity of the inside test does not count it twice)
fn ray_triangle(p: Vec3, d: Vec3, t: &Tri) -> Option<f64> {
    let (e1, e2) = (t[1] - t[0], t[2] - t[0]);
    let q = d.cross(e2);
    let det = e1.dot(q);
    let scale = e1.length_sq().max(e2.length_sq());
    if !(abs(det) > 1e-14 * scale) {
        return None;
    }
    let inv = 1.0 / det;
    let s = p - t[0];
    let u = s.dot(q) * inv;
    if !(u > 0.0 && u < 1.0) {
        return None;
    }
    let r = s.cross(e1);
    let v = d.dot(r) * inv;
    if !(v > 0.0 && u + v < 1.0) {
        return None;
    }
    let s = e2.dot(r) * inv;
    if s > 0.0 { Some(s) } else { None }
}

/// whether the ray p + s d (s >= 0; inv = 1 / d per axis) meets the box
fn ray_box(p: Vec3, inv: Vec3, lo: Vec3, hi: Vec3) -> bool {
    let (mut t0, mut t1) = (0.0f64, f64::INFINITY);
    for k in 0..3 {
        let (mut u, mut v) = ((lo[k] - p[k]) * inv[k], (hi[k] - p[k]) * inv[k]);
        if u.is_nan() || v.is_nan() {
            // (a ray in the box's plane on an axis it does not move along: inside that slab or not)
            if p[k] < lo[k] || p[k] > hi[k] {
                return false;
            }
            continue;
        }
        if u > v {
            core::mem::swap(&mut u, &mut v);
        }
        t0 = t0.max(u);
        t1 = t1.min(v);
        if t0 > t1 {
            return false;
        }
    }
    true
}

/// The squared distance between two triangles and the closest points: 0 where an edge of one crosses the other,
/// else the smallest of the six corner-to-triangle and nine edge-to-edge distances (exact for triangles that do not
/// cross).
pub fn tri_tri_dist2(a: &Tri, b: &Tri) -> (f64, Vec3, Vec3) {
    for (x, y) in [(a, b), (b, a)] {
        for k in 0..3 {
            let (p, q) = (x[k], x[(k + 1) % 3]);
            if let Some(s) = segment_triangle(p, q - p, y) {
                let at = p + (q - p) * s;
                return (0.0, at, at);
            }
        }
    }
    let mut best = (f64::INFINITY, a[0], b[0]);
    for k in 0..3 {
        let (q, d2) = closest_on_triangle(a[k], b);
        if d2 < best.0 {
            best = (d2, a[k], q);
        }
        let (q, d2) = closest_on_triangle(b[k], a);
        if d2 < best.0 {
            best = (d2, q, b[k]);
        }
    }
    for i in 0..3 {
        for j in 0..3 {
            let (d2, p, q) = segment_segment(a[i], a[(i + 1) % 3], b[j], b[(j + 1) % 3]);
            if d2 < best.0 {
                best = (d2, p, q);
            }
        }
    }
    best
}

/// The part of the convex polygon `t` (a triangle, or what an earlier cut left) inside the box (lo, hi) (Sutherland and
/// Hodgman against the six planes); empty when nothing of it lies inside.
pub fn clip_to_box(t: &[Vec3], lo: Vec3, hi: Vec3) -> Vec<Vec3> {
    let mut poly: Vec<Vec3> = t.to_vec();
    for k in 0..3 {
        for (bound, keep_below) in [(lo[k], false), (hi[k], true)] {
            if poly.is_empty() {
                return poly;
            }
            let inside = |p: &Vec3| if keep_below { p[k] <= bound } else { p[k] >= bound };
            let mut out = Vec::with_capacity(poly.len() + 2);
            for i in 0..poly.len() {
                let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
                let (pi, qi) = (inside(&p), inside(&q));
                if pi {
                    out.push(p);
                }
                if pi != qi {
                    let s = (bound - p[k]) / (q[k] - p[k]);
                    let mut x = p + (q - p) * s;
                    // (exactly on the plane, whatever the rounding said)
                    match k {
                        0 => x.x = bound,
                        1 => x.y = bound,
                        _ => x.z = bound,
                    }
                    out.push(x);
                }
            }
            poly = out;
        }
    }
    poly
}

/// How a triangle is sampled at `s` metres: from the corner opposite its longest edge along the two edges there, n1
/// and n2 steps (each step at most s long; the points with u + v <= 1), and n3 steps along the longest edge; a sliver
/// thinner than s only along its three edges (n1 = n2 = 0 then, and the edges get their own steps).
fn tri_grid(t: &Tri, s: f64) -> (usize, [usize; 3], bool) {
    let len = [(t[1] - t[0]).length_sq(), (t[2] - t[1]).length_sq(), (t[0] - t[2]).length_sq()];
    // the longest edge k runs from corner k to k + 1; the corner opposite is k + 2
    let k = if len[0] >= len[1] && len[0] >= len[2] { 0 } else if len[1] >= len[2] { 1 } else { 2 };
    let steps = |l2: f64| -> usize {
        let n = sqrt(l2) / s;
        if n.is_finite() { (n.min(2000.0) as usize) + 1 } else { 1 }
    };
    let area2 = (t[1] - t[0]).cross(t[2] - t[0]).length();
    let height = if len[k] > 0.0 { area2 / sqrt(len[k]) } else { 0.0 };
    let c = (k + 2) % 3;
    // the two edges from corner c: to c + 1 (= k) and to c + 2 (= k + 1)
    let n1 = steps((t[k] - t[c]).length_sq());
    let n2 = steps((t[(k + 1) % 3] - t[c]).length_sq());
    (c, [n1, n2, steps(len[k])], height < s)
}

/// how many points sample_polygon gives at spacing `s`
pub fn sample_count(poly: &[Vec3], s: f64) -> usize {
    if poly.len() < 3 {
        return poly.len();
    }
    let mut total = 0;
    for i in 1..poly.len() - 1 {
        let t = [poly[0], poly[i], poly[i + 1]];
        let (_, n, thin) = tri_grid(&t, s);
        total += if thin { n[0] + n[1] + n[2] + 3 } else { (n[0] + 1) * (n[1] + 1) / 2 + n[0] + n[1] + n[2] + 3 };
    }
    total
}

/// Points on the convex polygon `poly` (a fan of triangles from its first corner), no two neighbours farther apart
/// than `spacing` along a triangle's edges: each triangle's corners and edges and a grid inside (tri_grid); pushed to
/// `out` (duplicates where the triangles meet).
pub fn sample_polygon(poly: &[Vec3], spacing: f64, out: &mut Vec<Vec3>) {
    if poly.len() < 3 {
        out.extend_from_slice(poly);
        return;
    }
    let s = spacing.max(1e-6);
    for i in 1..poly.len() - 1 {
        let t = [poly[0], poly[i], poly[i + 1]];
        let (c, n, thin) = tri_grid(&t, s);
        let (o, e1, e2) = (t[c], t[(c + 1) % 3] - t[c], t[(c + 2) % 3] - t[c]);
        // the three edges
        for (a, b, m) in [(t[c], t[(c + 1) % 3], n[0]), (t[c], t[(c + 2) % 3], n[1]), (t[(c + 1) % 3], t[(c + 2) % 3], n[2])] {
            for j in 0..=m {
                out.push(a + (b - a) * (j as f64 / m as f64));
            }
        }
        if thin {
            continue;
        }
        // inside: u along e1, v along e2, u + v < 1
        for a in 1..n[0] {
            let u = a as f64 / n[0] as f64;
            for b in 1..n[1] {
                let v = b as f64 / n[1] as f64;
                if u + v >= 1.0 {
                    break;
                }
                out.push(o + e1 * u + e2 * v);
            }
        }
    }
}

/// the spacing at which the polygons give at most `cap` points: `spacing`, or larger
pub fn spacing_for(polys: &[&[Vec3]], spacing: f64, cap: usize) -> f64 {
    let mut s = spacing.max(1e-6);
    for _ in 0..60 {
        let total: usize = polys.iter().map(|p| sample_count(p, s)).sum();
        if total <= cap {
            break;
        }
        s *= 1.25;
    }
    s
}

/// a union-find over n items; the smaller root wins, so groups do not depend on the order of unions
pub struct Groups {
    parent: Vec<u32>,
}

impl Groups {
    pub fn new(n: usize) -> Groups {
        Groups { parent: (0..n as u32).collect() }
    }

    pub fn find(&mut self, mut a: u32) -> u32 {
        while self.parent[a as usize] != a {
            let p = self.parent[a as usize];
            self.parent[a as usize] = self.parent[p as usize];
            a = p;
        }
        a
    }

    pub fn unite(&mut self, a: u32, b: u32) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra < rb {
            self.parent[rb as usize] = ra;
        } else if rb < ra {
            self.parent[ra as usize] = rb;
        }
    }
}

/// The main axis of a cloud of points (the eigenvector of the largest eigenvalue of their covariance, by Jacobi
/// rotations: deterministic) and all three axes, longest first: unit vectors.
pub fn principal_axes(points: &[Vec3]) -> [Vec3; 3] {
    let n = points.len().max(1) as f64;
    let mut c = Vec3::ZERO;
    for p in points {
        c += *p;
    }
    c = c / n;
    let mut m = [[0.0f64; 3]; 3];
    for p in points {
        let d = *p - c;
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] += d[i] * d[j];
            }
        }
    }
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _sweep in 0..32 {
        let off = m[0][1] * m[0][1] + m[0][2] * m[0][2] + m[1][2] * m[1][2];
        if off <= 1e-30 * (m[0][0] * m[0][0] + m[1][1] * m[1][1] + m[2][2] * m[2][2]).max(1e-300) {
            break;
        }
        for (p, q) in [(0usize, 1usize), (0, 2), (1, 2)] {
            if abs(m[p][q]) < 1e-300 {
                continue;
            }
            let theta = (m[q][q] - m[p][p]) / (2.0 * m[p][q]);
            let t = if theta >= 0.0 { 1.0 / (theta + sqrt(theta * theta + 1.0)) } else { -1.0 / (-theta + sqrt(theta * theta + 1.0)) };
            let cs = 1.0 / sqrt(t * t + 1.0);
            let sn = t * cs;
            // m = J^T m J
            for k in 0..3 {
                let (mkp, mkq) = (m[k][p], m[k][q]);
                m[k][p] = cs * mkp - sn * mkq;
                m[k][q] = sn * mkp + cs * mkq;
            }
            for k in 0..3 {
                let (mpk, mqk) = (m[p][k], m[q][k]);
                m[p][k] = cs * mpk - sn * mqk;
                m[q][k] = sn * mpk + cs * mqk;
            }
            for row in v.iter_mut() {
                let (vp, vq) = (row[p], row[q]);
                row[p] = cs * vp - sn * vq;
                row[q] = sn * vp + cs * vq;
            }
        }
    }
    let mut idx = [0usize, 1, 2];
    idx.sort_by(|&a, &b| m[b][b].total_cmp(&m[a][a]).then(a.cmp(&b)));
    let col = |k: usize| Vec3::new(v[0][k], v[1][k], v[2][k]).normalize_or_zero();
    [col(idx[0]), col(idx[1]), col(idx[2])]
}

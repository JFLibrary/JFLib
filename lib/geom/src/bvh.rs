// bvh -- (GAME2 wave 2c) a bounding volume hierarchy over a mesh's triangles for skin.rs: whether a segment
// crosses the surface (is a bone visible from a point) and the closest point of the surface (weights carried
// from one mesh to another).  Built by splitting at the median of the triangles' middles along the longest axis
// of their box (sorted with the triangle as the tie-break), so the tree and every answer are the same on every
// target.

use alloc::vec::Vec;

use crate::math::Vec3;

/// leaves hold at most this many triangles
const LEAF: usize = 4;

/// how far beyond its edges (in barycentric units) a segment still counts as passing through a triangle
const EDGE: f64 = 1e-9;

#[derive(Clone, Copy, Debug)]
struct Node {
    lo: Vec3,
    hi: Vec3,
    /// a leaf: first triangle in `order` and count; an inner node: the first child (the second follows it at
    /// `right`) and count 0
    first: u32,
    count: u32,
    right: u32,
}

/// the hierarchy over triangles given by three corner positions each
pub(crate) struct Bvh {
    tris: Vec<[Vec3; 3]>,
    order: Vec<u32>,
    nodes: Vec<Node>,
}

impl Bvh {
    pub fn new(tris: Vec<[Vec3; 3]>) -> Bvh {
        let n = tris.len();
        let mut b = Bvh { tris, order: (0..n as u32).collect(), nodes: Vec::new() };
        if n > 0 {
            let mids: Vec<Vec3> = b.tris.iter().map(|t| (t[0] + t[1] + t[2]) / 3.0).collect();
            b.build(0, n, &mids);
        }
        b
    }

    fn bounds(&self, from: usize, to: usize) -> (Vec3, Vec3) {
        let t0 = self.tris[self.order[from] as usize];
        let (mut lo, mut hi) = (t0[0], t0[0]);
        for &t in &self.order[from..to] {
            for p in self.tris[t as usize] {
                lo = lo.min(p);
                hi = hi.max(p);
            }
        }
        (lo, hi)
    }

    /// the node of order[from..to]; its index
    fn build(&mut self, from: usize, to: usize, mids: &[Vec3]) -> u32 {
        let (lo, hi) = self.bounds(from, to);
        let me = self.nodes.len() as u32;
        self.nodes.push(Node { lo, hi, first: from as u32, count: (to - from) as u32, right: 0 });
        if to - from <= LEAF {
            return me;
        }
        let s = hi - lo;
        let axis = if s.x >= s.y && s.x >= s.z { 0 } else if s.y >= s.z { 1 } else { 2 };
        self.order[from..to].sort_unstable_by(|&a, &b| mids[a as usize][axis].total_cmp(&mids[b as usize][axis]).then(a.cmp(&b)));
        let mid = (from + to) / 2;
        let left = self.build(from, mid, mids);
        let right = self.build(mid, to, mids);
        let node = &mut self.nodes[me as usize];
        node.first = left;
        node.count = 0;
        node.right = right;
        me
    }

    /// whether the segment a -> b crosses a triangle at a parameter in (t_min, 1], leaving out the triangles
    /// `skip` names (those around the point it starts on)
    pub fn blocked(&self, a: Vec3, b: Vec3, t_min: f64, skip: &dyn Fn(u32) -> bool) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        let d = b - a;
        let mut stack: Vec<u32> = Vec::with_capacity(64);
        stack.push(0);
        while let Some(i) = stack.pop() {
            let n = self.nodes[i as usize];
            if !segment_box(a, d, n.lo, n.hi) {
                continue;
            }
            if n.count > 0 {
                for &t in &self.order[n.first as usize..(n.first + n.count) as usize] {
                    if skip(t) {
                        continue;
                    }
                    if let Some(s) = segment_triangle(a, d, &self.tris[t as usize]) {
                        if s > t_min && s <= 1.0 {
                            return true;
                        }
                    }
                }
            } else {
                stack.push(n.right);
                stack.push(n.first);
            }
        }
        false
    }

    /// the closest point of the surface to `p`: (triangle, barycentric weights of its corners, squared distance);
    /// None without triangles.  Ties go to the lower triangle.
    pub fn closest(&self, p: Vec3) -> Option<(u32, [f64; 3], f64)> {
        self.closest_of(p, f64::INFINITY, |_| true)
    }

    /// (Munster) whether some triangle is no farther from `p` than the root of `within`: done at the first one found
    pub fn any_near(&self, p: Vec3, within: f64) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        let mut stack: Vec<u32> = Vec::with_capacity(64);
        stack.push(0);
        while let Some(i) = stack.pop() {
            let n = self.nodes[i as usize];
            if box_dist2(p, n.lo, n.hi) > within {
                continue;
            }
            if n.count > 0 {
                if self.order[n.first as usize..(n.first + n.count) as usize].iter().any(|&t| closest_on_triangle(p, &self.tris[t as usize]).1 <= within) {
                    return true;
                }
            } else {
                stack.push(n.right);
                stack.push(n.first);
            }
        }
        false
    }

    /// (Munster) the same among the triangles `keep` says yes to, no farther than the root of `within`
    pub fn closest_of(&self, p: Vec3, within: f64, keep: impl Fn(u32) -> bool) -> Option<(u32, [f64; 3], f64)> {
        if self.nodes.is_empty() {
            return None;
        }
        let mut best: Option<(u32, [f64; 3], f64)> = None;
        let mut stack: Vec<u32> = Vec::with_capacity(64);
        stack.push(0);
        while let Some(i) = stack.pop() {
            let n = self.nodes[i as usize];
            let dbox = box_dist2(p, n.lo, n.hi);
            if dbox > best.map_or(within, |b| b.2) {
                continue;
            }
            if n.count > 0 {
                for &t in &self.order[n.first as usize..(n.first + n.count) as usize] {
                    if !keep(t) {
                        continue;
                    }
                    let (bary, d2) = closest_on_triangle(p, &self.tris[t as usize]);
                    let better = match best {
                        None => d2 <= within,
                        Some(b) => d2 < b.2 || (d2 == b.2 && t < b.0),
                    };
                    if better {
                        best = Some((t, bary, d2));
                    }
                }
            } else {
                // the nearer child last (popped first)
                let (l, r) = (self.nodes[n.first as usize], self.nodes[n.right as usize]);
                if box_dist2(p, l.lo, l.hi) <= box_dist2(p, r.lo, r.hi) {
                    stack.push(n.right);
                    stack.push(n.first);
                } else {
                    stack.push(n.first);
                    stack.push(n.right);
                }
            }
        }
        best
    }
}

/// whether the segment a + s d (0 <= s <= 1) meets the box
fn segment_box(a: Vec3, d: Vec3, lo: Vec3, hi: Vec3) -> bool {
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for k in 0..3 {
        let (ak, dk, l, h) = (a[k], d[k], lo[k], hi[k]);
        if dk == 0.0 {
            if ak < l || ak > h {
                return false;
            }
        } else {
            let (mut u, mut v) = ((l - ak) / dk, (h - ak) / dk);
            if u > v {
                core::mem::swap(&mut u, &mut v);
            }
            t0 = t0.max(u);
            t1 = t1.min(v);
            if t0 > t1 {
                return false;
            }
        }
    }
    true
}

/// Möller and Trumbore: the parameter s where a + s d meets the triangle (both sides), None when it misses or
/// runs parallel
fn segment_triangle(a: Vec3, d: Vec3, t: &[Vec3; 3]) -> Option<f64> {
    let (e1, e2) = (t[1] - t[0], t[2] - t[0]);
    let p = d.cross(e2);
    let det = e1.dot(p);
    let scale = e1.length_sq().max(e2.length_sq()) * d.length();
    if !(crate::math::abs(det) > 1e-14 * scale) {
        return None;
    }
    let inv = 1.0 / det;
    let s = a - t[0];
    let u = s.dot(p) * inv;
    // the triangle a hair larger: a segment through a shared edge or corner is stopped by every triangle there,
    // whichever way the rounding of each goes (it cannot slip through the seam, and mirror images agree)
    if !(u >= -EDGE && u <= 1.0 + EDGE) {
        return None;
    }
    let q = s.cross(e1);
    let v = d.dot(q) * inv;
    if !(v >= -EDGE && u + v <= 1.0 + EDGE) {
        return None;
    }
    Some(e2.dot(q) * inv)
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

/// the closest point of a triangle to p (Ericson, Real-Time Collision Detection 5.1.5) as barycentric weights,
/// and its squared distance
pub(crate) fn closest_on_triangle(p: Vec3, t: &[Vec3; 3]) -> ([f64; 3], f64) {
    let (a, b, c) = (t[0], t[1], t[2]);
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    let at = |w: [f64; 3]| -> ([f64; 3], f64) {
        let q = a * w[0] + b * w[1] + c * w[2];
        (w, (p - q).length_sq())
    };
    if d1 <= 0.0 && d2 <= 0.0 {
        return at([1.0, 0.0, 0.0]);
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return at([0.0, 1.0, 0.0]);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return at([1.0 - v, v, 0.0]);
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return at([0.0, 0.0, 1.0]);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return at([1.0 - w, 0.0, w]);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return at([0.0, 1.0 - w, w]);
    }
    let denom = 1.0 / (va + vb + vc);
    let (v, w) = (vb * denom, vc * denom);
    at([1.0 - v - w, v, w])
}

impl crate::Mesh {
    /// (GAME2 wave 4b, follow-up) for each point the closest point of the mesh's surface: (that point, the outward normal of
    /// its triangle (from the winding), the distance).  One hierarchy for all points; ties go to the lower triangle, so the
    /// answers are the same on every target.  Empty for a mesh without triangles
    pub fn closest_points(&self, points: &[Vec3]) -> Vec<(Vec3, Vec3, f64)> {
        let tris: Vec<[Vec3; 3]> =
            self.indices.chunks_exact(3).map(|t| [self.positions[t[0] as usize], self.positions[t[1] as usize], self.positions[t[2] as usize]]).collect();
        if tris.is_empty() {
            return Vec::new();
        }
        let normals: Vec<Vec3> = tris.iter().map(|t| (t[1] - t[0]).cross(t[2] - t[0]).try_normalize().unwrap_or(Vec3::Y)).collect();
        let bvh = Bvh::new(tris.clone());
        let mut out = Vec::with_capacity(points.len());
        for &p in points {
            if let Some((t, w, d2)) = bvh.closest(p) {
                let tr = &tris[t as usize];
                out.push((tr[0] * w[0] + tr[1] * w[1] + tr[2] * w[2], normals[t as usize], crate::math::sqrt(d2)));
            }
        }
        out
    }
}

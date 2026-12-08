// fill -- (GAME2 lettering) a plane region in triangles and as a solid: the faces that contours enclose (outer
// contours and holes, nested, overlapping, filled by a rule; region.rs decides the overlay) cut into pieces without
// holes, each piece into triangles (poly::triangulate, ear clipping), then extruded along Z into a closed solid whose
// front edge may be chamfered: the raised letters of a sign, a cut-out logo, a slab with openings.
//
//   Fill::new(contours, rule)          the region: its points, triangles, pieces and boundary
//   fill.inset(width)                  the points with the boundary moved inward by width (mitred corners)
//   fill.extrude(depth, bevel, smooth) the closed solid from z = 0 to z = depth, the front edge chamfered at 45 degrees
//
// How a region with holes becomes triangles: region::decompose gives its faces; a face that keeps a hole gets a cutter,
// a vertical line through the middle of the hole from below the whole region to above it, and the decomposition runs
// again.  The line crosses the hole and the material around it above and below, so no piece keeps that hole; one that
// still has one (contours that touch or overlap in some other way) gets another cutter at another place, at most
// MAX_CUT_ROUNDS times.  Each piece's contour then goes to poly::triangulate.  Every input point keeps its bits; the
// points where a cutter crosses an edge lie on region.rs's grid (moved by at most half a step, 10^-9 of the extent).
// Points are shared where pieces meet (the same overlay vertex has the same bits), so the triangles of neighbouring
// pieces join without a gap and the solid is closed.
//
// The solid: the back face (z = 0) and the front face (z = depth) from the triangles, a wall along every boundary edge.
// With a chamfer the boundary points of the front face move inward by `bevel` (each corner on its mitre, at most
// MITRE_LIMIT times `bevel` from the corner, as a sign maker's router would leave it), the walls end `bevel` below the
// front and a band at 45 degrees joins them to it; the front face is cut into triangles again from the moved points.
// An inset that does not fit (an edge that turns round, a piece that crosses itself: a stroke thinner than twice the
// chamfer) is an error that says so: the caller can take a smaller chamfer.  Normals smooth up to the given angle (the
// walls of a curve round, corners hard), UV by box projection in metres.
//
// Deterministic like the rest of the crate: + - * / and the correctly rounded square root (the unit normals of the
// inset), sorting with unique keys, ordered maps, no threads.

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use crate::math::{Vec3, abs, max, min, sqrt};
use crate::poly;
use crate::region::{self, Contour, FillRule, Operand};
use crate::{Error, Mesh};

/// the most rounds of cutting holes open before a region counts as one that cannot be cut into triangles
pub const MAX_CUT_ROUNDS: usize = 4;

/// a corner of the inset moves at most this many times the width (a sharp corner's mitre is shortened there)
pub const MITRE_LIMIT: f64 = 3.0;

/// A plane region in triangles: `points` (the input's points with their bits, and where cutters crossed edges),
/// `triangles` counter-clockwise over them, `pieces` (the region cut into parts without holes, each a counter-clockwise
/// contour of point indices; the triangles are theirs, piece after piece) and `boundary`, the region's edges (from,
/// to) with the region on their left, in the order of the pieces.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fill {
    pub points: Vec<[f64; 2]>,
    pub triangles: Vec<[u32; 3]>,
    pub pieces: Vec<Vec<u32>>,
    pub boundary: Vec<[u32; 2]>,
}

/// a triangle is a sliver when its height above its longest edge is below this fraction of that edge (a hundred times
/// what Mesh::check counts as without area, so what the triangulation leaves passes the check with room)
pub const SLIVER_RATIO: f64 = 1e-7;

// The corner of an inset: the offset `width` from a corner whose edges have the unit normals n1 (in) and n2 (out),
// where the two offset lines meet.  A coordinate along an axis-parallel edge's normal is set exactly (so points on one
// horizontal or vertical line stay on one line after the inset, bit for bit: the serifs of a font at one height); a
// corner sharper than the mitre limit is cut back to MITRE_LIMIT times the width along the bisector; edges in one line
// give the common normal.
fn mitre(n1: [f64; 2], n2: [f64; 2], width: f64) -> [f64; 2] {
    let det = n1[0] * n2[1] - n1[1] * n2[0];
    let dot = n1[0] * n2[0] + n1[1] * n2[1];
    if abs(det) <= 1e-12 && dot > 0.0 {
        return [n1[0] * width, n1[1] * width];
    }
    let s = [n1[0] + n2[0], n1[1] + n2[1]];
    let ls = sqrt(s[0] * s[0] + s[1] * s[1]);
    if ls <= 1e-9 {
        // turns back on itself: along the first edge's normal
        return [n1[0] * width, n1[1] * width];
    }
    // n1 . d = width and n2 . d = width
    let mut d = [width * (n2[1] - n1[1]) / det, width * (n1[0] - n2[0]) / det];
    for n in [n1, n2] {
        if n[0] == 0.0 {
            d[1] = n[1] * width;
            let o = if n[0] == n1[0] && n[1] == n1[1] { n2 } else { n1 };
            if o[0] != 0.0 {
                d[0] = (width - o[1] * d[1]) / o[0];
            }
        } else if n[1] == 0.0 {
            d[0] = n[0] * width;
            let o = if n[0] == n1[0] && n[1] == n1[1] { n2 } else { n1 };
            if o[1] != 0.0 {
                d[1] = (width - o[0] * d[0]) / o[1];
            }
        }
    }
    let ld = sqrt(d[0] * d[0] + d[1] * d[1]);
    if ld > MITRE_LIMIT * width {
        return [s[0] / ls * (MITRE_LIMIT * width), s[1] / ls * (MITRE_LIMIT * width)];
    }
    d
}

// whether the triangle a b c is a sliver (SLIVER_RATIO) or turns the wrong way
fn sliver(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> bool {
    let twice = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let l2 = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]) * (p[0] - q[0]) + (p[1] - q[1]) * (p[1] - q[1]);
    let e2 = max(l2(a, b), max(l2(b, c), l2(c, a)));
    !(twice > SLIVER_RATIO * e2)
}

// The triangles of a piece (a simple counter-clockwise polygon): ear clipping (poly::triangulate), then every sliver
// flipped with its neighbour across its longest edge where both new triangles are no slivers (three corners of a
// polygon on one line that ear clipping took as an ear: points of the contour that only rounding keeps apart).  A
// sliver that no flip removes stays (the mesh check counts it).
fn triangulate_piece(p: &[[f64; 2]]) -> Result<Vec<[u32; 3]>, Error> {
    let mut t = poly::triangulate(p)?;
    let at = |i: u32| p[i as usize];
    for _ in 0..4 {
        let mut flipped = false;
        for i in 0..t.len() {
            let [a, b, c] = t[i];
            if !sliver(at(a), at(b), at(c)) {
                continue;
            }
            // the longest edge (x, y) and the corner z opposite it
            let l2 = |u: u32, v: u32| {
                let (p, q) = (at(u), at(v));
                (p[0] - q[0]) * (p[0] - q[0]) + (p[1] - q[1]) * (p[1] - q[1])
            };
            let (x, y, z) = {
                let (ab, bc, ca) = (l2(a, b), l2(b, c), l2(c, a));
                if ab >= bc && ab >= ca { (a, b, c) } else if bc >= ca { (b, c, a) } else { (c, a, b) }
            };
            // the neighbour across (y, x) and its corner w
            let Some(j) = (0..t.len()).find(|&j| j != i && (0..3).any(|k| t[j][k] == y && t[j][(k + 1) % 3] == x)) else { continue };
            let w = t[j].iter().copied().find(|&v| v != x && v != y).unwrap_or(x);
            // x y z and y x w become z x w and w y z
            if sliver(at(z), at(x), at(w)) || sliver(at(w), at(y), at(z)) {
                continue;
            }
            t[i] = [z, x, w];
            t[j] = [w, y, z];
            flipped = true;
        }
        if !flipped {
            break;
        }
    }
    Ok(t)
}

// Where a cutter crosses an input edge, region.rs gives the crossing rounded to its grid (half a step off the edge at
// most): put it back on the edge, at the cutter's x, so a straight edge stays straight (an inset moves its points
// alike; a horizontal edge keeps its y bit for bit).  The crossings by their bits -> the point on the edge; points the
// input has are left as they are.
fn on_edges(polys: &[&Contour], contours: &[Vec<[f64; 2]>], cutters: &[Vec<[f64; 2]>]) -> BTreeMap<[u64; 2], [f64; 2]> {
    let mut out = BTreeMap::new();
    if cutters.is_empty() {
        return out;
    }
    let key = |p: [f64; 2]| [(p[0] + 0.0).to_bits(), (p[1] + 0.0).to_bits()];
    let mut input: BTreeMap<[u64; 2], ()> = BTreeMap::new();
    for c in contours {
        for &p in c {
            input.insert(key(p), ());
        }
    }
    for c in polys {
        let n = c.points.len();
        for i in 0..n {
            let p = c.points[i];
            if input.contains_key(&key(p)) {
                continue;
            }
            let (a, b) = (c.marks[(i + n - 1) % n], c.marks[i]);
            let (cut, edge) = match (a.operand, b.operand) {
                (1, 0) => (a, b),
                (0, 1) => (b, a),
                _ => continue,
            };
            let (Some(cl), Some(ec)) = (cutters.get(cut.contour as usize), contours.get(edge.contour as usize)) else { continue };
            let x = cl[0][0];
            let e = edge.edge as usize;
            if e >= ec.len() {
                continue;
            }
            let (u, v) = (ec[e], ec[(e + 1) % ec.len()]);
            if u[0] == v[0] {
                continue;
            }
            let y = if u[1] == v[1] { u[1] } else { u[1] + (v[1] - u[1]) * ((x - u[0]) / (v[0] - u[0])) };
            out.insert(key(p), [x + 0.0, y + 0.0]);
        }
    }
    out
}

// the box of every point of the contours
fn bounds(contours: &[Vec<[f64; 2]>]) -> Option<([f64; 2], [f64; 2])> {
    let mut b: Option<([f64; 2], [f64; 2])> = None;
    for c in contours {
        for p in c {
            b = Some(match b {
                None => (*p, *p),
                Some((lo, hi)) => ([min(lo[0], p[0]), min(lo[1], p[1])], [max(hi[0], p[0]), max(hi[1], p[1])]),
            });
        }
    }
    b
}

impl Fill {
    /// The region the contours enclose under `rule` (closed contours: the last point joins the first; outer
    /// contours and holes in any order and direction, overlapping, touching), cut into triangles.  An empty region
    /// gives an empty fill.  Err for a coordinate that is not finite, more edges than region.rs takes, or a region
    /// that could not be cut into pieces without holes or into triangles.
    pub fn new(contours: &[Vec<[f64; 2]>], rule: FillRule) -> Result<Fill, Error> {
        if contours.iter().any(|c| c.iter().any(|p| !p[0].is_finite() || !p[1].is_finite())) {
            return Err(Error::Profile("Fläche: eine Koordinate ist nicht endlich".into()));
        }
        let Some((lo, hi)) = bounds(contours) else { return Ok(Fill::default()) };
        // cutters run from below the region to above it
        let margin = 0.05 * max(hi[0] - lo[0], hi[1] - lo[1]) + 1e-9 * (abs(lo[1]) + abs(hi[1])) + 1e-12;
        let (y0, y1) = (lo[1] - margin, hi[1] + margin);
        // where in its box a hole is cut in each round
        const AT: [f64; MAX_CUT_ROUNDS + 1] = [0.5, 0.375, 0.625, 0.25, 0.75];
        // the x of every input point, rising: a cutter runs midway between the two around the place it is meant for, as
        // far from points as it can there (a crossing next to a corner would leave an edge too short for an inset)
        let mut xs: Vec<f64> = contours.iter().flat_map(|c| c.iter().map(|p| p[0] + 0.0)).collect();
        xs.sort_by(|a, b| a.total_cmp(b));
        xs.dedup();
        let mut cutters: Vec<Vec<[f64; 2]>> = Vec::new();
        for (round, &at) in AT.iter().enumerate() {
            let mut ops = vec![Operand::closed(contours.to_vec())];
            if !cutters.is_empty() {
                ops.push(Operand::open(cutters.clone()));
            }
            let pieces = region::decompose(&ops, rule)?;
            let holes: Vec<&Contour> = pieces.iter().flat_map(|p| p.contours.iter()).filter(|c| c.area() < 0.0).collect();
            if holes.is_empty() {
                let polys: Vec<&Contour> = pieces.iter().flat_map(|p| p.contours.iter()).collect();
                let fixed = on_edges(&polys, contours, &cutters);
                return Fill::from_contours(&polys, &fixed);
            }
            if round == MAX_CUT_ROUNDS {
                break;
            }
            for h in holes {
                let (a, b) = h.points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (min(a, p[0]), max(b, p[0])));
                let want = a + (b - a) * at;
                let k = xs.partition_point(|&x| x <= want);
                let below = if k > 0 { max(xs[k - 1], a) } else { a };
                let above = if k < xs.len() { min(xs[k], b) } else { b };
                let x = (below + above) * 0.5;
                cutters.push(vec![[x, y0], [x, y1]]);
            }
        }
        Err(Error::Profile("Fläche: ein Loch ließ sich nicht aufschneiden (Umrisse, die sich seltsam berühren?)".into()))
    }

    // the fill of contours without holes (counter-clockwise): shared points, triangles, the boundary
    fn from_contours(polys: &[&Contour], fixed: &BTreeMap<[u64; 2], [f64; 2]>) -> Result<Fill, Error> {
        let mut index: BTreeMap<[u64; 2], u32> = BTreeMap::new();
        let mut f = Fill::default();
        for c in polys {
            let mut ids = Vec::with_capacity(c.points.len());
            for p in &c.points {
                let q = [p[0] + 0.0, p[1] + 0.0];
                let q = fixed.get(&[q[0].to_bits(), q[1].to_bits()]).copied().unwrap_or(q);
                let key = [q[0].to_bits(), q[1].to_bits()];
                let id = match index.get(&key) {
                    Some(&i) => i,
                    None => {
                        let i = f.points.len() as u32;
                        f.points.push(q);
                        index.insert(key, i);
                        i
                    }
                };
                ids.push(id);
            }
            f.pieces.push(ids);
        }
        for ids in &f.pieces {
            let pts: Vec<[f64; 2]> = ids.iter().map(|&i| f.points[i as usize]).collect();
            for t in triangulate_piece(&pts)? {
                f.triangles.push([ids[t[0] as usize], ids[t[1] as usize], ids[t[2] as usize]]);
            }
        }
        // an edge of one piece only is the region's boundary; one between two pieces is inside
        let mut count: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        for ids in &f.pieces {
            for k in 0..ids.len() {
                let (a, b) = (ids[k], ids[(k + 1) % ids.len()]);
                *count.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
        for ids in &f.pieces {
            for k in 0..ids.len() {
                let (a, b) = (ids[k], ids[(k + 1) % ids.len()]);
                if count.get(&(a.min(b), a.max(b))) == Some(&1) {
                    f.boundary.push([a, b]);
                }
            }
        }
        Ok(f)
    }

    /// The points with the boundary moved inward by `width` (the region shrunk, as the front face of a chamfered
    /// solid): a point on the boundary moves along the mitre of its two boundary edges (by `width` from each, a point
    /// on a straight edge along its normal; a sharp corner at most MITRE_LIMIT times `width`), a point inside stays.
    /// Err when that does not fit: two boundary contours touch in a point, an edge turns round, or a piece crosses
    /// itself (a part of the region narrower than about twice the width).  `width` not above 0: the points as they are.
    pub fn inset(&self, width: f64) -> Result<Vec<[f64; 2]>, Error> {
        let mut out = self.points.clone();
        if !(width > 0.0) {
            return Ok(out);
        }
        let n = self.points.len();
        let none = u32::MAX;
        let (mut from, mut to) = (vec![none; n], vec![none; n]);
        for &[a, b] in &self.boundary {
            if to[a as usize] != none || from[b as usize] != none {
                return Err(Error::Profile("Fase: zwei Umrisse berühren sich in einem Punkt".into()));
            }
            to[a as usize] = b;
            from[b as usize] = a;
        }
        // the unit normal to the left of a -> b
        let left = |a: [f64; 2], b: [f64; 2]| -> [f64; 2] {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l = sqrt(dx * dx + dy * dy);
            [-dy / l, dx / l]
        };
        for v in 0..n {
            let (u, w) = (from[v], to[v]);
            if u == none && w == none {
                continue;
            }
            if u == none || w == none {
                return Err(Error::Profile("Fase: der Rand der Fläche ist nicht geschlossen".into()));
            }
            let p = self.points[v];
            let n1 = left(self.points[u as usize], p);
            let n2 = left(p, self.points[w as usize]);
            let m = mitre(n1, n2, width);
            out[v] = [p[0] + m[0], p[1] + m[1]];
        }
        for ids in &self.pieces {
            let k = ids.len();
            for i in 0..k {
                let (a, b) = (ids[i] as usize, ids[(i + 1) % k] as usize);
                let e = [self.points[b][0] - self.points[a][0], self.points[b][1] - self.points[a][1]];
                let g = [out[b][0] - out[a][0], out[b][1] - out[a][1]];
                if !(e[0] * g[0] + e[1] * g[1] > 0.0) {
                    return Err(Error::Profile("Fase: eine Kante kehrt sich um (die Fase ist breiter, als die Fläche dort erlaubt)".into()));
                }
            }
            let q: Vec<[f64; 2]> = ids.iter().map(|&i| out[i as usize]).collect();
            if !(poly::signed_area2(&q) > 0.0) {
                return Err(Error::Profile("Fase: ein Stück der Fläche verschwindet".into()));
            }
            poly::check_simple(&q, "Fase").map_err(|_| Error::Profile("Fase: die eingerückte Fläche schneidet sich (ein Strich ist schmaler als zweimal die Fase)".into()))?;
        }
        Ok(out)
    }

    /// The region as a closed solid from z = 0 (the back) to z = `depth` (the front, facing +z), its front edge
    /// chamfered at 45 degrees by `bevel` (0: square edges): normals smooth across edges flatter than `smooth_deg`
    /// (0: flat), UV by box projection in metres.  An empty fill gives an empty mesh.  Err for a depth not above 0, a
    /// chamfer not below the depth, or an inset that does not fit ([`Fill::inset`]).
    pub fn extrude(&self, depth: f64, bevel: f64, smooth_deg: f64) -> Result<Mesh, Error> {
        if !(depth > 0.0) || !depth.is_finite() {
            return Err(Error::Param("Fläche: die Tiefe muss über 0 liegen".into()));
        }
        if !(bevel >= 0.0) || !(bevel < depth) {
            return Err(Error::Param("Fläche: die Fase muss zwischen 0 und der Tiefe liegen".into()));
        }
        let n = self.points.len();
        if n == 0 {
            return Ok(Mesh::default());
        }
        let chamfer = bevel > 0.0;
        let front = self.inset(bevel)?;
        let front_tris: Vec<[u32; 3]> = if chamfer {
            let mut t = Vec::with_capacity(self.triangles.len());
            for ids in &self.pieces {
                let q: Vec<[f64; 2]> = ids.iter().map(|&i| front[i as usize]).collect();
                for tri in triangulate_piece(&q)? {
                    t.push([ids[tri[0] as usize], ids[tri[1] as usize], ids[tri[2] as usize]]);
                }
            }
            t
        } else {
            self.triangles.clone()
        };
        // the positions: the back (0 .. n), the front (n .. 2n), the top of the walls under a chamfer (boundary points)
        let mut pos: Vec<Vec3> = Vec::with_capacity(3 * n);
        for p in &self.points {
            pos.push(Vec3::new(p[0], p[1], 0.0));
        }
        for p in &front {
            pos.push(Vec3::new(p[0], p[1], depth));
        }
        let top_z = depth - bevel;
        let mut top = vec![u32::MAX; n];
        if chamfer {
            for &[a, _] in &self.boundary {
                if top[a as usize] == u32::MAX {
                    top[a as usize] = pos.len() as u32;
                    let p = self.points[a as usize];
                    pos.push(Vec3::new(p[0], p[1], top_z));
                }
            }
        }
        let nn = n as u32;
        let mut idx: Vec<u32> = Vec::with_capacity(3 * (self.triangles.len() + front_tris.len() + 4 * self.boundary.len()));
        for t in &self.triangles {
            idx.extend_from_slice(&[t[0], t[2], t[1]]);
        }
        for t in &front_tris {
            idx.extend_from_slice(&[t[0] + nn, t[1] + nn, t[2] + nn]);
        }
        for &[a, b] in &self.boundary {
            // the region lies left of a -> b: the wall faces right, outward
            let (ta, tb) = if chamfer { (top[a as usize], top[b as usize]) } else { (a + nn, b + nn) };
            idx.extend_from_slice(&[a, b, tb, a, tb, ta]);
            if chamfer {
                idx.extend_from_slice(&[ta, tb, b + nn, ta, b + nn, a + nn]);
            }
        }
        let raw = Mesh::from_triangles(pos, idx)?;
        let m = if smooth_deg <= 0.0 { raw.flat() } else { raw.smooth(smooth_deg) };
        Ok(m.uv_box(1.0))
    }
}

// parcels -- a block cut into parcels along its street fronts
//
// Each boundary loop of the block (the outer contour and the holes; the block lies on the left of each) is cut
// into elements: runs of front edges (a street's side or end), corners (a junction's fillet, or a vertex where
// the front turns towards the block by more than ParcelOptions::corner_turn), bends (where it turns away from
// the block by more, round a dead end's corners: the runs end there, each parcel square to its own edge, the
// wedge between them goes to a neighbour or stays yard) and blank stretches (the region's outline, anything
// else).  A corner gets a corner parcel with a width from the range on each street beside
// it; the rest of each run is cut into widths from the range (drawn from the seed, scaled to fill the run
// exactly; a run too short for the range goes to the corner parcels next to it, or is one parcel).
//
// The side of a parcel is a ray from its split point into the block, across the front (at a vertex the
// bisector of the two edges).  The ray ends in the middle between its front and an opposite one (a front edge
// whose direction into the block differs by more than about 110 degrees from the parcel's: where the ray is as
// far from that edge, its line or its ends, as from its own front), where it hits a blank edge or the boundary, at
// ParcelOptions::max_depth, or where it meets the other side ray of its parcel.  Between two opposite fronts
// this is the straight skeleton's middle line (also inside an acute corner, a triangle, a ring); fronts at
// about a right angle do not stop each other: their parcels overlap behind the corner parcel and the overlap
// goes to the corner parcel, then to the parcels of the longer run (the "beta strips" of Vanegas et al., 2012,
// which keep parcel sides square to the street instead of the skeleton's diagonal from the corner; the longer
// side of a block gets the deep parcels, the shorter side's parcels end at their backs).  Rather than the
// event simulation of a straight skeleton (fragile with parallel edges and simultaneous events), this needs
// only distances along rays and is local and deterministic.
//
// Each parcel is then the polygon of its front, its two rays and its back: the ends of more rays along its front
// (about every third of the smallest width; a corner parcel: the line between its two ray ends, or the point
// where they meet), so that the back follows the depth or the middle line.  These candidates
// and the block go through one decomposition: a face outside the block is dropped, a face covered by several
// candidates goes to a corner parcel, else to the one of the longer run, else to the nearer front; a face
// covered by none (land the rays did not reach) joins the parcel it shares the longest boundary with, or with a
// finite depth from ParcelOptions::min_rest on stays yard land (Parcels::rest); a thin spike left inside (under
// 0.75 m wide on average) goes to the parcel it shares the most boundary with.  A scrap of front narrower than
// half the smallest width makes no parcel of its own.  So every parcel lies in its block and no two overlap.
//
// Last, no parcel may be a spike, a needle or a strip (tidy): a parcel needs at least min(3 m, half the smallest
// width) between any two of its edges that face each other across it, convex corners of at least
// PARCEL_MIN_ANGLE (20 degrees) and at least a quarter of the smallest width squared in area.  A sharp tip or a
// narrow place is cut off along a chord across it, where the parcel reaches that width (found by rays across the
// edge, walking away from the narrow side); a parcel too small, or one that eight cuts do not mend, goes whole.
// What is cut or taken goes to the neighbour it shares the longest boundary with, if that neighbour stays without
// a defect, else to the yard land; a parcel in several parts keeps the largest.  The tip of land a junction
// leaves (MIN_LAND_TIP, 4 m) is wider than that width, so a corner parcel there stays one.  At the very end each
// parcel's fronts are taken from what it holds (its edges on the block's front edges), and a parcel left without a
// front (land-locked behind neighbours that took its stretch) goes to a neighbour or the yard land like a defect.

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use super::util::*;
use super::*;
use crate::Error;
use crate::exact::orient2d;
use crate::region::{self, FillRule, Operand};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Kind {
    Front,
    Corner,
    Blank,
    // a vertex where the front turns away from the block by more than corner_turn (around a dead end's corner):
    // the runs on either side end there, each parcel square to its own edge
    Bend,
}

fn kind_of(f: &Facing) -> Kind {
    match f {
        Facing::Side { .. } | Facing::End { .. } => Kind::Front,
        Facing::Corner { .. } => Kind::Corner,
        _ => Kind::Blank,
    }
}

// a boundary loop: points, the facing of each edge, arc lengths (n + 1), unit directions and left normals
struct Loop {
    pts: Vec<Pt>,
    fac: Vec<Facing>,
    cum: Vec<f64>,
    d: Vec<Pt>,
    n: Vec<Pt>,
}

impl Loop {
    fn new(pts: &[Pt], fac: &[Facing]) -> Loop {
        let m = pts.len();
        let mut cum = vec![0.0; m + 1];
        let mut d = Vec::with_capacity(m);
        for i in 0..m {
            let v = sub(pts[(i + 1) % m], pts[i]);
            cum[i + 1] = cum[i] + norm(v);
            d.push(unit(v).unwrap_or([1.0, 0.0]));
        }
        let n: Vec<Pt> = d.iter().map(|&x| left(x)).collect();
        Loop { pts: pts.to_vec(), fac: fac.to_vec(), cum, d, n }
    }

    fn len(&self) -> f64 {
        self.cum[self.pts.len()]
    }

    fn wrap(&self, s: f64) -> f64 {
        let l = self.len();
        let mut s = s;
        while s >= l {
            s -= l;
        }
        while s < 0.0 {
            s += l;
        }
        s
    }

    // the edge at arc length s and the parameter on it
    fn at(&self, s: f64) -> (usize, f64) {
        let m = self.pts.len();
        let s = self.wrap(s);
        let k = (self.cum[..m].partition_point(|&c| c <= s)).saturating_sub(1).min(m - 1);
        let l = self.cum[k + 1] - self.cum[k];
        (k, if l > 0.0 { max(0.0, min(1.0, (s - self.cum[k]) / l)) } else { 0.0 })
    }

    fn point(&self, s: f64) -> Pt {
        let m = self.pts.len();
        let (k, t) = self.at(s);
        if t <= 0.0 {
            self.pts[k]
        } else if t >= 1.0 {
            self.pts[(k + 1) % m]
        } else {
            clean(lerp(self.pts[k], self.pts[(k + 1) % m], t))
        }
    }

    // the vertex at s, if s is one (within rounding)
    fn vertex(&self, s: f64) -> Option<usize> {
        let s = self.wrap(s);
        let m = self.pts.len();
        let eps = 1e-9 * (1.0 + self.len());
        (0..m).find(|&i| abs(self.cum[i] - s) <= eps).or_else(|| (abs(self.len() - s) <= eps).then_some(0))
    }

    // the direction into the block at s: the edge's left normal; at a vertex the bisector of the two edges,
    // or the front edge's normal where a front meets a blank stretch; `side` 1 / 2: the normal of the edge before
    // / after the vertex (at a bend)
    fn normal(&self, s: f64, side: u8) -> Pt {
        let m = self.pts.len();
        match self.vertex(s) {
            None => self.n[self.at(s).0],
            Some(v) if side == 1 => self.n[(v + m - 1) % m],
            Some(v) if side == 2 => self.n[v],
            Some(v) => {
                let (ei, eo) = ((v + m - 1) % m, v);
                let (fi, fo) = (kind_of(&self.fac[ei]) != Kind::Blank, kind_of(&self.fac[eo]) != Kind::Blank);
                if fi && !fo {
                    self.n[ei]
                } else if fo && !fi {
                    self.n[eo]
                } else {
                    unit(add(self.n[ei], self.n[eo])).unwrap_or(self.n[eo])
                }
            }
        }
    }

    // the direction into the block at s inside an edge, turning evenly from one vertex to the next: at a vertex
    // where a front bends gently (less than 30 degrees) the bisector, else the edge's own normal (a polygon drawn
    // for a curve gives rays across the curve, not fans that cross after a few metres)
    fn smooth_normal(&self, s: f64) -> Pt {
        let m = self.pts.len();
        let (k, t) = self.at(s);
        let at_vertex = |i: usize| -> Pt {
            let (a, b) = ((i + m - 1) % m, i % m);
            let (ka, kb) = (kind_of(&self.fac[a]), kind_of(&self.fac[b]));
            let turn = atan2(cross(self.d[a], self.d[b]), dot(self.d[a], self.d[b]));
            if ka == Kind::Blank || ka != kb || abs(turn) > core::f64::consts::PI / 6.0 {
                return self.n[k];
            }
            unit(add(self.n[a], self.n[b])).unwrap_or(self.n[k])
        };
        let (n0, n1) = (at_vertex(k), at_vertex(k + 1));
        unit(lerp(n0, n1, t)).unwrap_or(self.n[k])
    }

    // the boundary from s0 to s1 (s1 > s0, may wrap): the points and their arc lengths
    fn stretch(&self, s0: f64, s1: f64) -> (Vec<Pt>, Vec<f64>) {
        let l = self.len();
        let m = self.pts.len();
        let mut pts = vec![self.point(s0)];
        let mut at = vec![s0];
        let base = crate::math::floor(s0 / l);
        let mut w = base;
        while w * l < s1 {
            for i in 0..m {
                let v = self.cum[i] + w * l;
                if v > s0 && v < s1 {
                    pts.push(self.pts[i]);
                    at.push(v);
                }
            }
            w += 1.0;
        }
        pts.push(self.point(s1));
        at.push(s1);
        (pts, at)
    }
}

// an element of a loop, [s0, s1] in unwrapped arc length
#[derive(Copy, Clone, Debug)]
struct Elem {
    kind: Kind,
    s0: f64,
    s1: f64,
}

// the elements of a loop, in order from an element boundary; one cyclic Front element when the whole loop is a
// front without corners
fn elements(lp: &Loop, corner_turn: f64) -> (Vec<Elem>, bool) {
    let m = lp.pts.len();
    let kinds: Vec<Kind> = lp.fac.iter().map(kind_of).collect();
    // a vertex where the front turns towards the block by more than corner_turn (a corner), or away from it (a
    // bend)
    let turn_at = |i: usize| -> Option<f64> {
        let (a, b) = ((i + m - 1) % m, i);
        if kinds[a] == Kind::Blank || kinds[b] == Kind::Blank || (kinds[a] == Kind::Corner && kinds[b] == Kind::Corner) {
            return None;
        }
        Some(atan2(cross(lp.d[a], lp.d[b]), dot(lp.d[a], lp.d[b])) * (180.0 / core::f64::consts::PI))
    };
    let sharp: Vec<bool> = (0..m).map(|i| kinds[i] == Kind::Front && kinds[(i + m - 1) % m] == Kind::Front && turn_at(i).is_some_and(|t| t > corner_turn)).collect();
    let bend: Vec<bool> = (0..m).map(|i| turn_at(i).is_some_and(|t| t < -corner_turn)).collect();
    let boundary = |i: usize| kinds[i] != kinds[(i + m - 1) % m] || sharp[i] || bend[i];
    let Some(i0) = (0..m).find(|&i| boundary(i)) else {
        let kind = if kinds[0] == Kind::Blank { Kind::Blank } else { Kind::Front };
        return (vec![Elem { kind, s0: 0.0, s1: lp.len() }], true);
    };
    let l = lp.len();
    let mut out: Vec<Elem> = Vec::new();
    for step in 0..m {
        let i = (i0 + step) % m;
        let s = lp.cum[i] + if i < i0 { l } else { 0.0 };
        let e = s + (lp.cum[i + 1] - lp.cum[i]);
        if sharp[i] {
            out.push(Elem { kind: Kind::Corner, s0: s, s1: s });
        } else if bend[i] {
            out.push(Elem { kind: Kind::Bend, s0: s, s1: s });
        }
        match out.last_mut() {
            Some(last) if last.kind == kinds[i] && last.s1 == s => last.s1 = e,
            _ => out.push(Elem { kind: kinds[i], s0: s, s1: e }),
        }
    }
    // neighbouring corners are one
    let mut merged: Vec<Elem> = Vec::with_capacity(out.len());
    for e in out {
        match merged.last_mut() {
            Some(last) if last.kind == Kind::Corner && e.kind == Kind::Corner => last.s1 = e.s1,
            _ => merged.push(e),
        }
    }
    (merged, false)
}

// widths from [lo, hi] filling `len` exactly (drawn from rng, scaled, clamped and scaled again); one width
// when no count fits the range
fn partition(len: f64, lo: f64, hi: f64, rng: &mut Rng) -> Vec<f64> {
    if !(len > 1e-9) {
        return Vec::new();
    }
    if len < lo {
        return vec![len];
    }
    let n_lo = crate::math::floor(len / hi - 1e-12) as i64 + 1;
    let n_hi = crate::math::floor(len / lo + 1e-12) as i64;
    let mean = (lo + hi) * 0.5;
    let n = if n_lo > n_hi {
        max(1.0, crate::math::floor(len / mean + 0.5)) as i64
    } else {
        (crate::math::floor(len / mean + 0.5) as i64).clamp(n_lo, n_hi)
    }
    .max(1) as usize;
    let mut w: Vec<f64> = (0..n).map(|_| rng.range(lo, hi)).collect();
    if n_lo > n_hi {
        return vec![len / n as f64; n];
    }
    let mut fixed = vec![false; n];
    for _ in 0..64 {
        let sum_fixed: f64 = (0..n).filter(|&i| fixed[i]).map(|i| w[i]).sum();
        let sum_free: f64 = (0..n).filter(|&i| !fixed[i]).map(|i| w[i]).sum();
        if sum_free <= 0.0 {
            break;
        }
        let f = (len - sum_fixed) / sum_free;
        let mut changed = false;
        for i in 0..n {
            if fixed[i] {
                continue;
            }
            w[i] *= f;
            if w[i] > hi {
                w[i] = hi;
                fixed[i] = true;
                changed = true;
            } else if w[i] < lo {
                w[i] = lo;
                fixed[i] = true;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    w
}

// a parcel before the cleanup: its loop, its stretch of boundary, the arc lengths its two rays are keyed by (the
// same bits as its neighbours'), whether it takes a corner
struct Cand {
    lp: usize,
    s0: f64,
    s1: f64,
    k0: f64,
    k1: f64,
    corner: bool,
    // the widths along the streets: one for a plain parcel, the shares on the two sides for a corner (0: none)
    widths: [f64; 2],
    // the length of its run of front (who wins where candidates overlap)
    run: f64,
}

// where the ray p + t n meets segment a-b (t > 0)
fn ray_hit(p: Pt, n: Pt, a: Pt, b: Pt) -> Option<f64> {
    let e = sub(b, a);
    let den = cross(n, e);
    if abs(den) < 1e-15 {
        return None;
    }
    let ap = sub(a, p);
    let t = cross(ap, e) / den;
    let u = cross(ap, n) / den;
    ((-1e-12..=1.0 + 1e-12).contains(&u) && t > 0.0).then_some(t)
}

// fronts whose directions into the block differ by more than about 110 degrees face each other: between them
// lies a middle line
const OPPOSE: f64 = -0.35;

// the length of the ray p + t nrm from arc length s of loop li (see the module comment): the fronts opposite to
// direction `facing` count (the parcel's, the same for all rays of its back)
fn ray_len(loops: &[Loop], li: usize, s: f64, p: Pt, nrm: Pt, depth: f64, facing: Pt) -> f64 {
    let own = &loops[li];
    let m = own.pts.len();
    let (k, _) = own.at(s);
    let v = own.vertex(s);
    let mut t = depth;
    for (lj, lp) in loops.iter().enumerate() {
        let mj = lp.pts.len();
        for j in 0..mj {
            if lj == li && (j == k || v.is_some_and(|v| j == v || j == (v + m - 1) % m)) {
                continue;
            }
            let (a, b) = (lp.pts[j], lp.pts[(j + 1) % mj]);
            if let Some(th) = ray_hit(p, nrm, a, b) {
                if th > 1e-9 {
                    t = min(t, th);
                }
            }
            let f = lp.fac[j];
            if kind_of(&f) == Kind::Blank {
                continue;
            }
            let nj = lp.n[j];
            if dot(facing, nj) >= OPPOSE {
                continue;
            }
            // equidistant from the edge: from its line where the foot lies on it, else from its ends
            let dp = dot(sub(p, a), nj);
            let den = 1.0 - dot(nrm, nj);
            if dp > 0.0 && den > 1e-9 {
                let tm = dp / den;
                let x = add(p, mul(nrm, tm));
                let e = sub(b, a);
                let u = dot(sub(x, a), e) / dot(e, e);
                if (0.0..=1.0).contains(&u) {
                    t = min(t, tm);
                }
            }
            for v in [a, b] {
                let q = sub(v, p);
                let dn = dot(nrm, q);
                if dn > 1e-12 {
                    t = min(t, dot(q, q) / (2.0 * dn));
                }
            }
        }
    }
    t
}

// the length two regions share along their edges (edges on one line overlapping), exact on collinearity
fn shared_length(a: &[Vec<Pt>], b: &[Vec<Pt>]) -> f64 {
    let mut total = 0.0;
    for ca in a {
        let na = ca.len();
        for i in 0..na {
            let (p, q) = (ca[i], ca[(i + 1) % na]);
            let u = sub(q, p);
            let l2 = dot(u, u);
            if l2 <= 0.0 {
                continue;
            }
            for cb in b {
                let nb = cb.len();
                for j in 0..nb {
                    let (r, s) = (cb[j], cb[(j + 1) % nb]);
                    if max(r[0], s[0]) < min(p[0], q[0]) || min(r[0], s[0]) > max(p[0], q[0]) {
                        continue;
                    }
                    if max(r[1], s[1]) < min(p[1], q[1]) || min(r[1], s[1]) > max(p[1], q[1]) {
                        continue;
                    }
                    if orient2d(p, q, r) != 0 || orient2d(p, q, s) != 0 {
                        continue;
                    }
                    let (tr, ts) = (dot(sub(r, p), u) / l2, dot(sub(s, p), u) / l2);
                    let (lo, hi) = (max(0.0, min(tr, ts)), min(1.0, max(tr, ts)));
                    if hi > lo {
                        total += (hi - lo) * sqrt(l2);
                    }
                }
            }
        }
    }
    total
}

// the distance from p to a polyline
fn path_dist(p: Pt, path: &[Pt]) -> f64 {
    path.windows(2).fold(f64::INFINITY, |b, w| min(b, seg_dist(p, w[0], w[1]).0))
}

// outer contour (largest area) first, slits of rounding removed
fn outer_first(mut cs: Vec<Vec<Pt>>) -> Vec<Vec<Pt>> {
    for c in cs.iter_mut() {
        unspike::<()>(c, None);
    }
    cs.retain(|c| c.len() >= 3);
    if let Some(o) = (0..cs.len()).max_by(|&a, &b| ring_area(&cs[a]).total_cmp(&ring_area(&cs[b])).then(b.cmp(&a))) {
        cs.swap(0, o);
    }
    cs
}

/// Cut a block into parcels along its street fronts (the boundary edges facing a street's side, end or corner;
/// see the module comment of plan/parcels.rs for the rule).  Every parcel lies in the block, none overlaps
/// another, together with the rest they are the block.  A front width lies in the range unless a run of front
/// is too short for it (it then goes whole to one parcel, or to the corner parcels beside it); a corner parcel
/// has a width from the range on each of its two streets.  Err for a range or depth that are not numbers, or
/// beyond region's limits.
pub fn parcels(block: &Block, o: &ParcelOptions) -> Result<Parcels, Error> {
    parcels_with(block, o, true)
}

// the same, the last cleanup on request (off: the tests look at what it mends)
pub(crate) fn parcels_with(block: &Block, o: &ParcelOptions, mend: bool) -> Result<Parcels, Error> {
    if !(o.min_width > 0.0 && o.min_width <= o.max_width && o.max_width.is_finite()) {
        return Err(Error::Param("Parzellen: die Breiten müssen 0 < von <= bis sein".into()));
    }
    if !(o.max_depth > 0.0) || o.max_depth.is_nan() {
        return Err(Error::Param("Parzellen: die Tiefe muss größer als 0 sein".into()));
    }
    if !(o.corner_turn.is_finite() && o.min_rest.is_finite() && o.min_rest >= 0.0) {
        return Err(Error::Param("Parzellen: Eckwinkel und Hoffläche müssen Zahlen sein".into()));
    }
    let loops: Vec<Loop> = block
        .contours
        .iter()
        .zip(block.facing.iter())
        .filter(|(c, f)| c.len() >= 3 && c.len() == f.len())
        .map(|(c, f)| Loop::new(c, f))
        .collect();
    let bb = bbox_of(&block.contours);
    let depth = min(o.max_depth, 2.0 * (bb[2] - bb[0] + bb[3] - bb[1]) + 1.0);
    let mut rng = Rng::new(o.seed);
    let (lo, hi) = (o.min_width, o.max_width);
    // the parcels' stretches
    let mut cands: Vec<Cand> = Vec::new();
    for (li, lp) in loops.iter().enumerate() {
        if lp.len() <= 0.0 {
            continue;
        }
        let (el, cyclic) = elements(lp, o.corner_turn);
        if cyclic {
            if el[0].kind == Kind::Front {
                let w = partition(lp.len(), lo, hi, &mut rng);
                let mut s = 0.0;
                for (i, wi) in w.iter().enumerate() {
                    let e = if i + 1 == w.len() { lp.len() } else { s + wi };
                    cands.push(Cand { lp: li, s0: s, s1: e, k0: s, k1: e, corner: false, widths: [e - s, 0.0], run: lp.len() });
                    s = e;
                }
            }
            continue;
        }
        let ne = el.len();
        // the corners' shares on the runs beside them
        let mut share_prev = vec![0.0; ne];
        let mut share_next = vec![0.0; ne];
        for q in 0..ne {
            if el[q].kind != Kind::Corner {
                continue;
            }
            if el[(q + ne - 1) % ne].kind == Kind::Front {
                share_prev[q] = rng.range(lo, hi);
            }
            if el[(q + 1) % ne].kind == Kind::Front {
                share_next[q] = rng.range(lo, hi);
            }
        }
        // each run: its head and tail shares fitted, the middle cut
        let mut middles: Vec<(f64, f64)> = vec![(0.0, 0.0); ne];
        for q in 0..ne {
            if el[q].kind != Kind::Front {
                continue;
            }
            let (pq, nq) = ((q + ne - 1) % ne, (q + 1) % ne);
            let head = el[pq].kind == Kind::Corner;
            let tail = el[nq].kind == Kind::Corner;
            let len = el[q].s1 - el[q].s0;
            let mut hs = if head { share_next[pq] } else { 0.0 };
            let mut ts = if tail { share_prev[nq] } else { 0.0 };
            let mid = len - hs - ts;
            if head && tail {
                if mid < 0.0 {
                    let h = len * hs / (hs + ts);
                    ts = len - h;
                    hs = h;
                } else if mid < lo {
                    hs += mid * 0.5;
                    ts = len - hs;
                }
            } else if head && mid < lo {
                hs = len;
            } else if tail && mid < lo {
                ts = len;
            }
            if head {
                share_next[pq] = hs;
            }
            if tail {
                share_prev[nq] = ts;
            }
            middles[q] = (el[q].s0 + hs, el[q].s1 - ts);
        }
        for q in 0..ne {
            match el[q].kind {
                Kind::Front => {
                    let (a, b) = middles[q];
                    let w = partition(b - a, lo, hi, &mut rng);
                    let mut s = a;
                    for (i, wi) in w.iter().enumerate() {
                        let e = if i + 1 == w.len() { b } else { s + wi };
                        // a scrap of front narrower than half the range makes no parcel: its land joins a neighbour
                        if e - s >= 0.5 * lo {
                            cands.push(Cand { lp: li, s0: s, s1: e, k0: s, k1: e, corner: false, widths: [e - s, 0.0], run: el[q].s1 - el[q].s0 });
                        }
                        s = e;
                    }
                }
                Kind::Corner => {
                    let (pq, nq) = ((q + ne - 1) % ne, (q + 1) % ne);
                    let (fp, fn_) = (el[pq].kind == Kind::Front, el[nq].kind == Kind::Front);
                    if !fp && !fn_ {
                        continue;
                    }
                    let k0 = if fp { el[pq].s1 - share_prev[q] } else { el[q].s0 };
                    let k1 = if fn_ { el[nq].s0 + share_next[q] } else { el[q].s1 };
                    // the element after may lie before in unwrapped terms (the loop's first element)
                    let s0 = if q == 0 && fp { k0 - lp.len() } else { k0 };
                    let s1 = if q + 1 == ne && fn_ { k1 + lp.len() } else { k1 };
                    if s1 - s0 > 1e-9 {
                        let widths = [if fp { share_prev[q] } else { 0.0 }, if fn_ { share_next[q] } else { 0.0 }];
                        cands.push(Cand { lp: li, s0, s1, k0, k1, corner: true, widths, run: 0.0 });
                    }
                }
                Kind::Blank | Kind::Bend => {}
            }
        }
    }
    // the rays at the split points (at a bend one per side)
    let bends: Vec<Vec<u64>> = loops
        .iter()
        .map(|lp| {
            let m = lp.pts.len();
            let kinds: Vec<Kind> = lp.fac.iter().map(kind_of).collect();
            (0..m)
                .filter(|&i| {
                    let a = (i + m - 1) % m;
                    kinds[a] != Kind::Blank
                        && kinds[i] != Kind::Blank
                        && !(kinds[a] == Kind::Corner && kinds[i] == Kind::Corner)
                        && atan2(cross(lp.d[a], lp.d[i]), dot(lp.d[a], lp.d[i])) * (180.0 / core::f64::consts::PI) < -o.corner_turn
                })
                .map(|i| lp.cum[i].to_bits())
                .collect()
        })
        .collect();
    let ray_key = |c: &Cand, end: bool| -> (usize, u64, u8) {
        let lp = &loops[c.lp];
        let w = lp.wrap(if end { c.k1 } else { c.k0 });
        let side = match lp.vertex(w) {
            Some(v) if bends[c.lp].contains(&lp.cum[v].to_bits()) => {
                if end {
                    1
                } else {
                    2
                }
            }
            _ => 0,
        };
        (c.lp, w.to_bits(), side)
    };
    let mut rays: BTreeMap<(usize, u64, u8), (Pt, Pt, f64)> = BTreeMap::new();
    for c in &cands {
        for end in [false, true] {
            let key = ray_key(c, end);
            let lp = &loops[c.lp];
            rays.entry(key).or_insert_with(|| {
                let w = f64::from_bits(key.1);
                let p = lp.point(w);
                let n = if key.2 == 0 && lp.vertex(w).is_none() { lp.smooth_normal(w) } else { lp.normal(w, key.2) };
                (p, n, ray_len(&loops, c.lp, w, p, n, depth, n))
            });
        }
    }
    // the candidate polygons
    let mut polys: Vec<Vec<Pt>> = Vec::with_capacity(cands.len());
    let mut fronts_of: Vec<Vec<Front>> = Vec::with_capacity(cands.len());
    let mut paths: Vec<Vec<Pt>> = Vec::with_capacity(cands.len());
    for c in &cands {
        let lp = &loops[c.lp];
        let (mut pts, at) = lp.stretch(c.s0, c.s1);
        let (p0, n0, t0) = rays[&ray_key(c, false)];
        let (p1, n1, t1) = rays[&ray_key(c, true)];
        let last = pts.len() - 1;
        pts[0] = p0;
        pts[last] = p1;
        let mut poly = pts.clone();
        // the two rays meet before their ends: the back is that point
        let den = cross(n0, n1);
        let mut met = None;
        if abs(den) > 1e-12 {
            let d = sub(p1, p0);
            let u = cross(d, n1) / den;
            let v = cross(d, n0) / den;
            if u > 1e-9 && v > 1e-9 && u <= t0 && v <= t1 {
                met = Some(clean(add(p0, mul(n0, u))));
            }
        }
        match met {
            Some(x) => poly.push(x),
            None if c.corner => {
                poly.push(clean(add(p1, mul(n1, t1))));
                poly.push(clean(add(p0, mul(n0, t0))));
            }
            None => {
                // the back: more rays along the front (about every third of the smallest width), so that it follows
                // the depth or the middle line; a ray that crosses its neighbour is cut back to where they meet
                let spacing = max(1.0, min(3.0, lo / 3.0));
                let n = ((c.s1 - c.s0) / spacing) as usize;
                let facing = unit(add(n0, n1)).unwrap_or(n0);
                let mut rs: Vec<(Pt, Pt, f64)> = vec![(p0, n0, t0)];
                for i in 1..n {
                    // the direction turns evenly from one side ray to the other (an edge's own normal would make the
                    // rays on either side of a vertex cross)
                    let t = i as f64 / n as f64;
                    let w = lp.wrap(c.s0 + (c.s1 - c.s0) * t);
                    let p = lp.point(w);
                    let nr = unit(lerp(n0, n1, t)).unwrap_or(facing);
                    rs.push((p, nr, ray_len(&loops, c.lp, w, p, nr, depth, facing)));
                }
                rs.push((p1, n1, t1));
                for _ in 0..2 {
                    for i in 0..rs.len() - 1 {
                        let ((pa, na, ta), (pb, nb, tb)) = (rs[i], rs[i + 1]);
                        let den = cross(na, nb);
                        if abs(den) <= 1e-12 {
                            continue;
                        }
                        let d = sub(pb, pa);
                        let (u, v) = (cross(d, nb) / den, cross(d, na) / den);
                        if u > 1e-9 && v > 1e-9 && u < ta && v < tb {
                            rs[i].2 = u;
                            rs[i + 1].2 = v;
                        }
                    }
                }
                for &(p, nr, t) in rs.iter().rev() {
                    let q = clean(add(p, mul(nr, t)));
                    if poly.last() != Some(&q) {
                        poly.push(q);
                    }
                }
            }
        }
        // the fronts: the stretch's edges grouped by what they face
        let mut fronts: Vec<Front> = Vec::new();
        for i in 0..pts.len() - 1 {
            let (k, _) = lp.at((at[i] + at[i + 1]) * 0.5);
            let f = lp.fac[k];
            if !f.is_front() {
                continue;
            }
            let l = dist(pts[i], pts[i + 1]);
            match fronts.last_mut() {
                Some(fr) if fr.facing == f && fr.points.last() == Some(&pts[i]) => {
                    fr.points.push(pts[i + 1]);
                    fr.length += l;
                }
                _ => fronts.push(Front { facing: f, points: vec![pts[i], pts[i + 1]], length: l }),
            }
        }
        polys.push(poly);
        fronts_of.push(fronts);
        paths.push(pts);
    }
    // one decomposition of the block and the candidates
    let mut ops = vec![Operand::closed(block.contours.clone())];
    for p in &polys {
        ops.push(Operand::closed(vec![p.clone()]));
    }
    let faces = region::decompose(&ops, FillRule::NonZero)?;
    struct F {
        cs: Vec<Vec<Pt>>,
        owner: Option<usize>,
        area: f64,
        bx: [f64; 4],
        rest: bool,
    }
    let mut fs: Vec<F> = Vec::new();
    for pc in faces {
        if !pc.cover.contains(&0) {
            continue;
        }
        let cs: Vec<Vec<Pt>> = pc.contours.into_iter().map(|c| c.points).collect();
        let cov: Vec<usize> = pc.cover.iter().filter(|&&k| k > 0).map(|&k| k as usize - 1).collect();
        // where candidates overlap: a corner parcel first, then the one of the longer run, then the nearer front
        let owner = match cov.len() {
            0 => None,
            1 => Some(cov[0]),
            _ => {
                let p = interior_point(&cs);
                let key = |k: usize| {
                    let d = p.map_or(0.0, |p| path_dist(p, &paths[k]));
                    (!cands[k].corner, -cands[k].run, d, k)
                };
                cov.iter().copied().min_by(|&a, &b| key(a).partial_cmp(&key(b)).unwrap_or(core::cmp::Ordering::Equal))
            }
        };
        let a = area(&cs);
        let bx = bbox_of(&cs);
        fs.push(F { cs, owner, area: a, bx, rest: false });
    }
    // the boundary a face shares with each parcel around it
    let shared_by_owner = |fs: &[F], g: usize| -> BTreeMap<usize, f64> {
        let mut m = BTreeMap::new();
        for (f, ff) in fs.iter().enumerate() {
            let Some(ow) = ff.owner else { continue };
            if f == g || !boxes_meet(&fs[g].bx, &ff.bx, 1e-9) {
                continue;
            }
            let l = shared_length(&fs[g].cs, &ff.cs);
            if l > 1e-9 {
                *m.entry(ow).or_insert(0.0) += l;
            }
        }
        m
    };
    let longest = |m: &BTreeMap<usize, f64>, skip: Option<usize>| -> Option<(usize, f64)> {
        m.iter().filter(|(k, _)| Some(**k) != skip).fold(None, |b: Option<(usize, f64)>, (&k, &l)| match b {
            Some((_, bl)) if bl >= l => b,
            _ => Some((k, l)),
        })
    };
    // land no candidate reached: to the parcel it shares the longest boundary with, or yard land
    let finite = o.max_depth.is_finite();
    for _ in 0..=fs.len() {
        let mut progress = false;
        for g in 0..fs.len() {
            if fs[g].owner.is_some() || fs[g].rest {
                continue;
            }
            if finite && fs[g].area >= o.min_rest {
                fs[g].rest = true;
                continue;
            }
            if let Some((ow, _)) = longest(&shared_by_owner(&fs, g), None) {
                fs[g].owner = Some(ow);
                progress = true;
            }
        }
        if !progress {
            break;
        }
    }
    // thin spikes left where a candidate was cut back (thinner than 0.75 m on average, off the block's boundary)
    // go to the parcel they share the most boundary with
    for _ in 0..2 {
        for g in 0..fs.len() {
            let Some(own) = fs[g].owner else { continue };
            let perimeter: f64 = fs[g].cs.iter().map(|c| ring_length(c)).sum();
            if 2.0 * fs[g].area >= 0.75 * perimeter || shared_length(&fs[g].cs, &block.contours) > 1e-9 {
                continue;
            }
            let m = shared_by_owner(&fs, g);
            let mine = m.get(&own).copied().unwrap_or(0.0);
            if let Some((ow, l)) = longest(&m, Some(own)) {
                if l > mine {
                    fs[g].owner = Some(ow);
                }
            }
        }
    }
    let mut by_owner: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let mut rest = Vec::new();
    for (i, f) in fs.iter().enumerate() {
        match f.owner {
            Some(k) => by_owner.entry(k).or_default().push(i),
            None => rest.push(outer_first(f.cs.clone())),
        }
    }
    let mut out = Vec::with_capacity(by_owner.len());
    for (k, list) in by_owner {
        let cs: Vec<Vec<Pt>> = if list.len() == 1 {
            fs[list[0]].cs.clone()
        } else {
            let all: Vec<Vec<Pt>> = list.iter().flat_map(|&i| fs[i].cs.iter().cloned()).collect();
            region::union(&[Operand::closed(all)], FillRule::NonZero)?.into_iter().map(|c| c.points).collect()
        };
        let cs = outer_first(cs);
        let a = area(&cs);
        let eps = 1e-9 * (1.0 + hi);
        let out_of_range = cands[k].widths.iter().any(|&w| w > 0.0 && (w < lo - eps || w > hi + eps));
        out.push(Parcel { contours: cs, fronts: core::mem::take(&mut fronts_of[k]), corner: cands[k].corner, out_of_range, area: a });
    }
    if mend {
        tidy(&mut out, &mut rest, &limits(o))?;
    }
    // the fronts from what each parcel holds at the end (the candidates' fronts name stretches a neighbour may have
    // taken since); a parcel left without any (land-locked behind its neighbours) is no parcel: its land goes to a
    // neighbour or the yard land
    refront(&mut out, block);
    if mend && out.iter().any(|p| p.fronts.is_empty()) {
        let lim = limits(o);
        let mut alive = vec![true; out.len()];
        for k in 0..out.len() {
            if out[k].fronts.is_empty() {
                alive[k] = false;
                let whole = core::mem::take(&mut out[k].contours);
                give(&mut out, &alive, k, whole, &mut rest, &lim)?;
            }
        }
        out = core::mem::take(&mut out).into_iter().zip(alive).filter(|(_, a)| *a).map(|(p, _)| p).collect();
        refront(&mut out, block);
    }
    let eps = 1e-9 * (1.0 + hi);
    for p in out.iter_mut().filter(|p| !p.corner) {
        let w = p.front_length();
        if w < lo - eps || w > hi + eps {
            p.out_of_range = true;
        }
    }
    Ok(Parcels { parcels: out, rest })
}

// the fronts of each parcel from its contours: the edges that lie on a front edge of the block (a street's side, end
// or corner; within a millionth of the block's size of it, the snap rounding of region), consecutive edges on the
// same thing one front, in the direction of the block's boundary
fn refront(out: &mut [Parcel], block: &Block) {
    let bb = bbox_of(&block.contours);
    let tol = 1e-6 * (1.0 + max(bb[2] - bb[0], bb[3] - bb[1]));
    let mut segs: Vec<(Pt, Pt, Facing, [f64; 4])> = Vec::new();
    for (c, f) in block.contours.iter().zip(block.facing.iter()) {
        let n = c.len();
        if n < 2 || f.len() != n {
            continue;
        }
        for i in 0..n {
            if !f[i].is_front() {
                continue;
            }
            let (a, b) = (c[i], c[(i + 1) % n]);
            segs.push((a, b, f[i], [min(a[0], b[0]), min(a[1], b[1]), max(a[0], b[0]), max(a[1], b[1])]));
        }
    }
    // the facing of the block edge an edge lies on: its middle on the edge, its ends on the edge's line
    let on = |a: Pt, b: Pt| -> Option<Facing> {
        if dist(a, b) <= tol {
            return None;
        }
        let m = lerp(a, b, 0.5);
        let mb = [m[0], m[1], m[0], m[1]];
        segs.iter()
            .find(|s| {
                let l = dist(s.0, s.1);
                boxes_meet(&s.3, &mb, tol)
                    && l > 0.0
                    && seg_dist(m, s.0, s.1).0 <= tol
                    && abs(cross(sub(a, s.0), sub(s.1, s.0))) <= tol * l
                    && abs(cross(sub(b, s.0), sub(s.1, s.0))) <= tol * l
            })
            .map(|s| s.2)
    };
    for p in out.iter_mut() {
        let mut fronts: Vec<Front> = Vec::new();
        for c in &p.contours {
            let n = c.len();
            if n < 2 {
                continue;
            }
            let fac: Vec<Option<Facing>> = (0..n).map(|i| on(c[i], c[(i + 1) % n])).collect();
            // start where a front begins (or anywhere when the whole contour is one)
            let start = (0..n).find(|&i| fac[i].is_some() && fac[(i + n - 1) % n] != fac[i]).unwrap_or(0);
            let first = fronts.len();
            for k in 0..n {
                let i = (start + k) % n;
                let Some(f) = fac[i] else { continue };
                let (a, b) = (c[i], c[(i + 1) % n]);
                let l = dist(a, b);
                let mine = fronts.len() > first;
                match fronts.last_mut() {
                    Some(fr) if mine && fr.facing == f && fr.points.last() == Some(&a) => {
                        fr.points.push(b);
                        fr.length += l;
                    }
                    _ => fronts.push(Front { facing: f, points: vec![a, b], length: l }),
                }
            }
        }
        p.fronts = fronts;
    }
}

// ---------------------------------------------------------------- the last cleanup: no spikes, needles, strips

/// The smallest inner angle (degrees) at a convex corner of a parcel; a sharper tip is cut off where the parcel is
/// as wide as its smallest width.
pub const PARCEL_MIN_ANGLE: f64 = 20.0;

// what a parcel must have: its width between facing edges, its convex angles (radians), its area
#[derive(Copy, Clone, Debug)]
pub(crate) struct Limits {
    pub(crate) width: f64,
    pub(crate) angle: f64,
    pub(crate) area: f64,
}

// the limits of a parcel for these options: at least min(3 m, half the smallest width) wide between facing edges
// (narrower than MIN_LAND_TIP, so that the tip of land a junction leaves stays a parcel), convex corners of at least
// PARCEL_MIN_ANGLE, at least a quarter of the smallest width squared in area
pub(crate) fn limits(o: &ParcelOptions) -> Limits {
    Limits { width: min(3.0, 0.5 * o.min_width), angle: PARCEL_MIN_ANGLE * core::f64::consts::PI / 180.0, area: 0.25 * o.min_width * o.min_width }
}

// what is wrong with a parcel: too small as a whole, or a narrow place to cut across (a tip sharper than the
// angle, two facing edges nearer than the width)
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Defect {
    Small,
    // chords to try, the best first
    Cut(Vec<(Pt, Pt)>),
}

// the nearest boundary point of contours hit by the ray x + t n (t > 0), edge (ci, i) left out: distance, point
fn hit_across(cs: &[Vec<Pt>], x: Pt, n: Pt, skip: (usize, usize)) -> Option<(f64, Pt)> {
    let mut best: Option<(f64, Pt)> = None;
    for (ci, c) in cs.iter().enumerate() {
        let m = c.len();
        for i in 0..m {
            if (ci, i) == skip {
                continue;
            }
            let (a, b) = (c[i], c[(i + 1) % m]);
            if let Some(t) = ray_hit(x, n, a, b) {
                if t > 1e-9 && best.is_none_or(|bb| t < bb.0) {
                    best = Some((t, clean(add(x, mul(n, t)))));
                }
            }
        }
    }
    best
}

// a chord across where the region is `width` wide: along edge (ci, i) from parameter t0 away from the narrow side,
// rays across the edge until they reach that width (at the edge's end: there)
fn walk_chord(cs: &[Vec<Pt>], ci: usize, i: usize, t0: f64, lim: &Limits) -> Option<(Pt, Pt)> {
    let c = &cs[ci];
    let (a0, a1) = (c[i], c[(i + 1) % c.len()]);
    let la = dist(a0, a1);
    let na = left(unit(sub(a1, a0))?);
    let at = |t: f64| hit_across(cs, lerp(a0, a1, t), na, (ci, i)).map(|h| (lerp(a0, a1, t), h.1, h.0));
    let step = min(0.5, max(lim.width / 8.0, 1e-3)) / la;
    // the side where it widens
    let w = |t: f64| at(max(0.0, min(1.0, t))).map_or(0.0, |x| x.2);
    let dir = if w(t0 + step) >= w(t0 - step) { 1.0 } else { -1.0 };
    let mut t = t0;
    let mut last = None;
    for _ in 0..4096 {
        if let Some((x, h, d)) = at(t) {
            last = Some((clean(x), h));
            if d >= lim.width {
                return last;
            }
        }
        let nt = t + dir * step;
        if !(0.0..=1.0).contains(&nt) {
            break;
        }
        t = nt;
    }
    last
}

// the worst defect of a region (outer contour counter-clockwise, holes clockwise), None when it has none
pub(crate) fn defect(cs: &[Vec<Pt>], lim: &Limits) -> Option<Defect> {
    if area(cs) < lim.area {
        return Some(Defect::Small);
    }
    // a sharp convex tip: cut across where it is `width` wide (the angle against the points at least a
    // centimetre away, so that the steps of rounding do not count)
    const NEAR: f64 = 0.01;
    let mut tip: Option<(f64, Pt, Pt, usize, usize)> = None;
    for (ci, c) in cs.iter().enumerate().filter(|(_, c)| ring_area(c) > 0.0) {
        let n = c.len();
        for i in 0..n {
            let v = c[i];
            let Some(pv) = (1..n).map(|d| c[(i + n - d) % n]).find(|&q| dist(q, v) >= NEAR) else { continue };
            let Some(nx) = (1..n).map(|d| c[(i + d) % n]).find(|&q| dist(q, v) >= NEAR) else { continue };
            let (e1, e2) = (sub(pv, v), sub(nx, v));
            let (l1, l2) = (norm(e1), norm(e2));
            if l1 < 1e-9 || l2 < 1e-9 || cross(sub(v, pv), sub(nx, v)) <= 0.0 {
                continue;
            }
            let ang = atan2(abs(cross(e1, e2)), dot(e1, e2));
            if ang < lim.angle && tip.is_none_or(|t| ang < t.0) {
                let u = 0.5 * lim.width / sin(max(ang, 1e-6) * 0.5);
                let p = clean(add(v, mul(e1, min(u, l1) / l1)));
                let q = clean(add(v, mul(e2, min(u, l2) / l2)));
                tip = Some((ang, p, q, ci, i));
            }
        }
    }
    if let Some((_, p, q, ci, i)) = tip {
        let n = cs[ci].len();
        let mut chords = vec![(p, q)];
        // walking from the tip along each of its two edges
        chords.extend(walk_chord(cs, ci, i, 0.0, lim));
        chords.extend(walk_chord(cs, ci, (i + n - 1) % n, 1.0, lim));
        chords.retain(|c| dist(c.0, c.1) > 1e-6);
        return Some(Defect::Cut(chords));
    }
    // two edges facing each other across the inside nearer than `width` (not neighbours)
    let mut edges: Vec<(usize, usize, Pt, Pt)> = Vec::new();
    for (ci, c) in cs.iter().enumerate() {
        let n = c.len();
        for i in 0..n {
            edges.push((ci, i, c[i], c[(i + 1) % n]));
        }
    }
    let mut pinch: Option<(f64, Vec<(Pt, Pt)>)> = None;
    for x in 0..edges.len() {
        let (ci, i, a0, a1) = edges[x];
        if dist(a0, a1) < NEAR {
            continue;
        }
        let Some(da) = unit(sub(a1, a0)) else { continue };
        let na = left(da);
        for &(cj, j, b0, b1) in &edges[x + 1..] {
            if ci == cj {
                let n = cs[ci].len();
                if (i + 1) % n == j || (j + 1) % n == i {
                    continue;
                }
            }
            if dist(b0, b1) < NEAR {
                continue;
            }
            let Some(db) = unit(sub(b1, b0)) else { continue };
            let nb = left(db);
            if dot(na, nb) >= -0.5 {
                continue;
            }
            // the nearest points of the two edges
            let mut best = (f64::INFINITY, a0, b0);
            for (p, a, b) in [(a0, b0, b1), (a1, b0, b1)] {
                let (d, t) = seg_dist(p, a, b);
                if d < best.0 {
                    best = (d, p, lerp(a, b, t));
                }
            }
            for (p, a, b) in [(b0, a0, a1), (b1, a0, a1)] {
                let (d, t) = seg_dist(p, a, b);
                if d < best.0 {
                    best = (d, lerp(a, b, t), p);
                }
            }
            let (d, p, q) = best;
            if d >= lim.width || d <= 0.0 || dot(sub(q, p), na) <= 0.0 || dot(sub(p, q), nb) <= 0.0 {
                continue;
            }
            if pinch.as_ref().is_none_or(|b| d < b.0) {
                // the chords: where the two edges are `width` apart (only the narrow tail goes), then the two ends
                // of the stretch where they face each other, then the nearest points
                let la = dist(a0, a1);
                let along = |x: Pt| dot(sub(x, a0), da) / la;
                let (u0, u1) = (along(b0), along(b1));
                let (t0, t1) = (max(0.0, min(u0, u1)), min(1.0, max(u0, u1)));
                let mut chords = Vec::new();
                // walking along either edge away from the narrow place
                let tp = max(0.0, min(1.0, dot(sub(p, a0), da) / la));
                chords.extend(walk_chord(cs, ci, i, tp, lim));
                let lb = dist(b0, b1);
                let tq = max(0.0, min(1.0, dot(sub(q, b0), db) / lb));
                chords.extend(walk_chord(cs, cj, j, tq, lim));
                if t1 > t0 {
                    let foot = |t: f64| -> (Pt, Pt, f64) {
                        let pa = lerp(a0, a1, t);
                        let (dd, tt) = seg_dist(pa, b0, b1);
                        (pa, lerp(b0, b1, tt), dd)
                    };
                    let (pa0, qa0, d0) = foot(t0);
                    let (pa1, qa1, d1) = foot(t1);
                    if (d0 < lim.width) != (d1 < lim.width) && abs(d1 - d0) > 1e-12 {
                        let t = t0 + (t1 - t0) * (lim.width - d0) / (d1 - d0);
                        let (pw, qw, _) = foot(max(t0, min(t1, t)));
                        chords.push((clean(pw), clean(qw)));
                    }
                    chords.push((clean(pa0), clean(qa0)));
                    chords.push((clean(pa1), clean(qa1)));
                }
                chords.push((clean(p), clean(q)));
                chords.retain(|c| dist(c.0, c.1) > 1e-6);
                if !chords.is_empty() {
                    pinch = Some((d, chords));
                }
            }
        }
    }
    pinch.map(|(_, c)| Defect::Cut(c))
}

// the parts of a region: each outer contour with the holes inside it
fn components(cs: &[Vec<Pt>]) -> Vec<Vec<Vec<Pt>>> {
    let outers: Vec<usize> = (0..cs.len()).filter(|&i| ring_area(&cs[i]) > 0.0).collect();
    if outers.len() <= 1 {
        return vec![cs.to_vec()];
    }
    let mut parts: Vec<Vec<Vec<Pt>>> = outers.iter().map(|&i| vec![cs[i].clone()]).collect();
    for (i, c) in cs.iter().enumerate() {
        if ring_area(c) > 0.0 || c.is_empty() {
            continue;
        }
        // the smallest outer contour that holds the hole's first point
        let mut best: Option<(f64, usize)> = None;
        for (x, &o) in outers.iter().enumerate() {
            if locate(core::slice::from_ref(&cs[o]), c[0]) != Location::Outside {
                let a = ring_area(&cs[o]);
                if best.is_none_or(|b| a < b.0) {
                    best = Some((a, x));
                }
            }
        }
        parts[best.map_or(0, |b| b.1)].push(cs[i].clone());
    }
    parts
}

// the region cut along p-q (a little past both ends): its pieces, each an outer contour and holes
fn cut(cs: &[Vec<Pt>], p: Pt, q: Pt) -> Result<Vec<Vec<Vec<Pt>>>, Error> {
    let Some(d) = unit(sub(q, p)) else { return Ok(Vec::new()) };
    let e = 1e-5 * (1.0 + dist(p, q));
    let line = vec![sub(p, mul(d, e)), add(q, mul(d, e))];
    let ops = [Operand::closed(cs.to_vec()), Operand::open(vec![line])];
    Ok(region::decompose(&ops, FillRule::NonZero)?
        .into_iter()
        .filter(|pc| pc.cover == [0])
        .map(|pc| outer_first(pc.contours.into_iter().map(|c| c.points).collect()))
        .collect())
}

// give a piece of land to the parcel it shares the longest boundary with, if that parcel stays without a defect;
// else to the next, else to the yard land (None)
fn give(out: &mut [Parcel], alive: &[bool], skip: usize, piece: Vec<Vec<Pt>>, rest: &mut Vec<Vec<Vec<Pt>>>, lim: &Limits) -> Result<Option<usize>, Error> {
    let pb = bbox_of(&piece);
    let mut cand: Vec<(f64, usize)> = (0..out.len())
        .filter(|&r| r != skip && alive[r] && boxes_meet(&pb, &bbox_of(&out[r].contours), 1e-9))
        .map(|r| (shared_length(&piece, &out[r].contours), r))
        .filter(|c| c.0 > 1e-6)
        .collect();
    cand.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    for (_, r) in cand {
        let all: Vec<Vec<Pt>> = out[r].contours.iter().chain(piece.iter()).cloned().collect();
        let merged = outer_first(region::union(&[Operand::closed(all)], FillRule::NonZero)?.into_iter().map(|c| c.points).collect());
        if defect(&merged, lim).is_none() && merged.iter().filter(|c| ring_area(c) > 0.0).count() == 1 {
            out[r].area = area(&merged);
            out[r].contours = merged;
            return Ok(Some(r));
        }
    }
    rest.push(piece);
    Ok(None)
}

// Every parcel without a defect: a sharp tip or a narrow place is cut off along a chord across it, a parcel too
// small as a whole is taken; what is cut or taken goes to the neighbour with the longest shared boundary when that
// stays without a defect, else to the yard land.  A parcel that cannot be mended in eight cuts goes to the yard
// land whole.
fn tidy(out: &mut Vec<Parcel>, rest: &mut Vec<Vec<Vec<Pt>>>, lim: &Limits) -> Result<(), Error> {
    let n = out.len();
    let mut alive = vec![true; n];
    let mut tries = vec![0u32; n];
    for _ in 0..(16 * n + 16) {
        let mut changed = false;
        for k in 0..n {
            if !alive[k] {
                continue;
            }
            // a parcel in several parts keeps the largest, the others go
            let parts = components(&out[k].contours);
            if parts.len() > 1 {
                changed = true;
                let main = (0..parts.len()).max_by(|&a, &b| area(&parts[a]).total_cmp(&area(&parts[b])).then(b.cmp(&a))).unwrap_or(0);
                let mut pieces = parts;
                let keep = pieces.swap_remove(main);
                out[k].area = area(&keep);
                out[k].contours = keep;
                for pc in pieces {
                    give(out, &alive, k, pc, rest, lim)?;
                }
            }
            let Some(d) = defect(&out[k].contours, lim) else { continue };
            changed = true;
            tries[k] += 1;
            let mut parts = Vec::new();
            if let Defect::Cut(chords) = &d {
                if tries[k] <= 8 {
                    for &(p, q) in chords {
                        parts = cut(&out[k].contours, p, q)?;
                        if parts.len() >= 2 {
                            break;
                        }
                    }
                }
            }
            if parts.len() < 2 {
                // too small, or no cut that parts it: the whole parcel goes (its fronts with it)
                alive[k] = false;
                let whole = core::mem::take(&mut out[k].contours);
                let fronts = core::mem::take(&mut out[k].fronts);
                if let Some(r) = give(out, &alive, k, whole, rest, lim)? {
                    if !fronts.is_empty() {
                        out[r].fronts.extend(fronts);
                        out[r].out_of_range = true;
                    }
                    out[r].corner |= out[k].corner;
                }
                continue;
            }
            let main = (0..parts.len()).max_by(|&a, &b| area(&parts[a]).total_cmp(&area(&parts[b])).then(b.cmp(&a))).unwrap_or(0);
            let mut pieces = parts;
            let keep = pieces.swap_remove(main);
            out[k].area = area(&keep);
            out[k].contours = keep;
            for pc in pieces {
                give(out, &alive, k, pc, rest, lim)?;
            }
        }
        if !changed {
            break;
        }
    }
    let mut kept = Vec::with_capacity(n);
    for (k, p) in core::mem::take(out).into_iter().enumerate() {
        if alive[k] {
            kept.push(p);
        }
    }
    *out = kept;
    Ok(())
}

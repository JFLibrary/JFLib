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

// outer contour (largest area) first
fn outer_first(mut cs: Vec<Vec<Pt>>) -> Vec<Vec<Pt>> {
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
                let n = lp.normal(w, key.2);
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
                    let w = lp.wrap(c.s0 + (c.s1 - c.s0) * i as f64 / n as f64);
                    let (p, nr) = (lp.point(w), lp.normal(w, 0));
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
    Ok(Parcels { parcels: out, rest })
}

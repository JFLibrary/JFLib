// area -- the street area of a network: a strip per edge (quads, round joins on the outer side of bends, round
// caps at dead ends on request), a junction polygon per node of three or more arms (mouths, fillets, sharp
// corners, chamfers, steps, round joins), and the pieces without overlaps through region's Boolean operations,
// each boundary edge with what it faces

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use super::util::*;
use super::*;
use crate::Error;
use crate::region::{self, FillRule, Operand};

// a polyline seen from one end: points, half-widths, arc lengths, unit directions and left normals per segment
pub(crate) struct Poly {
    pub(crate) p: Vec<Pt>,
    pub(crate) h: Vec<f64>,
    pub(crate) cum: Vec<f64>,
    pub(crate) d: Vec<Pt>,
    pub(crate) n: Vec<Pt>,
}

// a + (b - a) t, exactly a at t = 0 and b at t = 1
#[inline]
fn lerp_x(a: Pt, b: Pt, t: f64) -> Pt {
    if t <= 0.0 {
        a
    } else if t >= 1.0 {
        b
    } else {
        lerp(a, b, t)
    }
}

#[inline]
fn lerp1(a: f64, b: f64, t: f64) -> f64 {
    if t <= 0.0 {
        a
    } else if t >= 1.0 {
        b
    } else {
        a + (b - a) * t
    }
}

// a point beside p along normal n at distance h (the sign of h picks the side): the one expression for every
// offset point, so a strip's corners and a junction's points at a node have the same bits
#[inline]
fn off(p: Pt, n: Pt, h: f64) -> Pt {
    clean(add(p, mul(n, h)))
}

impl Poly {
    // from points (consecutive ones distinct) and full widths
    pub(crate) fn new(p: Vec<Pt>, w: &[f64]) -> Poly {
        let m = p.len();
        let mut cum = vec![0.0; m];
        let mut d = Vec::with_capacity(m.saturating_sub(1));
        let mut n = Vec::with_capacity(m.saturating_sub(1));
        for k in 0..m.saturating_sub(1) {
            let v = sub(p[k + 1], p[k]);
            let u = unit(v).unwrap_or([1.0, 0.0]);
            d.push(u);
            n.push(left(u));
            cum[k + 1] = cum[k] + norm(v);
        }
        Poly { p, h: w.iter().map(|&x| x * 0.5).collect(), cum, d, n }
    }

    pub(crate) fn len(&self) -> f64 {
        self.cum[self.cum.len() - 1]
    }

    pub(crate) fn segs(&self) -> usize {
        self.p.len() - 1
    }

    // the segment of arc length s and the parameter on it
    pub(crate) fn at(&self, s: f64) -> (usize, f64) {
        let ns = self.segs();
        let mut k = self.cum.partition_point(|&c| c <= s).saturating_sub(1);
        if k >= ns {
            k = ns - 1;
        }
        let l = self.cum[k + 1] - self.cum[k];
        let t = if l > 0.0 { (s - self.cum[k]) / l } else { 0.0 };
        (k, max(0.0, min(1.0, t)))
    }

    // the point of the centre line at arc length s
    pub(crate) fn point(&self, s: f64) -> Pt {
        let (k, t) = self.at(s);
        lerp_x(self.p[k], self.p[k + 1], t)
    }

    // the point of a side at arc length s
    pub(crate) fn side(&self, s: f64, on_left: bool) -> Pt {
        let (k, t) = self.at(s);
        let h = lerp1(self.h[k], self.h[k + 1], t);
        off(lerp_x(self.p[k], self.p[k + 1], t), self.n[k], if on_left { h } else { -h })
    }

    // the side of segment k as a segment
    pub(crate) fn side_seg(&self, k: usize, on_left: bool) -> (Pt, Pt) {
        let sg = if on_left { 1.0 } else { -1.0 };
        (off(self.p[k], self.n[k], sg * self.h[k]), off(self.p[k + 1], self.n[k], sg * self.h[k + 1]))
    }
}

// What the sides do at an interior vertex k of an edge: per side (0 right, 1 left) the points from the end of
// segment k - 1's side to the start of segment k's (in the edge's direction): on the outer side of the bend the
// round join, on the inner side the point where the two sides cross (or both ends when they do not).
fn joins(e: &Poly, tol: f64) -> Vec<[Vec<Pt>; 2]> {
    let ns = e.segs();
    let mut out = Vec::with_capacity(ns + 1);
    out.push([Vec::new(), Vec::new()]);
    for k in 1..ns {
        let (d0, d1) = (e.d[k - 1], e.d[k]);
        let turn = cross(d0, d1);
        let phi = atan2(turn, dot(d0, d1));
        let mut both: [Vec<Pt>; 2] = [Vec::new(), Vec::new()];
        for (si, b) in both.iter_mut().enumerate() {
            let on_left = si == 1;
            let sg = if on_left { 1.0 } else { -1.0 };
            let h = e.h[k];
            let a = off(e.p[k], e.n[k - 1], sg * h);
            let c = off(e.p[k], e.n[k], sg * h);
            if a == c {
                b.push(a);
                continue;
            }
            // a left turn has its outer side on the right
            let outer = (turn < 0.0) == on_left;
            if outer {
                b.push(a);
                b.extend(arc_inner(e.p[k], h, h, angle(mul(e.n[k - 1], sg)), phi, tol));
                b.push(c);
            } else {
                let (a0, _) = e.side_seg(k - 1, on_left);
                let (_, c1) = e.side_seg(k, on_left);
                let (r, s) = (sub(a, a0), sub(c1, c));
                let den = cross(r, s);
                let mut miter = None;
                if abs(den) > 1e-12 * norm(r) * norm(s) {
                    let t = cross(sub(c, a0), s) / den;
                    let u = cross(sub(c, a0), r) / den;
                    if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                        miter = Some(clean(add(a0, mul(r, t))));
                    }
                }
                match miter {
                    Some(m) => b.push(m),
                    None => {
                        b.push(a);
                        b.push(c);
                    }
                }
            }
        }
        out.push(both);
    }
    out
}

// one edge's geometry: its polyline in its direction and the joins of its interior vertices
struct EdgeGeo {
    poly: Poly,
    joins: Vec<[Vec<Pt>; 2]>,
}

// an arm of a junction: the edge, its direction at the node, the polyline from the node, the line's radius,
// how far the junction may reach along it; in a cluster of nodes the polyline begins `ext` metres behind its
// node (one segment more, `shift` 1) so that its sides reach across the cluster, and `q` is a point along it
// that sorts it about the cluster's centre
struct ArmG {
    e: usize,
    out: bool,
    line: u32,
    radius: f64,
    smax: f64,
    gdir: [i64; 2],
    poly: Poly,
    ext: f64,
    shift: usize,
    q: Pt,
}

impl ArmG {
    // the facing of the arm's left (looking away from the node) or right side, in the edge's terms
    fn facing(&self, arm_left: bool) -> Facing {
        Facing::Side { line: self.line, edge: self.e as u32, left: arm_left == self.out }
    }

    // the boundary points of a side strictly between arc lengths s0 < s1 (the joins at the vertices there), in
    // rising s, the same bits as the strip's joins
    fn side_points(&self, geo: &EdgeGeo, arm_left: bool, s0: f64, s1: f64) -> Vec<Pt> {
        let mut out = Vec::new();
        let ns = self.poly.segs();
        let ne = ns - self.shift;
        let edge_left = arm_left == self.out;
        for k in 1 + self.shift..ns {
            let s = self.poly.cum[k];
            if s <= s0 || s >= s1 {
                continue;
            }
            let ka = k - self.shift;
            let ke = if self.out { ka } else { ne - ka };
            let mut pts = geo.joins[ke][edge_left as usize].clone();
            if !self.out {
                pts.reverse();
            }
            out.extend(pts);
        }
        out
    }
}

// the corner between arm i and the next arm j counter-clockwise: tangent distances a (on i's left side) and b
// (on j's right side), the points from i's side to j's side, the radius used
struct Corner {
    a: f64,
    b: f64,
    pts: Vec<Pt>,
    reduced: Option<f64>,
    // cut across a needle of land: the mouth may reach past smax
    needle: bool,
}

// the circle of radius r tangent to arm i's left side and arm j's right side, outside both: segment pairs in
// the order of their distance from the node, the first whose tangent points lie on both
fn fillet(ai: &ArmG, aj: &ArmG, r: f64) -> Option<(f64, f64, Pt, Pt, Pt)> {
    let (ka, kb) = (ai.poly.segs().min(32), aj.poly.segs().min(32));
    for sum in 0..ka + kb - 1 {
        for k in 0..=sum {
            let l = sum - k;
            if k >= ka || l >= kb {
                continue;
            }
            let (a0, a1) = ai.poly.side_seg(k, true);
            let (b0, b1) = aj.poly.side_seg(l, false);
            let (la, lb) = (dist(a0, a1), dist(b0, b1));
            let (Some(ua), Some(ub)) = (unit(sub(a1, a0)), unit(sub(b1, b0))) else { continue };
            let na = left(ua);
            let nb = [ub[1], -ub[0]];
            let det = cross(ua, ub);
            if abs(det) < 1e-9 {
                continue;
            }
            let w = sub(add(b0, mul(nb, r)), add(a0, mul(na, r)));
            let x = cross(w, ub) / det;
            let y = -cross(ua, w) / det;
            let (ea, eb) = (1e-9 * (1.0 + la), 1e-9 * (1.0 + lb));
            if x < -ea || x > la + ea || y < -eb || y > lb + eb {
                continue;
            }
            let ta = clean(add(a0, mul(ua, x)));
            let tb = clean(add(b0, mul(ub, y)));
            let c = clean(add(ta, mul(na, r)));
            // the arc runs clockwise from ta to tb, less than half a turn
            if cross(sub(ta, c), sub(tb, c)) > 0.0 {
                continue;
            }
            let sa = ai.poly.cum[k] + (ai.poly.cum[k + 1] - ai.poly.cum[k]) * max(0.0, min(1.0, x / la));
            let sb = aj.poly.cum[l] + (aj.poly.cum[l + 1] - aj.poly.cum[l]) * max(0.0, min(1.0, y / lb));
            return Some((sa, sb, c, ta, tb));
        }
    }
    None
}

// where arm i's left side meets arm j's right side (the sharp corner): arc lengths and the point
fn sharp(ai: &ArmG, aj: &ArmG) -> Option<(f64, f64, Pt)> {
    let (ka, kb) = (ai.poly.segs().min(32), aj.poly.segs().min(32));
    for sum in 0..ka + kb - 1 {
        for k in 0..=sum {
            let l = sum - k;
            if k >= ka || l >= kb {
                continue;
            }
            let (a0, a1) = ai.poly.side_seg(k, true);
            let (b0, b1) = aj.poly.side_seg(l, false);
            let (r, s) = (sub(a1, a0), sub(b1, b0));
            let den = cross(r, s);
            if abs(den) <= 1e-12 * norm(r) * norm(s) {
                continue;
            }
            let t = cross(sub(b0, a0), s) / den;
            let u = cross(sub(b0, a0), r) / den;
            if !(-1e-9..=1.0 + 1e-9).contains(&t) || !(-1e-9..=1.0 + 1e-9).contains(&u) {
                continue;
            }
            let (t, u) = (max(0.0, min(1.0, t)), max(0.0, min(1.0, u)));
            let sa = ai.poly.cum[k] + (ai.poly.cum[k + 1] - ai.poly.cum[k]) * t;
            let sb = aj.poly.cum[l] + (aj.poly.cum[l + 1] - aj.poly.cum[l]) * u;
            return Some((sa, sb, clean(add(a0, mul(r, t)))));
        }
    }
    None
}

fn fillet_pts(c: Pt, ta: Pt, tb: Pt, r: f64, tol: f64) -> Vec<Pt> {
    let a0 = angle(sub(ta, c));
    let a1 = angle(sub(tb, c));
    // clockwise from ta to tb
    let sweep = -ccw_sweep(a1, a0);
    let mut pts = vec![ta];
    pts.extend(arc_inner(c, r, r, a0, sweep, tol));
    pts.push(tb);
    pts
}

// `cluster`: the arms leave from several nodes about `node` (their centre): convex by the reference points,
// a reflex side straight across.  Where the two street edges would meet at less than 60 degrees and no fillet of
// half MIN_LAND_TIP rounds them, the corner is cut across where the land between them is MIN_LAND_TIP wide (no
// needle of land is left; that cut may reach past smax).
fn corner(ai: &ArmG, aj: &ArmG, node: Pt, tol: f64, cluster: bool) -> Corner {
    let c = if cluster {
        let v = cross(sub(ai.q, node), sub(aj.q, node));
        (v > 0.0) as i128 - (v < 0.0) as i128
    } else {
        ai.gdir[0] as i128 * aj.gdir[1] as i128 - ai.gdir[1] as i128 * aj.gdir[0] as i128
    };
    let pi = ai.poly.side(ai.ext, true);
    let pj = aj.poly.side(aj.ext, false);
    let step = Corner { a: ai.ext, b: aj.ext, pts: vec![pi, pj], reduced: None, needle: false };
    if c < 0 && !cluster {
        // a reflex side: a round join about the node
        let (a0, a1) = (angle(sub(pi, node)), angle(sub(pj, node)));
        let mut pts = vec![pi];
        pts.extend(arc_inner(node, dist(pi, node), dist(pj, node), a0, ccw_sweep(a0, a1), tol));
        pts.push(pj);
        return Corner { a: 0.0, b: 0.0, pts, reduced: None, needle: false };
    }
    if c <= 0 {
        return step;
    }
    let r = min(ai.radius, aj.radius);
    let shrunk = (r > 0.0).then_some(0.0);
    let meet = sharp(ai, aj);
    // the cut across a needle: from where the edges meet, along both, until the land is MIN_LAND_TIP wide
    let needle = |sa: f64, sb: f64| -> Option<Corner> {
        let (ka, _) = ai.poly.at(sa);
        let (kb, _) = aj.poly.at(sb);
        let (a0, a1) = ai.poly.side_seg(ka, true);
        let (b0, b1) = aj.poly.side_seg(kb, false);
        let (da, db) = (unit(sub(a1, a0))?, unit(sub(b1, b0))?);
        let th = atan2(abs(cross(da, db)), dot(da, db));
        if th >= core::f64::consts::FRAC_PI_3 - 1e-4 {
            return None;
        }
        let u = 0.5 * MIN_LAND_TIP / sin(max(th, 1e-3) * 0.5);
        let (a, b) = (min(sa + u, ai.poly.len()), min(sb + u, aj.poly.len()));
        Some(Corner { a, b, pts: vec![ai.poly.side(a, true), aj.poly.side(b, false)], reduced: shrunk, needle: true })
    };
    let fits = |f: &(f64, f64, Pt, Pt, Pt)| f.0 <= ai.smax && f.1 <= aj.smax;
    if r > 0.0 {
        let mut got = fillet(ai, aj, r).filter(fits).map(|f| (r, f));
        if got.is_none() {
            // the largest radius that fits (bisection, a fixed number of steps)
            let (mut lo, mut hi) = (0.0, r);
            for _ in 0..30 {
                let mid = (lo + hi) * 0.5;
                match fillet(ai, aj, mid).filter(fits) {
                    Some(f) => {
                        lo = mid;
                        got = Some((mid, f));
                    }
                    None => hi = mid,
                }
            }
        }
        if let Some((rr, (sa, sb, cc, ta, tb))) = got {
            if rr > 1e-3 {
                if 2.0 * rr < MIN_LAND_TIP {
                    if let Some((ma, mb, _)) = meet {
                        if let Some(nc) = needle(ma, mb) {
                            return nc;
                        }
                    }
                }
                let reduced = (rr < r * 0.999).then_some(rr);
                return Corner { a: sa, b: sb, pts: fillet_pts(cc, ta, tb, rr, tol), reduced, needle: false };
            }
        }
    }
    if let Some((sa, sb, p)) = meet {
        if let Some(nc) = needle(sa, sb) {
            return nc;
        }
        if sa <= ai.smax && sb <= aj.smax {
            return Corner { a: sa, b: sb, pts: vec![p], reduced: shrunk, needle: false };
        }
        // a corner without room: cut across where the arms end
        let (sa, sb) = (min(sa, ai.smax), min(sb, aj.smax));
        return Corner { a: sa, b: sb, pts: vec![ai.poly.side(sa, true), aj.poly.side(sb, false)], reduced: shrunk, needle: false };
    }
    // the sides run apart (parallel or a step in width): straight across at the node
    step
}

// Where a junction meets an arm: the arc length along the edge (in the edge's direction) and the points of the
// edge's right and left side there.  The junction's polygon, the arm's part of the strip it takes and the edge's
// own piece all use these points, so they meet edge to edge.
#[derive(Copy, Clone, Debug)]
struct Clip {
    s: f64,
    right: Pt,
    left: Pt,
}

// The junction polygon of a node, or of a cluster of nodes joined by short edges (`nodes`, rising; `internal`
// marks those edges, which give no arm), the facing of each of its edges, the smallest radius used when one
// had to shrink, and its mouths: (edge, the arm starts at the edge's first node, the clip in the edge's terms).
#[allow(clippy::type_complexity)]
fn junction(net: &Network, geo: &[EdgeGeo], nodes: &[usize], internal: &[bool]) -> (Vec<Pt>, Vec<Facing>, Option<f64>, Vec<(usize, bool, Clip)>) {
    let tol = net.options.tolerance;
    let rep = nodes[0];
    let cluster = nodes.len() > 1;
    let inv = 1.0 / nodes.len() as f64;
    let centre = if cluster {
        nodes.iter().fold([0.0, 0.0], |c, &n| add(c, mul(net.nodes[n].point, inv)))
    } else {
        net.nodes[rep].point
    };
    let reach = nodes.iter().fold(0.0, |r: f64, &n| max(r, dist(centre, net.nodes[n].point)));
    let mut hmax: f64 = 0.0;
    let mut rmax: f64 = 0.0;
    let mut list: Vec<(usize, Arm)> = Vec::new();
    for &n in nodes {
        for a in &net.nodes[n].arms {
            if cluster && internal[a.edge as usize] {
                continue;
            }
            let ed = &net.edges[a.edge as usize];
            let w = if a.out { ed.widths[0] } else { ed.widths[ed.widths.len() - 1] };
            hmax = max(hmax, w * 0.5);
            rmax = max(rmax, ed.radius);
            list.push((n, *a));
        }
    }
    let mut arms: Vec<ArmG> = Vec::with_capacity(list.len());
    let mut dead: Vec<bool> = Vec::with_capacity(list.len());
    for &(n, a) in &list {
        let ed = &net.edges[a.edge as usize];
        let mut pts = ed.points.clone();
        let mut ws = ed.widths.clone();
        if !a.out {
            pts.reverse();
            ws.reverse();
        }
        let len = path_length(&pts);
        let np = net.nodes[n].point;
        let ext = if cluster { dist(centre, np) + hmax + rmax + 1.0 } else { 0.0 };
        if cluster {
            let d = unit(sub(pts[1], pts[0])).unwrap_or([1.0, 0.0]);
            pts.insert(0, clean(sub(np, mul(d, ext))));
            ws.insert(0, ws[0]);
        }
        let poly = Poly::new(pts, &ws);
        let g = &net.grid[a.edge as usize];
        let m = g.len();
        let (p, q) = if a.out { (g[0], g[1]) } else { (g[m - 1], g[m - 2]) };
        let other = if a.out { ed.to } else { ed.from };
        dead.push(net.nodes[other as usize].arms.len() == 1);
        let share = if nodes.contains(&(other as usize)) || net.nodes[other as usize].arms.len() >= 3 { 0.5 } else { 1.0 };
        let qp = poly.point(ext + min(len, reach + hmax + 1.0));
        arms.push(ArmG {
            e: a.edge as usize,
            out: a.out,
            line: ed.line,
            radius: ed.radius,
            smax: ext + min(len * share, 8.0 * hmax + 4.0 * rmax),
            gdir: [q[0] - p[0], q[1] - p[1]],
            poly,
            ext,
            shift: cluster as usize,
            q: qp,
        });
    }
    if cluster {
        // about the centre, counter-clockwise from east; `dead` follows
        let mut idx: Vec<usize> = (0..arms.len()).collect();
        idx.sort_by(|&x, &y| {
            let (ax, ay) = (angle(sub(arms[x].q, centre)), angle(sub(arms[y].q, centre)));
            ax.total_cmp(&ay).then((arms[x].e, arms[x].out).cmp(&(arms[y].e, arms[y].out)))
        });
        let mut sorted: Vec<Option<ArmG>> = arms.into_iter().map(Some).collect();
        arms = idx.iter().map(|&i| sorted[i].take().unwrap_or_else(|| unreachable!())).collect();
        dead = idx.iter().map(|&i| dead[i]).collect();
    }
    let k = arms.len();
    let corners: Vec<Corner> = (0..k).map(|i| corner(&arms[i], &arms[(i + 1) % k], centre, tol, cluster)).collect();
    // where each arm's strip leaves the other arms' strips: the farthest crossing of its sides with theirs (within
    // 8 half-widths and 4 radii); its mouth lies at least there, so that no edge's strip runs through its junction
    let reach_cap = 8.0 * hmax + 4.0 * rmax;
    let clear: Vec<f64> = (0..k)
        .map(|i| {
            let ai = &arms[i];
            let mut best: f64 = 0.0;
            for (j, aj) in arms.iter().enumerate() {
                if j == i {
                    continue;
                }
                for ka in 0..ai.poly.segs().min(32) {
                    if ai.poly.cum[ka] > ai.ext + reach_cap {
                        break;
                    }
                    for kb in 0..aj.poly.segs().min(32) {
                        if aj.poly.cum[kb] > aj.ext + reach_cap {
                            break;
                        }
                        for (li, lj) in [(true, true), (true, false), (false, true), (false, false)] {
                            let (a0, a1) = ai.poly.side_seg(ka, li);
                            let (b0, b1) = aj.poly.side_seg(kb, lj);
                            let (r, q) = (sub(a1, a0), sub(b1, b0));
                            let den = cross(r, q);
                            if abs(den) <= 1e-12 * norm(r) * norm(q) {
                                continue;
                            }
                            let t = cross(sub(b0, a0), q) / den;
                            let u = cross(sub(b0, a0), r) / den;
                            if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                                best = max(best, ai.poly.cum[ka] + (ai.poly.cum[ka + 1] - ai.poly.cum[ka]) * t);
                            }
                        }
                    }
                }
            }
            min(best, ai.ext + reach_cap)
        })
        .collect();
    let mouth: Vec<f64> = (0..k)
        .map(|i| {
            let (c0, c1) = (&corners[i], &corners[(i + k - 1) % k]);
            let lim = if c0.needle || c1.needle { arms[i].poly.len() } else { arms[i].smax };
            let mut s = max(arms[i].ext, min(lim, max(c0.a, c1.b)));
            s = max(s, min(clear[i], arms[i].poly.len()));
            // a dead end barely longer than the junction goes to it whole
            let len = arms[i].poly.len();
            if dead[i] && len - s < max(arms[i].poly.h[arms[i].poly.h.len() - 1], MIN_LAND_TIP) {
                s = len;
            }
            s
        })
        .collect();
    let rl: Vec<(Pt, Pt)> = (0..k).map(|i| (arms[i].poly.side(mouth[i], false), arms[i].poly.side(mouth[i], true))).collect();
    let mut pts: Vec<Pt> = Vec::new();
    let mut fac: Vec<Facing> = Vec::new();
    let mut push = |p: Pt, f: Facing| {
        if pts.last() == Some(&p) {
            let l = fac.len() - 1;
            fac[l] = f;
        } else {
            pts.push(p);
            fac.push(f);
        }
    };
    for i in 0..k {
        let j = (i + 1) % k;
        let (ai, aj) = (&arms[i], &arms[j]);
        push(rl[i].0, Facing::Seam(Owner::Edge(ai.e as u32)));
        push(rl[i].1, ai.facing(true));
        let mut back = ai.side_points(&geo[ai.e], true, corners[i].a, mouth[i]);
        back.reverse();
        for p in back {
            push(p, ai.facing(true));
        }
        let cp = &corners[i].pts;
        for (x, &p) in cp.iter().enumerate() {
            let f = if x + 1 == cp.len() { aj.facing(false) } else { Facing::Corner { node: rep as u32, lines: [ai.line, aj.line] } };
            push(p, f);
        }
        for p in aj.side_points(&geo[aj.e], false, corners[i].b, mouth[j]) {
            push(p, aj.facing(false));
        }
    }
    while pts.len() > 1 && pts.first() == pts.last() {
        pts.pop();
        fac.pop();
    }
    let reduced = corners.iter().filter_map(|c| c.reduced).fold(None, |m: Option<f64>, r| Some(m.map_or(r, |x| min(x, r))));
    let mouths = (0..k)
        .map(|i| {
            let a = &arms[i];
            let along = mouth[i] - a.ext;
            let clip = if a.out {
                Clip { s: along, right: rl[i].0, left: rl[i].1 }
            } else {
                Clip { s: geo[a.e].poly.len() - along, right: rl[i].1, left: rl[i].0 }
            };
            (a.e, a.out, clip)
        })
        .collect();
    (pts, fac, reduced, mouths)
}

// the wedge of a round join: [p, arc in the order of the polygon] counter-clockwise, the arc's facing
fn wedge(p: Pt, join: &[Pt], outer_left: bool, f: Facing) -> (Vec<Pt>, Vec<Facing>) {
    let mut pts = vec![p];
    if outer_left {
        // the arc runs clockwise in the edge's direction: reversed it is counter-clockwise about p
        pts.extend(join.iter().rev());
    } else {
        pts.extend(join.iter());
    }
    let mut fac = vec![Facing::Other];
    fac.extend(core::iter::repeat_n(f, pts.len() - 2));
    fac.push(Facing::Other);
    (pts, fac)
}

// the side of segment k at arc length s (s within the segment): exactly its corner at either end
fn side_k(pl: &Poly, k: usize, s: f64, on_left: bool) -> Pt {
    let l = pl.cum[k + 1] - pl.cum[k];
    let t = if l > 0.0 { (s - pl.cum[k]) / l } else { 0.0 };
    let h = lerp1(pl.h[k], pl.h[k + 1], t);
    off(lerp_x(pl.p[k], pl.p[k + 1], t), pl.n[k], if on_left { h } else { -h })
}

// The strip of edge e between two clips (None: its own end there, with the outer join of a joint or a dead end's
// round cap): quads cut across at the clips, the outer joins of the bends between.  `seam`: what the cut faces at
// the start and at the end.
fn strip_range(
    net: &Network,
    geo: &[EdgeGeo],
    e: usize,
    start: Option<Clip>,
    end: Option<Clip>,
    seam: [Facing; 2],
) -> (Vec<Vec<Pt>>, Vec<Vec<Facing>>) {
    let ed = &net.edges[e];
    let g = &geo[e];
    let pl = &g.poly;
    let ns = pl.segs();
    let line = ed.line;
    let tol = net.options.tolerance;
    let (s0, s1) = (start.map_or(0.0, |c| c.s), end.map_or(pl.len(), |c| c.s));
    let mut cs: Vec<Vec<Pt>> = Vec::new();
    let mut fs: Vec<Vec<Facing>> = Vec::new();
    if s1 - s0 <= 1e-9 {
        return (cs, fs);
    }
    let side = |left: bool| Facing::Side { line, edge: e as u32, left };
    let cap = |node: u32| -> Facing {
        let arms = &net.nodes[node as usize].arms;
        match arms.len() {
            1 => Facing::End { line, edge: e as u32 },
            2 => {
                let other = arms.iter().find(|a| a.edge as usize != e).map_or(e as u32, |a| a.edge);
                Facing::Seam(Owner::Edge(other))
            }
            _ => Facing::Seam(Owner::Node(node)),
        }
    };
    for k in 0..ns {
        let (c0, c1) = (pl.cum[k], pl.cum[k + 1]);
        if c1 <= s0 || c0 >= s1 {
            continue;
        }
        let (a, b) = (max(s0, c0), min(s1, c1));
        if b - a <= 1e-12 {
            continue;
        }
        let first = start.filter(|_| a == s0);
        let last = end.filter(|_| b == s1);
        let (r0, l0) = first.map_or((side_k(pl, k, a, false), side_k(pl, k, a, true)), |c| (c.right, c.left));
        let (r1, l1) = last.map_or((side_k(pl, k, b, false), side_k(pl, k, b, true)), |c| (c.right, c.left));
        cs.push(vec![r0, r1, l1, l0]);
        let across_end = if last.is_some() {
            seam[1]
        } else if b == pl.len() {
            cap(ed.to)
        } else {
            Facing::Other
        };
        let across_start = if first.is_some() {
            seam[0]
        } else if a == 0.0 {
            cap(ed.from)
        } else {
            Facing::Other
        };
        fs.push(vec![side(false), across_end, side(true), across_start]);
    }
    for k in 1..ns {
        if pl.cum[k] <= s0 || pl.cum[k] >= s1 {
            continue;
        }
        let turn = cross(pl.d[k - 1], pl.d[k]);
        if turn == 0.0 && dot(pl.d[k - 1], pl.d[k]) > 0.0 {
            continue;
        }
        let outer_left = turn < 0.0;
        let (w, f) = wedge(pl.p[k], &g.joins[k][outer_left as usize], outer_left, side(outer_left));
        if w.len() >= 3 {
            cs.push(w);
            fs.push(f);
        }
    }
    // the ends of its own: a joint gets the outer join with the edge beyond it, a dead end its round cap
    for (at_end, node) in [(false, ed.from), (true, ed.to)] {
        if (at_end && end.is_some()) || (!at_end && start.is_some()) {
            continue;
        }
        let nd = &net.nodes[node as usize];
        let (p, h, dir) = if at_end { (pl.p[ns], pl.h[ns], pl.d[ns - 1]) } else { (pl.p[0], pl.h[0], pl.d[0]) };
        if nd.arms.len() == 2 {
            // the other arm (for a closed line's single edge: its other end)
            let me = Arm { edge: e as u32, out: !at_end };
            let Some(o) = nd.arms.iter().find(|a| **a != me) else { continue };
            let oe = &net.edges[o.edge as usize];
            let m = oe.points.len();
            let leave = if o.out { sub(oe.points[1], oe.points[0]) } else { sub(oe.points[m - 2], oe.points[m - 1]) };
            let Some(leave) = unit(leave) else { continue };
            let (d0, d1) = if at_end { (dir, leave) } else { (mul(leave, -1.0), dir) };
            let turn = cross(d0, d1);
            if turn == 0.0 && dot(d0, d1) > 0.0 {
                continue;
            }
            let outer_left = turn < 0.0;
            let sg = if outer_left { 1.0 } else { -1.0 };
            let (n0, n1) = (left(d0), left(d1));
            let a = off(p, n0, sg * h);
            let c = off(p, n1, sg * h);
            let mut join = vec![a];
            join.extend(arc_inner(p, h, h, angle(mul(n0, sg)), atan2(turn, dot(d0, d1)), tol));
            join.push(c);
            let (w, f) = wedge(p, &join, outer_left, side(outer_left));
            if w.len() >= 3 {
                cs.push(w);
                fs.push(f);
            }
        } else if nd.arms.len() == 1 && net.options.round_ends {
            let n = left(dir);
            // a half circle beyond the end, from the right side round to the left (counter-clockwise)
            let (from, to) = if at_end { (off(p, n, -h), off(p, n, h)) } else { (off(p, n, h), off(p, n, -h)) };
            let a0 = angle(sub(from, p));
            let mut pts = vec![from];
            pts.extend(arc_inner(p, h, h, a0, core::f64::consts::PI, tol));
            pts.push(to);
            let mut fac = vec![Facing::End { line, edge: e as u32 }; pts.len() - 1];
            fac.push(Facing::Other);
            cs.push(pts);
            fs.push(fac);
        }
    }
    (cs, fs)
}

// a region result with the facing of every edge: own edges from `own`, edges on another operand its seam
fn with_facing(out: Vec<region::Contour>, own: &[Vec<Facing>], seam: &[Facing]) -> (Vec<Vec<Pt>>, Vec<Vec<Facing>>) {
    let out = drop_slivers(out);
    let mut cs = Vec::with_capacity(out.len());
    let mut fs = Vec::with_capacity(out.len());
    for c in out {
        let f: Vec<Facing> = c
            .marks
            .iter()
            .map(|m| {
                if m.operand == 0 {
                    own.get(m.contour as usize).and_then(|x| x.get(m.edge as usize)).copied().unwrap_or(Facing::Other)
                } else {
                    seam.get(m.operand as usize).copied().unwrap_or(Facing::Other)
                }
            })
            .collect();
        cs.push(c.points);
        fs.push(f);
    }
    (cs, fs)
}

impl Network {
    /// The street area: a piece per junction (a node of three or more arms, or a cluster of them) and per edge,
    /// none overlapping another; the junctions' pieces first, then the edges' in their order.  An edge's piece is
    /// its strip between the mouths of the junctions at its ends, cut straight across there; a junction's piece is
    /// its polygon with the parts of its arms' strips up to the mouths (and the strips of a cluster's short
    /// edges), less what the edges' pieces and the junctions before it take.  Err only when region's limits are
    /// exceeded.
    pub fn streets(&self) -> Result<Streets, Error> {
        let tol = self.options.tolerance;
        let geo: Vec<EdgeGeo> = self
            .edges
            .iter()
            .map(|ed| {
                let poly = Poly::new(ed.points.clone(), &ed.widths);
                let joins = joins(&poly, tol);
                EdgeGeo { poly, joins }
            })
            .collect();
        let mut issues = Vec::new();
        // nodes of three or more arms joined by an edge shorter than their widest half-widths together make one
        // junction (crossings a step apart, a staggered junction)
        let nn = self.nodes.len();
        let ne = self.edges.len();
        let big = |n: u32| self.nodes[n as usize].arms.len() >= 3;
        let half = |n: u32| -> f64 {
            self.nodes[n as usize].arms.iter().fold(0.0, |h: f64, a| {
                let ed = &self.edges[a.edge as usize];
                max(h, 0.5 * if a.out { ed.widths[0] } else { ed.widths[ed.widths.len() - 1] })
            })
        };
        // how far each junction wants to reach along each of its arms: the fillet's tangent point on straight first
        // segments, or for a needle the cut where the land is MIN_LAND_TIP wide (at most 8 half-widths and 4 radii);
        // per edge (at its first node, at its last)
        let mut want = vec![[0.0f64; 2]; ne];
        for nd in &self.nodes {
            let k = nd.arms.len();
            if k < 3 {
                continue;
            }
            let geo_of = |a: &Arm| -> (Pt, f64, f64) {
                let ed = &self.edges[a.edge as usize];
                let m = ed.points.len();
                let v = if a.out { sub(ed.points[1], ed.points[0]) } else { sub(ed.points[m - 2], ed.points[m - 1]) };
                let h = 0.5 * if a.out { ed.widths[0] } else { ed.widths[m - 1] };
                (unit(v).unwrap_or([1.0, 0.0]), h, ed.radius)
            };
            let (hm, rm) = nd.arms.iter().fold((0.0f64, 0.0f64), |(h, r), a| {
                let (_, ha, ra) = geo_of(a);
                (max(h, ha), max(r, ra))
            });
            let cap = 8.0 * hm + 4.0 * rm;
            for i in 0..k {
                let j = (i + 1) % k;
                let ((di, hi, ri), (dj, hj, rj)) = (geo_of(&nd.arms[i]), geo_of(&nd.arms[j]));
                let (sn, cs) = (cross(di, dj), dot(di, dj));
                if sn <= 1e-9 {
                    continue;
                }
                let r = min(ri, rj);
                let mut ti = ((hj + r) + (hi + r) * cs) / sn;
                let mut tj = ((hi + r) + (hj + r) * cs) / sn;
                let th = atan2(sn, cs);
                if th < core::f64::consts::FRAC_PI_3 - 1e-4 && 2.0 * r < MIN_LAND_TIP {
                    let u = 0.5 * MIN_LAND_TIP / sin(th * 0.5);
                    ti = max(ti, (hj + hi * cs) / sn + u);
                    tj = max(tj, (hi + hj * cs) / sn + u);
                }
                for (a, t) in [(nd.arms[i], ti), (nd.arms[j], tj)] {
                    let w = &mut want[a.edge as usize][(!a.out) as usize];
                    *w = max(*w, min(max(t, 0.0), cap));
                }
            }
        }
        let internal: Vec<bool> = self
            .edges
            .iter()
            .enumerate()
            .map(|(i, e)| {
                e.from != e.to && big(e.from) && big(e.to) && (e.length < half(e.from) + half(e.to) || e.length < want[i][0] + want[i][1])
            })
            .collect();
        let mut root: Vec<usize> = (0..nn).collect();
        fn top(r: &mut [usize], mut x: usize) -> usize {
            while r[x] != x {
                r[x] = r[r[x]];
                x = r[x];
            }
            x
        }
        for (e, ed) in self.edges.iter().enumerate() {
            if internal[e] {
                let (a, b) = (top(&mut root, ed.from as usize), top(&mut root, ed.to as usize));
                let (lo, hi) = if a < b { (a, b) } else { (b, a) };
                root[hi] = lo;
            }
        }
        let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for n in 0..nn {
            if self.nodes[n].arms.len() >= 3 {
                let r = top(&mut root, n);
                groups.entry(r).or_default().push(n);
            }
        }
        // the junction polygons (at the first node of each group) and their mouths on the edges
        let mut jpoly: Vec<Option<(Vec<Pt>, Vec<Facing>)>> = vec![None; nn];
        let mut group_of = vec![usize::MAX; nn];
        let mut clip_from: Vec<Option<(Clip, u32)>> = vec![None; ne];
        let mut clip_to: Vec<Option<(Clip, u32)>> = vec![None; ne];
        for (&r, members) in &groups {
            for &n in members {
                group_of[n] = r;
            }
            let (p, f, reduced, mouths) = junction(self, &geo, members, &internal);
            if let Some(rr) = reduced {
                issues.push(Issue::RadiusReduced { node: r as u32, radius: rr });
            }
            for (e, out, clip) in mouths {
                if out {
                    clip_from[e] = Some((clip, r as u32));
                } else {
                    clip_to[e] = Some((clip, r as u32));
                }
            }
            jpoly[r] = (p.len() >= 3).then_some((p, f));
        }
        // each edge's strip between the mouths (none for a cluster's short edges)
        let seam_of = |c: &Option<(Clip, u32)>| c.map_or(Facing::Other, |(_, n)| Facing::Seam(Owner::Node(n)));
        let raw: Vec<(Vec<Vec<Pt>>, Vec<Vec<Facing>>)> = (0..ne)
            .map(|e| {
                if internal[e] {
                    return (Vec::new(), Vec::new());
                }
                let (a, b) = (clip_from[e].map(|c| c.0), clip_to[e].map(|c| c.0));
                strip_range(self, &geo, e, a, b, [seam_of(&clip_from[e]), seam_of(&clip_to[e])])
            })
            .collect();
        let rbox: Vec<[f64; 4]> = raw.iter().map(|(c, _)| bbox_of(c)).collect();
        // each junction: its polygon, its arms' strips up to the mouths, its short edges' strips
        let mut jraw: Vec<Option<(Vec<Vec<Pt>>, Vec<Vec<Facing>>)>> = vec![None; nn];
        for (&r, members) in &groups {
            let mut cs: Vec<Vec<Pt>> = Vec::new();
            let mut fs: Vec<Vec<Facing>> = Vec::new();
            if let Some((p, f)) = &jpoly[r] {
                cs.push(p.clone());
                fs.push(f.clone());
            }
            for e in 0..ne {
                let ed = &self.edges[e];
                let (inf, int) = (group_of[ed.from as usize] == r, group_of[ed.to as usize] == r);
                let (mut c, mut f) = if internal[e] {
                    if !inf {
                        continue;
                    }
                    strip_range(self, &geo, e, None, None, [Facing::Other, Facing::Other])
                } else {
                    let mut c = Vec::new();
                    let mut f = Vec::new();
                    if inf {
                        if let Some((clip, _)) = clip_from[e] {
                            let (a, b) = strip_range(self, &geo, e, None, Some(clip), [Facing::Other, Facing::Seam(Owner::Edge(e as u32))]);
                            c.extend(a);
                            f.extend(b);
                        }
                    }
                    if int {
                        if let Some((clip, _)) = clip_to[e] {
                            let (a, b) = strip_range(self, &geo, e, Some(clip), None, [Facing::Seam(Owner::Edge(e as u32)), Facing::Other]);
                            c.extend(a);
                            f.extend(b);
                        }
                    }
                    (c, f)
                };
                cs.append(&mut c);
                fs.append(&mut f);
            }
            let _ = members;
            if !cs.is_empty() {
                jraw[r] = Some((cs, fs));
            }
        }
        let jbox: Vec<Option<[f64; 4]>> = jraw.iter().map(|j| j.as_ref().map(|(c, _)| bbox_of(c))).collect();
        let mut pieces: Vec<Piece> = Vec::new();
        let mut boxes = Vec::new();
        let mut of_node = vec![None; nn];
        let mut of_edge = vec![None; ne];
        let mut push = |owner: Owner, cs: Vec<Vec<Pt>>, fs: Vec<Vec<Facing>>, pieces: &mut Vec<Piece>| -> Option<u32> {
            if cs.is_empty() {
                return None;
            }
            let a = area(&cs);
            boxes.push(bbox_of(&cs));
            pieces.push(Piece { owner, contours: cs, facing: fs, area: a });
            Some(pieces.len() as u32 - 1)
        };
        for n in 0..nn {
            let Some((c, f)) = &jraw[n] else { continue };
            let b = jbox[n].unwrap_or([0.0; 4]);
            let mut ops = vec![Operand::closed(c.clone())];
            let mut seam = vec![Facing::Other];
            // the edges' pieces come first, then the junctions before this one
            for e in 0..ne {
                if !raw[e].0.is_empty() && boxes_meet(&b, &rbox[e], 0.0) {
                    ops.push(Operand::closed(raw[e].0.clone()));
                    seam.push(Facing::Seam(Owner::Edge(e as u32)));
                }
            }
            for m in 0..n {
                if let (Some((q, _)), Some(bm)) = (&jraw[m], jbox[m]) {
                    if boxes_meet(&b, &bm, 0.0) {
                        ops.push(Operand::closed(q.clone()));
                        seam.push(Facing::Seam(Owner::Node(m as u32)));
                    }
                }
            }
            let out = if ops.len() == 1 { region::union(&ops, FillRule::NonZero)? } else { region::difference(&ops, FillRule::NonZero)? };
            let (cs, fs) = with_facing(out, f, &seam);
            of_node[n] = push(Owner::Node(n as u32), cs, fs, &mut pieces);
        }
        for n in 0..nn {
            if group_of[n] != usize::MAX && group_of[n] != n {
                of_node[n] = of_node[group_of[n]];
            }
        }
        for e in 0..ne {
            let (c, f) = &raw[e];
            if c.is_empty() {
                continue;
            }
            let b = rbox[e];
            let mut ops = vec![Operand::closed(c.clone())];
            let mut seam = vec![Facing::Other];
            for g in 0..e {
                if !raw[g].0.is_empty() && boxes_meet(&b, &rbox[g], 0.0) {
                    ops.push(Operand::closed(raw[g].0.clone()));
                    seam.push(Facing::Seam(Owner::Edge(g as u32)));
                }
            }
            let out = if ops.len() == 1 { region::union(&ops, FillRule::NonZero)? } else { region::difference(&ops, FillRule::NonZero)? };
            let (cs, fs) = with_facing(out, f, &seam);
            of_edge[e] = push(Owner::Edge(e as u32), cs, fs, &mut pieces);
        }
        // a hole in a piece smaller than Options::min_area that no other piece fills is street too (a speck of land
        // between strips that no block could use)
        for i in 0..pieces.len() {
            let mut c = 0;
            while c < pieces[i].contours.len() {
                let ring = &pieces[i].contours[c];
                let a = ring_area(ring);
                let mut fill = false;
                if a < 0.0 && -a < self.options.min_area {
                    let mut rev = ring.clone();
                    rev.reverse();
                    if let Some(q) = interior_point(&[rev]) {
                        fill = (0..pieces.len()).all(|j| j == i || !in_box(&boxes[j], q) || locate(&pieces[j].contours, q) == Location::Outside);
                    }
                }
                if fill {
                    pieces[i].contours.remove(c);
                    pieces[i].facing.remove(c);
                    pieces[i].area -= a;
                } else {
                    c += 1;
                }
            }
        }
        Ok(Streets { pieces, issues, of_edge, of_node, boxes })
    }
}

impl Streets {
    /// the piece that holds `p` (inside or on its boundary; the first by index)
    pub fn locate(&self, p: Pt) -> Option<usize> {
        (0..self.pieces.len()).find(|&i| in_box(&self.boxes[i], p) && locate(&self.pieces[i].contours, p) != Location::Outside)
    }

    /// the pieces within `tol` of a region given by contours, rising
    pub fn touching(&self, contours: &[Vec<Pt>], tol: f64) -> Vec<usize> {
        let b = bbox_of(contours);
        (0..self.pieces.len())
            .filter(|&i| boxes_meet(&self.boxes[i], &b, tol) && polygon_distance(&self.pieces[i].contours, contours) <= tol)
            .collect()
    }

    /// the whole street area as one region (outer contours counter-clockwise, holes clockwise)
    pub fn outline(&self) -> Result<Vec<Vec<Pt>>, Error> {
        let all: Vec<Vec<Pt>> = self.pieces.iter().flat_map(|p| p.contours.iter().cloned()).collect();
        Ok(region::union(&[Operand::closed(all)], FillRule::NonZero)?.into_iter().map(|c| c.points).collect())
    }

    /// the street area in square metres
    pub fn area(&self) -> f64 {
        self.pieces.iter().fold(0.0, |s, p| s + p.area)
    }

    /// the piece of an edge or of a junction
    pub fn piece_of(&self, owner: Owner) -> Option<usize> {
        match owner {
            Owner::Edge(e) => self.of_edge.get(e as usize).copied().flatten(),
            Owner::Node(n) => self.of_node.get(n as usize).copied().flatten(),
        }
        .map(|i| i as usize)
    }
}

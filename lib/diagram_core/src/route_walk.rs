// route_walk -- (CN-03, CN-05) dynamic ends at shapes with connection points: as in Visio 16 they walk to one
// of the points, the end stays glued to the whole shape
//
//   on(shape, d) -> points               the points a dynamic end coming to side d may take
//   both(style, a, b, base, ..) -> Option<Routed>   the way between two whole shapes of which at least
//                                        one has points (None: as without points); `base`: that way
//   one(way, shape, other, begin, ..)    the point the end of a way from a connection point (or a free end)
//                                        walks to
//
// Visio's rules -- belegt (the measurement p6 of 2026-12-03 in a real Visio 16.0.14334,
// Documents\JFLib-point-route-visio-check: 480 random pairs without points, with points on one and on both
// shapes, 14 places in ten routing styles, six sets of points; a selection in route_points_tests.rs; two whole shapes of them: 940
// of 960 random cases the same):
// * The side an end comes to is the one it comes to without points (point to whole shape: 237 of 240;
//   two whole shapes in the organization chart and flowchart styles: 160 of 160).  Only the points on
//   that side count; without one the end stays on the outline.  Points with Type 1 (outward) do not
//   count, nor the one in the middle of the shape; a corner counts for the left, the right and the bottom
//   side, not for the top.
// * Of several points on the side the one nearest to the other end; two whole shapes facing each other
//   take the pair that lines up best.  Equal ones: the upper, the right one.
// * Right angle and network, both ends at whole shapes: a straight line through the points where they
//   line up (one shape without points on its side: where the point lies in its stretch), else an L through
//   them whose legs are at least LineToNode long (2.5 mm, two thirds of the stub: 0.1 in did, 0.094 not),
//   else a Z between the points of the facing sides.  Of two L: past a corner out of the top or bottom;
//   shapes side by side or above each other: out of the side, but out of the top or bottom where B lies
//   to the upper left; where they share little of their height (width) always out of the side (the top or
//   bottom).
// * The way is then the one between two connection points (route_points.rs).
// * ConFixedCode 6 (5, 4 with one end at a point) for a straight line and, with right angles, for an L; 0 for
//   the others; with points on one of two whole shapes only as without points.
// * Straight runs to the points where the shapes face each other, corner to corner past a corner; centre
//   to centre pays no attention to points.
// Angenommen: LineToNode is the default's two thirds of the stub (the cell itself is not read); past
// obstacles the cheapest way between the points of the sides (route.rs).

use alloc::vec::Vec;

use crate::route::{self, Opts, Port, PASS_X, PASS_Y};
use crate::route_points;
use crate::route_styles::{blocked, edge, free, overlap, pick, rect, routed, toward, unit, Kind, RouteStyle, Routed, Shape, THIN};

type P = [f64; 2];

// the shortest leg of an L, of the stub
const LEG: f64 = 2.0 / 3.0;

fn tol(b: &[f64; 4]) -> f64 {
    1e-7 * (1.0 + b.iter().fold(0.0f64, |m, v| m.max(v.abs())))
}

/// the connection points of a shape a dynamic end coming to side d (route_points' numbers) may walk to
pub(crate) fn on(s: &Shape, d: usize) -> Vec<P> {
    let t = tol(&s.bx);
    s.pts.iter().copied().filter(|p| route_points::at_side(*p, &s.bx, d, t)).collect()
}

// the one of `pts` nearest to a value across side d, equal ones the upper (right) one
fn near(pts: &[P], k: usize, v: f64, t: f64) -> Option<P> {
    pts.iter().copied().fold(None, |m: Option<P>, p| match m {
        Some(q) => {
            let (x, y) = ((p[k] - v).abs(), (q[k] - v).abs());
            if x < y - t || (x <= y + t && p[k] > q[k]) { Some(p) } else { Some(q) }
        }
        None => Some(p),
    })
}

// the pair of points of two facing sides that lines up best across them (k)
fn pair(pa: &[P], pb: &[P], k: usize, t: f64) -> Option<(P, P)> {
    let mut best: Option<(P, P)> = None;
    for &p in pa {
        for &q in pb {
            let better = best.is_none_or(|(u, v)| {
                let (x, y) = ((p[k] - q[k]).abs(), (u[k] - v[k]).abs());
                x < y - t || (x <= y + t && p[k] > u[k] + t)
            });
            if better {
                best = Some((p, q));
            }
        }
    }
    best
}

// the direction (route_points' number) of an axis direction
fn num(d: P) -> usize {
    route_points::dir_of(d)
}

/// what the two ends of a way between whole shapes are: the pieces both functions below need
struct Pair<'a> {
    a: &'a Shape,
    b: &'a Shape,
    ob: &'a [[f64; 4]],
    op: &'a [u8],
    lines: &'a [[P; 2]],
    stub: f64,
    t: f64,
}

impl Pair<'_> {
    // whether a way misses the obstacles and runs along none of the other connectors' pieces
    fn clear(&self, w: &[P], lines: &[[P; 2]]) -> bool {
        let t = self.t;
        let along = |p: P, q: P| {
            lines.iter().any(|l| {
                (0..2).any(|k| {
                    let j = 1 - k;
                    [q[k], l[0][k], l[1][k]].iter().all(|v| (v - p[k]).abs() <= t) && p[j].max(q[j]).min(l[0][j].max(l[1][j])) - p[j].min(q[j]).max(l[0][j].min(l[1][j])) > t
                })
            })
        };
        !blocked(w, self.ob, self.op) && !w.windows(2).any(|s| along(s[0], s[1]))
    }

    // one straight line through the points where the shapes share a stretch along k
    fn straight(&self) -> Option<Vec<P>> {
        for k in 0..2 {
            let Some((l, h)) = overlap(&self.a.bx, &self.b.bx, k) else { continue };
            let j = 1 - k;
            let s = toward(self.a, self.b, j);
            let (da, db) = (num(unit(j, s)), num(unit(j, -s)));
            let (from, to) = (edge(&self.a.bx, j, s), edge(&self.b.bx, j, -s));
            if (to - from) * s <= self.t {
                continue;
            }
            let (pa, pb) = (on(self.a, da), on(self.b, db));
            let inside = |p: &P| p[k] >= l - self.t && p[k] <= h + self.t;
            let v = match (pa.is_empty(), pb.is_empty()) {
                (false, false) => pair(&pa, &pb, k, self.t).filter(|(p, q)| (p[k] - q[k]).abs() <= self.t && inside(p))?.0[k],
                (true, true) => (l + h) * 0.5,
                _ => {
                    let c: Vec<P> = pa.iter().chain(&pb).copied().filter(inside).collect();
                    near(&c, k, (l + h) * 0.5, self.t)?[k]
                }
            };
            return Some(alloc::vec![self.end(self.a, da, v), self.end(self.b, db, v)]).filter(|w| self.clear(w, &[]));
        }
        None
    }

    // where an end stands on side d at coordinate v across it: the point there, else the outline
    fn end(&self, s: &Shape, d: usize, v: f64) -> P {
        let k = 1 - d / 2;
        on(s, d).into_iter().find(|p| (p[k] - v).abs() <= self.t).unwrap_or_else(|| s.side(route_points::vec_of(d), v))
    }

    // an L: A's leg along axis v (1: upright) out of the side towards B, B's leg into the side facing A
    fn corner(&self, v: usize, lines: &[[P; 2]]) -> Option<Vec<P>> {
        let (a, b) = (self.a, self.b);
        let h = 1 - v;
        let (sv, sh) = (toward(a, b, v), toward(a, b, h));
        let (from, to) = (edge(&a.bx, v, sv), edge(&b.bx, h, -sh));
        let band_a = if sh > 0.0 { (a.bx[h], a.bx[h + 2].min(to)) } else { (a.bx[h].max(to), a.bx[h + 2]) };
        let band_b = if sv > 0.0 { (b.bx[v].max(from), b.bx[v + 2]) } else { (b.bx[v], b.bx[v + 2].min(from)) };
        if band_a.1 - band_a.0 <= self.t || band_b.1 - band_b.0 <= self.t {
            return None;
        }
        let (da, db) = (num(unit(v, sv)), num(unit(h, -sh)));
        let (pa, pb) = (on(a, da), on(b, db));
        // the nearest point to the other shape; without points the middle of what is free of the band
        let region_a = rect(h, band_a, (from, edge(&b.bx, v, sv)));
        let region_b = rect(v, band_b, (edge(&a.bx, h, -sh), to));
        let flag = |axis: usize| if axis == 0 { PASS_X } else { PASS_Y };
        let x = match near(&pa, h, to, self.t) {
            Some(p) => p[h],
            None => pick(&free(band_a, h, region_a, self.ob, self.op, flag(v), lines), a.mid[h], b.mid[h])?,
        };
        let y = match near(&pb, v, from, self.t) {
            Some(p) => p[v],
            None => pick(&free(band_b, v, region_b, self.ob, self.op, flag(h), lines), b.mid[v], a.mid[v])?,
        };
        let long = |leg: f64| leg >= self.stub * LEG - self.t;
        if !long((y - from) * sv) || !long((to - x) * sh) {
            return None;
        }
        let mut c = [0.0; 2];
        c[h] = x;
        c[v] = y;
        Some(route::simplify(alloc::vec![self.end(a, da, x), c, self.end(b, db, y)])).filter(|w| self.clear(w, lines))
    }

    // the L of the right-angle router
    fn bent(&self, lines: &[[P; 2]]) -> Option<Vec<P>> {
        let (a, b) = (self.a, self.b);
        let first = match (overlap(&a.bx, &b.bx, 0), overlap(&a.bx, &b.bx, 1)) {
            (None, None) => 1,
            (x, y) => {
                let (k, o) = if x.is_some() { (0, x) } else { (1, y) };
                let shared = o.map_or(0.0, |(l, h)| h - l);
                let sum = a.bx[k + 2] - a.bx[k] + b.bx[k + 2] - b.bx[k];
                if shared < THIN * sum {
                    1 - k
                } else {
                    usize::from(b.mid[0] < a.mid[0] && b.mid[1] > a.mid[1])
                }
            }
        };
        self.corner(first, lines).or_else(|| self.corner(1 - first, lines))
    }
}

/// the way between two whole shapes where at least one has connection points on the side it comes to;
/// `base`: the way without points
#[allow(clippy::too_many_arguments)]
pub(crate) fn both(style: RouteStyle, a: &Shape, b: &Shape, base: &Routed, ob: &[[f64; 4]], op: &[u8], lines: &[[P; 2]], boxes: &[[f64; 4]], pass: &[u8], opts: &Opts, half: f64) -> Option<Routed> {
    let w = &base.way;
    let n = w.len();
    if (a.pts.is_empty() && b.pts.is_empty()) || n < 2 || style.kind == Kind::CentreToCentre {
        return None;
    }
    let t = tol(&a.bx).max(tol(&b.bx));
    let right = matches!(style.kind, Kind::RightAngle | Kind::Network);
    let p = Pair { a, b, ob, op, lines, stub: opts.clearance, t };
    // the right-angle router: straight, an L; the styles with an axis beside each other only straight
    if base.router && style.kind != Kind::Straight {
        if let Some(w) = p.straight() {
            return Some(routed(w, true));
        }
    }
    if right {
        // out of the way of the other connectors' lines, if that works
        if let Some(w) = p.bent(p.lines).or_else(|| p.bent(&[])) {
            return Some(routed(w, true));
        }
    }
    let share = [0, 1].map(|k| overlap(&a.bx, &b.bx, k).is_some());
    let (da, db) = if share[0] != share[1] && (right || base.router || style.kind == Kind::Tree) && style.kind != Kind::Straight {
        // the facing sides
        let k = usize::from(share[0]);
        let s = toward(a, b, k);
        (num(unit(k, s)), num(unit(k, -s)))
    } else {
        let d = |p: P, q: P| [q[0] - p[0], q[1] - p[1]];
        if style.kind == Kind::Straight && !base.router {
            return None;
        }
        if style.kind == Kind::Tree {
            let k = style.axis();
            (num(unit(k, toward(a, b, k))), num(unit(k, -toward(a, b, k))))
        } else {
            (num(d(w[0], w[1])), num(d(w[n - 1], w[n - 2])))
        }
    };
    let (pa, pb) = (on(a, da), on(b, db));
    if pa.is_empty() && pb.is_empty() {
        return None;
    }
    let (k, j) = (1 - da / 2, 1 - db / 2);
    let mid = |s: &Shape, d: usize| s.side(route_points::vec_of(d), s.mid[1 - d / 2]);
    let (qa, qb) = match pair(&pa, &pb, k, t) {
        Some(q) if k == j => q,
        _ => (
            near(&pa, k, if k == j { b.mid[k] } else { edge(&b.bx, k, if db & 1 == 0 { 1.0 } else { -1.0 }) }, t).unwrap_or_else(|| mid(a, da)),
            near(&pb, j, if k == j { a.mid[j] } else { edge(&a.bx, j, if da & 1 == 0 { 1.0 } else { -1.0 }) }, t).unwrap_or_else(|| mid(b, db)),
        ),
    };
    let one = pa.is_empty() || pb.is_empty();
    if matches!(style.kind, Kind::Straight | Kind::Tree) {
        let level = (qa[0] - qb[0]).abs() <= t || (qa[1] - qb[1]).abs() <= t;
        return Some(routed(alloc::vec![qa, qb], base.router && level));
    }
    let simple = matches!(style.kind, Kind::Simple | Kind::SimpleHV | Kind::SimpleVH);
    let clear = |w: &Vec<P>| simple || !blocked(w, ob, op);
    // (JD28 follow-up) organization chart and flowchart: half the AvenueSize where it fits and the stub of
    // the line ends does not (route_styles::fitting)
    let stub = match style.kind {
        Kind::OrgChart | Kind::Flowchart => {
            let k = style.axis();
            let s = toward(a, b, k);
            crate::route_styles::fitting((edge(&b.bx, k, -s) - edge(&a.bx, k, s)) * s, opts.clearance, half)
        }
        _ => opts.clearance,
    };
    let way = route_points::between(style, (qa, da, a.bx), (qb, db, b.bx), stub).into_iter().find(clear).unwrap_or_else(|| {
        let port = |at: P, d: usize, bx: [f64; 4]| Port { at, dir: Some(route_points::vec_of(d)), own: Some(bx) };
        route::best_through(&[port(qa, da, a.bx)], &[port(qb, db, b.bx)], boxes, pass, opts).2
    });
    let bends = route::bends(&way);
    let router = base.router && (one || bends == 0 || (right && bends <= 1));
    Some(routed(way, router))
}

/// the side (route_points' number) a way comes to at its last point
pub(crate) fn arrival(w: &[P]) -> Option<usize> {
    let n = w.len();
    (n >= 2).then(|| num([w[n - 2][0] - w[n - 1][0], w[n - 2][1] - w[n - 1][1]]))
}

/// the point the end of a way coming to side d of the shape walks to: the one nearest to the way's other
/// end (None: none there, it stays on the outline)
pub(crate) fn one(s: &Shape, d: usize, from: P) -> Option<P> {
    near(&on(s, d), 1 - d / 2, from[1 - d / 2], tol(&s.bx))
}


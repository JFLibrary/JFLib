// route_points -- (CN-01, CN-05) the ways of connectors with an end at a connection point or free, as
// Visio 16 lays them, in every routing style but centre to centre (numbered and named points alike)
//
//   out_dir(at, box, dir)         the direction a way leaves a connection point in: its own, else the
//                                 side of the shape's box the point lies on (None: inside, outside)
//   lay(style, shapes, &a, &b, ..) -> Option<Routed>   the way between two ends of which at least one
//                                 is at a point or free (None: centre to centre, or an obstacle is in
//                                 the way: the searches of route_styles::by_ports)
//
// Visio's rules -- belegt (the measurements of 2026-12-03 in a real Visio 16.0.14334, in its own
// drawings: Documents\JFLib-point-route-visio-check p1 .. p6, 9158 ways with boxes, ellipses and
// diamonds, turned shapes, 1180 random pairs; ours are the same in 8752 of them, a selection and the
// known differences in route_points_tests.rs).  A is the shape of the begin, B of the end, "the stub"
// half the page's AvenueSize (Visio's drawings have no line ends in the style "Connector"; with them
// the stub is longer, glue::opts_for):
// * The side a way leaves a point by is the side of the box round its shape (on the page: also of a
//   turned shape, an ellipse, a diamond) the point lies on, or inside of it by less than a sixth of the
//   width (height): the nearest by that measure.  A corner belongs to the side going round clockwise:
//   top right to the right one, bottom right and bottom left to the bottom, top left to the left one.
// * A point with a direction (DirX, DirY): against it, with Type 1 (outward) along it, also through
//   the shape; a direction between two axes counts as the nearer one, the diagonals as corners do.
// * A point outside of the box: as one on the side it lies beyond; the first piece runs from the
//   point to that side's lane.  Past a corner, or with a direction across: either way along the axis.
// * A point further inside: as the end it is come to like a whole shape with its middle there; as the
//   begin right angles first take a way with at most one corner, else it leaves by the side of leave().
// * Between two sides: pieces on the lanes one stub beside either box, or on the lines of the two ends
//   (which may pass closer but touch no shape).  The cheapest wins: the length and a little for each
//   bend (Visio's choices allow 0.05 .. 0.35 in; two stubs here).  Equally cheap ones differ in whose
//   lane a piece between the shapes runs on: Gap::theirs, read off the measured ways; with the styles
//   with an axis a Z bends one stub before B (organization chart) or after A (flowchart), simple
//   halfway.  A piece on one shape's lane comes no closer to the other than 0.63 stubs (measured: 0.68
//   it does, 0.58 not); with no way left the stub halves, down to an eighth.
// * Point to whole shape: straight where the point lies in B's stretch, else out to the middle of what
//   B reaches past A and one corner into it; the styles with an axis lay their own Z into the middle of
//   the facing side where the point looks that way.  Otherwise round A into the middle of a side
//   (ToWhole::into_end; where B is the begin from_begin).  The styles with an axis have no room for their Z
//   where the gap past A's corner is under the AvenueSize: ToWhole::crowded.  ConFixedCode 5 (B the begin: 4); 0 between
//   two points and where the style laid its own way.
// * A free end: to_free, leave.  Straight and tree: line (one straight line, around nothing); simple
//   and its HV, VH kinds pass no obstacles either.
// * Connectors at one point are not spread (those at whole shapes are, route_styles.rs).
// Not here: equally long ways over or under two shapes side by side, where Visio chose without a rule
// we could see; a way past B to its far side where a shorter one was free (points outside B's stretch
// looking down or to the left); ways between shapes that nearly overlap; both ends on one shape, where
// Visio keeps LineToNode (2.5 mm), not the stub.  At whole shapes with connection points the end walks to one
// of them: route_walk.rs.

use alloc::vec::Vec;

use crate::route::{self, Opts, Port};
use crate::route_walk;
use crate::route_styles::{blocked, others, routed, Kind, RouteStyle, Routed, Shape, ORG_THIN};

type P = [f64; 2];
type B = [f64; 4];

// the directions: +x, -x, +y, -y (d ^ 1 the opposite, d / 2 the axis)
pub(crate) const RIGHT: usize = 0;
pub(crate) const LEFT: usize = 1;
pub(crate) const UP: usize = 2;
pub(crate) const DOWN: usize = 3;

pub(crate) fn vec_of(d: usize) -> P {
    [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]][d]
}

fn sign(d: usize) -> f64 {
    if d & 1 == 0 { 1.0 } else { -1.0 }
}

// the direction along axis k with sign s
fn dir(k: usize, s: f64) -> usize {
    k * 2 + usize::from(s < 0.0)
}

// the nearest of the four; a diagonal belongs to the side going round clockwise, as a corner (side_of)
pub(crate) fn dir_of(v: P) -> usize {
    let d = v[0].abs() - v[1].abs();
    if d > 1e-9 || (d >= -1e-9 && v[1] >= 0.0) { dir(0, v[0]) } else { dir(1, v[1]) }
}

fn edge(b: &B, d: usize) -> f64 {
    if d & 1 == 0 { b[d / 2 + 2] } else { b[d / 2] }
}

fn grow(b: &B, c: f64) -> B {
    [b[0] - c, b[1] - c, b[2] + c, b[3] + c]
}

fn mid(b: &B) -> P {
    [(b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5]
}

// a tolerance for coordinates of these two boxes
fn tol(a: &B, b: &B) -> f64 {
    1e-7 * (1.0 + a.iter().chain(b).fold(0.0f64, |m, v| m.max(v.abs())))
}

// whether the two boxes share a stretch along axis k
fn overlap(a: &B, b: &B, k: usize, t: f64) -> bool {
    a[k + 2].min(b[k + 2]) - a[k].max(b[k]) > t
}

// whether an axis-parallel piece runs through the box (touching counts when `touch`)
fn hits(p: P, q: P, b: &B, touch: bool, t: f64) -> bool {
    let t = if touch { -t } else { t };
    p[0].max(q[0]) > b[0] + t && p[0].min(q[0]) < b[2] - t && p[1].max(q[1]) > b[1] + t && p[1].min(q[1]) < b[3] - t
}

/// a point end: where it is, the directions a way may leave it in, the box of its shape (a free end:
/// the point itself), how it lies to the box
#[derive(Clone, Debug)]
struct Plug {
    at: P,
    dirs: Vec<usize>,
    bx: B,
    lies: Lies,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum Lies {
    On,
    Inside,
    Outside,
    Free,
}

// how far inside of the box a point still counts as on a side of it, of the box's width (height)
const RIM: f64 = 1.0 / 6.0;

// the one side of the box the point lies on (or just inside of); a corner belongs to the side going
// round clockwise (top right: right, bottom right: bottom, bottom left: bottom, top left: left)
fn side_of(p: P, b: &B, t: f64) -> Result<usize, Lies> {
    let gap = [b[2] - p[0], p[0] - b[0], b[3] - p[1], p[1] - b[1]];
    if gap.iter().any(|g| *g < -t) {
        return Err(Lies::Outside);
    }
    let size = [b[2] - b[0], b[3] - b[1]];
    let part = |d: usize| if size[d / 2] > t { gap[d].max(0.0) / size[d / 2] } else { 0.5 };
    let near = [DOWN, RIGHT, LEFT, UP].into_iter().fold(DOWN, |m, d| if part(d) < part(m) - 1e-6 { d } else { m });
    if part(near) < RIM - 1e-6 { Ok(near) } else { Err(Lies::Inside) }
}

/// whether a dynamic end coming to side d may walk to this connection point (route_walk): it lies on the
/// side, or in one of its corners (not those of the top)
pub(crate) fn at_side(p: P, b: &B, d: usize, t: f64) -> bool {
    let gap = [b[2] - p[0], p[0] - b[0], b[3] - p[1], p[1] - b[1]];
    if gap.iter().any(|g| *g < -t) {
        return false;
    }
    if gap[d] <= t && gap.iter().filter(|g| **g <= t).count() > 1 {
        return d != UP;
    }
    side_of(p, b, t) == Ok(d)
}

/// the ways between two points with their sides (and the boxes of their shapes), the best first
pub(crate) fn between(style: RouteStyle, a: (P, usize, B), b: (P, usize, B), stub: f64) -> Vec<Vec<P>> {
    let plug = |(at, d, bx): (P, usize, B)| Plug { at, dirs: alloc::vec![d], bx, lies: Lies::On };
    lanes(style, &plug(a), &plug(b), stub)
}

/// the direction a way leaves a connection point in: its own (outward), else the side of the box of
/// its shape it lies on; None inside and outside of the box
pub(crate) fn out_dir(at: P, bx: Option<B>, own: Option<P>) -> Option<P> {
    if own.is_some() {
        return own;
    }
    let b = bx?;
    side_of(at, &b, tol(&b, &b)).ok().map(vec_of)
}

fn plug(p: &Port) -> Plug {
    let Some(bx) = p.own else {
        return Plug { at: p.at, dirs: alloc::vec![UP, DOWN, RIGHT, LEFT], bx: [p.at[0], p.at[1], p.at[0], p.at[1]], lies: Lies::Free };
    };
    if let Some(d) = p.dir {
        let (d, t) = (dir_of(d), tol(&bx, &bx));
        let out = |k: usize| p.at[k] < bx[k] - t || p.at[k] > bx[k + 2] + t;
        // outside: with a direction along the axis it lies beyond as any point there (stand); with one
        // across the way may also turn back past the point
        return match (out(d / 2), out(1 - d / 2)) {
            (false, true) => Plug { at: p.at, dirs: alloc::vec![d, d ^ 1], bx, lies: Lies::Outside },
            (o, _) => Plug { at: p.at, dirs: alloc::vec![d], bx, lies: if o { Lies::Outside } else { Lies::On } },
        };
    }
    match side_of(p.at, &bx, tol(&bx, &bx)) {
        Ok(d) => Plug { at: p.at, dirs: alloc::vec![d], bx, lies: Lies::On },
        Err(Lies::Outside) => {
            // the axis of the side it lies beyond (the nearer one past a corner), away first
            let out = [p.at[0] - bx[2], bx[0] - p.at[0], p.at[1] - bx[3], bx[1] - p.at[1]];
            let t = tol(&bx, &bx);
            let d = (0..4).filter(|&d| out[d] > t).min_by(|&a, &b| out[a].total_cmp(&out[b])).unwrap_or(RIGHT);
            Plug { at: p.at, dirs: alloc::vec![d, d ^ 1], bx, lies: Lies::Outside }
        }
        Err(l) => Plug { at: p.at, dirs: alloc::vec![UP, DOWN, RIGHT, LEFT], bx, lies: l },
    }
}

// ---------------------------------------------------------------- the lanes

// a line a piece may run on: a lane one stub beside a shape, or the line of one of the two ends
// (which may pass a shape closer than the stub)
#[derive(Copy, Clone)]
struct Line {
    v: f64,
    port: bool,
}

struct Search {
    raw: [B; 2],
    // the boxes a piece on a lane keeps out of
    near: [B; 2],
    lines: [Vec<Line>; 2],
    goal: P,
    goal_dir: usize,
    bend: f64,
    t: f64,
    best: f64,
    found: Vec<(f64, Vec<P>)>,
}

// the most pieces a way on the lanes has
const PIECES: usize = 7;

impl Search {
    // whether a piece of the way stays clear: on a lane by NEAR of the stub, on the line of an end of the shapes
    // themselves; the first piece may run inside the begin's box, the last in the end's
    fn clear(&self, p: P, q: P, port: bool, first: bool, last: bool) -> bool {
        let bs = if port { &self.raw } else { &self.near };
        !(hits(p, q, &bs[0], port, self.t) && !first) && !(hits(p, q, &bs[1], port, self.t) && !last)
    }

    fn step(&mut self, d: usize, way: &mut Vec<P>, cost: f64, port: bool) {
        let p = way[way.len() - 1];
        let (k, s) = (d / 2, sign(d));
        let n = way.len();
        let q = self.goal;
        if cost + (p[0] - q[0]).abs() + (p[1] - q[1]).abs() > self.best + self.t {
            return;
        }
        if d == self.goal_dir && (p[1 - k] - q[1 - k]).abs() <= self.t && (q[k] - p[k]) * s > self.t && self.clear(p, q, true, n == 1, true) {
            let c = cost + (q[k] - p[k]).abs();
            self.best = self.best.min(c);
            let mut w = way.clone();
            w.push(q);
            self.found.push((c, w));
        }
        if n >= PIECES {
            return;
        }
        for i in 0..self.lines[k].len() {
            let l = self.lines[k][i];
            let mut c = p;
            c[k] = l.v;
            if (l.v - p[k]) * s <= self.t || !self.clear(p, c, port, n == 1, false) {
                continue;
            }
            way.push(c);
            for e in [dir(1 - k, 1.0), dir(1 - k, -1.0)] {
                self.step(e, way, cost + (l.v - p[k]).abs() + self.bend, l.port);
            }
            way.pop();
        }
    }
}

// the cheapest ways (length and a small cost per bend: twice the stub; Visio's measured ways allow
// 0.05 .. 0.35 in) from a to b on the lanes, equal ones in Visio's order
fn lanes(style: RouteStyle, a: &Plug, b: &Plug, stub: f64) -> Vec<Vec<P>> {
    // too little room between the shapes: half the stub, a quarter, an eighth ... (JD28 follow-up: with
    // the stub of the line ends, 0.264 in, Visio went down to a sixteenth)
    [1.0, 0.5, 0.25, 0.125, 0.0625, 0.03125, 0.015625].iter().map(|f| lanes_at(style, a, b, stub * f)).find(|w| !w.is_empty()).unwrap_or_default()
}

// how close a piece on one shape's lane may come to the other shape, of the stub (Visio took 0.68, not 0.58)
pub(crate) const NEAR: f64 = 0.63;

fn lanes_at(style: RouteStyle, a: &Plug, b: &Plug, stub: f64) -> Vec<Vec<P>> {
    let t = tol(&a.bx, &b.bx);
    let around = |p: &Plug, c: f64| if p.lies == Lies::Free { p.bx } else { grow(&p.bx, c) };
    let (ga, gb) = (around(a, stub), around(b, stub));
    let near = [around(a, stub * NEAR), around(b, stub * NEAR)];
    let lines = [0, 1].map(|k| {
        let mut l: Vec<Line> = [a, b].into_iter().filter(|p| p.dirs.iter().any(|d| d / 2 != k)).map(|p| Line { v: p.at[k], port: true }).collect();
        let mut lanes = [ga[k], ga[k + 2], gb[k], gb[k + 2]];
        // simple: halfway between the two
        if style.kind == Kind::Simple && !overlap(&a.bx, &b.bx, k, t) {
            let (x, y) = if a.bx[k] < b.bx[k] { (k + 2, k) } else { (k, k + 2) };
            let v = (a.bx[x] + b.bx[y]) * 0.5;
            lanes = if a.bx[k] < b.bx[k] { [ga[k], v, v, gb[k + 2]] } else { [v, ga[k + 2], gb[k], v] };
        }
        for v in lanes {
            if l.iter().all(|x| x.port || (x.v - v).abs() > t) {
                l.push(Line { v, port: false });
            }
        }
        l
    });
    let mut s = Search { raw: [a.bx, b.bx], near, lines, goal: b.at, goal_dir: 0, bend: 2.0 * stub, t, best: f64::INFINITY, found: Vec::new() };
    let mut way = alloc::vec![a.at];
    for &db in &b.dirs {
        s.goal_dir = db ^ 1;
        for &da in &a.dirs {
            s.step(da, &mut way, 0.0, true);
        }
    }
    let (best, found) = (s.best, s.found);
    let mut ways: Vec<(usize, Vec<f64>, Vec<P>)> = found
        .into_iter()
        .filter(|(c, _)| *c <= best + 10.0 * t)
        .map(|(_, w)| {
            let (bad, key) = rank(style, &w, &a.bx, &b.bx, &ga, &gb, t);
            (bad, key, route::simplify(w))
        })
        .collect();
    ways.sort_by(|x, y| x.0.cmp(&y.0).then_with(|| x.1.partial_cmp(&y.1).unwrap_or(core::cmp::Ordering::Equal)));
    ways.into_iter().map(|(_, _, w)| w).collect()
}

// how far a way is from the one Visio takes among equally cheap ones: the pieces on the other
// shape's lane than Visio's, then the further right and the higher one
fn rank(style: RouteStyle, w: &[P], a: &B, b: &B, ga: &B, gb: &B, t: f64) -> (usize, Vec<f64>) {
    let n = w.len() - 1;
    let way_dir = |p: P, q: P| dir_of([q[0] - p[0], q[1] - p[1]]);
    let (ds, de) = (way_dir(w[0], w[1]), way_dir(w[n - 1], w[n]));
    let (ma, mb) = (mid(a), mid(b));
    let (xo, yo) = (overlap(a, b, 0, t), overlap(a, b, 1, t));
    let g = Gap {
        pieces: n,
        up_first: ds / 2 == 1,
        up_last: de / 2 == 1,
        above: xo && !yo,
        beside: yo && !xo,
        left: mb[0] < ma[0],
        into: w[0][0] >= b[0] - t && w[0][0] <= b[2] + t,
        up: ds == UP,
        higher: b[1] > a[1] + t && b[3] > a[3] + t,
        much: a[3].min(b[3]) - a[1].max(b[1]) > 2.0 * (b[1] - gb[1]),
        equal: (a[1] - b[1]).abs() <= t && (a[3] - b[3]).abs() <= t,
        same: ds == de ^ 1,
        away: (mb[ds / 2] - ma[ds / 2]) * sign(ds) < 0.0,
    };
    let (mut bad, mut key) = (0, Vec::new());
    for i in 1..n.max(1) - 1 {
        // an upright piece lies on an x lane (k 0), a level one on a y lane
        let k = usize::from((w[i][0] - w[i + 1][0]).abs() > t);
        let v = w[i][k];
        let on = |g: &B| (v - g[k]).abs() <= 2.0 * t || (v - g[k + 2]).abs() <= 2.0 * t;
        if !(if g.theirs(style, k) { on(gb) } else { on(ga) }) {
            bad += 1;
        }
        key.push(-v);
    }
    (bad, key)
}

// what decides on whose lane a piece between two shapes runs
struct Gap {
    // the pieces of the way; whether the first and the last one are upright
    pieces: usize,
    up_first: bool,
    up_last: bool,
    // B lies above or below A (they share a stretch of x only), beside it (of y only), to its left
    above: bool,
    beside: bool,
    left: bool,
    // an upright first piece runs at B; the first piece goes up
    into: bool,
    up: bool,
    // B is shifted up against A
    higher: bool,
    // the two share more than two stubs of y
    much: bool,
    // the same top and bottom
    equal: bool,
    // both ends at the same sides; the begin's side faces away from B
    same: bool,
    away: bool,
}

impl Gap {
    // whether an upright (k 0) or level piece runs on B's lane (else on A's), as measured
    fn theirs(&self, style: RouteStyle, k: usize) -> bool {
        if self.pieces == 5 && self.same {
            return self.away;
        }
        if matches!(style.kind, Kind::SimpleHV | Kind::SimpleVH) {
            let turn = self.up_first && !self.up_last;
            return if k == 0 { self.beside && turn } else { !(self.above && turn) };
        }
        if !matches!(style.kind, Kind::OrgChart | Kind::Flowchart) {
            return if k == 0 { self.beside && self.up_last && if self.up_first { self.left && self.equal } else { self.much } } else { !(self.up_last && ((self.above && !self.up_first) || self.pieces == 3)) };
        }
        // a Z in the style's direction bends by the child (organization chart) or by the parent (flowchart)
        let org = style.kind == Kind::OrgChart;
        if self.pieces == 3 {
            return match (style.axis(), k) {
                (0, 0) | (1, 1) => org,
                (0, _) => !self.above,
                _ => self.beside && self.up_first,
            };
        }
        if k == 0 { self.beside && self.up_first && if self.up_last { self.left && (self.up || self.equal) } else { self.up || !self.higher || (style.kind == Kind::Flowchart && style.axis() == 1) } } else { !(self.up_first && !self.up_last && self.into) }
    }
}

// ---------------------------------------------------------------- a point and a whole shape

/// what a way comes into from a side the rules choose: a whole shape (it docks on the outline), or a
/// point inside of one (the last piece runs on to it)
#[derive(Copy, Clone)]
enum Goal<'a> {
    Whole(&'a Shape),
    Inner(P, B),
}

// the way from a point end (at shape A) to a whole shape B; where B is the connector's begin
// (`begin`) its ways differ, the way still runs from the point
struct ToWhole<'a> {
    style: RouteStyle,
    p: &'a Plug,
    b: Goal<'a>,
    bx: B,
    mid: P,
    begin: bool,
    stub: f64,
    // half the AvenueSize (crowded)
    half: f64,
    t: f64,
    // whether A and B share a stretch of x / y, where B's middle lies (+1 right / above)
    share: [bool; 2],
    to: [f64; 2],
}

impl ToWhole<'_> {
    // the point of B's outline at coordinate v of its side d
    fn dock(&self, d: usize, v: f64) -> P {
        match self.b {
            Goal::Whole(s) => s.side(vec_of(d), v),
            Goal::Inner(p, _) => p,
        }
    }

    // the cheapest way into B's side d at coordinate v
    fn side(&self, d: usize, v: f64) -> Option<Vec<P>> {
        let q = Plug { at: self.dock(d, v), dirs: alloc::vec![d], bx: self.bx, lies: Lies::On };
        let mut w = if self.begin {
            let mut w = lanes(self.style, &q, self.p, self.stub).into_iter().next()?;
            w.reverse();
            w
        } else {
            lanes(self.style, self.p, &q, self.stub).into_iter().next()?
        };
        w[0] = self.p.at;
        Some(w)
    }

    fn middle(&self, d: usize) -> Option<Vec<P>> {
        self.side(d, self.mid[1 - d / 2])
    }

    // the stretch of B along axis k beyond A, on the side B lies to: its middle
    fn beyond(&self, k: usize, s: f64) -> Option<f64> {
        let (a, b) = (&self.p.bx, &self.bx);
        if let Goal::Inner(q, _) = self.b {
            return ((if s > 0.0 { q[k] - a[k + 2] } else { a[k] - q[k] }) > self.t).then_some(q[k]);
        }
        let (l, h) = if s > 0.0 { (b[k].max(a[k + 2]), b[k + 2]) } else { (b[k], b[k + 2].min(a[k])) };
        (h - l > self.t).then_some((l + h) * 0.5)
    }

    fn within(&self, k: usize) -> bool {
        let (p, b) = (self.p.at[k], &self.bx);
        p >= b[k] - self.t && p <= b[k + 2] + self.t
    }

    // straight out in direction d into B's side facing it
    fn straight(&self, d: usize) -> Option<Vec<P>> {
        let k = d / 2;
        let level = match self.b {
            Goal::Inner(q, _) => (self.p.at[1 - k] - q[1 - k]).abs() <= self.t,
            Goal::Whole(_) => self.within(1 - k),
        };
        (level && (edge(&self.bx, d ^ 1) - self.p.at[k]) * sign(d) > self.t).then(|| alloc::vec![self.p.at, self.dock(d ^ 1, self.p.at[1 - k])])
    }

    // out in direction d, then into B's side facing the point, in the middle of B's stretch beyond A
    fn corner(&self, d: usize) -> Option<Vec<P>> {
        let k = d / 2;
        let j = 1 - k;
        let v = self.beyond(k, sign(d))?;
        // (into a whole shape not closer than the stub to A)
        let close = (v - edge(&self.p.bx, d)) * sign(d) < self.stub - self.t;
        if self.within(j) || (close && self.p.lies == Lies::On && matches!(self.b, Goal::Whole(_))) {
            return None;
        }
        let into = dir(j, self.p.at[j] - self.mid[j]);
        let mut c = self.p.at;
        c[k] = v;
        Some(route::simplify(alloc::vec![self.p.at, c, self.dock(into, v)]))
    }

    // the shortest, of equal ones the first
    fn shortest(&self, ways: Vec<Option<Vec<P>>>) -> Option<Vec<P>> {
        ways.into_iter().flatten().fold(None, |m: Option<Vec<P>>, w| match m {
            Some(m) if route::length(&m) <= route::length(&w) + 10.0 * self.t => Some(m),
            _ => Some(w),
        })
    }

    // (the way, whether the right-angle router lays it)
    fn lay(&self) -> (Option<Vec<P>>, bool) {
        let dirs = &self.p.dirs;
        let (above, beside) = (self.share[0] && !self.share[1], self.share[1] && !self.share[0]);
        let (level, upright) = (dir(0, self.to[0]), dir(1, self.to[1]));
        let styled = matches!(self.style.kind, Kind::OrgChart | Kind::Flowchart | Kind::Simple);
        let flow = self.style.kind == Kind::Flowchart;
        let k = self.style.axis();
        if matches!(self.style.kind, Kind::Simple | Kind::SimpleHV | Kind::SimpleVH) {
            if let Some(d) = self.simple_side(above, beside, level, upright) {
                return (self.middle(d), false);
            }
        }
        let axial = matches!(self.style.kind, Kind::OrgChart | Kind::Flowchart) && matches!(self.b, Goal::Whole(_));
        if axial && self.p.lies == Lies::On {
            if let Some(w) = self.crowded(if k == 0 { level } else { upright }, if k == 0 { upright } else { level }) {
                return (Some(w), false);
            }
        }
        if styled {
            let d = if k == 0 { level } else { upright };
            if !self.share[k] && dirs.contains(&d) {
                return (Some(self.bent(d, k)), false);
            }
            // a flowchart also comes into B's side facing A where the point looks along the style's
            // axis and B lies beside (above) A
            if flow && self.p.lies == Lies::On && dirs[0] / 2 == k && self.share[k] && !self.share[1 - k] {
                return (self.middle((if k == 0 { upright } else { level }) ^ 1), false);
            }
        }
        if let Some(w) = dirs.iter().find_map(|&d| self.straight(d)) {
            return (Some(w), true);
        }
        // network: into the middle of B's side facing A above, below and beside it
        if self.style.kind == Kind::Network {
            let d = if above { upright } else { level };
            if (above || beside) && !(dirs.len() == 1 && dirs[0] == d ^ 1) {
                return (self.middle(d ^ 1), true);
            }
        }
        // a point inside of B beside or above the line of the way's first piece: a Z
        if matches!(self.b, Goal::Inner(..)) {
            let faces = |d: &usize| !self.share[d / 2] && self.share[1 - d / 2] && self.within(1 - d / 2) && (*d == level || *d == upright);
            if let Some(d) = dirs.iter().copied().find(faces) {
                return (self.middle(d ^ 1), true);
            }
        }
        if styled {
            if k == 1 && beside && dirs.contains(&level) {
                return (self.middle(level ^ 1), true);
            }
            if k == 0 && above && !self.begin && dirs.contains(&upright) {
                return (self.middle(upright ^ 1), true);
            }
        }
        // a corner: level first where the shapes share a stretch (or B is the begin), else upright first
        let first = match self.style.kind {
            Kind::SimpleHV => usize::from(self.begin),
            Kind::SimpleVH => usize::from(!self.begin),
            _ => usize::from(!(self.share[0] || self.share[1] || self.begin)),
        };
        for &d in dirs.iter().filter(|&&d| d / 2 == first).chain(dirs.iter().filter(|&&d| d / 2 != first)) {
            let sideways = self.style.kind == Kind::SimpleVH && d / 2 == 0;
            // (the styles with an axis: not up or down to B beside A whose middle lies level with A; out of a begin in
            // the styles from left to right not at all)
            let beside_mid = axial && d / 2 == 1 && ((beside && self.off(1) != if d == UP { 2 } else { -2 }) || (self.begin && k == 0));
            let off = beside_mid || sideways || styled && if d / 2 == 0 { !self.share[0] && (k == 1 || !self.begin) } else { k == 0 && self.share[0] };
            if !off {
                if let Some(w) = self.corner(d) {
                    return (Some(w), true);
                }
            }
        }
        // a point that looks up with B to the right of A, a begin to the lower right of A: B's left side
        let lower_right = self.begin && !self.share[0] && !self.share[1] && level == RIGHT && upright == DOWN;
        if lower_right || (styled && beside && *dirs == [UP] && level == RIGHT && self.bx[3] >= self.p.bx[3] - self.t) {
            return (self.middle(LEFT), true);
        }
        (if self.begin { self.from_begin(above, beside, level, upright, styled) } else { self.into_end(beside, level, upright, styled) }, true)
    }

    // the simple styles come into the middle of B's side facing A where it lies above, below or beside it,
    // simple also past a corner: the side the point looks to, else the other one
    fn simple_side(&self, above: bool, beside: bool, level: usize, upright: usize) -> Option<usize> {
        let dirs = &self.p.dirs;
        let away = |d: usize| dirs.len() == 1 && dirs[0] == d ^ 1;
        if above {
            let in_line = if self.style.kind == Kind::Simple { !away(upright) } else { dirs.contains(&upright) };
            return in_line.then_some(upright ^ 1);
        }
        if beside {
            return (!away(level) && (dirs.contains(&level) || (dirs[0] == UP && level == RIGHT))).then_some(level ^ 1);
        }
        if self.style.kind != Kind::Simple || self.share[0] {
            return None;
        }
        let own = if self.style.axis() == 0 { level } else { upright };
        let other = if own == level { upright } else { level };
        if dirs.contains(&own) {
            return None;
        }
        Some(if dirs.contains(&other) { other } else if dirs[0] / 2 == 0 { upright } else { level } ^ 1)
    }

    // past A's corner with a gap along the style's axis under the AvenueSize (route_styles::crowded): no room for
    // the Z.  Flowchart: one corner into the middle of B's side; organization chart: over the lanes
    fn crowded(&self, d: usize, across: usize) -> Option<Vec<P>> {
        let (k, dirs) = (d / 2, &self.p.dirs);
        let gap = (edge(&self.bx, d ^ 1) - edge(&self.p.bx, d)) * sign(d);
        if self.share[1 - k] || gap.abs() >= 2.0 * self.half || !dirs.contains(&d) {
            return None;
        }
        if self.style.kind == Kind::Flowchart {
            let mut c = self.p.at;
            c[k] = self.mid[k];
            return ((self.mid[k] - edge(&self.p.bx, d)) * sign(d) >= self.half).then(|| alloc::vec![self.p.at, c, self.dock(across ^ 1, self.mid[k])]);
        }
        let (a, b) = (&self.p.bx, &self.bx);
        (-gap <= ORG_THIN * (a[k + 2] - a[k] + b[k + 2] - b[k])).then(|| self.middle(d ^ 1)).flatten()
    }

    // the style's own way along axis k, out in direction d: into the middle of B's side facing A, bending
    // one stub before the child (organization chart) or after the parent (flowchart); the parent is the begin
    fn bent(&self, d: usize, k: usize) -> Vec<P> {
        let j = 1 - k;
        let q = self.dock(d ^ 1, self.mid[j]);
        if (self.p.at[j] - q[j]).abs() <= self.t {
            return alloc::vec![self.p.at, q];
        }
        let by_b = (self.style.kind == Kind::OrgChart) != self.begin;
        let (from, to) = (edge(&self.p.bx, d), edge(&self.bx, d ^ 1));
        let v = if by_b { to - sign(d) * self.stub } else { from + sign(d) * self.stub };
        let v = if self.style.kind != Kind::Simple && (v - from) * sign(d) > self.t && (to - v) * sign(d) > self.t { v } else { (from + to) * 0.5 };
        let (mut m, mut n) = (self.p.at, q);
        m[k] = v;
        n[k] = v;
        alloc::vec![self.p.at, m, n, q]
    }

    // whether B's middle lies beyond A along axis k, by half a stub or more (+-2) or by less (+-1); 0 within
    // A's stretch
    fn off(&self, k: usize) -> i32 {
        let (m, a) = (self.mid[k], &self.p.bx);
        let far = |g: f64| if g >= self.stub * 0.5 { 2 } else if g > self.t { 1 } else { 0 };
        if m > a[k + 2] { far(m - a[k + 2]) } else { -far(a[k] - m) }
    }

    // whether A and B are equally wide, one above the other
    fn stacked(&self) -> bool {
        let (a, b) = (&self.p.bx, &self.bx);
        (a[0] - b[0]).abs() <= self.t && (a[2] - b[2]).abs() <= self.t
    }

    // round A or B into the whole shape at the end, the point looking away from it
    fn into_end(&self, beside: bool, level: usize, upright: usize, styled: bool) -> Option<Vec<P>> {
        let out = (self.p.lies == Lies::On).then(|| self.p.dirs[0]);
        let up = out.is_some_and(|d| d / 2 == 1);
        let over = match out {
            Some(LEFT) => DOWN,
            Some(d) if d / 2 == 1 => d,
            _ => UP,
        };
        let (a, b) = (&self.p.bx, &self.bx);
        // past a corner of A: B's facing side that is nearer, of equal ones the one across the first piece
        if !self.share[0] && !self.share[1] {
            let w = [self.middle(level ^ 1), self.middle(upright ^ 1)];
            return match (styled, w, up) {
                // the styles with an axis: a point that looks to the left with B to the upper left goes in from below
                (true, _, false) if out == Some(LEFT) && level == LEFT && upright == UP => self.corner(LEFT),
                (_, [l, u], t) if t || matches!(self.b, Goal::Inner(..)) => self.shortest(alloc::vec![l, u]),
                (_, [l, u], _) => self.shortest(alloc::vec![u, l]),
            };
        }
        if beside {
            if up {
                let past = (edge(b, over) - edge(a, over)) * sign(over);
                return self.middle(if past > self.t && past < self.stub { level ^ 1 } else { over });
            }
            return match self.off(1) {
                2 | -2 => self.side(level ^ 1, self.beyond(1, self.to[1])?),
                _ if styled => self.middle(if out == Some(LEFT) { DOWN } else { upright }),
                1 => self.middle(UP),
                -1 => self.middle(DOWN),
                // round the side B reaches past A less
                _ => {
                    let (u, d) = (b[3].max(a[3]) - a[3], a[1] - b[1].min(a[1]));
                    self.middle(if (u - d).abs() <= self.t { over } else if u < d { UP } else { DOWN })
                }
            };
        }
        let right = self.p.at[0] - (a[0] + a[2]) * 0.5;
        match out {
            Some(d) if !up => self.side(d, self.beyond(1, self.to[1])?),
            _ if self.off(0).abs() == 2 => self.side(upright ^ 1, self.beyond(0, self.to[0])?),
            Some(DOWN) if right.abs() <= self.t => self.middle(upright ^ 1),
            Some(DOWN) => self.middle(if right > 0.0 { RIGHT } else { LEFT }),
            _ if self.stacked() => self.middle(RIGHT),
            _ if right > self.t && a[2] > b[2] + self.t => self.middle(upright ^ 1),
            _ => self.middle(LEFT),
        }
    }

    // out of the whole shape at the begin: its side facing A above or below it, else over the top or
    // the bottom
    fn from_begin(&self, above: bool, beside: bool, level: usize, upright: usize, styled: bool) -> Option<Vec<P>> {
        let out = (self.p.lies == Lies::On).then(|| self.p.dirs[0]);
        let over = match out {
            Some(LEFT) => DOWN,
            Some(d) if d / 2 == 1 => d,
            _ => UP,
        };
        // the styles with an axis from left to right: into B's top or bottom
        if matches!(self.style.kind, Kind::OrgChart | Kind::Flowchart) && self.style.axis() == 0 {
            if let Some(d) = out {
                let gap = (edge(&self.bx, d ^ 1) - edge(&self.p.bx, d)) * sign(d);
                return match d / 2 {
                    1 => self.middle(if d == upright && gap >= 2.0 * self.stub { d ^ 1 } else { d }),
                    _ if beside => self.middle(if d == LEFT { DOWN } else if self.style.kind == Kind::Flowchart { upright ^ 1 } else { upright }),
                    _ => self.middle(upright ^ 1),
                };
            }
        }
        if beside {
            return match out {
                // over A to B's top (under A to its bottom), where it does not reach that far the side facing A
                Some(d) if d / 2 == 1 => self.middle(if (edge(&self.p.bx, d) - edge(&self.bx, d)) * sign(d) > self.t { level ^ 1 } else { over }),
                _ => self.shortest(alloc::vec![self.middle(over), self.middle(over ^ 1)]),
            };
        }
        if above && self.stacked() && !styled {
            if let Some(d) = out.filter(|&d| d != upright) {
                return self.middle(if d == LEFT { LEFT } else { RIGHT });
            }
        }
        match out {
            Some(d) if d / 2 == 0 && styled && above => self.side(d, self.beyond(1, self.to[1]).unwrap_or(self.mid[1])),
            Some(d) if d / 2 == 1 && d != upright => {
                let x = self.beyond(0, self.to[0]).filter(|x| (x - self.mid[0]).abs() > self.t);
                match (self.share[0], x) {
                    (true, None) => self.shortest(alloc::vec![self.middle(LEFT), self.middle(RIGHT)]),
                    (true, Some(x)) => self.side(upright ^ 1, x),
                    _ => self.middle(upright ^ 1),
                }
            }
            _ => self.middle(upright ^ 1),
        }
    }
}

// a point outside of its shape is taken as on the side it lies beyond (its first piece then comes from the
// point itself), one past a corner as it is
fn stand(p: &Plug) -> Plug {
    let mut q = p.clone();
    if p.lies == Lies::Outside {
        let (d, k, t) = (p.dirs[0], p.dirs[0] / 2, tol(&p.bx, &p.bx));
        if p.at[1 - k] >= p.bx[1 - k] - t && p.at[1 - k] <= p.bx[3 - k] + t {
            q.dirs = alloc::vec![d];
            q.at[k] = p.at[k].clamp(p.bx[k], p.bx[k + 2]);
            q.lies = Lies::On;
        }
    }
    q
}

// the way between a point end and a whole shape (or a point inside of one), the point first
fn to_whole(style: RouteStyle, p: &Plug, b: Goal, begin: bool, stub: f64, half: f64) -> Option<(Vec<P>, bool)> {
    let (bx, bm) = match b {
        Goal::Whole(s) => (s.bx, s.mid),
        Goal::Inner(q, b) => (b, q),
    };
    let (t, m) = (tol(&p.bx, &bx), mid(&p.bx));
    let to = [0, 1].map(|k| if bm[k] < m[k] - t { -1.0 } else { 1.0 });
    // (a free end has no width: whether it lies within B's)
    let share = [0, 1].map(|k| overlap(&p.bx, &bx, k, t) || (p.lies == Lies::Free && p.at[k] >= bx[k] - t && p.at[k] <= bx[k + 2] + t));
    let (way, router) = ToWhole { style, p, b, bx, mid: bm, begin, stub, half, t, share, to }.lay();
    Some((way?, router))
}

// the way between a point end and a whole shape whose end walks to a connection point on the side it comes
// to (route_walk); the point first
fn walked(style: RouteStyle, p: &Plug, s: &Shape, begin: bool, stub: f64, half: f64) -> Option<(Vec<P>, bool)> {
    let (w, router) = to_whole(style, p, Goal::Whole(s), begin, stub, half)?;
    if s.pts.is_empty() {
        return Some((w, router));
    }
    let d = route_walk::arrival(&w)?;
    let Some(q) = route_walk::one(s, d, p.at) else { return Some((w, router)) };
    let t = tol(&p.bx, &s.bx);
    let e = w[w.len() - 1];
    let w = if (e[0] - q[0]).abs() <= t && (e[1] - q[1]).abs() <= t {
        w
    } else {
        let e = Plug { at: q, dirs: alloc::vec![d], bx: s.bx, lies: Lies::On };
        if begin {
            let mut w = lanes(style, &e, p, stub).into_iter().next()?;
            w.reverse();
            w
        } else {
            lanes(style, p, &e, stub).into_iter().next()?
        }
    };
    let bends = route::bends(&w);
    let right = matches!(style.kind, Kind::RightAngle | Kind::Network);
    Some((w, router && (bends == 0 || (right && bends <= 1))))
}

// the side a way leaves a point inside its shape by, on its way to side `e` of the box b: diagonally up or
// down, unless it comes into the top or bottom facing it; beside each other by the side it comes into
fn leave(style: RouteStyle, a: &B, b: &B, e: usize, free: bool) -> usize {
    let t = tol(a, b);
    let (ma, mb) = (mid(a), mid(b));
    let (level, upright) = (dir(0, mb[0] - ma[0]), dir(1, mb[1] - ma[1]));
    if free {
        // a free end: towards the shape beside (above) it, sideways where it goes round to the far side
        let within = |k: usize| a[k] >= b[k] - t && a[k] <= b[k + 2] + t;
        return match (within(0), within(1)) {
            (true, _) if e == upright => RIGHT,
            (true, _) if e / 2 == 0 && matches!(style.kind, Kind::OrgChart | Kind::Flowchart) => e,
            (true, _) => upright,
            (_, true) => if e == level { UP } else { level },
            _ => if e == upright ^ 1 { level } else { upright },
        };
    }
    match (overlap(a, b, 0, t), overlap(a, b, 1, t)) {
        // simple: a Z into the near side, round the corner into the far one
        (false, false) if style.kind == Kind::Simple => if e == level ^ 1 || e == upright { level } else { upright },
        (true, false) if style.kind == Kind::Simple => upright,
        (false, false) if style.kind == Kind::SimpleVH => upright,
        (false, false) if matches!(style.kind, Kind::OrgChart | Kind::Flowchart) => if style.axis() == 0 && e == level ^ 1 { level } else { upright },
        (true, false) if e == UP && upright == UP => LEFT,
        (true, false) if style.kind != Kind::RightAngle => upright,
        (false, false) => if e == upright ^ 1 { level } else { upright },
        (true, false) => if e / 2 == 0 { e } else { upright },
        (false, true) if e == level ^ 1 || matches!(style.kind, Kind::Flowchart | Kind::Network) => level,
        (false, true) if e / 2 == 1 => e,
        _ => UP,
    }
}

// the way from a point to a free end: straight, else from the side beside A and from above or below where
// the end lies above, below (A shares its x); past a corner from the side, unless one corner does it.  A
// style with an axis first lays its own Z along it
fn to_free(style: RouteStyle, p: &Plug, q: P, stub: f64, half: f64) -> Option<Vec<P>> {
    let (a, b) = (&p.bx, [q[0], q[1], q[0], q[1]]);
    let t = tol(a, &b);
    let m = mid(a);
    let (level, upright) = (dir(0, q[0] - m[0]), dir(1, q[1] - m[1]));
    for &d in &p.dirs {
        if (p.at[1 - d / 2] - q[1 - d / 2]).abs() <= t && (q[d / 2] - p.at[d / 2]) * sign(d) > t {
            return Some(alloc::vec![p.at, q]);
        }
    }
    let within = |k: usize| q[k] >= a[k] - t && q[k] <= a[k + 2] + t;
    let styled = matches!(style.kind, Kind::OrgChart | Kind::Flowchart | Kind::Simple);
    let k = style.axis();
    let dirs = match (within(0), within(1)) {
        (true, _) => [LEFT, RIGHT],
        (_, true) => [UP, DOWN],
        _ if styled => {
            let d = if k == 0 { level } else { upright };
            if p.dirs.contains(&d) {
                return to_whole(style, p, Goal::Inner(q, b), false, stub, half).map(|(w, _)| w);
            }
            if k == 0 { [UP, DOWN] } else { [LEFT, RIGHT] }
        }
        _ if p.dirs == [level] => [UP, DOWN],
        _ => [LEFT, RIGHT],
    };
    let e = Plug { at: q, dirs: dirs.to_vec(), bx: b, lies: Lies::Free };
    lanes(style, p, &e, stub).into_iter().next()
}

// straight and tree: one line between the two ends; into a whole shape in the middle of a side: the one
// facing the point above or below it, else (tree from top to bottom) where the point looks that way, else
// the left or right one.  Straight goes level or upright where it can (the second value then true) and to
// the nearest corner from a point inside
fn line(style: RouteStyle, p: &Plug, b: Option<&Shape>, q: P) -> (P, bool) {
    let Some(s) = b else { return (q, false) };
    let (a, b) = (&p.bx, &s.bx);
    let t = tol(a, b);
    let m = mid(a);
    let (level, upright) = (dir(0, s.mid[0] - m[0]), dir(1, s.mid[1] - m[1]));
    let share = [0, 1].map(|k| overlap(a, b, k, t));
    let into = |d: usize, v: f64| s.side(vec_of(d), v);
    if style.kind == Kind::Straight {
        for d in [level, upright] {
            let k = d / 2;
            let v = p.at[1 - k];
            if !share[k] && p.dirs.contains(&d) && v >= b[1 - k] - t && v <= b[3 - k] + t {
                return (into(d ^ 1, v), true);
            }
        }
        if matches!(p.lies, Lies::Inside | Lies::Free) && !share[0] && !share[1] {
            return ([edge(b, level ^ 1), edge(b, upright ^ 1)], false);
        }
    }
    let tree = style.kind == Kind::Tree && style.axis() == 1 && p.dirs.contains(&upright) && !share[1];
    let d = if (share[0] && !share[1]) || tree { upright } else { level };
    (into(d ^ 1, s.mid[1 - d / 2]), false)
}

/// the way between two ends of which at least one is at a connection point (or free): `shapes` the
/// whole shapes, `a`, `b` the ports of the ends; None: the style has other rules, or an obstacle is in
/// the way (the searches of route_styles::by_ports)
#[allow(clippy::too_many_arguments)]
pub(crate) fn lay(style: RouteStyle, shapes: [Option<&Shape>; 2], a: &Port, b: &Port, boxes: &[B], pass: &[u8], opts: &Opts, half: f64) -> Option<Routed> {
    let stub = opts.clearance;
    let (pa, pb) = (plug(a), plug(b));
    if matches!(style.kind, Kind::Straight | Kind::Tree) {
        let (p, q, level) = match shapes[0] {
            Some(_) => {
                let (p, l) = line(style, &pb, shapes[0], a.at);
                (p, b.at, l)
            }
            None => {
                let (q, l) = line(style, &pa, shapes[1], b.at);
                (a.at, q, l)
            }
        };
        return Some(routed(alloc::vec![p, q], level));
    }
    if style.kind == Kind::CentreToCentre {
        return None;
    }
    let simple = matches!(style.kind, Kind::Simple | Kind::SimpleHV | Kind::SimpleVH);
    let (ob, op) = if simple { (Vec::new(), Vec::new()) } else { others(&pa.bx, &pb.bx, boxes, pass) };
    let clear = |w: &Vec<P>| !blocked(w, &ob, &op);
    let (mut sa, sb) = (stand(&pa), stand(&pb));
    let (mut w, router) = match shapes {
        [None, None] if pb.lies == Lies::Free => (to_free(style, &sa, pb.at, stub, half)?, false),
        [None, None] if pb.lies == Lies::Inside => to_whole(style, &sa, Goal::Inner(pb.at, pb.bx), false, stub, half)?,
        [None, None] => {
            // from a point inside: straight or with one corner, else by the side of leave()
            let inside = matches!(pa.lies, Lies::Inside | Lies::Free);
            let direct = if inside && matches!(style.kind, Kind::RightAngle | Kind::Network) { lanes(style, &sa, &sb, stub).into_iter().find(|w| w.len() <= 3 && clear(w)) } else { None };
            if inside && sb.dirs.len() == 1 {
                sa.dirs = alloc::vec![leave(style, &pa.bx, &pb.bx, sb.dirs[0], pa.lies == Lies::Free)];
            }
            match direct {
                Some(w) => (w, false),
                None => (lanes(style, &sa, &sb, stub).into_iter().find(clear)?, false),
            }
        }
        [None, Some(s)] => walked(style, &sa, s, false, stub, half)?,
        [Some(s), None] => {
            let (mut w, r) = walked(style, &sb, s, true, stub, half)?;
            w.reverse();
            (w, r)
        }
        _ => return None,
    };
    let n = w.len() - 1;
    if sa.at != pa.at && shapes[0].is_none() {
        w[0] = pa.at;
    }
    if sb.at != pb.at && shapes[1].is_none() {
        w[n] = pb.at;
    }
    let w = route::simplify(w);
    clear(&w).then(|| routed(w, router && !simple))
}

#[cfg(test)]
#[path = "route_points_tests.rs"]
mod tests;

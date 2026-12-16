// pflaster -- (GAME2 wave 5, the ground of the town) paving that follows its way: a region of the ground cut along the ways that
// cross it, each piece with UV that run along its way (geom.paving), and the UV of a swept kerb or gutter along its path
// (m.uv_path).
//
// A way is a polyline with half a width.  Its segments end on the bisectors of its bends; a point of a segment has the place s along
// the way and t across it (to its left, seen from above with x to the right and z down the page: t grows towards (d.z, -d.x)).
// Between the two bisectors s runs evenly from one end to the other at every t, so it is the same on both sides of a bend: the rows
// of stones across a street turn with it, a little closer on the inside, as they were laid.
//
// Ways take their ground in the order they are given: at a crossing the first runs through, the others end at its edge.  What no way
// takes goes to the last of them, whatever its width.  Pieces are cut as convex polygons; where a piece's corner lies on the edge of
// another, that edge gets the corner too (no cracks).  Neighbouring segments lie a whole number of repeats of the texture apart:
// nobody sees it, and the simplifier of the detail levels, which moves no point of a seam of the UV, keeps the bends.
//
// Only + - * / and sqrt: the same bits on every target.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use geom::math::{Vec3, sqrt};
use geom::Mesh;

/// a way: its points, half its width (the ground it takes, and as far beyond its ends), whether it goes on straight beyond them
#[derive(Clone, Debug)]
pub struct Way {
    pub pts: Vec<[f64; 2]>,
    pub half: f64,
    pub on: bool,
}

/// the texture on the ground.  UV are metres (the material's tile turns them into repeats): tile: the metres a repeat takes, across and
/// along: metres of the ground a metre of the texture covers across the way and along it (1: as it is; so that three rows just fill
/// a gutter); rows: the texture's u runs across the way (rows of stones from kerb to kerb), else along it
#[derive(Clone, Copy, Debug)]
pub struct Repeat {
    pub tile: f64,
    pub across: f64,
    pub along: f64,
    pub rows: bool,
}

impl Repeat {
    pub const METRES: Repeat = Repeat { tile: 1.0, across: 1.0, along: 1.0, rows: false };

    /// UV of the place (s, t) of a segment that begins at s0 along its way: whole repeats taken off, so that the numbers stay small and
    /// neighbouring segments (k: which one) never meet at the same
    fn uv(&self, [s, t]: [f64; 2], s0: f64, k: f64) -> [f64; 2] {
        let off = (k - geom::math::floor(s0 / self.along / self.tile)) * self.tile;
        let (a, l) = (t / self.across + k * self.tile, s / self.along + off);
        if self.rows { [a, l] } else { [l, a] }
    }
}

fn sub(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn unit(a: [f64; 2]) -> [f64; 2] {
    let l = sqrt(dot(a, a));
    if l > 0.0 { [a[0] / l, a[1] / l] } else { [1.0, 0.0] }
}

/// a segment of a way: its start, its direction, its length, the directions its ends' cuts stand across, its place along the way;
/// whether the way goes on before its start and beyond its end
#[derive(Clone, Copy, Debug)]
struct Segment {
    p: [f64; 2],
    d: [f64; 2],
    len: f64,
    t0: [f64; 2],
    t1: [f64; 2],
    s: f64,
    first: bool,
    last: bool,
}

impl Segment {
    /// left of the direction, seen from above
    fn n(&self) -> [f64; 2] {
        [self.d[1], -self.d[0]]
    }

    /// (s, t) of a point
    fn place(&self, q: [f64; 2]) -> [f64; 2] {
        let r = sub(q, self.p);
        let (x, t) = (dot(r, self.d), dot(r, self.n()));
        // where the line at t crosses the two cuts
        let cut = |c: [f64; 2]| -t * dot(self.n(), c) / dot(self.d, c);
        let (a, b) = (cut(self.t0), self.len + cut(self.t1));
        // (the inside of a bend so sharp that the cuts meet: without them)
        let s = if b - a > 0.05 * self.len { self.len * (x - a) / (b - a) } else { x };
        [self.s + s, t]
    }

    fn end(&self) -> [f64; 2] {
        [self.p[0] + self.d[0] * self.len, self.p[1] + self.d[1] * self.len]
    }

    /// how far a point is from the segment
    fn distance(&self, q: [f64; 2]) -> f64 {
        let r = sub(q, self.p);
        let x = dot(r, self.d).clamp(0.0, self.len);
        let e = [r[0] - self.d[0] * x, r[1] - self.d[1] * x];
        sqrt(dot(e, e))
    }
}

/// a polyline's segments (points closer than a millimetre to the one before left out)
fn segments(pts: &[[f64; 2]]) -> Vec<Segment> {
    let mut p: Vec<[f64; 2]> = Vec::new();
    for &q in pts {
        if p.last().is_none_or(|&l| dot(sub(q, l), sub(q, l)) > 1e-6) {
            p.push(q);
        }
    }
    let mut out: Vec<Segment> = Vec::new();
    let mut s = 0.0;
    for w in p.windows(2) {
        let e = sub(w[1], w[0]);
        let len = sqrt(dot(e, e));
        let d = [e[0] / len, e[1] / len];
        out.push(Segment { p: w[0], d, len, t0: d, t1: d, s, first: out.is_empty(), last: false });
        s += len;
    }
    for k in 1..out.len() {
        let (a, b) = (out[k - 1].d, out[k].d);
        let m = [a[0] + b[0], a[1] + b[1]];
        // (a way that turns back on itself: each half its own end)
        if dot(m, m) > 0.05 {
            out[k - 1].t1 = unit(m);
            out[k].t0 = unit(m);
        }
    }
    if let Some(l) = out.last_mut() {
        l.last = true;
    }
    out.iter().flat_map(strips).collect()
}

/// the rows turn from one end's cut to the other's by at most so much in one piece (the tangent: 2 degrees)
const TURN: f64 = 0.035;

/// a segment whose ends are cut at different angles in strips: a triangle has its UV in straight, even rows, so one that reached from
/// end to end would turn all at once at its neighbour's edge
fn strips(g: &Segment) -> Vec<Segment> {
    let slope = |c: [f64; 2]| dot(g.n(), c) / dot(g.d, c);
    let (a, b) = (slope(g.t0), slope(g.t1));
    let n = ((geom::math::abs(b - a) / TURN) as usize + 1).min(16);
    (0..n).map(|i| {
        let (f0, f1) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
        let c = |f: f64| { let t = a + (b - a) * f; let n = g.n(); unit([g.d[0] + n[0] * t, g.d[1] + n[1] * t]) };
        Segment { p: [g.p[0] + g.d[0] * g.len * f0, g.p[1] + g.d[1] * g.len * f0], d: g.d, len: g.len / n as f64, t0: if i == 0 { g.t0 } else { c(f0) },
                  t1: if i + 1 == n { g.t1 } else { c(f1) }, s: g.s + g.len * f0, first: g.first && i == 0, last: g.last && i + 1 == n }
    }).collect()
}

type Poly = Vec<[f64; 2]>;

fn area(p: &Poly) -> f64 {
    let mut a = 0.0;
    for i in 0..p.len() {
        let (b, c) = (p[i], p[(i + 1) % p.len()]);
        a += b[0] * c[1] - c[0] * b[1];
    }
    0.5 * a
}

/// smaller pieces are dropped (m2)
const CRUMB: f64 = 1e-9;
/// a corner this near a cut lies on it (m): no piece thinner than this comes of a cut.  (A piece a hair wide and metres long has its
/// UV from three corners in almost one line: single pixels along it showed another place of the texture)
const ON: f64 = 1e-2;
/// corners this near each other are one, a corner this near another piece's edge goes into it, and a piece no higher than this is
/// dropped: its neighbours take its corners into their edges and close over it
const THIN: f64 = 1.2e-2;

/// a convex polygon cut by the line through p across m: (what lies where dot(q - p, m) >= 0, the rest)
fn cut(q: &Poly, p: [f64; 2], m: [f64; 2]) -> (Option<Poly>, Option<Poly>) {
    let h: Vec<f64> = q.iter().map(|&c| dot(sub(c, p), m)).collect();
    if h.iter().all(|&v| v >= -ON) {
        return (Some(q.clone()), None);
    }
    if h.iter().all(|&v| v <= ON) {
        return (None, Some(q.clone()));
    }
    let (mut a, mut b): (Poly, Poly) = (Vec::new(), Vec::new());
    for i in 0..q.len() {
        let j = (i + 1) % q.len();
        if h[i] >= -ON {
            a.push(q[i]);
        }
        if h[i] <= ON {
            b.push(q[i]);
        }
        if (h[i] > ON && h[j] < -ON) || (h[i] < -ON && h[j] > ON) {
            // (from the same end whichever way the edge runs: its neighbour gets the same point)
            let (u, v, hu, hv) = if (q[i][0], q[i][1]) < (q[j][0], q[j][1]) { (q[i], q[j], h[i], h[j]) } else { (q[j], q[i], h[j], h[i]) };
            let k = hu / (hu - hv);
            let c = [u[0] + (v[0] - u[0]) * k, u[1] + (v[1] - u[1]) * k];
            a.push(c);
            b.push(c);
        }
    }
    let keep = |p: Poly| if p.len() >= 3 && geom::math::abs(area(&p)) > CRUMB { Some(p) } else { None };
    (keep(a), keep(b))
}

fn bounds(p: &[[f64; 2]]) -> [f64; 4] {
    p.iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, q| [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[0]), b[3].max(q[1])])
}

/// a finished piece: its corners, the segment its UV follow, whole repeats they lie apart from the neighbours'
struct Piece {
    p: Poly,
    seg: Segment,
    off: f64,
}

/// the region's triangles (any winding) paved by the ways, the top at y: one mesh facing up with UV.  without: ways whose ground stays
/// out (another stone lies there); only: nothing beyond the ways' own ground
pub fn pave(tris: &[[[f64; 2]; 3]], ways: &[Way], y: f64, rep: Repeat, without: &[Way], only: bool) -> Mesh {
    let mut left: Vec<Poly> = tris.iter().map(|t| t.to_vec()).collect();
    let mut done: Vec<Piece> = Vec::new();
    for w in without {
        left = take(left, 0, w, &mut Vec::new());
    }
    for (wi, w) in ways.iter().enumerate() {
        left = take(left, wi, w, &mut done);
    }
    // what no way took: the last one's nearest segment
    if let (Some(w), false) = (ways.last(), only) {
        let segs = segments(&w.pts);
        for p in left {
            let c = p.iter().fold([0.0, 0.0], |a, q| [a[0] + q[0] / p.len() as f64, a[1] + q[1] / p.len() as f64]);
            let near = segs.iter().min_by(|a, b| a.distance(c).total_cmp(&b.distance(c)));
            if let Some(g) = near {
                done.push(Piece { p, seg: *g, off: 8.0 });
            }
        }
    }
    mesh(done, tris, y, rep)
}

/// way number wi takes its ground out of the polygons into `done` -> what it leaves
fn take(mut left: Vec<Poly>, wi: usize, w: &Way, done: &mut Vec<Piece>) -> Vec<Poly> {
    for (k, g) in segments(&w.pts).iter().enumerate() {
        // the corridor's corners (beyond its ends as far as it may go), to pass the rest by quickly
        let far = if w.on { 1e5 } else { w.half };
        let n = g.n();
        let (a, b) = (if g.first { far } else { w.half }, if g.last { far } else { w.half });
        let e = g.end();
        let corner = |q: [f64; 2], u: f64, v: f64| [q[0] + g.d[0] * u + n[0] * v, q[1] + g.d[1] * u + n[1] * v];
        let bb = bounds(&[corner(g.p, -a, w.half), corner(g.p, -a, -w.half), corner(e, b, w.half), corner(e, b, -w.half)]);
        let mut rest: Vec<Poly> = Vec::with_capacity(left.len());
        for q in left {
            let r = bounds(&q);
            if r[0] > bb[2] || r[2] < bb[0] || r[1] > bb[3] || r[3] < bb[1] {
                rest.push(q);
                continue;
            }
            let mut cuts: Vec<([f64; 2], [f64; 2])> = vec![(corner(g.p, 0.0, w.half), [-n[0], -n[1]]), (corner(g.p, 0.0, -w.half), n)];
            if !(g.first && w.on) {
                cuts.push((if g.first { corner(g.p, -far, 0.0) } else { g.p }, g.t0));
            }
            if !(g.last && w.on) {
                cuts.push((if g.last { corner(e, far, 0.0) } else { e }, [-g.t1[0], -g.t1[1]]));
            }
            let mut inside = Some(q.clone());
            let mut outside: Vec<Poly> = Vec::new();
            for (p, m) in cuts {
                let Some(i) = inside else { break };
                let (x, o) = cut(&i, p, m);
                outside.extend(o);
                inside = x;
            }
            match inside {
                Some(p) => {
                    rest.append(&mut outside);
                    // (a repeat apart from the segments before and after it, more from the other ways')
                    done.push(Piece { p, seg: *g, off: (k % 2 + (wi % 4) * 2) as f64 });
                }
                // (nothing of it is here: as it was, not in pieces)
                None => rest.push(q),
            }
        }
        left = rest;
    }
    left
}

/// the side of the squares points are kept by (metres)
const SQUARE: f64 = 0.5;

fn at(v: f64) -> i64 {
    geom::math::floor(v / SQUARE) as i64
}

/// points that stand for all others within THIN of them, by squares
#[derive(Default)]
struct Corners(BTreeMap<(i64, i64), Vec<[f64; 2]>>);

impl Corners {
    /// the nearest one within THIN of c
    fn near(&self, c: [f64; 2]) -> Option<[f64; 2]> {
        let mut best: Option<(f64, [f64; 2])> = None;
        for x in at(c[0] - THIN)..=at(c[0] + THIN) {
            for z in at(c[1] - THIN)..=at(c[1] + THIN) {
                for &p in self.0.get(&(x, z)).into_iter().flatten() {
                    let d = dot(sub(p, c), sub(p, c));
                    if d < THIN * THIN && best.is_none_or(|b| d < b.0) {
                        best = Some((d, p));
                    }
                }
            }
        }
        best.map(|b| b.1)
    }

    fn put(&mut self, c: [f64; 2]) {
        let l = self.0.entry((at(c[0]), at(c[1]))).or_default();
        if !l.contains(&c) {
            l.push(c);
        }
    }
}

/// two pieces that share the edge between corner i and the next of `a` as one, when that is convex still (5 mm)
fn join(a: &Poly, i: usize, b: &Poly) -> Option<Poly> {
    let (p, q) = (a[i], a[(i + 1) % a.len()]);
    let j = (0..b.len()).find(|&j| b[j] == q && b[(j + 1) % b.len()] == p)?;
    let mut r: Poly = (0..a.len()).map(|k| a[(i + 1 + k) % a.len()]).collect();
    r.extend((2..b.len()).map(|k| b[(j + k) % b.len()]));
    // an edge there and back (they shared more than one)
    while let Some(k) = (0..r.len()).find(|&k| r.len() > 2 && r[(k + r.len() - 1) % r.len()] == r[(k + 1) % r.len()]) {
        let n = r.len();
        let next = (k + 1) % n;
        r.remove(k.max(next));
        r.remove(k.min(next));
    }
    let n = r.len();
    let turn = if area(&r) > 0.0 { 1.0 } else { -1.0 };
    // (every corner inside every edge, not only each inside its two neighbours' line: where an outline has two points a few
    // millimetres apart, each step of an inward corner is small)
    let convex = n >= 3 && (0..n).all(|k| {
        let (o, e) = (r[k], sub(r[(k + 1) % n], r[k]));
        let l = sqrt(dot(e, e));
        l < 2.0 * THIN || r.iter().all(|&c| { let m = sub(c, o); turn * (e[0] * m[1] - e[1] * m[0]) >= -5e-3 * l })
    });
    convex.then_some(r)
}

/// the pieces of each strip joined into as few convex ones as they go together: the rows of a strip turn a little, a triangle has its UV
/// in straight rows, so a long thin one between two others would show a seam
fn joined(pieces: Vec<Piece>) -> Vec<Piece> {
    let key = |p: &Piece| (p.off.to_bits(), p.seg.s.to_bits(), p.seg.p[0].to_bits(), p.seg.p[1].to_bits());
    let mut strips: BTreeMap<(u64, u64, u64, u64), Vec<Piece>> = BTreeMap::new();
    for p in pieces {
        strips.entry(key(&p)).or_default().push(p);
    }
    let mut out = Vec::new();
    for (_, mut l) in strips {
        'again: loop {
            for i in 0..l.len() {
                for j in i + 1..l.len() {
                    let one = (0..l[i].p.len()).find_map(|e| join(&l[i].p, e, &l[j].p));
                    if let Some(p) = one {
                        l[i].p = p;
                        l.remove(j);
                        continue 'again;
                    }
                }
            }
            break;
        }
        out.append(&mut l);
    }
    out
}

/// the pieces as one mesh: corners on another piece's edge put into that edge, a fan around each piece's middle.  tris: the region's
/// triangles, whose corners stay where they are (a neighbouring cell's ground has the same)
fn mesh(mut pieces: Vec<Piece>, tris: &[[[f64; 2]; 3]], y: f64, rep: Repeat) -> Mesh {
    let mut corners = Corners::default();
    tris.iter().flatten().for_each(|&c| corners.put(c));
    let mut all: Poly = pieces.iter().flat_map(|q| q.p.iter().copied()).collect();
    all.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    for c in all {
        if corners.near(c).is_none() {
            corners.put(c);
        }
    }
    for q in pieces.iter_mut() {
        for c in q.p.iter_mut() {
            *c = corners.near(*c).unwrap_or(*c);
        }
        q.p.dedup_by(|a, b| a == b);
        while q.p.len() > 1 && q.p.first() == q.p.last() {
            q.p.pop();
        }
    }
    pieces.retain(|q| q.p.len() >= 3 && geom::math::abs(area(&q.p)) > CRUMB);
    let mut pieces = joined(pieces);
    // thin pieces go before the corners are put into edges
    let thin = |p: &Poly| {
        let n = p.len();
        n < 3 || (0..n).any(|i| {
            let (a, e) = (p[i], sub(p[(i + 1) % n], p[i]));
            let l = sqrt(dot(e, e));
            p.iter().all(|&c| { let r = sub(c, a); geom::math::abs(r[0] * e[1] - r[1] * e[0]) <= THIN * l })
        })
    };
    pieces.retain(|q| !thin(&q.p));
    let mut pts: Vec<(i64, i64, [f64; 2])> = Vec::new();
    for q in &pieces {
        for &c in &q.p {
            pts.push((at(c[0]), at(c[1]), c));
        }
    }
    pts.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then(a.2[0].total_cmp(&b.2[0])).then(a.2[1].total_cmp(&b.2[1])));
    pts.dedup_by(|a, b| a.2 == b.2);
    let find = |pts: &[(i64, i64, [f64; 2])], x: i64, z: i64| (pts.partition_point(|p| (p.0, p.1) < (x, z)), pts.partition_point(|p| (p.0, p.1) <= (x, z)));
    let mut m = Mesh::new();
    for q in &pieces {
        if q.p.len() < 3 || geom::math::abs(area(&q.p)) < CRUMB {
            continue;
        }
        let mut ring: Poly = Vec::new();
        for i in 0..q.p.len() {
            let (a, b) = (q.p[i], q.p[(i + 1) % q.p.len()]);
            ring.push(a);
            let e = sub(b, a);
            let l2 = dot(e, e);
            let l = sqrt(l2);
            if l < 1e-4 {
                continue;
            }
            // the corners of others on this edge, from a to b
            let mut on: Vec<(f64, [f64; 2])> = Vec::new();
            let steps = (l / SQUARE) as i64 + 1;
            let mut seen: BTreeSet<(i64, i64)> = BTreeSet::new();
            for s in 0..=steps {
                let c = [a[0] + e[0] * s as f64 / steps as f64, a[1] + e[1] * s as f64 / steps as f64];
                for (x, z) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))).map(|(x, z)| (at(c[0]) + x, at(c[1]) + z)) {
                    if !seen.insert((x, z)) {
                        continue;
                    }
                    let (i0, i1) = find(&pts, x, z);
                    for p in &pts[i0..i1] {
                        let r = sub(p.2, a);
                        let k = dot(r, e) / l2;
                        let off = geom::math::abs(r[0] * e[1] - r[1] * e[0]) / l;
                        if off < THIN && k * l > 1e-4 && (1.0 - k) * l > 1e-4 {
                            on.push((k, p.2));
                        }
                    }
                }
            }
            on.sort_by(|a, b| a.0.total_cmp(&b.0));
            on.dedup_by(|a, b| a.1 == b.1);
            ring.extend(on.into_iter().map(|o| o.1));
        }
        // facing up: x to the right, z towards the eye: a ring of positive area in (x, z) runs the other way round
        if area(&ring) > 0.0 {
            ring.reverse();
        }
        let uv = |c: [f64; 2]| rep.uv(q.seg.place(c), q.seg.s, q.off);
        let base = m.positions.len() as u32;
        let mut put = |c: [f64; 2]| {
            m.positions.push(Vec3::new(c[0], y, c[1]));
            m.normals.push(Vec3::new(0.0, 1.0, 0.0));
            m.uvs.push(uv(c));
        };
        let n = ring.len();
        if n == 3 {
            ring.iter().for_each(|&c| put(c));
            m.indices.extend([base, base + 1, base + 2]);
        } else {
            let mid = ring.iter().fold([0.0, 0.0], |a, c| [a[0] + c[0] / n as f64, a[1] + c[1] / n as f64]);
            put(mid);
            ring.iter().for_each(|&c| put(c));
            for i in 0..n {
                // (a neighbour's corner a few millimetres inside the edge it was put into may turn a sliver of the fan over: its
                // place is covered by the triangles beside it)
                let (a, b) = (sub(ring[i], mid), sub(ring[(i + 1) % n], mid));
                if b[0] * a[1] - a[0] * b[1] > 2e-6 {
                    m.indices.extend([base, base + 1 + i as u32, base + 1 + ((i + 1) % n) as u32]);
                }
            }
        }
    }
    share(&mut m);
    single(&mut m);
    m
}

/// every edge between two triangles at most, and these on its two sides: where corners put into edges let slivers lie over each other,
/// the larger triangle stays
fn single(m: &mut Mesh) {
    let n = m.triangle_count();
    let size = |t: usize| { let [a, b, c] = m.corners(t); (b - a).cross(c - a).y };
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| size(b).total_cmp(&size(a)).then(a.cmp(&b)));
    let mut taken: BTreeSet<(u32, u32)> = BTreeSet::new();
    let mut keep = vec![false; n];
    for t in order {
        let p = m.triangle(t).map(|i| m.points[i as usize]);
        let edges = [(p[0], p[1]), (p[1], p[2]), (p[2], p[0])];
        if edges.iter().all(|e| !taken.contains(e)) {
            taken.extend(edges);
            keep[t] = true;
        }
    }
    // (a sliver that hangs on no other triangle lies over them)
    let loose = |t: usize| {
        let p = m.triangle(t).map(|i| m.points[i as usize]);
        let [a, b, c] = m.corners(t);
        let l2 = [b - a, c - b, a - c].iter().map(|e| e.dot(*e)).fold(0.0, f64::max);
        n > 1 && size(t) < 0.03 * sqrt(l2) && [(p[1], p[0]), (p[2], p[1]), (p[0], p[2])].iter().all(|e| !taken.contains(e))
    };
    m.indices = (0..n).filter(|&t| keep[t] && !loose(t)).flat_map(|t| m.triangle(t)).collect();
}

/// vertices of one place with one UV become one (what the simplifier takes for one surface), vertices of one place one point
fn share(m: &mut Mesh) {
    let n = m.positions.len();
    let key = |i: usize| (m.positions[i].x.to_bits(), m.positions[i].z.to_bits());
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| key(a).cmp(&key(b)).then(m.uvs[a][0].total_cmp(&m.uvs[b][0])).then(m.uvs[a][1].total_cmp(&m.uvs[b][1])).then(a.cmp(&b)));
    let mut to = vec![0u32; n];
    let mut point = vec![0u32; n];
    let (mut pts, mut first) = (0u32, usize::MAX);
    for (k, &i) in order.iter().enumerate() {
        let new = k == 0 || key(order[k - 1]) != key(i);
        if new {
            pts += 1;
        }
        point[i] = pts - 1;
        let alike = !new && first != usize::MAX && {
            let (a, b) = (m.uvs[first], m.uvs[i]);
            geom::math::abs(a[0] - b[0]) < 1e-6 && geom::math::abs(a[1] - b[1]) < 1e-6
        };
        if !alike {
            first = i;
        }
        to[i] = first as u32;
    }
    // the kept vertices in their old order
    let mut place = vec![u32::MAX; n];
    let mut out = Mesh::new();
    let mut seen = vec![u32::MAX; pts as usize];
    let mut points = 0;
    for i in 0..n {
        if to[i] as usize == i {
            place[i] = out.positions.len() as u32;
            out.positions.push(m.positions[i]);
            out.normals.push(m.normals[i]);
            out.uvs.push(m.uvs[i]);
            let p = point[i] as usize;
            if seen[p] == u32::MAX {
                seen[p] = points;
                points += 1;
            }
            out.points.push(seen[p]);
        }
    }
    for t in m.indices.chunks_exact(3) {
        let q = [0, 1, 2].map(|k| place[to[t[k] as usize] as usize]);
        if q[0] != q[1] && q[1] != q[2] && q[0] != q[2] {
            out.indices.extend(q);
        }
    }
    *m = out;
}

/// a mesh swept along a path (a kerb, a gutter): UV along the path and around the profile.  Faces that look up or down take the
/// distance across the path, the others their height, so that a stone's top goes over into its front (`turn`: where, in the
/// distance across).  rows: the texture's u runs along the path (else its v)
pub fn along(m: &Mesh, path: &[[f64; 2]], rep: Repeat, turn: f64) -> Mesh {
    let segs = segments(path);
    let mut out = Mesh::new();
    if segs.is_empty() {
        return m.clone();
    }
    let normals = if m.normals.len() == m.positions.len() { m.normals.clone() } else { vec![Vec3::ZERO; m.positions.len()] };
    for t in 0..m.triangle_count() {
        let [a, b, c] = m.corners(t);
        let mid = [(a.x + b.x + c.x) / 3.0, (a.z + b.z + c.z) / 3.0];
        let Some((k, g)) = segs.iter().enumerate().min_by(|x, y| x.1.distance(mid).total_cmp(&y.1.distance(mid))) else { continue };
        let n = (b - a).cross(c - a);
        let l = sqrt(n.dot(n));
        let flat = l > 0.0 && geom::math::abs(n.y / l) > 0.7;
        let base = out.positions.len() as u32;
        for (q, i) in [a, b, c].into_iter().zip(m.triangle(t)) {
            let [s, x] = g.place([q.x, q.z]);
            out.positions.push(q);
            out.normals.push(normals[i as usize]);
            out.uvs.push(rep.uv([s, if flat { x } else { turn + q.y }], g.s, (k % 2) as f64));
            out.points.push(m.points[i as usize]);
        }
        out.indices.extend([base, base + 1, base + 2]);
    }
    out
}

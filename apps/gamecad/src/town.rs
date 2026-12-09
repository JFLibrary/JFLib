// town -- (GC6, docs/GAMECAD.md "Stand GC6") what game 2's town takes from the plan besides the plan itself, derived
// here so that GameCAD stays the one place where the town is edited and the town's scripts (apps/game2/content/stadt)
// only build:
//
//   lots        per parcel the plots of its houses: rectangles at its front that fit in it (the front line through the
//               innermost point of its front run, as wide as the parcel allows down to LOT_DEPTH; wider than HOUSE_MAX
//               split in equal plots), how deep each may go, what lies at its sides (another house, a street: a corner,
//               or nothing), and its house number at its way (odd on the left of the way's direction, even on the
//               right; around a square one after the other)
//   hamlets     (wave 5 of game 2) the other places with plots: each group of parcels with plots outside the town's
//               cells (their boxes within HAMLET_GAP m of each other), TOWN_MARGIN m around it, cut to whole cells; their
//               cells get ground, lines and trees like the town's
//   ground      the ground of the town's cells of CELL m (game 2's cells), each a list of areas by kind: "road" (the
//               carriageways of the streets, 15 cm below the pavements), "plaza" (a square a street opens onto, inside
//               its pavement of SQUARE_WALK m along its edge; as low as the roads), "walk" (pavements of streets and
//               squares), "lane", "path", "yard" (the blocks: the land the houses stand on), "green", "rail", "water",
//               "land" (the rest); the areas of one cell do not overlap and fill it
//   lines       per cell the kerbs (where a road or plaza meets anything else, not water; the road on the left of the
//               line's direction seen from above) and the banks (the edge of water; the water on the left)
//   poles       the tram's poles every POLE_STEP m on a pavement next to the track (or on the square), each with the
//               point of the track its arm reaches; and per stop the place of its sign
//   trees       the trees of the plan's points and, scattered, of its parks, gardens and cemeteries in the town
//   grounds     per point the ground it stands on (its height in the town: a road or plaza is lower)
//
// Plan coordinates here (x east, y north); the export turns them into game 2's [x, z].  Deterministic like the rest:
// lib/geom's region and plan, + - * / and the square root, no unordered containers.

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use geom::plan::{Line, Network, Options};
use geom::region::{self, Contour, FillRule, Operand};

use crate::checks::{self, Fronts};
use crate::derive::Geometry;
use crate::geo::{self, P, add, dist, dot, left, lerp, mul, sub};
use crate::model::*;

pub fn fl(x: f64) -> f64 {
    geom::math::floor(x)
}

/// game 2's cells (metres), with corners at multiples of it (lib/game cells)
pub const CELL: f64 = 128.0;
/// the pavement along a square's edge where a street opens onto it (metres)
pub const SQUARE_WALK: f64 = 2.5;
/// the narrowest and the widest house of the town's grammar (apps/game2/content/stadt/haus.jfs: 4.5 to 14.5 m), and
/// the width a plot is first fitted for (one window beside the door at least)
pub const HOUSE_MIN: f64 = 4.6;
pub const HOUSE_MAX: f64 = 14.5;
pub const HOUSE_USUAL: f64 = 5.4;
/// the depth a plot is fitted for (the deepest house of the grammar) and the shallowest plot
pub const LOT_DEPTH: f64 = 11.5;
pub const LOT_MIN_DEPTH: f64 = 6.0;
/// plots whose corners are this near face each other across a gap (a house beside), else the side is free
pub const NEIGHBOUR_GAP: f64 = 2.5;
/// a plot's side this near another plot has a house beside it
pub const SIDE_GAP: f64 = 1.2;
/// a plot's corner this near a special building's ring has it as a neighbour
pub const SPECIAL_GAP: f64 = 1.0;
/// the tram's poles: this far apart along the line, this far behind the kerb
pub const POLE_STEP: f64 = 30.0;
pub const POLE_BACK: f64 = 0.5;
/// the town reaches this far beyond its parcels and special buildings (metres) before it is cut to whole cells
pub const TOWN_MARGIN: f64 = 24.0;
/// parcels with plots outside the town whose boxes come this near belong to one hamlet (metres)
pub const HAMLET_GAP: f64 = 100.0;

/// what lies at a side of a plot
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    House,
    Corner,
    Free,
}

impl Side {
    pub fn token(self) -> &'static str {
        match self {
            Side::House => "house",
            Side::Corner => "corner",
            Side::Free => "free",
        }
    }
}

/// the plot of a house: its front from a to b (the parcel on the left seen from above: a is on the left seen from the
/// street), how deep it may reach, its sides, its way and number
#[derive(Clone, Debug)]
pub struct Lot {
    pub parcel: u32,
    pub a: P,
    pub b: P,
    pub depth: f64,
    pub left: Side,
    pub right: Side,
    pub way: u32,
    pub number: u32,
}

#[derive(Clone, Debug)]
pub struct Area {
    pub cell: [i64; 2],
    pub kind: &'static str,
    pub surface: &'static str,
    pub rings: Vec<Vec<P>>,
}

#[derive(Clone, Debug)]
pub struct Edge {
    pub cell: [i64; 2],
    pub kind: &'static str,
    pub pts: Vec<P>,
    pub closed: bool,
}

#[derive(Clone, Debug)]
pub struct Pole {
    pub at: P,
    pub to: P,
    pub line: u32,
    /// how far the houses are (the yards' edge, at most 3 m): nearer than 1.5 m the town builds a shorter pole
    pub house: f64,
}

#[derive(Clone, Debug)]
pub struct Tree {
    pub at: P,
    pub kind: &'static str,
    pub seed: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Town {
    /// per parcel id its plots
    pub lots: BTreeMap<u32, Vec<Lot>>,
    /// the parcels too narrow for a house (their front less than HOUSE_MIN wide in the plot)
    pub narrow: Vec<u32>,
    /// the town's cells, game 2's ids (x / CELL, z / CELL, z = -y): i0, k0, i1, k1, both ends included
    pub cells: [i64; 4],
    /// (game 2, wave 5) the hamlets' cells, each like `cells` (none of them overlaps the town's)
    pub hamlets: Vec<[i64; 4]>,
    pub ground: Vec<Area>,
    pub lines: Vec<Edge>,
    pub poles: Vec<Pole>,
    /// per stop (point id) the place of its sign
    pub signs: BTreeMap<u32, P>,
    pub trees: Vec<Tree>,
    /// per point id the kind of ground it stands on
    pub grounds: BTreeMap<u32, &'static str>,
    /// per parcel its front run: the points of its edges along its way, in the ring's order (the parcel on the left)
    pub runs: BTreeMap<u32, Vec<P>>,
}

// ---------------------------------------------------------------- regions

type Rings = Vec<Vec<P>>;

fn rings(r: Result<Vec<Contour>, geom::Error>) -> Rings {
    r.map(|v| v.into_iter().map(|c| c.points).collect()).unwrap_or_default()
}

fn union(a: Rings) -> Rings {
    if a.is_empty() {
        return a;
    }
    rings(region::union(&[Operand::closed(a)], FillRule::NonZero))
}

fn minus(a: Rings, b: &Rings) -> Rings {
    if a.is_empty() || b.is_empty() {
        return a;
    }
    rings(region::difference(&[Operand::closed(a), Operand::closed(b.clone())], FillRule::NonZero))
}

fn bbox(r: &[P]) -> [f64; 4] {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for q in r {
        b = [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[0]), b[3].max(q[1])];
    }
    b
}

fn meet(a: [f64; 4], b: [f64; 4]) -> bool {
    a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
}

/// the rings of an area near a box (a ring away from it cannot change what lies in the box)
fn near(r: &Rings, b: [f64; 4]) -> Rings {
    r.iter().filter(|x| meet(bbox(x), b)).cloned().collect()
}

/// an area for point queries: its rings with their boxes, even-odd
struct Where {
    rings: Vec<(Vec<P>, [f64; 4])>,
}

impl Where {
    fn new(r: &Rings) -> Where {
        Where { rings: r.iter().map(|x| (x.clone(), bbox(x))).collect() }
    }

    fn has(&self, p: P) -> bool {
        let mut c = false;
        for (r, b) in &self.rings {
            if p[0] >= b[0] && p[0] <= b[2] && p[1] >= b[1] && p[1] <= b[3] && geo::inside(p, r) {
                c = !c;
            }
        }
        c
    }

    /// the distance from p to the area's edge
    fn edge_dist(&self, p: P, reach: f64) -> f64 {
        let mut d = f64::MAX;
        for (r, b) in &self.rings {
            if p[0] < b[0] - reach || p[0] > b[2] + reach || p[1] < b[1] - reach || p[1] > b[3] + reach {
                continue;
            }
            for i in 0..r.len() {
                d = d.min(geo::dist_seg(p, r[i], r[(i + 1) % r.len()]));
            }
        }
        d
    }
}

fn ccw(r: &[P]) -> Vec<P> {
    let mut v = r.to_vec();
    if geo::area2(&v) < 0.0 {
        v.reverse();
    }
    v
}

/// the outline of a band along a ring (a square's pavement): lib/geom's street area of one closed line
fn ring_band(r: &[P], width: f64) -> Rings {
    Network::build(&[Line::new(ccw(r), width).ring()], &Options::default()).and_then(|n| n.streets()).and_then(|s| s.outline()).unwrap_or_default()
}

// ---------------------------------------------------------------- the whole

/// what the town takes from a plan (None: lib/geom refused the plan's ways)
pub fn town(p: &Plan) -> Option<Town> {
    let g = crate::derive::geometry(p)?;
    let f = checks::street_fronts(p, &g);
    let mut t = Town::default();
    lots(p, &f, &mut t);
    let gr = grounds(p, &g);
    t.cells = town_cells(p);
    t.hamlets = hamlet_cells(p, &t);
    cut(&gr, &mut t);
    for it in p.of(Kind::Point) {
        t.grounds.insert(it.id, gr.kind_at(it.pts[0]));
    }
    poles(p, &gr, &mut t);
    trees(p, &gr, &mut t);
    Some(t)
}

/// the cells the town covers: its parcels, special buildings (not the far chapel and estate) and squares among them,
/// TOWN_MARGIN m around them
fn town_cells(p: &Plan) -> [i64; 4] {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut grow = |r: &[P]| {
        let x = bbox(r);
        b = [b[0].min(x[0]), b[1].min(x[1]), b[2].max(x[2]), b[3].max(x[3])];
    };
    for it in p.of(Kind::Parcel).filter(|i| i.derived) {
        grow(&it.pts);
    }
    for it in p.of(Kind::Special).filter(|i| !matches!(i.sub_token(), "chapel" | "estate")) {
        grow(&it.pts);
    }
    if b[0] > b[2] {
        return [0, 0, -1, -1];
    }
    let fl = |v: f64| {
        let q = v / CELL;
        let i = q as i64;
        if (i as f64) > q { i - 1 } else { i }
    };
    let m = TOWN_MARGIN;
    // game z = -y: the cell rows from the north edge (k0) to the south edge
    [fl(b[0] - m), fl(-(b[3] + m)), fl(b[2] + m), fl(-(b[1] - m))]
}

/// the cell of a coordinate (game 2's ids: floor(v / CELL))
fn cell_of(v: f64) -> i64 {
    let q = v / CELL;
    let i = q as i64;
    if (i as f64) > q { i - 1 } else { i }
}

/// (game 2, wave 5) the hamlets: the parcels with plots whose box lies outside the town's cells, grouped (boxes within
/// HAMLET_GAP of each other, in the order of the plan), each group's box TOWN_MARGIN m around cut to whole cells; a
/// group whose cells would overlap the town's (or an earlier group's) is left out
fn hamlet_cells(p: &Plan, t: &Town) -> Vec<[i64; 4]> {
    let [i0, k0, i1, k1] = t.cells;
    let in_town = |b: [f64; 4]| {
        let (x, z) = (0.5 * (b[0] + b[2]), -0.5 * (b[1] + b[3]));
        x >= i0 as f64 * CELL && x < (i1 + 1) as f64 * CELL && z >= k0 as f64 * CELL && z < (k1 + 1) as f64 * CELL
    };
    let mut groups: Vec<[f64; 4]> = Vec::new();
    for it in p.of(Kind::Parcel) {
        if t.lots.get(&it.id).is_none_or(|v| v.is_empty()) || it.pts.len() < 3 {
            continue;
        }
        let b = bbox(&it.pts);
        if in_town(b) {
            continue;
        }
        let g = HAMLET_GAP;
        match groups.iter_mut().find(|q| b[0] <= q[2] + g && q[0] <= b[2] + g && b[1] <= q[3] + g && q[1] <= b[3] + g) {
            Some(q) => *q = [q[0].min(b[0]), q[1].min(b[1]), q[2].max(b[2]), q[3].max(b[3])],
            None => groups.push(b),
        }
    }
    let mut out: Vec<[i64; 4]> = Vec::new();
    let m = TOWN_MARGIN;
    for b in groups {
        let c = [cell_of(b[0] - m), cell_of(-(b[3] + m)), cell_of(b[2] + m), cell_of(-(b[1] - m))];
        let meets = |o: [i64; 4]| c[0] <= o[2] && o[0] <= c[2] && c[1] <= o[3] && o[1] <= c[3];
        if !meets(t.cells) && out.iter().all(|o| !meets(*o)) {
            out.push(c);
        }
    }
    out
}

/// the blocks of cells that get ground: the town's, then the hamlets'
pub fn cell_blocks(t: &Town) -> Vec<[i64; 4]> {
    let mut v = alloc::vec![t.cells];
    v.extend(t.hamlets.iter().copied());
    v
}

/// whether a plan point (x, y) lies in one of the cells that get ground
fn in_cells(t: &Town, q: P) -> bool {
    let (x, z) = (q[0], -q[1]);
    cell_blocks(t).iter().any(|c| x >= c[0] as f64 * CELL && x < (c[2] + 1) as f64 * CELL && z >= c[1] as f64 * CELL && z < (c[3] + 1) as f64 * CELL)
}

// ---------------------------------------------------------------- plots

/// the run of edges along one way that holds edge e: (its first edge, the number of edges)
fn run(edges: &[(u32, f64)], e: usize) -> (usize, usize) {
    let n = edges.len();
    let id = edges[e].0;
    let mut first = e;
    let mut count = 1;
    while count < n && edges[(first + n - 1) % n].0 == id {
        first = (first + n - 1) % n;
        count += 1;
    }
    let mut last = e;
    while count < n && edges[(last + 1) % n].0 == id {
        last = (last + 1) % n;
        count += 1;
    }
    (first, count)
}

/// the widest interval of x about xm over which nothing of the ring (in the plot's frame: x along the front, y into the
/// parcel) lies between y = EPS and y = depth: (x0, x1), or the depth where the ring crosses xm
fn interval(ring: &[P], xm: f64, depth: f64) -> Result<(f64, f64), f64> {
    const EPS: f64 = 0.0;
    let (mut x0, mut x1) = (f64::MIN, f64::MAX);
    let n = ring.len();
    for i in 0..n {
        let (mut a, mut b) = (ring[i], ring[(i + 1) % n]);
        if a[1] > b[1] {
            core::mem::swap(&mut a, &mut b);
        }
        if b[1] <= EPS || a[1] >= depth {
            continue;
        }
        // the part between EPS and depth
        let at = |y: f64| if (b[1] - a[1]).abs() < 1e-12 { a } else { lerp(a, b, (y - a[1]) / (b[1] - a[1])) };
        let c = if a[1] < EPS { at(EPS) } else { a };
        let d = if b[1] > depth { at(depth) } else { b };
        let (lo, hi) = (c[0].min(d[0]), c[0].max(d[0]));
        if hi <= xm {
            x0 = x0.max(hi);
        } else if lo >= xm {
            x1 = x1.min(lo);
        } else {
            return Err(c[1].min(d[1]));
        }
    }
    Ok((x0, x1))
}

/// how deep a plot from x0 to x1 may reach before the ring comes into it
fn reach(ring: &[P], x0: f64, x1: f64) -> f64 {
    const EPS: f64 = 0.0;
    let mut best = 60.0f64;
    let n = ring.len();
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        // the part of the segment with x strictly inside (x0, x1)
        let (lo, hi) = (x0 + 1e-6, x1 - 1e-6);
        let (mut t0, mut t1) = (0.0f64, 1.0f64);
        let dx = b[0] - a[0];
        if dx.abs() < 1e-12 {
            if a[0] <= lo || a[0] >= hi {
                continue;
            }
        } else {
            let (ta, tb) = ((lo - a[0]) / dx, (hi - a[0]) / dx);
            t0 = t0.max(ta.min(tb));
            t1 = t1.min(ta.max(tb));
            if t0 >= t1 {
                continue;
            }
        }
        let (c, d) = (lerp(a, b, t0), lerp(a, b, t1));
        // the lowest point of it above EPS
        let (mut ylo, yhi) = (c[1].min(d[1]), c[1].max(d[1]));
        if yhi <= EPS {
            continue;
        }
        if ylo < EPS {
            ylo = EPS;
        }
        best = best.min(ylo);
    }
    best
}

fn lots(p: &Plan, f: &Fronts, t: &mut Town) {
    let mut all: Vec<Lot> = Vec::new();
    // per lot: the parcel's ring edges at its sides face a way (a corner)
    let mut corner: Vec<(bool, bool)> = Vec::new();
    for it in p.of(Kind::Parcel) {
        if it.sub_token() == "yard" || it.pts.len() < 3 {
            continue;
        }
        let ring = ccw(&it.pts);
        let n = ring.len();
        let reversed = geo::area2(&it.pts) < 0.0;
        let edges = checks::touching_area(&ring, f);
        // the front: the given edge's run, else the longest run
        let mut best = (0.0f64, usize::MAX);
        for e in 0..n {
            if edges[e].0 == 0 {
                continue;
            }
            let (s, c) = run(&edges, e);
            let l: f64 = (0..c).map(|k| edges[(s + k) % n].1).sum();
            if l > best.0 + 1e-9 {
                best = (l, e);
            }
        }
        let front = match it.front {
            Some(e) if (e as usize) < n => {
                let k = if reversed { (2 * n - 2 - e as usize) % n } else { e as usize };
                if edges[k].0 != 0 { k } else { best.1 }
            }
            _ => best.1,
        };
        if front == usize::MAX {
            continue;
        }
        let way = edges[front].0;
        let (s, c) = run(&edges, front);
        let pts: Vec<P> = (0..=c).map(|k| ring[(s + k) % n]).collect();
        t.runs.insert(it.id, pts.clone());
        let (q0, qk) = (pts[0], pts[c]);
        let w = dist(q0, qk);
        if w < 1.0 {
            continue;
        }
        let u = mul(sub(qk, q0), 1.0 / w);
        let nn = left(u);
        // the front line through the innermost point of the run (the run bulges out of it nowhere into the parcel)
        let mut t0 = 0.0f64;
        for q in &pts {
            t0 = t0.max(dot(sub(*q, q0), nn));
        }
        t0 += 0.02;
        let fr: Vec<P> = ring.iter().map(|q| {
            let d = sub(*q, q0);
            [dot(d, u), dot(d, nn) - t0]
        }).collect();
        // the plot: the deepest of the depths tried that is at least a house of the usual width wide, else the deepest
        // that is at least the narrowest house wide (a parcel narrowing behind its front on the outside of a curve)
        let xm = 0.5 * w;
        let fits = |depth: f64| -> Option<(f64, f64)> {
            match interval(&fr, xm, depth) {
                Ok((a, b)) if a > f64::MIN && b < f64::MAX => Some((a, b)),
                _ => None,
            }
        };
        let tries = [LOT_DEPTH, 10.5, 9.5, 8.5, 7.5, LOT_MIN_DEPTH];
        let pick = |least: f64| tries.iter().find_map(|&d| fits(d).filter(|x| x.1 - x.0 >= least));
        let (x0, x1) = pick(HOUSE_USUAL).or_else(|| pick(HOUSE_MIN)).unwrap_or((0.0, 0.0));
        if x1 - x0 < HOUSE_MIN {
            t.narrow.push(it.id);
            continue;
        }
        let deep = reach(&fr, x0, x1).min(40.0);
        let k = (-fl(-(x1 - x0) / HOUSE_MAX)).max(1.0) as usize;
        let side_way = |e: usize| edges[e].0 != 0 && edges[e].0 != way;
        let (cl, cr) = (side_way((s + n - 1) % n), side_way((s + c) % n));
        let o = add(q0, mul(nn, t0));
        for j in 0..k {
            let (xa, xb) = (x0 + (x1 - x0) * j as f64 / k as f64, x0 + (x1 - x0) * (j + 1) as f64 / k as f64);
            all.push(Lot { parcel: it.id, a: add(o, mul(u, xa)), b: add(o, mul(u, xb)), depth: fl(deep * 100.0) / 100.0, left: Side::Free, right: Side::Free, way, number: 0 });
            corner.push((cl && j == 0, cr && j + 1 == k));
        }
    }
    // the sides: another plot's opposite corner near (facing the same way), else a corner or free
    let n = all.len();
    let mut cells: BTreeMap<(i64, i64), Vec<usize>> = BTreeMap::new();
    let key = |q: P| (fl(q[0] / 8.0) as i64, fl(q[1] / 8.0) as i64);
    for (i, l) in all.iter().enumerate() {
        cells.entry(key(l.a)).or_default().push(i);
        cells.entry(key(l.b)).or_default().push(i);
    }
    let dir = |l: &Lot| mul(sub(l.b, l.a), 1.0 / dist(l.a, l.b));
    let mut sides = vec![(Side::Free, Side::Free); n];
    let specials: Vec<Vec<P>> = p.of(Kind::Special).filter(|x| x.pts.len() >= 3).map(|x| x.pts.clone()).collect();
    for i in 0..n {
        let (ui, a, b) = (dir(&all[i]), all[i].a, all[i].b);
        let found = |q: P, other_end: &dyn Fn(&Lot) -> P| -> bool {
            let (cx, cy) = key(q);
            for x in cx - 1..=cx + 1 {
                for y in cy - 1..=cy + 1 {
                    if let Some(v) = cells.get(&(x, y)) {
                        for &j in v {
                            if j != i && dist(other_end(&all[j]), q) <= NEIGHBOUR_GAP && dot(dir(&all[j]), ui) > 0.3 {
                                return true;
                            }
                        }
                    }
                }
            }
            false
        };
        // a special building built up to its ring beside the plot counts as a house (nothing may reach over to it)
        let by_special = |q: P| specials.iter().any(|r| (0..r.len()).any(|k| geo::dist_seg(q, r[k], r[(k + 1) % r.len()]) <= SPECIAL_GAP));
        // another plot beside this side (its front set back or forward, at an angle): within SIDE_GAP of the side's
        // segment, a house stands there too and nothing may reach over
        let side_near = |q: P| -> bool {
            let back = add(q, mul(left(ui), LOT_DEPTH.min(all[i].depth)));
            let (cx, cy) = key(q);
            for x in cx - 2..=cx + 2 {
                for y in cy - 2..=cy + 2 {
                    for &j in cells.get(&(x, y)).map_or(&[][..], |v| &v[..]) {
                        if j == i {
                            continue;
                        }
                        let o = &all[j];
                        let on = left(sub(o.b, o.a));
                        let d = LOT_DEPTH.min(o.depth);
                        let c = [o.a, o.b, add(o.b, mul(on, d)), add(o.a, mul(on, d))];
                        for k in 0..4 {
                            if geo::seg_seg(q, back, c[k], c[(k + 1) % 4]).0 <= SIDE_GAP {
                                return true;
                            }
                        }
                    }
                }
            }
            false
        };
        let l = if found(a, &|o: &Lot| o.b) || by_special(a) || side_near(a) { Side::House } else if corner[i].0 { Side::Corner } else { Side::Free };
        let r = if found(b, &|o: &Lot| o.a) || by_special(b) || side_near(b) { Side::House } else if corner[i].1 { Side::Corner } else { Side::Free };
        sides[i] = (l, r);
    }
    for (l, s) in all.iter_mut().zip(sides) {
        l.left = s.0;
        l.right = s.1;
    }
    numbers(p, &mut all);
    for l in all {
        t.lots.entry(l.parcel).or_default().push(l);
    }
}

/// house numbers per way: along a street or lane odd on the left of its direction, even on the right, from its start;
/// around a square one after the other from its first point
fn numbers(p: &Plan, all: &mut [Lot]) {
    let mut by: BTreeMap<u32, Vec<(bool, f64, usize)>> = BTreeMap::new();
    for (i, l) in all.iter().enumerate() {
        let Some(w) = p.get(l.way) else { continue };
        let m = lerp(l.a, l.b, 0.5);
        let closed = w.kind == Kind::Square;
        let (_, at, seg, along) = geo::closest_on_line(m, &w.pts, closed);
        let nseg = w.pts.len();
        let (sa, sb) = (w.pts[seg % nseg], w.pts[(seg + 1) % nseg]);
        let left_side = !closed && geo::cross(sub(sb, sa), sub(m, at)) > 0.0;
        by.entry(l.way).or_default().push((left_side, along, i));
    }
    for (way, mut v) in by {
        let closed = p.get(way).is_some_and(|w| w.kind == Kind::Square);
        v.sort_by(|x, y| x.1.partial_cmp(&y.1).unwrap_or(core::cmp::Ordering::Equal).then(x.2.cmp(&y.2)));
        let (mut odd, mut even, mut all_n) = (1u32, 2u32, 1u32);
        for (l, _, i) in v {
            all[i].number = if closed {
                all_n += 1;
                all_n - 1
            } else if l {
                odd += 2;
                odd - 2
            } else {
                even += 2;
                even - 2
            };
        }
    }
}

// ---------------------------------------------------------------- the ground

/// the ground's areas of the whole plan before they are cut into cells, in the order they are taken
struct Grounds {
    /// (kind, surface, rings), the earlier ones taken out of the later ones
    areas: Vec<(&'static str, &'static str, Rings)>,
    /// the road and plaza less water, with the marks of where each edge comes from (kerb or water)
    low: Vec<Contour>,
    water: Rings,
    walk: Where,
    low_w: Where,
    kinds: Vec<(&'static str, Where)>,
}

impl Grounds {
    fn kind_at(&self, q: P) -> &'static str {
        for (k, w) in &self.kinds {
            if w.has(q) {
                return k;
            }
        }
        "land"
    }
}

/// the end of a line moved on by `by` along its last (or first) segment
fn extended(pts: &[P], at_end: bool, by: f64) -> Vec<P> {
    let mut v = pts.to_vec();
    let n = v.len();
    if at_end {
        let d = sub(v[n - 1], v[n - 2]);
        let l = geo::len(d);
        if l > 0.0 {
            v[n - 1] = add(v[n - 1], mul(d, by / l));
        }
    } else {
        let d = sub(v[0], v[1]);
        let l = geo::len(d);
        if l > 0.0 {
            v[0] = add(v[0], mul(d, by / l));
        }
    }
    v
}

fn grounds(p: &Plan, g: &Geometry) -> Grounds {
    let squares: Vec<&Item> = p.of(Kind::Square).filter(|s| s.pts.len() >= 3).collect();
    // the carriageways: the streets alone at their carriageway's width, their corners round so far that the kerb runs
    // parallel to the corner of the land; an end that opens onto a square goes on over its pavement
    let mut lines = Vec::new();
    let mut opened: Vec<u32> = Vec::new();
    for it in p.of(Kind::Street).filter(|s| s.pts.len() >= 2) {
        let mut pts = it.pts.clone();
        for at_end in [false, true] {
            let e = if at_end { pts[pts.len() - 1] } else { pts[0] };
            if let Some(sq) = squares.iter().find(|s| geo::closest_on_line(e, &s.pts, true).0 <= 1.0 || geo::inside(e, &s.pts)) {
                pts = extended(&pts, at_end, SQUARE_WALK + 1.0);
                if !opened.contains(&sq.id) {
                    opened.push(sq.id);
                }
            }
        }
        lines.push(Line::new(pts, it.width.max(geom::plan::MIN_WIDTH)).with_radius(it.radius + it.sidewalk));
    }
    let road = Network::build(&lines, &Options::default()).and_then(|n| n.streets()).and_then(|s| s.outline()).unwrap_or_default();
    // the squares a street opens onto: low inside their pavement
    let mut plazas: Vec<(&'static str, Rings)> = Vec::new();
    for sq in squares.iter().filter(|s| opened.contains(&s.id)) {
        let inner = minus(vec![ccw(&sq.pts)], &ring_band(&sq.pts, 2.0 * SQUARE_WALK));
        plazas.push((SURFACES[sq.surface as usize].token, inner));
    }
    // the water: rivers by their widths, water areas as drawn
    let water = union(g.water.iter().flatten().cloned().collect());
    let plaza_all: Rings = union(plazas.iter().flat_map(|x| x.1.clone()).collect());
    let road = minus(union(road), &plaza_all);
    // the low ground less the water, its edges marked: the water's are banks (no kerb there)
    let low_all = union(road.iter().chain(plaza_all.iter()).cloned().collect());
    let low = region::difference(&[Operand::closed(low_all.clone()), Operand::closed(water.clone())], FillRule::NonZero).unwrap_or_default();
    let low_all = minus(low_all, &water);
    let road = minus(road, &water);
    // the street area of every way and the squares, by what a piece belongs to: a street's (pavement), a lane's, a
    // path's (by its surface)
    // (class, surface of the way; for a street: its carriageway's surface)
    let class = |id: u32| -> (u8, &'static str) {
        match p.get(id) {
            Some(it) if it.kind == Kind::Street => (0, SURFACES[it.surface as usize].token),
            Some(it) if it.kind == Kind::Lane => (1, SURFACES[it.surface as usize].token),
            Some(it) if it.kind == Kind::Path => (2, SURFACES[it.surface as usize].token),
            _ => (3, "none"),
        }
    };
    let mut by: BTreeMap<(u8, &'static str), Rings> = BTreeMap::new();
    let mut street_by: BTreeMap<&'static str, Rings> = BTreeMap::new();
    for pc in &g.streets.pieces {
        let k = match pc.owner {
            geom::plan::Owner::Edge(e) => {
                let Some(ed) = g.net.edges.get(e as usize) else { continue };
                if g.line_square[ed.line as usize] {
                    continue;
                }
                class(g.line_item[ed.line as usize])
            }
            geom::plan::Owner::Node(nd) => {
                let Some(node) = g.net.nodes.get(nd as usize) else { continue };
                let mut k = (3u8, "none");
                for &l in &node.lines {
                    if g.line_square[l as usize] {
                        continue;
                    }
                    let c = class(g.line_item[l as usize]);
                    if c.0 < k.0 {
                        k = c;
                    }
                }
                k
            }
        };
        if k.0 == 0 {
            // a street's piece: its pavements are slabs, its carriageway has the street's surface
            street_by.entry(k.1).or_default().extend(pc.contours.iter().cloned());
            by.entry((0, "paving")).or_default().extend(pc.contours.iter().cloned());
        } else {
            by.entry(k).or_default().extend(pc.contours.iter().cloned());
        }
    }
    // the pavement of a square a street opens onto
    for sq in squares.iter().filter(|s| opened.contains(&s.id)) {
        by.entry((0, "paving")).or_default().push(ccw(&sq.pts));
    }
    let mut taken = union(low_all.iter().chain(water.iter()).cloned().collect());
    let mut areas: Vec<(&'static str, &'static str, Rings)> = Vec::new();
    // the roads by their streets' surface (the most common one takes what is left: the ends over a square's pavement)
    let mut rest = road.clone();
    let mut biggest: (f64, &'static str) = (-1.0, "cobble");
    for (s, r) in &street_by {
        let r = union(r.clone());
        let a = rings(region::intersection(&[Operand::closed(rest.clone()), Operand::closed(r.clone())], FillRule::NonZero));
        let ar = geom::plan::area(&a);
        if ar > biggest.0 {
            biggest = (ar, s);
        }
        rest = minus(rest, &a);
        if !a.is_empty() {
            areas.push(("road", s, a));
        }
    }
    if !rest.is_empty() && geom::plan::area(&rest) > 0.01 {
        match areas.iter_mut().find(|a| a.0 == "road" && a.1 == biggest.1) {
            Some(a) => a.2 = union(a.2.iter().chain(rest.iter()).cloned().collect()),
            None => areas.push(("road", biggest.1, rest)),
        }
    }
    for (s, r) in &plazas {
        areas.push(("plaza", s, r.clone()));
    }
    areas.push(("water", "water", water.clone()));
    // the squares no street opens onto: their own paving, as high as the pavements
    for sq in squares.iter().filter(|s| !opened.contains(&s.id)) {
        let a = minus(vec![ccw(&sq.pts)], &taken);
        taken = union(taken.into_iter().chain(a.iter().cloned()).collect());
        areas.push(("square", SURFACES[sq.surface as usize].token, a));
    }
    for (&(c, s), r) in &by {
        if c > 2 {
            continue;
        }
        let kind = ["walk", "lane", "path"][c as usize];
        let a = minus(union(r.clone()), &taken);
        taken = union(taken.into_iter().chain(a.iter().cloned()).collect());
        areas.push((kind, s, a));
    }
    // the rails, the green, the blocks (yards)
    let rails: Vec<Line> = p.of(Kind::Railway).filter(|r| r.pts.len() >= 2).map(|r| Line::new(r.pts.clone(), r.width.max(geom::plan::MIN_WIDTH))).collect();
    if !rails.is_empty() {
        let r = Network::build(&rails, &Options::default()).and_then(|n| n.streets()).and_then(|s| s.outline()).unwrap_or_default();
        let a = minus(union(r), &taken);
        taken = union(taken.into_iter().chain(a.iter().cloned()).collect());
        areas.push(("rail", "gravel", a));
    }
    for gk in GREEN_KIND.iter().map(|s| s.token) {
        let r: Rings = p.of(Kind::Green).filter(|x| x.sub_token() == gk && x.pts.len() >= 3).map(|x| ccw(&x.pts)).collect();
        if r.is_empty() {
            continue;
        }
        let a = minus(union(r), &taken);
        taken = union(taken.into_iter().chain(a.iter().cloned()).collect());
        areas.push(("green", gk, a));
    }
    // the yards: the blocks, and the parcels and special buildings (a block's ring is its land less what was reserved
    // in it when it was derived: the special buildings, the parcels drawn by hand)
    let blocks: Rings = p.items.iter().filter(|b| matches!(b.kind, Kind::Block | Kind::Parcel | Kind::Special) && b.pts.len() >= 3).map(|b| ccw(&b.pts)).collect();
    let yard = minus(union(blocks), &taken);
    areas.push(("yard", "paving", yard));
    // for points: what lies where (the low ground first)
    let walk_rings: Rings = areas.iter().filter(|a| a.0 == "walk").flat_map(|a| a.2.clone()).collect();
    let mut kinds: Vec<(&'static str, Where)> = Vec::new();
    for k in ["road", "plaza", "water", "square", "walk", "lane", "path", "rail", "green", "yard"] {
        let r: Rings = areas.iter().filter(|a| a.0 == k).flat_map(|a| a.2.clone()).collect();
        kinds.push((k, Where::new(&r)));
    }
    Grounds { areas, low, water, walk: Where::new(&walk_rings), low_w: Where::new(&low_all), kinds }
}

/// rings as the export writes them (to the millimetre, no point twice in a row) and apart: where a point is in two
/// rings (two pieces touching at a corner, a hole touching its outline) or twice in one, each use moves 1 mm into its
/// ring (an outline into the area, a hole into the hole), so that the solids the town makes of them have no edge shared
/// by four faces
fn clean(rings: Rings) -> Rings {
    let mm = |x: f64| {
        let v = x * 1000.0;
        let r = fl(v + 0.5);
        r as i64
    };
    // to the millimetre, then once more through region: edges that now lie on each other (a slit where a ring runs out
    // and back along a line) cancel
    let snapped: Rings = rings.iter().map(|r| r.iter().map(|p| [mm(p[0]) as f64 / 1000.0, mm(p[1]) as f64 / 1000.0]).collect()).collect();
    let rings = if snapped.is_empty() { snapped } else { union(snapped) };
    let mut rs: Vec<Vec<[i64; 2]>> = Vec::new();
    for r in &rings {
        let mut v: Vec<[i64; 2]> = r.iter().map(|p| [mm(p[0]), mm(p[1])]).collect();
        v.dedup();
        while v.len() > 1 && v[0] == v[v.len() - 1] {
            v.pop();
        }
        // no needles: a point where the ring turns back on itself (its two edges almost opposite, less than 5 mm apart)
        // goes, until none is left
        let mut changed = true;
        while changed && v.len() >= 3 {
            changed = false;
            let n = v.len();
            for i in 0..n {
                let (p, q, r) = (v[(i + n - 1) % n], v[i], v[(i + 1) % n]);
                let a = [(q[0] - p[0]) as f64, (q[1] - p[1]) as f64];
                let b = [(r[0] - q[0]) as f64, (r[1] - q[1]) as f64];
                let (la, lb) = (geo::len(a), geo::len(b));
                if la == 0.0 || lb == 0.0 || (dot(a, b) < 0.0 && geo::cross(a, b).abs() / la.max(lb) < 5.0) {
                    v.remove(i);
                    changed = true;
                    break;
                }
            }
        }
        if v.len() >= 3 {
            rs.push(v);
        }
    }
    let mut uses: BTreeMap<[i64; 2], u32> = BTreeMap::new();
    for r in &rs {
        for q in r {
            *uses.entry(*q).or_insert(0) += 1;
        }
    }
    let f = |q: [i64; 2]| [q[0] as f64, q[1] as f64];
    let mut out = Vec::new();
    for r in rs {
        let n = r.len();
        let mut v = r.clone();
        let fr: Vec<P> = r.iter().map(|q| f(*q)).collect();
        // an outline moves into the area, a hole into itself (away from the outline it touches)
        let sg = if geo::area2(&fr) < 0.0 { -1.0 } else { 1.0 };
        for i in 0..n {
            if uses[&r[i]] < 2 {
                continue;
            }
            // the sum of the left normals of the edges in and out (into the area)
            let s = mul(add(left(sub(f(r[i]), f(r[(i + n - 1) % n]))), left(sub(f(r[(i + 1) % n]), f(r[i])))), sg);
            let l = geo::len(s);
            if l <= 0.0 {
                continue;
            }
            let step = |c: f64| if c > 0.38 * l { 1 } else if c < -0.38 * l { -1 } else { 0 };
            v[i] = [r[i][0] + step(s[0]), r[i][1] + step(s[1])];
        }
        let ring: Vec<P> = v.iter().map(|q| [q[0] as f64 / 1000.0, q[1] as f64 / 1000.0]).collect();
        // no slivers (narrower than 2 cm on average: what is left between the pieces after rounding)
        let per = geo::length(&ring, true);
        if geo::area(&ring) >= 1e-4 && 2.0 * geo::area(&ring) >= 0.02 * per {
            out.push(ring);
        }
    }
    out
}

/// the cell's square in plan coordinates (game cell i, k: x from i CELL, z = -y from k CELL)
fn cell_ring(i: i64, k: i64) -> Vec<P> {
    let (x0, x1) = (i as f64 * CELL, (i + 1) as f64 * CELL);
    let (y0, y1) = (-((k + 1) as f64) * CELL, -(k as f64) * CELL);
    vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
}

/// the flagged edges of output contours as polylines (closed when every edge of a contour is flagged)
fn chains(cs: &[Contour], flag: &dyn Fn(&Contour, usize) -> bool) -> Vec<(Vec<P>, bool)> {
    let mut out = Vec::new();
    for c in cs {
        let n = c.points.len();
        if n < 2 {
            continue;
        }
        let f: Vec<bool> = (0..n).map(|e| flag(c, e)).collect();
        if f.iter().all(|&x| x) {
            out.push((c.points.clone(), true));
            continue;
        }
        let Some(start) = (0..n).find(|&e| !f[e]) else { continue };
        let mut cur: Vec<P> = Vec::new();
        for k in 1..=n {
            let e = (start + k) % n;
            if f[e] {
                if cur.is_empty() {
                    cur.push(c.points[e]);
                }
                cur.push(c.points[(e + 1) % n]);
            } else if !cur.is_empty() {
                out.push((core::mem::take(&mut cur), false));
            }
        }
        if !cur.is_empty() {
            out.push((cur, false));
        }
    }
    out
}

fn cut(gr: &Grounds, t: &mut Town) {
    for [i0, k0, i1, k1] in cell_blocks(t) {
        for k in k0..=k1 {
            for i in i0..=i1 {
                let cell = cell_ring(i, k);
                let cb = bbox(&cell);
                let mut used: Rings = Vec::new();
                let mut here: Vec<(&'static str, &'static str, Rings)> = Vec::new();
                for (kind, surface, r) in &gr.areas {
                    let r = near(r, cb);
                    if r.is_empty() {
                        continue;
                    }
                    let a = rings(region::intersection(&[Operand::closed(r), Operand::closed(vec![cell.clone()])], FillRule::NonZero));
                    if a.is_empty() || geom::plan::area(&a) < 0.01 {
                        continue;
                    }
                    used.extend(a.iter().cloned());
                    here.push((kind, surface, a));
                }
                // the land: what is left; its slivers (where the pieces of the others do not quite meet, narrower than 20 cm)
                // go to the yards (or the largest piece of the cell at the height of the pavements), so that no crack opens
                let land = minus(vec![cell.clone()], &union(used));
                let (mut thin, mut thick): (Rings, Rings) = (Vec::new(), Vec::new());
                for r in land {
                    let a = geo::area(&r);
                    if 2.0 * a < 0.2 * geo::length(&r, true) && a < 50.0 { thin.push(r) } else { thick.push(r) }
                }
                if !thin.is_empty() {
                    let to = here.iter().position(|h| h.0 == "yard").or_else(|| {
                        let mut best: Option<(usize, f64)> = None;
                        for (n, h) in here.iter().enumerate() {
                            let a = geom::plan::area(&h.2);
                            if !matches!(h.0, "road" | "plaza" | "water") && best.is_none_or(|b| a > b.1) {
                                best = Some((n, a));
                            }
                        }
                        best.map(|b| b.0)
                    });
                    match to {
                        Some(n) => here[n].2 = union(here[n].2.iter().chain(thin.iter()).cloned().collect()),
                        None => thick.extend(thin),
                    }
                }
                for (kind, surface, a) in here {
                    let rings = clean(a);
                    if !rings.is_empty() {
                        t.ground.push(Area { cell: [i, k], kind, surface, rings });
                    }
                }
                let land = clean(thick);
                if !land.is_empty() && geom::plan::area(&land) >= 0.01 {
                    t.ground.push(Area { cell: [i, k], kind: "land", surface: "meadow", rings: land });
                }
                // kerbs: the low ground's edges that are not water's; banks: the water's edges
                let idx: Vec<usize> = (0..gr.low.len()).filter(|&c| meet(bbox(&gr.low[c].points), cb)).collect();
                if !idx.is_empty() {
                    let near_low: Rings = idx.iter().map(|&c| gr.low[c].points.clone()).collect();
                    if let Ok(cs) = region::intersection(&[Operand::closed(near_low), Operand::closed(vec![cell.clone()])], FillRule::NonZero) {
                        let flag = |c: &Contour, e: usize| {
                            let m = c.marks[e];
                            m.operand == 0 && gr.low.get(idx[m.contour as usize]).is_some_and(|o| o.marks.get(m.edge as usize).is_some_and(|x| x.operand == 0))
                        };
                        for (pts, closed) in chains(&cs, &flag) {
                            t.lines.push(Edge { cell: [i, k], kind: "kerb", pts, closed });
                        }
                    }
                }
                let wn = near(&gr.water, cb);
                if !wn.is_empty() {
                    if let Ok(cs) = region::intersection(&[Operand::closed(wn), Operand::closed(vec![cell.clone()])], FillRule::NonZero) {
                        for (pts, closed) in chains(&cs, &|c: &Contour, e: usize| c.marks[e].operand == 0) {
                            t.lines.push(Edge { cell: [i, k], kind: "bank", pts, closed });
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------- the tram's poles and the stops' signs

/// a place on a pavement beside a line's point q (direction d): the nearest at least POLE_BACK m behind the kerb on
/// the given side (1: left, -1: right)
/// the distance from the houses (the yards they stand on), at most 3 m
fn house_dist(gr: &Grounds, c: P) -> f64 {
    let yard = gr.kinds.iter().find(|(k, _)| *k == "yard").map(|(_, w)| w);
    yard.map_or(3.0, |y| if y.has(c) { 0.0 } else { y.edge_dist(c, 3.0).min(3.0) })
}

/// a place on the pavement beside the track at q (direction d) on one side, `clear` m from the houses (their jetties,
/// eaves and gutters), apart from the plan's points
fn beside(gr: &Grounds, q: P, d: P, side: f64, spots: &[P], clear: f64) -> Option<P> {
    let l = mul(left(d), side);
    let mut o = 1.5;
    while o <= 10.0 {
        let c = add(q, mul(l, o));
        let free = spots.iter().all(|s| geo::dist(*s, c) >= 1.5) && house_dist(gr, c) >= clear;
        if free && gr.walk.has(c) && gr.walk.has(add(q, mul(l, o - POLE_BACK))) && !gr.low_w.has(c) && gr.walk.edge_dist(c, 2.0) >= 0.3 {
            return Some(c);
        }
        o += 0.25;
    }
    None
}

fn poles(p: &Plan, gr: &Grounds, t: &mut Town) {
    let blocks = cell_blocks(t);
    let inside = |q: P| {
        let (x, z) = (q[0], -q[1]);
        blocks.iter().any(|c| x >= c[0] as f64 * CELL && x < (c[2] + 1) as f64 * CELL && z >= c[1] as f64 * CELL && z < (c[3] + 1) as f64 * CELL)
    };
    let water = Where::new(&gr.water);
    // the plan's points: no pole on a lamp, a bench, a tree (a marker is no thing: S17)
    let spots: Vec<P> = p.of(Kind::Point).filter(|x| x.sub != POINT_STOP && x.sub != POINT_START && x.sub != POINT_MARKER).map(|x| x.pts[0]).collect();
    for line in p.of(Kind::Tram).filter(|l| l.pts.len() >= 2) {
        let len = geo::length(&line.pts, false);
        let mut s = 0.5 * POLE_STEP;
        let mut prefer = 1.0;
        while s < len - 5.0 {
            let s0 = s;
            let q = geo::at_length(&line.pts, s);
            let d = sub(geo::at_length(&line.pts, s + 0.5), geo::at_length(&line.pts, s - 0.5));
            s += POLE_STEP;
            if !inside(q) {
                continue;
            }
            // over the water and near it: on a bridge, the pole on its walkway, 1 m inside its parapet (the bridge's
            // width); else none
            if water.edge_dist(q, 12.0) < 10.0 || water.has(q) {
                let br = p.of(Kind::Bridge).find(|b| b.pts.len() >= 2 && geo::dist_seg(q, b.pts[0], b.pts[1]) < b.width / 2.0);
                if let Some(br) = br {
                    let (_, foot, _, _) = geo::closest_on_line(q, &br.pts[..2], false);
                    let ax = sub(br.pts[1], br.pts[0]);
                    let n = left(ax);
                    let c = add(foot, mul(n, prefer * (br.width / 2.0 - 1.0)));
                    if (1.5..=10.0).contains(&dist(c, q)) && spots.iter().all(|s| dist(*s, c) >= 1.5) {
                        t.poles.push(Pole { at: c, to: q, line: line.id, house: house_dist(gr, c) });
                    }
                }
                continue;
            }
            // 1.5 m from the houses, where the pavement is narrow a few metres on or back along the track; else 1.2 m
            // (the town builds a shorter pole there, below the eaves)
            let mut at = None;
            for (shift, clear) in [(0.0, 1.5), (2.0, 1.5), (-2.0, 1.5), (4.0, 1.5), (-4.0, 1.5), (6.0, 1.5), (-6.0, 1.5), (0.0, 1.2)] {
                let q = geo::at_length(&line.pts, s0 + shift);
                let d = sub(geo::at_length(&line.pts, s0 + shift + 0.5), geo::at_length(&line.pts, s0 + shift - 0.5));
                at = beside(gr, q, d, prefer, &spots, clear).map(|c| (c, prefer, q)).or_else(|| beside(gr, q, d, -prefer, &spots, clear).map(|c| (c, -prefer, q)));
                if at.is_some() {
                    break;
                }
            }
            match at {
                Some((c, side, q)) => {
                    prefer = side;
                    t.poles.push(Pole { at: c, to: q, line: line.id, house: house_dist(gr, c) });
                }
                None => {
                    // on a square: the pole on its paving, 3.6 m from the track
                    let c = add(q, mul(left(d), 3.6 * prefer));
                    if gr.low_w.has(c) && !gr.kinds[0].1.has(c) && spots.iter().all(|s| geo::dist(*s, c) >= 1.5) {
                        t.poles.push(Pole { at: c, to: q, line: line.id, house: house_dist(gr, c) });
                    }
                }
            }
        }
    }
    for st in p.of(Kind::Point).filter(|x| x.sub == POINT_STOP) {
        let lid = if st.line != 0 { st.line } else { p.of(Kind::Tram).next().map_or(0, |l| l.id) };
        let Some(line) = p.get(lid) else { continue };
        if line.pts.len() < 2 {
            continue;
        }
        let (_, q, _, along) = geo::closest_on_line(st.pts[0], &line.pts, false);
        let d = sub(geo::at_length(&line.pts, along + 0.5), geo::at_length(&line.pts, along - 0.5));
        let at = beside(gr, q, d, 1.0, &spots, 1.2).or_else(|| beside(gr, q, d, -1.0, &spots, 1.2));
        if let Some(c) = at {
            t.signs.insert(st.id, c);
        } else {
            t.signs.insert(st.id, add(q, mul(left(d), 3.0)));
        }
    }
}

// ---------------------------------------------------------------- trees

fn hash(xs: &[i64]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for x in xs {
        for b in x.to_le_bytes() {
            h ^= b as u32;
            h = h.wrapping_mul(0x0100_0193);
        }
    }
    h
}

fn trees(p: &Plan, gr: &Grounds, t: &mut Town) {
    // (the cells that get ground: the town's and the hamlets'; the box of all of them first)
    let blocks = cell_blocks(t);
    let x0 = blocks.iter().map(|c| c[0]).min().unwrap_or(0) as f64 * CELL;
    let x1 = (blocks.iter().map(|c| c[2]).max().unwrap_or(-1) + 1) as f64 * CELL;
    let y0 = -((blocks.iter().map(|c| c[3]).max().unwrap_or(-1) + 1) as f64) * CELL;
    let y1 = -(blocks.iter().map(|c| c[1]).min().unwrap_or(0) as f64) * CELL;
    for it in p.of(Kind::Point).filter(|x| x.sub == POINT_TREE) {
        let q = it.pts[0];
        if in_cells(t, q) {
            t.trees.push(Tree { at: q, kind: "tree", seed: it.id });
        }
    }
    let paved = Where::new(&gr.areas.iter().filter(|a| matches!(a.0, "road" | "plaza" | "square" | "walk" | "lane" | "path" | "water" | "rail")).flat_map(|a| a.2.clone()).collect());
    // (not on a special building's ground, built or kept for later, nor beside a tree the plan places)
    let specials: Vec<Vec<P>> = p.of(Kind::Special).map(|it| it.pts.clone()).collect();
    let planned: Vec<P> = t.trees.iter().map(|q| q.at).collect();
    for g in p.of(Kind::Green) {
        // (the spacing of grown trees: limes, chestnuts and planes in parks with crowns of 12 to 18 m, a looser grid in the
        // cemetery, fruit trees in gardens with crowns of 7 to 8 m)
        let step = match g.sub_token() {
            "park" => 16.0,
            "cemetery" => 11.0,
            "garden" => 9.0,
            _ => continue,
        };
        // (game 2 after wave 4) how far a scattered tree keeps from a special building: about the radius of its crown
        // grown to half size and a metre (a park tree 4.6 m beside the castle's place had no room for its crown)
        let clear = match g.sub_token() {
            "park" => 7.0,
            "cemetery" => 5.0,
            _ => 4.0,
        };
        let b = bbox(&g.pts);
        if b[2] < x0 || b[0] > x1 || b[3] < y0 || b[1] > y1 {
            continue;
        }
        let mut y = fl(b[1] / step) * step;
        while y <= b[3] {
            let mut x = fl(b[0] / step) * step;
            while x <= b[2] {
                let h = hash(&[g.id as i64, (x * 10.0) as i64, (y * 10.0) as i64]);
                let jx = ((h & 0xffff) as f64 / 65535.0 - 0.5) * 0.6 * step;
                let jy = (((h >> 16) & 0xffff) as f64 / 65535.0 - 0.5) * 0.6 * step;
                let q = [x + 0.5 * step + jx, y + 0.5 * step + jy];
                x += step;
                if q[0] < x0 || q[0] >= x1 || q[1] <= y0 || q[1] > y1 || !in_cells(t, q) || !geo::inside(q, &g.pts) || paved.has(q) {
                    continue;
                }
                let edge = (0..g.pts.len()).map(|i| geo::dist_seg(q, g.pts[i], g.pts[(i + 1) % g.pts.len()])).fold(f64::MAX, f64::min);
                if edge < 3.0 || paved.edge_dist(q, 4.0) < 2.5 {
                    continue;
                }
                let near_special = specials.iter().any(|r| geo::inside(q, r) || (0..r.len()).any(|i| geo::dist_seg(q, r[i], r[(i + 1) % r.len()]) < clear));
                if near_special || planned.iter().any(|w| geo::dist(*w, q) < 0.6 * step) {
                    continue;
                }
                t.trees.push(Tree { at: q, kind: g.sub_token(), seed: h });
            }
            y += step;
        }
    }
}

/// how many plots the town has
pub fn lot_count(t: &Town) -> usize {
    t.lots.values().map(|v| v.len()).sum()
}

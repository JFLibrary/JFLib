// checks -- the plan's rules (docs/GAMECAD.md "Prüfregeln").  With GC3 the rules that ask where a way's area is use
// the derived street area (lib/geom's plan: the pieces with their junctions and rounded corners, derive.rs): which
// parcel edge a door can open from, what overlaps a way, which crossing of water has no bridge.  Where lib/geom refuses
// a plan, the bands of the centre lines stand in for it.  Each finding names the rule, the two things involved (a:
// orange, b: blue on the inspection sheet; 0: none), the place (ringed red) and a text.  The findings come sorted
// (rule, a, b, place): the same plan gives the same list on every machine.
//
//   world       everything inside the world (3 x 3 km)
//   access      every parcel and special building touches a street, a lane or a square over at least ACCESS_MIN m
//               (a door must be reachable): its edges along the street area's front edges (a street's side, end or
//               rounded corner) within ACCESS_REACH, or in the street area; its front: the longest run of edges along
//               one way or square (a front along a curved lane is several short edges)
//   network     the ways (streets, lanes, paths) and squares form one connected net
//   open_end    a way's end that meets nothing is a marked dead end
//   width       lanes 2.5 to 5 m, streets 6 m (the carriageway), streets the tram runs along 8 m, paths 1 m
//   overlap     parcels, special buildings, squares, blocks, water, rails and ways do not overlap, except a way or a
//               railway over water on a bridge (ways crossing ways and squares are a net, not an overlap); a way's
//               area is its street area: every stretch of a way's centre line over water lies on a bridge, and the
//               street area off the bridges' decks stays out of the water (also along a bank)
//   bridge      a bridge lies on its way, spans its water fully (both ends on land) and the water flows under it
//   tram        the tram runs on streets and squares only; its stops lie on it at most STOP_GAP m apart, one at each end
//   start       one start point for the figure
//   mill        a mill stands at its water (within MILL_REACH m of a race, a river or a pond)

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use geom::region::{self, FillRule, Operand};
use ui::i18n::{t, tf};

use crate::geo::*;
use crate::model::*;

/// what overlaps less than this does not count (m; the plan is kept to the centimetre)
pub const TOL: f64 = 0.05;
/// an area overlap smaller than this does not count (m²)
pub const AREA_TOL: f64 = 0.5;
/// a parcel's edge counts as at a way when it lies at most this far beyond the way's edge (m)
pub const ACCESS_REACH: f64 = 1.5;
/// a parcel needs at least this much of its edge at a way (m): a door
pub const ACCESS_MIN: f64 = 2.0;
/// the minimum widths (m)
pub const LANE_MIN: f64 = 2.5;
pub const LANE_MAX: f64 = 5.0;
pub const STREET_MIN: f64 = 6.0;
pub const TRAM_STREET_MIN: f64 = 8.0;
pub const PATH_MIN: f64 = 1.0;
/// the longest way between two tram stops (m), how far the line's ends may be from a stop
pub const STOP_GAP: f64 = 400.0;
pub const STOP_END: f64 = 50.0;
/// a stop lies at most this far from its line (m)
pub const STOP_NEAR: f64 = 3.0;
/// the tram runs along a street when it follows it for at least this long (m)
pub const TRAM_ALONG: f64 = 20.0;

/// the rules, in the order of the list
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rule {
    World,
    Access,
    Network,
    OpenEnd,
    Width,
    Overlap,
    Bridge,
    Tram,
    Start,
    Mill,
    /// (S17) a marker without a name, or two with the same
    Marker,
}

impl Rule {
    pub fn token(self) -> &'static str {
        match self {
            Rule::World => "world",
            Rule::Access => "access",
            Rule::Network => "network",
            Rule::OpenEnd => "open_end",
            Rule::Width => "width",
            Rule::Overlap => "overlap",
            Rule::Bridge => "bridge",
            Rule::Tram => "tram",
            Rule::Start => "start",
            Rule::Mill => "mill",
            Rule::Marker => "marker",
        }
    }

    /// the German title (translated)
    pub fn title(self) -> &'static str {
        match self {
            Rule::World => t("Außerhalb der Welt"),
            Rule::Access => t("Kein Zugang"),
            Rule::Network => t("Nicht im Wegenetz"),
            Rule::OpenEnd => t("Offenes Ende"),
            Rule::Width => t("Breite"),
            Rule::Overlap => t("Überlappung"),
            Rule::Bridge => t("Brücke"),
            Rule::Tram => t("Straßenbahn"),
            Rule::Start => t("Startpunkt"),
            Rule::Mill => t("Mühle ohne Wasser"),
            Rule::Marker => t("Markierung"),
        }
    }
}

/// one finding
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub rule: Rule,
    /// the thing it is about (orange) and the other one involved (blue); 0: none
    pub a: u32,
    pub b: u32,
    /// the place (ringed red) and how far around it to look (m)
    pub at: P,
    pub r: f64,
    pub text: String,
}

/// what the checks found besides the findings: each parcel's (and special building's) front
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub findings: Vec<Finding>,
    /// item id -> (edge index, the way or square it faces, how long it touches)
    pub fronts: BTreeMap<u32, (u32, u32, f64)>,
    /// the streets the tram runs along
    pub tram_streets: Vec<u32>,
}

/// a label of an item for the texts: "Hauptstraße 12 „Bahnhofstraße“", "Parzelle 40 (Laden)"; the sort names the thing
/// (a side street, a fountain), but a parcel's use and a bridge's construction follow its kind
pub fn label(it: &Item) -> String {
    let head = match it.kind {
        Kind::Parcel | Kind::Bridge => format!("{} {} ({})", t(it.kind.info().label), it.id, t(it.sub_label())),
        _ => format!("{} {}", t(it.sub_label()), it.id),
    };
    if it.name.is_empty() { head } else { format!("{head} „{}“", it.name) }
}

fn find(rule: Rule, a: u32, b: u32, at: P, r: f64, text: String) -> Finding {
    Finding { rule, a, b, at: [q(at[0]), q(at[1])], r, text }
}

/// the half width of an item's band at the point of segment i nearest to t (a river's interpolated)
fn half(it: &Item, i: usize, t: f64) -> f64 {
    if it.kind == Kind::River {
        let n = it.pts.len();
        let a = it.width_at(i.min(n - 1));
        let b = it.width_at((i + 1).min(n - 1));
        0.5 * (a + (b - a) * t)
    } else {
        0.5 * it.band_width()
    }
}

/// run every rule
pub fn check(p: &Plan) -> Report {
    let mut r = Report::default();
    let by_id: BTreeMap<u32, &Item> = p.items.iter().map(|i| (i.id, i)).collect();
    // (GC3) the street area with its junctions, the water and where ways cross it: where a door opens, what overlaps
    // a way and which crossing has no bridge come from it (without it, from the bands of the centre lines)
    let g = crate::derive::geometry(p);
    world(p, &mut r);
    access(p, g.as_ref(), &mut r);
    network(p, &mut r);
    tram(p, &by_id, &mut r);
    widths(p, &mut r);
    overlaps(p, g.as_ref(), &mut r);
    if let Some(g) = &g {
        street_overlaps(p, g, &mut r);
        let dry = crossings(p, g, &mut r);
        street_water(p, g, &dry, &mut r);
    }
    bridges(p, &by_id, &mut r);
    start(p, &mut r);
    mills(p, &mut r);
    markers(p, &mut r);
    r.findings.sort_by(|x, y| {
        (x.rule, x.a, x.b).cmp(&(y.rule, y.a, y.b)).then(x.at[0].partial_cmp(&y.at[0]).unwrap_or(core::cmp::Ordering::Equal))
                                                   .then(x.at[1].partial_cmp(&y.at[1]).unwrap_or(core::cmp::Ordering::Equal))
    });
    r
}

// ---------------------------------------------------------------- world

fn world(p: &Plan, r: &mut Report) {
    let w = p.world;
    for it in &p.items {
        if let Some(pt) = it.pts.iter().find(|q| q[0] < w[0] || q[0] > w[2] || q[1] < w[1] || q[1] > w[3]) {
            r.findings.push(find(Rule::World, it.id, 0, *pt, 30.0, tf("{} liegt außerhalb der Welt ({} m × {} m)",
                                                                       &[&label(it), &format!("{}", (w[2] - w[0]) as i64), &format!("{}", (w[3] - w[1]) as i64)])));
        }
    }
}

// ---------------------------------------------------------------- access

/// the ways and squares a door may open to
fn access_targets(p: &Plan) -> Vec<&Item> {
    p.items.iter().filter(|i| matches!(i.kind, Kind::Street | Kind::Lane | Kind::Square)).collect()
}

/// how long each edge of a ring touches each target: for every edge the best (target, length)
fn touching(ring: &[P], targets: &[&Item]) -> Vec<(u32, f64)> {
    let n = ring.len();
    let mut out = vec![(0u32, 0.0f64); n];
    let rb = {
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for q in ring {
            b = [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[0]), b[3].max(q[1])];
        }
        [b[0] - ACCESS_REACH, b[1] - ACCESS_REACH, b[2] + ACCESS_REACH, b[3] + ACCESS_REACH]
    };
    let near: Vec<&&Item> = targets.iter().filter(|t| boxes_meet(t.reach(), rb, 0.0)).collect();
    for e in 0..n {
        let (a, b) = (ring[e], ring[(e + 1) % n]);
        let l = dist(a, b);
        if l <= 0.0 {
            continue;
        }
        // samples every 0.5 m, a quarter metre in from the corners
        let k = ((l / 0.5) as usize).max(1);
        let step = l / k as f64;
        let mut per: Vec<(u32, f64)> = Vec::new();
        for s in 0..k {
            let at = lerp(a, b, ((s as f64 + 0.5) * step) / l);
            for tg in &near {
                let closed = tg.kind == Kind::Square;
                let (d, _, i, _) = closest_on_line(at, &tg.pts, closed);
                let n = tg.pts.len();
                let runs = n >= 2 && along(a, b, tg.pts[i % n], tg.pts[(i + 1) % n]);
                let ok = runs && if closed { d <= ACCESS_REACH && !inside(at, &tg.pts) || d <= TOL } else { d <= 0.5 * tg.band_width() + ACCESS_REACH };
                if ok {
                    match per.iter_mut().find(|x| x.0 == tg.id) {
                        Some(x) => x.1 += step,
                        None => per.push((tg.id, step)),
                    }
                }
            }
        }
        for (id, len) in per {
            if len > out[e].1 + 1e-9 || (len >= out[e].1 - 1e-9 && out[e].0 != 0 && id < out[e].0) {
                out[e] = (id, len);
            }
        }
    }
    out
}

/// (GC3) the front edges of the street area (a street's or lane's side, end or rounded corner, a square's edge) with
/// the way or square each lies on, in cells of FRONT_CELL m
const FRONT_CELL: f64 = 16.0;

pub struct Fronts {
    segs: Vec<(P, P, u32)>,
    cells: BTreeMap<(i64, i64), Vec<u32>>,
    /// the pieces of the targets' street area (a parcel edge in the street faces it too)
    pieces: Vec<(Vec<Vec<P>>, [f64; 4], u32)>,
    piece_cells: BTreeMap<(i64, i64), Vec<u32>>,
}

fn cell(v: f64) -> i64 {
    let t = v / FRONT_CELL;
    let i = t as i64;
    if (i as f64) > t { i - 1 } else { i }
}

pub fn street_fronts(p: &Plan, g: &crate::derive::Geometry) -> Fronts {
    let target = |id: u32| p.get(id).is_some_and(|i| matches!(i.kind, Kind::Street | Kind::Lane | Kind::Square));
    let line_target = |l: u32| g.line_item.get(l as usize).copied().filter(|&id| target(id));
    let mut f = Fronts { segs: Vec::new(), cells: BTreeMap::new(), pieces: Vec::new(), piece_cells: BTreeMap::new() };
    for pc in &g.streets.pieces {
        let id = g.piece_item(pc.owner);
        if target(id) && !pc.contours.is_empty() {
            let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
            for q in pc.contours.iter().flatten() {
                b = [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[0]), b[3].max(q[1])];
            }
            let k = f.pieces.len() as u32;
            f.pieces.push((pc.contours.clone(), b, id));
            for x in cell(b[0])..=cell(b[2]) {
                for y in cell(b[1])..=cell(b[3]) {
                    f.piece_cells.entry((x, y)).or_default().push(k);
                }
            }
        }
        for (c, fac) in pc.contours.iter().zip(pc.facing.iter()) {
            let n = c.len();
            if n < 2 || fac.len() != n {
                continue;
            }
            for i in 0..n {
                let id = match fac[i] {
                    geom::plan::Facing::Side { line, .. } | geom::plan::Facing::End { line, .. } => line_target(line),
                    geom::plan::Facing::Corner { lines, .. } => line_target(lines[0]).or_else(|| line_target(lines[1])),
                    _ => None,
                };
                let Some(id) = id else { continue };
                let (a, b) = (c[i], c[(i + 1) % n]);
                let k = f.segs.len() as u32;
                f.segs.push((a, b, id));
                let (x0, x1) = (cell(a[0].min(b[0]) - ACCESS_REACH), cell(a[0].max(b[0]) + ACCESS_REACH));
                let (y0, y1) = (cell(a[1].min(b[1]) - ACCESS_REACH), cell(a[1].max(b[1]) + ACCESS_REACH));
                for x in x0..=x1 {
                    for y in y0..=y1 {
                        f.cells.entry((x, y)).or_default().push(k);
                    }
                }
            }
        }
    }
    f
}

/// whether edge a-b runs along segment c-d (within ALONG of parallel): a parcel's side does not, near the corner where
/// it leaves the front
const ALONG: f64 = 0.8;

fn along(a: P, b: P, c: P, d: P) -> bool {
    let (u, v) = (sub(b, a), sub(d, c));
    let (lu, lv) = (dist(a, b), dist(c, d));
    if lu <= 0.0 || lv <= 0.0 {
        return false;
    }
    let cos = (u[0] * v[0] + u[1] * v[1]) / (lu * lv);
    cos >= ALONG || cos <= -ALONG
}

/// how long each edge of a ring lies along the street area's front edges, per way or square: for every edge the
/// best (target, length); samples every 0.5 m
pub(crate) fn touching_area(ring: &[P], f: &Fronts) -> Vec<(u32, f64)> {
    let n = ring.len();
    let mut out = vec![(0u32, 0.0f64); n];
    for e in 0..n {
        let (a, b) = (ring[e], ring[(e + 1) % n]);
        let l = dist(a, b);
        if l <= 0.0 {
            continue;
        }
        let k = ((l / 0.5) as usize).max(1);
        let step = l / k as f64;
        let mut per: Vec<(u32, f64)> = Vec::new();
        for s in 0..k {
            let at = lerp(a, b, ((s as f64 + 0.5) * step) / l);
            // the nearest front edge within reach that the edge runs along (the smaller id of equals)
            let mut best: Option<(f64, u32)> = None;
            if let Some(list) = f.cells.get(&(cell(at[0]), cell(at[1]))) {
                for &i in list {
                    let (sa, sb, id) = f.segs[i as usize];
                    let d = dist_seg(at, sa, sb);
                    if d <= ACCESS_REACH && along(a, b, sa, sb) && best.is_none_or(|x| d < x.0 - 1e-12 || d <= x.0 + 1e-12 && id < x.1) {
                        best = Some((d, id));
                    }
                }
            }
            if best.is_none() {
                if let Some(list) = f.piece_cells.get(&(cell(at[0]), cell(at[1]))) {
                    best = list.iter().map(|&i| &f.pieces[i as usize])
                               .find(|(cs, b, _)| at[0] >= b[0] && at[0] <= b[2] && at[1] >= b[1] && at[1] <= b[3] && geom::plan::locate(cs, at) == geom::plan::Location::Inside)
                               .map(|x| (0.0, x.2));
                }
            }
            if let Some((_, id)) = best {
                match per.iter_mut().find(|x| x.0 == id) {
                    Some(x) => x.1 += step,
                    None => per.push((id, step)),
                }
            }
        }
        for (id, len) in per {
            if len > out[e].1 + 1e-9 || (len >= out[e].1 - 1e-9 && out[e].0 != 0 && id < out[e].0) {
                out[e] = (id, len);
            }
        }
    }
    out
}

/// the longest run of a ring's edges along one way or square (its length; 0: none), as the access rule sees it
pub fn front_run(ring: &[P], f: &Fronts) -> f64 {
    let edges = touching_area(ring, f);
    let mut best = 0.0f64;
    for e in 0..edges.len() {
        if edges[e].0 != 0 {
            best = best.max(run_at(&edges, e).0);
        }
    }
    best
}

/// the run of edges along one target that holds edge e (the whole ring when every edge has it): (its length, its
/// longest edge)
fn run_at(edges: &[(u32, f64)], e: usize) -> (f64, usize) {
    let n = edges.len();
    let id = edges[e].0;
    if id == 0 {
        return (edges[e].1, e);
    }
    let mut len = edges[e].1;
    let mut top = e;
    let mut seen = 1;
    let mut i = e;
    while seen < n {
        i = (i + 1) % n;
        if edges[i].0 != id {
            break;
        }
        len += edges[i].1;
        if edges[i].1 > edges[top].1 + 1e-9 {
            top = i;
        }
        seen += 1;
    }
    let mut i = e;
    while seen < n {
        i = (i + n - 1) % n;
        if edges[i].0 != id {
            break;
        }
        len += edges[i].1;
        if edges[i].1 > edges[top].1 + 1e-9 {
            top = i;
        }
        seen += 1;
    }
    (len, top)
}

fn access(p: &Plan, g: Option<&crate::derive::Geometry>, r: &mut Report) {
    let targets = access_targets(p);
    let fronts = g.map(|g| street_fronts(p, g));
    for it in p.items.iter().filter(|i| matches!(i.kind, Kind::Parcel | Kind::Special)) {
        let edges = match &fronts {
            Some(f) => touching_area(&it.pts, f),
            None => touching(&it.pts, &targets),
        };
        // the front: the given edge's run, else the longest run (its longest edge; the first of equals)
        let mut best = (0.0f64, 0usize);
        for e in 0..edges.len() {
            let (len, top) = run_at(&edges, e);
            if len > best.0 + 1e-9 {
                best = (len, top);
            }
        }
        let front = match it.front {
            Some(f) if (f as usize) < edges.len() => run_at(&edges, f as usize).1,
            _ => best.1,
        };
        let len = run_at(&edges, front).0;
        let tid = edges[front].0;
        if tid != 0 && len + 1e-9 >= ACCESS_MIN {
            let shown = match it.front {
                Some(f) if (f as usize) < edges.len() => f,
                _ => front as u32,
            };
            r.fronts.insert(it.id, (shown, tid, q(len)));
            continue;
        }
        // nothing within reach: the nearest way or square
        let c = centroid(&it.pts);
        let mut near = (f64::MAX, 0u32, c);
        for tg in &targets {
            let closed = tg.kind == Kind::Square;
            let (d, at, _, _) = closest_on_line(c, &tg.pts, closed);
            if d < near.0 {
                near = (d, tg.id, at);
            }
        }
        if it.front.is_some() && edges[best.1].0 != 0 && best.0 + 1e-9 >= ACCESS_MIN {
            let mid = lerp(it.pts[front], it.pts[(front + 1) % it.pts.len()], 0.5);
            r.findings.push(find(Rule::Access, it.id, edges[best.1].0, mid, 15.0, tf("Die Vorderseite (Kante {}) von {} liegt an keinem Weg; Kante {} läge an einem",
                                                                                       &[&format!("{}", it.front.unwrap_or(0)), &label(it), &format!("{}", best.1)])));
            r.fronts.insert(it.id, (best.1 as u32, edges[best.1].0, q(best.0)));
            continue;
        }
        let ring_at = closest_on_line(near.2, &it.pts, true).1;
        r.findings.push(find(Rule::Access, it.id, near.1, lerp(ring_at, near.2, 0.5), 20.0,
                             tf("{} grenzt an keine Straße, Gasse und keinen Platz (mindestens {} m für eine Tür)", &[&label(it), &format!("{}", ACCESS_MIN as u32)])));
    }
}

// ---------------------------------------------------------------- network and open ends

/// where a point meets a way or square other than `own`: (the id, the place), the nearest first
fn meets(p: P, own: u32, nodes: &[&Item]) -> Option<(u32, P)> {
    let mut best: Option<(f64, u32, P)> = None;
    for n in nodes {
        if n.id == own {
            continue;
        }
        let (ok, d, at) = if n.kind == Kind::Square {
            let (d, at, _, _) = closest_on_line(p, &n.pts, true);
            (inside(p, &n.pts) || d <= 1.0, d, at)
        } else {
            let (d, at, _, _) = closest_on_line(p, &n.pts, false);
            (d <= (0.5 * n.band_width()).max(1.0) + 0.5, d, at)
        };
        if ok && best.is_none_or(|b| d < b.0) {
            best = Some((d, n.id, at));
        }
    }
    best.map(|b| (b.1, b.2))
}

fn root(parent: &mut [usize], mut x: usize) -> usize {
    while parent[x] != x {
        parent[x] = parent[parent[x]];
        x = parent[x];
    }
    x
}

fn network(p: &Plan, r: &mut Report) {
    let nodes: Vec<&Item> = p.items.iter().filter(|i| i.kind.is_way() || i.kind == Kind::Square).collect();
    if nodes.is_empty() {
        return;
    }
    let mut parent: Vec<usize> = (0..nodes.len()).collect();
    let pos = |id: u32| nodes.iter().position(|n| n.id == id);
    let join = |parent: &mut Vec<usize>, a: usize, b: usize| {
        let (x, y) = (root(parent, a), root(parent, b));
        if x != y {
            parent[x.max(y)] = x.min(y);
        }
    };
    // ends that meet something, and centre lines that cross
    for (i, n) in nodes.iter().enumerate() {
        if !n.kind.is_way() {
            continue;
        }
        let ends = [(0usize, OPEN_START), (n.pts.len() - 1, OPEN_END)];
        for (k, flag) in ends {
            let e = n.pts[k];
            match meets(e, n.id, &nodes) {
                Some((id, _)) => {
                    if let Some(j) = pos(id) {
                        join(&mut parent, i, j);
                    }
                }
                None => {
                    if n.open & flag == 0 && !(n.pts.len() > 2 && k == n.pts.len() - 1 && dist(n.pts[0], e) < 0.01) {
                        r.findings.push(find(Rule::OpenEnd, n.id, 0, e, 15.0, tf("Ein Ende von {} trifft auf nichts: als Sackgasse markieren oder anschließen", &[&label(n)])));
                    }
                }
            }
        }
    }
    for i in 0..nodes.len() {
        for j in i + 1..nodes.len() {
            let (a, b) = (nodes[i], nodes[j]);
            if !boxes_meet(a.reach(), b.reach(), -0.5) {
                continue;
            }
            let ca = a.kind == Kind::Square;
            let cb = b.kind == Kind::Square;
            let mut hit = false;
            'segs: for (a0, a1) in segs(&a.pts, ca) {
                for (b0, b1) in segs(&b.pts, cb) {
                    if seg_cross(a0, a1, b0, b1).is_some() {
                        hit = true;
                        break 'segs;
                    }
                }
            }
            // a way running into a square through its middle, or along its edge (its band touching it)
            if !hit && ca != cb {
                let (way, sq) = if ca { (b, a) } else { (a, b) };
                hit = way.pts.iter().any(|q| inside(*q, &sq.pts));
                let reach = 0.5 * way.band_width() + 0.5;
                'edge: for (a0, a1) in segs(&way.pts, false) {
                    for (b0, b1) in segs(&sq.pts, true) {
                        if hit || seg_seg(a0, a1, b0, b1).0 <= reach {
                            hit = true;
                            break 'edge;
                        }
                    }
                }
            }
            if hit {
                join(&mut parent, i, j);
            }
        }
    }
    // the main net: the component with the longest ways
    let mut total: BTreeMap<usize, f64> = BTreeMap::new();
    for (i, n) in nodes.iter().enumerate() {
        let c = root(&mut parent, i);
        *total.entry(c).or_insert(0.0) += if n.kind.is_way() { length(&n.pts, false) } else { 0.0 };
    }
    let mut main = 0usize;
    let mut best = -1.0;
    for (&c, &l) in &total {
        if l > best + 1e-9 {
            best = l;
            main = c;
        }
    }
    for (&c, _) in &total {
        if c == main {
            continue;
        }
        let members: Vec<usize> = (0..nodes.len()).filter(|&i| root(&mut parent, i) == c).collect();
        // the longest member, and the nearest place of the main net to it
        let mut lead = members[0];
        for &m in &members {
            if length(&nodes[m].pts, nodes[m].kind == Kind::Square) > length(&nodes[lead].pts, nodes[lead].kind == Kind::Square) {
                lead = m;
            }
        }
        let mut near = (f64::MAX, 0u32, [0.0, 0.0], [0.0, 0.0]);
        for m in &members {
            for (i, o) in nodes.iter().enumerate() {
                if root(&mut parent, i) != main {
                    continue;
                }
                for (a0, a1) in segs(&nodes[*m].pts, nodes[*m].kind == Kind::Square) {
                    for (b0, b1) in segs(&o.pts, o.kind == Kind::Square) {
                        let (d, x, y) = seg_seg(a0, a1, b0, b1);
                        if d < near.0 {
                            near = (d, o.id, x, y);
                        }
                    }
                }
            }
        }
        let at = if near.0 < f64::MAX { lerp(near.2, near.3, 0.5) } else { nodes[lead].pts[0] };
        let names: Vec<String> = members.iter().take(4).map(|&m| label(nodes[m])).collect();
        r.findings.push(find(Rule::Network, nodes[lead].id, near.1, at, (0.5 * near.0).clamp(20.0, 200.0),
                             tf("{} hängt nicht am übrigen Wegenetz ({} m bis dorthin)", &[&names.join(", "), &format!("{}", near.0 as i64)])));
    }
}

// ---------------------------------------------------------------- widths

fn widths(p: &Plan, r: &mut Report) {
    for it in &p.items {
        let (min, max, what) = match it.kind {
            Kind::Lane => (LANE_MIN, LANE_MAX, t("Gasse")),
            Kind::Street if r.tram_streets.contains(&it.id) => (TRAM_STREET_MIN, f64::MAX, t("Straße mit Straßenbahn (Fahrbahn)")),
            Kind::Street => (STREET_MIN, f64::MAX, t("Straße (Fahrbahn)")),
            Kind::Path => (PATH_MIN, f64::MAX, t("Weg")),
            _ => continue,
        };
        let w = it.width;
        if w + 1e-9 < min || w - 1e-9 > max {
            let mid = at_length(&it.pts, 0.5 * length(&it.pts, false));
            let text = if w < min {
                tf("{} ist {} m breit, eine {} mindestens {} m", &[&label(it), &crate::format::shown(w), what, &crate::format::shown(min)])
            } else {
                tf("{} ist {} m breit, eine {} höchstens {} m (sonst eine Straße)", &[&label(it), &crate::format::shown(w), what, &crate::format::shown(max)])
            };
            r.findings.push(find(Rule::Width, it.id, 0, mid, 20.0, text));
        }
    }
}

// ---------------------------------------------------------------- overlaps

/// what kind of thing takes part in the overlap rule
#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    /// parcels and special buildings
    Lot,
    Square,
    Block,
    WaterArea,
    River,
    Way,
    Rail,
}

fn role(k: Kind) -> Option<Role> {
    Some(match k {
        Kind::Parcel | Kind::Special => Role::Lot,
        Kind::Square => Role::Square,
        Kind::Block => Role::Block,
        Kind::Water => Role::WaterArea,
        Kind::River => Role::River,
        Kind::Street | Kind::Lane | Kind::Path => Role::Way,
        Kind::Railway => Role::Rail,
        _ => return None,
    })
}

/// may these two overlap (ways cross ways and run into squares; blocks hold their parcels; waters join; rails cross
/// ways at level)
fn allowed(a: Role, b: Role) -> bool {
    use Role::*;
    matches!((a, b), (Way, Way) | (Way, Square) | (Square, Way) | (Block, Lot) | (Lot, Block) | (WaterArea, WaterArea) | (WaterArea, River) | (River, WaterArea)
                     | (River, River) | (Way, Rail) | (Rail, Way) | (Rail, Rail) | (Rail, Square) | (Square, Rail))
}

fn is_water(r: Role) -> bool {
    matches!(r, Role::River | Role::WaterArea)
}

/// the bridges that may carry a way over a water
fn bridges_of<'a>(p: &'a Plan, way: &Item, water: &Item) -> Vec<&'a Item> {
    p.of(Kind::Bridge).filter(|b| (b.way == 0 || b.way == way.id) && (b.water == 0 || b.water == water.id)).collect()
}

/// where a way (or railway) and a water overlap without a bridge: the way's centre line sampled every 0.5 m; a sample in
/// the water must lie on a bridge (depth 1000 in the result), a sample whose band only reaches the water must lie within
/// the way's half width of a bridge (its approach), else the way runs too close to the water (depth: how far into it)
fn over_water_spots(p: &Plan, way: &Item, water: &Item) -> Vec<(P, f64)> {
    let brs = bridges_of(p, way, water);
    let hw = 0.5 * way.band_width();
    let wb = water.reach();
    let mut out = Vec::new();
    let ring = if water.kind == Kind::River { None } else { Some(&water.pts) };
    for (a, b) in segs(&way.pts, false) {
        let sb = [a[0].min(b[0]) - hw, a[1].min(b[1]) - hw, a[0].max(b[0]) + hw, a[1].max(b[1]) + hw];
        if !boxes_meet(sb, wb, 0.0) {
            continue;
        }
        let l = dist(a, b);
        let n = ((l / 0.5) as usize).clamp(1, 200_000);
        for k in 0..=n {
            let s = lerp(a, b, k as f64 / n as f64);
            // how deep the sample lies in the water (> 0: its centre is in it), how far its band reaches in
            let (inside_by, reach_by) = match ring {
                Some(r) => {
                    let d = closest_on_line(s, r, true).0;
                    if inside(s, r) { (d, d + hw) } else { (-d, hw - d) }
                }
                None => {
                    let (d, _, i, _) = closest_on_line(s, &water.pts, false);
                    let (s0, s1) = (water.pts[i], water.pts[(i + 1).min(water.pts.len() - 1)]);
                    let h = half(water, i, closest_on_seg(s, s0, s1).1);
                    (h - d, h + hw - d)
                }
            };
            if inside_by > TOL {
                if !brs.iter().any(|br| dist_seg(s, br.pts[0], br.pts[1]) <= 0.5 + TOL) {
                    out.push((s, 1000.0));
                }
            } else if reach_by > TOL && !brs.iter().any(|br| dist_seg(s, br.pts[0], br.pts[1]) <= hw + 0.5) {
                out.push((s, reach_by));
            }
        }
    }
    out
}

/// the places where a band (centre line and half widths) comes into a ring by more than TOL: (the place on the
/// centre line, the depth)
fn band_into_ring(band: &Item, ring: &[P]) -> Vec<(P, f64)> {
    let mut out = Vec::new();
    let pieces = band_pieces(band);
    for (a, b, h) in pieces {
        // the centre line inside, or crossing the ring
        let mut spot: Option<(P, f64)> = None;
        for (c, d) in segs(ring, true) {
            if let Some((x, _, _)) = seg_cross(a, b, c, d) {
                spot = Some((x, h));
                break;
            }
        }
        if spot.is_none() && inside(lerp(a, b, 0.5), ring) {
            spot = Some((lerp(a, b, 0.5), h));
        }
        if spot.is_none() {
            let mut best = (f64::MAX, a);
            for (c, d) in segs(ring, true) {
                let (dd, x, _) = seg_seg(a, b, c, d);
                if dd < best.0 {
                    best = (dd, x);
                }
            }
            if best.0 < h - TOL {
                spot = Some((best.1, h - best.0));
            }
        }
        if let Some(s) = spot {
            out.push(s);
        }
    }
    out
}

/// a band in pieces of constant half width: (a, b, half width); a river's pieces at most 4 m long
fn band_pieces(it: &Item) -> Vec<(P, P, f64)> {
    let mut v = Vec::new();
    for i in 0..it.pts.len().saturating_sub(1) {
        let (a, b) = (it.pts[i], it.pts[i + 1]);
        if it.kind == Kind::River {
            let l = dist(a, b);
            let k = ((l / 4.0) as usize + 1).min(10_000);
            for j in 0..k {
                let (t0, t1) = (j as f64 / k as f64, (j + 1) as f64 / k as f64);
                v.push((lerp(a, b, t0), lerp(a, b, t1), half(it, i, 0.5 * (t0 + t1))));
            }
        } else {
            v.push((a, b, half(it, i, 0.0)));
        }
    }
    v
}

/// group places that follow each other at less than 30 m (a run along a line): one finding each, at the middle of
/// its run, with its deepest depth
fn cluster(spots: Vec<(P, f64)>) -> Vec<(P, f64)> {
    // (first, last, depth)
    let mut runs: Vec<(P, P, f64)> = Vec::new();
    for s in spots {
        match runs.iter_mut().find(|r| dist(r.1, s.0) < 30.0 || dist(r.0, s.0) < 30.0) {
            Some(r) => {
                r.1 = s.0;
                r.2 = r.2.max(s.1);
            }
            None => runs.push((s.0, s.0, s.1)),
        }
    }
    runs.into_iter().map(|(a, b, d)| (lerp(a, b, 0.5), d)).collect()
}

fn overlaps(p: &Plan, g: Option<&crate::derive::Geometry>, r: &mut Report) {
    let parts: Vec<(&Item, Role)> = p.items.iter().filter_map(|i| role(i.kind).map(|ro| (i, ro))).collect();
    let boxes: Vec<[f64; 4]> = parts.iter().map(|(i, _)| i.reach()).collect();
    for x in 0..parts.len() {
        for y in x + 1..parts.len() {
            let ((a, ra), (b, rb)) = (parts[x], parts[y]);
            if allowed(ra, rb) || !boxes_meet(boxes[x], boxes[y], TOL) {
                continue;
            }
            // with the street area a way against an area or water is decided there (street_overlaps, crossings)
            if g.is_some() && (ra == Role::Way || rb == Role::Way) {
                continue;
            }
            let a_band = a.kind.is_band();
            let b_band = b.kind.is_band();
            let mut spots: Vec<(P, f64)> = Vec::new();
            if !a_band && !b_band {
                // two areas: the area of their intersection
                let ops = [Operand::closed(vec![a.pts.clone()]), Operand::closed(vec![b.pts.clone()])];
                if let Ok(cs) = region::intersection(&ops, FillRule::NonZero) {
                    let ar = region::area(&cs);
                    if ar > AREA_TOL {
                        let big = cs.iter().max_by(|u, v| area(&u.points).partial_cmp(&area(&v.points)).unwrap_or(core::cmp::Ordering::Equal));
                        let at = big.map_or(centroid(&a.pts), |c| centroid(&c.points));
                        spots.push((at, ar));
                    }
                }
                for (at, ar) in spots {
                    r.findings.push(find(Rule::Overlap, a.id, b.id, at, 15.0, tf("{} und {} überlappen sich ({} m²)", &[&label(a), &label(b), &crate::format::shown(ar)])));
                }
                continue;
            }
            let (band, other, rband, rother) = if a_band { (a, b, ra, rb) } else { (b, a, rb, ra) };
            let over_water = matches!(rband, Role::Way | Role::Rail) && is_water(rother) || is_water(rband) && matches!(rother, Role::Way | Role::Rail);
            if over_water {
                let (way, water) = if matches!(rband, Role::Way | Role::Rail) { (band, other) } else { (other, band) };
                for (at, depth) in cluster(over_water_spots(p, way, water)) {
                    let text = if depth >= 999.0 {
                        tf("{} kreuzt {} ohne Brücke", &[&label(way), &label(water)])
                    } else {
                        tf("{} kommt {} zu nahe (bis {} m)", &[&label(way), &label(water), &crate::format::shown(depth)])
                    };
                    r.findings.push(find(Rule::Overlap, way.id, water.id, at, 15.0, text));
                }
                continue;
            }
            if !other.kind.is_band() {
                spots = band_into_ring(band, &other.pts);
            } else {
                // two bands: their centre lines closer than their half widths
                for (a0, a1, h0) in band_pieces(band) {
                    for (b0, b1, h1) in band_pieces(other) {
                        let (d, xa, _) = seg_seg(a0, a1, b0, b1);
                        if d < h0 + h1 - TOL {
                            spots.push((xa, h0 + h1 - d));
                        }
                    }
                }
            }
            let _ = (rband, rother);
            for (at, depth) in cluster(spots) {
                let text = tf("{} und {} überlappen sich (bis {} m tief)", &[&label(band), &label(other), &crate::format::shown(depth)]);
                let (fa, fb) = if band.kind <= other.kind { (band.id, other.id) } else { (other.id, band.id) };
                r.findings.push(find(Rule::Overlap, fa, fb, at, 15.0, text));
            }
        }
    }
}

/// (GC3) the street area against parcels, special buildings, blocks and water areas: the area of their
/// intersection, piece by piece (a junction's rounded corners and a dead end's square end as they are)
fn street_overlaps(p: &Plan, g: &crate::derive::Geometry, r: &mut Report) {
    let areas: Vec<(&Item, [f64; 4])> = p.items.iter().filter(|i| matches!(i.kind, Kind::Parcel | Kind::Special | Kind::Block) && i.pts.len() >= 3)
                                         .map(|i| (i, i.bounds())).collect();
    // (per pair of way and area the largest overlap: one finding)
    let mut worst: BTreeMap<(u32, u32), (f64, P)> = BTreeMap::new();
    for pc in &g.streets.pieces {
        let mut pb = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for c in &pc.contours {
            for q in c {
                pb = [pb[0].min(q[0]), pb[1].min(q[1]), pb[2].max(q[0]), pb[3].max(q[1])];
            }
        }
        let way = g.piece_item(pc.owner);
        for (it, ib) in &areas {
            if !boxes_meet(pb, *ib, TOL) {
                continue;
            }
            let ops = [Operand::closed(pc.contours.clone()), Operand::closed(vec![it.pts.clone()])];
            let Ok(cs) = region::intersection(&ops, FillRule::NonZero) else { continue };
            let ar = region::area(&cs);
            if ar > AREA_TOL {
                let big = cs.iter().max_by(|u, v| area(&u.points).partial_cmp(&area(&v.points)).unwrap_or(core::cmp::Ordering::Equal));
                let at = big.map_or(centroid(&it.pts), |c| centroid(&c.points));
                let e = worst.entry((way, it.id)).or_insert((0.0, at));
                if ar > e.0 {
                    *e = (ar, at);
                }
            }
        }
    }
    for ((way, id), (ar, at)) in worst {
        let (Some(w), Some(it)) = (p.get(way), p.get(id)) else { continue };
        r.findings.push(find(Rule::Overlap, way, id, at, 15.0, tf("{} und {} überlappen sich ({} m²)", &[&label(w), &label(it), &crate::format::shown(ar)])));
    }
}

/// (GC3) every stretch of a way's centre line over water lies on a bridge (one that reaches both banks of it); the
/// pairs of way and water found so
fn crossings(p: &Plan, g: &crate::derive::Geometry, r: &mut Report) -> Vec<(u32, u32)> {
    let mut found = Vec::new();
    for c in &g.crossings {
        let way = g.line_item[c.line as usize];
        let water = g.water_item.get(c.water as usize).copied().unwrap_or(0);
        let spanned = p.of(Kind::Bridge).any(|b| (b.way == 0 || b.way == way) && (b.water == 0 || b.water == water)
                                               && dist_seg(c.from, b.pts[0], b.pts[1]) <= 0.6 && dist_seg(c.to, b.pts[0], b.pts[1]) <= 0.6);
        if spanned {
            continue;
        }
        let (Some(w), Some(wa)) = (p.get(way), p.get(water)) else { continue };
        r.findings.push(find(Rule::Overlap, way, water, lerp(c.from, c.to, 0.5), (0.5 * c.span).clamp(15.0, 60.0), tf("{} kreuzt {} ohne Brücke", &[&label(w), &label(wa)])));
        found.push((way, water));
    }
    found
}

/// a bridge's deck: the band of its segment, as wide as the bridge or its way, whichever is wider
fn deck(p: &Plan, br: &Item) -> Option<Vec<P>> {
    let (a, b) = (*br.pts.first()?, *br.pts.last()?);
    let l = dist(a, b);
    if l <= 0.0 {
        return None;
    }
    let way = p.get(br.way).map_or(0.0, |w| w.band_width());
    let h = 0.5 * br.width.max(way) + TOL;
    let u = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
    let n = [-u[1] * h, u[0] * h];
    Some(vec![[a[0] - n[0], a[1] - n[1]], [b[0] - n[0], b[1] - n[1]], [b[0] + n[0], b[1] + n[1]], [a[0] + n[0], a[1] + n[1]]])
}

/// (GC3) the street area off the bridges stays out of the water, also where the centre line stays dry (a way along a
/// bank, a bridge narrower than its way's end): one finding per way and water (pairs with a crossing without a
/// bridge are found already)
fn street_water(p: &Plan, g: &crate::derive::Geometry, dry: &[(u32, u32)], r: &mut Report) {
    let decks: Vec<(Vec<P>, [f64; 4])> = p.of(Kind::Bridge).filter_map(|b| deck(p, b)).map(|d| {
        let mut bx = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for q in &d {
            bx = [bx[0].min(q[0]), bx[1].min(q[1]), bx[2].max(q[0]), bx[3].max(q[1])];
        }
        (d, bx)
    }).collect();
    let waters: Vec<[f64; 4]> = g.water.iter().map(|w| {
        let mut bx = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for q in w.iter().flatten() {
            bx = [bx[0].min(q[0]), bx[1].min(q[1]), bx[2].max(q[0]), bx[3].max(q[1])];
        }
        bx
    }).collect();
    let mut worst: BTreeMap<(u32, u32), (f64, P)> = BTreeMap::new();
    for pc in &g.streets.pieces {
        // a square's edge is no street
        if let geom::plan::Owner::Edge(e) = pc.owner {
            if g.net.edges.get(e as usize).is_some_and(|ed| g.line_square[ed.line as usize]) {
                continue;
            }
        }
        let mut pb = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for q in pc.contours.iter().flatten() {
            pb = [pb[0].min(q[0]), pb[1].min(q[1]), pb[2].max(q[0]), pb[3].max(q[1])];
        }
        let way = g.piece_item(pc.owner);
        for (k, body) in g.water.iter().enumerate() {
            let water = g.water_item.get(k).copied().unwrap_or(0);
            if !boxes_meet(pb, waters[k], TOL) || dry.contains(&(way, water)) {
                continue;
            }
            let ops = [Operand::closed(pc.contours.clone()), Operand::closed(body.clone())];
            let Ok(wet) = region::intersection(&ops, FillRule::NonZero) else { continue };
            if region::area(&wet) <= AREA_TOL {
                continue;
            }
            let over: Vec<Vec<P>> = decks.iter().filter(|(_, bx)| boxes_meet(pb, *bx, TOL)).map(|(d, _)| d.clone()).collect();
            let left = if over.is_empty() {
                wet
            } else {
                let ops = [Operand::closed(wet.into_iter().map(|c| c.points).collect()), Operand::closed(over)];
                let Ok(l) = region::difference(&ops, FillRule::NonZero) else { continue };
                l
            };
            let ar = region::area(&left);
            if ar > AREA_TOL {
                let big = left.iter().max_by(|u, v| area(&u.points).partial_cmp(&area(&v.points)).unwrap_or(core::cmp::Ordering::Equal));
                let at = big.map_or([pb[0], pb[1]], |c| centroid(&c.points));
                let e = worst.entry((way, water)).or_insert((0.0, at));
                if ar > e.0 {
                    *e = (ar, at);
                }
            }
        }
    }
    for ((way, water), (ar, at)) in worst {
        let (Some(w), Some(wa)) = (p.get(way), p.get(water)) else { continue };
        r.findings.push(find(Rule::Overlap, way, water, at, 15.0, tf("{} reicht ins Wasser von {} ({} m² außerhalb einer Brücke)", &[&label(w), &label(wa), &crate::format::shown(ar)])));
    }
}

/// how far a mill may stand from its water (m)
pub const MILL_REACH: f64 = 1.0;

/// a mill stands at its water (a race, a river, a pond): an edge of it within MILL_REACH of the water's edge
fn mills(p: &Plan, r: &mut Report) {
    let waters: Vec<&Item> = p.items.iter().filter(|i| matches!(i.kind, Kind::River | Kind::Water) && i.pts.len() >= 2).collect();
    for m in p.of(Kind::Special).filter(|i| i.sub_token() == "mill" && i.pts.len() >= 3) {
        let n = m.pts.len();
        let mut wet = false;
        'edges: for e in 0..n {
            let (a, b) = (m.pts[e], m.pts[(e + 1) % n]);
            let k = ((dist(a, b) / 0.5) as usize).max(1);
            for s in 0..=k {
                let q = lerp(a, b, s as f64 / k as f64);
                for w in &waters {
                    let near = if w.kind == Kind::River {
                        let (d, _, i, _) = closest_on_line(q, &w.pts, false);
                        let (s0, s1) = (w.pts[i], w.pts[(i + 1).min(w.pts.len() - 1)]);
                        d <= half(w, i, closest_on_seg(q, s0, s1).1) + MILL_REACH
                    } else {
                        inside(q, &w.pts) || closest_on_line(q, &w.pts, true).0 <= MILL_REACH
                    };
                    if near {
                        wet = true;
                        break 'edges;
                    }
                }
            }
        }
        if !wet {
            r.findings.push(find(Rule::Mill, m.id, 0, centroid(&m.pts), 20.0,
                                 tf("{} steht an keinem Wasser: eine Mühle steht an ihrem Graben, Fluss oder Teich (höchstens {} m davon)", &[&label(m), &crate::format::shown(MILL_REACH)])));
        }
    }
}

// ---------------------------------------------------------------- bridges

fn bridges(p: &Plan, by_id: &BTreeMap<u32, &Item>, r: &mut Report) {
    for br in p.of(Kind::Bridge) {
        let (a, b) = (br.pts[0], br.pts[1]);
        let mid = lerp(a, b, 0.5);
        let rad = (0.6 * dist(a, b)).max(15.0);
        // its way: the given one, else the way or railway both ends lie on
        let way = match br.way {
            0 => p.items.iter().find(|w| (w.kind.is_way() || w.kind == Kind::Railway) && closest_on_line(a, &w.pts, false).0 <= 0.6 && closest_on_line(b, &w.pts, false).0 <= 0.6),
            id => by_id.get(&id).copied().filter(|w| w.kind.is_way() || w.kind == Kind::Railway),
        };
        let Some(way) = way else {
            let txt = if br.way != 0 { tf("{}: ihr Weg {} fehlt oder ist kein Weg", &[&label(br), &format!("{}", br.way)]) } else { tf("{} liegt auf keinem Weg", &[&label(br)]) };
            r.findings.push(find(Rule::Bridge, br.id, 0, mid, rad, txt));
            continue;
        };
        if closest_on_line(a, &way.pts, false).0 > 0.6 || closest_on_line(b, &way.pts, false).0 > 0.6 {
            r.findings.push(find(Rule::Bridge, br.id, way.id, mid, rad, tf("{} liegt nicht auf der Mittellinie von {}", &[&label(br), &label(way)])));
            continue;
        }
        let need = if way.kind == Kind::Street { way.width } else { way.band_width() };
        if br.width + 1e-9 < need {
            r.findings.push(find(Rule::Bridge, br.id, way.id, mid, rad, tf("{} ist {} m breit, schmaler als {} ({} m)", &[&label(br), &crate::format::shown(br.width), &label(way), &crate::format::shown(need)])));
        }
        // its water: the given one, else the waters it crosses
        let waters: Vec<&Item> = match br.water {
            0 => p.items.iter().filter(|w| matches!(w.kind, Kind::River | Kind::Water)).collect(),
            id => by_id.get(&id).copied().filter(|w| matches!(w.kind, Kind::River | Kind::Water)).into_iter().collect(),
        };
        if br.water != 0 && waters.is_empty() {
            r.findings.push(find(Rule::Bridge, br.id, 0, mid, rad, tf("{}: ihr Wasser {} fehlt oder ist kein Wasser", &[&label(br), &format!("{}", br.water)])));
            continue;
        }
        let mut crossed = false;
        for w in &waters {
            let flows = if w.kind == Kind::River {
                segs(&w.pts, false).iter().any(|(c, d)| seg_cross(a, b, *c, *d).is_some())
            } else {
                segs(&w.pts, true).iter().filter(|(c, d)| seg_cross(a, b, *c, *d).is_some()).count() >= 2
            };
            if !flows {
                continue;
            }
            crossed = true;
            for end in [a, b] {
                let wet = if w.kind == Kind::River {
                    let (d, _, i, _) = closest_on_line(end, &w.pts, false);
                    let (s0, s1) = (w.pts[i], w.pts[(i + 1).min(w.pts.len() - 1)]);
                    let (_, t) = closest_on_seg(end, s0, s1);
                    d < half(w, i, t) - TOL
                } else {
                    inside(end, &w.pts)
                };
                if wet {
                    r.findings.push(find(Rule::Bridge, br.id, w.id, end, rad, tf("{} endet im Wasser von {}: sie überspannt es nicht ganz", &[&label(br), &label(w)])));
                }
            }
        }
        if !crossed {
            let txt = if waters.len() == 1 && br.water != 0 {
                tf("Unter {} fließt {} nicht durch", &[&label(br), &label(waters[0])])
            } else {
                tf("{} führt über kein Wasser", &[&label(br)])
            };
            let other = if br.water != 0 { br.water } else { 0 };
            r.findings.push(find(Rule::Bridge, br.id, other, mid, rad, txt));
        }
    }
}

// ---------------------------------------------------------------- tram

fn tram(p: &Plan, by_id: &BTreeMap<u32, &Item>, r: &mut Report) {
    let streets: Vec<&Item> = p.of(Kind::Street).collect();
    let squares: Vec<&Item> = p.of(Kind::Square).collect();
    let mut along: BTreeMap<u32, f64> = BTreeMap::new();
    for line in p.of(Kind::Tram) {
        let total = length(&line.pts, false);
        // samples every 2 m: on a street's carriageway or in a square
        let n = ((total / 2.0) as usize).clamp(1, 1_000_000);
        let mut off: Option<P> = None;
        for k in 0..=n {
            let at = at_length(&line.pts, total * k as f64 / n as f64);
            let mut on = false;
            for s in &streets {
                let (d, _, _, _) = closest_on_line(at, &s.pts, false);
                if d <= 0.5 * s.width + 0.25 {
                    on = true;
                    *along.entry(s.id).or_insert(0.0) += total / n as f64;
                }
            }
            if !on {
                on = squares.iter().any(|sq| inside(at, &sq.pts) || closest_on_line(at, &sq.pts, true).0 <= 0.25);
            }
            if !on && off.is_none() {
                off = Some(at);
            }
        }
        if let Some(at) = off {
            let near = streets.iter().map(|s| (closest_on_line(at, &s.pts, false).0, s.id)).fold((f64::MAX, 0u32), |m, x| if x.0 < m.0 { x } else { m });
            r.findings.push(find(Rule::Tram, line.id, near.1, at, 20.0, tf("{} verlässt hier die Straßen", &[&label(line)])));
        }
        // its stops, along the line
        let mut stops: Vec<(f64, &Item)> = Vec::new();
        for s in p.of(Kind::Point).filter(|s| s.sub == POINT_STOP) {
            let mine = match s.line {
                0 => p.of(Kind::Tram).map(|l| (closest_on_line(s.pts[0], &l.pts, false).0, l.id)).fold((f64::MAX, 0u32), |m, x| if x.0 < m.0 { x } else { m }).1 == line.id,
                id => id == line.id,
            };
            if !mine {
                continue;
            }
            let (d, _, _, pos) = closest_on_line(s.pts[0], &line.pts, false);
            if d > STOP_NEAR {
                r.findings.push(find(Rule::Tram, s.id, line.id, s.pts[0], 15.0, tf("{} liegt {} m neben ihrer Linie {}", &[&label(s), &crate::format::shown(d), &label(line)])));
                continue;
            }
            stops.push((pos, s));
        }
        stops.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(core::cmp::Ordering::Equal).then(x.1.id.cmp(&y.1.id)));
        if stops.is_empty() {
            r.findings.push(find(Rule::Tram, line.id, 0, line.pts[0], 30.0, tf("{} hat keine Haltestelle", &[&label(line)])));
            continue;
        }
        if stops[0].0 > STOP_END {
            r.findings.push(find(Rule::Tram, line.id, stops[0].1.id, line.pts[0], 30.0, tf("{}: am Anfang keine Haltestelle ({} m bis zur ersten)", &[&label(line), &format!("{}", stops[0].0 as i64)])));
        }
        let last = stops[stops.len() - 1];
        if total - last.0 > STOP_END {
            r.findings.push(find(Rule::Tram, line.id, last.1.id, line.pts[line.pts.len() - 1], 30.0,
                                 tf("{}: am Ende keine Haltestelle ({} m nach der letzten)", &[&label(line), &format!("{}", (total - last.0) as i64)])));
        }
        for w in stops.windows(2) {
            let gap = w[1].0 - w[0].0;
            if gap > STOP_GAP {
                let at = at_length(&line.pts, 0.5 * (w[0].0 + w[1].0));
                r.findings.push(find(Rule::Tram, w[0].1.id, w[1].1.id, at, (0.5 * gap).min(250.0),
                                     tf("Zwischen {} und {} liegen {} m, höchstens {} m", &[&label(w[0].1), &label(w[1].1), &format!("{}", gap as i64), &format!("{}", STOP_GAP as i64)])));
            }
        }
    }
    // stops whose line is no tram
    for s in p.of(Kind::Point).filter(|s| s.sub == POINT_STOP && s.line != 0) {
        if by_id.get(&s.line).is_none_or(|l| l.kind != Kind::Tram) {
            r.findings.push(find(Rule::Tram, s.id, 0, s.pts[0], 15.0, tf("{}: ihre Linie {} gibt es nicht", &[&label(s), &format!("{}", s.line)])));
        }
    }
    r.tram_streets = along.into_iter().filter(|(_, l)| *l >= TRAM_ALONG).map(|(id, _)| id).collect();
}

// ---------------------------------------------------------------- the start point

fn start(p: &Plan, r: &mut Report) {
    let starts: Vec<&Item> = p.of(Kind::Point).filter(|i| i.sub == POINT_START).collect();
    if starts.is_empty() {
        let c = p.bounds();
        r.findings.push(find(Rule::Start, 0, 0, [0.5 * (c[0] + c[2]), 0.5 * (c[1] + c[3])], 50.0, String::from(t("Der Plan hat keinen Startpunkt für die Figur"))));
    }
    for s in starts.iter().skip(1) {
        r.findings.push(find(Rule::Start, s.id, starts[0].id, s.pts[0], 20.0, tf("Mehr als ein Startpunkt: {} und {}", &[&label(starts[0]), &label(s)])));
    }
}

// ---------------------------------------------------------------- markers (S17)

/// A marker is found by its name (a game reads "auto_onkel", not an id): every marker has one, and no two have the
/// same (the names compared as they are; leading or trailing spaces count as a mistake too)
fn markers(p: &Plan, r: &mut Report) {
    let ms: Vec<&Item> = p.of(Kind::Point).filter(|i| i.sub == POINT_MARKER).collect();
    for (k, m) in ms.iter().enumerate() {
        let name = m.name.trim();
        if name.is_empty() {
            r.findings.push(find(Rule::Marker, m.id, 0, m.pts[0], 15.0, tf("{} hat keinen Namen: ein Spiel findet eine Markierung an ihrem Namen", &[&label(m)])));
            continue;
        }
        if name.len() != m.name.len() {
            r.findings.push(find(Rule::Marker, m.id, 0, m.pts[0], 15.0, tf("Der Name von {} beginnt oder endet mit Leerzeichen", &[&label(m)])));
        }
        if let Some(first) = ms[..k].iter().find(|o| o.name.trim() == name) {
            r.findings.push(find(Rule::Marker, m.id, first.id, m.pts[0], 15.0, tf("{} heißt wie {}: der Name einer Markierung kommt nur einmal vor", &[&label(m), &label(first)])));
        }
    }
}

/// the list of findings as text (pruefung.txt): a line each, numbered
pub fn listing(p: &Plan, rep: &Report) -> String {
    let mut o = String::new();
    o.push_str(&tf("Prüfung von „{}“: {} Befunde", &[&p.name, &format!("{}", rep.findings.len())]));
    o.push('\n');
    for (k, f) in rep.findings.iter().enumerate() {
        o.push_str(&format!("{:>3}. [{}] {} (x {} y {})\n", k + 1, f.rule.token(), f.text, crate::format::shown(f.at[0]), crate::format::shown(f.at[1])));
    }
    o
}

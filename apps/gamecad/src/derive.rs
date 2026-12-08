// derive -- GC3 in GameCAD (docs/GAMECAD.md "Stand GC3"): the geometry lib/geom's `plan` derives from the drawn plan.
//
//   geometry(plan)   the network of the drawn ways (streets, lanes, paths: a centre line each with its whole width
//                    and corner radius) and of the squares (each square's edge as a thin closed line, so that a
//                    street opens onto a square at a clean mouth and the land along a square has a front on it);
//                    the street area in pieces (edges and junctions), the water (rivers as the outline of their
//                    widths, water areas as drawn) and where ways cross it
//   derive(plan)     the plan with its derived things made again: the blocks (the land between the streets, the
//                    world less water, squares, rails and green), the parcels along their fronts (per block the
//                    range of widths, the depth and the seed, editable on the block; around what is reserved: the
//                    special buildings and every parcel that is not derived), and a bridge where a way crosses water
//                    and no bridge drawn by hand spans it
//
// Hand edits stay: a parcel or bridge the user changes (its points or its values) is no longer derived ("locked");
// derive keeps it as it is and lays the derived parcels around it.  A block keeps its range, depth and seed: a new
// block takes them from the old derived block that holds its inner point.  Ids stay: a derived thing that comes out
// with the same points as before keeps its id, so deriving an unchanged plan again gives the same bytes.  Only blocks
// of a town's size inside a loop of ways get parcels (not the open land between country roads, not the land outside
// every loop: the open country, the world's edge; land along water or green is a block like any other), and a
// derived parcel without ACCESS_MIN m of front on a street, a lane or a square (behind a path only, a corner's tip) is left
// out (yard land).

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use geom::plan::{self, Block, Facing, Line, Network, Options, Owner, ParcelOptions, Streets};
use geom::region::{self, FillRule, Operand};

use crate::geo::{self, P};
use crate::model::*;

/// a square's edge as a line of the network: this wide (m), its corners where a street meets it this round
pub const SQUARE_LINE: f64 = 0.1;
pub const SQUARE_RADIUS: f64 = 2.0;
/// the largest block that gets parcels (m²): a town's blocks, not the open land between country roads
pub const MAX_BLOCK: f64 = 40_000.0;
/// the smallest block kept (m²)
pub const MIN_BLOCK: f64 = 30.0;
/// a derived bridge reaches this far onto each bank (m)
pub const BRIDGE_BANK: f64 = 2.0;

/// the derived geometry of a plan
pub struct Geometry {
    pub net: Network,
    pub streets: Streets,
    /// per line of the network: the item and whether it is a square's edge
    pub line_item: Vec<u32>,
    pub line_square: Vec<bool>,
    /// the water bodies (closed contours) and their items
    pub water: Vec<Vec<Vec<P>>>,
    pub water_item: Vec<u32>,
    /// where a way's centre line runs over water
    pub crossings: Vec<plan::Bridge>,
}

impl Geometry {
    /// the item of a street piece: its edge's way, or the first way of its junction
    pub fn piece_item(&self, owner: Owner) -> u32 {
        match owner {
            Owner::Edge(e) => self.net.edges.get(e as usize).map_or(0, |ed| self.line_item[ed.line as usize]),
            Owner::Node(n) => self.net.nodes.get(n as usize).and_then(|nd| nd.lines.iter().find(|&&l| !self.line_square[l as usize]))
                                  .map_or(0, |&l| self.line_item[l as usize]),
        }
    }

    /// the item a facing lies on (a way or a square), 0: none
    pub fn facing_item(&self, f: &Facing) -> u32 {
        match *f {
            Facing::Side { line, .. } | Facing::End { line, .. } => self.line_item.get(line as usize).copied().unwrap_or(0),
            Facing::Corner { lines, .. } => self.line_item.get(lines[0] as usize).copied().unwrap_or(0),
            _ => 0,
        }
    }
}

fn opts() -> Options {
    Options::default()
}

/// a ring without the repeated first point at its end
fn open_ring(mut r: Vec<P>) -> Vec<P> {
    if r.len() > 1 && r.first() == r.last() {
        r.pop();
    }
    r
}

/// a ring counter-clockwise
fn ccw(r: &[P]) -> Vec<P> {
    let mut v = r.to_vec();
    if geo::area2(&v) < 0.0 {
        v.reverse();
    }
    v
}

/// the outline of the bands of some lines (rivers with their widths, rails)
fn bands(lines: &[Line]) -> Vec<Vec<P>> {
    if lines.is_empty() {
        return Vec::new();
    }
    Network::build(lines, &opts()).and_then(|n| n.streets()).and_then(|s| s.outline()).unwrap_or_default()
}

/// the network, the street area, the water and the crossings of a plan (None: lib/geom refused it)
pub fn geometry(p: &Plan) -> Option<Geometry> {
    let mut lines = Vec::new();
    let mut line_item = Vec::new();
    let mut line_square = Vec::new();
    for it in &p.items {
        match it.kind {
            Kind::Street | Kind::Lane | Kind::Path if it.pts.len() >= 2 => {
                lines.push(Line::new(it.pts.clone(), it.band_width().max(plan::MIN_WIDTH)).with_radius(it.radius));
                line_item.push(it.id);
                line_square.push(false);
            }
            Kind::Square if it.pts.len() >= 3 => {
                lines.push(Line::new(ccw(&it.pts), SQUARE_LINE).with_radius(SQUARE_RADIUS).ring());
                line_item.push(it.id);
                line_square.push(true);
            }
            _ => {}
        }
    }
    let net = Network::build(&lines, &opts()).ok()?;
    let streets = net.streets().ok()?;
    let mut water = Vec::new();
    let mut water_item = Vec::new();
    for it in &p.items {
        match it.kind {
            Kind::River if it.pts.len() >= 2 => {
                let w = it.width_at(0).max(plan::MIN_WIDTH);
                let line = Line::new(it.pts.clone(), w).with_widths(it.widths.clone());
                let o = bands(&[line]);
                if !o.is_empty() {
                    water.push(o);
                    water_item.push(it.id);
                }
            }
            Kind::Water if it.pts.len() >= 3 => {
                water.push(vec![ccw(&it.pts)]);
                water_item.push(it.id);
            }
            _ => {}
        }
    }
    let crossings = plan::bridges(&net, &streets, &water).unwrap_or_default().into_iter().filter(|b| !line_square[b.line as usize]).collect();
    Some(Geometry { net, streets, line_item, line_square, water, water_item, crossings })
}

/// the land: the world less water, squares, rails and green
fn land(p: &Plan, g: &Geometry) -> Vec<Vec<P>> {
    let w = p.world;
    let world = vec![vec![[w[0], w[1]], [w[2], w[1]], [w[2], w[3]], [w[0], w[3]]]];
    let mut cut: Vec<Vec<P>> = Vec::new();
    for body in &g.water {
        cut.extend(body.iter().cloned());
    }
    let rails: Vec<Line> = p.of(Kind::Railway).filter(|r| r.pts.len() >= 2).map(|r| Line::new(r.pts.clone(), r.width.max(plan::MIN_WIDTH))).collect();
    cut.extend(bands(&rails));
    for it in p.items.iter().filter(|i| matches!(i.kind, Kind::Square | Kind::Green) && i.pts.len() >= 3) {
        cut.push(ccw(&it.pts));
    }
    if cut.is_empty() {
        return world;
    }
    let all = region::union(&[Operand::closed(cut)], FillRule::NonZero).map(|c| c.into_iter().map(|x| x.points).collect::<Vec<_>>()).unwrap_or_default();
    region::difference(&[Operand::closed(world.clone()), Operand::closed(all)], FillRule::NonZero).map(|c| c.into_iter().map(|x| x.points).collect()).unwrap_or(world)
}

/// a point inside a block (inside its outer contour, outside its holes)
fn inner_point(b: &Block) -> Option<P> {
    let outer = b.contours.first()?;
    let ok = |q: P| plan::locate(&b.contours, q) == plan::Location::Inside;
    let c = geo::centroid(outer);
    if ok(c) {
        return Some(c);
    }
    let n = outer.len();
    for step in [1.0, 3.0, 0.3] {
        for i in 0..n {
            let (a, z) = (outer[i], outer[(i + 1) % n]);
            let nrm = geo::left(geo::sub(z, a));
            let q = geo::add(geo::lerp(a, z, 0.5), geo::mul(nrm, step));
            if ok(q) {
                return Some(q);
            }
        }
    }
    None
}

/// the defaults of a block's parcels by the ways it fronts most: lanes narrow and shallow, streets wider, country roads
/// wide: (narrowest, widest, depth)
fn defaults(p: &Plan, g: &Geometry, b: &Block) -> (f64, f64, f64) {
    let mut by: BTreeMap<u8, f64> = BTreeMap::new();
    if let (Some(c), Some(f)) = (b.contours.first(), b.facing.first()) {
        for (i, fa) in f.iter().enumerate() {
            let id = g.facing_item(fa);
            let Some(it) = p.get(id) else { continue };
            let class = match it.kind {
                Kind::Lane => 0,
                Kind::Square => 1,
                Kind::Street if it.sub == 2 => 3,
                Kind::Street => 2,
                _ => 4,
            };
            *by.entry(class).or_insert(0.0) += geo::dist(c[i], c[(i + 1) % c.len()]);
        }
    }
    let mut best = (4u8, -1.0);
    for (&k, &l) in &by {
        if l > best.1 {
            best = (k, l);
        }
    }
    match best.0 {
        0 | 1 => (5.0, 10.0, 30.0),
        2 => (7.0, 12.0, 35.0),
        3 => (14.0, 24.0, 45.0),
        _ => (8.0, 14.0, 30.0),
    }
}

fn fnv32(xs: &[i64]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for x in xs {
        for b in x.to_le_bytes() {
            h ^= b as u32;
            h = h.wrapping_mul(0x0100_0193);
        }
    }
    if h == 0 { 1 } else { h }
}

/// a block less what is reserved in it, as blocks (the new edges face nothing: no front there)
fn less(b: &Block, reserved: &[Vec<P>]) -> Vec<Block> {
    if reserved.is_empty() {
        return vec![b.clone()];
    }
    let ops = [Operand::closed(b.contours.clone()), Operand::closed(reserved.to_vec())];
    let Ok(cs) = region::difference(&ops, FillRule::NonZero) else { return vec![b.clone()] };
    let mut outers: Vec<(Vec<P>, Vec<Facing>)> = Vec::new();
    let mut holes: Vec<(Vec<P>, Vec<Facing>)> = Vec::new();
    for c in cs {
        let fac: Vec<Facing> = c.marks.iter().map(|m| {
            if m.operand == 0 {
                b.facing.get(m.contour as usize).and_then(|f| f.get(m.edge as usize)).copied().unwrap_or(Facing::Other)
            } else {
                Facing::Outline
            }
        }).collect();
        if c.points.len() < 3 || fac.len() != c.points.len() {
            continue;
        }
        if geo::area2(&c.points) > 0.0 { outers.push((c.points, fac)) } else { holes.push((c.points, fac)) }
    }
    outers.into_iter().map(|(o, f)| {
        let mut contours = vec![o.clone()];
        let mut facing = vec![f];
        for (h, hf) in &holes {
            if geo::inside(h[0], &o) {
                contours.push(h.clone());
                facing.push(hf.clone());
            }
        }
        let area = plan::area(&contours);
        Block { contours, facing, face: b.face, area, outline: b.outline }
    }).collect()
}

/// the key of a derived thing by its points (to centimetres)
fn key(k: Kind, pts: &[P]) -> (Kind, Vec<i64>) {
    let mut v = Vec::with_capacity(pts.len() * 2);
    for p in pts {
        v.push(cents(p[0]));
        v.push(cents(p[1]));
    }
    (k, v)
}

/// what derive made: the counts and lib/geom's notes
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Derived {
    pub blocks: usize,
    pub parcels: usize,
    pub bridges: usize,
    pub kept: usize,
    /// derived parcels left out because no door could open from them (land locked behind others)
    pub dropped: usize,
    pub notes: Vec<String>,
}

/// the values of a derived parcel from where it lies: on a square a shop, else by a hash of its place; narrow ones
/// timber frame, wide ones brick
fn parcel_values(it: &mut Item, on_square: bool, narrow: bool, h: u32) {
    it.sub = if on_square {
        1
    } else {
        match h % 20 {
            0..=3 => 1,
            4..=6 => 2,
            _ => 0,
        }
    };
    if narrow {
        it.floors = if on_square { [3, 4] } else { [2, 3] };
        it.build = [70, 30, 0, 0];
        it.roof = 0;
    } else {
        it.floors = [3, 3];
        it.build = [0, 40, 60, 0];
        it.roof = if h % 3 == 0 { 3 } else { 1 };
    }
}

/// the plan with its derived blocks, parcels and bridges made again
pub fn derive(p: &Plan) -> Option<(Plan, Derived)> {
    let g = geometry(p)?;
    let mut out = p.clone();
    let mut info = Derived::default();
    for i in g.net.issues.iter().chain(g.streets.issues.iter()) {
        info.notes.push(i.message());
    }
    // what was derived before: by its points (ids to keep) and the blocks' values
    let mut old: BTreeMap<(Kind, Vec<i64>), u32> = BTreeMap::new();
    let mut old_blocks: Vec<Item> = Vec::new();
    for it in p.items.iter().filter(|i| i.derived && matches!(i.kind, Kind::Block | Kind::Parcel | Kind::Bridge)) {
        old.insert(key(it.kind, &it.pts), it.id);
        if it.kind == Kind::Block {
            old_blocks.push(it.clone());
        }
        out.remove(it.id);
    }
    // what is reserved in a block: special buildings and parcels not derived
    let reserved: Vec<(Vec<P>, [f64; 4])> = p.items.iter().filter(|i| (i.kind == Kind::Special || i.kind == Kind::Parcel && !i.derived) && i.pts.len() >= 3)
                                                 .map(|i| (ccw(&i.pts), i.bounds())).collect();
    let land = land(p, &g);
    let blocks = g.streets.blocks(&g.net, Some(&land)).ok()?;
    let fronts = crate::checks::street_fronts(p, &g);
    for i in &blocks.issues {
        info.notes.push(i.message());
    }
    let add = |out: &mut Plan, mut it: Item| {
        it.normalize();
        it.quantize();
        match old.get(&key(it.kind, &it.pts)) {
            Some(&id) => {
                it.id = id;
                out.put(it);
            }
            None => {
                out.add(it);
            }
        }
    };
    for b in &blocks.blocks {
        // (land outside every loop of ways has no face: the open country and the world's edge)
        if b.face.is_none() || b.area > MAX_BLOCK || b.area < MIN_BLOCK || b.contours.is_empty() {
            continue;
        }
        let Some(ip) = inner_point(b) else { continue };
        // its values: from the old derived block that holds its inner point, else the defaults
        let mut bi = Item::new(Kind::Block, 0);
        bi.derived = true;
        bi.pts = open_ring(b.contours[0].clone());
        match old_blocks.iter().find(|o| geo::inside(ip, &o.pts)) {
            Some(o) => {
                bi.pwidths = o.pwidths;
                bi.pdepth = o.pdepth;
                bi.seed = o.seed;
            }
            None => {}
        }
        let (dmin, dmax, ddepth) = defaults(p, &g, b);
        let wmin = if bi.pwidths[0] > 0.0 { bi.pwidths[0] } else { dmin };
        let wmax = if bi.pwidths[1] > 0.0 { bi.pwidths[1].max(wmin) } else { dmax.max(wmin) };
        let depth = if bi.pdepth > 0.0 { bi.pdepth } else { ddepth };
        let seed = if bi.seed != 0 { bi.seed } else { fnv32(&[cents(ip[0]), cents(ip[1])]) };
        info.blocks += 1;
        add(&mut out, bi);
        // its parcels around what is reserved in it
        let bb = geo_bounds(&b.contours[0]);
        let res: Vec<Vec<P>> = reserved.iter().filter(|(_, rb)| geo::boxes_meet(*rb, bb, 0.0)).map(|(r, _)| r.clone()).collect();
        for (k, piece) in less(b, &res).iter().enumerate() {
            let o = ParcelOptions { min_width: wmin, max_width: wmax, max_depth: depth, seed: seed as u64 ^ ((k as u64) << 32), ..ParcelOptions::default() };
            let ps = match plan::parcels(piece, &o) {
                Ok(ps) => ps,
                Err(e) => {
                    info.notes.push(alloc::format!("{} ({} / {})", e.message(), crate::format::shown(ip[0]), crate::format::shown(ip[1])));
                    continue;
                }
            };
            for pc in ps.parcels {
                // a front on a street, a lane or a square (not behind a path only)
                // (a door wants ACCESS_MIN m of it)
                let mut on_square = false;
                let mut reach = 0.0;
                for f in &pc.fronts {
                    let id = g.facing_item(&f.facing);
                    if let Some(w) = p.get(id) {
                        match w.kind {
                            Kind::Square => {
                                on_square = true;
                                reach += f.length;
                            }
                            Kind::Street | Kind::Lane => reach += f.length,
                            _ => {}
                        }
                    }
                }
                let Some(ring) = pc.contours.first() else { continue };
                if reach < crate::checks::ACCESS_MIN || ring.len() < 3 {
                    continue;
                }
                // (and as the access rule sees it: lib/geom at times leaves a parcel the fronts of the land it gave
                // away to its neighbours)
                if crate::checks::front_run(ring, &fronts) < crate::checks::ACCESS_MIN {
                    info.dropped += 1;
                    continue;
                }
                let mut it = Item::new(Kind::Parcel, 0);
                it.derived = true;
                it.pts = open_ring(ring.clone());
                let h = fnv32(&[cents(it.pts[0][0]), cents(it.pts[0][1])]);
                parcel_values(&mut it, on_square, wmax <= 11.0, h);
                info.parcels += 1;
                add(&mut out, it);
            }
        }
    }
    // bridges where a way crosses water and no bridge drawn by hand spans it
    let hand: Vec<&Item> = p.of(Kind::Bridge).filter(|b| !b.derived).collect();
    for c in &g.crossings {
        let way = g.line_item[c.line as usize];
        let spanned = hand.iter().any(|b| (b.way == 0 || b.way == way) && geo::dist_seg(c.from, b.pts[0], b.pts[1]) <= 0.6 && geo::dist_seg(c.to, b.pts[0], b.pts[1]) <= 0.6);
        let Some(w) = p.get(way) else { continue };
        if spanned {
            info.kept += 1;
            continue;
        }
        let total = geo::length(&w.pts, false);
        let mut br = Item::new(Kind::Bridge, if w.kind == Kind::Path { 1 } else { 0 });
        br.derived = true;
        br.pts = vec![geo::at_length(&w.pts, (c.start - BRIDGE_BANK).max(0.0)), geo::at_length(&w.pts, (c.end + BRIDGE_BANK).min(total))];
        br.width = w.band_width();
        br.way = way;
        br.water = g.water_item.get(c.water as usize).copied().unwrap_or(0);
        info.bridges += 1;
        add(&mut out, br);
    }
    Some((out, info))
}

fn geo_bounds(r: &[P]) -> [f64; 4] {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for q in r {
        b = [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[0]), b[3].max(q[1])];
    }
    b
}

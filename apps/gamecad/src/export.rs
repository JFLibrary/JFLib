// export -- the plan as a JFScript module (citymap.jfs) for the town modules of game 2 (apps/game2/content): plain
// lists of maps that `import("citymap.jfs")` gives them, nothing JFScript does not read today.  The plan is the one
// truth for the town's layout, so the module is complete and stable: every object of every kind, sorted by id, a
// line each, numbers to the centimetre; the same plan gives the same bytes.
//
// Coordinates are game 2's ground: [x, z] in metres, x east, z south (z = -y of the plan; a yaw of 0 looks along
// -z, north).  Rings are counter-clockwise seen from above (in the numbers of [x, z] their signed area is negative).
// A parcel's front is the edge from `a` to `b` along its ring: the parcel lies to its left seen from above, the way
// or square it faces (`way`) to its right.  (GC3) `street_areas`: the street area with its junctions as lib/geom
// derives it from the ways.  Heights come with GC5.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::checks::Report;
use crate::format::num;
use crate::geo::{area2, length, P};
use crate::model::*;

/// the module's version (its fields only grow within a version)
pub const VERSION: u32 = 1;

/// a plan point as game 2's [x, z]
fn xz(p: P) -> String {
    format!("[{}, {}]", num(p[0]), num(-p[1]))
}

fn list(ps: &[P]) -> String {
    let v: Vec<String> = ps.iter().map(|p| xz(*p)).collect();
    format!("[{}]", v.join(", "))
}

/// a JFScript string literal
fn s(t: &str) -> String {
    let mut o = String::with_capacity(t.len() + 2);
    o.push('"');
    for c in t.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '$' => o.push_str("\\$"),
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            '\r' => o.push_str("\\r"),
            _ => o.push(c),
        }
    }
    o.push('"');
    o
}

fn ends(it: &Item) -> String {
    match it.open {
        OPEN_START => String::from("[\"start\"]"),
        OPEN_END => String::from("[\"end\"]"),
        0 => String::from("[]"),
        _ => String::from("[\"start\", \"end\"]"),
    }
}

/// a ring counter-clockwise (seen from above) and where its edge i went
fn ccw(ring: &[P]) -> (Vec<P>, bool) {
    if area2(ring) >= 0.0 {
        (ring.to_vec(), false)
    } else {
        let mut r = ring.to_vec();
        r.reverse();
        (r, true)
    }
}

fn edge_after(i: usize, n: usize, reversed: bool) -> usize {
    if reversed { (2 * n - 2 - i) % n } else { i }
}

/// the export of a plan (with its check report: the fronts and the tram's streets); `source`: the plan's file name
pub fn jfs(p: &Plan, rep: &Report, source: &str) -> String {
    let mut o = String::with_capacity(4096 + p.items.len() * 200);
    o.push_str(&format!("// citymap.jfs -- the plan {} of GameCAD ({}), written by GameCAD's export.\n", s(&p.name), source));
    o.push_str("// Do not edit: draw in GameCAD and export again (apps/gamecad/README.md).\n");
    o.push_str("// Ground coordinates of game 2: [x, z] in metres, x east, z south; rings counter-clockwise seen from above;\n");
    o.push_str("// a parcel's front runs from a to b with the parcel on its left (seen from above), its way on its right.\n\n");
    o.push_str(&format!("let version = {VERSION}\n"));
    o.push_str(&format!("let name = {}\n", s(&p.name)));
    o.push_str(&format!("let world = {{x0: {}, z0: {}, x1: {}, z1: {}}}\n", num(p.world[0]), num(-p.world[3]), num(p.world[2]), num(-p.world[1])));
    let section = |o: &mut String, name: &str, rows: Vec<String>| {
        o.push_str(&format!("\nlet {name} = [\n"));
        for r in rows {
            o.push_str("  ");
            o.push_str(&r);
            o.push_str(",\n");
        }
        o.push_str("]\n");
    };
    let head = |it: &Item| format!("id: {}, name: {}", it.id, s(&it.name));
    let rows = |k: Kind, f: &dyn Fn(&Item) -> String| -> Vec<String> { p.of(k).map(|it| format!("{{{}, {}}}", head(it), f(it))).collect() };

    section(&mut o, "streets", rows(Kind::Street, &|it| {
        format!("class: {}, width: {}, sidewalk: {}, full_width: {}, surface: {}, radius: {}, tram: {}, dead_ends: {}, length: {}, points: {}", s(it.sub_token()),
                num(it.width), num(it.sidewalk), num(it.band_width()), s(SURFACES[it.surface as usize].token), num(it.radius), rep.tram_streets.contains(&it.id), ends(it),
                num(length(&it.pts, false)), list(&it.pts))
    }));
    section(&mut o, "lanes", rows(Kind::Lane, &|it| {
        format!("width: {}, surface: {}, radius: {}, dead_ends: {}, length: {}, points: {}", num(it.width), s(SURFACES[it.surface as usize].token), num(it.radius),
                ends(it), num(length(&it.pts, false)), list(&it.pts))
    }));
    section(&mut o, "paths", rows(Kind::Path, &|it| {
        format!("kind: {}, width: {}, surface: {}, radius: {}, dead_ends: {}, length: {}, points: {}", s(it.sub_token()), num(it.width),
                s(SURFACES[it.surface as usize].token), num(it.radius), ends(it), num(length(&it.pts, false)), list(&it.pts))
    }));
    section(&mut o, "trams", rows(Kind::Tram, &|it| {
        // its stops along it
        let mut stops: Vec<(f64, &Item)> = p.of(Kind::Point).filter(|x| x.sub == POINT_STOP && (x.line == it.id || x.line == 0 && nearest_tram(p, x) == it.id))
                                             .map(|x| (crate::geo::closest_on_line(x.pts[0], &it.pts, false).3, x)).collect();
        stops.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(core::cmp::Ordering::Equal).then(a.1.id.cmp(&b.1.id)));
        let st: Vec<String> = stops.iter().map(|(along, x)| format!("{{id: {}, name: {}, at: {}, along: {}}}", x.id, s(&x.name), xz(x.pts[0]), num(*along))).collect();
        format!("length: {}, points: {}, stops: [{}]", num(length(&it.pts, false)), list(&it.pts), st.join(", "))
    }));
    section(&mut o, "railways", rows(Kind::Railway, &|it| format!("tracks: {}, width: {}, points: {}", it.tracks, num(it.width), list(&it.pts))));
    section(&mut o, "rivers", rows(Kind::River, &|it| {
        let w: Vec<String> = (0..it.pts.len()).map(|k| num(it.width_at(k))).collect();
        format!("kind: {}, points: {}, widths: [{}]", s(it.sub_token()), list(&it.pts), w.join(", "))
    }));
    section(&mut o, "waters", rows(Kind::Water, &|it| format!("kind: {}, ring: {}", s(it.sub_token()), list(&ccw(&it.pts).0))));
    section(&mut o, "squares", rows(Kind::Square, &|it| {
        format!("kind: {}, surface: {}, ring: {}", s(it.sub_token()), s(SURFACES[it.surface as usize].token), list(&ccw(&it.pts).0))
    }));
    section(&mut o, "blocks", rows(Kind::Block, &|it| {
        format!("derived: {}, parcel_widths: [{}, {}], parcel_depth: {}, seed: {}, ring: {}", it.derived, num(it.pwidths[0]), num(it.pwidths[1]), num(it.pdepth), it.seed,
                list(&ccw(&it.pts).0))
    }));
    let front = |it: &Item, ring: &[P], reversed: bool| -> String {
        match rep.fronts.get(&it.id) {
            Some(&(e, way, l)) => {
                let n = ring.len();
                let k = edge_after(e as usize, n, reversed);
                let kind = p.get(way).map_or("", |w| w.kind.info().token);
                format!("{{edge: {}, a: {}, b: {}, way: {}, way_kind: {}, length: {}}}", k, xz(ring[k]), xz(ring[(k + 1) % n]), way, s(kind), num(l))
            }
            None => String::from("nil"),
        }
    };
    section(&mut o, "parcels", rows(Kind::Parcel, &|it| {
        let (ring, rev) = ccw(&it.pts);
        let b = it.build;
        format!("use: {}, floors: [{}, {}], build: {{timber: {}, plaster: {}, brick: {}, sandstone: {}}}, roof: {}, derived: {}, area: {}, ring: {}, front: {}",
                s(it.sub_token()), it.floors[0], it.floors[1], b[0], b[1], b[2], b[3], s(ROOFS[it.roof as usize].token), it.derived, num(crate::geo::area(&ring)),
                list(&ring), front(it, &ring, rev))
    }));
    section(&mut o, "specials", rows(Kind::Special, &|it| {
        let (ring, rev) = ccw(&it.pts);
        format!("kind: {}, derived: {}, area: {}, ring: {}, front: {}", s(it.sub_token()), it.derived, num(crate::geo::area(&ring)), list(&ring), front(it, &ring, rev))
    }));
    section(&mut o, "greens", rows(Kind::Green, &|it| format!("kind: {}, ring: {}", s(it.sub_token()), list(&ccw(&it.pts).0))));
    section(&mut o, "walls", rows(Kind::Wall, &|it| format!("kind: {}, height: {}, closed: {}, points: {}", s(it.sub_token()), num(it.width), it.closed, list(&it.pts))));
    section(&mut o, "points", rows(Kind::Point, &|it| {
        let line = if it.sub == POINT_STOP { format!("{}", if it.line != 0 { it.line } else { nearest_tram(p, it) }) } else { String::from("nil") };
        format!("kind: {}, at: {}, bearing: {}, line: {}", s(it.sub_token()), xz(it.pts[0]), num(it.angle), line)
    }));
    section(&mut o, "bridges", rows(Kind::Bridge, &|it| {
        let way = if it.way != 0 { it.way } else { found_way(p, it) };
        format!("kind: {}, derived: {}, width: {}, a: {}, b: {}, way: {}, water: {}", s(it.sub_token()), it.derived, num(it.width), xz(it.pts[0]), xz(it.pts[1]), way,
                it.water)
    }));
    // (GC3) the street area: lib/geom's pieces, each a way's stretch or a junction (its first way), rings
    // counter-clockwise from above, holes the other way
    let mut areas: Vec<String> = Vec::new();
    if let Some(g) = crate::derive::geometry(p) {
        for pc in &g.streets.pieces {
            if let geom::plan::Owner::Edge(e) = pc.owner {
                if g.net.edges.get(e as usize).is_some_and(|ed| g.line_square[ed.line as usize]) {
                    continue;
                }
            }
            let junction = matches!(pc.owner, geom::plan::Owner::Node(_));
            let rings: Vec<String> = pc.contours.iter().map(|c| list(c)).collect();
            areas.push(format!("{{way: {}, junction: {}, area: {}, rings: [{}]}}", g.piece_item(pc.owner), junction, num(pc.area), rings.join(", ")));
        }
    }
    section(&mut o, "street_areas", areas);
    match p.of(Kind::Point).find(|i| i.sub == POINT_START) {
        Some(st) => o.push_str(&format!("\nlet start = {{id: {}, at: {}, bearing: {}}}\n", st.id, xz(st.pts[0]), num(st.angle))),
        None => o.push_str("\nlet start = nil\n"),
    }
    o
}

/// the tram line nearest a stop (0: none)
fn nearest_tram(p: &Plan, stop: &Item) -> u32 {
    let mut best = (f64::MAX, 0u32);
    for l in p.of(Kind::Tram) {
        let d = crate::geo::closest_on_line(stop.pts[0], &l.pts, false).0;
        if d < best.0 {
            best = (d, l.id);
        }
    }
    best.1
}

/// the way a bridge without one lies on (0: none)
fn found_way(p: &Plan, br: &Item) -> u32 {
    p.items.iter().find(|w| (w.kind.is_way() || w.kind == Kind::Railway) && crate::geo::closest_on_line(br.pts[0], &w.pts, false).0 <= 0.6
                        && crate::geo::closest_on_line(br.pts[1], &w.pts, false).0 <= 0.6).map_or(0, |w| w.id)
}

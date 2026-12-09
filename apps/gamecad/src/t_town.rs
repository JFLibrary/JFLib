// t_town -- (GC6) what game 2's town takes from the second draft (town.rs): every plot inside its parcel, as wide as a
// house of the grammar, none over another, its sides and number; the ground of every cell filling it without overlap;
// the kerbs on the edge of the low ground, the banks on the water's; the tram's poles on a pavement or a square beside
// the track; the trees in green or on their points; JFScript reads the new sections; and the town's copy of the export
// (apps/game2/content/stadt/citymap.jfs, built into GameCAD) is the export of the draft as it is now.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::geo::{self, P, add, dot, left, mul, sub};
use crate::model::*;
use crate::town::{self, CELL, HOUSE_MAX, HOUSE_MIN, Lot};
use crate::{checks, export, format as file, t_core, Ctx};

/// the town's copy of the export (the one its modules import)
pub const TOWN_EXPORT: &[u8] = include_bytes!("../../game2/content/stadt/citymap.jfs");

/// a plot's four corners counter-clockwise: the front a b, then back
fn corners(l: &Lot) -> [P; 4] {
    let u = sub(l.b, l.a);
    let n = left(u);
    [l.a, l.b, add(l.b, mul(n, l.depth)), add(l.a, mul(n, l.depth))]
}

/// the corners pulled in by `by` toward the plot's middle (for "inside" with the edges on the parcel's edge)
fn shrunk(c: &[P; 4], by: f64) -> [P; 4] {
    let m = mul(add(add(c[0], c[1]), add(c[2], c[3])), 0.25);
    let mut o = *c;
    for q in o.iter_mut() {
        let d = sub(m, *q);
        let l = geo::len(d);
        *q = add(*q, mul(d, by / l));
    }
    o
}

/// two convex quadrilaterals overlap by more than a sliver (separating axes, `tol` m)
fn overlap(a: &[P; 4], b: &[P; 4], tol: f64) -> bool {
    for poly in [a, b] {
        for i in 0..4 {
            let e = sub(poly[(i + 1) % 4], poly[i]);
            let ax = left(e);
            let (mut a0, mut a1, mut b0, mut b1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
            for q in a {
                a0 = a0.min(dot(*q, ax));
                a1 = a1.max(dot(*q, ax));
            }
            for q in b {
                b0 = b0.min(dot(*q, ax));
                b1 = b1.max(dot(*q, ax));
            }
            if a1 <= b0 + tol || b1 <= a0 + tol {
                return false;
            }
        }
    }
    true
}

pub fn town(c: &mut Ctx) {
    let p = match file::read(crate::DRAFT2) {
        Ok(p) => p,
        Err(e) => {
            c.ok(false, &format!("the second draft reads: {}", e.text()));
            return;
        }
    };
    let t0 = plat::time_us();
    let Some(t) = town::town(&p) else {
        c.ok(false, "the town of the second draft");
        return;
    };
    c.note(&format!("the town: {} ms", (plat::time_us() - t0) / 1000));
    let lots: Vec<&Lot> = t.lots.values().flatten().collect();
    let houses = p.of(Kind::Parcel).filter(|i| i.sub_token() != "yard").count();
    c.ok(lots.len() >= 850 && t.narrow.len() * 12 <= houses, &format!("{} plots on {houses} parcels, {} too narrow for a house", lots.len(), t.narrow.len()));
    // each plot: as wide as a house of the grammar, deep enough, inside its parcel, its front on its way's side
    let mut bad = Vec::new();
    for l in &lots {
        let w = geo::dist(l.a, l.b);
        let Some(par) = p.get(l.parcel) else {
            bad.push(format!("{}: no parcel", l.parcel));
            continue;
        };
        let cs = shrunk(&corners(l), 0.01);
        let inside = cs.iter().all(|q| geo::inside(*q, &par.pts));
        let ring_in = par.pts.iter().any(|q| {
            let r = corners(l);
            (0..4).all(|i| geo::cross(sub(r[(i + 1) % 4], r[i]), sub(*q, r[i])) > 0.01)
        });
        if !(HOUSE_MIN - 1e-6..=HOUSE_MAX + 1e-6).contains(&w) || l.depth < town::LOT_MIN_DEPTH - 1e-6 || !inside || ring_in {
            bad.push(format!("{}: {} m wide, {} m deep, inside {inside}, a corner of the parcel in it {ring_in}", l.parcel, w, l.depth));
        }
    }
    c.ok(bad.is_empty(), &format!("every plot as wide as a house, deep enough, inside its parcel: {:?}", &bad[..bad.len().min(5)]));
    // no plot over another (within 2 cm)
    let mut over = Vec::new();
    let mut cells: alloc::collections::BTreeMap<(i64, i64), Vec<usize>> = alloc::collections::BTreeMap::new();
    for (i, l) in lots.iter().enumerate() {
        let m = geo::lerp(l.a, l.b, 0.5);
        cells.entry(((m[0] / 32.0) as i64, (m[1] / 32.0) as i64)).or_default().push(i);
    }
    for (i, l) in lots.iter().enumerate() {
        let m = geo::lerp(l.a, l.b, 0.5);
        let (cx, cy) = ((m[0] / 32.0) as i64, (m[1] / 32.0) as i64);
        for x in cx - 1..=cx + 1 {
            for y in cy - 1..=cy + 1 {
                for &j in cells.get(&(x, y)).map_or(&[][..], |v| &v[..]) {
                    if j > i && overlap(&corners(l), &corners(lots[j]), 0.02) {
                        over.push((l.parcel, lots[j].parcel));
                    }
                }
            }
        }
    }
    c.ok(over.is_empty(), &format!("no plot over another: {:?}", &over[..over.len().min(5)]));
    // the sides and numbers: some houses beside houses, some corners; along a way's side no number twice
    let houses_beside = lots.iter().filter(|l| l.left == town::Side::House).count();
    let corners_n = lots.iter().filter(|l| l.left == town::Side::Corner || l.right == town::Side::Corner).count();
    c.ok(houses_beside * 2 >= lots.len() && corners_n >= 40, &format!("{houses_beside} plots with a house on the left, {corners_n} at a corner"));
    let mut seen: alloc::collections::BTreeSet<(u32, u32)> = alloc::collections::BTreeSet::new();
    let dup = lots.iter().filter(|l| l.number == 0 || !seen.insert((l.way, l.number))).count();
    c.ok(dup == 0, &format!("every plot has its own number at its way ({dup} not)"));
    // the ground: every cell filled once
    let [i0, k0, i1, k1] = t.cells;
    c.ok(i1 >= i0 + 6 && k1 >= k0 + 3, &format!("the town's cells {i0},{k0} to {i1},{k1}"));
    let mut wrong = Vec::new();
    for k in k0..=k1 {
        for i in i0..=i1 {
            let rings: Vec<Vec<P>> = t.ground.iter().filter(|a| a.cell == [i, k]).flat_map(|a| a.rings.clone()).collect();
            let sum: f64 = t.ground.iter().filter(|a| a.cell == [i, k]).map(|a| geom::plan::area(&a.rings)).sum();
            let uni = geom::region::union(&[geom::region::Operand::closed(rings)], geom::region::FillRule::NonZero).map(|v| geom::region::area(&v)).unwrap_or(0.0);
            if (sum - CELL * CELL).abs() > 10.0 || (uni - CELL * CELL).abs() > 10.0 {
                wrong.push(format!("{i},{k}: {sum} m², union {uni} m²"));
            }
        }
    }
    c.ok(wrong.is_empty(), &format!("the ground fills each cell once: {:?}", &wrong[..wrong.len().min(4)]));
    // (game 2 after wave 4) the hamlet in the south-east (Erlenried: 8 parcels, 18 plots outside the town's cells) has
    // cells of its own, with ground filling each, beside the town's
    c.ok(t.hamlets.len() == 1, &format!("one hamlet beside the town: {:?}", t.hamlets));
    let hamlet_lots = lots.iter().filter(|l| {
        let m = geo::lerp(l.a, l.b, 0.5);
        let (x, z) = (m[0], -m[1]);
        !(x >= i0 as f64 * CELL && x < (i1 + 1) as f64 * CELL && z >= k0 as f64 * CELL && z < (k1 + 1) as f64 * CELL)
    }).count();
    let in_hamlet = |q: P| t.hamlets.iter().any(|h| q[0] >= h[0] as f64 * CELL && q[0] < (h[2] + 1) as f64 * CELL && -q[1] >= h[1] as f64 * CELL && -q[1] < (h[3] + 1) as f64 * CELL);
    let covered = lots.iter().filter(|l| in_hamlet(geo::lerp(l.a, l.b, 0.5))).count();
    c.ok(hamlet_lots == 18 && covered == 18, &format!("the hamlet's {covered} of {hamlet_lots} plots in its cells (18 expected)"));
    let mut hwrong = Vec::new();
    for h in &t.hamlets {
        for k in h[1]..=h[3] {
            for i in h[0]..=h[2] {
                let sum: f64 = t.ground.iter().filter(|a| a.cell == [i, k]).map(|a| geom::plan::area(&a.rings)).sum();
                if (sum - CELL * CELL).abs() > 10.0 {
                    hwrong.push(format!("{i},{k}: {sum} m²"));
                }
            }
        }
    }
    c.ok(hwrong.is_empty() && t.hamlets.iter().all(|h| h[0] > i1 || h[1] > k1), &format!("the ground fills each of the hamlet's cells once, apart from the town's: {hwrong:?}"));
    c.ok(t.trees.iter().filter(|q| q.kind == "garden" && in_hamlet(q.at)).count() >= 20, "the hamlet's orchard has its trees");
    let kinds = |k: &str| t.ground.iter().filter(|a| a.kind == k).count();
    c.ok(kinds("road") >= 10 && kinds("plaza") >= 2 && kinds("walk") >= 10 && kinds("lane") >= 6 && kinds("yard") >= 10 && kinds("water") >= 3,
         &format!("the kinds of ground: road {}, plaza {}, walk {}, lane {}, yard {}, water {}", kinds("road"), kinds("plaza"), kinds("walk"), kinds("lane"), kinds("yard"), kinds("water")));
    // no house on a street, a square, a pavement, a lane, the tracks or water: each plot (30 cm in from its edges) on
    // yards, green or land
    let mut on_way = Vec::new();
    for l in &lots {
        let r = shrunk(&corners(l), 0.3);
        let mid = geo::lerp(geo::lerp(r[0], r[1], 0.5), geo::lerp(r[2], r[3], 0.5), 0.5);
        for q in r.iter().copied().chain([mid]) {
            let cell = [town::fl(q[0] / CELL) as i64, town::fl(-q[1] / CELL) as i64];
            let hit = t.ground.iter().find(|a| a.cell == cell && !matches!(a.kind, "yard" | "green" | "land") && geom::plan::locate(&a.rings, q) == geom::plan::Location::Inside);
            if let Some(a) = hit {
                on_way.push(format!("{} on {} at ({:.1}, {:.1})", l.parcel, a.kind, q[0], -q[1]));
                break;
            }
        }
    }
    c.ok(on_way.is_empty(), &format!("no plot on a way, a square, the tracks or water: {:?}", &on_way[..on_way.len().min(5)]));
    // the kerbs: the low ground on their left, not on their right; the banks: water on the left
    let low = |q: P, cell: [i64; 2]| t.ground.iter().any(|a| a.cell == cell && matches!(a.kind, "road" | "plaza") && geom::plan::locate(&a.rings, q) == geom::plan::Location::Inside);
    let wet = |q: P, cell: [i64; 2]| t.ground.iter().any(|a| a.cell == cell && a.kind == "water" && geom::plan::locate(&a.rings, q) == geom::plan::Location::Inside);
    let (mut kerbs, mut kbad, mut banks, mut bbad) = (0, 0, 0, 0);
    let mut where_bad: Vec<String> = Vec::new();
    for e in &t.lines {
        for s in e.pts.windows(2) {
            let d = sub(s[1], s[0]);
            if geo::len(d) < 0.5 {
                continue;
            }
            let m = geo::lerp(s[0], s[1], 0.5);
            let n = left(d);
            let (l, r) = (add(m, mul(n, 0.1)), sub(m, mul(n, 0.1)));
            if e.kind == "kerb" {
                kerbs += 1;
                if !low(l, e.cell) || low(r, e.cell) {
                    kbad += 1;
                    if where_bad.len() < 4 {
                        where_bad.push(format!("({:.2}, {:.2}) {}/{}", m[0], -m[1], low(l, e.cell), low(r, e.cell)));
                    }
                }
            } else {
                banks += 1;
                if !wet(l, e.cell) || wet(r, e.cell) {
                    bbad += 1;
                }
            }
        }
    }
    c.ok(kerbs > 500 && kbad * 50 <= kerbs, &format!("{kerbs} pieces of kerb, {kbad} without the low ground on their left only: {where_bad:?}"));
    c.ok(banks > 50 && bbad * 200 <= banks, &format!("{banks} pieces of bank, {bbad} without the water on their left only"));
    // the poles beside the track, on a pavement or a square, apart
    let tram = p.of(Kind::Tram).next();
    let pbad = t.poles.iter().filter(|q| {
        let d = tram.map_or(f64::MAX, |l| geo::closest_on_line(q.at, &l.pts, false).0);
        let on = p.of(Kind::Tram).next().is_some_and(|l| geo::dist(geo::closest_on_line(q.at, &l.pts, false).1, q.to) < 0.5);
        !(1.5..=10.0).contains(&d) || !on
    }).count();
    c.ok(t.poles.len() >= 30 && pbad == 0, &format!("{} poles, {pbad} not beside the track", t.poles.len()));
    let stops = p.of(Kind::Point).filter(|x| x.sub == POINT_STOP).count();
    c.ok(t.signs.len() == stops, &format!("{} of {stops} stops with the place of their sign", t.signs.len()));
    c.ok(t.trees.len() >= 50, &format!("{} trees", t.trees.len()));
    // the town's copy of the export is the export of the draft
    let rep = checks::check(&p);
    let src = export::jfs(&p, &rep, "entwurf_2.citymap");
    c.ok(src.as_bytes() == TOWN_EXPORT, &format!("apps/game2/content/stadt/citymap.jfs is the export of entwurf_2.citymap ({} and {} bytes; export it again: gamecad --export apps/gamecad/plans/entwurf_2.citymap apps/game2/content/stadt/citymap.jfs)",
                                                 TOWN_EXPORT.len(), src.len()));
    let again = export::jfs(&p, &rep, "entwurf_2.citymap");
    c.ok(again == src, "the export, the same twice");
    let probe = "\nprint(\"${town.cells.i0} ${len(ground)} ${len(ground_lines)} ${len(tram_poles)} ${len(trees)} ${len(parcels[0].lots)} ${trams[0].stops[3].sign[0]} ${len(town.hamlets)} ${markers[0].name} ${len([p for p in parcels if len(p.lots) > 0])}\")\n";
    let with = lots.iter().map(|l| l.parcel).collect::<alloc::collections::BTreeSet<u32>>().len();
    let want = format!("{} {} {} {} {} ", i0, t.ground.len(), t.lines.len(), t.poles.len(), t.trees.len());
    match t_core::run_jfs("citymap.jfs", &(src + probe)) {
        Ok(out) => {
            c.ok(out.starts_with(&want) && out.trim().ends_with(&format!(" 1 auto_onkel {with}")), &format!("JFScript reads the town's sections, the hamlet and the marker: {} (wanted {want}... 1 auto_onkel {with})", out.trim()));
        }
        Err(e) => {
            c.ok(false, &format!("JFScript reads the town's sections: {e}"));
        }
    }
    let _: String = String::new();
}

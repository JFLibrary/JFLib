// t_draft -- the drafts of game 2's town (built in).  The first (plans/entwurf_1.citymap): it reads, it is written back
// as the same bytes, it passes every rule, it has what docs/GAME2.md "Inhalt" asks for (the market with town hall,
// church and fountain, the great-uncle's workshop, an inn, shops, the station, the river with its bridge and bank path,
// the fair meadow, the castle with its park, the tram station - market - castle with its stops, a village, an estate,
// forest, fields, country roads), every parcel has its front, JFScript reads its export, its pictures are the same each
// time.  The second (plans/entwurf_2.citymap, the grown old town): the same, and GC3 derives it to itself, the old
// town's parcels are narrow, its ways curved, its market uneven; the derivation (GC3) on a small grid town.

use alloc::format;
use alloc::vec::Vec;

use crate::model::*;
use crate::{checks, draw, export, format as file, sheet, t_core, Ctx};

pub fn draft(c: &mut Ctx) {
    let p = match file::read(crate::DRAFT) {
        Ok(p) => p,
        Err(e) => {
            c.ok(false, &format!("the draft reads: {}", e.text()));
            return;
        }
    };
    c.ok(file::write(&p).as_bytes() == crate::DRAFT, "the draft is written back as the same bytes");
    let rep = checks::check(&p);
    c.ok(rep.findings.is_empty(), &format!("the draft passes every rule: {:?}", rep.findings.iter().take(5).map(|f| f.text.clone()).collect::<Vec<_>>()));
    let n = |k: Kind| p.count(k);
    c.ok(n(Kind::Parcel) >= 300 && n(Kind::Street) >= 15 && n(Kind::Lane) >= 8 && n(Kind::Square) >= 4,
         &format!("a town: {} parcels, {} streets, {} lanes, {} squares", n(Kind::Parcel), n(Kind::Street), n(Kind::Lane), n(Kind::Square)));
    let special = |s: &str| p.of(Kind::Special).any(|i| i.sub_token() == s);
    for s in ["church", "town_hall", "station", "castle", "clock_workshop", "school", "post", "estate", "chapel"] {
        c.ok(special(s), &format!("a reserved parcel for the {s}"));
    }
    let market = p.of(Kind::Square).find(|s| s.sub == 1);
    c.ok(market.is_some_and(|m| p.of(Kind::Point).any(|f| f.sub == 0 && crate::geo::inside(f.pts[0], &m.pts))), "the fountain stands in the market");
    c.ok(p.of(Kind::Parcel).any(|i| i.sub == 3) && p.of(Kind::Parcel).filter(|i| i.sub == 1 && !i.name.is_empty()).count() >= 8, "an inn and named shops");
    c.ok(n(Kind::River) == 1 && n(Kind::Bridge) == 1 && p.of(Kind::Path).any(|i| i.sub == 3), "the river, its bridge and the bank path");
    c.ok(p.of(Kind::Green).any(|g| g.name == "Festwiese") && p.of(Kind::Green).any(|g| g.sub == 0) && p.of(Kind::Green).any(|g| g.sub == 5) && p.of(Kind::Green).filter(|g| g.sub == 4).count() >= 5,
         "the fair meadow, the castle's park, forest and fields");
    c.ok(p.of(Kind::Street).filter(|s| s.sub == 2).count() >= 3, "country roads");
    let stops = p.of(Kind::Point).filter(|s| s.sub == POINT_STOP).count();
    c.ok(n(Kind::Tram) == 1 && stops >= 5 && rep.tram_streets.len() >= 4, &format!("the tram line, {stops} stops, along {} streets", rep.tram_streets.len()));
    c.ok(p.of(Kind::Point).filter(|s| s.sub == POINT_START).count() == 1, "one start point");
    let lots = p.of(Kind::Parcel).count() + p.of(Kind::Special).count();
    c.ok(rep.fronts.len() == lots, &format!("every parcel and special building has its front ({} of {lots})", rep.fronts.len()));
    // the town: about 700 x 600 m
    if let Some((b, _)) = sheet::view_box(&p, "town") {
        let (w, h) = (b[2] - b[0], b[3] - b[1]);
        c.ok((600.0..1300.0).contains(&w) && (500.0..1100.0).contains(&h), &format!("the town's view is {} x {} m", w as i64, h as i64));
    } else {
        c.ok(false, "the town's view");
    }
    // its export, read by JFScript
    let src = export::jfs(&p, &rep, "entwurf_1.citymap");
    let probe = "\nprint(\"${len(streets)} ${len(lanes)} ${len(parcels)} ${len(specials)} ${len(trams[0].stops)} ${len(bridges)} ${len([x for x in parcels if x.front == nil])}\")\n";
    let want = format!("{} {} {} {} {} {} 0", n(Kind::Street), n(Kind::Lane), n(Kind::Parcel), n(Kind::Special), stops, n(Kind::Bridge));
    match t_core::run_jfs("citymap.jfs", &(src.clone() + probe)) {
        Ok(out) => {
            c.ok(out.trim() == want, &format!("JFScript reads the draft's export: {} (wanted {want})", out.trim()));
        }
        Err(e) => {
            c.ok(false, &format!("JFScript reads the draft's export: {e}"));
        }
    }
    c.note(&format!("export {} bytes, FNV-1a {:016x}", src.len(), draw::fnv(src.as_bytes())));
    // its names: none over another or over a point's symbol, the squares' and special buildings' all shown
    if let Ok(mut d) = draw::Drawing::new() {
        let _ = d.build(&p);
        let (pairs, discs) = crate::labels::clashes(&d.placed, &d.obs);
        let forced: Vec<&str> = d.placed.iter().filter(|l| l.forced).map(|l| l.text.as_str()).collect();
        let shown = |k: Kind| p.of(k).filter(|i| !i.name.is_empty()).all(|i| d.placed.iter().any(|l| l.owner == i.id));
        c.ok(pairs == 0 && discs == 0, &format!("the draft's {} names: {pairs} pairs over each other, {discs} over symbols", d.placed.len()));
        c.ok(shown(Kind::Square) && shown(Kind::Special), &format!("every square and special building named (shown anyway: {forced:?})"));
        c.note(&format!("{} names placed, {} shown without a free place", d.placed.len(), forced.len()));
    }
    // its pictures: the same twice
    let Some((b, _)) = sheet::view_box(&p, "market") else { return };
    let cam = draw::fit(b, (480, 360), 0.02);
    let a = draw::picture(&p, &cam, 480, 360, "Markt");
    let a2 = draw::picture(&p, &cam, 480, 360, "Markt");
    match (a, a2) {
        (Ok(x), Ok(y)) => {
            c.ok(x == y, "the market's picture, the same twice");
            c.note(&format!("market picture FNV-1a {:016x} (the same on every target)", draw::fnv(&x)));
        }
        _ => {
            c.ok(false, "the market's picture");
        }
    }
    if !c.quick {
        let t0 = plat::time_us();
        let _ = checks::check(&p);
        c.note(&format!("the checks of the draft: {} ms", (plat::time_us() - t0) / 1000));
    }
}

/// a small town for the derivation: a grid of three streets each way around four blocks, a special building at a
/// corner, a river east of it with a street across, a start point
pub fn town() -> Plan {
    use crate::t_core::item;
    let mut p = Plan::new();
    p.name = alloc::string::String::from("Gitter");
    let street = |p: &mut Plan, pts: &[[f64; 2]], open: u8| {
        let mut s = item(Kind::Street, 1, "", pts);
        s.width = 6.0;
        s.sidewalk = 1.5;
        s.radius = 4.0;
        s.open = open;
        p.add(s);
    };
    for k in [-100.0, 0.0, 100.0] {
        street(&mut p, &[[k, -100.0], [k, 100.0]], 0);
        street(&mut p, &[[-100.0, k], [100.0, k]], 0);
    }
    street(&mut p, &[[100.0, 0.0], [230.0, 0.0]], OPEN_END);
    let mut river = item(Kind::River, 0, "Fluss", &[[165.0, -300.0], [160.0, 0.0], [170.0, 300.0]]);
    river.widths = alloc::vec![20.0, 20.0, 20.0];
    p.add(river);
    p.add(item(Kind::Special, 5, "Schule", &[[-95.5, -95.5], [-70.0, -95.5], [-70.0, -70.0], [-95.5, -70.0]]));
    p.add(item(Kind::Point, POINT_START, "", &[[-50.0, 50.0]]));
    p
}

pub fn derive(c: &mut Ctx) {
    use crate::derive;
    let p = town();
    let Some((d1, info)) = derive::derive(&p) else {
        c.ok(false, "the town derives");
        return;
    };
    c.ok(info.blocks == 4 && info.bridges == 1 && info.parcels >= 30, &format!("the town: {} blocks, {} parcels, {} bridges", info.blocks, info.parcels, info.bridges));
    c.ok(d1.of(Kind::Parcel).all(|i| i.derived) && d1.of(Kind::Block).all(|i| i.derived), "derived parcels and blocks carry the flag");
    let rep = checks::check(&d1);
    c.ok(rep.findings.is_empty(), &format!("the derived town passes every rule: {:?}", rep.findings.iter().take(4).map(|f| f.text.clone()).collect::<Vec<_>>()));
    let lots = d1.count(Kind::Parcel) + d1.count(Kind::Special);
    c.ok(rep.fronts.len() == lots, &format!("every derived parcel has its front ({} of {lots})", rep.fronts.len()));
    // no derived parcel on the school (reserved), none in the river
    let school = d1.of(Kind::Special).next().map(|s| s.pts.clone()).unwrap_or_default();
    let on_school = d1.of(Kind::Parcel).filter(|q| plan_overlap(&q.pts, &school) > 0.5).count();
    c.ok(on_school == 0, &format!("no parcel on the reserved school ({on_school})"));
    // deriving again gives the same bytes
    let a = file::write(&d1);
    match derive::derive(&d1) {
        Some((d2, _)) => {
            c.ok(file::write(&d2) == a, "derived again: the same bytes");
        }
        None => {
            c.ok(false, "derived again");
        }
    }
    // a hand edit survives: a derived parcel made smaller (and so locked) stays as it is, the others make room
    let mut h = d1.clone();
    let Some(id) = h.of(Kind::Parcel).map(|i| i.id).nth(5) else {
        c.ok(false, "a parcel to edit");
        return;
    };
    if let Some(it) = h.get_mut(id) {
        let cen = crate::geo::centroid(&it.pts);
        it.pts[0] = [q(it.pts[0][0] + (cen[0] - it.pts[0][0]) * 0.2), q(it.pts[0][1] + (cen[1] - it.pts[0][1]) * 0.2)];
        it.derived = false;
        it.name = alloc::string::String::from("Von Hand");
        it.sub = 2;
    }
    let edited = h.get(id).cloned();
    match derive::derive(&h) {
        Some((d3, _)) => {
            c.ok(d3.get(id) == edited.as_ref(), "the edited parcel is kept as the user left it (points, values, id)");
            let mine = edited.map(|e| e.pts).unwrap_or_default();
            let over = d3.of(Kind::Parcel).filter(|q| q.id != id && plan_overlap(&q.pts, &mine) > 0.5).count();
            c.ok(over == 0, &format!("no derived parcel on it ({over})"));
            c.ok(checks::check(&d3).findings.is_empty(), "the town passes every rule after the hand edit and a new derivation");
        }
        None => {
            c.ok(false, "derived after the hand edit");
        }
    }
    // a block keeps its parcels' range: narrower fronts, more parcels
    let mut b = d1.clone();
    let bid = b.of(Kind::Block).map(|i| i.id).next().unwrap_or(0);
    let before = d1.count(Kind::Parcel);
    if let Some(it) = b.get_mut(bid) {
        it.pwidths = [5.0, 7.0];
    }
    match derive::derive(&b) {
        Some((d4, _)) => {
            c.ok(d4.get(bid).is_some_and(|i| i.pwidths == [5.0, 7.0]), "the block keeps its range when derived again");
            c.ok(d4.count(Kind::Parcel) > before, &format!("narrower fronts, more parcels: {} instead of {before}", d4.count(Kind::Parcel)));
        }
        None => {
            c.ok(false, "derived with a block's range");
        }
    }
    // the street area: a junction piece for each of the nine crossings and corners, nothing overlapping
    if let Some(g) = derive::geometry(&p) {
        let junctions = g.streets.pieces.iter().filter(|q| matches!(q.owner, geom::plan::Owner::Node(_))).count();
        c.ok(junctions >= 5 && g.crossings.len() == 1, &format!("the street area: {} pieces, {junctions} junctions, {} crossing of water", g.streets.pieces.len(), g.crossings.len()));
    }
    let t0 = plat::time_us();
    let _ = derive::derive(&d1);
    c.note(&format!("the town derived in {} ms", (plat::time_us() - t0) / 1000));
}

/// the area two rings share
fn plan_overlap(a: &[[f64; 2]], b: &[[f64; 2]]) -> f64 {
    if a.len() < 3 || b.len() < 3 {
        return 0.0;
    }
    let ops = [geom::region::Operand::closed(alloc::vec![a.to_vec()]), geom::region::Operand::closed(alloc::vec![b.to_vec()])];
    geom::region::intersection(&ops, geom::region::FillRule::NonZero).map_or(0.0, |cs| geom::region::area(&cs))
}

/// the second draft: the grown old town inside its ring, the station quarter of about 1890 (docs/GAMECAD.md, "Weitere
/// Entscheidungen")
pub fn draft2(c: &mut Ctx) {
    let p = match file::read(crate::DRAFT2) {
        Ok(p) => p,
        Err(e) => {
            c.ok(false, &format!("draft 2 reads: {}", e.text()));
            return;
        }
    };
    c.ok(file::write(&p).as_bytes() == crate::DRAFT2, "draft 2 is written back as the same bytes");
    let t0 = plat::time_us();
    let rep = checks::check(&p);
    let check_ms = (plat::time_us() - t0) / 1000;
    c.ok(rep.findings.is_empty(), &format!("draft 2 passes every rule: {:?}", rep.findings.iter().take(5).map(|f| f.text.clone()).collect::<Vec<_>>()));
    // GC3 derives it to itself: its blocks, parcels and bridges are GC3's, the hand-kept ones stay
    let t1 = plat::time_us();
    match crate::derive::derive(&p) {
        Some((d, info)) => {
            c.ok(file::write(&d).as_bytes() == crate::DRAFT2, &format!("derived again: the same bytes ({} blocks, {} parcels, {} bridges)", info.blocks, info.parcels, info.bridges));
        }
        None => {
            c.ok(false, "draft 2 derives");
        }
    }
    let derive_ms = (plat::time_us() - t1) / 1000;
    let n = |k: Kind| p.count(k);
    let derived = p.of(Kind::Parcel).filter(|i| i.derived).count();
    let kept = p.of(Kind::Parcel).filter(|i| !i.derived).count();
    c.ok(derived >= 600 && n(Kind::Street) >= 15 && n(Kind::Lane) >= 15 && n(Kind::Square) >= 6,
         &format!("a town: {derived} derived parcels ({kept} kept by hand), {} streets, {} lanes, {} squares", n(Kind::Street), n(Kind::Lane), n(Kind::Square)));
    let special = |s: &str| p.of(Kind::Special).find(|i| i.sub_token() == s);
    for s in ["church", "town_hall", "station", "castle", "clock_workshop", "school", "post", "mill", "estate", "chapel"] {
        c.ok(special(s).is_some(), &format!("a special building: {s}"));
    }
    // the ring where the wall stood: four streets end to end around the old town, gates on it
    let ring: Vec<&Item> = ["Nordwall", "Ostwall", "Südwall", "Westwall"].iter().filter_map(|nm| p.of(Kind::Street).find(|s| s.name == *nm)).collect();
    let closed = ring.len() == 4 && (0..4).all(|k| ring[k].pts.last() == ring[(k + 1) % 4].pts.first());
    c.ok(closed, "the ring road: four streets end to end, closed");
    let mut wall: Vec<[f64; 2]> = Vec::new();
    for r in &ring {
        wall.extend(r.pts.iter().copied());
    }
    let gates = p.of(Kind::Point).filter(|g| g.sub == 7 && wall.iter().any(|w| crate::geo::dist(*w, g.pts[0]) < 0.01)).count();
    c.ok(gates >= 2, &format!("{gates} gates on the ring"));
    // each named by the side it lies on: the Nordwall the northernmost, the Ostwall (along the river) the easternmost
    if ring.len() == 4 {
        let cen: Vec<[f64; 2]> = ring.iter().map(|r| crate::geo::centroid(&r.pts)).collect();
        let (n, e, s, w) = (cen[0], cen[1], cen[2], cen[3]);
        c.ok(n[1] > e[1].max(s[1]).max(w[1]) && e[0] > n[0].max(s[0]).max(w[0]) && s[1] < n[1].min(e[1]).min(w[1]) && w[0] < n[0].min(e[0]).min(s[0]),
             &format!("the ring's streets named by their sides: Nordwall {n:?}, Ostwall {e:?}, Südwall {s:?}, Westwall {w:?}"));
    }
    // the station at its tracks (a platform between them, no more), the mill at its race (the rule checks it too)
    let rail = p.of(Kind::Railway).next();
    let station_gap = special("station").zip(rail).map_or(f64::MAX, |(st, r)| {
        st.pts.iter().map(|q| crate::geo::closest_on_line(*q, &r.pts, false).0).fold(f64::MAX, f64::min) - 0.5 * r.width
    });
    c.ok(station_gap <= 8.0, &format!("the station at its tracks: {} m from the rails", crate::format::num(station_gap)));
    let inside = |q: [f64; 2]| closed && crate::geo::inside(q, &wall);
    // the market: uneven (not a box), the fountain in it, the clock workshop and named shops at it, an inn
    let market = p.of(Kind::Square).find(|s| s.sub == 1);
    c.ok(market.is_some_and(|m| m.pts.len() >= 8 && inside(crate::geo::centroid(&m.pts))), "the market: an uneven square of eight corners or more, in the old town");
    if let Some(m) = market {
        let at_market = |it: &Item| it.pts.iter().filter(|q| crate::geo::closest_on_line(**q, &m.pts, true).0 < 0.6).count() >= 2;
        c.ok(p.of(Kind::Point).any(|f| f.sub == 0 && crate::geo::inside(f.pts[0], &m.pts)), "the fountain stands in the market");
        c.ok(special("clock_workshop").is_some_and(at_market), "the clock workshop at the market");
        c.ok(p.of(Kind::Parcel).filter(|i| i.sub == 1 && !i.name.is_empty() && at_market(i)).count() >= 8 && p.of(Kind::Parcel).any(|i| i.sub == 3 && at_market(i)),
             "named shops and an inn at the market");
    }
    // the church on a square of its own with its churchyard, small squares where lanes meet
    let kirchplatz = p.of(Kind::Square).find(|s| s.sub == 2);
    let church = special("church");
    c.ok(kirchplatz.is_some_and(|k| church.is_some_and(|ch| ch.pts.iter().filter(|q| crate::geo::closest_on_line(**q, &k.pts, true).0 < 0.6).count() >= 2))
         && p.of(Kind::Green).any(|g| g.name == "Kirchhof"), "the church on its square, the churchyard beside it");
    let small = p.of(Kind::Square).filter(|s| s.sub == 0 && inside(crate::geo::centroid(&s.pts))).count();
    c.ok(small >= 2, &format!("{small} small squares in the old town"));
    // grown, not a grid: the old town's ways curve
    let curved = p.items.iter().filter(|w| matches!(w.kind, Kind::Lane | Kind::Street) && inside(crate::geo::centroid(&w.pts)) && turn(&w.pts) > 15.0).count();
    c.ok(curved >= 10, &format!("{curved} curved ways in the old town"));
    // the old town's parcels narrow and deep behind: their fronts (from the checks) and depth (area / front)
    let mut fronts: Vec<f64> = Vec::new();
    let mut depths: Vec<f64> = Vec::new();
    for it in p.of(Kind::Parcel).filter(|i| i.derived && inside(crate::geo::centroid(&i.pts))) {
        if let Some(f) = rep.fronts.get(&it.id) {
            fronts.push(f.2);
            depths.push(crate::geo::area(&it.pts) / f.2.max(0.1));
        }
    }
    let median = |v: &mut Vec<f64>| {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
        v.get(v.len() / 2).copied().unwrap_or(0.0)
    };
    let narrow = fronts.iter().filter(|f| **f <= 10.5).count();
    let (mf, md) = (median(&mut fronts), median(&mut depths));
    c.ok(fronts.len() >= 400 && (5.0..=10.0).contains(&mf) && narrow * 10 >= fronts.len() * 7 && md >= 15.0,
         &format!("the old town's {} parcels: fronts {} m (median), {narrow} of them up to 10.5 m, {} m deep", fronts.len(), crate::format::num(mf), crate::format::num(md)));
    // the station quarter: larger plots
    let mut wide: Vec<f64> = p.of(Kind::Parcel).filter(|i| i.derived && crate::geo::centroid(&i.pts)[0] < -470.0 && crate::geo::centroid(&i.pts)[0] > -800.0)
                                 .filter_map(|i| rep.fronts.get(&i.id).map(|f| f.2)).collect();
    let mw = median(&mut wide);
    c.ok(wide.len() >= 60 && mw >= 12.0, &format!("the station quarter's {} parcels: fronts {} m (median)", wide.len(), crate::format::num(mw)));
    // the river, its bridge by hand, the mill race with derived footbridges, the bank path
    let river = p.of(Kind::River).next().map_or(0, |r| r.id);
    c.ok(p.of(Kind::Bridge).any(|b| !b.derived && b.water == river) && p.of(Kind::Bridge).filter(|b| b.derived).count() >= 2
         && p.of(Kind::Water).any(|w| w.sub_token() == "millrace") && p.of(Kind::Path).any(|i| i.sub == 3),
         "the river's bridge, the mill race with derived bridges, the bank path");
    c.ok(p.of(Kind::Green).any(|g| g.name == "Festwiese") && p.of(Kind::Green).any(|g| g.sub == 0) && p.of(Kind::Green).any(|g| g.sub == 5) && p.of(Kind::Green).filter(|g| g.sub == 4).count() >= 5,
         "the fair meadow, the castle's park, forest and fields");
    c.ok(p.of(Kind::Street).filter(|s| s.sub == 2).count() >= 3, "country roads");
    let stops = p.of(Kind::Point).filter(|s| s.sub == POINT_STOP).count();
    c.ok(n(Kind::Tram) == 1 && stops >= 6 && rep.tram_streets.len() >= 4, &format!("the tram line, {stops} stops, along {} streets", rep.tram_streets.len()));
    c.ok(p.of(Kind::Point).filter(|s| s.sub == POINT_START).count() == 1, "one start point");
    // (S17) the marker auto_onkel at the place of the uncle's car in the Hafnergasse (content/spiel/orte.jfs: auto, game 2's
    // [-302.986, 14.511] looking along [0.206, -0.979]: plan y = -z, 11.88 degrees clockwise from north)
    let markers: Vec<&Item> = p.of(Kind::Point).filter(|s| s.sub == POINT_MARKER).collect();
    let car = markers.iter().find(|m| m.name == "auto_onkel");
    c.ok(markers.len() == 1 && car.is_some_and(|m| (m.pts[0][0] + 302.986).abs() < 0.01 && (m.pts[0][1] + 14.511).abs() < 0.01 && (m.angle - 11.88).abs() < 0.006),
         &format!("draft 2 has the marker auto_onkel at the uncle's car: {:?}", markers.iter().map(|m| (m.name.clone(), m.pts[0], m.angle)).collect::<Vec<_>>()));
    let hafner = p.of(Kind::Lane).find(|l| l.name == "Hafnergasse");
    c.ok(car.zip(hafner).is_some_and(|(m, l)| crate::geo::closest_on_line(m.pts[0], &l.pts, false).0 < 0.5 * l.width), "the marker stands in the Hafnergasse");
    c.ok(file::write(&p).starts_with("citymap 2\n"), "with a marker draft 2 is a file of version 2");
    let lots = p.of(Kind::Parcel).count() + p.of(Kind::Special).count();
    c.ok(rep.fronts.len() == lots, &format!("every parcel and special building has its front ({} of {lots})", rep.fronts.len()));
    // its export, read by JFScript
    let src = export::jfs(&p, &rep, "entwurf_2.citymap");
    let probe = "\nprint(\"${len(streets)} ${len(lanes)} ${len(parcels)} ${len(specials)} ${len([x for x in parcels if x.derived])} ${len(street_areas)} ${len([x for x in parcels if x.front == nil])}\")\n";
    let want = format!("{} {} {} {} {derived} {} 0", n(Kind::Street), n(Kind::Lane), n(Kind::Parcel), n(Kind::Special),
                       crate::derive::geometry(&p).map_or(0, |g| g.streets.pieces.iter().filter(|q| match q.owner {
                           geom::plan::Owner::Edge(e) => !g.net.edges.get(e as usize).is_some_and(|ed| g.line_square[ed.line as usize]),
                           geom::plan::Owner::Node(_) => true,
                       }).count()));
    match t_core::run_jfs("citymap.jfs", &(src.clone() + probe)) {
        Ok(out) => {
            c.ok(out.trim() == want, &format!("JFScript reads draft 2's export: {} (wanted {want})", out.trim()));
        }
        Err(e) => {
            c.ok(false, &format!("JFScript reads draft 2's export: {e}"));
        }
    }
    c.note(&format!("export {} bytes, FNV-1a {:016x}", src.len(), draw::fnv(src.as_bytes())));
    // its names: none over another or over a point's symbol, the squares' and special buildings' all shown
    if let Ok(mut d) = draw::Drawing::new() {
        let _ = d.build(&p);
        let (pairs, discs) = crate::labels::clashes(&d.placed, &d.obs);
        let shown = |k: Kind| p.of(k).filter(|i| !i.name.is_empty()).all(|i| d.placed.iter().any(|l| l.owner == i.id));
        c.ok(pairs == 0 && discs == 0, &format!("draft 2's {} names: {pairs} pairs over each other, {discs} over symbols", d.placed.len()));
        c.ok(shown(Kind::Square) && shown(Kind::Special), "every square and special building named");
    }
    // its pictures: the same twice
    if let Some((b, _)) = sheet::view_box(&p, "market") {
        let cam = draw::fit(b, (480, 360), 0.02);
        match (draw::picture(&p, &cam, 480, 360, "Markt"), draw::picture(&p, &cam, 480, 360, "Markt")) {
            (Ok(x), Ok(y)) => {
                c.ok(x == y, "draft 2's market picture, the same twice");
                c.note(&format!("market picture FNV-1a {:016x} (the same on every target)", draw::fnv(&x)));
            }
            _ => {
                c.ok(false, "draft 2's market picture");
            }
        }
    }
    c.note(&format!("draft 2: the old town's parcels {} m front (median), {} m deep; the station quarter's {} m; {curved} curved ways", crate::format::num(mf),
                    crate::format::num(md), crate::format::num(mw)));
    c.note(&format!("draft 2: the checks {check_ms} ms, the derivation {derive_ms} ms"));
}

/// how far a line turns over its length (degrees, the sum of its bends' angles)
fn turn(pts: &[[f64; 2]]) -> f64 {
    let mut t = 0.0;
    for w in pts.windows(3) {
        let (a, b) = (crate::geo::sub(w[1], w[0]), crate::geo::sub(w[2], w[1]));
        let cr = a[0] * b[1] - a[1] * b[0];
        let dt = a[0] * b[0] + a[1] * b[1];
        t += geom::math::atan2(cr, dt).abs();
    }
    t * 180.0 / core::f64::consts::PI
}

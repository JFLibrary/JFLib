// t_draft -- the first draft of game 2's town (plans/entwurf_1.citymap, built in): it reads, it is written back as the
// same bytes, it passes every rule, it has what docs/GAME2.md "Inhalt" asks for (the market with town hall, church and
// fountain, the great-uncle's workshop, an inn, shops, the station, the river with its bridge and bank path, the fair
// meadow, the castle with its park, the tram station - market - castle with its stops, a village, an estate, forest,
// fields, country roads), every parcel has its front, JFScript reads its export, its pictures are the same each time.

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

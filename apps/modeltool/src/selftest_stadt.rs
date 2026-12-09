// selftest_stadt -- (GAME2 wave 3b, 4c) the group stadt of modeltool's checks: game 2's town (apps/game2/content/stadt,
// built in by stadt.rs).  The market quarter of the plan (wave 4c: GameCAD's export of Entwurf 2) builds, has what the
// plan puts there (the houses on the market, 4 of them the style sample's at its corner, the town hall, the tram's stop
// and poles, the street furniture), names the anchors the game uses (the workshop's door and room, the town hall's portal
// and hall, the stop), is closed and outward within its budget, and the fit check finds nothing in it (its rules are in
// the modules that build the parts); houses of the grammar over seeds, alone (a narrow one too) and in rows wall to wall,
// build (their own checks: doors, windows, floors, roofs, party walls) and fit; the town hall, the church, the station,
// the old bridge, a footbridge and the mill alone build and fit; the rooms behind the doors of the town hall, the inn
// and the pharmacy are furnished.  The logical checks of a house are asserts in the grammar (haus.jfs: pruefe), a broken one fails the run.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::selftest::Ctx;

fn bauen(file: &str, src: &str, params: &[(String, String)]) -> crate::run::Run {
    let mut loader = crate::stadt::loader;
    crate::run::run_script(file, src, params, &mut loader)
}

fn erster(r: &crate::run::Run) -> String {
    r.problems.first().map_or(String::new(), |p| format!("{}:{}: {}", p.file, p.line, p.message))
}

/// the number after `what` in the script's output ("Markt: 29 Häuser" -> 29)
fn zahl(out: &str, what: &str) -> Option<u64> {
    let i = out.find(what)? + what.len();
    let s: String = out[i..].chars().skip_while(|c| *c == ' ').take_while(|c| c.is_ascii_digit()).collect();
    s.parse().ok()
}

pub fn stadt(c: &mut Ctx) {
    // the market quarter of the plan
    let (name, src) = crate::stadt::SCENE;
    let r = bauen(name, src, &[]);
    if !c.check(r.ok(), || format!("markt.jfs does not run: {}", erster(&r))) {
        return;
    }
    let first = r.output.lines().next().unwrap_or("");
    let haeuser = zahl(&r.output, "Markt:").unwrap_or(0);
    c.check(haeuser >= 25 && first.contains("(davon 4 der Stilprobe)"), || format!("markt.jfs: {first}"));
    for anker in ["werkstatt_tuer", "werkstatt_raum", "rathaus_portal", "rathaus_halle", "haltestelle_244", "gaststube_tuer", "gaststube_raum", "offizin_tuer", "offizin_raum"] {
        c.check(r.output.contains(&format!("Anker {anker}: ")), || format!("markt.jfs: the anchor {anker}"));
    }
    let a = crate::run::analyse(&r.model);
    c.check(a.ok(), || format!("markt.jfs: {:?}", crate::run::findings(&r.model, &a)));
    c.check(a.within_budget == Some(true) && a.whole.triangles > 600_000, || format!("markt.jfs: {} triangles, budget {:?}", a.whole.triangles, r.model.budget));
    let n = |s: &str| r.model.parts.iter().filter(|p| p.name == s).count();
    c.check(n("tuerblatt") > 30 && n("rathaus pfeiler") == 1 && n("dachreiter glocke") >= 1, || format!("markt.jfs: {} door leaves, the town hall", n("tuerblatt")));
    // (wave 4c) the rooms behind three doors: the town hall's hall, the inn's tap room, the pharmacy
    c.check(n("innen theke") >= 4 && n("innen ofen") >= 8 && n("innen taefelung") >= 2 && n("innen regal") >= 1, || String::from("markt.jfs: the interiors"));
    c.check(n("mast") >= 4 && n("haltestelle tafel") >= 1 && n("schiene") >= 1 && n("fahrdraht") >= 1, || String::from("markt.jfs: the tram"));
    c.check(n("fahrbahn") >= 1 && n("platz") >= 1 && n("gehweg") >= 1 && n("bordstein") >= 1 && n("hof") >= 1, || String::from("markt.jfs: the ground"));
    let o = crate::fitrun::check(&r.model, &crate::fit::Rules::default());
    c.check(o.findings.is_empty(), || format!("markt.jfs: fit: {}", crate::fitrun::console(&r.model, &o, 5)));
    // houses of the grammar: every kind of roof and ground floor, alone (one at a corner on either side, a narrow one)
    // and in rows
    let (hn, hs) = crate::stadt::HAUS;
    let faelle: &[&[(&str, &str)]] = &[
        &[("samen", "1")],
        &[("samen", "4"), ("breite", "6.2")],
        &[("samen", "7"), ("breite", "9.8"), ("ecke", "rechts")],
        &[("samen", "8"), ("breite", "11.5"), ("ecke", "links")],
        &[("samen", "21"), ("breite", "13.6"), ("art", "stein"), ("og", "3")],
        &[("samen", "22"), ("breite", "7.4"), ("art", "fachwerk"), ("dach", "kruppel"), ("ecke", "links")],
        &[("samen", "23"), ("breite", "8.6"), ("art", "backstein"), ("dach", "mansarde"), ("eg", "einfahrt")],
        &[("samen", "24"), ("breite", "5.6"), ("art", "fachwerk"), ("dach", "giebel"), ("eg", "werkstatt"), ("ecke", "rechts")],
        &[("samen", "1"), ("breite", "4.6"), ("dach", "giebel")],
    ];
    let n = if c.quick { 3 } else { faelle.len() };
    for f in faelle.iter().take(n) {
        let p: Vec<(String, String)> = f.iter().map(|(k, v)| (String::from(*k), String::from(*v))).collect();
        let r = bauen(hn, hs, &p);
        let was = format!("haus_einzeln.jfs {:?}", f);
        if !c.check(r.ok(), || format!("{was}: {}", erster(&r))) {
            continue;
        }
        let a = crate::run::analyse(&r.model);
        c.check(a.ok(), || format!("{was}: {:?}", crate::run::findings(&r.model, &a)));
        let o = crate::fitrun::check(&r.model, &crate::fit::Rules::default());
        c.check(o.findings.is_empty(), || format!("{was}: fit: {}", crate::fitrun::console(&r.model, &o, 5)));
    }
    let (rn, rs) = crate::stadt::REIHE;
    for samen in if c.quick { 1..2 } else { 1..3 } {
        let r = bauen(rn, rs, &[(String::from("samen"), format!("{samen}"))]);
        if !c.check(r.ok(), || format!("reihe.jfs {samen}: {}", erster(&r))) {
            continue;
        }
        let o = crate::fitrun::check(&r.model, &crate::fit::Rules::default());
        c.check(o.findings.is_empty(), || format!("reihe.jfs {samen}: fit: {}", crate::fitrun::console(&r.model, &o, 5)));
    }
    // (wave 4c) the special buildings alone, each with its doors' anchors
    if c.quick {
        return;
    }
    let (en, es) = crate::stadt::EINZEL;
    for (art, anker) in [("town_hall", "rathaus_portal"), ("church", "kirche_suedportal"), ("station", "bahnhof_eingang"), ("bridge", "bruecke_63"), ("footbridge", "bruecke_1155"), ("mill", "muehle_tuer")] {
        let r = bauen(en, es, &[(String::from("art"), String::from(art))]);
        if !c.check(r.ok(), || format!("einzelstueck.jfs {art}: {}", erster(&r))) {
            continue;
        }
        c.check(r.output.contains(&format!("Anker {anker}: ")), || format!("einzelstueck.jfs {art}: the anchor {anker}"));
        let a = crate::run::analyse(&r.model);
        c.check(a.ok(), || format!("einzelstueck.jfs {art}: {:?}", crate::run::findings(&r.model, &a)));
        let o = crate::fitrun::check(&r.model, &crate::fit::Rules::default());
        c.check(o.findings.is_empty(), || format!("einzelstueck.jfs {art}: fit: {}", crate::fitrun::console(&r.model, &o, 5)));
    }
}

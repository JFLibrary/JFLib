// selftest_stadt -- (GAME2 wave 3b, 4c) the group stadt of modeltool's checks: game 2's town (apps/game2/content/stadt,
// built in by stadt.rs).  The market quarter of the plan (wave 4c: GameCAD's export of Entwurf 2) builds, has what the
// plan puts there (the houses on the market, 4 of them the style sample's at its corner, the town hall, the tram's stop
// and poles, the street furniture), names the anchors the game uses (the workshop's door and room, the town hall's portal
// and hall, the stop), is closed and outward within its budget, and the fit check finds nothing in it (its rules are in
// the modules that build the parts); houses of the grammar over seeds, alone (a narrow one too) and in rows wall to wall,
// build (their own checks: doors, windows, floors, roofs, party walls) and fit; the town hall, the church, the station,
// the old bridge, a footbridge and the mill alone build and fit; the rooms behind the doors of the town hall, the inn
// and the pharmacy are furnished.  The logical checks of a house are asserts in the grammar (haus.jfs: pruefe), a broken one fails the run.
// (after wave 4, S16) The check for bare walls (walls.rs): the town's rules (waende.txt) read, broken rules refused, and on
// two houses on a pavement a bare one found on each of its four sides, one with frames all round not; an exception and the
// area of --waende-bereich leave the bare one out.  The market quarter has yards behind its houses, the anchor auto_onkel
// (the plan's marker at the uncle's car) and the stop's anchor on the market's paving.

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

/// (after wave 4, S16) the check for bare walls on a small scene of its own
fn waende(c: &mut Ctx) {
    let (_, text) = crate::stadt::WAENDE;
    let town = crate::walls::parse(text);
    c.check(town.as_ref().is_ok_and(|r| r.side == 2.5 && r.wall.iter().any(|w| w == "zwickel") && r.except.len() == 2), || format!("waende.txt: {:?}", town.as_ref().err()));
    for bad in ["seite zwei\nwand a\noeffentlich b", "wand a\noeffentlich b\nausnahme a", "wand a", "wand a\noeffentlich b\nfenster c", "seite 0.5\nraster 0.25\nwand a\noeffentlich b"] {
        c.check(crate::walls::parse(bad).is_err(), || format!("walls: the rules {bad:?} were taken"));
    }
    // a bare house at x = -15 and one at x = 15 with frames every 2 m on all four sides, three rows, on a pavement
    let src = [
        "model.add(geom.box(80, 0.1, 80).move(0, -0.1, 0), \"grau\", \"gehweg\")",
        "model.add(geom.box(8, 9, 6).move(-15, 0, 0), \"grau\", \"geschoss\")",
        "model.add(geom.box(8, 9, 6).move(15, 0, 0), \"grau\", \"geschoss\")",
        "for y in [1.0, 4.0, 7.0] {",
        "  for k in 0..4 {",
        "    model.add(geom.box(1, 1.2, 0.1).move(12 + k * 2, y, 3.05), \"grau\", \"fensterrahmen\")",
        "    model.add(geom.box(1, 1.2, 0.1).move(12 + k * 2, y, -3.05), \"grau\", \"fensterrahmen\")",
        "  }",
        "  for k in 0..3 {",
        "    model.add(geom.box(0.1, 1.2, 1).move(10.95, y, -2 + k * 2), \"grau\", \"fensterrahmen\")",
        "    model.add(geom.box(0.1, 1.2, 1).move(19.05, y, -2 + k * 2), \"grau\", \"fensterrahmen\")",
        "  }",
        "}",
    ]
    .join("\n");
    let r = bauen("waende_probe.jfs", &src, &[]);
    if !c.check(r.ok(), || format!("walls: the scene does not run: {}", erster(&r))) {
        return;
    }
    let Ok(mut rules) = crate::walls::parse("wand geschoss\noeffentlich gehweg\n") else {
        c.check(false, || String::from("walls: the small rules"));
        return;
    };
    let o = crate::walls::check(&r.model, &rules);
    let left = o.findings.iter().filter(|f| f.at.x < 0.0).count();
    c.check(o.findings.len() == 4 && left == 4 && o.planes == 8, || format!("walls: {} findings ({left} on the bare house), {} walls: {}", o.findings.len(), o.planes, crate::walls::console(&o, &rules, 6)));
    c.check(o.findings.iter().all(|f| f.side >= 2.5 && f.part == "geschoss"), || String::from("walls: a finding's square or part"));
    // the area of one cell: only findings there count
    rules.area = Some([0.0, -40.0, 40.0, 40.0]);
    let o = crate::walls::check(&r.model, &rules);
    c.check(o.findings.is_empty() && o.outside == 4, || format!("walls: area: {} findings, {} outside", o.findings.len(), o.outside));
    rules.area = None;
    rules.except.push((String::from("gesch*"), String::from("ein Grund")));
    let o = crate::walls::check(&r.model, &rules);
    c.check(o.findings.is_empty() && o.exempted.first().is_some_and(|e| e.2 == 4), || format!("walls: exception: {} findings, {:?}", o.findings.len(), o.exempted));
}

pub fn stadt(c: &mut Ctx) {
    // (after wave 4) the check for bare walls
    waende(c);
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
    // (after wave 4) the yards behind the houses, the plan's marker at the uncle's car as an anchor, the stop's anchor on the
    // market's paving (15 cm below the pavements)
    c.check(n("hof weg") >= 5 && n("hof zaun pfosten") + n("hofmauer") >= 3, || format!("markt.jfs: the yards ({} paths)", n("hof weg")));
    c.check(r.output.contains("Anker auto_onkel: -302.99 0.0 14.51 Gier -11.9"), || String::from("markt.jfs: the anchor auto_onkel"));
    c.check(r.output.contains("Anker haltestelle_244: -255.23 -0.15 -19.01"), || String::from("markt.jfs: the stop's anchor on the ground"));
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

// selftest_stadt -- (GAME2 wave 3b) the group stadt of modeltool's checks: the first quarter of game 2's town
// (apps/game2/content/stadt, built in by stadt.rs) builds, has what its plan says (36 houses, 4 of them the style sample's,
// 19 pieces of street furniture, 6 tram poles, the reserved parcels empty), is closed and outward within its budget, and
// the fit check finds nothing in it (its rules are in the modules that build the parts); houses of the grammar over
// seeds, alone and in rows wall to wall, build (their own checks: doors, windows, floors, roofs, party walls) and fit.
// The logical checks of a house are asserts in the grammar (haus.jfs: pruefe), a broken one fails the run.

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

pub fn stadt(c: &mut Ctx) {
    // the quarter
    let (name, src) = crate::stadt::SCENE;
    let r = bauen(name, src, &[]);
    if !c.check(r.ok(), || format!("markt.jfs does not run: {}", erster(&r))) {
        return;
    }
    c.check(r.output.contains("Markt: 36 Häuser (davon 4 der Stilprobe), 19 Möbel, 6 Masten"), || format!("markt.jfs: {}", r.output.lines().next().unwrap_or("")));
    let a = crate::run::analyse(&r.model);
    c.check(a.ok(), || format!("markt.jfs: {:?}", crate::run::findings(&r.model, &a)));
    c.check(a.within_budget == Some(true) && a.whole.triangles > 800_000, || format!("markt.jfs: {} triangles, budget {:?}", a.whole.triangles, r.model.budget));
    // the reserved parcels: gravel and boundary stones, nothing else standing on them (below 3 m: the roofs of the houses
    // beside them overhang their boundary up there, their free gables' verge boards and eaves)
    let bau = |n: &str| r.model.parts.iter().filter(|p| p.name == n).count();
    c.check(bau("bauplatz rathaus") == 1 && bau("bauplatz kirche") == 1 && bau("grenzstein") == 2, || String::from("markt.jfs: the reserved parcels"));
    for (n, (x0, z0, x1, z1)) in [("rathaus", (-13.0, -52.0, 13.0, -22.0)), ("kirche", (30.0, -9.0, 58.0, 40.0))] {
        let drauf: Vec<&str> = r
            .model
            .parts
            .iter()
            .filter(|p| !matches!(p.name.as_str(), "bauplatz rathaus" | "bauplatz kirche" | "grenzstein" | "hof" | "fahrbahn" | "platz" | "gehweg" | "bordstein" | "rinne" | "gully"))
            .filter(|p| p.mesh.bounds().is_some_and(|b| b.min.y < 3.0 && b.min.x > x0 + 0.05 && b.max.x < x1 - 0.05 && b.min.z > z0 + 0.05 && b.max.z < z1 - 0.05))
            .map(|p| p.name.as_str())
            .collect();
        c.check(drauf.is_empty(), || format!("markt.jfs: on the parcel of the {n}: {:?}", &drauf[..drauf.len().min(5)]));
    }
    // the workshop: a room behind the door, the door itself (ht.tuer of the style sample checks its clear height)
    c.check(r.model.parts.iter().filter(|p| p.name == "tuerblatt").count() > 60, || String::from("markt.jfs: doors"));
    let o = crate::fitrun::check(&r.model, &crate::fit::Rules::default());
    c.check(o.findings.is_empty(), || format!("markt.jfs: fit: {}", crate::fitrun::console(&r.model, &o, 5)));
    // houses of the grammar: every kind of roof and ground floor, alone (one at a corner on either side) and in rows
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
}

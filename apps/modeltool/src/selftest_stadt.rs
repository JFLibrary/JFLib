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
// area of --waende-bereich leave the bare one out; (before wave 5, S29) a flat iron of 5 cm along a diagonal of a bare
// wall, which the five rays of a cell miss, takes that wall's square away.  The market quarter has yards behind its houses, the anchor auto_onkel
// (the plan's marker at the uncle's car) and the stop's anchor on the market's paving.
// (before wave 5, S29, S30) The wall anchors in each of their three forms (maueranker.jfs) are placed and fit; the station
// carries the town's name on its frieze and on two boards under the platform's roof, and the roof covers the platform.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use geom::Vec3;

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
    // (before wave 5, S25: the church and the station are articulated and checked like every house: no exceptions left)
    c.check(town.as_ref().is_ok_and(|r| r.side == 2.5 && r.wall.iter().any(|w| w == "zwickel") && r.wall.iter().any(|w| w == "kirche dachraum") && r.except.is_empty()), || format!("waende.txt: {:?}", town.as_ref().err()));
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
    // (before wave 5, S29) thin details count: a bare box of 3 m with one flat iron 5 cm wide along the diagonal of its front,
    // half a cell off the raster's points, which none of the five rays of a cell meets (they keep 3.5 cm from its middle);
    // the 36 rays of a wall with a bare square find it: the front has no square of 2.5 m left, the other three sides do
    let src = [
        "model.add(geom.box(80, 0.1, 80).move(0, -0.1, 0), \"grau\", \"gehweg\")",
        "model.add(geom.box(3, 3, 3), \"grau\", \"geschoss\")",
        "model.add(geom.extrude(profile.rotate(profile.rect(0.05, 4.2), -45), 0.02).move(0, 1.375, 1.51), \"grau\", \"maueranker\")",
    ]
    .join("\n");
    let r = bauen("waende_stab.jfs", &src, &[]);
    if c.check(r.ok(), || format!("walls: the scene with the bar does not run: {}", erster(&r))) {
        if let Ok(rules) = crate::walls::parse("wand geschoss\noeffentlich gehweg\n") {
            let o = crate::walls::check(&r.model, &rules);
            c.check(o.findings.len() == 3 && o.findings.iter().all(|f| f.at.z < 1.0), || format!("walls: a thin bar: {} findings: {}", o.findings.len(), crate::walls::console(&o, &rules, 4)));
        }
    }
    // (wave 5 part 2) what lies over a wall hides nothing: a roof's gutter has the name of the street's (public ground) and juts out
    // over all four sides of a bare house, whose walls are seen from the pavement as before.  What lies in the earth is not seen (the
    // pavement's top is 4 m up, the house ends there), nor what is inside another body (the pavement goes on under both)
    let rinne = "for s in [[0, 2.1], [0, -2.1], [2.1, 0], [-2.1, 0]] { model.add(geom.box(s[0] == 0 ? 5.4 : 1.2, 0.1, s[0] == 0 ? 1.2 : 3).move(s[0], 4.9, s[1]), \"grau\", \"rinne\") }";
    let faelle = [
        ("a gutter over the walls", format!("model.add(geom.box(80, 0.1, 80).move(0, -0.1, 0), \"grau\", \"gehweg\")\nmodel.add(geom.box(3, 5, 3), \"grau\", \"geschoss\")\n{rinne}"), 4),
        ("in the earth", String::from("model.add(geom.box(80, 0.1, 80).move(0, 3.9, 0), \"grau\", \"gehweg\")\nmodel.add(geom.box(3, 3.8, 3), \"grau\", \"geschoss\")"), 0),
        ("inside a body", String::from("model.add(geom.box(80, 0.1, 80).move(0, -0.1, 0), \"grau\", \"gehweg\")\nmodel.add(geom.box(3, 3, 3), \"grau\", \"geschoss\")\nmodel.add(geom.box(9, 9, 9), \"grau\", \"halle\")"), 0),
    ];
    for (was, src, soll) in faelle {
        let r = bauen("waende_boden.jfs", &src, &[]);
        if let (true, Ok(rules)) = (c.check(r.ok(), || format!("walls: {was}: the scene does not run: {}", erster(&r))), crate::walls::parse("wand geschoss\noeffentlich gehweg rinne\n")) {
            let o = crate::walls::check(&r.model, &rules);
            c.check(o.findings.len() == soll, || format!("walls: {was}: {} findings, not {soll}: {}", o.findings.len(), crate::walls::console(&o, &rules, 4)));
        }
    }
}

/// (before wave 5, S23) m.transform: several steps in one map, one mesh.  The reference is worked out by hand: a box
/// 2 x 1 x 1 (x -1..1, y 0..1, z -0.5..0.5) moved 1 in x (x 0..2), turned 90 degrees about y ((x, z) -> (z, -x): x
/// -0.5..0.5, z -2..0) and moved -3 in z lies at x -0.5..0.5, y 0..1, z -5..-3, its 8 corners exactly there; mirrored in
/// z after that its faces still point out (volume +2).  At 30 degrees each corner is (x cos + z sin, y, -x sin + z cos)
/// plus the move, with cos 30 = sqrt(3) / 2 and sin 30 = 1 / 2 written out (not geom's sin_cos_deg), to 1e-12; and the
/// points are those of the chain m.rotate_y(30).move(..) bit for bit, made with one mesh instead of two (the run's limit
/// counts 12 triangles fewer).  Wrong steps are refused with their number.
fn transform_steps(c: &mut Ctx) {
    let src = concat!(
        "let m = geom.box(2, 1, 1)\n",
        "model.add(m.transform([[\"move\", 1, 0, 0], [\"rotate_y\", 90], [\"move\", [0, 0, -3]]]), \"grau\", \"a\")\n",
        "model.add(m.transform([[\"move\", vec(1, 0, 0)], [\"rotate_y\", 90], [\"move\", 0, 0, -3], [\"mirror\", \"z\"]]), \"grau\", \"b\")\n",
        "model.add(m.transform([[\"rotate_y\", 30], [\"move\", 0.25, 2, -7.5]]), \"grau\", \"c\")\n",
        "model.add(m.rotate_y(30).move(0.25, 2, -7.5), \"grau\", \"d\")\n",
        "model.add(m.transform([[\"scale\", 2], [\"rotate\", 90, [0, 0, 1]], [\"scale\", 1, 0.5, 1]]), \"grau\", \"e\")\n",
        "let e = []\n",
        "for s in [[[\"drehen\", 90]], [[\"move\", 1, 2]], [[\"rotate_y\", 90, 1]], [[\"scale\", 0]], [\"move\"], 5] {\n",
        "  try { m.transform(s) } catch x { e.push(x) }\n",
        "}\n",
        "print(e.join(\"|\"))\n",
    );
    let r = bauen("transform.jfs", src, &[]);
    if !c.check(r.ok() && r.model.parts.len() == 5, || format!("transform: {}", erster(&r))) {
        return;
    }
    let part = |n: &str| r.model.parts.iter().find(|p| p.name == n).map(|p| &p.mesh);
    let (Some(a), Some(b), Some(cc), Some(d), Some(e)) = (part("a"), part("b"), part("c"), part("d"), part("e")) else {
        c.check(false, || String::from("transform: a part is missing"));
        return;
    };
    // 90 degrees and moves: every corner exactly on the box worked out by hand
    let on = |m: &geom::Mesh, lo: [f64; 3], hi: [f64; 3]| {
        m.positions.iter().all(|p| (p.x == lo[0] || p.x == hi[0]) && (p.y == lo[1] || p.y == hi[1]) && (p.z == lo[2] || p.z == hi[2]))
    };
    c.check(on(a, [-0.5, 0.0, -5.0], [0.5, 1.0, -3.0]), || format!("transform: 90 degrees: {:?}", a.bounds()));
    c.check(a.check().closed() && rel_eq(a.volume(), 2.0), || format!("transform: closed, volume {}", a.volume()));
    // mirrored in z: z 3..5, the faces turned so they still point out
    c.check(on(b, [-0.5, 0.0, 3.0], [0.5, 1.0, 5.0]) && rel_eq(b.volume(), 2.0), || format!("transform: mirror: {:?} volume {}", b.bounds(), b.volume()));
    // 30 degrees: the corners against cos and sin written out, and the chain of two methods bit for bit
    let (co, si) = (0.866_025_403_784_438_6_f64, 0.5_f64);
    let mut want: Vec<[f64; 3]> = Vec::new();
    for x in [-1.0, 1.0] {
        for y in [0.0, 1.0] {
            for z in [-0.5, 0.5] {
                want.push([x * co + z * si + 0.25, y + 2.0, -x * si + z * co - 7.5]);
            }
        }
    }
    let near = cc.positions.iter().all(|p| want.iter().any(|w| (p.x - w[0]).abs() < 1e-12 && (p.y - w[1]).abs() < 1e-12 && (p.z - w[2]).abs() < 1e-12));
    let every = want.iter().all(|w| cc.positions.iter().any(|p| (p.x - w[0]).abs() < 1e-12 && (p.y - w[1]).abs() < 1e-12 && (p.z - w[2]).abs() < 1e-12));
    c.check(near && every, || format!("transform: 30 degrees: {:?}", cc.positions));
    c.check(cc.positions == d.positions && cc.indices == d.indices, || String::from("transform: not the points of rotate_y(30).move(..)"));
    c.check(cc.normals.iter().zip(&d.normals).all(|(p, q)| (*p - *q).length() < 1e-15), || String::from("transform: the normals"));
    // scale 2 (x -2..2, y 0..2, z -1..1), a quarter turn about z ((x, y) -> (-y, x): x -2..0, y -2..2), then y halved
    c.check(on(e, [-2.0, -1.0, -1.0], [0.0, 1.0, 1.0]) && rel_eq(e.volume(), 8.0), || format!("transform: scale and rotate: {:?}", e.bounds()));
    // one mesh per transform: 4 boxes' worth of meshes for the 4 transforms and the chain's 2, the box itself; the limit
    // counts 12 triangles a mesh
    c.check(r.meshes == 1 + 4 + 2 && r.arena == 12 * 7, || format!("transform: {} meshes, {} triangles made", r.meshes, r.arena));
    let got: Vec<&str> = r.output.trim_end().split('|').collect();
    let want = [
        "transform(): Schritt 1: str \"drehen\" ist kein Schritt (es gibt: move, rotate_x, rotate_y, rotate_z, rotate, scale, mirror)",
        "transform(): Schritt 1 (move) muss eine Zahl sein, nicht nil",
        "transform(): Schritt 1 (rotate_y): 2 Werte, der Schritt nimmt 1",
        "transform(): Schritt 1 (scale): ein Faktor 0 macht das Mesh flach",
        "transform(): Schritt 1 muss eine Liste [Name, Werte..] sein, nicht str \"move\"",
        "transform(): steps muss eine Liste von Schritten [Name, Werte..] sein, nicht int 5",
    ];
    c.check(got == want, || format!("transform: messages {:?}", got));
}

fn rel_eq(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

pub fn stadt(c: &mut Ctx) {
    // (before wave 5, S23) a turn and a move in one step
    transform_steps(c);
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
    // (before wave 5, S26) the quarter is the game's whole world: each end of the contact wire (its points farthest
    // along the line, which runs west to east here) is in a clamp under a pole's arm or at the end of the next piece
    // of wire (it hung up to 19 m beyond the last poles, floating over the market's east side)
    let klemmen: Vec<geom::Aabb> = r.model.parts.iter().filter(|p| p.name == "klemme").filter_map(|p| p.mesh.bounds()).collect();
    let draehte: Vec<&geom::Mesh> = r.model.parts.iter().filter(|p| p.name == "fahrdraht").map(|p| &p.mesh).collect();
    let mut enden: Vec<Vec3> = Vec::new();
    for d in &draehte {
        let lo = d.positions.iter().copied().fold(None, |m: Option<Vec3>, p| if m.is_none_or(|q| p.x < q.x) { Some(p) } else { m });
        let hi = d.positions.iter().copied().fold(None, |m: Option<Vec3>, p| if m.is_none_or(|q| p.x > q.x) { Some(p) } else { m });
        enden.extend(lo.into_iter().chain(hi));
    }
    let gehalten = |p: &Vec3| {
        klemmen.iter().any(|k| p.x >= k.min.x - 0.02 && p.x <= k.max.x + 0.02 && p.y >= k.min.y - 0.02 && p.y <= k.max.y + 0.02 && p.z >= k.min.z - 0.02 && p.z <= k.max.z + 0.02)
            || enden.iter().filter(|q| (**q - *p).length() < 0.05).count() >= 2
    };
    let frei: Vec<&Vec3> = enden.iter().filter(|p| !gehalten(p)).collect();
    c.check(!enden.is_empty() && frei.is_empty(), || format!("markt.jfs: {} of {} ends of the contact wire hang free: {:?}", frei.len(), enden.len(), frei));
    c.check(n("fahrbahn") >= 1 && n("platz") >= 1 && n("gehweg") >= 1 && n("bordstein") >= 1 && n("hof") >= 1, || String::from("markt.jfs: the ground"));
    // (after wave 4) the yards behind the houses, the plan's marker at the uncle's car as an anchor, the stop's anchor on the
    // market's paving (15 cm below the pavements)
    c.check(n("hof weg") >= 3 && n("hof zaun pfosten") + n("hofmauer") >= 3, || format!("markt.jfs: the yards ({} paths)", n("hof weg")));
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
    // (before wave 5, S29) the wall anchors: every form placed on the free fire walls of its tall house, and they fit (on
    // the wall, not floating, not in a window or on a beam)
    let (mn, ms) = crate::stadt::MAUERANKER;
    let r = bauen(mn, ms, &[]);
    if c.check(r.ok(), || format!("maueranker.jfs: {}", erster(&r))) {
        for (form, art) in [("splint", "putz"), ("s", "fachwerk"), ("x", "backstein")] {
            let k = zahl(&r.output, &format!("Maueranker {form} am Haus aus {art}:"));
            c.check(k.is_some_and(|k| k >= 4), || format!("maueranker.jfs: {k:?} anchors of the form {form}"));
        }
        let o = crate::fitrun::check(&r.model, &crate::fit::Rules::default());
        c.check(o.findings.is_empty(), || format!("maueranker.jfs: fit: {}", crate::fitrun::console(&r.model, &o, 5)));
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
        // (before wave 5, S30) the station's name: the frieze (its line in the output), two boards on the platform, the
        // platform's roof over the platform's anchor (until then it lay mirrored inside the building)
        if art == "station" {
            c.check(r.output.contains("Bahnhof: der Fries „GERBERSHEIM“"), || String::from("einzelstueck.jfs station: no frieze with the town's name"));
            let n = |s: &str| r.model.parts.iter().filter(|p| p.name == s).count();
            c.check(n("bahnhof fries") == 1 && n("bahnhof schild") == 2 && n("bahnhof halter") == 2, || format!("einzelstueck.jfs station: frieze {}, boards {}, hangers {}", n("bahnhof fries"), n("bahnhof schild"), n("bahnhof halter")));
            let anker = r.output.lines().find_map(|l| l.trim().strip_prefix("Anker bahnhof_bahnsteig: ")).map(|t| t.split(' ').filter_map(|v| v.parse::<f64>().ok()).collect::<Vec<f64>>());
            let dach = r.model.parts.iter().find(|p| p.name == "bahnhof bahnsteigdach").and_then(|p| p.mesh.bounds());
            c.check(matches!((&anker, &dach), (Some(a), Some(d)) if a.len() >= 3 && d.min.x <= a[0] && a[0] <= d.max.x && d.min.z <= a[2] && a[2] <= d.max.z && d.min.y > 3.5), || format!("einzelstueck.jfs station: the platform's roof {dach:?} is not over the platform's anchor {anker:?}"));
        }
        // (before wave 5, S25) the church and the station alone, seen from all around on their ground: no bare wall
        if art == "church" || art == "station" {
            if let Ok(rules) = crate::walls::parse(crate::stadt::WAENDE.1) {
                let w = crate::walls::check(&r.model, &rules);
                c.check(w.findings.is_empty(), || format!("einzelstueck.jfs {art}: bare walls: {}", crate::walls::console(&w, &rules, 5)));
            }
        }
    }
}

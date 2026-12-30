// t_daten -- the groups daten and gang: the game's data files and content (orte.jfs, gang.jfs, the story's text files) and
// the figure's gait
//
//   daten   the subset of JFScript: values by hand (numbers exactly as written, fields in order, comments, trailing commas),
//           12 broken files each with its line and column; orte.jfs: the places where they must be (the start on the
//           square, the door between the street and the room, its leaves in the opening, the clear opening at least
//           2,10 x 0,9 m as the house's rule, the car and the people inside the bounds and not in each other, the house's
//           frame gives the town's anchors it names (the shop door and its yaw, the room: to their rounding), the car in
//           the lane beside the corner house, the coachman by the fountain, the start by the tram stop); the story:
//           no finding of lib/game's validations (dialogs, quests, items, the use rules' references), every quest step
//           reachable by a rule or a dialog; the money's text ("12,00", "3,50", "1200,00")
//   gang    the clips on a figure's legs (the style sample's joints: hip, knee, ankle, toe): every key's rotation as
//           modeltool's Euler order (against matrices by hand), the loop closes (the end = the start), the weights of the
//           blend sum to 1 and follow the speed, the lower foot on the ground at every phase (1 mm), the stride's phase
//           advances by speed / stride, both feet touch the ground in turn when walking; with the baked figure (the 56
//           bones of its glTF skin) the same and no bone of the file missing.  (S18) The seated poses at the wheel
//           (fahrer.jfs, game2_core fahrer.rs): the file reads, its keys rise from -40 to 40 degrees, their Euler angles
//           as above; on the baked figure no bone missing, and at every key and between them each wrist where the
//           probe put it beside the turned rim (8 cm along the hand and 4 cm out from the tube's middle at 9 and 3 o'clock,
//           turned with the wheel), turning left lowers the left hand and raises the right, the heels on the car's floor and
//           the balls of the feet above them on the pedals

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use anim::{Bone, Pose, Skeleton, Transform};
use game2_core::daten::{Daten, Wert};
use game2_core::fahrer::{Fahrer, FahrerDaten};
use game2_core::gang::{euler, Gang, GangDaten, Gangwerk};
use game2_core::inhalt::Inhalt;
use game2_core::orte::Orte;
use game2_core::spiel::geld;
use physics::{Quat, Vec3};

use crate::Ctx;

pub fn run(c: &mut Ctx) {
    // ---- the parts of --check: every group in exactly one, or some of its pieces in each of several and all but these in one more; every part with its script
    for g in crate::ALL {
        let mut da: Vec<&str> = crate::TEILE.iter().flat_map(|t| t.2).filter_map(|x| if x == g { Some("") } else { x.strip_prefix(g)?.strip_prefix(':') }).collect();
        da.sort();
        let ganz = match da[..] {
            [alles] => alles.is_empty(),
            [] => false,
            // ("-" sorts before every name)
            [ohne, ref nur @ ..] => ohne.strip_prefix('-').is_some_and(|o| {
                let (mut a, mut b): (Vec<&str>, Vec<&str>) = (o.split(',').collect(), nur.iter().flat_map(|n| n.split(',')).collect());
                a.sort_unstable();
                b.sort_unstable();
                !o.is_empty() && a == b
            }),
        };
        c.check(ganz, || format!("die Testgruppe {g} steht in TEILE (main.rs) als {da:?}: sie gehört ganz in einen Teil, oder :A,B in einen, :C in einen zweiten ... und :-A,B,C in einen letzten"));
    }
    for (name, skript, gruppen) in crate::TEILE {
        c.check(skript.starts_with(&format!("#!args --check --teil {name}\n")) || skript.starts_with(&format!("#!args --check --teil {name}\r\n")), || format!("das Skript des Teils {name} ruft ihn nicht auf"));
        c.check(gruppen.iter().all(|g| crate::ALL.contains(&g.split(':').next().unwrap_or(g))), || format!("der Teil {name} nennt eine Gruppe, die es nicht gibt"));
    }
    // ---- the subset of JFScript
    let d = Daten::lesen("// a comment\nlet a = {x: -1.25, y: [1, 2, 3,], s: \"#a0b1c2\", t: true, n: nil,}\nlet b = 0.1\n");
    match &d {
        Ok(d) => {
            let a = d.get("a");
            c.check(a.and_then(|a| a.get("x")).and_then(|v| v.zahl()) == Some(-1.25), || format!("a.x: {:?}", a));
            c.check(a.and_then(|a| a.get("y")).and_then(|v| v.zahlen::<3>()) == Some([1.0, 2.0, 3.0]), || String::from("a.y"));
            c.check(a.and_then(|a| a.get("s")).and_then(|v| v.text()) == Some("#a0b1c2"), || String::from("a.s"));
            c.check(a.and_then(|a| a.get("t")) == Some(&Wert::Bool(true)) && a.and_then(|a| a.get("n")) == Some(&Wert::Nil), || String::from("a.t, a.n"));
            c.check(d.get("b").and_then(|v| v.zahl()).map(|v| v.to_bits()) == Some(0.1f64.to_bits()), || String::from("b: 0.1 exactly as Rust reads it"));
            let names: Vec<&str> = a.and_then(|a| a.felder()).map(|f| f.iter().map(|(k, _)| k.as_str()).collect()).unwrap_or_default();
            c.check(names == ["x", "y", "s", "t", "n"], || format!("the fields' order {names:?}"));
        }
        Err(e) => {
            c.check(false, || format!("a valid file refused: {e}"));
        }
    }
    let kaputt: [(&str, &str); 12] = [
        ("let a = ", "Zeile 1, Spalte 9"),
        ("let a = [1, 2", "Zeile 1, Spalte 14"),
        ("let a = {x 1}", "Zeile 1, Spalte 12"),
        ("let a = 1\nlet a = 2", "Zeile 2, Spalte 10"),
        ("a = 1", "Zeile 1, Spalte 2"),
        ("let a = \"x", "Zeile 1, Spalte 11"),
        ("let a = 1.", "Zeile 1, Spalte 11"),
        ("let a = -", "Zeile 1, Spalte 10"),
        ("let a = {x: 1, x: 2}", "Zeile 1, Spalte 20"),
        ("let a = vec(1)", "Zeile 1, Spalte 12"),
        ("let\n  a = [1;]", "Zeile 2, Spalte 9"),
        ("let a = \"a\\\"b\"", "Zeile 1, Spalte 11"),
    ];
    for (src, wo) in kaputt {
        let r = Daten::lesen(src);
        c.check(r.as_ref().is_err_and(|e| e.starts_with(wo)), || format!("{src:?}: {r:?}, expected an error at {wo}"));
    }
    // ---- the places
    let o = match Orte::eingebaut() {
        Ok(o) => o,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    let w = &o.werkstatt;
    let t = &w.tuer;
    c.check(t.licht[0] >= 0.9 && t.licht[1] >= 2.10, || format!("the door's clear opening {:?} (the house's rule: 2,10 x 0,9 m)", t.licht));
    c.check((t.fluegel[0].frei - t.fluegel[0].angel[0]).abs() + (t.fluegel[1].frei - t.fluegel[1].angel[0]).abs() + 0.004 > t.licht[0] - 0.001, || String::from("the leaves fill the opening"));
    for f in &t.fluegel {
        let (a, b) = (f.angel[0].min(f.frei), f.angel[0].max(f.frei));
        c.check(a >= t.kasten[0] && b <= t.kasten[3] && f.angel[1] >= t.kasten[2] && f.angel[1] <= t.kasten[5], || format!("a leaf {f:?} outside the box {:?}", t.kasten));
        c.check(a >= w.flur[0] && b <= w.flur[3], || format!("a leaf {f:?} outside the corridor's opening"));
    }
    // the leaves open into the corridor: the free edge of each, open, stays in it and in front of its end
    for k in 0..2 {
        let iso = game2_core::spiel::fluegel_iso(&o, k, 1.0);
        let h = w.haus(iso.pos);
        c.check(h.x > w.flur[0] && h.x < w.flur[3] && h.z < 0.0 && h.z > w.flur[2], || format!("leaf {k} open at {h:?}, the corridor {:?}", w.flur));
    }
    // the room behind the corridor, the start in front of the house on the square, the car and the people inside the bounds
    c.check(w.raum[5] <= w.flur[2] + 0.25 && w.raum[0] < w.flur[0] && w.raum[3] > w.flur[3], || String::from("the room does not lie behind the corridor"));
    let ins = |p: Vec3| p.x > o.grenze[0] && p.x < o.grenze[2] && p.z > o.grenze[1] && p.z < o.grenze[3];
    c.check(ins(o.start.ort) && !w.im_raum(o.start.ort) && w.haus(o.start.ort).z > 0.0, || String::from("the start"));
    c.check(ins(o.auto.ort), || String::from("the car outside the bounds"));
    for p in &o.leute {
        c.check(ins(p.ort.ort) && (p.ort.ort - o.auto.ort).length() > 3.0 && (p.ort.ort - o.start.ort).length() > 2.0, || format!("{} too near to the car or the start", p.name));
    }
    let mitte = w.raum_mitte();
    c.check(w.im_raum(mitte + Vec3::new(0.0, 0.5, 0.0)), || String::from("the room's middle"));
    // the town's anchors (rounded to 1 cm and 0.1 degrees in its README): the house's frame gives them
    let nah = |a: Option<Vec3>, b: Vec3| a.is_some_and(|a| (a.x - b.x).abs() <= 0.006 && (a.y - b.y).abs() <= 0.006 && (a.z - b.z).abs() <= 0.006);
    let tuer = w.welt(Vec3::new(0.5 * (t.fluegel[0].angel[0] + t.fluegel[1].angel[0]), t.schwelle, 0.0));
    c.check(nah(o.anker("werkstatt_tuer"), tuer), || format!("the anchor werkstatt_tuer {:?}, the frame gives {tuer:?}", o.anker("werkstatt_tuer")));
    c.check(nah(o.anker("werkstatt_raum"), w.raum_mitte()), || format!("the anchor werkstatt_raum {:?}, the frame gives {:?}", o.anker("werkstatt_raum"), w.raum_mitte()));
    // (the anchor's yaw looks out of the door: the house's +z)
    let raus = w.drehung().rotate(Vec3::new(0.0, 0.0, 1.0));
    let gier = game2_core::orte::gier_von(raus.x, raus.z).to_degrees();
    c.check(o.anker_zahl("werkstatt_tuer_gier").is_some_and(|g| (g - gier).abs() <= 0.051), || format!("the anchor's yaw {:?}, the frame gives {gier:.3}", o.anker_zahl("werkstatt_tuer_gier")));
    // the car in the lane beside the corner house (in the house's frame between its sides, behind the front), the coachman
    // 3,6 to 5 m from the fountain's middle, the start within 3 m of the tram stop's sign
    let wa = w.haus(o.auto.ort);
    let g = &o.gasse;
    c.check(wa.x > g.ecke + 0.9 && wa.x < g.ecke + g.breite - 0.9 && wa.z < -2.2, || format!("the car at {wa:?} of the house, the lane from x = {} on", g.ecke));
    // (after wave 4, S17) the car on the plan's marker auto_onkel (the town's anchor of that name, rounded to 1 cm and 0.1
    // degrees)
    c.check(o.anker("auto_onkel").is_some_and(|m| (m.x - o.auto.ort.x).abs() <= 0.006 && (m.z - o.auto.ort.z).abs() <= 0.006), || format!("the car at {:?}, the marker auto_onkel {:?}", o.auto.ort, o.anker("auto_onkel")));
    c.check(o.anker_zahl("auto_onkel_gier").is_some_and(|g| (g - o.auto.gier.to_degrees()).abs() <= 0.051), || format!("the car's yaw {:.3}, the marker's {:?}", o.auto.gier.to_degrees(), o.anker_zahl("auto_onkel_gier")));
    let eben = |a: Vec3, b: Vec3| Vec3::new(a.x - b.x, 0.0, a.z - b.z).length();
    let brunnen = o.anker("marktbrunnen").unwrap_or(Vec3::splat(1e9));
    c.check(o.leute.iter().any(|p| p.name == "lindner" && (3.6..=5.0).contains(&eben(p.ort.ort, brunnen))), || String::from("Lindner not by the fountain"));
    c.check(o.anker("haltestelle_244").is_some_and(|h| eben(o.start.ort, h) <= 3.0), || String::from("the start not by the tram stop"));
    // ---- the story
    match Inhalt::eingebaut() {
        Ok(i) => {
            let p = i.probleme();
            c.check(p.is_empty(), || format!("the content's validations: {p:?}"));
            // every step of the quest: a rule or a dialog that brings it about
            let alles = format!("{}{}{}", game2_core::inhalt::BENUTZEN, game2_core::inhalt::DIALOGE[0].1, game2_core::inhalt::DIALOGE[1].1);
            for f in ["set uhr.offen", "give zugfeder", "set uhr.repariert", "advance taschenuhr", "start taschenuhr", "give taschenuhr"] {
                c.check(alles.contains(f), || format!("nothing does „{f}“"));
            }
            let s = i.anfang();
            c.check(s.state.wallet.balance == 1200 && s.state.inventory.count("schluessel") == 1 && s.state.counters.get("schulden") == Some(&120000), || String::from("the start: 12 Mark, the key, the debts"));
            // the names (S13): the great-uncle is Haberland (the creditor names him, the ledger and the coachman too), the
            // coachman stays Lindner; the uncle's old name is nowhere, not in the English texts either
            let texte: Vec<String> = i.dialoge.iter().flat_map(|(_, d)| d.texts().into_iter().map(|t| t.text.clone())).chain(i.regeln.iter().filter_map(|r| r.sage.clone())).collect();
            let nennt = |n: &str| texte.iter().filter(|t| t.contains(n)).count();
            c.check(nennt("Brenner") == 0 && !crate::texte::UI_TSV.contains("Brenner"), || String::from("the great-uncle's old name Brenner is still in a text"));
            c.check(nennt("des alten Haberland") == 1 && nennt("Haberlands Kassenbuch") == 1 && nennt("Haberlands Werkstatt") == 1, || format!("the great-uncle Haberland: {} {} {}", nennt("des alten Haberland"), nennt("Haberlands Kassenbuch"), nennt("Haberlands Werkstatt")));
            c.check(i.dialoge.iter().any(|(n, d)| n == "lindner" && d.speakers.iter().any(|s| s.name.as_ref().is_some_and(|t| t.text == "Kutscher Lindner"))), || String::from("the coachman is not Kutscher Lindner"));
            for k in ["old Haberland's great-nephew", "Uncle Haberland's ledger", "Haberland's workshop"] {
                c.check(crate::texte::UI_TSV.contains(k), || format!("the English text „{k}“ is missing"));
            }
        }
        Err(e) => {
            c.check(false, || e);
        }
    }
    c.check(geld(1200) == "12,00" && geld(350) == "3,50" && geld(120000) == "1200,00" && geld(5) == "0,05", || String::from("the money's text"));
}

/// the legs of the style sample's figure (figur_bau.jfs: HUE, KNIE, FUSS, the toe), the root and the pelvis
fn beine() -> Skeleton {
    let mut b = Vec::new();
    b.push(Bone::new("root", None, Transform::IDENTITY));
    b.push(Bone::new("pelvis", Some(0), Transform::at(Vec3::new(0.0, 0.95, 0.0))));
    for (s, n) in [(1.0, "_l"), (-1.0, "_r")] {
        let p = b.len();
        b.push(Bone::new(&format!("thigh{n}"), Some(1), Transform::at(Vec3::new(s * 0.092, 0.94 - 0.95, 0.0))));
        b.push(Bone::new(&format!("calf{n}"), Some(p), Transform::at(Vec3::new(s * (0.1 - 0.092), 0.52 - 0.94, 0.015))));
        b.push(Bone::new(&format!("foot{n}"), Some(p + 1), Transform::at(Vec3::new(s * 0.005, 0.085 - 0.52, -0.025 - 0.015))));
        b.push(Bone::new(&format!("toe{n}"), Some(p + 2), Transform::at(Vec3::new(0.0, 0.03 - 0.085, 0.12 + 0.025))));
    }
    Skeleton::new(b).unwrap_or_else(|_| Skeleton::new(Vec::new()).unwrap_or_else(|_| unreachable!()))
}

/// a rotation from Euler degrees by matrices: Rz * Ry * Rx
fn euler_matrix(d: [f64; 3]) -> [[f64; 3]; 3] {
    let r = |x: f64| x * core::f64::consts::PI / 180.0;
    let (sx, cx) = physics::math::sincos(r(d[0]));
    let (sy, cy) = physics::math::sincos(r(d[1]));
    let (sz, cz) = physics::math::sincos(r(d[2]));
    let rx = [[1.0, 0.0, 0.0], [0.0, cx, -sx], [0.0, sx, cx]];
    let ry = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
    let rz = [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]];
    let mul = |a: [[f64; 3]; 3], b: [[f64; 3]; 3]| {
        let mut m = [[0.0; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
            }
        }
        m
    };
    mul(rz, mul(ry, rx))
}

/// the gait's checks on one skeleton
fn gang_auf(c: &mut Ctx, wo: &str, gd: &GangDaten, sk: &Skeleton) {
    let g = match Gang::neu(gd, sk) {
        Ok(g) => g,
        Err(e) => {
            c.check(false, || format!("{wo}: {e}"));
            return;
        }
    };
    c.note(&format!("{wo}: Schritt gehen {:.2} m, laufen {:.2} m je Runde; Bein vorn bis hinten beim Gehen {:.2} m", g.schritt[0], g.schritt[1], g.schrittlaenge(sk, 1)));
    // the loop closes: the pose at the clip's end is its start
    let mut a = Pose::rest(sk);
    let mut b = Pose::rest(sk);
    for (i, clip) in g.clips.iter().enumerate() {
        clip.sample(sk, 0.0, anim::Wrap::Clamp, &mut a);
        clip.sample(sk, clip.duration(), anim::Wrap::Clamp, &mut b);
        let mut d = 0.0f64;
        for (x, y) in a.local.iter().zip(&b.local) {
            d = d.max((x.rot.dot(y.rot).abs() - 1.0).abs());
        }
        c.check(d < 1e-12, || format!("{wo}: clip {i} does not close ({d:e})"));
    }
    // the feet on the ground at every phase and speed; the weights sum to 1
    let mut out = Pose::rest(sk);
    let mut tmp = [Pose::rest(sk), Pose::rest(sk)];
    let mut gw = Gangwerk::default();
    let mut schlimm = 0.0f64;
    let mut kontakt = [0u32; 2];
    for v in [0.0, 0.8, 1.5, 3.0, 4.5, 5.0] {
        for _ in 0..90 {
            gw.step(&g, v, 1.0 / 60.0);
            let w = gw.gewichte(&g);
            c.check(((w[0] + w[1] + w[2]) - 1.0).abs() < 1e-12 && w.iter().all(|x| *x >= 0.0), || format!("{wo}: weights {w:?}"));
            let h = gw.pose(&g, sk, &mut out, &mut tmp);
            let tief = g.tiefste(sk, &out) + h;
            schlimm = schlimm.max(tief.abs());
            if (v - 1.5).abs() < 1e-9 {
                // which foot is down (its lowest sole point within 1 cm of the ground)
                let pts = g.sohlen(sk, &out);
                let n = pts.len() / 2;
                for (k, half) in [&pts[..n], &pts[n..]].iter().enumerate() {
                    if half.iter().any(|p| (p.y + h).abs() < 0.01) {
                        kontakt[k] += 1;
                    }
                }
            }
        }
    }
    c.check(schlimm < 1e-9, || format!("{wo}: the lower foot {schlimm:e} m off the ground"));
    c.check(kontakt[0] > 20 && kontakt[1] > 20, || format!("{wo}: walking, the feet touched the ground {kontakt:?} of 90 ticks"));
    // the weights by speed
    let mut gw = Gangwerk { tempo: 1.5, ..Gangwerk::default() };
    c.check(gw.gewichte(&g) == [0.0, 1.0, 0.0], || format!("{wo}: at walking speed {:?}", gw.gewichte(&g)));
    gw.tempo = 3.0;
    c.check(gw.gewichte(&g) == [0.0, 0.5, 0.5], || format!("{wo}: half way to running {:?}", gw.gewichte(&g)));
    // the phase advances by speed / stride
    let mut gw = Gangwerk { tempo: 1.5, ..Gangwerk::default() };
    gw.step(&g, 1.5, 0.1);
    c.check((gw.phase - 0.15 / g.schritt[0]).abs() < 1e-12, || format!("{wo}: the phase {} after 0.1 s at 1.5 m/s, stride {}", gw.phase, g.schritt[0]));
}

/// (S18) the seated poses on the baked figure: the wrists beside the turned rim, the turn's sense, heels and balls of the feet
fn fahrer_auf(c: &mut Ctx, fd: &FahrerDaten, gd: &GangDaten, sk: &Skeleton) {
    let f = match Fahrer::neu(fd, sk) {
        Ok(f) => f,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    c.check(f.fehlt.is_empty(), || format!("the figure lacks bones of fahrer.jfs: {:?}", f.fehlt));
    let (Some(hl), Some(hr)) = (sk.find("hand_l"), sk.find("hand_r")) else {
        c.check(false, || String::from("no hands"));
        return;
    };
    // the wrist's place beside the tube's middle, as fahrer_probe.jfs puts it (GRIFF along the hand, HANDDICK and the tube out)
    let soll = physics::math::sqrt(0.08 * 0.08 + (0.022 + 0.018) * (0.022 + 0.018));
    let mut pose = Pose::rest(sk);
    let mut m: Vec<Transform> = Vec::new();
    let mut schlimm = [0.0f64; 2];
    let mut handy = [[0.0f64; 2]; 3];
    for i in 0..=16 {
        let grad = -40.0 + 5.0 * i as f64;
        let an_key = i % 4 == 0;
        f.pose(sk, grad, &mut pose);
        sk.model(&pose, &mut m);
        for (k, (b, s)) in [(hl, 1.0), (hr, -1.0)].iter().enumerate() {
            let w = m[*b].pos + fd.wurzel;
            let g = fd.lenkrad_mitte + fd.lenkrad_drehung(grad).rotate(Vec3::new(s * 0.2, 0.0, 0.0));
            let d = ((w - g).length() - soll).abs();
            let e = &mut schlimm[if an_key { 0 } else { 1 }];
            *e = e.max(d);
            if grad == -40.0 || grad == 0.0 || grad == 40.0 {
                handy[(grad / 40.0 + 1.0) as usize][k] = w.y;
            }
        }
    }
    c.check(schlimm[0] < 0.002, || format!("fahrer: at a key a wrist lies {:.4} m off its place beside the rim", schlimm[0]));
    c.check(schlimm[1] < 0.02, || format!("fahrer: between the keys a wrist lies {:.4} m off its place beside the turned rim", schlimm[1]));
    c.check(handy[2][0] < handy[1][0] && handy[2][1] > handy[1][1] && handy[0][0] > handy[1][0] && handy[0][1] < handy[1][1], || format!("fahrer: the hands' heights at -40, 0, 40 degrees {handy:?} (left turn: the left hand down, the right up)"));
    // the soles: the heels on the floor of the car (its top 0.635 m over the ground), the balls of the feet on the pedals above
    let g = match Gang::neu(gd, sk) {
        Ok(g) => g,
        Err(_) => return,
    };
    f.pose(sk, 0.0, &mut pose);
    let pts: Vec<Vec3> = g.sohlen(sk, &pose).iter().map(|p| *p + fd.wurzel).collect();
    // (gang.jfs: sohle ferse, ballen, spitze links, then rechts)
    let ok = pts.len() == 6 && [0usize, 3].iter().all(|&k| (pts[k].y - 0.635).abs() < 0.01 && pts[k + 1].y > pts[k].y + 0.04);
    c.check(ok, || format!("fahrer: the soles {pts:?}"));
    c.note(&format!("fahrer: die Handgelenke an den Stellungen {:.4} m, dazwischen {:.4} m neben ihrem Platz am Kranz; die Fersen {:.3} / {:.3} m hoch", schlimm[0], schlimm[1], pts.first().map_or(0.0, |p| p.y), pts.get(3).map_or(0.0, |p| p.y)));
}

pub fn gang(c: &mut Ctx) {
    let gd = match GangDaten::eingebaut() {
        Ok(g) => g,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    // Euler as modeltool: the quaternion against matrices by hand, for every key of the file
    let mut schlimm = 0.0f64;
    for a in &gd.ablaeufe {
        for k in &a.keys {
            for (_, e) in &k.knochen {
                let q = euler(*e);
                let m = euler_matrix(*e);
                for (i, axis) in [Vec3::X, Vec3::Y, Vec3::Z].iter().enumerate() {
                    let r = q.rotate(*axis);
                    for (j, rj) in [r.x, r.y, r.z].iter().enumerate() {
                        schlimm = schlimm.max((rj - m[j][i]).abs());
                    }
                }
            }
        }
    }
    c.check(schlimm < 1e-14, || format!("Euler against matrices: {schlimm:e}"));
    c.check(euler([0.0, 0.0, 0.0]) == Quat::IDENTITY, || String::from("no turn"));
    // (S18) the seated poses: the file, and the same Euler check for its keys
    let fd = match FahrerDaten::eingebaut() {
        Ok(f) => Some(f),
        Err(e) => {
            c.check(false, || e);
            None
        }
    };
    if let Some(fd) = &fd {
        c.check(fd.bereich() == (-40.0, 40.0) && fd.stellungen.len() == 5, || format!("fahrer.jfs: {} keys over {:?}", fd.stellungen.len(), fd.bereich()));
        c.check((fd.lenkrad_achse.length() - 1.0).abs() < 1e-12 && fd.lenkrad_achse.y > 0.0 && fd.lenkrad_achse.z < 0.0, || format!("fahrer.jfs: the wheel's axis {:?} (up and back to the driver)", fd.lenkrad_achse));
        let mut schlimm = 0.0f64;
        for st in &fd.stellungen {
            for (_, e) in &st.knochen {
                let q = euler(*e);
                let m = euler_matrix(*e);
                for (i, axis) in [Vec3::X, Vec3::Y, Vec3::Z].iter().enumerate() {
                    let r = q.rotate(*axis);
                    for (j, rj) in [r.x, r.y, r.z].iter().enumerate() {
                        schlimm = schlimm.max((rj - m[j][i]).abs());
                    }
                }
            }
        }
        c.check(schlimm < 1e-14, || format!("fahrer.jfs: Euler against matrices: {schlimm:e}"));
    }
    gang_auf(c, "Beine", &gd, &beine());
    // the baked figure: all its bones
    if let Some(dir) = crate::welt::ordner() {
        match crate::welt::Welt::laden(&dir) {
            Ok(w) => match anim::Rig::from_skin(&w.figur, 0) {
                Ok(rig) => {
                    let g = Gang::neu(&gd, &rig.skeleton);
                    c.check(g.as_ref().is_ok_and(|g| g.fehlt.is_empty()), || format!("the figure lacks bones of gang.jfs: {:?}", g.map(|g| g.fehlt)));
                    c.check(rig.skeleton.len() == 56, || format!("the figure has {} bones", rig.skeleton.len()));
                    gang_auf(c, "Figur", &gd, &rig.skeleton);
                    if let Some(fd) = &fd {
                        fahrer_auf(c, fd, &gd, &rig.skeleton);
                    }
                }
                Err(e) => {
                    c.check(false, || format!("the figure's rig: {e:?}"));
                }
            },
            Err(e) => {
                c.check(false, || e);
            }
        }
    } else {
        c.note("ohne gebackene Welt: nur die Beine");
    }
    let _ = vec![0u8];
}

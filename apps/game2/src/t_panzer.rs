// t_panzer -- (experiment) game2 --test panzer: the Tiger on a plain of cobbles far from the town, driven by the game's own input
// (Spiel::tick); game2 --panzer-bilder DIR [--nur NAME,..]: the Tiger in the baked town offscreen, standing, driving, firing
//
//   masse       panzer.rs has the numbers of content/fahrzeuge/tiger_masse.jfs
//   steht       it settles on its springs at the model's height, level, all 16 wheels on the ground, and stays where it is
//   fahren      full throttle: near its top speed, straight; the tracks run as fast as the hull; the brake stops it
//   wenden      on the spot: it turns and hardly moves away; in a bend it turns the way the key says
//   bordstein   over a kerb of 15 cm: its wheels climb it one after the other, the hull stays calm
//   hang        parked on a slope of 8 degrees it does not creep
//   mauer       a wall stops it
//   plaetze     F1, F2, F3: three eyes; the hatch is open only for the commander, whose looking round leaves the turret alone
//   turm        the turret turns 8.51 degrees a second while the gunner holds A or D, slower the finer the sight, and stops when he lets
//               go; W and S take the gun to its limits; his mouse does nothing, he does not drive
//   schuss      it fires (only the gunner does), the hull rocks, the shell meets what the sight's middle shows; the next round takes its time;
//               over 800 m it drops as far as the sight's mark says
//   gewehre     14 shots a second, a belt of 150, a new one after its time; the bow's ball follows the driver's eye to its stops
//   kette       the links' way closed, as long as 96 links, each as far from the next as the pitch; the sprocket's teeth in the middle of the
//               links that lie on it
//   platz       where it stands on the market neither the traffic nor the tram passes
//   einsteigen  in and out by the game's "use"; a save from inside puts the figure beside it

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::daten::Daten;
use game2_core::panzer::{self, kettenweg, Panzer, Platz, ACHSEN, GLIEDER, TEILUNG};
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use game2_core::welt;
use physics::{Iso, Quat, RigidBody, Shape, Vec3};

use crate::{out, Ctx};

const MASSE: &str = include_str!("../content/fahrzeuge/tiger_masse.jfs");

/// where the plain is: far beside the replica of the market
const X: f64 = 4000.0;
const GRAD: f64 = core::f64::consts::PI / 180.0;

fn ebene() -> Result<Spiel, String> {
    let mut s = crate::t_spiel::nachbau_spiel()?;
    welt::kiste(&mut s.sim, Vec3::new(X - 900.0, -1.0, -900.0), Vec3::new(X + 900.0, 0.0, 900.0));
    Ok(s)
}

fn p(s: &Spiel) -> &Panzer {
    s.panzer.as_ref().unwrap_or_else(|| unreachable!())
}

fn lage(s: &Spiel) -> Iso {
    p(s).lage(&s.sim)
}

/// a Tiger on the plain facing -z with the player in it, settled
fn besetzt() -> Result<Spiel, String> {
    let mut s = ebene()?;
    s.panzer_aufstellen(Vec3::new(X, 0.0, 0.0), 0.0);
    lauf(&mut s, 60, &Eingabe::default());
    s.benutzen("panzer");
    lauf(&mut s, 60, &Eingabe::default());
    Ok(s)
}

fn lauf(s: &mut Spiel, n: u32, e: &Eingabe) {
    for _ in 0..n {
        s.tick(e);
    }
}

/// the lean against the vertical (degrees)
fn neigung(l: &Iso) -> f64 {
    let u = l.rot.rotate(Vec3::Y);
    physics::math::atan2(physics::math::sqrt(u.x * u.x + u.z * u.z), u.y) / GRAD
}

/// the yaw of the hull's front
fn gier(s: &Spiel) -> f64 {
    let v = lage(s).rot.rotate(Vec3::new(0.0, 0.0, 1.0));
    physics::math::atan2(-v.x, -v.z)
}

pub fn run(c: &mut Ctx) {
    masse(c);
    kette(c);
    let mut alle = || -> Result<(), String> {
        steht(c)?;
        fahren(c)?;
        wenden(c)?;
        bordstein(c)?;
        hang(c)?;
        mauer(c)?;
        plaetze(c)?;
        turm(c)?;
        schuss(c)?;
        gewehre(c)?;
        einsteigen(c)?;
        platz(c)
    };
    if let Err(e) = alle() {
        c.check(false, || e);
    }
}

fn masse(c: &mut Ctx) {
    let d = match Daten::lesen(MASSE) {
        Ok(d) => d,
        Err(e) => {
            c.check(false, || format!("tiger_masse.jfs: {e}"));
            return;
        }
    };
    let eins = [
        ("ACHSEN", ACHSEN as f64),
        ("ABSTAND", panzer::ABSTAND),
        ("ROLLE_R", panzer::ROLLE_R),
        ("ROLLE_Y", panzer::ROLLE_Y),
        ("SPUR", panzer::SPUR),
        ("ARM", panzer::ARM),
        ("ARM_Y", panzer::ARM_Y),
        ("GLIEDER", GLIEDER as f64),
        ("TEILUNG", TEILUNG),
        ("BOLZEN_Y", panzer::BOLZEN_Y),
        ("AUF_ROLLE", panzer::AUF_ROLLE),
        ("ZAEHNE", panzer::ZAEHNE),
        ("LEIT_R", panzer::LEIT_R),
        ("DACH", panzer::DACH),
        ("TURM_Z", panzer::TURM_Z),
        ("MUENDUNG", panzer::MUENDUNG),
        ("RUECKLAUF", panzer::RUECKLAUF),
        ("KUPPEL_Y", panzer::KUPPEL_Y),
    ];
    for (n, soll) in eins {
        let z = d.get(n).and_then(|v| v.zahl());
        c.check(z == Some(soll), || format!("masse: {n} ist {z:?} im Modell, {soll} im Spiel"));
    }
    let z = d.get("BUG_MG").and_then(|v| v.zahlen::<3>());
    c.check(z == Some(panzer::BUG_MG), || format!("masse: BUG_MG ist {z:?} im Modell"));
    for (n, soll) in [("TRIEB", panzer::TRIEB), ("LEIT", panzer::LEIT), ("ZAPFEN", panzer::ZAPFEN), ("KUPPEL", panzer::KUPPEL)] {
        let z = d.get(n).and_then(|v| v.zahlen::<2>());
        c.check(z == Some(soll), || format!("masse: {n} ist {z:?} im Modell, {soll:?} im Spiel"));
    }
}

/// the driver (0), the gunner (1), the commander (2)
fn auf_platz(s: &mut Spiel, n: u8) {
    s.tick(&Eingabe { platz: Some(n), ..Eingabe::default() });
}

/// the angle between two directions (degrees)
fn winkel(a: Vec3, b: Vec3) -> f64 {
    physics::math::atan2(a.cross(b).length(), a.dot(b)) / GRAD
}

fn kette(c: &mut Ctx) {
    // at rest, every wheel up, every wheel down, over a wave
    let mut welle = [0.0; ACHSEN];
    for (i, h) in welle.iter_mut().enumerate() {
        *h = 0.09 * physics::math::sin(i as f64 * 1.3);
    }
    let mut plaetze = Vec::new();
    for hub in [[0.0; ACHSEN], [0.17; ACHSEN], [-0.13; ACHSEN], welle] {
        let w = kettenweg(&hub);
        let (a, b) = (w.p[0], w.p[w.p.len() - 1]);
        c.check(a == b, || format!("kette: der Weg ist offen: {a:?} {b:?}"));
        let t = w.lang / GLIEDER as f64;
        c.check((t / TEILUNG - 1.0).abs() < 0.035, || format!("kette: {:.1} mm je Glied statt {:.0}", t * 1000.0, TEILUNG * 1000.0));
        for lauf in [0.0, 0.037, 1.234, -5.6] {
            let zahn = w.glieder(lauf, &mut plaetze);
            c.check(plaetze.len() == GLIEDER, || format!("kette: {} Glieder", plaetze.len()));
            let (mut kurz, mut lang, mut daneben, mut drauf) = (f64::MAX, 0.0f64, 0.0f64, 0);
            for i in 0..plaetze.len() {
                let (a, b) = (plaetze[i], plaetze[(i + 1) % plaetze.len()]);
                let l = physics::math::sqrt((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1]));
                (kurz, lang) = (kurz.min(l), lang.max(l));
                // a link on the sprocket: its middle where a tooth is (they stand every 18 degrees, turned by -zahn)
                let m = [0.5 * (a[0] + b[0]) - panzer::TRIEB[0], 0.5 * (a[1] + b[1]) - panzer::TRIEB[1]];
                let r = physics::math::sqrt(m[0] * m[0] + m[1] * m[1]);
                if m[0] > 0.1 && (r - panzer::TRIEB_R).abs() < 0.012 {
                    let teil = core::f64::consts::TAU / panzer::ZAEHNE;
                    let w = (physics::math::atan2(m[1], m[0]) + zahn) / teil;
                    let rest = (w - (w + if w < 0.0 { -0.5 } else { 0.5 }) as i64 as f64).abs() * teil * panzer::TRIEB_R;
                    daneben = daneben.max(rest);
                    drauf += 1;
                }
            }
            c.check(lang <= 1.04 * t.max(TEILUNG) && kurz > 0.96 * t.min(TEILUNG), || format!("kette: Glieder von {:.1} bis {:.1} mm, Teilung {:.1}", kurz * 1000.0, lang * 1000.0, t * 1000.0));
            c.check(drauf >= 5 && daneben < 0.004, || format!("kette: {drauf} Glieder auf dem Triebrad, ein Zahn {:.0} mm neben seinem Fenster", daneben * 1000.0));
        }
    }
}

fn steht(c: &mut Ctx) -> Result<(), String> {
    let mut s = ebene()?;
    s.panzer_aufstellen(Vec3::new(X, 0.0, 0.0), 0.4);
    lauf(&mut s, 240, &Eingabe::default());
    let l = lage(&s);
    c.check(l.pos.y.abs() < 0.012 && neigung(&l) < 0.4, || format!("steht: {:.0} mm über dem Boden, {:.2} Grad schief", l.pos.y * 1000.0, neigung(&l)));
    let traegt = p(&s).ketten.iter().flat_map(|k| k.rollen).filter(|r| r.traegt && r.hub.abs() < 0.03).count();
    c.check(traegt == 16, || format!("steht: {traegt} von 16 Rollen tragen in Ruhelage"));
    lauf(&mut s, 900, &Eingabe::default());
    let weg = (lage(&s).pos - l.pos).length();
    c.check(weg < 0.002, || format!("steht: in 15 s {:.1} mm gewandert", weg * 1000.0));
    Ok(())
}

fn fahren(c: &mut Ctx) -> Result<(), String> {
    let mut s = besetzt()?;
    let von = lage(&s).pos;
    let mut steil = 0.0f64;
    for _ in 0..720 {
        s.tick(&Eingabe { vor: 1.0, ..Eingabe::default() });
        steil = steil.max(neigung(&lage(&s)));
    }
    let (l, v) = (lage(&s), p(&s).tempo(&s.sim));
    let k = p(&s).ketten[0].tempo;
    c.note(&format!("nach 12 s {:.1} km/h, {:.0} m weit, die Wanne nickt höchstens {steil:.1} Grad", v * 3.6, (l.pos - von).length()));
    c.check(v > 0.85 * panzer::VOR, || format!("fahren: nur {:.1} m/s", v));
    c.check((l.pos.x - von.x).abs() < 0.3 && l.pos.z < von.z - 40.0, || format!("fahren: nicht geradeaus: {:?}", l.pos - von));
    c.check((k - v).abs() < 0.06 * v, || format!("fahren: die Kette läuft {k:.2}, die Wanne {v:.2} m/s"));
    c.check(steil < 5.0, || format!("fahren: {steil:.1} Grad genickt"));
    let z = l.pos.z;
    let mut takte = 0;
    while p(&s).tempo(&s.sim) > 0.1 && takte < 600 {
        s.tick(&Eingabe { bremse: true, ..Eingabe::default() });
        takte += 1;
    }
    let weg = (lage(&s).pos.z - z).abs();
    c.check(takte < 300 && weg < 20.0, || format!("fahren: der Bremsweg ist {weg:.1} m, {takte} Takte"));
    // back
    let z = lage(&s).pos.z;
    lauf(&mut s, 240, &Eingabe { vor: -1.0, ..Eingabe::default() });
    let v = p(&s).tempo(&s.sim);
    c.check(v < -0.8 * panzer::ZURUECK && lage(&s).pos.z > z + 5.0, || format!("fahren: rückwärts {v:.1} m/s"));
    Ok(())
}

fn wenden(c: &mut Ctx) -> Result<(), String> {
    for (seite, wort) in [(-1.0, "links"), (1.0, "rechts")] {
        let mut s = besetzt()?;
        let von = lage(&s).pos;
        let mut g = gier(&s);
        let mut summe = 0.0;
        for _ in 0..360 {
            s.tick(&Eingabe { seite, ..Eingabe::default() });
            let h = gier(&s);
            summe += game::camera::wrap_angle(h - g);
            g = h;
        }
        let weg = (lage(&s).pos - von).length();
        c.note(&format!("auf der Stelle nach {wort}: {:.0} Grad in 6 s, {:.2} m gewandert", summe / GRAD, weg));
        // (left is a growing yaw)
        c.check(-summe * seite > 90.0 * GRAD && weg < 1.2, || format!("wenden: nach {wort} {:.0} Grad, {weg:.2} m", summe / GRAD));
        // in a bend
        let mut s = besetzt()?;
        lauf(&mut s, 360, &Eingabe { vor: 1.0, ..Eingabe::default() });
        let g = gier(&s);
        lauf(&mut s, 180, &Eingabe { vor: 1.0, seite, ..Eingabe::default() });
        let d = game::camera::wrap_angle(gier(&s) - g);
        c.check(-d * seite > 25.0 * GRAD && neigung(&lage(&s)) < 6.0, || format!("wenden: in Fahrt nach {wort} {:.0} Grad, {:.1} Grad schief", d / GRAD, neigung(&lage(&s))));
    }
    Ok(())
}

fn bordstein(c: &mut Ctx) -> Result<(), String> {
    let mut s = besetzt()?;
    welt::kiste(&mut s.sim, Vec3::new(X - 40.0, 0.0, -80.0), Vec3::new(X + 40.0, 0.15, -20.0));
    let (mut steil, mut ruck, mut hub) = (0.0f64, 0.0f64, 0.0f64);
    let mut vy = 0.0;
    for k in 0..900 {
        s.tick(&Eingabe { vor: if p(&s).tempo(&s.sim) < 5.0 { 1.0 } else { 0.0 }, ..Eingabe::default() });
        let y = s.sim.velocity(p(&s).koerper).map_or(0.0, |v| v.0.y);
        if k > 5 {
            ruck = ruck.max((y - vy).abs() / DT);
        }
        vy = y;
        steil = steil.max(neigung(&lage(&s)));
        hub = hub.max(p(&s).ketten[0].rollen.iter().map(|r| r.hub).fold(0.0, f64::max));
        if lage(&s).pos.z < -40.0 {
            break;
        }
    }
    let l = lage(&s);
    c.note(&format!("über den Bordstein: {steil:.1} Grad geneigt, eine Rolle {:.0} mm eingefedert, größte Beschleunigung {ruck:.1} m/s²", hub * 1000.0));
    c.check(l.pos.z < -40.0 && (l.pos.y - 0.15).abs() < 0.05, || format!("bordstein: steht bei {:?}", l.pos));
    c.check(steil < 6.0 && hub > 0.05 && ruck < 25.0, || format!("bordstein: {steil:.1} Grad, {:.0} mm, {ruck:.0} m/s²", hub * 1000.0));
    Ok(())
}

fn hang(c: &mut Ctx) -> Result<(), String> {
    let mut s = ebene()?;
    let q = Quat::from_axis_angle(Vec3::X, 8.0 * GRAD);
    let mitte = Vec3::new(X, 6.0, -300.0);
    s.sim.add(RigidBody::fixed(Shape::cuboid(Vec3::new(20.0, 0.5, 30.0)), Iso::new(mitte, q)).with_layers(welt::EBENE_WELT, u32::MAX)).map_err(|e| format!("{e:?}"))?;
    let oben = mitte + q.rotate(Vec3::new(0.0, 0.5, 0.0));
    s.panzer_aufstellen(oben + Vec3::new(0.0, 0.25, 0.0), 0.0);
    lauf(&mut s, 400, &Eingabe::default());
    let a = lage(&s).pos;
    lauf(&mut s, 1200, &Eingabe::default());
    let weg = (lage(&s).pos - a).length();
    c.check(weg < 0.005 && neigung(&lage(&s)) > 6.0, || format!("hang: in 20 s {:.0} mm gerutscht, {:.1} Grad geneigt", weg * 1000.0, neigung(&lage(&s))));
    Ok(())
}

fn mauer(c: &mut Ctx) -> Result<(), String> {
    let mut s = besetzt()?;
    welt::kiste(&mut s.sim, Vec3::new(X - 40.0, 0.0, -32.0), Vec3::new(X + 40.0, 5.0, -30.0));
    lauf(&mut s, 900, &Eingabe { vor: 1.0, ..Eingabe::default() });
    let l = lage(&s);
    c.check(l.pos.z > -28.0 && l.pos.z < -24.0 && neigung(&l) < 5.0, || format!("mauer: steht bei z = {:.2}, {:.1} Grad geneigt", l.pos.z, neigung(&l)));
    Ok(())
}

fn plaetze(c: &mut Ctx) -> Result<(), String> {
    let mut s = besetzt()?;
    c.check(s.platz() == Some(Platz::Kommandant), || format!("plaetze: nach dem Einsteigen {:?}", s.platz()));
    // the commander looks round, the turret stays; he does not fire
    let (t, g) = (p(&s).turm, s.kamera.yaw);
    for k in 0..240 {
        s.tick(&Eingabe { blick_x: 0.01, feuer: k == 100, mg: true, ..Eingabe::default() });
    }
    c.check((p(&s).turm - t).abs() < 1e-9 && game::camera::wrap_angle(s.kamera.yaw - g).abs() > 2.0, || format!("plaetze: der Kommandant dreht den Turm um {:.2} Grad", (p(&s).turm - t) / GRAD));
    c.check(p(&s).schuss.is_none() && p(&s).kugeln.iter().all(|k| k.is_none()), || String::from("plaetze: der Kommandant schießt"));
    // the gunner's eye beside the gun, the driver's at the visor: ahead, level, in nobody's steel
    for (n, platz, ort) in [(1, Platz::Richtschuetze, Vec3::new(0.445, 2.26, 1.37)), (0, Platz::Fahrer, panzer::SEHSCHLITZ)] {
        auf_platz(&mut s, n);
        lauf(&mut s, 60, &Eingabe::default());
        let (l, v) = (lage(&s), s.ansicht());
        let q = l.inverse_transform_point(v.eye);
        c.check(s.platz() == Some(platz) && (q - ort).length() < 0.12, || format!("plaetze: {platz:?}: das Auge bei {q:?}"));
        c.check(winkel(v.forward, l.rot.rotate(Vec3::new(0.0, 0.0, 1.0))) < 3.0 && (v.up.dot(v.forward)).abs() < 1e-9, || format!("plaetze: {platz:?} blickt nach {:?}", v.forward));
        c.check(p(&s).luke == 0.0, || format!("plaetze: {platz:?}: die Luke ist offen"));
        // the driver drives, his eye goes with the tank; the gunner does not, his keys are the gun's, his mouse is nothing
        let (von, rohr) = (l.pos, p(&s).rohr);
        lauf(&mut s, 120, &Eingabe { vor: 1.0, ..Eingabe::default() });
        let weg = (lage(&s).pos - von).length();
        if platz == Platz::Fahrer {
            c.check(weg > 1.5 && (s.ansicht().eye - v.eye).length() > 1.5 && p(&s).rohr == rohr, || format!("plaetze: der Fahrer kommt {weg:.2} m weit"));
        } else {
            c.check(weg < 0.02 && p(&s).rohr > rohr + 5.0 * GRAD, || format!("plaetze: der Richtschütze fährt {weg:.2} m, das Rohr steht auf {:.1} Grad", p(&s).rohr / GRAD));
            lauf(&mut s, 30, &Eingabe::default());
            let (t, r) = (p(&s).turm, p(&s).rohr);
            lauf(&mut s, 60, &Eingabe { blick_x: 0.02, blick_y: 0.02, umsehen: true, ..Eingabe::default() });
            c.check(p(&s).turm == t && p(&s).rohr == r, || String::from("plaetze: die Maus bewegt die Kanone"));
        }
        lauf(&mut s, 120, &Eingabe { bremse: true, ..Eingabe::default() });
    }
    auf_platz(&mut s, 2);
    lauf(&mut s, 60, &Eingabe::default());
    c.check(s.platz() == Some(Platz::Kommandant) && p(&s).luke > 0.9, || String::from("plaetze: zurück in der Luke ist sie zu"));
    Ok(())
}

fn turm(c: &mut Ctx) -> Result<(), String> {
    // ---- the speed at each magnification, from its steady turn
    for (n, zoom) in panzer::ZOOM.into_iter().enumerate() {
        let mut s = besetzt()?;
        auf_platz(&mut s, 1);
        for _ in 0..n {
            s.tick(&Eingabe { zoom: 1.0, ..Eingabe::default() });
        }
        lauf(&mut s, 90, &Eingabe::default());
        let links = Eingabe { seite: -1.0, ..Eingabe::default() };
        lauf(&mut s, 60, &links);
        let t = p(&s).turm;
        lauf(&mut s, 120, &links);
        let tempo = (p(&s).turm - t) / 2.0 / GRAD;
        let soll = 8.51 * panzer::ZOOM_TEMPO[n];
        let feld = s.blickfeld(crate::szene::FELD) / GRAD;
        c.note(&format!("der Turm dreht bei {zoom}facher Vergrößerung {tempo:.2} Grad je Sekunde (eine Umdrehung in {:.0} s), das Bild ist {feld:.1} Grad hoch", 360.0 / tempo));
        c.check((tempo - soll).abs() < 0.02, || format!("turm: {tempo:.3} Grad/s bei {zoom}fach statt {soll:.3}"));
        // the key let go: it stops; a short press is a small step
        lauf(&mut s, 30, &Eingabe::default());
        let t = p(&s).turm;
        lauf(&mut s, 60, &Eingabe::default());
        c.check(p(&s).turm == t, || String::from("turm: er dreht ohne Taste weiter"));
        lauf(&mut s, 4, &links);
        lauf(&mut s, 30, &Eingabe::default());
        let schritt = (p(&s).turm - t) / GRAD;
        c.note(&format!("ein kurzer Druck bei {zoom}facher Vergrößerung: {schritt:.3} Grad ({:.0} cm auf 100 m)", schritt * GRAD * 10_000.0));
        c.check(schritt > 0.005 && schritt < 0.25, || format!("turm: ein kurzer Druck sind {schritt:.3} Grad"));
    }
    // ---- the gun up and down to its limits, the turret to the right
    let mut s = besetzt()?;
    auf_platz(&mut s, 1);
    lauf(&mut s, 300, &Eingabe { vor: 1.0, seite: 1.0, ..Eingabe::default() });
    c.check((p(&s).rohr - panzer::ROHR_OBEN).abs() < 1e-9 && p(&s).turm < -35.0 * GRAD, || format!("turm: oben {:.2} Grad, rechts {:.2}", p(&s).rohr / GRAD, p(&s).turm / GRAD));
    lauf(&mut s, 400, &Eingabe { vor: -1.0, ..Eingabe::default() });
    c.check((p(&s).rohr - panzer::ROHR_UNTEN).abs() < 1e-9, || format!("turm: unten {:.2} Grad", p(&s).rohr / GRAD));
    Ok(())
}

fn schuss(c: &mut Ctx) -> Result<(), String> {
    let mut s = besetzt()?;
    welt::kiste(&mut s.sim, Vec3::new(X - 40.0, 0.0, -62.0), Vec3::new(X + 40.0, 12.0, -60.0));
    auf_platz(&mut s, 1);
    lauf(&mut s, 120, &Eingabe::default());
    // what the sight's middle shows
    let v = s.ansicht();
    let Some((_, h)) = s.sim.world().ray_cast(v.eye, v.forward, 500.0, &physics::Filter::mask(welt::EBENE_WELT)) else { return Err(String::from("schuss: die Optik sieht die Mauer nicht")) };
    s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
    let laut = s.laute.len();
    let Some(x) = p(&s).schuss else { return Err(String::from("schuss: nichts fiel")) };
    let daneben = x.treffer.map_or(f64::MAX, |t| (t.0 - h.point).length());
    c.check(daneben < 0.10, || format!("schuss: traf {:?}, die Optik zeigt {:?}", x.treffer, h.point));
    c.check((x.flug - 55.0 / panzer::V0).abs() < 0.01, || format!("schuss: {:.3} s unterwegs", x.flug));
    c.check(laut == 1, || format!("schuss: {laut} Laute im ersten Takt"));
    let mut knall = 0;
    let mut nick = 0.0f64;
    let mut zurueck = 0.0f64;
    for _ in 0..60 {
        s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
        nick = nick.max(neigung(&lage(&s)));
        zurueck = zurueck.max(p(&s).stand(&s.sim).zurueck);
        knall += s.laute.iter().filter(|l| l.art == game2_core::umfeld::LautArt::Einschlag).count();
    }
    c.note(&format!("beim Schuss nickt die Wanne {nick:.1} Grad, das Rohr läuft {:.0} cm zurück", zurueck * 100.0));
    c.check(nick > 0.4 && nick < 6.0 && zurueck > 0.4, || format!("schuss: {nick:.2} Grad, {zurueck:.2} m"));
    c.check(p(&s).schuss.is_some_and(|y| y.nr == x.nr), || String::from("schuss: ein zweiter, bevor geladen war"));
    lauf(&mut s, (panzer::LADEZEIT / DT) as u32, &Eingabe::default());
    s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
    c.check(p(&s).schuss.is_some_and(|y| y.nr == x.nr + 1), || String::from("schuss: kein zweiter nach dem Laden"));
    c.check(knall == 1 && p(&s).granaten == panzer::GRANATEN - 2, || format!("schuss: {knall} Einschläge, noch {} Granaten", p(&s).granaten));
    // ---- far away: the drop is the mark's
    let mut s = besetzt()?;
    welt::kiste(&mut s.sim, Vec3::new(X - 60.0, 0.0, -806.0), Vec3::new(X + 60.0, 60.0, -804.0));
    auf_platz(&mut s, 1);
    // (up a little, so that the shell reaches the wall)
    lauf(&mut s, 12, &Eingabe { vor: 1.0, ..Eingabe::default() });
    lauf(&mut s, 60, &Eingabe::default());
    s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
    let Some(x) = p(&s).schuss else { return Err(String::from("schuss: nichts fiel")) };
    let Some((q, _)) = x.treffer else { return Err(String::from("schuss: die ferne Mauer verfehlt")) };
    let d = q - x.muendung;
    let gefallen = winkel(x.richtung, d) * GRAD;
    let marke = panzer::fall(d.length());
    c.note(&format!("auf {:.0} m ist die Granate {:.1} m gefallen, {:.2} s unterwegs", d.length(), gefallen * d.length(), x.flug));
    c.check((gefallen / marke - 1.0).abs() < 0.03, || format!("schuss: {gefallen:.5} gefallen, die Marke sagt {marke:.5}"));
    Ok(())
}

fn gewehre(c: &mut Ctx) -> Result<(), String> {
    // ---- the gunner's, on a wall
    let mut s = besetzt()?;
    welt::kiste(&mut s.sim, Vec3::new(X - 200.0, 0.0, -102.0), Vec3::new(X + 200.0, 60.0, -100.0));
    auf_platz(&mut s, 1);
    lauf(&mut s, 60, &Eingabe::default());
    let v = s.ansicht();
    let Some((_, h)) = s.sim.world().ray_cast(v.eye, v.forward, 500.0, &physics::Filter::mask(welt::EBENE_WELT)) else { return Err(String::from("gewehre: keine Mauer")) };
    let (mut letzte, mut weit, mut zahl, mut leucht) = (0, 0.0f64, 0, 0);
    let mut zeit = 0;
    let mut gurt = 0;
    while p(&s).mg[0].laedt == 0.0 && zeit < 1200 {
        s.tick(&Eingabe { mg: true, ..Eingabe::default() });
        gurt += s.laute.iter().filter(|l| l.art == game2_core::umfeld::LautArt::Gurt).count();
        zeit += 1;
        for k in p(&s).kugeln.iter().flatten().filter(|k| k.nr > letzte).copied().collect::<Vec<_>>() {
            letzte = letzte.max(k.nr);
            zahl += 1;
            leucht += u32::from(k.leucht);
            c.check(!k.bug, || String::from("gewehre: das Bug-MG schießt beim Richtschützen"));
            if let Some((q, _)) = k.treffer {
                weit = weit.max((q - h.point).length());
            }
        }
    }
    let rate = zahl as f64 / (zeit as f64 * DT);
    c.note(&format!("ein Gurt: {zahl} Schuss in {:.1} s ({rate:.1} je Sekunde, {leucht} mit Leuchtspur), auf 100 m höchstens {:.0} cm neben der Mitte", zeit as f64 * DT, weit * 100.0));
    c.check(zahl == panzer::GURT && (rate - panzer::MG_TEMPO).abs() < 0.4 && weit < 0.45 && gurt == 1, || format!("gewehre: {zahl} Schuss, {rate:.2} je Sekunde, {weit:.2} m, {gurt} Gurte"));
    lauf(&mut s, (panzer::GURTZEIT / DT) as u32 + 2, &Eingabe::default());
    c.check(p(&s).mg[0].gurt == panzer::GURT && p(&s).mg[0].vorrat == panzer::MG_VORRAT - panzer::GURT, || format!("gewehre: nach dem Laden {:?}", p(&s).mg[0]));
    // ---- the driver's: where he looks, as far as the ball goes
    for (seite, hoch, drin) in [(10.0, 5.0, true), (-12.0, -2.0, true), (33.0, 0.0, false), (0.0, 14.0, true)] {
        let mut s = besetzt()?;
        welt::kiste(&mut s.sim, Vec3::new(X - 200.0, 0.0, -102.0), Vec3::new(X + 200.0, 60.0, -100.0));
        auf_platz(&mut s, 0);
        s.tick(&Eingabe { blick_x: -seite * GRAD, blick_y: -hoch * GRAD, ..Eingabe::default() });
        lauf(&mut s, 90, &Eingabe::default());
        let v = s.ansicht();
        let Some((_, h)) = s.sim.world().ray_cast(v.eye, v.forward, 500.0, &physics::Filter::mask(welt::EBENE_WELT)) else { return Err(String::from("gewehre: keine Mauer vor dem Fahrer")) };
        let (q, im) = p(&s).bug_ziel(&s.sim);
        let d = (q - h.point).length();
        c.check(im == drin && (d < 0.1) == drin, || format!("gewehre: Blick {seite} {hoch}: das Bug-MG zeigt {d:.2} m daneben, im Bereich: {im}"));
        c.check(p(&s).bug[0].abs() <= panzer::BUG_SEITE + 1e-9, || format!("gewehre: die Kugel steht auf {:.1} Grad", p(&s).bug[0] / GRAD));
        lauf(&mut s, 30, &Eingabe { mg: true, ..Eingabe::default() });
        c.check(p(&s).kugeln.iter().flatten().all(|k| k.bug) && p(&s).mg[1].gurt < panzer::GURT, || String::from("gewehre: das Bug-MG schweigt"));
    }
    Ok(())
}

fn einsteigen(c: &mut Ctx) -> Result<(), String> {
    let mut s = besetzt()?;
    c.check(s.modus == Modus::ImPanzer && p(&s).luke > 0.9, || format!("einsteigen: {:?}, die Luke {:.1}", s.modus, p(&s).luke));
    // a save from inside
    let b = game2_core::speicher::speichern(&s);
    let mut t = ebene()?;
    t.panzer_aufstellen(Vec3::new(X, 0.0, 0.0), 0.0);
    game2_core::speicher::laden(&mut t, &b).map_err(|e| format!("{e:?}"))?;
    let d = t.figur.position - lage(&t).pos;
    c.check(t.modus == Modus::ZuFuss && physics::math::sqrt(d.x * d.x + d.z * d.z) > 2.0, || format!("einsteigen: nach dem Laden {:?} bei {d:?}", t.modus));
    s.tick(&Eingabe { benutzen: true, ..Eingabe::default() });
    let d = s.figur.position - lage(&s).pos;
    c.check(s.modus == Modus::ZuFuss && physics::math::sqrt(d.x * d.x + d.z * d.z) > 2.0 && s.figur.position.y.abs() < 0.1, || format!("einsteigen: nach dem Aussteigen {:?} bei {d:?}", s.modus));
    lauf(&mut s, 120, &Eingabe::default());
    c.check(p(&s).luke == 0.0, || String::from("einsteigen: die Luke bleibt offen"));
    Ok(())
}

fn platz(c: &mut Ctx) -> Result<(), String> {
    let s = crate::t_verkehr::platte()?;
    let Some(l) = s.leben.as_ref() else { return Err(String::from("platz: kein Leben")) };
    let o = crate::app::PANZER_ORT;
    let spuren = l.verkehr.netz.spuren.iter().map(|x| x.weg.naechster([o.x, o.z]).abstand.abs()).fold(f64::MAX, f64::min);
    let bahn = l.bahn.linie.weg.naechster([o.x, o.z]).abstand.abs();
    c.note(&format!("der Platz am Markt: {spuren:.1} m von der nächsten Spur, {bahn:.1} m von den Gleisen"));
    c.check(spuren > 6.0 && bahn > 6.0, || format!("platz: {spuren:.1} m, {bahn:.1} m"));
    Ok(())
}

// ---- the pictures

/// the Tiger in the town: `game2 --panzer-bilder DIR`
pub fn bilder(dir: &str) -> i32 {
    match bilder_lauf(dir.trim_end_matches(['/', '\\'])) {
        Ok(0) => 0,
        Ok(n) => {
            out(&format!("game2 --panzer-bilder: {n} Fehler\n"));
            1
        }
        Err(e) => {
            out(&format!("game2 --panzer-bilder: {e}\n"));
            1
        }
    }
}

fn bilder_lauf(dir: &str) -> Result<u32, String> {
    use crate::bilder::{ansicht, aufloesung, speichern, Studio};
    use crate::szene::Tageszeit;
    let (w, h) = aufloesung();
    let mut st = Studio::neu(w, h)?;
    let nur: Option<Vec<String>> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect());
    let will = |n: &str| nur.as_ref().is_none_or(|l| l.iter().any(|x| n.starts_with(x.as_str())));
    let (ort, gier) = (crate::app::PANZER_ORT, crate::app::PANZER_GIER);
    st.s.panzer_aufstellen(ort, gier);
    let mut fehler = 0;
    // `n` ticks with an input, each drawn (the particles live in the scene)
    let lauf = |st: &mut Studio, n: u32, e: &Eingabe, zeit: Tageszeit| -> Result<(), String> {
        for _ in 0..n {
            st.s.tick(e);
            st.bild(zeit);
            st.zeichnen()?;
        }
        Ok(())
    };
    // a picture from a camera in the hull's frame (None: the game's own), after a few frames that let the picture settle
    let mut foto = |st: &mut Studio, name: &str, kam: Option<([f64; 3], [f64; 3], f64)>, zeit: Tageszeit, setzt: u32| -> Result<(), String> {
        if !will(name) {
            return Ok(());
        }
        st.bild(zeit);
        let alt = st.sz.bild.fov;
        // (seen from outside the barrel is there)
        st.sz.bild.im_panzer = kam.is_none();
        if let Some((e, z, fov)) = kam {
            let l = lage(&st.s);
            let l = Iso::new(l.pos, Quat::from_axis_angle(Vec3::Y, self::gier(&st.s) + core::f64::consts::PI));
            st.sz.bild.ansicht = ansicht(l.transform_point(Vec3::new(e[0], e[1], e[2])), l.transform_point(Vec3::new(z[0], z[1], z[2])));
            st.sz.bild.fov = fov * GRAD;
        }
        let img = st.bild_lesen(setzt)?;
        if !speichern(dir, name, &img, w, h) {
            fehler += 1;
        }
        st.sz.bild.fov = alt;
        Ok(())
    };
    let still = Eingabe::default();
    let m = Tageszeit::Morgen;
    lauf(&mut st, 90, &still, m)?;
    // ---- parked, the player on foot at the start
    foto(&mut st, "start", None, m, 12)?;
    for (n, e, z, f) in [
        ("steht_vorn", [4.6, 1.9, 7.4], [0.1, 1.45, 0.8], 42.0),
        ("steht_seite", [10.5, 2.0, 1.0], [0.0, 1.35, 0.7], 44.0),
        ("steht_hinten", [-5.2, 2.7, -7.0], [0.0, 1.35, -0.6], 42.0),
        ("steht_laufwerk", [4.2, 1.0, 2.9], [1.4, 0.62, 0.9], 46.0),
        ("steht_turm", [3.4, 3.4, 2.4], [0.2, 2.3, 0.2], 50.0),
    ] {
        foto(&mut st, n, Some((e, z, f)), m, 12)?;
    }
    foto(&mut st, "steht_abend", Some(([4.6, 1.9, 7.4], [0.1, 1.45, 0.8], 42.0)), Tageszeit::Abend, 14)?;
    // ---- in it
    st.s.benutzen("panzer");
    lauf(&mut st, 100, &still, m)?;
    foto(&mut st, "im_panzer", None, m, 10)?;
    foto(&mut st, "kommandant", Some(([2.6, 3.9, 3.2], [0.35, 2.9, -0.1], 40.0)), m, 10)?;
    // ---- what it costs: frames with and without it by turns (ms: the scene's prepare on the CPU, the rest with the wait for the GPU)
    let mut zeiten: [Vec<(u64, u64)>; 2] = [Vec::new(), Vec::new()];
    for k in 0..400usize {
        st.s.tick(&still);
        st.bild(m);
        let ohne = k / 20 % 2 == 1;
        if ohne {
            st.sz.bild.leben.panzer = None;
        }
        let (_, a, b) = st.off.frame_zeiten(&st.dev, &mut st.sz, false).map_err(|e| format!("{e}"))?;
        if k % 20 >= 5 {
            zeiten[usize::from(ohne)].push((a, b));
        }
    }
    let mitte = |v: &[(u64, u64)], f: fn(&(u64, u64)) -> u64| {
        let mut x: Vec<u64> = v.iter().map(f).collect();
        x.sort_unstable();
        x[x.len() / 2] as f64 / 1000.0
    };
    out(&format!("  Kosten (Median): Vorbereiten {:.2} ms mit, {:.2} ohne; Bild {:.2} ms mit, {:.2} ohne\n", mitte(&zeiten[0], |t| t.0), mitte(&zeiten[1], |t| t.0), mitte(&zeiten[0], |t| t.1), mitte(&zeiten[1], |t| t.1)));
    // ---- under way over the market: the track link by link, the dust
    let fahr = Eingabe { vor: 1.0, seite: -0.18, ..Eingabe::default() };
    lauf(&mut st, 110, &fahr, m)?;
    foto(&mut st, "faehrt_spiel", None, m, 0)?;
    foto(&mut st, "faehrt_seite", Some(([-8.5, 1.7, 2.0], [0.0, 1.2, 0.2], 46.0)), m, 0)?;
    foto(&mut st, "faehrt_hinten", Some(([4.4, 2.4, -8.6], [0.0, 1.2, -1.0], 46.0)), m, 0)?;
    for k in 0..6 {
        lauf(&mut st, 1, &fahr, m)?;
        foto(&mut st, &format!("kette_{k}"), Some(([3.9, 0.85, 3.7], [1.4, 0.62, 2.0], 40.0)), m, 0)?;
    }
    // ---- the turret to the side by the gunner, the gun up
    lauf(&mut st, 60, &Eingabe { bremse: true, ..Eingabe::default() }, m)?;
    auf_platz(&mut st.s, 1);
    for k in 0..510 {
        st.s.tick(&Eingabe { seite: -1.0, vor: if k < 66 { 1.0 } else { 0.0 }, ..Eingabe::default() });
    }
    lauf(&mut st, 20, &still, m)?;
    foto(&mut st, "turm_seite", Some(([6.2, 2.4, 8.2], [0.6, 1.6, 0.4], 46.0)), m, 8)?;
    // ---- through the sight at its three magnifications (the frame is the window's: tests/tiger.uis), out of the visor
    for n in 0..3 {
        if n > 0 {
            lauf(&mut st, 1, &Eingabe { zoom: 1.0, ..Eingabe::default() }, m)?;
        }
        for _ in 0..80 {
            st.sz.streamen(st.s.fernblick());
            lauf(&mut st, 1, &still, m)?;
        }
        foto(&mut st, &format!("optik_{n}"), None, m, 8)?;
    }
    // what the gunner sees after a shot
    lauf(&mut st, 1, &Eingabe { feuer: true, ..Eingabe::default() }, m)?;
    let mut t = 0;
    for (k, bis) in [10u32, 25, 45, 75].into_iter().enumerate() {
        lauf(&mut st, bis - t, &still, m)?;
        t = bis;
        foto(&mut st, &format!("optik_nach_{k}"), None, m, 0)?;
    }
    lauf(&mut st, 260, &still, m)?;
    lauf(&mut st, 1, &Eingabe { zoom: -1.0, ..Eingabe::default() }, m)?;
    lauf(&mut st, 1, &Eingabe { zoom: -1.0, ..Eingabe::default() }, m)?;
    for _ in 0..40 {
        st.sz.streamen(st.s.fernblick());
        lauf(&mut st, 1, &still, m)?;
    }
    auf_platz(&mut st.s, 0);
    st.s.tick(&Eingabe { blick_x: 0.12, blick_y: -0.02, ..Eingabe::default() });
    lauf(&mut st, 40, &still, m)?;
    foto(&mut st, "fahrer", None, m, 8)?;
    lauf(&mut st, 24, &Eingabe { mg: true, ..Eingabe::default() }, m)?;
    foto(&mut st, "fahrer_mg", None, m, 0)?;
    foto(&mut st, "bug_mg", Some(([-3.2, 1.9, 5.6], [-0.5, 1.5, 2.2], 42.0)), m, 0)?;
    auf_platz(&mut st.s, 1);
    lauf(&mut st, 30, &still, m)?;
    lauf(&mut st, 30, &Eingabe { mg: true, ..Eingabe::default() }, m)?;
    foto(&mut st, "turm_mg", None, m, 0)?;
    lauf(&mut st, 60, &still, m)?;
    // ---- a shot: the flash, the smoke a moment later
    st.s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
    let traf = p(&st.s).schuss.and_then(|x| x.treffer);
    out(&format!("  der Schuss: {:?}\n", p(&st.s).schuss));
    // (the eye where it stays through all of them, half way along the barrel and aside)
    let (mu, ri) = p(&st.s).bohrung(&st.s.sim);
    let quer = ri.cross(Vec3::Y).normalize_or_zero();
    let auge = mu - ri * 6.0 + quer * 9.0 + Vec3::new(0.0, 0.8, 0.0);
    let l = lage(&st.s);
    let l = Iso::new(l.pos, Quat::from_axis_angle(Vec3::Y, self::gier(&st.s) + core::f64::consts::PI));
    let im = |q: Vec3| l.inverse_transform_point(q).to_array();
    let seite = Some((im(auge), im(mu - ri * 1.0), 52.0));
    let mut t = 1;
    for (k, bis) in [1u32, 3, 7, 16, 40, 90].into_iter().enumerate() {
        if bis > t {
            lauf(&mut st, bis - t, &still, m)?;
            t = bis;
        }
        // (one frame: the picture of this moment; the sprocket of frames that settle would age nothing, the clock is the game's)
        foto(&mut st, &format!("schuss_{k}"), seite, m, 1)?;
        foto(&mut st, &format!("schuss_spiel_{k}"), None, m, 1)?;
    }
    if let Some((q, n)) = traf {
        st.s.tick(&still);
        lauf(&mut st, 200, &still, m)?;
        st.s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
        lauf(&mut st, 6, &still, m)?;
        let a = q + n * 11.0 + Vec3::new(0.0, 1.5, 0.0) + n.cross(Vec3::Y) * 5.0;
        foto(&mut st, "einschlag", Some((im(a), im(q), 46.0)), m, 1)?;
    }
    Ok(fehler)
}

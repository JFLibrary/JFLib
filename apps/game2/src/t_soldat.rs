// t_soldat -- (military wave 2) game2 --test soldat: the soldier on the training area, without a window
//
//   tasten      Shift runs in the town and on the training area, Ctrl crouches there and does nothing in the town; the key that says Z lies
//               down on a German, a US and a French keyboard (app.rs lauf_tasten, liege_taste; the window's keys
//               with Ctrl and Shift held, and Ctrl+Q: tests/munster/tasten.uis)
//   stadt       in the town crouching and Z do nothing: the same bits with them as without, standing, the head where it was
//   hoehen      each stance's collision and head (the camera's pivot): standing, crouched, lying, and back
//   wechsel     lying down and getting up take their time and nothing walks meanwhile; crouching is held: let go, it stands up
//   dach        no getting up under something low: under 0.9 m it stays lying, under 1.5 m it crouches but does not stand, let go
//               of Ctrl there it stays down; a hint says so
//   tempo       the speeds: walking, running with Shift, crouched (no running), crawling forward and to the side
//   springen    a jump only standing; Space while lying gets up
//   hang        lying on a slope the body lies along it (pitch from the ground under head and boots)
//   wand        crawling headfirst into a wall stops before the head is in it; lying down facing a wall does not happen
//   einsteigen  from lying into a vehicle with E (the gaze from the low head) and with Bild ab: seated, standing again afterwards
//   posen       the files of the poses (haltungen.jfs, waffenhaltung.jfs): every clip and every weapon in every stance held and aimed;
//               on the soldier's skeleton the left palm on each weapon's HAND_L (the right hand holds it by its grip: waffe_iso), lying
//               with the MG5 and the Stinger too; aiming the right eye on the sight's line, behind its eye point and not far; lying and
//               kneeling the lowest contact on the ground and the pelvis over the place; the poses were searched for the weapons as they
//               are (their points and shape: a changed weapon needs tools/soldat_posen.py again)
//   pad         (the pad, app.rs pad_stand) the right stick kneels and stands up, lying it gets up onto the knee; the cross down lies
//               down and gets up

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;

use game2_core::haltung::{Haltung, KOEPFE, KRIECHEN, KRIECHEN_SEITE, LIEGE_HOCH};
use game2_core::kamera::HOEHE;
use game2_core::munster::Gelaende;
use game2_core::spiel::{Eingabe, Modus, Spiel, KOPF};
use physics::{CharacterState, Vec3};

use crate::t_panzer::lauf;
use crate::Ctx;

pub fn run(c: &mut Ctx) {
    tasten(c);
    stadt(c);
    posen(c);
    let g = crate::app::munster_gelaende();
    let mut alle = || -> Result<(), String> {
        hoehen(c, &g)?;
        wechsel(c, &g)?;
        dach(c, &g)?;
        tempo(c, &g)?;
        springen(c, &g)?;
        hang(c, &g)?;
        wand(c, &g)?;
        einsteigen(c, &g)?;
        pad(c, &g)
    };
    if let Err(e) = alle() {
        c.check(false, || e);
    }
}

/// Shift and Ctrl held, in the town and on the training area -> (run, crouch)
fn tasten(c: &mut Ctx) {
    for (heide, umschalt, strg, soll) in [
        (false, false, false, (false, false)),
        (false, true, false, (true, false)),
        (false, false, true, (false, false)),
        (false, true, true, (true, false)),
        (true, false, false, (false, false)),
        (true, true, false, (true, false)),
        (true, false, true, (false, true)),
        (true, true, true, (true, true)),
    ] {
        let ist = crate::app::lauf_tasten(heide, umschalt, strg);
        c.check(ist == soll, || format!("Platz {heide}, Umschalt {umschalt}, Strg {strg}: laufen, ducken {ist:?} statt {soll:?}"));
    }
    // (the key's place, its character: with Ctrl held the same, with Shift or Caps Lock the capital)
    for (was, code, ch, soll) in [
        ("US Z", plat::KC_Z, 'z', true),
        ("US Umschalt+Z", plat::KC_Z, 'Z', true),
        ("US Y", plat::KC_Y, 'y', false),
        ("deutsch Z", plat::KC_Y, 'z', true),
        ("deutsch Umschalt+Z", plat::KC_Y, 'Z', true),
        ("deutsch Y", plat::KC_Z, 'y', false),
        ("deutsch Umschalt+Y", plat::KC_Z, 'Y', false),
        ("französisch W", plat::KC_Z, 'w', true),
        ("französisch Z (vorwärts)", plat::KC_W, 'z', false),
        ("russisch", plat::KC_Z, 'я', true),
        ("ohne Zeichen, der Ort Z", plat::KC_Z, '\0', true),
        ("ohne Zeichen, der Ort Y", plat::KC_Y, '\0', false),
    ] {
        c.check(crate::app::liege_taste(code, ch as u32) == soll, || format!("{was}: legt sich hin statt {soll}"));
    }
}

/// nothing pressed
fn nichts() -> Eingabe {
    Eingabe::default()
}

/// an open, flat place of the training area: the heath north of the barracks, away from vehicles and trees
const FREI: [f64; 2] = [-60.0, 700.0];

/// the figure stands at a place, facing `gier`, the camera behind it; a second to settle
fn hin(s: &mut Spiel, g: &Gelaende, x: f64, z: f64, gier: f64) {
    s.figur = CharacterState::new(Vec3::new(x, g.hoehe(x, z) + 0.05, z));
    s.haltung_zuruecksetzen();
    s.gier = gier;
    s.kamera.yaw = gier;
    s.kamera_setzen();
    lauf(s, 60, &nichts());
}

fn neu(g: &Arc<Gelaende>) -> Result<Spiel, String> {
    let mut s = crate::t_munster::spiel(g)?;
    hin(&mut s, g, FREI[0], FREI[1], 0.0);
    Ok(s)
}

fn stadt(c: &mut Ctx) {
    let (Ok(mut a), Ok(mut b)) = (crate::t_spiel::nachbau_spiel(), crate::t_spiel::nachbau_spiel()) else {
        c.check(false, || String::from("kein Nachbau"));
        return;
    };
    for k in 0..240 {
        let e = Eingabe { vor: if k < 120 { 1.0 } else { 0.0 }, seite: if k > 60 { 0.5 } else { 0.0 }, ..nichts() };
        a.tick(&e);
        b.tick(&Eingabe { ducken: true, hinlegen: k % 50 == 0, ..e });
    }
    let gleich = a.figur.position == b.figur.position && a.figur.velocity == b.figur.velocity && a.gier == b.gier && a.kamera.target == b.kamera.target;
    c.check(gleich && !b.figur.crouched && b.haltung() == Haltung::Stehen && b.kopf() == KOPF, || format!("in der Stadt änderten Ducken und Z etwas: {:?} statt {:?}, {:?}", b.figur.position, a.figur.position, b.haltung()));
}

/// the pivot over the feet (the camera's height less its own spring)
fn dreh_hoehe(s: &Spiel) -> f64 {
    s.kamera.target.y - s.kamera_hoehe
}

fn hoehen(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = neu(g)?;
    let stand = |s: &Spiel| (s.haltung(), s.kapsel(), dreh_hoehe(s));
    let (h, k, d) = stand(&s);
    c.check(h == Haltung::Stehen && k == 1.8 && (d - KOPF - HOEHE).abs() < 1e-9, || format!("stehend: {h:?}, Kapsel {k}, Drehpunkt {d:.3}"));
    lauf(&mut s, 40, &Eingabe { ducken: true, ..nichts() });
    let (h, k, d) = stand(&s);
    c.check(h == Haltung::Hocken && s.figur.crouched && k == 1.35 && (d - KOEPFE[1] - HOEHE).abs() < 1e-6, || format!("gehockt: {h:?}, Kapsel {k}, Drehpunkt {d:.3}"));
    lauf(&mut s, 40, &nichts());
    let (h, _, d) = stand(&s);
    c.check(h == Haltung::Stehen && !s.figur.crouched && (d - KOPF - HOEHE).abs() < 1e-6, || format!("losgelassen: {h:?}, Drehpunkt {d:.3}"));
    s.tick(&Eingabe { hinlegen: true, ..nichts() });
    lauf(&mut s, 80, &nichts());
    let (h, _, d) = stand(&s);
    c.check(h == Haltung::Liegen && s.kapsel() == LIEGE_HOCH && (d - KOEPFE[2] - HOEHE).abs() < 1e-6, || format!("liegend: {h:?}, Kapsel {}, Drehpunkt {d:.3}", s.kapsel()));
    // (the camera's eye stays above the ground and behind the figure)
    let v = s.ansicht();
    c.check(v.eye.y > s.figur.position.y + 0.3, || format!("liegend steht das Auge {:.2} m über dem Boden", v.eye.y - s.figur.position.y));
    s.tick(&Eingabe { hinlegen: true, ..nichts() });
    lauf(&mut s, 90, &nichts());
    let (h, k, d) = stand(&s);
    c.check(h == Haltung::Stehen && k == 1.8 && (d - KOPF - HOEHE).abs() < 1e-6, || format!("aufgestanden: {h:?}, Kapsel {k}, Drehpunkt {d:.3}"));
    c.note(&format!("Kopf stehend {KOPF}, gehockt {}, liegend {} m", KOEPFE[1], KOEPFE[2]));
    Ok(())
}

fn wechsel(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = neu(g)?;
    let p0 = s.figur.position;
    s.tick(&Eingabe { hinlegen: true, vor: 1.0, ..nichts() });
    let mut takte = 0;
    while s.haltung.wechsel < 1.0 && takte < 300 {
        s.tick(&Eingabe { vor: 1.0, ..nichts() });
        takte += 1;
    }
    let weg = (s.figur.position - p0).length();
    c.check((50..80).contains(&takte) && weg < 0.01, || format!("Hinlegen: {takte} Takte, dabei {weg:.3} m gegangen"));
    lauf(&mut s, 60, &Eingabe { vor: 1.0, ..nichts() });
    c.check((s.figur.position - p0).length() > 0.2, || String::from("liegend kriecht er nicht"));
    let p1 = s.figur.position;
    s.tick(&Eingabe { hinlegen: true, ..nichts() });
    takte = 0;
    while s.haltung.wechsel < 1.0 && takte < 300 {
        s.tick(&Eingabe { vor: 1.0, ..nichts() });
        takte += 1;
    }
    let weg = (s.figur.position - p1).length();
    c.check((60..85).contains(&takte) && weg < 0.01 && s.haltung() == Haltung::Stehen, || format!("Aufstehen: {takte} Takte, dabei {weg:.3} m gegangen, {:?}", s.haltung()));
    c.note(&format!("hinlegen {:.2} s, aufstehen {:.2} s", game2_core::haltung::WECHSEL[0][2], game2_core::haltung::WECHSEL[2][0]));
    Ok(())
}

fn dach(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    for (hoch, hocken_geht) in [(0.9, false), (1.5, true)] {
        let mut s = neu(g)?;
        s.tick(&Eingabe { hinlegen: true, ..nichts() });
        lauf(&mut s, 90, &nichts());
        let f = s.figur.position;
        game2_core::welt::kiste(&mut s.sim, Vec3::new(f.x - 1.5, f.y + hoch, f.z - 1.5), Vec3::new(f.x + 1.5, f.y + hoch + 0.3, f.z + 1.5));
        s.meldung = None;
        s.tick(&Eingabe { hinlegen: true, ..nichts() });
        lauf(&mut s, 90, &nichts());
        let hinweis = s.meldung.as_ref().is_some_and(|m| m.text == "Hier ist kein Platz zum Aufstehen.");
        c.check(s.haltung() == Haltung::Liegen && hinweis, || format!("unter {hoch} m: {:?}, Hinweis {hinweis}", s.haltung()));
        s.tick(&Eingabe { hinlegen: true, ducken: true, ..nichts() });
        lauf(&mut s, 90, &Eingabe { ducken: true, ..nichts() });
        let soll = if hocken_geht { Haltung::Hocken } else { Haltung::Liegen };
        c.check(s.haltung() == soll, || format!("unter {hoch} m mit Strg: {:?} statt {soll:?}", s.haltung()));
        if hocken_geht {
            s.meldung = None;
            lauf(&mut s, 60, &nichts());
            let hinweis = s.meldung.as_ref().is_some_and(|m| m.text == "Hier ist kein Platz zum Aufstehen.");
            c.check(s.haltung() == Haltung::Hocken && s.figur.crouched && hinweis, || format!("unter {hoch} m Strg losgelassen: {:?}", s.haltung()));
            // (out from under it, it stands up)
            lauf(&mut s, 240, &Eingabe { vor: 1.0, ..nichts() });
            c.check(s.haltung() == Haltung::Stehen, || format!("unter dem Dach heraus: {:?}", s.haltung()));
        }
    }
    Ok(())
}

/// the horizontal speed after two seconds of an input
fn tempo_bei(s: &mut Spiel, e: &Eingabe) -> f64 {
    lauf(s, 120, e);
    s.tempo()
}

fn tempo(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = neu(g)?;
    let gehen = tempo_bei(&mut s, &Eingabe { vor: 1.0, ..nichts() });
    let rennen = tempo_bei(&mut s, &Eingabe { vor: 1.0, laufen: true, ..nichts() });
    let hocken = tempo_bei(&mut s, &Eingabe { vor: 1.0, ducken: true, ..nichts() });
    let beides = tempo_bei(&mut s, &Eingabe { vor: 1.0, ducken: true, laufen: true, ..nichts() });
    lauf(&mut s, 30, &nichts());
    s.tick(&Eingabe { hinlegen: true, ..nichts() });
    lauf(&mut s, 80, &nichts());
    let kriechen = tempo_bei(&mut s, &Eingabe { vor: 1.0, laufen: true, ..nichts() });
    let seite = tempo_bei(&mut s, &Eingabe { seite: 1.0, ..nichts() });
    let nah = |a: f64, b: f64| (a - b).abs() < 0.03 * b;
    c.check(nah(gehen, 1.5) && nah(rennen, 4.5) && nah(hocken, 1.0) && nah(beides, 1.0), || format!("gehen {gehen:.2}, rennen {rennen:.2}, gehockt {hocken:.2}, gehockt mit Umschalt {beides:.2} m/s"));
    c.check(nah(kriechen, KRIECHEN) && nah(seite, KRIECHEN_SEITE), || format!("kriechen {kriechen:.2}, zur Seite {seite:.2} m/s"));
    c.note(&format!("gehen {gehen:.2}, rennen {rennen:.2}, gehockt {hocken:.2}, kriechen {kriechen:.2}, zur Seite {seite:.2} m/s"));
    Ok(())
}

fn springen(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = neu(g)?;
    let y = s.figur.position.y;
    let mut hoch = 0.0f64;
    s.tick(&Eingabe { springen: true, ducken: true, ..nichts() });
    for _ in 0..40 {
        s.tick(&Eingabe { ducken: true, ..nichts() });
        hoch = hoch.max(s.figur.position.y - y);
    }
    c.check(hoch < 0.01, || format!("gehockt sprang er {hoch:.2} m"));
    lauf(&mut s, 30, &nichts());
    s.tick(&Eingabe { springen: true, ..nichts() });
    hoch = 0.0;
    for _ in 0..40 {
        s.tick(&nichts());
        hoch = hoch.max(s.figur.position.y - y);
    }
    c.check(hoch > 0.4, || format!("stehend sprang er nur {hoch:.2} m"));
    lauf(&mut s, 30, &nichts());
    s.tick(&Eingabe { hinlegen: true, ..nichts() });
    lauf(&mut s, 80, &nichts());
    s.tick(&Eingabe { springen: true, ..nichts() });
    hoch = 0.0;
    for _ in 0..90 {
        s.tick(&nichts());
        hoch = hoch.max(s.figur.position.y - y);
    }
    c.check(s.haltung() == Haltung::Stehen && hoch < 0.01, || format!("Leertaste liegend: {:?}, {hoch:.2} m hoch", s.haltung()));
    Ok(())
}

/// a place of the heath where the ground rises by about `steigung` towards -z over 2 m, nothing growing or standing within 3 m
fn hang_finden(g: &Gelaende, steigung: f64) -> Option<(f64, f64)> {
    let mut best: Option<(f64, f64, f64)> = None;
    for i in 0..120 {
        for k in 0..120 {
            let (x, z) = (-1100.0 + 18.5 * i as f64, -1100.0 + 18.5 * k as f64);
            let vorn = g.hoehe(x, z - 1.0);
            let hinten = g.hoehe(x, z + 1.0);
            let quer = (g.hoehe(x + 0.5, z) - g.hoehe(x - 0.5, z)).abs();
            let d = ((vorn - hinten) / 2.0 - steigung).abs() + quer;
            let frei = !g.baeume.iter().any(|b| (b.ort.x - x).abs() < 3.0 && (b.ort.z - z).abs() < 3.0) && !g.bauten.iter().any(|b| (b.ort.x - x).abs() < 40.0 && (b.ort.z - z).abs() < 40.0) && !g.beton_da(x, z);
            if frei && best.is_none_or(|b| d < b.2) {
                best = Some((x, z, d));
            }
        }
    }
    best.filter(|b| b.2 < 0.05).map(|b| (b.0, b.1))
}

fn hang(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let Some((x, z)) = hang_finden(g, 0.2) else {
        c.check(false, || String::from("kein Hang mit 20 % gefunden"));
        return Ok(());
    };
    let mut s = crate::t_munster::spiel(g)?;
    // (facing -z: up the slope)
    hin(&mut s, g, x, z, 0.0);
    s.tick(&Eingabe { hinlegen: true, ..nichts() });
    lauf(&mut s, 90, &nichts());
    let soll = physics::math::atan2(g.hoehe(x, z - 0.8) - g.hoehe(x, z + 0.9), 1.7);
    let [nick, roll] = s.haltung.neigung;
    c.check((nick - soll).abs() < 2.0f64.to_radians() && roll.abs() < 3.0f64.to_radians() && nick > 0.15, || format!("am Hang ({x:.0}, {z:.0}): {:.1}° statt {:.1}°, gerollt {:.1}°", nick.to_degrees(), soll.to_degrees(), roll.to_degrees()));
    // (turned across it, it lies on its side of the slope: rolled, not pitched)
    hin(&mut s, g, x, z, core::f64::consts::FRAC_PI_2);
    s.tick(&Eingabe { hinlegen: true, ..nichts() });
    lauf(&mut s, 90, &nichts());
    let [nick, roll] = s.haltung.neigung;
    c.check(nick.abs() < 3.0f64.to_radians() && roll.abs() > 0.15, || format!("quer am Hang: {:.1}° geneigt, {:.1}° gerollt", nick.to_degrees(), roll.to_degrees()));
    c.note(&format!("Hang bei ({x:.0}, {z:.0}): {:.1}°", soll.to_degrees()));
    Ok(())
}

fn wand(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = neu(g)?;
    s.tick(&Eingabe { hinlegen: true, ..nichts() });
    lauf(&mut s, 90, &nichts());
    let f = s.figur.position;
    // (a wall 1.6 m ahead, 0.4 m high: lower than the capsule of the hips reaches, so only the head meets it)
    let wand_z = f.z - 1.6;
    game2_core::welt::kiste(&mut s.sim, Vec3::new(f.x - 2.0, f.y - 0.5, wand_z - 0.3), Vec3::new(f.x + 2.0, f.y + 0.4, wand_z));
    lauf(&mut s, 600, &Eingabe { vor: 1.0, ..nichts() });
    let kopf = s.figur.position.z - game2_core::haltung::LEIB_VORN;
    c.check(kopf > wand_z - 0.01 && kopf < wand_z + 0.15, || format!("der Kopf kroch bis {:.2} m vor die Wand", kopf - wand_z));
    // (up again, one step to the wall and right before it: no room to lie down)
    s.tick(&Eingabe { hinlegen: true, ..nichts() });
    lauf(&mut s, 120, &nichts());
    lauf(&mut s, 120, &Eingabe { vor: 1.0, ..nichts() });
    s.meldung = None;
    s.tick(&Eingabe { hinlegen: true, ..nichts() });
    lauf(&mut s, 30, &nichts());
    let hinweis = s.meldung.as_ref().is_some_and(|m| m.text == "Hier ist kein Platz zum Hinlegen.");
    c.check(s.haltung() == Haltung::Stehen && hinweis, || format!("vor der Wand: {:?}, Hinweis {hinweis}", s.haltung()));
    Ok(())
}

fn einsteigen(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = crate::t_munster::spiel(g)?;
    let Some((l, halb)) = s.gefecht.as_ref().and_then(|g| g.panzer.iter().find(|p| p.flug.is_none() && p.zug.is_none())).map(|p| (p.lage(&s.sim), p.bau.halb)) else {
        return Err(String::from("kein Fahrzeug"));
    };
    // (beside it, lying, looking at its side)
    let seite = l.rot.rotate(Vec3::X);
    let ort = l.pos + seite * (halb.x + 1.4);
    let gier = physics::math::atan2(seite.x, seite.z);
    hin(&mut s, g, ort.x, ort.z, gier);
    s.tick(&Eingabe { hinlegen: true, ..nichts() });
    lauf(&mut s, 90, &nichts());
    let liegt = s.haltung() == Haltung::Liegen;
    let (y, p) = s.blick_auf(l.pos + Vec3::new(0.0, 0.8, 0.0));
    (s.kamera.yaw, s.kamera.pitch) = (y, p);
    lauf(&mut s, 2, &nichts());
    s.tick(&Eingabe { benutzen: true, ..nichts() });
    c.check(liegt && s.modus == Modus::ImPanzer && s.haltung() == Haltung::Stehen && !s.figur.crouched, || format!("liegend mit E: {:?}, {:?}, Hinweis {:?}", s.modus, s.haltung(), s.hinweis.as_ref().map(|h| h.text.clone())));
    // (out again it stands; down again and Bild ab)
    lauf(&mut s, 30, &nichts());
    s.tick(&Eingabe { benutzen: true, ..nichts() });
    lauf(&mut s, 30, &nichts());
    let draussen = s.modus == Modus::ZuFuss && s.haltung() == Haltung::Stehen;
    s.tick(&Eingabe { hinlegen: true, ..nichts() });
    lauf(&mut s, 90, &nichts());
    s.tick(&Eingabe { wechsel: 1, ..nichts() });
    c.check(draussen && s.modus == Modus::ImPanzer && s.haltung() == Haltung::Stehen, || format!("ausgestiegen {draussen}, dann liegend mit Bild ab: {:?}, {:?}", s.modus, s.haltung()));
    Ok(())
}

/// the soldier's skeleton without the fingers (tools/soldat_posen.py: the man of content/leute/mensch.jfs)
pub(crate) fn skelett() -> anim::Skeleton {
    use anim::{Bone, Skeleton, Transform};
    let sch = Vec3::new(0.212, 1.405, -0.01);
    let ell = sch + Vec3::new(0.363 - 0.215, 1.168 - 1.405, -0.03 + 0.01);
    let hgl = sch + Vec3::new(0.483 - 0.215, 0.958 - 1.405, 0.01);
    let mut kn: alloc::vec::Vec<(String, Option<&str>, Vec3)> = alloc::vec![
        (String::from("root"), None, Vec3::ZERO),
        (String::from("pelvis"), Some("root"), Vec3::new(0.0, 0.95, 0.0)),
        (String::from("spine_01"), Some("pelvis"), Vec3::new(0.0, 1.06, 0.0)),
        (String::from("spine_02"), Some("spine_01"), Vec3::new(0.0, 1.19, 0.0)),
        (String::from("spine_03"), Some("spine_02"), Vec3::new(0.0, 1.31, 0.005)),
        (String::from("neck"), Some("spine_03"), Vec3::new(0.0, 1.45, 0.0)),
        (String::from("head"), Some("neck"), Vec3::new(0.0, 1.555, 0.005)),
    ];
    for (s, n) in [(1.0, "_l"), (-1.0, "_r")] {
        let m = |p: Vec3| Vec3::new(s * p.x, p.y, p.z);
        let k = |a: &str| alloc::format!("{a}{n}");
        kn.push((k("clavicle"), Some("spine_03"), m(Vec3::new(0.02, 1.43, 0.03))));
        kn.push((k("upperarm"), None, m(sch)));
        kn.push((k("forearm"), None, m(ell)));
        kn.push((k("hand"), None, m(hgl)));
        kn.push((k("thigh"), Some("pelvis"), m(Vec3::new(0.092, 0.94, 0.0))));
        kn.push((k("calf"), None, m(Vec3::new(0.1, 0.52, 0.015))));
        kn.push((k("foot"), None, m(Vec3::new(0.105, 0.085, -0.025))));
        kn.push((k("toe"), None, m(Vec3::new(0.105, 0.03, 0.12))));
    }
    // (each bone's parent: as named, else the one before it in the chain)
    let mut bones = alloc::vec::Vec::new();
    let mut kopf: alloc::vec::Vec<Vec3> = alloc::vec::Vec::new();
    for i in 0..kn.len() {
        let el = match kn[i].1 {
            Some(e) => kn.iter().position(|k| k.0 == e),
            None if i > 0 => Some(i - 1),
            None => None,
        };
        let rel = kn[i].2 - el.map_or(Vec3::ZERO, |e| kopf[e]);
        kopf.push(kn[i].2);
        bones.push(Bone::new(&kn[i].0, el, Transform::at(rel)));
    }
    Skeleton::new(bones).unwrap_or_else(|_| Skeleton::new(alloc::vec::Vec::new()).unwrap_or_else(|_| unreachable!()))
}

/// the weapons' scripts, for their shape (in the order of soldat::WAFFEN)
const GESTALTEN: [&str; 58] = [
    include_str!("../content/waffen/g95.jfs"),
    include_str!("../content/waffen/g36.jfs"),
    include_str!("../content/waffen/m4a1.jfs"),
    include_str!("../content/waffen/mp7a2.jfs"),
    include_str!("../content/waffen/mg5.jfs"),
    include_str!("../content/waffen/g28.jfs"),
    include_str!("../content/waffen/hk69a1.jfs"),
    include_str!("../content/waffen/panzerfaust_3.jfs"),
    include_str!("../content/waffen/fim_92_stinger.jfs"),
    include_str!("../content/waffen/ak_12.jfs"),
    include_str!("../content/waffen/pkp_petscheneg.jfs"),
    include_str!("../content/waffen/m870.jfs"),
    include_str!("../content/waffen/m1014.jfs"),
    include_str!("../content/waffen/g95sd.jfs"),
    include_str!("../content/waffen/mp7sd.jfs"),
    include_str!("../content/waffen/p8.jfs"),
    include_str!("../content/waffen/rgw_90.jfs"),
    include_str!("../content/waffen/rpg_29.jfs"),
    include_str!("../content/waffen/9k338_igla_s.jfs"),
    include_str!("../content/waffen/hk416_f.jfs"),
    include_str!("../content/waffen/ak_74m.jfs"),
    include_str!("../content/waffen/l85a3.jfs"),
    include_str!("../content/waffen/hk416_f_sd.jfs"),
    include_str!("../content/waffen/m4a1_sd.jfs"),
    include_str!("../content/waffen/ak_12_sd.jfs"),
    include_str!("../content/waffen/l85a3_sd.jfs"),
    include_str!("../content/waffen/maljuk_sd.jfs"),
    include_str!("../content/waffen/mk_18_cqbr.jfs"),
    include_str!("../content/waffen/pp_2000.jfs"),
    include_str!("../content/waffen/aks_74u.jfs"),
    include_str!("../content/waffen/l22a2.jfs"),
    include_str!("../content/waffen/hk416_f_c.jfs"),
    include_str!("../content/waffen/m240b.jfs"),
    include_str!("../content/waffen/pkm.jfs"),
    include_str!("../content/waffen/l7a2_gpmg.jfs"),
    include_str!("../content/waffen/mag_58.jfs"),
    include_str!("../content/waffen/m110a1.jfs"),
    include_str!("../content/waffen/swdm.jfs"),
    include_str!("../content/waffen/uar_10.jfs"),
    include_str!("../content/waffen/l129a1.jfs"),
    include_str!("../content/waffen/scar_h_pr.jfs"),
    include_str!("../content/waffen/saiga_12k.jfs"),
    include_str!("../content/waffen/m17.jfs"),
    include_str!("../content/waffen/mp_443_gratsch.jfs"),
    include_str!("../content/waffen/fort_17.jfs"),
    include_str!("../content/waffen/l131a1.jfs"),
    include_str!("../content/waffen/glock_17_fr.jfs"),
    include_str!("../content/waffen/m320_glm.jfs"),
    include_str!("../content/waffen/l123a3.jfs"),
    include_str!("../content/waffen/hk269_f.jfs"),
    include_str!("../content/waffen/gp_34.jfs"),
    include_str!("../content/waffen/gp_25.jfs"),
    include_str!("../content/waffen/at4_cs.jfs"),
    include_str!("../content/waffen/fgm_148_javelin.jfs"),
    include_str!("../content/waffen/rpg_7w.jfs"),
    include_str!("../content/waffen/nlaw.jfs"),
    include_str!("../content/waffen/piorun.jfs"),
    include_str!("../content/waffen/starstreak_hvm.jfs"),
];

/// a weapon's script as a number: FNV-1a of its lines without comments; of a weapon after a model made elsewhere the line of its points that
/// names it and its checksum too (tools/soldat_posen.py: gestalt)
fn gestalt(text: &str, masse: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for z in text.lines().chain(masse.lines().filter(|z| z.starts_with("let VORLAGE"))) {
        let z = z.split("//").next().unwrap_or("").trim_end();
        if !z.is_empty() {
            for b in z.bytes().chain(core::iter::once(b'\n')) {
                h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
            }
        }
    }
    format!("{h:016x}")
}

/// the poses' file was written for the weapons as they are: their points and their shape (tools/soldat_posen.py searches the poses with
/// them; after a change of a weapon it has to run again)
fn fuer_diese_waffen(c: &mut Ctx, d: &game2_core::soldat::SoldatDaten, waffen: &[game2_core::handwaffen::Handwaffe]) {
    for ((name, f), text) in game2_core::soldat::WAFFEN.iter().zip(&d.fuer).zip(GESTALTEN) {
        let Some(w) = waffen.iter().find(|w| w.datei == *name) else { continue };
        let nah = |a: Vec3, b: Vec3| (a - b).length() < 1e-5;
        let mut alt: alloc::vec::Vec<&str> = alloc::vec::Vec::new();
        if !nah(f.hand_l, w.hand_l) {
            alt.push("HAND_L");
        }
        if !nah(f.schulter, w.schulter) {
            alt.push("SCHULTER");
        }
        if !w.visiere.first().is_some_and(|v| nah(f.auge, v.auge) && nah(f.ziel, v.ziel)) {
            alt.push("VISIERE");
        }
        if (f.neigung - w.griff_neigung).abs() > 1e-6 {
            alt.push("GRIFF_NEIGUNG");
        }
        let masse = game2_core::handwaffen::DATEIEN.iter().find(|d| d.0 == *name).map_or("", |d| d.1);
        if f.gestalt != gestalt(text, masse) {
            alt.push("Gestalt");
        }
        c.check(alt.is_empty(), || format!("{name}: waffenhaltung.jfs ist für eine andere Waffe geschrieben ({}): tools/soldat_posen.py --nur {name}", alt.join(", ")));
    }
}

fn posen(c: &mut Ctx) {
    use game2_core::soldat::{waffe_iso, Haltungen, Puffer, SoldatDaten, Soldatbild, Soldatwerk, WAFFEN};
    let d = match SoldatDaten::eingebaut() {
        Ok(d) => d,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    let sk = skelett();
    let h = match Haltungen::neu(&d, &sk) {
        Ok(h) => h,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    c.check(h.clips.len() == 6 && h.posen.len() == WAFFEN.len() + 1 + game2_core::drohnenkiste::ARTEN.len() && h.posen.iter().all(|p| p.iter().all(|x| x.len() > 8)), || alloc::format!("{} Clips, {} Waffen", h.clips.len(), h.posen.len()));
    let waffen = match game2_core::handwaffen::Handwaffe::alle() {
        Ok(w) => w,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    fuer_diese_waffen(c, &d, &waffen);
    let gang = game2_core::gang::Gang::neu(&match game2_core::gang::GangDaten::eingebaut() {
        Ok(g) => g,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    }, &sk);
    let Ok(gang) = gang else { return };
    let (Some(hand_l), Some(unter_l), Some(kopf)) = (sk.find("hand_l"), sk.find("forearm_l"), sk.find("head")) else { return };
    let mut m = alloc::vec::Vec::new();
    sk.model(&sk.rest_pose(), &mut m);
    // (the left palm in the hand's frame at rest: along the hand 5.5 cm, 2.2 cm towards the palm; tools/soldat_posen.py)
    let u = (m[hand_l].pos - m[unter_l].pos).normalize_or_zero();
    let n = Vec3::new(0.0, 0.0, 1.0).cross(u).normalize_or_zero();
    let handflaeche = u * 0.055 - n * 0.022;
    // (the right eye in the head's frame at rest: the skeleton's eye_r)
    let auge = Vec3::new(-0.034, 1.649, 0.095) - m[kopf].pos;
    let mut pose = sk.rest_pose();
    let mut puffer = Puffer::neu(&sk);
    let mut weit = 0.0f64;
    let mut neben = 0.0f64;
    let mut schlimm = String::new();
    let mut blind = String::new();
    for (k, name) in WAFFEN.iter().enumerate() {
        let Some(w) = waffen.iter().find(|w| w.datei == *name) else {
            c.check(false, || alloc::format!("{name}: keine Daten"));
            continue;
        };
        for haltung in Haltung::ALLE {
            for zielt in [false, true] {
                let stand = game2_core::haltung::Stand::in_haltung(haltung);
                let b = Soldatbild { stand, waffe: Some(k), zielt, nick: 0.0, tempo: 0.0, drehen: 0.0 };
                let werk = Soldatwerk { zielen: if zielt { 1.0 } else { 0.0 }, ..Default::default() };
                let (schub, _) = h.pose(&gang, &game2_core::gang::Gangwerk::default(), &sk, &b, &werk, &mut pose, &mut puffer, &mut m);
                let Some(iso) = waffe_iso(&physics::Iso::IDENTITY, &m, &h, k) else { continue };
                let ab = (m[hand_l].pos + m[hand_l].rot.rotate(handflaeche) - iso.transform_point(w.hand_l)).length();
                if ab > 0.015 {
                    schlimm = alloc::format!("{name} {haltung:?} {}: die linke Hand {:.0} mm von HAND_L", if zielt { "gezielt" } else { "gehalten" }, ab * 1000.0);
                }
                weit = weit.max(ab);
                // (aiming: the eye on the line through the sight's eye point and its aim point, behind the eye point and less than 15 cm)
                if let (true, Some(v)) = (zielt, w.visiere.first()) {
                    let (a, z) = (iso.transform_point(v.auge), iso.transform_point(v.ziel));
                    let d = (z - a).normalize_or_zero();
                    let e = m[kopf].pos + m[kopf].rot.rotate(auge) - a;
                    let (vor, quer) = (e.dot(d), (e - d * e.dot(d)).length());
                    // (a pistol's eye point lies at arm's length: nearer to it with the arms bent)
                    // (named exception, 2026-12-24: the L7A2's butt plate stands above its line of sight, the head only finds room before it: the eye up to 87 mm
                    // before the eye point, still 2 cm and more behind the rear sight, which stands 11 cm before that point)
                    let nah = if w.ohne_schaft { 0.24 } else if *name == "l7a2_gpmg" { 0.09 } else { 0.01 };
                    // (named exception, 2026-12-24: the HK69A1's ladder sight stands high above its short stock: the eye 17 mm beside the line at most)
                    let weg = if *name == "hk69a1" { 0.018 } else { 0.015 };
                    if quer > weg || vor > nah || vor < -0.15 {
                        if !blind.is_empty() {
                            blind.push_str("; ");
                        }
                        blind += &alloc::format!("{name} {haltung:?}: das Auge {:.0} mm neben der Visierlinie, {:.0} mm vor dem Augpunkt", quer * 1000.0, vor * 1000.0);
                    }
                    neben = neben.max(quer);
                }
                // (not standing: the lowest contact on the ground, the pelvis over the place)
                if haltung != Haltung::Stehen {
                    let tief = h.auflage(&m).fold(f64::INFINITY, |a, q| a.min(q.y + schub.y));
                    let becken = m[1].pos + schub;
                    c.check(tief.abs() < 1e-9 && becken.x.abs() < 1e-9 && becken.z.abs() < 1e-9, || alloc::format!("{name} {haltung:?}: der tiefste Punkt bei {tief:.4}, das Becken bei {becken:?}"));
                }
            }
        }
    }
    c.check(schlimm.is_empty(), || schlimm.clone());
    c.check(blind.is_empty(), || blind.clone());
    c.note(&alloc::format!("die linke Hand höchstens {:.0} mm von HAND_L, das Auge gezielt höchstens {:.1} mm neben der Visierlinie", weit * 1000.0, neben * 1000.0));
}

/// the pad's stances on foot: a press of the stick or the cross for a tick (app.rs pad_stand), then a second and a half of nothing (the
/// pad kneeling held as the window holds it)
fn pad(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = neu(g)?;
    let mut knien = false;
    let mut folge = String::new();
    for (stick, runter, soll) in [(true, false, Haltung::Hocken), (true, false, Haltung::Stehen), (false, true, Haltung::Liegen), (true, false, Haltung::Hocken), (false, true, Haltung::Liegen), (false, true, Haltung::Stehen)] {
        let (k, h) = crate::app::pad_stand(stick, runter, s.haltung() == Haltung::Liegen, knien);
        knien = k;
        s.tick(&Eingabe { ducken: knien, hinlegen: h, ..nichts() });
        lauf(&mut s, 90, &Eingabe { ducken: knien, ..nichts() });
        folge += &format!(" {:?}", s.haltung());
        if s.haltung() != soll {
            return Err(format!("das Pad:{folge} statt {soll:?}"));
        }
    }
    c.check(true, String::new);
    Ok(())
}

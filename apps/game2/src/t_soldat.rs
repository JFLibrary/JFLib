// t_soldat -- (military wave 2) game2 --test soldat: the soldier on the training area, without a window
//
//   stadt       in the town Shift and Z do nothing: the same bits with them as without, standing, the head where it was
//   hoehen      each stance's collision and head (the camera's pivot): standing, crouched, lying, and back
//   wechsel     lying down and getting up take their time and nothing walks meanwhile; crouching is held: let go, it stands up
//   dach        no getting up under something low: under 0.9 m it stays lying, under 1.5 m it crouches but does not stand, let go
//               of Shift there it stays down; a hint says so
//   tempo       the speeds: walking, running with Strg, crouched (no running), crawling forward and to the side
//   springen    a jump only standing; Space while lying gets up
//   hang        lying on a slope the body lies along it (pitch from the ground under head and boots)
//   wand        crawling headfirst into a wall stops before the head is in it; lying down facing a wall does not happen
//   einsteigen  from lying into a vehicle with E (the gaze from the low head) and with Bild ab: seated, standing again afterwards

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
    stadt(c);
    let g = crate::app::munster_gelaende();
    let mut alle = || -> Result<(), String> {
        hoehen(c, &g)?;
        wechsel(c, &g)?;
        dach(c, &g)?;
        tempo(c, &g)?;
        springen(c, &g)?;
        hang(c, &g)?;
        wand(c, &g)?;
        einsteigen(c, &g)
    };
    if let Err(e) = alle() {
        c.check(false, || e);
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
    c.check(gleich && !b.figur.crouched && b.haltung() == Haltung::Stehen && b.kopf() == KOPF, || format!("in der Stadt änderten Shift und Z etwas: {:?} statt {:?}, {:?}", b.figur.position, a.figur.position, b.haltung()));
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
        c.check(s.haltung() == soll, || format!("unter {hoch} m mit Shift: {:?} statt {soll:?}", s.haltung()));
        if hocken_geht {
            s.meldung = None;
            lauf(&mut s, 60, &nichts());
            let hinweis = s.meldung.as_ref().is_some_and(|m| m.text == "Hier ist kein Platz zum Aufstehen.");
            c.check(s.haltung() == Haltung::Hocken && s.figur.crouched && hinweis, || format!("unter {hoch} m Shift losgelassen: {:?}", s.haltung()));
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
    c.check(nah(gehen, 1.5) && nah(rennen, 4.5) && nah(hocken, 1.0) && nah(beides, 1.0), || format!("gehen {gehen:.2}, rennen {rennen:.2}, gehockt {hocken:.2}, gehockt mit Strg {beides:.2} m/s"));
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

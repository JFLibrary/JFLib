// t_fernglas -- (Munster, military wave 3) game2 --test fernglas: the soldier's field glasses and the observer's place (game2_core fernglas.rs)
//
//   heben      N: the weapon goes away, the glasses come to the eyes, the picture is 8 or 15 times nearer (the wheel) and turns as much slower;
//              N again or a digit: they go down, the weapon comes back; no shot, no reload while they are up
//   haende     running, jumping: they go down; lying down needs the hands, lying still they are up again; F3 from outside, F1 through them
//   ruhe       the tremble: least lying, more kneeling, more standing, most walking
//   entdecken  a vehicle of the other side in the open is on the map after a moment, where it stands and as what it is; not one's own, not one
//              beside the picture, behind a hill, behind a wood, too far for 8 times but not for 15; the distance to it
//   beobachter the Wolf's fourth place: he looks all the way round, takes his glasses there, the crew drives; at no other place and in no
//              other vehicle; getting out puts them away
//   haltung    the soldier holds them: standing, kneeling, lying the eyepieces before both eyes, the hands at the barrels, level ahead
//   stadt      in the town of 1912 there are none

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;

use game2_core::aufklaerung::Kenntnis;
use game2_core::bauart::Art;
use game2_core::fernglas::{Fernglas, FELD, STUFEN};
use game2_core::haltung::Haltung;
use game2_core::munster::{wald, Gelaende};
use game2_core::panzer::Platz;
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use physics::math::{sincos, sqrt};
use physics::{CharacterState, Vec3};

use crate::t_panzer::lauf;
use crate::Ctx;

const GRAD: f64 = core::f64::consts::PI / 180.0;
/// an open, flat place of the heath (t_soldat.rs)
const FREI: [f64; 2] = [-60.0, 700.0];

pub fn run(c: &mut Ctx) {
    haltung(c);
    stadt(c);
    let g = crate::app::munster_gelaende();
    let mut alle = || -> Result<(), String> {
        heben(c, &g)?;
        haende(c, &g)?;
        ruhe(c, &g)?;
        entdecken(c, &g)?;
        beobachter(c, &g)
    };
    if let Err(e) = alle() {
        c.check(false, || e);
    }
}

fn nichts() -> Eingabe {
    Eingabe::default()
}

fn taste() -> Eingabe {
    Eingabe { fernglas: true, ..nichts() }
}

/// the player with two weapons at an open place
fn neu(g: &Arc<Gelaende>, ort: [f64; 2]) -> Result<Spiel, String> {
    let mut s = crate::t_handwaffen::spiel(g, "g95", "p8")?;
    hin(&mut s, g, ort);
    Ok(s)
}

fn hin(s: &mut Spiel, g: &Gelaende, ort: [f64; 2]) {
    s.figur = CharacterState::new(Vec3::new(ort[0], g.hoehe(ort[0], ort[1]) + 0.05, ort[1]));
    s.haltung_zuruecksetzen();
    s.kamera_setzen();
    lauf(s, 60, &nichts());
}

/// the glasses taken, up to the eyes
fn ans_auge(s: &mut Spiel) {
    s.tick(&taste());
    lauf(s, 90, &nichts());
}

/// the view turned onto a place with the mouse, as a player does it, and kept there for so many ticks
fn zielen(s: &mut Spiel, ziel: Vec3, n: u32) {
    for _ in 0..n {
        let v = s.ansicht();
        let d = (ziel - v.eye).normalize_or_zero();
        let (r, u) = (d.dot(v.right()), d.dot(v.up));
        let r = if d.dot(v.forward) < 0.0 { if r < 0.0 { -1.0 } else { 1.0 } } else { r };
        let k = 0.25 * s.glas.vergroesserung();
        s.tick(&Eingabe { blick_x: r * k, blick_y: -u * k, ..nichts() });
    }
}

fn in_hand(s: &Spiel) -> Option<u8> {
    s.schuetze.as_ref().and_then(|x| x.hand)
}

fn heben(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    c.check(FELD == crate::szene::FELD, || String::from("das Fernglas rechnet mit einem anderen Bildwinkel als das Bild"));
    let mut s = neu(g, FREI)?;
    crate::t_handwaffen::in_der_hand(&mut s, 0);
    let feld = s.blickfeld(FELD);
    c.check(feld == FELD && s.ich_sicht() && in_hand(&s) == Some(0), || String::from("ohne Glas ist etwas anders"));
    // ---- up: never out of the head in between, the weapon away first
    let mut sprung = 0.0f64;
    let mut vor = s.ansicht().eye;
    let (mut ticks, mut beides) = (0, false);
    s.tick(&taste());
    while !s.glas.am_auge() && ticks < 240 {
        sprung = sprung.max((s.ansicht().eye - vor).length());
        vor = s.ansicht().eye;
        beides |= s.glas.auf > 0.0 && in_hand(&s).is_some();
        s.tick(&nichts());
        ticks += 1;
    }
    let dauer = ticks as f64 * DT;
    c.check((0.4..1.8).contains(&dauer), || format!("bis zum Auge {dauer:.2} s"));
    c.check(!beides, || String::from("das Glas hebt sich, solange die Waffe in den Händen ist"));
    c.check(sprung < 0.05, || format!("der Blick springt beim Heben um {sprung:.2} m"));
    lauf(&mut s, 60, &nichts());
    let mal = |s: &Spiel| FELD / s.blickfeld(FELD);
    c.check((mal(&s) - STUFEN[0]).abs() < 0.01, || format!("durch das Glas {:.2}-fach", mal(&s)));
    // ---- the wheel, there and back
    s.tick(&Eingabe { zoom: 1.0, ..nichts() });
    lauf(&mut s, 60, &nichts());
    c.check((mal(&s) - STUFEN[1]).abs() < 0.01, || format!("nach dem Mausrad {:.2}-fach", mal(&s)));
    s.tick(&Eingabe { zoom: 1.0, ..nichts() });
    s.tick(&Eingabe { zoom: -1.0, ..nichts() });
    lauf(&mut s, 60, &nichts());
    c.check((mal(&s) - STUFEN[0]).abs() < 0.01, || format!("zurück {:.2}-fach", mal(&s)));
    // ---- the mouse turns the view as much slower as the picture is nearer (a round picture's way of a hand's way stays)
    let y0 = s.kamera.yaw;
    s.tick(&Eingabe { blick_x: 0.4, ..nichts() });
    let d = game::camera::wrap_angle(s.kamera.yaw - y0).abs();
    c.check((d - 0.4 / STUFEN[0]).abs() < 0.02 * d.max(1e-3), || format!("0,4 der Maus drehen den Blick um {d:.4}"));
    // ---- no shot, no reload, no vehicle put back
    let vorher = s.schuetze.as_ref().map(|x| x.schuesse);
    lauf(&mut s, 40, &Eingabe { feuer: true, halten: true, nachladen: true, arbeit: true, zuruecksetzen: true, ..nichts() });
    c.check(s.schuetze.as_ref().map(|x| x.schuesse) == vorher && in_hand(&s).is_none() && s.glas.am_auge(), || String::from("mit dem Glas in den Händen schießt er"));
    // ---- away: the weapon he had comes back; the view stays in the head
    s.tick(&taste());
    let mut aussen = false;
    for _ in 0..150 {
        s.tick(&nichts());
        aussen |= !s.ich_sicht();
    }
    c.check(in_hand(&s) == Some(0) && !s.glas.in_der_hand() && s.blickfeld(FELD) == FELD, || format!("weggelegt: in der Hand {:?}", in_hand(&s)));
    c.check(!aussen, || String::from("beim Weglegen springt der Blick aus dem Kopf"));
    // ---- a digit: that weapon instead
    ans_auge(&mut s);
    s.tick(&Eingabe { waffe: Some(1), ..nichts() });
    lauf(&mut s, 150, &nichts());
    c.check(in_hand(&s) == Some(1) && !s.glas.in_der_hand(), || format!("nach der 2: {:?}", in_hand(&s)));
    c.note(&format!("mit dem Gewehr in der Hand sind es {dauer:.2} s bis zum Bild durch das Glas"));
    Ok(())
}

fn haende(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = neu(g, FREI)?;
    // ---- walking he keeps them, running and jumping he does not
    ans_auge(&mut s);
    lauf(&mut s, 60, &Eingabe { vor: 1.0, ..nichts() });
    c.check(s.glas.am_auge() && s.tempo() > 0.8, || format!("beim Gehen: am Auge {}, {:.1} m/s", s.glas.am_auge(), s.tempo()));
    lauf(&mut s, 60, &Eingabe { vor: 1.0, laufen: true, ..nichts() });
    c.check(!s.glas.in_der_hand() && s.tempo() > 2.5, || format!("beim Laufen noch in der Hand ({:.1} m/s)", s.tempo()));
    lauf(&mut s, 60, &nichts());
    ans_auge(&mut s);
    s.tick(&Eingabe { springen: true, ..nichts() });
    lauf(&mut s, 60, &nichts());
    c.check(!s.glas.in_der_hand(), || String::from("nach dem Springen noch in der Hand"));
    // ---- lying down with them: down while the hands carry him, up again by themselves; crawling the same
    ans_auge(&mut s);
    s.tick(&Eingabe { hinlegen: true, ..nichts() });
    let mut unten = 1.0f64;
    for _ in 0..240 {
        s.tick(&nichts());
        if s.haltung.legt_sich() {
            unten = unten.min(s.glas.auf);
        }
    }
    c.check(unten < 0.05 && s.haltung() == Haltung::Liegen && s.glas.am_auge(), || format!("beim Hinlegen {unten:.2} oben, danach {:?}, am Auge {}", s.haltung(), s.glas.am_auge()));
    lauf(&mut s, 90, &Eingabe { vor: 1.0, ..nichts() });
    c.check(!s.glas.am_auge() && s.tempo() > 0.2, || format!("beim Kriechen am Auge ({:.2} m/s)", s.tempo()));
    lauf(&mut s, 90, &nichts());
    c.check(s.glas.am_auge(), || String::from("nach dem Kriechen nicht wieder am Auge"));
    // ---- from outside and back; the figure holds them (its pose's number)
    let innen = s.ich_sicht();
    s.tick(&Eingabe { platz: Some(2), ..nichts() });
    lauf(&mut s, 3, &nichts());
    c.check(innen && !s.ich_sicht() && s.blickfeld(FELD) == FELD, || String::from("F3 zeigt ihn nicht von außen"));
    c.check(s.soldat_waffe == Some(game2_core::soldat::GLAS) && s.soldat_zielt, || format!("die Figur hält {:?}", s.soldat_waffe));
    s.tick(&Eingabe { platz: Some(0), ..nichts() });
    lauf(&mut s, 3, &nichts());
    c.check(s.ich_sicht() && s.glas.am_auge(), || String::from("F1 führt nicht zurück"));
    s.tick(&taste());
    lauf(&mut s, 90, &nichts());
    c.check(s.soldat_waffe != Some(game2_core::soldat::GLAS), || String::from("die Figur hält das weggelegte Glas"));
    Ok(())
}

/// the view's mean way from its middle over ten seconds (rad)
fn unruhe(s: &mut Spiel, e: &Eingabe) -> f64 {
    let mut q = 0.0;
    let n = 600;
    for _ in 0..n {
        s.tick(e);
        let (ruhig, _, _) = game::camera::basis(s.kamera.yaw, s.kamera.pitch);
        let d = s.ansicht().forward - ruhig;
        q += d.dot(d);
    }
    sqrt(q / n as f64)
}

fn ruhe(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = neu(g, FREI)?;
    ans_auge(&mut s);
    let steht = unruhe(&mut s, &nichts());
    let geht = unruhe(&mut s, &Eingabe { vor: 0.5, ..nichts() });
    lauf(&mut s, 60, &nichts());
    let kniet = unruhe(&mut s, &Eingabe { ducken: true, ..nichts() });
    lauf(&mut s, 60, &nichts());
    s.tick(&Eingabe { hinlegen: true, ..nichts() });
    lauf(&mut s, 240, &nichts());
    let liegt = unruhe(&mut s, &nichts());
    let t = |x: f64| x * 1000.0;
    c.check(liegt > 0.0 && 1.4 * liegt < kniet && 1.2 * kniet < steht && 1.2 * steht < geht, || format!("Zittern in Tausendsteln: liegend {:.2}, kniend {:.2}, stehend {:.2}, gehend {:.2}", t(liegt), t(kniet), t(steht), t(geht)));
    // (standing a vehicle at a kilometre stays in the graticule's middle: less than two metres about it)
    c.check(steht < 0.002, || format!("stehend zittert es um {:.2} Tausendstel", t(steht)));
    c.note(&format!("Zittern in Tausendsteln: liegend {:.2}, kniend {:.2}, stehend {:.2}, gehend {:.2}", t(liegt), t(kniet), t(steht), t(geht)));
    Ok(())
}

/// what lies between two places: how far the ground reaches above the line from eye to vehicle (m), the metres of it in a wood
fn dazwischen(g: &Gelaende, a: [f64; 2], b: [f64; 2]) -> (f64, f64) {
    let (d, y0, y1) = ([b[0] - a[0], b[1] - a[1]], g.hoehe(a[0], a[1]) + 1.65, g.hoehe(b[0], b[1]) + 1.6);
    let l = sqrt(d[0] * d[0] + d[1] * d[1]);
    let n = (l / 5.0) as u32;
    let (mut hoch, mut holz) = (-1e9f64, 0.0);
    for k in 1..n {
        let t = k as f64 / n as f64;
        let (x, z) = (a[0] + d[0] * t, a[1] + d[1] * t);
        if t < 0.985 {
            hoch = hoch.max(g.hoehe(x, z) - (y0 + (y1 - y0) * t));
        }
        if wald(x, z) > 0.3 {
            holz += l / n as f64;
        }
    }
    (hoch, holz)
}

/// two places of the heath so far apart with what is asked between them, the places themselves open
fn paar(g: &Gelaende, weit: f64, gut: &dyn Fn(f64, f64) -> bool) -> Option<([f64; 2], [f64; 2])> {
    for i in 0..400u32 {
        let a = [-900.0 + 95.0 * (i % 20) as f64, -900.0 + 95.0 * (i / 20) as f64];
        for r in 0..12 {
            let (sn, cs) = sincos(r as f64 * 30.0 * GRAD);
            let b = [a[0] + weit * sn, a[1] + weit * cs];
            let offen = |p: [f64; 2]| p[0].abs() < 980.0 && p[1].abs() < 980.0 && [[0.0, 0.0], [14.0, 0.0], [-14.0, 0.0], [0.0, 14.0], [0.0, -14.0]].iter().all(|q| wald(p[0] + q[0], p[1] + q[1]) < 0.02);
            if !offen(a) || !offen(b) {
                continue;
            }
            let (hoch, holz) = dazwischen(g, a, b);
            if gut(hoch, holz) {
                return Some((a, b));
            }
        }
    }
    None
}

/// the player at `a` with the glasses up at a magnification, a vehicle at `b` of a side -> the game, the vehicle's middle
fn mit_ziel(g: &Arc<Gelaende>, a: [f64; 2], b: [f64; 2], art: Art, seite: u8, stufe: usize) -> Result<(Spiel, Vec3), String> {
    let mut s = crate::t_handwaffen::spiel(g, "g95", "p8")?;
    let o = (Vec3::new(b[0], g.hoehe(b[0], b[1]) + 0.05, b[1]), 0.6);
    s.panzer_dazu(art, o, o);
    if let Some(x) = s.gefecht.as_mut() {
        x.partei(seite);
    }
    hin(&mut s, g, a);
    ans_auge(&mut s);
    if stufe == 1 {
        s.tick(&Eingabe { zoom: 1.0, ..nichts() });
    }
    let l = s.gefecht.as_ref().and_then(|x| x.panzer.first()).map(|p| p.lage(&s.sim)).ok_or("kein Fahrzeug")?;
    Ok((s, l.transform_point(Vec3::new(0.0, 1.4, 0.0))))
}

fn funde(s: &Spiel) -> usize {
    s.gefecht.as_ref().map_or(0, |g| g.aufklaerung.gemeldet().count())
}

fn entdecken(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let (a, b) = paar(g, 900.0, &|hoch, holz| hoch < -0.3 && holz == 0.0).ok_or("keine freie Sicht über 900 m auf der Heide")?;
    // ---- in the open: after a moment on the map, where it stands, as what it is; the distance
    let (mut s, ziel) = mit_ziel(g, a, b, Art::T90M, 1, 0)?;
    // (first beside it: nothing)
    zielen(&mut s, ziel + Vec3::new(b[1] - a[1], 0.0, a[0] - b[0]) * 0.12, 300);
    c.check(funde(&s) == 0 && s.glas.erkannt().count() == 0, || String::from("ein Fahrzeug neben dem Bild wird entdeckt"));
    zielen(&mut s, ziel, 60);
    let mut dauer = 0;
    while funde(&s) == 0 && dauer < 600 {
        zielen(&mut s, ziel, 1);
        dauer += 1;
    }
    let weit = (ziel - s.ansicht().eye).length();
    let f = s.gefecht.as_ref().and_then(|x| x.aufklaerung.gemeldet().next().cloned());
    c.check(f.as_ref().is_some_and(|f| f.kenntnis() == Kenntnis::Art(Art::T90M) && f.genau() && (f.ort[0] - b[0]).abs() < 3.0 && (f.ort[1] - b[1]).abs() < 3.0), || format!("nach {:.1} s in der Mitte des Bildes nicht richtig auf der Karte", dauer as f64 * DT));
    c.check(s.glas.erkannt().eq([0]), || String::from("im Bild ist es nicht benannt"));
    c.check(s.meldung.as_ref().is_some_and(|m| m.text.starts_with("Entdeckt")), || String::from("keine Meldung"));
    c.check(s.glas.weite.is_some_and(|w| (w - weit).abs() < 6.0), || format!("die Entfernung: {:?} statt {weit:.0} m", s.glas.weite));
    // (its turret stands above the hull's body: the distance is the turret's, not the heath's behind it)
    let turm = s.gefecht.as_ref().and_then(|x| x.panzer.first()).map(|p| p.als_ziel(&s.sim).turm_mitte()).ok_or("kein Fahrzeug")?;
    s.tick(&Eingabe { zoom: 1.0, ..nichts() });
    let mut falsch = 0;
    for _ in 0..60 {
        zielen(&mut s, turm, 1);
    }
    for _ in 0..60 {
        zielen(&mut s, turm, 1);
        falsch += u32::from(!s.glas.weite.is_some_and(|w| (w - (turm - s.ansicht().eye).length()).abs() < 5.0));
    }
    c.check(falsch == 0, || format!("auf den Turm gezielt misst er {falsch} von 60 Mal daneben, zuletzt {:?}", s.glas.weite));
    // (R is the weapon's key: with the glasses up it does not put the vehicles back)
    s.tick(&Eingabe { zuruecksetzen: true, ..nichts() });
    c.check(s.glas.am_auge() && !s.meldung.as_ref().is_some_and(|m| m.text.starts_with("Alle Fahrzeuge")), || String::from("R mit dem Glas am Auge stellt alle Fahrzeuge neu auf"));
    // (kept in the picture it is one find, not one more each time)
    zielen(&mut s, ziel, 200);
    c.check(funde(&s) == 1, || format!("{} Funde eines Fahrzeugs", funde(&s)));
    // ---- one's own: nothing
    let (mut s, z) = mit_ziel(g, a, b, Art::Leopard, 0, 0)?;
    zielen(&mut s, z, 400);
    c.check(funde(&s) == 0, || String::from("ein eigenes Fahrzeug kommt als Fund auf die Karte"));
    // ---- behind a hill, behind a wood
    for (was, p) in [("einem Hügel", paar(g, 620.0, &|hoch, holz| hoch > 4.0 && holz == 0.0)), ("einem Wald", paar(g, 420.0, &|hoch, holz| hoch < -0.5 && holz > 90.0))] {
        let Some((a, b)) = p else {
            c.check(false, || format!("auf der Heide liegt nichts hinter {was}"));
            continue;
        };
        let (mut s, z) = mit_ziel(g, a, b, Art::T90M, 1, 1)?;
        zielen(&mut s, z, 400);
        c.check(funde(&s) == 0, || format!("ein Panzer hinter {was} wird entdeckt ({a:?} nach {b:?})"));
    }
    // ---- a small car far away: not at 8 times, at 15
    let (a, b) = paar(g, 1350.0, &|hoch, holz| hoch < -0.3 && holz == 0.0).ok_or("keine freie Sicht über 1350 m")?;
    let mut da = [0, 0];
    for (k, d) in da.iter_mut().enumerate() {
        let (mut s, z) = mit_ziel(g, a, b, Art::Jeep, 1, k)?;
        zielen(&mut s, z, 420);
        *d = funde(&s);
    }
    c.check(da == [0, 1], || format!("ein Wolf auf 1350 m: bei 8- und 15-fach {da:?} Funde"));
    c.note(&format!("ein T-90M auf 900 m steht nach {:.1} s auf der Karte, vom Suchen bis zur Meldung", (60 + dauer) as f64 * DT));
    Ok(())
}

fn beobachter(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = crate::t_handwaffen::spiel(g, "g95", "p8")?;
    let hier = |x: f64| (Vec3::new(FREI[0] + x, g.hoehe(FREI[0] + x, FREI[1]) + 0.05, FREI[1]), 0.0);
    for (art, x) in [(Art::Jeep, 0.0), (Art::Boxer, 30.0)] {
        s.panzer_dazu(art, hier(x), hier(x));
    }
    s.benutzen("panzer:0");
    lauf(&mut s, 60, &nichts());
    c.check(s.modus == Modus::ImPanzer, || String::from("nicht im Wolf"));
    // ---- at the other places there are none
    for k in [0u8, 2] {
        s.tick(&Eingabe { platz: Some(k), ..nichts() });
        s.tick(&taste());
        lauf(&mut s, 60, &nichts());
        c.check(!s.glas.in_der_hand(), || format!("am Platz {k} hebt er das Fernglas"));
    }
    s.tick(&Eingabe { platz: Some(3), ..nichts() });
    lauf(&mut s, 5, &nichts());
    c.check(s.platz() == Some(Platz::Beobachter), || format!("F4 führt zu {:?}", s.platz()));
    // ---- all the way round, his eyes over the car
    let auge = |s: &Spiel| s.panzer().map(|p| p.lage(&s.sim).inverse_transform_point(s.ansicht().eye)).unwrap_or(Vec3::ZERO);
    let o = auge(&s);
    c.check(o.y > 1.9 && o.y < 2.6 && o.z < 0.0, || format!("er steht nicht hinten im Wolf: {o:?}"));
    let mut quadrant = [false; 4];
    for _ in 0..240 {
        s.tick(&Eingabe { blick_x: 0.03, ..nichts() });
        let v = s.ansicht().forward;
        quadrant[usize::from(v.x > 0.0) + 2 * usize::from(v.z > 0.0)] = true;
    }
    c.check(quadrant == [true; 4], || String::from("er kann sich nicht ganz umsehen"));
    // ---- the glasses: up, the crew drives, the picture trembles more; the view stays on what it looks at
    ans_auge(&mut s);
    c.check(s.glas.am_auge() && s.blickfeld(FELD) < FELD / 7.9, || String::from("am Beobachterplatz kommt das Glas nicht ans Auge"));
    let vorher = s.ansicht().eye;
    lauf(&mut s, 180, &Eingabe { vor: 1.0, ..nichts() });
    let weg = (s.ansicht().eye - vorher).length();
    c.check(weg > 8.0 && s.glas.am_auge(), || format!("mit dem Glas am Auge fährt der Wolf {weg:.1} m in 3 s"));
    lauf(&mut s, 240, &Eingabe { bremse: true, ..nichts() });
    // ---- another place, another vehicle: away
    s.tick(&Eingabe { platz: Some(0), ..nichts() });
    s.tick(&nichts());
    c.check(!s.glas.in_der_hand() && s.blickfeld(FELD) > 0.5 * FELD, || String::from("am Lenkrad hält er das Fernglas noch"));
    s.tick(&Eingabe { platz: Some(3), ..nichts() });
    ans_auge(&mut s);
    c.check(s.aussteigen(), || String::from("er kommt nicht heraus"));
    lauf(&mut s, 5, &nichts());
    c.check(s.modus == Modus::ZuFuss && !s.glas.am_auge(), || String::from("nach dem Aussteigen noch am Auge"));
    // (and the other way: with the glasses up into the car; out again his hands are empty as after every ride, the 1 brings the rifle)
    crate::t_handwaffen::in_der_hand(&mut s, 0);
    ans_auge(&mut s);
    let da = s.glas.am_auge();
    s.benutzen("panzer:0");
    lauf(&mut s, 10, &nichts());
    c.check(da && s.modus == Modus::ImPanzer && !s.glas.in_der_hand(), || String::from("beim Einsteigen bleibt das Glas in der Hand"));
    c.check(s.aussteigen(), || String::from("er kommt nicht wieder heraus"));
    lauf(&mut s, 60, &nichts());
    let leer = in_hand(&s).is_none() && !s.glas.in_der_hand();
    crate::t_handwaffen::in_der_hand(&mut s, 0);
    c.check(leer && in_hand(&s) == Some(0), || format!("nach dem Ein- und Aussteigen mit dem Glas in der Hand: leer {leer}, dann {:?}", in_hand(&s)));
    // (a vehicle without such a place: F4 changes nothing)
    s.benutzen("panzer:1");
    lauf(&mut s, 5, &nichts());
    let p = s.platz();
    s.tick(&Eingabe { platz: Some(3), ..nichts() });
    c.check(p.is_some() && s.platz() == p, || format!("im Boxer führt F4 zu {:?}", s.platz()));
    Ok(())
}

/// how the figure holds them: the eyepieces before the eyes, the palms at the barrels (tools/glas_posen.py writes the poses)
fn haltung(c: &mut Ctx) {
    use game2_core::soldat::{waffe_iso, Haltungen, Puffer, SoldatDaten, Soldatbild, Soldatwerk, GLAS};
    let mut alle = || -> Result<(), String> {
        let d = SoldatDaten::eingebaut()?;
        let sk = crate::t_soldat::skelett();
        let h = Haltungen::neu(&d, &sk)?;
        let gang = game2_core::gang::Gang::neu(&game2_core::gang::GangDaten::eingebaut()?, &sk)?;
        let finde = |n: &str| sk.find(n).ok_or_else(|| format!("kein Knochen {n}"));
        let (hl, hr, ul, ur, kopf) = (finde("hand_l")?, finde("hand_r")?, finde("forearm_l")?, finde("forearm_r")?, finde("head")?);
        let mut m = alloc::vec::Vec::new();
        sk.model(&sk.rest_pose(), &mut m);
        // (a palm in its hand's frame at rest: along the hand 6 cm, 2.4 cm towards the inside, tools/glas_posen.py)
        let flaeche = |hand: usize, unter: usize| {
            let u = (m[hand].pos - m[unter].pos).normalize_or_zero();
            let n = Vec3::new(0.0, 0.0, 1.0).cross(u).normalize_or_zero();
            let n = if n.y < 0.0 { -n } else { n };
            u * 0.062 - n * 0.024
        };
        let palmen = [(hl, flaeche(hl, ul), 1.0), (hr, flaeche(hr, ur), -1.0)];
        // (between the eyes)
        let auge = (m[finde("eye_l")?].pos + m[finde("eye_r")?].pos) * 0.5 - m[kopf].pos;
        let (mut pose, mut puffer) = (sk.rest_pose(), Puffer::neu(&sk));
        let (mut quer_max, mut hand_max, mut vor_grenzen) = (0.0f64, 0.0f64, (1e9f64, -1e9f64));
        for hal in Haltung::ALLE {
            for zielt in [false, true] {
                let b = Soldatbild { stand: game2_core::haltung::Stand::in_haltung(hal), waffe: Some(GLAS), zielt, nick: 0.0, tempo: 0.0, drehen: 0.0 };
                let werk = Soldatwerk { zielen: if zielt { 1.0 } else { 0.0 }, ..Default::default() };
                h.pose(&gang, &game2_core::gang::Gangwerk::default(), &sk, &b, &werk, &mut pose, &mut puffer, &mut m);
                let iso = waffe_iso(&physics::Iso::IDENTITY, &m, &h, GLAS).ok_or("kein Griff")?;
                for (hand, f, seite) in palmen {
                    let p = iso.inverse_transform_point(m[hand].pos + m[hand].rot.rotate(f));
                    let ab = (p - Vec3::new(0.0835 * seite, 0.022, -0.008)).length();
                    hand_max = hand_max.max(ab);
                    c.check(ab < 0.02, || format!("{hal:?}, {}: eine Hand {:.0} mm neben dem Glas ({p:?})", if zielt { "am Auge" } else { "vor der Brust" }, ab * 1000.0));
                }
                if zielt {
                    // (the axes of the eyepieces at 28 mm, their rubber's end 80 mm behind the middle)
                    let e = iso.inverse_transform_point(m[kopf].pos + m[kopf].rot.rotate(auge));
                    let (quer, vor) = (sqrt(e.x * e.x + (e.y - 0.0284) * (e.y - 0.0284)), -0.080 - e.z);
                    quer_max = quer_max.max(quer);
                    vor_grenzen = (vor_grenzen.0.min(vor), vor_grenzen.1.max(vor));
                    c.check(quer < 0.008 && (0.0..0.035).contains(&vor), || format!("{hal:?}: die Augen {:.0} mm neben den Okularen, {:.0} mm dahinter", quer * 1000.0, vor * 1000.0));
                    let hin = iso.rot.rotate(Vec3::Z);
                    c.check(hin.z > 0.999, || format!("{hal:?}: das Glas zeigt nach {hin:?}"));
                }
            }
        }
        c.note(&format!("die Augen höchstens {:.1} mm neben den Okularen, {:.0} bis {:.0} mm dahinter; die Hände höchstens {:.1} mm neben ihrem Platz", quer_max * 1000.0, vor_grenzen.0 * 1000.0, vor_grenzen.1 * 1000.0, hand_max * 1000.0));
        Ok(())
    };
    if let Err(e) = alle() {
        c.check(false, || e);
    }
}

fn stadt(c: &mut Ctx) {
    let (Ok(mut a), Ok(mut b)) = (crate::t_spiel::nachbau_spiel(), crate::t_spiel::nachbau_spiel()) else {
        c.check(false, || String::from("kein Nachbau"));
        return;
    };
    for k in 0..200 {
        let e = Eingabe { vor: if k < 100 { 1.0 } else { 0.0 }, blick_x: 0.002, ..nichts() };
        a.tick(&e);
        b.tick(&Eingabe { fernglas: k % 40 == 10, ..e });
    }
    let (va, vb) = (a.ansicht(), b.ansicht());
    c.check(b.glas == Fernglas::default() && va.eye == vb.eye && va.forward == vb.forward && b.blickfeld(FELD) == FELD, || String::from("in der Stadt von 1912 gibt es ein Fernglas"));
}

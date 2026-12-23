// t_mast -- (Munster) game2 --test mast: the scout car's observation head on its mast (game2_core mast.rs, spaeher.rs; the Fennek)
//
//   technik    the model's joints: both tubes, the head all the way round, the eye a good metre and a half over the roof with the mast out
//   fahren     B: out at rest and at a walk, not in a hurry; with the mast out no faster than a walk, in again as fast as ever; a tube never
//              jumps; the turret goes out of the tubes' way and never through them
//   blick      at the observer's seat: the head turns with the mouse and as much slower as the picture is nearer, keeps its bearing and stays
//              level while the car turns under it; N the thermal picture and no field glasses; the distance; a head shot away sees nothing
//   kuppe      the car behind a rise: with the mast in the tank beyond is not seen, out it is, it is on the map and the howitzer's map goes to
//              it, the crews know of it; the tank itself does not see the car
//   nichts     one's own, behind a wood, behind a hill, in a cloud of smoke: nothing
//   besatzung  while the player drives his observer sweeps the head by himself and reports
//   nebel      the smoke leaves the hull's corners, wherever the turret points
//   wende      crews on wheels whose way begins behind them drive round to it
//   gefecht    a crew of its own: it looks for a place, the mast goes out there, it reports to the player's side and lives

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;

use game2_core::aufklaerung::Kenntnis;
use game2_core::bauart::Art;
use game2_core::mast::{SCHRITT, STUFEN};
use game2_core::munster::{wald, Gelaende};
use game2_core::nebel::Nebelwolke;
use game2_core::panzer::{Panzer, Platz};
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use physics::math::{atan2, sincos, sqrt};
use physics::Vec3;

use crate::szene::FELD;
use crate::t_panzer::lauf;
use crate::Ctx;

const NICHTS: Eingabe = crate::t_jet::NICHTS;
/// an open, flat place of the heath (t_soldat.rs)
const FREI: [f64; 2] = [-60.0, 700.0];

pub fn run(c: &mut Ctx) {
    let g = crate::app::munster_gelaende();
    for (name, f) in [("technik", technik as fn(&mut Ctx, &Arc<Gelaende>) -> Result<(), String>), ("fahren", fahren), ("blick", blick), ("kuppe", kuppe), ("nichts", nichts), ("besatzung", besatzung), ("nebel", nebel), ("wende", wende), ("gefecht", gefecht)] {
        if let Err(e) = f(c, &g) {
            c.check(false, || format!("{name}: {e}"));
        }
    }
}

/// the way from one place to the other (rad: 0 along +z, to the left positive); a vehicle that shall look along it stands with the yaw of the
/// way back (panzer.rs `lage_von`: a yaw of 0 looks along -z)
pub fn richtung(a: [f64; 2], b: [f64; 2]) -> f64 {
    atan2(b[0] - a[0], b[1] - a[1])
}

/// the player in a Fennek (number 0) that stands at `a` and looks to `b`; others (kind, place, side) after it
fn neu(g: &Arc<Gelaende>, a: [f64; 2], b: [f64; 2], andere: &[(Art, [f64; 2], u8)]) -> Result<Spiel, String> {
    let mut s = crate::t_handwaffen::spiel(g, "g95", "p8")?;
    let o = |p: [f64; 2], gier: f64| (Vec3::new(p[0], g.hoehe(p[0], p[1]) + 0.05, p[1]), gier);
    s.panzer_dazu(Art::Fennek, o(a, richtung(b, a)), o(a, richtung(b, a)));
    for &(art, p, seite) in andere {
        s.panzer_dazu(art, o(p, richtung(a, p)), o(p, richtung(a, p)));
        if let Some(x) = s.gefecht.as_mut() {
            x.partei(seite);
        }
    }
    s.benutzen("panzer:0");
    lauf(&mut s, 90, &NICHTS);
    if s.modus != Modus::ImPanzer || s.panzer().is_none_or(|p| p.bau.art != Art::Fennek) {
        return Err(String::from("nicht im Fennek"));
    }
    Ok(s)
}

fn setz(s: &mut Spiel, platz: u8) {
    s.tick(&Eingabe { platz: Some(platz), ..NICHTS });
    lauf(s, 3, &NICHTS);
}

fn taste_b(s: &mut Spiel) {
    s.tick(&Eingabe { arbeit: true, ..NICHTS });
}

fn da(s: &Spiel) -> f64 {
    s.panzer().map_or(0.0, |p| p.mast_aus())
}

/// the mast out (or in), however long that takes -> the seconds
fn warten(s: &mut Spiel, soll: f64) -> f64 {
    let mut n = 0;
    while (da(s) - soll).abs() > 0.005 && n < 1200 {
        s.tick(&NICHTS);
        n += 1;
    }
    n as f64 * DT
}

/// the head turned onto a place with the mouse, as a player does it, and kept there for so many ticks
fn zielen(s: &mut Spiel, ziel: Vec3, n: u32) {
    for _ in 0..n {
        let v = s.ansicht();
        let d = (ziel - v.eye).normalize_or_zero();
        let (r, u) = (d.dot(v.right()), d.dot(v.up));
        let r = if d.dot(v.forward) < 0.0 { if r < 0.0 { -1.0 } else { 1.0 } } else { r };
        let k = 0.25 * FELD / s.blickfeld(FELD);
        s.tick(&Eingabe { blick_x: r * k, blick_y: -u * k, ..NICHTS });
    }
}

/// no ground and no house between two places (up to five metres before the second)
fn sicht(s: &Spiel, auge: Vec3, ziel: Vec3) -> bool {
    let d = ziel - auge;
    let l = d.length();
    s.sim.world().ray_cast(auge, d * (1.0 / l), l - 5.0, &physics::Filter::mask(game2_core::welt::EBENE_WELT)).is_none()
}

fn funde(s: &Spiel) -> usize {
    s.gefecht.as_ref().map_or(0, |g| g.aufklaerung.gemeldet().count())
}

fn mitte(s: &Spiel, i: usize) -> Result<Vec3, String> {
    s.gefecht.as_ref().and_then(|g| g.panzer.get(i)).map(|p| p.als_ziel(&s.sim).turm_mitte()).ok_or_else(|| String::from("kein Fahrzeug"))
}

fn meldung(s: &Spiel) -> &str {
    s.meldung.as_ref().map_or("", |m| m.text.as_ref())
}

/// what lies between two places of the heath: how high an eye at `a` has to be over the ground to see 1.6 m over the ground at `b` (m), how
/// many metres of the way are wood
fn auge_noetig(g: &Gelaende, a: [f64; 2], b: [f64; 2]) -> (f64, f64) {
    let d = [b[0] - a[0], b[1] - a[1]];
    let (ya, yb) = (g.hoehe(a[0], a[1]), g.hoehe(b[0], b[1]) + 1.6);
    let l = sqrt(d[0] * d[0] + d[1] * d[1]);
    let n = (l / 3.0) as u32;
    let (mut hoch, mut holz) = (-1e9f64, 0.0);
    for k in 1..n {
        let t = k as f64 / n as f64;
        let (x, z) = (a[0] + d[0] * t, a[1] + d[1] * t);
        if t < 0.985 && t > 0.02 {
            hoch = hoch.max((g.hoehe(x, z) - yb * t) / (1.0 - t) - ya);
        }
        if wald(x, z) > 0.2 {
            holz += l / n as f64;
        }
    }
    (hoch, holz)
}

/// two open places of the heath so far apart with what is asked of the way between them
pub fn paar(g: &Gelaende, weit: f64, gut: &dyn Fn(f64, f64) -> bool) -> Option<([f64; 2], [f64; 2])> {
    paar_mit(g, weit, &|hoch, holz, _, _| gut(hoch, holz))
}

/// ... and of the two themselves
fn paar_mit(g: &Gelaende, weit: f64, gut: &dyn Fn(f64, f64, [f64; 2], [f64; 2]) -> bool) -> Option<([f64; 2], [f64; 2])> {
    let offen = |p: [f64; 2]| p[0].abs() < 940.0 && p[1].abs() < 940.0 && [[0.0, 0.0], [16.0, 0.0], [-16.0, 0.0], [0.0, 16.0], [0.0, -16.0]].iter().all(|q| wald(p[0] + q[0], p[1] + q[1]) < 0.02);
    // (level enough for a car to stand upright)
    let eben = |p: [f64; 2]| {
        let h = |x: f64, z: f64| g.hoehe(p[0] + x, p[1] + z);
        (h(2.0, 0.0) - h(-2.0, 0.0)).abs() < 0.16 && (h(0.0, 2.0) - h(0.0, -2.0)).abs() < 0.16
    };
    for i in 0..1600u32 {
        let a = [-920.0 + 47.0 * (i % 40) as f64, -920.0 + 47.0 * (i / 40) as f64];
        if !offen(a) || !eben(a) {
            continue;
        }
        for r in 0..16 {
            let (sn, cs) = sincos(r as f64 * core::f64::consts::PI / 8.0);
            let b = [a[0] + weit * sn, a[1] + weit * cs];
            if !offen(b) || !eben(b) {
                continue;
            }
            let (hoch, holz) = auge_noetig(g, a, b);
            if gut(hoch, holz, a, b) {
                return Some((a, b));
            }
        }
    }
    None
}

/// a place where a rise hides the car and its retracted head from a place beyond, and not the head on its mast; that place.  (An eye 2.4 m
/// up does not see it, one 3.0 m up does: the retracted head's is at 2.2 m, on the mast at 3.4)
pub fn kuppe_ort(g: &Gelaende) -> Option<([f64; 2], [f64; 2])> {
    [620.0, 700.0, 540.0, 780.0].into_iter().find_map(|w| paar(g, w, &|h, holz| h > 2.42 && h < 2.95 && holz == 0.0))
}

fn technik(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = neu(g, FREI, [FREI[0], 0.0], &[])?;
    let m = s.panzer().and_then(|p| p.bau.mast).ok_or("der Fennek hat keinen Mast")?;
    setz(&mut s, 3);
    c.check(s.platz() == Some(Platz::Beobachter), || format!("F4 führt zu {:?}", s.platz()));
    let hier = |s: &Spiel| s.panzer().map(|p| (p.lage(&s.sim).inverse_transform_point(s.ansicht().eye), p.bau.dach)).ok_or("kein Fennek");
    let (drin, dach) = hier(&s)?;
    taste_b(&mut s);
    let dauer = warten(&mut s, 1.0);
    let (aus, _) = hier(&s)?;
    c.check(aus.y - dach > 1.4 && aus.y - drin.y > 1.1, || format!("das Auge steht {:.2} m über dem Dach, eingefahren {:.2} m", aus.y - dach, drin.y - dach));
    c.check((1.5..10.0).contains(&dauer), || format!("der Mast braucht {dauer:.1} s"));
    let b = s.panzer().map(|p| p.bau.clone()).ok_or("kein Fennek")?;
    c.check(b.gelenke[m.gier].bis - b.gelenke[m.gier].von > 6.28, || String::from("der Kopf dreht sich nicht ganz herum"));
    c.check(Art::ALLE.into_iter().filter(|a| s.gefecht.as_ref().is_some_and(|g| g.bau[a.nr()].mast.is_some())).eq([Art::Fennek]), || String::from("ein anderes Fahrzeug hat auch einen Mast"));
    taste_b(&mut s);
    let ein = warten(&mut s, 0.0);
    c.check(da(&s) == 0.0, || format!("nach {ein:.1} s ist der Mast noch zu {:.2} draußen", da(&s)));
    c.note(&format!("das Auge {:.2} m über dem Dach, eingefahren {:.2} m; ausfahren {dauer:.1} s", aus.y - dach, drin.y - dach));
    Ok(())
}

fn fahren(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let vor = Eingabe { vor: 1.0, ..NICHTS };
    let mut s = neu(g, FREI, [0.0, 0.0], &[])?;
    let tempo = |s: &Spiel| s.panzer().map_or(0.0, |p| p.tempo(&s.sim));
    // ---- in a hurry it stays in, and that is said
    lauf(&mut s, 180, &vor);
    let v = tempo(&s);
    s.tick(&Eingabe { arbeit: true, ..vor });
    lauf(&mut s, 60, &vor);
    c.check(v > 6.0 && da(&s) == 0.0 && meldung(&s).starts_with("Zum Ausfahren"), || format!("bei {v:.1} m/s: Mast {:.2}, \"{}\"", da(&s), meldung(&s)));
    // ---- at rest it goes out; no faster than a walk then, whatever the pedal says; the tubes never jump
    lauf(&mut s, 300, &Eingabe { bremse: true, ..NICHTS });
    taste_b(&mut s);
    let (mut sprung, mut vorher) = (0.0f64, da(&s));
    for _ in 0..300 {
        s.tick(&NICHTS);
        (sprung, vorher) = (sprung.max((da(&s) - vorher).abs()), da(&s));
    }
    c.check(vorher == 1.0 && sprung < 0.02, || format!("der Mast ist zu {vorher:.2} draußen, größter Schritt {sprung:.3}"));
    let mut schnell = 0.0f64;
    for _ in 0..360 {
        s.tick(&vor);
        schnell = schnell.max(tempo(&s));
    }
    c.check((0.7 * SCHRITT..1.3 * SCHRITT).contains(&schnell), || format!("mit dem Mast draußen fährt er {schnell:.2} m/s"));
    // ---- in while it rolls, then as fast as ever
    s.tick(&Eingabe { arbeit: true, ..vor });
    lauf(&mut s, 720, &vor);
    c.check(da(&s) == 0.0 && tempo(&s) > 9.0, || format!("wieder drin ({:.2}) fährt er {:.1} m/s", da(&s), tempo(&s)));
    lauf(&mut s, 400, &Eingabe { bremse: true, ..NICHTS });
    // ---- the gun: turned over the tubes it goes aside before they come out, and it never passes through them
    let [mitte, halb] = s.panzer().and_then(|p| p.bau.mast).and_then(|m| m.sperrt).ok_or("das MG käme am Mast vorbei: nichts zu prüfen")?;
    setz(&mut s, 1);
    let ab = |s: &Spiel| s.panzer().map_or(9.0, |p| game::camera::wrap_angle(p.turm - mitte));
    let mut n = 0;
    while ab(&s).abs() > 0.5 * halb && n < 900 {
        let r = (3.0 * ab(&s)).clamp(-1.0, 1.0);
        s.tick(&Eingabe { seite: r, ..NICHTS });
        n += 1;
    }
    lauf(&mut s, 30, &NICHTS);
    let darueber = ab(&s).abs();
    taste_b(&mut s);
    let mut durch = false;
    for _ in 0..480 {
        s.tick(&NICHTS);
        durch |= da(&s) > 0.02 && ab(&s).abs() < halb - 0.01;
    }
    c.check(darueber < 0.6 * halb && da(&s) == 1.0 && !durch, || format!("das MG stand {darueber:.2} neben dem Mast: draußen {:.2}, hindurch {durch}", da(&s)));
    // (round to it from both sides: it stops there)
    let mut an = [false; 2];
    for r in [1.0, -1.0] {
        for _ in 0..3600 {
            s.tick(&Eingabe { seite: r, ..NICHTS });
            durch |= ab(&s).abs() < halb - 0.01;
            an[usize::from(ab(&s) > 0.0)] |= ab(&s).abs() < halb + 0.01;
        }
    }
    c.check(!durch && an == [true; 2], || format!("das MG dreht durch den ausgefahrenen Mast ({durch}) oder kommt nicht bis zu ihm ({an:?})"));
    c.note(&format!("mit dem Mast draußen höchstens {schnell:.2} m/s"));
    Ok(())
}

fn blick(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = neu(g, FREI, [0.0, 0.0], &[])?;
    setz(&mut s, 3);
    taste_b(&mut s);
    warten(&mut s, 1.0);
    // ---- all the way round, level
    let mut quadrant = [false; 4];
    let mut schief = 0.0f64;
    for _ in 0..700 {
        s.tick(&Eingabe { blick_x: 0.03, ..NICHTS });
        let v = s.ansicht();
        quadrant[usize::from(v.forward.x > 0.0) + 2 * usize::from(v.forward.z > 0.0)] = true;
        schief = schief.max(v.right().y.abs());
    }
    c.check(quadrant == [true; 4], || String::from("der Kopf sieht nicht ganz herum"));
    c.check(schief < 1e-6, || format!("sein Bild liegt schief: {schief:.4}"));
    // ---- the magnification; the mouse as much slower
    let mal = |s: &Spiel| { let t = |f: f64| { let (sn, cs) = sincos(0.5 * f); sn / cs }; t(FELD) / t(s.blickfeld(FELD)) };
    c.check((mal(&s) - STUFEN[0]).abs() < 0.02, || format!("am Anfang {:.2}-fach", mal(&s)));
    for soll in [STUFEN[1], STUFEN[2]] {
        s.tick(&Eingabe { zoom: 1.0, ..NICHTS });
        lauf(&mut s, 60, &NICHTS);
        c.check((mal(&s) - soll).abs() < 0.05, || format!("nach dem Mausrad {:.2}-fach statt {soll}", mal(&s)));
    }
    let yaw = |s: &Spiel| { let f = s.ansicht().forward; atan2(f.x, f.z) };
    let y0 = yaw(&s);
    s.tick(&Eingabe { blick_x: 0.7, ..NICHTS });
    lauf(&mut s, 30, &NICHTS);
    let d = game::camera::wrap_angle(yaw(&s) - y0).abs();
    c.check((d - 0.7 / STUFEN[2]).abs() < 0.1 * d.max(1e-3), || format!("0,7 der Maus drehen den Kopf um {d:.4}"));
    // ---- the car turns under it at a walk: the bearing stays
    let vorn = |s: &Spiel| s.panzer().map_or(0.0, |p| { let f = p.lage(&s.sim).rot.rotate(Vec3::new(0.0, 0.0, 1.0)); atan2(f.x, f.z) });
    let (y0, k0) = (yaw(&s), vorn(&s));
    let (mut weg, mut schief) = (0.0f64, 0.0f64);
    for _ in 0..600 {
        s.tick(&Eingabe { vor: 1.0, seite: 1.0, ..NICHTS });
        weg = weg.max(game::camera::wrap_angle(yaw(&s) - y0).abs());
        schief = schief.max(s.ansicht().right().y.abs());
    }
    let gedreht = game::camera::wrap_angle(vorn(&s) - k0).abs();
    c.check(gedreht > 0.5 && weg < 0.01 && schief < 1e-6, || format!("der Wagen dreht sich um {gedreht:.2}, der Blick um {weg:.4}, schief {schief:.4}"));
    // ---- the thermal picture and back; no field glasses here
    let warm = |s: &Spiel| s.panzer().and_then(|p| p.mast.as_ref()).is_some_and(|m| m.waerme);
    let vorher = warm(&s);
    s.tick(&Eingabe { fernglas: true, ..NICHTS });
    lauf(&mut s, 90, &NICHTS);
    let an = warm(&s);
    c.check(!vorher && an && !s.glas.in_der_hand(), || format!("nach N: Wärmebild {an}, Fernglas {}", s.glas.in_der_hand()));
    s.tick(&Eingabe { fernglas: true, ..NICHTS });
    c.check(!warm(&s), || String::from("noch einmal N: das Wärmebild bleibt"));
    // ---- the head is shot away: nothing is seen, nothing measured
    let ziel = s.ansicht().eye + Vec3::new(40.0, -3.4, 0.0);
    zielen(&mut s, ziel, 240);
    let weite = s.panzer().and_then(|p| p.mast.as_ref()).and_then(|m| m.weite);
    c.check(weite.is_some_and(|w| w > 20.0 && w < 400.0), || format!("auf den Boden gezielt misst er {weite:?}"));
    if let Some(p) = s.gefecht.as_mut().map(|g| &mut g.panzer[0]) {
        let k = p.bau.module.iter().position(|m| m.teil == game2_core::bauart::Teil::Optik && m.gruppe == game2_core::bauart::Gruppe::Wanne).ok_or("der Kopf ist kein Teil")?;
        p.schaden.teile[k] = 0.0;
    }
    lauf(&mut s, 20, &NICHTS);
    c.check(s.panzer().is_some_and(|p| !p.kopf_ganz() && p.optik_ganz() && p.mast.as_ref().is_some_and(|m| m.weite.is_none())), || String::from("mit zerstörtem Kopf misst er weiter, oder das MG hat kein Visier mehr"));
    Ok(())
}

fn kuppe(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let (a, b) = kuppe_ort(g).ok_or("auf der Heide liegt keine Kuppe, über die nur der Mast schaut")?;
    let mut s = neu(g, a, b, &[(Art::T90M, b, 1)])?;
    setz(&mut s, 3);
    let ziel = mitte(&s, 1)?;
    s.tick(&Eingabe { zoom: 1.0, ..NICHTS });
    s.tick(&Eingabe { zoom: 1.0, ..NICHTS });
    // ---- from the roof: nothing
    zielen(&mut s, ziel, 480);
    let unten = funde(&s);
    c.check(unten == 0, || String::from("der Panzer hinter der Kuppe wird vom Dach aus gesehen"));
    c.check(!sicht(&s, s.ansicht().eye, ziel), || String::from("vom Dach aus geht der Blick über die Kuppe: die Stelle prüft nichts"));
    // ---- the mast out: on the map after a moment, where it stands, as what it is, and it is said
    taste_b(&mut s);
    warten(&mut s, 1.0);
    let mut n = 0;
    while funde(&s) == 0 && n < 900 {
        zielen(&mut s, ziel, 1);
        n += 1;
    }
    let f = s.gefecht.as_ref().and_then(|x| x.aufklaerung.gemeldet().next().cloned());
    c.check(f.as_ref().is_some_and(|f| f.kenntnis() == Kenntnis::Art(Art::T90M) && f.genau() && f.mast && (f.ort[0] - b[0]).abs() < 3.0 && (f.ort[1] - b[1]).abs() < 3.0), || format!("mit dem Mast über der Kuppe steht der T-90M nach {:.0} s nicht auf der Karte", n as f64 * DT));
    c.check(meldung(&s).starts_with("Entdeckt"), || format!("gemeldet wird \"{}\"", meldung(&s)));
    c.check(s.panzer().and_then(|p| p.mast.as_ref()).is_some_and(|m| m.erkannt().eq([1])), || String::from("im Bild ist er nicht benannt"));
    let weit = (ziel - s.ansicht().eye).length();
    zielen(&mut s, ziel, 60);
    c.check(s.panzer().and_then(|p| p.mast.as_ref()).and_then(|m| m.weite).is_some_and(|w| (w - weit).abs() < 8.0), || format!("die Entfernung {:?} statt {weit:.0} m", s.panzer().and_then(|p| p.mast.as_ref()).and_then(|m| m.weite)));
    // ---- the tank does not see the car: its sight against the hull's upper edge
    let wagen = s.panzer().map(|p| p.lage(&s.sim).transform_point(Vec3::new(0.0, p.bau.dach, 0.0))).ok_or("kein Fennek")?;
    c.check(!sicht(&s, ziel + Vec3::new(0.0, 0.3, 0.0), wagen), || String::from("der Panzer sieht das Dach des Fennek"));
    // ---- in again: it stays on the map, nothing new is seen
    taste_b(&mut s);
    warten(&mut s, 0.0);
    zielen(&mut s, ziel, 120);
    c.check(funde(&s) == 1 && s.panzer().and_then(|p| p.mast.as_ref()).is_some_and(|m| m.erkannt().next().is_none()), || String::from("mit eingefahrenem Mast wird er noch gesehen"));
    // ---- the howitzer's map goes to it
    let h = [a[0], (a[1] + 200.0).min(1000.0)];
    let mut s2 = neu(g, a, b, &[(Art::T90M, b, 1), (Art::Pzh2000, h, 0)])?;
    setz(&mut s2, 3);
    taste_b(&mut s2);
    s2.tick(&Eingabe { zoom: 1.0, ..NICHTS });
    warten(&mut s2, 1.0);
    let ziel = mitte(&s2, 1)?;
    zielen(&mut s2, ziel, 420);
    c.check(s2.aussteigen(), || String::from("er kommt nicht heraus"));
    lauf(&mut s2, 5, &NICHTS);
    s2.benutzen("panzer:2");
    lauf(&mut s2, 5, &NICHTS);
    setz(&mut s2, 1);
    taste_b(&mut s2);
    let auf = s2.panzer().and_then(|p| p.feuerleit).is_some();
    s2.tick(&Eingabe { waffe: Some(0), ..NICHTS });
    let legt = s2.panzer().and_then(|p| p.feuerleit).map(|q| [q.x, q.z]);
    let f = s2.gefecht.as_ref().and_then(|x| x.aufklaerung.gemeldet().next().map(|f| f.ort));
    c.check(auf && f.is_some() && legt == f, || format!("die Haubitze richtet auf {legt:?} statt {f:?}"));
    c.note(&format!("hinter der Kuppe bei {:.0}, {:.0}: der T-90M in {weit:.0} m steht {:.1} s nach dem Ausfahren auf der Karte", a[0], a[1], n as f64 * DT));
    Ok(())
}

fn nichts(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let (a, b) = paar(g, 700.0, &|h, holz| h < 0.5 && holz == 0.0).ok_or("keine freie Sicht über 700 m")?;
    let schau = |a: [f64; 2], b: [f64; 2], art: Art, seite: u8, nebel: bool| -> Result<usize, String> {
        let mut s = neu(g, a, b, &[(art, b, seite)])?;
        setz(&mut s, 3);
        taste_b(&mut s);
        warten(&mut s, 1.0);
        s.tick(&Eingabe { zoom: 1.0, ..NICHTS });
        let ziel = mitte(&s, 1)?;
        if nebel {
            // (a wall of it across the way, a third of it before the tank)
            let (q, d) = ([a[0] + 0.65 * (b[0] - a[0]), a[1] + 0.65 * (b[1] - a[1])], richtung(a, b));
            let (sn, cs) = sincos(d);
            if let Some(x) = s.gefecht.as_mut() {
                for i in 0..9 {
                    let u = 9.0 * (i as f64 - 4.0);
                    let (x1, z1) = (q[0] + u * cs, q[1] - u * sn);
                    x.nebel.push(Nebelwolke { seit: 4.0, ..Nebelwolke::neu(Vec3::new(x1, g.hoehe(x1, z1) + 2.5, z1)) });
                }
            }
        }
        zielen(&mut s, ziel, 360);
        Ok(funde(&s))
    };
    c.check(schau(a, b, Art::T90M, 1, false)? == 1, || String::from("ein T-90M im Freien wird nicht gesehen: die Prüfung prüft nichts"));
    c.check(schau(a, b, Art::T90M, 1, true)? == 0, || String::from("ein T-90M hinter einer Wand aus Nebel wird gesehen"));
    c.check(schau(a, b, Art::Leopard, 0, false)? == 0, || String::from("ein eigenes Fahrzeug kommt als Fund auf die Karte"));
    // (a wood between whose trunks a ray goes through: only its leaves hide him)
    let welt = neu(g, FREI, [FREI[0], 0.0], &[])?;
    let hoch = |p: [f64; 2], y: f64| Vec3::new(p[0], g.hoehe(p[0], p[1]) + y, p[1]);
    let stamm = |a: [f64; 2], b: [f64; 2]| [3.3, 3.4, 3.5].iter().any(|&y| [1.6, 1.9, 2.2].iter().any(|&z| !sicht(&welt, hoch(a, y), hoch(b, z))));
    for (was, p) in [("einem Hügel", paar(g, 620.0, &|h, holz| h > 6.0 && holz == 0.0)), ("einem Wald", paar_mit(g, 420.0, &|h, holz, a, b| h < 0.5 && holz > 90.0 && !stamm(a, b)))] {
        let (a, b) = p.ok_or_else(|| format!("auf der Heide liegt nichts hinter {was}"))?;
        c.check(schau(a, b, Art::T90M, 1, false)? == 0, || format!("ein Panzer hinter {was} wird gesehen ({a:?} nach {b:?})"));
    }
    Ok(())
}

fn besatzung(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let (a, b) = paar(g, 700.0, &|h, holz| h < 0.5 && holz == 0.0).ok_or("keine freie Sicht über 700 m")?;
    // (the car looks fifty degrees past it: only the sweep finds it)
    let (sn, cs) = sincos(richtung(a, b) + 0.87);
    let mut s = neu(g, a, [a[0] + 100.0 * sn, a[1] + 100.0 * cs], &[(Art::T90M, b, 1)])?;
    lauf(&mut s, 600, &NICHTS);
    c.check(funde(&s) == 0, || String::from("mit eingefahrenem Mast meldet der Beobachter etwas"));
    taste_b(&mut s);
    warten(&mut s, 1.0);
    let mut n = 0;
    let mut dreht = 0.0f64;
    while funde(&s) == 0 && n < 60 * 40 {
        s.tick(&NICHTS);
        n += 1;
        dreht = dreht.max(s.panzer().and_then(|p| p.mast.as_ref()).map_or(0.0, |m| m.blick[0].abs()));
    }
    let kopf = s.panzer().and_then(|p| { let v = p.ansicht_kopf(&s.sim)?; let d = mitte(&s, 1).map_or(Vec3::ZERO, |z| z - v.eye); Some((sicht(&s, v.eye, v.eye + d), v.forward.dot(d.normalize_or_zero()), p.mast.as_ref().map(|m| (m.besetzt, m.selbst, m.blick)), p.mast_aus())) });
    c.check(funde(&s) == 1 && meldung(&s).starts_with("Der Beobachter meldet"), || format!("nach {:.0} s {} Funde, \"{}\", der Kopf drehte sich bis {dreht:.2}; freie Sicht, daneben, Mast: {kopf:?}", n as f64 * DT, funde(&s), meldung(&s)));
    // ---- nobody in the car: the head rests
    c.check(s.aussteigen(), || String::from("er kommt nicht heraus"));
    lauf(&mut s, 240, &NICHTS);
    let ruht = s.gefecht.as_ref().is_some_and(|g| g.panzer[0].mast.as_ref().is_some_and(|m| !m.besetzt && m.erkannt().next().is_none()));
    c.check(ruht, || String::from("ohne Besatzung sieht der Kopf weiter"));
    if funde(&s) == 1 {
        c.note(&format!("der Beobachter meldet einen T-90M 50 Grad neben der Fahrtrichtung nach {:.0} s", n as f64 * DT));
    }
    Ok(())
}

fn nebel(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    // ---- where the salvo's clouds stand in the hull's frame, the turret ahead and turned a quarter
    let wolken = |turm: f64| -> Result<alloc::vec::Vec<Vec3>, String> {
        let mut s = neu(g, FREI, [0.0, 0.0], &[])?;
        if let Some(p) = s.gefecht.as_mut().map(|g| &mut g.panzer[0]) {
            p.turm = turm;
        }
        let l = s.panzer().map(|p| p.lage(&s.sim)).ok_or("kein Fennek")?;
        s.tick(&Eingabe { nebel: true, ..NICHTS });
        let mut wo = alloc::vec::Vec::new();
        for _ in 0..240 {
            s.tick(&NICHTS);
            if let Some(g) = &s.gefecht {
                wo = g.nebel.iter().map(|w| l.inverse_transform_point(w.ort)).collect();
            }
            if wo.len() >= 6 {
                break;
            }
        }
        Ok(wo)
    };
    let (vorn, quer) = (wolken(0.0)?, wolken(1.4)?);
    let gleich = vorn.len() == quer.len() && vorn.iter().zip(&quer).all(|(a, b)| (*a - *b).length() < 3.0);
    c.check(vorn.len() >= 6 && gleich, || format!("die Nebelwolken drehen sich mit der Waffenstation: {vorn:?} und {quer:?}"));
    c.check(vorn.iter().any(|w| w.x > 3.0) && vorn.iter().any(|w| w.x < -3.0), || format!("die Wolken stehen nur auf einer Seite: {vorn:?}"));
    Ok(())
}

/// crews on wheels whose way begins behind them: they drive round to it, they cannot turn standing (panzer_ki.rs `dreht_im_stand`)
fn wende(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    for art in [Art::Boxer, Art::Hmmwv, Art::Fennek] {
        let mut s = crate::t_handwaffen::spiel(g, "g95", "p8")?;
        for (a, x, z, seite) in [(Art::Leopard, 300.0, 700.0, 0), (art, 0.0, 560.0, 0), (Art::T90M, -40.0, -560.0, 1)] {
            let [x, z] = g.freier_platz(x, z);
            // (its own side stands with its back to the others)
            let o = (Vec3::new(x, g.hoehe(x, z) + 0.05, z), core::f64::consts::PI);
            s.panzer_dazu(a, o, o);
            if let Some(g) = s.gefecht.as_mut() {
                g.partei(seite);
            }
        }
        s.benutzen("panzer:0");
        s.tick(&Eingabe { gefecht: true, ..NICHTS });
        let ort = |s: &Spiel| s.gefecht.as_ref().and_then(|g| g.panzer.get(1)).map(|p: &Panzer| p.lage(&s.sim).pos);
        let start = ort(&s).ok_or("kein Fahrzeug")?;
        lauf(&mut s, 60 * 30, &NICHTS);
        let weit = ort(&s).map_or(0.0, |o| (o - start).length());
        c.check(weit > 40.0, || format!("{art:?}: der Weg beginnt hinter ihm, nach 30 s ist er {weit:.0} m weit"));
        c.note(&format!("{art:?}, mit dem Rücken zum Weg: nach 30 s {weit:.0} m weit"));
    }
    Ok(())
}

fn gefecht(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = crate::t_handwaffen::spiel(g, "g95", "p8")?;
    let mut dazu = |art: Art, x: f64, z: f64, seite: u8| {
        let [x, z] = g.freier_platz(x, z);
        let o = (Vec3::new(x, g.hoehe(x, z) + 0.05, z), if seite == 0 { 0.0 } else { core::f64::consts::PI });
        s.panzer_dazu(art, o, o);
        if let Some(g) = s.gefecht.as_mut() {
            g.partei(seite);
        }
    };
    dazu(Art::Leopard, 60.0, 620.0, 0);
    dazu(Art::Fennek, 0.0, 560.0, 0);
    dazu(Art::T90M, -40.0, -560.0, 1);
    dazu(Art::Bmp3, 60.0, -620.0, 1);
    s.benutzen("panzer:0");
    s.tick(&Eingabe { gefecht: true, ..NICHTS });
    let fennek = |s: &Spiel| -> Option<(Vec3, f64, f64, bool)> { s.gefecht.as_ref().and_then(|g| g.panzer.get(1)).map(|p: &Panzer| { let l = p.lage(&s.sim); (l.pos, p.mast_aus(), l.rot.rotate(Vec3::Y).y, p.zerstoert()) }) };
    let ohne_pegasus = s.gefecht.as_ref().is_some_and(|g| !g.aufklaerung.an);
    let (mut aus, mut schnell, mut kippt, mut gemeldet, mut nah) = (0u32, 0.0f64, 1.0f64, None, f64::INFINITY);
    let mut lebt = 0u32;
    let start = fennek(&s).ok_or("kein Fennek")?.0;
    let mut weg = 0.0f64;
    let werte = crate::flag("--werte");
    for n in 0..60 * 150u32 {
        s.tick(&NICHTS);
        if werte && n % 300 == 0 {
            if let Some(g) = &s.gefecht {
                let (p, k) = (&g.panzer[1], &g.ki[1]);
                let l = p.lage(&s.sim).pos;
                c.note(&format!("{:.0} s: bei {:.0}, {:.0} mit {:.1} m/s, {:?}, wohin {:?}, dort {:.0} s, geflohen {}, Ziel {:?}, Mast {:.2}, Struktur {:.2}; Gegner {:?}", n as f64 * DT, l.x, l.z, p.tempo(&s.sim), k.tun, k.spaeht.ort, k.spaeht.dort, k.spaeht.floh, k.ziel, p.mast_aus(), p.schaden.struktur, g.panzer[2..].iter().map(|q| (q.lage(&s.sim).pos - l).length() as i32).collect::<alloc::vec::Vec<_>>()));
            }
        }
        let Some((ort, mast, hoch, tot)) = fennek(&s) else { break };
        if tot {
            break;
        }
        lebt = n;
        aus += u32::from(mast > 0.99);
        weg = weg.max((ort - start).length());
        kippt = kippt.min(hoch);
        if let Some(g) = &s.gefecht {
            schnell = schnell.max(if mast > 0.05 { g.panzer[1].tempo(&s.sim).abs() } else { 0.0 });
            nah = g.panzer.iter().filter(|p| p.seite == 1 && !p.zerstoert()).map(|p| (p.lage(&s.sim).pos - ort).length()).fold(nah, f64::min);
            if gemeldet.is_none() && g.aufklaerung.gemeldet().any(|f| f.mast) {
                gemeldet = Some(n as f64 * DT);
            }
        }
    }
    let t = |n: u32| n as f64 * DT;
    c.check(ohne_pegasus && gemeldet.is_some(), || format!("in {:.0} s Gefecht meldet der Fennek niemanden (Mast {:.0} s draußen, {weg:.0} m gefahren)", t(lebt), t(aus)));
    c.check(aus > 60 * 10 && weg > 60.0, || format!("der Mast ist nur {:.0} s draußen, er fährt {weg:.0} m weit", t(aus)));
    c.check(lebt > 60 * 60, || format!("er lebt nur {:.0} s", t(lebt)));
    c.check(schnell < 1.8 * SCHRITT && kippt > 0.75, || format!("mit dem Mast draußen {schnell:.1} m/s, aufrecht {kippt:.2}"));
    c.note(&format!("im Gefecht: erste Meldung {}, {:.0} s mit dem Mast draußen, nie näher als {nah:.0} m, gelebt {:.0} s", gemeldet.map_or(String::from("nie"), |x| format!("nach {x:.0} s")), t(aus), t(lebt)));
    Ok(())
}

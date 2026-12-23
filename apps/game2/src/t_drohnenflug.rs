// t_drohnenflug -- (Munster) game2 --test drohnenflug: the small drones that fly and look (game2_core drohnenflug.rs), driven by the game's own
// input, without a window.  Each of the eight that fly goes the whole way: off its stand, up to its height, round a circle, a vehicle of the other
// side made out by its camera, called home, on its stand again
//
//   daten       ten kinds, their data; on the stand every part is where the model has it; the FPV drone and the Lancet are only set up
//   flug        the whole way of each
//   haende      the hand control: the soldier stands, no weapon in his hands, E gives it back and the drone goes on by itself
//   heim        a low battery and a broken signal bring it home without him
//   hindernis   what hovers stops before a wall
//   verloren    shot down: it falls, its box is empty and is changed at the shelf, on the airfield a new one is put on the stand
//   kiste       out of its box: no packing while it flies, packed when it is back
//   gleich      twice the same way: the same places to the last bit

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::drohnenflug::{Form, Geraet, Platzart, Zustand, ARTEN, TB2};
use game2_core::drohnenkiste::{AUFBAU, REGAL};
use game2_core::munster::Gelaende;
use game2_core::spiel::{Eingabe, Spiel, DT};
use physics::math::{atan2, sqrt};
use physics::{Filter, Iso, Quat, Vec3};

use crate::t_drohnenkisten::{hin, kiste, nimm, spiel};
use crate::t_panzer::lauf;
use crate::Ctx;

const NICHTS: Eingabe = crate::t_jet::NICHTS;
const GRAD: f64 = core::f64::consts::PI / 180.0;

pub fn run(c: &mut Ctx) {
    let g = crate::app::munster_gelaende();
    let mut alle = || -> Result<(), String> {
        let mut s = spiel(&g, |_| false)?;
        daten(c, &mut s)?;
        let ziel = gegner(&mut s)?;
        for art in (0..ARTEN.len()).filter(|&a| ARTEN[a].fliegt()) {
            flug(c, &mut s, art, ziel)?;
        }
        haende(c, &mut s)?;
        heim(c, &mut s)?;
        hindernis(c, &mut s)?;
        verloren(c, &mut s)?;
        kiste_fliegt(c, &mut s)?;
        gleich(c, &g)
    };
    if let Err(e) = alle() {
        c.check(false, || e);
    }
}

fn nr_von(s: &Spiel, art: usize) -> Result<u32, String> {
    s.drohnen.geraete.iter().find(|g| g.art == art).map(|g| g.nr).ok_or_else(|| format!("{} steht nirgends", ARTEN[art].name))
}

fn von(s: &Spiel, nr: u32) -> Result<&Geraet, String> {
    s.drohnen.geraete.iter().find(|g| g.nr == nr).ok_or_else(|| String::from("die Drohne ist fort"))
}

fn mit<'a>(s: &'a mut Spiel, nr: u32) -> Result<&'a mut Geraet, String> {
    s.drohnen.geraete.iter_mut().find(|g| g.nr == nr).ok_or_else(|| String::from("die Drohne ist fort"))
}

fn flach(a: Vec3, b: Vec3) -> f64 {
    sqrt((a.x - b.x) * (a.x - b.x) + (a.z - b.z) * (a.z - b.z))
}

fn boden(s: &Spiel, p: Vec3) -> f64 {
    s.karte.as_ref().map_or(0.0, |k| k.hoehe(p.x, p.z))
}

/// until `fertig` or so many seconds -> how long it took
fn bis(s: &mut Spiel, sekunden: f64, e: &Eingabe, mut fertig: impl FnMut(&Spiel) -> bool) -> Option<f64> {
    for k in 0..(sekunden / DT) as u32 {
        if fertig(s) {
            return Some(k as f64 * DT);
        }
        s.tick(e);
    }
    fertig(s).then_some(sekunden)
}

/// a vehicle of the other side on open ground near the airfield, seen from above from every side -> where it stands
fn gegner(s: &mut Spiel) -> Result<Vec3, String> {
    let platz = {
        let k = s.karte.as_ref().ok_or("keine Karte")?;
        let w = s.sim.world();
        let f = Filter::mask(game2_core::panzer::IM_WEG);
        (0..400).map(|n| Vec3::new(-880.0 + 22.0 * (n % 20) as f64, 0.0, 250.0 + 22.0 * (n / 20) as f64)).find_map(|p| {
            let p = Vec3::new(p.x, k.hoehe(p.x, p.z), p.z);
            let frei = (0..12).all(|i| {
                let (sn, cs) = physics::math::sincos(i as f64 * 30.0 * GRAD);
                let (o, d) = (p + Vec3::Y * 2.5, Vec3::new(sn, 0.35, cs).normalize_or_zero());
                w.ray_cast(o, d, 160.0, &f).is_none() && (4..40).all(|t| !k.im_baum(o + d * t as f64)) && (k.hoehe(p.x + 6.0 * sn, p.z + 6.0 * cs) - p.y).abs() < 0.5
            });
            frei.then_some(p)
        }).ok_or("kein freier Platz für den Gegner")?
    };
    let o = (platz + Vec3::Y * 0.1, 0.7);
    s.panzer_dazu(Art::ManSv, o, o);
    if let Some(g) = s.gefecht.as_mut() {
        g.partei(1);
    }
    lauf(s, 120, &NICHTS);
    Ok(platz)
}

fn daten(c: &mut Ctx, s: &mut Spiel) -> Result<(), String> {
    c.check(s.drohnen.geraete.len() == ARTEN.len() && s.drohnen.modelle.len() == ARTEN.len(), || format!("{} Drohnen am Flugplatz, {} Modelle", s.drohnen.geraete.len(), s.drohnen.modelle.len()));
    for (a, b) in ARTEN.iter().zip(&game2_core::drohnenkiste::ARTEN) {
        c.check(a.bau == b.bau && a.name == b.name, || format!("{} und {} stehen an derselben Stelle der Listen", a.name, b.name));
    }
    c.check(ARTEN.iter().filter(|a| a.fliegt()).count() == 8 && ["FPV-Drohne", "Lancet-3"].iter().all(|n| ARTEN.iter().any(|a| a.name == *n && !a.fliegt())), || String::from("es fliegen nicht die acht Aufklärer"));
    let mut teile = Vec::new();
    for g in &s.drohnen.geraete {
        let (a, m) = (g.art(), &s.drohnen.modelle[g.art]);
        teile.clear();
        g.teile(m, &mut teile);
        c.check(teile.len() == 1 + m.bewegte().count() && m.bewegte().count() >= 2, || format!("{}: {} Teile", a.name, teile.len()));
        for t in teile.iter().flatten() {
            let quer = (t.rot.rotate(Vec3::X) - g.stand.rot.rotate(Vec3::X)).length() + (t.rot.rotate(Vec3::Y) - g.stand.rot.rotate(Vec3::Y)).length();
            c.check((t.pos - g.stand.pos).length() < 1e-6 && quer < 1e-6, || format!("{}: ein Teil steht am Boden {:.4} m neben dem Modell, {quer:.5} verdreht", a.name, (t.pos - g.stand.pos).length()));
        }
        if a.fliegt() {
            c.check(a.tempo[1] <= a.tempo[2] && a.akku > 300.0 && a.funk > 1000.0 && a.zoom > 4.0, || format!("{}: {:?}", a.name, a.tempo));
        }
    }
    // ---- the two that are only set up
    for art in (0..ARTEN.len()).filter(|&a| !ARTEN[a].fliegt()) {
        let nr = nr_von(s, art)?;
        s.benutzen(&format!("drohne:{nr}"));
        s.drohne_steuern(nr);
        lauf(s, 60, &NICHTS);
        c.check(s.drohnen.steuert.is_none() && von(s, nr)?.zustand == Zustand::Da, || format!("{} ist gestartet", ARTEN[art].name));
    }
    Ok(())
}

/// the camera of drone `nr` at a place
fn hinsehen(s: &mut Spiel, nr: u32, p: Vec3) -> Result<(), String> {
    let g = mit(s, nr)?;
    let d = p - g.ort;
    g.blick = [atan2(d.x, d.z), atan2(d.y, sqrt(d.x * d.x + d.z * d.z))];
    Ok(())
}

fn flug(c: &mut Ctx, s: &mut Spiel, art: usize, ziel: Vec3) -> Result<(), String> {
    let (nr, a) = (nr_von(s, art)?, &ARTEN[art]);
    let n = a.name;
    if let Some(g) = s.gefecht.as_mut() {
        g.aufklaerung = Default::default();
    }
    let stand = von(s, nr)?.stand;
    s.benutzen(&format!("drohne:{nr}"));
    c.check(s.drohnen.steuert == Some(nr), || format!("{n}: E nimmt die Steuerung nicht"));
    // ---- up: never into the ground, never into anything
    let mut krumm = 0.0f64;
    let oben = bis(s, if art == TB2 { 150.0 } else { 20.0 }, &NICHTS, |s| {
        if let Some(g) = s.gesteuerte() {
            krumm = krumm.max(g.roll.abs());
        }
        s.gesteuerte().is_some_and(|g| g.zustand == Zustand::Fliegt)
    });
    c.check(oben.is_some(), || format!("{n}: startet nicht: {:?}", von(s, nr).map(|g| (g.zustand, g.ort))));
    if oben.is_none() {
        return Err(format!("{n} fliegt nicht"));
    }
    if a.form == Form::Schwebt {
        // ---- what hovers: it climbs with the key, stands still without, flies there with W
        lauf(s, 420, &Eingabe { bremse: true, ..NICHTS });
        lauf(s, 90, &NICHTS);
        let o = von(s, nr)?.ort;
        lauf(s, 300, &NICHTS);
        let d = (von(s, nr)?.ort - o).length();
        c.check(d < 0.05 && o.y > stand.pos.y + 25.0, || format!("{n}: schwebt {:.1} m hoch und treibt {d:.2} m", o.y - stand.pos.y));
        for _ in 0..90 {
            hinsehen(s, nr, ziel)?;
            let g = mit(s, nr)?;
            g.kurs = g.blick[0];
            let weit = flach(g.ort, ziel);
            if weit < 90.0 {
                break;
            }
            lauf(s, 30, &Eingabe { vor: 1.0, ..NICHTS });
        }
        lauf(s, 90, &NICHTS);
        c.check(flach(von(s, nr)?.ort, ziel) < 110.0, || format!("{n}: kommt nicht hin: {:.0} m", flach(s.drohnen.geraete[0].ort, ziel)));
    } else {
        // ---- a plane: the left button gives it the circle, it holds its height and its radius
        hinsehen(s, nr, ziel)?;
        s.tick(&Eingabe { feuer: true, ..NICHTS });
        let g = mit(s, nr)?;
        g.kreis = Some(([ziel.x, ziel.z], a.kreis, true));
        c.check(g.kreis.is_some(), || format!("{n}: kein Kreis"));
        lauf(s, (70.0 / DT) as u32, &NICHTS);
        let (mut r, mut h) = ([f64::INFINITY, 0.0f64], [f64::INFINITY, 0.0f64]);
        for _ in 0..(40.0 / DT) as u32 {
            s.tick(&NICHTS);
            let g = von(s, nr)?;
            let w = flach(g.ort, ziel);
            r = [r[0].min(w), r[1].max(w)];
            h = [h[0].min(g.ort.y), h[1].max(g.ort.y)];
        }
        c.check(r[0] > 0.93 * a.kreis && r[1] < 1.07 * a.kreis, || format!("{n}: kreist in {:.0} bis {:.0} m statt {:.0}", r[0], r[1], a.kreis));
        let ueber = h[0] - boden(s, ziel);
        c.check(h[1] - h[0] < 25.0 && ueber > 40.0, || format!("{n}: {:.0} bis {:.0} m hoch, {ueber:.0} m über dem Boden", h[0], h[1]));
        // (faster it takes the circle wider, and stays on it)
        lauf(s, (45.0 / DT) as u32, &Eingabe { vor: 1.0, ..NICHTS });
        let g = von(s, nr)?;
        let (w, soll) = (flach(g.ort, ziel), g.radius(a.kreis));
        c.check((w / soll - 1.0).abs() < 0.08 && g.schnell() > 0.95 * a.tempo[2], || format!("{n}: schnell {:.0} m/s in {w:.0} m statt {soll:.0}", g.schnell()));
        lauf(s, (50.0 / DT) as u32, &NICHTS);
    }
    // ---- its camera makes the vehicle out and it is on the map
    let mut gesehen = None;
    for k in 0..240 {
        hinsehen(s, nr, ziel + Vec3::Y * 1.4)?;
        s.tick(&Eingabe { zoom: if k % 10 == 0 && k < 80 { 1.0 } else { 0.0 }, ..NICHTS });
        lauf(s, 5, &NICHTS);
        if von(s, nr)?.erkannt().next().is_some() {
            gesehen = Some(k as f64 * 6.0 * DT);
            break;
        }
    }
    let g = von(s, nr)?;
    c.check(gesehen.is_some(), || format!("{n}: sieht das Fahrzeug in {:.0} m nicht (Zoom {:.1})", (g.ort - ziel).length(), g.zoom));
    let funde = s.gefecht.as_ref().map_or(0, |g| g.aufklaerung.gemeldet().filter(|f| f.erkannt()).count());
    c.check(funde == 1, || format!("{n}: {funde} Fahrzeuge auf der Karte"));
    c.note(&format!("{n}: oben nach {:.0} s, erkannt nach {:.1} s aus {:.0} m mit {:.0}-fach, größte Neigung beim Start {:.0} Grad", oben.unwrap_or(0.0), gesehen.unwrap_or(-1.0), (g.ort - ziel).length(), g.zoom, krumm / GRAD));
    // ---- home
    s.tick(&Eingabe { zuruecksetzen: true, ..NICHTS });
    c.check(matches!(von(s, nr)?.zustand, Zustand::Heim | Zustand::Landet), || format!("{n}: R holt sie nicht zurück"));
    s.tick(&Eingabe { benutzen: true, ..NICHTS });
    c.check(s.drohnen.steuert.is_none(), || format!("{n}: E gibt die Steuerung nicht ab"));
    let unten = bis(s, if art == TB2 { 520.0 } else { 240.0 }, &NICHTS, |s| von(s, nr).is_ok_and(|g| !g.in_der_luft()));
    let g = von(s, nr)?;
    let soll = if a.form == Form::Flaeche { Zustand::Liegt } else { Zustand::Da };
    c.check(g.zustand == soll, || format!("{n}: {:?} bei {:?}, {:.0} m vom Platz", g.zustand, g.ort, flach(g.ort, stand.pos)));
    if g.zustand == Zustand::Liegt {
        let (w, h) = (flach(g.ort, stand.pos), g.ort.y - boden(s, g.ort));
        c.check((4.0..45.0).contains(&w) && (0.0..0.4).contains(&h), || format!("{n}: liegt {w:.0} m neben dem Platz, {h:.2} m über dem Boden"));
        s.benutzen(&format!("drohne:{nr}"));
        lauf(s, (AUFBAU / DT) as u32 + 5, &NICHTS);
        c.check(von(s, nr)?.zustand == Zustand::Da, || format!("{n}: nicht wieder aufgelegt"));
    }
    c.note(&format!("{n}: zurück nach {:.0} s", unten.unwrap_or(-1.0)));
    let g = von(s, nr)?;
    c.check(g.ladung() == 1.0 && (g.stand.pos - stand.pos).length() < 1e-9, || format!("{n}: steht nicht geladen an ihrem Platz"));
    Ok(())
}

/// off its stand and in the air, the hand control in his hands
fn starten(s: &mut Spiel, nr: u32) -> Result<(), String> {
    s.benutzen(&format!("drohne:{nr}"));
    bis(s, 20.0, &NICHTS, |s| von(s, nr).is_ok_and(|g| g.zustand == Zustand::Fliegt)).map(|_| ()).ok_or_else(|| String::from("startet nicht"))
}

fn haende(c: &mut Ctx, s: &mut Spiel) -> Result<(), String> {
    let nr = nr_von(s, 0)?;
    let hand = s.schuetze.as_ref().and_then(|x| x.hand);
    starten(s, nr)?;
    let (o, y) = (s.figur.position, s.kamera.yaw);
    lauf(s, 60, &Eingabe { vor: 1.0, seite: 1.0, laufen: true, feuer: true, halten: true, blick_x: 0.01, springen: true, waffe: Some(1), ..NICHTS });
    c.check((s.figur.position - o).length() < 0.05 && s.kamera.yaw == y, || format!("er geht {:.2} m, während er steuert", (s.figur.position - o).length()));
    c.check(s.schuetze.as_ref().is_none_or(|x| x.hand.is_none()) && !s.ich_sicht() && s.hinweis.is_none(), || String::from("er hat die Waffe in den Händen, oder ein Hinweis steht im Bild"));
    let v = s.ansicht();
    c.check((v.eye - von(s, nr)?.ort).length() < 0.6, || format!("das Bild kommt {:.1} m neben der Drohne her", (v.eye - s.drohnen.geraete[0].ort).length()));
    s.tick(&Eingabe { benutzen: true, ..NICHTS });
    lauf(s, 120, &NICHTS);
    let g = von(s, nr)?;
    c.check(s.drohnen.steuert.is_none() && g.zustand == Zustand::Fliegt && g.schnell() < 0.1, || format!("ohne Hand: {:?} mit {:.1} m/s", g.zustand, g.schnell()));
    c.check((s.ansicht().eye - s.figur.position).length() < 6.0 && s.schuetze.as_ref().and_then(|x| x.hand) == hand, || String::from("er sieht nicht wieder selbst, oder die Waffe ist nicht zurück"));
    // (taken up again from where it hangs, and home)
    s.benutzen(&format!("drohne:{nr}"));
    c.check(s.drohnen.steuert == Some(nr), || String::from("nicht wieder übernommen"));
    s.tick(&Eingabe { zuruecksetzen: true, ..NICHTS });
    c.check(bis(s, 60.0, &NICHTS, |s| von(s, nr).is_ok_and(|g| g.zustand == Zustand::Da)).is_some(), || String::from("nicht gelandet"));
    lauf(s, 90, &NICHTS);
    c.check(s.drohnen.steuert.is_none(), || String::from("er hält die Steuerung noch, obwohl sie steht"));
    Ok(())
}

fn heim(c: &mut Ctx, s: &mut Spiel) -> Result<(), String> {
    let nr = nr_von(s, 0)?;
    // ---- the battery: it goes in time and is there before it is empty
    starten(s, nr)?;
    lauf(s, 600, &Eingabe { bremse: true, ..NICHTS });
    lauf(s, 900, &Eingabe { vor: 1.0, ..NICHTS });
    s.drohne_loslassen();
    let weit = flach(von(s, nr)?.ort, von(s, nr)?.stand.pos);
    mit(s, nr)?.akku = 160.0;
    let t = bis(s, 160.0, &NICHTS, |s| von(s, nr).is_ok_and(|g| !g.in_der_luft()));
    c.check(t.is_some() && von(s, nr)?.zustand == Zustand::Da, || format!("mit wenig Akku aus {weit:.0} m: {:?}", s.drohnen.geraete.iter().find(|g| g.nr == nr).map(|g| (g.zustand, g.akku))));
    // ---- the signal: far away it breaks, and it comes back by itself
    starten(s, nr)?;
    lauf(s, 600, &Eingabe { bremse: true, ..NICHTS });
    let g = mit(s, nr)?;
    g.ort = g.stand.pos + Vec3::new(1.03 * g.art().funk, 160.0, 0.0);
    lauf(s, 150, &NICHTS);
    let g = von(s, nr)?;
    c.check(g.zustand == Zustand::Heim && g.signal < 0.06, || format!("am Ende des Funks: {:?}, {:.2}", g.zustand, g.signal));
    let t = bis(s, 45.0, &NICHTS, |s| von(s, nr).is_ok_and(|g| g.signal > 0.1));
    let g = von(s, nr)?;
    c.check(t.is_some() && g.zustand == Zustand::Heim, || format!("auf dem Heimweg: {:?}, {:.2}", g.zustand, g.signal));
    s.panzer_zuruecksetzen();
    lauf(s, 5, &NICHTS);
    c.check(s.drohnen.geraete.iter().all(|g| g.zustand == Zustand::Da) && s.drohnen.steuert.is_none(), || String::from("R stellt nicht alle zurück"));
    Ok(())
}

fn hindernis(c: &mut Ctx, s: &mut Spiel) -> Result<(), String> {
    let nr = nr_von(s, 0)?;
    // ---- a wall: the first thing in its way at five metres' height, looked for all round
    starten(s, nr)?;
    let o = von(s, nr)?.stand.pos + Vec3::Y * 5.0;
    lauf(s, 60, &Eingabe { bremse: true, ..NICHTS });
    mit(s, nr)?.ort = o;
    let f = Filter::mask(game2_core::welt::EBENE_WELT);
    let wand = (0..72).filter_map(|k| {
        let w = k as f64 * 5.0 * GRAD;
        let (sn, cs) = physics::math::sincos(w);
        s.sim.world().ray_cast(o, Vec3::new(sn, 0.0, cs), 160.0, &f).filter(|(_, h)| h.t > 12.0 && h.normal.y.abs() < 0.1).map(|(_, h)| (w, h.t))
    }).min_by(|a, b| a.1.total_cmp(&b.1));
    let Some((w, weit)) = wand else { return Err(String::from("keine Wand in der Nähe des Platzes")) };
    let g = mit(s, nr)?;
    // (it still climbs from its start: it would go over the wall)
    (g.kurs, g.blick, g.v) = (w, [w, 0.0], Vec3::ZERO);
    let mut nah = f64::INFINITY;
    for _ in 0..900 {
        s.tick(&Eingabe { vor: 1.0, ..NICHTS });
        let g = von(s, nr)?;
        nah = nah.min(weit - flach(g.ort, o));
    }
    let g = von(s, nr)?;
    c.check(g.zustand == Zustand::Fliegt && nah > g.art().halb && g.schnell() < 1.0, || format!("vor der Wand in {weit:.0} m: {:?}, {nah:.2} m davor, {:.1} m/s, {:.1} m höher", g.zustand, g.schnell(), g.ort.y - o.y));
    s.panzer_zuruecksetzen();
    lauf(s, 5, &NICHTS);
    Ok(())
}

fn verloren(c: &mut Ctx, s: &mut Spiel) -> Result<(), String> {
    let nr = nr_von(s, 2)?;
    starten(s, nr)?;
    lauf(s, 600, &NICHTS);
    s.drohne_abschiessen(nr);
    lauf(s, 2, &NICHTS);
    c.check(von(s, nr)?.zustand == Zustand::Stuerzt, || format!("getroffen: {:?}", s.drohnen.geraete.iter().find(|g| g.nr == nr).map(|g| g.zustand)));
    let t = bis(s, 25.0, &NICHTS, |s| von(s, nr).is_ok_and(|g| g.zustand == Zustand::Wrack));
    let g = von(s, nr)?;
    c.check(t.is_some() && (g.ort.y - boden(s, g.ort)).abs() < 0.5, || format!("sie fällt nicht auf den Boden: {:?} {:.1} m", g.zustand, g.ort.y - boden(s, g.ort)));
    lauf(s, 120, &NICHTS);
    c.check(s.drohnen.steuert.is_none(), || String::from("er hält die Steuerung einer verlorenen Drohne"));
    s.benutzen(&format!("drohne:{nr}"));
    lauf(s, (AUFBAU / DT) as u32 + 5, &NICHTS);
    c.check(von(s, nr)?.zustand == Zustand::Da, || String::from("am Flugplatz liegt keine neue auf dem Ständer"));
    Ok(())
}

/// out of its box on the yard: it flies as those on the airfield do
fn kiste_fliegt(c: &mut Ctx, s: &mut Spiel) -> Result<(), String> {
    let n = kiste(s, "mavic_3");
    hin(s, 0.0, 790.0, 0.0);
    c.check(nimm(s, n), || String::from("die Kiste der Mavic nicht genommen"));
    lauf(s, 40, &NICHTS);
    let p = s.figur.position + Vec3::new(0.0, 0.0, -2.5);
    c.check(s.drohne_aufstellen(Iso::new(Vec3::new(p.x, boden(s, p), p.z), Quat::from_axis_angle(Vec3::Y, 0.4))), || String::from("nicht aufgestellt"));
    let nr = s.drohnen.geraete.iter().find(|g| g.platz == Platzart::Kiste(n)).map(|g| g.nr).ok_or("ohne Drohne aufgestellt")?;
    lauf(s, 20, &NICHTS);
    starten(s, nr)?;
    lauf(s, 200, &Eingabe { bremse: true, ..NICHTS });
    s.tick(&Eingabe { benutzen: true, ..NICHTS });
    s.benutzen(&format!("kistenplatz:{n}"));
    lauf(s, (AUFBAU / DT) as u32 + 5, &NICHTS);
    c.check(s.drohnen.aufgestellt(n).is_some() && von(s, nr)?.zustand == Zustand::Fliegt, || String::from("eingepackt, während sie fliegt"));
    // ---- shot down: packed the box is empty; at the shelf it is changed
    s.drohne_abschiessen(nr);
    c.check(bis(s, 25.0, &NICHTS, |s| von(s, nr).is_ok_and(|g| g.zustand == Zustand::Wrack)).is_some() && s.drohnen.leer.contains(&n), || String::from("abgestürzt ist ihre Kiste nicht leer"));
    s.benutzen(&format!("kistenplatz:{n}"));
    lauf(s, (AUFBAU / DT) as u32 + 5, &NICHTS);
    c.check(s.drohnen.traegt == Some(n) && s.drohnen.geraete.len() == ARTEN.len(), || format!("die leere Kiste nicht in den Händen; {} Drohnen", s.drohnen.geraete.len()));
    s.tick(&Eingabe { feuer: true, ..NICHTS });
    c.check(s.drohnen.vorschau.is_none(), || String::from("eine leere Kiste lässt sich aufstellen"));
    hin(s, REGAL[0], REGAL[1] + 1.2, 0.0);
    s.tick(&Eingabe { benutzen: true, ..NICHTS });
    c.check(!s.drohnen.leer.contains(&n) && s.drohnen.traegt == Some(n), || {
        let d = s.figur.position - Vec3::new(REGAL[0], s.figur.position.y, REGAL[1]);
        format!("am Regal nicht getauscht: leer {}, in der Hand {:?}, {:.1} / {:.1} m vor dem Regal, {:?}", s.drohnen.leer.contains(&n), s.drohnen.traegt, d.x, d.z, s.meldung.as_ref().map(|m| &m.text))
    });
    s.kiste_abstellen(true);
    Ok(())
}

fn gleich(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let weg = || -> Result<Vec<[u64; 3]>, String> {
        let mut s = spiel(g, |_| false)?;
        let mut out = Vec::new();
        for art in [0, 6] {
            let nr = nr_von(&s, art)?;
            starten(&mut s, nr)?;
            for k in 0..900u32 {
                s.tick(&Eingabe { vor: if k < 400 { 1.0 } else { 0.0 }, seite: if k % 300 < 90 { -1.0 } else { 0.0 }, blick_x: 0.003, bremse: k < 200, ..NICHTS });
            }
            s.drohne_loslassen();
            lauf(&mut s, 200, &NICHTS);
            out.extend(s.drohnen.geraete.iter().map(|g| [g.ort.x.to_bits(), g.ort.y.to_bits(), g.ort.z.to_bits()]));
        }
        Ok(out)
    };
    let (a, b) = (weg()?, weg()?);
    c.check(a == b, || String::from("zweimal derselbe Flug endet an verschiedenen Orten"));
    Ok(())
}

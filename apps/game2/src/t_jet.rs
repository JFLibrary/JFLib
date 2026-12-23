// t_jet -- (Munster) game2 --test jet: the aircraft with fixed wings, flown by the game's own input, on a wide plain and on the training area
//
//   zahlen      its files can be read; engines, wings, surfaces are there; what hangs under it fits its weapons
//   rollen      it stands level and still; it taxis, steers both ways, brakes
//   start       its run with and without the afterburner; it lifts its nose only when the mark is up
//   steigen     how it climbs, how fast it gets low and high, dry and with the afterburner; no higher than it may
//   kurve       a turn of 90 and of 180 degrees: how long, how many g; level again after it; a roll by the keys
//   abriss      without push and the nose up it slows, sinks, keeps its angle; with push and the nose down it flies again; straight up as well
//   landung     down the glide path with the help and without: how hard, how far it rolls with the parachute and without; out of it
//   waffen      the gun, the missiles against what flies and what drives, the bomb; the lorry fills it up; flares take a missile off it
//   schaden     on one engine, with a torn wing, without any engine; a fire
//   ausstieg    the seat: the key twice; the parachute; the jet meets the ground without him; into the ground: he is out by himself
//   platz       on the training area: from its place over the taxiway to the runway, up, round, down again, back; the runway is level, its way in free
//   rand        the edge of the air turns it back, gently; the land beyond; the woods there
//   flak        the radar's guns see it and fire
//   schweben    (the F-35B) out of its flight to a stand in the air, about, down onto its wheels, straight up again and away; the others do not

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::{Art, Bauart, Teil};
use game2_core::fracht::{Grund, Laderaum};
use game2_core::flugplatz::{self, BAHN_X, BAHN_Z, LUFTRAUM, PLATZ_Y, STAND};
use game2_core::jet::Jet;
use game2_core::munster::Gelaende;
use game2_core::panzer::VORN;
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use game2_core::waffen::Sucht;
use game2_core::welt;
use physics::math::{atan2, sincos, sqrt};
use physics::{Iso, Quat, Vec3};

use crate::t_panzer::{lage, lauf, neigung, p, GRAD};
use crate::Ctx;

/// where the plain is, half its side
pub const XJ: f64 = 60_000.0;
const WEIT: f64 = 24_000.0;

pub fn run(c: &mut Ctx) {
    let mut alle = || -> Result<(), String> {
        // (one that cannot be read leaves them all away: which one, why)
        for art in Art::ALLE {
            Bauart::lesen(art).map_err(|e| format!("{}: {e}", art.name()))?;
        }
        // (the C-5 has a group of its own: t_c5.rs; --art NAME: only that one)
        for art in Art::ALLE.into_iter().filter(|a| a.jet().is_some() && *a != Art::C5 && crate::arg("--art").is_none_or(|n| n == a.datei())) {
            let b = Bauart::lesen(art)?;
            zahlen(c, &b);
            rollen(c, art)?;
            // (their flight, their cabin: t_pegasus.rs, t_awacs.rs)
            if matches!(art, Art::Pegasus | Art::E3A) {
                continue;
            }
            if let Some(raum) = art.laderaum() {
                transporter(c, art)?;
                verladen(c, art, raum)?;
                ladetest(c, art, raum)?;
                flugwerte(c, art)?;
                continue;
            }
            start(c, art)?;
            steigen(c, art)?;
            kurve(c, art)?;
            abriss(c, art)?;
            landung(c, art)?;
            waffen(c, art)?;
            schaden(c, art)?;
            ausstieg(c, art)?;
            flak(c, art)?;
            schweben(c, art)?;
            let g = crate::app::munster_gelaende();
            platz(c, art, &g)?;
            rand(c, art, &g)?;
        }
        nebeneinander(c)?;
        ausstoss(c)?;
        heck(c)
    };
    if let Err(e) = alle() {
        c.check(false, || e);
    }
}

pub fn zahlen(c: &mut Ctx, b: &Bauart) {
    let n = b.art.name();
    let Some(t) = b.luft.as_ref().and_then(|f| f.jet.as_ref()) else {
        c.check(false, || format!("{n}: JET fehlt in seinen Maßen"));
        return;
    };
    for (was, zahl) in [(Teil::Motor, t.duesen.len()), (Teil::Fluegel, 2), (Teil::Ruder, 1), (Teil::Tank, 1), (Teil::Cockpit, 1), (Teil::Geschuetz, 1)] {
        if was == Teil::Geschuetz && b.w.waffen.is_empty() { continue; }
        let da = b.module.iter().filter(|m| m.teil == was).count();
        c.check(da >= zahl, || format!("{n}: {da} mal {was:?}"));
    }
    for (k, w) in b.w.waffen.iter().enumerate().filter(|(_, w)| !w.rohrwaffe()) {
        let da = t.lasten.iter().filter(|l| l.waffe == k).count();
        c.check(da == w.vorrat as usize && w.magazin == w.vorrat, || format!("{n}: {da} mal {}, {} an Bord", w.name, w.vorrat));
    }
    c.check(b.gelenke.len() <= game2_core::panzer::GELENKE, || format!("{n}: {} Gelenke", b.gelenke.len()));
}

/// a wide plain with the jet on it facing -z, the player in it
pub(crate) fn ebene(art: Art) -> Result<Spiel, String> {
    let mut s = crate::t_spiel::nachbau_spiel()?;
    welt::kiste(&mut s.sim, Vec3::new(XJ - WEIT, -1.0, -WEIT), Vec3::new(XJ + WEIT, 0.0, WEIT));
    let o = (Vec3::new(XJ, 0.0, 0.0), 0.0);
    s.panzer_dazu(art, o, o);
    // (blue, whoever built it: as on the training area)
    if let Some(g) = s.gefecht.as_mut() {
        g.partei(0);
    }
    lauf(&mut s, 60, &Eingabe::default());
    s.benutzen("panzer:0");
    lauf(&mut s, 60 * 6, &Eingabe::default());
    Ok(s)
}

pub(crate) fn j(s: &Spiel) -> &Jet {
    p(s).jet().unwrap_or_else(|| unreachable!())
}

pub(crate) fn mit(s: &mut Spiel, f: impl FnOnce(&mut Jet)) {
    let n = s.gefecht.as_ref().map_or(0, |g| g.mein);
    if let Some(j) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(n)).and_then(|p| p.flug.as_mut()).and_then(|f| f.jet.as_mut()) {
        f(j);
    }
}

/// the mark: so many degrees to the right of north, up
fn richtung(kurs: f64, hoch: f64) -> Vec3 {
    let ((s, c), (sh, ch)) = (sincos(kurs * GRAD), sincos(hoch * GRAD));
    Vec3::new(s * ch, sh, -c * ch)
}

pub(crate) fn zeigen(s: &mut Spiel, kurs: f64, hoch: f64) {
    let d = richtung(kurs, hoch);
    mit(s, |j| {
        j.ziel = d;
        j.oben = Vec3::Y;
    });
}

pub(crate) fn v(s: &Spiel) -> Vec3 {
    s.sim.velocity(p(s).koerper).map_or(Vec3::ZERO, |v| v.0)
}

/// its nose: degrees to the right of north, up; its bank (degrees, to the right)
pub(crate) fn haltung(l: &Iso) -> [f64; 3] {
    let f = l.rot.rotate(Vec3::new(0.0, 0.0, 1.0));
    let u = l.rot.rotate(Vec3::Y);
    let flach = Vec3::new(f.x, 0.0, f.z).normalize_or_zero();
    let rechts = flach.cross(Vec3::Y);
    [atan2(f.x, -f.z) / GRAD, atan2(f.y, sqrt(f.x * f.x + f.z * f.z)) / GRAD, atan2(u.dot(rechts), u.y) / GRAD]
}

/// it flies north at a height and a speed, its throttle there
pub(crate) fn oben(art: Art, h: f64, tempo: f64, hebel: f64) -> Result<Spiel, String> {
    let mut s = ebene(art)?;
    let (k, m) = (p(&s).koerper, p(&s).bau.mitte);
    let rot = Quat::from_axis_angle(Vec3::Y, core::f64::consts::PI);
    s.sim.set_iso(k, Iso::new(Vec3::new(XJ, h, 8000.0) + rot.rotate(m), rot));
    s.sim.set_velocity(k, Vec3::new(0.0, 0.0, -tempo), Vec3::ZERO);
    mit(&mut s, |j| {
        (j.hebel, j.fahrwerk, j.unten, j.boden) = (hebel, 0.0, false, false);
        (j.gas, j.nb) = ([hebel.min(1.0); 2], [((hebel - 1.0) / 0.4).max(0.0); 2]);
    });
    if let Some(f) = s.gefecht.as_mut().and_then(|g| g.panzer[0].flug.as_mut()) {
        (f.luft, f.dreht) = (true, 1.0);
    }
    zeigen(&mut s, 0.0, 0.0);
    s.tick(&Eingabe::default());
    Ok(s)
}

pub(crate) const NICHTS: Eingabe = Eingabe { vor: 0.0, seite: 0.0, laufen: false, blick_x: 0.0, blick_y: 0.0, umsehen: false, zoom: 0.0, benutzen: false, antwort: None, weiter: false, bremse: false, springen: false, hupe: false, bank: LEERE_BANK, feuer: false, mg: false, platz: None, gefecht: false, zuruecksetzen: false, wechsel: 0, halten: false, waffe: None, auf: false, sinken: false, nebel: false, arbeit: false, kuppeln: false, schnur: false, nachladen: false, ducken: false, hinlegen: false, fernglas: false, kran: [0.0; 2] };
const LEERE_BANK: game2_core::reparatur::Bankeingabe = game2_core::reparatur::Bankeingabe { zeiger: None, weiter: 0, werkzeug: None, tun: false, schublade: false, aufziehen: false, drehen: [0.0; 2], verlassen: false };

fn rollen(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let mut s = ebene(art)?;
    let l = lage(&s);
    c.check(l.pos.y.abs() < 0.06 && neigung(&l) < 1.5, || format!("{n}: es steht auf {:.3} m, {:.1} Grad schief", l.pos.y, neigung(&l)));
    c.check(v(&s).length() < 0.2 && j(&s).boden, || format!("{n}: es rollt von selbst: {:.2} m/s", v(&s).length()));
    // off with a little push, then to the left by the key
    for _ in 0..60 * 12 {
        let e = Eingabe { vor: if j(&s).hebel < 0.35 { 1.0 } else { 0.0 }, ..NICHTS };
        s.tick(&e);
        if v(&s).length() > 9.0 {
            break;
        }
    }
    let t = v(&s).length();
    c.check(t > 6.0 && t < 16.0, || format!("{n}: nach dem Anrollen {t:.1} m/s"));
    let k0 = haltung(&lage(&s))[0];
    lauf(&mut s, 60 * 3, &Eingabe { seite: -1.0, ..NICHTS });
    let d = game::camera::wrap_angle((haltung(&lage(&s))[0] - k0) * GRAD) / GRAD;
    c.check(d < -40.0, || format!("{n}: nach links lenkt es {d:.0} Grad in 3 s"));
    let k0 = haltung(&lage(&s))[0];
    lauf(&mut s, 60 * 3, &Eingabe { seite: 1.0, ..NICHTS });
    let d2 = game::camera::wrap_angle((haltung(&lage(&s))[0] - k0) * GRAD) / GRAD;
    c.check(d2 > 28.0, || format!("{n}: nach rechts lenkt es {d2:.0} Grad in 3 s"));
    c.check(neigung(&lage(&s)) < 4.0, || format!("{n}: es legt sich beim Rollen {:.1} Grad auf die Seite", neigung(&lage(&s))));
    let mut k = 0;
    while v(&s).length() > 0.3 && k < 60 * 20 {
        s.tick(&Eingabe { vor: -1.0, bremse: true, ..NICHTS });
        k += 1;
    }
    c.check(k < 60 * 10, || format!("{n}: es bremst in {:.1} s", k as f64 * DT));
    lauf(&mut s, 60 * 4, &NICHTS);
    c.check(v(&s).length() < 0.1, || format!("{n}: gebremst rollt es weiter: {:.2} m/s", v(&s).length()));
    c.note(&format!("{n}: rollt mit {t:.0} m/s, lenkt {:.0} und {:.0} Grad in 3 s, steht nach {:.1} s", d, d2, k as f64 * DT));
    c.check(s.panzer_aussteigen() && s.modus == Modus::ZuFuss, || format!("{n}: am Boden kann man nicht aussteigen"));
    Ok(())
}

/// full push from a stand -> the run, the speed it left the ground with, the seconds
pub(crate) fn anlauf(s: &mut Spiel, nb: bool) -> (f64, f64, f64) {
    let o = lage(s).pos;
    let (mut k, mut weg, mut tempo) = (0, 0.0, 0.0);
    while k < 60 * 60 {
        let h = if nb { 1.4 } else { 1.0 };
        let e = Eingabe { vor: if j(s).hebel < h - 1e-9 { 1.0 } else { 0.0 }, ..NICHTS };
        if v(s).length() > 60.0 {
            zeigen(s, 0.0, 8.0);
        }
        s.tick(&e);
        k += 1;
        if !j(s).boden && p(s).flug.as_ref().is_some_and(|f| f.ueber > 0.5) {
            (weg, tempo) = ((lage(s).pos - o).length(), v(s).length());
            break;
        }
    }
    (weg, tempo, k as f64 * DT)
}

/// Same apron manoeuvre with wheels, tracks and vehicles over the limits of the hold: these stay outside, their driver reads why.
fn ladetest(c: &mut Ctx, trager: Art, raum: &Laderaum) -> Result<(), String> {
    let n = trager.name();
    let klein = trager != Art::A400M;
    let alle: &[(Art, Option<&str>)] = match trager {
        Art::A400M => &[(Art::Hmmwv, None), (Art::LkwHx, None), (Art::Boxer, None), (Art::Bmp3, None), (Art::Bradley, None), (Art::Sherman, None), (Art::Leopard, Some("Schwer"))],
        Art::Il76 => &[(Art::Hmmwv, None), (Art::Boxer, None), (Art::Bmp2, None), (Art::Sherman, None), (Art::LkwHx, Some("Hoch")), (Art::Bmp3, Some("Breit")), (Art::Leopard, Some("Schwer"))],
        // (its roof is too low for all of them but the pickups)
        Art::An26 => &[(Art::PickupDoppel, None), (Art::Jeep, Some("Hoch")), (Art::Hmmwv, Some("Hoch")), (Art::LkwHx, Some("Schwer"))],
        Art::C130J => &[(Art::Jeep, None), (Art::Hmmwv, None), (Art::LkwHx, Some("Schwer")), (Art::Boxer, Some("Schwer")), (Art::Bmp3, Some("Breit")), (Art::Leopard, Some("Schwer"))],
        _ => &[(Art::Jeep, None), (Art::Hmmwv, None), (Art::LkwHx, Some("Schwer")), (Art::Boxer, Some("Schwer")), (Art::Bmp3, Some("Schwer")), (Art::Leopard, Some("Schwer"))],
    };
    for &(art, zu) in alle {
        let mut s = ebene(trager)?;
        let t = lage(&s);
        let o = (Vec3::new(XJ, 0.05, 21.0), 0.0);
        s.panzer_dazu(art, o, o);
        s.tick(&Eingabe { auf: true, ..NICHTS });
        lauf(&mut s, 340, &NICHTS);
        s.tick(&Eingabe { wechsel: 1, ..NICHTS });
        for _ in 0..800 {
            if t.inverse_transform_point(lage(&s).pos).z > 0.0 { break; }
            s.tick(&Eingabe { vor: 1.0, ..NICHTS });
        }
        lauf(&mut s, 90, &Eingabe { bremse: true, ..NICHTS });
        let hier = t.inverse_transform_point(lage(&s).pos);
        let ok = s.gefecht.as_ref().and_then(|g| g.ladewechsel(&s.sim)) == Some(0);
        c.note(&format!("{n}: {} bei {:.2}/{:.2}/{:.2}, bereit {ok}", art.name(), hier.x, hier.y, hier.z));
        let grund = s.gefecht.as_ref().and_then(|g| g.zu_gross(&s.sim)).map(|(k, g)| (k, format!("{g:?}")));
        if let Some(zu) = zu {
            c.check(!ok && hier.z < if klein { raum.heck - 4.0 } else { -13.5 }, || format!("{n}: {} kommt hinein, bei {:.1}", art.name(), hier.z));
            c.check(grund.as_ref().is_some_and(|(k, g)| *k == 0 && g.starts_with(zu)), || format!("{n}: warum {} draußen bleibt: {grund:?} statt {zu}", art.name()));
            // (and what its driver would read were it as light as that)
            let mut leicht = (*p(&s).bau).clone();
            leicht.w.masse = 0.5 * raum.nutzlast;
            let zweiter = raum.grund(&leicht, 0.0);
            c.check(!klein || matches!(zweiter, Some(Grund::Breit(..) | Grund::Hoch(..))), || format!("{n}: {} wäre es leichter: {zweiter:?}", art.name()));
            c.check(crate::panzer_hud::laden(&s).map(|g| crate::hud::satz(&g, false)).is_some_and(|z| z.contains(&crate::texte::t(n)) && !z.contains("{}")), || format!("{n}: der Hinweis für {}: {:?}", art.name(), crate::panzer_hud::laden(&s)));
            continue;
        }
        c.check(grund.is_none(), || format!("{n}: {} passt hinein und liest {grund:?}", art.name()));
        c.check(ok, || format!("{n}: {} bleibt bei {hier:?} hängen", art.name()));
        if !ok { continue; }
        s.tick(&Eingabe { kuppeln: true, ..NICHTS });
        c.check(p(&s).zuladung == art.werte().masse, || format!("{n}: {} fehlt", art.name()));
        s.tick(&Eingabe { kuppeln: true, ..NICHTS });
        lauf(&mut s, 780, &Eingabe { vor: -1.0, ..NICHTS });
        let ab = t.inverse_transform_point(lage(&s).pos);
        c.check(ab.z < -18.0 && ab.y.abs() < 0.35, || format!("{n}: {} beim Ausladen {ab:?}", art.name()));
    }
    // Which of all the kinds may go in at all.
    let mut hinein = Vec::new();
    for art in Art::ALLE {
        let b = game2_core::bauart::Bauart::lesen(art).map_err(|e| format!("{}: {e}", art.name()))?;
        if raum.passt(&b) { hinein.push(art); }
    }
    c.note(&format!("{n}: hinein passen {:?}", hinein.iter().map(|a| a.name()).collect::<Vec<_>>()));
    if trager == Art::An26 {
        c.check(hinein == [Art::PickupDoppel, Art::PickupEinzel], || format!("{n}: hinein passen {:?}", hinein.iter().map(|a| a.name()).collect::<Vec<_>>()));
        return Ok(());
    }
    c.check(if trager == Art::Il76 { hinein.contains(&Art::Jeep) && hinein.contains(&Art::Boxer) && !hinein.contains(&Art::LkwHx) && !hinein.contains(&Art::Leopard) } else if klein { hinein.contains(&Art::Jeep) && hinein.contains(&Art::Hmmwv) && !hinein.contains(&Art::Bmp2) && !hinein.contains(&Art::Boxer) } else { hinein.contains(&Art::Boxer) && !hinein.contains(&Art::Leopard) }, || format!("{n}: was hineinpasst: {hinein:?}"));
    // Two vehicles share a deck. Unloading begins at the tail.
    let mut s = ebene(trager)?;
    let t = lage(&s);
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 340, &NICHTS);
    for (i, art, z) in [(1, Art::Jeep, if klein { raum.schott - 4.5 } else { 4.0 }), (2, Art::Hmmwv, if klein { raum.heck + 2.7 } else { -3.2 })] {
        let o = (Vec3::new(XJ, 0.05, 21.0), 0.0);
        s.panzer_dazu(art, o, o);
        s.benutzen(&format!("panzer:{i}"));
        for _ in 0..800 {
            if t.inverse_transform_point(lage(&s).pos).z > z { break; }
            s.tick(&Eingabe { vor: 1.0, ..NICHTS });
        }
        lauf(&mut s, 60, &Eingabe { bremse: true, ..NICHTS });
        s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    }
    c.check(p(&s).zuladung == 7050.0 && s.gefecht.as_ref().and_then(|g| g.ladewechsel(&s.sim)) == Some(2), || format!("{n}: zwei Fahrzeuge, {} kg", p(&s).zuladung));
    if klein {
        // (what is in there counts: two are no hindrance, a third one as heavy as the rest allows would be too much)
        let bau = s.gefecht.as_ref().map(|g| g.panzer[2].bau.clone()).ok_or("gefecht")?;
        c.check(raum.grund(&bau, 7050.0).is_none() && matches!(raum.grund(&bau, raum.nutzlast - 4600.0), Some(Grund::Voll(_, frei)) if frei == 4600.0), || format!("{n}: Ladung wird nicht zusammengezählt"));
    }
    s.panzer_zuruecksetzen();
    c.check(s.gefecht.as_ref().is_some_and(|g| g.panzer.iter().all(|p| p.zuladung == 0.0)), || format!("{n}: Ladung nach R"));
    Ok(())
}

/// The C-160's way out in the air: the ramp stands level (`zu` of its way `weg`), the tail door open, the side doors shut.  Every kind that goes in
/// rolls straight out over the ramp's edge, on a platform 0.1 m wider on each side: under the door, between the edges of the opening.  The points
/// are the model's (c160_form.jfs); the joints turn them as the game does.
fn ausstoss(c: &mut Ctx) -> Result<(), String> {
    let (n, raum) = (Art::C160.name(), Art::C160.laderaum().ok_or("C-160 ohne Laderaum")?);
    let b = Bauart::lesen(Art::C160)?;
    let dreh = |name: &str, teil: f64, p: Vec3| {
        let g = b.gelenke.iter().find(|g| g.name == name).ok_or(format!("{name} fehlt"))?;
        Ok::<Vec3, String>(g.ort + Quat::from_axis_angle(g.achse, g.von + teil * (g.bis - g.von)).rotate(p - g.ort))
    };
    // the deck's end, 4.2 m behind the hinge, closed 14 degrees up
    let (si, co) = sincos(14.0_f64.to_radians());
    let ende = dreh("rampe", 14.0 / 29.9, Vec3::new(0.0, raum.boden + 4.2 * si, raum.heck - 4.2 * co))?;
    c.check((ende.y - raum.boden).abs() < 0.01 && (ende.z - raum.heck + 4.2).abs() < 0.01, || format!("{n}: eben endet die Rampe bei {ende:?}"));
    let (vorn, hinten) = (dreh("hecktor", 1.0, Vec3::new(0.0, 2.157, -10.03))?, dreh("hecktor", 1.0, Vec3::new(0.0, 3.124, -14.37))?);
    let tor = |z: f64| vorn.y + (hinten.y - vorn.y) * (z - vorn.z) / (hinten.z - vorn.z);
    // (half its width between the edges)
    let weit = |z: f64| if z > -12.2 { 1.59 + 0.10 * (z + 10.0) } else { 1.37 + 0.141 * (z + 12.2) };
    // (the rule's own limit, whatever kinds there are)
    let grenze = tor(ende.z - 1.0 - 0.9) - raum.boden - raum.hoch_abwurf;
    c.check(grenze > 0.1, || format!("{n}: was gerade noch fallen darf, streift das Tor: {grenze:.2} m"));
    let mut arten = 0;
    for w in Bauart::alle()?.iter().filter(|w| raum.passt(w)) {
        arten += 1;
        let hoch = raum.boden + (w.mitte.y + w.halb.y).max(w.dach + w.turm_mitte.y + w.turm_halb.y);
        // (level until its middle is over the edge, and as good as level a metre further; what is highest stands within 0.9 m of the middle)
        let luft = tor(ende.z - 1.0 - 0.9) - hoch;
        let seite = weit(ende.z - 0.5 - w.halb.z + w.mitte.z) - w.halb.x - 0.1;
        c.note(&format!("{n}: {} rollt hinaus, {luft:.2} m unter dem Tor, {seite:.2} m neben der Plattform", w.art.name()));
        // (what is carried only and unloaded on the ground, over the lowered ramp, never passes under it like this)
        c.check(luft > 0.1 || !raum.faellt_frei(w), || format!("{n}: {} streift das Tor: {luft:.2} m", w.art.name()));
        // (what is too wide back there is carried, not dropped, and a floating bridge's link; so is what is too tall for the roof that falls behind it: t_abwurf.rs measures that)
        let unter = raum.rumpf_abwurf.is_none_or(|[oben, je]| w.mitte.y + w.halb.y <= oben - je * w.halb.z);
        c.check((seite > 0.03 && unter && w.ponton.is_none()) == raum.faellt_frei(w), || format!("{n}: {} neben der Kante der Öffnung {seite:.2} m, niedrig genug: {unter}, fällt frei: {}", w.art.name(), raum.faellt_frei(w)));
    }
    c.check(arten >= 2, || format!("{n}: {arten} Arten passen hinein"));
    Ok(())
}

/// Both transports side by side, a vehicle in each: what is tied down in one is no matter of the other's.
fn nebeneinander(c: &mut Ctx) -> Result<(), String> {
    let mut s = ebene(Art::A400M)?;
    let platz = |x: f64, z: f64| (Vec3::new(XJ + x, 0.05, z), 0.0);
    for (art, x, z) in [(Art::C160, 46.0, 0.0), (Art::Jeep, 0.0, 21.0), (Art::Hmmwv, 46.0, 21.0)] {
        s.panzer_dazu(art, platz(x, z), platz(x, z));
    }
    lauf(&mut s, 60, &NICHTS);
    let nr = |g: &game2_core::gefecht::Gefecht, k: usize| g.panzer[k].bau.art.name();
    let steht = |s: &Spiel, k: usize| s.gefecht.as_ref().map_or(Iso::IDENTITY, |g| g.panzer[k].lage(&s.sim));
    for k in [0, 1] {
        s.benutzen(&format!("panzer:{k}"));
        s.tick(&Eingabe { auf: true, ..NICHTS });
        lauf(&mut s, 340, &NICHTS);
    }
    for (trager, wagen) in [(0, 2), (1, 3)] {
        let t = steht(&s, trager);
        s.benutzen(&format!("panzer:{wagen}"));
        for _ in 0..800 {
            if t.inverse_transform_point(lage(&s).pos).z > -1.0 { break; }
            s.tick(&Eingabe { vor: 1.0, ..NICHTS });
        }
        lauf(&mut s, 90, &Eingabe { bremse: true, ..NICHTS });
        let da = s.gefecht.as_ref().and_then(|g| g.ladewechsel(&s.sim));
        c.check(da == Some(trager), || format!("zwei Transporter: Fahrzeug {wagen} steht in {da:?} statt in {trager}"));
        s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    }
    let g = s.gefecht.as_ref().ok_or("gefecht")?;
    let (a, b) = (g.panzer[0].zuladung, g.panzer[1].zuladung);
    c.check(a == Art::Jeep.werte().masse && b == Art::Hmmwv.werte().masse, || format!("zwei Transporter: {a} kg in der {}, {b} kg in der {}", nr(g, 0), nr(g, 1)));
    // the small one closes and leaves; the other's Wolf stays where it is, its own HMMWV comes along
    let (wolf, hummer) = (steht(&s, 2), steht(&s, 1).inv_mul(&steht(&s, 3)));
    s.benutzen("panzer:1");
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 350, &NICHTS);
    let (weg, _, _) = anlauf(&mut s, false);
    lauf(&mut s, 240, &NICHTS);
    let (wolf2, hummer2) = (steht(&s, 2), steht(&s, 1).inv_mul(&steht(&s, 3)));
    c.check(weg > 0.0 && !j(&s).boden && (hummer2.pos - hummer.pos).length() < 0.001, || format!("zwei Transporter: die C-160 startet nach {weg:.0} m, ihr HMMWV {:.3} m verrutscht", (hummer2.pos - hummer.pos).length()));
    c.check((wolf2.pos - wolf.pos).length() < 0.02, || format!("zwei Transporter: der Wolf in der A400M {:.2} m weiter", (wolf2.pos - wolf.pos).length()));
    c.note(&format!("zwei Transporter: {a:.0} kg und {b:.0} kg, die C-160 hebt nach {weg:.0} m ab"));
    Ok(())
}

/// It burns out and bursts: the tail that breaks off comes to rest on the ground, as its wreck's model has it lying, not in it.
fn heck(c: &mut Ctx) -> Result<(), String> {
    let mut s = ebene(Art::C160)?;
    if let Some(g) = s.gefecht.as_mut() {
        g.beenden(&mut s.sim, 0, game2_core::panzer::Ende::Ausgebrannt, true);
    }
    lauf(&mut s, 60 * 20, &NICHTS);
    let ab = p(&s).stand(&s.sim).turm_ab.ok_or_else(|| format!("C-160: ihr Heck reißt nicht ab: {:?}", p(&s).schaden.ende))?;
    // (where the tail lies in the model of the wreck, measured there: not what the game was told)
    let (mitte, h) = (Vec3::new(1.35, 1.29, -17.10), Vec3::new(1.60, 1.50, 4.40));
    let tief = (0..8).map(|k| {
        let seite = |b: usize| if k >> b & 1 == 0 { 1.0 } else { -1.0 };
        ab.transform_point(mitte + Vec3::new(seite(0) * h.x, seite(1) * h.y, seite(2) * h.z) * 0.88).y
    }).fold(f64::MAX, f64::min);
    c.check(tief > -0.15 && tief < 0.25, || format!("C-160: das abgerissene Heck liegt {tief:.2} m über dem Boden"));
    c.note(&format!("C-160: ausgebrannt, ihr Heck bei {:.1?}, sein tiefster Punkt {tief:.2} m über dem Boden", ab.transform_point(mitte)));
    Ok(())
}

/// How fast it is, how it climbs and flies on with one side's engine dead, without any.
fn flugwerte(c: &mut Ctx, art: Art) -> Result<(), String> {
    let (n, klein) = (art.name(), matches!(art, Art::C160 | Art::An26));
    let mut s = oben(art, 300.0, if klein { 130.0 } else { 160.0 }, 1.0)?;
    lauf(&mut s, 60 * 60, &NICHTS);
    let tempo = v(&s).length();
    let (von, bis) = match art { Art::C160 => (130.0, 144.0), Art::An26 => (132.0, 152.0), Art::C130J => (165.0, 192.0), _ => (150.0, 230.0) };
    c.check(tempo > von && tempo < bis && (lage(&s).pos.y - 300.0).abs() < 40.0, || format!("{n}: {:.0} km/h auf {:.0} m", tempo * 3.6, lage(&s).pos.y));
    // the left side's engines die one after the other: its propellers stop one by one, the others turn on
    let prop: Vec<usize> = p(&s).bau.gelenke.iter().enumerate().filter(|(_, g)| g.name.starts_with("propeller ")).map(|(k, _)| k).collect();
    let je = prop.len() / 2;
    for aus in 1..=je {
        let k = core::cell::Cell::new(0);
        kaputt(&mut s, |t, x| { let hin = t == Teil::Motor && x > 0.0; k.set(k.get() + usize::from(hin)); hin && k.get() <= aus }, 0.0);
        let vorher = p(&s).gelenke.clone();
        s.tick(&NICHTS);
        let steht = prop.iter().filter(|&&k| vorher[k] == p(&s).gelenke[k]).count();
        c.check(steht == aus, || format!("{n}: {aus} Triebwerke aus, {steht} Propeller stehen"));
    }
    lauf(&mut s, 60 * 40, &NICHTS);
    let halb = v(&s).length();
    c.check(halb > if klein { 85.0 } else { 100.0 } && halb < 0.95 * tempo && lage(&s).pos.y > 250.0, || format!("{n}: halber Schub: {:.0} km/h auf {:.0} m", halb * 3.6, lage(&s).pos.y));
    // the climb with everything
    let mut s = oben(art, 200.0, if klein { 80.0 } else { 100.0 }, 1.0)?;
    zeigen(&mut s, 0.0, 5.0);
    lauf(&mut s, 60 * 30, &NICHTS);
    let steigt = (lage(&s).pos.y - 200.0) / 30.0;
    c.check(steigt > 5.0 && steigt < 20.0 && !p(&s).zerstoert(), || format!("{n}: steigt {steigt:.1} m/s"));
    c.note(&format!("{n}: {:.0} km/h, mit den Triebwerken einer Seite {:.0} km/h, steigt {steigt:.1} m/s", tempo * 3.6, halb * 3.6));
    Ok(())
}

/// Start behind the open tail. Walk to the bulkhead, then drive the same route.
fn verladen(c: &mut Ctx, trager: Art, raum: &Laderaum) -> Result<(), String> {
    let n = trager.name();
    let klein = trager != Art::A400M;
    let mut s = ebene(trager)?;
    let t = lage(&s);
    s.panzer_aussteigen();
    s.figur = physics::CharacterState::new(t.transform_point(Vec3::new(0.0, 0.1, match trager { Art::A400M => -16.0, Art::Il76 => -18.5, _ => -12.5 })));
    s.kamera.yaw = 0.0;
    s.kamera_setzen();
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 340, &NICHTS);
    c.check(p(&s).ladebereit(&s.sim), || format!("{n}: Rampe vom Heck aus öffnen"));
    lauf(&mut s, 1140, &Eingabe { vor: 1.0, ..NICHTS });
    let fuss = t.inverse_transform_point(s.figur.position);
    c.check(fuss.z > raum.schott - 1.38 && fuss.z < raum.schott + 0.02 && (fuss.y - raum.boden).abs() < 0.12, || format!("{n}: zu Fuß am Schott {fuss:?}"));
    lauf(&mut s, 1140, &Eingabe { vor: -1.0, ..NICHTS });
    let unten = t.inverse_transform_point(s.figur.position);
    c.check(unten.z < if klein { raum.heck - 5.0 } else { -14.0 } && unten.y.abs() < 0.15, || format!("{n}: von der Rampe herunter {unten:?}"));
    if !raum.passt(&Bauart::lesen(Art::Jeep)?) {
        return Ok(());
    }
    let o = (Vec3::new(XJ, 0.05, 21.0), 0.0);
    s.panzer_dazu(Art::Jeep, o, o);
    s.benutzen("panzer:1");
    lauf(&mut s, 60, &NICHTS);
    // Leave the Wolf half way up and try to close the ramp from the cockpit.
    for k in 0..600 {
        if if klein { t.inverse_transform_point(lage(&s).pos).z > raum.heck - 2.6 } else { k >= 210 } { break; }
        s.tick(&Eingabe { vor: 1.0, ..NICHTS });
    }
    lauf(&mut s, 45, &Eingabe { bremse: true, ..NICHTS });
    s.tick(&Eingabe { wechsel: -1, ..NICHTS });
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 100, &Eingabe { vor: 1.0, ..NICHTS });
    c.check(p(&s).ladebereit(&s.sim) && p(&s).zuladung == 0.0 && j(&s).hebel == 0.0, || format!("{n}: Rampe belegt, trotzdem abgefahren"));
    s.tick(&Eingabe { wechsel: 1, ..NICHTS });
    for _ in 0..900 {
        if t.inverse_transform_point(lage(&s).pos).z > -1.0 { break; }
        let gas = if p(&s).tempo(&s.sim) < 3.2 { 1.0 } else { 0.0 };
        s.tick(&Eingabe { vor: gas, ..NICHTS });
    }
    lauf(&mut s, 90, &Eingabe { bremse: true, ..NICHTS });
    let hier = t.inverse_transform_point(lage(&s).pos);
    c.note(&format!("{n}: zu Fuß {fuss:?}, Wolf {hier:?}"));
    if s.gefecht.as_ref().and_then(|g| g.ladewechsel(&s.sim)) != Some(0) {
        return Err(format!("Wolf kann nicht gesichert werden bei {hier:?}, v={:?}", v(&s)));
    }
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    c.check(p(&s).bau.art == trager && p(&s).zuladung == Art::Jeep.werte().masse, || format!("{n}: Wolf fehlt"));
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 350, &NICHTS);
    s.tick(&Eingabe { wechsel: 1, ..NICHTS });
    if p(&s).bau.art != trager { return Err(format!("{n}: Wechsel bei geschlossener Rampe")); }
    let fracht = |s: &Spiel| s.gefecht.as_ref().map_or(Iso::IDENTITY, |g| g.panzer[0].lage(&s.sim).inv_mul(&g.panzer[1].lage(&s.sim)));
    let start = fracht(&s);
    let (weg, _, _) = anlauf(&mut s, false);
    lauf(&mut s, 450, &NICHTS);
    c.check(weg > 0.0 && !j(&s).boden && (fracht(&s).pos - start.pos).length() < 0.001, || format!("{n}: Start mit Wolf {weg} m"));
    s.tick(&Eingabe { arbeit: true, ..NICHTS });
    for _ in 0..5400 {
        if j(&s).boden { break; }
        let winkel = (lage(&s).pos.y * 0.13).clamp(0.7, 3.0);
        zeigen(&mut s, 0.0, -winkel);
        s.tick(&NICHTS);
    }
    for _ in 0..2700 {
        if v(&s).length() < 0.25 { break; }
        zeigen(&mut s, 0.0, 0.0);
        s.tick(&Eingabe { bremse: true, vor: -1.0, ..NICHTS });
    }
    let ziel = lage(&s);
    c.note(&format!("{n}: nach Flug {:?}, v={:?}, Boden {}, Struktur {}", ziel.pos, v(&s), j(&s).boden, p(&s).schaden.struktur));
    if p(&s).zerstoert() || !j(&s).boden { return Err(format!("{n}: Landung mit Wolf")); }
    c.check((fracht(&s).pos - start.pos).length() < 0.001 && (ziel.pos - t.pos).length() > 900.0, || format!("{n}: Fahrzeug verrutscht"));
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 350, &NICHTS);
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    if p(&s).bau.art != Art::Jeep { return Err(format!("{n}: V löst den Wolf nicht")); }
    lauf(&mut s, 390, &Eingabe { vor: -1.0, ..NICHTS });
    let entladen = ziel.inverse_transform_point(lage(&s).pos);
    c.check(entladen.z < -16.0 && entladen.y.abs() < 0.3 && !p(&s).zerstoert(), || format!("{n}: Entladen {entladen:?}"));
    Ok(())
}

fn transporter(c: &mut Ctx, art: Art) -> Result<(), String> {
    let mut s = ebene(art)?;
    let bau = p(&s).bau.clone();
    let n = art.name();
    if art != Art::A400M {
        // (level on all its wheels, so that the ramp's foot meets the ground)
        let schief = haltung(&lage(&s))[1];
        c.note(&format!("{n}: steht {schief:.3} Grad schief"));
        c.check(schief.abs() < 0.12, || format!("{n}: steht {schief:.2} Grad schief"));
    }
    let prop: Vec<_> = bau.gelenke.iter().enumerate().filter(|(_, g)| g.name.starts_with("propeller ")).collect();
    // (the A400M's turn against each other in pairs; the others' the same way round, only the Il-76's fans are each other's mirror images)
    c.check(if art == Art::Il76 { prop.len() == 4 } else if art == Art::C130J { prop.len() == 4 && prop.iter().all(|x| x.1.achse.z == prop[0].1.achse.z) } else if art == Art::A400M { prop.len() == 4 && prop.chunks_exact(2).all(|paar| paar[0].1.achse.z == -paar[1].1.achse.z) } else { prop.len() == 2 }, || format!("{n}: {} Propeller", prop.len()));
    c.check(p(&s).waffen.is_empty(), || format!("{n} bewaffnet"));
    let vorher = p(&s).gelenke.clone();
    s.tick(&Eingabe { auf: true, feuer: true, ..NICHTS });
    c.check(prop.iter().all(|(k, _)| vorher[*k] != p(&s).gelenke[*k]), || format!("{n}: Propeller steht"));
    lauf(&mut s, 360, &NICHTS);
    for (k, g) in bau.gelenke.iter().enumerate().filter(|(_, g)| g.nutzen == game2_core::bauart::Nutzen::Auf) {
        c.check(p(&s).gelenke[k] == g.bis, || format!("{n}: {} bleibt zu", g.name));
    }
    let (weg, tempo, zeit) = anlauf(&mut s, false);
    c.note(&format!("{n}: Start nach {weg:.0} m in {zeit:.1} s mit {tempo:.1} m/s"));
    c.check(weg > 0.0 && weg < if matches!(art, Art::A400M | Art::Il76) { 1800.0 } else { 1100.0 } && !p(&s).offen, || format!("{n}: Start nach {weg:.0} m, Türen offen: {}", p(&s).offen));
    lauf(&mut s, 720, &Eingabe { vor: 1.0, ..NICHTS });
    c.check(!j(&s).boden && j(&s).fahrwerk == 0.0 && j(&s).nb == [0.0; 2], || format!("{n}: Fahrwerk {}, Höhe {:.1} m", j(&s).fahrwerk, lage(&s).pos.y));
    Ok(())
}

fn start(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let mut s = ebene(art)?;
    let (weg, t, zeit) = anlauf(&mut s, true);
    c.check(weg > 180.0 && weg < 700.0, || format!("{n}: mit Nachbrenner rollt es {weg:.0} m bis zum Abheben"));
    c.check(t > 60.0 && t < 90.0, || format!("{n}: es hebt mit {t:.0} m/s ab"));
    // it goes on up, its gear away by itself, its wings level
    lauf(&mut s, 60 * 8, &NICHTS);
    let h = haltung(&lage(&s));
    c.check(lage(&s).pos.y > 60.0 && h[2].abs() < 3.0 && !p(&s).zerstoert(), || format!("{n}: 8 s nach dem Abheben {:.0} m hoch, {:.1} Grad schräg", lage(&s).pos.y, h[2]));
    c.check(j(&s).fahrwerk < 0.01, || format!("{n}: das Fahrwerk ist noch draußen ({:.2})", j(&s).fahrwerk));
    c.check(p(&s).schaden.struktur > 0.999, || format!("{n}: der Start hat es beschädigt"));
    // without the afterburner; the mark at the horizon: it stays on the ground
    let mut s = ebene(art)?;
    let (weg2, t2, _) = anlauf(&mut s, false);
    c.check(weg2 > weg && weg2 < 1250.0, || format!("{n}: ohne Nachbrenner rollt es {weg2:.0} m"));
    let mut s = ebene(art)?;
    zeigen(&mut s, 0.0, 0.0);
    while v(&s).length() < 75.0 {
        s.tick(&Eingabe { vor: 1.0, ..NICHTS });
    }
    c.check(j(&s).boden && haltung(&lage(&s))[1] < 2.0, || format!("{n}: es hebt ab, ohne dass jemand es will"));
    c.note(&format!("{n}: hebt mit Nachbrenner nach {weg:.0} m und {zeit:.1} s mit {t:.0} m/s ab, ohne nach {weg2:.0} m mit {t2:.0} m/s"));
    Ok(())
}

fn steigen(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    // as fast as it gets: dry and with the afterburner, low
    let mut tempi = [0.0; 2];
    for (k, h) in [1.0, 1.4].into_iter().enumerate() {
        let mut s = oben(art, 300.0, 250.0, h)?;
        let y = lage(&s).pos.y;
        for _ in 0..60 * 45 {
            s.tick(&NICHTS);
        }
        tempi[k] = v(&s).length();
        let ab = (lage(&s).pos.y - y).abs();
        c.check(ab < 45.0, || format!("{n}: geradeaus kommt es {ab:.0} m aus der Höhe"));
    }
    c.check(tempi[0] > 270.0 && tempi[0] < 350.0, || format!("{n}: ohne Nachbrenner unten {:.0} m/s", tempi[0]));
    c.check(tempi[1] > 340.0 && tempi[1] < 440.0, || format!("{n}: mit Nachbrenner unten {:.0} m/s", tempi[1]));
    // steeply up: from 200 m to 4000
    let mut s = oben(art, 200.0, 220.0, 1.4)?;
    zeigen(&mut s, 0.0, 50.0);
    let mut k = 0;
    let mut schnell = 0.0f64;
    while lage(&s).pos.y < 4000.0 && k < 60 * 120 {
        s.tick(&NICHTS);
        schnell = schnell.max(v(&s).y);
        k += 1;
    }
    let zeit = k as f64 * DT;
    c.check(zeit < 45.0 && schnell > 120.0, || format!("{n}: auf 4000 m in {zeit:.0} s, höchstens {schnell:.0} m/s hinauf"));
    c.note(&format!("{n}: unten {:.0} km/h ohne, {:.0} km/h mit Nachbrenner; von 200 auf 4000 m in {zeit:.0} s, steigt bis {schnell:.0} m/s", tempi[0] * 3.6, tempi[1] * 3.6));
    Ok(())
}

fn kurve(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let mut notiz = String::new();
    for ziel in [90.0, 179.0] {
        let mut s = oben(art, 1500.0, 220.0, 1.4)?;
        let y = lage(&s).pos.y;
        zeigen(&mut s, ziel, 0.0);
        let (mut k, mut g, mut tief) = (0, 0.0f64, 0.0f64);
        while k < 60 * 40 {
            s.tick(&NICHTS);
            k += 1;
            g = g.max(j(&s).last);
            tief = tief.max((lage(&s).pos.y - y).abs());
            let d = v(&s).normalize_or_zero();
            if d.dot(richtung(ziel, 0.0)) > 0.998 {
                break;
            }
        }
        let zeit = k as f64 * DT;
        c.check(zeit < if ziel < 100.0 { 9.0 } else { 14.0 }, || format!("{n}: die Kurve um {ziel:.0} Grad dauert {zeit:.1} s"));
        c.check(g > 5.0 && g < 9.4, || format!("{n}: in der Kurve {g:.1} g"));
        c.check(tief < 160.0, || format!("{n}: in der Kurve {tief:.0} m aus der Höhe"));
        lauf(&mut s, 60 * 4, &NICHTS);
        let h = haltung(&lage(&s));
        c.check(h[2].abs() < 2.5, || format!("{n}: nach der Kurve {:.1} Grad schräg", h[2]));
        notiz.push_str(&format!("{ziel:.0} Grad in {zeit:.1} s mit {g:.1} g, "));
    }
    // a roll: the key held
    let mut s = oben(art, 1500.0, 220.0, 1.0)?;
    let (mut ganz, mut alt, mut k) = (0.0, haltung(&lage(&s))[2], 0);
    while ganz < 360.0 && k < 60 * 12 {
        s.tick(&Eingabe { seite: 1.0, ..NICHTS });
        let b = haltung(&lage(&s))[2];
        ganz += game::camera::wrap_angle((b - alt) * GRAD) / GRAD;
        alt = b;
        k += 1;
    }
    c.check(k < 60 * 4, || format!("{n}: eine Rolle dauert {:.1} s ({ganz:.0} Grad)", k as f64 * DT));
    lauf(&mut s, 60 * 3, &NICHTS);
    c.check(haltung(&lage(&s))[2].abs() < 3.0, || format!("{n}: nach der Rolle {:.1} Grad schräg", haltung(&lage(&s))[2]));
    // the mark straight behind and below it, then up again: nothing breaks
    let mut s = oben(art, 3000.0, 250.0, 1.0)?;
    for (kurs, hoch) in [(180.0, -40.0), (20.0, 70.0), (200.0, -85.0), (100.0, 20.0)] {
        zeigen(&mut s, kurs, hoch);
        for _ in 0..60 * 9 {
            s.tick(&NICHTS);
            c.check(v(&s).is_finite() && j(&s).last.abs() < 9.6 && j(&s).alpha < 0.60, || format!("{n}: {:.1} g, {:.0} Grad Anstellwinkel", j(&s).last, j(&s).alpha / GRAD));
        }
    }
    c.check(!p(&s).zerstoert(), || format!("{n}: der wilde Flug zerstört es"));
    c.note(&format!("{n}: {notiz}eine Rolle in {:.1} s", k as f64 * DT));
    Ok(())
}

fn abriss(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let mut s = oben(art, 2500.0, 150.0, 0.0)?;
    let (mut langsam, mut winkel, mut sinkt) = (1e9f64, 0.0f64, 0.0f64);
    for k in 0..60 * 40 {
        zeigen(&mut s, 0.0, 25.0);
        s.tick(&NICHTS);
        if k > 60 * 8 {
            langsam = langsam.min(v(&s).length());
            winkel = winkel.max(j(&s).alpha / GRAD);
            sinkt = sinkt.min(v(&s).y);
        }
    }
    c.check(langsam > 35.0 && langsam < 80.0, || format!("{n}: ohne Schub wird es {langsam:.0} m/s langsam"));
    c.check(winkel < 32.0 && sinkt < -8.0, || format!("{n}: im Sackflug {winkel:.0} Grad, sinkt mit {sinkt:.0} m/s"));
    let y = lage(&s).pos.y;
    zeigen(&mut s, 0.0, -12.0);
    let mut k = 0;
    while v(&s).length() < 125.0 && k < 60 * 30 {
        s.tick(&Eingabe { vor: 1.0, ..NICHTS });
        k += 1;
    }
    zeigen(&mut s, 0.0, 0.0);
    lauf(&mut s, 60 * 6, &NICHTS);
    let hin = y - lage(&s).pos.y;
    c.check(v(&s).y > -6.0 && hin < 900.0, || format!("{n}: das Abfangen kostet {hin:.0} m, danach sinkt es mit {:.0} m/s", -v(&s).y));
    // straight up without push until it hangs, then over
    let mut s = oben(art, 1200.0, 170.0, 0.0)?;
    zeigen(&mut s, 0.0, 88.0);
    let mut tief = 1e9f64;
    for k in 0..60 * 45 {
        if k == 60 * 25 {
            zeigen(&mut s, 0.0, -5.0);
            mit(&mut s, |j| j.hebel = 1.0);
        }
        s.tick(&NICHTS);
        tief = tief.min(v(&s).length());
        if p(&s).zerstoert() {
            break;
        }
    }
    c.check(!p(&s).zerstoert() && v(&s).is_finite() && v(&s).length() > 60.0, || format!("{n}: nach dem senkrechten Stillstand ({tief:.0} m/s) fängt es sich nicht: {:.0} m/s auf {:.0} m", v(&s).length(), lage(&s).pos.y));
    c.note(&format!("{n}: ohne Schub gezogen {langsam:.0} m/s, {winkel:.0} Grad, sinkt {:.0} m/s; abgefangen nach {hin:.0} m", -sinkt));
    Ok(())
}

/// it stands `weit` metres before the place to touch down on the glide path, slowly, towards the north
fn im_anflug(art: Art, weit: f64) -> Result<Spiel, String> {
    let h = weit * sincos(3.0 * GRAD).0 / sincos(3.0 * GRAD).1;
    let mut s = oben(art, h, 110.0, 0.4)?;
    zeigen(&mut s, 0.0, -2.0);
    Ok(s)
}

fn landung(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let mut notiz = String::new();
    for (hilfe, schirm) in [(true, true), (true, false), (false, true)] {
        // (one that hovers has none)
        let schirm = schirm && art.jet().is_some_and(|w| w.schirm > 0.0);
        let mut s = im_anflug(art, 4200.0)?;
        let z0 = lage(&s).pos.z - 4200.0;
        if hilfe {
            s.tick(&Eingabe { arbeit: true, ..NICHTS });
        }
        let (mut k, mut hart, mut auf) = (0, 0.0f64, 0.0);
        while !j(&s).boden && k < 60 * 120 {
            let l = lage(&s).pos;
            // (to a point of the glide path 700 m ahead, as one holds the mark on the runway)
            let weit = l.z - z0;
            let soll = (weit - 400.0) * 0.0524;
            let hoch = atan2(soll - l.y, 400.0) / GRAD;
            zeigen(&mut s, 0.0, hoch);
            // (without the help the throttle by hand, seldom)
            let t = v(&s).length();
            let e = if hilfe { NICHTS } else { Eingabe { vor: if t < 78.0 && j(&s).hebel < 0.7 { 1.0 } else if t > 84.0 || l.y < 12.0 { -1.0 } else { 0.0 }, ..NICHTS } };
            auf = v(&s).y;
            s.tick(&e);
            k += 1;
        }
        let o = lage(&s).pos;
        let t = v(&s).length();
        for i in 0..60 * 60 {
            hart = hart.max(p(&s).flug.as_ref().map_or(0.0, |f| f.aufprall));
            if v(&s).length() < 0.4 {
                break;
            }
            zeigen(&mut s, 0.0, 0.0);
            s.tick(&Eingabe { kuppeln: schirm && i == 20, bremse: i > 60, vor: -1.0, ..NICHTS });
        }
        let weg = (lage(&s).pos - o).length();
        c.check(j(&s).boden && v(&s).length() < 0.5 && p(&s).schaden.struktur > 0.99, || format!("{n}: die Landung misslingt: {:.1} m/s, {:.0} %", v(&s).length(), 100.0 * p(&s).schaden.struktur));
        c.check(auf > -3.2 && hart < 4.4, || format!("{n}: es setzt mit {:.1} m/s auf ({hart:.1})", -auf));
        c.check(weg < if schirm { 750.0 } else { 1000.0 }, || format!("{n}: es rollt {weg:.0} m aus"));
        c.check((o.z - z0).abs() < 420.0, || format!("{n}: es setzt {:.0} m neben der Stelle auf", z0 - o.z));
        notiz.push_str(&format!("{}{}: {t:.0} m/s, sinkt {:.1} m/s, {weg:.0} m; ", if hilfe { "mit Hilfe" } else { "von Hand" }, if schirm { ", Schirm" } else { "" }, -auf));
        c.check(s.panzer_aussteigen(), || format!("{n}: nach der Landung kann man nicht aussteigen"));
    }
    c.note(&format!("{n}: Landung {notiz}"));
    // hard onto the ground: that costs
    let mut s = oben(art, 60.0, 90.0, 0.0)?;
    mit(&mut s, |j| (j.fahrwerk, j.unten) = (1.0, true));
    if let Some(k) = s.panzer().map(|p| p.koerper) {
        s.sim.set_velocity(k, Vec3::new(0.0, -14.0, -90.0), Vec3::ZERO);
    }
    for _ in 0..60 * 12 {
        zeigen(&mut s, 0.0, -25.0);
        mit(&mut s, |j| j.fahrwerk = 0.4);
        s.tick(&NICHTS);
    }
    c.check(p(&s).schaden.struktur < 0.9, || format!("{n}: der harte Aufschlag schadet nicht"));
    Ok(())
}

/// the jet in the air at `h` over the plain, another one `weit` ahead on the ground or in the air
fn gegen(art: Art, wen: Art, h: f64, weit: f64, hoch: f64) -> Result<Spiel, String> {
    let mut s = oben(art, h, 230.0, 0.8)?;
    let z = lage(&s).pos.z - weit;
    let q = (Vec3::new(XJ, 0.0, z), 0.0);
    s.panzer_dazu(wen, q, q);
    if hoch > 0.0 {
        let nr = 1;
        let (k, m) = s.gefecht.as_ref().map(|g| (g.panzer[nr].koerper, g.panzer[nr].bau.mitte)).ok_or("gefecht")?;
        s.sim.set_iso(k, Iso::new(Vec3::new(XJ, hoch, z) + m, Quat::IDENTITY));
        if let Some(f) = s.gefecht.as_mut().and_then(|g| g.panzer[nr].flug.as_mut()) {
            f.in_der_luft();
            f.hoehe = Some(hoch);
        }
    }
    if let Some(g) = s.gefecht.as_mut() {
        g.partei(1);
    }
    Ok(s)
}

fn gegner(s: &Spiel) -> (Vec3, f64, bool) {
    s.gefecht.as_ref().map_or((Vec3::ZERO, 0.0, false), |g| (g.panzer[1].lage(&s.sim).pos, g.panzer[1].schaden.struktur, g.panzer[1].zerstoert()))
}

/// the gun: the nose on a helicopter that stands in the air
fn kanone(c: &mut Ctx, art: Art, heli: Art) -> Result<(), String> {
    let (n, w) = (art.name(), art.werte().waffen);
    let mut s = gegen(art, heli, 420.0, 2400.0, 420.0)?;
    s.tick(&Eingabe { waffe: Some(0), ..NICHTS });
    let voll = p(&s).waffen[0].drin;
    for _ in 0..60 * 9 {
        let (z, _, tot) = gegner(&s);
        let o = p(&s).bohrung(&s.sim).0;
        let d = z + Vec3::new(0.0, 1.9, 0.0) - o;
        let weit = d.length();
        let t = weit / (w[0].v0 + 230.0);
        let hoch = atan2(d.y + 4.9 * t * t, sqrt(d.x * d.x + d.z * d.z)) / GRAD;
        zeigen(&mut s, atan2(d.x, -d.z) / GRAD, hoch);
        s.tick(&Eingabe { halten: weit < 1100.0 && weit > 250.0 && !tot, ..NICHTS });
        if tot || weit < 250.0 {
            break;
        }
    }
    let (_, ganz, tot) = gegner(&s);
    let schuss = voll - p(&s).waffen[0].drin;
    c.check(schuss > 20 && (tot || ganz < 0.8), || format!("{n}: {schuss} Schuss der Kanone, das Ziel ist noch zu {:.0} % ganz", 100.0 * ganz));
    c.note(&format!("{n}: die Kanone: {schuss} Schuss, Ziel noch {:.0} %", if tot { 0.0 } else { 100.0 * ganz }));
    Ok(())
}

fn waffen(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let w = art.werte().waffen;
    let heli = Art::ALLE.into_iter().find(|a| a.fliegt() && a.jet().is_none()).ok_or("kein Hubschrauber")?;
    for (k, w) in w.iter().enumerate().filter(|(_, w)| !w.rohrwaffe()) {
        let luft = w.sucht == Sucht::Luft;
        let (h, weit, hoch) = if luft { (600.0, if w.reichweite > 9000.0 { 7000.0 } else { 2600.0 }, 420.0) } else { (if w.gleitet { 1300.0 } else { 700.0 }, 3800.0, 0.0) };
        let mut s = gegen(art, if luft { heli } else { Art::T90M }, h, weit, hoch)?;
        s.tick(&Eingabe { waffe: Some(k as u8), ..NICHTS });
        let mut feuer = 0;
        for t in 0..60 * 45 {
            let (z, _, tot) = gegner(&s);
            let d = (z - lage(&s).pos).normalize_or_zero();
            // (the mark near it, not into the ground)
            let hoch = atan2(d.y, sqrt(d.x * d.x + d.z * d.z)) / GRAD;
            let nah = (z - lage(&s).pos).length();
            let fest = p(&s).fang.is_some_and(|f| f.1 >= game2_core::panzer::FANG);
            if feuer == 0 {
                zeigen(&mut s, 0.0, hoch.max(-18.0));
            } else if t == feuer + 30 {
                zeigen(&mut s, 60.0, 12.0);
            }
            // (a bomb has to fall: let go over it at the place where it would come down)
            let los = feuer == 0 && fest && (!w.gleitet || nah < 3300.0);
            if los {
                feuer = t;
            }
            s.tick(&Eingabe { feuer: los, ..NICHTS });
            // (weapon bays: their doors are open when something falls out, shut again two and a half seconds later)
            let tore = p(&s).bau.gelenke.iter().zip(&p(&s).gelenke).filter(|(g, _)| g.name.starts_with("schachttor")).map(|(g, w)| *w / g.bis).fold((1.0f64, 0.0f64), |a, x| (a.0.min(x), a.1.max(x)));
            if los {
                c.check(tore.0 > 0.7, || format!("{n}: {} fällt durch die Schachttore ({:.0} % offen)", w.name, 100.0 * tore.0));
            }
            if feuer > 0 && t == feuer + 180 && p(&s).fang.is_none() {
                c.check(tore.1 == 0.0, || format!("{n}: die Schachttore bleiben offen ({:.0} %)", 100.0 * tore.1));
            }
            if tot {
                break;
            }
        }
        let (_, ganz, tot) = gegner(&s);
        let rest = p(&s).waffen[k].drin;
        c.check(feuer > 0 && rest == w.magazin - 1, || format!("{n}: {} fällt nicht ab (noch {rest})", w.name));
        c.check(tot || ganz < 0.55, || format!("{n}: {} trifft nicht: das Ziel ist noch zu {:.0} % ganz", w.name, 100.0 * ganz));
        c.note(&format!("{n}: {} auf {weit:.0} m: Ziel {}", w.name, if tot { String::from("zerstört") } else { format!("noch {:.0} %", 100.0 * ganz) }));
    }
    if w.first().is_some_and(|w| w.rohrwaffe()) {
        kanone(c, art, heli)?;
    }
    // ---- a lorry beside it fills it up
    let mut s = ebene(art)?;
    let q = (Vec3::new(XJ + 7.0, 0.0, 3.0), 0.0);
    s.panzer_dazu(Art::LkwHx, q, q);
    if let Some(g) = s.gefecht.as_mut() {
        for (x, w) in g.panzer[0].waffen.iter_mut().zip(w) {
            (x.drin, x.vorrat) = (w.magazin / 4, 0);
        }
        g.panzer[0].nebel = 2;
    }
    lauf(&mut s, 60 * 40, &NICHTS);
    let da: alloc::vec::Vec<u32> = p(&s).waffen.iter().map(|x| x.drin).collect();
    c.check(da.iter().zip(w).all(|(d, w)| *d == w.magazin) && p(&s).nebel == game2_core::jet::FACKELN, || format!("{n}: der Lkw füllt nicht auf: {da:?}"));
    // ---- flares: of missiles fired at it some go after them
    let mut weg = [0u32; 2];
    for k in 0..16 {
        let mit = k % 2 == 0;
        let mut s = gegen(art, Art::Bmp3, 900.0, 4000.0, 0.0)?;
        let (o, hier) = (Vec3::new(XJ + 60.0 * k as f64, 400.0, lage(&s).pos.z + 1500.0), lage(&s).pos);
        if let Some(g) = s.gefecht.as_mut() {
            g.einwurf(1, o, (hier - o).normalize_or_zero(), 900.0);
            if let Some(x) = g.geschosse.last_mut() {
                (x.waffe, x.ziel, x.nr) = (game2_core::waffen::WICHR, Some(0), 100 + 7 * k as u32);
                x.v = (hier - o).normalize_or_zero() * 560.0;
            }
        }
        for t in 0..60 * 8 {
            s.tick(&Eingabe { nebel: mit && t % 70 == 5, ..NICHTS });
            if s.gefecht.as_ref().is_some_and(|g| g.geschosse.is_empty()) {
                break;
            }
        }
        weg[k % 2] += u32::from(p(&s).schaden.struktur > 0.95);
    }
    let text = format!("{n}: mit Täuschkörpern gehen {} von 8 Flugkörpern vorbei, ohne {}", weg[0], weg[1]);
    c.check(weg[0] >= 4 && weg[1] <= 2, || text.clone());
    c.note(&text);
    Ok(())
}

fn kaputt(s: &mut Spiel, f: impl Fn(Teil, f64) -> bool, rest: f64) {
    if let Some(q) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(0)) {
        for k in 0..q.bau.module.len() {
            let m = q.bau.module[k];
            if f(m.teil, m.lo.x + m.hi.x) {
                q.schaden.teile[k] = rest;
            }
        }
    }
}

fn schaden(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    // one engine: it still flies level, slower
    let mut s = oben(art, 800.0, 200.0, 1.0)?;
    kaputt(&mut s, |t, x| t == Teil::Motor && x > 0.0, 0.0);
    lauf(&mut s, 60 * 40, &NICHTS);
    let t = v(&s).length();
    // (with a single engine nothing is broken here)
    let zwei = p(&s).bau.module.iter().filter(|m| m.teil == Teil::Motor).count() > 1;
    c.check(!zwei || t > 150.0 && t < 290.0 && lage(&s).pos.y > 700.0, || format!("{n}: auf einem Triebwerk {t:.0} m/s auf {:.0} m", lage(&s).pos.y));
    // no engine: it glides, and can be put down
    let mut s = oben(art, 900.0, 180.0, 0.0)?;
    kaputt(&mut s, |t, _| t == Teil::Motor, 0.0);
    let (z, y) = (lage(&s).pos.z, lage(&s).pos.y);
    let mut k = 0;
    while !j(&s).boden && k < 60 * 200 && !p(&s).zerstoert() {
        let h = p(&s).flug.as_ref().map_or(0.0, |f| f.ueber);
        zeigen(&mut s, 0.0, if h > 60.0 { -9.0 } else { -2.5 });
        s.tick(&Eingabe { arbeit: k == 60, ..NICHTS });
        k += 1;
    }
    let gleitet = (z - lage(&s).pos.z) / y;
    c.check(!p(&s).zerstoert() && gleitet > 3.5 && gleitet < 12.0, || format!("{n}: ohne Triebwerke gleitet es {gleitet:.1} m je Meter Höhe; {:.0} % ganz", 100.0 * p(&s).schaden.struktur));
    // a torn wing pulls to its side; without it it spins down
    let mut s = oben(art, 1500.0, 200.0, 0.8)?;
    kaputt(&mut s, |t, x| t == Teil::Fluegel && x > 0.0, 0.45);
    lauf(&mut s, 60 * 12, &NICHTS);
    c.check(!p(&s).zerstoert() && lage(&s).pos.y > 1200.0, || format!("{n}: mit einem zerschossenen Flügel stürzt es ab ({:.0} m)", lage(&s).pos.y));
    kaputt(&mut s, |t, x| t == Teil::Fluegel && x > 0.0, 0.0);
    let mut dreht = 0.0;
    let mut alt = haltung(&lage(&s))[2];
    for _ in 0..60 * 5 {
        s.tick(&NICHTS);
        let b = haltung(&lage(&s))[2];
        dreht += game::camera::wrap_angle((b - alt) * GRAD) / GRAD;
        alt = b;
    }
    c.check(dreht < -60.0, || format!("{n}: ohne linken Flügel rollt es {dreht:.0} Grad in 5 s"));
    c.note(&format!("{n}: auf einem Triebwerk {:.0} km/h, ohne gleitet es {gleitet:.1} : 1", t * 3.6));
    Ok(())
}

fn ausstieg(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let mut s = oben(art, 700.0, 180.0, 0.6)?;
    s.tick(&Eingabe { benutzen: true, ..NICHTS });
    c.check(s.modus == Modus::ImPanzer && s.schirm.is_none(), || format!("{n}: ein Druck auf E wirft schon hinaus"));
    lauf(&mut s, 20, &NICHTS);
    s.tick(&Eingabe { benutzen: true, ..NICHTS });
    c.check(s.modus == Modus::ZuFuss && s.schirm.is_some(), || format!("{n}: der Schleudersitz geht nicht"));
    let y = s.ort().y;
    let (mut hoch, mut k, mut sinkt) = (0.0f64, 0, 0.0f64);
    while s.schirm.is_some() && k < 60 * 400 {
        let vorher = s.ort().y;
        s.tick(&NICHTS);
        hoch = hoch.max(s.ort().y - y);
        if k > 60 * 8 && s.schirm.is_some() {
            sinkt = sinkt.max((vorher - s.ort().y) / DT);
        }
        k += 1;
    }
    c.check(hoch > 12.0 && hoch < 120.0, || format!("{n}: der Sitz wirft ihn {hoch:.0} m hoch"));
    c.check(sinkt > 4.0 && sinkt < 8.0 && s.ort().y.abs() < 0.2, || format!("{n}: am Schirm sinkt er mit {sinkt:.1} m/s bis auf {:.1} m", s.ort().y));
    lauf(&mut s, 30, &NICHTS);
    let o = s.ort();
    lauf(&mut s, 60, &Eingabe { vor: 1.0, ..NICHTS });
    c.check((s.ort() - o).length() > 0.8, || format!("{n}: nach der Landung geht er nicht"));
    // the jet comes down without him and is a wreck
    let mut k = 0;
    while s.gefecht.as_ref().is_some_and(|g| !g.panzer[0].schaden.ende.is_some_and(|e| e.wrack)) && k < 60 * 300 {
        s.tick(&NICHTS);
        k += 1;
    }
    let e = s.gefecht.as_ref().and_then(|g| g.panzer[0].schaden.ende);
    c.check(e.is_some_and(|e| e.wrack), || format!("{n}: das leere Flugzeug wird kein Wrack"));
    // straight into the ground: he is out before
    let mut s = oben(art, 900.0, 220.0, 0.8)?;
    for _ in 0..60 * 20 {
        if s.schirm.is_none() && s.modus == Modus::ImPanzer {
            zeigen(&mut s, 0.0, -60.0);
        }
        s.tick(&NICHTS);
        if s.schirm.is_some() {
            break;
        }
    }
    c.check(s.schirm.is_some() && s.modus == Modus::ZuFuss, || format!("{n}: beim Aufschlag bleibt er darin"));
    lauf(&mut s, 60 * 4, &NICHTS);
    let l = s.gefecht.as_ref().map_or(Iso::IDENTITY, |g| g.panzer[0].lage(&s.sim));
    let vw = s.gefecht.as_ref().and_then(|g| s.sim.velocity(g.panzer[0].koerper)).map_or(9.0, |v| v.0.length());
    c.check(l.pos.y.abs() < 0.8 && vw < 1.0 && neigung(&l) < 12.0, || format!("{n}: das Wrack liegt auf {:.1} m, {:.0} Grad schief, rutscht mit {vw:.1} m/s", l.pos.y, neigung(&l)));
    c.note(&format!("{n}: der Sitz wirft {hoch:.0} m hoch, der Schirm sinkt mit {sinkt:.1} m/s"));
    Ok(())
}

fn schweben(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let v_taste = Eingabe { kuppeln: true, ..NICHTS };
    if !j_werte(art) {
        let mut s = oben(art, 200.0, 95.0, 0.6)?;
        s.tick(&v_taste);
        lauf(&mut s, 120, &NICHTS);
        c.check(!j(&s).schweben && j(&s).senkrecht == 0.0, || format!("{n}: es will schweben"));
        return Ok(());
    }
    // ---- too fast: it says so
    let mut s = oben(art, 300.0, 180.0, 0.6)?;
    s.tick(&v_taste);
    c.check(!j(&s).schweben, || format!("{n}: bei 180 m/s schwenkt die Düse"));
    // ---- out of its flight: slower and slower, about as high as it was
    let mut s = oben(art, 120.0, 95.0, 0.6)?;
    let h0 = lage(&s).pos.y;
    s.tick(&v_taste);
    let (mut t, mut tief, mut hoch, mut neigt) = (0, 0.0f64, 0.0f64, 1.0f64);
    while t < 60 * 60 && (v(&s).length() > 0.4 || j(&s).senkrecht < 1.0) {
        zeigen(&mut s, 0.0, 0.0);
        s.tick(&NICHTS);
        t += 1;
        let l = lage(&s);
        (tief, hoch) = (tief.max(h0 - l.pos.y), hoch.max(l.pos.y - h0));
        neigt = neigt.min(l.rot.rotate(Vec3::Y).y);
    }
    let umbau = t as f64 * DT;
    c.check(umbau < 40.0 && tief < 15.0 && hoch < 30.0 && neigt > 0.9, || format!("{n}: bis es steht {umbau:.1} s, {tief:.1} m tiefer, {hoch:.1} m höher, Neigung {neigt:.2}"));
    // ---- it stands still by itself; the nose goes to the mark; W, A and D
    let o = lage(&s).pos;
    lauf(&mut s, 60 * 10, &NICHTS);
    let weg = (lage(&s).pos - o).length();
    c.check(weg < 1.0, || format!("{n}: es treibt {weg:.2} m in zehn Sekunden"));
    let vorher = lage(&s).rot.rotate(VORN);
    for _ in 0..60 * 5 {
        zeigen(&mut s, 90.0, 0.0);
        s.tick(&NICHTS);
    }
    let um = lage(&s).rot.rotate(VORN).dot(vorher).clamp(-1.0, 1.0);
    c.check(um < 0.12, || format!("{n}: die Nase dreht nicht zur Marke ({um:.2})"));
    let mut tempo = [0.0; 3];
    for (k, e) in [Eingabe { vor: 1.0, ..NICHTS }, Eingabe { seite: 1.0, ..NICHTS }, Eingabe { vor: -1.0, ..NICHTS }].into_iter().enumerate() {
        lauf(&mut s, 60 * 9, &e);
        let (l, v) = (lage(&s), v(&s));
        tempo[k] = if k == 1 { -v.dot(l.rot.rotate(Vec3::X)) } else { v.dot(l.rot.rotate(VORN)) };
        lauf(&mut s, 60 * 9, &NICHTS);
    }
    c.check((tempo[0] - 26.0).abs() < 2.0 && (tempo[1] - 9.0).abs() < 1.5 && (tempo[2] + 9.0).abs() < 1.5, || format!("{n}: vor, seitwärts, zurück {tempo:.1?} m/s"));
    // ---- down with Shift onto its wheels
    let (mut t, mut auf) = (0, 0.0);
    while !j(&s).boden && t < 60 * 90 {
        auf = v(&s).y;
        s.tick(&Eingabe { sinken: true, ..NICHTS });
        t += 1;
    }
    lauf(&mut s, 120, &NICHTS);
    c.check(j(&s).boden && j(&s).fahrwerk > 0.95 && auf > -2.2 && p(&s).schaden.struktur > 0.99, || format!("{n}: es setzt mit {auf:.1} m/s auf, {:.0} % ganz, Fahrwerk {:.2}", 100.0 * p(&s).schaden.struktur, j(&s).fahrwerk));
    let o = lage(&s).pos;
    lauf(&mut s, 60 * 5, &NICHTS);
    c.check((lage(&s).pos - o).length() < 0.1 && j(&s).boden, || format!("{n}: es steht nicht still"));
    // ---- straight up with Space, and away with V
    lauf(&mut s, 60 * 9, &Eingabe { bremse: true, ..NICHTS });
    let hoch = lage(&s).pos - o;
    c.check(hoch.y > 20.0 && Vec3::new(hoch.x, 0.0, hoch.z).length() < 1.5, || format!("{n}: senkrecht hinauf {hoch:?}"));
    lauf(&mut s, 60 * 2, &NICHTS);
    s.tick(&v_taste);
    let (h0, mut t, mut tief) = (lage(&s).pos.y, 0, 0.0f64);
    while t < 60 * 60 && j(&s).senkrecht > 0.0 {
        zeigen(&mut s, 0.0, 4.0);
        s.tick(&NICHTS);
        t += 1;
        tief = tief.max(h0 - lage(&s).pos.y);
    }
    let los = t as f64 * DT;
    for _ in 0..60 * 10 {
        zeigen(&mut s, 0.0, 4.0);
        s.tick(&Eingabe { vor: 1.0, ..NICHTS });
        tief = tief.max(h0 - lage(&s).pos.y);
    }
    c.check(los < 45.0 && tief < 3.0 && v(&s).length() > 90.0 && p(&s).schaden.struktur > 0.99, || format!("{n}: weiter nach {los:.1} s, {tief:.1} m tiefer, {:.0} m/s", v(&s).length()));
    c.note(&format!("{n}: aus 95 m/s steht es nach {umbau:.1} s in der Luft ({tief:.1} m tiefer), setzt mit {:.1} m/s auf, fliegt {los:.1} s nach V wieder auf den Flügeln", -auf));
    Ok(())
}

/// whether this kind can stand in the air
fn j_werte(art: Art) -> bool {
    art.jet().is_some_and(|w| w.schwebt)
}

/// a gun with a radar, the jet flies past 900 m away, 350 m up; what it does about it
fn flak(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    for kanone in Art::ALLE.into_iter().filter(|a| a.werte().radar && !a.wartet()) {
        let mut s = oben(art, 350.0, 170.0, 0.6)?;
        let o = lage(&s).pos;
        let q = (Vec3::new(XJ + 700.0, 0.0, o.z - 2600.0), core::f64::consts::PI);
        s.panzer_dazu(kanone, q, q);
        if let Some(g) = s.gefecht.as_mut() {
            g.partei(1);
        }
        s.tick(&Eingabe { gefecht: true, ..NICHTS });
        let (mut erster, mut t) = (0, 0);
        while t < 60 * 40 && s.schirm.is_none() && !p(&s).zerstoert() {
            zeigen(&mut s, 0.0, 0.0);
            s.tick(&NICHTS);
            t += 1;
            if erster == 0 && s.gefecht.as_ref().is_some_and(|g| g.panzer[1].schuss.is_some()) {
                erster = t;
            }
        }
        let g = s.gefecht.as_ref().ok_or("gefecht")?;
        let schuss = g.panzer[1].schuss.map_or(0, |x| x.nr);
        c.check(schuss > 0, || format!("{n}: {} schießt nicht auf es", kanone.name()));
        c.note(&format!("{n}: {} schießt {schuss} mal auf es, zuerst nach {:.1} s; es ist noch zu {:.0} % ganz", kanone.name(), erster as f64 * DT, 100.0 * g.panzer[0].schaden.struktur));
    }
    Ok(())
}

/// a game on the training area with the player in the jet
pub fn am_platz(art: Art, g: &Arc<Gelaende>) -> Result<Spiel, String> {
    let mut s = crate::t_munster::spiel(g)?;
    let nr = s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art == art)).ok_or("kein Jet auf dem Platz")?;
    lauf(&mut s, 30, &NICHTS);
    s.benutzen(&format!("panzer:{nr}"));
    Ok(s)
}

/// taxi to a place: the mark there, the throttle for a speed -> whether it got there
pub fn rollen_nach(s: &mut Spiel, x: f64, z: f64, tempo: f64, nah: f64) -> bool {
    for _ in 0..60 * 120 {
        let o = lage(s).pos;
        let d = Vec3::new(x - o.x, 0.0, z - o.z);
        if d.length() < nah {
            return true;
        }
        let kurs = atan2(d.x, -d.z) / GRAD;
        let ab = game::camera::wrap_angle(kurs * GRAD - haltung(&lage(s))[0] * GRAD).abs();
        let soll = if ab > 0.35 { 5.0 } else { tempo };
        let t = v(s).length();
        zeigen(s, kurs, 0.0);
        s.tick(&Eingabe { vor: if t < soll && j(s).hebel < 0.30 { 1.0 } else if t > soll { -1.0 } else { 0.0 }, bremse: t > soll + 2.0, ..NICHTS });
    }
    false
}

fn platz(c: &mut Ctx, art: Art, g: &Arc<Gelaende>) -> Result<(), String> {
    let n = art.name();
    // ---- the runway: level, of concrete, nothing on it, nothing in its way in
    let mut ab = 0.0f64;
    for k in 0..=180 {
        for x in [-21.0, 0.0, 21.0] {
            let (x, z) = (BAHN_X + x, BAHN_Z[0] + 10.0 * k as f64);
            ab = ab.max((g.hoehe(x, z) - PLATZ_Y).abs());
            if k > 0 && k < 180 {
                c.check(g.beton_da(x, z), || format!("die Startbahn hat bei {x:.0}, {z:.0} keinen Beton"));
            }
        }
    }
    c.check(ab < 0.02, || format!("die Startbahn ist {ab:.2} m uneben"));
    for ende in [-1.0, 1.0] {
        let z0 = if ende < 0.0 { BAHN_Z[0] } else { BAHN_Z[1] };
        for k in 0..120 {
            let d = 10.0 * k as f64;
            for q in [-40.0, 0.0, 40.0] {
                let (x, z) = (BAHN_X + q, z0 + ende * d);
                let h = g.hoehe(x, z) - PLATZ_Y;
                c.check(h < 2.0 + 0.025 * d, || format!("vor der Startbahn steht bei {x:.0}, {z:.0} der Boden {h:.1} m hoch"));
            }
        }
    }
    let nah = g.baeume.iter().chain(&g.ferne).filter(|b| b.art < 2 && (b.ort.x - BAHN_X).abs() < 50.0 && b.ort.z > BAHN_Z[0] - 600.0 && b.ort.z < BAHN_Z[1] + 600.0).count();
    c.check(nah == 0, || format!("{nah} Bäume an der Startbahn"));
    // ---- from its place to the runway's south end
    let mut s = am_platz(art, g)?;
    // (on its stand on the apron, or on the flight line north of it)
    let linie = art.aus_der_liste();
    let da = lage(&s).pos;
    let auf_linie = (da.x - flugplatz::LINIE_X).abs() < 0.6 && da.z > flugplatz::LINIE[1] && da.z < flugplatz::LINIE[3];
    c.check(if linie { auf_linie } else { (da - Vec3::new(STAND[0], PLATZ_Y, STAND[1])).length() < 0.6 }, || format!("{n} steht nicht auf seinem Platz"));
    lauf(&mut s, 60 * 6, &NICHTS);
    // (from the flight line: out of its row onto the taxiway, past the apron)
    let [z1, z2] = if linie { [da.z + 6.0, da.z + 44.0] } else { [432.0, 470.0] };
    let mut da = true;
    for (x, z, tempo, nah) in [(-1012.0, z1, 6.0, 8.0), (-1030.0, z2, 7.0, 9.0), (-1030.0, 740.0, 14.0, 12.0), (-1046.0, 786.0, 6.0, 9.0), (-1104.0, 784.0, 7.0, 9.0), (BAHN_X, 730.0, 6.0, 8.0)] {
        da &= rollen_nach(&mut s, x, z, tempo, nah);
    }
    let l = lage(&s).pos;
    c.check(da && p(&s).schaden.struktur > 0.999 && (l.x - BAHN_X).abs() < 12.0, || format!("{n}: es rollt nicht zur Startbahn, es steht bei {:.0}, {:.0}", l.x, l.z));
    rollen_nach(&mut s, BAHN_X, 640.0, 8.0, 8.0);
    let k = haltung(&lage(&s))[0];
    c.check(k.abs() < 8.0, || format!("{n}: auf der Bahn zeigt es {k:.0} Grad an Norden vorbei"));
    // ---- up, over the wall at the edge, round to the west, and down again on the same runway
    let z0 = lage(&s).pos.z;
    while !p(&s).zerstoert() && j(&s).boden && lage(&s).pos.z > BAHN_Z[0] {
        let o = lage(&s).pos;
        let hoch = if v(&s).length() > 62.0 { 9.0 } else { 0.0 };
        zeigen(&mut s, ((BAHN_X - o.x) * 0.15).clamp(-4.0, 4.0), hoch);
        s.tick(&Eingabe { vor: 1.0, ..NICHTS });
    }
    let weg = z0 - lage(&s).pos.z;
    c.check(!p(&s).zerstoert() && weg < 800.0, || format!("{n}: der Start auf dem Platz braucht {weg:.0} m"));
    lauf(&mut s, 60 * 16, &NICHTS);
    c.check(lage(&s).pos.y > 120.0 && lage(&s).pos.z < -1276.0, || format!("{n}: es kommt nicht über den Rand: {:?}", lage(&s).pos));
    mit(&mut s, |j| j.hebel = 0.6);
    let runde = [(-4200.0, -2600.0, 700.0), (-5200.0, 2500.0, 620.0), (-3200.0, 6400.0, 480.0), (-1120.0, 6600.0, 330.0)];
    let mut gut = true;
    for (x, z, y) in runde {
        let mut nah = false;
        for _ in 0..60 * 90 {
            let o = lage(&s).pos;
            let d = Vec3::new(x - o.x, 0.0, z - o.z);
            if d.length() < 500.0 {
                nah = true;
                break;
            }
            zeigen(&mut s, atan2(d.x, -d.z) / GRAD, (atan2(y - o.y, 900.0) / GRAD).clamp(-12.0, 20.0));
            let t = v(&s).length();
            s.tick(&Eingabe { vor: if t < 130.0 { 1.0 } else if t > 150.0 { -1.0 } else { 0.0 }, ..NICHTS });
        }
        gut &= nah;
    }
    c.check(gut && !p(&s).zerstoert(), || format!("{n}: die Platzrunde gelingt nicht: {:?}", lage(&s).pos));
    s.tick(&Eingabe { arbeit: true, ..NICHTS });
    let a = flugplatz::anflug(lage(&s).pos, Vec3::new(0.0, 0.0, -1.0));
    c.check(a.nummer == "36", || String::from("der Anflug von Süden führt zur falschen Bahn"));
    let (mut k, mut sinkt) = (0, 0.0);
    while !j(&s).boden && !p(&s).zerstoert() && k < 60 * 180 {
        let o = lage(&s).pos;
        let [weit, rechts, _] = a.ablage(o);
        // (the mark a little ahead on the path, on through the ground at its end)
        let vor = 450.0;
        let hoch = (weit - vor) * 0.0524 + PLATZ_Y - o.y;
        zeigen(&mut s, (atan2(-rechts * 1.6, 900.0) / GRAD).clamp(-35.0, 35.0), atan2(hoch, vor) / GRAD);
        sinkt = v(&s).y;
        s.tick(&NICHTS);
        k += 1;
    }
    let o = lage(&s).pos;
    c.check(j(&s).boden && (o.x - BAHN_X).abs() < 14.0 && o.z < BAHN_Z[1] && o.z > 0.0, || format!("{n}: es setzt bei {:.0}, {:.0} auf", o.x, o.z));
    for i in 0..60 * 40 {
        let o = lage(&s).pos;
        zeigen(&mut s, ((BAHN_X - o.x) * 0.3).clamp(-4.0, 4.0), 0.0);
        s.tick(&Eingabe { kuppeln: i == 15 && art.jet().is_some_and(|w| w.schirm > 0.0), bremse: true, vor: -1.0, ..NICHTS });
        if v(&s).length() < 0.3 {
            break;
        }
    }
    let rollt = o.z - lage(&s).pos.z;
    c.check(p(&s).schaden.struktur > 0.99 && v(&s).length() < 0.4 && lage(&s).pos.z > BAHN_Z[0], || format!("{n}: es kommt auf der Bahn nicht zum Stehen ({rollt:.0} m)"));
    c.check(s.panzer_aussteigen(), || format!("{n}: nach der Landung kann man nicht aussteigen"));
    c.note(&format!("{n} auf dem Platz: Start nach {weg:.0} m, Landung bei z = {:.0} mit {:.1} m/s Sinken, steht nach {rollt:.0} m", o.z, -sinkt));
    Ok(())
}

fn std_note(s: &Spiel) -> bool {
    crate::flag("--viel") && s.takt.is_multiple_of(60)
}

fn rand(c: &mut Ctx, art: Art, g: &Arc<Gelaende>) -> Result<(), String> {
    let n = art.name();
    let mut s = am_platz(art, g)?;
    lauf(&mut s, 60 * 6, &NICHTS);
    let (k, m) = (p(&s).koerper, p(&s).bau.mitte);
    let mut weitest = 0.0f64;
    // ---- out over the edge of the air as fast as it goes, the mark never touched
    for kurs in [270.0, 35.0] {
        let (sn, cs) = sincos(kurs * GRAD);
        let d = Vec3::new(sn, 0.0, -cs);
        let rot = Quat::from_axis_angle(Vec3::Y, atan2(d.x, d.z));
        s.sim.set_iso(k, Iso::new(d * 9000.0 + Vec3::new(0.0, 900.0, 0.0) + rot.rotate(m), rot));
        s.sim.set_velocity(k, d * 330.0, Vec3::ZERO);
        mit(&mut s, |j| (j.hebel, j.fahrwerk, j.unten, j.boden) = (1.4, 0.0, false, false));
        zeigen(&mut s, kurs, 0.0);
        let (mut grob, mut heim) = (0.0f64, f64::MIN);
        for _ in 0..60 * 75 {
            s.tick(&NICHTS);
            let o = lage(&s).pos;
            weitest = weitest.max(sqrt(o.x * o.x + o.z * o.z));
            grob = grob.max(j(&s).last);
            // (it came round once; a fast one is at the next edge again before the time is up)
            heim = heim.max(v(&s).dot(Vec3::new(-o.x, 0.0, -o.z).normalize_or_zero()));
        }
        let o = lage(&s).pos;
        c.check(heim > 50.0 || sqrt(o.x * o.x + o.z * o.z) < LUFTRAUM.umkehr + 900.0, || format!("{n}: am Rand dreht es nicht um ({:.0}, {:.0})", o.x, o.z));
        c.check(grob < 7.0, || format!("{n}: am Rand wird es mit {grob:.1} g herumgerissen"));
    }
    c.check(weitest < LUFTRAUM.weit + 700.0, || format!("{n}: es kommt {weitest:.0} m weit"));
    // ---- up to the ceiling
    zeigen(&mut s, 0.0, 60.0);
    let mut hoch = 0.0f64;
    for _ in 0..60 * 90 {
        let o = lage(&s).pos;
        let kurs = atan2(-o.x, o.z) / GRAD;
        zeigen(&mut s, kurs, 45.0);
        s.tick(&NICHTS);
        hoch = hoch.max(lage(&s).pos.y);
        if std_note(&s) {
            c.note(&format!("{:.0} m, {:.0} m/s, steigt {:.0}, {:.1} g, {:.1} Grad, {:.0} Grad schräg", lage(&s).pos.y, v(&s).length(), v(&s).y, j(&s).last, j(&s).alpha / GRAD, haltung(&lage(&s))[2]));
        }
    }
    c.check(hoch < LUFTRAUM.decke + 200.0 && hoch > LUFTRAUM.decke - 600.0, || format!("{n}: es steigt auf {hoch:.0} m"));
    // ---- the land beyond: smooth where the map's own turns into it, the parcel found is the nearest one
    let mut sprung = 0.0f64;
    for i in 0..400 {
        let r = 1300.0 + 5.0 * i as f64;
        sprung = sprung.max((g.hoehe(r, 37.0) - g.hoehe(r + 5.0, 37.0)).abs());
    }
    c.check(sprung < 2.5, || format!("das Land hat jenseits der Karte einen Sprung von {sprung:.1} m"));
    let mut arten = [0u32; 10];
    for i in -40..40i64 {
        for k in -40..40i64 {
            let a = flugplatz::flur(i as f64 * 300.0, k as f64 * 300.0);
            let s0 = flugplatz::stelle(a.0, a.1);
            let d = |q: [f64; 2]| (q[0] - i as f64 * 300.0) * (q[0] - i as f64 * 300.0) + (q[1] - k as f64 * 300.0) * (q[1] - k as f64 * 300.0);
            c.check((-3..=3).all(|u| (-3..=3).all(|w| d(flugplatz::stelle(a.0 + u, a.1 + w)) >= d(s0) - 1e-9)), || format!("{a:?} ist nicht das nächste Stück"));
            arten[flugplatz::Flur::ALLE.iter().position(|x| *x == flugplatz::art(a.0, a.1)).unwrap_or(0)] += 1;
        }
    }
    let wald = (arten[0] + arten[1]) as f64 / 6400.0;
    c.check(wald > 0.25 && wald < 0.65 && arten.iter().all(|n| *n > 0), || format!("das weite Land: {arten:?}"));
    // ---- into a wood out there: he is out, it burns there
    let w = (0..2000).map(|i| [3000.0 + 40.0 * (i % 50) as f64, -4000.0 + 40.0 * (i / 50) as f64]).find(|q| { let f = flugplatz::flur(q[0], q[1]); flugplatz::art(f.0, f.1).wald() }).ok_or("kein Wald")?;
    let rot = Quat::from_axis_angle(Vec3::Y, core::f64::consts::PI);
    s.sim.set_iso(k, Iso::new(Vec3::new(w[0], g.hoehe(w[0], w[1]) + 300.0, w[1] + 250.0) + rot.rotate(m), rot));
    s.sim.set_velocity(k, Vec3::new(0.0, -120.0, -100.0), Vec3::ZERO);
    for _ in 0..60 * 12 {
        if s.modus == Modus::ImPanzer {
            zeigen(&mut s, 0.0, -50.0);
        }
        s.tick(&NICHTS);
        if s.schirm.is_some() {
            break;
        }
    }
    c.check(s.schirm.is_some(), || format!("{n}: im Wald draußen geschieht nichts"));
    for _ in 0..60 * 300 {
        s.tick(&NICHTS);
        if s.schirm.is_none() {
            break;
        }
    }
    let o = s.ort();
    c.check(s.modus == Modus::ZuFuss && o.x.abs() < 1270.0 && o.z.abs() < 1270.0, || format!("{n}: der Pilot steht bei {:.0}, {:.0}", o.x, o.z));
    c.note(&format!("{n}: es kommt {weitest:.0} m weit und {hoch:.0} m hoch; draußen {:.0} % Wald", 100.0 * wald));
    Ok(())
}

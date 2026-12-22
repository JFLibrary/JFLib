// t_schwimmen -- (Munster) game2 --test schwimmen: the vehicles that swim, without a window, driven by the game's own input
//
//   angaben     what each vehicle that swims says about it: where it pushes, where its pumps throw, the driver's eye over the raised vane
//   bereit      the key: vane, lids and pipes go out and home again, the driver's head comes out of the hatch and goes in again
//   tempo       at full throttle over the ground of the still water as fast as its measures say, ahead and astern; to both sides it turns
//   abdrift     without a hand on it it goes along with the current, level, and rocks a little
//   undicht     not ready it fills slowly and goes down; ready it stays dry
//   treffer     a shell through the hull under the water line: it fills and goes down, one through the turret does nothing; mended it is tight;
//               small holes the pumps keep up with
//   schuss      its gun fired to the side rocks it, and it comes to rest again
//   ueber       every one of them down the ramp, over the widest place and up the other bank, dry inside, its deck above the water
//   steil       where the bank is a wall it does not come out
//   ki          a crew of the computer's swims over the river to its enemy and puts its vane down again; one that cannot swim stays on its bank
//   glied       two cars with a joint between them (game2_core/glied.rs, the Viking): put up as one, they stand still, run straight, go round on one
//               circle, backwards without a jackknife; a wreck lets go of the other one

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::{Art, Bauart, Nutzen};
use game2_core::fluss::{FLUSS, RAMPEN, RAMPE_L, SPIEGEL, UFER_Y};
use game2_core::gefecht::Gefecht;
use game2_core::munster::Gelaende;
use game2_core::panzer::{Panzer, VORN};
use game2_core::sicht::Fahrersicht;
use game2_core::spiel::{Eingabe, Modus, Spiel};
use game2_core::wasser::Schub;
use physics::math::{atan2, sqrt};
use physics::{Iso, Vec3};

use crate::t_fluss::{panzer, spiel};
use crate::t_jet::NICHTS;
use crate::t_panzer::{ebene, lauf, neigung, GRAD, X};
use crate::Ctx;

pub fn run(c: &mut Ctx) {
    let gel = crate::app::munster_gelaende();
    let (teil, nur) = (crate::arg("--teil"), crate::arg("--art"));
    // (the front car stands for both)
    let alle: Vec<Arc<Bauart>> = match Bauart::alle() {
        Ok(b) => b.into_iter().filter(|b| b.wasser.schwimmt() && !b.nachlaeufer() && nur.as_deref().is_none_or(|n| n == b.art.datei())).collect(),
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    let mut lauf = |n: &str, f: &mut dyn FnMut(&mut Ctx) -> Result<(), String>| {
        if teil.as_deref().is_none_or(|t| t == n) {
            if let Err(e) = f(c) {
                c.check(false, || format!("{n}: {e}"));
            }
        }
    };
    lauf("angaben", &mut |c| angaben(c, &alle));
    lauf("bereit", &mut |c| alle.iter().try_for_each(|b| bereit(c, &gel, b.art)));
    lauf("tempo", &mut |c| alle.iter().try_for_each(|b| tempo(c, &gel, b)));
    lauf("abdrift", &mut |c| alle.iter().try_for_each(|b| abdrift(c, &gel, b)));
    lauf("undicht", &mut |c| alle.iter().try_for_each(|b| undicht(c, &gel, b.art)));
    lauf("treffer", &mut |c| treffer(c, &gel));
    lauf("schuss", &mut |c| schuss(c, &gel));
    lauf("ueber", &mut |c| alle.iter().try_for_each(|b| ueber(c, &gel, b.art)));
    lauf("steil", &mut |c| alle.iter().try_for_each(|b| steil(c, &gel, b)));
    lauf("ki", &mut |c| ki(c, &gel));
    lauf("glied", &mut |c| alle.iter().filter(|b| b.glied.is_some()).try_for_each(|b| glied(c, b.art)));
}

// ---- in the water

/// the middle of the widest place, the way the current goes there (to the south)
const MITTE: [f64; 2] = [945.0, 640.0];

/// one of them alone, laid on the water at a place as deep as it floats, the player in it at the wheel
fn schwimmend(g: &Arc<Gelaende>, art: Art, x: f64, z: f64, gier: f64, bereit: bool) -> Result<Spiel, String> {
    let mut s = spiel(g, &[(art, 848.0, 640.0, gier)])?;
    s.benutzen("panzer:0");
    lauf(&mut s, 20, &NICHTS);
    if bereit {
        s.tick(&Eingabe { hinlegen: true, ..NICHTS });
        lauf(&mut s, 60 * 16, &NICHTS);
    }
    let von = panzer(&s, 0).lage(&s.sim).pos;
    let n = s.gefecht.as_ref().map_or(0, |g| g.panzer.len());
    for k in 0..n {
        let id = panzer(&s, k).koerper;
        let l = s.sim.iso(id).ok_or("Körper")?;
        // (a little lower than it stood on its wheels: a metre and a quarter of it under the level)
        s.sim.set_iso(id, Iso::new(l.pos + Vec3::new(x - von.x, SPIEGEL - 1.25 - von.y, z - von.z), l.rot));
        s.sim.set_velocity(id, Vec3::ZERO, Vec3::ZERO);
    }
    lauf(&mut s, 60 * 4, &NICHTS);
    Ok(s)
}

/// its speed through the water (ahead), the level over its deck's edge (m: how much of it stands out)
fn durchs_wasser(s: &Spiel) -> f64 {
    let p = panzer(s, 0);
    p.wasser.nass.map_or(0.0, |n| n.fahrt.dot(p.lage(&s.sim).rot.rotate(VORN)))
}

fn freibord(p: &Panzer, l: &Iso) -> f64 {
    let oben = p.bau.wasser.rumpf.iter().map(|k| k.mitte.y + k.halb.y).fold(0.0, f64::max);
    p.wasser.spiegel.map_or(9.9, |y| l.transform_point(Vec3::new(0.0, oben, p.bau.mitte.z)).y - y)
}

fn gier(l: &Iso) -> f64 {
    let v = l.rot.rotate(VORN);
    atan2(v.x, v.z)
}

fn angaben(c: &mut Ctx, alle: &[Arc<Bauart>]) -> Result<(), String> {
    for b in alle {
        let (n, a) = (b.art.datei(), &b.wasser);
        let kmh = a.tempo.map(|v| 3.6 * v);
        c.check((5.0..13.0).contains(&kmh[0]) && kmh[1] > 1.5 && kmh[1] < 0.6 * kmh[0], || format!("{n}: {kmh:?} km/h im Wasser"));
        c.check(a.lenz.len() == 2 && a.lenz.iter().all(|p| p.x.abs() > 0.8 * (b.halb.x - 0.35) && p.y > 1.0), || format!("{n}: die Lenzrohre {:?}", a.lenz));
        c.check(b.gelenke.iter().any(|g| g.nutzen == Nutzen::Schwimmen), || format!("{n}: nichts klappt aus, wenn es schwimmbereit wird"));
        let schraube = b.gelenke.iter().filter(|g| g.nutzen == Nutzen::Propeller).count();
        c.check(a.schub == Schub::Kette || schraube >= 1 && a.punkte.iter().all(|p| p.z < -0.8 * b.halb.z), || format!("{n}: {schraube} Schrauben, sie schieben bei {:?}", a.punkte));
        // (who looks through periscopes puts his head out, and so does one whose windows the vane covers: over the slit, through a hatch he has)
        let luke = b.gelenke.iter().any(|g| matches!(g.name.as_str(), "fahrerluke" | "luke fahrer"));
        c.check((!b.fahrersicht().im_stahl() || a.auge.is_some()) && (a.auge.is_none() || luke), || format!("{n}: Sicht {:?}, das Auge über dem Schwallbrett {:?}", b.fahrersicht(), a.auge));
        if let Some(o) = a.auge {
            let d = o - b.sehschlitz;
            c.check(d.y > 0.05 && d.length() < 1.1, || format!("{n}: das Auge liegt {d:?} vom Sehschlitz"));
        }
    }
    c.check(alle.len() == 8 || crate::arg("--art").is_some(), || format!("{} Fahrzeuge schwimmen", alle.len()));
    Ok(())
}

fn bereit(c: &mut Ctx, g: &Arc<Gelaende>, art: Art) -> Result<(), String> {
    let n = art.name();
    let mut s = spiel(g, &[(art, 848.0, 640.0, OST)])?;
    s.benutzen("panzer:0");
    s.tick(&Eingabe { platz: Some(0), ..NICHTS });
    lauf(&mut s, 20, &NICHTS);
    let steht = |s: &Spiel, aus: bool| {
        let p = panzer(s, 0);
        p.bau.gelenke.iter().zip(&p.gelenke).filter(|(g, _)| g.nutzen == Nutzen::Schwimmen).all(|(g, w)| (*w - if aus { g.bis } else { g.ruhe }).abs() < 1e-6)
    };
    c.check(steht(&s, false) && !panzer(&s, 0).schwimmen.bereit && panzer(&s, 0).schaut_heraus().is_none(), || format!("{n}: vor dem Drücken steht schon etwas draußen"));
    s.tick(&Eingabe { hinlegen: true, ..NICHTS });
    let mut zeit = 0;
    while !panzer(&s, 0).schwimmen.fertig() && zeit < 60 * 20 {
        s.tick(&NICHTS);
        zeit += 1;
    }
    let p = panzer(&s, 0);
    let luke = p.bau.gelenke.iter().zip(&p.gelenke).find(|(g, _)| matches!(g.name.as_str(), "fahrerluke" | "luke fahrer")).map(|(g, w)| (*w - g.bis).abs() < 1e-6);
    let sekunden = zeit as f64 / 60.0;
    c.check(steht(&s, true) && (1.0..15.0).contains(&sekunden), || format!("{n}: nach {sekunden:.1} s ist nicht alles draußen"));
    let heraus = p.bau.wasser.auge.is_some();
    c.check(p.schaut_heraus().is_some() == heraus && (!heraus || luke == Some(true) && p.fahrersicht() == Fahrersicht::Luke), || format!("{n}: Fahrer schaut heraus: {:?}, seine Luke offen: {luke:?}", p.schaut_heraus()));
    let auge = p.ansicht(&s.sim).map(|v| v.eye.y - p.lage(&s.sim).pos.y);
    c.note(&format!("{n}: in {sekunden:.1} s schwimmbereit, das Auge {:.2} m hoch", auge.unwrap_or(0.0)));
    s.tick(&Eingabe { hinlegen: true, ..NICHTS });
    lauf(&mut s, 60 * 20, &NICHTS);
    c.check(steht(&s, false) && panzer(&s, 0).schaut_heraus().is_none(), || format!("{n}: zurück an Land bleibt etwas draußen"));
    Ok(())
}

fn tempo(c: &mut Ctx, g: &Arc<Gelaende>, b: &Bauart) -> Result<(), String> {
    let n = b.art.name();
    // (from the north end of the wide part down to the south)
    let mut s = schwimmend(g, b.art, 948.0, 560.0, core::f64::consts::PI, true)?;
    let ruhe = freibord(panzer(&s, 0), &panzer(&s, 0).lage(&s.sim));
    lauf(&mut s, 60 * 16, &Eingabe { vor: 1.0, ..NICHTS });
    let v = durchs_wasser(&s);
    let p = panzer(&s, 0);
    let (bord, schief) = (freibord(p, &p.lage(&s.sim)), neigung(&p.lage(&s.sim)));
    let [vor, zurueck] = b.wasser.tempo;
    c.check((v / vor - 1.0).abs() < 0.12, || format!("{n}: {:.1} km/h statt {:.1}", 3.6 * v, 3.6 * vor));
    c.check(ruhe > 0.08 && bord > 0.04 && schief < 7.0, || format!("{n}: ruhig {ruhe:.2} m Freibord, in voller Fahrt {bord:.2} m, {schief:.1} Grad schief"));
    // ---- to the right, to the left
    let mut dreht = [0.0; 2];
    for (k, seite) in [1.0, -1.0].into_iter().enumerate() {
        let mut s = schwimmend(g, b.art, 948.0, 610.0, core::f64::consts::PI, true)?;
        lauf(&mut s, 60 * 5, &Eingabe { vor: 1.0, seite, ..NICHTS });
        let a = gier(&panzer(&s, 0).lage(&s.sim));
        lauf(&mut s, 60, &Eingabe { vor: 1.0, seite, ..NICHTS });
        dreht[k] = game::camera::wrap_angle(gier(&panzer(&s, 0).lage(&s.sim)) - a) / GRAD;
    }
    c.check(dreht[0] < -4.0 && dreht[1] > 4.0 && (dreht[0] + dreht[1]).abs() < 3.0 && dreht[1] < 40.0, || format!("{n}: im Wasser dreht es {:.1} und {:.1} Grad in der Sekunde", dreht[0], dreht[1]));
    let mut s = schwimmend(g, b.art, 948.0, 660.0, core::f64::consts::PI, true)?;
    lauf(&mut s, 60 * 14, &Eingabe { vor: -1.0, ..NICHTS });
    let r = -durchs_wasser(&s);
    c.check((r / zurueck - 1.0).abs() < 0.2, || format!("{n}: rückwärts {:.1} km/h statt {:.1}", 3.6 * r, 3.6 * zurueck));
    c.note(&format!("{n}: {:.1} km/h, zurück {:.1}, dreht {:.0} Grad/s, Freibord {ruhe:.2} m, in Fahrt {bord:.2} m, {schief:.1} Grad", 3.6 * v, 3.6 * r, dreht[1]));
    Ok(())
}

fn abdrift(c: &mut Ctx, g: &Arc<Gelaende>, b: &Bauart) -> Result<(), String> {
    let n = b.art.name();
    let mut s = schwimmend(g, b.art, 948.0, 600.0, OST, true)?;
    let von = panzer(&s, 0).lage(&s.sim).pos;
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for _ in 0..60 * 20 {
        s.tick(&NICHTS);
        let l = panzer(&s, 0).lage(&s.sim);
        let y = l.rot.rotate(VORN).y;
        (lo, hi) = (lo.min(y), hi.max(y));
    }
    let p = panzer(&s, 0);
    let l = p.lage(&s.sim);
    let f = g.stroemung(0.5 * (von.x + l.pos.x), 0.5 * (von.z + l.pos.z));
    let (weit, soll) = (l.pos.z - von.z, 20.0 * f[1]);
    c.check(weit > 0.7 * soll && weit < 1.2 * soll && soll > 2.0, || format!("{n}: in 20 s treibt es {weit:.1} m, die Strömung {soll:.1} m"));
    c.check(neigung(&l) < 4.0 && p.wasser.rumpf.voll < 0.004, || format!("{n}: treibend {:.1} Grad schief, {:.1} % voll", neigung(&l), 100.0 * p.wasser.rumpf.voll));
    let nickt = (hi - lo) / GRAD;
    c.check((0.05..6.0).contains(&nickt), || format!("{n}: in den kleinen Wellen nickt es {nickt:.2} Grad"));
    Ok(())
}

fn undicht(c: &mut Ctx, g: &Arc<Gelaende>, art: Art) -> Result<(), String> {
    let n = art.name();
    let mut s = schwimmend(g, art, MITTE[0], MITTE[1], OST, false)?;
    let mut unter = None;
    let nach = |s: &Spiel| 100.0 * panzer(s, 0).wasser.rumpf.voll;
    lauf(&mut s, 60 * 10, &NICHTS);
    let zehn = nach(&s);
    for t in 0..60 * 400 {
        s.tick(&NICHTS);
        if panzer(&s, 0).wasser.verloren() {
            unter = Some(10.0 + t as f64 / 60.0);
            break;
        }
    }
    c.check(zehn > 1.0 && zehn < 12.0, || format!("{n}: ohne Vorbereitung in 10 s {zehn:.1} % voll"));
    c.check(unter.is_some_and(|t| (35.0..400.0).contains(&t)), || format!("{n}: ohne Vorbereitung sinkt es nach {unter:?} s"));
    lauf(&mut s, 60 * 20, &NICHTS);
    let y = panzer(&s, 0).lage(&s.sim).pos.y;
    c.check(y < SPIEGEL - 1.8 && s.modus == Modus::ZuFuss, || format!("{n}: untergegangen liegt es bei {:.1} m unter dem Spiegel, der Spieler {:?}", SPIEGEL - y, s.modus));
    let mut s = schwimmend(g, art, MITTE[0], MITTE[1], OST, true)?;
    lauf(&mut s, 60 * 60, &NICHTS);
    let trocken = nach(&s);
    c.check(trocken < 0.5 && panzer(&s, 0).treibt(), || format!("{n}: schwimmbereit nach einer Minute {trocken:.1} % voll"));
    c.note(&format!("{n}: ohne Vorbereitung nach 10 s {zehn:.1} % voll, verloren nach {:.0} s", unter.unwrap_or(f64::NAN)));
    Ok(())
}

/// their guns empty: it is about where they are, not about who hits whom
fn kalt(s: &mut Spiel) {
    let Some(g) = s.gefecht.as_mut() else { return };
    for p in g.panzer.iter_mut() {
        p.waffen.iter_mut().for_each(|w| (w.vorrat, w.drin) = (0, 0));
        p.mg.iter_mut().for_each(|m| (m.gurt, m.vorrat) = (0, 0));
        p.nebel = 0;
    }
}

/// a shell of this kind from the left into the first vehicle at that height over its ground line
fn beschiessen(s: &mut Spiel, w: game2_core::waffen::Waffe, hoch: f64) {
    let l = panzer(s, 0).lage(&s.sim);
    let o = l.transform_point(Vec3::new(9.0, hoch, -0.6));
    let d = (l.transform_point(Vec3::new(0.0, hoch, -0.6)) - o).normalize_or_zero();
    if let Some(g) = s.gefecht.as_mut() {
        let nr = 70_000 + g.panzer[0].schwimmen.loecher.len() as u32;
        g.geschosse.push(game2_core::gefecht::Geschoss { nr, waffe: w, von: 1, ort: o, v: d * w.v0, weit: 0.0, durchschlag: w.durchschlag, prall: 0, ziel: None, koeder: None, leucht: true });
    }
    lauf(s, 6, &NICHTS);
}

fn treffer(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let alle: Vec<_> = Bauart::alle()?.iter().flat_map(|b| b.w.waffen.to_vec()).collect();
    let gross = *alle.iter().find(|w| w.spreng == 0.0 && w.kaliber > 100.0 && w.durchschlag > 200.0).ok_or("keine Panzergranate")?;
    let klein = *alle.iter().find(|w| (12.0..16.0).contains(&w.kaliber) && w.durchschlag > 12.0).ok_or("kein schweres MG")?;
    let neu = || -> Result<Spiel, String> {
        let mut s = schwimmend(g, Art::Fuchs, MITTE[0], MITTE[1], OST, true)?;
        // (who fires stands on the bank)
        let o = (Vec3::new(1030.0, g.hoehe(1030.0, 640.0) + 0.05, 640.0), OST);
        s.panzer_dazu(Art::Leopard, o, o);
        lauf(&mut s, 30, &NICHTS);
        // (a hit starts a fight: the other crew has nothing to fire)
        kalt(&mut s);
        Ok(s)
    };
    let halten = Eingabe { bremse: true, ..NICHTS };
    // ---- a tank's shell, a metre over the ground line: well under the level
    let mut s = neu()?;
    beschiessen(&mut s, gross, 1.0);
    let (n, heil) = (panzer(&s, 0).schwimmen.loecher.len(), !panzer(&s, 0).zerstoert());
    let mut nach = None;
    for t in 0..60 * 240 {
        s.tick(&halten);
        if panzer(&s, 0).wasser.verloren() {
            nach = Some(t as f64 / 60.0);
            break;
        }
    }
    c.check(n == 1 && (!heil || nach.is_some_and(|t| (8.0..240.0).contains(&t))), || format!("ein Treffer mit {} mm unter der Wasserlinie: {n} Löcher, heil: {heil}, gesunken nach {nach:?} s", gross.kaliber));
    c.note(&format!("Fuchs: ein Loch von {} mm, verloren nach {:.0} s", gross.kaliber, nach.unwrap_or(f64::NAN)));
    // ---- a heavy machine gun's bullets: the pumps keep up
    let mut s = neu()?;
    for _ in 0..3 {
        beschiessen(&mut s, klein, 1.0);
    }
    let n = panzer(&s, 0).schwimmen.loecher.len();
    lauf(&mut s, 60 * 60, &halten);
    let voll = panzer(&s, 0).wasser.rumpf.voll;
    c.check(n == 3 && voll < 0.02 && !panzer(&s, 0).wasser.abgesoffen, || format!("{n} Löcher von {} mm: nach einer Minute {:.1} % voll", klein.kaliber, 100.0 * voll));
    // ---- mended
    if let Some(g) = s.gefecht.as_mut() {
        for _ in 0..4 {
            g.panzer[0].reparieren();
        }
    }
    c.check(panzer(&s, 0).schwimmen.loecher.is_empty(), || String::from("nach dem Reparieren hat er noch Löcher"));
    // ---- through the roof's edge: nothing the water finds
    let mut s = neu()?;
    let dach = panzer(&s, 0).bau.dach;
    beschiessen(&mut s, klein, dach + 0.25);
    c.check(panzer(&s, 0).schwimmen.loecher.is_empty(), || String::from("ein Schuss über dem Dach macht ein Leck im Rumpf"));
    Ok(())
}

fn schuss(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    for art in [Art::Bmp3, Art::Btr4] {
        let n = art.name();
        let mut s = schwimmend(g, art, MITTE[0], MITTE[1], OST, true)?;
        s.tick(&Eingabe { platz: Some(1), ..NICHTS });
        // (the gun to the side)
        if let Some(g) = s.gefecht.as_mut() {
            g.panzer[0].turm = 90.0 * GRAD;
        }
        lauf(&mut s, 60 * 3, &NICHTS);
        let quer = |s: &Spiel| panzer(s, 0).lage(&s.sim).rot.rotate(Vec3::X).y / GRAD;
        let schwankt = |s: &mut Spiel, sekunden: u32, e: &Eingabe| {
            let (mut lo, mut hi) = (f64::MAX, f64::MIN);
            for _ in 0..60 * sekunden {
                s.tick(e);
                let q = quer(s);
                (lo, hi) = (lo.min(q), hi.max(q));
            }
            hi - lo
        };
        let vorher = schwankt(&mut s, 4, &NICHTS);
        let feuer = Eingabe { feuer: true, halten: true, ..NICHTS };
        s.tick(&feuer);
        let mit = schwankt(&mut s, 3, &Eingabe { feuer: false, ..feuer });
        lauf(&mut s, 60 * 10, &NICHTS);
        let nachher = schwankt(&mut s, 4, &NICHTS);
        let gefeuert = panzer(&s, 0).schuss.is_some();
        c.check(gefeuert && mit > vorher + 0.25 && mit < 14.0 && nachher < 0.6 * mit + 0.1, || format!("{n}: gefeuert {gefeuert}, es schwankt vorher {vorher:.2}, beim Schießen {mit:.2}, danach {nachher:.2} Grad"));
        c.note(&format!("{n}: schwankt vorher {vorher:.2}, beim Schießen {mit:.2}, danach {nachher:.2} Grad"));
    }
    Ok(())
}

/// (t_schwimmen_bilder.rs) the same for the vehicle the player is in
pub(crate) fn nach_mir(s: &Spiel, ziel: [f64; 2], hoechstens: f64) -> Eingabe {
    let k = s.gefecht.as_ref().map_or(0, |g| g.mein);
    steuern(s, k, ziel, hoechstens)
}

/// the driver steers for a place: straight on with a correction for the current -> what he does
fn nach(s: &Spiel, ziel: [f64; 2], hoechstens: f64) -> Eingabe {
    steuern(s, 0, ziel, hoechstens)
}

fn steuern(s: &Spiel, k: usize, ziel: [f64; 2], hoechstens: f64) -> Eingabe {
    let l = panzer(s, k).lage(&s.sim);
    let w = game2_core::panzer::im_rumpf(&l, Vec3::new(ziel[0], l.pos.y, ziel[1]) - l.pos)[0];
    let v = panzer(s, k).tempo(&s.sim);
    Eingabe { vor: if v < hoechstens { 1.0 } else { 0.0 }, seite: (-2.4 * w).clamp(-1.0, 1.0), ..NICHTS }
}

fn ueber(c: &mut Ctx, g: &Arc<Gelaende>, art: Art) -> Result<(), String> {
    let n = art.name();
    let (von, bis) = (RAMPEN[1].0, RAMPEN[3].0);
    let mut s = spiel(g, &[(art, von[0] - 16.0, von[1], OST)])?;
    s.benutzen("panzer:0");
    lauf(&mut s, 20, &NICHTS);
    s.tick(&Eingabe { hinlegen: true, ..NICHTS });
    lauf(&mut s, 60 * 15, &NICHTS);
    // (down the ramp; over the river to the foot of the other one; up)
    let punkte = [[von[0] + RAMPE_L, von[1]], [bis[0] - RAMPE_L - 6.0, bis[1]], [bis[0] - 8.0, bis[1]], [bis[0] + 14.0, bis[1]]];
    let (mut am, mut bord, mut schief, mut voll, mut geschwommen, mut zeit) = (0, f64::MAX, 0.0f64, 0.0f64, 0, 0);
    let hinten = panzer(&s, 0).bau.glied.is_some();
    while am < punkte.len() && zeit < 60 * 150 {
        let e = nach(&s, punkte[am], if panzer(&s, 0).treibt() { 99.0 } else { 3.2 });
        s.tick(&e);
        zeit += 1;
        let p = panzer(&s, 0);
        let l = p.lage(&s.sim);
        if (l.pos.x - punkte[am][0]).abs() < 4.0 && (l.pos.z - punkte[am][1]).abs() < 7.0 {
            am += 1;
        }
        for k in 0..=usize::from(hinten) {
            let p = panzer(&s, k);
            let l = p.lage(&s.sim);
            voll = voll.max(p.wasser.rumpf.voll);
            schief = schief.max(neigung(&l));
            if p.treibt() {
                bord = bord.min(freibord(p, &l));
            }
        }
        geschwommen += u32::from(p.treibt());
    }
    let p = panzer(&s, 0);
    let l = p.lage(&s.sim);
    let sekunden = zeit as f64 / 60.0;
    c.check(am == punkte.len() && p.wasser.tiefe <= 0.0 && (l.pos.y - UFER_Y).abs() < 0.6, || format!("{n}: nach {sekunden:.0} s am {am}. Punkt, x {:.0}, z {:.0}, {:.2} m tief", l.pos.x, l.pos.z, p.wasser.tiefe));
    c.check(geschwommen > 60 * 8 && bord > 0.0 && schief < 16.0 && voll < 0.03, || format!("{n}: {:.0} s geschwommen, Freibord mindestens {bord:.2} m, {schief:.0} Grad schief, {:.1} % voll", geschwommen as f64 / 60.0, 100.0 * voll));
    if hinten {
        let [spalt, knick] = gelenk(&s);
        c.check(spalt < 0.08 && knick.abs() < 25.0, || format!("{n}: am anderen Ufer {spalt:.2} m Spalt, {knick:.0} Grad Knick"));
    }
    c.note(&format!("{n}: in {sekunden:.0} s hinüber, davon {:.0} s geschwommen, Freibord mindestens {bord:.2} m, höchstens {schief:.0} Grad schief", geschwommen as f64 / 60.0));
    Ok(())
}

fn steil(c: &mut Ctx, g: &Arc<Gelaende>, b: &Bauart) -> Result<(), String> {
    // (the steepest place of the west bank where it is deep enough to float right before it)
    let n = b.art.name();
    let (mut steigt, mut x, mut z) = (0.0, 0.0, 0.0);
    for w in FLUSS.windows(2) {
        for i in 0..6 {
            let t = i as f64 / 6.0;
            let (mx, mz) = (w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t);
            if mz.abs() > 1200.0 {
                continue;
            }
            let Some(kante) = (0..120).map(|k| mx - 0.5 * k as f64).find(|x| g.wasser(*x, mz) <= 0.0) else { continue };
            let s = (g.hoehe(kante - 2.0, mz) - g.hoehe(kante + 2.0, mz)) / 4.0;
            if s > steigt && g.wasser(kante + 5.0, mz) > 1.8 && g.wasser(kante + 24.0, mz) > 1.8 {
                (steigt, x, z) = (s, kante, mz);
            }
        }
    }
    let mut s = schwimmend(g, b.art, x + 22.0, z, -OST, true)?;
    for _ in 0..60 * 30 {
        let e = nach(&s, [x - 20.0, z], 99.0);
        s.tick(&e);
    }
    let l = panzer(&s, 0).lage(&s.sim);
    c.check(steigt > 0.45 && l.pos.x > x - 1.5 && l.pos.y < UFER_Y - 0.5, || format!("{n}: das Ufer steigt bei z = {z:.0} {steigt:.2} an, es steht bei x = {:.1} (Kante {x:.1}), {:.2} m hoch", l.pos.x, l.pos.y));
    Ok(())
}

fn ki(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    // (the BMP-3 is the one that fights with a crew of the computer's: Art::wartet; to the east, to the west)
    for (art, west, schwimmt) in [(Art::Bmp3, true, true), (Art::Bmp3, false, true), (Art::Leopard, true, false)] {
        let n = art.name();
        // (its enemy beyond the other bank, so far that it has to go nearer: from the bank it would fire over)
        let ((x, z), (dx, dz)) = if west { ((848.0, 600.0), (1225.0, 640.0)) } else { ((1100.0, 640.0), (700.0, 620.0)) };
        let mut s = spiel(g, &[(art, x, z, if west { OST } else { -OST }), (Art::Jeep, dx, dz, OST)])?;
        s.figur.position = Vec3::new(0.0, g.hoehe(0.0, 600.0), 600.0);
        if let Some(g) = s.gefecht.as_mut() {
            for (k, p) in g.panzer.iter_mut().enumerate() {
                p.seite = k as u8;
            }
            g.an = true;
        }
        kalt(&mut s);
        let (mut voll, mut unfertig, mut drueben, mut tief) = (0.0f64, 0, None, 0.0f64);
        for t in 0..60 * 200 {
            // (the other one stays where he is)
            if let Some(g) = s.gefecht.as_mut() {
                g.panzer[1].schaden.kette = [1.0; 2];
                g.panzer[1].schaden.struktur = 1.0;
            }
            s.tick(&NICHTS);
            let p = panzer(&s, 0);
            voll = voll.max(p.wasser.rumpf.voll);
            tief = tief.max(p.wasser.tiefe);
            unfertig += u32::from(p.treibt() && !p.schwimmen.fertig());
            let l = p.lage(&s.sim);
            if (if west { l.pos.x > 1000.0 } else { l.pos.x < 893.0 }) && p.wasser.tiefe <= 0.0 && drueben.is_none() {
                drueben = Some(t);
            }
            if drueben.is_some_and(|d| t > d + 60 * 18) {
                break;
            }
        }
        let p = panzer(&s, 0);
        let o = p.lage(&s.sim).pos;
        if schwimmt {
            c.check(drueben.is_some() && unfertig == 0 && voll < 0.05, || format!("{n}: drüben {drueben:?}, steht bei {:.0}/{:.0}, {unfertig} Schritte unfertig geschwommen, {:.0} % voll", o.x, o.z, 100.0 * voll));
            c.check(!p.schwimmen.bereit, || format!("{n}: an Land bleibt das Schwallbrett oben"));
            c.note(&format!("{n}: die Mannschaft ist nach {:.0} s drüben", drueben.unwrap_or(0) as f64 / 60.0));
        } else {
            c.check(drueben.is_none() && tief < p.bau.wasser.watet && !p.wasser.abgesoffen, || format!("{n}: kann nicht schwimmen und war {tief:.2} m tief im Wasser, drüben {drueben:?}"));
        }
    }
    Ok(())
}

/// its front to the east
const OST: f64 = -0.5 * core::f64::consts::PI;

fn g(s: &Spiel) -> &Gefecht {
    s.gefecht.as_ref().unwrap_or_else(|| unreachable!())
}

fn lage(s: &Spiel, k: usize) -> Iso {
    g(s).panzer[k].lage(&s.sim)
}

// ---- two cars

/// how far the eye is from the pin (m), how far the front one is turned against the rear one (degrees, to the left)
fn gelenk(s: &Spiel) -> [f64; 2] {
    let (Some(a), Some(b)) = (g(s).haken_ort(&s.sim, 0), g(s).oese_ort(&s.sim, 1)) else { return [f64::NAN; 2] };
    let gier = |v: Vec3| atan2(v.x, v.z);
    [(a.0 - b.0).length(), game::camera::wrap_angle(gier(a.1) - gier(b.1)) / GRAD]
}

/// `sekunden` with this input -> the widest gap at the pin, the largest angle
fn fahrt(s: &mut Spiel, sekunden: f64, e: Eingabe) -> [f64; 2] {
    let mut r = [0.0f64; 2];
    for _ in 0..(sekunden * 60.0) as u32 {
        s.tick(&e);
        let [a, b] = gelenk(s);
        r = [r[0].max(a), r[1].max(b.abs())];
    }
    r
}

fn glied(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let neu = || -> Result<Spiel, String> {
        let mut s = ebene()?;
        let o = (Vec3::new(X, 0.0, 0.0), 0.0);
        s.panzer_dazu(art, o, o);
        lauf(&mut s, 90, &Eingabe::default());
        Ok(s)
    };
    let mut s = neu()?;
    c.check(g(&s).panzer.len() == 2 && g(&s).hinterer(0) == Some(1) && g(&s).vorderer(1) == 0, || format!("{n}: {} Wagen", g(&s).panzer.len()));
    if g(&s).panzer.len() != 2 {
        return Ok(());
    }
    let haengt = |s: &Spiel| g(s).panzer[1].zug.as_ref().is_some_and(|z| z.haengt());
    c.check(haengt(&s) && gelenk(&s)[0] < 0.03, || format!("{n}: nach dem Aufstellen hängen die Wagen nicht aneinander ({:.3} m)", gelenk(&s)[0]));
    // ---- it stands, empty
    let von = [lage(&s, 0).pos, lage(&s, 1).pos];
    lauf(&mut s, 60 * 10, &Eingabe::default());
    for k in 0..2 {
        let l = lage(&s, k);
        c.check((l.pos - von[k]).length() < 0.02 && neigung(&l) < 1.0, || format!("{n}, Wagen {k}: in 10 s {:.3} m gewandert, {:.1} Grad schief", (l.pos - von[k]).length(), neigung(&l)));
    }
    // ---- one gets into the front one, whichever of the two one uses
    s.benutzen("panzer:1");
    lauf(&mut s, 20, &Eingabe::default());
    c.check(g(&s).mein == 0, || format!("{n}: man sitzt im hinteren Wagen"));
    let gerade = fahrt(&mut s, 14.0, Eingabe { vor: 1.0, ..Eingabe::default() });
    let v = s.panzer().map_or(0.0, |p| p.tempo(&s.sim));
    c.check(v > 0.7 * art.werte().vor && gerade[0] < 0.06 && gerade[1] < 3.0, || format!("{n}: geradeaus {v:.1} m/s, Spalt {:.3} m, Knick {:.1} Grad", gerade[0], gerade[1]));
    // ---- round: both on one circle
    let mut s = neu()?;
    s.benutzen("panzer:0");
    let mut kreise = String::new();
    for (vor, seite) in [(0.35, 1.0), (0.35, -1.0), (-0.6, 1.0)] {
        lauf(&mut s, 60 * 3, &Eingabe { bremse: true, ..Eingabe::default() });
        fahrt(&mut s, 9.0, Eingabe { vor, seite, ..Eingabe::default() });
        // (the middle of the circle from three places of the front one)
        let mut p = [[Vec3::ZERO; 3]; 2];
        let mut weit = [0.0f64; 2];
        for i in 0..3 {
            for (k, p) in p.iter_mut().enumerate() {
                p[i] = lage(&s, k).pos;
            }
            let w = fahrt(&mut s, 2.0, Eingabe { vor, seite, ..Eingabe::default() });
            weit = [weit[0].max(w[0]), weit[1].max(w[1])];
        }
        let r = p.map(|p| radius(p));
        let winkel = gelenk(&s)[1];
        kreise.push_str(&format!(" {vor:+.2}/{seite:+.0}: {:.1} und {:.1} m, {winkel:+.0} Grad;", r[0], r[1]));
        c.check(r[0] > 5.5 && r[0] < 13.0 && (r[0] - r[1]).abs() < 1.2, || format!("{n}, {vor}/{seite}: die Wagen fahren Kreise von {:.1} und {:.1} m", r[0], r[1]));
        c.check(weit[0] < 0.06 && weit[1] < 34.0 && winkel.abs() > 12.0, || format!("{n}, {vor}/{seite}: Spalt {:.3} m, Knick bis {:.1}, zuletzt {winkel:.1} Grad", weit[0], weit[1]));
    }
    // ---- and straight again, backwards too
    let zurueck = fahrt(&mut s, 8.0, Eingabe { vor: -1.0, ..Eingabe::default() });
    let am_ende = gelenk(&s)[1].abs();
    c.check(am_ende < 4.0 && zurueck[0] < 0.06, || format!("{n}: rückwärts geradeaus bleibt ein Knick von {am_ende:.1} Grad, Spalt {:.3} m", zurueck[0]));
    c.note(&format!("{n}: {v:.1} m/s geradeaus;{kreise} rückwärts danach {am_ende:.1} Grad"));
    // ---- the front one is a wreck: the rear one stands where it was
    if let Some(g) = s.gefecht.as_mut() {
        g.panzer[0].schaden.struktur = 0.0;
        g.panzer[0].schaden.ende = Some(game2_core::panzer::Untergang { ende: game2_core::panzer::Ende::Ausgebrannt, seit: 0.0, knall: false, wrack: true, turm_ab: None, stuerzt: false });
    }
    lauf(&mut s, 60 * 3, &Eingabe::default());
    let o = lage(&s, 1).pos;
    lauf(&mut s, 60 * 5, &Eingabe::default());
    c.check(!haengt(&s) && (lage(&s, 1).pos - o).length() < 0.05, || format!("{n}: nach dem Wrack hängt er noch: {}, er wandert {:.2} m", haengt(&s), (lage(&s, 1).pos - o).length()));
    Ok(())
}

/// the circle through three places
fn radius(p: [Vec3; 3]) -> f64 {
    let l = |a: Vec3, b: Vec3| sqrt((a.x - b.x) * (a.x - b.x) + (a.z - b.z) * (a.z - b.z));
    let (a, b, d) = (l(p[0], p[1]), l(p[1], p[2]), l(p[0], p[2]));
    let f = ((p[1].x - p[0].x) * (p[2].z - p[0].z) - (p[2].x - p[0].x) * (p[1].z - p[0].z)).abs();
    if f > 1e-6 { a * b * d / (2.0 * f) } else { f64::INFINITY }
}

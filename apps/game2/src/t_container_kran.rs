// t_container_kran -- (Munster) game2 --test container, its third part: what else takes a container and a flat rack (game2_core aufsatz_kran.rs): a crane
// lifts it off the ground, onto the ground, onto another one, onto the hook lorry and off it, onto the low-loader; which aeroplane's hold a hook
// lorry fits into with one on its back

use alloc::format;
use alloc::string::String;

use game2_core::bauart::{Art, Bauart};
use game2_core::container::{schief, Halt, CONTAINER, LADEPRITSCHE, SORTEN};
use game2_core::spiel::{Eingabe, Spiel};
use physics::{Iso, Vec3};

use crate::t_container::{ab, halt, mit_lkw, wo, X0};
use crate::t_jet::NICHTS;
use crate::t_kran::{absetzen, aufbauen, aufnehmen, hin, stand};
use crate::t_panzer::lauf;
use crate::Ctx;

pub fn run(c: &mut Ctx) {
    einige(c, &[]);
}

type Gruppe = (&'static str, fn(&mut Ctx) -> Result<(), String>);
const GRUPPEN: [Gruppe; 4] = [("boden", boden), ("wagen", wagen), ("tieflader", tieflader), ("flugzeug", flugzeug)];

pub fn einige(c: &mut Ctx, nur: &[&str]) {
    for (n, f) in GRUPPEN.iter().filter(|g| nur.is_empty() || nur.contains(&g.0)) {
        if let Err(e) = f(c) {
            c.check(false, || format!("Kran und Container, {n}: {e}"));
        }
    }
}

fn dazu(s: &mut Spiel, sorte: usize, inhalt: usize, x: f64, z: f64, gier: f64) -> usize {
    let g = s.gefecht.as_mut().unwrap_or_else(|| unreachable!());
    g.aufsaetze.dazu(&mut s.sim, sorte, inhalt, Vec3::new(X0 + x, 0.0, z), gier)
}

fn oben(s: &Spiel, n: usize) -> Vec3 {
    wo(s, n).transform_point(Vec3::new(0.0, 2.6, 0.0))
}

fn meldung(s: &Spiel) -> String {
    s.meldung.as_ref().map(|m| m.text.clone()).unwrap_or_default()
}

/// off the ground, turned with the crane, down on the ground; onto another one and off it
fn boden(c: &mut Ctx) -> Result<(), String> {
    for (sorte, inhalt) in [(CONTAINER, 0), (CONTAINER, 1), (LADEPRITSCHE, 0)] {
        let was = format!("{} mit Inhalt {inhalt}", SORTEN[sorte].name);
        let mut s = mit_lkw(Art::Kranwagen, Vec3::new(X0, 0.02, 0.0), 0.0)?;
        let n = dazu(&mut s, sorte, inhalt, 7.0, 2.0, 0.3);
        // (pallets on the rack: they stay where they are on it)
        let last = (sorte == LADEPRITSCHE).then(|| {
            let l = wo(&s, n);
            let g = s.gefecht.as_mut().unwrap_or_else(|| unreachable!());
            g.ladung.dazu(&mut s.sim, game2_core::ladung::sorte_nr("ladung_luftpalette").unwrap_or(0), l.transform_point(Vec3::new(0.0, 0.301, -0.8)), 0.3);
            g.ladung.stuecke.len() - 1
        });
        lauf(&mut s, 60, &NICHTS);
        let auf = |s: &Spiel| last.and_then(|k| s.gefecht.as_ref().and_then(|g| g.ladung.lagen(&s.sim)[k])).map_or(Iso::IDENTITY, |i| wo(s, n).inv_mul(&i));
        let stand_da = auf(&s);
        aufbauen(&mut s);
        let ziel = oben(&s, n);
        aufnehmen(&mut s, ziel, 62.0, 1.5).map_err(|e| format!("{was}: {e}"))?;
        let m = s.gefecht.as_ref().map_or(0.0, |g| g.als_was(&s.sim, n).masse);
        c.check(halt(&s, n) == Halt::Frei && (stand(&s).gewicht - m).abs() < 0.02 * m && schief(wo(&s, n).rot) < 0.03, || format!("{was} am Haken: {:?}, {:.0} von {m:.0} kg, {:.2} Grad", halt(&s, n), stand(&s).gewicht, schief(wo(&s, n).rot).to_degrees()));
        c.check(ab(&auf(&s), &stand_da).0 < 0.01, || format!("{was}: die Palette rutscht am Haken {:.3} m", ab(&auf(&s), &stand_da).0));
        // ---- somewhere else on the ground: it stands level, and stays
        let da = Vec3::new(X0 + 3.0, 0.0, -10.5);
        c.check(hin(&mut s, da, 62.0), || format!("{was}: der Ausleger kommt nicht hin"));
        lauf(&mut s, 60 * 6, &NICHTS);
        absetzen(&mut s).map_err(|e| format!("{was}: {e}"))?;
        let l = wo(&s, n);
        c.check(halt(&s, n) == (Halt::Steht { auf: None }) && schief(l.rot) < 1e-9 && l.pos.y.abs() < 0.002 && (l.pos - da).length() < 1.0, || format!("{was} abgesetzt: {:?}, {:.3} m hoch, {:.2} Grad, {:.2} m daneben: „{}“", halt(&s, n), l.pos.y, schief(l.rot).to_degrees(), (l.pos - da).length(), meldung(&s)));
        lauf(&mut s, 60 * 20, &NICHTS);
        c.check(wo(&s, n) == l && ab(&auf(&s), &stand_da).0 < 0.01, || format!("{was}: nach 20 s {:.4} m weiter", (wo(&s, n).pos - l.pos).length()));
        if sorte != CONTAINER {
            continue;
        }
        // ---- onto another one: exactly on its corners, whichever way it hung
        let u = dazu(&mut s, CONTAINER, 0, 7.6, 0.0, 0.2);
        let ziel = oben(&s, n);
        // (high up: the boom comes in on its way there, and the hook with it down)
        aufnehmen(&mut s, ziel, 62.0, 10.0).map_err(|e| format!("{was}, Stapel: {e}"))?;
        let ziel = wo(&s, u).pos;
        hin(&mut s, ziel, 62.0);
        lauf(&mut s, 60 * 6, &NICHTS);
        for _ in 0..60 * 60 {
            if stand(&s).last.is_some_and(|l| l.1) && stand(&s).ueber > 0.5 {
                break;
            }
            s.tick(&Eingabe { bremse: true, ..NICHTS });
        }
        lauf(&mut s, 60 * 4, &NICHTS);
        // (the men at the ropes turn it: until it lies along the other)
        for _ in 0..60 * 30 {
            let w = game2_core::container::gier(wo(&s, u).inv_mul(&wo(&s, n)).rot);
            let w = if w > 1.571 { w - core::f64::consts::PI } else if w < -1.571 { w + core::f64::consts::PI } else { w };
            if w.abs() < 0.05 {
                break;
            }
            s.tick(&Eingabe { kran: [0.0, -w.signum()], ..NICHTS });
        }
        lauf(&mut s, 60 * 3, &NICHTS);
        absetzen(&mut s).map_err(|e| format!("{was}, Stapel: {e}"))?;
        let soll = s.gefecht.as_ref().map_or(Iso::IDENTITY, |g| g.aufsaetze.obenauf(u, wo(&s, n).rot));
        c.check(halt(&s, n) == (Halt::Steht { auf: Some(u) }) && ab(&wo(&s, n), &soll).0 < 1e-9 && (wo(&s, n).pos.y - wo(&s, u).pos.y - 2.591).abs() < 1e-9, || format!("{was} gestapelt: {:?}, {:?} daneben: „{}“", halt(&s, n), ab(&wo(&s, n), &soll), meldung(&s)));
    }
    Ok(())
}

/// onto the hook lorry beside it, off it again; one with open doors stays where it is
fn wagen(c: &mut Ctx) -> Result<(), String> {
    let mut s = mit_lkw(Art::Kranwagen, Vec3::new(X0, 0.02, 0.0), 0.0)?;
    let o = (Vec3::new(X0 - 7.2, 0.02, 1.0), 0.0);
    s.panzer_dazu(Art::ContainerLkw, o, o);
    let n = dazu(&mut s, CONTAINER, 1, 7.0, 1.0, core::f64::consts::PI);
    lauf(&mut s, 60, &NICHTS);
    aufbauen(&mut s);
    // (its doors open: he does not sling it)
    if let Some(g) = s.gefecht.as_mut() {
        g.aufsaetze.alle[n].offen = true;
    }
    lauf(&mut s, 60 * 5, &NICHTS);
    let ziel = oben(&s, n);
    c.check(aufnehmen(&mut s, ziel, 62.0, 1.0).is_err() && halt(&s, n) == (Halt::Steht { auf: None }), || String::from("mit offenen Türen hebt der Kran ihn an"));
    if let Some(g) = s.gefecht.as_mut() {
        g.aufsaetze.alle[n].offen = false;
    }
    lauf(&mut s, 60 * 5, &NICHTS);
    aufnehmen(&mut s, ziel, 62.0, 3.2)?;
    let sitz = |s: &Spiel| s.gefecht.as_ref().map_or(Iso::IDENTITY, |g| g.panzer[1].lage(&s.sim).mul(&Iso::at(Vec3::new(0.0, 1.420, -1.920))));
    let ziel = sitz(&s).pos;
    hin(&mut s, ziel, 62.0);
    lauf(&mut s, 60 * 6, &NICHTS);
    let l = sitz(&s);
    drehen(&mut s, n, l);
    absetzen(&mut s)?;
    let d = ab(&wo(&s, n), &sitz(&s));
    let m = s.gefecht.as_ref().and_then(|g| s.sim.mass(g.panzer[1].koerper)).map_or(0.0, |m| m.mass);
    c.check(halt(&s, n) == Halt::Fahrzeug { k: 1 } && d.0 < 1e-6 && m > 24_000.0, || format!("vom Kran auf den Lkw: {:?}, {d:?} daneben, der Lkw wiegt {m:.0} kg: „{}“", halt(&s, n), meldung(&s)));
    // ---- and off it again
    let ziel = oben(&s, n);
    aufnehmen(&mut s, ziel, 62.0, 1.0)?;
    let m = s.gefecht.as_ref().and_then(|g| s.sim.mass(g.panzer[1].koerper)).map_or(0.0, |m| m.mass);
    c.check(halt(&s, n) == Halt::Frei && m < 20_000.0, || format!("vom Lkw herunter: {:?}, der Lkw wiegt {m:.0} kg", halt(&s, n)));
    Ok(())
}

/// the load turned on the hook until it lies as `ziel`
fn drehen(s: &mut Spiel, n: usize, ziel: Iso) {
    for _ in 0..60 * 40 {
        let w = game2_core::container::gier(ziel.inv_mul(&wo(s, n)).rot);
        if w.abs() < 0.04 {
            break;
        }
        s.tick(&Eingabe { kran: [0.0, -w.signum()], ..NICHTS });
    }
    lauf(s, 60 * 3, &NICHTS);
}

/// onto the low-loader: locked on its deck, a part of its weight; the train drives off with it
fn tieflader(c: &mut Ctx) -> Result<(), String> {
    let mut s = mit_lkw(Art::Kranwagen, Vec3::new(X0, 0.02, 0.0), 0.0)?;
    // (the train beside the crane, the deck's middle abreast of it)
    let h = game2_core::tieflader::hinter(&Bauart::lesen(Art::SltMammut)?, &Bauart::lesen(Art::SltTieflader)?).ok_or("kein Sattel")?;
    let a = (Vec3::new(X0 - 7.4, 0.02, 1.0), core::f64::consts::PI);
    let t = (a.0 + Vec3::new(0.0, 0.0, h.z), 0.0);
    s.panzer_dazu(Art::SltMammut, t, t);
    s.panzer_dazu(Art::SltTieflader, a, a);
    let hin_ = |s: &mut Spiel| s.gefecht.as_mut().map(|g| g.aufsatteln(&mut s.sim, 1, 2));
    hin_(&mut s);
    let n = dazu(&mut s, CONTAINER, 1, 7.0, 1.0, 0.0);
    lauf(&mut s, 60 * 3, &NICHTS);
    aufbauen(&mut s);
    let leer = s.gefecht.as_ref().and_then(|g| s.sim.mass(g.panzer[2].koerper)).map_or(0.0, |m| m.mass);
    let ziel = oben(&s, n);
    aufnehmen(&mut s, ziel, 62.0, 3.2)?;
    let sitz = |s: &Spiel| s.gefecht.as_ref().map_or(Iso::IDENTITY, |g| g.panzer[2].lage(&s.sim).mul(&Iso::at(Vec3::new(0.0, 1.220, 0.0))));
    let ziel = sitz(&s).pos;
    hin(&mut s, ziel, 62.0);
    lauf(&mut s, 60 * 6, &NICHTS);
    let l = sitz(&s);
    let quer = if l.rot.rotate(Vec3::Z).dot(wo(&s, n).rot.rotate(Vec3::Z)) < 0.0 { l.mul(&Iso::new(Vec3::ZERO, game2_core::container::drehung(core::f64::consts::PI))) } else { l };
    drehen(&mut s, n, quer);
    absetzen(&mut s)?;
    let m = s.gefecht.as_ref().and_then(|g| s.sim.mass(g.panzer[2].koerper)).map_or(0.0, |m| m.mass);
    c.check(halt(&s, n) == Halt::Fahrzeug { k: 2 } && (m - leer - 7750.0).abs() < 1.0, || format!("auf dem Tieflader: {:?}, {:.0} kg mehr: „{}“ {:?}", halt(&s, n), m - leer, meldung(&s), sitz(&s).inv_mul(&wo(&s, n)).pos));
    // ---- the train drives off: it goes along, standing on the deck
    let rel = sitz(&s).inv_mul(&wo(&s, n));
    s.panzer_aussteigen();
    s.benutzen("panzer:1");
    lauf(&mut s, 60, &NICHTS);
    let von = wo(&s, n).pos;
    lauf(&mut s, 60 * 10, &Eingabe { vor: 1.0, ..NICHTS });
    let d = ab(&sitz(&s).inv_mul(&wo(&s, n)), &rel);
    c.check((wo(&s, n).pos - von).length() > 8.0 && d.0 < 0.01 && d.1 < 0.1 && schief(wo(&s, n).rot) < 0.05, || format!("mit dem Tieflader fährt er {:.1} m, {d:?} verschoben, {:.2} Grad schief", (wo(&s, n).pos - von).length(), schief(wo(&s, n).rot).to_degrees()));
    Ok(())
}

/// which hold a hook lorry goes into: empty, with a rack, with a container
fn flugzeug(c: &mut Ctx) -> Result<(), String> {
    let b = Bauart::lesen(Art::ContainerLkw)?;
    let y = b.auflage.ok_or("auflage")?[0];
    let mut zeilen = String::new();
    let mut mit = 0;
    for art in Art::ALLE {
        let Some(r) = art.laderaum() else { continue };
        let leer = r.grund(&b, 0.0).is_none();
        let pritsche = r.grund_beladen(&b, [y + 0.30 + 1.05, SORTEN[LADEPRITSCHE].masse + 3000.0], 0.0).is_none();
        let container = r.grund_beladen(&b, [y + SORTEN[CONTAINER].hoch, SORTEN[CONTAINER].masse + 5400.0], 0.0).is_none();
        zeilen += &format!("{}: leer {leer}, Pritsche {pritsche}, Container {container}; ", art.name());
        mit += usize::from(container);
        c.check(leer || !container, || format!("{}: mit Container geht er hinein, ohne nicht", art.name()));
        c.check((y + SORTEN[CONTAINER].hoch < r.hoch) || !container, || format!("{}: der Container ist höher als der Laderaum", art.name()));
    }
    c.check(mit > 0, || format!("kein Flugzeug nimmt den Container-LKW mit einem Container: {zeilen}"));
    c.note(&zeilen);
    Ok(())
}

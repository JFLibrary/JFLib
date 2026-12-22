// t_schwimmen -- (Munster) game2 --test schwimmen: the vehicles that swim, without a window, driven by the game's own input
//
//   glied       two cars with a joint between them (game2_core/glied.rs, the Viking): put up as one, they stand still, run straight, go round on one
//               circle, backwards without a jackknife; a wreck lets go of the other one

use alloc::format;
use alloc::string::String;

use game2_core::bauart::{Art, Bauart};
use game2_core::gefecht::Gefecht;
use game2_core::spiel::{Eingabe, Spiel};
use physics::math::{atan2, sqrt};
use physics::{Iso, Vec3};

use crate::t_panzer::{ebene, lauf, neigung, GRAD, X};
use crate::Ctx;

pub fn run(c: &mut Ctx) {
    let mut alle = || -> Result<(), String> {
        for b in Bauart::alle()?.iter().filter(|b| b.glied.is_some()) {
            glied(c, b.art)?;
        }
        Ok(())
    };
    if let Err(e) = alle() {
        c.check(false, || e);
    }
}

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

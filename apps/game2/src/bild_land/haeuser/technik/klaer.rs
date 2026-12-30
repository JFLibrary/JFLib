// bild_land/haeuser/technik/klaer -- a sewage works: the round basins in which it settles, with their bridge that goes round; long ones with the air that
// is blown in; the grit channel; digesters, the gas, pipes.  Their measures are the crate's too (landstrich::siedlung::technik)

use alloc::vec::Vec;

use landstrich::math::{cos, sin};
use landstrich::siedlung::technik as t;
use landstrich::typen::Dingart;

use super::super::dinge::{Modell, W};
use super::super::farben;
use super::super::form::{einheit, V};
use super::super::stoffe::{BETON, BRUCH, GLATT, LACK, WELLE};
use super::super::stoffe_anlagen::{BELEBT, JE_WASSER, KLAR, LACKIERT, ROSTIG, SCHLAMM, S_VERBOTEN, VERZINKT};
use super::hof::w01;
use super::{stufen, um, TAU};

const D: f32 = t::WAND;
const TIEF: f32 = -1.6;

pub fn modell(a: Dingart, v: usize) -> Modell {
    match a {
        Dingart::Rundbecken => stufen(rund(v, false), rund(v, true), 0.0030, 0.050),
        Dingart::Belebung => stufen(belebung(v, false), belebung(v, true), 0.0030, 0.050),
        Dingart::Absetzbecken => stufen(absetz(v, false), absetz(v, true), 0.0030, 0.050),
        Dingart::Sandfang => stufen(sandfang(false), sandfang(true), 0.0035, 0.050),
        Dingart::Faulturm => stufen(faulturm(v, false), faulturm(v, true), 0.0020, 0.090),
        Dingart::Gasblase => stufen(gas(false), gas(true), 0.0025, 0.060),
        Dingart::Auslauf => stufen(auslauf(false), auslauf(true), 0.0060, 0.080),
        _ => stufen(leitung(v, false), leitung(v, true), 0.0035, 0.060),
    }
}

/// an electric motor on its gear, a cowl over it
fn motor(w: &mut W, x: f32, y: f32, z: f32) {
    w.quader(LACKIERT, farben::BLAU, [x, z], [0.42, 0.52], [y, y + 0.34]);
    w.b.rohr(LACKIERT, farben::BLAU, [x, y + 0.34, z], [x, y + 0.80, z], [0.17, 0.17], 10);
    w.b.rohr(LACKIERT, farben::STAHL, [x, y + 0.80, z], [x, y + 0.88, z], [0.19, 0.10], 10);
}

fn rund(v: usize, fern: bool) -> W {
    let r = t::RUND[v];
    let h = t::KRONE;
    let y = h - 0.32;
    let mut w = W::neu();
    let n = if fern { 20 } else { 48 };
    let ganz = [0.0, TAU];
    w.ring(BETON, farben::BETON, [0.0; 2], &[[r + D, TIEF], [r + D, h - 0.04], [r + D - 0.04, h], [r + 0.03, h], [r, h - 0.03], [r, y - 0.5]], n, ganz);
    if v == 4 {
        // ---- a thickener: a roof of sheet, a manhole, its mixer
        w.walze(VERZINKT, farben::ZINK, [0.0, h, 0.0], &[[r + D + 0.1, 0.0], [r + D + 0.1, 0.10], [0.9, 0.95], [0.9, 1.2], [0.0, 1.2]], if fern { 14 } else { 24 });
        if !fern {
            motor(&mut w, 0.0, h + 1.2, 0.0);
            w.leiter(0.0, r + D + 0.12, 0.0, [0.0, h + 0.9]);
            w.leitung(LACKIERT, farben::GRUEN, &[[r + D - 0.2, h - 0.5, 0.6], [r + D + 0.7, h - 0.5, 0.6], [r + D + 0.7, 0.0, 0.6]], 0.11, 8, true);
        }
        return w;
    }
    // ---- the channel along the wall over whose edge the clear water runs, the water, the well in its middle
    if !fern {
        w.ring(BETON, farben::BETON, [0.0; 2], &[[r - 0.72, y - 0.5], [r - 0.72, y + 0.10], [r - 0.84, y + 0.10], [r - 0.84, y - 0.4]], n, ganz);
        w.ring(VERZINKT, farben::ZINK, [0.0; 2], &[[r - 0.90, y - 0.10], [r - 0.90, y + 0.13]], n, ganz);
        w.ring(VERZINKT, farben::ZINK, [0.0; 2], &[[r - 0.90, y + 0.13], [r - 0.90, y - 0.10]], n, ganz);
    }
    w.scheibe(KLAR, JE_WASSER, [0.0, y, 0.0], r, n);
    let i = 0.13 * r;
    w.ring(LACKIERT, farben::GRAU, [0.0; 2], &[[i, y - 0.4], [i, y + 0.34], [i - 0.04, y + 0.34], [i - 0.04, y - 0.4]], if fern { 10 } else { 20 }, ganz);
    w.b.rohr(BETON, farben::BETON, [0.0, y - 0.3, 0.0], [0.0, h + 0.14, 0.0], [0.62, 0.62], 12);
    // ---- the bridge from the middle over the wall: two beams, gratings, railings; its carriage runs on the wall's top
    let (q, o) = (0.62, h + 0.42);
    if fern {
        w.quader(VERZINKT, farben::ZINK, [0.0, 0.5 * (r + 0.4)], [2.0 * q, r + 0.4], [o - 0.26, o]);
        w.quader(LACKIERT, farben::BLAU, [0.0, r + 0.15], [1.7, 0.6], [h, o + 0.5]);
        return w;
    }
    w.laufsteg([0.0, o, -0.7], [0.0, o, r + 0.55], 2.0 * q, true);
    w.quader(LACKIERT, farben::GRAU, [0.0, -0.05], [1.5, 1.5], [h + 0.12, o - 0.26]);
    w.quader(LACKIERT, farben::BLAU, [0.0, r + 0.17], [2.3, 0.34], [h + 0.18, o - 0.26]);
    for x in [-1.0f32, 1.0] {
        w.b.rohr(LACK, farben::REIFEN, [x, h + 0.17, r + 0.06], [x, h + 0.17, r + 0.28], [0.17, 0.17], 12);
    }
    motor(&mut w, 0.95, h + 0.40, r + 0.17);
    w.quader(LACKIERT, farben::STEIN_HELL, [-0.62 - 0.14, 0.62 * r], [0.24, 0.7], [o + 0.35, o + 1.15]);
    // (its blade on the bottom hangs on rods; the skimmer on the surface pushes the scum into a box)
    for z in [0.30f32, 0.55, 0.80] {
        w.b.stab(VERZINKT, farben::ZINK, [0.55, o - 0.2, z * r], [0.55, y - 0.2, z * r], 0.06);
        w.b.stab(VERZINKT, farben::ZINK, [-0.55, o - 0.2, z * r], [0.55, y - 0.1, z * r], 0.045);
    }
    w.platte_beide(VERZINKT, farben::ZINK, &[[0.75, y - 0.12, 0.35 * r], [0.95, y - 0.12, r - 1.0], [0.95, y + 0.12, r - 1.0], [0.75, y + 0.12, 0.35 * r]], [1.0, 0.0, 0.05]);
    w.quader(VERZINKT, farben::ZINK, [1.5, r - 1.5], [1.0, 0.8], [y - 0.3, y + 0.10]);
    // ---- the way up: a stair at the wall, the railing all round
    let p = um(0.0, 0.0, 2.3);
    let e = p(0.0, 0.0, r + D + 1.9);
    w.treppe(e[0], e[2], 2.3 + core::f32::consts::PI, 0.9, h, 1.7);
    let m = r + D - 0.10;
    let zahl = (TAU * m / 2.2) as usize;
    let alle: alloc::vec::Vec<V> = (0..=zahl).map(|i| { let a = 2.3 + 0.5 / m + (TAU - 1.0 / m) * i as f32 / zahl as f32; [m * sin(a), h, m * cos(a)] }).collect();
    w.gelaender(&alle, 1.05, 2.5, false);
    // ---- what comes in and goes out: a pipe with its valve, a manhole
    let p = um(0.0, 0.0, 4.0);
    let l = [p(0.0, h - 0.62, r + 0.2), p(0.0, h - 0.62, r + 1.3), p(0.0, -0.3, r + 1.3)];
    w.leitung(LACKIERT, farben::GRUEN, &l, 0.17, 10, true);
    let s = p(1.6, 0.0, r + 1.5);
    w.walze(BETON, farben::BETON, [s[0], 0.0, s[2]], &[[0.62, -0.3], [0.62, 0.30], [0.55, 0.36], [0.0, 0.36]], 14);
    let s = p(-1.2, 1.55, r + D + 0.02);
    w.schild(S_VERBOTEN, [s[0], h + 0.45, s[2]], [0.42, 0.42], 4.0);
    w
}

/// a long basin with round ends: two lanes round a wall in its middle, rows of bubbles
fn belebung(v: usize, fern: bool) -> W {
    let (l, b) = (t::BELEBUNG[v], t::BELEBUNG_BREIT);
    let (h, y) = (t::KRONE + 0.25, t::KRONE - 0.20);
    let r = 0.5 * b - D;
    let a = 0.5 * l - 0.5 * b;
    let mut w = W::neu();
    let n = if fern { 8 } else { 18 };
    let profil = [[r + D, TIEF], [r + D, h - 0.04], [r + D - 0.04, h], [r + 0.03, h], [r, h - 0.03], [r, y - 0.4]];
    // (+z end, -z end: half rounds; the long walls between)
    w.ring(BETON, farben::BETON, [0.0, a], &profil, n, [0.0, 0.5 * TAU]);
    w.ring(BETON, farben::BETON, [0.0, -a], &profil, n, [0.5 * TAU, TAU]);
    for s in [-1.0f32, 1.0] {
        w.quader(BETON, farben::BETON, [s * (r + 0.5 * D), 0.0], [D, 2.0 * a], [TIEF, h]);
    }
    for (m, von) in [(a, 0.0f32), (-a, 0.5 * TAU)] {
        for i in 0..n {
            let e = |i: usize| { let q = von + 0.5 * TAU * i as f32 / n as f32; [r * cos(q), y, m + r * sin(q)] };
            w.ebene(BELEBT, JE_WASSER, &[[0.0, y, m], e(i), e(i + 1)]);
        }
    }
    w.ebene(BELEBT, JE_WASSER, &[[-r, y, -a], [r, y, -a], [r, y, a], [-r, y, a]]);
    w.quader(BETON, farben::BETON, [0.0, 0.0], [0.30, 2.0 * a - 0.12 * l], [y - 0.4, h - 0.1]);
    if fern {
        w.quader(VERZINKT, farben::ZINK, [0.0, 0.0], [b, 1.1], [h, h + 0.12]);
        return w;
    }
    // ---- a way over it, with the drives of two mixers; the air's pipe along the wall in the middle, down into every field
    w.laufsteg([-0.5 * b, h + 0.26, 0.0], [0.5 * b, h + 0.26, 0.0], 1.2, true);
    for x in [-0.5 * r, 0.5 * r] {
        motor(&mut w, x, h + 0.28, 0.95);
        w.b.rohr(VERZINKT, farben::ZINK, [x, h + 0.28, 0.95], [x, y - 0.1, 0.95], [0.05, 0.05], 8);
        w.quader(VERZINKT, farben::ZINK, [x, 0.95], [0.7, 0.7], [h + 0.20, h + 0.28]);
    }
    let z1 = a - 0.08 * l;
    w.leitung(VERZINKT, farben::STAHL_HELL, &[[0.0, h + 0.12, -z1], [0.0, h + 0.12, z1]], 0.14, 10, true);
    let je = 3.4;
    for i in 0..(2.0 * z1 / je) as i32 {
        let z = -z1 + (i as f32 + 0.5) * je;
        for s in [-1.0f32, 1.0] {
            w.leitung(VERZINKT, farben::STAHL_HELL, &[[0.0, h + 0.12, z], [s * 0.55, h + 0.12, z], [s * 0.55, y - 0.2, z]], 0.045, 6, false);
            w.b.rohr(LACKIERT, farben::ROT, [s * 0.30, h + 0.20, z], [s * 0.30, h + 0.23, z], [0.09, 0.09], 8);
        }
    }
    // ---- railings all round, stairs, the stub of the pipe
    let m = r + D - 0.10;
    let bogen = |o: f32, von: f32, bis: f32| -> alloc::vec::Vec<V> { (0..=8).map(|i| { let q = von + (bis - von) * i as f32 / 8.0; [m * cos(q), h, o + m * sin(q)] }).collect() };
    let mut p = alloc::vec![[m, h, 0.8]];
    p.extend(bogen(a, 0.0, 0.5 * TAU));
    p.push([-m, h, 0.8]);
    w.gelaender(&p, 1.05, 2.4, false);
    let mut p = alloc::vec![[-m, h, -0.8]];
    p.extend(bogen(-a, 0.5 * TAU, TAU));
    p.push([m, h, -0.8]);
    w.gelaender(&p, 1.05, 2.4, false);
    w.treppe(0.5 * b + 2.05, 0.0, -0.25 * TAU, 1.0, h + 0.24, 2.0);
    w.leitung(LACKIERT, farben::GRUEN, &[[0.5 * b - 0.1, h - 0.7, 0.32 * l], [0.5 * b + 1.0, h - 0.7, 0.32 * l], [0.5 * b + 1.0, -0.3, 0.32 * l]], 0.20, 10, true);
    w.leitung(VERZINKT, farben::STAHL_HELL, &[[0.0, h + 0.12, -z1], [0.0, h + 0.12, -0.5 * l - 0.6], [0.0, -0.3, -0.5 * l - 0.6]], 0.14, 10, true);
    w
}

/// long basins side by side, a bridge that goes to and fro over both
fn absetz(v: usize, fern: bool) -> W {
    let (l, b) = (t::ABSETZ[v], t::ABSETZ_BREIT);
    let (h, y) = (t::KRONE, t::KRONE - 0.34);
    let mut w = W::neu();
    let (a, c) = (0.5 * b, 0.5 * l);
    for (x, dick) in [(-a + 0.5 * D, D), (0.0, D), (a - 0.5 * D, D)] {
        w.quader(BETON, farben::BETON, [x, 0.0], [dick, l], [TIEF, h]);
    }
    for z in [-c + 0.5 * D, c - 0.5 * D] {
        w.quader(BETON, farben::BETON, [0.0, z], [b - 0.02, D], [TIEF, h - 0.003]);
    }
    for s in [-1.0f32, 1.0] {
        let (x0, x1) = (s * 0.5 * D, s * (a - D));
        w.ebene(if v == 2 { KLAR } else { SCHLAMM }, JE_WASSER, &[[x0, y, -c + D], [x1, y, -c + D], [x1, y, c - D], [x0, y, c - D]]);
    }
    let z = 0.18 * l;
    if fern {
        w.quader(VERZINKT, farben::ZINK, [0.0, z], [b + 0.3, 1.3], [h + 0.2, h + 0.45]);
        return w;
    }
    for s in [-1.0f32, 1.0] {
        // (the channel where it runs over)
        let x = s * 0.5 * a;
        w.quader(BETON, farben::BETON, [x, c - 1.5], [a - 1.5 * D, 0.14], [y - 0.4, y + 0.10]);
        w.quader(VERZINKT, farben::ZINK, [x, -c + 1.1], [a - 1.5 * D, 0.30], [y - 0.1, y + 0.07]);
    }
    w.laufsteg([-a - 0.1, h + 0.52, z], [a + 0.1, h + 0.52, z], 1.3, true);
    for s in [-1.0f32, 1.0] {
        w.quader(LACKIERT, farben::BLAU, [s * (a - 0.5 * D), z], [0.30, 2.4], [h + 0.20, h + 0.30]);
        for q in [-0.95f32, 0.95] {
            w.b.rohr(LACK, farben::REIFEN, [s * (a - 0.5 * D) - 0.09, h + 0.17, z + q], [s * (a - 0.5 * D) + 0.09, h + 0.17, z + q], [0.17, 0.17], 12);
        }
        // (its rail: a strip of steel)
        w.quader(LACKIERT, farben::STAHL_DUNKEL, [s * (a - 0.5 * D), 0.0], [0.08, l - 0.4], [h, h + 0.02]);
        for q in [0.28f32, 0.72] {
            w.b.stab(VERZINKT, farben::ZINK, [s * q * a, h + 0.3, z], [s * q * a, y - 0.2, z - 0.8], 0.06);
        }
        w.platte_beide(VERZINKT, farben::ZINK, &[[s * 0.4, y - 0.12, z - 0.85], [s * (a - 0.45), y - 0.12, z - 0.85], [s * (a - 0.45), y + 0.10, z - 0.85], [s * 0.4, y + 0.10, z - 0.85]], [0.0, 0.0, 1.0]);
    }
    motor(&mut w, a - 0.9, h + 0.54, z + 0.95);
    w.quader(LACKIERT, farben::STEIN_HELL, [-0.6, z + 0.85], [0.7, 0.26], [h + 0.8, h + 1.6]);
    let m = 0.10;
    w.gelaender(&[[-a + m, h, -c + m], [a - m, h, -c + m]], 1.05, 2.2, false);
    w.gelaender(&[[-a + m, h, c - m], [a - m, h, c - m]], 1.05, 2.2, false);
    w.leitung(LACKIERT, farben::GRUEN, &[[0.4 * a, h - 0.6, -c + 0.1], [0.4 * a, h - 0.6, -c - 0.9], [0.4 * a, -0.3, -c - 0.9]], 0.20, 10, true);
    w.treppe(-a - 1.7, -c + 2.0, 0.25 * TAU, 0.9, h, 1.6);
    w
}

/// a long narrow channel, a small bridge over it, a screw that lifts the sand into a skip
fn sandfang(fern: bool) -> W {
    let (l, b) = (t::SANDFANG[1], t::SANDFANG[0]);
    let (h, y) = (1.55, 1.15);
    let mut w = W::neu();
    let (a, c) = (0.5 * b, 0.5 * l);
    for x in [-a + 0.15, a - 0.15] {
        w.quader(BETON, farben::BETON, [x, 0.0], [0.30, l], [TIEF, h]);
    }
    for z in [-c + 0.15, c - 0.15] {
        w.quader(BETON, farben::BETON, [0.0, z], [b - 0.02, 0.30], [TIEF, h - 0.003]);
    }
    w.ebene(SCHLAMM, JE_WASSER, &[[-a + 0.3, y, -c + 0.3], [a - 0.3, y, -c + 0.3], [a - 0.3, y, c - 0.3], [-a + 0.3, y, c - 0.3]]);
    // (the skip beside it, the screw's trough)
    let (x, z) = (a + 2.6, -c + 3.0);
    w.quader(LACKIERT, farben::ORANGE, [x, z], [1.8, 3.4], [0.12, 1.15]);
    if fern {
        w.quader(VERZINKT, farben::ZINK, [0.0, 0.2 * l], [b + 0.3, 1.1], [h + 0.2, h + 0.4]);
        w.b.rohr(LACKIERT, farben::ZINK, [a - 0.6, 1.0, z], [x, 3.1, z], [0.2, 0.2], 4);
        return w;
    }
    w.ebene(super::super::stoffe_anlagen::SAND, 4.0, &[[x - 0.8, 1.02, z - 1.6], [x + 0.8, 1.02, z - 1.6], [x + 0.8, 1.10, z + 1.6], [x - 0.8, 1.10, z + 1.6]]);
    w.b.rohr(VERZINKT, farben::ZINK, [a - 0.6, 0.9, z], [x, 3.0, z], [0.20, 0.20], 10);
    w.b.rohr(VERZINKT, farben::ZINK, [x, 3.0, z], [x, 2.0, z], [0.16, 0.16], 10);
    motor(&mut w, x + 0.35, 2.95, z);
    for q in [-0.7f32, 0.7] {
        w.b.stab(LACKIERT, farben::ZINK, [x + 1.2, 0.0, z + q], [x + 0.1, 2.9, z], 0.09);
    }
    w.laufsteg([-a - 0.2, h + 0.42, 0.2 * l], [a + 0.2, h + 0.42, 0.2 * l], 1.1, true);
    motor(&mut w, 0.3, h + 0.44, 0.2 * l + 0.2);
    for s in [-1.0f32, 1.0] {
        for q in [-0.45f32, 0.45] {
            w.b.rohr(LACK, farben::REIFEN, [s * (a - 0.15) - 0.06, h + 0.10, 0.2 * l + q], [s * (a - 0.15) + 0.06, h + 0.10, 0.2 * l + q], [0.10, 0.10], 10);
        }
        let x = s * (a - 0.06);
        w.gelaender(&[[x, h, -c + 0.1], [x, h, c - 0.1]], 1.05, 2.2, false);
    }
    w.leitung(VERZINKT, farben::STAHL_HELL, &[[-a - 0.25, h - 0.2, -c + 1.0], [-a - 0.25, h - 0.2, c - 1.0]], 0.08, 8, true);
    w.leitung(LACKIERT, farben::GRUEN, &[[0.0, 0.8, c - 0.1], [0.0, 0.8, c + 1.0], [0.0, -0.3, c + 1.0]], 0.26, 12, true);
    w.treppe(-a - 1.9, c - 1.4, 0.25 * TAU, 0.9, h, 1.8);
    w
}

/// a digester: a drum in ribbed sheet with a cap and its stairs; two eggs with the tower between them
fn faulturm(v: usize, fern: bool) -> W {
    let mut w = W::neu();
    let n = if fern { 14 } else { 28 };
    if v == 0 {
        let (r, h) = (6.2f32, 12.5f32);
        w.walze(BETON, farben::BETON, [0.0; 3], &[[r + 0.15, -1.5], [r + 0.15, 0.7], [r, 0.7]], n);
        w.walze(WELLE, farben::SILBER, [0.0; 3], &[[r, 0.7], [r, h]], n);
        w.walze(LACKIERT, farben::STAHL, [0.0; 3], &[[r + 0.12, h - 0.1], [r + 0.12, h + 0.15], [1.4, h + 1.9], [1.4, h + 2.5], [0.0, h + 2.7]], n);
        if fern {
            w.quader(VERZINKT, farben::ZINK, [r + 1.4, 0.0], [1.6, 3.6], [0.0, h]);
            return w;
        }
        // (stairs that turn: four flights in a cage of posts)
        let x = r + 1.35;
        for (a, b) in [(-0.75f32, -2.0f32), (0.75, -2.0), (0.75, 2.0), (-0.75, 2.0)] {
            w.b.stab(LACKIERT, farben::ZINK, [x + a, 0.0, b], [x + a, h + 1.2, b], 0.12);
        }
        let fluege = 4;
        for i in 0..fluege {
            let (y, d) = (h * i as f32 / fluege as f32, h / fluege as f32);
            let s = if i % 2 == 0 { 1.0f32 } else { -1.0 };
            let (z0, z1) = (-1.1 * s, 1.1 * s);
            let q = x + 0.36 * s;
            for k in 0..12 {
                let t = k as f32 / 12.0;
                let (yy, z) = (y + d * (t + 1.0 / 12.0), z0 + (z1 - z0) * t);
                w.quader(VERZINKT, farben::ZINK, [q, z + (z1 - z0) / 24.0], [0.68, 0.24], [yy - 0.03, yy]);
            }
            w.b.stab(VERZINKT, farben::ZINK, [q + 0.36 * s, y + 1.0, z0], [q + 0.36 * s, y + d + 1.0, z1], 0.045);
            w.b.stab(LACKIERT, farben::ZINK, [q + 0.36 * s, y, z0], [q + 0.36 * s, y + d, z1], 0.12);
            w.quader(VERZINKT, farben::ZINK, [x, 1.55 * s], [1.5, 0.9], [y + d - 0.05, y + d]);
            w.gelaender(&[[x - 0.75, y + d, 2.0 * s], [x + 0.75, y + d, 2.0 * s]], 1.05, 0.8, false);
        }
        w.laufsteg([x - 0.8, h + 0.35, 0.0], [1.2, h + 1.9, 0.0], 0.9, true);
        w.leitung(VERZINKT, farben::STAHL_HELL, &[[0.0, h + 2.6, 0.0], [0.0, h + 3.2, 0.0], [0.0, h + 3.2, -r - 0.5], [0.0, 0.4, -r - 0.5]], 0.14, 10, true);
        w.leitung(LACKIERT, farben::GRUEN, &[[-r + 0.1, 1.6, 0.8], [-r - 1.1, 1.6, 0.8], [-r - 1.1, -0.3, 0.8]], 0.18, 10, true);
        w.quader(LACKIERT, farben::STAHL_DUNKEL, [-r - 0.02, -1.4], [0.12, 1.0], [0.3, 1.5]);
        return w;
    }
    // ---- eggs: their skin is sheet in courses
    let ei: [[f32; 2]; 13] = [[2.6, 0.0], [4.4, 1.6], [5.9, 3.6], [6.9, 6.0], [7.25, 8.6], [7.0, 11.4], [6.2, 14.2], [5.0, 16.6], [3.7, 18.5], [2.6, 19.7], [1.7, 20.4], [1.7, 21.0], [0.0, 21.2]];
    for s in [-1.0f32, 1.0] {
        let x = s * 9.6;
        w.walze(BETON, farben::BETON, [x, 0.0, 0.0], &[[6.0, -1.5], [6.0, 0.35], [5.2, 0.5], [2.6, 0.5]], n);
        // (smooth: each ring's normals are the curve's)
        let netz = w.b.netz(LACKIERT);
        let o = netz.0.len() as u32;
        for (k, p) in ei.iter().enumerate() {
            let (a, b) = (ei[k.saturating_sub(1)], ei[(k + 1).min(12)]);
            let (dr, dy) = (b[0] - a[0], b[1] - a[1]);
            let l = super::super::form::wurzel(dr * dr + dy * dy);
            for i in 0..=n {
                let q = i as f32 * TAU / n as f32;
                netz.0.push([x + p[0] * cos(q), 0.4 + p[1], p[0] * sin(q)]);
                netz.1.push([cos(q) * dy / l, -dr / l, sin(q) * dy / l]);
                netz.2.push(farben::SILBER.an(q * 6.0, (p[1] * 0.2).min(4.4)));
            }
        }
        let e = n as u32 + 1;
        for k in 0..12u32 {
            for i in 0..n as u32 {
                let a = o + k * e + i;
                netz.3.extend([a, a + e, a + 1, a + 1, a + e, a + e + 1]);
            }
        }
        if !fern {
            // (bands round it where its sheets meet)
            for k in [2usize, 3, 4, 5, 6, 7, 8] {
                w.walze(VERZINKT, farben::ZINK, [x, 0.4, 0.0], &[[ei[k][0] + 0.015, ei[k][1] - 0.04], [ei[k][0] + 0.04, ei[k][1]], [ei[k][0] + 0.015, ei[k][1] + 0.04]], n);
            }
            w.leitung(VERZINKT, farben::STAHL_HELL, &[[x, 21.4, 0.0], [x, 22.3, 0.0], [s * 2.6, 22.3, -1.2], [s * 2.6, 0.4, -1.2]], 0.13, 8, true);
        }
    }
    // ---- the stairs' tower between them, ways from its top to both
    w.quader(WELLE, farben::STAHL_HELL, [0.0, 0.0], [3.6, 4.4], [-1.0, 22.6]);
    w.quader(LACKIERT, farben::STAHL, [0.0, 0.0], [3.8, 4.6], [22.6, 22.85]);
    for s in [-1.0f32, 1.0] {
        if fern {
            w.quader(VERZINKT, farben::ZINK, [s * 5.4, 0.0], [7.4, 1.2], [21.0, 21.25]);
        } else {
            w.laufsteg([s * 1.8, 21.5, 0.0], [s * 9.0, 21.6, 0.0], 1.2, true);
            w.quader(LACKIERT, farben::TUER_BLAU, [s * 1.81, 0.0], [0.05, 0.95], [21.5, 23.6 - 0.05 * s.abs()]);
        }
    }
    if !fern {
        w.quader(LACKIERT, farben::TUER_BLAU, [0.0, 2.21], [1.0, 0.05], [0.0, 2.1]);
        for i in 0..6 {
            let y = 3.6 + 3.1 * i as f32;
            w.quader(GLATT, farben::GLAS, [0.0, 2.21], [0.9, 0.04], [y, y + 1.3]);
        }
    }
    w
}

/// a dome of two skins in which the gas waits, its blower, the flare beside it
fn gas(fern: bool) -> W {
    let mut w = W::neu();
    let n = if fern { 16 } else { 32 };
    let r = 5.6f32;
    w.walze(BETON, farben::BETON, [0.0; 3], &[[r + 0.5, -1.4], [r + 0.5, 0.45], [r - 0.1, 0.45]], n);
    // (three quarters of a ball)
    let netz = w.b.netz(LACK);
    let o = netz.0.len() as u32;
    const R: usize = 12;
    for k in 0..=R {
        let a = -0.5 + (0.25 * TAU + 0.5) * k as f32 / R as f32;
        for i in 0..=n {
            let q = i as f32 * TAU / n as f32;
            let m = [cos(a) * cos(q), sin(a), cos(a) * sin(q)];
            netz.0.push([m[0] * r * 1.1, 0.45 + r * 0.53 + m[1] * r * 1.1, m[2] * r * 1.1]);
            netz.1.push(m);
            netz.2.push(farben::WEISS.an(q * r, (k as f32 * 0.3).min(4.3)));
        }
    }
    let e = n as u32 + 1;
    for k in 0..R as u32 {
        for i in 0..n as u32 {
            let a = o + k * e + i;
            netz.3.extend([a, a + e, a + 1, a + 1, a + e, a + e + 1]);
        }
    }
    let (x, z) = (r + 5.0, 1.5);
    w.b.rohr(VERZINKT, farben::STAHL_HELL, [x, 0.0, z], [x, 5.2, z], [0.10, 0.10], 8);
    w.b.rohr(VERZINKT, farben::STAHL_HELL, [x, 4.6, z], [x, 6.6, z], [0.42, 0.42], 12);
    if fern {
        return w;
    }
    w.walze(VERZINKT, farben::ZINK, [0.0, 0.45, 0.0], &[[r - 0.05, 0.0], [r + 0.10, 0.12], [r - 0.05, 0.24]], n);
    w.fundament(x, z, 1.6, 1.6);
    w.quader(LACKIERT, farben::STAHL, [x - 0.8, z], [0.5, 0.35], [0.16, 1.5]);
    w.quader(LACKIERT, farben::BLAU, [r + 1.6, -2.2], [1.4, 1.0], [0.16, 1.2]);
    w.fundament(r + 1.6, -2.2, 1.8, 1.4);
    motor(&mut w, r + 1.6, 1.2, -2.2);
    w.leitung(VERZINKT, farben::STAHL_HELL, &[[r + 0.2, 0.75, -2.2], [r + 1.6, 0.75, -2.2]], 0.16, 10, true);
    w.leitung(LACKIERT, farben::GELB, &[[r - 0.1, 0.8, 1.5], [r + 2.4, 0.8, 1.5], [x, 0.8, 1.5]], 0.09, 8, true);
    w
}

/// pipes on trestles, 8 m of them: two side by side; a thick one with its valve
fn leitung(v: usize, fern: bool) -> W {
    let mut w = W::neu();
    let (r, y) = ([0.16f32, 0.30][v], [0.85f32, 0.75][v]);
    let xs: &[f32] = if v == 0 { &[-0.32, 0.32] } else { &[0.0] };
    for (i, x) in xs.iter().enumerate() {
        let f = [[farben::GRUEN, farben::STAHL_HELL], [farben::GRUEN, farben::GRUEN]][v][i];
        let p: [V; 2] = [[*x, y, -4.0], [*x, y, 4.0]];
        if fern { w.b.rohr(LACKIERT, f, p[0], p[1], [r, r], 6) } else { w.leitung(LACKIERT, f, &p, r, 12, true) }
    }
    for z in [-2.6f32, 0.4, 3.2] {
        w.quader(LACKIERT, farben::ZINK, [0.0, z], [1.1, 0.12], [y - r - 0.12, y - r]);
        for x in [-0.45f32, 0.45] {
            w.quader(LACKIERT, farben::ZINK, [x, z], [0.10, 0.10], [-0.2, y - r - 0.10]);
        }
        if !fern {
            w.quader(BETON, farben::BETON, [0.0, z], [1.3, 0.4], [-0.4, 0.08]);
        }
    }
    if v == 1 && !fern {
        // (a sluice valve: its body, its spindle, its wheel)
        w.quader(LACKIERT, farben::BLAU, [0.0, -1.2], [0.72, 0.36], [y - 0.36, y + 0.62]);
        w.b.rohr(VERZINKT, farben::ZINK, [0.0, y + 0.6, -1.2], [0.0, y + 1.15, -1.2], [0.03, 0.03], 6);
        w.b.rohr(LACKIERT, farben::ROT, [0.0, y + 1.02, -1.2], [0.0, y + 1.06, -1.2], [0.26, 0.26], 14);
        w.b.dreh(LACKIERT, farben::ROT, [0.0, y + 1.06, -1.2], &[[0.26, 0.0], [0.0, 0.01]], 14);
    }
    w
}

/// a head of concrete in a bank: a wall with the pipe's mouth and its flap, wings that hold the bank, a sill, stones before it
fn auslauf(fern: bool) -> W {
    let mut w = W::neu();
    let f = farben::BETON;
    w.quader(BETON, f, [0.0, -0.18], [3.2, 0.36], [-2.4, 0.22]);
    w.quader(BETON, f, [0.0, -0.18], [3.4, 0.50], [0.22, 0.34]);
    for s in [-1.0f32, 1.0] {
        // (a wing: as high as the wall at it, low at its end)
        let (x0, x1, z) = (s * 1.45, s * 2.25, 2.3f32);
        let q = einheit([z, 0.0, -(x1 - x0)]);
        let n = if s > 0.0 { q } else { [-q[0], 0.0, -q[2]] };
        let d = |p: V, k: f32| [p[0] + n[0] * k, p[1], p[2] + n[2] * k];
        let (a, b, c, e) = ([x0, -2.4, 0.0], [x1, -2.4, z], [x1, -0.95, z], [x0, 0.22, 0.0]);
        w.platte(BETON, f, &[a, b, c, e], [-n[0], 0.0, -n[2]]);
        w.platte(BETON, f, &[d(a, 0.28), d(b, 0.28), d(c, 0.28), d(e, 0.28)], n);
        w.platte(BETON, f, &[e, c, d(c, 0.28), d(e, 0.28)], [0.0, 1.0, 0.45]);
        w.platte(BETON, f, &[b, d(b, 0.28), d(c, 0.28), c], [0.0, 0.0, 1.0]);
    }
    // ---- the sill, wet and green, the pipe
    w.quader(BETON, farben::BETON_DUNKEL, [0.0, 1.2], [3.0, 2.4], [-2.4, -1.42]);
    let n = if fern { 8 } else { 18 };
    w.achse(BETON, farben::BETON_DUNKEL, [0.0, -0.80, -0.05], [0.0, -0.80, 0.24], &[[0.0, 0.62], [0.29, 0.62], [0.29, 0.50], [0.02, 0.50]], n);
    w.rolle(GLATT, farben::SCHWARZ, [0.0, -0.80, 0.0], [0.0, -0.80, 0.02], 0.50, n);
    if fern {
        return w;
    }
    // (what runs out)
    w.ebene(KLAR, JE_WASSER, &[[-0.42, -1.22, 0.22], [0.42, -1.22, 0.22], [0.75, -1.40, 2.4], [-0.75, -1.40, 2.4]]);
    // ---- the flap, open a little; a rail on the wall
    let (c, s) = (cos(0.5), sin(0.5));
    let p: Vec<V> = (0..12).map(|i| { let a = i as f32 * TAU / 12.0; let y = -0.60 + 0.60 * sin(a); [0.58 * cos(a), -0.20 + y * c, 0.30 - y * s] }).collect();
    for i in 1..11 {
        w.platte_beide(ROSTIG, farben::ROST, &[p[0], p[i], p[i + 1]], [0.0, s, c]);
    }
    w.gelaender(&[[-1.6, 0.34, -0.18], [1.6, 0.34, -0.18]], 1.0, 1.1, false);
    // ---- stones
    for i in 0..15u32 {
        let (x, z) = (-2.6 + 5.2 * w01(i, 31), 2.3 + 1.8 * w01(i, 32));
        let g = 0.22 + 0.28 * w01(i, 33);
        let o = -1.75 - 0.25 * (z - 2.3) + 0.2 * (x.abs() - 1.0).max(0.0);
        w.quader_an(BRUCH, farben::FELS, [x, z], [1.7 * g, 1.3 * g], [o - 0.6, o + g], 6.0 * w01(i, 34));
    }
    w
}

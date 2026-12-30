// bild_land/haeuser/bruch -- where a wall is broken off one sees what it is made of: plaster that came off beside the edge, bricks that stand out one by
// one, stones, laths and beams, iron in concrete, torn sheet.
//
//   Bauart      how a wall is built; schichten: of what, from the outside inwards
//   kante       the broken edge along a line on a wall: what stands is on the line's left

use alloc::vec::Vec;

pub use landstrich::aufbau::{bauart, Bauart};
use landstrich::typen::Fassade;

use super::farben::{self, Fach};
use super::form::{einheit, wuerfel, wurzel, Bauplatz, Muster, Rahmen, V};
use super::stoffe::{BETON, BRETT, BRUCH, GLATT, HOHLZIEGEL, PLATTENBLECH, PUTZ, QUADER, WERKSTEIN, WELLE, ZIEGEL};
use crate::bild_land::Stoff;

/// one layer of a wall: how thick (m), of what
#[derive(Clone, Copy)]
pub struct Schicht {
    pub tief: f32,
    pub stoff: Stoff,
    pub muster: Muster,
}

pub fn schichten(f: Fassade, b: Bauart) -> Vec<Schicht> {
    let s = |tief: f32, stoff: Stoff, f: Fach| Schicht { tief, stoff, muster: Muster::Meter(f) };
    let putz = s(0.03, PUTZ, farben::BEIGE);
    let innen = s(0.02, PUTZ, farben::STOFF_HELL);
    match b {
        Bauart::Ziegel => {
            let kern = [s(0.12, ZIEGEL, farben::KAMIN), s(0.25, ZIEGEL, farben::KAMIN)];
            if matches!(f, Fassade::Backstein | Fassade::Klinker) { alloc::vec![kern[0], kern[1], innen] } else { alloc::vec![putz, kern[0], kern[1], innen] }
        }
        Bauart::Stein => alloc::vec![s(0.16, BRUCH, farben::STEIN), s(0.24, BRUCH, farben::SCHUTT), innen],
        Bauart::Fachwerk => alloc::vec![putz, s(0.14, PUTZ, farben::LEHM), innen],
        Bauart::Beton => alloc::vec![s(0.06, BETON, farben::BETON), s(0.18, BETON, farben::BETON_DUNKEL)],
        Bauart::Holz => alloc::vec![s(0.03, BRETT, farben::HOLZ), s(0.14, BRETT, farben::HOLZ_DUNKEL)],
        Bauart::Leicht => alloc::vec![putz, s(0.17, HOHLZIEGEL, farben::MARKISE), innen],
        Bauart::Blech => alloc::vec![s(0.02, WELLE, farben::STAHL_HELL), s(0.08, GLATT, farben::DAEMMUNG), s(0.02, PLATTENBLECH, farben::STAHL_HELL)],
        Bauart::Glasbau => alloc::vec![s(0.05, GLATT, farben::STAHL)],
    }
}

/// where a wall, a floor, a slope lies: a place of it (along, up, before its outer face), a direction, how its bond runs (Rahmen::verband)
pub trait Lage {
    fn p(&self, a: f32, y: f32, b: f32) -> V;
    fn d(&self, a: f32, y: f32, b: f32) -> V;
    fn verband(&self, s: Stoff) -> [f32; 2];
}

impl Lage for Rahmen {
    fn p(&self, a: f32, y: f32, b: f32) -> V {
        Rahmen::p(self, a, y, b)
    }

    fn d(&self, a: f32, y: f32, b: f32) -> V {
        Rahmen::d(self, a, y, b)
    }

    fn verband(&self, s: Stoff) -> [f32; 2] {
        Rahmen::verband(self, s)
    }
}

/// a point of the line, the way it goes there, from what stands outwards
struct Ort {
    p: [f32; 2],
    raus: [f32; 2],
}

/// how a layer breaks: a piece of it is so long (m), the most and the least it stands out
fn koernung(s: Stoff) -> (f32, f32, f32) {
    match s {
        ZIEGEL => (0.24, 0.09, -0.02),
        HOHLZIEGEL => (0.30, 0.16, -0.02),
        BRUCH | QUADER | WERKSTEIN => (0.38, 0.17, -0.02),
        BETON => (0.42, 0.10, 0.0),
        BRETT => (0.17, 0.34, 0.0),
        WELLE | PLATTENBLECH => (0.60, 0.07, 0.0),
        _ => (0.33, 0.05, 0.0),
    }
}

/// `s`: the wall as one stands before it, its outer face at b = 0; the line's heights are over s.o's ground as given (world heights)
pub fn kante(bp: &mut Bauplatz, s: &dyn Lage, zug: &[[f32; 2]], sch: &[Schicht], salz: u32) {
    if zug.len() < 2 || sch.is_empty() {
        return;
    }
    let dick: f32 = sch.iter().map(|s| s.tief).sum();
    let kern = sch.iter().enumerate().max_by(|a, b| a.1.tief.total_cmp(&b.1.tief)).map_or(0, |k| k.0);
    // ---- the line's places, so far apart as its bricks are long
    let je = koernung(sch[kern].stoff).0;
    let mut orte: Vec<Ort> = Vec::new();
    for w in zug.windows(2) {
        let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
        let l = wurzel(d[0] * d[0] + d[1] * d[1]);
        if l < 0.02 {
            continue;
        }
        let raus = [d[1] / l, -d[0] / l];
        let n = (l / je + 0.7) as usize;
        for i in 0..n.max(1) {
            let t = i as f32 / n.max(1) as f32;
            orte.push(Ort { p: [w[0][0] + d[0] * t, w[0][1] + d[1] * t], raus });
        }
    }
    let Some(e) = zug.last() else { return };
    let letzte = orte.last().map_or([0.0, 1.0], |o| o.raus);
    orte.push(Ort { p: *e, raus: letzte });
    let z = |i: usize, k: u32| wuerfel(salz ^ k.wrapping_mul(0x51_7CC1), i as u32);
    let nr = orte.len();
    let v2 = |p: [f32; 2], b: f32| -> V { s.p(p[0], p[1], b) };
    // ---- the core's layers: each piece stands out as it broke
    let mut tief = 0.0f32;
    let mut raus: Vec<Vec<f32>> = Vec::new();
    for (k, c) in sch.iter().enumerate() {
        let (_, weit, min) = koernung(c.stoff);
        // (plaster ends before the edge: nothing of it stands out)
        let duenn = c.tief < 0.05 && c.stoff == PUTZ;
        raus.push((0..nr).map(|i| if duenn { -0.004 } else { min + (weit - min) * { let a = z(i, 3 + k as u32); a * a * if k == kern { 1.0 } else { 0.8 } } }).collect());
        let _ = tief;
        tief += c.tief;
    }
    let mut b0 = 0.0f32;
    for (k, c) in sch.iter().enumerate() {
        let b1 = b0 - c.tief;
        for i in 0..nr - 1 {
            let (a, e) = (&orte[i], &orte[i + 1]);
            let r = raus[k][i];
            let q = |o: &Ort, r: f32| [o.p[0] + a.raus[0] * r, o.p[1] + a.raus[1] * r];
            let l = wurzel((e.p[0] - a.p[0]) * (e.p[0] - a.p[0]) + (e.p[1] - a.p[1]) * (e.p[1] - a.p[1]));
            let x = i as f32 * je;
            // (a slight tilt: no two of its pieces lie alike)
            let kipp = 0.10 * (z(i, 40 + k as u32) - 0.5);
            let n = einheit(s.d(a.raus[0] - kipp * a.raus[1], a.raus[1] + kipp * a.raus[0], 0.12 * (z(i, 60) - 0.5)));
            bp.wand(c.stoff, c.muster, &[v2(q(a, r), b0), v2(q(e, r), b0), v2(q(e, r), b1), v2(q(a, r), b1)], n, &[[x, b0 + 8.0], [x + l, b0 + 8.0], [x + l, b1 + 8.0], [x, b1 + 8.0]]);
            // ---- its sides towards the next pieces, the next layers
            let vor = if i > 0 { raus[k][i - 1] } else { -0.02 };
            if i > 0 && (r - vor).abs() > 0.012 {
                let d = if r > vor { -1.0 } else { 1.0 };
                let t = [-a.raus[1] * d, a.raus[0] * d];
                bp.wand(c.stoff, c.muster, &[v2(q(a, vor), b0), v2(q(a, r), b0), v2(q(a, r), b1), v2(q(a, vor), b1)], s.d(t[0], t[1], 0.0), &[[b0 + 3.0, 0.0], [b0 + 3.0, r - vor], [b1 + 3.0, r - vor], [b1 + 3.0, 0.0]]);
            }
            for (b, nb, richtung) in [(b0, k.checked_sub(1), 1.0f32), (b1, (k + 1 < sch.len()).then_some(k + 1), -1.0)] {
                let u = nb.map_or(-0.01, |n| raus[n][i]);
                if r - u > 0.008 {
                    bp.wand(c.stoff, c.muster, &[v2(q(a, u), b), v2(q(e, u), b), v2(q(e, r), b), v2(q(a, r), b)], s.d(0.0, 0.0, richtung), &[[x, a.p[1] + 60.0], [x + l, e.p[1] + 60.0], [x + l, e.p[1] + 60.0 + r - u], [x, a.p[1] + 60.0 + r - u]]);
                }
            }
        }
        b0 = b1;
    }
    // ---- beside the edge the plaster came off: the bricks under it, a lip where it still holds (outside and inside)
    let kernstoff = &sch[kern];
    for (aussen, c, b, richtung) in [(true, &sch[0], 0.0f32, 1.0f32), (false, &sch[sch.len() - 1], -dick, -1.0)] {
        if c.tief >= 0.05 || c.stoff != PUTZ {
            continue;
        }
        let weit = |i: usize| -> f32 { let g = i / 3; let t = (i % 3) as f32 / 3.0; let (p, q) = (z(g, 91 + aussen as u32), z(g + 1, 91 + aussen as u32)); let w = p + (q - p) * t; 0.04 + 0.50 * w * w + 0.06 * z(i, 95) };
        let innen = |i: usize, d: f32| -> [f32; 2] { let o = &orte[i]; [o.p[0] - o.raus[0] * d, (o.p[1] - o.raus[1] * d).max(orte[i].p[1] - 1.0)] };
        for i in 0..nr - 1 {
            let (w0, w1) = (weit(i), weit(i + 1));
            // (where the line turns the strips of its two sides would lie over each other)
            let gleich = orte[i].raus[0] * orte[i + 1].raus[0] + orte[i].raus[1] * orte[i + 1].raus[1] > 0.5;
            let (w0, w1) = if gleich { (w0, w1) } else { (w0.min(0.06), w1.min(0.06)) };
            let (p0, p1, q0, q1) = (orte[i].p, orte[i + 1].p, innen(i, w0), innen(i + 1, w1));
            let vor = b + richtung * 0.006;
            let v = s.verband(c.stoff);
            let uv = |p: [f32; 2]| [(p[0] + v[1]) * v[0], p[1] + 60.0];
            bp.wand(kernstoff.stoff, kernstoff.muster, &[v2(p0, vor), v2(p1, vor), v2(q1, vor), v2(q0, vor)], s.d(0.0, 0.0, richtung), &[uv(p0), uv(p1), uv(q1), uv(q0)]);
            // (the lip: its broken face looks to the edge)
            let (r0, r1) = (innen(i, w0 + 0.03), innen(i + 1, w1 + 0.03));
            let hoch = b + richtung * 0.022;
            let nn = einheit(s.d(orte[i].raus[0], orte[i].raus[1], 0.5 * richtung));
            bp.wand(GLATT, Muster::Farbe(farben::SCHUTT), &[v2(q0, vor), v2(q1, vor), v2(q1, hoch), v2(q0, hoch)], nn, &[[0.0; 2]; 4]);
            let nn = einheit(s.d(-0.4 * orte[i].raus[0], -0.4 * orte[i].raus[1], richtung));
            bp.wand(c.stoff, c.muster, &[v2(q0, hoch), v2(q1, hoch), v2(r1, b), v2(r0, b)], nn, &[uv(q0), uv(q1), uv(r1), uv(r0)]);
        }
    }
    // ---- what holds a wall together sticks out: iron in concrete, beams of a timber frame
    match kernstoff.stoff {
        BETON => {
            for i in 0..nr - 1 {
                if z(i, 71) < 0.55 {
                    continue;
                }
                let o = &orte[i];
                let l = 0.12 + 0.55 * z(i, 72) * z(i, 73);
                let (b, t) = (-0.05 - (dick - 0.10) * (i & 1) as f32, 0.5 * (z(i, 74) - 0.5));
                let a = v2(o.p, b);
                let m = v2([o.p[0] + o.raus[0] * l - o.raus[1] * t * l, o.p[1] + o.raus[1] * l + o.raus[0] * t * l], b);
                let e = v2([o.p[0] + o.raus[0] * l * 1.3 - o.raus[1] * t * l * 2.6, o.p[1] + o.raus[1] * l * 1.1 + o.raus[0] * t * l * 2.6], b + 0.2 * (z(i, 75) - 0.5));
                bp.rohr(GLATT, farben::ROST, a, m, [0.010, 0.010], 5);
                bp.rohr(GLATT, farben::ROST, m, e, [0.010, 0.009], 5);
            }
        }
        PUTZ if kern > 0 && kernstoff.tief < 0.16 => {
            // (a timber frame's clay: the stakes and twigs it hung on, straw in it, now and then a rail that broke off)
            let raus = |i: usize, l: f32, t: f32, b: f32| { let o = &orte[i]; v2([o.p[0] + o.raus[0] * l - o.raus[1] * t, o.p[1] + o.raus[1] * l + o.raus[0] * t], b) };
            for i in 1..nr - 1 {
                let b = -0.05 - 0.08 * z(i, 76);
                if z(i, 77) < 0.30 {
                    let (l, t) = (0.10 + 0.34 * z(i, 78) * z(i, 79), 0.12 * (z(i, 80) - 0.5));
                    bp.rohr(GLATT, if z(i, 81) < 0.4 { farben::HOLZ_DUNKEL } else { farben::HOLZ_GRAU }, raus(i, -0.05, 0.0, b), raus(i, l, t, b), [0.017, 0.010], 3);
                }
                for k in 0..2 {
                    if z(i, 82 + k) < 0.45 {
                        let (l, t, b) = (0.05 + 0.09 * z(i, 84 + k), 0.16 * (z(i, 86 + k) - 0.5), -0.04 - 0.11 * z(i, 88 + k));
                        bp.rohr(GLATT, farben::STROH, raus(i, -0.02, 0.4 * t, b), raus(i, l, t, b), [0.004, 0.003], 3);
                    }
                }
                if z(i, 96) < 0.05 {
                    bp.stab(super::stoffe::BALKEN, farben::HOLZ_DUNKEL, raus(i, -0.2, 0.0, -0.5 * dick), raus(i, 0.18 + 0.5 * z(i, 97), 0.10 * (z(i, 98) - 0.5), -0.5 * dick), 0.14);
                }
            }
        }
        _ => {}
    }
}

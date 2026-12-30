// bild_land/haeuser/tribuene -- a stadium's stand: steps up from the pitch, a row of seats on each with their backs, stairs between the blocks, a rail before the
// first row; behind it fins of concrete, ways in, a band of windows; a roof that leans out over the upper rows.
//
//   tribuene    one stand (a wing of the stadium: its front looks to the pitch)

use landstrich::math::sqrt;
use landstrich::typen::Fassade;

use super::bogen::Kleid;
use super::farben::{self, Fach};
use super::form::{einheit, wuerfel, Bauplatz, Muster};
use super::stoffe::{BETON, GLATT, PLATTENBLECH, SCHALUNG, WELLE};
use super::wand::Fluegel;
use super::Stufe;

/// from the middle of one stair to the next (m), half a stair's breadth; seats that are one piece (four of them, then a gap)
const BLOCK: f32 = 12.0;
const TREPPE: f32 = 0.70;
const BANK: f32 = 2.0;

pub fn tribuene(f: &Fluegel, bp: &mut Bauplatz) {
    let h = f.t.geschosse as f32 * f.hoch;
    let (fern, nah) = (f.stufe == Stufe::Fern, f.stufe == Stufe::Nah);
    let muster = nah || f.stufe == Stufe::Mittel && !f.knapp;
    let k = |s, c: Fach| -> Kleid { if muster { (s, Muster::Meter(c)) } else { (GLATT, Muster::Farbe(c)) } };
    let (a, b) = (f.r.a, f.r.b);
    let (u, v) = (f.null + 1.0, f.null + h - 1.6);
    let bunt = [farben::BLAU, farben::ROT, farben::GRUEN, farben::GRAU][(f.haus.wurf >> 3) as usize & 3];
    // ---- the steps, the seats on them
    let stufen = if fern { 3 } else if nah { 14 } else if f.knapp { 6 } else { 11 };
    let (tief, hoch) = (2.0 * b * 0.86 / stufen as f32, (v - u) / stufen as f32);
    let zahl = ((2.0 * a / BLOCK) as usize).max(1);
    let je = 2.0 * a / zahl as f32;
    let neigung = sqrt(tief * tief + hoch * hoch);
    for i in 0..stufen {
        let (z0, z1) = (b - tief * i as f32, b - tief * (i + 1) as f32);
        let (y0, y1) = (u + hoch * i as f32, u + hoch * (i + 1) as f32);
        let quer = |bp: &mut Bauplatz, x: [f32; 2], p: [[f32; 2]; 2], n: [f32; 2], c: Fach| {
            let e = |x: f32, q: [f32; 2]| f.r.p(x, q[1], q[0]);
            bp.wand(GLATT, Muster::Farbe(c), &[e(x[0], p[0]), e(x[1], p[0]), e(x[1], p[1]), e(x[0], p[1])], einheit(f.r.d(0.0, n[0], n[1])), &[[0.0, 0.0], [x[1] - x[0], 0.0], [x[1] - x[0], 0.0], [0.0, 0.0]]);
        };
        if fern || f.knapp {
            // (from afar: a strip of concrete, a strip of seats, as steep as the stand is)
            let t = if fern { 0.40 } else { 0.45 };
            let m = [z0 + (z1 - z0) * t, y0 + (y1 - y0) * t];
            quer(bp, [-a, a], [[z0, y0], m], [tief / neigung, hoch / neigung], farben::BETON);
            quer(bp, [-a, a], [m, [z1, y1]], [tief / neigung, hoch / neigung], bunt);
            continue;
        }
        quer(bp, [-a, a], [[z0, y0], [z1, y0]], [1.0, 0.0], farben::BETON);
        quer(bp, [-a, a], [[z1, y0], [z1, y1]], [0.0, 1.0], if nah { farben::BETON_DUNKEL } else { farben::BETON });
        for q in 0..zahl {
            let (x0, x1) = (-a + je * q as f32 + TREPPE, -a + je * (q + 1) as f32 - TREPPE);
            if !nah {
                // (a row of seats in one: from their front edge up their backs)
                quer(bp, [x0, x1], [[z1 + 0.62, y0 + 0.40], [z1 + 0.14, y0 + 0.86]], [0.7, 0.7], bunt);
                continue;
            }
            // ---- four seats of one piece, a hand's gap, the next four: a shell's curves are the ribs of the sheet, drawn out to a seat's breadth
            let baenke = ((x1 - x0) / BANK) as usize;
            let bank = (x1 - x0) / baenke.max(1) as f32;
            for j in 0..baenke {
                let w = wuerfel(f.haus.wurf ^ 0x5EA7, (i * 4096 + q * 64 + j) as u32);
                // (sun and years: some paler, a few new ones)
                let c = if w < 0.012 { farben::WEISS } else if w < 0.05 { farben::GRAU } else { bunt };
                let (p0, p1) = (x0 + bank * j as f32 + 0.04, x0 + bank * (j + 1) as f32 - 0.04);
                let mut schale = |p: [[f32; 2]; 2], n: [f32; 2]| {
                    let e = |x: f32, q: [f32; 2]| f.r.p(x, q[1], q[0]);
                    let l = 0.4 * (p1 - p0);
                    bp.wand(WELLE, Muster::Meter(c), &[e(p0, p[0]), e(p1, p[0]), e(p1, p[1]), e(p0, p[1])], einheit(f.r.d(0.0, n[0], n[1])), &[[0.0, 0.0], [l, 0.0], [l, 0.18], [0.0, 0.18]]);
                };
                let (sitz, lehne, oben) = ([z1 + 0.60, y0 + 0.43], [z1 + 0.22, y0 + 0.39], [z1 + 0.10, y0 + 0.82]);
                schale([sitz, lehne], [1.0, -0.1]);
                schale([lehne, oben], [0.27, 1.0]);
                schale([[z1 + 0.19, y0 + 0.36], [z1 + 0.07, y0 + 0.81]], [-0.27, -1.0]);
            }
            // (what they stand on)
            quer(bp, [x0, x1], [[z1 + 0.30, y0], [z1 + 0.30, y0 + 0.40]], [0.0, 1.0], farben::STAHL_DUNKEL);
        }
        if nah {
            // (half a step more on each stair)
            for q in 0..=zahl {
                let x = -a + je * q as f32;
                let (x0, x1) = ((x - TREPPE + 0.12).max(-a), (x + TREPPE - 0.12).min(a));
                bp.kasten(BETON, Muster::Meter(farben::STEIN_HELL), f.r.p(0.5 * (x0 + x1), y0, z1 + 0.22), f.r.u, f.r.v, [0.5 * (x1 - x0), 0.22], [0.0, 0.5 * hoch], false);
            }
        }
    }
    let rohr = |bp: &mut Bauplatz, p: [f32; 3], q: [f32; 3], d: f32| bp.stab(GLATT, farben::STAHL_HELL, f.r.p(p[0], p[1], p[2]), f.r.p(q[0], q[1], q[2]), d);
    if nah {
        // ---- a rail before the first row, one in the middle of every other stair
        for y in [0.55f32, 1.05] {
            rohr(bp, [-a, u + y, b - 0.05], [a, u + y, b - 0.05], 0.05);
        }
        for i in 0..=(2.0 * a / 2.4) as usize {
            let x = (-a + 0.05 + 2.4 * i as f32).min(a - 0.05);
            rohr(bp, [x, u, b - 0.05], [x, u + 1.05, b - 0.05], 0.05);
        }
        for q in (1..zahl).step_by(2) {
            let x = -a + je * q as f32;
            let p = |t: f32| [b - 0.6 - t * (2.0 * b * 0.86 - 1.2), u + 0.3 + t * (v - u - 0.6)];
            let (o, e) = (p(0.0), p(1.0));
            rohr(bp, [x, o[1] + 1.0, o[0]], [x, e[1] + 1.0, e[0]], 0.05);
            for t in 0..6 {
                let m = p(t as f32 / 5.0);
                rohr(bp, [x, m[1] - 0.6, m[0]], [x, m[1] + 1.0, m[0]], 0.05);
            }
        }
    }
    // ---- its walls: the back, the two ends, a parapet to the pitch
    let m = f.stoff();
    for n in 0..4 {
        let s = f.r.seite(n);
        let oben = if n == 0 { [u, u] } else if n == 2 { [f.null + h, f.null + h] } else if n == 1 { [f.null + h, u] } else { [u, f.null + h] };
        bp.wand(m.0, m.1, &[s.p(-s.a, f.tief, 0.0), s.p(s.a, f.tief, 0.0), s.p(s.a, oben[1], 0.0), s.p(-s.a, oben[0], 0.0)], s.d(0.0, 0.0, 1.0), &[[0.0, 0.0], [2.0 * s.a, 0.0], [2.0 * s.a, oben[1] - f.tief], [0.0, oben[0] - f.tief]]);
    }
    if !fern && !f.knapp {
        // ---- behind: fins of concrete that carry it, ways in between them, a band of windows under its top row
        let s = f.r.seite(2);
        let zahl = ((2.0 * s.a / 7.5) as usize).max(2);
        let je = 2.0 * s.a / zahl as f32;
        let be = k(SCHALUNG, farben::BETON);
        for i in 0..=zahl {
            let x = (-s.a + je * i as f32).clamp(-s.a + 0.25, s.a - 0.25);
            let p = |d: f32, y: f32, v: f32| s.p(x + d, y, v);
            let (u, o) = (f.tief, f.null + h);
            for d in [-0.22f32, 0.22] {
                bp.wand(be.0, be.1, &[p(d, u, 0.0), p(d, u, 1.7), p(d, o, 0.35), p(d, o, 0.0)], s.d(d.signum(), 0.0, 0.0), &[[0.0, 0.0], [1.7, 0.0], [0.35, o - u], [0.0, o - u]]);
            }
            bp.wand(be.0, be.1, &[p(-0.22, u, 1.7), p(0.22, u, 1.7), p(0.22, o, 0.35), p(-0.22, o, 0.35)], einheit(s.d(0.0, 0.15, 1.0)), &[[0.0, 0.0], [0.44, 0.0], [0.44, o - u], [0.0, o - u]]);
        }
        for i in 0..zahl {
            let x = -s.a + je * (i as f32 + 0.5);
            let mut feld = |(st, m): Kleid, b: f32, y0: f32, y1: f32, v: f32| bp.wand(st, m, &[s.p(x - b, y0, v), s.p(x + b, y0, v), s.p(x + b, y1, v), s.p(x - b, y1, v)], s.d(0.0, 0.0, 1.0), &[[0.0, 0.0], [2.0 * b, 0.0], [2.0 * b, y1 - y0], [0.0, y1 - y0]]);
            let glatt = |c: Fach| -> Kleid { (GLATT, Muster::Farbe(c)) };
            if i % 3 == 1 {
                feld(k(PLATTENBLECH, bunt), 1.55, f.null, f.null + 2.95, 0.02);
                feld(glatt(farben::SCHWARZ), 1.30, f.null, f.null + 2.70, 0.03);
            }
            feld(glatt(farben::GLAS), 0.42 * je, f.null + 0.66 * h, f.null + 0.80 * h, 0.02);
            if nah {
                for q in -2..=2 {
                    let x = x + q as f32 * 0.21 * je;
                    bp.stab(GLATT, farben::STAHL_HELL, s.p(x, f.null + 0.66 * h, 0.04), s.p(x, f.null + 0.80 * h, 0.04), 0.07);
                }
            }
        }
    }
    // ---- the roof leans out from behind: sheets between its girders, field by field of another age
    let zahl = ((2.0 * a / 9.0) as usize).max(2);
    let felder = if fern { 1 } else { zahl };
    for i in 0..felder {
        let (x0, x1) = (-a + 2.0 * a * i as f32 / felder as f32, -a + 2.0 * a * (i + 1) as f32 / felder as f32);
        let farbe = farben::wand(Fassade::Blech, 4, (wuerfel(f.haus.wurf ^ 0x0DAC, i as u32) * 4.0) as u32);
        let blech = k(WELLE, farbe);
        for z in [1.0f32, -1.0] {
            let e = [f.r.p(x0, f.null + h + 3.4, -b), f.r.p(x1, f.null + h + 3.4, -b), f.r.p(x1, f.null + h + 5.0, 0.55 * b), f.r.p(x0, f.null + h + 5.0, 0.55 * b)];
            bp.wand(blech.0, blech.1, &e.map(|p| [p[0], p[1] + 0.1 * z, p[2]]), f.r.d(0.0, z, -0.1 * z), &[[x0 + a, 0.0], [x1 + a, 0.0], [x1 + a, 1.55 * b], [x0 + a, 1.55 * b]]);
        }
        if nah {
            // (a gutter along its low edge, a cap over each joint)
            bp.stab(GLATT, farben::STAHL_DUNKEL, f.r.p(x0, f.null + h + 3.53, -b), f.r.p(x0, f.null + h + 5.13, 0.55 * b), 0.09);
            bp.stab(GLATT, farben::ZINK, f.r.p(x0, f.null + h + 3.42, -b - 0.08), f.r.p(x1, f.null + h + 3.42, -b - 0.08), 0.16);
        }
    }
    for i in 0..if fern { 0 } else { zahl + 1 } {
        let x = (i as f32 / zahl as f32 - 0.5) * 1.98 * a;
        bp.stab(GLATT, farben::STAHL, f.r.p(x, f.null + h - 1.0, -0.9 * b), f.r.p(x, f.null + h + 3.6, -0.9 * b), 0.3);
        bp.stab(GLATT, farben::STAHL, f.r.p(x, f.null + h - 1.0, -0.6 * b), f.r.p(x, f.null + h + 4.6, 0.2 * b), 0.2);
    }
}

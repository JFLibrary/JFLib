// bild_land/haeuser/plaetze -- what is painted or laid on a ground: the lines of a pitch and of tennis courts, the bays of a car park, the rim of
// a pool, the landing place of the barracks: as lines (the land's map paints them: ../karte)

use alloc::vec::Vec;

use landstrich::math::{cos, sin};
use landstrich::siedlung::geo::kasten;
use landstrich::typen::{Grund, P};

use super::form::wurzel;

/// where a line goes: from, to, how broad, its colour (sRGB)
pub type Hin<'a> = dyn FnMut(P, P, f32, [f64; 3]) + 'a;
const LINIE: [f64; 3] = [0.86, 0.86, 0.84];

fn ring(m: P, r: f32, breit: f32, n: usize, hin: &mut Hin) {
    let e = |i: usize| { let w = i as f32 * core::f32::consts::TAU / n as f32; (m.0 + r * cos(w), m.1 + r * sin(w)) };
    for i in 0..n {
        hin(e(i), e(i + 1), breit, LINIE);
    }
}

/// what belongs on a ground `p` of this kind
pub fn striche(art: Grund, p: &[P], hin: &mut Hin) {
    let breit = 0.12;
    if p.len() < 3 {
        return;
    }
    let k = kasten(p);
    let v = (-k.u.1, k.u.0);
    let o = |a: f32, b: f32| (k.m.0 + k.u.0 * a + v.0 * b, k.m.1 + k.u.1 * a + v.1 * b);
    let rechteck = |s: &mut Hin, a0: f32, a1: f32, b0: f32, b1: f32| {
        for (x, y) in [((a0, b0), (a1, b0)), ((a1, b0), (a1, b1)), ((a1, b1), (a0, b1)), ((a0, b1), (a0, b0))] {
            s(o(x.0, x.1), o(y.0, y.1), breit, LINIE);
        }
    };
    match art {
        Grund::Sportplatz if p.len() == 4 => {
            let (a, b) = (0.5 * k.lang - 0.03 * k.lang, 0.5 * k.kurz - 0.04 * k.kurz);
            rechteck(hin, -a, a, -b, b);
            hin(o(0.0, -b), o(0.0, b), breit, LINIE);
            // (as large as the pitch allows)
            let g = (k.lang / 105.0).min(k.kurz / 68.0);
            ring(o(0.0, 0.0), 9.15 * g, breit, 24, hin);
            if k.lang > 50.0 {
                for q in [-1.0f32, 1.0] {
                    for (tief, halb) in [(16.5 * g, 20.15 * g), (5.5 * g, 9.16 * g)] {
                        let (x0, x1) = (q * a, q * (a - tief));
                        hin(o(x0, -halb), o(x1, -halb), breit, LINIE);
                        hin(o(x1, -halb), o(x1, halb), breit, LINIE);
                        hin(o(x1, halb), o(x0, halb), breit, LINIE);
                    }
                }
            }
        }
        Grund::Tennisplatz => {
            // ---- as many courts as go beside each other, each 10.97 x 23.77
            let quer = k.kurz >= 30.0;
            let (lang, tief) = if quer { (k.lang, k.kurz) } else { (k.kurz, k.lang) };
            let zahl = (lang / 17.5) as i32;
            if tief < 28.0 || zahl < 1 {
                return;
            }
            let je = lang / zahl as f32;
            for i in 0..zahl {
                let x = (i as f32 + 0.5) * je - 0.5 * lang;
                let q = |a: f32, b: f32| if quer { o(x + a, b) } else { o(b, x + a) };
                let (w, h) = (5.485, 11.885);
                for (a, b) in [((-w, -h), (w, -h)), ((w, -h), (w, h)), ((w, h), (-w, h)), ((-w, h), (-w, -h)), ((-4.115, -h), (-4.115, h)), ((4.115, -h), (4.115, h)), ((-4.115, -6.4), (4.115, -6.4)), ((-4.115, 6.4), (4.115, 6.4)), ((0.0, -6.4), (0.0, 6.4)), ((-w - 0.9, 0.0), (w + 0.9, 0.0))] {
                    hin(q(a.0, a.1), q(b.0, b.1), breit * 0.7, LINIE);
                }
            }
        }
        // ---- one row of bays: open at its first side (landstrich siedlung/parken.rs); 2.5 m each, a single one of 3.5 m is for a wheelchair, deep ones are a
        // lorry's, 3.7 m
        Grund::Parkplatz if p.len() == 4 => {
            let d = |a: P, b: P| wurzel((b.0 - a.0) * (b.0 - a.0) + (b.1 - a.1) * (b.1 - a.1));
            let (lang, tief) = (d(p[0], p[1]), d(p[0], p[3]));
            let an = |t: f32, y: f32| {
                let (a, b) = ((p[0].0 + (p[1].0 - p[0].0) * t, p[0].1 + (p[1].1 - p[0].1) * t), (p[3].0 + (p[2].0 - p[3].0) * t, p[3].1 + (p[2].1 - p[3].1) * t));
                (a.0 + (b.0 - a.0) * y / tief, a.1 + (b.1 - a.1) * y / tief)
            };
            let sonder = (lang - landstrich::siedlung::parken::SONDER).abs() < 0.2;
            let je = if sonder { lang } else if tief > 8.0 { 3.7 } else { landstrich::siedlung::parken::BUCHT };
            let n = ((lang / je + 0.5) as i32).max(1);
            for i in 0..=n {
                let t = i as f32 / n as f32;
                hin(an(t, 0.1), an(t, tief - 0.1), breit, LINIE);
            }
            if sonder {
                // (blue, on it a wheel, a back, a head)
                hin(an(0.5, 0.35), an(0.5, tief - 0.35), lang - 0.5, [0.16, 0.30, 0.52]);
                let z = |x: f32, y: f32| an(0.5 + x / lang, 0.5 * tief - y);
                ring(z(0.0, -0.35), 0.62, 0.13, 14, hin);
                hin(z(-0.15, 0.0), z(-0.15, 0.85), 0.14, LINIE);
                hin(z(-0.15, 0.1), z(0.5, 0.1), 0.14, LINIE);
                hin(z(0.5, 0.1), z(0.75, -0.6), 0.14, LINIE);
                hin(z(-0.25, 1.15), z(-0.05, 1.15), 0.24, LINIE);
            }
        }
        Grund::Exerzierplatz => {
            // ---- where to fall in: a line round it, two rows of short marks
            let (a, b) = (0.5 * k.lang - 2.0, 0.5 * k.kurz - 2.0);
            if a > 6.0 && b > 6.0 {
                rechteck(hin, -a, a, -b, b);
                for y in [-0.45f32, 0.0, 0.45] {
                    let n = (2.0 * a / 3.0) as i32;
                    for i in 1..n {
                        let x = i as f32 * 3.0 - a;
                        hin(o(x, y * b - 0.2), o(x, y * b + 0.2), breit, LINIE);
                    }
                }
            }
        }
        // ---- an airfield's concrete: a yellow line to taxi along; on the apron one along its first side, from it one into each stand with its bar, boxes
        // of red lines between which nothing else stands, a road for lorries along the other side
        Grund::Vorfeld if p.len() == 4 => {
            const GELB: [f64; 3] = [0.82, 0.66, 0.16];
            const ROT: [f64; 3] = [0.62, 0.16, 0.13];
            if k.kurz < 30.0 {
                hin(o(-0.5 * k.lang, 0.0), o(0.5 * k.lang, 0.0), 0.30, GELB);
                return;
            }
            let d = |a: P, b: P| wurzel((b.0 - a.0) * (b.0 - a.0) + (b.1 - a.1) * (b.1 - a.1));
            let (lang, tief) = (d(p[0], p[1]), d(p[0], p[3]));
            let an = |x: f32, y: f32| (p[0].0 + (p[1].0 - p[0].0) * x / lang + (p[3].0 - p[0].0) * y / tief, p[0].1 + (p[1].1 - p[0].1) * x / lang + (p[3].1 - p[0].1) * y / tief);
            let gasse = 24.0;
            hin(an(6.0, gasse), an(lang - 6.0, gasse), 0.30, GELB);
            for x in [0.25, 0.75] {
                hin(an(x * lang, 0.0), an(x * lang, gasse), 0.30, GELB);
            }
            let n = ((lang - 8.0) / 46.0) as i32;
            let (y0, y1) = (gasse + 22.0, tief - 24.0);
            for i in 0..n {
                let x = 0.5 * lang + (i as f32 + 0.5 - 0.5 * n as f32) * 46.0;
                hin(an(x, gasse), an(x, y1 - 14.0), 0.30, GELB);
                hin(an(x - 4.0, y1 - 14.0), an(x + 4.0, y1 - 14.0), 0.45, GELB);
                for (a, b) in [((x - 21.0, y0), (x - 21.0, y1)), ((x - 21.0, y1), (x + 21.0, y1)), ((x + 21.0, y1), (x + 21.0, y0))] {
                    hin(an(a.0, a.1), an(b.0, b.1), 0.20, ROT);
                }
            }
            for y in [tief - 14.0, tief - 5.0] {
                hin(an(4.0, y), an(lang - 4.0, y), 0.15, LINIE);
            }
            let mut x = 6.0;
            while x + 3.0 < lang - 4.0 {
                hin(an(x, tief - 9.5), an(x + 3.0, tief - 9.5), 0.12, LINIE);
                x += 9.0;
            }
        }
        // ---- before gates: a line round it, hatched where nothing may stand
        Grund::Ladezone if p.len() == 4 => {
            const GELB: [f64; 3] = [0.80, 0.66, 0.20];
            for i in 0..4 {
                hin(p[i], p[(i + 1) % 4], 0.14, GELB);
            }
            let (a, b) = (0.5 * k.lang - 0.2, 0.5 * k.kurz - 0.2);
            for q in [-1.0f32, 1.0] {
                let mut x = -a;
                while x + 0.9 < a {
                    hin(o(x, q * b), o(x + 0.9, q * (b - 0.9)), 0.13, GELB);
                    x += 1.1;
                }
            }
            for i in 1..(k.lang / 3.9) as i32 {
                let x = i as f32 * k.lang / ((k.lang / 3.9) as i32) as f32 - a;
                hin(o(x, -b + 1.0), o(x, b - 1.0), breit, LINIE);
            }
        }
        Grund::Becken => {
            // ---- its rim; lanes where one swims
            if p.len() == 4 && k.lang > 20.0 && k.kurz > 10.0 {
                let bahnen = (k.kurz / 2.5) as i32;
                for i in 1..bahnen {
                    let y = (i as f32 / bahnen as f32 - 0.5) * k.kurz;
                    hin(o(-0.5 * k.lang + 1.0, y), o(0.5 * k.lang - 1.0, y), 0.3, [0.17, 0.28, 0.46]);
                }
            }
            for i in 0..p.len() {
                let (a, b) = (p[i], p[(i + 1) % p.len()]);
                // (each a little longer: they meet at the corners)
                let (dx, dz) = (b.0 - a.0, b.1 - a.1);
                let k = 0.38 / wurzel(dx * dx + dz * dz).max(0.1);
                hin((a.0 - dx * k, a.1 - dz * k), (b.0 + dx * k, b.1 + dz * k), 0.8, [0.76, 0.73, 0.66]);
            }
        }
        Grund::Landeplatz => landeplatz(k.m, 0.5 * k.lang, hin),
        Grund::Startbahn => {
            // ---- its edges, the middle line; at both its ends the bars, the number, the marks one aims at
            let (h, b) = (0.5 * k.lang, 0.5 * k.kurz);
            for q in [-1.0f32, 1.0] {
                hin(o(-h + 1.0, q * (b - 1.2)), o(h - 1.0, q * (b - 1.2)), 0.9, LINIE);
            }
            let zahl = ((k.lang - 170.0) / 50.0) as i32;
            for i in 0..zahl {
                let m = (i as f32 - 0.5 * (zahl - 1) as f32) * 50.0;
                hin(o(m - 15.0, 0.0), o(m + 15.0, 0.0), 0.7, LINIE);
            }
            for q in [-1.0f32, 1.0] {
                // (so far from this end, so far to the right as one lands there)
                let e = |weit: f32, rechts: f32| o(q * (h - weit), -q * rechts);
                for i in 0..4 {
                    for r in [-1.0f32, 1.0] {
                        let x = r * (2.2 + 3.1 * i as f32);
                        hin(e(6.0, x), e(36.0, x), 1.7, LINIE);
                    }
                }
                for r in [-1.0f32, 1.0] {
                    hin(e(205.0, r * 8.0), e(240.0, r * 8.0), 4.5, LINIE);
                    for i in 0..2 {
                        hin(e(130.0, r * (6.4 + 2.6 * i as f32)), e(150.0, r * (6.4 + 2.6 * i as f32)), 1.5, LINIE);
                    }
                }
                let hinein = (-q * k.u.0, -q * k.u.1);
                let kurs = landstrich::math::atan2(hinein.0, -hinein.1) * 18.0 / core::f32::consts::PI;
                let nr = (kurs + 36.5) as i32 % 36;
                let nr = if nr == 0 { 36 } else { nr };
                for (z, x) in [(nr / 10, -3.6f32), (nr % 10, 3.6)] {
                    // the seven strokes a figure can have: its foot, right and left below, its waist, right and left above, its top
                    let an = [0x77u8, 0x12, 0x5D, 0x5B, 0x3A, 0x6B, 0x6F, 0x52, 0x7F, 0x7B][z as usize];
                    let (l, r, u, w, t) = (x - 1.7, x + 1.7, 46.0f32, 50.5f32, 55.0f32);
                    for (bit, a, c) in [(6u8, (t, l), (t, r)), (5, (w, l), (t, l)), (4, (w, r), (t, r)), (3, (w, l), (w, r)), (2, (u, l), (w, l)), (1, (u, r), (w, r)), (0, (u, l), (u, r))] {
                        if an >> bit & 1 == 1 {
                            hin(e(a.0, a.1), e(c.0, c.1), 0.9, LINIE);
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

/// where a helicopter comes down: a ring, an H
pub fn landeplatz(m: P, r: f32, hin: &mut Hin) {
    ring(m, 0.50 * r, 0.45, 28, hin);
    for x in [-1.0f32, 1.0] {
        hin((m.0 + x * 0.13 * r, m.1 - 0.2 * r), (m.0 + x * 0.13 * r, m.1 + 0.2 * r), 0.8, LINIE);
    }
    hin((m.0 - 0.13 * r, m.1), (m.0 + 0.13 * r, m.1), 0.8, LINIE);
}

/// a pitch's nets, a court's: upright sheets (from, to), how high
pub fn netze(art: Grund, p: &[P]) -> Vec<(P, P, f32)> {
    let mut out = Vec::new();
    if art == Grund::Tennisplatz && p.len() >= 3 {
        let k = kasten(p);
        let v = (-k.u.1, k.u.0);
        let quer = k.kurz >= 30.0;
        let (lang, tief) = if quer { (k.lang, k.kurz) } else { (k.kurz, k.lang) };
        let zahl = if tief < 28.0 { 0 } else { (lang / 17.5) as i32 };
        for i in 0..zahl {
            let x = (i as f32 + 0.5) * lang / zahl as f32 - 0.5 * lang;
            let o = |a: f32| { let (a, b) = if quer { (x + a, 0.0) } else { (0.0, x + a) }; (k.m.0 + k.u.0 * a + v.0 * b, k.m.1 + k.u.1 * a + v.1 * b) };
            out.push((o(-6.4), o(6.4), 1.0));
        }
    }
    out
}

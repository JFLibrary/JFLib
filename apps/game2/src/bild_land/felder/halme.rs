// bild_land/felder/halme -- what stands on the fields near by, in pieces of some square metres: rows along +x, as they were sown; three steps of
// fineness, the coarsest hardly more than the crop's upper side.  Painted here (`bild`: 4 x 4 fields, what is no plant is a hole)
//
//   bau      a crop's measures: its rows, the piece they are planted in
//   stueck   a piece's mesh

use alloc::vec::Vec;

use landstrich::math::{cos, sin};
use landstrich::typen::Frucht;

use crate::bild_land::baeume::blatt::{self, hell, lanzett, oval, rund, Farbe, Leinwand};
use crate::bild_land::haeuser::form::{wuerfel, wurzel};
use crate::bild_weite::Netz;

const H_WEIZEN: u8 = 0;
const H_GERSTE: u8 = 1;
const H_HAFER: u8 = 2;
const H_AEHREN: u8 = 3;
const H_MAIS: u8 = 4;
const H_MAISBLATT: u8 = 5;
const H_RAPS: u8 = 6;
const H_RAPSDACH: u8 = 7;
const H_SONNE: u8 = 8;
const H_STIEL: u8 = 9;
const H_RUEBE: u8 = 10;
const H_KRAUT: u8 = 11;
const H_KOHL: u8 = 12;
const H_REBE: u8 = 13;
const H_STOPPEL: u8 = 14;
const H_BLAU: u8 = 15;

/// a crop's piece: along the rows, across them (m), how many rows it has, how high it stands
#[derive(Clone, Copy, Debug)]
pub struct Bau {
    pub lang: f32,
    pub breit: f32,
    pub reihen: i32,
    pub hoch: f32,
    /// its colour (linear, times the picture)
    pub ton: [f32; 3],
}

pub fn bau(f: Frucht) -> Option<Bau> {
    use Frucht as F;
    let b = |lang, breit, reihen, hoch, ton| Some(Bau { lang, breit, reihen, hoch, ton });
    match f {
        F::Weizen => b(2.0, 2.0, 8, 0.86, [1.0, 1.02, 1.18]),
        F::Gerste => b(2.0, 2.0, 8, 0.80, [1.0, 1.02, 1.15]),
        F::Roggen => b(2.0, 2.0, 8, 1.30, [0.88, 0.92, 0.98]),
        F::Hafer => b(2.0, 2.0, 8, 0.98, [1.0, 1.02, 1.15]),
        F::Mais => b(2.1, 3.0, 4, 2.30, [1.0, 1.0, 1.0]),
        F::Raps => b(2.0, 2.0, 5, 1.30, [1.0, 1.0, 1.0]),
        F::Rueben => b(2.0, 2.0, 4, 0.48, [1.0, 1.0, 1.0]),
        F::Kartoffeln => b(2.1, 3.0, 4, 0.52, [1.0, 1.0, 1.0]),
        F::Sonnenblumen => b(2.1, 2.8, 4, 1.90, [1.0, 1.0, 1.0]),
        F::Kohl => b(2.0, 2.4, 4, 0.40, [1.0, 1.0, 1.0]),
        F::Wein => b(4.0, 2.0, 1, 2.00, [1.0, 1.0, 1.0]),
        F::Hopfen => b(3.0, 3.0, 1, 6.60, [0.9, 1.0, 0.9]),
        F::Lavendel => b(2.0, 3.0, 2, 0.55, [1.0, 1.0, 1.0]),
        F::Spargel => b(2.0, 3.0, 2, 1.10, [1.15, 1.20, 0.95]),
        F::Stoppel => b(2.0, 2.0, 14, 0.15, [1.0, 1.0, 1.0]),
        F::Heu => b(3.0, 6.0, 1, 0.34, [0.86, 0.92, 0.66]),
        _ => None,
    }
}

/// the picture
pub fn bild() -> Vec<u8> {
    let mut l = Leinwand::neu();
    const STROH: Farbe = [0.80, 0.70, 0.42];
    // ---- corn: stalks close together with their ears
    for (feld, farbe, granne, haengt) in [(H_WEIZEN, [0.86f32, 0.73, 0.43], 0.0f32, 0.10f32), (H_GERSTE, [0.88, 0.79, 0.50], 34.0, 0.55), (H_HAFER, [0.86, 0.79, 0.53], 0.0, 0.0)] {
        l.feld(feld);
        for lage in 0..3 {
            let grund = [0.64, 0.82, 1.0][lage];
            for i in 0..24 {
                let x = 6.0 + 10.5 * i as f32 + l.w(-4.5, 4.5);
                let h = l.w(0.68, 1.0) * 206.0;
                let neigt = l.w(-14.0, 14.0);
                let k = grund * l.w(0.86, 1.10);
                let oben = (x + neigt, 252.0 - h);
                l.strich((x, 255.0), oben, [2.0, 1.3], hell(STROH, 0.80 * k));
                // (a leaf that has dried)
                if i % 2 == 0 {
                    let t = l.w(0.3, 0.7);
                    let (w, lb) = (l.w(-2.6, -0.5), l.w(26.0, 46.0));
                    l.blatt(x + neigt * t, 252.0 - h * t, w, lb, 5.0, hell([0.66, 0.60, 0.34], 0.8 * k), &lanzett);
                }
                let r = -1.5708 + neigt * 0.02 + haengt * l.w(-1.0, 1.0);
                if feld == H_HAFER {
                    // (a loose panicle)
                    for q in 0..11 {
                        let t = q as f32 / 11.0;
                        let (w, lb) = (r + l.w(-1.1, 1.1), 7.0 + 14.0 * (1.0 - t));
                        let p = (oben.0, oben.1 + 34.0 - 40.0 * t);
                        let e = (p.0 + cos(w) * lb, p.1 + sin(w) * lb);
                        l.strich(p, e, [1.0, 1.0], hell(farbe, 0.8 * k));
                        l.blatt(e.0, e.1, 1.2 + l.w(-0.4, 0.4), 9.0, 4.0, hell(farbe, k), &oval);
                    }
                } else {
                    for q in 0..8 {
                        let p = (oben.0 + cos(r) * 3.6 * q as f32, oben.1 + sin(r) * 3.6 * q as f32 + 2.0);
                        for s in [-1.0f32, 1.0] {
                            l.blatt(p.0, p.1, r + s * 0.34, 7.0, 3.4, hell(farbe, k * l.w(0.88, 1.12)), &oval);
                        }
                        if granne > 0.0 {
                            let w = r + l.w(-0.30, 0.30);
                            l.strich(p, (p.0 + cos(w) * granne, p.1 + sin(w) * granne), [0.8, 0.8], hell(farbe, 1.08 * k));
                        }
                    }
                }
            }
        }
    }
    // ---- corn from above: ears upon ears, no hole
    l.feld(H_AEHREN);
    for y in 0..256 {
        for x in 0..256 {
            let k = l.w(0.36, 0.52);
            l.punkt(x, y, hell([0.80, 0.70, 0.42], k));
        }
    }
    for i in 0..1500 {
        let (x, y, w) = (l.w(3.0, 253.0), l.w(3.0, 253.0), l.w(0.0, 6.2832));
        let k = 0.62 + 0.46 * i as f32 / 1500.0;
        let (lb, h) = (l.w(13.0, 21.0), k * l.w(0.86, 1.12));
        l.blatt(x, y, w, lb, 5.6, hell([0.86, 0.73, 0.43], h), &oval);
    }
    // ---- a maize plant: its stalk, leaves that arch over, the tassel, a cob
    l.feld(H_MAIS);
    let gruen = [0.31f32, 0.43, 0.17];
    l.strich((128.0, 256.0), (128.0, 34.0), [8.0, 4.0], [0.38, 0.47, 0.22]);
    for i in 0..11 {
        let s = if i % 2 == 0 { 1.0f32 } else { -1.0 };
        let y = 232.0 - 17.5 * i as f32;
        let (weit, hoch) = (l.w(84.0, 116.0) * if i > 8 { 0.7 } else { 1.0 }, l.w(26.0, 48.0));
        let k = l.w(0.78, 1.08);
        let mut p = (128.0, y);
        for q in 1..=22 {
            let t = q as f32 / 22.0;
            let e = (128.0 + s * weit * t, y - hoch * 4.0 * t * (0.62 - t * 0.55) * 1.6);
            let b = 13.0 * wurzel((t * 6.0).min(1.0)) * (1.0 - t * t) + 1.0;
            l.strich(p, e, [b, b], hell(gruen, k * (0.86 + 0.28 * t)));
            l.strich(p, e, [1.4, 1.4], hell([0.52, 0.60, 0.34], k));
            p = e;
        }
    }
    for i in 0..9 {
        let w = -1.5708 + (i as f32 - 4.0) * 0.20;
        l.strich((128.0, 40.0), (128.0 + cos(w) * 34.0, 40.0 + sin(w) * 34.0), [2.6, 2.0], [0.68, 0.60, 0.34]);
    }
    l.blatt(134.0, 140.0, -1.2, 40.0, 15.0, [0.46, 0.54, 0.26], &oval);
    l.strich((147.0, 104.0), (152.0, 96.0), [4.0, 3.0], [0.46, 0.28, 0.16]);
    l.feld(H_MAISBLATT);
    for x in 0..256 {
        let t = x as f32 / 255.0;
        let b = 58.0 * wurzel((t * 7.0).min(1.0)) * wurzel(1.0 - t * t * 0.98);
        for y in 0..256 {
            let d = (y as f32 - 128.0).abs();
            if d < b {
                let streif = if (y / 6) % 2 == 0 { 1.04 } else { 0.96 };
                let c = if d < 4.0 { [0.56, 0.64, 0.38] } else { hell([0.32, 0.45, 0.18], streif * (0.88 + 0.20 * t)) };
                l.punkt(x, y, c);
            }
        }
    }
    // ---- rape: stalks that part, yellow on top
    l.feld(H_RAPS);
    for lage in 0..3 {
        let grund = [0.55, 0.78, 1.0][lage];
        for i in 0..17 {
            let x = 8.0 + 14.6 * i as f32 + l.w(-6.0, 6.0);
            let h = l.w(0.72, 1.0) * 226.0;
            let e = (x + l.w(-12.0, 12.0), 252.0 - h);
            l.strich((x, 255.0), e, [2.8, 1.4], hell([0.38, 0.46, 0.24], grund));
            for q in 0..6 {
                let t = l.w(0.10, 0.70);
                let (w, lb) = (l.w(-2.9, -0.2), l.w(12.0, 26.0));
                let _ = q;
                l.blatt(x + (e.0 - x) * t, 252.0 - h * t, w, lb, 8.0, hell([0.33, 0.44, 0.24], grund * l.w(0.8, 1.1)), &oval);
            }
            for q in 0..26 {
                let t = q as f32 / 26.0;
                let (dx, dy) = (l.w(-1.0, 1.0) * (6.0 + 12.0 * t), 66.0 * t);
                let k = grund * l.w(0.84, 1.12);
                l.blatt(e.0 + dx, e.1 + dy, l.w(0.0, 6.28), 8.0, 7.0, hell([0.88, 0.77, 0.20], k), &rund);
            }
        }
    }
    l.feld(H_RAPSDACH);
    for y in 0..256 {
        for x in 0..256 {
            let k = l.w(0.8, 1.0);
            l.punkt(x, y, hell([0.42, 0.44, 0.15], k));
        }
    }
    for i in 0..2600 {
        let (x, y, w) = (l.w(3.0, 253.0), l.w(3.0, 253.0), l.w(0.0, 6.28));
        let k = (0.66 + 0.40 * i as f32 / 2600.0) * l.w(0.88, 1.08);
        l.blatt(x, y, w, 9.0, 8.0, hell([0.88, 0.77, 0.20], k), &rund);
    }
    // ---- a sunflower's head from before; its stalk with leaves
    l.feld(H_SONNE);
    for lage in 0..2 {
        for i in 0..26 {
            let w = i as f32 * 0.2417 + lage as f32 * 0.12;
            let k = [0.82, 1.0][lage] * l.w(0.9, 1.08);
            l.blatt(128.0 + cos(w) * 62.0, 128.0 + sin(w) * 62.0, w, 58.0 - 6.0 * lage as f32, 22.0, hell([0.95, 0.72, 0.08], k), &lanzett);
        }
    }
    for y in -70..=70i32 {
        for x in -70..=70i32 {
            let d = wurzel((x * x + y * y) as f32);
            if d < 70.0 {
                let k = l.w(0.8, 1.15);
                let c = if d < 34.0 { [0.34, 0.27, 0.12] } else { [0.28, 0.18, 0.09] };
                l.punkt(128 + x, 128 + y, hell(c, k));
            }
        }
    }
    l.feld(H_STIEL);
    l.strich((128.0, 256.0), (128.0, 0.0), [8.0, 7.0], [0.42, 0.50, 0.26]);
    for i in 0..9 {
        let s = if i % 2 == 0 { 1.0f32 } else { -1.0 };
        let y = 226.0 - 24.0 * i as f32;
        let (w, lb) = (if s > 0.0 { -0.35 + l.w(-0.3, 0.4) } else { -2.79 + l.w(-0.4, 0.3) }, l.w(46.0, 66.0));
        l.strich((128.0, y), (128.0 + cos(w) * 20.0, y + sin(w) * 20.0), [3.0, 2.4], [0.42, 0.50, 0.26]);
        l.blatt(128.0 + cos(w) * 18.0, y + sin(w) * 18.0, w + 0.22 * s, lb, 0.80 * lb, hell([0.31, 0.43, 0.18], l.w(0.84, 1.08)), &rund);
    }
    // ---- a beet's leaf; potatoes' leaves with their flowers; a cabbage's leaf
    l.feld(H_RUEBE);
    l.strich((128.0, 256.0), (128.0, 90.0), [13.0, 6.0], [0.52, 0.60, 0.36]);
    for y in 8..196 {
        for x in 0..256 {
            let t = (196.0 - y as f32) / 188.0;
            let b = 74.0 * wurzel((t * 4.0).min(1.0)) * wurzel(1.0 - t * t * 0.96) + 5.0 * sin(y as f32 * 0.22);
            let d = x as f32 - 128.0;
            if d.abs() < b {
                let ader = ((d.abs() * 0.9 + y as f32) * 0.16).abs();
                let ader = if ader - (ader as i32) as f32 > 0.86 { 1.18 } else { 1.0 };
                let c = if d.abs() < 4.0 { [0.54, 0.62, 0.38] } else { hell([0.28, 0.42, 0.17], ader * if d > 0.0 { 1.06 } else { 0.94 }) };
                l.punkt(x, y, c);
            }
        }
    }
    l.feld(H_KRAUT);
    for i in 0..230 {
        let q = i as f32 * 2.399_963;
        let d = 112.0 * wurzel((i as f32 + 0.5) / 230.0) * l.w(0.8, 1.04);
        let k = (0.62 + 0.42 * i as f32 / 230.0) * l.w(0.88, 1.10);
        let lb = l.w(19.0, 27.0);
        l.blatt(128.0 + d * cos(q), 130.0 + d * sin(q), q + l.w(-0.8, 0.8), lb, 0.64 * lb, hell([0.30, 0.42, 0.18], k), &oval);
    }
    for _ in 0..9 {
        let (x, y) = (l.w(50.0, 206.0), l.w(40.0, 150.0));
        for q in 0..5 {
            l.blatt(x, y, q as f32 * 1.2566, 8.0, 7.0, [0.86, 0.82, 0.84], &rund);
        }
    }
    l.feld(H_KOHL);
    for y in 0..256i32 {
        for x in 0..256i32 {
            let (dx, dy) = ((x - 128) as f32, (y - 128) as f32);
            let r = wurzel(dx * dx + 0.80 * dy * dy) + 5.0 * sin(landstrich::math::atan2(dy, dx) * 11.0);
            if r < 116.0 {
                let w = landstrich::math::atan2(dy - 90.0, dx) * 7.0;
                let ader = if (w - w as i32 as f32).abs() < 0.10 { 1.22 } else { 1.0 };
                l.punkt(x, y, hell([0.40, 0.52, 0.40], ader * (0.84 + 0.22 * r / 116.0)));
            }
        }
    }
    // ---- vines, hops: leaves on their strings
    l.feld(H_REBE);
    for i in 0..300 {
        let (x, y) = (l.w(12.0, 244.0), 10.0 + 236.0 * i as f32 / 300.0 + l.w(-12.0, 12.0));
        if l.w(0.0, 1.0) < 0.25 * (y / 256.0) {
            continue;
        }
        let k = l.w(0.60, 1.10);
        let lb = l.w(20.0, 30.0);
        l.blatt(x, y.clamp(4.0, 250.0), l.w(0.4, 2.7), lb, 0.95 * lb, hell([0.33, 0.45, 0.18], k), &rund);
    }
    // ---- stubble; lavender
    l.feld(H_STOPPEL);
    for i in 0..84 {
        let x = 3.0 + 3.0 * i as f32 + l.w(-1.2, 1.2);
        let h = l.w(110.0, 236.0);
        let k = l.w(0.62, 1.10);
        l.strich((x, 255.0), (x + l.w(-9.0, 9.0), 255.0 - h), [2.4, 2.0], hell([0.78, 0.69, 0.45], k));
    }
    l.feld(H_BLAU);
    for i in 0..54 {
        let q = -1.5708 + (i as f32 / 53.0 * 2.0 - 1.0) * 1.15;
        let h = l.w(120.0, 226.0);
        let (x0, k) = (128.0 + l.w(-16.0, 16.0), l.w(0.7, 1.1));
        let e = (x0 + cos(q) * h * 0.62, 252.0 + sin(q) * h);
        l.strich((x0, 254.0), e, [1.6, 1.2], hell([0.44, 0.50, 0.36], k));
        for t in 0..6 {
            let p = (e.0 + (x0 - e.0) * 0.05 * t as f32, e.1 + (252.0 - e.1) * 0.05 * t as f32);
            l.blatt(p.0, p.1, q + l.w(-0.8, 0.8), 9.0, 6.0, hell([0.48, 0.38, 0.62], k), &oval);
        }
    }
    l.fertig()
}

struct Zeichner {
    m: Netz,
    z: core::cell::Cell<u32>,
    salz: u32,
}

type V = [f32; 3];

impl Zeichner {
    fn w(&self, a: f32, b: f32) -> f32 {
        self.z.set(self.z.get() + 1);
        a + (b - a) * wuerfel(self.salz * 7001 + self.z.get(), 511)
    }

    /// from below on the left round
    fn viereck(&mut self, p: [V; 4], n: V, feld: u8, u: [f32; 2], v: [f32; 2]) {
        let k = self.m.0.len() as u32;
        let e = |x: f32, y: f32| [(feld % 4) as f32 * 0.25 + 0.25 * (0.01 + 0.98 * x), (feld / 4) as f32 * 0.25 + 0.25 * (0.01 + 0.98 * y)];
        self.m.0.extend(p);
        self.m.1.extend([n; 4]);
        self.m.2.extend([e(u[0], v[0]), e(u[1], v[0]), e(u[1], v[1]), e(u[0], v[1])]);
        self.m.3.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
    }

    /// upright from a to b (x, z), its upper edge moved by `d`
    fn wand(&mut self, a: [f32; 2], b: [f32; 2], y: [f32; 2], d: [f32; 2], n: V, feld: u8, u: [f32; 2]) {
        self.viereck([[a[0], y[0], a[1]], [b[0], y[0], b[1]], [b[0] + d[0], y[1], b[1] + d[1]], [a[0] + d[0], y[1], a[1] + d[1]]], n, feld, u, [1.0, 0.0]);
    }
}

/// a piece of a crop: about its middle, rows along x
pub fn stueck(f: Frucht, salz: u32, grob: usize) -> Netz {
    use Frucht as F;
    let Some(b) = bau(f) else { return Netz::default() };
    let mut z = Zeichner { m: Netz::default(), z: core::cell::Cell::new(0), salz: salz + 31 * f as u32 };
    let (l, q, h) = (b.lang, b.breit, b.hoch);
    const AUF: V = [0.0, 0.93, 0.36];
    match f {
        F::Weizen | F::Gerste | F::Roggen | F::Hafer | F::Raps => {
            let (feld, dach) = match f { F::Gerste => (H_GERSTE, H_AEHREN), F::Hafer => (H_HAFER, H_AEHREN), F::Raps => (H_RAPS, H_RAPSDACH), _ => (H_WEIZEN, H_AEHREN) };
            // ---- the rows as walls of stalks, not quite straight
            let reihen = [2 * b.reihen, b.reihen * 3 / 4, 3][grob];
            for i in 0..reihen {
                let y = (i as f32 + 0.5) / reihen as f32 * q - 0.5 * q;
                let teile = [3, 1, 1][grob];
                for t in 0..teile {
                    let (x0, x1) = (l * (t as f32 / teile as f32 - 0.5), l * ((t + 1) as f32 / teile as f32 - 0.5));
                    let (s, n) = (z.w(-0.09, 0.09), z.w(-0.07, 0.07));
                    let u = z.w(0.0, 0.3);
                    let hh = h * z.w(0.92, 1.08);
                    let nn = if i % 2 == 0 { AUF } else { [AUF[0], AUF[1], -AUF[2]] };
                    z.wand([x0 - 0.03, y + s], [x1 + 0.03, y - s], [-0.05, hh], [z.salz as f32 * 0.0 + n, 1.4 * n], nn, feld, [u, u + 0.7]);
                }
            }
            // (and across, so that one does not look along the rows through the field)
            let quer = [5, 3, 1][grob];
            for i in 0..quer {
                let x = (i as f32 + 0.5) / quer as f32 * l - 0.5 * l;
                let (s, n) = (z.w(-0.15, 0.15), z.w(-0.08, 0.08));
                z.wand([x + s, -0.5 * q], [x - s, 0.5 * q], [-0.05, h * z.w(0.92, 1.05)], [n, n], [0.36, 0.93, 0.0], feld, [0.0, 0.95]);
            }
            // ---- its upper side: near by single tufts, farther off a sheet just under the ears' tips
            if grob == 0 {
                for _ in 0..46 {
                    let (x, y, w) = (z.w(-0.5, 0.5) * l, z.w(-0.5, 0.5) * q, z.w(0.0, 3.1416));
                    let (c, s) = (cos(w) * 0.17, sin(w) * 0.17);
                    let (hh, d) = (h * z.w(0.92, 1.10), z.w(-0.10, 0.10));
                    let u = z.w(0.0, 0.7);
                    z.wand([x - c, y - s], [x + c, y + s], [0.35 * h, hh], [d, 0.8 * d], [0.3 * s, 0.95, 0.3 * c], feld, [u, u + 0.28]);
                }
            }
            let y = h * [0.70, 0.80, 0.88][grob];
            let (l, q) = (1.03 * l, 1.03 * q);
            z.viereck([[-0.5 * l, y, -0.5 * q], [0.5 * l, y, -0.5 * q], [0.5 * l, y, 0.5 * q], [-0.5 * l, y, 0.5 * q]], [0.0, 1.0, 0.0], dach, [0.0, 1.0], [0.0, 1.0]);
        }
        F::Mais | F::Sonnenblumen => {
            let je = if f == F::Mais { 0.175 } else { 0.30 };
            let n = (l / je + 0.5) as i32;
            for r in 0..b.reihen {
                let y = (r as f32 + 0.5) / b.reihen as f32 * q - 0.5 * q;
                for i in 0..n {
                    let x = (i as f32 + 0.5) / n as f32 * l - 0.5 * l + z.w(-0.03, 0.03);
                    let (y, hh, w) = (y + z.w(-0.03, 0.03), h * z.w(0.88, 1.08), z.w(0.0, 3.1416));
                    let (a1, a2) = (z.w(0.0, 1.0), z.w(0.0, 1.0));
                    if grob == 2 && i % 3 != 0 {
                        continue;
                    }
                    let breit = [0.42, 0.44, 0.62][grob];
                    let feld = if f == F::Mais { H_MAIS } else { H_STIEL };
                    let nn = [0.0, 0.90, 0.40];
                    for k in 0..[2, 1, 1][grob] {
                        let w = w + 1.5708 * k as f32;
                        // (a coarse one stands along or across its row, or one would look through)
                        let w = if grob == 2 { if (i / 3 + r) % 2 == 0 { 0.4 } else { 1.8 } } else { w };
                        let (c, s) = (cos(w) * breit, sin(w) * breit);
                        z.wand([x - c, y - s], [x + c, y + s], [-0.04, hh], [0.0, 0.0], nn, feld, [0.0, 1.0]);
                    }
                    if f == F::Mais {
                        if grob == 0 {
                            // (leaves that arch out of the stalk)
                            for k in 0..3 {
                                let w = w + 0.8 + 2.1 * k as f32 + a1;
                                let y0 = hh * (0.34 + 0.18 * k as f32 + 0.08 * a2);
                                let (c, s) = (cos(w), sin(w));
                                let (qx, qz) = (-s * 0.055, c * 0.055);
                                let p = |t: f32, k: f32| [x + c * 0.62 * t + qx * k, y0 + 0.62 * (0.75 * t - 1.05 * t * t), y + s * 0.62 * t + qz * k];
                                for (t0, t1) in [(0.0f32, 0.22f32), (0.22, 0.45), (0.45, 0.70), (0.70, 1.0)] {
                                    z.viereck([p(t0, -1.0), p(t1, -1.0), p(t1, 1.0), p(t0, 1.0)], [0.25 * c, 0.95, 0.25 * s], H_MAISBLATT, [t0, t1], [0.80, 0.20]);
                                }
                            }
                        }
                    } else {
                        // ---- the head looks to where the sun rises, a little down
                        let g = [0.17, 0.18, 0.26][grob] * (0.85 + 0.3 * a1);
                        let (y0, neigt) = (hh * 0.98, 0.35 + 0.5 * a2);
                        let v = [cos(0.35 * (a1 - 0.5)) * cos(neigt), -sin(neigt) * 0.4, sin(0.35 * (a1 - 0.5))];
                        let o = [x + 0.08, y0, y];
                        let u = [0.0, 0.0, 1.0f32];
                        let t = [sin(neigt) * 0.5, cos(neigt), 0.0];
                        let e = |a: f32, b: f32| [o[0] + g * (a * u[0] + b * t[0]), o[1] + g * (a * u[1] + b * t[1]), o[2] + g * (a * u[2] + b * t[2])];
                        z.viereck([e(-1.0, -1.0), e(1.0, -1.0), e(1.0, 1.0), e(-1.0, 1.0)], [0.5 * v[0], 0.8, 0.3 * v[2]], H_SONNE, [0.0, 1.0], [1.0, 0.0]);
                    }
                }
            }
        }
        F::Rueben | F::Kohl => {
            let je = if f == F::Kohl { 0.50 } else { 0.20 };
            let n = (l / je + 0.5) as i32;
            let feld = if f == F::Kohl { H_KOHL } else { H_RUEBE };
            for r in 0..b.reihen {
                let y = (r as f32 + 0.5) / b.reihen as f32 * q - 0.5 * q;
                for i in 0..n {
                    let x = (i as f32 + 0.5) / n as f32 * l - 0.5 * l + z.w(-0.02, 0.02);
                    let (w0, g) = (z.w(0.0, 6.28), z.w(0.84, 1.12));
                    if grob == 2 && i % 2 != 0 {
                        continue;
                    }
                    let blaetter = if f == F::Kohl { [8, 5, 3][grob] } else { [6, 3, 2][grob] };
                    for k in 0..blaetter {
                        let t = k as f32 / blaetter as f32;
                        let w = w0 + k as f32 * 2.4;
                        let (c, s) = (cos(w), sin(w));
                        let auf = if f == F::Kohl { 0.25 + 0.95 * t } else { 0.72 + 0.35 * sin(w * 3.0) };
                        let lb = h * g * if f == F::Kohl { 0.80 - 0.25 * t } else { 1.0 } * [1.0, 1.1, 1.35][grob];
                        let br = lb * if f == F::Kohl { 0.46 } else { [0.30, 0.38, 0.52][grob] };
                        let (weg, y1) = (lb * cos(auf), lb * sin(auf));
                        let (qx, qz) = (-s * br, c * br);
                        z.viereck([[x - 0.3 * qx, 0.0, y - 0.3 * qz], [x + 0.3 * qx, 0.0, y + 0.3 * qz], [x + c * weg + qx, y1, y + s * weg + qz], [x + c * weg - qx, y1, y + s * weg - qz]], [0.35 * c, 0.9, 0.35 * s], feld, [0.0, 1.0], [1.0, 0.0]);
                    }
                }
            }
        }
        F::Kartoffeln | F::Lavendel | F::Spargel => {
            // ---- a ridge full of leaves
            let (feld, je, breit, zahl) = match f { F::Kartoffeln => (H_KRAUT, 0.34, 0.62, [7, 4, 2]), F::Lavendel => (H_BLAU, 0.55, 0.80, [8, 5, 3]), _ => (H_BLAU, 0.40, 0.80, [7, 4, 2]) };
            let n = (l / je + 0.5) as i32;
            for r in 0..b.reihen {
                let y = (r as f32 + 0.5) / b.reihen as f32 * q - 0.5 * q;
                for i in 0..n {
                    let x = (i as f32 + 0.5) / n as f32 * l - 0.5 * l;
                    for k in 0..zahl[grob] {
                        let w = k as f32 * 3.1416 / zahl[grob] as f32 + z.w(-0.3, 0.3);
                        let (c, s) = (cos(w) * 0.5 * breit, sin(w) * 0.5 * breit);
                        let (dx, dy, hh) = (z.w(-0.12, 0.12), z.w(-0.12, 0.12), h * z.w(0.80, 1.10));
                        let d = z.w(-0.10, 0.10);
                        z.wand([x + dx - c, y + dy - s], [x + dx + c, y + dy + s], [-0.02, hh], [d, d], [0.2 * s, 0.92, 0.2 * c], feld, [0.0, 1.0]);
                    }
                }
            }
        }
        F::Wein | F::Hopfen => {
            let (von, dick) = if f == F::Wein { (0.62, 0.22) } else { (0.5, 0.42) };
            let zahl = if f == F::Wein { [15, 7, 3] } else { [22, 10, 4] }[grob];
            for i in 0..zahl {
                let x = (i as f32 + 0.5) / zahl as f32 * l - 0.5 * l;
                // (vines: a wall of leaves on wires; hops: columns on their strings)
                let (x, br) = if f == F::Wein { (x, 0.9 * l / zahl as f32 + 0.25) } else { (((i % 2) as f32 - 0.5) * 1.5, 0.55) };
                let w = z.w(-0.6, 0.6) + if f == F::Hopfen { i as f32 * 1.1 } else { 0.0 };
                let (c, s) = (cos(w) * 0.6 * br, sin(w) * 0.6 * br);
                let y = z.w(-1.0, 1.0) * dick * 0.5;
                let (y0, y1) = if f == F::Wein { (von + z.w(-0.1, 0.15), h * z.w(0.92, 1.05)) } else { let t = (i / 2) as f32 / (zahl / 2) as f32; (von + t * (h - von) - 0.2, von + (t + 2.6 / zahl as f32 * 1.2) * (h - von)) };
                z.wand([x - c, y - s], [x + c, y + s], [y0, y1.min(h)], [0.0, 0.0], [0.6 * s.signum() * s.abs().min(0.5), 0.72, if i % 2 == 0 { 0.6 } else { -0.6 }], H_REBE, [0.0, 1.0]);
            }
            // (its post)
            let r = if f == F::Wein { 0.035 } else { 0.08 };
            let hh = if f == F::Wein { h * 0.98 } else { h + 0.25 };
            for (a, b_, n) in [([-r, -r], [r, -r], [0.0, 0.3, -1.0]), ([r, r], [-r, r], [0.0, 0.3, 1.0]), ([-r, r], [-r, -r], [-1.0, 0.3, 0.0]), ([r, -r], [r, r], [1.0, 0.3, 0.0])] {
                z.wand([a[0] - 0.5 * l + 0.1, a[1]], [b_[0] - 0.5 * l + 0.1, b_[1]], [-0.2, hh], [0.0, 0.0], n, H_STIEL, [0.49, 0.51]);
            }
        }
        F::Stoppel => {
            let reihen = [b.reihen, 6, 2][grob];
            for i in 0..reihen {
                let y = (i as f32 + 0.5) / reihen as f32 * q - 0.5 * q;
                let (d, u) = (z.w(-0.03, 0.03), z.w(0.0, 0.3));
                z.wand([-0.5 * l, y], [0.5 * l, y], [-0.02, h * z.w(0.85, 1.1)], [d, d], [0.0, 0.95, 0.3], H_STOPPEL, [u, 0.98]);
            }
        }
        F::Heu => {
            // ---- a swath: a rounded ridge of dry grass
            let n = [6, 4, 2][grob];
            let form = |t: f32, k: f32| { let w = 3.1416 * t; [k, h * sin(w) * (0.8 + 0.2 * sin(k * 3.0)), -0.62 * cos(w)] };
            let laengs = [4, 2, 1][grob];
            for a in 0..laengs {
                let (x0, x1) = (l * (a as f32 / laengs as f32 - 0.5), l * ((a + 1) as f32 / laengs as f32 - 0.5));
                for i in 0..n {
                    let (t0, t1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
                    let w = 3.1416 * 0.5 * (t0 + t1);
                    z.viereck([form(t0, x0), form(t0, x1), form(t1, x1), form(t1, x0)], [0.0, sin(w).max(0.35), -cos(w)], H_AEHREN, [0.0, 1.0], [t0, t1]);
                }
            }
            if grob < 2 {
                for _ in 0..[34, 12][grob] {
                    let (x, y, w) = (z.w(-0.5, 0.5) * l, z.w(-0.75, 0.75), z.w(0.0, 3.14));
                    let (c, s) = (cos(w) * 0.16, sin(w) * 0.16);
                    z.wand([x - c, y - s], [x + c, y + s], [0.0, h * (1.1 - y.abs())], [z.salz as f32 * 0.0 + 0.10, 0.05], [0.2 * s, 0.95, 0.2 * c], H_STOPPEL, [0.2, 0.6]);
                }
            }
        }
        _ => {}
    }
    z.m
}

/// a picture's levels as the trees' (each field stays as full as it was)
pub fn stufen() -> Vec<Vec<u8>> {
    blatt::stufen(blatt::N, 4, bild())
}

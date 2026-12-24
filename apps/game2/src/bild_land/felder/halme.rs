// bild_land/felder/halme -- the picture of what stands on the fields: 4 x 4 fields, what is no plant is a hole (pflanzen.rs makes the plants of it)

use alloc::vec::Vec;

use landstrich::math::{cos, sin};

use crate::bild_land::baeume::blatt::{self, hell, lanzett, oval, rund, Farbe, Leinwand};
use crate::bild_land::haeuser::form::wurzel;

pub const H_WEIZEN: u8 = 0;
pub const H_GERSTE: u8 = 1;
pub const H_HAFER: u8 = 2;
pub const H_AEHREN: u8 = 3;
pub const H_MAIS: u8 = 4;
pub const H_MAISBLATT: u8 = 5;
pub const H_RAPS: u8 = 6;
pub const H_RAPSDACH: u8 = 7;
pub const H_SONNE: u8 = 8;
pub const H_STIEL: u8 = 9;
pub const H_RUEBE: u8 = 10;
pub const H_KRAUT: u8 = 11;
pub const H_KOHL: u8 = 12;
pub const H_REBE: u8 = 13;
pub const H_STOPPEL: u8 = 14;
pub const H_BLAU: u8 = 15;

/// a tuft seen from above has no round rim: how far it reaches at an angle (0.6 .. 1.4), another one each `n`
fn lappen(q: f32, n: f32) -> f32 {
    1.0 + 0.20 * sin(3.0 * q + n) + 0.13 * sin(5.0 * q + 2.3 * n) + 0.09 * sin(11.0 * q + 0.7 * n)
}

/// whether something stands at (q, r) of it: all of it in its middle, fewer and fewer to the rim, so that tufts beside each other run into one
fn steht(l: &mut Leinwand, q: f32, r: f32, weit: f32, n: f32) -> bool {
    let x = r / (weit * lappen(q, n));
    x < 1.12 && l.w(0.0, 1.0) > (x - 0.50) / 0.62
}

/// the picture
pub fn bild() -> Vec<u8> {
    let mut l = Leinwand::neu();
    const STROH: Farbe = [0.80, 0.70, 0.42];
    // ---- corn: stalks close together with their ears
    for (feld, farbe, granne, haengt) in [(H_WEIZEN, [0.86f32, 0.73, 0.43], 0.0f32, 0.10f32), (H_GERSTE, [0.88, 0.76, 0.46], 34.0, 0.55), (H_HAFER, [0.87, 0.745, 0.45], 0.0, 0.0)] {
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
    // ---- corn from above: ears upon ears, a tuft with a frayed rim (a patch of the field's upper side; many of them lie over each other)
    l.feld(H_AEHREN);
    for y in 0..256 {
        for x in 0..256 {
            let (dx, dy) = ((x - 128) as f32, (y - 128) as f32);
            let k = l.w(0.44, 0.60);
            if wurzel(dx * dx + dy * dy) < 62.0 * lappen(landstrich::math::atan2(dy, dx), 1.0) + 150.0 * (k - 0.52) {
                l.punkt(x, y, hell([0.80, 0.70, 0.42], k));
            }
        }
    }
    for i in 0..1700 {
        let (q, r) = (l.w(0.0, 6.2832), 118.0 * wurzel(l.w(0.0, 1.0)));
        if !steht(&mut l, q, r, 102.0, 1.0) {
            continue;
        }
        let (x, y, w) = (128.0 + r * cos(q), 128.0 + r * sin(q), q + l.w(-1.3, 1.3));
        let k = 0.66 + 0.40 * i as f32 / 1700.0;
        let (lb, h) = (l.w(13.0, 22.0), k * l.w(0.86, 1.12));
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
            let (dx, dy) = ((x - 128) as f32, (y - 128) as f32);
            let k = l.w(0.8, 1.0);
            if wurzel(dx * dx + dy * dy) < 62.0 * lappen(landstrich::math::atan2(dy, dx), 4.0) + 120.0 * (k - 0.9) {
                l.punkt(x, y, hell([0.42, 0.44, 0.15], k));
            }
        }
    }
    for i in 0..2800 {
        let (q, r) = (l.w(0.0, 6.2832), 120.0 * wurzel(l.w(0.0, 1.0)));
        if !steht(&mut l, q, r, 104.0, 4.0) {
            continue;
        }
        let k = (0.68 + 0.38 * i as f32 / 2800.0) * l.w(0.88, 1.08);
        l.blatt(128.0 + r * cos(q), 128.0 + r * sin(q), l.w(0.0, 6.28), 9.0, 8.0, hell([0.88, 0.77, 0.20], k), &rund);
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

/// a picture's levels as the trees' (each field stays as full as it was)
pub fn stufen(bild: &[u8]) -> Vec<Vec<u8>> {
    blatt::stufen(blatt::N, 4, bild.to_vec())
}

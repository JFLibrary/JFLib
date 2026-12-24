// bild_land/baeume/blatt -- the pictures the trees are made of: twigs with their leaves or needles on cards (one picture of 4 x 4 fields, what is
// no leaf is a hole), barks that repeat round and up a trunk, each with its relief
//
//   F_..       the fields
//   blaetter   the picture of the twigs; `stufen` its smaller levels, in which as much of each field stays covered as in the first one (else a crown
//              grows thin with the distance)
//   rinde      a bark: colours, normals

use alloc::vec;
use alloc::vec::Vec;

use landstrich::math::{cos, sin};

use crate::bild_land::haeuser::form::{wuerfel, wurzel};

/// the picture's side, a field's
pub const N: usize = 1024;
const F: usize = 256;

pub const F_BUCHE: u8 = 0;
pub const F_LINDE: u8 = 1;
pub const F_AHORN: u8 = 2;
pub const F_EICHE: u8 = 3;
pub const F_ESCHE: u8 = 4;
pub const F_WEIDE: u8 = 5;
pub const F_PAPPEL: u8 = 6;
pub const F_BUSCH: u8 = 7;
pub const F_FICHTE: u8 = 8;
/// a spruce's bough from the side, its twigs hanging
pub const F_HAENGT: u8 = 9;
pub const F_TANNE: u8 = 10;
pub const F_LAERCHE: u8 = 11;
/// long needles in tufts
pub const F_KIEFER: u8 = 12;
/// twigs without leaves
pub const F_DUERR: u8 = 13;
pub const F_APFEL: u8 = 14;
/// a fern's frond
pub const F_FARN: u8 = 15;

pub struct Leinwand {
    pub p: Vec<u8>,
    x0: i32,
    y0: i32,
    z: core::cell::Cell<u32>,
}

pub type Farbe = [f32; 3];

pub fn hell(c: Farbe, k: f32) -> Farbe {
    [c[0] * k, c[1] * k, c[2] * k]
}

impl Leinwand {
    pub fn neu() -> Leinwand {
        Leinwand { p: vec![0u8; N * N * 4], x0: 0, y0: 0, z: core::cell::Cell::new(0) }
    }

    /// what is no leaf takes the mean colour of its field: no dark rims where the levels mix
    pub fn fertig(self) -> Vec<u8> {
        fuellen(self.p)
    }

    pub fn feld(&mut self, n: u8) {
        self.x0 = (n as usize % 4 * F) as i32;
        self.y0 = (n as usize / 4 * F) as i32;
        self.z.set(n as u32 * 100_000);
    }

    pub fn w(&self, a: f32, b: f32) -> f32 {
        self.z.set(self.z.get() + 1);
        a + (b - a) * wuerfel(self.z.get(), 811)
    }

    pub fn punkt(&mut self, x: i32, y: i32, c: Farbe) {
        if (1..F as i32 - 1).contains(&x) && (1..F as i32 - 1).contains(&y) {
            let i = ((self.y0 + y) as usize * N + (self.x0 + x) as usize) * 4;
            for q in 0..3 {
                self.p[i + q] = (c[q].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            }
            self.p[i + 3] = 255;
        }
    }

    /// a leaf: where its stalk is, which way it points, how long, how broad; `form(u, v)`: > 0 inside (u 0 .. 1 along it, v -1 .. 1 across)
    #[allow(clippy::too_many_arguments)]
    pub fn blatt(&mut self, x: f32, y: f32, w: f32, l: f32, b: f32, c: Farbe, form: &dyn Fn(f32, f32) -> f32) {
        let (s, k) = (sin(w), cos(w));
        let r = l + b + 1.0;
        for py in (y - r) as i32..=(y + r) as i32 {
            for px in (x - r) as i32..=(x + r) as i32 {
                let (dx, dy) = (px as f32 + 0.5 - x, py as f32 + 0.5 - y);
                let (u, v) = ((dx * k + dy * s) / l, (-dx * s + dy * k) / (0.5 * b));
                if (0.0..=1.0).contains(&u) && form(u, v) > 0.0 {
                    // (one half lighter than the other, the rib, darker towards the stalk)
                    let h = 1.0 + if v > 0.0 { 0.10 } else { -0.10 } - if v.abs() < 0.13 { 0.12 } else { 0.0 } + 0.16 * (u - 0.5);
                    self.punkt(px, py, hell(c, h));
                }
            }
        }
    }

    pub fn strich(&mut self, a: (f32, f32), b: (f32, f32), d: [f32; 2], c: Farbe) {
        let l = wurzel((b.0 - a.0) * (b.0 - a.0) + (b.1 - a.1) * (b.1 - a.1)).max(0.01);
        let n = (l * 2.0) as i32 + 1;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let (x, y, r) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, 0.5 * (d[0] + (d[1] - d[0]) * t));
            for py in (y - r) as i32..=(y + r) as i32 {
                for px in (x - r) as i32..=(x + r) as i32 {
                    let (dx, dy) = (px as f32 + 0.5 - x, py as f32 + 0.5 - y);
                    if dx * dx + dy * dy <= r * r + 0.3 {
                        self.punkt(px, py, hell(c, 1.0 - 0.35 * dx / r.max(0.8)));
                    }
                }
            }
        }
    }
}

const ZWEIG: Farbe = [0.27, 0.215, 0.15];

pub fn oval(u: f32, v: f32) -> f32 {
    // (broadest below its middle, a point)
    let b = 2.9 * wurzel(u.max(0.0)) * (1.0 - u) * (1.0 - 0.18 * u);
    b - v.abs()
}

pub fn lanzett(u: f32, v: f32) -> f32 {
    4.0 * u * (1.0 - u) - v.abs()
}

pub fn rund(u: f32, v: f32) -> f32 {
    3.4 * wurzel(u.max(0.0)) * (1.0 - u) - v.abs()
}

fn gelappt(u: f32, v: f32) -> f32 {
    // (an oak's: narrow at the stalk, three bays a side)
    let b = 2.2 * u * (1.18 - u) * (1.0 + 0.30 * cos(u * 22.0));
    b * if u > 0.96 { 0.4 } else { 1.0 } - v.abs()
}

fn stern(u: f32, v: f32) -> f32 {
    // (a maple's: five points about its middle)
    let (x, y) = (u - 0.45, 0.5 * v);
    let r = wurzel(x * x + y * y);
    let w = landstrich::math::atan2(y, x);
    let a = (w * 2.5).abs();
    let z = a / 3.1416;
    let z = (z - z as i32 as f32 - 0.5).abs() * 2.0;
    0.27 + 0.27 * z * z - r
}

/// the twigs
pub fn blaetter() -> Vec<u8> {
    let mut l = Leinwand::neu();
    // ---- broad leaves: a twig comes in from below, parts, leaves to both sides of each part
    // (a fan of twigs: how many, how long; leaves: how long and broad, their shape, colour, from twig to twig)
    struct Fach_ {
        feld: u8,
        aeste: i32,
        weit: f32,
        je: f32,
        l: [f32; 2],
        b: f32,
        form: fn(f32, f32) -> f32,
        farbe: Farbe,
        bunt: f32,
        /// how far a leaf stands off its twig (rad)
        ab: f32,
    }
    let liste = [
        Fach_ { feld: F_BUCHE, aeste: 9, weit: 1.15, je: 8.5, l: [15.0, 21.0], b: 0.60, form: oval, farbe: [0.335, 0.440, 0.195], bunt: 0.05, ab: 0.95 },
        Fach_ { feld: F_LINDE, aeste: 9, weit: 1.30, je: 9.5, l: [15.0, 20.0], b: 0.86, form: rund, farbe: [0.350, 0.450, 0.220], bunt: 0.05, ab: 1.1 },
        Fach_ { feld: F_AHORN, aeste: 7, weit: 1.20, je: 15.0, l: [25.0, 33.0], b: 1.0, form: stern, farbe: [0.350, 0.440, 0.185], bunt: 0.06, ab: 0.9 },
        Fach_ { feld: F_EICHE, aeste: 8, weit: 1.35, je: 9.0, l: [19.0, 26.0], b: 0.62, form: gelappt, farbe: [0.310, 0.390, 0.175], bunt: 0.06, ab: 0.8 },
        Fach_ { feld: F_PAPPEL, aeste: 8, weit: 0.95, je: 11.0, l: [13.0, 17.0], b: 0.88, form: rund, farbe: [0.340, 0.430, 0.215], bunt: 0.06, ab: 1.2 },
        Fach_ { feld: F_BUSCH, aeste: 13, weit: 1.55, je: 8.0, l: [11.0, 16.0], b: 0.66, form: oval, farbe: [0.325, 0.415, 0.200], bunt: 0.09, ab: 1.0 },
        Fach_ { feld: F_APFEL, aeste: 10, weit: 1.40, je: 9.0, l: [13.0, 18.0], b: 0.62, form: oval, farbe: [0.345, 0.430, 0.230], bunt: 0.07, ab: 0.9 },
    ];
    for f in &liste {
        l.feld(f.feld);
        // (first those behind: darker)
        for lage in 0..3 {
            let grund = [0.60, 0.80, 1.0][lage];
            for i in 0..f.aeste {
                let t = (i as f32 + 0.5) / f.aeste as f32 * 2.0 - 1.0;
                let start = (128.0 + l.w(-3.0, 3.0), 250.0 - 150.0 * (1.0 - t.abs()) * l.w(0.3, 0.7));
                let richt = -1.5708 + t * f.weit + l.w(-0.16, 0.16) + [0.12, -0.10, 0.0][lage];
                let lang = (120.0 + 100.0 * (1.0 - t.abs()) * 0.55) * l.w(0.72, 1.0);
                let mut p = (128.0, 252.0);
                if lage == 1 {
                    l.strich(p, start, [3.4, 2.6], ZWEIG);
                }
                p = start;
                let mut w = richt;
                let mut weg = 0.0;
                let mut seite = 1.0;
                while weg < lang {
                    let q = (p.0 + cos(w) * f.je, p.1 + sin(w) * f.je);
                    if lage == 1 {
                        l.strich(p, q, [2.2 * (1.0 - 0.7 * weg / lang) + 0.6, 1.8 * (1.0 - 0.7 * weg / lang) + 0.6], ZWEIG);
                    }
                    p = q;
                    weg += f.je;
                    w += l.w(-0.13, 0.13);
                    // (leaves by turns to the left and right, and one at the end)
                    let n = if weg + f.je >= lang { 3 } else { 1 };
                    for k in 0..n {
                        let lb = l.w(f.l[0], f.l[1]) * if n > 1 { 1.0 } else { 0.72 + 0.28 * (weg / lang) };
                        let ww = w + if n > 1 { (k as f32 - 1.0) * 0.75 } else { seite * f.ab } + l.w(-0.30, 0.30);
                        let h = grund * l.w(0.84, 1.10);
                        let b = f.bunt;
                        let c = [f.farbe[0] * (1.0 + l.w(-b, 2.0 * b)), f.farbe[1] * (1.0 + l.w(-b, b)), f.farbe[2] * (1.0 + l.w(-2.0 * b, 2.0 * b))];
                        l.blatt(p.0, p.1, ww, lb, lb * f.b, hell(c, h), &f.form);
                        seite = -seite;
                    }
                }
            }
        }
        if f.feld == F_APFEL {
            for _ in 0..9 {
                let (x, y) = (l.w(50.0, 206.0), l.w(40.0, 200.0));
                let rot = l.w(0.0, 1.0);
                for py in -5..=5i32 {
                    for px in -5..=5i32 {
                        if px * px + py * py <= 24 {
                            let h = 1.0 - 0.06 * (px + py) as f32;
                            l.punkt(x as i32 + px, y as i32 + py, hell([0.60 + 0.08 * rot, 0.42 - 0.26 * rot, 0.16], h));
                        }
                    }
                }
            }
        }
    }
    // ---- an ash's: leaflets in pairs along a stalk
    l.feld(F_ESCHE);
    for lage in 0..2 {
        for i in 0..11 {
            let t = (i as f32 + 0.5) / 11.0 * 2.0 - 1.0;
            let w0 = -1.5708 + 1.45 * t + l.w(-0.15, 0.15);
            let s = (128.0 + 30.0 * t, 190.0 - 60.0 * (1.0 - t.abs()) + 30.0 * lage as f32);
            l.strich((128.0, 252.0), s, [3.0, 1.6], ZWEIG);
            let lang = l.w(86.0, 122.0);
            let e = (s.0 + cos(w0) * lang, s.1 + sin(w0) * lang);
            l.strich(s, e, [1.5, 1.0], [0.34, 0.40, 0.20]);
            for k in 1..8 {
                let q = k as f32 / 7.0;
                let p = (s.0 + (e.0 - s.0) * q, s.1 + (e.1 - s.1) * q);
                for z in [-1.0f32, 1.0] {
                    let h = [0.72, 1.0][lage] * l.w(0.85, 1.1);
                    let lb = l.w(21.0, 27.0) * (1.0 - 0.25 * q);
                    let ww = if k == 7 { w0 + 0.3 * z } else { w0 + z * l.w(0.85, 1.15) };
                    l.blatt(p.0, p.1, ww, lb, 0.34 * lb, hell([0.335, 0.435, 0.190], h), &lanzett);
                }
            }
        }
    }
    // ---- a willow's strands, hanging from the upper edge
    l.feld(F_WEIDE);
    for i in 0..19 {
        let x0 = 10.0 + 12.6 * i as f32 + l.w(-4.0, 4.0);
        let (lang, neigt) = (l.w(150.0, 250.0), l.w(-16.0, 16.0));
        let tief = if i % 3 == 0 { 0.72 } else { 1.0 };
        // (they come out of a rounded bunch of twigs, not of a rail)
        let seite = (x0 - 128.0) / 118.0;
        let mut y = 3.0 + 74.0 * seite * seite + l.w(0.0, 34.0);
        let mut alt = (x0, y);
        while y < lang {
            let x = x0 + neigt * y / 250.0 + 3.0 * sin(y * 0.045 + i as f32);
            l.strich(alt, (x, y), [1.4, 1.2], [0.36, 0.33, 0.18]);
            alt = (x, y);
            for s in [-1.0f32, 1.0] {
                let h = tief * l.w(0.80, 1.10);
                let lb = l.w(17.0, 24.0);
                let w = 1.5708 - s * l.w(0.25, 0.65);
                l.blatt(x, y, w, lb, 0.24 * lb, hell([0.400, 0.480, 0.270], h), &lanzett);
            }
            y += 7.0;
        }
    }
    // ---- a spruce's bough from above: the stem from below upwards, side twigs shorter towards its tip, each thick with needles
    let nadeln = |l: &mut Leinwand, a: (f32, f32), b: (f32, f32), lang: f32, je: f32, c: Farbe, h: [f32; 2]| {
        let d = wurzel((b.0 - a.0) * (b.0 - a.0) + (b.1 - a.1) * (b.1 - a.1)).max(0.1);
        let w = landstrich::math::atan2(b.1 - a.1, b.0 - a.0);
        let n = (d / je) as i32 + 1;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let p = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            for s in [-1.0f32, 1.0] {
                let ww = w + s * l.w(0.45, 1.0);
                let q = lang * l.w(0.75, 1.1) * (1.0 - 0.3 * t);
                let k = l.w(h[0], h[1]) * (0.86 + 0.24 * t);
                l.strich(p, (p.0 + cos(ww) * q, p.1 + sin(ww) * q), [2.0, 1.0], hell(c, k));
            }
        }
    };
    for (feld, grund, lang, haengt, zahl) in [(F_FICHTE, [0.245f32, 0.320, 0.190], 9.0f32, 0.62f32, 24), (F_TANNE, [0.210, 0.300, 0.190], 8.0, 1.05, 21), (F_LAERCHE, [0.365, 0.445, 0.215], 8.0, 0.85, 17)] {
        l.feld(feld);
        for lage in 0..2 {
            for k in 0..zahl {
                let t = k as f32 / zahl as f32;
                let y = 246.0 - 232.0 * t;
                let q = 116.0 * (1.0 - t * 0.93) * l.w(0.78, 1.0) * if k < 2 { 0.7 } else { 1.0 };
                for s in [-1.0f32, 1.0] {
                    let w = -1.5708 + s * (haengt + l.w(-0.10, 0.10));
                    let a = (128.0, y + if lage == 0 { 6.0 } else { 0.0 });
                    let b = (a.0 + cos(w) * q, a.1 + sin(w) * q);
                    let h = if lage == 0 { [0.50, 0.72] } else { [0.82, 1.18] };
                    l.strich(a, b, [2.4, 1.0], ZWEIG);
                    // (a twig has twigs of its own)
                    let n = (q / 17.0) as i32;
                    for i in 1..n {
                        let u = i as f32 / n as f32;
                        let p = (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u);
                        let lb = 24.0 * (1.0 - 0.6 * u) * l.w(0.7, 1.1);
                        for z in [-1.0f32, 1.0] {
                            let ww = w + z * 0.75;
                            nadeln(&mut l, p, (p.0 + cos(ww) * lb, p.1 + sin(ww) * lb), lang * 0.8, if feld == F_LAERCHE { 5.0 } else { 3.0 }, grund, h);
                        }
                    }
                    nadeln(&mut l, a, b, lang, if feld == F_LAERCHE { 5.0 } else { 3.0 }, grund, h);
                }
            }
            nadeln(&mut l, (128.0, 30.0), (128.0, 6.0), lang, 3.0, grund, [0.9, 1.15]);
        }
        l.strich((128.0, 254.0), (128.0, 40.0), [5.0, 1.5], ZWEIG);
    }
    // ---- the same from the side: along the upper edge the bough, its twigs hang from it like a curtain
    l.feld(F_HAENGT);
    for lage in 0..2 {
        for i in 0..34 {
            let x = 6.0 + 7.3 * i as f32 + l.w(-3.0, 3.0);
            let t = x / 256.0;
            // (longest in the middle)
            let lang = (60.0 + 330.0 * t * (1.0 - t)) * l.w(0.55, 1.0) * if lage == 0 { 1.15 } else { 1.0 };
            let y = 14.0 + 10.0 * t * t;
            let h = if lage == 0 { [0.45, 0.68] } else { [0.78, 1.12] };
            let e = x + l.w(-7.0, 9.0);
            nadeln(&mut l, (x, y), (e, y + lang), 9.0, 3.0, [0.235, 0.310, 0.185], h);
        }
    }
    l.strich((2.0, 12.0), (254.0, 24.0), [5.0, 1.6], ZWEIG);
    // ---- tufts of long needles, each on the end of a twig
    l.feld(F_KIEFER);
    for lage in 0..3 {
        for i in 0..15 {
            let q = i as f32 * 2.399_963 + lage as f32;
            let d = 96.0 * wurzel((i as f32 + 0.4) / 15.0);
            let m = (128.0 + d * cos(q), 120.0 + 0.92 * d * sin(q));
            if lage == 1 {
                l.strich((128.0, 250.0), m, [2.6, 1.2], [0.36, 0.25, 0.16]);
            }
            for k in 0..46 {
                let a = k as f32 * 0.1366 + l.w(-0.12, 0.12);
                // (they reach outwards and up)
                let lb = l.w(19.0, 29.0) * (1.0 + 0.25 * cos(a - q));
                let h = [0.50, 0.78, 1.05][lage] * l.w(0.85, 1.15);
                l.strich(m, (m.0 + lb * cos(a), m.1 + lb * sin(a) - 3.0), [1.5, 1.0], hell([0.235, 0.325, 0.190], h));
            }
        }
    }
    // ---- dead twigs
    l.feld(F_DUERR);
    for i in 0..13 {
        let t = i as f32 / 12.0 * 2.0 - 1.0;
        let mut p = (128.0, 254.0);
        let mut w = -1.5708 + 0.9 * t;
        let grau = l.w(0.34, 0.50);
        let c = [grau, grau * 0.94, grau * 0.84];
        for k in 0..13 {
            let q = (p.0 + cos(w) * 17.0, p.1 + sin(w) * 17.0);
            let d = 3.4 - 0.22 * k as f32;
            l.strich(p, q, [d, d - 0.2], c);
            if k > 1 {
                let s = if k % 2 == 0 { 1.0 } else { -1.0 };
                let ww = w + s * l.w(0.5, 1.0);
                let lb = l.w(16.0, 44.0);
                l.strich(q, (q.0 + cos(ww) * lb, q.1 + sin(ww) * lb), [1.7, 1.0], c);
            }
            p = q;
            w += l.w(-0.22, 0.22);
        }
    }
    // ---- a fern's frond: feathers of feathers
    l.feld(F_FARN);
    for k in 0..34 {
        let t = k as f32 / 34.0;
        let y = 250.0 - 238.0 * t;
        let q = 112.0 * wurzel((t * 5.0).min(1.0)) * (1.0 - t) * l.w(0.88, 1.0) + 3.0;
        for s in [-1.0f32, 1.0] {
            let w = -1.5708 + s * 1.22;
            let n = (q / 5.0) as i32;
            for i in 0..=n {
                let u = i as f32 / n.max(1) as f32;
                let p = (128.0 + cos(w) * q * u, y + sin(w) * q * u);
                let lb = (9.0 * (1.0 - 0.75 * u) + 1.5) * (1.0 - 0.35 * t);
                for z in [-1.0f32, 1.0] {
                    let h = l.w(0.74, 1.12);
                    l.strich(p, (p.0 + cos(w + z * 1.15) * lb, p.1 + sin(w + z * 1.15) * lb), [2.4, 1.0], hell([0.305, 0.390, 0.180], h));
                }
            }
        }
    }
    l.strich((128.0, 254.0), (128.0, 16.0), [3.0, 1.2], [0.32, 0.36, 0.16]);
    l.fertig()
}

fn fuellen(mut p: Vec<u8>) -> Vec<u8> {
    for f in 0..16 {
        let (x0, y0) = (f % 4 * F, f / 4 * F);
        let mut s = [0u64; 4];
        for y in y0..y0 + F {
            for x in x0..x0 + F {
                let i = (y * N + x) * 4;
                if p[i + 3] > 0 {
                    for q in 0..3 {
                        s[q] += p[i + q] as u64;
                    }
                    s[3] += 1;
                }
            }
        }
        for y in y0..y0 + F {
            for x in x0..x0 + F {
                let i = (y * N + x) * 4;
                if p[i + 3] == 0 {
                    for q in 0..3 {
                        p[i + q] = (s[q] / s[3].max(1)) as u8;
                    }
                }
            }
        }
    }
    p
}

/// a picture's levels down to one texel (its side a power of two), `felder` a side; each field stays as full of leaves as it was
pub fn stufen(n: usize, felder: usize, p: Vec<u8>) -> Vec<Vec<u8>> {
    let voll = |p: &[u8], n: usize, f: usize, k: f32| -> f32 {
        let je = (n / felder).max(1);
        let (x0, y0) = (f % felder * je, f / felder * je);
        let mut z = 0;
        for y in y0..(y0 + je).min(n) {
            for x in x0..(x0 + je).min(n) {
                z += u32::from(p[(y * n + x) * 4 + 3] as f32 * k >= 127.5);
            }
        }
        z as f32 / (je * je) as f32
    };
    let soll: Vec<f32> = (0..felder * felder).map(|f| voll(&p, n, f, 1.0)).collect();
    let mut out = vec![p];
    let mut m = n;
    while m > 1 {
        let vor = &out[out.len() - 1];
        let k = m / 2;
        let mut q = vec![0u8; k * k * 4];
        for y in 0..k {
            for x in 0..k {
                let mut s = [0.0f32; 4];
                for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let i = ((2 * y + b) * m + 2 * x + a) * 4;
                    // (the leaves' own colour, not the holes')
                    let g = vor[i + 3] as f32 / 255.0 + 0.02;
                    for c in 0..3 {
                        let v = vor[i + c] as f32 / 255.0;
                        s[c] += v * v * g;
                    }
                    s[3] += g;
                }
                let i = (y * k + x) * 4;
                for c in 0..3 {
                    q[i + c] = (wurzel(s[c] / s[3]) * 255.0 + 0.5) as u8;
                }
                q[i + 3] = ((s[3] - 0.08) * 0.25 * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
            }
        }
        if k >= felder * 4 {
            let je = k / felder;
            for (f, soll) in soll.iter().enumerate() {
                let (mut a, mut b) = (0.3f32, 5.0f32);
                for _ in 0..12 {
                    let c = 0.5 * (a + b);
                    if voll(&q, k, f, c) < *soll { a = c } else { b = c }
                }
                let (x0, y0) = (f % felder * je, f / felder * je);
                for y in y0..y0 + je {
                    for x in x0..x0 + je {
                        let i = (y * k + x) * 4 + 3;
                        q[i] = (q[i] as f32 * b).min(255.0) as u8;
                    }
                }
            }
        }
        out.push(q);
        m = k;
    }
    out
}

// ---- barks

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Rinde {
    /// grey and nearly smooth
    Buche,
    /// deep furrows
    Eiche,
    /// thin scales, red-brown and grey
    Fichte,
    /// grey, finely furrowed
    Esche,
    /// weathered wood without its bark
    Tot,
    /// plates of orange and grey
    Kiefer,
    /// white, black cracks across it
    Birke,
}

pub const ALLE_RINDEN: [Rinde; 7] = [Rinde::Buche, Rinde::Eiche, Rinde::Fichte, Rinde::Esche, Rinde::Tot, Rinde::Kiefer, Rinde::Birke];
pub const RINDEN: usize = ALLE_RINDEN.len();
pub const RINDE_N: usize = 256;

/// smooth noise that comes back after `p` squares (u, v 0 .. 1)
fn rausch(u: f32, v: f32, px: i32, py: i32, s: u32) -> f32 {
    let (x, y) = (u * px as f32, v * py as f32);
    let (i, k) = (x as i32, y as i32);
    let w = |t: f32| t * t * (3.0 - 2.0 * t);
    let (a, b) = (w(x - i as f32), w(y - k as f32));
    let g = |di: i32, dk: i32| wuerfel((((i + di) % px) * 131 + ((k + dk) % py) * 7919) as u32, s);
    let (o, e) = (g(0, 0) + (g(1, 0) - g(0, 0)) * a, g(0, 1) + (g(1, 1) - g(0, 1)) * a);
    o + (e - o) * b
}

/// plates that come back after px across and py up: how far a place is from the crack between its plate and the next one (squares), its plate's number
fn platten(u: f32, v: f32, px: i32, py: i32, s: u32) -> (f32, u32) {
    let (x, y) = (u * px as f32, v * py as f32);
    let (i, k) = (x as i32, y as i32);
    let mut a = (f32::MAX, 0u32);
    let mut b = f32::MAX;
    for dk in -1..=1 {
        for di in -1..=1 {
            let nr = ((i + di).rem_euclid(px) * 131 + (k + dk).rem_euclid(py) * 7919) as u32;
            let (p, q) = ((i + di) as f32 + 0.15 + 0.7 * wuerfel(nr, s) - x, (k + dk) as f32 + 0.15 + 0.7 * wuerfel(nr, s + 1) - y);
            // (square rather than round)
            let d = p.abs().max(q.abs()) + 0.35 * p.abs().min(q.abs());
            if d < a.0 {
                b = a.0;
                a = (d, nr);
            } else if d < b {
                b = d;
            }
        }
    }
    (b - a.0, a.1)
}

/// a bark that repeats round and up: its colour (sRGB), its normals (y up in the picture)
pub fn rinde(r: Rinde) -> (Vec<u8>, Vec<u8>) {
    const M: usize = RINDE_N;
    let mut hoehe = vec![0.0f32; M * M];
    let mut farbe = vec![255u8; M * M * 4];
    for y in 0..M {
        for x in 0..M {
            let (u, v) = ((x as f32 + 0.5) / M as f32, (y as f32 + 0.5) / M as f32);
            let fein = rausch(u, v, 64, 64, 3);
            let grob = rausch(u, v, 5, 4, 4);
            let (h, c) = match r {
                Rinde::Buche => {
                    // (fine lines across, clouds of grey, a little green on them)
                    let q = ((rausch(u, v, 5, 46, 5) - 0.74) * 6.0).clamp(0.0, 1.0);
                    let h = 0.55 + 0.10 * grob + 0.07 * fein - 0.07 * q;
                    let flechte = ((rausch(u, v, 7, 5, 6) - 0.50) * 2.2).clamp(0.0, 1.0);
                    let wolke = rausch(u, v, 11, 8, 16) - 0.5;
                    let g = 0.395 + 0.10 * grob + 0.10 * wolke + 0.07 * (fein - 0.5) - 0.045 * q;
                    (h, [g * (1.0 - 0.06 * flechte), g * (0.985 + 0.03 * flechte), g * (0.93 - 0.10 * flechte)])
                }
                Rinde::Eiche | Rinde::Esche => {
                    let (px, py, tief) = if r == Rinde::Eiche { (11, 4, 1.0f32) } else { (18, 7, 0.7) };
                    // (ridges that part and meet again)
                    let w = u + 0.055 * (rausch(u, v, 5, 6, 7) - 0.5) + 0.02 * (rausch(u, v, 12, 14, 8) - 0.5);
                    let a = rausch(w - w as i32 as f32 + if w < 0.0 { 1.0 } else { 0.0 }, v, px, py, 9);
                    let k = (1.0 - (a - 0.5).abs() * 4.2).clamp(0.0, 1.0);
                    let h = 1.0 - tief * k * k + 0.16 * fein;
                    let g = 0.27 + 0.25 * h + 0.06 * grob;
                    (h, if r == Rinde::Eiche { [g * 1.06, g * 0.98, g * 0.84] } else { [g * 1.05, g * 1.02, g * 0.92] })
                }
                Rinde::Fichte => {
                    // (scales: cells, each a little its own height and tone)
                    let mut best = (9.0f32, 9.0f32, 0u32);
                    let (n, m) = (19i32, 25i32);
                    let (cx, cy) = ((u * n as f32) as i32, (v * m as f32) as i32);
                    for j in -1..=1 {
                        for i in -1..=1 {
                            let (a, b) = ((cx + i).rem_euclid(n), (cy + j).rem_euclid(m));
                            let s = (a * 37 + b * 4099) as u32;
                            let (qx, qy) = ((cx + i) as f32 + wuerfel(s, 11), (cy + j) as f32 + wuerfel(s, 12));
                            let (dx, dy) = (u * n as f32 - qx, (v * m as f32 - qy) * 0.8);
                            let d = dx * dx + dy * dy;
                            if d < best.0 { best = (d, best.0, s) } else if d < best.1 { best.1 = d }
                        }
                    }
                    let rand = ((wurzel(best.1) - wurzel(best.0)) * 2.6).clamp(0.0, 1.0);
                    let ton = wuerfel(best.2, 13);
                    let h = 0.45 + 0.55 * rand * (0.5 + 0.5 * ton) + 0.30 * (fein - 0.5) + 0.2 * (rausch(u, v, 30, 12, 17) - 0.5);
                    let g = 0.30 + 0.13 * h + 0.10 * (ton - 0.5) + 0.06 * (fein - 0.5);
                    let rot = 0.55 + 0.45 * grob;
                    (h, [g * (1.10 + 0.10 * rot), g * (0.98 - 0.06 * rot), g * (0.86 - 0.12 * rot)])
                }
                Rinde::Kiefer => {
                    // (long plates, dark furrows between them, flakes of orange on them)
                    let zu = |w: f32| w - w as i32 as f32 + if w < 0.0 { 1.0 } else { 0.0 };
                    let (u1, v1) = (zu(u + 0.05 * (rausch(u, v, 9, 7, 21) - 0.5) + 0.016 * (fein - 0.5)), zu(v + 0.07 * (rausch(u, v, 8, 9, 27) - 0.5) + 0.016 * (rausch(u, v, 50, 50, 28) - 0.5)));
                    let (rand, nr) = platten(u1, v1, 8, 5, 22);
                    let (rand2, nr2) = platten(u1, v1, 17, 14, 29);
                    let k = (1.0 - rand * 4.5).clamp(0.0, 1.0);
                    let k2 = (1.0 - rand2 * 5.0).clamp(0.0, 1.0);
                    // (each plate is made of scales, one higher than the other)
                    let blatt = wuerfel(nr2, 30);
                    let h = 1.0 - 0.95 * k * k - 0.16 * k2 * k2 + 0.20 * blatt + 0.10 * fein;
                    let g = (0.27 + 0.20 * h) * (0.86 + 0.18 * wuerfel(nr, 31) + 0.12 * blatt);
                    let rot = (0.15 + 0.9 * (grob - 0.3) + 0.5 * (blatt - 0.5)).clamp(0.0, 1.0);
                    (h, [g * (1.06 + 0.24 * rot), g * (0.94 - 0.06 * rot), g * (0.82 - 0.20 * rot)])
                }
                Rinde::Birke => {
                    // (black diamonds low down and cracks across, grey bands)
                    let quer = ((rausch(u, v, 7, 38, 24) - 0.70) * 7.0).clamp(0.0, 1.0);
                    let raute = ((rausch(u, v, 6, 6, 25) - 0.70) * 8.0).clamp(0.0, 1.0);
                    let s = quer.max(raute);
                    let h = 0.7 + 0.08 * fein - 0.35 * s;
                    let g = 0.80 + 0.07 * (grob - 0.5) + 0.05 * (fein - 0.5) - 0.62 * s;
                    (h, [g, g * 0.985, g * 0.94])
                }
                Rinde::Tot => {
                    let a = rausch(u, v, 30, 3, 14);
                    let riss = if rausch(u, v, 17, 2, 15) > 0.80 { 0.5 } else { 0.0 };
                    let h = 0.8 * a - riss + 0.1 * fein;
                    let g = 0.34 + 0.15 * a - 0.22 * riss + 0.05 * grob;
                    (h, [g, g * 0.96, g * 0.87])
                }
            };
            hoehe[y * M + x] = h;
            for q in 0..3 {
                farbe[(y * M + x) * 4 + q] = (c[q].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            }
        }
    }
    let stark = match r { Rinde::Buche => 1.2, Rinde::Eiche => 3.6, Rinde::Fichte => 1.5, Rinde::Esche => 2.6, Rinde::Tot => 2.0, Rinde::Kiefer => 3.0, Rinde::Birke => 1.4 };
    let mut normal = vec![255u8; M * M * 4];
    for y in 0..M {
        for x in 0..M {
            let h = |a: usize, b: usize| hoehe[(b % M) * M + a % M];
            let (dx, dy) = ((h(x + M - 1, y) - h(x + 1, y)) * stark, (h(x, y + 1) - h(x, y + M - 1)) * stark);
            let l = wurzel(dx * dx + dy * dy + 1.0);
            for (q, v) in [dx / l, dy / l, 1.0 / l].into_iter().enumerate() {
                normal[(y * M + x) * 4 + q] = ((v * 0.5 + 0.5) * 255.0 + 0.5) as u8;
            }
        }
    }
    (farbe, normal)
}

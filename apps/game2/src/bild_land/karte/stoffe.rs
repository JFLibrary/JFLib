// bild_land/karte/stoffe -- what the ground is made of near by (render3d's GroundMaterial): turf, soil, furrows, gravel, leaves, needles, rock, asphalt,
// setts.  Each a square that repeats: colours about a mean (the map gives the place its colour), in the alpha how high each texel stands (where two
// grounds meet the higher one wins: grass creeps over gravel), and its relief as normals.  All painted here, stroke by stroke, stone by stone

use alloc::vec;
use alloc::vec::Vec;

use game2_core::munster::wurf;
use landstrich::math::{cos, sin};
use landstrich::noise::{floor_i, sqrt_fast};
use render3d::{GroundMaterial, Material, MaterialDesc, Renderer, Sampling, TextureData, TextureRef, GROUND_MATERIALS};
use rt::sync::SpinLock;

use super::malen::*;
use crate::bild_land::Fein;

const N: usize = 512;

struct Leinwand {
    /// sRGB, 0 .. 1; the height, 0 .. 1
    c: Vec<[f32; 3]>,
    h: Vec<f32>,
    samen: i64,
    zug: i64,
}

fn um(i: i32) -> usize {
    i.rem_euclid(N as i32) as usize
}

/// waves that come back after `p` squares (0 .. 1)
fn welle(x: usize, y: usize, p: [i64; 2], samen: u64) -> f32 {
    let (u, v) = (x as f32 / N as f32 * p[0] as f32, y as f32 / N as f32 * p[1] as f32);
    let (i, k) = (u as i64, v as i64);
    let w = |t: f32| t * t * (3.0 - 2.0 * t);
    let (a, b) = (w(u - i as f32), w(v - k as f32));
    let q = |di: i64, dk: i64| wurf((i + di) % p[0], (k + dk) % p[1], samen) as f32;
    let o = q(0, 0) + (q(1, 0) - q(0, 0)) * a;
    let t = q(0, 1) + (q(1, 1) - q(0, 1)) * a;
    o + (t - o) * b
}

fn misch(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    core::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

impl Leinwand {
    fn neu(samen: i64, f: impl Fn(usize, usize) -> ([f32; 3], f32)) -> Leinwand {
        let (c, h) = (0..N * N).map(|i| f(i % N, i / N)).unzip();
        Leinwand { c, h, samen, zug: 0 }
    }

    fn w(&mut self, a: f32, b: f32) -> f32 {
        self.zug += 1;
        a + (b - a) * wurf(self.zug, self.samen, 9101) as f32
    }

    /// a blade, a needle, a stalk: from its foot (texels) along `w` (rad), so long, so broad; it rises from `h0` to `h1`
    #[allow(clippy::too_many_arguments)]
    fn strich(&mut self, x: f32, y: f32, w: f32, lang: f32, breit: f32, c0: [f32; 3], c1: [f32; 3], h0: f32, h1: f32) {
        let (s, k) = (sin(w), cos(w));
        // (a little bent)
        let bogen = self.w(-0.35, 0.35);
        let n = (lang * 1.4) as i32 + 1;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let (l, q) = (t * lang, bogen * t * t * lang);
            let (px, py) = (x + k * l - s * q, y + s * l + k * q);
            let b = 0.5 * breit * (1.0 - 0.75 * t * t);
            let r = b as i32 + 1;
            for dy in -r..=r {
                for dx in -r..=r {
                    let (fx, fy) = ((px as i32 + dx) as f32 + 0.5 - px, (py as i32 + dy) as f32 + 0.5 - py);
                    let d = (-fx * s + fy * k).abs();
                    if d > b + 0.35 || (fx * k + fy * s).abs() > 0.9 {
                        continue;
                    }
                    let i = um(floor_i(py) + dy) * N + um(floor_i(px) + dx);
                    let h = h0 + (h1 - h0) * t - 0.10 * (d / b.max(0.5));
                    if h >= self.h[i] {
                        self.h[i] = h;
                        // (lit along its rib)
                        self.c[i] = misch(c0, c1, t).map(|v| v * (1.06 - 0.16 * d / b.max(0.5)));
                    }
                }
            }
        }
    }

    /// a stone, a leaf, a clod: an ellipse that bulges
    #[allow(clippy::too_many_arguments)]
    fn stein(&mut self, x: f32, y: f32, a: f32, b: f32, w: f32, c: [f32; 3], h0: f32, hoch: f32, spitz: bool) {
        let (s, k) = (sin(w), cos(w));
        let r = a.max(b) as i32 + 1;
        for dy in -r..=r {
            for dx in -r..=r {
                let (fx, fy) = (dx as f32, dy as f32);
                let (u, v) = ((fx * k + fy * s) / a, (-fx * s + fy * k) / b);
                let e = if spitz { u * u + v * v * (1.0 + 1.6 * u.abs()) } else { u * u + v * v };
                if e >= 1.0 {
                    continue;
                }
                let i = um(floor_i(y) + dy) * N + um(floor_i(x) + dx);
                let h = h0 + hoch * sqrt_fast(1.0 - e) + if spitz { 0.05 * v } else { 0.0 };
                if h >= self.h[i] {
                    self.h[i] = h;
                    let rippe = if spitz && v.abs() < 0.10 { 0.88 } else { 1.0 };
                    self.c[i] = c.map(|q| q * (1.05 - 0.22 * e) * rippe);
                }
            }
        }
    }

    /// rough all over: crumbs on every clod
    fn krume(&mut self, stark: f32, k: u64) {
        for i in 0..N * N {
            let (x, y) = (i % N, i / N);
            let q = 0.5 * welle(x, y, [128, 128], k) + 0.3 * welle(x, y, [61, 61], k + 1) + 0.2 * wurf(x as i64, y as i64, k + 2) as f32 - 0.5;
            self.h[i] += stark * q;
            self.c[i] = self.c[i].map(|c| c * (1.0 + 2.4 * stark * q));
        }
    }

    /// its texels, its normals (`tief`: how deep the relief is: texels for the whole height)
    fn fertig(self, tief: f32) -> (Vec<u8>, Vec<u8>) {
        // (heights about a half)
        let m = self.h.iter().sum::<f32>() / self.h.len() as f32;
        let e = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let mut p = vec![0u8; N * N * 4];
        let mut n = vec![255u8; N * N * 4];
        for y in 0..N {
            for x in 0..N {
                let i = y * N + x;
                for k in 0..3 {
                    p[4 * i + k] = e(self.c[i][k]);
                }
                p[4 * i + 3] = e(self.h[i] - m + 0.5);
                let at = |dx: i32, dy: i32| self.h[um(y as i32 + dy) * N + um(x as i32 + dx)];
                let (gx, gy) = (0.5 * tief * (at(1, 0) - at(-1, 0)), 0.5 * tief * (at(0, 1) - at(0, -1)));
                let l = 1.0 / sqrt_fast(1.0 + gx * gx + gy * gy);
                n[4 * i..4 * i + 3].copy_from_slice(&[e(0.5 - 0.5 * gx * l), e(0.5 + 0.5 * gy * l), e(0.5 + 0.5 * l)]);
            }
        }
        (p, n)
    }
}

/// a material's pictures, the metres they cover, how rough, how much of its own colour it keeps near by, its rows' way, its pattern's strength
struct Stoff {
    farbe: Vec<u8>,
    normal: Vec<u8>,
    weite: f32,
    rau: f32,
    eigen: f32,
    laengs: bool,
    stark: f32,
}

fn stoff(nr: u8) -> Option<Stoff> {
    let s = |(farbe, normal), weite, rau| Some(Stoff { farbe, normal, weite, rau, eigen: 0.0, laengs: false, stark: 1.0 });
    let n = N as f32;
    let tau = core::f32::consts::TAU;
    let k = nr as u64 * 40;
    let gras = |zahl: usize, lang: [f32; 2], breit: [f32; 2], gelb: f32| {
        let mut l = Leinwand::neu(nr as i64, |x, y| { let q = welle(x, y, [9, 9], k); ([0.20 + 0.06 * q, 0.19 + 0.06 * q, 0.11], 0.10 * q) });
        for i in 0..zahl {
            let (x, y) = (l.w(0.0, n), l.w(0.0, n));
            // (in tufts: each square of the raster leans its own way)
            let b = welle(x as usize % N, y as usize % N, [7, 7], k + 1);
            let w = b * 2.0 * tau + l.w(-1.3, 1.3);
            let (la, br) = (l.w(lang[0], lang[1]), l.w(breit[0], breit[1]));
            let f = l.w(0.0, 1.0);
            let h = 0.25 + 0.55 * i as f32 / zahl as f32;
            let g = l.w(0.82, 1.12);
            let c = if f < gelb { [0.60 * g, 0.55 * g, 0.31 * g] } else if f < 0.62 { [0.36 * g, 0.44 * g, 0.20 * g] } else { [0.43 * g, 0.50 * g, 0.24 * g] };
            l.strich(x, y, w, la, br, c.map(|v| 0.72 * v), c, h - 0.2, h + 0.18);
        }
        l
    };
    // ---- bare soil: fine crumbs, clods, a few stones
    let erde = |klumpen: usize, gross: f32| {
        let mut l = Leinwand::neu(nr as i64, |x, y| {
            let q = 0.5 * welle(x, y, [6, 6], k) + 0.3 * welle(x, y, [21, 21], k + 1) + 0.2 * welle(x, y, [80, 80], k + 2);
            let korn = wurf(x as i64, y as i64, k + 3) as f32 - 0.5;
            let g = 0.80 + 0.32 * q + 0.10 * korn;
            ([0.50 * g, 0.425 * g, 0.325 * g], 0.25 + 0.30 * q + 0.05 * korn)
        });
        for _ in 0..klumpen {
            let (x, y, r) = (l.w(0.0, n), l.w(0.0, n), l.w(1.5, gross));
            let (a, b, w, g) = (r * l.w(0.8, 1.3), r * l.w(0.6, 1.0), l.w(0.0, tau), l.w(0.86, 1.12));
            let i = um(y as i32) * N + um(x as i32);
            let h = l.h[i];
            l.stein(x, y, a, b, w, [0.50 * g, 0.42 * g, 0.32 * g], h, 0.035 * r.min(8.0), false);
        }
        for _ in 0..140 {
            let (x, y, r, g) = (l.w(0.0, n), l.w(0.0, n), l.w(1.5, 5.0), l.w(0.75, 1.15));
            let w = l.w(0.0, tau);
            l.stein(x, y, r * 1.2, r * 0.9, w, [0.60 * g, 0.57 * g, 0.52 * g], 0.50, 0.12, false);
        }
        l.krume(0.16, k + 20);
        l
    };
    match nr {
        S_WIESE => s(gras(9000, [22.0, 62.0], [2.2, 4.4], 0.22).fertig(16.0), 2.6, 0.95),
        S_RASEN => s(gras(15_000, [12.0, 26.0], [1.8, 3.0], 0.12).fertig(11.0), 1.7, 0.95),
        S_ERDE => s(erde(1500, 11.0).fertig(24.0), 2.6, 0.96),
        S_ACKER | S_FRUCHT => {
            // ---- furrows: a share each quarter of a metre (u across, v along)
            let mut l = erde(if nr == S_ACKER { 3400 } else { 1500 }, if nr == S_ACKER { 17.0 } else { 7.0 });
            let zahl = if nr == S_ACKER { 10.0 } else { 16.0 };
            for (i, h) in l.h.iter_mut().enumerate() {
                let (x, y) = (i % N, i / N);
                let u = x as f32 / n * zahl + 0.30 * (welle(x, y, [5, 9], k + 7) - 0.5);
                let f = 0.5 + 0.5 * cos((u - floor_i(u) as f32) * tau);
                let tief = if nr == S_ACKER { 0.42 } else { 0.22 };
                *h = 0.62 * *h + tief * f;
                let g = 0.86 + 0.24 * f;
                l.c[i] = l.c[i].map(|c| c * g);
            }
            let mut s = s(l.fertig(if nr == S_ACKER { 34.0 } else { 22.0 }), if nr == S_ACKER { 2.9 } else { 2.6 }, 0.96)?;
            (s.laengs, s.eigen) = (true, if nr == S_FRUCHT { 0.92 } else { 0.0 });
            Some(s)
        }
        S_STOPPEL => {
            let mut l = erde(700, 7.0);
            // (chopped straw all about, then the stalks in their rows)
            for _ in 0..2600 {
                let (x, y, w, g) = (l.w(0.0, n), l.w(0.0, n), l.w(0.0, tau), l.w(0.80, 1.10));
                let lang = l.w(10.0, 34.0);
                l.strich(x, y, w, lang, 2.6, [0.70 * g, 0.62 * g, 0.42 * g], [0.76 * g, 0.68 * g, 0.47 * g], 0.52, 0.56);
            }
            for r in 0..16 {
                for _ in 0..90 {
                    let x = (r as f32 + 0.5) * n / 16.0 + l.w(-3.5, 3.5);
                    let (y, g, w) = (l.w(0.0, n), l.w(0.86, 1.14), l.w(0.0, tau));
                    l.strich(x, y, w, 7.0, 4.2, [0.62 * g, 0.54 * g, 0.34 * g], [0.86 * g, 0.78 * g, 0.55 * g], 0.62, 0.98);
                }
            }
            let mut s = s(l.fertig(16.0), 2.4, 0.95)?;
            s.laengs = true;
            Some(s)
        }
        S_SAND => {
            let mut l = Leinwand::neu(nr as i64, |x, y| {
                let q = welle(x, y, [4, 4], k);
                let u = y as f32 / n * 26.0 + 2.6 * welle(x, y, [5, 6], k + 1);
                let rippe = 0.5 + 0.5 * sin(u * tau);
                let korn = wurf(x as i64, y as i64, k + 2) as f32 - 0.5;
                let g = 0.93 + 0.08 * q + 0.07 * rippe + 0.10 * korn;
                ([0.72 * g, 0.64 * g, 0.49 * g], 0.30 + 0.14 * rippe * (0.3 + q) + 0.22 * q + 0.05 * korn)
            });
            for _ in 0..90 {
                let (x, y, r, g, w) = (l.w(0.0, n), l.w(0.0, n), l.w(1.5, 4.5), l.w(0.7, 1.1), l.w(0.0, tau));
                l.stein(x, y, r * 1.2, r, w, [0.62 * g, 0.58 * g, 0.52 * g], 0.45, 0.12, false);
            }
            s(l.fertig(16.0), 2.2, 0.95)
        }
        S_KIES => {
            let mut l = Leinwand::neu(nr as i64, |x, y| { let g = 0.8 + 0.3 * welle(x, y, [40, 40], k); ([0.40 * g, 0.36 * g, 0.30 * g], 0.08 * g) });
            for i in 0..3600 {
                // (the large ones last: they lie on the small ones)
                let t = i as f32 / 3600.0;
                let r = 3.0 + 10.0 * t * t * t + l.w(0.0, 2.5);
                let (x, y, w, g, f) = (l.w(0.0, n), l.w(0.0, n), l.w(0.0, tau), l.w(0.74, 1.16), l.w(0.0, 1.0));
                let c = if f < 0.5 { [0.58, 0.56, 0.52] } else if f < 0.8 { [0.62, 0.54, 0.44] } else { [0.46, 0.45, 0.45] };
                l.stein(x, y, r * 1.25, r * 0.85, w, c.map(|c| c * g), 0.12 + 0.32 * t, 0.034 * r, false);
            }
            s(l.fertig(26.0), 1.7, 0.90)
        }
        S_LAUB => {
            let mut l = erde(300, 6.0);
            for i in 0..2300 {
                let (x, y, w, g, f) = (l.w(0.0, n), l.w(0.0, n), l.w(0.0, tau), l.w(0.72, 1.14), l.w(0.0, 1.0));
                let c = if f < 0.45 { [0.52, 0.36, 0.22] } else if f < 0.75 { [0.62, 0.45, 0.27] } else if f < 0.92 { [0.42, 0.29, 0.19] } else { [0.66, 0.53, 0.32] };
                let r = l.w(9.0, 15.0);
                l.stein(x, y, r, 0.56 * r, w, c.map(|c| c * g), 0.35 + 0.45 * i as f32 / 2300.0, 0.10, true);
            }
            s(l.fertig(15.0), 1.9, 0.92)
        }
        S_NADELN => {
            let mut l = erde(260, 6.0);
            for i in 0..9000 {
                let (x, y, w, g, f) = (l.w(0.0, n), l.w(0.0, n), l.w(0.0, tau), l.w(0.72, 1.18), l.w(0.0, 1.0));
                let c = if f < 0.7 { [0.47, 0.34, 0.23] } else { [0.56, 0.43, 0.29] };
                let h = 0.40 + 0.30 * i as f32 / 9000.0;
                let lang = l.w(9.0, 19.0);
                l.strich(x, y, w, lang, 1.7, c.map(|c| c * g), c.map(|c| c * g), h, h + 0.05);
            }
            for _ in 0..34 {
                let (x, y, w, lang) = (l.w(0.0, n), l.w(0.0, n), l.w(0.0, tau), l.w(40.0, 130.0));
                l.strich(x, y, w, lang, 5.0, [0.36, 0.28, 0.21], [0.40, 0.32, 0.24], 0.80, 0.86);
            }
            s(l.fertig(12.0), 1.5, 0.94)
        }
        S_FELS => {
            // ---- broken faces: each piece leans its own way, dark joints between them
            const Z: usize = 60;
            let saat: Vec<[f32; 5]> = (0..Z).map(|i| { let w = |q: i64| wurf(i as i64, q, k) as f32; [w(1) * n, w(2) * n, w(3) - 0.5, w(4) - 0.5, w(5)] }).collect();
            let mut l = Leinwand::neu(nr as i64, |x, y| {
                let (u, v) = (x as f32 + 26.0 * (welle(x, y, [9, 9], k + 6) - 0.5), y as f32 + 26.0 * (welle(x, y, [9, 9], k + 7) - 0.5));
                let (mut d1, mut d2, mut wer) = (f32::MAX, f32::MAX, (0usize, 0.0f32, 0.0f32));
                for (i, s) in saat.iter().enumerate() {
                    let ab = |a: f32, b: f32| { let d = a - b; d - n * floor_i(d / n + 0.5) as f32 };
                    let (dx, dy) = (ab(u, s[0]), ab(v, s[1]));
                    // (flat pieces: longer than high, as layers break)
                    let d = dx * dx * 0.55 + dy * dy * 1.5;
                    if d < d1 {
                        (d2, d1, wer) = (d1, d, (i, dx, dy));
                    } else if d < d2 {
                        d2 = d;
                    }
                }
                let s = saat[wer.0];
                let fuge = ((sqrt_fast(d2) - sqrt_fast(d1)) / 9.0).min(1.0);
                let h = 0.35 + 0.30 * s[4] + (wer.1 * s[2] + wer.2 * s[3]) * 0.0065;
                let g = (0.84 + 0.26 * s[4]) * (0.62 + 0.38 * fuge);
                ([0.53 * g, 0.51 * g, 0.475 * g], (h * (0.45 + 0.55 * fuge)).clamp(0.0, 1.0))
            });
            l.krume(0.12, k + 20);
            s(l.fertig(42.0), 3.6, 0.88)
        }
        S_ASPHALT => {
            let mut l = Leinwand::neu(nr as i64, |x, y| { let q = 0.6 * welle(x, y, [5, 5], k) + 0.4 * welle(x, y, [18, 18], k + 1); let g = 0.88 + 0.16 * q; ([0.335 * g, 0.335 * g, 0.34 * g], 0.40 + 0.10 * q) });
            for _ in 0..12_000 {
                let (x, y, r, g, w) = (l.w(0.0, n), l.w(0.0, n), l.w(1.0, 3.0), l.w(0.80, 1.28), l.w(0.0, tau));
                l.stein(x, y, r * 1.2, r, w, [0.39 * g, 0.385 * g, 0.375 * g], 0.46, 0.05, false);
            }
            s(l.fertig(7.0), 2.0, 0.88)
        }
        S_PFLASTER => {
            // ---- setts of a hand's breadth in rows (v along the way)
            let mut l = Leinwand::neu(nr as i64, |x, y| { let g = 0.8 + 0.4 * welle(x, y, [60, 60], k); ([0.36 * g, 0.33 * g, 0.28 * g], 0.08 * g) });
            const Z: usize = 14;
            let je = n / Z as f32;
            for r in 0..Z {
                for q in 0..Z {
                    let (x, y) = ((q as f32 + 0.5 + 0.5 * (r & 1) as f32) * je + l.w(-1.2, 1.2), (r as f32 + 0.5) * je + l.w(-1.2, 1.2));
                    let (g, f) = (l.w(0.84, 1.14), l.w(0.0, 1.0));
                    let c = if f < 0.7 { [0.54, 0.52, 0.49] } else if f < 0.9 { [0.58, 0.52, 0.46] } else { [0.45, 0.45, 0.47] };
                    let (a, b) = (0.455 * je, 0.445 * je);
                    let neigt = [l.w(-0.05, 0.05), l.w(-0.05, 0.05)];
                    for dy in -(je as i32) / 2..=je as i32 / 2 {
                        for dx in -(je as i32) / 2..=je as i32 / 2 {
                            // (a square with round corners, its top worn)
                            let (u, v) = (dx as f32 / a, dy as f32 / b);
                            let e = u * u * u * u + v * v * v * v;
                            if e < 1.0 {
                                let i = um(floor_i(y) + dy) * N + um(floor_i(x) + dx);
                                l.h[i] = 0.50 + 0.22 * (1.0 - e) + neigt[0] * u + neigt[1] * v;
                                let korn = wurf(i as i64, 3, k + 5) as f32 - 0.5;
                                l.c[i] = c.map(|c| c * g * (0.98 + 0.12 * korn - 0.10 * e));
                            }
                        }
                    }
                }
            }
            let mut s = s(l.fertig(15.0), 1.7, 0.84)?;
            s.laengs = true;
            Some(s)
        }
        S_BETON => {
            let mut l = Leinwand::neu(nr as i64, |x, y| {
                let q = 0.6 * welle(x, y, [4, 4], k) + 0.25 * welle(x, y, [15, 15], k + 1) + 0.15 * welle(x, y, [70, 70], k + 2);
                let korn = wurf(x as i64, y as i64, k + 3) as f32 - 0.5;
                let g = 0.90 + 0.16 * q + 0.05 * korn;
                ([0.58 * g, 0.575 * g, 0.555 * g], 0.46 + 0.08 * q + 0.03 * korn)
            });
            for _ in 0..260 {
                let (x, y, r) = (l.w(0.0, n), l.w(0.0, n), l.w(0.8, 2.4));
                let i = um(y as i32) * N + um(x as i32);
                l.h[i] -= 0.1 * r;
                l.c[i] = l.c[i].map(|c| c * 0.7);
            }
            s(l.fertig(6.0), 3.0, 0.88)
        }
        S_MOOR => {
            let mut l = Leinwand::neu(nr as i64, |x, y| { let q = welle(x, y, [12, 12], k); ([0.22 + 0.06 * q, 0.19 + 0.05 * q, 0.13], 0.14 * q) });
            // (moss in cushions, a blade here and there)
            for i in 0..1500 {
                let t = i as f32 / 1500.0;
                let (x, y, r, g, w) = (l.w(0.0, n), l.w(0.0, n), l.w(4.0, 15.0), l.w(0.80, 1.16), l.w(0.0, tau));
                l.stein(x, y, r, 0.85 * r, w, [0.30 * g, 0.345 * g, 0.165 * g], 0.20 + 0.25 * t, 0.026 * r, false);
            }
            for _ in 0..2600 {
                let (x, y, w, g, lang) = (l.w(0.0, n), l.w(0.0, n), l.w(0.0, tau), l.w(0.8, 1.15), l.w(5.0, 12.0));
                l.strich(x, y, w, lang, 1.8, [0.29 * g, 0.34 * g, 0.16 * g], [0.38 * g, 0.42 * g, 0.21 * g], 0.45, 0.62);
            }
            s(l.fertig(20.0), 2.0, 0.90)
        }
        _ => None,
    }
}

/// all of them on the GPU, in the order of their numbers
pub fn laden(r: &mut Renderer) -> gpu::Result<[Option<GroundMaterial>; GROUND_MATERIALS]> {
    let fertig = SpinLock::new(Vec::new());
    let _ = plat::parallel_for(GROUND_MATERIALS, &|n, _| {
        if let Some(s) = stoff(n as u8) {
            fertig.lock().push((n, s));
        }
    });
    let mut fertig = core::mem::take(&mut *fertig.lock());
    fertig.sort_unstable_by_key(|f| f.0);
    let mut out = [None; GROUND_MATERIALS];
    for (n, s) in fertig {
        let mut bild = |rgba: &[u8], srgb: bool| -> gpu::Result<TextureRef> { Ok(TextureRef { texture: r.add_texture(&TextureData { width: N as u32, height: N as u32, rgba, srgb, nearest: false })?, sampling: Sampling::LINEAR }) };
        let mut m = Material::textured(bild(&s.farbe, true)?);
        (m.normal_texture, m.roughness) = (Some(bild(&s.normal, false)?), s.rau);
        let mut g = GroundMaterial::new(r.add_material_desc(&MaterialDesc::new(m))?, s.weite);
        (g.own, g.along, g.strength) = (s.eigen, s.laengs, s.stark);
        out[n] = Some(g);
    }
    Ok(out)
}

/// (probe.rs) a material's colours, its normals, its side in texels
pub fn bild(nr: u8) -> Option<(Vec<u8>, Vec<u8>, usize)> {
    stoff(nr).map(|s| (s.farbe, s.normal, N))
}

/// the same as a finer pattern on a mesh whose texture covers `meter`: what lies beside such ground looks like it near by too
pub fn als_fein(nr: u8, meter: f32) -> Option<Fein> {
    let s = stoff(nr)?;
    let hell: Vec<f32> = (0..256).map(|c| { let c = c as f32 / 255.0; if c <= 0.04045 { c / 12.92 } else { landstrich::math::powf((c + 0.055) / 1.055, 2.4) } }).collect();
    let mut farbe = s.farbe;
    for k in 0..3 {
        let mitte = farbe.iter().skip(k).step_by(4).map(|c| hell[*c as usize]).sum::<f32>() / (N * N) as f32;
        for c in farbe.iter_mut().skip(k).step_by(4) {
            // (a half changes nothing)
            *c = (hell[*c as usize] / mitte.max(0.002) * 127.5 + 0.5).min(255.0) as u8;
        }
    }
    Some(Fein { n: N, farbe, normal: s.normal, mal: meter / s.weite, stark: 1.0, bis: [70.0, 190.0] })
}

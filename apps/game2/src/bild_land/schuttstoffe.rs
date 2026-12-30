// bild_land/schuttstoffe -- what rubble and craters are made of near by: four metres of ground on which the things themselves lie, thrown one over the other
// (bricks, halves of them, plaster, slabs, boards, clods, stones), each with its height; from the heights the relief and the dark between them
//
//   ZIEGEL, PUTZ, GRAU, HOLZ, BRAND   rubble by what it is of; PUTZ: brick rubble under its dust
//   ERDE, KIES                        a crater's floor, the bed under a street
//   KANTE                             a pavement's broken edge: four bands, each 0.32 m from its top down (Band)
//   schleier                          dust and thrown earth on what is paved, thin to thick: one sees the street through it

use alloc::vec;
use alloc::vec::Vec;

use game2_core::munster::wurf;
use game2_core::zerstoerung::auflage::Schuttart;
use physics::math::{clamp, sincos, sqrt};

use rt::sync::SpinLock;

use super::{Stoff, Stoffbild};

const M: u8 = 9;
pub const ZIEGEL: Stoff = Stoff(M, 0);
pub const PUTZ: Stoff = Stoff(M, 1);
pub const GRAU: Stoff = Stoff(M, 2);
pub const HOLZ: Stoff = Stoff(M, 3);
pub const BRAND: Stoff = Stoff(M, 4);
pub const ERDE: Stoff = Stoff(M, 5);
pub const KIES: Stoff = Stoff(M, 6);
pub const KANTE: Stoff = Stoff(M, 7);

/// how thick dust lies: so many steps
pub const SCHLEIER: usize = 4;

/// from which share of the ground on each covers it
pub const STUFEN: [f32; SCHLEIER] = [0.06, 0.20, 0.40, 0.64];

/// dust (`erde`: earth a crater threw out), so thick
pub fn schleier(erde: bool, stufe: usize) -> Stoff {
    Stoff(M, 8 + stufe as u8 + if erde { SCHLEIER as u8 } else { 0 })
}

/// a picture's metres
pub const WEIT: f64 = 4.0;

/// from where a piece of the surface that faces that way (any length) has its picture: 0 from above, steep ones from the side they face
pub fn seite(n: physics::Vec3) -> usize {
    if n.y * n.y > 0.36 * n.dot(n) { 0 } else if n.x.abs() > n.z.abs() { 1 } else { 2 }
}

/// the picture's place there
pub fn lage(p: [f32; 3], seite: usize) -> [f32; 2] {
    let (a, b) = [(p[0], p[2]), (p[2], p[1]), (p[0], p[1])][seite];
    [a / WEIT as f32 + 8.0, b / WEIT as f32 + 8.0]
}
/// a band of KANTE is so high (m), the picture so long
pub const BANDHOCH: f64 = 0.32;
pub const KANTENWEIT: f64 = 2.56;

/// what a pavement is made of from its top down
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Band {
    Asphalt,
    /// setts, slabs in sand
    Steine,
    Beton,
    /// a kerb's stone, a pavement's slabs on concrete
    Platten,
}

/// the ground of a heap, `hell`: a throw of the place
pub fn stoff(a: Schuttart, brand: bool, hell: f32) -> Stoff {
    match a {
        _ if brand && hell < 0.62 => BRAND,
        Schuttart::Ziegel => if hell < 0.50 { ZIEGEL } else { PUTZ },
        Schuttart::Stein | Schuttart::Beton | Schuttart::Blech => GRAU,
        Schuttart::Holz => HOLZ,
        Schuttart::Erde => ERDE,
    }
}

const N: usize = 1024;

/// a sheet on which things are thrown: it comes back at its edges
struct Haufen {
    n: usize,
    /// texels for a metre
    m: f64,
    farbe: Vec<[f32; 3]>,
    hoch: Vec<f32>,
}

/// noise that comes back after `p` squares, -0.5 .. 0.5
fn kachel(u: f64, v: f64, p: i64, samen: u64) -> f64 {
    let (x, y) = (u * p as f64, v * p as f64);
    let (i, k) = (x as i64, y as i64);
    let w = |t: f64| t * t * (3.0 - 2.0 * t);
    let (a, b) = (w(x - i as f64), w(y - k as f64));
    let q = |di: i64, dk: i64| wurf((i + di) % p, (k + dk) % p, samen) - 0.5;
    let o = q(0, 0) + (q(1, 0) - q(0, 0)) * a;
    let t = q(0, 1) + (q(1, 1) - q(0, 1)) * a;
    o + (t - o) * b
}

impl Haufen {
    /// a ground of dust and grains (sRGB)
    fn neu(weit: f64, grund: [f64; 3], fleck: f64, samen: u64) -> Haufen {
        let zeilen = rt::sync::SpinLock::new(Vec::new());
        let _ = plat::parallel_for(N, &|y, _| {
            let z: Vec<([f32; 3], f32)> = (0..N).map(|x| {
                let (u, v) = ((x as f64 + 0.5) / N as f64, (y as f64 + 0.5) / N as f64);
                let gross = 0.6 * kachel(u, v, 5, samen) + 0.4 * kachel(u, v, 13, samen + 1);
                let korn = 0.5 * kachel(u, v, 90, samen + 2) + 0.35 * kachel(u, v, 210, samen + 3) + 0.3 * (wurf(x as i64, y as i64, samen + 4) - 0.5);
                let k = 1.0 + fleck * gross + 0.30 * korn;
                (grund.map(|c| (c * k) as f32), (0.035 * gross + 0.010 * korn) as f32)
            }).collect();
            zeilen.lock().push((y, z));
        });
        let mut zeilen = core::mem::take(&mut *zeilen.lock());
        zeilen.sort_unstable_by_key(|z| z.0);
        let (mut farbe, mut hoch) = (Vec::with_capacity(N * N), Vec::with_capacity(N * N));
        for (c, h) in zeilen.into_iter().flat_map(|z| z.1) {
            farbe.push(c);
            hoch.push(h);
        }
        Haufen { n: N, m: N as f64 / weit, farbe, hoch }
    }

    /// a thing: its middle (m), its way, half its sides, how high it stands, how it leans, how round its corners are (0: a box, 1: a pebble), its colour;
    /// it covers what lies lower
    #[allow(clippy::too_many_arguments)]
    fn ding(&mut self, o: [f64; 2], w: f64, halb: [f64; 2], h: f64, kipp: [f64; 2], rund: f64, farbe: [f64; 3], samen: u64) {
        let (s, c) = sincos(w);
        let r = sqrt(halb[0] * halb[0] + halb[1] * halb[1]) + 0.01;
        let (x0, x1) = (((o[0] - r) * self.m) as i64 - 1, ((o[0] + r) * self.m) as i64 + 1);
        let (y0, y1) = (((o[1] - r) * self.m) as i64 - 1, ((o[1] + r) * self.m) as i64 + 1);
        let n = self.n as i64;
        // (its corners broke off: eight ways out from the middle, each a little shorter)
        let ecke: [f64; 8] = core::array::from_fn(|i| 0.80 + 0.32 * wurf(i as i64, samen as i64, 77));
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (dx, dy) = ((x as f64 + 0.5) / self.m - o[0], (y as f64 + 0.5) / self.m - o[1]);
                let (u, v) = ((dx * c + dy * s) / halb[0], (dy * c - dx * s) / halb[1]);
                let t = (physics::math::atan2(v, u) / core::f64::consts::TAU + 1.0) * 8.0;
                let (i, q) = (t as usize, t - t as usize as f64);
                let e = ecke[i % 8] * (1.0 - q) + ecke[(i + 1) % 8] * q;
                let kasten = u.abs().max(v.abs());
                let kreis = sqrt(u * u + v * v);
                let d = kasten * (1.0 - rund) + kreis * rund;
                let d = d / (1.0 + (e - 1.0) * (0.35 + 0.65 * rund));
                if d >= 1.0 {
                    continue;
                }
                let i = (y.rem_euclid(n) * n + x.rem_euclid(n)) as usize;
                let kuppe = if rund > 0.6 { sqrt(1.0 - d * d) } else { clamp((1.0 - d) * 9.0, 0.0, 1.0) };
                let hoch = (h * (0.35 + 0.65 * kuppe) + kipp[0] * u + kipp[1] * v) as f32;
                if hoch > self.hoch[i] {
                    let k = (1.0 + 0.16 * (wurf(x.rem_euclid(n) / 2, y.rem_euclid(n) / 2, 78) - 0.5) + 0.10 * (wurf(x.rem_euclid(n), y.rem_euclid(n), 79) - 0.5)) as f32;
                    self.farbe[i] = farbe.map(|c| c as f32 * k);
                    self.hoch[i] = hoch;
                }
            }
        }
    }

    /// dust that fell over it: it lies in what is low and on what is flat
    fn staub(&mut self, farbe: [f64; 3], wieviel: f64, samen: u64) {
        let n = self.n;
        for y in 0..n {
            for x in 0..n {
                let (u, v) = ((x as f64 + 0.5) / n as f64, (y as f64 + 0.5) / n as f64);
                let i = y * n + x;
                let k = clamp(wieviel * (0.75 + 1.1 * kachel(u, v, 6, samen) + 0.7 * kachel(u, v, 37, samen + 1)) - 2.2 * self.hoch[i] as f64, 0.0, 0.92) as f32;
                for c in 0..3 {
                    self.farbe[i][c] += (farbe[c] as f32 * (1.0 + 0.12 * (wurf(x as i64, y as i64, samen + 2) as f32 - 0.5)) - self.farbe[i][c]) * k;
                }
            }
        }
    }

    /// `mittel`: the colour it has as a whole (sRGB), `tief`: how strongly the relief shows
    fn fertig(mut self, mittel: [f64; 3], tief: f64, rau: f32) -> Stoffbild {
        let n = self.n;
        // ---- it is dark between things: against the mean height about a place
        let mut weich = self.hoch.clone();
        for r in [6usize, 11] {
            for quer in [false, true] {
                let alt = weich.clone();
                let p = |i: usize, k: usize| if quer { (k % n) * n + i % n } else { (i % n) * n + k % n };
                for i in 0..n {
                    let mut s: f32 = (0..2 * r + 1).map(|k| alt[p(i, k + n - r)]).sum();
                    for k in 0..n {
                        weich[p(i, k)] = s / (2 * r + 1) as f32;
                        s += alt[p(i, k + r + 1)] - alt[p(i, k + n - r)];
                    }
                }
            }
        }
        for i in 0..n * n {
            let d = ((self.hoch[i] - weich[i]) * 20.0).clamp(-0.46, 0.20);
            for c in &mut self.farbe[i] {
                *c *= 1.0 + d;
            }
        }
        // ---- as a whole the colour the land's map has
        let summe = self.farbe.iter().fold([0.0f64; 3], |s, f| [s[0] + f[0] as f64, s[1] + f[1] as f64, s[2] + f[2] as f64]).map(|s| s / (n * n) as f64);
        let k: [f64; 3] = core::array::from_fn(|c| mittel[c] / summe[c].max(1e-3));
        let mut rgba = vec![255u8; n * n * 4];
        let mut normal = vec![255u8; n * n * 4];
        for y in 0..n {
            for x in 0..n {
                let i = y * n + x;
                for c in 0..3 {
                    rgba[i * 4 + c] = (clamp(self.farbe[i][c] as f64 * k[c], 0.0, 1.0) * 255.0 + 0.5) as u8;
                }
                let h = |dx: usize, dy: usize| self.hoch[(y + dy) % n * n + (x + dx) % n] as f64;
                let (nx, ny) = ((h(n - 1, 0) - h(1, 0)) * 0.5 * self.m * tief, (h(0, 1) - h(0, n - 1)) * 0.5 * self.m * tief);
                let (nx, ny) = (clamp(nx, -2.2, 2.2), clamp(ny, -2.2, 2.2));
                let l = sqrt(nx * nx + ny * ny + 1.0);
                for (c, v) in [nx / l, ny / l, 1.0 / l].into_iter().enumerate() {
                    normal[i * 4 + c] = ((v * 0.5 + 0.5) * 255.0 + 0.5) as u8;
                }
            }
        }
        // (the relief at half the size: nobody tells them apart, a quarter of the memory)
        let halb = n / 2;
        let mut klein = vec![255u8; halb * halb * 4];
        for (i, q) in klein.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % halb * 2, i / halb * 2);
            let v: [f64; 3] = core::array::from_fn(|c| [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|d| normal[((y + d.1) * n + x + d.0) * 4 + c] as f64 / 127.5 - 1.0).sum());
            let l = sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).max(1e-6);
            for (q, v) in q.iter_mut().zip(v) {
                *q = ((v / l * 0.5 + 0.5) * 255.0 + 0.5) as u8;
            }
        }
        let mut s = Stoffbild::bild(n, rgba);
        (s.relief, s.rau) = (Some((halb, klein)), rau);
        s
    }
}

const ROT: [[f64; 3]; 5] = [[0.52, 0.30, 0.235], [0.56, 0.345, 0.27], [0.47, 0.285, 0.235], [0.60, 0.40, 0.31], [0.43, 0.255, 0.215]];
const HELL: [[f64; 3]; 4] = [[0.70, 0.665, 0.60], [0.62, 0.585, 0.52], [0.74, 0.70, 0.62], [0.58, 0.56, 0.52]];
const BLASS: [[f64; 3]; 4] = [[0.56, 0.555, 0.535], [0.49, 0.485, 0.47], [0.62, 0.61, 0.58], [0.44, 0.435, 0.42]];

/// `je`: how many of each: large lumps, bricks, plaster's flakes, boards, small stuff
fn schutt(je: [usize; 5], rot: f64, grund: [f64; 3], staub: ([f64; 3], f64), mittel: [f64; 3], samen: u64) -> Stoffbild {
    let mut h = Haufen::neu(WEIT, grund, 0.30, samen);
    let w = |i: usize, k: u64| wurf(i as i64, (samen * 31 + k) as i64, 91);
    let farbe = |t: f64, s: f64| if s < rot { ROT[(t * 5.0) as usize % 5] } else if s < rot + 0.5 * (1.0 - rot) { HELL[(t * 4.0) as usize % 4] } else { BLASS[(t * 4.0) as usize % 4] };
    let ort = |i: usize, k: u64| [w(i, k) * WEIT, w(i, k + 1) * WEIT];
    // (the small first: what is large lies on it)
    for i in 0..je[4] {
        let r = 0.007 + 0.022 * w(i, 2) * w(i, 3);
        h.ding(ort(i, 0), 6.3 * w(i, 4), [r, r * (0.6 + 0.4 * w(i, 5))], 0.012 + 0.9 * r, [0.3 * r, 0.2 * r], 0.30, farbe(w(i, 6), w(i, 7)), samen * 7 + i as u64);
    }
    for i in 0..je[2] {
        let r = 0.022 + 0.062 * w(i, 12) * w(i, 18);
        h.ding(ort(i, 10), 6.3 * w(i, 14), [r, r * (0.45 + 0.5 * w(i, 15))], 0.022 + 0.02 * w(i, 13), [0.02 * (w(i, 16) - 0.5), 0.015], 0.16, HELL[(w(i, 17) * 4.0) as usize % 4], samen * 11 + i as u64);
    }
    for i in 0..je[1] {
        // (whole ones, halves, quarters)
        let l = [0.12, 0.12, 0.075, 0.055][(w(i, 22) * 4.0) as usize % 4];
        let flach = w(i, 23) < 0.6;
        let k = 0.055 * (w(i, 27) - 0.4);
        h.ding(ort(i, 20), 6.3 * w(i, 24), [l, if flach { 0.057 } else { 0.036 }], 0.040 + 0.035 * w(i, 28), [k, 0.02 * (w(i, 29) - 0.5)], 0.0, farbe(w(i, 25), w(i, 26) * 0.75), samen * 13 + i as u64);
    }
    for i in 0..je[3] {
        let (l, b) = (0.18 + 0.42 * w(i, 32), 0.015 + 0.04 * w(i, 33));
        let c = [[0.34, 0.26, 0.19], [0.46, 0.38, 0.29], [0.25, 0.19, 0.145]][(w(i, 35) * 3.0) as usize % 3];
        h.ding(ort(i, 30), 6.3 * w(i, 34), [l, b], 0.055 + 0.04 * w(i, 36), [0.05 * (w(i, 37) - 0.5), 0.0], 0.0, c, samen * 17 + i as u64);
    }
    for i in 0..je[0] {
        let r = 0.08 + 0.10 * w(i, 42);
        h.ding(ort(i, 40), 6.3 * w(i, 44), [r, r * (0.55 + 0.4 * w(i, 45))], 0.060 + 0.05 * w(i, 43), [0.06 * (w(i, 46) - 0.5), 0.05 * (w(i, 47) - 0.5)], 0.12, farbe(w(i, 48), w(i, 49)), samen * 19 + i as u64);
    }
    h.staub(staub.0, staub.1, samen + 60);
    h.fertig(mittel, 1.0, 0.96)
}

fn erde() -> Stoffbild {
    let grund = [0.40, 0.350, 0.285];
    let mut h = Haufen::neu(WEIT, grund, 0.50, 700);
    let w = |i: usize, k: u64| wurf(i as i64, (7000 + k) as i64, 92);
    for i in 0..5200usize {
        let r = 0.006 + 0.048 * w(i, 2) * w(i, 3) * w(i, 3);
        let c = 0.90 + 0.22 * w(i, 6);
        h.ding([w(i, 0) * WEIT, w(i, 1) * WEIT], 6.3 * w(i, 4), [r, r * (0.65 + 0.35 * w(i, 5))], 0.005 + 0.70 * r, [0.2 * r, 0.1 * r], 0.62, if w(i, 7) < 0.90 { [0.42 * c, 0.365 * c, 0.295 * c] } else { [0.50 * c, 0.475 * c, 0.43 * c] }, 700 + i as u64);
    }
    h.fertig(super::karte::truemmer::KRATERGRUND, 1.0, 0.97)
}

fn kies() -> Stoffbild {
    let mut h = Haufen::neu(WEIT, [0.43, 0.39, 0.33], 0.25, 720);
    let w = |i: usize, k: u64| wurf(i as i64, (7200 + k) as i64, 93);
    for i in 0..7000usize {
        let r = 0.010 + 0.026 * w(i, 2);
        let c = 0.72 + 0.55 * w(i, 6);
        h.ding([w(i, 0) * WEIT, w(i, 1) * WEIT], 6.3 * w(i, 4), [r, r * (0.6 + 0.4 * w(i, 5))], 0.006 + 0.85 * r, [0.2 * r, 0.1 * r], 0.6, [0.54 * c, 0.52 * c, 0.485 * c], 720 + i as u64);
    }
    h.fertig([0.455, 0.425, 0.375], 1.0, 0.96)
}

/// the broken edge: u 2.56 m along it, four bands down the picture
fn kante() -> Stoffbild {
    let n = N;
    let mut rgba = vec![255u8; n * n * 4];
    let mut hoch = vec![0.0f64; n * n];
    // (stones cut through: how far from a stone's rim, whose)
    let stein = |u: f64, y: f64, je: f64, s: u64| -> (f64, f64) {
        let (a, b) = (u * KANTENWEIT / je, y / je);
        let p = (KANTENWEIT / je) as i64;
        let (i, k) = (a as i64, b as i64);
        let (mut d1, mut d2, mut wer) = (9.0f64, 9.0f64, 0.0);
        for dk in -1..=1 {
            for di in -1..=1 {
                let (x, z) = ((i + di).rem_euclid(p), k + dk);
                let (cx, cy) = ((i + di) as f64 + 0.15 + 0.7 * wurf(x, z, s), (k + dk) as f64 + 0.15 + 0.7 * wurf(x, z, s + 1));
                let d = sqrt((a - cx) * (a - cx) + (b - cy) * (b - cy));
                if d < d1 { (d2, d1, wer) = (d1, d, wurf(x, z, s + 2)); } else if d < d2 { d2 = d; }
            }
        }
        (d2 - d1, wer)
    };
    for py in 0..n {
        for px in 0..n {
            let (u, v) = ((px as f64 + 0.5) / n as f64, (py as f64 + 0.5) / n as f64 * 4.0);
            let (band, tief) = (v as usize, (v - v as usize as f64) * BANDHOCH);
            let rauh = 0.5 * kachel(u, v / 4.0, 40, 730) + 0.5 * kachel(u, v / 4.0, 130, 731);
            let welle = 0.016 * kachel(u, 0.0, 17, 732 + band as u64);
            let bett = |t: f64| -> ([f64; 3], f64) {
                let (d, w) = stein(u, tief + band as f64, 0.034, 735);
                let c = 0.80 + 0.45 * w;
                if d < 0.10 || t < 0.0 { ([0.33, 0.29, 0.235], 0.0) } else { ([0.53 * c, 0.505 * c, 0.465 * c], (d * 2.0).min(1.0)) }
            };
            let (c, h) = match band {
                // ---- asphalt in two courses, broken stones in it, below its bed
                0 => {
                    let unten = 0.115 + welle;
                    if tief < unten {
                        let (d, w) = stein(u, tief, if tief < 0.045 { 0.012 } else { 0.022 }, 740);
                        let g = if tief < 0.045 { 0.16 } else { 0.205 };
                        let naht = (tief - 0.045).abs() < 0.003;
                        if naht { ([0.11; 3], 0.2) } else if d > 0.16 && w > 0.42 { ([g + 0.26 * w, g + 0.25 * w, g + 0.235 * w], 0.85) } else { ([g, g, g * 1.02], 0.5 + 0.5 * rauh) }
                    } else { bett(tief - unten) }
                }
                // ---- setts: their sides, sand between and under them
                1 => {
                    let je = 0.107;
                    let x = u * KANTENWEIT / je;
                    let (i, f) = (x as i64, x - x as i64 as f64);
                    let t = wurf(i, 5, 745);
                    let (unten, rund) = (0.095 + 0.02 * t, 0.012);
                    if (0.09..0.91).contains(&f) && tief < unten && tief > rund * (2.0 * (f - 0.5)) * (2.0 * (f - 0.5)) {
                        let g = 0.40 + 0.20 * t + 0.10 * rauh;
                        ([g, 0.975 * g, 0.93 * g], 0.8 + 0.2 * rauh)
                    } else if tief < 0.17 + welle { ([0.53 + 0.12 * rauh, 0.47 + 0.11 * rauh, 0.37 + 0.10 * rauh], 0.15) } else { bett(tief) }
                }
                // ---- concrete, its iron
                2 => {
                    let unten = 0.235 + welle;
                    if tief < unten {
                        let (d, w) = stein(u, tief + 2.0, 0.030, 750);
                        let g = 0.52 + 0.14 * rauh;
                        // (bars across: their ends)
                        let x = u * KANTENWEIT / 0.16;
                        let f = x - x as i64 as f64 - 0.5;
                        let eisen = sqrt(f * f * 0.0256 + (tief - 0.16) * (tief - 0.16)) < 0.009;
                        if eisen { ([0.36, 0.20, 0.13], 1.0) } else if d > 0.14 && w > 0.5 { ([0.40 + 0.3 * w, 0.385 + 0.29 * w, 0.355 + 0.28 * w], 1.0) } else { ([g, g, 0.97 * g], 0.6 + 0.6 * rauh) }
                    } else { bett(tief - unten) }
                }
                // ---- slabs on sand and lean concrete
                _ => {
                    let x = u * KANTENWEIT / 0.32;
                    let f = x - x as i64 as f64;
                    let g = 0.55 + 0.08 * wurf(x as i64, 3, 755) + 0.12 * rauh;
                    if tief < 0.062 { if (0.02..0.98).contains(&f) { ([g, 0.985 * g, 0.945 * g], 0.9) } else { ([0.25; 3], 0.0) } } else if tief < 0.11 { ([0.55 + 0.1 * rauh, 0.50 + 0.1 * rauh, 0.41 + 0.1 * rauh], 0.1) } else { bett(tief) }
                }
            };
            let k = 1.0 + 0.22 * rauh;
            for q in 0..3 {
                rgba[(py * n + px) * 4 + q] = (clamp(c[q] * k, 0.0, 1.0) * 255.0 + 0.5) as u8;
            }
            hoch[py * n + px] = h;
        }
    }
    let mut normal = vec![255u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let h = |dx: usize, dy: usize| hoch[(y + dy).min(n - 1) * n + (x + dx) % n];
            let (nx, ny) = ((h(n - 1, 0) - h(1, 0)) * 0.55, (h(0, 1) - hoch[y.saturating_sub(1) * n + x]) * 0.55);
            let l = sqrt(nx * nx + ny * ny + 1.0);
            for (c, v) in [nx / l, ny / l, 1.0 / l].into_iter().enumerate() {
                normal[(y * n + x) * 4 + c] = ((v * 0.5 + 0.5) * 255.0 + 0.5) as u8;
            }
        }
    }
    let mut s = Stoffbild::bild(n, rgba);
    (s.relief, s.rau, s.beidseitig) = (Some((n, normal)), 0.95, true);
    s
}

/// a veil over what is paved: the same grain in every step, so that one goes over into the next
/// `von`: the earth's picture.  What was thrown out thickly has its clods and their relief, in the same places as the hole's own
fn schleierbild(von: Option<&Stoffbild>, stufe: usize) -> Stoffbild {
    const N: usize = 512;
    let erde = von.is_some();
    let farbe = if erde { super::karte::truemmer::AUSWURF } else { super::karte::truemmer::STRASSENSTAUB };
    let deckt = [0.12, 0.30, 0.54, 0.80][stufe];
    let s = 770 + 10 * erde as u64;
    let mut rgba = vec![255u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let (u, v) = ((x as f64 + 0.5) / N as f64, (y as f64 + 0.5) / N as f64);
            let fleck = 0.75 * kachel(u, v, 5, s) + 0.55 * kachel(u, v, 14, s + 1) + 0.40 * kachel(u, v, 41, s + 2) + 0.35 * kachel(u, v, 128, s + 3) + 0.35 * (wurf(x as i64, y as i64, s + 4) - 0.5);
            // (crumbs in it)
            let krume = clamp(4.0 * (kachel(u, v, 97, s + 5) - 0.42), 0.0, 1.0) * 0.40 * deckt;
            let a = clamp(deckt + (0.35 + 0.75 * deckt.min(1.0 - deckt)) * fleck + krume, 0.0, 0.97);
            let k = 1.0 + 0.22 * kachel(u, v, 60, s + 6) + 0.20 * (wurf(x as i64, y as i64, s + 7) - 0.5) - 0.35 * krume;
            let i = (y * N + x) * 4;
            let mut a = a;
            if let Some(b) = von {
                // (its clods first, its stones last)
                let je = b.n / N;
                let c: [f64; 3] = core::array::from_fn(|c| (0..je * je).map(|q| b.rgba[((y * je + q / je) * b.n + x * je + q % je) * 4 + c] as f64).sum::<f64>() / (je * je) as f64 / 255.0);
                let hell = (c[0] + c[1] + c[2]) / (farbe[0] + farbe[1] + farbe[2]);
                a = clamp(a + 1.1 * (hell - 0.86) * (1.2 - deckt), 0.0, if stufe > 2 { 1.0 } else { 0.97 });
                for c1 in 0..3 {
                    rgba[i + c1] = (clamp(c[c1], 0.0, 1.0) * 255.0 + 0.5) as u8;
                }
            } else {
                for c in 0..3 {
                    rgba[i + c] = (clamp(farbe[c] * k, 0.0, 1.0) * 255.0 + 0.5) as u8;
                }
            }
            rgba[i + 3] = (a * 255.0 + 0.5) as u8;
        }
    }
    let mut s = Stoffbild::bild(N, rgba);
    (s.misch, s.rau) = (true, 0.97);
    if stufe > 0 {
        s.relief = von.and_then(|b| b.relief.clone());
    }
    s
}

/// (M) all of them.  They are there from the start: put up with a game's first shell they held it for a second, and what that shell broke was not to be seen
/// until then
pub fn stoffe() -> Vec<Stoffbild> {
    let v = SpinLock::new(Vec::new());
    let _ = plat::parallel_for(8, &|n, _| {
        let s = malen(n);
        v.lock().push((n, s));
    });
    let sortiert = |v: &SpinLock<Vec<(usize, Stoffbild)>>| -> Vec<Stoffbild> {
        let mut v = core::mem::take(&mut *v.lock());
        v.sort_unstable_by_key(|s| s.0);
        v.into_iter().map(|s| s.1).collect()
    };
    let mut alle = sortiert(&v);
    let _ = plat::parallel_for(2 * SCHLEIER, &|n, _| {
        let s = schleierbild((n >= SCHLEIER).then(|| &alle[ERDE.1 as usize]), n % SCHLEIER);
        v.lock().push((n, s));
    });
    alle.extend(sortiert(&v));
    alle
}

fn malen(n: usize) -> Stoffbild {
    use super::karte::truemmer::farbe;
    match n {
        0 => schutt([24, 640, 620, 30, 6500], 0.66, [0.52, 0.44, 0.385], ([0.60, 0.54, 0.475], 0.62), farbe(Schuttart::Ziegel), 610),
        1 => schutt([20, 260, 900, 24, 7000], 0.36, [0.60, 0.565, 0.505], ([0.600, 0.565, 0.505], 0.85), [0.575, 0.530, 0.470], 620),
        2 => schutt([90, 60, 900, 14, 7500], 0.04, [0.50, 0.485, 0.455], ([0.56, 0.54, 0.505], 0.70), [0.490, 0.476, 0.449], 630),
        3 => schutt([10, 90, 300, 330, 5200], 0.30, [0.45, 0.39, 0.32], ([0.52, 0.465, 0.395], 0.45), farbe(Schuttart::Holz), 640),
        4 => {
            let mut s = schutt([22, 420, 420, 210, 6000], 0.55, [0.22, 0.20, 0.185], ([0.27, 0.255, 0.24], 0.72), [0.285, 0.258, 0.235], 650);
            s.rau = 0.98;
            s
        }
        5 => erde(),
        6 => kies(),
        _ => kante(),
    }
}

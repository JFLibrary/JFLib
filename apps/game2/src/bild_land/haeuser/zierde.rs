// bild_land/haeuser/zierde -- what years and people leave on a wall: rain's streaks under the sills, dirt along the foot, cracks, plaster that fell or was
// mended, ivy, an old painting on a wall without windows; shutters half down, flowers before a window, a dish, a lamp and a number beside the door, a sign,
// vents, a box for the gas; quoins, lintels of brick, windows of the cellar.  Near by only: `Spur` is a sheet that is laid over the wall and lets it through

use alloc::vec::Vec;

use game2_core::munster::wurf;
use landstrich::typen::{merkmal, Fassade, Hausart};
use physics::math::{clamp, sincos, sqrt};

use super::farben::{self, Fach};
use super::fenster::{self, Art, Tafel};
use super::form::{wuerfel, Bauplatz, Muster, Rahmen};
use super::dach::Dach;
use super::stoffe::{GLATT, LAUBWERK, SPUREN};
use super::wand::{Bild, Fluegel};
use super::Stufe;
use crate::bild_land::Stoffbild;

/// a field of the picture of traces (4 x 4 of them): how far to the right, down; how many side by side
#[derive(Clone, Copy)]
pub struct Spur(u8, u8, u8);

const REGEN: [Spur; 3] = [Spur(0, 0, 1), Spur(1, 0, 1), Spur(2, 0, 1)];
/// four plumes of soot share the first row's last field: how high each one's smoke stood in it (0 .. 1), where it leant to, how black it is
const RUSS: [(f64, f64, f64); 4] = [(1.0, 0.10, 0.96), (0.80, -0.13, 0.90), (0.92, -0.05, 0.62), (0.62, 0.08, 0.50)];
const RISSE: [Spur; 2] = [Spur(0, 2, 1), Spur(1, 2, 1)];
const ZIEGEL_FREI: Spur = Spur(2, 2, 1);
const GEFLICKT: Spur = Spur(3, 2, 1);
const GEMALT: [Spur; 2] = [Spur(0, 3, 1), Spur(1, 3, 1)];
const EFEU: Spur = Spur(2, 3, 1);
const GESPRUEHT: Spur = Spur(3, 3, 1);
/// so many metres of a wall's foot one round of the second row covers
const FUSSBAND: f32 = 8.0;

/// the whole number below
fn ganz(v: f64) -> f64 {
    let i = v as i64 as f64;
    if i > v { i - 1.0 } else { i }
}

/// noise with squares of `je` texels, 0 .. 1, smooth
fn rausch(x: f64, y: f64, je: f64, k: u64) -> f64 {
    let (x, y) = (x / je, y / je);
    let (i, j) = (ganz(x), ganz(y));
    let w = |t: f64| t * t * (3.0 - 2.0 * t);
    let (a, b) = (w(x - i), w(y - j));
    let q = |di: i64, dj: i64| wurf(i as i64 + di, j as i64 + dj, k);
    let o = q(0, 0) + (q(1, 0) - q(0, 0)) * a;
    let t = q(0, 1) + (q(1, 1) - q(0, 1)) * a;
    o + (t - o) * b
}

fn stufe(a: f64, b: f64, x: f64) -> f64 {
    let t = clamp((x - a) / (b - a), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// the picture: colour and how much of the wall it hides
pub fn spurenbild() -> Stoffbild {
    const N: usize = 1024;
    const K: usize = 256;
    let mut p = alloc::vec![0u8; N * N * 4];
    // (a crack's way: how far aside it is at each height)
    let gang = |nr: u64, y: f64| 0.5 + 0.55 * (rausch(0.0, y, 90.0, 900 + nr) - 0.5) + 0.22 * (rausch(0.0, y, 28.0, 910 + nr) - 0.5) + 0.08 * (rausch(0.0, y, 7.0, 920 + nr) - 0.5);
    for y in 0..N {
        for x in 0..N {
            let (s, r) = (x / K, y / K);
            let (u, v) = (((x % K) as f64 + 0.5) / K as f64, 1.0 - ((y % K) as f64 + 0.5) / K as f64);
            let (fx, fy) = (x as f64, y as f64);
            let (c, a): ([f64; 3], f64) = match r {
                0 if s == 3 => {
                    // ---- soot over a window that burnt: as broad as the window and black at its foot, narrower and paler the higher, its edges billow
                    let (px, py) = (x % (K / 2), y % (K / 2));
                    let k = (x % K) / (K / 2) + 2 * ((y % K) / (K / 2));
                    let (hoch, neigt, stark) = RUSS[k];
                    let (u, v) = ((px as f64 + 0.5) / (K / 2) as f64, 1.0 - (py as f64 + 0.5) / (K / 2) as f64);
                    let (gross, mittel, fein) = (rausch(fx, fy, 31.0, 1000) - 0.5, rausch(fx, fy, 13.0, 1001) - 0.5, rausch(fx, fy, 4.5, 1002) - 0.5);
                    let w = v / hoch + (0.55 * gross + 0.30 * mittel) * clamp(4.0 * v, 0.0, 1.0);
                    let mitte = 0.5 + neigt * v + 0.16 * (rausch(0.0, fy, 27.0, 1003 + k as u64) - 0.5) * v;
                    let halb = 0.335 * (1.0 - 0.55 * clamp(w, 0.0, 1.0)) + 0.16 * gross * clamp(2.0 * v, 0.0, 1.0) + 0.05 * mittel;
                    let seite = stufe(1.32, 0.30, (u - mitte).abs() / halb.max(0.05));
                    let auf = clamp(1.0 - w, 0.0, 1.0);
                    let auf = auf * (0.45 + 0.55 * auf);
                    let rand = stufe(0.0, 0.06, u) * stufe(1.0, 0.94, u) * stufe(1.0, 0.90, v);
                    let hell = 1.0 - auf;
                    (core::array::from_fn(|i| [0.065, 0.058, 0.052][i] + [0.13, 0.115, 0.095][i] * hell), clamp(stark * seite * auf * (1.0 + 0.7 * mittel + 0.35 * fein) * rand, 0.0, 0.95))
                }
                0 => {
                    // ---- rain from a sill: strongest at its two ends
                    let fein = rausch(fx, fy * 0.04, 5.0, 800 + s as u64) * 0.6 + rausch(fx, fy * 0.03, 15.0, 810 + s as u64) * 0.6;
                    let ende = stufe(0.16, 0.05, u) + stufe(0.84, 0.95, u);
                    let laenge = 0.25 + 0.75 * rausch(fx, 3.0, 11.0, 820 + s as u64);
                    let f = stufe(1.0 - laenge, 1.0, v) * stufe(0.0, 0.05, u) * stufe(1.0, 0.95, u);
                    ([0.15, 0.145, 0.12], clamp(f * (stufe(0.50, 0.95, fein) * 0.42 + 0.34 * ende * fein), 0.0, 0.6))
                }
                1 => {
                    // ---- the foot: splashes, moss in the wettest places; it goes round after the picture's breadth
                    let q = |je: f64, k: u64| { let n = (N as f64 / je) as i64; let g = |i: i64, y: f64| { let j = ganz(y / je); let t = y / je - j; wurf(i.rem_euclid(n), j as i64, k) * (1.0 - t) + wurf(i.rem_euclid(n), j as i64 + 1, k) * t }; let i = ganz(fx / je); let t = fx / je - i; let t = t * t * (3.0 - 2.0 * t); g(i as i64, fy) * (1.0 - t) + g(i as i64 + 1, fy) * t };
                    let k = 0.55 * q(64.0, 830) + 0.30 * q(16.0, 831) + 0.25 * q(4.0, 832);
                    let hoch = 0.20 + 0.65 * q(128.0, 833) * q(32.0, 834);
                    let moos = stufe(0.55, 0.8, q(64.0, 835)) * stufe(0.45, 0.1, v);
                    let f = stufe(hoch + 0.35, hoch * 0.3, v);
                    (core::array::from_fn(|i| [0.21, 0.19, 0.15][i] * (1.0 - moos) + [0.19, 0.24, 0.10][i] * moos), clamp(f * (0.25 + 0.75 * k) * (0.52 + 0.25 * moos), 0.0, 0.8))
                }
                2 if s < 2 => {
                    // ---- a crack with a branch
                    let d = (u - gang(s as u64, fy)).abs();
                    let ast = if v < 0.55 { (u - gang(s as u64, 0.45 * K as f64 + r as f64 * K as f64) - (0.55 - v) * (0.7 - 1.4 * s as f64) - 0.10 * (rausch(1.0, fy, 16.0, 940) - 0.5)).abs() } else { 1.0 };
                    let rand = stufe(0.0, 0.08, v) * stufe(1.0, 0.92, v);
                    let dick = 0.004 + 0.010 * rausch(0.0, fy, 40.0, 941);
                    ([0.10, 0.09, 0.08], rand * 0.75 * clamp(1.0 - d / dick, 0.0, 1.0).max(0.8 * clamp(1.0 - ast / (0.7 * dick), 0.0, 1.0)))
                }
                2 => {
                    // ---- plaster that fell: bricks show; or a mended piece, lighter, with straight edges
                    let (dx, dy) = (2.0 * u - 1.0, 2.0 * v - 1.0);
                    let rauh = 0.45 * (rausch(fx, fy, 40.0, 850 + s as u64) - 0.5) + 0.22 * (rausch(fx, fy, 12.0, 852) - 0.5) + 0.08 * (rausch(fx, fy, 4.0, 853) - 0.5);
                    if s == 2 {
                        let d = sqrt(dx * dx * 0.9 + dy * dy * 1.3) + rauh;
                        let (h, l) = (v * 14.0, u * 5.0);
                        let reihe = ganz(h) as i64;
                        let l = l + 0.5 * (reihe & 1) as f64;
                        let fuge = h - ganz(h) < 0.16 || l - ganz(l) < 0.05;
                        let t = 0.85 + 0.3 * wurf(ganz(l) as i64, reihe, 860);
                        let rand = stufe(0.70, 0.62, d);
                        let kante = rand * stufe(0.52, 0.62, d);
                        let c = if fuge { [0.50, 0.47, 0.42] } else { [0.47 * t, 0.27 * t, 0.21 * t] };
                        (core::array::from_fn(|i| c[i] * (1.0 - 0.45 * kante)), rand)
                    } else {
                        let d = dx.abs().max(dy.abs()) + 0.35 * rauh;
                        let k = 0.9 + 0.2 * rausch(fx, fy, 9.0, 861);
                        ([0.60 * k, 0.585 * k, 0.55 * k], 0.62 * stufe(0.86, 0.80, d))
                    }
                }
                _ => match s {
                    0 | 1 => {
                        // ---- a painting of long ago: a frame, a cup and lines where words were; or a sun over waves.  Worn off in places
                        let ab = stufe(0.62, 0.30, rausch(fx, fy, 30.0, 870 + s as u64) * 0.6 + rausch(fx, fy, 7.0, 872) * 0.45);
                        let rahmen = |a: f64, b: f64| { let d = (u - 0.5).abs().max((v - 0.5).abs()); d < b && d > a };
                        let (c, da) = if s == 0 {
                            let tasse = { let (x, y) = ((u - 0.40) / 0.20, (v - 0.44) / 0.15); y.abs() < 1.0 && x.abs() < 0.75 + 0.25 * y } || { let (x, y) = ((u - 0.60) / 0.07, (v - 0.45) / 0.07); let d = sqrt(x * x + y * y); d < 1.0 && d > 0.55 };
                            let dampf = v > 0.62 && v < 0.80 && [0.32f64, 0.40, 0.48].iter().any(|m| (u - m - 0.02 * sincos(v * 60.0).0).abs() < 0.012);
                            let zeile = [(0.17f64, 0.55f64), (0.24, 0.35)].iter().any(|(h, l)| (v - h).abs() < 0.018 && (u - 0.5).abs() < 0.5 * l && sincos(u * 95.0 + h * 40.0).0 > -0.75);
                            if rahmen(0.43, 0.46) || zeile { ([0.80, 0.74, 0.58], 0.85) } else if tasse { ([0.82, 0.80, 0.72], 0.9) } else if dampf { ([0.80, 0.78, 0.70], 0.6) } else if (u - 0.5).abs().max((v - 0.5).abs()) < 0.43 { ([0.38, 0.17, 0.14], 0.78) } else { ([0.0; 3], 0.0) }
                        } else {
                            let d = sqrt((u - 0.5) * (u - 0.5) + (v - 0.58) * (v - 0.58));
                            let w = physics::math::atan2(v - 0.58, u - 0.5) * 16.0 / core::f64::consts::TAU;
                            let strahl = d > 0.17 && d < 0.40 && w - ganz(w) < 0.5;
                            let welle = v < 0.30 + 0.025 * sincos(u * 30.0).0;
                            if rahmen(0.45, 0.47) { ([0.74, 0.70, 0.60], 0.8) } else if (u - 0.5).abs().max((v - 0.5).abs()) > 0.45 { ([0.0; 3], 0.0) } else if welle { (if (v * 14.0 + 0.4 * sincos(u * 30.0).0) as i64 % 2 == 0 { [0.20, 0.34, 0.42] } else { [0.58, 0.66, 0.66] }, 0.78) } else if d < 0.14 { ([0.80, 0.52, 0.20], 0.85) } else if strahl { ([0.78, 0.62, 0.34], 0.75) } else { ([0.66, 0.70, 0.68], 0.55) }
                        };
                        (c, da * (0.25 + 0.75 * ab))
                    }
                    2 => {
                        // ---- ivy: from a broad foot up, ragged
                        let hoch = 0.35 + 0.60 * rausch(fx, 1.0, 34.0, 880) - 0.9 * (u - 0.5).abs() + 0.25 * (rausch(fx, fy, 14.0, 881) - 0.5);
                        let blatt = rausch(fx, fy, 5.0, 882) * 0.6 + rausch(fx, fy, 2.4, 883) * 0.5;
                        let da = stufe(-0.02, 0.06, hoch - v) * stufe(0.0, 0.06, u) * stufe(1.0, 0.94, u);
                        let k = 0.55 + 0.9 * blatt;
                        ([0.15 * k, 0.23 * k, 0.09 * k], if da * (0.5 + blatt) > 0.55 { 0.96 } else { 0.0 })
                    }
                    _ => {
                        // ---- somebody had a can of paint: two loops and a line, no letters
                        let linie = |k: u64, b: f64| { let y0 = 0.5 + 0.55 * (rausch(fx, 0.0, 44.0, 890 + k) - 0.5) + 0.12 * sincos(u * (26.0 + 9.0 * k as f64)).0; (v - y0).abs() < b };
                        let rand = u > 0.06 && u < 0.94;
                        if rand && linie(0, 0.028) { ([0.16, 0.24, 0.52], 0.86) } else if rand && linie(1, 0.022) { ([0.62, 0.16, 0.20], 0.82) } else if rand && linie(0, 0.05) { ([0.86, 0.86, 0.84], 0.7) } else { ([0.0; 3], 0.0) }
                    }
                },
            };
            let i = (y * N + x) * 4;
            for k in 0..3 {
                p[i + k] = (clamp(c[k], 0.0, 1.0) * 255.0 + 0.5) as u8;
            }
            p[i + 3] = (clamp(a, 0.0, 1.0) * 255.0 + 0.5) as u8;
        }
    }
    // (where nothing is the colour of what is beside it: no dark rims in the smaller pictures)
    for r in 0..4 {
        for s in 0..4 {
            let mut m = [0.0f64; 4];
            for y in 0..K {
                for x in 0..K {
                    let i = ((r * K + y) * N + s * K + x) * 4;
                    let a = p[i + 3] as f64;
                    for k in 0..3 {
                        m[k] += p[i + k] as f64 * a;
                    }
                    m[3] += a;
                }
            }
            for y in 0..K {
                for x in 0..K {
                    let i = ((r * K + y) * N + s * K + x) * 4;
                    if p[i + 3] == 0 && m[3] > 0.0 {
                        for k in 0..3 {
                            p[i + k] = (m[k] / m[3]) as u8;
                        }
                    }
                }
            }
        }
    }
    let mut s = Stoffbild::bild(N, p);
    (s.misch, s.rau) = (true, 0.95);
    s
}

/// a piece of the picture on the wall s: from x0 to x1, y0 to y1; `quer` turned round left to right
pub fn spur(bp: &mut Bauplatz, s: &Rahmen, t: Spur, [x0, x1]: [f32; 2], [y0, y1]: [f32; 2], vor: f32, quer: bool) {
    let z = |x: f32, y: f32| { let x = if quer { 1.0 - x } else { x }; [(t.0 as f32 + 0.01 + (t.2 as f32 - 0.02) * x) / 4.0, (t.1 as f32 + 0.99 - 0.98 * y) / 4.0] };
    bp.flaeche(SPUREN, &[s.p(x0, y0, vor), s.p(x1, y0, vor), s.p(x1, y1, vor), s.p(x0, y1, vor)], s.d(0.0, 0.0, 1.0), &[z(0.0, 0.0), z(1.0, 0.0), z(1.0, 1.0), z(0.0, 1.0)]);
}

/// dirt that rain draws down a panel from its upper edge: on most of them, each of another length
pub fn laeufer(bp: &mut Bauplatz, s: &Rahmen, x: [f32; 2], [y0, y1]: [f32; 2], vor: f32, salz: u32) {
    let w = |k: u32| wuerfel(salz ^ 0x1AF5, k);
    if w(0) < 0.72 {
        spur(bp, s, REGEN[(w(1) * 3.0) as usize % 3], x, [y1 - (y1 - y0) * (0.55 + 0.45 * w(2)), y1], vor, w(3) < 0.5);
    }
}

/// ivy that climbs a wall
pub fn efeu(bp: &mut Bauplatz, s: &Rahmen, x: [f32; 2], y: [f32; 2], quer: bool) {
    spur(bp, s, EFEU, x, y, 0.075, quer);
}

/// what a fire left over a window (near by): soot that runs out upwards.  x: the window's middle, half its breadth; y: its lintel, how high the wall is free over
/// it; `vor` the wall's face.  No two alike: some windows have none, some a pale veil, some a black tongue twice as high
pub fn russ(bp: &mut Bauplatz, s: &Rahmen, [x, halb]: [f32; 2], [y, bis]: [f32; 2], vor: f32, salz: u32) {
    let w = |k: u32| wuerfel(salz ^ 0x3D91, k);
    if w(0) < 0.27 || bis - y < 0.25 {
        return;
    }
    let stark = w(1);
    let mut fahne = |k: usize, weit: f32, hoch: f32, vor: f32, kehrt: bool| {
        // (what the wall's end or the next window's sill cuts off is not there)
        let v = ((bis - y) / hoch).min(1.0);
        let z = |q: f32, h: f32| { let q = if kehrt { 1.0 - q } else { q }; [(3.0 + 0.5 * ((k & 1) as f32 + 0.01 + 0.98 * q)) / 4.0, 0.5 * ((k >> 1) as f32 + 0.985 - 0.975 * h) / 4.0] };
        let (a, e, u, o) = (x - weit, x + weit, y - 0.015, y + v * hoch);
        bp.flaeche(SPUREN, &[s.p(a, u, vor), s.p(e, u, vor), s.p(e, o, vor), s.p(a, o, vor)], s.d(0.0, 0.0, 1.0), &[z(0.0, 0.0), z(1.0, 0.0), z(1.0, v), z(0.0, v)]);
    };
    let weit = halb * (1.42 + 0.30 * w(2));
    let hoch = (0.75 + 1.75 * stark * (0.5 + w(3))).min(3.0);
    fahne(if stark > 0.45 { (w(4) * 2.0) as usize & 1 } else { 2 + ((w(4) * 2.0) as usize & 1) }, weit, hoch, vor, w(5) < 0.5);
    if stark > 0.72 {
        // (where it burnt longest: a second one over it, aside)
        fahne(2 + ((w(6) * 2.0) as usize & 1), 1.25 * weit, 0.7 * hoch, vor + 0.002, w(7) < 0.5);
    }
}

/// a small box of leaves with some flowers on it, before a wall
fn blumen(bp: &mut Bauplatz, s: &Rahmen, [x0, x1]: [f32; 2], y: f32, [b0, b1]: [f32; 2], salz: u32) {
    let k = Muster::Farbe(farben::KAMIN);
    let q = [[0.0; 2]; 4];
    bp.wand(GLATT, k, &[s.p(x0, y, b1), s.p(x1, y, b1), s.p(x1, y + 0.16, b1), s.p(x0, y + 0.16, b1)], s.d(0.0, 0.0, 1.0), &q);
    let l = (x1 - x0) / 1.4;
    bp.flaeche(LAUBWERK, &[s.p(x0, y + 0.14, b1 + 0.05), s.p(x1, y + 0.14, b1 + 0.05), s.p(x1, y + 0.36, 0.5 * (b0 + b1)), s.p(x0, y + 0.36, 0.5 * (b0 + b1))], s.d(0.0, 0.7, 0.7), &[[0.0, 0.0], [l, 0.0], [l, 0.2], [0.0, 0.2]]);
    const F: [Fach; 4] = [farben::ROT, farben::WEISS, farben::GELB, farben::WEINROT];
    let f = Muster::Farbe(F[(salz >> 3) as usize & 3]);
    let n = ((x1 - x0) / 0.16) as u32;
    for i in 0..n {
        if wuerfel(salz, i) < 0.7 {
            let (x, h) = (x0 + (i as f32 + 0.5) * 0.16, y + 0.20 + 0.13 * wuerfel(salz, 40 + i));
            let b = b1 + 0.055 - (h - y - 0.14) * 0.45;
            bp.wand(GLATT, f, &[s.p(x - 0.035, h, b), s.p(x + 0.035, h, b), s.p(x + 0.035, h + 0.07, b - 0.01), s.p(x - 0.035, h + 0.07, b - 0.01)], s.d(0.0, 0.5, 0.87), &q);
        }
    }
}

impl Fluegel<'_> {
    fn z(&self, k: u32) -> f32 {
        wuerfel(self.wurf ^ 0x5A5A, k)
    }

    /// how much the years show on it: 0 (new, or just painted) .. 1
    fn alter(&self) -> f32 {
        let alt = match self.stil.art { Art::Klein | Art::Hoch | Art::Werk | Art::Stall => 0.62, Art::Platte | Art::Zwei | Art::Band => 0.5, Art::Modern | Art::Glas => 0.12, _ => 0.4 };
        (alt + 0.75 * (wuerfel(self.haus.wurf, 501) - 0.45)).clamp(0.0, 1.0)
    }

    /// a leaf's thickness before or behind the wall: a face in one colour
    #[allow(clippy::too_many_arguments)]
    fn feld(&self, bp: &mut Bauplatz, s: &Rahmen, [x0, x1]: [f32; 2], [y0, y1]: [f32; 2], b: f32, f: Fach) {
        bp.wand(GLATT, Muster::Farbe(f), &[s.p(x0, y0, b), s.p(x1, y0, b), s.p(x1, y1, b), s.p(x0, y1, b)], s.d(0.0, 0.0, 1.0), &[[0.0, 0.0], [x1 - x0, 0.0], [x1 - x0, 0.0], [0.0, 0.0]]);
    }

    /// a box on the wall with a picture on its face: from x0 to x1, y0 to y1, `vor` deep
    #[allow(clippy::too_many_arguments)]
    fn kiste(&self, bp: &mut Bauplatz, s: &Rahmen, [x0, x1]: [f32; 2], [y0, y1]: [f32; 2], vor: f32, was: Tafel, f: Fach) {
        self.bild(bp, s, [x0, x1], [y0, y1], vor, Bild::Tafel(was));
        let q = [[0.0f32; 2]; 4];
        for (x, d) in [(x0, -1.0f32), (x1, 1.0)] {
            bp.wand(GLATT, Muster::Farbe(f), &[s.p(x, y0, 0.0), s.p(x, y0, vor), s.p(x, y1, vor), s.p(x, y1, 0.0)], s.d(d, 0.0, 0.0), &q);
        }
        bp.wand(GLATT, Muster::Farbe(f), &[s.p(x0, y1, vor), s.p(x1, y1, vor), s.p(x1, y1, 0.0), s.p(x0, y1, 0.0)], [0.0, 1.0, 0.0], &q);
    }

    /// at a window: k from .. to, its sill and lintel, how deep it lies; `g` its storey, `nr` which one of the house's
    #[allow(clippy::too_many_arguments)]
    pub fn am_fenster(&self, bp: &mut Bauplatz, s: &Rahmen, k: [f32; 2], [fu, fo]: [f32; 2], tiefe: f32, g: u32, nr: u32) {
        let t = self.t;
        let w = |k: u32| wuerfel(self.wurf ^ nr.wrapping_mul(0x9E37_79B9), 520 + k);
        let art = self.stil.art;
        let wohnt = matches!(self.haus.art, Hausart::Wohnhaus | Hausart::Doppelhaus | Hausart::Reihenhaus | Hausart::Stadthaus | Hausart::Villa | Hausart::Mehrfamilienhaus | Hausart::Zeile | Hausart::Punkthaus | Hausart::Plattenbau | Hausart::Hochhaus | Hausart::Laden | Hausart::Gasthof | Hausart::Bauernhaus);
        // ---- rain
        if w(0) < 0.25 + 0.65 * self.alter() && !matches!(t.fassade, Fassade::Blech | Fassade::Glas) {
            let lang = (0.55 + 1.0 * w(1)).min(fu - self.null - 0.1);
            if lang > 0.3 {
                spur(bp, s, REGEN[(w(2) * 3.0) as usize % 3], [k[0] - 0.12, k[1] + 0.12], [fu - 0.08 - lang, fu - 0.07], 0.013, w(3) < 0.5);
            }
        }
        // ---- a roller shutter, all or half of the way down
        if wohnt && matches!(art, Art::Zwei | Art::Modern | Art::Platte | Art::Band) && w(4) < 0.24 {
            let bis = if w(5) < 0.35 { 1.0 } else { 0.25 + 0.55 * w(5) };
            let u = fo - (fo - fu) * bis;
            // (as much of it as is down; its box over it)
            let was = fenster::T_ROLLO[(self.haus.wurf >> 21) as usize & 3];
            let z = |x: f32, y: f32| was.an(x, y);
            let h = (bis * (fo - fu) / 1.35).min(1.0);
            bp.flaeche(Bild::Tafel(was).stoff(), &[s.p(k[0], u, 0.03 - tiefe), s.p(k[1], u, 0.03 - tiefe), s.p(k[1], fo, 0.03 - tiefe), s.p(k[0], fo, 0.03 - tiefe)], s.d(0.0, 0.0, 1.0), &[z(0.0, 0.0), z(1.0, 0.0), z(1.0, h), z(0.0, h)]);
        } else if wohnt && g > 0 && matches!(art, Art::Klein | Art::Hoch | Art::Zwei) && w(6) < 0.13 {
            bp.koerper_von(s.d(0.0, 0.0, 1.0), true, |bp| blumen(bp, s, [k[0] + 0.04, k[1] - 0.04], fu, [0.02, 0.22], self.wurf ^ nr));
        }
        // ---- a lintel of bricks on end
        if matches!(t.fassade, Fassade::Backstein | Fassade::Klinker) && !matches!(art, Art::Hoch) {
            let f = if self.haus.wurf & 0x10_0000 == 0 { farben::KAMIN } else { farben::STEIN };
            let q = [[0.0; 2]; 4];
            bp.wand(GLATT, Muster::Farbe(f), &[s.p(k[0] - 0.04, fo + 0.01, 0.014), s.p(k[1] + 0.04, fo + 0.01, 0.014), s.p(k[1] + 0.12, fo + 0.24, 0.014), s.p(k[0] - 0.12, fo + 0.24, 0.014)], s.d(0.0, 0.0, 1.0), &q);
        }
        // ---- a dish beside it
        if wohnt && g > 0 && w(7) < if matches!(self.haus.art, Hausart::Zeile | Hausart::Plattenbau | Hausart::Hochhaus | Hausart::Punkthaus) { 0.10 } else { 0.022 } {
            let o = s.p(k[1] + 0.30, fu + 0.25, 0.38);
            bp.stab(GLATT, farben::STAHL, s.p(k[1] + 0.30, fu + 0.15, 0.0), o, 0.05);
            schuessel(bp, s, [k[1] + 0.30, fu + 0.30, 0.42]);
        }
    }

    /// on a wall as a whole; `frei`: from what height on it is seen, `fenster`: it has some
    pub fn an_der_wand(&self, bp: &mut Bauplatz, s: &Rahmen, n: usize, [y0, y1]: [f32; 2], frei: f32, fenster: bool) {
        let t = self.t;
        if t.ab > 0.05 || t.hat(merkmal::RUND) || matches!(t.fassade, Fassade::Glas) || 2.0 * s.a < 1.6 {
            return;
        }
        let w = |k: u32| wuerfel(self.wurf ^ (n as u32 + 1).wrapping_mul(0x85EB_CA6B), 560 + k);
        let alter = self.alter();
        let putz = matches!(t.fassade, Fassade::Putz | Fassade::Platte | Fassade::Beton);
        let laden = n == 0 && t.hat(merkmal::LADEN);
        let (l, h) = (2.0 * s.a, y1 - y0);
        // ---- the foot
        if frei < y0 + 0.3 && !laden && alter > 0.12 {
            // (as far up as the lowest sills; on the plinth it stands out with it)
            let fu = if fenster { super::fenster::masse(self.felder(s, n, 0).0).unten * self.hoch - 0.08 } else { 9.0 };
            let hoch = (0.5 + 0.8 * alter).min(fu).max(0.48);
            let b = super::tiefe::SOCKEL_VOR + 0.012;
            let u0 = w(0);
            let mut x = -s.a;
            while x < s.a - 0.01 {
                let e = (x + FUSSBAND * 0.5).min(s.a);
                let z = |x: f32, y: f32| [u0 + (x + s.a) / FUSSBAND, (1.99 - 0.98 * y) / 4.0];
                for (u, o, b) in [(-0.05, 0.42, b), (0.47, hoch, 0.012)] {
                    let q = |y: f32| (y + 0.05) / (hoch + 0.05);
                    if o - u > 0.02 {
                        bp.flaeche(SPUREN, &[s.p(x, y0 + u, b), s.p(e, y0 + u, b), s.p(e, y0 + o, b), s.p(x, y0 + o, b)], s.d(0.0, 0.0, 1.0), &[z(x, q(u)), z(e, q(u)), z(e, q(o)), z(x, q(o))]);
                    }
                }
                x = e;
            }
        }
        // ---- what fell off, what was mended, cracks
        if putz && l > 3.0 && frei < y0 + 1.0 {
            let zahl = (alter * (1.0 + l * h / 45.0) * 0.9 * w(1)) as u32;
            for i in 0..zahl.min(5) {
                let q = |k: u32| w(20 + 8 * i + k);
                let mut g = 0.7 + 1.5 * q(0);
                let mut x = (q(1) - 0.5) * (l - g).max(0.0);
                if fenster {
                    // (between two windows, not over one, nor over the door's bay)
                    let (art, zahl) = self.felder(s, n, 0);
                    let m = super::fenster::masse(art);
                    let feld = l / zahl as f32;
                    let platz = feld - 2.0 * (m.halb * feld).min(m.halb * m.feld * 1.12) - 0.36;
                    let i = (q(1) * (zahl + 1) as f32) as u32;
                    if platz < 0.55 || n == 0 && (i == zahl / 2 || i == zahl / 2 + 1) {
                        continue;
                    }
                    g = g.min(platz);
                    x = (-s.a + i as f32 * feld).clamp(-s.a + 0.5 * g, s.a - 0.5 * g);
                }
                let was = if q(2) < 0.34 && t.fassade == Fassade::Putz && self.stil.art != Art::Modern { ZIEGEL_FREI } else if q(2) < 0.62 { GEFLICKT } else { RISSE[(q(3) * 2.0) as usize & 1] };
                // (what fell mostly fell low or right under the roof)
                let y = if q(4) < 0.6 { y0 + 0.25 + 0.8 * q(5) } else { y1 - g - 0.4 * q(5) };
                let hoch = if was.1 == 2 && was.0 < 2 { 1.9 * g } else { g };
                spur(bp, s, was, [x - 0.5 * g, x + 0.5 * g], [y.max(y0 + 0.05), (y + hoch).min(y1 - 0.1)], 0.009, q(6) < 0.5);
            }
        }
        // ---- a wall without windows: a painting of long ago, paint of last week, ivy
        if !fenster && l > 5.5 && frei < y0 + 1.5 {
            let blech = t.fassade == Fassade::Blech;
            if h > 7.0 && w(2) < 0.30 && !blech {
                let g = l.min(h).min(9.0) * 0.86;
                spur(bp, s, GEMALT[(w(3) * 2.0) as usize & 1], [-0.5 * g, 0.5 * g], [y1 - 0.4 - g, y1 - 0.4], 0.011, false);
            } else if w(2) < 0.52 {
                let g = l.min(4.6);
                spur(bp, s, GESPRUEHT, [-0.5 * g + 0.3 * (w(4) - 0.5) * l, 0.5 * g + 0.3 * (w(4) - 0.5) * l], [y0 + 0.5, y0 + 0.5 + 0.42 * g], 0.012, w(5) < 0.5);
            }
        }
        if n != 0 && !matches!(t.fassade, Fassade::Blech) && frei < y0 + 0.5 && w(6) < 0.10 {
            let (b, hh) = ((0.75 * l).min(6.0), (h + 0.3).min(3.5 + 4.0 * w(7)));
            let x = (w(8) - 0.5) * (l - b);
            spur(bp, s, EFEU, [x - 0.5 * b, x + 0.5 * b], [y0 - 0.1, y0 + hh], 0.075, w(9) < 0.5);
        }
        if frei > y0 + 0.5 {
            return;
        }
        // ---- boxes and pipes at the foot
        if w(10) < 0.4 && !laden && !matches!(self.haus.art, Hausart::Schuppen | Hausart::Garage) {
            // (on a pier between two windows, not where the door is and what hangs beside it)
            let (_, zahl) = self.felder(s, n, 0);
            let feld = l / zahl.max(1) as f32;
            let (x, pfeiler) = if fenster && zahl > 1 {
                (-s.a + feld * (1 + (w(11) * (zahl - 1) as f32) as u32).min(zahl - 1) as f32, 0.5 * feld - self.achse(s, n, 0).1)
            } else if fenster {
                (0.0, 0.0)
            } else {
                ((w(11) - 0.5) * (l - 1.4), 1.0)
            };
            let tuer = -s.a + ((zahl / 2) as f32 + 0.5) * feld;
            let platz = pfeiler > 0.40 && !(n == 0 && t.hat(merkmal::TUER) && (x - tuer).abs() < self.tuermass(self.hoch).0 + 1.6);
            // (a cable's cabinet on its foot in the ground, or a meter's door in the wall)
            if !platz {
            } else if w(12) < 0.55 {
                self.kiste(bp, s, [x - 0.30, x + 0.30], [y0 - 0.35, y0 + 0.62], 0.24, fenster::T_KABEL, farben::GRAU);
                if self.tief < y0 - 0.35 {
                    bp.kasten(GLATT, Muster::Farbe(farben::BETON), s.p(x, 0.0, 0.11), s.u, s.v, [0.32, 0.15], [self.tief, y0 - 0.35], true);
                }
            } else {
                self.bild(bp, s, [x - 0.28, x + 0.28], [y0 + 0.55, y0 + 1.05], 0.012, Bild::Tafel(fenster::T_ZAEHLER));
            }
        }
        if n == 2 && w(13) < 0.35 && t.geschosse > 1 {
            // (a vent up the back)
            let x = (w(14) - 0.5) * (l - 1.0);
            bp.rohr(GLATT, farben::STAHL_HELL, s.p(x, y0 + 2.3, 0.14), s.p(x, y1 + 0.9, 0.14), [0.09, 0.09], 6);
            self.kiste(bp, s, [x - 0.17, x + 0.17], [y0 + 2.0, y0 + 2.34], 0.20, fenster::T_LUFT, farben::STAHL);
        }
        // ---- the cellar's windows
        if fenster && !laden && t.geschosse > 1 && matches!(self.stil.art, Art::Klein | Art::Hoch | Art::Zwei) && self.null - self.tief > 0.8 {
            let zahl = (l / 3.4) as i32;
            for i in 0..zahl {
                if w(40 + i as u32) < 0.8 {
                    let x = -s.a + (i as f32 + 0.5) * l / zahl as f32 + 0.35;
                    // (none where the steps are)
                    let tuer = -s.a + ((self.felder(s, n, 0).1 / 2) as f32 + 0.5) * l / self.felder(s, n, 0).1 as f32;
                    if n == 0 && t.hat(merkmal::TUER) && (x - tuer).abs() < self.tuermass(self.hoch).0 + 0.75 {
                        continue;
                    }
                    self.bild(bp, s, [x - 0.36, x + 0.36], [y0 + 0.05, y0 + 0.36], super::tiefe::SOCKEL_VOR + 0.007, Bild::Tafel(fenster::T_GITTER));
                }
            }
        }
        if n == 0 {
            self.am_eingang(bp, s, [y0, y1], laden);
        }
    }

    /// beside the door a lamp, the number, the letter boxes; over a shop or an inn a sign that stands out
    fn am_eingang(&self, bp: &mut Bauplatz, s: &Rahmen, [y0, y1]: [f32; 2], laden: bool) {
        let t = self.t;
        if t.hat(merkmal::TUER) && !laden {
            let zahl = self.felder(s, 0, 0).1;
            let (halb, hoch) = self.tuermass(self.hoch);
            let x = -s.a + ((zahl / 2) as f32 + 0.5) * 2.0 * s.a / zahl as f32;
            let q = if self.z(1) < 0.5 { 1.0f32 } else { -1.0 };
            if x.abs() + halb + 0.6 < s.a {
                // (beside a portal's pillars)
                let halb = halb + if self.reich(0) { 0.16 } else { 0.0 };
                let m = x + q * (halb + 0.38);
                bp.kasten(GLATT, Muster::Farbe(farben::STAHL_DUNKEL), s.p(m, y0, 0.09), s.u, s.v, [0.07, 0.09], [hoch - 0.35, hoch - 0.05], true);
                self.feld(bp, s, [m - 0.05, m + 0.05], [y0 + hoch - 0.31, y0 + hoch - 0.12], 0.19, farben::LICHT);
                self.bild(bp, s, [m - 0.10, m + 0.10], [y0 + 1.62, y0 + 1.78], 0.02, Bild::Tafel(fenster::T_NUMMER));
                self.bild(bp, s, [m - 0.07, m + 0.07], [y0 + 1.24, y0 + 1.24 + if t.geschosse > 2 { 0.30 } else { 0.14 }], 0.02, Bild::Tafel(fenster::T_KLINGEL));
                if t.geschosse > 1 {
                    let m = x - q * (halb + 0.46);
                    let (b, h) = if t.geschosse > 2 { (0.34, 0.46) } else { (0.19, 0.30) };
                    if x.abs() + halb + 0.5 + 2.0 * b < s.a {
                        self.kiste(bp, s, [m - b, m + b], [y0 + 1.06, y0 + 1.06 + h], 0.12, fenster::T_BRIEFKASTEN, farben::STAHL);
                    }
                }
            }
        }
        // ---- a case with notices beside a public building's door
        if matches!(self.haus.art, Hausart::Rathaus | Hausart::Schule | Hausart::Post | Hausart::Polizei | Hausart::Bahnhof | Hausart::Theater | Hausart::Museum | Hausart::Universitaet | Hausart::Krankenhaus) && t.hat(merkmal::TUER) && !laden {
            // (on the pier between two windows, two bays from the door)
            let (zahl, feld) = { let z = self.felder(s, 0, 0).1; (z, 2.0 * s.a / z as f32) };
            let x = -s.a + (zahl / 2 + 2).min(zahl) as f32 * feld;
            let b = (0.5 * feld - self.achse(s, 0, 0).1 - 0.20).min(0.42);
            if b > 0.22 && zahl / 2 + 2 < zahl {
                self.kiste(bp, s, [x - b, x + b], [y0 + 1.12, y0 + 1.12 + 1.5 * b], 0.09, fenster::T_AUSHANG, farben::HOLZ_DUNKEL);
            }
        }
        if (laden && self.z(3) < 0.55 || self.haus.art == Hausart::Gasthof) && t.geschosse > 1 && s.a > 2.2 {
            // (an iron arm, a board on it; both its sides alike)
            let x = if self.z(4) < 0.5 { -s.a + 0.7 } else { s.a - 0.7 };
            let y = y0 + self.hoch + 0.55;
            if y + 1.2 < y1 {
                bp.stab(GLATT, farben::STAHL_DUNKEL, s.p(x, y + 1.0, 0.0), s.p(x, y + 1.0, 1.05), 0.05);
                bp.stab(GLATT, farben::STAHL_DUNKEL, s.p(x, y + 0.65, 0.0), s.p(x, y + 1.0, 0.6), 0.035);
                let f = [farben::TUER_GRUEN, farben::WEINROT, farben::GOLD, farben::TUER_BLAU, farben::STOFF_HELL][(self.z(5) * 5.0) as usize % 5];
                for q in [-1.0f32, 1.0] {
                    let b = 0.035 * q;
                    bp.wand(GLATT, Muster::Farbe(f), &[s.p(x + b, y + 0.2, 0.28), s.p(x + b, y + 0.2, 1.0), s.p(x + b, y + 0.92, 1.0), s.p(x + b, y + 0.92, 0.28)], s.d(q, 0.0, 0.0), &[[0.0; 2]; 4]);
                    let c = Muster::Farbe(if matches!(f, farben::STOFF_HELL | farben::GOLD) { farben::STAHL_DUNKEL } else { farben::STOFF_HELL });
                    bp.wand(GLATT, c, &[s.p(x + 1.3 * b, y + 0.38, 0.40), s.p(x + 1.3 * b, y + 0.38, 0.88), s.p(x + 1.3 * b, y + 0.74, 0.76), s.p(x + 1.3 * b, y + 0.74, 0.52)], s.d(q, 0.0, 0.0), &[[0.0; 2]; 4]);
                }
            }
        }
    }

    /// what people put on a balcony: k from .. to, its floor, how far it stands out
    pub fn auf_balkon(&self, bp: &mut Bauplatz, s: &Rahmen, k: [f32; 2], y: f32, vor: f32, nr: u32) {
        let w = |i: u32| wuerfel(self.wurf ^ nr.wrapping_mul(0xC2B2_AE35), 600 + i);
        if w(0) < 0.42 {
            blumen(bp, s, [k[0] + 0.1, k[1] - 0.1], y + 0.86, [vor - 0.05, vor + 0.16], self.wurf ^ nr);
        }
        let m = 0.5 * (k[0] + k[1]);
        match (w(1) * 8.0) as u32 {
            0 => {
                // (washing)
                for i in 0..3 {
                    let x = k[0] + 0.3 + (k[1] - k[0] - 0.6) * i as f32 / 3.0;
                    let f = [farben::WEISS, farben::BLAU, farben::ROT, farben::STOFF_HELL, farben::BEIGE][(w(4 + i) * 5.0) as usize % 5];
                    for q in [-1.0f32, 1.0] {
                        bp.wand(GLATT, Muster::Farbe(f), &[s.p(x, y + 1.2, vor - 0.15), s.p(x + 0.45, y + 1.2, vor - 0.15), s.p(x + 0.45, y + 1.85, vor - 0.15), s.p(x, y + 1.85, vor - 0.15)], s.d(0.0, 0.0, q), &[[0.0; 2]; 4]);
                    }
                }
            }
            1 => {
                bp.rohr(GLATT, farben::STAHL_HELL, s.p(m, y, 0.6 * vor), s.p(m, y + 2.0, 0.6 * vor), [0.02, 0.02], 5);
                let f = [farben::MARKISE, farben::STOFF_HELL, farben::TUER_GRUEN, farben::GELB][(w(3) * 4.0) as usize & 3];
                bp.dreh(GLATT, f, s.p(m, y + 1.85, 0.6 * vor), &[[0.85, 0.0], [0.0, 0.25]], 8);
            }
            2 => schuessel(bp, s, [k[1] - 0.35, y + 1.3, vor + 0.15]),
            3 | 4 => {
                bp.kasten(GLATT, Muster::Farbe(farben::HOLZ_HELL), s.p(m - 0.3, y + 0.05, 0.5 * vor), s.u, s.v, [0.35, 0.3], [0.55, 0.60], true);
                bp.kasten(GLATT, Muster::Farbe(farben::WEISS), s.p(m + 0.45, y + 0.05, 0.5 * vor), s.u, s.v, [0.2, 0.2], [0.0, 0.42], false);
            }
            _ => {}
        }
    }
}

/// a dish that looks up to the south, at a, y, b before the wall s
pub fn schuessel(bp: &mut Bauplatz, s: &Rahmen, [a, y, b]: [f32; 3]) {
    let o = s.p(a, y, b);
    // (z of the region runs to the south)
    let (n, u) = ([0.0f32, 0.55, 0.835], [1.0f32, 0.0, 0.0]);
    let v = [0.0f32, 0.835, -0.55];
    let e: Vec<[f32; 3]> = (0..8).map(|i| { let w = i as f32 * core::f32::consts::FRAC_PI_4; let (c, q) = (0.36 * landstrich::math::cos(w), 0.36 * landstrich::math::sin(w)); core::array::from_fn(|k| o[k] + u[k] * c + v[k] * q + 0.07 * n[k]) }).collect();
    let f = Muster::Farbe(farben::GRAU);
    for i in 0..8 {
        let (p, q) = (e[i], e[(i + 1) % 8]);
        bp.wand(GLATT, f, &[o, p, q], n, &[[0.0; 2]; 3]);
        bp.wand(GLATT, f, &[o, p, q], [-n[0], -n[1], -n[2]], &[[0.0; 2]; 3]);
    }
    let kopf: [f32; 3] = core::array::from_fn(|k| o[k] + 0.42 * n[k]);
    bp.stab(GLATT, farben::STAHL_DUNKEL, e[6], kopf, 0.025);
}

impl Dach<'_> {
    fn z(&self, k: u32) -> f32 {
        wuerfel(self.wurf ^ 0x3C3C, 700 + k)
    }

    /// windows in the slope where no dormers stand; near by an aerial, a dish, pipes, the guard against snow
    pub fn dachfenster(&self, bp: &mut Bauplatz, k: &Rahmen, quer: f32, auf: f32) {
        let t = self.t;
        if auf < 1.8 || k.a < 2.2 || self.knapp || self.art == Hausart::Schuppen || self.art == Hausart::Garage || matches!(self.fenster, Art::Stall | Art::Werk | Art::Blech | Art::Turm | Art::Ohne | Art::Kirche) {
            return;
        }
        let y = self.traufe;
        let l = super::form::wurzel(quer * quer + auf * auf);
        let nah = self.stufe == Stufe::Nah;
        for (i, s) in [1.0f32, -1.0].into_iter().enumerate() {
            // (a place on the slope: q up it, `h` over it)
            let p = |a: f32, q: f32, h: f32| k.p(a, y + auf * q + h * quer / l, s * (k.b - quer * q + h * auf / l));
            let n = k.d(0.0, quer / l, s * auf / l);
            let da = !t.hat(merkmal::GAUBEN) && !t.hat(merkmal::SOLAR) && self.z(i as u32) < 0.62;
            if da {
                let zahl = (2.0 * (k.a - 1.0) / (2.0 + 1.5 * self.z(4))) as i32;
                let (hb, q0) = (0.40f32, 0.34 + 0.14 * self.z(5));
                let q1 = q0 + 1.15 / l;
                for j in 0..zahl.min(9) {
                    if self.z(10 + j as u32 + 16 * i as u32) < 0.35 {
                        continue;
                    }
                    let a = (j as f32 + 0.5 - 0.5 * zahl as f32) * 2.0 * (k.a - 1.0) / zahl as f32;
                    let e = |x: f32, h: f32| [p(a - hb - x, q0 - x / l, h), p(a + hb + x, q0 - x / l, h), p(a + hb + x, q1 + x / l, h), p(a - hb - x, q1 + x / l, h)];
                    if nah {
                        // (a frame of sheet that stands out of the tiles)
                        bp.wand(GLATT, Muster::Farbe(farben::STAHL_DUNKEL), &e(0.07, 0.09), n, &[[0.0; 2]; 4]);
                        let (u, o) = (e(0.07, 0.0), e(0.07, 0.09));
                        for i in 0..4 {
                            let j = (i + 1) % 4;
                            let nn = [k.d(0.0, -auf / l, s * quer / l), k.d(1.0, 0.0, 0.0), k.d(0.0, auf / l, -s * quer / l), k.d(-1.0, 0.0, 0.0)][i];
                            bp.wand(GLATT, Muster::Farbe(farben::STAHL_DUNKEL), &[u[i], u[j], o[j], o[i]], nn, &[[0.0; 2]; 4]);
                        }
                        let b = Bild::raum(super::rahmen::Zelle(2, 3), [2.0 * hb, 1.15], super::raeume::LEER, super::stoffe::Bucht { tuch: None, an: false, samen: j as u8 });
                        let (li, re) = if s * k.d(0.0, 0.0, 1.0)[2] * k.d(1.0, 0.0, 0.0)[0] - s * k.d(0.0, 0.0, 1.0)[0] * k.d(1.0, 0.0, 0.0)[2] > 0.0 { (0.0, 1.0) } else { (1.0, 0.0) };
                        bp.flaeche(b.stoff(), &e(0.0, 0.10), b.normale(n), &[b.an(li, 0.0), b.an(re, 0.0), b.an(re, 1.0), b.an(li, 1.0)]);
                    } else {
                        bp.wand(GLATT, Muster::Farbe(farben::GLAS), &e(0.0, 0.08), n, &[[0.0; 2]; 4]);
                    }
                }
            }
            if nah && k.a > 3.0 && self.z(6) < 0.5 {
                // (two rails over the eaves)
                for h in [0.12f32, 0.26] {
                    bp.stab(GLATT, farben::ZINK, p(-k.a, 0.45 / l, h), p(k.a, 0.45 / l, h), 0.04);
                }
            }
        }
        if !nah {
            return;
        }
        // ---- on the ridge: an aerial of rods on a mast, or a dish; a pipe or two through the tiles
        let first = y + self.hoch;
        bp.als_koerper([0.0, 1.0, 0.0], |bp| {
            if self.z(7) < 0.34 && t.geschosse > 0 {
                let o = k.p((self.z(8) - 0.5) * 1.4 * k.a, first - 0.3, 0.0);
                let m = |h: f32| [o[0], o[1] + h, o[2]];
                bp.rohr(GLATT, farben::STAHL_HELL, o, m(2.9), [0.022, 0.018], 5);
                for (h, lang, zahl) in [(2.75f32, 1.3f32, 6), (2.0, 0.9, 4)] {
                    bp.stab(GLATT, farben::STAHL_HELL, [o[0] - 0.4, o[1] + h, o[2]], [o[0] + lang, o[1] + h, o[2]], 0.025);
                    for i in 0..zahl {
                        let (x, b) = (o[0] - 0.35 + (lang + 0.3) * i as f32 / zahl as f32, 0.42 - 0.035 * i as f32);
                        bp.stab(GLATT, farben::STAHL_HELL, [x, o[1] + h, o[2] - b], [x, o[1] + h, o[2] + b], 0.016);
                    }
                }
            } else if self.z(7) < 0.62 {
                let r = Rahmen { a: 0.0, b: 0.0, ..*k };
                let a = (self.z(8) - 0.5) * 1.3 * k.a;
                bp.rohr(GLATT, farben::STAHL_HELL, k.p(a, first - 0.4, 0.0), k.p(a, first + 0.75, 0.0), [0.025, 0.025], 5);
                schuessel(bp, &r, [a, first + 0.6, 0.1]);
            }
        });
        for i in 0..(2.0 * self.z(9) + 0.6) as u32 {
            let (a, b) = ((self.z(50 + i) - 0.5) * 1.6 * k.a, (0.25 + 0.4 * self.z(60 + i)) * k.b);
            let fuss = y + if quer < k.b { auf } else { auf * (1.0 - b / k.b) } - 0.2;
            bp.als_koerper([0.0, 1.0, 0.0], |bp| bp.rohr(GLATT, farben::ZINK, k.p(a, fuss, b), k.p(a, fuss + 0.75, b), [0.07, 0.07], 6));
        }
    }

    /// do panels for the sun stand in rows on this flat roof
    pub fn sonnenfeld(&self, a: f32, b: f32) -> bool {
        self.z(20) < 0.30 && a > 3.0 && b > 3.0
    }

    /// round a large flat roof a rail, a hatch, a ladder's hoop, beds of green or panels for the sun
    pub fn flachdach(&self, bp: &mut Bauplatz, y: f32, [a, b]: [f32; 2]) {
        let r = &self.r;
        if self.sonnenfeld(a, b) {
            super::flachdach::solar(bp, r, y, [a, b], self.stufe == Stufe::Nah);
        }
        if self.stufe != Stufe::Nah || self.knapp {
            return;
        }
        if self.z(21) < 0.4 && matches!(self.fenster, Art::Platte | Art::Zwei | Art::Band | Art::Glas | Art::Loggia) {
            for n in 0..4 {
                let w = r.seite(n);
                super::zaun::blatt(bp, &[w.p(-w.a + 0.3, y, -0.35), w.p(w.a - 0.3, y, -0.35)], 3, 2.4, 0.42, 1.35);
            }
        }
        let o = r.p(if self.sonnenfeld(a, b) { 0.86 * a } else { 0.6 * a * (self.z(22) - 0.5) }, y, 0.6 * b * (self.z(23) - 0.5));
        bp.kasten(GLATT, Muster::Farbe(farben::ZINK), o, r.u, r.v, [0.6, 0.6], [0.0, 0.55], false);
        for i in 0..3 {
            let o = r.p(1.7 * a * (self.z(24 + i) - 0.5), y, 1.7 * b * (self.z(28 + i) - 0.5));
            bp.als_koerper([0.0, 1.0, 0.0], |bp| bp.rohr(GLATT, farben::STAHL_HELL, o, [o[0], o[1] + 0.9, o[2]], [0.09, 0.09], 6));
        }
    }
}

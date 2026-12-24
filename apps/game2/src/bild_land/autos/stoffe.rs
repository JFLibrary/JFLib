// bild_land/autos/stoffe -- what the cars are made of: fourteen paints that only their colour tells apart, one picture of small fields for all else (rubber,
// plastic, chrome, lamps, cloth: each its colour, how rough, how much metal), glass; the same crumpled, scratched, burnt
//
// All of it is painted here.  The names are those of content/fahrzeuge/ziv_material.jfs.

use alloc::vec;
use alloc::vec::Vec;

use game2_core::munster::wurf;
use physics::math::clamp;

use crate::bild_land::{Stoff, Stoffbild};

/// the land's module (bild_land::STOFFE)
pub const M: u8 = 2;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Teilstoff {
    Lack,
    Teile,
    Glas,
    /// a windscreen full of cracks
    Sprung,
}

/// the paints (sRGB), how glossy and how much metal: as many of each as there are on a street: greys, black, white; a few colours.  (game2_core autos::FARBEN)
pub const LACKE: [([f64; 3], f32, f32); 14] = [
    ([0.71, 0.73, 0.74], 0.30, 0.45),
    ([0.08, 0.085, 0.09], 0.24, 0.10),
    ([0.88, 0.88, 0.86], 0.34, 0.0),
    ([0.36, 0.38, 0.40], 0.28, 0.40),
    ([0.52, 0.55, 0.57], 0.30, 0.45),
    ([0.13, 0.19, 0.31], 0.28, 0.25),
    ([0.07, 0.075, 0.085], 0.30, 0.30),
    ([0.84, 0.83, 0.79], 0.32, 0.05),
    ([0.47, 0.09, 0.08], 0.30, 0.10),
    ([0.27, 0.28, 0.29], 0.42, 0.20),
    ([0.21, 0.34, 0.47], 0.32, 0.30),
    ([0.45, 0.42, 0.36], 0.32, 0.35),
    ([0.14, 0.23, 0.18], 0.32, 0.20),
    ([0.66, 0.36, 0.13], 0.32, 0.15),
];
const N: u8 = LACKE.len() as u8;

/// a paint; `kaputt`: crumpled; burnt all are alike
pub fn lack(farbe: u8, kaputt: bool) -> Stoff {
    Stoff(M, farbe % N + if kaputt { N } else { 0 })
}
pub const TEILE: Stoff = Stoff(M, 2 * N);
pub const TEILE_KAPUTT: Stoff = Stoff(M, 2 * N + 1);
pub const GLAS: Stoff = Stoff(M, 2 * N + 2);
pub const SPRUNG: Stoff = Stoff(M, 2 * N + 3);
pub const VERBRANNT: Stoff = Stoff(M, 2 * N + 4);

pub fn stoff(t: Teilstoff, farbe: u8, kaputt: bool, verbrannt: bool) -> Stoff {
    match t {
        _ if verbrannt => VERBRANNT,
        Teilstoff::Lack => lack(farbe, kaputt),
        Teilstoff::Teile => if kaputt { TEILE_KAPUTT } else { TEILE },
        Teilstoff::Glas => GLAS,
        Teilstoff::Sprung => SPRUNG,
    }
}

/// the fields: a name, its colour (sRGB), how rough, how much metal
const FELDER: [(&str, [f64; 3], f64, f64); 27] = [
    ("ziv_schwarz", [0.115, 0.118, 0.122], 0.72, 0.0),
    ("ziv_schwarzglanz", [0.045, 0.048, 0.052], 0.14, 0.0),
    ("ziv_gummi", [0.105, 0.104, 0.102], 0.90, 0.0),
    ("ziv_felge", [0.62, 0.64, 0.65], 0.34, 0.75),
    ("ziv_stahl", [0.34, 0.34, 0.34], 0.50, 0.70),
    ("ziv_chrom", [0.78, 0.80, 0.81], 0.12, 1.0),
    ("ziv_licht", [0.86, 0.90, 0.92], 0.10, 0.25),
    ("ziv_lampe", [0.17, 0.185, 0.20], 0.12, 0.35),
    ("ziv_rot", [0.52, 0.055, 0.045], 0.14, 0.0),
    ("ziv_orange", [0.80, 0.38, 0.08], 0.18, 0.0),
    ("ziv_schild", [0.83, 0.83, 0.80], 0.55, 0.0),
    ("ziv_innen", [0.13, 0.133, 0.14], 0.85, 0.0),
    ("ziv_himmel", [0.50, 0.49, 0.46], 0.95, 0.0),
    ("ziv_sitz", [0.17, 0.175, 0.19], 0.95, 0.0),
    ("ziv_dunkel", [0.035, 0.035, 0.036], 0.95, 0.0),
    ("ziv_fuge", [0.02, 0.02, 0.021], 0.80, 0.0),
    ("ziv_weiss", [0.86, 0.86, 0.84], 0.45, 0.0),
    ("ziv_plane", [0.34, 0.42, 0.47], 0.80, 0.0),
    ("ziv_blech", [0.60, 0.62, 0.62], 0.42, 0.65),
    ("ziv_gelb", [0.80, 0.52, 0.06], 0.42, 0.0),
    ("ziv_holz", [0.52, 0.40, 0.27], 0.85, 0.0),
    ("ziv_warn", [0.70, 0.13, 0.09], 0.50, 0.0),
    // (glass from afar, crumbs of glass, bare metal, rust: the picture's own)
    ("ziv_scheibe", [0.095, 0.115, 0.125], 0.08, 0.30),
    ("kruemel", [0.70, 0.80, 0.79], 0.10, 0.10),
    ("blank", [0.58, 0.58, 0.57], 0.45, 0.80),
    ("ziv_gruen", [0.16, 0.36, 0.14], 0.42, 0.0),
    ("ziv_rotbraun", [0.42, 0.13, 0.08], 0.45, 0.0),
];
/// the picture's side in fields
const SEITE: usize = 8;

/// what a material of the scripts is in the game: what kind, which field
pub fn teilstoff(name: &str) -> (Teilstoff, usize) {
    match name {
        "ziv_lack" => (Teilstoff::Lack, 0),
        "ziv_glas" => (Teilstoff::Glas, 0),
        n => (Teilstoff::Teile, nr(n)),
    }
}

pub fn nr(name: &str) -> usize {
    FELDER.iter().position(|f| f.0 == name).unwrap_or(0)
}

/// the middle of a field
pub fn feld(n: usize) -> [f32; 2] {
    [((n % SEITE) as f32 + 0.5) / SEITE as f32, ((n / SEITE) as f32 + 0.5) / SEITE as f32]
}

/// where a place of a painted face lies in its paint's picture: along the car, how high
pub fn lack_uv(p: [f32; 3]) -> [f32; 2] {
    [0.21 * p[2] + 0.13 * p[0], 1.0 - (p[1] / 2.4).clamp(0.004, 0.996)]
}

/// noise that comes back after p squares, 0 .. 1
fn rausch(u: f64, v: f64, p: i64, samen: u64) -> f64 {
    let (x, y) = (u * p as f64, v * p as f64);
    let (i, k) = (x as i64, y as i64);
    let w = |t: f64| t * t * (3.0 - 2.0 * t);
    let (a, b) = (w(x - i as f64), w(y - k as f64));
    let q = |di: i64, dk: i64| wurf((i + di) % p, (k + dk) % p, samen);
    let o = q(0, 0) + (q(1, 0) - q(0, 0)) * a;
    let t = q(0, 1) + (q(1, 1) - q(0, 1)) * a;
    o + (t - o) * b
}

/// a paint with what months in the open left on it: road dirt low down, dust, runs; the same places are dull
fn anstrich(c: [f64; 3], rau: f32, metall: f32) -> Stoffbild {
    const S: usize = 128;
    let mut p = vec![255u8; S * S * 4];
    let mut g = vec![255u8; S * S * 4];
    let staub = [0.45, 0.425, 0.39];
    for y in 0..S {
        for x in 0..S {
            let (u, v) = ((x as f64 + 0.5) / S as f64, (y as f64 + 0.5) / S as f64);
            // (how high over the ground: m)
            let h = (1.0 - v) * 2.4;
            let k = 0.55 * rausch(u, v, 9, 911) + 0.45 * rausch(u, v, 31, 912);
            let spritz = clamp((0.62 - h) / 0.42, 0.0, 1.0);
            let schmutz = clamp(0.75 * spritz * (0.55 + 0.9 * k) + 0.10 * k + 0.06, 0.0, 0.85);
            // (rain ran down it)
            let bahn = clamp(rausch(u, 0.2 * v, 43, 913) * 1.6 - 1.0, 0.0, 1.0) * 0.10;
            let m = clamp(schmutz + bahn, 0.0, 0.9);
            let i = (y * S + x) * 4;
            for q in 0..3 {
                let f = c[q] * (0.985 + 0.03 * rausch(u, v, 5, 914));
                p[i + q] = (clamp(f + (staub[q] * (0.75 + 0.3 * k) - f) * m, 0.0, 1.0) * 255.0 + 0.5) as u8;
            }
            g[i + 1] = (clamp(rau as f64 + (0.95 - rau as f64) * (m * 1.35).min(1.0), 0.0, 1.0) * 255.0) as u8;
            g[i + 2] = (clamp(metall as f64 * (1.0 - m), 0.0, 1.0) * 255.0) as u8;
        }
    }
    let mut s = Stoffbild::bild(S, p);
    s.rau = 1.0;
    s.metall = 1.0;
    s.glanz = Some((S, g));
    s
}

/// the fields as one picture, `brand`: how they look scorched
fn tafel() -> Stoffbild {
    const F: usize = 8;
    let s = SEITE * F;
    let mut p = vec![255u8; s * s * 4];
    let mut g = vec![255u8; s * s * 4];
    for y in 0..s {
        for x in 0..s {
            let (_, c, rau, metall) = FELDER.get(y / F * SEITE + x / F).copied().unwrap_or(("", [0.1; 3], 0.8, 0.0));
            let i = (y * s + x) * 4;
            for q in 0..3 {
                p[i + q] = (c[q] * 255.0 + 0.5) as u8;
            }
            (g[i + 1], g[i + 2]) = ((rau * 255.0) as u8, (metall * 255.0) as u8);
        }
    }
    let mut b = Stoffbild::bild(s, p);
    (b.rau, b.metall, b.glanz) = (1.0, 1.0, Some((s, g)));
    b
}

/// a colour (sRGB) with an alpha as a picture of one field
fn klar(c: [u8; 3], a: u8, rau: f32) -> Stoffbild {
    let p: Vec<u8> = (0..16).flat_map(|_| [c[0], c[1], c[2], a]).collect();
    let mut s = Stoffbild::bild(4, p);
    (s.misch, s.rau, s.beidseitig) = (true, rau, true);
    s
}

/// a windscreen whose foil holds its crumbs: white, a net of cracks
fn sprung() -> Stoffbild {
    const S: usize = 128;
    let mut p = vec![255u8; S * S * 4];
    for y in 0..S {
        for x in 0..S {
            let (u, v) = ((x as f64 + 0.5) / S as f64, (y as f64 + 0.5) / S as f64);
            // (cells: the two nearest of scattered points)
            let n = 26i64;
            let (gx, gy) = (u * n as f64, v * n as f64);
            let (mut a, mut b) = (9.0f64, 9.0f64);
            for dk in -1..=1 {
                for di in -1..=1 {
                    let (i, k) = (gx as i64 + di, gy as i64 + dk);
                    let (s, t) = (i.rem_euclid(n), k.rem_euclid(n));
                    let (dx, dy) = (i as f64 + wurf(s, t, 921) - gx, k as f64 + wurf(s, t, 922) - gy);
                    let d = dx * dx + dy * dy;
                    if d < a { (b, a) = (a, d) } else if d < b { b = d }
                }
            }
            let riss = clamp(1.0 - (physics::math::sqrt(b) - physics::math::sqrt(a)) * 6.0, 0.0, 1.0);
            let i = (y * S + x) * 4;
            let w = 0.62 + 0.3 * riss + 0.06 * rausch(u, v, 9, 923);
            for (q, c) in [0.93, 0.98, 0.97].into_iter().enumerate() {
                p[i + q] = (clamp(w * c, 0.0, 1.0) * 255.0) as u8;
            }
            p[i + 3] = (clamp(0.34 + 0.55 * riss, 0.0, 1.0) * 255.0) as u8;
        }
    }
    let mut s = Stoffbild::bild(S, p);
    (s.misch, s.rau, s.beidseitig) = (true, 0.45, true);
    s
}

/// burnt out: soot, bare rust, white ash
fn verbrannt() -> Stoffbild {
    const S: usize = 256;
    let mut p = vec![255u8; S * S * 4];
    for y in 0..S {
        for x in 0..S {
            let (u, v) = ((x as f64 + 0.5) / S as f64, (y as f64 + 0.5) / S as f64);
            // (soot, where the sheet glowed a thin brown rust in fine specks, ash)
            let k = 0.30 * rausch(u, v, 5, 931) + 0.28 * rausch(u, v, 19, 932) + 0.24 * rausch(u, v, 61, 933) + 0.18 * rausch(u, v, 120, 935);
            let rost = clamp((k - 0.47) * 4.0, 0.0, 1.0) * 0.85;
            let asche = clamp((0.6 * rausch(u, v, 13, 934) + 0.4 * rausch(u, v, 70, 936) - 0.56) * 3.2, 0.0, 1.0) * 0.45;
            let c = [[0.092, 0.225, 0.40], [0.088, 0.150, 0.385], [0.085, 0.112, 0.37]];
            for q in 0..3 {
                let f = c[q][0] + (c[q][1] - c[q][0]) * rost;
                p[(y * S + x) * 4 + q] = (clamp((f + (c[q][2] - f) * asche) * (0.8 + 0.4 * k), 0.0, 1.0) * 255.0) as u8;
            }
        }
    }
    let mut s = Stoffbild::bild(S, p);
    (s.rau, s.beidseitig) = (0.92, true);
    s
}

pub fn stoffe() -> Vec<Stoffbild> {
    let mut v: Vec<Stoffbild> = LACKE.iter().map(|(c, r, m)| anstrich(*c, *r, *m)).collect();
    // (crumpled: the same colour, both its sides, duller)
    for i in 0..LACKE.len() {
        let mut s = Stoffbild::wie(i);
        (s.rau, s.metall, s.beidseitig) = (0.55, 0.08, true);
        v.push(s);
    }
    v.push(tafel());
    let mut k = Stoffbild::wie(2 * LACKE.len());
    (k.rau, k.metall, k.beidseitig) = (0.65, 0.15, true);
    v.push(k);
    v.push(klar([26, 34, 36], 118, 0.06));
    v.push(sprung());
    v.push(verbrannt());
    v
}

// bild_land/autos/stoffe -- what the cars are made of: eighteen paints, each well kept and weathered (dust, runs, scratches, rust at the sills), with three
// number plates on each; one picture for all small things (tafel.rs); grained plastic and rubber, cloth; glass; the same crumpled, burnt.  What works and what
// swims has some more: hulls (paint over antifouling, weed at the water's line), worn steel, boards, tarpaulin, what lies on a lorry
//
// All of it is painted here.  The names are those of content/fahrzeuge/ziv_material.jfs.

use alloc::vec;
use alloc::vec::Vec;

use game2_core::autos::RUEMPFE;
use game2_core::munster::wurf;
use physics::math::clamp;

use super::tafel;
use crate::bild_land::{Stoff, Stoffbild};

/// the land's module (bild_land::STOFFE)
pub const M: u8 = 2;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Teilstoff {
    Lack,
    Teile,
    /// (near by) black plastic, rubber, what is under a car: a grain that goes on over it
    Rau,
    /// (near by) the seats' cloth, the carpet
    Polster,
    Glas,
    /// (near by) the clear cover of a lamp
    Klar,
    /// a windscreen full of cracks
    Sprung,
    /// a paint that is the same on each of its kind (its number: LACKE, + N weathered)
    Fest(u8),
    /// a boat's side (its colour: game2_core autos::RUEMPFE)
    Rumpf,
    /// (near by) worn steel: shovels, tracks, forks, frames; boards; tarpaulin, sailcloth; earth and stones
    Stahl,
    Planken,
    Plane,
    Segel,
    Ladung,
    /// straw, hay: stalks across each other
    Stroh,
}

/// the paints (sRGB), how glossy and how much metal: as many of each as there are on a street: greys, black, white; a few colours.  (game2_core autos::HAEUFIG)
pub const LACKE: [([f64; 3], f32, f32); game2_core::autos::LACKE as usize] = [
    ([0.71, 0.73, 0.74], 0.22, 0.50),
    ([0.065, 0.068, 0.072], 0.14, 0.05),
    ([0.88, 0.88, 0.86], 0.20, 0.0),
    ([0.36, 0.38, 0.40], 0.20, 0.45),
    ([0.52, 0.55, 0.57], 0.22, 0.50),
    ([0.10, 0.16, 0.30], 0.18, 0.25),
    ([0.07, 0.078, 0.092], 0.17, 0.30),
    ([0.84, 0.82, 0.74], 0.22, 0.0),
    ([0.50, 0.075, 0.065], 0.17, 0.05),
    ([0.25, 0.26, 0.27], 0.26, 0.20),
    ([0.17, 0.33, 0.50], 0.20, 0.25),
    ([0.45, 0.41, 0.34], 0.22, 0.40),
    ([0.11, 0.21, 0.15], 0.20, 0.15),
    ([0.70, 0.34, 0.09], 0.20, 0.10),
    // (machines: a yellow, an orange, a red, a green)
    ([0.86, 0.55, 0.055], 0.30, 0.0),
    ([0.84, 0.30, 0.045], 0.28, 0.0),
    ([0.60, 0.055, 0.045], 0.24, 0.0),
    ([0.13, 0.36, 0.12], 0.28, 0.0),
];
const N: u8 = LACKE.len() as u8;
/// the paints with their ages: `farbe` = the colour + N * how old (0 kept, 1 weathered; game2_core autos::FARBEN)
const M2: u8 = 2 * N;

/// a paint; `kaputt`: crumpled; burnt all are alike
pub fn lack(farbe: u8, kaputt: bool) -> Stoff {
    Stoff(M, farbe % M2 + if kaputt { M2 } else { 0 })
}
pub const TEILE: Stoff = Stoff(M, 2 * M2);
pub const TEILE_KAPUTT: Stoff = Stoff(M, 2 * M2 + 1);
pub const GLAS: Stoff = Stoff(M, 2 * M2 + 2);
pub const SPRUNG: Stoff = Stoff(M, 2 * M2 + 3);
pub const VERBRANNT: Stoff = Stoff(M, 2 * M2 + 4);
pub const RAU: Stoff = Stoff(M, 2 * M2 + 5);
pub const POLSTER: Stoff = Stoff(M, 2 * M2 + 6);
pub const KLAR: Stoff = Stoff(M, 2 * M2 + 7);
/// the picture of the small things, shining by itself: a lamp that is on (whoever drives one gives a lamp's part this instead of TEILE)
pub const LEUCHTET: Stoff = Stoff(M, 2 * M2 + 8);
pub const STAHL: Stoff = Stoff(M, 2 * M2 + 9);
pub const PLANKEN: Stoff = Stoff(M, 2 * M2 + 10);
pub const PLANE: Stoff = Stoff(M, 2 * M2 + 11);
pub const SEGEL: Stoff = Stoff(M, 2 * M2 + 12);
pub const LADUNG: Stoff = Stoff(M, 2 * M2 + 13);
pub const STROH: Stoff = Stoff(M, 2 * M2 + 14);
/// the first of the hulls (game2_core autos::RUEMPFE of them)
const RUMPF: u8 = 2 * M2 + 15;
/// the panes of the car one sits in, from inside: hardly tinted
pub const GLAS_INNEN: Stoff = Stoff(M, RUMPF + RUEMPFE);
/// its gauges by night, dimmed
pub const TACHO_NACHT: Stoff = Stoff(M, RUMPF + RUEMPFE + 1);
/// (its cabin by day: the light that comes in through all its panes and off its lining is more than the sky's share a picture gives such a room)
const HELL: u8 = RUMPF + RUEMPFE + 2;

/// a material of the cabin one sits in by day (others: as they are)
pub fn hell(s: Stoff) -> Stoff {
    match s.1 {
        n if n < 2 * M2 => Stoff(M, HELL + n % M2),
        n if n == TEILE.1 || n == TEILE_KAPUTT.1 => Stoff(M, HELL + M2),
        n if n == RAU.1 => Stoff(M, HELL + M2 + 1),
        n if n == POLSTER.1 => Stoff(M, HELL + M2 + 2),
        _ => s,
    }
}

pub fn stoff(t: Teilstoff, farbe: u8, kaputt: bool, verbrannt: bool) -> Stoff {
    match t {
        _ if verbrannt => VERBRANNT,
        Teilstoff::Lack => lack(farbe, kaputt),
        Teilstoff::Teile => if kaputt { TEILE_KAPUTT } else { TEILE },
        Teilstoff::Rau => RAU,
        Teilstoff::Polster => POLSTER,
        Teilstoff::Glas => GLAS,
        Teilstoff::Klar => KLAR,
        Teilstoff::Sprung => SPRUNG,
        Teilstoff::Fest(n) => lack(n, kaputt),
        Teilstoff::Rumpf => Stoff(M, RUMPF + farbe % RUEMPFE),
        Teilstoff::Stahl => STAHL,
        Teilstoff::Planken => PLANKEN,
        Teilstoff::Plane => PLANE,
        Teilstoff::Segel => SEGEL,
        Teilstoff::Ladung => LADUNG,
        Teilstoff::Stroh => STROH,
    }
}

/// a paint by its name in the scripts ("ziv_lack_weiss"; "ziv_lack_weiss_alt": weathered)
fn fest(name: &str) -> Option<u8> {
    let n = name.strip_prefix("ziv_lack_")?;
    let (n, alt) = n.strip_suffix("_alt").map_or((n, 0), |n| (n, N));
    Some(alt + match n { "silber" => 0, "schwarz" => 1, "weiss" => 2, "grau" => 9, "blau" => 10, "beige" => 7, "gelb" => 14, "orange" => 15, "rot" => 16, "gruen" => 17, _ => return None })
}

/// what a material of the scripts is in the game: what kind, which thing of the picture.  `nah`: in a near stage that has the grained ones
pub fn teilstoff(name: &str, nah: bool) -> (Teilstoff, usize) {
    if let Some(n) = fest(name) {
        return (Teilstoff::Fest(n), 0);
    }
    match name {
        "ziv_rumpf" => (Teilstoff::Rumpf, 0),
        "ziv_rohstahl" if nah => (Teilstoff::Stahl, 0),
        "ziv_planken" if nah => (Teilstoff::Planken, 0),
        // (its boards run across the vehicle)
        "ziv_planken_quer" if nah => (Teilstoff::Planken, 1),
        "ziv_planken_quer" => (Teilstoff::Teile, nr("ziv_planken")),
        "ziv_tuch" if nah => (Teilstoff::Plane, 0),
        "ziv_segel" if nah => (Teilstoff::Segel, 0),
        "ziv_ladung" if nah => (Teilstoff::Ladung, 0),
        "ziv_stroh" if nah => (Teilstoff::Stroh, 0),
        "ziv_lack" => (Teilstoff::Lack, 0),
        "ziv_schild" => (Teilstoff::Lack, SCHILD),
        "ziv_glas" => (Teilstoff::Glas, 0),
        "ziv_klar" | "ziv_streu" => (Teilstoff::Klar, 0),
        "ziv_schwarz" | "ziv_gummi" | "ziv_innen" | "ziv_unterboden" | "ziv_leder" if nah => (Teilstoff::Rau, 0),
        "ziv_sitz" | "ziv_teppich" if nah => (Teilstoff::Polster, 0),
        n => (Teilstoff::Teile, nr(n)),
    }
}
/// (in place of a thing's number: this painted part is a plate)
pub const SCHILD: usize = usize::MAX;

/// a thing's number on the picture (an unknown one: the first plain field)
pub fn nr(name: &str) -> usize {
    tafel::nr(name).or_else(|| tafel::nr("ziv_schwarz")).unwrap_or(0)
}

/// the middle of a thing's place
pub fn feld(n: usize) -> [f32; 2] {
    tafel::mitte(n)
}

/// so high a paint's picture reaches (m); its upper edge has the plates
const LACK_HOCH: f64 = 2.90;
const SCHILDER: f64 = 0.085;

/// where a place of a painted face lies in its paint's picture: along the car, how high
/// (on a bonnet and a roof the height hardly changes: there it goes on towards the middle, so that nothing is drawn out into streaks)
pub fn lack_uv(p: [f32; 3]) -> [f32; 2] {
    let innen = ((p[1] - 0.70) / 0.25).clamp(0.0, 1.0) * 0.55 * (1.0 - p[0].abs()).max(0.0);
    let oben = (1.0 - SCHILDER) as f32 * LACK_HOCH as f32 - 0.02;
    let h = p[1] + innen;
    let h = if h > oben { 2.0 * oben - h } else { h };
    [0.21 * p[2] + 0.13 * p[0], 1.0 - h.max(0.01) / LACK_HOCH as f32]
}

/// a place of plate number `n` (0 .. 2) of a paint, (0, 0) its upper left corner
pub fn schild_uv(n: usize, q: [f32; 2]) -> [f32; 2] {
    let b = 1.0 / 3.0;
    [b * (n % 3) as f32 + 0.004 + (b - 0.008) * q[0], 0.003 + (SCHILDER as f32 - 0.011) * q[1]]
}

/// the grained ones: half a metre a picture, from the side a face looks to
pub fn rau_uv(p: [f32; 3], n: [f32; 3]) -> [f32; 2] {
    let a = n.map(f32::abs);
    let q = if a[1] >= a[0] && a[1] >= a[2] { [p[0], p[2]] } else if a[0] >= a[2] { [p[2], -p[1]] } else { [p[0], -p[1]] };
    [2.0 * q[0], 2.0 * q[1]]
}

/// a hull's picture reaches from so far below the water to so far above it, and is as broad (m)
const RUMPF_HOCH: [f32; 2] = [-1.3, 2.7];

pub fn rumpf_uv(p: [f32; 3]) -> [f32; 2] {
    let h = RUMPF_HOCH[1] - RUMPF_HOCH[0];
    [(p[2] + 0.35 * p[0]) / h, 1.0 - ((p[1] - RUMPF_HOCH[0]) / h).clamp(0.004, 0.996)]
}

/// boards: they run along a vehicle, eight to a metre, on a floor side by side, on a side one over the other
pub fn planken_uv(p: [f32; 3], n: [f32; 3], quer: bool) -> [f32; 2] {
    let a = n.map(f32::abs);
    if quer {
        return if a[1] >= a[0] && a[1] >= a[2] { [p[2], p[0]] } else if a[2] >= a[0] { [p[1], p[0]] } else { [p[1], p[2]] };
    }
    if a[1] >= a[0] && a[1] >= a[2] { [p[0], p[2]] } else if a[0] >= a[2] { [p[1], p[2]] } else { [p[1], p[0]] }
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

/// the letters and figures of a plate, 5 x 7
const ZEICHEN: [(char, [u8; 7]); 22] = [
    ('0', [14, 17, 17, 17, 17, 17, 14]), ('1', [4, 12, 4, 4, 4, 4, 14]), ('2', [14, 17, 1, 2, 4, 8, 31]), ('3', [14, 17, 1, 6, 1, 17, 14]), ('4', [2, 6, 10, 18, 31, 2, 2]),
    ('5', [31, 16, 30, 1, 1, 17, 14]), ('6', [6, 8, 16, 30, 17, 17, 14]), ('7', [31, 1, 2, 4, 8, 8, 8]), ('8', [14, 17, 17, 14, 17, 17, 14]), ('9', [14, 17, 17, 15, 1, 2, 12]),
    ('A', [14, 17, 17, 31, 17, 17, 17]), ('E', [31, 16, 16, 30, 16, 16, 31]), ('H', [17, 17, 17, 31, 17, 17, 17]), ('K', [17, 18, 20, 24, 20, 18, 17]), ('L', [16, 16, 16, 16, 16, 16, 31]),
    ('M', [17, 27, 21, 21, 17, 17, 17]), ('N', [17, 25, 21, 19, 17, 17, 17]), ('P', [30, 17, 17, 30, 16, 16, 16]), ('T', [31, 4, 4, 4, 4, 4, 4]), ('X', [17, 17, 10, 4, 10, 17, 17]),
    ('Y', [17, 17, 10, 4, 4, 4, 4]), ('Z', [31, 1, 2, 4, 8, 16, 31]),
];

/// what stands on plate `n` of paint `farbe`: no place begins like that
fn kennzeichen(farbe: usize, n: usize) -> [char; 8] {
    let w = |k: i64, m: usize| (wurf(farbe as i64 * 3 + n as i64, k, 951) * m as f64) as usize % m;
    let b = |k: i64| ZEICHEN[10 + w(k, 12)].0;
    let z = |k: i64| ZEICHEN[w(k, 10)].0;
    let erste = ZEICHEN[1 + w(5, 9)].0;
    [['X', 'Q', 'Y'][w(0, 3)], b(1), ' ', b(2), b(3), erste, z(6), z(7)].map(|c| if c == 'Q' { 'Y' } else { c })
}

/// how dark a plate is at (x, y) of its 520 x 112 mm (1 its writing)
fn schrift(t: &[char; 8], x: f64, y: f64) -> bool {
    // (each sign 38 mm broad, 75 high, a blank half of that)
    let mut o = 82.0;
    for c in t {
        let b = if *c == ' ' { 30.0 } else { 46.0 };
        if x >= o && x < o + 38.0 {
            if let Some(q) = ZEICHEN.iter().find(|q| q.0 == *c) {
                let (i, k) = ((x - o) / 38.0 * 5.0, (y - 18.5) / 75.0 * 7.0);
                return (0.0..7.0).contains(&k) && q.1[k as usize] >> (4 - (i as i32).min(4)) & 1 == 1;
            }
        }
        o += b;
    }
    false
}

/// a paint with what months in the open left on it: road dirt low down, dust, runs; the same places are dull.  `alt`: years: chalky above, scratched, rusty
/// where stones hit the sill.  Its upper edge: three plates
fn anstrich(nr: usize, alt: bool) -> Stoffbild {
    const S: usize = 512;
    let (c, rau, metall) = LACKE[nr];
    let mut p = vec![255u8; S * S * 4];
    let mut g = vec![255u8; S * S * 4];
    let staub = [0.45, 0.425, 0.39];
    let texte = [0, 1, 2].map(|n| kennzeichen(nr + if alt { LACKE.len() } else { 0 }, n));
    let je = |v: f64, a: f64, b: f64| clamp((v - a) / (b - a), 0.0, 1.0);
    for y in 0..S {
        for x in 0..S {
            let (u, v) = ((x as f64 + 0.5) / S as f64, (y as f64 + 0.5) / S as f64);
            let i = (y * S + x) * 4;
            if v < SCHILDER {
                let n = ((u * 3.0) as usize).min(2);
                let r = u * 3.0 - n as f64;
                let (a, b) = ((r - 0.012) / 0.976 * 520.0, (v - 0.003) / (SCHILDER - 0.011) * 112.0);
                let rand = a.min(520.0 - a).min(b).min(112.0 - b);
                let hell = if schrift(&texte[n], a, b) || (rand > 3.5 && rand < 6.5) { 0.05 } else { 0.86 - 0.10 * rausch(u, v, 23, 916) - if alt { 0.08 } else { 0.0 } };
                for q in 0..3 {
                    p[i + q] = (clamp(hell * [1.0, 0.995, 0.965][q], 0.0, 1.0) * 255.0) as u8;
                }
                (g[i + 1], g[i + 2]) = (130, 0);
                continue;
            }
            // (how high over the ground: m)
            let h = (1.0 - v) * LACK_HOCH;
            let k = 0.45 * rausch(u, v, 9, 911) + 0.35 * rausch(u, v, 31, 912) + 0.20 * rausch(u, v, 127, 917);
            let spritz = clamp((0.62 - h) / 0.42, 0.0, 1.0);
            let schmutz = clamp((if alt { 0.85 } else { 0.62 }) * spritz * (0.35 + 1.2 * k) + if alt { 0.16 } else { 0.07 } * k + 0.03, 0.0, 0.85);
            // (rain ran down it)
            let bahn = je(rausch(u, 0.12 * v, 61, 913), 0.70, 1.0) * if alt { 0.16 } else { 0.07 };
            let m = clamp(schmutz + bahn, 0.0, 0.9);
            // (scratches: along the car at hand's height, a few)
            let mut kratzer = 0.0;
            if alt {
                let band = rausch(u, v, 5, 918);
                let zeile = rausch(0.7 * u, v, 211, 919);
                kratzer = je(zeile, 0.93, 0.97) * je(band, 0.55, 0.75) * je(1.3 - h, 0.0, 0.3);
            }
            // (rust: from the sill upwards in blisters, some spots)
            let mut rost = 0.0;
            if alt {
                let r = 0.30 * rausch(u, v, 19, 921) + 0.38 * rausch(u, v, 53, 922) + 0.32 * rausch(u, v, 127, 924);
                rost = je(r + 0.20 * je(0.46 - h, 0.0, 0.24), 0.77, 0.83);
            }
            let kreide = if alt { 0.10 * je(h, 0.7, 1.3) * (0.5 + k) } else { 0.0 };
            for q in 0..3 {
                let mut f = c[q] * (0.985 + 0.03 * rausch(u, v, 5, 914));
                f += (0.62 - f) * kreide;
                f += ([0.66, 0.66, 0.65][q] - f) * 0.55 * kratzer;
                f += (staub[q] * (0.75 + 0.3 * k) - f) * m;
                let braun = [0.235, 0.128, 0.072][q] * (0.55 + 0.9 * rausch(u, v, 127, 923));
                p[i + q] = (clamp(f + (braun - f) * rost, 0.0, 1.0) * 255.0 + 0.5) as u8;
            }
            let matt = (m * 1.35 + kreide * 2.0 + 0.5 * kratzer).min(1.0).max(rost);
            g[i + 1] = (clamp(rau as f64 + (0.95 - rau as f64) * matt, 0.0, 1.0) * 255.0) as u8;
            g[i + 2] = (clamp(metall as f64 * (1.0 - matt), 0.0, 1.0) * 255.0) as u8;
        }
    }
    let mut s = Stoffbild::bild(S, p);
    s.rau = 1.0;
    s.metall = 1.0;
    s.glanz = Some((S, g));
    s
}

/// a picture that goes on over its edges, from a height (mm) and a colour at each place; `mm` how broad it is
fn koernung(n: usize, mm: f64, hoch: impl Fn(f64, f64) -> f64, farbe: impl Fn(f64, f64, f64) -> ([f64; 3], f64)) -> Stoffbild {
    let ort = |x: usize, y: usize| ((x as f64 + 0.5) / n as f64, (y as f64 + 0.5) / n as f64);
    let h: Vec<f64> = (0..n * n).map(|i| { let (u, v) = ort(i % n, i / n); hoch(u, v) }).collect();
    let (mut p, mut g, mut r) = (vec![255u8; n * n * 4], vec![0u8; n * n * 4], vec![255u8; n * n * 4]);
    for y in 0..n {
        for x in 0..n {
            let i = y * n + x;
            let (u, v) = ort(x, y);
            let (c, rau) = farbe(u, v, h[i]);
            for q in 0..3 {
                p[i * 4 + q] = (clamp(c[q], 0.0, 1.0) * 255.0 + 0.5) as u8;
            }
            (g[i * 4 + 1], g[i * 4 + 3]) = ((clamp(rau, 0.0, 1.0) * 255.0) as u8, 255);
            let bei = |x: usize, y: usize| h[y % n * n + x % n];
            let je = 2.0 * mm / n as f64;
            let (dx, dy) = ((bei(x + 1, y) - bei(x + n - 1, y)) / je, (bei(x, y + 1) - bei(x, y + n - 1)) / je);
            let l = physics::math::sqrt(dx * dx + dy * dy + 1.0);
            for (q, w) in [-dx / l, dy / l, 1.0 / l].into_iter().enumerate() {
                r[i * 4 + q] = (clamp(0.5 + 0.5 * w, 0.0, 1.0) * 255.0 + 0.5) as u8;
            }
        }
    }
    let mut s = Stoffbild::bild(n, p);
    (s.rau, s.metall, s.glanz, s.relief) = (1.0, 1.0, Some((n, g)), Some((n, r)));
    s
}

/// plastic, rubber: dark, a leather's grain, dust in it
fn rau() -> Stoffbild {
    koernung(256, 500.0, |u, v| 0.9 * rausch(u, v, 97, 961) + 0.5 * rausch(u, v, 53, 962), |u, v, h| {
        let staub = 0.10 * rausch(u, v, 5, 963) * rausch(u, v, 23, 964) + 0.03 * (h - 0.7);
        ([0.225 + staub, 0.227 + 0.96 * staub, 0.231 + 0.88 * staub], 0.78 + 0.14 * rausch(u, v, 11, 965))
    })
}

/// cloth: woven, grey, worn
fn polster() -> Stoffbild {
    koernung(256, 500.0, |u, v| {
        let (a, b) = ((u * 64.0) as i64, (v * 64.0) as i64);
        let (x, y) = (u * 64.0 - a as f64 - 0.5, v * 64.0 - b as f64 - 0.5);
        1.1 * if (a + b) % 2 == 0 { 1.0 - 4.0 * x * x } else { 1.0 - 4.0 * y * y }
    }, |u, v, h| {
        let k = 0.82 + 0.16 * h + 0.22 * (rausch(u, v, 7, 971) - 0.5);
        ([0.330 * k, 0.338 * k, 0.356 * k], 0.96)
    })
}

/// noise that is `lang` times as long as broad, comes back after p squares across
fn maser(u: f64, v: f64, p: i64, lang: i64, samen: u64) -> f64 {
    let q = (p / lang).max(1);
    let (x, y) = (u * p as f64, v * q as f64);
    let (i, k) = (x as i64, y as i64);
    let w = |t: f64| t * t * (3.0 - 2.0 * t);
    let (a, b) = (w(x - i as f64), w(y - k as f64));
    let z = |di: i64, dk: i64| wurf((i + di) % p, (k + dk) % q, samen);
    let o = z(0, 0) + (z(1, 0) - z(0, 0)) * a;
    let t = z(0, 1) + (z(1, 1) - z(0, 1)) * a;
    o + (t - o) * b
}

fn je(v: f64, a: f64, b: f64) -> f64 {
    clamp((v - a) / (b - a), 0.0, 1.0)
}
fn misch(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

/// steel that is worked with: bright where it rubs, brown in between, scratched one way, dented (a metre a picture)
fn stahl() -> Stoffbild {
    let rost = |u: f64, v: f64| 0.34 * rausch(u, v, 7, 1011) + 0.33 * rausch(u, v, 23, 1012) + 0.33 * rausch(u, v, 97, 1013);
    let mut s = koernung(512, 1000.0, |u, v| 2.2 * rausch(u, v, 11, 1014) + 0.8 * je(rost(u, v), 0.45, 0.62) * rausch(u, v, 211, 1015) + 0.25 * maser(u, v, 256, 32, 1016), |u, v, _| {
        let r = je(rost(u, v), 0.55, 0.70);
        let kratz = je(maser(u, v, 190, 24, 1017), 0.80, 0.95);
        let blank = 0.185 + 0.07 * rausch(u, v, 5, 1018) + 0.16 * kratz * (1.0 - r);
        let braun = 0.55 + 0.8 * rausch(u, v, 61, 1019);
        let c = misch([blank, 0.985 * blank, 0.96 * blank], [0.235 * braun, 0.120 * braun, 0.062 * braun], 0.85 * r);
        (c, 0.52 - 0.14 * kratz + 0.36 * r)
    });
    if let Some((n, g)) = &mut s.glanz {
        for y in 0..*n {
            for x in 0..*n {
                let (u, v) = ((x as f64 + 0.5) / *n as f64, (y as f64 + 0.5) / *n as f64);
                g[(y * *n + x) * 4 + 2] = (150.0 * (1.0 - je(rost(u, v), 0.55, 0.70))) as u8;
            }
        }
    }
    s
}

/// boards that lie outdoors: eight to a metre (across: u), each its own tone, their grain, nails, dirt in the joints
fn planken() -> Stoffbild {
    let fuge = |u: f64| { let q = u * 8.0 - (u * 8.0) as i64 as f64; q.min(1.0 - q) * 125.0 };
    koernung(512, 1000.0, |u, v| { let f = fuge(u); 3.6 * je(f, 0.6, 3.2) + 0.55 * maser(u, v, 160, 20, 1031) + 0.8 * maser(u, v, 48, 16, 1032) }, |u, v, _| {
        let b = (u * 8.0) as i64 % 8;
        // (a board ends somewhere along it)
        let ende = wurf(b, 3, 1036);
        let stoss = { let d = (v - ende).abs(); d.min(1.0 - d) * 1000.0 };
        let t = wurf(b, if v < ende { 1 } else { 2 }, 1033);
        let k = 0.75 * maser(u, v, 160, 20, 1031) + 0.5 * maser(u, v, 40, 10, 1034);
        let hell = 0.84 + 0.26 * t + 0.42 * (k - 0.6);
        let grau = je(rausch(u, v, 5, 1035), 0.30, 0.75);
        let c = misch([0.44 * hell, 0.315 * hell, 0.20 * hell], [0.41 * hell, 0.385 * hell, 0.345 * hell], 0.75 * grau);
        let dunkel = 1.0 - 0.78 * (1.0 - je(fuge(u), 0.8, 4.0)).max(1.0 - je(stoss, 1.0, 3.5));
        (c.map(|q| q * dunkel), 0.82 + 0.1 * grau)
    })
}

/// tarpaulin: a fine weave, soft folds, dirt where water stood
fn plane(c: [f64; 3], dreck: f64) -> Stoffbild {
    koernung(256, 800.0, |u, v| {
        let (x, y) = (u * 128.0, v * 128.0);
        let w = |t: f64| { let q = t - t as i64 as f64 - 0.5; 1.0 - 4.0 * q * q };
        7.0 * rausch(u, v, 5, 1041) + 4.0 * maser(u, v, 24, 6, 1042) + 0.22 * if (x as i64 + y as i64) % 2 == 0 { w(x) } else { w(y) }
    }, |u, v, _| {
        let d = dreck * (0.6 * je(rausch(u, v, 6, 1043), 0.45, 0.9) + 0.5 * je(rausch(u, v, 29, 1044), 0.6, 1.0));
        let k = 0.93 + 0.12 * rausch(u, v, 11, 1045);
        (misch(c.map(|q| q * k), [0.30, 0.275, 0.235], d), 0.62 + 0.2 * d)
    })
}

/// earth and stones: what lies in a skip, on a lorry, in a shovel
fn ladung() -> Stoffbild {
    // (stones: the nearest of scattered points, each its own size)
    let stein = |u: f64, v: f64, n: i64, s: u64| {
        let (x, y) = (u * n as f64, v * n as f64);
        let mut best = (9.0f64, 0i64, 0i64);
        for dk in -1..=1 {
            for di in -1..=1 {
                let (i, k) = ((x as i64 + di).rem_euclid(n), (y as i64 + dk).rem_euclid(n));
                let (dx, dy) = ((x as i64 + di) as f64 + wurf(i, k, s) - x, (y as i64 + dk) as f64 + wurf(i, k, s + 1) - y);
                let r = 0.35 + 0.45 * wurf(i, k, s + 2);
                let d = physics::math::sqrt(dx * dx + dy * dy) / r;
                if d < best.0 { best = (d, i, k) }
            }
        }
        best
    };
    koernung(512, 1200.0, |u, v| { let (a, b) = (stein(u, v, 14, 1051), stein(u, v, 41, 1055)); 38.0 * (1.0 - a.0 * a.0).max(0.0) + 12.0 * (1.0 - b.0 * b.0).max(0.0) + 5.0 * rausch(u, v, 61, 1059) }, |u, v, h| {
        let (a, b) = (stein(u, v, 14, 1051), stein(u, v, 41, 1055));
        let g = if a.0 < 1.0 { Some(wurf(a.1, a.2, 1061)) } else if b.0 < 1.0 { Some(wurf(b.1, b.2, 1062)) } else { None };
        let erde = [0.255, 0.205, 0.150].map(|q| q * (0.75 + 0.5 * rausch(u, v, 97, 1063)));
        let c = g.map_or(erde, |g| misch([0.36 + 0.16 * g, 0.345 + 0.145 * g, 0.315 + 0.125 * g], erde, 0.25 + 0.3 * rausch(u, v, 23, 1064)));
        (c.map(|q| q * (0.72 + 0.008 * h)), 0.94)
    })
}

/// straw: stalks 6 mm thick and up to a hand long, lying in layers across each other, mostly along u (a press lays them so)
fn stroh() -> Stoffbild {
    // (the topmost stalk over a place: how high it lies there, which one it is)
    let halm = |u: f64, v: f64| {
        let mut best = (0.0f64, 0.0f64);
        for lage in 0..3i64 {
            let n = 22 + 5 * lage;
            let (x, y) = (u * n as f64, v * n as f64);
            for q in 0..25i64 {
                let (i, k) = (x as i64 + q % 5 - 2, y as i64 + q / 5 - 2);
                let (a, b) = (i.rem_euclid(n), k.rem_euclid(n));
                let (dx, dy) = (x - i as f64 - wurf(a, b, 1071 + lage as u64), y - k as f64 - wurf(a, b, 1075 + lage as u64));
                let w = (wurf(a, b, 1079 + lage as u64) - 0.5) * if wurf(a, b, 1083) < 0.75 { 1.1 } else { 3.0 };
                let (c, s) = (physics::math::cos(w), physics::math::sin(w));
                let (l, quer) = (dx * c + dy * s, dy * c - dx * s);
                let (halb, dick) = (0.9 + 0.9 * wurf(a, b, 1087 + lage as u64), 0.10 + 0.05 * wurf(a, b, 1091));
                let t = (quer / dick).abs();
                if l.abs() < halb && t < 1.0 {
                    let h = 2.0 + 3.0 * lage as f64 + 2.5 * wurf(a, b, 1095 + lage as u64) + 2.6 * physics::math::sqrt(1.0 - t * t);
                    if h > best.0 { best = (h, wurf(a, b, 1099 + lage as u64)) }
                }
            }
        }
        best
    };
    koernung(512, 1000.0, |u, v| 0.8 * halm(u, v).0, |u, v, h| {
        let g = halm(u, v).1;
        let c = misch([0.46, 0.355, 0.175], [0.70, 0.58, 0.335], g);
        let grau = 0.35 * je(rausch(u, v, 6, 1103), 0.4, 0.9);
        (misch(c, [0.42, 0.385, 0.30], grau).map(|q| q * (0.42 + 0.075 * h).min(1.05)), 0.9)
    })
}

/// a boat's side over and under the water's line: paint or varnish above, a line, below it antifouling with weed; streaks from where water runs off
fn rumpf(nr: usize) -> Stoffbild {
    const S: usize = 512;
    // (its paint, its bottom's, the line's; what it is made of: 0 plastic, 1 steel, 2 wood)
    let (c, unten, linie, art) = [
        ([0.87, 0.87, 0.84], [0.055, 0.10, 0.19], Some([0.09, 0.15, 0.31]), 0),
        ([0.055, 0.105, 0.215], [0.27, 0.070, 0.050], Some([0.82, 0.82, 0.79]), 0),
        ([0.050, 0.053, 0.058], [0.25, 0.068, 0.048], None, 1),
        ([0.075, 0.215, 0.140], [0.25, 0.068, 0.048], Some([0.80, 0.79, 0.74]), 1),
        ([0.42, 0.060, 0.050], [0.055, 0.057, 0.062], Some([0.82, 0.81, 0.77]), 1),
        ([0.36, 0.195, 0.090], [0.20, 0.115, 0.065], None, 2),
        ([0.125, 0.092, 0.066], [0.085, 0.066, 0.050], None, 2),
        ([0.56, 0.585, 0.60], [0.25, 0.068, 0.048], Some([0.055, 0.10, 0.20]), 1),
    ][nr];
    let hoch = (RUMPF_HOCH[1] - RUMPF_HOCH[0]) as f64;
    // (steel: plates 1.6 m high, 2 m long, welded; dents between the frames)
    let naht = |u: f64, h: f64| {
        let q = |v: f64, m: f64| { let t = (v + 100.0 * m) / m; let t = t - t as i64 as f64; t.min(1.0 - t) * m };
        q(h - 0.62, 1.6).min(q(u * hoch, 2.0))
    };
    let bewuchs = |u: f64, h: f64| {
        let zacke = 0.10 * rausch(u, 0.3, 37, 1071) + 0.07 * rausch(u, 0.7, 127, 1072);
        je(h, -0.95, -0.12) * (1.0 - je(h, 0.02 + zacke - 0.04, 0.05 + zacke))
    };
    let mut s = koernung(S, 1000.0 * hoch, |u, v| {
        let h = RUMPF_HOCH[1] as f64 - v * hoch;
        let algen = 5.0 * bewuchs(u, h) * rausch(u, v, 211, 1073);
        algen + match art {
            1 => 9.0 * rausch(u, v, 8, 1074) + 5.0 * (1.0 - je(naht(u, h), 0.004, 0.018)),
            2 => 0.9 * maser(v, u, 256, 32, 1075),
            _ => 1.5 * rausch(u, v, 5, 1076),
        }
    }, |u, v, _| {
        let h = RUMPF_HOCH[1] as f64 - v * hoch;
        let fein = rausch(u, v, 97, 1077);
        let mut f = c;
        let mut rau = [0.16, 0.38, 0.34][art];
        if art == 2 {
            let m = 0.6 * maser(v, u, 256, 32, 1075) + 0.4 * maser(v, u, 96, 24, 1078);
            f = c.map(|q| q * (0.62 + 0.72 * m));
        }
        // (dull, dusty towards the water; what runs down from the deck)
        let bahn = je(rausch(u, 0.10 * v, 53, 1079), 0.62, 1.0) * je(rausch(u, v, 9, 1080), 0.25, 0.8);
        let matt = 0.10 + 0.22 * je(0.75 - h, 0.0, 0.7) * (0.4 + fein) + 0.30 * bahn;
        f = misch(f, [0.40, 0.385, 0.345], if art == 2 { 0.35 } else { 0.62 } * matt * if nr == 0 { 0.8 } else { 0.55 });
        rau += 0.45 * matt;
        if art == 1 {
            // (rust: along the seams, where chains and stones rubbed, running down)
            let r = 0.45 * rausch(u, v, 29, 1081) + 0.55 * rausch(u, v, 113, 1082) + 0.16 * (1.0 - je(naht(u, h), 0.01, 0.06)) + 0.20 * bahn;
            let r = je(r, 0.775, 0.88);
            f = misch(f, [0.27, 0.135, 0.065].map(|q| q * (0.7 + 0.7 * fein)), r);
            rau = rau.max(0.9 * r);
        }
        // (rubbed where fenders hang)
        let scheuer = je(maser(v, u, 200, 25, 1083), 0.86, 0.97) * je(rausch(u, v, 7, 1084), 0.5, 0.8) * je(h, 0.2, 0.35) * (1.0 - je(h, 1.0, 1.3));
        f = misch(f, if nr == 0 { [0.35, 0.35, 0.34] } else { [0.50, 0.49, 0.46] }, 0.5 * scheuer);
        if let Some(l) = linie {
            if h > 0.085 && h < 0.145 { f = misch(l, [0.42, 0.40, 0.34], 0.35 * fein + 0.2 * bahn) }
        }
        if h < 0.085 {
            f = unten.map(|q| q * (0.75 + 0.5 * rausch(u, v, 31, 1085)));
            f = misch(f, [0.30, 0.28, 0.22], 0.25 * fein);
            rau = 0.85;
        }
        let a = bewuchs(u, h) * je(0.55 * rausch(u, v, 41, 1086) + 0.45 * rausch(u, v, 127, 1087), 0.18, 0.55);
        f = misch(f, [0.115, 0.135, 0.050].map(|q| q * (0.55 + 0.9 * fein)), 0.88 * a);
        // (the scum's edge just over the water)
        f = misch(f, [0.36, 0.32, 0.20], 0.55 * (1.0 - je((h - 0.07 - 0.05 * fein).abs(), 0.0, 0.04)));
        (f, rau.max(0.7 * a).min(0.97))
    });
    s.beidseitig = false;
    s
}

/// the picture of the small things
fn kleines() -> Stoffbild {
    let [p, g, r] = tafel::malen();
    let mut b = Stoffbild::bild(tafel::SEITE, p);
    (b.rau, b.metall, b.glanz, b.relief) = (1.0, 1.0, Some((tafel::SEITE, g)), Some((tafel::SEITE, r)));
    b
}

/// a colour (sRGB) with an alpha as a picture of one field
fn klar(c: [u8; 3], a: u8, rau: f32) -> Stoffbild {
    let p: Vec<u8> = (0..16).flat_map(|_| [c[0], c[1], c[2], a]).collect();
    let mut s = Stoffbild::bild(4, p);
    (s.misch, s.rau, s.beidseitig) = (true, rau, true);
    s
}

/// how much of a pane one picture of its cracks covers (m)
const SPRUNG_WEIT: f32 = 1.7;

/// where the picture of the cracks lies on a pane (its corners as they were before it bent): across it and along its slope, the blow before the driver
pub fn sprung_uv(p: &[[f32; 3]]) -> Vec<[f32; 2]> {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for q in p {
        for k in 0..3 {
            (lo[k], hi[k]) = (lo[k].min(q[k]), hi[k].max(q[k]));
        }
    }
    let (hoch, tief) = (hi[1] - lo[1], hi[2] - lo[2]);
    let lang = physics::math::sqrt((hoch * hoch + tief * tief) as f64) as f32;
    let auf = lang / hoch.max(0.05) / SPRUNG_WEIT;
    p.iter().map(|q| [0.5 + (q[0] - 0.22 * lo[0] - 0.78 * hi[0] + 0.12 * (hi[0] - lo[0])) / SPRUNG_WEIT, 0.5 - (q[1] - 0.45 * lo[1] - 0.55 * hi[1]) * auf]).collect()
}

/// a windscreen that was hit: rays from the blow, rings of short straight cracks between them, crumbs where it struck, and a few long cracks to the edges.
/// The rest is glass as it was
fn sprung() -> Stoffbild {
    use physics::math::{atan2, cos, sin, sqrt};
    const S: usize = 512;
    const STRAHLEN: usize = 23;
    const RINGE: usize = 9;
    let tau = 2.0 * core::f64::consts::PI;
    // (each ray: its angle and how far it goes; where each ring crosses it)
    let ray: Vec<(f64, f64)> = (0..STRAHLEN).map(|i| ((i as f64 + 0.75 * (wurf(i as i64, 0, 921) - 0.5)) / STRAHLEN as f64 * tau, 0.16 + 0.33 * wurf(i as i64, 1, 922))).collect();
    let ring: Vec<[f64; STRAHLEN]> = (0..RINGE).map(|k| core::array::from_fn(|i| 0.016 * (0..k).fold(1.0, |a, _| a * 1.46) * (0.86 + 0.28 * wurf(i as i64, 7 + k as i64, 923)))).collect();
    // (the long ones: a start, a direction; each bends a little)
    let lang: Vec<[f64; 4]> = (0..4).map(|k| {
        let w = (0.12 + 0.25 * k as f64 + 0.10 * wurf(k, 3, 924)) * tau;
        [0.05 * cos(w), 0.05 * sin(w), cos(w), sin(w)]
    }).collect();
    let strich = |weg: f64, breit: f64| clamp(1.35 - weg * S as f64 / breit, 0.0, 1.0);
    let mut p = vec![255u8; S * S * 4];
    for y in 0..S {
        for x in 0..S {
            let (u, v) = ((x as f64 + 0.5) / S as f64 - 0.5, (y as f64 + 0.5) / S as f64 - 0.5);
            let r = sqrt(u * u + v * v);
            let (gu, gv) = (u + 0.5, v + 0.5);
            // (crooked: the angle wavers with the way out)
            let w = atan2(v, u) + 0.10 * (rausch(gu, gv, 9, 925) - 0.5);
            let mut riss = 0.0f64;
            for (i, &(a, weit)) in ray.iter().enumerate() {
                let mut d = w - a;
                d -= if d > 0.5 * tau { tau } else if d < -0.5 * tau { -tau } else { 0.0 };
                if d.abs() < 1.2 && r < weit {
                    let mut q = strich((r * sin(d)).abs(), 0.9 + 0.5 * wurf(i as i64, 2, 926));
                    q *= clamp((weit - r) * 14.0, 0.0, 1.0) * (0.75 + 0.25 * wurf(i as i64, 3, 926));
                    riss = riss.max(q);
                }
            }
            // ---- the rings, sector by sector
            if r < 0.42 {
                let i = (0..STRAHLEN).find(|&i| {
                    let (a, mut b, mut q) = (ray[i].0, ray[(i + 1) % STRAHLEN].0, w);
                    if b < a { b += tau }
                    while q < a { q += tau }
                    while q >= a + tau { q -= tau }
                    q < b
                }).unwrap_or(0);
                let n = (i + 1) % STRAHLEN;
                for (k, z) in ring.iter().enumerate() {
                    // (the farther out the fewer)
                    if wurf(i as i64, 40 + k as i64, 927) < 0.10 + 0.085 * k as f64 {
                        continue;
                    }
                    let (a, b) = ((z[i] * cos(ray[i].0), z[i] * sin(ray[i].0)), (z[n] * cos(ray[n].0), z[n] * sin(ray[n].0)));
                    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                    let t = clamp(((u - a.0) * dx + (v - a.1) * dy) / (dx * dx + dy * dy).max(1e-9), 0.0, 1.0);
                    let (ex, ey) = (u - a.0 - t * dx, v - a.1 - t * dy);
                    riss = riss.max(strich(sqrt(ex * ex + ey * ey), 0.95) * (0.9 - 0.05 * k as f64));
                }
            }
            for (k, l) in lang.iter().enumerate() {
                let t = (u - l[0]) * l[2] + (v - l[1]) * l[3];
                if t > 0.0 {
                    let quer = -(u - l[0]) * l[3] + (v - l[1]) * l[2] + 0.055 * (rausch(gu, gv, 5, 930 + k as u64) - 0.5) + 0.012 * (rausch(gu, gv, 37, 940 + k as u64) - 0.5);
                    riss = riss.max(0.85 * strich(quer.abs(), 1.1));
                }
            }
            // ---- crumbs where it struck, dust on the glass about them
            let krume = clamp(1.0 - r / 0.034, 0.0, 1.0) * (0.5 + 0.9 * rausch(gu, gv, 151, 928));
            let hauch = 0.30 * clamp(1.0 - r / 0.15, 0.0, 1.0) * (0.4 + 0.8 * rausch(gu, gv, 61, 929));
            let weiss = clamp(riss + krume.max(hauch) * (1.0 - riss), 0.0, 1.0);
            let i = (y * S + x) * 4;
            for (q, (glas, c)) in [(26.0, 226.0), (34.0, 238.0), (36.0, 236.0)].into_iter().enumerate() {
                p[i + q] = (glas + (c - glas) * weiss) as u8;
            }
            p[i + 3] = (52.0 + 178.0 * weiss) as u8;
        }
    }
    let mut s = Stoffbild::bild(S, p);
    (s.misch, s.rau, s.beidseitig) = (true, 0.22, true);
    s
}

/// burnt out: the paint gone to soot, blisters and white ash, the bare metal below it rusty within days, brighter where the fire was hottest
fn verbrannt() -> Stoffbild {
    let feld = |u: f64, v: f64| 0.26 * rausch(u, v, 5, 931) + 0.26 * rausch(u, v, 17, 932) + 0.26 * rausch(u, v, 53, 933) + 0.22 * rausch(u, v, 127, 935);
    let mut s = koernung(512, 1600.0, |u, v| {
        // (scales: the paint's edge stands up)
        let k = feld(u, v);
        2.4 * clamp((k - 0.47) * 14.0, 0.0, 1.0) + 1.2 * rausch(u, v, 211, 937)
    }, |u, v, h| {
        let k = feld(u, v);
        let rost = clamp((0.53 - k) * 5.0, 0.0, 1.0);
        let asche = clamp((0.55 * rausch(u, v, 11, 934) + 0.45 * rausch(u, v, 83, 936) - 0.55) * 3.4, 0.0, 1.0) * 0.55;
        let hell = 0.55 + 0.75 * rausch(u, v, 97, 938);
        let mut c = [0.0; 3];
        for q in 0..3 {
            let russ = [0.078, 0.076, 0.075][q];
            let braun = [0.360, 0.185, 0.092][q] * hell;
            let f = russ + (braun - russ) * rost;
            c[q] = f + ([0.46, 0.45, 0.435][q] - f) * asche * (0.4 + 0.6 * h / 3.6);
        }
        (c, 0.94)
    });
    (s.metall, s.beidseitig) = (0.0, true);
    s
}

pub fn stoffe() -> Vec<Stoffbild> {
    let mut v: Vec<Stoffbild> = [false, true].into_iter().flat_map(|alt| (0..LACKE.len()).map(move |n| anstrich(n, alt))).collect();
    // (crumpled: the same colour, both its sides, duller)
    for i in 0..2 * LACKE.len() {
        let mut s = Stoffbild::wie(i);
        (s.rau, s.metall, s.beidseitig) = (0.55, 0.08, true);
        v.push(s);
    }
    let teile = v.len();
    v.push(kleines());
    let mut k = Stoffbild::wie(teile);
    (k.rau, k.metall, k.beidseitig) = (0.65, 0.15, true);
    v.push(k);
    v.push(klar([26, 34, 36], 118, 0.06));
    v.push(sprung());
    v.push(verbrannt());
    for mut s in [rau(), polster()] {
        s.beidseitig = true;
        v.push(s);
    }
    v.push(klar([205, 214, 218], 34, 0.04));
    let mut l = Stoffbild::wie(teile);
    (l.rau, l.leuchtet) = (0.4, [LEUCHTKRAFT; 3]);
    v.push(l);
    for mut s in [stahl(), planken(), plane([0.135, 0.215, 0.275], 0.55), plane([0.74, 0.72, 0.66], 0.45), ladung(), stroh()] {
        s.beidseitig = true;
        v.push(s);
    }
    v.extend((0..RUEMPFE as usize).map(rumpf));
    v.push(klar([70, 84, 86], 16, 0.05));
    let mut l = Stoffbild::wie(teile);
    (l.rau, l.leuchtet) = (0.4, [TACHO; 3]);
    v.push(l);
    // (black paint shines as little as it is bright, and a machine's posts fill half of what its driver sees)
    let schwarz = fest("ziv_lack_schwarz").map_or(usize::MAX, |n| (n % N) as usize);
    let anstriche = (0..M2 as usize).map(|n| (n, 0.45, if n % N as usize == schwarz { SCHWARZ_INNEN } else { AUFGEHELLT[0] }));
    for (n, rau, k) in anstriche.chain([(teile, 0.75, AUFGEHELLT[1]), (RAU.1 as usize, 0.85, AUFGEHELLT[2]), (POLSTER.1 as usize, 0.95, AUFGEHELLT[2])]) {
        let mut s = Stoffbild::wie(n);
        (s.rau, s.leuchtet, s.beidseitig) = (rau, [k; 3], true);
        v.push(s);
    }
    v
}
/// how bright a lamp that is on shines (linear, before the exposure)
const LEUCHTKRAFT: f32 = 6.0;
/// ... the gauges by night; how much light is added in a cabin by day: its paint, its small things, its plastic and cloth
const TACHO: f32 = 0.55;
const AUFGEHELLT: [f32; 3] = [0.20, 0.34, 0.55];
/// ... black paint
const SCHWARZ_INNEN: f32 = 6.5;

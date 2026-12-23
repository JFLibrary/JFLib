// bild_land/wege/stoffe -- what ways are made of, all of it painted here
//
//   a road's picture lies across all of its width (u from its right edge to its left) and runs along it (v, LANG metres a repeat): the paint is in it,
//   so that it stays calm far away; where roads meet lies the plain asphalt of ASPHALT over the land, with its own lines as faces of WEISS

use alloc::vec::Vec;

use game2_core::munster::{stufe, wurf};
use physics::math::{clamp, sincos, sqrt};

use super::floor;
use crate::bild_land::{Stoff, Stoffbild};

const M: u8 = 1;
pub const HAUPT: Stoff = Stoff(M, 0);
pub const HAUPT_DURCH: Stoff = Stoff(M, 1);
pub const NEBEN_RAND: Stoff = Stoff(M, 2);
pub const NEBEN_MITTE: Stoff = Stoff(M, 3);
pub const AUTOBAHN: Stoff = Stoff(M, 4);
pub const RAMPE: Stoff = Stoff(M, 5);
pub const WEG: Stoff = Stoff(M, 6);
pub const SPUR: Stoff = Stoff(M, 7);
pub const WALDWEG: Stoff = Stoff(M, 8);
pub const ASPHALT: Stoff = Stoff(M, 9);
pub const STRICH: Stoff = Stoff(M, 10);
pub const PFLASTER: Stoff = Stoff(M, 11);
pub const KOPFSTEIN: Stoff = Stoff(M, 12);
pub const PLATTEN: Stoff = Stoff(M, 13);
pub const KIES: Stoff = Stoff(M, 14);
pub const ERDE: Stoff = Stoff(M, 15);
pub const BORD: Stoff = Stoff(M, 16);
pub const BANKETT: Stoff = Stoff(M, 17);
pub const WEISS: Stoff = Stoff(M, 18);
pub const GLEIS: Stoff = Stoff(M, 19);
pub const BETON: Stoff = Stoff(M, 20);
pub const RISSE: Stoff = Stoff(M, 21);
pub const FLICKEN: Stoff = Stoff(M, 22);
pub const PFUETZE: Stoff = Stoff(M, 23);
/// the tracks with their own grass: over the fields' pictures
pub const SPUR_FERN: Stoff = Stoff(M, 24);
pub const WALDWEG_FERN: Stoff = Stoff(M, 25);
// ---- what is built
pub const STEIN: Stoff = Stoff(M, 26);
/// the dressed stones round an arch
pub const STEINRING: Stoff = Stoff(M, 27);
pub const BOHLEN: Stoff = Stoff(M, 28);
pub const HOLZ: Stoff = Stoff(M, 29);
pub const HOLZWAND: Stoff = Stoff(M, 30);
/// concrete where it broke
pub const BRUCH: Stoff = Stoff(M, 31);
pub const STAHL: Stoff = Stoff(M, 32);
pub const STAHL_GRUEN: Stoff = Stoff(M, 33);
pub const STAHL_GRAU: Stoff = Stoff(M, 34);
pub const STAHL_BLAU: Stoff = Stoff(M, 35);
pub const STAHL_ROST: Stoff = Stoff(M, 36);
pub const SEIL: Stoff = Stoff(M, 37);
pub const ROST: Stoff = Stoff(M, 38);
pub const ROTWEISS: Stoff = Stoff(M, 39);
pub const GELB: Stoff = Stoff(M, 40);
pub const SCHILDER: Stoff = Stoff(M, 41);
pub const SCHILDER_HINTEN: Stoff = Stoff(M, 42);
/// rails of steel: worn bright on top
pub const SCHIENE: Stoff = Stoff(M, 43);
pub const SCHWELLE: Stoff = Stoff(M, 44);
pub const SCHOTTER: Stoff = Stoff(M, 45);
/// a lamp that shines
pub const LICHT: Stoff = Stoff(M, 46);
pub const LEITPFOSTEN: Stoff = Stoff(M, 47);
pub const FELS: Stoff = Stoff(M, 48);
pub const KERAMIK: Stoff = Stoff(M, 49);
pub const DRAHT: Stoff = Stoff(M, 50);
pub const SCHWARZ: Stoff = Stoff(M, 51);
pub const ROT: Stoff = Stoff(M, 52);
pub const LAMPE_ROT: Stoff = Stoff(M, 53);
pub const LAMPE_GRUEN: Stoff = Stoff(M, 54);
// ---- inside a tunnel: what light there is lies in the pictures (a lamp's repeat along it)
pub const TUNNELWAND: Stoff = Stoff(M, 55);
pub const TUNNELSTEIN: Stoff = Stoff(M, 56);
pub const TUNNELBETON: Stoff = Stoff(M, 57);
pub const TUNNEL_AUTOBAHN: Stoff = Stoff(M, 58);
pub const TUNNEL_HAUPT: Stoff = Stoff(M, 59);
pub const TUNNEL_NEBEN: Stoff = Stoff(M, 60);
pub const TUNNEL_GLEIS: Stoff = Stoff(M, 61);

/// metres along a road its picture covers (a whole number of the paint's dashes)
pub fn lang(s: Stoff) -> f64 {
    match s {
        AUTOBAHN | TUNNEL_AUTOBAHN => 36.0,
        STRICH => 18.0,
        WEG | SPUR | WALDWEG => 16.0,
        PLATTEN | PFLASTER => 6.0,
        KOPFSTEIN => 4.0,
        GLEIS | TUNNEL_GLEIS => 4.8,
        BORD => 4.0,
        _ => 24.0,
    }
}

/// metres a picture that lies over the land covers
pub fn weite(s: Stoff) -> f64 {
    match s {
        PFLASTER => 6.0,
        KOPFSTEIN => 4.0,
        PLATTEN => 5.0,
        BETON => 6.0,
        _ => 10.0,
    }
}

/// noise that comes back after p squares, -0.5 .. 0.5; its squares may be longer one way
pub fn fleck(u: f64, v: f64, p: [i64; 2], samen: u64) -> f64 {
    let (x, y) = (u * p[0] as f64, v * p[1] as f64);
    let (i, k) = (floor(x) as i64, floor(y) as i64);
    let w = |t: f64| t * t * (3.0 - 2.0 * t);
    let (a, b) = (w(x - i as f64), w(y - k as f64));
    let q = |di: i64, dk: i64| wurf((i + di).rem_euclid(p[0]), (k + dk).rem_euclid(p[1]), samen) - 0.5;
    let o = q(0, 0) + (q(1, 0) - q(0, 0)) * a;
    let t = q(0, 1) + (q(1, 1) - q(0, 1)) * a;
    o + (t - o) * b
}

/// stones of a pattern that comes back: how far from the joint between the two nearest, whose it is
fn steine(u: f64, v: f64, p: [i64; 2], locker: f64, samen: u64) -> (f64, f64) {
    let (x, y) = (u * p[0] as f64, v * p[1] as f64);
    let (i, k) = (floor(x) as i64, floor(y) as i64);
    let (mut a, mut b, mut wer) = (9.0f64, 9.0f64, 0.0);
    for dk in -1..=1 {
        for di in -1..=1 {
            let (s, t) = ((i + di).rem_euclid(p[0]), (k + dk).rem_euclid(p[1]));
            let o = |n: u64| 0.5 + locker * (wurf(s, t, samen + n) - 0.5);
            let (cx, cy) = ((i + di) as f64 + o(0), (k + dk) as f64 + o(1));
            let d = sqrt((x - cx) * (x - cx) + (y - cy) * (y - cy));
            if d < a {
                (b, a, wer) = (a, d, wurf(s, t, samen + 2));
            } else if d < b {
                b = d;
            }
        }
    }
    (b - a, wer)
}

fn mal(c: [f64; 3], k: f64) -> [f64; 3] {
    c.map(|c| c * k)
}

fn misch(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    core::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

const ERDFARBE: [f64; 3] = [0.44, 0.385, 0.30];
const KIESFARBE: [f64; 3] = [0.60, 0.565, 0.49];
const GRASFARBE: [f64; 3] = [0.415, 0.430, 0.262];

/// asphalt at (across in m, along in m) of a picture `b` x `l` m: its stones, where the wheels go, where it was mended
fn asphalt(u: f64, v: f64, b: f64, l: f64, alt: f64, samen: u64) -> f64 {
    let p = |je: f64| [((b / je) as i64).max(1), ((l / je) as i64).max(1)];
    let mut g = 0.352 + 0.045 * alt;
    g += 0.050 * fleck(u, v, p(0.035), samen) + 0.040 * fleck(u, v, p(0.09), samen + 1) + 0.022 * fleck(u, v, p(0.9), samen + 2) + 0.030 * fleck(u, v, p(4.0), samen + 3);
    g
}

/// a crack's darkness at a place: along the joints of large stones, only here and there
fn risse(u: f64, v: f64, b: f64, l: f64, je: f64, viel: f64, samen: u64) -> f64 {
    let p = |je: f64| [((b / je) as i64).max(1), ((l / je) as i64).max(1)];
    let (du, dv) = (0.35 * je / b * fleck(u, v, p(0.35), samen), 0.35 * je / l * fleck(u, v, p(0.35), samen + 1));
    let (fuge, _) = steine(u + du, v + dv, p(je), 0.95, samen + 2);
    let da = stufe(0.5 - viel, 0.62 - viel, 0.5 + fleck(u, v, p(3.2), samen + 5));
    da * (1.0 - stufe(0.0, 0.016 / je, fuge))
}

/// a painted line's cover where it is worn: 0 .. 1
fn farbe(u: f64, v: f64, b: f64, l: f64, samen: u64) -> f64 {
    let p = |je: f64| [((b / je) as i64).max(1), ((l / je) as i64).max(1)];
    clamp(0.90 + 0.5 * fleck(u, v, p(0.05), samen) + 0.55 * fleck(u, v, p(0.6), samen + 1), 0.25, 1.0)
}

const LACK: [f64; 3] = [0.80, 0.80, 0.775];

/// a country road: half its width, its lines: [from the edge, width] solid; in the middle [width, dash, gap] (gap 0: solid)
fn landstrasse(n: usize, b: f64, rand: Option<[f64; 2]>, mitte: Option<[f64; 3]>, alt: f64, samen: u64) -> Stoffbild {
    let l = 24.0;
    let mut s = Stoffbild::malen(n, |u, v, _, _| {
        let x = (u - 0.5) * b;
        let aus = 0.5 * b - x.abs();
        let mut g = asphalt(u, v, b, l, alt, samen);
        // (four ruts, polished and darker; between them oil)
        let spur = |m: f64, w: f64| { let d = (x.abs() - m) / w; 1.0 / (1.0 + d * d * d * d) };
        let fahr = 0.25 * b;
        g -= 0.020 * (spur(fahr - 0.75, 0.32) + spur(fahr + 0.75, 0.32)) + 0.014 * spur(fahr, 0.25);
        let mut c = [g + 0.004, g + 0.002, g];
        c = misch(c, [0.21, 0.21, 0.215], 0.75 * risse(u, v, b, l, 1.4, 0.10 + 0.22 * alt, samen + 10));
        // (its edge crumbles, sand lies on it)
        let brocken = aus - 0.10 - 0.16 * (fleck(u, v, [((b / 0.3) as i64).max(1), (l / 0.3) as i64], samen + 20) + 0.5);
        if brocken < 0.0 {
            c = misch(c, mal(KIESFARBE, 0.85 + 0.3 * fleck(u, v, [256, 512], samen + 21)), clamp(-brocken * 14.0, 0.0, 0.9));
        }
        let mut lack = 0.0f64;
        if let Some([d, w]) = rand && aus > d && aus < d + w {
            lack = 1.0;
        }
        if let Some([w, strich, luecke]) = mitte && x.abs() < 0.5 * w && (luecke == 0.0 || { let t = v * l / (strich + luecke); t - floor(t) < strich / (strich + luecke) }) {
            lack = 1.0;
        }
        misch(c, LACK, lack * farbe(u, v, b, l, samen + 30))
    });
    s.rau = 0.86;
    s
}

fn autobahn() -> Stoffbild {
    let (b, l) = (28.0, 36.0);
    let mut s = Stoffbild::malen(1024, |u, v, _, _| {
        let x = ((u - 0.5) * b).abs();
        let aussen = 14.0 - x;
        // (the strip between: grass, gravel at its edges)
        let kante = x - 1.75 - 0.25 * fleck(u, v, [70, 90], 811);
        if kante < 0.0 {
            let q = 1.0 + 0.5 * fleck(u, v, [280, 360], 812) + 0.35 * fleck(u, v, [40, 50], 813);
            return mal(misch(KIESFARBE, GRASFARBE, clamp(-kante * 2.2, 0.0, 1.0)), 0.92 * q);
        }
        let stand = x > 10.2;
        let mut g = asphalt(u, v, b, l, if stand { 0.75 } else { 0.35 }, 820);
        let spur = |m: f64, w: f64| { let d = (x - m) / w; 1.0 / (1.0 + d * d * d * d) };
        g -= 0.022 * (spur(3.5, 0.36) + spur(5.2, 0.36)) + 0.030 * (spur(7.2, 0.38) + spur(9.0, 0.38)) + 0.012 * spur(8.1, 0.3);
        // (joints: between the lanes, across every 18 m)
        let laengs = (x - 6.32).abs().min((x - 10.12).abs());
        g -= 0.05 * (1.0 - stufe(0.0, 0.03, laengs));
        let mut c = [g, g, g - 0.004];
        c = misch(c, [0.22, 0.22, 0.225], 0.6 * risse(u, v, b, l, 2.6, 0.02, 830));
        if aussen < 0.45 {
            c = misch(c, mal(KIESFARBE, 0.9), clamp((0.35 - aussen) * 5.0 + 1.2 * fleck(u, v, [90, 120], 840), 0.0, 0.85));
        }
        let strich = { let t = v * l / 18.0; t - floor(t) < 6.0 / 18.0 };
        let lack = (2.25..2.45).contains(&x) || (x - 6.25).abs() < 0.08 && strich || (10.0..10.28).contains(&x);
        if lack { misch(c, LACK, farbe(u, v, b, l, 850)) } else { c }
    });
    s.rau = 0.84;
    s
}

/// a street's asphalt in a town, `strich`: a broken line in its middle; joints along the gutters
fn stadtasphalt(strich: bool) -> Stoffbild {
    let (b, l) = (9.6, 18.0);
    let mut s = Stoffbild::malen(512, |u, v, _, _| {
        let x = (u - 0.5) * b;
        let mut g = asphalt(u, v, b, l, 0.55, 860);
        let spur = |m: f64, w: f64| { let d = (x.abs() - m) / w; 1.0 / (1.0 + d * d * d * d) };
        g -= 0.016 * (spur(1.6, 0.4) + spur(3.1, 0.4));
        // (trenches that were closed again: darker, their edges sealed)
        let graben = |x0: f64, w: f64, v0: f64, h: f64, t: f64| { let (d, e) = ((x - x0).abs() - w, ((v - v0).abs() * l - h)); let d = d.max(e); if d < -0.05 { t } else if d < 0.0 { -0.08 } else { 0.0 } };
        g += graben(-2.6, 0.55, 0.30, 3.1, -0.045) + graben(1.9, 0.9, 0.72, 1.3, 0.03) + graben(3.4, 0.4, 0.10, 0.6, -0.05);
        let mut c = [g + 0.003, g + 0.001, g];
        c = misch(c, [0.22, 0.22, 0.225], 0.75 * risse(u, v, b, l, 1.7, 0.16, 870));
        // (a lid of a sewer)
        let d = { let (dx, dz) = (x - 0.9, (v - 0.5) * l); sqrt(dx * dx + dz * dz) };
        if d < 0.36 {
            c = if d > 0.31 { [0.24; 3] } else { mal([0.30, 0.285, 0.27], 1.0 + 0.5 * wurf((x / 0.055) as i64, (v * l / 0.055) as i64, 871) - 0.25) };
        }
        // (dust in the gutter)
        let rinne = 0.5 * b - x.abs();
        c = misch(c, [0.42, 0.40, 0.37], clamp(0.45 - 0.9 * rinne, 0.0, 0.4));
        let da = strich && x.abs() < 0.06 && { let t = v * l / 9.0; t - floor(t) < 1.0 / 3.0 };
        if da { misch(c, LACK, farbe(u, v, b, l, 880)) } else { c }
    });
    s.rau = 0.88;
    s
}

/// a paved lane, a track: across [-1, 1], its two ruts; `teer`: old asphalt, else gravel (`wald`: with leaves and needles)
fn spuren(b: f64, teer: bool, wald: bool, samen: u64) -> Stoffbild {
    let l = 16.0;
    let mut s = Stoffbild::malen(512, |u, v, _, _| {
        let p = |je: f64| [((b / je) as i64).max(1), ((l / je) as i64).max(1)];
        let x = (u - 0.5) * b + 0.16 * fleck(u, v, p(2.2), samen);
        let rau = fleck(u, v, p(0.07), samen + 1);
        let gras = mal(GRASFARBE, 1.0 + 0.55 * fleck(u, v, p(0.05), samen + 2) + 0.35 * fleck(u, v, p(0.5), samen + 3));
        if teer {
            let mut g = asphalt(u, v, b, l, 1.0, samen);
            let spur = 1.0 / (1.0 + { let d = (x.abs() - 0.8) / 0.4; d * d * d * d });
            g -= 0.02 * spur;
            let mut c = [g + 0.006, g + 0.003, g];
            c = misch(c, [0.23, 0.23, 0.23], 0.8 * risse(u, v, b, l, 0.9, 0.30, samen + 10));
            // (weeds in its middle, earth on its edges)
            let mitte = 0.12 - x.abs() + 0.5 * fleck(u, v, p(0.8), samen + 11);
            c = misch(c, gras, clamp(mitte * 2.4, 0.0, 0.55));
            let aus = 0.5 * b - ((u - 0.5) * b).abs() - 0.10 - 0.35 * (0.5 + fleck(u, v, p(0.45), samen + 12));
            return misch(c, misch(mal(ERDFARBE, 1.0 + 0.6 * rau), gras, clamp(-aus * 3.0, 0.0, 1.0)), clamp(-aus * 9.0, 0.0, 1.0));
        }
        // (bare in the ruts, stones in it; grass between and beside them)
        let rinne = 1.0 - (x.abs() - 0.78).abs() / 0.46;
        let nackt = clamp(rinne * 2.6 + 0.9 * fleck(u, v, p(0.35), samen + 4) + if wald { 0.55 } else { 0.15 }, 0.0, 1.0);
        let (fuge, wer) = steine(u, v, p(if wald { 0.07 } else { 0.06 }), 0.9, samen + 5);
        let mut boden = mal(misch(ERDFARBE, KIESFARBE, clamp(0.30 + if wald { 0.08 } else { 0.0 } + 1.0 * fleck(u, v, p(1.3), samen + 6), 0.0, 1.0)), 0.84 + 0.20 * wer * stufe(0.0, 0.35, fuge) + 0.16 * rau);
        // (damp in the ruts' deepest)
        boden = mal(boden, 1.0 - 0.16 * clamp(rinne, 0.0, 1.0) * (0.5 + fleck(u, v, p(2.8), samen + 7)).clamp(0.0, 1.0) * 1.6);
        if wald {
            let laub = clamp(1.7 * fleck(u, v, p(0.16), samen + 8) + 0.6 * fleck(u, v, p(1.1), samen + 9) - 0.35 + 0.5 * (x.abs() - 0.8).abs(), 0.0, 0.8);
            boden = misch(boden, mal([0.42, 0.31, 0.19], 0.85 + 0.5 * wer), laub);
        }
        misch(gras, boden, nackt)
    });
    if !teer {
        // (what is bare of it: near by only that lies on the land's own grass)
        for y in 0..512usize {
            for x in 0..512usize {
                let (u, v) = ((x as f64 + 0.5) / 512.0, 1.0 - (y as f64 + 0.5) / 512.0);
                let p = |je: f64| [((b / je) as i64).max(1), ((l / je) as i64).max(1)];
                let q = (u - 0.5) * b + 0.16 * fleck(u, v, p(2.2), samen);
                let rinne = 1.0 - (q.abs() - 0.78).abs() / 0.46;
                let aus = 0.5 * b - ((u - 0.5) * b).abs() - 0.12;
                let nackt = (rinne * 2.6 + 0.9 * fleck(u, v, p(0.35), samen + 4) + 0.5 * fleck(u, v, p(0.12), samen + 13) + if wald { 0.55 } else { 0.15 }).min(aus * 4.0);
                // (its edge crumbles; what shows is more earth than grass)
                s.rgba[(y * 512 + x) * 4 + 3] = (clamp(0.7 * nackt + 0.05 + 0.9 * fleck(u, v, p(0.055), samen + 14), 0.0, 1.0) * 255.0) as u8;
            }
        }
        s.maske = true;
    }
    s.rau = 0.95;
    s
}

/// stones in rows: `je` along the row, `quer` from row to row, joints, how much each stone differs
fn pflaster(n: usize, w: f64, je: f64, quer: f64, versatz: f64, fuge: f64, farbe: [f64; 3], bunt: f64, samen: u64) -> Stoffbild {
    let mut s = Stoffbild::malen(n, |u, v, _, _| {
        let reihen = floor(w / quer + 0.5);
        let r = floor(v * reihen);
        let zahl = floor(w / je + 0.5);
        let x = u * zahl + versatz * (r as i64 % 2) as f64 + 0.10 * (wurf(r as i64, 3, samen) - 0.5);
        let i = floor(x);
        let (a, b) = ((x - i) * w / zahl, (v * reihen - r) * w / reihen);
        let krumm = 0.012 * fleck(u, v, [(w / 0.06) as i64, (w / 0.06) as i64], samen + 1) * je / 0.12;
        let rand = a.min(w / zahl - a).min(b).min(w / reihen - b) + krumm;
        let wer = wurf((i as i64).rem_euclid(zahl as i64), r as i64, samen + 2);
        let ton = wurf((i as i64).rem_euclid(zahl as i64), r as i64, samen + 3) - 0.5;
        let koernig = 1.0 + 0.16 * fleck(u, v, [(w / 0.018) as i64, (w / 0.018) as i64], samen + 4) + 0.20 * fleck(u, v, [5, 5], samen + 5);
        let stein = mal([farbe[0] * (1.0 + 0.10 * bunt * ton), farbe[1], farbe[2] * (1.0 - 0.12 * bunt * ton)], (1.0 + bunt * 0.42 * (wer - 0.5)) * koernig);
        // (worn round: lighter on top, dark in the joints; moss in some)
        let t = stufe(0.25 * fuge, fuge + 0.012, rand);
        let moos = clamp(1.6 * fleck(u, v, [7, 7], samen + 6), 0.0, 0.6);
        let tief = misch([0.27, 0.25, 0.22], [0.27, 0.31, 0.18], moos);
        mal(misch(tief, stein, t), 0.93 + 0.10 * stufe(fuge, fuge + 0.04, rand))
    });
    s.rau = 0.9;
    s
}

pub fn stoffe() -> Vec<Stoffbild> {
    let mut v: Vec<Stoffbild> = Vec::new();
    v.push(landstrasse(512, 9.2, Some([0.28, 0.13]), Some([0.13, 4.0, 8.0]), 0.25, 700));
    v.push(landstrasse(512, 9.2, Some([0.28, 0.13]), Some([0.13, 24.0, 0.0]), 0.25, 700));
    v.push(landstrasse(512, 6.6, Some([0.22, 0.12]), None, 0.7, 720));
    v.push(landstrasse(512, 6.6, None, Some([0.12, 4.0, 8.0]), 0.8, 740));
    v.push(autobahn());
    v.push(landstrasse(512, 5.8, Some([0.35, 0.16]), None, 0.3, 760));
    v.push(spuren(4.0, true, false, 900));
    v.push(spuren(3.4, false, false, 920));
    v.push(spuren(3.8, false, true, 940));
    // (plain asphalt over the land)
    v.push({
        let mut s = Stoffbild::malen(512, |u, v, _, _| {
            let g = asphalt(u, v, 10.0, 10.0, 0.45, 960) - 0.008;
            misch([g + 0.003, g + 0.001, g], [0.22, 0.22, 0.225], 0.7 * risse(u, v, 10.0, 10.0, 1.6, 0.10, 965))
        });
        s.rau = 0.88;
        s
    });
    v.push(stadtasphalt(true));
    // (small stones in rows, large cobbles, slabs)
    v.push(pflaster(512, 6.0, 0.17, 0.11, 0.5, 0.010, [0.50, 0.475, 0.445], 0.75, 1000));
    v.push(pflaster(512, 4.0, 0.21, 0.16, 0.45, 0.018, [0.455, 0.44, 0.425], 1.0, 1020));
    v.push(pflaster(512, 5.0, 0.42, 0.42, 0.5, 0.007, [0.585, 0.575, 0.55], 0.28, 1040));
    v.push({
        let mut s = Stoffbild::malen(512, |u, v, _, _| {
            let (fuge, wer) = steine(u, v, [120, 120], 0.9, 1060);
            mal(misch(KIESFARBE, ERDFARBE, clamp(0.25 + fleck(u, v, [5, 5], 1061), 0.0, 1.0)), (0.72 + 0.42 * wer * stufe(0.0, 0.3, fuge)) * (1.0 + 0.2 * fleck(u, v, [30, 30], 1062)))
        });
        s.rau = 0.95;
        s
    });
    v.push({
        let mut s = Stoffbild::malen(256, |u, v, _, _| mal(misch(ERDFARBE, GRASFARBE, clamp(0.15 + 1.5 * fleck(u, v, [9, 9], 1080), 0.0, 1.0)), 1.0 + 0.4 * fleck(u, v, [80, 80], 1081)));
        s.rau = 0.97;
        s
    });
    // (kerb stones, 1 m each)
    v.push({
        let mut s = Stoffbild::malen(256, |u, v, _, _| {
            let t = v * 4.0;
            let i = floor(t);
            let fuge = (t - i).min(1.0 - t + i);
            let g = (0.60 + 0.07 * (wurf(i as i64 % 4, 5, 1100) - 0.5)) * (1.0 + 0.16 * fleck(u, v, [24, 200], 1101) + 0.10 * fleck(u, v, [4, 16], 1102));
            if fuge < 0.012 { [0.30, 0.29, 0.27] } else { [g, 0.985 * g, 0.955 * g] }
        });
        s.rau = 0.85;
        s
    });
    // (a road's verge: gravel at the asphalt, then thin grass; its outer edge is torn)
    v.push({
        const N: usize = 256;
        let mut s = Stoffbild::malen(N, |u, v, _, _| {
            let (fuge, wer) = steine(u, v, [14, 240], 0.9, 1120);
            let kies = mal(misch(KIESFARBE, ERDFARBE, 0.4), 0.74 + 0.36 * wer * stufe(0.0, 0.3, fuge));
            let gras = mal(GRASFARBE, 1.0 + 0.5 * fleck(u, v, [30, 500], 1121) + 0.3 * fleck(u, v, [3, 40], 1122));
            misch(kies, gras, clamp((u - 0.30) * 3.0 + 1.5 * fleck(u, v, [4, 60], 1123), 0.0, 1.0))
        });
        for y in 0..N {
            for x in 0..N {
                let (u, v) = ((x as f64 + 0.5) / N as f64, 1.0 - (y as f64 + 0.5) / N as f64);
                let a = 0.86 - u + 0.42 * fleck(u, v, [10, 160], 1124) + 0.22 * fleck(u, v, [3, 30], 1125);
                s.rgba[(y * N + x) * 4 + 3] = (clamp(0.5 + 3.0 * a, 0.0, 1.0) * 255.0) as u8;
            }
        }
        (s.maske, s.rau) = (true, 0.97);
        s
    });
    v.push(Stoffbild::farbe([0.60, 0.60, 0.565], 0.75));
    // (ballast, a sleeper every 0.6 m, two rails)
    v.push({
        let mut s = Stoffbild::malen(512, |u, v, _, _| {
            let x = (u - 0.5) * 5.2;
            let (fuge, wer) = steine(u, v, [80, 74], 0.9, 1140);
            let schotter = mal([0.475, 0.445, 0.415], (0.60 + 0.60 * wer) * (0.55 + 0.45 * stufe(0.0, 0.35, fuge)));
            let schiene = ((x.abs() - 0.753).abs() - 0.036) < 0.0;
            if schiene {
                return if ((x.abs() - 0.753).abs()) < 0.022 { [0.60, 0.585, 0.57] } else { [0.34, 0.255, 0.20] };
            }
            let t = v * 8.0;
            let s = t - floor(t);
            if x.abs() < 1.30 && s < 0.42 {
                let holz = [0.47, 0.455, 0.43];
                let naehe = (x.abs() - 0.753).abs();
                return mal(if naehe < 0.17 && (0.12..0.30).contains(&s) { [0.33, 0.26, 0.21] } else { holz }, 0.95 + 0.2 * fleck(u, v, [60, 90], 1141) + 0.10 * (wurf(floor(t) as i64, 2, 1142) - 0.5));
            }
            // (rust and oil between the rails)
            misch(schotter, [0.33, 0.27, 0.22], clamp(0.45 - 0.5 * x.abs(), 0.0, 0.35))
        });
        s.rau = 0.95;
        s
    });
    v.push({
        let mut s = Stoffbild::malen(512, |u, v, _, _| {
            // (shuttering boards, streaks of water)
            let brett = floor(v * 24.0);
            let g = 0.585 + 0.028 * (wurf(brett as i64, 1, 1160) - 0.5) + 0.050 * fleck(u, v, [6, 6], 1161) + 0.035 * fleck(u, v, [90, 90], 1162) - 0.075 * clamp(2.2 * fleck(u, v, [26, 2], 1163) - 0.25, 0.0, 1.0);
            let fuge = { let t = v * 24.0 - brett; t.min(1.0 - t) };
            let g = g - 0.04 * (1.0 - stufe(0.0, 0.05, fuge));
            [g, 0.985 * g, 0.95 * g]
        });
        (s.rau, s.beidseitig) = (0.9, true);
        s
    });
    // (cracks that were sealed with tar: only their lines)
    v.push({
        const N: usize = 256;
        let mut s = Stoffbild::malen(N, |u, v, _, _| mal([0.17, 0.17, 0.175], 1.0 + 0.4 * fleck(u, v, [90, 90], 1180)));
        for y in 0..N {
            for x in 0..N {
                let (u, v) = ((x as f64 + 0.5) / N as f64, 1.0 - (y as f64 + 0.5) / N as f64);
                let lauf = |samen: u64, m: f64| { let (s, _) = sincos(core::f64::consts::TAU * v + samen as f64); (u - m - 0.10 * s - 0.16 * fleck(0.5, v, [1, 9], samen) - 0.05 * fleck(0.5, v, [1, 31], samen + 1)).abs() };
                let d = lauf(1181, 0.34).min(lauf(1185, 0.70) + 0.02 * (0.5 - v).abs());
                s.rgba[(y * N + x) * 4 + 3] = (clamp(0.5 + (0.017 + 0.010 * fleck(u, v, [20, 20], 1186) - d) * 60.0, 0.0, 1.0) * 255.0) as u8;
            }
        }
        (s.maske, s.rau) = (true, 0.6);
        s
    });
    // (a patch: fresh and dark, tar round it)
    v.push({
        let mut s = Stoffbild::malen(256, |u, v, _, _| {
            let g = asphalt(u, v, 2.4, 2.4, -0.9, 1200);
            let rand = u.min(1.0 - u).min(v).min(1.0 - v);
            if rand < 0.022 + 0.012 * fleck(u, v, [16, 16], 1201) { [0.17, 0.17, 0.175] } else { [g, g, g + 0.003] }
        });
        s.rau = 0.82;
        s
    });
    // (a puddle: dark water, smooth; its shore torn)
    v.push({
        const N: usize = 128;
        let mut s = Stoffbild::malen(N, |u, v, _, _| { let r = sqrt((u - 0.5) * (u - 0.5) + (v - 0.5) * (v - 0.5)); misch([0.12, 0.115, 0.10], [0.29, 0.25, 0.19], stufe(0.24, 0.44, r + 0.2 * fleck(u, v, [6, 6], 1220))) });
        for y in 0..N {
            for x in 0..N {
                let (u, v) = ((x as f64 + 0.5) / N as f64, 1.0 - (y as f64 + 0.5) / N as f64);
                let r = sqrt((u - 0.5) * (u - 0.5) + (v - 0.5) * (v - 0.5));
                s.rgba[(y * N + x) * 4 + 3] = (clamp(0.5 + (0.40 + 0.20 * fleck(u, v, [5, 5], 1221) + 0.06 * fleck(u, v, [17, 17], 1222) - r) * 16.0, 0.0, 1.0) * 255.0) as u8;
            }
        }
        (s.maske, s.rau) = (true, 0.06);
        s
    });
    v.push(Stoffbild { rau: 0.95, ..Stoffbild::wie(SPUR.1 as usize) });
    v.push(Stoffbild { rau: 0.95, ..Stoffbild::wie(WALDWEG.1 as usize) });
    v.extend(gebautes());
    v
}

/// stone, wood, steel ... (STEIN and those after it)
fn gebautes() -> Vec<Stoffbild> {
    let mut v: Vec<Stoffbild> = Vec::new();
    // ---- courses of hewn stone, 4 m: eight courses, their stones of different lengths; weather runs down it
    v.push({
        let mut s = Stoffbild::malen(512, |u, w, _, _| {
            let lagen = 9.0;
            let r = floor(w * lagen);
            let t = w * lagen - r;
            let zahl = 5.0 + floor(3.0 * wurf(r as i64, 1, 1300));
            let x = u * zahl + 0.5 * wurf(r as i64, 2, 1300);
            let i = floor(x);
            let schief = 0.16 * (wurf((i as i64).rem_euclid(zahl as i64), r as i64, 1301) - 0.5);
            let f = x - i;
            let (a, b) = ((f - schief.max(0.0)).min(1.0 + schief.min(0.0) - f) * 4.0 / zahl, t.min(1.0 - t) * 4.0 / lagen);
            let wer = wurf((i as i64).rem_euclid(zahl as i64), r as i64, 1302);
            let ton = wurf((i as i64).rem_euclid(zahl as i64), r as i64, 1303) - 0.5;
            let korn = 1.0 + 0.16 * fleck(u, w, [180, 180], 1304) + 0.12 * fleck(u, w, [50, 50], 1305) + 0.14 * fleck(u, w, [6, 5], 1306);
            let stein = mal([0.535 + 0.05 * ton, 0.492 + 0.02 * ton, 0.425 - 0.03 * ton], (0.84 + 0.30 * wer) * korn);
            let lauf = clamp(2.0 * fleck(u, w, [22, 2], 1307) - 0.30, 0.0, 0.5);
            let stein = misch(stein, [0.26, 0.25, 0.22], 0.7 * lauf);
            let fuge = a.min(b) + 0.004 * fleck(u, w, [90, 90], 1308);
            misch([0.315, 0.29, 0.25], mal(stein, 0.88 + 0.12 * stufe(0.0, 0.06, fuge)), stufe(0.004, 0.017, fuge))
        });
        s.rau = 0.93;
        s
    });
    v.push({
        let mut s = Stoffbild::malen(256, |u, w, _, _| {
            let x = u * 6.0;
            let i = floor(x);
            let f = (x - i).min(1.0 - x + i) * 2.2 / 6.0;
            let wer = wurf(i as i64 % 6, 3, 1320);
            let stein = mal([0.585, 0.545, 0.475], (0.88 + 0.2 * wer) * (1.0 + 0.2 * fleck(u, w, [90, 90], 1321)));
            misch([0.30, 0.28, 0.245], stein, stufe(0.004, 0.016, f))
        });
        s.rau = 0.92;
        s
    });
    // ---- wood: planks across a way (4 m), a log's grain, a wall of planks
    let holz = |u: f64, w: f64, n: f64, s: u64| {
        let i = floor(w * n);
        let t = w * n - i;
        let wer = wurf(i as i64 % n as i64, 5, s);
        let maser = 1.0 + 0.28 * fleck(u + wer, w, [5, 140], s + 1) + 0.16 * fleck(u + wer, w, [14, 256], s + 2);
        let c = mal(misch([0.415, 0.345, 0.265], [0.46, 0.435, 0.395], 0.3 + 0.6 * wer), (0.80 + 0.34 * wer) * maser);
        if t < 0.05 || t > 0.97 { mal(c, 0.42) } else { c }
    };
    v.push({ let mut s = Stoffbild::malen(256, |u, w, _, _| { let q = 1.0 - 0.14 * (1.0 / (1.0 + { let d = ((u - 0.5).abs() - 0.22) / 0.09; d * d * d * d })); mal(holz(u, w, 18.0, 1340), q) }); s.rau = 0.92; s });
    v.push({ let mut s = Stoffbild::malen(128, |u, w, _, _| { let m = 1.0 + 0.35 * fleck(u, w, [3, 40], 1350) + 0.2 * fleck(u, w, [8, 90], 1351); mal([0.375, 0.300, 0.220], m) }); s.rau = 0.93; s });
    v.push({ let mut s = Stoffbild::malen(256, |u, w, _, _| holz(u, w, 24.0, 1360)); (s.rau, s.beidseitig) = (0.93, true); s });
    // ---- broken concrete: stones in it, dust, dark hollows
    v.push({
        let mut s = Stoffbild::malen(256, |u, w, _, _| {
            let (f, wer) = steine(u, w, [26, 26], 0.95, 1380);
            let q = fleck(u, w, [7, 7], 1381) + 0.6 * fleck(u, w, [19, 19], 1382);
            let kiesel = wer > 0.55 && f > 0.16;
            let c = if kiesel { mal(misch([0.50, 0.46, 0.41], [0.42, 0.42, 0.43], (wer - 0.55) * 2.2), 0.9 + 0.3 * wer) } else { [0.565, 0.555, 0.53] };
            mal(c, 0.88 + 0.55 * q + 0.10 * stufe(0.0, 0.2, f))
        });
        (s.rau, s.beidseitig) = (0.97, true);
        s
    });
    // ---- steel, its paint worn at the edges
    let stahl = |c: [f64; 3], rost: f64, s: u64| {
        let mut b = Stoffbild::malen(128, |u, w, _, _| {
            let q = fleck(u, w, [6, 6], s) + 0.5 * fleck(u, w, [21, 21], s + 1);
            let r = stufe(0.42 - rost, 0.62 - rost, q + 0.5 * fleck(u, w, [50, 50], s + 2) + 0.12);
            misch(mal(c, 1.0 + 0.16 * q), mal([0.36, 0.205, 0.125], 1.0 + 0.6 * fleck(u, w, [40, 40], s + 3)), r)
        });
        b.rau = 0.55;
        b
    };
    v.push(stahl([0.30, 0.295, 0.29], 0.20, 1400));
    v.push(stahl([0.235, 0.345, 0.275], 0.04, 1410));
    v.push(stahl([0.475, 0.485, 0.49], 0.03, 1420));
    v.push(stahl([0.235, 0.345, 0.45], 0.04, 1430));
    v.push(stahl([0.40, 0.225, 0.165], 0.26, 1440));
    v.push(Stoffbild::farbe([0.55, 0.56, 0.57], 0.45));
    v.push(Stoffbild::farbe([0.105, 0.045, 0.022], 0.85));
    // (red and white: 1.25 m a repeat, slanting)
    v.push({ let mut s = Stoffbild::malen(64, |u, w, _, _| { let t = u * 2.0 + 0.5 * w; if t - floor(t) < 0.5 { [0.72, 0.12, 0.10] } else { [0.86, 0.86, 0.84] } }); s.rau = 0.5; s });
    v.push(Stoffbild::farbe([0.80, 0.42, 0.03], 0.4));
    v.push(super::zeichen::stoff());
    v.push(Stoffbild { maske: true, rau: 0.5, metall: 0.6, farbe: [0.55, 0.56, 0.57], ..Stoffbild::wie(SCHILDER.1 as usize) });
    // ---- rails, sleepers, ballast
    v.push({ let mut s = Stoffbild::malen(64, |u, w, _, _| if (0.36..0.64).contains(&w) { let q = 1.0 + 0.2 * fleck(u, w, [3, 40], 1460); [0.62 * q, 0.61 * q, 0.60 * q] } else { mal([0.345, 0.225, 0.155], 1.0 + 0.4 * fleck(u, w, [20, 20], 1461)) }); s.rau = 0.42; s });
    v.push({ let mut s = Stoffbild::malen(128, |u, w, _, _| { let g = 0.52 + 0.06 * fleck(u, w, [9, 9], 1470) + 0.06 * fleck(u, w, [60, 60], 1471); [g, 0.975 * g, 0.93 * g] }); s.rau = 0.92; s });
    v.push({
        let mut s = Stoffbild::malen(512, |u, w, _, _| {
            let (f, wer) = steine(u, w, [58, 58], 0.95, 1480);
            let c = misch([0.49, 0.455, 0.42], [0.42, 0.405, 0.40], wurf((wer * 9999.0) as i64, 1, 1481));
            misch([0.17, 0.15, 0.13], mal(c, 0.66 + 0.56 * wer), stufe(0.02, 0.30, f))
        });
        s.rau = 0.95;
        s
    });
    v.push(Stoffbild { leuchtet: [3.4, 2.9, 2.1], ..Stoffbild::farbe([0.95, 0.93, 0.86], 0.5) });
    // (a guide post: white, a black band slanting, a reflector in it)
    v.push({ let mut s = Stoffbild::malen(64, |u, w, _, _| { let t = w - 0.10 * u; if (0.70..0.94).contains(&t) { if (0.77..0.87).contains(&w) && (0.3..0.7).contains(&u) { [0.90, 0.88, 0.80] } else { [0.08, 0.08, 0.08] } } else { [0.86, 0.86, 0.85] } }); s.rau = 0.5; s });
    // (bare rock)
    v.push({
        let mut s = Stoffbild::malen(256, |u, w, _, _| {
            let (f, wer) = steine(u + 0.04 * fleck(u, w, [9, 9], 1500), w, [7, 11], 0.95, 1501);
            let q = 0.6 * fleck(u, w, [5, 12], 1502) + 0.5 * fleck(u, w, [23, 40], 1503) + 0.3 * fleck(u, w, [90, 90], 1504);
            mal([0.455, 0.435, 0.405], (0.80 + 0.30 * wer + 0.45 * q) * (0.62 + 0.38 * stufe(0.0, 0.14, f)))
        });
        (s.rau, s.beidseitig) = (0.95, true);
        s
    });
    v.push(Stoffbild::farbe([0.16, 0.075, 0.045], 0.3));
    v.push(Stoffbild::farbe([0.055, 0.065, 0.058], 0.5));
    v.push(Stoffbild::farbe([0.012, 0.012, 0.013], 0.6));
    v.push(Stoffbild::farbe([0.46, 0.022, 0.018], 0.5));
    let lampe = |c: [f32; 3], l: [f32; 3]| Stoffbild { leuchtet: l, ..Stoffbild::farbe(c, 0.4) };
    v.push(lampe([0.5, 0.03, 0.02], [3.2, 0.10, 0.05]));
    v.push(lampe([0.03, 0.4, 0.10], [0.08, 2.4, 0.55]));
    // ---- a tunnel's inside: u once round its section from foot to foot, v from lamp to lamp; bright near a lamp, dark between
    let schein = |v: f64, oben: f64| { let d = (v - 0.5).abs() * 2.0; 0.66 + 0.40 * (1.0 / (1.0 + 5.0 * d * d)) * (0.55 + 0.45 * oben) };
    v.push({
        let mut s = Stoffbild::malen(256, |u, w, _, _| {
            // (pale panels up to 3 m, over them grey concrete; soot)
            let h = 1.0 - (u - 0.5).abs() * 2.0;
            let tafel = h < 0.30;
            let fuge = { let t = w * 8.0; let f = t - floor(t); f.min(1.0 - f) };
            let q = 1.0 + 0.10 * fleck(u, w, [24, 24], 1520) + 0.12 * fleck(u, w, [5, 5], 1521);
            let c = if tafel { if fuge < 0.02 || (0.27..0.30).contains(&h) { [0.30, 0.31, 0.30] } else { mal([0.66, 0.665, 0.64], q) } } else { mal([0.42, 0.415, 0.40], q) };
            let c = if h < 0.04 { mal(c, 0.55) } else { c };
            let l = schein(w, h);
            [c[0] * l * 1.04, c[1] * l, c[2] * l * 0.90]
        });
        (s.rau, s.beidseitig, s.farbe, s.leuchtet) = (0.75, true, [0.45; 3], [0.34, 0.32, 0.275]);
        s
    });
    v.push({
        let mut s = Stoffbild::malen(256, |u, w, _, _| {
            let h = 1.0 - (u - 0.5).abs() * 2.0;
            let (lagen, zahl) = (56.0, 24.0);
            let r = floor(u * lagen);
            let x = w * zahl + 0.5 * (r as i64 % 2) as f64;
            let (a, b) = (x - floor(x), u * lagen - r);
            let wer = wurf(floor(x) as i64 % zahl as i64, r as i64, 1530);
            let fuge = a.min(1.0 - a) * 0.5 < 0.030 || b.min(1.0 - b) * 0.36 < 0.028;
            let q = (0.80 + 0.30 * wer) * (1.0 + 0.16 * fleck(u, w, [30, 30], 1531));
            let nass = clamp(2.2 * fleck(u, w, [18, 3], 1532) - 0.35, 0.0, 0.5);
            let c = if fuge { [0.27, 0.255, 0.235] } else { mal([0.50, 0.465, 0.415], q * (1.0 - 0.6 * nass)) };
            // (soot under the crown)
            let c = mal(c, 1.0 - 0.45 * stufe(0.62, 0.95, h));
            let l = schein(w, 0.4);
            [c[0] * l * 1.05, c[1] * l, c[2] * l * 0.90]
        });
        (s.rau, s.beidseitig, s.farbe, s.leuchtet) = (0.85, true, [0.45; 3], [0.34, 0.32, 0.275]);
        s
    });
    v.push({ let mut s = Stoffbild::malen(128, |u, w, _, _| { let q = 0.40 * (1.0 + 0.2 * fleck(u, w, [20, 20], 1540)) * schein(u, 0.5); [q * 1.04, q, 0.90 * q] }); (s.rau, s.farbe, s.leuchtet) = (0.9, [0.45; 3], [0.34, 0.32, 0.275]); s });
    for (nr, f) in [(AUTOBAHN, 0.17f32), (HAUPT_DURCH, 0.17), (NEBEN_RAND, 0.15), (GLEIS, 0.13)] {
        v.push(Stoffbild { rau: 0.8, farbe: [1.6 * f; 3], leuchtet: [f * 2.1, f * 2.0, f * 1.72], ..Stoffbild::wie(nr.1 as usize) });
    }
    v
}

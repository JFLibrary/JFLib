// bild_land/wege/zeichen -- signs and boards beside the ways, without words and names: their picture (all of them on one), and how one is put up


use physics::math::{clamp, sqrt};
use physics::Vec3;

use super::bau::{saeule, stab};
use super::stoffe as st;
use crate::bild_land::{Bau, Stoffbild, Wann};

/// tiles a side of the picture
const N: usize = 4;
/// which tile is what
pub const VORFAHRT_GEWAEHREN: usize = 0;
pub const VORFAHRTSTRASSE: usize = 1;
pub const VORFAHRT: usize = 2;
pub const HALT: usize = 3;
pub const BAHN: usize = 4;
pub const GESPERRT: usize = 5;
pub const GEFAHR: usize = 6;
pub const KURVE: usize = 7;
pub const RICHTUNG: usize = 8;
pub const RICHTUNG_BLAU: usize = 9;
pub const AUSFAHRT: usize = 10;
pub const AUTOBAHN: usize = 11;
pub const TEMPO: usize = 12;
pub const TUNNEL: usize = 13;
pub const TAFEL: usize = 14;

const WEISS: [f64; 3] = [0.88, 0.88, 0.86];
const ROT: [f64; 3] = [0.70, 0.10, 0.10];
const SCHWARZ: [f64; 3] = [0.07, 0.07, 0.07];
const GELB: [f64; 3] = [0.90, 0.72, 0.10];
const BLAU: [f64; 3] = [0.07, 0.22, 0.52];

/// how far inside of a polygon a place lies (convex, its corners in turn; < 0: outside)
fn in_eck(p: [f64; 2], e: &[[f64; 2]]) -> f64 {
    let mut d = f64::MAX;
    for i in 0..e.len() {
        let (a, b) = (e[i], e[(i + 1) % e.len()]);
        let (x, y) = (b[0] - a[0], b[1] - a[1]);
        let l = sqrt(x * x + y * y);
        d = d.min((x * (p[1] - a[1]) - y * (p[0] - a[0])) / l);
    }
    d
}

fn strecke(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (x, y) = (b[0] - a[0], b[1] - a[1]);
    let t = clamp(((p[0] - a[0]) * x + (p[1] - a[1]) * y) / (x * x + y * y).max(1e-9), 0.0, 1.0);
    let (u, v) = (p[0] - a[0] - x * t, p[1] - a[1] - y * t);
    sqrt(u * u + v * v)
}

/// a sign's colour at a place of its tile (-1 .. 1, y up), None: nothing there
fn bild(nr: usize, p: [f64; 2]) -> Option<[f64; 3]> {
    let r = sqrt(p[0] * p[0] + p[1] * p[1]);
    let dreieck = |unten: bool| { let k = if unten { -1.0 } else { 1.0 }; let e = [[-0.95 * k, -0.78 * k], [0.95 * k, -0.78 * k], [0.0, 0.92 * k]]; in_eck(p, &e) };
    let pfeil = |x: f64, y: f64, u: f64, v: f64, w: f64| {
        // (from (x, y) to (u, v), its head there)
        let l = sqrt((u - x) * (u - x) + (v - y) * (v - y));
        let (a, b) = ((u - x) / l, (v - y) / l);
        let (s, q) = ((p[0] - x) * a + (p[1] - y) * b, ((p[0] - x) * b - (p[1] - y) * a).abs());
        s > 0.0 && s < l - 2.0 * w && q < 0.8 * w || s >= l - 2.4 * w && s < l && q < (l - s) * 0.85
    };
    match nr {
        VORFAHRT_GEWAEHREN => { let d = dreieck(true); (d > 0.0).then(|| if d < 0.03 { WEISS } else if d < 0.21 { ROT } else { WEISS }) }
        VORFAHRTSTRASSE => { let d = 0.95 - p[0].abs() - p[1].abs(); (d > 0.0).then(|| if d < 0.04 { SCHWARZ } else if d < 0.24 { WEISS } else { GELB }) }
        VORFAHRT => { let d = dreieck(false); (d > 0.0).then(|| if d < 0.17 { ROT } else if p[0].abs() < 0.075 && p[1] > -0.55 && p[1] < 0.18 || (p[1] + 0.20).abs() < 0.05 && p[0].abs() < 0.30 || p[1] >= 0.10 && p[1] < 0.38 && p[0].abs() < 0.38 - p[1] { SCHWARZ } else { WEISS }) }
        HALT => {
            let d = 0.93 - p[0].abs().max(p[1].abs()).max((p[0].abs() + p[1].abs()) * 0.7071);
            (d > 0.0).then(|| if d < 0.07 { WEISS } else if (p[1]).abs() < 0.13 && p[0].abs() < 0.62 { WEISS } else { ROT })
        }
        BAHN => {
            let d = dreieck(false);
            // (a gate)
            let tor = p[1] > -0.52 && p[1] < 0.02 && (((p[0] + 0.45).abs() < 0.05 || (p[0] - 0.45).abs() < 0.05 || p[0].abs() < 0.045 || (p[0] - 0.22).abs() < 0.04 || (p[0] + 0.22).abs() < 0.04) || ((p[1] + 0.12).abs() < 0.05 || (p[1] + 0.42).abs() < 0.05) && p[0].abs() < 0.48);
            (d > 0.0).then(|| if d < 0.17 { ROT } else if tor && d > 0.22 { SCHWARZ } else { WEISS })
        }
        GESPERRT => (r < 0.95).then(|| if r > 0.68 { ROT } else { WEISS }),
        GEFAHR => { let d = dreieck(false); (d > 0.0).then(|| if d < 0.17 { ROT } else if p[0].abs() < 0.085 + 0.04 * (p[1] + 0.2) && p[1] > -0.26 && p[1] < 0.42 || p[0] * p[0] + (p[1] + 0.46) * (p[1] + 0.46) < 0.011 { SCHWARZ } else { WEISS }) }
        // (chevrons)
        KURVE => (p[0].abs() < 0.97 && p[1].abs() < 0.97).then(|| { let t = (p[0] + p[1].abs()) * 1.6 + 8.0; if t - (t as i64) as f64 > 0.5 { ROT } else { WEISS } }),
        // (a board with an arrow and bars where names would be)
        RICHTUNG | RICHTUNG_BLAU => {
            let (g, z) = if nr == RICHTUNG { (GELB, SCHWARZ) } else { (BLAU, WEISS) };
            let e = [[-0.97, -0.46], [0.62, -0.46], [0.97, 0.0], [0.62, 0.46], [-0.97, 0.46]];
            let d = in_eck(p, &e);
            (d > 0.0).then(|| if d < 0.05 { z } else if (p[1] - 0.12).abs() < 0.085 && p[0] > -0.78 && p[0] < 0.18 || (p[1] + 0.17).abs() < 0.06 && p[0] > -0.78 && p[0] < -0.16 { z } else { g })
        }
        AUSFAHRT => (p[0].abs() < 0.97 && p[1].abs() < 0.80).then(|| if p[0].abs() > 0.92 || p[1].abs() > 0.75 { WEISS } else if pfeil(-0.62, -0.45, 0.60, 0.50, 0.11) || (p[1] + 0.05).abs() < 0.07 && p[0] > 0.15 && p[0] < 0.75 || (p[1] + 0.32).abs() < 0.06 && p[0] > 0.05 && p[0] < 0.62 { WEISS } else { BLAU }),
        // (two ways under a bridge)
        AUTOBAHN => (p[0].abs() < 0.92 && p[1].abs() < 0.92).then(|| {
            let bahn = |x: f64| { let k = 0.75 - 0.45 * (p[1] + 0.8) / 1.6; (p[0] - x * k * 0.62).abs() < 0.17 * k + 0.02 && p[1] > -0.72 && p[1] < 0.66 };
            let bruecke = (p[1] - 0.16).abs() < 0.09 && p[0].abs() < 0.78 || p[0].abs() > 0.62 && p[0].abs() < 0.74 && p[1] < 0.16 && p[1] > -0.10;
            if p[0].abs() > 0.86 || p[1].abs() > 0.86 || bruecke || bahn(1.0) || bahn(-1.0) { WEISS } else { BLAU }
        }),
        TEMPO => (r < 0.95).then(|| if r > 0.72 { ROT } else if strecke(p, [-0.38, 0.32], [-0.38, 0.0]) < 0.07 || strecke(p, [-0.38, 0.32], [-0.08, 0.32]) < 0.07 || strecke(p, [-0.38, 0.03], [-0.12, 0.03]) < 0.07 || strecke(p, [-0.12, 0.03], [-0.08, -0.30]) < 0.08 || strecke(p, [-0.38, -0.32], [-0.10, -0.32]) < 0.07 || { let q = [(p[0] - 0.28) / 0.19, p[1] / 0.35]; let r = sqrt(q[0] * q[0] + q[1] * q[1]); (0.68..1.05).contains(&r) } { SCHWARZ } else { WEISS }),
        TUNNEL => (p[0].abs() < 0.92 && p[1].abs() < 0.92).then(|| {
            let bogen = { let q = [p[0], (p[1] + 0.05).max(0.0)]; sqrt(q[0] * q[0] + q[1] * q[1]) };
            if p[0].abs() > 0.86 || p[1].abs() > 0.86 { WEISS } else if bogen < 0.58 && p[1] > -0.62 { if bogen > 0.50 || p[0].abs() < 0.22 - 0.2 * (p[1] + 0.6) { WEISS } else { SCHWARZ } } else { BLAU }
        }),
        TAFEL => (p[0].abs() < 0.97 && p[1].abs() < 0.70).then(|| if p[0].abs() > 0.91 || p[1].abs() > 0.64 { SCHWARZ } else if (p[1] - 0.25).abs() < 0.10 && p[0].abs() < 0.62 || (p[1] + 0.15).abs() < 0.06 && p[0].abs() < 0.45 || (p[1] + 0.38).abs() < 0.06 && p[0].abs() < 0.52 { SCHWARZ } else { GELB }),
        _ => None,
    }
}

/// all of them on one picture, holes between them
pub fn stoff() -> Stoffbild {
    const T: usize = 128;
    const W: usize = N * T;
    let mut s = Stoffbild::bild(W, alloc::vec![0u8; W * W * 4]);
    for nr in 0..N * N {
        for y in 0..T {
            for x in 0..T {
                // (four samples a texel)
                let (mut c, mut n) = ([0.0f64; 3], 0.0);
                for q in 0..4 {
                    let p = [(x as f64 + 0.25 + 0.5 * (q & 1) as f64) / T as f64 * 2.0 - 1.0, 1.0 - (y as f64 + 0.25 + 0.5 * (q >> 1) as f64) / T as f64 * 2.0];
                    if let Some(f) = bild(nr, p) {
                        for k in 0..3 {
                            c[k] += f[k];
                        }
                        n += 1.0;
                    }
                }
                let at = (((nr / N) * T + y) * W + (nr % N) * T + x) * 4;
                for k in 0..3 {
                    s.rgba[at + k] = if n > 0.0 { (c[k] / n * 255.0) as u8 } else { 120 };
                }
                s.rgba[at + 3] = (n * 63.75) as u8;
            }
        }
    }
    (s.maske, s.beidseitig, s.rau) = (true, false, 0.55);
    s
}

/// a sign on its post at a place on the ground: it looks along `nach` (level), its middle `hoch` over the ground, half as wide as `halb`
pub fn schild(b: &mut Bau, ort: Vec3, nach: Vec3, hoch: f64, nr: usize, halb: f64) {
    let m = ort + Vec3::new(0.0, hoch, 0.0);
    saeule(b, st::STAHL_GRAU, Wann::Immer, ort - Vec3::new(0.0, 0.3, 0.0), m.y + 0.55 * halb, [0.032, 0.032], 5, 1.0);
    tafel(b, m + nach * 0.045, nach, [halb, halb], nr);
}

/// a board of the picture's tile nr: its middle, where it looks, half its width and height; its back is sheet metal
pub fn tafel(b: &mut Bau, m: Vec3, nach: Vec3, halb: [f64; 2], nr: usize) {
    // (to the right as one looks at it)
    let r = Vec3::new(nach.z, 0.0, -nach.x);
    let p = |x: f64, y: f64| m + r * (x * halb[0]) + Vec3::new(0.0, y * halb[1], 0.0);
    let (u, v) = ((nr % N) as f64 / N as f64, (nr / N) as f64 / N as f64);
    let k = 1.0 / N as f64;
    let e = [p(-1.0, -1.0), p(1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0)];
    let t = [[u, v + k], [u + k, v + k], [u + k, v], [u, v]];
    b.viereck(st::SCHILDER, Wann::Immer, e, nach, t);
    b.viereck(st::SCHILDER_HINTEN, Wann::Immer, e.map(|q| q - nach * 0.02), nach * -1.0, t);
}

/// a large board on two posts beside the way
pub fn grosse_tafel(b: &mut Bau, ort: Vec3, nach: Vec3, hoch: f64, halb: [f64; 2], nr: usize) {
    let r = Vec3::new(nach.z, 0.0, -nach.x);
    for z in [-0.62, 0.62] {
        let o = ort + r * (z * halb[0]);
        stab(b, st::STAHL_GRAU, Wann::Immer, o - Vec3::new(0.0, 0.4, 0.0), o + Vec3::new(0.0, hoch + halb[1], 0.0), 0.075);
    }
    tafel(b, ort + nach * 0.11 + Vec3::new(0.0, hoch, 0.0), nach, halb, nr);
}

/// a post by itself
pub fn pfosten(b: &mut Bau, ort: Vec3, hoch: f64) {
    saeule(b, st::STAHL_GRAU, Wann::Immer, ort - Vec3::new(0.0, 0.3, 0.0), ort.y + hoch, [0.04, 0.04], 5, 1.0);
}

/// a board with a point at one end: it looks along `nach`, its point lies towards `zu`
pub fn pfeiltafel(b: &mut Bau, m: Vec3, nach: Vec3, zu: Vec3, halb: [f64; 2]) {
    let p = |x: f64, y: f64| m + zu * (x * halb[0]) + Vec3::new(0.0, y * halb[1], 0.0);
    let (u, v) = ((RICHTUNG % N) as f64 / N as f64, (RICHTUNG / N) as f64 / N as f64);
    let k = 1.0 / N as f64;
    let e = [p(-1.0, -0.5), p(1.0, -0.5), p(1.0, 0.5), p(-1.0, 0.5)];
    let t = [[u, v + 0.75 * k], [u + k, v + 0.75 * k], [u + k, v + 0.25 * k], [u, v + 0.25 * k]];
    b.viereck(st::SCHILDER, Wann::Immer, e.map(|q| q + nach * 0.05), nach, t);
    b.viereck(st::SCHILDER_HINTEN, Wann::Immer, e.map(|q| q + nach * 0.03), nach * -1.0, t);
}

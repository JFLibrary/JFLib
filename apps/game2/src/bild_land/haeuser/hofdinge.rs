// bild_land/haeuser/hofdinge -- what stands in yards and gardens, on pavements and squares, where something is built, where one camps, at the water:
// bins, washing, swings, garden chairs, bicycles, boxes and bollards, a skip, a crane, heaps of gravel, a jetty.  As dinge.rs has them: the foot at the
// origin, the front to +z

use alloc::vec::Vec;

use landstrich::math::{cos, sin};
use landstrich::typen::Dingart;

use super::dinge::{Modell, U, W, Z};
use super::farben::{self, Fach};
use super::fenster;
use super::form::{einheit, kreuz, minus, plus, punkt, wuerfel, Muster, V};
use super::stoffe::{BRETT, BRUCH, GLATT, LACK, LAUBWERK};

/// variants of a kind (None: dinge.rs knows it)
pub fn zahl(a: Dingart) -> Option<usize> {
    use Dingart as D;
    Some(match a {
        D::Muelltonnen | D::Waescheleine | D::Gartenmoebel | D::Kiosk | D::Blumenkuebel | D::Schuettgut | D::Baustoffe | D::Zelt => 3,
        D::Waeschespinne | D::Schaukel | D::Klettergeruest | D::Kompost | D::Hochbeet | D::Fahrraeder | D::Stromkasten | D::Briefkasten | D::Poller | D::Schuttmulde | D::Wohnwagen => 2,
        D::Rutsche | D::Sandkasten | D::Trampolin | D::Tischtennis | D::Gewaechshaus | D::Teppichstange | D::Misthaufen | D::Hydrant | D::Zapfsaeule | D::Einkaufswagen | D::Baukran | D::Steg => 1,
        _ => return None,
    })
}

/// (it comes with the town's middle stage)
pub fn gross(a: Dingart) -> bool {
    use Dingart as D;
    matches!(a, D::Kiosk | D::Schuttmulde | D::Baukran | D::Wohnwagen | D::Steg | D::Schuettgut | D::Trampolin | D::Klettergeruest | D::Misthaufen | D::Gewaechshaus)
}

const WAESCHE: [Fach; 9] = [farben::WEISS, farben::STOFF_HELL, farben::BLAU, farben::WEISS, farben::ROT, farben::BEIGE, farben::GRAU, farben::TUER_BLAU, farben::GELB];

fn w01(n: u32, k: u32) -> f32 {
    wuerfel(n.wrapping_mul(0x9E37_79B9) ^ 0x51, k)
}

/// a box of leaves
fn laub(w: &mut W, [x, z]: [f32; 2], [b, l]: [f32; 2], [y0, y1]: [f32; 2]) {
    let (a, c) = (0.5 * b, 0.5 * l);
    let q = 1.0 / 1.4;
    let o = 0.82;
    for (n, p, breit) in [([0.0f32, 0.25, 1.0], [[-a, y0, c], [a, y0, c], [a * o, y1, c * o], [-a * o, y1, c * o]], b), ([0.0, 0.25, -1.0], [[-a, y0, -c], [a, y0, -c], [a * o, y1, -c * o], [-a * o, y1, -c * o]], b), ([1.0, 0.25, 0.0], [[a, y0, -c], [a, y0, c], [a * o, y1, c * o], [a * o, y1, -c * o]], l), ([-1.0, 0.25, 0.0], [[-a, y0, -c], [-a, y0, c], [-a * o, y1, c * o], [-a * o, y1, -c * o]], l)] {
        w.b.flaeche(LAUBWERK, &p.map(|v| plus(v, [x, 0.0, z])), einheit(n), &[[0.0, 0.0], [breit * q, 0.0], [breit * q, (y1 - y0) * q], [0.0, (y1 - y0) * q]]);
    }
    w.b.flaeche(LAUBWERK, &[[x - a * o, y1, z - c * o], [x + a * o, y1, z - c * o], [x + a * o, y1, z + c * o], [x - a * o, y1, z + c * o]], [0.0, 1.0, 0.0], &[[0.0, 0.0], [b * q, 0.0], [b * q, l * q], [0.0, l * q]]);
}

/// flowers and leaves on a bed: small tufts
fn blumen(w: &mut W, [x, z]: [f32; 2], [b, l]: [f32; 2], y: f32, zahl: u32, salz: u32) {
    const F: [Fach; 6] = [farben::ROT, farben::GELB, farben::WEISS, farben::ORANGE, farben::WEINROT, farben::HECKE];
    for i in 0..zahl {
        let (p, q, h) = (w01(salz + i, 1) - 0.5, w01(salz + i, 2) - 0.5, 0.10 + 0.16 * w01(salz + i, 3));
        let r = 0.05 + 0.05 * w01(salz + i, 4);
        let o = [x + p * b, y, z + q * l];
        w.dreh(farben::HECKE, o, &[[r * 0.4, 0.0], [r, 0.6 * h]], 4);
        w.dreh(F[(w01(salz + i, 5) * 6.0) as usize % 6], [o[0], y + 0.6 * h, o[2]], &[[r, 0.0], [r * 0.7, 0.4 * h], [0.0, 0.5 * h]], 5);
    }
}

fn stuhl(w: &mut W, x: f32, z: f32, hin: f32, f: Fach) {
    let (s, c) = (sin(hin), cos(hin));
    let q = |a: f32, y: f32, b: f32| [x + a * c + b * s, y, z - a * s + b * c];
    w.blatt(f, &[q(-0.22, 0.44, -0.2), q(0.22, 0.44, -0.2), q(0.22, 0.44, 0.22), q(-0.22, 0.44, 0.22)], [0.0, 1.0, 0.0]);
    w.blatt(f, &[q(-0.22, 0.46, -0.2), q(0.22, 0.46, -0.2), q(0.22, 0.92, -0.28), q(-0.22, 0.92, -0.28)], [s, 0.0, c]);
    for (a, b) in [(-0.2f32, -0.19f32), (0.2, -0.19), (0.2, 0.2), (-0.2, 0.2)] {
        w.stab(f, q(a, 0.0, b), q(a, 0.44, b), 0.035);
    }
}

/// a wheel of a bicycle: a ring in the y, z plane
fn reif(w: &mut W, o: V, r: f32, n: usize) {
    let e = |i: usize| { let a = i as f32 * core::f32::consts::TAU / n as f32; [o[0], o[1] + r * sin(a), o[2] + r * cos(a)] };
    for i in 0..n {
        w.stab(farben::REIFEN, e(i), e(i + 1), 0.035);
    }
}

fn fahrrad(w: &mut W, x: f32, f: Fach) {
    reif(w, [x, 0.34, -0.52], 0.33, 8);
    reif(w, [x, 0.34, 0.52], 0.33, 8);
    let p = |y: f32, z: f32| [x, y, z];
    for (a, b) in [(p(0.34, -0.52), p(0.32, -0.08)), (p(0.32, -0.08), p(0.82, -0.22)), (p(0.34, -0.52), p(0.78, -0.21)), (p(0.32, -0.08), p(0.78, 0.36)), (p(0.76, -0.2), p(0.80, 0.36)), (p(0.34, 0.52), p(0.98, 0.33))] {
        w.stab(f, a, b, 0.035);
    }
    w.stab(farben::SCHWARZ, [x - 0.24, 1.0, 0.33], [x + 0.24, 1.0, 0.33], 0.03);
    w.kiste(farben::SCHWARZ, [x, -0.24], [0.13, 0.26], [0.86, 0.92]);
}

/// a cone with an uneven foot
fn haufen(w: &mut W, r: f32, h: f32, f: Fach, salz: u32) {
    const N: usize = 14;
    let e = |i: usize, k: usize| -> V {
        let a = (i % N) as f32 * core::f32::consts::TAU / N as f32;
        let u = 1.0 + 0.16 * (w01(salz + (i % N) as u32, k as u32) - 0.5);
        let (q, y) = [(1.0f32, -0.15f32), (0.78, 0.22), (0.42, 0.62), (0.12, 0.96)][k];
        [r * q * u * cos(a), h * y * (0.9 + 0.2 * w01(salz + (i % N) as u32, 7 + k as u32)), r * q * u * sin(a) * 0.86]
    };
    let spitze = [0.0, h, 0.0];
    for i in 0..N {
        for k in 0..3 {
            for t in [[e(i, k), e(i + 1, k), e(i + 1, k + 1)], [e(i, k), e(i + 1, k + 1), e(i, k + 1)]] {
                let mut n = einheit(kreuz(minus(t[1], t[0]), minus(t[2], t[0])));
                if n[1] < 0.0 {
                    n = [-n[0], -n[1], -n[2]];
                }
                w.b.wand(BRUCH, Muster::Farbe(f), &t, n, &[[t[0][0] + 9.0, t[0][2] + 9.0], [t[1][0] + 9.0, t[1][2] + 9.0], [t[2][0] + 9.0, t[2][2] + 9.0]].map(|q| [q[0] * 0.5, (q[1] * 0.25).clamp(0.0, 4.4)]));
            }
        }
        let t = [e(i, 3), e(i + 1, 3), spitze];
        let n = einheit(kreuz(minus(t[1], t[0]), minus(t[2], t[0])));
        w.b.wand(BRUCH, Muster::Farbe(f), &t, if n[1] < 0.0 { [-n[0], -n[1], -n[2]] } else { n }, &[[0.0; 2]; 3]);
    }
}

/// a mast or an arm of lattice from a to b, d thick
fn gitter(w: &mut W, f: Fach, a: V, b: V, d: f32, felder: usize) {
    let r = einheit(minus(b, a));
    let q = if r[1].abs() > 0.8 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let u = einheit(kreuz(r, q));
    let v = kreuz(r, u);
    let e = |t: f32, i: usize| -> V {
        let (p, q) = [(-0.5f32, -0.5f32), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)][i % 4];
        core::array::from_fn(|k| a[k] + (b[k] - a[k]) * t + d * (p * u[k] + q * v[k]))
    };
    for i in 0..4 {
        w.stab(f, e(0.0, i), e(1.0, i), 0.10 * d.max(0.6));
        for k in 0..felder {
            let (s, t) = (k as f32 / felder as f32, (k + 1) as f32 / felder as f32);
            let (i, j) = if k & 1 == 0 { (i, i + 1) } else { (i + 1, i) };
            w.stab(f, e(s, i), e(t, j), 0.06 * d.max(0.6));
        }
    }
    let _ = punkt(r, r);
}

pub fn modell(a: Dingart, v: usize) -> Option<Modell> {
    use Dingart as D;
    zahl(a)?;
    let mut w = W::neu();
    let mut fern = Vec::new();
    let (mut weg, mut wechsel) = (0.007f32, 0.0f32);
    let holz = farben::HOLZ;
    match a {
        D::Muelltonnen => {
            // (grey, blue, brown, yellow lids: two, three or four side by side)
            let n = [3usize, 2, 4][v];
            for i in 0..n {
                let x = (i as f32 - 0.5 * (n - 1) as f32) * 0.68;
                let dreh = 0.06 * (w01(v as u32 * 9 + i as u32, 1) - 0.5);
                let (b, t) = (0.52, 0.58);
                let f = [farben::STAHL_DUNKEL, farben::STAHL_DUNKEL, farben::TUER_GRUEN, farben::STAHL_DUNKEL][(i + v) % 4];
                w.kiste(f, [x, dreh], [b, t], [0.06, 0.96]);
                let d = [farben::GRAU, farben::BLAU, farben::TUER_BRAUN, farben::GELB][(i + 2 * v) % 4];
                w.flaeche(GLATT, d, &[[x - 0.3, 1.0, dreh + 0.33], [x + 0.3, 1.0, dreh + 0.33], [x + 0.3, 1.08, dreh - 0.3], [x - 0.3, 1.08, dreh - 0.3]], [0.0, 1.0, 0.1]);
                w.kiste(d, [x, dreh + 0.01], [0.6, 0.64], [0.93, 1.0]);
                w.rohr(farben::REIFEN, [x - 0.26, 0.1, dreh - 0.26], [x + 0.26, 0.1, dreh - 0.26], 0.1, 6);
            }
        }
        D::Waescheleine => {
            for x in [-2.4f32, 2.4] {
                w.rohr(farben::STAHL, [x, -0.1, 0.0], [x, 1.95, 0.0], 0.03, 5);
                w.stab(farben::STAHL, [x, 1.92, -0.6], [x, 1.92, 0.6], 0.05);
            }
            for (r, z) in [-0.52f32, 0.0, 0.52].into_iter().enumerate() {
                w.stab(farben::WEISS, [-2.4, 1.92, z], [2.4, 1.92, z], 0.012);
                let mut x = -2.2f32;
                let mut i = 0u32;
                while x < 1.8 && (r + v) % 3 != 2 {
                    let k = v as u32 * 57 + r as u32 * 19 + i;
                    let (b, h) = (0.35 + 0.75 * w01(k, 1), 0.45 + 0.75 * w01(k, 2));
                    if w01(k, 3) < 0.82 {
                        let e = (x + b).min(2.25);
                        let s = 0.10 * (w01(k, 4) - 0.5);
                        w.blatt(WAESCHE[(w01(k, 5) * 9.0) as usize % 9], &[[x, 1.92 - h, z + s], [e, 1.92 - h * 0.97, z + s * 1.4], [e, 1.92, z], [x, 1.92, z]], [0.0, 0.05, 1.0]);
                    }
                    x += b + 0.08;
                    i += 1;
                }
            }
        }
        D::Waeschespinne => {
            w.rohr(farben::STAHL_HELL, [0.0, -0.1, 0.0], [0.0, 1.75, 0.0], 0.03, 6);
            let e = |i: usize, r: f32| { let a = i as f32 * core::f32::consts::FRAC_PI_2 + 0.4; [r * cos(a), 1.25 + 0.55 * r, r * sin(a)] };
            for i in 0..4 {
                w.stab(farben::STAHL_HELL, [0.0, 1.25, 0.0], e(i, 1.3), 0.03);
                for (k, r) in [0.75f32, 1.0, 1.25].into_iter().enumerate() {
                    let (p, q) = (e(i, r), e(i + 1, r));
                    w.stab(farben::WEISS, p, q, 0.01);
                    let n = 40 * v as u32 + 4 * i as u32 + k as u32;
                    if v == 0 || w01(n, 1) < 0.55 {
                        let h = 0.35 + 0.5 * w01(n, 2);
                        let (s, t) = (0.08 + 0.2 * w01(n, 3), 0.6 + 0.35 * w01(n, 4));
                        let m = |t: f32, y: f32| [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t - y, p[2] + (q[2] - p[2]) * t];
                        w.blatt(WAESCHE[(w01(n, 5) * 9.0) as usize % 9], &[m(s, h), m(t, h), m(t, 0.0), m(s, 0.0)], [p[0] + q[0], 0.0, p[2] + q[2]]);
                    }
                }
            }
        }
        D::Gartenmoebel => {
            let f = [farben::WEISS, farben::TUER_GRUEN, farben::HOLZ_HELL][v];
            w.kiste(f, [0.0, 0.0], [1.35, 0.85], [0.70, 0.74]);
            for (x, z) in [(-0.6f32, -0.35f32), (0.6, -0.35), (0.6, 0.35), (-0.6, 0.35)] {
                w.kiste(f, [x, z], [0.05, 0.05], [0.0, 0.70]);
            }
            for (x, z, h) in [(-0.36f32, 0.78f32, 3.05f32), (0.4, 0.84, 3.25), (-0.4, -0.8, 0.1), (0.34, -0.76, -0.12)].into_iter().take(if v == 1 { 3 } else { 4 }) {
                stuhl(&mut w, x, z, h, f);
            }
            if v != 1 {
                // (a parasol over it)
                let t = [farben::MARKISE, farben::STOFF_HELL, farben::TUER_BLAU][(v + 1) % 3];
                w.rohr(farben::STAHL_HELL, [0.0, 0.0, 0.0], [0.0, 2.35, 0.0], 0.022, 5);
                for i in 0..8 {
                    let (a, b) = (i as f32 * core::f32::consts::FRAC_PI_4, (i + 1) as f32 * core::f32::consts::FRAC_PI_4);
                    w.blatt(t, &[[0.0, 2.4, 0.0], [1.5 * cos(a), 1.95, 1.5 * sin(a)], [1.5 * cos(b), 1.95, 1.5 * sin(b)]], [cos(0.5 * (a + b)) * 0.4, 0.9, sin(0.5 * (a + b)) * 0.4]);
                }
                weg = 0.005;
            }
        }
        D::Schaukel => {
            let f = [farben::ROT, farben::HOLZ_HELL][v];
            let b = 1.7;
            for x in [-b, b] {
                w.stab(f, [x, -0.1, -0.95], [x, 2.2, 0.0], 0.08);
                w.stab(f, [x, -0.1, 0.95], [x, 2.2, 0.0], 0.08);
            }
            w.stab(f, [-b, 2.2, 0.0], [b, 2.2, 0.0], 0.09);
            for (x, s) in [(-0.75f32, 0.18f32), (0.75, -0.05)] {
                for q in [-0.22f32, 0.22] {
                    w.stab(farben::STAHL_HELL, [x + q, 2.16, 0.0], [x + q, 0.5, s], 0.015);
                }
                w.kiste(farben::SCHWARZ, [x, s], [0.5, 0.2], [0.47, 0.51]);
            }
        }
        D::Rutsche => {
            let f = farben::ROT;
            for x in [-0.28f32, 0.28] {
                w.stab(farben::STAHL_HELL, [x, 0.0, -1.7], [x, 2.3, -1.15], 0.05);
                w.stab(f, [x, 1.7, -1.1], [x, 0.45, 1.3], 0.10);
                w.stab(f, [x, 0.45, 1.3], [x, 0.38, 1.9], 0.10);
            }
            for i in 0..6 {
                let t = (i as f32 + 0.6) / 7.6;
                w.stab(farben::STAHL_HELL, [-0.28, 2.3 * t, -1.7 + 0.55 * t], [0.28, 2.3 * t, -1.7 + 0.55 * t], 0.04);
            }
            w.blatt(farben::STAHL_HELL, &[[-0.27, 1.66, -1.1], [0.27, 1.66, -1.1], [0.27, 0.42, 1.3], [-0.27, 0.42, 1.3]], [0.0, 0.9, 0.45]);
            w.blatt(farben::STAHL_HELL, &[[-0.27, 0.42, 1.3], [0.27, 0.42, 1.3], [0.27, 0.35, 1.9], [-0.27, 0.35, 1.9]], [0.0, 1.0, 0.1]);
            w.stab(farben::STAHL_HELL, [0.0, 0.0, 0.2], [0.0, 1.0, 0.2], 0.06);
        }
        D::Sandkasten => {
            for (x, z, b, l) in [(0.0f32, 1.0f32, 2.2f32, 0.2f32), (0.0, -1.0, 2.2, 0.2), (1.0, 0.0, 0.2, 2.2), (-1.0, 0.0, 0.2, 2.2)] {
                w.kiste(farben::HOLZ_HELL, [x, z], [b, l], [-0.1, 0.28]);
            }
            w.flaeche(GLATT, farben::SAND_SACK, &[[-0.95, 0.18, -0.95], [0.95, 0.18, -0.95], [0.95, 0.18, 0.95], [-0.95, 0.18, 0.95]], [0.0, 1.0, 0.0]);
            w.dreh(farben::SAND_SACK, [0.3, 0.18, 0.2], &[[0.34, 0.0], [0.16, 0.16], [0.0, 0.2]], 8);
            w.dreh(farben::ROT, [-0.45, 0.18, 0.35], &[[0.10, 0.0], [0.13, 0.2]], 8);
            w.kiste(farben::BLAU, [-0.2, -0.45], [0.16, 0.3], [0.18, 0.3]);
        }
        D::Klettergeruest => {
            if v == 0 {
                // (a tower with a roof, a net, a pole)
                for (x, z) in [(-0.8f32, -0.8f32), (0.8, -0.8), (0.8, 0.8), (-0.8, 0.8)] {
                    w.kiste(farben::HOLZ_HELL, [x, z], [0.12, 0.12], [-0.1, 2.9]);
                }
                w.kiste(farben::HOLZ, [0.0, 0.0], [1.7, 1.7], [1.35, 1.45]);
                for z in [-0.8f32, 0.8] {
                    w.kiste(farben::ROT, [0.0, z], [1.5, 0.05], [1.5, 2.0]);
                }
                w.dreh(farben::ROT, [0.0, 2.9, 0.0], &[[1.35, -0.15], [0.0, 0.75]], 4);
                for i in 0..5 {
                    let x = 0.85 + 0.9 * i as f32 / 4.0;
                    w.stab(farben::STOFF_HELL, [x, 1.4 * (1.0 - i as f32 / 4.6), -0.7], [x, 1.4 * (1.0 - i as f32 / 4.6), 0.7], 0.03);
                    let z = -0.7 + 0.35 * i as f32;
                    w.stab(farben::STOFF_HELL, [0.85, 1.4, z], [1.95, 0.0, z], 0.03);
                }
                for i in 0..5 {
                    w.stab(farben::HOLZ, [-0.35, 0.28 * (i + 1) as f32, 0.86 + 0.14 * (4 - i) as f32], [0.35, 0.28 * (i + 1) as f32, 0.86 + 0.14 * (4 - i) as f32], 0.06);
                }
            } else {
                // (a dome of bars)
                let e = |i: usize, k: usize| { let (a, b) = (i as f32 * core::f32::consts::TAU / 8.0 + if k == 1 { 0.39 } else { 0.0 }, [0.0f32, 0.62, 1.15][k]); [1.8 * cos(a) * cos(b), 1.75 * sin(b), 1.8 * sin(a) * cos(b)] };
                let f = |k: usize| [farben::BLAU, farben::ROT, farben::GELB][k];
                for i in 0..8 {
                    for k in 0..3 {
                        w.stab(f(k), e(i, k), e(i + 1, k), 0.045);
                    }
                    for (a, b) in [(e(i, 0), e(i, 1)), (e(i + 1, 0), e(i, 1)), (e(i, 1), e(i, 2)), (e(i, 1), e(i + 1, 2))] {
                        w.stab(f(1), a, b, 0.045);
                    }
                }
            }
            weg = 0.005;
        }
        D::Trampolin => {
            const N: usize = 12;
            let e = |i: usize, r: f32, y: f32| { let a = i as f32 * core::f32::consts::TAU / N as f32; [r * cos(a), y, r * sin(a)] };
            for i in 0..N {
                w.flaeche(GLATT, farben::SCHWARZ, &[[0.0, 0.74, 0.0], e(i, 1.45, 0.78), e(i + 1, 1.45, 0.78)], [0.0, 1.0, 0.0]);
                w.blatt(farben::BLAU, &[e(i, 1.45, 0.8), e(i + 1, 1.45, 0.8), e(i + 1, 1.8, 0.8), e(i, 1.8, 0.8)], [0.0, 1.0, 0.0]);
                w.blatt(farben::BLAU, &[e(i, 1.8, 0.68), e(i + 1, 1.8, 0.68), e(i + 1, 1.8, 0.8), e(i, 1.8, 0.8)], e(2 * i + 1, 1.0, 0.0));
                if i % 2 == 0 {
                    w.stab(farben::STAHL_HELL, e(i, 1.7, 0.0), e(i, 1.7, 0.75), 0.05);
                    w.stab(farben::STAHL_DUNKEL, e(i, 1.85, 0.7), e(i, 1.85, 2.5), 0.05);
                }
                w.stab(farben::STAHL_DUNKEL, e(i, 1.85, 2.48), e(i + 1, 1.85, 2.48), 0.03);
            }
            weg = 0.006;
        }
        D::Tischtennis => {
            w.kiste(farben::TUER_GRUEN, [0.0, 0.0], [1.52, 2.74], [0.70, 0.76]);
            for z in [-0.75f32, 0.75] {
                w.kiste(farben::BETON, [0.0, z], [1.1, 0.16], [-0.1, 0.70]);
            }
            w.kiste(farben::STAHL_HELL, [0.0, 0.0], [1.7, 0.03], [0.76, 0.91]);
            w.kiste(farben::WEISS, [0.0, 0.0], [0.03, 2.7], [0.758, 0.764]);
        }
        D::Kompost => {
            for i in 0..5 {
                let y = 0.18 * i as f32;
                for (x, z, b, l) in [(-0.6f32, 0.5f32, 1.05f32, 0.04f32), (-0.6, -0.5, 1.05, 0.04), (-0.08, 0.0, 0.04, 1.0), (-1.12, 0.0, 0.04, 1.0)] {
                    w.kiste(farben::HOLZ_GRAU, [x, z], [b, l], [y, y + 0.13]);
                }
            }
            w.dreh(farben::HOLZ_DUNKEL, [-0.6, 0.3, 0.0], &[[0.5, 0.0], [0.3, 0.45], [0.0, 0.55]], 7);
            // (a barrel for rain)
            let f = [farben::TUER_GRUEN, farben::BLAU][v];
            w.dreh(f, [0.55, 0.0, 0.0], &[[0.28, 0.0], [0.33, 0.45], [0.28, 0.9], [0.24, 0.9]], 10);
            w.dreh(farben::WASSER, [0.55, 0.8, 0.0], &[[0.27, 0.0], [0.0, 0.0]], 10);
        }
        D::Gewaechshaus => {
            let (a, b, h) = (1.05f32, 1.5f32, 1.55f32);
            for (x, z) in [(-a, -b), (a, -b), (a, b), (-a, b), (-a, 0.0), (a, 0.0)] {
                w.kiste(farben::STAHL_HELL, [x, z], [0.05, 0.05], [0.0, h]);
                w.stab(farben::STAHL_HELL, [x, h, z], [0.0, h + 0.75, z], 0.05);
            }
            w.stab(farben::STAHL_HELL, [0.0, h + 0.75, -b], [0.0, h + 0.75, b], 0.05);
            for x in [-1.0f32, 1.0] {
                w.stab(farben::STAHL_HELL, [x * a, h, -b], [x * a, h, b], 0.05);
                w.blatt(farben::GLAS_HELL, &[[x * a, 0.1, -b], [x * a, 0.1, b], [x * a, h, b], [x * a, h, -b]], [x, 0.0, 0.0]);
                w.blatt(farben::GLAS_HELL, &[[x * a, h, -b], [x * a, h, b], [0.0, h + 0.75, b], [0.0, h + 0.75, -b]], [0.6 * x, 0.8, 0.0]);
            }
            for z in [-1.0f32, 1.0] {
                w.blatt(farben::GLAS_HELL, &[[-a, 0.1, z * b], [a, 0.1, z * b], [a, h, z * b], [0.0, h + 0.75, z * b], [-a, h, z * b]], [0.0, 0.0, z]);
            }
            w.kiste(farben::STAHL, [0.0, b + 0.02], [0.8, 0.03], [0.05, 1.8]);
            w.kiste(farben::STEIN, [0.0, 0.0], [2.2, 3.1], [-0.1, 0.1]);
            weg = 0.004;
        }
        D::Hochbeet => {
            if v == 0 {
                w.kiste_aus(BRETT, farben::HOLZ_GRAU, [0.0, 0.0], [2.2, 1.0], [-0.05, 0.62]);
                w.flaeche(GLATT, farben::HOLZ_DUNKEL, &[[-1.05, 0.63, -0.45], [1.05, 0.63, -0.45], [1.05, 0.63, 0.45], [-1.05, 0.63, 0.45]], [0.0, 1.0, 0.0]);
                blumen(&mut w, [0.0, 0.0], [1.9, 0.75], 0.62, 22, 3);
            } else {
                // (beans on their poles)
                for i in 0..5 {
                    let x = -1.0 + 0.5 * i as f32;
                    w.stab(holz, [x, 0.0, -0.35], [x, 1.9, 0.0], 0.03);
                    w.stab(holz, [x, 0.0, 0.35], [x, 1.9, 0.0], 0.03);
                }
                w.stab(holz, [-1.1, 1.82, 0.0], [1.1, 1.82, 0.0], 0.03);
                laub(&mut w, [0.0, -0.2], [2.1, 0.24], [0.05, 1.55]);
                laub(&mut w, [0.0, 0.2], [2.1, 0.24], [0.05, 1.55]);
            }
        }
        D::Teppichstange => {
            for x in [-1.1f32, 1.1] {
                w.rohr(farben::STAHL_DUNKEL, [x, -0.1, 0.0], [x, 1.9, 0.0], 0.04, 6);
            }
            for y in [1.2f32, 1.88] {
                w.rohr(farben::STAHL_DUNKEL, [-1.1, y, 0.0], [1.1, y, 0.0], 0.03, 5);
            }
            w.blatt(farben::WEINROT, &[[-0.6, 0.75, 0.05], [0.5, 0.75, 0.05], [0.5, 1.92, 0.0], [-0.6, 1.92, 0.0]], [0.0, 0.0, 1.0]);
        }
        D::Misthaufen => {
            haufen(&mut w, 2.3, 1.25, farben::HOLZ_DUNKEL, 71);
            for i in 0..26 {
                let (a, r) = (w01(i, 1) * 6.283, 0.3 + 1.7 * w01(i, 2));
                let y = 1.25 * (1.0 - r / 2.4) + 0.05;
                let (x, z) = (r * cos(a), 0.86 * r * sin(a));
                let b = w01(i, 3) * 6.283;
                w.stab(farben::STROH, [x - 0.25 * cos(b), y + 0.02, z - 0.25 * sin(b)], [x + 0.25 * cos(b), y + 0.1 * w01(i, 4), z + 0.25 * sin(b)], 0.05);
            }
            w.kiste(farben::BETON, [0.0, -2.35], [4.8, 0.2], [-0.2, 1.1]);
            // (a fork in it)
            w.stab(holz, [0.5, 0.9, 0.4], [0.9, 2.2, 0.75], 0.04);
            weg = 0.004;
        }
        D::Schuettgut => {
            haufen(&mut w, 4.4, 2.9, [farben::SAND_SACK, farben::KIES, farben::SCHWARZ][v], 11 + 40 * v as u32);
            weg = 0.003;
        }
        D::Fahrraeder => {
            let n = [5usize, 3][v];
            for i in 0..n {
                let x = (i as f32 - 0.5 * (n - 1) as f32) * 0.62;
                // (hoops)
                w.rohr(farben::STAHL_HELL, [x + 0.12, 0.0, -0.1], [x + 0.12, 0.8, -0.1], 0.025, 5);
                w.rohr(farben::STAHL_HELL, [x + 0.12, 0.0, 0.55], [x + 0.12, 0.8, 0.55], 0.025, 5);
                w.stab(farben::STAHL_HELL, [x + 0.12, 0.8, -0.1], [x + 0.12, 0.8, 0.55], 0.045);
                if w01(i as u32 + 7 * v as u32, 1) < 0.8 {
                    fahrrad(&mut w, x, [farben::ROT, farben::BLAU, farben::SCHWARZ, farben::STAHL_HELL, farben::TUER_GRUEN][(i + v) % 5]);
                }
            }
            weg = 0.012;
        }
        D::Stromkasten => {
            let (b, h) = [(1.15f32, 1.05f32), (0.75, 1.3)][v];
            w.kiste(farben::BETON, [0.0, 0.0], [b + 0.05, 0.38], [-0.1, 0.12]);
            w.kiste(farben::GRAU, [0.0, 0.0], [b, 0.34], [0.12, h]);
            w.kiste(farben::BETON, [0.0, 0.0], [b + 0.08, 0.42], [h, h + 0.05]);
            w.kiste(farben::STAHL_DUNKEL, [0.0, 0.175], [0.015, 0.01], [0.16, h - 0.04]);
            w.kiste(farben::STAHL_DUNKEL, [0.12, 0.18], [0.03, 0.02], [0.55, 0.68]);
        }
        D::Briefkasten => {
            let f = [farben::BLAU, farben::ROT][v];
            if v == 0 {
                w.rohr(farben::STAHL, [0.0, -0.1, -0.1], [0.0, 0.9, -0.1], 0.04, 6);
            } else {
                w.kiste(farben::STAHL, [0.0, -0.05], [0.3, 0.25], [-0.1, 0.55]);
            }
            w.kiste_aus(LACK, f, [0.0, 0.0], [0.5, 0.4], [if v == 0 { 0.8 } else { 0.55 }, 1.42]);
            w.dreh(f, [0.0, 1.42, 0.0], &[[0.32, 0.0], [0.24, 0.09], [0.0, 0.12]], 4);
            w.kiste(farben::SCHWARZ, [0.0, 0.2], [0.34, 0.02], [1.28, 1.32]);
            w.kiste(farben::WEISS, [0.0, 0.2], [0.22, 0.02], [1.0, 1.18]);
        }
        D::Hydrant => {
            w.dreh(farben::ROT, [0.0; 3], &[[0.16, -0.1], [0.16, 0.06], [0.10, 0.10], [0.10, 0.72], [0.14, 0.76], [0.13, 0.86], [0.0, 0.94]], 10);
            w.rohr(farben::STAHL_HELL, [-0.2, 0.62, 0.0], [0.2, 0.62, 0.0], 0.055, 8);
        }
        D::Poller => {
            if v == 0 {
                w.dreh(farben::STAHL_DUNKEL, [0.0; 3], &[[0.07, -0.1], [0.07, 0.78], [0.09, 0.8], [0.09, 0.86], [0.0, 0.95]], 8);
                w.dreh(farben::WEISS, [0.0, 0.62, 0.0], &[[0.073, 0.0], [0.073, 0.1]], 8);
            } else {
                w.dreh(farben::STEIN, [0.0; 3], &[[0.2, -0.1], [0.18, 0.55], [0.12, 0.7], [0.0, 0.74]], 8);
            }
        }
        D::Kiosk => {
            let f = [farben::TUER_GRUEN, farben::STOFF_HELL, farben::WEINROT][v];
            w.kiste(farben::BETON, [0.0, 0.0], [2.8, 2.2], [-0.3, 0.12]);
            w.kiste(f, [0.0, 0.0], [2.6, 2.0], [0.12, 2.45]);
            w.kiste(farben::GLAS, [0.0, 1.005], [2.1, 0.03], [1.05, 2.0]);
            w.kiste(farben::HOLZ_HELL, [0.0, 1.15], [2.2, 0.35], [0.98, 1.05]);
            // (papers before it, an awning, a flat roof that stands over)
            for i in 0..4 {
                w.kiste([farben::WEISS, farben::ROT, farben::GELB, farben::BLAU][(i + v) % 4], [-0.8 + 0.53 * i as f32, 1.03], [0.38, 0.03], [0.42, 0.88]);
            }
            let m = fenster::T_MARKISE[v];
            for s in [1.0f32, -1.0] {
                w.bild(m, [[-1.3, 2.05, 1.95], [1.3, 2.05, 1.95], [1.3, 2.42, 1.0], [-1.3, 2.42, 1.0]], [0.0, s, 0.35 * s]);
            }
            w.kiste(farben::STAHL_DUNKEL, [0.0, 0.0], [3.0, 2.4], [2.45, 2.62]);
            w.kiste(farben::WEISS, [0.0, 0.0], [1.7, 0.12], [2.62, 3.0]);
            w.bild(fenster::T_PLAKAT, [[1.32, 0.5, 0.7], [1.32, 0.5, -0.5], [1.32, 2.1, -0.5], [1.32, 2.1, 0.7]], [1.0, 0.0, 0.0]);
            weg = 0.0036;
        }
        D::Blumenkuebel => {
            match v {
                0 => w.dreh(farben::BETON, [0.0; 3], &[[0.45, -0.05], [0.6, 0.55], [0.5, 0.55], [0.46, 0.42], [0.0, 0.42]], 10),
                1 => w.kiste(farben::BETON, [0.0, 0.0], [1.5, 0.7], [-0.05, 0.5]),
                _ => w.dreh(farben::KAMIN, [0.0; 3], &[[0.28, -0.05], [0.4, 0.5], [0.44, 0.55], [0.34, 0.55], [0.32, 0.45], [0.0, 0.45]], 10),
            }
            match v {
                0 => { laub(&mut w, [0.0, 0.0], [0.8, 0.8], [0.4, 0.95]); blumen(&mut w, [0.0, 0.0], [0.7, 0.7], 0.85, 12, 40); }
                1 => { laub(&mut w, [0.0, 0.0], [1.3, 0.5], [0.45, 0.72]); blumen(&mut w, [0.0, 0.0], [1.2, 0.45], 0.68, 18, 60); }
                _ => { laub(&mut w, [0.0, 0.0], [0.5, 0.5], [0.5, 1.7]); }
            }
        }
        D::Zapfsaeule => {
            w.kiste(farben::BETON, [0.0, 0.0], [2.0, 1.1], [-0.2, 0.16]);
            w.kiste(farben::STAHL_HELL, [0.0, 0.0], [0.95, 0.5], [0.16, 1.75]);
            w.kiste(farben::BLAU, [0.0, 0.0], [1.0, 0.56], [1.75, 2.05]);
            for z in [-1.0f32, 1.0] {
                w.kiste(farben::SCHWARZ, [0.0, z * 0.26], [0.6, 0.02], [1.2, 1.55]);
                for x in [-0.3f32, 0.0, 0.3] {
                    w.kiste([farben::SCHWARZ, farben::GRUEN, farben::GELB][((x + 0.35) * 3.0) as usize % 3], [x, z * 0.28], [0.1, 0.07], [0.62, 0.95]);
                    w.stab(farben::SCHWARZ, [x, 0.65, z * 0.3], [x + 0.05, 0.28, z * 0.42], 0.035);
                }
            }
        }
        D::Einkaufswagen => {
            // (a row of trolleys under a roof of glass)
            for (x, z) in [(-0.6f32, -1.6f32), (0.6, -1.6), (0.6, 1.6), (-0.6, 1.6)] {
                w.kiste(farben::STAHL_HELL, [x, z], [0.06, 0.06], [-0.1, 2.2]);
            }
            w.kiste(farben::GLAS_HELL, [0.0, 0.0], [1.5, 3.6], [2.2, 2.26]);
            for i in 0..7 {
                let z = -1.3 + 0.38 * i as f32;
                let k = |x: f32, y: f32, q: f32| [x, y, z + q];
                w.blatt(farben::STAHL_HELL, &[k(-0.26, 0.55, 0.0), k(0.26, 0.55, 0.0), k(0.28, 0.98, 0.06), k(-0.28, 0.98, 0.06)], [0.0, 0.1, 1.0]);
                w.stab(farben::ROT, k(-0.28, 1.02, 0.08), k(0.28, 1.02, 0.08), 0.035);
                w.stab(farben::STAHL_HELL, k(-0.24, 0.12, 0.0), k(-0.26, 0.98, 0.06), 0.025);
                w.stab(farben::STAHL_HELL, k(0.24, 0.12, 0.0), k(0.26, 0.98, 0.06), 0.025);
            }
        }
        D::Schuttmulde => {
            let f = [farben::GELB, farben::BLAU][v];
            let (u, o, l0, l1, h) = (0.85f32, 0.95f32, 1.2f32, 1.9f32, 1.35f32);
            let p = |x: f32, y: f32, z: f32| [x, y, z];
            for s in [-1.0f32, 1.0] {
                w.blatt(f, &[p(s * u, 0.05, -l0), p(s * u, 0.05, l0), p(s * o, h, l1), p(s * o, h, -l1)], [s, 0.1, 0.0]);
                w.blatt(f, &[p(-u, 0.05, s * l0), p(u, 0.05, s * l0), p(o, h, s * l1), p(-o, h, s * l1)], [0.0, -0.4, s]);
                for z in [-0.7f32, 0.7] {
                    w.stab(f, [s * (u + 0.03), 0.1, z], [s * (o + 0.04), h, z * 1.2], 0.09);
                }
                w.stab(f, [s * o, h, -l1], [s * o, h, l1], 0.08);
            }
            // (rubble in it)
            for i in 0..14 {
                let (x, z) = ((w01(i + 90 * v as u32, 1) - 0.5) * 1.5, (w01(i, 2) - 0.5) * 2.8);
                let g = 0.15 + 0.22 * w01(i, 3);
                w.b.kasten(GLATT, Muster::Farbe([farben::SCHUTT, farben::KAMIN, farben::HOLZ, farben::STEIN][i as usize % 4]), [x, 0.0, z], einheit2(w01(i, 4)), quer2(w01(i, 4)), [g, 0.7 * g], [0.7, 0.95 + 0.4 * w01(i, 5) * (1.0 - z.abs() / 2.0)], false);
            }
            weg = 0.004;
        }
        D::Baukran => {
            // (a slewing crane 34 m high: its jib 30 m, its counterweight behind)
            let f = farben::GELB;
            w.kiste(farben::BETON, [0.0, 0.0], [4.6, 4.6], [-0.4, 0.5]);
            gitter(&mut w, f, [0.0, 0.5, 0.0], [0.0, 32.0, 0.0], 1.3, 18);
            gitter(&mut w, f, [0.0, 33.0, -10.0], [0.0, 33.0, 30.0], 1.0, 24);
            w.kiste(farben::GLAS, [1.15, 0.8], [1.0, 1.3], [30.6, 32.4]);
            w.kiste(f, [1.15, 0.8], [1.1, 1.4], [32.4, 32.55]);
            w.kiste(farben::BETON, [0.0, -8.6], [1.3, 2.4], [30.9, 32.6]);
            gitter(&mut w, f, [0.0, 33.0, 0.0], [0.0, 38.0, 0.0], 0.8, 4);
            for z in [-9.0f32, 14.0, 26.0] {
                w.stab(farben::STAHL_DUNKEL, [0.0, 37.9, 0.0], [0.0, 33.5, z], 0.06);
            }
            w.stab(farben::STAHL_DUNKEL, [0.0, 32.5, 19.0], [0.0, 14.0, 19.0], 0.05);
            w.kiste(farben::STAHL_DUNKEL, [0.0, 19.0], [0.4, 0.4], [13.2, 14.0]);
            let mut q = W::neu();
            q.kiste(f, [0.0, 0.0], [1.0, 1.0], [0.0, 32.5]);
            q.kiste(f, [0.0, 10.0], [0.8, 40.0], [32.6, 33.3]);
            q.kiste(farben::BETON, [0.0, -8.6], [1.3, 2.4], [30.9, 32.6]);
            fern = q.fertig();
            (weg, wechsel) = (0.004, 0.10);
        }
        D::Baustoffe => match v {
            0 => {
                // (pallets of bricks)
                for (x, z, h) in [(-0.8f32, 0.0f32, 1.1f32), (0.55, 0.1, 0.75), (0.5, 1.3, 1.1)] {
                    w.kiste(holz, [x, z], [1.15, 0.95], [0.0, 0.14]);
                    w.b.kasten(super::stoffe::ZIEGEL, Muster::Meter(farben::KAMIN), [x, 0.0, z], U, Z, [0.52, 0.42], [0.14, 0.14 + h], false);
                }
            }
            1 => {
                // (boards, beams, a mixer)
                for i in 0..5 {
                    w.kiste(farben::HOLZ_HELL, [-0.6 + 0.03 * (i % 2) as f32, 0.0], [1.1, 3.4], [0.12 + 0.13 * i as f32, 0.23 + 0.13 * i as f32]);
                }
                let o = [1.1, 0.0, 0.3];
                w.stab(farben::ORANGE, [o[0] - 0.35, 0.0, o[2] - 0.3], [o[0], 0.75, o[2]], 0.06);
                w.stab(farben::ORANGE, [o[0] + 0.35, 0.0, o[2] - 0.3], [o[0], 0.75, o[2]], 0.06);
                w.stab(farben::ORANGE, [o[0], 0.0, o[2] + 0.5], [o[0], 0.75, o[2]], 0.06);
                w.dreh(farben::ORANGE, [o[0], 0.65, o[2]], &[[0.0, 0.0], [0.28, 0.08], [0.36, 0.35], [0.2, 0.75], [0.17, 0.75]], 10);
            }
            _ => {
                // (sand, a barrow, steel mats)
                haufen(&mut w, 1.6, 0.9, farben::SAND_SACK, 33);
                for i in 0..7 {
                    w.stab(farben::ROST, [1.9, 0.08, -1.2 + 0.4 * i as f32], [3.9, 0.08, -1.2 + 0.4 * i as f32], 0.03);
                    w.stab(farben::ROST, [1.95 + 0.32 * i as f32, 0.1, -1.3], [1.95 + 0.32 * i as f32, 0.1, 1.3], 0.03);
                }
            }
        },
        D::Wohnwagen => {
            let f = [farben::WEISS, farben::STOFF_HELL][v];
            w.kiste_aus(LACK, f, [0.0, 0.0], [2.1, 4.4], [0.45, 2.45]);
            w.kiste([farben::BLAU, farben::TUER_BRAUN][v], [0.0, 0.0], [2.13, 4.43], [1.0, 1.12]);
            for z in [-1.4f32, 1.2] {
                for s in [-1.0f32, 1.0] {
                    if s < 0.0 || z > 0.0 {
                        w.kiste(farben::GLAS, [s * 1.055, z], [0.02, 1.0], [1.35, 1.95]);
                    }
                }
            }
            w.kiste(farben::GRAU, [1.06, -1.3], [0.02, 0.7], [0.5, 2.15]);
            w.kiste(farben::GLAS, [0.0, 2.205], [1.6, 0.02], [1.35, 2.0]);
            for s in [-1.0f32, 1.0] {
                w.rad(s * 0.95, 0.32, -0.1, 0.32, 0.18, 10);
            }
            w.stab(farben::STAHL, [-0.5, 0.5, 2.2], [0.0, 0.45, 3.2], 0.07);
            w.stab(farben::STAHL, [0.5, 0.5, 2.2], [0.0, 0.45, 3.2], 0.07);
            w.stab(farben::STAHL, [0.0, 0.0, 3.0], [0.0, 0.6, 3.0], 0.06);
            weg = 0.0036;
        }
        D::Zelt => {
            let f = [farben::BLAU, farben::ORANGE, farben::GRUEN][v];
            let (a, b, h) = (1.3f32, 1.7f32, 1.55f32);
            for s in [-1.0f32, 1.0] {
                w.blatt(f, &[[s * a, 0.0, -b], [s * a, 0.0, b], [0.0, h, 0.8 * b], [0.0, h, -0.8 * b]], [s * h, a, 0.0]);
                w.blatt(f, &[[-a, 0.0, s * b], [a, 0.0, s * b], [0.0, h, s * 0.8 * b]], [0.0, 0.2, s]);
            }
            w.flaeche(GLATT, farben::SCHWARZ, &[[-0.35, 0.02, b + 0.01], [0.35, 0.02, b + 0.01], [0.0, 1.1, b - 0.22]], [0.0, 0.2, 1.0]);
        }
        D::Steg => {
            // (boards on piles, 9 m out; a ladder, two bollards)
            for i in 0..23 {
                w.kiste([farben::HOLZ_GRAU, farben::HOLZ][(i % 3 == 1) as usize], [0.0, -0.8 + 0.42 * i as f32], [1.8, 0.38], [0.42, 0.48]);
            }
            for x in [-0.75f32, 0.75] {
                w.stab(holz, [x, 0.36, -0.9], [x, 0.36, 8.6], 0.12);
                for z in [0.8f32, 3.6, 6.4, 8.5] {
                    w.rohr(farben::HOLZ_DUNKEL, [x * 1.12, -2.6, z], [x * 1.12, if z > 8.0 { 1.1 } else { 0.5 }, z], 0.10, 6);
                }
            }
            weg = 0.0036;
        }
        _ => {}
    }
    Some(Modell { nah: w.fertig(), fern, weg, wechsel })
}

fn einheit2(t: f32) -> (f32, f32) {
    (cos(t * 3.1), sin(t * 3.1))
}

fn quer2(t: f32) -> (f32, f32) {
    let u = einheit2(t);
    (-u.1, u.0)
}

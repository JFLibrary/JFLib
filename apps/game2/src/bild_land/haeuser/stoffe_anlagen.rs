// bild_land/haeuser/stoffe_anlagen -- the materials of works, yards, baths (Stoff(8, ..)): worn paint, zinc, rust; the water of a sewage works and of a
// pool, a pool's tiles; what lies in heaps; scrap; a grating; small signs.  Painted here, as stoffe.rs paints the towns'

use alloc::vec;
use alloc::vec::Vec;

use game2_core::munster::wurf;
use physics::math::{clamp, sincos, sqrt};

use super::farben;
use super::form::Bruch;
use crate::bild_land::{Fein, Stoff, Stoffbild};

const A: u8 = 8;
/// paint that has stood outside for years, sheet dipped in zinc, sheet that rusts: colours of farben.rs, their patterns in metres
pub const LACKIERT: Stoff = Stoff(A, 0);
pub const VERZINKT: Stoff = Stoff(A, 1);
pub const ROSTIG: Stoff = Stoff(A, 2);
/// water: clear and dark, brown with bubbles, grey with scum; in all three `JE_WASSER` m a repeat
pub const KLAR: Stoff = Stoff(A, 3);
pub const BELEBT: Stoff = Stoff(A, 4);
pub const SCHLAMM: Stoff = Stoff(A, 5);
/// a pool's: one sees the ground through it
pub const BADEWASSER: Stoff = Stoff(A, 6);
/// a pool's tiles (JE_WASSER m a repeat), the dark ones of its lanes
pub const KACHEL: Stoff = Stoff(A, 7);
pub const KACHEL_BLAU: Stoff = Stoff(A, 8);
/// a grating one walks on (1 m a repeat)
pub const GITTERROST: Stoff = Stoff(A, 9);
/// what lies in heaps: JE_HAUFEN m a repeat, v up the slope
pub const SAND: Stoff = Stoff(A, 10);
pub const KIES: Stoff = Stoff(A, 11);
pub const SCHOTTER: Stoff = Stoff(A, 12);
pub const KOHLE: Stoff = Stoff(A, 13);
pub const ERDE: Stoff = Stoff(A, 14);
pub const SALZ: Stoff = Stoff(A, 15);
pub const RINDE: Stoff = Stoff(A, 16);
/// a tangle of metal, broken bricks and concrete, old timber (JE_HAUFEN m a repeat)
pub const SCHROTT: Stoff = Stoff(A, 17);
pub const TRUEMMER: Stoff = Stoff(A, 18);
pub const ALTHOLZ: Stoff = Stoff(A, 19);
/// signs and boards, 4 x 4 of them (`Schild`)
pub const SCHILDER: Stoff = Stoff(A, 20);

pub const JE_WASSER: f32 = 6.0;
pub const JE_HAUFEN: f32 = 4.0;

/// one of the sheet's signs: its column, its row
#[derive(Clone, Copy, Debug)]
pub struct Schild(pub u8, pub u8);

pub const S_STROM: Schild = Schild(0, 0);
pub const S_PARKEN: Schild = Schild(1, 0);
pub const S_ROLLSTUHL: Schild = Schild(2, 0);
pub const S_VERBOTEN: Schild = Schild(3, 0);
pub const S_PREISE: Schild = Schild(0, 1);
pub const S_TARIF: Schild = Schild(1, 1);
pub const S_ROTWEISS: Schild = Schild(2, 1);
pub const S_SPIELSTAND: Schild = Schild(0, 2);
pub const S_LADEN: Schild = Schild(1, 2);
pub const S_ORDNUNG: Schild = Schild(2, 2);

impl Schild {
    /// a place on it: from the left, from below (0 .. 1)
    pub fn an(self, u: f32, v: f32) -> [f32; 2] {
        [(self.0 as f32 + 0.01 + 0.98 * u) / 4.0, (self.1 as f32 + 0.99 - 0.98 * v) / 4.0]
    }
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

/// stones of a pattern that comes back after p squares: how far from the edge between the two nearest, whose it is, which way it leans
fn steine(u: f64, v: f64, p: i64, samen: u64) -> (f64, f64, [f64; 2]) {
    let (x, y) = (u * p as f64, v * p as f64);
    let (i, k) = (x as i64, y as i64);
    let (mut a, mut b, mut wer, mut hin) = (9.0f64, 9.0f64, 0.0, [0.0; 2]);
    for dk in -1..=1 {
        for di in -1..=1 {
            let (s, t) = ((i + di).rem_euclid(p), (k + dk).rem_euclid(p));
            let (cx, cy) = ((i + di) as f64 + 0.15 + 0.7 * wurf(s, t, samen), (k + dk) as f64 + 0.15 + 0.7 * wurf(s, t, samen + 1));
            let d = sqrt((x - cx) * (x - cx) + (y - cy) * (y - cy));
            if d < a {
                (b, a, wer) = (a, d, wurf(s, t, samen + 2));
                hin = [(x - cx) * (wurf(s, t, samen + 3) - 0.5), (y - cy) * (wurf(s, t, samen + 4) - 0.5)];
            } else if d < b {
                b = d;
            }
        }
    }
    (b - a, wer, hin)
}

/// normals (RGBA, linear) of n x n heights that repeat
fn normalen(h: &[f32], n: usize, tief: f64) -> Vec<u8> {
    let mut aus = vec![255u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let q = |dx: usize, dy: usize| h[((y + dy) % n) * n + (x + dx) % n] as f64;
            let (nx, ny) = ((q(n - 1, 0) - q(1, 0)) * tief, (q(0, 1) - q(0, n - 1)) * tief);
            let l = sqrt(nx * nx + ny * ny + 1.0);
            for (k, v) in [nx / l, ny / l, 1.0 / l].into_iter().enumerate() {
                aus[(y * n + x) * 4 + k] = ((v * 0.5 + 0.5) * 255.0 + 0.5) as u8;
            }
        }
    }
    aus
}

/// a picture and its relief at once: colour (sRGB) and height at (u, v: down the picture)
fn bild(n: usize, tief: f64, rau: f32, f: impl Fn(f64, f64) -> ([f64; 3], f64)) -> Stoffbild {
    let (mut p, mut h) = (vec![255u8; n * n * 4], vec![0.0f32; n * n]);
    for y in 0..n {
        for x in 0..n {
            let (c, hoch) = f((x as f64 + 0.5) / n as f64, (y as f64 + 0.5) / n as f64);
            for k in 0..3 {
                p[(y * n + x) * 4 + k] = (clamp(c[k], 0.0, 1.0) * 255.0 + 0.5) as u8;
            }
            h[y * n + x] = hoch as f32;
        }
    }
    let mut s = Stoffbild::bild(n, p);
    (s.rau, s.relief) = (rau, Some((n, normalen(&h, n, tief))));
    s
}

/// a finer pattern (0.5: nothing changes), `meter` a repeat where a repeat of the picture is `ganz`
fn fein(ganz: f32, meter: f32, stark: f32, tief: f64, bis: [f32; 2], f: impl Fn(f64, f64) -> ([f64; 3], f64)) -> Fein {
    const N: usize = 256;
    let (mut farbe, mut h) = (vec![255u8; N * N * 4], vec![0.0f32; N * N]);
    for y in 0..N {
        for x in 0..N {
            let (c, hoch) = f((x as f64 + 0.5) / N as f64, (y as f64 + 0.5) / N as f64);
            for k in 0..3 {
                farbe[(y * N + x) * 4 + k] = (clamp(c[k], 0.0, 1.0) * 255.0 + 0.5) as u8;
            }
            h[y * N + x] = hoch as f32;
        }
    }
    // (as a whole it changes nothing)
    for k in 0..3 {
        let m = (0..N * N).map(|i| farbe[i * 4 + k] as f64).sum::<f64>() / (N * N) as f64;
        for i in 0..N * N {
            farbe[i * 4 + k] = clamp(farbe[i * 4 + k] as f64 + 127.5 - m, 0.0, 255.0) as u8;
        }
    }
    Fein { n: N, farbe, normal: normalen(&h, N, tief), mal: ganz / meter, stark, bis }
}

fn grau(v: f64) -> [f64; 3] {
    [v; 3]
}

fn misch(a: [f64; 3], b: [f64; 3], k: f64) -> [f64; 3] {
    let k = clamp(k, 0.0, 1.0);
    core::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

/// ripples that repeat: a sum of waves of whole numbers
fn wellen(u: f64, v: f64, w: &[(f64, f64, f64, f64)]) -> f64 {
    w.iter().map(|(a, b, p, h)| h * sincos(core::f64::consts::TAU * (a * u + b * v) + p).0).sum()
}

const NAH: [f32; 2] = [40.0, 150.0];

pub fn stoffe() -> Vec<Stoffbild> {
    let mut v = Vec::new();
    let mit = |f: Fein, rau: f32, metall: f32| { let mut s = Stoffbild::wie(0); (s.fein, s.rau, s.metall) = (Some(f), rau, metall); s };
    // ---- paint: dirt in its corners, scratches, chips with rust under them, runs of water
    let mut s = Stoffbild::bild(farben::N, farben::bild());
    s.rau = 0.55;
    s.fein = Some(fein(farben::WEIT, 2.4, 0.62, 0.7, NAH, |u, v| {
        let schmutz = 0.5 * kachel(u, v, 4, 700) + 0.35 * kachel(u, v, 13, 701) + 0.2 * kachel(u, v, 90, 702);
        let lauf = kachel(u, v * 0.12, 70, 703) * clamp(0.5 + 1.4 * kachel(u, v, 5, 704), 0.0, 1.0);
        let ab = 0.62 * kachel(u, v, 73, 706) + 0.34 * kachel(u, v, 23, 705) + 0.24 * kachel(u, v, 5, 708);
        let kratzer = kachel((u + 0.37 * v).br(), (v * 0.06).br(), 128, 707) > 0.47;
        if ab > 0.42 { ([0.46, 0.37, 0.30], 0.6) } else { (grau(0.52 + 0.32 * schmutz + 0.22 * lauf + if kratzer { 0.12 } else { 0.0 }), if ab > 0.40 { 0.8 } else { 1.0 }) }
    }));
    v.push(s);
    // ---- zinc: its flowers, white bloom, runs
    v.push(mit(fein(farben::WEIT, 1.6, 0.55, 0.25, NAH, |u, v| {
        let (d, w, _) = steine(u, v, 26, 710);
        let bluete = 0.5 * kachel(u, v, 6, 713) + 0.3 * kachel(u, v, 31, 714);
        let lauf = 0.3 * kachel(u, v * 0.15, 60, 715);
        (grau(0.42 + 0.17 * w + 0.35 * bluete + lauf - if d < 0.05 { 0.05 } else { 0.0 }), 0.5 + 0.2 * w)
    }), 0.48, 0.55));
    // ---- rust: scales, runs, here and there what is left of the paint
    v.push(mit(fein(farben::WEIT, 2.0, 0.90, 1.1, NAH, |u, v| {
        let q = 0.6 * kachel(u, v, 7, 720) + 0.45 * kachel(u, v, 27, 721) + 0.35 * kachel(u, v, 110, 722);
        let lauf = 0.5 * kachel(u, v * 0.10, 48, 723);
        (if q > 0.28 { [0.62, 0.50, 0.42] } else { [0.56 + 0.5 * q + 0.3 * lauf, 0.46 + 0.42 * q + 0.26 * lauf, 0.38 + 0.35 * q + 0.2 * lauf] }, 0.5 + q)
    }), 0.92, 0.0));
    // ---- clear water, dark: a few leaves, a film of dust that the wind has pushed together
    let kraus = [(3.0, 1.0, 0.3, 0.30), (2.0, -3.0, 1.9, 0.24), (5.0, 2.0, 4.0, 0.17), (-4.0, 5.0, 2.2, 0.15), (9.0, 4.0, 0.8, 0.08), (7.0, -8.0, 5.1, 0.08), (13.0, 9.0, 3.1, 0.04)];
    v.push(bild(256, 0.55, 0.07, |u, v| {
        let q = 0.5 * kachel(u, v, 3, 730) + 0.35 * kachel(u, v, 9, 731);
        let staub = clamp((kachel(u, v, 5, 732) + 0.5 * kachel(u, v, 40, 733) - 0.30) * 3.0, 0.0, 1.0);
        (misch([0.175 + 0.06 * q, 0.235 + 0.06 * q, 0.180 + 0.05 * q], [0.36, 0.36, 0.27], 0.35 * staub), wellen(u, v, &kraus))
    }));
    // ---- air comes up through it: brown, foam in streaks and rings
    v.push(bild(512, 2.0, 0.38, |u, v| {
        let zieh = (u + 0.05 * kachel(u, v, 6, 740) + 1.0).br();
        let (d, w, _) = steine(zieh, v, 34, 741);
        let (e, _, _) = steine(u, v, 90, 745);
        let auf = 0.5 * kachel(u, v, 4, 748) + 0.4 * kachel(u, v, 11, 749) + 0.25 * kachel(u, v, 37, 750);
        // (foam where it wells up: the skins of its bubbles)
        let schaum = clamp((auf + 0.02) * 4.0, 0.0, 1.0);
        let haut = clamp(1.0 - 7.0 * d, 0.0, 1.0).max(0.7 * clamp(1.0 - 5.0 * e, 0.0, 1.0));
        let grund = [0.330 + 0.14 * auf, 0.255 + 0.11 * auf, 0.165 + 0.08 * auf];
        (misch(misch(grund, [0.52, 0.43, 0.30], 0.6 * schaum), [0.74, 0.66, 0.52], schaum * haut * (0.55 + 0.45 * w)), 0.45 * auf + schaum * (0.10 + 0.25 * haut))
    }));
    // ---- what comes in: grey brown, scum in rafts, fat
    v.push(bild(256, 0.8, 0.22, |u, v| {
        let q = 0.5 * kachel(u, v, 3, 760) + 0.4 * kachel(u, v, 8, 761) + 0.3 * kachel(u, v, 29, 762);
        let floss = clamp((q - 0.10) * 7.0, 0.0, 1.0);
        let korn = kachel(u, v, 110, 763);
        (misch([0.250, 0.225, 0.175], [0.400 + 0.12 * korn, 0.350 + 0.12 * korn, 0.265 + 0.1 * korn], floss), 0.35 * floss + 0.10 * korn * floss + 0.10 * wellen(u, v, &kraus))
    }));
    // ---- a pool's surface
    let mut s = bild(256, 0.75, 0.05, |u, v| { let h = wellen(u, v, &kraus); ([0.24 + 0.05 * h, 0.62 + 0.07 * h, 0.70 + 0.07 * h], h) });
    s.rgba.chunks_exact_mut(4).for_each(|p| p[3] = 118);
    s.misch = true;
    v.push(s);
    // ---- tiles of 15 cm under water: a net of light runs over them
    let netz = |u: f64, v: f64| {
        let (x, y) = (u + 0.045 * wellen(u, v, &[(2.0, 1.0, 0.0, 0.5), (-1.0, 3.0, 1.0, 0.5), (4.0, -3.0, 2.0, 0.25)]), v + 0.045 * wellen(u, v, &[(1.0, -2.0, 2.0, 0.5), (3.0, 1.0, 0.4, 0.5), (3.0, 4.0, 1.0, 0.25)]));
        let (d, _, _) = steine((x + 1.0).br(), (y + 1.0).br(), 7, 770);
        let (e, _, _) = steine((y + 1.4).br(), (x + 1.7).br(), 11, 774);
        let l = |d: f64, b: f64| { let q = clamp(1.0 - d / b, 0.0, 1.0); q * q };
        l(d, 0.30) + 0.6 * l(e, 0.30)
    };
    v.push(bild(512, 0.35, 0.35, |u, v| {
        let (p, q) = ((u * 40.0).br(), (v * 40.0).br());
        let t = wurf((u * 40.0) as i64, (v * 40.0) as i64, 780);
        let fuge = p < 0.07 || q < 0.07;
        let l = 0.20 * netz(u, v);
        let c = if fuge { [0.42, 0.63, 0.68] } else { [0.47 + 0.05 * t, 0.72 + 0.04 * t, 0.78 + 0.03 * t] };
        ([c[0] + l, c[1] + 0.9 * l, c[2] + 0.75 * l], if fuge { 0.0 } else { 1.0 })
    }));
    let mut s = Stoffbild::wie(7);
    (s.farbe, s.rau) = ([0.10, 0.17, 0.34], 0.35);
    v.push(s);
    // ---- a grating: bars every 33 mm, a rod across every 100 mm (its holes let one see through)
    let mut p = vec![255u8; 256 * 256 * 4];
    for y in 0..256usize {
        for x in 0..256usize {
            let (a, b) = ((x % 16) as i32, (y % 64) as i32);
            let da = a < 5 || b < 9;
            let c = if a < 5 { 150 + 8 * a } else { 128 };
            p[(y * 256 + x) * 4..(y * 256 + x) * 4 + 4].copy_from_slice(&[c as u8, (c + 3) as u8, (c + 5) as u8, if da { 255 } else { 0 }]);
        }
    }
    let mut s = Stoffbild::bild(256, p);
    (s.maske, s.beidseitig, s.rau, s.metall) = (true, true, 0.55, 0.3);
    v.push(s);
    // ---- heaps: grains of their size; what has trickled down lies in streaks, coarser at the foot
    struct Korn { hell: [f64; 3], dunkel: [f64; 3], je: i64, rau: f32, tief: f64, streu: f64 }
    for (n, k) in [
        Korn { hell: [0.80, 0.69, 0.49], dunkel: [0.68, 0.57, 0.39], je: 110, rau: 0.96, tief: 0.5, streu: 0.12 },
        Korn { hell: [0.64, 0.60, 0.54], dunkel: [0.48, 0.45, 0.41], je: 34, rau: 0.90, tief: 1.7, streu: 0.42 },
        Korn { hell: [0.56, 0.56, 0.57], dunkel: [0.38, 0.38, 0.40], je: 20, rau: 0.88, tief: 2.4, streu: 0.40 },
        Korn { hell: [0.17, 0.17, 0.18], dunkel: [0.085, 0.085, 0.095], je: 17, rau: 0.50, tief: 2.6, streu: 0.50 },
        Korn { hell: [0.42, 0.32, 0.22], dunkel: [0.29, 0.215, 0.15], je: 46, rau: 0.98, tief: 1.5, streu: 0.30 },
        Korn { hell: [0.90, 0.90, 0.88], dunkel: [0.78, 0.77, 0.74], je: 90, rau: 0.75, tief: 0.5, streu: 0.10 },
        Korn { hell: [0.45, 0.30, 0.19], dunkel: [0.27, 0.17, 0.11], je: 24, rau: 0.97, tief: 2.0, streu: 0.50 },
    ].into_iter().enumerate() {
        let z = 800 + 10 * n as u64;
        let mut s = bild(256, 1.1, k.rau, |u, v| {
            // (v down the picture: down the slope)
            let bahn = 0.55 * kachel(u, 0.0, 26, z) + 0.45 * kachel(u, (v * 0.5).br(), 60, z + 1);
            let rinne = 0.6 * kachel((u + 0.02 * kachel(u, v, 7, z + 2) + 1.0).br(), v * 0.25, 40, z + 3);
            let q = 0.4 * kachel(u, v, 5, z + 4) + 0.3 * kachel(u, v, 17, z + 5) + 0.25 * kachel(u, v, 70, z + 6);
            (misch(k.dunkel, k.hell, 0.5 + 0.7 * bahn + 0.8 * q + 0.5 * rinne), 0.7 * rinne + 0.5 * q)
        });
        s.fein = Some(fein(JE_HAUFEN, 1.0, 0.85, k.tief, [28.0, 110.0], |u, v| {
            let (d, w, hin) = steine(u, v, k.je, z + 7);
            let q = kachel(u, v, 128, z + 9);
            let rund = clamp(d * 3.0, 0.0, 1.0);
            (grau(0.50 + k.streu * (w - 0.5) + 0.12 * q - 0.22 * (1.0 - rund) + 0.35 * hin[1]), rund * (0.6 + 0.5 * w) + hin[0] + hin[1])
        }));
        v.push(s);
    }
    // ---- a tangle: long and flat pieces over each other, the later ones on top
    let wirr = |stueck: usize, z: u64, farben: &'static [[f64; 3]], lang: [f64; 2], breit: [f64; 2], tief: f64, rau: f32, grund: [f64; 3]| {
        let t: Vec<([f64; 2], [f64; 2], [f64; 2], [f64; 3], f64, bool)> = (0..stueck).map(|i| {
            let w = |k: u64| wurf(i as i64, k as i64, z);
            let r = sincos(w(1) * core::f64::consts::TAU);
            let l = lang[0] + (lang[1] - lang[0]) * w(2) * w(2);
            let b = breit[0] + (breit[1] - breit[0]) * w(3) * w(3);
            let c = farben[(w(4) * farben.len() as f64) as usize % farben.len()].map(|v| v * (0.75 + 0.5 * w(5)));
            ([w(6), w(7)], [r.0, r.1], [0.5 * l, 0.5 * b], c, i as f64 / stueck as f64, w(8) < 0.5)
        }).collect();
        bild(512, tief, rau, |u, v| {
            let v0 = v;
            let mut c = grund.map(|v: f64| v * (0.9 + 0.5 * kachel(u, v0, 40, z + 21)));
            let mut h = 0.0;
            for (m, r, g, f, oben, rund) in &t {
                let d = |a: f64, b: f64| { let q = a - b; if q > 0.5 { q - 1.0 } else if q < -0.5 { q + 1.0 } else { q } };
                let (x, y) = (d(u, m[0]), d(v, m[1]));
                let (a, b) = ((x * r[1] + y * r[0]).abs(), x * r[0] - y * r[1]);
                if a < g[0] && b.abs() < g[1] {
                    let q = b / g[1];
                    // (a pipe is round, a sheet is bent a little)
                    let steht = if *rund { sqrt((1.0 - q * q).max(0.0)) } else { 0.75 + 0.2 * q };
                    let rand = (g[0] - a).min(g[1] - b.abs()) < 0.0022;
                    let k = 0.9 + 0.35 * kachel(u, v, 60, z + 20) + if *rund { 0.28 * (0.5 - q) - 0.1 } else { 0.0 };
                    c = f.map(|v| v * k * if rand { 0.6 } else { 1.0 });
                    h = oben * 2.2 + steht * g[1] * 14.0;
                }
            }
            (c, h)
        })
    };
    v.push(wirr(260, 900, &[[0.40, 0.26, 0.18], [0.33, 0.21, 0.15], [0.46, 0.32, 0.23], [0.37, 0.27, 0.21], [0.42, 0.40, 0.38], [0.50, 0.49, 0.47], [0.29, 0.28, 0.28], [0.35, 0.30, 0.26], [0.28, 0.32, 0.36], [0.43, 0.24, 0.19], [0.38, 0.35, 0.31], [0.31, 0.23, 0.18]], [0.05, 0.42], [0.010, 0.10], 1.6, 0.7, [0.17, 0.13, 0.10]));
    v.push(wirr(420, 930, &[[0.52, 0.32, 0.25], [0.58, 0.38, 0.30], [0.60, 0.59, 0.56], [0.52, 0.51, 0.49], [0.66, 0.63, 0.57], [0.46, 0.28, 0.22]], [0.025, 0.11], [0.025, 0.09], 1.8, 0.95, [0.36, 0.31, 0.26]));
    v.push(wirr(240, 960, &[[0.46, 0.36, 0.26], [0.55, 0.45, 0.33], [0.40, 0.37, 0.33], [0.34, 0.25, 0.18], [0.60, 0.58, 0.54], [0.36, 0.42, 0.40]], [0.10, 0.50], [0.012, 0.05], 1.5, 0.92, [0.20, 0.16, 0.12]));
    v.push(schilder());
    v
}

/// the sheet of signs
fn schilder() -> Stoffbild {
    const N: usize = 512;
    const Z: usize = N / 4;
    let mut p = vec![255u8; N * N * 4];
    // (how far from a line between two places)
    let strich = |x: f64, y: f64, a: [f64; 2], b: [f64; 2]| { let (dx, dy) = (b[0] - a[0], b[1] - a[1]); let t = clamp(((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy), 0.0, 1.0); let (u, v) = (x - a[0] - t * dx, y - a[1] - t * dy); sqrt(u * u + v * v) };
    let weiss = [0.90, 0.90, 0.88];
    let blau = [0.10, 0.25, 0.55];
    // (a number of seven bars at x, y, h high)
    let ziffer = |x: f64, y: f64, n: usize, px: f64, py: f64, h: f64| -> bool {
        const BAR: [u8; 10] = [0x77, 0x24, 0x5D, 0x6D, 0x2E, 0x6B, 0x7B, 0x25, 0x7F, 0x6F];
        let b = 0.5 * h;
        let s = [([0.0, h], [b, h]), ([0.0, b], [0.0, h]), ([b, b], [b, h]), ([0.0, b], [b, b]), ([0.0, 0.0], [0.0, b]), ([b, 0.0], [b, b]), ([0.0, 0.0], [b, 0.0])];
        s.iter().enumerate().any(|(i, l)| BAR[n % 10] >> i & 1 == 1 && strich(x - px, y - py, l.0, l.1) < 0.09 * h)
    };
    for y in 0..N {
        for x in 0..N {
            let (s, r) = (x / Z, y / Z);
            let (u, v) = ((x % Z) as f64 / (Z - 1) as f64, 1.0 - (y % Z) as f64 / (Z - 1) as f64);
            let rand = u.min(1.0 - u).min(v.min(1.0 - v));
            let zeile = |ab: f64, bis: f64, je: f64, lang: f64| v > ab && v < bis && ((v - ab) / je).br() < 0.5 && u > 0.12 && u < 0.12 + lang * (0.55 + 0.45 * wurf(((v - ab) / je) as i64, s as i64 * 7 + r as i64, 991)) && wurf((u * 40.0) as i64, ((v - ab) / je) as i64, 992) > 0.16;
            let c = match (s, r) {
                // (a yellow triangle, its flash of lightning)
                (0, 0) => {
                    let d = [([0.05, 0.10], [0.95, 0.10]), ([0.95, 0.10], [0.5, 0.92]), ([0.5, 0.92], [0.05, 0.10])];
                    let drin = v > 0.10 && (u - 0.5).abs() < 0.45 * (0.92 - v) / 0.82;
                    let blitz = [([0.56, 0.72], [0.42, 0.46]), ([0.42, 0.46], [0.58, 0.44]), ([0.58, 0.44], [0.46, 0.18])];
                    if !drin { weiss } else if d.iter().any(|l| strich(u, v, l.0, l.1) < 0.05) || blitz.iter().any(|l| strich(u, v, l.0, l.1) < 0.035) { [0.08; 3] } else { [0.92, 0.72, 0.08] }
                }
                (1, 0) => {
                    let bogen = { let (a, b) = ((u - 0.52) / 0.21, (v - 0.64) / 0.17); let d = sqrt(a * a + b * b); u > 0.48 && (0.52..1.0).contains(&d) };
                    if rand < 0.03 || (0.34..0.46).contains(&u) && (0.16..0.81).contains(&v) || (0.44..0.54).contains(&u) && ((0.725..0.81).contains(&v) || (0.47..0.555).contains(&v)) || bogen { weiss } else { blau }
                }
                (2, 0) => {
                    // (head, back, seat, leg; the wheel)
                    let (a, b) = (u - 0.44, v - 0.36);
                    let d = sqrt(a * a + b * b);
                    let kopf = { let (a, b) = (u - 0.42, v - 0.84); a * a + b * b < 0.0050 };
                    let glied = [([0.42, 0.72], [0.45, 0.46]), ([0.45, 0.46], [0.64, 0.46]), ([0.64, 0.46], [0.72, 0.22]), ([0.72, 0.22], [0.80, 0.24]), ([0.43, 0.62], [0.60, 0.60])].iter().any(|l| strich(u, v, l.0, l.1) < 0.040);
                    if rand < 0.03 || kopf || glied || (0.20..0.26).contains(&d) && !(a > 0.02 && b > 0.0) { weiss } else { blau }
                }
                (3, 0) => {
                    let (a, b) = (u - 0.5, v - 0.56);
                    let d = sqrt(a * a + b * b);
                    let mann = d < 0.30 && (strich(u, v, [0.5, 0.66], [0.5, 0.40]) < 0.055 || { let b = v - 0.76; a * a + b * b < 0.0028 });
                    if (0.31..0.39).contains(&d) || d < 0.31 && (a + b).abs() < 0.045 { [0.70, 0.10, 0.09] } else if mann || zeile(0.03, 0.13, 0.05, 0.75) { [0.12; 3] } else { weiss }
                }
                // (prices: four rows of figures)
                (0, 1) => {
                    let z = (v * 4.6) as usize;
                    let q = v * 4.6 - z as f64;
                    if z > 3 { if q < 0.5 && u > 0.1 && u < 0.9 { [0.86, 0.84, 0.80] } else { [0.13, 0.26, 0.44] } }
                    else if u > 0.5 && (0..3).any(|k| ziffer(u, q * 0.25, (wurf(z as i64, k, 993) * 10.0) as usize, 0.55 + 0.13 * k as f64, 0.05, 0.13)) { [0.95, 0.80, 0.42] }
                    else if (0.1..0.44).contains(&u) && (0.30..0.62).contains(&q) { [0.80; 3] } else { [0.09, 0.10, 0.12] }
                }
                (1, 1) => if v > 0.74 { if zeile(0.80, 0.92, 0.12, 0.7) { weiss } else { blau } } else if zeile(0.08, 0.70, 0.085, 0.78) { [0.18; 3] } else { weiss },
                (2, 1) => if ((u + 0.5 * v) * 4.0).br() < 0.5 { [0.74, 0.12, 0.10] } else { weiss },
                (3, 1) => if ((u + v) * 4.0).br() < 0.5 { [0.90, 0.70, 0.08] } else { [0.10; 3] },
                // (home, guests: figures that shine a little)
                (0, 2) => if ziffer(u, v, 2, 0.16, 0.26, 0.40) || ziffer(u, v, 1, 0.64, 0.26, 0.40) || (u - 0.5).abs() < 0.02 && ((v - 0.36).abs() < 0.025 || (v - 0.56).abs() < 0.025) { [0.98, 0.76, 0.22] } else if zeile(0.80, 0.90, 0.10, 0.76) { [0.82; 3] } else { [0.07, 0.08, 0.09] },
                (1, 2) => {
                    let blitz = [([0.58, 0.80], [0.40, 0.50]), ([0.40, 0.50], [0.60, 0.48]), ([0.60, 0.48], [0.44, 0.18])];
                    if blitz.iter().any(|l| strich(u, v, l.0, l.1) < 0.04) { weiss } else { [0.12, 0.45, 0.30] }
                }
                (2, 2) => if v > 0.80 { [0.14, 0.40, 0.52] } else if zeile(0.06, 0.76, 0.07, 0.80) { [0.20; 3] } else { [0.88, 0.88, 0.84] },
                (3, 2) => if (v * 10.0).br() < 0.12 && u < 0.6 || (v * 50.0).br() < 0.3 && u < 0.3 { [0.10; 3] } else { [0.88, 0.80, 0.30] },
                _ => { let q = kachel(u, v, 8, 994); [0.6 + 0.1 * q; 3] }
            };
            let alt = 1.0 + 0.16 * kachel(x as f64 / N as f64, y as f64 / N as f64, 23, 995);
            for k in 0..3 {
                p[(y * N + x) * 4 + k] = (clamp(c[k] * alt, 0.0, 1.0) * 255.0 + 0.5) as u8;
            }
        }
    }
    let mut s = Stoffbild::bild(N, p);
    s.rau = 0.45;
    s
}

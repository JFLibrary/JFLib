// bild_land/felder -- the open land: under everything a sheet of grass, on it the fields, each with its crop's texture along its rows; near by the
// crops as plants (nah.rs, halme.rs)

pub mod halme;
pub mod nah;

use alloc::vec::Vec;

use game2_core::munster::wurf;
use landstrich::typen::{Frucht, FRUECHTE};
use physics::Vec3;

use super::{am_platz, offen, Bau, Stoff, Stoffbild, Wann, Welt, KACHEL};

const M: u8 = 2;
const GRUND: Stoff = Stoff(M, FRUECHTE as u8);
/// metres a repeat of the grass between the fields (a whole number of them goes into a square)
const GRUND_M: f64 = 125.0;
/// the metres a crop's texture covers
const WEITE: f64 = 192.0;

/// a crop from above (sRGB): the ground between the rows, the plants, how many rows a texture has, how much of a row is plant, how patchy
fn aussehen(n: usize) -> ([f64; 3], [f64; 3], f64, f64, f64) {
    const ERDE: [f64; 3] = [0.50, 0.42, 0.33];
    match n {
        n if n == Frucht::Weizen as usize => ([0.60, 0.51, 0.32], [0.74, 0.65, 0.42], 60.0, 0.72, 0.10),
        n if n == Frucht::Gerste as usize => ([0.58, 0.52, 0.34], [0.72, 0.66, 0.46], 60.0, 0.75, 0.10),
        n if n == Frucht::Roggen as usize => ([0.56, 0.50, 0.33], [0.69, 0.62, 0.44], 60.0, 0.72, 0.12),
        n if n == Frucht::Hafer as usize => ([0.58, 0.54, 0.38], [0.70, 0.66, 0.48], 60.0, 0.70, 0.12),
        n if n == Frucht::Mais as usize => ([0.26, 0.31, 0.17], [0.37, 0.46, 0.24], 32.0, 0.66, 0.10),
        n if n == Frucht::Raps as usize => ([0.62, 0.58, 0.20], [0.86, 0.76, 0.22], 40.0, 0.85, 0.12),
        n if n == Frucht::Rueben as usize => ([0.36, 0.36, 0.24], [0.33, 0.46, 0.23], 48.0, 0.74, 0.12),
        n if n == Frucht::Kartoffeln as usize => ([0.46, 0.40, 0.31], [0.36, 0.46, 0.25], 32.0, 0.60, 0.14),
        n if n == Frucht::Sonnenblumen as usize => ([0.36, 0.40, 0.20], [0.76, 0.64, 0.20], 32.0, 0.62, 0.20),
        n if n == Frucht::Klee as usize => ([0.36, 0.46, 0.25], [0.42, 0.53, 0.30], 12.0, 0.90, 0.16),
        n if n == Frucht::Wiese as usize => ([0.44, 0.52, 0.31], [0.50, 0.57, 0.35], 8.0, 0.95, 0.20),
        n if n == Frucht::Weide as usize => ([0.42, 0.50, 0.30], [0.47, 0.54, 0.34], 6.0, 0.98, 0.30),
        n if n == Frucht::Heu as usize => ([0.55, 0.58, 0.38], [0.66, 0.63, 0.42], 4.0, 0.28, 0.12),
        n if n == Frucht::Stoppel as usize => ([0.62, 0.55, 0.40], [0.72, 0.65, 0.48], 72.0, 0.50, 0.10),
        n if n == Frucht::Acker as usize => ([0.45, 0.375, 0.29], ERDE, 48.0, 0.55, 0.14),
        n if n == Frucht::Brache as usize => ([0.50, 0.48, 0.34], [0.54, 0.54, 0.36], 5.0, 0.80, 0.40),
        n if n == Frucht::Wein as usize => ([0.50, 0.50, 0.34], [0.32, 0.42, 0.22], 12.0, 0.42, 0.10),
        n if n == Frucht::Hopfen as usize => ([0.46, 0.44, 0.30], [0.30, 0.41, 0.20], 8.0, 0.40, 0.10),
        n if n == Frucht::Obstwiese as usize => ([0.44, 0.52, 0.31], [0.34, 0.44, 0.23], 3.0, 0.40, 0.16),
        n if n == Frucht::Spargel as usize => ([0.60, 0.53, 0.41], [0.52, 0.45, 0.34], 14.0, 0.50, 0.08),
        n if n == Frucht::Kohl as usize => ([0.44, 0.40, 0.31], [0.40, 0.52, 0.38], 32.0, 0.70, 0.10),
        n if n == Frucht::Lavendel as usize => ([0.52, 0.48, 0.38], [0.50, 0.42, 0.58], 16.0, 0.56, 0.10),
        n if n == Frucht::Heide as usize => ([0.46, 0.44, 0.32], [0.52, 0.41, 0.45], 3.0, 0.60, 0.50),
        _ => ([0.38, 0.40, 0.27], [0.47, 0.46, 0.32], 3.0, 0.60, 0.50),
    }
}

/// a crop's mean colour from above (sRGB)
pub fn mittel(n: usize) -> [f64; 3] {
    let (unten, oben, _, dicht, _) = aussehen(n);
    core::array::from_fn(|k| unten[k] + (oben[k] - unten[k]) * dicht)
}

/// how a field's tractor went, how its soil and its growth change over some dozen metres; near by the rows are plants
pub fn stoffe() -> Vec<Stoffbild> {
    // (noise that comes back after p squares)
    let fleck = |u: f64, v: f64, p: i64, s: u64| {
        let (x, y) = (u * p as f64, v * p as f64);
        let (i, j) = (x as i64, y as i64);
        let w = |t: f64| t * t * (3.0 - 2.0 * t);
        let (a, b) = (w(x - i as f64), w(y - j as f64));
        let q = |di: i64, dj: i64| wurf((i + di) % p, (j + dj) % p, s) - 0.5;
        let (o, t) = (q(0, 0) + (q(1, 0) - q(0, 0)) * a, q(0, 1) + (q(1, 1) - q(0, 1)) * a);
        o + (t - o) * b
    };
    let bruch = |v: f64| v - v as i64 as f64;
    let mut v: Vec<Stoffbild> = (0..FRUECHTE).map(|n| {
        let (unten, oben, reihen, dicht, fleckig) = aussehen(n);
        let m = mittel(n);
        let s = 600 + 10 * n as u64;
        let getreide = n <= Frucht::Hafer as usize;
        let ist = |f: Frucht| n == f as usize;
        let mut b = Stoffbild::malen(512, |u, v, x, y| {
            // (u across the rows, v along them)
            let gross = fleck(u, v, 5, s) * 0.9 + fleck(u, v, 11, s + 1) * 0.7;
            let mitte = fleck(u, v, 29, s + 2) * 0.8 + fleck(u, v, 67, s + 3) * 0.6;
            let korn = wurf(x as i64, y as i64, s + 4) - 0.5;
            let mut f = 1.0 + fleckig * (1.1 * gross + 0.8 * mitte) + 0.07 * korn;
            let mut c = m;
            let quer = u * WEITE;
            if n <= Frucht::Rueben as usize || ist(Frucht::Kartoffeln) || ist(Frucht::Stoppel) || ist(Frucht::Kohl) {
                // ---- the two wheels, every 24 m; in corn a swath laid down by the rain
                let d = (bruch(quer / 24.0) * 24.0 - 12.0).abs();
                if (d - 0.95).abs() < 0.32 {
                    f *= 0.84;
                    c = core::array::from_fn(|k| 0.45 * m[k] + 0.55 * unten[k]);
                }
            }
            if getreide {
                let liegt = fleck(u, v, 9, s + 5) + 0.35 * fleck(u, v, 31, s + 6);
                f *= 1.0 + 0.10 * ((liegt - 0.34) * 9.0).clamp(0.0, 1.0);
            }
            if ist(Frucht::Stoppel) || ist(Frucht::Heu) {
                // (each way of the machine leaves its strip)
                let t = (quer / 8.0) as i64;
                f *= if t % 2 == 0 { 1.045 } else { 0.965 };
            }
            if ist(Frucht::Heu) {
                let d = (bruch(quer / 6.0) - 0.5).abs() * 6.0;
                if d < 0.62 {
                    c = oben;
                    f *= 1.06;
                }
            }
            if ist(Frucht::Acker) {
                f *= 1.0 + 0.06 * fleck(u * 1.0, v, 90, s + 7) + 0.05 * if ((quer / 3.0) as i64) % 2 == 0 { 1.0 } else { -1.0 };
            }
            if ist(Frucht::Wiese) || ist(Frucht::Weide) || ist(Frucht::Klee) || ist(Frucht::Obstwiese) || ist(Frucht::Brache) {
                let k = ((fleck(u, v, 21, s + 8) + 0.5 * fleck(u, v, 55, s + 9)) * 2.2).clamp(-1.0, 1.0);
                c = core::array::from_fn(|q| c[q] + k * 0.5 * (oben[q] - unten[q]));
            }
            if ist(Frucht::Heide) {
                let k = fleck(u, v, 41, s + 8) + 0.7 * fleck(u, v, 97, s + 9);
                c = if fleck(u, v, 8, s + 5) > 0.33 { [0.64, 0.57, 0.44] } else if k > 0.05 { [0.47, 0.36, 0.41] } else { [0.38, 0.36, 0.25] };
            }
            if ist(Frucht::Moor) {
                let k = fleck(u, v, 11, s + 8) + 0.6 * fleck(u, v, 33, s + 9);
                c = if k < -0.34 { [0.085, 0.09, 0.09] } else if k < -0.26 { [0.37, 0.41, 0.19] } else if k > 0.30 { [0.38, 0.32, 0.30] } else { [0.43, 0.41, 0.26] };
            }
            if ist(Frucht::Wein) || ist(Frucht::Hopfen) {
                // (rows far enough apart to be seen)
                let je = if ist(Frucht::Wein) { 2.0 } else { 3.0 };
                let d = (bruch(quer / je) - 0.5).abs() * 2.0;
                c = if d < dicht { oben } else { unten };
            }
            c.map(|c| c * f)
        });
        // ---- the rows themselves, fine, up to some hundred metres
        if !ist(Frucht::Wein) && !ist(Frucht::Hopfen) && reihen >= 12.0 {
            const F: usize = 128;
            let je = (reihen / 4.0) as i64;
            let mut farbe = alloc::vec![128u8; F * F * 4];
            let mut normal = alloc::vec![255u8; F * F * 4];
            for y in 0..F {
                for x in 0..F {
                    let t = (x as f64 + 0.5) / F as f64 * je as f64;
                    let d = (t - t as i64 as f64 - 0.5) * 2.0;
                    let k = ((dicht - d.abs()) * 3.0 + 0.5).clamp(0.0, 1.0);
                    let korn = wurf((x / 2) as i64, (y / 2) as i64, s + 11) - 0.5;
                    let h = (0.5 + 0.20 * (k - 0.6) + 0.16 * korn).clamp(0.0, 1.0);
                    let i = (y * F + x) * 4;
                    farbe[i..i + 3].fill((h * 255.0) as u8);
                    let nx = 0.30 * d * k;
                    normal[i..i + 3].copy_from_slice(&[((nx * 0.5 + 0.5) * 255.0) as u8, ((0.10 * korn * 0.5 + 0.5) * 255.0) as u8, 250]);
                }
            }
            b.fein = Some(super::Fein { n: F, farbe, normal, mal: (WEITE / 6.0) as f32, stark: 1.0, bis: [140.0, 700.0] });
        } else if reihen < 12.0 {
            b.fein = Some(grasnarbe(s + 12, (WEITE / 12.0) as f32));
        }
        b
    }).collect();
    v.push(Stoffbild::malen(512, |u, v, x, y| {
        let f = 0.97 + 0.16 * fleck(u, v, 7, 900) + 0.13 * fleck(u, v, 23, 902) + 0.10 * fleck(u, v, 61, 903) + 0.08 * (wurf(x as i64, y as i64, 901) - 0.5);
        let k = fleck(u, v, 13, 904);
        [(0.425 + 0.05 * k) * f, (0.485 + 0.02 * k) * f, 0.295 * f]
    }));
    if let Some(g) = v.last_mut() {
        g.fein = Some(grasnarbe(905, (GRUND_M / 12.5) as f32));
    }
    v
}

/// grass from some way off: tufts, some darker, some paler, over a dozen metres
fn grasnarbe(s: u64, mal: f32) -> super::Fein {
    const F: usize = 256;
    let hoch = |x: i64, y: i64| {
        let mut h = 0.0;
        for (je, stark) in [(64i64, 0.16), (16, 0.26), (6, 0.34), (2, 0.24)] {
            let n = F as i64 / je;
            let (u, v) = (x as f64 / je as f64, y as f64 / je as f64);
            let (i, k) = (u as i64, v as i64);
            let w = |t: f64| t * t * (3.0 - 2.0 * t);
            let (a, b) = (w(u - i as f64), w(v - k as f64));
            let q = |di: i64, dk: i64| wurf((i + di).rem_euclid(n.max(1)), (k + dk).rem_euclid(n.max(1)), s * 7 + je as u64);
            h += stark * ((q(0, 0) * (1.0 - a) + q(1, 0) * a) * (1.0 - b) + (q(0, 1) * (1.0 - a) + q(1, 1) * a) * b);
        }
        h
    };
    let h: Vec<f64> = (0..F * F).map(|i| hoch((i % F) as i64, (i / F) as i64)).collect();
    let mut farbe = alloc::vec![128u8; F * F * 4];
    let mut normal = alloc::vec![255u8; F * F * 4];
    for y in 0..F {
        for x in 0..F {
            let i = (y * F + x) * 4;
            let at = |dx: usize, dy: usize| h[(y + dy) % F * F + (x + dx) % F];
            farbe[i..i + 3].fill(((0.5 + 0.62 * (h[y * F + x] - 0.5)).clamp(0.0, 1.0) * 255.0) as u8);
            let (nx, ny) = (at(F - 1, 0) - at(1, 0), at(0, F - 1) - at(0, 1));
            normal[i..i + 3].copy_from_slice(&[((0.8 * nx * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8, ((0.8 * ny * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8, 245]);
        }
    }
    super::Fein { n: F, farbe, normal, mal, stark: 1.0, bis: [220.0, 1000.0] }
}

pub fn bauen(w: &Welt, b: &mut Bau, i: i32, k: i32) {
    let l = w.l;
    let e = w.ecke(i, k);
    // ---- the sheet of grass: what shows between the fields
    const N: usize = 20;
    let je = KACHEL / N as f64;
    let um = b.um;
    let hoehe = |x: f64, z: f64| offen(l, x, z) - 0.25;
    // (under a field it lies deeper: between their points both are as straight as they are coarse, and the grass came through)
    let feld = |x: f64, z: f64| l.fluren.feld(x as f32, z as f32).is_some();
    let mut netz = crate::bild_weite::Netz::default();
    for c in 0..=N {
        for a in 0..=N {
            let (x, z) = (e[0] + a as f64 * je, e[1] + c as f64 * je);
            let n = Vec3::new(hoehe(x - 20.0, z) - hoehe(x + 20.0, z), 40.0, hoehe(x, z - 20.0) - hoehe(x, z + 20.0)).normalize_or_zero();
            let tief = if [(0.0, 0.0), (12.0, 0.0), (-12.0, 0.0), (0.0, 12.0), (0.0, -12.0)].iter().all(|q| feld(x + q.0, z + q.1)) { 1.1 } else { 0.0 };
            netz.0.push([(x - um[0]) as f32, (hoehe(x, z) - tief) as f32, (z - um[1]) as f32]);
            netz.1.push([n.x as f32, n.y as f32, n.z as f32]);
            netz.2.push([(x / 16.0 - (x / 16.0) as i64 as f64 + (a as f64 * je) / 16.0 * 0.0) as f32, (z / 16.0) as f32]);
        }
    }
    // (the texture's place: from the square's corner, a whole number of repeats a square)
    for (n, t) in netz.2.iter_mut().enumerate() {
        *t = [(n % (N + 1)) as f32 * (KACHEL / N as f64 / GRUND_M) as f32, (n / (N + 1)) as f32 * (KACHEL / N as f64 / GRUND_M) as f32];
    }
    for c in 0..N {
        for a in 0..N {
            let (x, z) = (e[0] + (a as f64 + 0.5) * je, e[1] + (c as f64 + 0.5) * je);
            // (a place has a sheet of its own: haeuser)
            if am_platz(x, z) || (w.im_ort(x, z) > 0.4 && [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)].iter().all(|q| w.im_ort(x + q.0 * je, z + q.1 * je) > 0.2)) {
                continue;
            }
            let o = (c * (N + 1) + a) as u32;
            let u = o + N as u32 + 1;
            netz.3.extend([o, u, o + 1, o + 1, u, u + 1]);
        }
    }
    b.teile.push((GRUND, Wann::Fern, netz));
    // ---- the fields
    for &n in &w.an(i, k).felder {
        let f = &l.fluren.felder[n as usize];
        let p: Vec<[f64; 2]> = l.fluren.ecken(f).iter().map(|q| [q.0 as f64, q.1 as f64]).collect();
        let m = p.iter().fold([0.0, 0.0], |s, q| [s[0] + q[0] / p.len() as f64, s[1] + q[1] / p.len() as f64]);
        if am_platz(m[0], m[1]) {
            continue;
        }
        let weit = p.iter().map(|q| (q[0] - m[0]).abs().max((q[1] - m[1]).abs())).fold(0.0, f64::max);
        let fein = ((weit / 60.0) as usize + 1).min(6);
        let netz = b.netz(Stoff(M, f.frucht as u8), Wann::Fern);
        let (rx, rz) = (f.reihe.0 as f64, f.reihe.1 as f64);
        // (each field its own piece of the picture: no two the same beside each other; its wheels' ways stay where they are)
        let schub = [(wurf(n as i64, 1, 77) * 8.0) as i64 as f64 / 8.0, wurf(n as i64, 2, 77)];
        let mut punkt = |x: f64, z: f64| -> u32 {
            let n = Vec3::new(offen(l, x - 25.0, z) - offen(l, x + 25.0, z), 50.0, offen(l, x, z - 25.0) - offen(l, x, z + 25.0)).normalize_or_zero();
            netz.0.push([(x - um[0]) as f32, offen(l, x, z) as f32, (z - um[1]) as f32]);
            netz.1.push([n.x as f32, n.y as f32, n.z as f32]);
            // (about the field's middle, or the numbers would lose their finest digits)
            let (dx, dz) = (x - m[0], z - m[1]);
            netz.2.push([((dz * rx - dx * rz) / WEITE + schub[0]) as f32, ((dx * rx + dz * rz) / WEITE + schub[1]) as f32]);
            netz.0.len() as u32 - 1
        };
        let mut neu: Vec<u32> = Vec::new();
        for e in 0..p.len() {
            let (p0, p1) = (p[e], p[(e + 1) % p.len()]);
            let mut vor: Vec<u32> = Vec::new();
            for j in 0..=fein {
                let t = j as f64 / fein as f64;
                let mut reihe = Vec::with_capacity(j + 1);
                for s in 0..=j {
                    let u = if j == 0 { 0.0 } else { s as f64 / j as f64 };
                    let (qx, qz) = (p0[0] + (p1[0] - p0[0]) * u, p0[1] + (p1[1] - p0[1]) * u);
                    reihe.push(punkt(m[0] + (qx - m[0]) * t, m[1] + (qz - m[1]) * t));
                }
                for s in 0..j {
                    neu.extend([vor[s], reihe[s + 1], reihe[s]]);
                    if s + 1 < j {
                        neu.extend([vor[s], vor[s + 1], reihe[s + 1]]);
                    }
                }
                vor = reihe;
            }
        }
        netz.3.extend(neu);
    }
}

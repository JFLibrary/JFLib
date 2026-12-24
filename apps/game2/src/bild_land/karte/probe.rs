// bild_land/karte/probe -- the land's map as a picture, without the GPU: game2 --bodenkarte DIR --landstrich SEED --ort X,Z --je METRES [--kacheln N | --seite M]
// -- lit by the morning's sun, with the shadows of what stands on it; how long a tile takes, the mean of its colours and of the light on them: with
// --seite the same square on every level, so the means say how far the levels are apart.  --stoffe: the materials of the ground near by

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use render3d::GROUND_TILE;
use rt::sync::SpinLock;

use super::farben::Toene;
use super::malen::{malen, Bild};
use crate::bild_land::{Stoffbild, Welt, STOFFE};
use crate::out;

/// the means of all materials
pub fn toene() -> Toene {
    let v = SpinLock::new(Vec::new());
    let _ = plat::parallel_for(STOFFE.len(), &|n, _| {
        let t = STOFFE[n]();
        v.lock().push((n, t));
    });
    let mut v = core::mem::take(&mut *v.lock());
    v.sort_unstable_by_key(|v| v.0);
    Toene::neu(&v.into_iter().map(|v| v.1).collect::<Vec<Vec<Stoffbild>>>())
}

/// the light of the morning on a place (the game's sun and sky, about as bright)
fn licht(c: [f32; 4], n: [f32; 4], sonne: f32) -> [f32; 3] {
    let y = landstrich::math::sqrt((1.0 - n[0] * n[0] - n[1] * n[1]).max(0.0));
    let s = (n[0] * 0.4995 + y * 0.5495 + n[1] * 0.6694).max(0.0) * sonne;
    let himmel = 0.5 + 0.5 * y;
    let warm = [1.02f32, 0.96, 0.84];
    let blau = [0.30f32, 0.36, 0.46];
    core::array::from_fn(|k| c[k] * (2.3 * s * warm[k] + himmel * blau[k]))
}

/// `--stoffe`: what the ground is made of near by, four beside each other, lit from the side
fn stoffbogen(dir: &str) -> i32 {
    let v = SpinLock::new(Vec::new());
    let _ = plat::parallel_for(16, &|n, _| {
        if let Some(b) = super::stoffe::bild(n as u8) {
            v.lock().push((n, b));
        }
    });
    let v = core::mem::take(&mut *v.lock());
    let n = v.first().map_or(1, |v| v.1.2);
    let b = 4 * n;
    let mut px = alloc::vec![255u8; b * b * 4];
    for (k, (f, q, _)) in &v {
        for y in 0..n {
            for x in 0..n {
                let (i, o) = (4 * (y * n + x), 4 * ((k / 4 * n + y) * b + k % 4 * n + x));
                let nn = [0, 1, 2].map(|k| q[i + k] as f32 / 127.5 - 1.0);
                let l = (0.25 + 1.0 * (-0.5 * nn[0] + 0.45 * nn[1] + 0.74 * nn[2]).max(0.0)).min(1.35);
                for c in 0..3 {
                    px[o + 2 - c] = (f[i + c] as f32 * l).min(255.0) as u8;
                }
            }
        }
    }
    i32::from(!crate::bilder::speichern(dir.trim_end_matches(['/', '\\']), "stoffe", &px, b as u32, b as u32))
}

pub fn lauf(dir: &str) -> i32 {
    if crate::flag("--stoffe") {
        return stoffbogen(dir);
    }
    let seed = crate::arg("--landstrich").and_then(|s| s.parse().ok()).unwrap_or(crate::app::SAMEN);
    let l = crate::app::landstrich(seed).0;
    let t0 = plat::time_us();
    let w = Welt::neu(l);
    let t = toene();
    out(&format!("  bereit nach {:.1} s\n", (plat::time_us() - t0) as f64 / 1e6));
    let zahl = |n: &str, sonst: f64| crate::arg(n).and_then(|v| v.parse().ok()).unwrap_or(sonst);
    let orte: Vec<(String, f64, f64)> = crate::arg("--ort").unwrap_or_else(|| String::from("mitte:20000,3000")).split(';').filter_map(|o| {
        let (name, o) = o.split_once(':').unwrap_or(("ort", o));
        let v: Vec<f64> = o.split(',').filter_map(|v| v.parse().ok()).collect();
        (v.len() == 2).then(|| (String::from(name), v[0], v[1]))
    }).collect();
    // (--seite: the same square on every level, for its mean colour; else as many tiles on each)
    let gleich = zahl("--seite", 0.0);
    let kacheln = zahl("--kacheln", 6.0) as i64;
    let mut fehler = 0;
    let jes: Vec<f64> = crate::arg("--je").unwrap_or_else(|| String::from("1")).split(',').filter_map(|v| v.parse().ok()).collect();
    for (name, x, z) in &orte {
        for &je in &jes {
            let seite = GROUND_TILE as f64 * je;
            let ab = |v: f64| if gleich > 0.0 { crate::bild_land::wege::floor((v - 0.5 * gleich) / seite) as i64 } else { crate::bild_land::wege::floor(v / seite) as i64 - kacheln / 2 };
            let o = [ab(*x), ab(*z)];
            let n = if gleich > 0.0 { (crate::bild_land::wege::floor(gleich / seite) as i64 + 2).min(48) } else { kacheln };
            let v: SpinLock<Vec<(i64, Bild, u64)>> = SpinLock::new(Vec::new());
            let _ = plat::parallel_for((n * n) as usize, &|i, _| {
                let t0 = plat::time_us();
                let b = malen(&w, &t, je, [o[0] + i as i64 % n, o[1] + i as i64 / n]);
                v.lock().push((i as i64, b, plat::time_us() - t0));
            });
            let v = core::mem::take(&mut *v.lock());
            let zeit: u64 = v.iter().map(|v| v.2).sum();
            let laengste = v.iter().map(|v| v.2).max().unwrap_or(0);
            let b = n as usize * GROUND_TILE;
            let (mut farbe, mut form) = (alloc::vec![[0.0f32; 4]; b * b], alloc::vec![[0.0f32; 4]; b * b]);
            for (i, k, _) in &v {
                let (kx, kz) = ((i % n) as usize * GROUND_TILE, (i / n) as usize * GROUND_TILE);
                for y in 0..GROUND_TILE {
                    let p = (kz + y) * b + kx;
                    farbe[p..p + GROUND_TILE].copy_from_slice(&k.farbe[y * GROUND_TILE..(y + 1) * GROUND_TILE]);
                    form[p..p + GROUND_TILE].copy_from_slice(&k.form[y * GROUND_TILE..(y + 1) * GROUND_TILE]);
                }
            }
            // ---- lit; what stands towards the sun and is high enough takes the sun
            let mut px = alloc::vec![255u8; b * b * 4];
            let (mut summe, mut anzahl) = ([0.0f64; 6], 0usize);
            let (orte_x, orte_z) = (*x, *z);
            let flach = 0.836f32;
            for i in 0..b * b {
                let (x, y) = ((i % b) as f32, (i / b) as f32);
                let mut s = 1.0f32;
                let mut d = 1.1f32;
                for _ in 0..8 {
                    let (u, v) = ((x + 0.598 * d) as usize, (y + 0.801 * d) as usize);
                    if u >= b || v >= b {
                        break;
                    }
                    let muss = form[i][2] + d * je as f32 * 0.5495 / flach;
                    s = s.min(1.0 - ((form[v * b + u][2] - muss) / (0.6 + 0.2 * d * je as f32)).clamp(0.0, 1.0));
                    d *= 1.5;
                }
                let c = licht(farbe[i], form[i], s);
                let ort = [(o[0] as f64 * GROUND_TILE as f64 + x as f64 + 0.5) * je - orte_x, (o[1] as f64 * GROUND_TILE as f64 + y as f64 + 0.5) * je - orte_z];
                let zaehlt = gleich == 0.0 || ort[0].abs().max(ort[1].abs()) < 0.5 * gleich;
                anzahl += usize::from(zaehlt);
                for k in 0..3 {
                    if zaehlt {
                        summe[k] += farbe[i][k] as f64;
                        summe[k + 3] += c[k] as f64;
                    }
                    let v = (c[k] * 0.95).clamp(0.0, 1.0);
                    let e = if v <= 0.0031308 { v * 12.92 } else { 1.055 * landstrich::math::powf(v, 1.0 / 2.4) - 0.055 };
                    px[4 * i + 2 - k] = (e * 255.0 + 0.5) as u8;
                }
            }
            let m = summe.map(|s| s / anzahl.max(1) as f64);
            out(&format!("  {name}, {je} m je Texel: {:.1} ms je Kachel (höchstens {:.1}); im Mittel Farbe {:.4} {:.4} {:.4}, im Licht {:.4} {:.4} {:.4}\n", zeit as f64 / (1000 * n * n) as f64, laengste as f64 / 1000.0, m[0], m[1], m[2], m[3], m[4], m[5]));
            fehler += i32::from(!crate::bilder::speichern(dir.trim_end_matches(['/', '\\']), &format!("karte_{name}_{je}"), &px, b as u32, b as u32));
        }
    }
    i32::from(fehler > 0)
}

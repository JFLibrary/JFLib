// t_baumfilm -- does a tree change while one comes nearer?  game2 --landstrich-bilder DIR --landstrich SEED --baumfilm fahrt,abstieg,glas
//
//   fahrt      at 25 m/s over a field towards a wood's edge, from 620 m to 12 m, the land coming in as in the window
//   abstieg    from 1500 m down to 50 m over woods at 110 m/s
//   glas       through a field glass that zooms in to ten times on the wood's edge, from where one stands
//
// Some trees (some places of the wood) are followed: each picture's square about one, as large in the world every time, brought to KANTE pixels.
// Two of them show the same tree.  How far those of 0.4 s are apart (the anti-aliasing over time blends a step over some pictures), against the same a
// little earlier and later, says when something stepped.  DIR/film_NAME.png: a row per tree from far to near; film_NAME_wechsel.png: a row per tree, its
// four greatest changes: before, after, four times the difference

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::munster::{wurf, Gelaende};
use landstrich::typen::{Decke, Frucht};
use landstrich::Landstrich;
use physics::math::{sincos, sqrt};
use physics::Vec3;

use crate::bilder::{ansicht, aufloesung, speichern, Studio};
use crate::out;
use crate::szene::Wetter;
use crate::t_jet_bilder::zeit;

/// a square's side in the strip (pixels), pictures in a row
const KANTE: usize = 128;
const SPALTEN: usize = 14;

/// a place on a field `weit` m before a wood's edge, the way there (x, z), the edge
pub fn anfang(l: &Landstrich, weit: f64) -> Option<([f64; 2], [f64; 2], [f64; 2])> {
    (0..900_000i64).find_map(|n| {
        let (x, z) = (4000.0 + 80_000.0 * wurf(n, 40, 991), -26_000.0 + 52_000.0 * wurf(n, 41, 991));
        let (s, c) = sincos(core::f64::consts::TAU * wurf(n, 42, 991));
        let decke = |a: f64, b: f64| l.fluren.decke((x + a * c - b * s) as f32, (z + a * s + b * c) as f32);
        // (wood behind it, both sides; before it nothing that hides it)
        if !decke(12.0, 0.0).wald() || decke(-4.0, 0.0).wald() || ![(60.0, 0.0), (50.0, 45.0), (50.0, -45.0), (110.0, 0.0), (15.0, 30.0), (15.0, -30.0)].iter().all(|q| decke(q.0, q.1).wald()) {
            return None;
        }
        // (tall trees, and not one kind alone)
        let hoch = |a: f64, b: f64| { let (x, z) = ((x + a * c - b * s) as f32, (z + a * s + b * c) as f32); landstrich::baeume::bestand(l, x, z, l.fluren.decke(x, z)).hoch };
        if hoch(12.0, 0.0) < 17.0 || hoch(20.0, 30.0) < 15.0 || hoch(20.0, -30.0) < 15.0 {
            return None;
        }
        let niedrig = |x: f32, z: f32| l.fluren.decke(x, z) == Decke::Wiese || l.fluren.feld(x, z).is_none_or(|f| !matches!(f.frucht, Frucht::Mais | Frucht::Sonnenblumen | Frucht::Hopfen | Frucht::Wein | Frucht::Obstwiese | Frucht::Raps | Frucht::Roggen));
        let frei = (0..(weit / 10.0) as i32 + 2).all(|i| {
            let a = -10.0 * (i + 1) as f64;
            [0.0, 8.0, -8.0].iter().all(|b| matches!(decke(a, *b), Decke::Feld | Decke::Wiese) && niedrig((x + a * c - b * s) as f32, (z + a * s + b * c) as f32)) && !l.wasser.nass((x + a * c) as f32, (z + a * s) as f32, 6.0)
        });
        let h = |a: f64| l.offen((x + a * c) as f32, (z + a * s) as f32) as f64;
        let eben = (0..(weit / 20.0) as i32).all(|i| (h(-20.0 * i as f64) - h(0.0)).abs() < 12.0);
        // (not into the sun; no hedge, no lone tree in the way or before the trees that are followed)
        let weg = || (0..(weit / 16.0) as i32).all(|i| {
            let a = -8.0 - 16.0 * i as f64;
            let breit = 6.0 + 26.0 * (1.0 + a / weit);
            let m = [(x + a * c) as f32, (z + a * s) as f32];
            let r = (breit + 8.0) as f32;
            let mut da = false;
            landstrich::baeume::einzelne(l, [m[0] - r, m[1] - r, m[0] + r, m[1] + r], &mut |b| {
                let (p, q) = (b.x as f64 - x, b.z as f64 - z);
                da |= (p * c + q * s) < -12.0 && (q * c - p * s).abs() < breit;
            });
            !da
        });
        (frei && eben && c > -0.2 && weg()).then_some(([x - weit * c, z - weit * s], [c, s], [x, z]))
    })
}

/// what is followed: its middle, half as large as the square about it is (m)
struct Ziel {
    ort: Vec3,
    halb: f64,
}

/// the square about it in the picture, KANTE x KANTE (linear means of the texels it covers); None: not all of it is in the picture
fn ausschnitt(img: &[u8], (w, h): (u32, u32), v: &game::View, fov: f64, z: &Ziel) -> Option<Vec<[f32; 3]>> {
    let d = z.ort - v.eye;
    let tief = d.dot(v.forward);
    if tief < 1.0 {
        return None;
    }
    let (s, c) = sincos(0.5 * fov);
    let f = 0.5 * h as f64 * c / s;
    let rechts = v.forward.cross(v.up);
    let (mx, my) = (0.5 * w as f64 + f * d.dot(rechts) / tief, 0.5 * h as f64 - f * d.dot(v.up) / tief);
    let r = f * z.halb / tief;
    if mx - r < 0.0 || my - r < 0.0 || mx + r >= w as f64 || my + r >= h as f64 {
        return None;
    }
    let je = 2.0 * r / KANTE as f64;
    let texel = |x: i64, y: i64| { let o = ((y.clamp(0, h as i64 - 1) * w as i64 + x.clamp(0, w as i64 - 1)) * 4) as usize; [img[o] as f64, img[o + 1] as f64, img[o + 2] as f64] };
    let n = (je as i64 + 1).clamp(1, 8);
    let mut out = Vec::with_capacity(KANTE * KANTE);
    for y in 0..KANTE {
        for x in 0..KANTE {
            let mut q = [0.0f64; 3];
            for b in 0..n {
                for a in 0..n {
                    let (px, py) = (mx - r + (x as f64 + (a as f64 + 0.5) / n as f64) * je - 0.5, my - r + (y as f64 + (b as f64 + 0.5) / n as f64) * je - 0.5);
                    // (between four texels)
                    let (ix, iy) = (px as i64, py as i64);
                    let (fx, fy) = (px - ix as f64, py - iy as f64);
                    for (dx, dy, g) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
                        let t = texel(ix + dx, iy + dy);
                        for k in 0..3 {
                            q[k] += g * t[k];
                        }
                    }
                }
            }
            out.push(q.map(|q| (q / (n * n) as f64) as f32));
        }
    }
    Some(out)
}

/// so many pictures lie between the two that are compared
const FRIST: usize = 24;

/// the mean of its squares of 2 pixels
fn grob(a: &[[f32; 3]]) -> Vec<[f32; 3]> {
    let n = KANTE / 2;
    let mut v = alloc::vec![[0.0f32; 3]; n * n];
    for (i, p) in a.iter().enumerate() {
        let q = &mut v[i / KANTE / 2 * n + i % KANTE / 2];
        for k in 0..3 {
            q[k] += p[k] / 4.0;
        }
    }
    v
}

/// how far apart two squares are where both show leaves (greener than blue): the sky behind a tree moves past it as one comes nearer, that is no change of it
fn abstand(a: &[[f32; 3]], b: &[[f32; 3]]) -> f64 {
    let laub = |p: &[f32; 3]| p[1] > p[0] && p[1] > p[2];
    let (s, n) = a.iter().zip(b).filter(|(a, b)| laub(a) && laub(b)).fold((0.0f32, 0u32), |s, (a, b)| (s.0 + (0..3).map(|k| (a[k] - b[k]).abs()).sum::<f32>() / 3.0, s.1 + 1));
    if n as usize * 8 < a.len() { 0.0 } else { s as f64 / n as f64 }
}

pub fn lauf(dir: &str) -> Result<u32, String> {
    let (w, h) = aufloesung();
    let mut st = Studio::munster(w, h)?;
    st.sz.bild.wetter = crate::arg("--wetter").and_then(|s| Wetter::aus(&s)).unwrap_or(Wetter::Klar);
    let g: alloc::sync::Arc<Gelaende> = st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("keine Karte")?;
    let l = g.land.ok_or("--landstrich fehlt")?.0;
    st.bild(zeit());
    st.sz.bild.im_panzer = false;
    let was = crate::arg("--baumfilm").filter(|f| !f.starts_with("--")).unwrap_or_else(|| String::from("fahrt,abstieg,glas"));
    let (weit, (von, hin, rand)) = [620.0, 500.0, 400.0, 300.0].into_iter().find_map(|w| anfang(l, w).map(|a| (w, a))).ok_or("kein Waldrand in diesem Land")?;
    out(&format!("  der Film: {weit:.0} m, von {:.0}, {:.0} zum Waldrand bei {:.0}, {:.0}\n", von[0], von[1], rand[0], rand[1]));
    // ---- the trees at the edge, tall ones, not beside each other; places in the wood
    let mut baeume = Vec::new();
    landstrich::baeume::im_kasten(l, [rand[0] as f32 - 90.0, rand[1] as f32 - 90.0, rand[0] as f32 + 90.0, rand[1] as f32 + 90.0], &mut |b| baeume.push(b));
    let laengs = |x: f64, z: f64| ((x - rand[0]) * hin[0] + (z - rand[1]) * hin[1], -(x - rand[0]) * hin[1] + (z - rand[1]) * hin[0]);
    baeume.retain(|b| b.hoch > 11.0 && laengs(b.x as f64, b.z as f64).0 < 14.0);
    let mut ziele: Vec<Ziel> = Vec::new();
    for quer in [-26.0, -9.0, 9.0, 26.0] {
        if let Some(b) = baeume.iter().min_by(|a, b| { let k = |t: &landstrich::baeume::Baum| { let (a, q) = laengs(t.x as f64, t.z as f64); (q - quer).abs() + 0.8 * a.max(-4.0) }; k(a).total_cmp(&k(b)) }) {
            let (x, z) = (b.x as f64, b.z as f64);
            out(&format!("    Baum {}: {:?}, {:.0} m, {:?}\n", ziele.len() + 1, b.art, b.hoch, b.wuchs));
            ziele.push(Ziel { ort: Vec3::new(x, g.hoehe(x, z) + 0.52 * b.hoch as f64, z), halb: 0.58 * b.hoch as f64 });
        }
    }
    let mut fehler = 0;
    for name in was.split(',') {
        let bilder: usize = match name { "fahrt" => ((weit - 12.0) / 25.0 * 60.0) as usize, "abstieg" => 1500, _ => 900 };
        let bilder = crate::arg("--film-bilder").and_then(|b| b.parse().ok()).unwrap_or(bilder);
        let mut hoehe = f64::NAN;
        let mut blick = |k: usize| -> (Vec3, Vec3, f64) {
            let t = k as f64 / (bilder - 1) as f64;
            match name {
                "fahrt" => {
                    let d = (weit - 12.0) * t;
                    let (x, z) = (von[0] + d * hin[0], von[1] + d * hin[1]);
                    let y = g.hoehe(x, z) + 3.4;
                    hoehe = if hoehe.is_nan() { y } else { hoehe + (y - hoehe) * 0.10 };
                    let a = Vec3::new(x, hoehe, z);
                    // (it looks a little up as the trees come near)
                    (a, a + Vec3::new(100.0 * hin[0], 2.0 + 14.0 * t * t, 100.0 * hin[1]), 60.0)
                }
                "abstieg" => {
                    // (it comes in along the way and looks at the wood)
                    let d = 2400.0 * (1.0 - t);
                    let hoch = 1500.0 * (1.0 - t) * (1.0 - 0.35 * t) + 50.0;
                    let (x, z) = (rand[0] + 60.0 * hin[0] - (d + 130.0) * hin[0], rand[1] + 60.0 * hin[1] - (d + 130.0) * hin[1]);
                    let a = Vec3::new(x, g.hoehe(rand[0], rand[1]) + hoch, z);
                    let z = Vec3::new(rand[0] + 60.0 * hin[0], g.hoehe(rand[0], rand[1]) + 12.0, rand[1] + 60.0 * hin[1]);
                    (a, z, 60.0)
                }
                _ => {
                    // (from 420 m, from once to ten times and back)
                    let (x, z) = (rand[0] - (weit - 10.0).min(420.0) * hin[0], rand[1] - (weit - 10.0).min(420.0) * hin[1]);
                    let a = Vec3::new(x, g.hoehe(x, z) + 2.2, z);
                    let u = 1.0 - (2.0 * t - 1.0).abs();
                    (a, Vec3::new(rand[0], g.hoehe(rand[0], rand[1]) + 9.0, rand[1]), 60.0 / landstrich::math::powf(10.0, u as f32) as f64)
                }
            }
        };
        // (the strip: even steps of the way's logarithm)
        let spalten: Vec<usize> = (0..SPALTEN).map(|s| {
            let u = (s as f64 + 0.5) / SPALTEN as f64;
            let t = match name { "fahrt" => 1.0 - (landstrich::math::powf(0.030, u as f32) as f64 - 0.02) / 0.98, _ => u };
            (t.clamp(0.0, 1.0) * (bilder - 1) as f64) as usize
        }).collect();
        let hier: Vec<Ziel> = if name == "abstieg" {
            [(60.0, 0.0, 60.0), (60.0, 0.0, 22.0), (45.0, 40.0, 22.0), (60.0, -45.0, 22.0)].iter().map(|q| { let (x, z) = (rand[0] + q.0 * hin[0] - q.1 * hin[1], rand[1] + q.0 * hin[1] + q.1 * hin[0]); Ziel { ort: Vec3::new(x, g.hoehe(x, z) + 14.0, z), halb: q.2 } }).collect()
        } else {
            ziele.iter().map(|z| Ziel { ort: z.ort, halb: z.halb }).collect()
        };
        st.sz.geduldig = false;
        let mut vor: Vec<alloc::collections::VecDeque<Vec<[f32; 3]>>> = alloc::vec![Default::default(); hier.len()];
        let mut reihen: Vec<Vec<(f64, f64, usize)>> = alloc::vec![Vec::new(); hier.len()];
        let mut alle: Vec<alloc::collections::BTreeMap<usize, Vec<u8>>> = alloc::vec![Default::default(); hier.len()];
        let mut streifen = alloc::vec![40u8; SPALTEN * KANTE * hier.len() * KANTE * 4];
        for k in 0..bilder {
            let (a, z, fov) = blick(k);
            let t0 = plat::time_us();
            st.sz.bild.schnell = 4.0;
            st.sz.bild.ansicht = ansicht(a, z);
            st.sz.bild.fov = fov.to_radians();
            if k == 0 {
                for _ in 0..12 {
                    st.zeichnen()?;
                }
                st.sz.geduldig = true;
            }
            let img = st.bild_lesen(0)?;
            for (n, ziel) in hier.iter().enumerate() {
                let Some(q) = ausschnitt(&img, (w, h), &st.sz.bild.ansicht, st.sz.bild.fov, ziel) else {
                    vor[n].clear();
                    continue;
                };
                let f = grob(&q);
                if vor[n].len() == FRIST && let Some(v) = vor[n].pop_front() {
                    reihen[n].push(((ziel.ort - a).length() * fov / 60.0, abstand(&v, &f), k));
                }
                vor[n].push_back(f);
                alle[n].insert(k, q.iter().flat_map(|p| p.map(|v| v as u8)).collect());
                for s in (0..SPALTEN).filter(|s| spalten[*s] == k) {
                    for y in 0..KANTE {
                        for x in 0..KANTE {
                            let o = ((n * KANTE + y) * SPALTEN * KANTE + s * KANTE + x) * 4;
                            for c in 0..3 {
                                streifen[o + c] = q[y * KANTE + x][c] as u8;
                            }
                        }
                    }
                }
            }
            if crate::flag("--bilder-dazu") && k % (bilder / 4) == bilder / 8 {
                speichern(dir, &format!("film_{name}_{}", k / (bilder / 4)), &img, w, h);
            }
            let t = plat::time_us() - t0;
            if t < 16_600 {
                plat::sleep_ms(((16_600 - t) / 1000) as u32);
            }
        }
        for p in streifen.chunks_exact_mut(4) {
            p[3] = 255;
        }
        fehler += u32::from(!speichern(dir, &format!("film_{name}"), &streifen, (SPALTEN * KANTE) as u32, (hier.len() * KANTE) as u32));
        let mut wechsel = alloc::vec![40u8; 12 * KANTE * hier.len() * KANTE * 4];
        // ---- against the same before and after it: what is over them is no motion but a change
        for (n, r) in reihen.iter().enumerate() {
            if r.len() < 4 * FRIST {
                continue;
            }
            let mut mal: Vec<(f64, f64, f64, usize)> = (0..r.len()).map(|i| {
                let mut m: Vec<f64> = (i.saturating_sub(4 * FRIST)..(i + 4 * FRIST).min(r.len())).filter(|j| j.abs_diff(i) > FRIST).map(|j| r[j].1).collect();
                m.sort_unstable_by(f64::total_cmp);
                let m = m[m.len() / 2];
                (r[i].1 / m.max(0.5), r[i].1 - m, r[i].0, i)
            }).collect();
            let mut werte: Vec<f64> = r.iter().map(|r| r.1).collect();
            werte.sort_unstable_by(f64::total_cmp);
            // (each change once: its highest picture)
            mal.sort_unstable_by(|a, b| b.1.total_cmp(&a.1));
            let mut gross: Vec<(f64, f64, f64, usize)> = Vec::new();
            for m in mal {
                if gross.len() < 5 && m.1 > 0.0 && gross.iter().all(|g| g.3.abs_diff(m.3) > 2 * FRIST) {
                    gross.push(m);
                }
            }
            for (s, m) in gross.iter().take(4).enumerate() {
                let k = r[m.3].2;
                let (Some(a), Some(b)) = (alle[n].get(&(k - FRIST)), alle[n].get(&k)) else { continue };
                for i in 0..KANTE * KANTE {
                    for c in 0..3 {
                        let (a, b) = (a[3 * i + c], b[3 * i + c]);
                        for (t, v) in [a, b, (4 * a.abs_diff(b) as u32).min(255) as u8].into_iter().enumerate() {
                            wechsel[((n * KANTE + i / KANTE) * 12 * KANTE + (3 * s + t) * KANTE + i % KANTE) * 4 + c] = v;
                        }
                    }
                }
            }
            out(&format!("  {name}, {} {}: in 0,4 s ändert sich im Mittel {:.2}, höchstens {:.2} (Stufen von 255); mehr als kurz davor und danach: {}\n", if name == "abstieg" { "Fleck" } else { "Baum" }, n + 1, werte[werte.len() / 2], werte[werte.len() - 1],
                gross.iter().map(|m| format!("+{:.2} ({:.1}-mal) in {:.0} m", m.1, m.0, m.2)).collect::<Vec<_>>().join(", ")));
        }
        for p in wechsel.chunks_exact_mut(4) {
            p[3] = 255;
        }
        fehler += u32::from(!speichern(dir, &format!("film_{name}_wechsel"), &wechsel, (12 * KANTE) as u32, (hier.len() * KANTE) as u32));
    }
    out(&format!("  {}\n", st.sz.land_stand()));
    let _ = sqrt(1.0);
    Ok(fehler)
}

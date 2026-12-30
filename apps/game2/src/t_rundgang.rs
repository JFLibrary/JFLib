// t_rundgang -- a walk through the region's places, many views at once: game2 --landstrich-bilder DIR --landstrich SEED --rundgang [--je N] [--wurf W]
// [--art strasse,front,hof,block,luft,senk,ufer,dorf,dorfluft,rand,basis,NAME of an Anlagenart, a Hausart or a Grund (small letters) ..] [--messen]
//
// Each kind N times by chance (W: other ones): a street as its driver sees it, the front of a house across the street, a yard from within and from
// above, a town from 160 m aslant and from 420 m straight down, its bank, its edge, the bases.  The places are said in `--blicke`'s form.
// build/hst/bogen.py puts them together.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use landstrich::math::{cos, sin, sqrt};
use landstrich::orte::{Ort, OrtArt};
use landstrich::rng::Rng;
use landstrich::wege::KEINER;
use physics::Vec3;

use crate::bilder::{aufloesung, Studio};
use crate::out;
use crate::szene::Wetter;
use crate::t_jet_bilder::Foto;

type P = (f32, f32);

pub fn bilder(dir: &str) -> Result<u32, String> {
    let nur: Option<Vec<String>> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect());
    let (w, h) = aufloesung();
    let mut st = Studio::munster(w, h)?;
    st.sz.bild.wetter = crate::arg("--wetter").and_then(|s| Wetter::aus(&s)).unwrap_or(Wetter::Klar);
    let g = st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("keine Karte")?;
    let l = g.land.ok_or("--landstrich fehlt")?.0;
    let mut f = Foto { dir, nur: nur.as_deref(), w, h, fehler: 0 };
    for (name, a, b, fov) in ansichten(l) {
        f.von(&mut st, &name, a, b, fov)?;
        if crate::flag("--messen") {
            crate::t_landstrich::messen(&mut st, &name)?;
        }
    }
    Ok(f.fehler)
}

/// what the command line asks for: name, eye, what it looks at, how wide (degrees); said in `--blicke`'s form as well
pub fn ansichten(l: &'static landstrich::Landstrich) -> Vec<(String, Vec3, Vec3, f64)> {
    let mut alle = Vec::new();
    let zahl = |n: &str, d: u64| crate::arg(n).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (je, wurf) = (zahl("--je", 4) as usize, zahl("--wurf", 1));
    let arten: Vec<String> = crate::arg("--art").unwrap_or("strasse,front,hof,block,luft".into()).split(',').map(String::from).collect();
    let auf = |x: f32, z: f32, y: f32| { let b = game2_core::land_boden::fest(game2_core::flugplatz::Land(l), x as f64, z as f64); Vec3::new(x as f64, l.wasser.spiegel(x, z).map_or(b, |s| b.max(s as f64)) + y as f64, z as f64) };
    let staedte: Vec<&Ort> = l.orte.iter().filter(|o| matches!(o.art, OrtArt::Grossstadt | OrtArt::Stadt)).collect();
    let doerfer: Vec<&Ort> = l.orte.iter().filter(|o| o.art == OrtArt::Dorf).collect();
    let frei = |a: P, b: P, y: [f32; 2]| (0..=12).all(|i| { let t = i as f32 / 12.0; let q = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t); l.dach(q.0, q.1) < y[0] + (y[1] - y[0]) * t });
    for art in &arten {
        let mut rng = Rng::new(l.seed ^ wurf << 24 ^ art.bytes().fold(0x9117u64, |h, b| h.wrapping_mul(131) ^ b as u64));
        let mut z = |a: f32, b: f32| rng.range_f32(a, b);
        for i in 0..je {
            // (every other one in a city, the rest in the towns)
            let ort = |z: &mut dyn FnMut(f32, f32) -> f32| -> &Ort {
                let gross: Vec<&&Ort> = staedte.iter().filter(|o| (o.art == OrtArt::Grossstadt) == (i % 2 == 0)).collect();
                gross[(z(0.0, 1.0) * gross.len() as f32) as usize % gross.len()]
            };
            let dorf = |z: &mut dyn FnMut(f32, f32) -> f32| doerfer[(z(0.0, 1.0) * doerfer.len() as f32) as usize % doerfer.len()];
            let mut bild: Option<(Vec3, Vec3, f64)> = None;
            match art.as_str() {
                // ---- a street from the right lane
                "strasse" | "front" | "dorf" => {
                    let o = if art == "dorf" { dorf(&mut z) } else { ort(&mut z) };
                    for _ in 0..400 {
                        let (w, r) = (z(0.0, 6.283), o.radius * sqrt(z(0.0, 1.0)) * 0.72);
                        let p = (o.x + r * cos(w), o.z + r * sin(w));
                        let Some(s) = l.wege.an(p.0, p.1).filter(|s| s.kante != KEINER) else { continue };
                        let k = &l.wege.kanten[s.kante as usize];
                        if !k.strasse() || k.ort == KEINER || k.lang() < 45.0 {
                            continue;
                        }
                        let q = landstrich::siedlung::geo::an_linie(&k.punkte, (p.0 - k.um.0, p.1 - k.um.1)).1.clamp(8.0, k.lang() - 32.0);
                        let (a, d) = landstrich::siedlung::geo::an_stelle(&k.punkte, q);
                        let n = (-d.1, d.0);
                        if art == "front" {
                            // (from the kerb across)
                            let s = if z(0.0, 1.0) < 0.5 { 1.0f32 } else { -1.0 };
                            let e = (k.um.0 + a.0 - s * n.0 * (k.profil.halb + 0.8 * k.profil.seite), k.um.1 + a.1 - s * n.1 * (k.profil.halb + 0.8 * k.profil.seite));
                            let ziel = (e.0 + s * n.0 * 20.0 + d.0 * 9.0, e.1 + s * n.1 * 20.0 + d.1 * 9.0);
                            if l.dach(ziel.0, ziel.1) < 4.0 || !frei(e, (e.0 + s * n.0 * 8.0, e.1 + s * n.1 * 8.0), [1.0, 1.0]) {
                                continue;
                            }
                            bild = Some((auf(e.0, e.1, 1.75), auf(ziel.0, ziel.1, 4.6), 66.0));
                        } else {
                            let e = (k.um.0 + a.0 + n.0 * 0.3 * k.profil.halb, k.um.1 + a.1 + n.1 * 0.3 * k.profil.halb);
                            let v = z(-0.16, 0.24);
                            let ziel = (e.0 + (d.0 + v * n.0) * 40.0, e.1 + (d.1 + v * n.1) * 40.0);
                            bild = Some((auf(e.0, e.1, 2.4), auf(e.0, e.1, 2.4) + Vec3::new((ziel.0 - e.0) as f64, 1.4, (ziel.1 - e.1) as f64), 66.0));
                        }
                        break;
                    }
                }
                // ---- what lies between the houses: 12 to 45 m from the next street, open sky over it
                "hof" | "block" => {
                    let o = ort(&mut z);
                    for _ in 0..3000 {
                        let (w, r) = (z(0.0, 6.283), o.radius * sqrt(z(0.0, 1.0)) * 0.6);
                        let p = (o.x + r * cos(w), o.z + r * sin(w));
                        let nah = l.wege.nah(p.0, p.1);
                        if !(14.0..55.0).contains(&nah) || !o.bebaut(p.0, p.1) || l.dach(p.0, p.1) > 0.0 || l.wasser.nass(p.0, p.1, 12.0) || !(0..8).any(|i| { let w = i as f32 * 0.785; l.dach(p.0 + 16.0 * cos(w), p.1 + 16.0 * sin(w)) > 4.0 }) {
                            continue;
                        }
                        let w = z(0.0, 6.283);
                        if art == "hof" {
                            let e = (p.0 - 9.0 * cos(w), p.1 - 9.0 * sin(w));
                            if !frei(e, (p.0 + 7.0 * cos(w), p.1 + 7.0 * sin(w)), [1.0, 1.0]) {
                                continue;
                            }
                            bild = Some((auf(e.0, e.1, 1.75), auf(p.0 + 12.0 * cos(w), p.1 + 12.0 * sin(w), 2.4), 70.0));
                        } else {
                            bild = Some((auf(p.0 - 52.0 * cos(w), p.1 - 52.0 * sin(w), 62.0), auf(p.0, p.1, 0.0), 60.0));
                        }
                        break;
                    }
                }
                "luft" | "senk" | "dorfluft" => {
                    let o = if art == "dorfluft" { dorf(&mut z) } else { ort(&mut z) };
                    let (w, r) = (z(0.0, 6.283), z(0.0, 0.42) * o.radius);
                    let p = if art == "dorfluft" { (o.x, o.z) } else { (o.x + r * cos(w), o.z + r * sin(w)) };
                    let w = z(0.0, 6.283);
                    let (weit, hoch) = match art.as_str() { "senk" => (8.0, 420.0), "luft" => (240.0, 160.0), _ => (170.0, 105.0) };
                    bild = Some((auf(p.0 - weit * cos(w), p.1 - weit * sin(w), hoch), auf(p.0, p.1, 0.0), 60.0));
                }
                // ---- the bank in a town: along it from 9 m, over the water
                "ufer" => {
                    let o = ort(&mut z);
                    for _ in 0..6000 {
                        let (w, r) = (z(0.0, 6.283), o.radius * z(0.05, 0.6));
                        let p = (o.x + r * cos(w), o.z + r * sin(w));
                        let Some(f) = l.wasser.fluss(p.0, p.1).filter(|f| (2.0..8.0).contains(&f[0])) else { continue };
                        let _ = f;
                        // (which way the water lies)
                        let d = 3.0;
                        let ab = |x: f32, z: f32| l.wasser.fluss(x, z).map_or(9.0, |f| f[0]);
                        let n = (ab(p.0 + d, p.1) - ab(p.0 - d, p.1), ab(p.0, p.1 + d) - ab(p.0, p.1 - d));
                        let ln = sqrt(n.0 * n.0 + n.1 * n.1).max(1e-3);
                        let n = (n.0 / ln, n.1 / ln);
                        let t = (-n.1, n.0);
                        let e = (p.0 + 6.0 * n.0 - 24.0 * t.0, p.1 + 6.0 * n.1 - 24.0 * t.1);
                        if l.dach(e.0, e.1) > 0.0 {
                            continue;
                        }
                        bild = Some((auf(e.0, e.1, if i % 2 == 0 { 1.8 } else { 14.0 }), auf(p.0 + 20.0 * t.0, p.1 + 20.0 * t.1, 0.5), 66.0));
                        break;
                    }
                }
                // ---- where the houses end: from the fields
                "rand" => {
                    let o = ort(&mut z);
                    for _ in 0..200 {
                        let w = z(0.0, 6.283);
                        let mut r = 1.2 * o.radius;
                        while r > 0.2 * o.radius && !o.bebaut(o.x + r * cos(w), o.z + r * sin(w)) {
                            r -= 10.0;
                        }
                        let e = (o.x + (r + 90.0) * cos(w), o.z + (r + 90.0) * sin(w));
                        if l.wasser.nass(e.0, e.1, 5.0) {
                            continue;
                        }
                        bild = Some((auf(e.0, e.1, 26.0), auf(o.x + (r - 60.0) * cos(w), o.z + (r - 60.0) * sin(w), 0.0), 60.0));
                        break;
                    }
                }
                // ---- a wall along the water: from over the water, along the walk behind it
                "kai" => {
                    let alle: Vec<(P, P)> = staedte.iter().flat_map(|o| o.bestand.zaeune.iter().filter(|z| z.art == landstrich::typen::Zaunart::Kaimauer).flat_map(move |z| z.punkte.windows(2).map(move |w| ((o.x + w[0].0, o.z + w[0].1), (o.x + w[1].0, o.z + w[1].1))))).collect();
                    if !alle.is_empty() {
                        let (a, b) = alle[(z(0.0, 1.0) * alle.len() as f32) as usize % alle.len()];
                        let d = landstrich::siedlung::geo::einheit((b.0 - a.0, b.1 - a.1));
                        let n = (-d.1, d.0);
                        let s = if l.wasser.nass(a.0 + 6.0 * n.0, a.1 + 6.0 * n.1, 0.0) { 1.0f32 } else { -1.0 };
                        let q = |t: f32, w: f32| (a.0 + d.0 * t + n.0 * s * w, a.1 + d.1 * t + n.1 * s * w);
                        bild = Some(if i % 2 == 0 { let (e, f) = (q(-22.0, 26.0), q(12.0, -6.0)); (auf(e.0, e.1, 9.0), auf(f.0, f.1, 0.5), 64.0) } else { let (e, f) = (q(-14.0, -3.6), q(30.0, -1.0)); (auf(e.0, e.1, 1.75), auf(f.0, f.1, 1.0), 68.0) });
                    }
                }
                "basis" => {
                    let b: Vec<&Ort> = l.orte.iter().filter(|o| o.art == OrtArt::Stuetzpunkt).collect();
                    let o = b[(i / 3) % b.len()];
                    let q = |u: f32, n: f32, h: f32| { let p = o.lager_ort((u, n)); auf(p.0, p.1, h) };
                    bild = Some(match i % 3 { 0 => (q(620.0, 420.0, 260.0), q(60.0, -20.0, 0.0), 60.0), 1 => (q(230.0, 10.0, 2.4), q(100.0, 160.0, 5.0), 66.0), _ => (q(330.0, 10.0, 60.0), q(120.0, 180.0, 0.0), 60.0) });
                }
                // ---- a ground with one purpose (Anlagenart): from 120 m, from 30 m, from a man's height at its edge; one after the other
                was if l.orte.iter().any(|o| o.bestand.anlagen.iter().any(|a| format!("{:?}", a.art).to_lowercase() == was)) => {
                    let mut alle: Vec<(P, Vec<P>)> = l.orte.iter().flat_map(|o| o.bestand.anlagen.iter().filter(|a| format!("{:?}", a.art).to_lowercase() == was).map(move |a| ((o.x, o.z), a.ecken.clone()))).collect();
                    // (three views of each)
                    let nr = (landstrich::noise::hash2(wurf as i32, (i / 3) as i32, 0xA17A) as usize) % alle.len();
                    let (o, e) = alle.swap_remove(nr);
                    let m = landstrich::siedlung::anlagen::mitte(&e);
                    let p = (o.0 + m.0, o.1 + m.1);
                    let k = landstrich::siedlung::geo::kasten(&e);
                    let r = 0.5 * k.lang;
                    let w0 = landstrich::noise::hash2(wurf as i32, (i / 3) as i32, 0xA17B) as f32 / 4_294_967_296.0 * 6.283;
                    match i % 3 {
                        0 => { let weit = (0.75 * r + 40.0).min(170.0); bild = Some((auf(p.0 + weit * cos(w0), p.1 + weit * sin(w0), 120.0), auf(p.0, p.1, 0.0), if r > 110.0 { 74.0 } else { 58.0 })); }
                        1 => { let weit = (0.55 * k.kurz + 14.0).min(80.0); bild = Some((auf(p.0 + weit * cos(w0), p.1 + weit * sin(w0), 30.0), auf(p.0 - 0.2 * weit * cos(w0), p.1 - 0.2 * weit * sin(w0), 0.0), 64.0)); }
                        _ => for n in 0..36 {
                            let w = w0 + n as f32 * 2.4;
                            let weit = k.kurz * (0.18 + 0.32 * (n % 7) as f32 / 6.0);
                            let e = (p.0 + weit * cos(w), p.1 + weit * sin(w));
                            let y = if n < 18 { 1.9 } else { 5.0 };
                            if l.dach(e.0, e.1) == 0.0 && !l.wasser.nass(e.0, e.1, 0.5) && frei(e, (p.0 + 0.45 * (e.0 - p.0), p.1 + 0.45 * (e.1 - p.1)), [y - 0.5, y - 0.5]) {
                                bild = Some((auf(e.0, e.1, y), auf(p.0 - 0.3 * (e.0 - p.0), p.1 - 0.3 * (e.1 - p.1), 1.0), 68.0));
                                break;
                            }
                        },
                    }
                }
                // ---- a kind of house, a kind of ground
                was => {
                    let mut alle: Vec<(P, f32, f32)> = Vec::new();
                    for o in &l.orte {
                        alle.extend(o.bestand.haeuser.iter().filter(|h| format!("{:?}", h.art).to_lowercase() == was).map(|h| ((o.x + h.x, o.z + h.z), h.r, o.bestand.teile(h).iter().map(|t| t.first()).fold(0.0, f32::max))));
                        alle.extend(o.bestand.flaechen.iter().filter(|f| format!("{:?}", f.art).to_lowercase() == was && f.ecken.len() > 2).map(|f| { let m = landstrich::geo::mitte(&f.ecken); ((o.x + m.0, o.z + m.1), 0.5 * sqrt(landstrich::geo::flaeche(&f.ecken).abs()), 0.0) }));
                    }
                    if !alle.is_empty() {
                        let (p, r, hoch) = alle[(z(0.0, 1.0) * alle.len() as f32) as usize % alle.len()];
                        // (from above, then from the ground where the view is free)
                        let w0 = z(0.0, 6.283);
                        if i % 2 == 0 {
                            let weit = 1.3 * r + 26.0;
                            bild = Some((auf(p.0 + weit * cos(w0), p.1 + weit * sin(w0), 0.75 * weit + 0.4 * hoch), auf(p.0, p.1, 0.3 * hoch), 60.0));
                        } else {
                            for n in 0..24 {
                                let w = w0 + n as f32 * 0.2618;
                                let weit = r + 15.0;
                                let e = (p.0 + weit * cos(w), p.1 + weit * sin(w));
                                if l.dach(e.0, e.1) == 0.0 && !l.wasser.nass(e.0, e.1, 0.5) && frei(e, (p.0 + (r + 2.0) * cos(w), p.1 + (r + 2.0) * sin(w)), [0.5, 0.5]) {
                                    bild = Some((auf(e.0, e.1, 1.8), auf(p.0, p.1, 0.35 * hoch + 0.5), 66.0));
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            let Some((a, b, fov)) = bild else { out(&format!("  {art}_{i:02}: nichts gefunden\n")); continue };
            let y = |v: Vec3| v.y - l.hoehe(v.x as f32, v.z as f32) as f64;
            out(&format!("  {art}_{i:02}: {art}_{i:02}:{:.1},{:.1},{:.1},{:.1},{:.1},{:.1}\n", a.x, a.z, y(a), b.x, b.z, y(b)));
            alle.push((format!("{art}_{i:02}"), a, b, fov));
        }
    }
    alle
}

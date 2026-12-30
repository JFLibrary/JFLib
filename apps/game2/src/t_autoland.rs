// t_autoland -- (the region) game2 --landstrich-bilder DIR --nur autos_..: the cars that were left behind, where they stand
//
//   autos_strasse_N      streets with many parked cars, from a driver's height; autos_luft_N from low above; with --messen what a picture costs there
//   autos_van_N          a blue van at the kerb from six metres up; autos_platz_N_6, _30, _150 a car park from so far away
//   autos_dorf_N, autos_hof_N, autos_gewerbe_N     where other kinds stand
//   autos_film_N_KK      a Leopard drives over one in a street: twelve moments, from a fixed place; autos_rest_N what is left
//   autos_zaun_N         the same through a garden's fence or wall
//   autos_truck_N        a car pushed by a wheeled vehicle
//   autos_bahn_N         what did not get any farther on a motorway's shoulder; autos_planke_0: a Leopard through the rails in its middle
//   autos_brand_N        a shell among parked cars: after a second, after ten, half a minute, burnt out

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::autos::{self, Wagenart};
use game2_core::bauart::Art;
use game2_core::flugplatz::Land;
use game2_core::land_boden;
use game2_core::munster::Gelaende;
use game2_core::spiel::Eingabe;
use landstrich::orte::OrtArt;
use landstrich::typen::Zaunart;
use physics::math::sqrt;
use physics::Vec3;

use crate::bilder::Studio;
use crate::t_jet_bilder::{zeit, Foto};

const NICHTS: Eingabe = crate::t_jet::NICHTS;

/// a parked car: its place, where it looks, its kind; how many others stand within 40 m
struct Parkt {
    ort: Vec3,
    hin: [f64; 2],
    art: Wagenart,
    farbe: u8,
    nachbarn: usize,
    stadt: OrtArt,
}

fn alle(land: Land) -> Vec<Parkt> {
    let l = land.0;
    let mut out = Vec::new();
    for o in &l.orte {
        let d: Vec<&landstrich::typen::Ding> = o.bestand.dinge.iter().filter(|d| autos::von_ding(o, d).is_some()).collect();
        for a in &d {
            let Some((art, farbe, lage)) = land_boden::wagen(land, o, a) else { continue };
            let nachbarn = d.iter().filter(|b| (b.x - a.x).abs() < 40.0 && (b.z - a.z).abs() < 40.0).count();
            out.push(Parkt { ort: lage.pos, hin: [a.hin.0 as f64, a.hin.1 as f64], art, farbe, nachbarn, stadt: o.art });
        }
    }
    out
}

/// nothing but ground along a line
fn frei(land: Land, von: Vec3, d: [f64; 2], a: f64, b: f64, breit: f64) -> bool {
    let mut s = a;
    while s <= b {
        for q in [-breit, 0.0, breit] {
            let (x, z) = ((von.x + d[0] * s - d[1] * q) as f32, (von.z + d[1] * s + d[0] * q) as f32);
            if land.0.dach(x, z) > 0.0 || land.0.wasser.spiegel(x, z).is_some() || (land_boden::fest(land, x as f64, z as f64) - von.y).abs() > 1.6 {
                return false;
            }
        }
        s += 1.0;
    }
    true
}

pub fn lauf(st: &mut Studio, f: &mut Foto, g: &Gelaende, land: Land) -> Result<(), String> {
    if !["autos_strasse", "autos_luft", "autos_van", "autos_platz", "autos_dorf", "autos_hof", "autos_gewerbe", "autos_bahn", "autos_planke", "autos_brand", "autos_kosten", "autos_film", "autos_zaun", "autos_truck"].iter().any(|n| f.nur.is_some_and(|l| l.iter().any(|x| n.starts_with(x.as_str()) || x.starts_with(n)))) {
        return Ok(());
    }
    let mut alle = alle(land);
    let zahl = |a: OrtArt| alle.iter().filter(|p| p.stadt == a).count();
    crate::out(&format!("  {} stehengelassene Fahrzeuge: {} in Großstädten, {} in Städten, {} in Dörfern\n", alle.len(), zahl(OrtArt::Grossstadt), zahl(OrtArt::Stadt), zahl(OrtArt::Dorf)));
    let mut je = [0usize; Wagenart::ZAHL];
    alle.iter().for_each(|p| je[p.art as usize] += 1);
    crate::out(&format!("  {}\n", Wagenart::ALLE.iter().map(|a| format!("{} {}", a.mass().name.trim_start_matches("zivil_"), je[*a as usize])).collect::<Vec<_>>().join(", ")));
    alle.sort_by(|a, b| b.nachbarn.cmp(&a.nachbarn).then(a.ort.x.total_cmp(&b.ort.x)));
    let hoch = |p: Vec3, x: f64, z: f64, y: f64| Vec3::new(p.x + x, g.hoehe(p.x + x, p.z + z).max(land_boden::fest(land, p.x + x, p.z + z)) + y, p.z + z);
    // ---- what they cost: with them, without them, five times in turn (others may use the card meanwhile: the quicker frames count)
    let kosten = |st: &mut Studio, name: &str| -> Result<(), String> {
        let e = |e: gpu::GpuError| format!("{e}");
        let ts = st.dev.create_timestamps(2).map_err(e)?;
        let art = [0.0f32, 1.0, 1.35, 1.8];
        let mut v: [Vec<(f64, f64)>; 4] = Default::default();
        for r in 0..20 {
            st.sz.autos_zeigen(art[r % 4]).map_err(e)?;
            for k in 0..18 {
                let t = plat::time_us();
                let g = st.off.frame_gpu(&st.dev, &mut st.sz, &ts).map_err(e)?;
                if k >= 5 {
                    v[r % 4].push((g, (plat::time_us() - t) as f64 / 1000.0 - g));
                }
            }
        }
        st.sz.autos_zeigen(1.0).map_err(e)?;
        let q = |v: &[(f64, f64)], f: fn(&(f64, f64)) -> f64| { let mut x: Vec<f64> = v.iter().map(f).collect(); x.sort_unstable_by(f64::total_cmp); x[x.len() / 4] };
        let g: Vec<f64> = v.iter().map(|v| q(v, |v| v.0)).collect();
        let c: Vec<f64> = v.iter().map(|v| q(v, |v| v.1)).collect();
        crate::out(&format!("  {name}: ohne Autos {:.2} ms auf der Karte, mit ihnen {:+.2}, Stufen 1,35 mal so früh {:+.2}, 1,8 mal {:+.2}; Prozessor {:.2}, {:+.2}\n", g[0], g[1] - g[0], g[2] - g[0], g[3] - g[0], c[0], c[1] - c[0]));
        Ok(())
    };
    // ---- streets: the fullest ones, each in another place
    let mut da: Vec<Vec3> = Vec::new();
    let mut n = 0;
    for p in alle.iter().filter(|p| matches!(p.stadt, OrtArt::Grossstadt | OrtArt::Stadt)) {
        if n >= 6 || da.iter().any(|d| (*d - p.ort).length() < 700.0) || !frei(land, p.ort, p.hin, -16.0, 16.0, 1.0) {
            continue;
        }
        da.push(p.ort);
        let (h, q) = (p.hin, [-p.hin[1], p.hin[0]]);
        // (from the middle of the street: the side where there is none)
        let s = if frei(land, p.ort, q, 0.0, 7.0, 0.5) { 1.0 } else { -1.0 };
        let auge = hoch(p.ort, -h[0] * 11.0 + q[0] * s * 3.4, -h[1] * 11.0 + q[1] * s * 3.4, 1.75);
        let ziel = hoch(p.ort, h[0] * 6.0 + q[0] * s * 0.4, h[1] * 6.0 + q[1] * s * 0.4, 0.8);
        f.von(st, &format!("autos_strasse_{n}"), auge, ziel, 62.0)?;
        if f.will(&format!("autos_strasse_{n}")) {
            crate::t_landstrich::messen(st, &format!("autos_strasse_{n}"))?;
        }
        f.von(st, &format!("autos_luft_{n}"), hoch(p.ort, -h[0] * 60.0, -h[1] * 60.0, 45.0), p.ort, 55.0)?;
        if f.will(&format!("autos_kosten_{n}")) {
            for (was, auge, ziel) in [("Straße", auge, ziel), ("Luft", hoch(p.ort, -h[0] * 60.0, -h[1] * 60.0, 45.0), p.ort)] {
                let mut g = Foto { dir: f.dir, nur: None, w: f.w, h: f.h, fehler: 0 };
                g.von(st, &format!("autos_kosten_{n}_{was}"), auge, ziel, 60.0)?;
                kosten(st, &format!("autos_kosten_{n} {was}"))?;
            }
        }
        if f.will(&format!("autos_luft_{n}")) {
            crate::t_landstrich::messen(st, &format!("autos_luft_{n}"))?;
        }
        n += 1;
    }
    // ---- a blue van from above, a car park from near and far
    let mut da: Vec<Vec3> = Vec::new();
    for p in alle.iter().filter(|p| p.art == Wagenart::Van && matches!(p.farbe % autos::LACKE, 5 | 10) && matches!(p.stadt, OrtArt::Grossstadt | OrtArt::Stadt)) {
        if da.len() >= 3 || da.iter().any(|d| (*d - p.ort).length() < 700.0) {
            continue;
        }
        let q = [-p.hin[1], p.hin[0]];
        let Some(s) = [1.0, -1.0].into_iter().find(|s| frei(land, p.ort, [q[0] * s, q[1] * s], 0.0, 8.0, 1.0)) else { continue };
        f.von(st, &format!("autos_van_{}", da.len()), hoch(p.ort, p.hin[0] * 5.5 + q[0] * s * 6.5, p.hin[1] * 5.5 + q[1] * s * 6.5, 6.0), p.ort + Vec3::new(0.0, 0.7, 0.0), 58.0)?;
        da.push(p.ort);
    }
    // (a car park: three stand side by side, looking the same way)
    let mut da: Vec<Vec3> = Vec::new();
    for p in &alle {
        if da.len() >= 3 || da.iter().any(|d| (*d - p.ort).length() < 700.0) {
            continue;
        }
        let q = [-p.hin[1], p.hin[0]];
        let daneben = alle.iter().filter(|b| { let e = b.ort - p.ort; (e.x * p.hin[0] + e.z * p.hin[1]).abs() < 0.8 && (e.x * q[0] + e.z * q[1]).abs() < 9.0 }).count();
        let Some(v) = [1.0, -1.0].into_iter().find(|v| frei(land, p.ort, [p.hin[0] * v, p.hin[1] * v], 3.0, 8.0, 1.5)) else { continue };
        if daneben < 4 {
            continue;
        }
        for (weit, y) in [(6.0, 1.9), (30.0, 11.0), (150.0, 48.0)] {
            let name = format!("autos_platz_{}_{weit:.0}", da.len());
            f.von(st, &name, hoch(p.ort, p.hin[0] * v * weit * 0.9 + q[0] * weit * 0.42, p.hin[1] * v * weit * 0.9 + q[1] * weit * 0.42, y), p.ort + Vec3::new(0.0, 0.6, 0.0), 55.0)?;
        }
        da.push(p.ort);
    }
    // ---- other places
    for (name, wo) in [("autos_dorf", &(|p: &Parkt| p.stadt == OrtArt::Dorf && !matches!(p.art, Wagenart::Traktor | Wagenart::Anhaenger)) as &dyn Fn(&Parkt) -> bool), ("autos_hof", &|p| matches!(p.art, Wagenart::Traktor)), ("autos_gewerbe", &|p| matches!(p.art, Wagenart::Koffer | Wagenart::Kastenwagen | Wagenart::Pritsche | Wagenart::Stadtbus | Wagenart::Reisebus | Wagenart::Bagger))] {
        let mut da: Vec<Vec3> = Vec::new();
        for p in alle.iter().filter(|p| wo(p)) {
            if da.len() >= 4 || da.iter().any(|d| (*d - p.ort).length() < 900.0) {
                continue;
            }
            let k = [(1.0, 0.7), (-1.0, 0.7), (1.0, -0.7), (-1.0, -0.7)].into_iter().find(|k| { let l = sqrt(k.0 * k.0 + k.1 * k.1); frei(land, p.ort, [k.0 / l, k.1 / l], 0.0, 11.0, 0.3) });
            let Some(k) = k else { continue };
            f.von(st, &format!("{name}_{}", da.len()), hoch(p.ort, k.0 * 7.5, k.1 * 7.5, 1.9), p.ort + Vec3::new(0.0, 0.7, 0.0), 58.0)?;
            da.push(p.ort);
        }
    }
    let mut n = 0;
    for o in land.0.orte.iter().filter(|o| landstrich::abgestellt::ist_streifen(o) && o.bestand.dinge.len() > 2) {
        if n >= 4 {
            break;
        }
        let d = &o.bestand.dinge[o.bestand.dinge.len() - 1];
        let p = Vec3::new((o.x + d.x) as f64, land_boden::fest(land, (o.x + d.x) as f64, (o.z + d.z) as f64), (o.z + d.z) as f64);
        let h = [d.hin.0 as f64, d.hin.1 as f64];
        f.von(st, &format!("autos_bahn_{n}"), hoch(p, -h[0] * 14.0 - h[1] * 5.5, -h[1] * 14.0 + h[0] * 5.5, 2.2), hoch(p, h[0] * 10.0, h[1] * 10.0, 1.0), 60.0)?;
        n += 1;
    }
    // ---- a tank over one
    let nummer = |st: &Studio, a: Art| st.s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art == a));
    let fahren = |st: &mut Studio, f: &mut Foto, name: String, wer: Art, ort: Vec3, d: [f64; 2], weit: f64, kamera: Vec3, blick: Vec3, tempo: f64, schritte: u32| -> Result<(), String> {
        let Some(i) = nummer(st, wer) else { return Err(format!("{} fehlt", wer.name())) };
        let start = Vec3::new(ort.x - d[0] * weit, 0.0, ort.z - d[1] * weit);
        let start = Vec3::new(start.x, land_boden::fest(land, start.x, start.z) + 0.1, start.z);
        st.s.versetzen(i, start, physics::math::atan2(-d[0], -d[1]));
        st.s.benutzen(&format!("panzer:{i}"));
        for _ in 0..50 {
            st.s.tick(&NICHTS);
        }
        if let Some(p) = st.s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(i)) {
            p.fahrt = tempo;
            let k = p.koerper;
            st.s.sim.set_velocity(k, Vec3::new(d[0] * tempo, 0.0, d[1] * tempo), Vec3::ZERO);
        }
        let mut worte = Vec::new();
        for k in 0..12 {
            f.von(st, &format!("{name}_{k:02}"), kamera, blick, 52.0)?;
            for _ in 0..schritte {
                st.tick(&Eingabe { vor: 1.0, ..NICHTS }, zeit())?;
            }
            let v = st.s.gefecht.as_ref().and_then(|g| g.panzer.get(i)).and_then(|p| st.s.sim.velocity(p.koerper)).map_or(0.0, |v| v.0.length());
            worte.push(format!("{:.0}", v * 3.6));
        }
        crate::out(&format!("  {name}: km/h {}\n", worte.join(" ")));
        Ok(())
    };
    for (n, winkel) in [(0usize, 0.0f64), (1, 90.0), (2, 38.0), (3, 60.0)] {
        if !f.will(&format!("autos_film_{n}")) && !f.will(&format!("autos_rest_{n}")) {
            continue;
        }
        let (s, c) = physics::math::sincos(winkel * core::f64::consts::PI / 180.0);
        let gut = alle.iter().skip(n * 7).filter(|p| !p.art.mass().gross && p.art != Wagenart::Motorrad && matches!(p.stadt, OrtArt::Grossstadt | OrtArt::Stadt)).find_map(|p| {
            [1.0, -1.0].into_iter().find_map(|v| {
                let d = [(p.hin[0] * c - p.hin[1] * s) * v, (p.hin[1] * c + p.hin[0] * s) * v];
                let q = [-d[1], d[0]];
                (frei(land, p.ort, d, -17.0, 15.0, 2.0)).then(|| [1.0, -1.0].into_iter().find(|e| frei(land, p.ort, [q[0] * e, q[1] * e], 0.0, 10.0, 1.5)).map(|e| (p, d, [q[0] * e, q[1] * e]))).flatten()
            })
        });
        let Some((p, d, q)) = gut else { crate::out(&format!("  autos_film_{n}: keine Stelle\n")); continue };
        crate::out(&format!("  autos_film_{n}: {} bei {:.0}, {:.0}\n", p.art.mass().name, p.ort.x, p.ort.z));
        // (one track goes over it)
        let ort = p.ort + Vec3::new(q[0] * -1.0, 0.0, q[1] * -1.0) * if n == 1 { 0.0 } else { 1.1 };
        let kamera = hoch(p.ort, q[0] * 7.6 + d[0] * 5.0, q[1] * 7.6 + d[1] * 5.0, 2.7);
        fahren(st, f, format!("autos_film_{n}"), Art::Leopard, ort, d, 11.5, kamera, p.ort + Vec3::new(0.0, 0.9, 0.0), 7.0, 11)?;
        for _ in 0..90 {
            st.tick(&Eingabe { vor: 1.0, ..NICHTS }, zeit())?;
        }
        f.von(st, &format!("autos_rest_{n}_a"), hoch(p.ort, q[0] * 4.4 + d[0] * 2.4, q[1] * 4.4 + d[1] * 2.4, 2.2), p.ort + Vec3::new(0.0, 0.3, 0.0), 52.0)?;
        f.von(st, &format!("autos_rest_{n}_b"), hoch(p.ort, q[0] * 3.0 - d[0] * 4.6, q[1] * 3.0 - d[1] * 4.6, 2.0), p.ort + Vec3::new(0.0, 0.3, 0.0), 52.0)?;
        crate::out(&format!("  {}\n", st.sz.autos_stand()));
    }
    // ---- through fences and walls
    let mut n = 0;
    for (art, name) in [(Zaunart::Latten, "latten"), (Zaunart::Mauer, "mauer"), (Zaunart::Hecke, "hecke"), (Zaunart::Maschen, "maschen"), (Zaunart::Gelaender, "gelaender")] {
        let name = format!("autos_zaun_{name}");
        if !f.will(&name) {
            continue;
        }
        let gut = land.0.orte.iter().filter(|o| matches!(o.art, OrtArt::Dorf | OrtArt::Stadt)).flat_map(|o| o.bestand.zaeune.iter().filter(|z| z.art == art && z.hoch < 2.4).flat_map(move |z| z.punkte.windows(2).map(move |w| (o, w)))).find_map(|(o, w)| {
            let (dx, dz) = ((w[1].0 - w[0].0) as f64, (w[1].1 - w[0].1) as f64);
            let l = sqrt(dx * dx + dz * dz);
            let m = Vec3::new((o.x + 0.5 * (w[0].0 + w[1].0)) as f64, 0.0, (o.z + 0.5 * (w[0].1 + w[1].1)) as f64);
            let m = Vec3::new(m.x, land_boden::fest(land, m.x, m.z), m.z);
            let d = [-dz / l.max(1e-6), dx / l.max(1e-6)];
            (l > 9.0 && frei(land, m, d, -16.0, 14.0, 2.2) && frei(land, m, [d[1], -d[0]], -8.0, 8.0, 1.0)).then_some((m, d))
        });
        let Some((m, d)) = gut else { crate::out(&format!("  {name}: keine Stelle\n")); continue };
        let q = [-d[1], d[0]];
        fahren(st, f, name, Art::Leopard, m, d, 11.0, hoch(m, q[0] * 7.5 + d[0] * 8.0, q[1] * 7.5 + d[1] * 8.0, 3.4), m + Vec3::new(0.0, 0.8, 0.0), 8.0, 14)?;
        n += 1;
    }
    let _ = n;
    // ---- through the rails between a motorway's ways
    if f.will("autos_planke_0") {
        let gut = land.0.wege.kanten.iter().filter(|k| k.art == landstrich::wege::Art::Autobahn && k.lang() > 600.0).find_map(|k| {
            (5..(k.lang() / 40.0) as i32 - 5).find_map(|i| {
                let t = 40.0 * i as f32;
                let (p, r) = (k.ort(t, 0.0), k.richtung(t));
                let (x, z) = ((k.um.0 + p.0) as f64, (k.um.1 + p.1) as f64);
                let m = Vec3::new(x, land_boden::fest(land, x, z), z);
                let q = [r.1 as f64, -r.0 as f64];
                (!k.oben(t) && frei(land, m, q, -13.0, 13.0, 3.0)).then_some((m, q))
            })
        });
        if let Some((m, d)) = gut {
            let q = [-d[1], d[0]];
            fahren(st, f, String::from("autos_planke_0"), Art::Leopard, m, d, 12.0, hoch(m, q[0] * 7.0 + d[0] * 9.0, q[1] * 7.0 + d[1] * 9.0, 2.6), m + Vec3::new(0.0, 0.5, 0.0), 9.0, 13)?;
        }
    }
    // ---- a shell among them
    if f.will("autos_brand") {
        let gut = alle.iter().skip(9).filter(|p| !p.art.mass().gross && p.art != Wagenart::Motorrad && matches!(p.stadt, OrtArt::Grossstadt | OrtArt::Stadt)).find_map(|p| { let q = [-p.hin[1], p.hin[0]]; (frei(land, p.ort, q, 0.0, 13.0, 1.0) && alle.iter().filter(|e| (e.ort - p.ort).length() < 6.0).count() > 3).then_some((p, q)) });
        if let Some((p, q)) = gut {
            let i = nummer(st, Art::Jeep).ok_or("kein Jeep")?;
            let o = p.ort + Vec3::new(q[0] * 30.0, 0.0, q[1] * 30.0);
            st.s.versetzen(i, Vec3::new(o.x, land_boden::fest(land, o.x, o.z) + 0.2, o.z), 0.0);
            st.s.benutzen(&format!("panzer:{i}"));
            for _ in 0..40 {
                st.s.tick(&NICHTS);
            }
            {
                let game2_core::spiel::Spiel { autos, sim, laute, karte, .. } = &mut st.s;
                autos.beschuss(sim, karte.as_mut().and_then(|k| k.land_boden.as_mut()), p.ort + Vec3::new(0.9, 0.4, 0.5), Vec3::new(0.0, -1.0, 0.0), 9.0, 1.0, laute);
            }
            let (auge, ziel) = (hoch(p.ort, q[0] * 10.0 + p.hin[0] * 4.0, q[1] * 10.0 + p.hin[1] * 4.0, 2.6), p.ort + Vec3::new(0.0, 1.3, 0.0));
            for (n, takte) in [(0, 45), (1, 9 * 60), (2, 16 * 60), (3, 24 * 60)] {
                for _ in 0..takte {
                    st.tick(&NICHTS, zeit())?;
                }
                f.von(st, &format!("autos_brand_{n}"), auge, ziel, 58.0)?;
            }
        }
    }
    // ---- pushed by a light one
    if f.will("autos_truck") {
        let gut = alle.iter().filter(|p| !p.art.mass().gross && matches!(p.stadt, OrtArt::Grossstadt | OrtArt::Stadt)).find_map(|p| { let q = [-p.hin[1], p.hin[0]]; (frei(land, p.ort, p.hin, -17.0, 17.0, 2.0) && frei(land, p.ort, q, 0.0, 9.0, 1.0)).then_some((p, q)) });
        if let Some((p, q)) = gut {
            let d = p.hin;
            fahren(st, f, String::from("autos_truck_0"), Art::Jeep, p.ort + Vec3::new(q[0] * 0.5, 0.0, q[1] * 0.5), d, 10.0, hoch(p.ort, q[0] * 7.0 + d[0] * 5.0, q[1] * 7.0 + d[1] * 5.0, 2.4), p.ort + Vec3::new(d[0] * 2.0, 0.6, d[1] * 2.0), 11.0, 10)?;
        }
    }
    Ok(())
}

/// cars in towns' streets, some way from one another: the driver's side free, whom somebody can drive (t_fahrbilder.rs)
pub fn strassenwagen(g: &Gelaende, land: Land) -> Vec<(Vec3, physics::Iso, Wagenart)> {
    let mut v = alle(land);
    v.sort_by(|a, b| b.nachbarn.cmp(&a.nachbarn).then(a.ort.x.total_cmp(&b.ort.x)));
    let mut da: Vec<(Vec3, physics::Iso, Wagenart)> = Vec::new();
    for p in v.iter().filter(|p| matches!(p.stadt, OrtArt::Grossstadt | OrtArt::Stadt) && matches!(p.art, Wagenart::Kompakt | Wagenart::Kombi | Wagenart::Limousine | Wagenart::Gelaendewagen)) {
        let gier = physics::math::atan2(p.hin[0], p.hin[1]);
        let l = physics::Iso::new(Vec3::new(p.ort.x, p.ort.y.max(g.hoehe(p.ort.x, p.ort.z)), p.ort.z), physics::Quat::from_axis_angle(Vec3::Y, gier));
        let q = l.rot.rotate(Vec3::X);
        if da.iter().all(|d| (d.0 - p.ort).length() > 900.0) && frei(land, p.ort, [q.x, q.z], 0.0, 5.0, 1.0) {
            da.push((p.ort, l, p.art));
            if da.len() == 6 {
                break;
            }
        }
    }
    da
}

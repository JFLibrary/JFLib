// t_landstrich -- the region of 100 x 60 km in pictures: game2 --landstrich-bilder DIR --landstrich [SEED] [--nur NAME,..]
//
//   lufta_..    from the air over a city, a town, the mountains, the great river, from high above
//   tief_..     low over a village, a road, a stream, on the ground
//   platz_..    the airfield in the east
//   --flug      a transport plane from the runway in the west to a stop on the one in the east, flown by the script: where it is every half
//               minute, a picture now and then; in between the frames of a stretch are timed while the land comes in as in the window

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use landstrich::netz::Klasse;
use landstrich::orte::OrtArt;
use game2_core::flugplatz::{AUFSETZEN, BAHN_X, BAHN_Z, OST, PLATZ_Y};
use game2_core::spiel::Eingabe;
use physics::math::{atan2, sqrt};
use physics::Vec3;

use crate::bilder::{aufloesung, speichern, Studio};
use crate::out;
use crate::t_jet_bilder::{setzen, zeit, Foto};

pub fn bilder(dir: &str) -> i32 {
    match if crate::flag("--truemmer") { crate::t_truemmer::stadt } else if crate::arg("--messen").as_deref() == Some("laden") { crate::t_laden::lauf } else if crate::flag("--baumfilm") { crate::t_baumfilm::lauf } else if crate::flag("--film") { crate::t_laden::film } else if crate::flag("--flug") { flug } else if crate::flag("--kreuzungen") { crate::t_strassen::bilder } else if crate::flag("--rundgang") { crate::t_rundgang::bilder } else if crate::arg("--umschau").is_some() { crate::t_umschau::lauf } else if crate::flag("--wege") { crate::t_wege_bilder::lauf } else if crate::flag("--himmel") { crate::t_himmel_bilder::lauf } else if crate::flag("--wald") { crate::t_wald_bilder::lauf } else if crate::flag("--felder") { crate::t_feld_bilder::lauf } else { lauf }(dir.trim_end_matches(['/', '\\'])) {
        Ok(n) => i32::from(n > 0),
        Err(e) => {
            out(&format!("game2 --landstrich-bilder: {e}\n"));
            1
        }
    }
}

fn lauf(dir: &str) -> Result<u32, String> {
    let nur: Option<Vec<String>> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect());
    let (w, h) = aufloesung();
    let t0 = plat::time_us();
    let mut st = Studio::munster(w, h)?;
    st.sz.bild.wetter = crate::luft::wetter_arg();
    let g = st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("keine Karte")?;
    let l = g.land.ok_or("--landstrich fehlt")?.0;
    out(&format!("  bereit nach {:.1} s\n", (plat::time_us() - t0) as f64 / 1e6));
    if crate::flag("--speicher") {
        crate::ledger::stand("geladen", &st.sz, &st.dev);
    }
    let mut f = Foto { dir, nur: nur.as_deref(), w, h, fehler: 0 };
    let hoch = |x: f64, z: f64, y: f64| Vec3::new(x, g.hoehe(x, z) + y, z);
    let ort = |a: OrtArt, n: usize| l.orte.iter().filter(|o| o.art == a).nth(n).map(|o| (o.x as f64, o.z as f64));
    // ---- the west airfield from the air, the land behind it
    f.von(&mut st, "luft_west", hoch(-900.0, 2600.0, 700.0), hoch(1500.0, -3000.0, 0.0), 60.0)?;
    if let Some((x, z)) = ort(OrtArt::Grossstadt, 0) {
        f.von(&mut st, "luft_stadt_600", hoch(x - 3400.0, z + 1500.0, 600.0), hoch(x, z, 0.0), 60.0)?;
        f.von(&mut st, "luft_stadt_150", hoch(x - 1300.0, z + 300.0, 150.0), hoch(x + 200.0, z, 0.0), 60.0)?;
        f.von(&mut st, "tief_stadt", hoch(x - 60.0, z + 14.0, 2.0), hoch(x + 200.0, z + 4.0, 3.0), 65.0)?;
        f.von(&mut st, "luft_4000", hoch(x - 9000.0, z + 6000.0, 4000.0), hoch(x + 3000.0, z, 0.0), 60.0)?;
    }
    if let Some((x, z)) = ort(OrtArt::Stadt, 3) {
        f.von(&mut st, "luft_kleinstadt", hoch(x - 800.0, z + 500.0, 220.0), hoch(x, z, 0.0), 60.0)?;
    }
    if let Some((x, z)) = ort(OrtArt::Dorf, 40) {
        f.von(&mut st, "luft_dorf", hoch(x - 420.0, z + 380.0, 130.0), hoch(x, z, 0.0), 60.0)?;
        f.von(&mut st, "tief_dorf", hoch(x - 190.0, z + 10.0, 3.0), hoch(x, z, 4.0), 60.0)?;
    }
    orte(&mut st, &mut f, &g, l)?;
    crate::t_autoland::lauf(&mut st, &mut f, &g, g.land.ok_or("kein Land")?)?;
    crate::t_fahrzeugbilder::lauf(&mut st, &mut f, &g, g.land.ok_or("kein Land")?)?;
    crate::t_fahrbilder::lauf(&mut st, &mut f, &g, g.land.ok_or("kein Land")?)?;
    crate::t_gefecht_bilder::lauf(&mut st, &mut f, &g, g.land.ok_or("kein Land")?)?;
    // ---- the great river, a bridge over it
    let s = &l.wasser.stroeme[0];
    let p = s.punkte[s.punkte.len() / 2];
    f.von(&mut st, "luft_strom", hoch(p.0 as f64 - 500.0, p.1 as f64 + 900.0, 260.0), hoch(p.0 as f64, p.1 as f64 - 600.0, 0.0), 60.0)?;
    f.von(&mut st, "tief_strom", hoch(p.0 as f64 - 110.0, p.1 as f64, 4.0), hoch(p.0 as f64 + 60.0, p.1 as f64 - 200.0, 0.0), 60.0)?;
    if let Some(t) = l.netz.stuecke.iter().find(|t| t.bruecke && t.klasse == Klasse::Autobahn) {
        f.von(&mut st, "tief_bruecke", hoch(t.a.0 as f64 - 90.0, t.a.1 as f64 + 120.0, 22.0), Vec3::new(t.a.0 as f64, t.y[0] as f64, t.a.1 as f64), 60.0)?;
    }
    if let Some(t) = l.netz.strassen.iter().filter(|s| s.klasse == Klasse::Haupt && s.punkte.len() > 60).nth(4) {
        let (a, b) = (t.punkte[30], t.punkte[34]);
        f.von(&mut st, "tief_strasse", Vec3::new(a.0 as f64, t.y[30] as f64 + 1.8, a.1 as f64), Vec3::new(b.0 as f64, t.y[34] as f64 + 1.0, b.1 as f64), 60.0)?;
    }
    // ---- the mountains: the highest place there is
    let mut best = (0.0f32, 0usize);
    for (k, v) in l.feld.v.iter().enumerate() {
        let (x, z) = l.feld.ort(k);
        if *v > best.0 && z.abs() < 24_000.0 && x < 88_000.0 {
            best = (*v, k);
        }
    }
    let q = l.feld.ort(best.1);
    f.von(&mut st, "luft_gebirge", hoch(q.0 as f64 - 5200.0, q.1 as f64 - 3000.0, 520.0), hoch(q.0 as f64, q.1 as f64, 0.0), 60.0)?;
    // ---- the flag of a town's barracks
    let fahne = st.s.karte.as_ref().and_then(|k| k.kasernen.as_ref()).and_then(|k| k.liste.iter().find(|k| !k.haupt && !k.lager)).map(|k| k.fahne);
    if let Some(p) = fahne {
        f.von(&mut st, "kaserne_fahne", p + Vec3::new(11.0, 2.2, 14.0), p + Vec3::new(0.0, 5.0, 0.0), 60.0)?;
        f.von(&mut st, "kaserne_luft", p + Vec3::new(120.0, 60.0, 150.0), p, 55.0)?;
    }
    // ---- a shell and a bomb out there: black places on a meadow and on a road, the smoke gone
    if f.will("schwarz_wiese") || f.will("schwarz_strasse") {
        let wiese = crate::t_land_boden::feld(&g, g.land.ok_or("kein Land")?, 200.0, 60.0, 0.03, 2.0, 1).ok_or("keine Wiese")?;
        let st0 = l.netz.strassen.iter().filter(|s| s.klasse == Klasse::Haupt && s.punkte.len() > 60).nth(4).ok_or("keine Straße")?;
        let str = [st0.punkte[30].0 as f64, st0.punkte[30].1 as f64];
        for (name, [x, z]) in [("schwarz_wiese", wiese), ("schwarz_strasse", str)] {
            let o = Vec3::new(x, g.hoehe(x, z) + 0.1, z);
            if let Some(k) = st.s.karte.as_mut() {
                k.einschlag(&mut st.s.sim, o, 9.0, 70 + x as u32 % 9, true);
                k.einschlag(&mut st.s.sim, o + Vec3::new(9.0, 0.3, -7.0), 60.0, 80 + x as u32 % 9, true);
            }
            for _ in 0..30 {
                st.tick(&NICHTS, zeit())?;
            }
            f.von(&mut st, name, o + Vec3::new(-11.0, 6.0, 13.0), o + Vec3::new(3.0, 0.0, -3.0), 60.0)?;
        }
    }
    // ---- the road out of the barracks
    f.von(&mut st, "ausfahrt_tor", hoch(-279.0, 880.0, 3.0), hoch(-279.0, 960.0, 0.5), 65.0)?;
    f.von(&mut st, "ausfahrt_wald", hoch(40.0, 1200.0, 3.0), hoch(118.0, 1262.0, 0.5), 65.0)?;
    f.von(&mut st, "ausfahrt_luft", hoch(-120.0, 1390.0, 120.0), hoch(-60.0, 1150.0, 0.0), 65.0)?;
    // ---- the airfield in the east
    let o = game2_core::flugplatz::OST;
    f.von(&mut st, "platz_ost_luft", Vec3::new(o - 700.0, 232.0, 1000.0), Vec3::new(o - 1060.0, 12.0, 300.0), 60.0)?;
    f.von(&mut st, "platz_ost_bahn", Vec3::new(o - 1120.0, 14.2, 780.0), Vec3::new(o - 1120.0, 12.0, 200.0), 55.0)?;
    f.von(&mut st, "platz_ost_kaserne", Vec3::new(o - 120.0, 60.0, 1190.0), Vec3::new(o, 12.0, 900.0), 60.0)?;
    f.von(&mut st, "platz_ost_fern", Vec3::new(o - 9000.0, 900.0, 4000.0), Vec3::new(o - 1120.0, 12.0, 0.0), 45.0)?;
    if crate::flag("--speicher") {
        crate::ledger::stand("nach den Bildern", &st.sz, &st.dev);
    }
    Ok(f.fehler)
}

/// `--messen`: how long the GPU takes for the view as it is, the median of 40 frames (after 12), and the scene's preparation
pub(crate) fn messen(st: &mut Studio, name: &str) -> Result<(), String> {
    if !crate::flag("--messen") {
        return Ok(());
    }
    let ts = st.dev.create_timestamps(2).map_err(|e| format!("{e}"))?;
    let (mut gpu, mut vor) = (Vec::new(), Vec::new());
    for k in 0..52 {
        let t = plat::time_us();
        let g = st.off.frame_gpu(&st.dev, &mut st.sz, &ts).map_err(|e| format!("{e}"))?;
        if k >= 12 {
            gpu.push(g);
            vor.push((plat::time_us() - t) as f64 / 1000.0 - g);
        }
    }
    gpu.sort_unstable_by(f64::total_cmp);
    vor.sort_unstable_by(f64::total_cmp);
    out(&format!("  {name}: GPU {:.2} ms (Median), {:.2} (90 %); sonst {:.2} ms; {}\n", gpu[20], gpu[36], vor[20], st.sz.land_stand()));
    // (`--messen teile`: and each pass)
    if crate::arg("--messen").as_deref() == Some("teile") {
        let (a, b) = crate::im_bild::messen(st, 6, 24, 0, &mut |_, _| {})?;
        crate::im_bild::bericht(&crate::im_bild::titel(name, &st.sz), &a, &b);
    }
    Ok(())
}

/// `--flug kamera`: a camera over the great city and across a town, 230 m/s and 160 m high, then 25 m/s along the streets: the frames as in the
/// window while the land comes in
fn kameraflug(dir: &str) -> Result<u32, String> {
    let (w, h) = aufloesung();
    let mut st = Studio::munster(w, h)?;
    let g = st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("keine Karte")?;
    let l = g.land.ok_or("--landstrich fehlt")?.0;
    let o = l.orte.iter().find(|o| o.art == OrtArt::Grossstadt).ok_or("keine Stadt")?;
    let (mx, mz) = (o.x as f64, o.z as f64);
    let mut fehler = 0;
    for (name, tempo, hoch, von, dauer) in [("schnell", 230.0, 160.0, -4200.0f64, 36.0f64), ("tief", 25.0, 3.0, -260.0, 20.0)] {
        // (there first: what is about the beginning comes in)
        let ort = |s: f64| { let x = mx + von + s; Vec3::new(x, g.hoehe(x, mz + 40.0) + hoch, mz + 40.0) };
        let blick = |st: &mut Studio, s: f64| { let a = ort(s); st.sz.bild.ansicht = crate::bilder::ansicht(a, a + Vec3::new(100.0, if hoch > 50.0 { -28.0 } else { 0.0 }, 0.0)); };
        st.bild(zeit());
        st.sz.bild.im_panzer = false;
        blick(&mut st, 0.0);
        for _ in 0..1500 {
            st.zeichnen()?;
            if st.sz.land_wartet() == 0 {
                break;
            }
            plat::sleep_ms(2);
        }
        let mut z: Vec<(u64, u64)> = Vec::new();
        let mut hinauf: Vec<usize> = Vec::new();
        let n = (dauer * 60.0) as usize;
        for k in 0..n {
            blick(&mut st, tempo * k as f64 / 60.0);
            let (_, v, b) = st.off.frame_zeiten(&st.dev, &mut st.sz, false).map_err(|e| format!("{e}"))?;
            z.push((v, v + b));
            hinauf.push(st.sz.land_hinauf());
            if v + b < 16_600 {
                plat::sleep_ms(((16_600 - v - b) / 1000) as u32);
            }
        }
        let teil = |f: fn(&(u64, u64)) -> u64, p: usize| { let mut x: Vec<u64> = z.iter().map(f).collect(); x.sort_unstable(); x[(x.len() - 1) * p / 1000] as f64 / 1000.0 };
        let ueber = z.iter().filter(|t| t.1 > 16_700).count();
        out(&format!("  {name}: Bild {:.1} ms (Median), {:.1} (95 %), {:.1} (99 %), {:.1} (schlechtestes), {ueber} von {n} über 16,7 ms; davon Vorbereitung {:.1} / {:.1} / {:.1} ms; {}\n", teil(|t| t.1, 500), teil(|t| t.1, 950), teil(|t| t.1, 990), teil(|t| t.1, 1000), teil(|t| t.0, 500), teil(|t| t.0, 990), teil(|t| t.0, 1000), st.sz.land_stand()));
        // (the frames in which something was put up against the others)
        for (was, ja) in [("mit Neuem", true), ("ohne", false)] {
            let mut x: Vec<u64> = (1..n).filter(|&k| (hinauf[k] > hinauf[k - 1]) == ja).map(|k| z[k].1).collect();
            x.sort_unstable();
            if !x.is_empty() {
                let q = |p: usize| x[(x.len() - 1) * p / 1000] as f64 / 1000.0;
                out(&format!("  {name}:   {was}: {} Bilder, {:.1} ms (Median), {:.1} (95 %), {:.1} (99 %), {:.1}\n", x.len(), q(500), q(950), q(990), q(1000)));
            }
        }
        let img = st.bild_lesen(1)?;
        fehler += u32::from(!speichern(dir, &format!("kameraflug_{name}"), &img, w, h));
    }
    Ok(fehler)
}

/// the places' own pictures (names from `ort_`): in their streets, before their buildings, from low above; `--blicke NAME:x,z,h,x,z,h;..`: from
/// anywhere to anywhere (heights over the ground)
fn orte(st: &mut Studio, f: &mut Foto, g: &game2_core::munster::Gelaende, l: &'static landstrich::Landstrich) -> Result<(), String> {
    use landstrich::typen::{merkmal, Dachform, Gassenart, Grund, Haus, Hausart, Ortstyp};
    let hoch = |x: f64, z: f64, y: f64| Vec3::new(x, g.hoehe(x, z) + y, z);
    if let Some(b) = crate::arg("--blicke") {
        for b in b.split(';') {
            let Some((name, z)) = b.split_once(':') else { continue };
            let z: Vec<f64> = z.split(',').filter_map(|z| z.parse().ok()).collect();
            if let [x, z, h, u, v, w] = z[..] {
                f.von(st, name, hoch(x, z, h), hoch(u, v, w), 60.0)?;
                messen(st, name)?;
            }
        }
    }
    let will = |f: &Foto, n: &str| f.will(n);
    // (a place's nth of a kind)
    let stadt = |a: OrtArt, n: usize| l.orte.iter().filter(|o| o.art == a).nth(n);
    let von = |o: &landstrich::orte::Ort, p: (f32, f32)| ((o.x + p.0) as f64, (o.z + p.1) as f64);
    // ---- before a building: `weit` m from its front, a little aside, the eye so high, looking at its middle; no other roof over the eye
    let davor = |o: &landstrich::orte::Ort, h: &Haus, weit: f32, auge: f64| -> Option<(Vec3, Vec3)> {
        let t = o.bestand.teile(h).iter().max_by(|a, b| (a.breit * a.first()).total_cmp(&(b.breit * b.first())))?;
        let ziel = (t.x, t.z);
        for (q, k) in [(0.35f32, 1.0f32), (-0.35, 1.0), (0.0, 1.0), (0.7, 0.9), (-0.7, 0.9), (0.0, 0.6), (0.4, 0.6), (-0.4, 0.6)] {
            let d = (t.hin.0 - t.hin.1 * q, t.hin.1 + t.hin.0 * q);
            let e = (t.x + d.0 * (weit * k + 0.5 * t.tief), t.z + d.1 * (weit * k + 0.5 * t.tief));
            let frei = (0..8).all(|i| { let s = i as f32 / 8.0 * 0.8; let p = (e.0 + (ziel.0 - e.0) * s * (weit * k) / (weit * k + 0.5 * t.tief), e.1 + (ziel.1 - e.1) * s * (weit * k) / (weit * k + 0.5 * t.tief)); l.dach(o.x + p.0, o.z + p.1) as f64 <= if auge > 8.0 { auge } else { 0.0 } });
            if frei && !l.wasser.nass(o.x + e.0, o.z + e.1, 0.5) {
                let (a, b) = (von(o, e), von(o, ziel));
                return Some((hoch(a.0, a.1, auge), hoch(b.0, b.1, 0.42 * t.first() as f64)));
            }
        }
        None
    };
    // ---- along a street of a kind, as near to the place's middle as can be, 60 m of it straight on
    let entlang = |o: &landstrich::orte::Ort, gut: &dyn Fn(&landstrich::typen::Gasse) -> bool, ab: f32| -> Option<(Vec3, Vec3)> {
        let mut best: (f32, Option<(Vec3, Vec3)>) = (f32::MAX, None);
        for s in o.bestand.gassen.iter().filter(|s| gut(s)) {
            for w in s.punkte.windows(2) {
                let (dx, dz) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
                let lang = landstrich::math::sqrt(dx * dx + dz * dz);
                let m = landstrich::math::sqrt(w[0].0 * w[0].0 + w[0].1 * w[0].1);
                if lang < 26.0 || m < ab {
                    continue;
                }
                let wert = m - ab - 1.2 * lang.min(90.0);
                if wert < best.0 {
                    // (on the pavement)
                    let (nx, nz) = (-dz / lang, dx / lang);
                    let q = (s.halb + 0.4 * s.gehweg).min(5.0) * 0.8;
                    let a = von(o, (w[0].0 + nx * q + dx * 0.05, w[0].1 + nz * q + dz * 0.05));
                    let b = von(o, (w[0].0 + dx / lang * 60.0, w[0].1 + dz / lang * 60.0));
                    best = (wert, Some((hoch(a.0, a.1, 1.75), hoch(b.0, b.1, 5.0))));
                }
            }
        }
        best.1
    };
    let nimm = |st: &mut Studio, f: &mut Foto, name: &str, wo: Option<(Vec3, Vec3)>, fov: f64| -> Result<(), String> {
        match wo {
            Some((a, b)) => { if will(f, name) { out(&format!("  {name}: --blicke {name}:{:.0},{:.0},{:.1},{:.0},{:.0},{:.1}\n", a.x, a.z, a.y - g.hoehe(a.x, a.z), b.x, b.z, b.y - g.hoehe(b.x, b.z))); } f.von(st, name, a, b, fov)?; if will(f, name) { messen(st, name)?; } Ok(()) }
            None => { if will(f, name) { out(&format!("  {name}: gibt es in diesem Land nicht\n")); } Ok(()) }
        }
    };
    let Some(gross) = stadt(OrtArt::Grossstadt, 0) else { return Ok(()) };
    // ---- open land from the same height, to measure against
    nimm(st, f, "frei_300", Some((hoch(gross.x as f64 - 9000.0, gross.z as f64 + 9000.0, 300.0), hoch(gross.x as f64 - 9700.0, gross.z as f64 + 8300.0, 0.0))), 60.0)?;
    let (mx, mz) = (gross.x as f64, gross.z as f64);
    // ---- the great city: from the air, its old lanes, its market, streets of 1890, slabs, works, station
    nimm(st, f, "ort_600", Some((hoch(mx - 900.0, mz + 1500.0, 600.0), hoch(mx, mz, 0.0))), 60.0)?;
    nimm(st, f, "ort_300", Some((hoch(mx + 700.0, mz + 700.0, 300.0), hoch(mx, mz, 0.0))), 60.0)?;
    nimm(st, f, "ort_150", Some((hoch(mx - 330.0, mz + 420.0, 150.0), hoch(mx + 40.0, mz, 0.0))), 60.0)?;
    nimm(st, f, "ort_60", Some((hoch(mx + 150.0, mz + 160.0, 60.0), hoch(mx, mz, 0.0))), 60.0)?;
    nimm(st, f, "ort_gasse", entlang(gross, &|s| s.art == Gassenart::Gasse, 60.0), 65.0)?;
    nimm(st, f, "ort_gasse2", entlang(gross, &|s| s.art == Gassenart::Gasse, 150.0), 65.0)?;
    let markt = |o: &landstrich::orte::Ort| -> Option<(Vec3, Vec3)> {
        let d = o.bestand.dinge.iter().filter(|d| matches!(d.art, landstrich::typen::Dingart::Brunnen | landstrich::typen::Dingart::Denkmal | landstrich::typen::Dingart::Marktstand)).min_by(|a, b| (a.x * a.x + a.z * a.z).total_cmp(&(b.x * b.x + b.z * b.z)))?;
        for w in 0..24 {
            let (s, c) = (landstrich::math::sin(w as f32 * 0.7 + 0.4), landstrich::math::cos(w as f32 * 0.7 + 0.4));
            for r in [30.0f32, 22.0, 15.0, 10.0] {
                if (0..6).all(|i| l.dach(o.x + d.x + c * r * i as f32 / 5.0, o.z + d.z + s * r * i as f32 / 5.0) == 0.0) {
                    let (a, b) = (von(o, (d.x + c * r, d.z + s * r)), von(o, (d.x - c * 25.0, d.z - s * 25.0)));
                    return Some((hoch(a.0, a.1, 1.75), hoch(b.0, b.1, 6.0)));
                }
            }
        }
        None
    };
    nimm(st, f, "ort_markt", markt(gross), 65.0)?;
    let haus = |o: &'static landstrich::orte::Ort, n: usize, gut: &dyn Fn(&Haus) -> bool| o.bestand.haeuser.iter().filter(|h| gut(h)).nth(n);
    let gruender = entlang(gross, &|s| s.art == Gassenart::Strasse && s.punkte.first().is_some_and(|p| gross.haeuser_bei(gross.x + p.0, gross.z + p.1).iter().filter(|h| { let t = &gross.bestand.teile(&gross.bestand.haeuser[**h as usize])[0]; t.hoch > 3.25 && t.geschosse >= 3 }).count() > 4), 300.0);
    nimm(st, f, "ort_gruender", gruender, 65.0)?;
    let eigen = entlang(gross, &|s| s.punkte.first().is_some_and(|p| gross.haeuser_bei(gross.x + p.0, gross.z + p.1).iter().filter(|h| { let h = &gross.bestand.haeuser[**h as usize]; h.art == Hausart::Wohnhaus && gross.bestand.teile(h)[0].geschosse < 3 }).count() > 3), 700.0);
    nimm(st, f, "ort_siedlung", eigen, 65.0)?;
    for (name, art, weit, auge, n) in [("ort_platte", Hausart::Plattenbau, 46.0f32, 1.8f64, 3usize), ("ort_hochhaus", Hausart::Hochhaus, 60.0, 1.8, 0), ("ort_fabrik", Hausart::Fabrik, 60.0, 22.0, 4), ("ort_halle", Hausart::Halle, 34.0, 1.8, 3), ("ort_bahnhof", Hausart::Bahnhof, 40.0, 1.8, 0), ("ort_kirche", Hausart::Kirche, 45.0, 1.8, 0), ("ort_rathaus", Hausart::Rathaus, 26.0, 1.8, 0), ("ort_supermarkt", Hausart::Supermarkt, 40.0, 2.5, 0), ("ort_schule", Hausart::Schule, 40.0, 1.8, 1), ("ort_villa", Hausart::Villa, 18.0, 1.8, 2), ("ort_buero", Hausart::Buero, 32.0, 1.8, 2), ("ort_stadion", Hausart::Stadion, 90.0, 60.0, 0), ("ort_kraftwerk", Hausart::Kraftwerk, 150.0, 40.0, 0), ("ort_speicher", Hausart::Hafenspeicher, 60.0, 18.0, 0), ("ort_schloss", Hausart::Schloss, 90.0, 12.0, 0), ("ort_reihenhaus", Hausart::Reihenhaus, 16.0, 1.8, 2), ("ort_parkhaus", Hausart::Parkhaus, 40.0, 14.0, 0), ("ort_tankstelle", Hausart::Tankstelle, 22.0, 1.8, 0), ("ort_foerderturm", Hausart::Foerderturm, 70.0, 12.0, 0), ("ort_kran", Hausart::Kran, 60.0, 10.0, 0), ("ort_lokschuppen", Hausart::Lokschuppen, 40.0, 14.0, 0), ("ort_gewaechshaus", Hausart::Gewaechshaus, 20.0, 6.0, 0), ("ort_mauerturm", Hausart::Mauerturm, 25.0, 3.0, 0), ("ort_stadttor", Hausart::Stadttor, 25.0, 1.8, 0), ("ort_burg", Hausart::Burg, 90.0, 40.0, 0), ("ort_windmuehle", Hausart::Windmuehle, 30.0, 1.8, 0), ("ort_windrad", Hausart::Windrad, 160.0, 20.0, 0), ("ort_huette", Hausart::Berghuette, 22.0, 2.5, 0), ("ort_gasthof", Hausart::Gasthof, 18.0, 1.8, 1), ("ort_ruine", Hausart::Ruine, 40.0, 12.0, 0), ("ort_wassermuehle", Hausart::Wassermuehle, 26.0, 4.0, 0), ("ort_gasometer", Hausart::Gasometer, 80.0, 20.0, 0), ("ort_kuehlturm", Hausart::Kuehlturm, 150.0, 30.0, 0)] {
        if !will(f, name) {
            continue;
        }
        // (in the great city, else anywhere)
        let wo = core::iter::once(gross).chain(l.orte.iter()).filter_map(|o| haus(o, 0, &|h| h.art == art).map(|_| o)).find_map(|o| (0..40).filter_map(|k| haus(o, n + k, &|h| h.art == art).or_else(|| haus(o, k, &|h| h.art == art))).find_map(|h| davor(o, h, weit, auge)));
        nimm(st, f, name, wo, 60.0)?;
    }
    // ---- a house the war has burnt out
    if will(f, "ort_zerstoert") {
        let wo = l.orte.iter().find_map(|o| o.bestand.gebrannt.iter().map(|n| &o.bestand.haeuser[*n as usize]).filter(|h| o.bestand.teile(h)[0].geschosse > 1).find_map(|h| davor(o, h, 24.0, 1.8)));
        nimm(st, f, "ort_zerstoert", wo, 60.0)?;
    }
    // ---- a town: its market, a street; its barracks
    if let Some(o) = stadt(OrtArt::Stadt, 3) {
        let (x, z) = (o.x as f64, o.z as f64);
        nimm(st, f, "ort_stadt_200", Some((hoch(x + 420.0, z + 460.0, 200.0), hoch(x, z, 0.0))), 60.0)?;
        nimm(st, f, "ort_stadt_markt", markt(o), 65.0)?;
        nimm(st, f, "ort_stadt_gasse", entlang(o, &|s| s.art == Gassenart::Gasse, 40.0), 65.0)?;
    }
    if let Some((o, k)) = l.orte.iter().find_map(|o| o.bestand.kaserne.as_ref().map(|k| (o, k))) {
        let (t, m) = (von(o, (k.tor.0 - 11.0 * k.hinein.0 + 3.0 * k.hinein.1, k.tor.1 - 11.0 * k.hinein.1 - 3.0 * k.hinein.0)), von(o, (k.tor.0 + 40.0 * k.hinein.0, k.tor.1 + 40.0 * k.hinein.1)));
        nimm(st, f, "ort_kaserne", Some((hoch(t.0, t.1, 1.8), hoch(m.0, m.1, 3.0))), 60.0)?;
        let t = von(o, (k.mitte.0 - 170.0 * k.hinein.0 + 60.0 * k.hinein.1, k.mitte.1 - 170.0 * k.hinein.1 - 60.0 * k.hinein.0));
        nimm(st, f, "ort_kaserne_luft", Some((hoch(t.0, t.1, 90.0), hoch(m.0, m.1, 0.0))), 60.0)?;
    }
    // ---- villages: a green, one of half-timber, a farm
    let dorf = |t: Ortstyp| l.orte.iter().filter(|o| o.art == OrtArt::Dorf && o.bestand.typ == Some(t)).nth(1);
    for (name, t) in [("ort_anger", Ortstyp::Angerdorf), ("ort_haufendorf", Ortstyp::Haufendorf), ("ort_strassendorf", Ortstyp::Strassendorf), ("ort_rundling", Ortstyp::Rundling), ("ort_bergdorf", Ortstyp::Bergdorf), ("ort_fischerdorf", Ortstyp::Fischerdorf), ("ort_winzerdorf", Ortstyp::Winzerdorf)] {
        let Some(o) = dorf(t) else { continue };
        nimm(st, f, name, entlang(o, &|s| s.art != Gassenart::Fussweg && s.art != Gassenart::Zufahrt, 20.0), 65.0)?;
        nimm(st, f, &format!("{name}_luft"), Some((hoch(o.x as f64 - 190.0, o.z as f64 + 210.0, 95.0), hoch(o.x as f64, o.z as f64, 0.0))), 60.0)?;
    }
    if let Some(o) = l.orte.iter().filter(|o| o.art == OrtArt::Dorf).nth(12) {
        nimm(st, f, "ort_hof", (0..20).filter_map(|n| haus(o, n, &|h| h.art == Hausart::Bauernhaus)).find_map(|h| davor(o, h, 20.0, 1.8)), 65.0)?;
    }
    // ---- grounds: a sports ground, a graveyard, allotments, a pool
    for (name, art, y) in [("ort_sport", Grund::Sportplatz, 26.0f64), ("ort_friedhof", Grund::Friedhof, 14.0), ("ort_becken", Grund::Becken, 22.0), ("ort_tennis", Grund::Tennisplatz, 16.0), ("ort_garten", Grund::Nutzgarten, 12.0), ("ort_parkplatz", Grund::Parkplatz, 16.0)] {
        let p = gross.bestand.flaechen.iter().filter(|f| f.art == art && landstrich::geo::flaeche(&f.ecken).abs() > 250.0).nth(1).or_else(|| gross.bestand.flaechen.iter().find(|f| f.art == art));
        nimm(st, f, name, p.map(|p| { let m = von(gross, landstrich::geo::mitte(&p.ecken)); let r = 0.7 * landstrich::math::sqrt(landstrich::geo::flaeche(&p.ecken).abs()) as f64; (hoch(m.0 - r, m.1 + r, y), hoch(m.0, m.1, 0.0)) }), 60.0)?;
    }
    let _ = (merkmal::TUER, Dachform::Flach);
    umgefahren(st, f, g, gross)
}

/// `ort_vorher`, `ort_umgefahren`: a garden wall, cars and trees of a town before and after a tank and a shell came through, `ort_neu`: after a new
/// game (bild_land/haeuser/zellen.rs `gefallen`)
fn umgefahren(st: &mut Studio, f: &mut Foto, g: &game2_core::munster::Gelaende, ort: &landstrich::orte::Ort) -> Result<(), String> {
    use landstrich::typen::{Dingart, Zaunart};
    if !["ort_vorher", "ort_umgefahren", "ort_neu"].iter().any(|n| f.will(n)) {
        return Ok(());
    }
    // (a wall with a car and a tree near it)
    let nah = |a: (f32, f32), b: (f32, f32), r: f32| (a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1) < r * r;
    let Some((m, u)) = ort.bestand.zaeune.iter().filter(|z| matches!(z.art, Zaunart::Mauer | Zaunart::Bruchsteinmauer) && z.hoch > 0.8 && z.hoch < 2.5).flat_map(|z| z.punkte.windows(2)).find_map(|w| {
        let (dx, dz) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
        let lang = landstrich::math::sqrt(dx * dx + dz * dz);
        let m = (0.5 * (w[0].0 + w[1].0), 0.5 * (w[0].1 + w[1].1));
        let gut = lang > 9.0 && lang < 40.0 && ort.bestand.dinge.iter().any(|d| d.art == Dingart::Auto && nah((d.x, d.z), m, 16.0)) && ort.bestand.baeume.iter().any(|b| b.hoch > 5.0 && nah((b.x, b.z), m, 16.0));
        gut.then_some((m, (dx / lang, dz / lang)))
    }) else {
        out("  ort_umgefahren: gibt es in diesem Land nicht\n");
        return Ok(());
    };
    let (x, z) = ((ort.x + m.0) as f64, (ort.z + m.1) as f64);
    let auge = |q: f64| { let p = (x + 19.0 * u.1 as f64 * q + 9.0 * u.0 as f64, z - 19.0 * u.0 as f64 * q + 9.0 * u.1 as f64); Vec3::new(p.0, g.hoehe(p.0, p.1) + 11.0, p.1) };
    let ziel = Vec3::new(x, g.hoehe(x, z), z);
    out(&format!("  ort_umgefahren bei {x:.0}, {z:.0}\n"));
    f.von(st, "ort_vorher", auge(1.0), ziel, 60.0)?;
    {
        let game2_core::spiel::Spiel { karte, sim, .. } = &mut st.s;
        let b = karte.as_mut().and_then(|k| k.land_boden.as_mut()).ok_or("kein Boden")?;
        b.tick(sim, &[game2_core::land_boden::Bedarf { ort: ziel, weg: Vec3::ZERO, weit: 40.0, eng: 40.0 }]);
        let mut n = b.unter(sim, ziel, [u.1 as f64, -u.0 as f64], [1.8, 3.6], [5.0 * u.1 as f64, -5.0 * u.0 as f64], 60_000.0).zahl();
        for d in ort.bestand.dinge.iter().filter(|d| nah((d.x, d.z), m, 16.0)) {
            let p = ((ort.x + d.x) as f64, (ort.z + d.z) as f64);
            n += b.unter(sim, Vec3::new(p.0, g.hoehe(p.0, p.1), p.1), [u.1 as f64, -u.0 as f64], [1.8, 3.6], [5.0, 0.0], 60_000.0).zahl();
        }
        n += b.umwerfen(sim, x, z, 16.0);
        out(&format!("  ort_umgefahren: {n} Dinge\n"));
        // (the trees need a while)
        for _ in 0..5 * game2_core::spiel::TAKTE {
            b.tick(sim, &[game2_core::land_boden::Bedarf { ort: ziel, weg: Vec3::ZERO, weit: 40.0, eng: 40.0 }]);
        }
    }
    f.von(st, "ort_umgefahren", auge(1.0), ziel, 60.0)?;
    f.von(st, "ort_umgefahren_2", auge(-1.0), ziel, 60.0)?;
    let k = st.s.karte.as_mut().ok_or("keine Karte")?;
    let (land, korb) = (g.land.ok_or("kein Land")?, g.land_korb.clone().ok_or("kein Verzeichnis")?);
    k.land_boden = Some(game2_core::land_boden::LandBoden::neu(land, korb));
    f.von(st, "ort_neu", auge(1.0), ziel, 60.0)
}

/// game2 --test landstrich: a region is what it was (every machine makes the same land), its places can be reached, nothing stands in the water,
/// both airfields lie even and alike, the air ends at its edge
/// a stand's single trees go one by one with the distance and the pieces of its wood come: were the ones gone before the others are there, it would be a dark
/// hole among the stands about it.  (`alle` is never 0: every land has woods)
fn abloesung(c: &mut crate::Ctx, l: &landstrich::Landstrich) {
    use crate::bild_land::wald::dach;
    let (mut alle, mut loch) = (0u32, 0u32);
    let mut hell: Vec<(f32, u32)> = Vec::new();
    let mut arg: Option<(f32, String)> = None;
    for i in 0..400_000u32 {
        let (x, z) = (400.0 + 87_000.0 * (i % 800) as f32 / 800.0, -29_000.0 + 58_000.0 * (i / 800) as f32 / 500.0);
        let d = l.fluren.decke(x, z);
        if !d.wald() {
            continue;
        }
        let b = landstrich::baeume::bestand(l, x, z, d);
        let (ab, da) = dach::abloesung(&b);
        alle += 1;
        let f = crate::bild_land::karte::farben::bestandsfarbe(&b).0;
        hell.push((0.2126 * f[0] + 0.7152 * f[1] + 0.0722 * f[2], (b.arten[0].0 as u32) << 8 | b.alter as u32));
        if da < 0.60 {
            loch += 1;
            if arg.as_ref().is_none_or(|a| da < a.0) {
                arg = Some((da, format!("{x:.0}, {z:.0}: {:?} {:?} {:.1} m hoch, die Stücke kommen bei {ab:.0} m, da stehen noch {:.0} % der Bäume", b.arten[0].0, b.alter, b.hoch, 100.0 * da)));
            }
        }
    }
    c.note(&format!("{alle} Stellen im Wald: an {:.2} % sind die Bäume fort, ehe die Waldstücke da sind", 100.0 * loch as f32 / alle.max(1) as f32));
    // ---- nor is a stand much darker than the woods are on the mean: from the air it would look like a hole
    hell.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let mitte = hell.get(hell.len() / 2).map_or(0.0, |h| h.0);
    let dunkel = hell.partition_point(|h| h.0 < 0.55 * mitte);
    let mut arten: Vec<(u32, usize)> = Vec::new();
    for h in &hell[..dunkel] {
        match arten.iter_mut().find(|a| a.0 == h.1) { Some(a) => a.1 += 1, None => arten.push((h.1, 1)) }
    }
    arten.sort_unstable_by_key(|a| core::cmp::Reverse(a.1));
    c.note(&format!("die Bestände von oben: {:.3} hell (die dunkelsten 5 % {:.3}, die hellsten {:.3}); {:.2} % sind viel dunkler als die übrigen", mitte, hell[hell.len() / 20].0, hell[hell.len() * 19 / 20].0, 100.0 * dunkel as f32 / alle.max(1) as f32));
    c.check(dunkel as u32 * 50 < alle, || format!("{dunkel} von {alle} Stellen im Wald sind von oben dunkle Flecken (Art << 8 | Alter, wie oft: {:x?})", &arten[..arten.len().min(6)]));
    c.check(loch * 200 < alle, || format!("an {loch} von {alle} Stellen im Wald ist aus der Ferne ein Loch; {}", arg.map_or(String::new(), |a| a.1)));
}

pub fn run(c: &mut crate::Ctx) {
    use game2_core::flugplatz::{anflug, platz, Luftraum};
    // (--boden-samen N: the parts of the solid ground in another land)
    let samen = crate::arg("--boden-samen").and_then(|s| s.parse().ok()).unwrap_or(crate::app::SAMEN);
    let land = crate::app::landstrich(samen);
    let l = land.0;
    let teil = c.stuecke.clone().or_else(crate::nur_teil);
    // (its solid ground: t_land_boden.rs)
    let g = crate::app::munster_gelaende_in(Some(land));
    crate::t_land_boden::run(c, &g, teil.as_deref());
    // (bridges and what goes under them, rails and what crosses them: t_querung.rs)
    if crate::t_land_boden::dabei(teil.as_deref(), "querung") && let Err(e) = crate::t_querung::run(c, &g, land) {
        c.check(false, || format!("querung: {e}"));
    }
    // (its ponds, the verges of its roads: t_land_rand.rs)
    if crate::t_land_boden::dabei(teil.as_deref(), "rand_wasser") && let Err(e) = crate::t_land_rand::run(c, &g, land) {
        c.check(false, || format!("rand_wasser: {e}"));
    }
    // (the picture of its places against that ground: t_land_haus.rs)
    if crate::t_land_boden::dabei(teil.as_deref(), "deckung") && let Err(e) = crate::t_land_haus::run(c, &g) {
        c.check(false, || format!("deckung: {e}"));
    }
    // (kept on the disk and back: land_lager.rs)
    if crate::t_land_boden::dabei(teil.as_deref(), "lager_datei") {
        crate::land_lager::probe(c, l);
    }
    // ---- the net of ways: what its graph promises, what stands in it
    if crate::t_land_boden::dabei(teil.as_deref(), "regeln") {
        crate::app::mit_werk(&|_, _| {}, |werk| {
            for b in [landstrich::wege::pruefen::pruefen(l, werk), landstrich::wege::pruefen::im_weg(l, werk)] {
                for z in b.zeilen() {
                    c.note(&z);
                }
                for m in &b.was {
                    c.check(m.orte.len() as u32 <= m.hoechstens, || format!("{}: {}, höchstens {}", m.name, m.orte.len(), m.hoechstens));
                }
            }
        });
    }
    // ---- the buildings: what stands before their walls, their clocks, gates, building sites
    if crate::t_land_boden::dabei(teil.as_deref(), "bauten") || crate::t_land_boden::dabei(teil.as_deref(), "regeln") {
        crate::t_land_haus::alle(c, l);
        let b = landstrich::pruefen_bauten::bauten(l);
        for z in &b.zahlen {
            c.note(z);
        }
        for f in &b.fehler {
            c.check(false, || f.clone());
        }
    }
    if crate::t_land_boden::dabei(teil.as_deref(), "regeln") {
        // ---- the rivers: calm bends, narrow loops on about a tenth of their way
        let v: Vec<_> = landstrich::pruefen::laeufe(&l.wasser).into_iter().filter(|q| q.halb > 6.0).collect();
        let km: f32 = v.iter().map(|q| q.lang).sum();
        let mittel = |f: &dyn Fn(&landstrich::pruefen::Lauf) -> f32| v.iter().map(|q| f(q) * q.lang).sum::<f32>() / km.max(1.0);
        let (windung, eng) = (mittel(&|q| q.windung), mittel(&|q| q.eng));
        c.note(&format!("{} Flüsse, {:.0} km: Lauf durch Luftlinie {windung:.2}, {:.0} % in engen Schlingen", v.len(), km / 1000.0, 100.0 * eng));
        c.check((1.01..1.25).contains(&windung) && eng < 0.15, || format!("die Flüsse winden sich {windung:.2}, eng auf {:.0} %", 100.0 * eng));
        // ---- the motorways' banks, the boards with names
        let d = landstrich::wege::pruefen::boeschungen(l).0;
        c.note(&format!("Autobahndamm: {} Querschnitte, {:.1} m über dem Land, {:.0} % zwischen 1,2 und 3,5 m", d.schnitte, d.hoch, 100.0 * d.soll));
        c.check(d.schnitte > 100 && d.soll > 0.7, || format!("der Autobahndamm liegt falsch: {d:?}"));
        let t = crate::app::mit_werk(&|_, _| {}, |werk| landstrich::wege::schilder::tafeln(l, werk));
        let falsch = landstrich::wege::schilder::falsche(l, &t);
        c.note(&format!("{} Tafeln mit Namen", t.len()));
        c.check(t.len() > 1000 && falsch.is_empty(), || format!("{} Tafeln, {} davon falsch, z. B. {:?}", t.len(), falsch.len(), falsch.first()));
    }
    // ---- the fields and the woods between: blocks one ploughs, few small clearings (landstrich pruefen_flur; other lands: --boden-samen N)
    if crate::t_land_boden::dabei(teil.as_deref(), "flur") {
        let b = crate::app::mit_werk(&|_, _| {}, |werk| landstrich::pruefen_flur::pruefen(l, werk));
        for z in &b.zahlen {
            c.note(z);
        }
        c.check(b.fehler.is_empty(), || format!("die Flur: {}", b.fehler.join("; ")));
        abloesung(c, l);
    }
    // ---- yards, car parks, works, baths: no paved plain without a use, every bay reached, every plant whole (landstrich siedlung/plaetze_pruefen.rs;
    // measured over eight lands: 10 to 15 ha bare of some 2,300 before they were laid out as they are run)
    if crate::t_land_boden::dabei(teil.as_deref(), "plaetze") {
        let f = landstrich::siedlung::plaetze_pruefen::alles(l);
        c.note(&format!("{} kahle Stellen ab 10 m, {:.1} ha, die größte {:.0} m²; {} Parkplätze, {} Reihen ohne Zufahrt; {:?} Klärwerke, Umspannwerke, Freibäder; {} Geräte", f.kahl.0, f.kahl.1 / 1.0e4, f.groesste, f.buchten, f.zu, f.anlagen, f.geraete));
        c.check(f.kahl.0 < 220 && f.kahl.1 < 2.2e5 && f.groesste < 9000.0, || format!("{} kahle Stellen, {:.1} ha, die größte {:.0} m²", f.kahl.0, f.kahl.1 / 1.0e4, f.groesste));
        c.check(f.buchten > 20_000 && f.zu < 20, || format!("{} Parkplätze, {} Reihen ohne Zufahrt", f.buchten, f.zu));
        c.check(f.anlagen.iter().all(|n| *n > 2) && f.fehler.len() < f.zu + 12, || format!("Anlagen {:?}; {} Fehler: {}", f.anlagen, f.fehler.len(), f.fehler.join("; ")));
        let w = crate::bild_land::haeuser::becken_pruefen();
        c.check(w.is_empty(), || format!("Wasser über dem Rand: {}", w.join("; ")));
    }
    // ---- places as one sees them walking through: what is on wheels gets where it stands, no block without houses or a purpose, no hedge in a wall
    // (landstrich siedlung/orte_pruefen.rs)
    if crate::t_land_boden::dabei(teil.as_deref(), "orte") {
        ortsregeln(c, l);
    }
    // (buildings as sheets of tiles: t_aufbau.rs)
    if crate::t_land_boden::dabei(teil.as_deref(), "aufbau") {
        crate::t_aufbau::run(c, l);
        crate::t_aufbau::bild(c, l);
        crate::t_aufbau::raeume(c, l);
    }
    // (into them: t_betreten.rs)
    crate::t_betreten::run(c, &g, teil.as_deref());
    // (what shells, bombs, tanks do to them: t_zerstoerung.rs)
    crate::t_zerstoerung::run(c, &g, teil.as_deref());
    // (guns that drive forward and fire at a town: t_feuerauftrag.rs)
    crate::t_feuerauftrag::run(c, &g, teil.as_deref());
    if teil.as_deref() == Some("netze") {
        crate::t_aufbau::netze(c, l);
        return;
    }
    // (how such a building looks: t_truemmer.rs)
    if crate::t_land_boden::dabei(teil.as_deref(), "truemmerbild") && let Some(land) = g.land {
        crate::t_truemmer::run(c, land);
    }
    // (its rooms' ceilings, what grows about its walls: t_innen.rs)
    if crate::t_land_boden::dabei(teil.as_deref(), "innenbild") && let Some(land) = g.land {
        crate::t_innen::run(c, land);
    }
    // (rubble and craters on the ground: t_schutt.rs)
    if crate::t_land_boden::dabei(teil.as_deref(), "splitter") && let Some(land) = g.land && let Err(e) = crate::t_splitter::run(c, &g, land) {
        c.check(false, || format!("splitter: {e}"));
    }
    if crate::t_land_boden::dabei(teil.as_deref(), "reste") && let Some(land) = g.land && let Err(e) = crate::t_reste::run(c, &g, land) {
        c.check(false, || format!("reste: {e}"));
    }
    if crate::t_land_boden::dabei(teil.as_deref(), "schweben") && let Some(land) = g.land && let Err(e) = crate::t_schweben::run(c, land) {
        c.check(false, || format!("schweben: {e}"));
    }
    if teil.as_deref().is_some_and(|t| !t.starts_with('-') && crate::t_land_boden::dabei(Some(t), "hausfahrt")) && let Some(land) = g.land && let Err(e) = crate::t_hausfahrt::run(c, &g, land) {
        c.check(false, || format!("hausfahrt: {e}"));
    }
    if crate::t_land_boden::dabei(teil.as_deref(), "schutt") && let Err(e) = crate::t_schutt::run(c, &g) {
        c.check(false, || format!("schutt: {e}"));
    }
    // (walls against pictures, everything against the roads: t_land_waende.rs)
    if crate::t_land_boden::dabei(teil.as_deref(), "waende") && let Err(e) = crate::t_land_waende::run(c, &g) {
        c.check(false, || format!("waende: {e}"));
    }
    if !crate::t_land_boden::dabei(teil.as_deref(), "land") || samen != crate::app::SAMEN {
        return;
    }
    let zahl = |a: OrtArt| l.orte.iter().filter(|o| o.art == a).count();
    c.check([5, 7].contains(&zahl(OrtArt::Grossstadt)) && zahl(OrtArt::Stadt) >= 16 && zahl(OrtArt::Dorf) > 400 && zahl(OrtArt::Stuetzpunkt) == 4, || format!("{} Großstädte, {} Städte, {} Dörfer", zahl(OrtArt::Grossstadt), zahl(OrtArt::Stadt), zahl(OrtArt::Dorf)));
    crate::t_baeume::standorte(c, l);
    // ---- the field of play: both sides alike (pruefen::spiel; how much so is measured over many lands, here only that nothing is wrong)
    let (_, spiel) = landstrich::pruefen::spiel(l);
    c.check(spiel.fehler.is_empty(), || format!("die Karte taugt nicht fürs Spiel: {}", spiel.fehler.join("; ")));
    for z in &spiel.zahlen {
        c.note(z);
    }
    let ohne = l.orte.iter().filter(|o| !matches!(o.art, OrtArt::Platz | OrtArt::Einzel) && o.einfahrten.is_empty()).count();
    c.check(ohne <= 4, || format!("{ohne} Orte ohne Straße"));
    let (mut summe, mut nass, mut haeuser) = (0xcbf2_9ce4_8422_2325u64, 0, 0);
    let mut dazu = |v: u32| summe = (summe ^ v as u64).wrapping_mul(0x0100_0000_01b3);
    for v in l.feld.v.iter().step_by(37) {
        dazu(v.to_bits());
    }
    for o in &l.orte {
        for h in &o.bestand.haeuser {
            dazu(h.x.to_bits() ^ h.z.to_bits().rotate_left(11) ^ h.wurf);
            haeuser += 1;
            nass += u32::from(l.wasser.nass(o.x + h.x, o.z + h.z, 0.0));
        }
    }
    for t in &l.netz.stuecke {
        dazu(t.y[0].to_bits() ^ t.a.0.to_bits());
    }
    for a in &l.fluren.felder {
        dazu(a.erster ^ (a.frucht as u32) << 24);
    }
    c.check(nass * 500 < haeuser, || format!("{nass} von {haeuser} Häusern stehen im Wasser"));
    // ---- the roads: no steeper than they may be, no step in them
    let steil = l.netz.stuecke.iter().filter(|t| { let d = landstrich::math::sqrt((t.a.0 - t.b.0) * (t.a.0 - t.b.0) + (t.a.1 - t.b.1) * (t.a.1 - t.b.1)); d > 3.0 && (t.y[1] - t.y[0]).abs() / d > 0.24 }).count();
    c.check(steil * 200 < l.netz.stuecke.len(), || format!("{steil} von {} Straßenstücken sind zu steil", l.netz.stuecke.len()));
    // ---- the airfields: the same ground twice, even land round them
    let allein = crate::app::munster_gelaende_in(None);
    let mut anders = 0.0f64;
    let mut rand = 0.0f64;
    for k in 0..4000 {
        let w = |n: u64| game2_core::munster::wurf(k, 3, 900 + n) - 0.5;
        let (x, z) = (2500.0 * w(1), 2500.0 * w(2));
        // (the road out into the region is there only with it)
        let an_der_ausfahrt = game2_core::munster::AUSFAHRT.windows(2).any(|w| landstrich::point_segment_dist_sq(x as f32, z as f32, w[0][0] as f32, w[0][1] as f32, w[1][0] as f32, w[1][1] as f32) < 400.0);
        if !an_der_ausfahrt {
            anders = anders.max((g.hoehe(x, z) - allein.hoehe(x, z)).abs());
        }
        anders = anders.max((g.hoehe(x + OST, z) - g.hoehe(x, z)).abs());
        let (x, z) = (7000.0 * w(3), 7000.0 * w(4));
        rand = rand.max((g.hoehe(x + OST, z) - PLATZ_Y).abs().min(40.0));
    }
    c.check(anders < 1e-6, || format!("der Boden der Plätze weicht um {anders:.4} m ab"));
    c.check(rand < 24.0, || format!("um den Platz im Osten geht es {rand:.1} m auf oder ab"));
    // ---- the air: free over the land, back before its edge; the runway that lies ahead
    let raum = Luftraum::ueber(Some(land));
    c.check(raum.rand(Vec3::new(44_000.0, 900.0, 3000.0)).0 == 0.0 && raum.rand(Vec3::new(95_000.0, 900.0, 0.0)).0 > 0.5, || String::from("der Luftraum endet nicht am Rand des Landes"));
    // (4 km behind the barracks' fence nothing turns one back yet)
    c.check([-5250.0, OST + 5250.0].iter().all(|x| raum.rand(Vec3::new(*x, 900.0, 0.0)).0 == 0.0), || String::from("hinter den Kasernen ist kein Platz zum Wenden"));
    let (_, heim) = raum.rand(Vec3::new(20_000.0, 900.0, -29_800.0));
    c.check(heim.z > 0.0, || format!("am Nordrand geht es nach {heim:?} zurück"));
    let o = anflug(Vec3::new(60_000.0, 900.0, 4000.0), Vec3::new(1.0, 0.0, 0.0));
    let w = anflug(Vec3::new(30_000.0, 900.0, 4000.0), Vec3::new(-1.0, 0.0, 0.0));
    c.check(platz(o.schwelle.x) > 0.0 && platz(w.schwelle.x) == 0.0, || format!("die Landehilfe zeigt nach {:.0} und {:.0}", o.schwelle.x, w.schwelle.x));
    // (over a lesser base its own runway, one threshold or the other)
    for b in l.landebahnen() {
        let e = b.enden.map(|q| Vec3::new(q.0 as f64, b.y as f64, q.1 as f64));
        let hin = (e[1] - e[0]).normalize_or_zero();
        let a = game2_core::flugplatz::anflug_im(Some(land), e[0] - hin * 5000.0 + Vec3::new(0.0, 300.0, 0.0), hin);
        c.check((a.schwelle - e[0]).length() < 1.0 && a.hin.dot(hin) > 0.999, || format!("die Landehilfe von {} zeigt nach {:.0}, {:.0}", l.orte[b.ort].name, a.schwelle.x, a.schwelle.z));
    }
    c.note(&format!("Startwert {}: {haeuser} Häuser, {} Straßenstücke, Summe {summe:016x}", l.seed, l.netz.stuecke.len()));
    // (its places' names are put together from syllables: none of them is a real one's)
    let echt: Vec<&str> = l.orte.iter().map(|o| o.name.as_str()).filter(|n| landstrich::orte::echt(n)).collect();
    c.check(echt.is_empty(), || format!("Orte heißen wie echte: {}", echt.join(", ")));
    c.check(summe == SUMME, || format!("das Land ist ein anderes: Summe {summe:016x}, erwartet {SUMME:016x} (gewollt geändert: SUMME in t_landstrich.rs nachziehen)"));
}

/// what of places is not as it should be: how many, one of them
fn ortsregeln(c: &mut crate::Ctx, l: &landstrich::Landstrich) {
    use landstrich::siedlung::orte_pruefen::Rundgang;
    let v = crate::app::mit_werk(&|_, _| {}, |werk| landstrich::siedlung::orte_pruefen::alles(l, werk));
    let summe = |f: &dyn Fn(&Rundgang) -> usize| v.iter().map(|x| f(&x.1)).sum::<usize>();
    let wo = |f: &dyn Fn(&Rundgang) -> Option<(f32, f32)>| v.iter().find_map(|x| f(&x.1).map(|p| { let o = &l.orte[x.0]; format!("{} ({:.0}, {:.0})", o.name, o.x + p.0, o.z + p.1) })).unwrap_or_default();
    let mut regel = |was: &str, zahl: usize, von: usize, je_tausend: usize, ort: String| {
        c.note(&format!("{was}: {zahl} von {von}"));
        c.check(zahl * 1000 <= von * je_tausend, || format!("{was}: {zahl} von {von}, höchstens {je_tausend} je tausend, z. B. {ort}"));
    };
    regel("Reihen von Stellplätzen ohne Zufahrt", summe(&|r| r.ohne.reihen_ohne.len()), summe(&|r| r.ohne.reihen), 1, wo(&|r| r.ohne.reihen_ohne.first().copied()));
    regel("Tore, vor die kein Wagen kommt", summe(&|r| r.ohne.tore_ohne.len()), summe(&|r| r.ohne.tore), 2, wo(&|r| r.ohne.tore_ohne.first().map(|t| t.0)));
    regel("Höfe und Plätze in Dörfern ohne Weg", summe(&|r| r.ohne.hoefe_ohne.len()), summe(&|r| r.ohne.hoefe), 2, wo(&|r| r.ohne.hoefe_ohne.first().copied()));
    regel("Zufahrten, die vor dem Gehweg enden", summe(&|r| r.zu_kurz.len()), summe(&|r| r.fahrten), 5, wo(&|r| r.zu_kurz.first().copied()));
    regel("Rasenstreifen zwischen zwei Parkplätzen", summe(&|r| r.inseln.len()), summe(&|r| r.ohne.reihen), 2, wo(&|r| r.inseln.first().copied()));
    regel("Blöcke ohne Häuser und ohne Zweck", summe(&|r| r.leer.len()), summe(&|r| r.bloecke), 2, wo(&|r| r.leer.first().map(|x| x.m)));
    let haeuser = l.orte.iter().map(|o| o.bestand.haeuser.len()).sum::<usize>();
    regel("Zäune und Hecken in Häusern", summe(&|r| r.zaun.len()), haeuser, 0, wo(&|r| r.zaun.first().copied()));
    regel("Bäume mit der Krone in der Wand", summe(&|r| r.baum.len()), haeuser, 0, wo(&|r| r.baum.first().copied()));
    regel("Spielfelder ohne zwei Tore", summe(&|r| r.torlos.len()), summe(&|r| r.felder), 5, wo(&|r| r.torlos.first().copied()));
    regel("Dinge und Bäume auf einem Spielfeld", summe(&|r| r.im_spiel.len()), summe(&|r| r.felder), 0, wo(&|r| r.im_spiel.first().copied()));
    regel("Fußwege, die im Fluss enden", summe(&|r| r.im_fluss.len()), summe(&|r| r.wege), 0, wo(&|r| r.im_fluss.first().copied()));
    regel("Sperriges auf Stellplätzen", summe(&|r| r.sperrig.len()), summe(&|r| r.ohne.reihen), 0, wo(&|r| r.sperrig.first().copied()));
    regel("Dinge und Bäume vor einem Tor", summe(&|r| r.vor_tor.len()), summe(&|r| r.ohne.tore), 0, wo(&|r| r.vor_tor.first().copied()));
    regel("Haustüren in einem Tor", summe(&|r| r.tuer_im_tor.len()), summe(&|r| r.mit_tor), 0, wo(&|r| r.tuer_im_tor.first().copied()));
    regel("lose Mauerstücke", summe(&|r| r.lose.len()), haeuser, 1, wo(&|r| r.lose.first().copied()));
    let (graeber, ha) = (summe(&|r| r.graeber), v.iter().map(|x| x.1.friedhof).sum::<f32>() / 1.0e4);
    c.note(&format!("{ha:.0} ha Friedhöfe, {:.0} Gräber je Hektar", graeber as f32 / ha));
    c.check(graeber as f32 > 300.0 * ha, || format!("nur {:.0} Gräber je Hektar Friedhof", graeber as f32 / ha));
}

/// what the region of app.rs SAMEN adds up to
const SUMME: u64 = 0xd800_8a64_efc6_c32b;

/// the region as a map, without the game: the whole of it, or a piece (`--ort` its middle and width in m)
pub fn karte(dir: &str) -> i32 {
    let seed = crate::arg("--landstrich").and_then(|s| s.parse().ok()).unwrap_or(crate::app::SAMEN);
    let l = crate::app::landstrich(seed).0;
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for v in &l.feld.v {
        (lo, hi) = (lo.min(*v), hi.max(*v));
    }
    out(&format!("  Höhen {lo:.0} bis {hi:.0} m, {} Bäche, {} Seen, {} Flurstücke\n", l.wasser.baeche.len(), l.wasser.seen.len(), l.fluren.felder.len()));
    for art in [OrtArt::Grossstadt, OrtArt::Stadt, OrtArt::Dorf, OrtArt::Weiler] {
        let v: Vec<_> = l.orte.iter().filter(|o| o.art == art).collect();
        out(&format!("  {art:?}: {} mit {} Häusern, {} ohne Straße\n", v.len(), v.iter().map(|o| o.bestand.haeuser.len()).sum::<usize>(), v.iter().filter(|o| o.einfahrten.is_empty()).count()));
    }
    for k in [Klasse::Autobahn, Klasse::Haupt, Klasse::Neben, Klasse::Weg] {
        let m: f32 = l.netz.stuecke.iter().filter(|t| t.klasse == k).map(|t| landstrich::math::sqrt((t.a.0 - t.b.0) * (t.a.0 - t.b.0) + (t.a.1 - t.b.1) * (t.a.1 - t.b.1))).sum();
        out(&format!("  {k:?}: {:.0} km\n", m / 1000.0));
    }
    let ort: Option<Vec<f32>> = crate::arg("--ort").map(|o| o.split(',').filter_map(|z| z.parse().ok()).collect());
    let (k, name) = match ort.as_deref() {
        Some(&[x, z, b]) => ([x - 0.5 * b, z - 0.3 * b, x + 0.5 * b, z + 0.3 * b], format!("karte-{seed}-{x:.0}-{z:.0}")),
        _ => (crate::landkarte::GANZ, format!("karte-{seed}")),
    };
    let b = landstrich::karte::malen(l, k, crate::arg("--breite").and_then(|b| b.parse().ok()).unwrap_or(2000));
    i32::from(!speichern(dir.trim_end_matches(['/', '\\']), &name, &b.px, b.b as u32, b.h as u32))
}

const NICHTS: Eingabe = crate::t_jet::NICHTS;

/// from the west to the east: true to the game, the pilot is this function
fn flug(dir: &str) -> Result<u32, String> {
    if crate::arg("--flug").as_deref() == Some("kamera") {
        return kameraflug(dir);
    }
    let (w, h) = aufloesung();
    let mut st = Studio::munster(w, h)?;
    st.sz.bild.wetter = crate::luft::wetter_arg();
    let land = st.s.karte.as_ref().and_then(|k| k.gelaende.land).ok_or("--landstrich fehlt")?;
    let art = crate::arg("--flug").filter(|a| !a.starts_with("--")).unwrap_or_else(|| String::from("a400m"));
    let i = st.s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art.datei() == art && p.jet().is_some())).ok_or_else(|| format!("kein Flugzeug {art} auf dem Platz"))?;
    st.s.benutzen(&format!("panzer:{i}"));
    setzen(&mut st.s, i, Vec3::new(BAHN_X, PLATZ_Y + 0.05, BAHN_Z[1] - 60.0), [0.0; 3], 0.0);
    let mut fehler = 0;
    let ort = |st: &Studio| crate::t_jet_bilder::iso(&st.s, i).pos;
    let tempo = |st: &Studio| st.s.panzer().and_then(|p| p.jet()).map_or(0.0, |j| j.tempo);
    let schau = |st: &mut Studio, name: &str, fehler: &mut u32| -> Result<(), String> {
        for k in 0..40 {
            st.tick(&Eingabe { platz: (k == 0).then_some(2), ..NICHTS }, zeit())?;
        }
        // (the script flew here without pictures: the land has to come in first)
        for _ in 0..2000 {
            if st.sz.land_wartet() == 0 {
                break;
            }
            st.zeichnen()?;
        }
        let img = st.bild_lesen(1)?;
        *fehler += u32::from(!speichern(dir, name, &img, w, h));
        Ok(())
    };
    let zeigen = |st: &mut Studio, kurs: f64, hoch: f64| crate::t_jet::zeigen(&mut st.s, kurs, hoch);
    // ---- off the runway, up, round to the east
    let mut t = 0u32;
    while ort(&st).y < 420.0 && t < 60 * 120 {
        let steigt = if tempo(&st) > 68.0 { 9.0 } else { 0.0 };
        zeigen(&mut st, 0.0, steigt);
        st.s.tick(&Eingabe { vor: 1.0, ..NICHTS });
        t += 1;
    }
    out(&format!("  {art}: nach {:.0} s auf {:.0} m, {:.0} m/s\n", t as f64 / 60.0, ort(&st).y, tempo(&st)));
    schau(&mut st, "flug_01_start", &mut fehler)?;
    // ---- across: to a place 15 km south of the other runway
    let reise = crate::arg("--hoehe").and_then(|h| h.parse().ok()).unwrap_or(900.0f64);
    let vor = Vec3::new(OST + BAHN_X, reise, 15_000.0);
    let mut bilder = 2;
    let mut messungen = 0;
    let t0 = plat::time_us();
    loop {
        let o = ort(&st);
        let d = Vec3::new(vor.x - o.x, 0.0, vor.z - o.z);
        if d.length() < 2500.0 || t > 60 * 1200 || st.s.panzer().is_none_or(|p| p.zerstoert()) {
            break;
        }
        let ueber = o.y - st.s.karte.as_ref().map_or(0.0, |k| k.gelaende.hoehe(o.x + 1500.0, o.z));
        let soll = reise.max(o.y - ueber + 500.0);
        zeigen(&mut st, atan2(d.x, -d.z).to_degrees(), ((soll - o.y) * 0.02).clamp(-6.0, 8.0));
        // (slower on the last 12 km: it takes long to lose its speed)
        let langsam = d.length() < 12_000.0 && tempo(&st) > 150.0;
        st.s.tick(&Eingabe { vor: if langsam { -1.0 } else { 1.0 }, bremse: langsam, ..NICHTS });
        t += 1;
        if t % (60 * 30) == 0 {
            out(&format!("  {:4.0} s: x {:6.0}, z {:6.0}, {:4.0} m hoch, {:3.0} m/s; am Rand: {}\n", t as f64 / 60.0, o.x, o.z, o.y, tempo(&st), st.s.panzer().and_then(|p| p.jet()).is_some_and(|j| j.umkehr)));
        }
        if o.x > 9000.0 * bilder as f64 - 4000.0 && bilder < 11 {
            schau(&mut st, &format!("flug_{bilder:02}"), &mut fehler)?;
            t += 40;
            bilder += 1;
        }
        // ---- a stretch of 12 s frame by frame, as in the window: a tick, a picture
        if o.x > 20_000.0 * messungen as f64 + 12_000.0 && messungen < 4 {
            let mut zeiten: Vec<(u64, u64)> = Vec::new();
            for k in 0..60 * 12 {
                st.s.tick(&Eingabe { vor: 1.0, platz: (k == 0).then_some(2), ..NICHTS });
                st.bild(zeit());
                let (_, v, b) = st.off.frame_zeiten(&st.dev, &mut st.sz, false).map_err(|e| format!("{e}"))?;
                // (no faster than the game: the land has as long to come in)
                let soll = 16_600u64;
                if v + b < soll {
                    plat::sleep_ms(((soll - v - b) / 1000) as u32);
                }
                if k > 60 {
                    zeiten.push((v, v + b));
                }
            }
            t += 60 * 12;
            let teil = |f: fn(&(u64, u64)) -> u64, p: usize| {
                let mut x: Vec<u64> = zeiten.iter().map(f).collect();
                x.sort_unstable();
                x[(x.len() - 1) * p / 1000] as f64 / 1000.0
            };
            out(&format!("  bei x {:.0}: Bild {:.1} ms (Median), {:.1} (95 %), {:.1} (99 %), {:.1} (schlechtestes); davon vor der Karte {:.1} / {:.1} ms; {}\n", ort(&st).x, teil(|t| t.1, 500), teil(|t| t.1, 950), teil(|t| t.1, 990), teil(|t| t.1, 1000), teil(|t| t.0, 500), teil(|t| t.0, 990), st.sz.land_stand()));
            messungen += 1;
        }
    }
    out(&format!("  hinüber nach {:.1} min ({:.0} s gerechnet)\n", t as f64 / 3600.0, (plat::time_us() - t0) as f64 / 1e6));
    // ---- round to the north onto the glide path, down with the help
    let bahn = OST + BAHN_X;
    let mut hilfe = false;
    let mut k = 0;
    while st.s.panzer().is_some_and(|p| !p.zerstoert() && p.jet().is_some_and(|j| !j.boden)) && k < 60 * 400 {
        let o = ort(&st);
        let schwelle = BAHN_Z[1] - AUFSETZEN;
        let weit = o.z - schwelle;
        let vor = 450.0;
        let gleit = (weit - vor) * 0.0524 + PLATZ_Y;
        let hoch = if gleit > reise { reise } else { gleit };
        zeigen(&mut st, (atan2((bahn - o.x) * 1.6, 900.0).to_degrees()).clamp(-60.0, 60.0), atan2(hoch - o.y, vor).to_degrees().clamp(-7.0, 7.0));
        // (slower and slower: 90 m/s from 5 km on)
        let soll = 92.0 + 0.010 * (weit - 5000.0).max(0.0);
        let gas = if tempo(&st) > soll + 2.0 { -1.0 } else if tempo(&st) < soll - 2.0 { 0.6 } else { 0.0 };
        let jetzt = weit < 7000.0 && !hilfe;
        hilfe |= jetzt;
        st.s.tick(&Eingabe { arbeit: jetzt, vor: gas, bremse: tempo(&st) > soll + 8.0, ..NICHTS });
        if k % (60 * 20) == 0 {
            out(&format!("  Anflug: noch {:5.0} m, {:4.0} m hoch, {:3.0} m neben der Bahn, {:3.0} m/s\n", weit, o.y, o.x - bahn, tempo(&st)));
        }
        if (2600.0..2608.0).contains(&weit) {
            schau(&mut st, "flug_12_anflug", &mut fehler)?;
        }
        k += 1;
    }
    let auf = ort(&st);
    for _ in 0..60 * 60 {
        let o = ort(&st);
        zeigen(&mut st, ((bahn - o.x) * 0.3).clamp(-4.0, 4.0), 0.0);
        st.s.tick(&Eingabe { bremse: true, vor: -1.0, ..NICHTS });
        if tempo(&st) < 0.3 {
            break;
        }
    }
    let o = ort(&st);
    let heil = st.s.panzer().map_or(0.0, |p| p.schaden.struktur);
    let (dx, dz) = (o.x - auf.x, o.z - auf.z);
    out(&format!("  aufgesetzt bei x {:.0}, z {:.0}; steht nach {:.0} m, {:.0} m neben der Mitte, zu {:.0} % heil\n", auf.x, auf.z, sqrt(dx * dx + dz * dz), o.x - bahn, 100.0 * heil));
    schau(&mut st, "flug_13_steht", &mut fehler)?;
    let gut = heil > 0.98 && (o.x - bahn).abs() < 20.0 && o.z > BAHN_Z[0] && o.z < BAHN_Z[1];
    out(if gut { "  der Flug: gut\n" } else { "  der Flug: MISSLUNGEN\n" });
    let _ = land;
    Ok(fehler + u32::from(!gut))
}

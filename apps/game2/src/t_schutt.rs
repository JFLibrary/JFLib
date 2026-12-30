// t_schutt -- rubble and craters on the ground: how they look, whether what one sees is what one drives on
//
//   game2 --hausbild DIR --landstrich SEED --beschuss beton|autobahn|landstrasse|acker|wiese    five holes in a row, from a shell's to a heavy bomb's
//   game2 --hausbild DIR --landstrich SEED --beschuss SHARE[,WIDE]    (t_hausbild.rs, half a gigabyte of the card) the middle of the largest city after so
//                                                      many of its houses are ruins: `ansichten`'s views, or --blicke
//   game2 --landstrich-bilder DIR --landstrich SEED --truemmer        (t_truemmer.rs) the same in the game
//   game2 --test landstrich --teil schutt              no picture: the rubble's net lies where one walks, nothing of a street hangs over a hole, the map and the
//                                                      far mesh show what was destroyed; a car and a tank drive over a heap and through a crater

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::flugplatz::Land;
use game2_core::zerstoerung::treffer::haus_an;
use game2_core::zerstoerung::{Belag, Klasse, Zerstoerung};
use physics::Vec3;

use crate::bild_land::krater_land::{self, Decke, Hoefe};
use crate::bild_land::{schuttnetz, schuttstoffe, Wann, Welt, KACHEL};
use crate::Ctx;

/// what a burst digs in at a place (land_boden/schaden.rs has the same from its boxes)
pub fn belag(l: Land, x: f64, z: f64) -> Belag {
    let von = |d: Option<Decke>| match d { None => Belag::Erde, Some(Decke::Beton) => Belag::Beton, Some(_) => Belag::Decke };
    if l.0.wege.an(x as f32, z as f32).is_some() {
        return Belag::Decke;
    }
    von(Hoefe::aus(l.0.ortskorb.an(x as f32, z as f32).iter().map(|n| &l.0.orte[*n as usize]), [x - 1.0, z - 1.0, x + 1.0, z + 1.0]).an(x as f32, z as f32))
}

/// a burst beside the houses digs
pub fn graben(z: &mut Zerstoerung, l: Land, x: f64, y: f64, kg: f64, nr: u32) {
    if haus_an(l, x, y, 0.3).is_none() && !l.0.wasser.nass(x as f32, y as f32, 0.0) {
        z.krater(l, Vec3::new(x, game2_core::land_boden::fest(l, x, y), y), kg, belag(l, x, y), 0.0, nr);
    }
}

/// five holes in a row in a base's concrete, a road, a field: where their middle is
pub fn reihe(z: &mut Zerstoerung, l: Land, was: &str) -> Option<[f64; 2]> {
    use game2_core::land_boden::auf_karte;
    use landstrich::typen::Grund;
    use landstrich::wege::Art;
    let land = l.0;
    let frei = |x: f64, y: f64| !auf_karte(x, y) && land.dach(x as f32, y as f32) == 0.0 && !land.wasser.nass(x as f32, y as f32, 2.0);
    // (all along it: the same ground, nothing in the way)
    let passt = |m: [f64; 2], d: [f64; 2], gut: &dyn Fn(f64, f64) -> bool| (-9..=9).all(|k| (-1..=1).all(|q| { let (a, b) = (4.0 * k as f64, 3.0 * q as f64); let (x, y) = (m[0] + d[0] * a - d[1] * b, m[1] + d[1] * a + d[0] * b); frei(x, y) && gut(x, y) }));
    let (m, d) = match was {
        "beton" => {
            let mut v: Vec<(f32, [f64; 2])> = Vec::new();
            for o in &land.orte {
                for f in o.bestand.flaechen.iter().filter(|f| matches!(f.art, Grund::Beton | Grund::Startbahn | Grund::Vorfeld | Grund::Landeplatz)) {
                    let k = landstrich::geo::kasten(&f.ecken);
                    v.push(((k[2] - k[0]).min(k[3] - k[1]), [(o.x + 0.5 * (k[0] + k[2])) as f64, (o.z + 0.5 * (k[1] + k[3])) as f64]));
                }
            }
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            let gut = |x: f64, y: f64| belag(l, x, y) == Belag::Beton;
            v.iter().flat_map(|q| (0..200).map(move |n| [q.1[0] + 9.0 * (n % 14 - 7) as f64, q.1[1] + 9.0 * (n / 14 - 7) as f64])).flat_map(|m| [(m, [1.0, 0.0]), (m, [0.0, 1.0])]).find(|(m, d)| passt(*m, *d, &gut))?
        }
        "autobahn" | "landstrasse" => {
            let soll = |x: f64, y: f64| land.wege.an(x as f32, y as f32).is_some_and(|s| matches!(s.art, Art::Autobahn) == (was == "autobahn"));
            land.netz.strassen.iter().filter(|s| s.punkte.len() > 12).flat_map(|s| s.punkte.windows(2).step_by(5).map(|p| { let (dx, dz) = ((p[1].0 - p[0].0) as f64, (p[1].1 - p[0].1) as f64); let q = physics::math::sqrt(dx * dx + dz * dz).max(1e-6); ([p[0].0 as f64, p[0].1 as f64], [dx / q, dz / q]) })).find(|(m, d)| {
                (-9..=9).all(|k| { let (x, y) = (m[0] + 4.0 * k as f64 * d[0], m[1] + 4.0 * k as f64 * d[1]); frei(x, y) && soll(x, y) }) && land.orte.iter().all(|o| (o.x as f64 - m[0]).abs() + (o.z as f64 - m[1]).abs() > 1500.0)
            })?
        }
        _ => {
            let gut = |x: f64, y: f64| belag(l, x, y) == Belag::Erde && land.kronen(x as f32, y as f32) == 0.0 && land.fluren.decke(x as f32, y as f32) == if was == "acker" { landstrich::typen::Decke::Feld } else { landstrich::typen::Decke::Wiese };
            (0..4000).map(|n| [landstrich::X0 as f64 + 4000.0 + 733.0 * (n % 120) as f64, landstrich::Z0 as f64 + 4000.0 + 911.0 * (n / 120) as f64]).map(|m| (m, [0.8, 0.6])).find(|(m, d)| passt(*m, *d, &gut))?
        }
    };
    for (n, kg) in [9.0, 45.0, 250.0, 100.0, 9.0].into_iter().enumerate() {
        let a = [-33.0, -20.0, 0.0, 20.0, 33.0][n];
        graben(z, l, m[0] + d[0] * a, m[1] + d[1] * a, kg, 700 + n as u32);
    }
    let takt = z.takt();
    for k in 1..=5 {
        z.tick(l, takt + k);
    }
    Some(m)
}

/// the state a picture is made from -> the things of the places that lie (place, number)
pub fn stellen(w: &Welt, z: &Zerstoerung) -> alloc::collections::BTreeSet<(i32, i32)> {
    let karte = z.bild().1;
    let platt = game2_core::land_boden::im_schutt(Land(w.l), z).0;
    *w.platt.lock() = Arc::new(platt.iter().filter(|p| p.1).map(|p| (p.0, p.2, p.3)).collect());
    *w.schaden.lock() = karte.clone();
    *w.erde.lock() = Arc::new(crate::bild_land::erde::Stand::ganz(Land(w.l), z.boden_bild(), &karte));
    platt.iter().filter(|p| !p.1).map(|p| (p.0 as i32, p.2 as i32)).collect()
}

pub type Ansicht = (String, Vec3, Vec3, f64);

/// the layer's metre a place is in (they lie about the whole metres)
fn zelle_an(z: &Zerstoerung, x: f64, y: f64) -> game2_core::zerstoerung::auflage::Zelle {
    z.auflage.zelle(landstrich::noise::floor_i(x as f32 + 0.5), landstrich::noise::floor_i(y as f32 + 0.5))
}

/// craters and heaps near a place, from 3, 30, 150 m
pub fn ansichten(l: Land, z: &Zerstoerung, m: [f64; 2], weit: f64) -> Vec<Ansicht> {
    let boden = |x: f64, y: f64| z.boden(l, x, y);
    let frei = |x: f64, y: f64| l.0.dach(x as f32, y as f32) == 0.0;
    let hin = |n: usize| { let (s, c) = physics::math::sincos(n as f64 / 24.0 * core::f64::consts::TAU); [c, s] };
    // (which way one sees it from: the one with the most room, at least so much)
    let raum = |x: f64, y: f64, d: [f64; 2]| { let mut r = 0.0; while r < 34.0 && frei(x + d[0] * (r + 1.0), y + d[1] * (r + 1.0)) { r += 1.0; } r };
    let mut aus = Vec::new();
    let mut drei = |name: String, x: f64, y: f64, nah: f64, tief: f64| {
        let (r, d) = (0..24).map(|n| (raum(x, y, hin(n)), hin(n))).fold((0.0, [1.0, 0.0]), |a, b| if b.0 > a.0 { b } else { a });
        let ort = |r: f64, h: f64| { let (a, b) = (x + d[0] * r, y + d[1] * r); Vec3::new(a, boden(a, b) + h, b) };
        let ziel = Vec3::new(x, boden(x, y) + tief, y);
        aus.push((format!("{name}_3"), ort(nah.min(r), 1.70), ziel, 72.0));
        if r > 9.0 {
            aus.push((format!("{name}_30"), ort((r - 1.0).min(28.0), 1.85), ziel + Vec3::new(0.0, 0.7, 0.0), 62.0));
        }
        aus.push((format!("{name}_150"), ort(112.0, 0.0) + Vec3::new(0.0, 85.0, 0.0), ziel, 38.0));
    };
    let abstand = |x: f64, y: f64| { let (a, b) = (x - m[0], y - m[1]); physics::math::sqrt(a * a + b * b) };
    for (was, kurz) in [(Some(Decke::Asphalt), "asphalt"), (Some(Decke::Steine), "pflaster"), (Some(Decke::Platten), "platten"), (Some(Decke::Beton), "beton"), (None, "erde")] {
        let mut v: Vec<(f64, usize)> = z.kraters.iter().enumerate().filter(|(_, k)| {
            let (x, y) = (k.ort.x, k.ort.z);
            let d = krater_land::weg(l.0, x, y).map_or_else(|| Hoefe::aus(l.0.ortskorb.an(x as f32, y as f32).iter().map(|n| &l.0.orte[*n as usize]), [x - 1.0, y - 1.0, x + 1.0, y + 1.0]).an(x as f32, y as f32), |d| d.ok());
            abstand(x, y) < 1.4 * weit && d == was && z.auflage.an(x, y) < -0.25 && zelle_an(z, x, y).schutt == 0
        }).map(|(n, k)| (abstand(k.ort.x, k.ort.z) - 60.0 * (k.r as f64 - 1.5).min(3.0), n)).collect();
        v.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut da = 0;
        for (_, n) in v {
            let k = &z.kraters[n];
            if da < 2 && (0..24).any(|q| raum(k.ort.x, k.ort.z, hin(q)) > 14.0) {
                drei(format!("{kurz}{da}"), k.ort.x, k.ort.z, k.r as f64 + 1.6, 0.0);
                da += 1;
            }
        }
    }
    // ---- before ruins: the highest heaps outside
    let mut v: Vec<(f64, f64, f64)> = Vec::new();
    for (i, k) in z.auflage.seit(0) {
        let Some(t) = z.auflage.tafel(i, k) else { continue };
        for (q, c) in t.iter().enumerate().filter(|(_, c)| c.schutt > 6 && c.hoch < 260) {
            let (x, y) = ((i * 64 + q as i32 % 64) as f64, (k * 64 + q as i32 / 64) as f64);
            if abstand(x, y) < 0.7 * weit && frei(x, y) {
                v.push((abstand(x, y) - 0.6 * c.hoch as f64, x, y));
            }
        }
    }
    v.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let mut da: Vec<(f64, f64)> = Vec::new();
    for (_, x, y) in v {
        if da.len() < 4 && da.iter().all(|d| (d.0 - x).abs() + (d.1 - y).abs() > 45.0) && (0..24).any(|q| raum(x, y, hin(q)) > 12.0) {
            drei(format!("schutt{}", da.len()), x, y, 4.6, 0.2);
            da.push((x, y));
        }
    }
    aus
}

/// a line about what lies there
pub fn stand(z: &Zerstoerung) -> String {
    let (mut schutt, mut tief, mut hoch) = (0u32, 0u32, 0i16);
    for (i, k) in z.auflage.seit(0) {
        for c in z.auflage.tafel(i, k).into_iter().flatten() {
            schutt += u32::from(c.schutt > 0);
            tief += u32::from(c.hoch < 0);
            hoch = hoch.max(c.hoch);
        }
    }
    let karte = z.bild().1;
    let weg = karte.values().filter(|s| s.klasse >= Klasse::DachWeg).count();
    let brand = karte.values().filter_map(|s| s.brand).fold([0usize; 2], |n, b| if b.weit < 1.0 { [n[0] + 1, n[1]] } else { [n[0], n[1] + 1] });
    format!("{weg} Ruinen, {} brennen, {} ausgebrannt, {} Krater, Schutt auf {schutt} m², Löcher {tief} m², höchster Haufen {:.1} m", brand[0], brand[1], z.kraters.len(), hoch as f64 * 0.01)
}

// ---- the test's part

/// `--truemmer --salve [--speicher]`: ten seconds of peace in the middle of a city, twenty under fire (three shells a second, a bomb every four seconds), ten
/// after it, then half the city in ruins (`--anteil 0.5 --weit 300`) and twenty seconds over its streets, as before over the whole ones; the same as fast as a
/// spectator (100 m/s, low) and a jet (230 m/s) go: how long each picture takes before the card has it, as in the window (what is not ready comes later).
/// `--phasen Gang,Truemmergang`: these alone, in that order
pub fn salve(dir: &str) -> Result<u32, String> {
    use crate::bilder::{aufloesung, speichern, Studio};
    use crate::t_laden::{schritt, Buch};
    let (w, h) = aufloesung();
    let mut st = Studio::munster(w, h)?;
    let land = st.s.karte.as_ref().and_then(|k| k.gelaende.land).ok_or("--landstrich fehlt")?;
    let m = crate::t_truemmer::stadtmitte(land);
    let boden = |x: f64, y: f64| crate::bild_land::boden(land.0, x, y);
    let auge = Vec3::new(m[0] - 62.0, boden(m[0] - 62.0, m[1] + 48.0) + 30.0, m[1] + 48.0);
    let ziel = Vec3::new(m[0], boden(m[0], m[1]) + 4.0, m[1]);
    let zeit = crate::t_jet_bilder::zeit();
    if let Some(sc) = st.sz.scene_mut() {
        sc.set_cpu_clock(Some(plat::time_us as fn() -> u64));
    }
    crate::stoppuhr::anstellen();
    st.bild(zeit);
    st.sz.bild.im_panzer = false;
    st.sz.geduldig = false;
    schritt(&mut st, auge, ziel, 0.0, &mut Buch::neu())?;
    st.sz.geduldig = true;
    let mut fehler = 0;
    let mut nr = 5000u32;
    const PHASEN: [(&str, i32, bool); 9] = [("Gang", 20, false), ("Kamera", 30, false), ("Jet", 30, false), ("Ruhe", 10, false), ("Beschuss", 20, true), ("danach", 10, false), ("Truemmergang", 20, false), ("Truemmerkamera", 30, false), ("Truemmerjet", 30, false)];
    let phasen: Vec<_> = crate::arg("--phasen").map_or_else(|| PHASEN.to_vec(), |p| p.split(',').filter_map(|q| PHASEN.iter().find(|p| p.0 == q).copied()).collect());
    let zahl = |name: &str, sonst: f64| crate::arg(name).and_then(|v| v.parse().ok()).unwrap_or(sonst);
    let (weit, anteil) = (zahl("--weit", 300.0), zahl("--anteil", 0.5));
    let mut zerstoert = false;
    for (name, dauer, feuer) in phasen {
        let klein = name.to_lowercase();
        let (kamera, jet) = (klein.ends_with("kamera"), klein.ends_with("jet"));
        let gang = klein.ends_with("gang") || kamera || jet;
        let truemmer = name.starts_with("Truemmer");
        if truemmer && !core::mem::replace(&mut zerstoert, true) {
            let mut z = Zerstoerung::default();
            crate::t_truemmer::beschuss_stadt(&mut z, land, m, weit, anteil as _);
            crate::t_truemmer::ins_spiel(&mut st.s, z);
        }
        // (over the roofs, six metres a second)
        let ort = |n: i32| {
            if !gang {
                return (auge, ziel);
            }
            // (faster: in eights over the city and out of it, so that all of it comes and goes)
            if kamera || jet {
                let (v, r, hoch) = if jet { (230.0, 1500.0, 110.0) } else { (100.0, 0.8 * weit.max(400.0), 22.0) };
                let hin = |t: f64| { let (s, c) = physics::math::sincos(v * t / (1.22 * r)); let (x, y) = (m[0] + r * s, m[1] + 0.6 * r * s * c * 1.4); Vec3::new(x, boden(x, y) + hoch, y) };
                let t = n as f64 / 60.0;
                return (hin(t), hin(t + 1.6) - Vec3::new(0.0, 0.25 * hoch, 0.0));
            }
            let hin = |t: f64| { let (x, y) = (m[0] - 60.0 + 6.0 * t, m[1] + 18.0 * physics::math::sin(0.35 * t)); Vec3::new(x, boden(x, y) + 24.0, y) };
            let t = n as f64 / 60.0;
            (hin(t), hin(t + 4.0) - Vec3::new(0.0, 9.0, 0.0))
        };
        if gang || name == "Ruhe" {
            // (it settles, not measured)
            let (auge, ziel) = ort(0);
            for n in 0..if truemmer { 1500 } else { 300 } {
                st.s.tick(&crate::t_jet::NICHTS);
                st.bild(zeit);
                st.sz.bild.im_panzer = false;
                schritt(&mut st, auge, ziel, n as f64 / 60.0, &mut Buch::neu())?;
            }
        }
        let mut buch = Buch::neu();
        let mut spiel: Vec<u64> = Vec::new();
        for n in 0..dauer * 60 {
            let t0 = plat::time_us();
            if let Some(k) = st.s.karte.as_mut().and_then(|k| k.land_boden.as_mut()).filter(|_| feuer && (n % 20 == 0 || n % 240 == 7)) {
                nr += 1;
                let r = |q: u32| crate::bild_land::haeuser::form::wuerfel(0x5A1 ^ nr.wrapping_mul(0x9E37_79B9), q) as f64;
                let gross = n % 240 == 7;
                let (x, y) = (m[0] + 90.0 * (r(0) - 0.5), m[1] + 90.0 * (r(1) - 0.5));
                let dach = k.dach(x as f32, y as f32) as f64;
                let ort = Vec3::new(x, boden(x, y) + if gross { 0.3 } else { 0.2 + 0.8 * r(2) * dach }, y);
                k.treffer(&mut st.s.sim, ort, Vec3::new(0.5, -0.8, 0.3).normalize_or_zero(), if gross { 120.0 } else { 9.0 }, nr, true);
            }
            st.s.tick(&crate::t_jet::NICHTS);
            spiel.push(plat::time_us() - t0);
            st.bild(zeit);
            st.sz.bild.im_panzer = false;
            let (auge, ziel) = ort(n);
            schritt(&mut st, auge, ziel, n as f64 / 60.0, &mut buch)?;
        }
        let ([a, b, c], viele) = buch.kurz();
        let ([d, e, f], zu_lang) = buch.ganz(&spiel);
        spiel.sort_unstable();
        crate::out(&format!("  SALVE {name}: vor der Karte {a:.1} ms (Median), {b:.1} (99 %), {c:.1} (längstes), {viele} von {} Bildern über 25 ms; das Spiel {:.1} ms (Median), {:.1} (längster Takt)\n", dauer * 60, spiel[spiel.len() / 2] as f64 / 1000.0, spiel[spiel.len() - 1] as f64 / 1000.0));
        crate::out(&format!("    mit Takt und Aufnahme {d:.1} ms (Median), {e:.1} (99 %), {f:.1} (längstes), {zu_lang} Bilder über 25 ms\n"));
        buch.bericht(name);
        crate::out(&format!("    {}\n", st.sz.land_stand()));
        if crate::flag("--speicher") {
            crate::ledger::stand(name, &st.sz, &st.dev);
        }
        let img = st.bild_lesen(0)?;
        fehler += u32::from(!speichern(dir, &format!("salve_{}", name.to_lowercase()), &img, w, h));
    }
    Ok(fehler)
}

pub fn run(c: &mut Ctx, g: &Arc<game2_core::munster::Gelaende>) -> Result<(), String> {
    let land = g.land.ok_or("kein Land")?;
    if let Some(dir) = crate::arg("--karte-bild") {
        return karte_bild(&dir, g, land);
    }
    rund(c, land);
    bild_und_koerper(c, land)?;
    drueber(c, g, land)?;
    crate::t_hausfahrt::run(c, g, land)
}

/// `--test landstrich --teil schutt --karte-bild DIR`: the game's map (M), the whole land and the piece about the player, with the largest city shot up
fn karte_bild(dir: &str, g: &Arc<game2_core::munster::Gelaende>, land: Land) -> Result<(), String> {
    use alloc::rc::Rc;
    use core::cell::RefCell;
    use crate::landkarte::{malen, Landkarte, GANZ};
    use ui::{App, AppDesc, Runtime, Ui};
    struct Zeichner(Rc<RefCell<(game2_core::spiel::Spiel, Landkarte)>>);
    const B: i32 = 1280;
    const H: i32 = 720;
    impl App for Zeichner {
        fn frame(&mut self, ui: &mut Ui) {
            let mut da = self.0.borrow_mut();
            let (s, k) = &mut *da;
            ui.draw_color(0xFF40_4840);
            ui.draw_rect(0, 0, B, H);
            k.zeichnen(ui, B, H, s);
        }
    }
    let m = crate::t_truemmer::stadtmitte(land);
    let mut s = crate::t_land_boden::spiel(g, &[(game2_core::bauart::Art::Leopard, m[0] + 420.0, m[1] + 60.0, 0.0)])?;
    let b = s.karte.as_mut().and_then(|k| k.land_boden.as_mut()).ok_or("kein Boden")?;
    let mut z = Zerstoerung::default();
    crate::t_truemmer::beschuss_stadt(&mut z, land, m, 420.0, 0.5);
    b.zerstoerung = z;
    let mut karte = Landkarte::neu();
    karte.ganz(land, malen(land, GANZ, 2000));
    karte.oeffnen(&s);
    let da = Rc::new(RefCell::new((s, karte)));
    static DESC: AppDesc = AppDesc { title: "karte", w: B as u16, h: H as u16, ..AppDesc::NONE };
    let mut rt = Runtime::new(&DESC, Zeichner(da.clone()), &style::STYLE).map_err(|e| format!("die Oberfläche: {e}"))?;
    for (nah, name) in [(false, "karte_ganz"), (true, "karte_nah")] {
        da.borrow_mut().1.nah = nah;
        for k in 1..200 {
            rt.command(0, 0);
            rt.step(16 * k, &[]);
            if !nah && k > 4 {
                break;
            }
            plat::sleep_ms(if nah { 20 } else { 0 });
        }
        let f = rt.frame();
        let mut aus = Vec::new();
        for z in f.px.chunks(f.stride as usize).take(H as usize) {
            aus.extend(z[..B as usize * 4].chunks_exact(4).flat_map(|p| [p[0], p[1], p[2], 255]));
        }
        crate::bilder::speichern(dir, name, &aus, B as u32, H as u32);
    }
    Ok(())
}

/// a hole is round wherever it is in the land, as deep as it should be, with a wall round it
fn rund(c: &mut Ctx, land: Land) {
    let mut z = Zerstoerung::default();
    let (mut zahl, mut eckig, mut wo) = (0, 0, String::new());
    for n in 0..49 {
        let (x, y) = (landstrich::X0 as f64 + (landstrich::X1 - landstrich::X0) as f64 * (0.5 + (n % 7) as f64) / 7.0, landstrich::Z0 as f64 + (landstrich::Z1 - landstrich::Z0) as f64 * (0.5 + (n / 7) as f64) / 7.0);
        if game2_core::land_boden::auf_karte(x, y) || haus_an(land, x, y, 30.0).is_some() {
            continue;
        }
        z.krater(land, Vec3::new(x, game2_core::land_boden::fest(land, x, y), y), 60.0, Belag::Erde, 0.0, 900 + n);
        let r = z.kraters.last().map_or(1.0, |k| k.r as f64);
        zahl += 1;
        let an = |f: f64, w: f64| { let (s, c) = physics::math::sincos(w); z.auflage.an(x + f * r * c, y + f * r * s) };
        let ring = |f: f64| (0..16).map(|k| an(f, k as f64 * core::f64::consts::TAU / 16.0)).collect::<alloc::vec::Vec<f64>>();
        let gut = an(0.0, 0.0) < -0.8 && ring(0.6).iter().all(|h| *h < -0.2) && ring(1.3).iter().all(|h| *h > -0.05) && ring(1.3).iter().sum::<f64>() > 0.4;
        if !gut {
            eckig += 1;
            wo = format!("{x:.0}, {y:.0}: Mitte {:.2}, innen {:.2?}, außen {:.2?}", an(0.0, 0.0), ring(0.6), ring(1.3));
        }
    }
    c.check(zahl > 30 && eckig == 0, || format!("{eckig} von {zahl} Kratern sind nicht rund; {wo}"));
}

fn bild_und_koerper(c: &mut Ctx, land: Land) -> Result<(), String> {
    let l = land.0;
    let m = crate::t_truemmer::stadtmitte(land);
    let w = Welt::neu(l);
    let e0 = w.ecke(0, 0);
    let km = (((m[0] - e0[0]) / KACHEL) as i32, ((m[1] - e0[1]) / KACHEL) as i32);
    let toene = crate::bild_land::karte::probe::toene();
    // (4 m a texel: what one sees of it from three kilometres)
    let je = 4.0;
    let kacheln: Vec<[i64; 2]> = {
        let q = |v: f64| landstrich::noise::floor_i((v / (128.0 * je)) as f32) as i64;
        (q(m[1] - 170.0)..=q(m[1] + 170.0)).flat_map(|k| (q(m[0] - 170.0)..=q(m[0] + 170.0)).map(move |i| [i, k])).collect()
    };
    let malen = |w: &Welt| -> Vec<_> { kacheln.iter().map(|k| crate::bild_land::karte::malen::malen(w, &toene, je, *k)).collect() };
    let (fern_heil, karten_heil) = (w.bauen(km.0, km.1, false), malen(&w));
    let leer = (0..64).filter(|n| schuttnetz::netz(&w, &w.erde(), ((m[0] / 32.0) as i32 + n % 8, (m[1] / 32.0) as i32 + n / 8), 2).is_some()).count();
    c.check(leer == 0, || format!("ohne Schaden liegt Schutt auf {leer} Flächen"));
    let mut z = Zerstoerung::default();
    crate::t_truemmer::beschuss_stadt(&mut z, land, m, 170.0, 0.5);
    stellen(&w, &z);
    let e = w.erde();
    // ---- the net against the ground one walks on
    let (cx, cz) = ((m[0] / 32.0) as i32, (m[1] / 32.0) as i32);
    // (by their area: where two grounds meet they are cut fine)
    let (mut zahl, mut flaeche, mut weit, mut summe, mut schlimm, mut nackt, mut belegt) = (0usize, 0.0f64, 0.0f64, 0.0f64, 0.0f64, 0usize, 0usize);
    let mut stellen: alloc::collections::BTreeMap<(i32, i32), (f64, String)> = Default::default();
    let mut wo = String::new();
    let (mut laengste, mut punkte) = (0u64, 0usize);
    for n in 0..100 {
        let q = (cx - 5 + n % 10, cz - 5 + n / 10);
        let t = plat::time_us();
        let f = schuttnetz::netz(&w, &e, q, 2);
        laengste = laengste.max((plat::time_us() - t) as u64);
        let Some(f) = f else { continue };
        let mut da = alloc::vec![false; 32 * 32];
        let hoefe = krater_land::Hoefe::neu(&w, [q.0 as f64 * 32.0 - 6.0, q.1 as f64 * 32.0 - 6.0, q.0 as f64 * 32.0 + 38.0, q.1 as f64 * 32.0 + 38.0]);
        for (stoff, netz) in f.teile.iter().filter(|t| t.0.0 == schuttstoffe::KIES.0 && t.0.1 <= schuttstoffe::KIES.1) {
            punkte += netz.0.len();
            for t in netz.3.chunks_exact(3) {
                let p = [0, 1, 2].map(|k| t.iter().map(|i| netz.0[*i as usize][k] as f64).sum::<f64>() / 3.0);
                let (x, y) = (p[0] + f.um[0], p[2] + f.um[1]);
                let (i, k) = (landstrich::noise::floor_i(x as f32) - q.0 * 32, landstrich::noise::floor_i(y as f32) - q.1 * 32);
                if (0..32).contains(&i) && (0..32).contains(&k) {
                    da[(k * 32 + i) as usize] = true;
                }
                // (the earth under a broken edge stands upright)
                let e = |a: usize| { let q = |k: usize| (netz.0[t[a] as usize][k] - netz.0[t[0] as usize][k]) as f64; Vec3::new(q(0), q(1), q(2)) };
                let quer = e(1).cross(e(2));
                if quer.y * quer.y < 0.01 * quer.dot(quer) {
                    continue;
                }
                // (its rim goes down into the ground; beside a wall the bodies' ground jumps; under a broken edge it begins lower)
                let a = z.auflage.an(x, y);
                if haus_an(land, x, y, 1.2).is_some() || a.abs() < 0.30 || stoff == &schuttstoffe::KIES || krater_land::decke(&w, x, y, &hoefe).is_some() && z.auflage.zelle(landstrich::noise::floor_i(x as f32 + 0.5), landstrich::noise::floor_i(y as f32 + 0.5)).schutt == 0 {
                    continue;
                }
                let d = p[1] - z.boden(land, x, y);
                zahl += 1;
                let f = 0.5 * quer.length();
                (flaeche, summe) = (flaeche + f, summe + f * d.abs());
                if d.abs() > 0.28 {
                    weit += f;
                    let s = stellen.entry((landstrich::noise::floor_i(x as f32 / 4.0), landstrich::noise::floor_i(y as f32 / 4.0))).or_default();
                    s.0 += f;
                    s.1 = format!("{x:.1} {y:.1}: {:.2} statt {:.2}, fest {:.2}, Schicht {a:+.2}, {stoff:?}", p[1], z.boden(land, x, y), game2_core::land_boden::fest(land, x, y));
                }
                if d.abs() > schlimm {
                    schlimm = d.abs();
                    wo = format!("{stoff:?} bei {x:.1}, {y:.1}: {d:+.2} m, Schicht {a:+.2}");
                }
            }
        }
        // ---- where rubble lies there is a net
        for (k, da) in da.iter().enumerate() {
            let (x, y) = (q.0 * 32 + k as i32 % 32, q.1 * 32 + k as i32 / 32);
            if (0..=1).all(|a| (0..=1).all(|b| { let c = z.auflage.zelle(x + a, y + b); c.schutt > 1 && c.hoch > 15 })) && haus_an(land, x as f64 + 0.5, y as f64 + 0.5, 1.2).is_none() {
                belegt += 1;
                nackt += usize::from(!da);
            }
        }
    }
    c.note(&format!("Schuttnetz: {zahl} Dreiecke gemessen, im Mittel {:.1} cm neben dem Boden, auf dem man steht, {:.1} % über 28 cm, höchstens {:.0} cm ({wo}); {belegt} m² mit Schutt, {nackt} ohne Netz; {} Tausend Punkte, eine Fläche höchstens {:.0} ms", 100.0 * summe / flaeche.max(1.0), 100.0 * weit / flaeche.max(1.0), 100.0 * schlimm, punkte / 1000, laengste as f64 / 1e3));
    c.check(zahl > 2000, || format!("nur {zahl} Dreiecke Schutt und Krater"));
    let mut stellen: Vec<(f64, String)> = stellen.into_values().collect();
    stellen.sort_by(|a, b| b.0.total_cmp(&a.0));
    for s in stellen.iter().take(6) {
        c.note(&format!("  {:.1} m² daneben um {}", s.0, s.1));
    }
    c.check(summe < 0.09 * flaeche && weit * 50.0 < flaeche, || format!("der Schutt liegt neben dem Boden der Körper: im Mittel {:.2} m, {weit:.1} von {flaeche:.0} m² über 28 cm; {wo}", summe / flaeche.max(1.0)));
    c.check(nackt * 200 <= belegt, || format!("{nackt} von {belegt} m² Schutt haben kein Netz"));
    durchschauen(c, land, &w, m);
    // ---- streets: nothing hangs over a hole, nothing is missing beside one
    // (nor where the layer's metres are a building's: under its walls the ground stays)
    let draussen = |x: f64, y: f64| (0..4).all(|q| e.punkt(landstrich::noise::floor_i(x as f32) + q % 2, landstrich::noise::floor_i(y as f32) + q / 2).was() == crate::bild_land::erde::Was::Frei);
    let frei_drunter = |x: f64, y: f64| zelle_an(&z, x, y).schutt == 0 && draussen(x, y) && [(0.0, 0.0), (0.5, 0.0), (-0.5, 0.0), (0.0, 0.5), (0.0, -0.5), (0.35, 0.35), (-0.35, 0.35), (0.35, -0.35), (-0.35, -0.35)].iter().all(|d| z.auflage.an(x + d.0, y + d.1) < -0.20);
    // (a broken edge may stand out over the slope below it, but no more than half a metre)
    let (mut haengt, mut stellen_haengt, mut alt, mut neu, mut loch) = (0usize, String::new(), 0.0f64, 0.0f64, 0.0f64);
    let mut geteilt = 0;
    let mut grob = (false, 0.0f64, [0usize; 2]);
    let flaeche = |p: [[f32; 3]; 3]| 0.5 * ((p[1][0] - p[0][0]) as f64 * (p[2][2] - p[0][2]) as f64 - (p[2][0] - p[0][0]) as f64 * (p[1][2] - p[0][2]) as f64).abs();
    for kq in 0..4 {
        let k = (km.0 + kq % 2 - i32::from(m[0] - e0[0] - km.0 as f64 * KACHEL < 0.5 * KACHEL), km.1 + kq / 2 - i32::from(m[1] - e0[1] - km.1 as f64 * KACHEL < 0.5 * KACHEL));
        let netze = w.bauen(k.0, k.1, true);
        let mut weg: alloc::collections::BTreeMap<crate::bild_land::Stoff, Vec<(u32, u32)>> = Default::default();
        for n in 0..64 {
            let n = (k.0 * 8 + n % 8, k.1 * 8 + n / 8);
            let a = KACHEL / 8.0;
            let o = [e0[0] + n.0 as f64 * a, e0[1] + n.1 as f64 * a];
            if e.krater_in([o[0] - 14.0, o[1] - 14.0, o[0] + a + 14.0, o[1] + a + 14.0]).is_empty() {
                continue;
            }
            geteilt += 1;
            let s = krater_land::schnitt(&w, &e, &netze, n, &[], false);
            // (the same from far off: the same is out of the street, the same holes in it, with fewer corners)
            let g = krater_land::schnitt(&w, &e, &netze, n, &[], true);
            grob.0 |= g.weg != s.weg;
            grob.1 += g.teile.iter().filter(|t| krater_land::fahrbahn(t.0)).flat_map(|(_, m)| m.3.chunks_exact(3).map(move |t| flaeche([t[0], t[1], t[2]].map(|i| m.0[i as usize])))).sum::<f64>();
            for (n, s) in [&s, &g].into_iter().enumerate() {
                grob.2[n] += s.teile.iter().map(|t| t.1.0.len()).sum::<usize>();
            }
            for (stoff, v) in s.weg.iter() {
                weg.entry(*stoff).or_default().extend(v.iter().copied());
            }
            for (stoff, netz) in s.teile.iter().filter(|t| krater_land::fahrbahn(t.0)) {
                for t in netz.3.chunks_exact(3) {
                    let p = [t[0], t[1], t[2]].map(|i| netz.0[i as usize]);
                    neu += flaeche(p);
                    let (x, y) = ((p[0][0] + p[1][0] + p[2][0]) as f64 / 3.0 + s.um[0], (p[0][2] + p[1][2] + p[2][2]) as f64 / 3.0 + s.um[1]);
                    if frei_drunter(x, y) {
                        haengt += 1;
                        stellen_haengt = format!("geschnitten: {stoff:?} bei {x:.1}, {y:.1}, {:.2} m tief, {:.4} m²: {p:.2?} um {:?}", -z.auflage.an(x, y), flaeche(p), s.um);
                    }
                }
            }
            loch += (0..(a * a) as i32).filter(|q| { let (x, y) = (o[0] as i32 + q % a as i32, o[1] as i32 + q / a as i32); z.auflage.zelle(x, y).hoch < -10 && krater_land::weg(l, x as f64, y as f64).is_some_and(|d| d.is_ok()) }).count() as f64;
        }
        // ---- what still stands of the kilometre's meshes
        for (stoff, _, netz) in netze.1.iter().filter(|t| t.1 == Wann::Nah && krater_land::fahrbahn(t.0)) {
            let mut fort = alloc::vec![false; netz.3.len() / 3 + 2];
            for (von, zahl) in weg.get(stoff).into_iter().flatten() {
                fort[(*von / 3) as usize..((von + zahl) / 3) as usize].fill(true);
            }
            for (i, t) in netz.3.chunks_exact(3).enumerate() {
                let p = [t[0], t[1], t[2]].map(|i| netz.0[i as usize]);
                if fort[i] {
                    alt += flaeche(p);
                    continue;
                }
                let (x, y) = ((p[0][0] + p[1][0] + p[2][0]) as f64 / 3.0 + netze.0[0], (p[0][2] + p[1][2] + p[2][2]) as f64 / 3.0 + netze.0[1]);
                if flaeche(p) > 1e-6 && frei_drunter(x, y) {
                    haengt += 1;
                    stellen_haengt = format!("ganz: {stoff:?} bei {x:.1}, {y:.1}, {:.2} m tief, {:.4} m²: {p:.2?} um {:?}", -z.auflage.an(x, y), flaeche(p), netze.0);
                }
            }
        }
    }
    c.note(&format!("Straßen: {geteilt} Achtel mit Löchern, {alt:.0} m² herausgenommen, {neu:.0} m² geschnitten zurück, {loch:.0} m² Löcher"));
    c.note(&format!("  aus der Ferne {:.0} m² statt {neu:.0}, {} Ecken statt {}", grob.1, grob.2[1], grob.2[0]));
    c.check(!grob.0 && (grob.1 - neu).abs() < 0.04 * neu && grob.2[1] * 10 < grob.2[0] * 7, || format!("aus der Ferne: {} , {:.0} m² statt {neu:.0}, {:?} Ecken", if grob.0 { "anderes heraus" } else { "dasselbe heraus" }, grob.1, grob.2));
    c.check(geteilt > 3 && alt > 100.0, || format!("keine Löcher in Straßen: {geteilt} Achtel, {alt:.0} m²"));
    c.check(haengt == 0, || format!("{haengt} Dreiecke einer Straße hängen über einem Loch, {stellen_haengt}"));
    c.check(neu < alt && neu > 0.35 * alt, || format!("von {alt:.0} m² Straße um die Löcher sind {neu:.0} m² übrig"));
    // ---- from afar: the map's roofs, the far mesh
    let karten = malen(&w);
    let (mut ruinen, mut dunkler, mut gleich, mut heil) = (0usize, 0usize, 0usize, 0usize);
    let bild = z.bild().1;
    for ((kachel, karte), karte_heil) in kacheln.iter().zip(&karten).zip(&karten_heil) {
        let ecke = [kachel[0] as f64 * 128.0 * je, kachel[1] as f64 * 128.0 * je];
        let breite = landstrich::math::sqrt(karte.farbe.len() as f32) as usize;
        let rand = (breite - 128) / 2;
        for (o, ort) in l.orte.iter().enumerate() {
            for (h, haus) in ort.bestand.haeuser.iter().enumerate() {
                let p = [((ort.x + haus.x) as f64 - ecke[0]) / je, ((ort.z + haus.z) as f64 - ecke[1]) / je];
                if haus.r < 5.0 || p.iter().any(|p| !(0.0..128.0).contains(p)) {
                    continue;
                }
                let i = (p[1] as usize + rand) * breite + p[0] as usize + rand;
                let (a, b) = (karte_heil.farbe[i], karte.farbe[i]);
                let anders = (0..3).map(|k| (a[k] - b[k]).abs()).sum::<f32>();
                match bild.get(&(o as u16, h as u32)).map(|s| s.klasse) {
                    Some(k) if k >= Klasse::DachWeg => { ruinen += 1; dunkler += usize::from(anders > 0.02); }
                    None if z.auflage.an((ort.x + haus.x) as f64, (ort.z + haus.z) as f64) == 0.0 => { heil += 1; gleich += usize::from(anders < 0.05); }
                    _ => {}
                }
            }
        }
    }
    let fern = w.bauen(km.0, km.1, false);
    let summe = |t: &([f64; 2], alloc::vec::Vec<crate::bild_land::Teil>)| t.1.iter().map(|t| t.2.0.iter().map(|p| p[1] as f64).sum::<f64>()).sum::<f64>();
    c.note(&format!("Aus der Ferne: {dunkler} von {ruinen} Ruinen sind auf der Karte anders gemalt, {gleich} von {heil} heilen Häusern gleich; das Fernnetz des Quadrats {:.0} -> {:.0}", summe(&fern_heil), summe(&fern)));
    c.check(ruinen > 9 && dunkler * 10 > ruinen * 8, || format!("die Karte zeigt nur {dunkler} von {ruinen} Ruinen"));
    c.check(gleich * 100 >= heil * 95, || format!("{} von {heil} heilen Häusern sind auf der Karte anders", heil - gleich));
    c.check(summe(&fern) != summe(&fern_heil), || String::from("das Fernnetz zeigt die Ruinen nicht"));
    Ok(())
}

/// where a crater changed the ground one sees the net, a pavement or what stands there, never the bare terrain below: that has a point a metre and the map's
/// smooth colours
fn durchschauen(c: &mut Ctx, land: Land, w: &Welt, m: [f64; 2]) {
    use landstrich::noise::floor_i;
    let e = w.erde();
    // (a quarter of a metre a cell)
    const N: usize = 384;
    let ecke = [floor_i(m[0] as f32) as f64 - 48.0, floor_i(m[1] as f32) as f64 - 48.0];
    let mut oben = alloc::vec![(f32::MIN, 0u8); N * N];
    let mut hin = |netz: &crate::bild_weite::Netz, um: [f64; 2], was: u8, fort: &dyn Fn(usize) -> bool| {
        for (i, t) in netz.3.chunks_exact(3).enumerate() {
            if fort(i) {
                continue;
            }
            let p = [t[0], t[1], t[2]].map(|i| { let p = netz.0[i as usize]; [(p[0] as f64 + um[0] - ecke[0]) * 4.0, p[1] as f64, (p[2] as f64 + um[1] - ecke[1]) * 4.0] });
            let f = (p[1][0] - p[0][0]) * (p[2][2] - p[0][2]) - (p[2][0] - p[0][0]) * (p[1][2] - p[0][2]);
            if f.abs() < 1e-6 {
                continue;
            }
            let k = |i: usize| (p.iter().map(|p| p[i]).fold(f64::MAX, f64::min), p.iter().map(|p| p[i]).fold(f64::MIN, f64::max));
            let (a, b) = (k(0), k(2));
            for z in (b.0 - 0.5).max(0.0) as usize..=(b.1.max(0.0) as usize).min(N - 1) {
                for x in (a.0 - 0.5).max(0.0) as usize..=(a.1.max(0.0) as usize).min(N - 1) {
                    let (u, v) = (x as f64 + 0.5 - p[0][0], z as f64 + 0.5 - p[0][2]);
                    let s = (u * (p[2][2] - p[0][2]) - v * (p[2][0] - p[0][0])) / f;
                    let t = (v * (p[1][0] - p[0][0]) - u * (p[1][2] - p[0][2])) / f;
                    if s >= -1e-6 && t >= -1e-6 && s + t <= 1.0 + 1e-6 {
                        let y = (p[0][1] + s * (p[1][1] - p[0][1]) + t * (p[2][1] - p[0][1])) as f32;
                        let q = &mut oben[z * N + x];
                        if y > q.0 {
                            *q = (y, was);
                        }
                    }
                }
            }
        }
    };
    for n in 0..25 {
        if let Some(f) = schuttnetz::netz(w, &e, (floor_i(m[0] as f32 / 32.0) - 2 + n % 5, floor_i(m[1] as f32 / 32.0) - 2 + n / 5), 2) {
            for (_, netz) in f.teile.iter().filter(|t| t.0.0 != schuttstoffe::KANTE.0 || t.0.1 <= schuttstoffe::KANTE.1) {
                hin(netz, f.um, 1, &|_| false);
            }
        }
    }
    let e0 = w.ecke(0, 0);
    let km = |q: f64, o: f64| floor_i(((q - o) / KACHEL) as f32);
    for kz in km(ecke[1], e0[1])..=km(ecke[1] + 96.0, e0[1]) {
        for kx in km(ecke[0], e0[0])..=km(ecke[0] + 96.0, e0[0]) {
            let netze = w.bauen(kx, kz, true);
            let mut weg: alloc::collections::BTreeMap<crate::bild_land::Stoff, Vec<(u32, u32)>> = Default::default();
            for n in 0..64 {
                let n = (kx * 8 + n % 8, kz * 8 + n / 8);
                let a = KACHEL / 8.0;
                let o = [e0[0] + n.0 as f64 * a, e0[1] + n.1 as f64 * a];
                if e.krater_in([o[0] - 14.0, o[1] - 14.0, o[0] + a + 14.0, o[1] + a + 14.0]).is_empty() {
                    continue;
                }
                let s = krater_land::schnitt(w, &e, &netze, n, &[], false);
                for (stoff, v) in s.weg.iter() {
                    weg.entry(*stoff).or_default().extend(v.iter().copied());
                }
                for (_, netz) in &s.teile {
                    hin(netz, s.um, 2, &|_| false);
                }
            }
            for (stoff, _, netz) in netze.1.iter().filter(|t| t.1 == Wann::Nah) {
                let v = weg.get(stoff);
                hin(netz, netze.0, 3, &|i| v.is_some_and(|v| v.iter().any(|q| (q.0 / 3..(q.0 + q.1) / 3).contains(&(i as u32)))));
            }
        }
    }
    // ---- against the terrain: whole metres, the lower of a square's two ways to be two triangles
    let boden = |i: i32, k: i32| e.boden(0, i as f64, k as f64, game2_core::munster::fern(Some(land), i as f64, k as f64));
    let mut h = alloc::vec![0.0f64; 97 * 97];
    for (q, h) in h.iter_mut().enumerate() {
        *h = boden(ecke[0] as i32 + q as i32 % 97, ecke[1] as i32 + q as i32 / 97);
    }
    let hoefe = Hoefe::neu(w, [ecke[0] - 4.0, ecke[1] - 4.0, ecke[0] + 100.0, ecke[1] + 100.0]);
    let (mut unruhig, mut nackt) = (0usize, 0usize);
    let mut stellen: alloc::collections::BTreeMap<&str, (usize, String)> = Default::default();
    for q in 0..N * N {
        let (x, y) = (ecke[0] + ((q % N) as f64 + 0.5) * 0.25, ecke[1] + ((q / N) as f64 + 0.5) * 0.25);
        let p = |a: i32, b: i32| e.punkt(floor_i(x as f32) + a, floor_i(y as f32) + b);
        let nah = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|d| p(d.0, d.1));
        // (a crater's: no rubble there, no building; where its earth runs out, less than two fingers thick, the ground may show)
        if e.hub(x, y).abs() < 0.04 || nah.iter().any(|p| p.schutt > 0 || !matches!(p.was(), crate::bild_land::erde::Was::Frei | crate::bild_land::erde::Was::Leer)) || !nah.iter().any(|p| p.a.abs() > 12) || haus_an(land, x, y, 0.6).is_some() {
            continue;
        }
        // (a yard that was only lifted stays the land's own map: krater_land::hof)
        if e.hub(x, y) > 0.0 && krater_land::weg(land.0, x, y).is_none() && krater_land::decke(w, x, y, &hoefe).is_some() {
            continue;
        }
        unruhig += 1;
        let (i, k) = (q % N / 4, q / N / 4);
        let (u, v) = ((q % N % 4) as f64 * 0.25 + 0.125, (q / N % 4) as f64 * 0.25 + 0.125);
        let [a, b, d, f] = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|d| h[(k + d.1) * 97 + i + d.0]);
        let eins = if u > v { a + u * (b - a) + v * (f - b) } else { a + v * (d - a) + u * (f - d) };
        let zwei = if u + v < 1.0 { a + u * (b - a) + v * (d - a) } else { f + (1.0 - u) * (d - f) + (1.0 - v) * (b - f) };
        let gel = eins.min(zwei) as f32;
        let o = oben[q];
        if gel > o.0 + 0.004 {
            nackt += 1;
            let grund = match (o.1, krater_land::decke(w, x, y, &hoefe).is_some()) {
                (0, true) => "Belag, nichts da", (0, false) => "Erde, nichts da",
                (1, true) => "Belag, das Netz zu tief", (1, false) => "Erde, das Netz zu tief",
                (2, _) => "der Flicken zu tief", _ => "die Straße zu tief" };
            let s = stellen.entry(grund).or_default();
            s.0 += 1;
            if s.0 % 97 == 1 && s.1.len() < 240 {
                s.1 += &format!(" [{x:.1} {y:.1}: {:.2} über {:.2}, Schicht {:.2} von {:?}]", gel, if o.1 == 0 { 0.0 } else { o.0 }, e.hub(x, y), nah.map(|p| p.a));
            }
        }
    }
    for (was, (n, wo)) in &stellen {
        c.note(&format!("  {was}: {n} Zellen,{wo}"));
    }
    c.note(&format!("Um die Krater sieht man auf {nackt} von {unruhig} Zellen (25 cm) das bloße Gelände"));
    c.check(unruhig > 2000 && nackt * 100 <= unruhig, || format!("um die Krater schaut auf {nackt} von {unruhig} Zellen das Gelände durch"));
}

/// what hits a house's front so that it comes down before it: where (over its middle `m`), one after the other
pub fn frontschlag(t: &landstrich::typen::Trakt, m: Vec3, n: u32) -> Vec3 {
    let vorn = Vec3::new(t.hin.0 as f64, 0.0, t.hin.1 as f64);
    let quer = Vec3::new(-vorn.z, 0.0, vorn.x);
    m + vorn * (0.5 * t.tief as f64 - 0.2) + quer * ((n % 7) as f64 / 6.0 - 0.5) * 0.8 * t.breit as f64 + Vec3::new(0.0, 0.8 + 1.3 * (n / 7) as f64, 0.0)
}

/// the highest or the deepest place along a way of 24 m
fn auf_dem_weg(z: &Zerstoerung, mitte: Vec3, d: Vec3) -> f64 {
    (-12..=12).map(|k| { let p = mitte + d * k as f64; z.auflage.an(p.x, p.z) }).fold(0.0f64, |a, b| if b.abs() > a.abs() { b } else { a })
}

/// a stretch of a main road where a bomb digs a hole one drives through: a place, which way it goes
fn freie_strasse(land: Land) -> Option<(Vec3, Vec3)> {
    use game2_core::land_boden::fest;
    let l = land.0;
    l.netz.strassen.iter().filter(|s| s.klasse == landstrich::netz::Klasse::Haupt && s.punkte.len() > 60).flat_map(|s| (10..s.punkte.len() - 10).step_by(20).map(|k| (s.punkte[k], s.punkte[k + 3]))).map(|(p, q)| {
        (Vec3::new(p.0 as f64, 0.0, p.1 as f64), Vec3::new((q.0 - p.0) as f64, 0.0, (q.1 - p.1) as f64).normalize_or_zero())
    }).find(|(p, d)| {
        let an = |a: f64| *p + *d * a;
        let hoch = |a: f64| { let o = an(a); fest(land, o.x, o.z) };
        // (straight on, even, no bridge, no house, no water, nothing roofed)
        let eben = (3..=66).all(|a| {
            let o = an(a as f64);
            // (uphill a light car does not come out of a hole of a metre and a half)
            (hoch(a as f64) - hoch(a as f64 - 1.0)).abs() < 0.03 && l.wege.an(o.x as f32, o.z as f32).is_some() && !l.wasser.nass(o.x as f32, o.z as f32, 4.0) && l.dach(o.x as f32, o.z as f32) == 0.0
        });
        eben && !game2_core::land_boden::auf_karte(p.x, p.z) && {
            let (mut z, m) = (Zerstoerung::default(), an(25.0));
            graben(&mut z, land, m.x, m.z, 45.0, 3000);
            auf_dem_weg(&z, m, *d) < -0.6
        }
    })
}

/// a house of three storeys and more with a free way along its front, on which its rubble comes to lie: its wing, its middle
fn freie_front(land: Land) -> Option<(landstrich::typen::Trakt, Vec3)> {
    use game2_core::land_boden::fest;
    let l = land.0;
    for o in l.orte.iter().filter(|o| matches!(o.art, landstrich::orte::OrtArt::Dorf | landstrich::orte::OrtArt::Stadt)) {
        let b = &o.bestand;
        for h in &b.haeuser {
            let t = b.teile(h)[0];
            if t.geschosse < 3 || t.breit < 9.0 || t.tief < 7.0 || t.ab > 0.05 {
                continue;
            }
            let m = Vec3::new((o.x + t.x) as f64, 0.0, (o.z + t.z) as f64);
            let y = fest(land, m.x, m.z);
            let an = |v: f32, q: f32| (t.x + t.hin.0 * (0.5 * t.tief + v) - t.hin.1 * q, t.z + t.hin.1 * (0.5 * t.tief + v) + t.hin.0 * q);
            let frei = (-26..=24).all(|q| [0.8f32, 2.4, 4.4].iter().all(|v| {
                let p = an(*v, q as f32);
                let (x, z) = (o.x + p.0, o.z + p.1);
                l.dach(x, z) == 0.0 && l.kronen(x, z) == 0.0 && !l.wasser.nass(x, z, 1.0) && (fest(land, x as f64, z as f64) - y).abs() < 0.8
            }));
            if !frei {
                continue;
            }
            // (nothing stands there: trees, lamps, cars, fences)
            let im_weg = |p: (f32, f32)| { let d = (p.0 - t.x, p.1 - t.z); let (v, q) = (d.0 * t.hin.0 + d.1 * t.hin.1 - 0.5 * t.tief, -d.0 * t.hin.1 + d.1 * t.hin.0); (-0.5..6.0).contains(&v) && (-28.0..26.0).contains(&q) };
            let zaun = b.zaeune.iter().any(|z| z.punkte.windows(2).any(|w| (0..=20).any(|k| { let f = k as f32 / 20.0; im_weg((w[0].0 + (w[1].0 - w[0].0) * f, w[0].1 + (w[1].1 - w[0].1) * f)) })));
            if zaun || b.dinge.iter().any(|d| im_weg((d.x, d.z))) || b.baeume.iter().any(|d| im_weg((d.x, d.z))) {
                continue;
            }
            // (not every one sheds its front: so shot at without the game first)
            let m = Vec3::new(m.x, y, m.z);
            let vorn = Vec3::new(t.hin.0 as f64, 0.0, t.hin.1 as f64);
            let mut z = Zerstoerung::default();
            for n in 0..42 {
                z.treffer(land, frontschlag(&t, m, n), vorn, 20.0, 0.0, 3000 + n);
                for _ in 0..40 {
                    let takt = z.takt();
                    z.tick(land, takt + 1);
                }
            }
            for _ in 0..300 {
                let takt = z.takt();
                z.tick(land, takt + 1);
            }
            if auf_dem_weg(&z, m + vorn * (0.5 * t.tief as f64 + 2.2), Vec3::new(-vorn.z, 0.0, vorn.x)) > 0.5 {
                return Some((t, m));
            }
        }
    }
    None
}

/// a car and a tank over the heap before a ruined house, through a bomb's hole in a street
fn drueber(c: &mut Ctx, g: &Arc<game2_core::munster::Gelaende>, land: Land) -> Result<(), String> {
    use crate::t_land_boden::{boden, gier, spiel, wo};
    use game2_core::bauart::Art;
    use game2_core::land_boden::fest;
    use game2_core::spiel::{Eingabe, Spiel};
    const NICHTS: Eingabe = crate::t_jet::NICHTS;
    let strasse = freie_strasse(land).ok_or("keine Straße für einen Krater")?;
    let (t, m) = freie_front(land).ok_or("kein Haus, dessen Schutt auf einen freien Weg fällt")?;
    let vorn = Vec3::new(t.hin.0 as f64, 0.0, t.hin.1 as f64);
    let quer = Vec3::new(-vorn.z, 0.0, vorn.x);
    for (name, art) in [("Geländewagen", Art::Jeep), ("Kampfpanzer", Art::Leopard)] {
        for schutt in [true, false] {
            // (along the front, where its rubble came down; along the street over the hole)
            let (mitte, d) = if schutt { (m + vorn * (0.5 * t.tief as f64 + 2.2), quer) } else { (strasse.0 + strasse.1 * 25.0, strasse.1) };
            let von = mitte - d * 22.0;
            let nach = mitte + d * 40.0;
            let mut s = spiel(g, &[(art, von.x, von.z, gier(von, [nach.x, nach.z]))])?;
            for n in 0..if schutt { 42 } else { 1 } {
                let Spiel { sim, karte, .. } = &mut s;
                let k = karte.as_mut().and_then(|k| k.land_boden.as_mut()).ok_or("kein Boden")?;
                let o = if schutt { frontschlag(&t, m, n) } else { mitte };
                let y = if schutt { o.y } else { fest(land, o.x, o.z) + 0.1 };
                k.treffer(sim, Vec3::new(o.x, y, o.z), if schutt { vorn } else { Vec3::Y }, if schutt { 20.0 } else { 45.0 }, 3000 + n, true);
                crate::t_land_boden::lauf(&mut s, if schutt { 40 } else { 0 }, &Eingabe { bremse: true, ..NICHTS });
            }
            crate::t_land_boden::lauf(&mut s, 300, &Eingabe { bremse: true, ..NICHTS });
            let hoechste = auf_dem_weg(&boden(&mut s).zerstoerung, mitte, d);
            let anfang = wo(&s, 0);
            let (mut steht, mut laengste, mut schwebt) = (0u32, 0u32, 0.0f64);
            let ruhe = anfang.y - boden(&mut s).hoehe(anfang.x, anfang.z);
            // (a light car may rest with its belly on the edge of a hole as deep as its wheels are high: then out the way it came in)
            let (mut takte, mut heraus) = (0, false);
            for n in 0..60 * 30 {
                let p = wo(&s, 0);
                // (it steers for the line it began on)
                let ab = (p - mitte).dot(Vec3::new(-d.z, 0.0, d.x));
                let v = s.sim.velocity(crate::t_land_boden::panzer(&s, 0).koerper).map_or(0.0, |v| v.0.length());
                let blick = crate::t_land_boden::panzer(&s, 0).lage(&s.sim).rot.rotate(Vec3::new(0.0, 0.0, -1.0));
                let schief = blick.dot(Vec3::new(-d.z, 0.0, d.x)) * if blick.dot(d) < 0.0 { -1.0 } else { 1.0 };
                heraus |= art == Art::Jeep && !schutt && steht > 90;
                let vor = if heraus { -1.0 } else { 1.0 };
                s.tick(&Eingabe { vor: if v < 5.0 { vor } else { 0.0 }, seite: if heraus { 0.0 } else { (-0.25 * ab - 2.0 * schief).clamp(-1.0, 1.0) }, ..NICHTS });
                steht = if v < 0.25 && n > 120 { steht + 1 } else { 0 };
                laengste = laengste.max(steht);
                schwebt = schwebt.max(p.y - boden(&mut s).hoehe(p.x, p.z) - ruhe);
                takte = n;
                if (p - mitte).dot(d).abs() > if heraus { 9.0 } else { 16.0 } && ((p - mitte).dot(d) > 0.0) != heraus {
                    break;
                }
            }
            let weit = (wo(&s, 0) - mitte).dot(d);
            let was = if schutt { "Schuttkegel" } else { "Krater" };
            c.note(&format!("{name}, {was} ({hoechste:+.2} m): in {:.1} s {}, längster Halt {:.1} s, höchstens {:.2} m über dem Boden als in Ruhe", takte as f64 / 60.0, if heraus { "hinein, mit dem Bauch auf dem Rand, rückwärts wieder heraus" } else { "hinüber" }, laengste as f64 / 60.0, schwebt));
            c.check(if schutt { hoechste > 0.35 } else { hoechste < -0.6 }, || format!("{name}: kein {was} im Weg ({hoechste:+.2} m)"));
            // (where it stopped: beside its line, its nose up or down, the ground before and behind it, what stands there)
            let p = wo(&s, 0);
            let blick = crate::t_land_boden::panzer(&s, 0).lage(&s.sim).rot.rotate(Vec3::new(0.0, 0.0, -1.0));
            let boden_an: Vec<String> = { let b = boden(&mut s); (-4..=6).map(|k| { let q = p + d * k as f64; format!("{:.2}", b.hoehe(q.x, q.z) - fest(land, mitte.x, mitte.z)) }).collect() };
            c.check(if heraus { weit < -9.0 } else { weit > 16.0 }, || format!("{name} bleibt am {was} hängen: {weit:.1} m, längster Halt {:.1} s, {:.1} m neben der Linie bei {:.1} {:.1}, Nase {:.2}, {blick:?} zu {d:?}, Boden von -4 bis 6 m {}", laengste as f64 / 60.0, (p - mitte).dot(Vec3::new(-d.z, 0.0, d.x)), p.x, p.z, blick.y, boden_an.join(" ")));
            c.check(schwebt < 1.6, || format!("{name} fliegt über den {was}: {schwebt:.2} m"));
        }
    }
    Ok(())
}

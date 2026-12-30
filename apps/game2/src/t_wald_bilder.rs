// t_wald_bilder -- the region's woods and fields in pictures: game2 --landstrich-bilder DIR --landstrich SEED --wald [--nur NAME,..] [--leicht]
// [--blick NAME:x,z,height,x,z,height[,fov];..]     (heights over the ground)
//
//   wald_..      inside: spruces, beeches, oaks, pines, a bog's wood, alders, a thicket; along a forest road, a clearing with its hut, a wood's edge
//   feld_..      maize, rape, wheat and the others from a man's height and from a rotor's; an avenue, a hedge, an orchard
//   offen_..     heath, bog, a stream, the tree line
//   heide_oben_.. the heath from 8 to 90 m above it, heide_zug_..  a camera 20 m over it that goes on by 1.5 m a picture: nothing on it may change its size
//   ort_..       a village, a town: from the air, their parks and graveyards
//   luft_..      from 30, 60, 150, 200, 800, 3000 m
//   .._gegen, .._mit   a wood's edge and woods from the air against the sun and with it
//   --messen     what the GPU needs for each, pass by pass (im_bild.rs)
//   --farben     nothing else: each kind of wood from 2.7 km away (high, low; the sun behind, ahead) with its trees and as the map has it by itself; how much lighter the one is (linear)
//   fahrt, flug  along a forest road at 25 m/s, over the land at 230 m/s: the frames one by one (only when --nur names them)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use landstrich::baeume::{bestand, Alter, Bestand};
use landstrich::orte::{Einzelart, OrtArt};
use landstrich::typen::{Baumart, Decke, Frucht, Grund, Klasse};
use physics::math::{sincos, sqrt};
use physics::Vec3;

use crate::bilder::{ansicht, aufloesung, speichern, Studio};
use crate::out;
use crate::szene::Wetter;
use crate::t_jet_bilder::{zeit, Foto};

pub fn lauf(dir: &str) -> Result<u32, String> {
    let nur: Option<Vec<String>> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect());
    let (w, h) = aufloesung();
    let t0 = plat::time_us();
    let mut st = Studio::munster(w, h)?;
    st.sz.bild.wetter = crate::arg("--wetter").and_then(|s| Wetter::aus(&s)).unwrap_or(Wetter::Klar);
    let g = st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("keine Karte")?;
    let l = g.land.ok_or("--landstrich fehlt")?.0;
    out(&format!("  bereit nach {:.1} s\n", (plat::time_us() - t0) as f64 / 1e6));
    let mut f = Foto { dir, nur: nur.as_deref(), w, h, fehler: 0 };
    let hoch = |x: f64, z: f64, y: f64| Vec3::new(x, g.hoehe(x, z) + y, z);
    if crate::flag("--farben") {
        return farben(&mut st, &g, l, dir, (w, h));
    }
    // ---- the places: the first of a row of thrown ones that is as it should be
    let wurf = |n: u64, k: u64| game2_core::munster::wurf(n as i64, 40 + k as i64, 4711);
    let finden = |pruefen: &dyn Fn(f32, f32) -> bool| -> Option<(f64, f64)> { (0..400_000u64).map(|n| (-4000.0 + 96_000.0 * wurf(n, 0), -28_000.0 + 56_000.0 * wurf(n, 1))).find(|p| (p.0 - game2_core::flugplatz::platz(p.0)).abs().max(p.1.abs()) > 4000.0 && pruefen(p.0 as f32, p.1 as f32)) };
    let mitten = |x: f32, z: f32, wie: &dyn Fn(&Bestand) -> bool| {
        let d = l.fluren.decke(x, z);
        if !d.wald() || l.netz.nah(x, z, 0.0) < 25.0 {
            return false;
        }
        let b = bestand(l, x, z, d);
        let (dx, dz) = (x - b.mitte.0, z - b.mitte.1);
        dx * dx + dz * dz < 900.0 && wie(&b) && l.feld.neigung(x, z, 30.0) < 0.12
    };
    let orte: Vec<(&str, Option<(f64, f64)>)> = {
        use landstrich::lichtungen::Lichtart as L;
        use Baumart as B;
        let licht = |a: L| l.fluren.lichtungen.iter().find(|q| q.art == a && q.r > 38.0 && q.r < 60.0).map(|q| (q.mitte.0 as f64, q.mitte.1 as f64));
        let b = |a: B, alter: Alter| finden(&|x, z| mitten(x, z, &|b| b.arten[0].0 == a && b.arten[0].1 > 0.6 && b.alter == alter));
        let feld = |fr: Frucht| finden(&|x, z| matches!(l.fluren.decke(x, z), Decke::Feld | Decke::Wiese) && l.fluren.feld(x, z).is_some_and(|f| f.frucht == fr && landstrich::geo::flaeche(l.fluren.ecken(f)).abs() > 12_000.0) && l.netz.nah(x, z, 0.0) > 20.0);
        alloc::vec![
            ("wald_fichten", b(B::Fichte, Alter::Baumholz)),
            ("wald_stangen", b(B::Fichte, Alter::Stangen)),
            ("wald_dickung", b(B::Fichte, Alter::Dickung)),
            ("wald_buchen", b(B::Buche, Alter::Altholz)),
            ("wald_eichen", b(B::Eiche, Alter::Altholz)),
            ("wald_kiefern", b(B::Kiefer, Alter::Baumholz)),
            ("wald_laerchen", b(B::Laerche, Alter::Baumholz)),
            ("wald_moor", finden(&|x, z| mitten(x, z, &|b| b.boden == landstrich::baeume::Waldboden::Bruch && b.arten[0].0 != B::Erle && b.alter >= Alter::Baumholz))),
            ("wald_erlen", b(B::Erle, Alter::Baumholz)),
            ("wald_misch", finden(&|x, z| mitten(x, z, &|b| b.arten[0].0.nadel() != b.arten[1].0.nadel() && b.arten[1].1 > 0.3 && b.alter == Alter::Altholz))),
            ("wald_wind", licht(L::Windwurf)),
            ("licht_wiese", licht(L::Wildwiese)),
            ("licht_kuppe", licht(L::Kuppe)),
            ("licht_moorauge", licht(L::Moorauge)),
            ("licht_schlag", licht(L::Kahlschlag)),
            ("licht_kultur", licht(L::Kultur)),
            ("feld_mais", feld(Frucht::Mais)),
            ("feld_raps", feld(Frucht::Raps)),
            ("feld_weizen", feld(Frucht::Weizen)),
            ("feld_sonnenblumen", feld(Frucht::Sonnenblumen)),
            ("feld_kartoffeln", feld(Frucht::Kartoffeln)),
            ("feld_rueben", feld(Frucht::Rueben)),
            ("feld_stoppel", feld(Frucht::Stoppel)),
            ("feld_heu", feld(Frucht::Heu)),
            ("feld_weide", feld(Frucht::Weide)),
            ("feld_wiese", feld(Frucht::Wiese)),
            ("feld_kohl", feld(Frucht::Kohl)),
            ("feld_acker", feld(Frucht::Acker)),
            ("feld_obst", feld(Frucht::Obstwiese)),
            ("offen_heide", finden(&|x, z| l.fluren.decke(x, z) == Decke::Heide && l.fluren.decke(x + 60.0, z) == Decke::Heide)),
            ("offen_moor", finden(&|x, z| l.fluren.decke(x, z) == Decke::Moor && l.fluren.decke(x + 60.0, z) == Decke::Moor)),
            ("offen_schlag", finden(&|x, z| l.fluren.decke(x, z) == Decke::Kahlschlag && l.fluren.decke(x + 40.0, z) == Decke::Kahlschlag)),
            ("offen_baumgrenze", finden(&|x, z| (1250.0..1420.0).contains(&l.feld.spline(x, z)))),
            ("offen_fels", finden(&|x, z| l.fluren.decke(x, z) == Decke::Fels && l.fluren.decke(x + 50.0, z) == Decke::Fels)),
        ]
    };
    // (each looks where it goes on longest as it is there, not into the sun)
    let blick = |x: f64, z: f64| {
        let d = l.fluren.decke(x as f32, z as f32);
        let fr = l.fluren.feld(x as f32, z as f32).map(|f| f.erster);
        let weit = |w: f64| { let (s, c) = sincos(w); (1..30).take_while(|i| { let (p, q) = ((x + 6.0 * *i as f64 * c) as f32, (z + 6.0 * *i as f64 * s) as f32); l.fluren.decke(p, q) == d && l.fluren.feld(p, q).map(|f| f.erster) == fr }).count() };
        (0..12).map(|i| -2.4 + i as f64 * 0.28).max_by_key(|w| weit(*w)).unwrap_or(0.0)
    };
    for (name, ort) in &orte {
        let Some((x, z)) = *ort else {
            if f.will(name) {
                out(&format!("  {name}: das gibt es in diesem Land nicht\n"));
            }
            continue;
        };
        // (not with one's head in a bush: beside it, and with some room ahead)
        let w0 = blick(x, z);
        let (x, z, w0) = (0..400).map(|i| { let ((s, c), r) = (sincos(i as f64 * 2.4), 0.9 * sqrt(i as f64)); (x + r * c, z + r * s, w0 + 0.12 * (i % 5) as f64 - 0.24) }).find(|(x, z, w)| {
            let (s, c) = sincos(*w);
            let mut zu = false;
            landstrich::baeume::im_kasten(l, [*x as f32 - 11.0, *z as f32 - 11.0, *x as f32 + 11.0, *z as f32 + 11.0], &mut |b| {
                let (p, q) = (b.x as f64 - x, b.z as f64 - z);
                let (vor, quer) = (p * c + q * s, (q * c - p * s).abs());
                let breit = 0.30 * b.hoch as f64 * if b.wuchs == landstrich::baeume::Wuchs::Bestand { 0.0 } else { 1.0 };
                zu |= vor > -1.0 - breit && vor < 6.0 + breit && quer < 0.8 + breit;
            });
            !zu
        }).unwrap_or((x, z, w0));
        let (s, c) = sincos(w0);
        let auge = if name.starts_with("feld") { 1.75 } else { 1.8 };
        zeigen(&mut st, &mut f, name, hoch(x, z, auge), hoch(x + 40.0 * c, z + 40.0 * s, if name.starts_with("feld") { 0.4 } else { 4.5 }), 62.0)?;
        if name.starts_with("feld") {
            zeigen(&mut st, &mut f, &format!("oben_{name}"), hoch(x - 60.0 * c, z - 60.0 * s, 26.0), hoch(x + 40.0 * c, z + 40.0 * s, 0.0), 60.0)?;
        }
    }
    // ---- along a forest road, a wood's edge from the field, a clearing with its hut
    let weg = l.netz.stuecke.iter().filter(|t| t.klasse == Klasse::Waldweg && !t.bruecke && !t.tunnel).find(|t| {
        let (dx, dz) = (t.b.0 - t.a.0, t.b.1 - t.a.1);
        (0..14).all(|i| l.fluren.decke(t.a.0 + dx * i as f32 * 0.8, t.a.1 + dz * i as f32 * 0.8).wald()) && mitten(t.a.0 + 40.0, t.a.1, &|b| b.alter >= Alter::Baumholz) && landstrich::math::sqrt(dx * dx + dz * dz) > 6.0
    });
    if let Some(t) = weg.or(l.netz.stuecke.iter().filter(|t| t.klasse == Klasse::Waldweg).find(|t| l.fluren.decke(t.a.0, t.a.1).wald() && l.fluren.decke(t.b.0, t.b.1).wald())) {
        let (a, b) = (t.a, t.b);
        zeigen(&mut st, &mut f, "wald_weg", hoch(a.0 as f64, a.1 as f64, 1.9), hoch(b.0 as f64, b.1 as f64, 1.6), 62.0)?;
    }
    // (from an open field straight towards it: t_baumfilm.rs finds the same place for its film)
    if let Some((von, hin, rand)) = [560.0, 420.0, 320.0].into_iter().find_map(|w| crate::t_baumfilm::anfang(l, w)) {
        let ab = |d: f64, quer: f64, y: f64| hoch(rand[0] - d * hin[0] - quer * hin[1], rand[1] - d * hin[1] + quer * hin[0], y);
        zeigen(&mut st, &mut f, "wald_rand", ab(34.0, 0.0, 1.8), ab(-10.0, 14.0, 6.5), 62.0)?;
        zeigen(&mut st, &mut f, "wald_rand_weit", ab(150.0, 0.0, 2.2), ab(-10.0, 30.0, 8.0), 55.0)?;
        zeigen(&mut st, &mut f, "wald_rand_fern", hoch(von[0], von[1], 4.0), ab(-10.0, 0.0, 9.0), 50.0)?;
        zeigen(&mut st, &mut f, "wald_rand_oben", ab(120.0, -40.0, 45.0), ab(-80.0, 40.0, 5.0), 60.0)?;
    }
    if let Some(o) = l.orte.iter().filter(|o| matches!(o.einzel, Some(Einzelart::Jagdhuette | Einzelart::Forsthaus))).find(|o| (0..8).all(|i| { let (s, c) = sincos(i as f64 * 0.785); l.fluren.decke(o.x + 70.0 * c as f32, o.z + 70.0 * s as f32).wald() })) {
        zeigen(&mut st, &mut f, "wald_huette", hoch(o.x as f64 - 26.0, o.z as f64 + 20.0, 2.0), hoch(o.x as f64, o.z as f64, 3.0), 65.0)?;
    }
    // ---- an avenue, hedges
    let baum_an = |t: &landstrich::netz::Stueck| {
        let mut n = 0;
        let m = ((t.a.0 + t.b.0) * 0.5, (t.a.1 + t.b.1) * 0.5);
        landstrich::baeume::im_kasten(l, [m.0 - 60.0, m.1 - 60.0, m.0 + 60.0, m.1 + 60.0], &mut |b| n += i32::from(b.hoch > 8.0));
        n
    };
    if let Some(t) = l.netz.stuecke.iter().step_by(37).filter(|t| matches!(t.klasse, Klasse::Haupt | Klasse::Neben) && !t.bruecke && !l.fluren.decke(t.a.0 + 40.0, t.a.1).wald() && !l.fluren.decke(t.a.0 - 40.0, t.a.1).wald()).find(|t| baum_an(t) > 15) {
        let d = [(t.b.0 - t.a.0) as f64, (t.b.1 - t.a.1) as f64];
        let n = sqrt(d[0] * d[0] + d[1] * d[1]);
        zeigen(&mut st, &mut f, "feld_allee", hoch(t.a.0 as f64, t.a.1 as f64, 1.9), hoch(t.a.0 as f64 + 40.0 * d[0] / n, t.a.1 as f64 + 40.0 * d[1] / n, 3.0), 60.0)?;
        zeigen(&mut st, &mut f, "feld_allee_luft", hoch(t.a.0 as f64 - 120.0, t.a.1 as f64 + 160.0, 70.0), hoch(t.a.0 as f64, t.a.1 as f64, 0.0), 60.0)?;
    }
    // ---- against the light: a wood's edge, the same from the other side, woods from the air
    let sonne = crate::luft::licht(crate::luft::Ort::Land, crate::luft::Tageszeit::Morgen, crate::luft::Wetter::Klar).sonne;
    let n = sqrt(sonne[0] * sonne[0] + sonne[2] * sonne[2]).max(1e-6);
    let (sx, sz) = (sonne[0] / n, sonne[2] / n);
    for (name, v) in [("gegen", 1.0f64), ("mit", -1.0)] {
        let an = |x: f32, z: f32, d: f64, q: f64| l.fluren.decke((x as f64 + v * (d * sx - q * sz)) as f32, (z as f64 + v * (d * sz + q * sx)) as f32);
        let Some((x, z)) = finden(&|x, z| (0..9).all(|i| !an(x, z, 7.0 * i as f64 - 6.0, 0.0).wald()) && [(70.0, 0.0), (80.0, 25.0), (80.0, -25.0), (120.0, 0.0), (150.0, 40.0)].iter().all(|q| an(x, z, q.0, q.1).wald()) && l.netz.nah(x, z, 0.0) > 12.0 && l.fluren.decke(x, z) != Decke::Ort && l.fluren.feld(x, z).is_none_or(|f| !matches!(f.frucht, Frucht::Mais | Frucht::Sonnenblumen | Frucht::Hopfen | Frucht::Roggen | Frucht::Wein)) && {
            let (p, q) = ((x as f64 + v * 80.0 * sx) as f32, (z as f64 + v * 80.0 * sz) as f32);
            bestand(l, p, q, l.fluren.decke(p, q)).hoch > 16.0
        }) else { continue };
        zeigen(&mut st, &mut f, &format!("wald_{name}"), hoch(x, z, 1.9), hoch(x + v * 70.0 * sx, z + v * 70.0 * sz, 8.0), 62.0)?;
        zeigen(&mut st, &mut f, &format!("luft_{name}"), hoch(x - v * 300.0 * sx, z - v * 300.0 * sz, 160.0), hoch(x + v * 300.0 * sx, z + v * 300.0 * sz, 0.0), 60.0)?;
        zeigen(&mut st, &mut f, &format!("luft_{name}_weit"), hoch(x - v * 2500.0 * sx, z - v * 2500.0 * sz, 700.0), hoch(x + v * 2500.0 * sx, z + v * 2500.0 * sz, 0.0), 60.0)?;
    }
    // ---- a parish with hedges; places with their gardens, streets, parks
    if let Some((x, z)) = finden(&|x, z| (0..9).all(|i| { let p = (x + ((i % 3) - 1) as f32 * 260.0, z + ((i / 3) - 1) as f32 * 260.0); matches!(l.fluren.decke(p.0, p.1), Decke::Feld | Decke::Wiese) && landstrich::flur::hecken(&l.landschaft, l.salz, p.0, p.1) > 0.5 })) {
        zeigen(&mut st, &mut f, "feld_hecken", hoch(x - 60.0, z + 330.0, 55.0), hoch(x, z, 0.0), 60.0)?;
    }
    for (name, art) in [("ort_dorf", OrtArt::Dorf), ("ort_stadt", OrtArt::Stadt)] {
        let Some(o) = l.orte.iter().filter(|o| o.art == art && o.einzel.is_none()).max_by_key(|o| (o.bestand.baeume.len().min(4000), o.bestand.haeuser.len())) else { continue };
        let (x, z) = (o.x as f64, o.z as f64);
        let r = (o.radius as f64).max(120.0);
        zeigen(&mut st, &mut f, &format!("{name}_luft"), hoch(x - 0.7 * r, z + 0.9 * r, 0.42 * r + 20.0), hoch(x, z, 0.0), 60.0)?;
        zeigen(&mut st, &mut f, &format!("{name}_oben"), hoch(x - 200.0, z + 1.6 * r, 1.3 * r + 200.0), hoch(x, z, 0.0), 60.0)?;
        // (its largest park, its graveyard)
        for (was, grund) in [("park", Grund::Park), ("friedhof", Grund::Friedhof)] {
            let fl = |p: &[landstrich::typen::P]| landstrich::geo::flaeche(p).abs();
            let Some(p) = o.bestand.flaechen.iter().filter(|g| g.art == grund).max_by(|a, b| fl(&a.ecken).total_cmp(&fl(&b.ecken))) else { continue };
            let n = p.ecken.len() as f32;
            let m = p.ecken.iter().fold((0.0, 0.0), |s, q| (s.0 + q.0 / n, s.1 + q.1 / n));
            let (x, z) = ((o.x + m.0) as f64, (o.z + m.1) as f64);
            zeigen(&mut st, &mut f, &format!("{name}_{was}"), hoch(x - 45.0, z + 60.0, 26.0), hoch(x, z, 2.0), 60.0)?;
        }
    }
    // ---- from the air: where wood and field meet
    if let Some((x, z)) = finden(&|x, z| {
        let mut n = [0; 2];
        for i in 0..64 {
            let d = l.fluren.decke(x + (i % 8) as f32 * 160.0 - 560.0, z - (i / 8) as f32 * 220.0);
            n[0] += i32::from(d.wald());
            n[1] += i32::from(d == Decke::Feld);
        }
        n[0] > 24 && n[1] > 14
    }) {
        for h in [30.0, 60.0, 150.0, 200.0, 800.0, 3000.0] {
            zeigen(&mut st, &mut f, &format!("luft_{h:04.0}"), hoch(x, z + 300.0 + 0.8 * h, h), hoch(x, z - 300.0 - 0.8 * h, 0.0), 60.0)?;
        }
    }
    // ---- (2026-12-25, the user: seen from above the heath swims and changes its size every few metres) from above, and going on over it
    // (the training area has a patch of it south of its road, whatever the land has)
    let da = orte.iter().find(|o| o.0 == "offen_heide").and_then(|o| o.1).or(Some((-154.0, 328.0)));
    if let Some((x, z)) = da.filter(|_| f.will("heide_oben") || f.will("heide_zug")) {
        out(&format!("  die Heide von oben: bei {x:.1}, {z:.1}\n"));
        for h in [8.0, 20.0, 45.0, 90.0] {
            zeigen(&mut st, &mut f, &format!("heide_oben_{h:02.0}"), hoch(x, z + 0.6 * h, h), hoch(x, z, 0.0), 60.0)?;
        }
        for k in 0..8 {
            let z = z - 1.5 * k as f64;
            zeigen(&mut st, &mut f, &format!("heide_zug_{k}"), hoch(x, z + 16.0, 20.0), hoch(x, z, 0.0), 60.0)?;
        }
    }
    // ---- where one asks for
    if let Some(b) = crate::arg("--blick") {
        for b in b.split(';') {
            let Some((name, z)) = b.split_once(':') else { continue };
            let z: Vec<f64> = z.split(',').filter_map(|v| v.parse().ok()).collect();
            if z.len() >= 6 {
                zeigen(&mut st, &mut f, name, hoch(z[0], z[1], z[2]), hoch(z[3], z[4], z[5]), z.get(6).copied().unwrap_or(60.0))?;
                // (what stands in the way there)
                let (x, y) = (z[3] as f32, z[4] as f32);
                for t in l.staemme([x - 8.0, y - 8.0, x + 8.0, y + 8.0]) {
                    out(&format!("    Stamm bei {:.1}, {:.1}, {:.2} m dick, {:?}; Straße {:.1} m, Pfad {:.1} m\n", t.x, t.z, 2.0 * t.r, t.art, l.netz.nah(t.x, t.z, 0.0), l.fluren.pfad(t.x, t.z)));
                }
            }
        }
    }
    for (name, tempo, ueber) in [("fahrt", 25.0, 2.2), ("flug", 230.0, 180.0)] {
        if nur.as_ref().is_some_and(|n| n.iter().any(|n| n == name)) {
            unterwegs(&mut st, l, &g, dir, name, tempo, ueber, (w, h))?;
        }
    }
    out(&format!("  {}\n", st.sz.land_stand()));
    let (t, n, p) = st.sz.gpu_speicher();
    out(&format!("  auf der Karte: Texturen {:.0} MB, Netze {:.0} MB in Becken von {:.0} MB\n", t as f64 / 1e6, n as f64 / 1e6, p as f64 / 1e6));
    Ok(f.fehler)
}

/// `--farben`
fn farben(st: &mut Studio, g: &game2_core::munster::Gelaende, l: &'static landstrich::Landstrich, dir: &str, (w, h): (u32, u32)) -> Result<u32, String> {
    use crate::bild_land::baeume::horste::KRONEN;
    use crate::bild_land::wald::{dach, waldung::OHNE};
    use core::sync::atomic::Ordering::Relaxed;
    let lin = |v: f64| if v <= 0.04045 { v / 12.92 } else { landstrich::math::powf(((v + 0.055) / 1.055) as f32, 2.4) as f64 };
    st.bild(zeit());
    st.sz.bild.im_panzer = false;
    st.sz.bild.fov = 60.0f64.to_radians();
    let mut fehler = 0;
    // (so far off that the ground is as high as the crowns, ../bild_land/mod.rs, and the pieces are all there)
    for (wie, hoch, weit) in [("hoch_s", 1700.0, 2100.0), ("hoch_n", 1700.0, -2100.0), ("flach_s", 650.0, 2600.0), ("flach_n", 650.0, -2600.0)] {
        for k in KRONEN {
            let gut = |x: f32, z: f32| { let d = l.fluren.decke(x, z); d.wald() && dach::art(&bestand(l, x, z, d)).0 == k };
            let Some((x, z)) = (0..400_000i64).map(|n| (-4000.0 + 96_000.0 * game2_core::munster::wurf(n, 40, 77), -28_000.0 + 56_000.0 * game2_core::munster::wurf(n, 41, 77))).find(|p| (p.0 - game2_core::flugplatz::platz(p.0)).abs() > 5000.0 && (0..25).all(|i| gut(p.0 as f32 + ((i % 5) - 2) as f32 * 32.0, p.1 as f32 + ((i / 5) - 2) as f32 * 32.0))) else {
                out(&format!("  {k:?}: nirgends\n"));
                continue;
            };
            let ziel = Vec3::new(x, g.hoehe(x, z) + 15.0, z);
            let auge = ziel + Vec3::new(0.12 * weit, hoch, weit);
            let mut werte = Vec::new();
            for ohne in [false, true] {
                OHNE.store(ohne, Relaxed);
                st.sz.bild.ansicht = ansicht(auge, ziel);
                let img = st.bild_lesen(30)?;
                // (some 100 m about the place)
                let r = (60.0 / sqrt(hoch * hoch + weit * weit) * 0.866 * h as f64) as usize;
                let (mut s, mut n) = ([0.0f64; 3], 0.0);
                for y in h as usize / 2 - r..h as usize / 2 + r {
                    for x in w as usize / 2 - r..w as usize / 2 + r {
                        let o = (y * w as usize + x) * 4;
                        for q in 0..3 {
                            s[q] += lin(img[o + 2 - q] as f64 / 255.0);
                        }
                        n += 1.0;
                    }
                }
                werte.push(s.map(|v| v / n));
                fehler += u32::from(!speichern(dir, &format!("farbe_{k:?}_{wie}_{}", if ohne { "karte" } else { "baeume" }), &img, w, h));
            }
            let v: [f64; 3] = core::array::from_fn(|q| werte[0][q] / werte[1][q].max(1e-6));
            out(&format!("  {k:?} {wie}: Bäume {:.4} {:.4} {:.4}, Karte {:.4} {:.4} {:.4}: {:.2} {:.2} {:.2}-mal\n", werte[0][0], werte[0][1], werte[0][2], werte[1][0], werte[1][1], werte[1][2], v[0], v[1], v[2]));
        }
    }
    OHNE.store(false, Relaxed);
    Ok(fehler)
}

fn zeigen(st: &mut Studio, f: &mut Foto, name: &str, auge: Vec3, ziel: Vec3, fov: f64) -> Result<(), String> {
    if !f.will(name) {
        return Ok(());
    }
    f.von(st, name, auge, ziel, fov)?;
    out(&format!("    {name}: {:.0}, {:.0}, {:.0} m hoch\n", auge.x, auge.z, auge.y));
    if crate::flag("--messen") {
        st.sz.bild.ansicht = ansicht(auge, ziel);
        st.sz.bild.fov = fov.to_radians();
        let (a, b) = crate::im_bild::messen(st, 6, 24, 0, &mut |_, _| {})?;
        crate::im_bild::bericht(&crate::im_bild::titel(name, &st.sz), &a, &b);
    }
    Ok(())
}

/// the eye moves on; each frame is timed, no faster than sixty a second (the land has as long to come in as in the window)
#[allow(clippy::too_many_arguments)]
fn unterwegs(st: &mut Studio, l: &'static landstrich::Landstrich, g: &game2_core::munster::Gelaende, dir: &str, name: &str, tempo: f64, ueber: f64, (w, h): (u32, u32)) -> Result<(), String> {
    // (along the longest forest road; the flight straight over the most of the woods)
    let linie: Vec<(f64, f64)> = if name == "fahrt" {
        let s = l.netz.strassen.iter().filter(|s| s.klasse == Klasse::Waldweg).max_by_key(|s| s.punkte.iter().filter(|p| l.fluren.decke(p.0, p.1).wald()).count()).ok_or("kein Waldweg")?;
        s.punkte.iter().map(|p| (p.0 as f64, p.1 as f64)).collect()
    } else {
        let z = (0..50).map(|i| -25_000.0 + 1000.0 * i as f64).max_by_key(|z| (0..300).filter(|i| l.fluren.decke(15_000.0 + 50.0 * *i as f32, *z as f32).wald()).count()).unwrap_or(0.0);
        alloc::vec![(15_000.0, z), (30_000.0, z)]
    };
    let stelle = |d: f64| {
        let mut w = 0.0;
        for t in linie.windows(2) {
            let e = sqrt((t[1].0 - t[0].0) * (t[1].0 - t[0].0) + (t[1].1 - t[0].1) * (t[1].1 - t[0].1));
            if w + e >= d {
                let s = (d - w) / e.max(1e-6);
                return (t[0].0 + (t[1].0 - t[0].0) * s, t[0].1 + (t[1].1 - t[0].1) * s);
            }
            w += e;
        }
        linie[linie.len() - 1]
    };
    let bilder = if name == "fahrt" { 60 * 30 } else { 60 * 25 };
    st.bild(zeit());
    st.sz.bild.im_panzer = false;
    st.sz.geduldig = false;
    let mut zeiten: Vec<(u64, u64)> = Vec::new();
    let mut y = f64::NAN;
    for k in 0..bilder {
        let d = tempo * k as f64 / 60.0;
        let (p, q) = (stelle(d), stelle(d + 12.0));
        let grund = (0..6).map(|i| { let p = stelle(d + if name == "flug" { 60.0 * i as f64 } else { 0.0 }); g.hoehe(p.0, p.1) }).fold(f64::MIN, f64::max) + ueber;
        y = if y.is_nan() { grund } else { y + (grund - y) * 0.06 };
        let auge = Vec3::new(p.0, y.max(g.hoehe(p.0, p.1) + 1.8), p.1);
        let ziel = Vec3::new(q.0, auge.y - if name == "flug" { 2.0 } else { 0.1 }, q.1);
        st.sz.bild.ansicht = ansicht(auge, ziel);
        st.sz.bild.fov = 60.0f64.to_radians();
        let (_, v, b) = st.off.frame_zeiten(&st.dev, &mut st.sz, false).map_err(|e| format!("{e}"))?;
        if k == 1 {
            st.sz.geduldig = true;
            if let Some(sc) = st.sz.scene_mut() {
                sc.set_cpu_clock(Some(plat::time_us as fn() -> u64));
            }
        }
        if v + b < 16_600 {
            plat::sleep_ms(((16_600 - v - b) / 1000) as u32);
        }
        if k > 60 {
            zeiten.push((v, v + b));
            // (what held up the slow ones)
            if v > 9000 && let Some(z) = st.sz.land_zeiten() {
                out(&format!("    Bild {k}: {v} µs vor der Karte, {b} auf ihr; Quadrate, Ort, Feines, Wasser, Bäume, Feldfrüchte, Kleines, Boden {z:?}; render3d {} (gewartet {}) {:?}\n", st.sz.stats.r3d_us, st.sz.stats.r3d_warten_us, &st.sz.stats.r3d_teile[..st.sz.stats.r3d_n]));
            }
        }
        if k % (bilder / 3) == bilder / 6 {
            let img = st.bild_lesen(1)?;
            speichern(dir, &format!("{name}_{}", k / (bilder / 3)), &img, w, h);
        }
    }
    let teil = |f: fn(&(u64, u64)) -> u64, p: usize| {
        let mut x: Vec<u64> = zeiten.iter().map(f).collect();
        x.sort_unstable();
        x[(x.len() - 1) * p / 1000] as f64 / 1000.0
    };
    out(&format!("  {name} mit {tempo:.0} m/s: Bild {:.1} ms (Median), {:.1} (95 %), {:.1} (99 %), {:.1} (schlechtestes); davon vor der Karte {:.1} / {:.1} / {:.1} ms\n", teil(|t| t.1, 500), teil(|t| t.1, 950), teil(|t| t.1, 990), teil(|t| t.1, 1000), teil(|t| t.0, 500), teil(|t| t.0, 990), teil(|t| t.0, 1000)));
    Ok(())
}

// t_feld_bilder -- the region's fields and heaths in pictures: game2 --landstrich-bilder DIR --landstrich SEED --felder WHAT,.. [--je N] [--wurf W]
// [--art weizen,mais,heide,..] [--hoch 3,30,150] [--leicht]
//
//   zufall   N fields (heaths, meadows: --art) by chance, each from a driver's height, from 5, 30, 150, 800 and 3000 m
//   kante    along a field's edge, low and from a little above
//   spur     a tracked and a wheeled vehicle drive through a field (--art): straight on, a turn, on the spot; then the same place from the air (--ort X,Z: there); a man
//            walks beside them, a shell bursts
//   dinge    one of each thing that stands on the fields (a gate, a high seat, hives ..), near by, from the air, after a tank went over it
//   farben   each crop's plants against its field on the map: how much lighter they are (linear), near and far

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bauart::{Antrieb, Bauart};
use game2_core::munster::Gelaende;
use landstrich::rng::Rng;
use landstrich::typen::{Decke, Frucht};
use landstrich::Landstrich;
use physics::math::{sincos, sqrt};
use physics::{Iso, Quat, Vec3};

use crate::bild_land::felder::pflanzen::FRUECHTE;
use crate::bilder::{ansicht, aufloesung, speichern, Studio};
use crate::out;
use crate::t_jet_bilder::{zeit, Foto};

const ALLE: [Frucht; 24] = [Frucht::Weizen, Frucht::Gerste, Frucht::Roggen, Frucht::Hafer, Frucht::Mais, Frucht::Raps, Frucht::Rueben, Frucht::Kartoffeln, Frucht::Sonnenblumen, Frucht::Klee, Frucht::Wiese, Frucht::Weide, Frucht::Heu, Frucht::Stoppel, Frucht::Acker, Frucht::Brache, Frucht::Wein, Frucht::Hopfen, Frucht::Obstwiese, Frucht::Spargel, Frucht::Kohl, Frucht::Lavendel, Frucht::Heide, Frucht::Moor];

/// what --art names; None: any crop that stands as plants
fn arten() -> Vec<Frucht> {
    crate::arg("--art").map(|a| a.split(',').filter_map(|n| ALLE.into_iter().find(|f| format!("{f:?}").to_lowercase() == n)).collect()).unwrap_or_else(|| FRUECHTE.to_vec())
}

/// a place in the middle of a field of such a kind, the way of its rows
fn stelle(l: &'static Landstrich, rng: &mut Rng, f: Frucht, gross: f32) -> Option<(f64, f64, (f32, f32))> {
    for _ in 0..400_000 {
        let (x, z) = (rng.range_f32(-3000.0, 91_000.0), rng.range_f32(-28_000.0, 28_000.0));
        if (x as f64 - game2_core::flugplatz::platz(x as f64)).abs().max((z as f64).abs()) < 3500.0 {
            continue;
        }
        if matches!(f, Frucht::Heide | Frucht::Moor) {
            let d = if f == Frucht::Heide { Decke::Heide } else { Decke::Moor };
            if (0..8).all(|i| { let (s, c) = sincos(i as f64 * 0.785); l.fluren.decke(x + 90.0 * c as f32, z + 90.0 * s as f32) == d }) {
                return Some((x as f64, z as f64, (1.0, 0.0)));
            }
            continue;
        }
        let Some(q) = l.fluren.feld(x, z).filter(|q| q.frucht == f && q.zahl > 2) else { continue };
        let e = l.fluren.ecken(q);
        if landstrich::geo::flaeche(e).abs() < gross || l.netz.nah(x, z, 0.0) < 12.0 {
            continue;
        }
        let m = crate::bild_land::felder::beete::mitte(e);
        return Some((m[0], m[1], q.reihe));
    }
    None
}

pub fn lauf(dir: &str) -> Result<u32, String> {
    let was = crate::arg("--felder").filter(|f| !f.starts_with("--")).unwrap_or_else(|| String::from("zufall"));
    let nur: Option<Vec<String>> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect());
    let zahl = |n: &str, d: u64| crate::arg(n).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (je, wurf) = (zahl("--je", 3), zahl("--wurf", 1));
    let (w, h) = aufloesung();
    let t0 = plat::time_us();
    let mut st = Studio::munster(w, h)?;
    st.sz.bild.wetter = crate::luft::wetter_arg();
    let g = st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("keine Karte")?;
    let l = g.land.ok_or("--landstrich fehlt")?.0;
    out(&format!("  bereit nach {:.1} s\n", (plat::time_us() - t0) as f64 / 1e6));
    let mut f = Foto { dir, nur: nur.as_deref(), w, h, fehler: 0 };
    for t in was.split(',') {
        let mut rng = Rng::new(l.seed ^ wurf << 20 ^ 0xFE1D);
        match t {
            "zufall" => zufall(&mut st, &mut f, l, &g, &mut rng, je)?,
            "kante" => kante(&mut st, &mut f, l, &g, &mut rng, je)?,
            "spur" => {
                for (k, a) in arten().into_iter().enumerate() {
                    if crate::arg("--art").is_none() && k > 0 {
                        break;
                    }
                    f.fehler += spur(&mut st, dir, (w, h), l, &g, &mut rng, a)?;
                }
            }
            "farben" => farben(&mut st, dir, (w, h), l, &g, &mut rng)?,
            "dinge" => f.fehler += dinge(&mut st, dir, (w, h), l, &g, wurf as u32)?,
            _ => out(&format!("  {t}: das gibt es nicht\n")),
        }
    }
    out(&format!("  {}\n", st.sz.land_stand()));
    Ok(f.fehler)
}

/// (not into the sun, or half of all pictures are against it)
fn richtung(rng: &mut Rng) -> f64 {
    -2.4 + rng.range_f32(0.0, 3.3) as f64
}

fn zufall(st: &mut Studio, f: &mut Foto, l: &'static Landstrich, g: &Gelaende, rng: &mut Rng, je: u64) -> Result<(), String> {
    let hoehen: Vec<f64> = crate::arg("--hoch").map(|h| h.split(',').filter_map(|v| v.parse().ok()).collect()).unwrap_or_else(|| alloc::vec![2.8, 5.0, 30.0, 150.0, 800.0, 3000.0]);
    for a in arten() {
        for i in 0..je {
            let Some((x, z, _)) = stelle(l, rng, a, 6000.0) else {
                out(&format!("  {a:?}: das gibt es in diesem Land nicht\n"));
                break;
            };
            let w = richtung(rng);
            let (s, c) = sincos(w);
            for &h in &hoehen {
                // (the place in the middle of the lower half, the horizon in sight from below)
                let (vor, weit) = if h < 8.0 { (4.0 * h, 14.0 * h) } else { (1.35 * h, 1.2 * h) };
                let auge = Vec3::new(x - vor * c, g.hoehe(x - vor * c, z - vor * s) + h, z - vor * s);
                let ziel = Vec3::new(x + weit * c, g.hoehe(x + weit * c, z + weit * s), z + weit * s);
                let name = format!("{}_{}_{h:04.0}", format!("{a:?}").to_lowercase(), i);
                f.von(st, &name, auge, ziel, 60.0)?;
                if h == hoehen[0] {
                    out(&format!("    {name}: {x:.0}, {z:.0}\n"));
                }
                if crate::flag("--messen") {
                    let (a, b) = crate::im_bild::messen(st, 6, 24, 0, &mut |_, _| {})?;
                    crate::im_bild::bericht(&crate::im_bild::titel(&name, &st.sz), &a, &b);
                }
            }
        }
    }
    Ok(())
}

fn kante(st: &mut Studio, f: &mut Foto, l: &'static Landstrich, g: &Gelaende, rng: &mut Rng, je: u64) -> Result<(), String> {
    for a in arten() {
        for i in 0..je {
            let Some((x, z, _)) = stelle(l, rng, a, 5000.0) else { break };
            let Some(q) = l.fluren.feld(x as f32, z as f32).filter(|q| q.zahl > 2) else { continue };
            // (its longest edge)
            let e = l.fluren.ecken(q);
            let lang = |k: usize| { let (a, b) = (e[k], e[(k + 1) % e.len()]); landstrich::math::sqrt((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1)) };
            let k = (0..e.len()).max_by(|a, b| lang(*a).total_cmp(&lang(*b))).unwrap_or(0);
            let (p, q) = (e[k], e[(k + 1) % e.len()]);
            let (dx, dz) = ((q.0 - p.0) as f64 / lang(k) as f64, (q.1 - p.1) as f64 / lang(k) as f64);
            // (outwards)
            let (mut nx, mut nz) = (-dz, dx);
            if (x - p.0 as f64) * nx + (z - p.1 as f64) * nz > 0.0 {
                (nx, nz) = (-nx, -nz);
            }
            let m = lang(k) as f64 * 0.3;
            let an = |t: f64, aus: f64, y: f64| { let (x, z) = (p.0 as f64 + dx * t + nx * aus, p.1 as f64 + dz * t + nz * aus); Vec3::new(x, g.hoehe(x, z) + y, z) };
            let n = format!("kante_{}_{i}", format!("{a:?}").to_lowercase());
            f.von(st, &format!("{n}_nah"), an(m, 3.0, 1.9), an(m + 14.0, -1.0, 0.4), 62.0)?;
            f.von(st, &format!("{n}_oben"), an(m - 10.0, 9.0, 11.0), an(m + 34.0, -4.0, 0.0), 60.0)?;
            f.von(st, &format!("{n}_luft"), an(m - 30.0, 30.0, 60.0), an(m + 60.0, -20.0, 0.0), 60.0)?;
        }
    }
    Ok(())
}

/// one of each thing that stands on the fields, from a man's height and from the air; then as a tank left it
fn dinge(st: &mut Studio, dir: &str, (w, h): (u32, u32), l: &'static Landstrich, g: &Gelaende, wurf: u32) -> Result<u32, String> {
    let bau = Bauart::alle()?;
    st.bild(zeit());
    let kette = st.sz.bild.leben.gefecht.panzer.iter().position(|p| bau[p.art].antrieb == Antrieb::Kette && !p.luft && bau[p.art].spur > 0.7 && bau[p.art].luft.is_none()).ok_or("kein Kettenfahrzeug da")?;
    let mut fehler = 0;
    for (name, p, x) in crate::bild_land::wald::kleines::beispiele(l, wurf) {
        out(&format!("    {name}: {:.0}, {:.0}\n", p[0], p[2]));
        // (from the side it looks to, a little off; the tank comes across)
        let hoch = |a: f64, b: f64, y: f64| { let (px, pz) = (p[0] + a * x[0] - b * x[1], p[2] + a * x[1] + b * x[0]); Vec3::new(px, g.hoehe(px, pz) + y, pz) };
        let weit = match name { "tor" | "hochsitz" => 9.5, "zaun" => 6.0, _ => 4.6 };
        for (was, auge, ziel) in [("nah", hoch(0.62 * weit, 0.78 * weit, 1.8), hoch(0.0, 0.0, if name == "hochsitz" { 2.2 } else { 0.6 })), ("fern", hoch(-30.0, 46.0, 12.0), hoch(0.0, 0.0, 0.0)), ("danach", hoch(0.62 * weit, 0.78 * weit, 2.4), hoch(0.0, 0.0, 0.4))] {
            if was == "danach" {
                for k in 0..90 {
                    let b = -14.0 + 0.33 * k as f64;
                    st.sz.bild.leben.gefecht.panzer[kette].lage = Iso::new(hoch(0.0, b, 0.0), Quat::from_axis_angle(Vec3::Y, physics::math::atan2(-x[1], x[0])));
                    st.zeichnen()?;
                }
            }
            st.sz.bild.im_panzer = false;
            st.sz.bild.ansicht = ansicht(auge, ziel);
            st.sz.bild.fov = 60.0f64.to_radians();
            let img = st.bild_lesen(14)?;
            fehler += u32::from(!speichern(dir, &format!("ding_{name}_{was}"), &img, w, h));
        }
    }
    Ok(fehler)
}

/// a way: where the vehicle is after so many metres (and turns on the spot), which way it looks
struct Weg {
    punkte: Vec<(f64, f64, f64)>,
}

/// straight on, a turn of 14 m radius by 150 degrees, straight, two thirds of a turn on the spot (`dreht`), straight again
fn weg(x: f64, z: f64, gier: f64, dreht: bool) -> Weg {
    let mut p = Vec::new();
    let (mut x, mut z, mut w) = (x, z, gier);
    let mut geh = |p: &mut Vec<(f64, f64, f64)>, m: f64, dw: f64| {
        let n = (m / 0.25) as usize;
        for _ in 0..n {
            w += dw * 0.25;
            let (s, c) = sincos(w);
            (x, z) = (x + 0.25 * s, z + 0.25 * c);
            p.push((x, z, w));
        }
        w
    };
    geh(&mut p, 34.0, 0.0);
    geh(&mut p, 36.0, 1.0 / 14.0);
    let mut w1 = geh(&mut p, 22.0, 0.0);
    if dreht {
        for _ in 0..80 {
            w1 -= 0.03;
            let (a, b, _) = p[p.len() - 1];
            p.push((a, b, w1));
        }
    }
    let (s, c) = sincos(w1);
    for _ in 0..80 {
        let (x, z, _) = p[p.len() - 1];
        p.push((x + 0.25 * s, z + 0.25 * c, w1));
    }
    Weg { punkte: p }
}

fn spur(st: &mut Studio, dir: &str, (w, h): (u32, u32), l: &'static Landstrich, g: &Gelaende, rng: &mut Rng, a: Frucht) -> Result<u32, String> {
    let name = format!("{a:?}").to_lowercase();
    // (--ort X,Z: there; the training area's own heath is none of the region's fields)
    let ort = crate::arg("--ort").and_then(|o| o.split_once(',').and_then(|(x, z)| Some((x.parse().ok()?, z.parse().ok()?, (1.0, 0.0)))));
    let Some((x, z, reihe)) = ort.or_else(|| stelle(l, rng, a, 16_000.0)).or_else(|| stelle(l, rng, a, 6000.0)) else {
        out(&format!("  {a:?}: das gibt es in diesem Land nicht\n"));
        return Ok(0);
    };
    out(&format!("    spur_{name}: {x:.0}, {z:.0}\n"));
    let bau = Bauart::alle()?;
    st.bild(zeit());
    let panzer = st.sz.bild.leben.gefecht.panzer.clone();
    let finde = |antrieb: Antrieb| panzer.iter().position(|p| bau[p.art].antrieb == antrieb && !p.luft && bau[p.art].gezogen.is_none() && bau[p.art].spur > 0.7 && bau[p.art].luft.is_none());
    let (Some(kette), Some(rad)) = (finde(Antrieb::Kette), finde(Antrieb::Rad)) else { return Err("kein Ketten- oder Radfahrzeug da".into()) };
    out(&format!("    {:?} und {:?}\n", bau[panzer[kette].art].art, bau[panzer[rad].art].art));
    // ---- across the rows, the two beside each other
    let gier = physics::math::atan2(-reihe.1 as f64, reihe.0 as f64) + 0.35;
    let (s, c) = sincos(gier);
    let ab = |u: f64, v: f64| (x + u * s + v * c, z + u * c - v * s);
    let ((ax, az), (bx, bz)) = (ab(-45.0, 0.0), ab(-45.0, -12.0));
    let wege = [weg(ax, az, gier, true), weg(bx, bz, gier, false)];
    let n = wege[0].punkte.len().max(wege[1].punkte.len());
    let mut fehler = 0;
    let mut bild = |st: &mut Studio, was: &str, auge: Vec3, ziel: Vec3, frames: u32| -> Result<(), String> {
        st.sz.bild.im_panzer = false;
        st.sz.bild.ansicht = ansicht(auge, ziel);
        st.sz.bild.fov = 60.0f64.to_radians();
        let img = st.bild_lesen(frames)?;
        fehler += u32::from(!speichern(dir, &format!("spur_{name}_{was}"), &img, w, h));
        Ok(())
    };
    let hoch = |x: f64, z: f64, y: f64| Vec3::new(x, g.hoehe(x, z) + y, z);
    let takt0 = st.sz.bild.leben.munster.takt;
    let mut mitte = Vec3::ZERO;
    for k in 0..n {
        for (i, w) in [(kette, &wege[0]), (rad, &wege[1])] {
            let (x, z, gier) = w.punkte[k.min(w.punkte.len() - 1)];
            let (s, c) = sincos(gier);
            let (vorn, hinten) = (hoch(x + 2.0 * s, z + 2.0 * c, 0.0), hoch(x - 2.0 * s, z - 2.0 * c, 0.0));
            let neigt = physics::math::atan2(hinten.y - vorn.y, 4.0);
            st.sz.bild.leben.gefecht.panzer[i].lage = Iso::new(hoch(x, z, 0.0), Quat::from_axis_angle(Vec3::Y, gier).mul(Quat::from_axis_angle(Vec3::X, neigt)));
        }
        // (a man walks beside them at 1.5 m a second)
        let (mx, mz) = ab(-45.0 + 0.09 * k as f64, 9.0);
        st.sz.bild.leben.munster.zu_fuss = Some(hoch(mx, mz, 0.0));
        st.sz.bild.leben.munster.takt = takt0 + (k as u64) * 2;
        let (x, z, gier) = wege[0].punkte[k.min(wege[0].punkte.len() - 1)];
        let (s, c) = sincos(gier);
        mitte = hoch(x, z, 0.0);
        // (behind it, over its left shoulder)
        let auge = hoch(x - 13.0 * s - 4.0 * c, z - 13.0 * c + 4.0 * s, 4.6);
        let ziel = hoch(x + 4.0 * s, z + 4.0 * c, 0.8);
        if k % 48 == 40 {
            bild(st, &format!("film_{:02}", k / 48), auge, ziel, 4)?;
        } else {
            st.sz.bild.im_panzer = false;
            st.sz.bild.ansicht = ansicht(auge, ziel);
            st.zeichnen()?;
        }
    }
    // ---- a shell beside it
    let (lx, lz) = ab(-20.0, 16.0);
    st.sz.bild.leben.munster.braende.push(game2_core::munster::Brand { nr: 900_001, ort: hoch(lx, lz, 0.0), r: 3.2, beton: false, liegt: true });
    // ---- the way back: along it, from a man's height, then from the air
    let (px, pz, pw) = wege[0].punkte[60];
    let (s, c) = sincos(pw);
    bild(st, "fahrer", hoch(px - 6.0 * s, pz - 6.0 * c, 2.7), hoch(px + 20.0 * s, pz + 20.0 * c, 0.3), 14)?;
    bild(st, "nah", hoch(px - 3.0 * s + 3.4 * c, pz - 3.0 * c - 3.4 * s, 1.8), hoch(px + 5.0 * s, pz + 5.0 * c, 0.2), 14)?;
    let (px, pz, _) = wege[0].punkte[230];
    bild(st, "kurve", hoch(px - 14.0, pz + 14.0, 7.0), hoch(px + 2.0, pz - 2.0, 0.0), 14)?;
    let (ex, ez, _) = wege[0].punkte[370];
    bild(st, "dreh", hoch(ex - 9.0, ez + 11.0, 8.0), hoch(ex, ez, 0.0), 14)?;
    // (what grows about the vehicles, from a rotor above them that goes on: nothing may change its size)
    let (rx, rz, _) = wege[1].punkte[wege[1].punkte.len() - 1];
    for k in 0..4 {
        bild(st, &format!("darueber_{k}"), hoch(rx, rz + 16.0 - 1.5 * k as f64, 26.0), hoch(rx, rz - 1.5 * k as f64, 0.0), 14)?;
    }
    for h in [30.0, 80.0, 200.0, 800.0, 3000.0] {
        bild(st, &format!("luft_{h:04.0}"), hoch(x - 0.7 * h, z + 0.8 * h, h), hoch(x, z, 0.0), 14)?;
    }
    if crate::flag("--messen") {
        let (a, b) = crate::im_bild::messen(st, 6, 24, 0, &mut |_, _| {})?;
        crate::im_bild::bericht(&crate::im_bild::titel("spur", &st.sz), &a, &b);
    }
    let _ = mitte;
    Ok(fehler)
}

fn farben(st: &mut Studio, dir: &str, (w, h): (u32, u32), l: &'static Landstrich, g: &Gelaende, rng: &mut Rng) -> Result<(), String> {
    let lin = |v: f64| if v <= 0.04045 { v / 12.92 } else { landstrich::math::powf(((v + 0.055) / 1.055) as f32, 2.4) as f64 };
    let mut alle = arten();
    if crate::arg("--art").is_none() {
        alle.extend([Frucht::Heide, Frucht::Moor, Frucht::Wiese, Frucht::Weide]);
    }
    for a in alle {
        let mut summe: Vec<([f64; 3], [f64; 3])> = Vec::new();
        for i in 0..crate::arg("--je").and_then(|v| v.parse().ok()).unwrap_or(2u64) {
            let Some((x, z, _)) = stelle(l, rng, a, 9000.0) else { break };
            // (from each side of the sky: near, farther off, high above; the picture's middle)
            for (k, (hoch, weit)) in [(9.0, 9.0), (16.0, 26.0), (22.0, 75.0), (28.0, 125.0)].into_iter().enumerate() {
                let mut werte = [[0.0f64; 3]; 2];
                for seite in 0..4 {
                    let (s, c) = sincos(0.6 + seite as f64 * 1.5708);
                    let ziel = Vec3::new(x, g.hoehe(x, z), z);
                    let auge = Vec3::new(x + weit * c, ziel.y + hoch, z + weit * s);
                    st.bild(zeit());
                    st.sz.bild.im_panzer = false;
                    st.sz.bild.fov = 40.0f64.to_radians();
                    st.sz.bild.ansicht = ansicht(auge, ziel);
                    for (q, da) in [1.0f32, 0.0].into_iter().enumerate() {
                        if let Some((_, sc)) = st.sz.an_gpu() {
                            sc.set_plant_share(da).map_err(|e| format!("{e}"))?;
                        }
                        let img = st.bild_lesen(if q == 0 && seite == 0 { 20 } else { 8 })?;
                        let r = (0.13 * h as f64) as usize;
                        let mut n = 0.0;
                        let mut m = [0.0f64; 3];
                        for y in h as usize / 2 - r..h as usize / 2 + r {
                            for x in w as usize / 2 - r..w as usize / 2 + r {
                                let o = (y * w as usize + x) * 4;
                                for c in 0..3 {
                                    m[c] += lin(img[o + 2 - c] as f64 / 255.0);
                                }
                                n += 1.0;
                            }
                        }
                        for c in 0..3 {
                            werte[q][c] += m[c] / n / 4.0;
                        }
                        if i == 0 && seite == 0 && crate::flag("--zeigen") {
                            speichern(dir, &format!("farbe_{}_{k}_{}", format!("{a:?}").to_lowercase(), if q == 0 { "pflanzen" } else { "karte" }), &img, w, h);
                        }
                    }
                }
                if summe.len() <= k {
                    summe.push(([0.0; 3], [0.0; 3]));
                }
                for c in 0..3 {
                    summe[k].0[c] += werte[0][c];
                    summe[k].1[c] += werte[1][c];
                }
            }
        }
        let v = |s: &([f64; 3], [f64; 3])| core::array::from_fn::<f64, 3, _>(|c| s.0[c] / s.1[c].max(1e-6));
        out(&format!("  {a:?}: Pflanzen gegen Karte, nah {:.2?}, 30 m {:.2?}, 80 m {:.2?}, 130 m {:.2?}\n", summe.first().map(v), summe.get(1).map(v), summe.get(2).map(v), summe.get(3).map(v)));
    }
    if let Some((_, sc)) = st.sz.an_gpu() {
        sc.set_plant_share(1.0).map_err(|e| format!("{e}"))?;
    }
    let _ = sqrt;
    Ok(())
}

//! The loading yard of each main barracks: where the railway stops for it (netz::ladehof) two more tracks beside the line, a platform along one of
//! them and a ramp at its end for what drives on and off by itself, a hall, a paved yard, a road to the barracks' gate.  A place of its own among
//! `Landstrich::orte` (OrtArt::Einzel without an Einzelart), so that fields keep off it and whoever draws or stands on places has it too.

use crate::form::Feld;
use crate::math::sqrt;
use crate::netz::{ladehof, tor, Netz, Strasse};
use crate::noise::smooth;
use crate::orte::{Ort, OrtArt};
use crate::typen::*;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// how far apart the tracks lie; how high a wagon's floor is over the ground beside the track (what stands on the platform rolls onto it)
pub const ABSTAND: f32 = 4.8;
pub const RAMPENHOCH: f32 = 1.25;

/// a place `s` m along a line from its beginning, `ab` to its left: where, the line's way there
fn an(st: &Strasse, s: f32, ab: f32) -> (P, P) {
    let mut w = 0.0;
    let n = st.punkte.len();
    for i in 1..n {
        let (a, b) = (st.punkte[i - 1], st.punkte[i]);
        let d = (b.0 - a.0, b.1 - a.1);
        let l = sqrt(d.0 * d.0 + d.1 * d.1).max(1e-4);
        if w + l >= s || i == n - 1 {
            let r = (d.0 / l, d.1 / l);
            let t = s - w;
            return ((a.0 + r.0 * t + r.1 * ab, a.1 + r.1 * t - r.0 * ab), r);
        }
        w += l;
    }
    (st.punkte[0], (1.0, 0.0))
}

pub fn planen(netz: &Netz, feld: &Feld, orte: &[Ort]) -> Vec<Ort> {
    orte.iter().filter(|o| o.art == OrtArt::Platz).filter_map(|o| einer(netz, feld, o)).collect()
}

fn einer(netz: &Netz, feld: &Feld, platz: &Ort) -> Option<Ort> {
    let (ziel, gate) = (ladehof(platz), tor(platz));
    // ---- the line that goes by, where it is nearest
    let mut best = (400.0f32 * 400.0, usize::MAX, 0.0f32);
    for (n, st) in netz.strassen.iter().enumerate().filter(|s| s.1.klasse == Klasse::Bahn) {
        let mut w = 0.0;
        for t in st.punkte.windows(2) {
            let q = crate::lot(ziel.0, ziel.1, t[0].0, t[0].1, t[1].0, t[1].1);
            let l = sqrt((t[1].0 - t[0].0) * (t[1].0 - t[0].0) + (t[1].1 - t[0].1) * (t[1].1 - t[0].1));
            if q[0] < best.0 {
                best = (q[0], n, w + q[1] * l);
            }
            w += l;
        }
    }
    let st = netz.strassen.get(best.1)?;
    let lang: f32 = st.punkte.windows(2).map(|t| sqrt((t[1].0 - t[0].0) * (t[1].0 - t[0].0) + (t[1].1 - t[0].1) * (t[1].1 - t[0].1))).sum();
    // (room for it on both sides: not where the line begins)
    const HALB: f32 = 170.0;
    if lang < 2.0 * HALB + 20.0 {
        return None;
    }
    let m = best.2.clamp(HALB + 5.0, lang - HALB - 5.0);
    // (no other way goes through it: along the line until there is room)
    let stoert = |m: f32| {
        let (p, r) = an(st, m, 0.0);
        let s = if (gate.0 - p.0) * r.1 - (gate.1 - p.1) * r.0 > 0.0 { 1.0 } else { -1.0 };
        let mut n = 0;
        for i in -8..=8i32 {
            for ab in [9.0, 26.0, 44.0] {
                let (q, _) = an(st, m + 20.0 * i as f32, s * ab);
                n += i32::from(netz.korb.an(q.0, q.1).iter().any(|&k| { let t = &netz.stuecke[k as usize]; t.strasse != best.1 as u32 && crate::lot(q.0, q.1, t.a.0, t.a.1, t.b.0, t.b.1)[0] < 13.0 * 13.0 }));
            }
        }
        n
    };
    let m = (0..60).map(|i| m + 25.0 * ((i + 1) / 2) as f32 * if i % 2 == 0 { 1.0 } else { -1.0 }).filter(|m| *m > HALB + 5.0 && *m < lang - HALB - 5.0).min_by_key(|m| (stoert(*m), ((*m - best.2).abs() * 0.1) as i32)).unwrap_or(m);
    let (mitte, r) = an(st, m, 0.0);
    // (the yard lies on the barracks' side)
    let seite = if (gate.0 - mitte.0) * r.1 - (gate.1 - mitte.1) * r.0 > 0.0 { 1.0 } else { -1.0 };
    let auf = |s: f32, ab: f32| { let (p, _) = an(st, m + s, seite * ab); (p.0 - mitte.0, p.1 - mitte.1) };
    let hin = |s: f32| an(st, m + s, 0.0).1;
    let quer = |s: f32| { let r = hin(s); (r.1 * seite, -r.0 * seite) };
    let mut b = Bestand::default();
    // ---- the tracks: the second leaves the line at both ends, the third the second at one and ends at the ramp
    let bogen = |von: f32, bis: f32, a: &dyn Fn(f32) -> f32| -> Vec<P> { let n = ((bis - von) / 8.0) as usize; (0..=n).map(|i| { let s = von + (bis - von) * i as f32 / n as f32; auf(s, a(s)) }).collect() };
    b.gleise.push(bogen(-150.0, 150.0, &|s| ABSTAND * smooth(-150.0, -104.0, s) * smooth(150.0, 104.0, s)));
    b.gleise.push(bogen(-62.0, 104.0, &|s| ABSTAND + ABSTAND * smooth(104.0, 58.0, s)));
    let g3 = 2.0 * ABSTAND;
    // ---- the ground: ballast under the tracks, concrete behind them
    let viereck = |s0: f32, s1: f32, a0: f32, a1: f32| -> Vec<P> { let n = 4; (0..=n).map(|i| auf(s0 + (s1 - s0) * i as f32 / n as f32, a0)).chain((0..=n).rev().map(|i| auf(s0 + (s1 - s0) * i as f32 / n as f32, a1))).collect() };
    b.flaechen.push(Flaeche { ecken: viereck(-128.0, 128.0, 2.4, g3 + 1.6), art: Grund::Gleisschotter });
    b.flaechen.push(Flaeche { ecken: viereck(-96.0, 88.0, g3 + 1.7, 46.0), art: Grund::Beton });
    // ---- the platform along the third track (wagons stand 1.65 m from its middle), the ramp at its end
    let (s0, s1) = (-6.0, 56.0);
    let br = 8.0;
    let p = auf(0.5 * (s0 + s1), g3 + 1.72 + 0.5 * br);
    b.rampen.push(Rampe { x: p.0, z: p.1, hin: hin(0.5 * (s0 + s1)), lang: s1 - s0, breit: br, hoch: RAMPENHOCH, auf: [12.0, 12.0] });
    let p = auf(-69.5, g3);
    b.rampen.push(Rampe { x: p.0, z: p.1, hin: hin(-69.5), lang: 9.0, breit: 5.2, hoch: RAMPENHOCH, auf: [14.0, 0.0] });
    // ---- the hall, its front to the yard; a box for whoever sets the points
    let halle = |s: f32, a: f32, breit: f32, tief: f32, hoch: f32, dach: Dachform, fassade: Fassade| { let p = auf(s, a); let q = quer(s); Trakt { x: p.0, z: p.1, hin: (-q.0, -q.1), breit, tief, ab: 0.0, geschosse: 1, hoch, dach, dachhoch: if dach == Dachform::Flach { 0.0 } else { 2.6 }, laengs: true, fassade, farbe: 3, dachfarbe: 10, merkmale: merkmal::TORE } };
    b.haus(Hausart::Gueterhalle, 0x5A1, &[halle(-44.0, 37.5, 46.0, 15.0, 6.4, Dachform::Sattel, Fassade::Blech)]);
    b.haus(Hausart::Stellwerk, 0x5A2, &[halle(112.0, g3 + 8.0, 7.0, 5.5, 5.8, Dachform::Flach, Fassade::Backstein)]);
    // ---- lamps, wagons, a buffer
    let ding = |s: f32, a: f32, dreh: bool, art: Dingart, wurf: u16| { let p = auf(s, a); let h = if dreh { quer(s) } else { hin(s) }; Ding { x: p.0, z: p.1, hin: h, art, wurf } };
    for i in 0..6 {
        b.dinge.push(ding(-90.0 + 34.0 * i as f32, 24.5, true, Dingart::Laterne, i as u16));
    }
    for i in 0..5u16 {
        b.dinge.push(ding(-52.0 + 13.4 * i as f32, g3, false, Dingart::Flachwagen, i));
    }
    for i in 0..3u16 {
        b.dinge.push(ding(-86.0 + 13.4 * i as f32, ABSTAND, false, if i == 1 { Dingart::Kesselwagen } else { Dingart::Gueterwagen }, i));
    }
    for (s, a, art) in [(-80.0, 43.0, Dingart::Container), (-73.0, 43.0, Dingart::Container), (20.0, 42.0, Dingart::Palettenstapel), (23.0, 42.5, Dingart::Palettenstapel), (30.0, 42.0, Dingart::Kabeltrommel)] {
        b.dinge.push(ding(s, a, false, art, s as i32 as u16));
    }
    // (light over the yard, what waits along its back edge: the middle stays free for whoever drives onto the wagons)
    for s in [-14.0f32, 40.0] {
        b.dinge.push(ding(s, 45.0, true, Dingart::Lichtmast, 0));
    }
    for (s, art, wurf) in [(0.5f32, Dingart::Containerstapel, 1u16), (7.0, Dingart::Containerstapel, 0), (13.5, Dingart::Containerstapel, 0), (46.0, Dingart::Stahllager, 0), (52.6, Dingart::Stahllager, 0), (58.8, Dingart::Betonteile, 1), (81.0, Dingart::Buerocontainer, 0)] {
        b.dinge.push(ding(s, 43.6, false, art, wurf));
    }
    // ---- the road: out of the yard's back to the nearest one of the region
    let (a, c) = (auf(70.0, 45.6), auf(70.0, 66.0));
    let q = quer(70.0);
    let mut best = (2500.0f32 * 2500.0, None);
    for st in netz.strassen.iter().filter(|s| matches!(s.klasse, Klasse::Haupt | Klasse::Neben | Klasse::Weg) && !s.rampe) {
        for (i, t) in st.punkte.windows(2).enumerate() {
            let l = crate::lot(mitte.0 + c.0, mitte.1 + c.1, t[0].0, t[0].1, t[1].0, t[1].1);
            let p = (t[0].0 + (t[1].0 - t[0].0) * l[1] - mitte.0, t[0].1 + (t[1].1 - t[0].1) * l[1] - mitte.1);
            // (on the yard's side of the line, not on a bridge)
            if l[0] < best.0 && (p.0 - c.0) * q.0 + (p.1 - c.1) * q.1 > -20.0 && !st.bruecke[i] && !st.bruecke[i + 1] {
                best = (l[0], Some((p, (t[1].0 - t[0].0, t[1].1 - t[0].1))));
            }
        }
    }
    b.gassen.push(Gasse::weg(vec![a, c], 4.1, Belag::Asphalt, Gassenart::Strasse));
    if let Some((e, d)) = best.1 {
        let l = sqrt((e.0 - c.0) * (e.0 - c.0) + (e.1 - c.1) * (e.1 - c.1)).max(1.0);
        let dl = sqrt(d.0 * d.0 + d.1 * d.1).max(1e-3);
        let n = { let n = (-d.1 / dl, d.0 / dl); if n.0 * (c.0 - e.0) + n.1 * (c.1 - e.1) < 0.0 { (-n.0, -n.1) } else { n } };
        let (k, m) = ((c.0 + q.0 * 0.4 * l, c.1 + q.1 * 0.4 * l), (e.0 + n.0 * 0.4 * l, e.1 + n.1 * 0.4 * l));
        let z = (l / 9.0) as usize + 1;
        let weg: Vec<P> = (0..=z).map(|i| {
            let t = i as f32 / z as f32;
            let u = 1.0 - t;
            let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            (w[0] * c.0 + w[1] * k.0 + w[2] * m.0 + w[3] * e.0, w[0] * c.1 + w[1] * k.1 + w[2] * m.1 + w[3] * e.1)
        }).collect();
        b.landwege.push((weg, Klasse::Neben));
    }
    b.umriss = viereck(-158.0, 158.0, -5.0, 49.0);
    let _ = feld;
    Some(Ort { art: OrtArt::Einzel, x: mitte.0, z: mitte.1, radius: 185.0, name: String::from("Verladebahnhof"), einfahrten: Vec::new(), zufahrten: Vec::new(), gleise: Vec::new(), bestand: b, einzel: None, typ: None, korb: Default::default() }.mit_korb())
}

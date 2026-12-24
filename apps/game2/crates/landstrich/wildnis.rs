//! What makes the woods and the mountains worth a drive: forest roads that wind up to the ridges and join there, and single places at them
//! and in the open country: huts, lodges, look-outs, ruins, saw mills, quarries, mills, lone farms, masts, wind turbines.

use crate::flur::Fluren;
use crate::form::Feld;
use crate::gelaende::{Hoehenstufe, Landschaft};
use crate::math::sqrt;
use crate::netz::Planer;
use crate::noise::{grad, rand01};
use crate::orte::{Einzelart, Ort, OrtArt};
use crate::rng::Rng;
use crate::typen::*;
use crate::wasser::Wasser;
use crate::{vom_platz, Werk, X0, X1, Z0, Z1};
use alloc::vec::Vec;

/// the country as this module asks for it
struct Gegend<'a> {
    f: &'a Feld,
    w: &'a Wasser,
    fl: &'a Fluren,
}

impl Gegend<'_> {
    /// how far it stands out over what is around it within `r` (m)
    fn hervor(&self, x: f32, z: f32, r: f32) -> f32 {
        let h = self.f.spline(x, z);
        let mut m = 0.0f32;
        for i in 0..12 {
            let (s, c) = crate::noise::sin_cos(i as f32 * core::f32::consts::TAU / 12.0);
            m += self.f.spline(x + c * r, z + s * r) / 12.0;
        }
        h - m
    }
}

/// chooses the single places; `orte`: what is there already
pub fn einzelplaetze(f: &Feld, w: &Wasser, l: &Landschaft, fl: &Fluren, orte: &[Ort], salz: u32) -> Vec<Ort> {
    let g = Gegend { f, w, fl };
    let mut rng = Rng::new((salz as u64) << 17 ^ 0x11D5_70A3);
    let mut da: Vec<(P, f32)> = orte.iter().map(|o| ((o.x, o.z), o.radius)).collect();
    let mut out: Vec<Ort> = Vec::new();
    let hin = |out: &mut Vec<Ort>, da: &mut Vec<(P, f32)>, art: Einzelart, p: P, frei: f32| -> bool {
        if vom_platz(p.0, p.1) < 3600.0 || crate::tiefe(p.0) < crate::WELT[0] + 300.0 || g.w.nass(p.0, p.1, if art == Einzelart::Muehle { 9.0 } else { 40.0 }) || da.iter().any(|d| { let (a, b) = (d.0.0 - p.0, d.0.1 - p.1); let r = d.1 + frei; a * a + b * b < r * r }) {
            return false;
        }
        let r = art.radius();
        da.push((p, r));
        out.push(Ort::einzel(art, p, r));
        true
    };
    // ---- the mountains: by their peaks a hut or a shelter, on the passes an inn, where the view is wide a tower, a ruin, a chapel
    let eben = |m: P, r: f32, steil: f32| {
        // (the most level place near by)
        let mut best = (steil, None);
        for i in 0..24 {
            let (s, c) = crate::noise::sin_cos(i as f32 * 2.4);
            let d = r * sqrt(i as f32 / 24.0);
            let q = (m.0 + c * d, m.1 + s * d);
            let n = f.neigung(q.0, q.1, 26.0);
            if n < best.0 {
                best = (n, Some(q));
            }
        }
        best.1
    };
    for g in &l.gipfel {
        if g.schart < 45.0 || l.insel(g.x, g.z) {
            continue;
        }
        let v = rng.next_f32();
        let art = if g.y > 420.0 && v < 0.55 { Einzelart::Berghuette } else if v < 0.70 { Einzelart::Schutzhuette } else if v < 0.86 && g.y < 900.0 { Einzelart::Aussichtsturm } else if g.y < 700.0 { Einzelart::Burgruine } else { Einzelart::Sendemast };
        if let Some(q) = eben((g.x, g.z), 420.0, 0.26) {
            hin(&mut out, &mut da, art, q, 400.0);
        }
    }
    for p in &l.paesse {
        if let Some(q) = eben((p.x + 60.0 * p.hin.1, p.z - 60.0 * p.hin.0), 160.0, 0.2) {
            hin(&mut out, &mut da, if p.y > 300.0 && rng.next_f32() < 0.7 { Einzelart::Berghuette } else { Einzelart::Schutzhuette }, q, 500.0);
        }
    }
    for a in &l.aussichten {
        let art = match rng.next_f32() { v if v < 0.38 && a.y < 750.0 => Einzelart::Burgruine, v if v < 0.62 && a.y < 1000.0 => Einzelart::Aussichtsturm, v if v < 0.76 => Einzelart::Kapelle, _ => Einzelart::Schutzhuette };
        if let Some(q) = eben((a.x - 40.0 * a.hin.0, a.z - 40.0 * a.hin.1), 170.0, 0.2) {
            hin(&mut out, &mut da, art, q, 600.0);
        }
    }
    // ---- lesser tops: the best of each square of 3 km
    let je = 3000.0;
    for k in 0..((Z1 - Z0) / je) as i32 {
        for i in 0..((X1 - X0) / je) as i32 {
            let mut best = (0.0f32, (0.0, 0.0));
            for _ in 0..40 {
                let p = (X0 + (i as f32 + rng.next_f32()) * je, Z0 + (k as f32 + rng.next_f32()) * je);
                let v = g.hervor(p.0, p.1, 520.0);
                if v > best.0 && g.f.neigung(p.0, p.1, 30.0) < 0.22 {
                    best = (v, p);
                }
            }
            if best.0 < 14.0 {
                continue;
            }
            let hoch = g.f.spline(best.1.0, best.1.1) > 160.0;
            let art = match rng.next_f32() {
                v if v < 0.34 => if hoch { Einzelart::Berghuette } else { Einzelart::Kapelle },
                v if v < 0.52 => Einzelart::Aussichtsturm,
                v if v < 0.70 => Einzelart::Burgruine,
                v if v < 0.80 => Einzelart::Sendemast,
                v if v < 0.92 => Einzelart::Schutzhuette,
                _ => continue,
            };
            hin(&mut out, &mut da, art, best.1, 500.0);
        }
    }
    // ---- in the woods and round them, in open country, by the streams
    for _ in 0..16_000 {
        let p = (rng.range_f32(X0 + 600.0, X1 - 600.0), rng.range_f32(Z0 + 600.0, Z1 - 600.0));
        let steil = g.f.neigung(p.0, p.1, 35.0);
        let wald = g.fl.decke(p.0, p.1).wald();
        let h = g.f.spline(p.0, p.1);
        let v = rng.next_f32();
        let art = if wald {
            match v {
                v if v < 0.20 && steil < 0.10 => Einzelart::Forsthaus,
                v if v < 0.55 && steil < 0.20 => Einzelart::Jagdhuette,
                v if v < 0.72 && steil < 0.14 => Einzelart::Schutzhuette,
                v if v < 0.80 && steil < 0.05 => Einzelart::Saegewerk,
                v if v < 0.88 && steil > 0.24 => Einzelart::Steinbruch,
                v if v < 0.94 && steil < 0.10 => Einzelart::Biwak,
                _ => continue,
            }
        } else if w.fluss(p.0, p.1).is_some_and(|q| q[0] > 9.0 && q[0] < 28.0 && q[2] > 0.8 && q[2] < 6.0) {
            Einzelart::Muehle
        } else if (h > 330.0 || l.boden(p.0, p.1).stufe >= Hoehenstufe::Almen) && steil < 0.18 && v < 0.5 {
            Einzelart::Alm
        } else if steil < 0.06 {
            match v {
                v if v < 0.62 => Einzelart::Hof,
                v if v < 0.70 => Einzelart::Kapelle,
                v if v < 0.73 => Einzelart::Umspannwerk,
                v if v < 0.80 && g.hervor(p.0, p.1, 900.0) > 3.0 => Einzelart::Windrad,
                _ => continue,
            }
        } else {
            continue;
        };
        let weit = match art { Einzelart::Hof => 620.0, Einzelart::Windrad => 700.0, Einzelart::Saegewerk | Einzelart::Steinbruch | Einzelart::Umspannwerk => 2600.0, Einzelart::Biwak => 1500.0, _ => 900.0 };
        // (the land bears so many of them, more here, fewer there)
        if grad(p.0 / 8000.0, p.1 / 8000.0, salz ^ 0x4A1) < -0.35 || !hin(&mut out, &mut da, art, p, weit) {
            continue;
        }
        // (turbines stand in groups)
        if art == Einzelart::Windrad {
            for i in 1..3 + (rng.next_u64() % 5) as i32 {
                let (s, c) = crate::noise::sin_cos(rng.range_f32(0.0, 6.28));
                let q = (p.0 + c * 330.0 * sqrt(i as f32), p.1 + s * 330.0 * sqrt(i as f32));
                hin(&mut out, &mut da, art, q, 210.0);
            }
        }
        if out.len() > 1100 {
            break;
        }
    }
    out
}

/// roads over the mountains: over each pass from the nearest village on this side to the nearest on that one
pub fn passstrassen(p: &mut Planer, l: &Landschaft, orte: &[Ort]) {
    let mut da: Vec<(usize, usize)> = Vec::new();
    for q in l.paesse.iter().filter(|q| q.y < 1500.0) {
        let mut seiten = [(9000.0f32, usize::MAX); 2];
        for (i, o) in orte.iter().enumerate().filter(|(_, o)| o.art <= OrtArt::Dorf && o.art > OrtArt::Stuetzpunkt) {
            let d = (o.x - q.x, o.z - q.z);
            let (vor, l) = (d.0 * q.hin.0 + d.1 * q.hin.1, sqrt(d.0 * d.0 + d.1 * d.1));
            if vor.abs() < 0.5 * l {
                continue;
            }
            let s = &mut seiten[usize::from(vor > 0.0)];
            if l < s.0 {
                *s = (l, i);
            }
        }
        let (a, b) = (seiten[0].1, seiten[1].1);
        if a == usize::MAX || b == usize::MAX || da.contains(&(a, b)) || da.contains(&(b, a)) {
            continue;
        }
        da.push((a, b));
        let klasse = if q.y < 900.0 { Klasse::Neben } else { Klasse::Weg };
        // (not at any price: a wall is no pass)
        if p.verbinden((orte[a].x, orte[a].z), (q.x, q.z), klasse, 90_000.0) {
            p.verbinden((q.x, q.z), (orte[b].x, orte[b].z), klasse, 90_000.0);
        }
    }
}

/// the forest roads: from points all over the woods to the nearest way, then across to a neighbour, so that one can drive round
pub fn waldwege(p: &mut Planer, f: &Feld, w: &Wasser, fl: &Fluren, einzel: &[Ort], salz: u32, werk: &Werk) {
    // (first to the huts: their ways are the good ones)
    let mut w1 = Vec::new();
    for o in einzel {
        let klasse = match o.einzel { Some(Einzelart::Hof | Einzelart::Saegewerk | Einzelart::Umspannwerk | Einzelart::Muehle | Einzelart::Forsthaus) => Klasse::Weg, _ => Klasse::Waldweg };
        w1.push(p.ans_netz((o.x, o.z), klasse, 60_000.0));
    }
    p.wege_bauen(&w1, werk);
    let je = 780.0;
    let (nx, nz) = (((X1 - X0) / je) as i32, ((Z1 - Z0) / je) as i32);
    let punkt = |i: i32, k: i32| {
        let q = (X0 + (i as f32 + 0.15 + 0.7 * rand01(i, k, salz ^ 0x4B1)) * je, Z0 + (k as f32 + 0.15 + 0.7 * rand01(i, k, salz ^ 0x4B2)) * je);
        (fl.decke(q.0, q.1).wald() && vom_platz(q.0, q.1) > 3000.0 && !w.nass(q.0, q.1, 25.0) && f.neigung(q.0, q.1, 40.0) < 0.42).then_some(q)
    };
    let punkte: Vec<Option<P>> = werk.alle((nx * nz) as usize, &|n| punkt(n as i32 % nx, n as i32 / nx));
    let punkt = |i: i32, k: i32| if i < nx && k < nz { punkte[(k * nx + i) as usize] } else { None };
    let w1: Vec<_> = punkte.iter().flatten().map(|&q| p.ans_netz(q, Klasse::Waldweg, 14_000.0)).collect();
    p.wege_bauen(&w1, werk);
    let mut w1 = Vec::new();
    for k in 0..nz {
        for i in 0..nx {
            let Some(q) = punkt(i, k) else { continue };
            let w = rand01(i, k, salz ^ 0x4B3);
            for (di, dk, chance) in [(1, 0, 0.42), (0, 1, 0.42), (1, 1, 0.14)] {
                if let (true, Some(r)) = (crate::noise::unit(crate::noise::hash2(i * 3 + di, k * 3 + dk, salz ^ 0x4B4), 0) < chance * (0.6 + 0.8 * w), punkt(i + di, k + dk)) {
                    w1.push(p.zueinander(q, r, Klasse::Waldweg, 5200.0));
                }
            }
        }
    }
    p.wege_bauen(&w1, werk);
}

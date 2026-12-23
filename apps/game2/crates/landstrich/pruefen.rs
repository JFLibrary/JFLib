//! Does the region hold together?  Asked by tests and tools, never by the game.

use crate::noise::floor_i;
use crate::orte::OrtArt;
use crate::typen::*;
use crate::{lot, Landstrich, RAND, X0, Z0};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// who belongs together
struct Gruppen(Vec<u32>);

impl Gruppen {
    fn kopf(&mut self, a: usize) -> usize {
        let mut a = a;
        while self.0[a] as usize != a {
            self.0[a] = self.0[self.0[a] as usize];
            a = self.0[a] as usize;
        }
        a
    }

    fn eins(&mut self, a: usize, b: usize) {
        let (a, b) = (self.kopf(a), self.kopf(b));
        self.0[a] = b as u32;
    }
}

/// what was counted (a line each), what is wrong
#[derive(Default)]
pub struct Befund {
    pub zahlen: Vec<String>,
    pub fehler: Vec<String>,
}

pub fn alles(l: &Landstrich) -> Befund {
    let mut b = Befund::default();
    wege(l, &mut b);
    schienen(l, &mut b);
    einmuendungen(l, &mut b);
    haeuser(l, &mut b);
    hoehen(l, &mut b);
    b
}

/// can one drive from the western barracks to every place, whole bridges only and with a bridge layer?
fn wege(l: &Landstrich, b: &mut Befund) {
    for gesprengt in [false, true] {
        let n = l.netz.strassen.len();
        let o = l.orte.len();
        let mut g = Gruppen((0..(2 * n + o) as u32).collect());
        // (a road is one thing, but where a bridge of it is gone it is two: before it and behind it)
        let mut teilung: Vec<Option<P>> = vec![None; n];
        if gesprengt {
            for br in l.netz.bruecken.iter().filter(|x| x.luecke.is_some()) {
                let m = br.linie[br.linie.len() / 2].0;
                if let Some(s) = l.netz.strassen.iter().position(|s| s.klasse == br.klasse && s.punkte.iter().any(|p| (p.0 - m.0).abs() + (p.1 - m.1).abs() < 0.5)) {
                    teilung[s] = Some(m);
                }
            }
        }
        let seite = |s: usize, i: usize| -> usize {
            match teilung[s] {
                Some(m) => {
                    let k = l.netz.strassen[s].punkte.iter().position(|p| (p.0 - m.0).abs() + (p.1 - m.1).abs() < 0.5).unwrap_or(0);
                    if i < k { s } else { n + s }
                }
                None => s,
            }
        };
        for s in 0..n {
            if teilung[s].is_none() {
                g.eins(s, n + s);
            }
        }
        // (the roads by squares: which road's which point)
        const JE: f32 = 120.0;
        let nx = ((crate::X1 - X0 + 2.0 * RAND) / JE) as i32 + 1;
        let nz = ((crate::Z1 - Z0 + 2.0 * RAND) / JE) as i32 + 1;
        let zelle = |p: P| (floor_i((p.1 - Z0 + RAND) / JE).clamp(0, nz - 1) * nx + floor_i((p.0 - X0 + RAND) / JE).clamp(0, nx - 1)) as usize;
        let mut korb: Vec<Vec<(u32, u32)>> = vec![Vec::new(); (nx * nz) as usize];
        for (s, st) in l.netz.strassen.iter().enumerate().filter(|(_, s)| s.klasse.strasse()) {
            for i in 1..st.punkte.len() {
                korb[zelle(st.punkte[i])].push((s as u32, i as u32));
            }
        }
        let um = |p: P| {
            let (a, c) = (zelle(p) as i32 % nx, zelle(p) as i32 / nx);
            (c - 1..=c + 1).flat_map(move |c| (a - 1..=a + 1).map(move |a| (a, c))).filter(move |&(a, c)| a >= 0 && c >= 0 && a < nx && c < nz).map(move |(a, c)| (c * nx + a) as usize)
        };
        for (s, st) in l.netz.strassen.iter().enumerate().filter(|(_, s)| s.klasse.strasse()) {
            for i in [0, st.punkte.len() - 1] {
                let p = st.punkte[i];
                for z in um(p) {
                    for &(t, k) in &korb[z] {
                        let q = &l.netz.strassen[t as usize];
                        let e = lot(p.0, p.1, q.punkte[k as usize - 1].0, q.punkte[k as usize - 1].1, q.punkte[k as usize].0, q.punkte[k as usize].1);
                        let r = 4.0 + q.klasse.halb();
                        if t as usize != s && e[0] < r * r {
                            g.eins(seite(s, i), seite(t as usize, k as usize));
                        }
                    }
                }
            }
            // (two that cross on one level join too: their heights are the same there)
            for i in (1..st.punkte.len()).step_by(1) {
                let p = st.punkte[i];
                for &(t, k) in &korb[zelle(p)] {
                    if (t as usize) < s {
                        let q = &l.netz.strassen[t as usize];
                        let c = q.punkte[k as usize];
                        if (c.0 - p.0) * (c.0 - p.0) + (c.1 - p.1) * (c.1 - p.1) < 100.0 && (q.y[k as usize] - st.y[i]).abs() < 1.0 {
                            g.eins(seite(s, i), seite(t as usize, k as usize));
                        }
                    }
                }
            }
        }
        for (k, ort) in l.orte.iter().enumerate() {
            for e in &ort.einfahrten {
                let p = (ort.x + e.0, ort.z + e.1);
                for z in um(p) {
                    for &(t, i) in &korb[z] {
                        let c = l.netz.strassen[t as usize].punkte[i as usize];
                        if (c.0 - p.0) * (c.0 - p.0) + (c.1 - p.1) * (c.1 - p.1) < 18.0 * 18.0 {
                            g.eins(2 * n + k, seite(t as usize, i as usize));
                        }
                    }
                }
            }
        }
        let haupt = g.kopf(2 * n);
        // (an island has its own roads and a boat)
        let ab: Vec<usize> = (0..o).filter(|&k| g.kopf(2 * n + k) != haupt && !l.landschaft.insel(l.orte[k].x, l.orte[k].z)).collect();
        let zahl = |a: OrtArt| ab.iter().filter(|&&k| l.orte[k].art == a).count();
        b.zahlen.push(format!("{}: abgeschnitten {} Städte, {} Dörfer, {} Weiler, {} Einzelplätze", if gesprengt { "ohne Brückenleger" } else { "mit Brückenleger" }, zahl(OrtArt::Grossstadt) + zahl(OrtArt::Stadt), zahl(OrtArt::Dorf), zahl(OrtArt::Weiler), zahl(OrtArt::Einzel)));
        if !gesprengt && (zahl(OrtArt::Grossstadt) + zahl(OrtArt::Stadt) + zahl(OrtArt::Platz) > 0 || zahl(OrtArt::Dorf) > 6) {
            let k = ab.iter().copied().find(|&k| l.orte[k].art <= OrtArt::Dorf).unwrap_or(0);
            b.fehler.push(format!("{} Orte sind nicht zu erreichen, z. B. {} ({:.0}, {:.0})", ab.len(), l.orte[k].name, l.orte[k].x, l.orte[k].z));
        }
    }
}

/// roads cross the railway at its height
fn schienen(l: &Landstrich, b: &mut Befund) {
    let mut schlimm = 0.0f32;
    let (mut viele, mut wo) = (0, ((0.0, 0.0), 0.0));
    for u in &l.netz.uebergaenge {
        let mut best = f32::MAX;
        for &n in l.netz.korb.an(u.ort.0, u.ort.1) {
            let s = &l.netz.stuecke[n as usize];
            if s.klasse != Klasse::Bahn {
                let q = lot(u.ort.0, u.ort.1, s.a.0, s.a.1, s.b.0, s.b.1);
                if q[0] < 9.0 {
                    best = best.min((s.y[0] + (s.y[1] - s.y[0]) * q[1] - u.y).abs());
                }
            }
        }
        if best < f32::MAX {
            schlimm = schlimm.max(best);
            if best > 0.6 {
                viele += 1;
                wo = (u.ort, best);
            }
        }
    }
    b.zahlen.push(format!("{} Bahnübergänge, größter Höhenfehler {schlimm:.2} m", l.netz.uebergaenge.len()));
    if viele > 0 {
        b.fehler.push(format!("{viele} Straßen kreuzen die Schienen zu hoch oder zu tief, z. B. bei {:.0}, {:.0} um {:.1} m", wo.0.0, wo.0.1, wo.1));
    }
}

/// a road that ends on another one ends at its height, and not on a bridge (whose walls would bar the way)
fn einmuendungen(l: &Landstrich, b: &mut Befund) {
    let (mut alle, mut hoch, mut oben) = (0u32, 0u32, 0u32);
    let mut wo = ((0.0, 0.0), 0.0f32);
    for (n, s) in l.netz.strassen.iter().enumerate().filter(|s| s.1.klasse.strasse() && !s.1.rampe) {
        for k in [0, s.punkte.len() - 1] {
            let p = s.punkte[k];
            let mut best = (16.0f32, 0.0f32, false);
            for &t in l.netz.korb.an(p.0, p.1) {
                let t = &l.netz.stuecke[t as usize];
                if t.strasse as usize != n && t.klasse != Klasse::Bahn && !t.tunnel {
                    let q = lot(p.0, p.1, t.a.0, t.a.1, t.b.0, t.b.1);
                    if q[0] < best.0 {
                        best = (q[0], t.y[0] + (t.y[1] - t.y[0]) * q[1] - s.y[k], t.bruecke);
                    }
                }
            }
            if best.0 < 16.0 {
                alle += 1;
                hoch += u32::from(best.1.abs() > 0.6);
                oben += u32::from(best.2);
                if best.1.abs() > wo.1 {
                    wo = (p, best.1.abs());
                }
            }
        }
    }
    b.zahlen.push(format!("{alle} Einmündungen, {hoch} davon mehr als 0,6 m zu hoch oder zu tief (am meisten {:.1} m bei {:.0}, {:.0}), {oben} auf einer Brücke", wo.1, wo.0.0, wo.0.1));
}

/// no house stands on a way or in the water
fn haeuser(l: &Landstrich, b: &mut Befund) {
    let (mut alle, mut weg, mut nass) = (0u32, 0u32, 0u32);
    let mut wo = (0.0, 0.0);
    for o in &l.orte {
        for t in &o.bestand.trakte {
            alle += 1;
            let mut s = false;
            for (p, q) in [(0.0, 0.0), (0.9, 0.9), (0.9, -0.9), (-0.9, 0.9), (-0.9, -0.9)] {
                let e = t.ecke(p, q);
                s |= l.netz.nah(o.x + e.0, o.z + e.1, 0.0) < 0.3;
            }
            if s {
                weg += 1;
                wo = (o.x + t.x, o.z + t.z);
            }
            nass += u32::from(l.wasser.nass(o.x + t.x, o.z + t.z, 0.0));
        }
    }
    b.zahlen.push(format!("{alle} Trakte, {weg} auf einem Weg, {nass} im Wasser"));
    if weg * 300 > alle || nass * 600 > alle {
        b.fehler.push(format!("{weg} Trakte stehen auf einem Weg (z. B. bei {:.0}, {:.0}), {nass} im Wasser", wo.0, wo.1));
    }
}

/// how far the ways leave the ground: banks and cuttings
fn hoehen(l: &Landstrich, b: &mut Befund) {
    for k in crate::netz::klassen() {
        let mut v: Vec<f32> = Vec::new();
        for s in l.netz.strassen.iter().filter(|s| s.klasse == k) {
            for i in (0..s.punkte.len()).step_by(4) {
                if !s.bruecke[i] && !s.tunnel[i] {
                    v.push(s.y[i] - l.offen(s.punkte[i].0, s.punkte[i].1));
                }
            }
        }
        if v.is_empty() {
            continue;
        }
        v.sort_by(f32::total_cmp);
        let q = |t: f32| v[((v.len() - 1) as f32 * t) as usize];
        b.zahlen.push(format!("{k:?}: über dem Grund {:.1} (1 %), {:.1} (Mitte), {:.1} (99 %), {:.1} .. {:.1}", q(0.01), q(0.5), q(0.99), v[0], v[v.len() - 1]));
    }
    // (how much of the roads is too steep to drive with pleasure, at all)
    let (mut lang, mut steil, mut zu) = (0.0f32, 0.0f32, 0.0f32);
    let mut wo = ((0.0, 0.0), 0.0f32);
    for t in l.netz.stuecke.iter().filter(|t| t.klasse != Klasse::Bahn) {
        let d = crate::math::sqrt((t.a.0 - t.b.0) * (t.a.0 - t.b.0) + (t.a.1 - t.b.1) * (t.a.1 - t.b.1));
        let s = (t.y[1] - t.y[0]).abs() / d.max(0.5);
        lang += d;
        if s > 0.3 { steil += d; }
        if s > 0.45 { zu += d; }
        if s > wo.1 && d > 2.0 { wo = (t.a, s); }
    }
    b.zahlen.push(format!("Straßen: {:.0} km, über 30 % steil {:.2} km, über 45 % {:.2} km; am steilsten {:.0} % bei {:.0}, {:.0}", lang / 1000.0, steil / 1000.0, zu / 1000.0, wo.1 * 100.0, wo.0.0, wo.0.1));
    if zu > 0.002 * lang {
        b.fehler.push(format!("{:.1} km Straße sind steiler als 45 %", zu / 1000.0));
    }
    for k in crate::netz::klassen() {
        let v: Vec<f32> = l.netz.tunnel.iter().filter(|t| t.klasse == k).map(|t| t.linie.windows(2).map(|w| crate::math::sqrt((w[0].0.0 - w[1].0.0) * (w[0].0.0 - w[1].0.0) + (w[0].0.1 - w[1].0.1) * (w[0].0.1 - w[1].0.1))).sum()).collect();
        if !v.is_empty() {
            b.zahlen.push(format!("{k:?}: {} Tunnel, zusammen {:.1} km, der längste {:.0} m", v.len(), v.iter().sum::<f32>() / 1000.0, v.iter().fold(0.0f32, |a, b| a.max(*b))));
        }
    }
    let lang = l.netz.bruecken.iter().filter_map(|b| b.luecke.map(|q| q[1] - q[0])).fold((f32::MAX, 0.0f32), |s, v| (s.0.min(v), s.1.max(v)));
    b.zahlen.push(format!("gesprengte Brücken: {}, Lücken {:.1} bis {:.1} m", l.netz.bruecken.iter().filter(|b| b.luecke.is_some()).count(), lang.0, lang.1));
    if lang.1 > 24.0 {
        b.fehler.push(format!("eine Lücke ist {:.1} m weit, kein Brückenleger reicht hinüber", lang.1));
    }
}

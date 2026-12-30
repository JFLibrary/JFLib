//! What must hold for every place: nothing on a street, nothing in the water, streets that hang together, a barracks for every town.

use super::geo::*;
use super::linien::{Netz, Raster};
use super::Auftrag;
use crate::orte::OrtArt;
use crate::typen::*;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Befund {
    pub haeuser: u32,
    pub trakte: u32,
    /// wings on a carriageway, in the water, inside a wing of another house
    pub auf_strasse: u32,
    pub im_wasser: u32,
    pub ineinander: u32,
    /// homes farther than 110 m from any street
    pub abseits: u32,
    /// roads of the region that find no street
    pub ohne_anschluss: u32,
    /// how much of all streets hangs together (0 .. 1)
    pub zusammen: f32,
    /// not a number, or far outside
    pub kaputt: u32,
    /// a town without its barracks, or one that lacks its gate, its places, its landing place
    pub kaserne: u32,
    pub rampe: bool,
    /// large grounds with water under them
    pub grund_nass: u32,
    /// streets over water without a bridge
    pub ohne_bruecke: u32,
    pub strassen_km: f32,
}

impl Befund {
    pub fn gut(&self) -> bool {
        self.auf_strasse == 0 && self.im_wasser == 0 && self.kaputt == 0 && self.grund_nass == 0 && self.kaserne == 0 && self.ohne_anschluss == 0 && self.zusammen > 0.93 && self.ineinander * 200 <= self.trakte && self.abseits * 50 <= self.haeuser + 50 && self.ohne_bruecke == 0
    }
}

pub fn pruefen(a: &Auftrag, b: &Bestand) -> Befund {
    let mut f = Befund { haeuser: b.haeuser.len() as u32, trakte: b.trakte.len() as u32, ..Befund::default() };
    let r = 1.1 * a.radius.max(20.0);
    // ---- streets in squares
    let mut sr = Raster::neu(r, 30.0);
    let mut stuecke: Vec<(P, P, f32)> = Vec::new();
    let mut netz = Netz::neu(r);
    for g in &b.gassen {
        if g.punkte.is_empty() && g.art == Gassenart::Fussweg {
            continue;
        }
        if g.punkte.iter().any(|p| !p.0.is_finite() || !p.1.is_finite() || laenge(*p) > 1.6 * r) || g.punkte.len() < 2 {
            f.kaputt += 1;
            continue;
        }
        if g.art > Gassenart::Gasse {
            continue;
        }
        netz.legen(&g.punkte, 0);
        f.strassen_km += bogenmass(&g.punkte) / 1000.0;
        for w in g.punkte.windows(2) {
            sr.ein([w[0].0.min(w[1].0) - g.halb, w[0].1.min(w[1].1) - g.halb, w[0].0.max(w[1].0) + g.halb, w[0].1.max(w[1].1) + g.halb], stuecke.len() as u32);
            stuecke.push((w[0], w[1], g.halb));
        }
    }
    // (the roads out to the region's)
    for (l, k) in &b.landwege {
        netz.legen(l, 0);
        f.strassen_km += bogenmass(l) / 1000.0;
        for w in l.windows(2) {
            let h = k.halb();
            sr.ein([w[0].0.min(w[1].0) - h, w[0].1.min(w[1].1) - h, w[0].0.max(w[1].0) + h, w[0].1.max(w[1].1) + h], stuecke.len() as u32);
            stuecke.push((w[0], w[1], h));
        }
    }
    // ---- do they hang together (each piece's length by its part)
    let t = netz.teile();
    let mut laengen: Vec<(u32, f32)> = netz.k.iter().map(|k| (t[k.a as usize], abstand(netz.p[k.a as usize], netz.p[k.b as usize]))).collect();
    laengen.sort_unstable_by_key(|x| x.0);
    let (mut ganz, mut best, mut summe, mut wer) = (0.0f32, 0.0f32, 0.0f32, u32::MAX);
    for (w, l) in laengen {
        if w != wer {
            (wer, summe) = (w, 0.0);
        }
        summe += l;
        ganz += l;
        best = best.max(summe);
    }
    f.zusammen = if ganz > 0.0 { best / ganz } else { 1.0 };
    for (p, _) in a.einfahrten {
        let nah = b.gassen.iter().filter(|g| g.punkte.len() > 1 && (g.art != Gassenart::Fussweg || a.art == OrtArt::Einzel)).map(|g| &g.punkte).chain(b.landwege.iter().map(|l| &l.0)).any(|l| an_linie(l, *p).0 < 2.5);
        f.ohne_anschluss += u32::from(!nah);
    }
    // ---- houses
    let mut hr = Raster::neu(r, 24.0);
    let mut kisten_v: Vec<(P, P, f32, f32, u32)> = Vec::new();
    for (nr, h) in b.haeuser.iter().enumerate() {
        let mut nah = f32::MAX;
        for t in b.teile(h) {
            if !t.x.is_finite() || !t.z.is_finite() || !t.breit.is_finite() || !t.tief.is_finite() || !t.first().is_finite() || laenge((t.x, t.z)) > 1.3 * r || t.breit <= 0.0 || t.tief <= 0.0 || (laenge(t.hin) - 1.0).abs() > 0.02 {
                f.kaputt += 1;
                continue;
            }
            if t.ab > 0.1 {
                continue;
            }
            let (m, u) = ((t.x, t.z), (-t.hin.1, t.hin.0));
            let (ha, hb) = (0.5 * t.breit, 0.5 * t.tief);
            let w = laenge((ha, hb)) + 1.0;
            let weit = 120.0f32;
            if sr.irgend([m.0 - w, m.1 - w, m.0 + w, m.1 + w], |n| { let s = &stuecke[n as usize]; kiste_stueck(m, u, ha, hb, s.0, s.1) < s.2 - 0.25 }) {
                f.auf_strasse += 1;
            }
            if nah > 110.0 {
                sr.irgend([m.0 - weit, m.1 - weit, m.0 + weit, m.1 + weit], |n| { let s = &stuecke[n as usize]; nah = nah.min(crate::noise::sqrt_fast(lot(m, s.0, s.1).0)); nah < 60.0 });
            }
            if [(0.0, 0.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)].iter().any(|e| { let q = t.ecke(0.98 * e.0, 0.98 * e.1); (a.wasser)(q.0, q.1) < 0.0 }) && !matches!(h.art, Hausart::Wassermuehle | Hausart::Kran) {
                f.im_wasser += 1;
            }
            let k = kisten_v.len() as u32;
            // (corners that meet at a bend of a street do not count)
            if hr.irgend([m.0 - w, m.1 - w, m.0 + w, m.1 + w], |n| { let q = &kisten_v[n as usize]; q.4 != nr as u32 && kisten(m, u, ha, hb, q.0, q.1, q.2, q.3, (0.34 * ha.min(hb)).max(0.4)) && kisten(q.0, q.1, q.2, q.3, m, u, ha, hb, (0.34 * q.2.min(q.3)).max(0.4)) }) {
                f.ineinander += 1;
            }
            kisten_v.push((m, u, ha, hb, nr as u32));
            hr.ein([m.0 - w, m.1 - w, m.0 + w, m.1 + w], k);
        }
        if nah > 110.0 && a.art != OrtArt::Einzel && h.art <= Hausart::Hochhaus {
            f.abseits += 1;
        }
    }
    for p in b.flaechen.iter().flat_map(|x| &x.ecken).chain(b.zaeune.iter().flat_map(|z| &z.punkte)).chain(b.gleise.iter().flatten()).chain(&b.umriss) {
        if !p.0.is_finite() || !p.1.is_finite() || laenge(*p) > 1.6 * r {
            f.kaputt += 1;
        }
    }
    // ---- no yard, square or works ground lies over a river
    for x in b.flaechen.iter().filter(|x| matches!(x.art, Grund::Asphalt | Grund::Beton | Grund::Parkplatz | Grund::Exerzierplatz | Grund::Lagerplatz | Grund::Pflaster)) {
        let k = kasten(&x.ecken);
        let v = innen(k.u);
        let (nx, ny) = ((k.lang / 14.0) as i32 + 1, (k.kurz / 14.0) as i32 + 1);
        let mut nass = 0;
        for i in 0..=nx {
            for j in 0..=ny {
                let q = hin(hin(k.m, k.u, (i as f32 / nx as f32 - 0.5) * k.lang), v, (j as f32 / ny as f32 - 0.5) * k.kurz);
                nass += i32::from((a.wasser)(q.0, q.1) < -1.0 && drin(&x.ecken, q));
            }
        }
        f.grund_nass += u32::from(nass > 2);
    }
    // ---- bridges
    for (n, g) in b.gassen.iter().enumerate() {
        if g.art > Gassenart::Gasse {
            continue;
        }
        for q in gleichmaessig(&g.punkte, 3.0) {
            if (a.wasser)(q.0, q.1) < -0.5 && !b.bruecken.iter().any(|x| x.gasse == n as u32 && an_linie(&x.linie, q).0 < 3.0) {
                f.ohne_bruecke += 1;
                break;
            }
        }
    }
    // ---- the barracks
    if matches!(a.art, OrtArt::Grossstadt | OrtArt::Stadt) {
        let gut = b.kaserne.as_ref().is_some_and(|k| {
            f.rampe = k.rampe.is_some();
            let strasse = b.gassen.iter().filter(|g| g.art <= Gassenart::Gasse).map(|g| an_linie(&g.punkte, k.tor).0).fold(f32::MAX, f32::min);
            let frei = !kisten_v.iter().any(|q| { let d = minus(k.landeplatz.0, q.0); skalar(d, q.1).abs() < q.2 + 0.8 * k.landeplatz.1 && skalar(d, innen(q.1)).abs() < q.3 + 0.8 * k.landeplatz.1 });
            k.plaetze.len() >= 6 && strasse < 12.0 && frei && drin(&k.ecken, k.fahne) && k.landeplatz.1 >= 14.0
        });
        f.kaserne = u32::from(!gut);
    }
    f
}

/// how far a place's built-up edge is from a circle: the spread of its distance from the middle over all directions, as a share of the mean (a circle 0, one
/// with arms along its roads 0.3 and more)
pub fn rand_streuung(o: &crate::orte::Ort) -> f32 {
    use crate::math::{atan2, sqrt};
    const RICHTUNGEN: usize = 144;
    let zahl = o.bestand.trakte.len().max(1) as f32;
    let m = o.bestand.trakte.iter().fold((0.0f32, 0.0f32), |a, t| (a.0 + t.x / zahl, a.1 + t.z / zahl));
    let mut r = [0.0f32; RICHTUNGEN];
    for t in &o.bestand.trakte {
        let d = (t.x - m.0, t.z - m.1);
        let k = ((atan2(d.1, d.0) / core::f32::consts::TAU + 1.0) * RICHTUNGEN as f32) as usize % RICHTUNGEN;
        r[k] = r[k].max(sqrt(d.0 * d.0 + d.1 * d.1));
    }
    let mittel = r.iter().sum::<f32>() / RICHTUNGEN as f32;
    sqrt(r.iter().map(|x| (x - mittel) * (x - mittel)).sum::<f32>() / RICHTUNGEN as f32) / mittel.max(1.0)
}

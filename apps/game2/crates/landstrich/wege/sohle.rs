//! The streets' heights, and the ground that is made to fit them.  A street of a place has a profile along its middle: the ground's own, smoothed; level in
//! its junctions; on from the bridges' ends.  Across it is level: so what is drawn, what one drives on and the ground under it are the same.  The ground
//! lies under the surface and comes back to what it was within some metres beside it (Landstrich::hoehe asks `sohle`).  The region's roads have their
//! heights and banks from netz.rs; here only their junctions, whose surface lies between several of them, make the ground fit.

use super::*;
use crate::noise::smooth;
use crate::{Landstrich, Werk};
use alloc::vec;

/// so far beside a street the ground is what it was
const WEIT: f32 = 6.5;
/// so far under the surface the ground lies
const TIEFE: f32 = HUB + 0.02;

impl Wegenetz {
    /// the heights of the places' streets (the net's junctions are known, their outlines not yet)
    pub(super) fn profile(&mut self, l: &Landstrich, werk: &Werk) {
        let w = &*self;
        let eigene = |k: &Kante| k.ort != KEINER && k.strasse();
        // ---- the junctions: as high as the region's road or the deck that is there, else as the ground about them
        let knoten: Vec<f32> = werk.alle(w.knoten.len(), &|n| {
            let kn = &w.knoten[n];
            if !kn.arme.iter().any(|a| eigene(&w.kanten[a.kante as usize])) {
                return f32::NAN;
            }
            for a in &kn.arme {
                let k = &w.kanten[a.kante as usize];
                let y = k.hoehe(if a.hinten { k.lang() } else { 0.0 });
                if !y.is_nan() {
                    return y;
                }
            }
            // (right beside a railway: as high as its rails, over which one of its streets goes)
            for a in &kn.arme {
                let k = &w.kanten[a.kante as usize];
                if !eigene(k) {
                    continue;
                }
                let nah = w.ueber_gleise(l, k).into_iter().map(|q| (if a.hinten { k.lang() - q.0 } else { q.0 }, q)).find(|(d, q)| *d < q.2 + 12.0);
                if let Some((_, q)) = nah {
                    return q.1;
                }
            }
            let p = plus(kn.um, kn.p);
            let boden = |x: f32, z: f32| l.hoehe(p.0 + x, p.1 + z);
            (2.0 * boden(0.0, 0.0) + boden(6.0, 0.0) + boden(-6.0, 0.0) + boden(0.0, 6.0) + boden(0.0, -6.0)) / 6.0 + HUB
        });
        type Neu = (Vec<P>, Vec<f32>, Vec<f32>);
        let neu: Vec<Option<Neu>> = werk.alle(w.kanten.len(), &|n| {
            let k = &w.kanten[n];
            if !eigene(k) {
                return None;
            }
            // (how far the junctions at its ends reach, roughly: as broad as the broadest that comes there)
            let lang = k.lang();
            let breit = k.breit();
            let eben = [0, 1].map(|e| {
                let nr = k.knoten[e];
                if nr == KEINER { return 0.0 }
                let r = w.knoten[nr as usize].arme.iter().map(|a| a.kante as usize).filter(|a| *a != n && w.kanten[*a].strasse()).map(|a| w.kanten[a].breit()).fold(0.0f32, f32::max);
                // (nothing but this one: one turns there)
                if w.knoten[nr as usize].insel > 0.0 { return form::KREISEL_AB.min(0.45 * lang) }
                (if r > 0.0 { r + 5.0 } else { 9.0 }).min(0.36 * lang)
            });
            // ---- points close enough for the ground
            let mut punkte: Vec<P> = Vec::new();
            let mut fest: Vec<f32> = Vec::new();
            for i in 0..k.punkte.len() {
                if i > 0 {
                    let (a, b) = (k.punkte[i - 1], k.punkte[i]);
                    let z = (abstand(a, b) / 7.0) as usize + 1;
                    let mitten = |y: &[f32], t: f32| if y.is_empty() { f32::NAN } else { y[i - 1] + (y[i] - y[i - 1]) * t };
                    for q in 1..z {
                        let t = q as f32 / z as f32;
                        punkte.push(mi(a, b, t));
                        fest.push(mitten(&k.y, t));
                    }
                }
                punkte.push(k.punkte[i]);
                fest.push(k.y.get(i).copied().unwrap_or(f32::NAN));
            }
            let s = laengen(&punkte);
            let m = punkte.len();
            // ---- the ground along it: over all of its breadth, then smooth
            let grund: Vec<f32> = (0..m).map(|i| {
                let d = einheit(minus(punkte[(i + 1).min(m - 1)], punkte[i.saturating_sub(1)]));
                let q = [-0.8f32, 0.0, 0.8].map(|t| { let p = plus(k.um, hin(punkte[i], innen(d), t * breit)); l.hoehe(p.0, p.1) });
                0.25 * (q[0] + q[2]) + 0.5 * q[1] + HUB
            }).collect();
            let glatt: Vec<f32> = (0..m).map(|i| {
                let (mut v, mut g) = (0.0, 0.0);
                for j in (0..=i).rev().take_while(|j| s[i] - s[*j] < 14.0).chain((i + 1..m).take_while(|j| s[*j] - s[i] < 14.0)) {
                    let w = 14.0 - (s[i] - s[j]).abs();
                    v += w * grund[j];
                    g += w;
                }
                if g > 0.0 { v / g } else { grund[i] }
            }).collect();
            // ---- what it has to go through: [how far along, how high]
            let an = |x: f32| { let i = s.partition_point(|v| *v < x).clamp(1, m - 1); let t = if s[i] - s[i - 1] > 1e-5 { ((x - s[i - 1]) / (s[i] - s[i - 1])).clamp(0.0, 1.0) } else { 0.0 }; glatt[i - 1] + (glatt[i] - glatt[i - 1]) * t };
            let erste = (0..m).find(|&i| !fest[i].is_nan()).map(|i| s[i]);
            let letzte = (0..m).rev().find(|&i| !fest[i].is_nan()).map(|i| s[i]);
            let (y0, y1) = (k.knoten[0], k.knoten[1]);
            let hoehe = |nr: u32, x: f32| if nr == KEINER { an(x) } else { let y = knoten[nr as usize]; if y.is_nan() { an(x) } else { y } };
            let (y0, y1) = (hoehe(y0, 0.0), hoehe(y1, lang));
            // (short and steep: less of it is level)
            let eben = { let e = ((lang - (y1 - y0).abs() / 0.075) * 0.5).max(0.0); eben.map(|x| x.min(e)) };
            let e0 = erste.map_or(eben[0], |x| eben[0].min(0.6 * x));
            let e1 = lang - letzte.map_or(eben[1], |x| eben[1].min(0.6 * (lang - x)));
            let mut halt: Vec<(f32, f32)> = vec![(e0, y0)];
            halt.extend((0..m).filter(|&i| !fest[i].is_nan()).map(|i| (s[i], fest[i])));
            halt.push((e1.max(e0), y1));
            // (over a railway flush with its rails)
            for (sc, y, weit, _) in w.ueber_gleise(l, k) {
                let (a, b) = ((sc - weit).max(0.0), (sc + weit).min(lang));
                if (0..m).all(|i| fest[i].is_nan() || s[i] < a || s[i] > b) {
                    halt.retain(|h| h.0 < a - 0.5 || h.0 > b + 0.5);
                    halt.extend([(a, y), (b, y)]);
                    // (its ends stay as high as the junctions are)
                    if a > 1.0 && !halt.iter().any(|h| h.0 < a) { halt.push((0.0, y0)); }
                    if b < lang - 1.0 && !halt.iter().any(|h| h.0 > b) { halt.push((lang, y1)); }
                }
            }
            halt.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            let (erst, letzt) = (halt[0], halt[halt.len() - 1]);
            let y: Vec<f32> = (0..m).map(|i| {
                if !fest[i].is_nan() {
                    return fest[i];
                }
                let x = s[i];
                if x <= erst.0 { return erst.1 }
                if x >= letzt.0 { return letzt.1 }
                let q = halt.partition_point(|h| h.0 < x).clamp(1, halt.len() - 1);
                let ((a, ya), (b, yb)) = (halt[q - 1], halt[q]);
                let t = if b - a > 1e-3 { (x - a) / (b - a) } else { 0.0 };
                // (its own ground, moved so that it goes through both; none of its bumps right at them)
                let nah = smooth(0.0, 10.0, x - a) * smooth(0.0, 10.0, b - x);
                let gerade = ya + (yb - ya) * t;
                let eigen = glatt[i] + (ya - an(a)) * (1.0 - t) + (yb - an(b)) * t;
                gerade + (eigen - gerade) * nah.max(0.15)
            }).collect();
            Some((punkte, s, y))
        });
        for (k, n) in self.kanten.iter_mut().zip(neu) {
            if let Some((p, s, y)) = n {
                (k.punkte, k.s, k.y) = (p, s, y);
            }
        }
        // (a street's junctions lie at that height exactly)
        for (k, y) in self.knoten.iter_mut().zip(knoten) {
            k.y = y;
        }
    }

    /// where a street of a place crosses railways on one level: how far along it, how high the rails are, so far on both sides it is level; the
    /// crossing itself
    fn ueber_gleise(&self, l: &Landstrich, k: &Kante) -> Vec<(f32, f32, f32, crate::netz::Uebergang)> {
        let mut out: Vec<(f32, f32, f32, crate::netz::Uebergang)> = Vec::new();
        for i in 1..k.punkte.len() {
            let (a, b) = (plus(k.punkte[i - 1], k.um), plus(k.punkte[i], k.um));
            for n in l.netz.korb.kasten([a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]) {
                let t = &l.netz.stuecke[n as usize];
                if t.klasse != Klasse::Bahn || t.tunnel {
                    continue;
                }
                let Some((u, v)) = schnitt(a, b, t.a, t.b) else { continue };
                let s = k.s[i - 1] + (k.s[i] - k.s[i - 1]) * u;
                let (p, y) = (mi(a, b, u), t.y[0] + (t.y[1] - t.y[0]) * v);
                // (high over it a train goes over a bridge; on the street's own bridge too)
                if y - l.hoehe(p.0, p.1) > 4.6 || k.oben(s) || out.iter().any(|o| (o.0 - s).abs() < 4.0) {
                    continue;
                }
                let (d, g) = (einheit(minus(b, a)), einheit(minus(t.b, t.a)));
                let sinus = kreuz(d, g).abs().max(0.4);
                out.push((s, y, (t.halb + 1.0) / sinus + 1.0, crate::netz::Uebergang { ort: p, hin: d, y, halb: k.breite(s)[0] }));
            }
        }
        out
    }

    /// the level crossings of the places' streets, as the region's (Netz::uebergaenge)
    pub(crate) fn uebergaenge(&self, l: &Landstrich) -> Vec<crate::netz::Uebergang> {
        self.kanten.iter().filter(|k| k.ort != KEINER && k.strasse()).flat_map(|k| self.ueber_gleise(l, k)).map(|q| q.3).collect()
    }

    /// where the ground has to fit: the streets' pieces, the junctions' triangles
    pub(super) fn sohlen_verzeichnen(&mut self, werk: &Werk) {
        let mut stuecke = Vec::new();
        let mut kaesten = Vec::new();
        for (i, k) in self.kanten.iter().enumerate().filter(|k| k.1.ort != KEINER && !k.1.y.is_empty()) {
            let r = k.breit() + WEIT;
            for q in 1..k.punkte.len() {
                if k.y[q - 1].is_nan() || k.y[q].is_nan() {
                    continue;
                }
                let (a, b) = (k.punkte[q - 1], k.punkte[q]);
                stuecke.push((i as u32, q as u32));
                kaesten.push([k.um.0 + a.0.min(b.0) - r, k.um.1 + a.1.min(b.1) - r, k.um.0 + a.0.max(b.0) + r, k.um.1 + a.1.max(b.1) + r]);
            }
        }
        self.sohlenkorb = Verzeichnis::mit(25.0, &kaesten);
        self.sohlen = stuecke;
        // (a level junction needs none)
        let drei: Vec<Vec<[[f32; 3]; 3]>> = werk.alle(self.knoten.len(), &|n| {
            let kn = &self.knoten[n];
            if kn.zahl == 0 || kn.y.is_nan() || self.form(n).ecken().all(|e| e.innen.iter().all(|p| (p[2] - kn.y).abs() < 0.008)) {
                return Vec::new();
            }
            let (p, d) = self.form(n).dreiecke();
            d.into_iter().map(|t| t.map(|i| p[i as usize])).collect()
        });
        for (k, d) in self.knoten.iter_mut().zip(drei) {
            k.drei = (self.drei.len() as u32, d.len() as u16);
            self.drei.extend(d);
        }
    }

    /// the ground at a place, given what it would be without streets
    pub fn sohle(&self, x: f32, z: f32, h: f32) -> f32 {
        if self.kanten.is_empty() {
            return h;
        }
        // ---- in a junction: right under its surface
        for &n in self.knotenkorb.an(x, z) {
            let kn = &self.knoten[n as usize];
            let q = (x - kn.um.0 - kn.p.0, z - kn.um.1 - kn.p.1);
            if kn.y.is_nan() || q.0 * q.0 + q.1 * q.1 > kn.r * kn.r {
                continue;
            }
            if let Some((_, y, _, _)) = self.form(n as usize).an(q) {
                return y - TIEFE;
            }
        }
        // ---- on a street and beside it
        let (mut summe, mut gewicht, mut stark) = (0.0f32, 0.0f32, 0.0f32);
        let mut unter = f32::MAX;
        let hier = self.sohlenkorb.an(x, z);
        let mut n = 0;
        while n < hier.len() {
            // (of an edge its nearest piece: they lie one after the other)
            let i = self.sohlen[hier[n] as usize].0;
            let k = &self.kanten[i as usize];
            let mut best = (f32::MAX, 0usize, 0.0f32);
            while n < hier.len() && self.sohlen[hier[n] as usize].0 == i {
                let q = self.sohlen[hier[n] as usize].1 as usize;
                n += 1;
                let (d, t) = lot((x, z), plus(k.punkte[q - 1], k.um), plus(k.punkte[q], k.um));
                if d < best.0 {
                    best = (d, q, t);
                }
            }
            let (d, q, t) = best;
            if d > (k.breit() + WEIT) * (k.breit() + WEIT) {
                continue;
            }
            // (beyond its end the others that meet there rule)
            let s = k.s[q - 1] + (k.s[q] - k.s[q - 1]) * t;
            let ende = if s <= 0.01 { 0 } else if s >= k.lang() - 0.01 { 1 } else { 2 };
            if ende < 2 && k.knoten[ende] != KEINER {
                // (in the bend between two of a place's own streets both do)
                let kn = &self.knoten[k.knoten[ende] as usize];
                if kn.arme.len() > 1 && !(kn.art == Knotenart::Uebergang && kn.arme.iter().all(|a| self.kanten[a.kante as usize].ort != KEINER)) {
                    continue;
                }
            }
            let r = k.breite(s);
            let d = sqrt_fast(d) - r[0] - r[1];
            let y = k.y[q - 1] + (k.y[q] - k.y[q - 1]) * t;
            if k.hoch.iter().any(|h| s > h[0] + 0.05 && s < h[1] - 0.05) {
                // (under a deck it stays below it)
                if d < 1.0 {
                    unter = unter.min(y - 0.30 + 0.4 * d.max(0.0));
                }
                continue;
            }
            if d > WEIT {
                continue;
            }
            // (behind a pavement up to its edge; beside a lane without one it stays under it for a step)
            let soll = if d <= 0.0 { y - TIEFE } else if r[1] > 0.3 { y + 0.04 } else { y - TIEFE + 0.04 * (d - 1.0).max(0.0) };
            let nah = 1.0 - d.max(0.0) / WEIT;
            let g = nah * nah / ((d.max(0.0) + 0.15) * (d.max(0.0) + 0.15));
            summe += g * soll;
            gewicht += g;
            stark = stark.max(smooth(WEIT, 0.8, d));
        }
        let h = if gewicht > 0.0 { h + (summe / gewicht - h) * stark } else { h };
        h.min(unter)
    }
}

fn laengen(p: &[P]) -> Vec<f32> {
    let mut w = 0.0;
    p.iter().enumerate().map(|(i, q)| { if i > 0 { w += abstand(p[i - 1], *q); } w }).collect()
}

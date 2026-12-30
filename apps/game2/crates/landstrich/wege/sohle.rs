//! The streets' heights, and the ground that is made to fit them.  A street of a place has a profile along its middle: the ground's own, smoothed; level in
//! its junctions; on from the bridges' ends.  Across it is level: so what is drawn, what one drives on and the ground under it are the same.  The ground
//! lies under the surface and comes back to what it was within some metres beside it (Landstrich::hoehe asks `sohle`).  The region's roads have their
//! heights and banks from netz.rs; here only their junctions, whose surface lies between several of them, make the ground fit.

use super::*;
use crate::noise::smooth;
use crate::{Landstrich, Werk};
use alloc::vec;

/// so far beside a street the ground is what it was; beside one that climbs to a bridge at most
const WEIT: f32 = 6.5;
const WEIT_AUF: f32 = 17.0;
/// how steep a street climbs to a bridge or a level crossing that lies higher than its ground
const AUFFAHRT: f32 = crate::bruecken::AUFFAHRT;
/// so far under the surface the ground lies
const TIEFE: f32 = HUB + 0.02;

/// a place's own tracks across its streets: slabs as at the line's, where they lie squarely; grooves in the paving elsewhere (the picture's schienen.rs)
fn ueber_hofgleise(l: &Landstrich, o: &crate::orte::Ort, k: &Kante, out: &mut Vec<Bahnstelle>) {
    let breit = crate::geo::kasten(&k.punkte);
    let fern = |a: P, b: P| a.0.max(b.0) < breit[0] || a.0.min(b.0) > breit[2] || a.1.max(b.1) < breit[1] || a.1.min(b.1) > breit[3];
    for g in o.bestand.gleise.iter().filter(|g| g.len() > 1) {
        for w in g.windows(2) {
            let (c, d) = (minus(plus(w[0], (o.x, o.z)), k.um), minus(plus(w[1], (o.x, o.z)), k.um));
            if fern(c, d) {
                continue;
            }
            for i in 1..k.punkte.len() {
                let (a, b) = (k.punkte[i - 1], k.punkte[i]);
                let Some((u, _)) = schnitt(a, b, c, d) else { continue };
                let s = k.s[i - 1] + (k.s[i] - k.s[i - 1]) * u;
                let mut x = Bahnstelle { s, von: s, bis: s, gleis: einheit(minus(d, c)), y: 0.0, steigt: 0.0, neben: 0.0, folgt: true, vor: [0.0; 2] };
                let (sinus, cot) = x.schraeg(einheit(minus(b, a)));
                let [halb, seite] = k.breite(s);
                let weg = PLATTENRAND / sinus + (halb + seite) * cot.abs() + 0.5;
                (x.von, x.bis) = (s - weg, s + weg);
                if k.oben(s) || sinus < 0.9 || x.von < k.ab[0] || x.bis > k.lang() - k.ab[1] || out.iter().any(|o| (o.s - s).abs() < o.neben + 2.0 * PLATTENRAND + 0.4) {
                    continue;
                }
                let p = plus(mi(a, b, u), k.um);
                let h = k.hoehe(s);
                x.y = if h.is_nan() { l.hoehe(p.0, p.1) + super::HUB } else { h };
                out.push(x);
            }
        }
    }
}

/// tracks that lie beside each other share one barrier, one line to stop at; the way's own surface between two reaches half way
fn gruppen(b: &mut [Bahnstelle]) {
    let mut i = 0;
    while i < b.len() {
        let mut j = i + 1;
        while j < b.len() && b[j].s - b[j - 1].s < 20.0 {
            j += 1;
        }
        for q in i + 1..j {
            let m = 0.5 * (b[q - 1].s + b[q].s + b[q - 1].neben - b[q].neben);
            b[q - 1].bis = b[q - 1].bis.min(m);
            b[q].von = b[q].von.max(m);
        }
        if let Some(f) = (i..j).find(|q| !b[*q].folgt) {
            let (von, bis) = (b[i].s, b[j - 1].s);
            for q in &mut b[i..j] {
                q.folgt = true;
            }
            b[f].folgt = false;
            b[f].vor = [b[f].s - von, bis - b[f].s];
        }
        i = j;
    }
}

impl Wegenetz {
    /// the heights of the places' streets (the net's junctions are known, their outlines not yet)
    pub(super) fn profile(&mut self, l: &Landstrich, werk: &Werk) {
        let w = &*self;
        let eigene = |k: &Kante| k.ort != KEINER && k.strasse();
        // ---- the junctions: as high as the region's road or the deck that is there, else as the ground about them
        let mit_boden: Vec<(f32, bool)> = werk.alle(w.knoten.len(), &|n| {
            let kn = &w.knoten[n];
            if !kn.arme.iter().any(|a| eigene(&w.kanten[a.kante as usize])) {
                return (f32::NAN, true);
            }
            for a in &kn.arme {
                let k = &w.kanten[a.kante as usize];
                let y = k.hoehe(if a.hinten { k.lang() } else { 0.0 });
                if !y.is_nan() {
                    return (y, true);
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
                    return (q.1, true);
                }
            }
            let p = plus(kn.um, kn.p);
            let boden = |x: f32, z: f32| l.hoehe(p.0 + x, p.1 + z);
            ((2.0 * boden(0.0, 0.0) + boden(6.0, 0.0) + boden(-6.0, 0.0) + boden(0.0, 6.0) + boden(0.0, -6.0)) / 6.0 + HUB, false)
        });
        // ---- a bridge lies higher than the ground on its bank: the streets climb to it, over the next junctions if they lie too near.  (from .. to, how long the
        // slope between both can be; from a deck's end: how high that is)
        let mut knoten: Vec<f32> = mit_boden.iter().map(|k| k.0).collect();
        let mut hub: Vec<f32> = vec![f32::MIN; knoten.len()];
        let mut nachbarn: Vec<(usize, usize, f32)> = Vec::new();
        let ebene = |nr: u32, n: usize| w.knoten[nr as usize].arme.iter().map(|a| a.kante as usize).filter(|a| *a != n && w.kanten[*a].strasse()).map(|a| w.kanten[a].breit() + 5.0).fold(4.0f32, f32::max);
        for (n, k) in w.kanten.iter().enumerate().filter(|k| eigene(k.1)) {
            let lang = k.lang();
            let [a, b] = k.knoten;
            let r = [a, b].map(|q| if q == KEINER { 0.0 } else { ebene(q, n) });
            let erste = (0..k.y.len()).find(|&i| !k.y[i].is_nan());
            let letzte = (0..k.y.len()).rev().find(|&i| !k.y[i].is_nan());
            if let (Some(i), Some(j)) = (erste, letzte) {
                for (q, d, y, r) in [(a, k.s[i], k.y[i], r[0]), (b, lang - k.s[j], k.y[j], r[1])] {
                    if q != KEINER {
                        hub[q as usize] = hub[q as usize].max(y - AUFFAHRT * (d - r).max(0.4 * d));
                    }
                }
            } else if a != KEINER && b != KEINER && a != b {
                nachbarn.push((a as usize, b as usize, (lang - r[0] - r[1]).max(0.4 * lang)));
            }
        }
        for _ in 0..24 {
            let mut neu = false;
            for &(a, b, l) in &nachbarn {
                for (a, b) in [(a, b), (b, a)] {
                    let h = hub[a] - AUFFAHRT * l;
                    if hub[a] > knoten[a] + 0.05 && h > hub[b] + 0.01 {
                        (hub[b], neu) = (h, true);
                    }
                }
            }
            if !neu {
                break;
            }
        }
        for ((y, h), (_, fest)) in knoten.iter_mut().zip(&hub).zip(&mit_boden) {
            if !fest && *h > *y {
                *y = *h;
            }
        }
        let knoten = knoten;
        type Neu = (Vec<P>, Vec<f32>, Vec<f32>, f32);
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
            // (from a place that lies `v` m off the ground it goes back to that: how steep, by how the ground itself runs there)
            let steil = |x: f32, nach: f32, v: f32| {
                let r = (nach - x).clamp(-70.0, 70.0);
                let eigen = if r.abs() > 1.0 { (an(x + r) - an(x)) / r.abs() } else { 0.0 };
                AUFFAHRT.max(0.03 - eigen * if v > 0.0 { 1.0 } else { -1.0 })
            };
            let mut y: Vec<f32> = (0..m).map(|i| {
                if !fest[i].is_nan() {
                    return fest[i];
                }
                let x = s[i];
                if x <= erst.0 { return erst.1 }
                if x >= letzt.0 { return letzt.1 }
                let q = halt.partition_point(|h| h.0 < x).clamp(1, halt.len() - 1);
                let ((a, ya), (b, yb)) = (halt[q - 1], halt[q]);
                let (va, vb) = (ya - an(a), yb - an(b));
                let t = if b - a > 1e-3 { (x - a) / (b - a) } else { 0.0 };
                let gerade = ya + (yb - ya) * t;
                if va.abs().max(vb.abs()) > 0.35 {
                    // (a slope and then the ground; both ends too near to each other: straight from one to the other)
                    let mut h = glatt[i] + if va.abs() > 0.35 { 0.0 } else { va * (1.0 - smooth(0.0, 0.5 * (b - a), x - a)) } + if vb.abs() > 0.35 { 0.0 } else { vb * (1.0 - smooth(0.0, 0.5 * (b - a), b - x)) };
                    for (d, e, y, v, anderes, dort) in [(x - a, a, ya, va, b, yb), (b - x, b, yb, vb, a, ya)] {
                        // (never past the other end)
                        let hin = (y - dort) / (b - a).max(0.1);
                        if v > 0.35 { h = h.max(y - steil(e, anderes, v).max(hin) * d) } else if v < -0.35 { h = h.min(y + steil(e, anderes, v).max(-hin) * d) }
                    }
                    return h;
                }
                // (its own ground, moved so that it goes through both; none of its bumps right at them)
                let nah = smooth(0.0, 10.0, x - a) * smooth(0.0, 10.0, b - x);
                let eigen = glatt[i] + va * (1.0 - t) + vb * t;
                gerade + (eigen - gerade) * nah.max(0.15)
            }).collect();
            // (no kink where a slope begins and ends)
            let ab = (0..m).map(|i| (y[i] - grund[i]).abs()).fold(0.0f32, f32::max);
            if ab > 0.35 {
                for _ in 0..3 {
                    let alt = y.clone();
                    for i in 1..m - 1 {
                        if fest[i].is_nan() && s[i] > erst.0 + 0.1 && s[i] < letzt.0 - 0.1 && !halt.iter().any(|h| (h.0 - s[i]).abs() < 3.0) {
                            y[i] = 0.5 * alt[i] + 0.25 * (alt[i - 1] + alt[i + 1]);
                        }
                    }
                }
            }
            // (the ground beside it follows as far as that needs, the river's bank does not)
            let hoch = (0..m).filter(|&i| fest[i].is_nan()).map(|i| y[i] - grund[i]).fold(0.0f32, f32::max);
            Some((punkte, s, y, (5.0 + 6.0 * hoch).clamp(WEIT, WEIT_AUF)))
        });
        for (k, n) in self.kanten.iter_mut().zip(neu) {
            if let Some((p, s, y, weit)) = n {
                (k.punkte, k.s, k.y, k.weit) = (p, s, y, weit);
            }
        }
        // (a street's junctions lie at that height exactly)
        for (k, y) in self.knoten.iter_mut().zip(knoten) {
            k.y = y;
        }
        self.zufahrten_hinab(l, werk);
    }

    /// a drive that begins where a road comes to its bridge begins as high as that: down to its ground from there
    fn zufahrten_hinab(&mut self, l: &Landstrich, werk: &Werk) {
        const HINAB: f32 = 0.10;
        let w = &*self;
        type Neu = (Vec<P>, Vec<f32>, Vec<f32>, f32);
        let neu: Vec<Option<Neu>> = werk.alle(w.kanten.len(), &|n| {
            let k = &w.kanten[n];
            if k.gasse != Some(Gassenart::Zufahrt) || k.ort == KEINER || !k.y.is_empty() || k.punkte.len() < 2 {
                return None;
            }
            let auf = [0usize, 1].map(|e| {
                let kn = w.knoten.get(k.knoten[e] as usize)?;
                let y = kn.arme.iter().filter(|a| a.kante as usize != n).map(|a| { let k = &w.kanten[a.kante as usize]; k.hoehe(if a.hinten { k.lang() } else { 0.0 }) }).find(|y| !y.is_nan())?;
                let p = plus(kn.um, kn.p);
                (y - l.hoehe(p.0, p.1) - HUB > 0.45).then_some(y)
            });
            if auf[0].is_none() && auf[1].is_none() {
                return None;
            }
            let punkte = gleichmaessig(&k.punkte, 3.0);
            let s = laengen(&punkte);
            let lang = s[s.len() - 1];
            let mut hoch = 0.0f32;
            let y: Vec<f32> = punkte.iter().zip(&s).map(|(p, s)| {
                let p = plus(*p, k.um);
                let grund = l.hoehe(p.0, p.1) + HUB;
                let y = [(auf[0], *s), (auf[1], lang - s)].iter().filter_map(|(y, d)| y.map(|y| y - HINAB * (d - 3.0).max(0.0))).fold(f32::MIN, f32::max);
                hoch = hoch.max(y - grund);
                if y > grund { y } else { grund }
            }).collect();
            Some((punkte, s, y, (5.0 + 2.0 * hoch).clamp(WEIT, 12.0)))
        });
        for (k, n) in self.kanten.iter_mut().zip(neu) {
            if let Some((p, s, y, weit)) = n {
                (k.punkte, k.s, k.y, k.weit) = (p, s, y, weit);
            }
        }
    }

    /// where a way crosses railways on one level: how far along it, how high its surface is there (flush with the rails' heads), so far on both sides it is
    /// level; the crossing itself; which way the rails run, how far beside the line two tracks lie
    fn ueber_gleise(&self, l: &Landstrich, k: &Kante) -> Vec<(f32, f32, f32, crate::netz::Uebergang)> {
        self.bahnstellen(l, k).into_iter().map(|(b, weit, u)| (b.s, b.y, weit, u)).collect()
    }

    fn bahnstellen(&self, l: &Landstrich, k: &Kante) -> Vec<(Bahnstelle, f32, crate::netz::Uebergang)> {
        let mut out: Vec<(Bahnstelle, f32, crate::netz::Uebergang)> = Vec::new();
        for i in 1..k.punkte.len() {
            let (a, b) = (plus(k.punkte[i - 1], k.um), plus(k.punkte[i], k.um));
            for n in l.netz.korb.kasten([a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]) {
                let t = &l.netz.stuecke[n as usize];
                if t.klasse != Klasse::Bahn || t.tunnel {
                    continue;
                }
                let Some((u, v)) = schnitt(a, b, t.a, t.b) else { continue };
                let s = k.s[i - 1] + (k.s[i] - k.s[i - 1]) * u;
                let (p, y) = (mi(a, b, u), t.y[0] + (t.y[1] - t.y[0]) * v + crate::netz::SCHIENENKOPF);
                if k.oben(s) || out.iter().any(|o| (o.0.s - s).abs() < 4.0) {
                    continue;
                }
                // (high over it a train goes over a bridge, the way over one of its own)
                let h = if k.ort == KEINER { k.hoehe(s) } else { l.hoehe(p.0, p.1) };
                if if k.ort == KEINER { (y - h).abs() > 1.2 } else { y - h > 4.6 } {
                    continue;
                }
                let g = einheit(minus(t.b, t.a));
                let d = einheit(minus(b, a));
                let [halb, seite] = k.breite(s);
                let steigt = (t.y[1] - t.y[0]) / crate::netz::weit(t.a, t.b).max(1.0);
                let mut b = Bahnstelle { s, von: s, bis: s, gleis: g, y, steigt: if steigt.abs() < 0.002 { 0.0 } else { steigt }, neben: if t.halb > 3.0 { 2.15 } else { 0.0 }, folgt: false, vor: [0.0; 2] };
                let (sinus, cot) = b.schraeg(d);
                // (rails that climb: the way's edges go up and down to them over so much more)
                let weg = (b.neben + PLATTENRAND) / sinus + (halb + seite) * cot.abs() + 0.8 + (12.0 * steigt.abs() * (halb + seite) / sinus).min(5.0);
                (b.von, b.bis) = ((s - weg).max(k.ab[0]), (s + weg).min(k.lang() - k.ab[1]));
                out.push((b, (weg + 0.6).max((t.halb + 1.0) / sinus + 1.0), crate::netz::Uebergang { ort: p, hin: d, y, halb }));
            }
        }
        out
    }

    /// every way hears where it crosses rails on one level
    pub(crate) fn bahn_verzeichnen(&mut self, l: &Landstrich, werk: &Werk) {
        let ich = &*self;
        let neu = werk.alle(self.kanten.len(), &|n| {
            let k = &ich.kanten[n];
            let mut b = ich.bahnstellen(l, k).into_iter().map(|b| b.0).filter(|b| b.bis > b.von + 2.0).collect::<Vec<_>>();
            if k.ort != KEINER && k.strasse() {
                ueber_hofgleise(l, &l.orte[k.ort as usize], k, &mut b);
            } else if k.ort == KEINER {
                // (a region's road beside a station)
                let q = crate::geo::kasten(&k.punkte);
                let mut hier = l.ortskorb.kasten([q[0] + k.um.0, q[1] + k.um.1, q[2] + k.um.0, q[3] + k.um.1]);
                hier.sort_unstable();
                hier.dedup();
                for o in hier.into_iter().map(|n| &l.orte[n as usize]).filter(|o| !o.bestand.gleise.is_empty()) {
                    ueber_hofgleise(l, o, k, &mut b);
                }
            }
            b.sort_unstable_by(|a, b| a.s.total_cmp(&b.s));
            gruppen(&mut b);
            b
        });
        for (k, b) in self.kanten.iter_mut().zip(neu) {
            // (nobody crosses on foot where a train does)
            k.zebra.retain(|z| b.iter().all(|b| z[1] < b.von - 1.0 || z[0] > b.bis + 1.0));
            k.bahn = b;
        }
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
            let r = k.breit() + k.weit.max(WEIT);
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

    /// is there a street of a place on the ground (no bridge) so near, or nearer; or a junction
    pub(crate) fn auf_damm(&self, x: f32, z: f32, rand: f32) -> bool {
        let hier = self.sohlenkorb.an(x, z);
        let mut n = 0;
        while n < hier.len() {
            // (of an edge its nearest piece)
            let i = self.sohlen[hier[n] as usize].0;
            let k = &self.kanten[i as usize];
            let mut best = (f32::MAX, 0.0f32);
            while n < hier.len() && self.sohlen[hier[n] as usize].0 == i {
                let q = self.sohlen[hier[n] as usize].1 as usize;
                n += 1;
                let (d, t) = lot((x, z), plus(k.punkte[q - 1], k.um), plus(k.punkte[q], k.um));
                if d < best.0 {
                    best = (d, k.s[q - 1] + (k.s[q] - k.s[q - 1]) * t);
                }
            }
            let (d, s) = best;
            let r = { let r = k.breite(s); r[0] + r[1] + rand };
            if d < r * r && !k.hoch.iter().any(|h| s > h[0] - 0.05 && s < h[1] + 0.05) {
                return true;
            }
        }
        self.knotenkorb.an(x, z).iter().any(|&n| {
            let kn = &self.knoten[n as usize];
            let q = (x - kn.um.0 - kn.p.0, z - kn.um.1 - kn.p.1);
            q.0 * q.0 + q.1 * q.1 < kn.r * kn.r && self.form(n as usize).an(q).is_some()
        })
    }

    /// the ground at a place, given what it would be without streets
    pub(crate) fn sohle(&self, x: f32, z: f32, h: f32) -> f32 {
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
            let weit = k.weit.max(WEIT);
            if d > (k.breit() + weit) * (k.breit() + weit) {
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
            // (a deck that reaches the edge's own end does so altogether: no ridge beside it where it ends)
            let lang = k.lang();
            if k.hoch.iter().any(|h| s > if h[0] < 1.2 { -1.0 } else { h[0] + 0.05 } && s < if h[1] > lang - 1.2 { lang + 1.0 } else { h[1] - 0.05 }) {
                // (under a deck it stays below its girders, but where its bearings stand)
                if d < 3.0 {
                    let rand = k.hoch.iter().map(|h| (s - h[0]).min(h[1] - s)).fold(f32::MIN, f32::max);
                    unter = unter.min(y - if rand < 1.0 { 0.30 } else { crate::netz::UNTER_DECK } + 0.55 * d.max(0.0));
                }
                continue;
            }
            if d > weit {
                continue;
            }
            // (behind a pavement up to its edge; beside a lane without one it stays under it for a step)
            let soll = if d <= 0.0 { y - TIEFE } else if r[1] > 0.3 { y + 0.04 } else { y - TIEFE + 0.04 * (d - 1.0).max(0.0) };
            let nah = 1.0 - d.max(0.0) / weit;
            let g = nah * nah / ((d.max(0.0) + 0.15) * (d.max(0.0) + 0.15));
            summe += g * soll;
            gewicht += g;
            stark = stark.max(smooth(weit, 0.8, d));
        }
        let h = if gewicht > 0.0 { h + (summe / gewicht - h) * stark } else { h };
        h.min(unter)
    }
}

fn laengen(p: &[P]) -> Vec<f32> {
    let mut w = 0.0;
    p.iter().enumerate().map(|(i, q)| { if i > 0 { w += abstand(p[i - 1], *q); } w }).collect()
}

//! The railway was there before the streets: its strip through a place stays free of them.  They cross it only at gates: squarely, well apart from each other,
//! no junction near the rails, not in a station.  Whatever a plan has drawn over the tracks is led along the strip to the next gate.

use super::geo::*;
use super::ordnen::Ordner;
use super::strassen::*;
use crate::typen::*;
use alloc::vec;
use alloc::vec::Vec;

/// so far beside the strip's edge the middle of a street runs that follows it; there the gate's junctions lie
const VOR: f32 = 18.0;
/// how far two gates are apart at least: in a town or a village, in a city
const ABSTAND: [f32; 2] = [105.0, 150.0];
/// a strip as broad as this altogether is no place to cross
const BREIT: f32 = 36.0;

/// a line of rails through a place: its middle, how broad its ground is at each point on the inner side of its direction and on the other
#[derive(Clone, Debug)]
pub struct Strecke {
    pub l: Vec<P>,
    pub halb: [Vec<f32>; 2],
    s: Vec<f32>,
}

/// a place where a street crosses: of which line, how far along it, its two ends
#[derive(Clone, Copy, Debug)]
pub struct Tor {
    pub strecke: usize,
    pub s: f32,
    pub enden: [P; 2],
}

impl Strecke {
    pub fn neu(l: Vec<P>, halb: [Vec<f32>; 2]) -> Strecke {
        let mut s = vec![0.0f32; l.len()];
        for i in 1..l.len() {
            s[i] = s[i - 1] + abstand(l[i - 1], l[i]);
        }
        Strecke { l, halb, s }
    }

    fn lang(&self) -> f32 {
        self.s[self.s.len() - 1]
    }

    /// half the strip there, on the side of an offset
    fn breit(&self, s: f32, seite: f32) -> f32 {
        let i = self.s.partition_point(|v| *v < s).clamp(1, self.s.len() - 1);
        let t = ((s - self.s[i - 1]) / (self.s[i] - self.s[i - 1]).max(1e-3)).clamp(0.0, 1.0);
        let h = &self.halb[usize::from(seite < 0.0)];
        h[i - 1] + (h[i] - h[i - 1]) * t
    }

    /// a place beside it (> 0: on the inner side of its direction)
    fn ort(&self, s: f32, ab: f32) -> P {
        let (p, d) = an_stelle(&self.l, s);
        hin(p, innen(d), ab)
    }

    /// where along it a place lies, how far beside it; None: beyond its ends or far away
    fn lage(&self, p: P) -> Option<(f32, f32)> {
        let mut best = (f32::MAX, 0usize, 0.0f32);
        for i in 1..self.l.len() {
            let (d, t) = lot(p, self.l[i - 1], self.l[i]);
            if d < best.0 {
                best = (d, i, t);
            }
        }
        let (d, i, t) = best;
        if d > 260.0 * 260.0 || (i == 1 && t <= 0.0) || (i + 1 == self.l.len() && t >= 1.0) {
            return None;
        }
        let r = einheit(minus(self.l[i], self.l[i - 1]));
        let seite = skalar(minus(p, self.l[i - 1]), innen(r));
        Some((self.s[i - 1] + (self.s[i] - self.s[i - 1]) * t, if seite >= 0.0 { crate::noise::sqrt_fast(d) } else { -crate::noise::sqrt_fast(d) }))
    }
}

pub struct Bahn<'a> {
    pub strecken: Vec<Strecke>,
    pub tore: Vec<Tor>,
    pub gross: bool,
    /// a station: on which line, from .. to nobody crosses there
    pub halt: Option<(usize, f32, f32)>,
    /// can a street's junction lie there: dry, level, no site
    pub frei: &'a dyn Fn(P) -> bool,
}

/// a loose end beside the strip: where along it, on which side
#[derive(Clone, Copy)]
struct Ende {
    s: f32,
    seite: f32,
}

/// A border (of a barracks' ground, a works', a park's) that began at a street's corner and has lost it, since the street stands a few metres aside now: it is
/// tied to the street again, else to the strip's edge.  A border with a loose end is cleared away, and the next block's houses stood in the barracks
fn grenzen_halten(netz: &mut super::linien::Netz) {
    let mut grad = alloc::vec![0u32; netz.p.len()];
    for k in netz.k.iter().filter(|k| k.a != k.b) {
        grad[k.a as usize] += 1;
        grad[k.b as usize] += 1;
    }
    let lose: Vec<P> = netz.k.iter().filter(|k| k.typ == GRENZE && k.a != k.b).flat_map(|k| [k.a, k.b]).filter(|e| grad[*e as usize] == 1).map(|e| netz.p[e as usize]).collect();
    for p in lose {
        if let Some((_, e, t)) = netz.nah(p, 15.0, KEIN_WEG).or_else(|| netz.nah(p, 60.0, GRENZE)) {
            let k = netz.k[e as usize];
            let q = mi(netz.p[k.a as usize], netz.p[k.b as usize], t);
            netz.legen(&[p, q], GRENZE);
        }
    }
}

impl Bahn<'_> {
    /// which line's strip a place lies in (`mehr`: or so near beside it): along it, beside it
    pub fn in_streifen(&self, p: P, mehr: f32) -> Option<(usize, f32, f32)> {
        self.strecken.iter().enumerate().filter_map(|(i, t)| t.lage(p).map(|(s, ab)| (i, s, ab))).filter(|&(i, s, ab)| ab.abs() < self.strecken[i].breit(s, ab) + mehr).min_by(|a, b| a.2.abs().total_cmp(&b.2.abs()))
    }

    fn am_tor(&self, i: usize, s: f32, weit: f32) -> Option<usize> {
        self.tore.iter().enumerate().filter(|t| t.1.strecke == i && (t.1.s - s).abs() < weit).min_by(|a, b| (a.1.s - s).abs().total_cmp(&(b.1.s - s).abs())).map(|t| t.0)
    }

    /// may a gate be there
    fn erlaubt(&self, i: usize, s: f32) -> Option<Tor> {
        let t = &self.strecken[i];
        if s < 22.0 || s > t.lang() - 22.0 || self.halt.is_some_and(|h| h.0 == i && s > h.1 && s < h.2) {
            return None;
        }
        let (a, b) = (t.breit(s, 1.0), t.breit(s, -1.0));
        if a + b > BREIT || self.am_tor(i, s, ABSTAND[usize::from(self.gross)]).is_some() {
            return None;
        }
        let enden = [t.ort(s, a + VOR), t.ort(s, -b - VOR)];
        // (room behind it too; no other line right behind this one)
        let gut = [(a + VOR), (a + VOR + 14.0), -(b + VOR), -(b + VOR + 14.0)].iter().all(|&ab| { let p = t.ort(s, ab); (self.frei)(p) && self.strecken.iter().enumerate().all(|(j, u)| j == i || u.lage(p).is_none_or(|(s, ab)| ab.abs() > u.breit(s, ab) + 12.0)) });
        gut.then_some(Tor { strecke: i, s, enden })
    }

    /// the gate for one who wants to cross at s: one that is there, else a new one as near as it can be
    fn tor(&mut self, i: usize, s: f32, neu: bool) -> Option<usize> {
        let nah = self.am_tor(i, s, 420.0);
        let vom = nah.map_or(f32::MAX, |n| (self.tore[n].s - s).abs());
        if vom < ABSTAND[usize::from(self.gross)] || !neu {
            return nah.filter(|_| vom < 260.0);
        }
        for k in 0..100 {
            let ab = 7.0 * ((k + 1) / 2) as f32 * if k % 2 == 0 { 1.0 } else { -1.0 };
            if ab.abs() > vom + 60.0 {
                break;
            }
            if let Some(t) = self.erlaubt(i, s + ab) {
                self.tore.push(t);
                return Some(self.tore.len() - 1);
            }
        }
        nah
    }

    /// along the strip from one place to another, then on to the gate's end: on a grid of its own, so that two that run there lie on each other
    fn entlang(&self, i: usize, seite: f32, von: f32, bis: f32) -> Vec<P> {
        let t = &self.strecken[i];
        let je = 16.0;
        let ort = |s: f32| t.ort(s, seite * (t.breit(s, seite) + VOR));
        let (a, b) = (von.min(bis), von.max(bis));
        let mut v = vec![ort(a)];
        let mut k = crate::noise::floor_i(a / je) + 1;
        while (k as f32) * je < b {
            if k as f32 * je - a > 3.0 && b - k as f32 * je > 3.0 {
                v.push(ort(k as f32 * je));
            }
            k += 1;
        }
        v.push(ort(b));
        if von > bis {
            v.reverse();
        }
        v
    }

    /// the net's streets out of the strips and through the gates.  `ein`: a corner that stays where it is (a road of the region comes in)
    pub fn ordnen(&mut self, n: &mut Ordner, ein: &dyn Fn(P) -> bool) {
        for i in 0..self.strecken.len() {
            self.eine(i, n, ein);
        }
        // ---- what the new ways have left beside the strips: junctions some steps apart are one, no two streets lie on each other
        for runde in 0..4 {
            self.gabeln(n, ein);
            let tor = |p: P| ein(p) || self.tore.iter().any(|t| t.enden.iter().any(|e| abstand(*e, p) < 1.0));
            let nah = |p: P| self.strecken.iter().any(|s| s.lage(p).is_some_and(|l| l.1.abs() < s.breit(l.0, l.1) + 60.0));
            n.netz.verschmelzen_bei(26.0, &|t| matches!(t, MARKT | GLEIS), &tor, &nah);
            n.maschen_bei(&|t| t == MARKT, &nah);
            // (where that has brought a street back into a strip: once more out of it, and what lies on each other then is one again)
            let mut nochmal = false;
            for i in 0..self.strecken.len() {
                if self.liegt(i, n) {
                    self.eine(i, n, ein);
                    nochmal = true;
                }
            }
            if runde > 0 && !nochmal {
                break;
            }
        }
        grenzen_halten(&mut n.netz);
    }

    /// does a street lie in that strip, but for the gates
    fn liegt(&self, i: usize, n: &Ordner) -> bool {
        let t = &self.strecken[i];
        n.netz.k.iter().filter(|k| k.typ < KEIN_WEG && k.typ != MARKT).any(|k| {
            let (a, b) = (n.netz.p[k.a as usize], n.netz.p[k.b as usize]);
            let z = (abstand(a, b) / 3.0) as usize + 2;
            (1..z).any(|j| t.lage(mi(a, b, j as f32 / z as f32)).is_some_and(|(s, ab)| ab.abs() < t.breit(s, ab) - 0.2))
                && !self.tore.iter().filter(|x| x.strecke == i).any(|x| [a, b].iter().all(|p| lot(*p, x.enden[0], x.enden[1]).0 < 2.0 * 2.0))
        })
    }

    /// the street that runs along the strip at a gate already, a bit farther out: the gate leads to it.  Where a line from its middle outward meets it
    fn draussen(&self, i: usize, n: &Ordner, s: f32, seite: f32) -> Option<P> {
        let t = &self.strecken[i];
        let b = t.breit(s, seite);
        let (von, bis) = (t.ort(s, seite * (b + VOR - 3.0)), t.ort(s, seite * (b + VOR + 26.0)));
        let r = einheit(minus(bis, von));
        n.netz.k.iter().filter(|k| k.typ < KEINE && k.typ != MARKT).filter_map(|k| {
            let (a, c) = (n.netz.p[k.a as usize], n.netz.p[k.b as usize]);
            let q = schnitt(von, bis, a, c)?;
            (skalar(einheit(minus(c, a)), r).abs() < 0.8).then_some(q.0)
        }).min_by(f32::total_cmp).map(|q| mi(von, bis, q))
    }

    /// a way along a strip where a street runs beside it already: on that one
    fn anschmiegen(&self, n: &Ordner, l: &mut [P]) {
        for j in 1..l.len().saturating_sub(1) {
            let r = einheit(minus(l[j + 1], l[j - 1]));
            let da = n.netz.k.iter().filter(|k| k.typ < KEINE && k.typ != MARKT).filter_map(|k| {
                let (a, b) = (n.netz.p[k.a as usize], n.netz.p[k.b as usize]);
                let (d, t) = lot(l[j], a, b);
                (d < 24.0 * 24.0 && skalar(einheit(minus(b, a)), r).abs() > 0.8).then(|| (d, mi(a, b, t)))
            }).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, q)) = da && self.in_streifen(q, 8.0).is_none() {
                l[j] = q;
            }
        }
    }

    /// two streets that leave a corner beside a strip nearly the same way lie on each other: they part where the shorter one ends
    fn gabeln(&self, n: &mut Ordner, ein: &dyn Fn(P) -> bool) {
        for _ in 0..60 {
            let mut wahl = None;
            for k in 0..n.netz.p.len() as u32 {
                let p = n.netz.p[k as usize];
                if n.netz.grad(k, KEIN_WEG) < 2 || !self.strecken.iter().any(|s| s.lage(p).is_some_and(|l| l.1.abs() < 90.0)) {
                    continue;
                }
                let arme: Vec<(u32, u32, P, f32)> = n.netz.an(k, KEIN_WEG).filter(|e| n.netz.k[*e as usize].typ != MARKT).map(|e| { let g = n.netz.gegen(e, k); let d = minus(n.netz.p[g as usize], p); (e, g, einheit(d), abstand(n.netz.p[g as usize], p)) }).collect();
                for (i, a) in arme.iter().enumerate() {
                    for b in &arme[..i] {
                        // (how far the end of the shorter one lies beside the longer one)
                        let (kurz, lang) = if a.3 <= b.3 { (a, b) } else { (b, a) };
                        let c = skalar(a.2, b.2);
                        if c > 0.74 && a.1 != b.1 && kurz.3 * crate::noise::sqrt_fast((1.0 - c * c).max(0.0)) < 22.0 {
                            wahl = Some((k, *kurz, *lang));
                        }
                    }
                }
                if wahl.is_some() {
                    break;
                }
            }
            let Some((k, kurz, lang)) = wahl else { return };
            let typ = n.netz.k[lang.0 as usize].typ;
            let mut fort = vec![false; n.netz.k.len()];
            fort[lang.0 as usize] = true;
            // (nothing else comes to that corner: it goes too)
            if n.netz.grad(k, KEIN_WEG) == 2 && !ein(n.netz.p[k as usize]) {
                fort[kurz.0 as usize] = true;
            }
            let (von, bis) = (n.netz.p[kurz.1 as usize], n.netz.p[lang.1 as usize]);
            n.netz.ohne(&fort);
            n.netz.legen(&[von, bis], typ);
        }
    }

    fn eine(&mut self, i: usize, n: &mut Ordner, ein: &dyn Fn(P) -> bool) {
        let weg = |typ: u16| typ < KEIN_WEG;
        // ---- streets that run too near beside it: out to where they have room
        let fest: Vec<bool> = (0..n.netz.p.len() as u32).map(|k| n.netz.an(k, u16::MAX).any(|e| { let t = n.netz.k[e as usize].typ; t == MARKT || t >= KEIN_WEG })).collect();
        for k in 0..n.netz.p.len() {
            let p = n.netz.p[k];
            if fest[k] || ein(p) || n.netz.grad(k as u32, KEIN_WEG) == 0 {
                continue;
            }
            let Some((s, ab)) = self.strecken[i].lage(p) else { continue };
            let b = self.strecken[i].breit(s, ab);
            if ab.abs() >= b && ab.abs() < b + VOR - 1.0 && self.am_tor(i, s, 6.0).is_none() {
                let q = self.strecken[i].ort(s, if ab >= 0.0 { b + VOR } else { -b - VOR });
                if (self.frei)(q) {
                    n.netz.p[k] = q;
                }
            }
        }
        // ---- which of their pieces lie in it
        let t = &self.strecken[i];
        let drinnen = |p: P| t.lage(p).filter(|&(s, ab)| ab.abs() < t.breit(s, ab) - 0.2);
        let im_tor = |a: P, b: P| self.tore.iter().filter(|x| x.strecke == i).any(|x| [a, b].iter().all(|p| { let (d, _) = lot(*p, x.enden[0], x.enden[1]); d < 2.0 * 2.0 }));
        let mut liegt = vec![false; n.netz.k.len()];
        for (e, k) in n.netz.k.iter().enumerate().filter(|k| weg(k.1.typ)) {
            let (a, b) = (n.netz.p[k.a as usize], n.netz.p[k.b as usize]);
            let z = (abstand(a, b) / 3.0) as usize + 2;
            liegt[e] = (1..z).any(|j| drinnen(mi(a, b, j as f32 / z as f32)).is_some()) && !im_tor(a, b) && k.typ != MARKT;
        }
        if !liegt.iter().any(|l| *l) {
            return;
        }
        // ---- what hangs together of them; where that comes out again
        let mut teil: Vec<u32> = (0..n.netz.p.len() as u32).collect();
        fn wurzel(t: &mut [u32], mut i: u32) -> u32 {
            while t[i as usize] != i {
                t[i as usize] = t[t[i as usize] as usize];
                i = t[i as usize];
            }
            i
        }
        for (e, k) in n.netz.k.iter().enumerate().filter(|k| liegt[k.0]) {
            let _ = e;
            let (a, b) = (wurzel(&mut teil, k.a), wurzel(&mut teil, k.b));
            teil[a.max(b) as usize] = a.min(b);
        }
        type Stelle = (u32, Ende);
        let mut stuecke: alloc::collections::BTreeMap<u32, (u16, Vec<Stelle>)> = Default::default();
        for (_, k) in n.netz.k.iter().enumerate().filter(|k| liegt[k.0]) {
            let w = wurzel(&mut teil, k.a);
            let s = stuecke.entry(w).or_insert((u16::MAX, Vec::new()));
            s.0 = s.0.min(k.typ);
            for q in [k.a, k.b] {
                if s.1.iter().any(|x| x.0 == q) || !n.netz.an(q, KEIN_WEG).any(|e| !liegt[e as usize]) && !ein(n.netz.p[q as usize]) {
                    continue;
                }
                if let Some((l, ab)) = t.lage(n.netz.p[q as usize]) {
                    s.1.push((q, Ende { s: l, seite: if ab >= 0.0 { 1.0 } else { -1.0 } }));
                }
            }
        }
        let mut stuecke: Vec<(u16, Vec<Stelle>)> = stuecke.into_values().collect();
        // (the great streets choose first, among equals the one farther along)
        stuecke.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.first().map_or(0.0, |x| x.1.s).total_cmp(&b.1.first().map_or(0.0, |x| x.1.s))));
        n.netz.ohne(&liegt);
        // ---- through the gates
        for (typ, enden) in stuecke {
            if enden.is_empty() {
                continue;
            }
            let beide = enden.iter().any(|e| e.1.seite > 0.0) && enden.iter().any(|e| e.1.seite < 0.0);
            let s = enden.iter().map(|e| e.1.s).sum::<f32>() / enden.len() as f32;
            let tor = if beide { let zahl = self.tore.len(); let k = self.tor(i, s, typ < KEINE); if let Some(k) = k && k >= zahl { let x = self.tore[k]; let enden = [0, 1].map(|j| self.draussen(i, n, x.s, [1.0, -1.0][j]).unwrap_or(x.enden[j])); self.tore[k].enden = enden; n.fest(&enden, typ) } k } else { None };
            for seite in [1.0f32, -1.0] {
                let hier: Vec<Stelle> = enden.iter().filter(|e| e.1.seite == seite).copied().collect();
                let ziel = match tor {
                    Some(k) => self.tore[k].s,
                    // (it came out again on the same side: along the strip instead)
                    None if hier.len() > 1 => hier[0].1.s,
                    None => continue,
                };
                for (q, e) in &hier {
                    let p = n.netz.p[*q as usize];
                    // (from the strip's edge out to the way that follows it, on that to the gate)
                    let l = self.entlang(i, seite, e.s, ziel);
                    if typ >= KEINE && (e.s - ziel).abs() > 160.0 {
                        continue;
                    }
                    let kurz = (e.s - ziel).abs() < 20.0;
                    let am_ende = tor.map_or(l[l.len() - 1], |k| self.tore[k].enden[usize::from(seite < 0.0)]);
                    let l = if kurz { vec![p, am_ende] } else { let mut v = vec![p]; v.extend(l); let z = v.len(); v[z - 1] = am_ende; self.anschmiegen(n, &mut v); v.dedup_by(|a, b| abstand(*a, *b) < 1.0); v };
                    if l.windows(2).any(|w| (0..4).any(|k| !(self.frei)(mi(w[0], w[1], k as f32 / 4.0))) && abstand(w[0], w[1]) > 2.0) && !kurz && tor.is_none() {
                        continue;
                    }
                    n.netz.legen(&l, typ);
                    // (its last step to the strip's edge is no more)
                    self.vorziehen(i, n, *q, &l);
                }
            }
        }
    }

    /// a street that came to the strip's edge at the corner q and goes on along l: it turns before it gets there
    fn vorziehen(&self, i: usize, n: &mut Ordner, q: u32, l: &[P]) {
        let p = n.netz.p[q as usize];
        if l.len() < 2 || self.in_streifen(p, VOR - 2.0).is_none_or(|x| x.0 != i) {
            return;
        }
        let ziel = l[1];
        let aussen: Vec<(u32, u32, u16)> = n.netz.an(q, KEIN_WEG).filter_map(|e| { let k = n.netz.k[e as usize]; let g = n.netz.gegen(e, q); (abstand(n.netz.p[g as usize], ziel) > 0.9).then_some((e, g, k.typ)) }).collect();
        let mut fort = vec![false; n.netz.k.len()];
        for e in n.netz.an(q, KEIN_WEG) {
            fort[e as usize] = true;
        }
        let neu: Vec<(P, u16)> = aussen.iter().map(|a| (n.netz.p[a.1 as usize], a.2)).collect();
        n.netz.ohne(&fort);
        for (a, typ) in neu {
            n.netz.legen(&[a, ziel], typ);
        }
    }
}

/// half the ground a line of the region needs in a place without a station
pub const HALB: f32 = 7.5;

/// the edges of the lines' strips: closed at the ends, so that the strip is a face of its own where a line ends in a town
pub fn raender(l: &[P], halb: &[Vec<f32>; 2]) -> Vec<Vec<P>> {
    let q = daneben(l, 1.0);
    let seite = |k: usize, v: f32| -> Vec<P> { q.iter().zip(l).zip(&halb[k]).map(|((q, p), h)| hin(*p, einheit(minus(*q, *p)), v * h)).collect() };
    let (a, b) = (seite(0, 1.0), seite(1, -1.0));
    let n = a.len() - 1;
    let enden = [vec![a[0], b[0]], vec![a[n], b[n]]];
    [duenn(&a, 0.5), duenn(&b, 0.5)].into_iter().chain(enden).collect()
}

impl super::bau::Bau<'_> {
    /// a wire fence along the strip but where a street crosses and where `offen` says that the station is
    pub fn gleiszaun(&mut self, b: &super::linien::Block, offen: &dyn Fn(P) -> bool) {
        let m = b.p.len();
        for i in 0..m {
            if b.k[i] != GLEIS {
                continue;
            }
            let (a, e) = (b.p[i], b.p[(i + 1) % m]);
            let n = innen(einheit(minus(e, a)));
            let (a, e) = (hin(a, n, 0.4), hin(e, n, 0.4));
            // (not across the rails at a line's end either)
            let frei = |s: &Self, p: P| !offen(p) && s.zur_strasse(p, 6.0) > 1.6 && (s.a.wasser)(p.0, p.1) > 2.0 && s.a.bahn.iter().all(|l| an_linie(l, p).0 > 3.4);
            let z = (abstand(a, e) / 1.5) as usize + 1;
            let mut t: Vec<P> = Vec::new();
            for j in 0..=z {
                let p = mi(a, e, j as f32 / z as f32);
                let gut = frei(self, p);
                if gut {
                    t.push(p);
                }
                if !gut || j == z {
                    if t.len() > 2 {
                        self.zaun(vec![t[0], t[t.len() - 1]], Zaunart::Maschen, 1.3);
                    }
                    t.clear();
                }
            }
        }
    }

    /// how many metres of a siding lie along a street, in a junction or in a bend, and how many streets it crosses squarely
    pub fn gleis_in_strassen(&self, l: &[P]) -> (f32, u32) {
        let ganz = bogenmass(l);
        let n = (ganz / 2.0) as usize + 1;
        let (mut schlecht, mut quer, mut drin_) = (0.0f32, 0u32, false);
        for i in 0..=n {
            let (p, d) = an_stelle(l, ganz * i as f32 / n as f32);
            let (mut hier, mut boese) = (false, false);
            let mut erste: Option<P> = None;
            self.sr_um(p, 9.0, &mut |a, b, h, typ| {
                if typ == FELDWEG {
                    return;
                }
                let w = crate::noise::sqrt_fast(lot(p, a, b).0);
                if w > h + 5.0 {
                    return;
                }
                hier |= w < h + 1.6;
                if abstand(a, b) < 0.5 {
                    boese |= w < h + 1.6;
                    return;
                }
                let r = einheit(minus(b, a));
                boese |= w < h + 1.6 && skalar(r, d).abs() > 0.60;
                match erste {
                    Some(e) => boese |= kreuz(e, r).abs() > 0.42 && w < h + 3.0,
                    None => erste = Some(r),
                }
            });
            if hier && boese {
                schlecht += ganz / n as f32;
            }
            if hier && !drin_ {
                quer += 1;
            }
            drin_ = hier;
        }
        (schlecht, quer)
    }

    /// what of a siding keeps out of the streets: its longest piece that crosses them squarely or not at all
    pub fn gleis_ohne_strassen(&self, l: &[P]) -> Vec<P> {
        if self.gleis_in_strassen(l).0 < 0.1 {
            return l.to_vec();
        }
        let ganz = bogenmass(l);
        let n = (ganz / 4.0) as usize + 1;
        let gut: Vec<bool> = (0..n).map(|i| self.gleis_in_strassen(&stueck(l, ganz * i as f32 / n as f32, ganz * (i + 1) as f32 / n as f32)).0 < 0.1).collect();
        let (mut best, mut i) = ((0usize, 0usize), 0);
        while i < n {
            let a = i;
            while i < n && gut[i] {
                i += 1;
            }
            if i - a > best.1 - best.0 {
                best = (a, i);
            }
            i += 1;
        }
        // (it ends before the street, not at its kerb)
        let (a, b) = (if best.0 > 0 { 6.0 } else { 0.0 }, if best.1 < n { 6.0 } else { 0.0 });
        let (von, bis) = (ganz * best.0 as f32 / n as f32 + a, ganz * best.1 as f32 / n as f32 - b);
        if bis - von < 14.0 { Vec::new() } else { stueck(l, von, bis) }
    }

    /// at the end: no fence across rails, no tree and no thing beside them, ballast's ground where a line passes a garden or a yard
    pub fn gleise_raeumen(&mut self) {
        type Linie = (Vec<P>, f32, bool);
        let mut linien: Vec<Linie> = self.a.bahn.iter().filter(|l| l.len() > 1).map(|l| (l.clone(), 3.6, true)).collect();
        linien.extend(self.b.gleise.iter().filter(|l| l.len() > 1).map(|l| (l.clone(), 2.3, false)));
        if linien.is_empty() {
            return;
        }
        let mut teile: Vec<(P, P, f32)> = Vec::new();
        let mut korb = super::linien::Raster::neu(1.05 * self.a.radius, 24.0);
        for (l, h, _) in &linien {
            for w in l.windows(2) {
                korb.ein([w[0].0.min(w[1].0) - h, w[0].1.min(w[1].1) - h, w[0].0.max(w[1].0) + h, w[0].1.max(w[1].1) + h], teile.len() as u32);
                teile.push((w[0], w[1], *h));
            }
        }
        // (how far the nearest rails' own ground is: < 0 in it)
        let ab = |p: P, r: f32| -> bool { korb.irgend([p.0 - r, p.1 - r, p.0 + r, p.1 + r], |n| { let t = &teile[n as usize]; lot(p, t.0, t.1).0 < (t.2 + r) * (t.2 + r) }) };
        let mut neu: Vec<Zaun> = Vec::new();
        self.b.zaeune.retain(|z| {
            if z.art == Zaunart::Freileitung || !z.punkte.windows(2).any(|w| { let n = (abstand(w[0], w[1]) / 1.5) as usize + 1; (0..=n).any(|i| ab(mi(w[0], w[1], i as f32 / n as f32), 0.0)) }) {
                return true;
            }
            for t in super::plan::teile_wo(&z.punkte, 1.0, &|p| !ab(p, 0.0)) {
                if bogenmass(&t) > 1.0 {
                    neu.push(Zaun { punkte: duenn(&t, 0.05), art: z.art, hoch: z.hoch });
                }
            }
            false
        });
        self.b.zaeune.extend(neu);
        self.b.baeume.retain(|b| !ab((b.x, b.z), 0.8));
        use Dingart as D;
        self.b.dinge.retain(|d| matches!(d.art, D::Gueterwagen | D::Kesselwagen | D::Flachwagen | D::Lokomotive | D::Signal | D::Prellbock | D::Schranke | D::Oberleitungsmast) || !ab((d.x, d.z), -0.5));
        // ---- its ground: ballast's where it goes through what is green; in a yard the rails lie flush in the paving
        let mut betten: Vec<Flaeche> = Vec::new();
        for (l, h, region) in &linien {
            let ganz = bogenmass(l);
            let je = 6.0;
            let n = (ganz / je) as usize + 1;
            let mut von: Option<f32> = None;
            for i in 0..=n {
                let s = ganz * i as f32 / n as f32;
                let (p, d) = an_stelle(l, s);
                let noetig = i < n && [0.0, -0.9 * h, 0.9 * h].iter().any(|q| {
                    let q = hin(p, innen(d), *q);
                    self.b.flaechen.iter().rev().find(|f| drin(&f.ecken, q)).is_some_and(|f| if *region { f.art != Grund::Gleisschotter } else { !f.art.rille() && f.art != Grund::Gleisschotter })
                });
                match (noetig, von) {
                    (true, None) => von = Some((s - je).max(0.0)),
                    (false, Some(a)) => {
                        let t = duenn(&gleichmaessig(&stueck(l, a, s.min(ganz)), 6.0), 0.08);
                        if t.len() > 1 {
                            betten.push(Flaeche { ecken: richtig(daneben(&t, h + 0.6).into_iter().chain(daneben(&t, -h - 0.6).into_iter().rev()).collect()), art: Grund::Gleisschotter });
                        }
                        von = None;
                    }
                    _ => {}
                }
            }
        }
        self.b.flaechen.extend(betten);
    }
}

/// the longest bridge a yard's track gets
pub(crate) const HOFBRUECKE: f32 = 60.0;

/// where a yard's track lies over water: from there to there along it, with its banks
pub(crate) fn ueber_wasser(w: &crate::wasser::Wasser, g: &[P], um: P) -> Vec<[f32; 2]> {
    let n = (bogenmass(g) / 1.5) as usize + 1;
    let je = bogenmass(g) / n as f32;
    let mut out: Vec<[f32; 2]> = Vec::new();
    for i in 0..=n {
        let s = je * i as f32;
        let p = plus(an_stelle(g, s).0, um);
        if w.nass(p.0, p.1, 1.2) {
            match out.last_mut() {
                Some(e) if s - 3.0 - e[1] < 6.0 => e[1] = s + 3.0,
                _ => out.push([s - 3.0, s + 3.0]),
            }
        }
    }
    out
}

/// A yard's tracks end before a road of the region that runs across them askew: a buffer stop, no rails in its carriageway for half its length (squarely they
/// cross it on slabs: wege::sohle).  The longer part stays; wagons that stood on the rest go with it
pub(crate) fn hofgleise_vor_strassen(land: &crate::Landstrich, orte: &mut [crate::orte::Ort]) {
    let (netz, w) = (&land.netz, &land.wasser);
    for o in orte.iter_mut().filter(|o| !o.bestand.gleise.is_empty()) {
        let um = (o.x, o.z);
        let mut fort: Vec<Vec<P>> = Vec::new();
        let mut enden: Vec<(P, P)> = Vec::new();
        for g in o.bestand.gleise.iter_mut().filter(|g| g.len() > 1) {
            let ganz = bogenmass(g);
            let mut weg: Vec<[f32; 2]> = Vec::new();
            let mut s = 0.0;
            for w in g.windows(2) {
                let (a, b) = (plus(w[0], um), plus(w[1], um));
                let l = abstand(a, b).max(1e-3);
                let mut da: Vec<u32> = (0..=(l / 20.0) as usize + 1).flat_map(|i| { let p = mi(a, b, (20.0 * i as f32 / l).min(1.0)); netz.korb.an(p.0, p.1).iter().copied() }).collect();
                da.sort_unstable();
                da.dedup();
                for t in da.into_iter().map(|t| &netz.stuecke[t as usize]).filter(|t| t.klasse.strasse() && !t.bruecke && !t.tunnel) {
                    let Some((u, _)) = schnitt(a, b, t.a, t.b) else { continue };
                    let sinus = kreuz(einheit(minus(b, a)), einheit(minus(t.b, t.a))).abs();
                    if sinus < 0.9 {
                        let r = (t.halb + 3.5) / sinus.max(0.2) + 4.0;
                        weg.push([s + l * u - r, s + l * u + r]);
                    }
                }
                s += l;
            }
            // (over a brook a bridge carries it, bruecken::hofgleise; not over water boats go on, that would be too low; not along one, nor to an end in it)
            let boote = |x: &[f32; 2]| { let p = plus(an_stelle(g, 0.5 * (x[0] + x[1])).0, um); w.boote_bei(p.0, p.1) };
            weg.extend(ueber_wasser(w, g, um).into_iter().filter(|x| x[1] - x[0] > HOFBRUECKE || x[0] < 12.0 || x[1] > ganz - 12.0 || boote(x) || crate::bruecken::hofgleis_ueber(land, g, um, x[0], x[1]).2 < crate::bruecken::HOFGLEISLICHT).map(|x| [x[0] - 2.0, x[1] + 2.0]));
            if weg.is_empty() {
                continue;
            }
            weg.sort_by(|a, b| a[0].total_cmp(&b[0]));
            // ---- the longest part between them
            let (mut best, mut von) = ([0.0f32; 2], 0.0f32);
            for w in weg.iter().chain(&[[ganz, ganz]]) {
                if w[0] - von > best[1] - best[0] {
                    best = [von, w[0]];
                }
                von = von.max(w[1]);
            }
            if best[1] - best[0] < 30.0 {
                fort.push(core::mem::take(g));
                continue;
            }
            for (a, e) in [(0.0, best[0]), (best[1], ganz)] {
                if e - a > 0.5 {
                    fort.push(stueck(g, a, e));
                }
            }
            let bleibt = stueck(g, best[0], best[1]);
            let n = bleibt.len();
            if best[0] > 0.5 {
                enden.push((bleibt[0], einheit(minus(bleibt[0], bleibt[1]))));
            }
            if best[1] < ganz - 0.5 {
                enden.push((bleibt[n - 1], einheit(minus(bleibt[n - 1], bleibt[n - 2]))));
            }
            *g = bleibt;
        }
        if fort.is_empty() {
            continue;
        }
        let b = &mut o.bestand;
        b.gleise.retain(|g| g.len() > 1);
        use Dingart as D;
        b.dinge.retain(|d| !matches!(d.art, D::Gueterwagen | D::Kesselwagen | D::Flachwagen | D::Lokomotive | D::Prellbock | D::Signal) || !fort.iter().any(|f| f.len() > 1 && an_linie(f, (d.x, d.z)).0 < 2.0));
        // (one that stood half over the end)
        b.dinge.retain(|d| !matches!(d.art, D::Gueterwagen | D::Kesselwagen | D::Flachwagen | D::Lokomotive) || enden.iter().all(|e| abstand(e.0, (d.x, d.z)) > 9.0));
        b.dinge.extend(enden.iter().map(|&(e, d)| Ding { x: hin(e, d, 0.8).0, z: hin(e, d, 0.8).1, hin: d, art: D::Prellbock, wurf: 0 }));
    }
}

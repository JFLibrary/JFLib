//! Lines made into a street net: whatever a plan draws goes through here into the plane graph, and what comes out keeps the rules of a net.
//!
//!   no two ways side by side: where a new line comes too near to one that is there, that one is the way
//!   it leaves and meets the others squarely (45 degrees at least), and not right beside another junction
//!   what crosses does so in one junction, or in two that lie well apart
//!   no loose ends, nothing that hangs together with nothing
//!
//! What must lie exactly where it is (a square's edges, a site's front, tracks, the town's edge) is put in with `fest`, before the rest.

use super::geo::*;
use super::linien::Netz;
use super::strassen::{eng, flucht, KEIN_WEG};
use crate::typen::P;
use alloc::vec;
use alloc::vec::Vec;

/// so much more than their own widths two ways lie apart
const LUFT: f32 = 8.0;
/// the cosine of the sharpest angle at which ways meet
const SPITZ: f32 = 0.70;

pub struct Ordner<'a> {
    pub netz: Netz,
    /// an old centre: there junctions may lie closer together
    pub alt: &'a dyn Fn(P) -> bool,
    /// how far the water is: no junction stands at a bridge's end
    pub wasser: &'a dyn Fn(P) -> f32,
}

impl Ordner<'_> {
    pub fn fest(&mut self, l: &[P], typ: u16) {
        self.netz.legen(l, typ);
    }

    /// how far a junction of a way of this kind must be from the next
    fn raum(&self, p: P, typ: u16, anderer: u16) -> f32 {
        let beide = flucht(typ) + flucht(anderer);
        if (eng(typ) || eng(anderer)) && (self.alt)(p) { (1.15 * beide + 5.0).max(18.0) } else { (1.3 * beide + 12.0).max(33.0) }
    }

    /// do the ways at a corner leave room for one more that leaves it towards d
    fn passt(&self, n: u32, d: P) -> bool {
        self.netz.grad(n, KEIN_WEG) < 5 && self.netz.an(n, KEIN_WEG).all(|e| skalar(einheit(minus(self.netz.p[self.netz.gegen(e, n) as usize], self.netz.p[n as usize])), d) < SPITZ)
    }

    /// a corner where one way only turns, and sharply: a square's
    fn knick(&self, n: u32) -> bool {
        let mut r = self.netz.an(n, KEIN_WEG).map(|e| einheit(minus(self.netz.p[self.netz.gegen(e, n) as usize], self.netz.p[n as usize])));
        matches!((r.next(), r.next(), r.next()), (Some(a), Some(b), None) if skalar(a, b) > -0.84)
    }

    /// where a way that comes from `von` and would meet the net at about f joins it: on a junction that is there, or well away from the others
    fn anker(&self, f: P, von: P, typ: u16) -> Option<P> {
        let (_, e, t) = self.netz.nah(f, 40.0, KEIN_WEG)?;
        let anderer = self.netz.k[e as usize].typ;
        let raum = self.raum(f, typ, anderer);
        let trocken = super::strassen::ufernah(typ);
        let mut best = (f32::MAX, f);
        for n in self.netz.ecken_nah(f, raum + 4.0) {
            let p = self.netz.p[n as usize];
            let g = self.netz.grad(n, KEIN_WEG);
            if g != 2 && g > 0 || g == 2 && (abstand(p, f) < 3.0 || abstand(p, f) < 17.0 && self.knick(n)) {
                let w = abstand(p, f) + if (self.wasser)(p) < trocken { 30.0 } else { 0.0 };
                if w < best.0 && abstand(p, von) > 6.0 && self.passt(n, einheit(minus(von, p))) {
                    best = (w, p);
                }
            }
        }
        for i in 0..26 {
            let s = 5.0 * ((i + 1) / 2) as f32 * if i % 2 == 0 { 1.0 } else { -1.0 };
            if s.abs() + 2.0 >= best.0 {
                break;
            }
            let Some((p, d)) = self.netz.wandern(e, t, s, KEIN_WEG) else { continue };
            if (self.wasser)(p) < trocken {
                continue;
            }
            let r = minus(von, p);
            if laenge(r) < 6.0 || skalar(einheit(r), d).abs() > SPITZ {
                continue;
            }
            if self.netz.ecken_nah(p, raum).into_iter().any(|n| { let g = self.netz.grad(n, KEIN_WEG); g != 2 && g > 0 }) {
                continue;
            }
            // (nor a few steps beside a sharp corner: at it, or well away)
            if self.netz.ecken_nah(p, 15.0).into_iter().any(|n| self.knick(n)) {
                continue;
            }
            best = (s.abs() + 2.0, p);
            break;
        }
        (best.0 < f32::MAX).then_some(best.1)
    }

    /// a way from the net at q to w: it leaves squarely, then turns to where w lies
    fn bogen(&self, q: P, w: P) -> Vec<P> {
        let d = einheit(minus(w, q));
        let l = abstand(q, w);
        // (square to the way it leaves, where that goes on on both sides)
        let quer = self.netz.nah(q, 2.0, KEIN_WEG).map(|(_, e, _)| { let k = &self.netz.k[e as usize]; let n = innen(einheit(minus(self.netz.p[k.b as usize], self.netz.p[k.a as usize]))); if skalar(n, d) < 0.0 { mal(n, -1.0) } else { n } });
        let Some(n) = quer.filter(|n| skalar(*n, d) > 0.6) else { return vec![q, w] };
        let c = hin(q, einheit(mi(d, n, 0.6)), 0.5 * l);
        (0..4).map(|i| { let t = i as f32 / 4.0; mi(mi(q, c, t), mi(c, w, t), t) }).chain([w]).collect()
    }

    /// a new way; `grund`: its first, its last point may stay loose (a road of the region begins there, another way will come there; what does not
    /// lead anywhere in the end is taken away then)
    pub fn strasse(&mut self, l: &[P], typ: u16, grund: [bool; 2]) -> bool {
        if l.len() < 2 {
            return false;
        }
        let l = gleichmaessig(l, 6.0);
        let n = l.len();
        let eigen = flucht(typ);
        // (the loose end of another one is no way to give way to: this line goes on past it, and that one goes on to this line)
        let mut spitzen: Vec<u32> = Vec::new();
        let nah: Vec<bool> = l.iter().map(|&p| {
            let Some((d, e, t)) = self.netz.nah(p, eigen + 14.0 + LUFT, KEIN_WEG) else { return false };
            let k = self.netz.k[e as usize];
            if d >= eigen + flucht(k.typ) + LUFT {
                return false;
            }
            let (s, lk) = (t * abstand(self.netz.p[k.a as usize], self.netz.p[k.b as usize]), abstand(self.netz.p[k.a as usize], self.netz.p[k.b as usize]));
            for (n, ab) in [(k.a, s), (k.b, lk - s)] {
                if ab < 2.5 && self.netz.grad(n, KEIN_WEG) == 1 {
                    if !spitzen.contains(&n) {
                        spitzen.push(n);
                    }
                    return false;
                }
            }
            true
        }).collect();
        // ---- the stretches that are its own
        let mut laeufe: Vec<(usize, usize)> = Vec::new();
        let mut i = 0;
        while i < n {
            if nah[i] {
                i += 1;
                continue;
            }
            let a = i;
            while i + 1 < n && !nah[i + 1] {
                i += 1;
            }
            laeufe.push((a, i));
            i += 1;
        }
        let kurz = if (self.alt)(l[n / 2]) { 16.0 } else { 40.0 };
        laeufe.retain(|&(a, b)| bogenmass(&l[a..=b]) > if a == 0 && grund[0] || b == n - 1 && grund[1] { 4.0 } else { kurz } || laeufe_ganz(a, b, n));
        // (a whole line that never leaves another is that other one; one that ends for a reason is tied to it)
        if laeufe.is_empty() {
            for (g, p, von) in [(grund[0], l[0], l[n - 1]), (grund[1], l[n - 1], l[0])] {
                if g && self.netz.nah(p, 1.0, KEIN_WEG).is_none() {
                    let Some((_, e, t)) = self.netz.nah(p, eigen + 14.0 + LUFT, KEIN_WEG) else { continue };
                    let k = self.netz.k[e as usize];
                    let f = mi(self.netz.p[k.a as usize], self.netz.p[k.b as usize], t);
                    let q = self.anker(f, p, typ).unwrap_or(f);
                    self.netz.legen(&[p, q], typ);
                }
                let _ = von;
            }
            return false;
        }
        let mut etwas = false;
        // (where the line crosses what is there between two of its stretches: both meet in that place)
        let mitte = |netz: &Netz, von: usize, bis: usize| -> Option<P> {
            (von..bis).find_map(|i| {
                let (_, x, e) = netz.kreuzt(l[i], l[i + 1], KEIN_WEG)?;
                let k = &netz.k[e as usize];
                let c = skalar(einheit(minus(l[i + 1], l[i])), einheit(minus(netz.p[k.b as usize], netz.p[k.a as usize]))).abs();
                (c < SPITZ).then_some(x)
            })
        };
        let kreuzungen: Vec<Option<P>> = laeufe.windows(2).map(|w| mitte(&self.netz, w[0].1, w[1].0)).collect();
        for (r, &(a, b)) in laeufe.iter().enumerate() {
            let t = &l[a..=b];
            let lang = bogenmass(t);
            let w = (0.45 * lang).min(22.0);
            let ziel = |netz: &Netz, p: P, k: Option<P>| -> Option<P> {
                k.or_else(|| netz.nah(p, eigen + 24.0 + LUFT, KEIN_WEG).map(|(_, e, t)| { let k = &netz.k[e as usize]; mi(netz.p[k.a as usize], netz.p[k.b as usize], t) }))
            };
            let mut pts: Vec<P> = Vec::new();
            // ---- its beginning
            let (vorn, hinten) = (an_stelle(t, w).0, an_stelle(t, lang - w).0);
            if a > 0 {
                let Some(q) = ziel(&self.netz, l[a], if r > 0 { kreuzungen[r - 1] } else { Some(l[0]).filter(|p| self.netz.nah(*p, 2.0, KEIN_WEG).is_some()) }).and_then(|f| self.anker(f, vorn, typ)) else { continue };
                pts = self.bogen(q, vorn);
            } else if grund[0] {
                pts.push(l[0]);
            } else {
                continue;
            }
            let ab = if a > 0 { w } else { 0.0 };
            let anfang = pts[0];
            // ---- its end
            if b < n - 1 {
                let Some(q) = ziel(&self.netz, l[b], if r + 1 < laeufe.len() { kreuzungen[r] } else { Some(l[n - 1]).filter(|p| self.netz.nah(*p, 2.0, KEIN_WEG).is_some()) }).and_then(|f| self.anker(f, hinten, typ)) else { continue };
                if abstand(q, anfang) < 12.0 || (a > 0 && abstand(q, anfang) < 0.5 * lang.min(60.0)) {
                    continue;
                }
                pts.extend(stueck(t, ab, lang - w).into_iter().skip(1));
                pts.extend(self.bogen(q, hinten).into_iter().rev().skip(1));
            } else if grund[1] {
                pts.extend(stueck(t, ab, lang).into_iter().skip(1));
            } else {
                continue;
            }
            let pts = duenn(&pts, 0.35);
            self.netz.legen(&pts, typ);
            etwas = true;
            for &n in &spitzen {
                let p = self.netz.p[n as usize];
                let (d, s) = an_linie(&pts, p);
                if self.netz.grad(n, KEIN_WEG) == 1 && d > 0.8 && d < eigen + 24.0 + LUFT && s > 0.5 && s < bogenmass(&pts) - 0.5 {
                    let t = self.netz.an(n, KEIN_WEG).next().map_or(typ, |e| self.netz.k[e as usize].typ);
                    let q = self.anker(an_stelle(&pts, s).0, p, t).unwrap_or(an_stelle(&pts, s).0);
                    self.netz.legen(&[p, q], t);
                }
            }
        }
        etwas
    }

    /// takes away short ways beside another that is hardly longer (`bleibt`: kinds that stay)
    pub fn maschen(&mut self, bleibt: &dyn Fn(u16) -> bool) {
        self.maschen_bei(bleibt, &|_| true);
    }

    /// the same, only for ways that lie where `wo` says
    pub fn maschen_bei(&mut self, bleibt: &dyn Fn(u16) -> bool, wo: &dyn Fn(P) -> bool) {
        for _ in 0..5 {
            let n = &self.netz;
            let mut ketten: Vec<(f32, Vec<u32>, u32, u32)> = Vec::new();
            for a in 0..n.p.len() as u32 {
                if matches!(n.grad(a, KEIN_WEG), 0 | 2) {
                    continue;
                }
                for e in n.an(a, KEIN_WEG) {
                    let (mut m, mut e, mut l) = (n.gegen(e, a), e, 0.0);
                    let mut k = vec![e];
                    let mut vor = a;
                    loop {
                        l += abstand(n.p[vor as usize], n.p[m as usize]);
                        if n.grad(m, KEIN_WEG) != 2 || l > 90.0 {
                            break;
                        }
                        let Some(w) = n.an(m, KEIN_WEG).find(|x| *x != e) else { break };
                        (vor, e) = (m, w);
                        m = n.gegen(e, m);
                        k.push(e);
                    }
                    if l < 90.0 && a <= m && n.grad(m, KEIN_WEG) > 2 && n.grad(a, KEIN_WEG) > 2 && !k.iter().any(|e| bleibt(n.k[*e as usize].typ)) && k.iter().all(|e| { let e = &n.k[*e as usize]; wo(mi(n.p[e.a as usize], n.p[e.b as usize], 0.5)) }) {
                        ketten.push((l, k, a, m));
                    }
                }
            }
            // (the lesser first, then the longer)
            ketten.sort_by(|a, b| { let t = |k: &Vec<u32>| k.iter().map(|e| n.k[*e as usize].typ).max(); t(&b.1).cmp(&t(&a.1)).then(b.0.total_cmp(&a.0)) });
            let mut weg = vec![false; n.k.len()];
            let mut etwas = false;
            for (l, k, a, m) in &ketten {
                let anders = if a == m { 0.0 } else { let w = n.weg(*a, *m, &|e| if k.iter().any(|x| core::ptr::eq(&n.k[*x as usize], e)) { 1.0e5 } else { 1.0 }); w.iter().map(|e| abstand(n.p[n.k[*e as usize].a as usize], n.p[n.k[*e as usize].b as usize])).sum::<f32>() + if w.is_empty() || w.iter().any(|e| k.contains(e)) { 1.0e6 } else { 0.0 } };
                if anders < 1.4 * l + 28.0 {
                    for e in k {
                        weg[*e as usize] = true;
                    }
                    etwas = true;
                    break;
                }
            }
            if !etwas {
                break;
            }
            self.netz.ohne(&weg);
        }
    }

    /// the pieces of the net tied to its largest: by the shortest way that `kosten(from, to)` allows (what it is worth to go there; f32::MAX: not at
    /// all).  What cannot be tied is taken away, but what one of `halten` lies on
    pub fn zusammenfuehren(&mut self, typ: u16, weit: f32, kosten: &dyn Fn(P, P) -> f32, halten: &dyn Fn(P) -> bool) {
        let mut lassen: Vec<P> = Vec::new();
        for _ in 0..80 {
            let netz = &self.netz;
            let v = netz.gruppen(KEIN_WEG);
            let mut lang = vec![0.0f32; v.len()];
            for k in netz.k.iter().filter(|k| k.typ < KEIN_WEG) {
                lang[v[k.a as usize] as usize] += abstand(netz.p[k.a as usize], netz.p[k.b as usize]);
            }
            let Some(haupt) = (0..lang.len()).max_by(|&a, &b| lang[a].total_cmp(&lang[b])) else { return };
            let Some(lose) = (0..lang.len()).filter(|&i| i != haupt && lang[i] > 0.0 && !lassen.contains(&netz.p[i])).max_by(|&a, &b| lang[a].total_cmp(&lang[b])) else { break };
            let stellen = |teil: usize| -> Vec<(P, P, u16)> { netz.k.iter().filter(|k| k.typ < KEIN_WEG && v[k.a as usize] as usize == teil).map(|k| (netz.p[k.a as usize], netz.p[k.b as usize], k.typ)).collect() };
            let (a, b) = (stellen(lose), stellen(haupt));
            let mut best = (weit, (0.0, 0.0), (0.0, 0.0));
            for s in &a {
                let n = (abstand(s.0, s.1) / 14.0) as usize + 1;
                for i in 0..=n {
                    let p = mi(s.0, s.1, i as f32 / n as f32);
                    for t in &b {
                        let (d, x) = lot(p, t.0, t.1);
                        if d < best.0 * best.0 {
                            let q = mi(t.0, t.1, x);
                            let k = kosten(p, q);
                            if k < best.0 {
                                best = (k, p, q);
                            }
                        }
                    }
                }
            }
            if best.0 < weit {
                let (p, q) = (best.1, best.2);
                let x = self.anker(p, q, typ).filter(|x| abstand(*x, p) < 30.0).unwrap_or(p);
                let y = self.anker(q, x, typ).filter(|y| abstand(*y, q) < 30.0).unwrap_or(q);
                self.netz.legen(&[x, mi(x, y, 0.5), y], typ);
            } else {
                lassen.push(self.netz.p[lose]);
            }
        }
        // ---- what still hangs on nothing
        let v = self.netz.gruppen(KEIN_WEG);
        let mut lang = vec![0.0f32; v.len()];
        let mut bleibt = vec![false; v.len()];
        for k in self.netz.k.iter().filter(|k| k.typ < KEIN_WEG) {
            let t = v[k.a as usize] as usize;
            lang[t] += abstand(self.netz.p[k.a as usize], self.netz.p[k.b as usize]);
            bleibt[t] |= halten(self.netz.p[k.a as usize]) || halten(self.netz.p[k.b as usize]);
        }
        if let Some(haupt) = (0..lang.len()).max_by(|&a, &b| lang[a].total_cmp(&lang[b])) {
            bleibt[haupt] = true;
        }
        let weg: Vec<bool> = self.netz.k.iter().map(|k| k.typ < KEIN_WEG && !bleibt[v[k.a as usize] as usize]).collect();
        self.netz.ohne(&weg);
    }
}

/// a line that nothing touches is one whole stretch, however short
fn laeufe_ganz(a: usize, b: usize, n: usize) -> bool {
    a == 0 && b == n - 1
}

/// loose ends (their tip is not `ein`) shorter than `kurz` go; the others end `zurueck` m before what they ran against, so that one can turn there.
/// Paths that lead nowhere go altogether
pub fn kappen(netz: &mut Netz, ein: &dyn Fn(P) -> bool, kurz: f32, zurueck: f32) {
    for _ in 0..4 {
        let mut weg = vec![false; netz.k.len()];
        let mut teile: Vec<(u32, u32, f32)> = Vec::new();
        for n in 0..netz.p.len() as u32 {
            if netz.grad(n, KEIN_WEG) != 1 || ein(netz.p[n as usize]) {
                continue;
            }
            let (mut m, mut l) = (n, 0.0);
            let mut kette: Vec<(u32, u32)> = Vec::new();
            let mut fuss = false;
            while let Some(e) = netz.an(m, KEIN_WEG).find(|e| kette.last().is_none_or(|k| k.0 != *e)) {
                fuss |= netz.k[e as usize].typ >= super::strassen::KEINE;
                kette.push((e, m));
                l += abstand(netz.p[netz.k[e as usize].a as usize], netz.p[netz.k[e as usize].b as usize]);
                m = netz.gegen(e, m);
                if netz.grad(m, KEIN_WEG) != 2 || kette.len() > 400 {
                    break;
                }
            }
            // (does it end in the open already: nothing but the way itself at its tip)
            let offen = netz.grad(n, u16::MAX) == 1;
            if l < kurz + if offen { 0.0 } else { zurueck } || fuss {
                for k in kette {
                    weg[k.0 as usize] = true;
                }
            } else if !offen {
                let mut rest = zurueck;
                for (e, von) in kette {
                    let le = abstand(netz.p[netz.k[e as usize].a as usize], netz.p[netz.k[e as usize].b as usize]);
                    if le <= rest + 1.0 {
                        weg[e as usize] = true;
                        rest -= le;
                        if rest <= 0.0 {
                            break;
                        }
                    } else {
                        teile.push((e, von, rest));
                        break;
                    }
                }
            }
        }
        if !weg.iter().any(|w| *w) && teile.is_empty() {
            break;
        }
        for (e, von, s) in teile {
            let (p, q) = (netz.p[von as usize], netz.p[netz.gegen(e, von) as usize]);
            let vorn = netz.k[e as usize].a == von;
            netz.teilen(e, hin(p, einheit(minus(q, p)), s));
            weg.resize(netz.k.len(), false);
            // (the edge keeps its number up to the new corner, what comes after it has a new one)
            let ab = if vorn { e as usize } else { netz.k.len() - 1 };
            weg[ab] = true;
        }
        weg.resize(netz.k.len(), false);
        netz.ohne(&weg);
    }
}

/// a short street that only paths go on from is a path itself
pub fn stichwege(netz: &mut Netz, kurz: f32) {
    use super::strassen::{FUSS, KEINE};
    for _ in 0..3 {
        let mut neu: Vec<u32> = Vec::new();
        for n in 0..netz.p.len() as u32 {
            if netz.grad(n, KEINE) != 1 || netz.grad(n, KEIN_WEG) < 2 {
                continue;
            }
            let (mut m, mut l, mut kette) = (n, 0.0, Vec::new());
            while let Some(e) = netz.an(m, KEINE).find(|e| kette.last() != Some(e)) {
                kette.push(e);
                l += abstand(netz.p[m as usize], netz.p[netz.gegen(e, m) as usize]);
                m = netz.gegen(e, m);
                if netz.grad(m, KEINE) != 2 || l > kurz {
                    break;
                }
            }
            if l < kurz {
                neu.extend(kette);
            }
        }
        if neu.is_empty() {
            break;
        }
        for e in neu {
            netz.k[e as usize].typ = FUSS;
        }
    }
}

/// where a road of the land (`klasse`, else u16::MAX) would go over into a street in a brook or right beside it, it takes as much of the street as leads to dry
/// ground behind the water, up to the next junction
fn ueber_den_bach(netz: &Netz, klasse: &mut [u16], wasser: &dyn Fn(f32, f32) -> f32) {
    const TROCKEN: f32 = 14.0;
    let tief = |p: P| wasser(p.0, p.1);
    for e in 0..klasse.len() {
        if klasse[e] == u16::MAX {
            continue;
        }
        for start in [netz.k[e].a, netz.k[e].b] {
            if tief(netz.p[start as usize]) >= TROCKEN {
                continue;
            }
            let (mut n, mut l, mut nass, mut dazu) = (start, 0.0, tief(netz.p[start as usize]) < 0.0, Vec::new());
            while l < 90.0 {
                let mut an = netz.an(n, super::strassen::KEINE).filter(|k| klasse[*k as usize] == u16::MAX && !dazu.contains(k));
                let (Some(k), None) = (an.next(), an.next()) else { break };
                let m = netz.gegen(k, n);
                let (p, q) = (netz.p[n as usize], netz.p[m as usize]);
                nass |= tief(mi(p, q, 0.5)) < 0.0 || tief(q) < 0.0;
                l += abstand(p, q);
                dazu.push(k);
                n = m;
                if tief(q) >= TROCKEN {
                    if nass {
                        dazu.iter().for_each(|k| klasse[*k as usize] = klasse[e]);
                    }
                    break;
                }
            }
        }
    }
}

/// the roads outside of `rand` that lead to where the region's come in: taken out of the net, as lines with their class
/// (`einwaerts`: which way each of `ein` comes in: the road begins that way, and goes over into the street without a bend; `wasser`: how far the shore is:
/// where the edge runs along a brook, the road goes on over it, so that both meet behind its bridge and not on it)
pub fn landwege(netz: &mut Netz, rand: &[P], ein: &[(P, crate::typen::Klasse)], einwaerts: &[P], wasser: &dyn Fn(f32, f32) -> f32) -> Vec<(Vec<P>, crate::typen::Klasse)> {
    use crate::typen::Klasse;
    let mut klasse = vec![u16::MAX; netz.k.len()];
    let mut e: Vec<(P, Klasse)> = ein.to_vec();
    e.sort_by_key(|e| e.1);
    let draussen = |netz: &Netz, k: u32| { let k = &netz.k[k as usize]; k.typ < super::strassen::KEINE && !drin(rand, mi(netz.p[k.a as usize], netz.p[k.b as usize], 0.5)) };
    for (p, k) in e {
        let mut stapel: Vec<u32> = netz.ecken_nah(p, 1.5);
        while let Some(n) = stapel.pop() {
            let an: Vec<u32> = netz.an(n, super::strassen::KEINE).collect();
            for e in an {
                if klasse[e as usize] == u16::MAX && draussen(netz, e) {
                    klasse[e as usize] = k as u16;
                    stapel.push(netz.gegen(e, n));
                }
            }
        }
    }
    if klasse.iter().all(|k| *k == u16::MAX) {
        return Vec::new();
    }
    ueber_den_bach(netz, &mut klasse, wasser);
    let mut land = Netz::neu(rand.iter().map(|p| laenge(*p)).fold(0.0, f32::max).max(ein.iter().map(|e| laenge(e.0)).fold(0.0, f32::max)) + 20.0);
    for (k, c) in netz.k.iter().zip(&klasse).filter(|k| *k.1 != u16::MAX) {
        land.legen(&[netz.p[k.a as usize], netz.p[k.b as usize]], *c);
    }
    let weg: Vec<bool> = klasse.iter().map(|k| *k != u16::MAX).collect();
    netz.ohne(&weg);
    const KLASSEN: [Klasse; 7] = [Klasse::Autobahn, Klasse::Haupt, Klasse::Neben, Klasse::Weg, Klasse::Feldweg, Klasse::Waldweg, Klasse::Bahn];
    // (cut where one ends on another: both ends of each piece stay where they are, and it goes on through there without a bend)
    let mut roh: Vec<(Vec<P>, u16)> = Vec::new();
    let mut durch: Vec<[Option<P>; 2]> = Vec::new();
    for (l, t) in land.zuege() {
        let n = l.len();
        let mut von = (0usize, None);
        for i in 1..n {
            let knoten = i + 1 < n && land.ecken_nah(l[i], 0.05).first().is_some_and(|k| land.grad(*k, u16::MAX) > 2);
            if knoten || i + 1 == n {
                let d = knoten.then(|| einheit(minus(l[i + 1], l[i - 1])));
                roh.push((l[von.0..=i].to_vec(), t));
                durch.push([von.1, d]);
                von = (i, d);
            }
        }
    }
    let glatt: Vec<Vec<P>> = roh.iter().zip(&durch).map(|((l, _), durch)| {
        // ---- which way it runs at both its ends
        let n = l.len();
        let weg = |p: P, q: P| -> Option<P> {
            if let Some(i) = ein.iter().position(|e| abstand(e.0, p) < 1.5) {
                return einwaerts.get(i).copied();
            }
            // (the one street it goes on in)
            let k = *netz.ecken_nah(p, 0.5).first()?;
            let st: Vec<u32> = netz.an(k, super::strassen::KEINE).collect();
            if st.len() != 1 {
                return None;
            }
            // (over its first 20 m)
            let (mut m, mut e, mut l) = (k, st[0], 0.0);
            let mut z = netz.p[k as usize];
            while l < 20.0 {
                m = netz.gegen(e, m);
                l += abstand(z, netz.p[m as usize]);
                z = netz.p[m as usize];
                if netz.grad(m, super::strassen::KEINE) != 2 {
                    break;
                }
                e = netz.an(m, super::strassen::KEINE).find(|x| *x != e)?;
            }
            let d = einheit(minus(z, p));
            // (not if that is a corner anyway)
            (skalar(d, einheit(minus(p, q))) > 0.2).then_some(d)
        };
        let (a, b) = (weg(l[0], l[1]).map(|d| if skalar(d, minus(l[1], l[0])) < 0.0 { mal(d, -1.0) } else { d }), weg(l[n - 1], l[n - 2]).map(|d| if skalar(d, minus(l[n - 1], l[n - 2])) < 0.0 { mal(d, -1.0) } else { d }));
        let enden = [durch[0].or(a), durch[1].or(b)];
        // (as it lies, if it bends widely: it has been made so with the water and the rails in mind)
        let (g, eigen) = (weich(l, enden[0], enden[1]), super::bogen::engster(l, enden));
        if eigen > 14.0 || 1.2 * eigen >= super::bogen::engster(&g, enden) { l.clone() } else { g }
    }).collect();
    // (where two would cross that did not, both stay as they were drawn)
    let kreuzt = |a: &[P], b: &[P]| {
        let nah = |p: P| [b[0], b[b.len() - 1]].iter().any(|q| abstand(*q, p) < 1.5);
        a.windows(2).any(|x| b.windows(2).any(|y| schnitt(x[0], x[1], y[0], y[1]).is_some_and(|(t, _)| !nah(mi(x[0], x[1], t)))))
    };
    let schlecht: Vec<bool> = (0..glatt.len()).map(|i| (0..glatt.len()).any(|j| j != i && kreuzt(&glatt[i], &glatt[j]))).collect();
    roh.into_iter().zip(glatt).zip(schlecht).map(|(((l, t), g), s)| (if s { l } else { g }, KLASSEN[t as usize])).collect()
}

/// a line in long bends: begun and ended in these directions (None: as it does)
pub fn weich(l: &[P], anfang: Option<P>, ende: Option<P>) -> Vec<P> {
    let ganz = bogenmass(l);
    if ganz < 24.0 {
        return l.to_vec();
    }
    let mut p = gleichmaessig(l, (ganz / 3.0).min(34.0));
    let n = p.len();
    // (what lies next to an end lies in its direction)
    for _ in 0..3 {
        if let Some(d) = anfang {
            let s = abstand(p[0], p[1]);
            p[1] = mi(p[1], hin(p[0], d, s), 0.6);
        }
        if let Some(d) = ende {
            let s = abstand(p[n - 1], p[n - 2]);
            p[n - 2] = mi(p[n - 2], hin(p[n - 1], d, -s), 0.6);
        }
        glaetten(&mut p, 1, false);
    }
    let t: Vec<P> = (0..n).map(|i| match (i, anfang, ende) {
        (0, Some(d), _) => d,
        (i, _, Some(d)) if i == n - 1 => d,
        _ => einheit(minus(p[(i + 1).min(n - 1)], p[i.saturating_sub(1)])),
    }).collect();
    let mut out = vec![p[0]];
    for i in 1..n {
        let (a, b, s) = (p[i - 1], p[i], abstand(p[i - 1], p[i]));
        let z = (s / 4.0) as usize + 1;
        for k in 1..=z {
            let u = k as f32 / z as f32;
            let (u2, u3) = (u * u, u * u * u);
            let (h0, h1, h2, h3) = (2.0 * u3 - 3.0 * u2 + 1.0, u3 - 2.0 * u2 + u, 3.0 * u2 - 2.0 * u3, u3 - u2);
            out.push(if k == z { b } else { (h0 * a.0 + h1 * s * t[i - 1].0 + h2 * b.0 + h3 * s * t[i].0, h0 * a.1 + h1 * s * t[i - 1].1 + h2 * b.1 + h3 * s * t[i].1) });
        }
    }
    out
}

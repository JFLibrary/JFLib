//! No street has a corner where nothing joins it: a graph's ways bend as widely as their kind needs, so that a long lorry keeps his lane.  Over water and
//! rails they run straight, and as far as such a lorry is long before and behind them.
//!
//! What lies between two junctions is a chain.  Where one bends too tightly its points give way to the middle of their neighbours, there alone and until the
//! bend is wide enough: a corner becomes an arc, a zigzag of short legs a gentle S.  Whatever else hangs on its corners (borders, paths) comes along.

use super::geo::*;
use super::linien::{Kante, Netz};
use super::strassen::*;
use crate::typen::P;
use alloc::vec;
use core::f32::consts::TAU;
use alloc::vec::Vec;

/// as far as this from the water, from a line of rails a street runs straight on (m)
const AM_WASSER: f32 = 14.0;
const AM_GLEIS: f32 = 14.0;
/// no bend beside those is tighter than this, whatever the street is: who leaves a bridge has no room aside
const AM_KOPF: f32 = 15.0;
/// a point of a chain every so many metres
const JE: f32 = 3.0;

/// how widely the middle of a street of this kind bends at the least (m)
pub fn radius(typ: u16) -> f32 {
    match typ {
        MAGISTRALE | RING => 32.0,
        HAUPT | ALLEE => 24.0,
        DORF | GESCHAEFT | SAMMEL | GEWERBE => 20.0,
        MARKT => 9.0,
        GASSE | ENGE | STICH | DORFGASSE => 11.0,
        _ => 16.0,
    }
}

/// ... and of a road of the region's where it comes into a place
pub fn der_strasse(k: crate::typen::Klasse) -> f32 {
    use crate::typen::Klasse::*;
    match k { Autobahn | Haupt => 36.0, Neben => 26.0, _ => 15.0 }
}

pub struct Bogen<'a> {
    /// where a road of the region comes in: which way (such a corner stays where it is), how widely that road bends
    pub ein: &'a dyn Fn(P) -> Option<(P, f32)>,
    /// may a street lie there
    pub frei: &'a dyn Fn(P) -> bool,
    /// how far the water is (< 0: in it)
    pub wasser: &'a dyn Fn(f32, f32) -> f32,
    pub bahn: &'a [Vec<P>],
    /// so far a street moves aside at most
    pub weit: f32,
    /// the squares' corners stay as they are
    pub platz: bool,
}

#[derive(Clone, Copy)]
struct Glied {
    p: P,
    /// where it was
    von: P,
    /// a corner of the graph
    ecke: u32,
    /// the kind of the piece that ends here
    typ: u16,
    /// how widely it should bend here
    soll: f32,
    fest: bool,
}

impl Bogen<'_> {
    /// all of a graph's streets
    pub fn runden(&self, netz: &mut Netz) {
        // (a corner that something else needs exactly there: a square's, a site's)
        let mut fest: Vec<bool> = (0..netz.p.len() as u32).map(|n| self.platz && netz.an(n, u16::MAX).any(|e| matches!(netz.k[e as usize].typ, MARKT | GRENZE)) || (self.ein)(netz.p[n as usize]).is_some()).collect();
        let mut getan = vec![false; netz.k.len()];
        let mut n = 0u32;
        while (n as usize) < netz.p.len() {
            if (n as usize) < fest.len() && (netz.grad(n, KEINE) != 2 || fest[n as usize]) {
                for e in netz.an(n, KEINE).collect::<Vec<_>>() {
                    if getan[e as usize] || self.platz && netz.k[e as usize].typ == MARKT {
                        continue;
                    }
                    // ---- on to the next junction
                    let (mut kette, mut kanten) = (vec![n], vec![e]);
                    getan[e as usize] = true;
                    let (mut m, mut k) = (netz.gegen(e, n), e);
                    loop {
                        kette.push(m);
                        if fest[m as usize] || netz.grad(m, KEINE) != 2 || m == n {
                            break;
                        }
                        let Some(w) = netz.an(m, KEINE).find(|x| *x != k && !getan[*x as usize]) else { break };
                        getan[w as usize] = true;
                        kanten.push(w);
                        k = w;
                        m = netz.gegen(w, m);
                    }
                    self.kette(netz, &kette, &kanten);
                    fest.resize(netz.p.len(), false);
                    getan.resize(netz.k.len(), true);
                }
            }
            n += 1;
        }
        netz.aufraeumen();
    }

    /// one chain: its corners, its edges
    fn kette(&self, netz: &mut Netz, kette: &[u32], kanten: &[u32]) {
        let mut v: Vec<Glied> = vec![Glied { p: netz.p[kette[0] as usize], von: netz.p[kette[0] as usize], ecke: kette[0], typ: 0, soll: 0.0, fest: true }];
        for (i, e) in kanten.iter().enumerate() {
            let (a, b, typ) = (netz.p[kette[i] as usize], netz.p[kette[i + 1] as usize], netz.k[*e as usize].typ);
            let z = (abstand(a, b) / JE + 0.5) as usize;
            for j in 1..z {
                let p = mi(a, b, j as f32 / z as f32);
                v.push(Glied { p, von: p, ecke: u32::MAX, typ, soll: radius(typ), fest: false });
            }
            v.push(Glied { p: b, von: b, ecke: kette[i + 1], typ, soll: radius(typ), fest: false });
        }
        let n = v.len();
        v[n - 1].fest = true;
        if n < 4 {
            return;
        }
        let ein = [(self.ein)(v[0].p), (self.ein)(v[n - 1].p)];
        let enden = ein.map(|e| e.map(|e| e.0));
        (v[0].soll, v[n - 1].soll) = (v[1].soll, v[n - 1].soll.max(v[n - 2].soll));
        // (the first of a place's street is still the region's road)
        for (k, e) in ein.iter().enumerate() {
            if let Some(e) = e {
                for i in 0..n {
                    let ab = JE * if k == 0 { i } else { n - 1 - i } as f32;
                    v[i].soll = v[i].soll.max(e.1 * (1.0 - (ab - 30.0) / 60.0).clamp(0.0, 1.0));
                }
            }
        }
        // (straight as far as the deck's corners reach; where that leaves the bend beside it no room, as far as its middle does)
        let (mut neu, erweitert, eng) = self.versuch(netz, &v, enden, kette, kanten, true);
        if erweitert && eng > 0 {
            let (kurz, _, eng_kurz) = self.versuch(netz, &v, enden, kette, kanten, false);
            if eng_kurz + 1 < eng {
                neu = kurz;
            }
        }
        if let Some(v) = neu {
            self.legen(netz, &v, kanten);
        }
    }

    /// how a chain would run (None: as it does), whether its straight stretches go on for the sake of a deck's corners (`ecken`: may they), how much of it bends
    /// too tightly
    fn versuch(&self, netz: &Netz, alt: &[Glied], enden: [Option<P>; 2], kette: &[u32], kanten: &[u32], ecken: bool) -> (Option<Vec<Glied>>, bool, usize) {
        let mut v = alt.to_vec();
        let n = v.len();
        let erweitert = self.gerade(&mut v, ecken);
        let geradeaus = v.iter().zip(alt).any(|(a, b)| abstand2(a.p, b.p) > 0.25);
        if !geradeaus && enge(&v, enden, 0.8) == 0 {
            return (None, erweitert, 0);
        }
        // ---- as wide as it should be, else as far as there is room; where it would run into something it stays as it was
        let mut start = v;
        for r in [1.0f32, 0.75, 0.75, 0.55, 0.55, 0.4, 0.4, 0.4, 0.4] {
            let mut v = start.clone();
            self.weiten(&mut v, enden, r);
            let Some(i) = self.stoesst(netz, &v, kette, kanten) else {
                let eng = enge(&v, enden, 0.95);
                return (Some(v), erweitert, eng);
            };
            if r < 1.0 {
                for g in &mut start[i.saturating_sub(4)..(i + 5).min(n)] {
                    (g.p, g.fest) = (g.von, true);
                }
            }
        }
        (None, erweitert, enge(alt, enden, 0.95))
    }

    /// over water, over rails: from a lorry's length before to as far behind them in one line (`ecken`: so far from the deck's corners, not only from its
    /// middle).  Did that make one longer?
    fn gerade(&self, v: &mut [Glied], ecken: bool) -> bool {
        let n = v.len();
        let mut s = vec![0.0f32; n];
        for i in 1..n {
            s[i] = s[i - 1] + abstand(v[i - 1].p, v[i].p);
        }
        // (from where to where, and how much of that is only for the deck's corners)
        let mut stellen: Vec<(f32, f32, [f32; 2])> = Vec::new();
        for i in 0..n {
            if (self.wasser)(v[i].p.0, v[i].p.1) < 0.0 {
                match stellen.last_mut() { Some(l) if s[i] - AM_WASSER - l.1 < 8.0 => l.1 = s[i] + AM_WASSER, _ => stellen.push((s[i] - AM_WASSER, s[i] + AM_WASSER, [0.0; 2])) }
            }
        }
        // (the deck reaches as far as an edge of the street is over the water: where the river goes askew under it, some metres farther on both sides)
        for (a, b, dazu) in stellen.iter_mut().filter(|_| ecken) {
            let am_rand = |i: usize| {
                let q = mal(innen(einheit(minus(v[(i + 1).min(n - 1)].p, v[i.saturating_sub(1)].p))), if v[i].typ >= KEINE { 1.5 } else { 5.5 });
                [plus(v[i].p, q), minus(v[i].p, q)].iter().any(|p| (self.wasser)(p.0, p.1) < 0.5)
            };
            let (von, bis) = (*a + AM_WASSER, *b - AM_WASSER);
            *a = (0..n).rev().filter(|&i| s[i] < von).take_while(|&i| von - s[i] < 9.0 && am_rand(i)).last().map_or(*a, |i| s[i] - AM_WASSER);
            *b = (0..n).filter(|&i| s[i] > bis).take_while(|&i| s[i] - bis < 9.0 && am_rand(i)).last().map_or(*b, |i| s[i] + AM_WASSER);
            *dazu = [von - AM_WASSER - *a, *b - bis - AM_WASSER];
        }
        for l in self.bahn {
            for i in 1..n {
                for w in l.windows(2) {
                    if let Some((t, _)) = schnitt(v[i - 1].p, v[i].p, w[0], w[1]) {
                        let m = s[i - 1] + (s[i] - s[i - 1]) * t;
                        stellen.push((m - AM_GLEIS, m + AM_GLEIS, [0.0; 2]));
                    }
                }
            }
        }
        let erweitert = stellen.iter().any(|l| l.2[0] + l.2[1] > 0.5);
        // (two tracks, a brook beside the line: one stretch)
        stellen.sort_by(|a, b| a.0.total_cmp(&b.0));
        stellen.dedup_by(|b, a| { let eins = b.0 < a.1; if eins { if b.1 > a.1 { (a.1, a.2[1]) = (b.1, b.2[1]) } } eins });
        for (a, b, dazu) in stellen {
            // (one that comes along the water and turns onto its bridge: straight for as much less as it takes to have a line across; none: it runs along the
            // water, not over it)
            for (g, _) in v.iter_mut().zip(&s).filter(|g| *g.1 > a - 30.0 && *g.1 < b + 30.0) {
                g.soll = g.soll.max(AM_KOPF);
            }
            let strecke = |von: f32, bis: f32| {
                let i = s.partition_point(|x| *x < von).min(n - 1);
                let j = s.partition_point(|x| *x <= bis).saturating_sub(1);
                (j > i + 1 && abstand(v[i].p, v[j].p) > 0.8 * (s[j] - s[i])).then_some((i, j))
            };
            // (whether it has to turn to get across is seen without what is there for the corners)
            let knapp = [0.0f32, 3.0, 6.0, 9.0].iter().find_map(|ab| strecke(a + dazu[0] + ab, b - dazu[1] - ab));
            let quer = knapp.and_then(|(i, j)| Some(((i, j), self.quer(v, (i, j), s[j] - s[i])?)));
            let ganz = [0.0f32, 3.0, 6.0, 9.0].iter().find_map(|ab| strecke(a + ab, b - ab)).or(knapp);
            let Some(((i, j), (p, q))) = quer.or_else(|| ganz.map(|(i, j)| ((i, j), (v[i].p, v[j].p)))) else { continue };
            let schon = (i..=j).all(|k| lot(v[k].p, p, q).0 < 0.04);
            for k in i..=j {
                if !schon {
                    v[k].p = mi(p, q, (s[k] - s[i]) / (s[j] - s[i]));
                }
                v[k].fest = true;
            }
        }
        erweitert
    }

    /// a brook that a street would go along on a bridge of fifty metres: it turns there and goes across, as long as no house stands (from where to where its
    /// straight stretch goes then; None: it goes across already, or there is no room for that)
    fn quer(&self, v: &[Glied], (i, j): (usize, usize), lang: f32) -> Option<(P, P)> {
        // (so far it may be from square across: the cosine of 52 degrees; what it gets: 38)
        const SCHRAEG: f32 = 0.616;
        const SOLL: (f32, f32) = (0.788, 0.616);
        if !self.platz || i == 0 || j + 1 >= v.len() || v[i..=j].iter().any(|g| g.fest) {
            return None;
        }
        let nass = |p: P| (self.wasser)(p.0, p.1);
        let (a, b) = ((i..=j).find(|&k| nass(v[k].p) < 0.0)?, (i..=j).rfind(|&k| nass(v[k].p) < 0.0)?);
        // ---- across the water: away from it where the street comes to it
        let e = v[a.max(1) - 1].p;
        let n = minus((nass((e.0 + 1.5, e.1)), nass((e.0, e.1 + 1.5))), (nass((e.0 - 1.5, e.1)), nass((e.0, e.1 - 1.5))));
        if laenge(n) < 0.5 {
            return None;
        }
        let (n, r) = (einheit(n), einheit(minus(v[j].p, v[i].p)));
        let c = skalar(n, r).abs();
        if c > SCHRAEG {
            return None;
        }
        let (n, t) = (mal(n, if skalar(n, r) < 0.0 { -1.0 } else { 1.0 }), innen(n));
        let neu = plus(mal(n, SOLL.0), mal(t, if skalar(t, r) < 0.0 { -SOLL.1 } else { SOLL.1 }));
        let ueber = abstand(v[a].p, v[b].p) * c / SOLL.0;
        let halb = 0.5 * (ueber + 2.0 * AM_WASSER).min(lang);
        let m = mi(v[a].p, v[b].p, 0.5);
        let (p, q) = (hin(m, neu, -halb), hin(m, neu, halb));
        let geht = |k: usize, p: P| abstand(p, v[k].von) < 1.2 * self.weit && (self.frei)(p) && nass(p) > 6.0;
        (geht(i, p) && geht(j, q) && nass(m) < 0.5).then_some((p, q))
    }

    fn weiten(&self, v: &mut [Glied], enden: [Option<P>; 2], r: f32) {
        let n = v.len();
        let mut p: Vec<P> = v.iter().map(|g| g.p).collect();
        let fest: Vec<bool> = v.iter().map(|g| g.fest).collect();
        let soll: Vec<f32> = (0..n).map(|i| r * v[i].soll.max(v[(i + 1).min(n - 1)].soll)).collect();
        let darf = |i: usize, alt: P, q: P| abstand2(q, v[i].von) < self.weit * self.weit && ((self.frei)(q) || !(self.frei)(alt));
        weiten(&mut p, &fest, &soll, [enden[0], enden[1].map(|d| mal(d, -1.0))], &darf);
        for (g, p) in v.iter_mut().zip(p) {
            g.p = p;
        }
    }

    /// the first piece of it that crosses something, or comes too near to something it was not as near before
    fn stoesst(&self, netz: &Netz, v: &[Glied], kette: &[u32], kanten: &[u32]) -> Option<usize> {
        let eigen = |e: u32| kanten.contains(&e);
        for (i, w) in v.windows(2).enumerate() {
            if abstand2(w[0].p, w[0].von) + abstand2(w[1].p, w[1].von) < 0.01 {
                continue;
            }
            let mut gut = true;
            netz.kanten_um(w[0].p, w[1].p, 30.0, &mut |e| {
                let k = &netz.k[e as usize];
                // (once the blocks are cut only streets matter)
                if !gut || eigen(e) || k.a == k.b || !self.platz && k.typ >= KEINE {
                    return;
                }
                // (what hangs on one of its corners comes along)
                let ort = |n: u32| v.iter().find(|g| g.ecke == n).map_or(netz.p[n as usize], |g| g.p);
                let (a, b) = (ort(k.a), ort(k.b));
                let (ha, hb) = (kette.contains(&k.a), kette.contains(&k.b));
                if let Some((t, u)) = schnitt(w[0].p, w[1].p, a, b) {
                    let l = abstand(a, b);
                    let nah = |x: f32| x * l < 0.05;
                    gut = ha && nah(u) || hb && nah(1.0 - u) || (t < 1e-3 && w[0].ecke != u32::MAX || t > 0.999 && w[1].ecke != u32::MAX) && (ha || hb);
                }
                // (beside another street there is room for both, or it lay as near before)
                if k.typ < KEINE && !ha && !hb {
                    let d = lot(w[1].p, a, b).0;
                    let soll = flucht(w[1].typ) + flucht(k.typ) + 2.0;
                    let vor = lot(w[1].von, a, b).0;
                    // (near its ends the streets it meets run beside it)
                    let am_ende = abstand2(w[1].p, v[0].p).min(abstand2(w[1].p, v[v.len() - 1].p)) < 45.0 * 45.0;
                    gut &= d > soll * soll || d > vor * if am_ende { 0.5 } else { 0.8 };
                }
            });
            if !gut {
                return Some(i);
            }
        }
        self.spitz(netz, v, kanten)
    }

    /// where at one of its ends it now leaves nearly the same way as another street does
    fn spitz(&self, netz: &Netz, v: &[Glied], kanten: &[u32]) -> Option<usize> {
        const WEIT: f32 = 15.0;
        let n = v.len();
        for hinten in [false, true] {
            let an = |i: usize| if hinten { &v[n - 1 - i] } else { &v[i] };
            let ecke = an(0).ecke;
            let i = ((WEIT / JE) as usize).min(n - 1);
            let (neu, alt) = (einheit(minus(an(i).p, an(0).p)), einheit(minus(an(i).von, an(0).von)));
            for e in netz.an(ecke, KEINE).filter(|e| !kanten.contains(e)) {
                // ---- the other one's way over as many metres
                let (mut m, mut k, mut l) = (netz.gegen(e, ecke), e, 0.0);
                let mut vor = ecke;
                loop {
                    l += abstand(netz.p[vor as usize], netz.p[m as usize]);
                    if l > WEIT || netz.grad(m, KEINE) != 2 {
                        break;
                    }
                    let Some(w) = netz.an(m, KEINE).find(|x| *x != k) else { break };
                    (vor, m, k) = (m, netz.gegen(w, m), w);
                }
                let o = einheit(minus(netz.p[m as usize], netz.p[ecke as usize]));
                if skalar(neu, o) > 0.78 && skalar(neu, o) > skalar(alt, o) + 0.02 {
                    return Some(if hinten { n - 1 - i.min(3) } else { i.min(3) });
                }
            }
        }
        None
    }

    fn legen(&self, netz: &mut Netz, v: &[Glied], kanten: &[u32]) {
        for g in v.iter().filter(|g| g.ecke != u32::MAX) {
            netz.p[g.ecke as usize] = g.p;
        }
        // (a corner on which something else hangs stays one, else only what the line needs)
        let bleibt: Vec<bool> = v.iter().enumerate().map(|(i, g)| i == 0 || i + 1 == v.len() || v[i + 1].typ != g.typ || g.ecke != u32::MAX && netz.grad(g.ecke, u16::MAX) > 2).collect();
        let mut von = 0;
        let mut neu: Vec<Kante> = Vec::new();
        let mut letzter = v[0].ecke;
        for i in 1..v.len() {
            if !bleibt[i] {
                continue;
            }
            let t: Vec<P> = v[von..=i].iter().map(|g| g.p).collect();
            let t = duenn(&t, 0.09);
            for (j, p) in t.iter().enumerate().skip(1) {
                let e = if j + 1 == t.len() && v[i].ecke != u32::MAX { v[i].ecke } else { netz.neue_ecke(*p) };
                neu.push(Kante { a: letzter, b: e, typ: v[i].typ });
                letzter = e;
            }
            von = i;
        }
        netz.ersetzen(kanten, &neu);
    }
}

/// A line's points give way where it bends more tightly than `soll` (the radius at each): the corner inwards, what lies before and behind it a little
/// outwards; where the corner may not (`fest`: a site, the water, a stretch that has to be straight; `darf(which, from, to)`) the others swing out as far as
/// it takes.  `enden`: the way it comes in at its first point and goes out at its last
pub fn weiten(p: &mut [P], fest: &[bool], soll: &[f32], enden: [Option<P>; 2], darf: &dyn Fn(usize, P, P) -> bool) {
    let n = p.len();
    // ---- away from what is straight in its line, over into the way it goes on: two bends of that radius, a straight between them
    for i in 0..n {
        for vor in [true, false] {
            // (which way it leaves there)
            let aus = match (i, vor) {
                _ if !fest[i] => continue,
                (0, false) => continue,
                (0, true) => enden[0],
                (i, true) if i + 1 == n => continue,
                (i, false) if i + 1 == n => enden[1].map(|d| mal(d, -1.0)),
                (i, true) if !fest[i + 1] && fest[i - 1] => Some(einheit(minus(p[i], p[i - 1]))),
                (i, false) if !fest[i - 1] && fest[i + 1] => Some(einheit(minus(p[i], p[i + 1]))),
                _ => None,
            };
            let Some(u) = aus else { continue };
            let an = |k: usize| if vor { i + k } else { i - k };
            let bis = if vor { n - 1 - i } else { i };
            let frei = (1..=bis).take_while(|&k| !fest[an(k)]).count();
            if frei < 2 || skalar(u, einheit(minus(p[an(1)], p[i]))) > 0.9995 && skalar(u, einheit(minus(p[an(2)], p[an(1)]))) > 0.99 {
                continue;
            }
            let mut best: Option<(f32, usize, Weg)> = None;
            'r: for r in [1.04f32, 0.8, 0.6, 0.45] {
                let r = r * soll[i];
                let mut alt = abstand(p[i], p[an(1)]);
                for k in 2..=(frei + 1).min(bis) {
                    alt += abstand(p[an(k - 1)], p[an(k)]);
                    // (its last point: does it go on straight there, does the line end there)
                    let z = an(k);
                    let hin_da = if !fest[z] || k < bis && fest[an(k + 1)] {
                        if k < bis { Some(einheit(minus(p[an(k + 1)], p[z]))) } else { None }
                    } else if k == bis {
                        enden[usize::from(vor)].map(|d| if vor { d } else { mal(d, -1.0) })
                    } else {
                        continue;
                    };
                    let Some(w) = Weg::neu(p[i], u, p[z], hin_da, r) else { continue };
                    let wert = w.lang / alt.max(1.0) + if w.lang < 1.12 * alt + 1.0 { 0.0 } else { 1.0 };
                    if best.as_ref().is_some_and(|b| wert > b.0 - 0.02 * (k - b.1) as f32) {
                        continue;
                    }
                    if (1..k).all(|j| { let q = w.an(w.lang * j as f32 / k as f32); darf(an(j), p[an(j)], q) }) {
                        best = Some((wert, k, w));
                    }
                    if best.as_ref().is_some_and(|b| b.0 < 1.0 + 1.0 && k > b.1 + 3) {
                        break;
                    }
                }
                if best.as_ref().is_some_and(|b| b.0 < 1.5) {
                    break 'r;
                }
            }
            if let Some((wert, k, w)) = best && wert < 3.0 {
                for j in 1..k {
                    p[an(j)] = w.an(w.lang * j as f32 / k as f32);
                }
            }
        }
    }
    // ---- then a few points for all: a wide bend finds its place in a few rounds
    if n > 9 {
        let mut wahl: Vec<usize> = Vec::new();
        for i in 0..n {
            if i == 0 || i + 1 == n || i - wahl[wahl.len() - 1] >= 3 && n - 1 - i >= 2 || fest[i] != fest[i - 1] && fest[i] || i + 1 < n && fest[i] && !fest[i + 1] {
                wahl.push(i);
            }
        }
        let von: Vec<P> = wahl.iter().map(|&i| p[i]).collect();
        let mut q = von.clone();
        ruecken(&mut q, &wahl.iter().map(|&i| fest[i]).collect::<Vec<_>>(), &wahl.iter().map(|&i| soll[i]).collect::<Vec<_>>(), enden, &|i, a, b| darf(wahl[i], a, b), 500);
        // (those between them on a curve through them, where any of them has moved)
        let m = q.len();
        let t = |i: usize| match (i, enden) {
            (0, [Some(d), _]) => d,
            (i, [_, Some(d)]) if i + 1 == m => d,
            _ => einheit(minus(q[(i + 1).min(m - 1)], q[i.saturating_sub(1)])),
        };
        for k in 1..m {
            let (a, b) = (wahl[k - 1], wahl[k]);
            if abstand2(q[k - 1], von[k - 1]) + abstand2(q[k], von[k]) < 0.01 {
                continue;
            }
            let (l, u, v) = (abstand(q[k - 1], q[k]), t(k - 1), t(k));
            for i in a + 1..b {
                let s = (i - a) as f32 / (b - a) as f32;
                let (s2, s3) = (s * s, s * s * s);
                let z = plus(plus(mal(q[k - 1], 2.0 * s3 - 3.0 * s2 + 1.0), mal(u, l * (s3 - 2.0 * s2 + s))), plus(mal(q[k], 3.0 * s2 - 2.0 * s3), mal(v, l * (s3 - s2))));
                if !fest[i] && darf(i, p[i], z) {
                    p[i] = z;
                }
            }
            for (i, z) in [(a, q[k - 1]), (b, q[k])] {
                if !fest[i] {
                    p[i] = z;
                }
            }
        }
    }
    ruecken(p, fest, soll, enden, darf, 1200);
}

/// the shortest way from a place in one direction to another in another (None: in any), nowhere bent more tightly than r: a bend, a straight, a bend
struct Weg {
    p: P,
    u: P,
    r: f32,
    /// how far round (left: > 0), how far straight on, how far round
    a: f32,
    s: f32,
    b: f32,
    lang: f32,
}

impl Weg {
    fn neu(p: P, u: P, q: P, v: Option<P>, r: f32) -> Option<Weg> {
        use crate::math::{atan2, sqrt};
        // (from one direction round to another, to this side)
        let um = |a: P, b: P, seite: f32| { let w = seite * atan2(kreuz(a, b), skalar(a, b)); if w < -0.02 { w + TAU } else { w.max(0.0) } };
        let mitte = |p: P, u: P, seite: f32| hin(p, innen(u), seite * r);
        let mut best: Option<Weg> = None;
        for s1 in [1.0f32, -1.0] {
            let m = mitte(p, u, s1);
            for s2 in [1.0f32, -1.0] {
                let (t, s, b) = if let Some(v) = v {
                    let d = minus(mitte(q, v, s2), m);
                    let l = laenge(d);
                    if s1 == s2 {
                        let t = if l < 1e-3 { u } else { mal(d, 1.0 / l) };
                        (t, l, um(t, v, s2))
                    } else {
                        if l < 2.0 * r {
                            continue;
                        }
                        let s = sqrt(l * l - 4.0 * r * r);
                        // (the straight crosses the line between the two middles)
                        let t = einheit(plus(mal(d, s), mal(innen(d), s1 * 2.0 * r)));
                        (t, s, um(t, v, s2))
                    }
                } else {
                    let d = minus(q, m);
                    let l = laenge(d);
                    if l < r || s2 < 0.0 {
                        continue;
                    }
                    let s = sqrt(l * l - r * r);
                    (einheit(plus(mal(d, s), mal(innen(d), s1 * r))), s, 0.0)
                };
                let a = um(u, t, s1);
                let w = Weg { p, u, r, a: a * s1, s, b: b * s2, lang: (a + b) * r + s };
                if best.as_ref().is_none_or(|x| w.lang < x.lang) {
                    best = Some(w);
                }
            }
        }
        best
    }

    fn an(&self, weit: f32) -> P {
        let bogen = |p: P, u: P, w: f32| -> (P, P) {
            let seite = if w < 0.0 { -1.0 } else { 1.0 };
            let m = hin(p, innen(u), seite * self.r);
            (plus(m, gedreht(minus(p, m), w)), gedreht(u, w))
        };
        let la = self.a.abs() * self.r;
        if weit <= la {
            return bogen(self.p, self.u, self.a * weit / la.max(1e-3)).0;
        }
        let (p, u) = bogen(self.p, self.u, self.a);
        if weit <= la + self.s {
            return hin(p, u, weit - la);
        }
        let q = hin(p, u, self.s);
        let lb = self.b.abs() * self.r;
        bogen(q, u, self.b * ((weit - la - self.s) / lb.max(1e-3)).min(1.0)).0
    }
}

fn ruecken(p: &mut [P], fest: &[bool], soll: &[f32], enden: [Option<P>; 2], darf: &dyn Fn(usize, P, P) -> bool, runden: usize) {
    let n = p.len();
    // (next to what has to be straight a point keeps to that line, those farther on make the bend)
    let mut nah = vec![1.0f32; n];
    for i in 0..n {
        if fest[i] && !(i == 0 && enden[0].is_none() || i + 1 == n && enden[1].is_none()) {
            for j in i.saturating_sub(4)..(i + 5).min(n) {
                nah[j] = nah[j].min(0.2 * i.abs_diff(j) as f32);
            }
        }
    }
    let mut ruhig = 0;
    for runde in 0..runden {
        let mut bewegt = 0.0f32;
        for j in 0..n {
            // (there and back in turn)
            let i = if runde % 2 == 0 { j } else { n - 1 - j };
            let vor = if i > 0 { p[i - 1] } else if let Some(d) = enden[0] { hin(p[0], d, -abstand(p[0], p[1])) } else { continue };
            let nach = if i + 1 < n { p[i + 1] } else if let Some(d) = enden[1] { hin(p[n - 1], d, abstand(p[n - 1], p[n - 2])) } else { continue };
            let (la, lb) = (abstand(vor, p[i]), abstand(p[i], nach));
            let t = la / (la + lb).max(0.01);
            let ab = minus(p[i], mi(vor, nach, t));
            let h = laenge(ab);
            let e = h - 0.5 * la * lb / soll[i];
            if e < 0.002 || h < 1e-4 {
                continue;
            }
            let d = mal(ab, 1.0 / h);
            let neben = 0.12 + 0.3 * (1.0 - nah[i]);
            let mut w = [if i > 0 && !fest[i - 1] { neben } else { 0.0 }, if fest[i] { 0.0 } else { nah[i] }, if i + 1 < n && !fest[i + 1] { neben } else { 0.0 }];
            for _ in 0..3 {
                let summe = w[1] + (1.0 - t) * (1.0 - t) * w[0] + t * t * w[2];
                if summe <= 0.0 {
                    break;
                }
                let k = 1.2 * e / summe;
                let z = [hin(vor, d, (1.0 - t) * k * w[0]), hin(p[i], d, -k * w[1]), hin(nach, d, t * k * w[2])];
                // (who may not go there leaves it to the others)
                let mut gut = true;
                for t in 0..3 {
                    if w[t] > 0.0 && !darf(i + t - 1, p[i + t - 1], z[t]) {
                        w[t] = 0.0;
                        gut = false;
                    }
                }
                if gut {
                    for t in 0..3 {
                        if w[t] > 0.0 {
                            bewegt = bewegt.max(abstand2(p[i + t - 1], z[t]));
                            p[i + t - 1] = z[t];
                        }
                    }
                    break;
                }
            }
        }
        // (evenly spaced again)
        for i in 1..n - 1 {
            if !fest[i] {
                let t = einheit(minus(p[i + 1], p[i - 1]));
                let s = skalar(minus(mi(p[i - 1], p[i + 1], 0.5), p[i]), t);
                let q = hin(p[i], t, 0.4 * s);
                if s.abs() > 0.05 && darf(i, p[i], q) {
                    p[i] = q;
                }
            }
        }
        ruhig = if bewegt < 1e-6 { ruhig + 1 } else { 0 };
        if ruhig > 2 {
            break;
        }
    }
}

/// how tightly a line bends at the most (the radius, m), begun and ended in these directions
pub fn engster(l: &[P], enden: [Option<P>; 2]) -> f32 {
    const D: f32 = 7.0;
    let mut p = l.to_vec();
    if let Some(d) = enden[0] {
        p.insert(0, hin(l[0], d, -D));
    }
    if let Some(d) = enden[1] {
        p.push(hin(l[l.len() - 1], d, D));
    }
    let ganz = bogenmass(&p);
    let mut r = f32::MAX;
    let mut s = D;
    while s < ganz - D {
        let (a, m, b) = (an_stelle(&p, s - D).0, an_stelle(&p, s).0, an_stelle(&p, s + D).0);
        let (d, e) = (minus(m, a), minus(b, m));
        r = r.min(0.5 * (laenge(d) + laenge(e)) / crate::math::atan2(kreuz(d, e), skalar(d, e)).abs().max(1e-4));
        s += 2.0;
    }
    r
}

/// does the chain bend there more tightly than `r` times what it should
fn zu_eng(v: &[Glied], enden: [Option<P>; 2], i: usize, r: f32) -> bool {
    let n = v.len();
    // (beyond an end where one comes in its line goes on that way)
    let a = if i > 0 { v[i - 1].p } else if let Some(d) = enden[0] { hin(v[0].p, d, -JE) } else { return false };
    let b = if i + 1 < n { v[i + 1].p } else if let Some(d) = enden[1] { hin(v[n - 1].p, d, -JE) } else { return false };
    let (d, e) = (minus(v[i].p, a), minus(b, v[i].p));
    let l = 0.5 * (laenge(d) + laenge(e));
    l > 0.2 && crate::math::atan2(kreuz(d, e), skalar(d, e)).abs() * v[i].soll * r > l
}

fn enge(v: &[Glied], enden: [Option<P>; 2], r: f32) -> usize {
    (0..v.len()).filter(|&i| zu_eng(v, enden, i, r)).count()
}

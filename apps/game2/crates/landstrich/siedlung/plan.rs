//! A town's main lines: its old centre by its kind, the roads that lead there, rings and quays, the railway, the large sites, its edge.

use super::boden::Boden;
use super::charakter::{am_wasser, huegel, waehle, Charakter};
use super::geo::*;
use super::gesicht::Umriss;
use super::linien::Netz;
use super::ordnen::Ordner;
use super::strassen::*;
use super::suche::Suche;
use super::Auftrag;
use crate::noise::{grad, smooth};
use crate::rng::Rng;
use crate::typen::*;
use alloc::vec;
use alloc::vec::Vec;

const TAU: f32 = core::f32::consts::TAU;

/// a face the plan has fixed
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marke {
    Markt, Wallgruen, Burg, Schloss, Schlossgarten, Dom, Kurpark, Werk, Zeche, Kaserne, Bahnhof, Bahnhofsplatz, Gleis, Wasser, Platz,
    /// a hill of spoil
    Halde,
}

pub struct Schiene {
    pub l: Vec<P>,
    /// to each side (inner: innen of its direction), at every point
    pub halb: [Vec<f32>; 2],
}

/// where trains stop: a place on the line, its direction, the side (+1: innen) the town lies on
#[derive(Clone, Copy, Debug)]
pub struct Halt {
    pub schiene: usize,
    pub s: f32,
    pub p: P,
    pub d: P,
    pub seite: f32,
    pub lang: f32,
    /// how broad the tracks lie on its far side; where the engine shed stands behind them (along the line)
    pub hinten: f32,
    pub schuppen: Option<f32>,
}

pub struct Plan<'a> {
    pub a: &'a Auftrag<'a>,
    pub b: &'a Boden<'a>,
    pub c: Charakter,
    pub rng: Rng,
    /// it is built up to about here
    pub r: f32,
    pub wege: Vec<(Vec<P>, u16)>,
    /// which of them lie exactly where they are (a site's front street)
    pub fest: Vec<usize>,
    pub suche: Suche,
    pub umriss: Vec<P>,
    /// (a garden city) its first avenue, how many it has, after which of them the country reaches in
    offen: Option<(P, usize, usize)>,
    /// the old centres' edges, and the outer edges of the green round them
    pub kerne: Vec<Vec<P>>,
    pub waelle: Vec<Vec<P>>,
    pub marken: Vec<(Vec<P>, Marke, P)>,
    pub schienen: Vec<Schiene>,
    pub halt: Option<Halt>,
    pub achse: P,
    /// how far from the shore its line runs
    pub ufer_ab: f32,
    pub ufer: Vec<Vec<P>>,
    /// the direction laid out streets keep to round the centre
    pub raster: Option<P>,
}

/// between which of n ways that leave the middle a place lies, the first of them along v
fn sektor(v: P, e: P, n: usize) -> usize {
    let w = crate::math::atan2(kreuz(v, e), skalar(v, e)) / TAU;
    crate::noise::floor_i(if w < 0.0 { w + 1.0 } else { w } * n as f32) as usize % n
}

/// a ring of points: closed again
pub fn zu(p: &[P]) -> Vec<P> {
    let mut v = p.to_vec();
    v.push(p[0]);
    v
}

/// what of a line lies where `gut` says so (every `je` m looked at)
pub fn teile_wo(l: &[P], je: f32, gut: &dyn Fn(P) -> bool) -> Vec<Vec<P>> {
    let mut out = Vec::new();
    let mut t: Vec<P> = Vec::new();
    let mut vor: Option<P> = None;
    let grenze = |a: P, b: P| {
        // (a is good, b is not: where it changes)
        let (mut a, mut b) = (a, b);
        for _ in 0..10 {
            let m = mi(a, b, 0.5);
            if gut(m) { a = m } else { b = m }
        }
        a
    };
    let mut alle = Vec::new();
    for w in l.windows(2) {
        let n = ((abstand(w[0], w[1]) / je) as usize).max(1);
        for i in 0..n {
            alle.push((mi(w[0], w[1], i as f32 / n as f32), i == 0));
        }
    }
    alle.push((l[l.len() - 1], true));
    for (p, echt) in alle {
        if gut(p) {
            if t.is_empty() && let Some(v) = vor {
                t.push(grenze(p, v));
            }
            if echt || t.is_empty() {
                t.push(p);
            }
        } else if !t.is_empty() {
            if let Some(v) = vor {
                t.push(grenze(v, p));
            }
            if t.len() > 1 {
                out.push(core::mem::take(&mut t));
            }
            t.clear();
        }
        vor = Some(p);
    }
    if t.len() > 1 {
        out.push(t);
    }
    out
}

impl<'a> Plan<'a> {
    pub fn neu(a: &'a Auftrag<'a>, b: &'a Boden<'a>, mut rng: Rng) -> Plan<'a> {
        let c = Charakter::neu(a, b, &mut rng);
        let r = 0.92 * a.radius / crate::orte::AUSLAUF;
        // ---- the direction: along its two main roads, else along the water, else any
        let mut achse = (f32::MAX, richtung(rng.range_f32(0.0, TAU)));
        for (i, e) in a.einfahrten.iter().enumerate() {
            for f in &a.einfahrten[..i] {
                let w = skalar(einheit(e.0), einheit(f.0)) + 0.35 * (e.1 as u8 + f.1 as u8) as f32;
                if w < achse.0 {
                    achse = (w, einheit(minus(e.0, f.0)));
                }
            }
        }
        if let Some((_, _, q)) = am_wasser(b, 500.0) && a.einfahrten.len() < 2 {
            achse.1 = innen(einheit(q));
        }
        let mut schienen = Vec::new();
        for g in a.bahn {
            for l in teile_wo(g, 20.0, &|p| laenge(p) < 0.985 * a.radius) {
                let l = gleichmaessig(&l, 18.0);
                if bogenmass(&l) > 120.0 {
                    let n = l.len();
                    schienen.push(Schiene { l, halb: [vec![7.5; n], vec![7.5; n]] });
                }
            }
        }
        let suche = Suche::neu(b, a.radius * 1.01, &schienen.iter().map(|s| s.l.clone()).collect::<Vec<_>>(), c.salz ^ 1, 0.9 * (1.0 - 0.6 * c.plan));
        // (a brook has its green strip close by, a river its quay)
        let breit = am_wasser(b, r).map_or(0.0, |w| w.1);
        let ufer_ab = if breit > 26.0 { if c.typ == Ortstyp::Hafenstadt { 31.0 } else { 18.0 } } else { (1.05 * b.je).max(11.0) };
        let mut p = Plan { a, b, c, rng, r, wege: Vec::new(), fest: Vec::new(), suche, umriss: Vec::new(), offen: None, kerne: Vec::new(), waelle: Vec::new(), marken: Vec::new(), schienen, halt: None, achse: achse.1, ufer_ab, ufer: Vec::new(), raster: None };
        p.ufer = p.ufer_linien();
        p
    }

    fn ufer_linien(&self) -> Vec<Vec<P>> {
        let mut out = Vec::new();
        for l in self.b.ufer(self.ufer_ab) {
            let ring = l.len() > 3 && abstand2(l[0], l[l.len() - 1]) < 0.01;
            if bogenmass(&l) < if ring { 160.0 } else { 90.0 } {
                continue;
            }
            let mut q = gleichmaessig(&l, 22.0);
            if ring {
                q.pop();
                glaetten(&mut q, 2, true);
                q = zu(&q);
            } else {
                glaetten(&mut q, 2, false);
            }
            // (smoothed so, it would cut across the end of a brook: there it goes round that; the grid is too coarse to tell where a narrow one begins)
            let nah = 0.7 * self.ufer_ab;
            let tief = |x: f32, z: f32| (self.a.wasser)(x, z);
            if gleichmaessig(&q, 5.0).iter().any(|p| tief(p.0, p.1) < nah) {
                // (from the line as it was: pushed out of the water, a smoothed one ends up on both sides of the brook, not round it)
                let mut fein = gleichmaessig(&l, 5.0);
                for _ in 0..5 {
                    for p in &mut fein {
                        let w = tief(p.0, p.1);
                        if w < nah {
                            let d = (tief(p.0 + 2.0, p.1) - tief(p.0 - 2.0, p.1), tief(p.0, p.1 + 2.0) - tief(p.0, p.1 - 2.0));
                            if laenge(d) > 0.4 {
                                *p = hin(*p, einheit(d), 0.4 * self.ufer_ab);
                            }
                        }
                    }
                    let e = fein.len() - 1;
                    if ring {
                        fein[e] = fein[0];
                    }
                    // (the points beside the one that went come after it)
                    glaetten(&mut fein, 1, false);
                    fein = gleichmaessig(&fein, 5.0);
                }
                q = fein;
            }
            let q = duenn(&q, 0.8);
            for t in teile_wo(&q, 15.0, &|p| laenge(p) < 0.985 * self.a.radius) {
                if bogenmass(&t) > 70.0 {
                    out.push(t);
                }
            }
        }
        out
    }

    /// the nearest dry level place, `ab` m from the shore
    pub fn landen(&self, p: P, ab: f32) -> P {
        if self.b.wasser(p) > ab && self.b.frei(p) {
            return p;
        }
        for i in 1..60 {
            for k in 0..16 {
                let q = hin(p, richtung(k as f32 * TAU / 16.0), 12.0 * i as f32);
                if self.b.wasser(q) > ab && self.b.frei(q) {
                    return q;
                }
            }
        }
        p
    }

    /// how far out a place lies (0 the middle .. 1 the edge): of a town of several centres the nearest one counts
    pub fn aussen(&self, p: P) -> f32 {
        let d = laenge(p) / self.r;
        match self.c.g.map(|g| g.umriss) {
            Some(Umriss::Doerfer) if self.c.typ != Ortstyp::Doppelstadt => self.kerne.iter().map(|k| abstand(schwerpunkt(k), p)).fold(f32::MAX, f32::min) / (0.42 * self.r),
            _ if self.c.typ == Ortstyp::Doppelstadt && self.kerne.len() > 1 => d.min(abstand(schwerpunkt(&self.kerne[1]), p) / self.r + 0.05),
            _ => d,
        }
    }

    fn in_marke(&self, p: P) -> bool {
        self.marken.iter().any(|m| drin(&m.0, p))
    }

    /// a way, without what lies inside a fixed site
    pub fn lege(&mut self, l: &[P], typ: u16) {
        // (over water it goes straight: it is a bridge there)
        let nass: Vec<bool> = l.iter().map(|p| self.b.wasser(*p) < 0.45 * self.ufer_ab).collect();
        let l: Vec<P> = l.iter().enumerate().filter(|(i, _)| *i == 0 || i + 1 == l.len() || !nass[*i]).map(|q| *q.1).collect();
        for t in teile_wo(&l, 6.0, &|p| !self.in_marke(p)) {
            if bogenmass(&t) > 6.0 {
                let t = duenn(&t, 0.4);
                self.suche.merken(&t);
                self.wege.push((t, typ));
            }
        }
    }

    /// a street that lies exactly there: along the edge of a site
    fn lege_fest(&mut self, l: &[P], typ: u16) {
        self.suche.merken(l);
        self.fest.push(self.wege.len());
        self.wege.push((l.to_vec(), typ));
    }

    pub fn marke(&mut self, p: Vec<P>, m: Marke, u: P, typ: u16) {
        let p = richtig(p);
        if typ < KEINE {
            self.suche.merken(&zu(&p));
        }
        self.wege.push((zu(&p), typ));
        self.marken.push((p, m, u));
    }

    /// the nearest place on a way that is there
    fn naechster(&self, p: P) -> Option<P> {
        let mut best = (f32::MAX, p);
        for (l, t) in &self.wege {
            if *t >= KEINE {
                continue;
            }
            for w in l.windows(2) {
                let (d, t) = lot(p, w[0], w[1]);
                if d < best.0 {
                    best = (d, mi(w[0], w[1], t));
                }
            }
        }
        (best.0 < f32::MAX).then_some(best.1)
    }

    /// a road from p to a place or to the nearest way as one would go to `mitte`
    pub fn strasse(&mut self, p: P, ziel: Option<P>, mitte: P, typ: u16, glatt: usize) -> bool {
        self.strasse_ueber(p, None, None, ziel, mitte, typ, glatt)
    }

    /// the same by way of a place between; `vor`: it begins that way (a road of the region goes on in it)
    #[allow(clippy::too_many_arguments)]
    fn strasse_ueber(&mut self, p: P, vor: Option<P>, ueber: Option<P>, ziel: Option<P>, mitte: P, typ: u16, glatt: usize) -> bool {
        let ab = vor.map(|d| hin(p, d, 45.0)).filter(|q| self.b.wasser(*q) > 4.0);
        let von = ab.unwrap_or(p);
        let mut w = match ueber {
            Some(m) => { let mut a = self.suche.weg(von, Some(m), mitte, 0.82); let b = self.suche.weg(m, ziel, mitte, 0.82); if a.is_empty() || b.is_empty() { return false; } a.pop(); a.extend(b); a }
            None => self.suche.weg(von, ziel, mitte, 0.82),
        };
        if ab.is_some() && !w.is_empty() {
            w.insert(0, p);
        }
        if w.len() < 2 {
            if ziel.is_none() && let Some(q) = self.naechster(p) && abstand(p, q) > 3.0 {
                self.lege(&[p, q], typ);
                return true;
            }
            return false;
        }
        // (the parts that run on another way are that way)
        let mut teile: Vec<Vec<P>> = Vec::new();
        let mut t = vec![w[0]];
        for q in &w[1..] {
            t.push(*q);
            if self.suche.liegt(*q) {
                if t.len() > 2 || (t.len() == 2 && !self.suche.liegt(t[0])) {
                    teile.push(core::mem::take(&mut t));
                }
                t = vec![*q];
            }
        }
        if t.len() > 1 {
            teile.push(t);
        }
        let mut etwas = false;
        for t in teile {
            if ziel.is_some() && bogenmass(&t) < 70.0 {
                continue;
            }
            let mut l = gleichmaessig(&t, 34.0);
            glaetten(&mut l, glatt, false);
            // (no old road is straight)
            let lang = bogenmass(&l);
            if lang > 160.0 {
                let w = (0.030 * lang).min(34.0) * (1.0 - 0.75 * self.c.plan);
                let (alt, salz) = (l.clone(), self.c.salz ^ 0x6C ^ self.wege.len() as u32);
                let n = l.len();
                for i in 1..n - 1 {
                    let d = innen(einheit(minus(alt[i + 1], alt[i - 1])));
                    let s = i as f32 / (n - 1) as f32;
                    let q = hin(alt[i], d, w * 1.6 * grad(s * lang / 330.0, 0.5, salz) * (4.0 * s * (1.0 - s)).min(1.0));
                    if self.b.wasser(q) > self.ufer_ab + 8.0 || self.b.wasser(alt[i]) < self.ufer_ab + 8.0 {
                        l[i] = q;
                    }
                }
            }
            for (e, nah) in [(0usize, 1usize), (l.len() - 1, l.len().saturating_sub(2))] {
                let frei = if e == 0 { l[0] == p && !self.suche.liegt(p) } else { ziel == Some(l[e]) };
                if !frei && let Some(q) = self.naechster(mi(l[e], l[nah], 0.4)) && abstand(q, l[e]) < 60.0 {
                    l[e] = q;
                }
            }
            if l.len() > 3 {
                let n = l.len();
                let (a, b) = (l[0], l[n - 1]);
                glaetten(&mut l, 1, false);
                (l[0], l[n - 1]) = (a, b);
            }
            self.lege(&l, typ);
            etwas = true;
        }
        etwas
    }

    /// a line that ends short of the water goes on to the way along the shore
    fn zum_ufer(&self, p: P) -> P {
        let mut p = p;
        for _ in 0..8 {
            let w = self.b.wasser(p) - self.ufer_ab;
            let d = 6.0;
            let g = (self.b.wasser((p.0 + d, p.1)) - self.b.wasser((p.0 - d, p.1)), self.b.wasser((p.0, p.1 + d)) - self.b.wasser((p.0, p.1 - d)));
            p = hin(p, einheit(g), -0.9 * w);
        }
        // (exactly on the line that is there)
        let mut best = (40.0f32 * 40.0, p);
        for w in self.ufer.iter().flat_map(|l| l.windows(2)) {
            let (d, t) = lot(p, w[0], w[1]);
            if d < best.0 {
                best = (d, mi(w[0], w[1], t));
            }
        }
        best.1
    }

    /// a closed line round m: `form(angle)` its distance; where the water is it is open and ends on the shore's line
    fn ring(&self, m: P, weit: &dyn Fn(f32) -> f32, n: usize, glatt: usize) -> (Vec<P>, Vec<Vec<P>>) {
        let mut p: Vec<P> = Vec::new();
        for i in 0..n {
            let w = i as f32 * TAU / n as f32;
            let d = richtung(w);
            let bis = weit(w);
            let mut s = 20.0;
            while s < bis && self.b.wasser(hin(m, d, s)) > self.ufer_ab + 2.0 {
                s += 6.0;
            }
            p.push(hin(m, d, s.min(bis)));
        }
        glaetten(&mut p, glatt, true);
        let trocken = |q: P| self.b.wasser(q) > self.ufer_ab + 24.0;
        // (begin where it is wet, so that no piece is cut in two)
        let ab = p.iter().position(|q| !trocken(*q));
        let mut l = p.clone();
        if let Some(ab) = ab {
            l.rotate_left(ab);
        }
        let l = zu(&l);
        let teile = if ab.is_none() {
            vec![l]
        } else {
            let mut v = teile_wo(&l, 8.0, &trocken);
            v.retain(|t| bogenmass(t) > 60.0);
            for t in &mut v {
                let (a, e) = (self.zum_ufer(t[0]), self.zum_ufer(t[t.len() - 1]));
                t.insert(0, a);
                t.push(e);
            }
            v
        };
        (richtig(p), teile)
    }

    /// an old centre round m with its wall or the green in its place
    fn kern(&mut self, m: P, rk: f32, streckung: f32, gruen: f32, mauer: bool) {
        let salz = self.c.salz ^ 0x71 ^ (self.kerne.len() as u32) << 4;
        let u = self.achse;
        // (a small town's is seldom round: longer along its road, one side flat, one drawn out to a gate)
        let klein = !self.c.gross;
        let form = |w: f32| {
            let d = richtung(w);
            let (a, b) = (skalar(d, u) / streckung, kreuz(d, u) * streckung);
            let beule = if klein { 0.30 * grad(0.9 * d.0 + 3.0, 0.9 * d.1 + 7.0, salz) + 0.14 * grad(2.1 * d.0 + 9.0, 2.1 * d.1 + 1.0, salz ^ 2) } else { 0.17 * grad(1.3 * d.0 + 3.0, 1.3 * d.1 + 7.0, salz) };
            rk / laenge((a, b)) * (1.0 + beule)
        };
        let (innen_p, teile) = self.ring(m, &form, 40, 2);
        for t in teile {
            let l = duenn(&t, 0.8);
            if mauer {
                self.wege.push((l, MAUER));
            } else {
                self.lege(&l, if self.c.gross { GRUENDER } else { GASSE });
            }
        }
        if gruen > 0.0 {
            let (aussen_p, teile) = self.ring(m, &|w| form(w) + gruen, 44, 3);
            for t in teile {
                self.lege(&duenn(&t, 0.8), if self.c.gross { RING } else { ALLEE });
            }
            self.waelle.push(aussen_p);
        }
        self.kerne.push(innen_p);
    }

    /// a market square of some form, its long side along u
    fn markt(&mut self, m: P, u: P, lang: f32, breit: f32, form: u8) -> P {
        let v = innen(u);
        let r = &mut self.rng;
        let mut p = match form {
            // a triangle where roads met
            1 => { let b = (0.62 * breit).max(0.50 * lang); vec![hin(m, u, -0.52 * lang), hin(hin(m, u, 0.43 * lang), v, -b), hin(hin(m, u, 0.40 * lang), v, b)] }
            // a street that widens
            2 => { let b = 0.5 * breit; vec![hin(hin(m, u, -0.5 * lang), v, -0.55 * b), hin(hin(m, u, -0.1 * lang), v, -b), hin(hin(m, u, 0.5 * lang), v, -0.62 * b), hin(hin(m, u, 0.5 * lang), v, 0.62 * b), hin(hin(m, u, 0.08 * lang), v, b), hin(hin(m, u, -0.5 * lang), v, 0.55 * b)] }
            // round
            3 => (0..12).map(|i| hin(m, gedreht(u, i as f32 * TAU / 12.0), 0.5 * lang)).collect(),
            // askew
            4 => { let mut q = eckig(m, u, lang, breit).to_vec(); for e in &mut q { *e = (e.0 + r.range_f32(-0.13, 0.13) * lang, e.1 + r.range_f32(-0.13, 0.13) * lang); } q }
            _ => eckig(m, u, lang, breit).to_vec(),
        };
        if form != 0 && form != 3 {
            for e in &mut p {
                *e = (e.0 + r.range_f32(-0.03, 0.03) * lang, e.1 + r.range_f32(-0.03, 0.03) * lang);
            }
        }
        // (the railway was there first: no square lies on its tracks, it moves aside)
        for s in &self.schienen {
            let c = schwerpunkt(&p);
            let (weit, wo) = an_linie(&s.l, c);
            if weit > 0.8 * lang + 20.0 {
                continue;
            }
            let (q, d) = an_stelle(&s.l, wo);
            let n = if skalar(innen(d), minus(c, q)) < 0.0 { mal(innen(d), -1.0) } else { innen(d) };
            let fehlt = p.iter().map(|e| super::bahnstreifen::HALB + 9.0 - skalar(minus(*e, q), n)).fold(0.0f32, f32::max);
            for e in &mut p {
                *e = hin(*e, n, fehlt.min(80.0));
            }
        }
        let s = schwerpunkt(&p);
        self.marke(p, Marke::Markt, u, MARKT);
        s
    }

    /// a place for a large site: a box `lang` x `breit` (its front the long side), level, dry, crossing nothing.  `wert(middle, front's outward)`: the more the better
    pub fn standort(&mut self, lang: f32, breit: f32, von: f32, bis: f32, versuche: usize, eben: f32, wert: &dyn Fn(P, P) -> f32) -> Option<(P, P)> {
        let mut best = (f32::MIN, None);
        for versuch in 0..versuche {
            let d = richtung(self.rng.range_f32(0.0, TAU));
            let mut m = mal(d, self.r * self.rng.range_f32(von, bis));
            // (every other try beside the railway)
            if versuch % 2 == 1 && !self.schienen.is_empty() {
                let i = (self.rng.next_u64() >> 12) as usize % self.schienen.len();
                let s = self.rng.next_f32() * bogenmass(&self.schienen[i].l);
                let (p, r) = an_stelle(&self.schienen[i].l, s);
                let quer = if self.rng.chance(0.7) { 0.5 * breit } else { 0.5 * lang } + self.rng.range_f32(14.0, 60.0);
                m = hin(p, innen(r), if self.rng.chance(0.5) { quer } else { -quer });
                if !(von * self.r..bis * self.r).contains(&laenge(m)) {
                    continue;
                }
            }
            // (square to the road, the track or the way to the middle)
            let mut u = innen(mal(einheit(m), -1.0));
            let mut nah = f32::MAX;
            for l in self.wege.iter().filter(|w| w.1 < KEINE).map(|w| &w.0).chain(self.schienen.iter().map(|s| &s.l)) {
                for w in l.windows(2) {
                    let q = lot(m, w[0], w[1]).0;
                    if q < nah {
                        nah = q;
                        u = einheit(minus(w[1], w[0]));
                    }
                }
            }
            for k in 0..4 {
                let u = match k { 0 => u, 1 => innen(u), 2 => mal(u, -1.0), _ => aussen(u) };
                let w0 = wert(m, aussen(u));
                if w0 <= best.0 {
                    continue;
                }
                let e = eckig(m, u, lang, breit);
                if e.iter().any(|q| laenge(*q) > 0.97 * self.r) {
                    continue;
                }
                let (mut lo, mut hi, mut gut) = (f32::MAX, f32::MIN, true);
                for i in 0..=6 {
                    for j in 0..=4 {
                        let q = mi(mi(e[0], e[1], i as f32 / 6.0), mi(e[3], e[2], i as f32 / 6.0), j as f32 / 4.0);
                        let h = self.b.hoehe(q);
                        (lo, hi) = (lo.min(h), hi.max(h));
                        gut &= self.b.frei(q) && self.b.wasser(q) > self.ufer_ab + 6.0;
                    }
                }
                if !gut || hi - lo > eben {
                    continue;
                }
                let w = w0 - 0.6 * (hi - lo) / eben;
                if w <= best.0 {
                    continue;
                }
                // (a large site looked at closely: no river slips through between two places)
                let (nx, ny) = ((lang / 16.0) as i32 + 1, (breit / 16.0) as i32 + 1);
                let nass = (0..=nx).any(|i| (0..=ny).any(|j| self.b.wasser(mi(mi(e[0], e[1], i as f32 / nx as f32), mi(e[3], e[2], i as f32 / nx as f32), j as f32 / ny as f32)) < self.ufer_ab + 4.0));
                if nass {
                    continue;
                }
                let gross = eckig(m, u, lang + 26.0, breit + 26.0);
                let kreuzt = |l: &[P]| l.windows(2).any(|s| kiste_stueck(m, u, 0.5 * lang + 12.0, 0.5 * breit + 12.0, s[0], s[1]) <= 0.0);
                if self.wege.iter().any(|w| kreuzt(&w.0)) || self.schienen.iter().any(|s| s.l.windows(2).enumerate().any(|(i, w)| kiste_stueck(m, u, 0.5 * lang, 0.5 * breit, w[0], w[1]) < 4.0 + s.halb[usize::from(kreuz(minus(w[1], w[0]), minus(m, w[0])) < 0.0)][i])) || self.kerne.iter().chain(&self.waelle).any(|k| drin(k, m) || gross.iter().any(|q| drin(k, *q))) || gross.iter().any(|q| self.in_marke(*q)) {
                    continue;
                }
                best = (w, Some((m, u)));
            }
        }
        best.1
    }

    /// a site laid out: its front a street of its own, tied to the others; `u` along the front (outwards: aussen(u))
    pub fn anlegen(&mut self, m: P, u: P, lang: f32, breit: f32, marke: Marke, typ: u16) {
        let e = eckig(m, u, lang, breit);
        self.suche.sperren(&eckig(m, u, lang + 20.0, breit + 10.0), 400.0);
        self.marken.push((e.to_vec(), marke, u));
        self.wege.push((vec![e[1], e[2], e[3], e[0]], GRENZE));
        // (e0 - e1 is its front)
        let (a, b) = (hin(e[0], u, -9.0), hin(e[1], u, 9.0));
        let l = [a, e[0], mi(e[0], e[1], 0.5), e[1], b];
        let zuerst = if laenge(a) < laenge(b) { a } else { b };
        let dann = if zuerst == a { b } else { a };
        // (first the ways to it: its own street must not count as one)
        let ok = self.strasse(zuerst, None, (0.0, 0.0), typ, 3);
        if !ok || self.rng.chance(0.6) {
            self.strasse(dann, None, (0.0, 0.0), typ, 3);
        }
        self.lege_fest(&l, typ);
    }

    // ---- the railway

    fn bahnhof(&mut self) {
        let mut best = (f32::MAX, None);
        for (i, s) in self.schienen.iter().enumerate() {
            let l = bogenmass(&s.l);
            let mut t = 130.0;
            while t < l - 130.0 {
                let (p, d) = an_stelle(&s.l, t);
                let (a, b) = (an_stelle(&s.l, t - 110.0).1, an_stelle(&s.l, t + 110.0).1);
                let gerade = skalar(a, b);
                let nach = mal(einheit(p), -1.0);
                let platz = (0..5).filter(|k| { let q = hin(hin(p, nach, 45.0), d, 40.0 * (*k as f32 - 2.0)); self.b.frei(q) && self.b.wasser(q) > 20.0 && !self.in_marke(q) && !self.waelle.iter().chain(&self.kerne).any(|w| drin(w, q)) }).count();
                let w = laenge(p) + 2600.0 * (1.0 - gerade) + 400.0 * (5 - platz) as f32;
                if w < best.0 && platz >= 3 {
                    best = (w, Some((i, t, p, d)));
                }
                t += 20.0;
            }
        }
        let Some((i, s, p, d)) = best.1 else { return };
        let seite = if skalar(innen(d), p) > 0.0 { -1.0 } else { 1.0 };
        let gross = self.c.gross;
        let hof = self.c.typ == Ortstyp::Eisenbahnstadt;
        let lang = if gross { self.rng.range_f32(170.0, 250.0) } else { self.rng.range_f32(90.0, 140.0) };
        // ---- the tracks' ground: wider at the station, widest at the yard
        let (b_stadt, b_hinten) = (if gross { 21.0 } else { 12.5 }, if hof { if gross { 95.0 } else { 62.0 } } else if gross { 44.0 } else { 24.0 });
        let weit = if hof { 1.6 } else { 1.0 };
        let ganz = bogenmass(&self.schienen[i].l);
        // (room for the engine shed's fan)
        let schuppen = (hof || (gross && self.c.werke > 0.5)).then(|| if s > 0.5 * ganz { s - 0.9 * lang - 60.0 } else { s + 0.9 * lang + 60.0 }).filter(|x| {
            let (p, d) = an_stelle(&self.schienen[i].l, *x);
            let m = hin(p, innen(d), -(b_hinten + 40.0) * seite);
            *x > 90.0 && *x < ganz - 90.0 && self.b.anteil(&eckig(m, d, 120.0, 80.0), 12.0) > 0.95 && laenge(m) < 0.93 * self.r
        });
        let sch = &mut self.schienen[i];
        let mut ab = 0.0;
        for k in 0..sch.l.len() {
            if k > 0 {
                ab += abstand(sch.l[k - 1], sch.l[k]);
            }
            let t = (ab - s).abs();
            let nah = 1.0 - smooth(0.5 * lang + 20.0, 0.5 * lang + 190.0, t);
            let hinten = 1.0 - smooth(weit * (0.6 * lang + 60.0), weit * (0.6 * lang + 260.0), t);
            let mut h = 7.5 + (b_hinten - 7.5) * hinten;
            if let Some(x) = schuppen {
                h = h.max((b_hinten + 72.0) * (1.0 - smooth(58.0, 92.0, (ab - x).abs())));
            }
            let vorn = 7.5 + (b_stadt - 7.5) * nah;
            (sch.halb[0][k], sch.halb[1][k]) = if seite > 0.0 { (vorn, h) } else { (h, vorn) };
        }
        self.halt = Some(Halt { schiene: i, s, p, d, seite, lang, hinten: b_hinten, schuppen });
        self.suche.streifen(&self.schienen[i].l, [&self.schienen[i].halb[0], &self.schienen[i].halb[1]]);
        // ---- the house and the square before it
        let n = mal(innen(d), seite);
        let tief = if gross { 34.0 } else { 24.0 };
        let vorn = b_stadt + 1.0;
        let u = if seite > 0.0 { mal(d, -1.0) } else { d };
        // (u: along the house's front so that aussen(u) looks to the town)
        let mh = hin(p, n, vorn + 0.5 * tief);
        self.marken.push((richtig(eckig(mh, u, lang, tief).to_vec()), Marke::Bahnhof, u));
        self.wege.push((zu(&eckig(mh, u, lang, tief)), GRENZE));
        let (pl, pb) = (if gross { 95.0 } else { 54.0 }, if gross { 58.0 } else { 34.0 });
        let mp = hin(p, n, vorn + tief + 0.5 * pb);
        self.marke(eckig(mp, u, pl, pb).to_vec(), Marke::Bahnhofsplatz, u, MARKT);
        // (its street runs along the tracks on both sides)
        let e = hin(p, n, vorn + tief);
        for s in [1.0, -1.0] {
            self.lege_fest(&[hin(e, d, s * 0.5 * pl), hin(e, d, s * (0.5 * lang + 16.0))], if gross { GRUENDER } else { WOHN });
        }
    }

    // ---- the kinds of towns

    pub fn anlage(&mut self) {
        use Ortstyp::*;
        let (gross, rk, u) = (self.c.gross, self.c.kern, self.achse);
        let g = if gross { 1.45 } else { 1.0 };
        let mitte = { let p = (self.rng.range_f32(-0.12, 0.12) * rk, self.rng.range_f32(-0.12, 0.12) * rk); self.landen(p, self.ufer_ab + 45.0) };
        let wall = if gross { self.rng.range_f32(46.0, 74.0) } else { self.rng.range_f32(28.0, 46.0) };
        let schief = |r: &mut Rng, u: P, w: f32| gedreht(u, r.range_f32(-w, w));
        for h in self.a.halden {
            // (its foot lies in a belt of trees: no house stands right below it)
            let p = richtig(h.ring(26.0, 24));
            self.suche.sperren(&gleich_einruecken(&p, -14.0).unwrap_or(p.clone()), 500.0);
            self.wege.push((zu(&p), GRENZE));
            self.marken.push((p, Marke::Halde, h.u));
        }
        let markt;
        match self.c.typ {
            Marktstrasse => {
                let lang = self.rng.range_f32(200.0, 330.0).min(1.7 * rk) * g;
                let breit = self.rng.range_f32(24.0, 36.0);
                let v = schief(&mut self.rng, u, 0.12);
                markt = self.markt(mitte, v, lang, breit, 2);
                let mauer = self.rng.chance(0.4);
                self.kern(markt, rk, if gross { 1.42 } else { 1.75 }, 0.0, mauer);
            }
            Planstadt => {
                // (a round one is a rarity: the second of its kind in a land never is)
                let form = self.rng.chance(0.4) && self.a.nte == 0 && self.c.salz % 3 == 0;
                let v = schief(&mut self.rng, u, 0.1);
                self.raster = Some(v);
                let l = self.rng.range_f32(70.0, 130.0) * if form { 1.0 } else { g };
                let br = l * self.rng_zw(0.7, 1.0);
                markt = self.markt(mitte, v, l, br, 0);
                // (round the grid a ring: a circle or a square with cut corners)
                let r2 = rk;
                let eck = move |w: f32| { let d = gedreht(richtung(w), 0.0); let (a, b) = (skalar(d, v).abs(), kreuz(d, v).abs()); if form { r2 * 1.05 } else { (r2 / a.max(b)).min(1.28 * r2) } };
                let (i, teile) = self.ring(markt, &eck, 48, if form { 1 } else { 0 });
                for t in teile {
                    self.lege(&duenn(&t, 0.8), if gross { RING } else { ALLEE });
                }
                self.kerne.push(i);
                self.kreuz(markt, v, &[0.0, 0.25, 0.5, 0.75], 0.62 * self.r, HAUPT);
            }
            Residenz => {
                if let Some(m) = self.residenz(mitte) {
                    markt = m;
                } else {
                    markt = self.markt(mitte, u, 80.0 * g, 52.0 * g, 0);
                    self.kern(markt, rk, 1.1, wall, false);
                }
            }
            Festungsstadt => {
                let v = schief(&mut self.rng, u, 0.2);
                self.raster = Some(v);
                markt = self.markt(mitte, v, 82.0 * g, 82.0 * g, 0);
                self.festung(markt, v, rk);
            }
            Doppelstadt => {
                let form = if self.rng_ja(0.5) { 1 } else { 4 };
                // (this one on the bank too, not a mile from it)
                let m = match am_wasser(self.b, 700.0) { Some((ab, _, q)) => self.landen(hin((0.0, 0.0), einheit(q), (ab - self.ufer_ab - 0.8 * rk).max(-0.3 * rk)), self.ufer_ab + 45.0), None => mitte };
                markt = self.markt(m, u, 78.0 * g, 48.0 * g, form);
                self.kern(markt, rk, if gross { 1.05 } else { 1.18 }, 0.0, false);
                if let Some((_, breit, q)) = am_wasser(self.b, 700.0) && breit > 8.0 {
                    // (the other town: as far behind the water as this one)
                    let nach = einheit(minus(q, markt));
                    let m2 = self.landen(hin(q, nach, self.ufer_ab + 0.7 * rk), self.ufer_ab + 40.0);
                    if abstand(m2, markt) > 0.8 * rk {
                        let v = innen(nach);
                        let m2 = self.markt(m2, v, 62.0 * g, 38.0 * g, 4);
                        self.kern(m2, 0.82 * rk, 1.05, 0.0, false);
                        let ab = self.platzecke(m2, markt);
                        self.strasse(ab, None, markt, HAUPT, 1);
                    }
                }
            }
            Burgstadt | Bergstadt => {
                let (h, hoch) = huegel(self.b, 1.9 * rk);
                let f = if self.c.typ == Bergstadt { 2 } else { 1 };
                let mut burg = None;
                if hoch > 8.0 && laenge(h) > 0.45 * rk {
                    let rb = self.rng.range_f32(48.0, 78.0) * if gross { 1.25 } else { 1.0 };
                    let salz = self.c.salz ^ 0x33;
                    let p: Vec<P> = (0..18).map(|i| { let d = richtung(i as f32 * TAU / 18.0); hin(h, d, rb * (1.0 + 0.28 * grad(1.5 * d.0 + 1.0, 1.5 * d.1 + 5.0, salz))) }).collect();
                    let nach = einheit(minus(mitte, h));
                    self.marken.push((richtig(p.clone()), Marke::Burg, aussen(nach)));
                    self.wege.push((zu(&p), GRENZE));
                    self.suche.sperren(&p, 20.0);
                    burg = Some(hin(h, nach, rand_abstand(&p, h)));
                }
                let m = if laenge(h) > 0.45 * rk && abstand(mitte, h) < 0.9 * rk { self.landen(hin(mitte, einheit(minus(mitte, h)), 0.35 * rk), self.ufer_ab + 40.0) } else { mitte };
                let burg_tor = burg.and_then(|_| self.marken.last().map(|k| { let t = einheit(minus(m, h)); hin(h, t, strahl(&k.0, h, t, 400.0) + 1.0) }));
                let q = self.b.gefaelle(m);
                let v = if laenge(q) > 0.02 { innen(einheit(q)) } else { u };
                markt = self.markt(m, v, 74.0 * g, 40.0 * g, f);
                let mauer = self.rng_ja(0.45);
                self.kern(markt, 0.9 * rk, 1.2, 0.0, mauer);
                if let Some(t) = burg_tor {
                    self.strasse(t, None, markt, GASSE, 2);
                }
            }
            Bischofsstadt => {
                markt = self.markt(mitte, u, 84.0 * g, 50.0 * g, 4);
                let dir = innen(u);
                let s = if self.b.wasser(hin(markt, dir, 130.0)) > self.b.wasser(hin(markt, dir, -130.0)) { 1.0 } else { -1.0 };
                let (l, br) = (150.0 * if gross { 1.15 } else { 0.8 }, 112.0 * if gross { 1.15 } else { 0.8 });
                let m = hin(markt, dir, s * (25.0 * g + 34.0 + 0.5 * br));
                let ost = einheit((1.0, self.rng.range_f32(-0.35, 0.35)));
                let mut p = eckig(m, ost, l, br).to_vec();
                for e in &mut p {
                    *e = (e.0 + self.rng.range_f32(-9.0, 9.0), e.1 + self.rng.range_f32(-9.0, 9.0));
                }
                if self.b.anteil(&p, 14.0) > 0.95 {
                    self.marke(p, Marke::Dom, ost, MARKT);
                }
                let mauer = self.rng_ja(0.5);
                self.kern(markt, rk, if gross { 1.05 } else { 1.22 }, if gross { wall } else { 0.0 }, mauer);
            }
            Kurort => {
                markt = self.markt(mitte, u, 62.0, 36.0, 4);
                self.kern(markt, 0.8 * rk, 1.1, 0.0, false);
                // the park: beside the old village, by the water if there is any
                let nach = am_wasser(self.b, 500.0).map_or(innen(u), |w| einheit(w.2));
                let (l, br) = (self.rng.range_f32(240.0, 340.0), self.rng.range_f32(130.0, 190.0));
                for s in [1.0f32, -1.0, 0.7, -0.7] {
                    let d = gedreht(nach, if s.abs() < 1.0 { 1.57 * s } else { 0.0 });
                    let m = hin(markt, d, s.signum() * (0.95 * rk + 0.5 * br));
                    let salz = self.c.salz ^ 0x44;
                    let v = innen(d);
                    let p: Vec<P> = (0..14).map(|i| { let w = i as f32 * TAU / 14.0; let q = richtung(w); let k = 1.0 + 0.16 * grad(1.4 * q.0, 1.4 * q.1, salz); hin(hin(m, v, 0.5 * l * k * q.0), innen(v), 0.5 * br * k * q.1) }).collect();
                    if self.b.anteil(&p, 16.0) > 0.9 && !p.iter().any(|q| self.in_marke(*q) || self.kerne.iter().any(|k| drin(k, *q))) {
                        self.marke(p, Marke::Kurpark, v, VILLA);
                        break;
                    }
                }
            }
            Wiederaufbau => {
                let v = schief(&mut self.rng, u, 0.15);
                self.raster = Some(v);
                markt = self.markt(mitte, v, 125.0 * g, 76.0 * g, 0);
                self.kreuz(markt, v, &[0.0, 0.25, 0.5, 0.75], 0.55 * self.r, ALLEE);
                // (what stood before lies beside it, as far as it still stands)
                let (i, teile) = self.ring(markt, &|w| rk * (1.0 + 0.1 * grad(richtung(w).0, richtung(w).1, 9)), 36, 2);
                for t in teile {
                    self.lege(&duenn(&t, 0.8), RING);
                }
                self.kerne.push(i);
            }
            Werkstadt => {
                let v = schief(&mut self.rng, u, 0.15);
                self.raster = Some(v);
                markt = self.markt(mitte, v, 96.0 * g, 60.0 * g, 0);
                let arm = if self.rng_ja(0.5) { 0.25 } else { 0.75 };
                self.kreuz(markt, v, &[0.0, 0.5, arm], 0.5 * self.r, ALLEE);
                let (i, _) = self.ring(markt, &|_| rk, 24, 1);
                self.kerne.push(i);
            }
            Hafenstadt => {
                // (the market behind the quay)
                let m = match am_wasser(self.b, 700.0) { Some((ab, _, q)) => self.landen(hin((0.0, 0.0), einheit(q), (ab - self.ufer_ab - 95.0).max(0.0)), self.ufer_ab + 42.0), None => mitte };
                let v = am_wasser(self.b, 700.0).map_or(u, |w| innen(einheit(w.2)));
                markt = self.markt(m, v, 88.0 * g, 48.0 * g, 0);
                self.kern(markt, rk, 1.3, 0.0, false);
            }
            // ---- a grid of avenues every few blocks; what stood there before it lies in the middle, as crooked as it was
            Blockstadt => {
                let v = schief(&mut self.rng, u, 0.6);
                self.raster = Some(v);
                markt = self.markt(mitte, v, 104.0, 66.0, 4);
                self.kern(markt, rk, 1.15, 0.0, false);
                let (l, k) = (4.0 * 133.0, 3.0 * 133.0);
                for (d, je) in [(v, k), (innen(v), l)] {
                    let q = innen(d);
                    let n = (0.8 * self.r / je) as i32;
                    for i in -n..=n {
                        let o = hin(markt, q, (i as f32 + if d == v { 0.0 } else { 0.5 }) * je);
                        let halb = crate::math::sqrt((0.66 * self.r * self.r - (i as f32 * je) * (i as f32 * je)).max(0.0)).min(0.80 * self.r);
                        if halb < 300.0 {
                            continue;
                        }
                        let ganz: Vec<P> = (0..=(halb / 20.0) as i32 * 2).map(|j| hin(o, d, j as f32 * 20.0 - halb)).collect();
                        let kern = self.kerne.clone();
                        for t in teile_wo(&ganz, 10.0, &|p| self.b.frei(p) && self.b.wasser(p) > self.ufer_ab && !kern.iter().any(|k| drin(k, p)) && !self.schienen.iter().any(|s| an_linie(&s.l, p).0 < 30.0)) {
                            if bogenmass(&t) > 260.0 {
                                self.lege(&t, if i == 0 { RING } else { ALLEE });
                            }
                        }
                    }
                }
            }
            // ---- a ring of six lanes round the offices, four great roads out of it
            Metropole => {
                let v = schief(&mut self.rng, u, 0.4);
                self.raster = Some(v);
                markt = self.markt(mitte, v, 118.0, 74.0, 0);
                self.kreuz(markt, v, &[0.0, 0.25, 0.5, 0.75], 0.62 * self.r, MAGISTRALE);
                let salz = self.c.salz ^ 0x3D;
                let (i, teile) = self.ring(markt, &|w| { let d = gedreht(richtung(w), 0.0); let (a, b) = (skalar(d, v).abs(), kreuz(d, v).abs()); (rk / a.max(b)).min(1.24 * rk) * (1.0 + 0.06 * grad(d.0 + 4.0, d.1, salz)) }, 48, 1);
                for t in teile {
                    self.lege(&duenn(&t, 0.8), RING);
                }
                self.kerne.push(i);
            }
            // ---- circles round a green, avenues between them
            Gartenstadt => {
                markt = self.markt(mitte, u, 128.0, 128.0, 3);
                let v = schief(&mut self.rng, u, 0.5);
                let n = 5 + (self.rng.next_u64() >> 40) as usize % 2;
                let arme: Vec<f32> = (0..n).map(|i| i as f32 / n as f32).collect();
                self.kreuz(markt, v, &arme, 0.84 * self.r, ALLEE);
                // (never all round: the country reaches in between two avenues, the outer streets are arcs, each a little out of true)
                let weg = (self.rng.next_u64() >> 40) as usize % n;
                let salz = self.c.salz ^ 0x6A;
                for (k, q) in [0.31f32, 0.50, 0.69].into_iter().enumerate() {
                    let (_, teile) = self.ring(markt, &|w| { let d = richtung(w); q * self.r * (1.0 + 0.16 * grad(1.1 * d.0 + 2.0, 1.1 * d.1 + 5.0, salz)) }, 40, 1);
                    for t in teile {
                        // (from which avenue on, how many of the fields between them it leaves open)
                        let offen = if k == 0 { 0 } else { k };
                        let gut = |p: P| {
                            let s = sektor(v, minus(p, markt), n);
                            (0..offen).all(|i| s != (weg + i) % n)
                        };
                        for t in teile_wo(&t, 6.0, &gut) {
                            if bogenmass(&t) > 60.0 {
                                self.lege(&duenn(&t, 0.8), if k == 1 { ALLEE } else { WOHN });
                            }
                        }
                    }
                }
                self.offen = Some((v, n, weg));
            }
            // ---- villages round about, each about its own green; the largest has become the middle
            Doerferstadt => {
                markt = self.markt(mitte, u, 70.0 * g, 42.0 * g, 4);
                self.kern(markt, rk, 1.2, 0.0, false);
                let zahl = if gross { 6 + (self.rng.next_u64() >> 40) as usize % 3 } else { 3 };
                self.doerfer(markt, zahl, rk);
            }
            _ => {
                // walled towns, market towns, small centres
                let form = waehle(&mut self.rng, &[(0u8, 1.0), (1, 0.8), (4, 1.3), (2, 0.35)]);
                let (l, br) = if form == 2 { (170.0, 28.0) } else { (self.rng.range_f32(62.0, 104.0), self.rng.range_f32(38.0, 62.0)) };
                let v = schief(&mut self.rng, u, 0.3);
                markt = self.markt(mitte, v, l * g, br * if form == 2 { 1.0 } else { g }, form);
                let alt = self.c.typ == Mauerstadt;
                // (a wall that stands, or in a city the green that has taken its place)
                let w = if alt && gross { wall } else { 0.0 };
                let mauer = alt && (!gross || self.rng_ja(0.35));
                let k = if gross { self.rng_zw(1.0, 1.25) } else { self.rng_zw(1.14, 1.48) };
                self.kern(markt, rk, k, w, mauer);
            }
        }
        // (a city has swallowed villages: a crooked square, a few lanes, a church in the middle of its suburbs)
        if gross && self.raster.is_none() && !matches!(self.c.typ, Doerferstadt | Doppelstadt) {
            let zahl = 2 + (self.rng.next_u64() >> 40) as usize % 3;
            self.doerfer(markt, zahl, 0.3 * rk);
        }
        self.c.achse = self.raster.unwrap_or(self.achse);
        self.bahnhof();
        self.einfahrten(markt);
        self.hauptgassen(markt);
        self.grosse(markt);
        self.netz_ergaenzen(markt);
        self.rand();
    }

    /// the corner of the square at m that looks to `ziel`: a road begins there, not a few steps beside it
    fn platzecke(&self, m: P, ziel: P) -> P {
        self.marken.iter().rev().find(|k| k.1 == Marke::Markt && drin(&k.0, m)).and_then(|k| k.0.iter().copied().min_by(|a, b| abstand2(*a, ziel).total_cmp(&abstand2(*b, ziel)))).unwrap_or(m)
    }

    /// villages round about, each with a square and lanes of its own, tied to the middle
    fn doerfer(&mut self, markt: P, zahl: usize, rk: f32) {
        let w0 = self.rng.range_f32(0.0, TAU);
        let mut da = 0;
        for i in 0..3 * zahl {
            if da == zahl {
                break;
            }
            // (once round; where one finds no room, once more between the others)
            let d = richtung(w0 + (i as f32 + 0.37 * (i / zahl) as f32 + self.rng.range_f32(-0.2, 0.2)) * TAU / zahl as f32);
            let m = hin(markt, d, self.rng.range_f32(0.50, 0.70) * self.r);
            let m = self.landen(m, self.ufer_ab + 30.0);
            let rk = (self.rng.range_f32(0.6, 0.85) * rk).max(self.rng.range_f32(92.0, 118.0));
            let frei = laenge(m) < 0.8 * self.r && !self.kerne.iter().any(|k| drin(k, m) || rand_abstand(k, m) < if self.c.gross { 1.6 } else { 1.12 } * rk) && !self.schienen.iter().any(|s| an_linie(&s.l, m).0 < rk + 20.0) && !self.marken.iter().any(|k| drin(&k.0, m) || rand_abstand(&k.0, m) < rk + 20.0);
            if !frei || self.b.anteil(&eckig(m, d, 2.0 * rk, 2.0 * rk), 20.0) < 0.9 {
                continue;
            }
            let u = gedreht(d, self.rng.range_f32(0.0, 3.0));
            let (l, br, form) = (self.rng.range_f32(46.0, 74.0), self.rng.range_f32(22.0, 34.0), if self.rng_ja(0.5) { 1 } else { 4 });
            let m2 = self.markt(m, u, l, br, form);
            let alt = core::mem::replace(&mut self.achse, u);
            self.kern(m2, rk, 1.35, 0.0, false);
            self.achse = alt;
            let ab = self.platzecke(m2, markt);
            self.strasse(ab, None, markt, HAUPT, 3);
            da += 1;
        }
    }

    fn rng_ja(&mut self, p: f32) -> bool {
        self.rng.chance(p)
    }

    fn rng_zw(&mut self, a: f32, b: f32) -> f32 {
        self.rng.range_f32(a, b)
    }

    /// straight main streets out of a square in quarters of a turn from u
    fn kreuz(&mut self, m: P, u: P, arme: &[f32], weit: f32, typ: u16) {
        for &a in arme {
            let d = gedreht(u, a * TAU);
            let mut s = 0.0;
            // (as far as it is dry and level, a river it crosses)
            let mut bis = 0.0;
            while s < weit {
                let p = hin(m, d, s);
                if self.b.frei(p) {
                    bis = s;
                } else if s - bis > 130.0 {
                    break;
                }
                s += 12.0;
            }
            if bis > 90.0 {
                let l: Vec<P> = (0..=(bis / 40.0) as usize + 1).map(|i| hin(m, d, bis * i as f32 / ((bis / 40.0) as usize + 1) as f32)).collect();
                self.lege(&l, typ);
            }
        }
    }

    fn residenz(&mut self, mitte: P) -> Option<P> {
        let gross = self.c.gross;
        let g = if gross { 1.35 } else { 1.0 };
        let rk = self.c.kern;
        let (hb, ht) = (self.rng.range_f32(150.0, 200.0) * g, 105.0 * g);
        let (gb, gl) = (self.rng.range_f32(180.0, 270.0) * g, self.rng.range_f32(260.0, 420.0) * g);
        let mut best = (0.93f32, None);
        for i in 0..24 {
            let u = gedreht(self.achse, i as f32 * TAU / 24.0);
            // u: from the palace towards the town
            let s = hin(mitte, u, -(0.9 * rk + 0.5 * ht));
            let hof = eckig(s, innen(u), hb, ht);
            let garten = eckig(hin(s, u, -(0.5 * ht + 0.5 * gl)), innen(u), gb, gl);
            let a = self.b.anteil(&hof, 14.0).min(self.b.anteil(&garten, 18.0));
            let schiene = self.schienen.iter().any(|x| x.l.iter().any(|q| drin(&hof, *q) || drin(&garten, *q)));
            let gross_g = eckig(hin(s, u, -0.5 * gl), innen(u), gb.max(hb) + 90.0, ht + gl + 70.0);
            let strasse = self.a.einfahrten.iter().any(|e| drin(&gross_g, e.0));
            // (no river between the palace and its town)
            let nass = (0..14).any(|k| self.b.wasser(hin(s, u, 0.13 * k as f32 * rk)) < self.ufer_ab);
            let w = a - 0.0002 * i as f32 - if schiene || strasse || nass { 1.0 } else { 0.0 } - if laenge(hin(s, u, -(0.5 * ht + gl))) > 0.9 * self.r { 0.04 } else { 0.0 };
            if w > best.0 {
                best = (w, Some((u, s)));
            }
        }
        let (u, s) = best.1?;
        self.raster = Some(u);
        let quer = mal(innen(u), -1.0);
        // (aussen(quer) = towards the town)
        let quer = if skalar(aussen(quer), u) > 0.0 { quer } else { mal(quer, -1.0) };
        let hof = eckig(s, quer, hb, ht);
        self.marken.push((hof.to_vec(), Marke::Schloss, quer));
        self.wege.push((zu(&hof), GRENZE));
        let garten = richtig(eckig(hin(s, u, -(0.5 * ht + 0.5 * gl)), quer, gb, gl).to_vec());
        self.marken.push((garten.clone(), Marke::Schlossgarten, quer));
        self.wege.push((zu(&garten), FUSS));
        self.suche.sperren(&garten, 12.0);
        self.suche.sperren(&hof, 12.0);
        // ---- the square on the middle avenue, the avenues, streets across them
        let f = hin(s, u, 0.5 * ht);
        // (three that part before the gate at more than 45 degrees: nearer to each other nobody could turn from one into the next)
        let facher = self.rng.range_f32(0.80, 0.94);
        let arme: &[f32] = &[0.0, -1.0, 1.0];
        let mm = hin(f, u, 0.92 * rk);
        let markt = self.markt(mm, u, 78.0 * g, 60.0 * g, 0);
        let front = [hin(f, quer, -0.5 * hb - 14.0), hin(f, quer, -0.25 * hb), f, hin(f, quer, 0.25 * hb), hin(f, quer, 0.5 * hb + 14.0)];
        self.lege_fest(&front, ALLEE);
        for &x in arme {
            let d = gedreht(u, x * facher);
            let weit = self.r * if x == 0.0 { 0.78 } else { 0.62 };
            let mut l = vec![f];
            let mut t = 40.0;
            while t < weit && self.b.frei(hin(f, d, t)) && laenge(hin(f, d, t)) < 0.8 * self.r {
                l.push(hin(f, d, t));
                t += 40.0;
            }
            if l.len() > 3 {
                self.lege(&l, ALLEE);
            }
        }
        let spann = facher + 0.22;
        for k in [0.5f32, 0.92, 1.45] {
            let rr = k * rk;
            if (k - 0.92).abs() < 0.01 {
                continue;
            }
            let l: Vec<P> = (0..=16).map(|i| hin(f, gedreht(u, spann * (i as f32 / 8.0 - 1.0)), rr)).collect();
            for t in teile_wo(&l, 10.0, &|p| self.b.frei(p)) {
                self.lege(&t, if k > 1.0 { SAMMEL } else { GRUENDER });
            }
        }
        let kern: Vec<P> = core::iter::once(hin(f, u, 6.0)).chain((0..=10).map(|i| hin(f, gedreht(u, spann * (i as f32 / 5.0 - 1.0)), 1.45 * rk))).collect();
        self.kerne.push(richtig(kern));
        Some(markt)
    }

    fn festung(&mut self, m: P, u: P, rk: f32) {
        let n = if self.c.gross { 7 + (self.rng.next_u64() % 2) as usize } else { 5 + (self.rng.next_u64() % 2) as usize };
        let ecke = |i: f32, r: f32| hin(m, gedreht(u, (i + 0.5) * TAU / n as f32), r);
        // ---- the wall: at each corner a bastion, two flanks and two faces that meet in a point
        let spitze = if self.c.gross { 82.0 } else { 58.0 };
        let mut innen_p: Vec<P> = Vec::new();
        for i in 0..n {
            let (vor, hier, nach) = (ecke(i as f32 - 1.0, rk), ecke(i as f32, rk), ecke(i as f32 + 1.0, rk));
            let raus = einheit(minus(hier, m));
            for (anders, zuerst) in [(vor, true), (nach, false)] {
                let d = einheit(minus(anders, hier));
                let a = hin(hier, d, 0.22 * abstand(anders, hier));
                let n = if skalar(innen(d), raus) > 0.0 { innen(d) } else { aussen(d) };
                let f = hin(a, n, 0.42 * spitze);
                if zuerst { innen_p.extend([a, f, hin(hier, raus, spitze)]) } else { innen_p.extend([f, a]) }
            }
        }
        let frei = self.b.anteil(&(0..n).map(|i| ecke(i as f32, rk + spitze + 70.0)).collect::<Vec<_>>(), 20.0) > 0.93;
        self.wege.push((zu(&innen_p), MAUER));
        let aussen_p: Vec<P> = (0..2 * n).map(|i| ecke(0.5 * i as f32, if i & 1 == 0 { rk + spitze + 66.0 } else { rk * crate::math::cos(0.5 * TAU / n as f32) + 96.0 })).collect();
        if frei {
            let mut ring = gleichmaessig(&zu(&aussen_p), 26.0);
            ring.pop();
            glaetten(&mut ring, 2, true);
            self.lege(&zu(&ring), ALLEE);
        }
        self.kerne.push(richtig(innen_p));
        self.waelle.push(richtig(aussen_p));
        // ---- streets from the square to the gates in the middle of the walls, a ring halfway
        for i in 0..n {
            let t = hin(m, gedreht(u, i as f32 * TAU / n as f32), rk * crate::math::cos(0.5 * TAU / n as f32) + 100.0);
            if i % 2 == 0 || n < 7 {
                let bis = if frei { t } else { hin(m, einheit(minus(t, m)), rk * 0.8) };
                self.lege(&[m, mi(m, bis, 0.5), bis], if i == 0 || i == n / 2 { HAUPT } else { GASSE });
            }
        }
        let halb: Vec<P> = (0..n).map(|i| ecke(i as f32, 0.62 * rk)).collect();
        self.lege(&zu(&halb), GASSE);
    }

    /// the region's roads come in and go to the middle, the greater first
    fn einfahrten(&mut self, markt: P) {
        let ein = self.a.einwaerts;
        let mut e: Vec<(P, Klasse, P)> = self.a.einfahrten.iter().enumerate().map(|(i, e)| (e.0, e.1, ein.get(i).copied().unwrap_or(mal(einheit(e.0), -1.0)))).collect();
        if e.is_empty() {
            let w = self.rng.range_f32(0.0, TAU);
            e = [w, w + 2.6].map(|w| (mal(richtung(w), 0.97 * self.a.radius), Klasse::Neben, mal(richtung(w), -1.0))).to_vec();
        }
        e.sort_by(|a, b| a.1.cmp(&b.1).then(laenge(a.0).total_cmp(&laenge(b.0))));
        for (p, k, d) in e {
            let typ = match k { Klasse::Autobahn | Klasse::Haupt => if self.c.gross { MAGISTRALE } else { HAUPT }, Klasse::Neben => HAUPT, _ => SAMMEL };
            self.strasse_ueber(p, Some(d), None, None, markt, typ, 4);
        }
    }

    /// the streets inside the old centre, from where the great roads end on its ring to the market; the station's street
    fn hauptgassen(&mut self, markt: P) {
        let Some(m) = self.marken.iter().find(|m| m.1 == Marke::Markt && drin(&m.0, markt)).map(|m| m.0.clone()) else { return };
        let mut von: Vec<P> = Vec::new();
        for (l, t) in &self.wege {
            if *t <= HAUPT || (!self.c.gross && *t == SAMMEL) {
                for e in [l[0], l[l.len() - 1]] {
                    if laenge(e) < 0.9 * self.r && rand_abstand(&m, e) > 14.0 && self.kerne.iter().chain(&self.waelle).any(|k| rand_abstand(k, e) < 45.0) && von.iter().all(|q| abstand(*q, e) > 0.7 * self.c.kern) {
                        von.push(e);
                    }
                }
            }
        }
        let zahl = if self.c.gross { 5 } else { 3 };
        von.truncate(zahl);
        // (few roads end there: gates where the ring is farthest from the others)
        let ring: Vec<P> = self.wege.iter().filter(|w| matches!(w.1, RING | ALLEE | GRUENDER | GASSE)).flat_map(|w| gleichmaessig(&w.0, 24.0)).filter(|p| self.kerne.iter().any(|k| drin(k, markt) && rand_abstand(k, *p) < 90.0) && rand_abstand(&m, *p) > 45.0).collect();
        while von.len() < zahl.min(4) {
            let fern = |p: &P| von.iter().map(|q| abstand(*p, *q)).fold(4.0 * self.c.kern, f32::min);
            let Some(q) = ring.iter().copied().max_by(|a, b| fern(a).total_cmp(&fern(b))) else { break };
            if fern(&q) < 0.6 * self.c.kern {
                break;
            }
            von.push(q);
        }
        let ecke = |e: P| m.iter().copied().min_by(|a, b| abstand2(*a, e).total_cmp(&abstand2(*b, e))).unwrap_or(markt);
        for e in von {
            self.strasse(e, Some(ecke(e)), markt, GESCHAEFT, 2);
        }
        if let Some(h) = self.halt {
            let n = mal(innen(h.d), h.seite);
            let (a, b) = if self.c.gross { (21.0 + 34.0 + 58.0, 1.0) } else { (12.5 + 24.0 + 34.0, 1.0) };
            let p = hin(h.p, n, a + b);
            let typ = if self.c.gross && self.c.gruen > 0.5 { ALLEE } else { GRUENDER };
            self.strasse(p, Some(ecke(p)), markt, typ, 3);
        }
    }

    /// works, a mine, the barracks: before the lesser streets, so that there is room
    fn grosse(&mut self, markt: P) {
        use Ortstyp::*;
        let gross = self.c.gross;
        let wind = self.c.wind;
        let (r, _) = (self.r, markt);
        let bahn: Vec<Vec<P>> = self.schienen.iter().map(|s| s.l.clone()).collect();
        let weit = self.c.g.map_or(1.0, |g| g.weit);
        let bahn_l = &bahn;
        let zur_bahn = |p: P| bahn.iter().map(|l| an_linie(l, p).0).fold(f32::MAX, f32::min);
        let ufer: Vec<Vec<P>> = self.ufer.clone();
        let zum_wasser = |p: P| ufer.iter().map(|l| an_linie(l, p).0).fold(f32::MAX, f32::min);
        let werk = match self.c.typ {
            Werkstadt => Some((Marke::Werk, if gross { (1050.0, 640.0) } else { (400.0, 250.0) })),
            Zechenstadt => Some((Marke::Zeche, if gross { (560.0, 340.0) } else { (270.0, 190.0) })),
            _ if gross && self.c.werke > 0.45 => Some((Marke::Werk, (620.0, 360.0))),
            _ => None,
        };
        if let Some((marke, (l, b))) = werk {
            for k in [1.0, 0.8, 0.62] {
                let (l, b) = (l * k * self.rng_zw(0.85, 1.1), b * k * self.rng_zw(0.85, 1.1));
                let w = |p: P, vorn: P| {
                    let g = zur_bahn(p);
                    let n = if g < 4000.0 { -((g - 0.5 * b - 12.0).max(0.0) / 160.0).min(3.0) } else { -(zum_wasser(p) / 500.0).min(1.5) };
                    n + 1.1 * skalar(einheit(p), wind) + 0.9 * skalar(vorn, einheit(p)) * -1.0
                };
                if let Some((m, u)) = self.standort(l, b, 0.42, 0.82, 420, 9.0, &w) {
                    self.anlegen(m, u, l, b, marke, GEWERBE);
                    break;
                }
            }
        }
        // ---- the small barracks: at the edge, by the railway if there is one, near a road in
        let (l, b) = if gross { (300.0, 215.0) } else { (212.0, 158.0) };
        let haupt: Vec<Vec<P>> = self.wege.iter().filter(|w| w.1 <= HAUPT).map(|w| w.0.clone()).collect();
        let zur_strasse = |p: P| haupt.iter().map(|l| an_linie(l, p).0).fold(f32::MAX, f32::min);
        for (k, eben) in [(1.0f32, 4.0f32), (0.9, 7.0), (0.8, 12.0), (0.72, 25.0)] {
            let (l, b) = (l * k, b * k);
            let w = |p: P, vorn: P| {
                let g = zur_bahn(p);
                let bahn = if g < 4000.0 { -((g - 0.5 * b - 14.0).max(0.0) / 130.0).min(2.6) } else { 0.0 };
                // (beside the line rather than across it: a siding can swing in)
                let bahn = bahn + if g < 260.0 {
                    let r = bahn_l.iter().flat_map(|l| l.windows(2)).min_by(|x, y| lot(p, x[0], x[1]).0.total_cmp(&lot(p, y[0], y[1]).0)).map_or((1.0, 0.0), |w| einheit(minus(w[1], w[0])));
                    0.7 * smooth(0.8, 0.98, skalar(vorn, r).abs().max(kreuz(vorn, r).abs()))
                } else {
                    0.0
                };
                bahn - ((zur_strasse(p) - 0.5 * b - 20.0).max(0.0) / 220.0).min(2.0) - (laenge(p) / r - 0.82 * weit).abs() * 1.6 - 0.8 * skalar(vorn, einheit(p))
            };
            if let Some((m, u)) = self.standort(l, b, 0.55 * weit.max(0.8), 0.93, 700, eben, &w) {
                self.anlegen(m, u, l, b, Marke::Kaserne, SAMMEL);
                break;
            }
        }
    }

    /// what the region's roads leave open: more ways in, rings, quays
    fn netz_ergaenzen(&mut self, markt: P) {
        let gross = self.c.gross;
        let r = self.r;
        // ---- where roads cross the circle at rho: the widest gaps get one more
        let kreuzungen = |wege: &[(Vec<P>, u16)], rho: f32| {
            let mut v: Vec<(f32, P)> = Vec::new();
            for (l, t) in wege {
                if *t >= KEINE || matches!(*t, MARKT) {
                    continue;
                }
                for w in l.windows(2) {
                    let (a, b) = (laenge(w[0]) - rho, laenge(w[1]) - rho);
                    if (a > 0.0) != (b > 0.0) {
                        let p = mi(w[0], w[1], a / (a - b));
                        v.push((crate::math::atan2(p.1, p.0), p));
                    }
                }
            }
            v.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            v
        };
        let weit = self.c.g.map_or(1.0, |g| if g.umriss == Umriss::Frei { 1.0 } else { 0.92 * g.weit });
        let rho = 0.72 * r * weit;
        let grenze = if gross { 820.0 } else { 620.0 };
        for _ in 0..if gross { 16 } else { 5 } {
            let v = kreuzungen(&self.wege, rho);
            let mut best = (0.0f32, 0.0f32);
            for i in 0..v.len().max(1) {
                let (a, l) = match v.len() { 0 => (0.0, TAU), 1 => (v[0].0, TAU), n => (v[i].0, if i + 1 < n { v[i + 1].0 - v[i].0 } else { v[0].0 + TAU - v[i].0 }) };
                // (over water or up a cliff nobody needs one)
                let m = a + 0.5 * l;
                let gut = (0..5).filter(|k| { let w = m + 0.2 * l * (*k as f32 - 2.0) * 0.5; self.b.frei(mal(richtung(w), rho)) }).count() as f32 / 5.0;
                if l * gut > best.0 {
                    best = (l * gut, a + l * self.rng.range_f32(0.4, 0.6));
                }
            }
            if best.0 * rho < grenze {
                break;
            }
            let p = self.landen(mal(richtung(best.1), 0.93 * r * weit), self.ufer_ab + 10.0);
            if laenge(p) > r || !self.strasse(p, None, markt, SAMMEL, 4) {
                break;
            }
        }
        // ---- rings: from road to road
        let ringe: &[f32] = if gross { if r > 2300.0 { &[0.36, 0.62] } else { &[0.52] } } else { &[] };
        for (k, &q) in ringe.iter().enumerate() {
            let v = kreuzungen(&self.wege, q * r);
            let n = v.len();
            if n < 3 {
                continue;
            }
            for i in 0..n {
                let (a, b) = (v[i].1, v[(i + 1) % n].1);
                let d = abstand(a, b);
                if d < 160.0 || d > 1.7 * q * r {
                    continue;
                }
                // (towards the middle of the arc, so that it bends outward)
                let weit = q * r * self.rng.range_f32(0.94, 1.06);
                let m = self.landen(mal(einheit(plus(a, b)), weit), self.ufer_ab + 14.0);
                let typ = if k == 0 && self.c.gruen > 0.5 { RING } else { HAUPT };
                if skalar(einheit(a), einheit(b)) > -0.2 && self.b.frei(m) {
                    self.strasse_ueber(a, None, Some(m), Some(b), markt, typ, 6);
                }
            }
        }
    }

    /// how far it is built up: further along its roads, less where it is steep or wet
    fn rand(&mut self) {
        let n = if self.c.gross { 192usize } else { 120 };
        let salz = self.c.salz ^ 0x99;
        let gross = self.c.gross;
        let (form, weit) = self.c.g.map_or((Umriss::Frei, 1.0), |g| (g.umriss, g.weit * self.a.weite));
        // (along its grid; a river's bank, unless its great road made it)
        let band = match form { Umriss::Band(_) if self.c.typ != Ortstyp::Marktstrasse => am_wasser(self.b, 0.7 * self.r).map_or(self.c.achse, |w| innen(einheit(w.2))), _ => self.c.achse };
        let doerfer: Vec<P> = self.kerne.iter().map(|k| schwerpunkt(k)).collect();
        let wege: Vec<P> = self.wege.iter().filter(|w| w.1 <= SAMMEL && w.1 != MARKT).flat_map(|w| gleichmaessig(&w.0, 40.0)).filter(|p| laenge(*p) > 0.6 * self.r).collect();
        // ---- as its kind is thought: so wide in this direction, how near a road out is (in directions, and in metres at its edge)
        let gedacht = |d: P| -> (f32, f32) {
            let nah = wege.iter().map(|w| skalar(einheit(*w), d)).fold(-1.0f32, f32::max);
            let frei = if gross { 0.70 + 0.34 * grad(2.1 * d.0 + 2.0, 2.1 * d.1 + 8.0, salz) + 0.16 * grad(5.2 * d.0, 5.2 * d.1, salz ^ 1) + 0.22 * smooth(0.975, 0.999, nah) } else { 0.78 + 0.26 * grad(1.9 * d.0 + 2.0, 1.9 * d.1 + 8.0, salz) + 0.12 * grad(5.0 * d.0, 5.0 * d.1, salz ^ 1) + 0.17 * smooth(0.96, 0.998, nah) };
            let rau = 0.07 * grad(2.6 * d.0 + 2.0, 2.6 * d.1 + 8.0, salz) + 0.05 * grad(6.0 * d.0, 6.0 * d.1, salz ^ 1);
            let v = match form {
                Umriss::Frei => (weit * frei).max(0.46),
                // (a small one: short along its fields, out along its roads)
                Umriss::Dicht if !gross => {
                    let lappen = 0.17 * grad(1.7 * d.0 + 4.0, 1.7 * d.1 + 2.0, salz ^ 3) + 0.09 * grad(4.1 * d.0, 4.1 * d.1, salz ^ 1);
                    // (a garden city's open side)
                    let zu = self.offen.map_or(1.0, |(v, n, weg)| { let s = sektor(v, d, n); if s == weg { 0.62 } else if s == (weg + 1) % n { 0.80 } else { 1.0 } });
                    (weit * zu * (0.84 + lappen + 0.24 * smooth(0.95, 0.997, nah))).max(1.06 * self.c.kern / self.r * zu).max(0.4)
                }
                Umriss::Dicht => (weit * (0.9 + rau + 0.10 * smooth(0.97, 0.998, nah))).max(0.4),
                Umriss::Band(s) => { let (a, b) = (skalar(d, band), kreuz(d, band) * s); (weit * (0.97 + rau) / laenge((a, b))).max(0.30) }
                Umriss::Eckig => { let (a, b) = (skalar(d, band).abs(), kreuz(d, band).abs()); { let halb = if self.c.typ == Ortstyp::Planstadt { (weit * 0.80).max(1.16 * self.c.kern / self.r) } else { weit * 0.80 }; (halb / a.max(b)).max(0.4) } }
                Umriss::Finger => (weit * (0.52 + 1.6 * rau + 0.46 * smooth(0.93, 0.996, nah))).max(0.38),
                // (the far side of the circle round each village it looks through)
                Umriss::Doerfer => {
                    let mut v = 0.26f32;
                    for m in &doerfer {
                        let k = if self.c.typ == Ortstyp::Doppelstadt { 0.56 } else if laenge(*m) < 0.1 * self.r { 0.36 } else { 0.27 } + rau;
                        let (t, q) = (skalar(*m, d) / self.r, kreuz(*m, d) / self.r);
                        if q.abs() < k {
                            v = v.max(t + crate::math::sqrt(k * k - q * q));
                        }
                    }
                    v
                }
            };
            (v, 0.9 * self.r * crate::math::sqrt((1.0 - nah * nah).max(0.0)) + if nah < 0.0 { self.r } else { 0.0 })
        };
        // ---- as far as one can build; across a river only if the town is large.  `zaeh`: a slope, a wet meadow is more way than it is long
        let bis_wo = |d: P, v: f32, zaeh: bool| -> (f32, bool) {
            let (mut s, mut bis, mut nass, mut weg) = (0.0f32, 0.0f32, false, 0.0f32);
            while weg < v * self.r && s < 0.965 * self.a.radius {
                let p = mal(d, s);
                if self.b.frei(p) {
                    if nass && !gross && self.c.typ != Ortstyp::Doppelstadt && s > 0.8 * v * self.r {
                        break;
                    }
                    bis = s;
                } else {
                    nass |= self.b.wasser(p) < 0.0;
                    if s - bis > if gross { 330.0 } else { 170.0 } {
                        break;
                    }
                }
                s += 10.0;
                weg += if zaeh && s > 1.2 * self.c.kern { 10.0 * (1.0 + 7.0 * (laenge(self.b.gefaelle(p)) - 0.05).clamp(0.0, 0.15) + 0.8 * smooth(45.0, 15.0, self.b.wasser(p))) } else { 10.0 };
            }
            (bis, nass)
        };
        let richtungen: Vec<P> = (0..n).map(|i| richtung(i as f32 * TAU / n as f32)).collect();
        let weite: Vec<(f32, f32)> = richtungen.iter().map(|d| gedacht(*d)).collect();
        // ---- round the large sites, no spikes
        let marken: Vec<Vec<P>> = self.marken.iter().map(|m| gleichmaessig(&zu(&m.0), 14.0)).collect();
        let herum = |r: &mut Vec<f32>, luft: f32| {
            for q in marken.iter().flatten() {
                let w = crate::math::atan2(q.1, q.0);
                for k in -1..=1 {
                    let i = (crate::noise::floor_i(w / TAU * n as f32 + 0.5) + k).rem_euclid(n as i32) as usize;
                    r[i] = r[i].max(laenge(*q) + luft);
                }
            }
        };
        let geglaettet = |mut r: Vec<f32>| -> Vec<f32> {
            herum(&mut r, 26.0);
            for _ in 0..n {
                for i in 0..n {
                    r[i] = r[i].min(1.16 * r[(i + 1) % n]).min(1.16 * r[(i + n - 1) % n]);
                }
            }
            for _ in 0..3 {
                let alt = r.clone();
                for i in 0..n {
                    r[i] = alt[i].max(0.25 * alt[(i + n - 1) % n] + 0.5 * alt[i] + 0.25 * alt[(i + 1) % n]) * 0.5 + 0.5 * (0.25 * alt[(i + n - 1) % n] + 0.5 * alt[i] + 0.25 * alt[(i + 1) % n]);
                }
            }
            herum(&mut r, 14.0);
            r
        };
        // (so much ground it has)
        let flaeche = |r: &[f32]| r.iter().map(|r| r * r).sum::<f32>();
        let soll = flaeche(&geglaettet(richtungen.iter().zip(&weite).map(|(d, v)| bis_wo(*d, v.0.min(0.97), false).0.max(0.24 * self.r)).collect()));
        // ---- a town grows: out along its roads, over some fields and not over others; no two of its sides come to the same line
        let (wellen, arme) = match form {
            Umriss::Frei if gross => (0.55, 0.16),
            Umriss::Dicht if gross => (1.45, 0.34),
            Umriss::Band(_) | Umriss::Eckig if gross => (0.62, 0.24),
            _ if gross => (1.10, 0.24),
            Umriss::Eckig if self.c.typ == Ortstyp::Planstadt => (0.0, 0.06),
            Umriss::Frei | Umriss::Eckig => (0.42, 0.13),
            Umriss::Dicht => (0.30, 0.10),
            _ => (0.22, 0.07),
        };
        let (schmal, breit) = if gross { (150.0, 480.0) } else { (50.0, 190.0) };
        let wuchs: Vec<f32> = richtungen.iter().zip(&weite).map(|(d, (v, ab))| {
            let g = |f: f32, x: f32, s: u32| grad(f * d.0 + x, f * d.1 + 2.0 * x, salz ^ s);
            let w = 0.36 * g(1.5, 3.0, 11) + 0.30 * g(3.4, 5.0, 12) + 0.13 * g(8.0, 1.0, 13);
            v * (1.0 + wellen * w + arme * (2.0 * smooth(breit, schmal, *ab) - 0.7)).max(0.45)
        }).collect();
        // (never along the circle about it: what would reach it stays back the more, here more than there)
        let kappe: Vec<f32> = richtungen.iter().map(|d| 0.965 * self.a.radius / self.r * (0.93 + 0.12 * grad(4.3 * d.0 + 6.0, 4.3 * d.1 + 1.0, salz ^ 14)).min(1.0)).collect();
        let kern = 1.10 * self.c.kern / self.r;
        let mut mass = 1.0f32;
        let mut r: Vec<f32> = Vec::new();
        let mut nass = Vec::new();
        for runde in 0..7 {
            (r, nass) = (0..n).map(|i| {
                let v = mass * wuchs[i];
                let t = (v / kappe[i] - 0.80).max(0.0) / 0.20;
                let v = if t > 0.0 { kappe[i] * (0.80 + 0.20 * t / (1.0 + t)) } else { v };
                let (bis, nass) = bis_wo(richtungen[i], v.max(kern.min(weite[i].0)), true);
                (bis.max(0.24 * self.r), nass)
            }).unzip();
            let da = flaeche(&geglaettet(r.clone()));
            if runde == 6 || (da / soll - 1.0).abs() < 0.015 {
                break;
            }
            mass = (mass * crate::math::sqrt(soll / da)).clamp(0.75, 1.5);
        }
        // (a town by the water reaches to its quay)
        let kante: Vec<f32> = (0..n).map(|i| if nass[i] && !gross && matches!(self.c.typ, Ortstyp::Hafenstadt | Ortstyp::Kurort) {
            let v = weite[i].0.min(0.97);
            let mut s = 0.0;
            while s < v * self.r + 40.0 && self.b.wasser(mal(richtungen[i], s)) > 0.0 {
                s += 6.0;
            }
            if s < v * self.r + 40.0 { s + 8.0 } else { 0.0 }
        } else { 0.0 }).collect();
        r.iter_mut().zip(&kante).for_each(|(r, k)| *r = r.max(*k));
        let mut r = geglaettet(r);
        r.iter_mut().zip(&kante).for_each(|(r, k)| *r = r.max(*k));
        let p: Vec<P> = (0..n).map(|i| mal(richtungen[i], r[i].min(0.965 * self.a.radius))).collect();
        self.umriss = richtig(p);
    }

    /// everything in one plane graph that is a street net (ordnen.rs)
    pub fn graph(&self) -> Netz {
        let alt = |p: P| self.kerne.iter().any(|k| drin(k, p) || rand_abstand(k, p) < 24.0);
        let wasser = |p: P| self.b.wasser(p);
        let mut n = Ordner { netz: Netz::neu(1.05 * self.a.radius), alt: &alt, wasser: &wasser };
        // (what is exact first, the rest gives way to it)
        for (i, (l, t)) in self.wege.iter().enumerate().filter(|w| w.1.1 >= KEINE || w.1.1 == MARKT) {
            let _ = i;
            n.fest(l, *t);
        }
        for &i in &self.fest {
            n.fest(&self.wege[i].0, self.wege[i].1);
        }
        for s in &self.schienen {
            for l in super::bahnstreifen::raender(&s.l, &s.halb) {
                n.fest(&l, GLEIS);
            }
        }
        // ---- the streets, as they were thought of: each ends on one that was there before it
        for i in 0..self.wege.len() {
            let (l, t) = &self.wege[i];
            if *t >= KEINE || *t == MARKT || self.fest.contains(&i) {
                continue;
            }
            // (a closed ring begins where another crosses it, else both its ends would hang)
            let ring = abstand2(l[0], l[l.len() - 1]) < 1.0 && l.len() > 4;
            if ring {
                let h = l.len() / 2;
                let frei = !l.iter().any(|p| n.netz.nah(*p, 30.0, KEIN_WEG).is_some());
                if frei {
                    n.fest(l, *t);
                    continue;
                }
                let ab = (0..l.len() - 1).find(|&i| n.netz.kreuzt(l[i], l[i + 1], KEIN_WEG).is_some()).unwrap_or(h);
                let mut q: Vec<P> = l[ab..l.len() - 1].to_vec();
                q.extend_from_slice(&l[..=ab]);
                if let Some((_, x, _)) = n.netz.kreuzt(l[ab], l[ab + 1], KEIN_WEG) {
                    q.insert(0, x);
                    q.remove(1);
                    q.push(x);
                }
                n.strasse(&q, *t, [false, false]);
                continue;
            }
            n.strasse(l, *t, [true, true]);
        }
        // ---- along the water: in the town a street, farther out a path; where a street runs there already that is it
        let innen_r = 0.62 * self.r;
        for l in &self.ufer {
            let typ = |a: P, b: P| {
                let im_kern = self.kerne.iter().any(|k| rand_abstand(k, a) < 60.0 || drin(k, a));
                if self.ufer_ab > 17.0 && (im_kern || laenge(mi(a, b, 0.5)) < innen_r * 0.7) { UFERSTR } else { FUSS }
            };
            let mut von = 0;
            for i in 1..l.len() {
                if i + 1 == l.len() || typ(l[i], l[i + 1]) != typ(l[i - 1], l[i]) {
                    n.strasse(&l[von..=i], typ(l[i - 1], l[i]), [true, true]);
                    von = i;
                }
            }
        }
        n.fest(&zu(&self.umriss), RAND);
        self.binden(&mut n);
        n.netz.verschmelzen(4.5, &|t| matches!(t, MARKT | GRENZE | RAND));
        n.maschen(&|t| t == MARKT);
        // ---- the railway was there first
        if !self.schienen.is_empty() {
            let ein = |p: P| self.a.einfahrten.iter().any(|e| abstand(e.0, p) < 1.5);
            let frei = |p: P| self.b.frei(p) && self.b.wasser(p) > 9.0 && !self.marken.iter().any(|m| !matches!(m.1, Marke::Wallgruen | Marke::Gleis) && drin(&m.0, p));
            let halt = self.halt.map(|h| (h.schiene, h.s - 0.5 * h.lang - 40.0, h.s + 0.5 * h.lang + 40.0));
            let mut bahn = super::bahnstreifen::Bahn { strecken: self.schienen.iter().map(|s| super::bahnstreifen::Strecke::neu(s.l.clone(), s.halb.clone())).collect(), tore: Vec::new(), gross: self.c.gross, halt, frei: &frei };
            bahn.ordnen(&mut n, &ein);
            n.netz.stutzen(&ein);
        }
        self.durchfahrt(&mut n.netz);
        let mut n = n.netz;
        self.boegen(&mut n, true);
        // (every face closed again: one line across a site's edge without a corner there, and the site is none of its own any more)
        n.verknoten();
        n.schliessen(GRENZE, 14.0);
        n.verbinden(GRENZE, 2.0 * self.a.radius, self.achse);
        n
    }

    /// the streets of a graph bend as widely as they should (bogen.rs): `frei`ly before there are blocks, afterwards a few metres beside where they lay
    pub fn boegen(&self, n: &mut Netz, frei: bool) {
        let ein = |p: P| self.a.einfahrten.iter().position(|e| abstand(e.0, p) < 1.5).map(|i| (self.a.einwaerts.get(i).copied().unwrap_or(mal(einheit(p), -1.0)), super::bogen::der_strasse(self.a.einfahrten[i].1)));
        // (a park's, a yard's corner is cut off, a building's site is not)
        let darf = |p: P| self.b.wasser(p) > 7.0 && (!frei || !self.marken.iter().any(|m| match m.1 {
            Marke::Wallgruen | Marke::Gleis => false,
            Marke::Kurpark | Marke::Schlossgarten | Marke::Werk | Marke::Zeche | Marke::Kaserne | Marke::Platz => drin(&m.0, p) && rand_abstand(&m.0, p) > 9.0,
            _ => drin(&m.0, p),
        }));
        let bahn: Vec<Vec<P>> = self.schienen.iter().map(|s| s.l.clone()).collect();
        super::bogen::Bogen { ein: &ein, frei: &darf, wasser: self.a.wasser, bahn: &bahn, weit: if frei { 26.0 } else { 8.0 }, platz: frei }.runden(n);
    }

    /// what a wall, the railway or the river parts is tied together (a gate, a crossing, a bridge); no loose ends but where the region's roads come in
    fn binden(&self, n: &mut Ordner) {
        let ein = |p: P| self.a.einfahrten.iter().any(|e| abstand(e.0, p) < 1.5);
        for runde in 0..2 {
            n.netz.stutzen(&ein);
            if runde == 0 {
                n.zusammenfuehren(SAMMEL, 520.0, &|p, q| {
                    let l = abstand(p, q);
                    let k = (l / 9.0) as i32 + 1;
                    let mut w = l;
                    for i in 1..k {
                        let x = mi(p, q, i as f32 / k as f32);
                        if self.b.wasser(x) < 3.0 {
                            w += 9.0;
                        }
                        if self.marken.iter().any(|m| !matches!(m.1, Marke::Wallgruen | Marke::Gleis) && drin(&m.0, x)) {
                            return f32::MAX;
                        }
                    }
                    w
                }, &ein);
            }
        }
    }

    /// the region's roads go through the town as great streets: from each way in the shortest way to the next ones, wide all along
    fn durchfahrt(&self, n: &mut Netz) {
        let mut e: Vec<(P, Klasse)> = self.a.einfahrten.iter().copied().filter(|e| e.1 <= Klasse::Neben).collect();
        e.sort_by(|a, b| crate::math::atan2(a.0.1, a.0.0).total_cmp(&crate::math::atan2(b.0.1, b.0.0)));
        if e.len() < 2 {
            return;
        }
        for i in 0..e.len() {
            let (a, b) = (e[i], e[(i + 1) % e.len()]);
            if i == 1 && e.len() == 2 {
                break;
            }
            let (Some(&x), Some(&y)) = (n.ecken_nah(a.0, 1.5).first(), n.ecken_nah(b.0, 1.5).first()) else { continue };
            // (great streets draw it; not through the old centre's lanes if there is a ring)
            let w = n.weg(x, y, &|k| match k.typ { t if t >= KEINE => 6.0, MAGISTRALE | HAUPT => 0.7, RING | ALLEE => 0.75, GASSE | ENGE | MARKT => 2.0, _ => 1.0 });
            for k in w {
                let t = &mut n.k[k as usize].typ;
                *t = match *t {
                    GASSE | ENGE => GESCHAEFT,
                    WOHN | SAMMEL | GEWERBE | GRUENDER | VILLA | UFERSTR | STICH => HAUPT,
                    t => t,
                };
            }
        }
    }
}

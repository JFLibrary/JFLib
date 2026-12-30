//! Villages and hamlets: each kind from its own lines (a green, a brook, a round place, a crossroads, a valley road), farms and houses on
//! plots along them, a church, an inn, what a village needs, in many a new estate at its edge.

use super::anlagen;
use super::bau::Bau;
use super::boden::Boden;
use super::charakter::{am_wasser, waehle, Charakter};
use super::geo::*;
use super::haus::*;
use super::hof::*;
use super::linien::{Block, Netz};
use super::ordnen::{kappen, landwege, stichwege, Ordner};
use super::parzellen::{baufeld, Parzelle, Regel};
use super::plan::{teile_wo, zu};
use super::stadt::innenpunkt;
use super::strassen::*;
use super::suche::Suche;
use super::teilen::{Enden, Muster, Teiler};
use super::viertel::{an_strassen, baumhoehe, spielwiese};
use super::Auftrag;
use crate::noise::grad;
use crate::orte::OrtArt;
use crate::rng::Rng;
use crate::typen::*;
use alloc::vec;
use alloc::vec::Vec;

const TAU: f32 = core::f32::consts::TAU;

/// what a face of a village is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fleck {
    /// plots along its streets, the land behind them open
    Offen,
    /// cut into blocks by lanes
    Kern,
    /// a green with the church, a pond
    Anger,
    Kirche,
    /// a paved or grassy place
    Platz,
    /// a new estate
    Neubau,
    Gut,
    /// the railway's strip
    Gleis,
}

struct Dorf<'a> {
    a: &'a Auftrag<'a>,
    b: &'a Boden<'a>,
    c: Charakter,
    rng: Rng,
    /// it is built up to about here
    r: f32,
    wege: Vec<(Vec<P>, u16)>,
    suche: Suche,
    flecken: Vec<(Vec<P>, Fleck, P)>,
    /// the edge up to which plots may reach
    rand: Vec<P>,
    achse: P,
    /// plots: a farm's front and depth, how closed the rows are
    regel: Regel,
    /// farms among the houses (0 .. 1)
    hoefe: f32,
    form: Hofform,
    geschlossen: bool,
}

impl Dorf<'_> {
    fn weg(&mut self, l: &[P], typ: u16) {
        let fl = &self.flecken;
        for t in teile_wo(l, 5.0, &|p| !fl.iter().any(|f| f.1 != Fleck::Kern && drin(&f.0, p))) {
            if bogenmass(&t) > 8.0 {
                let t = duenn(&t, 0.35);
                self.suche.merken(&t);
                self.wege.push((t, typ));
            }
        }
    }

    fn platz(&mut self, p: Vec<P>, f: Fleck, u: P, typ: u16) {
        let p = richtig(p);
        if typ < KEIN_WEG {
            self.suche.merken(&zu(&p));
        } else {
            // (with room for the road's width)
            self.suche.sperren(&gleich_einruecken(&p, -13.0).unwrap_or(p.clone()), 300.0);
        }
        self.wege.push((zu(&p), typ));
        self.flecken.push((p, f, u));
    }

    fn naechster(&self, p: P) -> Option<P> {
        let mut best = (f32::MAX, p);
        for w in self.wege.iter().filter(|w| w.1 < KEIN_WEG).flat_map(|w| w.0.windows(2)) {
            let (d, t) = lot(p, w[0], w[1]);
            if d < best.0 {
                best = (d, mi(w[0], w[1], t));
            }
        }
        (best.0 < f32::MAX).then_some(best.1)
    }

    /// a road from p into what is there
    fn hinein(&mut self, p: P, r: P, typ: u16) {
        let vor = hin(p, r, (0.12 * self.a.radius).min(30.0));
        let mut w = if self.b.wasser(vor) > 4.0 { self.suche.weg(vor, None, (0.0, 0.0), 0.82) } else { Vec::new() };
        if w.len() < 2 { w = self.suche.weg(p, None, (0.0, 0.0), 0.82) } else { w.insert(0, p) }
        if w.len() < 2 {
            if let Some(q) = self.naechster(p) && abstand(p, q) > 3.0 {
                self.weg(&[p, q], typ);
            }
            return;
        }
        let mut l = gleichmaessig(&w, 22.0);
        glaetten(&mut l, 4, false);
        self.schlaengeln(&mut l, 0.03);
        // (round an estate's corner, not across it)
        let gut: Vec<(Vec<P>, P)> = self.flecken.iter().filter(|f| f.1 == Fleck::Gut).map(|f| (gleich_einruecken(&f.0, -7.0).unwrap_or(f.0.clone()), schwerpunkt(&f.0))).collect();
        if !gut.is_empty() {
            l = gleichmaessig(&l, 9.0);
            for (p, m) in &gut {
                for q in &mut l {
                    for _ in 0..40 {
                        if !drin(p, *q) {
                            break;
                        }
                        *q = hin(*q, einheit(minus(*q, *m)), 1.5);
                    }
                }
            }
        }
        let n = l.len();
        if let Some(q) = self.naechster(l[n.saturating_sub(2)]) {
            l[n - 1] = q;
        }
        self.weg(&l, typ);
    }

    /// no old way is straight
    fn schlaengeln(&mut self, l: &mut [P], wie: f32) {
        let (alt, lang, salz) = (l.to_vec(), bogenmass(l), self.rng.next_u64() as u32);
        let n = l.len();
        for i in 1..n.saturating_sub(1) {
            let d = innen(einheit(minus(alt[i + 1], alt[i - 1])));
            let s = i as f32 / (n - 1) as f32;
            let q = hin(alt[i], d, (wie * lang).min(16.0) * 1.7 * grad(s * lang / 120.0, 0.5, salz) * (5.0 * s * (1.0 - s)).min(1.0));
            if self.b.wasser(q) > 7.0 || self.b.wasser(alt[i]) < 7.0 {
                l[i] = q;
            }
        }
    }

    fn gut(&self, p: P, ab: f32) -> bool {
        self.b.wasser(p) > ab && self.b.frei(p)
    }

    /// a line through the middle along d, bent, as far as one can go: from -lang to lang
    fn achse_linie(&mut self, m: P, d: P, lang: (f32, f32), bogen: f32) -> Vec<P> {
        let salz = self.rng.next_u64() as u32;
        let mut l: Vec<P> = Vec::new();
        for (s, weit) in [(-1.0f32, lang.0), (1.0, lang.1)] {
            let (mut p, mut r, mut t) = (m, mal(d, s), 0.0);
            let mut arm = Vec::new();
            while t < weit {
                // (it winds, and keeps along the slope and the water)
                let g = self.b.gefaelle(p);
                let mut z = gedreht(r, bogen * 0.16 * grad(t * s / 95.0, 0.5, salz));
                if laenge(g) > 0.03 {
                    let q = innen(einheit(g));
                    let q = if skalar(q, r) > 0.0 { q } else { mal(q, -1.0) };
                    z = einheit(mi(z, q, (laenge(g) * 2.6).min(0.35)));
                }
                r = z;
                let q = hin(p, r, 12.0);
                if !self.gut(q, 9.0) || laenge(q) > 0.9 * self.a.radius {
                    break;
                }
                p = q;
                arm.push(p);
                t += 12.0;
            }
            if s < 0.0 {
                arm.reverse();
                l = arm;
                l.push(m);
            } else {
                l.extend(arm);
            }
        }
        if l.len() > 4 {
            glaetten(&mut l, 2, false);
        }
        l
    }

    fn landen(&self, p: P, ab: f32) -> P {
        for i in 0..40 {
            for k in 0..14 {
                let q = hin(p, richtung(k as f32 * TAU / 14.0), 8.0 * i as f32);
                if self.gut(q, ab) {
                    return q;
                }
            }
        }
        p
    }

    /// two lines beside a piece of the axis that part and meet again: the green between them
    fn anger(&mut self, l: &[P], s0: f32, s1: f32, breit: f32, was: Fleck, typ: u16) {
        let t = gleichmaessig(&stueck(l, s0, s1), 7.0);
        let n = t.len();
        // (blunt at both its ends: the road parts squarely there)
        let weite = |i: usize| { let s = (2.0 * i as f32 / (n - 1) as f32 - 1.0).abs(); 0.5 * breit * crate::math::sqrt((1.0 - s * s * s).max(0.0)) };
        let q = daneben(&t, 1.0);
        let seite = |v: f32| -> Vec<P> { t.iter().zip(&q).enumerate().map(|(i, (p, q))| hin(*p, minus(*q, *p), v * weite(i))).collect() };
        let (a, b) = (seite(1.0), seite(-1.0));
        let p: Vec<P> = b.iter().copied().chain(a[1..n - 1].iter().rev().copied()).collect();
        let u = einheit(minus(t[n - 1], t[0]));
        self.platz(duenn(&p, 0.3), was, u, typ);
        let ganz = bogenmass(l);
        for (x, y) in [(0.0, s0), (s1, ganz)] {
            if y - x > 15.0 {
                self.weg(&stueck(l, x, y), typ);
            }
        }
    }
}

fn dorftyp(a: &Auftrag, b: &Boden, rng: &mut Rng) -> Ortstyp {
    use Ortstyp::*;
    let w = am_wasser(b, 0.8 * a.radius);
    let breit = w.map_or(0.0, |w| w.1);
    let steil = (0..9).map(|i| laenge(b.gefaelle(((i % 3 - 1) as f32 * 80.0, (i / 3 - 1) as f32 * 80.0)))).sum::<f32>() / 9.0;
    let ja = |x: bool, w: f32| if x { w } else { 0.0 };
    if a.art == OrtArt::Weiler {
        return waehle(rng, &[(Weiler, 1.4), (Einzelhoefe, 0.8), (Muehlenweiler, ja(breit > 0.0 && breit < 60.0, 1.6)), (Gutshof, 0.45)]);
    }
    let flach = steil < 0.03;
    waehle(rng, &[
        (Haufendorf, 1.6),
        (Strassendorf, 1.0),
        (Angerdorf, ja(steil < 0.05, 0.9)),
        (Reihendorf, 0.6),
        (Waldhufendorf, 0.3 + ja(steil > 0.03, 0.9)),
        (Rundling, ja(flach, 0.5)),
        (Bachdorf, ja(breit > 0.0 && breit < 14.0, 2.4)),
        (Marschhufendorf, ja(flach, 0.35)),
        (Gutsdorf, 0.5),
        (Bergdorf, ja(steil > 0.05, 2.4)),
        (Fischerdorf, ja(breit > 24.0, 2.0)),
        (Winzerdorf, 0.4 + ja(steil > 0.03, 0.7)),
        (Kirchdorf, 0.9),
        (Kreuzdorf, ja(a.einfahrten.len() > 2, 0.9)),
    ])
}

/// the kinds as they ask for their ground
fn anlage(d: &mut Dorf, typ: Ortstyp) {
    use Ortstyp::*;
    let r = d.r;
    let u = d.achse;
    let z = |rng: &mut Rng, a: f32, b: f32| rng.range_f32(a, b);
    let m0 = d.landen((0.0, 0.0), 24.0);
    // (the edge plots may reach: far for villages in rows, close round those in a heap)
    let mut weit = 1.32 * r;
    let salz = d.rng.next_u64() as u32;
    let rund = move |weit: f32, streu: f32, m: P| -> Vec<P> { (0..40).map(|i| { let q = richtung(i as f32 * TAU / 40.0); hin(m, q, weit * (1.0 + streu * grad(1.7 * q.0 + 3.0, 1.7 * q.1 + 1.0, salz))) }).collect() };
    let mut kern: Option<Vec<P>> = None;
    match typ {
        Strassendorf => {
            let v = gedreht(u, z(&mut d.rng, -0.25, 0.25));
            let (a, b) = (z(&mut d.rng, 0.7, 1.1) * r, z(&mut d.rng, 0.7, 1.1) * r);
            let bogen = z(&mut d.rng, 0.3, 1.2);
            let l = d.achse_linie(m0, v, (a, b), bogen);
            d.weg(&l, DORF);
            // (a lane behind or across in some)
            if d.rng.chance(0.55) && bogenmass(&l) > 150.0 {
                let ganz = bogenmass(&l);
                let (p, q) = an_stelle(&l, z(&mut d.rng, 0.35, 0.65) * ganz);
                let s = if d.rng.chance(0.5) { 1.0 } else { -1.0 };
                let lang = (0.0, z(&mut d.rng, 80.0, 0.6 * r + 60.0));
                let l = d.achse_linie(p, mal(innen(q), s), lang, 0.8);
                d.weg(&l, DORFGASSE);
            }
            d.regel.tief = 78.0;
        }
        Angerdorf => {
            let v = gedreht(u, z(&mut d.rng, -0.2, 0.2));
            let (a, b) = (z(&mut d.rng, 0.75, 1.05) * r, z(&mut d.rng, 0.75, 1.05) * r);
            let l = d.achse_linie(m0, v, (a, b), 0.45);
            let ganz = bogenmass(&l);
            let lang = (z(&mut d.rng, 0.42, 0.66) * ganz).max(90.0);
            let breit = z(&mut d.rng, 42.0, 70.0);
            let ab = (0.5 * (ganz - lang)).max(4.0);
            d.anger(&l, ab, (ab + lang).min(ganz - 4.0), breit, Fleck::Anger, DORF);
            d.regel.tief = 82.0;
        }
        Reihendorf | Marschhufendorf => {
            let gerade = typ == Marschhufendorf;
            let v = gedreht(u, z(&mut d.rng, -0.2, 0.2));
            let (a, b) = (1.12 * r, 1.12 * r);
            let l = d.achse_linie(m0, v, (a, b), if gerade { 0.0 } else { 0.8 });
            d.weg(&l, DORF);
            d.regel = Regel { breit: if gerade { (38.0, 62.0) } else { (30.0, 52.0) }, tief: 105.0, mindest: 30.0, eck: None, ueber: 26.0 };
        }
        Waldhufendorf => {
            let v = d.b.gefaelle(m0);
            let v = if laenge(v) > 0.02 { innen(einheit(v)) } else { u };
            let l = d.achse_linie(m0, v, (1.15 * r, 1.15 * r), 1.6);
            d.weg(&l, DORF);
            d.regel = Regel { breit: (46.0, 82.0), tief: 150.0, mindest: 34.0, eck: None, ueber: 26.0 };
            weit = 1.4 * r;
        }
        Bachdorf => {
            // a street on each bank, the houses look on the brook; small bridges
            let mut l: Vec<Vec<P>> = Vec::new();
            for t in d.b.ufer(9.0) {
                let mut q = gleichmaessig(&t, 16.0);
                glaetten(&mut q, 3, false);
                for t in teile_wo(&q, 10.0, &|p| laenge(p) < 0.95 * r && d.b.frei(p)) {
                    if bogenmass(&t) > 80.0 {
                        l.push(t);
                    }
                }
            }
            l.sort_by(|a, b| an_linie(a, (0.0, 0.0)).0.total_cmp(&an_linie(b, (0.0, 0.0)).0));
            l.truncate(2);
            if l.is_empty() {
                let q = d.achse_linie(m0, u, (r, r), 1.2);
                l.push(q);
            }
            for (i, t) in l.iter().enumerate() {
                d.weg(t, if i == 0 { DORF } else { DORFGASSE });
            }
            if l.len() > 1 {
                let n = 2 + (d.rng.next_u64() % 2) as i32;
                let ganz = bogenmass(&l[0]);
                for i in 0..n {
                    let (p, _) = an_stelle(&l[0], ganz * (i as f32 + z(&mut d.rng, 0.3, 0.7)) / n as f32);
                    let s = an_linie(&l[1], p);
                    if s.0 < 60.0 {
                        let q = an_stelle(&l[1], s.1).0;
                        d.wege.push((vec![p, mi(p, q, 0.5), q], DORFGASSE));
                    }
                }
            }
            d.regel.tief = 66.0;
        }
        Fischerdorf => {
            let mut l: Vec<Vec<P>> = d.b.ufer(20.0).into_iter().map(|t| { let mut q = gleichmaessig(&t, 16.0); glaetten(&mut q, 3, false); q }).flat_map(|q| teile_wo(&q, 10.0, &|p| laenge(p) < 0.9 * r && d.b.frei(p))).filter(|t| bogenmass(t) > 90.0).collect();
            l.sort_by(|a, b| an_linie(a, (0.0, 0.0)).0.total_cmp(&an_linie(b, (0.0, 0.0)).0));
            if let Some(t) = l.first() {
                d.weg(t, DORF);
                // (a second row behind, tied by lanes)
                let s = if d.b.wasser(hin(t[t.len() / 2], innen(einheit(minus(t[t.len() - 1], t[0]))), 25.0)) > 25.0 { 1.0 } else { -1.0 };
                let q: Vec<P> = daneben(&gleichmaessig(t, 24.0), s * z(&mut d.rng, 56.0, 74.0));
                for t2 in teile_wo(&q, 10.0, &|p| d.b.frei(p) && d.b.wasser(p) > 34.0 && laenge(p) < r) {
                    if bogenmass(&t2) > 70.0 {
                        d.weg(&t2, DORFGASSE);
                        let ganz = bogenmass(&t2);
                        for i in 0..=2 {
                            let p = an_stelle(&t2, ganz * i as f32 / 2.0).0;
                            let q = an_stelle(t, an_linie(t, p).1).0;
                            d.wege.push((vec![p, mi(p, q, 0.5), q], DORFGASSE));
                        }
                    }
                }
            } else {
                let q = d.achse_linie(m0, u, (r, r), 0.8);
                d.weg(&q, DORF);
            }
            d.regel = Regel { breit: (10.0, 17.0), tief: 34.0, mindest: 13.0, eck: None, ueber: 26.0 };
            d.hoefe = 0.08;
        }
        Rundling => {
            let ri = z(&mut d.rng, 31.0, 43.0);
            let p: Vec<P> = (0..18).map(|i| { let q = richtung(i as f32 * TAU / 18.0); hin(m0, q, ri * (1.0 + 0.16 * grad(1.2 * q.0, 1.2 * q.1, salz))) }).collect();
            let f = if d.rng.chance(0.6) { Fleck::Anger } else { Fleck::Platz };
            d.platz(p, f, u, DORF);
            d.regel = Regel { breit: (19.0, 27.0), tief: 74.0, mindest: 26.0, eck: None, ueber: 26.0 };
            weit = ri + 110.0;
        }
        Gutsdorf => {
            // the estate on one side, its people's street before it
            let l = d.achse_linie(m0, u, (0.95 * r, 0.95 * r), 0.25);
            d.weg(&l, DORF);
            let mut best = (0.9f32, None);
            for i in 0..20 {
                for s in [1.0f32, -1.0] {
                    let (p, q) = an_stelle(&l, bogenmass(&l) * (0.2 + 0.6 * i as f32 / 19.0));
                    let v = if s > 0.0 { mal(q, -1.0) } else { q };
                    let (la, ti) = (150.0f32.min(0.62 * r), 175.0f32.min(0.72 * r));
                    let m = hin(p, innen(q), s * (0.5 * ti + 26.0));
                    let e = eckig(m, v, la, ti);
                    let w = d.b.anteil(&e, 12.0) - 0.001 * abstand(p, m0);
                    let frei = !l.windows(2).any(|w| kiste_stueck(m, v, 0.5 * la + 6.0, 0.5 * ti + 6.0, w[0], w[1]) <= 0.0);
                    if w > best.0 && frei {
                        best = (w, Some((e, v, p, m)));
                    }
                }
            }
            if let Some((e, v, p, m)) = best.1 {
                let v = if skalar(aussen(v), minus(p, m)) > 0.0 { v } else { mal(v, -1.0) };
                let e = if inhalt(&e) > 0.0 { e.to_vec() } else { richtig(e.to_vec()) };
                let tor = hin(m, aussen(v), 0.5 * kasten_in(&e, v).kurz.max(kasten_in(&e, v).lang).min(abstand(m, p)));
                d.platz(e, Fleck::Gut, v, GRENZE);
                d.wege.push((vec![p, mi(p, tor, 0.5), hin(tor, aussen(v), 1.0)], DORF));
            }
            d.regel = Regel { breit: (17.0, 24.0), tief: 46.0, mindest: 20.0, eck: None, ueber: 26.0 };
            d.hoefe = 0.12;
        }
        Bergdorf => {
            let g = d.b.gefaelle(m0);
            let v = if laenge(g) > 0.02 { innen(einheit(g)) } else { u };
            let l = d.achse_linie(m0, v, (0.95 * r, 0.95 * r), 2.2);
            d.weg(&l, DORF);
            let ganz = bogenmass(&l);
            for i in 0..3 {
                let (p, q) = an_stelle(&l, ganz * (0.22 + 0.28 * i as f32));
                let s = if d.rng.chance(0.5) { 1.0 } else { -1.0 };
                let lang = (0.0, z(&mut d.rng, 60.0, 0.55 * r + 50.0));
                let w = z(&mut d.rng, -0.6, 0.6);
                let l = d.achse_linie(p, gedreht(mal(innen(q), s), w), lang, 2.6);
                d.weg(&l, DORFGASSE);
            }
            d.regel = Regel { breit: (19.0, 34.0), tief: 40.0, mindest: 18.0, eck: None, ueber: 26.0 };
        }
        Kreuzdorf => {
            for (w, k) in [(0.0f32, 1.0f32), (1.57, 0.85)] {
                let v = gedreht(u, w + z(&mut d.rng, -0.25, 0.25));
                let (a, b) = (k * z(&mut d.rng, 0.6, 1.05) * r, k * z(&mut d.rng, 0.6, 1.05) * r);
                let l = d.achse_linie(m0, v, (a, b), 0.8);
                d.weg(&l, DORF);
            }
            d.regel.tief = 70.0;
        }
        Kirchdorf => {
            let ri = z(&mut d.rng, 26.0, 34.0);
            let p: Vec<P> = (0..16).map(|i| { let q = richtung(i as f32 * TAU / 16.0); hin(hin(m0, (1.0, 0.0), 1.2 * ri * q.0), (0.0, 1.0), ri * q.1 * (1.0 + 0.1 * grad(q.0, q.1, salz))) }).collect();
            d.platz(p, Fleck::Kirche, (1.0, 0.0), DORFGASSE);
            kern = Some(rund(z(&mut d.rng, 0.6, 0.86) * r, 0.28, m0));
        }
        Winzerdorf => {
            let v = gedreht(u, z(&mut d.rng, -0.3, 0.3));
            let q = d.achse_linie(m0, v, (0.9 * r, 0.9 * r), 0.9);
            let ganz = bogenmass(&q);
            d.anger(&q, 0.5 * ganz - 32.0, 0.5 * ganz + 34.0, 38.0, Fleck::Platz, DORF);
            kern = Some(rund(z(&mut d.rng, 0.5, 0.72) * r, 0.3, m0));
            d.geschlossen = true;
            d.regel = Regel { breit: (12.0, 19.0), tief: 46.0, mindest: 12.0, eck: Some((13.0, 12.0)), ueber: 26.0 };
        }
        Weiler => {
            let v = gedreht(u, z(&mut d.rng, -0.4, 0.4));
            let lang = (z(&mut d.rng, 40.0, 80.0), z(&mut d.rng, 40.0, 80.0));
            let l = d.achse_linie(m0, v, lang, 2.0);
            d.weg(&l, DORFGASSE);
            if d.rng.chance(0.6) {
                let (p, q) = an_stelle(&l, 0.5 * bogenmass(&l));
                let lang = (0.0, z(&mut d.rng, 40.0, 75.0));
                let l = d.achse_linie(p, innen(q), lang, 1.5);
                d.weg(&l, DORFGASSE);
            }
            d.regel = Regel { breit: (28.0, 42.0), tief: 58.0, mindest: 26.0, eck: None, ueber: 26.0 };
        }
        Muehlenweiler => {
            let l = d.achse_linie(m0, u, (50.0, 60.0), 1.5);
            d.weg(&l, DORFGASSE);
            d.regel = Regel { breit: (26.0, 40.0), tief: 50.0, mindest: 22.0, eck: None, ueber: 26.0 };
        }
        Gutshof => {
            let mut best = (0.85f32, None);
            for i in 0..24 {
                let v = richtung(i as f32 * TAU / 24.0);
                let e = eckig(m0, v, 130.0, 160.0);
                let w = d.b.anteil(&e, 10.0) + 0.02 * skalar(aussen(v), u);
                if w > best.0 {
                    best = (w, Some((e, v)));
                }
            }
            if let Some((e, v)) = best.1 {
                let tor = hin(m0, aussen(v), 80.0);
                d.platz(e.to_vec(), Fleck::Gut, v, GRENZE);
                // (its lane along the front, the roads come to that)
                let q = hin(tor, aussen(v), 9.0);
                let l = [hin(q, v, -44.0), q, hin(q, v, 44.0)];
                d.wege.push((vec![hin(tor, aussen(v), 0.5), q], DORFGASSE));
                d.wege.push((l.to_vec(), DORFGASSE));
                d.suche.merken(&l);
            } else {
                let l = d.achse_linie(m0, u, (60.0, 60.0), 1.0);
                d.weg(&l, DORFGASSE);
            }
            d.regel = Regel { breit: (18.0, 26.0), tief: 40.0, mindest: 20.0, eck: None, ueber: 26.0 };
        }
        Einzelhoefe => {
            let l = d.achse_linie(m0, u, (0.8 * r, 0.8 * r), 1.2);
            d.weg(&l, DORFGASSE);
            d.regel = Regel { breit: (44.0, 66.0), tief: 64.0, mindest: 34.0, eck: None, ueber: 26.0 };
        }
        _ => {
            // a heap: a small place where the roads meet, lanes any way
            let (lang, breit) = (z(&mut d.rng, 46.0, 68.0), z(&mut d.rng, 38.0, 50.0));
            let v = gedreht(u, z(&mut d.rng, -0.5, 0.5));
            let mut p = eckig(m0, v, lang, breit).to_vec();
            for e in &mut p {
                *e = (e.0 + z(&mut d.rng, -6.0, 6.0), e.1 + z(&mut d.rng, -6.0, 6.0));
            }
            let f = if d.rng.chance(0.4) { Fleck::Anger } else { Fleck::Platz };
            d.platz(p, f, v, DORF);
            kern = Some(rund(z(&mut d.rng, 0.62, 0.92) * r, 0.36, m0));
        }
    }
    // (from there on the roads are the region's again)
    let bis = weit.min(0.86 * d.a.radius);
    d.rand = rund(bis, 0.0, (0.0, 0.0));
    if let Some(mut k) = kern {
        // (inside the edge of the place, and dry)
        for q in &mut k {
            let r = minus(*q, m0);
            let mut t = 1.0;
            while t > 0.3 && !(d.gut(hin(m0, r, t), 6.0) && laenge(hin(m0, r, t)) < 0.86 * d.a.radius) {
                t -= 0.06;
            }
            *q = hin(m0, r, t);
        }
        glaetten(&mut k, 2, true);
        d.flecken.push((richtig(k.clone()), Fleck::Kern, u));
        d.rand = richtig(k);
    }
}

pub fn planen(a: &Auftrag) -> Bestand {
    let mut rng = Rng::new(a.seed ^ 0xD0_4F00_0000_0003);
    let boden = Boden::neu(a, 1.02 * a.radius, 6.0);
    let typ = a.typ.filter(|t| Ortstyp::DOERFER.contains(t) || Ortstyp::WEILER.contains(t)).unwrap_or_else(|| dorftyp(a, &boden, &mut rng));
    let mut c = Charakter::neu(a, &boden, &mut rng);
    c.typ = typ;
    c.gross = false;
    c.gruen = 0.3;
    let weiler = a.art == OrtArt::Weiler;
    let mut e: Vec<(P, Klasse, P)> = a.einfahrten.iter().enumerate().map(|(i, e)| (e.0, e.1, a.einwaerts.get(i).copied().unwrap_or(mal(einheit(e.0), -1.0)))).collect();
    if e.is_empty() {
        let w = rng.range_f32(0.0, TAU);
        e.push((mal(richtung(w), 0.97 * a.radius), Klasse::Weg, mal(richtung(w), -1.0)));
    }
    e.sort_by(|a, b| a.1.cmp(&b.1).then(laenge(a.0).total_cmp(&laenge(b.0))));
    let mut achse = einheit(mal(e[0].0, -1.0));
    if e.len() > 1 {
        let (mut best, p) = (f32::MAX, e[0].0);
        for q in &e[1..] {
            let w = skalar(einheit(p), einheit(q.0));
            if w < best {
                best = w;
                achse = einheit(minus(q.0, p));
            }
        }
    }
    let form = hofform(&c, &mut rng);
    let suche = Suche::neu(&boden, 1.01 * a.radius, a.bahn, c.salz ^ 1, 0.8);
    let r = a.radius * rng.range_f32(0.62, 0.8);
    let hoefe = rng.range_f32(0.35, 0.75);
    let mut d = Dorf { a, b: &boden, c, rng, r, wege: Vec::new(), suche, flecken: Vec::new(), rand: Vec::new(), achse, regel: Regel { breit: (24.0, 38.0), tief: 64.0, mindest: 22.0, eck: None, ueber: 26.0 }, hoefe, form, geschlossen: false };
    anlage(&mut d, typ);
    for (i, (p, k, r)) in e.iter().enumerate() {
        // (a federal road goes through the village as wide as it comes)
        d.hinein(*p, *r, if weiler || (*k > Klasse::Neben && i > 0) { DORFGASSE } else if *k <= Klasse::Haupt { HAUPT } else { DORF });
    }
    if !weiler {
        neubau(&mut d);
    }
    // ---- one graph, its faces
    let ein = |p: P| e.iter().any(|q| abstand(q.0, p) < 1.5);
    let alt = |_: P| false;
    let wasser = |p: P| boden.wasser(p);
    let mut ordner = Ordner { netz: Netz::neu(1.05 * a.radius), alt: &alt, wasser: &wasser };
    // (a green's, a square's edge, a small bridge lie where they are; then the village's own street, then the others)
    let geschlossen = |l: &[P]| abstand2(l[0], l[l.len() - 1]) < 0.01;
    for (l, t) in d.wege.iter().filter(|w| w.1 >= KEINE || geschlossen(&w.0)) {
        ordner.fest(l, *t);
    }
    for gross in [true, false] {
        for (l, t) in d.wege.iter().filter(|w| w.1 < KEINE && !geschlossen(&w.0) && (w.1 <= HAUPT || w.1 == DORF) == gross) {
            ordner.strasse(l, *t, [true, true]);
        }
    }
    ordner.fest(&zu(&d.rand), RAND);
    ordner.zusammenfuehren(DORFGASSE, 260.0, &|p, q| {
        let l = abstand(p, q);
        let n = (l / 6.0) as i32 + 1;
        let nass = (1..n).filter(|i| boden.wasser(mi(p, q, *i as f32 / n as f32)) < 2.0).count();
        if d.flecken.iter().any(|f| !matches!(f.1, Fleck::Kern | Fleck::Neubau) && (1..n).any(|i| drin(&f.0, mi(p, q, i as f32 / n as f32)))) { f32::MAX } else { l + 8.0 * nass as f32 }
    }, &ein);
    ordner.maschen(&|_| false);
    // ---- the railway was there first
    let strecken: Vec<super::bahnstreifen::Strecke> = a.bahn.iter().map(|l| gleichmaessig(l, 18.0)).filter(|l| l.len() > 3).map(|l| { let h = vec![super::bahnstreifen::HALB; l.len()]; super::bahnstreifen::Strecke::neu(l, [h.clone(), h]) }).collect();
    let streifen: Vec<Vec<P>> = strecken.iter().map(|s| s.l.clone()).collect();
    if !strecken.is_empty() {
        for s in &strecken {
            for l in super::bahnstreifen::raender(&s.l, &s.halb) {
                ordner.fest(&l, GLEIS);
            }
        }
        let frei = |p: P| boden.frei(p) && boden.wasser(p) > 6.0 && !d.flecken.iter().any(|f| !matches!(f.1, Fleck::Kern | Fleck::Neubau) && drin(&f.0, p));
        super::bahnstreifen::Bahn { strecken, tore: Vec::new(), gross: false, halt: None, frei: &frei }.ordnen(&mut ordner, &ein);
        ordner.netz.stutzen(&ein);
    }
    let mut netz = ordner.netz;
    kappen(&mut netz, &ein, if weiler { 24.0 } else { 40.0 }, 12.0);
    let boegen = |netz: &mut Netz, erst: bool| {
        let ein = |p: P| e.iter().find(|q| abstand(q.0, p) < 1.5).map(|q| (q.2, super::bogen::der_strasse(q.1)));
        // (a green's corner is cut off, no more)
        let frei = |p: P| boden.wasser(p) > 5.0 && !d.flecken.iter().any(|f| !matches!(f.1, Fleck::Kern | Fleck::Neubau) && drin(&f.0, p) && rand_abstand(&f.0, p) > 9.0);
        super::bogen::Bogen { ein: &ein, frei: &frei, wasser: a.wasser, bahn: a.bahn, weit: if erst { 24.0 } else { 8.0 }, platz: erst }.runden(netz);
    };
    boegen(&mut netz, true);
    netz.verbinden(GRENZE, 2.2 * a.radius, d.achse);
    let (faces, _) = netz.flaechen(true);
    let mut teiler = Teiler { boden: &boden, enden: Enden::neu(1.05 * a.radius), zuege: Vec::new(), salz: c.salz ^ 0x5EED };
    teiler.enden.vom_netz(&netz);
    let mut bloecke: Vec<(Block, Fleck, P)> = Vec::new();
    for mut f in faces {
        f.putzen();
        let m = innenpunkt(&f.p);
        if f.k.contains(&GLEIS) && streifen.iter().any(|l| an_linie(l, m).0 < super::bahnstreifen::HALB + 0.5) {
            bloecke.push((f, Fleck::Gleis, d.achse));
            continue;
        }
        let was = d.flecken.iter().find(|x| x.1 != Fleck::Kern && drin(&x.0, m)).or_else(|| d.flecken.iter().find(|x| drin(&x.0, m))).map_or((Fleck::Offen, d.achse), |x| (x.1, x.2));
        if !drin(&d.rand, m) && was.0 != Fleck::Neubau {
            continue;
        }
        match was.0 {
            Fleck::Kern => {
                let mut out = Vec::new();
                let eng = d.geschlossen;
                let m = Muster { lang: if eng { 105.0 } else { 128.0 }, kurz: if eng { 76.0 } else { 92.0 }, streu: 0.95, bogen: 0.45, skala: 90.0, flucht: 0.25, fest: None, hang: 1.0, mindest: 30.0, typ: [DORFGASSE, DORFGASSE] };
                teiler.teilen(f, &m, &gewicht, &mut d.rng, &mut out);
                bloecke.extend(out.into_iter().map(|b| (b, Fleck::Kern, was.1)));
            }
            Fleck::Neubau => {
                let mut out = Vec::new();
                let kr = d.rng.chance(0.5);
                let m = Muster { lang: 154.0, kurz: 78.0, streu: 0.5, bogen: if kr { 0.4 } else { 0.05 }, skala: 120.0, flucht: 0.4, fest: None, hang: 0.8, mindest: 30.0, typ: [WOHN, WOHN] };
                teiler.teilen(f, &m, &gewicht, &mut d.rng, &mut out);
                bloecke.extend(out.into_iter().map(|b| (b, Fleck::Neubau, was.1)));
            }
            x => bloecke.push((f, x, was.1)),
        }
    }
    for (l, t) in &teiler.zuege {
        netz.legen(l, *t);
    }
    kappen(&mut netz, &ein, if weiler { 24.0 } else { 36.0 }, 12.0);
    stichwege(&mut netz, 40.0);
    boegen(&mut netz, false);
    let land = landwege(&mut netz, &d.rand, a.einfahrten, a.einwaerts, a.wasser);
    let rng = Rng::new(d.rng.next_u64());
    let mut bau = Bau::neu(a, &boden, c, rng);
    bau.strassen_ein(&netz);
    bau.landwege_ein(land);
    bebauen(&mut bau, &d, &bloecke, weiler);
    super::strassenbild::ausstatten(&mut bau);
    freileitungen(&mut bau);
    kreuzungen(&mut bau, &d);
    umriss(&mut bau, &d);
    bau.b.typ = Some(typ);
    bau.fertig()
}

fn kreuzungen(bau: &mut Bau, d: &Dorf) {
    for g in 0..bau.b.gassen.len() {
        let l = bau.b.gassen[g].punkte.clone();
        let halb = { let g = &bau.b.gassen[g]; g.halb + g.gehweg.max(if g.halb < 2.0 { 0.62 } else { 0.42 }) };
        for t in teile_wo(&l, 1.5, &|q| (bau.a.wasser)(q.0, q.1) < 0.5) {
            let lang = bogenmass(&t);
            if lang < 0.6 {
                continue;
            }
            let s0 = an_linie(&l, t[0]).1;
            let v = super::strassenbild::hinter_das_ufer(bau, &l, halb, s0 - 2.4, s0 + lang + 2.4);
            let art = if lang < 6.0 { if bau.ja(0.3) { Brueckenart::Holz } else { Brueckenart::Platte } } else if lang < 40.0 && bau.ja(0.5) { Brueckenart::Steinbogen } else { Brueckenart::Balken };
            let halb = super::strassenbild::breiter_im_bogen(&l, &v, halb);
            super::strassenbild::neue_bruecke(bau, &l, Ortsbruecke { gasse: g as u32, linie: v, halb, art });
        }
    }
    let _ = d;
}

/// a new estate beside the old village, on a road in
fn neubau(d: &mut Dorf) {
    if !d.rng.chance(0.62) {
        return;
    }
    let r = d.a.radius;
    let mut best = (0.93f32, None);
    let linien: Vec<Vec<P>> = d.wege.iter().filter(|w| w.1 <= DORFGASSE).map(|w| w.0.clone()).collect();
    for _ in 0..160 {
        let l = &linien[(d.rng.next_u64() % linien.len() as u64) as usize];
        let ganz = bogenmass(l);
        let (p, q) = an_stelle(l, d.rng.range_f32(0.1, 0.9) * ganz);
        let s = if d.rng.chance(0.5) { 1.0f32 } else { -1.0 };
        let (la, ti) = (d.rng.range_f32(95.0, 190.0), d.rng.range_f32(75.0, 140.0));
        let ab = laenge(p) / r;
        if !(0.34..0.86).contains(&ab) {
            continue;
        }
        // (its one side is the road)
        let m = hin(p, innen(q), s * (0.5 * ti - 0.0));
        let e = eckig(m, if s > 0.0 { q } else { mal(q, -1.0) }, la, ti);
        if e.iter().any(|x| laenge(*x) > 0.93 * r) || d.flecken.iter().any(|f| e.iter().any(|x| drin(&f.0, *x)) || f.0.iter().any(|x| drin(&e, *x))) {
            continue;
        }
        let innen_e = eckig(hin(m, innen(q), s * 6.0), q, la - 10.0, ti - 14.0);
        if linien.iter().flatten().any(|x| drin(&innen_e, *x)) || linien.iter().any(|l| l.windows(2).any(|w| (0..4).any(|i| schnitt(w[0], w[1], innen_e[i], innen_e[(i + 1) % 4]).is_some()))) {
            continue;
        }
        let w = d.b.anteil(&e, 12.0) + 0.05 * ab;
        if w > best.0 {
            best = (w, Some(richtig(e.to_vec())));
        }
    }
    if let Some(e) = best.1 {
        let u = d.achse;
        d.wege.push((zu(&e), GRENZE));
        d.flecken.insert(0, (e, Fleck::Neubau, u));
    }
}

/// which plot is what, then everything on them
fn bebauen(bau: &mut Bau, d: &Dorf, bloecke: &[(Block, Fleck, P)], weiler: bool) {
    let typ = d.c.typ;
    let mut kirche_da = false;
    // ---- first what the plan has fixed
    for (b, f, u) in bloecke {
        if *f == Fleck::Gleis {
            let (bahn, unten) = (bau.a.bahn.to_vec(), bau.b.flaechen.len());
            super::werke::gleisfeld(bau, &bahn, b, unten);
            bau.gleiszaun(b, &|_| false);
            continue;
        }
        let Some(feld) = baufeld(b) else { continue };
        match f {
            Fleck::Anger => kirche_da |= anger(bau, &feld.p, *u, weiler || typ == Ortstyp::Rundling && bau.zelle_ja(1, 0.5)),
            Fleck::Kirche => {
                bau.grund(feld.p.clone(), Grund::Friedhof);
                kirche_da |= dorfkirche(bau, &feld.p, innenpunkt(&feld.p), 1.0);
                kirchhof(bau, &feld.p, 1.5);
                graeber(bau, &feld.p, 64);
                bau.baeume_in(&feld.p, 60.0, 1);
            }
            Fleck::Platz => {
                // (a green with a paved round about its well, a path across, lindens; where there is little of it all of it paved)
                let m = innenpunkt(&feld.p);
                let r = rand_abstand(&feld.p, m);
                let gross = r > 9.0;
                bau.grund(feld.p.clone(), if gross { Grund::Rasen } else { Grund::Pflaster });
                if gross {
                    let k = kasten(&feld.p);
                    let l = [hin(m, k.u, -0.5 * k.lang), m, hin(m, k.u, 0.5 * k.lang)];
                    for t in super::plan::teile_wo(&l, 1.5, &|q| drin(&feld.p, q)) {
                        super::anlagen::weg_in(bau, &t, 1.2, Belag::Kies);
                    }
                    bau.rund(m, 6.4, Grund::Pflaster);
                    let art = bau.einer(&[Baumart::Linde, Baumart::Kastanie, Baumart::Eiche]);
                    let n = (r * 0.42) as i32 + 3;
                    for i in 0..n {
                        let d = richtung((i as f32 + 0.5) * TAU / n as f32);
                        let q = hin(m, d, 0.72 * r);
                        let h = bau.z(9.0, 15.0);
                        bau.baum(q, h, art);
                        if i % 2 == 0 {
                            bau.ding(hin(m, d, 7.4), mal(d, -1.0), Dingart::Bank);
                        }
                    }
                    if r > 17.0 {
                        let q = hin(m, innen(k.u), 0.5 * r);
                        bau.ding(q, *u, Dingart::Klettergeruest);
                        bau.ding(hin(m, innen(k.u), -0.5 * r), k.u, Dingart::Picknicktisch);
                    }
                }
                let a = bau.einer(&[Dingart::Brunnen, Dingart::Denkmal, Dingart::Brunnen]);
                bau.ding(m, *u, a);
                let q = hin(m, *u, 5.5);
                let h = bau.z(12.0, 18.0);
                bau.baum(q, h, Baumart::Linde);
                bau.ding(hin(m, *u, -5.0), *u, Dingart::Bank);
            }
            Fleck::Gut => {
                let k = kasten_in(&feld.p, *u);
                let (l, t) = if skalar(k.u, *u).abs() > 0.7 { (k.lang, k.kurz) } else { (k.kurz, k.lang) };
                gut(bau, &feld.p, k.m, *u, l, t);
            }
            _ => {}
        }
    }
    // ---- the plots
    let mut p: Vec<(Parzelle, Fleck, u32)> = Vec::new();
    for (nr, (b, f, _)) in bloecke.iter().enumerate() {
        if !matches!(f, Fleck::Offen | Fleck::Kern | Fleck::Neubau) {
            continue;
        }
        let Some(feld) = baufeld(b) else { continue };
        // (narrower round the church and the green than at the ends)
        let kern = *f == Fleck::Kern || laenge(schwerpunkt(&feld.p)) < 0.4 * d.r;
        let regel = if *f == Fleck::Neubau { Regel { breit: (17.0, 24.0), tief: 38.0, mindest: 17.0, eck: None, ueber: 26.0 } } else if kern && !weiler && !matches!(typ, Ortstyp::Waldhufendorf | Ortstyp::Marschhufendorf | Ortstyp::Bergdorf) { Regel { breit: (0.70 * d.regel.breit.0, 0.78 * d.regel.breit.1), tief: 0.85 * d.regel.tief, mindest: 0.72 * d.regel.mindest, ..d.regel } } else { d.regel };
        // (a brook is no front: only the far side of the street beside it)
        let mut z = feld.parzellen(&regel, &an_strassen, &mut bau.rng);
        // (what the wide plots left free along the streets takes smaller ones)
        let klein = Regel { breit: (0.55 * regel.breit.0.max(17.0), 0.62 * regel.breit.1.max(24.0)), tief: 0.6 * regel.tief, mindest: (0.55 * regel.mindest).max(12.0), ..regel };
        for q in feld.parzellen(&klein, &an_strassen, &mut bau.rng) {
            let stellen = |e: &[P; 4]| -> Vec<P> { (0..16).map(|i| mi(mi(e[0], e[1], 0.1 + 0.8 * (i % 4) as f32 / 3.0), mi(e[3], e[2], 0.1 + 0.8 * (i % 4) as f32 / 3.0), 0.06 + 0.88 * (i / 4) as f32 / 3.0)).collect() };
            if !z.iter().any(|a| stellen(&q.e).iter().any(|p| drin(&a.e, *p)) || stellen(&a.e).iter().any(|p| drin(&q.e, *p))) {
                z.push(q);
            }
        }
        if *f == Fleck::Kern {
            // (yards where it is built up closely, else what grows there)
            let voll = z.iter().map(|q| q.breit * q.tief).sum::<f32>() / inhalt(&feld.p).max(1.0);
            bau.grund(feld.p.clone(), if d.geschlossen && voll > 0.45 { Grund::Garten } else { Grund::Wiese });
        }
        for z in z {
            // (as deep as it is dry)
            let nass = |t: f32| [(z.e[0], z.e[3]), (z.e[1], z.e[2]), (z.vorn(), mi(z.e[3], z.e[2], 0.5))].iter().any(|q| bau.boden.wasser(mi(q.0, q.1, t)) < 5.0);
            let trocken = (0..=20).take_while(|i| !nass(*i as f32 / 20.0)).count() as f32 / 20.0 * z.tief;
            let z = if trocken < z.tief { kurz(&z, trocken) } else { z };
            if z.tief < 0.5 * regel.mindest || !bau.boden.frei(z.ort(0.0, 9.0)) || laenge(z.vorn()) > 0.95 * d.a.radius || laenge(z.mitte()) > 1.04 * d.a.radius {
                continue;
            }
            p.push((z, *f, nr as u32));
        }
    }
    // (from the middle outwards)
    p.sort_by(|a, b| laenge(a.0.vorn()).total_cmp(&laenge(b.0.vorn())));
    let mut frei = vec![true; p.len()];
    let gross = |i: usize, p: &[(Parzelle, Fleck, u32)], b: f32, t: f32| p[i].0.breit >= b && p[i].0.tief >= t && p[i].1 != Fleck::Neubau;
    // ---- the church on a wide plot near the middle, the inn, the shop, the school, the engine house
    if !weiler && !kirche_da {
        for i in 0..p.len() {
            if gross(i, &p, 19.0, 30.0) && laenge(p[i].0.vorn()) < 0.7 * d.r {
                let q = p[i].0.e.to_vec();
                let s = bau.z(0.72, 1.0);
                if dorfkirche(bau, &q, innenpunkt(&q), s) {
                    let n = bau.b.flaechen.len();
                    bau.grund(q.clone(), Grund::Friedhof);
                    bau.b.flaechen.swap(n.saturating_sub(1), n);
                    graeber(bau, &q, 56);
                    kirchhof(bau, &q, 1.4);
                    bau.baeume_in(&q, 50.0, 1);
                    frei[i] = false;
                    break;
                }
            }
        }
    }
    let wuensche: &[(Hausart, f32)] = if weiler { &[(Hausart::Kapelle, 0.3)] } else { &[(Hausart::Gasthof, 1.0), (Hausart::Laden, 0.75), (Hausart::Feuerwehr, 0.8), (Hausart::Schule, 0.45), (Hausart::Gasthof, 0.3), (Hausart::Werkstatt, 0.5), (Hausart::Post, 0.2)] };
    for (art, w) in wuensche {
        if !bau.ja(*w) {
            continue;
        }
        for i in 0..p.len() {
            if frei[i] && gross(i, &p, 11.0, 15.0) && (*art != Hausart::Feuerwehr || i > 3) && oeffentlich(bau, &p[i].0, *art) {
                frei[i] = false;
                break;
            }
        }
    }
    // ---- farms and houses
    let zahl = p.len();
    let mut reihen: Vec<(u32, u16, u32)> = Vec::new();
    for i in 0..zahl {
        if !frei[i] {
            continue;
        }
        let (z, f, block) = p[i];
        let weit = laenge(z.vorn()) / d.r.max(1.0);
        if f == Fleck::Neubau {
            let zeit = if bau.zelle_ja(7, 0.5) { 7 } else { 9 };
            if !bau.ja(0.05) {
                dorfhaus(bau, &z, zeit);
            }
            continue;
        }
        if typ == Ortstyp::Winzerdorf && f == Fleck::Kern {
            let r = reihen.iter().find(|r| r.0 == block && r.1 == z.seite).map(|r| r.2);
            let r = r.unwrap_or_else(|| { let n = bau.neue_reihe(); reihen.push((block, z.seite, n)); n });
            if winzerhof(bau, &z, r) {
                continue;
            }
        }
        let leer = match typ { Ortstyp::Einzelhoefe => 0.5, Ortstyp::Waldhufendorf | Ortstyp::Reihendorf => 0.12, Ortstyp::Bergdorf => 0.16, _ => 0.02 + 0.13 * weit };
        if bau.ja(leer) {
            hinterland(bau, &z, 1.0);
            continue;
        }
        let hof = z.breit > 21.0 && z.tief > 30.0 && bau.ja(if weiler { 0.88 } else { d.hoefe * (1.25 - 0.5 * weit) });
        if hof {
            let form = if bau.ja(0.68) { d.form } else { hofform(&d.c, &mut bau.rng) };
            let vor = if matches!(typ, Ortstyp::Waldhufendorf | Ortstyp::Marschhufendorf | Ortstyp::Einzelhoefe) { bau.z(6.0, 16.0) } else { bau.z(0.4, 4.0) };
            if bauernhof(bau, &z, form, vor) || bauernhof(bau, &z, Hofform::Haken, vor) || bauernhof(bau, &z, Hofform::Einhaus, 1.0) {
                if matches!(typ, Ortstyp::Waldhufendorf | Ortstyp::Marschhufendorf) && z.tief > 90.0 {
                    let a = if typ == Ortstyp::Waldhufendorf { Zaunart::Hecke } else { Zaunart::Weidezaun };
                    bau.zaun(vec![mi(z.e[1], z.e[2], 0.4), z.e[2]], a, 1.5);
                }
                continue;
            }
        }
        // (a wide plot carries two houses)
        let zeit = if bau.ja(0.62 - 0.35 * weit) { 1 } else { bau.einer(&[2u8, 5, 5, 7, 7, 9]) };
        if z.breit > 32.0 {
            for h in geteilt(&z) {
                let zt = if bau.ja(0.5) { zeit } else { bau.einer(&[1u8, 5, 7]) };
                dorfhaus(bau, &kurz(&h, 46.0), zt);
            }
            if z.tief > 60.0 {
                hinterland(bau, &z, 48.0);
            }
            continue;
        }
        if dorfhaus(bau, &kurz(&z, 50.0), zeit) && z.tief > 62.0 {
            hinterland(bau, &z, 52.0);
        }
    }
    // ---- between and behind them, as far as people go from their doors
    let haeuser: Vec<P> = bau.b.haeuser.iter().map(|h| (h.x, h.z)).collect();
    for (nr, (b, f, u)) in bloecke.iter().enumerate() {
        if !matches!(f, Fleck::Offen | Fleck::Kern) {
            continue;
        }
        let Some(feld) = baufeld(b) else { continue };
        let nahe: Vec<P> = haeuser.iter().copied().filter(|h| drin(&feld.p, *h)).collect();
        if nahe.is_empty() {
            continue;
        }
        let mut raum = super::hofraum::Raum::bei(bau, &feld.p, *u, 2.0, 2.5, 1.2, Some((&nahe, if weiler { 38.0 } else { 52.0 })));
        for (z, _, _) in p.iter().filter(|p| p.2 == nr as u32) {
            raum.nimm_vieleck(&Bau::stueck_von(z, 0.0, z.tief, -0.8));
        }
        super::hofraum::dorfgruen(bau, &feld.p, &mut raum);
    }
    if weiler {
        if typ == Ortstyp::Muehlenweiler {
            muehle_am_bach(bau, (0.0, 0.0), 0.9 * d.a.radius);
        }
        return;
    }
    // ---- outside: sports, a graveyard, a farm of today, a hall for machines
    let c = bau.c;
    let r = d.a.radius;
    let wege: Vec<Vec<P>> = bau.b.gassen.iter().zip(&bau.gassen_typ).filter(|g| *g.1 <= DORFGASSE).map(|g| g.0.punkte.clone()).chain(bau.b.landwege.iter().map(|l| l.0.clone())).filter(|l| bogenmass(l) > 60.0).collect();
    if wege.is_empty() {
        return;
    }
    for (was, w, la, ti) in [(0u8, 0.62f32, 116.0f32, 84.0f32), (1, 0.4, 62.0, 48.0), (2, 0.5, 92.0, 74.0), (3, 0.35, 52.0, 44.0), (4, 0.14, 60.0, 50.0), (5, if bau.zelle_ja(22, 0.12) || d.c.typ == Ortstyp::Fischerdorf { 0.8 } else { 0.0 }, 96.0, 66.0)] {
        if !bau.ja(w) {
            continue;
        }
        let mut best = (f32::MIN, None);
        for _ in 0..70 {
            let l = &wege[bau.wurf(wege.len() as u32) as usize];
            let (p, q) = an_stelle(l, bau.z(0.05, 0.95) * bogenmass(l));
            let s = if bau.ja(0.5) { 1.0f32 } else { -1.0 };
            let u = if s > 0.0 { q } else { mal(q, -1.0) };
            let m = hin(p, innen(q), s * (0.5 * ti + 7.0));
            let e = eckig(m, u, la, ti);
            if e.iter().any(|x| laenge(*x) > 0.97 * r || !bau.boden.frei(*x) || bau.boden.wasser(*x) < 8.0) || !bau.platz(&super::bau::Kiste { m, u, a: 0.5 * la, b: 0.5 * ti, reihe: 0 }, 1.0, 2.0) {
                continue;
            }
            if bau.b.flaechen.iter().any(|f| f.ecken.len() < 40 && !matches!(f.art, Grund::Wiese | Grund::Obst) && (f.ecken.iter().any(|x| drin(&e, *x)) || e.iter().any(|x| drin(&f.ecken, *x)))) {
                continue;
            }
            let w = -(laenge(m) - 0.62 * r).abs();
            if w > best.0 {
                best = (w, Some((e, m, u, p)));
            }
        }
        let Some((e, m, u, _)) = best.1 else { continue };
        let e = richtig(e.to_vec());
        let h = aussen(u);
        match was {
            0 => { spielwiese(bau, &e, h, u) }
            1 => { bau.grund(e.clone(), Grund::Friedhof); graeber(bau, &e, 150); bau.zaun(zu(&e), Zaunart::Hecke, 1.5); bau.baeume_in(&e, 50.0, 1); let mut x = kirche(&c, &mut bau.rng, m, h, 0.5, 0); x.t.truncate(1); anlagen::mittig(&mut x, m); bau.stelle(&e, Hausart::Kapelle, &x, 0, 0.5, 0.5); }
            2 => aussiedlerhof(bau, &e, hin(m, h, 0.5 * ti), h, la, ti),
            4 => anlagen::gaertnerei(bau, &e, m, h, la, ti),
            5 => anlagen::campingplatz(bau, &e, m, h, la, ti),
            _ => { bau.grund(e.clone(), Grund::Wiese); let hof = eckig(m, u, 0.86 * la, 0.84 * ti).to_vec(); bau.grund(hof.clone(), Grund::Kies); let x = gewerbehalle(&mut bau.rng, hin(m, h, 0.5 * ti - 7.0), h, 0.7 * la, 0.6 * ti); bau.stelle(&e, Hausart::Werkstatt, &x, 0, 1.0, 1.0); let g = bau.einer(&[super::betrieb::Gewerk::Landwirt, super::betrieb::Gewerk::Handwerk, super::betrieb::Gewerk::Bauhof]); super::betrieb::hof(bau, &hof, u, g); }
        }
    }
    // (name boards where the roads come in)
    for (p, _) in d.a.einfahrten {
        let q = mal(*p, 0.86);
        bau.ding(hin(q, innen(einheit(q)), 5.4), einheit(q), Dingart::Ortsschild);
    }
    let _ = kreuz;
}

fn kurz(z: &Parzelle, t: f32) -> Parzelle {
    let f = (t / z.tief.max(1.0)).min(1.0);
    Parzelle { e: [z.e[0], z.e[1], mi(z.e[1], z.e[2], f), mi(z.e[0], z.e[3], f)], tief: z.tief * f, ..*z }
}

fn geteilt(z: &Parzelle) -> [Parzelle; 2] {
    let (v, h) = (mi(z.e[0], z.e[1], 0.5), mi(z.e[3], z.e[2], 0.5));
    [Parzelle { e: [z.e[0], v, h, z.e[3]], breit: 0.5 * z.breit, ..*z }, Parzelle { e: [v, z.e[1], z.e[2], h], breit: 0.5 * z.breit, ..*z }]
}

fn dorfkirche(bau: &mut Bau, p: &[P], m: P, gross: f32) -> bool {
    let c = bau.c;
    let samen = bau.rng.next_u64();
    let schief = bau.z(-0.3, 0.3);
    let k = kasten(p);
    for g in [1.0f32, 0.88, 0.76, 0.66] {
        for w in [gedreht((-1.0, 0.0), schief), k.u, mal(k.u, -1.0), innen(k.u), aussen(k.u)] {
            if w.0 > 0.5 {
                continue;
            }
            let mut x = kirche(&c, &mut Rng::new(samen), m, w, g * gross, 0);
            for v in [(0.0f32, 0.0f32), (0.14, 0.0), (-0.14, 0.0), (0.0, 0.16), (0.0, -0.16)] {
                anlagen::mittig(&mut x, hin(hin(m, k.u, v.0 * k.lang), innen(k.u), v.1 * k.kurz));
                let reihe = bau.neue_reihe();
                if bau.stelle(p, Hausart::Kirche, &x, reihe, 0.6, 1.0) {
                    return true;
                }
            }
        }
    }
    false
}

/// the wall round a churchyard, a gate in it before the church's door, a path from one to the other (the church: the last house that was set)
fn kirchhof(bau: &mut Bau, p: &[P], hoch: f32) {
    let ring = zu(p);
    let tuer = bau.b.haeuser.last().filter(|h| h.art == Hausart::Kirche).and_then(|h| bau.b.teile(h).iter().rfind(|t| t.hat(merkmal::TUER)).copied()).map(|t| (t.ecke(0.0, 1.0), t.hin));
    let Some((t, h)) = tuer else {
        bau.zaun(ring, Zaunart::Bruchsteinmauer, hoch);
        return;
    };
    let ganz = bogenmass(&ring);
    let (tor, _) = an_stelle(&ring, an_linie(&ring, hin(t, h, 10.0)).1.clamp(2.0, (ganz - 2.0).max(2.0)));
    for l in teile_wo(&ring, 1.0, &|q| abstand(q, tor) > 1.35) {
        bau.zaun(duenn(&l, 0.1), Zaunart::Bruchsteinmauer, hoch);
    }
    if abstand(t, tor) > 3.0 {
        let d = einheit(minus(tor, t));
        // (out of the door first, then to the gate)
        let vor = hin(t, h, 2.2);
        anlagen::weg_in(bau, &if skalar(d, h) > 0.93 { vec![t, tor] } else { vec![t, vor, tor] }, 1.3, Belag::Kies);
    }
}

fn graeber(bau: &mut Bau, p: &[P], zahl: usize) {
    let k = kasten(p);
    let v = innen(k.u);
    let mut n = 0;
    let mut y = -0.5 * k.kurz + 3.5;
    while y < 0.5 * k.kurz && n < zahl {
        let mut x = -0.5 * k.lang + 3.0;
        while x < 0.5 * k.lang && n < zahl {
            let q = hin(hin(k.m, k.u, x), v, y);
            if drin(p, q) && rand_abstand(p, q) > 2.4 && bau.ja(0.8) && !bau.im_haus(q, 1.5) && bau.ding(q, v, Dingart::Grabstein) {
                n += 1;
            }
            x += 2.5;
        }
        y += 3.6;
    }
}

/// the green: grass, old limes, a pond, sometimes the church -> does it stand here
fn anger(bau: &mut Bau, p: &[P], u: P, ohne: bool) -> bool {
    bau.grund(p.to_vec(), Grund::Rasen);
    let k = kasten(p);
    let mut da = false;
    let mitte = innenpunkt(p);
    if !ohne && k.kurz > 26.0 && bau.ja(0.7) {
        let g = (k.kurz / 40.0).clamp(0.62, 0.95);
        da = dorfkirche(bau, p, mitte, g);
        if da {
            graeber(bau, p, 14);
        }
    }
    let s = if bau.ja(0.5) { 0.27f32 } else { -0.27 };
    let t = hin(k.m, k.u, s * k.lang);
    let r = (0.24 * k.kurz).clamp(4.0, 14.0);
    if bau.ja(0.75) && drin(p, t) && rand_abstand(p, t) > r + 1.0 && !bau.im_haus(t, 1.3 * r) {
        let teich: Vec<P> = (0..12).map(|i| { let d = richtung(i as f32 * TAU / 12.0); hin(hin(t, k.u, 1.4 * r * d.0), innen(k.u), 0.95 * r * d.1) }).collect();
        if teich.iter().all(|q| drin(p, *q)) {
            bau.grund(teich, Grund::Teich);
            bau.belegen(super::bau::Kiste { m: t, u: k.u, a: 1.4 * r, b: r, reihe: 0 });
        }
    }
    let art = bau.einer(&[Baumart::Linde, Baumart::Eiche, Baumart::Kastanie, Baumart::Linde]);
    if let Some(q) = gleich_einruecken(p, 3.0) {
        let l = gleichmaessig(&zu(&q), 12.0);
        for e in l {
            if bau.ja(0.62) {
                let h = baumhoehe(&mut bau.rng, art);
                bau.baum(e, h, art);
            }
        }
    }
    let a = bau.einer(&[Dingart::Denkmal, Dingart::Brunnen, Dingart::Wegkreuz]);
    bau.ding(hin(k.m, k.u, -0.5 * s * k.lang), u, a);
    bau.ding(hin(k.m, k.u, -0.7 * s * k.lang), u, Dingart::Bank);
    da
}

/// a house for all: the inn, the shop, the school, the engine house, the smithy
fn oeffentlich(bau: &mut Bau, z: &Parzelle, art: Hausart) -> bool {
    let c = bau.c;
    let mut k = alt(&c, &mut bau.rng);
    let eng = z.breit_in(10.0).min(z.breit) - 2.0;
    let vor = bau.z(2.0, 6.0).min(0.2 * z.tief);
    let mut x = Riss::neu(z.haus_ort(0.0, vor, 11.0), z.hin, k);
    match art {
        Hausart::Gasthof => {
            let b = eng.min(bau.z(16.0, 24.0));
            x.fluegel((-0.5 * b, 0.5 * b), (0.0, 10.5), 2).merkmale |= merkmal::TUER | merkmal::GAUBEN;
            if z.tief > vor + 26.0 {
                x.mit((-0.5 * b, -0.5 * b + 8.5), (10.3, 22.0), 1, false).merkmale = merkmal::TUER;
            }
        }
        Hausart::Feuerwehr => {
            k.dach = Dachform::Sattel;
            k.hoch = 4.2;
            k.merkmale = merkmal::TORE;
            x.k = k;
            x.fluegel((-0.5 * eng.min(13.0), 0.5 * eng.min(13.0)), (0.0, 10.0), 1);
            x.turm(0.5 * eng.min(13.0) - 1.6, 8.2, 3.2, 12.0, Dachform::Zelt, 2.6, false).merkmale = merkmal::FENSTERLOS;
        }
        Hausart::Schule => {
            k.hoch = 3.6;
            x.k = k;
            let b = eng.min(21.0);
            x.fluegel((-0.5 * b, 0.5 * b), (0.0, 11.0), 2).merkmale |= merkmal::TUER | merkmal::UHR;
        }
        Hausart::Kapelle => {
            k.dach = Dachform::Sattel;
            k.hoch = 5.0;
            k.steil = 1.3;
            x.k = k;
            x.mit((-3.2, 3.2), (0.0, 9.5), 1, false).merkmale = merkmal::TUER | merkmal::KREUZ;
            x.aufsatz((-0.9, 0.9), (0.6, 2.4), 8.2, 2.4, Dachform::Zelt, 2.6);
        }
        _ => {
            let b = eng.min(bau.z(10.0, 16.0));
            x.fluegel((-0.5 * b, 0.5 * b), (0.0, 10.0), if art == Hausart::Werkstatt { 1 } else { 2 }).merkmale |= merkmal::TUER | if art == Hausart::Werkstatt { merkmal::TORE } else { merkmal::LADEN };
        }
    }
    let reihe = bau.neue_reihe();
    bau.grund(z.e.to_vec(), Grund::Garten);
    if !bau.stelle(&z.e, art, &x, reihe, 0.4, 1.0) && !bau.stelle(&z.e, art, &Riss { t: x.t[..1].to_vec(), ..Riss::neu(x.o, x.hin, x.k) }, reihe, 0.3, 0.8) {
        return false;
    }
    if matches!(art, Hausart::Gasthof | Hausart::Feuerwehr | Hausart::Laden) {
        bau.grund(flecken(z, -0.48 * eng, 0.48 * eng, 0.0, vor), Grund::Pflaster);
        if art == Hausart::Gasthof && vor > 3.0 {
            for i in 0..3 {
                bau.ding(z.ort((i as f32 - 1.0) * 3.4, 0.5 * vor), z.hin, Dingart::Sonnenschirm);
            }
        }
    }
    bau.baeume_in(&z.e, 60.0, 0);
    true
}

/// a mill on the nearest brook: the house at the bank, its wheel in the water
pub fn muehle_am_bach(bau: &mut Bau, m: P, weit: f32) -> bool {
    let c = bau.c;
    let mut best = (f32::MAX, None);
    for l in bau.boden.ufer(4.5) {
        for w in gleichmaessig(&l, 8.0).windows(2) {
            let p = mi(w[0], w[1], 0.5);
            if abstand(p, m) < weit {
                let d = einheit(minus(w[1], w[0]));
                let n = if bau.boden.wasser(hin(p, innen(d), 4.0)) > bau.boden.wasser(hin(p, innen(d), -4.0)) { innen(d) } else { aussen(d) };
                let wert = abstand(p, m) + if bau.boden.wasser(hin(p, n, 16.0)) < 14.0 { 200.0 } else { 0.0 };
                if wert < best.0 {
                    best = (wert, Some((p, n)));
                }
            }
        }
    }
    let Some((p, n)) = best.1 else { return false };
    let mut k = alt(&c, &mut bau.rng);
    k.dach = Dachform::Sattel;
    let hang = bau.hang;
    bau.hang = true;
    let mut x = Riss::neu(hin(p, n, 10.5), n, k);
    x.fluegel((-7.5, 7.5), (0.0, 10.0), 3).merkmale |= merkmal::TUER;
    x.mit((7.3, 15.0), (1.0, 9.0), 1, true).merkmale = merkmal::TORE;
    let reihe = bau.neue_reihe();
    let da = bau.haus(Hausart::Wassermuehle, &x.t, reihe, 0.3, 1.0);
    if da {
        // (the wheel: a narrow wing over the water, no ground of its own)
        let q = x.aufsatz((-3.4, 3.4), (10.4, 11.8), 0.6, 5.6, Dachform::Flach, 0.0);
        q.fassade = Fassade::Holz;
        q.merkmale = merkmal::FENSTERLOS;
        let t = *q;
        let h = bau.b.haeuser.len() - 1;
        bau.b.trakte.push(t);
        bau.b.haeuser[h].zahl += 1;
        let hof = eckig(x.ort(2.0, -8.0), x.u(), 26.0, 14.0);
        bau.grund(hof.to_vec(), Grund::Kies);
        bau.ding(x.ort(8.0, -6.0), n, Dingart::Anhaenger);
    }
    bau.hang = hang;
    da
}

/// the built up ground's edge: as far as plots and grounds reach in each direction
/// wires on poles along one side of the village's streets
fn freileitungen(bau: &mut Bau) {
    if !bau.zelle_ja(21, 0.7) {
        return;
    }
    for g in 0..bau.b.gassen.len() {
        let (typ, w) = (bau.gassen_typ[g], &bau.b.gassen[g]);
        let l = w.punkte.clone();
        if !matches!(typ, HAUPT | DORF | DORFGASSE) || bogenmass(&l) < 60.0 || abstand2(l[0], l[l.len() - 1]) < 1.0 {
            continue;
        }
        let ab = w.halb + w.gehweg + 0.75;
        let s = if bau.ja(0.5) { 1.0f32 } else { -1.0 };
        let l = daneben(&gleichmaessig(&l, 9.0), s * ab);
        for t in super::plan::teile_wo(&l, 3.0, &|p| !bau.im_haus(p, 1.1) && (bau.a.wasser)(p.0, p.1) > 1.0 && bau.zur_strasse_ohne(p, g) > 1.0) {
            if bogenmass(&t) > 30.0 {
                bau.zaun(duenn(&t, 0.3), Zaunart::Freileitung, 7.4);
            }
        }
    }
}

fn umriss(bau: &mut Bau, d: &Dorf) {
    const N: usize = 56;
    let mut r = [0.0f32; N];
    let mut hin_z = |p: P| {
        let w = crate::math::atan2(p.1, p.0) / TAU * N as f32;
        let i = crate::noise::floor_i(w + 0.5).rem_euclid(N as i32) as usize;
        r[i] = r[i].max(laenge(p));
    };
    for f in &bau.b.flaechen {
        let l = gleichmaessig(&zu(&f.ecken), 7.0);
        for q in l {
            hin_z(q);
        }
    }
    for h in &bau.b.haeuser {
        hin_z((h.x, h.z));
    }
    for i in 0..N {
        if r[i] < 20.0 {
            r[i] = 0.5 * (r[(i + 1) % N] + r[(i + N - 1) % N]).max(24.0);
        }
    }
    // (a field's edge runs past the plots, not into every gap between two: no ray much shorter than its neighbours, then round)
    let steil = 0.55 * TAU / N as f32;
    for _ in 0..2 {
        for i in (0..2 * N).chain((0..2 * N).rev()) {
            let (a, b) = (r[(i + N - 1) % N], r[(i + 1) % N]);
            r[i % N] = r[i % N].max(a * (1.0 - steil)).max(b * (1.0 - steil));
        }
    }
    let da = r;
    for _ in 0..3 {
        let alt = r;
        for i in 0..N {
            r[i] = (0.25 * alt[(i + N - 1) % N] + 0.5 * alt[i] + 0.25 * alt[(i + 1) % N]).max(da[i]);
        }
    }
    bau.b.umriss = richtig((0..N).map(|i| mal(richtung(i as f32 * TAU / N as f32), (r[i] + 3.0).min(0.96 * d.a.radius))).collect());
}

/// the villages whose outline runs in teeth: a corner of more than 50 degrees to one side, one as sharp to the other right behind it (wege::pruefen)
pub fn zacken(orte: &[crate::orte::Ort]) -> Vec<(P, f32)> {
    let mut v = Vec::new();
    for o in orte.iter().filter(|o| matches!(o.art, OrtArt::Dorf | OrtArt::Weiler) && o.bestand.umriss.len() > 4) {
        let p = &o.bestand.umriss;
        let n = p.len();
        let knick = |i: usize| { let (a, b) = (einheit(minus(p[i % n], p[(i + n - 1) % n])), einheit(minus(p[(i + 1) % n], p[i % n]))); crate::math::atan2(kreuz(a, b), skalar(a, b)) };
        let zahl = (0..n).filter(|&i| { let (a, b) = (knick(i), knick(i + 1)); a * b < 0.0 && a.abs().min(b.abs()) > 0.87 }).count();
        if zahl > 0 {
            v.push(((o.x, o.z), zahl as f32));
        }
    }
    v
}

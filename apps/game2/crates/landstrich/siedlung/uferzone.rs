//! The strip between a town's last street and its water: quays with cranes at a port, a paved promenade behind a wall in the old town, meadows with a
//! path, willows, jetties and a kiosk farther out.  Each town has a way of its own, each stretch of its bank a turn of it.
//!
//! `plan.ufer` are the lines that run along the shore (Plan::ufer_ab from it); from each of their points one looks to the water: how far it is, from
//! where on it is nobody's.  All is laid out in that frame: how far along, how far from the water.

use super::bau::Bau;
use super::geo::*;
use super::haus::{farbe, Kleid, Riss};
use super::plan::Plan;
use crate::typen::*;
use alloc::vec;
use alloc::vec::Vec;

/// a port's quay: the middle of the block's side to the water, outwards from it, how long it is (Bau::kaien)
#[derive(Clone, Copy, Debug)]
pub struct Kaiseite {
    pub o: P,
    pub h: P,
    pub lang: f32,
}

/// a place of the line along the shore
#[derive(Clone, Copy, Debug)]
struct Stelle {
    p: P,
    /// to the water
    n: P,
    /// how far the water's edge is from p, from where on nothing lies before it
    w: f32,
    ab: f32,
}

impl Stelle {
    /// so far from the water's edge
    fn am(&self, vom_wasser: f32) -> P {
        hin(self.p, self.n, self.w - vom_wasser)
    }

    fn breit(&self) -> f32 {
        self.w - self.ab
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Art {
    /// a port: concrete up to the wall, cranes on rails, goods
    Hafen,
    /// a wall with a railing, a paved walk under limes
    Promenade,
    /// an old quay: cobbles, bollards, boats
    Kai,
    /// lawns, a path, willows, benches, jetties
    Wiese,
    /// outside of the town: reeds and willows
    Natur,
}

fn band(l: &[Stelle], a: f32, b: f32) -> Vec<P> {
    richtig(l.iter().map(|s| s.am(a.min(s.w))).chain(l.iter().rev().map(|s| s.am(b.min(s.breit().max(a + 0.2))))).collect())
}

/// a band as pieces of a few points each: it bends with the shore
fn baender(bau: &mut Bau, l: &[Stelle], a: f32, b: f32, art: Grund) {
    let mut i = 0;
    while i + 1 < l.len() {
        let e = (i + 7).min(l.len() - 1);
        let p = band(&l[i..=e], a, b);
        if inhalt(&p) > 6.0 {
            bau.b.flaechen.push(Flaeche { ecken: p, art });
        }
        i = e;
    }
}

fn stellen(bau: &Bau, plan: &Plan, l: &[P]) -> Vec<Option<Stelle>> {
    let l = gleichmaessig(l, 7.0);
    let zum = |q: P| (bau.a.wasser)(q.0, q.1);
    (0..l.len()).map(|i| {
        let p = l[i];
        if laenge(p) > 1.02 * plan.r {
            return None;
        }
        let d = einheit(minus(l[(i + 1).min(l.len() - 1)], l[i.max(1) - 1]));
        let v = innen(d);
        let s = if zum(hin(p, v, 6.0)) < zum(hin(p, v, -6.0)) { 1.0f32 } else { -1.0 };
        let n = mal(v, s);
        // ---- the water's edge
        let mut w = 0.0;
        while zum(hin(p, n, w)) > 0.2 {
            w += zum(hin(p, n, w)).clamp(0.4, 6.0) * 0.8;
            if w > 75.0 {
                return None;
            }
        }
        // ---- from where on it is free: beyond the street and what stands before it
        let mut ab = 0.0;
        let mut t = 0.0;
        while t < w {
            let q = hin(p, n, t);
            if bau.zur_strasse(q, 1.5) < 0.6 || bau.im_haus(q, 0.8) || (bau.a.wege)(q.0, q.1) < 1.5 {
                ab = t + 1.0;
            }
            t += 1.0;
        }
        (w - ab > 1.6).then_some(Stelle { p, n, w, ab })
    }).collect()
}

pub fn gestalten(bau: &mut Bau, plan: &Plan) {
    let c = bau.c;
    let breit_genug = plan.ufer_ab > 12.0;
    // ---- the town's own way
    let eigen = match c.typ {
        Ortstyp::Hafenstadt => Art::Kai,
        Ortstyp::Kurort | Ortstyp::Residenz | Ortstyp::Bischofsstadt => Art::Promenade,
        _ => match bau.wurf(10) { 0..=4 => Art::Promenade, 5 | 6 => Art::Kai, _ => Art::Wiese },
    };
    let baum = bau.einer(&[Baumart::Linde, Baumart::Linde, Baumart::Kastanie, Baumart::Ahorn, Baumart::Pappel]);
    for l in plan.ufer.clone() {
        let st = stellen(bau, plan, &l);
        let mut i = 0;
        while i < st.len() {
            // ---- a stretch: neighbours whose places by the water lie side by side too, no longer than 23 of them
            let mut v: Vec<Stelle> = Vec::new();
            while let Some(Some(s)) = st.get(i) {
                if v.last().is_some_and(|a| { let d = abstand(a.am(1.5), s.am(1.5)); !(2.0..16.0).contains(&d) || skalar(a.n, s.n) < 0.5 }) || v.len() > 22 {
                    break;
                }
                v.push(*s);
                i += 1;
            }
            if v.len() < 3 {
                i += usize::from(v.is_empty());
                continue;
            }
            // (the next stretch begins where this one ends)
            if v.len() > 22 {
                i -= 1;
            }
            let m = v[v.len() / 2];
            let stadt = laenge(m.p) < 0.46 * plan.r || plan.kerne.iter().any(|k| rand_abstand(k, m.p) < 60.0 || drin(k, m.p));
            let hafen = bau.kaien.iter().find(|k| { let d = minus(m.p, k.o); skalar(d, (-k.h.1, k.h.0)).abs() < 0.5 * k.lang + 10.0 && (-30.0..70.0).contains(&skalar(d, k.h)) }).copied();
            let art = if hafen.is_some() && breit_genug { Art::Hafen } else if !breit_genug { if stadt && bau.ja(0.5) { Art::Kai } else { Art::Natur } } else if stadt { if bau.ja(0.72) { eigen } else { bau.einer(&[Art::Promenade, Art::Wiese, Art::Kai]) } } else if laenge(m.p) < 0.72 * plan.r { Art::Wiese } else { Art::Natur };
            strecke(bau, &v, art, baum, breit_genug);
        }
    }
}

fn mauer(bau: &mut Bau, l: &[Stelle], hoch: f32) {
    let mut p: Vec<P> = l.iter().map(|s| s.am(1.3)).collect();
    // (the water on one side of all of them: kai::BLOCK)
    if p.len() > 1 && skalar(innen(minus(p[p.len() - 1], p[0])), l[l.len() / 2].n) > 0.0 {
        p.reverse();
    }
    bau.zaun(duenn(&p, 0.12), Zaunart::Kaimauer, hoch);
}

/// one after the other along the stretch, `je` metres from one to the next, so far from the water: place, towards the water
fn reihe(l: &[Stelle], vom_wasser: f32, ab: f32, je: f32) -> Vec<(P, P, f32)> {
    let p: Vec<P> = l.iter().map(|s| s.am(vom_wasser)).collect();
    let ganz = bogenmass(&p);
    let mut v = Vec::new();
    let mut s = ab;
    while s < ganz - 1.0 {
        let i = ((s / ganz * (l.len() - 1) as f32) as usize).min(l.len() - 1);
        v.push((an_stelle(&p, s).0, l[i].n, l[i].breit()));
        s += je;
    }
    v
}

fn strecke(bau: &mut Bau, l: &[Stelle], art: Art, baum: Baumart, gross: bool) {
    let tief = l.iter().map(|s| s.breit()).sum::<f32>() / l.len() as f32;
    let ganz: f32 = l.windows(2).map(|w| abstand(w[0].am(1.5), w[1].am(1.5))).sum();
    match art {
        Art::Hafen => {
            baender(bau, l, 0.4, 200.0, Grund::Beton);
            mauer(bau, l, 0.32);
            for (q, n, _) in reihe(l, 2.2, 5.0, 16.0) {
                bau.ding(q, n, Dingart::Poller);
            }
            if tief < 9.0 {
                return;
            }
            // ---- a crane every 60 m, where there is room a track behind it, what it loads
            if tief > 13.5 {
                super::werke::gleis(bau, l.iter().map(|s| s.am(11.0)).collect());
            }
            let zahl = ((ganz / 62.0) as i32).max(1);
            for i in 0..zahl {
                let s = (i as f32 + bau.z(0.35, 0.65)) * ganz / zahl as f32;
                let Some((q, n, _)) = reihe(l, 6.2, s, 1.0e4).first().copied() else { continue };
                if !kran(bau, q, n) {
                    // (a street comes too near just there: a little farther on)
                    if let Some((q, n, _)) = reihe(l, 6.2, s + 9.0, 1.0e4).first().copied() {
                        kran(bau, q, n);
                    }
                }
            }
            let hinten = if tief > 13.5 { 14.0 } else { 10.6 };
            // ---- low sheds along the back of a broad quay, their gates to the water, a gap between two of them
            if tief > 25.5 {
                let mut s = 4.0;
                while s + 24.0 < ganz {
                    let lang = bau.z(24.0, 46.0).min(ganz - s - 2.0);
                    if let (Some(a), true) = (reihe(l, 17.4, s + 0.5 * lang, 1.0e4).first().copied(), bau.ja(0.72)) {
                        let k = Kleid { fassade: bau.einer(&[Fassade::Backstein, Fassade::Blech, Fassade::Holz]), farbe: farbe(&mut bau.rng), dach: bau.einer(&[Dachform::Sattel, Dachform::Tonne, Dachform::Sattel]), dachfarbe: 8 + (farbe(&mut bau.rng) & 7), hoch: 5.0, steil: 0.4, merkmale: merkmal::TORE };
                        let mut x = Riss::neu(a.0, a.1, k);
                        x.fluegel((-0.5 * lang, 0.5 * lang), (0.0, 8.0), 1);
                        bau.haus(Hausart::Lager, &x.t, 0, 1.0, 2.0);
                    }
                    s += lang + bau.z(7.0, 16.0);
                }
            }
            if tief > hinten + 4.0 {
                let mut s = 6.0;
                while s < ganz - 8.0 {
                    let Some((q, n, b)) = reihe(l, hinten + 1.5, s, 1.0e4).first().copied() else { break };
                    if bau.im_haus(q, 2.0) {
                        s += 6.0;
                        continue;
                    }
                    s += match bau.wurf(5) {
                        0 if b > hinten + 9.0 => { bau.ding(hin(q, n, -4.0), n, Dingart::Schuettgut); 11.0 }
                        1 | 2 => {
                            let u = innen(n);
                            for k in 0..3 {
                                if bau.ja(0.8) {
                                    bau.ding(hin(q, n, -2.7 * k as f32), u, Dingart::Container);
                                }
                            }
                            7.0
                        }
                        3 => { bau.ding(q, n, Dingart::Rohre); 6.0 }
                        _ => { bau.ding(q, n, Dingart::Palettenstapel); bau.ding(hin(q, n, -2.4), n, Dingart::Kabeltrommel); 5.0 }
                    };
                }
            }
        }
        Art::Kai => {
            // (a port town's old quay is paved up to its houses: a market of its own, two rows of trees)
            let markt = bau.c.typ == Ortstyp::Hafenstadt && tief > 16.0;
            let b = if markt { tief - 0.5 } else if gross { bau.z(9.0, 14.0) } else { 4.0 };
            baender(bau, l, 0.4, b, Grund::Pflaster);
            if tief > b + 1.5 {
                baender(bau, l, b, 200.0, Grund::Rasen);
            }
            let hoch = if bau.ja(0.5) { 1.6 } else { 0.32 };
            mauer(bau, l, hoch);
            for (i, (q, n, _)) in reihe(l, 2.3, 4.0, 9.0).into_iter().enumerate() {
                match i % 3 { 0 => { bau.ding(q, n, Dingart::Poller); } 1 if i % 2 == 0 => { bau.ding(hin(q, n, -1.6), n, Dingart::Bank); } _ => {} }
            }
            for (i, (q, n, br)) in reihe(l, b - 1.2, 6.0, 14.0).into_iter().enumerate() {
                if br > b - 0.5 {
                    if i % 2 == 0 { bau.ding(q, mal(n, -1.0), Dingart::Laterne); } else { let h = bau.z(8.0, 12.0); bau.baum(q, h, baum); }
                }
            }
            if markt {
                for (i, (q, n, br)) in reihe(l, 0.5 * tief, 8.0, 4.2).into_iter().enumerate() {
                    // (fish, nets, chairs under umbrellas; free in between)
                    if br > 14.0 && i % 9 < 5 && bau.ja(0.8) {
                        let a = match i / 9 % 3 { 0 => Dingart::Marktstand, 1 => Dingart::Sonnenschirm, _ => bau.einer(&[Dingart::Fass, Dingart::Palettenstapel, Dingart::Kabeltrommel]) };
                        bau.ding(q, n, a);
                    }
                }
                for (q, _, _) in reihe(l, 6.5, 12.0, 15.0) {
                    let h = bau.z(8.0, 11.0);
                    bau.baum(q, h, baum);
                }
            }
            boote(bau, l, if markt { 0.85 } else { 0.5 });
            buden(bau, l, b - 3.0, 0.5);
        }
        Art::Promenade => {
            let b = bau.z(5.5, 8.0).min(tief);
            baender(bau, l, 0.4, b, Grund::Pflaster);
            if tief > b + 1.5 {
                baender(bau, l, b, 200.0, Grund::Rasen);
            }
            // (the wall opens where one goes down to the boats)
            let auf = if l.len() > 9 && bau.ja(0.6) { l.len() / 2 } else { l.len() };
            if auf < l.len() {
                mauer(bau, &l[..auf], 1.6);
                mauer(bau, &l[auf + 1..], 1.6);
                let m = Stelle { p: mi(l[auf - 1].p, l[auf + 1].p, 0.5), ..l[auf] };
                bau.ding(m.am(0.6), m.n, Dingart::Steg);
                for s in [-2.6f32, 2.6] {
                    let q = hin(hin(m.am(0.0), m.n, 4.6), innen(m.n), s);
                    if (bau.a.wasser)(q.0, q.1) < -1.0 {
                        bau.ding(q, m.n, Dingart::Boot);
                    }
                }
            } else {
                mauer(bau, l, 1.6);
            }
            for (i, (q, n, _)) in reihe(l, 3.0, 5.0, 11.0).into_iter().enumerate() {
                bau.ding(q, n, if i % 3 == 2 { Dingart::Blumenkuebel } else { Dingart::Bank });
            }
            for (q, n, br) in reihe(l, b + 0.9, 3.0, 9.0) {
                if br > b + 0.6 {
                    let h = bau.z(9.0, 13.0);
                    bau.baum(q, h, baum);
                }
                let _ = n;
            }
            for (q, n, _) in reihe(l, b - 0.5, 7.5, 27.0) {
                bau.ding(q, mal(n, -1.0), Dingart::Laterne);
            }
            // ---- behind the trees: beds, a second row
            if tief > b + 9.0 {
                for (i, (q, n, br)) in reihe(l, b + 5.0, 9.0, 18.0).into_iter().enumerate() {
                    if br > b + 8.0 {
                        if i % 2 == 0 {
                            bau.grund(eckig(q, innen(n), 7.0, 2.4).to_vec(), Grund::Garten);
                            bau.ding(q, n, Dingart::Hochbeet);
                        } else {
                            let h = bau.z(10.0, 15.0);
                            bau.baum(hin(q, n, -2.0), h, baum);
                        }
                    }
                }
                wiese(bau, l, b + 10.0);
            }
            buden(bau, l, b + 2.5, 0.35);
        }
        Art::Wiese => {
            baender(bau, l, 0.6, 200.0, Grund::Wiese);
            let b = bau.z(3.5, 6.5).min(0.6 * tief);
            // (a way like any other: its ends go on to the next street, wege/fusswege.rs)
            let weg: Vec<P> = l.iter().map(|s| s.am((b + 1.1).min(s.breit() - 0.3).max(1.4))).collect();
            super::anlagen::weg_in(bau, &duenn(&weg, 0.15), 1.1, Belag::Kies);
            for (i, (q, n, _)) in reihe(l, b + 3.0, 8.0, 26.0).into_iter().enumerate() {
                bau.ding(q, n, if i % 4 == 3 { Dingart::Picknicktisch } else { Dingart::Bank });
            }
            for (q, _, _) in reihe(l, (b - 1.8).max(1.2), 6.0, 17.0) {
                if bau.ja(0.55) {
                    let art = bau.einer(&[Baumart::Weide, Baumart::Erle, Baumart::Weide, Baumart::Esche]);
                    let h = bau.z(8.0, 14.0);
                    bau.baum(q, h, art);
                }
            }
            if gross {
                boote(bau, l, 0.35);
                if bau.ja(0.5) {
                    let m = l[l.len() / 2];
                    bau.ding(m.am(0.6), m.n, Dingart::Steg);
                }
            }
            wiese(bau, l, b + 5.0);
            buden(bau, l, b + 5.5, 0.25);
        }
        Art::Natur => {
            for (q, _, br) in reihe(l, 2.5, 7.0, 14.0) {
                if bau.ja(0.6) {
                    let art = bau.einer(&[Baumart::Weide, Baumart::Erle, Baumart::Pappel, Baumart::Esche, Baumart::Weide]);
                    let h = bau.z(8.0, 16.0);
                    let q = hin(q, l[0].n, -bau.z(0.0, 0.5) * (br - 4.0).max(0.0));
                    bau.baum(q, h, art);
                }
            }
            if gross {
                boote(bau, l, 0.12);
            }
        }
    }
}

/// the broad green behind the walk: groups of trees, a playground, a field for games
fn wiese(bau: &mut Bau, l: &[Stelle], ab: f32) {
    let mut p: Vec<P> = Vec::new();
    for s in l.iter().filter(|s| s.breit() > ab + 5.0) {
        p.push(s.am(ab));
    }
    if p.len() < 4 {
        return;
    }
    for s in l.iter().rev().filter(|s| s.breit() > ab + 5.0) {
        p.push(hin(s.p, s.n, s.ab + 1.0));
    }
    let p = richtig(p);
    if inhalt(&p) < 500.0 {
        return;
    }
    let u = einheit(minus(l[l.len() - 1].p, l[0].p));
    let mut raum = super::hofraum::Raum::neu(bau, &p, u, 1.5, 2.0, 1.0);
    super::hofraum::ufergruen(bau, &mut raum);
    bau.baeume_in(&p, 30.0, 2);
}

/// a kiosk with chairs before it
fn buden(bau: &mut Bau, l: &[Stelle], vom_wasser: f32, p: f32) {
    if l.len() < 8 || !bau.ja(p) {
        return;
    }
    let s = l[l.len() / 3];
    if s.breit() < vom_wasser + 1.5 {
        return;
    }
    let (q, u) = (s.am(vom_wasser), innen(s.n));
    if bau.ding(q, s.n, Dingart::Kiosk) {
        for (a, b) in [(-3.4f32, 0.8f32), (3.4, 0.8), (-5.8, -0.6), (5.8, -0.6)] {
            bau.ding(hin(hin(q, u, a), s.n, b), s.n, Dingart::Sonnenschirm);
        }
    }
}

fn boote(bau: &mut Bau, l: &[Stelle], voll: f32) {
    for (q, n, _) in reihe(l, -3.3, 9.0, 11.0) {
        if bau.ja(voll) && (bau.a.wasser)(q.0, q.1) < -1.5 && bau.zur_strasse(q, 9.0) > 6.0 {
            bau.ding(q, innen(n), Dingart::Boot);
        }
    }
}

/// a slewing crane on its four legs over the track, its jib out over the water
pub fn kran(bau: &mut Bau, m: P, h: P) -> bool {
    let k = Kleid { fassade: Fassade::Blech, farbe: farbe(&mut bau.rng), dach: Dachform::Flach, dachfarbe: 12, hoch: 18.0, steil: 0.0, merkmale: merkmal::FENSTERLOS };
    let mut x = Riss::neu(m, h, k);
    x.fluegel((-3.0, 3.0), (-3.0, 3.0), 1);
    x.aufsatz((-1.1, 1.1), (-21.0, 7.0), 18.0, 2.2, Dachform::Flach, 0.0);
    // (it stands on the quay, not on the bank: that nobody builds so near the water is no matter here)
    let hang = core::mem::replace(&mut bau.hang, true);
    let da = bau.haus(Hausart::Kran, &x.t, 0, 0.0, 1.0);
    bau.hang = hang;
    da
}

/// (for Bau::kaien)
pub fn seite(o: P, h: P, lang: f32) -> Vec<Kaiseite> {
    vec![Kaiseite { o, h, lang }]
}

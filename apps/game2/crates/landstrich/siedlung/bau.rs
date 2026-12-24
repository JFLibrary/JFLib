//! What is taken and what may still stand where: every building, tree and thing of a place goes through here.

use super::boden::Boden;
use super::charakter::Charakter;
use super::geo::*;
use super::linien::{Netz, Raster};
use super::strassen::*;
use super::Auftrag;
use crate::rng::Rng;
use crate::typen::*;
use alloc::vec::Vec;

/// the ground of a wing
#[derive(Clone, Copy, Debug)]
pub struct Kiste {
    pub m: P,
    pub u: P,
    pub a: f32,
    pub b: f32,
    /// houses of one row do not mind each other
    pub reihe: u32,
}

pub struct Bau<'a> {
    pub a: &'a Auftrag<'a>,
    pub boden: &'a Boden<'a>,
    pub c: Charakter,
    pub rng: Rng,
    pub b: Bestand,
    /// pieces of streets: a, b, half their width with the pavement, kind
    pub strassen: Vec<(P, P, f32, u16)>,
    /// of which of Bestand::gassen each piece is
    stueck_von: Vec<u32>,
    sr: Raster,
    kisten: Vec<Kiste>,
    hr: Raster,
    pub reihe: u32,
    /// the kind of line each of Bestand::gassen is
    pub gassen_typ: Vec<u16>,
    /// houses that stand on slopes too (a castle)
    pub hang: bool,
    /// the station's ramp where tanks come off the train (Kaserne::rampe)
    pub laderampe: Option<(P, P)>,
    /// where a port's blocks look to the water (uferzone)
    pub kaien: Vec<super::uferzone::Kaiseite>,
}

impl<'a> Bau<'a> {
    pub fn neu(a: &'a Auftrag<'a>, boden: &'a Boden<'a>, c: Charakter, rng: Rng) -> Bau<'a> {
        let r = 1.05 * a.radius;
        Bau { a, boden, c, rng, b: Bestand::default(), strassen: Vec::new(), stueck_von: Vec::new(), sr: Raster::neu(r, 24.0), kisten: Vec::new(), hr: Raster::neu(r, 20.0), reihe: 0, gassen_typ: Vec::new(), hang: false, laderampe: None, kaien: Vec::new() }
    }

    pub fn strassen_ein(&mut self, n: &Netz) {
        for (l, t) in n.zuege() {
            self.strasse(l, t);
        }
        // (where a street ends one turns: a round place)
        for i in 0..n.p.len() as u32 {
            if n.grad(i, KEINE) == 1 {
                let t = n.an(i, KEINE).next().map_or(WOHN, |e| n.k[e as usize].typ);
                let w = weg(t);
                self.besetzt(n.p[i as usize], n.p[i as usize], if w.art == Gassenart::Gasse { 6.6 } else { 8.6 } + w.gehweg, t);
            }
        }
    }

    pub fn strasse(&mut self, l: Vec<P>, t: u16) {
        if t >= KEIN_WEG || l.len() < 2 {
            return;
        }
        let w = weg(t);
        let h = w.halb + w.gehweg;
        for s in l.windows(2) {
            self.strassen.push((s[0], s[1], h, t));
            self.stueck_von.push(self.b.gassen.len() as u32);
            self.sr.ein([s[0].0.min(s[1].0) - h, s[0].1.min(s[1].1) - h, s[0].0.max(s[1].0) + h, s[0].1.max(s[1].1) + h], self.strassen.len() as u32 - 1);
        }
        self.b.gassen.push(Gasse { punkte: l, halb: w.halb, gehweg: w.gehweg, gruen: w.gruen, mitte: w.mitte, parken: w.parken, belag: self.belag(t, w.belag), art: w.art, markiert: w.markiert });
        self.gassen_typ.push(t);
    }

    /// what a town paves its streets with: cobbles where it is old, asphalt where it was built in one go or worked for its living
    fn belag(&self, t: u16, sonst: Belag) -> Belag {
        use Ortstyp as O;
        match (self.c.typ, t) {
            (_, t) if t >= KEINE => sonst,
            (O::Metropole | O::Wiederaufbau | O::Gartenstadt | O::Werkstadt, MARKT) => Belag::Pflaster,
            (O::Metropole | O::Wiederaufbau | O::Gartenstadt | O::Werkstadt | O::Zechenstadt | O::Eisenbahnstadt, _) => Belag::Asphalt,
            (O::Residenz | O::Kurort | O::Universitaetsstadt | O::Planstadt, GASSE | ENGE | MARKT | GESCHAEFT) => Belag::Pflaster,
            _ => sonst,
        }
    }

    /// the roads out to the region's: nothing stands on them either
    pub fn landwege_ein(&mut self, l: Vec<(Vec<P>, Klasse)>) {
        for (l, k) in &l {
            let h = k.halb() + 1.5;
            for s in l.windows(2) {
                self.besetzt(s[0], s[1], h, FELDWEG);
            }
        }
        self.b.landwege = l;
    }

    /// ground of a street that is none of Bestand::gassen
    fn besetzt(&mut self, a: P, b: P, h: f32, t: u16) {
        self.strassen.push((a, b, h, t));
        self.stueck_von.push(u32::MAX);
        self.sr.ein([a.0.min(b.0) - h, a.1.min(b.1) - h, a.0.max(b.0) + h, a.1.max(b.1) + h], self.strassen.len() as u32 - 1);
    }

    /// a way that is laid already, `halb` to its edge: nothing is put on it
    pub fn weg_belegen(&mut self, l: &[P], halb: f32) {
        for s in l.windows(2) {
            self.besetzt(s[0], s[1], halb, FELDWEG);
        }
    }

    /// a drive, a path in a yard: nothing stands on it, nothing fronts on it
    pub fn zufahrt(&mut self, l: &[P], halb: f32, belag: Belag, art: Gassenart) {
        if l.len() < 2 {
            return;
        }
        for s in l.windows(2) {
            self.strassen.push((s[0], s[1], halb, FELDWEG));
            self.stueck_von.push(self.b.gassen.len() as u32);
            self.sr.ein([s[0].0.min(s[1].0) - halb, s[0].1.min(s[1].1) - halb, s[0].0.max(s[1].0) + halb, s[0].1.max(s[1].1) + halb], self.strassen.len() as u32 - 1);
        }
        self.b.gassen.push(Gasse::weg(l.to_vec(), halb, belag, art));
        self.gassen_typ.push(FELDWEG);
    }

    /// how far the edge of the nearest street is (looked for up to `weit`)
    pub fn zur_strasse(&self, p: P, weit: f32) -> f32 {
        let mut best = weit;
        self.sr.irgend([p.0 - weit, p.1 - weit, p.0 + weit, p.1 + weit], |n| {
            let s = &self.strassen[n as usize];
            best = best.min(crate::noise::sqrt_fast(lot(p, s.0, s.1).0) - s.2);
            best <= 0.0
        });
        best
    }

    /// to the nearest street but this one (how far from its edge, up to 9 m)
    pub fn zur_strasse_ohne(&self, p: P, gasse: usize) -> f32 {
        let l = &self.b.gassen[gasse].punkte;
        let mut best = 9.0f32;
        self.sr.irgend([p.0 - 9.0, p.1 - 9.0, p.0 + 9.0, p.1 + 9.0], |n| {
            let s = &self.strassen[n as usize];
            // (its own pieces)
            if self.stueck_von[n as usize] != gasse as u32 {
                best = best.min(crate::noise::sqrt_fast(lot(p, s.0, s.1).0) - s.2);
            }
            false
        });
        let _ = l;
        best
    }

    /// room for a ramp: none of its corners in the round corner where two streets meet
    pub fn platz_rampe(&self, k: &Kiste, haus: f32) -> bool {
        self.platz(k, 0.0, haus) && eckig(k.m, k.u, 2.0 * k.a, 2.0 * k.b).iter().all(|q| self.zur_strasse(*q, 6.0) > 3.2)
    }

    /// is there room for a box (its middle, along u, half sides): `luft` to streets, `haus` to other houses
    pub fn platz(&self, k: &Kiste, luft: f32, haus: f32) -> bool {
        let r = laenge((k.a, k.b)) + luft.max(haus) + 0.1;
        let um = [k.m.0 - r, k.m.1 - r, k.m.0 + r, k.m.1 + r];
        if self.sr.irgend(um, |n| { let s = &self.strassen[n as usize]; kiste_stueck(k.m, k.u, k.a, k.b, s.0, s.1) < s.2 + luft - 0.02 }) {
            return false;
        }
        if self.hr.irgend(um, |n| { let q = &self.kisten[n as usize]; 
            if q.reihe != k.reihe || q.reihe == 0 {
                return kisten(k.m, k.u, k.a + haus, k.b + haus, q.m, q.u, q.a, q.b, 0.12);
            }
            // (neighbours in a row may meet behind a bend, not more)
            let (x, y) = ((0.3 * k.a.min(k.b)).max(0.35), (0.3 * q.a.min(q.b)).max(0.35));
            kisten(k.m, k.u, k.a, k.b, q.m, q.u, q.a, q.b, x) && kisten(q.m, q.u, q.a, q.b, k.m, k.u, k.a, k.b, y)
        }) {
            return false;
        }
        let e = eckig(k.m, k.u, 2.0 * k.a, 2.0 * k.b);
        let gut = |p: P| (self.a.wasser)(p.0, p.1) > 3.0 && (self.a.wege)(p.0, p.1) > 1.2 && (self.hang || self.boden.genau(p));
        if !(gut(k.m) && e.iter().all(|p| gut(*p)) && (0..4).all(|i| gut(mi(e[i], e[(i + 1) % 4], 0.5))) && (k.a < 14.0 || (gut(hin(k.m, k.u, -0.5 * k.a)) && gut(hin(k.m, k.u, 0.5 * k.a))))) {
            return false;
        }
        // (one of the region's own ways is narrower than a barn is long: along the whole of its middle and its sides, no gap wider than the way)
        let nah = (self.a.wege)(k.m.0, k.m.1);
        nah > r || {
            let v = innen(k.u);
            let (n, m) = ((2.0 * k.a / 2.4) as i32 + 1, (2.0 * k.b / 2.4) as i32 + 1);
            (0..=n).all(|i| (0..=m).all(|j| { let q = hin(hin(k.m, k.u, (2.0 * i as f32 / n as f32 - 1.0) * k.a), v, (2.0 * j as f32 / m as f32 - 1.0) * k.b); (self.a.wege)(q.0, q.1) > 1.2 }))
        }
    }

    /// every house's ground about a box (some more than once)
    pub fn kisten_in(&self, k: [f32; 4], luft: f32, f: &mut dyn FnMut(&Kiste)) {
        self.hr.irgend([k[0] - luft, k[1] - luft, k[2] + luft, k[3] + luft], |n| { f(&self.kisten[n as usize]); false });
    }

    /// every piece of a street or a drive about a box (some more than once): from, to, half its width
    pub fn wege_in(&self, k: [f32; 4], luft: f32, f: &mut dyn FnMut(P, P, f32)) {
        self.sr.irgend([k[0] - luft, k[1] - luft, k[2] + luft, k[3] + luft], |n| { let s = &self.strassen[n as usize]; f(s.0, s.1, s.2); false });
    }

    pub fn kiste(t: &Trakt, reihe: u32) -> Kiste {
        Kiste { m: (t.x, t.z), u: (-t.hin.1, t.hin.0), a: 0.5 * t.breit, b: 0.5 * t.tief, reihe }
    }

    pub fn belegen(&mut self, k: Kiste) {
        let r = laenge((k.a, k.b));
        self.kisten.push(k);
        self.hr.ein([k.m.0 - r, k.m.1 - r, k.m.0 + r, k.m.1 + r], self.kisten.len() as u32 - 1);
    }

    /// a building if there is room for all of it
    pub fn haus(&mut self, art: Hausart, t: &[Trakt], reihe: u32, luft: f32, abstand_h: f32) -> bool {
        let unten = |t: &&Trakt| t.ab < 0.1;
        if t.is_empty() || t.iter().filter(unten).any(|x| x.breit < 0.8 || x.tief < 0.8 || !self.platz(&Self::kiste(x, reihe), luft, abstand_h)) {
            return false;
        }
        for x in t.iter().filter(unten) {
            self.belegen(Self::kiste(x, reihe));
        }
        let mut t = t.to_vec();
        if self.c.schaden > 0.0 && self.rng.chance(self.c.schaden) {
            for x in &mut t {
                x.merkmale |= merkmal::ZERSTOERT;
            }
        }
        let wurf = self.rng.next_u64() as u32;
        self.b.haus(art, wurf, &t);
        true
    }

    pub fn neue_reihe(&mut self) -> u32 {
        self.reihe += 1;
        self.reihe
    }

    pub fn grund(&mut self, p: Vec<P>, art: Grund) {
        let p = if matches!(art, Grund::Teich | Grund::Becken) { p } else { self.trocken(p) };
        if p.len() >= 3 {
            self.b.flaechen.push(Flaeche { ecken: p, art });
        }
    }

    /// a ground without what would lie in a river: cut along the shore where it is wettest, a few times
    fn trocken(&self, mut p: Vec<P>) -> Vec<P> {
        for _ in 0..7 {
            if p.len() < 3 {
                return p;
            }
            let k = kasten(&p);
            let v = innen(k.u);
            let mut best = (0.4f32, None);
            let n = p.len();
            let mut sieh = |q: P| {
                if self.boden.wasser(q) < 1.8 * self.boden.je {
                    let w = (self.a.wasser)(q.0, q.1);
                    if w < best.0 {
                        best = (w, Some(q));
                    }
                }
            };
            for i in 0..n {
                let (a, b) = (p[i], p[(i + 1) % n]);
                let m = (abstand(a, b) / 11.0) as i32 + 1;
                for j in 0..m {
                    sieh(mi(a, b, j as f32 / m as f32));
                }
            }
            let (nx, ny) = ((k.lang / 15.0) as i32, (k.kurz / 15.0) as i32);
            for i in 1..=nx {
                for j in 1..=ny {
                    let q = hin(hin(k.m, k.u, (i as f32 / (nx + 1) as f32 - 0.5) * k.lang), v, (j as f32 / (ny + 1) as f32 - 0.5) * k.kurz);
                    // (inside only counts what lies in it)
                    if self.boden.wasser(q) < 1.8 * self.boden.je && drin(&p, q) {
                        sieh(q);
                    }
                }
            }
            let (w, Some(q)) = best else { return p };
            // ---- the shore from there on the side where more of the ground lies
            let m = schwerpunkt(&p);
            let mut r = (f32::MAX, (0.0, 0.0), q);
            for i in 0..16 {
                let d = richtung(i as f32 * core::f32::consts::TAU / 16.0);
                let mut t = 2.0;
                while t < 260.0 && (self.a.wasser)(q.0 + d.0 * t, q.1 + d.1 * t) < 1.0 {
                    t += 3.0;
                }
                let wert = t - 0.35 * skalar(d, minus(m, q));
                if t < 260.0 && wert < r.0 {
                    r = (wert, d, hin(q, d, t));
                }
            }
            if r.0 == f32::MAX || w >= 0.4 {
                return Vec::new();
            }
            p = halb(&p, r.2, r.1);
            if p.len() < 3 || inhalt(&p).abs() < 12.0 {
                return Vec::new();
            }
        }
        p
    }

    pub fn zaun(&mut self, p: Vec<P>, art: Zaunart, hoch: f32) {
        if p.len() >= 2 {
            self.b.zaeune.push(Zaun { punkte: p, art, hoch });
        }
    }

    /// in a house, or nearer than `r`
    pub fn im_haus(&self, p: P, r: f32) -> bool {
        self.hr.irgend([p.0 - r, p.1 - r, p.0 + r, p.1 + r], |n| {
            let q = &self.kisten[n as usize];
            let d = minus(p, q.m);
            skalar(d, q.u).abs() < q.a + r && skalar(d, innen(q.u)).abs() < q.b + r
        })
    }

    pub fn baum(&mut self, p: P, hoch: f32, art: Baumart) -> bool {
        if (self.a.wasser)(p.0, p.1) < 1.5 || (self.a.wege)(p.0, p.1) < 1.0 || self.im_haus(p, 1.0 + 0.10 * hoch) || self.zur_strasse(p, 2.0) < 0.6 {
            return false;
        }
        self.b.baeume.push(Baum { x: p.0, z: p.1, hoch, art });
        true
    }

    /// a street's tree: on its pavement
    pub fn strassenbaum(&mut self, p: P, hoch: f32, art: Baumart) {
        if (self.a.wasser)(p.0, p.1) > 2.0 && !self.im_haus(p, 1.8) {
            self.b.baeume.push(Baum { x: p.0, z: p.1, hoch, art });
        }
    }

    pub fn ding(&mut self, p: P, hin: P, art: Dingart) -> bool {
        if (self.a.wasser)(p.0, p.1) < 0.6 && art != Dingart::Boot || self.im_haus(p, 0.4) {
            return false;
        }
        let wurf = self.rng.next_u64() as u16;
        self.b.dinge.push(Ding { x: p.0, z: p.1, hin, art, wurf });
        true
    }

    pub fn z(&mut self, a: f32, b: f32) -> f32 {
        self.rng.range_f32(a, b)
    }

    pub fn ja(&mut self, p: f32) -> bool {
        self.rng.chance(p)
    }

    pub fn wurf(&mut self, n: u32) -> u32 {
        (self.rng.next_u64() >> 20) as u32 % n.max(1)
    }

    pub fn einer<T: Copy>(&mut self, v: &[T]) -> T {
        v[self.wurf(v.len() as u32) as usize]
    }

    /// a ramp beside the region's own line, where it runs straight and nothing stands: for a town whose station had no room for one.  As near to its middle
    /// as there is one, so that tanks come off the train in every town that has a railway
    fn rampe_an_der_strecke(&mut self) {
        let mut best: Option<(f32, Kiste, P)> = None;
        for l in self.a.bahn {
            let ganz = bogenmass(l);
            let mut s = 20.0;
            while s < ganz - 20.0 {
                let (p, d) = an_stelle(l, s);
                // (beside a bend of 400 m it still fits)
                let gerade = kreuz(an_stelle(l, s - 20.0).1, an_stelle(l, s + 20.0).1).abs() < 0.11;
                let weit = laenge(p);
                if gerade && best.is_none_or(|b| weit < b.0) {
                    let frei = [6.6f32, -6.6, 8.4, -8.4].into_iter().map(|ab| Kiste { m: hin(p, innen(d), ab), u: d, a: 17.0, b: 3.3, reihe: 0 }).find(|k| {
                        [-19.0f32, 0.0, 19.0].iter().all(|q| { let q = hin(k.m, d, *q); (self.a.wasser)(q.0, q.1) > 3.0 }) && self.platz_rampe(k, 0.4)
                    });
                    if let Some(k) = frei {
                        best = Some((weit, k, p));
                    }
                }
                s += 7.0;
            }
        }
        let Some((_, k, p)) = best else { return };
        let d = k.u;
        self.grund(eckig(k.m, d, 34.0, 6.6).to_vec(), Grund::Beton);
        self.belegen(k);
        let m = hin(k.m, d, 4.5);
        self.b.rampen.push(Rampe { x: m.0, z: m.1, hin: d, lang: 25.0, breit: 6.6, hoch: crate::ladehof::RAMPENHOCH, auf: [9.0, 0.0] });
        self.laderampe = Some((p, d));
    }

    pub fn fertig(mut self) -> Bestand {
        if self.laderampe.is_none() && self.b.kaserne.as_ref().is_some_and(|k| k.rampe.is_none()) {
            self.rampe_an_der_strecke();
        }
        // (no siding into the barracks: its tanks come off the train at the station)
        if let Some(k) = &mut self.b.kaserne {
            k.rampe = k.rampe.or(self.laderampe);
        }
        for g in &mut self.b.gassen {
            ohne_spitzen(&mut g.punkte);
        }
        self.wege_um_haeuser();
        self.wege_an_bruecken();
        self.b
    }

    /// a path beside a bridge that is not its own ends before its walls; two bridges in one place: the lesser path has none and ends at the water
    fn wege_an_bruecken(&mut self) {
        type Br = (u32, Vec<P>, f32);
        let mut alle: Vec<Br> = self.b.bruecken.iter().map(|b| (b.gasse, b.linie.clone(), b.halb)).collect();
        alle.sort_by(|a, b| { let g = |b: &Br| &self.b.gassen[b.0 as usize]; g(a).art.cmp(&g(b).art).then(b.2.total_cmp(&a.2)) });
        let mut br: Vec<Br> = Vec::new();
        let mut ohne: Vec<u32> = Vec::new();
        for b in alle {
            let weg = self.b.gassen[b.0 as usize].art == Gassenart::Fussweg;
            if weg && br.iter().any(|q| q.0 != b.0 && gleichmaessig(&b.1, 2.0).iter().any(|p| an_linie(&q.1, *p).0 < q.2 + b.2 + 0.4)) {
                self.b.bruecken.retain(|x| x.gasse != b.0 || x.linie != b.1);
                ohne.push(b.0);
            } else {
                br.push(b);
            }
        }
        let mut mehr = Vec::new();
        for g in 0..self.b.gassen.len() {
            let w = &self.b.gassen[g];
            if w.art != Gassenart::Fussweg || w.punkte.len() < 2 {
                continue;
            }
            // (its own bridge it keeps)
            let eigene: Vec<&Br> = br.iter().filter(|b| b.0 == g as u32).collect();
            let fremde: Vec<&Br> = br.iter().filter(|b| b.0 != g as u32).collect();
            let trocken = ohne.contains(&(g as u32));
            let r = w.halb + 0.5;
            let auf = |b: &Br, p: P, r: f32| { let (d, s) = an_linie(&b.1, p); d < b.2 + r && s > 0.4 && s < bogenmass(&b.1) - 0.4 };
            let frei = |p: P| eigene.iter().any(|b| auf(b, p, 0.0)) || !fremde.iter().any(|b| auf(b, p, r)) && (!trocken || (self.a.wasser)(p.0, p.1) > 0.8);
            let zahl = (bogenmass(&w.punkte) / 1.5) as i32 + 1;
            if (0..=zahl).all(|i| frei(an_stelle(&w.punkte, bogenmass(&w.punkte) * i as f32 / zahl as f32).0)) {
                continue;
            }
            let mut teile: Vec<Vec<P>> = super::plan::teile_wo(&w.punkte, 1.0, &frei).into_iter().filter(|t| bogenmass(t) > 6.0).collect();
            // (the part with its bridge keeps its number)
            if let Some(i) = teile.iter().position(|t| eigene.iter().any(|b| an_linie(t, b.1[0]).0 < 1.0)) {
                teile.swap(0, i);
            }
            let vorlage = Gasse { punkte: Vec::new(), ..w.clone() };
            let mut teile = teile.into_iter();
            let erster = teile.next().unwrap_or_default();
            mehr.extend(teile.map(|t| Gasse { punkte: t, ..vorlage.clone() }));
            self.b.gassen[g].punkte = erster;
        }
        self.b.gassen.extend(mehr);
    }

    /// no path goes through a house: it ends before it, and goes on behind it; a drive comes from its road up to the house
    fn wege_um_haeuser(&mut self) {
        let mut mehr = Vec::new();
        for g in 0..self.b.gassen.len() {
            let w = &self.b.gassen[g];
            if !matches!(w.art, Gassenart::Fussweg | Gassenart::Zufahrt) || w.punkte.len() < 2 {
                continue;
            }
            let r = w.halb + if w.art == Gassenart::Zufahrt { 0.45 } else { 0.4 };
            // (for a drive the buildings themselves count too, with what hangs over)
            let k = w.punkte.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |k, p| [k[0].min(p.0), k[1].min(p.1), k[2].max(p.0), k[3].max(p.1)]);
            let teile: Vec<Trakt> = if w.art == Gassenart::Zufahrt { self.b.haeuser.iter().filter(|h| h.x > k[0] - h.r - 3.0 && h.x < k[2] + h.r + 3.0 && h.z > k[1] - h.r - 3.0 && h.z < k[3] + h.r + 3.0).flat_map(|h| self.b.teile(h).iter().filter(|t| t.ab < super::haus::DURCHFAHRT[1] - 0.1).copied()).collect() } else { Vec::new() };
            let im_haus = |b: &Bau, p: P, r: f32| b.im_haus(p, r) || teile.iter().any(|t| { let (u, v) = t.innen(p.0, p.1); u.abs() < 0.5 * t.breit + r && v.abs() < 0.5 * t.tief + r });
            if !w.punkte.windows(2).any(|s| { let n = (abstand(s[0], s[1]) / 1.5) as i32 + 1; (0..=n).any(|i| im_haus(self, mi(s[0], s[1], i as f32 / n as f32), r)) }) {
                continue;
            }
            let teile = super::plan::teile_wo(&w.punkte, 1.0, &|p| !im_haus(self, p, r));
            if w.art == Gassenart::Zufahrt {
                // (a single place's drive begins farthest out, one in a town at its street)
                let e = [w.punkte[0], w.punkte[w.punkte.len() - 1]];
                let aussen = |p: P| if self.a.art == crate::orte::OrtArt::Einzel { -laenge(p) } else { self.zur_strasse_ohne(p, g) };
                let a = if aussen(e[0]) <= aussen(e[1]) { e[0] } else { e[1] };
                let nah = teile.into_iter().filter(|t| t.len() > 1).min_by(|x, y| { let d = |t: &Vec<P>| abstand(t[0], a).min(abstand(t[t.len() - 1], a)); d(x).total_cmp(&d(y)) });
                match nah.filter(|t| bogenmass(t) > 4.0) {
                    Some(t) => self.b.gassen[g].punkte = t,
                    // (its house stands at the street)
                    None if self.a.art != crate::orte::OrtArt::Einzel => self.b.gassen[g].punkte.clear(),
                    None => {}
                }
                continue;
            }
            let mut teile = teile.into_iter().filter(|t| bogenmass(t) > 5.0);
            let vorlage = Gasse { punkte: Vec::new(), ..w.clone() };
            // (its number stays: the bridges know it by that)
            let erster = teile.next().unwrap_or_default();
            mehr.extend(teile.map(|t| Gasse { punkte: t, ..vorlage.clone() }));
            self.b.gassen[g].punkte = erster;
        }
        self.b.gassen.extend(mehr);
    }
}

/// a line that turns back on itself goes on from there without that
fn ohne_spitzen(p: &mut Vec<P>) {
    let mut i = 1;
    while i + 1 < p.len() {
        let (a, b) = (minus(p[i], p[i - 1]), minus(p[i + 1], p[i]));
        if skalar(einheit(a), einheit(b)) < -0.985 {
            p.remove(i);
            if i < p.len() && abstand(p[i - 1], p[i]) < 0.8 {
                p.remove(i);
            }
            i = i.max(2) - 1;
        } else {
            i += 1;
        }
    }
}

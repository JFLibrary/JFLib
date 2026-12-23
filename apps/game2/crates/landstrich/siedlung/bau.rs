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
}

impl<'a> Bau<'a> {
    pub fn neu(a: &'a Auftrag<'a>, boden: &'a Boden<'a>, c: Charakter, rng: Rng) -> Bau<'a> {
        let r = 1.05 * a.radius;
        Bau { a, boden, c, rng, b: Bestand::default(), strassen: Vec::new(), stueck_von: Vec::new(), sr: Raster::neu(r, 24.0), kisten: Vec::new(), hr: Raster::neu(r, 20.0), reihe: 0, gassen_typ: Vec::new(), hang: false, laderampe: None }
    }

    pub fn strassen_ein(&mut self, n: &Netz) {
        for (l, t) in n.zuege() {
            self.strasse(l, t);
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
        self.b.gassen.push(Gasse { punkte: l, halb: w.halb, gehweg: w.gehweg, belag: w.belag, art: w.art, markiert: w.markiert });
        self.gassen_typ.push(t);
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
        self.b.gassen.push(Gasse { punkte: l.to_vec(), halb, gehweg: 0.0, belag, art, markiert: false });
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
        gut(k.m) && e.iter().all(|p| gut(*p)) && (0..4).all(|i| gut(mi(e[i], e[(i + 1) % 4], 0.5))) && (k.a < 14.0 || (gut(hin(k.m, k.u, -0.5 * k.a)) && gut(hin(k.m, k.u, 0.5 * k.a))))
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

    pub fn fertig(mut self) -> Bestand {
        // (no siding into the barracks: its tanks come off the train at the station)
        if let Some(k) = &mut self.b.kaserne {
            k.rampe = k.rampe.or(self.laderampe);
        }
        self.b
    }
}

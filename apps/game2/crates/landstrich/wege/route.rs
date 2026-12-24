//! The way through the net from one place to another: over which edges, and the line a driver follows on them (he keeps to the right).

use super::*;
use alloc::collections::BinaryHeap;
use alloc::vec;
use core::cmp::Reverse;

impl Kante {
    /// the middle of the lane one drives in along its points (m to the right of its middle; against them: to the left)
    pub fn spur(&self, s: f32, vor: bool) -> f32 {
        let p = &self.profil;
        let frei = self.breite(s)[0] - p.parken[usize::from(!vor)];
        if self.art == Art::Autobahn {
            return 6.0;
        }
        // (a lane of its own only where two fit beside each other)
        let mitte = if vor { 0.5 * (p.parken[1] - p.parken[0]) } else { 0.5 * (p.parken[0] - p.parken[1]) };
        if p.mitte > 0.05 {
            0.5 * (p.mitte + frei)
        } else if frei - mitte > 2.6 {
            0.5 * (mitte + frei)
        } else {
            mitte
        }
    }
}

impl Wegenetz {
    /// the shortest way (by time: each kind of way as fast as one drives there) from the junction nearest to one place to that nearest to another,
    /// over the edges for which `frei` holds -> edges, along their points or against them
    pub fn route(&self, von: P, nach: P, frei: &dyn Fn(&Kante) -> bool) -> Vec<(u32, bool)> {
        let gut: Vec<bool> = self.kanten.iter().map(|k| k.knoten[0] != KEINER && k.knoten[1] != KEINER && !k.gesperrt && frei(k)).collect();
        let nah = |p: P| {
            let mut best = (f32::MAX, u32::MAX);
            for (i, k) in self.kanten.iter().enumerate().filter(|k| gut[k.0]) {
                for (e, q) in [(0, k.punkte[0]), (1, k.punkte[k.punkte.len() - 1])] {
                    let d = abstand2(plus(q, k.um), p);
                    if d < best.0 {
                        best = (d, self.kanten[i].knoten[e]);
                    }
                }
            }
            best.1
        };
        let (a, z) = (nah(von), nah(nach));
        if a == u32::MAX || z == u32::MAX {
            return Vec::new();
        }
        let mut zeit = vec![f32::MAX; self.knoten.len()];
        let mut her: Vec<Option<(u32, bool)>> = vec![None; self.knoten.len()];
        // (tenths of a second as whole numbers: the same order everywhere)
        let mut haufen = BinaryHeap::new();
        zeit[a as usize] = 0.0;
        haufen.push(Reverse((0u32, a)));
        while let Some(Reverse((t, k))) = haufen.pop() {
            if k == z {
                break;
            }
            if t as f32 > zeit[k as usize] * 10.0 + 1.0 {
                continue;
            }
            for x in self.knoten[k as usize].arme.iter().filter(|x| gut[x.kante as usize]) {
                let e = &self.kanten[x.kante as usize];
                let tempo = match e.rang { 0..=1 => 28.0, 2 => 22.0, 3 => 18.0, 4 => 12.0, 5 => 10.0, 6 => 8.0, _ => 5.0 };
                let n = e.knoten[usize::from(!x.hinten)];
                let t = zeit[k as usize] + e.lang() / tempo + 1.5;
                if t < zeit[n as usize] {
                    zeit[n as usize] = t;
                    her[n as usize] = Some((x.kante, !x.hinten));
                    haufen.push(Reverse(((t * 10.0) as u32, n)));
                }
            }
        }
        let mut weg = Vec::new();
        let mut k = z;
        while k != a {
            let Some((e, vor)) = her[k as usize] else { return Vec::new() };
            weg.push((e, vor));
            k = self.kanten[e as usize].knoten[usize::from(!vor)];
        }
        weg.reverse();
        weg
    }

    /// the line a driver follows on a route: in his lane, a point every `je` m, none inside junctions but where he goes through
    pub fn linie(&self, route: &[(u32, bool)], je: f32) -> Vec<P> {
        let mut out: Vec<P> = Vec::new();
        for (i, &(e, vor)) in route.iter().enumerate() {
            let k = &self.kanten[e as usize];
            let lang = k.lang();
            // (a little into the junctions: the bend between two arms is round)
            let (a, b) = (if i == 0 { 0.0 } else { (k.ab[usize::from(!vor)] * 0.9).min(0.45 * lang) }, if i + 1 == route.len() { lang } else { lang - (k.ab[usize::from(vor)] * 0.9).min(0.45 * lang) });
            let n = ((b - a).max(0.0) / je) as usize + 1;
            for q in 0..=n {
                let t = a + (b - a) * q as f32 / n as f32;
                let s = if vor { t } else { lang - t };
                let ab = k.spur(s, vor);
                let p = plus(k.um, k.ort(s, if vor { ab } else { -ab }));
                if out.last().is_none_or(|l| abstand(*l, p) > 0.4 * je) {
                    out.push(p);
                }
            }
            // ---- round an island: to the right of it, as far as the next arm
            let kn = &self.knoten[k.knoten[usize::from(vor)] as usize];
            if let Some(&(e, vor_n)) = route.get(i + 1) && kn.insel > 0.0 {
                let winkel = |e: u32, hinten: bool| { let d = form::Blick { k: &self.kanten[e as usize], hinten }.weg(); crate::math::atan2(d.1, d.0) };
                let (wa, wb) = (winkel(route[i].0, vor), winkel(e, !vor_n));
                let mut d = wa - wb;
                if d <= 0.05 {
                    d += core::f32::consts::TAU;
                }
                let r = 0.5 * (kn.insel + form::KREISEL[0]);
                let (von, bis) = (0.4, d - 0.4);
                let n = ((bis - von).max(0.0) * r / je) as usize + 1;
                for q in 0..=n {
                    let w = wa - (von + (bis - von).max(0.0) * q as f32 / n as f32);
                    out.push(plus(kn.um, hin(kn.p, richtung(w), r)));
                }
            }
        }
        out
    }
}

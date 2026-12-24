//! Kilometres of viaduct along a hillside: a line that climbs as steeply as it may and still lies high over the land, because the grid it was looked for on
//! (gitter.rs) knows slopes from step to step, not how high the way as a whole gets.  It shows only once the net has its heights.  Then the stretch it lies on
//! is looked for once more, nowhere steeper than a train or a lorry climbs, not from a junction that itself lies on a bridge: longer along the slope, through the
//! mountain, or to another place of the net.  Of what is tried the best stays, and nothing if none of it is better.  Most lands have no such place.

use crate::gitter::{weit, Gitter, Planer, M};
use crate::netz::{ladehof, Klasse, Netz};
use crate::orte::{Ort, OrtArt};
use crate::typen::P;
use crate::wege::pruefen::{viadukte, Fund};
use crate::Werk;
use alloc::vec;
use alloc::vec::Vec;

/// so far to both sides of it the stretch reaches at first (m)
const KURZ: f32 = 2600.0;
/// at most so many places are gone over
const RUNDEN: usize = 6;

impl Gitter {
    /// takes a stretch of ways of one kind (0 roads, 1 motorways, 2 railways) out of the grid; what is known of how near others lie stays a little too much
    fn herausnehmen(&mut self, v: &[usize], lage: usize) {
        for w in v.windows(2) {
            let (dx, dz) = ((w[1] as i32 % self.nx) - (w[0] as i32 % self.nx), (w[1] as i32 / self.nx) - (w[0] as i32 / self.nx));
            let Some(r) = crate::gitter::RICHTUNG.iter().position(|&q| q == (dx, dz)) else { continue };
            for k in klassen(lage) {
                self.kanten[*k as usize][w[0]] &= !(1 << r);
                self.kanten[*k as usize][w[1]] &= !(1 << ((r + 4) & 7));
            }
        }
        for &k in v {
            let (i, j) = (k as i32 % self.nx, k as i32 / self.nx);
            for (a, b) in (-2..=2i32).flat_map(|a| (-2..=2i32).map(move |b| (i + a, j + b))) {
                if a < 2 || b < 2 || a >= self.nx - 2 || b >= self.nz - 2 {
                    continue;
                }
                let n = (b * self.nx + a) as usize;
                let nah = (-2..=2i32).flat_map(|a| (-2..=2i32).map(move |b| (a, b))).filter(|(a, b)| self.wege_an((n as i32 + b * self.nx + a) as usize, lage) != 0).map(|(a, b)| 3 - a.abs().max(b.abs()) as u8).max();
                self.nahe[lage][n] = nah.unwrap_or(0);
            }
        }
    }

    /// the stretch of a way a place lies on: from it to both sides, to a junction, an end, a node of `halt`; no farther than `hoechstens`
    fn strang(&self, p: P, klasse: Klasse, lage: usize, halt: &dyn Fn(usize) -> bool, hoechstens: f32) -> Vec<usize> {
        let k0 = self.i(p) as i32;
        let da = |k: usize| self.kanten[klasse as usize][k] != 0 && self.wege_an(k, lage).count_ones() == 2 && !halt(k);
        let q = 14i32;
        let Some(m) = (-q..=q).flat_map(|b| (-q..=q).map(move |a| (a, b))).filter(|(a, b)| {
            let (i, j) = (k0 % self.nx + a, k0 / self.nx + b);
            i > 1 && j > 1 && i < self.nx - 2 && j < self.nz - 2
        }).map(|(a, b)| (k0 + b * self.nx + a) as usize).filter(|&k| da(k)).min_by(|&a, &b| weit(self.stellen[a], p).total_cmp(&weit(self.stellen[b], p))) else { return Vec::new() };
        let mut v = vec![m];
        for _ in 0..2 {
            v.reverse();
            let mut l = 0.0;
            loop {
                let k = v[v.len() - 1];
                if v.len() > 1 && !da(k) || l > hoechstens {
                    break;
                }
                let von = if v.len() > 1 { Some(v[v.len() - 2]) } else { None };
                let w = self.wege_an(k, lage);
                let Some(n) = (0..8).filter(|r| w >> r & 1 == 1).map(|r| { let (dx, dz) = crate::gitter::RICHTUNG[r]; (k as i32 + dz * self.nx + dx) as usize }).find(|n| Some(*n) != von) else { break };
                if n == v[0] {
                    return Vec::new();
                }
                l += weit(self.stellen[k], self.stellen[n]);
                v.push(n);
            }
        }
        v
    }
}

/// the classes that share junctions
fn klassen(lage: usize) -> &'static [Klasse] {
    match lage { 0 => &crate::gitter::STRASSEN, 1 => &[Klasse::Autobahn], _ => &[Klasse::Bahn] }
}

fn schuld(v: &[Fund]) -> f32 {
    v.iter().map(|f| 600.0 + f.2).sum()
}

impl Planer<'_> {
    fn funde(&self, netz: &Netz, lage: usize) -> Vec<Fund> {
        let mut v = viadukte(netz, &|p| crate::form::genau(self.f, p.0, p.1, self.salz), self.w);
        v.retain(|f| crate::gitter::lage(f.0) == lage);
        v
    }

    /// the net as it would become; of a railway only itself (no road changes it)
    fn probe(&self, lage: usize, orte: &[Ort], werk: &Werk) -> (Netz, Vec<Ort>) {
        let mut p = self.clone();
        if lage == 2 {
            for k in p.g.kanten.iter_mut().enumerate().filter(|k| k.0 != Klasse::Bahn as usize) {
                k.1.fill(0);
            }
        }
        let mut o = orte.to_vec();
        (p.fertig(&mut o, werk), o)
    }

    /// what a stretch could be instead: a way from end to end, or from one of its ends to wherever else the net is
    fn statt(&self, v: &[usize], klasse: Klasse, lage: usize, gebaut: &[bool], hof: usize) -> Vec<Planer<'_>> {
        let (a, b) = (v[0], v[v.len() - 1]);
        let mut p = self.clone();
        let zwei = v.windows(2).all(|w| self.g.zwei[w[0]] != 0 && self.g.zwei[w[1]] != 0);
        p.g.herausnehmen(v, lage);
        // (nobody joins a way where it runs on a bridge or under the ground)
        let eigen = core::mem::replace(&mut p.g.bau[lage], gebaut.to_vec());
        p.g.sanfter = true;
        let lang: f32 = v.windows(2).map(|w| weit(self.g.stellen[w[0]], self.g.stellen[w[1]])).sum();
        let mut wege: Vec<(Vec<usize>, Vec<usize>)> = Vec::new();
        wege.push((p.g.suche(a, Some(b), klasse, 9.0 * lang + 20_000.0), core::mem::take(&mut p.g.bau_neu)));
        if lage == 2 {
            p.g.hauptnetz(hof);
            for (von, andere) in [(a, b), (b, a)] {
                if !p.g.haupt[von] && p.g.haupt[andere] {
                    wege.push((p.g.suche(von, None, klasse, 9.0 * lang + 20_000.0), core::mem::take(&mut p.g.bau_neu)));
                }
            }
        }
        p.g.sanfter = false;
        p.g.bau[lage] = eigen;
        wege.into_iter().filter(|w| !w.0.is_empty()).map(|(w, bau)| {
            let mut n = p.clone();
            n.g.bau_neu = bau;
            n.g.merken(&w, klasse);
            if zwei {
                n.g.zweigleisig(&w);
            }
            n
        }).collect()
    }

    /// a net and its places, without the viaducts that go over no valley (`orte`: the places as they were before their ways were laid)
    pub(crate) fn ohne_viadukte(mut self, orte: &[Ort], da: (Netz, Vec<Ort>), werk: &Werk) -> (Netz, Vec<Ort>) {
        let mut da = da;
        for lage in [2usize, 1, 0] {
            let mut offen = self.funde(&da.0, lage);
            if offen.is_empty() {
                continue;
            }
            let hof = orte.iter().find(|o| o.art == OrtArt::Platz).map_or(0, |o| self.g.i(ladehof(o)));
            let hof = (0..self.g.h.len()).filter(|&k| self.g.wege_an(k, 2) != 0).min_by(|&a, &b| weit(self.g.stellen[a], self.g.stellen[hof]).total_cmp(&weit(self.g.stellen[b], self.g.stellen[hof]))).unwrap_or(hof);
            let stadt: Vec<(P, f32)> = orte.iter().filter(|o| lage != 1 && if lage == 2 { matches!(o.art, OrtArt::Grossstadt | OrtArt::Stadt | OrtArt::Stuetzpunkt | OrtArt::Platz) } else { !matches!(o.art, OrtArt::Einzel) }).map(|o| ((o.x, o.z), o.radius + if lage == 2 { 250.0 } else { 3.0 * M })).collect();
            let mut umsonst: Vec<P> = Vec::new();
            let mut etwas = false;
            for _ in 0..RUNDEN {
                let Some(&(klasse, p, _)) = offen.iter().filter(|f| umsonst.iter().all(|u| weit(*u, f.1) > 700.0)).max_by(|a, b| a.2.total_cmp(&b.2)) else { break };
                let mut gebaut = self.g.bau[lage].clone();
                for s in da.0.strassen.iter().filter(|s| crate::gitter::lage(s.klasse) == lage) {
                    for i in (0..s.punkte.len()).filter(|&i| s.bruecke[i] || s.tunnel[i]) {
                        gebaut[self.g.i(s.punkte[i])] = true;
                    }
                }
                let g = &self.g;
                let halt = |k: usize| stadt.iter().any(|s| weit(s.0, g.stellen[k]) < s.1);
                let straenge = [KURZ, 40_000.0].map(|l| g.strang(p, klasse, lage, &halt, l));
                let mut best: (f32, Option<(Gitter, (Netz, Vec<Ort>), Vec<Fund>)>) = (schuld(&offen) - 300.0, None);
                for (i, v) in straenge.iter().enumerate().filter(|v| v.1.len() > 4) {
                    if i == 1 && v.len() == straenge[0].len() {
                        continue;
                    }
                    for n in self.statt(v, klasse, lage, &gebaut, hof) {
                        let netz = n.probe(lage, orte, werk);
                        let f = n.funde(&netz.0, lage);
                        if schuld(&f) < best.0 {
                            best = (schuld(&f), Some((n.g, netz, f)));
                        }
                    }
                    // (the shorter one first: if it is good all around it stays)
                    if best.0 == 0.0 {
                        break;
                    }
                }
                match best.1 {
                    Some((g, netz, f)) => (self.g, da, offen, etwas) = (g, netz, f, true),
                    None => umsonst.push(p),
                }
            }
            if etwas && lage == 2 {
                da = self.probe(0, orte, werk);
            }
        }
        da
    }
}

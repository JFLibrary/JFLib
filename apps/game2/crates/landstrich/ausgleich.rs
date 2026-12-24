//! A fair field: both sides have about as far to their first towns and to the great city in the middle, by road and by rail, and as many bridges over the
//! rivers.  Where one side has it worse its net gets what helps most: a line, a road, a bridge more (never the other one less).  Works on the planner's grid
//! (gitter.rs), before roads and lines find their places; `pruefen::spiel` measures the same on what comes of it.

use crate::gitter::{weit, Arbeit, Planer, RICHTUNG};
use crate::math::sqrt;
use crate::netz::{ladehof, Klasse, Netz};
use crate::orte::{Ort, OrtArt};
use crate::typen::P;
use crate::{Werk, MITTE};
use alloc::collections::{BTreeMap, BinaryHeap};
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Reverse;

/// so far apart (share of their mean) the sides may be here; what is built in the end is a little farther apart
const WEG: f32 = 0.05;
const BRUECKEN: f32 = 0.08;
/// at most so many lines more, so many roads, so many bridges
const MEHR: [usize; 3] = [4, 4, 14];

/// how far two numbers are apart, as a share of their mean
fn ab(v: [f32; 2]) -> f32 {
    2.0 * (v[0] - v[1]).abs() / (v[0] + v[1]).max(1.0)
}

/// a net's junctions and ends, how long the ways between them are
struct Skelett {
    /// the number of each node that is one
    nr: BTreeMap<usize, u32>,
    an: Vec<Vec<(u32, f32)>>,
}

impl Skelett {
    /// the ways from a node: the nearest first
    fn weiten(&self, von: usize) -> Vec<f32> {
        let mut d = vec![f32::MAX; self.an.len()];
        let mut haufen = BinaryHeap::new();
        if let Some(&a) = self.nr.get(&von) {
            d[a as usize] = 0.0;
            haufen.push(Reverse((0u32, a)));
        }
        while let Some(Reverse((w, k))) = haufen.pop() {
            let da = d[k as usize];
            if w > da.to_bits() {
                continue;
            }
            for &(n, l) in &self.an[k as usize] {
                if da + l < d[n as usize] {
                    d[n as usize] = da + l;
                    haufen.push(Reverse(((da + l).to_bits(), n)));
                }
            }
        }
        d
    }
}

/// what a side has: the ways to its first three towns together, to the middle
#[derive(Clone, Copy, Debug)]
struct Stand {
    drei: [f32; 2],
    mitte: [f32; 2],
}

impl Stand {
    /// (below 1: fair)
    fn wert(&self) -> f32 {
        ab(self.drei).max(ab(self.mitte)) / WEG + 0.15 * (ab(self.drei) + ab(self.mitte)) / WEG
    }
}

impl Planer<'_> {
    /// `ziele`: nodes that count as junctions
    fn skelett(&self, lage: usize, ziele: &[usize]) -> Skelett {
        let g = &self.g;
        let mut nr: BTreeMap<usize, u32> = BTreeMap::new();
        for k in 0..g.h.len() {
            let m = g.wege_an(k, lage);
            if m != 0 && m.count_ones() != 2 || ziele.contains(&k) {
                nr.insert(k, 0);
            }
        }
        for (i, v) in nr.values_mut().enumerate() {
            *v = i as u32;
        }
        let mut an: Vec<Vec<(u32, f32)>> = vec![Vec::new(); nr.len()];
        for (&k, &n) in &nr {
            for r in 0..8 {
                if g.wege_an(k, lage) >> r & 1 == 0 {
                    continue;
                }
                let (mut a, mut r, mut l) = (k, r, 0.0);
                // (a ring without a junction has no end: it is not asked for)
                let e = loop {
                    let b = (a as i32 + RICHTUNG[r].1 * g.nx + RICHTUNG[r].0) as usize;
                    l += weit(g.stellen[a], g.stellen[b]);
                    if let Some(&e) = nr.get(&b) {
                        break Some(e);
                    }
                    let her = (r + 4) & 7;
                    let Some(w) = (0..8).find(|&w| w != her && g.wege_an(b, lage) >> w & 1 == 1) else { break None };
                    (a, r) = (b, w);
                };
                if let Some(e) = e.filter(|&e| e != n) {
                    an[n as usize].push((e, l));
                }
            }
        }
        Skelett { nr, an }
    }

    /// the state of a net: `hof`: where each side begins, `orte`: each side's towns, `m`: the middle
    fn stand(&self, lage: usize, hof: [usize; 2], orte: &[Vec<usize>; 2], m: usize) -> (Stand, Skelett, [Vec<f32>; 2]) {
        let mut ziele: Vec<usize> = hof.to_vec();
        ziele.extend(orte.iter().flatten());
        ziele.push(m);
        let s = self.skelett(lage, &ziele);
        let d = hof.map(|h| s.weiten(h));
        let an = |k: usize, z: usize| s.nr.get(&z).map_or(f32::MAX, |&n| d[k][n as usize]).min(400_000.0);
        let drei = [0, 1].map(|k| { let mut v: Vec<f32> = orte[k].iter().map(|&z| an(k, z)).collect(); v.sort_by(f32::total_cmp); v.iter().take(3).sum() });
        let stand = Stand { drei, mitte: [an(0, m), an(1, m)] };
        (stand, s, d)
    }

    /// one line or road after another where it helps most, until both sides have about as far
    fn ausgleichen(&mut self, klasse: Klasse, hof: [P; 2], staedte: &[(P, usize)], mitte: P, mehr: usize, werk: &Werk) {
        let lage = crate::gitter::lage(klasse);
        let hof = hof.map(|p| self.g.i(p));
        let m = self.g.i(mitte);
        let orte: [Vec<usize>; 2] = [0, 1].map(|s| staedte.iter().filter(|t| t.1 == s).map(|t| self.g.i(t.0)).collect());
        // (what did not help does not help later)
        let mut umsonst: Vec<(usize, usize)> = Vec::new();
        for _ in 0..mehr {
            let (jetzt, sk, d) = self.stand(lage, hof, &orte, m);
            if ab(jetzt.drei) < WEG && ab(jetzt.mitte) < WEG {
                break;
            }
            // ---- whom would a straight line between two of the places help: guessed with its length, the best of them are tried
            let mut wer: Vec<(f32, usize, usize)> = Vec::new();
            for s in 0..2 {
                if jetzt.drei[s] <= jetzt.drei[1 - s] && jetzt.mitte[s] <= jetzt.mitte[1 - s] {
                    continue;
                }
                let mut p: Vec<usize> = vec![hof[s], m];
                p.extend(&orte[s]);
                let weiten: Vec<Vec<f32>> = p.iter().map(|&k| sk.weiten(k)).collect();
                let an = |v: &[f32], z: usize| sk.nr.get(&z).map_or(f32::MAX, |&n| v[n as usize]);
                for a in 0..p.len() {
                    for b in 0..p.len() {
                        let l = 1.12 * weit(self.g.stellen[p[a]], self.g.stellen[p[b]]);
                        let da = an(&d[s], p[a]);
                        if a == b || l > 62_000.0 || da == f32::MAX || da + l > an(&d[s], p[b]) - 1200.0 {
                            continue;
                        }
                        let neu = |z: usize| an(&d[s], z).min(da + l + an(&weiten[b], z));
                        let mut v: Vec<f32> = orte[s].iter().map(|&z| neu(z)).collect();
                        v.sort_by(f32::total_cmp);
                        let mut st = jetzt;
                        (st.drei[s], st.mitte[s]) = (v.iter().take(3).sum(), neu(m));
                        // (a short one rather than a long one)
                        wer.push((st.wert() + l / 160_000.0, p[a], p[b]));
                    }
                }
            }
            wer.sort_by(|a, b| a.0.total_cmp(&b.0).then((a.1, a.2).cmp(&(b.1, b.2))));
            wer.retain(|w| !umsonst.contains(&(w.1, w.2)));
            wer.truncate(6);
            // ---- built for a trial each
            let alt = (self.g.kanten[klasse as usize].clone(), self.g.nahe[lage].clone(), self.g.bau[lage].clone());
            let mut best = (jetzt.wert() - 0.3, Vec::new(), Vec::new());
            self.g.eigen = true;
            let g = &self.g;
            let wege = werk.alle(wer.len(), &|k| g.weg(&mut Arbeit::default(), wer[k].1, Some(wer[k].2), klasse, 9.0 * weit(g.stellen[wer[k].1], g.stellen[wer[k].2]) + 12_000.0));
            self.g.eigen = false;
            for ((_, a, b), (w, bau)) in wer.into_iter().zip(wege) {
                if w.is_empty() {
                    umsonst.push((a, b));
                    continue;
                }
                self.g.bau_neu = bau;
                self.g.merken(&w, klasse);
                let neu = self.stand(lage, hof, &orte, m).0.wert();
                if neu > jetzt.wert() - 0.1 {
                    umsonst.push((a, b));
                }
                if neu < best.0 {
                    best = (neu, w, self.g.bau_neu.clone());
                }
                self.g.kanten[klasse as usize].clone_from(&alt.0);
                self.g.nahe[lage].clone_from(&alt.1);
                self.g.bau[lage].clone_from(&alt.2);
            }
            if best.1.is_empty() {
                break;
            }
            self.g.bau_neu = best.2;
            self.g.merken(&best.1, klasse);
        }
    }

    /// the railway (after Planer::bahn): from both loading yards
    pub fn bahn_ausgleichen(&mut self, orte: &[Ort], werk: &Werk) {
        let hof: Vec<P> = orte.iter().filter(|o| o.art == OrtArt::Platz).map(ladehof).collect();
        let Some(m) = crate::orte::mitte(orte) else { return };
        if hof.len() != 2 {
            return;
        }
        // (a place's station: where a line goes by next to its middle)
        let halt = |s: &Self, o: &Ort| -> Option<P> {
            let g = &s.g;
            let (k, q) = (g.i((o.x, o.z)) as i32, (o.radius / crate::gitter::M) as i32 + 2);
            let mut best = (o.radius + 120.0, None);
            for (a, b) in (-q..=q).flat_map(|a| (-q..=q).map(move |b| (a, b))) {
                let (i, j) = (k % g.nx + a, k / g.nx + b);
                if i > 0 && j > 0 && i < g.nx - 1 && j < g.nz - 1 {
                    let n = (j * g.nx + i) as usize;
                    let d = weit(g.stellen[n], (o.x, o.z));
                    if g.wege_an(n, 2) != 0 && d < best.0 {
                        best = (d, Some(g.stellen[n]));
                    }
                }
            }
            best.1
        };
        let staedte: Vec<(P, usize)> = orte.iter().enumerate().filter(|(i, o)| *i != m && matches!(o.art, OrtArt::Grossstadt | OrtArt::Stadt)).filter_map(|(_, o)| halt(self, o).map(|p| (p, usize::from(o.x > MITTE)))).collect();
        let Some(mp) = halt(self, &orte[m]) else { return };
        let hof = [hof[0], hof[1]].map(|h| { let g = &self.g; let k = g.i(h); if g.wege_an(k, 2) != 0 { h } else { g.stellen[(0..g.h.len()).filter(|&n| g.wege_an(n, 2) != 0).min_by(|&a, &b| weit(g.stellen[a], h).total_cmp(&weit(g.stellen[b], h))).unwrap_or(k)] } });
        self.ausgleichen(Klasse::Bahn, hof, &staedte, mp, MEHR[0], werk);
    }

    /// the roads (after Planer::landstrassen): from both barracks' gates
    pub fn strassen_ausgleichen(&mut self, orte: &[Ort], werk: &Werk) {
        let tore: Vec<P> = orte.iter().filter(|o| o.art == OrtArt::Platz).map(crate::netz::tor).collect();
        let Some(m) = crate::orte::mitte(orte) else { return };
        if tore.len() != 2 {
            return;
        }
        let staedte: Vec<(P, usize)> = orte.iter().enumerate().filter(|(i, o)| *i != m && matches!(o.art, OrtArt::Grossstadt | OrtArt::Stadt)).map(|(_, o)| ((o.x, o.z), usize::from(o.x > MITTE))).collect();
        self.ausgleichen(Klasse::Haupt, [tore[0], tore[1]], &staedte, (orte[m].x, orte[m].z), MEHR[1], werk);
    }

    /// where a step of the grid goes over a river (one that counts: wider than 12 m)
    fn ueber_fluss(&self, a: usize, b: usize) -> bool {
        let (p, q) = (self.g.stellen[a], self.g.stellen[b]);
        (0..12).any(|i| { let t = (i as f32 + 0.5) / 12.0; self.w.fluss(p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t).is_some_and(|f| f[0] < 0.0 && f[2] > 6.0) })
    }

    /// the bridges of the roads and motorways over rivers on each side: steps over water that hang together are one
    fn flussbruecken(&self) -> [i32; 2] {
        let g = &self.g;
        let mut zahl = [0; 2];
        let mut nass: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for lage in [0, 1] {
            nass.clear();
            for k in 0..g.h.len() {
                // (a forest road's is none)
                let m = if lage == 1 { g.wege_an(k, 1) } else { [Klasse::Haupt, Klasse::Neben, Klasse::Weg].iter().fold(0, |m, &c| m | g.kanten[c as usize][k]) };
                for r in (0..4).filter(|r| m >> r & 1 == 1) {
                    let n = (k as i32 + RICHTUNG[r].1 * g.nx + RICHTUNG[r].0) as usize;
                    // (only near water: the grid knows)
                    if (g.quer[k] > 0.0 || g.quer[n] > 0.0 || self.w.fluss(g.stellen[k].0, g.stellen[k].1).is_some()) && self.ueber_fluss(k, n) {
                        nass.entry(k).or_default().push(n);
                        nass.entry(n).or_default().push(k);
                    }
                }
            }
            while let Some((k, v)) = nass.pop_first() {
                zahl[usize::from(g.stellen[k].0 > MITTE)] += 1;
                let mut offen = v;
                while let Some(n) = offen.pop() {
                    if let Some(v) = nass.remove(&n) {
                        offen.extend(v);
                    }
                }
            }
        }
        zahl
    }

    /// the whole net at last (Planer::fertig), with about as many bridges over rivers on both sides: tried, counted, the side with fewer gets more; then without
    /// viaducts where no valley is (viadukte.rs)
    pub fn fertig_ausgeglichen(mut self, orte: &mut Vec<Ort>, werk: &Werk) -> Netz {
        let mut versuche = 0;
        let probe = loop {
            let mut probe = orte.clone();
            let netz = self.clone().fertig(&mut probe, werk);
            let da = self.gebaute(&netz);
            versuche += 1;
            if versuche > 3 || ab(da.map(|z| z as f32)) < 0.11 {
                break (netz, probe);
            }
            // (what became of those on the grid: some fell away with the ways they were for)
            let hier = self.flussbruecken();
            if !self.bruecken_ausgleichen(orte, [da[0] - hier[0], da[1] - hier[1]], werk) {
                break (netz, probe);
            }
        };
        let (netz, probe) = self.ohne_viadukte(orte, probe, werk);
        *orte = probe;
        netz
    }

    /// the bridges of the roads over rivers that count, on each side (as pruefen::spiel does it)
    fn gebaute(&self, netz: &Netz) -> [i32; 2] {
        let mut zahl = [0; 2];
        for b in netz.bruecken.iter().filter(|b| matches!(b.klasse, Klasse::Autobahn | Klasse::Haupt | Klasse::Neben | Klasse::Weg)) {
            let p = b.linie[b.linie.len() / 2].0;
            if self.w.fluss(p.0, p.1).is_some_and(|q| q[0] < 0.0 && q[2] > 6.0) {
                zahl[usize::from(p.0 > MITTE)] += 1;
            }
        }
        zahl
    }

    /// bridges where they are missed most: between places on both banks that have a long way round to each other (`dazu`: so many more than on the grid
    /// each side has in the end) -> is there one more
    fn bruecken_ausgleichen(&mut self, orte: &[Ort], dazu: [i32; 2], werk: &Werk) -> bool {
        let zaehlen = |s: &Self| { let z = s.flussbruecken(); [z[0] + dazu[0], z[1] + dazu[1]] };
        let mut zahl = zaehlen(self);
        let mut mehr = false;
        let mut versucht: Vec<(usize, usize)> = Vec::new();
        // (each side's places, for each of them those near by with water between)
        let seiten: [(Vec<P>, Vec<usize>, Vec<Vec<usize>>); 2] = [0, 1].map(|s| {
            let da: Vec<P> = orte.iter().filter(|o| matches!(o.art, OrtArt::Grossstadt | OrtArt::Stadt | OrtArt::Dorf | OrtArt::Weiler) && usize::from(o.x > MITTE) == s && crate::tiefe(o.x) > 0.0).map(|o| (o.x, o.z)).collect();
            let kn: Vec<usize> = da.iter().map(|&p| self.g.i(p)).collect();
            let g = &*self;
            let nah = werk.alle(da.len(), &|a| (a + 1..da.len()).filter(|&b| weit(da[a], da[b]) < 7500.0 && g.wasser_zwischen(da[a], da[b])).collect());
            (da, kn, nah)
        });
        for _ in 0..3 * MEHR[2] {
            let s = usize::from(zahl[1] < zahl[0]);
            if ab(zahl.map(|z| z as f32)) < BRUECKEN {
                break;
            }
            let (da, kn, nah) = &seiten[s];
            let sk = self.skelett(0, kn);
            // ---- the pair with water between them and the longest way round for how near they are
            let versucht_da = &versucht;
            let beste = werk.alle(da.len(), &|a| {
                let mut best = (1.35f32, 0, 0);
                let nah: Vec<usize> = nah[a].iter().copied().filter(|&b| !versucht_da.contains(&(kn[a], kn[b]))).collect();
                if nah.is_empty() {
                    return best;
                }
                let d = sk.weiten(kn[a]);
                for b in nah {
                    let l = weit(da[a], da[b]).max(800.0);
                    let w = sk.nr.get(&kn[b]).map_or(f32::MAX, |&n| d[n as usize]).min(60_000.0) / l;
                    if w > best.0 {
                        best = (w, kn[a], kn[b]);
                    }
                }
                best
            });
            let best = beste.into_iter().fold((1.35f32, 0, 0), |s, b| if b.0 > s.0 { b } else { s });
            let (_, a, b) = best;
            if a == b {
                break;
            }
            versucht.push((a, b));
            self.g.eigen = true;
            let w = self.g.suche(a, Some(b), Klasse::Neben, 6.0 * weit(self.g.stellen[a], self.g.stellen[b]) + 6000.0);
            self.g.eigen = false;
            if w.is_empty() {
                continue;
            }
            let alt = (self.g.kanten.clone(), self.g.nahe[0].clone(), self.g.bau[0].clone());
            self.g.merken(&w, Klasse::Neben);
            let neu = zaehlen(self);
            if neu[s] <= zahl[s] || neu[s] > zahl[1 - s] + 2 {
                (self.g.kanten, self.g.nahe[0], self.g.bau[0]) = alt;
                continue;
            }
            zahl = neu;
            mehr = true;
        }
        mehr
    }

    /// does a river that counts lie between two places
    fn wasser_zwischen(&self, a: P, b: P) -> bool {
        let l = sqrt((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1));
        let n = (l / 45.0) as i32 + 1;
        (0..=n).any(|i| { let t = i as f32 / n as f32; self.w.fluss(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t).is_some_and(|f| f[0] < 12.0 && f[2] > 6.0) })
    }
}

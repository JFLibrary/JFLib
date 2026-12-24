//! From the routes over the net (gitter.rs) to lines as one builds them: where roads come into the places, no two side by side, no loops of a few
//! hundred metres, no stubs; then every point of the net's ways finds its place at once: long bends where the class asks for them, side roads that
//! meet the others squarely, crossings of railways and motorways that are not too slanting.  Points at junctions are shared, so what met on the net
//! meets still.

use crate::form::Feld;
use crate::gitter::{lage, Gitter, Planer, M, RANDNETZ, RICHTUNG, STRASSEN};
use crate::netz::{tor, Linie, Netz, AUSFAHRT};
use crate::noise::floor_i;
use crate::orte::{Ort, OrtArt};
use crate::siedlung::geo::*;
use crate::typen::{Klasse, P};
use crate::wasser::Wasser;
use crate::{Verzeichnis, X0, X1, Z0, Z1, RAND};
use alloc::collections::{BTreeMap, BinaryHeap};
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Reverse;

const KEINER: u32 = u32::MAX;

/// how wide a way of this kind is, so as to compare them: the better first
fn besser(a: Klasse, b: Klasse) -> bool {
    a < b
}

/// so near to each other two roads do not come into a place: they have met before
fn eng(a: OrtArt) -> f32 {
    match a { OrtArt::Stuetzpunkt => 700.0, OrtArt::Grossstadt => 270.0, OrtArt::Stadt => 150.0, OrtArt::Dorf => 110.0, _ => 90.0 }
}

fn eigener_kreis(o: &Ort) -> bool {
    !matches!(o.art, OrtArt::Platz | OrtArt::Einzel)
}

// ---- on the net itself

impl Gitter {
    fn ohne_kante(&mut self, k: usize, r: usize, lagen: &[Klasse]) {
        let (dx, dz) = RICHTUNG[r];
        let n = (k as i32 + dz * self.nx + dx) as usize;
        for &c in lagen {
            self.kanten[c as usize][k] &= !(1 << r);
            self.kanten[c as usize][n] &= !(1 << ((r + 4) & 7));
        }
    }

    fn nachbar(&self, k: usize, r: usize) -> usize {
        let (dx, dz) = RICHTUNG[r];
        (k as i32 + dz * self.nx + dx) as usize
    }

    fn klasse_der(&self, k: usize, r: usize) -> Option<Klasse> {
        STRASSEN.iter().copied().find(|&c| self.kanten[c as usize][k] >> r & 1 == 1)
    }

    /// a chain of edges from a node on in a direction, as long as nothing joins: its nodes, its directions
    fn kette(&self, k: usize, r: usize, halt: &[bool]) -> (Vec<usize>, Vec<usize>) {
        let (mut v, mut d) = (vec![k], vec![r]);
        let mut n = self.nachbar(k, r);
        let mut her = (r + 4) & 7;
        loop {
            v.push(n);
            let m = self.wege_an(n, 0);
            if m.count_ones() != 2 || halt[n] || n == k || v.len() > 3000 {
                break;
            }
            let weiter = (m & !(1 << her)).trailing_zeros() as usize;
            if weiter > 7 {
                break;
            }
            d.push(weiter);
            n = self.nachbar(n, weiter);
            her = (weiter + 4) & 7;
        }
        (v, d)
    }

    fn lang(&self, v: &[usize]) -> f32 {
        v.windows(2).map(|w| abstand(self.stellen[w[0]], self.stellen[w[1]])).sum()
    }
}

impl Planer<'_> {
    /// where each place's roads come in: two that would do so side by side meet outside.  Inside of its circle nothing is left of the region's net
    fn einfahrten_ordnen(&mut self, orte: &[Ort], innen: &[u16]) {
        for (nr, o) in orte.iter().enumerate().filter(|o| eigener_kreis(o.1)) {
            let r = o.rand();
            let q = (r / M) as i32 + 3;
            let k0 = self.g.i((o.x, o.z)) as i32;
            let (a0, b0) = (k0 % self.g.nx, k0 / self.g.nx);
            let mut drinnen: Vec<usize> = Vec::new();
            for b in (b0 - q).max(1)..=(b0 + q).min(self.g.nz - 2) {
                for a in (a0 - q).max(1)..=(a0 + q).min(self.g.nx - 2) {
                    let k = (b * self.g.nx + a) as usize;
                    if innen[k] == nr as u16 + 1 {
                        drinnen.push(k);
                    }
                }
            }
            // ---- the edges that come in: from which node outside, which way, where, how good
            let mut ein: Vec<(f32, usize, usize, P, Klasse)> = Vec::new();
            for &k in &drinnen {
                for r8 in 0..8 {
                    let Some(kl) = self.g.klasse_der(k, r8) else { continue };
                    let n = self.g.nachbar(k, r8);
                    if innen[n] == nr as u16 + 1 {
                        continue;
                    }
                    let p = am_kreis(self.g.stellen[n], self.g.stellen[k], (o.x, o.z), r);
                    ein.push((crate::math::atan2(p.1 - o.z, p.0 - o.x), n, (r8 + 4) & 7, p, kl));
                }
            }
            for &k in &drinnen {
                self.g.quer[k] = -1.0;
            }
            ein.sort_by(|a, b| a.0.total_cmp(&b.0));
            let eng = eng(o.art);
            for _ in 0..ein.len() {
                let n = ein.len();
                if n < 2 {
                    break;
                }
                let Some(i) = (0..n).filter(|&i| abstand(ein[i].3, ein[(i + 1) % n].3) < eng).min_by(|&i, &j| abstand(ein[i].3, ein[(i + 1) % n].3).total_cmp(&abstand(ein[j].3, ein[(j + 1) % n].3))) else { break };
                let j = (i + 1) % n;
                // (the lesser one gives way; it goes on to the other's last node outside)
                let (weg, bleibt) = if besser(ein[i].4, ein[j].4) { (j, i) } else { (i, j) };
                let (w, b) = (ein[weg], ein[bleibt]);
                self.g.ohne_kante(w.1, w.2, &STRASSEN);
                if w.1 != b.1 {
                    let v = self.g.suche(w.1, Some(b.1), w.4, 6000.0);
                    if v.is_empty() {
                        self.g.merken(&[w.1, self.g.nachbar(w.1, w.2)], w.4);
                        // (no way round: both come in)
                        ein[weg].3 = (f32::MAX, 0.0);
                        ein.retain(|e| e.3.0 < f32::MAX);
                        continue;
                    }
                    self.g.merken(&v, w.4);
                }
                ein.remove(weg);
            }
        }
        for (k, &o) in innen.iter().enumerate() {
            if o == 0 {
                continue;
            }
            // (edges that stay inside; those over the circle's edge are the ways in)
            for r in 0..8 {
                if self.g.klasse_der(k, r).is_some() && innen[self.g.nachbar(k, r)] == o {
                    self.g.ohne_kante(k, r, &STRASSEN);
                }
            }
        }
    }

    /// takes away loops of a few hundred metres and ends that lead nowhere
    fn ausputzen(&mut self, innen: &[u16], ziele: &[bool]) {
        for runde in 0..6 {
            let n = self.g.h.len();
            let mut beruehrt = vec![false; n];
            // ---- the chains between junctions
            let halt: Vec<bool> = (0..n).map(|k| ziele[k] || innen[k] != 0).collect();
            let mut ketten: Vec<(Klasse, f32, Vec<usize>, Vec<usize>)> = Vec::new();
            for k in 0..n {
                let m = self.g.wege_an(k, 0);
                if m == 0 || m.count_ones() == 2 && !halt[k] {
                    continue;
                }
                for r in 0..8 {
                    if m >> r & 1 == 0 {
                        continue;
                    }
                    let (v, d) = self.g.kette(k, r, &halt);
                    let e = v[v.len() - 1];
                    if e < k || e == k && v.len() < 3 {
                        continue;
                    }
                    let kl = d.iter().zip(&v).filter_map(|(&r, &k)| self.g.klasse_der(k, r)).max().unwrap_or(Klasse::Waldweg);
                    let l = self.g.lang(&v);
                    if l < 1100.0 {
                        ketten.push((kl, l, v, d));
                    }
                }
            }
            ketten.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)).then(a.2[0].cmp(&b.2[0])));
            let mut etwas = false;
            for (kl, l, v, d) in ketten {
                let (a, e) = (v[0], v[v.len() - 1]);
                if beruehrt[a] || beruehrt[e] {
                    continue;
                }
                let lose = |k: usize| self.g.wege_an(k, 0).count_ones() == 1 && !halt[k];
                let weg = if lose(a) || lose(e) {
                    l < if kl == Klasse::Waldweg { 260.0 } else { 420.0 }
                } else if a == e {
                    true
                } else {
                    // (another way from end to end that is hardly longer, and no worse if this one matters)
                    let grenze = 1.35 * l + 260.0;
                    kl > Klasse::Haupt && self.umweg(a, e, &v, grenze, if kl <= Klasse::Neben { kl } else { Klasse::Waldweg })
                };
                if weg {
                    for (&k, &r) in v.iter().zip(&d) {
                        self.g.ohne_kante(k, r, &STRASSEN);
                    }
                    (beruehrt[a], beruehrt[e], etwas) = (true, true, true);
                }
            }
            if !etwas && runde > 0 {
                break;
            }
        }
    }

    /// is there a way from a to e no longer than `grenze` that is not the chain v, nowhere worse than a class
    fn umweg(&self, a: usize, e: usize, v: &[usize], grenze: f32, schlechtest: Klasse) -> bool {
        let g = &self.g;
        let mut wert: BTreeMap<usize, f32> = BTreeMap::new();
        let mut heap = BinaryHeap::new();
        wert.insert(a, 0.0);
        heap.push(Reverse((0u32, a)));
        let verboten = |x: usize, y: usize| v.windows(2).any(|w| (w[0] == x && w[1] == y) || (w[0] == y && w[1] == x));
        while let Some(Reverse((w, k))) = heap.pop() {
            if k == e {
                return true;
            }
            let wk = wert[&k];
            if w > (8.0 * wk) as u32 + 1 {
                continue;
            }
            for r in 0..8 {
                let Some(kl) = g.klasse_der(k, r) else { continue };
                let n = g.nachbar(k, r);
                if kl > schlechtest || verboten(k, n) {
                    continue;
                }
                let x = wk + abstand(g.stellen[k], g.stellen[n]);
                if x < grenze && wert.get(&n).is_none_or(|y| x < *y) {
                    wert.insert(n, x);
                    heap.push(Reverse(((8.0 * x) as u32, n)));
                }
            }
        }
        false
    }
}

/// where the way from outside to inside crosses a circle
fn am_kreis(aussen: P, innen: P, m: P, r: f32) -> P {
    let (mut a, mut b) = (aussen, innen);
    for _ in 0..14 {
        let q = mi(a, b, 0.5);
        if abstand(q, m) < r { b = q } else { a = q }
    }
    b
}

// ---- the lines while they find their place

#[derive(Clone, Debug)]
struct Punkt {
    p: P,
    fest: bool,
    /// neighbours: which, by what, how many tracks
    an: Vec<(u32, Klasse, u8)>,
    /// the two that go through here (KEINER: none)
    durch: [u32; 2],
    /// a junction even if one way alone goes through (a barracks' gate)
    immer: bool,
}

/// how often a class is made smoother
fn runden(k: Klasse) -> i32 {
    match k { Klasse::Autobahn => 40, Klasse::Bahn => 52, Klasse::Haupt => 16, Klasse::Neben => 9, Klasse::Waldweg => 3, _ => 5 }
}

struct Zuege {
    v: Vec<Punkt>,
    /// so high the land is at each point where the route was found (NAN: it need not stay there): a railway, a motorway keeps to that height along a slope
    /// while its bends get longer, or it would end half in the mountain, half in the air
    soll: Vec<f32>,
}

impl Zuege {
    fn dazu(&mut self, p: P, fest: bool) -> u32 {
        self.v.push(Punkt { p, fest, an: Vec::new(), durch: [KEINER; 2], immer: false });
        self.soll.push(f32::NAN);
        self.v.len() as u32 - 1
    }

    fn kante(&mut self, a: u32, b: u32, k: Klasse, gleise: u8) {
        self.v[a as usize].an.push((b, k, gleise));
        self.v[b as usize].an.push((a, k, gleise));
    }

    /// who goes through each point: the best class, then the straightest
    fn durch(&mut self) {
        for i in 0..self.v.len() {
            let q = &self.v[i];
            let mut best = (f32::MAX, [KEINER; 2]);
            for (x, a) in q.an.iter().enumerate() {
                for b in &q.an[x + 1..] {
                    let c = skalar(einheit(minus(self.v[a.0 as usize].p, q.p)), einheit(minus(self.v[b.0 as usize].p, q.p)));
                    if q.an.len() > 2 && c > -0.35 {
                        continue;
                    }
                    let w = 4.0 * (a.1 as u8 + b.1 as u8) as f32 + if a.1 != b.1 { 3.0 } else { 0.0 } + 1.6 * c - 0.5 * (a.2 + b.2) as f32;
                    if w < best.0 {
                        best = (w, [a.0, b.0]);
                    }
                }
            }
            self.v[i].durch = best.1;
        }
    }

    /// `hindernisse`: lines of other kinds that are crossed, not joined: (their points, half their width)
    fn legen(&mut self, f: &Feld, w: &Wasser, l: usize, ringe: &Verzeichnis, orte: &[Ort], hindernisse: &[(Vec<P>, f32)]) {
        self.durch();
        const FELD: f32 = 64.0;
        let (nx, nz) = (((X1 - X0 + 2.0 * RAND) / FELD) as i32 + 1, ((Z1 - Z0 + 2.0 * RAND) / FELD) as i32 + 1);
        let feld = |p: P| (floor_i((p.1 - Z0 + RAND) / FELD).clamp(0, nz - 1) * nx + floor_i((p.0 - X0 + RAND) / FELD).clamp(0, nx - 1)) as usize;
        // (the pieces of what is crossed, by squares)
        let mut stuecke: Vec<(P, P, f32)> = Vec::new();
        for (h, b) in hindernisse {
            stuecke.extend(h.windows(2).map(|w| (w[0], w[1], *b)));
        }
        let korb = Verzeichnis::mit(100.0, &stuecke.iter().map(|s| [s.0.0.min(s.1.0) - 62.0, s.0.1.min(s.1.1) - 62.0, s.0.0.max(s.1.0) + 62.0, s.0.1.max(s.1.1) + 62.0]).collect::<Vec<_>>());
        let zahl = self.v.iter().flat_map(|q| q.an.iter().map(|a| runden(a.1))).max().unwrap_or(0).max(12);
        let klasse: Vec<Klasse> = self.v.iter().map(|q| q.an.iter().map(|a| a.1).min().unwrap_or(Klasse::Waldweg)).collect();
        for runde in 0..zahl {
            let alt: Vec<P> = self.v.iter().map(|q| q.p).collect();
            let mut neu = alt.clone();
            // ---- smoother
            for (i, q) in self.v.iter().enumerate() {
                if q.fest || q.an.len() < 2 || runden(klasse[i]) <= runde {
                    continue;
                }
                let m = if q.durch[0] != KEINER {
                    mi(alt[q.durch[0] as usize], alt[q.durch[1] as usize], 0.5)
                } else {
                    let s = q.an.iter().fold((0.0, 0.0), |s, a| plus(s, alt[a.0 as usize]));
                    mal(s, 1.0 / q.an.len() as f32)
                };
                neu[i] = mi(alt[i], m, if q.an.len() > 2 { 0.35 } else { 0.5 });
            }
            // ---- along the slope, not into it
            for (i, q) in self.v.iter().enumerate() {
                if q.fest || self.soll[i].is_nan() || runden(klasse[i]) <= runde {
                    continue;
                }
                const D: f32 = 80.0;
                let p = neu[i];
                let v = [(D, 0.0), (-D, 0.0), (0.0, D), (0.0, -D)].map(|d| f.spline(p.0 + d.0, p.1 + d.1));
                let g = ((v[0] - v[1]) / (2.0 * D), (v[2] - v[3]) / (2.0 * D));
                let steil = g.0 * g.0 + g.1 * g.1;
                let e = 0.25 * (v[0] + v[1] + v[2] + v[3]) - self.soll[i];
                if steil > 0.0004 && e.abs() > 3.0 {
                    let weit = 0.35 * (e.abs() - 3.0) * e.signum() / steil;
                    let l = crate::noise::sqrt_fast(steil);
                    let weit = (weit * l).clamp(-16.0, 16.0) / l;
                    neu[i] = minus(p, mal(g, weit));
                }
            }
            // ---- who joins does so squarely (a railway's points: along it)
            for (i, q) in self.v.iter().enumerate() {
                if q.an.len() < 3 || q.durch[0] == KEINER || l == 1 {
                    continue;
                }
                let u = einheit(minus(alt[q.durch[1] as usize], alt[q.durch[0] as usize]));
                for a in q.an.iter().filter(|a| !q.durch.contains(&a.0)) {
                    let c = a.0 as usize;
                    if self.v[c].fest || self.v[c].an.len() > 2 {
                        continue;
                    }
                    let d = minus(neu[c], neu[i]);
                    let (la, cos) = (laenge(d), skalar(einheit(d), u));
                    let n = { let n = innen(u); if skalar(n, d) < 0.0 { mal(n, -1.0) } else { n } };
                    let soll = if l == 2 {
                        if cos.abs() > 0.94 { continue }
                        plus(mal(u, 0.94 * cos.signum()), mal(n, 0.34))
                    } else {
                        if cos.abs() < 0.42 { continue }
                        plus(mal(u, 0.40 * cos.signum()), mal(n, 0.917))
                    };
                    neu[c] = mi(neu[c], hin(neu[i], soll, la), 0.35);
                }
            }
            // ---- not too slanting over what they cross, not along beside it
            if !stuecke.is_empty() {
                for i in 0..self.v.len() {
                    let p = neu[i];
                    let nah = korb.an(p.0, p.1);
                    if nah.is_empty() || self.v[i].fest {
                        continue;
                    }
                    let mut quert = false;
                    for a in &self.v[i].an {
                        let q = neu[a.0 as usize];
                        for &s in nah {
                            let s = stuecke[s as usize];
                            let Some((t, _)) = schnitt(p, q, s.0, s.1) else { continue };
                            quert = true;
                            let u = einheit(minus(s.1, s.0));
                            let d = einheit(minus(p, q));
                            let cos = skalar(d, u);
                            if cos.abs() < 0.45 || self.v[i].an.len() > 2 {
                                continue;
                            }
                            let x = mi(p, q, t);
                            let n = { let n = innen(u); if skalar(n, d) < 0.0 { mal(n, -1.0) } else { n } };
                            let soll = einheit(plus(mal(u, 0.42 * cos.signum()), mal(n, 0.907)));
                            neu[i] = mi(neu[i], hin(x, soll, abstand(p, x).max(24.0)), 0.3);
                        }
                    }
                    // (a junction stands off by itself, not at the end of a bridge or before the barriers)
                    let kreuzung = self.v[i].an.len() > 2;
                    if quert && !kreuzung {
                        continue;
                    }
                    let mut best = (f32::MAX, (0.0, 0.0), 0.0);
                    for &s in nah {
                        let s = stuecke[s as usize];
                        let (d, t) = lot(neu[i], s.0, s.1);
                        if d < best.0 {
                            best = (d, mi(s.0, s.1, t), s.2);
                        }
                    }
                    let (d, frei) = (crate::noise::sqrt_fast(best.0), best.2 + if kreuzung { 46.0 } else { 24.0 });
                    if d < frei && d > 0.5 {
                        neu[i] = hin(neu[i], einheit(minus(neu[i], best.1)), 0.4 * (frei - d));
                    }
                }
            }
            // ---- apart from others of their own kind
            if l == 0 {
                let mut felder: Vec<Vec<u32>> = vec![Vec::new(); (nx * nz) as usize];
                for (i, p) in neu.iter().enumerate() {
                    felder[feld(*p)].push(i as u32);
                }
                let weit = 46.0f32;
                let mut schub: Vec<P> = vec![(0.0, 0.0); neu.len()];
                for i in 0..neu.len() {
                    let p = neu[i];
                    let k = feld(p) as i32;
                    for z in [k, k + 1, k + nx - 1, k + nx, k + nx + 1] {
                        let Some(f) = felder.get(z as usize) else { continue };
                        for &j in f {
                            let j = j as usize;
                            if z == k && j <= i {
                                continue;
                            }
                            let d = minus(neu[j], p);
                            let a = laenge(d);
                            if a >= weit || a < 0.01 || self.v[i].an.iter().any(|x| x.0 as usize == j || self.v[x.0 as usize].an.iter().any(|y| y.0 as usize == j)) {
                                continue;
                            }
                            let s = mal(d, 0.25 * (weit - a) / a);
                            schub[i] = minus(schub[i], s);
                            schub[j] = plus(schub[j], s);
                        }
                    }
                }
                for (i, s) in schub.iter().enumerate() {
                    if !self.v[i].fest {
                        neu[i] = plus(neu[i], *s);
                    }
                }
            }
            // ---- a junction stands well before a bridge
            if l == 0 {
                for (i, q) in self.v.iter().enumerate() {
                    if q.an.len() < 3 || q.fest {
                        continue;
                    }
                    let ab = |p: P| w.fluss(p.0, p.1).filter(|f| f[2] > 1.2).map_or(64.0, |f| f[0]);
                    let d = ab(neu[i]);
                    if d < 38.0 && d > -2.0 {
                        let e = 3.0;
                        let g = (ab(plus(neu[i], (e, 0.0))) - ab(minus(neu[i], (e, 0.0))), ab(plus(neu[i], (0.0, e))) - ab(minus(neu[i], (0.0, e))));
                        if laenge(g) > 1.0 {
                            neu[i] = hin(neu[i], einheit(g), (0.4 * (38.0 - d)).min(6.0));
                        }
                    }
                }
            }
            // ---- on dry land, outside of the places
            for (i, q) in self.v.iter_mut().enumerate() {
                if q.fest {
                    continue;
                }
                let mut p = neu[i];
                if p == alt[i] {
                    continue;
                }
                if w.see(p.0, p.1).is_some_and(|s| s.0 < 26.0) && !w.see(alt[i].0, alt[i].1).is_some_and(|s| s.0 < 10.0) {
                    continue;
                }
                if l == 0 {
                    for &o in ringe.an(p.0, p.1) {
                        let o = &orte[o as usize];
                        let (d, r) = (abstand(p, (o.x, o.z)), o.rand() + 14.0);
                        if d < r {
                            p = hin((o.x, o.z), einheit(minus(p, (o.x, o.z))), r);
                        }
                    }
                }
                q.p = p;
            }
        }
        self.durch();
    }

    /// the lines that go through, as curves over their points; what lies at a junction is told with them
    fn linien(&self, nummern: &mut u32, knoten_von: &mut Vec<u32>, je: f32, lage: usize) -> Vec<Linie> {
        let v = &self.v;
        // (for each point: which neighbour goes on in which)
        let weiter = |i: u32, von: u32| -> Option<u32> {
            let q = &v[i as usize];
            let a = q.an.iter().find(|a| a.0 == von)?;
            if q.an.len() == 2 {
                let b = q.an.iter().find(|b| b.0 != von)?;
                return (b.1 == a.1 && b.2 == a.2).then_some(b.0);
            }
            let anders = |x: [u32; 2]| if x[0] == von { Some(x[1]) } else if x[1] == von { Some(x[0]) } else { None };
            let gleich = |b: u32| q.an.iter().any(|x| x.0 == b && x.1 == a.1 && x.2 == a.2);
            if let Some(b) = anders(q.durch) {
                return gleich(b).then_some(b);
            }
            // (the other two of four: straight on, too)
            let rest: Vec<u32> = q.an.iter().map(|a| a.0).filter(|a| !q.durch.contains(a)).collect();
            if rest.len() == 2 {
                let c = skalar(einheit(minus(v[rest[0] as usize].p, q.p)), einheit(minus(v[rest[1] as usize].p, q.p)));
                if c < -0.6 {
                    return anders([rest[0], rest[1]]).filter(|b| gleich(*b));
                }
            }
            None
        };
        let ist_knoten = |i: u32| { let q = &v[i as usize]; match lage { 1 => false, _ => q.immer || q.an.len() > 2 || q.an.len() == 2 && (q.an[0].1 != q.an[1].1 || q.an[0].2 != q.an[1].2) || q.an.len() == 1 } };
        knoten_von.clear();
        knoten_von.resize(v.len(), KEINER);
        for i in 0..v.len() as u32 {
            if ist_knoten(i) {
                knoten_von[i as usize] = *nummern;
                *nummern += 1;
            }
        }
        let mut getan: alloc::collections::BTreeSet<(u32, u32)> = Default::default();
        let mut out = Vec::new();
        for runde in 0..2 {
            for i in 0..v.len() as u32 {
                for a in &v[i as usize].an {
                    if getan.contains(&(i, a.0)) || runde == 0 && weiter(i, a.0).is_some() {
                        continue;
                    }
                    let mut kette = vec![i, a.0];
                    getan.insert((i, a.0));
                    getan.insert((a.0, i));
                    while let Some(n) = { let n = kette.len(); weiter(kette[n - 1], kette[n - 2]) } {
                        let e = kette[kette.len() - 1];
                        if getan.contains(&(e, n)) {
                            break;
                        }
                        getan.insert((e, n));
                        getan.insert((n, e));
                        kette.push(n);
                    }
                    out.push(self.kurve(&kette, a.1, a.2, knoten_von, je, lage));
                }
            }
        }
        out
    }

    fn kurve(&self, kette: &[u32], klasse: Klasse, gleise: u8, knoten_von: &[u32], je: f32, lage: usize) -> Linie {
        let v = &self.v;
        let n = kette.len();
        let p: Vec<P> = kette.iter().map(|&i| v[i as usize].p).collect();
        let rund = n > 3 && kette[0] == kette[n - 1];
        let mut t: Vec<P> = (0..n).map(|i| {
            let (a, b) = if rund { (p[if i == 0 { n - 2 } else { i - 1 }], p[if i == n - 1 { 1 } else { i + 1 }]) } else { (p[i.saturating_sub(1)], p[(i + 1).min(n - 1)]) };
            einheit(minus(b, a))
        }).collect();
        // (at its ends on another way: squarely away from it, a railway's along it)
        for (i, j) in [(0usize, 1usize), (n - 1, n - 2)] {
            let q = &v[kette[i] as usize];
            if rund || q.an.len() < 3 || q.durch[0] == KEINER || q.durch.contains(&kette[j]) {
                continue;
            }
            let u = einheit(minus(v[q.durch[1] as usize].p, v[q.durch[0] as usize].p));
            let d = einheit(minus(p[j], p[i]));
            let weg = if lage == 2 {
                mal(u, if skalar(u, d) < 0.0 { -1.0 } else { 1.0 })
            } else {
                let m = innen(u);
                einheit(mi(d, if skalar(m, d) < 0.0 { mal(m, -1.0) } else { m }, 0.5))
            };
            t[i] = if i == 0 { weg } else { mal(weg, -1.0) };
        }
        let mut out = vec![p[0]];
        let mut knoten = Vec::new();
        let merken = |k: &mut Vec<(u32, u32)>, i: usize, nr: usize| if knoten_von[kette[i] as usize] != KEINER { k.push((nr as u32, knoten_von[kette[i] as usize])) };
        merken(&mut knoten, 0, 0);
        for i in 1..n {
            let (a, b) = (p[i - 1], p[i]);
            let l = abstand(a, b);
            let z = ((l / je) as usize).max(1);
            for k in 1..=z {
                let s = k as f32 / z as f32;
                if k == z {
                    out.push(b);
                    break;
                }
                let (s2, s3) = (s * s, s * s * s);
                let (h0, h1, h2, h3) = (2.0 * s3 - 3.0 * s2 + 1.0, s3 - 2.0 * s2 + s, 3.0 * s2 - 2.0 * s3, s3 - s2);
                out.push((h0 * a.0 + h1 * l * t[i - 1].0 + h2 * b.0 + h3 * l * t[i].0, h0 * a.1 + h1 * l * t[i - 1].1 + h2 * b.1 + h3 * l * t[i].1));
            }
            merken(&mut knoten, i, out.len() - 1);
        }
        Linie { klasse, p: out, knoten, gleise, ..Linie::default() }
    }
}

impl Planer<'_> {
    /// the lines with their heights and bridges; every place learns where its ways come in, every single site its own beside its road
    pub fn fertig(mut self, orte: &mut [Ort], werk: &crate::Werk) -> Netz {
        let n = self.g.h.len();
        // ---- which place's circle each node lies in (0: none)
        let mut innen = vec![0u16; n];
        for (nr, o) in orte.iter().enumerate().filter(|o| eigener_kreis(o.1)) {
            let r = o.rand();
            let q = (r / M) as i32 + 3;
            let k0 = self.g.i((o.x, o.z)) as i32;
            for b in -q..=q {
                for a in -q..=q {
                    let (i, j) = (k0 % self.g.nx + a, k0 / self.g.nx + b);
                    if i > 0 && j > 0 && i < self.g.nx - 1 && j < self.g.nz - 1 {
                        let k = (j * self.g.nx + i) as usize;
                        if abstand(self.g.stellen[k], (o.x, o.z)) < r {
                            innen[k] = nr as u16 + 1;
                        }
                    }
                }
            }
        }
        self.einfahrten_ordnen(orte, &innen);
        // (what a road may end at: a single site, a barracks' gate, the region's rim)
        let mut ziele = vec![false; n];
        for o in orte.iter().filter(|o| !eigener_kreis(o)) {
            ziele[self.g.i(if o.art == OrtArt::Platz { tor(o) } else { (o.x, o.z) })] = true;
        }
        for k in 0..n {
            if am_rand(self.g.stellen[k]) {
                ziele[k] = true;
            }
        }
        self.ausputzen(&innen, &ziele);
        let ringe = Verzeichnis::neu(&orte.iter().map(|o| { let r = if eigener_kreis(o) { o.rand() + 20.0 } else { 0.0 }; if r > 0.0 { [o.x - r, o.z - r, o.x + r, o.z + r] } else { [X1 + RAND, Z1 + RAND, X1 + RAND, Z1 + RAND] } }).collect::<Vec<_>>());
        for o in orte.iter_mut() {
            o.einfahrten.clear();
            o.zufahrten.clear();
            o.gleise.clear();
        }
        let mut netz = Netz { ein: vec![Vec::new(); orte.len()], ..Netz::default() };
        let mut nummern = 0u32;
        let mut linien: Vec<Linie> = Vec::new();
        let mut hindernisse: Vec<(Vec<P>, f32)> = Vec::new();
        let mut tor_knoten = vec![KEINER; orte.len()];
        let (mut knoten_von, mut ein_punkte): (Vec<u32>, Vec<(u32, u32, Klasse)>) = Default::default();
        for l in [2usize, 1, 0] {
            // ---- the points of this kind of way
            let mut z = Zuege { v: Vec::new(), soll: Vec::new() };
            let mut nr = vec![KEINER; n];
            for k in 0..n {
                if self.g.wege_an(k, l) != 0 && (l != 0 || innen[k] == 0) {
                    // (what ends at the region's rim stays there; a road that ends at a single site may give way to a motorway)
                    let p = self.g.stellen[k];
                    nr[k] = z.dazu(p, self.g.wege_an(k, l).count_ones() == 1 && (am_rand(p) || l != 0));
                    let traegt = l != 0 || [Klasse::Haupt, Klasse::Neben].iter().any(|&c| self.g.kanten[c as usize][k] != 0);
                    if traegt && !self.g.bau[l][k] {
                        z.soll[nr[k] as usize] = self.g.sanft[usize::from(l == 0)][k];
                    }
                }
            }
            // (the roads to a barracks meet right at its gate)
            let mut tore: Vec<(usize, u32)> = Vec::new();
            if l == 0 {
                for (i, o) in orte.iter().enumerate().filter(|o| o.1.art == OrtArt::Platz) {
                    let k = nr[self.g.i(tor(o))];
                    if k != KEINER {
                        let q = &mut z.v[k as usize];
                        (q.p, q.fest, q.immer) = (tor(o), true, true);
                        tore.push((i, k));
                    }
                }
            }
            for k in 0..n {
                if nr[k] == KEINER {
                    continue;
                }
                for r in 0..8 {
                    if self.g.wege_an(k, l) >> r & 1 == 0 {
                        continue;
                    }
                    let m = self.g.nachbar(k, r);
                    let klasse = match l { 1 => Klasse::Autobahn, 2 => Klasse::Bahn, _ => self.g.klasse_der(k, r).unwrap_or(Klasse::Waldweg) };
                    if l == 0 && innen[m] != 0 {
                        // (here it comes into a place)
                        let o = innen[m] as usize - 1;
                        let ort = &orte[o];
                        let p = am_kreis(self.g.stellen[k], self.g.stellen[m], (ort.x, ort.z), ort.rand());
                        let e = z.dazu(p, true);
                        z.kante(nr[k], e, klasse, 1);
                        ein_punkte.push((e, o as u32, klasse));
                    } else if m > k && nr[m] != KEINER {
                        let gleise = if l == 2 && self.g.zwei[k] >> r & 1 == 1 { 2 } else { 1 };
                        z.kante(nr[k], nr[m], klasse, gleise);
                    }
                }
            }
            debug_assert_eq!(lage(Klasse::Bahn), 2);
            z.legen(self.f, self.w, l, &ringe, orte, &hindernisse);
            let neu = z.linien(&mut nummern, &mut knoten_von, 9.0, l);
            if l != 0 {
                hindernisse.extend(neu.iter().map(|x| (x.p.clone(), x.halb())));
            } else {
                for &(e, o, klasse) in &ein_punkte {
                    let q = &z.v[e as usize];
                    let ort = &mut orte[o as usize];
                    let d = einheit(minus(q.p, z.v[q.an[0].0 as usize].p));
                    ort.einfahrten.push((q.p.0 - ort.x, q.p.1 - ort.z));
                    ort.zufahrten.push(klasse);
                    netz.ein[o as usize].push((d, knoten_von[e as usize]));
                }
            }
            for (i, k) in tore {
                tor_knoten[i] = knoten_von[k as usize];
            }
            linien.extend(neu);
        }
        // ---- the railway goes on through a town, which hears where
        for l in linien.iter().filter(|l| l.klasse == Klasse::Bahn) {
            for o in orte.iter_mut().filter(|o| eigener_kreis(o)) {
                let r = o.rand();
                let mut teil: Vec<P> = Vec::new();
                for q in &l.p {
                    let d = (q.0 - o.x, q.1 - o.z);
                    if d.0 * d.0 + d.1 * d.1 < r * r {
                        teil.push(d);
                    } else if teil.len() > 2 {
                        o.gleise.push(core::mem::take(&mut teil));
                    } else {
                        teil.clear();
                    }
                }
                if teil.len() > 2 {
                    o.gleise.push(teil);
                }
            }
        }
        ohne_stummel(&mut linien);
        kuerzen(&mut linien);
        let mut zahl: BTreeMap<u32, u32> = BTreeMap::new();
        for k in linien.iter().flat_map(|l| &l.knoten) {
            *zahl.entry(k.1).or_insert(0) += 1;
        }
        linien.iter_mut().filter(|l| !matches!(l.klasse, Klasse::Waldweg | Klasse::Feldweg)).for_each(|l| hinaus(l, &zahl));
        self.zu_den_toren(orte, &mut linien, &mut nummern, &mut netz, &tor_knoten);
        einzelne(orte, &mut linien, &mut nummern, &mut netz, self.w, self.f);
        netz.knoten = nummern;
        netz.hoehen(self.f, self.w, self.salz, linien, werk);
        netz
    }

    /// each barracks' own road: from its gate, where the region's roads meet, through the wood in to where the area's own road ends
    fn zu_den_toren(&self, orte: &mut [Ort], linien: &mut Vec<Linie>, nummern: &mut u32, netz: &mut Netz, tore: &[u32]) {
        for (nr, o) in orte.iter_mut().enumerate().filter(|o| o.1.art == OrtArt::Platz) {
            let t = tor(o);
            let mut p = vec![t, (t.0, t.1 - 60.0), (t.0, t.1 - 160.0), (o.x + AUSFAHRT.0, o.z + AUSFAHRT.1)];
            let mut knoten = Vec::new();
            if tore[nr] != KEINER {
                knoten.push((0, tore[nr]));
            } else {
                // (no road was led here: from the nearest one)
                let mut best = (4000.0f32, usize::MAX, t);
                for (i, l) in linien.iter().enumerate().filter(|x| STRASSEN.contains(&x.1.klasse) && x.1.klasse != Klasse::Waldweg) {
                    for w in l.p.windows(2) {
                        let q = mi(w[0], w[1], lot(t, w[0], w[1]).1);
                        let d = abstand(q, t) + if q.1 < t.1 { 400.0 } else { 0.0 };
                        if d < best.0 {
                            best = (d, i, q);
                        }
                    }
                }
                if best.1 != usize::MAX {
                    let (k, q) = knoten_auf(&mut linien[best.1], best.2, nummern);
                    knoten.push((0, k));
                    p.insert(0, q);
                }
            }
            linien.push(Linie { klasse: Klasse::Haupt, p, knoten, ..Linie::default() });
            o.einfahrten = vec![(t.0 - o.x, t.1 - 160.0 - o.z)];
            o.zufahrten = vec![Klasse::Haupt];
            netz.ein[nr] = vec![((0.0, -1.0), KEINER)];
        }
    }
}

/// does the net end there because the region does
fn am_rand(p: P) -> bool {
    p.1.abs() > Z1 - RANDNETZ - 150.0
}

/// a way that ends at the northern or the southern edge goes on beyond it, a little of a bend and then straight, as far as there is land: whoever looks from the
/// air sees no end of it
fn hinaus(l: &mut Linie, zahl: &BTreeMap<u32, u32>) {
    for _ in 0..2 {
        // (its last point first)
        l.p.reverse();
        let n = l.p.len() as u32;
        l.knoten.iter_mut().for_each(|k| k.0 = n - 1 - k.0);
        l.knoten.reverse();
        l.fest.iter_mut().for_each(|k| k.0 = n - 1 - k.0);
        l.keil.reverse();
        let e = l.p[l.p.len() - 1];
        let endet = l.knoten.iter().filter(|k| k.0 == n - 1).all(|k| zahl.get(&k.1) == Some(&1));
        if !am_rand(e) || l.p.len() < 4 || l.keil[1] > 0.0 || !endet {
            continue;
        }
        let v = an_stelle(&l.p, (bogenmass(&l.p) - 70.0).max(0.0)).0;
        let (aus, mut r) = ((0.0, if e.1 < 0.0 { -1.0 } else { 1.0 }), einheit(minus(e, v)));
        let mut p = e;
        while p.1.abs() < Z1 + RAND - 160.0 {
            r = einheit(mi(r, aus, 0.045));
            p = hin(p, r, 9.0);
            l.p.push(p);
        }
        let ende = l.p.len() as u32 - 1;
        if let Some(k) = l.knoten.iter_mut().find(|k| k.0 == n - 1) {
            k.0 = ende;
        }
    }
}

/// a piece of a motorway that begins and ends on another one within two kilometres is none
fn ohne_stummel(linien: &mut Vec<Linie>) {
    let kurz = |l: &Linie| l.klasse == Klasse::Autobahn && !l.rampe && bogenmass(&l.p) < 2000.0;
    let weg: Vec<bool> = linien.iter().enumerate().map(|(i, l)| {
        kurz(l) && [l.p[0], l.p[l.p.len() - 1]].iter().all(|&e| linien.iter().enumerate().any(|(j, o)| j != i && o.klasse == Klasse::Autobahn && !o.rampe && an_linie(&o.p, e).0 < 30.0))
    }).collect();
    let mut i = 0;
    linien.retain(|_| { i += 1; !weg[i - 1] });
}

/// a road that ends right behind a motorway ends before it
fn kuerzen(linien: &mut [Linie]) {
    let auto: Vec<(P, P)> = linien.iter().filter(|l| l.klasse == Klasse::Autobahn).flat_map(|l| l.p.windows(2).map(|w| (w[0], w[1]))).collect();
    let korb = Verzeichnis::mit(100.0, &auto.iter().map(|s| [s.0.0.min(s.1.0) - 12.0, s.0.1.min(s.1.1) - 12.0, s.0.0.max(s.1.0) + 12.0, s.0.1.max(s.1.1) + 12.0]).collect::<Vec<_>>());
    let mut zahl: BTreeMap<u32, u32> = BTreeMap::new();
    for k in linien.iter().flat_map(|l| &l.knoten) {
        *zahl.entry(k.1).or_insert(0) += 1;
    }
    for l in linien.iter_mut().filter(|l| l.klasse.strasse() && l.klasse != Klasse::Autobahn) {
        for hinten in [false, true] {
            let n = l.p.len();
            let ende = if hinten { n as u32 - 1 } else { 0 };
            if !l.knoten.iter().any(|k| k.0 == ende && zahl[&k.1] == 1) {
                continue;
            }
            // (from that end inwards: where does it cross one)
            let (mut weg, mut bei) = (0.0f32, None);
            for q in 1..n {
                let (i, j) = if hinten { (n - q, n - q - 1) } else { (q - 1, q) };
                let (a, b) = (l.p[i], l.p[j]);
                if korb.an(a.0, a.1).iter().any(|&t| { let s = auto[t as usize]; schnitt(a, b, s.0, s.1).is_some() }) {
                    bei = Some(q);
                }
                weg += abstand(a, b);
                if weg > 130.0 {
                    break;
                }
            }
            let Some(q) = bei else { continue };
            // (so many points less, and what the motorway needs)
            let mut z = q;
            let mut frei = 0.0;
            while frei < 55.0 && z + 2 < n {
                let (i, j) = if hinten { (n - z, n - z - 1) } else { (z - 1, z) };
                frei += abstand(l.p[i], l.p[j]);
                z += 1;
            }
            if z + 2 >= n || l.knoten.iter().any(|k| k.0 != ende && if hinten { k.0 as usize >= n - 1 - z } else { k.0 as usize <= z }) {
                continue;
            }
            if hinten {
                l.p.truncate(n - z);
                for k in l.knoten.iter_mut().filter(|k| k.0 == ende) {
                    k.0 = (n - z - 1) as u32;
                }
            } else {
                l.p.drain(..z);
                for k in l.knoten.iter_mut() {
                    k.0 = k.0.saturating_sub(z as u32);
                }
            }
        }
    }
}

/// a junction on a line at (nearly) a place: one that is there already within 24 m, else a new one -> its number, where it lies
pub fn knoten_auf(l: &mut Linie, p: P, nummern: &mut u32) -> (u32, P) {
    if let Some(k) = l.knoten.iter().filter(|k| abstand(l.p[k.0 as usize], p) < 24.0).min_by(|a, b| abstand(l.p[a.0 as usize], p).total_cmp(&abstand(l.p[b.0 as usize], p))) {
        return (k.1, l.p[k.0 as usize]);
    }
    let mut best = (f32::MAX, 0usize, 0.0f32);
    for (i, w) in l.p.windows(2).enumerate() {
        let (d, t) = lot(p, w[0], w[1]);
        if d < best.0 {
            best = (d, i, t);
        }
    }
    let q = mi(l.p[best.1], l.p[best.1 + 1], best.2);
    let nr = if abstand(q, l.p[best.1]) < 1.5 {
        best.1
    } else if abstand(q, l.p[best.1 + 1]) < 1.5 {
        best.1 + 1
    } else {
        l.p.insert(best.1 + 1, q);
        for k in l.knoten.iter_mut().filter(|k| k.0 as usize > best.1) {
            k.0 += 1;
        }
        best.1 + 1
    };
    let k = *nummern;
    *nummern += 1;
    l.knoten.push((nr as u32, k));
    l.knoten.sort_unstable();
    (k, l.p[nr])
}

/// the single sites: each lies beside the road that goes by, or at the end of the one that leads there; its drive begins at a junction on it
fn einzelne(orte: &mut [Ort], linien: &mut [Linie], nummern: &mut u32, netz: &mut Netz, w: &Wasser, f: &crate::form::Feld) {
    let mut wo: Vec<(u32, u32)> = Vec::new();
    let mut kaesten = Vec::new();
    for (i, l) in linien.iter().enumerate().filter(|l| l.1.klasse.strasse() && l.1.klasse != Klasse::Autobahn) {
        for (k, s) in l.p.windows(2).enumerate() {
            wo.push((i as u32, k as u32));
            kaesten.push([s[0].0.min(s[1].0) - 90.0, s[0].1.min(s[1].1) - 90.0, s[0].0.max(s[1].0) + 90.0, s[0].1.max(s[1].1) + 90.0]);
        }
    }
    let korb = Verzeichnis::mit(120.0, &kaesten);
    // (the lines get new points while this goes on: their pieces are looked up as they were)
    let alt: Vec<Vec<P>> = linien.iter().map(|l| l.p.clone()).collect();
    let nah = |p: P, ohne: u32| -> (f32, u32, u32, f32) {
        let mut best = (f32::MAX, KEINER, 0, 0.0);
        for &t in korb.an(p.0, p.1) {
            let (i, k) = wo[t as usize];
            let (d, s) = lot(p, alt[i as usize][k as usize], alt[i as usize][k as usize + 1]);
            if i != ohne && d < best.0 {
                best = (d, i, k, s);
            }
        }
        best
    };
    for (nr, o) in orte.iter_mut().enumerate().filter(|o| o.1.art == OrtArt::Einzel) {
        let m = (o.x, o.z);
        let (d, i, k, s) = nah(m, KEINER);
        if i == KEINER || d > 90.0 * 90.0 {
            continue;
        }
        let l = &alt[i as usize];
        let (a, b) = (l[k as usize], l[k as usize + 1]);
        // (not at a junction: some way along the road from it)
        let ab = (0..k as usize).map(|i| abstand(l[i], l[i + 1])).sum::<f32>() + s * abstand(a, b);
        let ganz_l = bogenmass(l);
        let (x, u) = (0..15).map(|i| ab + 14.0 * ((i + 1) / 2) as f32 * if i % 2 == 0 { 1.0 } else { -1.0 }).filter(|s| *s > 0.0 && *s < ganz_l).map(|s| an_stelle(l, s)).find(|q| linien[i as usize].knoten.iter().all(|k| abstand(linien[i as usize].p[k.0 as usize], q.0) > 34.0)).unwrap_or((mi(a, b, s), einheit(minus(b, a))));
        let halb = linien[i as usize].klasse.halb();
        let ganz = l.len();
        let am_ende = if abstand(x, l[0]) < 30.0 && linien[i as usize].knoten.iter().any(|k| k.0 == 0) && !geteilt(linien, i, 0) { Some((l[0], einheit(minus(l[0], l[1.min(ganz - 1)])))) } else if abstand(x, l[ganz - 1]) < 30.0 && !geteilt(linien, i, ganz as u32 - 1) { Some((l[ganz - 1], einheit(minus(l[ganz - 1], l[ganz.saturating_sub(2)])))) } else { None };
        let r = o.rand();
        let (x, n) = match am_ende {
            Some((e, d)) => (e, d),
            None => {
                // (on that side where it is level and dry, and no other road near)
                let wert = |n: P| {
                    let q = hin(x, n, r + halb + 5.0);
                    let anders = crate::noise::sqrt_fast(nah(q, i).0);
                    8.0 * f.neigung(q.0, q.1, 0.6 * r) + if w.nass(q.0, q.1, 0.7 * r) { 4.0 } else { 0.0 } + if anders < 1.2 * r { 3.0 } else { 0.0 } + 0.01 * abstand(q, m)
                };
                let n = innen(u);
                (x, if wert(n) <= wert(mal(n, -1.0)) { n } else { mal(n, -1.0) })
            }
        };
        let (k, x) = knoten_auf(&mut linien[i as usize], x, nummern);
        let neu = hin(x, n, r + if am_ende.is_some() { 0.0 } else { halb + 5.0 });
        (o.x, o.z) = neu;
        o.einfahrten.push((x.0 - neu.0, x.1 - neu.1));
        o.zufahrten.push(linien[i as usize].klasse);
        netz.ein[nr].push((n, k));
    }
}

/// does another line meet this one at a point of its
fn geteilt(linien: &[Linie], i: u32, punkt: u32) -> bool {
    let l = &linien[i as usize];
    let Some(k) = l.knoten.iter().find(|k| k.0 == punkt.min(l.p.len() as u32 - 1)) else { return false };
    linien.iter().enumerate().any(|(j, m)| j != i as usize && m.knoten.iter().any(|q| q.1 == k.1))
}

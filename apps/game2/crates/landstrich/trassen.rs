//! From the routes over the net (gitter.rs) to lines as one builds them: where roads come into the places, no two side by side, no loops of a few
//! hundred metres, no stubs; then every point of the net's ways finds its place at once: long bends where the class asks for them, side roads that
//! meet the others squarely, crossings of railways and motorways that are not too slanting.  Points at junctions are shared, so what met on the net
//! meets still.

use crate::flusslauf::misch;
use crate::form::Feld;
use crate::gitter::{lage, Gitter, Planer, M, RANDNETZ, RICHTUNG, STRASSEN};
use crate::netz::{tor, Linie, Netz, AUSFAHRT};
use crate::noise::{floor_i, smooth};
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

/// a place's way in lies on dry ground, not in a brook that runs along its edge or through it: the nearest such spot on its circle, some forty metres to both
/// sides; else a little further in, on this side of it, or further out (else where it was)
fn trocken_am_rand(p: P, m: P, w: &Wasser) -> P {
    const LUFT: f32 = 14.0;
    let frei = |q: P| w.fluss(q.0, q.1).is_none_or(|f| f[0] > LUFT || f[2] <= crate::bruecken::ROHR) && w.see(q.0, q.1).is_none_or(|s| s.0 > LUFT);
    let (r, d) = (abstand(p, m).max(1.0), einheit(minus(p, m)));
    (0..13).map(|i| if i % 2 == 0 { -(i / 2) } else { (i + 1) / 2 }).map(|i| {
        let (s, c) = crate::noise::sin_cos(7.0 * i as f32 / r);
        plus(m, mal((d.0 * c - d.1 * s, d.0 * s + d.1 * c), r))
    }).chain([-8.0f32, -16.0, -24.0, -32.0, 8.0, 16.0, 24.0, 32.0].into_iter().filter(|a| r + a > 0.7 * r).map(|a| hin(m, d, r + a))).find(|q| frei(*q)).unwrap_or(p)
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
                        let p = trocken_am_rand(am_kreis(self.g.stellen[k], self.g.stellen[m], (ort.x, ort.z), ort.rand()), (ort.x, ort.z), self.w);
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
        ohne_stummel(&mut linien);
        kuerzen(&mut linien);
        let mut zahl: BTreeMap<u32, u32> = BTreeMap::new();
        for k in linien.iter().flat_map(|l| &l.knoten) {
            *zahl.entry(k.1).or_insert(0) += 1;
        }
        linien.iter_mut().filter(|l| !matches!(l.klasse, Klasse::Waldweg | Klasse::Feldweg)).for_each(|l| hinaus(l, &zahl));
        self.zu_den_toren(orte, &mut linien, &mut nummern, &mut netz, &tor_knoten);
        einzelne(orte, &mut linien, &mut nummern, &mut netz, self.w, self.f);
        neben_dem_bach(&mut linien, self.w);
        nicht_zweimal_hinueber(&mut linien, orte, self.w);
        quer_ueber_schienen(&mut linien, self.w);
        ueber_wasser_eins(&mut linien, self.w, &netz);
        weite_boegen(&mut linien, self.f, self.w, &netz);
        // (what a place hears: which way each road comes in now)
        for e in netz.ein.iter_mut().flatten().filter(|e| e.1 != KEINER) {
            let d = linien.iter().filter(|l| l.klasse.strasse()).find_map(|l| {
                let n = l.p.len();
                let k = l.knoten.iter().find(|k| k.1 == e.1)?.0 as usize;
                if n < 2 { None } else if k == 0 { Some(minus(l.p[0], an_stelle(&l.p, 9.0).0)) } else if k + 1 == n { Some(minus(l.p[n - 1], an_stelle(&l.p, bogenmass(&l.p) - 9.0).0)) } else { None }
            });
            if let Some(d) = d.filter(|d| laenge(*d) > 1.0) {
                e.0 = einheit(d);
            }
        }
        // ---- the railway goes on through a town, beside a single site: they hear where
        for l in linien.iter().filter(|l| l.klasse == Klasse::Bahn) {
            for o in orte.iter_mut().filter(|o| o.art != OrtArt::Platz) {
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

/// A road that crosses a railway and a little farther on crosses it back does neither: it stays on its side, beside the rails, where there is no junction, no
/// place, no brook in between
fn nicht_zweimal_hinueber(linien: &mut [Linie], orte: &[Ort], w: &Wasser) {
    // (so long a way on the other side at the most, so far from the rails there; so far beside them it runs then)
    const LANG: f32 = 280.0;
    const WEIT: f32 = 70.0;
    const NEBEN: f32 = 15.0;
    let bahn: Vec<(P, P, u32)> = linien.iter().enumerate().filter(|l| l.1.klasse == Klasse::Bahn).flat_map(|(nr, l)| l.p.windows(2).map(move |w| (w[0], w[1], nr as u32))).collect();
    if bahn.is_empty() {
        return;
    }
    let schienen: BTreeMap<u32, Vec<P>> = linien.iter().enumerate().filter(|l| l.1.klasse == Klasse::Bahn).map(|(nr, l)| (nr as u32, l.p.clone())).collect();
    let korb = Verzeichnis::mit(100.0, &bahn.iter().map(|s| [s.0.0.min(s.1.0) - 2.0, s.0.1.min(s.1.1) - 2.0, s.0.0.max(s.1.0) + 2.0, s.0.1.max(s.1.1) + 2.0]).collect::<Vec<_>>());
    let nass = |p: P| w.fluss(p.0, p.1).is_some_and(|q| q[0] < 3.0) || w.see(p.0, p.1).is_some_and(|q| q.0 < 3.0);
    let im_ort = |p: P| orte.iter().any(|o| (o.x - p.0).abs() < o.radius && (o.z - p.1).abs() < o.radius && abstand((o.x, o.z), p) < o.rand());
    for l in linien.iter_mut().filter(|l| matches!(l.klasse, Klasse::Haupt | Klasse::Neben | Klasse::Weg | Klasse::Waldweg) && !l.rampe) {
        // ---- which piece of it goes over which railway
        let mut stellen: Vec<(usize, u32)> = Vec::new();
        for i in 1..l.p.len() {
            let (a, b) = (l.p[i - 1], l.p[i]);
            for t in korb.kasten([a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]) {
                let t = bahn[t as usize];
                if schnitt(a, b, t.0, t.1).is_some() {
                    stellen.push((i, t.2));
                }
            }
        }
        let mut k = 0;
        while k + 1 < stellen.len() {
            let ((a, nr), (b, auch)) = (stellen[k], stellen[k + 1]);
            k += 1;
            let halt = |i: usize| l.knoten.iter().any(|q| q.0 as usize == i) || l.fest.iter().any(|q| q.0 as usize == i);
            if nr != auch || b <= a || bogenmass(&l.p[a - 1..=b]) > LANG || (a..b).any(halt) {
                continue;
            }
            let bahn = &schienen[&nr];
            // (which side it comes from: of the rails where they are nearest to it)
            let neben = |p: P| { let (_, s) = an_linie(bahn, p); let (q, d) = an_stelle(bahn, s); (q, innen(d)) };
            let (q, n) = neben(l.p[a - 1]);
            let seite = if skalar(minus(l.p[a - 1], q), n) < 0.0 { -1.0 } else { 1.0 };
            let neu: Vec<P> = (a..b).map(|i| { let (q, n) = neben(l.p[i]); hin(q, n, seite * NEBEN) }).collect();
            if (a..b).any(|i| an_linie(bahn, l.p[i]).0 > WEIT) || neu.iter().zip(&l.p[a..b]).any(|(q, p)| nass(*q) && !nass(*p) || im_ort(*q)) {
                continue;
            }
            l.p[a..b].copy_from_slice(&neu);
            k += 1;
        }
    }
}

/// Roads cross the railway straight on and nearly squarely: where one comes at a slant or in a bend it swings over before the rails and back behind them,
/// as far as its next junctions leave it room
fn quer_ueber_schienen(linien: &mut [Linie], w: &Wasser) {
    let bahn: Vec<(P, P)> = linien.iter().filter(|l| l.klasse == Klasse::Bahn).flat_map(|l| l.p.windows(2).map(|w| (w[0], w[1]))).collect();
    if bahn.is_empty() {
        return;
    }
    let korb = Verzeichnis::mit(100.0, &bahn.iter().map(|s| [s.0.0.min(s.1.0) - 2.0, s.0.1.min(s.1.1) - 2.0, s.0.0.max(s.1.0) + 2.0, s.0.1.max(s.1.1) + 2.0]).collect::<Vec<_>>());
    let nass = |p: P| w.fluss(p.0, p.1).is_some_and(|q| q[0] < 1.0) || w.see(p.0, p.1).is_some_and(|q| q.0 < 1.0);
    for l in linien.iter_mut().filter(|l| l.klasse.strasse() && l.klasse != Klasse::Autobahn && !l.rampe) {
        // ---- where: how far along it, which way the rails run there
        let mut s = vec![0.0f32];
        for w in l.p.windows(2) {
            s.push(s[s.len() - 1] + abstand(w[0], w[1]));
        }
        let ganz = s[s.len() - 1];
        let mut stellen: Vec<(f32, P)> = Vec::new();
        for i in 1..l.p.len() {
            let (a, b) = (l.p[i - 1], l.p[i]);
            for t in korb.kasten([a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]) {
                let t = bahn[t as usize];
                if let Some((u, _)) = schnitt(a, b, t.0, t.1) {
                    stellen.push((s[i - 1] + (s[i] - s[i - 1]) * u, einheit(minus(t.1, t.0))));
                }
            }
        }
        stellen.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (weit, eng) = match l.klasse { Klasse::Haupt => (120.0f32, 55.0f32), Klasse::Neben => (95.0, 36.0), Klasse::Weg => (70.0, 20.0), _ => (50.0, 12.0) };
        let alt = l.p.clone();
        for (k, &(x, r)) in stellen.iter().enumerate() {
            let (o, d) = an_stelle(&alt, x);
            let (vor, nach) = (an_stelle(&alt, (x - 14.0).max(0.0)).1, an_stelle(&alt, (x + 14.0).min(ganz)).1);
            if kreuz(d, r).abs() > 0.90 && kreuz(vor, nach).abs() < 0.14 {
                continue;
            }
            // (room to the next junctions and to the next crossing)
            let mut frei = [x, ganz - x];
            for q in l.knoten.iter().map(|q| s[q.0 as usize]) {
                if q < x { frei[0] = frei[0].min(x - q) } else { frei[1] = frei[1].min(q - x) }
            }
            if k > 0 {
                frei[0] = frei[0].min(0.5 * (x - stellen[k - 1].0));
            }
            if k + 1 < stellen.len() {
                frei[1] = frei[1].min(0.5 * (stellen[k + 1].0 - x));
            }
            if frei[0] < 18.0 || frei[1] < 18.0 {
                continue;
            }
            let quer = { let n = innen(r); if skalar(n, d) < 0.0 { mal(n, -1.0) } else { n } };
            let laengs = if skalar(r, d) < 0.0 { mal(r, -1.0) } else { r };
            // (how it lies: slanting, bent, too tight; the squarest that its bends allow, a few steps along the rails if that helps)
            let wert = |schraeg: f32, knick: f32, spitz: f32| 2.4 * (0.97 - schraeg).max(0.0) + 1.6 * (knick - 0.10).max(0.0) + 0.9 * (spitz * eng - 1.0).max(0.0);
            let spitz_von = |v: &[P]| v.windows(3).map(|w| { let (e, f) = (minus(w[1], w[0]), minus(w[2], w[1])); if skalar(e, f) < 0.0 { 1.0 } else { kreuz(einheit(e), einheit(f)).abs() / (0.5 * (laenge(e) + laenge(f))).max(0.5) } }).fold(0.0f32, f32::max);
            let mut best: (f32, Option<(Vec<P>, f32, f32)>) = (wert(kreuz(d, r).abs(), kreuz(vor, nach).abs(), 0.0) - 0.03, None);
            for m in [1.0f32, 1.5, 2.2] {
                let (la, lb) = (frei[0].min(weit * m), frei[1].min(weit * m));
                if m > 1.0 && la + lb < (frei[0].min(weit) + frei[1].min(weit)) + 5.0 {
                    break;
                }
                let ((p1, t1), (p2, t2)) = (an_stelle(&alt, x - la), an_stelle(&alt, x + lb));
                let vorher = (0..=20).filter(|i| nass(an_stelle(&alt, x - la + (la + lb) * *i as f32 / 20.0).0)).count();
                for ab in [0.0f32, 12.0, -12.0, 26.0, -26.0, 44.0, -44.0] {
                    let o = hin(o, laengs, ab);
                    // (the rails bend: there it is them all the same that it crosses)
                    for c in [0.0f32, 0.17, 0.34, 0.5] {
                        let n = einheit(plus(mal(quer, crate::math::sqrt(1.0 - c * c)), mal(laengs, c)));
                        let g = |frei: f32| (0.3 * frei).clamp(7.0, 17.0);
                        let (a, b) = (hin(o, n, -g(la)), hin(o, n, g(lb)));
                        if skalar(minus(a, p1), quer) < 2.0 || skalar(minus(p2, b), quer) < 2.0 {
                            continue;
                        }
                        let bogen = |p: P, t: P, q: P, u: P| -> Vec<P> {
                            let m = 1.05 * abstand(p, q);
                            (0..=14).map(|i| { let t_ = i as f32 / 14.0; let (t2, t3) = (t_ * t_, t_ * t_ * t_); plus(plus(mal(p, 2.0 * t3 - 3.0 * t2 + 1.0), mal(t, m * (t3 - 2.0 * t2 + t_))), plus(mal(q, 3.0 * t2 - 2.0 * t3), mal(u, m * (t3 - t2)))) }).collect()
                        };
                        let mut v = bogen(p1, t1, a, n);
                        let mitte = bogenmass(&v) + 0.5 * abstand(a, b);
                        v.extend(bogen(b, n, p2, t2));
                        let ganz = bogenmass(&v);
                        let knick = kreuz(an_stelle(&v, (mitte - 14.0).max(0.0)).1, an_stelle(&v, (mitte + 14.0).min(ganz)).1).abs();
                        let w = wert(kreuz(n, r).abs(), knick, spitz_von(&v)) + 0.004 * ab.abs() + 0.03 * m;
                        if w < best.0 && v.iter().filter(|q| nass(**q)).count() <= vorher + 1 {
                            best = (w, Some((v, la, lb)));
                        }
                    }
                }
            }
            let Some((v, la, lb)) = best.1 else { continue };
            let neu = bogenmass(&v);
            for i in 0..l.p.len() {
                if s[i] > x - la + 0.01 && s[i] < x + lb - 0.01 && !l.knoten.iter().any(|q| q.0 as usize == i) {
                    l.p[i] = an_stelle(&v, neu * (s[i] - x + la) / (la + lb)).0;
                }
            }
        }
    }
}

/// A road up a narrow valley runs beside the brook, not in its bed (it would stand on a bridge as long as the valley): where it goes along with running water it
/// moves to the bank it comes from; if it leaves on the other one it crosses once, where that is nearest
fn neben_dem_bach(linien: &mut [Linie], w: &Wasser) {
    // (so far from the water its edge stays; no farther than this does a road move; so long a way it takes to change sides)
    const RAND: f32 = 4.5;
    const WEIT: f32 = 26.0;
    const WECHSEL: f32 = 22.0;
    for l in linien.iter_mut().filter(|l| l.klasse.strasse() && l.klasse != Klasse::Autobahn && !l.rampe && l.p.len() > 6) {
        let n = l.p.len();
        let halb = l.halb();
        let mut weg = vec![0.0f32; n];
        for i in 1..n {
            weg[i] = weg[i - 1] + abstand(l.p[i - 1], l.p[i]);
        }
        let mut fest = vec![false; n];
        (fest[0], fest[n - 1]) = (true, true);
        for k in l.knoten.iter().map(|k| k.0).chain(l.fest.iter().map(|f| f.0)) {
            fest[k as usize] = true;
        }
        // ---- at each point: the middle of the water beside it, which way is its right hand, so far to that side the point lies, so far it should at least
        let bei: Vec<Option<(P, P, f32, f32)>> = (0..n).map(|i| {
            let (lauf, _, [_, t, _]) = w.lauf(l.p[i].0, l.p[i].1)?;
            let u = einheit(minus(lauf.b, lauf.a));
            let m = mi(lauf.a, lauf.b, t);
            let r = innen(u);
            let ab = skalar(minus(l.p[i], m), r);
            let soll = misch(lauf.halb[0], lauf.halb[1], t) + halb + RAND;
            let hin = einheit(minus(l.p[(i + 1).min(n - 1)], l.p[i.saturating_sub(1)]));
            (ab.abs() < soll && soll < WEIT && skalar(hin, u).abs() > 0.62).then_some((m, r, ab, soll))
        }).collect();
        let mut i = 0;
        while i < n {
            if bei[i].is_none() {
                i += 1;
                continue;
            }
            // (one stretch: short gaps in it count)
            let (a, mut e) = (i, i);
            while let Some(j) = (e + 1..(e + 5).min(n)).find(|&j| bei[j].is_some()) {
                e = j;
            }
            i = e + 1;
            if weg[e] - weg[a] < 45.0 || !(a..=e).any(|j| bei[j].is_some_and(|b| b.2.abs() < b.3 - halb - 1.0)) {
                continue;
            }
            // ---- on which side it comes, on which it goes (the water may turn: its right hand is taken from piece to piece)
            let alt = l.p.clone();
            let seite = |j: usize| -> f32 {
                let Some((_, _, [_, _, s])) = w.lauf(alt[j].0, alt[j].1) else { return 0.0 };
                if s < 0.0 { -1.0 } else { 1.0 }
            };
            let (vor, nach) = (seite(a.saturating_sub(1)), seite((e + 1).min(n - 1)));
            let hand = |b: &(P, P, f32, f32), j: usize| if (b.2 < 0.0) == (seite(j) < 0.0) { 1.0f32 } else { -1.0 };
            let ab = |j: usize| bei[j].map_or(0.0, |b| b.2 * hand(&b, j));
            let wo = if vor == nach || vor == 0.0 || nach == 0.0 { f32::MAX } else {
                // (cheapest: where least has to move)
                let kosten = |k: usize| (a..=e).map(|j| { let z = if j < k { vor } else { nach }; let b = bei[j].map_or(0.0, |b| b.3); (b - z * ab(j)).max(0.0) }).sum::<f32>();
                (a..=e + 1).min_by(|x, y| kosten(*x).total_cmp(&kosten(*y))).map_or(weg[a], |k| weg[k.min(e)])
            };
            let erst = if vor != 0.0 { vor } else if nach != 0.0 { nach } else { 1.0 };
            for j in (a..=e).filter(|&j| !fest[j]) {
                let Some(b) = bei[j] else { continue };
                let z = if wo == f32::MAX { erst } else { misch(vor, nach, (0.5 + 0.5 * (weg[j] - wo) / WECHSEL).clamp(0.0, 1.0)) };
                let ist = ab(j);
                // (it never comes nearer to the water than it lies)
                let ziel = if z.abs() > 0.99 && z * ist > b.3 { ist } else { z * b.3 };
                // (a junction stays: up to it so much less)
                let frei = (0..n).filter(|&k| fest[k]).map(|k| (weg[k] - weg[j]).abs()).fold(f32::MAX, f32::min);
                let d = (ziel - ist).clamp(-1.6 * WEIT, 1.6 * WEIT) * (frei / 30.0).min(1.0);
                l.p[j] = hin(alt[j], b.1, d * hand(&b, j));
            }
            // (even again: the brook winds more than the road)
            let (von, bis) = (a.saturating_sub(4).max(1), (e + 5).min(n - 1));
            for _ in 0..6 {
                let v = l.p.clone();
                for j in (von..bis).filter(|&j| !fest[j]) {
                    l.p[j] = mi(v[j], mi(v[j - 1], v[j + 1], 0.5), 0.5);
                }
            }
        }
    }
}

/// Two roads of a kind that end on each other at a river, where nothing else meets them, are one: it has one bridge from bank to bank (two would meet over the
/// water, and the junction stand in it)
fn ueber_wasser_eins(linien: &mut Vec<Linie>, w: &Wasser, netz: &Netz) {
    let nah = |p: P| w.fluss(p.0, p.1).is_some_and(|f| f[0] < 9.0 && f[2] > crate::bruecken::ROHR);
    // ---- at each junction: how many ways lead from it, does it lie there
    let mut an: BTreeMap<u32, (u32, bool)> = BTreeMap::new();
    for l in linien.iter() {
        for k in &l.knoten {
            let e = an.entry(k.1).or_insert((0, nah(l.p[k.0 as usize])));
            e.0 += if k.0 == 0 || k.0 as usize + 1 == l.p.len() { 1 } else { 2 };
        }
    }
    let ein: Vec<u32> = netz.ein.iter().flatten().map(|e| e.1).collect();
    for (k, _) in an.into_iter().filter(|(k, e)| *e == (2, true) && !ein.contains(k)) {
        let enden: Vec<(usize, bool)> = linien.iter().enumerate().flat_map(|(nr, l)| l.knoten.iter().filter(|x| x.1 == k).map(move |x| (nr, x.0 > 0))).collect();
        let [(a, ha), (b, hb)] = enden[..] else { continue };
        let passt = |l: &Linie| matches!(l.klasse, Klasse::Haupt | Klasse::Neben | Klasse::Weg | Klasse::Waldweg | Klasse::Feldweg) && !l.rampe && l.keil == [0.0; 2];
        if a == b || linien[a].klasse != linien[b].klasse || !passt(&linien[a]) || !passt(&linien[b]) {
            continue;
        }
        // ---- the first one's end, the other one's beginning
        let mut z = core::mem::take(&mut linien[b]);
        for (l, um) in [(&mut linien[a], !ha), (&mut z, hb)] {
            if um {
                let n = l.p.len() as u32 - 1;
                l.p.reverse();
                l.knoten.iter_mut().for_each(|x| x.0 = n - x.0);
                l.fest.iter_mut().for_each(|x| x.0 = n - x.0);
            }
        }
        let l = &mut linien[a];
        let n = l.p.len() as u32 - 1;
        l.p.extend_from_slice(&z.p[1..]);
        l.knoten.extend(z.knoten.iter().map(|x| (x.0 + n, x.1)));
        l.knoten.retain(|x| x.1 != k);
        l.knoten.sort_unstable();
        l.fest.extend(z.fest.iter().map(|x| (x.0 + n, x.1)));
    }
    linien.retain(|l| !l.p.is_empty());
}

/// No bend of a road is tighter than one drives it at its own pace, on a bridge least of all: where it is, its points give way to each other
/// (siedlung/bogen.rs), a few metres each.  Up a steep slope the hairpins stay tight: a shorter way would be a steeper one.  Junctions stay where they are,
/// so does a road between the barriers and a lorry's length before them, and where one comes into a place; where no more than two lines meet, one road goes
/// on in the other
fn weite_boegen(linien: &mut [Linie], f: &Feld, w: &Wasser, netz: &Netz) {
    const WEG: f32 = 18.0;
    let bahn: Vec<(P, P, u32)> = linien.iter().enumerate().filter(|l| l.1.klasse == Klasse::Bahn).flat_map(|(nr, l)| l.p.windows(2).map(move |w| (w[0], w[1], nr as u32))).collect();
    let korb = Verzeichnis::mit(100.0, &bahn.iter().map(|s| [s.0.0.min(s.1.0) - 18.0, s.0.1.min(s.1.1) - 18.0, s.0.0.max(s.1.0) + 18.0, s.0.1.max(s.1.1) + 18.0]).collect::<Vec<_>>());
    let nass = |p: P| w.fluss(p.0, p.1).is_some_and(|q| q[0] < 6.0) || w.see(p.0, p.1).is_some_and(|q| q.0 < 6.0);
    let dabei = |l: &Linie| matches!(l.klasse, Klasse::Haupt | Klasse::Neben | Klasse::Weg) && !l.rampe && l.p.len() > 1;
    // ---- what goes on in what: at each junction the lines' ends, how many ways lead from it (a track into the wood comes along with it)
    let nebenbei = |l: &Linie| matches!(l.klasse, Klasse::Waldweg | Klasse::Feldweg);
    let mut an: BTreeMap<u32, (u32, Vec<(usize, bool)>)> = BTreeMap::new();
    for (nr, l) in linien.iter().enumerate().filter(|l| !nebenbei(l.1)) {
        for k in &l.knoten {
            let e = an.entry(k.1).or_default();
            let (vorn, hinten) = (k.0 == 0, k.0 as usize + 1 == l.p.len());
            e.0 += if vorn || hinten { 1 } else { 2 };
            if (vorn || hinten) && dabei(l) {
                e.1.push((nr, hinten));
            }
        }
    }
    let ein: BTreeMap<u32, P> = netz.ein.iter().flatten().filter(|e| e.1 != KEINER).map(|e| (e.1, e.0)).collect();
    let am_ende = |linien: &[Linie], nr: usize, hinten: bool| { let l = &linien[nr]; let i = if hinten { l.p.len() as u32 - 1 } else { 0 }; l.knoten.iter().find(|k| k.0 == i).map(|k| k.1) };
    // (the next line of the chain, does it begin with its last point)
    let weiter = |linien: &[Linie], nr: usize, hinten: bool| -> Option<(usize, bool)> {
        let k = am_ende(linien, nr, hinten)?;
        let e = an.get(&k).filter(|e| e.0 == 2 && e.1.len() == 2 && !ein.contains_key(&k))?;
        e.1.iter().copied().find(|x| *x != (nr, hinten)).filter(|x| x.0 != nr)
    };
    let mut getan = vec![false; linien.len()];
    let mut versetzt: BTreeMap<u32, P> = BTreeMap::new();
    for anfang in 0..linien.len() {
        if getan[anfang] || !dabei(&linien[anfang]) {
            continue;
        }
        // ---- back to where the chain begins, then along it: its lines, which way each runs
        let (mut nr, mut hinten) = (anfang, false);
        for _ in 0..200 {
            let Some((n, h)) = weiter(linien, nr, hinten).filter(|n| !getan[n.0] && n.0 != anfang) else { break };
            (nr, hinten) = (n, !h);
        }
        let mut kette = vec![(nr, hinten)];
        getan[nr] = true;
        while let Some((n, h)) = { let (nr, r) = kette[kette.len() - 1]; weiter(linien, nr, !r) } {
            if core::mem::replace(&mut getan[n], true) {
                break;
            }
            kette.push((n, h));
        }
        let (mut p, mut fest, mut weit): (Vec<P>, Vec<bool>, Vec<f32>) = Default::default();
        for (t, &(nr, rueck)) in kette.iter().enumerate() {
            let l = &linien[nr];
            let n = l.p.len();
            let mut halt = vec![false; n];
            for k in l.knoten.iter().filter(|k| an.get(&k.1).is_none_or(|e| e.0 > 2) || ein.contains_key(&k.1)).map(|k| k.0).chain(l.fest.iter().map(|f| f.0)) {
                halt[k as usize] = true;
            }
            let r = match l.klasse { Klasse::Haupt => 55.0f32, Klasse::Neben => 34.0, _ => 20.0 };
            for j in 0..n {
                let i = if rueck { n - 1 - j } else { j };
                if j == 0 && t > 0 {
                    let q = weit.len() - 1;
                    weit[q] = weit[q].min(r);
                    continue;
                }
                p.push(l.p[i]);
                weit.push(r);
                fest.push(halt[i] && (j + 1 < n || t + 1 == kette.len()));
            }
        }
        let n = p.len();
        if n < 4 {
            continue;
        }
        (fest[0], fest[n - 1]) = (true, true);
        let an_bahn = |q: P| korb.an(q.0, q.1).iter().map(|&t| { let t = bahn[t as usize]; let (d, s) = lot(q, t.0, t.1); (d, mi(t.0, t.1, s), einheit(minus(t.1, t.0))) }).filter(|q| q.0 < 13.0 * 13.0).min_by(|a, b| a.0.total_cmp(&b.0)).map(|q| (q.1, q.2));
        let quert = |a: P, b: P| korb.kasten([a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]).into_iter().filter_map(|t| { let t = bahn[t as usize]; schnitt(a, b, t.0, t.1).map(|_| t.2) }).collect::<Vec<u32>>();
        neben_der_bahn(&mut p, &fest, &an_bahn, &quert, &nass);
        steiler_queren(&mut p, &fest, &|a, b| korb.kasten([a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]).into_iter().find_map(|t| { let t = bahn[t as usize]; schnitt(a, b, t.0, t.1).map(|q| (q.0, einheit(minus(t.1, t.0)))) }), &nass);
        let alt = p.clone();
        for (f, p) in fest.iter_mut().zip(&alt) {
            *f |= korb.an(p.0, p.1).iter().any(|&t| { let t = bahn[t as usize]; lot(*p, t.0, t.1).0 < 17.0 * 17.0 });
        }
        let soll: Vec<f32> = alt.iter().zip(&weit).map(|(p, r)| {
            const D: f32 = 40.0;
            let v = [(D, 0.0), (-D, 0.0), (0.0, D), (0.0, -D)].map(|d| f.spline(p.0 + d.0, p.1 + d.1));
            misch(*r, 13.0, smooth(0.04, 0.10, laenge((v[0] - v[1], v[2] - v[3])) / (2.0 * D)))
        }).collect();
        // (into a place it goes on the way it comes in there)
        let ins = |k: Option<u32>, s: f32| k.and_then(|k| ein.get(&k)).map(|d| mal(*d, s));
        let enden = [ins(am_ende(linien, kette[0].0, kette[0].1), -1.0), { let z = kette[kette.len() - 1]; ins(am_ende(linien, z.0, !z.1), 1.0) }];
        crate::siedlung::bogen::weiten(&mut p, &fest, &soll, enden, &|i, von, q| abstand2(q, alt[i]) < WEG * WEG && (!nass(q) || nass(von)));
        let mut i = 0;
        for (t, &(nr, rueck)) in kette.iter().enumerate() {
            let l = &mut linien[nr];
            let n = l.p.len();
            i -= usize::from(t > 0);
            for j in 0..n {
                l.p[if rueck { n - 1 - j } else { j }] = p[i];
                i += 1;
            }
            for k in &l.knoten {
                versetzt.insert(k.1, l.p[k.0 as usize]);
            }
        }
    }
    // ---- the tracks that meet them there
    for l in linien.iter_mut().filter(|l| nebenbei(l)) {
        const BIS: f32 = 50.0;
        let ab: Vec<(usize, P)> = l.knoten.iter().filter_map(|k| versetzt.get(&k.1).map(|p| (k.0 as usize, minus(*p, l.p[k.0 as usize])))).filter(|a| laenge(a.1) > 0.01).collect();
        let alt = l.p.clone();
        for (i, d) in ab {
            for (r, bis) in [(1isize, l.p.len() as isize), (-1, -1)] {
                let (mut j, mut weg) = (i as isize + if r > 0 { 0 } else { -1 }, 0.0f32);
                let mut vor = alt[i];
                while j != bis {
                    weg += abstand(vor, alt[j as usize]);
                    vor = alt[j as usize];
                    if weg >= BIS || (j as usize != i && l.knoten.iter().any(|k| k.0 as isize == j)) {
                        break;
                    }
                    l.p[j as usize] = hin(l.p[j as usize], d, 1.0 - weg / BIS);
                    j += r;
                }
            }
        }
    }
}

/// a road that comes to the rails and leaves them again on the side it came from never touches them: it runs so far beside them that both have room
/// (`bahn`: the nearest rails, are they near: where on them, which way they run; `quert`: the lines it crosses there)
fn neben_der_bahn(p: &mut [P], fest: &[bool], bahn: &dyn Fn(P) -> Option<(P, P)>, quert: &dyn Fn(P, P) -> Vec<u32>, nass: &dyn Fn(P) -> bool) {
    const NEBEN: f32 = 13.0;
    const AUS: f32 = 60.0;
    let n = p.len();
    let da: Vec<Option<(P, P)>> = p.iter().map(|q| bahn(*q)).collect();
    let mut i = 1;
    while i + 1 < n {
        if da[i].is_none() {
            i += 1;
            continue;
        }
        let a = i;
        while i + 1 < n && da[i].is_some() {
            i += 1;
        }
        let b = i;
        // (where two lines meet it may have both on one side at last, and yet have crossed one of them)
        let ueber: Vec<u32> = (a..=b).flat_map(|j| quert(p[j - 1], p[j])).collect();
        if ueber.iter().any(|q| ueber.iter().filter(|v| *v == q).count() % 2 == 1) {
            continue;
        }
        // (all pieces of the rails looked at the same way round; on which side of them it comes, on which it goes)
        let (mut v, mut quer): (Vec<(P, P)>, Vec<P>) = Default::default();
        for (fuss, d) in da[a..b].iter().flatten() {
            let q = innen(*d);
            quer.push(if quer.last().is_some_and(|w| skalar(*w, q) < 0.0) { mal(q, -1.0) } else { q });
            v.push((*fuss, *d));
        }
        // (a road that goes along them into a place has no side there: the one it is on most of the way)
        let meist: f32 = (a..b).map(|j| skalar(quer[j - a], minus(p[j], v[j - a].0))).sum();
        let z0 = if da[a - 1].is_some() { meist } else { skalar(quer[0], minus(p[a - 1], v[0].0)) };
        let z1 = if da[b].is_some() { meist } else { skalar(quer[b - a - 1], minus(p[b], v[b - a - 1].0)) };
        if z0 * z1 <= 0.0 {
            continue;
        }
        let z = if z0 > 0.0 { 1.0 } else { -1.0 };
        // ---- how far each point gives way: as far as it has to, less beside what stays (a junction), nowhere in a step
        let mut m: Vec<f32> = (a..b).map(|j| (NEBEN - skalar(quer[j - a], minus(p[j], v[j - a].0)) * z).max(0.0)).collect();
        let l: Vec<f32> = (a + 1..b).map(|j| abstand(p[j - 1], p[j])).collect();
        let k = m.len();
        for i in 1..k {
            m[i] = m[i].max(m[i - 1] - 0.22 * l[i - 1]);
        }
        for i in (1..k).rev() {
            m[i - 1] = m[i - 1].max(m[i] - 0.22 * l[i - 1]);
        }
        let frei = |von: usize, weiter: isize| {
            let (mut j, mut weg) = (von as isize + weiter, 0.0f32);
            while j >= 0 && (j as usize) < n && weg < AUS {
                weg += abstand(p[j as usize], p[(j - weiter) as usize]);
                if fest[j as usize] {
                    break;
                }
                j += weiter;
            }
            weg
        };
        m[0] = m[0].min(0.45 * frei(a, -1));
        m[k - 1] = m[k - 1].min(0.45 * frei(b - 1, 1));
        for i in 0..k {
            m[i] = if fest[a + i] { 0.0 } else if i > 0 { m[i].min(m[i - 1] + 0.3 * l[i - 1]) } else { m[i] };
        }
        for i in (1..k).rev() {
            m[i - 1] = m[i - 1].min(m[i] + 0.3 * l[i - 1]);
        }
        let neu: Vec<P> = (a..b).map(|j| hin(p[j], quer[j - a], z * m[j - a])).collect();
        // ---- before and behind it goes back to where it was, as far as the next point that stays
        let mut alle: Vec<(usize, P)> = (a..b).zip(neu.iter().copied()).collect();
        for (von, weiter) in [(a, -1isize), (b - 1, 1)] {
            let d = minus(neu[von - a], p[von]);
            let (mut j, mut weg, mut v) = (von as isize + weiter, 0.0f32, Vec::new());
            while j >= 0 && (j as usize) < n && weg < AUS {
                weg += abstand(p[j as usize], p[(j - weiter) as usize]);
                if fest[j as usize] {
                    break;
                }
                v.push((j as usize, weg));
                j += weiter;
            }
            let weg = weg.min(AUS);
            alle.extend(v.into_iter().map(|(j, s)| (j, hin(p[j], d, 1.0 - smooth(0.0, weg.max(1.0), s)))));
        }
        // (a brook it crosses it still crosses; it never comes to run along one)
        if alle.iter().filter(|x| nass(x.1)).count() <= alle.iter().filter(|x| nass(p[x.0])).count() + 2 {
            alle.into_iter().for_each(|(j, q)| p[j] = q);
        }
    }
}

/// a road that goes over rails at a sharp angle turns: more across them for a lorry's length on both sides, back into its own line behind that; where nothing it
/// has to go through lies too near
fn steiler_queren(p: &mut [P], fest: &[bool], bahn: &dyn Fn(P, P) -> Option<(f32, P)>, nass: &dyn Fn(P) -> bool) {
    const GERADE: f32 = 19.0;
    const ZURUECK: f32 = 75.0;
    // (the cosine of 50 degrees; what it gets: 57)
    const SPITZ: f32 = 0.643;
    const SOLL: (f32, f32) = (0.839, 0.545);
    let n = p.len();
    let mut s = vec![0.0f32; n];
    for i in 1..n {
        s[i] = s[i - 1] + abstand(p[i - 1], p[i]);
    }
    let quer: Vec<(f32, P, P)> = (1..n).filter_map(|i| bahn(p[i - 1], p[i]).map(|(t, d)| (s[i - 1] + (s[i] - s[i - 1]) * t, mi(p[i - 1], p[i], t), d))).collect();
    for (nr, &(m, q, d)) in quer.iter().enumerate() {
        let (a, b) = (s.partition_point(|x| *x < m - GERADE), s.partition_point(|x| *x <= m + GERADE));
        if a == 0 || b >= n || quer.iter().enumerate().any(|(j, x)| j != nr && (x.0 - m).abs() < GERADE + ZURUECK) || (a..b).any(|i| fest[i]) {
            continue;
        }
        let r = einheit(minus(p[b], p[a - 1]));
        let (c, k) = (skalar(d, r), kreuz(d, r));
        if c.abs() < SPITZ {
            continue;
        }
        // (over them the way it goes already, only steeper)
        let (laengs, hinueber) = (mal(d, if c < 0.0 { -1.0 } else { 1.0 }), mal(innen(d), if k * kreuz(d, innen(d)) < 0.0 { -1.0 } else { 1.0 }));
        let neu = plus(mal(laengs, SOLL.1), mal(hinueber, SOLL.0));
        // ---- how far each end of that stretch moves; as far as the next point that stays it has gone back
        let platz = |i: usize, vor: bool| { let v = if vor { (0..i).rev().find(|&j| fest[j]).map(|j| s[i] - s[j]) } else { (i..n).find(|&j| fest[j]).map(|j| s[j] - s[i]) }; v.unwrap_or(ZURUECK).min(ZURUECK) };
        let (va, vb) = (minus(hin(q, neu, -GERADE), hin(q, r, -GERADE)), minus(hin(q, neu, GERADE), hin(q, r, GERADE)));
        let (pa, pb) = (platz(a, true), platz(b - 1, false));
        if pa < 3.0 * laenge(va) || pb < 3.0 * laenge(vb) {
            continue;
        }
        let ort: Vec<(usize, P)> = (0..n).filter_map(|i| {
            let w = s[i] - m;
            let x = if (a..b).contains(&i) {
                hin(q, neu, w)
            } else if i < a && s[a] - s[i] < pa {
                hin(p[i], va, 1.0 - smooth(0.0, pa, s[a] - s[i]))
            } else if i >= b && s[i] - s[b - 1] < pb {
                hin(p[i], vb, 1.0 - smooth(0.0, pb, s[i] - s[b - 1]))
            } else {
                return None;
            };
            Some((i, x))
        }).collect();
        if ort.iter().all(|&(i, x)| !nass(x) || nass(p[i])) {
            ort.into_iter().for_each(|(i, x)| p[i] = x);
        }
    }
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

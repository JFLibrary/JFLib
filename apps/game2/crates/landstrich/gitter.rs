//! Who is joined with whom, and by which way: railways, motorways, main roads, side roads, lanes, forest roads, each routed over the relief on a
//! net of 60 m that lies bent (A*); later ones use what is there.  What comes of it is a set of edges of that net (trassen.rs makes lines of them).
//!
//! A railway net over the cities and the towns that have a station, with both main barracks' loading yards; a motorway along the land and one or
//! two across it, past the cities; main roads between neighbours among cities, towns and what lies outside; side roads so that no village is
//! more than some 1.9 times as far by road from its neighbour as it is in a straight line.

use crate::form::Feld;
use crate::math::sqrt;
use crate::netz::{ladehof, tor, Klasse};
use crate::noise::{floor_i, grad, rand01, sqrt_fast};
use crate::orte::{Ort, OrtArt};
use crate::typen::P;
use crate::wasser::Wasser;
use crate::{lot, vom_platz, Werk, OST, RAND, X0, X1, Z0, Z1};
use alloc::boxed::Box;
use alloc::collections::BinaryHeap;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Reverse;

/// so near to the region's northern and southern edge the net ends (m)
pub(crate) const RANDNETZ: f32 = 90.0;
/// the net's step
pub(crate) const M: f32 = 60.0;
pub(crate) const RICHTUNG: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
/// those that meet each other in junctions
pub(crate) const STRASSEN: [Klasse; 4] = [Klasse::Haupt, Klasse::Neben, Klasse::Weg, Klasse::Waldweg];

/// the net lies on a bent sheet, or its eight directions show in every road
pub fn biegen(x: f32, z: f32, salz: u32) -> P {
    let w = |q: u32| 330.0 * grad(x / 3600.0, z / 3600.0, salz ^ q) + 80.0 * grad(x / 1050.0, z / 1050.0, salz ^ q ^ 0x900);
    (x + w(0x2A1), z + w(0x2A2))
}

pub(crate) fn weit(a: P, b: P) -> f32 {
    sqrt((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1))
}

/// what a search writes down at a node: in which search, what the way there costs, where it came from, how many steps it took at once (a tunnel, a viaduct)
#[derive(Clone, Copy, Default)]
struct Schritt {
    marke: u32,
    wert: f32,
    von: u8,
    sprung: u8,
}

/// a search's own memory: several can go on at once, each with its own
#[derive(Clone, Default)]
pub struct Arbeit {
    v: Vec<Schritt>,
    lauf: u32,
    /// how long the way to each node is (only if it is asked for, `Gitter::fluten`)
    lang: Vec<f32>,
}

/// where a search is to end
#[derive(Clone, Copy, PartialEq)]
enum Ziel {
    Knoten(usize),
    /// where a way of its kind is
    Netz,
    /// nowhere: everywhere it can get
    Alles,
}

#[derive(Clone)]
pub struct Gitter {
    pub(crate) salz: u32,
    /// where the nodes are
    pub(crate) stellen: Vec<P>,
    /// how a metre there costs: ways wind a little even over level ground
    pub(crate) laune: Vec<f32>,
    pub(crate) nx: i32,
    pub(crate) nz: i32,
    pub(crate) h: Vec<f32>,
    /// the heights as a railway or a motorway feels them: the mean of some 300 m; the others: of some 120 m
    pub(crate) sanft: [Vec<f32>; 2],
    /// extra metres of entering a node: water, wet ground; < 0: never
    pub(crate) quer: Vec<f32>,
    /// near a place (for motorways and railways)
    pub(crate) ort: Vec<f32>,
    /// the edges that carry a way: per class a bit for each direction
    pub(crate) kanten: [Vec<u8>; 7],
    pub(crate) arbeit: Arbeit,
    /// what can reach each other at all: the mainland, each island
    pub(crate) teil: Vec<u16>,
    /// the nodes of the railway one gets to from the west loading yard (empty until it is asked for)
    pub(crate) haupt: Vec<bool>,
    /// the nodes within three steps of a motorway, of the railway (empty until they are there)
    pub(crate) auto: Vec<bool>,
    pub(crate) schiene: Vec<bool>,
    /// how near a way of its own kind (roads, motorways, railways) a node lies: 3 on one, 2 one step, 1 two steps from it
    pub(crate) nahe: [Vec<u8>; 3],
    /// the railway's edges with two tracks
    pub(crate) zwei: Vec<u8>,
    /// where a way of each kind goes through a mountain or over a valley: no other one meets it there; those of the way found last
    pub(crate) bau: [Vec<bool>; 3],
    pub(crate) bau_neu: Vec<usize>,
    /// what is searched for shall be a way of its own: what is built already is no cheaper (ausgleich.rs)
    pub(crate) eigen: bool,
    /// how steep the land is round a node, as a railway or a motorway feels it: along a steep slope it would lie half in the mountain, half in the air
    pub(crate) hang: Vec<f32>,
    /// round a base: a road comes to it from the front alone, straight to its gate
    pub(crate) lager: Vec<bool>,
    /// there is no other way: tunnels as long as the mountain is broad
    pub(crate) zur_not: bool,
    /// nowhere steeper than its class climbs, rather longer or through the mountain (viadukte.rs)
    pub(crate) sanfter: bool,
}

/// which of them share junctions: roads, motorways, railways
pub fn lage(k: Klasse) -> usize {
    match k { Klasse::Autobahn => 1, Klasse::Bahn => 2, _ => 0 }
}

/// what an engineer may build where the land is too steep for a way
#[derive(Clone, Copy)]
struct Kunstbau {
    /// what a metre of tunnel, of viaduct costs, both ends of it
    tunnel: f32,
    viadukt: f32,
    enden: f32,
    /// so many steps a tunnel, a viaduct may be long, so deep the valley
    lang: [i32; 2],
    tief: f32,
}

/// (a way goes along the slope or round the mountain wherever it can: these are the last resort.  A viaduct goes over a valley, from slope to slope)
fn kunstbau(k: Klasse) -> Option<Kunstbau> {
    match k {
        Klasse::Bahn => Some(Kunstbau { tunnel: 6.0, viadukt: 6.0, enden: 800.0, lang: [50, 13], tief: 45.0 }),
        Klasse::Autobahn => Some(Kunstbau { tunnel: 8.0, viadukt: 6.0, enden: 800.0, lang: [40, 14], tief: 60.0 }),
        Klasse::Haupt => Some(Kunstbau { tunnel: 10.0, viadukt: 7.0, enden: 700.0, lang: [20, 9], tief: 40.0 }),
        _ => None,
    }
}

impl Gitter {
    pub(crate) fn i(&self, p: P) -> usize {
        // (back through the bend)
        let (x, z) = p;
        let (mut u, mut v) = (x, z);
        for _ in 0..4 {
            let b = biegen(u, v, self.salz);
            (u, v) = (u + x - b.0, v + z - b.1);
        }
        let a = floor_i((u - X0 + RAND) / M + 0.5).clamp(1, self.nx - 2);
        let b = floor_i((v - Z0 + RAND) / M + 0.5).clamp(1, self.nz - 2);
        (b * self.nx + a) as usize
    }

    fn strasse_da(&self, k: usize) -> bool {
        STRASSEN.iter().any(|&c| self.kanten[c as usize][k] != 0)
    }

    pub(crate) fn merken(&mut self, weg: &[usize], klasse: Klasse) {
        for p in weg.windows(2) {
            let (dx, dz) = ((p[1] as i32 % self.nx) - (p[0] as i32 % self.nx), (p[1] as i32 / self.nx) - (p[0] as i32 / self.nx));
            if let Some(r) = RICHTUNG.iter().position(|&q| q == (dx, dz)) {
                self.kanten[klasse as usize][p[0]] |= 1 << r;
                self.kanten[klasse as usize][p[1]] |= 1 << ((r + 4) & 7);
            }
        }
        for &k in &self.bau_neu {
            if weg.contains(&k) {
                self.bau[lage(klasse)][k] = true;
            }
        }
        for &k in weg {
            let (i, j) = (k as i32 % self.nx, k as i32 / self.nx);
            for (a, b) in (-2..=2i32).flat_map(|a| (-2..=2i32).map(move |b| (a, b))) {
                let (p, q) = (i + a, j + b);
                if p >= 0 && q >= 0 && p < self.nx && q < self.nz {
                    let v = &mut self.nahe[lage(klasse)][(q * self.nx + p) as usize];
                    *v = (*v).max(3 - a.abs().max(b.abs()) as u8);
                }
            }
        }
    }

    /// a motorway leads from the region's edge to its edge or onto another one: what ends in between goes, back to where it left the other
    fn ohne_sackgassen(&mut self) {
        let a = Klasse::Autobahn as usize;
        let (nx, z0) = (self.nx, Z0 - RAND);
        let innen = |k: usize| ((k as i32 / nx) as f32 * M + z0).abs() < Z1 - 2000.0;
        let enden: Vec<usize> = (0..self.kanten[a].len()).filter(|&k| self.kanten[a][k].count_ones() == 1 && innen(k)).collect();
        for mut k in enden {
            // (one that came in over the edge goes with all of it)
            while self.kanten[a][k].count_ones() == 1 {
                let r = self.kanten[a][k].trailing_zeros() as usize;
                let n = (k as i32 + RICHTUNG[r].0 + RICHTUNG[r].1 * self.nx) as usize;
                self.kanten[a][k] = 0;
                self.kanten[a][n] &= !(1 << ((r + 4) & 7));
                k = n;
            }
        }
    }

    /// two tracks lie there
    pub(crate) fn zweigleisig(&mut self, weg: &[usize]) {
        for p in weg.windows(2) {
            let (dx, dz) = ((p[1] as i32 % self.nx) - (p[0] as i32 % self.nx), (p[1] as i32 / self.nx) - (p[0] as i32 / self.nx));
            if let Some(r) = RICHTUNG.iter().position(|&q| q == (dx, dz)) {
                self.zwei[p[0]] |= 1 << r;
                self.zwei[p[1]] |= 1 << ((r + 4) & 7);
            }
        }
    }

    /// the ways of its kind that leave a node: a bit for each direction
    pub(crate) fn wege_an(&self, k: usize, lage: usize) -> u8 {
        match lage {
            0 => STRASSEN.iter().fold(0, |m, &c| m | self.kanten[c as usize][k]),
            1 => self.kanten[Klasse::Autobahn as usize][k],
            _ => self.kanten[Klasse::Bahn as usize][k],
        }
    }

    /// what it costs besides that a new way of this kind goes from k to n in the direction r where others of its kind are: beside one, into one,
    /// out of one, across one between the nodes
    fn neben_anderen(&self, k: usize, n: usize, r: usize, l: f32, lage: usize) -> f32 {
        let (vk, vn) = (self.nahe[lage][k], self.nahe[lage][n]);
        let mut c = match vn { 2 => 1.1 * l, 1 => 0.45 * l, _ => 0.0 };
        if vk.max(vn) < 2 {
            return c;
        }
        let spitz = |m: u8, r: usize| m >> ((r + 1) & 7) & 1 == 1 || m >> ((r + 7) & 7) & 1 == 1;
        for (q, v, r) in [(k, vk, r), (n, vn, (r + 4) & 7)] {
            if v == 3 {
                let m = self.wege_an(q, lage);
                if m == 0 {
                    continue;
                }
                // (junctions stand on dry ground, have four arms at the most, none beside another)
                if self.quer[q] > 0.0 { c += 900.0; }
                if self.bau[lage][q] { c += 14_000.0; }
                if m.count_ones() >= 4 { c += 700.0; }
                if spitz(m, r) { c += if lage == 0 { 90.0 } else { 0.0 }; }
            }
        }
        // (two diagonals cross where no node is)
        let (dx, dz) = RICHTUNG[r];
        if dx != 0 && dz != 0 {
            let a = (k as i32 + dx) as usize;
            if let Some(q) = RICHTUNG.iter().position(|&d| d == (-dx, dz)) && self.wege_an(a, lage) >> q & 1 == 1 {
                c += 2500.0;
            }
        }
        c
    }

    /// the nodes within so many steps of a class's lines
    fn neben(&self, klasse: Klasse, weit: i32) -> Vec<bool> {
        let mut v = vec![false; self.h.len()];
        for k in 0..self.h.len() {
            if self.kanten[klasse as usize][k] != 0 {
                let (i, j) = (k as i32 % self.nx, k as i32 / self.nx);
                for (p, q) in (-weit..=weit).flat_map(|a| (-weit..=weit).map(move |b| (i + a, j + b))) {
                    if p >= 0 && q >= 0 && p < self.nx && q < self.nz {
                        v[(q * self.nx + p) as usize] = true;
                    }
                }
            }
        }
        v
    }

    /// marks what hangs together with a node along the railway (haupt)
    pub(crate) fn hauptnetz(&mut self, von: usize) {
        self.haupt.clear();
        self.haupt.resize(self.h.len(), false);
        let mut offen = vec![von];
        self.haupt[von] = true;
        while let Some(k) = offen.pop() {
            for (r, (dx, dz)) in RICHTUNG.into_iter().enumerate() {
                if self.kanten[Klasse::Bahn as usize][k] >> r & 1 == 1 {
                    let n = (k as i32 + dz * self.nx + dx) as usize;
                    if !self.haupt[n] {
                        self.haupt[n] = true;
                        offen.push(n);
                    }
                }
            }
        }
    }

    /// the cheapest way from a to b (None: to the nearest road; for a railway to what is marked in haupt)
    pub(crate) fn suche(&mut self, a: usize, b: Option<usize>, klasse: Klasse, hoechstens: f32) -> Vec<usize> {
        let mut ar = core::mem::take(&mut self.arbeit);
        let (weg, bau) = self.weg(&mut ar, a, b, klasse, hoechstens);
        (self.arbeit, self.bau_neu) = (ar, bau);
        weg
    }

    /// the same with a memory of the caller's -> the way, those of its nodes that lie in a tunnel or on a viaduct
    pub(crate) fn weg(&self, ar: &mut Arbeit, a: usize, b: Option<usize>, klasse: Klasse, hoechstens: f32) -> (Vec<usize>, Vec<usize>) {
        if b.is_some_and(|b| self.teil[a] != self.teil[b]) {
            return Default::default();
        }
        let Some(mut k) = self.laufen(ar, a, b.map_or(Ziel::Netz, Ziel::Knoten), klasse, hoechstens) else { return Default::default() };
        let (mut weg, mut bau) = (vec![k], Vec::new());
        while ar.v[k].von < 8 {
            let (dx, dz) = RICHTUNG[ar.v[k].von as usize];
            let n = ar.v[k].sprung;
            for i in 0..n {
                k = (k as i32 - dz * self.nx - dx) as usize;
                weg.push(k);
                if i + 1 < n {
                    bau.push(k);
                }
            }
        }
        weg.reverse();
        (weg, bau)
    }

    /// how long the cheapest way of that class is from a node to every other (m; f32::MAX: there is none).  Over the bare land: what is built already counts
    pub(crate) fn fluten(&self, a: usize, klasse: Klasse) -> Vec<f32> {
        let mut ar = Arbeit { lang: vec![f32::MAX; self.h.len()], ..Arbeit::default() };
        self.laufen(&mut ar, a, Ziel::Alles, klasse, f32::MAX);
        ar.lang
    }

    /// goes over the grid from a, the cheapest nodes first, until it is there -> where it ended
    fn laufen(&self, ar: &mut Arbeit, a: usize, ziel: Ziel, klasse: Klasse, hoechstens: f32) -> Option<usize> {
        ar.v.resize(self.h.len(), Schritt::default());
        ar.lauf += 1;
        let lauf = ar.lauf;
        let (b, dort) = match ziel { Ziel::Knoten(b) => (Some(b), Some(self.stellen[b])), _ => (None, None) };
        let (auto, bahn) = (klasse == Klasse::Autobahn, klasse == Klasse::Bahn);
        let schwer = auto || bahn;
        // (what a metre costs at least, nearly: a little more than what is there already does, for a tenth of the time)
        let billig = if self.eigen { 1.0 } else if auto { 0.8 } else if bahn { 0.85 } else { 0.72 };
        let rest = |k: usize| dort.map_or(0.0, |z| { let p = self.stellen[k]; billig * sqrt_fast((p.0 - z.0) * (p.0 - z.0) + (p.1 - z.1) * (p.1 - z.1)) });
        let mut haufen: BinaryHeap<Reverse<(u32, u32)>> = BinaryHeap::new();
        ar.v[a] = Schritt { marke: lauf, wert: 0.0, von: 8, sprung: 1 };
        let mit_laenge = !ar.lang.is_empty();
        if mit_laenge {
            ar.lang[a] = 0.0;
        }
        // (a line that shall make the way shorter goes through a mountain rather than round it)
        let bau = kunstbau(klasse).map(|b| if self.zur_not { Kunstbau { lang: [170, 30], tief: 90.0, ..b } } else if self.eigen { Kunstbau { tunnel: 0.6 * b.tunnel, enden: 0.6 * b.enden, ..b } } else if self.sanfter { Kunstbau { tunnel: 0.5 * b.tunnel, enden: 0.5 * b.enden, lang: [b.lang[0], b.lang[1] - 2], ..b } } else { b });
        haufen.push(Reverse((rest(a).to_bits(), a as u32)));
        let steil = klasse.steil();
        // (steeper than so many times what the class likes it goes nowhere: round it, through it, over it, or not at all)
        let nie = match klasse { Klasse::Bahn => 1.6, Klasse::Autobahn => 1.45, Klasse::Haupt => 1.9, Klasse::Neben => 1.8, Klasse::Waldweg => 1.7, _ => 1.7 };
        let (nie, ab_hier) = if self.sanfter { (1.02, 0.92) } else { (nie, 1.1) };
        // (what a turn of 45 and of 90 degrees costs)
        let kurve = match klasse { Klasse::Autobahn => [60.0, 1500.0], Klasse::Bahn => [110.0, 4000.0], Klasse::Haupt => [22.0, 260.0], Klasse::Neben => [12.0, 110.0], Klasse::Waldweg => [3.0, 26.0], _ => [8.0, 60.0] };
        let laune = match klasse { Klasse::Autobahn | Klasse::Bahn => 0.0, _ if self.eigen => 0.1, Klasse::Haupt => 0.55, Klasse::Waldweg => 1.3, _ => 1.0 };
        while let Some(Reverse((f, k))) = haufen.pop() {
            let k = k as usize;
            let g = ar.v[k].wert;
            if f32::from_bits(f) > g + rest(k) + 0.01 {
                continue;
            }
            let fertig = match ziel {
                Ziel::Knoten(b) => k == b,
                Ziel::Netz if bahn => self.haupt[k],
                Ziel::Netz => k != a && self.strasse_da(k),
                Ziel::Alles => false,
            };
            if fertig {
                return Some(k);
            }
            if g > hoechstens {
                return None;
            }
            let (i, j) = (k as i32 % self.nx, k as i32 / self.nx);
            let her = ar.v[k].von;
            for (r, (dx, dz)) in RICHTUNG.into_iter().enumerate() {
                let (p, q) = (i + dx, j + dz);
                if p < 1 || q < 1 || p >= self.nx - 1 || q >= self.nz - 1 {
                    continue;
                }
                let n = (q * self.nx + p) as usize;
                if (self.quer[n] < 0.0 || !schwer && self.lager[n]) && Some(n) != b {
                    continue;
                }
                let l = { let (a, b) = (self.stellen[k], self.stellen[n]); sqrt_fast((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1)) };
                let h = &self.sanft[usize::from(!schwer)];
                let auf = (h[n] - h[k]).abs() / l;
                let t = auf / steil;
                // (what is built already has no slope any more)
                let da = self.kanten[klasse as usize][k] >> r & 1 == 1;
                let hang = if da { 0.6 * t.min(1.0) } else if schwer { 0.3 * t + 0.8 * t * t + 40.0 * (t - 1.1).max(0.0) * (t - 1.1).max(0.0) + if self.sanfter { 60.0 * (t - 0.8).max(0.0) * (t - 0.8).max(0.0) } else { 0.0 } } else { 0.6 * t + 1.5 * t * t * t.min(4.0) + 14.0 * (t - 1.2).max(0.0) * (t - 1.2).max(0.0) };
                let mut c = l * (1.0 + hang + laune * self.laune[n].max(0.0)) + self.quer[n];
                let mut knick = 0.0;
                if her < 8 {
                    let w = (r as i32 - her as i32).rem_euclid(8).min((her as i32 - r as i32).rem_euclid(8));
                    knick = match w { 0 => 0.0, 1 => kurve[0], 2 => kurve[1], _ => 9000.0 };
                    c += knick;
                }
                // ---- too steep: straight through the mountain or over the valley, to the first place where it can go on
                if let (Some(b), true) = (bau, t > ab_hier && !da && knick <= kurve[0]) {
                    let hinauf = self.h[n] > self.h[k];
                    let (mut lo, mut hi, mut grund) = (f32::MIN, f32::MAX, self.h[n]);
                    for m in 2..=b.lang[usize::from(!hinauf)] {
                        let v = self.h[(k as i32 + (m - 1) * (dz * self.nx + dx)) as usize] - self.h[k];
                        // (the line stays under the mountain, over the valley)
                        if hinauf { hi = hi.min((v + 2.0) / (m - 1) as f32) } else { lo = lo.max((v - 2.0) / (m - 1) as f32) }
                        let (p, q) = (i + m * dx, j + m * dz);
                        if p < 1 || q < 1 || p >= self.nx - 1 || q >= self.nz - 1 {
                            break;
                        }
                        let z = (q * self.nx + p) as usize;
                        // (nor through a place where another of its kind is: they would meet in the mountain)
                        let vor = (z as i32 - dz * self.nx - dx) as usize;
                        if self.quer[z] < 0.0 || hinauf && self.quer[z] > 90.0 || self.wege_an(vor, lage(klasse)) != 0 {
                            break;
                        }
                        grund = grund.min(self.h[z]);
                        let je = (self.h[z] - self.h[k]) / m as f32;
                        let l = { let (a, b) = (self.stellen[k], self.stellen[z]); sqrt_fast((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1)) };
                        if je < lo || je > hi || (self.h[z] - self.h[k]).abs() > 0.95 * steil * l || m < 3 {
                            continue;
                        }
                        if !hinauf && self.h[k].min(self.h[z]) - grund > b.tief {
                            break;
                        }
                        // (a viaduct ends at the slope over there, not somewhere on the plain)
                        if !hinauf && m > 4 && (self.h[z] - self.h[vor]) < 0.6 * steil * M {
                            continue;
                        }
                        let w = g + knick + b.enden + l * if hinauf { b.tunnel } else { b.viadukt };
                        if ar.v[z].marke != lauf || w < ar.v[z].wert - 0.01 {
                            ar.v[z] = Schritt { marke: lauf, wert: w, von: r as u8, sprung: m as u8 };
                            if mit_laenge {
                                ar.lang[z] = ar.lang[k] + l;
                            }
                            haufen.push(Reverse(((w + rest(z)).to_bits(), z as u32)));
                        }
                        break;
                    }
                }
                if schwer {
                    if !da {
                        c += l * (18.0 * (self.hang[n] - 0.06)).clamp(0.0, 3.5);
                    }
                    // (a railway goes through a town rather than round it)
                    c += self.ort[n] * if bahn { 0.12 } else { 1.0 };
                    if self.kanten[klasse as usize][k] >> r & 1 == 1 {
                        c *= if self.eigen { 1.25 } else if bahn { 0.7 } else { 0.62 };
                    } else {
                        c += self.neben_anderen(k, n, r, l, lage(klasse));
                    }
                    if self.kanten[klasse as usize][k] >> r & 1 == 1 {
                    } else if self.kanten[if auto { Klasse::Bahn } else { Klasse::Autobahn } as usize][n] != 0 {
                        c += 300.0;
                    }
                } else {
                    let schon = STRASSEN.iter().any(|&q| q <= klasse && self.kanten[q as usize][k] >> r & 1 == 1);
                    let anders = !schon && STRASSEN.iter().any(|&q| self.kanten[q as usize][k] >> r & 1 == 1);
                    if schon {
                        c *= if self.eigen { 1.1 } else { 0.42 };
                    } else if anders {
                        c *= 0.55;
                    } else {
                        c += self.neben_anderen(k, n, r, l, 0);
                        // (no way joins or leaves another right beside a motorway, nor a main road beside the railway: there that one is on its
                        // way up to a bridge)
                        let hoch = |k: usize| self.auto[k] && self.strasse_da(k) || self.schiene[k] && self.kanten[Klasse::Haupt as usize][k] != 0;
                        if !self.auto.is_empty() && (hoch(k) || hoch(n)) {
                            c += 1400.0;
                        }
                        // (over a motorway: a bridge; over the railway: a crossing.  Not along them)
                        if self.kanten[Klasse::Autobahn as usize][n] != 0 {
                            c += 260.0;
                        }
                        if self.kanten[Klasse::Bahn as usize][n] != 0 {
                            c += 130.0;
                        }
                    }
                }
                if t > nie && !da && !STRASSEN.iter().any(|&q| !schwer && self.kanten[q as usize][k] >> r & 1 == 1) {
                    continue;
                }
                let w = g + c;
                if ar.v[n].marke != lauf || w < ar.v[n].wert - 0.01 {
                    ar.v[n] = Schritt { marke: lauf, wert: w, von: r as u8, sprung: 1 };
                    if mit_laenge {
                        ar.lang[n] = ar.lang[k] + l;
                    }
                    haufen.push(Reverse(((w + rest(n)).to_bits(), n as u32)));
                }
            }
        }
        None
    }

    /// through several places one after the other without touching those between: led past them.  `bis_netz`: only as far as to the first way of its kind
    fn vorbei(&mut self, punkte: &[P], klasse: Klasse, bis_netz: bool) {
        let mut weg: Vec<usize> = Vec::new();
        let mut bau = Vec::new();
        let mut knicke = Vec::new();
        for p in punkte.windows(2) {
            let (a, e) = (self.i(p[0]), self.i(p[1]));
            let hoechstens = 14.0 * weit(p[0], p[1]) + 20_000.0;
            let mut w = self.suche(a, Some(e), klasse, hoechstens);
            if w.is_empty() {
                self.zur_not = true;
                w = self.suche(a, Some(e), klasse, hoechstens);
                self.zur_not = false;
            }
            if w.is_empty() {
                // (it ends here: what is done stays)
                break;
            }
            knicke.push(weg.len());
            bau.append(&mut self.bau_neu);
            weg.extend(w.into_iter().skip(usize::from(!weg.is_empty())));
        }
        for &m in knicke.iter().skip(1).rev() {
            // (as far to both sides as it goes there and comes back: then it goes past that place some way off, not to it on a spur)
            let mut um = 50;
            let (a, e) = loop {
                let (a, e) = (m.saturating_sub(um), (m + um).min(weg.len().saturating_sub(1)));
                let quer = |k: usize| ((k as i32 % self.nx) as f32, (k as i32 / self.nx) as f32);
                if um >= 400 || a >= e || (e - a) as f32 <= 1.55 * weit(quer(weg[a]), quer(weg[e])) {
                    break (a, e);
                }
                um += 25;
            };
            if a >= e {
                continue;
            }
            let w = self.suche(weg[a], Some(weg[e]), klasse, f32::MAX);
            if !w.is_empty() {
                weg.splice(a..=e, w);
                bau.append(&mut self.bau_neu);
            }
        }
        if bis_netz && let Some(i) = weg.iter().position(|&k| self.wege_an(k, lage(klasse)) != 0) {
            weg.truncate(i + 1);
        }
        self.bau_neu = bau;
        self.merken(&weg, klasse);
    }
}

/// pairs with nobody between them: `kreis`: nobody in the circle over them (Gabriel), else nobody nearer to both (fewer)
fn nachbarn(p: &[P], kreis: bool, hoechstens: f32) -> Vec<(usize, usize, f32)> {
    let mut out = Vec::new();
    for a in 0..p.len() {
        for b in a + 1..p.len() {
            let d2 = (p[a].0 - p[b].0) * (p[a].0 - p[b].0) + (p[a].1 - p[b].1) * (p[a].1 - p[b].1);
            if d2 > hoechstens * hoechstens {
                continue;
            }
            let frei = p.iter().enumerate().all(|(c, o)| {
                c == a || c == b || {
                    let q = |i: usize| (p[i].0 - o.0) * (p[i].0 - o.0) + (p[i].1 - o.1) * (p[i].1 - o.1);
                    if kreis { q(a) + q(b) > d2 } else { q(a).max(q(b)) > d2 }
                }
            });
            if frei {
                out.push((a, b, sqrt(d2)));
            }
        }
    }
    out.sort_by(|a, b| a.2.total_cmp(&b.2));
    out
}

/// joined places and how far it is between them along what is joined
struct Bund {
    an: Vec<Vec<(usize, f32)>>,
}

impl Bund {
    fn dazu(&mut self, a: usize, b: usize, d: f32) {
        self.an[a].push((b, d));
        self.an[b].push((a, d));
    }

    /// from a to b, no farther than `hoechstens`
    fn weit(&self, a: usize, b: usize, hoechstens: f32) -> bool {
        let mut best: Vec<(usize, f32)> = vec![(a, 0.0)];
        let mut fertig: Vec<usize> = Vec::new();
        while let Some(i) = (0..best.len()).min_by(|&i, &j| best[i].1.total_cmp(&best[j].1)) {
            let (k, d) = best.swap_remove(i);
            if k == b {
                return true;
            }
            if fertig.contains(&k) {
                continue;
            }
            fertig.push(k);
            for &(n, l) in &self.an[k] {
                if d + l <= hoechstens && !fertig.contains(&n) {
                    best.push((n, d + l));
                }
            }
        }
        false
    }
}

/// the net while it is being made (lib.rs calls its steps in turn)
#[derive(Clone)]
pub struct Planer<'a> {
    pub(crate) g: Gitter,
    pub(crate) f: &'a Feld,
    pub(crate) w: &'a Wasser,
    pub(crate) salz: u32,
}

/// a way that is wanted: from a node to a node (None: to the nearest road), its class, what it may cost
#[derive(Clone, Copy)]
pub(crate) struct Wunsch {
    pub von: usize,
    pub nach: Option<usize>,
    pub klasse: Klasse,
    pub hoechstens: f32,
}

/// so many searches go on at once at most (whatever the machine has: the net does not depend on it)
const HAENDE: usize = 16;

impl<'a> Planer<'a> {
    /// Many ways, one after the other, each finds what those before it built.  Those whose surroundings do not touch are looked for at the same time: the order
    /// matters only among neighbours.  -> for each: was there a way
    pub(crate) fn wege_bauen(&mut self, w: &[Wunsch], werk: &Werk) -> Vec<bool> {
        let g = &self.g;
        let umkreis: Vec<[f32; 4]> = w.iter().map(|w| {
            let a = g.stellen[w.von];
            let b = w.nach.map_or(a, |b| g.stellen[b]);
            let r = if w.nach.is_some() { 900.0 + 0.30 * weit(a, b) } else if w.klasse == Klasse::Waldweg { 1300.0 } else { 2200.0 };
            [a.0.min(b.0) - r, a.1.min(b.1) - r, a.0.max(b.0) + r, a.1.max(b.1) + r]
        }).collect();
        let mut da = vec![false; w.len()];
        let mut offen: Vec<usize> = (0..w.len()).collect();
        let mut arbeiten: Vec<Arbeit> = vec![Arbeit::default(); HAENDE];
        while !offen.is_empty() {
            // ---- who goes first: whose surroundings nobody before it in the row touches
            let mut runde: Vec<usize> = Vec::new();
            let mut spaeter: Vec<usize> = Vec::new();
            for (n, &k) in offen.iter().enumerate() {
                if runde.len() >= 4 * HAENDE || n > 600 {
                    spaeter.extend(&offen[n..]);
                    break;
                }
                let u = umkreis[k];
                let frei = runde.iter().chain(&spaeter).all(|&j| { let v = umkreis[j]; u[2] < v[0] || v[2] < u[0] || u[3] < v[1] || v[3] < u[1] });
                if frei { runde.push(k) } else { spaeter.push(k) }
            }
            offen = spaeter;
            // ---- (those that are there already ask for nothing)
            let g = &self.g;
            let mut funde: Vec<Vec<(usize, (Vec<usize>, Vec<usize>))>> = vec![Vec::new(); HAENDE];
            let runde = &runde;
            (werk.kisten)(arbeiten.iter_mut().zip(&mut funde).enumerate().map(|(h, (ar, aus))| Box::new(move || {
                for &k in runde.iter().skip(h).step_by(HAENDE) {
                    let q = w[k];
                    if q.nach.is_some() || !g.strasse_da(q.von) {
                        aus.push((k, g.weg(ar, q.von, q.nach, q.klasse, q.hoechstens)));
                    }
                }
            }) as Box<dyn FnOnce() + Send + '_>).collect());
            let mut funde: Vec<(usize, (Vec<usize>, Vec<usize>))> = funde.into_iter().flatten().collect();
            funde.sort_unstable_by_key(|f| f.0);
            for &k in runde {
                da[k] = true;
            }
            for (k, (weg, bau)) in funde {
                da[k] = !weg.is_empty();
                self.g.bau_neu = bau;
                self.g.merken(&weg, w[k].klasse);
            }
        }
        da
    }

    /// the grid over the land.  Of the places it knows the barracks and the bases (the others: orte_eintragen)
    pub fn neu(f: &'a Feld, w: &'a Wasser, orte: &[Ort], salz: u32, werk: &Werk) -> Planer<'a> {
        let (nx, nz) = (((X1 - X0 + 2.0 * RAND) / M) as i32 + 1, ((Z1 - Z0 + 2.0 * RAND) / M) as i32 + 1);
        let n = (nx * nz) as usize;
        let mut g = Gitter {
            salz,
            stellen: (0..n).map(|k| biegen((k as i32 % nx) as f32 * M + X0 - RAND, (k as i32 / nx) as f32 * M + Z0 - RAND, salz)).collect(),
            laune: vec![0.0; n],
            nx,
            nz,
            h: vec![0.0; n],
            sanft: Default::default(),
            quer: vec![0.0; n],
            ort: vec![0.0; n],
            kanten: core::array::from_fn(|_| vec![0; n]),
            arbeit: Arbeit::default(),
            teil: vec![0; n],
            haupt: Vec::new(),
            auto: Vec::new(),
            schiene: Vec::new(),
            nahe: core::array::from_fn(|_| vec![0; n]),
            zwei: vec![0; n],
            bau: core::array::from_fn(|_| vec![false; n]),
            bau_neu: Vec::new(),
            eigen: false,
            hang: Vec::new(),
            lager: vec![false; n],
            zur_not: false,
            sanfter: false,
        };
        const JE: usize = 4096;
        let stellen = &g.stellen;
        let werte: Vec<Vec<[f32; 3]>> = werk.alle(n.div_ceil(JE), &|t| (t * JE..((t + 1) * JE).min(n)).map(|k| {
            let (x, z) = stellen[k];
            let mut quer = if vom_platz(x, z) < 1950.0 { -1.0 } else { 0.0 };
            // (nor through a base's fence, nor out into the green land behind the barracks)
            if w.see(x, z).is_some_and(|s| s.0 < 40.0) || crate::jenseits(x) || z.abs() > Z1 - 20.0 || crate::tiefe(x) < 3500.0 && orte.iter().any(|o| o.im_lager(x, z, 25.0)) {
                quer = -1.0;
            }
            if let Some([d, _, halb]) = if quer >= 0.0 { w.fluss(x, z) } else { None } && d < 32.0 {
                quer = if halb > 12.0 { if d < 0.0 { 900.0 } else { 160.0 } } else if halb > 3.0 { 110.0 } else { 30.0 };
            }
            [f.spline(x, z), 0.20 + 0.36 * grad(x / 640.0, z / 640.0, salz ^ 0x2A3), quer]
        }).collect());
        for (k, v) in werte.iter().flatten().enumerate() {
            [g.h[k], g.laune[k], g.quer[k]] = *v;
        }
        drop(werte);
        for o in orte.iter().filter(|o| o.art == OrtArt::Stuetzpunkt) {
            let q = (o.radius / M) as i32 + 4;
            let k0 = g.i((o.x, o.z)) as i32;
            for (a, b) in (-q..=q).flat_map(|a| (-q..=q).map(move |b| (a, b))) {
                let (i, j) = (k0 % nx + a, k0 / nx + b);
                if i > 0 && j > 0 && i < nx - 1 && j < nz - 1 {
                    let k = (j * nx + i) as usize;
                    let p = g.stellen[k];
                    let (u, n) = o.lager_innen(p.0, p.1);
                    let gasse = u > crate::orte::LAGER_TOR.0 + 90.0 && (n - crate::orte::LAGER_TOR.1 - 20.0).abs() < 62.0;
                    g.lager[k] = weit(p, (o.x, o.z)) < o.rand() + 70.0 && !gasse;
                }
            }
        }
        g.sanft = [mittel(&g.h, nx as usize, nz as usize, 2), mittel(&g.h, nx as usize, nz as usize, 1)];
        g.hang = (0..n as i32).map(|k| {
            let (i, j) = (k % nx, k / nx);
            if i < 2 || j < 2 || i > nx - 3 || j > nz - 3 {
                return 0.0;
            }
            let h = |d: i32| g.sanft[1][(k + d) as usize];
            let (a, b) = ((h(2) - h(-2)) / (4.0 * M), (h(2 * nx) - h(-2 * nx)) / (4.0 * M));
            sqrt_fast(a * a + b * b)
        }).collect();
        // ---- the pieces of land that no water parts
        let mut nr = 0u16;
        let mut stapel: Vec<u32> = Vec::new();
        for k in 0..n {
            if g.quer[k] < 0.0 || g.teil[k] != 0 {
                continue;
            }
            nr = nr.saturating_add(1);
            g.teil[k] = nr;
            stapel.push(k as u32);
            while let Some(q) = stapel.pop() {
                let (i, j) = (q as i32 % nx, q as i32 / nx);
                for (dx, dz) in RICHTUNG {
                    let (a, b) = (i + dx, j + dz);
                    if a >= 1 && b >= 1 && a < nx - 1 && b < nz - 1 {
                        let m = (b * nx + a) as usize;
                        if g.quer[m] >= 0.0 && g.teil[m] == 0 {
                            g.teil[m] = nr;
                            stapel.push(m as u32);
                        }
                    }
                }
            }
        }
        Planer { g, f, w, salz }
    }

    /// where the places lie: motorways keep off them
    pub fn orte_eintragen(&mut self, orte: &[Ort]) {
        let g = &mut self.g;
        let (nx, nz) = (g.nx, g.nz);
        for o in orte.iter() {
            let r = o.radius + match o.art { OrtArt::Grossstadt => 500.0, OrtArt::Weiler => 180.0, _ => 300.0 };
            let q = (r / M) as i32 + 1;
            let k0 = g.i((o.x, o.z)) as i32;
            for b in -q..=q {
                for a in -q..=q {
                    let (i, j) = (k0 % nx + a, k0 / nx + b);
                    if i >= 0 && j >= 0 && i < nx && j < nz && ((a * a + b * b) as f32) * M * M < r * r {
                        let c = &mut g.ort[(j * nx + i) as usize];
                        *c = c.max(match o.art { OrtArt::Grossstadt => 1200.0, OrtArt::Weiler => 900.0, _ => 1000.0 });
                    }
                }
            }
        }
    }

    /// what lies beyond the region: places on its northern and southern rim that roads lead to; from there on they go straight on (trassen.rs, `hinaus`)
    /// (each where the rim is lowest near by: a valley leads out, not a peak)
    fn aussen(&self, je: f32, nr: i32) -> Vec<P> {
        let mut v = Vec::new();
        let w = |i: i32, q: i32| rand01(i, q + 10 * nr, self.salz ^ 0x2B1) - 0.5;
        let n = ((X1 - X0) / je) as i32;
        for i in 0..n {
            for (q, z) in [(0, Z0 + RANDNETZ), (1, Z1 - RANDNETZ)] {
                v.push(self.tief((X0 + (i as f32 + 0.5 + 0.6 * w(i, q)) * je, z), 0.4 * je));
            }
        }
        // (nobody leaves over a wall or by boat, nobody behind the barracks: there the world of men ends)
        v.retain(|p| crate::tiefe(p.0) > 3000.0 && self.f.spline(p.0, p.1) < 640.0 && self.g.quer[self.g.i(*p)] >= 0.0 && self.ausweg(*p) < 22.0);
        v
    }

    /// what goes straight on beyond the edge from there: how many metres of mountain or valley lie in its way at most
    fn ausweg(&self, p: P) -> f32 {
        let (h, aus) = (self.f.spline(p.0, p.1), if p.1 < 0.0 { -1.0 } else { 1.0 });
        (1..=9).map(|i| { let d = 310.0 * i as f32; ((self.f.spline(p.0, p.1 + aus * d) - h).abs() - 0.03 * d).max(0.0) }).fold(0.0, f32::max)
    }

    /// the lowest place on the rim within `r` of one on it (as low as near: 30 m for a kilometre)
    fn tief(&self, p: P, r: f32) -> P {
        let laengs = (1.0f32, 0.0f32);
        let mut best = (f32::MAX, p);
        for i in -12..=12 {
            let d = i as f32 / 12.0 * r;
            let q = (p.0 + laengs.0 * d, p.1 + laengs.1 * d);
            let w = self.f.spline(q.0, q.1) + 0.03 * d.abs() + 4.0 * self.ausweg(q) + if self.g.quer[self.g.i(q)] < 0.0 { 2000.0 } else { 0.0 };
            if w < best.0 {
                best = (w, q);
            }
        }
        best.1
    }

    /// where a city's or a town's station lies: beside its middle, on the side the line comes by
    fn bahnhof(&self, o: &Ort, von: P, nach: P) -> P {
        let q = lot(o.x, o.z, von.0, von.1, nach.0, nach.1);
        let m = (von.0 + (nach.0 - von.0) * q[1] - o.x, von.1 + (nach.1 - von.1) * q[1] - o.z);
        let l = sqrt(m.0 * m.0 + m.1 * m.1).max(1.0);
        if o.art == OrtArt::Stuetzpunkt {
            // (a base has a stretch of its own for it, before its fence)
            let [a, b] = o.lager_bahn();
            return (0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1));
        }
        let r = match o.art { OrtArt::Grossstadt => 0.42 * o.gedacht(), _ => 0.62 * o.gedacht() };
        let mut best = (f32::MAX, (o.x, o.z));
        for i in 0..16 {
            let (s, c) = crate::noise::sin_cos(i as f32 * core::f32::consts::TAU / 16.0);
            let p = (o.x + c * r, o.z + s * r);
            let nass = if self.w.nass(p.0, p.1, 60.0) { 3.0 } else { 0.0 };
            let wert = nass - (c * m.0 + s * m.1) / l + 14.0 * self.f.neigung(p.0, p.1, 120.0);
            if wert < best.0 {
                best = (wert, p);
            }
        }
        best.1
    }

    /// the railway: between the loading yards, the cities, the towns (each has a barracks tanks come to by train), out over the rim
    pub fn bahn(&mut self, orte: &[Ort], werk: &Werk) {
        let mut p: Vec<P> = orte.iter().filter(|o| o.art == OrtArt::Platz).map(ladehof).collect();
        let hoefe = p.len();
        let staedte: Vec<&Ort> = orte.iter().filter(|o| matches!(o.art, OrtArt::Stuetzpunkt | OrtArt::Grossstadt | OrtArt::Stadt)).collect();
        p.extend(staedte.iter().map(|o| (o.x, o.z)));
        let innen = p.len();
        p.extend(self.aussen(24_000.0, 3));
        // ---- the least net that joins them all, then what would be a long way round between cities
        let kanten = nachbarn(&p, true, 48_000.0);
        let mut gruppe: Vec<usize> = (0..p.len()).collect();
        let mut bund = Bund { an: vec![Vec::new(); p.len()] };
        let mut nimm: Vec<(usize, usize)> = Vec::new();
        for &(a, b, d) in &kanten {
            let (ga, gb) = (gruppe[a], gruppe[b]);
            // (no two towns are joined by way of the region's edge: out there one line goes, from whoever is nearest)
            if a >= innen || b >= innen {
                if a < innen && !nimm.iter().any(|&(_, x)| x == b) {
                    nimm.push((a, b));
                }
                continue;
            }
            if ga != gb {
                for g in gruppe.iter_mut().filter(|g| **g == gb) {
                    *g = ga;
                }
            } else {
                let gross = |i: usize| i < hoefe || i < innen && staedte[i - hoefe].art == OrtArt::Grossstadt;
                if !(gross(a) && gross(b)) || bund.weit(a, b, 1.7 * d) {
                    continue;
                }
            }
            bund.dazu(a, b, d);
            nimm.push((a, b));
        }
        // (from each main barracks to the great city in the middle a trunk line: from town to town, no long way round.  Neither side has the farther way)
        let mut stamm: Vec<(usize, usize)> = Vec::new();
        let grosse = crate::orte::mitte(orte).map(|m| (orte[m].x, orte[m].z));
        if let Some(m) = (hoefe..innen).find(|&i| Some(p[i]) == grosse) {
            // (as long as a line over the land really is, not as the crow flies: between all of a side's places that could be a stop, each search on a hand of
            // its own)
            let halte: Vec<Vec<usize>> = (0..hoefe).map(|hof| {
                let seite = |i: usize| i == m || (p[i].0 < crate::MITTE) == (p[hof].0 < crate::MITTE);
                (0..innen).filter(|&i| i == hof || i >= hoefe && seite(i) && (i == m || staedte[i - hoefe].art != OrtArt::Stuetzpunkt)).collect()
            }).collect();
            let g = &self.g;
            let luft = |a: usize, b: usize| weit(p[a], p[b]);
            let paare: Vec<(usize, usize, usize)> = halte.iter().enumerate().flat_map(|(s, v)| {
                let hof = v[0];
                v.iter().enumerate().flat_map(move |(k, &a)| v[k + 1..].iter().map(move |&b| (s, a, b))).filter(move |&(_, a, b)| {
                    // (only what can lie on the way: no step back, no step over half of the land but for the whole of it)
                    let um = |i: usize| luft(hof, i) + luft(i, m) < 1.32 * luft(hof, m) + 3000.0;
                    um(a) && um(b) && (luft(a, b) < 26_000.0 || a == hof && b == m)
                }).collect::<Vec<_>>()
            }).collect();
            let mut laengen = vec![f32::MAX; paare.len()];
            const HAENDE: usize = 12;
            let teile = werk.alle(HAENDE, &|t| {
                let mut ar = Arbeit::default();
                (t..paare.len()).step_by(HAENDE).map(|k| {
                    let (_, a, b) = paare[k];
                    let (w, _) = g.weg(&mut ar, g.i(p[a]), Some(g.i(p[b])), Klasse::Bahn, 400_000.0);
                    (k, if w.is_empty() { f32::MAX } else { w.windows(2).map(|q| weit(g.stellen[q[0]], g.stellen[q[1]])).sum::<f32>() })
                }).collect::<Vec<_>>()
            });
            for (k, l) in teile.into_iter().flatten() {
                laengen[k] = l;
            }
            // (the more a long step counts, the more stops it has and the longer it is: for each side the ways from few stops to many)
            let wege: Vec<Vec<(f32, Vec<usize>)>> = halte.iter().enumerate().map(|(s, halt)| [1.0f32, 1.05, 1.1, 1.16, 1.23, 1.32, 1.42].iter().filter_map(|&hoch| {
                let mut d = vec![f32::MAX; innen];
                let mut von = vec![usize::MAX; innen];
                let mut offen = halt.clone();
                d[halt[0]] = 0.0;
                while let Some(k) = (0..offen.len()).min_by(|&a, &b| d[offen[a]].total_cmp(&d[offen[b]])) {
                    let i = offen.swap_remove(k);
                    if d[i] == f32::MAX {
                        break;
                    }
                    for (q, l) in paare.iter().zip(&laengen).filter(|(q, l)| q.0 == s && (q.1 == i || q.2 == i) && **l < f32::MAX) {
                        let j = if q.1 == i { q.2 } else { q.1 };
                        let neu = d[i] + crate::math::powf(0.001 * l.max(1.0), hoch);
                        if offen.contains(&j) && neu < d[j] {
                            (d[j], von[j]) = (neu, i);
                        }
                    }
                }
                let mut kette = vec![m];
                while von[kette[kette.len() - 1]] != usize::MAX {
                    kette.push(von[kette[kette.len() - 1]]);
                }
                let lang = |a: usize, b: usize| paare.iter().zip(&laengen).find(|(q, _)| q.0 == s && (q.1, q.2) == (a.min(b), a.max(b))).map_or(0.0, |q| *q.1);
                (kette.len() > 1).then(|| (kette.windows(2).map(|w| lang(w[0], w[1])).sum(), kette))
            }).collect()).collect();
            // (of all pairs the most equal; of those about as good the one with more stops)
            let mut best: (f32, Vec<&Vec<usize>>) = (f32::MAX, wege.iter().filter_map(|w| w.last().map(|w| &w.1)).collect());
            if let [w, o] = &wege[..] {
                for (a, ka) in w {
                    for (b, kb) in o {
                        let wert = (200.0 * (a - b).abs() / (a + b) - 1.0).max(0.0) + 0.05 * (a + b) / 1000.0 - 0.6 * (ka.len() + kb.len()) as f32;
                        if wert < best.0 {
                            best = (wert, vec![ka, kb]);
                        }
                    }
                }
            }
            for w in best.1.iter().flat_map(|k| k.windows(2)) {
                let (a, i) = (w[1], w[0]);
                nimm.retain(|&(x, y)| (x, y) != (a, i) && (x, y) != (i, a));
                stamm.push((a, i));
            }
        }
        // (it is built first, whatever it costs: the others come to it)
        let trunk = stamm.len();
        stamm.append(&mut nimm);
        let nimm = stamm;
        // (the station's side: where the longest of its lines goes by)
        let mut halte = p.clone();
        for i in hoefe..innen {
            let mut an: Vec<P> = nimm.iter().filter_map(|&(a, b)| if a == i { Some(p[b]) } else if b == i { Some(p[a]) } else { None }).collect();
            an.sort_by(|a, b| weit(*b, p[i]).total_cmp(&weit(*a, p[i])));
            let o = staedte[i - hoefe];
            if let Some(&v) = an.first() {
                halte[i] = self.bahnhof(o, v, *an.get(1).unwrap_or(&v));
            }
        }
        // (a town's station wants a stretch of track along its edge, not the bend where two lines meet: they come to its two ends)
        let mut enden: Vec<[P; 2]> = halte.iter().map(|&h| [h, h]).collect();
        for (k, o) in staedte.iter().enumerate().filter(|(_, o)| matches!(o.art, OrtArt::Stadt | OrtArt::Stuetzpunkt)) {
            let q = halte[hoefe + k];
            if o.art == OrtArt::Stuetzpunkt {
                enden[hoefe + k] = o.lager_bahn();
                continue;
            }
            let l = weit(q, (o.x, o.z)).max(1.0);
            let (tx, tz) = (-(q.1 - o.z) / l, (q.0 - o.x) / l);
            let mut best = f32::MAX;
            for w in [0.0f32, 0.35, -0.35, 0.7, -0.7] {
                let (s, c) = crate::noise::sin_cos(w);
                let t = (tx * c - tz * s, tx * s + tz * c);
                let e = [-1.0f32, -0.5, 0.5, 1.0].map(|v| (q.0 + v * 290.0 * t.0, q.1 + v * 290.0 * t.1));
                let wert = 0.4 * w.abs() + e.iter().map(|p| if self.w.nass(p.0, p.1, 30.0) { 1.0 } else { 0.0 } + 9.0 * self.f.neigung(p.0, p.1, 120.0)).sum::<f32>();
                if wert < best {
                    best = wert;
                    enden[hoefe + k] = [e[0], e[3]];
                }
            }
        }
        // (a base's stretch is a dead end: whatever comes, comes to its front)
        let sackgasse = |i: usize| i >= hoefe && i < innen && staedte[i - hoefe].art == OrtArt::Stuetzpunkt;
        for (nr, (a, b)) in nimm.into_iter().enumerate() {
            let an = |i: usize, nach: P| if sackgasse(i) || weit(enden[i][0], nach) <= weit(enden[i][1], nach) { enden[i][0] } else { enden[i][1] };
            let (ha, hb) = (an(a, p[b]), an(b, p[a]));
            let (ka, kb) = (self.g.i(ha), self.g.i(hb));
            // (what would cost far too much is not built: a town in the mountains has no station then)
            let w = self.bahnweg(ka, kb, if nr < trunk { f32::MAX } else { 4.5 * weit(ha, hb) + 9_000.0 });
            self.g.merken(&w, Klasse::Bahn);
            // (two tracks between the great cities)
            let gross = |i: usize| i < hoefe || i < innen && staedte[i - hoefe].art == OrtArt::Grossstadt;
            let zwei = gross(a) && gross(b);
            if zwei {
                self.g.zweigleisig(&w);
            }
            for i in [a, b] {
                if !w.is_empty() && enden[i][0] != enden[i][1] {
                    let w = self.g.suche(self.g.i(enden[i][0]), Some(self.g.i(enden[i][1])), Klasse::Bahn, 60_000.0);
                    self.g.merken(&w, Klasse::Bahn);
                    if zwei {
                        self.g.zweigleisig(&w);
                    }
                }
            }
        }
        // (one can go by train from the one main barracks to the other, whatever it costs)
        if hoefe == 2 {
            let (ka, kb) = (self.g.i(halte[0]), self.g.i(halte[1]));
            let w = self.bahnweg(ka, kb, f32::MAX);
            self.g.merken(&w, Klasse::Bahn);
            self.g.zweigleisig(&w);
        }
        // (and to every town: where the shortest line was too dear, or hangs on nothing, one to wherever the net is nearest)
        self.g.hauptnetz(self.g.i(halte[0]));
        for i in hoefe..innen {
            let k = self.g.i(enden[i][0]);
            if self.g.haupt[k] {
                continue;
            }
            let mut w = self.g.suche(k, None, Klasse::Bahn, 150_000.0);
            if w.is_empty() {
                self.g.zur_not = true;
                w = self.g.suche(k, None, Klasse::Bahn, 400_000.0);
                self.g.zur_not = false;
            }
            if w.is_empty() {
                continue;
            }
            self.g.merken(&w, Klasse::Bahn);
            if enden[i][0] != enden[i][1] {
                let w = self.g.suche(k, Some(self.g.i(enden[i][1])), Klasse::Bahn, 60_000.0);
                self.g.merken(&w, Klasse::Bahn);
            }
            self.g.hauptnetz(self.g.i(halte[0]));
        }
    }

    /// a railway from node to node; where only a long tunnel leads there and it must be, by that
    fn bahnweg(&mut self, a: usize, b: usize, hoechstens: f32) -> Vec<usize> {
        let w = self.g.suche(a, Some(b), Klasse::Bahn, hoechstens.min(400_000.0));
        if !w.is_empty() || hoechstens < f32::MAX {
            return w;
        }
        self.g.zur_not = true;
        let w = self.g.suche(a, Some(b), Klasse::Bahn, f32::MAX);
        self.g.zur_not = false;
        w
    }

    /// the motorways, past the cities
    pub fn autobahn(&mut self, orte: &[Ort]) {
        let salz = self.salz;
        let mut stadt: Vec<(f32, f32, f32)> = orte.iter().filter(|o| o.art == OrtArt::Grossstadt).map(|o| (o.x, o.z, o.radius)).collect();
        stadt.sort_by(|a, b| a.0.total_cmp(&b.0));
        let rand = |i: i32| rand01(i, 5, salz ^ 0x2D1);
        // (along the land: past every city that lies near its way, on the side nearer to it)
        // (it comes in over the northern or the southern edge not far from the one main barracks and leaves so near the other: behind them is nothing)
        let kante = |i: i32| if rand(i) < 0.5 { Z0 + RANDNETZ } else { Z1 - RANDNETZ };
        // (not out to sea: then over the other edge)
        let hinaus = |x: f32, z: f32| {
            let p = self.tief((x, z), 5000.0);
            if self.g.quer[self.g.i(p)] >= 0.0 { p } else { self.tief((x, -z), 5000.0) }
        };
        let ende = hinaus(OST - 9000.0 - 9000.0 * rand(1), kante(6));
        let anfang = hinaus(9000.0 + 9000.0 * rand(2), kante(7));
        // (from end to end; one city after the other comes in, the one that costs the shortest way round first, none for more than 9 km)
        let mut zug: Vec<(P, f32)> = vec![(anfang, 0.0), (ende, 0.0)];
        let mut offen: Vec<usize> = (0..stadt.len()).collect();
        // (the great city on the line between the two sides it always goes by)
        let grosse = crate::orte::mitte(orte).map(|m| (orte[m].x, orte[m].z));
        if let Some(i) = (0..stadt.len()).find(|&i| Some((stadt[i].0, stadt[i].1)) == grosse) {
            offen.retain(|&k| k != i);
            zug.insert(1, ((stadt[i].0, stadt[i].1), stadt[i].2 + 900.0));
        }
        loop {
            let mut best = (9000.0f32, 0, 0);
            for (o, &i) in offen.iter().enumerate() {
                let s = (stadt[i].0, stadt[i].1);
                for k in 1..zug.len() {
                    let mehr = weit(zug[k - 1].0, s) + weit(s, zug[k].0) - weit(zug[k - 1].0, zug[k].0);
                    if mehr < best.0 {
                        best = (mehr, o, k);
                    }
                }
            }
            if best.2 == 0 {
                break;
            }
            let s = stadt[offen.remove(best.1)];
            zug.insert(best.2, ((s.0, s.1), s.2 + 900.0));
        }
        let mut l: Vec<P> = vec![anfang];
        for k in 1..zug.len() - 1 {
            let (s, r) = zug[k];
            let (v, n) = (l[l.len() - 1], zug[k + 1].0);
            let q = lot(s.0, s.1, v.0, v.1, n.0, n.1);
            let m = (v.0 + (n.0 - v.0) * q[1] - s.0, v.1 + (n.1 - v.1) * q[1] - s.1);
            let d = sqrt(m.0 * m.0 + m.1 * m.1).max(1.0);
            l.push((s.0 + m.0 / d * r, (s.1 + m.1 / d * r).clamp(Z0 + 800.0, Z1 - 800.0)));
        }
        l.push(ende);
        self.g.vorbei(&l, Klasse::Autobahn, false);
        // (across it: past one city in the west, past one in the east, or only one of them)
        let quer = if rand(3) < 0.25 { 1 } else { 2 };
        let mut genommen: Vec<f32> = Vec::new();
        for k in 0..stadt.len() {
            let i = (k * 2 + (rand(4) * stadt.len() as f32) as usize) % stadt.len();
            let s = stadt[i];
            if genommen.len() >= quer || genommen.iter().any(|x| (x - s.0).abs() < 24_000.0) || s.0 < 12_000.0 || s.0 > OST - 12_000.0 {
                continue;
            }
            genommen.push(s.0);
            let x = s.0 + if rand(10 + i as i32) < 0.5 { 1.0 } else { -1.0 } * (s.2 + 900.0);
            let (a, b) = (rand(20 + i as i32) - 0.5, rand(30 + i as i32) - 0.5);
            // (into the high mountains, out to sea it does not go: only the half that can)
            let (n, u) = (self.tief((x + 9000.0 * a, Z0 + RANDNETZ), 14_000.0), self.tief((x + 9000.0 * b, Z1 - RANDNETZ), 14_000.0));
            let geht = |p: P| self.f.spline(p.0, p.1) < 520.0 && self.g.quer[self.g.i(p)] >= 0.0 && self.ausweg(p) < 30.0;
            let mut l: Vec<P> = [Some(n).filter(|p| geht(*p)), Some((x, s.1)), Some(u).filter(|p| geht(*p))].into_iter().flatten().collect();
            // (half of it ends on the other one)
            if l.len() == 2 && l[0] == (x, s.1) {
                l.reverse();
            }
            if l.len() > 1 {
                self.g.vorbei(&l, Klasse::Autobahn, l.len() == 2);
            }
        }
        self.g.ohne_sackgassen();
    }

    /// main roads, side roads, lanes
    pub fn landstrassen(&mut self, orte: &[Ort], werk: &Werk) {
        (self.g.auto, self.g.schiene) = (self.g.neben(Klasse::Autobahn, 3), self.g.neben(Klasse::Bahn, 3));
        let mitte = |o: &Ort| if o.art == OrtArt::Platz { tor(o) } else { o.ziel() };
        let mut p: Vec<P> = orte.iter().filter(|o| o.art <= OrtArt::Stadt).map(mitte).collect();
        let innen = p.len();
        p.extend(self.aussen(15_000.0, 1));
        // (over the rim leads one road, not every one that could)
        let mut draussen: Vec<usize> = Vec::new();
        let haupt: Vec<(usize, usize, f32)> = nachbarn(&p, true, 34_000.0).into_iter().filter(|&(a, b, d)| a < innen && (b < innen || d < 22_000.0 && !draussen.contains(&b) && { draussen.push(b); true })).collect();
        let g = &self.g;
        let w: Vec<Wunsch> = haupt.iter().map(|&(a, b, d)| Wunsch { von: g.i(p[a]), nach: Some(g.i(p[b])), klasse: Klasse::Haupt, hoechstens: if b >= innen { 8.0 * d + 10_000.0 } else { f32::MAX } }).collect();
        self.wege_bauen(&w, werk);
        let haupt: Vec<(P, P, f32)> = haupt.into_iter().map(|(a, b, d)| (p[a], p[b], d)).collect();
        // ---- the villages: a net that nowhere makes long detours (a greedy spanner over the neighbours)
        let mut p: Vec<P> = orte.iter().filter(|o| o.art <= OrtArt::Dorf).map(mitte).collect();
        let innen = p.len();
        p.extend(self.aussen(8_500.0, 2));
        let mut bund = Bund { an: vec![Vec::new(); p.len()] };
        let nr = |q: P| p.iter().position(|o| *o == q);
        for (a, b, d) in haupt {
            if let (Some(a), Some(b)) = (nr(a), nr(b)) {
                bund.dazu(a, b, d);
            }
        }
        // (first as if there were a way between every two of them; then once more without those for whom there was none)
        let paare = nachbarn(&p, true, 13_000.0);
        let mut umsonst: Vec<(usize, usize)> = Vec::new();
        for _ in 0..3 {
            let mut neu: Vec<(usize, usize, f32)> = Vec::new();
            let mut probe = Bund { an: bund.an.clone() };
            for &(a, b, d) in &paare {
                if a < innen && !umsonst.contains(&(a, b)) && !(b >= innen && !probe.an[b].is_empty()) && !probe.weit(a, b, 1.9 * d) {
                    probe.dazu(a, b, d);
                    neu.push((a, b, d));
                }
            }
            if neu.is_empty() {
                break;
            }
            let g = &self.g;
            let w: Vec<Wunsch> = neu.iter().map(|&(a, b, d)| Wunsch { von: g.i(p[a]), nach: Some(g.i(p[b])), klasse: Klasse::Neben, hoechstens: 12.0 * d + 12_000.0 }).collect();
            for ((a, b, d), da) in neu.into_iter().zip(self.wege_bauen(&w, werk)) {
                if da { bund.dazu(a, b, d) } else { umsonst.push((a, b)) }
            }
        }
        // (whom none of them reached: by the shortest way there is)
        let w: Vec<Wunsch> = orte.iter().filter(|o| o.art <= OrtArt::Dorf && o.art != OrtArt::Platz).map(|o| self.ans_netz(o.ziel(), Klasse::Neben, f32::MAX)).collect();
        self.wege_bauen(&w, werk);
        let w: Vec<Wunsch> = orte.iter().filter(|o| o.art == OrtArt::Weiler).map(|o| self.ans_netz((o.x, o.z), Klasse::Weg, 60_000.0)).collect();
        self.wege_bauen(&w, werk);
    }

    /// from a place to the nearest road
    pub(crate) fn ans_netz(&self, p: P, klasse: Klasse, hoechstens: f32) -> Wunsch {
        Wunsch { von: self.g.i(p), nach: None, klasse, hoechstens }
    }

    pub(crate) fn zueinander(&self, a: P, b: P, klasse: Klasse, hoechstens: f32) -> Wunsch {
        Wunsch { von: self.g.i(a), nach: Some(self.g.i(b)), klasse, hoechstens }
    }

    /// the way the nearest road runs, if one is within `r`
    pub fn richtung(&self, p: P, r: f32) -> Option<P> {
        let g = &self.g;
        let k0 = g.i(p) as i32;
        let (a, b) = (k0 % g.nx, k0 / g.nx);
        let n = (r / M) as i32;
        let mut best: Option<(i32, usize, usize)> = None;
        for j in (b - n).max(1)..=(b + n).min(g.nz - 2) {
            for i in (a - n).max(1)..=(a + n).min(g.nx - 2) {
                let k = (j * g.nx + i) as usize;
                let d = (i - a) * (i - a) + (j - b) * (j - b);
                if d > n * n || best.is_some_and(|q| q.0 <= d) {
                    continue;
                }
                for klasse in [Klasse::Haupt, Klasse::Neben, Klasse::Bahn] {
                    let m = g.kanten[klasse as usize][k];
                    if m != 0 {
                        best = Some((d, k, m.trailing_zeros() as usize));
                        break;
                    }
                }
            }
        }
        // (a few steps along it: the net's own eight ways are too coarse)
        let (_, k, r) = best?;
        let (dx, dz) = RICHTUNG[r];
        let q = (k as i32 + dz * g.nx + dx) as usize;
        let l = weit(g.stellen[k], g.stellen[q]).max(1.0);
        Some(((g.stellen[q].0 - g.stellen[k].0) / l, (g.stellen[q].1 - g.stellen[k].1) / l))
    }

    /// the net's node next to a place: what stands there has the road at its door
    pub fn rasten(&self, p: P) -> P {
        self.g.stellen[self.g.i(p)]
    }

    pub fn verbinden(&mut self, a: P, b: P, klasse: Klasse, hoechstens: f32) -> bool {
        let (ka, kb) = (self.g.i(a), self.g.i(b));
        let w = self.g.suche(ka, Some(kb), klasse, hoechstens);
        self.g.merken(&w, klasse);
        !w.is_empty()
    }

}

/// each node's mean over the square of 2 r + 1 nodes round it
fn mittel(h: &[f32], nx: usize, nz: usize, r: usize) -> Vec<f32> {
    let mut quer = vec![0.0f32; h.len()];
    let mut out = vec![0.0f32; h.len()];
    for z in 0..nz {
        let zeile = &h[z * nx..(z + 1) * nx];
        for x in 0..nx {
            let (a, b) = (x.saturating_sub(r), (x + r).min(nx - 1));
            quer[z * nx + x] = zeile[a..=b].iter().sum::<f32>() / (b - a + 1) as f32;
        }
    }
    for z in 0..nz {
        let (a, b) = (z.saturating_sub(r), (z + r).min(nz - 1));
        for x in 0..nx {
            out[z * nx + x] = (a..=b).map(|j| quer[j * nx + x]).sum::<f32>() / (b - a + 1) as f32;
        }
    }
    out
}

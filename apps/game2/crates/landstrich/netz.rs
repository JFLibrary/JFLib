//! The ways of the region: railways, motorways, main roads, side roads, lanes, forest roads.  Each is routed over the relief on a net of
//! 60 m that lies bent (A*), later ones use what is there.  The net's edges become chains that run through their junctions, the chains are
//! made smooth, cut at the places' edges, and get heights of their own with banks, cuttings, bridges, level crossings.
//!
//! Who is joined with whom: a railway net over the cities and the towns that have a station, with both main barracks' loading yards; a
//! motorway along the land and one or two across it, past the cities; main roads between neighbours among cities, towns and what lies
//! outside; side roads so that no village is more than some 1.9 times as far by road from its neighbour as it is in a straight line.

use crate::form::Feld;
use crate::math::{ceil, sqrt};
use crate::noise::{floor_i, grad, rand01, smooth, sqrt_fast};
use crate::orte::{Ort, OrtArt};
use crate::typen::{Bruecke, Brueckenart, Tunnel, P};
use crate::wasser::Wasser;
use crate::{lot, vom_platz, Verzeichnis, OST, RAND, X0, X1, Z0, Z1};
use alloc::collections::BinaryHeap;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Reverse;

pub use crate::typen::Klasse;

#[derive(Clone, Debug)]
pub struct Strasse {
    pub klasse: Klasse,
    pub punkte: Vec<P>,
    /// its surface
    pub y: Vec<f32>,
    /// on a bridge
    pub bruecke: Vec<bool>,
    /// in a tunnel: the ground over it is as if it were not there
    pub tunnel: Vec<bool>,
    /// a slip road of a motorway (one lane)
    pub rampe: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Stueck {
    pub a: P,
    pub b: P,
    pub y: [f32; 2],
    pub klasse: Klasse,
    pub bruecke: bool,
    pub tunnel: bool,
    /// of Netz::strassen
    pub strasse: u32,
    /// a tunnel begins where it begins (a), where it ends (b): the ground beyond is the hill's
    pub mund: [bool; 2],
}

/// a road crosses the railway on one level: where, the road's way, its height, half its width
#[derive(Clone, Copy, Debug)]
pub struct Uebergang {
    pub ort: P,
    pub hin: P,
    pub y: f32,
    pub halb: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Netz {
    pub strassen: Vec<Strasse>,
    pub stuecke: Vec<Stueck>,
    pub korb: Verzeichnis,
    pub bruecken: Vec<Bruecke>,
    pub tunnel: Vec<Tunnel>,
    pub uebergaenge: Vec<Uebergang>,
}

/// the net's step
const M: f32 = 60.0;
const RICHTUNG: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
const KLASSEN: [Klasse; 7] = [Klasse::Autobahn, Klasse::Haupt, Klasse::Neben, Klasse::Weg, Klasse::Feldweg, Klasse::Waldweg, Klasse::Bahn];
/// those that meet each other in junctions
const STRASSEN: [Klasse; 4] = [Klasse::Haupt, Klasse::Neben, Klasse::Weg, Klasse::Waldweg];

/// the net lies on a bent sheet, or its eight directions show in every road
fn biegen(x: f32, z: f32, salz: u32) -> P {
    let w = |q: u32| 330.0 * grad(x / 3600.0, z / 3600.0, salz ^ q) + 80.0 * grad(x / 1050.0, z / 1050.0, salz ^ q ^ 0x900);
    (x + w(0x2A1), z + w(0x2A2))
}

fn weit(a: P, b: P) -> f32 {
    sqrt((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1))
}

struct Gitter {
    salz: u32,
    /// where the nodes are
    stellen: Vec<P>,
    /// how a metre there costs: ways wind a little even over level ground
    laune: Vec<f32>,
    nx: i32,
    nz: i32,
    h: Vec<f32>,
    /// the heights as a railway or a motorway feels them: the mean of some 300 m; the others: of some 120 m
    sanft: [Vec<f32>; 2],
    /// extra metres of entering a node: water, wet ground; < 0: never
    quer: Vec<f32>,
    /// near a place (for motorways and railways)
    ort: Vec<f32>,
    /// the edges that carry a way: per class a bit for each direction
    kanten: [Vec<u8>; 7],
    marke: Vec<u32>,
    wert: Vec<f32>,
    von: Vec<u8>,
    /// how many steps the way to a node took at once (a tunnel, a viaduct), else 1
    sprung: Vec<u8>,
    lauf: u32,
    /// what can reach each other at all: the mainland, each island
    teil: Vec<u16>,
    /// the nodes of the railway one gets to from the west loading yard (empty until it is asked for)
    haupt: Vec<bool>,
    /// the nodes within three steps of a motorway, of the railway (empty until they are there)
    auto: Vec<bool>,
    schiene: Vec<bool>,
}

/// what a metre of tunnel, of viaduct costs, both ends of it, how many steps it may be long, how deep the valley
fn kunstbau(k: Klasse) -> Option<(f32, f32, f32, i32, f32)> {
    match k {
        Klasse::Bahn => Some((7.0, 3.6, 700.0, 170, 110.0)),
        Klasse::Autobahn => Some((7.0, 3.4, 700.0, 100, 120.0)),
        Klasse::Haupt => Some((9.0, 4.6, 600.0, 40, 60.0)),
        _ => None,
    }
}

impl Gitter {
    fn i(&self, p: P) -> usize {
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

    fn merken(&mut self, weg: &[usize], klasse: Klasse) {
        for p in weg.windows(2) {
            let (dx, dz) = ((p[1] as i32 % self.nx) - (p[0] as i32 % self.nx), (p[1] as i32 / self.nx) - (p[0] as i32 / self.nx));
            if let Some(r) = RICHTUNG.iter().position(|&q| q == (dx, dz)) {
                self.kanten[klasse as usize][p[0]] |= 1 << r;
                self.kanten[klasse as usize][p[1]] |= 1 << ((r + 4) & 7);
            }
        }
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
    fn hauptnetz(&mut self, von: usize) {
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
    fn suche(&mut self, a: usize, b: Option<usize>, klasse: Klasse, hoechstens: f32) -> Vec<usize> {
        if b.is_some_and(|b| self.teil[a] != self.teil[b]) {
            return Vec::new();
        }
        self.lauf += 1;
        let ziel = b.map(|b| self.stellen[b]);
        let (auto, bahn) = (klasse == Klasse::Autobahn, klasse == Klasse::Bahn);
        let schwer = auto || bahn;
        // (what a metre costs at least, nearly: a little more than what is there already does, for a tenth of the time)
        let billig = if auto { 0.8 } else if bahn { 0.85 } else { 0.72 };
        let rest = |g: &Gitter, k: usize| ziel.map_or(0.0, |z| { let p = g.stellen[k]; billig * sqrt_fast((p.0 - z.0) * (p.0 - z.0) + (p.1 - z.1) * (p.1 - z.1)) });
        let mut haufen: BinaryHeap<Reverse<(u32, u32)>> = BinaryHeap::new();
        self.marke[a] = self.lauf;
        self.wert[a] = 0.0;
        self.von[a] = 8;
        self.sprung[a] = 1;
        let bau = kunstbau(klasse);
        haufen.push(Reverse((rest(self, a).to_bits(), a as u32)));
        let steil = klasse.steil();
        // (steeper than so many times what the class likes it goes nowhere: round it, through it, over it, or not at all)
        let nie = match klasse { Klasse::Bahn => 1.4, Klasse::Autobahn => 1.45, Klasse::Haupt => 1.9, Klasse::Neben => 1.8, Klasse::Waldweg => 2.0, _ => 1.7 };
        // (what a turn of 45 and of 90 degrees costs)
        let kurve = match klasse { Klasse::Autobahn => [60.0, 1500.0], Klasse::Bahn => [110.0, 4000.0], Klasse::Haupt => [22.0, 260.0], Klasse::Neben => [12.0, 110.0], Klasse::Waldweg => [3.0, 26.0], _ => [8.0, 60.0] };
        let laune = match klasse { Klasse::Autobahn | Klasse::Bahn => 0.0, Klasse::Haupt => 0.55, Klasse::Waldweg => 1.3, _ => 1.0 };
        let mut ende = None;
        while let Some(Reverse((f, k))) = haufen.pop() {
            let k = k as usize;
            let g = self.wert[k];
            if f32::from_bits(f) > g + rest(self, k) + 0.01 {
                continue;
            }
            let fertig = match b {
                Some(b) => k == b,
                None if bahn => self.haupt[k],
                None => k != a && self.strasse_da(k),
            };
            if fertig {
                ende = Some(k);
                break;
            }
            if g > hoechstens {
                break;
            }
            let (i, j) = (k as i32 % self.nx, k as i32 / self.nx);
            let her = self.von[k];
            for (r, (dx, dz)) in RICHTUNG.into_iter().enumerate() {
                let (p, q) = (i + dx, j + dz);
                if p < 1 || q < 1 || p >= self.nx - 1 || q >= self.nz - 1 {
                    continue;
                }
                let n = (q * self.nx + p) as usize;
                if self.quer[n] < 0.0 && Some(n) != b {
                    continue;
                }
                let l = { let (a, b) = (self.stellen[k], self.stellen[n]); sqrt_fast((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1)) };
                let h = &self.sanft[usize::from(!schwer)];
                let auf = (h[n] - h[k]).abs() / l;
                let t = auf / steil;
                // (what is built already has no slope any more)
                let da = self.kanten[klasse as usize][k] >> r & 1 == 1;
                let hang = if da { 0.6 * t.min(1.0) } else if schwer { 0.4 * t + 1.6 * t * t + 60.0 * (t - 0.8).max(0.0) * (t - 0.8).max(0.0) } else { 0.8 * t + 2.2 * t * t * t.min(4.0) + 14.0 * (t - 1.2).max(0.0) * (t - 1.2).max(0.0) };
                let mut c = l * (1.0 + hang + laune * self.laune[n].max(0.0)) + self.quer[n];
                let mut knick = 0.0;
                if her < 8 {
                    let w = (r as i32 - her as i32).rem_euclid(8).min((her as i32 - r as i32).rem_euclid(8));
                    knick = match w { 0 => 0.0, 1 => kurve[0], 2 => kurve[1], _ => 9000.0 };
                    c += knick;
                }
                // ---- too steep: straight through the mountain or over the valley, to the first place where it can go on
                if let (Some((tunnel, viadukt, enden, hoechst, tief)), true) = (bau, t > 1.1 && !da && knick < 5000.0) {
                    let hinauf = self.h[n] > self.h[k];
                    let (mut lo, mut hi, mut grund) = (f32::MIN, f32::MAX, self.h[n]);
                    for m in 2..=hoechst {
                        let v = self.h[(k as i32 + (m - 1) * (dz * self.nx + dx)) as usize] - self.h[k];
                        // (the line stays under the mountain, over the valley)
                        if hinauf { hi = hi.min((v + 2.0) / (m - 1) as f32) } else { lo = lo.max((v - 2.0) / (m - 1) as f32) }
                        let (p, q) = (i + m * dx, j + m * dz);
                        if p < 1 || q < 1 || p >= self.nx - 1 || q >= self.nz - 1 {
                            break;
                        }
                        let z = (q * self.nx + p) as usize;
                        if self.quer[z] < 0.0 || hinauf && self.quer[z] > 90.0 {
                            break;
                        }
                        grund = grund.min(self.h[z]);
                        let je = (self.h[z] - self.h[k]) / m as f32;
                        let l = { let (a, b) = (self.stellen[k], self.stellen[z]); sqrt_fast((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1)) };
                        if je < lo || je > hi || (self.h[z] - self.h[k]).abs() > 0.95 * steil * l || m < 3 {
                            continue;
                        }
                        if !hinauf && self.h[k].min(self.h[z]) - grund > tief {
                            break;
                        }
                        let w = g + knick + enden + l * if hinauf { tunnel } else { viadukt };
                        if self.marke[z] != self.lauf || w < self.wert[z] - 0.01 {
                            self.marke[z] = self.lauf;
                            self.wert[z] = w;
                            self.von[z] = r as u8;
                            self.sprung[z] = m as u8;
                            haufen.push(Reverse(((w + rest(self, z)).to_bits(), z as u32)));
                        }
                        break;
                    }
                }
                if schwer {
                    // (a railway goes through a town rather than round it)
                    c += self.ort[n] * if bahn { 0.22 } else { 1.0 };
                    if self.kanten[klasse as usize][k] >> r & 1 == 1 {
                        c *= if bahn { 0.7 } else { 0.62 };
                    } else if self.kanten[if auto { Klasse::Bahn } else { Klasse::Autobahn } as usize][n] != 0 {
                        c += 300.0;
                    }
                } else {
                    let schon = STRASSEN.iter().any(|&q| q <= klasse && self.kanten[q as usize][k] >> r & 1 == 1);
                    let anders = !schon && STRASSEN.iter().any(|&q| self.kanten[q as usize][k] >> r & 1 == 1);
                    if schon {
                        c *= 0.42;
                    } else if anders {
                        c *= 0.55;
                    } else {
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
                if self.marke[n] != self.lauf || w < self.wert[n] - 0.01 {
                    self.marke[n] = self.lauf;
                    self.wert[n] = w;
                    self.von[n] = r as u8;
                    self.sprung[n] = 1;
                    haufen.push(Reverse(((w + rest(self, n)).to_bits(), n as u32)));
                }
            }
        }
        let Some(mut k) = ende else { return Vec::new() };
        let mut weg = vec![k];
        while self.von[k] < 8 {
            let (dx, dz) = RICHTUNG[self.von[k] as usize];
            for _ in 0..self.sprung[k] {
                k = (k as i32 - dz * self.nx - dx) as usize;
                weg.push(k);
            }
        }
        weg.reverse();
        weg
    }

    /// through several places one after the other without touching those between: led past them
    fn vorbei(&mut self, punkte: &[P], klasse: Klasse) {
        let mut weg: Vec<usize> = Vec::new();
        let mut knicke = Vec::new();
        for p in punkte.windows(2) {
            let (a, e) = (self.i(p[0]), self.i(p[1]));
            let w = self.suche(a, Some(e), klasse, 14.0 * weit(p[0], p[1]) + 20_000.0);
            if w.is_empty() {
                // (it ends here: what is done stays)
                break;
            }
            knicke.push(weg.len());
            weg.extend(w.into_iter().skip(usize::from(!weg.is_empty())));
        }
        for &m in knicke.iter().skip(1).rev() {
            let (a, e) = (m.saturating_sub(50), (m + 50).min(weg.len().saturating_sub(1)));
            if a >= e {
                continue;
            }
            let w = self.suche(weg[a], Some(weg[e]), klasse, f32::MAX);
            if !w.is_empty() {
                weg.splice(a..=e, w);
            }
        }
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
pub struct Planer<'a> {
    g: Gitter,
    f: &'a Feld,
    w: &'a Wasser,
    salz: u32,
}

/// how far a way's bed lies under its surface
const BETT: f32 = 0.12;

/// where a barracks' road leaves the wood round its map, where its loading yard lies
pub fn tor(o: &Ort) -> P {
    (o.x + 120.0, o.z + 2060.0)
}

/// where the training area's own road ends, at its map's edge, and how high it lies there (game2_core/munster.rs: AUSFAHRT)
pub const AUSFAHRT: P = (120.0, 1280.0);
const AUSFAHRT_Y: f32 = 12.70;

pub fn ladehof(o: &Ort) -> P {
    (o.x - 900.0, o.z + 2750.0)
}

impl<'a> Planer<'a> {
    pub fn neu(f: &'a Feld, w: &'a Wasser, orte: &[Ort], salz: u32) -> Planer<'a> {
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
            marke: vec![0; n],
            wert: vec![0.0; n],
            von: vec![8; n],
            sprung: vec![1; n],
            lauf: 0,
            teil: vec![0; n],
            haupt: Vec::new(),
            auto: Vec::new(),
            schiene: Vec::new(),
        };
        for k in 0..n {
            let (x, z) = g.stellen[k];
            g.h[k] = f.spline(x, z);
            g.laune[k] = 0.20 + 0.36 * grad(x / 640.0, z / 640.0, salz ^ 0x2A3);
            g.quer[k] = if vom_platz(x, z) < 1950.0 { -1.0 } else { 0.0 };
            if w.see(x, z).is_some_and(|s| s.0 < 40.0) {
                g.quer[k] = -1.0;
            }
            if g.quer[k] >= 0.0 {
                if let Some([d, _, halb]) = w.fluss(x, z) {
                    if d < 32.0 {
                        g.quer[k] = if halb > 12.0 { if d < 0.0 { 900.0 } else { 160.0 } } else if halb > 3.0 { 110.0 } else { 30.0 };
                    }
                }
            }
        }
        g.sanft = [mittel(&g.h, nx as usize, nz as usize, 2), mittel(&g.h, nx as usize, nz as usize, 1)];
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
        for o in orte.iter() {
            let r = o.radius + match o.art { OrtArt::Grossstadt => 500.0, OrtArt::Weiler => 120.0, _ => 300.0 };
            let q = (r / M) as i32 + 1;
            let k0 = g.i((o.x, o.z)) as i32;
            for b in -q..=q {
                for a in -q..=q {
                    let (i, j) = (k0 % nx + a, k0 / nx + b);
                    if i >= 0 && j >= 0 && i < nx && j < nz && ((a * a + b * b) as f32) * M * M < r * r {
                        let c = &mut g.ort[(j * nx + i) as usize];
                        *c = c.max(match o.art { OrtArt::Grossstadt => 900.0, OrtArt::Weiler => 250.0, _ => 480.0 });
                    }
                }
            }
        }
        Planer { g, f, w, salz }
    }

    /// what lies beyond the region: places on its rim that roads lead to
    /// (each where the rim is lowest near by: a valley leads out, not a peak)
    fn aussen(&self, je: f32, nr: i32) -> Vec<P> {
        let mut v = Vec::new();
        let w = |i: i32, q: i32| rand01(i, q + 10 * nr, self.salz ^ 0x2B1) - 0.5;
        let (n, m) = (((X1 - X0) / je) as i32, ((Z1 - Z0) / je) as i32);
        for i in 0..n {
            for (q, z) in [(0, Z0 - RAND + 150.0), (1, Z1 + RAND - 150.0)] {
                v.push(self.tief((X0 + (i as f32 + 0.5 + 0.6 * w(i, q)) * je, z), 0.4 * je));
            }
        }
        for i in 0..m {
            for (q, x) in [(2, X0 - RAND + 150.0), (3, X1 + RAND - 150.0)] {
                v.push(self.tief((x, Z0 + (i as f32 + 0.5 + 0.6 * w(i, q)) * je), 0.4 * je));
            }
        }
        // (nobody leaves over a wall or by boat)
        v.retain(|p| self.f.spline(p.0, p.1) < 640.0 && self.g.quer[self.g.i(*p)] >= 0.0);
        v
    }

    /// the lowest place on the rim within `r` of one on it (as low as near: 30 m for a kilometre)
    fn tief(&self, p: P, r: f32) -> P {
        let laengs = if p.1 < Z0 || p.1 > Z1 { (1.0, 0.0) } else { (0.0, 1.0) };
        let mut best = (f32::MAX, p);
        for i in -12..=12 {
            let d = i as f32 / 12.0 * r;
            let q = (p.0 + laengs.0 * d, p.1 + laengs.1 * d);
            let w = self.f.spline(q.0, q.1) + 0.03 * d.abs() + if self.g.quer[self.g.i(q)] < 0.0 { 2000.0 } else { 0.0 };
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
        let r = match o.art { OrtArt::Grossstadt => 0.42 * o.radius, _ => 0.62 * o.radius };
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
    pub fn bahn(&mut self, orte: &[Ort]) {
        let mut p: Vec<P> = orte.iter().filter(|o| o.art == OrtArt::Platz).map(ladehof).collect();
        let hoefe = p.len();
        let staedte: Vec<&Ort> = orte.iter().filter(|o| matches!(o.art, OrtArt::Grossstadt | OrtArt::Stadt)).collect();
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
            if a >= innen && b >= innen {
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
        for (k, o) in staedte.iter().enumerate().filter(|(_, o)| o.art == OrtArt::Stadt) {
            let q = halte[hoefe + k];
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
        for (a, b) in nimm {
            let an = |i: usize, nach: P| if weit(enden[i][0], nach) <= weit(enden[i][1], nach) { enden[i][0] } else { enden[i][1] };
            let (ha, hb) = (an(a, p[b]), an(b, p[a]));
            let (ka, kb) = (self.g.i(ha), self.g.i(hb));
            // (what would cost far too much is not built: a town in the mountains has no station then)
            let w = self.g.suche(ka, Some(kb), Klasse::Bahn, 4.5 * weit(ha, hb) + 9_000.0);
            self.g.merken(&w, Klasse::Bahn);
            for i in [a, b] {
                if !w.is_empty() && enden[i][0] != enden[i][1] {
                    let w = self.g.suche(self.g.i(enden[i][0]), Some(self.g.i(enden[i][1])), Klasse::Bahn, 5000.0);
                    self.g.merken(&w, Klasse::Bahn);
                }
            }
        }
        // (one can go by train from the one main barracks to the other, whatever it costs)
        if hoefe == 2 {
            let (ka, kb) = (self.g.i(halte[0]), self.g.i(halte[1]));
            let w = self.g.suche(ka, Some(kb), Klasse::Bahn, f32::MAX);
            self.g.merken(&w, Klasse::Bahn);
        }
        // (and to every town: where the shortest line was too dear, or hangs on nothing, one to wherever the net is nearest)
        self.g.hauptnetz(self.g.i(halte[0]));
        for i in hoefe..innen {
            let k = self.g.i(enden[i][0]);
            if self.g.haupt[k] {
                continue;
            }
            let w = self.g.suche(k, None, Klasse::Bahn, 400_000.0);
            if w.is_empty() {
                continue;
            }
            self.g.merken(&w, Klasse::Bahn);
            if enden[i][0] != enden[i][1] {
                let w = self.g.suche(k, Some(self.g.i(enden[i][1])), Klasse::Bahn, 5000.0);
                self.g.merken(&w, Klasse::Bahn);
            }
            self.g.hauptnetz(self.g.i(halte[0]));
        }
    }

    /// the motorways, past the cities
    pub fn autobahn(&mut self, orte: &[Ort]) {
        let salz = self.salz;
        let mut stadt: Vec<(f32, f32, f32)> = orte.iter().filter(|o| o.art == OrtArt::Grossstadt).map(|o| (o.x, o.z, o.radius)).collect();
        stadt.sort_by(|a, b| a.0.total_cmp(&b.0));
        let rand = |i: i32| rand01(i, 5, salz ^ 0x2D1);
        // (along the land: past every city that lies near its way, on the side nearer to it)
        let (zw, zo) = (Z0 + 9000.0 + rand(1) * (Z1 - Z0 - 18_000.0), Z0 + 9000.0 + rand(2) * (Z1 - Z0 - 18_000.0));
        let fern = |z: f32| if z.abs() < 6500.0 { if z < 0.0 { -6500.0 } else { 6500.0 } } else { z };
        let ende = self.tief((X1 + RAND - 200.0, fern(zo)), 9000.0);
        let anfang = self.tief((X0 - RAND + 200.0, fern(zw)), 9000.0);
        // (from end to end; one city after the other comes in, the one that costs the shortest way round first, none for more than 9 km)
        let mut zug: Vec<(P, f32)> = vec![(anfang, 0.0), (ende, 0.0)];
        let mut offen: Vec<usize> = (0..stadt.len()).collect();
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
        self.g.vorbei(&l, Klasse::Autobahn);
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
            let (n, u) = (self.tief((x + 9000.0 * a, Z0 - RAND + 200.0), 14_000.0), self.tief((x + 9000.0 * b, Z1 + RAND - 200.0), 14_000.0));
            let geht = |p: P| self.f.spline(p.0, p.1) < 520.0 && self.g.quer[self.g.i(p)] >= 0.0;
            let l: Vec<P> = [Some(n).filter(|p| geht(*p)), Some((x, s.1)), Some(u).filter(|p| geht(*p))].into_iter().flatten().collect();
            if l.len() > 1 {
                self.g.vorbei(&l, Klasse::Autobahn);
            }
        }
    }

    /// main roads, side roads, lanes
    pub fn landstrassen(&mut self, orte: &[Ort]) {
        (self.g.auto, self.g.schiene) = (self.g.neben(Klasse::Autobahn, 3), self.g.neben(Klasse::Bahn, 3));
        let mitte = |o: &Ort| if o.art == OrtArt::Platz { tor(o) } else { (o.x, o.z) };
        let mut p: Vec<P> = orte.iter().filter(|o| o.art <= OrtArt::Stadt).map(mitte).collect();
        let innen = p.len();
        p.extend(self.aussen(15_000.0, 1));
        let mut haupt = Vec::new();
        for (a, b, d) in nachbarn(&p, true, 34_000.0) {
            // (over the rim leads one road, not every one that could)
            if a >= innen || b >= innen && d > 22_000.0 {
                continue;
            }
            let (ka, kb) = (self.g.i(p[a]), self.g.i(p[b]));
            let w = self.g.suche(ka, Some(kb), Klasse::Haupt, if b >= innen { 8.0 * d + 10_000.0 } else { f32::MAX });
            self.g.merken(&w, Klasse::Haupt);
            haupt.push((p[a], p[b], d));
        }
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
        for (a, b, d) in nachbarn(&p, true, 13_000.0) {
            if a >= innen || bund.weit(a, b, 1.9 * d) {
                continue;
            }
            let (ka, kb) = (self.g.i(p[a]), self.g.i(p[b]));
            let w = self.g.suche(ka, Some(kb), Klasse::Neben, 12.0 * d + 12_000.0);
            if w.is_empty() {
                continue;
            }
            self.g.merken(&w, Klasse::Neben);
            bund.dazu(a, b, d);
        }
        // (whom none of them reached: by the shortest way there is)
        for o in orte.iter().filter(|o| o.art <= OrtArt::Dorf && o.art != OrtArt::Platz) {
            self.zum_netz((o.x, o.z), Klasse::Neben, f32::MAX);
        }
        for o in orte.iter().filter(|o| o.art == OrtArt::Weiler) {
            self.zum_netz((o.x, o.z), Klasse::Weg, 60_000.0);
        }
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

    /// from a place to the nearest road; false: there is no way
    pub fn zum_netz(&mut self, p: P, klasse: Klasse, hoechstens: f32) -> bool {
        let k = self.g.i(p);
        if self.g.strasse_da(k) {
            return true;
        }
        let w = self.g.suche(k, None, klasse, hoechstens);
        self.g.merken(&w, klasse);
        !w.is_empty()
    }

    pub fn verbinden(&mut self, a: P, b: P, klasse: Klasse, hoechstens: f32) -> bool {
        let (ka, kb) = (self.g.i(a), self.g.i(b));
        let w = self.g.suche(ka, Some(kb), klasse, hoechstens);
        self.g.merken(&w, klasse);
        !w.is_empty()
    }

    /// the chains, smooth, cut at the places, with their heights and bridges; every place learns where its ways come in
    pub fn fertig(self, orte: &mut [Ort]) -> Netz {
        let mut ketten = Vec::new();
        ketten.extend(self.ketten(&[Klasse::Bahn]));
        ketten.extend(self.ketten(&[Klasse::Autobahn]));
        ketten.extend(self.ketten(&STRASSEN));
        let mut roh = self.glaetten(ketten);
        // ---- cut where the places begin
        let mut out: Vec<(Klasse, Vec<P>, bool)> = Vec::new();
        let ringe = Verzeichnis::neu(&orte.iter().map(|o| { let r = o.rand(); [o.x - r, o.z - r, o.x + r, o.z + r] }).collect::<Vec<_>>());
        for o in orte.iter_mut() {
            o.einfahrten.clear();
            o.zufahrten.clear();
            o.gleise.clear();
        }
        for (klasse, p) in roh.drain(..) {
            match klasse {
                Klasse::Autobahn => out.push((klasse, p, false)),
                Klasse::Bahn => {
                    // (it goes on through a town, which hears where)
                    for o in orte.iter_mut().filter(|o| o.art != OrtArt::Platz) {
                        let r = o.rand();
                        let mut teil: Vec<P> = Vec::new();
                        for q in &p {
                            let (dx, dz) = (q.0 - o.x, q.1 - o.z);
                            if dx * dx + dz * dz < r * r {
                                teil.push((dx, dz));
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
                    out.push((klasse, p, false));
                }
                _ => schneiden(klasse, &p, orte, &ringe, &mut out),
            }
        }
        // ---- each barracks' own road: from its gate to the way that goes by
        for o in orte.iter_mut().filter(|o| o.art == OrtArt::Platz) {
            let t = tor(o);
            let mut best = (f32::MAX, t);
            for (_, p, _) in out.iter().filter(|x| STRASSEN.contains(&x.0) && x.0 != Klasse::Waldweg) {
                for q in p {
                    let d = weit(*q, t) + if q.1 < t.1 { 400.0 } else { 0.0 };
                    if d < best.0 {
                        best = (d, *q);
                    }
                }
            }
            // (and through the wood in to where the area's own road ends)
            let aus = (o.x + AUSFAHRT.0, o.z + AUSFAHRT.1);
            let mut p = Vec::new();
            if best.0 < 4000.0 && best.0 > 1.0 {
                // (round the corner at the gate)
                let d = weit(best.1, t);
                let r = d.min(160.0);
                let (a, b) = ((t.0 + (best.1.0 - t.0) * r / d, t.1 + (best.1.1 - t.1) * r / d), (t.0, t.1 - 160.0));
                p.push(best.1);
                p.extend((0..=12).map(|i| {
                    let s = i as f32 / 12.0;
                    let (u, v, w) = ((1.0 - s) * (1.0 - s), 2.0 * s * (1.0 - s), s * s);
                    (u * a.0 + v * t.0 + w * b.0, u * a.1 + v * t.1 + w * b.1)
                }));
            } else {
                p.push(t);
            }
            p.push(aus);
            out.push((Klasse::Haupt, p, false));
            o.einfahrten = vec![(t.0 - o.x, t.1 - 160.0 - o.z)];
            o.zufahrten = vec![Klasse::Haupt];
        }
        let mut netz = Netz::default();
        netz.hoehen(self.f, self.w, self.salz, out);
        netz
    }

    /// the net's edges of these classes as chains: through a junction goes on what is of one class and nearly straight
    fn ketten(&self, klassen: &[Klasse]) -> Vec<(Klasse, Vec<usize>)> {
        let g = &self.g;
        let n = g.h.len();
        let kl = |k: usize, r: usize| klassen.iter().copied().find(|&c| g.kanten[c as usize][k] >> r & 1 == 1);
        // (for each edge of a node the edge it goes on in: 8 none)
        let mut paar = vec![[8u8; 8]; 0];
        let mut nummer = vec![u32::MAX; n];
        let mut knoten = Vec::new();
        for k in 0..n {
            let kanten: Vec<(usize, Klasse)> = (0..8).filter_map(|r| kl(k, r).map(|c| (r, c))).collect();
            if kanten.is_empty() {
                continue;
            }
            nummer[k] = paar.len() as u32;
            knoten.push(k);
            let mut m = [8u8; 8];
            let mut wahl: Vec<(i32, usize, usize)> = Vec::new();
            for (i, a) in kanten.iter().enumerate() {
                for b in &kanten[i + 1..] {
                    let w = (a.0 as i32 - b.0 as i32).rem_euclid(8);
                    let w = w.min(8 - w);
                    // (two alone go on however they turn; a railway only where a train can)
                    if a.1 == b.1 && (w >= 3 || kanten.len() == 2) {
                        wahl.push((8 * a.1 as i32 - w, a.0, b.0));
                    }
                }
            }
            wahl.sort_unstable();
            for (_, a, b) in wahl {
                if m[a] == 8 && m[b] == 8 {
                    (m[a], m[b]) = (b as u8, a as u8);
                }
            }
            paar.push(m);
        }
        let mut getan = vec![0u8; paar.len()];
        let mut out = Vec::new();
        for runde in 0..2 {
            for (nr, &k) in knoten.iter().enumerate() {
                for r in 0..8 {
                    let Some(klasse) = kl(k, r) else { continue };
                    // (first from the ends, then the rings nobody began)
                    if getan[nr] >> r & 1 == 1 || runde == 0 && paar[nr][r] < 8 {
                        continue;
                    }
                    let mut kette = vec![k];
                    let (mut q, mut hin) = (k, r);
                    loop {
                        let (dx, dz) = RICHTUNG[hin];
                        let v = (q as i32 + dz * g.nx + dx) as usize;
                        let zurueck = (hin + 4) & 7;
                        getan[nummer[q] as usize] |= 1 << hin;
                        let nv = nummer[v] as usize;
                        getan[nv] |= 1 << zurueck;
                        kette.push(v);
                        let weiter = paar[nv][zurueck] as usize;
                        if weiter >= 8 || getan[nv] >> weiter & 1 == 1 {
                            break;
                        }
                        (q, hin) = (v, weiter);
                    }
                    out.push((klasse, kette));
                }
            }
        }
        out
    }

    /// their points, smooth; what ends on another way ends on it still
    fn glaetten(&self, ketten: Vec<(Klasse, Vec<usize>)>) -> Vec<(Klasse, Vec<P>)> {
        let g = &self.g;
        // (one table for railway, motorway and roads would mix their crossings: only roads end on roads, tracks on tracks)
        let mut orte: Vec<alloc::collections::BTreeMap<usize, P>> = vec![Default::default(), Default::default(), Default::default()];
        let lage = |k: Klasse| match k { Klasse::Bahn => 0, Klasse::Autobahn => 1, _ => 2 };
        let mut v: Vec<(Klasse, Vec<usize>, Vec<P>)> = Vec::with_capacity(ketten.len());
        for (klasse, kette) in ketten {
            let mut p: Vec<P> = kette.iter().map(|&k| g.stellen[k]).collect();
            let runden = match klasse { Klasse::Autobahn => 34, Klasse::Bahn => 46, Klasse::Haupt => 11, Klasse::Neben => 6, Klasse::Waldweg => 2, _ => 4 };
            for _ in 0..runden {
                let alt = p.clone();
                for i in 1..p.len().saturating_sub(1) {
                    p[i] = (0.5 * alt[i].0 + 0.25 * (alt[i - 1].0 + alt[i + 1].0), 0.5 * alt[i].1 + 0.25 * (alt[i - 1].1 + alt[i + 1].1));
                }
            }
            for i in 1..p.len().saturating_sub(1) {
                orte[lage(klasse)].entry(kette[i]).or_insert(p[i]);
            }
            v.push((klasse, kette, p));
        }
        v.into_iter().map(|(klasse, kette, mut p)| {
            let n = p.len();
            for hinten in [false, true] {
                let k = if hinten { n - 1 } else { 0 };
                if let Some(&q) = orte[lage(klasse)].get(&kette[k]) {
                    let d = (q.0 - p[k].0, q.1 - p[k].1);
                    let reicht = (n - 1).clamp(1, 6);
                    for i in 0..reicht {
                        let j = if hinten { n - 1 - i } else { i };
                        let w = 1.0 - i as f32 / reicht as f32;
                        p[j] = (p[j].0 + d.0 * w, p[j].1 + d.1 * w);
                    }
                }
            }
            for _ in 0..2 {
                let mut q = Vec::with_capacity(2 * p.len());
                q.push(p[0]);
                for t in p.windows(2) {
                    q.push((0.75 * t[0].0 + 0.25 * t[1].0, 0.75 * t[0].1 + 0.25 * t[1].1));
                    q.push((0.25 * t[0].0 + 0.75 * t[1].0, 0.25 * t[0].1 + 0.75 * t[1].1));
                }
                q.push(p[p.len() - 1]);
                p = q;
            }
            (klasse, p)
        }).collect()
    }
}

/// a road's pieces outside the places; where it meets one is an entry of it
fn schneiden(klasse: Klasse, p: &[P], orte: &mut [Ort], ringe: &Verzeichnis, out: &mut Vec<(Klasse, Vec<P>, bool)>) {
    let in_ort = |orte: &[Ort], p: P| ringe.an(p.0, p.1).iter().copied().find(|&n| { let o = &orte[n as usize]; let r = o.rand(); (o.x - p.0) * (o.x - p.0) + (o.z - p.1) * (o.z - p.1) < r * r });
    let mut teil: Vec<P> = Vec::new();
    for i in 0..p.len() {
        let hier = in_ort(orte, p[i]);
        if i > 0 {
            let vor = in_ort(orte, p[i - 1]);
            if hier != vor {
                // (where the circle's edge is, by halving)
                for (o, von, nach) in [(vor, p[i], p[i - 1]), (hier, p[i - 1], p[i])] {
                    let Some(o) = o else { continue };
                    let (mut a, mut b) = (von, nach);
                    for _ in 0..12 {
                        let m = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
                        if in_ort(orte, m) == Some(o) { b = m } else { a = m }
                    }
                    let ort = &mut orte[o as usize];
                    let e = (a.0 - ort.x, a.1 - ort.z);
                    // (two that come in side by side are one)
                    let eng = if ort.art == OrtArt::Grossstadt { 130.0 } else { 70.0 };
                    let e = match ort.einfahrten.iter().position(|q| weit(*q, e) < eng) {
                        Some(k) => {
                            ort.zufahrten[k] = ort.zufahrten[k].min(klasse);
                            ort.einfahrten[k]
                        }
                        None => {
                            ort.einfahrten.push(e);
                            ort.zufahrten.push(klasse);
                            e
                        }
                    };
                    teil.push((e.0 + ort.x, e.1 + ort.z));
                    if Some(o) == hier {
                        if teil.len() > 1 {
                            out.push((klasse, core::mem::take(&mut teil), false));
                        }
                        teil.clear();
                    }
                }
            }
        }
        if hier.is_none() {
            teil.push(p[i]);
        }
    }
    if teil.len() > 1 {
        out.push((klasse, teil, false));
    }
}

/// what is there already, by squares
struct Raster {
    v: Vec<Vec<u32>>,
    nx: i32,
    nz: i32,
}

const RASTER: f32 = 200.0;

impl Raster {
    fn neu() -> Raster {
        let (nx, nz) = (((X1 - X0 + 2.0 * RAND) / RASTER) as i32 + 1, ((Z1 - Z0 + 2.0 * RAND) / RASTER) as i32 + 1);
        Raster { v: vec![Vec::new(); (nx * nz) as usize], nx, nz }
    }

    fn zellen(&self, k: [f32; 4]) -> impl Iterator<Item = usize> + use<> {
        let i = |v: f32, o: f32, n: i32| floor_i((v - o + RAND) / RASTER).clamp(0, n - 1);
        let (a, b, c, d, nx) = (i(k[0], X0, self.nx), i(k[1], Z0, self.nz), i(k[2], X0, self.nx), i(k[3], Z0, self.nz), self.nx);
        (b..=d).flat_map(move |z| (a..=c).map(move |x| (z * nx + x) as usize))
    }
}

/// where two lines cross: the shares of both ways
fn kreuzt(a: P, b: P, c: P, d: P) -> Option<(f32, f32)> {
    let (r, s) = ((b.0 - a.0, b.1 - a.1), (d.0 - c.0, d.1 - c.1));
    let k = r.0 * s.1 - r.1 * s.0;
    if k.abs() < 1e-6 {
        return None;
    }
    let q = (c.0 - a.0, c.1 - a.1);
    let (t, u) = ((q.0 * s.1 - q.1 * s.0) / k, (q.0 * r.1 - q.1 * r.0) / k);
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some((t, u))
}

impl Netz {
    /// the heights: along the ground, not steeper than the class allows, over water, over what is better, level with what they meet
    fn hoehen(&mut self, f: &Feld, w: &Wasser, salz: u32, mut linien: Vec<(Klasse, Vec<P>, bool)>) {
        // (the railway first, it cannot give way; then the better before the lesser, the longer before the shorter)
        let rang = |k: Klasse| if k == Klasse::Bahn { 0 } else { 1 + k as u8 };
        linien.sort_by(|a, b| rang(a.0).cmp(&rang(b.0)).then(b.1.len().cmp(&a.1.len())));
        // (one that ends on another of its kind comes after that one: the one that goes through has the height, the other comes up or down to it)
        let linien = ordnen(linien);
        let mut raster = Raster::neu();
        let mut rampen_da = false;
        let mut i = 0;
        while i < linien.len() || !rampen_da {
            // (when the main roads lie, the motorways' slip roads)
            if !rampen_da && (i >= linien.len() || rang(linien[i].0) > rang(Klasse::Haupt)) {
                rampen_da = true;
                let neu = self.anschluesse(&raster);
                for (p, y0, y1) in neu {
                    self.legen(f, w, salz, &mut raster, Klasse::Neben, &p, Some((y0, y1)));
                }
                continue;
            }
            let (klasse, p, _) = &linien[i];
            self.legen(f, w, salz, &mut raster, *klasse, p, None);
            i += 1;
        }
        self.korb = Verzeichnis::mit(100.0, &self.stuecke.iter().map(|t| kasten(t, 24.0)).collect::<Vec<_>>());
        self.luecken();
    }

    /// no bridge is blown up where another way lies on it (two that meet on it, or right before it): that one would still carry over the gap
    fn luecken(&mut self) {
        let mut heil = Vec::new();
        for (nr, b) in self.bruecken.iter().enumerate() {
            let Some([von, bis]) = b.luecke else { continue };
            let m = b.linie[b.linie.len() / 2].0;
            let Some(eigen) = self.korb.an(m.0, m.1).iter().find(|&&t| { let t = &self.stuecke[t as usize]; t.klasse == b.klasse && (t.a == m || t.b == m) }).map(|&t| self.stuecke[t as usize].strasse) else { continue };
            let mut weg = 0.0;
            for w in b.linie.windows(2) {
                let l = weit(w[0].0, w[1].0);
                let m = ((w[0].0.0 + w[1].0.0) * 0.5, (w[0].0.1 + w[1].0.1) * 0.5);
                let y = 0.5 * (w[0].1 + w[1].1);
                if weg + l > von && weg < bis && self.korb.an(m.0, m.1).iter().any(|&t| {
                    let t = &self.stuecke[t as usize];
                    let q = lot(m.0, m.1, t.a.0, t.a.1, t.b.0, t.b.1);
                    let r = t.klasse.halb() + b.halb;
                    t.strasse != eigen && !t.tunnel && q[0] < r * r && (t.y[0] + (t.y[1] - t.y[0]) * q[1] - y).abs() < 3.0
                }) {
                    heil.push(nr);
                    break;
                }
                weg += l;
            }
        }
        for nr in heil {
            self.bruecken[nr].luecke = None;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn legen(&mut self, f: &Feld, w: &Wasser, salz: u32, raster: &mut Raster, klasse: Klasse, roh: &[P], rampe: Option<(f32, f32)>) {
        // ---- points no farther than 10 m from each other
        let mut p: Vec<P> = vec![roh[0]];
        for t in roh.windows(2) {
            let l = weit(t[0], t[1]);
            let n = (l / 10.0) as usize + 1;
            if l > 0.05 {
                for i in 1..=n {
                    let s = i as f32 / n as f32;
                    p.push((t[0].0 + (t[1].0 - t[0].0) * s, t[0].1 + (t[1].1 - t[0].1) * s));
                }
            }
        }
        let n = p.len();
        if n < 2 {
            return;
        }
        let mut weg = vec![0.0f32; n];
        for i in 1..n {
            weg[i] = weg[i - 1] + weit(p[i], p[i - 1]);
        }
        let steil = klasse.steil();
        let grund: Vec<f32> = p.iter().map(|&q| { let g = f.spline(q.0, q.1); g + crate::form::fein(q.0, q.1, g, salz) }).collect();
        let mut y: Vec<f32> = grund.iter().map(|g| g + if klasse == Klasse::Waldweg { 0.08 } else { 0.25 }).collect();
        // ---- even: the mean over a stretch that is long where the class is
        let lang = match klasse { Klasse::Bahn => 26, Klasse::Autobahn => 20, Klasse::Haupt => 7, Klasse::Neben => 4, _ => 2 };
        for _ in 0..3 {
            let mut summe = vec![0.0f64; n + 1];
            for i in 0..n {
                summe[i + 1] = summe[i] + y[i] as f64;
            }
            for (i, v) in y.iter_mut().enumerate() {
                let r = lang.min(i).min(n - 1 - i);
                *v = ((summe[i + r + 1] - summe[i - r]) / (2 * r + 1) as f64) as f32;
            }
        }
        // ---- not too steep: half way between the lowest line over all of it and the highest one under it (as much is cut as is filled;
        // where it stays far below the ground a tunnel comes of it, far above it a viaduct)
        // (a forest road on stilts is nonsense: rather steeper then)
        let (mut s, hoechstens) = match klasse { Klasse::Bahn => (1.15, 100.0), Klasse::Autobahn => (1.15, 110.0), Klasse::Haupt => (1.3, 45.0), Klasse::Neben => (1.4, 14.0), Klasse::Waldweg => (1.9, 4.0), _ => (1.5, 6.0) };
        // (a railway rather cuts than stands on pillars)
        let hebung = if klasse == Klasse::Bahn { 0.38 } else { 0.5 };
        let roh = y.clone();
        for _ in 0..6 {
            let (oben, unten) = (kegel(&roh, &weg, s * steil, true), kegel(&roh, &weg, s * steil, false));
            for i in 0..n {
                y[i] = unten[i] + hebung * (oben[i] - unten[i]);
            }
            if (0..n).all(|i| y[i] - grund[i] < hoechstens) {
                break;
            }
            s *= 1.3;
        }
        let s = s;
        // ---- what it crosses: water, better ways
        let mut ueber = vec![0u8; n];
        let mut mindest: Vec<(usize, f32)> = Vec::new();
        let mut fest: Vec<(usize, f32)> = Vec::new();
        let mut schranken: Vec<(usize, Uebergang)> = Vec::new();
        let mut hoch_ueber: Vec<usize> = Vec::new();
        if let Some((a, b)) = rampe {
            fest.extend([(0, a), (n - 1, b)]);
        }
        for i in 0..n {
            if let Some([d, ys, halb]) = w.fluss(p[i].0, p[i].1) {
                // (deep under a stream is a tunnel)
                if y[i] < ys - 9.0 {
                    continue;
                }
                if halb > 1.5 && d < 3.0 + 0.12 * halb {
                    ueber[i] |= 1;
                    mindest.push((i, ys + if halb > 40.0 { 6.0 } else { 1.7 + 0.06 * halb }));
                } else if halb <= 1.5 && d < 3.0 {
                    mindest.push((i, ys + 0.8));
                }
            }
        }
        for i in 1..n {
            let (a, b) = (p[i - 1], p[i]);
            let mut gesehen: Vec<u32> = Vec::new();
            for z in raster.zellen([a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]) {
                for &t in &raster.v[z] {
                    if gesehen.contains(&t) {
                        continue;
                    }
                    gesehen.push(t);
                    let s = self.stuecke[t as usize];
                    let Some((q, u)) = kreuzt(a, b, s.a, s.b) else { continue };
                    let ys = s.y[0] + (s.y[1] - s.y[0]) * u;
                    // (over a tunnel lies the mountain; and it goes through one itself, far below)
                    let k = if q < 0.5 { i - 1 } else { i };
                    if s.tunnel && grund[k] > ys + 7.5 && y[k] > ys + 7.5 || y[k] < ys - 9.0 && grund[k] > y[k] + 9.0 {
                        continue;
                    }
                    // (under a viaduct)
                    if s.bruecke && y[k] < ys - 6.0 && grund[k] < ys - 6.0 {
                        continue;
                    }
                    let ende = rampe.is_some() || weg[i] < 26.0 || weg[n - 1] - weg[i] < 26.0;
                    let hoch = match s.klasse {
                        Klasse::Autobahn if !ende => Some(6.4),
                        // (right before a town there is no room for ramps: a level crossing)
                        Klasse::Bahn if klasse <= Klasse::Haupt && !ende && (klasse == Klasse::Bahn || weg[i].min(weg[n - 1] - weg[i]) > 190.0) => Some(7.2),
                        _ => None,
                    };
                    if let Some(h) = hoch {
                        hoch_ueber.push(k);
                        // (how far the deck goes: the other's width, more where they cross at a sharp angle)
                        let (r, v) = ((b.0 - a.0, b.1 - a.1), (s.b.0 - s.a.0, s.b.1 - s.a.1));
                        let sinus = ((r.0 * v.1 - r.1 * v.0).abs() / (weit(a, b) * weit(s.a, s.b)).max(0.01)).max(0.3);
                        let halb = (s.klasse.halb() + 5.0) / sinus;
                        for j in 0..n {
                            if (weg[j] - weg[k]).abs() < halb {
                                ueber[j] |= 2;
                                mindest.push((j, ys + h));
                            }
                        }
                    } else {
                        if s.klasse == Klasse::Bahn && klasse != Klasse::Bahn {
                            let l = weit(a, b).max(0.01);
                            schranken.push((k, Uebergang { ort: (a.0 + (b.0 - a.0) * q, a.1 + (b.1 - a.1) * q), hin: ((b.0 - a.0) / l, (b.1 - a.1) / l), y: ys, halb: klasse.halb() }));
                        } else {
                            fest.push((k, ys));
                        }
                    }
                }
            }
        }
        // (a crossing just before a motorway's bridge: the road is up already, it goes over the railway too)
        let mut eben: Vec<(usize, Uebergang)> = Vec::new();
        for (k, u) in schranken {
            if hoch_ueber.iter().any(|&h| (weg[h] - weg[k]).abs() < 230.0) {
                for j in 0..n {
                    if (weg[j] - weg[k]).abs() < 9.0 {
                        ueber[j] |= 2;
                        mindest.push((j, u.y + 7.2));
                    }
                }
            } else {
                // (level over the rails: the points before and behind them)
                fest.extend([(k, u.y), (if k + 1 < n { k + 1 } else { k }, u.y), (k.saturating_sub(1), u.y)]);
                eben.push((k, u));
            }
        }
        // (its ends on another way lie at that one's height)
        if rampe.is_none() {
            for k in [0, n - 1] {
                let q = p[k];
                if [0.0, OST].iter().any(|ox| weit(q, (ox + AUSFAHRT.0, AUSFAHRT.1)) < 0.5) {
                    fest.push((k, AUSFAHRT_Y + BETT));
                    continue;
                }
                let mut best = (14.0f32 * 14.0, 0.0);
                for z in raster.zellen([q.0 - 14.0, q.1 - 14.0, q.0 + 14.0, q.1 + 14.0]) {
                    for &t in &raster.v[z] {
                        let s = &self.stuecke[t as usize];
                        let l = lot(q.0, q.1, s.a.0, s.a.1, s.b.0, s.b.1);
                        if l[0] < best.0 && !s.tunnel && s.klasse != Klasse::Autobahn && (s.klasse == Klasse::Bahn) == (klasse == Klasse::Bahn) {
                            best = (l[0], s.y[0] + (s.y[1] - s.y[0]) * l[1]);
                        }
                    }
                }
                if best.0 < 14.0 * 14.0 {
                    fest.push((k, best.1));
                } else if klasse != Klasse::Bahn && klasse != Klasse::Autobahn {
                    // (where a place's street takes over, on the ground; first in the list: what it crosses matters more)
                    fest.insert(0, (k, y[k].clamp(grund[k] - 0.4, grund[k] + 0.6)));
                }
            }
        }
        // (up to where it must be at least, and down again on both sides)
        let mut m = vec![f32::MIN; n];
        for &(i, h) in &mindest {
            m[i] = m[i].max(h);
        }
        for (v, h) in y.iter_mut().zip(kegel(&m, &weg, 0.75 * s * steil, true)) {
            *v = v.max(h);
        }
        // (two that no road can both reach: the later one gives way)
        let mut gilt: Vec<(usize, f32)> = Vec::new();
        for &(i, m) in fest.iter().rev() {
            if gilt.iter().all(|&(k, h)| (h - m).abs() < 0.05 + 1.35 * s * steil * (weg[k] - weg[i]).abs()) {
                gilt.push((i, m));
            }
        }
        // (through every one of them exactly: between the cones that stand on them and hang from them; smooth where they were cut)
        if !gilt.is_empty() {
            let (mut u, mut o) = (vec![f32::MIN; n], vec![f32::MAX; n]);
            for &(i, m) in &gilt {
                (u[i], o[i]) = (m, m);
            }
            for (k, neigung) in [0.9 * s, 1.1 * s, 1.4 * s].into_iter().enumerate() {
                let (u, o) = (kegel(&u, &weg, neigung * steil, true), kegel(&o, &weg, neigung * steil, false));
                for i in 0..n {
                    y[i] = y[i].min(o[i]).max(u[i]);
                }
                for _ in 0..if k < 2 { 6 } else { 0 } {
                    let alt = y.clone();
                    for i in 1..n - 1 {
                        y[i] = 0.5 * alt[i] + 0.25 * (alt[i - 1] + alt[i + 1]);
                    }
                }
            }
        }
        // (where it could not come down to the rails it goes over them)
        for (k, u) in eben {
            if y[k] - u.y > 2.5 {
                for j in 0..n {
                    if (weg[j] - weg[k]).abs() < 8.0 {
                        ueber[j] |= 2;
                    }
                }
            } else {
                self.uebergaenge.push(u);
            }
        }
        // ---- the tunnels: where a cutting would be too deep
        let deckung = match klasse { Klasse::Autobahn => 9.5, Klasse::Bahn => 8.5, _ => 8.0 };
        let mut unter = vec![false; n];
        let mut i = 0;
        while i < n {
            if grund[i] - y[i] < deckung {
                i += 1;
                continue;
            }
            let a = i;
            let mut b = i;
            while b + 1 < n && (b + 1..(b + 4).min(n)).any(|k| grund[k] - y[k] > deckung) {
                b += 1;
            }
            i = b + 1;
            if weg[b] - weg[a] < 34.0 || rampe.is_some() {
                continue;
            }
            for k in a..=b {
                unter[k] = true;
                ueber[k] = 0;
            }
            self.tunnel.push(Tunnel { klasse, linie: (a..=b).map(|k| (p[k], y[k])).collect(), halb: klasse.halb() + 0.9, strasse: self.strassen.len() as u32, anfang: a > 0, ende: b + 1 < n });
        }
        // ---- the bridges: over what lies below, on to where the ground comes up to them; over a deep valley too
        let taeler = matches!(klasse, Klasse::Autobahn | Klasse::Haupt | Klasse::Bahn);
        for i in 0..n {
            if y[i] - grund[i] > 9.0 {
                ueber[i] |= 4;
            }
        }
        let mut auf = vec![false; n];
        let mut i = 0;
        while i < n {
            if ueber[i] == 0 {
                i += 1;
                continue;
            }
            let (mut a, mut b) = (i, i);
            while b + 1 < n && (ueber[b + 1] != 0 || b + 2 < n && ueber[b + 2] != 0) {
                b += 1;
            }
            i = b + 1;
            let weiter = if taeler { 6 } else { 2 };
            for _ in 0..weiter {
                if a > 0 && y[a - 1] - grund[a - 1] > 1.6 { a -= 1; }
                if b + 1 < n && y[b + 1] - grund[b + 1] > 1.6 { b += 1; }
            }
            (a, b) = (a.saturating_sub(1), (b + 1).min(n - 1));
            let alles = ueber[a..=b].iter().fold(0, |s, u| s | u);
            if weg[b] - weg[a] < 4.0 {
                continue;
            }
            for v in &mut auf[a..=b] {
                *v = true;
            }
            self.bruecken.push(bruecke(klasse, (a..=b).map(|k| (p[k], y[k])).collect(), alles, (a..=b).map(|k| y[k] - grund[k]).fold(0.0, f32::max), rampe.is_some(), salz));
        }
        // ---- into the net
        for i in 1..n {
            let nr = self.stuecke.len() as u32;
            let (a, b) = (p[i - 1], p[i]);
            self.stuecke.push(Stueck { a, b, y: [y[i - 1], y[i]], klasse, bruecke: auf[i] && auf[i - 1], tunnel: unter[i] && unter[i - 1], strasse: self.strassen.len() as u32, mund: [i > 1 && unter[i - 1] && unter[i - 2], i + 1 < n && unter[i] && unter[i + 1]] });
            for z in raster.zellen([a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]) {
                raster.v[z].push(nr);
            }
        }
        self.strassen.push(Strasse { klasse, punkte: p, y, bruecke: auf, tunnel: unter, rampe: rampe.is_some() });
    }

    /// where main roads cross a motorway: slip roads; where two motorways cross: a clover leaf -> line, its heights at both ends
    fn anschluesse(&self, raster: &Raster) -> Vec<(Vec<P>, f32, f32)> {
        let mut out = Vec::new();
        let mut da: Vec<P> = Vec::new();
        for (nr, s) in self.strassen.iter().enumerate().filter(|(_, s)| matches!(s.klasse, Klasse::Autobahn | Klasse::Haupt)) {
            for i in 1..s.punkte.len() {
                let (a, b) = (s.punkte[i - 1], s.punkte[i]);
                for z in raster.zellen([a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]) {
                    for &t in &raster.v[z] {
                        let u = self.stuecke[t as usize];
                        if u.klasse != Klasse::Autobahn {
                            continue;
                        }
                        let Some((q, v)) = kreuzt(a, b, u.a, u.b) else { continue };
                        let c = (a.0 + (b.0 - a.0) * q, a.1 + (b.1 - a.1) * q);
                        // (its own neighbour piece is no crossing; not two exits within 3 km)
                        let l = |p: P, q: P| { let d = weit(p, q).max(0.01); ((q.0 - p.0) / d, (q.1 - p.1) / d) };
                        let (r, m) = (l(a, b), l(u.a, u.b));
                        let sinus = r.0 * m.1 - r.1 * m.0;
                        if sinus.abs() < 0.45 || da.iter().any(|d| weit(*d, c) < 3000.0) {
                            continue;
                        }
                        let kreuz = s.klasse == Klasse::Autobahn;
                        let (yo, yu) = (s.y[i - 1] + (s.y[i] - s.y[i - 1]) * q, u.y[0] + (u.y[1] - u.y[0]) * v);
                        if yo < yu + 3.0 {
                            continue;
                        }
                        da.push(c);
                        // (the motorway's course and height some way before and behind)
                        let Some((mn, mi)) = self.strassen.iter().enumerate().filter(|(k, x)| x.klasse == Klasse::Autobahn && *k != nr).filter_map(|(k, x)| x.punkte.iter().position(|p| weit(*p, u.a) < 0.5).map(|i| (k, i))).next() else { continue };
                        let bahn = &self.strassen[mn];
                        let auf = |st: &Strasse, i: usize, d: f32| -> (P, f32, P) {
                            // (a place d metres on from point i, its height, the way there)
                            let mut k = i as i32;
                            let mut w = d.abs();
                            let um = if d < 0.0 { -1 } else { 1 };
                            while w > 0.0 && k + um >= 0 && ((k + um) as usize) < st.punkte.len() {
                                w -= weit(st.punkte[k as usize], st.punkte[(k + um) as usize]);
                                k += um;
                            }
                            let k = k as usize;
                            let (a, b) = (st.punkte[k.saturating_sub(1)], st.punkte[(k + 1).min(st.punkte.len() - 1)]);
                            (st.punkte[k], st.y[k], l(a, b))
                        };
                        for vor in [-1.0f32, 1.0] {
                            for seite in [-1.0f32, 1.0] {
                                // (from the motorway's right or left edge to the crossing road on that side)
                                let (p0, y0, h0) = auf(bahn, mi, vor * if kreuz { 420.0 } else { 270.0 });
                                let n0 = (-h0.1 * seite, h0.0 * seite);
                                let nach = if n0.0 * r.0 + n0.1 * r.1 > 0.0 { 1.0 } else { -1.0 };
                                let (p1, y1, h1) = auf(s, i, nach * if kreuz { 420.0 } else { 125.0 });
                                let n1 = { let k = (-h1.1, h1.0); let f = if (p0.0 - p1.0) * k.0 + (p0.1 - p1.1) * k.1 > 0.0 { 1.0 } else { -1.0 }; (k.0 * f, k.1 * f) };
                                let (e0, e1) = (bahn.klasse.halb() - 1.5, if kreuz { bahn.klasse.halb() - 1.5 } else { 2.0 });
                                let a = (p0.0 + n0.0 * e0, p0.1 + n0.1 * e0);
                                let b = (p1.0 + n1.0 * e1, p1.1 + n1.1 * e1);
                                let zug = 0.5 * weit(a, b);
                                let (ka, kb) = ((a.0 - h0.0 * vor * zug, a.1 - h0.1 * vor * zug), (b.0 - h1.0 * nach * zug * if kreuz { 1.0 } else { 0.15 } + n1.0 * if kreuz { 0.0 } else { 0.5 * zug }, b.1 - h1.1 * nach * zug * if kreuz { 1.0 } else { 0.15 } + n1.1 * if kreuz { 0.0 } else { 0.5 * zug }));
                                out.push((bogen(a, ka, kb, b, 24), y0, y1));
                                if kreuz {
                                    // (the leaf between them: round by three quarters)
                                    let r0 = 62.0f32;
                                    let mitte = (c.0 + (n0.0 + h0.0 * vor) * (r0 + 15.0), c.1 + (n0.1 + h0.1 * vor) * (r0 + 15.0));
                                    let start = (-n0.0, -n0.1);
                                    let ziel = (-h0.0 * vor, -h0.1 * vor);
                                    // (from the point nearest to the motorway away from the crossing, round to the one nearest to the other)
                                    let mut z = Vec::new();
                                    for i in 0..=26 {
                                        let (sn, cs) = crate::noise::sin_cos(i as f32 / 26.0 * 1.5 * core::f32::consts::PI);
                                        let q = (start.0 * cs - ziel.0 * sn, start.1 * cs - ziel.1 * sn);
                                        z.push((mitte.0 + q.0 * r0, mitte.1 + q.1 * r0));
                                    }
                                    out.push((z, yu, yo));
                                }
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// how far the edge of the nearest way is (f32::MAX: none within some 20 m)
    pub fn nah(&self, x: f32, z: f32, _weit: f32) -> f32 {
        let mut best = f32::MAX;
        for &n in self.korb.an(x, z) {
            let t = &self.stuecke[n as usize];
            if t.tunnel {
                continue;
            }
            best = best.min(sqrt_fast(lot(x, z, t.a.0, t.a.1, t.b.0, t.b.1)[0]) - t.klasse.halb());
        }
        best
    }

    /// the ground with the ways' banks and cuttings
    pub fn damm(&self, x: f32, z: f32, h: f32) -> f32 {
        // (the better way rules where two lie: a lane on its bridge leaves the motorway's ground alone)
        let mut best: Option<(Klasse, f32, f32, u32)> = None;
        // (the nearest of another road: between two that meet the corner is even too, as round as wheels ask for)
        let mut zweite: Option<(f32, f32, u32)> = None;
        // (under a bridge's deck the ground stays below it: a slope at its end does not come up through it)
        let mut unter = f32::MAX;
        for &n in self.korb.an(x, z) {
            let t = &self.stuecke[n as usize];
            if t.tunnel {
                continue;
            }
            let q = lot(x, z, t.a.0, t.a.1, t.b.0, t.b.1);
            if t.bruecke {
                let d = sqrt_fast(q[0]) - t.klasse.halb();
                if d < 2.0 && q[1] > 0.0 && q[1] < 1.0 {
                    unter = unter.min(t.y[0] + (t.y[1] - t.y[0]) * q[1] - 0.30 + 0.4 * d.max(0.0));
                }
                continue;
            }
            // (its cutting ends at a tunnel's mouth: behind it stands the hill)
            if t.mund[0] && q[1] <= 0.0 || t.mund[1] && q[1] >= 1.0 {
                continue;
            }
            let d = sqrt_fast(q[0]) - t.klasse.halb() - if t.klasse == Klasse::Waldweg { 0.4 } else { 0.8 };
            if d < 22.0 {
                let y = t.y[0] + (t.y[1] - t.y[0]) * q[1];
                let da = |b: (Klasse, f32, f32, u32)| if d <= 0.0 && b.1 <= 0.0 { t.klasse < b.0 || (t.klasse == b.0 && d < b.1) } else { d < b.1 };
                if best.is_none_or(da) {
                    if let Some(b) = best && b.3 != t.strasse && zweite.is_none_or(|z| b.1 < z.0 || z.2 == t.strasse) {
                        zweite = Some((b.1, b.2, b.3));
                    }
                    best = Some((t.klasse, d, y, t.strasse));
                } else if best.is_some_and(|b| b.3 != t.strasse) && zweite.is_none_or(|z| d < z.0) {
                    zweite = Some((d, y, t.strasse));
                }
            }
        }
        let Some((klasse, d, y, wer)) = best else { return h.min(unter) };
        let (mut d, mut y) = (d, y - BETT);
        if let Some((e, v, _)) = zweite.filter(|z| z.2 != wer && d > 0.0 && (z.1 - BETT - y).abs() < 1.2) {
            let rund = if klasse <= Klasse::Neben { 26.0 } else { 12.0 };
            let k = (rund - (e - d)).max(0.0) / rund;
            y += (v - BETT - y) * 0.5 * k;
            d -= 0.25 * rund * k * k;
        }
        if d <= 0.0 {
            return y.min(unter);
        }
        let frei = 0.55 * d;
        let g = smooth(14.0, 22.0, d);
        let a = h.clamp(y - frei, y + frei);
        (a + (h - a) * g).min(unter)
    }
}

/// sorted lines (the better class first): within a class a line that ends on another one after it, else as they were
fn ordnen(linien: Vec<(Klasse, Vec<P>, bool)>) -> Vec<(Klasse, Vec<P>, bool)> {
    // (whose pieces lie where)
    let mut wo: Vec<(u32, u32)> = Vec::new();
    let mut stuecke: Vec<[f32; 4]> = Vec::new();
    for (n, l) in linien.iter().enumerate() {
        for (i, w) in l.1.windows(2).enumerate() {
            wo.push((n as u32, i as u32));
            stuecke.push([w[0].0.min(w[1].0) - 4.0, w[0].1.min(w[1].1) - 4.0, w[0].0.max(w[1].0) + 4.0, w[0].1.max(w[1].1) + 4.0]);
        }
    }
    let korb = Verzeichnis::mit(200.0, &stuecke);
    // ---- on which other line of its class does each end
    let auf: Vec<[Option<u32>; 2]> = linien.iter().enumerate().map(|(n, l)| {
        [l.1[0], l.1[l.1.len() - 1]].map(|e| {
            korb.an(e.0, e.1).iter().map(|&t| wo[t as usize]).filter(|&(m, i)| {
                let o = &linien[m as usize];
                let (a, b) = (o.1[i as usize], o.1[i as usize + 1]);
                // (inside of it: where two ends meet neither is the other's)
                m as usize != n && o.0 == l.0 && lot(e.0, e.1, a.0, a.1, b.0, b.1)[0] < 9.0 && weit(e, o.1[0]) > 12.0 && weit(e, o.1[o.1.len() - 1]) > 12.0
            }).map(|q| q.0).next()
        })
    }).collect();
    // ---- first those it waits for (a ring of them: whoever is met twice does not wait)
    let mut stand = vec![0u8; linien.len()];
    let mut folge: Vec<usize> = Vec::with_capacity(linien.len());
    for n in 0..linien.len() {
        let mut stapel = vec![(n, 0usize)];
        while let Some((k, i)) = stapel.pop() {
            if i == 0 {
                if stand[k] != 0 {
                    continue;
                }
                stand[k] = 1;
            }
            if i < 2 {
                stapel.push((k, i + 1));
                if let Some(m) = auf[k][i].filter(|&m| stand[m as usize] == 0) {
                    stapel.push((m as usize, 0));
                }
            } else {
                stand[k] = 2;
                folge.push(k);
            }
        }
    }
    let mut linien: Vec<Option<(Klasse, Vec<P>, bool)>> = linien.into_iter().map(Some).collect();
    folge.into_iter().filter_map(|k| linien[k].take()).collect()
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

/// `oben`: the lowest line over all the heights that is nowhere steeper than s; else the highest one under them
fn kegel(y: &[f32], weg: &[f32], s: f32, oben: bool) -> Vec<f32> {
    let v = if oben { 1.0 } else { -1.0 };
    let mut o: Vec<f32> = y.iter().map(|h| v * h).collect();
    for i in 1..o.len() {
        o[i] = o[i].max(o[i - 1] - s * (weg[i] - weg[i - 1]));
    }
    for i in (1..o.len()).rev() {
        o[i - 1] = o[i - 1].max(o[i] - s * (weg[i] - weg[i - 1]));
    }
    for h in &mut o {
        *h *= v;
    }
    o
}

/// a curve from a to d that begins towards b and comes in from c
fn bogen(a: P, b: P, c: P, d: P, n: usize) -> Vec<P> {
    (0..=n).map(|i| {
        let t = i as f32 / n as f32;
        let u = 1.0 - t;
        let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        (w[0] * a.0 + w[1] * b.0 + w[2] * c.0 + w[3] * d.0, w[0] * a.1 + w[1] * b.1 + w[2] * c.1 + w[3] * d.1)
    }).collect()
}

/// what stands there: by what it carries, how long it is, what lies below (bits: 1 water, 2 a way, 4 a valley), how high it is; some are blown up
fn bruecke(klasse: Klasse, linie: Vec<(P, f32)>, unten: u8, hoch: f32, rampe: bool, salz: u32) -> Bruecke {
    let l: f32 = linie.windows(2).map(|w| weit(w[0].0, w[1].0)).sum();
    let m = linie[linie.len() / 2].0;
    let wurf = |n: u32| rand01(m.0 as i32, m.1 as i32, salz ^ 0x2E0 ^ n);
    let wasser = unten & 1 == 1;
    let w = wurf(1);
    let art = match klasse {
        Klasse::Waldweg | Klasse::Feldweg if l < 26.0 => if w < 0.55 { Brueckenart::Holz } else { Brueckenart::Platte },
        _ if l < 13.0 => if w < 0.35 && klasse != Klasse::Autobahn && !rampe { Brueckenart::Steinbogen } else { Brueckenart::Platte },
        Klasse::Bahn => if w < 0.42 { Brueckenart::Steinbogen } else if w < 0.8 { Brueckenart::Fachwerk } else { Brueckenart::Balken },
        Klasse::Autobahn => if wasser && l > 150.0 && w < 0.4 { Brueckenart::Schraegseil } else { Brueckenart::Balken },
        _ if !wasser => Brueckenart::Balken,
        _ if l > 170.0 => if w < 0.35 { Brueckenart::Stahlbogen } else if w < 0.55 { Brueckenart::Schraegseil } else if w < 0.75 { Brueckenart::Fachwerk } else { Brueckenart::Balken },
        _ if l > 34.0 => if w < 0.30 { Brueckenart::Fachwerk } else if w < 0.62 { Brueckenart::Steinbogen } else if w < 0.72 { Brueckenart::Stahlbogen } else { Brueckenart::Balken },
        _ => if w < 0.5 { Brueckenart::Steinbogen } else { Brueckenart::Balken },
    };
    // (no span longer than a bridge layer's bridge reaches, but where cables or an arch carry it)
    let feld = match art { Brueckenart::Platte | Brueckenart::Holz => 24.0, Brueckenart::Steinbogen => if hoch > 34.0 { (0.44 * hoch).min(30.0) } else { 15.0 }, Brueckenart::Balken => 21.0, Brueckenart::Fachwerk => 42.0, Brueckenart::Stahlbogen => 90.0, Brueckenart::Schraegseil => 110.0, Brueckenart::Durchlass => 9.0 };
    let n = (ceil(l / feld) as usize).max(1);
    let je = l / n as f32;
    let pfeiler: Vec<f32> = (1..n).map(|i| i as f32 * je).collect();
    // ---- blown up: over water, not the motorway's, more of them in the middle of the land where both sides meet
    let front = 1.0 - ((m.0 - 0.5 * OST) / 17_000.0).abs().min(1.0);
    let chance = match klasse { // (over the great river between both sides few are left)
        Klasse::Haupt | Klasse::Neben if l > 45.0 => 0.12 + 0.58 * front,
        Klasse::Haupt | Klasse::Neben => 0.10 + 0.30 * front, Klasse::Weg => 0.05 + 0.20 * front, _ => 0.0 }; // (none of the railway's: by train tanks get everywhere)
    let luecke = (wasser && !rampe && l > 7.0 && wurf(2) < chance).then(|| {
        if n == 1 && l <= 23.0 {
            [0.7, l - 0.7]
        } else {
            // (one span in the middle, no wider than 21 m)
            let k = n / 2;
            let (a, b) = (k as f32 * je, ((k + 1) as f32 * je).min(l));
            let m = 0.5 * (a + b);
            let h = (0.5 * (b - a) - 0.6).min(10.4);
            [m - h, m + h]
        }
    });
    let traegt = match klasse { Klasse::Autobahn | Klasse::Haupt | Klasse::Bahn => 100.0, Klasse::Neben => if wurf(3) < 0.25 { 30.0 } else { 80.0 }, _ => if wurf(3) < 0.5 { 24.0 } else { 60.0 } };
    Bruecke { klasse, art, linie, halb: if rampe { 3.4 } else { klasse.halb() + if klasse == Klasse::Bahn { 0.4 } else { 0.9 } }, pfeiler, luecke, traegt }
}

fn kasten(t: &Stueck, rand: f32) -> [f32; 4] {
    let r = t.klasse.halb() + rand;
    [t.a.0.min(t.b.0) - r, t.a.1.min(t.b.1) - r, t.a.0.max(t.b.0) + r, t.a.1.max(t.b.1) + r]
}

/// (for tests and tools) every class
pub fn klassen() -> [Klasse; 7] {
    KLASSEN
}

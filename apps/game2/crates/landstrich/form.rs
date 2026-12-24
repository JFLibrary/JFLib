//! The relief: where the land rises, how water cuts it.  The method is a published one (stream power law solved from the mouths upwards, Braun &
//! Willett 2013; slopes creep; grids that get finer), but what rises where, how hard it is, how steep it stays, the ground plan says (landschaft.rs), and what
//! ice, wind, volcanoes, limestone and the great rivers did to it comes on top.

use crate::flusslauf::{misch, weit, P};
use crate::landschaft::{Plan, Stelle, STUETZE};
use crate::math::{exp, sqrt};
use crate::noise::{fbm, floor_i, grad, rand01, smooth, sqrt_fast};
use crate::seen::Seeart;
use crate::stroeme::Fluss;
use crate::{lot, vom_platz, Werk, EBEN, EBEN_Y, RAND, X0, X1, Z0, Z1};
use alloc::vec;
use alloc::vec::Vec;
use core::f32::consts::SQRT_2;

/// heights row by row along x; it reaches RAND beyond the region
#[derive(Clone, Debug)]
pub struct Feld {
    pub nx: usize,
    pub nz: usize,
    pub schritt: f32,
    pub v: Vec<f32>,
}

/// weights of the uniform cubic B-spline
fn kubisch(t: f32) -> [f32; 4] {
    let s = 1.0 - t;
    let (t2, s2) = (t * t, s * s);
    [s2 * s / 6.0, (3.0 * t2 * t - 6.0 * t2 + 4.0) / 6.0, (3.0 * s2 * s - 6.0 * s2 + 4.0) / 6.0, t2 * t / 6.0]
}

impl Feld {
    pub fn neu(schritt: f32) -> Feld {
        let mut f = Feld::masse(schritt);
        f.v = vec![0.0; f.nx * f.nz];
        f
    }

    /// where its nodes would be, without heights
    pub fn masse(schritt: f32) -> Feld {
        Feld { nx: ((X1 - X0 + 2.0 * RAND) / schritt) as usize + 1, nz: ((Z1 - Z0 + 2.0 * RAND) / schritt) as usize + 1, schritt, v: Vec::new() }
    }

    pub fn x(&self, i: usize) -> f32 {
        i as f32 * self.schritt + X0 - RAND
    }

    pub fn z(&self, j: usize) -> f32 {
        j as f32 * self.schritt + Z0 - RAND
    }

    pub fn ort(&self, k: usize) -> (f32, f32) {
        (self.x(k % self.nx), self.z(k / self.nx))
    }

    /// the nearest node
    pub fn knoten(&self, x: f32, z: f32) -> usize {
        let i = floor_i((x - X0 + RAND) / self.schritt + 0.5).clamp(0, self.nx as i32 - 1);
        let j = floor_i((z - Z0 + RAND) / self.schritt + 0.5).clamp(0, self.nz as i32 - 1);
        j as usize * self.nx + i as usize
    }

    /// cubic B-spline through the field: no kinks, no overshoot
    pub fn spline(&self, x: f32, z: f32) -> f32 {
        let gx = ((x - X0 + RAND) / self.schritt).clamp(0.0, (self.nx - 1) as f32);
        let gz = ((z - Z0 + RAND) / self.schritt).clamp(0.0, (self.nz - 1) as f32);
        let (i, j) = ((gx as usize).min(self.nx - 2), (gz as usize).min(self.nz - 2));
        let (wx, wz) = (kubisch(gx - i as f32), kubisch(gz - j as f32));
        let mut sum = 0.0;
        for (b, w) in wz.iter().enumerate() {
            let row = (j + b).saturating_sub(1).min(self.nz - 1) * self.nx;
            let at = |a: usize| self.v[row + (i + a).saturating_sub(1).min(self.nx - 1)];
            sum += w * (wx[0] * at(0) + wx[1] * at(1) + wx[2] * at(2) + wx[3] * at(3));
        }
        sum
    }

    /// the same height and how it climbs there (along x, along z)
    pub fn hang(&self, x: f32, z: f32) -> [f32; 3] {
        let gx = ((x - X0 + RAND) / self.schritt).clamp(0.0, (self.nx - 1) as f32);
        let gz = ((z - Z0 + RAND) / self.schritt).clamp(0.0, (self.nz - 1) as f32);
        let (i, j) = ((gx as usize).min(self.nx - 2), (gz as usize).min(self.nz - 2));
        let (tx, tz) = (gx - i as f32, gz - j as f32);
        let (wx, wz) = (kubisch(tx), kubisch(tz));
        // (the weights' own slopes)
        let steigt = |t: f32| { let s = 1.0 - t; [-0.5 * s * s, 1.5 * t * t - 2.0 * t, 2.0 * s - 1.5 * s * s, 0.5 * t * t] };
        let (sx, sz) = (steigt(tx), steigt(tz));
        let mut o = [0.0f32; 3];
        for b in 0..4 {
            let row = (j + b).saturating_sub(1).min(self.nz - 1) * self.nx;
            let (mut h, mut d) = (0.0, 0.0);
            for a in 0..4 {
                let v = self.v[row + (i + a).saturating_sub(1).min(self.nx - 1)];
                h += wx[a] * v;
                d += sx[a] * v;
            }
            o[0] += wz[b] * h;
            o[1] += wz[b] * d;
            o[2] += sz[b] * h;
        }
        [o[0], o[1] / self.schritt, o[2] / self.schritt]
    }

    /// how steep it is there (over 2 `weit` m)
    pub fn neigung(&self, x: f32, z: f32, weit: f32) -> f32 {
        let a = self.spline(x + weit, z) - self.spline(x - weit, z);
        let b = self.spline(x, z + weit) - self.spline(x, z - weit);
        sqrt_fast(a * a + b * b) / (2.0 * weit)
    }
}

/// what is too fine for the field: small waves, none on the airfields
pub fn fein(x: f32, z: f32, h: f32, salz: u32) -> f32 {
    let stark = (0.30 + 0.0022 * (h - 30.0).clamp(0.0, 400.0)) * smooth(EBEN[0], EBEN[1], vom_platz(x, z));
    if stark <= 0.0 {
        return 0.0;
    }
    stark * (0.75 * grad(x / 61.0, z / 61.0, salz ^ 0x51) + 0.25 * grad(x / 23.0, z / 23.0, salz ^ 0x52))
}

/// the ground as one walks on it, before beds and banks: the field with what is too fine for it.  On steep slopes gullies run down side by side, in some
/// parts of the country the slopes men till are cut into terraces, small waves lie everywhere
pub fn genau(f: &Feld, x: f32, z: f32, salz: u32) -> f32 {
    let [g, gx, gz] = f.hang(x, z);
    let mut h = g + fein(x, z, g, salz);
    let steil = sqrt_fast(gx * gx + gz * gz);
    if steil < 0.05 {
        return h;
    }
    // ---- terraces: steps along the contours, a rise of some metres between them
    let stufen = smooth(0.055, 0.085, steil) * (1.0 - smooth(0.17, 0.22, steil));
    if stufen > 0.0 {
        let w = stufen * smooth(0.46, 0.60, grad(x / 2300.0, z / 2300.0, salz ^ 0x53)) * (1.0 - smooth(330.0, 480.0, g));
        if w > 0.0 {
            let hoch = 2.0 + 1.2 * rand01(floor_i(x / 4600.0), floor_i(z / 4600.0), salz ^ 0x54);
            let t = g / hoch;
            let n = floor_i(t);
            h += 0.85 * w * (hoch * (n as f32 + smooth(0.62, 0.98, t - n as f32)) - g);
        }
    }
    // ---- gullies: their way is down the slope.  Two of eight fixed ways are nearest to it, each has its own set of furrows, and one fades into the other
    let tief = smooth(0.15, 0.36, steil);
    if tief > 0.0 {
        let w = crate::math::atan2(gz, gx) * (4.0 / core::f32::consts::PI) + 8.0;
        let k = floor_i(w);
        let t = smooth(0.2, 0.8, w - k as f32);
        let mut rinne = 0.0;
        for (q, anteil) in [(k, 1.0 - t), (k + 1, t)] {
            if anteil > 0.0 {
                let (s, c) = crate::noise::sin_cos((q & 7) as f32 * core::f32::consts::FRAC_PI_4);
                // (u: down, v: across; the way up and the way down have the same furrows)
                let (u, v) = (x * c + z * s, z * c - x * s);
                let salz = salz ^ 0x55 ^ ((q & 3) as u32) << 4;
                let gross = 1.0 - 2.1 * grad(u / 230.0, v / 46.0, salz).abs();
                let klein = 1.0 - 2.1 * grad(u / 90.0, v / 19.0, salz ^ 0x100).abs();
                rinne += anteil * (gross.max(0.0) * gross.max(0.0) + 0.30 * klein.max(0.0));
            }
        }
        // (deep on this slope, hardly to be seen on that)
        let stark = 0.30 + 0.95 * smooth(-0.35, 0.45, grad(x / 610.0, z / 610.0, salz ^ 0x57));
        h -= stark * tief * (0.35 + 2.3 * tief) * (rinne - 0.38);
    }
    h
}

/// a great river, downstream (what older parts ask for: baender has all of it)
#[derive(Clone, Debug)]
pub struct Strom {
    pub punkte: Vec<P>,
    /// the water's surface at every point
    pub spiegel: Vec<f32>,
    pub halb: f32,
    /// half width of its flood plain
    pub aue: f32,
}

/// what the plan says, every 100 m
pub struct Raster {
    pub nx: usize,
    pub nz: usize,
    pub v: Vec<Stelle>,
}

pub const RASTER_M: f32 = 100.0;

impl Raster {
    fn neu(plan: &Plan, werk: &Werk) -> Raster {
        let nx = ((X1 - X0 + 2.0 * RAND) / RASTER_M) as usize + 1;
        let nz = ((Z1 - Z0 + 2.0 * RAND) / RASTER_M) as usize + 1;
        let v = werk.alle(nz, &|j| (0..nx).map(|i| plan.stelle(i as f32 * RASTER_M + X0 - RAND, j as f32 * RASTER_M + Z0 - RAND)).collect::<Vec<_>>()).concat();
        Raster { nx, nz, v }
    }

    pub fn nr(&self, x: f32, z: f32) -> usize {
        let i = floor_i((x - X0 + RAND) / RASTER_M + 0.5).clamp(0, self.nx as i32 - 1);
        let j = floor_i((z - Z0 + RAND) / RASTER_M + 0.5).clamp(0, self.nz as i32 - 1);
        j as usize * self.nx + i as usize
    }

    /// between the nodes
    pub fn an(&self, x: f32, z: f32) -> Stelle {
        let gx = ((x - X0 + RAND) / RASTER_M).clamp(0.0, (self.nx - 1) as f32 - 0.001);
        let gz = ((z - Z0 + RAND) / RASTER_M).clamp(0.0, (self.nz - 1) as f32 - 0.001);
        let (i, j) = (gx as usize, gz as usize);
        let (u, v) = (gx - i as f32, gz - j as f32);
        let k = j * self.nx + i;
        let e = [&self.v[k], &self.v[k + 1], &self.v[k + self.nx], &self.v[k + self.nx + 1]];
        let g = [(1.0 - u) * (1.0 - v), u * (1.0 - v), (1.0 - u) * v, u * v];
        let m = |f: fn(&Stelle) -> f32| e.iter().zip(g).map(|(s, g)| f(s) * g).sum::<f32>();
        Stelle {
            h: m(|s| s.h), hebt: m(|s| s.hebt), weich: m(|s| s.weich), steil: m(|s| s.steil), kuppig: m(|s| s.kuppig), duene: m(|s| s.duene), eis: m(|s| s.eis), karst: m(|s| s.karst), sand: m(|s| s.sand),
            loess: m(|s| s.loess), moor: m(|s| s.moor), berg: m(|s| s.berg), nieder: m(|s| s.nieder), gestein: e[usize::from(u > 0.5) + 2 * usize::from(v > 0.5)].gestein,
        }
    }
}

/// a hollow that keeps its water
#[derive(Clone, Copy, Debug)]
pub struct Rohsee {
    pub y: f32,
    /// its nodes' share of the ground (m2), its deepest place, how deep
    pub m2: f32,
    pub ort: P,
    pub tief: f32,
    pub art: Seeart,
    /// the nodes it covers: [i0, j0, i1, j1]
    pub kasten: [usize; 4],
    /// a wall holds it: from here to there, the lake on its left
    pub wall: Option<(P, P)>,
}

/// the land as the water left it
pub struct Roh {
    pub feld: Feld,
    pub fluesse: Vec<Fluss>,
    /// where the water runs from every node, what gathers there (m2), the nodes from the mouths upwards
    pub hinab: Vec<u32>,
    pub flaeche: Vec<f32>,
    pub folge: Vec<u32>,
    pub fest: Vec<bool>,
    pub raster: Raster,
    pub seen: Vec<Rohsee>,
    /// which lake covers a node (its number + 1)
    pub see_an: Vec<u16>,
    /// every 100 m (as in `raster`): how much a place belongs to a great river's flood plain (0 .. 1)
    pub aue: Vec<f32>,
    /// the lesser bases: their middles, the height of their ground
    pub stuetzen: Vec<(P, f32)>,
    /// how long its parts took
    pub zeiten: Vec<(&'static str, u64)>,
}

const NACHBARN: [(i32, i32, f32); 8] = [
    (1, 0, 1.0), (0, 1, 1.0), (-1, 0, 1.0), (0, -1, 1.0),
    (1, 1, SQRT_2), (-1, 1, SQRT_2), (1, -1, SQRT_2), (-1, -1, SQRT_2),
];

fn schluessel(h: f32) -> u32 {
    (h + 1000.0).max(0.0).to_bits()
}

/// a heap whose smallest only ever grows (Ahuja et al. 1990): much quicker than a tree for the millions of nodes of a field
struct Eimer {
    zuletzt: u32,
    voll: usize,
    v: [Vec<(u32, u32)>; 33],
}

impl Eimer {
    fn neu() -> Eimer {
        Eimer { zuletzt: 0, voll: 0, v: core::array::from_fn(|_| Vec::new()) }
    }

    #[inline]
    fn fach(&self, k: u32) -> usize {
        (32 - (k ^ self.zuletzt).leading_zeros()) as usize
    }

    #[inline]
    fn push(&mut self, k: u32, n: u32) {
        // (never below what came out last)
        let k = k.max(self.zuletzt);
        let f = self.fach(k);
        self.v[f].push((k, n));
        self.voll += 1;
    }

    fn pop(&mut self) -> Option<u32> {
        if self.voll == 0 {
            return None;
        }
        if self.v[0].is_empty() {
            let b = self.v.iter().position(|e| !e.is_empty())?;
            let alt = core::mem::take(&mut self.v[b]);
            self.zuletzt = alt.iter().map(|e| e.0).min()?;
            for &(k, n) in &alt {
                let f = self.fach(k);
                self.v[f].push((k, n));
            }
            let mut alt = alt;
            alt.clear();
            self.v[b] = alt;
        }
        self.voll -= 1;
        self.v[0].pop().map(|e| e.1)
    }
}

/// how the water runs: the nodes from the mouths upwards, the next one downhill, what gathers.  Hollows are filled just enough
struct Abfluss {
    folge: Vec<u32>,
    hinab: Vec<u32>,
    flaeche: Vec<f32>,
}

fn abfluss(f: &mut Feld, fest: &[bool], irren: Option<u32>, neigt: f32, salz: u32, werk: &Werk) -> Abfluss {
    let (nx, nz) = (f.nx as i32, f.nz as i32);
    let n = f.v.len();
    // ---- filled from the mouths up.  On level ground the water takes the way that costs least, and what a metre costs changes from place to place:
    // or it would run in straight lines, all to one point
    let mut haufen = Eimer::neu();
    let mut da = fest.to_vec();
    for i in (0..n).filter(|&i| fest[i]) {
        haufen.push(schluessel(f.v[i]), i as u32);
    }
    let steigt = f.schritt * neigt;
    while let Some(i) = haufen.pop() {
        let i = i as i32;
        let (x, z) = (i % nx, i / nx);
        let h = f.v[i as usize];
        for (dx, dz, l) in NACHBARN {
            let (a, b) = (x + dx, z + dz);
            if a < 0 || b < 0 || a >= nx || b >= nz {
                continue;
            }
            let k = (b * nx + a) as usize;
            if !da[k] {
                da[k] = true;
                let flach = h + steigt * l;
                if f.v[k] <= flach {
                    let (wx, wz) = (a as f32 * f.schritt, b as f32 * f.schritt);
                    let w = grad(wx / 2300.0, wz / 2300.0, salz ^ 0xF1).abs() + 0.5 * grad(wx / 900.0, wz / 900.0, salz ^ 0xF2).abs() + 0.12 * rand01(a, b, salz ^ 0xF3);
                    f.v[k] = flach + steigt * l * 9.0 * w;
                }
                haufen.push(schluessel(f.v[k]), k as u32);
            }
        }
    }
    drop((da, haufen));
    // ---- the steepest way down
    let v = &f.v;
    let hinab: Vec<u32> = werk.alle(nz as usize, &|j| {
        let mut zeile = Vec::with_capacity(nx as usize);
        for i in 0..nx {
            let k = j * nx as usize + i as usize;
            let mut ziel = k as u32;
            if !fest[k] {
                let (mut best, h) = (0.0f32, v[k]);
                for (q, (dx, dz, l)) in NACHBARN.into_iter().enumerate() {
                    let (a, b) = (i + dx, j as i32 + dz);
                    if a < 0 || b < 0 || a >= nx || b >= nz {
                        continue;
                    }
                    let m = (b * nx + a) as usize;
                    let mut faellt = (h - v[m]) / l;
                    // (a side way that is nearly as steep, another one for every number: or the grid's directions show in the valleys)
                    if faellt > 0.0 {
                        if let Some(w) = irren {
                            faellt *= 0.25 + rand01(k as i32, q as i32, w);
                        }
                    }
                    if faellt > best {
                        best = faellt;
                        ziel = m as u32;
                    }
                }
            }
            zeile.push(ziel);
        }
        zeile
    }).concat();
    // ---- from the mouths up: what runs into a node comes after it
    let mut ab = vec![0u32; n + 1];
    for (k, &d) in hinab.iter().enumerate() {
        if d as usize != k {
            ab[d as usize + 1] += 1;
        }
    }
    for k in 1..=n {
        ab[k] += ab[k - 1];
    }
    let mut zu = vec![0u32; n];
    let mut platz = ab.clone();
    let mut folge = Vec::with_capacity(n);
    for (k, &d) in hinab.iter().enumerate() {
        if d as usize != k {
            zu[platz[d as usize] as usize] = k as u32;
            platz[d as usize] += 1;
        } else {
            folge.push(k as u32);
        }
    }
    drop(platz);
    let mut i = 0;
    while i < folge.len() {
        let k = folge[i] as usize;
        folge.extend_from_slice(&zu[ab[k] as usize..ab[k + 1] as usize]);
        i += 1;
    }
    let mut flaeche = vec![f.schritt * f.schritt; n];
    for &k in folge.iter().rev() {
        let d = hinab[k as usize] as usize;
        if d != k as usize {
            flaeche[d] += flaeche[k as usize];
        }
    }
    Abfluss { folge, hinab, flaeche }
}

/// what is given: the rivers' levels, the sea, the ways out over the rim
struct Fest<'a> {
    fluesse: &'a [Fluss],
    muender: Vec<[f32; 3]>,
    meer: Option<(f32, &'a Raster)>,
}

impl Fest<'_> {
    fn heften(&self, f: &mut Feld) -> Vec<bool> {
        let mut fest = vec![false; f.v.len()];
        if let Some((y, r)) = self.meer {
            for k in 0..f.v.len() {
                let (x, z) = f.ort(k);
                if r.v[r.nr(x, z)].h < y - 0.9 {
                    fest[k] = true;
                    f.v[k] = y - 0.1;
                }
            }
        }
        for m in &self.muender {
            let k = f.knoten(m[0], m[1]);
            fest[k] = true;
            f.v[k] = m[2];
        }
        for s in self.fluesse {
            let r = 0.75 * f.schritt;
            for i in 1..s.punkte.len() {
                let (a, b) = (s.punkte[i - 1], s.punkte[i]);
                let nr = |v: f32, o: f32| floor_i((v - o + RAND) / f.schritt);
                for q in (nr(a.1.min(b.1) - r, Z0)).max(0)..=(nr(a.1.max(b.1) + r, Z0) + 1).min(f.nz as i32 - 1) {
                    for p in (nr(a.0.min(b.0) - r, X0)).max(0)..=(nr(a.0.max(b.0) + r, X0) + 1).min(f.nx as i32 - 1) {
                        let l = lot(f.x(p as usize), f.z(q as usize), a.0, a.1, b.0, b.1);
                        if l[0] < r * r {
                            let k = q as usize * f.nx + p as usize;
                            let y = if s.kanal { s.spiegel[i] } else { misch(s.spiegel[i - 1], s.spiegel[i], l[1]) };
                            f.v[k] = if fest[k] { f.v[k].min(y) } else { y };
                            fest[k] = true;
                        }
                    }
                }
            }
        }
        fest
    }
}

/// slopes creep, in stable steps
fn kriechen(f: &mut Feld, fest: &[bool], m2: f32, wie: &[f32], werk: &Werk) {
    let (nx, nz) = (f.nx, f.nz);
    let mut rest = m2 / (f.schritt * f.schritt);
    while rest > 1.0e-3 {
        let a = rest.min(0.2);
        rest -= a;
        let alt = &f.v;
        f.v = werk.alle(nz, &|j| {
            let (u, d) = (j.saturating_sub(1) * nx, (j + 1).min(nz - 1) * nx);
            (0..nx).map(|i| {
                let k = j * nx + i;
                if fest[k] {
                    return alt[k];
                }
                let (l, r) = (i.saturating_sub(1), (i + 1).min(nx - 1));
                alt[k] + a * wie[k] * (alt[j * nx + l] + alt[j * nx + r] + alt[u + i] + alt[d + i] - 4.0 * alt[k])
            }).collect::<Vec<f32>>()
        }).concat();
    }
}

/// the nearest of many places to every node (its number; u32::MAX: none): carried from neighbour to neighbour, there and back
pub fn naechste(f: &Feld, orte: &[P]) -> Vec<u32> {
    let (nx, nz) = (f.nx as i32, f.nz as i32);
    let mut out = vec![u32::MAX; f.nx * f.nz];
    for (n, p) in orte.iter().enumerate() {
        let k = f.knoten(p.0, p.1);
        let hier = f.ort(k);
        if out[k] == u32::MAX || weit(orte[out[k] as usize], hier) > weit(*p, hier) {
            out[k] = n as u32;
        }
    }
    let q = |n: u32, x: f32, z: f32| { let p = orte[n as usize]; (p.0 - x) * (p.0 - x) + (p.1 - z) * (p.1 - z) };
    for (vor, nachbarn) in [(true, [(-1, 0), (0, -1), (-1, -1), (1, -1)]), (false, [(1, 0), (0, 1), (1, 1), (-1, 1)])] {
        for jj in 0..nz {
            let j = if vor { jj } else { nz - 1 - jj };
            let z = f.z(j as usize);
            for ruecken in [false, true] {
                for ii in 0..nx {
                    let i = if vor != ruecken { ii } else { nx - 1 - ii };
                    let k = (j * nx + i) as usize;
                    let x = f.x(i as usize);
                    let mut best = (out[k], if out[k] == u32::MAX { f32::MAX } else { q(out[k], x, z) });
                    let mut pruefen = |a: i32, b: i32| {
                        if a >= 0 && b >= 0 && a < nx && b < nz {
                            let n = out[(b * nx + a) as usize];
                            if n != u32::MAX && n != best.0 {
                                let d = q(n, x, z);
                                if d < best.1 {
                                    best = (n, d);
                                }
                            }
                        }
                    };
                    if ruecken {
                        pruefen(if vor { i + 1 } else { i - 1 }, j);
                    } else {
                        for (dx, dz) in nachbarn {
                            pruefen(i + dx, j + dz);
                        }
                    }
                    out[k] = best.0;
                }
            }
        }
    }
    out
}

/// how far the nearest great river is, its level there
fn talnaehe(f: &Feld, fluesse: &[Fluss]) -> Vec<(f32, f32)> {
    let mut orte = Vec::new();
    let mut y = Vec::new();
    for s in fluesse.iter().filter(|s| !s.kanal) {
        orte.extend_from_slice(&s.leit);
        y.extend_from_slice(&s.leit_y);
    }
    if orte.is_empty() {
        return vec![(f32::MAX, 0.0); f.v.len()];
    }
    naechste(f, &orte).iter().enumerate().map(|(k, &n)| (weit(orte[n as usize], f.ort(k)), y[n as usize])).collect()
}

/// the old surface at a node: no higher over the river than its valley's sides let it
fn hang(am: &[(f32, f32)], k: usize, s: &Stelle, x: f32, z: f32, salz: u32) -> f32 {
    let (d, y) = am[k];
    let hart = smooth(-0.7, -1.5, s.weich).max(s.berg);
    let steigt = misch(0.0065, 0.16, hart) * (1.0 + 0.9 * fbm(x / 7000.0, z / 7000.0, salz ^ 0x35, 3));
    let oben = y + 5.0 + steigt * d;
    if s.h > oben {
        // (it nears the old height again far off)
        let mehr = s.h - oben;
        oben + mehr * smooth(misch(5000.0, 300.0, hart), misch(26_000.0, 3500.0, hart), d)
    } else {
        s.h
    }
}

/// a young volcano over the land
fn kegel(k: &[f32; 5], x: f32, z: f32, salz: u32) -> f32 {
    let (dx, dz) = (x - k[0], z - k[1]);
    let q = sqrt_fast(dx * dx + dz * dz) / k[2] * (1.0 + 0.30 * grad(x / (0.9 * k[2]), z / (0.9 * k[2]), salz ^ 0x61) + 0.14 * grad(x / (0.35 * k[2]), z / (0.35 * k[2]), salz ^ 0x62));
    if q >= 1.0 {
        return 0.0;
    }
    k[3] * if k[4] < 0.4 {
        // (a dome)
        let t = 1.0 - q * q;
        t * sqrt_fast(t)
    } else if k[4] < 0.7 {
        // (a neck of hard rock: the soft cone round it is gone)
        1.15 * (exp(-(q / 0.33) * (q / 0.33)) * 0.8 + 0.2 * (1.0 - q))
    } else {
        // (a cone with its crater)
        let t = (1.0 - q) * sqrt_fast(1.0 - q);
        t.min(0.80 - 1.6 * (0.20 - q).max(0.0))
    }
}

/// glaciers made the valleys broad: a trough along everything that gathers more than some km2
fn troege(f: &mut Feld, d: &Abfluss, r: &Raster) -> Vec<(P, f32)> {
    let alt = f.v.clone();
    let mut kare: Vec<(P, f32)> = Vec::new();
    for (k, &a) in d.flaeche.iter().enumerate() {
        let (x, z) = f.ort(k);
        let eis = r.v[r.nr(x, z)].eis;
        if eis < 0.35 {
            continue;
        }
        let km2 = a * 1.0e-6;
        if (0.12..0.5).contains(&km2) && f.v[k] > 620.0 && kare.len() < 60 && kare.iter().all(|q| weit(q.0, (x, z)) > 2600.0) && rand01(k as i32, 5, 0x4A) < 0.3 {
            kare.push(((x, z), 170.0 + 130.0 * rand01(k as i32, 6, 0x4A)));
        }
        if km2 < 2.5 {
            continue;
        }
        let breit = (190.0 + 70.0 * sqrt(km2)).min(950.0) * smooth(0.35, 0.8, eis);
        let q = (1.7 * breit / f.schritt) as i32 + 1;
        let (i0, j0) = ((k % f.nx) as i32, (k / f.nx) as i32);
        for b in (j0 - q).max(0)..=(j0 + q).min(f.nz as i32 - 1) {
            for a in (i0 - q).max(0)..=(i0 + q).min(f.nx as i32 - 1) {
                let t = sqrt_fast(((a - i0) * (a - i0) + (b - j0) * (b - j0)) as f32) * f.schritt / breit;
                let m = b as usize * f.nx + a as usize;
                // (a floor nearly flat, walls that get steep)
                let ziel = alt[k] + breit * (0.05 * t * t + 0.55 * (t - 0.55).max(0.0) + 0.5 * (t - 0.9).max(0.0));
                if ziel < f.v[m] {
                    f.v[m] = ziel;
                }
            }
        }
    }
    kare
}

/// where a stream leaves the mountains it drops what it carries: a flat cone before the valley's mouth
fn faecher(f: &mut Feld, d: &Abfluss, fest: &[bool], salz: u32) {
    let nx = f.nx;
    // (some steps down from a node)
    let hinunter = |mut k: usize, n: usize| { for _ in 0..n { k = d.hinab[k] as usize; } k };
    let mut da: Vec<P> = Vec::new();
    let mut kegel: Vec<(P, P, f32, f32, f32)> = Vec::new();
    for &k in d.folge.iter().rev() {
        let k = k as usize;
        let km2 = d.flaeche[k] * 1.0e-6;
        if !(1.2..45.0).contains(&km2) || fest[k] {
            continue;
        }
        let (m, u) = (hinunter(k, 9), hinunter(k, 24));
        if fest[u] || m == u {
            continue;
        }
        let (a, b, c) = (f.ort(k), f.ort(m), f.ort(u));
        let (steil, flach) = ((f.v[k] - f.v[m]) / weit(a, b).max(50.0), (f.v[m] - f.v[u]) / weit(b, c).max(50.0));
        if steil < 0.028 || flach > 0.42 * steil || flach > 0.022 || vom_platz(b.0, b.1) < 7000.0 {
            continue;
        }
        let r = (520.0 * sqrt(sqrt(km2)) * (0.8 + 0.5 * rand01(k as i32, 3, salz))).min(1900.0);
        if da.iter().any(|q| weit(*q, b) < 1.1 * r) {
            continue;
        }
        da.push(b);
        let l = weit(b, c).max(1.0);
        kegel.push((b, ((c.0 - b.0) / l, (c.1 - b.1) / l), r, f.v[m], (0.30 * steil).clamp(0.010, 0.030) * r));
    }
    for (p, hin, r, y, hoch) in kegel {
        let q = (r / f.schritt) as i32 + 1;
        let k = f.knoten(p.0, p.1);
        let (i0, j0) = ((k % nx) as i32, (k / nx) as i32);
        for b in (j0 - q).max(0)..=(j0 + q).min(f.nz as i32 - 1) {
            for a in (i0 - q).max(0)..=(i0 + q).min(nx as i32 - 1) {
                let k = b as usize * nx + a as usize;
                let (x, z) = (f.x(a as usize) - p.0, f.z(b as usize) - p.1);
                let e = sqrt_fast(x * x + z * z);
                let c = (x * hin.0 + z * hin.1) / e.max(1.0);
                let t = e / r * (1.0 + 0.16 * grad((x + p.0) / 420.0, (z + p.1) / 420.0, salz ^ 0x4F));
                if t < 1.0 && (c > 0.05 || e < 120.0) && !fest[k] {
                    let ziel = y + hoch * (1.0 - t) * (1.0 - 0.35 * t) * smooth(0.0, 0.3, c.max(1.0 - e / 120.0)) - 0.012 * e * 0.5;
                    f.v[k] = f.v[k].max(ziel);
                }
            }
        }
    }
}

/// (public to the tool) how fine the field is
pub const FEIN_M: f32 = 25.0;

pub fn formen(plan: &Plan, fluesse: Vec<Fluss>, werk: &Werk, melde: &dyn Fn(f32)) -> Roh {
    let salz = plan.salz;
    let mut zeiten = Vec::new();
    let mut t0 = (werk.uhr)();
    let mut fertig = |was: &'static str| {
        let t = (werk.uhr)();
        zeiten.push((was, t - t0));
        t0 = t;
    };
    let raster = Raster::neu(plan, werk);
    fertig("Raster");
    melde(0.05);
    // ---- water leaves over the rim too
    let mut muender: Vec<[f32; 3]> = Vec::new();
    let mut nr = 0;
    let mut am = |x: f32, z: f32| {
        nr += 1;
        let (x, z) = if x < X0 || x > X1 { (x, z + 5000.0 * rand01(nr, 1, salz)) } else { (x + 5000.0 * rand01(nr, 1, salz), z) };
        let s = plan.stelle(x, z);
        if fluesse.iter().all(|f| f.leit.iter().step_by(4).all(|&p| weit(p, (x, z)) > 4000.0)) && plan.kueste(x, z) > 3000.0 {
            muender.push([x, z, s.h + 0.10 * s.hebt - 5.0 - 4.0 * rand01(nr, 2, salz)]);
        }
    };
    let mut x = X0;
    while x < X1 {
        am(x, Z0 - RAND);
        am(x, Z1 + RAND);
        x += 8000.0;
    }
    let mut z = Z0;
    while z < Z1 {
        am(X0 - RAND, z);
        am(X1 + RAND, z);
        z += 8000.0;
    }
    let gegeben = Fest { fluesse: &fluesse, muender, meer: plan.meer.map(|m| (m.y, &raster)) };
    // ---- the grids: large valleys before small ones: (step, passes, time per pass, roughness before the passes, creep per pass m2)
    let stufen: [(f32, u32, f32, f32, f32); 4] = [(200.0, 46, 0.0170, 0.0, 700.0), (100.0, 17, 0.0115, 6.0, 210.0), (50.0, 8, 0.0070, 3.0, 55.0), (FEIN_M, 4, 0.0045, 1.2, 11.0)];
    const KRAFT: f32 = 4.4;
    let ganz: f32 = stufen.iter().map(|s| s.1 as f32 / (s.0 * s.0)).sum();
    let mut getan = 0.0;
    let mut f = Feld::neu(stufen[0].0);
    let mut kare = Vec::new();
    // (the plan as the coarsest grid saw it)
    let mut grob = Feld::neu(stufen[0].0);
    for (nr, &(schritt, runden, dt, rau, kriech)) in stufen.iter().enumerate() {
        let alt = core::mem::replace(&mut f, Feld::neu(schritt));
        let nx = f.nx;
        // (the old surface leans towards the great rivers, softer land more than hard)
        let am_fluss = if nr == 0 { talnaehe(&f, &fluesse) } else { Vec::new() };
        if nr == 0 {
            let g = &grob;
            grob.v = werk.alle(g.nz, &|j| (0..g.nx).map(|i| raster.an(g.x(i), g.z(j)).h).collect::<Vec<f32>>()).concat();
        }
        let (g, grob) = (&f, &grob);
        // (what rises, how soft it is, how steep it stays, the height to begin with)
        let zeilen = werk.alle(f.nz, &|j| {
            let z = g.z(j);
            let mut o: [Vec<f32>; 5] = core::array::from_fn(|_| Vec::with_capacity(nx));
            for i in 0..nx {
                let x = g.x(i);
                let s = if schritt < 60.0 && schritt > 30.0 { plan.stelle(x, z) } else { raster.an(x, z) };
                let mut h = if nr == 0 { hang(&am_fluss, j * nx + i, &s, x, z, salz) + (1.0 + 0.06 * s.h.clamp(0.0, 260.0) + 0.05 * s.hebt.min(200.0) + 0.16 * s.berg * (s.h + s.hebt).clamp(0.0, 1000.0)) * (1.0 - s.moor) * fbm(x / 5200.0, z / 5200.0, salz ^ 0x32, 5) * smooth(0.0, 0.02, s.steil - 0.03) } else {
                    // (the coarser grid had eight directions: bent a little they are nobody's)
                    let (a, w) = ([0.0, 150.0, 60.0, 22.0][nr], [1.0, 1700.0, 640.0, 230.0][nr]);
                    alt.spline(x + a * (grad(x / w, z / w, salz ^ 0x36) + 0.5 * grad(x / (0.4 * w), z / (0.4 * w), salz ^ 0x37)), z + a * (grad(x / w, z / w, salz ^ 0x38) + 0.5 * grad(x / (0.4 * w), z / (0.4 * w), salz ^ 0x39)))
                };
                if nr > 0 {
                    h += rau * (0.05 + (4.0 * s.steil).min(1.2)) * fbm(x / (4.5 * schritt), z / (4.5 * schritt), salz ^ 0x31 ^ nr as u32, 3);
                }
                let mut s = s;
                if nr == 2 {
                    // (edges and clefts in hard rock are finer than the coarse grid: they come back here)
                    let hart = smooth(-1.7, -2.5, s.weich);
                    if hart > 0.0 {
                        h += hart * (s.h - grob.spline(x, z));
                    }
                }
                if nr >= 2 {
                    for k in &plan.kegel {
                        if (x - k[0]).abs() < k[2] * 1.4 && (z - k[1]).abs() < k[2] * 1.4 {
                            let mehr = kegel(k, x, z, salz);
                            if mehr > 0.5 {
                                h += if nr == 2 { mehr } else { 0.0 };
                                (s.steil, s.weich) = (s.steil.max(0.75), s.weich.min(-1.2));
                            }
                        }
                    }
                }
                o[0].push(h);
                o[1].push(s.hebt * dt);
                o[2].push(KRAFT * dt * exp(s.weich + (0.30 + 0.4 * s.berg) * fbm(x / 2600.0, z / 2600.0, salz ^ 0x34, 3)));
                o[3].push(s.steil);
                // (hard rock hardly creeps)
                o[4].push(exp(1.1 * (s.weich + 0.9)).clamp(0.03, 1.0));
            }
            o
        });
        let mut sp: [Vec<f32>; 5] = Default::default();
        for (n, s) in sp.iter_mut().enumerate() {
            s.reserve(nx * f.nz);
            for z in &zeilen {
                s.extend_from_slice(&z[n]);
            }
        }
        drop(zeilen);
        let [h, hebt, weich, steil, kriecht] = sp;
        f.v = h;
        let fest = gegeben.heften(&mut f);
        for r in 0..runden {
            let d = abfluss(&mut f, &fest, Some(salz ^ (r * 31 + nr as u32 * 977)), 0.00002, salz, werk);
            for &k in &d.folge {
                let k = k as usize;
                let t = d.hinab[k] as usize;
                if t == k {
                    continue;
                }
                let quer = k % nx != t % nx && k / nx != t / nx;
                let len = if quer { schritt * SQRT_2 } else { schritt };
                let p = weich[k] * sqrt_fast(d.flaeche[k]) / len;
                let h = (f.v[k] + hebt[k] + p * f.v[t]) / (1.0 + p);
                f.v[k] = h.min(f.v[t] + steil[k] * len);
            }
            if nr == 1 && r + 1 == runden && raster.v.iter().any(|s| s.eis > 0.4) {
                kare = troege(&mut f, &d, &raster);
            }
            if nr == 2 && r + 1 == runden {
                faecher(&mut f, &d, &fest, salz);
            }
            kriechen(&mut f, &fest, kriech, &kriecht, werk);
            getan += 1.0 / (schritt * schritt) / ganz;
            melde(0.05 + 0.70 * getan.min(1.0));
        }
        fertig(["200 m", "100 m", "50 m", "25 m"][nr]);
    }
    // ---- what ice, wind, water and men's need did after that
    let mut stellen: Vec<P> = Vec::new();
    let mut deren: Vec<(u16, u32)> = Vec::new();
    for (n, s) in fluesse.iter().enumerate() {
        for i in 0..s.punkte.len() {
            let (a, b) = (s.punkte[i], s.punkte[(i + 1).min(s.punkte.len() - 1)]);
            let teile = (weit(a, b) / 40.0) as usize + 1;
            for t in 0..teile {
                let t = t as f32 / teile as f32;
                stellen.push((misch(a.0, b.0, t), misch(a.1, b.1, t)));
                deren.push((n as u16, i as u32));
            }
        }
    }
    let nah = if stellen.is_empty() { vec![u32::MAX; f.v.len()] } else { naechste(&f, &stellen) };
    fertig("Nähe");
    let nx = f.nx;
    let g = &f;
    // (a base lies as high as its land does in the mean, never in a flood plain)
    let stuetzen: Vec<(P, f32)> = plan.stuetzen.iter().map(|&p| {
        let mut v: Vec<f32> = Vec::new();
        for b in -6..=6 {
            for a in -6..=6 {
                v.push(g.spline(p.0 + 140.0 * a as f32, p.1 + 140.0 * b as f32));
            }
        }
        v.sort_unstable_by(f32::total_cmp);
        let k = nah[g.knoten(p.0, p.1)];
        let fluss = if k == u32::MAX { f32::MIN } else { let (n, i) = deren[k as usize]; if weit(stellen[k as usize], p) < 3500.0 { fluesse[n as usize].spiegel[i as usize] + 3.0 } else { f32::MIN } };
        (p, (0.5 * v[v.len() * 6 / 10] + 0.5 * v[v.len() / 2]).max(fluss).max(plan.meer.map_or(f32::MIN, |m| m.y + 3.5)))
    }).collect();
    // (how each river bends, at every point: -1 .. 1, > 0 to the right)
    let boegen: Vec<Vec<f32>> = fluesse.iter().map(|s| {
        let n = s.punkte.len();
        (0..n).map(|i| {
            let ds = weit(s.punkte[i], s.punkte[(i + 1).min(n - 1)]).max(4.0);
            let m = ((5.0 * s.halb[i] + 40.0) / ds) as usize + 1;
            let (a, b, c) = (s.punkte[i.saturating_sub(m)], s.punkte[i], s.punkte[(i + m).min(n - 1)]);
            let (u, v) = ((b.0 - a.0, b.1 - a.1), (c.0 - b.0, c.1 - b.1));
            let l = sqrt_fast((u.0 * u.0 + u.1 * u.1) * (v.0 * v.0 + v.1 * v.1)).max(1.0);
            (1.5 * (u.0 * v.1 - u.1 * v.0) / l).clamp(-1.0, 1.0)
        }).collect()
    }).collect();
    // (each lake's level: that of the lower half of its shore)
    let mut seeorte: Vec<(core::ops::Range<usize>, f32)> = Vec::new();
    let mut i = 0;
    while i < plan.mulden.len() {
        let bis = (i..plan.mulden.len()).find(|&k| plan.mulden[k].gruppe != plan.mulden[i].gruppe).unwrap_or(plan.mulden.len());
        let mut v: Vec<f32> = Vec::new();
        for m in plan.mulden[i..bis].iter().filter(|m| m.tief > 0.0) {
            for q in 0..24 {
                let (s, c) = crate::noise::sin_cos(q as f32 * core::f32::consts::TAU / 24.0);
                let (u, w) = (1.12 * m.l * c, 1.12 * m.b * s);
                let p = (m.x + m.hin.0 * u - m.hin.1 * w, m.z + m.hin.1 * u + m.hin.0 * w);
                if plan.mulden[i..bis].iter().all(|n| n.tief < 0.0 || n.q(p.0, p.1) > 1.0) {
                    v.push(g.spline(p.0, p.1));
                }
            }
        }
        v.sort_unstable_by(f32::total_cmp);
        if !v.is_empty() {
            seeorte.push((i..bis, v[v.len() * 3 / 10]));
        }
        i = bis;
    }
    f.v = werk.alle(f.nz, &|j| {
        let z = g.z(j);
        (0..nx).map(|i| {
            let x = g.x(i);
            let k = j * nx + i;
            let s = raster.an(x, z);
            let mut h = g.v[k];
            // (the sea's floor as the plan has it)
            if let Some(m) = plan.meer {
                if s.h < m.y - 0.3 {
                    h = s.h + 0.35 * grad(x / 420.0, z / 420.0, salz ^ 0x47);
                }
            }
            if s.kuppig > 0.2 {
                h += s.kuppig * (1.15 * grad(x / 1900.0, z / 1900.0, salz ^ 0x40) + 1.0 * grad(x / 860.0, z / 860.0, salz ^ 0x41) + 0.36 * grad(x / 370.0, z / 370.0, salz ^ 0x42) + 0.16 * grad(x / 150.0, z / 150.0, salz ^ 0x43));
            }
            if s.duene > 0.2 {
                h += s.duene * duenen(x, z, salz);
            }
            if s.moor > 0.3 {
                h += 0.35 * grad(x / 140.0, z / 140.0, salz ^ 0x44) * s.moor;
            }
            if s.karst > 0.3 {
                h -= dolinen(x, z, salz) * smooth(0.3, 0.7, s.karst);
            }
            // (a lake lies in its land: up to its shore the ground takes to one level, a bar of till where it would run out)
            for (gruppe, y) in &seeorte {
                let mut am = f32::MAX;
                let mut tief = 0.0;
                for m in &plan.mulden[gruppe.clone()] {
                    let r = 1.6 * m.l + 900.0;
                    if (x - m.x).abs() > r || (z - m.z).abs() > r {
                        continue;
                    }
                    let q = m.q(x, z);
                    tief += 1.2 * m.tief * (1.0 - smooth(0.25, 1.05, q));
                    if m.tief > 0.0 {
                        am = am.min((q - 1.0) * m.b);
                    }
                }
                if am < 800.0 {
                    let w = 1.0 - smooth(60.0, 800.0, am);
                    h = misch(h, y + 1.0 + 0.5 * grad(x / 260.0, z / 260.0, salz ^ 0x4F) + 0.004 * am.max(0.0), w) - tief;
                }
            }
            for m in &plan.maare {
                let (dx, dz) = (x - m[0], z - m[1]);
                if dx.abs() < 2.0 * m[2] && dz.abs() < 2.0 * m[2] {
                    let q = sqrt_fast(dx * dx + dz * dz) / m[2] * (1.0 + 0.10 * grad(x / m[2], z / m[2], salz ^ 0x48));
                    h += 0.16 * m[3] * exp(-(q - 1.15) * (q - 1.15) * 16.0) - m[3] * (1.0 - smooth(0.45, 1.05, q));
                }
            }
            for (p, r) in &kare {
                let (dx, dz) = (x - p.0, z - p.1);
                if dx.abs() < 1.5 * r && dz.abs() < 1.5 * r {
                    let q = sqrt_fast(dx * dx + dz * dz) / r * (1.0 + 0.25 * grad(x / r, z / r, salz ^ 0x49));
                    h -= 0.13 * r * (1.0 - smooth(0.4, 1.0, q));
                }
            }
            // ---- the rivers' plains: nearly level, a slope at their edge, old terraces beyond
            if nah[k] != u32::MAX {
                let (n, i) = deren[nah[k] as usize];
                let (s2, i) = (&fluesse[n as usize], i as usize);
                let d = weit(stellen[nah[k] as usize], (x, z));
                let u = s2.an[i];
                let aue = { let q = (u as usize).min(s2.leit_aue.len() - 1); misch(s2.leit_aue[q], s2.leit_aue[(q + 1).min(s2.leit_aue.len() - 1)], u - q as f32) };
                let rand = (aue * (1.0 + 0.35 * grad(x / 1700.0, z / 1700.0, salz ^ 0x45) + 0.12 * grad(x / 500.0, z / 500.0, salz ^ 0x46))).max(1.6 * s2.halb[i] + 14.0);
                if d < 4.2 * rand {
                    let vorher = h;
                    let halb = s2.halb[i];
                    let y = s2.spiegel[i];
                    // (a little higher away from the river: what runs into the plain finds to it)
                    let boden = y + 1.25 + 0.012 * halb.min(60.0) + 0.0016 * (d - halb).max(0.0) + 0.55 * grad(x / 1100.0, z / 1100.0, salz ^ 0x4E) * smooth(halb + 40.0, halb + 400.0, d) + 0.24 * grad(x / 210.0, z / 210.0, salz ^ 0x4B) * smooth(halb, halb + 60.0, d);
                    if h > boden {
                        let t = (h - boden) / 9.0;
                        if t < 3.6 {
                            let stufe = 9.0 * (floor_i(t) as f32 + smooth(0.22, 0.80, t - floor_i(t) as f32));
                            let w = 0.75 * smooth(4.2 * rand, 2.6 * rand, d) * (1.0 - smooth(2.6, 3.6, t)) * (1.0 - s.berg);
                            h = misch(h, boden + stufe, w);
                        }
                    }
                    // (outside a bend the river has cut into its valley's side, that stands steep over it; inside a long gentle slope)
                    let (a, b) = (s2.punkte[i.saturating_sub(1)], s2.punkte[(i + 1).min(s2.punkte.len() - 1)]);
                    let rechts = (b.0 - a.0) * (z - s2.punkte[i].1) - (b.1 - a.1) * (x - s2.punkte[i].0) > 0.0;
                    let aussen = boegen[n as usize][i] * if rechts { -1.0 } else { 1.0 } * smooth(halb, halb + 60.0, d);
                    let nah = rand * misch(0.86, if aussen > 0.0 { 0.50 } else { 0.95 }, aussen.abs());
                    let g = smooth(nah.max(halb + 12.0), nah.max(halb + 12.0) + rand * misch(0.69, if aussen > 0.0 { 0.26 } else { 1.5 }, aussen.abs()) + 18.0, d);
                    // (never lower than its water beside the river)
                    let tief = misch(boden, h.min(boden), smooth(1.2 * rand, 3.0 * rand, d));
                    h = tief + (h.max(tief) - tief) * g;
                    // (out at sea its plain ends: what it brought makes the shore bulge there, no more)
                    if plan.meer.is_some() {
                        let k = plan.kueste(x, z);
                        if k < 0.0 {
                            let weit = (0.45 * rand).clamp(250.0, 1300.0) * (1.0 + 0.7 * grad(x / 900.0, z / 900.0, salz ^ 0x5F)) * (1.0 - smooth(0.2 * rand, 1.3 * rand, d));
                            h = misch(vorher, h, smooth(-weit - 200.0, -weit, k));
                        }
                    }
                }
            }
            // ---- the airfields' ground
            let d = vom_platz(x, z);
            if d < 6600.0 {
                let w = 1.0 - smooth(3500.0, 4900.0 + 900.0 * grad(x / 1500.0, z / 1500.0, salz ^ 0x4C), d);
                h += (EBEN_Y - h) * w;
            }
            for (p, y) in &stuetzen {
                let d = weit(*p, (x, z));
                if d < 6200.0 {
                    // (higher land comes down to it over some kilometres, here a slope, there a valley: it lies in no pit)
                    let hoch = (24.0 * (h - *y).max(0.0)).min(2700.0) * (1.0 + 0.55 * grad(x / 2300.0, z / 2300.0, salz ^ 0x5D) + 0.25 * grad(x / 800.0, z / 800.0, salz ^ 0x5E));
                    let w = 1.0 - smooth(STUETZE[0] + 40.0, STUETZE[1] + 750.0 + 650.0 * (0.5 + grad(x / 900.0, z / 900.0, salz ^ 0x4D)) + hoch, d);
                    h += (*y - h) * w;
                }
            }
            h
        }).collect::<Vec<f32>>()
    }).concat();
    naht(&mut f, &nah, &deren);
    drop(nah);
    fertig("Formen");
    melde(0.85);
    // ---- the last way of the water: hollows stay where they may
    let mut g = f.clone();
    let mut fest = gegeben.heften(&mut g);
    // (the water goes round the airfields: for its ways they lie a little higher)
    for (k, v) in g.v.iter_mut().enumerate() {
        let (x, z) = ((k % nx) as f32 * f.schritt + X0 - RAND, (k / nx) as f32 * f.schritt + Z0 - RAND);
        if !fest[k] && (x.abs() < 4000.0 || x > 84_000.0) && z.abs() < 4000.0 {
            *v += 20.0 * (1.0 - smooth(2300.0, 3300.0, vom_platz(x, z)));
        }
        if !fest[k] && (x.abs() < 5000.0 || x > 83_000.0) {
            for (p, _) in &stuetzen {
                *v += 9.0 * (1.0 - smooth(STUETZE[0] - 60.0, STUETZE[1], weit(*p, (x, z))));
            }
        }
    }
    let d = abfluss(&mut g, &fest, None, 0.000004, salz, werk);
    let (seen, see_an) = hohl(&mut f, &g, &fest, &raster, plan);
    for (k, s) in see_an.iter().enumerate() {
        fest[k] = fest[k] && *s == 0;
    }
    fertig("Seen");
    melde(1.0);
    let aue = auen(&raster, &fluesse);
    Roh { stuetzen, zeiten, aue, feld: f, fluesse, hinab: d.hinab, flaeche: d.flaeche, folge: d.folge, fest, raster, seen, see_an }
}

/// where the land of one river borders on that of another their plains do not fit: a strip there is made smooth
fn naht(f: &mut Feld, nah: &[u32], deren: &[(u16, u32)]) {
    let (nx, nz) = (f.nx, f.nz);
    // (within a loop of one river two far parts of it can be equally near)
    let anders = |a: usize, b: usize| {
        if nah[a] == nah[b] || nah[a] == u32::MAX || nah[b] == u32::MAX {
            return false;
        }
        let (a, b) = (deren[nah[a] as usize], deren[nah[b] as usize]);
        a.0 != b.0 || a.1.abs_diff(b.1) > 12
    };
    let mut stufe: Vec<u32> = Vec::new();
    for j in 8..nz - 8 {
        for i in 8..nx - 8 {
            let k = j * nx + i;
            for q in [k + 1, k + nx] {
                if anders(k, q) && (f.v[k] - f.v[q]).abs() > 0.10 {
                    stufe.push(k as u32);
                }
            }
        }
    }
    let mut liste: Vec<u32> = Vec::new();
    for &k in &stufe {
        for b in 0..13 {
            for a in 0..13 {
                liste.push((k as usize + (b * nx + a) - 6 * nx - 6) as u32);
            }
        }
    }
    liste.sort_unstable();
    liste.dedup();
    liste.retain(|&k| (k as usize) > nx && (k as usize) < nx * (nz - 1) - 1);
    let mut neu = vec![0.0f32; liste.len()];
    for _ in 0..24 {
        for (n, &k) in neu.iter_mut().zip(&liste) {
            let k = k as usize;
            *n = 0.25 * (f.v[k - 1] + f.v[k + 1] + f.v[k - nx] + f.v[k + nx]);
        }
        for (n, &k) in neu.iter().zip(&liste) {
            f.v[k as usize] = *n;
        }
    }
}

/// how much every place of the raster belongs to a great river's flood plain
fn auen(r: &Raster, fluesse: &[Fluss]) -> Vec<f32> {
    let mut aue = vec![0.0f32; r.nx * r.nz];
    for s in fluesse.iter().filter(|s| !s.kanal) {
        for (i, p) in s.leit.iter().enumerate() {
            let w = 1.15 * s.leit_aue[i];
            let q = (w / RASTER_M) as i32 + 1;
            let k = r.nr(p.0, p.1);
            let (i0, j0) = ((k % r.nx) as i32, (k / r.nx) as i32);
            for b in (j0 - q).max(0)..=(j0 + q).min(r.nz as i32 - 1) {
                for a in (i0 - q).max(0)..=(i0 + q).min(r.nx as i32 - 1) {
                    let d = weit((a as f32 * RASTER_M + X0 - RAND, b as f32 * RASTER_M + Z0 - RAND), *p);
                    let k = b as usize * r.nx + a as usize;
                    aue[k] = aue[k].max(1.0 - smooth(0.7 * w, w, d));
                }
            }
        }
    }
    aue
}

/// dunes, their steep side away from the wind (it blows from the west)
fn duenen(x: f32, z: f32, salz: u32) -> f32 {
    let (u, v) = (x + 90.0 * grad(x / 700.0, z / 700.0, salz ^ 0x81), z + 160.0 * grad(x / 900.0, z / 900.0, salz ^ 0x82));
    let a = 1.0 - grad(u / 420.0, v / 640.0, salz ^ 0x83).abs() * 1.9;
    let b = 1.0 - grad(u / 210.0, v / 330.0, salz ^ 0x84).abs() * 2.0;
    0.75 * a.max(0.0) * a.max(0.0) + 0.35 * b.max(0.0) - 0.25
}

/// sinks in limestone (m deep)
fn dolinen(x: f32, z: f32, salz: u32) -> f32 {
    const JE: f32 = 620.0;
    let (i, j) = (floor_i(x / JE), floor_i(z / JE));
    let mut t = 0.0f32;
    for b in j - 1..=j + 1 {
        for a in i - 1..=i + 1 {
            if rand01(a, b, salz ^ 0x91) > 0.55 {
                continue;
            }
            let (px, pz) = ((a as f32 + 0.15 + 0.7 * rand01(a, b, salz ^ 0x92)) * JE, (b as f32 + 0.15 + 0.7 * rand01(a, b, salz ^ 0x93)) * JE);
            let r = 45.0 + 130.0 * rand01(a, b, salz ^ 0x94) * rand01(a, b, salz ^ 0x95);
            let q = sqrt_fast((x - px) * (x - px) + (z - pz) * (z - pz)) / r;
            if q < 1.0 {
                t = t.max(0.11 * r * (1.0 - q * q) * (1.0 - q * q) + 1.5 * (1.0 - q));
            }
        }
    }
    t
}

/// which hollows are lakes, which stay dry, which are filled.  `g`: the land with all of them full
fn hohl(f: &mut Feld, g: &Feld, fest: &[bool], raster: &Raster, plan: &Plan) -> (Vec<Rohsee>, Vec<u16>) {
    let n = f.v.len();
    let (nx, nz) = (f.nx as i32, f.nz as i32);
    let mut an = vec![0u16; n];
    let mut seen: Vec<Rohsee> = Vec::new();
    let je = f.schritt * f.schritt;
    // ---- the sea first: everything low that hangs together with the region's edge
    let mut stapel: Vec<u32> = Vec::new();
    if let Some(m) = plan.meer {
        let j = if m.seite < 0.0 { 0 } else { nz - 1 };
        seen.push(Rohsee { y: m.y, m2: 0.0, ort: (44_000.0, m.seite * (Z1 + RAND - 1500.0)), tief: 9.0, art: Seeart::Meer, kasten: [0, 0, f.nx - 1, f.nz - 1], wall: None });
        for i in 0..nx {
            let k = (j * nx + i) as usize;
            if f.v[k] < m.y {
                an[k] = 1;
                stapel.push(k as u32);
            }
        }
        while let Some(k) = stapel.pop() {
            seen[0].m2 += je;
            let (x, z) = (k as i32 % nx, k as i32 / nx);
            for (dx, dz, _) in &NACHBARN[..4] {
                let (a, b) = (x + dx, z + dz);
                if a < 0 || b < 0 || a >= nx || b >= nz {
                    continue;
                }
                let q = (b * nx + a) as usize;
                if an[q] == 0 && f.v[q] < m.y {
                    an[q] = 1;
                    stapel.push(q as u32);
                }
            }
        }
    }
    // (the airfields were lifted for the water's ways only)
    let mut gesehen: Vec<bool> = (0..n).map(|k| { let (x, z) = f.ort(k); z.abs() < 3500.0 && vom_platz(x, z) < 3500.0 || plan.stuetzen.iter().any(|&p| (x - p.0).abs() < 1600.0 && weit(p, (x, z)) < 1600.0) }).collect();
    let mut teil: Vec<u32> = Vec::new();
    for k0 in 0..n {
        if gesehen[k0] || fest[k0] || an[k0] != 0 || g.v[k0] - f.v[k0] < 0.3 {
            continue;
        }
        teil.clear();
        teil.push(k0 as u32);
        gesehen[k0] = true;
        let mut i = 0;
        let (mut rand, mut tiefst) = (f32::MAX, (f32::MAX, k0));
        while i < teil.len() {
            let k = teil[i] as usize;
            i += 1;
            rand = rand.min(g.v[k]);
            if f.v[k] < tiefst.0 {
                tiefst = (f.v[k], k);
            }
            let (x, z) = (k as i32 % nx, k as i32 / nx);
            for (dx, dz, _) in NACHBARN {
                let (a, b) = (x + dx, z + dz);
                if a < 0 || b < 0 || a >= nx || b >= nz {
                    continue;
                }
                let q = (b * nx + a) as usize;
                if !gesehen[q] && !fest[q] && an[q] == 0 && g.v[q] - f.v[q] >= 0.3 {
                    gesehen[q] = true;
                    teil.push(q as u32);
                }
            }
        }
        let (x, z) = f.ort(tiefst.1);
        let tief = rand - tiefst.0;
        let m2 = teil.len() as f32 * je;
        let s = raster.v[raster.nr(x, z)];
        // (limestone: it seeps away)
        if s.karst > 0.35 && m2 < 1.5e6 {
            continue;
        }
        let maar = plan.maare.iter().any(|m| weit((m[0], m[1]), (x, z)) < m[2]);
        // (a lake is where the plan dug for one: every hollow full of water would make a land of puddles; the others are wet meadows)
        let geplant = maar || plan.mulden.iter().any(|m| m.tief > 0.0 && weit((m.x, m.z), (x, z)) < 0.8 * m.l);
        let kar = s.eis > 0.4 && tief > 6.0 && m2 > 24_000.0;
        let am_rand = teil.iter().any(|&k| { let (a, b) = (k as i32 % nx, k as i32 / nx); a < 2 || b < 2 || a > nx - 3 || b > nz - 3 });
        let gut = m2 > 20_000.0 && tief > 1.2 && (geplant || kar) && !am_rand && vom_platz(x, z) > 5200.0 && !crate::jenseits(x) && seen.len() < 60_000 && m2 < 1.2e8;
        // (an outlet has cut itself in)
        let y = rand - (0.22 * tief).min(2.2) * rand01(k0 as i32, 78, plan.salz) - 0.05;
        if !gut {
            for &k in &teil {
                f.v[k as usize] = g.v[k as usize];
            }
            continue;
        }
        let nr = seen.len() as u16 + 1;
        let mut nass = 0;
        let mut kasten = [usize::MAX, usize::MAX, 0, 0];
        for &k in &teil {
            if f.v[k as usize] < y {
                an[k as usize] = nr;
                nass += 1;
                let (i, j) = (k as usize % f.nx, k as usize / f.nx);
                kasten = [kasten[0].min(i), kasten[1].min(j), kasten[2].max(i), kasten[3].max(j)];
            }
        }
        if (nass as f32) * je < 7000.0 {
            for &k in &teil {
                an[k as usize] = 0;
                f.v[k as usize] = g.v[k as usize];
            }
            continue;
        }
        let art = if maar { Seeart::Maar } else if s.eis > 0.4 && y > 500.0 { Seeart::Bergsee } else if s.moor > 0.4 { Seeart::Moorsee } else { Seeart::See };
        seen.push(Rohsee { y, m2: nass as f32 * je, ort: (x, z), tief: y - tiefst.0, art, kasten, wall: None });
    }
    (seen, an)
}

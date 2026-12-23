//! The ground a place stands on, asked once: heights, how far the water is, what can be built on.

use super::geo::*;
use super::Auftrag;
use crate::noise::floor_i;
use crate::typen::P;
use alloc::vec::Vec;

pub struct Boden<'a> {
    pub a: &'a Auftrag<'a>,
    pub r: f32,
    pub je: f32,
    pub n: i32,
    h: Vec<f32>,
    w: Vec<f32>,
    f: Vec<bool>,
}

impl<'a> Boden<'a> {
    pub fn neu(a: &'a Auftrag<'a>, r: f32, je: f32) -> Boden<'a> {
        let n = (2.0 * r / je) as i32 + 2;
        let z = (n * n) as usize;
        let mut b = Boden { a, r, je, n, h: Vec::with_capacity(z), w: Vec::with_capacity(z), f: Vec::with_capacity(z) };
        for k in 0..n {
            for i in 0..n {
                let (x, z) = (i as f32 * je - r, k as f32 * je - r);
                b.h.push((a.hoehe)(x, z));
                b.w.push((a.wasser)(x, z));
                b.f.push((a.frei)(x, z));
            }
        }
        b
    }

    pub fn ort(&self, i: i32, k: i32) -> P {
        (i as f32 * self.je - self.r, k as f32 * self.je - self.r)
    }

    pub fn nr(&self, p: P) -> (i32, i32) {
        (floor_i((p.0 + self.r) / self.je + 0.5).clamp(0, self.n - 1), floor_i((p.1 + self.r) / self.je + 0.5).clamp(0, self.n - 1))
    }

    fn weich(&self, v: &[f32], p: P) -> f32 {
        let (x, z) = ((p.0 + self.r) / self.je, (p.1 + self.r) / self.je);
        let (i, k) = (floor_i(x).clamp(0, self.n - 2), floor_i(z).clamp(0, self.n - 2));
        let (u, w) = ((x - i as f32).clamp(0.0, 1.0), (z - k as f32).clamp(0.0, 1.0));
        let a = (k * self.n + i) as usize;
        let n = self.n as usize;
        let (o, q) = (v[a] + (v[a + 1] - v[a]) * u, v[a + n] + (v[a + n + 1] - v[a + n]) * u);
        o + (q - o) * w
    }

    pub fn hoehe(&self, p: P) -> f32 {
        self.weich(&self.h, p)
    }

    /// uphill, how steep
    pub fn gefaelle(&self, p: P) -> P {
        let d = 1.5 * self.je;
        ((self.hoehe((p.0 + d, p.1)) - self.hoehe((p.0 - d, p.1))) / (2.0 * d), (self.hoehe((p.0, p.1 + d)) - self.hoehe((p.0, p.1 - d))) / (2.0 * d))
    }

    /// how far the water is (< 0: in it)
    pub fn wasser(&self, p: P) -> f32 {
        self.weich(&self.w, p)
    }

    fn k(&self, i: i32, k: i32) -> usize {
        (k.clamp(0, self.n - 1) * self.n + i.clamp(0, self.n - 1)) as usize
    }

    pub fn wasser_nr(&self, i: i32, k: i32) -> f32 {
        self.w[self.k(i, k)]
    }

    pub fn frei_nr(&self, i: i32, k: i32) -> bool {
        self.f[self.k(i, k)]
    }

    pub fn hoehe_nr(&self, i: i32, k: i32) -> f32 {
        self.h[self.k(i, k)]
    }

    pub fn frei(&self, p: P) -> bool {
        let (i, k) = self.nr(p);
        self.f[self.k(i, k)]
    }

    /// asked again exactly
    pub fn genau(&self, p: P) -> bool {
        (self.a.frei)(p.0, p.1)
    }

    /// how much of a polygon can be built on (0 .. 1), looked at every `je` m
    pub fn anteil(&self, p: &[P], je: f32) -> f32 {
        let (mut x0, mut z0, mut x1, mut z1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for q in p {
            (x0, z0, x1, z1) = (x0.min(q.0), z0.min(q.1), x1.max(q.0), z1.max(q.1));
        }
        let (mut da, mut gut) = (0u32, 0u32);
        let mut z = z0 + 0.5 * je;
        while z < z1 {
            let mut x = x0 + 0.5 * je;
            while x < x1 {
                if drin(p, (x, z)) {
                    da += 1;
                    gut += u32::from(self.frei((x, z)));
                }
                x += je;
            }
            z += je;
        }
        if da == 0 { f32::from(u8::from(self.frei(schwerpunkt(p)))) } else { gut as f32 / da as f32 }
    }

    /// lines along the shore, `ab` m from it on the land: closed ones end where they begin
    pub fn ufer(&self, ab: f32) -> Vec<Vec<P>> {
        let n = self.n;
        let v = |i: i32, k: i32| self.wasser_nr(i, k) - ab;
        type Kante = (i32, i32, bool);
        // (marching squares: from the edge of a cell where land becomes water, going round it, to one where it becomes land)
        let mut stuecke: Vec<(Kante, Kante)> = Vec::new();
        for k in 0..n - 1 {
            for i in 0..n - 1 {
                let e = [v(i, k), v(i + 1, k), v(i + 1, k + 1), v(i, k + 1)];
                let kanten = [(i, k, false), (i + 1, k, true), (i, k + 1, false), (i, k, true)];
                let mut ab_v = Vec::new();
                let mut an_v = Vec::new();
                for j in 0..4 {
                    match (e[j] <= 0.0, e[(j + 1) % 4] <= 0.0) {
                        (false, true) => ab_v.push(kanten[j]),
                        (true, false) => an_v.push(kanten[j]),
                        _ => {}
                    }
                }
                for (a, b) in ab_v.iter().zip(&an_v) {
                    stuecke.push((*a, *b));
                }
            }
        }
        let punkt = |e: Kante| {
            let (a, b) = ((e.0, e.1), if e.2 { (e.0, e.1 + 1) } else { (e.0 + 1, e.1) });
            let (x, y) = (v(a.0, a.1), v(b.0, b.1));
            let t = if (x - y).abs() > 1e-6 { (x / (x - y)).clamp(0.0, 1.0) } else { 0.5 };
            mi(self.ort(a.0, a.1), self.ort(b.0, b.1), t)
        };
        stuecke.sort_unstable();
        let mut getan = alloc::vec![false; stuecke.len()];
        let mut ziele: Vec<Kante> = stuecke.iter().map(|s| s.1).collect();
        ziele.sort_unstable();
        let mut out = Vec::new();
        for runde in 0..2 {
            for s in 0..stuecke.len() {
                // (first the open ones, whose beginning none leads to)
                if getan[s] || (runde == 0 && ziele.binary_search(&stuecke[s].0).is_ok()) {
                    continue;
                }
                let mut l = alloc::vec![punkt(stuecke[s].0)];
                let mut i = s;
                loop {
                    getan[i] = true;
                    l.push(punkt(stuecke[i].1));
                    match stuecke.binary_search_by(|q| q.0.cmp(&stuecke[i].1)) {
                        Ok(j) if !getan[j] => i = j,
                        _ => break,
                    }
                }
                out.push(l);
            }
        }
        out
    }
}

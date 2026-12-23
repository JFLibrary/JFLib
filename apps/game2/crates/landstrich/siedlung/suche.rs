//! Ways through a place before it has streets: over the ground as it lies, round water and slopes, into what is there already.

use super::boden::Boden;
use super::geo::*;
use crate::noise::{grad, sqrt_fast};
use crate::typen::P;
use alloc::collections::BinaryHeap;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Reverse;

pub struct Suche {
    n: i32,
    r: f32,
    je: f32,
    /// the squares lie askew, each place's otherwise: so no road runs due north for want of a reason
    u: P,
    h: Vec<f32>,
    /// what a metre costs there
    k: Vec<f32>,
    /// 1: a way lies here, 2: near one
    da: Vec<u8>,
}

const ZUEGE: [(i32, i32); 16] = [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, 1), (-1, -1), (1, -1), (2, 1), (1, 2), (-1, 2), (-2, 1), (-2, -1), (-1, -2), (1, -2), (2, -1)];

impl Suche {
    /// `gleise`: what is dear to cross
    pub fn neu(b: &Boden, r: f32, gleise: &[Vec<P>], salz: u32, unruhe: f32) -> Suche {
        let je = (r / 85.0).max(b.je).max(6.0);
        let n = (2.0 * r / je) as i32 + 1;
        let w = crate::noise::rand01(3, 7, salz) * 1.4;
        let mut s = Suche { n, r, je, u: richtung(w), h: Vec::new(), k: Vec::new(), da: vec![0; (n * n) as usize] };
        for z in 0..n {
            for x in 0..n {
                let p = s.ort(z * n + x);
                s.h.push(b.hoehe(p));
                let w = b.wasser(p);
                let mut k = 1.0 + unruhe * (0.5 + 0.5 * grad(p.0 / (9.0 * je), p.1 / (9.0 * je), salz));
                if w < 0.0 {
                    k += 5.0;
                } else if w < 18.0 {
                    k += 0.7;
                } else if !b.frei(p) {
                    k += 4.0;
                }
                s.k.push(k);
            }
        }
        for g in gleise {
            for q in gleichmaessig(g, 0.5 * je) {
                if laenge(q) < r {
                    let i = s.nr(q) as usize;
                    s.k[i] = s.k[i].max(5.5);
                }
            }
        }
        s
    }

    fn ort(&self, i: i32) -> P {
        let (x, z) = ((i % self.n) as f32 * self.je - self.r, (i / self.n) as f32 * self.je - self.r);
        (x * self.u.0 - z * self.u.1, x * self.u.1 + z * self.u.0)
    }

    fn nr(&self, p: P) -> i32 {
        let i = |v: f32| crate::noise::floor_i((v + self.r) / self.je + 0.5).clamp(0, self.n - 1);
        i(kreuz(self.u, p)) * self.n + i(skalar(self.u, p))
    }

    /// does a way run through p's square
    pub fn liegt(&self, p: P) -> bool {
        self.da[self.nr(p) as usize] == 1
    }

    /// nothing leads through here
    pub fn sperren(&mut self, p: &[P], kosten: f32) {
        for i in 0..self.n * self.n {
            if drin(p, self.ort(i)) {
                self.k[i as usize] += kosten;
            }
        }
    }

    /// broad ground of the railway: dear to cross
    pub fn streifen(&mut self, l: &[P], halb: [&[f32]; 2]) {
        for (i, w) in l.windows(2).enumerate() {
            let n = innen(einheit(minus(w[1], w[0])));
            for (h, s) in [(halb[0][i], 1.0f32), (halb[1][i], -1.0)] {
                let mut t = 0.0;
                while t < h + 6.0 {
                    let i = self.nr(hin(w[0], n, s * t)) as usize;
                    self.k[i] = self.k[i].max(6.0);
                    t += 0.5 * self.je;
                }
            }
        }
    }

    /// a way is here now
    pub fn merken(&mut self, l: &[P]) {
        for q in gleichmaessig(l, 0.5 * self.je) {
            if laenge(q) >= self.r {
                continue;
            }
            let i = self.nr(q);
            for dz in -2..=2 {
                for dx in -2..=2 {
                    let (x, z) = (i % self.n + dx, i / self.n + dz);
                    if x >= 0 && z >= 0 && x < self.n && z < self.n {
                        let d = &mut self.da[(z * self.n + x) as usize];
                        if *d == 0 {
                            *d = 2;
                        }
                    }
                }
            }
            self.da[i as usize] = 1;
        }
    }

    /// from p to `ziel`, or to the way that is there already from where one gets to `mitte` soonest: the cells' middles
    pub fn weg(&self, p: P, ziel: Option<P>, mitte: P, weiter: f32) -> Vec<P> {
        let z = (self.n * self.n) as usize;
        let mut kosten = vec![f32::MAX; z];
        let mut von = vec![-1i32; z];
        let mut heap = BinaryHeap::new();
        let start = self.nr(p);
        let zi = ziel.map(|q| self.nr(q));
        kosten[start as usize] = 0.0;
        heap.push(Reverse((0u32, start)));
        let mut best = (f32::MAX, -1i32);
        while let Some(Reverse((c, i))) = heap.pop() {
            let k0 = kosten[i as usize];
            if c > (k0 * 16.0) as u32 + 1 {
                continue;
            }
            if k0 >= best.0 {
                break;
            }
            match zi {
                Some(z) if z == i => {
                    best = (k0, i);
                    break;
                }
                None if self.da[i as usize] == 1 => {
                    let rest = k0 + weiter * abstand(self.ort(i), mitte);
                    if rest < best.0 {
                        best = (rest, i);
                    }
                    continue;
                }
                _ => {}
            }
            let (x, y) = (i % self.n, i / self.n);
            for (dx, dz) in ZUEGE {
                let (a, b) = (x + dx, y + dz);
                if a < 0 || b < 0 || a >= self.n || b >= self.n {
                    continue;
                }
                let j = (b * self.n + a) as usize;
                let l = self.je * sqrt_fast((dx * dx + dz * dz) as f32);
                let steil = (self.h[j] - self.h[i as usize]).abs() / l;
                let mut f = 0.5 * (self.k[j] + self.k[i as usize]) + (steil / 0.06) * (steil / 0.06) * 0.7;
                if self.da[j] == 2 {
                    f += 0.45;
                }
                if zi.is_some() && self.da[j] == 1 {
                    f *= 0.55;
                }
                let k = k0 + l * f;
                if k < kosten[j] {
                    kosten[j] = k;
                    von[j] = i;
                    heap.push(Reverse(((k * 16.0) as u32, j as i32)));
                }
            }
        }
        if best.1 < 0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut i = best.1;
        while i >= 0 {
            out.push(self.ort(i));
            i = von[i as usize];
        }
        out.reverse();
        out[0] = p;
        out
    }
}

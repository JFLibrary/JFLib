//! Outlines: where a raster of heights crosses nought, as closed rings; an index for things as small as a piece of shore.

use crate::flusslauf::P;
use crate::noise::floor_i;
use crate::{RAND, X0, X1, Z0, Z1};
use alloc::vec;
use alloc::vec::Vec;

/// the rings round everything below nought in a raster (its edge has to lie above): closed, the first point not again at the end
pub fn ringe(v: &[f32], nx: usize, nz: usize, schritt: f32, o: P) -> Vec<Vec<P>> {
    let drin = |i: usize, j: usize| v[j * nx + i] < 0.0;
    const NICHTS: u32 = u32::MAX;
    // (an edge between two nodes: 2 k along x, 2 k + 1 along z; from each the ring goes on to another)
    let mut weiter = vec![NICHTS; 2 * nx * nz];
    let mut anfang: Vec<u32> = Vec::new();
    for j in 0..nz - 1 {
        for i in 0..nx - 1 {
            let e = [drin(i, j), drin(i + 1, j), drin(i + 1, j + 1), drin(i, j + 1)];
            if e[0] == e[1] && e[1] == e[2] && e[2] == e[3] {
                continue;
            }
            let k = (j * nx + i) as u32;
            let kante = [2 * k, 2 * (k + 1) + 1, 2 * (k + nx as u32), 2 * k + 1];
            for q in 0..4 {
                if e[q] && !e[(q + 1) & 3] {
                    // (out of the water there; back into it at the next such place)
                    for w in 1..4 {
                        let r = (q + w) & 3;
                        if !e[r] && e[(r + 1) & 3] {
                            weiter[kante[q] as usize] = kante[r];
                            anfang.push(kante[q]);
                            break;
                        }
                    }
                }
            }
        }
    }
    let ort = |k: u32| -> P {
        let (n, z) = ((k / 2) as usize, k & 1 == 1);
        let (a, b) = (v[n], v[if z { n + nx } else { n + 1 }]);
        let t = (a / (a - b)).clamp(0.03, 0.97);
        let (i, j) = ((n % nx) as f32, (n / nx) as f32);
        if z { (o.0 + i * schritt, o.1 + (j + t) * schritt) } else { (o.0 + (i + t) * schritt, o.1 + j * schritt) }
    };
    let mut out = Vec::new();
    for a in anfang {
        if weiter[a as usize] == NICHTS {
            continue;
        }
        let mut ring = Vec::new();
        let mut k = a;
        while weiter[k as usize] != NICHTS {
            ring.push(ort(k));
            k = core::mem::replace(&mut weiter[k as usize], NICHTS);
        }
        if ring.len() > 3 {
            out.push(ring);
        }
    }
    out
}

/// a ring's area (m2), signed by its turn
pub fn flaeche(r: &[P]) -> f32 {
    let mut s = 0.0;
    let o = r[0];
    for i in 0..r.len() {
        let (a, b) = (r[i], r[(i + 1) % r.len()]);
        s += (a.0 - o.0) * (b.1 - o.1) - (b.0 - o.0) * (a.1 - o.1);
    }
    0.5 * s
}

/// the corners of a closed ring rounded
pub fn ring_runden(r: &mut [P], mal: usize) {
    let n = r.len();
    for _ in 0..mal {
        let alt = r.to_vec();
        for i in 0..n {
            let (a, b) = (alt[(i + n - 1) % n], alt[(i + 1) % n]);
            r[i] = (0.5 * alt[i].0 + 0.25 * (a.0 + b.0), 0.5 * alt[i].1 + 0.25 * (a.1 + b.1));
        }
    }
}

/// points nearer to each other than `weit` become one
pub fn ausduennen(r: &mut Vec<P>, weit: f32) {
    let mut out: Vec<P> = Vec::with_capacity(r.len());
    for &p in r.iter() {
        if out.last().is_none_or(|q| (q.0 - p.0) * (q.0 - p.0) + (q.1 - p.1) * (q.1 - p.1) > weit * weit) {
            out.push(p);
        }
    }
    if out.len() > 3 {
        *r = out;
    }
}

/// is a point within a ring (even and odd)
pub fn innen(r: &[P], x: f32, z: f32) -> bool {
    let mut drin = false;
    for i in 0..r.len() {
        let (a, b) = (r[i], r[(i + 1) % r.len()]);
        if (a.1 > z) != (b.1 > z) && x < a.0 + (b.0 - a.0) * (z - a.1) / (b.1 - a.1) {
            drin = !drin;
        }
    }
    drin
}

/// an index of what lies where, in squares of its own size
#[derive(Clone, Debug, Default)]
pub struct Korb {
    seite: f32,
    nx: usize,
    nz: usize,
    ab: Vec<u32>,
    was: Vec<u32>,
}

crate::ablage::ablegbar!(Korb { seite, nx, nz, ab, was });

impl Korb {
    pub fn neu(seite: f32, zahl: usize, kasten: &dyn Fn(usize) -> [f32; 4]) -> Korb {
        let nx = ((X1 - X0 + 2.0 * RAND) / seite) as usize + 1;
        let nz = ((Z1 - Z0 + 2.0 * RAND) / seite) as usize + 1;
        let i = |v: f32, o: f32, n: usize| floor_i((v - o + RAND) / seite).clamp(0, n as i32 - 1) as usize;
        let mut ab = vec![0u32; nx * nz + 1];
        let jedes = |f: &mut dyn FnMut(usize, u32)| {
            for n in 0..zahl {
                let k = kasten(n);
                for b in i(k[1], Z0, nz)..=i(k[3], Z0, nz) {
                    for a in i(k[0], X0, nx)..=i(k[2], X0, nx) {
                        f(b * nx + a, n as u32);
                    }
                }
            }
        };
        jedes(&mut |k, _| ab[k + 1] += 1);
        for k in 1..ab.len() {
            ab[k] += ab[k - 1];
        }
        let mut platz = ab.clone();
        let mut was = vec![0u32; ab[nx * nz] as usize];
        jedes(&mut |k, n| {
            was[platz[k] as usize] = n;
            platz[k] += 1;
        });
        Korb { seite, nx, nz, ab, was }
    }

    #[inline]
    pub fn an(&self, x: f32, z: f32) -> &[u32] {
        if self.nx == 0 {
            return &[];
        }
        let a = floor_i((x - X0 + RAND) / self.seite).clamp(0, self.nx as i32 - 1) as usize;
        let b = floor_i((z - Z0 + RAND) / self.seite).clamp(0, self.nz as i32 - 1) as usize;
        let k = b * self.nx + a;
        &self.was[self.ab[k] as usize..self.ab[k + 1] as usize]
    }
}

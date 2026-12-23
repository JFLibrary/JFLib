//! Plane geometry of convex pieces.

use crate::math::sqrt;
use crate::typen::P;
use alloc::vec::Vec;

/// the part of a convex outline where n . p <= d
pub fn halb(p: &[P], n: P, d: f32) -> Vec<P> {
    let mut out = Vec::with_capacity(p.len() + 1);
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let (da, db) = (n.0 * a.0 + n.1 * a.1 - d, n.0 * b.0 + n.1 * b.1 - d);
        if da <= 0.0 {
            out.push(a);
        }
        if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
            let t = da / (da - db);
            out.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
        }
    }
    out
}

pub fn flaeche(p: &[P]) -> f32 {
    let mut s = 0.0;
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        s += a.0 * b.1 - b.0 * a.1;
    }
    0.5 * s
}

pub fn mitte(p: &[P]) -> P {
    let n = p.len().max(1) as f32;
    let (x, z) = p.iter().fold((0.0, 0.0), |s, q| (s.0 + q.0 / n, s.1 + q.1 / n));
    (x, z)
}

/// inside a convex outline (either turn)
pub fn drin(p: &[P], x: f32, z: f32) -> bool {
    let mut s = 0.0f32;
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let k = (b.0 - a.0) * (z - a.1) - (b.1 - a.1) * (x - a.0);
        if k * s < 0.0 {
            return false;
        }
        if k != 0.0 {
            s = k;
        }
    }
    true
}

/// a convex outline smaller by d on every side (may vanish)
pub fn schmaler(p: &[P], d: f32) -> Vec<P> {
    let dreh = if flaeche(p) > 0.0 { 1.0 } else { -1.0 };
    let mut q = p.to_vec();
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let l = sqrt((b.0 - a.0) * (b.0 - a.0) + (b.1 - a.1) * (b.1 - a.1));
        if l < 0.01 || q.len() < 3 {
            continue;
        }
        // (outwards)
        let n = ((b.1 - a.1) / l * dreh, -(b.0 - a.0) / l * dreh);
        q = halb(&q, n, n.0 * a.0 + n.1 * a.1 - d);
    }
    if q.len() < 3 { Vec::new() } else { q }
}

pub fn kasten(p: &[P]) -> [f32; 4] {
    p.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |k, q| [k[0].min(q.0), k[1].min(q.1), k[2].max(q.0), k[3].max(q.1)])
}

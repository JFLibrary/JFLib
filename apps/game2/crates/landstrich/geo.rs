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

/// where an outline would balance (its corners' mean lies where it has most of them)
pub fn schwerpunkt(p: &[P]) -> P {
    let Some(&o) = p.first() else { return (0.0, 0.0) };
    let (mut s, mut x, mut z) = (0.0f32, 0.0f32, 0.0f32);
    for i in 1..p.len().max(1) - 1 {
        let (a, b) = ((p[i].0 - o.0, p[i].1 - o.1), (p[i + 1].0 - o.0, p[i + 1].1 - o.1));
        let k = a.0 * b.1 - a.1 * b.0;
        (s, x, z) = (s + k, x + k * (a.0 + b.0), z + k * (a.1 + b.1));
    }
    if s.abs() < 1.0 { mitte(p) } else { (o.0 + x / (3.0 * s), o.1 + z / (3.0 * s)) }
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

/// where two sides of a ring cross that do not follow each other: their numbers (the first corners'), the place
pub fn kreuzung(p: &[P]) -> Option<(usize, usize, P)> {
    let n = p.len();
    for i in 0..n {
        let (a, b) = (p[i], p[(i + 1) % n]);
        let k = [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)];
        for j in i + 2..n - usize::from(i == 0) {
            let (c, d) = (p[j], p[(j + 1) % n]);
            if c.0.min(d.0) > k[2] || c.0.max(d.0) < k[0] || c.1.min(d.1) > k[3] || c.1.max(d.1) < k[1] {
                continue;
            }
            let (r, s, o) = ((b.0 - a.0, b.1 - a.1), (d.0 - c.0, d.1 - c.1), (c.0 - a.0, c.1 - a.1));
            let q = r.0 * s.1 - r.1 * s.0;
            if q.abs() < 1.0e-6 {
                continue;
            }
            let (t, u) = ((o.0 * s.1 - o.1 * s.0) / q, (o.0 * r.1 - o.1 * r.0) / q);
            if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                return Some((i, j, (a.0 + r.0 * t, a.1 + r.1 * t)));
            }
        }
    }
    None
}

/// a ring that crosses itself without its smaller loops
pub fn einfach(mut p: Vec<P>) -> Vec<P> {
    while let Some((i, j, q)) = kreuzung(&p) {
        let mut innen = alloc::vec![q];
        innen.extend_from_slice(&p[i + 1..=j]);
        let mut aussen = p[..=i].to_vec();
        aussen.push(q);
        aussen.extend_from_slice(&p[j + 1..]);
        p = if crate::umriss::flaeche(&innen) > crate::umriss::flaeche(&aussen) { innen } else { aussen };
        p.dedup_by(|a, b| (a.0 - b.0).abs() + (a.1 - b.1).abs() < 0.02);
        if p.len() < 4 {
            break;
        }
    }
    p
}

/// a ring with only those corners that lie more than `tol` m beside the way from one to the next
pub fn ring_duenn(r: &[P], tol: f32) -> Vec<P> {
    if r.len() < 4 {
        return r.to_vec();
    }
    let fern = |a: P| (0..r.len()).max_by(|i, j| { let d = |k: usize| (r[k].0 - a.0) * (r[k].0 - a.0) + (r[k].1 - a.1) * (r[k].1 - a.1); d(*i).total_cmp(&d(*j)) }).unwrap_or(0);
    let i = fern(r[0]);
    let k = fern(r[i]);
    let (i, k) = (i.min(k), i.max(k));
    let mut out = Vec::new();
    for (a, b) in [(i, k), (k, i + r.len())] {
        let mut bleibt = alloc::vec![a, b];
        let mut stapel = alloc::vec![(a, b)];
        while let Some((a, b)) = stapel.pop() {
            let (p, q) = (r[a % r.len()], r[b % r.len()]);
            let best = (a + 1..b).map(|m| { let c = r[m % r.len()]; (crate::lot(c.0, c.1, p.0, p.1, q.0, q.1)[0], m) }).max_by(|x, y| x.0.total_cmp(&y.0));
            if let Some((d, m)) = best && d > tol * tol {
                bleibt.push(m);
                stapel.push((a, m));
                stapel.push((m, b));
            }
        }
        bleibt.sort_unstable();
        bleibt.pop();
        out.extend(bleibt.into_iter().map(|m| r[m % r.len()]));
    }
    out
}

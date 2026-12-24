//! The courses of the rivers: a way through the lowland for each of them (A* over the plan's envelope), its level from the mouth up, the bends a
//! river makes in its plain (Howard & Knutson 1984: the outer bank wears, a bend's upstream part pushes it on; what comes too near to itself is cut
//! off and stays as an oxbow).

use crate::math::exp;
use crate::noise::{floor_i, grad, rand01, smooth, sqrt_fast};
use crate::{lot, RAND, X0, X1, Z0, Z1};
use alloc::collections::BinaryHeap;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Reverse;
use core::f32::consts::SQRT_2;

pub type P = (f32, f32);

pub fn weit(a: P, b: P) -> f32 {
    sqrt_fast((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1))
}

pub fn misch(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// a line with a point every `ds` m (its ends stay)
pub fn gleich(p: &[P], ds: f32) -> Vec<P> {
    let lang: f32 = p.windows(2).map(|w| weit(w[0], w[1])).sum();
    let n = ((lang / ds) as usize).max(1);
    let je = lang / n as f32;
    let mut out = Vec::with_capacity(n + 1);
    out.push(p[0]);
    let (mut s, mut naechst) = (0.0, je);
    for w in p.windows(2) {
        let l = weit(w[0], w[1]);
        while naechst <= s + l && out.len() < n {
            let t = (naechst - s) / l.max(1e-6);
            out.push((misch(w[0].0, w[1].0, t), misch(w[0].1, w[1].1, t)));
            naechst += je;
        }
        s += l;
    }
    out.push(p[p.len() - 1]);
    out
}

/// corners rounded; the ends stay
pub fn runden(p: &mut [P], mal: usize) {
    let mut alt = p.to_vec();
    for _ in 0..mal {
        alt.copy_from_slice(p);
        for i in 1..p.len().saturating_sub(1) {
            p[i] = (0.5 * alt[i].0 + 0.25 * (alt[i - 1].0 + alt[i + 1].0), 0.5 * alt[i].1 + 0.25 * (alt[i - 1].1 + alt[i + 1].1));
        }
    }
}

/// a line's direction at point i (a unit)
pub fn richtung(p: &[P], i: usize) -> P {
    let (a, b) = (p[i.saturating_sub(1)], p[(i + 1).min(p.len() - 1)]);
    let l = weit(a, b).max(1e-6);
    ((b.0 - a.0) / l, (b.1 - a.1) / l)
}

// ---- the way through the land

/// a coarse net over the region: what a metre costs a river there
pub struct Wegnetz {
    pub nx: i32,
    pub nz: i32,
    pub kosten: Vec<f32>,
}

pub const WEG_M: f32 = 500.0;

impl Wegnetz {
    pub fn masse() -> (i32, i32) {
        (((X1 - X0 + 2.0 * RAND) / WEG_M) as i32 + 1, ((Z1 - Z0 + 2.0 * RAND) / WEG_M) as i32 + 1)
    }

    pub fn ort(&self, k: usize) -> P {
        ((k as i32 % self.nx) as f32 * WEG_M + X0 - RAND, (k as i32 / self.nx) as f32 * WEG_M + Z0 - RAND)
    }

    pub fn nr(&self, p: P) -> usize {
        let i = floor_i((p.0 - X0 + RAND) / WEG_M + 0.5).clamp(0, self.nx - 1);
        let j = floor_i((p.1 - Z0 + RAND) / WEG_M + 0.5).clamp(0, self.nz - 1);
        (j * self.nx + i) as usize
    }

    /// the cheapest way from a to any place `ziel` says yes to
    pub fn weg(&self, a: P, ziel: &dyn Fn(usize) -> bool, dazu: &dyn Fn(usize) -> f32) -> Vec<P> {
        const R: [(i32, i32, f32); 16] = [
            (1, 0, 1.0), (0, 1, 1.0), (-1, 0, 1.0), (0, -1, 1.0), (1, 1, SQRT_2), (-1, 1, SQRT_2), (1, -1, SQRT_2), (-1, -1, SQRT_2),
            (2, 1, 2.2361), (1, 2, 2.2361), (-1, 2, 2.2361), (-2, 1, 2.2361), (-2, -1, 2.2361), (-1, -2, 2.2361), (1, -2, 2.2361), (2, -1, 2.2361),
        ];
        let n = self.kosten.len();
        let (mut wert, mut von) = (vec![f32::MAX; n], vec![u32::MAX; n]);
        let mut haufen = BinaryHeap::new();
        let s = self.nr(a);
        wert[s] = 0.0;
        haufen.push(Reverse((0u32, s as u32)));
        let mut ende = None;
        while let Some(Reverse((w, k))) = haufen.pop() {
            let k = k as usize;
            let w = f32::from_bits(w);
            if w > wert[k] {
                continue;
            }
            if ziel(k) {
                ende = Some(k);
                break;
            }
            let (i, j) = (k as i32 % self.nx, k as i32 / self.nx);
            for (dx, dz, l) in R {
                let (p, q) = (i + dx, j + dz);
                if p < 0 || q < 0 || p >= self.nx || q >= self.nz {
                    continue;
                }
                let m = (q * self.nx + p) as usize;
                let v = w + l * (0.5 * (self.kosten[k] + self.kosten[m]) + dazu(m)).max(0.05);
                if v < wert[m] {
                    wert[m] = v;
                    von[m] = k as u32;
                    haufen.push(Reverse((v.to_bits(), m as u32)));
                }
            }
        }
        let Some(mut k) = ende else { return Vec::new() };
        let mut out = vec![self.ort(k)];
        while von[k] != u32::MAX {
            k = von[k] as usize;
            out.push(self.ort(k));
        }
        out.reverse();
        out
    }
}

// ---- the bends

/// an arm the river left: its middle line, its half width
#[derive(Clone, Debug)]
pub struct Altarm {
    pub punkte: Vec<P>,
    pub halb: f32,
}

/// a course that has bends: its points, how far along the guide each of them is (in points of it)
pub struct Lauflinie {
    pub punkte: Vec<P>,
    pub an: Vec<f32>,
    pub altarme: Vec<Altarm>,
}

fn stelle(v: &[f32], u: f32) -> f32 {
    let i = (u.max(0.0) as usize).min(v.len() - 1);
    let k = (i + 1).min(v.len() - 1);
    misch(v[i], v[k], (u - i as f32).clamp(0.0, 1.0))
}

pub fn ort_auf(p: &[P], u: f32) -> P {
    let i = (u.max(0.0) as usize).min(p.len() - 1);
    let k = (i + 1).min(p.len() - 1);
    let t = (u - i as f32).clamp(0.0, 1.0);
    (misch(p[i].0, p[k].0, t), misch(p[i].1, p[k].1, t))
}

/// the nearest place of the guide, looked for around `u`
fn nahe(leit: &[P], p: P, u: f32) -> (f32, f32) {
    let m = u as i32;
    let mut best = (f32::MAX, u);
    for i in (m - 7).max(0)..(m + 8).min(leit.len() as i32 - 1) {
        let (a, b) = (leit[i as usize], leit[i as usize + 1]);
        let q = lot(p.0, p.1, a.0, a.1, b.0, b.1);
        if q[0] < best.0 {
            best = (q[0], i as f32 + q[1]);
        }
    }
    (sqrt_fast(best.0), best.1)
}

/// Where along a river it winds in narrow loops: one or a few reaches, together about `anteil` of its length, each some thirty to fifty times as long as the river
/// is wide, only where `darf` says so all the way (a level plain, no town).  `l`: how far along each point is, `breit`: how wide the river is there -> 0 .. 1
pub fn schlingen(l: &[f32], breit: &[f32], anteil: f32, darf: &dyn Fn(usize) -> bool, salz: u32) -> Vec<f32> {
    let n = l.len();
    let mut v = vec![0.0f32; n];
    let ganz = l[n - 1];
    let mut rest = anteil * ganz;
    let da: Vec<bool> = (0..n).map(darf).collect();
    for t in 0..60 {
        let w = |q: i32| rand01(t, q, salz ^ 0x7C);
        let (von, k) = (w(1) * ganz, l.partition_point(|x| *x < w(1) * ganz).min(n - 1));
        let lang = breit[k] * misch(30.0, 62.0, w(2));
        if lang > 1.25 * rest.max(0.0) || von + lang > ganz {
            continue;
        }
        let bis = l.partition_point(|x| *x < von + lang).min(n - 1);
        if bis < k + 3 || (k..=bis).any(|i| !da[i] || v[i] > 0.0) {
            continue;
        }
        for i in k..=bis {
            v[i] = smooth(0.0, 0.10 * lang, (l[i] - von).min(von + lang - l[i])).max(0.01);
        }
        rest -= lang;
    }
    v
}

/// A river's course along its guide.  Nearly all of it runs in long calm bends, their radius ten to thirty times the river's width, no two alike; only where
/// `spiel` is more than 0 it wanders and loops.  `raum`: how much room it has to each side of the guide, `spiel`: how far it loops there, `breit`: how wide it
/// is, all for every point of the guide; `alter`: how long it has looped (1: grown bends, some cut off)
pub fn wandern(leit: &[P], raum: &[f32], spiel: &[f32], breit: &[f32], alter: f32, salz: u32) -> Lauflinie {
    let mittel = breit.iter().sum::<f32>() / breit.len() as f32;
    let ds = (0.55 * mittel).clamp(7.0, 90.0);
    let mut p = gleich(leit, ds);
    let mut an: Vec<f32> = Vec::with_capacity(p.len());
    let mut u = 0.0;
    for &q in &p {
        u = nahe(leit, q, u).1;
        an.push(u);
    }
    // ---- the calm bends: a short wave on a long one (counted in widths)
    let n = p.len();
    let nor: Vec<P> = (0..n).map(|i| { let r = richtung(&p, i); (-r.1, r.0) }).collect();
    let mut t = 0.0f32;
    for i in 0..n {
        let (w, r) = (stelle(breit, an[i]), stelle(raum, an[i]));
        t += ds / w;
        let a = (2.5 * w).min(0.36 * r) * grad(t / 15.0, 3.7, salz ^ 0x71) + (6.0 * w).min(0.62 * r) * grad(t / 41.0, 8.3, salz ^ 0x72);
        let rand = (i.min(n - 1 - i) as f32 / 12.0).min(1.0);
        p[i] = (p[i].0 + nor[i].0 * a * rand, p[i].1 + nor[i].1 * a * rand);
    }
    runden(&mut p, 6);
    if spiel.iter().all(|s| *s <= 0.0) {
        return Lauflinie { punkte: p, an, altarme: Vec::new() };
    }
    // ---- the loops: it wanders from the calm line
    let (spiel, breit): (Vec<f32>, Vec<f32>) = an.iter().map(|&u| (stelle(spiel, u), stelle(breit, u))).unzip();
    let l = schlaengeln(&p, &spiel, &breit, alter, salz);
    Lauflinie { an: l.an.iter().map(|&u| stelle(&an, u)).collect(), ..l }
}

/// loops along a line that is there: as `wandern`, but `an` counts in points of that line
fn schlaengeln(leit: &[P], spiel: &[f32], breit: &[f32], alter: f32, salz: u32) -> Lauflinie {
    let mittel = breit.iter().sum::<f32>() / breit.len() as f32;
    let ds = (0.55 * mittel).clamp(7.0, 90.0);
    let mut p = gleich(leit, ds);
    let mut an: Vec<f32> = Vec::with_capacity(p.len());
    let mut u = 0.0;
    for &q in &p {
        u = nahe(leit, q, u).1;
        an.push(u);
    }
    // (nothing is quite straight to begin with)
    let n = p.len();
    let nor: Vec<P> = (0..n).map(|i| { let r = richtung(&p, i); (-r.1, r.0) }).collect();
    for i in 0..n {
        let (w, s) = (stelle(breit, an[i]), stelle(spiel, an[i]));
        let a = (0.9 * w).min(0.5 * s) * grad(i as f32 * ds / (5.5 * w), 3.7, salz ^ 0x75);
        let rand = (i.min(n - 1 - i) as f32 / 12.0).min(1.0);
        p[i] = (p[i].0 + nor[i].0 * a * rand, p[i].1 + nor[i].1 * a * rand);
    }
    let mut altarme: Vec<(usize, Altarm)> = Vec::new();
    // (how it lay at some earlier times: where it has left that far behind, water may still stand)
    let mut frueher: Vec<(usize, Vec<P>)> = Vec::new();
    let schritte = (alter * 230.0) as usize;
    for runde in 0..schritte {
        if runde > 20 && mittel > 20.0 && [schritte * 4 / 10, schritte * 6 / 10, schritte * 8 / 10].contains(&runde) {
            frueher.push((runde, p.clone()));
        }
        let n = p.len();
        // ---- how it bends, how hard the water pushes there (the bend itself and what lies upstream of it)
        let mut druck = vec![0.0f32; n];
        let mut faden = 0.0f32;
        for i in 1..n - 1 {
            let (a, b, c) = (p[i - 1], p[i], p[i + 1]);
            let (ux, uz, vx, vz) = (b.0 - a.0, b.1 - a.1, c.0 - b.0, c.1 - b.1);
            let (l, m) = (sqrt_fast(ux * ux + uz * uz).max(0.1), sqrt_fast(vx * vx + vz * vz).max(0.1));
            let k = (ux * vz - uz * vx) / (l * m) / (0.5 * (l + m));
            let w = stelle(breit, an[i]);
            let r0 = (k * w).clamp(-0.6, 0.6);
            let e = exp(-l / (1.45 * w));
            faden = faden * e + r0 * (1.0 - e);
            druck[i] = 2.5 * faden - r0;
        }
        let alt = p.clone();
        for i in 1..n - 1 {
            let r = richtung(&alt, i);
            let w = stelle(breit, an[i]);
            // (away from the bend's middle)
            let am_ende = (i.min(n - 1 - i) as f32 / 14.0).min(1.0);
            let s = am_ende * (0.13 * druck[i] * (0.75 + 0.5 * grad(alt[i].0 / (14.0 * w), alt[i].1 / (14.0 * w), salz ^ 0x73))).clamp(-0.065, 0.065) * w;
            let (nx, nz) = (r.1 * s, -r.0 * s);
            let (d, _) = nahe(leit, alt[i], an[i]);
            let b = stelle(spiel, an[i]);
            let ziel = (alt[i].0 + nx, alt[i].1 + nz);
            let (d2, _) = nahe(leit, ziel, an[i]);
            let frei = if d2 > d { let t = 1.0 - smooth(0.25 * b, b, d2); t * t } else { 1.0 } * smooth(0.0, 1.5 * w, b);
            p[i] = (alt[i].0 + nx * frei, alt[i].1 + nz * frei);
        }
        // ---- cut off what comes too near to itself
        if runde % 3 == 2 {
            let mut i = 0;
            let mut neu: Vec<usize> = Vec::with_capacity(p.len());
            while i < p.len() {
                neu.push(i);
                let w = stelle(breit, an[i]);
                let ab = i + (3.2 * w / ds) as usize + 2;
                let bis = (i + (46.0 * w / ds) as usize).min(p.len());
                let nah = 1.35 * w;
                let mut sprung = None;
                let mut j = bis;
                while j > ab {
                    j -= 1;
                    let (dx, dz) = ((p[j].0 - p[i].0).abs(), (p[j].1 - p[i].1).abs());
                    if dx + dz > 1.5 * nah {
                        // (no nearer than this many points on)
                        j = j.saturating_sub(((dx.max(dz) - nah) / (1.4 * ds)) as usize);
                        continue;
                    }
                    if dx * dx + dz * dz < nah * nah {
                        sprung = Some(j);
                        break;
                    }
                }
                if let Some(j) = sprung {
                    if j - i > (7.0 * w / ds) as usize {
                        altarme.push((runde, Altarm { punkte: p[i..=j].to_vec(), halb: 0.5 * w }));
                    }
                    i = j;
                } else {
                    i += 1;
                }
            }
            if neu.len() < p.len() {
                p = neu.iter().map(|&i| p[i]).collect();
                an = neu.iter().map(|&i| an[i]).collect();
            }
        }
        if runde % 4 == 1 || runde + 1 == schritte {
            let q = gleich(&p, ds);
            // (each new point near the old one of the same share)
            let mut a2 = Vec::with_capacity(q.len());
            let mut u = 0.0f32;
            let mut k = 0;
            for &v in &q {
                while k + 1 < p.len() && weit(p[k + 1], v) < weit(p[k], v) {
                    k += 1;
                }
                u = nahe(leit, v, an[k.min(an.len() - 1)].max(u - 6.0)).1;
                a2.push(u);
            }
            p = q;
            an = a2;
            if p.len() > 5 {
                runden(&mut p, if runde + 1 == schritte { 3 } else { 1 });
            }
        }
    }
    // ---- the arms it left in its younger days, those that lie free
    let mut aus: Vec<Altarm> = Vec::new();
    for (runde, a) in altarme.into_iter().rev() {
        if aus.len() > 400 || (runde as f32) < 0.25 * schritte as f32 {
            break;
        }
        let r = 3.2 * a.halb;
        // (its middle part: the ends are filled)
        let frei = |q: P| {
            let m = a.punkte[a.punkte.len() / 2];
            let nah = 60.0 * a.halb + weit(q, m);
            p.iter().all(|&s| (s.0 - m.0).abs() > nah || (s.1 - m.1).abs() > nah || weit(s, q) > r)
        };
        let n = a.punkte.len();
        let (mut i, mut j) = (n / 12 + 1, n - n / 12 - 2);
        while i < j && !frei(a.punkte[i]) {
            i += 1;
        }
        while j > i && !frei(a.punkte[j]) {
            j -= 1;
        }
        if ((j - i) as f32) * ds < 9.0 * a.halb || !a.punkte[i..=j].iter().step_by(3).all(|&q| frei(q)) {
            continue;
        }
        let v = a.punkte[i..=j].to_vec();
        if aus.iter().any(|b| b.punkte.iter().step_by(3).any(|&s| v.iter().step_by(3).any(|&q| weit(s, q) < 2.0 * r))) {
            continue;
        }
        let jung = (runde as f32 / schritte as f32).clamp(0.0, 1.0);
        aus.push(Altarm { punkte: v, halb: a.halb * misch(0.35, 0.85, jung) });
    }
    // ---- old beds beside it, a third of them still wet
    for (runde, q) in frueher.into_iter().rev() {
        let w = mittel;
        let weg: Vec<f32> = q.iter().map(|&a| p.iter().filter(|s| (s.0 - a.0).abs() < 6.0 * w && (s.1 - a.1).abs() < 6.0 * w).map(|&s| weit(s, a)).fold(6.0 * w, f32::min)).collect();
        let mut i = 0;
        while i < q.len() {
            let mut j = i;
            while j < q.len() && weg[j] > 1.7 * w {
                j += 1;
            }
            let lang = (j - i) as f32 * ds;
            if lang > 4.0 * w && lang < 40.0 * w && rand01(i as i32, runde as i32, salz ^ 0x7A) < 0.42 {
                let v = q[i..j].to_vec();
                if !aus.iter().any(|b| b.punkte.iter().step_by(2).any(|&s| v.iter().step_by(2).any(|&t| weit(s, t) < 1.5 * w))) {
                    aus.push(Altarm { punkte: v, halb: 0.5 * w * misch(0.28, 0.62, rand01(i as i32, runde as i32, salz ^ 0x7B)) });
                }
            }
            i = j + 1;
        }
    }
    Lauflinie { punkte: p, an, altarme: aus }
}

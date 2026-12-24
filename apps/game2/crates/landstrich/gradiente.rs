//! How a way climbs: the line in height over all of its length that costs least to build, nowhere steeper than its class may be.  A cutting and a bank cost with
//! the square of their depth and height, from some metres on a tunnel, a viaduct is cheaper; where it must lie so high (a junction, a crossing) it does.
//! Found with all of the line in view (dynamic programming over heights in small steps), so that it goes through a ridge or over a valley where that is short,
//! and climbs beforehand where it is not.

use crate::typen::Klasse;
use alloc::vec;
use alloc::vec::Vec;

/// what a class's works cost (for each step of the line)
#[derive(Clone, Copy)]
pub struct Kosten {
    /// a cutting (its depth squared), up to so deep; a tunnel
    einschnitt: f32,
    tief: f32,
    tunnel: f32,
    /// a bank (its height squared), up to so high; a viaduct, each metre more of it
    damm: f32,
    hoch: f32,
    viadukt: f32,
    je_meter: f32,
    /// so high over level ground it likes to lie (dry, over the snow, with a view), and how much it minds not to
    gern: f32,
    /// what of the steepest it may climb is no pleasure any more (a share of it; 1: none): only where it saves a lot
    sanft: f32,
}

pub fn kosten(k: Klasse) -> Kosten {
    match k {
        Klasse::Bahn => Kosten { einschnitt: 0.022, tief: 9.0, tunnel: 3.0, damm: 0.016, hoch: 13.0, viadukt: 5.0, je_meter: 0.18, gern: 0.5, sanft: 1.0 },
        Klasse::Autobahn => Kosten { einschnitt: 0.022, tief: 9.5, tunnel: 3.6, damm: 0.020, hoch: 11.0, viadukt: 4.4, je_meter: 0.14, gern: 2.3, sanft: 0.80 },
        Klasse::Haupt => Kosten { einschnitt: 0.030, tief: 8.4, tunnel: 5.5, damm: 0.034, hoch: 9.0, viadukt: 5.0, je_meter: 0.20, gern: 0.55, sanft: 0.58 },
        _ => Kosten { einschnitt: 0.030, tief: 8.4, tunnel: 5.5, damm: 0.034, hoch: 9.0, viadukt: 5.0, je_meter: 0.20, gern: 0.25, sanft: 0.58 },
    }
}

impl Kosten {
    /// so many metres over the ground
    fn an(&self, d: f32, tunnel: bool) -> f32 {
        if d < -self.tief {
            // (beyond the region's edge, where nobody bores, and at a junction: an open cutting, as deep as it must be)
            if tunnel { self.tunnel } else { 2.2 * self.tunnel - 0.5 * (d + self.tief) }
        } else if d < self.gern {
            // (from its favourite height down: first a little, then as a cutting)
            let t = d - self.gern;
            self.einschnitt * t * t
        } else if d < self.hoch {
            let t = d - self.gern;
            self.damm * t * t
        } else {
            // (nobody builds sixty metres high)
            self.viadukt + self.je_meter * (d - self.hoch) + 1.5 * (d - 42.0).max(0.0)
        }
    }
}

/// a step along it (points of the line); what it may climb on it has so many steps
const JE: usize = 6;
const STUFEN: f32 = 4.0;
/// `weg`: how far along each point lies, `grund`: the ground there, `steil`: the most it may climb; `fest`: so high it lies at a point, `mindest`: at least so
/// high (the first of two that cannot both be counts less); `tunnel`: where there may be one -> its height at every point
pub fn gradiente(weg: &[f32], grund: &[f32], steil: f32, k: Kosten, fest: &[(usize, f32)], mindest: &[(usize, f32)], tunnel: &[bool]) -> Vec<f32> {
    let n = grund.len();
    // ---- the places it is asked for: every sixth point, the last one
    let mut wo: Vec<usize> = (0..n).step_by(JE).collect();
    if wo[wo.len() - 1] != n - 1 {
        if wo.len() > 1 && n - 1 - wo[wo.len() - 1] < JE / 2 {
            wo.pop();
        }
        wo.push(n - 1);
    }
    let z = wo.len();
    let nr = |p: usize| -> usize { let i = wo.partition_point(|&w| w < p).min(z - 1); if i > 0 && p - wo[i - 1] < wo[i].saturating_sub(p) { i - 1 } else { i } };
    let boden: Vec<f32> = wo.iter().map(|&w| { let (a, b) = (w.saturating_sub(JE / 2), (w + JE / 2).min(n - 1)); grund[a..=b].iter().sum::<f32>() / (b - a + 1) as f32 }).collect();
    let mut an_fest: Vec<f32> = vec![f32::NAN; z];
    for &(p, h) in fest {
        an_fest[nr(p)] = h;
    }
    let mut an_mind: Vec<f32> = vec![f32::MIN; z];
    for &(p, h) in mindest {
        let v = &mut an_mind[nr(p)];
        *v = v.max(h);
    }
    // ---- heights in steps of q, counted from the sea.  The best line lies nowhere under the highest one that stays below the ground (and what is asked for),
    // nowhere over the lowest one above it
    let laengste = (1..z).map(|i| weg[wo[i]] - weg[wo[i - 1]]).fold(1.0f32, f32::max);
    let q = steil * laengste / STUFEN;
    let darf: Vec<i32> = (0..z).map(|i| if i == 0 { 0 } else { (steil * (weg[wo[i]] - weg[wo[i - 1]]) / q + 0.01) as i32 }).collect();
    let stelle = |v: f32| crate::noise::floor_i(v / q + 0.5);
    let mut unten: Vec<i32> = (0..z).map(|i| stelle(if an_fest[i].is_nan() { boden[i] } else { boden[i].min(an_fest[i]) })).collect();
    let mut oben: Vec<i32> = (0..z).map(|i| stelle(if an_fest[i].is_nan() { boden[i] + k.gern } else { (boden[i] + k.gern).max(an_fest[i]) }.max(an_mind[i]))).collect();
    for i in (1..z).chain((1..z).rev().map(|i| z + i)) {
        // (from the left, then from the right)
        let (von, nach, d) = if i < z { (i - 1, i, darf[i]) } else { (i - z, i - z - 1, darf[i - z]) };
        unten[nach] = unten[nach].min(unten[von] + d);
        oben[nach] = oben[nach].max(oben[von] - d);
    }
    let ab: Vec<usize> = (0..=z).scan(0usize, |s, i| { let v = *s; if i < z { *s += (oben[i] - unten[i]) as usize + 1; } Some(v) }).collect();
    let eigen = |i: usize, s: i32| -> f32 {
        let y = s as f32 * q;
        let mut c = k.an(y - boden[i], tunnel[wo[i]]);
        if !an_fest[i].is_nan() {
            c += 60.0 * ((y - an_fest[i]).abs() - 0.6 * q).max(0.0);
        }
        c + 40.0 * (an_mind[i] - y).max(0.0)
    };
    // (level rather than up and down, gently rather than as steep as it may be)
    let muehe: Vec<f32> = (0..=STUFEN as usize + 1).map(|d| { let zu = (d as f32 / STUFEN - k.sanft).max(0.0); 0.012 * d as f32 + 16.0 * zu * zu }).collect();
    let mut wert: Vec<f32> = (unten[0]..=oben[0]).map(|s| eigen(0, s)).collect();
    let mut her: Vec<i8> = vec![0; ab[z]];
    for i in 1..z {
        let neu: Vec<f32> = (unten[i]..=oben[i]).map(|s| {
            let mut best = (f32::MAX, 0i32);
            for d in -darf[i]..=darf[i] {
                let v = s + d;
                if v < unten[i - 1] || v > oben[i - 1] {
                    continue;
                }
                let w = wert[(v - unten[i - 1]) as usize] + muehe[d.unsigned_abs() as usize];
                if w < best.0 {
                    best = (w, d);
                }
            }
            her[ab[i] + (s - unten[i]) as usize] = best.1 as i8;
            if best.0 < f32::MAX { best.0 + eigen(i, s) } else { f32::MAX }
        }).collect();
        wert = neu;
    }
    // ---- the cheapest end, back from there
    let mut s = (0..wert.len()).min_by(|&a, &b| wert[a].total_cmp(&wert[b])).unwrap_or(0) as i32 + unten[z - 1];
    let mut hoch = vec![0.0f32; z];
    for i in (0..z).rev() {
        hoch[i] = s as f32 * q;
        if i > 0 {
            s = (s + her[ab[i] + (s - unten[i]) as usize] as i32).clamp(unten[i - 1], oben[i - 1]);
        }
    }
    // ---- every point between, then round
    let mut y = vec![0.0f32; n];
    for i in 1..z.max(2) {
        if z < 2 {
            y.fill(hoch[0]);
            break;
        }
        let (a, b) = (wo[i - 1], wo[i]);
        for p in a..=b {
            let t = (weg[p] - weg[a]) / (weg[b] - weg[a]).max(0.01);
            y[p] = hoch[i - 1] + (hoch[i] - hoch[i - 1]) * t;
        }
    }
    let r0 = JE + 2;
    for _ in 0..2 {
        let mut summe = vec![0.0f64; n + 1];
        for i in 0..n {
            summe[i + 1] = summe[i] + y[i] as f64;
        }
        for (i, v) in y.iter_mut().enumerate() {
            let r = r0.min(i).min(n - 1 - i);
            *v = ((summe[i + r + 1] - summe[i - r]) / (2 * r + 1) as f64) as f32;
        }
    }
    // (where its points lie closer together the mean may have become steeper: half way between the lowest line over it and the highest one under it)
    let (o, u) = (crate::netz::kegel(&y, weg, steil, true), crate::netz::kegel(&y, weg, steil, false));
    o.iter().zip(u).map(|(a, b)| 0.5 * (a + b)).collect()
}

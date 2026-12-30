//! Which kind each town of the land is: all of them chosen together, so that no two neighbours are alike, that the place suits the kind (a port needs
//! water, a castle its hill, a mine its railway) and both sides get the like of each other, not the same.

use crate::form::Feld;
use crate::noise::{sin_cos, smooth};
use crate::orte::{mitte, Ort, OrtArt};
use crate::rng::Rng;
use crate::typen::Ortstyp;
use crate::wasser::Wasser;
use alloc::vec::Vec;
use Ortstyp as T;

/// what a place is like, as far as a town's kind asks for it
struct Lage {
    nr: usize,
    gross: bool,
    x: f32,
    z: f32,
    /// ha
    ha: f32,
    /// the river's breadth near the middle, a lake's shore as near as that
    fluss: f32,
    /// how far a river is broader than 9 m (of its radius)
    nah: f32,
    see: bool,
    /// the highest ground near the middle over it, how steep the ground is all over it
    huegel: f32,
    steil: f32,
    bahn: bool,
}

fn lage(nr: usize, o: &Ort, f: &Feld, w: &Wasser) -> Lage {
    let gross = o.art == OrtArt::Grossstadt;
    let h0 = f.spline(o.x, o.z);
    let (mut fluss, mut nah, mut see, mut huegel, mut steil) = (0.0f32, 9.0f32, false, 0.0f32, 0.0f32);
    for q in 0..16 {
        let (s, c) = sin_cos(q as f32 * core::f32::consts::TAU / 16.0);
        for i in 1..=5 {
            let r = 0.12 * i as f32 * o.gedacht();
            let (x, z) = (o.x + c * r, o.z + s * r);
            if let Some(q) = w.fluss(x, z).filter(|q| q[0] < 30.0) {
                fluss = fluss.max(2.0 * q[2]);
                if q[2] > 4.5 {
                    nah = nah.min(r / o.gedacht());
                }
            }
            see |= w.see(x, z).is_some_and(|q| q.0 < 0.0);
            if i < 5 {
                huegel = huegel.max(f.spline(x, z) - h0);
            }
            steil += f.neigung(x, z, 60.0) / 80.0;
        }
    }
    Lage { nr, gross, x: o.x, z: o.z, ha: 0.000_314 * o.gedacht() * o.gedacht(), fluss, nah, see, huegel, steil, bahn: !o.gleise.is_empty() }
}

/// kinds that would look too much alike in one land count as one
fn sippe(t: T, gross: bool) -> u8 {
    match t {
        T::Zechenstadt | T::Werkstadt | T::Eisenbahnstadt if gross => 1,
        T::Mauerstadt | T::Bischofsstadt | T::Burgstadt | T::Bergstadt | T::Marktstrasse | T::Universitaetsstadt if gross => 2,
        T::Festungsstadt | T::Planstadt if gross => 3,
        _ => 10 + t as u8,
    }
}

/// houses per ha of the circle it may fill (measured over five lands): what a side gets of them
fn dichte(t: T, gross: bool) -> f32 {
    if gross {
        match t {
            T::Metropole => 5.5,
            T::Wiederaufbau => 2.3,
            T::Blockstadt => 6.4,
            T::Hafenstadt | T::Werkstadt => 4.0,
            T::Zechenstadt | T::Eisenbahnstadt => 3.4,
            T::Mauerstadt | T::Bischofsstadt => 8.0,
            _ => 6.0,
        }
    } else {
        match t {
            T::Festungsstadt | T::Kurort => 3.5,
            T::Doerferstadt | T::Werkstadt | T::Zechenstadt => 4.6,
            T::Hafenstadt | T::Eisenbahnstadt => 5.8,
            T::Garnisonsstadt | T::Gartenstadt | T::Universitaetsstadt | T::Marktstrasse | T::Residenz | T::Bergstadt => 7.2,
            T::Burgstadt => 8.6,
            _ => 9.8,
        }
    }
}

/// how well a kind suits a place (< 0: not at all)
fn eignung(t: T, l: &Lage) -> f32 {
    let ja = |b: bool, w: f32| if b { w } else { -9.0 };
    let flach = 1.0 - smooth(0.02, 0.07, l.steil);
    let wasser = l.fluss.max(if l.see { 60.0 } else { 0.0 });
    if l.gross {
        return match t {
            T::Metropole => 1.0,
            T::Blockstadt => 0.7 + 0.5 * flach,
            T::Residenz => 0.7 + 0.3 * flach,
            T::Werkstadt | T::Zechenstadt => ja(l.bahn, 0.9),
            T::Eisenbahnstadt => ja(l.bahn, 0.5),
            T::Hafenstadt => ja(wasser > 30.0, 1.1),
            T::Mauerstadt => 0.8,
            T::Bischofsstadt => 0.6,
            T::Burgstadt => ja(l.huegel > 25.0, 0.9),
            T::Universitaetsstadt => 0.6,
            T::Wiederaufbau => 0.8,
            T::Doppelstadt => ja((12.0..90.0).contains(&l.fluss) && l.nah < 0.3, 1.0),
            T::Festungsstadt => 0.3 + 0.4 * flach,
            T::Doerferstadt => 0.7,
            _ => -9.0,
        };
    }
    match t {
        T::Mauerstadt => 0.9,
        T::Marktstrasse => 0.8,
        T::Doppelstadt => ja((10.0..90.0).contains(&l.fluss) && l.nah < 0.3, 1.6),
        T::Burgstadt => ja(l.huegel > 14.0, 1.2),
        T::Bergstadt => ja(l.huegel > 24.0 && l.steil > 0.03, 1.5),
        T::Residenz => 0.7 + 0.3 * flach,
        T::Planstadt => 0.5 + 0.5 * flach,
        T::Festungsstadt => 0.3 + 0.7 * flach,
        T::Hafenstadt => ja(wasser > 28.0, 1.3),
        T::Zechenstadt => ja(l.bahn, 0.9),
        T::Werkstadt => 0.5 + 0.3 * flach,
        T::Eisenbahnstadt => ja(l.bahn, 0.8),
        T::Kurort => 0.6 + if l.see { 0.5 } else { 0.0 } + 0.5 * smooth(8.0, 30.0, l.huegel),
        T::Universitaetsstadt => 0.7,
        T::Wiederaufbau => 0.6 + 0.2 * flach,
        T::Garnisonsstadt => 0.6,
        T::Bischofsstadt => 0.7,
        T::Doerferstadt => 0.6,
        T::Gartenstadt => 0.15 + 0.25 * flach,
        _ => -9.0,
    }
}

/// what a choice is worth; `mitte`: the one that is nobody's
fn wert(v: &[Lage], t: &[T], mitte: usize) -> f32 {
    let mut w = 0.0;
    let mut haus = [0.0f32; 2];
    let seite = |l: &Lage| usize::from(l.x > crate::MITTE);
    for (i, a) in v.iter().enumerate() {
        w += eignung(t[i], a);
        if i != mitte {
            haus[seite(a)] += dichte(t[i], a.gross) * a.ha;
        }
        for (k, b) in v.iter().enumerate().take(i) {
            if sippe(t[i], a.gross) != sippe(t[k], b.gross) {
                continue;
            }
            // (the same kind twice: far apart if at all, better one on either side; never two cities)
            let d = crate::math::sqrt((a.x - b.x) * (a.x - b.x) + (a.z - b.z) * (a.z - b.z));
            // (some one knows again at once from the air: circles, a grid, a star)
            let auffaellig = !a.gross && !b.gross && matches!(t[i], T::Gartenstadt | T::Planstadt | T::Festungsstadt | T::Wiederaufbau | T::Doppelstadt);
            w -= if auffaellig { 2.5 } else { 0.0 } + if a.gross && b.gross { 12.0 } else { 0.75 + 3.0 * (1.0 - smooth(12_000.0, 34_000.0, d)) + if seite(a) == seite(b) { 0.5 } else { 0.0 } };
        }
    }
    // (three of a kind are too many)
    for t0 in T::STAEDTE {
        let n = t.iter().zip(v).filter(|(t, l)| **t == t0 && !l.gross).count();
        if n > 2 {
            w -= 3.0 * (n - 2) as f32;
        }
    }
    w - 40.0 * ((haus[0] - haus[1]).abs() / (haus[0] + haus[1]).max(1.0) - 0.02).max(0.0)
}

/// writes Ort::typ of every city and town
pub fn verteilen(orte: &mut [Ort], f: &Feld, w: &Wasser, seed: u64) {
    let m = mitte(orte);
    let v: Vec<Lage> = orte.iter().enumerate().filter(|(_, o)| matches!(o.art, OrtArt::Grossstadt | OrtArt::Stadt)).map(|(i, o)| lage(i, o, f, w)).collect();
    if v.is_empty() {
        return;
    }
    let mut rng = Rng::new(seed ^ 0x57AD_7A47_0000_0011);
    // ---- the great one in the middle first: another in every land
    let fest = v.iter().position(|l| Some(l.nr) == m).map(|i| {
        let l = &v[i];
        let kann: Vec<(T, f32)> = [(T::Metropole, 2.2), (T::Blockstadt, 1.8), (T::Hafenstadt, 1.8), (T::Mauerstadt, 1.4), (T::Residenz, 1.4), (T::Doppelstadt, 1.4)].into_iter().filter(|k| eignung(k.0, l) > 0.0).collect();
        (i, crate::siedlung::charakter::waehle(&mut rng, &kann))
    });
    let frei = fest.map_or(usize::MAX, |f| f.0);
    // ---- many beginnings, each made better step by step
    let mut best: (f32, Vec<T>) = (f32::MIN, Vec::new());
    for _ in 0..24 {
        let mut t: Vec<T> = v.iter().map(|l| {
            let kann: Vec<(T, f32)> = T::STAEDTE.into_iter().map(|t| (t, eignung(t, l))).filter(|k| k.1 > 0.0).collect();
            crate::siedlung::charakter::waehle(&mut rng, &kann)
        }).collect();
        if let Some((i, x)) = fest {
            t[i] = x;
        }
        let mut da = wert(&v, &t, frei);
        for _ in 0..900 {
            let i = (rng.next_u64() >> 13) as usize % v.len();
            if fest.is_some_and(|f| f.0 == i) {
                continue;
            }
            let alt = t.clone();
            // (another kind, or two change places)
            if rng.chance(0.6) {
                t[i] = T::STAEDTE[(rng.next_u64() >> 13) as usize % T::STAEDTE.len()];
            } else {
                let k = (rng.next_u64() >> 13) as usize % v.len();
                if v[k].gross != v[i].gross || fest.is_some_and(|f| f.0 == k) {
                    continue;
                }
                t.swap(i, k);
            }
            let neu = wert(&v, &t, frei);
            if neu >= da { da = neu } else { t = alt }
        }
        if da > best.0 {
            best = (da, t);
        }
    }
    for (l, t) in v.iter().zip(best.1) {
        orte[l.nr].typ = Some(t);
    }
}

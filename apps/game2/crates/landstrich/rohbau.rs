// landstrich/rohbau -- a house that is being built: how far it is, its walls as high as they are laid, its slabs, the scaffold round it.  One plan for
// the picture and for the bodies.  Heights over the building's floor (its ground slab's top), places in the wing's own walls (kirchenbau::Wand).
//
//   Stand      how far it is; it rides in the upper four bits of Trakt::farbe (a church's style does in the same)
//   waende     its walls: their upper line, their openings
//   decken     its slabs; stuetzen: the props under the newest of them, the columns of a frame
//   geruest    the scaffold's bays along a wall

use alloc::vec::Vec;

use crate::kirchenbau::{self, Form, Oeffnung, Wand as Seitenwand};
use crate::ruinen::{an, Seite};
use crate::typen::{merkmal, Hausart, Trakt, P};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Stand {
    /// the ground slab with the irons its walls will stand on, a first course at its corners
    Sohle = 9,
    /// the ground floor's walls, higher at their corners than between them
    Waende = 10,
    /// a slab over the floor below, on props; the next floor's walls begin
    Decke = 11,
    /// all walls, the gables; rafters, laths over a part of them
    Dachstuhl = 12,
    /// a town's house as a frame: columns, slabs, no walls yet but low down
    Skelett = 13,
}

impl Stand {
    pub fn von(art: Hausart, t: &Trakt) -> Option<Stand> {
        if matches!(art, Hausart::Kirche | Hausart::Kapelle | Hausart::Kloster) || t.ab > 0.05 || t.hat(merkmal::ZERSTOERT) {
            return None;
        }
        match t.farbe >> 4 {
            9 => Some(Stand::Sohle),
            10 => Some(Stand::Waende),
            11 => Some(Stand::Decke),
            12 => Some(Stand::Dachstuhl),
            13 => Some(Stand::Skelett),
            _ => None,
        }
    }

    pub fn in_farbe(self, farbe: u8) -> u8 {
        farbe & 15 | (self as u8) << 4
    }
}

/// a course of hollow bricks (m), how long one is; how thick a wall, a slab
pub const SCHICHT: f32 = 0.25;
pub const STEIN: f32 = 0.50;
pub const DICK: f32 = 0.30;
pub const DECKE: f32 = 0.20;

fn zufall(n: u32, k: u32) -> f32 {
    let mut h = n ^ k.wrapping_mul(0x9E37_79B9);
    h = (h ^ (h >> 15)).wrapping_mul(0x85EB_CA6B);
    h = (h ^ (h >> 13)).wrapping_mul(0xC2B2_AE35);
    ((h ^ (h >> 16)) & 0xFF_FFFF) as f32 / 16_777_216.0
}

/// how many of its floors have all of their walls
pub fn fertig(t: &Trakt, s: Stand) -> usize {
    match s {
        Stand::Sohle | Stand::Waende => 0,
        Stand::Decke => t.geschosse as usize - 1,
        Stand::Dachstuhl => t.geschosse as usize,
        Stand::Skelett => 0,
    }
}

/// the openings of wall n in floor g: where doors and windows will be (as wide as their bays allow)
pub fn oeffnungen(t: &Trakt, n: usize, g: usize) -> Vec<Oeffnung> {
    let a = kirchenbau::wand(t, n).halb;
    let y = g as f32 * t.hoch;
    let zahl = ((2.0 * a - 1.0) / if n & 1 == 0 { 2.9 } else { 3.6 }) as i32;
    (0..zahl).map(|k| {
        let x = (k as f32 - 0.5 * (zahl - 1) as f32) * 2.0 * a / (zahl as f32 + 0.25);
        // (the front door in the middle; to the garden a broad one)
        let (halb, unten) = if g == 0 && n == 0 && k == zahl / 2 { (0.55, 0.0) } else if g == 0 && n == 2 && k == 0 { (1.0, 0.0) } else { (if (k + n as i32) % 3 == 1 { 0.45 } else { 0.68 }, 0.90) };
        Oeffnung { x, halb, unten: y + unten, kaempfer: y + 2.15, form: Form::Gerade }
    }).collect()
}

/// how high its walls are laid, side after side (their lines from the left to the right), what is open in them.  A frame has none
pub fn waende(wurf: u32, t: &Trakt, s: Stand) -> Vec<Seite> {
    (0..4).map(|n| {
        let w = kirchenbau::wand(t, n);
        let a = w.halb;
        let ganz = fertig(t, s);
        let voll = ganz as f32 * t.hoch;
        let mut linie: Vec<[f32; 2]> = Vec::new();
        let mut loecher: Vec<Oeffnung> = (0..ganz).flat_map(|g| oeffnungen(t, n, g)).collect();
        match s {
            Stand::Dachstuhl => {
                let quer = if t.laengs { n & 1 == 1 } else { n & 1 == 0 };
                if quer {
                    linie.extend([[-a, voll], [0.0, voll + t.dachhoch - 0.25], [a, voll]]);
                    // (a window in the gable)
                    if t.dachhoch > 2.6 {
                        for x in [-0.95f32, 0.95] {
                            loecher.push(Oeffnung { x, halb: 0.50, unten: voll + 0.55, kaempfer: voll + 1.65, form: Form::Gerade });
                        }
                    }
                } else {
                    linie.extend([[-a, voll], [a, voll]]);
                }
            }
            Stand::Skelett => linie.extend([[-a, 0.0], [a, 0.0]]),
            _ => {
                // ---- masons raise the corners first and fill in between them: steps of a course down from both ends
                let grund = voll + if ganz > 0 { DECKE } else { 0.0 };
                let salz = wurf ^ 0x5EED ^ (n as u32) << 9;
                let (unten, oben) = if s == Stand::Sohle { (0, 2) } else { (1 + (3.0 * zufall(salz, 1)) as i32, 6 + (4.5 * zufall(wurf, 2)) as i32) };
                let hoehe = |k: i32, zahl: i32| -> i32 {
                    let (l, r) = (oben - k, oben - (zahl - 1 - k));
                    l.max(r).max(unten).min(oben)
                };
                let zahl = (2.0 * a / STEIN + 0.5) as i32;
                let je = 2.0 * a / zahl as f32;
                let mut vor = i32::MIN;
                for k in 0..zahl {
                    let h = hoehe(k, zahl);
                    let (x, y) = (-a + je * k as f32, grund + h as f32 * SCHICHT);
                    if h != vor {
                        linie.push([x, y]);
                        vor = h;
                    }
                    let nach = if k + 1 < zahl { hoehe(k + 1, zahl) } else { i32::MIN };
                    if nach != h {
                        linie.push([x + je, y]);
                    }
                }
                // (an opening there is a gap in what is laid)
                for o in oeffnungen(t, n, ganz) {
                    let u = o.unten + if ganz > 0 { DECKE } else { 0.0 };
                    if an(&linie, o.x) > u + 0.05 {
                        let mut neu: Vec<[f32; 2]> = linie.iter().copied().filter(|p| p[0] <= o.x - o.halb).collect();
                        neu.extend([[o.x - o.halb, an(&linie, o.x - o.halb - 0.01)], [o.x - o.halb, u], [o.x + o.halb, u], [o.x + o.halb, an(&linie, o.x + o.halb + 0.01)]]);
                        neu.extend(linie.iter().filter(|p| p[0] >= o.x + o.halb));
                        linie = neu;
                    }
                }
            }
        }
        Seite { wand: w, linie, loecher }
    }).collect()
}

/// its slabs over the ground's: the height of their upper faces
pub fn decken(t: &Trakt, s: Stand) -> Vec<f32> {
    let zahl = match s { Stand::Sohle | Stand::Waende => 0, Stand::Decke => t.geschosse as usize - 1, Stand::Dachstuhl => t.geschosse as usize, Stand::Skelett => t.geschosse as usize };
    (1..=zahl).map(|g| g as f32 * t.hoch + DECKE).collect()
}

/// what stands under its newest slab: places in the wing's frame (along, towards the front), from .. to; a frame's columns are thick ones on every floor
pub fn stuetzen(t: &Trakt, s: Stand) -> Vec<(P, f32, f32, bool)> {
    let mut v = Vec::new();
    let (a, b) = (0.5 * t.breit, 0.5 * t.tief);
    match s {
        Stand::Decke => {
            let g = t.geschosse as usize - 2;
            let (n, m) = (((2.0 * a - 1.0) / 1.7) as i32, ((2.0 * b - 1.0) / 1.9) as i32);
            for i in 0..n {
                for k in 0..m {
                    let p = ((i as f32 - 0.5 * (n - 1) as f32) * 1.7, (k as f32 - 0.5 * (m - 1) as f32) * 1.9);
                    v.push((p, g as f32 * t.hoch + if g > 0 { DECKE } else { 0.0 }, (g + 1) as f32 * t.hoch, false));
                }
            }
        }
        Stand::Skelett => {
            let (n, m) = (((2.0 * a) / 5.4 + 0.6) as i32 + 1, ((2.0 * b) / 5.4 + 0.6) as i32 + 1);
            for g in 0..t.geschosse {
                for i in 0..n {
                    for k in 0..m {
                        let p = ((i as f32 / (n - 1) as f32 * 2.0 - 1.0) * (a - 0.22), (k as f32 / (m - 1) as f32 * 2.0 - 1.0) * (b - 0.22));
                        v.push((p, g as f32 * t.hoch + if g > 0 { DECKE } else { 0.0 }, (g + 1) as f32 * t.hoch, true));
                    }
                }
            }
        }
        _ => {}
    }
    v
}

/// a scaffold before a wall: how far off it begins, how broad it is, so high a storey of it is; how long a bay is
pub const GERUEST: [f32; 4] = [0.28, 0.80, 2.0, 2.5];

/// on a building site: a way passes so close before one of its walls that no scaffold has room (a house that is being built has no clock)
const OHNE_GERUEST: u16 = merkmal::UHR;

/// up to which height a scaffold stands before each wall (0: none)
pub fn geruest(wurf: u32, t: &Trakt, s: Stand) -> [f32; 4] {
    if t.hat(OHNE_GERUEST) { [0.0; 4] } else { geruest_plan(wurf, t, s) }
}

fn geruest_plan(wurf: u32, t: &Trakt, s: Stand) -> [f32; 4] {
    let h = t.geschosse as f32 * t.hoch;
    let auf = |h: f32| ((h / GERUEST[2]) as i32).max(1) as f32 * GERUEST[2];
    match s {
        Stand::Decke => { let q = auf(h - t.hoch + 1.0); [q, 0.0, q, 0.0] }
        // (gables: a storey higher)
        Stand::Dachstuhl => core::array::from_fn(|n| if n == 3 && zufall(wurf, 31) < 0.4 { 0.0 } else { auf(h + if (n & 1 == 1) == t.laengs { 0.55 * t.dachhoch } else { 0.4 }) }),
        Stand::Skelett => { let q = auf(h * 0.75); [q, 0.0, 0.0, 0.0] }
        _ => [0.0; 4],
    }
}

/// the upper half of a wing's colour on a finished house that is being painted or mended: a scaffold before its front, before its back
const EINGERUESTET: [u8; 2] = [14, 15];

/// up to which height such a scaffold stands before each wall of a wing (0: none)
pub fn geruest_am_haus(t: &Trakt) -> [f32; 4] {
    if t.farbe >> 4 < 14 || t.ab > 0.05 || t.hat(merkmal::ZERSTOERT) {
        return [0.0; 4];
    }
    let h = ((t.traufe() - 0.7) / GERUEST[2]).max(1.0) as i32 as f32 * GERUEST[2];
    if t.farbe >> 4 == EINGERUESTET[0] { [h, 0.0, 0.0, 0.0] } else { [0.0, 0.0, h, 0.0] }
}

/// does a scaffold before such a wall leave every way free: carriageways, drives, pavements (every half metre of it, its ends stand out a little)
pub fn geruest_frei(w: &crate::wege::Wegenetz, ort: P, wand: &Seitenwand) -> bool {
    let lang = wand.halb + 0.3;
    let n = (2.0 * lang / 0.5) as i32 + 1;
    (0..=n).all(|i| [0.1f32, 0.6, GERUEST[0] + GERUEST[1] + 0.12].iter().all(|b| {
        let p = wand.ort(lang * (2.0 * i as f32 / n as f32 - 1.0), *b);
        w.nah(ort.0 + p.0, ort.1 + p.1) > 0.02
    }))
}

/// one house in some hundred and thirty of a street has a scaffold: before its front where that leaves the street free, else before its back
pub fn einruesten(l: &mut crate::Landstrich) {
    for o in 0..l.orte.len() {
        let mut neu: Vec<(usize, u8)> = Vec::new();
        let ort = &l.orte[o];
        for (nr, h) in ort.bestand.haeuser.iter().enumerate() {
            if !matches!(h.art, Hausart::Stadthaus | Hausart::Wohnhaus | Hausart::Mehrfamilienhaus | Hausart::Villa | Hausart::Laden | Hausart::Hotel | Hausart::Gasthof | Hausart::Schule) || zufall(h.wurf, 97) > 0.0075 {
                continue;
            }
            let t = &ort.bestand.teile(h)[0];
            if t.farbe >> 4 != 0 || t.ab > 0.05 || t.traufe() < 4.8 || t.breit < 6.0 || ort.bestand.gebrannt.contains(&(nr as u32)) || t.hat(merkmal::RUND) || t.hat(merkmal::RAMPE) || t.hat(merkmal::ARKADE) {
                continue;
            }
            for (k, n) in [(0usize, 0usize), (1, 2)] {
                let w = kirchenbau::wand(t, n);
                let frei = (0..=8).all(|i| {
                    let x = w.halb * (i as f32 / 4.0 - 1.0);
                    [0.35f32, GERUEST[0] + GERUEST[1] + 0.12].iter().all(|b| {
                        let p = w.ort(x, *b);
                        let (gx, gz) = (ort.x + p.0, ort.z + p.1);
                        !ort.haeuser_bei(gx, gz).iter().any(|q| *q as usize != nr && ort.bestand.teile(&ort.bestand.haeuser[*q as usize]).iter().any(|t| { let (u, v) = t.innen(p.0, p.1); u.abs() < 0.5 * t.breit + 0.1 && v.abs() < 0.5 * t.tief + 0.1 }))
                            && !ort.bestand.teile(h)[1..].iter().any(|t| { let (u, v) = t.innen(p.0, p.1); u.abs() < 0.5 * t.breit + 0.1 && v.abs() < 0.5 * t.tief + 0.1 })
                    })
                });
                let im_streifen = |p: P, r: f32| { let (u, v) = t.innen(p.0, p.1); u.abs() < w.halb + 0.3 + r && if n == 0 { v > 0.0 } else { v < 0.0 } && v.abs() < 0.5 * t.tief + GERUEST[0] + GERUEST[1] + 0.25 + r };
                if frei && geruest_frei(&l.wege, (ort.x, ort.z), &w) && !ort.bestand.dinge.iter().any(|d| im_streifen((d.x, d.z), 0.35)) && !ort.bestand.baeume.iter().any(|b| im_streifen((b.x, b.z), 0.5)) {
                    neu.push((h.erster as usize, EINGERUESTET[k]));
                    break;
                }
            }
        }
        // (the sites' own scaffolds)
        let eng: Vec<usize> = ort.bestand.haeuser.iter().filter_map(|h| {
            let t = &ort.bestand.teile(h)[0];
            let auf = geruest_plan(h.wurf, t, Stand::von(h.art, t)?);
            (0..4).any(|n| auf[n] > 0.0 && !geruest_frei(&l.wege, (ort.x, ort.z), &kirchenbau::wand(t, n))).then_some(h.erster as usize)
        }).collect();
        for t in eng {
            l.orte[o].bestand.trakte[t].merkmale |= OHNE_GERUEST;
        }
        for (t, k) in neu {
            let t = &mut l.orte[o].bestand.trakte[t];
            t.farbe = t.farbe & 15 | k << 4;
        }
    }
}

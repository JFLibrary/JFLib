//! A place on a river stands on a terrace over it: high enough that boats go under its bridges and no street climbs a hill to get on one, out of the reach of
//! the flood.  The land's own heights (Feld) are raised there, before any way is laid, and the river between its houses is one that men have put in order: no
//! bars of gravel, both banks steep.  Whoever asks for the ground needs not know of it.

use crate::bruecken::ROHR;
use crate::form::Feld;
use crate::lot;
use crate::noise::{smooth, sqrt_fast};
use crate::orte::{Ort, OrtArt};
use crate::wasser::Wasser;
use crate::Werk;
use alloc::vec::Vec;

/// so high over the water the ground lies behind the bank: where boats go, at a stream, at a brook that goes through a pipe (m)
pub const HOCH: [f32; 3] = [4.0, 2.2, 1.3];
/// so far from the bank it stays as high; from there on it comes down, one in so many
const BREIT: [f32; 3] = [75.0, 40.0, 14.0];
const FALL: f32 = 0.014;

/// which of the three a water is
fn stufe(boote: bool, halb: f32) -> usize {
    if boote { 0 } else if halb > ROHR { 1 } else { 2 }
}

/// raises the ground of all places that lie at running water; their rivers get steep even banks
pub fn anlegen(f: &Feld, w: &Wasser, orte: &[Ort], werk: &Werk) -> (Feld, Wasser) {
    let mut wasser = w.clone();
    let mut feld = f.clone();
    let orte: Vec<&Ort> = orte.iter().filter(|o| matches!(o.art, OrtArt::Grossstadt | OrtArt::Stadt | OrtArt::Dorf | OrtArt::Weiler)).collect();
    let teile = werk.alle(orte.len(), &|n| {
        let o = orte[n];
        let r = 1.25 * o.radius + 40.0;
        // ---- the pieces of running water that matter to it: by the water they belong to
        let mut laeufe: Vec<(u32, usize)> = Vec::new();
        for (i, l) in w.laeufe.iter().enumerate() {
            let q = lot(o.x, o.z, l.a.0, l.a.1, l.b.0, l.b.1);
            if q[0] < (r + 340.0) * (r + 340.0) {
                laeufe.push((w.laufarten[i].band, i));
            }
        }
        laeufe.sort_unstable();
        // ---- the river in it
        let innen: Vec<usize> = laeufe.iter().map(|l| l.1).filter(|&i| {
            let l = &w.laeufe[i];
            let q = lot(o.x, o.z, l.a.0, l.a.1, l.b.0, l.b.1);
            q[0] < o.radius * o.radius
        }).collect();
        // ---- the ground
        let mut neu: Vec<(usize, f32)> = Vec::new();
        if laeufe.is_empty() {
            return (innen, neu);
        }
        let (i0, j0) = (f.knoten(o.x - r, o.z - r), f.knoten(o.x + r, o.z + r));
        for j in i0 / f.nx..=j0 / f.nx {
            for i in i0 % f.nx..=j0 % f.nx {
                let (x, z) = (f.x(i), f.z(j));
                let vom = sqrt_fast((x - o.x) * (x - o.x) + (z - o.z) * (z - o.z));
                let mut k = smooth(1.25 * o.radius + 40.0, 0.92 * o.radius, vom);
                if k <= 0.0 {
                    continue;
                }
                // (a lake has its own shore)
                if let Some((d, _)) = w.see(x, z) {
                    k *= smooth(25.0, 130.0, d);
                }
                let h = f.v[j * f.nx + i];
                let mut soll = f32::MIN;
                let mut a = 0;
                while a < laeufe.len() {
                    // (of every water its nearest piece)
                    let band = laeufe[a].0;
                    let mut best = (f32::MAX, 0usize, 0.0f32);
                    while a < laeufe.len() && laeufe[a].0 == band {
                        let l = &w.laeufe[laeufe[a].1];
                        let q = lot(x, z, l.a.0, l.a.1, l.b.0, l.b.1);
                        if q[0] < best.0 {
                            best = (q[0], laeufe[a].1, q[1]);
                        }
                        a += 1;
                    }
                    let l = &w.laeufe[best.1];
                    let halb = l.halb[0] + (l.halb[1] - l.halb[0]) * best.2;
                    let y = l.y[0] + (l.y[1] - l.y[0]) * best.2;
                    let n = stufe(w.boote(best.1), halb);
                    let d = sqrt_fast(best.0) - halb;
                    soll = soll.max(y + HOCH[n] - FALL * (d - BREIT[n]).max(0.0));
                }
                // (no more than a terrace is high: beside a canal that lies on a bank the valley stays where it is)
                let hub = (soll - h).clamp(0.0, HOCH[0] + 0.4) * k;
                if hub > 0.02 {
                    neu.push((j * f.nx + i, h + hub));
                }
            }
        }
        (innen, neu)
    });
    for (innen, neu) in teile {
        for i in innen {
            wasser.einfassen(i);
        }
        for (i, h) in neu {
            feld.v[i] = feld.v[i].max(h);
        }
    }
    (feld, wasser)
}

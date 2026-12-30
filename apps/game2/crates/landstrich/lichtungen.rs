//! The clearings of the woods: each a place somebody or something made.  A meadow for the deer by a brook or where two ways meet, a hilltop too dry for
//! trees, a wet hollow, where a storm went through, where the trees were felled last winter, where young ones have been planted.  Few, mostly smaller than
//! a football field or two, never with a straight side; the cover (`Fluren::decke`) knows them, trees and what lies about ask for their kind.

use crate::form::Feld;
use crate::gelaende::Landschaft;
use crate::math::{exp, sqrt};
use crate::netz::Netz;
use crate::noise::{floor_i, grad, hash2, sin_cos};
use crate::rng::Rng;
use crate::typen::{Decke, P};
use crate::wasser::Wasser;
use crate::{vom_platz, Verzeichnis, Werk, X0, X1, Z0, Z1};
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Lichtart {
    /// grass, mown once a year for the deer
    Wildwiese,
    /// a dry top: grass, broom, a bent pine, stones
    Kuppe,
    /// a wet hollow with black pools
    Moorauge,
    /// felled: stumps, brushwood, some tree left for its seed
    Kahlschlag,
    /// planted: rows of young trees
    Kultur,
    /// laid down by a storm, all one way
    Windwurf,
}

#[derive(Clone, Copy, Debug)]
pub struct Lichtung {
    pub art: Lichtart,
    pub mitte: P,
    /// as wide as a circle of its size is (m)
    pub r: f32,
    /// the way it is longer, how much
    pub hin: P,
    pub streck: f32,
    pub wurf: u32,
}

crate::ablage::ablegbar!(Lichtung { art, mitte, r, hin, streck, wurf });

/// at most so many `r` a clearing reaches from its middle
const WEIT: f32 = 1.58;

impl Lichtung {
    /// how far inside its edge a place lies (m; below 0: outside)
    pub fn tiefe(&self, x: f32, z: f32) -> f32 {
        let (dx, dz) = (x - self.mitte.0, z - self.mitte.1);
        let (u, v) = ((dx * self.hin.0 + dz * self.hin.1) / self.streck, (dz * self.hin.0 - dx * self.hin.1) * self.streck);
        let l = sqrt(u * u + v * v).max(0.01);
        let (c, s) = (u / l, v / l);
        let (c2, s2) = (c * c - s * s, 2.0 * c * s);
        let (c3, s3) = (c2 * c - s2 * s, s2 * c + c2 * s);
        let (c5, s5) = (c3 * c2 - s3 * s2, s3 * c2 + c3 * s2);
        let a = |k: u32| crate::noise::unit(self.wurf, k) * 2.0 - 1.0;
        // (bays and tongues: great ones by its shape, small ones by the waves of the ground)
        let form = 1.0 + 0.14 * (a(0) * c2 + a(1) * s2) + 0.17 * (a(2) * c3 + a(3) * s3) + 0.09 * (a(4) * c5 + a(5) * s5);
        self.r * form + 6.0 * grad(x / 27.0, z / 27.0, self.wurf) + 2.5 * grad(x / 9.0, z / 9.0, self.wurf) - l
    }

    pub fn weit(&self) -> f32 {
        self.r * WEIT * self.streck
    }

    pub fn decke(&self) -> Decke {
        match self.art {
            Lichtart::Wildwiese | Lichtart::Kuppe => Decke::Wiese,
            Lichtart::Moorauge => Decke::Moor,
            _ => Decke::Kahlschlag,
        }
    }
}

/// one in most squares of a kilometre that lie in a wood
const JE: f32 = 1000.0;

/// `wald`: is a place wood
pub(crate) fn planen(f: &Feld, w: &Wasser, l: &Landschaft, netz: &Netz, salz: u32, wald: &(dyn Fn(P) -> Option<Decke> + Sync), werk: &Werk) -> Vec<Lichtung> {
    let (nx, nz) = (((X1 - X0) / JE) as i32, ((Z1 - Z0) / JE) as i32);
    werk.alle((nx * nz) as usize, &|n| {
        let (i, k) = (n as i32 % nx, n as i32 / nx);
        let h = hash2(i, k, salz ^ 0x6F1);
        let mut r = Rng::new(h as u64 ^ 0x11C4_7E55);
        if r.next_f32() > 0.55 {
            return None;
        }
        // ---- how large: mostly half a hectare, now and then three
        let ha = if r.chance(0.035) { r.range_f32(1.6, 2.9) } else { let u = r.next_f32(); 0.18 + 1.25 * u * u };
        let radius = sqrt(ha * 1.0e4 / core::f32::consts::PI);
        // ---- the best of some places: by a brook, on a top, at a way
        let mut best: Option<(f32, P, Lichtart, bool)> = None;
        for _ in 0..12 {
            let p = (X0 + (i as f32 + r.next_f32()) * JE, Z0 + (k as f32 + r.next_f32()) * JE);
            let wurf = (r.next_f32(), r.next_f32());
            let Some(d) = wald(p) else { continue };
            if vom_platz(p.0, p.1) < 3300.0 || crate::jenseits(p.0) || w.nass(p.0, p.1, 4.0) {
                continue;
            }
            // (trees all round it)
            let rand = 1.55 * radius + 28.0;
            if !(0..14).all(|q| { let (s, c) = sin_cos(q as f32 * 0.448_799); wald((p.0 + rand * c, p.1 + rand * s)).is_some() }) {
                continue;
            }
            let y = f.spline(p.0, p.1);
            let um = (0..8).map(|q| { let (s, c) = sin_cos(q as f32 * core::f32::consts::FRAC_PI_4); f.spline(p.0 + 170.0 * c, p.1 + 170.0 * s) }).sum::<f32>() / 8.0;
            let steil = f.neigung(p.0, p.1, 30.0);
            if steil > 0.34 {
                continue;
            }
            let bach = w.fluss(p.0, p.1).is_some_and(|q| q[0] < 0.8 * radius);
            let weg = netz.nah(p.0, p.1, 0.0) < 0.7 * radius;
            let nass = l.boden(p.0, p.1).naesse;
            let (wert, art) = if bach {
                (2.0, Lichtart::Wildwiese)
            } else if nass > 0.50 && steil < 0.06 {
                (1.6, Lichtart::Moorauge)
            } else if y - um > 5.0 && wurf.0 < 0.30 {
                (1.8, Lichtart::Kuppe)
            } else if weg {
                (1.5, if wurf.0 < 0.45 { Lichtart::Wildwiese } else if wurf.0 < 0.75 { Lichtart::Kahlschlag } else { Lichtart::Kultur })
            } else {
                (1.0, match wurf.0 {
                    v if v < if d == Decke::Nadelwald { 0.40 } else { 0.12 } => Lichtart::Windwurf,
                    v if v < 0.62 => Lichtart::Kultur,
                    v if v < 0.84 => Lichtart::Kahlschlag,
                    _ => Lichtart::Wildwiese,
                })
            };
            let wert = wert + 1.2 * wurf.1;
            if best.is_none_or(|b| wert > b.0) {
                best = Some((wert, p, art, steil > 0.05));
            }
        }
        let (_, mitte, art, hang) = best?;
        // (along the slope, else any way; a storm's is the longest)
        let hin = if hang {
            let (dx, dz) = (f.spline(mitte.0 + 30.0, mitte.1) - f.spline(mitte.0 - 30.0, mitte.1), f.spline(mitte.0, mitte.1 + 30.0) - f.spline(mitte.0, mitte.1 - 30.0));
            let g = sqrt(dx * dx + dz * dz).max(1.0e-3);
            (-dz / g, dx / g)
        } else {
            let (s, c) = sin_cos(r.range_f32(0.0, core::f32::consts::TAU));
            (c, s)
        };
        let streck = sqrt(match art { Lichtart::Windwurf => r.range_f32(1.4, 2.2), Lichtart::Kuppe | Lichtart::Moorauge => r.range_f32(1.0, 1.35), _ => r.range_f32(1.05, 1.8) });
        let r = if art == Lichtart::Moorauge { radius.min(38.0) } else { radius };
        Some(Lichtung { art, mitte, r, hin, streck, wurf: hash2(i, k, salz ^ 0x6F2) })
    }).into_iter().flatten().collect()
}

pub(crate) fn verzeichnis(v: &[Lichtung]) -> Verzeichnis {
    Verzeichnis::mit(200.0, &v.iter().map(|l| { let r = l.weit() + 10.0; [l.mitte.0 - r, l.mitte.1 - r, l.mitte.0 + r, l.mitte.1 + r] }).collect::<Vec<_>>())
}

/// a number between 0 and 1, all alike often, that changes slowly over `lang` m; `r` (0 .. 1): what each place has of its own
pub(crate) fn rang(salz: u32, x: f32, z: f32, lang: f32, r: f32) -> f32 {
    let n = grad(x / lang, z / lang, salz) + 0.5 * grad(2.0 * x / lang + 9.7, 2.0 * z / lang + 3.1, salz ^ 0x55);
    // (the waves are about normal, a quarter wide)
    let t = 6.4 * n + 1.5 * (r - 0.5);
    1.0 / (1.0 + exp(-t))
}

/// the squares of a raster (from `x0`, `z0`, `je` m wide) some of these may reach into
pub(crate) fn kasten(l: &Lichtung, mehr: f32, x0: f32, z0: f32, je: f32, nx: usize, nz: usize) -> [usize; 4] {
    let r = l.weit() + mehr;
    let i = |v: f32, n: usize| floor_i(v / je).clamp(0, n as i32 - 1) as usize;
    [i(l.mitte.0 - r - x0, nx), i(l.mitte.1 - r - z0, nz), i(l.mitte.0 + r - x0, nx), i(l.mitte.1 + r - z0, nz)]
}

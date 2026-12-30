//! Lakes and the sea: their shores are the relief's own contours, as rings of points; how far a place is from the nearest shore a raster says from
//! afar and the shore's own pieces near by.

use crate::flusslauf::{weit, P};
use crate::form::{naechste, Feld};
use crate::noise::{grad, smooth, sqrt_fast};
use crate::umriss::{ausduennen, flaeche, ring_runden, ringe, Korb};
use crate::{lot, Werk};
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// what a lake is
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Seeart {
    Meer,
    /// the ice left it, or it lies in a hollow of the land
    See,
    /// in a volcano's crater
    Maar,
    /// high in the mountains
    Bergsee,
    /// dark, in a bog
    Moorsee,
    /// a bend its river left
    Altarm,
    /// behind a wall across a valley
    Stausee,
    /// behind a small dam
    Teich,
    /// a pond of a village, a park, a moat, a pool in a quarry (weiher.rs)
    Weiher,
    /// a basin with a kerb of stone on a square, in a palace's garden
    Zierbecken,
}

impl Seeart {
    /// a water men dug in a place: no lake with jetties, boats, a name
    pub fn im_ort(self) -> bool {
        matches!(self, Seeart::Weiher | Seeart::Zierbecken)
    }
}

/// a lake
#[derive(Clone, Debug)]
pub struct See {
    /// a place in it far from its shores
    pub x: f32,
    pub z: f32,
    /// as large as a circle with this radius
    pub r: f32,
    /// its level
    pub y: f32,
    pub salz: u32,
    pub art: Seeart,
    pub name: String,
    /// its shore, a closed ring (the first point does not come again); at the region's rim the sea's ring goes along the rim
    pub rand: Vec<P>,
    pub inseln: Vec<Vec<P>>,
    /// m2
    pub flaeche: f32,
    /// its deepest place under the level
    pub tief: f32,
    /// [x0, z0, x1, z1]
    pub kasten: [f32; 4],
}

impl See {
    /// how brown its water is (0 .. 1): a pool in a bog as tea, a great lake that has a bog on its shore hardly
    pub fn braun(&self) -> f32 {
        if self.art == Seeart::Moorsee { 1.0 - 0.80 * crate::noise::smooth(20_000.0, 160_000.0, self.flaeche) } else { 0.0 }
    }

    /// the shore from the middle in the direction (c, s): where it is first met
    pub fn ufer(&self, c: f32, s: f32) -> f32 {
        let mut best = f32::MAX;
        for i in 0..self.rand.len() {
            let (a, b) = (self.rand[i], self.rand[(i + 1) % self.rand.len()]);
            let (ax, az, bx, bz) = (a.0 - self.x, a.1 - self.z, b.0 - self.x, b.1 - self.z);
            let (p, q) = (ax * s - az * c, bx * s - bz * c);
            if (p > 0.0) != (q > 0.0) {
                let t = p / (p - q);
                let d = (ax + (bx - ax) * t) * c + (az + (bz - az) * t) * s;
                if d > 0.0 {
                    best = best.min(d);
                }
            }
        }
        if best < f32::MAX { best } else { self.r }
    }

    /// how deep it is so far from its shore (m)
    pub fn tiefe(&self, d: f32) -> f32 {
        let (steil, unten): (f32, f32) = match self.art {
            Seeart::Meer => (0.012, 9.0),
            Seeart::Teich => (0.14, 1.9),
            Seeart::Altarm => (0.16, 1.7),
            Seeart::Moorsee => (0.40, 2.2),
            Seeart::Stausee | Seeart::Maar | Seeart::Bergsee => (0.30, 18.0),
            Seeart::See => (0.075, 7.0),
            Seeart::Weiher => (0.26, 2.3),
            // (its kerb stands on ground that no grid shows steeper)
            Seeart::Zierbecken => return (0.03 + 0.35 * d).min(0.9),
        };
        (0.12 + steil * d).min(unten.min(self.tief.max(1.0)))
    }

    pub fn ring_setzen(&mut self) {
        let mut k = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for p in &self.rand {
            k = [k[0].min(p.0), k[1].min(p.1), k[2].max(p.0), k[3].max(p.1)];
        }
        self.kasten = k;
        self.flaeche = flaeche(&self.rand).abs() - self.inseln.iter().map(|r| flaeche(r).abs()).sum::<f32>();
        self.r = sqrt_fast(self.flaeche.max(1.0) / core::f32::consts::PI);
    }
}

/// the shore of a lake of the field: `nr` its number in `an` (which lake covers a node).  `grenze`: it stops at this line (a dam: the lake lies left of a -> b)
pub fn ufer_ziehen(f: &Feld, an: &[u16], nr: u16, y: f32, kasten: [usize; 4], grenze: Option<(P, P)>, salz: u32) -> Option<(Vec<P>, Vec<Vec<P>>)> {
    let (i0, j0) = (kasten[0].saturating_sub(3), kasten[1].saturating_sub(3));
    let (i1, j1) = ((kasten[2] + 3).min(f.nx - 1), (kasten[3] + 3).min(f.nz - 1));
    let (nx, nz) = (i1 - i0 + 3, j1 - j0 + 3);
    let mut v = vec![40.0f32; nx * nz];
    for j in j0..=j1 {
        for i in i0..=i1 {
            // (its own nodes and those beside them: another hollow near by is another lake)
            let nah = (j.saturating_sub(1)..=(j + 1).min(f.nz - 1)).any(|b| (i.saturating_sub(1)..=(i + 1).min(f.nx - 1)).any(|a| an[b * f.nx + a] == nr));
            if !nah {
                continue;
            }
            let (x, z) = (f.x(i), f.z(j));
            let mut h = f.spline(x, z) - y + 0.22 * grad(x / 90.0, z / 90.0, salz ^ 0x5A) + 0.10 * grad(x / 37.0, z / 37.0, salz ^ 0x5B);
            if an[j * f.nx + i] == nr {
                h = h.min(-0.02);
            }
            if let Some((a, b)) = grenze {
                let (ex, ez) = (b.0 - a.0, b.1 - a.1);
                let l = sqrt_fast(ex * ex + ez * ez).max(1.0);
                let quer = (ex * (z - a.1) - ez * (x - a.0)) / l;
                let laengs = ((x - a.0) * ex + (z - a.1) * ez) / l;
                if laengs > -60.0 && laengs < l + 60.0 && quer < 0.0 && quer > -90.0 {
                    h = h.max(-quer * 0.2);
                }
            }
            v[(j - j0 + 1) * nx + i - i0 + 1] = h;
        }
    }
    let o = (f.x(i0) - f.schritt, f.z(j0) - f.schritt);
    let mut r = ringe(&v, nx, nz, f.schritt, o);
    let gross = (0..r.len()).max_by(|&a, &b| flaeche(&r[a]).abs().total_cmp(&flaeche(&r[b]).abs()))?;
    let mut rand = r.swap_remove(gross);
    let vz = flaeche(&rand) > 0.0;
    // (what turns the other way is an island in it)
    let mut inseln: Vec<Vec<P>> = r.into_iter().filter(|q| (flaeche(q) > 0.0) != vz && flaeche(q).abs() > 900.0).collect();
    ausduennen(&mut rand, 0.35 * f.schritt);
    ring_runden(&mut rand, 3);
    for i in &mut inseln {
        ausduennen(i, 0.35 * f.schritt);
        ring_runden(i, 2);
    }
    (rand.len() > 5).then_some((rand, inseln))
}

const SEE_M: f32 = 50.0;

/// where the shores are
#[derive(Clone, Debug, Default)]
pub struct Seekarte {
    nx: usize,
    nz: usize,
    /// a node's distance from the nearest shore (dm; < 0: in the water), whose shore that is
    d: Vec<i16>,
    wer: Vec<u16>,
    kanten: Vec<(P, P, u16)>,
    korb: Korb,
}

crate::ablage::ablegbar!(Seekarte { nx, nz, d, wer, kanten, korb });

impl Seekarte {
    pub fn neu(seen: &[See], werk: &Werk) -> Seekarte {
        if seen.is_empty() {
            return Seekarte::default();
        }
        let mut kanten: Vec<(P, P, u16)> = Vec::new();
        let (mut orte, mut deren) = (Vec::new(), Vec::new());
        for (n, s) in seen.iter().enumerate() {
            for r in core::iter::once(&s.rand).chain(&s.inseln) {
                for i in 0..r.len() {
                    let (a, b) = (r[i], r[(i + 1) % r.len()]);
                    // (a long straight piece in parts)
                    let teile = (weit(a, b) / 45.0) as usize + 1;
                    for t in 0..teile {
                        let p = |t: usize| { let t = t as f32 / teile as f32; (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t) };
                        deren.push(kanten.len() as u32);
                        orte.push(p(t));
                        kanten.push((p(t), p(t + 1), n as u16));
                    }
                }
            }
        }
        let g = Feld::masse(SEE_M);
        let nah = naechste(&g, &orte);
        // ---- in the water or not: line by line (even and odd)
        let zeilen = werk.alle(g.nz, &|j| {
            let z = g.z(j) + 0.013;
            let mut drin = vec![0u16; g.nx];
            for (n, s) in seen.iter().enumerate() {
                if z < s.kasten[1] || z > s.kasten[3] {
                    continue;
                }
                let mut schnitt: Vec<f32> = Vec::new();
                for r in core::iter::once(&s.rand).chain(&s.inseln) {
                    for i in 0..r.len() {
                        let (a, b) = (r[i], r[(i + 1) % r.len()]);
                        if (a.1 > z) != (b.1 > z) {
                            schnitt.push(a.0 + (b.0 - a.0) * (z - a.1) / (b.1 - a.1));
                        }
                    }
                }
                schnitt.sort_unstable_by(f32::total_cmp);
                for w in schnitt.chunks_exact(2) {
                    let i0 = ((w[0] - g.x(0)) / SEE_M).max(0.0) as usize;
                    for (i, d) in drin.iter_mut().enumerate().skip(i0) {
                        let x = g.x(i);
                        if x > w[1] {
                            break;
                        }
                        if x >= w[0] {
                            *d = n as u16 + 1;
                        }
                    }
                }
            }
            let mut aus = Vec::with_capacity(g.nx);
            for (i, &da) in drin.iter().enumerate() {
                let (x, z) = (g.x(i), g.z(j));
                let k = nah[j * g.nx + i] as usize;
                let e = deren[k] as usize;
                let mut d = f32::MAX;
                for q in [e.wrapping_sub(1), e] {
                    if let Some(k) = kanten.get(q) {
                        d = d.min(lot(x, z, k.0.0, k.0.1, k.1.0, k.1.1)[0]);
                    }
                }
                let d = (10.0 * sqrt_fast(d)).min(32_000.0);
                aus.push(if da != 0 { (-d as i16, da - 1) } else { (d as i16, kanten[e].2) });
            }
            aus
        }).concat();
        let korb = Korb::neu(100.0, kanten.len(), &|n| {
            let k = &kanten[n];
            [k.0.0.min(k.1.0) - 78.0, k.0.1.min(k.1.1) - 78.0, k.0.0.max(k.1.0) + 78.0, k.0.1.max(k.1.1) + 78.0]
        });
        Seekarte { nx: g.nx, nz: g.nz, d: zeilen.iter().map(|z| z.0).collect(), wer: zeilen.iter().map(|z| z.1).collect(), kanten, korb }
    }

    /// how far the nearest shore is (< 0: in the water; good up to some 3 km), whose it is
    #[inline]
    pub fn an(&self, x: f32, z: f32) -> Option<(f32, u16)> {
        if self.nx == 0 {
            return None;
        }
        let gx = ((x - crate::X0 + crate::RAND) / SEE_M).clamp(0.0, (self.nx - 1) as f32 - 0.001);
        let gz = ((z - crate::Z0 + crate::RAND) / SEE_M).clamp(0.0, (self.nz - 1) as f32 - 0.001);
        let (i, j) = (gx as usize, gz as usize);
        let (u, v) = (gx - i as f32, gz - j as f32);
        let k = j * self.nx + i;
        let q = k + usize::from(u > 0.5) + if v > 0.5 { self.nx } else { 0 };
        let fern = || {
            let d = |n: usize| self.d[n] as f32;
            0.1 * ((d(k) * (1.0 - u) + d(k + 1) * u) * (1.0 - v) + (d(k + self.nx) * (1.0 - u) + d(k + self.nx + 1) * u) * v)
        };
        if (self.d[q] as i32).abs() > 780 {
            return Some((fern(), self.wer[q]));
        }
        // ---- near by: the shore's own pieces
        let best = naechste_kante(&self.kanten, self.korb.an(x, z), x, z, 0.0);
        // (farther than the pieces are kept for: between the raster's nodes, not the next one's value, else the bed has a step there)
        if best.0 > 78.0 * 78.0 {
            return Some((fern(), self.wer[q]));
        }
        let d = sqrt_fast(best.0);
        Some((if best.1 > 0.0 { -d } else { d }, best.2))
    }
}

/// so far outside its shore the pond of a place is known (m)
pub const WEIHER_AB: f32 = 64.0;

/// where the shores of the places' ponds are: only near by, they are small
#[derive(Clone, Debug, Default)]
pub struct Weiherkarte {
    /// the first of them in Wasser::seen
    pub erster: u32,
    kanten: Vec<(P, P, u16)>,
    korb: Korb,
}

crate::ablage::ablegbar!(Weiherkarte { erster, kanten, korb });

impl Weiherkarte {
    pub fn neu(seen: &[See], erster: usize) -> Weiherkarte {
        let mut kanten: Vec<(P, P, u16)> = Vec::new();
        for (n, s) in seen.iter().enumerate().skip(erster) {
            for r in core::iter::once(&s.rand).chain(&s.inseln) {
                kanten.extend((0..r.len()).map(|i| (r[i], r[(i + 1) % r.len()], n as u16)));
            }
        }
        // (as far as the middle of the largest park's pond lies from its shore)
        let korb = if kanten.is_empty() { Korb::default() } else {
            Korb::neu(160.0, kanten.len(), &|n| { let k = &kanten[n]; let r = 100.0; [k.0.0.min(k.1.0) - r, k.0.1.min(k.1.1) - r, k.0.0.max(k.1.0) + r, k.0.1.max(k.1.1) + r] })
        };
        Weiherkarte { erster: erster as u32, kanten, korb }
    }

    /// how far the nearest pond's shore is (< 0: in the water), whose it is; None: farther than WEIHER_AB
    #[inline]
    pub fn an(&self, x: f32, z: f32) -> Option<(f32, u16)> {
        let nah = self.korb.an(x, z);
        if nah.is_empty() {
            return None;
        }
        let best = naechste_kante(&self.kanten, nah, x, z, 0.002);
        let d = sqrt_fast(best.0);
        if best.1 > 0.0 { Some((-d, best.2)) } else { (d < WEIHER_AB).then_some((d, best.2)) }
    }
}

/// the piece of a shore nearest to a place: the distance's square, on which side of it (> 0: in the water), whose it is.  The side of the nearest says
/// whether it is water; at a corner the one that is passed more squarely (`grob`: how far, as a part of the square, two may differ that end in one corner:
/// a right angle's edge goes straight on past it, and far off the last bits of its place decide)
#[inline]
fn naechste_kante(kanten: &[(P, P, u16)], welche: &[u32], x: f32, z: f32, grob: f32) -> (f32, f32, u16) {
    let mut best = (f32::MAX, 0.0f32, 0u16);
    for &n in welche {
        let k = &kanten[n as usize];
        let l = lot(x, z, k.0.0, k.0.1, k.1.0, k.1.1);
        let gleich = 0.02 + grob * (20.0 + l[0]);
        if l[0] > best.0 + gleich {
            continue;
        }
        let quer = l[2] / weit(k.0, k.1).max(0.01);
        if l[0] < best.0 - gleich || quer.abs() > best.1.abs() {
            best = (l[0].min(best.0), quer, k.2);
        }
    }
    best
}

/// rings turned so that the water lies on their left as Seekarte wants it (islands the other way)
pub fn richten(s: &mut See) {
    if flaeche(&s.rand) < 0.0 {
        s.rand.reverse();
    }
    for i in &mut s.inseln {
        if flaeche(i) > 0.0 {
            i.reverse();
        }
    }
}

/// a line with a width that ends in points becomes a ring
pub fn sichel(p: &[P], halb: f32, salz: u32) -> Vec<P> {
    let n = p.len();
    let mut links = Vec::with_capacity(2 * n);
    let mut rechts = Vec::with_capacity(n);
    for i in 0..n {
        let r = crate::flusslauf::richtung(p, i);
        let t = i as f32 / (n - 1) as f32;
        let b = halb * (smooth(0.0, 0.16, t) * smooth(1.0, 0.84, t)).max(0.12) * (1.0 + 0.25 * grad(i as f32 * 0.35, 0.5, salz));
        links.push((p[i].0 - r.1 * b, p[i].1 + r.0 * b));
        rechts.push((p[i].0 + r.1 * b, p[i].1 - r.0 * b));
    }
    rechts.reverse();
    links.append(&mut rechts);
    links
}

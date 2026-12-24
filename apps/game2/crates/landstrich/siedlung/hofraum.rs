//! What lies between the houses: the open ground of a block is looked at as squares, the largest free rectangles in it get a use one after the other (a
//! row of garages, a workshop's yard, cars, a playground, a green with washing lines, fenced gardens, bins), until no piece is left without one.
//!
//!   Raum       the free squares of a polygon, the largest rectangle in them
//!   fuellen    a yard's uses by what kind of block it is
//!   hofgarten  the garden behind a house on its own plot: hedges, a shed at its end, beds, a table

use super::bau::{Bau, Kiste};
use super::geo::*;
use super::haus::*;
use super::parzellen::Parzelle;
use super::viertel::parkplatz;
use crate::typen::*;
use alloc::vec;
use alloc::vec::Vec;

/// a square's side (m)
const JE: f32 = 1.4;

/// a rectangle: its middle, along its long side, half its sides
#[derive(Clone, Copy, Debug)]
pub struct Recht {
    pub m: P,
    pub u: P,
    pub a: f32,
    pub b: f32,
}

impl Recht {
    pub fn ort(&self, x: f32, y: f32) -> P {
        hin(hin(self.m, self.u, x), innen(self.u), y)
    }

    pub fn ecken(&self) -> Vec<P> {
        eckig(self.m, self.u, 2.0 * self.a, 2.0 * self.b).to_vec()
    }

    fn enger(&self, d: f32) -> Recht {
        Recht { a: (self.a - d).max(0.3), b: (self.b - d).max(0.3), ..*self }
    }

    /// from .. to along and across
    fn teil(&self, x: [f32; 2], y: [f32; 2]) -> Vec<P> {
        richtig(vec![self.ort(x[0], y[0]), self.ort(x[1], y[0]), self.ort(x[1], y[1]), self.ort(x[0], y[1])])
    }
}

pub struct Raum {
    u: P,
    v: P,
    o: P,
    /// the first square that is kept (across, along); `nx`, `nz`: how many
    von: (usize, usize),
    nx: usize,
    nz: usize,
    frei: Vec<bool>,
}

impl Raum {
    /// `rand` inside the polygon's edge, `haus` from houses, `weg` from streets and drives
    pub fn neu(bau: &Bau, p: &[P], u: P, rand: f32, haus: f32, weg: f32) -> Raum {
        Raum::bei(bau, p, u, rand, haus, weg, None)
    }

    /// the same, only what lies within so many metres of one of these places (what is farther off is not even looked at)
    pub fn bei(bau: &Bau, p: &[P], u: P, rand: f32, haus: f32, weg: f32, nur: Option<(&[P], f32)>) -> Raum {
        let v = innen(u);
        let (mut a, mut b, mut c, mut d) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for q in p {
            let (x, y) = (skalar(*q, u), skalar(*q, v));
            (a, b, c, d) = (a.min(x), b.max(x), c.min(y), d.max(y));
        }
        let (nx, nz) = ((((b - a) / JE) as usize).clamp(1, 400), (((d - c) / JE) as usize).clamp(1, 400));
        let o = plus(mal(u, 0.5 * (a + b) - 0.5 * nx as f32 * JE), mal(v, 0.5 * (c + d) - 0.5 * nz as f32 * JE));
        // (the part of its squares that is needed: the squares themselves stay where they are)
        let (mut von, mut bis) = ((0usize, 0usize), (nx, nz));
        if let Some((orte, weit)) = nur {
            let (mut e, mut f) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
            for q in orte {
                let d = minus(*q, o);
                let q = (skalar(d, u) / JE, skalar(d, v) / JE);
                (e, f) = ((e.0.min(q.0), e.1.min(q.1)), (f.0.max(q.0), f.1.max(q.1)));
            }
            let g = weit / JE + 2.0;
            von = (((e.0 - g).max(0.0) as usize).min(nx - 1), ((e.1 - g).max(0.0) as usize).min(nz - 1));
            bis = (((f.0 + g).max(0.0) as usize + 1).clamp(von.0 + 1, nx), ((f.1 + g).max(0.0) as usize + 1).clamp(von.1 + 1, nz));
        }
        let (nx, nz) = (bis.0 - von.0, bis.1 - von.1);
        let mut r = Raum { u, v, o, von, nx, nz, frei: vec![false; nx * nz] };
        // ---- inside of the polygon, row by row; then what is in the way is struck out: its edge, houses, streets
        let innen_p: Vec<P> = p.iter().map(|q| { let d = minus(*q, o); (skalar(d, u) / JE, skalar(d, v) / JE) }).collect();
        for k in 0..nz {
            let y = (k + von.1) as f32 + 0.5;
            let mut x: Vec<f32> = Vec::new();
            for i in 0..p.len() {
                let (a, b) = (innen_p[i], innen_p[(i + 1) % p.len()]);
                if (a.1 > y) != (b.1 > y) {
                    x.push(a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0));
                }
            }
            x.sort_unstable_by(f32::total_cmp);
            for w in x.chunks_exact(2) {
                for i in 0..nx {
                    let x = (i + von.0) as f32 + 0.5;
                    r.frei[k * nx + i] |= x > w[0] && x < w[1];
                }
            }
        }
        for i in 0..p.len() {
            r.strich(p[i], p[(i + 1) % p.len()], rand);
        }
        let k = p.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |k, q| [k[0].min(q.0), k[1].min(q.1), k[2].max(q.0), k[3].max(q.1)]);
        bau.kisten_in(k, haus, &mut |q| r.nimm(&Recht { m: q.m, u: q.u, a: q.a, b: q.b }, haus));
        bau.wege_in(k, weg, &mut |a, b, h| r.strich(a, b, h + weg));
        if let Some((orte, weit)) = nur {
            r.nur_nahe(orte, weit);
        }
        // ---- water, the region's own ways: asked for only where they are near
        let m = (0.5 * (k[0] + k[2]), 0.5 * (k[1] + k[3]));
        let halb = 0.5 * laenge((k[2] - k[0], k[3] - k[1]));
        let wege = (bau.a.wege)(m.0, m.1) < halb + 1.5;
        for i in 0..nx * nz {
            if r.frei[i] {
                let q = r.ort(i % nx, i / nx);
                r.frei[i] = (bau.boden.wasser(q) > 2.0 * bau.boden.je + 3.0 || (bau.a.wasser)(q.0, q.1) > 3.0) && (!wege || (bau.a.wege)(q.0, q.1) > 1.0);
            }
        }
        r
    }

    /// not free: within `h` of a line from a to b
    fn strich(&mut self, a: P, b: P, h: f32) {
        let q = |p: P| { let d = minus(p, self.o); (skalar(d, self.u) / JE - 0.5, skalar(d, self.v) / JE - 0.5) };
        let (a, b, h) = (q(a), q(b), h / JE);
        let ab = |v: f32| (v.max(0.0)) as usize;
        let (x0, x1, y0, y1) = (a.0.min(b.0) - h, a.0.max(b.0) + h, a.1.min(b.1) - h, a.1.max(b.1) + h);
        if x1 < 0.0 || y1 < 0.0 {
            return;
        }
        for k in ab(y0).max(self.von.1)..(y1 as usize + 1).min(self.von.1 + self.nz) {
            for i in ab(x0).max(self.von.0)..(x1 as usize + 1).min(self.von.0 + self.nx) {
                let n = (k - self.von.1) * self.nx + i - self.von.0;
                if self.frei[n] && lot((i as f32, k as f32), a, b).0 < h * h {
                    self.frei[n] = false;
                }
            }
        }
    }

    fn ort(&self, i: usize, k: usize) -> P {
        plus(self.o, plus(mal(self.u, ((i + self.von.0) as f32 + 0.5) * JE), mal(self.v, ((k + self.von.1) as f32 + 0.5) * JE)))
    }

    /// how much of it is free (m²)
    pub fn offen(&self) -> f32 {
        self.frei.iter().filter(|f| **f).count() as f32 * JE * JE
    }

    /// the largest free rectangle, its shorter and its longer side at least `von`; no more of it than `bis` (shorter, longer)
    pub fn groesstes(&self, von: [f32; 2], bis: [f32; 2]) -> Option<Recht> {
        let (nx, nz) = (self.nx, self.nz);
        let kappe = |m: f32| ((m / JE) as usize).max(1);
        let (kv, lv, kb, lb) = ((von[0] / JE + 0.999) as usize, (von[1] / JE + 0.999) as usize, kappe(bis[0]), kappe(bis[1]));
        // (what a rectangle of w x h squares is worth, how much of it is taken)
        let wert = |w: usize, h: usize| {
            let (k, l) = (w.min(h), w.max(h));
            if k < kv || l < lv {
                return (0, 0, 0);
            }
            let (k, l) = (k.min(kb), l.min(lb));
            if w <= h { (k * l, k, l) } else { (k * l, l, k) }
        };
        let mut hoch = vec![0usize; nx + 1];
        let mut best = (0usize, 0usize, 0usize, 0usize, 0usize);
        let mut stapel: Vec<(usize, usize)> = Vec::new();
        for z in 0..nz {
            for x in 0..nx {
                hoch[x] = if self.frei[z * nx + x] { hoch[x] + 1 } else { 0 };
            }
            stapel.clear();
            for x in 0..=nx {
                let h = if x < nx { hoch[x] } else { 0 };
                let mut ab = x;
                while let Some(&(s, hs)) = stapel.last() {
                    if hs <= h {
                        break;
                    }
                    let (w, a, b) = wert(x - s, hs);
                    if w > best.0 {
                        best = (w, s, z + 1 - hs, a, b);
                    }
                    ab = s;
                    stapel.pop();
                }
                if h > 0 && stapel.last().is_none_or(|s| s.1 < h) {
                    stapel.push((ab, h));
                }
            }
        }
        let (w, x, z, a, b) = best;
        if w == 0 {
            return None;
        }
        let (x, z) = (x + self.von.0, z + self.von.1);
        let m = plus(self.o, plus(mal(self.u, (x as f32 + 0.5 * a as f32) * JE), mal(self.v, (z as f32 + 0.5 * b as f32) * JE)));
        let (ha, hb) = (0.5 * a as f32 * JE, 0.5 * b as f32 * JE);
        Some(if ha >= hb { Recht { m, u: self.u, a: ha, b: hb } } else { Recht { m, u: self.v, a: hb, b: ha } })
    }

    /// taken, and so much round it
    pub fn nimm(&mut self, r: &Recht, luft: f32) {
        let v = innen(r.u);
        let g = laenge((r.a, r.b)) + luft;
        for (i, k) in self.um(r.m, g) {
            let d = minus(self.ort(i, k), r.m);
            if skalar(d, r.u).abs() < r.a + luft && skalar(d, v).abs() < r.b + luft {
                self.frei[k * self.nx + i] = false;
            }
        }
    }

    /// the squares about a place, `g` m to each side
    fn um(&self, m: P, g: f32) -> impl Iterator<Item = (usize, usize)> + use<> {
        let d = minus(m, self.o);
        let (x, z, g) = (skalar(d, self.u) / JE - self.von.0 as f32, skalar(d, self.v) / JE - self.von.1 as f32, g / JE + 1.0);
        let ab = |v: f32, n: usize| (v.max(0.0) as usize).min(n);
        let (i0, i1) = (ab(x - g, self.nx), ab(x + g, self.nx));
        (ab(z - g, self.nz)..ab(z + g, self.nz)).flat_map(move |k| (i0..i1).map(move |i| (i, k)))
    }

    pub fn nimm_vieleck(&mut self, p: &[P]) {
        let m = schwerpunkt(p);
        let g = p.iter().map(|q| abstand(*q, m)).fold(0.0f32, f32::max);
        for (i, k) in self.um(m, g) {
            if self.frei[k * self.nx + i] && drin(p, self.ort(i, k)) {
                self.frei[k * self.nx + i] = false;
            }
        }
    }

    /// only what lies within `r` of one of these places stays free
    fn nur_nahe(&mut self, orte: &[P], r: f32) {
        let mut nah = vec![false; self.frei.len()];
        for m in orte {
            for (i, k) in self.um(*m, r) {
                let n = k * self.nx + i;
                nah[n] = nah[n] || self.frei[n] && abstand2(*m, self.ort(i, k)) < r * r;
            }
        }
        self.frei = nah;
    }

    pub fn nimm_kreis(&mut self, m: P, r: f32) {
        for (i, k) in self.um(m, r) {
            if abstand2(self.ort(i, k), m) < r * r {
                self.frei[k * self.nx + i] = false;
            }
        }
    }
}

/// what kind of block a yard belongs to
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sitte {
    /// closed rows of a city: work, cars, some green
    Dicht,
    /// an old town's small yards
    Alt,
    /// shared greens behind tenements
    Gruen,
    /// slabs in a lawn
    Siedlung,
    /// what is left between single houses
    Garten,
    /// lawns between public buildings: benches, trees, bicycles, cars
    Campus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Nutzung {
    Garagen, Parken, Werkhof, Spiel, Wiese, Gaerten, Obst, Boccia,
}

/// every free piece of the polygon gets a use; `u`: the way its houses stand
pub fn fuellen(bau: &mut Bau, p: &[P], u: P, sitte: Sitte, raum: &mut Raum) {
    use Nutzung as N;
    let mut da = [0.0f32; 8];
    let _ = u;
    for _ in 0..60 {
        let bis = match sitte { Sitte::Alt => [bau.z(8.0, 13.0), bau.z(12.0, 20.0)], Sitte::Siedlung | Sitte::Campus => [bau.z(14.0, 24.0), bau.z(22.0, 40.0)], _ => [bau.z(11.0, 19.0), bau.z(18.0, 36.0)] };
        let Some(r) = raum.groesstes([5.6, 6.8], bis) else { break };
        let (l, b) = (2.0 * r.a, 2.0 * r.b);
        // ---- what fits, what this kind of block likes; the more of it there is the less
        let w = |n: Nutzung| -> f32 {
            let mag = match (sitte, n) {
                (Sitte::Dicht, N::Garagen) => 1.3, (Sitte::Dicht, N::Parken) => 0.8, (Sitte::Dicht, N::Werkhof) => 1.1, (Sitte::Dicht, N::Spiel) => 0.5, (Sitte::Dicht, N::Wiese) => 1.0, (Sitte::Dicht, N::Gaerten) => 0.6,
                (Sitte::Alt, N::Garagen) => 0.35, (Sitte::Alt, N::Parken) => 0.45, (Sitte::Alt, N::Werkhof) => 0.9, (Sitte::Alt, N::Wiese) => 0.9, (Sitte::Alt, N::Gaerten) => 1.5,
                (Sitte::Gruen, N::Spiel) => 0.9, (Sitte::Gruen, N::Wiese) => 1.5, (Sitte::Gruen, N::Gaerten) => 1.2, (Sitte::Gruen, N::Parken) => 0.25, (Sitte::Gruen, N::Garagen) => 0.35, (Sitte::Gruen, N::Obst) => 0.5,
                (Sitte::Siedlung, N::Garagen) => 0.6, (Sitte::Siedlung, N::Parken) => 0.6, (Sitte::Siedlung, N::Spiel) => 0.9, (Sitte::Siedlung, N::Wiese) => 1.9, (Sitte::Siedlung, N::Boccia) => 0.35,
                (Sitte::Campus, N::Wiese) => 1.6, (Sitte::Campus, N::Parken) => 0.55, (Sitte::Campus, N::Boccia) => 0.35, (Sitte::Campus, N::Spiel) => 0.12,
                (Sitte::Garten, N::Gaerten) => 1.5, (Sitte::Garten, N::Obst) => 1.3, (Sitte::Garten, N::Spiel) => 0.4, (Sitte::Garten, N::Wiese) => 0.5,
                _ => 0.0,
            };
            let passt = match n {
                N::Garagen => l > 9.5 && b > 11.5, N::Parken => l > 10.5 && b > 7.5, N::Werkhof => l > 11.0 && b > 9.0, N::Spiel => l > 9.0 && b > 7.0 && l < 34.0, N::Obst => l > 14.0 && b > 9.0, N::Boccia => l > 16.0 && b > 6.5,
                N::Wiese | N::Gaerten => true,
            };
            if passt { mag / (1.0 + 1.6 * da[n as usize]) } else { 0.0 }
        };
        let alle = [N::Garagen, N::Parken, N::Werkhof, N::Spiel, N::Wiese, N::Gaerten, N::Obst, N::Boccia];
        let summe: f32 = alle.iter().map(|n| w(*n)).sum();
        let mut los = bau.z(0.0, 1.0) * summe;
        let mut was = N::Wiese;
        for n in alle {
            los -= w(n);
            if los <= 0.0 {
                was = n;
                break;
            }
        }
        da[was as usize] += (l * b / 220.0).max(0.6);
        raum.nimm(&r, 0.9);
        match was {
            N::Garagen => garagen(bau, p, &r),
            N::Parken => autos(bau, &r),
            N::Werkhof => werkhof(bau, p, &r),
            N::Spiel => spielplatz(bau, &r),
            N::Wiese => liegewiese(bau, &r, sitte),
            N::Gaerten => gaerten(bau, p, &r),
            N::Obst => obstwiese(bau, &r),
            N::Boccia => {
                bau.grund(r.enger(0.4).ecken(), Grund::Rasen);
                bau.grund(r.teil([-r.a + 1.5, r.a - 1.5], [-1.6, 1.6]), Grund::Kies);
                bau.ding(r.ort(0.3 * r.a, 2.4), mal(innen(r.u), -1.0), Dingart::Bank);
                bau.ding(r.ort(-0.3 * r.a, 2.4), mal(innen(r.u), -1.0), Dingart::Bank);
                bau.irgendein_baum(r.ort(0.8 * r.a, -0.8 * r.b), 1);
            }
        }
    }
    // ---- the corners that are left: bins, bicycles, a tree with a bench round it
    let zahl = match sitte { Sitte::Garten => 3, Sitte::Alt => 6, _ => 9 };
    for i in 0..zahl {
        let Some(r) = raum.groesstes([2.4, 3.2], [4.0, 5.6]) else { break };
        raum.nimm(&r, 0.7);
        winkel(bau, &r, i, sitte);
    }
}

fn blech(bau: &mut Bau) -> Kleid {
    let fassade = bau.einer(&[Fassade::Putz, Fassade::Putz, Fassade::Klinker, Fassade::Beton]);
    let f = farbe(&mut bau.rng);
    Kleid { fassade, farbe: f, dach: Dachform::Flach, dachfarbe: 11, hoch: 2.6, steil: 0.3, merkmale: merkmal::TORE }
}

/// garages along one or both long sides, their yard of asphalt between
fn garagen(bau: &mut Bau, p: &[P], r: &Recht) {
    bau.grund(r.ecken(), Grund::Asphalt);
    let k = blech(bau);
    let v = innen(r.u);
    let n = (((2.0 * r.a - 0.6) / 3.05) as i32).clamp(2, 11);
    let l = n as f32 * 3.05;
    let beide = 2.0 * r.b > 17.6 && bau.ja(0.7);
    for s in if beide { &[1.0f32, -1.0][..] } else { &[1.0f32][..] } {
        let o = r.ort(0.0, s * (-r.b + 0.2 + 5.7));
        let mut x = Riss::neu(o, mal(v, *s), k);
        x.fluegel((-0.5 * l, 0.5 * l), (0.0, 5.7), 1);
        if bau.stelle(p, Hausart::Garage, &x, 0, 0.0, 0.3) {
            for i in 0..n {
                if bau.ja(0.10) {
                    let q = hin(x.ort((i as f32 + 0.5) * 3.05 - 0.5 * l, 0.0), x.hin, 2.7);
                    bau.ding(q, x.hin, Dingart::Auto);
                }
            }
        }
    }
    if !beide && r.b > 6.5 {
        // (cars with their backs to the other side)
        for i in 0..((2.0 * r.a) / 2.9) as i32 {
            if bau.ja(0.35) {
                let q = r.ort((i as f32 + 0.5) * 2.8 - r.a, r.b - 2.6);
                bau.ding(q, mal(v, -1.0), Dingart::Auto);
            }
        }
    }
}

/// cars in their bays, a low wall or a hedge at the back
fn autos(bau: &mut Bau, r: &Recht) {
    parkplatz(bau, r.ecken(), 0.62);
    let art = bau.einer(&[Zaunart::Hecke, Zaunart::Mauer, Zaunart::Hecke]);
    bau.zaun(vec![r.ort(-r.a, -r.b - 0.3), r.ort(r.a, -r.b - 0.3)], art, 1.1);
    if r.a > 9.0 {
        bau.irgendein_baum(r.ort(r.a + 0.6, -r.b - 0.4), 1);
    }
}

/// a workshop or a store at the back, its goods in the yard before it
fn werkhof(bau: &mut Bau, p: &[P], r: &Recht) {
    let g = bau.einer(&[Grund::Pflaster, Grund::Asphalt, Grund::Beton, Grund::Pflaster]);
    bau.grund(r.ecken(), g);
    let v = innen(r.u);
    let s = if bau.ja(0.5) { 1.0f32 } else { -1.0 };
    let (l, t) = (2.0 * r.a * bau.z(0.62, 0.96), (2.0 * r.b * bau.z(0.42, 0.56)).min(12.0));
    let o = r.ort(s * (r.a - 0.5 * l), -r.b + t);
    let mut x = hofbau(&mut bau.rng, l, t, o, v);
    for q in &mut x.t {
        q.hoch = 4.1;
        if l > 13.0 && t > 6.5 {
            q.geschosse = 1 + (bau.rng.next_u64() >> 17 & 1) as u8;
            q.hoch = if q.geschosse > 1 { 3.0 } else { 4.1 };
            q.merkmale |= merkmal::TUER | if q.dach == Dachform::Flach { 0 } else { merkmal::SCHORNSTEIN };
        }
    }
    let art = bau.einer(&[Hausart::Werkstatt, Hausart::Werkstatt, Hausart::Lager]);
    bau.stelle(p, art, &x, 0, 0.0, 0.3);
    // ---- what is stored, along the other side, square to it
    let vorn = r.b - 1.5;
    let mut q = -r.a + 1.8;
    while q < r.a - 1.6 {
        if bau.ja(0.62) {
            let was = bau.einer(&[Dingart::Palettenstapel, Dingart::Palettenstapel, Dingart::Container, Dingart::Fass, Dingart::Kabeltrommel, Dingart::Rohre, Dingart::Muellcontainer, Dingart::Holzstapel, Dingart::Baustoffe]);
            bau.ding(r.ort(q, vorn), if was == Dingart::Container { r.u } else { mal(v, -1.0) }, was);
            q += if was == Dingart::Container { 6.8 } else { 2.6 };
        } else {
            q += 2.2;
        }
    }
    let platz = 2.0 * r.b - t;
    if platz > 6.5 && bau.ja(0.7) {
        let q = r.ort(bau.z(-0.5, 0.5) * r.a, -r.b + t + 0.5 * (platz - 2.6) + 0.4);
        let h = mal(r.u, s);
        bau.ding(q, h, if platz > 7.5 { Dingart::Lieferwagen } else { Dingart::Auto });
    }
}

/// sand with things to climb on, a hedge round it, benches for those who watch
fn spielplatz(bau: &mut Bau, r: &Recht) {
    bau.grund(r.ecken(), Grund::Rasen);
    let i = r.enger(1.4);
    bau.grund(i.ecken(), Grund::Spielplatz);
    let v = innen(r.u);
    let mut was = vec![Dingart::Klettergeruest, Dingart::Schaukel, Dingart::Rutsche, Dingart::Sandkasten, Dingart::Tischtennis];
    let zahl = ((4.0 * i.a * i.b / 34.0) as usize).clamp(2, 6);
    let je = 2.0 * i.a / zahl as f32;
    for n in 0..zahl {
        let w = if was.is_empty() { Dingart::Schaukel } else { let k = bau.wurf(was.len() as u32) as usize; was.swap_remove(k) };
        let q = i.ort((n as f32 + 0.5) * je - i.a, if i.b > 5.0 { if n % 2 == 0 { -0.42 * i.b } else { 0.42 * i.b } } else { 0.0 });
        let h = if bau.ja(0.5) { v } else { r.u };
        bau.ding(q, h, w);
    }
    for s in [-0.45f32, 0.45] {
        bau.ding(r.ort(s * r.a, r.b - 0.7), mal(v, -1.0), Dingart::Bank);
    }
    let l = 0.5 * (r.a - 1.2);
    bau.zaun(vec![r.ort(r.a, r.b), r.ort(r.a, -r.b), r.ort(-r.a, -r.b), r.ort(-r.a, r.b)], Zaunart::Hecke, 1.1);
    let _ = l;
    for (x, y) in [(0.92f32, -0.9f32), (-0.92, -0.9)] {
        bau.irgendein_baum(r.ort(x * r.a, y * r.b), 1);
    }
}

/// a green for all: a path through it, washing lines, a bar for carpets, trees, a bench
fn liegewiese(bau: &mut Bau, r: &Recht, sitte: Sitte) {
    bau.grund(r.ecken(), Grund::Rasen);
    let v = innen(r.u);
    let kante = if bau.ja(0.5) { 1.0f32 } else { -1.0 };
    if r.a > 6.0 {
        let y = kante * (r.b - 1.2);
        bau.grund(r.teil([-r.a, r.a], [y - 0.65, y + 0.65]), Grund::Kies);
        let x = bau.z(-0.5, 0.5) * r.a;
        bau.ding(r.ort(x, y - kante * 1.5), mal(v, kante), Dingart::Bank);
    }
    // ---- the washing
    let zahl = if sitte != Sitte::Campus && r.b > 4.5 && r.a > 5.0 { 1 + bau.wurf(if sitte == Sitte::Siedlung { 3 } else { 2 }) } else { 0 };
    let x0 = bau.z(-0.5, 0.1) * r.a;
    for i in 0..zahl {
        let q = r.ort(x0 + 5.4 * i as f32, -kante * 0.25 * r.b);
        if skalar(minus(q, r.m), r.u).abs() < r.a - 2.6 {
            let was = if i == 0 && bau.ja(0.3) { Dingart::Waeschespinne } else { Dingart::Waescheleine };
            bau.ding(q, v, was);
        }
    }
    if bau.ja(0.3) {
        bau.ding(r.ort(0.75 * r.a, -kante * 0.5 * r.b), r.u, Dingart::Teppichstange);
    }
    // ---- a bed of flowers, trees where the lines are not
    if bau.ja(0.45) && r.a > 5.0 {
        let x = bau.z(0.3, 0.6) * r.a;
        bau.grund(eckig(r.ort(x, -kante * 0.62 * r.b), r.u, 3.6, 1.7).to_vec(), Grund::Garten);
        bau.ding(r.ort(x, -kante * 0.62 * r.b), r.u, Dingart::Hochbeet);
    }
    let n = (4.0 * r.a * r.b / 95.0 + bau.z(0.2, 1.0)) as i32;
    for _ in 0..n {
        let s = if bau.ja(0.5) { 1.0 } else { -1.0 };
        let q = r.ort(s * bau.z(0.55, 0.95) * r.a, bau.z(-0.9, 0.9) * r.b);
        bau.irgendein_baum(q, 1);
    }
    if sitte == Sitte::Campus {
        // (a way across, benches at a round bed)
        bau.grund(r.teil([-0.7, 0.7], [-r.b, r.b]), Grund::Pflaster);
        let m = r.ort(0.0, 0.0);
        bau.grund((0..10).map(|i| hin(m, richtung(i as f32 * core::f32::consts::TAU / 10.0), 2.6)).collect(), Grund::Pflaster);
        for s in [-1.0f32, 1.0] {
            bau.ding(r.ort(s * 2.0, 1.5), mal(r.u, -s), Dingart::Bank);
        }
        let was = bau.einer(&[Dingart::Blumenkuebel, Dingart::Brunnen, Dingart::Blumenkuebel, Dingart::Denkmal]);
        bau.ding(m, v, was);
    }
    if !matches!(sitte, Sitte::Siedlung | Sitte::Campus) && bau.ja(0.4) {
        bau.zaun(vec![r.ort(-r.a, -kante * r.b), r.ort(r.a, -kante * r.b)], Zaunart::Hecke, 1.4);
    }
}



/// gardens side by side, each behind its own fence with a shed at its end
fn gaerten(bau: &mut Bau, p: &[P], r: &Recht) {
    let v = innen(r.u);
    let zahl = ((2.0 * r.a / bau.z(6.5, 9.5)) as i32).max(1);
    let je = 2.0 * r.a / zahl as f32;
    let art = bau.einer(&[Zaunart::Latten, Zaunart::Maschen, Zaunart::Hecke, Zaunart::Latten]);
    let s = if bau.ja(0.5) { 1.0f32 } else { -1.0 };
    for i in 0..zahl {
        let x = (i as f32 + 0.5) * je - r.a;
        let g = Recht { m: r.ort(x, 0.0), u: r.u, a: 0.5 * je, b: r.b };
        let grund = bau.einer(&[Grund::Rasen, Grund::Rasen, Grund::Garten]);
        bau.grund(g.enger(0.15).ecken(), grund);
        garten_innen(bau, p, &g, s, true);
        if i > 0 {
            bau.zaun(vec![g.ort(-g.a, -g.b), g.ort(-g.a, g.b)], art, if art == Zaunart::Hecke { 1.3 } else { 1.0 });
        }
    }
    // (round all of them, a gate for each left open)
    bau.zaun(vec![r.ort(-r.a, s * r.b), r.ort(-r.a, -s * r.b), r.ort(r.a, -s * r.b), r.ort(r.a, s * r.b)], art, if art == Zaunart::Hecke { 1.5 } else { 1.1 });
    let _ = v;
}

/// what stands in one garden: a shed at the end s (across), a bed along one side, a table, a tree
fn garten_innen(bau: &mut Bau, p: &[P], g: &Recht, s: f32, laube: bool) {
    let v = innen(g.u);
    let seite = if bau.ja(0.5) { 1.0f32 } else { -1.0 };
    // ---- the bed with its path beside it
    if g.b > 3.5 && bau.ja(0.75) {
        let (b, y0, y1) = ((0.42 * g.a).clamp(0.9, 2.6), -0.55 * g.b, 0.62 * g.b);
        let x = seite * (g.a - 0.5 - b);
        bau.grund(richtig(vec![g.ort(x - b, s * y0), g.ort(x + b, s * y0), g.ort(x + b, s * y1), g.ort(x - b, s * y1)]), Grund::Nutzgarten);
        if bau.ja(0.4) {
            bau.ding(g.ort(x, s * 0.1 * g.b), v, Dingart::Hochbeet);
        }
    }
    if laube && g.a > 1.9 && g.b > 3.2 && bau.ja(0.8) {
        let (b, t) = (bau.z(1.9, (1.5 * g.a).min(3.4).max(2.0)), bau.z(1.8, 2.6));
        let k = Kleid { fassade: Fassade::Holz, farbe: farbe(&mut bau.rng), dach: if bau.ja(0.6) { Dachform::Sattel } else { Dachform::Pult }, dachfarbe: 8 + (farbe(&mut bau.rng) & 7), hoch: 2.15, steil: 0.6, merkmale: merkmal::TUER };
        let mut x = Riss::neu(g.ort(-seite * (g.a - 0.5 * b - 0.35), s * (g.b - 0.35 - t)), mal(v, -s), k);
        x.fluegel((-0.5 * b, 0.5 * b), (0.0, t), 1);
        bau.stelle(p, Hausart::Schuppen, &x, 0, 0.0, 0.0);
        if bau.ja(0.5) {
            bau.ding(g.ort(seite * 0.3 * g.a, s * (g.b - 0.9)), mal(v, -s), Dingart::Kompost);
        }
    }
    let q = g.ort(-seite * 0.42 * g.a, s * bau.z(-0.3, 0.25) * g.b);
    let was = match bau.wurf(12) { 0..=3 => Some(Dingart::Gartenmoebel), 4 => Some(Dingart::Waeschespinne), 5 => Some(Dingart::Sandkasten), 6 => Some(Dingart::Schaukel), 7 => Some(Dingart::Trampolin), 8 => Some(Dingart::Gewaechshaus), _ => None };
    if let Some(a) = was && g.a > 2.6 {
        let h = if bau.ja(0.5) { v } else { g.u };
        bau.ding(q, h, a);
    }
    if bau.ja(0.7) {
        let q = g.ort(-seite * bau.z(0.0, 0.3) * g.a, -s * bau.z(0.3, 0.8) * g.b);
        bau.irgendein_baum(q, 0);
    }
}

fn obstwiese(bau: &mut Bau, r: &Recht) {
    bau.grund(r.ecken(), Grund::Obst);
    let art = bau.einer(&[Baumart::Apfel, Baumart::Birne, Baumart::Kirsche]);
    let (nx, ny) = (((2.0 * r.a - 2.0) / 6.6) as i32, ((2.0 * r.b - 2.0) / 6.0) as i32);
    for i in 0..=nx {
        for k in 0..=ny {
            if bau.ja(0.88) {
                let q = r.ort((i as f32 - 0.5 * nx as f32) * 6.6, (k as f32 - 0.5 * ny as f32) * 6.0);
                let h = bau.z(3.8, 6.2);
                bau.baum(q, h, art);
            }
        }
    }
    bau.zaun(super::plan::zu(&r.ecken()), Zaunart::Latten, 1.0);
}

/// trees in rows on grass behind a fence of pales or of wire, a gate left open
pub fn obstgarten(bau: &mut Bau, r: &Recht) {
    bau.grund(r.ecken(), Grund::Obst);
    let art = bau.einer(&[Baumart::Apfel, Baumart::Apfel, Baumart::Birne, Baumart::Kirsche]);
    let (jx, jy) = (bau.z(6.8, 8.4), bau.z(6.2, 7.6));
    let (nx, ny) = (((2.0 * r.a - 3.0) / jx) as i32, ((2.0 * r.b - 3.0) / jy) as i32);
    for i in 0..=nx {
        for k in 0..=ny {
            if bau.ja(0.9) {
                let h = bau.z(3.8, 6.6);
                bau.baum(r.ort((i as f32 - 0.5 * nx as f32) * jx, (k as f32 - 0.5 * ny as f32) * jy), h, art);
            }
        }
    }
    let zaun = bau.einer(&[Zaunart::Weidezaun, Zaunart::Latten, Zaunart::Hecke]);
    ringzaun(bau, r, zaun, if zaun == Zaunart::Hecke { 1.3 } else { 1.1 });
}

/// round a rectangle, open for a cart in the middle of one long side
fn ringzaun(bau: &mut Bau, r: &Recht, art: Zaunart, hoch: f32) {
    let s = if bau.ja(0.5) { 1.0f32 } else { -1.0 };
    bau.zaun(vec![r.ort(-1.8, s * r.b), r.ort(-r.a, s * r.b), r.ort(-r.a, -s * r.b), r.ort(r.a, -s * r.b), r.ort(r.a, s * r.b), r.ort(1.8, s * r.b)], art, hoch);
}

/// behind and between a village's houses: orchards in rows, kitchen gardens, paddocks, wood and hay; what is far from any house stays meadow
pub fn dorfgruen(bau: &mut Bau, p: &[P], raum: &mut Raum) {
    let mut da = [0.0f32; 6];
    for _ in 0..40 {
        let bis = [bau.z(13.0, 27.0), bau.z(20.0, 52.0)];
        let Some(r) = raum.groesstes([7.0, 9.5], bis) else { break };
        raum.nimm(&r, 1.4);
        let gross = r.a > 9.0 && r.b > 5.5;
        let w = [if gross { 1.2f32 } else { 0.2 }, 1.0, if gross { 1.1 } else { 0.0 }, 0.45, 0.35, if gross { 0.25 } else { 0.5 }];
        let w: [f32; 6] = core::array::from_fn(|i| w[i] / (1.0 + 0.8 * da[i]));
        let mut los = bau.z(0.0, 1.0) * w.iter().sum::<f32>();
        let was = w.iter().position(|x| { los -= x; los <= 0.0 }).unwrap_or(5);
        da[was] += (r.a * r.b / 90.0).max(0.7);
        let v = innen(r.u);
        match was {
            0 => obstgarten(bau, &r),
            1 => {
                // (beds with a path down the middle)
                bau.grund(r.ecken(), Grund::Rasen);
                for s in [-1.0f32, 1.0] {
                    bau.grund(r.teil([-0.92 * r.a, 0.7 * r.a], if s > 0.0 { [0.7, 0.88 * r.b] } else { [-0.88 * r.b, -0.7] }), Grund::Nutzgarten);
                }
                garten_innen(bau, p, &Recht { m: r.ort(0.0, 0.0), u: v, a: r.b, b: r.a }, -1.0, true);
                ringzaun(bau, &r, Zaunart::Latten, 1.1);
            }
            2 => {
                // (a paddock: a rack for hay, some bales, a tree for shade)
                bau.grund(r.ecken(), Grund::Wiese);
                ringzaun(bau, &r, Zaunart::Weidezaun, 1.2);
                bau.ding(r.ort(0.4 * r.a, 0.0), r.u, Dingart::Futterkrippe);
                if bau.ja(0.5) {
                    bau.ding(r.ort(-0.85 * r.a, -0.7 * r.b), v, Dingart::Strohballen);
                    bau.ding(r.ort(-0.85 * r.a, -0.7 * r.b + 1.7), v, Dingart::Strohballen);
                }
                let h = bau.z(9.0, 14.0);
                let a = bau.einer(&[Baumart::Linde, Baumart::Eiche, Baumart::Birne]);
                bau.baum(r.ort(-0.6 * r.a, 0.55 * r.b), h, a);
            }
            3 => {
                // (wood for the winter, trailers, bales in a row)
                bau.grund(r.enger(0.6).ecken(), Grund::Kies);
                let n = ((2.0 * r.a) / 4.6) as i32;
                for i in 0..n {
                    let a = bau.einer(&[Dingart::Holzstapel, Dingart::Holzstapel, Dingart::Strohballen, Dingart::Anhaenger, Dingart::Rohre]);
                    bau.ding(r.ort((i as f32 + 0.5 - 0.5 * n as f32) * 4.6, -0.5 * r.b), r.u, a);
                }
            }
            4 => liegewiese(bau, &r, Sitte::Gruen),
            _ => {
                bau.grund(r.ecken(), Grund::Wiese);
                for s in [-0.7f32, 0.0, 0.7] {
                    if bau.ja(0.6) {
                        let y = bau.z(-0.5, 0.5) * r.b;
                        let q = r.ort(s * r.a, y);
                        bau.irgendein_baum(q, 0);
                    }
                }
            }
        }
    }
}

/// a corner of 3 x 4 m
fn winkel(bau: &mut Bau, r: &Recht, nr: u32, sitte: Sitte) {
    let v = innen(r.u);
    let los = if nr == 0 && sitte != Sitte::Garten { 0 } else { bau.wurf(10) };
    match los {
        0 | 1 if sitte != Sitte::Garten => {
            // (the bins behind a wall)
            bau.grund(r.ecken(), Grund::Pflaster);
            if sitte == Sitte::Siedlung || bau.ja(0.4) {
                for i in 0..((2.0 * r.a) / 1.6) as i32 {
                    bau.ding(r.ort((i as f32 + 0.5) * 1.6 - r.a, -0.2 * r.b), v, Dingart::Muellcontainer);
                }
            } else {
                bau.ding(r.ort(0.0, -0.4 * r.b), v, Dingart::Muelltonnen);
            }
            let art = if bau.ja(0.5) { Zaunart::Mauer } else { Zaunart::Hecke };
            bau.zaun(vec![r.ort(-r.a, r.b), r.ort(-r.a, -r.b), r.ort(r.a, -r.b), r.ort(r.a, r.b)], art, 1.4);
        }
        2 | 3 if sitte != Sitte::Garten => {
            bau.grund(r.ecken(), Grund::Pflaster);
            bau.ding(r.m, v, Dingart::Fahrraeder);
        }
        4 => { bau.ding(r.m, v, Dingart::Holzstapel); }
        5 if sitte == Sitte::Dicht => { bau.ding(r.m, r.u, Dingart::Schuttmulde); }
        6 => { bau.ding(r.m, v, Dingart::Kompost); }
        _ => {
            // (a tree in a round bed, a bench)
            bau.grund((0..8).map(|i| hin(r.m, richtung(i as f32 * core::f32::consts::FRAC_PI_4), 1.5)).collect(), Grund::Garten);
            bau.irgendein_baum(r.m, 1);
            if bau.ja(0.5) {
                bau.ding(r.ort(0.0, r.b - 0.3), mal(v, -1.0), Dingart::Bank);
            }
        }
    }
}

/// the garden of a house on its own plot from `ab` m behind the front on: a terrace, a path to the shed at its end, beds, hedges to the neighbours
pub fn hofgarten(bau: &mut Bau, p: &Parzelle, ab: f32, zaun: Zaunart, pflaster: bool) {
    let tief = p.tief - ab;
    if tief < 4.0 || p.breit < 5.0 {
        return;
    }
    let g = if bau.ja(0.8) { Grund::Rasen } else { Grund::Garten };
    bau.grund(Bau::stueck_von(p, ab, p.tief, 0.0), g);
    let t = (0.3 * tief).clamp(1.5, 3.4);
    // (behind the house, no broader than one: over a broad plot it was a road from nowhere to nowhere)
    let terrasse = if p.breit_in(ab).min(p.breit_in(ab + t)) > 13.0 { super::hof::flecken(p, -4.8, 4.8, ab, ab + t) } else { Bau::stueck_von(p, ab, ab + t, 0.6) };
    bau.grund(terrasse, if pflaster { Grund::Pflaster } else { Grund::Kies });
    let hoch = if zaun == Zaunart::Hecke { 1.5 } else { 1.15 };
    let auf = |d: f32, rechts: bool| { let s = (d / p.tief.max(1.0)).clamp(0.0, 1.0); if rechts { mi(p.e[1], p.e[2], s) } else { mi(p.e[0], p.e[3], s) } };
    bau.zaun(vec![auf(ab + 0.4, true), p.e[2]], zaun, hoch);
    if bau.ja(0.75) {
        bau.zaun(vec![p.e[2], p.e[3]], zaun, hoch);
    }
    // ---- what is in it: as in any other garden, the rectangle that fits into the plot
    let (d0, d1) = (ab + t, p.tief - 0.3);
    if d1 - d0 > 5.0 {
        let b = p.breit_in(d0).min(p.breit_in(d1)) - 0.8;
        let m = p.ort(0.0, 0.5 * (d0 + d1));
        if b > 3.6 {
            let r = Recht { m, u: p.u(), a: 0.5 * b, b: 0.5 * (d1 - d0) };
            // (p.hin looks to the street: the end away from it)
            let s = if skalar(innen(r.u), p.hin) > 0.0 { -1.0 } else { 1.0 };
            if d1 - d0 > 17.0 {
                // (a long one: a lawn first, then beds and fruit trees)
                let halb = 0.5 * r.b;
                garten_innen(bau, &p.e, &Recht { m: r.ort(0.0, -s * halb), b: halb - 0.3, ..r }, s, false);
                let hinten = Recht { m: r.ort(0.0, s * halb), b: halb - 0.3, ..r };
                garten_innen(bau, &p.e, &hinten, s, true);
                if bau.ja(0.5) {
                    bau.zaun(vec![r.ort(-r.a, 0.0), r.ort(-0.8, 0.0)], Zaunart::Hecke, 1.0);
                    bau.zaun(vec![r.ort(0.8, 0.0), r.ort(r.a, 0.0)], Zaunart::Hecke, 1.0);
                }
                for _ in 0..1 + bau.wurf(3) {
                    let q = hinten.ort(bau.z(-0.8, 0.8) * r.a, bau.z(-0.8, 0.8) * hinten.b);
                    bau.irgendein_baum(q, 0);
                }
            } else {
                garten_innen(bau, &p.e, &r, s, true);
            }
        }
    }
    if bau.ja(0.55) && t > 2.0 {
        let q = p.ort(bau.z(-0.25, 0.25) * p.breit, ab + 0.5 * t + 0.3);
        bau.ding(q, p.hin, Dingart::Gartenmoebel);
    }
}

/// so nothing is put there later
pub fn belegen(bau: &mut Bau, r: &Recht) {
    bau.belegen(Kiste { m: r.m, u: r.u, a: r.a, b: r.b, reihe: 0 });
}

/// a works' yard: what is stored in rows, lorries, heaps between low walls, cars, a strip of green
pub fn gewerbehof(bau: &mut Bau, p: &[P], raum: &mut Raum) {
    let mut da = [0.0f32; 6];
    for _ in 0..70 {
        let bis = [bau.z(9.0, 19.0), bau.z(18.0, 46.0)];
        let Some(r) = raum.groesstes([5.0, 9.0], bis) else { break };
        let (l, b) = (2.0 * r.a, 2.0 * r.b);
        raum.nimm(&r, 1.6);
        let v = innen(r.u);
        let w = [1.2, 1.0, if b > 9.0 { 0.45 } else { 0.0 }, 0.7, 0.9, if l > 13.0 && b > 8.5 { 0.9 } else { 0.0 }];
        let w: [f32; 6] = core::array::from_fn(|i| w[i] / (1.0 + 1.4 * da[i]));
        let mut los = bau.z(0.0, 1.0) * w.iter().sum::<f32>();
        let was = w.iter().position(|x| { los -= x; los <= 0.0 }).unwrap_or(4);
        da[was] += (l * b / 320.0).max(0.6);
        match was {
            // ---- goods in rows with aisles between them
            0 => {
                bau.grund(r.ecken(), if da[0] < 1.5 { Grund::Lagerplatz } else { Grund::Beton });
                let art = bau.einer(&[Dingart::Container, Dingart::Palettenstapel, Dingart::Rohre, Dingart::Kabeltrommel, Dingart::Holzstapel, Dingart::Fass]);
                let (jx, jy) = match art { Dingart::Container => (6.5f32, 2.75f32), Dingart::Rohre | Dingart::Holzstapel => (5.2, 3.4), _ => (2.3, 2.3) };
                let (nx, ny) = (((l - 1.0) / jx) as i32, ((b - 1.0) / jy) as i32);
                for i in 0..nx {
                    for k in 0..ny {
                        // (an aisle after every second row)
                        if bau.ja(0.74) && (ny < 4 || k % 3 != 2) {
                            let q = r.ort((i as f32 + 0.5 - 0.5 * nx as f32) * jx, (k as f32 + 0.5 - 0.5 * ny as f32) * jy);
                            bau.ding(q, if art == Dingart::Container { r.u } else { v }, art);
                        }
                    }
                }
            }
            // ---- lorries and trailers with their backs to one side
            1 => {
                bau.grund(r.ecken(), Grund::Asphalt);
                for i in 0..((l - 1.0) / 3.3) as i32 {
                    if bau.ja(0.6) {
                        let q = r.ort((i as f32 + 0.8) * 3.3 - r.a, -r.b + 3.4);
                        let art = bau.einer(&[Dingart::Lieferwagen, Dingart::Lieferwagen, Dingart::Anhaenger, Dingart::Gabelstapler]);
                        bau.ding(q, v, art);
                    }
                }
            }
            // ---- sand, gravel, coal between walls
            2 => {
                bau.grund(r.ecken(), Grund::Lagerplatz);
                let n = ((l / 10.0) as i32).max(1);
                let je = l / n as f32;
                for i in 0..n {
                    let x = (i as f32 + 0.5) * je - r.a;
                    bau.ding(r.ort(x, 0.0), v, Dingart::Schuettgut);
                    bau.zaun(vec![r.ort(x - 0.5 * je, r.b), r.ort(x - 0.5 * je, -r.b)], Zaunart::Mauer, 1.7);
                }
                bau.zaun(vec![r.ort(-r.a, -r.b), r.ort(r.a, -r.b), r.ort(r.a, r.b)], Zaunart::Mauer, 1.7);
            }
            3 => autos(bau, &r),
            4 => {
                let g = bau.einer(&[Grund::Rasen, Grund::Brache, Grund::Wiese]);
                bau.grund(r.ecken(), g);
                for _ in 0..(l * b / 70.0) as i32 + 1 {
                    let q = r.ort(bau.z(-0.9, 0.9) * r.a, bau.z(-0.9, 0.9) * r.b);
                    bau.irgendein_baum(q, 1);
                }
                bau.ding(r.ort(0.8 * r.a, 0.7 * r.b), v, Dingart::Muellcontainer);
            }
            _ => werkhof(bau, p, &r),
        }
    }
}

/// a broad green by the water: a playground, a lawn for games, beds
pub fn ufergruen(bau: &mut Bau, raum: &mut Raum) {
    for i in 0..5 {
        let bis = [bau.z(9.0, 17.0), bau.z(16.0, 30.0)];
        let Some(r) = raum.groesstes([7.0, 12.0], bis) else { break };
        raum.nimm(&r, 9.0);
        match (i + bau.wurf(3)) % 4 {
            0 => spielplatz(bau, &r),
            1 if r.b > 5.0 => {
                // (a lawn for games between two goals)
                bau.grund(r.ecken(), Grund::Rasen);
                for s in [-1.0f32, 1.0] {
                    let q = r.ort(s * (r.a - 1.0), 0.0);
                    bau.b.dinge.push(Ding { x: q.0, z: q.1, hin: mal(r.u, -s), art: Dingart::Leitungsmast, wurf: 3 });
                }
            }
            2 => {
                bau.grund(eckig(r.m, r.u, 1.2 * r.a, 0.9 * r.b).to_vec(), Grund::Garten);
                for s in [-1.0f32, 0.0, 1.0] {
                    bau.ding(r.ort(s * 0.4 * r.a, 0.0), r.u, Dingart::Hochbeet);
                }
                bau.ding(r.ort(0.0, 0.8 * r.b), mal(innen(r.u), -1.0), Dingart::Bank);
            }
            _ => {
                bau.ding(r.m, r.u, Dingart::Picknicktisch);
                bau.ding(r.ort(0.5 * r.a, 0.2 * r.b), r.u, Dingart::Picknicktisch);
            }
        }
        if r.b > 4.0 {
            belegen(bau, &r.enger(1.5));
        }
    }
}

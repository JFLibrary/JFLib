// bild_land/haeuser/schnitt -- a building's near meshes cut where its tiles are gone (landstrich::aufbau, game2_core zerstoerung): its own front stays to the last
// cornice, only what broke is missing, so nothing jumps when it is hit.
//
//   Riss         one sheet with its holes: which tiles are gone, along which line it broke.  The line runs from the middle of one tile's edge to the middle of the
//                next (no stairs of tiles), each of these places a little aside; `stuecke` what stands as convex pieces that meet without a gap, `zuege` the line
//   Blaetter     all sheets of a building as they are now
//   schneiden    every triangle of the building belongs to the sheet it lies nearest to and is cut along that one's line; bodies that stand out (dormers,
//                chimneys, balconies: form.rs Koerper) stay or go as a whole; windows whose panes are broken come out as places for truemmer.rs
//
// What is not touched keeps its corners to the last bit.

use alloc::vec::Vec;

use game2_core::zerstoerung::werk::Werk;
use landstrich::aufbau::{Fuell, Rolle, Tafel};
use landstrich::typen::{merkmal, Dachform};

use super::bruch::Lage;
use super::dach;
use super::form::{einheit, kreuz, minus, plus, punkt, wuerfel, Koerper, V};
use super::stoffe::{BALKEN, FENSTER, SPUREN, TAFEL};
use crate::bild_land::Stoff;
use crate::bild_weite::Netz;

/// a tile's state (landstrich::aufbau::Stand as a number, as Werk has it)
pub const SCHALE: u8 = 1;
pub const RISS: u8 = 2;
pub const WEG: u8 = 3;

/// what a tile is for the line along which its sheet broke
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Feld {
    Da,
    Weg,
    /// a window, a door, the stairs' hole: nothing broke there
    Offen,
}

pub type P2 = [f32; 2];

/// so far a sheet's outermost tiles reach beyond its edge: eaves, cornices, a balcony at the corner
const RAND: f32 = 60.0;
/// the ways round a tile: below, right, above, left; where the neighbour lies, which way the line goes there (what stands is on its left)
const NEBEN: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
const HIN: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

/// one sheet and where it is broken
pub struct Riss {
    pub nu: usize,
    pub nv: usize,
    pub x: Vec<f32>,
    pub y: Vec<f32>,
    pub feld: Vec<Feld>,
    /// its lines' crossings, those the line runs through a little aside
    knoten: Vec<P2>,
    /// what stands far from any hole, in few rectangles of tiles (from, to; the last not in it)
    ruhig: Vec<[usize; 4]>,
    /// tiles that lie in one of them
    still: Vec<bool>,
    /// what is open and has no wall beside it any more: a window's frame there hangs on nothing
    haltlos: Vec<bool>,
    zacken: f32,
    salz: u32,
    /// nothing of it is gone
    pub ganz: bool,
}

impl Riss {
    /// `feld`: a sheet's tiles row by row; `zacken`: how far the line's places lie aside (m)
    pub fn neu(x: &[f32], y: &[f32], feld: Vec<Feld>, zacken: f32, salz: u32) -> Riss {
        let (nu, nv) = (x.len() - 1, y.len() - 1);
        let ganz = !feld.contains(&Feld::Weg);
        let mut r = Riss { nu, nv, x: x.to_vec(), y: y.to_vec(), feld, knoten: Vec::new(), ruhig: Vec::new(), still: Vec::new(), haltlos: Vec::new(), zacken, salz, ganz };
        r.halten();
        for j in 0..=nv {
            for i in 0..=nu {
                let mut p = [x[i], y[j]];
                if !ganz && zacken > 0.0 {
                    let q = [(0, 0), (-1, 0), (0, -1), (-1, -1)].map(|d| r.an(i as i32 + d.0, j as i32 + d.1));
                    if q.contains(&Feld::Weg) && q.contains(&Feld::Da) && !q.contains(&Feld::Offen) {
                        let w = |k: u32| wuerfel(salz ^ 0x4B1D, (j * (nu + 1) + i) as u32 * 2 + k) - 0.5;
                        // (none past the next line, none off the sheet's own edge)
                        if i > 0 && i < nu {
                            p[0] += w(0) * (2.0 * zacken).min(0.5 * (x[i] - x[i - 1]).min(x[i + 1] - x[i]));
                        }
                        if j > 0 && j < nv {
                            p[1] += w(1) * (2.0 * zacken).min(0.5 * (y[j] - y[j - 1]).min(y[j + 1] - y[j]));
                        }
                    }
                }
                r.knoten.push(p);
            }
        }
        r.beruhigen();
        r
    }

    /// a tile; beyond the sheet's edge as the last one there
    pub fn an(&self, i: i32, j: i32) -> Feld {
        self.feld[j.clamp(0, self.nv as i32 - 1) as usize * self.nu + i.clamp(0, self.nu as i32 - 1) as usize]
    }

    fn knoten(&self, i: i32, j: i32) -> P2 {
        self.knoten[j as usize * (self.nu + 1) + i as usize]
    }

    /// each open tile goes with the nearest one of the wall
    fn halten(&mut self) {
        self.haltlos = alloc::vec![false; self.feld.len()];
        if self.ganz {
            return;
        }
        let (nu, nv) = (self.nu, self.nv);
        for n in 0..nu * nv {
            if self.feld[n] != Feld::Offen {
                continue;
            }
            let (i, j) = (n % nu, n / nu);
            let (mut nah, mut weg) = (f32::MAX, false);
            let m = [0.5 * (self.x[i] + self.x[i + 1]), 0.5 * (self.y[j] + self.y[j + 1])];
            for (di, dj) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let (mut a, mut b) = (i as i32 + di, j as i32 + dj);
                while self.drin(a, b) {
                    let f = self.feld[b as usize * nu + a as usize];
                    if f != Feld::Offen {
                        let (x, y) = (&self.x, &self.y);
                        let d = match (di, dj) { (1, _) => x[a as usize] - m[0], (-1, _) => m[0] - x[a as usize + 1], (_, 1) => y[b as usize] - m[1], _ => m[1] - y[b as usize + 1] };
                        // (what stands wins where both are as near)
                        if d < nah - 1e-3 || d < nah + 1e-3 && f == Feld::Da {
                            (nah, weg) = (d, f == Feld::Weg);
                        }
                        break;
                    }
                    (a, b) = (a + di, b + dj);
                }
            }
            self.haltlos[n] = weg;
        }
    }

    /// what stands with nothing broken about it, as few rectangles
    fn beruhigen(&mut self) {
        let (nu, nv) = (self.nu, self.nv);
        let mut da: Vec<bool> = (0..nu * nv).map(|n| {
            let (i, j) = ((n % nu) as i32, (n / nu) as i32);
            self.ganz || !self.haltlos[n] && (-1..=1).all(|b| (-1..=1).all(|a| self.an(i + a, j + b) != Feld::Weg))
        }).collect();
        self.still = da.clone();
        for j in 0..nv {
            let mut i = 0;
            while i < nu {
                if !da[j * nu + i] {
                    i += 1;
                    continue;
                }
                let e = (i..nu).find(|m| !da[j * nu + m]).unwrap_or(nu);
                let f = (j + 1..nv).find(|q| !(i..e).all(|m| da[q * nu + m])).unwrap_or(nv);
                for q in j..f {
                    da[q * nu + i..q * nu + e].fill(false);
                }
                self.ruhig.push([i, j, e, f]);
                i = e;
            }
        }
    }

    /// the line's place on the edge k of a tile that stands: about its middle, a little into what is gone
    fn mitte(&self, i: i32, j: i32, k: usize) -> P2 {
        let e = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
        let (p, q) = (e[k], e[(k + 1) % 4]);
        let (a, b) = (self.knoten(p.0, p.1), self.knoten(q.0, q.1));
        if self.zacken <= 0.0 {
            return [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])];
        }
        // (the same from both sides: the edge's own number)
        let nr = (p.0 + q.0) as u32 * 4099 + (p.1 + q.1) as u32;
        let (s, t) = (wuerfel(self.salz ^ 0x77A3, nr), wuerfel(self.salz ^ 0x2C95, nr));
        let u = 0.34 + 0.32 * s;
        let m = [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u];
        let weit = |v: &[f32], i: i32| { let i = i.clamp(0, v.len() as i32 - 2) as usize; v[i + 1] - v[i] };
        let tief = if k & 1 == 1 { weit(&self.x, i + NEBEN[k].0) } else { weit(&self.y, j + NEBEN[k].1) };
        let raus = t * (1.6 * self.zacken).min(0.34 * tief);
        [m[0] + NEBEN[k].0 as f32 * raus, m[1] + NEBEN[k].1 as f32 * raus]
    }

    /// what stands of one tile: a convex piece, counter-clockwise
    pub fn stueck(&self, i: usize, j: usize, v: &mut Vec<P2>) {
        v.clear();
        let (i, j) = (i as i32, j as i32);
        let f = self.an(i, j);
        if f == Feld::Weg {
            return;
        }
        let e = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
        let weg = |k: usize| f == Feld::Da && self.an(i + NEBEN[k].0, j + NEBEN[k].1) == Feld::Weg;
        for k in 0..4 {
            // (the corner between the last edge and this one)
            if !(weg(k) && weg((k + 3) % 4)) {
                v.push(self.knoten(e[k].0, e[k].1));
            }
            if weg(k) {
                v.push(self.mitte(i, j, k));
            }
        }
    }

    /// what its neighbours leave standing in the corners of a tile that is gone
    pub fn zwickel(&self, i: usize, j: usize, mut f: impl FnMut([P2; 3])) {
        let (i, j) = (i as i32, j as i32);
        if self.an(i, j) != Feld::Weg {
            return;
        }
        let e = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
        for k in 0..4 {
            let vor = (k + 3) % 4;
            let da = |d: (i32, i32)| self.an(i + d.0, j + d.1) == Feld::Da;
            if da(NEBEN[k]) && da(NEBEN[vor]) && da((NEBEN[k].0 + NEBEN[vor].0, NEBEN[k].1 + NEBEN[vor].1)) && self.drin(i + NEBEN[k].0, j + NEBEN[k].1) && self.drin(i + NEBEN[vor].0, j + NEBEN[vor].1) {
                let m = |k: usize| self.mitte(i + NEBEN[k].0, j + NEBEN[k].1, (k + 2) % 4);
                f([self.knoten(e[k].0, e[k].1), m(k), m(vor)]);
            }
        }
    }

    fn drin(&self, i: i32, j: i32) -> bool {
        i >= 0 && j >= 0 && i < self.nu as i32 && j < self.nv as i32
    }

    /// everything that stands of its tiles, in convex pieces: `f(piece, a tile of it)`.  `nur`: which kinds of tiles; a rectangle of many tiles is one piece where
    /// `gleich` has the same number for all of them
    pub fn stuecke(&self, nur: &dyn Fn(Feld) -> bool, gleich: &dyn Fn(usize) -> u32, f: &mut dyn FnMut(&[P2], (usize, usize))) {
        let mut v = Vec::with_capacity(8);
        let mut fertig = alloc::vec![false; self.nu * self.nv];
        for j in 0..self.nv {
            for i in 0..self.nu {
                let n = j * self.nu + i;
                if fertig[n] {
                    continue;
                }
                if !self.still[n] {
                    if self.feld[n] != Feld::Weg && nur(self.feld[n]) {
                        self.stueck(i, j, &mut v);
                        f(&v, (i, j));
                    } else if nur(Feld::Da) {
                        self.zwickel(i, j, |d| f(&d, (i, j)));
                    }
                    continue;
                }
                if !nur(self.feld[n]) {
                    continue;
                }
                let (g, was) = (gleich(n), self.feld[n]);
                let passt = |m: usize| self.still[m] && !fertig[m] && self.feld[m] == was && gleich(m) == g;
                let e = (i..self.nu).find(|q| !passt(j * self.nu + q)).unwrap_or(self.nu);
                let o = (j + 1..self.nv).find(|q| !(i..e).all(|m| passt(q * self.nu + m))).unwrap_or(self.nv);
                for q in j..o {
                    fertig[q * self.nu + i..q * self.nu + e].fill(true);
                }
                f(&[[self.x[i], self.y[j]], [self.x[e], self.y[j]], [self.x[e], self.y[o]], [self.x[i], self.y[o]]], (i, j));
            }
        }
    }

    /// the lines along which it broke, what stands on their left; closed ones end where they begin
    pub fn zuege(&self) -> Vec<Vec<P2>> {
        let mut aus = Vec::new();
        if self.ganz {
            return aus;
        }
        let (nu, nv) = (self.nu as i32, self.nv as i32);
        let kante = |i: i32, j: i32, k: usize| self.drin(i, j) && self.an(i, j) == Feld::Da && self.drin(i + NEBEN[k].0, j + NEBEN[k].1) && self.an(i + NEBEN[k].0, j + NEBEN[k].1) == Feld::Weg;
        let nr = |i: i32, j: i32, k: usize| ((j * nu + i) * 4) as usize + k;
        // (what comes after an edge: the next one, whether the line goes through the crossing between them)
        let weiter = |i: i32, j: i32, k: usize| -> (Option<(i32, i32, usize)>, bool) {
            let s = (i + HIN[k].0, j + HIN[k].1);
            let w = (s.0 + NEBEN[k].0, s.1 + NEBEN[k].1);
            if !self.drin(s.0, s.1) {
                return (None, true);
            }
            match (self.an(s.0, s.1), self.an(w.0, w.1)) {
                (Feld::Weg, _) => (Some((i, j, (k + 1) % 4)), false),
                (Feld::Da, Feld::Weg) => (Some((s.0, s.1, k)), true),
                (Feld::Da, Feld::Da) => (Some((w.0, w.1, (k + 3) % 4)), false),
                _ => (None, true),
            }
        };
        let mut hat_vor = alloc::vec![false; (nu * nv * 4) as usize];
        let mut alle = Vec::new();
        for j in 0..nv {
            for i in 0..nu {
                for k in 0..4 {
                    if kante(i, j, k) {
                        alle.push((i, j, k));
                        if let (Some(n), _) = weiter(i, j, k) {
                            hat_vor[nr(n.0, n.1, n.2)] = true;
                        }
                    }
                }
            }
        }
        let mut fertig = alloc::vec![false; hat_vor.len()];
        // (those that begin somewhere, then the rings)
        for ringe in [false, true] {
            for &(i, j, k) in &alle {
                if fertig[nr(i, j, k)] || !ringe && hat_vor[nr(i, j, k)] {
                    continue;
                }
                let ecke = |i: i32, j: i32, k: usize| { let e = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)][k % 4]; self.knoten(e.0, e.1) };
                let mut z: Vec<P2> = Vec::new();
                if !ringe {
                    z.push(ecke(i, j, k));
                }
                let (mut q, erste) = ((i, j, k), (i, j, k));
                loop {
                    fertig[nr(q.0, q.1, q.2)] = true;
                    z.push(self.mitte(q.0, q.1, q.2));
                    let (n, durch) = weiter(q.0, q.1, q.2);
                    if durch {
                        z.push(ecke(q.0, q.1, q.2 + 1));
                    }
                    match n {
                        Some(n) if n == erste => { z.push(z[0]); break; }
                        Some(n) if !fertig[nr(n.0, n.1, n.2)] => q = n,
                        _ => break,
                    }
                }
                aus.push(z);
            }
        }
        aus
    }

    /// is a place of the sheet gone (beyond its edge: as at its edge)
    pub fn weg(&self, x: f32, y: f32) -> bool {
        let n = |v: &[f32], a: f32| (v.partition_point(|q| *q <= a) as i32 - 1).clamp(0, v.len() as i32 - 2);
        self.an(n(&self.x, x), n(&self.y, y)) == Feld::Weg
    }

    /// which tile a place is in
    pub fn kachel(&self, x: f32, y: f32) -> (usize, usize) {
        let n = |v: &[f32], a: f32| (v.partition_point(|q| *q <= a) as i32 - 1).clamp(0, v.len() as i32 - 2) as usize;
        (n(&self.x, x), n(&self.y, y))
    }

    /// is there nothing any more that would hold a thing at this place: the wall is gone, or it was open and the wall about it is gone
    pub fn haltlos(&self, x: f32, y: f32) -> bool {
        let n = |v: &[f32], a: f32| (v.partition_point(|q| *q <= a) as i32 - 1).clamp(0, v.len() as i32 - 2) as usize;
        let k = n(&self.y, y) * self.nu + n(&self.x, x);
        self.feld[k] == Feld::Weg || self.haltlos[k]
    }

    fn bereich(&self, lo: P2, hi: P2) -> [usize; 4] {
        let n = |v: &[f32], a: f32| (v.partition_point(|q| *q <= a) as i32 - 1).clamp(0, v.len() as i32 - 2) as usize;
        [n(&self.x, lo[0]), n(&self.y, lo[1]), n(&self.x, hi[0]) + 1, n(&self.y, hi[1]) + 1]
    }
}

// ---- cutting

#[derive(Clone, Copy)]
struct Punkt {
    p: V,
    n: V,
    uv: P2,
    q: P2,
}

fn zwischen(a: &Punkt, b: &Punkt, t: f32) -> Punkt {
    let m = |a: V, b: V| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
    Punkt { p: m(a.p, b.p), n: m(a.n, b.n), uv: [a.uv[0] + (b.uv[0] - a.uv[0]) * t, a.uv[1] + (b.uv[1] - a.uv[1]) * t], q: [a.q[0] + (b.q[0] - a.q[0]) * t, a.q[1] + (b.q[1] - a.q[1]) * t] }
}

/// what of a polygon lies in a convex piece (counter-clockwise)
fn kappen(v: &[Punkt], in_: &[P2], alt: &mut Vec<Punkt>, neu: &mut Vec<Punkt>) {
    alt.clear();
    alt.extend_from_slice(v);
    for k in 0..in_.len() {
        let (a, b) = (in_[k], in_[(k + 1) % in_.len()]);
        let d = [b[0] - a[0], b[1] - a[1]];
        if d[0].abs() + d[1].abs() < 1e-6 {
            continue;
        }
        let ab = |p: &Punkt| d[0] * (p.q[1] - a[1]) - d[1] * (p.q[0] - a[0]);
        neu.clear();
        for i in 0..alt.len() {
            let (p, q) = (&alt[i], &alt[(i + 1) % alt.len()]);
            let (u, w) = (ab(p), ab(q));
            if u >= 0.0 {
                neu.push(*p);
            }
            if (u > 0.0 && w < 0.0) || (u < 0.0 && w > 0.0) {
                neu.push(zwischen(p, q, u / (u - w)));
            }
        }
        core::mem::swap(alt, neu);
        if alt.len() < 3 {
            alt.clear();
            return;
        }
    }
}

/// a convex piece cut by another one, in the sheet alone
pub fn schnittmenge(v: &[P2], in_: &[P2]) -> Vec<P2> {
    let mut alt = v.to_vec();
    for k in 0..in_.len() {
        let (a, b) = (in_[k], in_[(k + 1) % in_.len()]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let ab = |p: &P2| d[0] * (p[1] - a[1]) - d[1] * (p[0] - a[0]);
        let mut neu = Vec::with_capacity(alt.len() + 1);
        for i in 0..alt.len() {
            let (p, q) = (alt[i], alt[(i + 1) % alt.len()]);
            let (u, w) = (ab(&p), ab(&q));
            if u >= 0.0 {
                neu.push(p);
            }
            if (u > 0.0 && w < 0.0) || (u < 0.0 && w > 0.0) {
                let t = u / (u - w);
                neu.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
            }
        }
        alt = neu;
        if alt.len() < 3 {
            return Vec::new();
        }
    }
    alt
}

/// what a convex piece (counter-clockwise) leaves of another one, in convex pieces
pub fn ohne(v: &[P2], in_: &[P2]) -> Vec<Vec<P2>> {
    if schnittmenge(v, in_).len() < 3 {
        return alloc::vec![v.to_vec()];
    }
    let mut aus = Vec::new();
    let mut rest = v.to_vec();
    for k in 0..in_.len() {
        let (a, b) = (in_[k], in_[(k + 1) % in_.len()]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let ab = |p: &P2| d[0] * (p[1] - a[1]) - d[1] * (p[0] - a[0]);
        let (mut hier, mut dort) = (Vec::with_capacity(rest.len() + 1), Vec::new());
        for i in 0..rest.len() {
            let (p, q) = (rest[i], rest[(i + 1) % rest.len()]);
            let (u, w) = (ab(&p), ab(&q));
            if u >= 0.0 { hier.push(p) } else { dort.push(p) }
            if (u >= 0.0) != (w >= 0.0) {
                let t = u / (u - w);
                let m = [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t];
                hier.push(m);
                dort.push(m);
            }
        }
        if dort.len() > 2 {
            aus.push(dort);
        }
        rest = hier;
        if rest.len() < 3 {
            break;
        }
    }
    aus
}

// ---- a building's sheets

/// where a sheet lies in the picture
#[derive(Clone, Copy, Debug)]
pub struct Ebene {
    pub o: V,
    pub u: V,
    pub v: V,
    pub n: V,
}

impl Lage for Ebene {
    fn p(&self, a: f32, y: f32, b: f32) -> V {
        [0, 1, 2].map(|k| self.o[k] + self.u[k] * a + self.v[k] * y + self.n[k] * b)
    }

    fn d(&self, a: f32, y: f32, b: f32) -> V {
        [0, 1, 2].map(|k| self.u[k] * a + self.v[k] * y + self.n[k] * b)
    }

    fn verband(&self, _: Stoff) -> [f32; 2] {
        [1.0, 8.0]
    }
}

/// an opening with an arch: its outline in the sheet; does it join two wings (nothing is in it)
pub struct Bogen {
    pub umriss: Vec<P2>,
    pub durch: bool,
}

pub struct Blatt {
    pub t: Tafel,
    pub e: Ebene,
    /// its length, its height
    pub l: P2,
    /// where its core is gone; where its outer layer is, too
    pub kern: Riss,
    pub schale: Riss,
    /// the roof's edge over a gable (convex, counter-clockwise): the wall ends there
    pub giebel: Option<Vec<P2>>,
    /// a slope's own outline with its eaves, as the building's picture has it (`umrisse`)
    pub umriss: Option<Vec<P2>>,
    /// its windows and doors under an arch (convex, counter-clockwise; `rundbogen`): its tiles know them only in steps
    pub boegen: Vec<Bogen>,
    /// nothing is in it: an open side, a wing's end inside of another one
    pub leer: bool,
}

pub struct Blaetter<'a> {
    pub w: &'a Werk,
    pub v: Vec<Blatt>,
    /// the picture's place of the building's frame: its zero there
    pub null: V,
    /// (farther off) its holes in steps of so many metres
    pub grob: Option<f32>,
    /// it burnt
    pub brand: bool,
    /// how deep its walls stand in the ground (y of the picture)
    pub unten: f32,
    /// (seen from inside) the doors that lead out: what the front shows of them is taken out (`tuer_raus`) or only looked at
    pub tueren: Vec<super::tueren::Stelle>,
    pub tuer_raus: bool,
}

/// how far the line's places lie aside near by (m)
const ZACKEN: f32 = 0.055;

impl<'a> Blaetter<'a> {
    /// `null`: where the zero of the building's frame (the place's middle, the building's floor) lies in the picture; `nah`: with a rough edge
    pub fn neu(w: &'a Werk, null: V, grob: Option<f32>) -> Blaetter<'a> {
        // (to see the check fail: t_truemmer.rs)
        let roh = crate::flag("--pixelrand");
        let v = w.a.tafeln.iter().enumerate().map(|(n, t)| {
            let (x, y) = (w.a.linien_x(t), w.a.linien_y(t));
            let l = [x[x.len() - 1], y[y.len() - 1]];
            let salz = w.nr.1.wrapping_mul(0x9E37_79B9) ^ (n as u32) << 5;
            let zacken = if roh { 0.0 } else { grob.map_or(ZACKEN, |g| 0.16 * g) };
            let aussen = matches!(t.rolle, Rolle::Aussen | Rolle::Innen);
            let riss = |grenze: u8, zacken: f32, salz: u32| match grob {
                None => Riss::neu(x, y, felder(w, t, grenze), zacken, salz),
                // (farther off plaster that fell is only another colour)
                Some(je) => { let (x, y, f) = vergroebern(x, y, &felder(w, t, if aussen { WEG } else { grenze }), je); Riss::neu(&x, &y, f, zacken, salz) }
            };
            let trakt = &w.trakte[t.trakt as usize];
            let traufe = trakt.traufe() - t.o[1];
            let giebel = (t.rolle == Rolle::Aussen && l[1] > traufe + 0.15 && t.v[1] > 0.99).then(|| umriss(trakt.dach, l[0], traufe, trakt.dachhoch)).flatten();
            Blatt { leer: (0..t.nu() * t.nv()).all(|k| w.a.fuell[t.erste as usize + k] == Fuell::Leer), t: *t, e: Ebene { o: plus(null, t.o), u: t.u, v: t.v, n: t.aussen() }, l, kern: riss(WEG, zacken, salz), schale: riss(SCHALE, 1.3 * zacken, if grob.is_some() { salz } else { salz ^ 0x5C }), giebel, umriss: None, boegen: Vec::new() }
        }).collect();
        let mut b = Blaetter { w, v, null, grob, brand: false, unten: null[1] - 0.6, tueren: Vec::new(), tuer_raus: false };
        // (a roof under another wing, a wall behind a neighbour: the sheet says nothing of it.  It goes when nothing stands about it any more)
        if w.stand.iter().any(|s| *s >= WEG) {
            const ALLE: [Rolle; 6] = [Rolle::Aussen, Rolle::Innen, Rolle::Decke, Rolle::Dach, Rolle::Kamin, Rolle::Stuetze];
            for n in 0..b.v.len() {
                let t = &b.v[n].t;
                let von = t.erste as usize;
                if w.a.fuell[von..von + t.nu() * t.nv()].iter().any(|f| *f != Fuell::Leer) {
                    continue;
                }
                let steht = (0..25).any(|k| { let q = &b.v[n]; b.steht_bei(q.e.p(q.l[0] * (k % 5) as f32 / 4.0, q.l[1] * (k / 5) as f32 / 4.0, -0.1), 1.0, &ALLE, n) });
                if !steht {
                    let q = &mut b.v[n];
                    for r in [&mut q.kern, &mut q.schale] {
                        r.ganz = false;
                        r.feld.fill(Feld::Weg);
                        r.still.fill(false);
                        r.ruhig.clear();
                    }
                }
            }
        }
        b
    }

    /// the arches of a building's walls, as its front has them.  `b`: its place's buildings, `haus`: which of them
    pub fn rundbogen(&mut self, b: &landstrich::typen::Bestand, haus: usize) {
        use landstrich::kirchenbau::{wand, Form};
        let null = self.null;
        let durchgaenge = landstrich::aufbau::tafeln::durchgaenge(b, haus);
        for i in 0..self.w.trakte.len() {
            let t = self.w.trakte[i];
            let fenster = landstrich::aufbau::tafeln::oeffnungen(b, haus, i);
            for n in 0..4 {
                let w = wand(&t, n);
                let durch = durchgaenge.iter().filter(|d| (d.0, d.1) == (i, n)).map(|d| (d.2.bogen, true));
                for (o, durch) in fenster[n].iter().map(|o| (o.bogen, false)).chain(durch).filter_map(|o| Some((o.0?, o.1))) {
                    // ---- its outline: the sill, up its right side, over its top, down the left one
                    let mut v: Vec<P2> = Vec::new();
                    if o.form != Form::Kreis {
                        v.extend([[o.x - o.halb, o.unten], [o.x + o.halb, o.unten]]);
                    }
                    let kreis = |v: &mut Vec<P2>, m: P2, r: P2, von: f32, bis: f32, n: usize| v.extend((0..=n).map(|k| {
                        let (s, c) = landstrich::math::sin_cos(von + (bis - von) * k as f32 / n as f32);
                        [m[0] + r[0] * c, m[1] + r[1] * s]
                    }));
                    let pi = core::f32::consts::PI;
                    let mitte = [o.x, o.kaempfer];
                    match o.form {
                        Form::Gerade => {}
                        Form::Kreis => kreis(&mut v, mitte, [o.halb; 2], 0.0, 2.0 * pi * 19.0 / 20.0, 19),
                        Form::Rund => kreis(&mut v, mitte, [o.halb; 2], 0.0, pi, 12),
                        Form::Flach(k) => kreis(&mut v, mitte, [o.halb, k * o.halb], 0.0, pi, 10),
                        Form::Spitz(k) => {
                            let r = 2.0 * o.halb * k;
                            let auf = landstrich::math::atan2(o.stich(), r - o.halb);
                            kreis(&mut v, [o.x + o.halb - r, o.kaempfer], [r; 2], 0.0, auf, 6);
                            v.pop();
                            kreis(&mut v, [o.x - o.halb + r, o.kaempfer], [r; 2], pi - auf, pi, 6);
                        }
                    }
                    let p = |a: f32, y: f32| { let q = w.ort(a, 0.0); plus(null, [q.0, y, q.1]) };
                    let m = p(o.x, o.kaempfer);
                    let da = self.v.iter_mut().find(|b| b.t.trakt as usize == i && b.t.rolle == Rolle::Aussen && b.e.n[0] * w.aus.0 + b.e.n[2] * w.aus.1 > 0.99 && {
                        let d = minus(m, b.e.o);
                        punkt(d, b.e.n).abs() < 0.3 && punkt(d, b.e.u) > 0.0 && punkt(d, b.e.u) < b.l[0] && punkt(d, b.e.v) > 0.0 && punkt(d, b.e.v) < b.l[1]
                    });
                    if let Some(b) = da {
                        let mut v: Vec<P2> = v.iter().map(|q| { let d = minus(p(q[0], q[1]), b.e.o); [punkt(d, b.e.u), punkt(d, b.e.v)] }).collect();
                        // (a sheet that counts the other way)
                        let flaeche: f32 = (0..v.len()).map(|k| { let (a, b) = (v[k], v[(k + 1) % v.len()]); a[0] * b[1] - a[1] * b[0] }).sum();
                        if flaeche < 0.0 {
                            v.reverse();
                        }
                        b.boegen.push(Bogen { umriss: v, durch });
                    }
                }
            }
        }
    }

    /// what each slope of the roof reaches over: the hull of the faces that lie in it
    pub fn umrisse(&mut self, teile: &[(Stoff, Netz)]) {
        let mut orte: Vec<Vec<P2>> = alloc::vec![Vec::new(); self.v.len()];
        for (_, m) in teile {
            for d in m.3.chunks_exact(3) {
                let p = [d[0], d[1], d[2]].map(|k| m.0[k as usize]);
                let g = kreuz(minus(p[1], p[0]), minus(p[2], p[0]));
                // (a face of some size: a tile's end is none)
                if punkt(g, g) < 0.3 {
                    continue;
                }
                let g = einheit(g);
                for (b, o) in self.v.iter().zip(&mut orte).filter(|q| q.0.t.rolle == Rolle::Dach) {
                    if punkt(g, b.e.n).abs() < 0.97 {
                        continue;
                    }
                    let q = p.map(|p| { let d = minus(p, b.e.o); [punkt(d, b.e.u), punkt(d, b.e.v), punkt(d, b.e.n)] });
                    // (over the wall the eaves of a steep slope stand farther out than its sheet does)
                    if q.iter().all(|q| q[2].abs() < if (-0.45..0.05).contains(&q[1]) { 0.40 } else { 0.13 } && q[0] > -1.2 && q[1] > -1.2 && q[0] < b.l[0] + 1.2 && q[1] < b.l[1] + 1.2) {
                        o.extend(q.map(|q| [q[0], q[1]]));
                    }
                }
            }
        }
        for (b, mut o) in self.v.iter_mut().zip(orte) {
            // (a flat one ends at its parapet's inner face, its ceiling lies on the wall under that: a thin wall leaves a slit between them)
            if b.e.n[1] > 0.99 {
                let ecken = [[0.03, 0.03], [b.l[0] - 0.03, 0.03], [b.l[0] - 0.03, b.l[1] - 0.03], [0.03, b.l[1] - 0.03]];
                if ecken.iter().all(|e| o.iter().any(|q| (q[0] - e[0]).abs() < 0.5 && (q[1] - e[1]).abs() < 0.5)) {
                    o.extend(ecken);
                }
            }
            b.umriss = huelle(o);
            // ---- a dome, an apse's roof: its picture has other sides than its sheets, only a corner of one may lie in the sheet's plane.  The sheet's own outline
            // counts too: as broad as it is far from the axis
            let t = &self.w.trakte[(b.t.trakt as usize).min(self.w.trakte.len() - 1)];
            if t.hat(merkmal::RUND) && (0.05..0.99).contains(&b.e.n[1]) && let Some(g) = &b.umriss {
                let weit = |y: f32| { let d = minus(b.e.p(0.5 * b.l[0], y, 0.0), self.null); landstrich::math::sqrt((d[0] - t.x) * (d[0] - t.x) + (d[2] - t.z) * (d[2] - t.z)) };
                let (r0, r1) = (weit(0.0), weit(b.l[1]));
                let [h0, h1] = [r0, r1].map(|r| 0.5 * b.l[0] * r / r0.max(r1).max(0.1));
                let m = 0.5 * b.l[0];
                b.umriss = huelle(g.iter().copied().chain([[m - h0, 0.0], [m + h0, 0.0], [m + h1, b.l[1]], [m - h1, b.l[1]]]).collect());
            }
        }
    }

    /// nothing but panes is broken
    pub fn heil(&self) -> bool {
        self.v.iter().all(|b| b.schale.ganz)
    }

    /// the sheet a face belongs to: `p` its middle, n where it looks (the picture's places).  Outer walls, roofs, chimneys
    pub fn zu(&self, p: V, n: V) -> Option<usize> {
        let mut best: Option<(f32, usize)> = None;
        for (i, b) in self.v.iter().enumerate() {
            // (one with nothing in it never breaks: what lay on it would stay for ever)
            if b.leer || !matches!(b.t.rolle, Rolle::Aussen | Rolle::Dach | Rolle::Kamin) {
                continue;
            }
            let d = minus(p, b.e.o);
            let (x, y, z) = (punkt(d, b.e.u), punkt(d, b.e.v), punkt(d, b.e.n));
            let neben = (-x).max(x - b.l[0]).max(0.0) + (-y).max(y - b.l[1]).max(0.0);
            let k = if z >= 0.0 { z } else { -1.35 * z } + 1.05 * neben + 0.22 * (1.0 - punkt(n, b.e.n).max(0.0)) + if b.t.rolle == Rolle::Kamin { 0.05 } else { 0.0 };
            if best.is_none_or(|q| k < q.0) {
                best = Some((k, i));
            }
        }
        best.map(|b| b.1)
    }

    /// how high a chimney (its sheet) still stands, over the sheet's lower edge: 0 its head is there.  Its bricks carry themselves a little over what stands beside
    /// it, not alone a whole house high
    pub fn schaft(&self, b: &Blatt) -> f32 {
        let dick = b.t.dick[0] + b.t.dick[1];
        let unten = self.null[1] - b.e.o[1];
        let mut kopf = true;
        for j in 0..4 {
            kopf &= !b.kern.weg(0.5 * b.l[0], (b.l[1] - 0.1) * (j as f32 + 0.5) / 4.0);
        }
        // (up to where something beside it stands)
        let (mut y, mut bis) = (unten + 0.5, unten);
        while y < 0.6 {
            if self.steht_bei(b.e.p(0.5 * b.l[0], y, -0.5 * dick), 1.6, &[Rolle::Aussen, Rolle::Innen, Rolle::Decke, Rolle::Dach], usize::MAX) {
                bis = y;
            }
            y += 0.5;
        }
        if kopf && bis > -2.8 { 0.0 } else { (bis + 0.3 + 1.5 * wuerfel(self.w.nr.1 ^ b.t.erste, 1)).min(-0.05) }
    }

    /// the floor that lies on a beam from a to e: how many of the places along it stand, how many are gone
    fn boden_ueber(&self, a: V, e: V) -> [usize; 2] {
        let mut zahl = [0usize; 2];
        for i in 0..9 {
            let t = (i as f32 + 0.5) / 9.0;
            let p = [0, 1, 2].map(|c| a[c] + (e[c] - a[c]) * t);
            for b in self.v.iter().filter(|b| b.t.rolle == Rolle::Decke) {
                let d = minus(p, b.e.o);
                let (x, y, z) = (punkt(d, b.e.u), punkt(d, b.e.v), punkt(d, b.e.n));
                if x > 0.0 && y > 0.0 && x < b.l[0] && y < b.l[1] && z.abs() < 0.6 {
                    zahl[usize::from(b.kern.weg(x, y))] += 1;
                }
            }
        }
        zahl
    }

    /// how high the underside of the ceiling or the roof over a place is, where it is still there
    pub fn decke_ueber(&self, p: V) -> Option<f32> {
        let mut best: Option<f32> = None;
        for b in self.v.iter().filter(|b| matches!(b.t.rolle, Rolle::Decke | Rolle::Dach) && b.e.n[1].abs() > 0.15) {
            let t = punkt(minus(b.e.o, p), b.e.n) / b.e.n[1];
            let d = minus([p[0], p[1] + t, p[2]], b.e.o);
            let (x, y) = (punkt(d, b.e.u), punkt(d, b.e.v));
            if t < 0.0 || x < 0.0 || y < 0.0 || x >= b.l[0] || y >= b.l[1] {
                continue;
            }
            let k = |v: &[f32], a: f32| (v.partition_point(|q| *q <= a) as i32 - 1).clamp(0, v.len() as i32 - 2);
            let (i, j) = (k(&b.kern.x, x), k(&b.kern.y, y));
            if b.kern.an(i, j) != Feld::Da {
                continue;
            }
            let h = p[1] + if b.e.n[1] > 0.0 { t - (b.t.dick[0] + b.t.dick[1]) / b.e.n[1] } else { t };
            if best.is_none_or(|v| h < v) {
                best = Some(h);
            }
        }
        best
    }

    /// does something of these kinds of sheets stand within `r` of a place
    pub fn steht_bei(&self, p: V, r: f32, arten: &[Rolle], ohne: usize) -> bool {
        self.v.iter().enumerate().any(|(i, b)| {
            if i == ohne || !arten.contains(&b.t.rolle) {
                return false;
            }
            let d = minus(p, b.e.o);
            let (x, y, z) = (punkt(d, b.e.u), punkt(d, b.e.v), punkt(d, b.e.n));
            let dick = b.t.dick[0] + b.t.dick[1];
            z < r && z > -dick - r && x > -r && y > -r && x < b.l[0] + r && y < b.l[1] + r && {
                let k = |v: &[f32], a: f32| (v.partition_point(|q| *q <= a) as i32 - 1).clamp(0, v.len() as i32 - 2) as usize;
                let (i, j) = (k(self.w.a.linien_x(&b.t), x), k(self.w.a.linien_y(&b.t), y));
                let n = b.t.nr(i, j);
                // (what the picture shows: a crumb that nothing holds is not there)
                self.w.a.fuell[n] == Fuell::Stoff && self.w.stand[n] < WEG && (self.grob.is_some() || b.kern.an(i as i32, j as i32) != Feld::Weg)
            }
        })
    }
}

/// the convex hull, counter-clockwise
fn huelle(p: Vec<P2>) -> Option<Vec<P2>> {
    // (in tenths of a millimetre, exact: with a tolerance here a corner over one that lies a hair farther out was taken for a point of the side beside it, and
    // with it half the slope was gone from inside)
    let mut p: Vec<[i64; 2]> = p.iter().map(|q| q.map(|v| (v * 1e4) as i64)).collect();
    p.sort_unstable();
    p.dedup();
    if p.len() < 3 {
        return None;
    }
    let quer = |o: [i64; 2], a: [i64; 2], b: [i64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut v: Vec<[i64; 2]> = Vec::new();
    for runde in 0..2 {
        let anf = v.len();
        let nimm = |q: [i64; 2], v: &mut Vec<[i64; 2]>| {
            while v.len() >= anf + 2 && quer(v[v.len() - 2], v[v.len() - 1], q) <= 0 {
                v.pop();
            }
            v.push(q);
        };
        if runde == 0 { p.iter().for_each(|q| nimm(*q, &mut v)) } else { p.iter().rev().for_each(|q| nimm(*q, &mut v)) }
        v.pop();
    }
    // (then without the corners that are none: a hair off the line between the two beside them, a finger beside the next)
    let mut v: Vec<P2> = v.into_iter().map(|q| q.map(|v| v as f32 * 1e-4)).collect();
    let mut i = 0;
    while i < v.len() && v.len() > 3 {
        let (o, a, b) = (v[(i + v.len() - 1) % v.len()], v[i], v[(i + 1) % v.len()]);
        let weit = |p: P2, q: P2| landstrich::math::sqrt((q[0] - p[0]) * (q[0] - p[0]) + (q[1] - p[1]) * (q[1] - p[1]));
        let neben = ((a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])).abs() / weit(o, b).max(1e-3);
        if neben < 0.002 || weit(o, a) < 0.01 && neben < 0.01 { v.remove(i); } else { i += 1; }
    }
    (v.len() >= 3).then_some(v)
}

/// a building as its picture has it: the forces hold a piece of wall by a window's frame, by a corner of a tile; what touches nothing one sees that stands on the
/// ground is gone here too, so that nothing hangs in the air
pub fn geerdet(mut w: Werk) -> Werk {
    if w.stand.iter().zip(&w.a.fuell).any(|(s, f)| *s >= WEG && *f != Fuell::Leer) {
        for n in splitter(&w) {
            w.stand[n as usize] = WEG;
        }
        for n in schwebend(&w) {
            w.stand[n as usize] = WEG;
        }
    }
    w
}

/// strips of tiles that are left where the wide ones beside them are gone: a floor's last hand's breadth along a wall, a wall's under a ceiling.  Nothing stays
/// there like a beam
fn splitter(w: &Werk) -> Vec<u32> {
    const SCHMAL: f32 = 0.35;
    const LANG: f32 = 1.1;
    let a = &w.a;
    let mut weg = Vec::new();
    for t in a.tafeln.iter().filter(|t| !matches!(t.rolle, Rolle::Kamin | Rolle::Stuetze)) {
        let (nu, nv, o) = (t.nu(), t.nv(), t.erste as usize);
        let da = |i: usize, j: usize| a.fuell[o + j * nu + i] == Fuell::Stoff && w.stand[o + j * nu + i] < WEG;
        let fort = |i: usize, j: usize| a.fuell[o + j * nu + i] == Fuell::Stoff && w.stand[o + j * nu + i] >= WEG;
        // (along one side of the sheet, then along the other: walls only have them lying)
        for quer in [false, true] {
            if quer && t.rolle != Rolle::Decke && t.rolle != Rolle::Dach {
                continue;
            }
            let (l, m) = if quer { (a.linien_y(t), a.linien_x(t)) } else { (a.linien_x(t), a.linien_y(t)) };
            let (n, z) = if quer { (nv, nu) } else { (nu, nv) };
            let an = |i: usize, j: usize| if quer { (j, i) } else { (i, j) };
            for j in 0..z {
                // (a stump on the ground is one)
                if m[j + 1] - m[j] >= SCHMAL || j == 0 && !quer && t.rolle != Rolle::Decke && t.o[1] < 0.6 {
                    continue;
                }
                let allein = |i: usize| {
                    let ((p, q), unten, oben) = (an(i, j), j > 0, j + 1 < z);
                    let u = unten.then(|| an(i, j - 1));
                    let d = oben.then(|| an(i, j + 1));
                    da(p, q) && u.is_none_or(|u| !da(u.0, u.1)) && d.is_none_or(|d| !da(d.0, d.1)) && (u.is_some_and(|u| fort(u.0, u.1)) || d.is_some_and(|d| fort(d.0, d.1)))
                };
                let mut i = 0;
                while i < n {
                    let von = i;
                    while i < n && allein(i) {
                        i += 1;
                    }
                    if i > von && l[i] - l[von] > LANG {
                        weg.extend((von..i).map(|i| { let (p, q) = an(i, j); (o + q * nu + p) as u32 }));
                    }
                    i = i.max(von + 1);
                }
            }
        }
    }
    weg
}

/// a sheet of panes alone
fn nur_glas(w: &Werk, t: &Tafel) -> bool {
    let f = &w.a.fuell[t.erste as usize..t.erste as usize + t.nu() * t.nv()];
    !f.contains(&Fuell::Stoff) && f.contains(&Fuell::Scheibe)
}

/// how near two sheets are that hold each other (m): from this to twice as much
const NAH: f32 = 0.35;

fn wurzel_von(v: &mut [u32], mut i: u32) -> u32 {
    while v[i as usize] != i {
        v[i as usize] = v[v[i as usize] as usize];
        i = v[i as usize];
    }
    i
}

fn verbinden(v: &mut [u32], a: u32, b: u32) {
    let (a, b) = (wurzel_von(v, a), wurzel_von(v, b));
    // (the ground, the last one, stays on top)
    v[a.min(b) as usize] = a.max(b);
}

/// the tiles that stand but hang on nothing
fn schwebend(w: &Werk) -> Vec<u32> {
    let a = &w.a;
    let boden = a.fuell.len() as u32;
    let mut v: Vec<u32> = (0..=boden).collect();
    // ---- in a sheet: tile beside tile, a window as long as there is wall beside it
    let mut haelt: Vec<bool> = a.fuell.iter().zip(&w.stand).map(|(f, s)| *f == Fuell::Stoff && *s < WEG).collect();
    for t in &a.tafeln {
        let (nu, nv, o) = (t.nu(), t.nv(), t.erste as usize);
        if nur_glas(w, t) {
            for n in o..o + nu * nv {
                haelt[n] = a.fuell[n] != Fuell::Leer && w.stand[n] < WEG;
            }
        }
        for j in 0..nv {
            let z = o + j * nu;
            let mut i = 0;
            while i < nu {
                if !matches!(a.fuell[z + i], Fuell::Scheibe | Fuell::Tuer | Fuell::Tor) {
                    i += 1;
                    continue;
                }
                let von = i;
                while i < nu && matches!(a.fuell[z + i], Fuell::Scheibe | Fuell::Tuer | Fuell::Tor) {
                    i += 1;
                }
                if von > 0 && haelt[z + von - 1] || i < nu && haelt[z + i] {
                    for n in z + von..z + i {
                        haelt[n] = w.stand[n] < WEG;
                    }
                }
            }
        }
        for n in 0..nu * nv {
            if !haelt[o + n] {
                continue;
            }
            if n % nu > 0 && haelt[o + n - 1] {
                verbinden(&mut v, (o + n) as u32, (o + n - 1) as u32);
            }
            if n >= nu && haelt[o + n - nu] {
                verbinden(&mut v, (o + n) as u32, (o + n - nu) as u32);
            }
            if n < nu && t.o[1] < 0.6 {
                verbinden(&mut v, (o + n) as u32, boden);
            }
        }
    }
    for [auf, unter] in &a.stuetzen {
        if haelt[*auf as usize] && haelt[*unter as usize] {
            verbinden(&mut v, *auf, *unter);
        }
    }
    let lose = |v: &mut [u32]| -> Vec<u32> { let b = wurzel_von(v, boden); (0..boden).filter(|n| haelt[*n as usize] && wurzel_von(v, *n) != b).collect() };
    let offen = lose(&mut v);
    if offen.is_empty() {
        return offen;
    }
    // ---- sheet beside sheet: places of what hangs and of all that is near it
    let orte = |t: &Tafel, n: usize, f: &mut dyn FnMut([i32; 3])| {
        let (x, y) = (a.linien_x(t), a.linien_y(t));
        let (i, j) = (n % t.nu(), n / t.nu());
        let (lx, ly) = (x[i + 1] - x[i], y[j + 1] - y[j]);
        let (p, q) = ((lx / NAH) as usize + 1, (ly / NAH) as usize + 1);
        for k in 0..=p {
            for l in 0..=q {
                // (a little inside: a break rounds a tile's corners)
                let o = t.ort(x[i] + lx * (0.1 + 0.8 * k as f32 / p as f32), y[j] + ly * (0.1 + 0.8 * l as f32 / q as f32), 0.5 * (t.dick[0] + t.dick[1]));
                f(o.map(|c| (c / NAH + 8192.0) as i32));
            }
        }
    };
    let schluessel = |z: [i32; 3]| (z[0] as u64) << 40 | (z[1] as u64) << 20 | z[2] as u64;
    let tafel = |n: u32| &a.tafeln[a.tafel_von(n as usize)];
    let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
    for n in &offen {
        let t = tafel(*n);
        orte(t, (*n - t.erste) as usize, &mut |z| for k in 0..3 { (lo[k], hi[k]) = (lo[k].min(z[k] - 1), hi[k].max(z[k] + 1)) });
    }
    let mut feld: Vec<(u64, u32, u16)> = Vec::new();
    for (k, t) in a.tafeln.iter().enumerate() {
        for n in 0..t.nu() * t.nv() {
            let nr = t.erste + n as u32;
            if haelt[nr as usize] {
                orte(t, n, &mut |z| if (0..3).all(|k| z[k] >= lo[k] && z[k] <= hi[k]) { feld.push((schluessel(z), nr, k as u16)) });
            }
        }
    }
    feld.sort_unstable();
    feld.dedup();
    for n in &offen {
        let selbst = a.tafel_von(*n as usize) as u16;
        let t = &a.tafeln[selbst as usize];
        orte(t, (*n - t.erste) as usize, &mut |z| {
            for d in 0..9 {
                // (three cells in a row along the last one)
                let q = [z[0] + d % 3 - 1, z[1] + d / 3 - 1, z[2] - 1];
                let (von, bis) = (schluessel(q), schluessel([q[0], q[1], q[2] + 2]));
                let ab = feld.partition_point(|f| f.0 < von);
                // (in one sheet tiles hold each other by their edges alone, above)
                for f in feld[ab..].iter().take_while(|f| f.0 <= bis).filter(|f| f.2 != selbst) {
                    verbinden(&mut v, *n, f.1);
                }
            }
        });
    }
    lose(&mut v)
}

/// what is gone of a sheet from a state on.  Its tiles over a gable's edge or beside a hip have nothing in them: they go with the nearest one that has
fn felder(w: &Werk, t: &Tafel, grenze: u8) -> Vec<Feld> {
    let (nu, nv, o) = (t.nu(), t.nv(), t.erste as usize);
    let aussen = matches!(t.rolle, Rolle::Aussen | Rolle::Dach | Rolle::Kamin);
    let glas = nur_glas(w, t);
    let mut leer = 0;
    let mut v: Vec<Option<Feld>> = (0..nu * nv).map(|n| match w.a.fuell[o + n] {
        // (a glasshouse: its panes are the wall)
        Fuell::Scheibe | Fuell::Tuer | Fuell::Tor if glas => Some(if w.stand[o + n] >= WEG { Feld::Weg } else { Feld::Da }),
        Fuell::Stoff => Some(if w.stand[o + n] >= grenze { Feld::Weg } else { Feld::Da }),
        Fuell::Leer if aussen => { leer += 1; None }
        Fuell::Leer => Some(Feld::Offen),
        // (panes that are out, a door that lies there leave a hole with straight sides)
        _ => Some(Feld::Offen),
    }).collect();
    if leer == nu * nv {
        return alloc::vec![Feld::Offen; nu * nv];
    }
    while leer > 0 {
        let alt = v.clone();
        for n in 0..nu * nv {
            if alt[n].is_some() {
                continue;
            }
            let (i, j) = (n % nu, n / nu);
            let q = [(j > 0).then(|| n - nu), (i > 0).then(|| n - 1), (i + 1 < nu).then_some(n + 1), (j + 1 < nv).then_some(n + nu)];
            if let Some(f) = q.into_iter().flatten().filter_map(|m| alt[m]).find(|f| *f != Feld::Offen).or(q.into_iter().flatten().find_map(|m| alt[m])) {
                v[n] = Some(f);
                leer -= 1;
            }
        }
    }
    v.into_iter().map(|f| f.unwrap_or(Feld::Offen)).collect()
}

/// a grid's tiles put together until they are `je` long: gone where most of them is
fn vergroebern(x: &[f32], y: &[f32], feld: &[Feld], je: f32) -> (Vec<f32>, Vec<f32>, Vec<Feld>) {
    let linien = |v: &[f32]| -> Vec<usize> {
        let mut q = alloc::vec![0usize];
        for i in 1..v.len() {
            if v[i] - v[q[q.len() - 1]] >= je * 0.92 || i + 1 == v.len() {
                q.push(i);
            }
        }
        // (no sliver at the end)
        if q.len() > 2 && v[q[q.len() - 1]] - v[q[q.len() - 2]] < 0.45 * je {
            q.remove(q.len() - 2);
        }
        q
    };
    let (a, b) = (linien(x), linien(y));
    let nu = x.len() - 1;
    let mut f = Vec::with_capacity((a.len() - 1) * (b.len() - 1));
    for j in b.windows(2) {
        for i in a.windows(2) {
            let mut m = [0.0f32; 3];
            for q in j[0]..j[1] {
                for p in i[0]..i[1] {
                    m[feld[q * nu + p] as usize] += (x[p + 1] - x[p]) * (y[q + 1] - y[q]);
                }
            }
            f.push(if m[0] + m[1] <= 0.0 { Feld::Offen } else if m[1] > m[0] { Feld::Weg } else { Feld::Da });
        }
    }
    (a.iter().map(|i| x[*i]).collect(), b.iter().map(|i| y[*i]).collect(), f)
}

/// a gable wall under its roof: convex, counter-clockwise; None: it has none
fn umriss(d: Dachform, l: f32, traufe: f32, hoch: f32) -> Option<Vec<P2>> {
    let g = dach::giebel(d);
    let a = 0.5 * l;
    if g.is_empty() {
        return (d == Dachform::Pult).then(|| alloc::vec![[-0.01, -9.0], [l + 0.01, -9.0], [l + 0.01, traufe + hoch], [-0.01, traufe + hoch]]);
    }
    let mut v = alloc::vec![[0.0, -9.0], [l, -9.0]];
    v.extend(g.iter().map(|q| [a + q.0 * a, traufe + q.1 * hoch]));
    v.extend(g.iter().rev().filter(|q| q.0 > 0.0).map(|q| [a - q.0 * a, traufe + q.1 * hoch]));
    Some(v)
}

/// a window (a door, a gate) whose panes or leaf are gone: its sheet, where in it, how far back it lay, the worst that became of it, its picture's middle
#[derive(Clone, Copy, Debug)]
pub struct Hoehle {
    pub blatt: usize,
    pub x: P2,
    pub y: P2,
    pub tief: f32,
    pub stand: u8,
    pub tuer: bool,
}

#[derive(Default)]
pub struct Ergebnis {
    pub teile: Vec<(Stoff, Netz)>,
    pub hoehlen: Vec<Hoehle>,
    /// how many bodies went
    pub koerper: usize,
    /// the doors' leaves as the front has them
    pub tueren: Vec<super::tueren::Bild>,
}

/// so far past the edge of the sheet it lies nearest to a face is that sheet's (m): eaves, cornices
const UEBER: f32 = 1.5;

/// a gutter, a ledge as long as the building whose middle lies by a tower is not the tower's from end to end: what reaches far past the edge of its sheet is
/// cut there, each piece belongs to what it lies along
fn aufteilen(bl: &Blaetter, n: usize, m: &mut Netz, koerper: &[Koerper]) {
    let heil: Vec<bool> = bl.v.iter().map(|b| b.schale.ganz && b.kern.ganz).collect();
    let bis = m.3.len();
    let mut naechster = 0usize;
    let (mut alt, mut neu) = (Vec::with_capacity(12), Vec::with_capacity(12));
    for i in (0..bis).step_by(3) {
        while koerper.get(naechster).is_some_and(|k| k.bis.get(n).copied().unwrap_or(0) <= i) {
            naechster += 1;
        }
        let e = [m.3[i] as usize, m.3[i + 1] as usize, m.3[i + 2] as usize];
        let p = e.map(|k| m.0[k]);
        let lang = (0..3).map(|c| p.iter().map(|p| p[c]).fold(f32::MIN, f32::max) - p.iter().map(|p| p[c]).fold(f32::MAX, f32::min)).fold(0.0, f32::max);
        if lang < 2.0 * UEBER || koerper.get(naechster).is_some_and(|k| k.von.get(n).copied().unwrap_or(0) <= i) {
            continue;
        }
        let g = einheit(kreuz(minus(p[1], p[0]), minus(p[2], p[0])));
        let g = if punkt(g, m.1[e[0]]) < 0.0 { g.map(|v| -v) } else { g };
        let drei: Vec<Punkt> = e.iter().map(|k| Punkt { p: m.0[*k], n: m.1[*k], uv: m.2[*k], q: [0.0; 2] }).collect();
        // (a piece, the sheet it is: what reaches past that one's edges, or far before it or behind, is cut there and its pieces come again)
        let mut offen: Vec<(Vec<Punkt>, usize)> = alloc::vec![(drei, 0)];
        let mut fertig: Vec<(Vec<Punkt>, usize)> = Vec::new();
        while let Some((mut v, tiefe)) = offen.pop() {
            let mitte = [0, 1, 2].map(|c| v.iter().map(|p| p.p[c]).sum::<f32>() / v.len() as f32);
            let Some(nr) = bl.zu(mitte, g) else { fertig.push((v, usize::MAX)); continue };
            let b = &bl.v[nr];
            let an = [(b.e.u, 0.0, b.l[0]), (b.e.v, 0.0, b.l[1]), (b.e.n, -b.t.dick[0] - b.t.dick[1], 0.0)];
            // ---- along which of its three ways it reaches farthest past it
            let mut weit = (UEBER, 0usize);
            for (k, (r, lo, hi)) in an.iter().enumerate() {
                for p in &v {
                    let u = punkt(minus(p.p, b.e.o), *r);
                    let w = (lo - u).max(u - hi);
                    if w > weit.0 {
                        weit = (w, k);
                    }
                }
            }
            if tiefe > 6 || weit.0 <= UEBER {
                fertig.push((v, nr));
                continue;
            }
            let (r, lo, hi) = an[weit.1];
            for p in &mut v {
                p.q = [punkt(minus(p.p, b.e.o), r), 0.0];
            }
            const R: f32 = 400.0;
            let (lo, hi) = (lo - 0.4 * UEBER, hi + 0.4 * UEBER);
            let vorher = offen.len();
            for (a, e) in [(-R, lo), (lo, hi), (hi, R)] {
                kappen(&v, &[[a, -1.0], [e, -1.0], [e, 1.0], [a, 1.0]], &mut alt, &mut neu);
                if alt.len() > 2 {
                    offen.push((alt.clone(), tiefe + 1));
                }
            }
            // (all of it lies beyond: nothing is nearer than this sheet)
            if offen.len() < vorher + 2 {
                offen.truncate(vorher);
                fertig.push((v, nr));
            }
        }
        if fertig.len() < 2 || fertig.iter().all(|f| heil.get(f.1).copied().unwrap_or(true)) {
            continue;
        }
        m.3[i + 1] = m.3[i];
        m.3[i + 2] = m.3[i];
        for (v, _) in fertig {
            let o = m.0.len() as u32;
            for p in &v {
                m.0.push(p.p);
                m.1.push(p.n);
                m.2.push(p.uv);
            }
            m.3.extend((1..v.len() as u32 - 1).flat_map(|c| [o, o + c, o + c + 1]));
        }
    }
}

/// a building's near meshes (as `haus` makes them, not turned nor put together yet) without what is gone
pub fn schneiden(bl: &Blaetter, teile: Vec<(Stoff, Netz)>, koerper: &[Koerper]) -> Ergebnis {
    let mut aus = Ergebnis::default();
    let w = bl.w;
    // ---- which bodies go: where most of what they stand on is gone
    let mut fort: Vec<bool> = Vec::with_capacity(koerper.len());
    for k in koerper {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for (n, (_, m)) in teile.iter().enumerate() {
            let (a, b) = (k.von.get(n).copied().unwrap_or(0), k.bis.get(n).copied().unwrap_or(0));
            for i in &m.3[a..b.max(a)] {
                for c in 0..3 {
                    (lo[c], hi[c]) = (lo[c].min(m.0[*i as usize][c]), hi[c].max(m.0[*i as usize][c]));
                }
            }
        }
        let mitte = [0, 1, 2].map(|c| 0.5 * (lo[c] + hi[c]));
        // (what stands on a roof: its foot)
        if k.hin[1] > 0.95 {
            hi[1] = hi[1].min(lo[1] + 0.5);
        }
        // (a chimney's head stands on its shaft, not on the roof)
        let schaft: Vec<&Blatt> = if k.hin[1] < 0.9 { Vec::new() } else {
            bl.v.iter().filter(|b| b.t.rolle == Rolle::Kamin && { let d = minus(mitte, b.e.o); let (x, z) = (punkt(d, b.e.u), punkt(d, b.e.n)); x > 0.0 && x < b.l[0] && z.abs() < 1.2 }).collect()
        };
        // (a beam under a floor: with that)
        let unter = if k.hin[1] > -0.95 || lo[0] > hi[0] { [0; 2] } else {
            // (its ends: the corner farthest from its middle, the one farthest from that)
            let ferne = |p: V| {
                let mut best = (0.0f32, p);
                for (n, (_, m)) in teile.iter().enumerate() {
                    let (a, b) = (k.von.get(n).copied().unwrap_or(0), k.bis.get(n).copied().unwrap_or(0));
                    for i in &m.3[a..b.max(a)] {
                        let d = minus(m.0[*i as usize], p);
                        if punkt(d, d) > best.0 {
                            best = (punkt(d, d), m.0[*i as usize]);
                        }
                    }
                }
                best.1
            };
            let e = ferne(mitte);
            bl.boden_ueber(ferne(e), e)
        };
        let weg = if k.brennt && bl.brand { true } else if unter != [0; 2] { unter[1] * 4 > unter[0] + unter[1] } else if !schaft.is_empty() {
            schaft.iter().any(|b| bl.schaft(b) < 0.0)
        } else { lo[0] <= hi[0] && bl.zu(mitte, k.hin).is_some_and(|n| {
            let b = &bl.v[n];
            let (mut a, mut e) = ([f32::MAX; 2], [f32::MIN; 2]);
            for c in 0..8 {
                let p = [if c & 1 == 0 { lo[0] } else { hi[0] }, if c & 2 == 0 { lo[1] } else { hi[1] }, if c & 4 == 0 { lo[2] } else { hi[2] }];
                let d = minus(p, b.e.o);
                let q = [punkt(d, b.e.u), punkt(d, b.e.v)];
                (a, e) = ([a[0].min(q[0]), a[1].min(q[1])], [e[0].max(q[0]), e[1].max(q[1])]);
            }
            // (its foot counts: a balcony's slab, not its rail)
            if b.e.n[1].abs() < 0.3 {
                e[1] = e[1].min(a[1] + 0.5);
            }
            let mut z = [0usize; 2];
            for j in 0..5 {
                for i in 0..5 {
                    z[usize::from(b.schale.haltlos(a[0] + (e[0] - a[0]) * (0.1 + 0.2 * i as f32), a[1] + (e[1] - a[1]) * (0.1 + 0.2 * j as f32)))] += 1;
                }
            }
            z[1] * 3 >= z[0] + z[1]
        }) };
        aus.koerper += usize::from(weg);
        fort.push(weg);
    }
    let (mut alt, mut neu) = (Vec::with_capacity(12), Vec::with_capacity(12));
    let mut ecken: Vec<P2> = Vec::with_capacity(8);
    let ganz = bl.v.iter().all(|b| b.schale.ganz && b.kern.ganz) || crate::flag("--ungeteilt");
    for (n, (stoff, mut m)) in teile.into_iter().enumerate() {
        if !ganz {
            aufteilen(bl, n, &mut m, koerper);
        }
        let mut raus: Netz = Netz::default();
        let mut index: Vec<u32> = Vec::with_capacity(m.3.len());
        let mut dazu: Netz = Netz::default();
        let zahl = m.0.len() as u32;
        let mut naechster = 0usize;
        for d in 0..m.3.len() / 3 {
            let i = 3 * d;
            // (they lie one after the other)
            while koerper.get(naechster).is_some_and(|k| k.bis.get(n).copied().unwrap_or(0) <= i) {
                naechster += 1;
            }
            if let Some(k) = koerper.get(naechster).filter(|k| k.von.get(n).copied().unwrap_or(0) <= i).map(|_| naechster) {
                if !fort[k] {
                    index.extend_from_slice(&m.3[i..i + 3]);
                }
                continue;
            }
            let e = [m.3[i] as usize, m.3[i + 1] as usize, m.3[i + 2] as usize];
            // (taken out: durchgang.rs)
            if e[0] == e[1] && e[1] == e[2] {
                continue;
            }
            let p = e.map(|k| m.0[k]);
            let mitte = [0, 1, 2].map(|c| (p[0][c] + p[1][c] + p[2][c]) / 3.0);
            let g = einheit(kreuz(minus(p[1], p[0]), minus(p[2], p[0])));
            // (the corners know which side is seen: the order of a face is only put right later)
            let en = m.1[e[0]];
            let g = if punkt(g, en) < 0.0 { g.map(|v| -v) } else { g };
            let Some(b) = bl.zu(mitte, g).map(|b| (b, &bl.v[b])) else {
                index.extend_from_slice(&m.3[i..i + 3]);
                continue;
            };
            let (nr, b) = b;
            // (a face across the sheet, the side of a window, a ledge's end: it belongs to the wall behind it)
            let ein = 0.025;
            let (gu, gv) = (punkt(g, b.e.u) * ein, punkt(g, b.e.v) * ein);
            let q = p.map(|p| { let d = minus(p, b.e.o); [punkt(d, b.e.u) - gu, punkt(d, b.e.v) - gv] });
            let z = p.map(|p| punkt(minus(p, b.e.o), b.e.n));
            let (lo, hi) = ([q[0][0].min(q[1][0]).min(q[2][0]), q[0][1].min(q[1][1]).min(q[2][1])], [q[0][0].max(q[1][0]).max(q[2][0]), q[0][1].max(q[1][1]).max(q[2][1])]);
            // ---- a door that swings: its leaf by itself
            if !bl.tueren.is_empty() {
                let v = super::tueren::trifft(&bl.tueren, nr, lo, hi, z);
                for s in &v {
                    let k = aus.tueren.iter().position(|q| q.tuer == s.tuer).unwrap_or_else(|| { aus.tueren.push(super::tueren::Bild { tuer: s.tuer, ..Default::default() }); aus.tueren.len() - 1 });
                    let t = &mut aus.tueren[k];
                    t.tief = t.tief.max(-z[0].min(z[1]).min(z[2]));
                    t.holz |= stoff != FENSTER && hi[0] - lo[0] > 0.25 && hi[1] - lo[1] > 0.8;
                    if bl.tuer_raus {
                        let drei: [Punkt; 3] = core::array::from_fn(|c| Punkt { p: p[c], n: m.1[e[c]], uv: m.2[e[c]], q: q[c] });
                        // (two leaves share one picture)
                        let x = [if v.len() > 1 { s.x[0] } else { s.x[0] - 1.0 }, if v.len() > 1 { s.x[1] } else { s.x[1] + 1.0 }];
                        kappen(&drei, &[[x[0], s.y[0] - 1.0], [x[1], s.y[0] - 1.0], [x[1], s.y[1] + 1.0], [x[0], s.y[1] + 1.0]], &mut alt, &mut neu);
                        if alt.len() > 2 {
                            let netz = match t.teile.iter().position(|q| q.0 == stoff) { Some(n) => &mut t.teile[n].1, None => { t.teile.push((stoff, Netz::default())); &mut t.teile.last_mut().unwrap().1 } };
                            let o = netz.0.len() as u32;
                            for p in &alt {
                                netz.0.push(p.p);
                                netz.1.push(p.n);
                                netz.2.push(p.uv);
                            }
                            for c in 1..alt.len() as u32 - 1 {
                                netz.3.extend([o, o + c, o + c + 1]);
                            }
                        }
                    }
                }
                if bl.tuer_raus && !v.is_empty() {
                    continue;
                }
            }
            // ---- a pane, a door's leaf: broken as a whole
            if bl.grob.is_none() && (stoff == FENSTER || stoff == TAFEL) {
                let r = b.kern.bereich([lo[0] + 0.02, lo[1] + 0.02], [hi[0] - 0.02, hi[1] - 0.02]);
                let (mut da, mut kaputt, mut stand, mut tuer, mut loch) = (0usize, 0usize, 0u8, false, 0usize);
                let alle = (r[3] - r[1]) * (r[2] - r[0]);
                for j in r[1]..r[3] {
                    for i in r[0]..r[2] {
                        let k = b.t.nr(i, j);
                        let was = w.a.fuell[k];
                        loch += usize::from(matches!(was, Fuell::Scheibe | Fuell::Tuer | Fuell::Tor));
                        if matches!(was, Fuell::Scheibe | Fuell::Tuer | Fuell::Tor) || stoff == FENSTER {
                            da += 1;
                            kaputt += usize::from(w.stand[k] >= if was == Fuell::Scheibe { SCHALE } else { RISS });
                            stand = stand.max(w.stand[k]);
                            tuer |= matches!(was, Fuell::Tuer | Fuell::Tor);
                        }
                    }
                }
                if da > 0 && 3 * kaputt >= da {
                    let h = Hoehle { blatt: nr, x: [lo[0], hi[0]], y: [lo[1], hi[1]], tief: -z[0].min(z[1]).min(z[2]), stand, tuer };
                    // (a board, a sign, an awning before the wall is no window: it is gone)
                    let fenster = 2 * loch >= alle && h.x[0] > -0.1 && h.x[1] < b.l[0] + 0.1 && z.iter().all(|z| *z < 0.03) && punkt(g, b.e.n) > 0.7;
                    // (two triangles are one window)
                    if fenster && h.x[1] - h.x[0] > 0.2 && h.y[1] - h.y[0] > 0.2 && !aus.hoehlen.iter().any(|a| a.blatt == nr && (a.x[0] - h.x[0]).abs() + (a.x[1] - h.x[1]).abs() + (a.y[0] - h.y[0]).abs() + (a.y[1] - h.y[1]).abs() < 0.1) {
                        aus.hoehlen.push(h);
                    }
                    continue;
                }
            }
            // ---- which line cuts it: plaster, tiles, what is thin on them where the outer layer is off, the rest where the core is
            let haut = match b.t.rolle {
                Rolle::Aussen => stoff != BALKEN && stoff != FENSTER && z.iter().all(|z| *z > -0.02 && *z < 0.21),
                _ => b.t.rolle == Rolle::Dach,
            };
            let r = if haut || stoff == SPUREN { &b.schale } else { &b.kern };
            if r.ganz {
                index.extend_from_slice(&m.3[i..i + 3]);
                continue;
            }
            let k = r.bereich(lo, hi);
            let (mut still, mut da) = (true, false);
            for j in k[1]..k[3] {
                for i in k[0]..k[2] {
                    still &= r.still[j * r.nu + i];
                    da |= r.feld[j * r.nu + i] != Feld::Weg;
                }
            }
            if still {
                index.extend_from_slice(&m.3[i..i + 3]);
                continue;
            }
            let drei: [Punkt; 3] = core::array::from_fn(|c| Punkt { p: p[c], n: m.1[e[c]], uv: m.2[e[c]], q: q[c] });
            let hin = |v: &[Punkt], raus: &mut Netz| {
                if v.len() < 3 {
                    return;
                }
                let o = zahl + raus.0.len() as u32;
                for p in v {
                    raus.0.push(p.p);
                    raus.1.push(p.n);
                    raus.2.push(p.uv);
                }
                for c in 1..v.len() as u32 - 1 {
                    raus.3.extend([o, o + c, o + c + 1]);
                }
            };
            let _ = da;
            // ---- the rectangles far from the hole, the tiles about it, what their neighbours leave in those that are gone
            let auf = |i: usize, j: usize, e: usize, f: usize| -> [f32; 4] {
                [if i == 0 { -RAND } else { r.x[i] }, if j == 0 { -RAND } else { r.y[j] }, if e == r.nu { r.x[e] + RAND } else { r.x[e] }, if f == r.nv { r.y[f] + RAND } else { r.y[f] }]
            };
            for s in &r.ruhig {
                if s[0] >= k[2] || s[2] <= k[0] || s[1] >= k[3] || s[3] <= k[1] {
                    continue;
                }
                let a = auf(s[0], s[1], s[2], s[3]);
                kappen(&drei, &[[a[0], a[1]], [a[2], a[1]], [a[2], a[3]], [a[0], a[3]]], &mut alt, &mut neu);
                hin(&alt, &mut dazu);
            }
            for j in k[1]..k[3] {
                for i in k[0]..k[2] {
                    if r.still[j * r.nu + i] {
                        continue;
                    }
                    if r.haltlos[j * r.nu + i] {
                        continue;
                    }
                    if r.feld[j * r.nu + i] == Feld::Weg {
                        r.zwickel(i, j, |d| {
                            kappen(&drei, &d, &mut alt, &mut neu);
                            hin(&alt, &mut dazu);
                        });
                        continue;
                    }
                    r.stueck(i, j, &mut ecken);
                    kappen(&drei, &ecken, &mut alt, &mut neu);
                    hin(&alt, &mut dazu);
                    // (beyond the sheet's own edge)
                    let (a, b, c, d) = (r.knoten(i as i32, j as i32), r.knoten(i as i32 + 1, j as i32), r.knoten(i as i32 + 1, j as i32 + 1), r.knoten(i as i32, j as i32 + 1));
                    let (li, re, un, ob) = (i == 0, i + 1 == r.nu, j == 0, j + 1 == r.nv);
                    let mut rand = |v: [P2; 4]| {
                        kappen(&drei, &v, &mut alt, &mut neu);
                        hin(&alt, &mut dazu);
                    };
                    let (l0, l1) = (-RAND, r.x[r.nu] + RAND);
                    let (u0, u1) = (-RAND, r.y[r.nv] + RAND);
                    if li { rand([[l0, a[1]], a, d, [l0, d[1]]]); }
                    if re { rand([b, [l1, b[1]], [l1, c[1]], c]); }
                    if un { rand([[a[0], u0], [b[0], u0], b, a]); }
                    if ob { rand([d, c, [c[0], u1], [d[0], u1]]); }
                    for (da, x, y) in [(li && un, [l0, a[0]], [u0, a[1]]), (re && un, [b[0], l1], [u0, b[1]]), (re && ob, [c[0], l1], [c[1], u1]), (li && ob, [l0, d[0]], [d[1], u1])] {
                        if da {
                            rand([[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]]);
                        }
                    }
                }
            }
        }
        // ---- the corners that are still wanted
        let heil = index.len() == m.3.len() && dazu.0.is_empty();
        if heil {
            aus.teile.push((stoff, m));
            continue;
        }
        let mut nummer = alloc::vec![u32::MAX; m.0.len()];
        for i in &mut index {
            let k = *i as usize;
            if nummer[k] == u32::MAX {
                nummer[k] = raus.0.len() as u32;
                raus.0.push(m.0[k]);
                raus.1.push(m.1[k]);
                raus.2.push(m.2[k]);
            }
            *i = nummer[k];
        }
        let o = raus.0.len() as u32;
        raus.0.append(&mut dazu.0);
        raus.1.append(&mut dazu.1);
        raus.2.append(&mut dazu.2);
        raus.3 = index;
        raus.3.extend(dazu.3.iter().map(|i| i - zahl + o));
        if !raus.3.is_empty() {
            aus.teile.push((stoff, raus));
        }
    }
    aus
}

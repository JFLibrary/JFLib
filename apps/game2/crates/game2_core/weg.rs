// weg -- a line on the ground by its length: the tram's rails, the lanes of the roads, the ways through a junction
// (content/fahrzeuge/linie.jfs, netz.jfs).  Points [x, z] as in the plan (x east, z south), the place and the direction at a length,
// the nearest place to a point.  Only + - * / and the square root of lib/physics: the same bits on every target.

use alloc::vec::Vec;

use physics::math::{atan2, sqrt};

use crate::daten::Wert;

/// a line of at least two points and the length up to each of them
#[derive(Clone, Debug, PartialEq)]
pub struct Weg {
    pub p: Vec<[f64; 2]>,
    pub s: Vec<f64>,
}

/// the nearest place of a line to a point
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nah {
    /// how far the point is from the line
    pub abstand: f64,
    /// the length up to that place
    pub s: f64,
    /// how far the point lies to the right of the line's direction there (negative: to the left)
    pub rechts: f64,
}

impl Weg {
    /// None: fewer than two points, or two of them in one place
    pub fn neu(p: Vec<[f64; 2]>) -> Option<Weg> {
        if p.len() < 2 {
            return None;
        }
        let mut s = Vec::with_capacity(p.len());
        let mut l = 0.0;
        s.push(0.0);
        for w in p.windows(2) {
            let (dx, dz) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let d = sqrt(dx * dx + dz * dz);
            if !(d > 1e-6) {
                return None;
            }
            l += d;
            s.push(l);
        }
        Some(Weg { p, s })
    }

    /// from a data file's list of points
    pub fn aus(w: &Wert) -> Option<Weg> {
        let l = w.liste()?;
        let mut p = Vec::with_capacity(l.len());
        for q in l {
            p.push(q.zahlen::<2>()?);
        }
        Weg::neu(p)
    }

    pub fn laenge(&self) -> f64 {
        self.s[self.s.len() - 1]
    }

    /// the piece a length lies on (the first or last one beyond the ends)
    fn stueck(&self, s: f64) -> usize {
        let (mut a, mut b) = (0, self.s.len() - 1);
        while b - a > 1 {
            let m = (a + b) / 2;
            if self.s[m] <= s {
                a = m;
            } else {
                b = m;
            }
        }
        a
    }

    /// the place at a length and the direction there [dx, dz]; beyond the ends straight on
    pub fn bei(&self, s: f64) -> ([f64; 2], [f64; 2]) {
        let k = self.stueck(s);
        let (a, b) = (self.p[k], self.p[k + 1]);
        let l = self.s[k + 1] - self.s[k];
        let d = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
        let t = s - self.s[k];
        ([a[0] + d[0] * t, a[1] + d[1] * t], d)
    }

    /// the nearest place between two lengths
    pub fn naechster_in(&self, q: [f64; 2], von: f64, bis: f64) -> Nah {
        let (k0, k1) = (self.stueck(von), self.stueck(bis));
        let mut best = Nah { abstand: f64::INFINITY, s: von, rechts: 0.0 };
        let mut quad = f64::INFINITY;
        for k in k0..=k1 {
            let (a, b) = (self.p[k], self.p[k + 1]);
            let l = self.s[k + 1] - self.s[k];
            let d = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
            let v = [q[0] - a[0], q[1] - a[1]];
            let lo = if von > self.s[k] { von - self.s[k] } else { 0.0 };
            let hi = if bis < self.s[k + 1] { bis - self.s[k] } else { l };
            let t = (v[0] * d[0] + v[1] * d[1]).max(lo).min(hi);
            let e = [v[0] - d[0] * t, v[1] - d[1] * t];
            let w = e[0] * e[0] + e[1] * e[1];
            if w < quad {
                quad = w;
                // (right of [dx, dz] is [-dz, dx]: x east, z south)
                best = Nah { abstand: 0.0, s: self.s[k] + t, rechts: v[1] * d[0] - v[0] * d[1] };
            }
        }
        best.abstand = sqrt(quad);
        best
    }

    pub fn naechster(&self, q: [f64; 2]) -> Nah {
        self.naechster_in(q, 0.0, self.laenge())
    }

    /// something with two axles `radstand` apart, its middle at s: the middle between them and the yaw of its front (lib/game's
    /// convention: -Z at 0); both axles lie on the line, so it takes its corners as a car on rails does
    pub fn achsen(&self, s: f64, radstand: f64) -> ([f64; 2], f64) {
        let h = 0.5 * radstand;
        let (v, _) = self.bei(s + h);
        let (r, _) = self.bei(s - h);
        ([0.5 * (v[0] + r[0]), 0.5 * (v[1] + r[1])], atan2(-(v[0] - r[0]), -(v[1] - r[1])))
    }
}

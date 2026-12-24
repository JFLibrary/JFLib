//! What a bridge is built of, in one place for those who draw it and those who drive on it: how thick its deck is, where its piers stand, what
//! lies in the river where it was blown up; all of it as blocks (`koerper`).  A tunnel's walls and roof (`tunnel_koerper`), and where one is inside
//! of one (`Landstrich::im_tunnel`).

use crate::math::{atan2, sqrt};
use crate::noise::{hash2, rand01, sin_cos};
use crate::typen::{Bruecke, Brueckenart, Klasse, Tunnel, P};
use crate::Landstrich;
use alloc::vec;
use alloc::vec::Vec;

/// how thick a deck is; the walls or rails along its sides: how thick, how high over the way (m; a railway's bridge has none)
pub const DECK: f32 = 0.9;
pub const BRUESTUNG: [f32; 2] = [0.32, 0.95];
/// so far from a bridge's end its walls and rails come up to their height (m)
pub const BRUST_AUF: f32 = 3.0;

impl Bruecke {
    /// how high they are there (share of their height; `seite`: 0 its right one, 1 its left): low at both ends, so that nobody runs against an end that
    /// stands beside the road, none where another way joins it
    pub fn brust(&self, s: f32, lang: f32, seite: usize) -> f32 {
        let h = if lang < 4.0 * BRUST_AUF { 1.0 } else { 0.22 + 0.78 * (s.min(lang - s) / BRUST_AUF).clamp(0.0, 1.0) };
        self.offen[seite].iter().fold(h, |h, o| h.min(((o[0] - s).max(s - o[1]) / OFFEN_AB).clamp(0.0, 1.0)))
    }

    /// where their height bends (m along it)
    pub fn brustknicke(&self, lang: f32) -> Vec<f32> {
        let mut v = if lang < 4.0 * BRUST_AUF { Vec::new() } else { vec![BRUST_AUF, lang - BRUST_AUF] };
        v.extend(self.offen.iter().flatten().flat_map(|o| [o[0] - OFFEN_AB, o[0], o[1], o[1] + OFFEN_AB]).filter(|&s| s > 0.0 && s < lang));
        v
    }
}

/// so long they take to come up beside a gap
const OFFEN_AB: f32 = 0.6;

/// a tunnel: how high its roof is over its floor (roads, railways), how thick its walls and roof are (m)
pub const TUNNELHOCH: [f32; 2] = [5.6, 6.4];
pub const TUNNELWAND: f32 = 1.3;

/// what a block belongs to
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Teil {
    /// what carries: its upper face is the way's surface
    Fahrbahn,
    /// a wall, a rail along the way
    Bruestung,
    Pfeiler,
    /// where the bridge begins and ends: its bearing and what holds the bank
    Widerlager,
    /// a pylon, a truss, an arch over the way: what one can drive against
    Tragwerk,
    /// what fell down
    Truemmer,
    /// a tunnel's walls, its roof
    Wand,
    Decke,
}

/// a block: its middle (the region's coordinates; y up), the ways its edges run (units, square to each other), half its lengths along them
#[derive(Clone, Copy, Debug)]
pub struct Kasten {
    pub was: Teil,
    pub mitte: [f32; 3],
    /// along the bridge (up or down with it), up, across it
    pub achsen: [[f32; 3]; 3],
    pub halb: [f32; 3],
}

/// a pier: how far along the bridge, where, from its foot (in the ground) to the deck's under side, half as thick along the bridge, half as
/// wide across it at its top and at its foot
#[derive(Clone, Copy, Debug)]
pub struct Stuetze {
    pub s: f32,
    pub ort: P,
    /// the bridge's way there
    pub hin: P,
    pub unten: f32,
    pub oben: f32,
    pub halb: [f32; 2],
    pub fuss: [f32; 2],
    /// it carries what stands on the deck: a pylon
    pub pylon: bool,
}

/// a slab that fell into the river: its middle, where its upper face looks, its way along the bridge, half its lengths
#[derive(Clone, Copy, Debug)]
pub struct Scholle {
    pub mitte: [f32; 3],
    pub achsen: [[f32; 3]; 3],
    pub halb: [f32; 3],
}

fn kreuz(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// axes from a way along (not steep) and a roll about it (radians)
fn achsen(hin: [f32; 3], roll: f32) -> [[f32; 3]; 3] {
    let l = sqrt(hin[0] * hin[0] + hin[1] * hin[1] + hin[2] * hin[2]).max(1e-6);
    let u = hin.map(|v| v / l);
    // (across: level, to the right of the way)
    let q = { let m = sqrt(u[0] * u[0] + u[2] * u[2]).max(1e-6); [-u[2] / m, 0.0, u[0] / m] };
    let o = kreuz(q, u);
    let (s, c) = sin_cos(roll);
    [u, core::array::from_fn(|i| o[i] * c + q[i] * s), core::array::from_fn(|i| q[i] * c - o[i] * s)]
}

impl Bruecke {
    /// a place `s` m along its deck: where, how high, which way
    pub fn an(&self, s: f32) -> (P, f32, P) {
        let mut w = 0.0;
        let n = self.linie.len();
        for i in 1..n {
            let (a, b) = (self.linie[i - 1], self.linie[i]);
            let d = (b.0 .0 - a.0 .0, b.0 .1 - a.0 .1);
            let l = sqrt(d.0 * d.0 + d.1 * d.1).max(1e-4);
            if w + l >= s || i == n - 1 {
                let t = ((s - w) / l).clamp(0.0, 1.0);
                return ((a.0 .0 + d.0 * t, a.0 .1 + d.1 * t), a.1 + (b.1 - a.1) * t, (d.0 / l, d.1 / l));
            }
            w += l;
        }
        (self.linie[0].0, self.linie[0].1, (1.0, 0.0))
    }

    /// what is under its deck: girders reach so far below the way (m)
    pub fn bauhoehe(&self) -> f32 {
        match self.art {
            Brueckenart::Platte | Brueckenart::Durchlass => DECK,
            Brueckenart::Holz => 0.8,
            Brueckenart::Steinbogen => DECK,
            Brueckenart::Balken => if self.klasse == Klasse::Autobahn { 2.3 } else { 1.7 },
            Brueckenart::Fachwerk => 1.5,
            Brueckenart::Stahlbogen => 1.6,
            Brueckenart::Schraegseil => 1.9,
        }
    }

    /// half as thick as a pier so high is along the way
    fn schaft(&self, h: f32) -> f32 {
        match self.art {
            Brueckenart::Steinbogen => 0.95 + 0.012 * h,
            Brueckenart::Holz => 0.22,
            Brueckenart::Schraegseil => 1.7,
            Brueckenart::Stahlbogen => 1.6,
            Brueckenart::Fachwerk => 1.0,
            _ => 0.62 + 0.011 * h,
        }
    }

    /// the same at its foot (a high one is broader there)
    pub(crate) fn fuss(&self, h: f32) -> f32 {
        self.schaft(h) + 0.017 * (h - 14.0).max(0.0)
    }

    /// its piers as they are built (`grund`: the ground at a place): over a deep valley fewer and slender ones; none where the river has swept
    /// the bank away before a bridge that was blown up
    pub fn stuetzen(&self, grund: &dyn Fn(f32, f32) -> f32) -> Vec<Stuetze> {
        let mut v = Vec::new();
        let hoch = self.pfeiler.iter().map(|&s| { let (p, y, _) = self.an(s); y - grund(p.0, p.1) }).fold(0.0, f32::max);
        // (stone needs every one of them; cables and arches have few already)
        let jede = if matches!(self.art, Brueckenart::Balken) && self.luecke.is_none() { if hoch > 52.0 { 3 } else if hoch > 20.0 { 2 } else { 1 } } else { 1 };
        let zahl = self.pfeiler.len();
        for (i, &s) in self.pfeiler.iter().enumerate() {
            // (counted from its middle, so that both banks look alike)
            if jede > 1 && (i as i32 - zahl as i32 / 2).rem_euclid(jede) != 0 {
                continue;
            }
            if self.luecke.is_some_and(|l| s > l[0] - 0.5 && s < l[1] + 0.5) {
                continue;
            }
            let (ort, y, hin) = self.an(s);
            let unten = grund(ort.0, ort.1) - 1.0;
            let oben = y - self.bauhoehe();
            let h = oben - unten;
            if h < 1.3 {
                continue;
            }
            let pylon = self.art == Brueckenart::Schraegseil;
            let quer = match self.art {
                Brueckenart::Steinbogen => self.halb,
                Brueckenart::Holz => 0.86 * self.halb,
                Brueckenart::Schraegseil => self.halb + 1.0,
                Brueckenart::Stahlbogen => self.halb + 0.7,
                Brueckenart::Fachwerk => self.halb + 0.3,
                _ => 0.72 * self.halb,
            };
            let halb = [self.schaft(h), quer];
            let mehr = self.fuss(h) - halb[0];
            v.push(Stuetze { s, ort, hin, unten, oben, halb, fuss: [halb[0] + mehr, halb[1] + 0.6 * mehr], pylon });
        }
        v
    }

    /// what lies in the gap of one that was blown up: two halves of the span, each with one end on the bed, and lumps of it
    pub fn schollen(&self, grund: &dyn Fn(f32, f32) -> f32) -> Vec<Scholle> {
        let mut v = Vec::new();
        let Some([a, b]) = self.luecke else { return v };
        let l = b - a;
        let salz = hash2((self.linie[0].0 .0 * 4.0) as i32, (self.linie[0].0 .1 * 4.0) as i32, 0x57);
        let w = |n: i32| rand01(n, 0, salz);
        // ---- where it broke
        let m = a + l * (0.38 + 0.24 * w(1));
        for (e, von, bis) in [(0, a, m), (1, b, m)] {
            let lang = (bis - von).abs() - 0.5;
            if lang < 1.2 {
                continue;
            }
            let vor = if bis > von { 1.0 } else { -1.0 };
            let (p0, y0, _) = self.an(von + vor * 0.6);
            let (p1, _, _) = self.an(bis - vor * 0.3);
            let bett = grund(p1.0, p1.1);
            // (its broken end lies on the bed; the other one slid down along what still stands)
            let oben = (y0 - 0.6 - 1.7 * w(2 + e)).max(grund(p0.0, p0.1) + 0.5);
            let unten = bett + 0.25;
            // (never steeper than it can lie)
            let d = (p1.0 - p0.0, p1.1 - p0.1);
            let eben = sqrt(d.0 * d.0 + d.1 * d.1).max(0.5);
            let oben = oben.min(unten + 0.85 * eben);
            let hin = [d.0 / eben, (unten - oben) / eben, d.1 / eben];
            let x = achsen(hin, (w(4 + e) - 0.5) * 0.34);
            v.push(Scholle { mitte: [0.5 * (p0.0 + p1.0), 0.5 * (oben + unten) - 0.5 * DECK, 0.5 * (p0.1 + p1.1)], achsen: x, halb: [0.5 * lang * sqrt(1.0 + hin[1] * hin[1]), 0.5 * DECK, self.halb * (0.93 + 0.05 * w(6 + e))] });
        }
        // ---- lumps
        for n in 0..(5 + (l * 0.35) as i32).min(12) {
            let s = a + l * (0.06 + 0.88 * w(20 + 5 * n));
            let (p, _, hin) = self.an(s);
            let ab = (w(21 + 5 * n) - 0.5) * 2.5 * self.halb;
            let q = (p.0 - hin.1 * ab, p.1 + hin.0 * ab);
            let g = 0.35 + 0.75 * w(22 + 5 * n) * w(23 + 5 * n);
            let dreh = w(24 + 5 * n) * core::f32::consts::TAU;
            let (si, co) = sin_cos(dreh);
            v.push(Scholle { mitte: [q.0, grund(q.0, q.1) + 0.45 * g, q.1], achsen: achsen([co, 0.5 * (w(40 + n) - 0.5), si], 0.9 * (w(60 + n) - 0.5)), halb: [g * (0.8 + 0.7 * w(80 + n)), 0.55 * g, g] });
        }
        v
    }

    /// all of it that is solid: the deck without its gap, the walls along it, piers, bearings, trusses and pylons, what fell down
    pub fn koerper(&self, grund: &dyn Fn(f32, f32) -> f32) -> Vec<Kasten> {
        let mut v = Vec::new();
        let n = self.linie.len();
        let lang = self.lang();
        // ---- the deck and its walls, piece by piece
        let mut w = 0.0;
        for i in 1..n {
            let (a, b) = (self.linie[i - 1], self.linie[i]);
            let d = (b.0 .0 - a.0 .0, b.0 .1 - a.0 .1);
            let l = sqrt(d.0 * d.0 + d.1 * d.1);
            if l < 0.02 {
                continue;
            }
            let mut teil = |s0: f32, s1: f32| {
                if s1 - s0 < 0.05 {
                    return;
                }
                let (t0, t1) = ((s0 - w) / l, (s1 - w) / l);
                let m = 0.5 * (t0 + t1);
                let x = achsen([d.0 / l, (b.1 - a.1) / l, d.1 / l], 0.0);
                let oben = [a.0 .0 + d.0 * m, a.1 + (b.1 - a.1) * m, a.0 .1 + d.1 * m];
                let k = 0.5 * (s1 - s0) * sqrt(1.0 + (b.1 - a.1) * (b.1 - a.1) / (l * l)) + 0.02;
                let ab = |hoch: f32, quer: f32| core::array::from_fn(|i| oben[i] + x[1][i] * hoch + x[2][i] * quer);
                v.push(Kasten { was: Teil::Fahrbahn, mitte: ab(-0.5 * DECK, 0.0), achsen: x, halb: [k, 0.5 * DECK, self.halb] });
                if self.klasse != Klasse::Bahn {
                    for z in [-1.0, 1.0] {
                        v.push(Kasten { was: Teil::Bruestung, mitte: ab(0.5 * BRUESTUNG[1] - 0.15, z * (self.halb - 0.5 * BRUESTUNG[0])), achsen: x, halb: [k, 0.5 * BRUESTUNG[1] + 0.15, 0.5 * BRUESTUNG[0]] });
                    }
                }
            };
            match self.luecke {
                Some([g0, g1]) => {
                    teil(w, g0.min(w + l));
                    teil(g1.max(w), w + l);
                }
                None => teil(w, w + l),
            }
            w += l;
        }
        // ---- piers, what stands on them
        let eben = |hin: P| achsen([hin.0, 0.0, hin.1], 0.0);
        let stuetzen = self.stuetzen(grund);
        for t in &stuetzen {
            let h = 0.5 * (t.oben - t.unten);
            v.push(Kasten { was: Teil::Pfeiler, mitte: [t.ort.0, t.unten + h, t.ort.1], achsen: eben(t.hin), halb: [0.5 * (t.halb[0] + t.fuss[0]), h, 0.5 * (t.halb[1] + t.fuss[1])] });
            if t.pylon {
                let hoch = self.pylonhoehe();
                for z in [-1.0, 1.0] {
                    let q = self.halb + 0.55;
                    let y = t.oben + self.bauhoehe();
                    v.push(Kasten { was: Teil::Tragwerk, mitte: [t.ort.0 - t.hin.1 * q * z, y + 0.5 * hoch, t.ort.1 + t.hin.0 * q * z], achsen: eben(t.hin), halb: [0.9, 0.5 * hoch, 0.5] });
                }
            }
        }
        // ---- a truss, an arch: walls beside the way
        if let Some(h) = self.seitenhoehe() {
            for (s0, s1) in self.felder() {
                if self.luecke.is_some_and(|g| s0 < g[1] - 1.0 && s1 > g[0] + 1.0) {
                    continue;
                }
                let ((p, y0, _), (q, y1, _)) = (self.an(s0), self.an(s1));
                let d = [q.0 - p.0, y1 - y0, q.1 - p.1];
                let l = sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).max(0.1);
                let x = achsen(d, 0.0);
                for z in [-1.0, 1.0] {
                    let m = core::array::from_fn(|i| [p.0, y0, p.1][i] + 0.5 * d[i] + x[1][i] * 0.5 * h + x[2][i] * z * (self.halb + 0.32));
                    v.push(Kasten { was: Teil::Tragwerk, mitte: m, achsen: x, halb: [0.5 * l, 0.5 * h, 0.28] });
                }
            }
        }
        // ---- its bearings on both banks
        for (s, z) in [(0.0, 1.0), (lang, -1.0)] {
            let (p, y, hin) = self.an(s);
            let m = (p.0 - hin.0 * z * 0.9, p.1 - hin.1 * z * 0.9);
            let unten = grund(p.0 + hin.0 * z * 1.5, p.1 + hin.1 * z * 1.5).min(y - 1.4) - 0.8;
            let oben = y - 0.02;
            v.push(Kasten { was: Teil::Widerlager, mitte: [m.0, 0.5 * (oben + unten), m.1], achsen: eben(hin), halb: [0.9, 0.5 * (oben - unten), self.halb + 0.15] });
        }
        v.extend(self.schollen(grund).into_iter().map(|s| Kasten { was: Teil::Truemmer, mitte: s.mitte, achsen: s.achsen, halb: s.halb }));
        v
    }

    /// its spans: from where to where a truss, an arch goes
    pub fn felder(&self) -> Vec<(f32, f32)> {
        let l = self.lang();
        let mut v = Vec::with_capacity(self.pfeiler.len() + 1);
        let mut a = 0.0;
        for &s in self.pfeiler.iter().chain(&[l]) {
            v.push((a, s));
            a = s;
        }
        v
    }

    /// how high what stands beside the way is, where one can drive against it (None: nothing but its walls)
    pub fn seitenhoehe(&self) -> Option<f32> {
        match self.art {
            Brueckenart::Fachwerk => Some(self.fachwerkhoehe()),
            Brueckenart::Stahlbogen => Some(1.3),
            _ => None,
        }
    }

    /// a truss: low and open for short spans, else so high that it closes over the way
    pub fn fachwerkhoehe(&self) -> f32 {
        let feld = self.felder().iter().map(|f| f.1 - f.0).fold(0.0, f32::max);
        if self.klasse == Klasse::Bahn { if feld < 20.0 { 2.4 } else { 7.4 } } else if feld < 24.0 { 2.2 } else if feld < 34.0 { 3.0 } else { 6.6 }
    }

    pub fn pylonhoehe(&self) -> f32 {
        let feld = self.felder().iter().map(|f| f.1 - f.0).fold(0.0, f32::max);
        (0.42 * feld).clamp(14.0, 46.0)
    }
}

impl Tunnel {
    pub fn hoch(&self) -> f32 {
        TUNNELHOCH[usize::from(self.klasse == Klasse::Bahn)]
    }

    /// vaulted: a railway's, a mountain road's; a motorway's and the newer main roads' are square
    pub fn gewoelbt(&self) -> bool {
        match self.klasse {
            Klasse::Autobahn => false,
            Klasse::Haupt => (self.linie[0].0 .0 as i64) % 3 != 0,
            _ => true,
        }
    }

    /// where its walls end and its vault begins (over its floor)
    pub fn kaempfer(&self) -> f32 {
        if self.gewoelbt() { self.hoch() - (0.62 * self.halb).min(2.4) } else { self.hoch() }
    }

    /// is a place at a height in its hollow, at least `rand` m from its walls and its roof (< 0: or so far beside them)
    pub fn drin(&self, p: P, y: f32, rand: f32) -> bool {
        let b = self.halb - rand;
        b > 0.0 && self.linie.windows(2).any(|w| {
            let (a, c) = (w[0].0, w[1].0);
            let q = crate::lot(p.0, p.1, a.0, a.1, c.0, c.1);
            let h = y - (w[0].1 + (w[1].1 - w[0].1) * q[1]);
            q[0] < b * b && h > -0.6 && h < { let k = self.kaempfer(); k + (self.hoch() - k) * sqrt((1.0 - q[0] / (b * b)).max(0.0)) } - rand
        })
    }

    /// its walls, its roof, its floor as blocks (the hollow is `2 halb` wide and `hoch()` high)
    pub fn koerper(&self) -> Vec<Kasten> {
        let mut v = Vec::new();
        let (h, b) = (self.hoch(), self.halb);
        for t in self.linie.windows(2) {
            let (a, e) = (t[0], t[1]);
            let d = [e.0 .0 - a.0 .0, e.1 - a.1, e.0 .1 - a.0 .1];
            let l = sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
            if l < 0.05 {
                continue;
            }
            let x = achsen(d, 0.0);
            let m = |hoch: f32, quer: f32| core::array::from_fn(|i| [a.0 .0, a.1, a.0 .1][i] + 0.5 * d[i] + x[1][i] * hoch + x[2][i] * quer);
            let k = 0.5 * l + 0.05;
            v.push(Kasten { was: Teil::Fahrbahn, mitte: m(-0.5 * TUNNELWAND, 0.0), achsen: x, halb: [k, 0.5 * TUNNELWAND, b + TUNNELWAND] });
            v.push(Kasten { was: Teil::Decke, mitte: m(h + 0.5 * TUNNELWAND, 0.0), achsen: x, halb: [k, 0.5 * TUNNELWAND, b + TUNNELWAND] });
            for z in [-1.0, 1.0] {
                v.push(Kasten { was: Teil::Wand, mitte: m(0.5 * h, z * (b + 0.5 * TUNNELWAND)), achsen: x, halb: [k, 0.5 * h, 0.5 * TUNNELWAND] });
            }
        }
        v
    }
}

impl crate::typen::Rampe {
    /// its blocks on the ground at a height: the level part, the slopes (their upper faces are what one drives on).  `o`: its place's middle
    pub fn koerper(&self, o: P, grund: f32) -> Vec<Kasten> {
        let (x, z) = (o.0 + self.x, o.1 + self.z);
        let r = [self.hin.0, 0.0, self.hin.1];
        let mut v = Vec::new();
        let tief = 0.8;
        let h = 0.5 * (self.hoch + tief);
        v.push(Kasten { was: Teil::Fahrbahn, mitte: [x, grund + self.hoch - h, z], achsen: achsen(r, 0.0), halb: [0.5 * self.lang, h, 0.5 * self.breit] });
        for (l, s) in [(self.auf[0], -1.0), (self.auf[1], 1.0)] {
            if l < 0.5 {
                continue;
            }
            // (its upper face from the platform's edge down to the ground)
            let a = [x + r[0] * s * 0.5 * self.lang, grund + self.hoch, z + r[2] * s * 0.5 * self.lang];
            let d = [r[0] * s * l, -self.hoch - 0.02, r[2] * s * l];
            let e = sqrt(l * l + (self.hoch + 0.02) * (self.hoch + 0.02));
            let k = achsen(d, 0.0);
            let dick = 0.5;
            v.push(Kasten { was: Teil::Fahrbahn, mitte: core::array::from_fn(|i| a[i] + 0.5 * d[i] - k[1][i] * dick), achsen: k, halb: [0.5 * e, dick, 0.5 * self.breit] });
        }
        v
    }
}

impl Landstrich {
    /// the solid parts of a bridge (typen::Bruecke of Netz::bruecken, or one made of a place's Ortsbruecke) on this land's ground
    pub fn bruecke_koerper(&self, b: &Bruecke) -> Vec<Kasten> {
        let mut v = b.koerper(&|x, z| self.hoehe(x, z));
        // (no wall where another road comes in from the side)
        v.retain(|k| {
            k.was != Teil::Bruestung || ![-0.9f32, 0.0, 0.9].iter().any(|s| {
                let p: [f32; 3] = core::array::from_fn(|i| k.mitte[i] + k.achsen[0][i] * k.halb[0] * s);
                self.netz.korb.an(p[0], p[2]).iter().any(|&t| {
                    let t = &self.netz.stuecke[t as usize];
                    let q = crate::lot(p[0], p[2], t.a.0, t.a.1, t.b.0, t.b.1);
                    // (its own road ends short of its walls)
                    t.klasse.strasse() && !t.tunnel && sqrt(q[0]) < t.halb + 0.3 && (t.y[0] + (t.y[1] - t.y[0]) * q[1] - p[1]).abs() < 1.3
                })
            })
        });
        v
    }

    /// is a place inside a tunnel (seen from above): the height of its floor, how far the nearer wall is, the tunnel's number in Netz::tunnel.
    /// Whoever asks knows its own height: the hill lies over it (`hoehe` is the hill's)
    pub fn im_tunnel(&self, x: f32, z: f32) -> Option<(f32, f32, u32)> {
        let mut best: Option<(f32, f32, u32)> = None;
        for &n in self.netz.korb.an(x, z) {
            let t = &self.netz.stuecke[n as usize];
            if !t.tunnel {
                continue;
            }
            let q = crate::lot(x, z, t.a.0, t.a.1, t.b.0, t.b.1);
            let d = t.halb + 0.9 - sqrt(q[0]);
            if d > 0.0 && best.is_none_or(|b| d > b.1) {
                best = Some((t.y[0] + (t.y[1] - t.y[0]) * q[1], d, t.strasse));
            }
        }
        // (the tunnel of that road that goes through here)
        let (y, d, wer) = best?;
        self.netz.tunnel.iter().position(|t| t.strasse == wer && t.linie.windows(2).any(|w| crate::lot(x, z, w[0].0 .0, w[0].0 .1, w[1].0 .0, w[1].0 .1)[0] < t.halb * t.halb)).map(|n| (y, d, n as u32))
    }
}

/// so far a street of a place lies over the ground between the houses (m; the picture draws it there, wheels roll there)
pub const GASSENHUB: f32 = 0.08;

/// the ground at a bridge's head; where streets meet over the water: as high as the banks round it
fn ufer(l: &Landstrich, p: P) -> f32 {
    if !l.wasser.nass(p.0, p.1, 0.0) {
        return l.hoehe(p.0, p.1);
    }
    let (mut summe, mut zahl) = (0.0, 0.0f32);
    for i in 0..16 {
        let (s, c) = crate::noise::sin_cos(i as f32 * core::f32::consts::TAU / 16.0);
        let land = (1..=10).map(|k| 6.0 * k as f32).map(|r| (p.0 + r * c, p.1 + r * s)).find(|q| !l.wasser.nass(q.0, q.1, 2.0));
        if let Some(q) = land {
            summe += l.offen(q.0, q.1);
            zahl += 1.0;
        }
    }
    if zahl > 0.0 { summe / zahl } else { l.hoehe(p.0, p.1) }
}

/// the bridge of a place's street with its heights: straight from bank to bank, no lower than half a metre over the water between them
pub fn ortsbruecke(l: &Landstrich, o: &crate::orte::Ort, b: &crate::typen::Ortsbruecke) -> Option<Bruecke> {
    let p: Vec<P> = b.linie.iter().map(|p| (p.0 + o.x, p.1 + o.z)).collect();
    let mut weit = Vec::with_capacity(p.len());
    let mut lang = 0.0;
    for (i, q) in p.iter().enumerate() {
        if i > 0 {
            let (dx, dz) = (q.0 - p[i - 1].0, q.1 - p[i - 1].1);
            lang += sqrt(dx * dx + dz * dz);
        }
        weit.push(lang);
    }
    if p.len() < 2 || lang < 1.0 {
        return None;
    }
    let e = p.len() - 1;
    // (on a bank; or where a bridge of the region ends and this one goes on)
    let kopf = |p: P| {
        let weiter = l.netz.korb.an(p.0, p.1).iter().map(|&t| &l.netz.stuecke[t as usize]).filter(|t| t.bruecke && t.klasse != Klasse::Bahn).map(|t| (crate::lot(p.0, p.1, t.a.0, t.a.1, t.b.0, t.b.1), t.y)).find(|q| q.0[0] < 1.5);
        weiter.map_or_else(|| ufer(l, p) + GASSENHUB, |(q, y)| y[0] + (y[1] - y[0]) * q[1])
    };
    let (a, z) = (kopf(p[0]), kopf(p[e]));
    // (over high water all of it lies higher, no hump on it: the street rises to it on both banks)
    let hub = p.iter().zip(&weit).filter_map(|(q, w)| l.wasser.spiegel(q.0, q.1).map(|s| s + 0.5 - a - (z - a) * w / lang)).fold(0.0f32, f32::max);
    let linie = p.iter().zip(&weit).map(|(q, w)| (*q, a + (z - a) * w / lang + hub)).collect();
    // (piers as a bridge of the region has them)
    let feld = match b.art { Brueckenart::Steinbogen => 13.0, Brueckenart::Balken | Brueckenart::Platte | Brueckenart::Holz | Brueckenart::Durchlass => 20.0, Brueckenart::Fachwerk => 42.0, Brueckenart::Stahlbogen => 80.0, Brueckenart::Schraegseil => 100.0 };
    let n = crate::math::ceil(lang / feld).max(1.0) as usize;
    let pfeiler = (1..n).map(|i| i as f32 * lang / n as f32).collect();
    // (what stands beside its deck is straight: none where it bends)
    let (u, v) = (p[0], p[e]);
    let krumm = p.iter().any(|q| crate::lot(q.0, q.1, u.0, u.1, v.0, v.1)[0] > 0.25);
    let art = if krumm && matches!(b.art, Brueckenart::Stahlbogen | Brueckenart::Fachwerk) { Brueckenart::Balken } else { b.art };
    Some(Bruecke { klasse: Klasse::Neben, art, linie, halb: b.halb, pfeiler, luecke: None, traegt: 60.0, offen: Default::default() })
}

/// the turn of a block about the upright axis (radians), as physics engines ask for it: of its way along
pub fn gier(hin: P) -> f32 {
    atan2(-hin.1, hin.0)
}

//! What a bridge is built of, in one place for those who draw it and those who drive on it: how thick its deck is, where its piers stand, what
//! lies in the river where it was blown up; all of it as blocks (`koerper`).  A tunnel's walls and roof (`tunnel_koerper`), and where one is inside
//! of one (`Landstrich::im_tunnel`).

use crate::math::{atan2, sqrt};
use crate::noise::{hash2, rand01, sin_cos};
use crate::querungen::{LICHT_BOOT, LICHT_WASSER};
use crate::typen::{Bruecke, Brueckenart, Klasse, Tunnel, P};
use crate::Landstrich;
use alloc::vec::Vec;

/// how thick a deck is; the walls or rails along its sides: how thick, how high over the way (m; a railway's bridge has none)
pub const DECK: f32 = 0.9;
pub const BRUESTUNG: [f32; 2] = [0.32, 0.95];

impl Bruecke {
    /// how high they are there (share of their height; `seite`: 0 its right one, 1 its left): as high as further on up to its ends, where a post stands on the
    /// abutment (the body gets thin there, so that a hull is led in: game2_core land_boden.rs); none where another way joins it
    pub fn brust(&self, s: f32, _lang: f32, seite: usize) -> f32 {
        self.offen[seite].iter().fold(1.0, |h, o| h.min(((o[0] - s).max(s - o[1]) / OFFEN_AB).clamp(0.0, 1.0)))
    }

    /// where their height bends (m along it)
    pub fn brustknicke(&self, lang: f32) -> Vec<f32> {
        let mut v = Vec::new();
        v.extend(self.offen.iter().flatten().flat_map(|o| [o[0] - OFFEN_AB, o[0], o[1], o[1] + OFFEN_AB]).filter(|&s| s > 0.0 && s < lang));
        v
    }
}

/// so far below the way what carries it reaches (m); `hoch`: over a deep valley its spans are long (Bruecke::stuetzen), so are its girders deep
pub fn bauhoehe(art: Brueckenart, klasse: Klasse, hoch: bool) -> f32 {
    match art {
        Brueckenart::Platte | Brueckenart::Durchlass | Brueckenart::Steinbogen => DECK,
        Brueckenart::Holz => 0.8,
        Brueckenart::Balken => match (klasse, hoch) { (Klasse::Autobahn, true) => 2.3, (_, true) => 1.7, (Klasse::Autobahn, false) => 1.6, (Klasse::Bahn, false) => 1.5, _ => 1.2 },
        Brueckenart::Fachwerk => if klasse == Klasse::Bahn { 1.5 } else { 1.2 },
        Brueckenart::Stahlbogen => 1.3,
        Brueckenart::Schraegseil => if klasse == Klasse::Autobahn { 1.9 } else { 1.3 },
    }
}

/// so much broader than its carriageway a bridge of the region's is on each side: a raised strip and the parapet on it.  On an ordinary road it has room for a foot
/// beside the lane, so that a tank that takes the bend before it a little short does not meet the parapet with its corner
pub fn kappe(klasse: Klasse) -> f32 {
    match klasse { Klasse::Bahn => 0.4, Klasse::Haupt | Klasse::Neben | Klasse::Weg => 1.6, _ => 0.9 }
}

/// so high over the water a way lies that crosses it, `halb` half as wide as the water is there, its bridge so long: a boat goes under it, over a brook a man
/// does
pub(crate) fn ueber_wasser(boote: bool, halb: f32, lang: f32, klasse: Klasse) -> f32 {
    let tief = match klasse { Klasse::Autobahn => 1.9, Klasse::Bahn => 1.5, _ => 1.3 };
    if halb > 40.0 { 6.0 + 1.9 } else if boote { LICHT_BOOT + 0.1 + tief } else { LICHT_WASSER + 0.1 + if lang < 12.5 { DECK } else { tief } }
}

/// so high over a brook too narrow for a bridge a way lies: a pipe goes through its bank
pub(crate) const UEBER_BACH: f32 = 1.3;
/// a brook so narrow (half of it, m) goes through a pipe
pub const ROHR: f32 = 1.5;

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
        self.tief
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

    /// across which way its piers stand where it goes along `hin`: across that, or along the river; how much longer they are so
    pub(crate) fn pfeiler_hin(&self, hin: P) -> (P, f32) {
        let s = self.strom;
        let sinus = hin.0 * s.1 - hin.1 * s.0;
        if matches!(self.art, Brueckenart::Steinbogen | Brueckenart::Schraegseil | Brueckenart::Stahlbogen) || sinus.abs() < 0.3 {
            return (hin, 1.0);
        }
        let v = if sinus > 0.0 { 1.0 } else { -1.0 };
        ((s.1 * v, -s.0 * v), 1.0 / sinus.abs().max(0.6))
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
            let (hin, laenger) = self.pfeiler_hin(hin);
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
            } * laenger;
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

/// so high over the ground beside it a yard's track lies
pub const HOFGLEIS: f32 = 0.24;

/// half as wide a yard track's bridge is (no line's is just so), its slab so thick; so much room a brook has under it at least: else the track ends before it
pub const HOFGLEISBRUECKE: f32 = 2.5;
const HOFGLEISPLATTE: f32 = 0.55;
pub(crate) const HOFGLEISLICHT: f32 = 1.0;

/// A yard's track over a brook there (from a to b along g): how high it lies at both ends, does the line beside it say so, how much room is under it.  They lie as the
/// ground does; a slab over it is thin, so the brook has at least some room
pub(crate) fn hofgleis_ueber(l: &Landstrich, g: &[P], um: P, a: f32, b: f32) -> ([f32; 2], bool, f32) {
    use crate::siedlung::geo::{an_stelle, plus};
    // (as high as the line where it lies close beside it, else as the ground at both its ends)
    let kopf = |s: f32| {
        let p = plus(an_stelle(g, s).0, um);
        let nah = l.netz.korb.an(p.0, p.1).iter().map(|&t| &l.netz.stuecke[t as usize]).filter(|t| t.klasse == Klasse::Bahn && !t.tunnel).map(|t| { let k = crate::lot(p.0, p.1, t.a.0, t.a.1, t.b.0, t.b.1); (k[0], t.y[0] + (t.y[1] - t.y[0]) * k[1]) }).min_by(|a, b| a.0.total_cmp(&b.0));
        nah.filter(|n| n.0 < 9.0 * 9.0).map_or_else(|| (l.hoehe(p.0, p.1) + HOFGLEIS, false), |n| (n.1, true))
    };
    let ((ya, la), (yb, lb)) = (kopf(a - 1.0), kopf(b + 1.0));
    let m = plus(an_stelle(g, 0.5 * (a + b)).0, um);
    let nass = l.wasser.fluss(m.0, m.1).map_or(f32::MIN, |f| f[1]).max(l.wasser.see(m.0, m.1).filter(|s| s.0 < 3.0).map_or(f32::MIN, |s| s.1));
    ([ya, yb], la || lb, ya.min(yb) - HOFGLEISPLATTE - nass)
}

/// a yard's tracks go over a brook as the line beside them does: a short deck from bank to bank for each (longer ones end before the water:
/// siedlung::bahnstreifen)
pub(crate) fn hofgleise(l: &Landstrich) -> Vec<Bruecke> {
    use crate::siedlung::{bahnstreifen::{ueber_wasser, HOFBRUECKE}, geo::{an_stelle, plus}};
    let mut out: Vec<Bruecke> = Vec::new();
    for o in &l.orte {
        let um = (o.x, o.z);
        // (of each: does it lie beside the line, as high as that)
        let (von, mut am_gleis) = (out.len(), Vec::new());
        for g in o.bestand.gleise.iter().filter(|g| g.len() > 1) {
            for [a, b] in ueber_wasser(&l.wasser, g, um).into_iter().filter(|x| x[1] - x[0] <= HOFBRUECKE) {
                let ([ya, yb], nah, _) = hofgleis_ueber(l, g, um, a, b);
                am_gleis.push(nah);
                let n = ((b - a) / 3.0) as usize + 1;
                let linie = (0..=n).map(|i| { let t = i as f32 / n as f32; (plus(an_stelle(g, a + (b - a) * t).0, um), ya + (yb - ya) * t) }).collect();
                let felder = ((b - a) / 14.0) as usize + 1;
                out.push(Bruecke { klasse: Klasse::Bahn, art: Brueckenart::Platte, linie, halb: HOFGLEISBRUECKE, pfeiler: (1..felder).map(|i| (b - a) * i as f32 / felder as f32).collect(), strom: (0.0, 0.0), luecke: None, tief: HOFGLEISPLATTE, traegt: 100.0, offen: Default::default() });
            }
        }
        // (those of a yard beside each other are one level)
        let neue = &mut out[von..];
        let mitte: Vec<P> = neue.iter().map(|b| b.an(0.5 * b.lang()).0).collect();
        let mut gruppe: Vec<usize> = (0..neue.len()).collect();
        for i in 0..neue.len() {
            for k in 0..i {
                if gruppe[i] != gruppe[k] && !am_gleis[i] && !am_gleis[k] && crate::siedlung::geo::abstand(mitte[i], mitte[k]) < 14.0 {
                    let (a, b) = (gruppe[i], gruppe[k]);
                    gruppe.iter_mut().filter(|g| **g == a).for_each(|g| *g = b);
                }
            }
        }
        for g in 0..neue.len() {
            let wer: Vec<usize> = (0..neue.len()).filter(|&i| gruppe[i] == g && !am_gleis[i]).collect();
            let y = wer.iter().map(|&i| 0.5 * (neue[i].linie[0].1 + neue[i].linie[neue[i].linie.len() - 1].1)).sum::<f32>() / wer.len().max(1) as f32;
            for &i in &wer {
                neue[i].linie.iter_mut().for_each(|p| p.1 = y);
            }
        }
    }
    out
}

/// Where a bridge ends over the water, because its way meets another one there, its deck goes on under that one's surface up to the bank: no ground stands in
/// the river to carry a junction.  (`regional`: the region's, those of the places are the net's own)
pub(crate) fn koepfe_ans_land(regional: &mut [Bruecke], wege: &mut crate::wege::Wegenetz, w: &crate::wasser::Wasser) {
    use crate::siedlung::geo::{einheit, hin, innen, mal, minus};
    let nass = |p: P| w.fluss(p.0, p.1).is_some_and(|f| f[0] < 0.6 && f[2] > ROHR) || w.see(p.0, p.1).is_some_and(|s| s.0 < 0.6);
    let kasten = |b: &Bruecke| b.linie.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |k, q| [k[0].min(q.0 .0 - b.halb), k[1].min(q.0 .1 - b.halb), k[2].max(q.0 .0 + b.halb), k[3].max(q.0 .1 + b.halb)]);
    let alle: Vec<Bruecke> = regional.iter().chain(&wege.bruecken).cloned().collect();
    let korb = crate::Verzeichnis::mit(100.0, &alle.iter().map(kasten).collect::<Vec<_>>());
    // (another one's deck lies there, about as high)
    let getragen = |nr: usize, p: P, y: f32| korb.an(p.0, p.1).iter().any(|&n| n as usize != nr && { let b = &alle[n as usize]; b.klasse != Klasse::Bahn && b.linie.windows(2).any(|q| { let l = crate::lot(p.0, p.1, q[0].0 .0, q[0].0 .1, q[1].0 .0, q[1].0 .1); l[0] < b.halb * b.halb && (q[0].1 + (q[1].1 - q[0].1) * l[1] - y).abs() < 1.0 }) });
    let neu: Vec<Option<Bruecke>> = alle.iter().enumerate().map(|(nr, b)| {
        if b.klasse == Klasse::Bahn || b.linie.len() < 2 {
            return None;
        }
        let mut b = b.clone();
        let mut geaendert = false;
        for _ in 0..2 {
            // (each of its two ends in turn: the last point)
            b.linie.reverse();
            let lang = b.lang();
            b.offen.reverse();
            for o in b.offen.iter_mut().flatten() {
                *o = [lang - o[1], lang - o[0]];
            }
            b.pfeiler.iter_mut().for_each(|s| *s = lang - *s);
            b.pfeiler.reverse();
            b.luecke = b.luecke.map(|l| [lang - l[1], lang - l[0]]);
            let n = b.linie.len();
            let ((e, y), (v, _)) = (b.linie[n - 1], b.linie[n - 2]);
            let d = einheit(minus(e, v));
            let quer = innen(d);
            // ---- how far there is water ahead, under the surface of a way, that no other deck lies over
            let mut weit = 0.0f32;
            for i in 0..26 {
                let t = i as f32 + 0.5;
                let offen = [-0.9f32, -0.45, 0.0, 0.45, 0.9].iter().any(|z| { let q = hin(hin(e, d, t), quer, z * b.halb); nass(q) && !getragen(nr, q, y) && wege.an(q.0, q.1).is_some() });
                if offen { weit = t + 1.0 } else if t - weit > 3.0 { break }
            }
            if weit <= 0.0 {
                continue;
            }
            // (as steep as that way may be: from one step to the next)
            let hoehe = |q: P, vor: f32| wege.an(q.0, q.1).map(|s| s.y).filter(|h| !h.is_nan() && (h - vor).abs() < 0.9);
            let mut zuletzt = y;
            let schritte = (weit / 3.0) as usize + 1;
            for i in 1..=schritte {
                let q = hin(e, d, weit * i as f32 / schritte as f32);
                zuletzt = hoehe(q, zuletzt).unwrap_or(zuletzt);
                b.linie.push((q, zuletzt));
            }
            // (no wall across what joins it there)
            for (seite, z) in [(0usize, 1.0f32), (1, -1.0)] {
                let frei = (0..=schritte).any(|i| { let q = hin(hin(e, d, weit * i as f32 / schritte as f32), mal(quer, z), b.halb + 0.8); wege.an(q.0, q.1).is_some() });
                if frei {
                    b.offen[seite].push([lang - 0.8, lang + weit + 0.1]);
                }
            }
            geaendert = true;
        }
        geaendert.then_some(b)
    }).collect();
    for (b, n) in regional.iter_mut().chain(&mut wege.bruecken).zip(neu) {
        if let Some(n) = n {
            *b = n;
        }
    }
}

/// Where no boat comes through under a bridge: a stone vault is as high as a boat needs it only in its middle, so its deck lies on girders there; and of girders
/// one pier less stands in its way, or one field reaches over all the water under the deck's whole breadth (a river that runs aslant under it).
pub(crate) fn frei_fuer_boote(l: &mut Landstrich) {
    use crate::querungen::durchfahrt;
    const FELD: f32 = 48.0;
    // (one field over a river that runs along below: a motorway's box girders reach farther, and are deeper then)
    let weiter = |k: Klasse| if k == Klasse::Autobahn { 95.0 } else { 60.0 };
    let genug = 2.0 * crate::querungen::BOOT[0];
    let neu = |b: &Bruecke| {
        if !matches!(b.art, Brueckenart::Steinbogen | Brueckenart::Balken) || b.klasse == Klasse::Bahn && b.lang() < 20.0 {
            return None;
        }
        let alt = durchfahrt(l, b).filter(|w| *w < genug)?;
        let mut v = [b.clone()];
        if b.art == Brueckenart::Steinbogen {
            let art = Brueckenart::Balken;
            (v[0].art, v[0].tief) = (art, bauhoehe(art, b.klasse, false));
            pfeiler_ans_ufer(&mut v, &l.wasser);
        }
        let [b] = v;
        let mut best = (durchfahrt(l, &b).unwrap_or(0.0), b.clone());
        for i in 0..b.pfeiler.len() {
            let (vor, nach) = (if i > 0 { b.pfeiler[i - 1] } else { 0.0 }, b.pfeiler.get(i + 1).copied().unwrap_or(b.lang()));
            let p = b.an(b.pfeiler[i]).0;
            if best.0 >= genug || nach - vor > FELD || !l.wasser.nass(p.0, p.1, 6.0) {
                continue;
            }
            let mut ohne = b.clone();
            ohne.pfeiler.remove(i);
            let w = durchfahrt(l, &ohne).unwrap_or(0.0);
            if w > best.0 + 0.3 {
                best = (w, ohne);
            }
        }
        // ---- one field from bank to bank, also where its edges lie: the piers beside it stay
        if best.0 < genug && !b.pfeiler.is_empty() {
            let lang = b.lang();
            let n = lang as i32;
            let nass = |i: i32| { let (p, _, h) = b.an(i as f32); [-1.0f32, -0.5, 0.0, 0.5, 1.0].iter().any(|z| l.wasser.nass(p.0 - h.1 * z * b.halb, p.1 + h.0 * z * b.halb, 0.4)) };
            let fahrbar: Vec<i32> = (0..=n).filter(|&i| { let p = b.an(i as f32).0; l.wasser.schiffbar(p.0, p.1) }).collect();
            if let Some(&m) = fahrbar.get(fahrbar.len() / 2) {
                let von = (0..=m).rev().find(|&i| !nass(i)).map_or(0.0, |i| i as f32 - 0.6);
                let bis = (m..=n).find(|&i| !nass(i)).map_or(lang, |i| i as f32 + 0.6);
                let mut eins = b.clone();
                eins.pfeiler.retain(|s| *s < von - 7.0 || *s > bis + 7.0);
                eins.pfeiler.extend([von, bis].into_iter().filter(|s| *s > 5.0 && *s < lang - 5.0));
                eins.pfeiler.sort_unstable_by(f32::total_cmp);
                let feld = eins.felder().iter().map(|f| f.1 - f.0).fold(0.0, f32::max);
                eins.tief = eins.tief.max(feld / 34.0);
                let w = if feld <= weiter(b.klasse) { durchfahrt(l, &eins).unwrap_or(0.0) } else { 0.0 };
                if w > best.0 + 0.3 {
                    best = (w, eins);
                }
            }
        }
        (best.0 > alt + 0.3).then_some(best.1)
    };
    let [regional, der_orte] = [&l.netz.bruecken, &l.wege.bruecken].map(|v| v.iter().enumerate().filter_map(|(i, b)| Some((i, neu(b)?))).collect::<Vec<_>>());
    regional.into_iter().for_each(|(i, b)| l.netz.bruecken[i] = b);
    der_orte.into_iter().for_each(|(i, b)| l.wege.bruecken[i] = b);
}

/// The piers of bridges over water: none in the middle of a river that one span reaches over.  They stand on its banks; over a broad one a span lies over its
/// middle, where the boats go, the others on both sides of it.  (One that is blown up keeps its own: its gap lies between two of them)
pub(crate) fn pfeiler_ans_ufer(bruecken: &mut [Bruecke], w: &crate::wasser::Wasser) {
    for ganz in bruecken.iter_mut().filter(|b| b.luecke.is_none()) {
        let mut neu = ganz.clone();
        let b = &mut neu;
        let lang = b.lang();
        let n = (lang / 0.8) as usize + 1;
        // ---- which way the river runs; piers that stand askew under it at most by some fifty degrees
        let mitten = (0..=n).map(|i| b.an(lang * i as f32 / n as f32)).filter(|q| w.nass(q.0 .0, q.0 .1, 0.0)).collect::<Vec<_>>();
        let Some(&(m, _, h)) = mitten.get(mitten.len() / 2) else { continue };
        let boote = w.schiffbar(m.0, m.1);
        let strom = w.lauf(m.0, m.1).map(|f| crate::siedlung::geo::einheit((f.0.b.0 - f.0.a.0, f.0.b.1 - f.0.a.1)));
        let (mut schraeg, mut laengs) = (false, false);
        if let Some(d) = strom {
            let sinus = h.0 * d.1 - h.1 * d.0;
            let v = if sinus < 0.0 { (-d.0, -d.1) } else { d };
            let (kosinus, sinus) = (h.0 * v.0 + h.1 * v.1, sinus.abs());
            laengs = sinus < 0.35;
            if sinus < 0.95 {
                // (stone vaults stand square: over such a river girders where boats go)
                if b.art == Brueckenart::Steinbogen && boote && sinus < 0.85 && !b.pfeiler.is_empty() && mitten.len() as f32 * lang / n as f32 + 4.0 > 13.0 {
                    b.art = Brueckenart::Balken;
                    b.tief = bauhoehe(b.art, b.klasse, false);
                }
                let (co, si) = if sinus < 0.64 { (0.768 * if kosinus < 0.0 { -1.0 } else { 1.0 }, 0.64) } else { (kosinus, sinus) };
                b.strom = (h.0 * co - h.1 * si, h.1 * co + h.0 * si);
                schraeg = b.pfeiler_hin(h).0 != h;
            }
        }
        let b = &*b;
        // ---- from where to where it has water under it, anywhere between its edges: the longest stretch
        let rand = if schraeg { 0.2 } else { 0.7f32 };
        let nass = |s: f32| { let (p, _, h) = b.an(s); [-rand, 0.0, rand].iter().any(|z| w.nass(p.0 - h.1 * z * b.halb, p.1 + h.0 * z * b.halb, 0.0)) };
        let (mut best, mut da) = ([0.0f32; 2], None);
        for i in 0..=n + 1 {
            let s = lang * i as f32 / n as f32;
            match (i <= n && nass(s), da) {
                (true, None) => da = Some(s),
                (false, Some(a)) => {
                    if s - a > best[1] - best[0] {
                        best = [a, s];
                    }
                    da = None;
                }
                _ => {}
            }
        }
        let breit = best[1] - best[0];
        if breit < 2.0 {
            continue;
        }
        let weit = match b.art { Brueckenart::Steinbogen => 20.0f32, Brueckenart::Platte | Brueckenart::Durchlass => 22.0, Brueckenart::Holz => 18.0, Brueckenart::Balken => if laengs { 44.0 } else { 30.0 }, Brueckenart::Fachwerk => 52.0, _ => 120.0 };
        let feld = (lang / (b.pfeiler.len() + 1) as f32).min(weit);
        if b.pfeiler.is_empty() && lang < 1.1 * weit {
            continue;
        }
        let m = 0.5 * (best[0] + best[1]);
        let c = 0.5 * if breit + 2.6 <= weit { (breit + 2.6).max(0.7 * feld) } else { if laengs { weit } else { weit.min(1.25 * feld).max(9.0) } };
        // (a short rest goes with it, or its pier stands nearer)
        let kurz = (0.32 * feld.min(16.0)).max(if b.art == Brueckenart::Steinbogen { 5.2 } else { 3.4 });
        let (mut a, mut e) = (m - c, m + c);
        if a < kurz { a = 0.0 }
        if e > lang - kurz { e = lang }
        if e - a > 1.25 * weit {
            let mindest = if b.art == Brueckenart::Steinbogen { 4.2 } else { 2.5 };
            if a == 0.0 && m - c > mindest { a = m - c }
            if e == lang && lang - m - c > mindest { e = m + c }
        }
        let mut v = Vec::new();
        for (von, bis) in [(0.0, a), (e, lang)] {
            let l = bis - von;
            if l < 0.5 {
                continue;
            }
            let k = crate::math::ceil(l / (1.15 * feld)).max(1.0) as usize;
            // (its end on the river's side is a pier, the one on the bank none)
            v.extend((0..=k).map(|i| von + l * i as f32 / k as f32).filter(|s| *s > 0.5 && *s < lang - 0.5));
        }
        v.sort_unstable_by(f32::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 1.0);
        neu.pfeiler = v;
        *ganz = neu;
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

/// how steep a street climbs to its bridge at most, how steep the deck itself begins (its middle lies higher than its ends)
pub(crate) const AUFFAHRT: f32 = 0.055;
const WOELBUNG: f32 = 0.034;

/// the bridge of a place's street with its heights: from bank to bank, a little higher in its middle, so high that a boat goes under it (over a stream a
/// man does); the street comes up to it on both banks (wege::sohle)
pub fn ortsbruecke(l: &Landstrich, o: &crate::orte::Ort, b: &crate::typen::Ortsbruecke) -> Option<Bruecke> {
    let grob: Vec<P> = b.linie.iter().map(|p| (p.0 + o.x, p.1 + o.z)).collect();
    if grob.len() < 2 {
        return None;
    }
    // ---- points close enough for a deck that is bent upwards
    let mut p: Vec<P> = Vec::new();
    for w in grob.windows(2) {
        let d = (w[1].0 - w[0].0, w[1].1 - w[0].1);
        let n = (sqrt(d.0 * d.0 + d.1 * d.1) / 4.0) as usize + 1;
        p.extend((0..n).map(|i| { let t = i as f32 / n as f32; (w[0].0 + d.0 * t, w[0].1 + d.1 * t) }));
    }
    p.push(grob[grob.len() - 1]);
    let mut weit = Vec::with_capacity(p.len());
    let mut lang = 0.0;
    for (i, q) in p.iter().enumerate() {
        if i > 0 {
            let (dx, dz) = (q.0 - p[i - 1].0, q.1 - p[i - 1].1);
            lang += sqrt(dx * dx + dz * dz);
        }
        weit.push(lang);
    }
    if lang < 1.0 {
        return None;
    }
    let e = p.len() - 1;
    // ---- its heads: on a bank as high as the ground some way behind it (the bank itself slopes); or where a bridge of the region ends and this one goes on
    let kopf = |q: P, vor: P| {
        let weiter = l.netz.korb.an(q.0, q.1).iter().map(|&t| &l.netz.stuecke[t as usize]).filter(|t| t.bruecke && t.klasse != Klasse::Bahn).map(|t| (crate::lot(q.0, q.1, t.a.0, t.a.1, t.b.0, t.b.1), t.y)).find(|q| q.0[0] < 1.5);
        if let Some((t, y)) = weiter {
            return (y[0] + (y[1] - y[0]) * t[1], true);
        }
        let d = (q.0 - vor.0, q.1 - vor.1);
        let r = sqrt(d.0 * d.0 + d.1 * d.1).max(0.01);
        // (or a road of the region begins right behind it: no room for a ramp, it is as high as that)
        let e = (q.0 + d.0 / r * 2.5, q.1 + d.1 / r * 2.5);
        let land = l.netz.korb.an(e.0, e.1).iter().map(|&t| &l.netz.stuecke[t as usize]).filter(|t| t.klasse.strasse() && !t.bruecke && !t.tunnel).map(|t| (crate::lot(e.0, e.1, t.a.0, t.a.1, t.b.0, t.b.1), t.y)).filter(|t| t.0[0] < 3.0 * 3.0).min_by(|a, b| a.0[0].total_cmp(&b.0[0]));
        if let Some((t, y)) = land {
            return (y[0] + (y[1] - y[0]) * t[1], true);
        }
        let hinten = [6.0f32, 11.0, 16.0].iter().map(|s| (q.0 + d.0 / r * s, q.1 + d.1 / r * s)).filter(|q| !l.wasser.nass(q.0, q.1, 1.0)).map(|q| l.hoehe(q.0, q.1) - 0.3).fold(f32::MIN, f32::max);
        (ufer(l, q).max(hinten) + GASSENHUB, false)
    };
    let ((mut a, fest_a), (mut z, fest_z)) = (kopf(p[0], p[1]), kopf(p[e], p[e - 1]));
    // ---- the water under it
    let n = (lang / 0.7) as usize + 1;
    let an = |s: f32| { let i = weit.partition_point(|w| *w < s).clamp(1, e); let t = ((s - weit[i - 1]) / (weit[i] - weit[i - 1]).max(1e-3)).clamp(0.0, 1.0); (p[i - 1].0 + (p[i].0 - p[i - 1].0) * t, p[i - 1].1 + (p[i].1 - p[i - 1].1) * t) };
    let (mut nass, mut spiegel, mut halb, mut boote) = ([f32::MAX, f32::MIN], f32::MIN, 0.0f32, false);
    for i in 0..=n {
        let s = lang * i as f32 / n as f32;
        let q = an(s);
        if let Some((y, _)) = l.wasser.tiefe(q.0, q.1) {
            nass = [nass[0].min(s), nass[1].max(s)];
            spiegel = spiegel.max(y);
            halb = halb.max(l.wasser.fluss(q.0, q.1).filter(|f| f[0] < 0.0).map_or(6.0, |f| f[2]));
            boote |= l.wasser.schiffbar(q.0, q.1);
        }
    }
    // (what stands beside its deck is straight: none where it bends)
    let (u, v) = (p[0], p[e]);
    let krumm = p.iter().any(|q| crate::lot(q.0, q.1, u.0, u.1, v.0, v.1)[0] > 0.25);
    let art = if krumm && matches!(b.art, Brueckenart::Stahlbogen | Brueckenart::Fachwerk) { Brueckenart::Balken } else { b.art };
    let art = if halb <= ROHR && spiegel > f32::MIN && lang < 12.0 { Brueckenart::Durchlass } else { art };
    let tief = bauhoehe(art, Klasse::Neben, false);
    // ---- so high as it has to be over the middle of the water: first the lower bank's end, then both
    let bogen = |s: f32| WOELBUNG * s * (lang - s) / lang * (120.0 / lang).min(1.0);
    if spiegel > f32::MIN {
        let soll = spiegel + if boote { LICHT_BOOT + 0.1 + tief.max(bauhoehe(Brueckenart::Balken, Klasse::Neben, false)) } else if halb > ROHR { LICHT_WASSER + 0.1 + tief } else { UEBER_BACH };
        let m = 0.5 * (nass[0] + nass[1]);
        let rand = (0.5 * (nass[1] - nass[0])).min(2.6);
        for _ in 0..3 {
            let fehlt = [m - rand, m, m + rand].iter().map(|s| soll - (a + (z - a) * s / lang + bogen(*s))).fold(0.0f32, f32::max);
            if fehlt <= 0.0 || fest_a && fest_z {
                break;
            }
            let t = (m / lang).clamp(0.2, 0.8);
            match (fest_a, fest_z) {
                // (the water runs right beside the end that is fixed: the other one needs no more than the height itself)
                (true, _) => z = (z + fehlt / t).min(z.max(soll + 0.2)),
                (_, true) => a = (a + fehlt / (1.0 - t)).min(a.max(soll + 0.2)),
                _ if a < z - 0.02 => a += (fehlt / (1.0 - t)).min(z - a),
                _ if z < a - 0.02 => z += (fehlt / t).min(a - z),
                _ => (a, z) = (a + fehlt, z + fehlt),
            }
        }
    }
    // (from a high road's deck it goes down no steeper than a street does: the bank's end comes up)
    match (fest_a, fest_z) {
        (true, false) => z = z.max(a - 0.08 * lang),
        (false, true) => a = a.max(z - 0.08 * lang),
        _ => {}
    }
    let linie = p.iter().zip(&weit).map(|(q, w)| (*q, a + (z - a) * w / lang + bogen(*w))).collect();
    // (piers as a bridge of the region has them)
    let feld = match art { Brueckenart::Steinbogen => 13.0, Brueckenart::Balken | Brueckenart::Platte | Brueckenart::Holz | Brueckenart::Durchlass => 20.0, Brueckenart::Fachwerk => 42.0, Brueckenart::Stahlbogen => 80.0, Brueckenart::Schraegseil => 100.0 };
    let n = crate::math::ceil(lang / feld).max(1.0) as usize;
    let pfeiler = (1..n).map(|i| i as f32 * lang / n as f32).collect();
    Some(Bruecke { klasse: Klasse::Neben, art, linie, halb: b.halb, pfeiler, strom: (0.0, 0.0), luecke: None, tief, traegt: 60.0, offen: Default::default() })
}

/// the turn of a block about the upright axis (radians), as physics engines ask for it: of its way along
pub fn gier(hin: P) -> f32 {
    atan2(-hin.1, hin.0)
}

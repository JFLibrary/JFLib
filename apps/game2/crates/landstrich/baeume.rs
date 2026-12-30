//! Where every single tree of the region stands: its woods, the rows along its roads and streams, hedges, orchards, lone trees; and what lies on
//! the ground of a wood.  Nothing is kept: a box is asked (`im_kasten`), and whoever asks for the same place gets the same trees, the picture as
//! the solid ground (Landstrich::staemme).
//!
//! A wood is no lawn of trees: it is parted into stands (`Bestand`) of some three hectares, each planted or grown at one time: rows of young
//! spruces, a hall of old beeches, pines on sand, alders with their feet in the water.  What a stand is follows from the soil, the wet, the height
//! (Landschaft::boden) and what its neighbours are; what kind of wood it is (Fluren::decke) each place says for itself.  One passes into the next, trees of
//! both among each other: no line between them.  Through some planted ones runs a lane every few rows: there one gets through with a vehicle.  What lies open
//! in a wood are its clearings (lichtungen), each of its kind.
//!
//!   Umfeld     what lies about a box: roads, tracks, stacks of timber, where a wood ends
//!   bestand    the stand a place belongs to
//!   im_kasten  the trees of a box; a tree belongs to the box its foot lies in (the lower edges with it, the upper ones not)
//!   einzelne   those of them that are seen from far away: by themselves, in rows, at a wood's edge
//!   Bestaende  the stands of a box; `stuecke` parts its woods into pieces, for who shows some thirty trees as one
//!   kleines    stumps, logs, stacks, boulders

use crate::gelaende::Hoehenstufe;
use crate::lichtungen::{Lichtart, Lichtung};
use crate::noise::{fbm, floor_i, grad, hash2, sin_cos, smooth, sqrt_fast, unit};
use crate::typen::*;
use crate::{geo, vom_platz, Landstrich, OST};
use alloc::vec::Vec;

/// inside of this square about an airfield's middle its own map has its own trees (m)
pub const PLATZ_AB: f32 = 1780.0;
/// a stand's cell (m)
const G: f32 = 178.0;
/// so far a stand's edge wanders to and fro (m)
const BUCHT: f32 = 62.0;
/// so far from a stand's middle its ground may reach
const WEIT: f32 = 1.42 * G + BUCHT;

/// how a tree grew
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Wuchs {
    /// among others: a long bare trunk, its crown high up and narrow
    Bestand,
    /// in the open, at a wood's edge: its crown wide, down to a man's height
    Frei,
    /// young, or a bush: green down to the ground
    Jung,
    /// dead, still standing
    Tot,
}

/// a tree of the region
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Baum {
    pub x: f32,
    pub z: f32,
    pub hoch: f32,
    /// its trunk's radius at the ground (a bush: next to nothing)
    pub r: f32,
    pub art: Baumart,
    pub wuchs: Wuchs,
    /// its own number: its turn, its shape, its tone
    pub wurf: u32,
}

/// how old a stand is
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Alter {
    /// planted a few years ago
    Kultur,
    /// as high as a house and hardly to be got through
    Dickung,
    /// poles, close together, dark
    Stangen,
    Baumholz,
    /// old and light
    Altholz,
}

/// what lies on the ground of a wood
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Waldboden {
    /// needles, bare
    Nadeln,
    /// last year's leaves
    Laub,
    /// moss, ferns
    Farn,
    /// bilberries, heather
    Beeren,
    /// grass between light trees
    Gras,
    /// wet: sedges, black puddles
    Bruch,
}

#[derive(Clone, Copy, Debug)]
pub struct Bestand {
    pub mitte: P,
    /// the way its rows run
    pub lang: P,
    pub nr: u32,
    pub alter: Alter,
    /// what grows in it: shares that add up to 1, the most first
    pub arten: [(Baumart, f32); 4],
    /// metres from tree to tree in a row, from row to row; how far they stand beside their places (0 planted .. 1 grown)
    pub je: f32,
    pub quer: f32,
    pub wirr: f32,
    /// every so many rows one is left out: a lane (0: none)
    pub gasse: i32,
    /// how high its trees are, how much they differ (a share)
    pub hoch: f32,
    pub streut: f32,
    /// the share of the lower storey's places that are taken, by what
    pub unter: f32,
    pub unterart: [Baumart; 2],
    /// the shares of dead trees, of the ground that lies open
    pub tot: f32,
    pub luecken: f32,
    pub boden: Waldboden,
}

impl Bestand {
    /// how high its crowns' tops stand on the whole, trees and gaps
    pub fn dach(&self) -> f32 {
        self.hoch * (1.0 - 0.5 * self.luecken)
    }
}

// ---- the kinds

/// how high an old tree of a kind gets on good ground (m)
pub fn voll(a: Baumart) -> f32 {
    use Baumart as B;
    match a {
        B::Fichte => 29.0,
        B::Tanne => 30.0,
        B::Laerche => 27.0,
        B::Kiefer => 21.0,
        B::Buche => 28.0,
        B::Eiche => 24.0,
        B::Esche | B::Ahorn => 25.0,
        B::Linde => 23.0,
        B::Kastanie => 20.0,
        B::Birke => 18.0,
        B::Erle => 19.0,
        B::Pappel => 27.0,
        B::Weide => 13.0,
        B::Eibe => 9.0,
        B::Apfel | B::Kirsche => 6.0,
        B::Birne => 8.0,
        B::Hasel => 4.5,
        B::Strauch => 2.4,
        B::Latsche => 1.8,
        B::Wacholder => 3.4,
    }
}

/// a trunk's radius at the ground as a share of the tree's height
pub fn dicke(a: Baumart, w: Wuchs) -> f32 {
    use Baumart as B;
    let d = match a {
        B::Kiefer => return 0.0106,
        B::Birke => return 0.0100,
        B::Strauch | B::Hasel | B::Latsche | B::Wacholder => return 0.004,
        B::Fichte | B::Tanne => 0.0072,
        B::Laerche | B::Erle => 0.0080,
        B::Eiche => 0.0125,
        B::Pappel => 0.0110,
        B::Weide => 0.0220,
        B::Apfel | B::Birne | B::Kirsche => 0.0190,
        _ => 0.0095,
    };
    match w {
        Wuchs::Frei if !a.nadel() && !a.obst() && a != B::Weide => 1.55 * d,
        Wuchs::Jung => 0.80 * d,
        _ => d,
    }
}

fn baum(x: f32, z: f32, hoch: f32, art: Baumart, wuchs: Wuchs, wurf: u32) -> Baum {
    // (a bush is never dead, never a hall's pillar)
    let wuchs = if matches!(art, Baumart::Strauch | Baumart::Hasel | Baumart::Latsche | Baumart::Wacholder) { Wuchs::Jung } else { wuchs };
    Baum { x, z, hoch, r: dicke(art, wuchs) * hoch, art, wuchs, wurf }
}

// ---- what lies about a box

struct Weg {
    a: P,
    b: P,
    /// so far from its middle nothing stands
    halb: f32,
    k: [f32; 4],
}

/// how near a road's edge a trunk may stand
fn abstand(k: Klasse) -> f32 {
    match k {
        Klasse::Autobahn => 9.0,
        Klasse::Haupt => 4.2,
        Klasse::Neben => 2.8,
        Klasse::Weg => 1.8,
        Klasse::Feldweg | Klasse::Waldweg => 1.5,
        Klasse::Bahn => 6.0,
    }
}

/// the raster in which a box knows where wood is (m)
const FEIN: f32 = 8.0;

struct Umfeld {
    wege: Vec<Weg>,
    /// stacks of timber beside the ways: nothing stands there
    polter: Vec<Kleines>,
    x0: f32,
    z0: f32,
    nx: usize,
    decke: Vec<Decke>,
    wald: bool,
    offen: bool,
    heide: bool,
    moor: bool,
    schlag: bool,
    fels: bool,
    wasser: bool,
}

fn schneidet(a: &[f32; 4], b: &[f32; 4]) -> bool {
    a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1]
}

fn weiter(k: [f32; 4], r: f32) -> [f32; 4] {
    [k[0] - r, k[1] - r, k[2] + r, k[3] + r]
}

fn lang_von(a: P, b: P) -> f32 {
    sqrt_fast((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1))
}

impl Umfeld {
    fn neu(l: &Landstrich, k: [f32; 4]) -> Umfeld {
        let mut wege = Vec::new();
        let gross = weiter(k, 14.0);
        let mut hin = |a: P, b: P, halb: f32| {
            let k = weiter([a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)], halb);
            if schneidet(&k, &gross) {
                wege.push(Weg { a, b, halb, k });
            }
        };
        for n in l.netz.korb.kasten(gross) {
            let t = &l.netz.stuecke[n as usize];
            if !t.tunnel {
                hin(t.a, t.b, t.halb + abstand(t.klasse));
            }
        }
        // (the places' streets and drives reach out into the woods)
        for n in l.wege.korb.kasten(gross) {
            let (e, i) = l.wege.stuecke[n as usize];
            let e = &l.wege.kanten[e as usize];
            if e.ort != crate::wege::KEINER {
                let p = |i: usize| (e.um.0 + e.punkte[i].0, e.um.1 + e.punkte[i].1);
                hin(p(i as usize - 1), p(i as usize), e.breit() + 0.6);
            }
        }
        // (a junction's corners are round, where a road ends one turns)
        for n in l.wege.knotenkorb.kasten(gross) {
            let kn = &l.wege.knoten[n as usize];
            let p = (kn.um.0 + kn.p.0, kn.um.1 + kn.p.1);
            hin(p, p, if kn.art == crate::wege::Knotenart::Wende { kn.r + 0.9 } else { kn.r.min(17.0) });
        }
        for n in l.fluren.pfadkorb.kasten(gross) {
            let (p, i) = l.fluren.pfadstuecke[n as usize];
            let p = &l.fluren.pfade[p as usize];
            hin(p.punkte[i as usize - 1], p.punkte[i as usize], p.klasse.halb() + 0.9);
        }
        // ---- where the wood is
        // (one raster for the whole land: whoever asks, with whatever box, finds a wood's edge in the same place)
        let ab = |v: f32| floor_i(v / FEIN) as f32 * FEIN - FEIN;
        let (x0, z0) = (ab(k[0]), ab(k[1]));
        let (nx, nz) = (((k[2] - x0) / FEIN) as usize + 3, ((k[3] - z0) / FEIN) as usize + 3);
        let mut u = Umfeld { wege, polter: Vec::new(), x0, z0, nx, decke: Vec::with_capacity(nx * nz), wald: false, offen: false, heide: false, moor: false, schlag: false, fels: false, wasser: false };
        for j in 0..nz {
            for i in 0..nx {
                let d = l.fluren.decke(x0 + i as f32 * FEIN, z0 + j as f32 * FEIN);
                match d {
                    d if d.wald() => u.wald = true,
                    Decke::Heide => u.heide = true,
                    Decke::Moor => u.moor = true,
                    Decke::Kahlschlag => u.schlag = true,
                    Decke::Fels => u.fels = true,
                    Decke::Feld | Decke::Wiese => u.offen = true,
                    _ => {}
                }
                u.decke.push(d);
            }
        }
        u.wasser = !l.wasser.korb.kasten(weiter(k, 16.0)).is_empty();
        if u.wald {
            polter(l, weiter(k, 9.0), &mut |p| u.polter.push(p));
        }
        u
    }

    /// no road, no track, no stack of timber there (`mehr`: so much farther away)
    fn frei(&self, x: f32, z: f32, mehr: f32) -> bool {
        self.wege.iter().all(|w| {
            let h = w.halb + mehr;
            x < w.k[0] - mehr || x > w.k[2] + mehr || z < w.k[1] - mehr || z > w.k[3] + mehr || crate::lot(x, z, w.a.0, w.a.1, w.b.0, w.b.1)[0] > h * h
        }) && self.polter.iter().all(|p| (p.x - x) * (p.x - x) + (p.z - z) * (p.z - z) > 0.36 * p.gross * p.gross + 3.0)
    }

    /// a wood ends within some 10 m of there
    fn rand(&self, x: f32, z: f32) -> bool {
        let (i, j) = (((x - self.x0) / FEIN + 0.5) as usize, ((z - self.z0) / FEIN + 0.5) as usize);
        let nz = self.decke.len() / self.nx;
        (j.saturating_sub(1)..=(j + 1).min(nz - 1)).any(|b| (i.saturating_sub(1)..=(i + 1).min(self.nx - 1)).any(|a| !self.decke[b * self.nx + a].wald()))
    }
}

/// water there, or its bank
fn nass(l: &Landstrich, x: f32, z: f32, rand: f32) -> bool {
    l.wasser.nass(x, z, rand)
}

/// on one of the airfields' own maps
fn am_platz(x: f32, z: f32) -> bool {
    let u = if x > 0.5 * OST { x - OST } else { x };
    u.abs().max(z.abs()) < PLATZ_AB
}

// ---- the stands

#[derive(Clone, Copy)]
struct Stelle {
    m: P,
    nr: u32,
}

fn stelle(salz: u32, i: i32, k: i32) -> Stelle {
    let h = hash2(i, k, salz ^ 0x5A1);
    Stelle { m: ((i as f32 + 0.14 + 0.72 * unit(h, 0)) * G, (k as f32 + 0.14 + 0.72 * unit(h, 1)) * G), nr: hash2(i, k, salz ^ 0x5A2) }
}

/// the stands whose ground may reach into a box
fn stellen(salz: u32, k: [f32; 4]) -> Vec<Stelle> {
    let k = weiter(k, BUCHT);
    let (i0, i1) = (floor_i(k[0] / G) - 1, floor_i(k[2] / G) + 1);
    let (k0, k1) = (floor_i(k[1] / G) - 1, floor_i(k[3] / G) + 1);
    (k0..=k1).flat_map(|b| (i0..=i1).map(move |a| stelle(salz, a, b))).collect()
}

/// which of them a place belongs to.  Nobody drew the borders with a ruler: they wander, and trees of both stand on both sides (`korn` 0 .. 1: each tree's own)
fn naechste(v: &[Stelle], salz: u32, x: f32, z: f32, korn: (f32, f32)) -> usize {
    let x1 = x + 34.0 * grad(x / 110.0, z / 110.0, salz ^ 0x5A9) + 11.0 * grad(x / 27.0, z / 27.0, salz ^ 0x5AA) + 52.0 * (korn.0 - 0.5);
    let z1 = z + 34.0 * grad(x / 110.0, z / 110.0, salz ^ 0x5AB) + 11.0 * grad(x / 27.0, z / 27.0, salz ^ 0x5AC) + 52.0 * (korn.1 - 0.5);
    let mut a = (f32::MAX, 0usize);
    for (n, s) in v.iter().enumerate() {
        let d = (s.m.0 - x1) * (s.m.0 - x1) + (s.m.1 - z1) * (s.m.1 - z1);
        if d < a.0 {
            a = (d, n);
        }
    }
    a.1
}

/// (`naechste`) on the border's middle
const MITTE: (f32, f32) = (0.5, 0.5);

/// the stands of a box, each worked out once: for who asks about many places in it
pub struct Bestaende {
    v: Vec<Stelle>,
    fertig: Vec<[Option<Bestand>; 3]>,
}

impl Bestaende {
    pub fn neu(l: &Landstrich, k: [f32; 4]) -> Bestaende {
        let v = stellen(l.salz, k);
        let n = v.len();
        Bestaende { v, fertig: alloc::vec![[None; 3]; n] }
    }

    /// the stand a place belongs to (`d`: what kind of wood it is there), whether no tree stands there
    pub fn an(&mut self, l: &Landstrich, x: f32, z: f32, d: Decke) -> (Bestand, bool) {
        let h = hash2((x * 8.0) as i32, (z * 8.0) as i32, 0x5AD);
        let n = naechste(&self.v, l.salz, x, z, (unit(h, 0), unit(h, 1)));
        let b = *self.fertig[n][match d { Decke::Nadelwald => 0, Decke::Laubwald => 1, _ => 2usize }].get_or_insert_with(|| machen(l, self.v[n], d));
        (b, luecke(&b, x, z))
    }

    /// the woods of a box in pieces: each stand's lie in rows along its own, `seite` m from one to the next; its middle, a number of its own.  Where a wood
    /// ends or a road cuts through there is none that would reach out of it far
    pub fn stuecke(&mut self, l: &Landstrich, k: [f32; 4], seite: &dyn Fn(&Bestand) -> f32, hin: &mut dyn FnMut(&Bestand, f32, f32, u32)) {
        // (is there any wood?)
        let je = 24.0f32;
        let (nx, nz) = (((k[2] - k[0]) / je) as i32 + 1, ((k[3] - k[1]) / je) as i32 + 1);
        let mut da = [false; 3];
        for i in 0..nx * nz {
            match l.fluren.decke(k[0] + (i % nx) as f32 * je, k[1] + (i / nx) as f32 * je) {
                Decke::Nadelwald => da[0] = true,
                Decke::Laubwald => da[1] = true,
                Decke::Mischwald => da[2] = true,
                _ => {}
            }
        }
        for n in 0..self.v.len() {
            for (nr, art) in [Decke::Nadelwald, Decke::Laubwald, Decke::Mischwald].into_iter().enumerate().filter(|a| da[a.0]) {
                let st = self.v[n];
                let b = *self.fertig[n][nr].get_or_insert_with(|| machen(l, st, art));
                let s = seite(&b);
                let salz = b.nr ^ (nr as u32 + 1).wrapping_mul(0x5BD1);
                let v = &self.v;
                reihen(b.mitte, b.lang, s, s, &k, WEIT, &mut |r, a| {
                    let h = hash2(a, r, salz);
                    // (every other row half a step on, each a little out of its place: from the air no pattern of rows)
                    let (p, q) = ((a as f32 + 0.5 * (r & 1) as f32 + 0.44 * (unit(h, 0) - 0.5)) * s, (r as f32 + 0.44 * (unit(h, 1) - 0.5)) * s);
                    let (x, z) = (b.mitte.0 + p * b.lang.0 - q * b.lang.1, b.mitte.1 + p * b.lang.1 + q * b.lang.0);
                    if !drin(&k, x, z) || naechste(v, l.salz, x, z, (0.25 + 0.5 * unit(h, 2), 0.25 + 0.5 * unit(h, 3))) != n {
                        return;
                    }
                    if l.fluren.decke(x, z) != art {
                        return;
                    }
                    let e = 0.30 * s;
                    if [(e, 0.0), (-e, 0.0), (0.0, e), (0.0, -e)].iter().any(|d| !l.fluren.decke(x + d.0, z + d.1).wald()) || l.netz.nah(x, z, 0.0) < 2.0 + 0.20 * s || nass(l, x, z, 0.25 * s) {
                        return;
                    }
                    hin(&b, x, z, h);
                });
            }
        }
    }
}

/// the stand a place belongs to, were it wood of this kind
pub fn bestand(l: &Landstrich, x: f32, z: f32, d: Decke) -> Bestand {
    let v = stellen(l.salz, [x, z, x, z]);
    machen(l, v[naechste(&v, l.salz, x, z, MITTE)], d)
}

fn machen(l: &Landstrich, s: Stelle, d: Decke) -> Bestand {
    use Baumart as B;
    let (x, z) = s.m;
    let b = l.landschaft.boden(x, z);
    let h = l.feld.spline(x, z);
    let platz = vom_platz(x, z) < 2700.0;
    let u = |k: u32| unit(s.nr, k);
    let n2 = hash2(s.nr as i32, 3, 0x5A7);
    // (what was planted on one hill was planted on the next: kinds and ages pass into others over some kilometre, each stand a little by itself)
    let art_nr = |k: u32| crate::lichtungen::rang(l.salz ^ 0x5AE ^ k, x, z, 1500.0, unit(n2, k));
    let v = |k: u32| unit(n2, k);
    let aue = l.wasser.fluss(x, z).is_some_and(|f| f[0] < 45.0);
    let moor = b.moor > 0.40;
    let bruch = !moor && (b.naesse > 0.62 || aue && b.naesse > 0.40);
    let sand = b.heide > 0.30 || b.guete < 0.26 && h < 420.0;
    let hoch = b.stufe >= Hoehenstufe::Almen;
    // ---- what grows there
    let nadel: [(B, f32); 4] = if platz {
        [(B::Kiefer, 0.80), (B::Birke, 0.15), (B::Fichte, 0.05), (B::Eiche, 0.0)]
    } else if moor {
        [(B::Kiefer, 0.58), (B::Birke, 0.32), (B::Fichte, 0.10), (B::Erle, 0.0)]
    } else if hoch {
        [(B::Fichte, 0.66), (B::Laerche, 0.22), (B::Kiefer, 0.07), (B::Ahorn, 0.05)]
    } else if sand {
        [(B::Kiefer, 0.84), (B::Birke, 0.09), (B::Fichte, 0.04), (B::Eiche, 0.03)]
    } else {
        // (the higher, the more spruce and fir; low down pines too)
        let kiefer = 0.36 - 0.0007 * (h - 100.0).clamp(0.0, 430.0);
        match art_nr(0) {
            w if w < kiefer => [(B::Kiefer, 0.78), (B::Fichte, 0.12), (B::Birke, 0.06), (B::Buche, 0.04)],
            w if w < kiefer + 0.09 => [(B::Laerche, 0.74), (B::Fichte, 0.16), (B::Buche, 0.10), (B::Birke, 0.0)],
            w if w > 0.90 - 0.00025 * h.clamp(0.0, 1000.0) => [(B::Tanne, 0.52), (B::Fichte, 0.34), (B::Buche, 0.14), (B::Ahorn, 0.0)],
            _ => [(B::Fichte, 0.93), (B::Tanne, 0.03), (B::Laerche, 0.02), (B::Birke, 0.02)],
        }
    };
    let laub: [(B, f32); 4] = if moor {
        [(B::Birke, 0.72), (B::Erle, 0.16), (B::Kiefer, 0.12), (B::Weide, 0.0)]
    } else if bruch {
        [(B::Erle, 0.68), (B::Birke, 0.14), (B::Esche, 0.12), (B::Weide, 0.06)]
    } else if hoch {
        [(B::Buche, 0.40), (B::Ahorn, 0.30), (B::Fichte, 0.24), (B::Laerche, 0.06)]
    } else if sand {
        [(B::Birke, 0.52), (B::Eiche, 0.34), (B::Kiefer, 0.14), (B::Buche, 0.0)]
    } else {
        let eiche = 0.46 - 0.0010 * (h - 60.0).clamp(0.0, 380.0);
        match art_nr(1) {
            w if w < eiche => [(B::Eiche, 0.66), (B::Buche, 0.18), (B::Linde, 0.08), (B::Birke, 0.08)],
            w if w > 0.90 => [(B::Birke, 0.70), (B::Eiche, 0.12), (B::Esche, 0.10), (B::Kiefer, 0.08)],
            w if w > 0.76 => [(B::Esche, 0.36), (B::Ahorn, 0.32), (B::Linde, 0.18), (B::Buche, 0.14)],
            _ => [(B::Buche, 0.90), (B::Eiche, 0.04), (B::Ahorn, 0.03), (B::Esche, 0.03)],
        }
    };
    let arten = match d {
        Decke::Laubwald => laub,
        Decke::Mischwald => {
            let m = 0.34 + 0.32 * v(2);
            let mut a = [(nadel[0].0, m), (laub[0].0, 1.0 - m - 0.14), (nadel[1].0, 0.05), (laub[1].0, 0.09)];
            if a[1].1 > a[0].1 {
                a.swap(0, 1);
            }
            a
        }
        _ => nadel,
    };
    let art = arten[0].0;
    // ---- how old it is.  (Of what grows of itself on poor or wet ground hardly any was planted)
    let wild = moor || bruch || hoch || sand && art == B::Birke;
    // (where all of it is young lies a clearing: lichtungen)
    let alter = match crate::lichtungen::rang(l.salz ^ 0x5AF, x, z, 760.0, u(2)) {
        w if w < 0.06 && art != B::Laerche => Alter::Dickung,
        w if w < if art.nadel() { 0.40 } else { 0.30 } => Alter::Stangen,
        w if w < 0.72 => Alter::Baumholz,
        _ => Alter::Altholz,
    };
    let alter = if d == Decke::Kahlschlag { Alter::Kultur } else if platz { Alter::Baumholz } else { alter };
    let anteil = match alter {
        Alter::Kultur => 0.055 + 0.035 * u(3),
        // (seen from the air lower ones are gone long before the wood about them: a thicket would be a hole in it)
        Alter::Dickung => 0.29 + 0.07 * u(3),
        // (pines and birches never grow as high as the others: lower than ten metres their crowns would leave most of the dark ground open)
        Alter::Stangen if matches!(art, B::Kiefer | B::Birke | B::Erle) => 0.60 + 0.08 * u(3),
        Alter::Stangen => 0.52 + 0.09 * u(3),
        Alter::Baumholz => 0.70 + 0.14 * u(3),
        Alter::Altholz => 0.92 + 0.13 * u(3),
    };
    let grund = if platz { 0.93 } else if moor { 0.40 + 0.14 * v(3) } else if b.stufe == Hoehenstufe::Fels { 0.34 } else if hoch { 0.60 + 0.12 * v(3) } else { 0.84 + 0.30 * b.guete };
    let voll_hoch = voll(art) * grund;
    // ---- how close they stand
    let (mut je, wirr, mut gasse, streut): (f32, f32, i32, f32) = match (alter, art.nadel()) {
        (Alter::Kultur, _) => (2.5, 0.25, 0, 0.35),
        (Alter::Dickung, true) => (2.6, 0.62, 9, 0.17),
        (Alter::Dickung, false) => (2.9, 0.75, 0, 0.18),
        (Alter::Stangen, true) => (3.3, 0.56, 9, 0.14),
        (Alter::Stangen, false) => (3.9, 0.80, 8, 0.18),
        (Alter::Baumholz, true) => (4.5, 0.74, 8, 0.13),
        (Alter::Baumholz, false) => (5.7, 0.92, 0, 0.14),
        (Alter::Altholz, true) => (6.3, 0.86, 0, 0.12),
        (Alter::Altholz, false) => (7.8, 1.0, 0, 0.12),
    };
    // (from the air no country is hatched: one stand in four has its lanes still open)
    if u(4) > 0.26 {
        gasse = 0;
    }
    if art == B::Eiche && alter >= Alter::Baumholz {
        je *= 1.10;
    }
    if art == B::Kiefer && alter >= Alter::Baumholz {
        je *= 1.06;
    }
    // (birches have narrow crowns)
    if art == B::Birke && alter == Alter::Baumholz {
        je *= 0.86;
    }
    let mut luecken = match alter { Alter::Altholz => 0.10 + 0.12 * v(3), Alter::Baumholz => 0.05, Alter::Stangen => 0.02, _ => 0.04 };
    if wild {
        (gasse, luecken) = (0, luecken + 0.10);
        je = if moor { 5.2 } else if hoch { je.max(5.6) } else { je.max(if alter == Alter::Stangen { 3.6 } else { 4.4 }) };
    }
    let (wirr, streut) = if wild { (1.0, streut + 0.14) } else { (wirr, streut) };
    // ---- what grows under them
    let licht = match art { B::Eiche | B::Kiefer | B::Birke | B::Laerche | B::Esche | B::Erle => 1.0, B::Buche | B::Linde => 0.45, _ => 0.35 };
    let unter: f32 = match alter { Alter::Altholz => 0.50 * licht + 0.14, Alter::Baumholz => 0.36 * licht - 0.03, Alter::Stangen => 0.10 * licht - 0.04, _ => 0.05 } * if sand || moor { 0.7 } else { 1.0 };
    let unterart = match art {
        _ if moor => [B::Birke, B::Kiefer],
        _ if bruch => [B::Strauch, B::Erle],
        B::Kiefer => if v(1) < 0.5 { [B::Wacholder, B::Kiefer] } else { [B::Strauch, B::Fichte] },
        B::Eiche | B::Esche => [B::Hasel, B::Buche],
        B::Buche => [B::Buche, B::Buche],
        B::Fichte | B::Tanne | B::Laerche => if v(1) < 0.4 { [B::Buche, B::Fichte] } else { [B::Fichte, B::Fichte] },
        _ => [B::Strauch, B::Hasel],
    };
    let boden = match (art, alter) {
        _ if bruch || moor && b.naesse > 0.6 => Waldboden::Bruch,
        _ if moor || sand => Waldboden::Beeren,
        (_, Alter::Kultur) => Waldboden::Gras,
        (B::Buche | B::Linde, _) => Waldboden::Laub,
        (B::Fichte | B::Tanne, Alter::Dickung | Alter::Stangen) => Waldboden::Nadeln,
        (B::Fichte | B::Tanne, _) => if v(2) < 0.35 { Waldboden::Nadeln } else if v(2) < 0.62 { Waldboden::Beeren } else { Waldboden::Farn },
        (B::Kiefer | B::Laerche, _) => if v(2) < 0.55 { Waldboden::Gras } else { Waldboden::Beeren },
        _ => if v(2) < 0.45 { Waldboden::Laub } else { Waldboden::Farn },
    };
    // (rows run as the land about them lies, some across)
    let w = 3.0 * grad(x / 2600.0, z / 2600.0, l.salz ^ 0x5A8) + if v(0) < 0.3 { 1.5708 } else { 0.0 };
    let (sn, cs) = sin_cos(w);
    Bestand {
        mitte: s.m,
        lang: (cs, sn),
        nr: s.nr,
        alter,
        arten,
        je,
        quer: je * if gasse > 0 { 1.10 } else { 1.0 },
        wirr,
        gasse,
        hoch: voll_hoch * anteil,
        streut,
        unter: unter.max(0.0),
        unterart,
        tot: match alter { Alter::Altholz => 0.035, Alter::Baumholz => 0.012, Alter::Stangen => 0.02, _ => 0.0 } * if wild { 2.5 } else { 1.0 },
        luecken,
        boden,
    }
}

/// how open the ground is there (> 0: no tree stands)
fn luecke(b: &Bestand, x: f32, z: f32) -> bool {
    b.luecken > 0.0 && 0.5 + 0.62 * grad(x / 31.0, z / 31.0, b.nr ^ 0x71) < b.luecken * 1.7 - 0.10
}

/// the places of a lattice of `je` x `quer` m along `lang` about `m` that may lie in a box; row, number in it
fn reihen(m: P, lang: P, je: f32, quer: f32, k: &[f32; 4], weit: f32, f: &mut dyn FnMut(i32, i32)) {
    let (mut u, mut v) = ((f32::MAX, f32::MIN), (f32::MAX, f32::MIN));
    for (x, z) in [(k[0], k[1]), (k[2], k[1]), (k[2], k[3]), (k[0], k[3])] {
        let (dx, dz) = (x - m.0, z - m.1);
        let (a, b) = (dx * lang.0 + dz * lang.1, dz * lang.0 - dx * lang.1);
        u = (u.0.min(a), u.1.max(a));
        v = (v.0.min(b), v.1.max(b));
    }
    let r = |t: (f32, f32), je: f32| (floor_i(t.0.max(-weit) / je) - 1, floor_i(t.1.min(weit) / je) + 2);
    let ((a0, a1), (b0, b1)) = (r(u, je), r(v, quer));
    for b in b0..=b1 {
        for a in a0..=a1 {
            f(b, a);
        }
    }
}

fn drin(k: &[f32; 4], x: f32, z: f32) -> bool {
    x >= k[0] && x < k[2] && z >= k[1] && z < k[3]
}

/// one place in each square of `je` m over the whole land: its number, where it lies
fn gitter(k: &[f32; 4], je: f32, salz: u32, f: &mut dyn FnMut(u32, f32, f32)) {
    for b in floor_i(k[1] / je)..=floor_i(k[3] / je) {
        for a in floor_i(k[0] / je)..=floor_i(k[2] / je) {
            let h = hash2(a, b, salz);
            let (x, z) = ((a as f32 + 0.06 + 0.88 * unit(h, 0)) * je, (b as f32 + 0.06 + 0.88 * unit(h, 1)) * je);
            if drin(k, x, z) {
                f(hash2(h as i32, b, 0x5B1), x, z);
            }
        }
    }
}

fn waehlen(arten: &[(Baumart, f32); 4], mut w: f32) -> Baumart {
    for a in arten {
        w -= a.1;
        if w < 0.0 {
            return a.0;
        }
    }
    arten[0].0
}

/// `rand`: the trees at the woods' edges alone
fn waelder(l: &Landstrich, k: &[f32; 4], u: &Umfeld, rand: bool, hin: &mut dyn FnMut(Baum)) {
    let v = stellen(l.salz, *k);
    let art_von = |d: Decke| match d { Decke::Nadelwald => 0, Decke::Laubwald => 1, _ => 2usize };
    for (n, s) in v.iter().enumerate() {
        // (too far away for any of its ground to lie in the box)
        let (dx, dz) = ((k[0] - s.m.0).max(s.m.0 - k[2]).max(0.0), (k[1] - s.m.1).max(s.m.1 - k[3]).max(0.0));
        if dx * dx + dz * dz > WEIT * WEIT {
            continue;
        }
        let mut fertig: [Option<Bestand>; 3] = [None; 3];
        let mut von = |d: Decke| *fertig[art_von(d)].get_or_insert_with(|| machen(l, *s, d));
        // (the raster of a stand is one, whatever kind of wood a place in it is)
        for art in [Decke::Nadelwald, Decke::Laubwald, Decke::Mischwald] {
            if !u.decke.contains(&art) {
                continue;
            }
            let b = von(art);
            let salz = b.nr ^ (art as u32).wrapping_mul(0x9E3B);
            reihen(b.mitte, b.lang, b.je, b.quer, k, WEIT, &mut |r, a| {
                if b.gasse > 0 && r.rem_euclid(b.gasse) == 0 {
                    return;
                }
                let h = hash2(a, r, salz);
                let w = b.wirr * 0.92;
                let (p, q) = ((a as f32 + w * (unit(h, 0) - 0.5) + 0.12 * (unit(h, 2) - 0.5)) * b.je, (r as f32 + w * (unit(h, 1) - 0.5) + 0.06 * (unit(h, 3) - 0.5)) * b.quer);
                let (x, z) = (b.mitte.0 + p * b.lang.0 - q * b.lang.1, b.mitte.1 + p * b.lang.1 + q * b.lang.0);
                if !drin(k, x, z) || rand && !u.rand(x, z) || am_platz(x, z) {
                    return;
                }
                if naechste(&v, l.salz, x, z, (unit(h, 2), unit(h, 3))) != n || l.fluren.decke(x, z) != art || luecke(&b, x, z) || !u.frei(x, z, 0.0) || nass(l, x, z, 1.2) {
                    return;
                }
                let h2 = hash2(r, a, salz ^ 0x5B7);
                // (kinds stand in groups)
                let gruppe = (0.5 + 0.55 * grad(x / 19.0, z / 19.0, b.nr ^ 0x73)).clamp(0.0, 0.999);
                let mut kind = waehlen(&b.arten, if unit(h2, 0) < 0.6 { gruppe } else { unit(h2, 1) });
                let mut wuchs = if b.alter <= Alter::Dickung { Wuchs::Jung } else { Wuchs::Bestand };
                let mut hoch = b.hoch * voll(kind) / voll(b.arten[0].0) * (1.0 + b.streut * (2.0 * unit(h2, 2) - 1.0));
                if b.alter > Alter::Dickung && u.rand(x, z) {
                    // ---- the wood's edge: crowns to the ground, broad-leaved trees before the conifers
                    wuchs = Wuchs::Frei;
                    hoch *= 0.80 + 0.14 * unit(h2, 3);
                    if kind.nadel() && unit(h2, 1) < 0.30 && l.feld.spline(x, z) < 900.0 {
                        kind = if unit(h2, 0) < 0.5 { Baumart::Birke } else { Baumart::Eiche };
                        hoch = hoch.min(0.72 * voll(kind));
                    }
                } else if unit(h2, 3) < b.tot {
                    (wuchs, hoch) = (Wuchs::Tot, hoch * (0.45 + 0.5 * unit(h2, 1)));
                }
                hin(baum(x, z, hoch, kind, wuchs, h2));
            });
        }
    }
    if rand {
        return;
    }
    // ---- the lower storey, and bushes along the wood's edge
    let mut fertig: Vec<[Option<Bestand>; 3]> = alloc::vec![[None; 3]; v.len()];
    gitter(k, 3.1, l.salz ^ 0x5B2, &mut |h, x, z| {
        if am_platz(x, z) {
            return;
        }
        let d = l.fluren.decke(x, z);
        if !d.wald() {
            return;
        }
        let n = naechste(&v, l.salz, x, z, (unit(h, 2), unit(h, 3)));
        let b = *fertig[n][art_von(d)].get_or_insert_with(|| machen(l, v[n], d));
        let rand = u.rand(x, z);
        // (the wood's coat: outermost bush by bush with hardly a gap, behind them hazels and young trees up to the crowns.  A gap here and there, where cattle
        // or the wind got in)
        let ganz_aussen = rand && [(4.5, 0.0), (-4.5, 0.0), (0.0, 4.5), (0.0, -4.5), (3.2, 3.2), (-3.2, 3.2), (3.2, -3.2), (-3.2, -3.2)].iter().any(|q| !l.fluren.decke(x + q.0, z + q.1).wald());
        let loch = rand && grad(x / 27.0, z / 27.0, l.salz ^ 0x5B9) > 0.42;
        let dicht = if rand { if loch { 0.12 } else if ganz_aussen { 0.90 } else { 0.52 } } else { b.unter * (0.35 + 1.5 * (0.5 + 0.9 * grad(x / 23.0, z / 23.0, b.nr ^ 0x75)).clamp(0.0, 1.0)) };
        if unit(h, 0) >= dicht || vom_platz(x, z) < 2300.0 && !rand || !u.frei(x, z, if rand { 0.6 } else { 0.3 }) || nass(l, x, z, 1.0) {
            return;
        }
        let hoch = l.feld.spline(x, z) > 1150.0;
        let art = if rand && !hoch {
            match unit(h, 1) {
                w if ganz_aussen => if w < 0.62 { Baumart::Strauch } else { Baumart::Hasel },
                w if w < 0.25 => Baumart::Strauch,
                w if w < 0.68 => Baumart::Hasel,
                _ => if b.arten[0].0.nadel() { b.arten[0].0 } else { Baumart::Buche },
            }
        } else {
            b.unterart[usize::from(unit(h, 1) < 0.35)]
        };
        let gr = match art {
            _ if rand && !matches!(art, Baumart::Strauch | Baumart::Hasel) => (2.5 + 5.0 * unit(h, 2)).min(0.55 * b.hoch),
            Baumart::Strauch | Baumart::Hasel | Baumart::Wacholder => voll(art) * (0.45 + 0.60 * unit(h, 2)),
            // (young trees of all sizes under the old ones)
            _ => (0.8 + 4.6 * unit(h, 2) * unit(h, 3)).min(0.45 * b.hoch),
        };
        hin(baum(x, z, gr, art, Wuchs::Jung, h));
    });
}

// ---- the open land

/// how much hedges, rows, lone trees a stretch of land has (0 .. 1): some cleared all of it away for their large fields
fn heckenland(l: &Landstrich, x: f32, z: f32) -> f32 {
    let b = l.landschaft.boden(x, z);
    (0.62 - 0.55 * b.guete + 0.8 * fbm(x / 6200.0, z / 6200.0, l.salz ^ 0x5C1, 2)).clamp(0.04, 1.0)
}

fn alleen(l: &Landstrich, k: &[f32; 4], u: &Umfeld, hin: &mut dyn FnMut(Baum)) {
    use Baumart as B;
    for n in l.netz.korb.kasten(weiter(*k, 16.0)) {
        let t = &l.netz.stuecke[n as usize];
        if !matches!(t.klasse, Klasse::Haupt | Klasse::Neben | Klasse::Weg) || t.bruecke || t.tunnel {
            continue;
        }
        let lang = lang_von(t.a, t.b);
        if lang < 3.0 {
            continue;
        }
        let m = ((t.a.0 + t.b.0) * 0.5, (t.a.1 + t.b.1) * 0.5);
        // (whole stretches of a road have trees, each stretch its kind)
        let da = grad(m.0 / 1500.0, m.1 / 1500.0, l.salz ^ 0x5C3) + match t.klasse { Klasse::Haupt => 0.02, Klasse::Neben => -0.02, _ => -0.22 };
        if da < 0.06 {
            continue;
        }
        let art = match (0.5 + 0.75 * grad(m.0 / 2300.0, m.1 / 2300.0, l.salz ^ 0x5C4)).clamp(0.0, 0.999) {
            w if w < 0.24 => B::Linde,
            w if w < 0.42 => B::Ahorn,
            w if w < 0.54 => B::Birke,
            w if w < 0.68 => B::Apfel,
            w if w < 0.80 => B::Esche,
            w if w < 0.90 => B::Kastanie,
            _ => B::Pappel,
        };
        let je = if art.obst() { 9.0 } else { 11.0 };
        let zahl = (lang / je + 0.5) as i32;
        let q = ((t.b.0 - t.a.0) / lang, (t.b.1 - t.a.1) / lang);
        for i in 0..zahl {
            for s in [-1.0f32, 1.0] {
                let w = (i as f32 + 0.5) / zahl as f32 * lang;
                let ab = t.klasse.halb() + abstand(t.klasse) + 0.35;
                let (x, z) = (t.a.0 + q.0 * w - q.1 * s * ab, t.a.1 + q.1 * w + q.0 * s * ab);
                if !drin(k, x, z) || am_platz(x, z) {
                    continue;
                }
                let h = hash2((x * 4.0) as i32, (z * 4.0) as i32, l.salz ^ 0x5C5);
                // (one or the other is gone; on one side only where the row is thin)
                if unit(h, 0) < 0.10 || da < 0.12 && (s > 0.0) == (n % 7 < 3) || !matches!(l.fluren.decke(x, z), Decke::Feld | Decke::Wiese | Decke::Heide) || !u.frei(x, z, 0.0) || nass(l, x, z, 1.5) {
                    continue;
                }
                hin(baum(x, z, voll(art) * (0.62 + 0.22 * unit(h, 1)), art, Wuchs::Frei, h));
            }
        }
    }
}

/// alders, willows, ashes along streams and rivers; poplars where a river has room
fn ufer(l: &Landstrich, k: &[f32; 4], u: &Umfeld, hin: &mut dyn FnMut(Baum)) {
    use Baumart as B;
    for n in l.wasser.korb.kasten(weiter(*k, 30.0)) {
        let t = &l.wasser.laeufe[n as usize];
        let lang = lang_von(t.a, t.b);
        let halb = 0.5 * (t.halb[0] + t.halb[1]);
        if lang < 1.0 || l.wasser.laufarten[n as usize].kiesbett {
            continue;
        }
        let m = ((t.a.0 + t.b.0) * 0.5, (t.a.1 + t.b.1) * 0.5);
        let hoehe = l.feld.spline(m.0, m.1);
        if hoehe > 1250.0 {
            continue;
        }
        let q = ((t.b.0 - t.a.0) / lang, (t.b.1 - t.a.1) / lang);
        let je = 4.6;
        let zahl = (lang / je + unit(hash2(n as i32, 5, 0x5D0), 0)) as i32;
        for i in 0..zahl {
            for s in [-1.0f32, 1.0] {
                let h = hash2(n as i32 * 64 + i, s as i32, l.salz ^ 0x5D1);
                let w = (i as f32 + unit(h, 0)) / zahl as f32 * lang;
                let ab = halb + 1.3 + 3.4 * unit(h, 1) * unit(h, 1) + if halb > 8.0 { 2.0 } else { 0.0 };
                let (x, z) = (t.a.0 + q.0 * w - q.1 * s * ab, t.a.1 + q.1 * w + q.0 * s * ab);
                if !drin(k, x, z) || am_platz(x, z) {
                    continue;
                }
                // (groups with gaps between them, each bank its own)
                let da = 0.46 + 0.62 * grad(x / 130.0, z / 130.0, l.salz ^ 0x5D2 ^ (s as i32 as u32)) + 0.30 * grad(x / 34.0, z / 34.0, l.salz ^ 0x5D3);
                if unit(h, 2) >= da || !matches!(l.fluren.decke(x, z), Decke::Feld | Decke::Wiese | Decke::Heide | Decke::Moor | Decke::Kahlschlag) || !u.frei(x, z, 0.0) || nass(l, x, z, 0.5) {
                    continue;
                }
                let v = unit(h, 3);
                let h2 = hash2(h as i32, 9, 0x5D4);
                let (art, gr) = if v < 0.34 { (B::Strauch, 0.6 + 0.8 * unit(h2, 0)) } else if v < 0.66 { (B::Erle, 0.45 + 0.35 * unit(h2, 0)) } else if v < 0.82 { (B::Weide, 0.6 + 0.5 * unit(h2, 0)) } else if v < 0.92 || halb < 5.0 || hoehe > 300.0 { (B::Esche, 0.45 + 0.35 * unit(h2, 0)) } else { (B::Pappel, 0.7 + 0.3 * unit(h2, 0)) };
                hin(baum(x, z, voll(art) * gr, art, Wuchs::Frei, h2));
            }
        }
    }
}

/// how much a ring turns at one of its corners (0: it goes straight on .. 2: back)
fn ecke(e: &[P], i: usize) -> f32 {
    let (v, m, n) = (e[(i + e.len() - 1) % e.len()], e[i], e[(i + 1) % e.len()]);
    1.0 - ((m.0 - v.0) * (n.0 - m.0) + (m.1 - v.1) * (n.1 - m.1)) / (lang_von(v, m) * lang_von(m, n)).max(0.01)
}

/// orchards, trees on pastures, hedges along the edges of fields
fn fluren(l: &Landstrich, k: &[f32; 4], u: &Umfeld, hin: &mut dyn FnMut(Baum)) {
    use Baumart as B;
    for n in l.fluren.korb.kasten(weiter(*k, 2.0)) {
        let f = &l.fluren.felder[n as usize];
        let e = l.fluren.ecken(f);
        let m = geo::schwerpunkt(e);
        if f.frucht == Frucht::Obstwiese {
            let nr = hash2(m.0 as i32, m.1 as i32, l.salz ^ 0x5E1);
            let art = [B::Apfel, B::Apfel, B::Kirsche, B::Birne][(nr >> 9 & 3) as usize];
            reihen(m, f.reihe, 8.0, 8.6, k, 900.0, &mut |r, a| {
                let h = hash2(a, r, nr);
                let (p, q) = ((a as f32 + 0.10 * (unit(h, 0) - 0.5)) * 8.0, (r as f32 + 0.10 * (unit(h, 1) - 0.5)) * 8.6);
                let (x, z) = (m.0 + p * f.reihe.0 - q * f.reihe.1, m.1 + p * f.reihe.1 + q * f.reihe.0);
                if drin(k, x, z) && crate::umriss::innen(e, x, z) && unit(h, 2) > 0.08 && !am_platz(x, z) && u.frei(x, z, 0.3) && !nass(l, x, z, 1.5) && l.fluren.decke(x, z) != Decke::Ort {
                    let art = if unit(h, 3) < 0.12 { B::Birne } else { art };
                    hin(baum(x, z, voll(art) * (0.62 + 0.45 * unit(h, 2)), art, Wuchs::Frei, h));
                }
            });
        }
        // ---- its edges: where the next field does not begin right there lies a strip of grass; some have a hedge on it
        if matches!(f.frucht, Frucht::Heide | Frucht::Moor | Frucht::Brache) {
            continue;
        }
        let dreh = if geo::flaeche(e) > 0.0 { 1.0 } else { -1.0 };
        for i in 0..e.len() {
            let (a, b) = (e[i], e[(i + 1) % e.len()]);
            let lang = lang_von(a, b);
            let kk = weiter([a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)], 3.0);
            if lang < 7.0 || !schneidet(&kk, k) {
                continue;
            }
            // (a side that bends with its road is one side: all of it has a hedge or none)
            let mut von = i;
            for _ in 0..e.len() {
                let vor = (von + e.len() - 1) % e.len();
                if ecke(e, von) > 0.45 || vor == i {
                    break;
                }
                von = vor;
            }
            let nr = hash2((e[von].0 * 2.0) as i32, (e[von].1 * 2.0) as i32, l.salz ^ 0x5E2);
            let mm = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
            // (none on the large fields of the plains, every other one in a country of blocks by the sea; a strip of grass between two fields was mostly left for
            // the hedge on it)
            let q = ((b.0 - a.0) / lang, (b.1 - a.1) / lang);
            let aus = (q.1 * dreh, -q.0 * dreh);
            let hecken = crate::flur::hecken(&l.landschaft, l.salz, e[von].0, e[von].1);
            let rain = l.fluren.feld(mm.0 + aus.0 * 6.5, mm.1 + aus.1 * 6.5).is_some_and(|f| f.zahl > 0) && l.fluren.pfad(mm.0 + aus.0 * 2.4, mm.1 + aus.1 * 2.4) > 2.0;
            if unit(nr, 0) > if rain { 0.30 + 0.60 * hecken } else { hecken * (0.65 + 0.5 * heckenland(l, e[von].0, e[von].1)) } {
                continue;
            }
            if l.fluren.feld(mm.0 + aus.0 * 1.6, mm.1 + aus.1 * 1.6).is_some() || !matches!(l.fluren.decke(mm.0 + aus.0 * 9.0, mm.1 + aus.1 * 9.0), Decke::Feld | Decke::Wiese) {
                continue;
            }
            // (a whole hedge, or a row of trees with a bush here and there)
            let baeume = unit(nr, 1) < 0.35;
            let je = if baeume { 5.5 } else { 1.9 };
            let zahl = (lang / je) as i32;
            for j in 0..zahl {
                let h = hash2(j, i as i32, nr);
                let w = (j as f32 + 0.2 + 0.6 * unit(h, 0)) * je;
                let ab = 0.15 + 0.9 * unit(h, 1);
                let (x, z) = (a.0 + q.0 * w + aus.0 * ab, a.1 + q.1 * w + aus.1 * ab);
                // (none inside a wood that its far end reaches into: there the wood has its own trees, and who asks for a box of nothing but wood would not
                // find it)
                if !drin(k, x, z) || am_platz(x, z) || !u.frei(x, z, 0.2) || nass(l, x, z, 1.0) || l.fluren.decke(x, z).wald() || 0.62 + 0.7 * grad(x / 44.0, z / 44.0, nr) < unit(h, 2) * 0.55 {
                    continue;
                }
                let v = unit(h, 3);
                let h2 = hash2(h as i32, 7, 0x5E3);
                let (art, gr) = if baeume {
                    if v < 0.25 { (B::Strauch, 0.8 + 0.5 * unit(h2, 0)) } else { ([B::Eiche, B::Ahorn, B::Birne, B::Esche][(nr >> 20 & 3) as usize], 0.45 + 0.35 * unit(h2, 0)) }
                } else if v < 0.60 {
                    (B::Strauch, 0.6 + 0.65 * unit(h2, 0))
                } else if v < 0.93 {
                    (B::Hasel, 0.55 + 0.5 * unit(h2, 0))
                } else {
                    ([B::Eiche, B::Ahorn, B::Kirsche, B::Birke][(h2 >> 20 & 3) as usize], 0.4 + 0.35 * unit(h2, 0))
                };
                hin(baum(x, z, voll(art) * gr, art, Wuchs::Frei, h2));
            }
        }
    }
    // ---- an old tree on the corner where fields meet
    for n in l.fluren.korb.kasten(weiter(*k, 6.0)) {
        let f = &l.fluren.felder[n as usize];
        if matches!(f.frucht, Frucht::Heide | Frucht::Moor | Frucht::Brache | Frucht::Wein | Frucht::Hopfen) {
            continue;
        }
        for (i, p) in l.fluren.ecken(f).iter().enumerate() {
            let h = hash2((p.0 * 2.0) as i32, (p.1 * 2.0) as i32, l.salz ^ 0x5E7);
            if unit(h, 0) > 0.085 || ecke(l.fluren.ecken(f), i) < 0.6 {
                continue;
            }
            let hecken = crate::flur::hecken(&l.landschaft, l.salz, p.0, p.1);
            let (x, z) = (p.0 + 1.6 * (unit(h, 1) - 0.5), p.1 + 1.6 * (unit(h, 2) - 0.5));
            // (whichever of the fields that meet there has it: the first that asks for this corner, by its place)
            if unit(h, 3) > 0.25 + 0.9 * hecken || !drin(k, x, z) || am_platz(x, z) || !matches!(l.fluren.decke(x, z), Decke::Feld | Decke::Wiese) || l.fluren.korb.an(p.0, p.1).iter().any(|m| *m < n && l.fluren.ecken(&l.fluren.felder[*m as usize]).iter().any(|q| lang_von(*q, *p) < 0.4)) || !u.frei(x, z, 0.8) || nass(l, x, z, 2.0) {
                continue;
            }
            let hoehe = l.feld.spline(x, z);
            if hoehe > 1100.0 {
                continue;
            }
            let h = hash2(h as i32, 5, 0x5E8);
            let art = match unit(h, 0) { w if w < 0.40 => B::Eiche, w if w < 0.62 => B::Linde, w if w < 0.76 => B::Birne, w if w < 0.88 => B::Ahorn, _ => B::Esche };
            hin(baum(x, z, voll(art) * (0.62 + 0.26 * unit(h, 1)), art, Wuchs::Frei, h));
        }
    }
    // ---- on pastures for the cattle's shade: one with a broad crown, or a few together; hardly ever one left standing in a field
    gitter(&weiter(*k, 14.0), 74.0, l.salz ^ 0x5E5, &mut |h, x, z| {
        let v = unit(h, 0);
        if v > 0.40 || !matches!(l.fluren.decke(x, z), Decke::Feld | Decke::Wiese) {
            return;
        }
        let hoehe = l.feld.spline(x, z);
        let p = match l.fluren.feld(x, z).map(|f| f.frucht) {
            Some(Frucht::Weide) => 0.36,
            Some(Frucht::Wiese | Frucht::Heu | Frucht::Klee) => 0.11,
            Some(Frucht::Obstwiese | Frucht::Wein | Frucht::Hopfen) => 0.0,
            Some(_) => 0.004,
            None => 0.10,
        } * (0.5 + heckenland(l, x, z));
        if v >= p || hoehe > 1580.0 {
            return;
        }
        let w = unit(h, 1);
        let art = if hoehe > 950.0 { if w < 0.6 { B::Fichte } else { B::Ahorn } } else if w < 0.42 { B::Eiche } else if w < 0.60 { B::Linde } else if w < 0.72 { B::Ahorn } else if w < 0.82 { B::Buche } else if w < 0.92 { B::Birne } else { B::Birke };
        let zahl = match unit(h, 2) { w if w < 0.55 => 1, w if w < 0.80 => 2, w if w < 0.93 => 3, _ => 5 };
        for i in 0..zahl {
            let g = hash2(h as i32, i, 0x5E9);
            // (round the first one, some metres off)
            let weit = if i == 0 { 0.0 } else { 5.0 + 6.5 * unit(g, 0) };
            let (sn, cs) = sin_cos(6.2832 * unit(g, 1));
            let (x, z) = (x + weit * cs, z + weit * sn);
            if !drin(k, x, z) || am_platz(x, z) || !matches!(l.fluren.decke(x, z), Decke::Feld | Decke::Wiese) || !u.frei(x, z, 1.5) || nass(l, x, z, 3.0) {
                continue;
            }
            let gr = if i == 0 { 0.66 + 0.30 * unit(g, 2) } else { 0.38 + 0.42 * unit(g, 2) };
            hin(baum(x, z, voll(art) * gr * if hoehe > 1250.0 { 0.6 } else { 1.0 }, art, Wuchs::Frei, g));
            // (under it what the cattle do not eat)
            if i == 0 && unit(g, 3) < 0.35 {
                let (bx, bz) = (x + 1.8 * cs + 1.0, z - 1.6 * sn);
                if drin(k, bx, bz) && !am_platz(bx, bz) && matches!(l.fluren.decke(bx, bz), Decke::Feld | Decke::Wiese) && u.frei(bx, bz, 0.8) && !nass(l, bx, bz, 1.5) {
                    hin(baum(bx, bz, voll(B::Strauch) * (0.5 + 0.4 * unit(g, 2)), B::Strauch, Wuchs::Frei, hash2(g as i32, 3, 0x5EA)));
                }
            }
        }
    });
}

/// a field reaches into a heath or a bog there: no tree of theirs stands in it
fn bestellt(l: &Landstrich, x: f32, z: f32) -> bool {
    l.fluren.feld(x, z).is_some_and(|f| f.zahl > 0 && !matches!(f.frucht, Frucht::Heide | Frucht::Moor | Frucht::Brache | Frucht::Weide | Frucht::Wiese))
}

/// what stands in a clearing: bushes and young trees where it begins, what its kind leaves or plants inside
fn lichtung(l: &Landstrich, li: &Lichtung, k: &[f32; 4], u: &Umfeld, hin: &mut dyn FnMut(Baum)) {
    use Baumart as B;
    let r = li.weit() + 10.0;
    let k = [k[0].max(li.mitte.0 - r), k[1].max(li.mitte.1 - r), k[2].min(li.mitte.0 + r), k[3].min(li.mitte.1 + r)];
    if k[0] >= k[2] || k[1] >= k[3] {
        return;
    }
    // (the wood gives the seed: what stands round it)
    let b = l.landschaft.boden(li.mitte.0, li.mitte.1);
    let nadel = l.fluren.wald_um(li) == Decke::Nadelwald;
    let frei = |x: f32, z: f32, ab: f32| !am_platz(x, z) && l.fluren.lichtung(x, z).is_some_and(|q| q.wurf == li.wurf) && !l.fluren.decke(x, z).wald() && u.frei(x, z, ab) && !nass(l, x, z, 1.0);
    if li.art == Lichtart::Kultur {
        // ---- rows of spruces, or of oaks and maples
        let art = if nadel || li.wurf & 3 == 0 { B::Fichte } else { [B::Eiche, B::Ahorn, B::Buche, B::Laerche][(li.wurf >> 4 & 3) as usize] };
        let gross = 0.5 + 1.3 * unit(li.wurf, 7);
        reihen(li.mitte, li.hin, 1.9, 2.6, &k, r, &mut |q, a| {
            let h = hash2(a, q, li.wurf);
            let (p, s) = ((a as f32 + 0.22 * (unit(h, 0) - 0.5)) * 1.9, (q as f32 + 0.12 * (unit(h, 1) - 0.5)) * 2.6);
            let (x, z) = (li.mitte.0 + p * li.hin.0 - s * li.hin.1, li.mitte.1 + p * li.hin.1 + s * li.hin.0);
            if drin(&k, x, z) && unit(h, 2) > 0.14 && li.tiefe(x, z) > 3.0 && frei(x, z, 0.3) {
                hin(baum(x, z, gross * (0.75 + 0.5 * unit(h, 3)), art, Wuchs::Jung, h));
            }
        });
    }
    gitter(&k, 3.0, l.salz ^ 0x5F5 ^ li.wurf, &mut |h, x, z| {
        let t = li.tiefe(x, z);
        if t <= 0.0 {
            return;
        }
        let (w, g) = (unit(h, 0), unit(h, 1));
        // (the wood creeps in from its edge, in tufts)
        let saum = (1.0 - t / 11.0).max(0.0) * (0.5 + 0.9 * grad(x / 17.0, z / 17.0, li.wurf ^ 0x21)).clamp(0.0, 1.0) * if li.art == Lichtart::Kultur { 0.5 } else { 0.8 };
        let jung = if nadel { [B::Fichte, B::Birke, B::Kiefer] } else { [B::Buche, B::Birke, B::Hasel] };
        if w < saum {
            if frei(x, z, 0.4) {
                let art = if g < 0.42 { B::Strauch } else { jung[(h >> 6) as usize % 3] };
                hin(baum(x, z, if art == B::Strauch { 0.8 + 1.4 * unit(h, 2) } else { 1.0 + 4.5 * unit(h, 2) * unit(h, 3) }, art, Wuchs::Jung, h));
            }
            return;
        }
        let w = w - saum;
        let steht: Option<(B, f32, Wuchs)> = match li.art {
            // (an old oak or two in the meadow)
            Lichtart::Wildwiese if w < 0.0035 && t > 8.0 => Some((if b.guete > 0.35 { B::Eiche } else { B::Birke }, 0.55 + 0.3 * g, Wuchs::Frei)),
            Lichtart::Kuppe if w < 0.012 => Some((if g < 0.6 { B::Kiefer } else { B::Birke }, 0.24 + 0.3 * unit(h, 2), Wuchs::Frei)),
            Lichtart::Kuppe if w < 0.055 => Some((B::Wacholder, 0.4 + 0.6 * g, Wuchs::Jung)),
            // (a tree in a hundred was left for its seed; brambles, birches come first)
            Lichtart::Kahlschlag if w < 0.010 => Some((if nadel { B::Kiefer } else { B::Buche }, 0.80 + 0.15 * g, Wuchs::Bestand)),
            Lichtart::Kahlschlag if w < 0.010 + 0.16 * (0.5 + grad(x / 14.0, z / 14.0, li.wurf ^ 0x22)) => Some((if g < 0.6 { B::Strauch } else { B::Birke }, if g < 0.6 { 0.3 + 0.4 * unit(h, 2) } else { 0.04 + 0.08 * unit(h, 2) }, Wuchs::Jung)),
            // (some stood it, broken or whole)
            Lichtart::Windwurf if w < 0.022 => Some((if nadel { B::Fichte } else { B::Buche }, 0.35 + 0.5 * g, if g < 0.6 { Wuchs::Tot } else { Wuchs::Bestand })),
            Lichtart::Windwurf if w < 0.10 => Some((jung[(h >> 6) as usize % 3], 0.05 + 0.12 * unit(h, 2), Wuchs::Jung)),
            _ => None,
        };
        if let Some((art, gr, wuchs)) = steht && frei(x, z, 0.4) {
            hin(baum(x, z, voll(art) * gr, art, wuchs, h));
        }
    });
}

/// heath, bogs, clearings, the tree line
fn wildes(l: &Landstrich, k: &[f32; 4], u: &Umfeld, hin: &mut dyn FnMut(Baum)) {
    use Baumart as B;
    if u.heide {
        gitter(k, 11.0, l.salz ^ 0x5F1, &mut |h, x, z| {
            let dicht = 0.13 + 0.30 * grad(x / 120.0, z / 120.0, l.salz ^ 0x5F2);
            if unit(h, 0) >= dicht || am_platz(x, z) || l.fluren.decke(x, z) != Decke::Heide || bestellt(l, x, z) || !u.frei(x, z, 0.5) || nass(l, x, z, 1.5) {
                return;
            }
            let w = unit(h, 1);
            let (art, gr) = if w < 0.56 { (B::Wacholder, 0.45 + 0.75 * unit(h, 2)) } else if w < 0.80 { (B::Birke, 0.25 + 0.45 * unit(h, 2)) } else if w < 0.95 { (B::Kiefer, 0.25 + 0.50 * unit(h, 2)) } else { (B::Eiche, 0.35 + 0.25 * unit(h, 2)) };
            hin(baum(x, z, voll(art) * gr, art, Wuchs::Frei, h));
        });
    }
    if u.moor {
        gitter(k, 6.6, l.salz ^ 0x5F3, &mut |h, x, z| {
            let dicht = 0.15 + 0.55 * grad(x / 70.0, z / 70.0, l.salz ^ 0x5F4);
            if unit(h, 0) >= dicht || am_platz(x, z) || l.fluren.decke(x, z) != Decke::Moor || bestellt(l, x, z) || !u.frei(x, z, 0.4) || nass(l, x, z, 0.6) {
                return;
            }
            let w = unit(h, 1);
            let gr = 0.12 + 0.36 * unit(h, 2) * unit(h, 2) + 0.05 * unit(h, 3);
            let (art, wuchs) = if w < 0.13 { (B::Birke, Wuchs::Tot) } else if w < 0.60 { (B::Birke, Wuchs::Frei) } else if w < 0.88 { (B::Kiefer, Wuchs::Frei) } else { (B::Strauch, Wuchs::Jung) };
            hin(baum(x, z, if art == B::Strauch { 1.0 + unit(h, 2) } else { voll(art) * gr }, art, wuchs, h));
        });
    }
    for n in l.fluren.lichtungen_im(*k) {
        lichtung(l, &l.fluren.lichtungen[n as usize], k, u, hin);
    }
    // ---- where the wood gives up: dwarf pines in cushions, a larch or a stone pine bent by the wind
    let oben = [(0.5, 0.5), (0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].iter().any(|t| l.feld.spline(k[0] + t.0 * (k[2] - k[0]), k[1] + t.1 * (k[3] - k[1])) > 1040.0);
    if oben && (u.fels || u.offen) {
        gitter(k, 4.4, l.salz ^ 0x5F7, &mut |h, x, z| {
            let y = l.feld.spline(x, z);
            let da = smooth(1130.0, 1330.0, y) * (1.0 - smooth(1560.0, 1760.0, y));
            let polster = 0.5 + 0.9 * grad(x / 48.0, z / 48.0, l.salz ^ 0x5F8) - 0.25;
            if unit(h, 0) >= 0.85 * da * polster || am_platz(x, z) || !matches!(l.fluren.decke(x, z), Decke::Wiese | Decke::Fels) || !u.frei(x, z, 0.6) || nass(l, x, z, 1.5) || l.feld.neigung(x, z, 8.0) > 0.9 {
                return;
            }
            let w = unit(h, 1);
            if w < 0.90 {
                hin(baum(x, z, voll(B::Latsche) * (0.55 + 0.65 * unit(h, 2)), B::Latsche, Wuchs::Jung, h));
            } else {
                let art = [B::Laerche, B::Fichte, B::Kiefer][(h >> 5) as usize % 3];
                hin(baum(x, z, voll(art) * (0.16 + 0.22 * unit(h, 2)), art, Wuchs::Frei, h));
            }
        });
    }
}

/// a house there or right beside it, a street, or a place's own ground: its trees are its own
fn am_haus(l: &Landstrich, b: &Baum) -> bool {
    if l.fluren.decke(b.x, b.z) == Decke::Ort {
        return true;
    }
    // (what `Umfeld` keeps free are lines and circles: a junction's corner may reach a hand farther)
    if l.wege.an(b.x, b.z).is_some() && !crate::wege::raeumen::baum_steht(&l.wege, b.x, b.z) {
        return true;
    }
    if l.ortskorb.an(b.x, b.z).is_empty() {
        return false;
    }
    let r = if b.hoch > 5.0 { 2.4 } else { 1.0 };
    [(0.0, 0.0), (r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r)].iter().any(|q| l.dach(b.x + q.0, b.z + q.1) > 0.0)
}

/// the places' own trees once everything is built (lib.rs): what stands in a house or right at its wall, in a wall, on rails or in water goes; how many
/// went.  (The streets are kept free where they are made)
pub(crate) fn orte_raeumen(l: &mut Landstrich, werk: &crate::Werk) -> usize {
    let ich = &*l;
    let neu = werk.alle(ich.orte.len(), &|n| {
        let o = &ich.orte[n];
        let b = &o.bestand;
        if b.baeume.is_empty() {
            return None;
        }
        let mauern: Vec<[P; 2]> = b.zaeune.iter().filter(|z| z.art != Zaunart::Hecke).flat_map(|z| z.punkte.windows(2).map(|w| [w[0], w[1]])).collect();
        let kisten: Vec<[f32; 4]> = mauern.iter().map(|[p, q]| [p.0.min(q.0) - 1.0, p.1.min(q.1) - 1.0, p.0.max(q.0) + 1.0, p.1.max(q.1) + 1.0]).collect();
        let korb = (!kisten.is_empty()).then(|| crate::Verzeichnis::neu(&kisten));
        let steht = |t: &&crate::typen::Baum| {
            let (x, z) = (o.x + t.x, o.z + t.z);
            // (half as thick as its trunk is, and room for its roots)
            let r = 0.25 + 0.022 * t.hoch;
            let e = 0.7 * r;
            let haus = [(0.0, 0.0), (r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r), (e, e), (-e, e), (e, -e), (-e, -e)].iter().any(|q| ich.dach(x + q.0, z + q.1) > 0.0);
            let mauer = || korb.as_ref().is_some_and(|k| k.an(t.x, t.z).iter().any(|&i| { let [p, q] = mauern[i as usize]; crate::lot(t.x, t.z, p.0, p.1, q.0, q.1)[0] < r * r }));
            let gleis = || ich.netz.korb.kasten([x - 3.0, z - 3.0, x + 3.0, z + 3.0]).iter().any(|&i| { let g = &ich.netz.stuecke[i as usize]; g.klasse == Klasse::Bahn && !g.tunnel && crate::lot(x, z, g.a.0, g.a.1, g.b.0, g.b.1)[0] < (g.halb + 0.6) * (g.halb + 0.6) });
            !haus && !mauer() && !gleis() && !ich.wasser.nass(x, z, 0.3)
        };
        let v: Vec<crate::typen::Baum> = b.baeume.iter().filter(steht).copied().collect();
        (v.len() < b.baeume.len()).then_some(v)
    });
    let mut weg = 0;
    for (o, v) in l.orte.iter_mut().zip(neu) {
        if let Some(v) = v {
            weg += o.bestand.baeume.len() - v.len();
            o.bestand.baeume = v;
        }
    }
    weg
}

/// the trees whose feet lie in a box [x0, z0, x1, z1]: always the same ones, in no particular order
pub fn im_kasten(l: &Landstrich, k: [f32; 4], hin: &mut dyn FnMut(Baum)) {
    if k[2] <= k[0] || k[3] <= k[1] {
        return;
    }
    // (on an airfield's own map there are none of these)
    if [(k[0], k[1]), (k[2], k[1]), (k[2], k[3]), (k[0], k[3])].iter().all(|p| am_platz(p.0, p.1)) && k[2] - k[0] < 2.0 * PLATZ_AB {
        return;
    }
    let u = Umfeld::neu(l, k);
    let mut hin = |b: Baum| if !am_haus(l, &b) { hin(b) };
    if u.wald {
        waelder(l, &k, &u, false, &mut hin);
    }
    offene(l, &k, &u, &mut hin);
}

/// what stands outside of the woods
fn offene(l: &Landstrich, k: &[f32; 4], u: &Umfeld, hin: &mut dyn FnMut(Baum)) {
    if u.offen || u.heide {
        alleen(l, k, u, hin);
        fluren(l, k, u, hin);
    }
    if u.wasser {
        ufer(l, k, u, hin);
    }
    wildes(l, k, u, hin);
}

/// those of the box that are seen from far away: by themselves, in rows, at a wood's edge, bushes too (Wuchs::Frei); the same ones as im_kasten's
pub fn einzelne(l: &Landstrich, k: [f32; 4], hin: &mut dyn FnMut(Baum)) {
    if k[2] <= k[0] || k[3] <= k[1] {
        return;
    }
    let u = Umfeld::neu(l, k);
    let mut hin = |b: Baum| if b.wuchs == Wuchs::Frei && !am_haus(l, &b) { hin(b) };
    if u.wald {
        waelder(l, &k, &u, true, &mut hin);
    }
    offene(l, &k, &u, &mut hin);
}

/// the trunks among them one can run into
pub fn staemme(l: &Landstrich, k: [f32; 4]) -> Vec<Stamm> {
    let mut v = Vec::new();
    im_kasten(l, k, &mut |b| {
        if b.r >= 0.035 {
            v.push(Stamm { x: b.x, z: b.z, r: b.r, hoch: b.hoch, art: b.art });
        }
    });
    v
}

// ---- what lies on the ground

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Kleinart {
    Stumpf,
    /// a fallen trunk without its branches, rotting
    Stamm,
    /// a tree the storm laid down, its roots with their plate of earth in the air
    Windwurf,
    /// a stack of trunks beside a forest road (`gross`: as long as it is)
    Polter,
    /// a heap of brushwood
    Reisig,
    Stein,
    Ameisen,
}

#[derive(Clone, Copy, Debug)]
pub struct Kleines {
    pub x: f32,
    pub z: f32,
    pub hin: P,
    /// its length or breadth (m)
    pub gross: f32,
    pub art: Kleinart,
    pub wurf: u32,
}

/// stacks of timber beside the forest roads
fn polter(l: &Landstrich, k: [f32; 4], hin: &mut dyn FnMut(Kleines)) {
    for n in l.netz.korb.kasten(weiter(k, 8.0)) {
        let t = &l.netz.stuecke[n as usize];
        let h = hash2(n as i32, 11, l.salz ^ 0x601);
        let lang = lang_von(t.a, t.b);
        if t.klasse != Klasse::Waldweg || t.bruecke || t.tunnel || lang < 9.0 || unit(h, 0) > lang / 620.0 {
            continue;
        }
        let q = ((t.b.0 - t.a.0) / lang, (t.b.1 - t.a.1) / lang);
        let s = if h & 1 == 0 { 1.0 } else { -1.0 };
        let (w, ab) = (lang * (0.35 + 0.3 * unit(h, 1)), t.klasse.halb() + 2.5);
        let (x, z) = (t.a.0 + q.0 * w - q.1 * s * ab, t.a.1 + q.1 * w + q.0 * s * ab);
        if drin(&k, x, z) && l.fluren.decke(x, z).wald() && l.feld.neigung(x, z, 8.0) < 0.22 && l.netz.nah(x, z, 0.0) > 2.0 {
            hin(Kleines { x, z, hin: q, gross: 5.0 + 5.0 * unit(h, 2), art: Kleinart::Polter, wurf: h });
        }
    }
}

/// what lies on the ground of the woods, the clearings and the rock in a box (as im_kasten)
pub fn kleines(l: &Landstrich, k: [f32; 4], hin: &mut dyn FnMut(Kleines)) {
    let u = Umfeld::neu(l, k);
    for p in &u.polter {
        if drin(&k, p.x, p.z) {
            hin(*p);
        }
    }
    if u.wald || u.schlag {
        let v = stellen(l.salz, k);
        gitter(&k, 5.2, l.salz ^ 0x602, &mut |h, x, z| {
            let d = l.fluren.decke(x, z);
            if am_platz(x, z) || !(d.wald() || d == Decke::Kahlschlag) || !u.frei(x, z, 0.8) || nass(l, x, z, 1.0) {
                return;
            }
            let b = machen(l, v[naechste(&v, l.salz, x, z, MITTE)], d);
            let (w, g) = (unit(h, 0), unit(h, 1));
            let (s, c) = sin_cos(6.2832 * unit(h, 2));
            let mut lege = |art: Kleinart, gross: f32, hin_: P| hin(Kleines { x, z, hin: hin_, gross, art, wurf: h });
            if d == Decke::Kahlschlag && let Some(li) = l.fluren.lichtung(x, z).filter(|l| l.art != Lichtart::Kahlschlag) {
                if li.art == Lichtart::Windwurf {
                    if w < 0.24 {
                        // (all the way the storm blew)
                        let (s, c) = sin_cos(0.6 * (unit(h, 2) - 0.5));
                        lege(Kleinart::Windwurf, (13.0 + 9.0 * unit(li.wurf, 6)) * (0.75 + 0.25 * g), (li.hin.0 * c - li.hin.1 * s, li.hin.0 * s + li.hin.1 * c));
                    } else if w < 0.32 {
                        lege(Kleinart::Stumpf, 0.35 + 0.35 * g, (c, s));
                    }
                } else if w < 0.10 {
                    lege(Kleinart::Stumpf, 0.28 + 0.3 * g, (c, s));
                }
            } else if d == Decke::Kahlschlag {
                if w < 0.50 { lege(Kleinart::Stumpf, 0.35 + 0.35 * g, (c, s)) } else if w < 0.56 { lege(Kleinart::Reisig, 2.0 + 2.0 * g, (c, s)) } else if w < 0.59 { lege(Kleinart::Stamm, 4.0 + 6.0 * g, (c, s)) }
            } else {
                let stumpf = match b.alter { Alter::Altholz => 0.10, Alter::Baumholz => 0.08, Alter::Stangen => 0.05, _ => 0.06 };
                let stamm = match b.alter { Alter::Altholz => 0.055, Alter::Baumholz => 0.020, Alter::Stangen => 0.03, _ => 0.0 };
                if w < stumpf {
                    lege(Kleinart::Stumpf, 0.28 + 0.34 * g, (c, s));
                } else if w < stumpf + stamm {
                    lege(Kleinart::Stamm, (0.22 + 0.45 * g) * b.hoch.max(8.0), (c, s));
                } else if w > 0.994 {
                    lege(Kleinart::Ameisen, 0.9 + 0.9 * g, (c, s));
                } else if w > 0.978 {
                    lege(Kleinart::Reisig, 1.6 + 1.6 * g, (c, s));
                } else if w > 0.978 - 0.05 * smooth(180.0, 700.0, l.feld.spline(x, z)) {
                    lege(Kleinart::Stein, 0.5 + 1.8 * g * g, (c, s));
                }
            }
        });
    }
    // ---- boulders the ice left on the heath: one here and there, where one lies some small ones about it
    if u.heide {
        // (a small one may lie in the box though its large one does not)
        gitter(&[k[0] - 3.0, k[1] - 3.0, k[2] + 3.0, k[3] + 3.0], 17.0, l.salz ^ 0x604, &mut |h, x, z| {
            if unit(h, 0) > 0.045 + 0.10 * grad(x / 140.0, z / 140.0, l.salz ^ 0x605) || l.fluren.decke(x, z) != Decke::Heide {
                return;
            }
            let g = unit(h, 1);
            for i in 0..1 + (unit(h, 3) * 3.4) as i32 {
                let q = hash2(h as i32, i, 0x606);
                let (s, c) = sin_cos(6.2832 * unit(q, 0));
                let weit = if i == 0 { 0.0 } else { 0.7 + 2.2 * unit(q, 1) };
                let (x, z) = (x + weit * c, z + weit * s);
                if am_platz(x, z) || !drin(&k, x, z) || !u.frei(x, z, 0.8) || nass(l, x, z, 0.8) {
                    continue;
                }
                hin(Kleines { x, z, hin: (c, s), gross: if i == 0 { 0.45 + 0.85 * g * g } else { 0.18 + 0.26 * unit(q, 2) }, art: Kleinart::Stein, wurf: q });
            }
        });
    }
    if u.fels || l.feld.spline(k[0], k[1]) > 1150.0 && u.offen {
        gitter(&k, 5.0, l.salz ^ 0x603, &mut |h, x, z| {
            let d = l.fluren.decke(x, z);
            let dicht = match d { Decke::Fels => 0.55, Decke::Wiese => 0.05, _ => 0.0 };
            if unit(h, 0) >= dicht || !u.frei(x, z, 0.5) || nass(l, x, z, 0.5) {
                return;
            }
            let (s, c) = sin_cos(6.2832 * unit(h, 2));
            let g = unit(h, 1);
            hin(Kleines { x, z, hin: (c, s), gross: 0.5 + 3.2 * g * g * g, art: Kleinart::Stein, wurf: h });
        });
    }
}

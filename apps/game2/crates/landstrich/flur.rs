//! What covers the land between the places.
//!
//! Woods, heath, bog, wet meadows, rock follow the ground: a raster of 12.5 m says for every place what grows there by itself (`Grund`: slope, soil, wet,
//! height, how near men live; waves of all sizes on top), so that a wood has bays and tongues, runs up a ravine and leaves a brook its meadow.  Men took the
//! rest.  It lies in parishes (the land of a village, a hamlet, a manor), each with its own way of cutting its fields (`Flurart`): narrow strips, broad ones,
//! blocks of every shape, the great fields of the plains, long holdings that begin at the road.  A parish is cut along its roads and brooks first, then
//! across its pieces, until they are fields; the greater cuts are its tracks.  First the cover (the forest roads need it), after roads and places the
//! fields and the tracks.

use crate::form::Feld;
use crate::gelaende::{Hoehenstufe, Landschaft};
use crate::geo;
use crate::landschaft::{Gestein, Grundplan, Raumart};
use crate::math::sqrt;
use crate::netz::{Netz, Planer};
use crate::noise::{fbm, floor_i, grad, hash2, rand01, sin_cos, smooth, sqrt_fast, unit};
use crate::orte::{Ort, OrtArt};
use crate::rng::Rng;
use crate::siedlung::geo::duenn;
use crate::typen::*;
use crate::wasser::Wasser;
use crate::{vom_platz, Verzeichnis, Werk, OST, RAND, X0, X1, Z0, Z1};
use alloc::vec;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU8, Ordering::Relaxed};

/// the raster of what covers the ground (m)
pub const JE: f32 = 12.5;
/// a bit of the raster: this grows by itself, whatever field lies there on paper
const NATUR: u8 = 0x80;

/// how a parish cuts its land
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Flurart {
    /// pieces of ten hectares or so, each in broad strips
    Gewanne,
    /// the same in narrow strips: the land was divided among all heirs again and again
    Streifen,
    /// small fields of every shape, hedges between them
    Bloecke,
    /// the plains' great fields
    Gross,
    /// long holdings side by side, each from the road to the parish's border
    Hufen,
}

/// a parish
#[derive(Clone, Debug)]
pub struct Gemarkung {
    pub mitte: P,
    pub ecken: Vec<P>,
    /// the way its land lies: along the road that goes by, or the slope
    pub dreh: P,
    pub art: Flurart,
    /// so large its pieces are (m2), so broad its strips (m; the holdings of Hufen)
    pub ziel: f32,
    pub streifen: f32,
    /// how many of its borders are hedges (0 .. 1)
    pub hecken: f32,
    pub samen: u32,
    /// what it sows most: a mixture's number
    pub mischung: u8,
}

#[derive(Default)]
pub struct Fluren {
    pub gemarkungen: Vec<Gemarkung>,
    /// them by where they lie
    pub gemarkungskorb: Verzeichnis,
    /// the fields; behind the last one of them those that stand for what grows by itself (no corners; `feld` gives them)
    pub felder: Vec<Feldstueck>,
    pub punkte: Vec<P>,
    /// the fields by squares of 100 m
    pub korb: Verzeichnis,
    pub pfade: Vec<Pfad>,
    /// the tracks' pieces (track, point) by squares of 100 m
    pub pfadstuecke: Vec<(u32, u32)>,
    pub pfadkorb: Verzeichnis,
    /// the motorways' banks: a piece's two ends, how far to both sides of it nothing but grass grows (Fluren::rain)
    raine: Vec<(P, P, f32)>,
    rainkorb: Verzeichnis,
    nx: usize,
    nz: usize,
    raster: Vec<u8>,
    salz: u32,
}

crate::ablage::ablegbar!(Fluren { gemarkungen, gemarkungskorb, felder, punkte, korb, pfade, pfadstuecke, pfadkorb, raine, rainkorb, nx, nz, raster, salz });

/// what stands for the wild: in this order behind the fields
const WILD: [(Decke, Frucht); 4] = [(Decke::Wiese, Frucht::Wiese), (Decke::Heide, Frucht::Heide), (Decke::Moor, Frucht::Moor), (Decke::Kahlschlag, Frucht::Brache)];

fn weit(a: P, b: P) -> f32 {
    sqrt((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1))
}

// ---- what the ground offers

const GRUND_M: f32 = 50.0;

/// a place as woods and meadows see it, before the small waves
#[derive(Clone, Copy, Default)]
struct Stelle {
    /// how much it is a wood's (over the threshold: a wood)
    wald: f32,
    /// > 0.1: conifers, < -0.05: broad-leaved trees
    nadel: f32,
    heide: f32,
    moor: f32,
    /// 0 .. 1: a meadow at least
    nass: f32,
    steil: f32,
    h: f32,
    /// how far the nearest houses are (m, up to 900)
    nah: f32,
    /// a slope to the sun where vines ripen (0 .. 1)
    wein: f32,
}

struct Grund {
    nx: usize,
    nz: usize,
    v: Vec<Stelle>,
}

impl Grund {
    fn neu(f: &Feld, w: &Wasser, l: &Landschaft, orte: &[Ort], salz: u32, werk: &Werk) -> Grund {
        let (nx, nz) = (((X1 - X0 + 2.0 * RAND) / GRUND_M) as usize + 1, ((Z1 - Z0 + 2.0 * RAND) / GRUND_M) as usize + 1);
        let nahe = Verzeichnis::neu(&orte.iter().map(|o| { let r = o.radius + 900.0; [o.x - r, o.z - r, o.x + r, o.z + r] }).collect::<Vec<_>>());
        // (vines: in the milder lands, not by the cold sea, not on the heath)
        let mild = !matches!(l.plan.art, Grundplan::Kueste | Grundplan::Heide | Grundplan::Seenplatte | Grundplan::Hochgebirge);
        let v = werk.alle(nz, &|j| {
            let z = j as f32 * GRUND_M + Z0 - RAND;
            (0..nx).map(|i| {
                let x = i as f32 * GRUND_M + X0 - RAND;
                let mut nah = 900.0f32;
                for &n in nahe.an(x, z) {
                    let o = &orte[n as usize];
                    if o.art != OrtArt::Platz {
                        nah = nah.min(weit((o.x, o.z), (x, z)) - o.gebaut());
                    }
                }
                let boden = l.boden(x, z);
                let h = f.spline(x, z);
                let (dx, dz) = (f.spline(x + 60.0, z) - f.spline(x - 60.0, z), f.spline(x, z + 60.0) - f.spline(x, z - 60.0));
                let steil = sqrt_fast(dx * dx + dz * dz) / 120.0;
                // (what the land is like there: the plain has hardly a wood, the low mountains little else)
                // (one passes into the other over some kilometres: a wood's edge is no landscape's border)
                let art: f32 = l.plan.raeume_an(x, z).map(|(r, w)| w * match r {
                    Raumart::Boerde => -0.24,
                    Raumart::Gaeu => -0.10,
                    Raumart::Huegelland => 0.04,
                    Raumart::Waldberge => 0.18,
                    Raumart::Moraenen => 0.0,
                    Raumart::Heide => -0.06,
                    Raumart::Niederung => -0.20,
                    Raumart::Platte => -0.06,
                }).sum();
                let arm = fbm(x / 6400.0, z / 6400.0, salz ^ 0x386, 4);
                let mut wald = 0.92 * (boden.wald - 0.42) + 0.80 * arm + 0.30 * grad(x / 1500.0, z / 1500.0, salz ^ 0x387) + 2.0 * (steil - 0.09).max(0.0) + art;
                wald -= 0.45 * smooth(0.55, 0.85, boden.naesse) * (1.0 - boden.moor);
                let nadel = 0.45 * fbm(x / 3600.0, z / 3600.0, salz ^ 0x388, 2) + 0.0013 * (h - 260.0).clamp(-160.0, 420.0) + 0.45 * (0.42 - boden.guete) + 0.35 * boden.heide;
                // (the sun stands in the south: dz < 0 is a slope towards it)
                let sonne = -dz / (120.0 * steil.max(0.02));
                let wein = if mild { smooth(0.10, 0.17, steil) * (1.0 - smooth(0.42, 0.6, steil)) * smooth(0.15, 0.7, sonne) * (1.0 - smooth(210.0, 330.0, h)) * smooth(0.0, 0.25, grad(x / 15_000.0, z / 15_000.0, salz ^ 0x38E) + 0.12) * if matches!(boden.gestein, Gestein::Sand | Gestein::Torf) { 0.0 } else { 1.0 } * (1.0 - boden.moor) } else { 0.0 };
                Stelle { wald, nadel, heide: boden.heide, moor: boden.moor, nass: boden.naesse, steil, h, nah, wein }
            }).collect::<Vec<_>>()
        }).concat();
        let _ = w;
        Grund { nx, nz, v }
    }

    fn an(&self, x: f32, z: f32) -> Stelle {
        let gx = ((x - X0 + RAND) / GRUND_M).clamp(0.0, (self.nx - 1) as f32 - 0.001);
        let gz = ((z - Z0 + RAND) / GRUND_M).clamp(0.0, (self.nz - 1) as f32 - 0.001);
        let (i, j) = (gx as usize, gz as usize);
        let (u, v) = (gx - i as f32, gz - j as f32);
        let k = j * self.nx + i;
        let e = [&self.v[k], &self.v[k + 1], &self.v[k + self.nx], &self.v[k + self.nx + 1]];
        let g = [(1.0 - u) * (1.0 - v), u * (1.0 - v), (1.0 - u) * v, u * v];
        let m = |f: fn(&Stelle) -> f32| f(e[0]) * g[0] + f(e[1]) * g[1] + f(e[2]) * g[2] + f(e[3]) * g[3];
        Stelle { wald: m(|s| s.wald), nadel: m(|s| s.nadel), heide: m(|s| s.heide), moor: m(|s| s.moor), nass: m(|s| s.nass), steil: m(|s| s.steil), h: m(|s| s.h), nah: m(|s| s.nah), wein: m(|s| s.wein) }
    }
}

/// inside a small rectangle that some squares of `je` m have: a clearing men cut, a copse they left (its half sides, how many of 100 squares have one)
fn fleck(x: f32, z: f32, je: f32, a: [f32; 2], b: [f32; 2], von100: f32, salz: u32) -> bool {
    let (i, k) = (floor_i(x / je), floor_i(z / je));
    if rand01(i, k, salz) * 100.0 >= von100 {
        return false;
    }
    let h = hash2(i, k, salz ^ 0x77);
    let m = ((i as f32 + 0.35 + 0.3 * unit(h, 0)) * je, (k as f32 + 0.35 + 0.3 * unit(h, 1)) * je);
    let (s, c) = sin_cos(3.1416 * unit(h, 2));
    let (dx, dz) = (x - m.0, z - m.1);
    let (u, v) = ((dx * c + dz * s).abs(), (dz * c - dx * s).abs());
    let t = unit(h, 3);
    u < a[0] + (a[1] - a[0]) * t && v < b[0] + (b[1] - b[0]) * (1.0 - t)
}

/// what grows at a place by itself, or a field
fn bewuchs(g: &Grund, w: &Wasser, lager: &[&Ort], salz: u32, x: f32, z: f32, schwelle: f32) -> u8 {
    // ---- the wood round the airfields' maps; behind the barracks grass, a group of trees here and there
    let platz = vom_platz(x, z);
    if platz < 3600.0 {
        let ox = if x > 0.5 * OST { OST } else { 0.0 };
        let n = grad(x / 210.0, z / 210.0, salz ^ 0x391) + 0.4 * grad(x / 70.0, z / 70.0, salz ^ 0x392);
        // (at least the square the game's own map asks for; tongues reach out of it)
        if (x - ox).abs().max(z.abs()) < 2190.0 + 30.0 * n.max(0.0) || platz < 2780.0 + 1150.0 * fbm(x / 1450.0, z / 1450.0, salz ^ 0x390, 2) + 170.0 * n {
            return Decke::Nadelwald as u8;
        }
    }
    // (men's land does not end at a line: their fields reach out to it here, and stay back two or three kilometres there)
    // (and before it ends it breaks up: a last field out in the meadows, a meadow in between the fields)
    let zurueck = 3900.0 * fbm(x / 5200.0, z / 5200.0, salz ^ 0x3A3, 3) + 1500.0 * grad(x / 1350.0, z / 1350.0, salz ^ 0x3A5) + 560.0 * grad(x / 520.0, z / 520.0, salz ^ 0x393) + 1500.0;
    let dorf = 330.0 + 430.0 * grad(x / 950.0, z / 950.0, salz ^ 0x3A6) + 170.0 * grad(x / 310.0, z / 310.0, salz ^ 0x3A7);
    if crate::tiefe(x) < crate::WELT[0] + zurueck && g.an(x, z).nah > dorf.max(140.0) {
        let n = fbm(x / 1700.0, z / 1700.0, salz ^ 0x38C, 3) + 0.24 * grad(x / 190.0, z / 190.0, salz ^ 0x394);
        return if n > 0.46 && platz > 3300.0 { if grad(x / 900.0, z / 900.0, salz ^ 0x395) > 0.0 { Decke::Laubwald as u8 } else { Decke::Mischwald as u8 } } else { Decke::Wiese as u8 | NATUR };
    }
    let mut s = g.an(x, z);
    // (no wood round a base's fence, none in line with its runway: the way in stays free)
    if crate::tiefe(x) < 4500.0 {
        for o in lager {
            let (u, n) = o.lager_innen(x, z);
            let bahn = crate::siedlung::stuetzpunkt::BAHN;
            let vor = n.abs() - bahn[1];
            if o.im_lager(x, z, 130.0) || vor > 0.0 && vor < 1500.0 && (u - bahn[0]).abs() < 75.0 + 0.09 * vor {
                s.wald = -2.0;
                s.heide = 0.0;
                s.nah = s.nah.min(120.0);
            }
        }
    }
    // (waves of some hundred metres, small ones on them: no edge is drawn with a ruler)
    let gross = grad(x / 520.0, z / 520.0, salz ^ 0x396);
    let mittel = grad(x / 210.0, z / 210.0, salz ^ 0x397);
    let klein = grad(x / 74.0, z / 74.0, salz ^ 0x398);
    let welle = 0.19 * gross + 0.11 * mittel + 0.055 * klein;
    // ---- they leave the villages room, more of it where it is hard to clear, no more on one side than they needed: no clearing is a circle
    let nah = s.nah + 330.0 * grad(x / 700.0, z / 700.0, salz ^ 0x3A4) + 150.0 * mittel + 40.0 * klein;
    if s.nah < 899.0 {
        let platz = 430.0 + 1.3 * (s.h - 90.0).clamp(0.0, 300.0);
        s.wald -= 0.95 * (1.0 - smooth(60.0, platz, nah)) * (1.0 - smooth(0.24, 0.42, s.steil));
    }
    // (towards the edge of men's land more grass, more wood)
    let rand = 1.0 - smooth(crate::WELT[0] + 500.0, crate::WELT[0] + 5200.0, crate::tiefe(x));
    s.wald += 0.16 * rand;
    s.nass += 0.22 * rand;
    // ---- where nothing grows: walls, the heights above the trees
    let stufe = Hoehenstufe::von(s.h + 70.0 * gross);
    // (on level ground turf goes higher up: a plateau is no plain of stone, scree lies in tongues on it)
    let kahl = 1620.0 + 120.0 * grad(x / 1100.0, z / 1100.0, salz ^ 0x385) + 1500.0 * (0.26 - s.steil).max(0.0) + 220.0 * mittel + 90.0 * klein;
    if s.steil > 0.95 || stufe == Hoehenstufe::Fels && (s.steil > 0.38 + 0.10 * mittel || s.h > kahl) {
        return Decke::Fels as u8;
    }
    let baum = |mehr: f32| {
        let n = s.nadel + 0.20 * grad(x / 640.0, z / 640.0, salz ^ 0x399) + 0.10 * mittel + mehr;
        if n > 0.10 { Decke::Nadelwald } else if n > -0.05 { Decke::Mischwald } else { Decke::Laubwald }
    };
    if stufe >= Hoehenstufe::Almen {
        return if s.wald + 2.2 * welle > 0.50 { baum(0.2) as u8 } else if s.steil > 0.62 + 0.2 * klein { Decke::Fels as u8 } else { Decke::Wiese as u8 | NATUR };
    }
    // ---- the bogs: birches and pines on what is drier, meadows round them
    // (round a place they are drained, farther out here than there: a town in a bog had an oval of grass about it as if cut out with a knife)
    let moor = s.moor + 0.5 * welle - if s.nah < 899.0 { 1.5 * (1.0 - smooth(60.0, 720.0, nah)) } else { 0.0 };
    if moor > 0.40 && s.nah > 50.0 {
        let trocken = 0.55 * grad(x / 330.0, z / 330.0, salz ^ 0x39A) + 0.35 * klein;
        return if moor < 0.50 { Decke::Wiese as u8 | NATUR } else if trocken > 0.30 { if mittel > 0.0 { Decke::Laubwald as u8 } else { Decke::Nadelwald as u8 } } else { Decke::Moor as u8 | NATUR };
    }
    // ---- by running water: alders and willows along it here and there, a band of meadow as broad as the ground is level
    let fluss = w.fluss(x, z);
    if let Some([d, _, halb]) = fluss.filter(|_| s.wald > -1.5) {
        let auwald = 0.62 * grad(x / 420.0, z / 420.0, salz ^ 0x39B) + 0.30 * klein + 0.12 * (halb / 20.0).min(1.0);
        if d < 7.0 + 60.0 * (auwald - 0.10).max(0.0) && auwald > 0.13 && halb > 0.9 && s.nah > 25.0 && s.h < 900.0 {
            return Decke::Laubwald as u8;
        }
        if s.steil < 0.16 && d < (10.0 + 30.0 * (halb / 6.0).min(1.0) + 34.0 * smooth(0.3, 0.8, s.nass)) * (1.0 + 0.7 * gross + 0.5 * mittel) {
            return Decke::Wiese as u8 | NATUR;
        }
    }
    // ---- vines
    let wein = s.wein + 0.4 * welle > 0.52 && s.nah > -20.0;
    // ---- the woods; a copse left between the fields, a clearing in the wood
    let wald = s.wald + welle;
    if wald > schwelle && !wein && s.nah > 30.0 {
        // (on dunes heath between the pines)
        if s.heide > 0.45 && grad(x / 2100.0, z / 2100.0, salz ^ 0x38A) + 0.35 * gross + 0.2 * mittel > 0.40 {
            return Decke::Heide as u8 | NATUR;
        }
        if wald > schwelle + 0.10 && s.steil < 0.42 {
            if fleck(x + 9.0 * klein, z + 9.0 * mittel, 820.0, [60.0, 150.0], [45.0, 95.0], 15.0, salz ^ 0x39C) {
                return Decke::Kahlschlag as u8 | NATUR;
            }
            if 0.6 * gross + 0.5 * grad(x / 130.0, z / 130.0, salz ^ 0x39D) + 0.3 * klein > 0.72 {
                return Decke::Wiese as u8 | NATUR;
            }
        }
        return baum(0.0) as u8;
    }
    if s.nah > 170.0 && !wein && fleck(x + 22.0 * klein + 14.0 * mittel, z + 22.0 * grad(x / 66.0, z / 66.0, salz ^ 0x39E), 900.0, [28.0, 95.0], [18.0, 60.0], 13.0 + 20.0 * smooth(-0.4, 0.2, s.wald), salz ^ 0x39F) {
        return baum(-0.12) as u8;
    }
    // ---- round a lake
    if let Some((d, _)) = w.see(x, z) {
        let ufer = d / (95.0 * (1.0 + 0.8 * gross + 0.5 * mittel));
        if ufer < 1.0 {
            return if grad(x / 260.0, z / 260.0, salz ^ 0x3A1) + 0.3 * klein > 0.16 { Decke::Laubwald as u8 } else { Decke::Wiese as u8 | NATUR };
        }
    }
    if s.heide > 0.42 && s.nah > 90.0 && nah > 260.0 && grad(x / 3300.0, z / 3300.0, salz ^ 0x38A) + 0.5 * welle > 0.22 {
        return Decke::Heide as u8 | NATUR;
    }
    if wein {
        return Decke::Feld as u8;
    }
    // ---- too wet, too steep for a plough
    if s.nass + 0.55 * welle > 0.66 || s.steil + 0.12 * welle > 0.135 {
        return Decke::Wiese as u8 | NATUR;
    }
    Decke::Feld as u8
}

// ---- the parishes' land in pieces

/// a road or a brook where fields end: straight pieces of them
struct Kanten {
    v: Vec<(P, P)>,
    korb: Verzeichnis,
}

impl Kanten {
    fn neu(netz: &Netz, w: &Wasser) -> Kanten {
        let mut v: Vec<(P, P)> = Vec::new();
        let mut dazu = |p: &[P], tol: f32| {
            for q in duenn(p, tol).windows(2) {
                if weit(q[0], q[1]) > 70.0 {
                    v.push((q[0], q[1]));
                }
            }
        };
        for s in netz.strassen.iter().filter(|s| matches!(s.klasse, Klasse::Autobahn | Klasse::Haupt | Klasse::Neben | Klasse::Weg | Klasse::Bahn) && !s.rampe) {
            dazu(&s.punkte, 16.0);
        }
        for b in w.baender.iter().filter(|b| b.halb.iter().any(|h| *h > 0.9)) {
            dazu(&b.punkte, 30.0);
        }
        let korb = Verzeichnis::neu(&v.iter().map(|k| [k.0.0.min(k.1.0), k.0.1.min(k.1.1), k.0.0.max(k.1.0), k.0.1.max(k.1.1)]).collect::<Vec<_>>());
        Kanten { v, korb }
    }
}

/// how long a convex piece is along a way: from, to
fn spanne(p: &[P], n: P) -> (f32, f32) {
    p.iter().map(|q| q.0 * n.0 + q.1 * n.1).fold((f32::MAX, f32::MIN), |s, v| (s.0.min(v), s.1.max(v)))
}

/// the part of a line n . q = d inside a convex piece
fn sehne(p: &[P], n: P, d: f32) -> Option<(P, P)> {
    let mut s: Vec<P> = Vec::new();
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let (da, db) = (n.0 * a.0 + n.1 * a.1 - d, n.0 * b.0 + n.1 * b.1 - d);
        if (da < 0.0) != (db < 0.0) {
            let t = da / (da - db);
            s.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
        }
    }
    (s.len() == 2).then(|| (s[0], s[1]))
}

/// the way its longest side runs
fn laengste(p: &[P]) -> P {
    let mut best = (0.0f32, (1.0, 0.0));
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let l = weit(a, b);
        if l > best.0 {
            best = (l, ((b.0 - a.0) / l, (b.1 - a.1) / l));
        }
    }
    best.1
}

/// a parish cut up: its pieces (outline, the way its long side runs, a number), its tracks
#[derive(Default)]
struct Zerlegt {
    stuecke: Vec<(Vec<P>, P, u32)>,
    wege: Vec<(P, P, u32)>,
}

fn zerlegen(g: &Gemarkung, kanten: &Kanten) -> Zerlegt {
    let mut out = Zerlegt::default();
    let mut stapel: Vec<(Vec<P>, u32)> = vec![(g.ecken.clone(), 1)];
    let schlank = match g.art { Flurart::Gewanne => 1.7, Flurart::Streifen => 2.1, Flurart::Bloecke => 1.15, Flurart::Gross => 1.45, Flurart::Hufen => 1.6 };
    let krumm = match g.art { Flurart::Bloecke => 0.34, Flurart::Gross => 0.05, _ => 0.12 };
    // (so large a piece is worth a track along the cut)
    let mit_weg = match g.art { Flurart::Gross => 4.5e5, Flurart::Bloecke => 0.9e5, _ => 1.7e5 };
    while let Some((p, nr)) = stapel.pop() {
        let a = geo::flaeche(&p).abs();
        if p.len() < 3 || a < 900.0 {
            continue;
        }
        let h = hash2(nr as i32, (nr >> 7) as i32, g.samen ^ 0x3A7);
        // ---- first where a road or a brook runs through it: the one that cuts it best
        let mut schnitt: Option<(f32, P, f32)> = None;
        if a > 9000.0 {
            let k = geo::kasten(&p);
            for n in kanten.korb.kasten(k) {
                let (u, v) = kanten.v[n as usize];
                let l = weit(u, v);
                let r = ((v.0 - u.0) / l, (v.1 - u.1) / l);
                let n = (-r.1, r.0);
                let d = n.0 * u.0 + n.1 * u.1;
                let Some((s, t)) = sehne(&p, n, d) else { continue };
                // (how much of the cut the road is really there)
                let auf = |q: P| q.0 * r.0 + q.1 * r.1;
                let (lo, hi) = (auf(s).min(auf(t)), auf(s).max(auf(t)));
                let da = (auf(v).min(hi) - auf(u).max(lo)).max(0.0) / (hi - lo).max(1.0);
                if da < 0.42 || schnitt.is_some_and(|b| b.0 >= da) {
                    continue;
                }
                let (x, y) = spanne(&p, n);
                if (d - x).min(y - d) < 24.0 {
                    continue;
                }
                schnitt = Some((da, n, d));
            }
        }
        let ziel = g.ziel * (0.62 + 0.95 * unit(h, 0));
        let (n, d, weg) = if let Some((_, n, d)) = schnitt {
            (n, d, false)
        } else if a < 1.35 * ziel {
            let r = laengste(&p);
            out.stuecke.push((p, r, h));
            continue;
        } else {
            // ---- across its longer way, square to its longest side, or nearly
            let r = laengste(&p);
            let (lang, quer) = { let (a, b) = (spanne(&p, r), spanne(&p, (-r.1, r.0))); (a.1 - a.0, b.1 - b.0) };
            let n = if lang > schlank * quer || (lang > quer / schlank && unit(h, 1) < 0.5 && lang > quer) { r } else { (-r.1, r.0) };
            let (s, c) = sin_cos(krumm * (unit(h, 2) - 0.5));
            let n = (n.0 * c - n.1 * s, n.0 * s + n.1 * c);
            let (lo, hi) = spanne(&p, n);
            (n, lo + (hi - lo) * (0.36 + 0.28 * unit(h, 3)), true)
        };
        if weg && a > mit_weg && let Some((s, t)) = sehne(&p, n, d) {
            out.wege.push((s, t, h));
        }
        stapel.push((geo::halb(&p, n, d), nr.wrapping_mul(2)));
        stapel.push((geo::halb(&p, (-n.0, -n.1), -d), nr.wrapping_mul(2) + 1));
    }
    out
}

/// long holdings: side by side along the road that goes through the parish, each as deep as the parish is; a track behind every few of them
fn hufen(g: &Gemarkung, kanten: &Kanten) -> Option<Zerlegt> {
    let k = [g.mitte.0 - 420.0, g.mitte.1 - 420.0, g.mitte.0 + 420.0, g.mitte.1 + 420.0];
    let best = kanten.korb.kasten(k).into_iter().map(|n| kanten.v[n as usize]).filter(|k| weit(k.0, k.1) > 160.0).min_by(|a, b| { let d = |k: &(P, P)| crate::lot(g.mitte.0, g.mitte.1, k.0.0, k.0.1, k.1.0, k.1.1)[0]; d(a).total_cmp(&d(b)) })?;
    let l = weit(best.0, best.1);
    let r = ((best.1.0 - best.0.0) / l, (best.1.1 - best.0.1) / l);
    let n = (-r.1, r.0);
    let d = n.0 * best.0.0 + n.1 * best.0.1;
    let mut out = Zerlegt::default();
    for (q, s) in [(geo::halb(&g.ecken, n, d), 0i32), (geo::halb(&g.ecken, (-n.0, -n.1), -d), 1)] {
        if q.len() < 3 {
            continue;
        }
        let (lo, hi) = spanne(&q, r);
        let mut rest = q;
        let mut v = lo;
        let mut i = 0;
        while v < hi && rest.len() >= 3 {
            i += 1;
            let h = hash2(i, s, g.samen ^ 0x3B7);
            v += g.streifen * (0.7 + 0.6 * unit(h, 0));
            let (streifen, danach) = if v < hi - 30.0 { (geo::halb(&rest, r, v), geo::halb(&rest, (-r.0, -r.1), -v)) } else { (core::mem::take(&mut rest), Vec::new()) };
            if i % 3 == 0 && v < hi - 30.0 && let Some((a, b)) = sehne(&rest, r, v) {
                out.wege.push((a, b, h));
            }
            rest = danach;
            // (each in two or three lengths, the farther ones poorer)
            let (a, b) = spanne(&streifen, n);
            let teile = (((b - a) / 520.0) as i32 + 1).min(5);
            let mut q = streifen;
            for t in 1..=teile {
                let c = a + (b - a) * (t as f32 + 0.25 * (unit(h, 1) - 0.5)) / teile as f32;
                let (eins, mehr) = if t < teile { (geo::halb(&q, n, c), geo::halb(&q, (-n.0, -n.1), -c)) } else { (core::mem::take(&mut q), Vec::new()) };
                if eins.len() >= 3 && geo::flaeche(&eins).abs() > 900.0 {
                    out.stuecke.push((eins, n, hash2(t, h as i32, 0x3B8)));
                }
                q = mehr;
                if q.len() < 3 {
                    break;
                }
            }
        }
    }
    Some(out)
}

impl Fluren {
    /// the parish a place lies in
    pub fn gemarkung(&self, x: f32, z: f32) -> Option<&Gemarkung> {
        self.gemarkungskorb.an(x, z).iter().map(|n| &self.gemarkungen[*n as usize]).find(|g| geo::drin(&g.ecken, x, z))
    }

    /// what grows by itself; the parishes
    pub fn neu(f: &Feld, w: &Wasser, l: &Landschaft, orte: &[Ort], netz: &Planer, salz: u32, werk: &Werk) -> Fluren {
        let g = Grund::neu(f, w, l, orte, salz, werk);
        // ---- how much of the land is wood: where the soil alone would leave hardly any, the best of what is there stays wood; a land of mountains is
        // not wood alone
        let mut schwelle = 0.14;
        // (`seite`: 0 the west's land between the red line and the middle, 1 the east's)
        let anteil = |s: f32, seite: usize| {
            let teile = werk.alle(g.nz / 6, &|j| (0..g.nx / 6).fold([0u32; 2], |n, i| {
                let x = (i * 6) as f32 * GRUND_M + X0 - RAND;
                if crate::tiefe(x) < crate::ROT[0] || usize::from(x > crate::MITTE) != seite { n } else { [n[0] + 1, n[1] + u32::from(g.v[j * 6 * g.nx + i * 6].wald > s)] }
            }));
            let n = teile.iter().fold([0u32; 2], |a, t| [a[0] + t[0], a[1] + t[1]]);
            n[1] as f32 / n[0].max(1) as f32
        };
        let ganz = |s: f32| 0.5 * (anteil(s, 0) + anteil(s, 1));
        while ganz(schwelle) < 0.235 && schwelle > -0.34 {
            schwelle -= 0.02;
        }
        while ganz(schwelle) > 0.40 && schwelle < 0.6 {
            schwelle += 0.02;
        }
        // (cover is worth something: the one side has hardly more of it than the other)
        let soll = ganz(schwelle);
        let je_seite: [f32; 2] = core::array::from_fn(|k| {
            let ziel = soll + 0.25 * (anteil(schwelle, k) - soll);
            let mut s = schwelle;
            for _ in 0..24 {
                let a = anteil(s, k);
                if (a - ziel).abs() < 0.006 {
                    break;
                }
                s += if a > ziel { 0.012 } else { -0.012 };
            }
            s
        });
        let schwelle = |x: f32| je_seite[0] + (je_seite[1] - je_seite[0]) * smooth(crate::MITTE - 15_000.0, crate::MITTE + 15_000.0, x);
        let lager: Vec<&Ort> = orte.iter().filter(|o| o.art == OrtArt::Stuetzpunkt).collect();
        let (nx, nz) = (((X1 - X0 + 2.0 * RAND) / JE) as usize, ((Z1 - Z0 + 2.0 * RAND) / JE) as usize);
        let raster = werk.alle(nz, &|j| {
            let z = (j as f32 + 0.5) * JE + Z0 - RAND;
            (0..nx).map(|i| { let x = (i as f32 + 0.5) * JE + X0 - RAND; bewuchs(&g, w, &lager, salz, x, z, schwelle(x)) }).collect::<Vec<u8>>()
        }).concat();
        let gemarkungen = gemarkungen(f, l, orte, netz, salz, werk);
        let gemarkungskorb = Verzeichnis::neu(&gemarkungen.iter().map(|g| geo::kasten(&g.ecken)).collect::<Vec<_>>());
        Fluren { gemarkungen, gemarkungskorb, nx, nz, raster, salz, ..Fluren::default() }
    }

    fn zelle(&self, x: f32, z: f32) -> u8 {
        let i = floor_i((x - X0 + RAND) / JE).clamp(0, self.nx as i32 - 1) as usize;
        let k = floor_i((z - Z0 + RAND) / JE).clamp(0, self.nz as i32 - 1) as usize;
        self.raster[k * self.nx + i]
    }

    /// the coarse cover as the raster has it
    #[inline]
    fn grob(&self, x: f32, z: f32) -> Decke {
        Decke::aus(self.zelle(x, z) & !NATUR)
    }

    /// a place a little aside: the raster's squares do not show
    #[inline]
    fn zittern(&self, x: f32, z: f32) -> P {
        (x + 8.0 * grad(x / 21.0, z / 21.0, self.salz ^ 0x3D1), z + 8.0 * grad(x / 21.0, z / 21.0, self.salz ^ 0x3D2))
    }

    /// does it lie on a motorway's bank
    #[inline]
    pub fn rain(&self, x: f32, z: f32) -> bool {
        !self.raine.is_empty() && self.rainkorb.an(x, z).iter().any(|&n| { let (a, b, r) = self.raine[n as usize]; crate::lot(x, z, a.0, a.1, b.0, b.1)[0] < r * r })
    }

    /// what covers a place
    #[inline]
    pub fn decke(&self, x: f32, z: f32) -> Decke {
        if self.rain(x, z) {
            return Decke::Wiese;
        }
        let p = self.zittern(x, z);
        self.grob(p.0, p.1)
    }

    /// after the roads and the places: the fields, the tracks between them
    pub fn bestellen(&mut self, f: &Feld, w: &Wasser, l: &Landschaft, orte: &[Ort], netz: &Netz, werk: &Werk) {
        // ---- the places' ground, the water
        let ringe = Ortsraender::neu(orte);
        let raster: Vec<AtomicU8> = core::mem::take(&mut self.raster).into_iter().map(AtomicU8::new).collect();
        for o in orte.iter().filter(|o| o.art != OrtArt::Platz) {
            // (inside its outline nothing is field or wood, even where no plot lies)
            for fl in o.bestand.flaechen.iter().map(|f| &f.ecken).chain(core::iter::once(&o.bestand.umriss)).filter(|e| e.len() > 2) {
                let p: Vec<P> = fl.iter().map(|q| (q.0 + o.x, q.1 + o.z)).collect();
                let k = geo::kasten(&p);
                let i = |v: f32, o: f32, n: usize| floor_i((v - o + RAND) / JE).clamp(0, n as i32 - 1) as usize;
                for z in i(k[1], Z0, self.nz)..=i(k[3], Z0, self.nz) {
                    for x in i(k[0], X0, self.nx)..=i(k[2], X0, self.nx) {
                        if crate::umriss::innen(&p, (x as f32 + 0.5) * JE + X0 - RAND, (z as f32 + 0.5) * JE + Z0 - RAND) {
                            raster[z * self.nx + x].store(Decke::Ort as u8, Relaxed);
                        }
                    }
                }
            }
        }
        // ---- a motorway's banks: grass from its edge to beyond the trough at their foot, however high it lies there
        self.raine = netz.stuecke.iter().filter(|t| t.klasse == Klasse::Autobahn && !t.tunnel && !t.bruecke).map(|t| {
            let m = (0.5 * (t.a.0 + t.b.0), 0.5 * (t.a.1 + t.b.1));
            let hoch = (0.5 * (t.y[0] + t.y[1]) - f.spline(m.0, m.1)).max(0.0);
            (t.a, t.b, t.halb + (hoch / crate::netz::BOESCHUNG + 10.5).clamp(14.0, 30.0))
        }).collect();
        self.rainkorb = Verzeichnis::mit(50.0, &self.raine.iter().map(|(a, b, r)| [a.0.min(b.0) - r, a.1.min(b.1) - r, a.0.max(b.0) + r, a.1.max(b.1) + r]).collect::<Vec<_>>());
        let nx = self.nx;
        (werk.viele)(self.nz, &|z| {
            for x in 0..nx {
                let (px, pz) = ((x as f32 + 0.5) * JE + X0 - RAND, (z as f32 + 0.5) * JE + Z0 - RAND);
                if w.nass(px, pz, 0.0) {
                    raster[z * nx + x].store(Decke::Wasser as u8, Relaxed);
                } else if w.wallfuss(px, pz).is_some() {
                    // (grass on dykes and dams: roots would open them)
                    raster[z * nx + x].store(Decke::Wiese as u8 | NATUR, Relaxed);
                }
            }
        });
        self.raster = raster.into_iter().map(|a| a.into_inner()).collect();
        // ---- parish by parish the fields and the tracks
        let kanten = Kanten::neu(netz, w);
        let ich = &*self;
        let alles: Vec<(Vec<(Vec<P>, Frucht, P)>, Vec<Pfad>)> = werk.alle(ich.gemarkungen.len(), &|i| {
            let g = &ich.gemarkungen[i];
            let z = if g.art == Flurart::Hufen { hufen(g, &kanten) } else { None }.unwrap_or_else(|| zerlegen(g, &kanten));
            let felder = z.stuecke.into_iter().flat_map(|s| ich.felder(g, s, f, l, &ringe)).collect();
            (felder, ich.wege(g, &z.wege, f, w, &ringe))
        });
        let mut kaesten = Vec::new();
        let mut wege = Vec::new();
        for (felder, w) in alles {
            wege.push(w);
            for (p, frucht, reihe) in felder {
                kaesten.push(geo::kasten(&p));
                self.felder.push(Feldstueck { erster: self.punkte.len() as u32, zahl: p.len() as u8, frucht, reihe });
                self.punkte.extend(p);
            }
        }
        self.korb = Verzeichnis::mit(100.0, &kaesten);
        for (_, frucht) in WILD {
            self.felder.push(Feldstueck { erster: 0, zahl: 0, frucht, reihe: (1.0, 0.0) });
        }
        let wege = wege.into_iter().flatten().flat_map(|p| self.zu_feldern(p)).collect();
        self.pfade_setzen(wege);
    }

    /// towards the edge of the world, where the fields break up into green, only those tracks stay that have a field beside them
    fn zu_feldern(&self, p: Pfad) -> Vec<Pfad> {
        if p.punkte.iter().all(|q| crate::tiefe(q.0) > crate::WELT[0] + 9000.0) {
            return vec![p];
        }
        let am_feld = |a: P, b: P| {
            let l = weit(a, b).max(0.01);
            let n = (18.0 * (b.1 - a.1) / l, -18.0 * (b.0 - a.0) / l);
            let m = (0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1));
            [a, m, b].iter().any(|q| [1.0f32, -1.0].iter().any(|s| self.zelle(q.0 + s * n.0, q.1 + s * n.1) == Decke::Feld as u8))
        };
        let mut out: Vec<Pfad> = Vec::new();
        let mut teil: Vec<P> = Vec::new();
        for w in p.punkte.windows(2) {
            if am_feld(w[0], w[1]) {
                if teil.is_empty() {
                    teil.push(w[0]);
                }
                teil.push(w[1]);
            } else if teil.len() > 1 {
                out.push(Pfad { punkte: core::mem::take(&mut teil), ..p.clone() });
            }
        }
        if teil.len() > 1 {
            out.push(Pfad { punkte: teil, ..p.clone() });
        }
        out
    }

    /// the tracks and where they lie (wege::raeumen cuts them where they meet roads)
    pub(crate) fn pfade_setzen(&mut self, pfade: Vec<Pfad>) {
        self.pfade = pfade;
        self.pfadstuecke.clear();
        let mut kaesten = Vec::new();
        for (n, p) in self.pfade.iter().enumerate() {
            for (i, q) in p.punkte.windows(2).enumerate() {
                self.pfadstuecke.push((n as u32, i as u32 + 1));
                kaesten.push([q[0].0.min(q[1].0) - 6.0, q[0].1.min(q[1].1) - 6.0, q[0].0.max(q[1].0) + 6.0, q[0].1.max(q[1].1) + 6.0]);
            }
        }
        self.pfadkorb = Verzeichnis::mit(100.0, &kaesten);
    }

    /// (none for what grows by itself)
    pub fn ecken(&self, f: &Feldstueck) -> &[P] {
        &self.punkte[f.erster as usize..f.erster as usize + f.zahl as usize]
    }

    /// the field a place lies in; where grass, heath, bog grows by itself a piece that stands for it (its corners say nothing)
    pub fn feld(&self, x: f32, z: f32) -> Option<&Feldstueck> {
        let p = self.zittern(x, z);
        let c = if self.rain(x, z) { Decke::Wiese as u8 | NATUR } else { self.zelle(p.0, p.1) };
        if c & NATUR != 0 {
            let d = Decke::aus(c & !NATUR);
            let n = WILD.iter().position(|w| w.0 == d)?;
            return self.felder.len().checked_sub(WILD.len()).map(|k| &self.felder[k + n]);
        }
        self.korb.an(x, z).iter().map(|&n| &self.felder[n as usize]).find(|f| !matches!(f.frucht, Frucht::Heide | Frucht::Moor) && geo::drin(self.ecken(f), x, z))
    }

    /// how far the edge of the nearest track is (f32::MAX: none within some 6 m)
    pub fn pfad(&self, x: f32, z: f32) -> f32 {
        let mut best = f32::MAX;
        for &n in self.pfadkorb.an(x, z) {
            let (p, i) = self.pfadstuecke[n as usize];
            let p = &self.pfade[p as usize];
            let (a, b) = (p.punkte[i as usize - 1], p.punkte[i as usize]);
            best = best.min(sqrt_fast(crate::lot(x, z, a.0, a.1, b.0, b.1)[0]) - p.klasse.halb());
        }
        best
    }

    /// a piece of a parish in its strips
    fn felder(&self, g: &Gemarkung, (p, lang, wurf): (Vec<P>, P, u32), f: &Feld, l: &Landschaft, ringe: &Ortsraender) -> Vec<(Vec<P>, Frucht, P)> {
        let mut out = Vec::new();
        let m = geo::mitte(&p);
        if m.0 < X0 - RAND || m.0 > X1 + RAND || m.1 < Z0 - RAND || m.1 > Z1 + RAND || crate::jenseits(m.0) || vom_platz(m.0, m.1) < 2100.0 {
            return out;
        }
        // ---- what grows on it: a field on paper that is a wood is none
        let k = geo::kasten(&p);
        let (mut alle, mut da) = (0.0f32, [0.0f32; 4]);
        for i in 0..6 {
            for j in 0..6 {
                let q = (k[0] + (k[2] - k[0]) * (i as f32 + 0.5) / 6.0, k[1] + (k[3] - k[1]) * (j as f32 + 0.5) / 6.0);
                if geo::drin(&p, q.0, q.1) {
                    alle += 1.0;
                    match self.zelle(q.0, q.1) {
                        c if c == Decke::Feld as u8 => da[0] += 1.0,
                        c if c == Decke::Wiese as u8 | NATUR => da[1] += 1.0,
                        c if c == Decke::Heide as u8 | NATUR => da[2] += 1.0,
                        c if c == Decke::Moor as u8 | NATUR => da[3] += 1.0,
                        _ => {}
                    }
                }
            }
        }
        if alle < 1.0 || da.iter().sum::<f32>() < 0.12 * alle {
            return out;
        }
        let mut r = Rng::new(wurf as u64 ^ 0x77AA_1290);
        let ganz = geo::schmaler(&p, 2.6);
        if ganz.len() < 3 || geo::flaeche(&ganz).abs() < 500.0 {
            return out;
        }
        let boden = l.boden(m.0, m.1);
        let h = f.spline(m.0, m.1);
        // (above the last farms the cattle go where they like: some fenced alps, above those open turf without a field's edge)
        if h > 1300.0 || h > 1050.0 && r.chance(0.45) {
            return out;
        }
        let gut = boden.guete;
        let quer = (-lang.1, lang.0);
        let eins = if da[2] > 0.5 * alle {
            Some((Frucht::Heide, lang))
        } else if da[3] > 0.5 * alle {
            Some((Frucht::Moor, lang))
        } else {
            // (vines stand in rows down the slope)
            let (dx, dz) = (f.spline(m.0 + 50.0, m.1) - f.spline(m.0 - 50.0, m.1), f.spline(m.0, m.1 + 50.0) - f.spline(m.0, m.1 - 50.0));
            let steil = sqrt(dx * dx + dz * dz) / 100.0;
            if da[0] > 0.45 * alle && steil > 0.115 && dz < 0.0 {
                Some((Frucht::Wein, (dx / (100.0 * steil), dz / (100.0 * steil))))
            } else if da[1] > da[0] || r.next_f32() < 0.09 + 0.0011 * (h - 130.0).clamp(0.0, 640.0) + 0.16 * (0.5 - gut).max(0.0) + 0.8 * (boden.naesse - 0.45).max(0.0) {
                // (orchards by the villages)
                let dorf = weit(m, g.mitte) < 620.0;
                Some((if h > 1050.0 { Frucht::Weide } else { match r.next_f32() { v if v < 0.40 => Frucht::Wiese, v if v < 0.72 => Frucht::Weide, v if v < if dorf { 0.80 } else { 0.95 } || h > 640.0 => Frucht::Heu, _ => Frucht::Obstwiese } }, lang))
            } else {
                None
            }
        };
        if let Some((frucht, reihe)) = eins {
            if let Some(p) = ringe.davor(ganz) {
                out.push((p, frucht, reihe));
            }
            return out;
        }
        // ---- the strips lie along its long side, or across it; their rows run along them
        let laengs = r.chance(if g.art == Flurart::Hufen { 0.96 } else { 0.62 });
        let (ueber, reihe) = if laengs { (quer, lang) } else { (lang, quer) };
        let (lo, hi) = spanne(&ganz, ueber);
        let n = if g.art == Flurart::Hufen { 1 + i32::from(r.chance(0.3)) } else { (((hi - lo) / g.streifen + 0.5) as i32).clamp(1, 24) };
        let mut von = lo;
        let mut vorher = None;
        for i in 0..n {
            let bis = if i + 1 == n { hi } else { lo + (hi - lo) * (i as f32 + 0.72 + 0.56 * r.next_f32()) / n as f32 };
            let mut p = geo::halb(&geo::halb(&ganz, ueber, bis - if i + 1 == n { 0.0 } else { 0.25 }), (-ueber.0, -ueber.1), -von);
            von = bis;
            let mut frucht = saat(g.mischung, gut, &mut r);
            if Some(frucht) == vorher {
                frucht = saat(g.mischung, gut, &mut r);
            }
            vorher = Some(frucht);
            if p.len() >= 3 && geo::flaeche(&p).abs() > 200.0 {
                p.truncate(14);
                if let Some(p) = ringe.davor(p) {
                    out.push((p, frucht, reihe));
                }
            }
        }
        out
    }

    /// the tracks along a parish's greater cuts, where they lead through open land; through a wood rides
    fn wege(&self, g: &Gemarkung, linien: &[(P, P, u32)], f: &Feld, w: &Wasser, ringe: &Ortsraender) -> Vec<Pfad> {
        let mut out = Vec::new();
        let mut linie = |a: P, b: P, chance_wald: f32, wurf: u32| {
            let l = weit(a, b);
            let n = (l / 18.0) as usize + 1;
            let schneise = unit(wurf, 1) < chance_wald;
            let mut teil: Vec<P> = Vec::new();
            let mut im_wald = false;
            let mut ab = |teil: &mut Vec<P>, wald: bool| {
                if teil.len() > 4 {
                    out.push(Pfad { klasse: if wald { Klasse::Waldweg } else { Klasse::Feldweg }, punkte: core::mem::take(teil) });
                }
                teil.clear();
            };
            for i in 0..=n {
                let t = i as f32 / n as f32;
                let (x, z) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                // (not ruled with a ruler)
                let p = (x + 3.0 * grad(x / 90.0, z / 90.0, self.salz ^ 0x3E1), z + 3.0 * grad(x / 90.0, z / 90.0, self.salz ^ 0x3E2));
                let d = self.grob(p.0, p.1);
                let wald = d.wald();
                let da = p.0 > X0 - RAND && p.0 < X1 + RAND && p.1 > Z0 - RAND && p.1 < Z1 + RAND && !crate::jenseits(p.0) && vom_platz(p.0, p.1) > 2300.0 && match d {
                    Decke::Wasser | Decke::Moor | Decke::Ort | Decke::Fels => false,
                    _ if wald => schneise && f.neigung(p.0, p.1, 25.0) < 0.13,
                    _ => f.neigung(p.0, p.1, 25.0) < 0.2,
                } && f.spline(p.0, p.1) < 1300.0 && !ringe.drin(p) && !w.fluss(p.0, p.1).is_some_and(|q| q[0] < 2.0 && q[2] > 1.2);
                if !da || wald != im_wald {
                    if da && !teil.is_empty() {
                        teil.push(p);
                    }
                    ab(&mut teil, im_wald);
                }
                im_wald = wald;
                if da {
                    teil.push(p);
                }
            }
            ab(&mut teil, im_wald);
        };
        for &(a, b, wurf) in linien {
            linie(a, b, 0.42, wurf);
        }
        // (along the parish's border, on one side of it only: the hash of the edge decides)
        for i in 0..g.ecken.len() {
            let (a, b) = (g.ecken[i], g.ecken[(i + 1) % g.ecken.len()]);
            let m = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
            let h = hash2((m.0 / 4.0) as i32, (m.1 / 4.0) as i32, self.salz ^ 0x3F2);
            let seite = (b.1 - a.1) > 0.0 || (b.1 - a.1) == 0.0 && b.0 > a.0;
            if seite && h % 100 < 45 {
                linie(a, b, 0.4, h);
            }
        }
        out
    }
}

/// the parishes: one for every village and hamlet, between them manors, commons, forests of the state; their borders half way to every neighbour; the way each
/// cuts its land
fn gemarkungen(f: &Feld, l: &Landschaft, orte: &[Ort], netz: &Planer, salz: u32, werk: &Werk) -> Vec<Gemarkung> {
    let mut sitze: Vec<P> = orte.iter().filter(|o| o.art > OrtArt::Stuetzpunkt && o.art <= OrtArt::Weiler).map(|o| (o.x, o.z)).collect();
    let mut rng = Rng::new(((salz as u64) << 20) ^ 0x3F1A_55C7);
    const G: f32 = 1500.0;
    let (gx, gz) = (((X1 - X0 + 2.0 * RAND) / G) as i32 + 1, ((Z1 - Z0 + 2.0 * RAND) / G) as i32 + 1);
    let nr = |p: P| ((floor_i((p.1 - Z0 + RAND) / G).clamp(0, gz - 1)) * gx + floor_i((p.0 - X0 + RAND) / G).clamp(0, gx - 1)) as usize;
    let mut korb: Vec<Vec<u32>> = vec![Vec::new(); (gx * gz) as usize];
    for (i, s) in sitze.iter().enumerate() {
        korb[nr(*s)].push(i as u32);
    }
    let nah = |korb: &[Vec<u32>], sitze: &[P], p: P, r: f32| {
        let (a, b) = (nr(p) as i32 % gx, nr(p) as i32 / gx);
        let q = (r / G) as i32 + 1;
        (b - q..=b + q).any(|j| (a - q..=a + q).any(|i| i >= 0 && j >= 0 && i < gx && j < gz && korb[(j * gx + i) as usize].iter().any(|&s| weit(sitze[s as usize], p) < r)))
    };
    for _ in 0..9000 {
        let p = (rng.range_f32(X0 - RAND, X1 + RAND), rng.range_f32(Z0 - RAND, Z1 + RAND));
        if !nah(&korb, &sitze, p, 1450.0 + 500.0 * grad(p.0 / 7000.0, p.1 / 7000.0, salz ^ 0x3B1)) {
            korb[nr(p)].push(sitze.len() as u32);
            sitze.push(p);
        }
    }
    let norden = matches!(l.plan.art, Grundplan::Kueste | Grundplan::Heide | Grundplan::Seenplatte);
    werk.alle(sitze.len(), &|i| {
        let m = sitze[i];
        let r = 5200.0;
        let mut p = vec![(m.0 - r, m.1 - r), (m.0 + r, m.1 - r), (m.0 + r, m.1 + r), (m.0 - r, m.1 + r)];
        let (a, b) = (nr(m) as i32 % gx, nr(m) as i32 / gx);
        for j in b - 5..=b + 5 {
            for k in a - 5..=a + 5 {
                if k < 0 || j < 0 || k >= gx || j >= gz {
                    continue;
                }
                for &s in &korb[(j * gx + k) as usize] {
                    if s as usize == i {
                        continue;
                    }
                    let q = sitze[s as usize];
                    p = geo::halb(&p, (q.0 - m.0, q.1 - m.1), 0.5 * (q.0 * q.0 + q.1 * q.1 - m.0 * m.0 - m.1 * m.1));
                }
            }
        }
        let samen = hash2(m.0 as i32, m.1 as i32, salz ^ 0x3C1);
        let mut r = Rng::new(samen as u64 ^ 0x5D1F);
        // (along the road that goes by, else along the slope, else as the country lies)
        let (hx, hz) = (f.spline(m.0 + 250.0, m.1) - f.spline(m.0 - 250.0, m.1), f.spline(m.0, m.1 + 250.0) - f.spline(m.0, m.1 - 250.0));
        let steil = sqrt(hx * hx + hz * hz) / 500.0;
        let dreh = match netz.richtung(m, 900.0) {
            Some(d) if r.chance(0.7) => d,
            _ if steil > 0.03 => { let l = sqrt(hx * hx + hz * hz); (-hz / l, hx / l) }
            _ => { let (s, c) = sin_cos(3.0 * grad(m.0 / 9000.0, m.1 / 9000.0, salz ^ 0x3C2)); (c, s) }
        };
        // ---- its way of cutting: that of the country round it (some 12 km across), as its landscape has it
        let g = l.boden(m.0, m.1).guete;
        let gegend = 0.5 + 0.55 * grad(m.0 / 12_000.0, m.1 / 12_000.0, salz ^ 0x3C3) + 0.22 * (r.next_f32() - 0.5);
        use Flurart as A;
        let wahl: [(f32, A); 4] = match l.plan.raum(m.0, m.1).map_or(Raumart::Gaeu, |r| r.art) {
            Raumart::Boerde => [(0.52, A::Gross), (0.80, A::Gewanne), (0.90, A::Streifen), (1.0, A::Hufen)],
            Raumart::Gaeu => [(0.34, A::Streifen), (0.74, A::Gewanne), (0.88, A::Bloecke), (1.0, A::Gross)],
            Raumart::Huegelland => [(0.34, A::Bloecke), (0.62, A::Streifen), (0.84, A::Gewanne), (1.0, A::Hufen)],
            Raumart::Waldberge => [(0.42, A::Bloecke), (0.72, A::Hufen), (0.92, A::Streifen), (1.0, A::Gewanne)],
            Raumart::Moraenen => [(0.56, A::Bloecke), (0.78, A::Gross), (0.92, A::Gewanne), (1.0, A::Hufen)],
            Raumart::Heide => [(0.40, A::Bloecke), (0.72, A::Gewanne), (0.88, A::Gross), (1.0, A::Streifen)],
            Raumart::Niederung => [(0.48, A::Hufen), (0.72, A::Streifen), (0.90, A::Gewanne), (1.0, A::Bloecke)],
            Raumart::Platte => [(0.34, A::Gross), (0.72, A::Gewanne), (0.90, A::Bloecke), (1.0, A::Streifen)],
        };
        let art = wahl.iter().find(|w| gegend < w.0).map_or(wahl[3].1, |w| w.1);
        let reich = (0.62 + 0.8 * g) * (1.0 - 2.4 * steil.min(0.2));
        let (ziel, streifen, hecken) = match art {
            A::Gewanne => (r.range_f32(7.5e4, 15.0e4) * reich, r.range_f32(42.0, 95.0), 0.15),
            A::Streifen => (r.range_f32(5.0e4, 9.5e4) * reich, r.range_f32(16.0, 36.0), 0.10),
            A::Bloecke => (r.range_f32(2.4e4, 5.6e4) * reich, 400.0, if norden { 0.95 } else { 0.55 }),
            A::Gross => (r.range_f32(24.0e4, 58.0e4) * reich, r.range_f32(210.0, 460.0), 0.05),
            A::Hufen => (6.0e4, r.range_f32(72.0, 135.0), 0.25),
        };
        Gemarkung { mitte: m, ecken: p, dreh, art, ziel, streifen, hecken, samen, mischung: (r.next_u64() % 6) as u8 }
    })
}

/// how far the places are built up: their outlines on the region's ground
struct Ortsraender {
    korb: Verzeichnis,
    ringe: Vec<Vec<P>>,
}

impl Ortsraender {
    fn neu(orte: &[Ort]) -> Ortsraender {
        let ringe: Vec<Vec<P>> = orte.iter().filter(|o| o.bestand.umriss.len() > 2).map(|o| o.bestand.umriss.iter().map(|p| (p.0 + o.x, p.1 + o.z)).collect()).collect();
        Ortsraender { korb: Verzeichnis::neu(&ringe.iter().map(|r| geo::kasten(r)).collect::<Vec<_>>()), ringe }
    }

    fn drin(&self, p: P) -> bool {
        self.korb.an(p.0, p.1).iter().any(|&n| crate::siedlung::geo::drin(&self.ringe[n as usize], p))
    }

    /// what of a field lies before the houses: cut along the outline's edge where it reaches in deepest, some times over
    fn davor(&self, mut p: Vec<P>) -> Option<Vec<P>> {
        let k = geo::kasten(&p);
        let m = ((k[0] + k[2]) * 0.5, (k[1] + k[3]) * 0.5);
        let mut nahe: Vec<u32> = Vec::new();
        for q in p.iter().copied().chain([m, (k[0], k[1]), (k[2], k[1]), (k[0], k[3]), (k[2], k[3])]) {
            for &n in self.korb.an(q.0, q.1) {
                if !nahe.contains(&n) {
                    nahe.push(n);
                }
            }
        }
        for n in nahe {
            let ring = &self.ringe[n as usize];
            for runde in 0..6 {
                // (its corners, points along its sides, its middle; the outline's own corners inside it)
                let mut tief = (1.0f32, (0.0f32, 0.0f32), 0.0f32);
                let mut pruefen = |q: P| {
                    let mut nah = (f32::MAX, 0usize);
                    for i in 0..ring.len() {
                        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                        let d = crate::lot(q.0, q.1, a.0, a.1, b.0, b.1)[0];
                        if d < nah.0 {
                            nah = (d, i);
                        }
                    }
                    let (a, b) = (ring[nah.1], ring[(nah.1 + 1) % ring.len()]);
                    let l = weit(a, b).max(0.01);
                    // (the outline is positive: its inside lies to the left; the side before it is where n . p is larger)
                    let aus = ((b.1 - a.1) / l, -(b.0 - a.0) / l);
                    let t = sqrt_fast(nah.0) + 0.01;
                    if t > tief.0 {
                        tief = (t, aus, aus.0 * a.0 + aus.1 * a.1);
                    }
                };
                for i in 0..p.len() {
                    let (a, b) = (p[i], p[(i + 1) % p.len()]);
                    let n = (weit(a, b) / 14.0) as usize + 1;
                    for j in 0..n {
                        let t = j as f32 / n as f32;
                        let q = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                        if crate::siedlung::geo::drin(ring, q) {
                            pruefen(q);
                        }
                    }
                }
                let mitte = geo::mitte(&p);
                if crate::siedlung::geo::drin(ring, mitte) {
                    pruefen(mitte);
                }
                if tief.0 <= 1.0 {
                    // (a corner of the outline that reaches into it from outside: cut there, square to the way to its middle)
                    let Some(q) = ring.iter().copied().find(|q| geo::drin(&p, q.0, q.1)) else { break };
                    let l = weit(q, mitte).max(0.01);
                    let aus = ((mitte.0 - q.0) / l, (mitte.1 - q.1) / l);
                    tief = (2.0, aus, aus.0 * q.0 + aus.1 * q.1);
                }
                if runde == 5 {
                    return None;
                }
                p = geo::halb(&p, (-tief.1.0, -tief.1.1), -(tief.2 + 2.5));
                if p.len() < 3 || geo::flaeche(&p).abs() < 250.0 {
                    return None;
                }
            }
        }
        p.truncate(14);
        Some(p)
    }
}

/// a crop out of a parish's mixture
fn saat(mischung: u8, g: f32, r: &mut Rng) -> Frucht {
    use Frucht as F;
    let v = r.next_f32();
    let liste: &[(f32, F)] = match mischung {
        0 => &[(0.34, F::Weizen), (0.18, F::Gerste), (0.16, F::Mais), (0.12, F::Raps), (0.08, F::Rueben), (0.08, F::Stoppel), (0.04, F::Acker)],
        1 => &[(0.26, F::Roggen), (0.16, F::Hafer), (0.16, F::Kartoffeln), (0.18, F::Mais), (0.10, F::Klee), (0.08, F::Acker), (0.06, F::Brache)],
        2 => &[(0.30, F::Mais), (0.24, F::Weizen), (0.14, F::Klee), (0.12, F::Wiese), (0.10, F::Stoppel), (0.10, F::Acker)],
        3 => &[(0.28, F::Weizen), (0.22, F::Rueben), (0.16, F::Raps), (0.12, F::Gerste), (0.10, F::Sonnenblumen), (0.12, F::Acker)],
        4 => &[(0.24, F::Gerste), (0.20, F::Raps), (0.16, F::Weizen), (0.12, F::Sonnenblumen), (0.10, F::Hafer), (0.10, F::Stoppel), (0.08, F::Brache)],
        _ => &[(0.18, F::Weizen), (0.14, F::Kartoffeln), (0.12, F::Kohl), (0.12, F::Mais), (0.10, F::Roggen), (0.08, F::Spargel), (0.08, F::Rueben), (0.08, F::Klee), (0.10, F::Acker)],
    };
    let mut summe = 0.0;
    for &(p, f) in liste {
        summe += p;
        if v < summe {
            // (sugar beet and wheat want good soil)
            return if g < 0.25 && matches!(f, F::Rueben | F::Weizen) { F::Roggen } else { f };
        }
    }
    F::Weizen
}

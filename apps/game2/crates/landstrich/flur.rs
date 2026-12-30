//! What covers the land between the places.
//!
//! Woods, heath, bog, wet meadows, rock follow the ground: a raster of 12.5 m says for every place what grows there by itself (`Grund`: slope, soil, wet,
//! height, how near men live; waves of all sizes on top), so that a wood has bays and tongues, runs up a ravine and leaves a brook its meadow.  Men took the
//! rest, and their fields begin at their ways: what lies between roads, railways, brooks, woods and places is one piece (`flurnetz`), it is cut square to
//! its sides until each part is a block one ploughs (`flurteilen`), the greater cuts are tracks.  Which way the land lies turns slowly over the kilometres
//! (`Achsen`: roads and slopes say it).  First the cover (the forest roads need it), after roads and places the fields and the tracks; what a plough cannot
//! turn in becomes grass, a copse, an orchard.

use crate::flurnetz::{self, Linie, Mark, Rand};
use crate::flurteilen::{self, Wunsch};
use crate::form::Feld;
use crate::gelaende::{Hoehenstufe, Landschaft};
use crate::geo;
use crate::lichtungen::{self, Lichtung};
use crate::landschaft::{Gestein, Grundplan, Raumart};
use crate::math::sqrt;
use crate::netz::Netz;
use crate::noise::{fbm, floor_i, grad, hash2, sin_cos, smooth, sqrt_fast};
use crate::orte::{Ort, OrtArt};
use crate::rng::Rng;
use crate::siedlung::geo::duenn;
use crate::umriss::{innen, ring_runden, ringe};
use crate::typen::*;
use crate::wasser::Wasser;
use crate::{vom_platz, Verzeichnis, Werk, OST, RAND, X0, X1, Z0, Z1};
use alloc::vec;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU8, Ordering::Relaxed};

/// the raster of what covers the ground (m)
pub const JE: f32 = 12.5;
/// bits of the raster: this grows by itself, whatever field lies there on paper; too wet or too steep for a plough; vines ripen there; (while the fields are
/// made) a field lies there, afterwards: a clearing may reach there
const NATUR: u8 = 0x80;
const GRUEN: u8 = 0x40;
const WEIN: u8 = 0x20;
const DRIN: u8 = 0x10;
const LICHT: u8 = 0x10;
/// what of it says the cover
const DECKE: u8 = 0x0F;

/// how far a field stays from the middle of a track, of a strip of grass, from the furrow between two (m)
pub(crate) const WEG_AB: f32 = 2.6;
pub(crate) const RAIN_AB: f32 = 2.4;
pub(crate) const GRENZE_AB: f32 = 0.5;

#[derive(Default)]
pub struct Fluren {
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
    /// the clearings of the woods
    pub lichtungen: Vec<Lichtung>,
    lichtkorb: Verzeichnis,
}

crate::ablage::ablegbar!(Fluren { felder, punkte, korb, pfade, pfadstuecke, pfadkorb, raine, rainkorb, nx, nz, raster, salz, lichtungen, lichtkorb });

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
        // (one kind of wood passes into the next over some hundred metres, square by square)
        let n = s.nadel + 0.20 * grad(x / 640.0, z / 640.0, salz ^ 0x399) + 0.10 * mittel + 0.09 * klein + 0.15 * (crate::noise::rand01((x / JE) as i32, (z / JE) as i32, salz ^ 0x3A9) - 0.5) + mehr;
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
    // ---- the woods (their clearings: lichtungen)
    let wald = s.wald + welle;
    if wald > schwelle && !wein && s.nah > 30.0 {
        // (on dunes heath between the pines)
        if s.heide > 0.45 && grad(x / 2100.0, z / 2100.0, salz ^ 0x38A) + 0.35 * gross + 0.2 * mittel > 0.40 {
            return Decke::Heide as u8 | NATUR;
        }
        return baum(0.0) as u8;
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
        return Decke::Feld as u8 | WEIN;
    }
    // ---- too steep for any machine; too wet, too steep for a plough
    if s.steil + 0.12 * welle > 0.30 {
        return Decke::Wiese as u8 | NATUR;
    }
    if s.nass + 0.55 * welle > 0.66 || s.steil + 0.12 * welle > 0.135 {
        return Decke::Feld as u8 | GRUEN;
    }
    Decke::Feld as u8
}

// ---- the way the land lies

/// how men laid their fields out: as the roads by which they lie, as the slope, and where neither says anything as beyond.  A field has two ways square to each
/// other, so the way is kept as four times its angle (there north and east are one); it turns slowly, over kilometres, and nowhere at a line
struct Achsen {
    nx: usize,
    nz: usize,
    v: Vec<P>,
}

const ACHSEN_M: f32 = 200.0;

impl Achsen {
    fn neu(netz: &Netz, f: &Feld, salz: u32, werk: &Werk) -> Achsen {
        let (nx, nz) = (((X1 - X0 + 2.0 * RAND) / ACHSEN_M) as usize + 1, ((Z1 - Z0 + 2.0 * RAND) / ACHSEN_M) as usize + 1);
        let vier = |r: P| { let q = (r.0 * r.0 - r.1 * r.1, 2.0 * r.0 * r.1); (q.0 * q.0 - q.1 * q.1, 2.0 * q.0 * q.1) };
        // ---- what says so: the slope, more the steeper it is; the roads
        let mut quelle: Vec<(P, f32)> = werk.alle(nz, &|j| {
            let z = j as f32 * ACHSEN_M + Z0 - RAND;
            (0..nx).map(|i| {
                let x = i as f32 * ACHSEN_M + X0 - RAND;
                let (dx, dz) = (f.spline(x + 90.0, z) - f.spline(x - 90.0, z), f.spline(x, z + 90.0) - f.spline(x, z - 90.0));
                let l = sqrt_fast(dx * dx + dz * dz).max(1.0e-4);
                let g = 1.5 * smooth(0.035, 0.12, l / 180.0);
                let r = vier((dx / l, dz / l));
                ((r.0 * g, r.1 * g), g)
            }).collect::<Vec<_>>()
        }).concat();
        for t in netz.stuecke.iter().filter(|t| !t.tunnel) {
            let l = weit(t.a, t.b);
            if l < 0.5 {
                continue;
            }
            let g = l / ACHSEN_M * match t.klasse { Klasse::Autobahn | Klasse::Haupt | Klasse::Neben => 1.6, Klasse::Weg => 1.2, Klasse::Bahn => 0.8, _ => 0.6 };
            let r = vier(((t.b.0 - t.a.0) / l, (t.b.1 - t.a.1) / l));
            let i = floor_i((0.5 * (t.a.0 + t.b.0) - X0 + RAND) / ACHSEN_M + 0.5).clamp(0, nx as i32 - 1) as usize;
            let k = floor_i((0.5 * (t.a.1 + t.b.1) - Z0 + RAND) / ACHSEN_M + 0.5).clamp(0, nz as i32 - 1) as usize;
            let q = &mut quelle[k * nx + i];
            q.0 = (q.0.0 + g * r.0, q.0.1 + g * r.1);
            q.1 += g;
        }
        // ---- and what lies between takes it from its neighbours
        let mut v: Vec<P> = (0..nx * nz).map(|k| {
            let (s, c) = sin_cos(4.0 * 1.6 * grad((k % nx) as f32 / 45.0, (k / nx) as f32 / 45.0, salz ^ 0x3C2));
            (0.2 * c, 0.2 * s)
        }).collect();
        for _ in 0..56 {
            let alt = &v;
            v = werk.alle(nz, &|j| {
                (0..nx).map(|i| {
                    let an = |a: usize, b: usize| alt[b * nx + a];
                    let n = [an(i.saturating_sub(1), j), an((i + 1).min(nx - 1), j), an(i, j.saturating_sub(1)), an(i, (j + 1).min(nz - 1))];
                    let q = quelle[j * nx + i];
                    let s = n.iter().fold((q.0.0, q.0.1), |s, n| (s.0 + 0.25 * n.0, s.1 + 0.25 * n.1));
                    (s.0 / (1.0 + q.1), s.1 / (1.0 + q.1))
                }).collect::<Vec<_>>()
            }).concat();
        }
        Achsen { nx, nz, v }
    }

    fn an(&self, p: P) -> P {
        let gx = ((p.0 - X0 + RAND) / ACHSEN_M).clamp(0.0, (self.nx - 1) as f32 - 0.001);
        let gz = ((p.1 - Z0 + RAND) / ACHSEN_M).clamp(0.0, (self.nz - 1) as f32 - 0.001);
        let (i, j) = (gx as usize, gz as usize);
        let (u, w) = (gx - i as f32, gz - j as f32);
        let k = j * self.nx + i;
        let m = |f: fn(&P) -> f32| (f(&self.v[k]) * (1.0 - u) + f(&self.v[k + 1]) * u) * (1.0 - w) + (f(&self.v[k + self.nx]) * (1.0 - u) + f(&self.v[k + self.nx + 1]) * u) * w;
        let (s, c) = sin_cos(0.25 * crate::math::atan2(m(|q| q.1), m(|q| q.0)));
        (c, s)
    }
}

/// how many of the borders between fields are hedges or strips of grass about a place (0 .. 1): hardly any on the plains, most in the hills and by the sea.
/// It changes over some kilometres
pub fn hecken(l: &Landschaft, salz: u32, x: f32, z: f32) -> f32 {
    let norden = matches!(l.plan.art, Grundplan::Kueste | Grundplan::Heide | Grundplan::Seenplatte);
    let art: f32 = l.plan.raeume_an(x, z).map(|(r, w)| w * match r {
        Raumart::Boerde => 0.04,
        Raumart::Gaeu => 0.12,
        Raumart::Huegelland => 0.38,
        Raumart::Waldberge => 0.42,
        Raumart::Moraenen => if norden { 0.85 } else { 0.45 },
        Raumart::Heide => 0.45,
        Raumart::Niederung => if norden { 0.70 } else { 0.25 },
        Raumart::Platte => 0.16,
    }).sum();
    (art * (1.0 + 1.1 * grad(x / 5200.0, z / 5200.0, salz ^ 0x3C5))).clamp(0.02, 0.95)
}

/// a farm's meadow, a chapel's, a mast's in the open land has four sides, as the fields about it have (in a wood it stays the round clearing it was planned as)
pub fn hofwiesen(orte: &mut [Ort], fluren: &Fluren) {
    for o in orte.iter_mut().filter(|o| o.art == OrtArt::Einzel) {
        let um = (o.x, o.z);
        let Some(n) = o.bestand.flaechen.iter().position(|f| f.art == crate::typen::Grund::Wiese && f.ecken.len() > 10) else { continue };
        let m = geo::mitte(&o.bestand.flaechen[n].ecken);
        let r = sqrt(crate::umriss::flaeche(&o.bestand.flaechen[n].ecken).abs() / core::f32::consts::PI);
        let frei = (0..12).filter(|i| { let (s, c) = sin_cos(*i as f32 * core::f32::consts::TAU / 12.0); fluren.zelle(um.0 + m.0 + 1.35 * r * c, um.1 + m.1 + 1.35 * r * s) & (NATUR | DECKE) == 0 }).count();
        if frei < 7 {
            continue;
        }
        // (square to its yard; about everything that belongs to it)
        let hof = o.bestand.flaechen.iter().filter(|f| f.ecken.len() == 4).max_by(|a, b| crate::umriss::flaeche(&a.ecken).abs().total_cmp(&crate::umriss::flaeche(&b.ecken).abs()));
        let u = hof.map_or((1.0, 0.0), |f| { let (a, b) = (f.ecken[0], f.ecken[1]); let l = weit(a, b).max(0.1); ((b.0 - a.0) / l, (b.1 - a.1) / l) });
        let v = (-u.1, u.0);
        let mut k = [-0.90 * r, -0.86 * r, 0.90 * r, 0.86 * r];
        for q in o.bestand.flaechen.iter().enumerate().filter(|(i, _)| *i != n).flat_map(|(_, f)| f.ecken.iter().copied()).chain(o.bestand.haeuser.iter().map(|h| (h.x, h.z))) {
            let d = (q.0 - m.0, q.1 - m.1);
            let (x, z) = (d.0 * u.0 + d.1 * u.1, d.0 * v.0 + d.1 * v.1);
            k = [k[0].min(x - 4.0), k[1].min(z - 4.0), k[2].max(x + 4.0), k[3].max(z + 4.0)];
        }
        let e = |x: f32, z: f32| (m.0 + u.0 * x + v.0 * z, m.1 + u.1 * x + v.1 * z);
        o.bestand.flaechen[n].ecken = alloc::vec![e(k[0], k[1]), e(k[2], k[1]), e(k[2], k[3]), e(k[0], k[3])];
    }
}

/// everything a field ends at: roads and lanes with their verges, railways, brooks, places
fn linien(netz: &Netz, f: &Feld, w: &Wasser, orte: &[Ort]) -> Vec<Linie> {
    let mut out: Vec<Linie> = Vec::new();
    for s in &netz.strassen {
        // (what runs under the ground is no border)
        let mut von = 0;
        while von < s.punkte.len() {
            while von < s.punkte.len() && s.tunnel[von] {
                von += 1;
            }
            let mut bis = von;
            while bis < s.punkte.len() && !s.tunnel[bis] {
                bis += 1;
            }
            if bis - von >= 2 {
                let p = &s.punkte[von..bis];
                match s.klasse {
                    // (its banks are as broad as it is high there)
                    Klasse::Autobahn if !s.rampe => {
                        for i in (0..p.len() - 1).step_by(14) {
                            let q = &p[i..(i + 15).min(p.len())];
                            let hoch = (i..i + q.len()).filter(|k| !s.bruecke[von + k]).map(|k| s.y[von + k] - f.spline(s.punkte[von + k].0, s.punkte[von + k].1)).fold(0.0, f32::max);
                            out.push(Linie { p: duenn(q, 0.8), mark: Mark::neu(Rand::Bahn, damm_breit(s.halb, hoch) + 1.0), zu: false });
                        }
                    }
                    k => {
                        let mark = match k {
                            Klasse::Autobahn => Mark::neu(Rand::Bahn, s.halb + 8.0),
                            Klasse::Bahn => Mark::neu(Rand::Bahn, s.halb + 5.0),
                            Klasse::Haupt => Mark::neu(Rand::Weg, s.halb + 4.9),
                            Klasse::Neben => Mark::neu(Rand::Weg, s.halb + 3.6),
                            _ => Mark::neu(Rand::Weg, s.halb + 2.6),
                        };
                        out.push(Linie { p: duenn(p, 0.8), mark, zu: false });
                    }
                }
            }
            von = bis;
        }
    }
    for b in w.baender.iter() {
        let halb = b.halb.iter().copied().fold(0.0, f32::max);
        if halb > 0.6 {
            // (a strip along it is never ploughed)
            for i in (0..b.punkte.len().saturating_sub(1)).step_by(24) {
                let e = (i + 25).min(b.punkte.len());
                let halb = b.halb[i..e].iter().copied().fold(0.0, f32::max);
                out.push(Linie { p: duenn(&b.punkte[i..e], 1.5), mark: Mark::neu(Rand::Bach, halb + 5.5), zu: false });
            }
        }
    }
    for o in orte {
        // (a farm has no outline of its own: the greatest of its grounds is it)
        let ring = if o.bestand.umriss.len() > 2 { &o.bestand.umriss } else {
            match o.bestand.flaechen.iter().map(|f| &f.ecken).filter(|e| e.len() > 2).max_by(|a, b| crate::umriss::flaeche(a).abs().total_cmp(&crate::umriss::flaeche(b).abs())) { Some(e) => e, None => continue }
        };
        let p: Vec<P> = ring.iter().map(|p| (p.0 + o.x, p.1 + o.z)).collect();
        out.push(Linie { p: geo::ring_duenn(&p, 1.6), mark: Mark::neu(Rand::Ort, 2.5), zu: true });
        // (a yard's tracks, a siding, as far as they reach out of the town)
        for g in o.bestand.gleise.iter().filter(|g| g.len() > 1) {
            let p: Vec<P> = g.iter().map(|p| (p.0 + o.x, p.1 + o.z)).collect();
            out.push(Linie { p: duenn(&p, 0.4), mark: Mark::neu(Rand::Bahn, GLEISRAND), zu: false });
        }
    }
    out
}

/// so far from the middle of a yard's track a field ends (m); nearer to the line than that what lies between both is no field
const GLEISRAND: f32 = 6.5;
const GLEISNAH: f32 = 46.0;

/// straight across from the tracks of the places' yards and sidings to the line beside them: whose, from there to there, every few metres
fn zwischen_gleisen(netz: &Netz, orte: &[Ort]) -> Vec<(u32, P, P)> {
    let bahn: Vec<(P, P)> = netz.stuecke.iter().filter(|t| t.klasse == Klasse::Bahn && !t.tunnel).map(|t| (t.a, t.b)).collect();
    let r = GLEISNAH;
    let korb = Verzeichnis::mit(100.0, &bahn.iter().map(|(a, b)| [a.0.min(b.0) - r, a.1.min(b.1) - r, a.0.max(b.0) + r, a.1.max(b.1) + r]).collect::<Vec<_>>());
    let mut v = Vec::new();
    for (nr, o) in orte.iter().enumerate() {
        for w in o.bestand.gleise.iter().flat_map(|g| g.windows(2)) {
            let (a, b) = ((w[0].0 + o.x, w[0].1 + o.z), (w[1].0 + o.x, w[1].1 + o.z));
            let l = weit(a, b);
            if l < 0.1 {
                continue;
            }
            let u = ((b.0 - a.0) / l, (b.1 - a.1) / l);
            let n = (l / 5.0) as usize + 1;
            for i in 0..n {
                let s = l * (i as f32 + 0.5) / n as f32;
                let p = (a.0 + u.0 * s, a.1 + u.1 * s);
                let mut best = (r * r, None);
                for &t in korb.an(p.0, p.1) {
                    let (c, d) = bahn[t as usize];
                    let q = crate::lot(p.0, p.1, c.0, c.1, d.0, d.1);
                    if q[0] < best.0 {
                        best = (q[0], Some((c.0 + (d.0 - c.0) * q[1], c.1 + (d.1 - c.1) * q[1])));
                    }
                }
                let q = |z: f32| (p.0 - u.1 * z, p.1 + u.0 * z);
                v.push((nr as u32, q(-GLEISRAND), q(GLEISRAND)));
                if let Some(e) = best.1 {
                    v.push((nr as u32, p, e));
                }
            }
        }
    }
    v
}

/// where a crop grows between tracks, or right beside one (wege::pruefen)
pub fn zwischen_gleisen_falsch(l: &crate::Landstrich) -> Vec<(P, f32)> {
    zwischen_gleisen(&l.netz, &l.orte).into_iter().filter_map(|(_, a, b)| {
        let n = (weit(a, b) / 3.0) as usize + 1;
        (0..=n).map(|i| { let t = i as f32 / n as f32; (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t) }).find(|p| l.fluren.feld(p.0, p.1).is_some_and(|f| crate::pruefen_flur::acker(f.frucht))).map(|p| (p, 1.0))
    }).collect()
}

/// how far from a motorway's middle its bank and the trough at its foot reach
fn damm_breit(halb: f32, hoch: f32) -> f32 {
    halb + (hoch / crate::netz::BOESCHUNG + 10.5).clamp(14.0, 30.0)
}

/// the parts of a raster (true) that hang together and are smaller than that many squares become the other kind
fn kleine_weg(v: &mut [bool], nx: usize, was: bool, unter: usize) {
    let mut gesehen = vec![false; v.len()];
    let mut haufen: Vec<u32> = Vec::new();
    for n in 0..v.len() {
        if v[n] != was || gesehen[n] {
            continue;
        }
        haufen.clear();
        haufen.push(n as u32);
        gesehen[n] = true;
        let mut i = 0;
        while i < haufen.len() {
            let q = haufen[i] as usize;
            i += 1;
            for r in [(!q.is_multiple_of(nx)).then(|| q - 1), ((q + 1) % nx != 0).then_some(q + 1), (q >= nx).then(|| q - nx), (q + nx < v.len()).then_some(q + nx)].into_iter().flatten() {
                if v[r] == was && !gesehen[r] {
                    gesehen[r] = true;
                    haufen.push(r as u32);
                }
            }
        }
        if haufen.len() < unter {
            haufen.iter().for_each(|q| v[*q as usize] = !was);
        }
    }
}

/// a field before it is one: its corners, its crop (or none yet: ploughed), the way its rows run
struct Schlag {
    p: Vec<P>,
    frucht: Option<Frucht>,
    reihe: P,
    wurf: u32,
}

/// what one piece of open land became
#[derive(Default)]
struct Bestellt {
    schlaege: Vec<Schlag>,
    wege: Vec<(P, P)>,
    /// copses
    gehoelz: Vec<Vec<P>>,
}

impl Fluren {
    /// what grows by itself
    pub fn neu(f: &Feld, w: &Wasser, l: &Landschaft, orte: &[Ort], salz: u32, werk: &Werk) -> Fluren {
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
        Fluren { nx, nz, raster, salz, ..Fluren::default() }
    }

    fn zelle(&self, x: f32, z: f32) -> u8 {
        let i = floor_i((x - X0 + RAND) / JE).clamp(0, self.nx as i32 - 1) as usize;
        let k = floor_i((z - Z0 + RAND) / JE).clamp(0, self.nz as i32 - 1) as usize;
        self.raster[k * self.nx + i]
    }

    /// the coarse cover as the raster has it
    #[inline]
    fn grob(&self, x: f32, z: f32) -> Decke {
        Decke::aus(self.zelle(x, z) & DECKE)
    }

    /// a place a little aside: the raster's squares do not show
    #[inline]
    fn zittern(&self, x: f32, z: f32) -> P {
        (x + 8.0 * grad(x / 21.0, z / 21.0, self.salz ^ 0x3D1), z + 8.0 * grad(x / 21.0, z / 21.0, self.salz ^ 0x3D2))
    }

    /// the clearings that may reach into a box (their numbers)
    pub fn lichtungen_im(&self, k: [f32; 4]) -> Vec<u32> {
        self.lichtkorb.kasten(k)
    }

    /// what kind of wood lies about a clearing
    pub fn wald_um(&self, l: &Lichtung) -> Decke {
        (0..6).map(|i| { let (s, c) = sin_cos(i as f32 * core::f32::consts::FRAC_PI_3); let r = l.weit() + 14.0; self.grob(l.mitte.0 + r * c, l.mitte.1 + r * s) }).find(|d| d.wald()).unwrap_or(Decke::Mischwald)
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
        let c = self.zelle(p.0, p.1);
        if c & LICHT != 0 && let Some(l) = self.lichtung(x, z) {
            return l.decke();
        }
        Decke::aus(c & DECKE)
    }

    /// the clearing a place lies in
    pub fn lichtung(&self, x: f32, z: f32) -> Option<&Lichtung> {
        self.lichtkorb.an(x, z).iter().map(|&n| &self.lichtungen[n as usize]).find(|l| l.tiefe(x, z) > 0.0)
    }

    /// the squares between a yard's tracks and beside them become grass
    fn gleise_frei(&self, zwischen: &[(u32, P, P)], orte: &[Ort], was: &dyn Fn(usize) -> u8, setzen: &dyn Fn(usize, u8)) {
        let g = |v: f32, o: f32, n: usize| floor_i((v - o + RAND) / JE).clamp(0, n as i32 - 1) as usize;
        for &(nr, a, b) in zwischen {
            let o = &orte[nr as usize];
            let n = (weit(a, b) / 3.0) as usize + 1;
            for i in 0..=n {
                let t = i as f32 / n as f32;
                let p = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                // (as one asks: `feld`)
                for p in [p, self.zittern(p.0, p.1)] {
                    let k = g(p.1, Z0, self.nz) * self.nx + g(p.0, X0, self.nx);
                    let d = was(k) & DECKE;
                    // (what is a place's by its plots alone, out beyond its outline, has fields about it)
                    if d != Decke::Wasser as u8 && (d != Decke::Ort as u8 || !innen(&o.bestand.umriss, p.0 - o.x, p.1 - o.z)) {
                        setzen(k, Decke::Wiese as u8 | NATUR);
                    }
                }
            }
        }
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
        // ---- between the line and the tracks beside it, a step beside every one of them: grass, nobody ploughs there
        let hofgleise = zwischen_gleisen(netz, orte);
        self.gleise_frei(&hofgleise, orte, &|k| raster[k].load(Relaxed), &|k, d| raster[k].store(d, Relaxed));
        // ---- a motorway's banks: grass from its edge to beyond the trough at their foot, however high it lies there
        self.raine = netz.stuecke.iter().filter(|t| t.klasse == Klasse::Autobahn && !t.tunnel && !t.bruecke).map(|t| {
            let m = (0.5 * (t.a.0 + t.b.0), 0.5 * (t.a.1 + t.b.1));
            let hoch = (0.5 * (t.y[0] + t.y[1]) - f.spline(m.0, m.1)).max(0.0);
            (t.a, t.b, damm_breit(t.halb, hoch))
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
        // ---- what lies between roads, brooks, woods and places
        let achsen = Achsen::neu(netz, f, self.salz, werk);
        let mut grenzen = linien(netz, f, w, orte);
        self.waldraender(&mut grenzen);
        let offen = |p: P| matches!(self.zelle(p.0, p.1) & (NATUR | DECKE), 0);
        let (stuecke, stiche) = flurnetz::flaechen(&grenzen, &|p| achsen.an(p), &offen, werk);
        drop(grenzen);
        let nahe = Verzeichnis::neu(&orte.iter().map(|o| { let r = o.gebaut() + 620.0; [o.x - r, o.z - r, o.x + r, o.z + r] }).collect::<Vec<_>>());
        let ich = &*self;
        let u = Umstand { f, l, achsen: &achsen, orte, nahe: &nahe };
        // (a piece in which some samples find open land)
        let offene: Vec<bool> = werk.alle(stuecke.len(), &|i| ich.ist_offen(&stuecke[i]));
        let mut alles: Vec<Bestellt> = werk.alle(stuecke.len(), &|i| if offene[i] { ich.aufteilen(&stuecke[i], &u) } else { Bestellt::default() });
        // ---- the raster learns where the fields are: a wood ends where they begin
        let raster: Vec<AtomicU8> = core::mem::take(&mut self.raster).into_iter().map(AtomicU8::new).collect();
        let (nx, nz) = (self.nx, self.nz);
        let fuellen = |p: &[P], f: &dyn Fn(usize)| {
            let k = geo::kasten(p);
            let i = |v: f32, o: f32, n: usize| floor_i((v - o + RAND) / JE).clamp(0, n as i32 - 1) as usize;
            for z in i(k[1], Z0, nz)..=i(k[3], Z0, nz) {
                for x in i(k[0], X0, nx)..=i(k[2], X0, nx) {
                    if innen(p, (x as f32 + 0.5) * JE + X0 - RAND, (z as f32 + 0.5) * JE + Z0 - RAND) {
                        f(z * nx + x);
                    }
                }
            }
        };
        (werk.viele)(stuecke.len(), &|i| {
            if offene[i] {
                let s = &stuecke[i];
                let p: Vec<P> = s.ecken.iter().map(|e| (e.p.0 + s.um.0, e.p.1 + s.um.1)).collect();
                fuellen(&p, &|k| { raster[k].fetch_or(DRIN, Relaxed); });
            }
        });
        (werk.viele)(raster.len().div_ceil(nx), &|z| {
            for a in &raster[z * nx..(z + 1) * nx] {
                let c = a.load(Relaxed);
                let d = c & DECKE;
                a.store(if d == Decke::Ort as u8 || d == Decke::Wasser as u8 {
                    c & !DRIN
                } else if c & DRIN != 0 {
                    Decke::Feld as u8 | c & (GRUEN | WEIN)
                } else if d == Decke::Feld as u8 {
                    Decke::Wiese as u8 | NATUR
                } else {
                    c
                }, Relaxed);
            }
        });
        for g in alles.iter().flat_map(|a| &a.gehoelz) {
            fuellen(g, &|k| if raster[k].load(Relaxed) & (DECKE | NATUR) == Decke::Feld as u8 { raster[k].store(Decke::Laubwald as u8, Relaxed) });
        }
        self.raster = raster.into_iter().map(|a| a.into_inner()).collect();
        // ---- the fields, their crops
        let mut wege: Vec<(P, P)> = stiche;
        let mut kaesten = Vec::new();
        let mut roh: Vec<(Option<Frucht>, u32)> = Vec::new();
        for b in &mut alles {
            wege.append(&mut b.wege);
            for mut s in b.schlaege.drain(..) {
                let mut tol = 0.8;
                while s.p.len() > 250 {
                    s.p = geo::ring_duenn(&s.p, tol);
                    tol *= 1.6;
                }
                kaesten.push(geo::kasten(&s.p));
                self.felder.push(Feldstueck { erster: self.punkte.len() as u32, zahl: s.p.len() as u8, frucht: s.frucht.unwrap_or(Frucht::Acker), reihe: s.reihe });
                self.punkte.extend(s.p);
                roh.push((s.frucht, s.wurf));
            }
        }
        // (a piece of open land that reaches in between the tracks has no field there)
        let raster: Vec<AtomicU8> = core::mem::take(&mut self.raster).into_iter().map(AtomicU8::new).collect();
        self.gleise_frei(&hofgleise, orte, &|k| raster[k].load(Relaxed), &|k, d| raster[k].store(d, Relaxed));
        self.raster = raster.into_iter().map(|a| a.into_inner()).collect();
        self.korb = Verzeichnis::mit(100.0, &kaesten);
        self.saeen(&roh, l, werk);
        for (_, frucht) in WILD {
            self.felder.push(Feldstueck { erster: 0, zahl: 0, frucht, reihe: (1.0, 0.0) });
        }
        // ---- the tracks
        let ich = &*self;
        let wege: Vec<Pfad> = werk.alle(wege.len(), &|i| ich.weg(wege[i], f, w, &ringe)).into_iter().flatten().flat_map(|p| ich.zu_feldern(p)).collect();
        self.pfade_setzen(wege);
        // ---- the clearings
        let wald = |p: P| Some(self.grob(p.0, p.1)).filter(|d| d.wald());
        let v = lichtungen::planen(f, w, l, netz, self.salz, &wald, werk);
        for l in &v {
            // (its edge reaches into the squares beside it: `zittern`)
            let k = lichtungen::kasten(l, 24.0, X0 - RAND, Z0 - RAND, JE, self.nx, self.nz);
            for z in k[1]..=k[3] {
                for c in &mut self.raster[z * self.nx + k[0]..=z * self.nx + k[2]] {
                    if Decke::aus(*c & DECKE).wald() {
                        *c |= LICHT;
                    }
                }
            }
        }
        self.lichtkorb = lichtungen::verzeichnis(&v);
        self.lichtungen = v;
    }

    /// where the open land ends at a wood, a heath, a meadow by the water: the raster's edge drawn as lines, without what is too small to be more than a bend
    fn waldraender(&self, out: &mut Vec<Linie>) {
        let (nx, nz) = (self.nx / 2, self.nz / 2);
        // (a square of 25 m is open where half of it is; a place's ground counts as open, its own outline is the line there)
        let mut offen: Vec<bool> = (0..nx * nz).map(|k| {
            let (x, z) = (2 * (k % nx), 2 * (k / nx));
            [(0, 0), (1, 0), (0, 1), (1, 1)].iter().filter(|q| { let c = self.raster[(z + q.1) * self.nx + x + q.0]; c & (NATUR | DECKE) == 0 || c & DECKE == Decke::Ort as u8 }).count() >= 2
        }).collect();
        // ---- no tongue of a field so narrow that no plough turns in it, no field smaller than two hectares in a wood, no wood smaller than half of one
        let an = |v: &[bool], x: i32, z: i32| x >= 0 && z >= 0 && x < nx as i32 && z < nz as i32 && v[z as usize * nx + x as usize];
        let runde = |v: &[bool], alle: bool| -> Vec<bool> { (0..nx * nz).map(|k| { let (x, z) = ((k % nx) as i32, (k / nx) as i32); let mut n = (-1..=1).flat_map(|b| (-1..=1).map(move |a| (a, b))).map(|(a, b)| an(v, x + a, z + b)); if alle { n.all(|q| q) } else { n.any(|q| q) } }).collect() };
        let auf = runde(&runde(&offen, true), false);
        offen.iter_mut().zip(auf).for_each(|(o, a)| *o &= a);
        kleine_weg(&mut offen, nx, true, 32);
        kleine_weg(&mut offen, nx, false, 8);
        // ---- smooth, then as rings of straight pieces
        let mut v: Vec<f32> = offen.iter().map(|o| if *o { -1.0 } else { 1.0 }).collect();
        for _ in 0..2 {
            let alt = v.clone();
            for z in 1..nz - 1 {
                for x in 1..nx - 1 {
                    let k = z * nx + x;
                    v[k] = 0.25 * alt[k] + 0.125 * (alt[k - 1] + alt[k + 1] + alt[k - nx] + alt[k + nx]) + 0.0625 * (alt[k - nx - 1] + alt[k - nx + 1] + alt[k + nx - 1] + alt[k + nx + 1]);
                }
            }
        }
        for k in 0..v.len() {
            if k < nx || k >= nx * (nz - 1) || k % nx == 0 || k % nx == nx - 1 {
                v[k] = 1.0;
            } else if v[k] == 0.0 {
                v[k] = 0.01;
            }
        }
        for mut r in ringe(&v, nx, nz, 2.0 * JE, (X0 - RAND + JE, Z0 - RAND + JE)) {
            ring_runden(&mut r, 1);
            let p = geo::ring_duenn(&r, 4.5);
            if p.len() > 2 {
                out.push(Linie { p, mark: Mark::neu(Rand::Natur, 1.0), zu: true });
            }
        }
    }

    /// is most of a piece open land
    fn ist_offen(&self, s: &flurnetz::Flaeche) -> bool {
        let p: Vec<P> = s.ecken.iter().map(|e| e.p).collect();
        let k = geo::kasten(&p);
        let n = (((k[2] - k[0]).max(k[3] - k[1]) / 30.0) as i32).clamp(6, 40);
        let (mut alle, mut da) = (0, 0);
        for j in 0..n {
            for i in 0..n {
                let q = (k[0] + (k[2] - k[0]) * (i as f32 + 0.5) / n as f32, k[1] + (k[3] - k[1]) * (j as f32 + 0.5) / n as f32);
                if innen(&p, q.0, q.1) {
                    alle += 1;
                    da += i32::from(self.zelle(q.0 + s.um.0, q.1 + s.um.1) & (NATUR | DECKE) == 0);
                }
            }
        }
        2 * da > alle && {
            let m = (0.5 * (k[0] + k[2]) + s.um.0, 0.5 * (k[1] + k[3]) + s.um.1);
            !(crate::jenseits(m.0) || vom_platz(m.0, m.1) < 2100.0)
        }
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
            [a, m, b].iter().any(|q| [1.0f32, -1.0].iter().any(|s| self.zelle(q.0 + s * n.0, q.1 + s * n.1) & (NATUR | DECKE) == Decke::Feld as u8))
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
        let c = if c & LICHT != 0 && let Some(l) = self.lichtung(x, z) { l.decke() as u8 | NATUR } else { c };
        if c & NATUR != 0 {
            let d = Decke::aus(c & DECKE);
            let n = WILD.iter().position(|w| w.0 == d)?;
            return self.felder.len().checked_sub(WILD.len()).map(|k| &self.felder[k + n]);
        }
        self.korb.an(x, z).iter().map(|&n| &self.felder[n as usize]).find(|f| !matches!(f.frucht, Frucht::Heide | Frucht::Moor) && innen(self.ecken(f), x, z))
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

    /// one piece of open land: its fields, its tracks, what is left over
    fn aufteilen(&self, s: &flurnetz::Flaeche, u: &Umstand) -> Bestellt {
        let mut out = Bestellt::default();
        let um = s.um;
        let ansatz = s.ecken.iter().filter(|e| e.knoten).map(|e| e.p).collect();
        let samen = hash2((um.0 * 2.0) as i32, (um.1 * 2.0) as i32, self.salz ^ 0x3C1);
        let e = flurteilen::teilen(s.ecken.clone(), ansatz, samen, &|p| u.wunsch((p.0 + um.0, p.1 + um.1), self.salz));
        out.wege.extend(e.wege.iter().map(|w| ((w.0.0 + um.0, w.0.1 + um.1), (w.1.0 + um.0, w.1.1 + um.1))));
        for t in e.teile {
            let Some(p) = flurteilen::einruecken(&t.ecken) else { continue };
            // (off a road over its verge, where no track leads in)
            if !t.rest && !t.ecken.iter().any(|e| e.mark.art == Rand::Feldweg) && let Some(w) = einfahrt(&t.ecken, t.wurf) {
                out.wege.push(((w.0.0 + um.0, w.0.1 + um.1), (w.1.0 + um.0, w.1.1 + um.1)));
            }
            self.schlag(&t, p, um, u, &mut out);
        }
        out
    }

    /// what becomes of a piece: a field, grass, vines, an orchard, a copse
    fn schlag(&self, t: &flurteilen::Teil, p: Vec<P>, um: P, u: &Umstand, out: &mut Bestellt) {
        let m = geo::schwerpunkt(&p);
        let (x, z) = (m.0 + um.0, m.1 + um.1);
        let mut r = Rng::new(t.wurf as u64 ^ 0x77AA_1290);
        let h = u.f.spline(x, z);
        if h > 1300.0 || h > 1050.0 && r.chance(0.45) {
            return;
        }
        // ---- how much of it is too wet or too steep for a plough, how much is a vineyard's slope
        let k = geo::kasten(&p);
        let (mut alle, mut gruen, mut wein) = (0.0f32, 0.0f32, 0.0f32);
        for i in 0..36 {
            let q = (k[0] + (k[2] - k[0]) * ((i % 6) as f32 + 0.5) / 6.0, k[1] + (k[3] - k[1]) * ((i / 6) as f32 + 0.5) / 6.0);
            if innen(&p, q.0, q.1) {
                let c = self.zelle(q.0 + um.0, q.1 + um.1);
                alle += 1.0;
                gruen += f32::from(u8::from(c & GRUEN != 0));
                wein += f32::from(u8::from(c & WEIN != 0));
            }
        }
        let alle = alle.max(1.0);
        let boden = u.l.boden(x, z);
        let nah = u.nah((x, z));
        let flaeche = crate::umriss::flaeche(&p);
        let achse = u.achsen.an((x, z));
        let (_, _, lang) = flurteilen::rechteck(&t.ecken, &flurteilen::hauptwege(&t.ecken, achse));
        let ort = |p: Vec<P>| -> Vec<P> { p.into_iter().map(|q| (q.0 + um.0, q.1 + um.1)).collect() };
        let seite = |a: Rand| t.ecken.iter().any(|e| e.mark.art == a);
        let hecken = hecken(u.l, self.salz, x, z);
        let v = r.next_f32();
        use Frucht as F;
        // ---- what is left over: bushes and trees, an orchard by the village, weeds and flowers, grass
        if t.rest {
            if (500.0..13_000.0).contains(&flaeche) && (seite(Rand::Natur) && v < 0.42 || v < 0.16 + 0.34 * hecken) && nah > 60.0 {
                out.gehoelz.push(ort(p));
                return;
            }
            let frucht = if seite(Rand::Bach) { F::Wiese } else if nah < 420.0 && v > 0.55 && h < 640.0 { F::Obstwiese } else if v < 0.72 { F::Brache } else { F::Wiese };
            out.schlaege.push(Schlag { p: ort(p), frucht: Some(frucht), reihe: lang, wurf: t.wurf });
            return;
        }
        if flaeche < 16_000.0 && nah > 150.0 && r.next_f32() < 0.05 + 0.10 * hecken {
            out.gehoelz.push(ort(p));
            return;
        }
        let (dx, dz) = (u.f.spline(x + 50.0, z) - u.f.spline(x - 50.0, z), u.f.spline(x, z + 50.0) - u.f.spline(x, z - 50.0));
        let steil = sqrt(dx * dx + dz * dz) / 100.0;
        // (vines stand in rows down the slope)
        let (frucht, reihe) = if wein > 0.5 * alle && steil > 0.09 {
            (Some(F::Wein), (dx / (100.0 * steil), dz / (100.0 * steil)))
        } else {
            // (grass where it is wet or steep or high, round the villages, and where no way leads to)
            let gras = 0.07 + 0.0010 * (h - 130.0).clamp(0.0, 640.0) + 0.18 * (0.5 - boden.guete).max(0.0) + 0.9 * (boden.naesse - 0.42).max(0.0) + 0.42 * (1.0 - smooth(40.0, 420.0, nah)) + 0.12 * hecken;
            let weg = t.ecken.iter().any(|e| e.mark.zugang());
            let frucht = if 2.0 * gruen > alle || !weg || r.next_f32() < gras {
                Some(match r.next_f32() {
                    _ if h > 1050.0 => F::Weide,
                    v if v < 0.40 => F::Wiese,
                    v if v < 0.70 => F::Weide,
                    v if v < if nah < 420.0 { 0.80 } else { 0.96 } || h > 640.0 || flaeche > 45_000.0 => F::Heu,
                    _ => F::Obstwiese,
                })
            } else {
                None
            };
            (frucht, lang)
        };
        out.schlaege.push(Schlag { p: ort(p), frucht, reihe, wurf: t.wurf });
    }

    /// what grows on the ploughed ones: as the country about them has it, hardly ever what the field beside has
    fn saeen(&mut self, roh: &[(Option<Frucht>, u32)], l: &Landschaft, werk: &Werk) {
        let ich = &*self;
        let nachbarn: Vec<Vec<u32>> = werk.alle(roh.len(), &|n| {
            let e = ich.ecken(&ich.felder[n]);
            let mut v: Vec<u32> = Vec::new();
            for i in 0..e.len() {
                let (a, b) = (e[i], e[(i + 1) % e.len()]);
                let l = weit(a, b);
                if l < 12.0 {
                    continue;
                }
                for t in [0.2f32, 0.5, 0.8] {
                    // (to the side outside: over the furrow, over the track)
                    let q = (a.0 + (b.0 - a.0) * t + 6.5 * (b.1 - a.1) / l, a.1 + (b.1 - a.1) * t - 6.5 * (b.0 - a.0) / l);
                    if let Some(&m) = ich.korb.an(q.0, q.1).iter().find(|m| **m != n as u32 && innen(ich.ecken(&ich.felder[**m as usize]), q.0, q.1)) && !v.contains(&m) {
                        v.push(m);
                    }
                }
            }
            v
        });
        for (n, (frucht, wurf)) in roh.iter().enumerate() {
            if frucht.is_some() {
                continue;
            }
            let m = geo::schwerpunkt(self.ecken(&self.felder[n]));
            let gut = l.boden(m.0, m.1).guete;
            let mut r = Rng::new(*wurf as u64 ^ 0x5D1F);
            // (what a country sows most passes into the next one's over some kilometres)
            let land = 3.0 + 4.6 * fbm(m.0 / 9000.0, m.1 / 9000.0, self.salz ^ 0x3C4, 2);
            let mut wahl = Frucht::Weizen;
            for _ in 0..6 {
                wahl = saat((land + 1.6 * (r.next_f32() - 0.5)).clamp(0.0, 5.9) as u8, gut, &mut r);
                if !nachbarn[n].iter().any(|m| self.felder[*m as usize].frucht == wahl && (*m < n as u32 || roh[*m as usize].0.is_some())) {
                    break;
                }
            }
            self.felder[n].frucht = wahl;
        }
    }

    /// a track from here to there, where the ground bears one
    fn weg(&self, (a, b): (P, P), f: &Feld, w: &Wasser, ringe: &Ortsraender) -> Vec<Pfad> {
        let mut out = Vec::new();
        let n = (weit(a, b) / 18.0) as usize + 1;
        let mut teil: Vec<P> = Vec::new();
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let (x, z) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            // (not ruled with a ruler)
            let ende = smooth(0.0, 40.0, weit((x, z), a).min(weit((x, z), b)));
            let p = (x + 0.7 * ende * grad(x / 90.0, z / 90.0, self.salz ^ 0x3E1), z + 0.7 * ende * grad(x / 90.0, z / 90.0, self.salz ^ 0x3E2));
            let da = !matches!(self.grob(p.0, p.1), Decke::Wasser | Decke::Moor | Decke::Ort | Decke::Fels) && f.neigung(p.0, p.1, 25.0) < 0.26 && f.spline(p.0, p.1) < 1300.0 && !ringe.drin(p) && !w.fluss(p.0, p.1).is_some_and(|q| q[0] < 2.0 && q[2] > 1.2);
            if da {
                teil.push(p);
            }
            if (!da || i == n) && !teil.is_empty() {
                if teil.len() > 2 {
                    out.push(Pfad { klasse: Klasse::Feldweg, punkte: core::mem::take(&mut teil) });
                }
                teil.clear();
            }
        }
        out
    }
}

/// the way from the road into a field: straight over the verge, not at its middle
fn einfahrt(e: &[flurnetz::Eck], wurf: u32) -> Option<(P, P)> {
    let n = e.len();
    let (i, l) = (0..n).filter(|&i| e[i].mark.art == Rand::Weg).map(|i| (i, weit(e[i].p, e[(i + 1) % n].p))).max_by(|a, b| a.1.total_cmp(&b.1))?;
    if l < 24.0 {
        return None;
    }
    let (a, b) = (e[i].p, e[(i + 1) % n].p);
    let t = (if wurf & 1 == 0 { 0.16 } else { 0.84 }) * l;
    let r = ((b.0 - a.0) / l, (b.1 - a.1) / l);
    let von = (a.0 + r.0 * t, a.1 + r.1 * t);
    let ab = e[i].mark.ab() + 5.0;
    Some((von, (von.0 - r.1 * ab, von.1 + r.0 * ab)))
}

/// what decides how a place's land is cut
struct Umstand<'a> {
    f: &'a Feld,
    l: &'a Landschaft,
    achsen: &'a Achsen,
    orte: &'a [Ort],
    nahe: &'a Verzeichnis,
}

impl Umstand<'_> {
    /// how far the nearest houses are (m, up to 600)
    fn nah(&self, p: P) -> f32 {
        self.nahe.an(p.0, p.1).iter().map(|n| &self.orte[*n as usize]).filter(|o| !matches!(o.art, OrtArt::Platz | OrtArt::Einzel)).map(|o| weit((o.x, o.z), p) - o.gebaut()).fold(600.0, f32::min)
    }

    fn wunsch(&self, p: P, salz: u32) -> Wunsch {
        // (ha: the great fields of the plains, the small ones of the hills)
        let gross: f32 = self.l.plan.raeume_an(p.0, p.1).map(|(r, w)| w * match r {
            Raumart::Boerde => 15.0,
            Raumart::Gaeu => 8.0,
            Raumart::Huegelland => 5.6,
            Raumart::Waldberge => 3.8,
            Raumart::Moraenen => 8.5,
            Raumart::Heide => 8.0,
            Raumart::Niederung => 6.5,
            Raumart::Platte => 9.0,
        }).sum();
        let (dx, dz) = (self.f.spline(p.0 + 90.0, p.1) - self.f.spline(p.0 - 90.0, p.1), self.f.spline(p.0, p.1 + 90.0) - self.f.spline(p.0, p.1 - 90.0));
        let steil = sqrt(dx * dx + dz * dz) / 180.0;
        let gegend = 1.0 + 0.62 * grad(p.0 / 6200.0, p.1 / 6200.0, salz ^ 0x3C3);
        let ziel = 1.0e4 * gross * gegend * (0.72 + 0.56 * self.l.boden(p.0, p.1).guete) * (1.0 - 3.2 * steil.min(0.2)) * (0.36 + 0.64 * smooth(0.0, 480.0, self.nah(p)));
        let ziel = ziel.max(1.7e4);
        Wunsch { ziel, weg_ab: (3.4 * ziel).clamp(13.0e4, 56.0e4), rain: 0.06 + 0.75 * hecken(self.l, salz, p.0, p.1), achse: self.achsen.an(p) }
    }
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
}

/// a crop out of a country's mixture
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

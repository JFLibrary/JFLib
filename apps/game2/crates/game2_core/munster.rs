// munster -- (Munster) the second map: a training area in the Lüneburg Heath, after the one at Munster: purple heather, pines and birches,
// sand, a barracks with its vehicle park and a heliport, the ground where tanks learn to drive, a firing range with targets, a village of
// bare concrete to fight in
//
//   Gelaende     the ground: its heights and what grows on it on a grid of 1 m (the picture's terrain and the collision are the same
//                surface), what stands where
//   Karte        the map in a game: its trees (a tank knocks them down, a shell or a blast fells them), the range's targets, the score, the
//                earth that is dug, heaped up and thrown about (a blast on the ground leaves a crater)
//   wege         the ways a crew may take over the open land
//
// x to the east, z to the south, the middle of the area at (0, 0).  Everything comes out of the numbers here and a noise of their own:
// the same on every machine.

use alloc::format;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use base::rng::Pcg32;
use physics::math::{clamp, sin, sincos, sqrt};
use core::f64::consts::TAU;
use physics::{BodyId, Iso, Quat, RigidBody, Shape, Simulation, TriMesh, Vec3};

use crate::daten::{Daten, Wert};
use crate::{flugplatz, fluss, kaserne, land_boden, raeumbahn, schiessbahn};
use crate::wasser::Gewaesser;
use crate::welt::EBENE_WELT;

/// half the side of the area one can be in, the grid's spacing, its samples a side
pub const HALB: f64 = 1280.0;
pub const RASTER: f64 = 1.0;
pub const N: usize = 2561;
/// the slabs of concrete lie so far over the picture's ground (the collision's is their top)
pub const PLATTE: f64 = 0.06;

/// the middles and half sides of the places that are level: the barracks with the vehicle park, the heliport, the village; their height
pub const LAGER: [f64; 4] = [0.0, 900.0, 330.0, 220.0];
pub const HELI: [f64; 4] = [520.0, 800.0, 130.0, 120.0];
pub const DORF: [f64; 4] = [700.0, -600.0, 120.0, 100.0];
pub const LAGER_Y: f64 = 12.0;
pub const DORF_Y: f64 = 17.0;
/// the concrete of the vehicle park [x0, z0, x1, z1], the middles of the helicopters' pads, half a pad's side
pub const HOF: [f64; 4] = [-210.0, 730.0, 210.0, 862.0];
/// (three rows of five since the model list: closer together, the heliport as large as before)
pub const PADS: [[f64; 2]; 15] = {
    let mut p = [[0.0; 2]; 15];
    let mut k = 0;
    while k < 15 {
        p[k] = [430.0 + 47.0 * (k % 5) as f64, 697.0 + 55.0 * (k / 5) as f64];
        k += 1;
    }
    p
};
pub const PAD: f64 = 13.0;
/// the range: its middle, half its width, the line one fires from, where its targets end
pub const BAHN_X: f64 = -640.0;
pub const BAHN_B: f64 = 150.0;
pub const BAHN_Z: f64 = 380.0;
pub const BAHN_ENDE: f64 = -1060.0;
/// the driving ground: its middle, its radius; the pool in it: its middle, its half axes; how deep, how deep the water stands in it
pub const UEBUNG: [f64; 3] = [440.0, 90.0, 300.0];
pub const FURT: [f64; 4] = [330.0, 40.0, 42.0, 17.0];
pub const FURT_TIEFE: f64 = 1.9;
pub const WASSER: f64 = 1.05;
const FURT_RAND: f64 = 8.6;
/// the ditch no tank gets over without a bridge: from x to x at z, half its width, its depth
pub const GRABEN: [f64; 5] = [560.0, 680.0, 60.0, 3.0, 3.4];
const GRABEN_Y: f64 = 9.0;

/// half the width of the road of concrete slabs
pub const STRASSE_B: f64 = 3.6;
const BETON: [&[[f64; 2]]; 4] = [
    &[[0.0, 735.0], [0.0, 640.0], [-40.0, 560.0], [-190.0, 500.0], [-380.0, 450.0], [-520.0, 420.0], [-640.0, 412.0], [-800.0, 412.0]],
    &[[0.0, 640.0], [90.0, 560.0], [180.0, 490.0], [300.0, 440.0], [430.0, 415.0], [600.0, 420.0], [740.0, 380.0], [830.0, 250.0], [850.0, 60.0], [840.0, -150.0], [790.0, -340.0], [720.0, -470.0], [700.0, -520.0]],
    &[[208.0, 800.0], [300.0, 800.0], [395.0, 770.0]],
    // (to the airfield)
    &[[-800.0, 412.0], [-850.0, 425.0], [-892.0, 452.0], [-946.0, 460.0]],
];
/// (a region round the area) the way out into it: from the barracks' western gate along the fence, round its south-western corner, through the
/// wood to the map's southern edge.  There the region's road goes on: its last point, straight to the south
pub const AUSFAHRT: [[f64; 2]; 12] = [
    [-279.4, 903.0], [-278.8, 960.0], [-278.8, 1040.0], [-278.0, 1100.0], [-262.0, 1142.0], [-205.0, 1168.0], [-110.0, 1180.0], [0.0, 1192.0], [74.0, 1208.0], [110.0, 1234.0], [120.0, 1262.0], [120.0, 1280.0],
];
const SANDWEGE: [&[[f64; 2]]; 8] = [
    &[[-40.0, 560.0], [-70.0, 400.0], [-20.0, 240.0], [-90.0, 60.0], [-60.0, -140.0], [-150.0, -330.0], [-80.0, -540.0], [-180.0, -760.0], [-60.0, -960.0], [160.0, -1060.0]],
    &[[-20.0, 240.0], [130.0, 200.0], [260.0, 180.0], [330.0, 120.0]],
    &[[-60.0, -140.0], [120.0, -230.0], [300.0, -260.0], [470.0, -380.0], [600.0, -520.0], [650.0, -570.0]],
    &[[-80.0, -540.0], [90.0, -620.0], [300.0, -700.0], [480.0, -680.0], [620.0, -640.0]],
    &[[850.0, 60.0], [980.0, -20.0], [1050.0, -240.0], [1000.0, -480.0], [880.0, -600.0], [760.0, -610.0]],
    &[[300.0, 440.0], [350.0, 330.0], [470.0, 280.0], [600.0, 250.0], [690.0, 130.0], [660.0, -20.0], [540.0, -90.0], [400.0, -80.0], [300.0, -10.0], [260.0, 120.0], [300.0, 260.0], [350.0, 330.0]],
    &[[-180.0, -760.0], [-340.0, -900.0], [-420.0, -1100.0]],
    // (from the clearing lane's start along its side to the road, and from there to its finish, raeumbahn.rs)
    &[[-560.0, 806.0], [-548.0, 812.0], [-531.0, 800.0], [-527.0, 740.0], [-527.0, 620.0], [-528.0, 520.0], [-522.0, 422.0], [-532.0, 505.0], [-556.0, 520.0], [-560.0, 542.0]],
];

// ---- noise

fn wuerfel(x: i64, z: i64, samen: u64) -> f64 {
    let mut h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (z as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ samen.wrapping_mul(0x1656_67B1_9E37_79F9);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((h ^ (h >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

fn ganz(v: f64) -> i64 {
    let i = v as i64;
    if (i as f64) > v { i - 1 } else { i }
}

/// a number 0 .. 1 of its own for every square (no neighbour knows the other)
pub fn wurf(x: i64, z: i64, samen: u64) -> f64 {
    wuerfel(x, z, samen)
}

/// smooth noise, 0 .. 1, its humps about `weit` metres apart
pub fn rausch(x: f64, z: f64, weit: f64, samen: u64) -> f64 {
    let (u, v) = (x / weit, z / weit);
    let (i, k) = (ganz(u), ganz(v));
    let w = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (a, b) = (w(u - i as f64), w(v - k as f64));
    let q = |di: i64, dk: i64| wuerfel(i + di, k + dk, samen);
    let oben = q(0, 0) + (q(1, 0) - q(0, 0)) * a;
    let unten = q(0, 1) + (q(1, 1) - q(0, 1)) * a;
    oben + (unten - oben) * b
}

/// 0 at a, 1 at b (a may be the larger one), smooth between
pub fn stufe(a: f64, b: f64, x: f64) -> f64 {
    let u = clamp((x - a) / (b - a), 0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn misch(a: f64, b: f64, k: f64) -> f64 {
    a + (b - a) * k
}

/// how far outside a box [middle x, middle z, half, half] a point is (0 inside)
fn kasten(q: [f64; 4], x: f64, z: f64) -> f64 {
    let (a, b) = (((x - q[0]).abs() - q[2]).max(0.0), ((z - q[1]).abs() - q[3]).max(0.0));
    sqrt(a * a + b * b)
}

/// how far a point is from a line of points
fn abstand(p: &[[f64; 2]], x: f64, z: f64) -> f64 {
    let mut best = f64::INFINITY;
    for w in p.windows(2) {
        let (a, d) = (w[0], [w[1][0] - w[0][0], w[1][1] - w[0][1]]);
        let t = clamp(((x - a[0]) * d[0] + (z - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-9), 0.0, 1.0);
        let (u, v) = (x - a[0] - d[0] * t, z - a[1] - d[1] * t);
        best = best.min(u * u + v * v);
    }
    sqrt(best)
}

/// the bends of a way, rounded (Catmull and Rom)
pub fn runden(p: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let n = p.len();
    let mut out = Vec::new();
    for i in 0..n - 1 {
        let g = |k: i64| p[k.clamp(0, n as i64 - 1) as usize];
        let (a, b, c, d) = (g(i as i64 - 1), g(i as i64), g(i as i64 + 1), g(i as i64 + 2));
        for s in 0..8 {
            let t = s as f64 / 8.0;
            let f = |k: usize| 0.5 * (2.0 * b[k] + (c[k] - a[k]) * t + (2.0 * a[k] - 5.0 * b[k] + 4.0 * c[k] - d[k]) * t * t + (3.0 * b[k] - a[k] - 3.0 * c[k] + d[k]) * t * t * t);
            out.push([f(0), f(1)]);
        }
    }
    out.push(p[n - 1]);
    out
}

/// the large shapes of the land: what the last ice left, with the level places (the small humps come later)
fn gross(x: f64, z: f64) -> f64 {
    let mut h = 9.0 + 24.0 * (rausch(x, z, 620.0, 11) - 0.5) + 9.0 * (rausch(x, z, 210.0, 12) - 0.5);
    // the ridge in the north, over which one sees the whole area
    h += 13.0 * stufe(-560.0, -900.0, z) * (0.55 + 0.45 * rausch(x, z, 300.0, 13));
    // ---- the range: a long level trough with a bank on both sides and a high one at its end
    let quer = (x - BAHN_X).abs();
    if z < BAHN_Z + 130.0 && quer < BAHN_B + 90.0 {
        let t = clamp((BAHN_Z - z) / (BAHN_Z - BAHN_ENDE), 0.0, 1.0);
        let sohle = misch(LAGER_Y - 1.0, 7.5, stufe(0.0, 0.35, t)) + 1.6 * sin(9.0 * t) * stufe(0.12, 0.3, t);
        let wall = 3.6 * stufe(BAHN_B - 6.0, BAHN_B + 8.0, quer) * stufe(BAHN_B + 34.0, BAHN_B + 16.0, quer) * stufe(0.03, 0.08, t);
        let innen = stufe(BAHN_B + 85.0, BAHN_B + 10.0, quer) * stufe(BAHN_Z + 125.0, BAHN_Z + 60.0, z) * stufe(BAHN_ENDE - 130.0, BAHN_ENDE - 60.0, z);
        let ende = 13.0 * stufe(BAHN_ENDE + 14.0, BAHN_ENDE - 8.0, z) * stufe(BAHN_B + 60.0, BAHN_B - 10.0, quer);
        h = misch(h, sohle, innen) + (wall + ende) * innen;
    }
    // ---- the driving ground: a shallow bowl
    let r = uebung_r(x, z);
    h = misch(h, 9.0 + 3.0 * (rausch(x, z, 120.0, 14) - 0.5), stufe(UEBUNG[2] + 90.0, UEBUNG[2] - 40.0, r));
    // ---- the level places
    for (q, y, weich) in [(LAGER, LAGER_Y, 110.0), (HELI, LAGER_Y, 90.0), (DORF, DORF_Y, 90.0), (flugplatz::PLATZ, flugplatz::PLATZ_Y, 52.0), (flugplatz::SCHWER_PLATZ, flugplatz::PLATZ_Y, 52.0), (raeumbahn::PLATZ, raeumbahn::PLATZ_Y, 40.0)] {
        h = misch(h, y, stufe(weich, 6.0, kasten(q, x, z)));
    }
    h = schiessbahn::hoehe(x, z, h);
    flugplatz::einflug(x, z, h)
}

fn uebung_r(x: f64, z: f64) -> f64 {
    sqrt((x - UEBUNG[0]) * (x - UEBUNG[0]) + (z - UEBUNG[1]) * (z - UEBUNG[1]))
}

/// what men have dug and heaped up on the driving ground
fn gegraben(x: f64, z: f64) -> f64 {
    let mut h = 0.0;
    // banks to stand behind with only the turret over them: [x, z, the way along it (degrees), half its length, its height]
    const WAELLE: [[f64; 5]; 9] = [
        [420.0, 230.0, 0.0, 16.0, 1.9],
        [465.0, 226.0, 8.0, 16.0, 1.9],
        [512.0, 218.0, 14.0, 16.0, 2.0],
        [560.0, 205.0, 20.0, 16.0, 1.9],
        [250.0, 20.0, 80.0, 18.0, 2.1],
        [262.0, -40.0, 70.0, 18.0, 2.0],
        [470.0, -150.0, -6.0, 20.0, 2.2],
        [530.0, -160.0, -14.0, 20.0, 2.2],
        [590.0, -150.0, -24.0, 18.0, 2.0],
    ];
    for [wx, wz, g, l, w] in WAELLE {
        let (dx, dz) = (x - wx, z - wz);
        if dx * dx + dz * dz > 3600.0 {
            continue;
        }
        let (s, c) = sincos(g * core::f64::consts::PI / 180.0);
        let (lang, quer) = (dx * c + dz * s, -dx * s + dz * c);
        // (a steep side to the front, a long ramp behind)
        let q = if quer > 0.0 { stufe(17.0, 1.0, quer) } else { stufe(-5.5, -0.5, quer) };
        h += w * q * stufe(l + 6.0, l, lang.abs());
    }
    // the hill with its four ways up, from easy to steep (up to 60 in a hundred)
    let (dx, dz) = (x - 500.0, z - 70.0);
    let (sn, cs) = sincos(0.35);
    let (u, v) = (dx * cs + dz * sn, -dx * sn + dz * cs);
    let seite = |d: f64, lauf: f64| clamp(1.0 - d / lauf, 0.0, 1.0);
    if u.abs() < 80.0 && v.abs() < 80.0 {
        let a = seite((u - 12.0).max(0.0), 18.0).min(seite((-u - 12.0).max(0.0), 46.0));
        let b = seite((v - 12.0).max(0.0), 30.0).min(seite((-v - 12.0).max(0.0), 22.0));
        h += 10.5 * a.min(b);
    }
    // the washboard
    let (a, b) = (x - 620.0, z - 190.0);
    if a.abs() < 14.0 && b.abs() < 46.0 {
        h += 0.30 * sin(b * core::f64::consts::TAU / 8.0) * stufe(14.0, 9.0, a.abs()) * stufe(46.0, 38.0, b.abs());
    }
    h
}

/// where a place is in the pool: 0 its middle, 1 its edge
fn furt_d(x: f64, z: f64) -> f64 {
    let (a, b) = ((x - FURT[0]) / FURT[2], (z - FURT[1]) / FURT[3]);
    sqrt(a * a + b * b)
}

/// a thing with a model that stands on the map
#[derive(Clone, Debug, PartialEq)]
pub struct Bau {
    /// its model's name after `munster_`
    pub art: &'static str,
    pub ort: Vec3,
    pub gier: f64,
}

/// a tree or a bush
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Baum {
    /// which of PFLANZEN
    pub art: u8,
    pub ort: Vec3,
    pub gier: f64,
    pub gross: f64,
}

/// the plants' models after `munster_`, how thick the trunk is at the ground (its radius; 0: a bush), how high they are (m)
/// (the last one is no plant: a length of the fence round the barracks falls over like one)
pub const PFLANZEN: [(&str, f64, f64); 4] = [("kiefer", 0.17, 16.0), ("birke", 0.12, 12.0), ("wacholder", 0.0, 3.2), ("zaun", 0.04, 2.2)];
pub const ZAUN: u8 = 3;

/// the ground and what stands on it
pub struct Gelaende {
    /// the collision's heights
    h: Vec<f32>,
    /// what grows: heather, grass, sand, bare earth
    g: Vec<[u8; 4]>,
    /// 1: concrete lies there
    platte: Vec<u8>,
    pub beton: Vec<Vec<[f64; 2]>>,
    pub sand: Vec<Vec<[f64; 2]>>,
    pub bauten: Vec<Bau>,
    pub baeume: Vec<Baum>,
    /// beyond the edge, for the picture alone
    pub ferne: Vec<Baum>,
    /// the region round it (flugplatz.rs Land), in its east the same ground again; what stands where in it (land_boden.rs; Gelaende::mit_land)
    pub land: Option<flugplatz::Land>,
    pub land_korb: Option<Arc<land_boden::Korb>>,
    /// ... what the war did there before any game begins (None: nothing)
    pub vorher: Option<Arc<land_boden::Vorher>>,
}

fn stelle(i: usize) -> f64 {
    i as f64 * RASTER - HALB
}

/// the wood: 0 none .. 1 dense
pub fn wald(x: f64, z: f64) -> f64 {
    let rand = stufe(1010.0, 1180.0, x.abs().max(z.abs()));
    let fleck = stufe(0.60, 0.72, 0.72 * rausch(x, z, 260.0, 21) + 0.28 * rausch(x, z, 70.0, 22));
    let mut w = rand.max(fleck);
    for (q, weich) in [(LAGER, 46.0), (HELI, 70.0), (DORF, 40.0), (raeumbahn::PLATZ, 46.0)] {
        w *= stufe(8.0, weich, kasten(q, x, z));
    }
    w *= stufe(3.0, 26.0, schiessbahn::abstand(x, z));
    if flugplatz::frei(x, z) {
        return 0.0;
    }
    let quer = (x - BAHN_X).abs();
    if z < BAHN_Z + 90.0 && z > BAHN_ENDE - 60.0 {
        w *= stufe(BAHN_B + 14.0, BAHN_B + 36.0, quer);
    }
    w * stufe(UEBUNG[2] - 30.0, UEBUNG[2] + 60.0, uebung_r(x, z)) * fluss::wald(x, z)
}

/// the heather in bloom: 0 none .. 1 all purple
fn heide(x: f64, z: f64) -> f64 {
    let m = 0.6 * rausch(x, z, 150.0, 31) + 0.4 * rausch(x, z, 38.0, 32);
    // (the heart of it lies between the range and the village)
    let (dx, dz) = (x + 40.0, z + 330.0);
    let herz = stufe(620.0, 260.0, sqrt(dx * dx + dz * dz));
    stufe(0.52 - 0.20 * herz, 0.62 - 0.20 * herz, m)
}

/// what the ground is worked out from: its ways, how near each place of the grid is to one
pub struct Vorarbeit {
    beton: Vec<Vec<[f64; 2]>>,
    sand: Vec<Vec<[f64; 2]>>,
    strasse: Vec<f32>,
    weg: Vec<f32>,
}

/// a row of the grid: the heights, what grows, where concrete lies
#[derive(Default)]
pub struct Reihe {
    h: Vec<f32>,
    g: Vec<[u8; 4]>,
    platte: Vec<u8>,
}

impl Vorarbeit {
    pub fn neu() -> Vorarbeit {
        Vorarbeit::mit(false)
    }

    /// `land`: a region lies round it, a road leads out into that
    pub fn mit(land: bool) -> Vorarbeit {
        let mut beton: Vec<Vec<[f64; 2]>> = BETON.iter().chain(&fluss::STRASSEN).map(|p| runden(p)).collect();
        if land {
            beton.push(runden(&AUSFAHRT));
        }
        let sand: Vec<Vec<[f64; 2]>> = SANDWEGE.iter().chain(&fluss::WEGE).map(|p| runden(p)).collect();
        // ---- how near each place is to a road (only near them is it looked at)
        let mut strasse = alloc::vec![99.0f32; N * N];
        let mut weg = alloc::vec![99.0f32; N * N];
        for (netz, linien, weit) in [(&mut strasse, &beton, 16.0), (&mut weg, &sand, 12.0)] {
            for w in linien.iter().flat_map(|p| p.windows(2)) {
                let i = |v: f64| (((v + HALB) / RASTER).max(0.0) as usize).min(N - 1);
                let (x0, x1) = (i(w[0][0].min(w[1][0]) - weit), i(w[0][0].max(w[1][0]) + weit));
                for k in i(w[0][1].min(w[1][1]) - weit)..=i(w[0][1].max(w[1][1]) + weit) {
                    for j in x0..=x1 {
                        let q = &mut netz[k * N + j];
                        *q = q.min(abstand(w, stelle(j), stelle(k)) as f32);
                    }
                }
            }
        }
        Vorarbeit { beton, sand, strasse, weg }
    }

    /// row k of the N (each for itself: on as many threads as there are)
    pub fn reihe(&self, k: usize) -> Reihe {
        let mut r = Reihe { h: Vec::with_capacity(N), g: Vec::with_capacity(N), platte: Vec::with_capacity(N) };
        for j in 0..N {
            r.messen(stelle(j), stelle(k), self.strasse[k * N + j] as f64, self.weg[k * N + j] as f64);
        }
        r
    }
}

impl Reihe {
    /// one sample of the grid; `ds`, `dw`: how far the concrete, the sandy ways are
    fn messen(&mut self, x: f64, z: f64, ds: f64, dw: f64) {
        let platz = kasten(LAGER, x, z).min(kasten(HELI, x, z)).min(kasten(DORF, x, z)).min(kasten(flugplatz::PLATZ, x, z)).min(kasten(flugplatz::SCHWER_PLATZ, x, z)).min(schiessbahn::abstand(x, z)).min(raeumbahn::abstand(x, z));
        let eben = 1.0 - stufe(4.0, 26.0, platz);
        let glatt = (1.0 - stufe(STRASSE_B + 0.6, STRASSE_B + 7.0, ds)).max(eben);
        // ---- the small humps; a sandy way runs a little sunk
        let huegel = 1.3 * (rausch(x, z, 44.0, 15) - 0.5) + 0.62 * (rausch(x, z, 15.0, 16) - 0.5);
        let mut y = gross(x, z) + huegel * (1.0 - glatt) * misch(1.0, 0.35, stufe(5.5, 2.0, dw));
        y -= 0.34 * stufe(4.4, 2.4, dw) * (1.0 - glatt);
        y += gegraben(x, z) + kaserne::wall(x, z);
        // ---- the pool: its rim level, its ends slope gently: one drives in
        let d = furt_d(x, z);
        if d < 1.6 {
            y = misch(y, FURT_RAND, stufe(1.6, 1.15, d));
            y = misch(y, FURT_RAND - FURT_TIEFE, stufe(1.05, 0.45, d));
        }
        // ---- the ditch, straight
        let [gx0, gx1, gz, gb, gt] = GRABEN;
        let am_graben = x > gx0 - 12.0 && x < gx1 + 12.0 && (z - gz).abs() < 16.0;
        if am_graben {
            let lang = stufe(gx0 - 12.0, gx0, x) * stufe(gx1 + 12.0, gx1, x);
            y = misch(y, GRABEN_Y, lang * stufe(16.0, 10.0, (z - gz).abs()));
            // (its walls fall over 2 m, its ends too)
            let hinein = |ab: f64| clamp(0.5 * ab, 0.0, 1.0);
            y = misch(y, GRABEN_Y - gt, hinein(gb + 1.0 - (z - gz).abs()) * hinein(x - gx0) * hinein(gx1 - x));
        }
        // ---- the river, its valley, what is built at it
        y = fluss::hoehe(x, z, y);
        let hof = x > HOF[0] && x < HOF[2] && z > HOF[1] && z < HOF[3];
        let pad = PADS.iter().any(|p| (x - p[0]).abs() < PAD - 0.5 && (z - p[1]).abs() < PAD - 0.5);
        // ---- what grows there
        let w = wald(x, z);
        let fahr = stufe(UEBUNG[2] + 10.0, UEBUNG[2] - 60.0, uebung_r(x, z));
        let bahn = if z < BAHN_Z + 60.0 && z > BAHN_ENDE - 30.0 { stufe(BAHN_B + 20.0, BAHN_B - 10.0, (x - BAHN_X).abs()) } else { 0.0 };
        let gepflegt = (1.0 - stufe(6.0, 40.0, platz)).max(0.85 * bahn);
        let korn = rausch(x, z, 9.0, 33);
        let mut hd = heide(x, z) * (1.0 - fahr) * (1.0 - gepflegt) * (1.0 - 0.8 * w);
        let mut sa = 0.62 * fahr * stufe(0.30, 0.62, 0.5 * rausch(x, z, 55.0, 34) + 0.5 * korn);
        sa += 0.5 * stufe(0.72, 0.82, rausch(x, z, 90.0, 35)) * (1.0 - w) * (1.0 - gepflegt) * (1.0 - fahr);
        // (the sandy ways, the edge of the concrete, the firing line churned up)
        sa = sa.max(stufe(4.6 + 1.4 * korn, 2.6, dw)).max(0.8 * stufe(STRASSE_B + 3.0 + 2.0 * korn, STRASSE_B + 0.4, ds));
        if bahn > 0.5 && (z - BAHN_Z).abs() < 26.0 {
            sa = sa.max(stufe(0.35, 0.65, korn));
        }
        sa = sa.max(schiessbahn::sand(x, z));
        if platz == 0.0 {
            sa = sa.max(0.9 * raeumbahn::sand(x, z) * stufe(0.15, 0.45, korn));
        }
        let mut er = (0.85 * w).max(if d < 1.35 { stufe(1.35, 0.95, d) } else { 0.0 });
        if am_graben && x > gx0 - 4.0 && x < gx1 + 4.0 && (z - gz).abs() < 6.0 {
            er = 1.0;
        }
        hd *= 1.0 - sa;
        sa *= 1.0 - er;
        let (am, ufer) = fluss::bewuchs(x, z);
        [hd, sa, er] = [misch(hd, ufer[0], am), misch(sa, ufer[2].max(sa * f64::from(dw < 4.6)), am), misch(er, ufer[3], am)];
        // (no large surface of one kind: bare spots, moss, stray tufts in it)
        let (f1, f2) = (stufe(0.50, 0.80, 0.6 * rausch(x, z, 24.0, 37) + 0.4 * korn), stufe(0.55, 0.85, rausch(x, z, 47.0, 38)));
        let gr = (1.0 - hd - sa - er).max(0.0);
        let (er, sa, hd, gr) = (er + 0.45 * f1 * gr + 0.14 * f1 * hd, sa + 0.40 * f2 * gr, hd * (1.0 - 0.14 * f1) + 0.22 * (1.0 - f2) * f1 * gr, gr * (1.0 - 0.45 * f1 - 0.40 * f2).max(0.1) + 0.10 * sa);
        let s = hd + gr + sa + er;
        let b8 = |v: f64| (v / s * 255.0 + 0.5) as u8;
        self.h.push(y as f32);
        // (nothing grows in the airfield's hangars)
        self.g.push(if flugplatz::halle(x, z) { [0, 0, 255, 0] } else { [b8(hd), b8(gr), b8(sa), b8(er)] });
        self.platte.push(u8::from(ds < STRASSE_B || hof || pad || flugplatz::beton(x, z) || kaserne::platte(x, z) || fluss::platte(x, z)));
    }
}

impl Gelaende {
    pub fn neu() -> Gelaende {
        let v = Vorarbeit::neu();
        let reihen = (0..N).map(|k| v.reihe(k)).collect();
        Gelaende::aus(v, reihen)
    }

    /// the ground of its N rows, and what stands on it
    pub fn aus(v: Vorarbeit, reihen: Vec<Reihe>) -> Gelaende {
        let mut m = Gelaende { h: Vec::with_capacity(N * N), g: Vec::with_capacity(N * N), platte: Vec::with_capacity(N * N), beton: v.beton, sand: v.sand, bauten: Vec::new(), baeume: Vec::new(), ferne: Vec::new(), land: None, land_korb: None, vorher: None };
        for r in reihen {
            m.h.extend(r.h);
            m.g.extend(r.g);
            m.platte.extend(r.platte);
        }
        m.bauen();
        m.pflanzen(&v.strasse, &v.weg);
        for (art, x, z, gross) in kaserne::BAEUME {
            m.baeume.push(Baum { art, ort: m.ort(x, z), gier: 1.7 * (x + z), gross });
        }
        m.zaun();
        m
    }

    /// a region lies round it
    pub fn mit_land(&mut self, land: Option<flugplatz::Land>) {
        self.land = land;
        if land.is_some() {
            crate::lichtung::pflanzen(self);
        }
        self.land_korb = land.map(|l| Arc::new(land_boden::Korb::neu(l.0, self)));
    }

    fn index(x: f64, z: f64) -> Option<(usize, usize, f64, f64)> {
        let (u, v) = ((x - flugplatz::platz(x) + HALB) / RASTER, (z + HALB) / RASTER);
        let o = (N - 1) as f64;
        if !(u >= 0.0 && v >= 0.0 && u < o && v < o) {
            return None;
        }
        let (i, k) = (u as usize, v as usize);
        Some((i, k, u - i as f64, v - k as f64))
    }

    /// the lowest and the highest of its heights
    pub fn tiefste_hoechste(&self) -> [f64; 2] {
        let (a, b) = self.h.iter().fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
        [a as f64, b as f64]
    }

    /// the surface vehicles stand on (each cell in two faces along the diagonal from (x, z) to (x + 1, z + 1), as the picture's)
    pub fn hoehe(&self, x: f64, z: f64) -> f64 {
        let Some((i, k, a, b)) = Self::index(x, z) else { return self.land.map_or_else(|| fern(None, x, z), |l| land_boden::fest(l, x, z)) };
        // (the river's ditch: on the walls of its crossings)
        let u = x - flugplatz::platz(x);
        if u > 720.0 && fluss::mauer(u, z) {
            return fluss::UFER_Y;
        }
        let q = |i: usize, k: usize| self.h[k * N + i] as f64;
        let (p, d) = (q(i, k), q(i + 1, k + 1));
        if a >= b {
            let r = q(i + 1, k);
            p + (r - p) * a + (d - r) * b
        } else {
            let r = q(i, k + 1);
            p + (r - p) * b + (d - r) * a
        }
    }

    pub fn ort(&self, x: f64, z: f64) -> Vec3 {
        Vec3::new(x, self.hoehe(x, z), z)
    }

    /// what grows there: heather, grass, sand, earth (together 255)
    pub fn boden(&self, x: f64, z: f64) -> [u8; 4] {
        Self::index(x, z).map_or_else(|| boden_fern(x, z), |(i, k, _, _)| self.g[k * N + i])
    }

    /// a sample of the picture's terrain, its place counted from the middle in steps of RASTER: its height (under the concrete a little
    /// lower), what grows
    pub fn bild(&self, i: i64, k: i64) -> (f32, [u8; 4]) {
        let m = (N as i64 - 1) / 2;
        let (a, b) = (i + m, k + m);
        let o = N as i64 - 1;
        if a < 0 || b < 0 || a > o || b > o {
            let (x, z) = (i as f64 * RASTER, k as f64 * RASTER);
            return ((fern(self.land, x, z) - flugplatz::versenkt(x, z)) as f32, boden_fern(x, z));
        }
        let n = b as usize * N + a as usize;
        // (the plate's edge: nothing of the ground comes through it)
        let unter = [(0i64, 0i64), (1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1)].iter().any(|(dx, dz)| self.platte[(b + dz).clamp(0, o) as usize * N + (a + dx).clamp(0, o) as usize] != 0);
        (self.h[n] - if unter { (PLATTE + kaserne::grube(i as f64 * RASTER, k as f64 * RASTER)) as f32 } else { 0.0 }, self.g[n])
    }

    /// concrete lies there
    pub fn beton_da(&self, x: f64, z: f64) -> bool {
        Self::index(x, z).is_some_and(|(i, k, _, _)| self.platte[k * N + i] != 0)
    }

    /// how steep it is (the rise for a metre)
    pub fn steil(&self, x: f64, z: f64) -> f64 {
        let d = 2.0;
        let (a, b) = ((self.hoehe(x + d, z) - self.hoehe(x - d, z)) / (2.0 * d), (self.hoehe(x, z + d) - self.hoehe(x, z - d)) / (2.0 * d));
        sqrt(a * a + b * b)
    }

    /// the open place nearest to a point: no tree within reach of a vehicle, nothing steep, no building
    pub fn freier_platz(&self, x: f64, z: f64) -> [f64; 2] {
        let frei = |x: f64, z: f64| {
            self.steil(x, z) < 0.22
                && !self.baeume.iter().any(|b| (b.ort.x - x).abs() < 9.0 && (b.ort.z - z).abs() < 12.0)
                && !self.bauten.iter().any(|b| (b.ort.x - x).abs() < 30.0 && (b.ort.z - z).abs() < 22.0)
                && furt_d(x, z) > 1.4
                && !kaserne::drin(x, z)
                && raeumbahn::abstand(x, z) > 12.0
                && !fluss::frei(x, z)
        };
        for k in 0..400 {
            // (a spiral outwards)
            let (s, c) = sincos(k as f64 * 2.4);
            let r = 3.2 * sqrt(k as f64);
            if frei(x + r * c, z + r * s) {
                return [x + r * c, z + r * s];
            }
        }
        [x, z]
    }

    /// the water's level where water can stand (the pool, the river, the ditch), None elsewhere; the ground may lie higher there
    pub fn spiegel(&self, x: f64, z: f64) -> Option<f64> {
        let u = x - flugplatz::platz(x);
        if let Some(l) = self.land.filter(|_| u.abs().max(z.abs()) > HALB) {
            // (between the map's own river and where the region's begins it goes on in its bed)
            return l.0.wasser.spiegel(x as f32, z as f32).map(|y| y as f64).or_else(|| fluss::zwischen(u, z).then_some(fluss::SPIEGEL));
        }
        if furt_d(u, z) <= 1.3 { Some(wasserspiegel()) } else { fluss::nass(u, z).then_some(fluss::SPIEGEL) }
    }

    /// ... for something at that place: far below the ground, in a tunnel, there is no water
    pub fn spiegel_an(&self, p: Vec3) -> Option<f64> {
        self.spiegel(p.x, p.z).filter(|_| !self.unter_tage(p))
    }

    /// in a tunnel of the region: far below the ground (a river's bed no wheel sinks into so deep)
    pub fn unter_tage(&self, p: Vec3) -> bool {
        self.land.is_some_and(|l| !land_boden::auf_karte(p.x, p.z) && p.y < self.hoehe(p.x, p.z) - 4.0 && l.0.im_tunnel(p.x as f32, p.z as f32).is_some())
    }

    /// how deep the water stands over a place (0: none; Karte::wasser: with what was dug there)
    pub fn wasser(&self, x: f64, z: f64) -> f64 {
        self.spiegel(x, z).map_or(0.0, |s| (s - self.hoehe(x, z)).max(0.0))
    }

    /// how fast the water goes there (m/s, x and z)
    pub fn stroemung(&self, x: f64, z: f64) -> [f64; 2] {
        let u = x - flugplatz::platz(x);
        if let Some(l) = self.land.filter(|_| u.abs().max(z.abs()) > HALB) {
            return l.0.wasser.stroemung(x as f32, z as f32).map(|v| v as f64);
        }
        fluss::stroemung(u, z)
    }

    // ---- what stands there

    fn hin(&mut self, art: &'static str, x: f64, z: f64, grad: f64) {
        let ort = self.ort(x, z);
        self.bauten.push(Bau { art, ort, gier: grad * core::f64::consts::PI / 180.0 });
    }

    /// the barracks, the heliport, the range, the village (a model's front is +z, to the south; turned by so many degrees to the left)
    fn bauen(&mut self) {
        // the vehicle park: the halls along its south side, their gates to the yard
        for k in 0..4 {
            self.hin("halle", -156.0 + 104.0 * k as f64, 884.0, 180.0);
        }
        // the barracks behind them (kaserne.rs), the guard at the gate, the fuel
        // (all on the level: the magazine's front too, against which the earth lies)
        for (art, x, z, g) in kaserne::bauten() {
            self.bauten.push(Bau { art, ort: Vec3::new(x, LAGER_Y, z), gier: g * core::f64::consts::PI / 180.0 });
        }
        self.hin("wache", 24.0, 700.0, -90.0);
        self.hin("tanklager", -246.0, 792.0, 90.0);
        self.hin("waffenausgabe", crate::waffenausgabe::ORT[0], crate::waffenausgabe::ORT[1], crate::waffenausgabe::GIER);
        self.hin("kistenregal", crate::drohnenkiste::REGAL[0], crate::drohnenkiste::REGAL[1], crate::waffenausgabe::GIER);
        self.hin("waffenkammer", crate::waffenausgabe::KAMMER[0], crate::waffenausgabe::KAMMER[1], crate::waffenausgabe::GIER);
        for k in 0..9 {
            self.hin("lampe", -200.0 + 50.0 * k as f64, 727.0, 0.0);
        }
        // the heliport
        self.hin("hangar", 470.0, 872.0, 180.0);
        self.hin("hangar", 560.0, 872.0, 180.0);
        self.hin("flugleitung", 662.0, 860.0, 180.0);
        self.hin("windsack", 400.0, 716.0, 0.0);
        // the airfield: its hangars open to the apron, the controllers between them and the runway's middle, a windsock at each end
        for h in flugplatz::HANGARS {
            self.hin("hangar", h[0], h[1], -90.0);
        }
        self.hin("flugleitung", -936.0, 590.0, -90.0);
        self.hin("windsack", flugplatz::BAHN_X + 52.0, flugplatz::BAHN_Z[0] + 190.0, 0.0);
        self.hin("windsack", flugplatz::BAHN_X + 52.0, flugplatz::BAHN_Z[1] - 190.0, 0.0);
        for z in [345.0, 460.0, 555.0] {
            self.hin("lampe", flugplatz::VORFELD[2] + 2.5, z, 0.0);
        }
        for z in [90.0, 190.0, 290.0] {
            self.hin("lampe", flugplatz::SCHWER[2] + 2.5, z, 0.0);
        }
        // the small reconnaissance drones on their stands, in a row at the apron's edge south of the first hangar, noses to the runway: to look at
        for (art, z) in DROHNEN {
            self.hin(art, -953.0, z, -90.0);
        }
        // the range: the tower behind the firing line, the posts with the numbers of the lanes
        self.hin("leitstand", BAHN_X + 96.0, BAHN_Z + 62.0, 180.0);
        for k in 0..6 {
            self.hin("bahnschild", BAHN_X - 125.0 + 50.0 * k as f64, BAHN_Z - 24.0, 0.0);
        }
        // the infantry's range
        for (art, x, z, grad) in schiessbahn::bauten() {
            self.hin(art, x, z, grad);
        }
        // the village: two rows along a street, a larger house at its end
        for k in 0..4 {
            let (a, b) = if k % 2 == 0 { ("uebungshaus_a", "uebungshaus_b") } else { ("uebungshaus_b", "uebungshaus_a") };
            self.hin(a, 632.0 + 42.0 * k as f64, -628.0, 0.0);
            self.hin(b, 632.0 + 42.0 * k as f64, -576.0, 180.0);
        }
        self.hin("uebungshaus_c", 806.0, -602.0, -90.0);
        // the clearing lane: its tape, its signs, its boards
        for (art, x, z, g) in raeumbahn::bauten() {
            self.hin(art, x, z, g);
        }
        // the river: its crossings, its bridge
        for (art, o, g) in fluss::bauten() {
            let ort = if o.y.is_nan() { self.ort(o.x, o.z) } else { o };
            self.bauten.push(Bau { art, ort, gier: g * core::f64::consts::PI / 180.0 });
        }
        // steel hedgehogs on the driving ground, boulders of the ice age in the heath
        for (x, z, g) in [(380.0, 150.0, 20.0), (405.0, 140.0, 70.0), (430.0, 156.0, 110.0), (655.0, -70.0, 40.0), (676.0, -82.0, 10.0), (638.0, -92.0, 75.0)] {
            self.hin("igel", x, z, g);
        }
        for (x, z, g) in [(212.0, -420.0, 0.0), (-246.0, -120.0, 130.0), (150.0, 330.0, 220.0), (930.0, -210.0, 60.0), (-330.0, 180.0, 300.0), (30.0, -700.0, 20.0), (-210.0, 330.0, 80.0)] {
            self.hin("findling", x, z, g);
        }
    }

    fn pflanzen(&mut self, strasse: &[f32], weg: &[f32]) {
        const JE: f64 = 8.5;
        const WEIT: f64 = 1780.0;
        let mut w = Pcg32::derive(0x6D75_6E73, 1);
        // (a region's road goes on beyond the edge)
        let strasse_hinaus = self.beton.len() > BETON.len() + fluss::STRASSEN.len();
        // one place after the other on a grid, each moved about in its square
        let n = (2.0 * WEIT / JE) as i64;
        for k in 0..n {
            for j in 0..n {
                let (x, z) = ((j as f64 + 0.15 + 0.7 * w.f64()) * JE - WEIT, (k as f64 + 0.15 + 0.7 * w.f64()) * JE - WEIT);
                let (q, a, gr, gier) = (w.f64(), w.f64(), w.f64(), w.f64() * core::f64::consts::TAU);
                let Some((i, l, _, _)) = Self::index(x, z) else {
                    // (the wood goes on beyond the edge, thinner: one sees only its top)
                    if q < 0.24 && !flugplatz::frei(x, z) && !fluss::frei(x, z) && !(strasse_hinaus && (x - AUSFAHRT[11][0]).abs() < 11.0 && z > 0.0) {
                        self.ferne.push(Baum { art: u8::from(a > 0.82), ort: self.ort(x, z), gier, gross: 0.80 + 0.40 * gr });
                    }
                    continue;
                };
                let dichte = wald(x, z);
                // (single ones in the heath: birches, junipers)
                let einzeln = 0.012 + 0.040 * self.boden(x, z)[0] as f64 / 255.0;
                if q > (0.78 * dichte).max(einzeln) {
                    continue;
                }
                let art = match (dichte > 0.35, a) {
                    (true, a) => u8::from(a > 0.80),
                    (_, a) if a < 0.30 => 0,
                    (_, a) if a < 0.62 => 1,
                    _ => 2,
                };
                let m = l * N + i;
                let [gx0, gx1, gz, _, _] = GRABEN;
                let frei = strasse[m] > 9.0
                    && weg[m] > 5.5
                    && self.steil(x, z) < 0.5
                    && kasten(LAGER, x, z) > 6.0
                    && kasten(HELI, x, z) > 40.0
                    && kasten(DORF, x, z) > 4.0
                    && raeumbahn::abstand(x, z) > 8.0
                    && !fluss::frei(x, z)
                    && !flugplatz::frei(x, z)
                    && schiessbahn::abstand(x, z) > 5.0
                    && !((x - BAHN_X).abs() < BAHN_B + 12.0 && z < BAHN_Z + 70.0 && z > BAHN_ENDE - 30.0)
                    && !(x > gx0 - 8.0 && x < gx1 + 8.0 && (z - gz).abs() < 22.0)
                    && furt_d(x, z) > 1.5
                    && !self.bauten.iter().any(|b| { let r = fluss::klein(b.art).unwrap_or(14.0); (b.ort.x - x).abs() < r && (b.ort.z - z).abs() < r });
                if frei {
                    self.baeume.push(Baum { art, ort: self.ort(x, z), gier, gross: if art == 2 { 0.7 + 0.6 * gr } else { 0.72 + 0.46 * gr } });
                }
            }
        }
    }

    /// the fence round the barracks, piece by piece, open where a road goes through
    fn zaun(&mut self) {
        const L: f64 = 2.5;
        for ([x, z], gier) in kaserne::zaun(L) {
            // (only along the fence: a street that runs beside it leaves it closed)
            let (s, c) = sincos(gier);
            if ![-4.0, 0.0, 4.0].iter().any(|d| self.beton_da(x + d * c, z + d * s)) {
                self.baeume.push(Baum { art: ZAUN, ort: self.ort(x, z), gier, gross: 1.0 });
            }
        }
    }

    /// the collision: the ground as one field of heights, the buildings -> the ground
    pub fn koerper(&self, sim: &mut Simulation, masse: &Kollision) -> Option<BodyId> {
        let ost = flugplatz::OST;
        if self.land.is_some() {
            self.koerper_bei(sim, masse, ost);
        }
        self.koerper_bei(sim, masse, 0.0)
    }

    /// the same, its middle so far in the east
    fn koerper_bei(&self, sim: &mut Simulation, masse: &Kollision, ost: f64) -> Option<BodyId> {
        let hin = Vec3::new(ost, 0.0, 0.0);
        let boden = TriMesh::from_heights(N, N, RASTER, self.h.clone()).ok().and_then(|m| sim.add(RigidBody::fixed(Shape::mesh(m), Iso::at(Vec3::new(ost - HALB, 0.0, -HALB))).with_layers(EBENE_WELT, u32::MAX)).ok());
        for b in &self.bauten {
            let rot = Quat::from_axis_angle(Vec3::Y, b.gier);
            for &[x0, y0, z0, x1, y1, z1] in masse.von(b.art) {
                let half = Vec3::new(0.5 * (x1 - x0), 0.5 * (y1 - y0), 0.5 * (z1 - z0));
                let m = hin + b.ort + rot.rotate(Vec3::new(0.5 * (x0 + x1), 0.5 * (y0 + y1), 0.5 * (z0 + z1)));
                let _ = sim.add(RigidBody::fixed(Shape::cuboid(half), Iso::new(m, rot)).with_layers(EBENE_WELT, u32::MAX));
            }
        }
        // (nobody falls off the edge; with a region round it the ground goes on: land_boden.rs)
        if self.land.is_some() {
            return boden;
        }
        let (h, d) = (HALB - 4.0, 2.0);
        for (x0, z0, x1, z1) in [(-h - d, -h - d, -h, h + d), (h, -h - d, h + d, h + d), (-h, -h - d, h, -h), (-h, h, h, h + d)] {
            crate::welt::kiste(sim, hin + Vec3::new(x0, -20.0, z0), hin + Vec3::new(x1, 60.0, z1));
        }
        boden
    }
}

impl Gewaesser for Gelaende {
    fn spiegel(&self, x: f64, z: f64) -> Option<f64> {
        Gelaende::spiegel(self, x, z)
    }
    fn spiegel_an(&self, p: Vec3) -> Option<f64> {
        Gelaende::spiegel_an(self, p)
    }
    fn stroemung(&self, x: f64, z: f64) -> [f64; 2] {
        Gelaende::stroemung(self, x, z)
    }
    fn grund(&self, x: f64, z: f64) -> f64 {
        self.hoehe(x, z)
    }
}

/// (with the earth that was dug)
impl Gewaesser for Karte {
    fn spiegel(&self, x: f64, z: f64) -> Option<f64> {
        self.gelaende.spiegel(x, z)
    }
    fn spiegel_an(&self, p: Vec3) -> Option<f64> {
        self.gelaende.spiegel_an(p)
    }
    fn stroemung(&self, x: f64, z: f64) -> [f64; 2] {
        self.gelaende.stroemung(x, z)
    }
    fn grund(&self, x: f64, z: f64) -> f64 {
        self.hoehe(x, z)
    }
}

/// the ground beyond the map's edge (flugplatz.rs: the land far out)
pub fn hoehe_fern(x: f64, z: f64) -> f64 {
    fern(None, x, z)
}

/// beyond the edge: the same land without what men did to it
pub fn fern(land: Option<flugplatz::Land>, x: f64, z: f64) -> f64 {
    let nah = |x: f64| fluss::hoehe(x, z, gross(x, z) + 1.3 * (rausch(x, z, 44.0, 15) - 0.5) + 0.62 * (rausch(x, z, 15.0, 16) - 0.5));
    match land {
        Some(l) => fern_in(l.0, x, z),
        None => fluss::tal(x, z, flugplatz::uebergang(x, z, nah(x))),
    }
}

/// the same over a region that need not be kept for good yet
pub fn fern_in(l: &landstrich::Landstrich, x: f64, z: f64) -> f64 {
    let nah = |x: f64| fluss::hoehe(x, z, gross(x, z) + 1.3 * (rausch(x, z, 44.0, 15) - 0.5) + 0.62 * (rausch(x, z, 15.0, 16) - 0.5));
    // (a region: from its own ground to that of the airfield that is near)
    let u = x - flugplatz::platz(x);
    let r = u.abs().max(z.abs());
    let k = stufe(1450.0, 2500.0, r);
    if k >= 1.0 {
        return l.hoehe(x as f32, z as f32) as f64;
    }
    let n = nah(u);
    let h = if k <= 0.0 { n } else { n + (l.roh(x as f32, z as f32) as f64 - n) * k };
    // (the region's roads have their banks and cuttings here too: the one out of the barracks begins at the map's edge)
    // (and nowhere does the ground come up through one: Landstrich::hoehe)
    if r > HALB { l.netz.damm(x as f32, z as f32, h as f32, &|| f32::MAX).min(l.wege.deckel(x as f32, z as f32)) as f64 } else { h }
}

fn boden_fern(x: f64, z: f64) -> [u8; 4] {
    // (in line with the runway no wood: grass)
    if flugplatz::frei(x, z) {
        return [0, 205, 50, 0];
    }
    let g = (40.0 * rausch(x, z, 60.0, 36)) as u8;
    // (at the river the same banks as on the map)
    let (am, ufer) = if z.abs() < 1960.0 { fluss::bewuchs(x, z) } else { (0.0, [0.0; 4]) };
    if am <= 0.0 {
        return [g, 70, 0, 185 - g];
    }
    let (wald, ufer) = ([f64::from(g), 70.0, 0.0, 185.0 - f64::from(g)], ufer.map(|v| 255.0 * v));
    let k: [u8; 4] = core::array::from_fn(|i| misch(wald[i], ufer[i], am) as u8);
    k
}

/// the buildings' boxes [x0, y0, z0, x1, y1, z1] in their own frames (content/munster/masse.jfs)
#[derive(Clone, Debug, Default)]
pub struct Kollision {
    arten: Vec<(String, Vec<[f64; 6]>)>,
}

impl Kollision {
    pub fn eingebaut() -> Result<Kollision, String> {
        let d = Daten::lesen(include_str!("../../content/munster/masse.jfs")).map_err(|e| format!("munster/masse.jfs: {e}"))?;
        let mut arten = Vec::new();
        for e in d.get("KOLLISION").and_then(|v| v.liste()).ok_or("munster/masse.jfs: KOLLISION fehlt")? {
            let name = e.get("name").and_then(Wert::text).ok_or("munster/masse.jfs: name fehlt")?;
            let mut k = Vec::new();
            for q in e.get("kaesten").and_then(|v| v.liste()).ok_or("munster/masse.jfs: kaesten fehlt")? {
                let q = q.zahlen::<6>().ok_or_else(|| format!("munster/masse.jfs: {name}: [x0, y0, z0, x1, y1, z1] erwartet"))?;
                if !(q[0] < q[3] && q[1] < q[4] && q[2] < q[5]) {
                    return Err(format!("munster/masse.jfs: {name}: die Ecken sind vertauscht"));
                }
                k.push(q);
            }
            arten.push((String::from(name), k));
        }
        Ok(Kollision { arten })
    }

    pub fn von(&self, art: &str) -> &[[f64; 6]] {
        self.arten.iter().find(|a| a.0 == art).map_or(&[], |a| &a.1)
    }

    pub fn hat(&self, art: &str) -> bool {
        self.arten.iter().any(|a| a.0 == art)
    }
}

/// a tree that falls or has fallen: which one, how long ago it was hit (s), which way it goes
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fall {
    pub baum: usize,
    pub seit: f64,
    pub hin: [f64; 2],
}

/// what is hit on the range
#[derive(Clone, Debug, PartialEq)]
pub struct Scheibe {
    /// 0 a tank from ahead, 1 a tank from the side, 2 a round target, 3 a lorry
    pub art: u8,
    pub ort: Vec3,
    /// 0 up .. 1 flat on the ground; it is wanted up
    pub klappt: f64,
    pub steht: bool,
    /// seconds until it comes up again
    uhr: f64,
    /// on rails: from where to where (x), how fast; which way now
    pub fahrt: Option<[f64; 3]>,
    hin: f64,
}

/// half the width and the height of each kind of target
pub const SCHEIBEN: [[f64; 2]; 4] = [[1.75, 2.35], [3.40, 2.35], [1.0, 2.6], [3.1, 2.9]];

/// a hit on the range for the player to read
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bahntreffer {
    pub takt: u64,
    pub weit: f64,
    pub punkte: u32,
}

/// where the targets stand: the kind, the place, on rails from where to where and how fast; round ones near by, vehicles farther off, two that move
pub fn scheiben(g: &Gelaende) -> Vec<(u8, Vec3, Option<[f64; 3]>)> {
    let mut out = Vec::new();
    let mut dazu = |art: u8, x: f64, weit: f64, fahrt: Option<[f64; 3]>| out.push((art, g.ort(BAHN_X + x, BAHN_Z - weit), fahrt));
    for (k, weit) in [150.0, 200.0, 250.0, 300.0].into_iter().enumerate() {
        dazu(2, -75.0 + 50.0 * k as f64, weit, None);
    }
    for (art, x, weit) in [
        (0, -100.0, 420.0),
        (1, -20.0, 480.0),
        (0, 62.0, 540.0),
        (3, 112.0, 610.0),
        (0, -62.0, 700.0),
        (1, 30.0, 780.0),
        (3, -112.0, 860.0),
        (0, 95.0, 930.0),
        (1, -44.0, 1030.0),
        (0, 12.0, 1130.0),
        (3, 80.0, 1210.0),
        (0, -90.0, 1290.0),
        (1, 40.0, 1360.0),
    ] {
        dazu(art, x, weit, None);
    }
    for (weit, tempo) in [(650.0, 4.0), (1080.0, 6.5)] {
        dazu(1, -105.0, weit, Some([BAHN_X - 105.0, BAHN_X + 105.0, tempo]));
    }
    out
}

/// the side of Erde's blocks (places of the grid), how many changed places it keeps in mind
const BLOCK: usize = 32;
const SPUR: usize = 8192;

/// what was dug away, heaped up and thrown about: by the places of the grid, how much higher it is there now
#[derive(Clone, Debug, Default)]
pub struct Erde {
    /// by blocks of BLOCK x BLOCK places, each shared until it changes: a picture that holds an older Erde costs the game a copy of the
    /// block it changes, not one of the whole map
    bloecke: BTreeMap<(u16, u16), Arc<[f32; BLOCK * BLOCK]>>,
    /// it grows with every change; which places changed lately and when (the last SPUR of them, one after the other); the box round every
    /// place that ever changed [x0, z0, x1, z1]
    pub stand: u64,
    pub spur: Vec<(u64, u16, u16)>,
    pub rahmen: Option<[u16; 4]>,
}

impl Erde {
    pub fn an(&self, i: usize, k: usize) -> f32 {
        if self.bloecke.is_empty() {
            return 0.0;
        }
        self.bloecke.get(&((i / BLOCK) as u16, (k / BLOCK) as u16)).map_or(0.0, |b| b[(k % BLOCK) * BLOCK + i % BLOCK])
    }

    /// nothing was changed
    pub fn leer(&self) -> bool {
        self.bloecke.is_empty()
    }

    /// the places that changed after `stand`; None: the spur does not go back so far (more changed since then than it keeps)
    pub fn seit(&self, stand: u64) -> Option<Vec<(u16, u16)>> {
        if stand < self.stand && self.spur.first().is_none_or(|x| x.0 > stand + 1) {
            return None;
        }
        Some(self.spur.iter().filter(|x| x.0 > stand).map(|x| (x.1, x.2)).collect())
    }

    /// every place that is not as it was
    pub fn alle(&self) -> Vec<(u16, u16)> {
        let mut out = Vec::new();
        for (&(bi, bk), b) in &self.bloecke {
            out.extend(b.iter().enumerate().filter(|x| *x.1 != 0.0).map(|(n, _)| ((bi as usize * BLOCK + n % BLOCK) as u16, (bk as usize * BLOCK + n / BLOCK) as u16)));
        }
        out
    }

    /// how much more earth there is than there was (m³; what was dug away counts against it)
    pub fn menge(&self) -> f64 {
        self.bloecke.values().flat_map(|b| b.iter()).map(|&h| h as f64).sum::<f64>() * RASTER * RASTER
    }

    /// -> how much higher the place is now (the change as it was stored)
    fn dazu(&mut self, i: usize, k: usize, h: f32) -> f64 {
        let b = self.bloecke.entry(((i / BLOCK) as u16, (k / BLOCK) as u16)).or_insert_with(|| Arc::new([0.0; BLOCK * BLOCK]));
        let q = &mut Arc::make_mut(b)[(k % BLOCK) * BLOCK + i % BLOCK];
        let alt = *q;
        *q += h;
        let neu = *q;
        self.stand += 1;
        if self.spur.len() >= SPUR {
            self.spur.drain(..SPUR / 2);
        }
        self.spur.push((self.stand, i as u16, k as u16));
        let (i, k) = (i as u16, k as u16);
        self.rahmen = Some(self.rahmen.map_or([i, k, i, k], |r| [r[0].min(i), r[1].min(k), r[2].max(i), r[3].max(k)]));
        neu as f64 - alt as f64
    }
}

/// below this charge (kg) a blast digs nothing and fells no tree: the automatic cannons' shells; a shell without a charge fells the tree it
/// meets from this calibre (mm) on, not a machine gun's nor an automatic cannon's
pub const LADUNG_MIN: f64 = 0.5;
pub const KALIBER_BAUM: f64 = 60.0;
/// clods in the air at most, the black places kept
const BROCKEN: usize = 320;
const BRAENDE: usize = 96;
/// of what a crater throws out, this share flies as clods; the rest goes up as a cloud and comes down round it as its rim
const IN_BROCKEN: f64 = 0.3;

/// the crater a charge of `ladung` kg (as TNT) digs where it bursts on the ground: its radius and its depth (m).  As the cube root of the
/// charge, larger than real ones, so that one sees them: a tank's high explosive shell (2.3 kg) 1.4 x 0.39 m, a shell of 155 mm (9 kg)
/// 2.2 x 0.75 m, a bomb of 227 kg (100 kg) 5.0 x 2.7 m; the larger the deeper for its width
pub fn krater_mass(ladung: f64) -> (f64, f64) {
    let r = 1.07 * kubikwurzel(ladung);
    (r, 0.17 * r + 0.075 * r * r)
}

/// how deep a crater of radius r is at `q` radii from its middle, for a depth of 1: a bowl (1 - q²) for a small one, for a large one walls
/// steep at the top as (1 - q⁴) that a car does not climb out of (at the edge twice and four times as steep as deep over the radius)
pub fn krater_profil(r: f64, q: f64) -> f64 {
    let a = stufe(1.4, 5.0, r);
    let q2 = q * q;
    (1.0 - a) * (1.0 - q2) + a * (1.0 - q2 * q2)
}

/// how far from a blast on the ground the trees fall: 3.4 m for a tank's shell, 5.4 m for 155 mm, 12 m for a bomb
pub fn faellweite(ladung: f64) -> f64 {
    2.6 * kubikwurzel(ladung)
}

/// the cube root (Newton's steps: the same number on every machine)
pub fn kubikwurzel(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut y = 1.0 + x / 3.0;
    for _ in 0..40 {
        y = (2.0 * y + x / (y * y)) / 3.0;
    }
    y
}

/// a clod of earth in the air: its number (the picture's dice), where, how fast, how much (m³), since when (s)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brocken {
    pub nr: u32,
    pub ort: Vec3,
    pub v: Vec3,
    pub menge: f64,
    pub seit: f64,
}

/// the cloud of earth over a crater: where (on the ground), the crater's radius, how much earth (m³), the seconds until it is down; whose
/// black place it covers
#[derive(Clone, Copy, Debug, PartialEq)]
struct Wolke {
    ort: Vec3,
    r: f64,
    menge: f64,
    uhr: f64,
    brand: u32,
}

/// what a blast blackened: its number, its middle on the ground, its radius, on concrete (no hole there); the ground under it lies as it
/// stays (the cloud is down)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brand {
    pub nr: u32,
    pub ort: Vec3,
    pub r: f64,
    pub beton: bool,
    pub liegt: bool,
}

/// the map in a game
pub struct Karte {
    pub gelaende: Arc<Gelaende>,
    pub erde: Arc<Erde>,
    /// the ground's body; the rectangles of samples [x, z, x, z] (both ends in them) it does not have yet as they are now
    pub(crate) boden: Option<BodyId>,
    /// the boxes of what stands about
    pub(crate) masse: Kollision,
    neu: Vec<[usize; 4]>,
    /// each tree's trunk (None: a bush, or it lies)
    stamm: Vec<Option<BodyId>>,
    liegt: Vec<bool>,
    /// the trees by squares of FELD
    gitter: Vec<Vec<u32>>,
    pub gefallen: Vec<Fall>,
    pub scheiben: Vec<Scheibe>,
    pub punkte: u32,
    pub treffer: u32,
    pub weitester: f64,
    pub letzter: Option<Bahntreffer>,
    /// the infantry's range
    pub schiessbahn: schiessbahn::Bahn,
    wurf: Pcg32,
    /// what blasts threw up and is not down yet: clods, the clouds that come down as the craters' rims; the black they left (the last
    /// BRAENDE); earth that came down where none can lie (concrete, buildings, beyond the edge: m³)
    pub brocken: Vec<Brocken>,
    wolken: Vec<Wolke>,
    pub braende: Vec<Brand>,
    pub verloren: f64,
    /// (a region) the same trees at its second airfield: their trunks, which of them lie, those that fall (the picture has them standing)
    stamm_ost: Vec<Option<BodyId>>,
    liegt_ost: Vec<bool>,
    pub gefallen_ost: Vec<Fall>,
    /// (a region) the solid ground outside the maps
    pub land_boden: Option<land_boden::LandBoden>,
    /// (a region) its barracks: who holds them (land_kaserne.rs)
    pub kasernen: Option<crate::land_kaserne::Kasernen>,
    /// (a region) its railway: the ramps where vehicles come and go (land_bahn.rs)
    pub bahn: Option<crate::land_bahn::Bahn>,
}

const FELD: f64 = 16.0;
const FELDER: usize = (2.0 * HALB / FELD) as usize + 1;

fn feld(x: f64, z: f64) -> usize {
    let i = |v: f64| (((v + HALB) / FELD).max(0.0) as usize).min(FELDER - 1);
    i(z) * FELDER + i(x)
}

/// half as high as a trunk's body, a fence post's
const STAMM: f64 = 1.9;
const PFOSTEN: f64 = 1.0;

/// (a body of the world) a tree's trunk or a fence post: what a vehicle pushes down
pub fn ist_stamm(s: &Shape) -> bool {
    matches!(s, Shape::Capsule { half_height, .. } if *half_height == STAMM || *half_height == PFOSTEN)
}

impl Karte {
    pub fn neu(sim: &mut Simulation, gelaende: Arc<Gelaende>) -> Result<Karte, String> {
        let masse = Kollision::eingebaut()?;
        let boden = gelaende.koerper(sim, &masse);
        let mut stamm = Vec::with_capacity(gelaende.baeume.len());
        let mut gitter = alloc::vec![Vec::new(); FELDER * FELDER];
        for (i, b) in gelaende.baeume.iter().enumerate() {
            gitter[feld(b.ort.x, b.ort.z)].push(i as u32);
            let r = PFLANZEN[b.art as usize].1 * b.gross;
            stamm.push(if r > 0.0 { sim.add(RigidBody::fixed(Shape::capsule(if b.art == ZAUN { PFOSTEN } else { STAMM }, r), Iso::at(b.ort + Vec3::new(0.0, if b.art == ZAUN { 1.0 } else { 1.7 }, 0.0))).with_layers(EBENE_WELT, u32::MAX)).ok() } else { None });
        }
        // (a region's second airfield has the same trees)
        let mut stamm_ost = Vec::new();
        if gelaende.land.is_some() {
            for b in &gelaende.baeume {
                let r = PFLANZEN[b.art as usize].1 * b.gross;
                let zaun = b.art == ZAUN;
                stamm_ost.push(if r > 0.0 { sim.add(RigidBody::fixed(Shape::capsule(if zaun { 1.0 } else { 1.9 }, r), Iso::at(b.ort + Vec3::new(flugplatz::OST, if zaun { 1.0 } else { 1.7 }, 0.0))).with_layers(EBENE_WELT, u32::MAX)).ok() } else { None });
            }
        }
        let liegt_ost = alloc::vec![false; stamm_ost.len()];
        let land_boden = gelaende.land.zip(gelaende.land_korb.clone()).map(|(l, k)| land_boden::LandBoden::neu(l, k)).map(|b| match &gelaende.vorher { Some(v) => b.mit_vorher(v), None => b });
        let kasernen = gelaende.land.map(crate::land_kaserne::Kasernen::neu);
        let bahn = gelaende.land.zip(kasernen.as_ref()).map(|(l, k)| crate::land_bahn::Bahn::neu(l, k));
        let scheiben = scheiben(&gelaende).into_iter().map(|(art, ort, fahrt)| Scheibe { art, ort, klappt: 0.0, steht: true, uhr: 0.0, fahrt, hin: 1.0 }).collect();
        let liegt = alloc::vec![false; stamm.len()];
        let schiessbahn = schiessbahn::Bahn::neu(&gelaende);
        Ok(Karte { schiessbahn, gelaende, erde: Arc::default(), boden, masse, neu: Vec::new(), stamm, liegt, gitter, gefallen: Vec::new(), scheiben, punkte: 0, treffer: 0, weitester: 0.0, letzter: None, wurf: Pcg32::derive(0x7363_6865, 7), brocken: Vec::new(), wolken: Vec::new(), braende: Vec::new(), verloren: 0.0, stamm_ost, liegt_ost, gefallen_ost: Vec::new(), land_boden, kasernen, bahn })
    }

    /// the trees for which `f` is true in the squares around a place
    fn finden(&self, x: f64, z: f64, r: f64, f: impl Fn(&Baum) -> bool) -> Vec<usize> {
        let mut out = Vec::new();
        if self.land_boden.is_some() {
            // (a region: outside the maps are none of these; those of the second airfield are numbered on after the first one's)
            let ost = flugplatz::platz(x);
            if (x - ost).abs().max(z.abs()) > HALB + r {
                return out;
            }
            if ost > 0.0 {
                let i = |v: f64| (((v + HALB) / FELD).max(0.0) as usize).min(FELDER - 1);
                let n = self.gelaende.baeume.len();
                for k in i(z - r)..=i(z + r) {
                    for j in i(x - ost - r)..=i(x - ost + r) {
                        out.extend(self.gitter[k * FELDER + j].iter().map(|&b| b as usize).filter(|&b| !self.liegt_ost[b] && f(&self.baum(n + b))).map(|b| n + b));
                    }
                }
                return out;
            }
        }
        let i = |v: f64| (((v + HALB) / FELD).max(0.0) as usize).min(FELDER - 1);
        for k in i(z - r)..=i(z + r) {
            for j in i(x - r)..=i(x + r) {
                out.extend(self.gitter[k * FELDER + j].iter().map(|&b| b as usize).filter(|&b| !self.liegt[b] && f(&self.gelaende.baeume[b])));
            }
        }
        out
    }

    /// the tree of a number `finden` gave
    fn baum(&self, b: usize) -> Baum {
        let n = self.gelaende.baeume.len();
        let q = self.gelaende.baeume[b % n];
        if b < n { q } else { Baum { ort: q.ort + Vec3::new(flugplatz::OST, 0.0, 0.0), ..q } }
    }

    fn faellen(&mut self, sim: &mut Simulation, baum: usize, hin: [f64; 2]) {
        let n = self.gelaende.baeume.len();
        if baum >= n {
            let baum = baum - n;
            if let Some(k) = self.stamm_ost[baum].take() {
                sim.remove(k);
            }
            self.liegt_ost[baum] = true;
            self.gefallen_ost.push(Fall { baum, seit: 0.0, hin });
            return;
        }
        if let Some(k) = self.stamm[baum].take() {
            sim.remove(k);
        }
        self.liegt[baum] = true;
        self.gefallen.push(Fall { baum, seit: 0.0, hin });
    }

    /// a blast: the trees within `r` fall away from it -> how many
    pub fn umwerfen(&mut self, sim: &mut Simulation, x: f64, z: f64, r: f64) -> u32 {
        let alle = self.finden(x, z, r, |b| (b.ort.x - x) * (b.ort.x - x) + (b.ort.z - z) * (b.ort.z - z) < r * r);
        for &i in &alle {
            let o = self.baum(i).ort;
            let (dx, dz) = (o.x - x, o.z - z);
            let l = sqrt(dx * dx + dz * dz).max(1e-6);
            self.faellen(sim, i, [dx / l, dz / l]);
        }
        alle.len() as u32 + self.land_boden.as_mut().map_or(0, |b| b.umwerfen(sim, x, z, r))
    }

    /// what a vehicle pushes down: the trees under a box on the ground: its middle, its way ahead, half its width and length, its speed, its mass
    pub fn unter(&mut self, sim: &mut Simulation, m: Vec3, vorn: [f64; 2], halb: [f64; 2], v: [f64; 2], masse: f64) -> land_boden::Umgefahren {
        let r = halb[0].max(halb[1]) + 1.0;
        let alle = self.finden(m.x, m.z, r, |b| {
            let (x, z) = (b.ort.x - m.x, b.ort.z - m.z);
            let (a, q) = (x * vorn[0] + z * vorn[1], x * vorn[1] - z * vorn[0]);
            a.abs() < halb[1] + 0.35 && q.abs() < halb[0] + 0.20 && (b.ort.y - m.y).abs() < 4.0
        });
        let l = sqrt(v[0] * v[0] + v[1] * v[1]).max(1e-6);
        for &i in &alle {
            self.faellen(sim, i, [v[0] / l, v[1] / l]);
        }
        let mut n = self.land_boden.as_mut().map_or_else(Default::default, |b| b.unter(sim, m, vorn, halb, v, masse));
        n.baeume += alle.len() as u32;
        n
    }

    /// a jet meets a tree's crown: where, with which wing (0 the left; None: with its middle).  The tree falls
    pub fn krone(&mut self, sim: &mut Simulation, l: &Iso, v: Vec3) -> Option<(Vec3, Option<usize>)> {
        let alle = self.finden(l.pos.x, l.pos.z, 11.0, |b| b.art != ZAUN && b.ort.y + 0.94 * PFLANZEN[b.art as usize].2 * b.gross > l.pos.y + 1.6);
        let lang = sqrt(v.x * v.x + v.z * v.z).max(1e-6);
        for i in alle {
            let o = self.baum(i).ort;
            let q = l.inverse_transform_point(Vec3::new(o.x, l.pos.y + 2.0, o.z));
            // (within its half of the delta)
            if q.z.abs() < 8.0 && q.x.abs() < 1.6 + 4.4 * clamp((4.0 - q.z) / 6.5, 0.0, 1.0) {
                self.faellen(sim, i, [v.x / lang, v.z / lang]);
                return Some((Vec3::new(o.x, l.pos.y + 2.0, o.z), if q.x.abs() < 1.7 { None } else { Some(usize::from(q.x < 0.0)) }));
            }
        }
        self.land_boden.as_mut().and_then(|b| b.krone(sim, l, v))
    }

    /// a place in a tree's crown, or in its trunk
    pub fn im_baum(&self, p: Vec3) -> bool {
        !self.finden(p.x, p.z, 3.4, |b| {
            let (_, stamm, hoch) = PFLANZEN[b.art as usize];
            let (hoch, ueber) = (hoch * b.gross, p.y - b.ort.y);
            // (a pine's crown begins high up, a birch's lower, a juniper's at the ground)
            let (ab, breit) = [(0.45, 2.0), (0.28, 1.7), (0.0, 0.75), (0.0, 0.0)][b.art as usize];
            let k = ueber / hoch;
            let r = if !(0.0..1.0).contains(&k) { 0.0 } else if k < ab { stamm } else { (breit * b.gross * (1.0 - k) / (1.0 - ab) * 1.25).min(breit * b.gross) };
            let (x, z) = (p.x - b.ort.x, p.z - b.ort.z);
            x * x + z * z < r * r
        }).is_empty() || self.land_boden.as_ref().is_some_and(|b| b.im_baum(p))
    }

    /// a tick: what falls falls, the targets go up and down and to and fro
    pub fn tick(&mut self, sim: &mut Simulation, dt: f64) {
        self.fliegen(dt);
        self.boden_neu(sim);
        for g in self.gefallen.iter_mut().chain(&mut self.gefallen_ost) {
            g.seit += dt;
        }
        for s in self.scheiben.iter_mut() {
            let soll = if s.steht { 0.0 } else { 1.0 };
            s.klappt += clamp(soll - s.klappt, -1.1 * dt, 2.6 * dt);
            s.uhr -= dt;
            if s.uhr <= 0.0 {
                s.steht = true;
            }
            if let Some([a, b, tempo]) = s.fahrt {
                s.ort.x += s.hin * tempo * dt;
                if s.ort.x > b {
                    s.hin = -1.0;
                } else if s.ort.x < a {
                    s.hin = 1.0;
                }
                s.ort.y = self.gelaende.hoehe(s.ort.x, s.ort.z);
            }
        }
    }

    /// a shell flew from a to b (or burst there: `spreng` metres around): does it meet a target that stands?  `von`: where it was fired,
    /// `mein`: by the player -> the place
    pub fn treffen(&mut self, a: Vec3, b: Vec3, spreng: f64, von: Vec3, mein: bool, takt: u64) -> Option<Vec3> {
        if a.x.min(b.x) > BAHN_X + BAHN_B || a.x.max(b.x) < BAHN_X - BAHN_B {
            return None;
        }
        for s in self.scheiben.iter_mut().filter(|s| s.steht && s.klappt < 0.3) {
            let [hb, h] = SCHEIBEN[s.art as usize];
            // (they all look to the firing line: a plane across z)
            let dz = b.z - a.z;
            let t = if dz.abs() > 1e-9 { (s.ort.z - a.z) / dz } else { -1.0 };
            let p = a + (b - a) * clamp(t, 0.0, 1.0);
            let durch = (0.0..=1.0).contains(&t) && (p.x - s.ort.x).abs() < hb && p.y > s.ort.y && p.y < s.ort.y + h;
            let nah = spreng > 0.0 && (b - s.ort - Vec3::new(0.0, 1.0, 0.0)).length() < 0.6 * spreng + 0.8;
            if !durch && !nah {
                continue;
            }
            s.steht = false;
            s.uhr = 7.0 + 8.0 * self.wurf.f64();
            if mein {
                let weit = sqrt((s.ort.x - von.x) * (s.ort.x - von.x) + (s.ort.z - von.z) * (s.ort.z - von.z));
                // (the farther the more, a moving one twice)
                let punkte = ((weit / 100.0 + 0.5) as u32).max(1) * if s.fahrt.is_some() { 2 } else { 1 };
                self.punkte += punkte;
                self.treffer += 1;
                self.weitester = self.weitester.max(weit);
                self.letzter = Some(Bahntreffer { takt, weit, punkte });
            }
            return Some(p);
        }
        None
    }

    /// the range begins anew
    pub fn bahn_neu(&mut self) {
        (self.punkte, self.treffer, self.weitester, self.letzter) = (0, 0, 0.0, None);
        for s in self.scheiben.iter_mut() {
            (s.steht, s.uhr) = (true, 0.0);
        }
        // (the clearing lane is level again)
        let [x, z, a, b] = raeumbahn::PLATZ;
        self.ebnen([x - a - 6.0, z - b, x + a + 6.0, z + b]);
    }

    /// the ground as it is now
    pub fn hoehe(&self, x: f64, z: f64) -> f64 {
        let h = self.gelaende.hoehe(x, z);
        // (the earth is moved in the west alone)
        if let Some(b) = self.land_boden.as_ref().filter(|b| !b.zerstoerung.auflage.leer() && Gelaende::index(x, z).is_none()) {
            // (the region: rubble, craters)
            return b.hoehe(x, z);
        }
        if self.erde.leer() || flugplatz::platz(x) > 0.0 {
            return h;
        }
        let Some((i, k, a, b)) = Gelaende::index(x, z) else { return h };
        let q = |i: usize, k: usize| self.erde.an(i, k) as f64;
        let (p, d) = (q(i, k), q(i + 1, k + 1));
        h + if a >= b { let r = q(i + 1, k); p + (r - p) * a + (d - r) * b } else { let r = q(i, k + 1); p + (r - p) * b + (d - r) * a }
    }

    /// the earth at a place higher or lower by so much (concrete, buildings and the edge stay as they are) -> by how much it is
    fn heben(&mut self, i: usize, k: usize, h: f64) -> f64 {
        const RAND: usize = (16.0 / RASTER) as usize;
        if i < RAND || k < RAND || i + RAND >= N || k + RAND >= N || h.abs() < 1e-5 {
            return 0.0;
        }
        let g = &self.gelaende;
        let (x, z) = (stelle(i), stelle(k));
        if g.platte[k * N + i] != 0 || g.bauten.iter().filter(|b| fluss::klein(b.art).is_none_or(|r| (b.ort.x - x).abs() < r && (b.ort.z - z).abs() < r)).any(|b| (b.ort.x - x).abs() < if kaserne::klein(b.art) { 4.0 } else { 14.0 } && (b.ort.z - z).abs() < if kaserne::klein(b.art) { 4.0 } else { 12.0 } && !(matches!(b.art, "igel" | "findling") || b.art.starts_with("raeum"))) {
            return 0.0;
        }
        // (nobody digs to the middle of the earth nor builds a mountain)
        let jetzt = self.erde.an(i, k) as f64;
        let h = clamp(jetzt + h, -3.2, 3.0) - jetzt;
        if h.abs() < 1e-5 {
            return 0.0;
        }
        let h = Arc::make_mut(&mut self.erde).dazu(i, k, h as f32);
        // (what one blade or one bucket moves lies together: a rectangle each)
        match self.neu.iter_mut().find(|q| i + 3 > q[0] && i < q[2] + 3 && k + 3 > q[1] && k < q[3] + 3) {
            Some(q) => *q = [q[0].min(i), q[1].min(k), q[2].max(i), q[3].max(k)],
            None => self.neu.push([i, k, i, k]),
        }
        h
    }

    /// what was dug or heaped up since the last tick, into the ground's body: what stands there wakes
    fn boden_neu(&mut self, sim: &mut Simulation) {
        let Some(boden) = self.boden else { return };
        for [x0, z0, x1, z1] in self.neu.drain(..) {
            let h: Vec<f32> = (z0..=z1).flat_map(|k| (x0..=x1).map(move |i| (i, k))).map(|(i, k)| self.gelaende.h[k * N + i] + self.erde.an(i, k)).collect();
            sim.set_heights(boden, [x0, z0], [x1 + 1 - x0, z1 + 1 - z0], &h);
        }
    }

    /// a blade or a bucket in the earth: its edge (the middle, the way across), half its width, where it pushes (along the ground), what a
    /// bucket holds already (m³; a blade: None) -> how much it moved in this tick (m³), where its edge met the ground
    pub fn graben(&mut self, kante: Vec3, quer: [f64; 2], halb: f64, hin: [f64; 2], voll: Option<f64>) -> f64 {
        let zelle = RASTER * RASTER;
        let mut weg = 0.0;
        let i0 = |v: f64| (((v + HALB) / RASTER + 0.5).max(0.0) as usize).min(N - 1);
        let (mi, mk) = (i0(kante.x), i0(kante.z));
        let r = ((halb + 0.5).max(1.05) / RASTER) as usize + 1;
        for k in mk.saturating_sub(r)..=mk + r {
            for i in mi.saturating_sub(r)..=mi + r {
                let (x, z) = (stelle(i) - kante.x, stelle(k) - kante.z);
                let (a, b) = (x * quer[0] + z * quer[1], x * hin[0] + z * hin[1]);
                if a.abs() > halb + 0.5 || b.abs() > 1.05 || voll.is_some_and(|v| v + weg > LOEFFEL + 0.1) {
                    continue;
                }
                let h = self.hoehe(stelle(i), stelle(k)) - kante.y;
                if h > 0.02 {
                    // (a little of it at a time)
                    let ab = h.min(if voll.is_some() { 0.04 } else { 0.06 });
                    weg -= self.heben(i, k, -ab) * zelle;
                }
            }
        }
        if voll.is_none() && weg > 0.0 {
            // (a blade pushes it on before itself)
            self.schuetten(kante.x + hin[0] * 2.6, kante.z + hin[1] * 2.6, weg);
        }
        weg
    }

    /// a mine plough in the earth: like a blade, but never deeper than FURCHE below the ground as it was made, and what it takes goes to both
    /// sides of it as banks -> how much it moved in this tick (m³)
    pub fn pfluegen(&mut self, kante: Vec3, quer: [f64; 2], halb: f64, hin: [f64; 2]) -> f64 {
        let zelle = RASTER * RASTER;
        let i0 = |v: f64| (((v + HALB) / RASTER + 0.5).max(0.0) as usize).min(N - 1);
        let (mi, mk) = (i0(kante.x), i0(kante.z));
        let r = ((halb + 0.5).max(1.05) / RASTER) as usize + 1;
        let mut weg = [0.0f64; 2];
        for k in mk.saturating_sub(r)..=mk + r {
            for i in mi.saturating_sub(r)..=mi + r {
                let (x, z) = (stelle(i) - kante.x, stelle(k) - kante.z);
                let (a, b) = (x * quer[0] + z * quer[1], x * hin[0] + z * hin[1]);
                if a.abs() > halb + 0.2 || b.abs() > 1.05 {
                    continue;
                }
                let (x, z) = (stelle(i), stelle(k));
                let ab = self.hoehe(x, z) - kante.y.max(self.gelaende.hoehe(x, z) - FURCHE);
                if ab > 0.01 {
                    weg[usize::from(a < 0.0)] -= self.heben(i, k, -ab.min(0.07)) * zelle;
                }
            }
        }
        for (menge, s) in weg.into_iter().zip([1.0, -1.0]) {
            if menge > 0.0 {
                // (an even bank, not a row of heaps: what is taken comes in portions, each goes where the last metres of the bank lack most)
                let mitte = s * (halb + 0.9);
                let mut wall = Vec::new();
                for k in mk.saturating_sub(r + 5)..=mk + r + 5 {
                    for i in mi.saturating_sub(r + 5)..=mi + r + 5 {
                        let (x, z) = (stelle(i) - kante.x, stelle(k) - kante.z);
                        let (a, b) = (x * quer[0] + z * quer[1], x * hin[0] + z * hin[1]);
                        let quer = (a - mitte).abs() / WALL[0];
                        if quer < 1.0 && b < -0.2 && b > -WALL[1] {
                            wall.push((i, k, (WALL[2] * (1.0 - quer) - self.erde.an(i, k) as f64).max(1e-3)));
                        }
                    }
                }
                self.verteilen(&wall, menge);
            }
        }
        weg[0] + weg[1]
    }

    /// a piece of a clearing line went off: a shallow trough along the way it lay (its pieces overlap), clods, a black strip
    pub fn raeumen(&mut self, sim: &mut Simulation, ort: Vec3, nr: u32) {
        self.umwerfen(sim, ort.x, ort.z, 3.2);
        let hoch = (ort.y - self.hoehe(ort.x, ort.z)).max(0.0);
        self.kraterform(ort, (2.3, 0.16), 5, hoch, nr);
    }

    /// what was dug and heaped up in a rectangle [x0, z0, x1, z1] is as it was made again, the black in it gone
    pub fn ebnen(&mut self, [x0, z0, x1, z1]: [f64; 4]) {
        let i = |v: f64| ((v + HALB) / RASTER).clamp(0.0, (N - 1) as f64) as usize;
        for k in i(z0)..=i(z1) {
            for j in i(x0)..=i(x1) {
                let h = self.erde.an(j, k) as f64;
                if h != 0.0 {
                    self.heben(j, k, -h);
                }
            }
        }
        let drin = |p: Vec3| p.x > x0 && p.x < x1 && p.z > z0 && p.z < z1;
        self.braende.retain(|b| !drin(b.ort));
        self.brocken.retain(|b| !drin(b.ort));
        self.wolken.retain(|w| !drin(w.ort));
    }

    /// so much earth (m³) onto a place
    pub fn schuetten(&mut self, x: f64, z: f64, menge: f64) {
        self.kegel(x, z, menge, 1.9);
    }

    /// the places of the grid nearer than r to a point, and how near
    fn um(x: f64, z: f64, r: f64) -> Vec<(usize, usize, f64)> {
        let i = |v: f64| ((v + HALB) / RASTER).clamp(0.0, (N - 1) as f64) as usize;
        let mut out = Vec::new();
        for k in i(z - r)..=(i(z + r) + 1).min(N - 1) {
            for j in i(x - r)..=(i(x + r) + 1).min(N - 1) {
                let (u, v) = (stelle(j) - x, stelle(k) - z);
                let d = sqrt(u * u + v * v);
                if d < r {
                    out.push((j, k, d));
                }
            }
        }
        out
    }

    /// so much earth (m³) as a cone of radius r onto a place (the places within it by how near they are) -> what found no room (m³)
    fn kegel(&mut self, x: f64, z: f64, menge: f64, r: f64) -> f64 {
        let alle: Vec<(usize, usize, f64)> = Self::um(x, z, r).into_iter().map(|(i, k, d)| (i, k, 1.0 - d / r)).collect();
        self.verteilen(&alle, menge)
    }

    /// so much earth (m³) over places, each by its weight -> what found no room
    fn verteilen(&mut self, alle: &[(usize, usize, f64)], menge: f64) -> f64 {
        let summe: f64 = alle.iter().map(|q| q.2).sum();
        if summe <= 0.0 {
            return menge;
        }
        let zelle = RASTER * RASTER;
        let mut da = 0.0;
        for &(i, k, g) in alle {
            da += self.heben(i, k, menge * g / summe / zelle) * zelle;
        }
        menge - da
    }

    /// a blast of `ladung` kg (as TNT) at a place, `nr` its number (the dice's): the trees round it fall away from it, the fewer the higher
    /// over the ground it is; on the ground (`frei`: not on a vehicle) it digs a crater, throws its earth up and leaves the ground black ->
    /// how many trees fell
    pub fn einschlag(&mut self, sim: &mut Simulation, ort: Vec3, ladung: f64, nr: u32, frei: bool) -> u32 {
        if ladung < LADUNG_MIN {
            return 0;
        }
        let hoch = (ort.y - self.hoehe(ort.x, ort.z)).max(0.0);
        let r = faellweite(ladung) * clamp(1.0 - (hoch - 2.0) / 8.0, 0.0, 1.0);
        let n = if r > 0.0 { self.umwerfen(sim, ort.x, ort.z, r) } else { 0 };
        if frei {
            self.krater(ort, ladung, hoch, nr);
        }
        n
    }

    /// (military wave 2) a grenade of the player's (schuetze.rs: its charge is below LADUNG_MIN) bursts at a place: it fells no tree, but on the
    /// ground (`frei`) it digs the smallest crater there is, that of LADUNG_MIN (0.85 x 0.2 m): one of its own size (0.37 m) would fall between the
    /// points of the ground's metre and show nothing of where it went
    pub fn granate(&mut self, ort: Vec3, nr: u32, frei: bool) {
        if frei {
            let hoch = (ort.y - self.hoehe(ort.x, ort.z)).max(0.0);
            self.krater(ort, LADUNG_MIN, hoch, nr);
        }
    }

    /// the crater: a bowl out of the ground, its earth as clods to all sides (more near than far) and as a cloud that comes down round it.
    /// A blast over the ground digs less, one as high as the crater is wide nothing; on concrete it leaves a black place alone
    fn krater(&mut self, ort: Vec3, ladung: f64, hoch: f64, nr: u32) {
        self.kraterform(ort, krater_mass(ladung), ((6.0 + 6.0 * sqrt(ladung)) as usize).min(64), hoch, nr);
    }

    /// the same with its radius and depth (m) and its number of clods given
    fn kraterform(&mut self, ort: Vec3, (r0, t0): (f64, f64), n: usize, hoch: f64, nr: u32) {
        let k = clamp(1.0 - (hoch - 0.3) / r0, 0.0, 1.0);
        // (beyond the map's edge the land is no grid; a region's ground takes no hole yet, it is black there)
        let draussen = Gelaende::index(ort.x, ort.z).is_none();
        if k <= 0.0 || draussen && self.land_boden.is_none() {
            return;
        }
        let (r, t) = (r0 * sqrt(k), t0 * k);
        let mitte = Vec3::new(ort.x, self.hoehe(ort.x, ort.z), ort.z);
        let beton = draussen || flugplatz::platz(ort.x) > 0.0 || self.gelaende.beton_da(ort.x, ort.z);
        if self.braende.len() >= BRAENDE {
            self.braende.remove(0);
        }
        self.braende.push(Brand { nr, ort: mitte, r: if beton { 0.9 * r } else { 1.35 * r }, beton, liegt: beton });
        if beton {
            return;
        }
        let zelle = RASTER * RASTER;
        let mut weg = 0.0;
        for (i, k, d) in Self::um(ort.x, ort.z, r) {
            weg -= self.heben(i, k, -t * krater_profil(r, d / r)) * zelle;
        }
        let mut w = Pcg32::derive(0x6B72_6174, nr as u64);
        let je = IN_BROCKEN * weg / n as f64;
        let mut rest = weg;
        for b in 0..n {
            if self.brocken.len() >= BROCKEN || je < 1e-3 {
                break;
            }
            // (thrown 43 to 69 degrees up, to land 1.6 to 5 radii out on level ground)
            let (s, c) = sincos(w.f64() * TAU);
            let (se, ce) = sincos(0.75 + 0.45 * w.f64());
            let weit = r * (1.6 + 3.4 * w.f64() * w.f64());
            let v = sqrt(weit * 9.81 / (2.0 * se * ce));
            let von = mitte + Vec3::new(c, 0.0, s) * (0.4 * r * w.f64()) + Vec3::new(0.0, 0.2, 0.0);
            self.brocken.push(Brocken { nr: nr.wrapping_mul(64).wrapping_add(b as u32), ort: von, v: Vec3::new(c * ce * v, se * v, s * ce * v), menge: je, seit: 0.0 });
            rest -= je;
        }
        self.wolken.push(Wolke { ort: mitte, r, menge: rest, uhr: 0.7 * sqrt(r), brand: nr });
    }

    /// a tick of what is in the air: the clods fly and lie where they come down (a little heap each), a cloud that is down is a crater's rim:
    /// thickest at its edge, thinner outwards as the cube of the way, to 2.4 radii
    fn fliegen(&mut self, dt: f64) {
        for w in self.wolken.iter_mut() {
            w.uhr -= dt;
        }
        while let Some(i) = self.wolken.iter().position(|w| w.uhr <= 0.0) {
            let w = self.wolken.remove(i);
            let alle: Vec<(usize, usize, f64)> = Self::um(w.ort.x, w.ort.z, 2.4 * w.r).into_iter().map(|(i, k, d)| { let q = d / w.r; (i, k, stufe(0.78, 1.02, q) * stufe(2.4, 2.0, q) / (q * q * q).max(1.0)) }).filter(|x| x.2 > 0.0).collect();
            self.verloren += self.verteilen(&alle, w.menge);
            if let Some(b) = self.braende.iter_mut().find(|b| b.nr == w.brand) {
                b.liegt = true;
            }
        }
        if self.brocken.is_empty() {
            return;
        }
        let mut alle = core::mem::take(&mut self.brocken);
        alle.retain_mut(|b| {
            b.seit += dt;
            b.ort = b.ort + b.v * dt - Vec3::new(0.0, 0.5 * 9.81 * dt * dt, 0.0);
            b.v.y -= 9.81 * dt;
            if Gelaende::index(b.ort.x, b.ort.z).is_none() {
                self.verloren += b.menge;
                return false;
            }
            if b.v.y > 0.0 || b.ort.y > self.hoehe(b.ort.x, b.ort.z) {
                return true;
            }
            self.verloren += self.kegel(b.ort.x, b.ort.z, b.menge, (1.4 * kubikwurzel(b.menge)).clamp(0.8, 1.9));
            false
        });
        self.brocken = alle;
    }

    /// a shell met something at a place, flying along `hin`: when that was a trunk, the tree falls the way the shell went -> whether one did
    pub fn stamm(&mut self, sim: &mut Simulation, ort: Vec3, hin: Vec3) -> bool {
        let alle = self.finden(ort.x, ort.z, 2.0, |b| {
            let r = PFLANZEN[b.art as usize].1 * b.gross;
            let (dx, dz) = (b.ort.x - ort.x, b.ort.z - ort.z);
            r > 0.0 && dx * dx + dz * dz < (r + 0.15) * (r + 0.15) && ort.y > b.ort.y - 0.3 && ort.y < b.ort.y + 4.0
        });
        let Some(&i) = alle.first() else { return self.land_boden.as_mut().is_some_and(|b| b.stamm(sim, ort, hin)) };
        let l = sqrt(hin.x * hin.x + hin.z * hin.z).max(1e-6);
        self.faellen(sim, i, [hin.x / l, hin.z / l]);
        true
    }

    /// how deep the water stands over a place (0: none)
    pub fn wasser(&self, x: f64, z: f64) -> f64 {
        self.gelaende.spiegel(x, z).map_or(0.0, |s| (s - self.hoehe(x, z)).max(0.0))
    }
}

/// how deep a mine plough goes at most (m)
pub const FURCHE: f64 = 0.28;
/// so low on its vehicle (m) its skids carry it; faster than this (m/s) it does not let the vehicle go
pub const GLEITER: f64 = 0.25;
pub const PFLUGTEMPO: f64 = 3.6;
/// the bank beside its furrow: half its width, how far behind the blade it still grows, how high it is to be (m)
const WALL: [f64; 3] = [1.5, 4.5, 0.42];

/// what a bucket takes (m³): more than a real one, so that one sees what it does
pub const LOEFFEL: f64 = 2.4;

/// the height of the pool's water
pub fn wasserspiegel() -> f64 {
    FURT_RAND - FURT_TIEFE + WASSER
}

/// the drones to look at beside the apron (models munster_NAME, each with its stand) and their places along it (z)
pub const DROHNEN: [(&str, f64); 10] = [
    ("drohne", 372.0),
    ("drohne_luna", 379.0),
    ("drohne_spy_ranger", 366.0),
    ("drohne_leleka", 361.0),
    ("drohne_puma", 356.5),
    ("drohne_desert_hawk", 352.5),
    ("drohne_mavic", 348.5),
    ("drohne_lancet", 344.8),
    ("drohne_fpv", 341.5),
    ("drohne_tb2", 394.0),
];

/// the ways over the open land: the corners of squares of `je` metres where a vehicle can be, two of them joined where it gets from one to the
/// other
pub fn wege(g: &Gelaende, je: f64) -> (Vec<[f64; 2]>, Vec<(usize, usize)>) {
    let rand = HALB - 60.0;
    let n = (2.0 * rand / je) as i64 + 1;
    let ort = |i: i64| i as f64 * je - rand;
    let gut = |x: f64, z: f64| -> bool {
        if let Some(v) = kaserne::weg(x, z) {
            return v;
        }
        let [gx0, gx1, gz, gb, _] = GRABEN;
        g.steil(x, z) < 0.42
            && wald(x, z) < 0.55
            // (no crew drives over the clearing lane)
            && raeumbahn::abstand(x, z) > 10.0
            && g.wasser(x, z) <= 0.0
            && !(x > gx0 - 6.0 && x < gx1 + 6.0 && (z - gz).abs() < gb + 4.0)
            && furt_d(x, z) > 1.2
            && schiessbahn::abstand(x, z) > 8.0
            && !g.bauten.iter().any(|b| !matches!(b.art, "findling" | "igel" | "lampe" | "bahnschild" | "windsack") && !b.art.starts_with("drohne") && !b.art.starts_with("fluss") && (b.ort.x - x).abs() < 26.0 && (b.ort.z - z).abs() < 14.0)
            && !g.bauten.iter().any(|b| (b.ort.x - x).abs() < 4.0 && (b.ort.z - z).abs() < 4.0)
    };
    let mut nummer = alloc::vec![usize::MAX; (n * n) as usize];
    let mut knoten = Vec::new();
    for k in 0..n {
        for i in 0..n {
            if gut(ort(i), ort(k)) {
                nummer[(k * n + i) as usize] = knoten.len();
                knoten.push([ort(i), ort(k)]);
            }
        }
    }
    let mut kanten = Vec::new();
    for k in 0..n {
        for i in 0..n {
            let a = nummer[(k * n + i) as usize];
            if a == usize::MAX {
                continue;
            }
            for (di, dk) in [(1, 0), (0, 1), (1, 1), (-1, 1)] {
                let (u, v) = (i + di, k + dk);
                if u < 0 || u >= n || v >= n {
                    continue;
                }
                let b = nummer[(v * n + u) as usize];
                if b == usize::MAX {
                    continue;
                }
                let (p, q): ([f64; 2], [f64; 2]) = (knoten[a], knoten[b]);
                let m = (je / 8.0) as i32;
                let frei = (1..m).all(|s| {
                    let t = s as f64 / m as f64;
                    gut(p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t)
                });
                // (the ditch is narrow at its head: looked at every two metres)
                let nass = p[0].max(q[0]) > 690.0 && (1..4 * m).any(|s| { let t = s as f64 / (4 * m) as f64; g.wasser(p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t) > 0.0 });
                if frei && !nass {
                    kanten.push((a, b));
                }
            }
        }
    }
    (knoten, kanten)
}

/// one drives there straight from one place to the other: no water, no wood, no wall (the ways to the river: schwimmen.rs)
pub fn trocken(g: &Gelaende, a: [f64; 2], b: [f64; 2]) -> bool {
    let (x, z) = (b[0] - a[0], b[1] - a[1]);
    let n = (physics::math::sqrt(x * x + z * z) / 2.0) as i32 + 1;
    (0..=n).all(|i| {
        let t = i as f64 / n as f64;
        let (x, z) = (a[0] + x * t, a[1] + z * t);
        g.steil(x, z) < 0.42 && wald(x, z) < 0.55 && g.wasser(x, z) <= 0.0 && !g.bauten.iter().any(|b| (b.ort.x - x).abs() < 4.0 && (b.ort.z - z).abs() < 4.0)
    })
}

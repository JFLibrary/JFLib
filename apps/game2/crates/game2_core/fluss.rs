// fluss -- (Munster, water) the river on the training area's east side, the ditch for the bridge layers that runs into it, the paved
// place on its bank: where they lie, how deep they are cut, what stands beside them.  One level for all of it (SPIEGEL): the river lies in
// a valley with a flat floor.  It never comes near the ground the fights are on (x up to 680, z up to 640).
//
//   ufer        how far a place is from the water's edge (inside: less than 0), how wide the water is there, which way it flows
//   hoehe       the ground with the valley, the beds, the banks, the crossings, the ramps, the dams of the bridge
//   bewuchs     what grows on it; frei: nothing stands there; platte: concrete
//   stroemung   how fast the water goes
//   uferplatz   the places of the vehicles that swim or lay bridges
//   bauten      what stands there
//
// munster.rs asks these; x to the east, z to the south, the river flows to the south.

use alloc::vec::Vec;

use physics::math::{clamp, max, min, sqrt};
use physics::Vec3;

use crate::munster::{rausch, stufe, HALB};

/// the water's level, everywhere the same
pub const SPIEGEL: f64 = 6.0;
/// the paved place, the fortified banks: so high they are
pub const UFER_Y: f64 = SPIEGEL + 1.5;

// ---- where the water lies

/// the river's middle and how wide it is [x, z, width], from the north to the south, on beyond the map's edge
const FLUSS_PUNKTE: [[f64; 3]; 17] = [
    [1190.0, -1960.0, 24.0],
    [1160.0, -1600.0, 25.0],
    [1135.0, -1280.0, 26.0],
    [1120.0, -1000.0, 24.0],
    [1128.0, -760.0, 24.0],
    [1140.0, -480.0, 30.0],
    [1120.0, -200.0, 26.0],
    [1070.0, 60.0, 34.0],
    [1010.0, 280.0, 45.0],
    [960.0, 480.0, 60.0],
    [945.0, 640.0, 80.0],
    [960.0, 800.0, 70.0],
    [985.0, 960.0, 40.0],
    [960.0, 1120.0, 30.0],
    [930.0, 1280.0, 30.0],
    [910.0, 1600.0, 28.0],
    [935.0, 1960.0, 28.0],
];
/// the ditch: from its spring below the road to the river; straight where a crossing is
const BACH_PUNKTE: [[f64; 3]; 17] = [
    [735.0, 553.0, 3.0],
    [739.0, 562.0, 6.0],
    [740.0, 578.0, 8.0],
    [740.0, 602.0, 8.0],
    [748.0, 648.0, 12.0],
    [748.0, 672.0, 12.0],
    [757.0, 723.0, 16.0],
    [757.0, 747.0, 16.0],
    [770.5, 796.0, 21.0],
    [770.5, 820.0, 21.0],
    [796.0, 872.0, 22.0],
    [836.0, 900.0, 24.0],
    [860.0, 900.0, 24.0],
    [896.0, 922.0, 28.0],
    [914.0, 930.0, 32.0],
    [938.0, 930.0, 32.0],
    [975.0, 948.0, 32.0],
];
/// the dry gully above the spring
const RINNE: [[f64; 2]; 4] = [[704.0, 484.0], [716.0, 506.0], [728.0, 530.0], [735.0, 553.0]];
/// the road's dam over the ditch, pipes under it: its middle, half the width of its top
pub const DAMM: [f64; 2] = [752.0, 697.0];
const DAMM_B: f64 = 5.0;

/// between two points so many steps
const JE: usize = 8;

/// the bends rounded (Catmull and Rom), with the widths
const fn glatt<const N: usize, const M: usize>(p: &[[f64; 3]; N]) -> [[f64; 3]; M] {
    let mut out = [[0.0; 3]; M];
    let mut n = 0;
    while n < M {
        let (i, s) = (n / JE, n % JE);
        let t = s as f64 / JE as f64;
        let i1 = if i + 1 < N { i + 1 } else { N - 1 };
        let i2 = if i + 2 < N { i + 2 } else { N - 1 };
        let (a, b, c, d) = (p[if i == 0 { 0 } else { i - 1 }], p[i], p[i1], p[i2]);
        let mut k = 0;
        while k < 3 {
            out[n][k] = 0.5 * (2.0 * b[k] + (c[k] - a[k]) * t + (2.0 * a[k] - 5.0 * b[k] + 4.0 * c[k] - d[k]) * t * t + (3.0 * b[k] - a[k] - 3.0 * c[k] + d[k]) * t * t * t);
            k += 1;
        }
        n += 1;
    }
    out
}

pub const FLUSS: [[f64; 3]; 16 * JE + 1] = glatt(&FLUSS_PUNKTE);
pub const BACH: [[f64; 3]; 16 * JE + 1] = glatt(&BACH_PUNKTE);

/// a place seen from the water
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ufer {
    /// how far the water's edge is (m): less than 0 in the water
    pub d: f64,
    /// how wide the water is there, which way it flows
    pub breite: f64,
    pub hin: [f64; 2],
    /// the ditch, not the river
    pub bach: bool,
}


// ---- on through the land beyond the map (bild_weite.rs draws it there; one flies over it)

/// from the map's own edge to where the land ends in the haze: past the lakes and the villages
const NORD_PUNKTE: [[f64; 3]; 17] = [
    [1135.0, -1280.0, 26.0],
    [1160.0, -1600.0, 25.0],
    [1190.0, -1960.0, 24.0],
    [1320.0, -2550.0, 26.0],
    [1040.0, -3250.0, 24.0],
    [1230.0, -3950.0, 24.0],
    [820.0, -4700.0, 26.0],
    [1090.0, -5500.0, 24.0],
    [640.0, -6300.0, 22.0],
    [930.0, -7200.0, 24.0],
    [560.0, -8100.0, 22.0],
    [860.0, -9050.0, 22.0],
    [430.0, -10100.0, 22.0],
    [760.0, -11300.0, 20.0],
    [380.0, -12700.0, 20.0],
    [700.0, -14300.0, 20.0],
    [450.0, -16300.0, 20.0],
];
const SUED_PUNKTE: [[f64; 3]; 17] = [
    [930.0, 1280.0, 30.0],
    [910.0, 1600.0, 28.0],
    [935.0, 1960.0, 28.0],
    [1010.0, 2430.0, 30.0],
    [1230.0, 3050.0, 30.0],
    [1360.0, 3750.0, 32.0],
    [1330.0, 4400.0, 32.0],
    [940.0, 5150.0, 34.0],
    [1240.0, 6000.0, 34.0],
    [820.0, 6900.0, 34.0],
    [1150.0, 7900.0, 36.0],
    [740.0, 8950.0, 36.0],
    [1120.0, 10100.0, 38.0],
    [700.0, 11400.0, 38.0],
    [1060.0, 12900.0, 40.0],
    [640.0, 14500.0, 40.0],
    [900.0, 16300.0, 42.0],
];
pub const NORD: [[f64; 3]; 16 * JE + 1] = glatt(&NORD_PUNKTE);
pub const SUED: [[f64; 3]; 16 * JE + 1] = glatt(&SUED_PUNKTE);
/// half the width of the meadow it runs through out there: neither wood nor field in it
pub const AUE: f64 = 36.0;

/// how far the river's edge is out there (m, less than 0: in it), nothing where it is far
pub fn draussen(x: f64, z: f64) -> Option<Ufer> {
    if z.abs() < 1500.0 || !(100.0..1700.0).contains(&x) {
        return None;
    }
    linie(if z < 0.0 { &NORD } else { &SUED }, x, z, 260.0, false)
}

/// (a region) its own river begins where the map's square ends or a little farther out: between the two the map's river goes on
pub fn zwischen(x: f64, z: f64) -> bool {
    z.abs() < 2100.0 && z.abs() > HALB - 1.0 && linie(if z < 0.0 { &NORD } else { &SUED }, x, z, 4.0, false).is_some_and(|u| u.d < 0.0)
}

/// the land out there with the river's valley in it, `h`: without
pub fn tal(x: f64, z: f64, h: f64) -> f64 {
    let Some(u) = draussen(x, z) else { return h };
    let y = SPIEGEL - 2.5 * stufe(0.0, -10.0, u.d) + 1.2 * stufe(0.0, 8.0, u.d);
    misch(h, y, stufe(250.0, 45.0, u.d) * stufe(1500.0, 1690.0, z.abs()))
}

/// the nearest edge of one line of points, not farther than `weit`
fn linie(p: &[[f64; 3]], x: f64, z: f64, weit: f64, bach: bool) -> Option<Ufer> {
    let mut best: Option<Ufer> = None;
    let r = weit + 45.0;
    for w in p.windows(2) {
        let (a, b) = (w[0], w[1]);
        if max(a[1], b[1]) < z - r || min(a[1], b[1]) > z + r {
            continue;
        }
        let e = [b[0] - a[0], b[1] - a[1]];
        let l2 = max(e[0] * e[0] + e[1] * e[1], 1e-9);
        let t = clamp(((x - a[0]) * e[0] + (z - a[1]) * e[1]) / l2, 0.0, 1.0);
        let (u, v) = (x - a[0] - e[0] * t, z - a[1] - e[1] * t);
        let breite = a[2] + (b[2] - a[2]) * t;
        let d = sqrt(u * u + v * v) - 0.5 * breite;
        if d < weit && best.is_none_or(|q| d < q.d) {
            let l = sqrt(l2);
            best = Some(Ufer { d, breite, hin: [e[0] / l, e[1] / l], bach });
        }
    }
    best
}

/// the river's nearest edge, the ditch's, not farther than `weit`
fn beide(x: f64, z: f64, weit: f64) -> (Option<Ufer>, Option<Ufer>) {
    if x < 640.0 {
        return (None, None);
    }
    let am_bach = x < 1010.0 + weit && z > 550.0 - weit && z < 985.0 + weit;
    (linie(&FLUSS, x, z, weit, false), if am_bach { linie(&BACH, x, z, weit, true) } else { None })
}

/// the nearest water's edge (the pool on the driving ground is not one), not farther than `weit`
pub fn ufer(x: f64, z: f64, weit: f64) -> Option<Ufer> {
    match beide(x, z, weit) {
        (Some(a), Some(b)) => Some(if b.d < a.d { b } else { a }),
        (a, b) => a.or(b),
    }
}

/// water can stand there
pub fn nass(x: f64, z: f64) -> bool {
    ufer(x, z, RAND).is_some()
}

/// so far beyond the drawn edge the level still counts: the natural bank goes in and out by a few metres
const RAND: f64 = 7.0;

/// how fast the water goes there (m/s): the river 1 m/s where it is narrow, slower where it is wide, slower at the edge, faster over the
/// ford; the ditch hardly at all
pub fn stroemung(x: f64, z: f64) -> [f64; 2] {
    let (a, b) = beide(x, z, 0.0);
    let v = |u: &Ufer| {
        let k = clamp(-2.0 * u.d / u.breite, 0.0, 1.0);
        let mitte = if u.bach { 4.0 / max(u.breite, 8.0) } else { 26.0 / u.breite };
        mitte * k * (2.0 - k)
    };
    match (a, b) {
        (Some(f), b) => {
            let w = v(&f) * (1.0 + 0.35 * stufe(FURT_LANG + 10.0, FURT_LANG, (z - FURT[1]).abs()));
            // (where the ditch runs into it both)
            let q = b.map_or([0.0; 2], |b| [v(&b) * b.hin[0], v(&b) * b.hin[1]]);
            let k = stufe(0.0, -8.0, f.d);
            [w * f.hin[0] + (1.0 - k) * q[0], w * f.hin[1] + (1.0 - k) * q[1]]
        }
        (None, Some(b)) => [v(&b) * b.hin[0], v(&b) * b.hin[1]],
        _ => [0.0; 2],
    }
}

// ---- what men built at the water

/// a crossing of the ditch: how wide its gap is from edge to edge, its middle; true: one drives over it along x, else along z
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Uebergang {
    pub weite: f64,
    pub x: f64,
    pub z: f64,
    pub quer: bool,
}

/// one after the other down the ditch.  (The edges lie on whole metres: the ground's grid makes the walls there)
pub const UEBERGAENGE: [Uebergang; 6] = [
    Uebergang { weite: 8.0, x: 740.0, z: 590.0, quer: true },
    Uebergang { weite: 12.0, x: 748.0, z: 660.0, quer: true },
    Uebergang { weite: 16.0, x: 757.0, z: 735.0, quer: true },
    Uebergang { weite: 21.0, x: 770.5, z: 808.0, quer: true },
    Uebergang { weite: 24.0, x: 848.0, z: 900.0, quer: false },
    Uebergang { weite: 32.0, x: 926.0, z: 930.0, quer: false },
];
/// half the length of a crossing's fortified bank, how far its level place goes back from the edge; the ditch's floor under the level there
pub const WAND: f64 = 8.0;
pub const VORPLATZ: f64 = 22.0;
pub const SOHLE: f64 = 2.2;

impl Uebergang {
    /// a place from its middle: along the way over it, along the ditch
    fn von(&self, x: f64, z: f64) -> (f64, f64) {
        if self.quer { (x - self.x, z - self.z) } else { (z - self.z, x - self.x) }
    }

    /// the place so far along the way over it from its middle, so far to its side
    pub fn ort(&self, lang: f64, seite: f64) -> [f64; 2] {
        if self.quer { [self.x + lang, self.z + seite] } else { [self.x + seite, self.z + lang] }
    }
}

/// the paved place on the west bank: its middle, its half sides
pub const PLATZ: [f64; 4] = [845.0, 610.0, 45.0, 115.0];
/// the level ground between the heliport's rise and the river, on which the ditch, its crossings and the paved place lie
const TERRASSE: [f64; 4] = [806.0, 700.0, 88.0, 190.0];

/// a ramp into the water: where it begins [x, z], which way it goes down (+1: to the east)
pub const RAMPEN: [([f64; 2], f64); 5] = [([890.0, 535.0], 1.0), ([890.0, 610.0], 1.0), ([890.0, 690.0], 1.0), ([1003.0, 575.0], -1.0), ([1003.0, 690.0], -1.0)];
/// half its width, its fall for a metre, how far down it is paved (m under the level)
pub const RAMPE_B: f64 = 6.0;
pub const RAMPE_FALL: f64 = 0.12;
pub const RAMPE_TIEF: f64 = 1.8;

/// the ford: its middle, half its length along the river, how deep
pub const FURT: [f64; 2] = [1122.0, -232.0];
const FURT_LANG: f64 = 8.0;
pub const FURT_TIEFE: f64 = 1.0;

/// the deepest place, off the paved place's third ramp: its middle, how far it reaches, how deep
pub const TIEF: [f64; 3] = [950.0, 742.0, 26.0];
pub const TIEF_TIEFE: f64 = 5.5;

/// the bridge that always stands: its middle, half its length from dam to dam (along x), its roadway
pub const BRUECKE: [f64; 3] = [1070.0, 60.0, 22.0];
pub const BRUECKE_Y: f64 = SPIEGEL + 2.6;
/// its two rows of piers in the river (x, z), each as long as the roadway is wide
pub const PFEILER: [[f64; 2]; 2] = [[1063.0, 60.0], [1077.0, 60.0]];

/// the roads of concrete: from the heliport over the ditch (a dam with pipes) to the paved place and on to the training area's road; to the bridge
pub const STRASSEN: [&[[f64; 2]]; 3] = [
    &[[636.0, 752.0], [662.0, 751.0], [688.0, 742.0], [708.0, 718.0], [726.0, 700.0], [740.0, 697.0], [764.0, 697.0], [782.0, 692.0], [802.0, 686.0]],
    &[[846.0, 495.0], [840.0, 470.0], [812.0, 430.0], [776.0, 400.0], [740.0, 380.0]],
    &[[850.0, 60.0], [900.0, 50.0], [960.0, 54.0], [1010.0, 60.0], [1048.0, 60.0]],
];
/// the sandy ways: over the ford, along the east bank from the ford past the bridge to the landing places; along the ditch's crossings
pub const WEGE: [&[[f64; 2]]; 5] = [
    &[[1050.0, -240.0], [1080.0, -234.0], [1104.0, -232.0], [1140.0, -232.0], [1166.0, -226.0], [1176.0, -180.0], [1166.0, -60.0], [1136.0, 40.0], [1112.0, 60.0], [1092.0, 60.0]],
    &[[1112.0, 60.0], [1110.0, 130.0], [1080.0, 250.0], [1040.0, 380.0], [1020.0, 480.0], [1012.0, 575.0], [1012.0, 690.0]],
    &[[712.0, 590.0], [711.0, 640.0], [711.0, 690.0], [708.0, 718.0], [714.0, 760.0], [728.0, 808.0], [752.0, 880.0], [790.0, 926.0], [848.0, 936.0], [926.0, 966.0]],
    &[[820.0, 724.0], [806.0, 766.0], [808.0, 810.0], [824.0, 850.0], [848.0, 868.0], [900.0, 880.0], [926.0, 892.0]],
    &[[764.0, 590.0], [782.0, 640.0], [784.0, 690.0], [790.0, 740.0], [806.0, 766.0]],
];

fn kasten(q: [f64; 4], x: f64, z: f64) -> f64 {
    let (a, b) = (max((x - q[0]).abs() - q[2], 0.0), max((z - q[1]).abs() - q[3], 0.0));
    sqrt(a * a + b * b)
}

fn misch(a: f64, b: f64, k: f64) -> f64 {
    a + (b - a) * k
}

/// a ramp's frame: how far down it from its beginning, how far to its side
fn auf_rampe(r: &([f64; 2], f64), x: f64, z: f64) -> (f64, f64) {
    ((x - r.0[0]) * r.1, (z - r.0[1]).abs())
}

/// how long a ramp is paved
pub const RAMPE_L: f64 = (UFER_Y - SPIEGEL + RAMPE_TIEF) / RAMPE_FALL;

/// 0 beside what men built .. 1 where the bank is as the river made it
pub fn natur(x: f64, z: f64) -> f64 {
    let mut n = stufe(2.0, 16.0, kasten(PLATZ, x, z)) * stufe(0.0, 9.0, kasten([DAMM[0], DAMM[1], 20.0, 13.0], x, z)) * stufe(14.0, 30.0, (z - FURT[1]).abs()) * stufe(14.0, 30.0, (z - BRUECKE[1]).abs());
    for u in &UEBERGAENGE {
        let (l, s) = u.von(x, z);
        n *= stufe(0.0, 9.0, max(s.abs() - WAND, l.abs() - 0.5 * u.weite - VORPLATZ));
    }
    for r in &RAMPEN {
        let (l, s) = auf_rampe(r, x, z);
        n *= stufe(0.0, 9.0, max(s - RAMPE_B, max(-l, l - RAMPE_L - 6.0)));
    }
    n
}

/// how deep the bed lies `e` metres in from the edge, `t` in its middle, `l` long is the way down to it
fn bett(e: f64, t: f64, l: f64) -> f64 {
    let u = clamp(e / l, 0.0, 1.0);
    t * (0.45 * u + 0.55 * u * u * (3.0 - 2.0 * u))
}

/// the ground there: `h` is what it would be without the river.  (What lies west of the ditch, the heliport and the fights' ground stay)
pub fn hoehe(x: f64, z: f64, h: f64) -> f64 {
    // (the heliport ends at x = 650, the fights' ground at 680)
    let west = misch(682.0, 652.0, stufe(645.0, 690.0, z));
    if x <= west {
        return h;
    }
    let grenze = stufe(west, west + misch(30.0, 60.0, stufe(645.0, 690.0, z)), x);
    let (f, b) = beide(x, z, 300.0);
    if f.is_none() && b.is_none() {
        return h;
    }
    let mut y = h;
    // ---- the valley: a flat floor a little over the level, its sides rise gently; low land is raised to it
    let wild = natur(x, z);
    let wackel = wild * (6.0 * (rausch(x, z, 58.0, 60) - 0.5) + 3.6 * (rausch(x, z, 21.0, 61) - 0.5) + 1.6 * (rausch(x, z, 7.0, 62) - 0.5));
    let df = f.map_or(1.0e9, |u| u.d + wackel);
    let db = b.map_or(1.0e9, |u| u.d + 0.4 * wackel);
    let d = min(df, db);
    let breit = misch(5.0, 13.0, rausch(x, z, 70.0, 63));
    let aue = {
        let v = clamp(d / breit, 0.0, 1.0);
        let rand = 1.2 * (0.5 * v + 0.5 * v * v * (3.0 - 2.0 * v));
        SPIEGEL + rand + 0.9 * stufe(10.0, 70.0, d) + wild * 0.7 * (rausch(x, z, 26.0, 64) - 0.5) * stufe(3.0, 18.0, d)
    };
    let k = if y > aue { 1.0 - (1.0 - stufe(150.0, 14.0, df)) * (1.0 - stufe(64.0, 8.0, db)) } else { 1.0 - (1.0 - stufe(300.0, 60.0, df)) * (1.0 - stufe(64.0, 8.0, db)) };
    y = misch(y, aue, k * grenze);
    // ---- the level ground between the ditch and the river
    let t = kasten(TERRASSE, x, z);
    if t < 60.0 && d > 0.0 {
        y = misch(y, UFER_Y + 0.5 * (rausch(x, z, 32.0, 65) - 0.5) * wild, stufe(60.0, 4.0, t) * grenze * stufe(0.0, breit, d));
    }
    // ---- the gully above the ditch
    if z < 560.0 && x < 760.0 && z > 470.0 {
        let mut best = f64::INFINITY;
        for w in RINNE.windows(2) {
            let e = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
            let t = clamp(((x - w[0][0]) * e[0] + (z - w[0][1]) * e[1]) / (e[0] * e[0] + e[1] * e[1]), 0.0, 1.0);
            let (u, v) = (x - w[0][0] - e[0] * t, z - w[0][1] - e[1] * t);
            best = min(best, u * u + v * v);
        }
        y -= min(1.4 * stufe(5.5, 0.8, sqrt(best)) * stufe(486.0, 512.0, z), max(y - SPIEGEL, 0.0));
    }
    // ---- the beds
    if d < 0.0 {
        let u = if df < db { f } else { b };
        let (breite, bach) = u.map_or((8.0, true), |u| (u.breite, u.bach));
        let tief = if bach { misch(0.9, SOHLE, stufe(4.0, 14.0, breite)) } else { misch(2.4, 3.1, stufe(28.0, 70.0, breite)) };
        let rauh = 1.0 + wild * 0.30 * (rausch(x, z, 34.0, 66) - 0.5);
        let mut t = bett(-d, tief * rauh, clamp(0.3 * breite, 2.5, 13.0));
        let (a, c) = (x - TIEF[0], z - TIEF[1]);
        let r = sqrt(a * a + c * c) / TIEF[2];
        if r < 1.0 && !bach {
            t = misch(t, TIEF_TIEFE, stufe(1.0, 0.45, r));
        }
        y = SPIEGEL - t;
    }
    // ---- the ford: nowhere deeper than a metre, a gentle way in and out
    let q = (z - FURT[1]).abs();
    if !(q > FURT_LANG + 9.0 || (x - FURT[0]).abs() > 60.0) {
        let sohle = SPIEGEL - FURT_TIEFE * stufe(4.0, -9.0, d) + 1.1 * stufe(-1.0, 26.0, d);
        y = misch(y, if d < 26.0 { sohle } else { y }, stufe(FURT_LANG + 9.0, FURT_LANG, q) * stufe(44.0, 26.0, d));
    }
    // ---- the road's dam over the ditch
    let (u, v) = ((x - DAMM[0]).abs(), (z - DAMM[1]).abs());
    if u < 24.0 && v < 16.0 {
        // (before the pipes' mouths the ditch keeps its bed: a wall holds the dam there)
        let hang = UFER_Y - max(v - DAMM_B, 0.0) / 1.6 - max(u - 18.0, 0.0);
        if !(u < ROHR_B && v > ROHR_Z - 0.5) {
            y = max(y, hang);
        }
    }
    // ---- the bridge's dams
    let (u, v) = ((x - BRUECKE[0]).abs(), (z - BRUECKE[1]).abs());
    if u < 110.0 && v < 18.0 && u > BRUECKE[2] - 3.0 {
        y = misch(y, BRUECKE_Y, stufe(16.0, 5.5, v) * stufe(105.0, 52.0, u) * clamp((u - BRUECKE[2] + 2.5) / 2.5, 0.0, 1.0));
    }
    // ---- the paved place
    let p = kasten(PLATZ, x, z);
    if p < 12.0 {
        y = misch(y, UFER_Y, stufe(12.0, 1.0, p));
    }
    // ---- the crossings: walls of concrete from the edge down to the floor, a level place before each
    for q in &UEBERGAENGE {
        let (l, s) = q.von(x, z);
        let (l, s, halb) = (l.abs(), s.abs(), 0.5 * q.weite);
        if s > WAND + 8.0 || l > halb + VORPLATZ + 14.0 {
            continue;
        }
        // (the ground's grid falls within the metre behind the edge: there the wall of concrete stands, `mauer`)
        let soll = if l < halb + 1.0 - 1e-6 { SPIEGEL - SOHLE } else { UFER_Y };
        // (beside it the bed keeps its own way down)
        y = misch(y, soll, stufe(WAND + 8.0, WAND, s) * stufe(halb + VORPLATZ + 14.0, halb + VORPLATZ, l));
    }
    // ---- the ramps
    for r in &RAMPEN {
        let (l, s) = auf_rampe(r, x, z);
        if s > RAMPE_B + 7.0 || l < -14.0 || l > RAMPE_L + 14.0 {
            continue;
        }
        // (where the bank reaches farther out than the ramp, a channel as deep as its end leads on to the river's bed)
        let soll = max(UFER_Y - RAMPE_FALL * max(l, 0.0), min(y, SPIEGEL - RAMPE_TIEF));
        y = misch(y, soll, stufe(RAMPE_B + 7.0, RAMPE_B + 0.5, s) * stufe(-14.0, -3.0, l) * stufe(RAMPE_L + 14.0, RAMPE_L + 6.0, l));
    }
    y
}

/// nothing stands or grows there: the water, its banks, the level ground at the ditch
pub fn frei(x: f64, z: f64) -> bool {
    x > 660.0 && (kasten(TERRASSE, x, z) < 4.0 || kasten(PLATZ, x, z) < 12.0 || ufer(x, z, 6.0).is_some() || am_uebergang(x, z, 2.0))
}

/// on the level place before a crossing or so near it (m)
fn am_uebergang(x: f64, z: f64, rand: f64) -> bool {
    UEBERGAENGE.iter().any(|u| {
        let (l, s) = u.von(x, z);
        s.abs() <= WAND + rand && l.abs() <= 0.5 * u.weite + VORPLATZ + rand
    })
}

/// how much of the wood is left there: 0 none .. 1 as it was
pub fn wald(x: f64, z: f64) -> f64 {
    if x < 660.0 {
        return 1.0;
    }
    let mut w = stufe(3.0, 30.0, kasten(TERRASSE, x, z)) * stufe(8.0, 40.0, kasten(PLATZ, x, z));
    if let Some(u) = ufer(x, z, 40.0) {
        w *= stufe(5.0, 9.0 + 26.0 * rausch(x, z, 48.0, 67), u.d);
    }
    w
}

/// the slabs of concrete [x0, z0, x1, z1]: the paved place, its ramps, the places before the ditch's crossings behind the tops of their walls
pub fn platten() -> Vec<[f64; 4]> {
    let mut v = Vec::from([[PLATZ[0] - PLATZ[2], PLATZ[1] - PLATZ[3], PLATZ[0] + PLATZ[2], PLATZ[1] + PLATZ[3]]]);
    v.extend(RAMPEN.iter().map(|(o, r)| [min(o[0], o[0] + r * RAMPE_L), o[1] - RAMPE_B, max(o[0], o[0] + r * RAMPE_L), o[1] + RAMPE_B]));
    for u in &UEBERGAENGE {
        for r in [-1.0, 1.0] {
            let (a, b) = (u.ort(r * (0.5 * u.weite + MAUER), -WAND), u.ort(r * (0.5 * u.weite + VORPLATZ), WAND));
            v.push([min(a[0], b[0]), min(a[1], b[1]), max(a[0], b[0]), max(a[1], b[1])]);
        }
    }
    v
}

/// concrete lies there
pub fn platte(x: f64, z: f64) -> bool {
    if x < 700.0 {
        return false;
    }
    kasten(PLATZ, x, z) == 0.0
        || UEBERGAENGE.iter().any(|u| {
            let (l, s) = u.von(x, z);
            s.abs() <= WAND && l.abs() >= 0.5 * u.weite && l.abs() <= 0.5 * u.weite + VORPLATZ
        })
        || RAMPEN.iter().any(|r| {
            let (l, s) = auf_rampe(r, x, z);
            s <= RAMPE_B && (0.0..=RAMPE_L).contains(&l)
        })
}

/// what grows at the water: how much of the ground is as it says there, that ground [heather, grass, sand, earth]
pub fn bewuchs(x: f64, z: f64) -> (f64, [f64; 4]) {
    if x < 660.0 {
        return (0.0, [0.0; 4]);
    }
    let korn = rausch(x, z, 9.0, 68);
    let t = stufe(20.0, 2.0, kasten(TERRASSE, x, z));
    let Some(u) = ufer(x, z, 60.0) else { return (t, [0.0, 1.0, 0.0, 0.0]) };
    // (in the water sand, deeper mud; at its edge sand and bare earth in spots, then grass; the wood's floor farther off)
    let d = u.d + 3.0 * (korn - 0.5);
    let k = max(t, stufe(34.0, 12.0, d));
    let bett = stufe(1.5, -1.0, d);
    let strand = stufe(5.0, 1.0, d) * stufe(0.35, 0.65, rausch(x, z, 31.0, 69));
    let schlamm = stufe(-3.0, -9.0, d);
    let sand = max(bett * (1.0 - 0.7 * schlamm), strand);
    let erde = max(bett * 0.7 * schlamm, 0.35 * stufe(7.0, 1.0, d) * korn);
    (k, [0.0, max(1.0 - sand - erde, 0.0), sand, erde])
}

/// the k-th place on the paved bank and the yaw there (0 looks to the north): the first UFER_REIHE at the water's side, for those that
/// swim, their noses to the ramps; behind them those that lay bridges
pub fn uferplatz(k: usize) -> (Vec3, f64) {
    let (reihe, n) = ((k / UFER_REIHE).min(1), k % UFER_REIHE);
    let x = [870.0, 824.0][reihe];
    (Vec3::new(x, UFER_Y, PLATZ[1] - PLATZ[3] + 14.0 + 13.0 * n as f64), -0.5 * core::f64::consts::PI)
}
pub const UFER_REIHE: usize = 16;
/// where a game that begins there puts the player: between the two rows
pub const FUSS: [f64; 2] = [848.0, 642.0];

/// the wall with the pipes' mouths: how far from the dam's middle, half as long
pub const ROHR_Z: f64 = 8.0;
const ROHR_B: f64 = 6.0;

/// how broad a wall's top is
const MAUER: f64 = 1.0;

/// the top of a crossing's wall: concrete, a metre broad, level with the place behind it
pub fn mauer(x: f64, z: f64) -> bool {
    x > 720.0
        && UEBERGAENGE.iter().any(|u| {
            let (l, s) = u.von(x, z);
            let l = l.abs() - 0.5 * u.weite;
            s.abs() <= WAND + 0.6 && (0.0..MAUER).contains(&l)
        })
}

/// what stands there: the model after `munster_`, where (its y NAN: on the ground), turned by so many degrees to the left (its front is +z,
/// to the south)
pub fn bauten() -> Vec<(&'static str, Vec3, f64)> {
    let am_boden = |x: f64, z: f64| Vec3::new(x, f64::NAN, z);
    let mut v = Vec::new();
    // ---- the crossings: their walls, a board with the width for those who come from either side, a gauge in the water
    for (u, schild) in UEBERGAENGE.iter().zip(["flussschild8", "flussschild12", "flussschild16", "flussschild21", "flussschild24", "flussschild32"]) {
        let halb = 0.5 * u.weite;
        for s in [-1.0, 1.0] {
            let grad = if u.quer { -90.0 * s } else { 90.0 + 90.0 * s };
            let [x, z] = u.ort(s * halb, 0.0);
            v.push(("flusswand", Vec3::new(x, UFER_Y, z), grad));
            // (on the right of those who drive towards it)
            let rechts = if u.quer { -s } else { s };
            let [x, z] = u.ort(s * (halb + 9.0), rechts * (WAND + 1.8));
            v.push((schild, am_boden(x, z), if u.quer { 90.0 } else { 0.0 }));
        }
        let [x, z] = u.ort(-halb + 0.4, WAND - 1.2);
        v.push(("flusspegel", Vec3::new(x, SPIEGEL, z), if u.quer { 90.0 } else { 0.0 }));
    }
    // ---- the paved place, its ramps, the deep place, the dam's pipes, the bridge
    v.push(("flussufer", am_boden(803.0, 694.5), 90.0));
    for (o, hin) in RAMPEN {
        v.push(("flussrampe", am_boden(o[0] - 1.5 * hin, o[1] + RAMPE_B + 2.0), 90.0));
        v.push(("flusspegel", Vec3::new(o[0] + 18.0 * hin, SPIEGEL, o[1] + RAMPE_B + 1.0), 90.0 * hin));
    }
    v.push(("flusstief", am_boden(TIEF_SCHILD[0], TIEF_SCHILD[1]), 90.0));
    v.push(("flussrohr", Vec3::new(DAMM[0], UFER_Y, DAMM[1]), 0.0));
    v.push(("flussbruecke", Vec3::new(BRUECKE[0], BRUECKE_Y, BRUECKE[1]), 0.0));
    // ---- the ford: poles to both sides of the lane, boards at both banks
    for x in [-13.0, -4.5, 4.5, 13.0] {
        for z in [-FURT_LANG, FURT_LANG] {
            v.push(("flussstange", Vec3::new(FURT[0] + x, SPIEGEL, FURT[1] + z), 0.0));
        }
    }
    for s in [-1.0, 1.0] {
        v.push(("flussfurt", am_boden(FURT[0] + 27.0 * s, FURT[1] - (FURT_LANG + 2.0) * s), 90.0));
    }
    // ---- stones: at the ford's lower side, where they break the current, and here and there along the banks
    for (k, x) in [-11.0, -6.5, -1.0, 3.5, 9.0, 14.0].into_iter().enumerate() {
        v.push((STEINE[k % 3], am_boden(FURT[0] + x, FURT[1] + FURT_LANG + 4.5 + 2.5 * rausch(x, 0.0, 3.0, 72)), 67.0 * k as f64));
    }
    for (n, w) in FLUSS.windows(2).enumerate() {
        for s in [-1.0, 1.0] {
            let wurf = |k: u64| crate::munster::wurf(n as i64, s as i64, 73 + k);
            let t = wurf(0);
            let (e, l) = ([w[1][0] - w[0][0], w[1][1] - w[0][1]], 0.0);
            let l = l + sqrt(e[0] * e[0] + e[1] * e[1]);
            let (mx, mz) = (w[0][0] + e[0] * t, w[0][1] + e[1] * t);
            if wurf(1) < 0.42 || mz.abs() > 1250.0 {
                continue;
            }
            // (from the middle outwards to the edge as the finished ground has it: a foot of water .. just dry)
            let d = 0.5 * w[0][2] + 9.0 * (wurf(2) - 0.5);
            let (x, z) = (mx - s * d * e[1] / l, mz + s * d * e[0] / l);
            let y = hoehe(x, z, UFER_Y);
            if natur(x, z) > 0.97 && y > SPIEGEL - 0.55 && y < SPIEGEL + 0.5 {
                v.push((STEINE[(wurf(3) * 2.999) as usize], am_boden(x, z), 360.0 * wurf(4)));
            }
        }
    }
    v
}
pub const STEINE: [&str; 3] = ["flusssteine1", "flusssteine2", "flusssteine3"];
/// the board that warns of the deep place, on the west bank
const TIEF_SCHILD: [f64; 2] = [906.0, 742.0];
/// it is small: trees and craters keep but this far from it (m)
pub fn klein(art: &str) -> Option<f64> {
    match art {
        "flusswand" | "flussbruecke" | "flussrohr" => None,
        a if a.starts_with("flusssteine") => Some(1.5),
        a if a.starts_with("fluss") => Some(3.0),
        _ => None,
    }
}

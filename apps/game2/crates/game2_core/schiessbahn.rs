// schiessbahn -- (Munster, military round 3) the infantry's range west of the fuel depot: a place for sport shooting at cardboard and plywood.
// Eight lanes under a roof, targets at 25, 50, 100, 200 and 300 m, two that run across; beside it, behind a bank, a lane for the launchers and
// the hand grenades.  One shoots to the south (+z) into a butt of sand before the wood
//
//   the ground   EBEN level with the barracks, banks on both sides and between the two lanes' troughs, the butt; what stands there (bauten;
//                models: content/munster/schiess*.jfs)
//   Bahn         the range in a game: its targets (Ziel: they fold, run, keep their holes), the exercise (Uebung), its results
//                (Ergebnis, Bestwert: the window keeps them in config://schiessbahn.ini)
//   verfolgen    the player's shots over the range, tick by tick: which target each went through first, where, how many rings
//   richtung     what may be fired there: only from the stand, only so that the banks and the butt catch it; launchers and grenades only
//                from their own lane.  A shot that may not leave says why (Schuetze::gesperrt)
//
// A target's own frame as the shooter sees it: u to his right, v up from its foot (m).  Nothing here knows the window.

use alloc::string::String;
use alloc::vec::Vec;

use base::rng::Pcg32;
use game::interact::Usable;
use game::Pose;
use physics::math::{clamp, sincos, sqrt};
use physics::Vec3;

use crate::gefecht::{schwere, Geschoss, Vorfall, Was, ZU_FUSS};
use crate::handwaffen::Handwaffe;
use crate::munster::{rausch, stufe, Gelaende, LAGER_Y};
use crate::schuetze::{patrone, Schuetze};
use crate::spiel::{Modus, Spiel, DT};
use crate::werfer::geschoss;
use crate::wurf::WUERFE;

// ---- the measures

/// the line one fires from (z); the lanes: how many, how wide, the middle of the first (the easternmost: the shooter's left), the others west of it
pub const LINIE: f64 = 745.0;
pub const BAHNEN: usize = 8;
pub const BAHN_B: f64 = 4.0;
pub const BAHN_1: f64 = -304.0;
/// the launchers' lane: its number, its middle
pub const WERFER: usize = BAHNEN;
pub const WERFER_X: f64 = -384.0;
/// the whole area [x0, z0, x1, z1] (the player's map, the crews, the rules); what is level of it
pub const PLATZ: [f64; 4] = [-430.0, 692.0, -285.0, 1082.0];
/// the crests of the banks (x), half a bank's width at its foot and at its top, its height; the butt: its foot, crest and back (z), its height
pub const KRONEN: [f64; 3] = [-293.0, -349.0, -420.0];
pub const WALL_B: [f64; 2] = [7.0, 0.7];
pub const WALL_H: f64 = 5.0;
pub const WALL_Z: f64 = LINIE + 2.5;
pub const FANG: [f64; 3] = [1049.0, 1061.0, 1080.0];
pub const FANG_H: f64 = 9.0;
/// the ground rises to the south by so much from the 50 m on: lying one sees every row over the one before
const STEIGT: f64 = 1.0;
/// the way from the vehicle park past the fuel depot [x, z, x, z], half its width
pub const WEG: [f64; 4] = [-209.0, 739.0, -300.0, 739.5];
pub const WEG_B: f64 = 1.7;

/// where a game begins there: behind the middle lanes [x, z]
pub const START: [f64; 2] = [BAHN_1 - 3.5 * BAHN_B, LINIE - 8.5];

/// the middle of a lane (x)
pub fn mitte(bahn: usize) -> f64 {
    if bahn < BAHNEN { BAHN_1 - BAHN_B * bahn as f64 } else { WERFER_X }
}

/// how far outside the area a point is (0 inside)
pub fn abstand(x: f64, z: f64) -> f64 {
    let (a, b) = ((PLATZ[0] - x).max(x - PLATZ[2]).max(0.0), (PLATZ[1] - z).max(z - PLATZ[3]).max(0.0));
    sqrt(a * a + b * b)
}

pub fn drin(x: f64, z: f64) -> bool {
    x > PLATZ[0] && x < PLATZ[2] && z > PLATZ[1] && z < PLATZ[3]
}

/// how much higher than the barracks the floor of the range is
fn stieg(x: f64, z: f64) -> f64 {
    STEIGT * clamp((z - LINIE - 50.0) / 250.0, 0.0, 1.0) * clamp((KRONEN[0] + 4.0 - x) / 4.0, 0.0, 1.0) * clamp((x - KRONEN[2] + 4.0) / 4.0, 0.0, 1.0)
}

/// the floor without the banks
pub fn sohle(x: f64, z: f64) -> f64 {
    LAGER_Y + stieg(x, z)
}

/// a bank's height over the floor `d` metres from its crest
fn boeschung(d: f64) -> f64 {
    clamp((WALL_B[0] - d.abs()) / (WALL_B[0] - WALL_B[1]), 0.0, 1.0)
}

/// how high the banks and the butt are at a place
fn waelle(x: f64, z: f64) -> f64 {
    let unruhe = 0.5 * (rausch(x, z, 11.0, 61) - 0.5) + 0.3 * (rausch(x, z, 4.0, 62) - 0.5);
    let laengs = clamp((z - WALL_Z) / 7.0, 0.0, 1.0) * clamp((FANG[2] - z) / 10.0, 0.0, 1.0);
    let seite = KRONEN.iter().map(|k| boeschung(x - k)).fold(0.0, f64::max) * laengs * (WALL_H + unruhe);
    let quer = clamp((KRONEN[0] + WALL_B[0] - x) / 8.0, 0.0, 1.0) * clamp((x - KRONEN[2] + WALL_B[0]) / 8.0, 0.0, 1.0);
    let ende = clamp((z - FANG[0]) / (FANG[1] - FANG[0]), 0.0, 1.0).min(clamp((FANG[2] - z) / (FANG[2] - FANG[1] - 2.0), 0.0, 1.0)) * quer * (FANG_H + 1.4 * unruhe);
    // (what a thousand shots have dug into its face)
    let mulde = 0.35 * stufe(FANG[0] + 1.0, FANG[0] + 4.0, z) * stufe(FANG[1] - 1.0, FANG[1] - 5.0, z) * rausch(x, z, 3.0, 63);
    (seite.max(ende) - mulde * quer).max(0.0)
}

/// the land with the range in it: `h` what it would be without
pub fn hoehe(x: f64, z: f64, h: f64) -> f64 {
    // (to the west a long slope down into the hollow: the clearing lane there stays as it is; to the barracks a short one)
    let (a, b) = ((PLATZ[0] - x) / 88.0, (x - PLATZ[2]) / 18.0);
    let (c, d) = ((PLATZ[1] - z) / 40.0, (z - PLATZ[3]) / 60.0);
    let (u, v) = (a.max(b).max(0.0), c.max(d).max(0.0));
    let r = u * u + v * v;
    if r >= 1.0 {
        return h;
    }
    h + (sohle(x, z) - h) * stufe(1.0, 0.0, sqrt(r)) + waelle(x, z)
}

/// how bare the ground is: the butt's face, the worn strips along the targets, the way from the vehicle park, the yard behind the stand
pub fn sand(x: f64, z: f64) -> f64 {
    let korn = rausch(x, z, 6.0, 64);
    let am_weg = |q: [f64; 4], b: f64| {
        let t = clamp(((x - q[0]) * (q[2] - q[0]) + (z - q[1]) * (q[3] - q[1])) / ((q[2] - q[0]) * (q[2] - q[0]) + (q[3] - q[1]) * (q[3] - q[1])), 0.0, 1.0);
        let (u, v) = (x - q[0] - (q[2] - q[0]) * t, z - q[1] - (q[3] - q[1]) * t);
        stufe(b + 0.9, b - 0.4, sqrt(u * u + v * v) + 0.5 * (korn - 0.5))
    };
    let mut s: f64 = am_weg(WEG, WEG_B);
    if drin(x, z) {
        // ---- behind the stands
        s = s.max(am_weg([-300.0, 736.0, -336.0, 736.0], 3.2)).max(am_weg([-336.0, 737.0, -378.0, 738.0], 1.5));
        let innen = x < KRONEN[0] - WALL_B[0] + 1.0 && x > KRONEN[2] + WALL_B[0] - 1.0 && (x - KRONEN[1]).abs() > WALL_B[0] - 1.0;
        if innen {
            for w in [0.0, 25.0, 50.0, 100.0, 200.0, 300.0] {
                s = s.max(0.85 * stufe(2.6 + korn, 1.2, (z - LINIE - w - 0.5).abs()));
            }
        }
        // ---- the butt, and what slid down from it
        s = s.max(stufe(FANG[0] - 5.0 - 2.0 * korn, FANG[0] - 1.0, z) * stufe(FANG[1] + 5.0, FANG[1] + 1.0 + 2.0 * korn, z));
        // ---- bare spots on the banks
        if waelle(x, z) > 0.4 {
            s = s.max(0.7 * stufe(0.62, 0.8, rausch(x, z, 13.0, 65)));
        }
    }
    s
}

/// the grass is kept short there (kraut.rs), and none grows under the stands and before their muzzles
pub fn kurz(x: f64, z: f64) -> bool {
    drin(x, z) && z < FANG[0]
}

pub fn kahl(x: f64, z: f64) -> bool {
    z > LINIE - 8.0 && z < LINIE + 6.0 && x > WERFER_X - 9.0 && x < BAHN_1 + BAHN_B
}

/// what stands there: the model's name after `munster_`, x, z, turned to the left (degrees; 0: its front to the south)
pub fn bauten() -> Vec<(&'static str, f64, f64, f64)> {
    const NUMMERN: [&str; BAHNEN] = ["schiessnummer1", "schiessnummer2", "schiessnummer3", "schiessnummer4", "schiessnummer5", "schiessnummer6", "schiessnummer7", "schiessnummer8"];
    let mut v = Vec::new();
    // ---- the stand: a bay for each lane, a wall at each end
    for (k, n) in NUMMERN.into_iter().enumerate() {
        v.push(("schiessstand", mitte(k), LINIE, 0.0));
        v.push((n, mitte(k), LINIE, 0.0));
    }
    v.push(("schiesswand", mitte(0) + 0.5 * BAHN_B, LINIE, 0.0));
    v.push(("schiesswand1", mitte(BAHNEN - 1) - 0.5 * BAHN_B, LINIE, 0.0));
    for [x, z] in MUNITION {
        v.push(("schiessmunition", x, z, 0.0));
    }
    v.push(("schiessaufsicht", -318.0, LINIE - 17.0, 0.0));
    v.push(("schiessfahne", -296.4, LINIE - 1.0, 0.0));
    v.push(("schiesswerfer", WERFER_X, LINIE, 0.0));
    v.push(("schiessfahne", WERFER_X - 12.0, LINIE - 1.0, 0.0));
    // ---- the boards with the distances, to both sides of the lanes, their face to the stand
    let (o, m, w) = (KRONEN[0] - WALL_B[0] - 0.6, KRONEN[1], KRONEN[2] + WALL_B[0] + 0.6);
    for (art, weit) in [("schiesstafel25", 25.0), ("schiesstafel50", 50.0), ("schiesstafel100", 100.0), ("schiesstafel200", 200.0), ("schiesstafel300", 300.0)] {
        v.push((art, o, LINIE + weit, 180.0));
        v.push((art, m + WALL_B[0] + 0.6, LINIE + weit, 180.0));
    }
    for (art, weit) in [("schiesstafel30", 30.0), ("schiesstafel60", 60.0), ("schiesstafel100", 100.0), ("schiesstafel150", 150.0), ("schiesstafel200", 200.0), ("schiesstafel300", 300.0)] {
        v.push((art, m - WALL_B[0] - 0.6, LINIE + weit, 180.0));
        v.push((art, w, LINIE + weit, 180.0));
    }
    // ---- behind the launchers' boards: blocks of concrete, two burnt out lorries
    for (k, &(dx, weit)) in WERFERZIELE.iter().enumerate() {
        let (x, z) = (WERFER_X + dx, LINIE + weit);
        match k {
            0 => {}
            3 | 5 => v.push(("schiesswrack", x, z + 3.0, if k == 3 { 90.0 } else { -75.0 })),
            _ => v.push(("schiessklotz", x, z + 1.9, 180.0)),
        }
    }
    // ---- the lamps: the yard, along the lanes to the last row (their arms over the lanes)
    for x in [-306.0, -333.0, -372.0] {
        v.push(("lampe", x, LINIE - 25.0, 0.0));
    }
    for weit in [27.0, 102.0, 202.0, 290.0] {
        v.push(("lampe", o + 0.4, LINIE + weit, -90.0));
        v.push(("lampe", m + WALL_B[0] + 0.2, LINIE + weit, 90.0));
        v.push(("lampe", w - 0.4, LINIE + weit, 90.0));
    }
    v
}

/// where ammunition lies: behind the lanes, at the launchers' stand [x, z]
pub const MUNITION: [[f64; 2]; 3] = [[-310.0, LINIE - 5.9], [-326.0, LINIE - 5.9], [WERFER_X + 5.4, LINIE - 4.6]];

/// in a bay's frame (its middle on the line, z to the targets): the screen's middle, how it is turned about y and tilted back (rad), half the
/// width and height of its picture; the button for new targets.  The launchers' stand has both elsewhere
pub const SCHIRM: [f64; 3] = [-1.45, 1.30, 1.10];
pub const SCHIRM_DREH: [f64; 2] = [2.51, 0.21];
pub const BILD: [f64; 2] = [0.25, 0.30];
pub const KNOPF: [f64; 3] = [1.90, 1.22, 0.55];
pub const SCHIRM_W: [f64; 3] = [-1.60, 1.42, 0.55];
pub const KNOPF_W: [f64; 3] = [-2.35, 1.10, 0.62];

/// the screen of a lane in the world: its middle, its turn and tilt
pub fn schirm(bahn: usize) -> Vec3 {
    let p = if bahn == WERFER { SCHIRM_W } else { SCHIRM };
    Vec3::new(mitte(bahn) + p[0], LAGER_Y + p[1], LINIE + p[2])
}

fn knopf(bahn: usize) -> Vec3 {
    let p = if bahn == WERFER { KNOPF_W } else { KNOPF };
    Vec3::new(mitte(bahn) + p[0], LAGER_Y + p[1], LINIE + p[2])
}

/// the lane one stands at (z about the line, under its part of the roof), the launchers' (WERFER)
pub fn stand_bei(x: f64, z: f64) -> Option<usize> {
    if (z - LINIE + 1.2).abs() < 2.6 && (x - WERFER_X).abs() < 7.8 {
        return Some(WERFER);
    }
    if !(LINIE - 3.4..LINIE + 1.4).contains(&z) {
        return None;
    }
    let k = (BAHN_1 + 0.5 * BAHN_B - x) / BAHN_B;
    (k >= 0.0 && k < BAHNEN as f64).then_some(k as usize)
}

// ---- the targets

/// the kinds: the ring target for 25 m, the larger one for 50 m, the plain outline for 100 m, the larger one beyond and for the runners, the
/// launchers' board
pub const RING_25: u8 = 0;
pub const RING_50: u8 = 1;
pub const KLEIN: u8 = 2;
pub const GROSS: u8 = 3;
pub const TAFEL: u8 = 4;
/// for each kind: half its width, its lower and upper edge over the foot, the outermost ring's radius (0: no rings; ten of the same width,
/// their middle in the middle of the board).  The models' measures (content/munster/schiessscheibe.jfs)
pub const MASSE: [[f64; 4]; 5] = [[0.30, 1.05, 1.65, 0.25], [0.55, 0.80, 1.90, 0.50], [0.25, 0.50, 1.50, 0.0], [0.30, 0.50, 2.10, 0.0], [1.00, 0.40, 1.90, 0.0]];

/// the outline's half width `v` metres over the foot (None: beside it): shoulders, a round top; no more than an outline
pub fn umriss(art: u8, v: f64) -> Option<f64> {
    let [b, unten, oben, _] = MASSE[art as usize];
    if !(v >= unten && v <= oben) {
        return None;
    }
    if art != KLEIN && art != GROSS {
        return Some(b);
    }
    // (the round top as wide as the shoulders' half, the shoulders falling to it)
    let r = 0.52 * b;
    let kopf = oben - r;
    let schulter = oben - 2.0 * r - 0.30 * b;
    Some(if v <= schulter {
        b
    } else {
        let rund = if (v - kopf).abs() < r { sqrt(r * r - (v - kopf) * (v - kopf)) } else { 0.0 };
        (b - (v - schulter) / (0.62 * b) * 0.55 * b).max(0.0).max(rund).max(if v < kopf { 0.42 * b } else { 0.0 })
    })
}

/// what a hole at (u, v) is worth: None beside the target, 0 on the board outside its rings, 10 on an outline
pub fn ringe(art: u8, u: f64, v: f64) -> Option<u8> {
    let b = umriss(art, v)?;
    if u.abs() > b {
        return None;
    }
    let [_, unten, oben, r] = MASSE[art as usize];
    if r == 0.0 {
        return Some(10);
    }
    let y = v - 0.5 * (unten + oben);
    let d = sqrt(u * u + y * y);
    Some(if d >= r { 0 } else { 10 - (10.0 * d / r) as u8 })
}

/// a hole in a target
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loch {
    pub u: f32,
    pub v: f32,
    pub ringe: u8,
}

/// so many holes a target keeps
pub const LOECHER: usize = 60;

#[derive(Clone, Debug, PartialEq)]
pub struct Ziel {
    pub art: u8,
    /// whose it is (WERFER the launchers'; None: the runners, everybody's)
    pub bahn: Option<usize>,
    /// how far from the line
    pub weit: f64,
    pub ort: Vec3,
    /// 0 up .. 1 flat on the ground; it is wanted up
    pub klappt: f64,
    pub steht: bool,
    /// seconds until it comes up again by itself
    uhr: f64,
    /// a runner: from where to where (x), how fast; which way, how long it still waits at the end
    pub fahrt: Option<[f64; 3]>,
    hin: f64,
    pub loecher: Vec<Loch>,
}

/// the launchers' boards: beside the lane's middle, how far (the first for hand grenades: nothing stands behind it)
pub const WERFERZIELE: [(f64, f64); 6] = [(-3.0, 30.0), (9.0, 60.0), (-9.0, 100.0), (6.0, 150.0), (-12.0, 200.0), (3.0, 300.0)];
/// the axle a board folds about lies so high over the ground; a runner's, on its rails
pub const WELLE: [f64; 2] = [0.12, 0.27];
/// the runners: how far, how fast (m/s), from where to where they go
pub const LAEUFER: [(f64, f64); 2] = [(75.0, 1.8), (150.0, 3.0)];
pub const LAUF: [f64; 2] = [-339.0, -303.0];

/// all targets as they stand in a new game
pub fn ziele(g: &Gelaende) -> Vec<Ziel> {
    let mut out = Vec::new();
    let mut dazu = |art: u8, bahn: Option<usize>, x: f64, weit: f64, fahrt: Option<[f64; 3]>| {
        out.push(Ziel { art, bahn, weit, ort: g.ort(x, LINIE + weit) + Vec3::new(0.0, WELLE[usize::from(fahrt.is_some())], 0.0), klappt: 0.0, steht: true, uhr: 0.0, fahrt, hin: 1.0, loecher: Vec::new() });
    };
    for k in 0..BAHNEN {
        // (one beside the other as one sees them from the lane's middle)
        for (art, dx, weit) in [(RING_25, 1.4, 25.0), (RING_50, -1.4, 50.0), (KLEIN, 0.95, 100.0), (GROSS, -0.95, 200.0), (GROSS, 0.0, 300.0)] {
            dazu(art, Some(k), mitte(k) + dx, weit, None);
        }
    }
    for (dx, weit) in WERFERZIELE {
        dazu(TAFEL, Some(WERFER), WERFER_X + dx, weit, None);
    }
    for (weit, tempo) in LAEUFER {
        dazu(GROSS, None, LAUF[0], weit, Some([LAUF[0], LAUF[1], tempo]));
    }
    out
}

impl Ziel {
    /// where the segment goes through its board [u, v]
    fn durch(&self, a: Vec3, b: Vec3) -> Option<[f64; 2]> {
        let dz = b.z - a.z;
        if dz.abs() < 1e-9 {
            return None;
        }
        let t = (self.ort.z - a.z) / dz;
        // (each end belongs to one segment alone)
        if !(t > 0.0 && t <= 1.0) {
            return None;
        }
        let p = a + (b - a) * t;
        Some([self.ort.x - p.x, p.y - self.ort.y])
    }

    pub fn oben(&self) -> bool {
        self.steht && self.klappt < 0.3
    }
}

// ---- the exercise

/// what a weapon shoots at in the exercise
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Klasse {
    /// pistols, shotguns
    Kurz,
    Maschinenpistole,
    Gewehr,
    Zielfernrohr,
    Werfer,
}

pub fn klasse(w: &Handwaffe) -> Klasse {
    match patrone(w) {
        None => Klasse::Werfer,
        Some((_, _, weit)) if weit < 50.0 => Klasse::Kurz,
        Some((_, _, weit)) if weit < 200.0 => Klasse::Maschinenpistole,
        _ if w.visiere.iter().any(|v| v.vergroesserung >= 5.0) => Klasse::Zielfernrohr,
        _ => Klasse::Gewehr,
    }
}

impl Klasse {
    /// the distances of the targets that come up (a runner: LAEUFER's), in no order yet
    pub fn folge(self) -> &'static [f64] {
        match self {
            Klasse::Kurz => &[25.0, 25.0, 25.0, 25.0, 25.0, 25.0, 50.0, 50.0, 50.0, 50.0],
            Klasse::Maschinenpistole => &[25.0, 25.0, 25.0, 50.0, 50.0, 50.0, 75.0, 100.0, 100.0, 100.0],
            Klasse::Gewehr => &[50.0, 50.0, 100.0, 100.0, 100.0, 75.0, 150.0, 200.0, 200.0, 300.0],
            Klasse::Zielfernrohr => &[100.0, 100.0, 150.0, 150.0, 200.0, 200.0, 200.0, 300.0, 300.0, 300.0],
            Klasse::Werfer => &[60.0, 100.0, 150.0, 200.0],
        }
    }
}

/// how long a target stays up (s)
pub fn zeit(art: u8, weit: f64) -> f64 {
    if art == TAFEL { 30.0 } else { 4.5 + 0.025 * weit }
}

/// before the first target, between two (s)
pub const VORLAUF: f64 = 4.0;
pub const PAUSE: f64 = 1.8;

/// an exercise under way
#[derive(Clone, Debug, PartialEq)]
pub struct Uebung {
    pub bahn: usize,
    /// the weapon: its number in Schuetze::waffen, its file
    pub waffe: usize,
    pub datei: &'static str,
    /// the targets one after the other (numbers in Bahn::ziele), which is up or comes next
    pub folge: Vec<usize>,
    pub nr: usize,
    /// seconds until it comes up; since it did (None: it is not up)
    pub pause: f64,
    pub oben: Option<f64>,
    /// the best hole of this tick in it
    treffer_jetzt: Option<u8>,
    pub treffer: u32,
    pub ringe: u32,
    /// how long the targets stood, all together (s); the shots fired
    pub zeit: f64,
    pub schuesse: u32,
    pub einzeln: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ergebnis {
    pub bahn: usize,
    pub datei: &'static str,
    pub treffer: u32,
    pub von: u32,
    pub ringe: u32,
    pub zeit: f64,
    pub schuesse: u32,
    /// better than every one before with this weapon
    pub bestwert: bool,
    pub takt: u64,
}

/// the best exercise with a weapon
#[derive(Clone, Debug, PartialEq)]
pub struct Bestwert {
    pub datei: String,
    pub ringe: u32,
    pub treffer: u32,
    pub zeit: f64,
}

/// more rings, or as many in less time
fn besser(ringe: u32, zeit: f64, als: &Bestwert) -> bool {
    ringe > als.ringe || ringe == als.ringe && zeit < als.zeit - 1e-9
}

/// a hit for the display
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letzter {
    pub takt: u64,
    pub ziel: usize,
    pub ringe: u8,
}

/// what was shot at a lane since its targets were new
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Zaehler {
    pub schuesse: u32,
    pub treffer: u32,
    pub ringe: u32,
}

/// a shot of the player on its way: its number, where it is, how fast
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spur {
    nr: u32,
    ort: Vec3,
    v: Vec3,
    /// it has gone through a target: what stands behind that one is no matter any more (beside a lane's targets the next lane's show)
    durch: bool,
}

/// the range in a game
pub struct Bahn {
    pub ziele: Vec<Ziel>,
    pub uebung: Option<Uebung>,
    pub ergebnis: Option<Ergebnis>,
    pub bestwerte: Vec<Bestwert>,
    /// a best value is new: the window writes them down
    pub merken: bool,
    /// the lane the player stands at, the target each lane's screen shows (the one hit last)
    pub hier: Option<usize>,
    pub gezeigt: [Option<usize>; BAHNEN + 1],
    pub zaehler: [Zaehler; BAHNEN + 1],
    pub letzter: Option<Letzter>,
    spuren: Vec<Spur>,
    /// the exercises begun (the dice of their order), the shots of the player counted so far
    begonnen: u32,
    gezaehlt: Option<u32>,
}

/// a message to the player and its values
type Wort = (&'static str, Vec<String>);

impl Bahn {
    pub fn neu(g: &Gelaende) -> Bahn {
        Bahn { ziele: ziele(g), uebung: None, ergebnis: None, bestwerte: Vec::new(), merken: false, hier: None, gezeigt: [None; BAHNEN + 1], zaehler: [Zaehler::default(); BAHNEN + 1], letzter: None, spuren: Vec::new(), begonnen: 0, gezaehlt: None }
    }

    /// the target the screen of a lane shows: the exercise's, else the one hit last, else the nearest
    pub fn auf_dem_schirm(&self, bahn: usize) -> Option<usize> {
        let u = self.uebung.as_ref().filter(|u| u.bahn == bahn).and_then(|u| u.folge.get(if u.oben.is_some() || u.nr == 0 { u.nr } else { u.nr - 1 }).copied());
        u.or(self.gezeigt[bahn]).or_else(|| self.ziele.iter().position(|z| z.bahn == Some(bahn)))
    }

    /// the middle of the target at that distance the player's lane has (a script's eye is put on it)
    pub fn visierpunkt(&self, weit: f64) -> Option<Vec3> {
        let z = self.ziele.iter().find(|z| z.weit == weit && z.bahn.is_none_or(|b| Some(b) == self.hier))?;
        let [_, unten, oben, _] = MASSE[z.art as usize];
        Some(z.ort + Vec3::new(0.0, 0.5 * (unten + oben), 0.0))
    }

    /// new targets for a lane: no holes, all up, the count at nothing
    pub fn neue_scheiben(&mut self, bahn: usize) {
        for z in self.ziele.iter_mut().filter(|z| z.bahn.is_none_or(|b| b == bahn)) {
            z.loecher.clear();
            (z.steht, z.uhr) = (true, 0.0);
        }
        self.zaehler[bahn] = Zaehler::default();
        self.gezeigt[bahn] = None;
        self.letzter = None;
    }

    /// the exercise begins at a lane with a weapon
    pub fn beginnen(&mut self, bahn: usize, waffe: usize, w: &Handwaffe) {
        self.begonnen += 1;
        self.neue_scheiben(bahn);
        self.ergebnis = None;
        let mut folge: Vec<usize> = klasse(w).folge().iter().filter_map(|&weit| self.ziele.iter().position(|z| z.weit == weit && z.bahn.is_none_or(|b| b == bahn))).collect();
        // (shuffled: nobody knows which comes; the same one not twice in a row where it can be helped)
        let mut wurf = Pcg32::derive(0x7363_6869_6573, self.begonnen as u64);
        for i in (1..folge.len()).rev() {
            folge.swap(i, (wurf.f64() * (i + 1) as f64) as usize);
        }
        for i in 1..folge.len() {
            if folge[i] == folge[i - 1] {
                if let Some(k) = (i + 1..folge.len()).find(|&k| folge[k] != folge[i]) {
                    folge.swap(i, k);
                }
            }
        }
        for z in self.ziele.iter_mut().filter(|z| z.bahn.is_none_or(|b| b == bahn)) {
            (z.steht, z.uhr) = (false, f64::INFINITY);
        }
        self.uebung = Some(Uebung { bahn, waffe, datei: w.datei, folge, nr: 0, pause: VORLAUF, oben: None, treffer_jetzt: None, treffer: 0, ringe: 0, zeit: 0.0, schuesse: 0, einzeln: Vec::new() });
    }

    /// it ends before its time: nothing is counted
    pub fn abbrechen(&mut self) {
        if let Some(u) = self.uebung.take() {
            self.alle_auf(u.bahn);
        }
    }

    fn alle_auf(&mut self, bahn: usize) {
        for z in self.ziele.iter_mut().filter(|z| z.bahn.is_none_or(|b| b == bahn)) {
            (z.steht, z.uhr) = (true, 0.0);
        }
    }

    /// a tick: the targets fold and run, the exercise goes on.  `hier`: the lane the player stands at; `waffe`: the one in his hands (its number);
    /// `schuesse`: what he has fired in all -> what to tell him
    pub fn tick(&mut self, g: &Gelaende, hier: Option<usize>, waffe: Option<usize>, schuesse: u32, takt: u64) -> Option<Wort> {
        self.hier = hier;
        let neu = schuesse.saturating_sub(self.gezaehlt.unwrap_or(schuesse));
        self.gezaehlt = Some(schuesse);
        if let Some(b) = hier {
            self.zaehler[b].schuesse += neu;
        }
        for z in self.ziele.iter_mut() {
            z.klappt += clamp(if z.steht { 0.0 } else { 1.0 } - z.klappt, -1.6 * DT, 2.8 * DT);
            z.uhr -= DT;
            if !z.steht && z.uhr <= 0.0 {
                z.steht = true;
            }
            // ---- a runner: across, a short halt, back (one that lies waits)
            if let Some([a, b, tempo]) = z.fahrt.filter(|_| z.steht) {
                if z.uhr <= 0.0 && z.klappt < 0.05 {
                    z.ort.x += z.hin * tempo * DT;
                    if z.ort.x >= b || z.ort.x <= a {
                        z.ort.x = clamp(z.ort.x, a, b);
                        z.hin = if z.ort.x >= b { -1.0 } else { 1.0 };
                        z.uhr = 2.0;
                    }
                    z.ort.y = g.hoehe(z.ort.x, z.ort.z) + WELLE[1];
                }
            }
        }
        let u = self.uebung.as_mut()?;
        u.schuesse += neu;
        if hier != Some(u.bahn) || waffe != Some(u.waffe) {
            let weg = hier != Some(u.bahn);
            self.abbrechen();
            return Some((if weg { "Übung abgebrochen: den Stand verlassen." } else { "Übung abgebrochen: eine andere Waffe in der Hand." }, Vec::new()));
        }
        let Some(&k) = u.folge.get(u.nr) else {
            return self.fertig(takt);
        };
        let z = &mut self.ziele[k];
        match u.oben {
            None => {
                u.pause -= DT;
                if u.pause <= 0.0 {
                    (z.steht, z.uhr) = (true, 0.0);
                    if let Some([a, b, _]) = z.fahrt {
                        // (from the side the dice say, once across)
                        z.hin = if (self.begonnen + u.nr as u32).is_multiple_of(2) { 1.0 } else { -1.0 };
                        z.ort.x = if z.hin > 0.0 { a } else { b };
                        z.ort.y = g.hoehe(z.ort.x, z.ort.z) + WELLE[1];
                    }
                    (u.oben, u.treffer_jetzt) = (Some(0.0), None);
                }
            }
            Some(t) => {
                let t = t + DT;
                let dauer = z.fahrt.map_or(zeit(z.art, z.weit), |[a, b, tempo]| (b - a) / tempo + 0.6);
                let r = u.treffer_jetzt.take();
                if r.is_some() || t >= dauer {
                    u.treffer += u32::from(r.is_some());
                    u.ringe += u32::from(r.unwrap_or(0));
                    u.einzeln.push(r.unwrap_or(0));
                    u.zeit += t.min(dauer);
                    (z.steht, z.uhr) = (false, f64::INFINITY);
                    (u.nr, u.oben, u.pause) = (u.nr + 1, None, PAUSE);
                } else {
                    u.oben = Some(t);
                }
            }
        }
        None
    }

    fn fertig(&mut self, takt: u64) -> Option<Wort> {
        let u = self.uebung.take()?;
        self.alle_auf(u.bahn);
        let alt = self.bestwerte.iter().position(|b| b.datei == u.datei);
        let bestwert = u.treffer > 0 && alt.is_none_or(|k| besser(u.ringe, u.zeit, &self.bestwerte[k]));
        if bestwert {
            let b = Bestwert { datei: String::from(u.datei), ringe: u.ringe, treffer: u.treffer, zeit: u.zeit };
            match alt {
                Some(k) => self.bestwerte[k] = b,
                None => self.bestwerte.push(b),
            }
            self.merken = true;
        }
        self.ergebnis = Some(Ergebnis { bahn: u.bahn, datei: u.datei, treffer: u.treffer, von: u.folge.len() as u32, ringe: u.ringe, zeit: u.zeit, schuesse: u.schuesse, bestwert, takt });
        Some((if bestwert { "Übung beendet: ein neuer Bestwert." } else { "Übung beendet." }, Vec::new()))
    }

    /// the player's shots in this tick: `fliegen` what flies now, `neu` what happened in this tick -> where boards were hit (for the ear)
    pub fn verfolgen(&mut self, fliegen: &[Geschoss], neu: &[Vorfall], takt: u64) -> Vec<Vec3> {
        let mut out = Vec::new();
        let alt = core::mem::take(&mut self.spuren);
        for x in fliegen.iter().filter(|x| x.von == ZU_FUSS) {
            let (a, durch) = alt.iter().find(|s| s.nr == x.nr).map_or((x.ort - x.v * DT, false), |s| (s.ort, s.durch));
            let durch = durch || self.strecke(a, x.ort, takt, &mut out);
            self.spuren.push(Spur { nr: x.nr, ort: x.ort, v: x.v, durch });
        }
        // (what flew in the tick before and flies no more: as far as the place it met)
        for s in alt.iter().filter(|s| !s.durch && !fliegen.iter().any(|x| x.nr == s.nr && x.von == ZU_FUSS)) {
            let weg = s.v * DT;
            let l = weg.length();
            let ende = neu.iter().filter(|v| matches!(v.was, Was::Einschlag | Was::Sprengung)).map(|v| v.ort).filter(|p| {
                let d = *p - s.ort;
                let t = d.dot(weg) / (l * l).max(1e-9);
                (-0.05..=1.1).contains(&t) && (d - weg * t).length() < 0.5
            });
            if let Some(p) = ende.min_by(|a, b| (*a - s.ort).length().total_cmp(&(*b - s.ort).length())) {
                self.strecke(s.ort, p, takt, &mut out);
            }
        }
        // ---- a burst near a launcher's board
        for v in neu.iter().filter(|v| v.was == Was::Sprengung && v.zu_fuss) {
            for k in 0..self.ziele.len() {
                let z = &self.ziele[k];
                if z.art == TAFEL && z.oben() && (v.ort - z.ort - Vec3::new(0.0, 1.0, 0.0)).length() < 0.6 * v.mass + 0.8 {
                    self.getroffen(k, None, 10, takt);
                }
            }
        }
        out
    }

    /// a shot from a to b: the first target between them -> whether there is one
    fn strecke(&mut self, a: Vec3, b: Vec3, takt: u64, out: &mut Vec<Vec3>) -> bool {
        if a.x.min(b.x) > PLATZ[2] || a.x.max(b.x) < PLATZ[0] || a.z.max(b.z) < LINIE || a.z.min(b.z) > PLATZ[3] {
            return false;
        }
        let nah = |z: &Ziel| (z.ort.z - a.z).abs();
        let da = self.ziele.iter().enumerate().filter(|(_, z)| z.oben()).filter_map(|(k, z)| z.durch(a, b).and_then(|[u, v]| ringe(z.art, u, v).map(|r| (k, u, v, r))));
        let Some((k, u, v, r)) = da.min_by(|x, y| nah(&self.ziele[x.0]).total_cmp(&nah(&self.ziele[y.0]))) else { return false };
        let o = self.ziele[k].ort;
        out.push(Vec3::new(o.x - u, o.y + v, o.z));
        self.getroffen(k, Some([u, v]), r, takt);
        true
    }

    fn getroffen(&mut self, k: usize, loch: Option<[f64; 2]>, r: u8, takt: u64) {
        let z = &mut self.ziele[k];
        if let Some([u, v]) = loch {
            if z.loecher.len() >= LOECHER {
                z.loecher.remove(0);
            }
            z.loecher.push(Loch { u: u as f32, v: v as f32, ringe: r });
        }
        let faellt = MASSE[z.art as usize][3] == 0.0;
        if let Some(b) = z.bahn.or(self.hier) {
            self.gezeigt[b] = Some(k);
            self.zaehler[b].treffer += u32::from(r > 0);
            self.zaehler[b].ringe += u32::from(r);
        }
        self.letzter = Some(Letzter { takt, ziel: k, ringe: r });
        match self.uebung.as_mut().filter(|u| u.oben.is_some() && u.folge.get(u.nr) == Some(&k)) {
            // (the exercise lays it down itself; of a shot of buckshot the best ball counts)
            Some(u) => {
                if r > 0 {
                    u.treffer_jetzt = Some(u.treffer_jetzt.map_or(r, |x| x.max(r)));
                }
            }
            None if faellt => (z.steht, z.uhr) = (false, 3.0),
            None => {}
        }
    }
}

// ---- what may be fired there

pub const NUR_AM_STAND: &str = "Auf der Schießbahn wird nur vom Stand aus geschossen.";
pub const NUR_NACH_VORN: &str = "Der Lauf zeigt nicht in die Bahn.";
pub const ZU_WEIT_SEITLICH: &str = "Zu weit zur Seite: Der Schuss ginge über den Wall.";
pub const ZU_HOCH: &str = "Zu hoch: Der Schuss ginge über den Kugelfang.";
pub const WERFER_NEBENAN: &str = "Werfer und Handgranaten nur auf der Werferbahn, rechts hinter dem Wall.";
pub const NUR_WERFER: &str = "Hier nur Werfer und Handgranaten. Gewehre und Pistolen: links auf den Bahnen 1 bis 8.";

/// may a round leave from `ort` with the speed `v` (it falls with `faellt` m/s²) within a cone of `kegel` rad, at the lane?  Wherever in its
/// cone it goes, the banks and the butt must catch it; a bullet may go a little over the butt and over the banks' far ends: behind them is only
/// wood as far as the map goes.  A launcher's round may not
pub fn richtung(bahn: usize, ort: Vec3, v: Vec3, faellt: f64, kegel: f64) -> Result<(), &'static str> {
    let flach = sqrt(v.x * v.x + v.z * v.z);
    if v.z < 0.2 * flach || flach < 1e-6 || v.z <= 0.0 {
        return Err(NUR_NACH_VORN);
    }
    let kugel = bahn != WERFER;
    let (ost, west) = if kugel { (KRONEN[0], KRONEN[1]) } else { (KRONEN[1], KRONEN[2]) };
    let quer = v.cross(Vec3::Y).normalize_or_zero();
    let auf = quer.cross(v);
    let l = v.length();
    // (eight ways round the cone's edge, a little outside it: the circle bulges between them)
    for k in 0..8 {
        let (sn, cs) = sincos(k as f64 * core::f64::consts::FRAC_PI_4);
        let e = (v + quer * (1.09 * kegel * l * cs) + auf * (1.09 * kegel * sn)).normalize_or_zero() * l;
        if e.z <= 0.0 {
            return Err(NUR_NACH_VORN);
        }
        let hoch = |t: f64| ort.y + e.y * t - 0.5 * faellt * t * t;
        let vorn = (FANG[1] - ort.z) / e.z;
        let seite = if e.x.abs() > 1e-9 { (if e.x > 0.0 { ost } else { west } - ort.x) / e.x } else { f64::INFINITY };
        let z = ort.z + e.z * seite;
        // (over a bank before the butt begins; the land's grid rounds its crest off and its near end, so a metre under it)
        if seite < vorn && (z < WALL_Z + 10.0 || !(kugel && z > FANG[0]) && hoch(seite) > sohle(KRONEN[1], z) + WALL_H - 1.0) {
            return Err(ZU_WEIT_SEITLICH);
        }
        if hoch(seite.min(vorn)) > sohle(KRONEN[1], FANG[1]) + FANG_H + if kugel { 20.0 } else { -1.0 } {
            return Err(ZU_HOCH);
        }
    }
    Ok(())
}

/// may a hand grenade be thrown along this view from the launchers' stand: down the lane, no farther to the side than the banks' feet
pub fn wurfrichtung(vorn: Vec3) -> bool {
    vorn.z > 0.5 && vorn.y > -0.5 && vorn.z > 0.75 * sqrt(vorn.x * vorn.x + vorn.z * vorn.z)
}

impl Spiel {
    /// why the weapon in the hands may not fire now on the range (None: it may, or the player is not there); `vorn`: the line of its shot
    pub(crate) fn schiessbahn_sperre(&self, s: &Schuetze, vorn: Vec3) -> Option<&'static str> {
        let p = self.figur.position;
        if self.karte.is_none() || !drin(p.x, p.z) {
            return None;
        }
        let w = s.waffe()?;
        let Some(bahn) = stand_bei(p.x, p.z) else { return Some(NUR_AM_STAND) };
        let rund = geschoss(w);
        match (&rund, bahn == WERFER) {
            (Some(_), false) => return Some(WERFER_NEBENAN),
            (None, true) => return Some(NUR_WERFER),
            _ => {}
        }
        // (as Spiel::schuetze_tick lifts it: a bullet to its zero, a grenade by the leaf sight)
        let hebt = match patrone(w) {
            Some((_, _, zu)) => 9.81 * zu / (2.0 * w.v0 * w.v0),
            None => {
                let (sn, cs) = sincos(s.hebung());
                sn / cs
            }
        };
        let hoch = (Vec3::Y - vorn * vorn.y).normalize_or_zero();
        let v = (vorn + hoch * hebt).normalize_or_zero() * w.v0;
        let faellt = rund.as_ref().map_or(9.81, |r| schwere(&r.waffe));
        richtung(bahn, self.auge(), v, faellt, s.streuung(self.ruhe(), self.tempo()) + w.schrot_streuung).err()
    }

    /// a hand grenade that would leave the hand now stays in it where it may not be thrown on the range
    pub(crate) fn schiessbahn_wurf(&self, s: &mut Schuetze) {
        let p = self.figur.position;
        let Some(k) = s.wirft.filter(|_| self.karte.is_some() && drin(p.x, p.z)) else { return };
        let vorn = game::camera::basis(self.kamera.yaw, self.kamera.pitch).0;
        let warum = match stand_bei(p.x, p.z) {
            Some(WERFER) if wurfrichtung(vorn) => return,
            Some(WERFER) => NUR_NACH_VORN,
            _ => WERFER_NEBENAN,
        };
        s.wirft = None;
        s.granaten[k as usize] += 1;
        s.gesperrt = Some(warum);
    }

    /// (Spiel::munster) what one can use there: the screens (the exercise), the buttons (new targets), the ammunition
    pub(crate) fn schiessbahn_einrichten(&mut self) {
        let kiste = |dinge: &mut game::World, ort: Vec3, halb: [f64; 3], wort: &str, tun: &str, weit: f64| {
            dinge.spawn_with((Pose::at(ort), Usable::boxed(Vec3::ZERO, Vec3::new(halb[0], halb[1], halb[2]), wort, tun).with_reach(weit)));
        };
        for b in 0..=BAHNEN {
            kiste(&mut self.dinge, schirm(b), [0.36, 0.42, 0.30], "Übung beginnen oder abbrechen", &alloc::format!("schiessbahn:uebung:{b}"), 3.2);
            kiste(&mut self.dinge, knopf(b), [0.16, 0.18, 0.18], "Neue Scheiben", &alloc::format!("schiessbahn:neu:{b}"), 2.8);
        }
        for [x, z] in MUNITION {
            kiste(&mut self.dinge, Vec3::new(x, LAGER_Y + 0.95, z), [1.05, 0.40, 0.45], "Munition auffüllen", "schiessbahn:munition", 2.8);
        }
    }

    /// a press of "use" on one of them
    pub(crate) fn schiessbahn_benutzen(&mut self, aktion: &str) {
        let mut wort = aktion.split(':');
        let (was, bahn) = (wort.next().unwrap_or(""), wort.next().and_then(|n| n.parse::<usize>().ok()).unwrap_or(0).min(WERFER));
        match was {
            "munition" => {
                self.munition_auffuellen();
                self.melde("Munition aufgefüllt.", Vec::new());
            }
            "neu" => {
                if let Some(k) = self.karte.as_mut().filter(|k| k.schiessbahn.uebung.is_none()) {
                    k.schiessbahn.neue_scheiben(bahn);
                    self.melde("Neue Scheiben auf dieser Bahn.", Vec::new());
                }
            }
            _ => self.uebung_beginnen(bahn),
        }
    }

    /// the exercise at a lane begins, or the one under way ends
    pub fn uebung_beginnen(&mut self, bahn: usize) {
        let hier = stand_bei(self.figur.position.x, self.figur.position.z);
        let Some(k) = self.karte.as_mut() else { return };
        if k.schiessbahn.uebung.is_some() {
            k.schiessbahn.abbrechen();
            return self.melde("Übung abgebrochen.", Vec::new());
        }
        let waffe = self.schuetze.as_ref().and_then(|s| s.fach().map(|f| (f.waffe, s.waffen[f.waffe].clone())));
        let warum = match &waffe {
            _ if hier != Some(bahn) => Some("Erst an die Bahn treten."),
            None => Some("Erst eine Waffe in die Hand nehmen: 1 oder 2."),
            Some((_, w)) if w.aufschalten > 0.0 => Some("Für diese Waffe gibt es hier kein Ziel."),
            Some((_, w)) if (klasse(w) == Klasse::Werfer) != (bahn == WERFER) => Some(if bahn == WERFER { NUR_WERFER } else { WERFER_NEBENAN }),
            _ => None,
        };
        if let Some(t) = warum {
            return self.melde(t, Vec::new());
        }
        if let Some((nr, w)) = waffe {
            k.schiessbahn.beginnen(bahn, nr, &w);
            self.munition_auffuellen();
            self.melde("Übung: Die Scheiben kommen einzeln hoch.", Vec::new());
        }
    }

    /// every weapon he carries full again, the grenades too
    pub fn munition_auffuellen(&mut self) {
        let Some(s) = self.schuetze.as_mut() else { return };
        let voll = Schuetze::neu(s.waffen.clone(), [0, 1].map(|k| s.im_fach(k).map_or("", |w| w.datei)));
        for (f, v) in s.faecher.iter_mut().zip(voll.faecher) {
            if let (Some(f), Some(v)) = (f.as_mut(), v) {
                (f.magazin, f.lauf, f.vorrat) = (v.magazin, v.lauf, v.vorrat);
            }
        }
        s.laden = None;
        s.granaten = WUERFE.map(|w| w.vorrat);
        let ort = self.auge();
        self.laute.push(crate::umfeld::Laut { art: crate::umfeld::LautArt::Gurt, ort });
    }

    /// (after the shells' tick) the range's
    pub(crate) fn schiessbahn_tick(&mut self) {
        let p = self.figur.position;
        let hier = if self.modus == Modus::ZuFuss { stand_bei(p.x, p.z) } else { None };
        let (waffe, schuesse) = self.schuetze.as_ref().map_or((None, 0), |s| (s.fach().map(|f| f.waffe), s.schuesse));
        let Some(k) = self.karte.as_mut() else { return };
        let g = k.gelaende.clone();
        if let Some((t, w)) = k.schiessbahn.tick(&g, hier, waffe, schuesse, self.takt) {
            self.melde(t, w);
        }
    }
}

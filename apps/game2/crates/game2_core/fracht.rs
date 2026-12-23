// fracht -- (Munster) the transport planes: what drives in, stands tied down, flies along and drives out again
//
//   Laderaum      one kind's hold: its floor, ramp and walls, what it carries (A400M, C160, C5; Art::laderaum says whose)
//   Bug           a second way in at the nose: one drives in at the tail and out ahead (C5)
//   Grund         why a vehicle does not go in: the hint for its driver (panzer_hud.rs)
//   frachtboden   the hollow inside as bodies of its own while the ramp is open: ramp and floor belong to the same collision layer
//
// Coordinates in the aircraft's model frame, as in a400m_laderaum.jfs and c160_laderaum.jfs.
use physics::{Iso, Quat, RigidBody, Shape, Simulation, Vec3};
use crate::bauart::{Art, Bauart};
use crate::gefecht::Gefecht;
use crate::panzer::{Panzer, VORN};
use crate::welt::{EBENE_AUTO, EBENE_DECK, EBENE_HALS, EBENE_LADUNG, EBENE_PANZER, EBENE_RUMPF, EBENE_SPERRE, EBENE_SPERRE_2, EBENE_SPERRE_3, EBENE_SPERRE_4, EBENE_SPERRE_5, EBENE_SPERRE_6, EBENE_TUER, EBENE_WELT};

/// a second ramp, at the nose: its joint, its hinge (z), its measures and stops as the tail's
#[derive(Clone, Debug, PartialEq)]
pub struct Bug {
    gelenk: &'static str,
    z: f64,
    rampe: [f64; 4],
    stopp: [(Vec3, Vec3); 2],
    fuss: f64,
    am_bug: [f64; 2],
    davor: f64,
}

/// one kind's hold (m, kg, degrees)
#[derive(Clone, Debug, PartialEq)]
pub struct Laderaum {
    /// the floor's height, the ramp's hinge, the bulkhead, half the ramp's width
    pub boden: f64,
    pub heck: f64,
    pub schott: f64,
    pub breite: f64,
    pub nutzlast: f64,
    /// how high a vehicle may be; how high over the ground its gun's muzzle still is inside
    pub hoch: f64,
    /// how high it may be to leave in the air: it tips over the ramp's edge, and the open tail hangs above that
    pub hoch_abwurf: f64,
    /// that much less for every metre its high end sticks out aft of its middle: the tail's roof falls towards the back, and the load tips only
    /// once its middle is over the edge
    pub abfall: f64,
    /// the hull's own limit where the tail's roof falls towards its end: so high at most, so much less for each metre its aft end lies behind its
    /// middle (it leaves with that end tipping up into it; the drops of t_abwurf.rs measured it)
    pub rumpf_abwurf: Option<[f64; 2]>,
    /// half the open tail's width where the ramp's edge lies in the air, and how much less it is for every metre a load's aft end sticks out behind its
    /// middle: a tail that narrows is too tight for what is long and wide (None: it is as wide as the hold)
    pub oeffnung: Option<[f64; 2]>,
    pub decke: f64,
    /// the ramp: how far it points up when closed, how far it turns down, half its length, half its thickness
    rampe: [f64; 4],
    /// how much of that length are plates folded in on the ramp in the air: the edge a load leaves over is that much nearer
    spitze: f64,
    /// what does not move: the floor, the roof, the cockpit's wall, both sides with the gaps of the doors (middle, half size)
    fest: [(Vec3, Vec3); 7],
    /// the tail's underside over and behind the ramp, only for the camera of whoever drives up: it does not go into the tail
    himmel: &'static [(Vec3, Vec3)],
    /// the stops: at the hinge, at the ramp's foot
    stopp: [(Vec3, Vec3); 2],
    /// the foot of the open ramp, where a vehicle still counts as on it
    fuss: f64,
    /// where one opens the ramp from outside (z), how far behind the camera stays low for whoever backs up to it, its height inside
    am_heck: [f64; 2],
    dahinter: f64,
    pub blick: f64,
    /// (loads by parachute) the rollers' brakes: a load never goes aft faster than this (m/s).  One that is faster has not tipped far enough when it
    /// passes under the tail: at 13 m/s a truck touches the A400M's, at 8 m/s a HMMWV the C-160's.  One that is slower has tipped further while it
    /// is still under the opening's roof: the C-5's is 8.4 m long behind the ramp
    pub rollt: f64,
    /// the stops' own layer: what goes into one hold need not go into the other
    sperre: u32,
    /// what is said when a vehicle was tied down (German key)
    gesichert: &'static str,
    /// the ramp's joint; the way in at the nose; a lorry goes in with what it pulls
    gelenk: &'static str,
    bug: Option<Bug>,
    pub gespann: bool,
}

pub const A400M: Laderaum = Laderaum {
    boden: 1.50,
    heck: -7.70,
    schott: 9.88,
    breite: 2.046,
    nutzlast: 37_000.0,
    hoch: 3.78,
    hoch_abwurf: 3.78,
    abfall: 0.0,
    rumpf_abwurf: None,
    oeffnung: None,
    decke: 5.32,
    rampe: [22.0, 36.0, 3.0, 0.07],
    spitze: 0.0,
    fest: [
        (Vec3::new(0.0, 1.50 - 0.33, 1.15), Vec3::new(2.62, 0.33, 8.85)),
        (Vec3::new(0.0, 5.85, 1.15), Vec3::new(2.62, 0.49, 8.85)),
        (Vec3::new(0.0, 3.35, 9.88 + 3.5), Vec3::new(2.4, 2.38, 3.5)),
        (Vec3::new(-2.38, 3.51, 2.12), Vec3::new(0.32, 2.30, 7.83)),
        (Vec3::new(-2.38, 3.51, -7.4), Vec3::new(0.32, 2.30, 0.30)),
        (Vec3::new(2.38, 3.51, 2.12), Vec3::new(0.32, 2.30, 7.83)),
        (Vec3::new(2.38, 3.51, -7.4), Vec3::new(0.32, 2.30, 0.30)),
    ],
    himmel: &[],
    stopp: [(Vec3::new(0.0, 2.92, -7.70), Vec3::new(2.046, 2.20, 0.10)), (Vec3::new(0.0, 1.75, -13.6), Vec3::new(2.046, 1.75, 0.14))],
    fuss: -13.53,
    am_heck: [-19.0, -4.9],
    dahinter: -23.0,
    blick: 2.85,
    rollt: 5.8,
    sperre: EBENE_SPERRE,
    gesichert: "Fahrzeug in der A400M gesichert.",
    gelenk: "rampe",
    bug: None,
    gespann: false,
};

/// 13.5 m long, 3.15 m wide, 2.98 m high, 16 t: light vehicles
pub const C160: Laderaum = Laderaum {
    boden: 1.20,
    heck: -5.90,
    schott: 7.60,
    breite: 1.575,
    nutzlast: 16_000.0,
    hoch: 2.95,
    // (as high as the hold is it would strike the door: t_jet.rs `ausstoss` measures it)
    hoch_abwurf: 2.67,
    abfall: 0.0,
    rumpf_abwurf: Some([3.82, 0.65]),
    oeffnung: Some([1.5956, 0.141]),
    decke: 4.16,
    rampe: [14.0, 29.9, 2.1, 0.06],
    spitze: 0.0,
    fest: [
        (Vec3::new(0.0, 1.20 - 0.21, 0.91), Vec3::new(2.02, 0.21, 6.81)),
        (Vec3::new(0.0, 4.62, 0.91), Vec3::new(2.02, 0.42, 6.81)),
        (Vec3::new(0.0, 2.90, 7.60 + 2.6), Vec3::new(1.95, 2.10, 2.6)),
        (Vec3::new(-1.86, 2.70, 1.735), Vec3::new(0.25, 1.60, 5.985)),
        (Vec3::new(-1.86, 2.70, -5.60), Vec3::new(0.25, 1.60, 0.30)),
        (Vec3::new(1.86, 2.70, 1.735), Vec3::new(0.25, 1.60, 5.985)),
        (Vec3::new(1.86, 2.70, -5.60), Vec3::new(0.25, 1.60, 0.30)),
    ],
    himmel: &[],
    stopp: [(Vec3::new(0.0, 2.62, -5.90), Vec3::new(1.575, 1.58, 0.10)), (Vec3::new(0.0, 1.45, -10.03), Vec3::new(1.575, 1.45, 0.12))],
    fuss: -9.95,
    am_heck: [-15.4, -3.1],
    dahinter: -19.4,
    blick: 2.3,
    rollt: 5.8,
    sperre: EBENE_SPERRE_2,
    gesichert: "Fahrzeug in der Transall C-160 gesichert.",
    gelenk: "rampe",
    bug: None,
    gespann: false,
};

/// 12.3 m long, 3.0 m wide, 2.74 m high, 19 t: light vehicles, two behind one another
pub const C130J: Laderaum = Laderaum {
    boden: 1.04,
    heck: -5.05,
    schott: 7.25,
    breite: 1.50,
    nutzlast: 19_000.0,
    hoch: 2.74,
    hoch_abwurf: 2.74,
    abfall: 0.0,
    rumpf_abwurf: Some([2.95, 0.40]),
    oeffnung: None,
    decke: 3.90,
    rampe: [15.5, 34.2, 1.55, 0.06],
    spitze: 0.0,
    fest: [
        (Vec3::new(0.0, 1.04 - 0.20, 1.16), Vec3::new(2.02, 0.20, 6.21)),
        (Vec3::new(0.0, 4.36, 1.16), Vec3::new(2.02, 0.42, 6.21)),
        (Vec3::new(0.0, 2.90, 7.25 + 2.6), Vec3::new(1.95, 2.10, 2.6)),
        (Vec3::new(-1.785, 2.50, 1.865), Vec3::new(0.25, 1.50, 5.505)),
        (Vec3::new(-1.785, 2.50, -4.865), Vec3::new(0.25, 1.50, 0.185)),
        (Vec3::new(1.785, 2.50, 1.865), Vec3::new(0.25, 1.50, 5.505)),
        (Vec3::new(1.785, 2.50, -4.865), Vec3::new(0.25, 1.50, 0.185)),
    ],
    himmel: &[],
    stopp: [(Vec3::new(0.0, 2.42, -5.05), Vec3::new(1.50, 1.46, 0.10)), (Vec3::new(0.0, 1.45, -8.07), Vec3::new(1.50, 1.45, 0.12))],
    fuss: -7.99,
    am_heck: [-12.8, -2.3],
    dahinter: -16.8,
    blick: 2.15,
    // (a HMMWV with its gun, 2.63 m high, tips sooner this way: 0.17 m under the tail; slower still, and it is safe only from 100 m up)
    rollt: 4.0,
    sperre: EBENE_SPERRE_4,
    gesichert: "Fahrzeug in der C-130J gesichert.",
    gelenk: "rampe",
    bug: None,
    gespann: false,
};

/// 11.5 m long, 2.4 m wide, 1.85 m high, 5.5 t: every vehicle there is stands taller, one walks in
pub const AN26: Laderaum = Laderaum {
    boden: 1.40,
    heck: -5.90,
    schott: 5.60,
    breite: 1.20,
    nutzlast: 5_500.0,
    hoch: 1.85,
    hoch_abwurf: 0.85,
    abfall: 0.0,
    rumpf_abwurf: None,
    oeffnung: None,
    decke: 3.25,
    rampe: [16.4, 40.3, 1.665, 0.06],
    spitze: 0.0,
    fest: [
        (Vec3::new(0.0, 1.40 - 0.19, -0.09), Vec3::new(1.46, 0.19, 5.81)),
        (Vec3::new(0.0, 3.68, -0.09), Vec3::new(1.46, 0.42, 5.81)),
        (Vec3::new(0.0, 2.38, 5.60 + 1.85), Vec3::new(1.40, 1.36, 1.85)),
        (Vec3::new(-1.36, 2.22, 0.70), Vec3::new(0.13, 1.18, 5.02)),
        (Vec3::new(-1.36, 2.22, -5.54), Vec3::new(0.13, 1.18, 0.36)),
        (Vec3::new(1.36, 2.22, 0.70), Vec3::new(0.13, 1.18, 5.02)),
        (Vec3::new(1.36, 2.22, -5.54), Vec3::new(0.13, 1.18, 0.36)),
    ],
    himmel: &[],
    stopp: [(Vec3::new(0.0, 2.27, -5.90), Vec3::new(1.20, 1.03, 0.10)), (Vec3::new(0.0, 1.45, -9.02), Vec3::new(1.20, 1.45, 0.12))],
    fuss: -8.94,
    am_heck: [-13.0, -3.1],
    dahinter: -14.25,
    blick: 1.45,
    rollt: 5.8,
    sperre: EBENE_SPERRE_5,
    gesichert: "Fahrzeug in der An-26 gesichert.",
    gelenk: "rampe",
    bug: None,
    gespann: false,
};

/// 20 m long, 3.45 m wide, 3.40 m high, 47 t; the ramp of 4 m with plates of 3.4 m.  Its door hangs low over the ramp: what is higher than a Wolf
/// stays aboard in the air
pub const IL_76MD: Laderaum = Laderaum {
    boden: 2.05,
    heck: -8.90,
    schott: 11.0,
    breite: 1.725,
    nutzlast: 47_000.0,
    hoch: 3.30,
    hoch_abwurf: 2.45,
    abfall: 0.0,
    rumpf_abwurf: None,
    oeffnung: None,
    decke: 5.45,
    rampe: [14.79, 30.75, 3.7, 0.07],
    spitze: 3.4,
    fest: [
        (Vec3::new(0.0, 2.05 - 0.35, 1.05), Vec3::new(2.35, 0.35, 9.95)),
        (Vec3::new(0.0, 5.90, 1.05), Vec3::new(2.35, 0.45, 9.95)),
        (Vec3::new(0.0, 3.45, 11.0 + 3.5), Vec3::new(2.2, 2.35, 3.5)),
        // (the gaps of the side doors: z 8.65 to 9.65)
        (Vec3::new(-2.06, 3.75, -0.125), Vec3::new(0.32, 2.05, 8.775)),
        (Vec3::new(-2.06, 3.75, 10.325), Vec3::new(0.32, 2.05, 0.675)),
        (Vec3::new(2.06, 3.75, -0.125), Vec3::new(0.32, 2.05, 8.775)),
        (Vec3::new(2.06, 3.75, 10.325), Vec3::new(0.32, 2.05, 0.675)),
    ],
    // (the lower edges with the doors open)
    himmel: &[
        (Vec3::new(0.0, 5.65, -10.7), Vec3::new(2.2, 0.40, 1.8)),
        (Vec3::new(0.0, 5.16, -14.2), Vec3::new(1.7, 0.40, 1.7)),
        (Vec3::new(0.0, 4.94, -17.6), Vec3::new(1.5, 0.60, 1.7)),
        (Vec3::new(0.0, 5.02, -20.95), Vec3::new(1.3, 0.80, 1.65)),
        (Vec3::new(0.0, 4.80, -24.0), Vec3::new(1.1, 0.95, 1.4)),
    ],
    stopp: [(Vec3::new(0.0, 3.75, -8.90), Vec3::new(1.725, 1.70, 0.10)), (Vec3::new(0.0, 1.70, -16.05), Vec3::new(1.725, 1.60, 0.12))],
    fuss: -15.95,
    am_heck: [-22.0, -8.4],
    dahinter: -24.0,
    blick: 2.8,
    rollt: 5.0,
    sperre: EBENE_SPERRE_6,
    gesichert: "Fahrzeug in der Il-76 gesichert.",
    gelenk: "rampe",
    bug: None,
    gespann: false,
};

/// 37 m long, 5.8 m wide, 4.1 m high, 127 t: two rows of cars, one of tanks; in at the tail, out at the nose.  Everything here is as it lies when
/// the plane kneels: the ground is at y = 1.15 of its frame.
pub const C5: Laderaum = Laderaum {
    boden: 2.55,
    heck: -16.0,
    schott: 21.0,
    breite: 2.90,
    nutzlast: 127_000.0,
    hoch: 4.05,
    hoch_abwurf: 3.60,
    abfall: 0.052,
    rumpf_abwurf: None,
    oeffnung: None,
    decke: 6.65,
    rampe: [12.4, 23.9, 3.5, 0.07],
    spitze: 0.0,
    fest: [
        (Vec3::new(0.0, 2.55 - 0.35, 2.5), Vec3::new(3.2, 0.35, 18.5)),
        (Vec3::new(0.0, 7.10, 2.5), Vec3::new(3.2, 0.45, 18.5)),
        (Vec3::new(3.2, 4.60, 2.5), Vec3::new(0.30, 2.05, 18.5)),
        (Vec3::new(-3.2, 4.60, 2.5), Vec3::new(0.30, 2.05, 18.5)),
        // (over the ramp the tail's roof, the edges its doors hang on)
        (Vec3::new(0.0, 7.10, -19.5), Vec3::new(2.6, 0.45, 3.5)),
        (Vec3::new(3.2, 4.60, -17.6), Vec3::new(0.22, 1.60, 1.6)),
        (Vec3::new(-3.2, 4.60, -17.6), Vec3::new(0.22, 1.60, 1.6)),
    ],
    himmel: &[
        (Vec3::new(0.0, 6.92, -18.0), Vec3::new(3.2, 0.40, 2.0)),
        (Vec3::new(0.0, 6.72, -22.0), Vec3::new(3.2, 0.40, 2.0)),
        (Vec3::new(0.0, 6.52, -26.0), Vec3::new(3.2, 0.40, 2.0)),
        (Vec3::new(0.0, 6.33, -29.7), Vec3::new(3.2, 0.40, 1.7)),
        (Vec3::new(0.0, 6.45, -32.4), Vec3::new(3.0, 1.00, 1.0)),
        (Vec3::new(0.0, 6.80, -34.7), Vec3::new(2.6, 1.00, 1.3)),
        (Vec3::new(0.0, 7.32, -37.5), Vec3::new(2.0, 1.00, 1.5)),
        (Vec3::new(0.0, 8.00, -40.7), Vec3::new(1.4, 0.95, 1.7)),
    ],
    stopp: [(Vec3::new(0.0, 4.60, -16.0), Vec3::new(2.90, 2.05, 0.10)), (Vec3::new(0.0, 2.75, -22.95), Vec3::new(2.90, 1.60, 0.12))],
    fuss: -22.9,
    am_heck: [-34.0, -15.5],
    dahinter: -30.0,
    blick: 2.9,
    rollt: 7.0,
    sperre: EBENE_SPERRE_3,
    gesichert: "Fahrzeug in der C-5 gesichert.",
    gelenk: "heckrampe",
    bug: Some(Bug {
        gelenk: "bugrampe",
        z: 21.0,
        rampe: [90.0, 101.4, 3.55, 0.07],
        stopp: [(Vec3::new(0.0, 4.60, 21.0), Vec3::new(2.90, 2.05, 0.10)), (Vec3::new(0.0, 2.75, 28.05), Vec3::new(2.90, 1.60, 0.12))],
        fuss: 28.0,
        am_bug: [21.5, 37.0],
        davor: 35.0,
    }),
    gespann: true,
};

/// why a vehicle does not go into a hold: what it has, what is allowed (kg, m)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grund {
    Schwer(f64, f64),
    /// it would go in alone, but what stands in there already is too heavy for both
    Voll(f64, f64),
    Breit(f64, f64),
    Hoch(f64, f64),
    Lang(f64, f64),
    /// two cars with a joint between them (glied.rs)
    Gelenk,
}

/// what a vehicle needs beside it on each side to roll in and out (a BMP-2 of 3 m went into the C-160's 3.15 m and scraped its opening)
const LUFT_SEITE: f64 = 0.10;

/// a vehicle's height, its turret included
pub fn hoehe(b: &Bauart) -> f64 {
    // (a floating bridge's link has its folded floats on top of its hull)
    let oben = b.koerper.iter().filter(|_| b.ponton.is_some()).map(|k| k.hi.y).fold(b.mitte.y + b.halb.y, f64::max);
    oben.max(b.dach + b.turm_mitte.y + b.turm_halb.y)
}

impl Laderaum {
    /// does it leave in the air without scraping the open tail: its hull and its turret, each as high as it is at its aft end,
    /// and as wide as its hull is there; a floating bridge's link, long and high to its very end with its floats, never does
    pub fn faellt_frei(&self, b: &Bauart) -> bool {
        let rumpf = (b.mitte.y + b.halb.y, b.halb.z);
        let turm = (b.dach + b.turm_mitte.y + b.turm_halb.y, b.mitte.z - (b.turm_z + b.turm_mitte.z - b.turm_halb.z));
        let breit = b.halb.x + LUFT_SEITE + 0.03;
        b.ponton.is_none()
            && [rumpf, turm].into_iter().all(|(hoch, hinten)| hoch <= self.hoch_abwurf - self.abfall * hinten.max(0.0))
            && self.rumpf_abwurf.is_none_or(|[hoch, je]| rumpf.0 <= hoch - je * rumpf.1)
            && self.oeffnung.is_none_or(|[weit, enger]| breit <= weit - enger * (b.halb.z - b.mitte.z))
    }

    /// what keeps a vehicle out, `drin` kg being in there (None: it goes in)
    pub fn grund(&self, b: &Bauart, drin: f64) -> Option<Grund> {
        self.grund_beladen(b, [0.0; 2], drin)
    }

    /// ... with a load on its back: how high that reaches, how heavy it is (kg)
    pub fn grund_beladen(&self, b: &Bauart, [oben, last]: [f64; 2], drin: f64) -> Option<Grund> {
        let hoch = hoehe(b).max(oben);
        let masse = b.w.masse + last;
        let (lang, platz) = (2.0 * b.halb.z, self.schott - self.heck);
        if b.glied.is_some() || b.nachlaeufer() {
            Some(Grund::Gelenk)
        } else if masse > self.nutzlast {
            Some(Grund::Schwer(masse, self.nutzlast))
        } else if b.halb.x + LUFT_SEITE >= self.breite {
            Some(Grund::Breit(2.0 * b.halb.x, 2.0 * (self.breite - LUFT_SEITE)))
        } else if hoch >= self.hoch {
            Some(Grund::Hoch(hoch, self.hoch))
        } else if lang >= platz {
            Some(Grund::Lang(lang, platz))
        } else if drin + masse > self.nutzlast {
            Some(Grund::Voll(masse, self.nutzlast - drin))
        } else {
            None
        }
    }

    /// in the air: at which share of its way the ramp lies level with the floor, where its edge is then (z)
    pub fn im_flug(&self) -> (f64, f64) {
        let [zu, weg, lang, _] = self.rampe;
        (zu / weg, self.heck - 2.0 * lang + self.spitze)
    }

    pub fn passt(&self, b: &Bauart) -> bool {
        // (what cannot drive in by itself: a bay of a floating bridge, a boat)
        b.luft.is_none() && !b.antriebslos() && !b.art.boot() && !b.sattel && (self.gespann || b.gezogen.is_none()) && self.grund(b, 0.0).is_none()
    }

    /// where on its axis one is inside or on a ramp; where the camera stays low
    pub fn von_bis(&self) -> [f64; 2] {
        [self.fuss, self.bug.as_ref().map_or(self.schott, |b| b.fuss)]
    }

    fn ringsum(&self) -> [f64; 2] {
        [self.dahinter, self.bug.as_ref().map_or(self.schott, |b| b.davor)]
    }
}

/// what a vehicle's body meets: the stops of every hold it does not fit into
pub(crate) fn maske(b: &Bauart) -> u32 {
    let normal = EBENE_WELT | EBENE_TUER | EBENE_AUTO | EBENE_PANZER | EBENE_LADUNG;
    // (a low-loader's neck goes over its tractor; its own deck and neck are no obstacle for it: tieflader.rs)
    let normal = if b.sattel { normal } else { normal | EBENE_HALS };
    if b.luft.is_some() || b.tiefbett.is_some() {
        return normal;
    }
    Art::ALLE.iter().filter_map(|a| a.laderaum()).filter(|l| !l.passt(b)).fold(normal | EBENE_DECK, |m, l| m | l.sperre)
}

impl Panzer {
    /// a transport's hold
    pub fn laderaum(&self) -> Option<&'static Laderaum> {
        self.bau.art.laderaum()
    }

    fn rampe(&self) -> f64 {
        let offen = |n: &str| self.bau.gelenke.iter().zip(&self.gelenke).find(|(g, _)| g.name == n).map_or(0.0, |(g, w)| *w / g.bis);
        self.laderaum().map_or(0.0, |r| r.bug.as_ref().map_or(1.0, |b| offen(b.gelenk)).min(offen(r.gelenk)))
    }

    /// whether it has let itself down as far as it does for loading
    fn unten(&self) -> bool {
        self.bau.luft.as_ref().is_none_or(|l| l.kniet == 0.0) || self.jet().is_some_and(|j| j.kniet() >= 0.999)
    }

    fn steht(&self, sim: &Simulation) -> bool {
        !self.zerstoert() && self.jet().is_some_and(|j| j.boden)
            && sim.velocity(self.koerper).is_some_and(|v| v.0.length() < 0.6)
    }

    pub fn ladebereit(&self, sim: &Simulation) -> bool {
        self.laderaum().is_some() && self.offen && self.rampe() >= 0.999 && self.unten() && self.steht(sim)
    }

    /// The main body keeps the aircraft on the terrain. Separate shapes provide a hollow interior.
    pub(crate) fn frachtboden(&mut self, sim: &mut Simulation) {
        let Some(raum) = self.laderaum() else { return };
        let auf = self.rampe();
        if auf <= 0.0 || !self.steht(sim) {
            if !self.deck.is_empty() {
                sim.set_layers(self.koerper, EBENE_PANZER, maske(&self.bau));
            }
            for id in self.deck.drain(..) { sim.remove(id); }
            return;
        }
        let l = self.lage(sim);
        sim.set_layers(self.koerper, EBENE_RUMPF, EBENE_WELT | EBENE_TUER | EBENE_AUTO);
        // Block the opening until the ramp is down. Afterwards only unsuitable vehicles meet this stop.
        let sperre = if auf >= 0.999 && self.unten() { raum.sperre } else { EBENE_DECK };
        let mut i = 0;
        let mut teil = |ort: Vec3, halb: Vec3, rot: Quat, ebene: u32, trifft: u32| {
            let at = l.mul(&Iso::new(ort, rot));
            if let Some(&id) = self.deck.get(i) {
                // (what stands in it sleeps on while nothing moves)
                if sim.iso(id).is_none_or(|a| (a.pos - at.pos).length() > 2e-4 || a.rot.x * at.rot.x + a.rot.y * at.rot.y + a.rot.z * at.rot.z + a.rot.w * at.rot.w < 1.0 - 1e-9) {
                    sim.set_iso(id, at);
                }
                if sim.world().body(id).is_none_or(|b| b.layers != ebene) {
                    sim.set_layers(id, ebene, trifft);
                }
            } else {
                let body = RigidBody::kinematic(Shape::cuboid(halb), at).with_layers(ebene, trifft);
                self.deck.push(sim.add(body).expect("Laderaum"));
            }
            i += 1;
        };
        const ALLE: u32 = EBENE_PANZER | EBENE_LADUNG;
        // (how a ramp lies: `nach` -1 at the tail, 1 at the nose)
        let rampe = |[zu, weg, lang, dick]: [f64; 4], z: f64, nach: f64| {
            let r = Quat::from_axis_angle(Vec3::X, (-nach * (zu - weg * auf)).to_radians());
            (Vec3::new(0.0, raum.boden, z) + r.rotate(Vec3::new(0.0, -dick, nach * lang)), Vec3::new(raum.breite, dick, lang), r)
        };
        let (mitte, halb, r) = rampe(raum.rampe, raum.heck, -1.0);
        teil(mitte, halb, r, EBENE_DECK, ALLE);
        for (ort, halb) in raum.fest {
            teil(ort, halb, Quat::IDENTITY, EBENE_DECK, ALLE);
        }
        teil(raum.stopp[0].0, raum.stopp[0].1, Quat::IDENTITY, sperre, ALLE);
        teil(raum.stopp[1].0, raum.stopp[1].1, Quat::IDENTITY, raum.sperre, ALLE);
        if let Some(bug) = &raum.bug {
            let (mitte, halb, r) = rampe(bug.rampe, bug.z, 1.0);
            teil(mitte, halb, r, EBENE_DECK, ALLE);
            teil(bug.stopp[0].0, bug.stopp[0].1, Quat::IDENTITY, sperre, ALLE);
            teil(bug.stopp[1].0, bug.stopp[1].1, Quat::IDENTITY, raum.sperre, ALLE);
        }
        for &(ort, halb) in raum.himmel {
            teil(ort, halb, Quat::IDENTITY, EBENE_DECK, 0);
        }
    }
}

impl Gefecht {
    pub(crate) fn zugang(&self, sim: &Simulation, i: usize) -> bool {
        // (nobody sits in a bay of a floating bridge)
        !self.panzer[i].bau.antriebslos() && self.panzer[i].fracht.is_none_or(|(k, _)| self.panzer[k].tief.is_some() || self.panzer[k].ladebereit(sim)) && !self.schirme.haelt(self.panzer[i].koerper)
    }

    /// Whether a vehicle can be tied down where it is: a lorry and what it pulls only together, a forklift without anything on its forks.
    fn stellplatz(&self, sim: &Simulation, i: usize, k: usize) -> Option<Iso> {
        let (p, t) = (&self.panzer[i], &self.panzer[k]);
        let raum = t.laderaum()?;
        if !t.ladebereit(sim) || !raum.passt(&p.bau) { return None; }
        let paar = self.gespann(i).filter(|&j| self.panzer[j].fracht.is_none());
        if self.gespann(i).is_some() && !raum.gespann || self.ladung.auf_der_gabel(i).next().is_some() { return None; }
        let platz = self.platz_im_raum(sim, i, k)?;
        if let Some(j) = paar { self.platz_im_raum(sim, j, k)?; }
        let masse = p.gewicht() + paar.map_or(0.0, |j| self.panzer[j].gewicht());
        (t.zuladung + masse + self.lose_ladung(sim, k) <= raum.nutzlast).then_some(platz)
    }

    /// A vehicle must stand entirely on the flat deck, including its rotated corners and muzzle.
    fn platz_im_raum(&self, sim: &Simulation, i: usize, k: usize) -> Option<Iso> {
        let (p, t) = (&self.panzer[i], &self.panzer[k]);
        let b = &p.bau;
        let raum = t.laderaum()?;
        if !raum.passt(b) || p.zerstoert() || p.am_hubarm || p.hubarm.as_ref().is_some_and(|h| h.phase != crate::abschleppen::Phase::Ein) || self.seil.is_some_and(|(a, b)| a == i || b == i) { return None; }
        let (v, w) = sim.velocity(p.koerper)?;
        if v.length() > 0.65 || w.length() > 0.18 { return None; }
        let l = t.lage(sim);
        let rel = l.inv_mul(&sim.iso(p.koerper)?);
        if (rel.pos.y - b.mitte.y - raum.boden).abs() > 0.2 || rel.rot.rotate(Vec3::Y).y < 0.99 { return None; }
        let innen = |a: Vec3| a.x.abs() < raum.breite && a.z > raum.heck + 0.05 && a.z < raum.schott - 0.05;
        for x in [-b.halb.x, b.halb.x] {
            for z in [-b.halb.z, b.halb.z] {
                if !innen(rel.transform_point(Vec3::new(x, 0.0, z))) { return None; }
            }
        }
        let m = l.inverse_transform_point(p.bohrung(sim).0);
        if !innen(m) || m.y > raum.decke { return None; }
        Some(rel)
    }

    /// The vehicle overlapping the ramp or still loose on the floor prevents departure.
    pub fn rampe_belegt(&self, sim: &Simulation, k: usize) -> bool {
        let t = &self.panzer[k];
        let Some(raum) = t.laderaum() else { return false };
        if t.rampe() == 0.0 || !t.steht(sim) { return false; }
        let lage = t.lage(sim);
        self.panzer.iter().any(|p| {
            if p.nr == k || p.fracht.is_some() { return false; }
            let Some(o) = sim.iso(p.koerper) else { return false };
            let rel = lage.inv_mul(&o);
            let d = rel.rot.rotate(VORN);
            let a = p.bau.halb;
            let z = d.z.abs() * a.z + d.x.abs() * a.x;
            let x = d.x.abs() * a.z + d.z.abs() * a.x;
            let [von, bis] = raum.von_bis();
            rel.pos.x.abs() < raum.breite + x && rel.pos.z + z > von && rel.pos.z - z < bis && rel.pos.y.abs() < 5.5
        })
    }

    pub(crate) fn fracht_sichern(&mut self, sim: &mut Simulation, drin: bool) {
        // (a lorry and its trailer are let go together)
        let anderer = self.gespann(self.mein);
        for i in 0..self.panzer.len() {
            let Some((k, _)) = self.panzer[i].fracht.filter(|f| self.panzer[f.0].tief.is_none()) else { continue };
            if self.panzer[k].bau.ladegestell.is_some() {
                // (faltbruecke.rs: it stays on its lorry, whatever becomes of that)
                continue;
            }
            if self.panzer[k].zerstoert() || (drin && (self.mein == i || anderer == Some(i)) && self.zugang(sim, i)) {
                self.panzer[k].zuladung -= self.panzer[i].gewicht();
                let p = &mut self.panzer[i];
                p.fracht = None;
                sim.set_layers(p.koerper, EBENE_PANZER, maske(&p.bau));
                sim.set_gravity_scale(p.koerper, 1.0);
            } else {
                let mask = if self.panzer[k].deck.is_empty() { 0 } else { EBENE_PANZER };
                sim.set_layers(self.panzer[i].koerper, EBENE_PANZER, mask);
            }
        }
        for k in 0..self.panzer.len() {
            let Some(raum) = self.panzer[k].laderaum().filter(|_| self.panzer[k].ladebereit(sim)) else { continue };
            for i in 0..self.panzer.len() {
                if self.panzer[i].fracht.is_some() || drin && (self.mein == i || anderer == Some(i)) { continue; }
                let Some(rel) = self.stellplatz(sim, i, k) else { continue };
                self.panzer[k].zuladung += self.panzer[i].gewicht();
                let p = &mut self.panzer[i];
                p.fracht = Some((k, rel));
                p.fahrt = 0.0;
                p.drehzahl = 0.0;
                sim.set_gravity_scale(p.koerper, 0.0);
                sim.set_velocity(p.koerper, Vec3::ZERO, Vec3::ZERO);
                sim.set_layers(p.koerper, EBENE_PANZER, EBENE_PANZER);
                self.ansage = Some(raum.gesichert);
            }
        }
    }

    pub(crate) fn fracht_folgen(&self, sim: &mut Simulation) {
        for p in &self.panzer {
            let Some((k, rel)) = p.fracht else { continue };
            let t = &self.panzer[k];
            if t.tief.is_some() {
                continue;
            }
            // No suspension or independent movement while tied down.
            sim.set_iso(p.koerper, t.lage(sim).mul(&rel));
            sim.set_velocity(p.koerper, Vec3::ZERO, Vec3::ZERO);
        }
    }

    pub fn am_heck(&self, sim: &Simulation, ort: Vec3) -> Option<usize> {
        self.panzer.iter().position(|t| {
            let Some(raum) = t.laderaum().filter(|_| t.steht(sim)) else { return false };
            let a = t.lage(sim).inverse_transform_point(ort);
            let am = |[von, bis]: [f64; 2]| (von..bis).contains(&a.z);
            a.x.abs() < 4.0 && (am(raum.am_heck) || raum.bug.as_ref().is_some_and(|b| am(b.am_bug))) && a.y.abs() < 4.0
        })
    }

    pub fn im_laderaum(&self, sim: &Simulation) -> bool {
        self.in_der_achse(sim, |raum| raum.ringsum()).is_some()
    }

    /// how high the camera turns about the player's vehicle in a hold, on its way in, under the tail
    pub(crate) fn blick_im_laderaum(&self, sim: &Simulation) -> Option<f64> {
        self.in_der_achse(sim, |raum| {
            let [von, bis] = raum.ringsum();
            [raum.himmel.iter().map(|h| h.0.z - h.1.z).fold(von, f64::min), bis]
        }).map(|raum| raum.blick)
    }

    /// the hold of an open plane on whose axis the player's vehicle is, between two places along it
    fn in_der_achse(&self, sim: &Simulation, wo: impl Fn(&Laderaum) -> [f64; 2]) -> Option<&'static Laderaum> {
        let p = self.mein().filter(|p| p.flug.is_none())?;
        self.panzer.iter().find_map(|t| {
            let raum = t.laderaum().filter(|_| !t.deck.is_empty())?;
            let a = t.lage(sim).inverse_transform_point(p.lage(sim).pos);
            let [von, bis] = wo(raum);
            (a.x.abs() < 3.0 && (von..bis).contains(&a.z)).then_some(raum)
        })
    }

    /// the player's vehicle behind an open ramp it cannot go up: which plane, why not
    pub fn zu_gross(&self, sim: &Simulation) -> Option<(usize, Grund)> {
        let p = self.mein().filter(|p| p.bau.luft.is_none() && p.fracht.is_none() && !p.zerstoert())?;
        let ort = p.lage(sim).pos;
        self.panzer.iter().filter(|t| t.ladebereit(sim)).find_map(|t| {
            let raum = t.laderaum()?;
            let a = t.lage(sim).inverse_transform_point(ort);
            let [von, bis] = raum.ringsum();
            if a.x.abs() > 4.0 || a.y.abs() > 4.0 || !(von - 4.0..bis + if raum.bug.is_some() { 4.0 } else { 0.0 }).contains(&a.z) { return None; }
            raum.grund_beladen(&p.bau, if p.hoch_beladen > 0.0 { [p.hoch_beladen, p.beladen] } else { [0.0; 2] }, t.zuladung + self.lose_ladung(sim, t.nr)).map(|g| (t.nr, g))
        })
    }

    pub fn ladewechsel(&self, sim: &Simulation) -> Option<usize> {
        let p = self.mein()?;
        if p.ladebereit(sim) {
            return self.panzer.iter().filter_map(|f| f.fracht.filter(|(k, _)| *k == p.nr).map(|(_, l)| (f.nr, l.pos.z)))
                .min_by(|a, b| a.1.total_cmp(&b.1)).map(|a| a.0);
        }
        (0..self.panzer.len()).find(|&k| self.stellplatz(sim, self.mein, k).is_some())
    }
}

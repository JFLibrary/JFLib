// jet -- (Munster) an aircraft with fixed wings: a vehicle of panzer.rs whose wings carry it (a helicopter's rotor: flug.rs)
//
//   Jetwerte      what one can do, after the real one: wing, drag, thrust, limits
//   Jetteile      what its model's file says beside a helicopter's: nozzles, wing tips, what hangs where (bauart.rs reads it)
//   Jet           its state: the throttle, the engines, where the pilot wants to go, the gear, the brakes, the parachutes
//   jet_fliegen   before the physics' step: the forces of the air, the flight control, the wheels' part on the ground
//   ansicht_jet   the pilot's eye and the camera behind
//
// How it flies.  The forces are the real ones in kind and size: lift by the wing's angle to the air, up to where the flow breaks off; drag that
// grows with the lift (a tight turn costs speed) and near the speed of sound; thrust that falls with the height; its weight.  They move its
// middle.  How it points is the flight control's work: the pilot only shows where he wants to go (the mouse moves a mark in the world), it rolls
// the wings so that their lift pulls there, pulls as hard as the wing, the nine g and the speed allow, and comes out level again.  It never
// leaves the angle at which the wings still carry: without speed the nose simply goes down.  A and D roll it by hand.
//
// On the ground.  It stands on the springs of panzer.rs; its wheels roll freely, the nose wheel steers by the keys or towards the mark.  Once it is
// fast enough it lifts its nose when the mark is above the horizon, and flies when the wings carry.  For the landing there is help (B): the
// throttle holds the speed of the approach, near the ground it sinks no faster than its legs take, its wings stay level.
//
// Standing in the air (the F-35B, V).  The nozzle behind turns down, the fan behind the pilot blows down; while they change over the wings
// carry less and less and the fan more and more.  Then W and S, A and D, Space and Shift are speeds, the nose goes round to the mark; V again and
// it gathers speed until the wings carry.
//
// What breaks.  An engine: half the push.  A wing with holes: it rolls to that side and carries less; a wing gone: it spins down.  The control
// surfaces: it answers slowly.  Whoever flies into the ground, a tree or a house is thrown out by his seat before (spiel.rs).

use physics::math::{atan2, clamp, sincos, sqrt};
use physics::{Filter, Iso, Mat3, Quat, Simulation, Vec3};

use crate::bauart::Teil;
use crate::flugplatz::{self, Luftraum};
use crate::munster::stufe;
use crate::panzer::{einheit, hin, Befehl, Panzer, Platz, VORN};
use crate::spiel::DT;
use crate::welt::{EBENE_AUTO, EBENE_LADUNG, EBENE_PANZER, EBENE_TUER, EBENE_WELT};

const G: f64 = 9.81;
const GRAD: f64 = core::f64::consts::PI / 180.0;

/// what an aircraft can do (its mass: Werte::masse)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jetwerte {
    /// the wing (m²); lift = a x + b x² of the angle x (rad) up to `alpha`, where it breaks off; what it loses by its own lift
    pub flaeche: f64,
    pub auftrieb: [f64; 2],
    pub alpha: f64,
    pub induziert: f64,
    /// the drag of itself; of the gear, the airbrake; m² of the braking parachute (with its factor)
    pub cw: f64,
    pub cw_fahrwerk: f64,
    pub cw_klappe: f64,
    pub schirm: f64,
    /// thrust per wing at the ground, dry and with the afterburner (N)
    pub schub: f64,
    pub schub_nb: f64,
    /// effective power per wing (W) for propeller aircraft
    pub propeller: Option<f64>,
    /// the most g, how fast it rolls (rad/s), how fast its nose comes up
    pub g: f64,
    pub rollen: f64,
    pub nicken: f64,
    /// speeds (m/s): the nose comes up, the approach, the gear bears no more
    pub abheben: f64,
    pub anflug: f64,
    pub fahrwerk: f64,
    /// the tightest circle its wheels roll (m); how far its nose comes up before the tail meets the runway; thrust turned round on the
    /// ground (N per wing)
    pub kreis: f64,
    pub heck: f64,
    pub umkehr: f64,
    /// (the F-35B) it can stand in the air: a fan behind the pilot, a nozzle that turns down
    pub schwebt: bool,
}

/// 11 t empty, two engines of 60 kN, 90 kN with the afterburner, 51 m² of delta wing
pub const EUROFIGHTER: Jetwerte = Jetwerte {
    flaeche: 51.2,
    auftrieb: [2.65, 2.0],
    alpha: 27.0 * GRAD,
    induziert: 0.17,
    cw: 0.0185,
    cw_fahrwerk: 0.022,
    cw_klappe: 0.060,
    schirm: 13.0,
    schub: 60_000.0,
    schub_nb: 90_000.0,
    propeller: None,
    g: 9.0,
    rollen: 3.7,
    nicken: 0.85,
    abheben: 62.0,
    anflug: 76.0,
    fahrwerk: 150.0,
    kreis: 6.0,
    heck: 14.5 * GRAD,
    umkehr: 0.0,
    schwebt: false,
};

/// (the model list) one engine of 125 kN, 191 kN with the afterburner (half of it on each side here), 43 m² of wing; a braking parachute in the hump between its fins
pub const F_35A: Jetwerte = Jetwerte {
    flaeche: 42.7,
    auftrieb: [3.3, 2.2],
    alpha: 30.0 * GRAD,
    induziert: 0.15,
    cw: 0.0240,
    schub: 59_000.0,
    schub_nb: 91_000.0,
    rollen: 3.3,
    nicken: 0.90,
    abheben: 68.0,
    anflug: 76.0,
    ..EUROFIGHTER
};

/// its sister that hovers; no braking parachute: it comes down on the spot
pub const F_35B: Jetwerte = Jetwerte { schirm: 0.0, schwebt: true, ..F_35A };

/// Four turboprops. Game tuning for a lightly loaded aircraft, no afterburner or braking chute.
pub const A400M: Jetwerte = Jetwerte {
    flaeche: 221.5,
    auftrieb: [5.65, 1.8],
    alpha: 16.0 * GRAD,
    induziert: 0.051,
    cw: 0.025,
    cw_fahrwerk: 0.025,
    cw_klappe: 0.065,
    schirm: 0.0,
    schub: 160_000.0,
    schub_nb: 160_000.0,
    propeller: Some(13_920_000.0),
    g: 2.5,
    rollen: 0.65,
    nicken: 0.36,
    abheben: 64.0,
    anflug: 72.0,
    fahrwerk: 126.0,
    kreis: 6.0,
    heck: 14.5 * GRAD,
    umkehr: 0.0,
    schwebt: false,
};

/// Four large turbofans under 576 m² of swept wing.  Light it leaves the ground after some 700 m, with 120 t after 1 300; its tail is low, so
/// its nose comes up little; sleeves of the engines slide back and turn the air round on the runway.
pub const C5: Jetwerte = Jetwerte {
    flaeche: 576.0,
    auftrieb: [5.9, 2.4],
    alpha: 16.0 * GRAD,
    induziert: 0.046,
    cw: 0.021,
    cw_fahrwerk: 0.020,
    cw_klappe: 0.050,
    schirm: 0.0,
    schub: 440_000.0,
    schub_nb: 440_000.0,
    propeller: None,
    g: 2.2,
    rollen: 0.42,
    nicken: 0.26,
    abheben: 66.0,
    anflug: 72.0,
    fahrwerk: 128.0,
    kreis: 20.0,
    heck: 8.0 * GRAD,
    umkehr: 190_000.0,
    schwebt: false,
};

/// Two turboprops, a high straight wing: slower and lighter than the A400M, off the ground sooner, a little quicker to turn.
pub const C160: Jetwerte = Jetwerte {
    flaeche: 160.0,
    auftrieb: [5.55, 1.6],
    alpha: 16.0 * GRAD,
    induziert: 0.045,
    cw: 0.0307,
    cw_fahrwerk: 0.024,
    cw_klappe: 0.070,
    schirm: 0.0,
    schub: 74_000.0,
    schub_nb: 74_000.0,
    propeller: Some(4_550_000.0),
    g: 2.5,
    rollen: 0.75,
    nicken: 0.42,
    abheben: 52.0,
    anflug: 60.0,
    fahrwerk: 104.0,
    kreis: 6.0,
    heck: 14.5 * GRAD,
    umkehr: 0.0,
    schwebt: false,
};

/// (the model list) four turboprops of 3.5 MW under a long straight wing
pub const C130J: Jetwerte = Jetwerte {
    flaeche: 162.1,
    auftrieb: [5.6, 1.7],
    induziert: 0.044,
    cw: 0.022,
    cw_klappe: 0.068,
    schub: 100_000.0,
    schub_nb: 100_000.0,
    propeller: Some(6_200_000.0),
    rollen: 0.70,
    nicken: 0.39,
    abheben: 60.0,
    anflug: 68.0,
    fahrwerk: 118.0,
    ..A400M
};

/// two turboprops of 2.1 MW: the smallest of the transports
pub const AN26: Jetwerte = Jetwerte {
    flaeche: 75.0,
    auftrieb: [5.6, 1.6],
    induziert: 0.039,
    cw: 0.029,
    cw_fahrwerk: 0.026,
    schub: 36_000.0,
    schub_nb: 36_000.0,
    propeller: Some(1_950_000.0),
    rollen: 0.85,
    nicken: 0.48,
    abheben: 53.0,
    heck: 12.5 * GRAD,
    ..C160
};

/// two engines, canards; a braking parachute
pub const RAFALE: Jetwerte = Jetwerte {
    flaeche: 45.7,
    auftrieb: [2.7, 2.05],
    alpha: 28.0 * GRAD,
    induziert: 0.17,
    cw: 0.018,
    schub: 50_000.0,
    schub_nb: 75_000.0,
    rollen: 3.8,
    nicken: 0.85,
    abheben: 62.0,
    anflug: 75.0,
    fahrwerk: 150.0,
    kreis: 6.0,
    ..EUROFIGHTER
};

/// Four jet engines, the outer two with reversers.  Game tuning for a lightly loaded aircraft.
pub const IL_76MD: Jetwerte = Jetwerte {
    flaeche: 300.0,
    auftrieb: [5.7, 2.2],
    alpha: 16.0 * GRAD,
    induziert: 0.048,
    cw: 0.040,
    cw_fahrwerk: 0.022,
    cw_klappe: 0.055,
    schirm: 0.0,
    schub: 190_000.0,
    schub_nb: 190_000.0,
    propeller: None,
    g: 2.3,
    rollen: 0.50,
    nicken: 0.30,
    abheben: 62.0,
    anflug: 68.0,
    fahrwerk: 115.0,
    kreis: 12.0,
    // (its tail cover touches at 9.7 degrees)
    heck: 8.5 * GRAD,
    umkehr: 100_000.0,
    schwebt: false,
};

/// two engines, 62 m² of wing and body, twin fins; a braking parachute in the tail boom.  Less afterburner than the real 142 kN: it stays inside the
/// airspace
pub const SU_35S: Jetwerte = Jetwerte {
    flaeche: 62.0,
    auftrieb: [3.1, 2.2],
    alpha: 31.0 * GRAD,
    induziert: 0.14,
    cw: 0.0235,
    schirm: 20.0,
    schub: 86_000.0,
    schub_nb: 130_000.0,
    rollen: 3.3,
    nicken: 0.90,
    abheben: 66.0,
    anflug: 75.0,
    kreis: 7.0,
    // (its nozzles touch at 13 degrees)
    heck: 12.0 * GRAD,
    ..EUROFIGHTER
};

/// one engine (half of it on each side here), 28 m² of wing with sharp roots
pub const F_16AM: Jetwerte = Jetwerte {
    flaeche: 27.9,
    auftrieb: [3.3, 2.2],
    alpha: 26.0 * GRAD,
    induziert: 0.14,
    cw: 0.0190,
    schirm: 9.5,
    schub: 32_500.0,
    schub_nb: 53_000.0,
    rollen: 4.2,
    nicken: 0.95,
    abheben: 67.0,
    anflug: 76.0,
    // (its fins under the tail touch at 13 degrees)
    heck: 12.0 * GRAD,
    ..EUROFIGHTER
};

/// Two turbofans at the tail of a business jet with long wings: gentle, it glides far, no afterburner, no braking chute.
pub const PEGASUS: Jetwerte = Jetwerte {
    flaeche: 94.9,
    auftrieb: [5.2, 1.8],
    alpha: 15.0 * GRAD,
    induziert: 0.055,
    cw: 0.026,
    cw_fahrwerk: 0.026,
    cw_klappe: 0.060,
    schirm: 0.0,
    schub: 65_600.0,
    schub_nb: 65_600.0,
    propeller: None,
    g: 2.5,
    rollen: 0.80,
    nicken: 0.42,
    abheben: 60.0,
    anflug: 66.0,
    fahrwerk: 118.0,
    kreis: 6.0,
    heck: 14.5 * GRAD,
    umkehr: 0.0,
    schwebt: false,
};

/// (the flying radar) four slim jet engines under a long swept wing: as heavy as a large airliner, slow to turn, a long run on the ground
pub const E_3A: Jetwerte = Jetwerte {
    flaeche: 283.0,
    auftrieb: [5.4, 2.0],
    alpha: 15.5 * GRAD,
    induziert: 0.052,
    cw: 0.025,
    cw_fahrwerk: 0.022,
    cw_klappe: 0.060,
    schirm: 0.0,
    schub: 187_000.0,
    schub_nb: 187_000.0,
    propeller: None,
    g: 2.2,
    rollen: 0.50,
    nicken: 0.30,
    abheben: 70.0,
    anflug: 76.0,
    fahrwerk: 125.0,
    kreis: 14.0,
    heck: 10.5 * GRAD,
    umkehr: 80_000.0,
    schwebt: false,
};

/// something that hangs under it: which weapon of Werte::waffen, where, the model's group
#[derive(Clone, Debug, PartialEq)]
pub struct Last {
    pub waffe: usize,
    pub ort: Vec3,
    pub gruppe: alloc::string::String,
}

/// what its model's file says
#[derive(Clone, Debug, PartialEq)]
pub struct Jetteile {
    /// the rings of the nozzles (their middles; the air goes out to -z), their radius, how many leaves each has
    pub duesen: alloc::vec::Vec<Vec3>,
    pub duese_r: f64,
    pub blaetter: usize,
    /// the tip of the left wing; where the braking parachute's line is made fast
    pub spitze: Vec3,
    pub schirm: Vec3,
    /// what hangs under it, each weapon's in the order it leaves
    pub lasten: alloc::vec::Vec<Last>,
}

/// the marks of the throttle: full without the afterburner, full with it
pub const VOLL: f64 = 1.0;
pub const NACHBRENNER: f64 = 1.4;
/// it holds at full for so long before the afterburner comes (s)
const RAST: f64 = 0.35;
/// (the F-35B) it changes over below this speed (m/s), in this time (s); as a hovering one it goes ahead, back, aside, up, down so fast (m/s)
pub const SCHWEBEN_BIS: f64 = 130.0;
const UMBAU: f64 = 4.5;
const SCHWEBE_TEMPO: [f64; 5] = [26.0, 9.0, 9.0, 4.5, 5.0];
/// flares aboard, seconds between two groups
pub const FACKELN: u8 = 16;
pub const FACKEL_PAUSE: f64 = 0.9;

#[derive(Clone, Debug, PartialEq)]
pub struct Jet {
    pub w: Jetwerte,
    /// the throttle (0 .. VOLL .. NACHBRENNER), how long it has stood against the stop at full
    pub hebel: f64,
    rast: f64,
    /// the push of each engine: the share of the dry one, of the afterburner
    pub gas: [f64; 2],
    pub nb: [f64; 2],
    /// where the pilot wants to go, what is up in his view; the view turned aside while he looks round (to the left, up)
    pub ziel: Vec3,
    pub oben: Vec3,
    pub umsehen: [f64; 2],
    /// (the Pegasus on its autopilot) where the view looks: it follows the autopilot's direction calmly
    schau: Vec3,
    /// the gear 0 up .. 1 down, wanted down; seconds in which it does not move by itself (a key was pressed)
    pub fahrwerk: f64,
    pub unten: bool,
    /// (a transport) its tail is to be open in the air, the ramp level (fallschirm.rs)
    pub heck: bool,
    von_hand: f64,
    /// the airbrake 0 .. 1, the wheels' brakes, the braking parachute: 0 packed .. 1 open, whether it can still be used
    pub klappe: f64,
    pub bremst: bool,
    pub schirm: f64,
    pub schirm_da: bool,
    schirm_will: bool,
    /// the way in with help
    pub anflug: bool,
    /// its wheels are on the ground; ticks since they were last; nobody drives it: it holds
    pub boden: bool,
    frei: u32,
    pub haelt: bool,
    /// where the surfaces stand (-1 .. 1): pitch, roll, yaw
    pub ruder: [f64; 3],
    /// how fast it rolls (rad/s, to the right); how fast it gets faster (m/s²)
    roll: f64,
    laengs: f64,
    /// for the instruments: the angle to the air (rad), g, the speed in the air (m/s), Mach, the climb (m/s), what is below (y)
    pub alpha: f64,
    pub last: f64,
    pub tempo: f64,
    pub mach: f64,
    pub steigt: f64,
    pub grund: f64,
    /// the wings carry as much as they can
    pub grenze: bool,
    /// how long until it meets the ground if it goes on like this (s), big: never
    pub bis_boden: f64,
    /// the air it may use (None: a test's plain)
    pub raum: Option<Luftraum>,
    /// it is being turned back
    pub umkehr: bool,
    /// (the F-35B) it is to hover; how far its nozzle, its fan and their doors have changed over (0 .. 1)
    pub schweben: bool,
    pub senkrecht: f64,
    /// the engines' thrust turned round (0 .. 1), rolling backwards by it
    pub schubumkehr: f64,
    pub rueckwaerts: bool,
    /// how far it has let itself down for loading (0 .. 1)
    pub(crate) kniet: f64,
    /// the gun's nose is wanted on the mark (0 .. 1): it fires, or somebody is before it
    pub zielt: f64,
    /// (the model list) the bay doors stay open for so long after something fell out (s)
    pub schacht: f64,
    /// it has touched down and shall stay there: its wings carry no more
    gelandet: bool,
    /// its pilot has left it with his seat; it lies where no body carries it
    pub leer: bool,
    liegt: bool,
    /// its place and speed before the last step
    pub vorher: (Vec3, Vec3),
    /// the wheels' turn, for the picture; how far behind it the camera is
    pub rad: f64,
    pub abstand: f64,
    /// the autopilot flies it in this tick (pegasus.rs)
    pub selbst: bool,
    /// what only the Pegasus has: its desks, its autopilot (pegasus.rs)
    pub kabine: Option<crate::pegasus::Kabine>,
}

impl Jet {
    pub fn neu(w: Jetwerte) -> Jet {
        Jet {
            w,
            hebel: 0.0,
            rast: 0.0,
            gas: [0.0; 2],
            nb: [0.0; 2],
            ziel: Vec3::ZERO,
            oben: Vec3::Y,
            umsehen: [0.0; 2],
            schau: VORN,
            fahrwerk: 1.0,
            unten: true,
            heck: false,
            von_hand: 0.0,
            klappe: 0.0,
            bremst: false,
            schirm: 0.0,
            schirm_da: w.schirm > 0.0,
            schirm_will: false,
            anflug: false,
            boden: true,
            frei: 0,
            haelt: true,
            ruder: [0.0; 3],
            roll: 0.0,
            laengs: 0.0,
            alpha: 0.0,
            last: 1.0,
            tempo: 0.0,
            mach: 0.0,
            steigt: 0.0,
            grund: 0.0,
            grenze: false,
            bis_boden: 1.0e3,
            raum: None,
            umkehr: false,
            schweben: false,
            senkrecht: 0.0,
            schubumkehr: 0.0,
            rueckwaerts: false,
            kniet: 0.0,
            zielt: 0.0,
            schacht: 0.0,
            gelandet: false,
            leer: false,
            liegt: false,
            vorher: (Vec3::ZERO, Vec3::ZERO),
            rad: 0.0,
            abstand: crate::kamera::ABSTAND_JET,
            selbst: false,
            kabine: None,
        }
    }

    /// how far it has let itself down for loading (0 .. 1)
    pub fn kniet(&self) -> f64 {
        self.kniet
    }

    /// its springs carry it: the gear is down
    pub fn auf_raedern(&self) -> bool {
        !self.liegt && self.fahrwerk > 0.95
    }

    /// the mark follows the mouse: round what is up in the view; the view rights itself slowly
    fn schauen(&mut self, blick: [f64; 2], umsehen: bool, vorn: Vec3) {
        if self.ziel == Vec3::ZERO {
            (self.ziel, self.oben) = (einheit(Vec3::new(vorn.x, vorn.y.clamp(-0.2, 0.2), vorn.z), VORN), Vec3::Y);
        }
        if umsehen {
            self.umsehen[0] = clamp(self.umsehen[0] - blick[0], -2.9, 2.9);
            self.umsehen[1] = clamp(self.umsehen[1] - blick[1], -1.2, 1.2);
        } else {
            for u in self.umsehen.iter_mut() {
                *u -= *u * (7.0 * DT).min(1.0);
            }
            let rechts = einheit(self.ziel.cross(self.oben), Vec3::X);
            let q = Quat::from_axis_angle(self.oben, -blick[0]).mul(Quat::from_axis_angle(rechts, -blick[1]));
            self.ziel = einheit(q.rotate(self.ziel), self.ziel);
            self.oben = q.rotate(self.oben);
        }
        let oben = einheit(self.oben - self.ziel * self.oben.dot(self.ziel), Vec3::Y);
        let gerade = Vec3::Y - self.ziel * self.ziel.y;
        let flach = 1.0 - self.ziel.y * self.ziel.y;
        self.oben = einheit(oben + (einheit(gerade, oben) - oben) * (2.6 * flach * flach * DT), oben);
    }

    /// the throttle by the keys; past full only after a moment against the stop
    fn hebeln(&mut self, vor: f64) {
        if vor > 0.0 {
            let neu = self.hebel + 0.62 * vor.min(1.0) * DT;
            if self.hebel < VOLL && neu >= VOLL {
                (self.hebel, self.rast) = (VOLL, 0.0);
            } else if self.hebel == VOLL && self.rast < RAST {
                self.rast += DT;
            } else {
                self.hebel = neu.min(if self.w.schub_nb > self.w.schub { NACHBRENNER } else { VOLL });
            }
        } else {
            self.rast = 0.0;
            if vor < 0.0 {
                self.hebel = (self.hebel + 0.75 * vor.max(-1.0) * DT).max(0.0);
            }
        }
    }

    /// slow, the gear down: the surfaces droop and the wings bear as much at a smaller angle; the pilot sees the runway over the nose
    fn woelbung(&self) -> f64 {
        6.0 * GRAD * self.fahrwerk * stufe(135.0, 95.0, self.tempo)
    }

    /// the lift's factor at an angle to the air, and back
    pub fn ca(&self, a: f64) -> f64 {
        let w = &self.w;
        let mehr = self.woelbung();
        let a = a + mehr;
        let b = a.abs();
        let grenze = w.alpha + mehr + 4.0 * GRAD;
        let an = |x: f64| w.auftrieb[0] * x + w.auftrieb[1] * x * x;
        // (beyond it breaks off: what a plate at that angle still gives)
        let platte = 1.05 * physics::math::sin(2.0 * b);
        let c = if b <= grenze { an(b) } else { platte + (an(grenze) - platte).max(0.0) * stufe(grenze + 14.0 * GRAD, grenze, b) };
        if a < 0.0 { -0.8 * c } else { c }
    }

    fn winkel(&self, ca: f64) -> f64 {
        let [a, b] = self.w.auftrieb;
        if ca < 0.0 {
            return ca / (0.8 * a) - self.woelbung();
        }
        (-a + sqrt(a * a + 4.0 * b * ca)) / (2.0 * b) - self.woelbung()
    }
}

/// the air's density at a height (kg/m³), the speed of sound there
pub fn luft(y: f64) -> (f64, f64) {
    let h = (y / 1000.0).max(0.0);
    // (e^-x by its series' inverse: exact enough up to 10 km)
    let x = h / 9.3;
    (1.225 / (1.0 + x * (1.0 + x * (0.5 + x * (1.0 / 6.0 + x / 24.0)))), 340.3 - 4.1 * h)
}

/// a turn about `a` that takes its three axes there (the model's: x left, y up, z ahead)
fn aus_achsen(links: Vec3, oben: Vec3, vorn: Vec3) -> Quat {
    // (through two arcs: ahead first, then about it)
    let erst = Quat::from_rotation_arc(VORN, vorn);
    let y = erst.rotate(Vec3::Y);
    let w = atan2(y.cross(oben).dot(vorn), y.dot(oben));
    let q = Quat::from_axis_angle(vorn, w).mul(erst);
    debug_assert!(Mat3::from_cols(links, oben, vorn).determinant() > 0.0);
    q.normalize()
}

impl Panzer {
    pub fn jet(&self) -> Option<&Jet> {
        self.flug.as_ref().and_then(|f| f.jet.as_deref())
    }

    /// how whole its engines are: left, right
    fn triebwerke(&self) -> [f64; 2] {
        let mut h = [0.0; 2];
        let mut anzahl = [0u32; 2];
        for (m, t) in self.bau.module.iter().zip(&self.schaden.teile).filter(|(m, _)| m.teil == Teil::Motor) {
            // (the only engine, in the middle, pushes on both sides)
            let x = m.lo.x + m.hi.x;
            for k in (0..2).filter(|&k| x.abs() < 0.1 || (x < 0.0) == (k == 1)) {
                anzahl[k] += 1;
                h[k] += if *t > 0.0 { 0.35 + 0.65 * *t } else { 0.0 };
            }
        }
        core::array::from_fn(|k| h[k] / anzahl[k].max(1) as f64)
    }

    /// how whole its wings are: left, right
    fn fluegel(&self) -> [f64; 2] {
        let mut h = [1.0f64; 2];
        for (m, t) in self.bau.module.iter().zip(&self.schaden.teile).filter(|(m, _)| m.teil == Teil::Fluegel) {
            let k = usize::from(m.lo.x + m.hi.x < 0.0);
            h[k] = h[k].min(*t);
        }
        h
    }

    /// the forces and the flight control for this step.  `b`: None: nobody sits in it
    pub(crate) fn jet_fliegen(&mut self, sim: &mut Simulation, b: Option<&Befehl>, l: &Iso) {
        let Some((v, om)) = sim.velocity(self.koerper) else { return };
        let (motor, fluegel) = (self.triebwerke(), self.fluegel());
        let ruder = 0.22 + 0.78 * self.teil(|t| t == Teil::Ruder);
        let tot = self.zerstoert() || self.wasser.abgesoffen;
        let motor = if tot { [0.0; 2] } else { motor };
        let treibt = self.wasser.nass.is_some_and(|n| n.teil > 0.10);
        let masse = self.bau.w.masse + self.zuladung;
        let hart = self.ketten.iter().any(|k| k.rollen.iter().take(self.bau.n()).enumerate().any(|(i, r)| r.traegt && self.bau.spur_je[i] > 0.0));
        let Some(mut f) = self.flug.take() else { return };
        let Some(mut j) = f.jet.take() else {
            self.flug = Some(f);
            return;
        };
        let w = j.w;
        // (a region: its ground is there now, what broke up in the air over it comes down onto that)
        if j.liegt && self.unten.is_none() && j.raum.is_some_and(|r| r.land.is_some()) {
            if let Some((_, h)) = sim.world().ray_cast(l.pos + Vec3::new(0.0, 1.0, 0.0), -Vec3::Y, 900.0, &Filter::mask(EBENE_WELT)) {
                let i = sim.iso(self.koerper).unwrap_or(*l);
                sim.set_iso(self.koerper, Iso::new(i.pos + Vec3::new(0.0, h.point.y + 0.05 - l.pos.y, 0.0), i.rot));
                (j.liegt, j.boden, j.frei) = (false, true, 0);
                (f.vorher, f.ueber, f.jet) = (Vec3::ZERO, 0.0, Some(j));
                self.flug = Some(f);
                return;
            }
        }
        if j.liegt {
            sim.set_gravity_scale(self.koerper, 0.0);
            sim.set_velocity(self.koerper, Vec3::ZERO, Vec3::ZERO);
            (f.vorher, f.ueber, f.jet) = (Vec3::ZERO, 0.0, Some(j));
            self.flug = Some(f);
            return;
        }
        // (waten.rs) down in the water it is the water's: no air turns it any more
        if treibt && v.length() < 20.0 && (tot || b.is_none()) {
            sim.set_gravity_scale(self.koerper, 1.0);
            (j.boden, j.gas, j.nb, j.schirm) = (true, [0.0; 2], [0.0; 2], 0.0);
            f.dreht = hin(f.dreht, 0.0, DT / 2.0);
            (f.vorher, f.ueber, f.luft) = (v - Vec3::new(0.0, G * DT, 0.0), 0.0, false);
            f.jet = Some(j);
            self.flug = Some(f);
            return;
        }
        // (a region: broken and down on a slope or among trunks it lies as it fell, no air turns it over)
        // (its zero may well lie under the ground when it leans on a house's wall: a ray down from there finds nothing, and it fell through the land for good)
        if let Some(land) = j.raum.and_then(|r| r.land).filter(|_| tot && v.length() < 26.0 && self.unten.is_none())
            && (l.pos.y < crate::land_boden::fest(land, l.pos.x, l.pos.z) - self.mulde + 8.0 || sim.world().ray_cast(l.pos + Vec3::new(0.0, 1.0, 0.0), -Vec3::Y, 9.0, &Filter::mask(EBENE_WELT)).is_some()) {
            (j.boden, j.haelt, j.gas, j.nb, j.schirm, j.tempo) = (true, true, [0.0; 2], [0.0; 2], 0.0, v.length());
            f.dreht = hin(f.dreht, 0.0, DT / 2.0);
            (f.vorher, f.ueber, f.luft) = (v - Vec3::new(0.0, G * DT, 0.0), 0.0, false);
            // (it scrapes to a stop)
            let k = 1.0 - 1.5 * DT;
            sim.set_velocity(self.koerper, Vec3::new(v.x * k, v.y, v.z * k), om * (1.0 - 1.5 * DT));
            f.jet = Some(j);
            self.flug = Some(f);
            return;
        }
        let b = b.filter(|_| !tot && !j.leer);
        // (the Pegasus on its autopilot: it flies with nobody at its controls, and nobody's keys move them)
        let bahn = j.kabine.map(|k| k.bahn).filter(|b| b.an && !tot && !j.leer && !j.boden && (f.ueber > crate::pegasus::FREI || j.selbst));
        j.selbst = bahn.is_some();
        let reise = self.raum().reise;
        let leer = Befehl { blick: b.map_or([0.0; 2], |b| b.blick), ..Befehl::default() };
        let da = b.is_some() || j.selbst;
        let c = b.filter(|_| !j.selbst).unwrap_or(&leer);
        // ---- what is below, what is ahead
        let (vorn, up) = (l.rot.rotate(VORN), l.rot.rotate(Vec3::Y));
        let filter = Filter::mask(EBENE_WELT | EBENE_TUER);
        // (with a region the ground is solid there too, wherever it is low enough to touch it: land_boden.rs)
        let land = j.raum.and_then(|r| r.land);
        let aussen = j.raum.is_some() && flugplatz::draussen(l.pos.x, l.pos.z) && (land.is_none() || self.unten.is_some());
        j.grund = if aussen {
            self.unten.unwrap_or_else(|| flugplatz::hindernis(land, l.pos.x, l.pos.z, crate::munster::fern(land, l.pos.x, l.pos.z)))
        } else {
            // (a plane that kneels is so far into the ground with its zero)
            let von = l.transform_point(Vec3::new(0.0, 0.7 + j.kniet * self.bau.luft.as_ref().map_or(0.0, |f| f.kniet), 0.0));
            let h = sim.world().ray_cast(von, -Vec3::Y, 9000.0, &filter).map_or(l.pos.y - 9000.0, |(_, h)| h.point.y);
            // (a region's woods: their crowns, as from higher up)
            match land.filter(|_| !j.boden && flugplatz::draussen(l.pos.x, l.pos.z)).map(|g| g.0.kronen(l.pos.x as f32, l.pos.z as f32) as f64) {
                Some(k) if k > 0.0 => h.max(crate::munster::fern(land, l.pos.x, l.pos.z) + k),
                _ => h,
            }
        };
        // (over water its surface is what is below)
        let wasser = self.wasser.spiegel.filter(|s| !aussen && *s > j.grund);
        j.grund = wasser.unwrap_or(j.grund);
        f.ueber = l.pos.y - j.grund;
        let tempo = v.length();
        j.vorher = (l.pos, v);
        // ---- the engines: they run up once somebody is in it
        let laeuft = da && motor[0].max(motor[1]) > 0.0;
        f.dreht = hin(f.dreht, if laeuft { 1.0 } else { 0.0 }, DT / if laeuft { 5.0 } else { 7.0 });
        f.winkel = 0.0;
        if let Some(b) = bahn {
            j.schauen(if self.platz == Platz::Richtschuetze { [0.0; 2] } else { c.blick }, true, vorn);
            (j.ziel, j.oben, j.anflug) = (b.kurs(l.pos, v), Vec3::Y, false);
            j.schau = einheit(j.schau + (j.ziel - j.schau) * (1.6 * DT), j.ziel);
            j.hebel = hin(j.hebel.min(VOLL), clamp(0.40 + 0.055 * (reise - tempo) - 0.09 * j.laengs, 0.0, VOLL), 0.7 * DT);
        } else if da {
            j.schauen(c.blick, c.mg && self.platz != Platz::Richtschuetze, vorn);
            j.schau = j.ziel;
            if w.schwebt && c.kuppeln {
                if !j.schweben && tempo > SCHWEBEN_BIS {
                    self.sagt = Some("Zum Schweben erst langsamer werden: unter 460 km/h.");
                } else {
                    j.schweben = !j.schweben;
                    j.anflug = false;
                }
            }
            if w.schwebt && (j.schweben || j.senkrecht > 0.0) {
                // (the engine by itself: as much as it takes; W and S are its speed)
                j.hebel = hin(j.hebel.min(VOLL), if j.boden && !c.bremse && j.schweben { 0.35 } else { 0.92 }, 0.8 * DT);
            } else if c.vor != 0.0 || !j.anflug {
                j.hebeln(c.vor);
            }
            if c.kuppeln && j.schirm_da {
                (j.schirm_will, j.schirm_da) = if j.schirm > 0.0 { (false, false) } else { (true, true) };
            }
            if c.arbeit {
                j.anflug = !j.anflug && !j.boden && !j.schweben;
            }
        } else {
            j.hebel = hin(j.hebel, 0.0, 0.8 * DT);
            (j.anflug, j.bremst) = (false, true);
        }
        let (rho, schall) = luft(l.pos.y);
        j.mach = tempo / schall;
        if j.anflug && !j.boden && c.vor == 0.0 {
            // (the throttle holds the speed of the approach; just over the ground it goes back)
            let soll = if f.ueber < 3.5 { 0.0 } else { clamp(0.42 + 0.060 * (w.anflug - tempo) - 0.09 * j.laengs, 0.0, VOLL) };
            j.hebel = hin(j.hebel.min(VOLL), soll, 0.9 * DT);
        }
        // (the change over: down as soon as it is wanted, back only as fast as the wings take over)
        let steht = if !da || !w.schwebt { 0.0 } else if j.schweben { 1.0 } else if j.boden { 0.0 } else { stufe(1.08 * w.anflug, 0.72 * w.anflug, tempo) };
        j.senkrecht = if j.schweben || j.senkrecht > steht { hin(j.senkrecht, steht, DT / UMBAU) } else { j.senkrecht };
        let s = j.senkrecht;
        // (Space takes it off the ground)
        let hebt = s > 0.95 && j.schweben && da && c.bremse;
        for k in 0..2 {
            let an = if motor[k] > 0.0 && da { f.dreht } else { 0.0 };
            let trocken = (j.hebel / VOLL).min(1.0) * stufe(0.55, 1.0, an);
            j.gas[k] = hin(j.gas[k], trocken, if trocken > j.gas[k] { 0.55 } else { 0.8 } * DT);
            let nb = if j.gas[k] > 0.96 && motor[k] > 0.35 + 0.65 * 0.3 { ((j.hebel - VOLL) / (NACHBRENNER - VOLL)).clamp(0.0, 1.0) } else { 0.0 };
            j.nb[k] = hin(j.nb[k], nb, 1.9 * DT);
        }
        // ---- the gear, the airbrake, the parachute
        j.von_hand = (j.von_hand - DT).max(0.0);
        if j.boden {
            j.unten = true;
        } else if da {
            let faehrt_aus = j.anflug && tempo < w.fahrwerk - 8.0 || tempo < 1.35 * w.anflug && f.ueber < 260.0 && v.y < -0.5 && j.hebel < 0.75;
            let einziehen = if w.schub_nb <= w.schub { w.abheben } else { 1.15 * w.anflug };
            if c.auf {
                (j.unten, j.von_hand) = (!j.unten && tempo < w.fahrwerk, 12.0);
            } else if tempo > w.fahrwerk || j.von_hand == 0.0 && s < 0.5 && f.ueber > 18.0 && (tempo > 1.5 * w.anflug || v.y > 3.0 && tempo > einziehen) && !j.anflug {
                j.unten = false;
            } else if j.von_hand == 0.0 && (faehrt_aus || s > 0.5 && f.ueber < 80.0) {
                j.unten = true;
            }
        }
        j.fahrwerk = hin(j.fahrwerk, if j.unten { 1.0 } else { 0.0 }, DT / 3.2);
        j.bremst = c.bremse || !da || s > 0.5;
        j.klappe = hin(j.klappe, if c.bremse && da && s == 0.0 || j.boden && tempo > 25.0 && j.hebel < 0.2 { 1.0 } else { 0.0 }, 1.6 * DT);
        if j.schirm > 0.0 && (tempo < 6.0 || tempo > 1.35 * w.anflug) {
            // (it is thrown off when it has done its work; too fast it tears)
            (j.schirm_will, j.schirm_da, j.schirm) = (false, false, 0.0);
        }
        let zieht = j.schirm_will && (j.boden || f.ueber < 3.0);
        j.schirm = if zieht { (j.schirm + DT / 0.9).min(1.0) } else { 0.0 };
        // ---- the air: from ahead even when it hangs still
        let kommt = einheit(v + vorn * (12.0 - tempo).max(0.0), vorn);
        let links = l.rot.rotate(Vec3::X);
        let up_p = einheit(up - kommt * up.dot(kommt), links.cross(kommt) * -1.0);
        let links_p = up_p.cross(kommt);
        let alpha = atan2(-kommt.dot(up), kommt.dot(vorn));
        let schiebt = clamp(kommt.dot(links), -1.0, 1.0);
        let q = 0.5 * rho * tempo * tempo * w.flaeche;
        // (near the ground the air under the wings carries a little more and costs less)
        let nah = stufe(11.0, 1.0, f.ueber);
        let ganz = 0.5 * (fluegel[0] + fluegel[1]);
        j.gelandet = j.hebel < 0.5 && tempo > 12.0 && (j.gelandet || j.boden && j.hebel < 0.4 && tempo < 1.3 * w.anflug);
        let ca = j.ca(alpha) * (0.15 + 0.85 * ganz) * (1.0 + 0.10 * nah) * if j.gelandet { 0.30 } else { 1.0 };
        let welle = 0.034 * stufe(0.88, 1.12, j.mach) * (1.0 - 0.25 * stufe(1.2, 1.9, j.mach));
        let (sa, _) = sincos(alpha);
        let abriss = if alpha.abs() > 0.6 { 1.6 * sa * sa } else { 0.0 };
        let cw = w.cw + welle + w.cw_fahrwerk * j.fahrwerk + w.cw_klappe * j.klappe + 0.004 * (1.0 - ganz) * 8.0 + w.induziert * ca * ca * (1.0 - 0.22 * nah) + abriss;
        let cw = if j.heck { cw + crate::fallschirm::WIDERSTAND } else { cw };
        let wind = q * cw + 0.5 * rho * tempo * tempo * w.schirm * j.schirm;
        let dicht = rho / 1.225;
        let druck = sqrt(sqrt(dicht)) * sqrt(dicht) * (1.0 + 0.26 * j.mach * j.mach).min(1.75);
        let mut schub = 0.0;
        for k in 0..2 {
            schub += motor[k] * (w.schub * (0.04 * f.dreht + 0.96 * j.gas[k]) + (w.schub_nb - w.schub) * j.nb[k]) * druck;
        }
        // (the reversers: once it has touched down and is to stop; at a walk back from a place without room to turn)
        j.rueckwaerts = w.umkehr > 0.0 && da && j.boden && c.vor < 0.0 && !c.bremse && j.hebel == 0.0 && tempo < 3.5 && j.kniet == 0.0;
        let kehrt = w.umkehr > 0.0 && da && j.boden && j.hebel < 0.05 && (j.rueckwaerts || tempo > 24.0 && (j.gelandet || c.bremse));
        j.schubumkehr = hin(j.schubumkehr, if kehrt { 1.0 } else { 0.0 }, DT / 0.9);
        if j.schubumkehr > 0.0 && tempo > 3.5 {
            schub -= (motor[0] + motor[1]) * w.umkehr * f.dreht * j.schubumkehr * stufe(8.0, 40.0, tempo);
        }
        // A propeller's thrust is limited by shaft power at speed.
        if let Some(leistung) = w.propeller {
            schub *= (leistung / (w.schub * tempo.max(1.0))).min(1.0);
        }
        let a = vorn * ((1.0 - s) * schub / masse) + up_p * (q * ca / masse) - kommt * (wind / masse) - links_p * (q * 1.1 * schiebt / masse);
        // ---- hovering: the fan ahead and the nozzle behind carry it and hold the speed the pilot shows; the nose goes round to the mark
        let voraus = einheit(Vec3::new(vorn.x, 0.0, vorn.z), VORN);
        let zur_seite = voraus.cross(Vec3::Y);
        let (a, neigt) = if s > 0.0 {
            let [schnell, rueck, quer, auf, ab] = SCHWEBE_TEMPO;
            let kraft = 0.5 * (motor[0] + motor[1]) * f.dreht;
            let nach_vorn = if !j.schweben { 2.0 * w.anflug } else if c.vor > 0.0 { schnell * c.vor.min(1.0) } else { rueck * c.vor.max(-1.0) };
            let steigt = if !j.schweben {
                2.0
            } else if c.bremse {
                auf
            } else if c.sinken {
                // (near the ground no faster than its legs like)
                -(1.2 + (ab - 1.2) * stufe(4.0, 22.0, f.ueber))
            } else {
                0.0
            };
            let d = voraus * nach_vorn + zur_seite * (quer * if j.schweben { clamp(c.seite, -1.0, 1.0) } else { 0.0 }) + Vec3::Y * steigt - v;
            let mut h = Vec3::new(d.x, 0.0, d.z) * 0.8;
            let hl = h.length();
            if hl > 4.6 {
                h = h * (4.6 / hl);
            }
            let mut trage = (G + clamp(1.6 * d.y, -5.0, 3.5)).min(1.30 * G * kraft);
            if j.boden && !hebt {
                // (it stands on its wheels: the engine idles)
                (h, trage) = (Vec3::ZERO, 0.25 * G * s);
            }
            (a * (1.0 - s) + (h + Vec3::Y * trage) * s, h)
        } else {
            (a, Vec3::ZERO)
        };
        j.last = a.dot(up) / G;
        j.laengs = (a - Vec3::new(0.0, G, 0.0)).dot(kommt);
        (j.alpha, j.tempo, j.steigt) = (alpha, tempo, v.y);
        // ---- where to: what the pilot shows, what the edge of the air and the ground make of it
        let mut ziel = if j.ziel == Vec3::ZERO { vorn } else { j.ziel };
        j.umkehr = false;
        if let Some(r) = j.raum {
            let (zu, heim) = r.rand(l.pos);
            if zu > 0.0 && da {
                // (gently round, the mark with it: the pilot sees where he goes)
                let heim = einheit(heim, VORN);
                if j.ziel.dot(heim) < 0.55 {
                    j.umkehr = true;
                    let seite = if j.ziel.cross(heim).y >= 0.0 { 1.0 } else { -1.0 };
                    let dreh = Quat::from_axis_angle(Vec3::Y, seite * (0.15 + 0.35 * zu).min(44.0 / tempo.max(80.0)) * DT);
                    j.ziel = dreh.rotate(j.ziel);
                    j.oben = dreh.rotate(j.oben);
                    ziel = j.ziel;
                }
            }
            let frei = r.decke - l.pos.y;
            if ziel.y > 0.0 && frei < 900.0 {
                ziel = einheit(Vec3::new(ziel.x, ziel.y.min(0.9 * (frei / 900.0).max(-0.1)), ziel.z), ziel);
            }
        }
        let landet = j.fahrwerk > 0.5 && tempo < 1.5 * w.anflug && f.ueber < 40.0 && v.y < 2.0;
        if landet && da {
            // (it does not sink faster than its legs take)
            let ab = -(0.95 + 0.27 * f.ueber.max(0.0)) / tempo.max(30.0);
            if ziel.y < ab {
                ziel = einheit(Vec3::new(ziel.x, ab * sqrt(ziel.x * ziel.x + ziel.z * ziel.z).max(0.2), ziel.z), ziel);
            }
        }
        // (a long tail just over the runway: the nose goes up as it gains height)
        if w.heck < 0.2 && da && j.hebel > 0.5 && !j.boden && f.ueber < 10.0 {
            let (hoechstens, _) = sincos((1.0 + 1.1 * f.ueber.max(0.0)) * GRAD);
            if ziel.y > hoechstens {
                ziel = einheit(Vec3::new(ziel.x, hoechstens * sqrt(ziel.x * ziel.x + ziel.z * ziel.z).max(0.2), ziel.z), ziel);
            }
        }
        // ---- its wheels on the ground?
        j.frei = if hart { 0 } else { (j.frei + 1).min(1000) };
        // (hovering a hand above the ground it is down: it settles instead of holding that height)
        j.boden = !hebt && j.auf_raedern() && (hart || s > 0.5 && f.ueber < 0.15 || j.boden && j.frei < if j.gelandet && s == 0.0 { 90 } else { 5 });
        f.luft = !j.boden && (f.ueber > 0.35 || j.frei > 5);
        j.haelt = !hebt && (!da && tempo < 25.0 || s > 0.5 && j.boden && tempo < 0.6 || da && c.bremse && tempo < 1.0 || da && tempo < 0.4 && j.hebel < 0.02 && !j.rueckwaerts || j.kniet > 0.0);
        // (it rolls back only as long as that is wanted)
        let zurueck = w.umkehr > 0.0 && da && !j.rueckwaerts && tempo < 3.5 && v.dot(vorn) < -0.02;
        j.rad += v.dot(vorn) * DT / self.bau.rolle_r;
        let g_welt = Vec3::new(0.0, -G, 0.0);
        let mut v_neu = v + a * DT;
        let dreht;
        if j.boden || !hebt && j.auf_raedern() && f.ueber < 0.3 && tempo < 30.0 {
            // ---- rolling
            let flach = einheit(Vec3::new(vorn.x, 0.0, vorn.z), VORN);
            let wunsch = Vec3::new(ziel.x, 0.0, ziel.z);
            let ab = if c.seite != 0.0 {
                // (by the keys; the mark goes round with it)
                -clamp(c.seite, -1.0, 1.0) * 2.0
            } else if wunsch.length() > 0.2 && da {
                atan2(flach.cross(wunsch).y, flach.dot(wunsch))
            } else {
                0.0
            };
            let am_meisten = 0.62f64.min(tempo / w.kreis).min(4.2 / tempo.max(1.0));
            let kurve = clamp(1.3 * ab, -am_meisten, am_meisten);
            if c.seite != 0.0 && da {
                let q = Quat::from_axis_angle(Vec3::Y, kurve * DT);
                (j.ziel, j.oben) = (q.rotate(j.ziel), q.rotate(j.oben));
            }
            // (its wheels lead it round)
            if tempo > 0.5 {
                v_neu = Quat::from_axis_angle(Vec3::Y, kurve * DT).rotate(v_neu);
            }
            // (backwards at a walk, its engines blowing ahead)
            if j.rueckwaerts && j.schubumkehr >= 1.0 {
                let v = v_neu.dot(flach);
                v_neu = v_neu + flach * (hin(v, -2.0, 0.6 * DT) - v);
            }
            self.lenk = hin(self.lenk, clamp(atan2(4.5 * kurve, tempo.max(2.0)), -0.7, 0.7), 1.6 * DT);
            if j.kniet > 0.0 {
                (v_neu.x, v_neu.z) = (0.0, 0.0);
            } else if j.bremst || zurueck || !da {
                let ab = (if da { 4.1 } else { 2.2 } * DT).min(tempo);
                v_neu = v_neu - einheit(v, VORN) * ab;
            } else {
                // (the wheels roll, a little held)
                v_neu = v_neu - einheit(v, VORN) * (0.16 * DT).min(tempo);
            }
            // the nose: up when it is fast enough and wanted, else down on its wheel
            let nick = atan2(vorn.y, sqrt(vorn.x * vorn.x + vorn.z * vorn.z));
            let wirkt = stufe(0.72 * w.abheben, 0.98 * w.abheben, tempo);
            let hoch = da && ziel.y > 0.035 && j.hebel > 0.5 && wirkt > 0.0;
            let soll = if hoch { (atan2(ziel.y, sqrt(1.0 - ziel.y * ziel.y).max(0.1)) + 7.0 * GRAD).min(w.heck) * wirkt } else { 0.0 };
            let rate = if hoch { clamp(2.6 * (soll - nick), -0.05, 0.17 * ruder) } else if nick > 0.6 * GRAD { -0.075 } else { 0.0 };
            let gier = om.dot(up);
            let mut o = om + up * ((kurve - gier) * (9.0 * DT).min(1.0));
            if rate != 0.0 {
                let ist = -om.dot(links);
                o = o - links * ((rate - ist) * (14.0 * DT).min(1.0));
            }
            // (it does not lean out of a bend)
            let rollt = om.dot(vorn);
            o = o - vorn * (rollt * (5.0 * DT).min(1.0));
            dreht = o;
            j.roll = 0.0;
            j.ruder = [hin(j.ruder[0], if hoch { 0.6 } else if tempo > 25.0 && j.hebel < 0.3 { -1.0 } else { 0.0 }, 2.0 * DT), hin(j.ruder[1], 0.0, 2.0 * DT), hin(j.ruder[2], clamp(1.5 * kurve, -1.0, 1.0), 3.0 * DT)];
            j.grenze = false;
        } else {
            // ---- flying: what has to pull where
            let vorne = if landet { kommt } else { einheit(kommt + (vorn - kommt) * j.zielt, kommt) };
            // (to somewhere behind it round in a level bend, not over the ground's side)
            let ziel = {
                let (a, b) = (atan2(kommt.x, kommt.z), atan2(ziel.x, ziel.z));
                let um = game::camera::wrap_angle(b - a);
                if um.abs() > 1.35 && ziel.y.abs() < 0.8 && kommt.y.abs() < 0.8 {
                    let (s, co) = sincos(a + 1.35 * um.signum());
                    let flach = sqrt(1.0 - ziel.y * ziel.y);
                    Vec3::new(s * flach, ziel.y, co * flach)
                } else {
                    ziel
                }
            };
            let quer = ziel - vorne * ziel.dot(vorne);
            let weit = atan2(quer.length(), ziel.dot(vorne));
            let hin_zu = einheit(quer, up_p);
            // (how much the wings can give now)
            let q_frei = q.max(1.0);
            let a_wing = q_frei * j.ca(w.alpha) * ganz.max(0.1) / masse;
            let a_max = (w.g * G).min(a_wing + schub / masse * 0.4);
            let g_quer = g_welt - kommt * g_welt.dot(kommt);
            // (aiming the gun it follows more closely: the way lies below the nose, so the mark wanders up as it comes near)
            let dreh = ((2.1 + 1.9 * j.zielt) * weit).min(0.97 * a_max / tempo.max(40.0));
            let voll = sqrt((0.92 * a_max * a_max - g_quer.dot(g_quer)).max(0.0));
            let wunsch = hin_zu * (dreh * tempo).min(voll.max(0.25 * G)) - g_quer;
            let al = wunsch.length();
            // the way the wings have to lie: level for small pushes down, over only for large ones
            let eben_l = Vec3::Y - kommt * kommt.y;
            let eben_l = if eben_l.length() > 0.2 { einheit(eben_l, up_p) } else { up_p };
            let eben_s = eben_l.cross(kommt);
            let (hoch, seit) = (wunsch.dot(eben_l), wunsch.dot(eben_s));
            let hoch_l = if weit < 0.62 { hoch.max(0.42 * G) } else { hoch };
            let mut soll_up = einheit(eben_l * hoch_l + eben_s * seit, up_p);
            if landet && f.ueber < 14.0 {
                let k = stufe(14.0, 5.0, f.ueber);
                soll_up = einheit(soll_up + (eben_l - soll_up) * (0.9 * k), eben_l);
            }
            let phi = atan2(up_p.cross(soll_up).dot(kommt), up_p.dot(soll_up));
            // ---- roll: as fast as the air over the surfaces lets it
            let greift = (q / w.flaeche / 9000.0).clamp(0.0, 1.0);
            let greift = greift * (2.0 - greift) * ruder;
            let p_max = w.rollen * greift * (1.0 - 0.45 * stufe(0.2, w.alpha, alpha));
            let von_hand = da && c.seite != 0.0;
            let p_soll = if von_hand { clamp(c.seite, -1.0, 1.0) * p_max } else if da { clamp(3.6 * phi, -p_max, p_max) } else { 0.25 * j.roll };
            // (a torn wing pulls to its side)
            let schief = 3.4 * (fluegel[1] - fluegel[0]) * greift.max(0.15);
            let p_soll = if tot || fluegel[0].min(fluegel[1]) <= 0.0 { 2.4 * if fluegel[0] < fluegel[1] { -1.0 } else { 1.0 } } else { p_soll - schief };
            j.roll = hin(j.roll, p_soll, (3.0 + 13.0 * greift) * DT);
            // ---- pull: the angle that gives this lift
            let a_n = if tot {
                0.0
            } else if phi.abs() > 1.35 && weit > 0.3 {
                0.4 * G
            } else {
                wunsch.dot(up_p)
            };
            let a_n = a_n.clamp(-2.6 * G, w.g * G) - schub / masse * sa;
            let ca_soll = a_n * masse / (q_frei * (0.15 + 0.85 * ganz).max(0.1));
            let hoechst = if landet && f.ueber < 6.0 { (13.5 * GRAD).min(w.heck + 1.5 * GRAD) } else { w.alpha };
            let a_soll = if tot { 0.0 } else { j.winkel(ca_soll.min(3.0)).clamp(-9.0 * GRAD, hoechst) };
            j.grenze = a_soll >= hoechst - 0.01 || al >= 0.98 * w.g * G;
            let rate = w.nicken * (0.25 + 0.75 * greift);
            let schritt = clamp((a_soll - alpha) * 6.5, -1.15 * rate, rate);
            let a_neu = alpha + schritt * DT;
            // ---- so it points: the air it will have, the wings rolled on, the nose at its angle, no slip
            let v_dann = v_neu + g_welt * DT;
            let t_dann = v_dann.length();
            let kommt2 = einheit(v_dann + vorn * (12.0 - t_dann).max(0.0), vorn);
            let (s, co) = sincos(j.roll * DT);
            let u = up_p * co - links_p * s;
            let u = einheit(u - kommt2 * u.dot(kommt2), up_p);
            let (s, co) = sincos(a_neu);
            let (f2, u2) = (kommt2 * co + u * s, u * co - kommt2 * s);
            let l2 = u2.cross(f2);
            let (s, co) = sincos(schiebt * (1.0 - 4.0 * DT));
            let (f3, l3) = (f2 * co - l2 * s, l2 * co + f2 * s);
            let soll = aus_achsen(l3, u2, f3);
            let mut q = soll.mul(l.rot.conjugate());
            if q.w < 0.0 {
                q = Quat::new(-q.x, -q.y, -q.z, -q.w);
            }
            let o = q.to_scaled_axis() * (1.0 / DT);
            let ol = o.length();
            let fliegt = if ol > 6.0 { o * (6.0 / ol) } else { o };
            // (hovering it stands level, leans a little where it is going, and turns its nose to the mark)
            let s = j.senkrecht;
            dreht = if s > 0.0 {
                let wunsch = Vec3::new(j.ziel.x, 0.0, j.ziel.z);
                let um = if da && wunsch.length() > 0.2 { clamp(1.7 * atan2(voraus.cross(wunsch).y, voraus.dot(wunsch)), -0.85, 0.85) * ruder * stufe(60.0, 25.0, tempo) } else { 0.0 };
                let (sn, cn) = sincos(clamp(0.03 - 0.035 * neigt.dot(voraus), -0.15, 0.18));
                let f3 = voraus * cn + Vec3::Y * sn;
                let u3 = einheit(Vec3::Y - f3 * f3.y, Vec3::Y);
                let (sr, cr) = sincos(clamp(0.05 * neigt.dot(zur_seite), -0.2, 0.2));
                let u4 = u3 * cr + zur_seite * sr;
                let u4 = einheit(u4 - f3 * u4.dot(f3), u3);
                let mut q = aus_achsen(u4.cross(f3), u4, f3).mul(l.rot.conjugate());
                if q.w < 0.0 {
                    q = Quat::new(-q.x, -q.y, -q.z, -q.w);
                }
                let o = q.to_scaled_axis() * 2.6;
                let ol = o.length();
                j.roll *= 1.0 - s;
                fliegt * (1.0 - s) + (if ol > 1.1 { o * (1.1 / ol) } else { o } + Vec3::Y * um) * s
            } else {
                fliegt
            };
            j.ruder = [hin(j.ruder[0], clamp(2.2 * schritt + 0.6 * a_neu, -1.0, 1.0), 4.0 * DT), hin(j.ruder[1], clamp(0.5 * p_soll / w.rollen.max(0.1) + 0.12 * (p_soll - j.roll), -1.0, 1.0), 6.0 * DT), hin(j.ruder[2], clamp(-2.0 * schiebt, -1.0, 1.0), 4.0 * DT)];
        }
        // ---- does it fly into something in this step?
        let weg = v_neu * DT;
        let lang = weg.length();
        let d = weg * (1.0 / lang.max(1e-9));
        j.bis_boden = 1.0e3;
        let mut schlaegt: Option<(Vec3, Vec3)> = None;
        if aussen {
            if l.pos.y + 0.5 < j.grund {
                schlaegt = Some((Vec3::new(l.pos.x, j.grund, l.pos.z), Vec3::Y));
            }
            if v.y < -1.0 {
                j.bis_boden = (f.ueber / -v.y).max(0.0);
            }
        } else if tempo > 12.0 {
            // (the nose, the middle, both tips)
            let sp = self.bau.luft.as_ref().and_then(|x| x.jet.as_ref()).map_or(Vec3::new(5.4, 2.3, -2.0), |x| x.spitze);
            let bug = self.bau.mitte + Vec3::new(0.0, 0.0, self.bau.halb.z + 1.6);
            for (k, p) in [bug, self.bau.mitte, sp, Vec3::new(-sp.x, sp.y, sp.z)].into_iter().enumerate() {
                let o = l.transform_point(p);
                let weiter = if k == 0 && !j.boden { 2.5 * tempo } else { 0.0 };
                let Some((_, h)) = sim.world().ray_cast(o, d, 1.15 * lang + 0.2 + weiter, &filter) else { continue };
                // (the wall at the map's edge is for those on the ground)
                if j.raum.is_some() && (land.is_none() && flugplatz::draussen(h.point.x, h.point.z) || land.is_some() && crate::land_boden::am_rand(h.point)) {
                    continue;
                }
                let zu = -v.dot(h.normal);
                if k == 0 {
                    j.bis_boden = h.t / tempo;
                }
                if h.t < 1.15 * lang + 0.2 && zu > if j.auf_raedern() && h.normal.y > 0.7 { 9.0 } else { 5.0 } {
                    schlaegt = Some((h.point, h.normal));
                    break;
                }
            }
        }
        // ---- a wing tip on the ground
        if !j.boden && f.ueber < 6.0 && !aussen && tempo > 12.0 {
            let sp = self.bau.luft.as_ref().and_then(|x| x.jet.as_ref()).map_or(Vec3::new(5.4, 2.3, -2.0), |x| x.spitze);
            for (k, x) in [sp.x, -sp.x].into_iter().enumerate() {
                let p = l.transform_point(Vec3::new(x, sp.y, sp.z));
                if sim.world().ray_cast(p + Vec3::new(0.0, 3.0, 0.0), -Vec3::Y, 3.0, &filter).is_some() {
                    self.fluegel_schaden(k, 0.9 * DT);
                }
            }
        }
        // (water is as hard as the ground at that speed)
        if let (None, Some(s), true) = (schlaegt, wasser, tempo > 20.0) {
            if l.pos.y + weg.y < s + 0.2 {
                schlaegt = Some((Vec3::new(l.pos.x, s, l.pos.z), Vec3::Y));
            }
        }
        // (into the crowns of a region's wood)
        if schlaegt.is_none() && land.is_some() && !aussen && !j.boden && tempo > 20.0 && l.pos.y + 0.5 < j.grund && flugplatz::draussen(l.pos.x, l.pos.z) {
            let y = crate::munster::fern(land, l.pos.x, l.pos.z);
            if j.grund > y + 5.0 {
                schlaegt = Some((Vec3::new(l.pos.x, y, l.pos.z), Vec3::Y));
            }
        }
        if let Some((o, n)) = schlaegt {
            self.zerschellen(sim, &mut f, &mut j, o, n, aussen);
            f.jet = Some(j);
            self.flug = Some(f);
            return;
        }
        // (the wall at the map's edge does not hold it, nor does the ground it flies over; near it its body is there)
        let rand = land.is_none() && j.raum.is_some() && (l.pos.x - flugplatz::platz(l.pos.x)).abs().max(l.pos.z.abs()) > crate::munster::HALB - 60.0;
        // (what is left of it never goes through anything that is there)
        let fest = (f.ueber < 12.0 || tot) && !aussen && !(rand && f.ueber > 1.2);
        if self.deck.is_empty() {
            sim.set_layers(self.koerper, EBENE_PANZER, if fest { EBENE_WELT | EBENE_TUER | EBENE_AUTO | EBENE_PANZER | EBENE_LADUNG } else { 0 });
        }
        f.vorher = v_neu - Vec3::new(0.0, G * DT, 0.0);
        sim.set_velocity(self.koerper, v_neu, dreht);
        let (fw, offen) = (j.fahrwerk, j.boden && tempo < 8.0);
        let (ru, al, kl, rad) = (j.ruder, j.alpha, j.klappe, j.rad);
        f.jet = Some(j);
        self.flug = Some(f);
        if !offen && da {
            self.offen = false;
        }
        self.jet_gelenke(fw, ru, al, kl, rad);
    }

    /// the gun is fixed: the whole aircraft aims.  While it fires, or while somebody is before it near the mark, the nose goes there instead of
    /// its way
    pub(crate) fn jet_zielt(&mut self, sim: &Simulation, ziele: &[crate::beschuss::Ziel], feuert: bool) {
        let starr = !self.waffen.is_empty() && self.waffe().rohrwaffe();
        let (o, nr, seit) = (self.lage(sim).pos, self.nr, self.seit);
        let Some(j) = self.flug.as_mut().and_then(|f| f.jet.as_mut()) else { return };
        let davor = || ziele.iter().enumerate().any(|(i, z)| {
            let d = z.wanne_mitte() - o;
            let l = d.length();
            i != nr && !z.wrack && l < 2200.0 && l > 30.0 && d.dot(j.ziel) > 0.975 * l
        });
        let will = starr && !j.boden && (feuert || seit < 1.2 || davor());
        j.zielt = hin(j.zielt, if will { 1.0 } else { 0.0 }, 1.6 * DT);
        j.schacht = (j.schacht - DT).max(0.0);
    }

    pub(crate) fn fluegel_schaden(&mut self, seite: usize, s: f64) {
        for (m, t) in self.bau.module.iter().zip(self.schaden.teile.iter_mut()) {
            if m.teil == Teil::Fluegel && usize::from(m.lo.x + m.hi.x < 0.0) == seite {
                *t = (*t - s).max(0.0);
            }
        }
    }

    /// it ends here: at `o` in the ground, a house, a wood
    fn zerschellen(&mut self, sim: &mut Simulation, f: &mut crate::flug::Flug, j: &mut Jet, o: Vec3, n: Vec3, aussen: bool) {
        let v = j.vorher.1;
        let flach = Vec3::new(v.x, 0.0, v.z);
        let hin = einheit(flach, VORN);
        let mut p = o + n * 0.4;
        if !aussen {
            let von = o + n * 2.0 + Vec3::new(0.0, 3.0, 0.0);
            p.y = sim.world().ray_cast(von, -Vec3::Y, 400.0, &Filter::mask(EBENE_WELT)).map_or(p.y, |(_, h)| h.point.y);
            // (on the water: it goes down from there)
            p.y = self.wasser.spiegel.map_or(p.y, |s| p.y.max(s - 0.4));
        }
        let rot = Quat::from_axis_angle(Vec3::Y, atan2(hin.x, hin.z));
        sim.set_iso(self.koerper, Iso::new(p + rot.rotate(self.bau.mitte) + Vec3::new(0.0, 0.05, 0.0), rot));
        let weiter = if n.y > 0.6 && !aussen { hin * (0.07 * flach.length()).min(13.0) } else { Vec3::ZERO };
        sim.set_velocity(self.koerper, weiter, Vec3::ZERO);
        sim.set_layers(self.koerper, EBENE_PANZER, EBENE_WELT | EBENE_TUER | EBENE_AUTO | EBENE_PANZER | EBENE_LADUNG);
        (j.liegt, j.fahrwerk, j.unten, j.boden) = (aussen, 1.0, true, true);
        (j.gas, j.nb, j.schirm) = ([0.0; 2], [0.0; 2], 0.0);
        (f.vorher, f.aufprall, f.ueber, f.luft) = (weiter, 60.0, 0.0, false);
        self.schaden.struktur = 0.0;
    }

    /// the joints that only it has: their stand from its state (FAHRZEUG.md: nutzen "jet")
    fn jet_gelenke(&mut self, fahrwerk: f64, ruder: [f64; 3], alpha: f64, klappe: f64, rad: f64) {
        let [nick, roll, gier] = ruder;
        let bau = self.bau.clone();
        // (slow in the air: they droop)
        let haengt = self.jet().map_or(0.0, |j| 0.40 * fahrwerk * stufe(135.0, 95.0, j.tempo) * stufe(20.0, 50.0, j.tempo));
        let dreht = self.flug.as_ref().map_or(0.0, |f| f.dreht);
        let gas = self.jet().map_or([0.0; 2], |j| j.gas);
        // (its legs under the floor, as far as it has let itself down)
        let kniet = self.jet().map_or(0.0, |j| j.kniet) * bau.luft.as_ref().map_or(0.0, |f| f.kniet);
        let bein = |n: &str| bau.gelenke.iter().find(|g| g.name == n).map_or(1.0, |g| g.bis);
        let umkehr = self.jet().map_or(0.0, |j| j.schubumkehr);
        let s = self.jet().map_or(0.0, |j| j.senkrecht);
        // (two rudders and no brake beside them: these turn outwards against each other)
        let ruder_bremst = bau.gelenke.iter().any(|g| g.name == "seitenruder links") && !bau.gelenke.iter().any(|g| g.name.starts_with("luftbremse"));
        let mut motoren = bau.module.iter().zip(&self.schaden.teile).filter(|(m, _)| m.teil == Teil::Motor);
        // (weapon bays: their doors open while the seeker takes its target, and for the moment after something fell out of them)
        let schacht = !self.waffen.is_empty() && !self.waffe().rohrwaffe() && self.flug.as_ref().is_some_and(|f| f.luft) && (self.jet().is_some_and(|j| j.schacht > 0.0) || self.fang.is_some_and(|f| f.1 >= 0.2 * crate::panzer::FANG));
        for (g, w) in bau.gelenke.iter().zip(self.gelenke.iter_mut()).filter(|(g, _)| g.nutzen == crate::bauart::Nutzen::Jet) {
            let links = if g.name.ends_with("links") { 1.0 } else { -1.0 };
            let n = g.name.as_str();
            *w = if n.starts_with("propeller ") {
                if motoren.next().is_some_and(|(_, t)| *t > 0.0) {
                    let leistung = gas[usize::from(g.ort.x < 0.0)];
                    game::camera::wrap_angle(*w + g.tempo * dreht * (0.45 + 0.55 * leistung) * DT)
                } else {
                    *w
                }
            } else if n.starts_with("landeklappe ") {
                g.bis * haengt * 2.5
            } else if n.starts_with("querruder ") {
                g.bis * links * roll
            } else if n.starts_with("hoehenruder ") {
                -g.bis * nick
            } else if n.starts_with("rad ") {
                let faktor = if n == "rad bug" { bau.luft.as_ref().map_or(1.0, |f| bau.rolle_r / f.rolle_r_b) } else { 1.0 };
                game::camera::wrap_angle(rad * faktor)
            } else if n.starts_with("bein") {
                // (a leg of several tubes: each goes its share)
                let ganz = if n.contains("bug") { bein("bein bug") } else { g.bis };
                g.bis * (1.0 - stufe(0.28, 1.0, fahrwerk)).max(kniet / ganz.max(1e-6))
            } else if n.starts_with("kolben") {
                // (a strut that carries nothing any more goes out)
                g.bis * (2.2 * (1.0 - stufe(0.28, 1.0, fahrwerk))).min(1.0)
            } else if n.starts_with("klappe haupt") {
                // (the large doors under the wheels: open only while the legs move)
                g.bis * stufe(0.0, 0.22, fahrwerk) * (1.0 - stufe(0.84, 1.0, fahrwerk))
            } else if n == "kuppel" {
                // (the dome with the aerial, by the generators of its engines)
                game::camera::wrap_angle(*w + g.tempo * dreht * DT)
            } else if n.starts_with("klappe") {
                g.bis + (g.ruhe - g.bis) * stufe(0.0, 0.30, fahrwerk)
            } else if n.starts_with("umkehr ") {
                g.bis * umkehr
            } else if n == "geblaesetor" || n.starts_with("hilfstor ") || n.starts_with("duesentor ") {
                g.bis * stufe(0.0, 0.40, s)
            } else if n.starts_with("duese ") {
                // (its three pieces turn together: the doors first)
                g.bis * ((s - 0.25) / 0.75).clamp(0.0, 1.0)
            } else if n.starts_with("canard") {
                g.bis * nick
            } else if n.starts_with("flaperon") {
                g.bis * clamp(haengt - 0.65 * nick + links * roll, -1.0, 1.0)
            } else if n.starts_with("vorfluegel") {
                g.bis * stufe(0.06, 0.30, alpha)
            } else if n.starts_with("seitenruder") {
                g.bis * if ruder_bremst { clamp(gier + 0.8 * links * klappe, -1.0, 1.0) } else { gier }
            } else if n.starts_with("luftbremse") {
                g.bis * klappe
            } else if n.starts_with("schachttor ") {
                hin(*w, if schacht { g.bis } else { g.ruhe }, g.tempo * DT)
            } else {
                continue;
            };
        }
    }

    /// the pilot's eye (his head turned to the mark), the camera behind the aircraft: calm, level with the horizon, the aircraft a little below
    pub(crate) fn ansicht_jet(&self, sim: &Simulation) -> Option<game::View> {
        let j = self.jet()?;
        let l = self.lage(sim);
        if let Some(v) = self.ansicht_pult(&l) {
            return Some(v);
        }
        let vorn = l.rot.rotate(VORN);
        let (ziel, oben) = if j.ziel == Vec3::ZERO { (einheit(Vec3::new(vorn.x, 0.0, vorn.z), VORN), Vec3::Y) } else { (if j.selbst { j.schau } else { j.ziel }, j.oben) };
        if self.platz != Platz::Kommandant {
            let eye = l.transform_point(self.bau.luft.as_ref().map_or(Vec3::ZERO, |f| f.pilot));
            // (in the cockpit's own frame: his head goes as far as a head goes)
            // (the autopilot flies: he looks ahead, only a little where it turns)
            let w = crate::panzer::im_rumpf(&l, ziel).map(|w| if j.selbst { 0.3 * w } else { w });
            let (gier, hoch) = (clamp(w[0] + j.umsehen[0], -2.3, 2.3), clamp(w[1] + j.umsehen[1], -0.75, 1.25));
            // (a little down: the glass in the middle, the panel below)
            let hoch = hoch - 0.06;
            let q = l.rot.mul(crate::panzer::dreh([gier, hoch]));
            return Some(game::View { eye, forward: q.rotate(VORN), up: q.rotate(Vec3::Y) });
        }
        let rechts = ziel.cross(oben);
        let q = Quat::from_axis_angle(oben, j.umsehen[0]).mul(Quat::from_axis_angle(rechts, j.umsehen[1]));
        let (f, up) = (q.rotate(ziel), q.rotate(oben));
        // (faster: a little farther behind)
        let weit = j.abstand + 2.6 * stufe(60.0, 260.0, j.tempo) + 1.6 * 0.5 * (j.nb[0] + j.nb[1]);
        let um = l.transform_point(Vec3::new(0.0, 2.2, -1.0)) + up * (0.21 * weit);
        let mut eye = um - f * weit;
        let land = j.raum.and_then(|r| r.land);
        let fest = land.is_some() && self.unten.is_none();
        if j.raum.is_some() && !fest && flugplatz::draussen(eye.x, eye.z) {
            eye.y = eye.y.max(crate::munster::fern(j.raum.and_then(|r| r.land), eye.x, eye.z) + 1.5);
        } else if let Some((_, h)) = sim.world().ray_cast(um, -f, weit + 0.6, &Filter::mask(EBENE_WELT | EBENE_TUER)) {
            if !flugplatz::draussen(h.point.x, h.point.z) || j.raum.is_none() || fest {
                eye = um - f * (h.t - 0.6).max(1.0);
            }
        }
        Some(game::View { eye, forward: f, up })
    }

    /// where a bomb that leaves now without a target comes down (its place, the seconds until then)
    pub fn bombe_faellt(&self, sim: &Simulation) -> Option<(Vec3, f64)> {
        let l = self.lage(sim);
        let (mut p, mut v) = (l.pos, sim.velocity(self.koerper)?.0);
        let raum = self.jet()?.raum;
        let dt = 0.1;
        for k in 0..400 {
            let n = p + v * dt - Vec3::new(0.0, 0.5 * G * dt * dt, 0.0);
            let d = n - p;
            let lang = d.length().max(1e-9);
            if let Some(r) = raum.filter(|_| flugplatz::draussen(n.x, n.z)) {
                let h = crate::munster::fern(r.land, n.x, n.z);
                if n.y < h {
                    return Some((Vec3::new(n.x, h, n.z), k as f64 * dt));
                }
            } else if let Some((_, h)) = sim.world().ray_cast(p, d * (1.0 / lang), lang, &Filter::mask(EBENE_WELT | EBENE_TUER)) {
                return Some((h.point, (k as f64 + h.t / lang) * dt));
            }
            p = n;
            v.y -= G * dt;
        }
        None
    }
}

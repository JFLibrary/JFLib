// panzer -- (Munster) a tank: a tracked vehicle the player can climb into, or that its own crew drives (panzer_ki.rs).  Which one it is and
// what it can do says bauart.rs; who meets whom with what, gefecht.rs.  Nothing of the story knows it; tanks are there only after
// Spiel::panzer_aufstellen (the window calls it in the whole town), so every scripted play stays as it was.
//
//   Panzer       its state: the hull's body, two tracks with their road wheels, the turret, the gun, the hatch, the aerials, what is broken
//   vor_schritt  before the physics' step: what the driver wants, the springs, the tracks' grip on the ground, the turret, the guns
//   nach_schritt after it: what follows the hull (the aerials swing, a parked tank comes to rest)
//   Stand        what a picture needs, mixed between two ticks (src/bild_panzer.rs)
//   kettenweg, glieder   where the links of a track lie for the wheels' heights of the moment, and those of a torn one
//
// The seats (2026-12-17).  Who sits where is who the player is: the driver looks out of his visor and has the bow machine gun where there is
// one, the gunner looks through the sight beside the gun, turns the turret and fires the gun and the machine gun beside it, the
// commander stands in the hatch (the camera behind the tank) and leaves the turret alone.  The driver and the commander drive it; the
// gunner does not: his keys (W A S D) are the turret's and the gun's, the tank rolls out.  The turret turns as fast as the real one's
// motor let it, the finer the sight the slower, and only while a key is held; the sight is fixed to the gun.  Where there is a bow machine
// gun the driver's seat has a second eye: the wheel changes between the visor and that gun's own little telescope.
//
// A shell flies (gefecht.rs): its time and its drop are its own, and the marks of the sight are right for them.  Both guns and the
// sight stand beside each other: what is fired goes to the point the sight's middle shows.
//
// The frame is the model's (content/fahrzeuge/PANZER.md): front +z, +x left, the ground at y = 0, z = 0 the middle of the track
// on the ground.  The body's origin is Bauart::mitte in it.
//
// How it drives.  Each road wheel looks down with six rays (three along its rim, so that it climbs a kerb instead of jumping onto
// it, on two lines across the track's width), its spring pushes the hull up, and what weight it carries is what its piece of track can
// hold: the track's own speed against the ground's gives the push forward, the slide to the side is held back, both together
// at most the grip times the weight.  Steering is the two tracks at different speeds; the hull turns against the tracks'
// scrubbing, so it turns less than the tracks would alone, as the real thing does.

use alloc::format;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::interact::Usable;
use game::{Entity, Pose, Transform, View, World};
use physics::math::{atan2, clamp, sincos, sqrt};
use physics::{BodyId, Filter, Iso, MassProps, Mat3, Quat, RigidBody, Shape, Simulation, Vec3};

use crate::anhaenger::Anhaenger;
pub use crate::bauart::ACHSEN;
use crate::bauart::{An, Antrieb, Bauart, Bewegung, Gelenk, Nutzen, Stabil, Teil};
use crate::beschuss::{strahl, Treff, Ziel};
use crate::flug::Flug;
use crate::spiel::{DT, REICHWEITE};
use crate::uhren::{messe, zaehle, Uhr};
use crate::umfeld::{Laut, LautArt};
use crate::waffen::{Flug as Flugart, Sucht, Waffe, WaffenStand};
use crate::welt::{EBENE_AUTO, EBENE_LEUTE, EBENE_PANZER, EBENE_TUER, EBENE_WELT};

/// a checksum over it
#[path = "panzer_summe.rs"]
mod summe;

pub const GRAD: f64 = core::f64::consts::PI / 180.0;

/// the grip along the track and across it
const GRIFF: f64 = 0.95;
const GRIFF_QUER: f64 = 0.55;
const BREMSE: f64 = 4.5;
const AUSROLLEN: f64 = 1.3;
/// the sideways pull a bend may have at speed (m/s²), how fast the turn builds up
const KURVE: f64 = 3.6;
const WENDEN_AUF: f64 = 1.6;
/// the tracks go this much faster against each other than the hull turns: they scrub
pub(crate) const SCHLUPF: f64 = 1.1;
/// how far a tyre holds across (its share of the weight)
const RAD_QUER: f64 = 0.80;

/// how far down and up the observer looks (all the way round to the sides)
pub const BEOBACHTER_HOCH: [f64; 2] = [-60.0 * GRAD, 60.0 * GRAD];
/// the bow machine gun's ball; its barrel in front of the ball's middle (how far a driver turns his head: sicht.rs)
pub const BUG_SEITE: f64 = 19.0 * GRAD;
pub const BUG_HOCH: [f64; 2] = [-10.0 * GRAD, 15.0 * GRAD];
const BUG_TEMPO: f64 = 1.5;
pub const BUG_ROHR: f64 = 0.30;
/// the height of the picture in that gun's own telescope (the real one shows 18 degrees, 1.8 times as large)
pub const KZF_FELD: f64 = 20.0 * GRAD;

/// how far a shell is followed
pub const WEIT: f64 = 2000.0;
/// what is nearer than this before the muzzles is fired at as if it were there (the sight stands up to a metre beside the gun: the shot
/// would leave it askew); an aircraft's weapons hang wide apart
const NAECHSTES: f64 = 7.0;
const NAECHSTES_LUFT: f64 = 30.0;
/// a direction as far as a rocket pod gives (to each side, up and down)
fn behaelter(l: &Iso, d: Vec3, seite: f64, hoch: f64) -> Vec3 {
    let q = im_rumpf(l, d);
    l.rot.rotate(dreh([clamp(q[0], -seite, seite), clamp(q[1], -hoch, hoch)]).rotate(VORN))
}

/// so far off its rail (a cosine) a guided missile still turns to where the sight looks
const SCHIENE: f64 = 0.80;

/// seconds to put a new belt into a machine gun, its spread (rad), how far it fires
pub const GURTZEIT: f64 = 4.5;
const MG_STREUT: f64 = 0.0016;
pub const MG_WEIT: f64 = 900.0;
const MG_WUCHT: f64 = 9.0;

/// the hatch opens or shuts in this time (s)
const LUKE_ZEIT: f64 = 0.7;
/// loads of smoke aboard, seconds between two
pub const NEBEL_LADUNGEN: u8 = 3;
pub const NEBEL_PAUSE: f64 = 9.0;
/// so long a target has to be held before a missile follows it (s)
pub const FANG: f64 = 1.2;
/// a torn track lies on the ground after this time
const KETTE_FAELLT: f64 = 0.7;

/// a road wheel
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rolle {
    /// its axle above (+) or below (-) its rest
    pub hub: f64,
    /// it carries weight
    pub traegt: bool,
}

/// a track
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Kette {
    /// its speed (m/s, forwards +), how far it has run
    pub tempo: f64,
    pub weg: f64,
    pub rollen: [Rolle; ACHSEN],
}

/// what the player wants of it in a tick
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Befehl {
    /// -1 back .. 1 forward, -1 left .. 1 right: the tank's way, at the gunner's seat the gun (forward is up)
    pub vor: f64,
    pub seite: f64,
    pub bremse: bool,
    /// the gun (a press), the machine gun of the seat (held)
    pub feuer: bool,
    pub mg: bool,
    /// the mouse's way this tick (radians: right and down positive; the driver's), the wheel's notches (the gunner's sight)
    pub blick: [f64; 2],
    pub zoom: f64,
    /// another seat
    pub platz: Option<Platz>,
    /// the trigger held (an automatic cannon), another weapon
    pub halten: bool,
    pub waffe: Option<u8>,
    /// a helicopter: down (`bremse` is up); where the camera behind it looks from and to
    pub sinken: bool,
    pub auge: Option<View>,
    /// the smoke launchers; the other way of working: the howitzer's map (b)
    pub nebel: bool,
    pub arbeit: bool,
    /// hook on, let go; lay the bridge, take it up
    pub kuppeln: bool,
    /// (a jet in the air) its gear
    pub auf: bool,
    /// an engineers' tank: the key for its clearing line, held (raeumschnur.rs)
    pub schnur: bool,
    /// a crane's operator: its boom out (1) or in, what hangs on its hook turned to the left (1) or right (kran.rs)
    pub kran: [f64; 2],
    /// at the screen of a head on a mast: the thermal picture, or the other one again (mast.rs)
    pub waerme: bool,
    /// (a floating bridge's link) left and right move it sideways instead of turning it
    pub quer: bool,
}

/// who the player is
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Platz {
    Fahrer,
    Richtschuetze,
    #[default]
    Kommandant,
    /// he stands on the bed of a light car and looks round, field glasses in his hand (fernglas.rs), or sits at the screen of the head on the
    /// roof (mast.rs); the crew drives as he says.  Only where the model's file names the place of his eyes (Bauart::beobachter)
    Beobachter,
}

impl Platz {
    /// in the order of their keys (F1, F2, F3, F4)
    pub const ALLE: [Platz; 4] = [Platz::Fahrer, Platz::Richtschuetze, Platz::Kommandant, Platz::Beobachter];

    pub fn nr(self) -> usize {
        self as usize
    }
}

/// a machine gun's belt
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mg {
    pub gurt: u32,
    pub vorrat: u32,
    /// seconds until the new belt is in (0: ready), until the next shot
    pub laedt: f64,
    naechster: f64,
}

impl Mg {
    fn voll(b: &Bauart) -> Mg {
        Mg { gurt: b.w.gurt, vorrat: b.w.mg_vorrat, laedt: 0.0, naechster: 0.0 }
    }

    /// a tick with the trigger held or not -> a shot falls
    fn tick(&mut self, b: &Bauart, abzug: bool) -> bool {
        // (what is over of a tick counts for the next shot)
        self.naechster = (self.naechster - DT).max(-DT);
        if self.laedt > 0.0 {
            self.laedt = (self.laedt - DT).max(0.0);
            if self.laedt == 0.0 {
                let n = self.vorrat.min(b.w.gurt);
                (self.gurt, self.vorrat) = (n, self.vorrat - n);
            }
            return false;
        }
        if self.gurt == 0 {
            if self.vorrat > 0 {
                self.laedt = GURTZEIT;
            }
            return false;
        }
        if !abzug || self.naechster > 0.0 {
            return false;
        }
        self.gurt -= 1;
        self.naechster += 1.0 / b.w.mg_tempo;
        true
    }
}

/// a machine gun's bullet
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kugel {
    /// which one it is (1 the first)
    pub nr: u32,
    pub bug: bool,
    pub von: Vec3,
    pub richtung: Vec3,
    /// how far it goes, what it meets there
    pub weit: f64,
    pub treffer: Option<(Vec3, Vec3)>,
    /// that is a tank's armour: it glances off
    pub stahl: bool,
    /// a tracer
    pub leucht: bool,
}

/// the bullets a picture may still have to show (both guns fire 28 a second)
pub const KUGELN: usize = 8;

/// the last shell that left the gun (gefecht.rs lets it fly)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Schuss {
    /// which one it is (1 the first)
    pub nr: u32,
    pub muendung: Vec3,
    pub richtung: Vec3,
    /// its calibre (mm), how it flies
    pub kaliber: f64,
    pub flug: Flugart,
}

/// what its crew wants of it in a tick (panzer_ki.rs)
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Auftrag {
    pub vor: f64,
    pub seite: f64,
    pub bremse: bool,
    /// the gun goes there: to the left in the hull's frame, up
    pub richten: Option<[f64; 2]>,
    pub feuer: bool,
    pub mg: bool,
    /// another weapon; a helicopter: up (1), down (-1)
    pub waffe: Option<u8>,
    pub hoch: i8,
    /// smoke; a howitzer's place to fire at
    pub nebel: bool,
    pub bogen: Option<Vec3>,
    /// the observation head's mast out (mast.rs): where its observer looks, to the left of the car's bearing (rad)
    pub mast: Option<f64>,
}

/// whose hands are on it
#[derive(Clone, Copy, Debug)]
pub enum Hand<'a> {
    Niemand,
    Spieler(&'a Befehl),
    Besatzung(&'a Auftrag),
}

/// how a tank ends
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ende {
    /// knocked out, given up
    Beschaedigt,
    Ausgebrannt,
}

/// the end under way and after it
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Untergang {
    pub ende: Ende,
    /// seconds since it began
    pub seit: f64,
    /// the ammunition goes up: after some flames from the hatches the turret flies
    pub knall: bool,
    /// it is the wreck by now
    pub wrack: bool,
    /// the turret (a helicopter's tail) lies somewhere else: its body
    pub turm_ab: Option<BodyId>,
    /// a helicopter that is still coming down
    pub stuerzt: bool,
}

/// what the crew mends
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flick {
    Kette(usize),
    /// a part by its number in Bauart::module
    Modul(usize),
}

/// what is left of it
#[derive(Clone, Debug, PartialEq)]
pub struct Schaden {
    /// the whole tank: 1 .. 0
    pub struktur: f64,
    /// the parts of Bauart::module: 1 .. 0
    pub teile: Vec<f64>,
    /// the tracks: 0 whole, else the seconds since they tore
    pub kette: [f64; 2],
    /// for the picture: 0 on its wheels .. 1 on the ground
    pub liegt: [f64; 2],
    /// the flat tyres, a bit for each (left and right by turns, from the front)
    pub reifen: u16,
    /// seconds it has been burning (0: it is not), what is left to put that out with
    pub brennt: f64,
    pub loescher: u8,
    /// what is being mended: the seconds left, all of them
    pub flickt: Option<(Flick, f64, f64)>,
    /// the ammunition behind the doors has gone
    pub abgeblasen: bool,
    pub ende: Option<Untergang>,
}

impl Schaden {
    fn heil(b: &Bauart) -> Schaden {
        Schaden { struktur: 1.0, teile: alloc::vec![1.0; b.module.len()], kette: [0.0; 2], liegt: [0.0; 2], reifen: 0, brennt: 0.0, loescher: b.w.loescher, flickt: None, abgeblasen: false, ende: None }
    }
}

/// a bridge layer at work: nothing; the bridge goes out and down; the arm goes out to one that lies; it comes up and home
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Legen {
    Nichts,
    Ab,
    Holen,
    Auf,
}

#[derive(Clone, Debug)]
pub struct Panzer {
    pub platz: Platz,
    /// the sight's step of ZOOM, its magnification now (it glides)
    pub stufe: usize,
    pub zoom: f64,
    /// the driver's view and the bow machine gun in the hull: to the left, up
    pub kopf: [f64; 2],
    pub bug: [f64; 2],
    /// its weapons as they stand (Werte::waffen), the one chosen, the machine guns beside the gun and in the bow
    pub waffen: Vec<WaffenStand>,
    pub wahl: usize,
    pub mg: [Mg; 2],
    pub kugeln: [Option<Kugel>; KUGELN],
    /// the last of them the map has looked at
    pub gesehen: u32,
    geschossen: u32,
    pub bau: Arc<Bauart>,
    /// its number among the tanks, on whose side it fights
    pub nr: usize,
    pub seite: u8,
    /// which tank this is of all that ever stood there (the picture forgets the marks of the one before)
    pub geburt: u32,
    pub schaden: Schaden,
    /// the driver looks through the bow machine gun's telescope
    pub kzf: bool,
    /// where the gun points in the world (a stabilised one stays there)
    halten: Option<Vec3>,
    /// a shell leaves the gun in this tick: from where, which way
    pub abschuss: Option<(Vec3, Vec3, Option<usize>)>,
    /// the target a guided missile has before it: which one, how long it has been held (s)
    fang_uhr: u64,
    pub fang: Option<(usize, f64)>,
    /// the point its sight shows: a missile without a target of its own flies there
    pub leitpunkt: Option<Vec3>,
    /// the howitzer's map: the place it fires at; the speed the next shell leaves with (0: the weapon's own)
    pub feuerleit: Option<Vec3>,
    pub abschuss_v: f64,
    /// the smoke launchers: loads left, seconds until the next one is in; thrown in this tick
    pub nebel: u8,
    pub nebel_laedt: f64,
    pub wirft: bool,
    /// the smoke there is (nebel.rs): nobody locks on to what is behind it
    pub wolken: Arc<crate::nebel::Nebelbild>,
    /// the bodies its wheels feel for, looked up together (fahrwerk.rs: `spueren`); nothing but a store: it changes no result
    pub(crate) nahe: physics::Nearby,
    /// what is heard of this tick
    pub laute: Vec<Laut>,
    /// what the Pegasus' crew tells the player in this tick (pegasus.rs)
    pub(crate) sagt: Option<&'static str>,
    /// the observation head on its mast (None: it has none; mast.rs)
    pub mast: Option<crate::mast::Mast>,
    pub koerper: BodyId,
    pub ding: Entity,
    /// a helicopter's flying (flug.rs); the camera behind it: its gun points where that looks
    pub flug: Option<Flug>,
    pub auge: Option<View>,
    /// left, right
    pub ketten: [Kette; 2],
    /// the speed and the turn the driver has asked for so far
    pub fahrt: f64,
    pub wende: f64,
    /// wheels: how far the steering is turned (radians, to the left)
    pub lenk: f64,
    /// how much the axles steered against the front ones follow it (1 at a walk, 0 fast; Bauart::gegen_bis)
    pub lenk_gegen: f64,
    /// what the ground lets its tyres hold (1: concrete), the player's handbrake with the steering held (0..1; fahrwerk.rs)
    pub griff_boden: f64,
    /// (a region: land_boden.rs) the land round it; no body is the ground under it now: how high one would touch something there
    pub land: Option<crate::flugplatz::Land>,
    pub unten: Option<f64>,
    /// (the region) how deep a crater the ground under it is, below 0: how high rubble lies there (m; land_spiel.rs)
    pub mulde: f64,
    /// (a region) it waits at the other airfield: no crew of its own takes it, it counts for no side in a fight
    pub ruht: bool,
    pub(crate) handbremse: f64,
    /// (tieflader.rs) no faster than this: on a low-loader's ramps and deck (m/s); so far its wheels go to the left and to the right with one on
    /// the saddle (-1 .. 1)
    pub(crate) schritt: f64,
    pub(crate) lenkt_bis: [f64; 2],
    /// how steeply it points up (the sine)
    pub(crate) steigt: f64,
    /// the foot is on the brake: that is on every wheel, the motor's and the others
    pub(crate) fussbremse: bool,
    /// how far askew its tail runs (radians, + to the left)
    pub(crate) schraeg: f64,
    /// where every joint stands (Bauart::gelenke), whether doors, ramp and hatches are open
    pub gelenke: Vec<f64>,
    pub offen: bool,
    /// it is put there with them open, also after a reset (kranplatz.rs)
    pub offen_da: bool,
    /// (drohnenkiste.rs) only its tail gate is open, for what is loaded there on foot
    pub klappe: bool,
    /// it has broken down for good: only the workshop mends that; it did so where it was put up, and does again after a reset (abschleppen.rs)
    pub panne: bool,
    pub(crate) panne_da: bool,
    /// (sanitaet.rs) its stretcher stays in: there is no room behind it
    pub trage_wartet: bool,
    /// Carrier and pose of this tied-down vehicle's physics body in the hold.
    pub(crate) fracht: Option<(usize, Iso)>,
    pub zuladung: f64,
    /// a trailer's: what stands on its bed (kg)
    pub beladen: f64,
    /// (hakenlader.rs) how high a container on its back reaches over the ground, 0: none there
    pub hoch_beladen: f64,
    pub(crate) deck: Vec<physics::BodyId>,
    /// its hook or its frame is at work: it is held where it stands (hakenlader.rs, containerheber.rs); its mass with nothing on it
    pub(crate) belegt: bool,
    pub(crate) leer: Option<MassProps>,
    /// this share of its speed, no more (a container on its frame)
    pub(crate) grenze: f64,
    /// somebody works with its arm (a crane, a blade, a digger): which of those joints the keys move, how fast the two they move go
    pub arbeitet: bool,
    /// a forklift: what lies on its forks is too heavy, or something is over them (ladung.rs)
    pub traegt_nicht: bool,
    /// ... how far its forks rose by themselves before rising ground: so far they sink again behind it (m)
    pub(crate) gehoben: f64,
    pub griff: usize,
    /// it is towed: its wheels run free; the key for the rope or the bridge in this tick; its bridge lies somewhere; earth in its bucket (m³)
    pub geschleppt: bool,
    pub kuppelt: bool,
    pub bruecke_weg: bool,
    pub legen: Legen,
    pub erde: f64,
    /// its clearing lines (raeumschnur.rs)
    pub raeumt: crate::raeumschnur::Geraet,
    /// a crane's outriggers, levers, hook (kran.rs); it hangs on such a hook itself
    pub kran: Option<alloc::boxed::Box<crate::kran::Kran>>,
    pub am_haken: bool,
    /// a recovery lorry's lift arm (abschleppen.rs); its front lies on such an arm itself: how hard its brakes work with the lorry's (m/s²); what
    /// lies on this one's arm (N) and where (z)
    pub hubarm: Option<alloc::boxed::Box<crate::abschleppen::Hubarm>>,
    pub am_hubarm: bool,
    pub(crate) mitbremse: f64,
    /// how far the wheels of its first axle have rolled: as far as the others, but not while they hang on such an arm
    pub vorn_weg: [f64; 2],
    pub(crate) hublast: [f64; 2],
    /// where the bucket dug last
    pub grub: Vec3,
    /// a trailer's state (anhaenger.rs); what hangs on its hook (kg)
    pub zug: Option<Anhaenger>,
    pub last: f64,
    /// (tieflader.rs) a low-loader's state; the deck it stands on where that drives; held with its trailer while the ramps are down; what lies on
    /// its saddle (N); how much of their hold its tracks and tyres have across (on the winches' rope); its beacons are on
    pub tief: Option<alloc::boxed::Box<crate::tieflader::Lader>>,
    pub(crate) unterlage: Option<crate::tieflader::Unterlage>,
    pub steht_an: bool,
    pub(crate) auflast: f64,
    pub(crate) gleitet: f64,
    /// (spiel.rs, the region) it hardly moves although it may want to: where its hull lies on something the tracks round it pull (`raupen`)
    pub(crate) umlauf: bool,
    pub leuchtet: bool,
    /// the turret's turn in the hull (0 ahead, + to the left) and the gun's height, how fast the turret turns
    pub turm: f64,
    pub(crate) turm_tempo: f64,
    pub rohr: f64,
    pub(crate) rohr_tempo: f64,
    /// seconds since the last shot (large: never), that shot
    pub seit: f64,
    pub schuss: Option<Schuss>,
    /// the hatch: 0 shut .. 1 open
    pub luke: f64,
    /// the aerial's lean (radians in the hull's frame, to the side and ahead) and how fast it changes
    pub antenne: [f64; 2],
    antenne_tempo: [f64; 2],
    fuss: Vec3,
    /// the motor for the ears
    pub drehzahl: f64,
    pub gas: f64,
    /// ticks it has stood still without a driver (it is held where it stands then), where it was a tick ago
    pub(crate) ruhig: u32,
    ort: Vec3,
    /// somebody had his hands on it in this tick, the player or a crew
    pub(crate) besetzt: bool,
    /// (waten.rs) how it stands in the water, how far it is flooded
    pub wasser: crate::waten::ImWasser,
    /// (schwimmbruecke.rs) a link of a floating bridge; what its wheels or tracks push in this tick on a plate of one (N s, where), how fast that
    /// goes under it
    pub ponton: Option<alloc::boxed::Box<crate::schwimmbruecke::Ponton>>,
    pub(crate) drueckt: Vec<(physics::BodyId, Vec3, Vec3)>,
    pub(crate) unter: Vec3,
    /// (autos.rs) the cars a heavy vehicle on tracks has under it or before it in this tick; what its road wheels weigh on them (whose, where, N)
    pub autos: Vec<crate::autos::Unterlage>,
    pub(crate) tritte: Vec<(crate::autos::Nr, Vec3, f64)>,
    /// ... as long as there are any it does not meet their boxes
    pub(crate) ueber_autos: bool,
    /// it ran against something that gives way, a car, a wall, a lamp: how long ago (s), how hard (1: a wall at speed); the view nods once
    pub anstoss: Option<(f64, f64)>,
    pub schwimmen: crate::schwimmen::Schwimmwerk,
    /// (gefahren.rs) a civil car's own state; where it stands (its ground is asked for there)
    pub zivil: Option<alloc::boxed::Box<crate::gefahren::Fahrt>>,
    pub(crate) unter_mir: Vec3,
}

/// the hull's placement in the model's frame for a parking place: the ground point under its middle, the yaw (-Z at 0, as everywhere)
pub fn lage_von(ort: Vec3, gier: f64) -> Iso {
    Iso::new(ort, Quat::from_axis_angle(Vec3::Y, gier + core::f64::consts::PI))
}

/// how heavily a box of its height, so wide and so long, with its weight turns
pub(crate) fn traegheit(b: &Bauart, m: f64, l: f64) -> Mat3 {
    quader(b, 2.0 * b.halb.y + 0.96, m, l)
}

fn quader(b: &Bauart, h: f64, m: f64, l: f64) -> Mat3 {
    let k = b.w.masse / 12.0;
    Mat3::diagonal(Vec3::new(k * (h * h + l * l), k * (m * m + l * l), k * (m * m + h * h)))
}

/// how much of its weight a body sets against a push at `p` along `d` (1: all of it, as through its middle): away from the middle it turns out of the way
pub(crate) fn wiegt(m: &MassProps, l: &Iso, p: Vec3, d: Vec3) -> f64 {
    let a = l.rot.inverse_rotate((p - l.transform_point(m.center)).cross(d));
    m.inertia.inverse().map_or(1.0, |i| 1.0 / (1.0 + m.mass * a.dot(i.mul_vec(a))))
}

/// its hull alone (nothing folded out)
pub(crate) fn traegheit_wanne(b: &Bauart) -> Mat3 {
    // (a low-loader with its neck and ramps: its frame alone is its box, what stands on it has bodies of its own)
    if b.tiefbett.is_some() {
        return quader(b, 1.6, 2.0 * b.halb.x, 12.0);
    }
    // (gefahren.rs) a civil one turns as all of it does, its boom and its bumpers too
    if let Some(m) = b.zivil.as_ref().map(|z| z.art.mass().halb) {
        return traegheit(b, 1.8 * m[0], 1.8 * if b.zivil.as_ref().is_some_and(|z| z.sattel.is_some()) { b.halb.z } else { m[2] });
    }
    // (a trailer is as long as from its eye to its axle)
    traegheit(b, 2.0 * b.halb.x - 0.2, b.gezogen.as_ref().filter(|g| !g.glied && b.ponton.is_none()).map_or(2.0 * b.halb.z, |g| 1.1 * g.oese.z.abs()))
}

/// how high the weight of what folds out its floats lies over the ground line (folded)
pub(crate) const SCHWERPUNKT: f64 = 1.25;

/// how a hull rubs on the ground
pub(crate) const WANNE_REIBT: f64 = 0.35;

fn drehkoerper(b: &Bauart, iso: &Iso) -> RigidBody {
    let mut o = *iso;
    o.pos = iso.transform_point(b.mitte);
    // (a helicopter's weight hangs under its rotor, between its wheels)
    // (and what stands on wheels has its weight so low that its tyres slide before it falls over)
    // (hollow floats on a tracked hull: its weight lies in the hull below them, or it would turn over afloat)
    let tief = if b.antrieb == Antrieb::Rad { crate::fahrwerk::schwerpunkt(b) } else if b.ponton.is_some() { SCHWERPUNKT - b.mitte.y } else { -0.12 };
    let mut schwer = Vec3::new(0.0, tief, b.luft.as_ref().map_or(0.0, |f| f.rotor.z - b.mitte.z));
    let mut form = Shape::cuboid(b.halb);
    if let Some(g) = b.gezogen.as_ref().filter(|g| !g.glied && b.ponton.is_none()) {
        // (a little of it rests on the hook; its legs are in the way of others, up to the eye)
        let achse = b.achsen.iter().sum::<f64>() / b.n() as f64;
        schwer.z = achse + g.last * (g.oese.z - achse) - b.mitte.z;
        let ecken = (0..8).map(|k| Vec3::new(if k & 1 == 0 { b.halb.x } else { -b.halb.x }, if k & 2 == 0 { b.halb.y } else { -b.halb.y }, if k & 4 == 0 { b.halb.z } else { -b.halb.z }));
        let spitze = [(0.25, -0.12), (-0.25, -0.12), (0.25, 0.10), (-0.25, 0.10)].map(|(x, y)| g.oese + Vec3::new(x, y, -0.75 * g.oese.z.signum()) - b.mitte);
        if b.tiefbett.is_none() {
            form = Shape::hull_from_points(&ecken.chain(spitze).collect::<Vec<_>>()).unwrap_or(form);
        }
    }
    if b.antrieb == Antrieb::Rad && b.gezogen.is_none() {
        form = crate::fahrwerk::wanne(b).unwrap_or(form);
        // (one that takes containers onto its back is only as high as its frame: hakenlader.rs)
        form = crate::hakenlader::form(b, None).unwrap_or(form);
    }
    RigidBody::dynamic(form, o)
        .with_mass(MassProps::new(b.w.masse, schwer, traegheit_wanne(b)))
        .with_friction(WANNE_REIBT)
        .with_layers(EBENE_PANZER, crate::fracht::maske(b))
}

/// towards a value by at most a step
pub fn hin(jetzt: f64, soll: f64, schritt: f64) -> f64 {
    jetzt + clamp(soll - jetzt, -schritt, schritt)
}

/// a vector as long as one, another where it has no length
pub fn einheit(v: Vec3, sonst: Vec3) -> Vec3 {
    let l = v.length();
    if l > 1e-9 { v * (1.0 / l) } else { sonst }
}

impl Panzer {
    pub fn neu(sim: &mut Simulation, dinge: &mut World, bau: &Arc<Bauart>, nr: usize, ort: Vec3, gier: f64) -> Panzer {
        let l = lage_von(ort, gier);
        let koerper = sim.add(drehkoerper(bau, &l)).expect("der Panzer");
        // (a hull high over the ground, the C-5's, is reached from below it: whoever stands beside it looks under its edge)
        let unten = bau.mitte.y - bau.halb.y;
        let tiefer = if unten > 1.6 { unten - 1.3 } else { 0.0 };
        // (a side door behind the hull's box, the C-160's, belongs to it: from its hinge the door goes 1.4 m back, whoever looks at it stands beside its middle)
        let tuer = bau.gelenke.iter().filter(|g| g.name.starts_with("tuer ") && bau.art.jet().is_some()).map(|g| bau.mitte.z - bau.halb.z - 0.1 - (g.ort.z - 2.4)).fold(0.0, f64::max);
        let kasten = Vec3::new(bau.halb.x + 0.15, bau.halb.y + 0.63 + 0.5 * tiefer, bau.halb.z + 0.1 + 0.5 * tuer);
        let mut neu = Panzer {
            zug: Panzer::zug_neu(bau),
            last: 0.0,
            tief: Panzer::lader_neu(bau),
            unterlage: None,
            steht_an: false,
            auflast: 0.0,
            gleitet: 1.0,
            umlauf: false,
            leuchtet: false,
            ding: dinge.spawn_with((Pose::new(Transform::new(l.transform_point(bau.mitte), l.rot)), Usable::boxed(Vec3::new(0.0, 0.25 - 0.5 * tiefer, -0.5 * tuer), kasten, bau.art.hinweis(), &format!("panzer:{nr}")).with_reach(REICHWEITE).with_body(koerper))),
            platz: Platz::default(),
            stufe: 0,
            zoom: bau.w.zoom[0],
            kopf: [0.0; 2],
            bug: [0.0; 2],
            waffen: bau.w.waffen.iter().map(WaffenStand::voll).collect(),
            wahl: 0,
            mg: [Mg::voll(bau); 2],
            kugeln: [None; KUGELN],
            gesehen: 0,
            geschossen: 0,
            schaden: Schaden::heil(bau),
            kzf: false,
            halten: None,
            abschuss: None,
            fang_uhr: 0,
            fang: None,
            leitpunkt: None,
            feuerleit: None,
            abschuss_v: 0.0,
            nebel: if bau.art.jet().is_some() { crate::jet::FACKELN } else { NEBEL_LADUNGEN },
            nebel_laedt: 0.0,
            wirft: false,
            wolken: Arc::default(),
            nahe: physics::Nearby::new(),
            laute: Vec::new(),
            sagt: None,
            mast: bau.mast.map(|_| crate::mast::Mast::neu()),
            koerper,
            ketten: [Kette::default(); 2],
            fahrt: 0.0,
            wende: 0.0,
            lenk: 0.0,
            lenk_gegen: 1.0,
            griff_boden: 1.0,
            land: None,
            unten: None,
            mulde: 0.0,
            ruht: false,
            handbremse: 0.0,
            fussbremse: false,
            schraeg: 0.0,
            steigt: 0.0,
            schritt: f64::INFINITY,
            lenkt_bis: [-1.0, 1.0],
            gelenke: bau.gelenke.iter().map(|g| g.ruhe).collect(),
            offen: false,
            offen_da: false,
            klappe: false,
            panne: false,
            panne_da: false,
            trage_wartet: false,
            fracht: None,
            zuladung: 0.0,
            beladen: 0.0,
            hoch_beladen: 0.0,
            deck: Vec::new(),
            belegt: false,
            grenze: 1.0,
            leer: None,
            arbeitet: false,
            traegt_nicht: false,
            gehoben: 0.0,
            griff: 0,
            geschleppt: false,
            kuppelt: false,
            bruecke_weg: false,
            legen: Legen::Nichts,
            erde: 0.0,
            raeumt: Default::default(),
            kran: crate::kran::Kran::neu(bau),
            am_haken: false,
            hubarm: crate::abschleppen::Hubarm::neu(bau),
            am_hubarm: false,
            mitbremse: 0.0,
            vorn_weg: [0.0; 2],
            hublast: [0.0; 2],
            grub: Vec3::ZERO,
            turm: bau.kran.as_ref().map_or(0.0, |k| k.ruhe[0]),
            turm_tempo: 0.0,
            rohr: bau.kran.as_ref().map_or(0.03, |k| k.ruhe[1]),
            rohr_tempo: 0.0,
            seit: 1.0e6,
            schuss: None,
            luke: 0.0,
            antenne: [0.0; 2],
            antenne_tempo: [0.0; 2],
            fuss: Vec3::ZERO,
            drehzahl: 0.0,
            gas: 0.0,
            ruhig: 0,
            besetzt: false,
            ort,
            wasser: crate::waten::ImWasser::neu(bau),
            ponton: bau.ponton.as_ref().map(|_| alloc::boxed::Box::new(crate::schwimmbruecke::Ponton::neu())),
            drueckt: Vec::new(),
            autos: Vec::new(),
            tritte: Vec::new(),
            ueber_autos: false,
            anstoss: None,
            unter: Vec3::ZERO,
            schwimmen: crate::schwimmen::Schwimmwerk::neu(bau),
            zivil: None,
            unter_mir: ort,
            flug: bau.luft.as_ref().map(|f| {
                let mut x = Flug::neu();
                x.jet = bau.art.jet().filter(|_| f.jet.is_some()).map(|w| alloc::boxed::Box::new(crate::jet::Jet::neu(w)));
                if let Some(j) = x.jet.as_mut().filter(|_| f.zentrale.is_some()) {
                    j.kabine = Some(crate::pegasus::Kabine::neu(bau.art));
                }
                x
            }),
            auge: None,
            bau: bau.clone(),
            nr,
            seite: bau.art.seite(),
            geburt: 0,
        };
        neu.hinstellen(false);
        neu
    }

    /// out of the world again (its turret too)
    pub fn weg(&self, sim: &mut Simulation, dinge: &mut World) {
        for &id in &self.deck { sim.remove(id); }
        self.lader_weg(sim);
        if let Some(q) = &self.ponton { q.weg(sim); }
        sim.remove(self.koerper);
        if let Some(k) = self.schaden.ende.and_then(|e| e.turm_ab) {
            sim.remove(k);
        }
        dinge.despawn(self.ding);
    }

    /// the model's frame in the world
    pub fn lage(&self, sim: &Simulation) -> Iso {
        let i = sim.iso(self.koerper).unwrap_or(Iso::IDENTITY);
        Iso::new(i.transform_point(-self.bau.mitte), i.rot)
    }

    /// what the others see of it
    pub fn als_ziel(&self, sim: &Simulation) -> Ziel {
        let e = self.schaden.ende;
        Ziel {
            bau: self.bau.clone(),
            seite: self.seite,
            luft: self.flug.as_ref().is_some_and(|f| f.luft),
            ueber: self.flug.as_ref().map_or(0.0, |f| f.ueber),
            lage: self.lage(sim),
            turm: self.turm,
            rohr: self.rohr,
            tempo: sim.velocity(self.koerper).map_or(Vec3::ZERO, |v| v.0),
            turm_da: e.is_none_or(|e| e.turm_ab.is_none()),
            offen: self.ponton.as_ref().is_some_and(|q| q.offen),
            wrack: e.is_some(),
            // (nobody aims at an ambulance: sanitaet.rs)
            // (nor at a civil car, whoever drives it)
            geparkt: self.zivil.is_some() || self.steht_leer() || self.wasser.verloren() || self.bau.sanitaet.is_some() || self.ruht,
            land: self.land,
            reste: None,
            stoert: self.jet().is_some() && self.nebel_laedt > 0.0,
            last: None,
        }
    }

    // ---- what still works

    /// the worst of the parts of a kind (1 whole .. 0 gone; 1 where it has none)
    pub fn teil(&self, f: impl Fn(Teil) -> bool) -> f64 {
        self.bau.module.iter().zip(&self.schaden.teile).filter(|(m, _)| f(m.teil)).map(|(_, h)| *h).fold(1.0, f64::min)
    }

    pub fn zerstoert(&self) -> bool {
        self.schaden.ende.is_some()
    }

    /// it stands without a driver and is held where it stands
    pub(crate) fn steht_gehalten(&self) -> bool {
        self.ruhig > 60 && !self.geschleppt
    }

    /// it can drive
    pub fn faehrt(&self) -> bool {
        !self.zerstoert() && !self.wasser.abgesoffen && self.schaden.kette == [0.0; 2] && self.teil(|t| matches!(t, Teil::Motor | Teil::Getriebe)) > 0.0
    }

    /// the share of its speed the turret has left
    pub fn kranz(&self) -> f64 {
        let k = self.teil(|t| t == Teil::Turmkranz);
        if k <= 0.0 { 0.0 } else { 0.35 + 0.65 * k }
    }

    pub fn kanone_ganz(&self) -> bool {
        self.teil(|t| t == Teil::Geschuetz) > 0.0
    }

    pub fn optik_ganz(&self) -> bool {
        // (a head on a mast has its own: mast.rs, kopf_ganz)
        self.bau.module.iter().zip(&self.schaden.teile).all(|(m, h)| m.teil != Teil::Optik || self.bau.mast.is_some() && m.gruppe == crate::bauart::Gruppe::Wanne || *h > 0.0)
    }

    /// its speed ahead (m/s)
    pub fn tempo(&self, sim: &Simulation) -> f64 {
        let i = sim.iso(self.koerper).unwrap_or(Iso::IDENTITY);
        sim.velocity(self.koerper).map_or(0.0, |v| v.0.dot(i.rot.rotate(Vec3::new(0.0, 0.0, 1.0))))
    }

    /// the turret's yaw in the world (as everywhere: -Z at 0)
    pub fn richtung(&self, sim: &Simulation) -> f64 {
        let r = turm_iso(&self.bau, &self.lage(sim), self.turm).rot.rotate(Vec3::new(0.0, 0.0, 1.0));
        atan2(-r.x, -r.z)
    }

    /// the share of the next round that is loaded
    pub fn geladen(&self) -> f64 {
        self.waffen.get(self.wahl).map_or(0.0, |s| s.geladen(self.waffe(), self.laenger()))
    }

    /// so much longer takes the loading once the rack beside the loader has gone
    fn laenger(&self) -> f64 {
        if self.schaden.abgeblasen { 1.8 } else { 1.0 }
    }

    /// The weapon chosen. An unarmed vehicle has no WaffenStand and cannot fire.
    pub fn waffe(&self) -> &'static Waffe {
        self.bau.w.waffen.get(self.wahl).unwrap_or(&crate::waffen::LEER)
    }

    /// seconds for a round, a belt, a load of missiles
    pub fn ladezeit(&self) -> f64 {
        self.waffe().nachladen * self.laenger()
    }

    /// what is left for the weapon chosen
    pub fn granaten(&self) -> u32 {
        self.waffen.get(self.wahl).map_or(0, |s| s.alle())
    }

    /// another weapon (the one loaded stays loaded)
    pub fn waehlen(&mut self, k: usize) {
        if k < self.waffen.len() {
            self.wahl = k;
        }
    }

    /// what the next shell meets on its way is not its own: where each muzzle is, where it points
    fn muendung_von(&self, sim: &Simulation, w: &Waffe) -> (Vec3, Vec3) {
        let l = self.lage(sim);
        let s = self.rohr_lage(&l);
        let k = w.muendung + self.waffen.get(self.wahl).map_or(0, |s| s.fiel as usize) % w.rohre.max(1);
        let m = self.bau.muendungen.get(k).or(self.bau.muendungen.first()).copied().unwrap_or(Vec3::new(0.0, 0.0, self.bau.muendung));
        (s.transform_point(m), s.rot.rotate(VORN))
    }

    /// the gun's frame in the world
    fn rohr_lage(&self, l: &Iso) -> Iso {
        turm_iso(&self.bau, l, self.turm).mul(&rohr_iso(&self.bau, self.rohr))
    }

    /// where the bore points now: the muzzle, the direction
    pub fn bohrung(&self, sim: &Simulation) -> (Vec3, Vec3) {
        let s = self.rohr_lage(&self.lage(sim));
        (s.transform_point(Vec3::new(0.0, 0.0, self.bau.muendung)), s.rot.rotate(VORN))
    }

    /// the player's eye in the two seats inside (None: the commander, whose camera is the game's)
    pub fn ansicht(&self, sim: &Simulation) -> Option<View> {
        if self.jet().is_some() {
            return self.ansicht_jet(sim);
        }
        let l = self.lage(sim);
        let (auge, rot) = match self.platz {
            Platz::Kommandant => return None,
            // (the howitzer's map: from high above the place, north up)
            Platz::Richtschuetze if self.feuerleit.is_some() => {
                let p = self.feuerleit.unwrap_or(Vec3::ZERO);
                return Some(View { eye: p + Vec3::new(0.0, self.karte_hoch(), 0.0), forward: Vec3::new(0.0, -1.0, 0.0), up: Vec3::new(0.0, 0.0, -1.0) });
            }
            // (the sight in a helicopter's nose: steady, its horizon level; the pilot's head)
            Platz::Richtschuetze if self.flug.is_some() => {
                let f = self.visier_richtung(&l);
                let up = einheit(Vec3::Y - f * f.y, l.rot.rotate(Vec3::Y));
                return Some(View { eye: l.transform_point(self.bau.optik), forward: f, up });
            }
            // (a pilot keeps his eyes on the horizon while the helicopter leans under him, his head forward under the edge of the roof where the
            // nose goes down; he leans half as far as it into a turn)
            Platz::Fahrer if self.bau.luft.is_some() => {
                let v = l.rot.rotate(VORN);
                let eye = l.transform_point(crate::flug::pilotenauge(&self.bau, -v.y));
                let flach = einheit(Vec3::new(v.x, 0.0, v.z), VORN);
                let nick = atan2(v.y, sqrt(v.x * v.x + v.z * v.z));
                let gier = Quat::from_axis_angle(Vec3::Y, atan2(flach.x, flach.z) + self.kopf[0]);
                let forward = gier.rotate(dreh([0.0, self.kopf[1] + 0.22 * nick]).rotate(VORN));
                let oben = einheit(Vec3::Y * 0.5 + l.rot.rotate(Vec3::Y) * 0.5 + flach * (0.5 * v.y), Vec3::Y);
                let up = einheit(oben - forward * oben.dot(forward), Vec3::Y);
                return Some(View { eye, forward, up });
            }
            Platz::Richtschuetze if self.bau.kran.is_some() => return self.ansicht_kran(&l),
            Platz::Richtschuetze => {
                let s = self.rohr_lage(&l);
                (s.transform_point(self.bau.optik), s.rot)
            }
            // (through the telescope in the ball: beside its gun, where that points)
            Platz::Fahrer if self.kzf => {
                let s = bug_iso(&self.bau, &l, self.bug);
                (s.transform_point(Vec3::new(-0.06, 0.05, 0.10)), s.rot)
            }
            Platz::Fahrer => {
                let l = self.zivil_kabine(&l);
                (l.transform_point(self.fahrerauge(self.kopf[0])), l.rot.mul(dreh(self.kopf)))
            }
            Platz::Beobachter if self.mast.is_some() => return self.ansicht_mast(&l),
            Platz::Beobachter => return self.ansicht_beobachter(&l),
        };
        Some(View { eye: auge, forward: rot.rotate(VORN), up: rot.rotate(Vec3::Y) })
    }

    /// whether it has this place
    pub fn hat_platz(&self, p: Platz) -> bool {
        p != Platz::Beobachter || self.bau.beobachter.is_some()
    }

    /// the observer's eyes: he turns with the car and looks where he likes, his legs take half of its leaning
    fn ansicht_beobachter(&self, l: &Iso) -> Option<View> {
        let eye = l.transform_point(self.bau.beobachter?);
        let v = l.rot.rotate(VORN);
        let flach = einheit(Vec3::new(v.x, 0.0, v.z), VORN);
        let gier = Quat::from_axis_angle(Vec3::Y, atan2(flach.x, flach.z) + self.kopf[0]);
        let forward = gier.rotate(dreh([0.0, self.kopf[1]]).rotate(VORN));
        let oben = einheit(Vec3::Y + l.rot.rotate(Vec3::Y), Vec3::Y);
        Some(View { eye, forward, up: einheit(oben - forward * oben.dot(forward), Vec3::Y) })
    }

    /// the vertical field of view of the seat when the game's own is `feld`
    pub fn blickfeld(&self, feld: f64) -> f64 {
        match self.platz {
            Platz::Beobachter if self.mast.is_some() => {
                let (s, c) = sincos(0.5 * feld);
                2.0 * atan2(s, c * self.mast.as_ref().map_or(1.0, |m| m.zoom))
            }
            Platz::Kommandant | Platz::Beobachter => feld,
            Platz::Richtschuetze if self.bau.kran.is_some() => feld,
            // (a jet's cockpit a little wider: its panel is in the picture)
            // (at a desk of the Pegasus he leans to the screen)
            Platz::Richtschuetze if self.am_pult().is_some() => feld + 0.10 - 0.42 * self.pegasus().map_or(0.0, |p| p.1.nah),
            _ if self.jet().is_some() => feld + 0.14,
            Platz::Fahrer if self.kzf => KZF_FELD,
            Platz::Richtschuetze if self.feuerleit.is_some() => 45.0 * GRAD,
            Platz::Fahrer => self.fahrersicht().feld(feld),
            Platz::Richtschuetze => {
                let (s, c) = sincos(0.5 * feld);
                2.0 * atan2(s, c * self.zoom)
            }
        }
    }

    /// how high the map's eye is at the wheel's step
    pub fn karte_hoch(&self) -> f64 {
        [620.0, 330.0, 150.0][self.stufe.min(2)]
    }

    /// a howitzer's shot to a place: the gun's direction in the hull, the speed the charge gives it, how long it flies
    pub fn bogen(&self, l: &Iso, p: Vec3) -> ([f64; 2], f64, f64) {
        let m = turm_iso(&self.bau, l, self.turm).transform_point(Vec3::new(0.0, self.bau.zapfen[0], self.bau.zapfen[1]));
        let d = p - m;
        let weit = sqrt(d.x * d.x + d.z * d.z).max(60.0);
        // (steep: it comes down behind the hills, and one can see it fly)
        // (as steep as the gun goes where the hull leans)
        let ganz = self.bau.w.rohr[1] - 0.02;
        // (nor steeper than what stands on its own roof before the gun lets it: there it would never be laid)
        let oben = |q: [f64; 2]| if self.schussfeld_gilt() { self.bau.frei(q[0]).map_or(ganz, |f| (f[1] - 0.02).min(ganz)) } else { ganz };
        let hin = |hoch: f64| {
            let (s, c) = sincos(hoch);
            Vec3::new(d.x / weit * c, s, d.z / weit * c)
        };
        // (a mortar steeper still)
        let mut hoch = if self.bau.w.rohr[0] > 0.6 { 66.0 * GRAD } else { 54.0 * GRAD }.min(ganz);
        for _ in 0..3 {
            let q = im_rumpf(l, hin(hoch));
            let zu_hoch = q[1] - oben(q);
            if zu_hoch <= 0.0 {
                break;
            }
            hoch = (hoch - zu_hoch).max(15.0 * GRAD);
        }
        let (s, c) = sincos(hoch);
        let v2 = 9.81 * weit * weit / (2.0 * c * c * (weit * s / c - d.y).max(5.0));
        let v = sqrt(v2);
        (im_rumpf(l, hin(hoch)), v, weit / (v * c))
    }

    /// the share of their speed the turret and the gun have at the sight's magnification now
    pub fn fein(&self) -> f64 {
        let (z, t) = (&self.bau.w.zoom, &self.bau.w.zoom_tempo);
        let k = if self.zoom < z[1] { 0 } else { 1 };
        let u = clamp((self.zoom - z[k]) / (z[k + 1] - z[k]), 0.0, 1.0);
        t[k] + (t[k + 1] - t[k]) * u
    }

    /// what the middle of a view shows, at least NAECHSTES before the muzzles
    pub fn blickpunkt(&self, sim: &Simulation, ziele: &[Ziel], v: &View, weit: f64) -> Vec3 {
        let t = strahl(sim, ziele, Some(self.nr), v.eye, v.forward, weit).map_or(weit, |h| h.t);
        v.eye + v.forward * t.max(if self.flug.is_some() { NAECHSTES_LUFT } else { self.bau.muendung + NAECHSTES })
    }

    /// what the bow machine gun would hit now, whether the driver's view is within its ball's reach
    pub fn bug_ziel(&self, sim: &Simulation, ziele: &[Ziel]) -> (Vec3, bool) {
        let l = self.lage(sim);
        let (von, r) = bug_rohr(&self.bau, &l, self.bug);
        let p = strahl(sim, ziele, Some(self.nr), von, r, MG_WEIT).map_or(von + r * MG_WEIT, |h| h.ort);
        let drin = self.kzf || self.kopf[0].abs() <= BUG_SEITE + 0.03 && self.kopf[1] >= BUG_HOCH[0] - 0.03 && self.kopf[1] <= BUG_HOCH[1] + 0.03;
        (p, drin)
    }

    /// somebody climbs in: the racks are full
    pub fn auffuellen(&mut self) {
        (self.waffen, self.mg) = (self.bau.w.waffen.iter().map(WaffenStand::voll).collect(), [Mg::voll(&self.bau); 2]);
        self.nebel = self.nebel_voll();
    }

    /// how many loads of smoke (a jet: groups of flares) it carries
    pub fn nebel_voll(&self) -> u8 {
        if self.jet().is_some() { crate::jet::FACKELN } else { NEBEL_LADUNGEN }
    }

    /// before the physics' step.  `ziele`: the tanks as this tick began
    pub fn vor_schritt(&mut self, sim: &mut Simulation, ziele: &[Ziel], hand: Hand) {
        let bau = self.bau.clone();
        // (nobody is in a wreck)
        let hand = if self.zerstoert() { Hand::Niemand } else { hand };
        let _ganz = messe(if matches!(hand, Hand::Niemand) { Uhr::Leer } else { Uhr::Bemannt });
        let zeit = messe(Uhr::Sitze);
        let b = if let Hand::Spieler(b) = hand { Some(b) } else { None };
        let bemannt = !matches!(hand, Hand::Niemand);
        let Some(iso) = sim.iso(self.koerper) else { return };
        let Some((v, _)) = sim.velocity(self.koerper) else { return };
        // (on a floating bridge: how fast it goes over that)
        let v = v - self.unter;
        self.unter = Vec3::ZERO;
        self.drueckt.clear();
        self.tritte.clear();
        let l = Iso::new(iso.transform_point(-bau.mitte), iso.rot);
        let ahead = l.rot.rotate(Vec3::new(0.0, 0.0, 1.0));
        let up = l.rot.rotate(Vec3::Y);
        // (on a deck that drives: against that)
        let v_vor = (v - self.boden_tempo(sim, None, iso.pos)).dot(ahead);
        self.steigt = ahead.y;
        self.laute.clear();
        self.sagt = self.kabine_tick(b, &l);
        self.setzen(b);
        self.sagt = self.mast_tick(&hand, &l).or(self.sagt);
        self.leiten(hand, &l);
        self.stellung_tick(sim, &hand, &l);
        self.arbeiten(b);
        self.kuppelt = b.is_some_and(|b| b.kuppeln);
        self.raeumt.haelt = b.is_some_and(|b| b.schnur);
        let trage = self.trage_haelt(b.filter(|_| self.platz != Platz::Richtschuetze));
        // (nobody drives while the player is the gunner: it rolls out)
        let faehrt = match hand {
            Hand::Niemand => None,
            Hand::Spieler(_) if trage => Some(Befehl { bremse: true, ..Befehl::default() }),
            // (a crane that stands on its pads or has its boom up does not drive, nor one whose driver has climbed into the crane's cab: its brake is on)
            Hand::Spieler(_) if self.kran.is_some() && (self.platz == Platz::Richtschuetze || self.kran_haelt()) => Some(Befehl { bremse: true, ..Befehl::default() }),
            // (abschleppen.rs: who lifts something or pulls with the winch stands on the brake)
            Hand::Spieler(_) if self.hubarm_haelt() => Some(crate::abschleppen::gehalten()),
            // (a helicopter keeps its height and stands in the air; up and down the gunner may ask for)
            Hand::Spieler(b) if self.platz == Platz::Richtschuetze => Some(Befehl { bremse: b.bremse && self.flug.is_some() || self.am_pult().is_some() && self.jet().is_some_and(|j| j.boden), sinken: b.sinken, ..Befehl::default() }),
            // (who works with the arm does not drive)
            Hand::Spieler(_) if self.arbeitet || self.belegt || self.legen != Legen::Nichts || self.raeumt.an.is_some() => Some(Befehl { bremse: true, ..Befehl::default() }),
            // (schwimmbruecke.rs) folded out it goes by its jets alone, its wheels stand straight
            Hand::Spieler(_) | Hand::Besatzung(_) if self.ponton.as_ref().is_some_and(|q| q.aus || q.offen) || self.bau.ponton.as_ref().is_some_and(|a| a.boot) => Some(Befehl { bremse: true, ..Befehl::default() }),
            Hand::Spieler(b) => Some(*b),
            Hand::Besatzung(a) => Some(Befehl { vor: a.vor, seite: a.seite, bremse: if self.flug.is_some() { a.hoch > 0 } else { a.bremse }, sinken: a.hoch < 0, ..Befehl::default() }),
        };
        self.handbremse = b.filter(|_| self.platz != Platz::Richtschuetze).map_or(0.0, |b| if b.bremse { b.seite.abs().min(1.0) } else { 0.0 });
        if self.zivil.is_some() {
            self.zivil_tasten(b, v_vor);
        }
        if crate::gefahren::rollt(self) {
            self.zivil_fahren(faehrt.as_ref(), v_vor);
        } else {
            self.lenken(faehrt.as_ref(), v_vor);
        }
        crate::schwimmen::antreiben(self, sim, faehrt.as_ref(), &l);
        self.auge = b.and_then(|b| b.auge).filter(|_| self.flug.is_some() && self.platz == Platz::Kommandant);
        if self.flug.is_some() {
            self.zielen_luft(sim, ziele, &hand, &l);
        } else if self.bereit() && self.kran.is_none() {
            // (the radar's lead, the howitzer's arc: the gun goes there by itself)
            let von_selbst = self.feuerleit.map(|p| self.bogen(&l, p).0).or_else(|| self.radar_richtung(ziele, &hand, &l));
            let a = Auftrag { richten: von_selbst, ..Auftrag::default() };
            self.zielen(&if von_selbst.is_some() { Hand::Besatzung(&a) } else { hand }, &l);
        }
        drop(zeit);
        let zeit = messe(Uhr::Schiessen);
        self.seit += DT;
        (self.abschuss, self.abschuss_v, self.wirft) = (None, 0.0, false);
        self.nebel_laedt = (self.nebel_laedt - DT).max(0.0);
        let nebelt = match hand {
            Hand::Spieler(b) => b.nebel,
            Hand::Besatzung(a) => a.nebel,
            Hand::Niemand => false,
        };
        if nebelt && self.nebel > 0 && self.nebel_laedt == 0.0 && !self.bau.nebel.is_empty() {
            (self.nebel, self.nebel_laedt, self.wirft) = (self.nebel - 1, if self.jet().is_some() { crate::jet::FACKEL_PAUSE } else { NEBEL_PAUSE }, true);
            self.laute.push(Laut { art: LautArt::Raketenstart, ort: l.transform_point(Vec3::new(0.0, self.bau.dach, 0.0)) });
        }
        if nebelt && (self.bau.sanitaet.is_some() || self.bau.gelenke.iter().any(|g| g.nutzen == Nutzen::Leuchte)) {
            self.leuchtet = !self.leuchtet;
        }
        self.luke_tick(b.is_some());
        let wahl = match hand {
            Hand::Spieler(b) => b.waffe,
            Hand::Besatzung(a) => a.waffe,
            Hand::Niemand => None,
        };
        if let Some(k) = wahl.filter(|_| !self.arbeitet) {
            self.waehlen(k as usize);
        }
        // (the press, the trigger held)
        let (druck, halten) = match hand {
            Hand::Niemand => (false, false),
            Hand::Spieler(b) if self.platz == Platz::Richtschuetze || self.bau.antrieb == Antrieb::Luft => (b.feuer, b.halten),
            Hand::Spieler(_) => (false, false),
            Hand::Besatzung(a) => (a.feuer, a.feuer),
        };
        let mal = self.laenger();
        for (s, w) in self.waffen.iter_mut().zip(self.bau.w.waffen) {
            s.tick(w, DT, mal);
        }
        drop(zeit);
        self.fangen(sim, ziele, hand);
        let zeit = messe(Uhr::Schiessen);
        self.leitpunkt = self.zielblick(sim).filter(|_| b.is_some() && self.waffe().flug == Flugart::Lenk && self.jet().is_none()).map(|v| self.blickpunkt(sim, ziele, &v, WEIT));
        // (whether it may fire is asked when somebody pulls the trigger, not by hundreds of vehicles in every tick)
        if druck || halten {
            let w = self.waffe();
            // (a howitzer fires at its place only once it is laid)
            let gerichtet = self.feuerleit.is_none_or(|p| { let (q, _, _) = self.bogen(&l, p); game::camera::wrap_angle(q[0] - self.turm).abs() < 0.006 && (q[1] - self.rohr).abs() < 0.006 });
            let (zu, reicht) = (self.versperrt(), b.is_none() || self.reicht(sim));
            let frei = !zu && reicht;
            if druck && b.is_some() && !frei {
                self.sagt = Some(if zu { "Das eigene Fahrzeug steht vor dem Rohr" } else { "Dorthin reicht die Waffe nicht" });
            }
            if gerichtet && frei && self.steht_fest() && (self.kanone_ganz() || !w.rohrwaffe()) && self.waffen.get_mut(self.wahl).is_some_and(|s| s.schuss(w, druck, halten)) {
                self.feuern(sim, ziele, b.is_some());
            }
        }
        drop(zeit);
        self.maschinengewehre(sim, ziele, &l, &hand);
        if self.bau.antriebslos() {
            // (it floats, or lies on its lorry: no wheels, no legs)
            return;
        }
        if self.bau.gezogen.is_some() && !self.bau.nachlaeufer() {
            self.rollen(sim, &l);
            return;
        }
        // (tieflader.rs) while the ramps are down the tractor stands with its trailer
        if self.steht_an {
            sim.hold(self.koerper);
            self.fahrt = 0.0;
            for k in self.ketten.iter_mut() {
                k.tempo = 0.0;
            }
            return;
        }
        // (a parked tank that has come to rest is held there: its springs and tracks would creep on a slope)
        if self.steht_gehalten() && !self.am_haken {
            // (one with a semi-trailer on its pin stands on its springs as that does: held, it would be lifted by it)
            if !bemannt && self.zivil.as_ref().is_none_or(|f| f.auflieger.is_none()) {
                sim.hold(self.koerper);
                return;
            }
            self.ruhig = 0;
        }
        sim.set_gravity_scale(self.koerper, 1.0);
        if self.flug.is_some() {
            let _zeit = messe(Uhr::Rotor);
            self.jet_zielt(sim, ziele, druck || halten);
            self.wrack_heben(sim, &l);
            self.fliegen(sim, faehrt.as_ref(), &l);
        }
        // (an aircraft in the air, its legs away)
        let rollt_frei = match self.jet() {
            Some(j) if !j.auf_raedern() || self.flug.as_ref().is_some_and(|f| f.ueber > 2.5) => {
                for k in self.ketten.iter_mut() {
                    k.rollen = Default::default();
                }
                return;
            }
            Some(j) => !j.haelt,
            None => false,
        };
        // ---- the springs and the tracks on the ground
        // (a plane that kneels has drawn its legs in so far)
        let kniet = self.jet().map_or(0.0, |j| j.kniet) * bau.luft.as_ref().map_or(0.0, |f| f.kniet);
        let n = bau.n();
        let teil = bau.w.masse / (2.0 * n as f64);
        let auf = bau.bolzen_y + bau.auf_rolle;
        let (rr, ry) = (bau.rolle_r, bau.rolle_y + kniet);
        let deck = if bau.luft.is_none() { crate::welt::EBENE_DECK } else { 0 };
        let filter = Filter::mask(EBENE_WELT | EBENE_TUER | deck);
        let mut kraefte: Vec<(Vec3, Vec3, Option<BodyId>)> = Vec::with_capacity(2 * ACHSEN);
        let unterlage = self.unterlage;
        let (mut drueckt, mut schwankt) = (Vec::new(), Vec3::ZERO);
        let autos = core::mem::take(&mut self.autos);
        let mut tritte = Vec::new();
        let bremst = (faehrt.is_none_or(|b| b.bremse) || !bemannt || bau.antrieb == Antrieb::Luft) && !self.geschleppt && !rollt_frei;
        // (among many only the player's own feels its way so finely)
        let fein = matches!(hand, Hand::Spieler(_)) || ziele.len() <= 6;
        if bau.antrieb == Antrieb::Rad {
            self.raeder(sim, &l, fein, bremst);
            return;
        }
        let _zeit = messe(Uhr::Ketten);
        let rad = bau.antrieb == Antrieb::Luft;
        // (its tyres lie far under its weight: what stops their slide must not throw it to the other side, or it never comes to rest)
        let gewicht = sim.mass(self.koerper).filter(|_| rad);
        let gewicht = |p: Vec3, d: Vec3| gewicht.as_ref().map_or(1.0, |m| wiegt(m, &iso, p, d));
        // (the six places under a wheel: along its rim, on two lines across the track)
        let (dz, dx) = (0.675 * rr, 0.234 * bau.breite);
        let stellen = [(0.0, dx), (0.0, -dx), (-dz, dx), (dz, dx), (-dz, -dx), (dz, -dx)];
        let stellen = &stellen[..if fein { 6 } else { 2 }];
        zaehle(Uhr::StrahlFeder, 2 * n * stellen.len());
        // (an aircraft's wheel feels as far down as its spring pushes: one that carries little, a helicopter's tail wheel, would lose the ground while
        // it still pushes, and hop for ever)
        let lang = 0.45 + bau.rolle_y + if rad { bau.aus.max(bau.ruhe) } else { bau.aus } + 0.02;
        crate::fahrwerk::spueren(&mut self.nahe, sim, &l, &bau, [ry + 0.45 - lang, ry + 0.45], [dx, dz], &filter);
        for (s, kette) in self.ketten.iter_mut().enumerate() {
            for (i, r) in kette.rollen.iter_mut().enumerate().take(n) {
                let x = if s == 0 { bau.spur_je[i] } else { -bau.spur_je[i] };
                let z = bau.achsen[i];
                let (mut hoch, mut normal, mut wer) = (f64::NEG_INFINITY, up, self.koerper);
                let mut auto = None;
                for &(dz, dx) in stellen {
                    let von = l.transform_point(Vec3::new(x + dx, ry + 0.45, z + dz));
                    if let Some((id, h)) = crate::welt::nah_unter_dem_rad(&self.nahe, sim.world(), von, -up, lang, &filter, bau.ueber_bruestung()) {
                        let y = 0.45 - h.t + auf + sqrt(rr * rr - dz * dz);
                        if y > hoch && h.normal.dot(up) > 0.3 {
                            (hoch, normal, wer) = (y, h.normal, id);
                        }
                    }
                    // (autos.rs) a car under it, no higher than the track before the wheel left it
                    for a in &autos {
                        if let Some((t, n)) = a.strahl(von, -up, 0.45 + bau.rolle_y + bau.aus + 0.02) {
                            let y = 0.45 - t + auf + sqrt(rr * rr - dz * dz);
                            if y > hoch && y < 0.5 * rr + bau.ein {
                                (hoch, normal, auto) = (y, n, Some(a.nr));
                            }
                        }
                    }
                }
                // (hanging free it drops to its stop)
                let soll = if hoch > -bau.aus { hoch.min(bau.ein) } else { -bau.aus };
                r.hub = hin(r.hub, soll, 1.8 * DT);
                r.traegt = false;
                let druck = hoch + bau.ruhe;
                if druck <= 0.0 {
                    continue;
                }
                let p = l.transform_point(Vec3::new(x, ry + hoch - rr - auf, z));
                // (schwimmbruecke.rs) on a plate of a floating bridge: over that it rolls, that it pushes down
                let platte = crate::schwimmbruecke::platte(sim, wer).map(|m| (wer, m));
                let mit = platte.and_then(|(id, _)| sim.velocity_at(id, p)).unwrap_or(Vec3::ZERO);
                // (on a deck that drives: against that)
                let unter = unterlage.filter(|u| u.deck == wer);
                let vp = sim.velocity_at(self.koerper, p).unwrap_or(Vec3::ZERO) - unter.map_or(mit, |u| sim.velocity_at(u.traeger, p).unwrap_or(Vec3::ZERO) - u.zieht);
                let feder = bau.feder * bau.feder_je[i];
                let mut kraft = feder * druck.min(bau.ein + bau.ruhe) - bau.daempfer * vp.dot(up);
                if hoch > bau.ein {
                    kraft += 4.25 * feder * (hoch - bau.ein);
                }
                if kraft <= 0.0 {
                    continue;
                }
                // (autos.rs: metal gives way before it throws it up)
                let kraft = kraft.min(if auto.is_some() { 3.2 } else { 12.0 } * teil * 9.81);
                r.traegt = true;
                if let Some(a) = auto {
                    tritte.push((a, p, kraft));
                }
                // the track's grip
                // (a wheel that is steered rolls its own way)
                let hin = if rad { l.rot.rotate(dreh([bau.rad_lenkt(i, self.lenk, self.lenk_gegen), 0.0]).rotate(VORN)) } else { ahead };
                let f = (hin - normal * hin.dot(normal)).normalize_or_zero();
                let q = normal.cross(f);
                let grenze = kraft * DT;
                let (griff, quer) = if unter.is_some() { (crate::tieflader::LOSE_HAELT, crate::tieflader::LOSE_HAELT) } else if rad { (0.85, RAD_QUER) } else if auto.is_some() { (crate::autos::GRIFF, 0.7 * crate::autos::GRIFF) } else { (GRIFF, GRIFF_QUER * self.gleitet) };
                let teil = teil * unter.map_or(1.0, |u| u.mit);
                // (a wheel the motor does not turn rolls along; the brake is on all of them)
                let tempo = if rad && (!bau.getrieben[i] || rollt_frei) && !bremst || self.geschleppt {
                    vp.dot(f)
                } else {
                    kette.tempo
                };
                // (on a bridge that lies askew under it: what gravity will do with the weight on this wheel is held already, or it would creep to
                // the lower side)
                let faellt = if platte.is_some() { Vec3::Y * grenze } else { Vec3::ZERO };
                let packt = 0.8 * platte.map_or(1.0, |(_, m)| crate::schwimmbruecke::weich(m, bau.w.masse));
                let jl = clamp((tempo - vp.dot(f)) * teil * packt * gewicht(p, f) + faellt.dot(f), -griff * grenze, griff * grenze);
                let jq = clamp(-vp.dot(q) * teil * packt * gewicht(p, q) + faellt.dot(q), -quer * grenze, quer * grenze);
                kraefte.push((up * grenze + f * jl + q * jq, p, unter.map(|u| u.traeger)));
                if let Some((id, _)) = platte {
                    drueckt.push((id, up * grenze + f * jl + q * jq, p));
                    schwankt = mit;
                }
            }
        }
        if self.umlauf && !bremst && !self.geschleppt {
            self.raupen(sim, &l, kraefte.iter().map(|k| k.0.dot(up)).sum::<f64>() / DT, &mut kraefte);
        }
        for (j, p, traeger) in kraefte {
            sim.apply_impulse(self.koerper, j, p);
            if let Some(t) = traeger {
                sim.apply_impulse(t, -j, p);
            }
        }
        (self.drueckt, self.unter) = (drueckt, schwankt);
        (self.autos, self.tritte) = (autos, tritte);
    }

    /// its rollers hang in the air, or most of them (`getragen`: what they carry, N): the tracks still run round its nose, its tail, along its sides.  Where the hull lies
    /// on something there they pull it on, over a ridge between its rollers, up a heap before its nose
    fn raupen(&self, sim: &Simulation, l: &Iso, getragen: f64, kraefte: &mut Vec<(Vec3, Vec3, Option<BodyId>)>) {
        let bau = &self.bau;
        let fehlt = bau.w.masse * 9.81 - getragen;
        if fehlt < 0.3 * bau.w.masse * 9.81 {
            return;
        }
        let Some(k) = sim.world().body(self.koerper) else { return };
        let mut an = Vec::new();
        sim.world().contacts(&k.shape, &k.iso, 0.03, &Filter { exclude: Some(self.koerper), ..Filter::mask(EBENE_WELT) }, &mut an);
        // (between the tracks it lies on bare metal; what is over it holds nobody up)
        let innen = bau.spur - 0.5 * bau.breite - 0.05;
        let up = l.rot.rotate(Vec3::Y);
        let ahead = l.rot.rotate(VORN);
        an.retain(|(_, c)| {
            let o = l.inverse_transform_point(c.point);
            o.x.abs() > innen && c.normal.dot(up) > -0.1 && (c.normal.dot(up) > 0.25 || c.normal.dot(ahead).abs() > 0.5)
        });
        let n = an.len() as f64;
        for (_, c) in &an {
            let seite = usize::from(l.inverse_transform_point(c.point).x < 0.0);
            let f = (ahead - c.normal * ahead.dot(c.normal)).normalize_or_zero();
            let v = sim.velocity_at(self.koerper, c.point).unwrap_or(Vec3::ZERO);
            let grenze = GRIFF * fehlt / n * DT;
            let j = clamp((self.ketten[seite].tempo - v.dot(f)) * bau.w.masse * 0.5 / n, -grenze, grenze);
            kraefte.push((f * j, c.point, None));
        }
    }

    /// the hatch is open while the commander stands in it, or who aims over an open machine gun's sights
    pub(crate) fn luke_tick(&mut self, drin: bool) {
        let steht = self.platz == Platz::Kommandant || self.platz == Platz::Richtschuetze && self.bau.zielart() == crate::sicht::Zielart::Kimme;
        self.luke = hin(self.luke, if drin && steht { 1.0 } else { 0.0 }, DT / LUKE_ZEIT);
    }

    /// the tracks' speeds from the driver's wishes
    pub(crate) fn lenken(&mut self, b: Option<&Befehl>, v: f64) {
        let w = self.bau.w;
        if let Some(f) = &self.flug {
            // (its wheels only roll out; the motor is the rotor's)
            self.drehzahl = f.dreht * w.drehzahl[1];
            self.gas = hin(self.gas, if f.luft { 0.5 + 0.5 * b.map_or(0.0, |b| b.vor.abs().max(f64::from(u8::from(b.bremse)))) } else { 0.1 * f.dreht }, 2.0 * DT);
            return;
        }
        if let Some(z) = self.zug.as_ref().filter(|_| self.bau.nachlaeufer()) {
            // (the front one's motor drives them: glied.rs; torn they stand)
            let t = if self.schaden.kette == [0.0; 2] { z.zieht } else { [0.0; 2] };
            (self.fahrt, self.wende, self.drehzahl, self.gas) = (0.5 * (t[0] + t[1]), 0.0, 0.0, 0.0);
            for (k, t) in self.ketten.iter_mut().zip(t) {
                k.tempo = t;
                k.weg += t * DT;
            }
            return;
        }
        let leer = Befehl { bremse: true, ..Befehl::default() };
        let motor = self.teil(|t| t == Teil::Motor);
        let an = b.is_some() && motor > 0.0;
        // (a torn track, a dead motor: it stays where it is)
        let b = b.filter(|_| self.faehrt()).unwrap_or(&leer);
        let matt = 0.40 + 0.60 * motor.min(self.teil(|t| t == Teil::Getriebe));
        // (every flat tyre costs)
        let matt = matt / (1.0 + 0.35 * self.schaden.reifen.count_ones() as f64);
        // (what it pulls costs it most of all as it starts)
        let zieht = w.masse / (w.masse + self.last);
        let (schnell, matt) = (matt * (0.55 + 0.45 * zieht), matt * zieht);
        // (a heavy train climbs as fast as its motor lifts it: tieflader.rs)
        let schnell = if self.bau.sattel && self.steigt > 0.0 { schnell.min(w.kraft * w.masse / ((w.masse + self.last) * 9.81 * self.steigt) / w.vor) } else { schnell };
        // (what it does with a container lets it go no faster: hakenlader.rs, containerheber.rs)
        let schnell = schnell * self.grenze;
        let soll = if b.bremse { 0.0 } else if b.vor > 0.0 { w.vor * schnell * b.vor.min(1.0) } else { w.zurueck * b.vor.max(-1.0) };
        let soll = clamp(soll, -self.schritt, self.schritt);
        // (with the head on its mast a walk at most)
        let soll = if self.mast_haelt() { clamp(soll, -crate::mast::SCHRITT, crate::mast::SCHRITT) } else { soll };
        // (the motor's pull falls with the speed; against the way it rolls it brakes)
        let gegen = soll * self.fahrt < -1e-9 || b.bremse || self.fahrt.abs() > self.schritt + 0.2 || self.grenze == 0.0 && self.fahrt > 0.0;
        self.fussbremse = gegen;
        let rate = if gegen {
            // (a forklift brakes so that a box on another stays there)
            if self.bau.gabel.is_some() { 0.7 * BREMSE } else if self.bau.antrieb == Antrieb::Rad { 1.5 * BREMSE * if self.bau.sattel { 0.42 + 0.58 * zieht } else { 1.0 } } else { BREMSE }
        } else if soll.abs() > self.fahrt.abs() {
            w.anzug.min(w.kraft / self.fahrt.abs().max(1.0)) * matt
        } else {
            AUSROLLEN
        };
        self.fahrt = hin(self.fahrt, soll, rate * DT);
        // (waten.rs) the water before it holds it back, however hard the motor pulls
        let nass = crate::waten::hoechstens(self);
        if self.fahrt.abs() > nass {
            self.fahrt = hin(self.fahrt, clamp(self.fahrt, -nass, nass), 2.0 * BREMSE * DT);
        }
        // (held up by a wall the tracks slip, but do not race)
        self.fahrt = clamp(self.fahrt, v - 1.4, v + 1.4);
        if self.bau.antrieb == Antrieb::Rad {
            // the wheels follow the hand (fahrwerk.rs); the hull turns as they roll
            self.einschlagen(clamp(b.seite, self.lenkt_bis[0], self.lenkt_bis[1]), v);
            self.wende = 0.0;
        }
        // steering: back it goes round as a car does
        let seite = if self.fahrt < -0.3 { -b.seite } else { b.seite };
        let seite = if self.bau.antrieb == Antrieb::Rad { 0.0 } else { seite };
        let grenze = w.wenden.min(KURVE / self.fahrt.abs().max(0.1));
        // (no tighter than its narrowest circle: standing, it does not turn at all)
        let grenze = if w.kreis > 0.0 { grenze.min(self.fahrt.abs() / w.kreis) } else { grenze };
        self.wende = hin(self.wende, -clamp(seite, -1.0, 1.0) * grenze, WENDEN_AUF * DT);
        // (the left track, the right one)
        let mut tempo = [1.0, -1.0].map(|x| self.fahrt - self.wende * x * self.bau.spur * SCHLUPF);
        if !w.gegenlauf {
            // (the inner track does not run backwards, it stops; the outer one runs the faster, and the hull turns as fast about it)
            let vor = if self.fahrt < 0.0 { -1.0 } else { 1.0 };
            let [l, r] = tempo;
            if l * vor < 0.0 {
                tempo = [0.0, r - l];
            } else if r * vor < 0.0 {
                tempo = [l - r, 0.0];
            }
        }
        for (k, t) in self.ketten.iter_mut().zip(tempo) {
            k.tempo = t;
            k.weg += t * DT;
        }
        if !self.am_hubarm {
            self.vorn_weg = [0, 1].map(|k| self.vorn_weg[k] + tempo[k] * DT);
        }
        // the motor: four gears, idling when nobody asks
        let t = self.ketten[0].tempo.abs().max(self.ketten[1].tempo.abs());
        let gang = [0.0, 0.21 * w.vor, 0.438 * w.vor, 0.705 * w.vor];
        let i = gang.iter().rposition(|g| t >= *g).unwrap_or(0);
        let oben = if i + 1 < gang.len() { gang[i + 1] } else { 1.095 * w.vor };
        let [leer, voll] = w.drehzahl;
        let spanne = (voll - leer) / 1320.0;
        let dreht = if an { leer + spanne * (420.0 * (if i == 0 { t / gang[1] } else { 1.0 }) + 900.0 * (t - gang[i]) / (oben - gang[i]) * if i == 0 { 0.6 } else { 1.0 }) } else { 0.0 };
        self.drehzahl = hin(self.drehzahl, dreht, 2600.0 * DT);
        self.gas = hin(self.gas, if an { b.vor.abs().max(b.seite.abs() * 0.8).min(1.0) } else { 0.0 }, 3.0 * DT);
    }

    /// the seats, what the player's eye and hand do in them
    pub(crate) fn setzen(&mut self, b: Option<&Befehl>) {
        let Some(b) = b else { return };
        // (an aircraft has one seat but for the desks of the Pegasus, a forklift too; beside a trailer one stands)
        let einer = self.jet().is_some_and(|j| j.kabine.is_none()) || self.bau.gabel.is_some() || self.bau.sattel || self.bau.zivil.is_some();
        let platz = b.platz.filter(|p| self.hat_platz(*p)).map(|p| if self.bau.lastanhaenger() { Platz::Kommandant } else if p == Platz::Richtschuetze && einer {
            // (a civil car: the pad's button that takes the next seat goes on to the view from outside)
            if self.bau.zivil.is_some() && self.platz == Platz::Fahrer { Platz::Kommandant } else { Platz::Fahrer }
        } else { p });
        if let Some(p) = platz.filter(|p| *p != self.platz) {
            self.platz = p;
            // (the driver looks ahead, out of his visor)
            (self.kopf, self.kzf) = ([0.0, crate::gefahren::blick(&self.bau)], false);
        }
        let zoom = self.bau.w.zoom;
        match self.platz {
            Platz::Kommandant => {}
            // (the crane's operator looks round from where the hook hangs)
            Platz::Richtschuetze if self.kran.is_some() => {
                self.kopf = [clamp(self.kopf[0] - b.blick[0], -2.4, 2.4), clamp(self.kopf[1] - b.blick[1], -1.5, 1.5)];
            }
            // (mast.rs)
            Platz::Beobachter if self.mast.is_some() => {}
            Platz::Beobachter => {
                self.kopf[0] = game::camera::wrap_angle(self.kopf[0] - b.blick[0]);
                self.kopf[1] = clamp(self.kopf[1] - b.blick[1], BEOBACHTER_HOCH[0], BEOBACHTER_HOCH[1]);
            }
            Platz::Richtschuetze => {
                if b.zoom != 0.0 {
                    self.stufe = if b.zoom > 0.0 { (self.stufe + 1).min(zoom.len() - 1) } else { self.stufe.saturating_sub(1) };
                }
                self.zoom += (zoom[self.stufe] - self.zoom) * 0.22;
            }
            Platz::Fahrer => {
                // (the wheel: his eye at the machine gun's telescope, or back at the visor, looking where it did)
                if b.zoom != 0.0 && self.bau.bug_mg.is_some() && self.kzf != (b.zoom > 0.0) {
                    self.kzf = b.zoom > 0.0;
                    self.kopf = self.bug;
                }
                let (seite, hoch) = if self.kzf { (BUG_SEITE, BUG_HOCH) } else { self.fahrersicht().kopf() };
                // (the telescope is turned with the gun: slower, as its picture is larger)
                let fein = if self.kzf { 0.55 } else { 1.0 };
                self.kopf[0] = clamp(self.kopf[0] - b.blick[0] * fein, -seite, seite);
                self.kopf[1] = clamp(self.kopf[1] - b.blick[1] * fein, hoch[0], hoch[1]);
            }
        }
    }

    /// the turret and the gun by the gunner's keys: they gather speed, run at theirs while a key is held and come to rest; in the other
    /// seats they stay as they are in the hull.  (The finer the sight, the softer the start too: a short press is a small step.)  A crew
    /// of its own names the place and they go there.  A stabilised gun stays on its target while the hull moves under it
    fn zielen(&mut self, hand: &Hand, l: &Iso) {
        let w = self.bau.w;
        let richtet = match hand {
            Hand::Niemand => false,
            Hand::Spieler(_) => self.platz == Platz::Richtschuetze,
            Hand::Besatzung(_) => true,
        };
        if let Some(d) = self.halten.filter(|_| richtet && w.stabil != Stabil::Nichts && self.kranz() > 0.0) {
            let q = im_rumpf(l, d);
            // (what the hull did in one tick, not a jump)
            let dt = game::camera::wrap_angle(q[0] - self.turm);
            if w.stabil == Stabil::Ganz && dt.abs() < 0.05 {
                self.turm = game::camera::wrap_angle(self.turm + dt);
            }
            if (q[1] - self.rohr).abs() < 0.05 {
                self.rohr = clamp(q[1], self.rohr_tief(), self.rohr_hoch());
            }
        }
        let k = self.kranz();
        match hand {
            Hand::Besatzung(a) => {
                let soll = a.richten.unwrap_or([self.turm, self.rohr]);
                // (as fast as it may still stop in time)
                let hin_zu = |d: f64, tempo: f64, auf: f64| clamp(d.signum() * (sqrt(1.6 * auf * d.abs()) - 0.5 * auf * DT).max(0.0), -tempo, tempo);
                let dt = game::camera::wrap_angle(soll[0] - self.turm);
                let dr = clamp(soll[1], self.rohr_tief(), self.rohr_hoch()) - self.rohr;
                self.turm_tempo = hin(self.turm_tempo, hin_zu(dt, w.turm_tempo * k, w.turm_auf), 2.0 * w.turm_auf * DT);
                self.rohr_tempo = hin(self.rohr_tempo, hin_zu(dr, w.rohr_tempo * k.min(1.0), w.rohr_auf), 2.0 * w.rohr_auf * DT);
                // (the last bit in one go)
                if dt.abs() < 0.0006 && self.turm_tempo.abs() < 0.02 && k > 0.0 {
                    (self.turm, self.turm_tempo) = (self.turm + dt, 0.0);
                }
                if dr.abs() < 0.0006 && self.rohr_tempo.abs() < 0.02 && k > 0.0 {
                    (self.rohr, self.rohr_tempo) = (self.rohr + dr, 0.0);
                }
            }
            _ => {
                let (seite, hoch) = match hand {
                    Hand::Spieler(b) if richtet => (clamp(b.seite, -1.0, 1.0), clamp(b.vor, -1.0, 1.0)),
                    _ => (0.0, 0.0),
                };
                let fein = self.fein();
                self.turm_tempo = hin(self.turm_tempo, -seite * w.turm_tempo * fein * k, w.turm_auf * fein * DT);
                self.rohr_tempo = hin(self.rohr_tempo, hoch * w.rohr_tempo * fein * if k > 0.0 { 1.0 } else { 0.4 }, w.rohr_auf * fein * DT);
            }
        }
        let vorher = self.turm;
        self.turm = game::camera::wrap_angle(self.turm + self.turm_tempo * DT);
        if w.schwenk < core::f64::consts::PI {
            self.turm = clamp(self.turm, -w.schwenk, w.schwenk);
        }
        self.am_mast_vorbei(vorher);
        // (its own crane or bridge in the way: the gun climbs over it first, the turret waits; where no height is free it turns past and holds
        // its fire: `versperrt`)
        let steigt = w.rohr_tempo * DT;
        if let Some(q) = self.bau.frei(self.turm).filter(|_| self.schussfeld_gilt() && self.turm != vorher) {
            if self.rohr + 0.5 * steigt < q[0] || self.rohr - 0.5 * steigt > q[1] {
                (self.turm, self.turm_tempo) = (vorher, 0.0);
                self.rohr = hin(self.rohr, clamp(self.rohr, q[0], q[1]), steigt);
            }
        }
        // (a gun knocked off its trunnions sinks)
        let r = if self.kanone_ganz() { self.rohr + self.rohr_tempo * DT } else { hin(self.rohr, 0.7 * w.rohr[0], 0.12 * DT) };
        self.rohr = clamp(r, self.rohr_tief(), self.rohr_hoch());
        if self.rohr != r {
            self.rohr_tempo = 0.0;
        }
        self.halten = richtet.then(|| self.rohr_lage(l).rot.rotate(VORN));
    }

    /// how low the gun goes where it points now: over its own engine deck a tank's barrel stays up
    pub fn rohr_tief(&self) -> f64 {
        let w = &self.bau.w;
        let frei = if self.schussfeld_gilt() { self.bau.frei(self.turm).map_or(w.rohr[0], |q| q[0]) } else { w.rohr[0] };
        if self.bau.antrieb != Antrieb::Kette || self.bau.art.dienst() {
            return frei;
        }
        let hinten = clamp((self.turm.abs() - 105.0 * GRAD) / (25.0 * GRAD), 0.0, 1.0);
        frei.max(w.rohr[0] * (1.0 - 0.65 * hinten))
    }

    /// how high (under its own bridge a machine gun stays down)
    pub fn rohr_hoch(&self) -> f64 {
        let ganz = self.bau.w.rohr[1];
        if self.schussfeld_gilt() { self.bau.frei(self.turm).map_or(ganz, |q| q[1]).max(self.rohr_tief()) } else { ganz }
    }

    /// what stands on the hull stands where the table was reckoned: its bridge is on it, its crane at rest
    fn schussfeld_gilt(&self) -> bool {
        !self.bruecke_weg
    }

    /// its own hull is before the muzzle
    pub fn versperrt(&self) -> bool {
        self.schussfeld_gilt() && self.bau.frei(self.turm).is_none_or(|q| self.rohr < q[0] - 0.012 || self.rohr > q[1] + 0.012)
    }

    /// the weapon can go where the sight looks: an aircraft's gun has turned there, a guided missile sees that way from its rail (the
    /// rockets go as far as their pods give, the display shows where)
    pub fn reicht(&self, sim: &Simulation) -> bool {
        let w = self.waffe();
        if self.jet().is_some() {
            return true;
        }
        match w.flug {
            Flugart::Geschoss => self.flug.as_ref().is_none_or(|f| f.folgt),
            Flugart::Lenk => {
                let schiene = an_iso(&self.bau, &self.lage(sim), self.turm, self.rohr, &self.gelenke, self.bau.raketen_an).rot.rotate(VORN);
                self.zielblick(sim).is_none_or(|v| v.forward.dot(schiene) > SCHIENE)
            }
            _ => true,
        }
    }

    /// a guided missile needs its target before it leaves: the tank nearest to the middle of the sight, in sight, for a moment
    fn fangen(&mut self, sim: &Simulation, ziele: &[Ziel], hand: Hand) {
        let radar = self.bau.w.radar && self.waffe().flug == Flugart::Geschoss;
        if self.waffe().flug != Flugart::Lenk && !radar || matches!(hand, Hand::Niemand) {
            self.fang = None;
            return;
        }
        let _zeit = messe(Uhr::Fangen);
        // (the long looks over the land: every fifth tick, each at its own)
        const JEDEN: u64 = 5;
        self.fang_uhr += 1;
        if !(self.fang_uhr + self.nr as u64).is_multiple_of(JEDEN) && self.fang.is_none_or(|f| ziele.get(f.0).is_some_and(|z| !z.wrack)) {
            return;
        }
        // (an aircraft's weapons look where its pilot wants to go, as far as each of them can)
        let w = self.waffe();
        let (reicht, kegel) = if w.reichweite > 0.0 { (w.reichweite, w.kegel) } else { (2500.0, if radar { 0.92 } else { 0.978 }) };
        let eigen = self.jet().map(|j| (self.lage(sim).transform_point(self.bau.mitte), einheit(j.ziel, VORN)));
        let (o, d) = match (self.zielblick(sim), hand) {
            _ if eigen.is_some() => eigen.unwrap_or((Vec3::ZERO, VORN)),
            (Some(v), Hand::Spieler(_)) => (v.eye, v.forward),
            _ => {
                let (m, r) = self.bohrung(sim);
                let r = if self.flug.is_some() { self.visier_richtung(&self.lage(sim)) } else { r };
                (m - r * (self.bau.muendung + 0.5), r)
            }
        };
        let mut best: Option<(f64, usize)> = None;
        for (i, z) in ziele.iter().enumerate().filter(|(i, z)| *i != self.nr && !z.wrack && (!radar || z.luft && z.seite != self.seite && !z.stoert) && (w.sucht == Sucht::Alles || z.luft == (w.sucht == Sucht::Luft))) {
            let w = z.wanne_mitte() - o;
            let weit = w.length();
            let c = w.dot(d) / weit.max(1.0);
            // (an aircraft's: rather one of the other side)
            let rang = c + if eigen.is_some() && z.seite != self.seite { 0.03 } else { 0.0 };
            // (12 degrees about the middle, 2.5 km, nothing of the town before it)
            if self.wolken.verdeckt(o, z.wanne_mitte()) {
                continue;
            }
            // (the radar looks wider)
            if weit < reicht && c > kegel && best.is_none_or(|b| rang > b.0) && { zaehle(Uhr::StrahlFang, 1); true } && sim.world().ray_cast(o, w * (1.0 / weit), weit - 2.5, &Filter::mask(EBENE_WELT | EBENE_TUER)).is_none() {
                best = Some((rang, i));
            }
        }
        self.fang = best.map(|(_, i)| (i, match self.fang {
            Some((j, t)) if j == i => (t + JEDEN as f64 * DT).min(FANG),
            _ => 0.0,
        }));
    }

    /// the joints one works with, in their order (their numbers in Bauart::gelenke)
    pub fn arme(&self) -> Vec<usize> {
        // (what goes with the steering, with the motor, with another one nobody moves by hand)
        let von_selbst = |k: usize| self.bau.zivil.as_ref().is_some_and(|z| z.knick == Some(k) || z.dreht.contains(&k) && self.bau.gelenke[k].name != "trommel" || z.halb_mit.is_some_and(|h| h.0 == k));
        self.bau.gelenke.iter().enumerate().filter(|(k, g)| g.nutzen == Nutzen::Arm && !von_selbst(*k)).map(|(k, _)| k).collect()
    }

    /// the working place: one key takes and leaves it, the numbers choose a joint, ahead and back move it, left and right the one that turns
    fn arbeiten(&mut self, b: Option<&Befehl>) {
        let Some(b) = b else {
            self.arbeitet = false;
            return;
        };
        let arme = self.arme();
        // (a forklift's driver works from his seat too; a howitzer's loading aid is no crane, its key is the map's)
        if arme.is_empty() || self.bau.w.haubitze || self.platz != Platz::Kommandant && !((self.bau.gabel.is_some() || self.bau.zivil.is_some()) && self.platz == Platz::Fahrer) {
            self.arbeitet = false;
            return;
        }
        if b.arbeit {
            self.arbeitet = !self.arbeitet;
        }
        if !self.arbeitet {
            return;
        }
        if let Some(k) = b.waffe.filter(|k| (*k as usize) < arme.len()) {
            self.griff = k as usize;
        }
        let g = self.bau.clone();
        // (what turns about the upright goes with left and right, whichever is chosen; a forklift's forks move to the sides)
        let dreht = arme.iter().copied().find(|&k| g.gelenke[k].art != Bewegung::Schub && g.gelenke[k].achse.y.abs() > 0.5)
            .or_else(|| g.gabel.as_ref().map(|b| b.an));
        for (k, will) in [(Some(arme[self.griff.min(arme.len() - 1)]), b.vor), (dreht, -b.seite)] {
            let Some(k) = k.filter(|_| will != 0.0) else { continue };
            let x = &g.gelenke[k];
            let (lo, hi) = (x.von.min(x.bis), x.von.max(x.bis));
            // (an axis may look either way: left is left)
            let sinn = if Some(k) == dreht && x.achse.y < 0.0 { -1.0 } else { 1.0 };
            let will = if self.traegt_nicht && Some(k) == g.gabel.as_ref().map(|b| b.hub) { will.min(0.0) } else { will };
            self.gelenke[k] = clamp(self.gelenke[k] + sinn * clamp(will, -1.0, 1.0) * x.tempo * DT, lo, hi);
        }
        for (k, x) in g.gelenke.iter().enumerate() {
            if let Some(w) = x.wie {
                // (what turns goes as far of its own way as the other one of its: a plough's wings unfold while it comes down)
                let v = &g.gelenke[w];
                self.gelenke[k] = if x.art == Bewegung::Dreh && v.art == Bewegung::Dreh { x.von + (self.gelenke[w] - v.von) / (v.bis - v.von) * (x.bis - x.von) } else { self.gelenke[w] };
            }
        }
    }

    /// the howitzer's map: one key opens and shuts it, the gunner's keys move the place; a crew names its place
    fn leiten(&mut self, hand: Hand, l: &Iso) {
        if !self.bau.w.haubitze {
            return;
        }
        if !self.bereit() {
            self.feuerleit = None;
            return;
        }
        match hand {
            Hand::Niemand => self.feuerleit = None,
            Hand::Besatzung(a) => self.feuerleit = a.bogen,
            Hand::Spieler(b) => {
                if b.arbeit {
                    self.feuerleit = match self.feuerleit {
                        Some(_) => None,
                        None => Some(l.pos + l.rot.rotate(VORN) * 400.0),
                    };
                    self.platz = Platz::Richtschuetze;
                }
                if self.platz != Platz::Richtschuetze {
                    self.feuerleit = None;
                }
                // (as fast over the ground as the picture is large)
                let v = 0.55 * self.karte_hoch() * DT;
                if let Some(p) = self.feuerleit.as_mut() {
                    (p.x, p.z) = (p.x + clamp(b.seite, -1.0, 1.0) * v, p.z - clamp(b.vor, -1.0, 1.0) * v);
                }
            }
        }
    }

    /// where the gun has to point for a target the radar holds: ahead of it, above it
    pub fn radar_richtung(&self, ziele: &[Ziel], hand: &Hand, l: &Iso) -> Option<[f64; 2]> {
        let frei = match hand {
            Hand::Spieler(b) => self.platz == Platz::Richtschuetze && b.seite == 0.0 && b.vor == 0.0,
            _ => false,
        };
        let z = ziele.get(self.fang.filter(|f| f.1 >= 0.4 * FANG && frei && self.bau.w.radar)?.0)?;
        Some(im_rumpf(l, self.vorhalt(z, l)))
    }

    /// the direction from the gun to where a target will be when the shell is there
    pub fn vorhalt(&self, z: &Ziel, l: &Iso) -> Vec3 {
        let m = turm_iso(&self.bau, l, self.turm).transform_point(Vec3::new(0.0, self.bau.zapfen[0], self.bau.zapfen[1]));
        let o = z.wanne_mitte();
        let mut p = o;
        for _ in 0..4 {
            let t = (p - m).length() / self.waffe().v0;
            p = o + z.tempo * t + Vec3::new(0.0, 0.5 * 9.81 * t * t, 0.0);
        }
        einheit(p - m, VORN)
    }

    /// which way the rockets leave when somebody looks there: the pods give a little
    pub fn raketen_richtung(&self, l: &Iso, d: Vec3) -> Vec3 {
        behaelter(l, d, 5.0 * GRAD, 16.0 * GRAD)
    }

    /// a rocket or a missile leaves its pod or its rail
    fn starten(&mut self, sim: &Simulation, ziele: &[Ziel], spieler: bool) {
        let w = self.waffe();
        let l = self.lage(sim);
        let k = self.waffen[self.wahl].fiel as usize;
        let voraus = l.rot.rotate(VORN);
        // (what hangs under an aircraft falls off its rail and goes where its nose points)
        if let Some(t) = self.bau.luft.as_ref().and_then(|f| f.jet.as_ref()) {
            let meine: Vec<Vec3> = t.lasten.iter().filter(|x| x.waffe == self.wahl).map(|x| x.ort).collect();
            let p = l.transform_point(meine.get(k.wrapping_sub(1) % meine.len().max(1)).copied().unwrap_or(self.bau.mitte));
            self.ruhig = 0;
            self.seit = 1.0e6;
            if let Some(j) = self.flug.as_mut().and_then(|f| f.jet.as_mut()) {
                j.schacht = 1.5;
            }
            self.abschuss = Some((p - l.rot.rotate(Vec3::Y) * 0.4, voraus, self.fang.filter(|f| f.1 >= FANG).map(|f| f.0)));
            self.schuss = Some(Schuss { nr: self.schuss.map_or(0, |s| s.nr) + 1, muendung: p, richtung: voraus, kaliber: w.kaliber, flug: w.flug });
            self.laute.push(Laut { art: if w.gleitet { LautArt::Gurt } else { LautArt::Raketenstart }, ort: p });
            return;
        }
        let (o, r, ziel) = if w.flug == Flugart::Lenk {
            let i = an_iso(&self.bau, &l, self.turm, self.rohr, &self.gelenke, self.bau.raketen_an);
            let n = self.bau.raketen.len().max(1);
            let p = self.bau.raketen.get(k.wrapping_sub(1) % n).copied().unwrap_or(Vec3::new(0.0, self.bau.dach + 0.5, 0.0));
            let ziel = self.fang.filter(|f| f.1 >= FANG).map(|f| f.0);
            (i.transform_point(p), i.rot.rotate(VORN), ziel)
        } else {
            let b = self.bau.luft.as_ref().map(|f| f.behaelter.as_slice()).unwrap_or(&[]);
            let p = b.get(k % b.len().max(1)).map_or(Vec3::new(0.0, self.bau.dach, 0.0), |b| b.0);
            (l.transform_point(p), voraus, None)
        };
        // (to the point its sight shows)
        let d = match self.zielblick(sim).filter(|_| spieler) {
            Some(mut v) => {
                // (a rocket goes to the display's mark)
                if w.flug != Flugart::Lenk {
                    v.forward = self.raketen_richtung(&l, v.forward);
                }
                let mut p = self.blickpunkt(sim, ziele, &v, WEIT);
                // (an unguided one sinks a little on its way: the sight has reckoned with it)
                if w.flug != Flugart::Lenk {
                    let t = (p - o).length() / w.v0.max(1.0);
                    p.y += 0.5 * crate::gefecht::schwere(w) * t * t;
                }
                (p - o).normalize_or_zero()
            }
            // (a crew of its own lays the pods and the rails with the gun)
            None if self.flug.is_some() => self.visier_richtung(&l),
            None => r,
        };
        // (a pod's rockets leave it nearly straight, a missile has to see its target)
        let d = match (w.flug, self.flug.is_some()) {
            (Flugart::Lenk, _) => if d.dot(r) > SCHIENE { d } else { r },
            // (the pods hang metres beside the sight: near by they look inwards a little more)
            _ if spieler => behaelter(&l, d, 11.0 * GRAD, 22.0 * GRAD),
            _ => self.raketen_richtung(&l, d),
        };
        let d = streuen(d, self.schuss.map_or(0, |s| s.nr) + 977, w.streut);
        self.ruhig = 0;
        self.seit = 1.0e6;
        self.abschuss = Some((o + d * 1.2, d, ziel));
        self.schuss = Some(Schuss { nr: self.schuss.map_or(0, |s| s.nr) + 1, muendung: o, richtung: d, kaliber: w.kaliber, flug: w.flug });
        self.laute.push(Laut { art: LautArt::Raketenstart, ort: o });
    }

    fn feuern(&mut self, sim: &mut Simulation, ziele: &[Ziel], spieler: bool) {
        if !self.waffe().rohrwaffe() {
            self.starten(sim, ziele, spieler);
            return;
        }
        let w = self.waffe();
        // (only a telescope with its graticule leaves the drop to the gunner: its marks say how far to hold over)
        let rechner = self.bau.w.rechner || self.bau.zielart() != crate::sicht::Zielart::Fernrohr;
        let (m, r) = self.muendung_von(sim, w);
        // to what the sight's middle shows; a tank that measures the distance lifts the gun for the shell's drop
        let d = match self.zielblick(sim).filter(|_| spieler && self.jet().is_none()) {
            Some(v) => {
                let mut p = self.blickpunkt(sim, ziele, &v, WEIT);
                if rechner {
                    let t = (p - m).length() / w.v0;
                    p.y += 0.5 * 9.81 * t * t;
                }
                (p - m).normalize_or_zero()
            }
            None => r,
        };
        // (a gun that cannot follow the sight fires where it points; so does one the radar or the map has laid)
        let gefuehrt = self.feuerleit.is_some() || self.bau.w.radar && self.fang.is_some();
        let d = if d.dot(r) > 0.995 || self.flug.is_none() && !gefuehrt { d } else { r };
        if let Some(p) = self.feuerleit {
            self.abschuss_v = self.bogen(&self.lage(sim), p).1;
        }
        // (a gun with a blow in it does not hold its line)
        let g = self.teil(|t| t == Teil::Geschuetz);
        let d = if w.streut > 0.0 { streuen(d, self.schuss.map_or(0, |s| s.nr) + 977, w.streut) } else { d };
        let d = if g < 0.7 { streuen(d, self.schuss.map_or(0, |s| s.nr) + 31, 0.010 * (1.0 - g)) } else { d };
        // the hull rocks back
        sim.apply_impulse(self.koerper, r * -w.rueckstoss, m - r * self.bau.muendung);
        self.ruhig = 0;
        self.seit = 0.0;
        // (a tank so near that the barrel reaches into it is hit all the same: the shell begins before it)
        let o = m - r * (self.bau.muendung - 0.8);
        let davor = ziele.iter().enumerate().filter(|(i, _)| *i != self.nr).filter_map(|(_, z)| z.strahl(o, r)).map(|x| x.0).fold(f64::INFINITY, f64::min);
        self.abschuss = Some(if davor < self.bau.muendung - 0.8 { (o + r * (davor - 0.1), r, None) } else { (m - d * 1.5, d, None) });
        self.schuss = Some(Schuss { nr: self.schuss.map_or(0, |s| s.nr) + 1, muendung: m, richtung: d, kaliber: w.kaliber, flug: w.flug });
        self.laute.push(Laut { art: if w.kaliber >= 60.0 && w.rohrwaffe() { LautArt::Kanone } else if w.rohrwaffe() { LautArt::Maschinenkanone } else { LautArt::Raketenstart }, ort: m });
    }

    /// the two machine guns: beside the gun the gunner's, in the bow the driver's
    fn maschinengewehre(&mut self, sim: &mut Simulation, ziele: &[Ziel], l: &Iso, hand: &Hand) {
        let _zeit = messe(Uhr::Mgs);
        let (abzug, ki) = match hand {
            Hand::Niemand => (false, false),
            Hand::Spieler(b) => (b.mg, false),
            Hand::Besatzung(a) => (a.mg, true),
        };
        // the bow's ball follows the driver's eye: to the point he looks at; at its telescope the hand turns it
        if let Some(kugel) = self.bau.bug_mg.filter(|_| self.platz == Platz::Fahrer && !ki) {
            let soll = if self.kzf {
                Some(self.kopf)
            } else {
                self.ansicht(sim).map(|v| im_rumpf(l, (self.blickpunkt(sim, ziele, &v, MG_WEIT) - l.transform_point(kugel)).normalize_or_zero()))
            };
            if let Some(w) = soll {
                self.bug[0] = hin(self.bug[0], clamp(w[0], -BUG_SEITE, BUG_SEITE), BUG_TEMPO * DT);
                self.bug[1] = hin(self.bug[1], clamp(w[1], BUG_HOCH[0], BUG_HOCH[1]), BUG_TEMPO * DT);
            }
        }
        for k in 0..2 {
            let bug = k == 1;
            if bug && self.bau.bug_mg.is_none() {
                continue;
            }
            let hand = abzug && if ki { !bug } else { self.platz == if bug { Platz::Fahrer } else { Platz::Richtschuetze } };
            let leer = self.mg[k].laedt == 0.0;
            let faellt = self.mg[k].tick(&self.bau, hand);
            if leer && self.mg[k].laedt > 0.0 {
                self.laute.push(Laut { art: LautArt::Gurt, ort: l.transform_point(Vec3::new(0.0, 1.6, 1.0)) });
            }
            if !faellt {
                continue;
            }
            let (von, r) = if bug {
                bug_rohr(&self.bau, l, self.bug)
            } else {
                let rl = self.rohr_lage(l);
                let von = rl.transform_point(self.bau.turm_mg);
                match self.ansicht(sim).filter(|_| !ki) {
                    Some(v) => (von, (self.blickpunkt(sim, ziele, &v, MG_WEIT) - von).normalize_or_zero()),
                    None if ki => (von, rl.rot.rotate(VORN)),
                    None => continue,
                }
            };
            self.geschossen += 1;
            let nr = self.geschossen;
            let r = streuen(r, nr, MG_STREUT);
            let t = strahl(sim, ziele, Some(self.nr), von, r, MG_WEIT);
            if let Some((k, h)) = t.and_then(|h| h.koerper.map(|k| (k, h))) {
                sim.apply_impulse(k, r * MG_WUCHT, h.ort);
            }
            self.kugeln[nr as usize % KUGELN] = Some(Kugel { nr, bug, von, richtung: r, weit: t.map_or(MG_WEIT, |h| h.t), treffer: t.map(|h: Treff| (h.ort, h.normal)), stahl: t.is_some_and(|h| h.panzer.is_some()), leucht: nr.is_multiple_of(3) });
            self.laute.push(Laut { art: LautArt::Mg, ort: von });
        }
    }

    /// after the physics' step.  `ich`: the player is in it, `bemannt`: somebody is
    pub fn nach_schritt(&mut self, sim: &Simulation, dinge: &mut World, ich: bool, bemannt: bool) {
        let l = self.lage(sim);
        if let Some(mut p) = dinge.get_mut::<Pose>(self.ding) {
            p.now = Transform::new(l.transform_point(self.bau.mitte), l.rot);
            p.prev = p.now;
        }
        if let Some(mut u) = dinge.get_mut::<Usable>(self.ding) {
            // Inside a transport the aircraft's use box surrounds the vehicle.
            u.priority = i32::from(self.fracht.is_some());
            u.enabled = !ich && !self.bau.antriebslos() && !self.zerstoert() && !self.wasser.verloren() && (!self.bau.nachlaeufer() || self.zug.as_ref().is_some_and(|z| z.an.is_some())) && self.fahrt.abs() < 1.5 && !self.flug.as_ref().is_some_and(|f| f.luft);
        }
        let (v, _) = sim.velocity(self.koerper).unwrap_or((Vec3::ZERO, Vec3::ZERO));
        if let Some(f) = self.flug.as_mut() {
            f.angekommen(v, &l, &mut self.schaden, &self.bau);
        }
        // (by the way it made, not by its velocity: that has the gravity of the step in it which the springs take back in the next)
        let still = (l.pos - self.ort).length() < 0.04 * DT && (!bemannt || self.zug.is_some()) && self.drueckt.is_empty() && !self.wasser.schwimmt(self.bau.w.masse);
        self.ort = l.pos;
        self.ruhig = if still { (self.ruhig + 1).min(1000) } else { 0 };
        // the aerial: a rod that swings against its foot's acceleration
        let p = sim.velocity_at(self.koerper, l.transform_point(Vec3::new(-1.3, self.bau.dach + 1.0, -1.0))).unwrap_or(v);
        let a = l.rot.inverse_rotate((p - self.fuss) * (1.0 / DT));
        self.fuss = p;
        let (om, d) = (core::f64::consts::TAU * 1.5, 0.07);
        for (k, a) in [a.x, a.z].into_iter().enumerate() {
            let soll = clamp(-a * 1.5, -60.0, 60.0);
            self.antenne_tempo[k] += (soll - om * om * self.antenne[k] - 2.0 * d * om * self.antenne_tempo[k]) * DT;
            self.antenne[k] = clamp(self.antenne[k] + self.antenne_tempo[k] * DT, -0.45, 0.45);
        }
        // (a fifth of a millimetre at its tip: it stands, or it would swing on for ever)
        if self.antenne.iter().all(|x| x.abs() < 1e-4) && self.antenne_tempo.iter().all(|x| x.abs() < 1e-3) {
            (self.antenne, self.antenne_tempo) = ([0.0; 2], [0.0; 2]);
        }
        // the joints go to where they are wanted
        let (motor, offen) = (self.drehzahl > 100.0, self.offen);
        let lenkt = self.waffe().flug == Flugart::Lenk && bemannt;
        let hoch = self.flug.as_ref().is_some_and(|f| f.luft && f.ueber > 12.0);
        let steht = bemannt && self.fahrt.abs() < 0.2;
        // (in the air only the tail, its ramp level: fallschirm.rs)
        let heck = self.laderaum().filter(|_| self.jet().is_some_and(|j| j.heck)).map(|r| r.im_flug().0);
        let auf = offen || heck.is_some();
        let wohin = |g: &Gelenk| match heck {
            Some(eben) => crate::fallschirm::gelenk(g, eben),
            None => if offen { g.bis } else { g.ruhe },
        };
        // (who drives with his head out of his hatch has it open)
        let draussen = self.luke_offen(bemannt);
        // (what follows waits until the rest is open, the rest until that is shut again; a plane that kneels does so with its ramps)
        let paare = || self.bau.gelenke.iter().zip(&self.gelenke).filter(|(g, _)| g.nutzen == Nutzen::Auf);
        let (frei, zu) = (paare().all(|(g, w)| g.folgt || *w == wohin(g)), paare().all(|(g, w)| !g.folgt || *w == g.ruhe));
        if let Some((j, _)) = self.flug.as_mut().and_then(|f| f.jet.as_mut()).zip(self.bau.luft.as_ref().map(|l| l.kniet)).filter(|x| x.1 > 0.0) {
            let soll = if offen && frei && j.boden && j.tempo < 0.6 { 1.0 } else { 0.0 };
            if j.kniet != soll {
                j.kniet = hin(j.kniet, soll, KNIEN * DT);
                // (its springs carry it down, whether somebody is in it or not)
                self.ruhig = 0;
            }
        }
        // (the tail gate alone; it shuts when the car drives off)
        self.klappe &= self.fahrt.abs() < 0.8 && !self.zerstoert();
        let tore = self.bau.ladeflaeche.filter(|_| self.klappe).map_or([None; 2], |f| f.tore);
        // (of a pair of doors the one with the strip over the gap waits for the other, as with all doors open)
        let erste = tore.iter().flatten().all(|&k| self.bau.gelenke[k].folgt || self.gelenke[k] == self.bau.gelenke[k].bis);
        for (k, (g, w)) in self.bau.gelenke.iter().zip(self.gelenke.iter_mut()).enumerate() {
            // (a civil car's doors: gefahren.rs)
            if self.zivil.is_some() {
                break;
            }
            if g.nutzen == Nutzen::Auf && (if g.folgt { auf && !frei || !auf && tore.contains(&Some(k)) && !erste } else { !auf && !zu }) {
                continue;
            }
            let soll = match (g.art, g.nutzen) {
                (Bewegung::Dauer, Nutzen::Jet | Nutzen::Propeller) => continue, // propellers follow their own engines
                (Bewegung::Dauer, Nutzen::Leuchte) => {
                    if self.leuchtet {
                        *w = game::camera::wrap_angle(*w + g.tempo * DT);
                    }
                    continue;
                }
                (Bewegung::Dauer, _) => {
                    if motor {
                        *w = game::camera::wrap_angle(*w + g.tempo * DT);
                    }
                    continue;
                }
                (_, Nutzen::Auf) if draussen && (g.name == "fahrerluke" || g.name == "luke fahrer") => g.bis,
                (_, Nutzen::Auf) if tore.contains(&Some(k)) => g.bis,
                (_, Nutzen::Auf) if g.folgt && self.trage_wartet && *w == g.ruhe => g.ruhe,
                (_, Nutzen::Auf) => wohin(g),
                // (the launcher is up while its missiles are chosen)
                (_, Nutzen::Werfer) => if lenkt { g.bis } else { g.ruhe },
                (_, Nutzen::Fahrwerk) => if hoch { g.bis } else { g.ruhe },
                // (the barrel's rest lies down as soon as somebody is in it)
                (_, Nutzen::Rohrstuetze) => if bemannt { g.bis } else { g.ruhe },
                (_, Nutzen::Sporn) => if steht { g.bis } else { g.ruhe },
                _ => continue,
            };
            *w = hin(*w, soll, g.tempo * DT);
        }
        self.legen_tick();
        self.schwimmen_tick();
        self.trage_tick();
        self.schnur_tick();
        self.mast_nach(&l);
        // a torn track falls, a mended one comes up again
        for (l, k) in self.schaden.liegt.iter_mut().zip(self.schaden.kette) {
            *l = hin(*l, if k > 0.0 { 1.0 } else { 0.0 }, DT / KETTE_FAELLT);
        }
    }

    /// how far its tail gate is open (0 .. 1; a bed without one is always open)
    pub fn tor(&self) -> f64 {
        let Some(f) = self.bau.ladeflaeche else { return 0.0 };
        f.tore.iter().flatten().filter_map(|&k| Some(self.gelenke.get(k)? / self.bau.gelenke.get(k)?.bis)).fold(1.0, f64::min)
    }

    /// a second beside a lorry with ammunition -> whether something was missing
    pub fn munition_nehmen(&mut self) -> bool {
        let mut fehlt = false;
        let (starr, voll_nebel) = (self.jet().is_some(), self.nebel_voll());
        if let Some(j) = self.flug.as_mut().and_then(|f| f.jet.as_mut()).filter(|j| j.w.schirm > 0.0 && !j.schirm_da) {
            j.schirm_da = true;
            fehlt = true;
        }
        for (w, s) in self.bau.w.waffen.iter().zip(self.waffen.iter_mut()) {
            let leer = w.vorrat.saturating_sub(s.alle());
            if leer > 0 {
                s.vorrat += leer.min(w.vorrat.div_ceil(25));
                fehlt = true;
                // (under an aircraft it is hung up at once)
                if starr {
                    let n = s.vorrat.min(w.magazin - s.drin.min(w.magazin));
                    (s.drin, s.vorrat) = (s.drin + n, s.vorrat - n);
                }
            }
        }
        let (gurt, voll) = (self.bau.w.gurt, self.bau.w.mg_vorrat);
        for m in self.mg.iter_mut().filter(|_| gurt > 0) {
            let leer = voll.saturating_sub(m.vorrat);
            if leer > 0 {
                m.vorrat += leer.min(gurt);
                fehlt = true;
            }
        }
        if self.nebel < voll_nebel && !self.bau.nebel.is_empty() {
            self.nebel += 1;
            fehlt = true;
        }
        fehlt |= self.raeumt.nachladen(&self.bau, &mut self.gelenke);
        fehlt
    }

    /// a second beside a recovery vehicle: the fire out, then tracks, tyres and parts whole again -> whether something was broken
    pub fn reparieren(&mut self) -> bool {
        let s = &mut self.schaden;
        let mut fehlt = false;
        if s.brennt > 0.0 {
            s.brennt = 0.0;
            return true;
        }
        for k in s.kette.iter_mut().filter(|k| **k > 0.0) {
            *k = 0.0;
            fehlt = true;
        }
        fehlt |= self.schwimmen.flicken();
        if s.reifen != 0 {
            // (a wheel a second)
            s.reifen &= s.reifen - 1;
            fehlt = true;
        }
        for t in s.teile.iter_mut().filter(|t| **t < 1.0) {
            *t = (*t + 0.10).min(1.0);
            fehlt = true;
        }
        if s.struktur < 1.0 {
            s.struktur = (s.struktur + 0.03).min(1.0);
            fehlt = true;
        }
        if s.loescher < self.bau.w.loescher {
            s.loescher = self.bau.w.loescher;
            fehlt = true;
        }
        fehlt
    }

    /// the bridge's joints: out one after the other, back in the other order; what carried it goes home alone once it lies
    fn legen_tick(&mut self) {
        let b = self.bau.clone();
        let reihe = b.legen_reihe();
        match self.legen {
            Legen::Ab | Legen::Holen => {
                for k in reihe {
                    let g = &b.gelenke[k];
                    if self.legen == Legen::Holen && b.teil_der_bruecke(k) {
                        self.gelenke[k] = g.bis;
                    } else if self.gelenke[k] != g.bis {
                        self.gelenke[k] = hin(self.gelenke[k], g.bis, g.tempo * DT);
                        break;
                    }
                }
            }
            Legen::Auf => match reihe.into_iter().rev().find(|&k| self.gelenke[k] != b.gelenke[k].ruhe) {
                Some(k) => self.gelenke[k] = hin(self.gelenke[k], b.gelenke[k].ruhe, b.gelenke[k].tempo * DT),
                None => self.legen = Legen::Nichts,
            },
            Legen::Nichts => {
                // what carried it comes home the way it went, one after the other (all at once the empty tongue went through the cab);
                // a support on which nothing hangs is up at once
                let mut dran = true;
                for k in reihe.into_iter().rev().filter(|&k| !b.teil_der_bruecke(k) && self.gelenke[k] != b.gelenke[k].ruhe).collect::<Vec<_>>() {
                    let stuetze = b.gelenke[k].an == An::Wanne && b.gelenke.iter().all(|g| g.an != An::Gelenk(k));
                    if stuetze || dran {
                        self.gelenke[k] = hin(self.gelenke[k], b.gelenke[k].ruhe, b.gelenke[k].tempo * DT);
                        dran &= stuetze;
                    }
                }
            }
        }
    }

    /// whether the bridge (Holen: the empty arm) is all the way out
    pub fn bruecke_aussen(&self) -> bool {
        self.bau.gelenke.iter().zip(&self.gelenke).all(|(g, w)| g.nutzen != Nutzen::Legen || *w == g.bis)
    }

    /// what a picture needs
    pub fn stand(&self, sim: &Simulation) -> Stand {
        let e = self.schaden.ende;
        Stand {
            art: self.bau.art.nr(),
            seite: self.seite,
            geburt: self.geburt,
            lage: self.lage(sim),
            turm: self.turm,
            rohr: self.rohr,
            zurueck: if self.waffe().tempo > 0.0 { ruecklauf_schnell(self.bau.ruecklauf, self.seit) } else { ruecklauf(self.bau.ruecklauf, self.seit) },
            luke: self.luke,
            antenne: self.antenne,
            weg: [self.ketten[0].weg, self.ketten[1].weg],
            vorn_weg: self.vorn_weg,
            tempo: [self.ketten[0].tempo, self.ketten[1].tempo],
            hub: [self.ketten[0].rollen.map(|r| r.hub), self.ketten[1].rollen.map(|r| r.hub)],
            liegt: self.schaden.liegt,
            gas: self.gas,
            laeuft: self.drehzahl > 100.0,
            seit: self.seit,
            schuss: self.schuss,
            platz: self.platz,
            kzf: self.kzf,
            zoom: self.zoom,
            bug: self.bug,
            kugeln: self.kugeln,
            motor: self.teil(|t| t == Teil::Motor),
            brennt: self.schaden.brennt > 0.0,
            ende: e,
            turm_ab: e.and_then(|e| e.turm_ab).and_then(|k| sim.iso(k)).map(|i| Iso::new(i.transform_point(-self.bau.luft.as_ref().map_or(self.bau.turm_mitte, |f| f.wrack_mitte)), i.rot)),
            lenk: self.lenk,
            lenk_gegen: self.lenk_gegen,
            gelenke: core::array::from_fn(|k| self.gelenke.get(k).copied().unwrap_or(0.0)),
            rotor: self.flug.as_ref().map_or([0.0; 2], |f| [f.winkel, f.dreht]),
            luft: self.flug.as_ref().is_some_and(|f| f.luft),
            ueber: self.flug.as_ref().map_or(0.0, |f| f.ueber),
            raketen: self.bau.w.waffen.iter().zip(&self.waffen).find(|(w, _)| w.flug == Flugart::Lenk).map_or(0, |(_, s)| s.drin),
            reifen: self.schaden.reifen,
            bruecke_weg: self.bruecke_weg,
            leuchtet: self.leuchtet && e.is_none(),
            kabine: self.zivil_kabine(&Iso::IDENTITY),
            ponton: self.ponton.as_ref().map(|q| crate::schwimmbruecke::Bild { teile: q.teile, schub: q.schub, schwimmt: q.schwimmt, rampen: q.rampen.map(|r| r.liegt().then_some(r.neigung)) }),
            wasserschub: self.schwimmen.schub,
            pumpt: self.schwimmen.pumpt,
            jet: self.jet().map(|j| Jetstand { senkrecht: j.senkrecht, nb: j.nb, gas: j.gas, schirm: j.schirm, tempo: j.tempo, last: j.last, alpha: j.alpha, leer: j.leer, boden: j.boden, traegt: core::array::from_fn(|k| self.waffen.get(k).map_or(0, |s| s.drin)) }),
        }
    }
}

/// what a picture needs of a jet besides
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jetstand {
    /// (the F-35B) how far its nozzle is down (0 .. 1)
    pub senkrecht: f64,
    /// the engines: the afterburner, the dry push (left, right)
    pub nb: [f64; 2],
    pub gas: [f64; 2],
    /// the braking parachute, how fast it is, g, the angle to the air
    pub schirm: f64,
    pub tempo: f64,
    pub last: f64,
    pub alpha: f64,
    /// its pilot and the canopy are gone
    pub leer: bool,
    pub boden: bool,
    /// what still hangs there, by the number of the weapon
    pub traegt: [u32; 6],
}

pub const VORN: Vec3 = Vec3::new(0.0, 0.0, 1.0);

/// the turn to the left and up that points +z there
pub fn dreh(w: [f64; 2]) -> Quat {
    Quat::from_axis_angle(Vec3::Y, w[0]).mul(Quat::from_axis_angle(Vec3::X, -w[1]))
}

/// a direction of the world in the hull: to the left, up
pub fn im_rumpf(l: &Iso, d: Vec3) -> [f64; 2] {
    let q = l.rot.inverse_rotate(d);
    [atan2(q.x, q.z), atan2(q.y, sqrt(q.x * q.x + q.z * q.z))]
}

/// a direction a little beside another: another for every number, the same in every run
pub fn streuen(r: Vec3, nr: u32, um: f64) -> Vec3 {
    let z = |n: u32| {
        let x = (nr.wrapping_mul(2) + n).wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
        let x = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277_803_737);
        ((x >> 22 ^ x) >> 8) as f64 / (1u32 << 24) as f64 * 2.0 - 1.0
    };
    let quer = r.any_perpendicular();
    let hoch = r.cross(quer);
    (r + quer * (z(0) * um) + hoch * (z(1) * um)).normalize_or_zero()
}

/// the bow machine gun's muzzle and where it points
pub fn bug_rohr(b: &Bauart, l: &Iso, bug: [f64; 2]) -> (Vec3, Vec3) {
    let i = bug_iso(b, l, bug);
    let r = i.rot.rotate(VORN);
    (i.pos + r * BUG_ROHR, r)
}

/// the bow machine gun's frame in the world (the model's group `bugmg`)
pub fn bug_iso(b: &Bauart, l: &Iso, bug: [f64; 2]) -> Iso {
    l.mul(&Iso::new(b.bug_mg.unwrap_or(b.sehschlitz), dreh(bug)))
}

/// how far below the bore's line a shell is after `weit` metres, as an angle (the marks of the sight)
pub fn fall(v0: f64, weit: f64) -> f64 {
    0.5 * 9.81 * weit / (v0 * v0)
}

/// how far the barrel has run back `t` seconds after a shot, `weit` at most
pub fn ruecklauf(weit: f64, t: f64) -> f64 {
    if t < 0.06 {
        return weit * (t / 0.06);
    }
    let u = ((t - 0.06) / 1.1).min(1.0);
    weit * (1.0 - u * u * (3.0 - 2.0 * u))
}

/// the barrel of an automatic cannon is back before the next shot
pub fn ruecklauf_schnell(weit: f64, t: f64) -> f64 {
    if t < 0.015 { weit * t / 0.015 } else { weit * (1.0 - (t - 0.015) / 0.05).max(0.0) }
}

/// the turret's frame in the world, the gun's in the turret's
pub fn turm_iso(b: &Bauart, lage: &Iso, turm: f64) -> Iso {
    lage.mul(&Iso::new(Vec3::new(b.turm_x, b.dach, b.turm_z), Quat::from_axis_angle(Vec3::Y, turm)))
}

pub fn rohr_iso(b: &Bauart, rohr: f64) -> Iso {
    Iso::new(Vec3::new(0.0, b.zapfen[0], b.zapfen[1]), Quat::from_axis_angle(Vec3::X, -rohr))
}

/// what a picture shows of it
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    /// which kind (bauart::Art::nr)
    pub art: usize,
    /// on whose side its crew fights (its uniforms: 0 blue, 1 red)
    pub seite: u8,
    pub geburt: u32,
    pub lage: Iso,
    pub turm: f64,
    pub rohr: f64,
    pub zurueck: f64,
    pub luke: f64,
    pub antenne: [f64; 2],
    pub weg: [f64; 2],
    pub vorn_weg: [f64; 2],
    pub tempo: [f64; 2],
    pub hub: [[f64; ACHSEN]; 2],
    /// the tracks: 0 on their wheels .. 1 torn, on the ground
    pub liegt: [f64; 2],
    pub gas: f64,
    pub laeuft: bool,
    pub seit: f64,
    pub schuss: Option<Schuss>,
    pub platz: Platz,
    pub kzf: bool,
    pub zoom: f64,
    pub bug: [f64; 2],
    pub kugeln: [Option<Kugel>; KUGELN],
    /// how whole the motor is (it smokes), a fire, its end, its turret where that flew to
    pub motor: f64,
    pub brennt: bool,
    pub ende: Option<Untergang>,
    pub turm_ab: Option<Iso>,
    /// the steered wheels, the joints (Bauart::gelenke), the rotors: their angle, their speed (0 .. 1), the missiles that still hang there,
    /// the flat tyres
    pub lenk: f64,
    pub lenk_gegen: f64,
    pub gelenke: [f64; GELENKE],
    pub rotor: [f64; 2],
    /// a helicopter: in the air, how high above what is below
    pub luft: bool,
    pub ueber: f64,
    pub raketen: u32,
    pub reifen: u16,
    /// its bridge lies somewhere else
    pub bruecke_weg: bool,
    /// its beacons are on
    pub leuchtet: bool,
    /// where its cabin stands on it (gefahren.rs: an excavator's turns, a motorcyclist leans)
    pub kabine: Iso,
    /// a link of a floating bridge: the pieces of its ramps that hang on its crane or lie, its jets
    pub ponton: Option<crate::schwimmbruecke::Bild>,
    pub jet: Option<Jetstand>,
    /// (schwimmen.rs) how hard its left and right drive push in the water, how much the bilge pumps throw out
    pub wasserschub: [f64; 2],
    pub pumpt: f64,
}

/// how fast a transport lets itself down for loading (1/s)
pub const KNIEN: f64 = 0.1;

/// the most joints a vehicle has
pub const GELENKE: usize = 64;

impl Stand {
    /// every part of it is where it is in `b`, to a nanometre (a body that is held still rounds its place anew in every tick): only what no part's
    /// place depends on may differ (its clocks, its motor, its crew, its lights)
    pub fn steht_wie(&self, b: &Stand) -> bool {
        let a = self;
        let jet = match (a.jet, b.jet) {
            (Some(x), Some(y)) => Some(Jetstand { tempo: x.tempo, last: x.last, alpha: x.alpha, boden: x.boden, ..y }),
            (_, y) => y,
        };
        let ende = match (a.ende, b.ende) {
            (Some(x), Some(y)) if (x.ende, x.wrack) == (y.ende, y.wrack) => a.ende,
            (_, y) => y,
        };
        let nah = |x: f64, y: f64| (x - y).abs() < 1e-9;
        let (p, q) = (a.lage.rot, b.lage.rot);
        nah(a.lage.pos.x, b.lage.pos.x) && nah(a.lage.pos.y, b.lage.pos.y) && nah(a.lage.pos.z, b.lage.pos.z) && nah(p.x, q.x) && nah(p.y, q.y) && nah(p.z, q.z) && nah(p.w, q.w)
            && a.hub.iter().flatten().zip(b.hub.iter().flatten()).all(|(x, y)| nah(*x, *y))
            && a.gelenke == b.gelenke
            && *a == Stand { lage: a.lage, hub: a.hub, seite: a.seite, tempo: a.tempo, gas: a.gas, laeuft: a.laeuft, seit: a.seit, schuss: a.schuss, platz: a.platz, kzf: a.kzf, zoom: a.zoom, kugeln: a.kugeln, motor: a.motor,
                             brennt: a.brennt, luft: a.luft, ueber: a.ueber, reifen: a.reifen, leuchtet: a.leuchtet, wasserschub: a.wasserschub, pumpt: a.pumpt, ende, jet, ..*b }
    }

    /// between two ticks (k: 0 the first, 1 the second)
    pub fn zwischen(a: &Stand, b: &Stand, k: f64) -> Stand {
        // (a jet makes ten metres in a tick)
        if (a.lage.pos - b.lage.pos).length() > if b.jet.is_some() { 14.0 } else { 3.0 } {
            return *b;
        }
        let m = |x: f64, y: f64| x + (y - x) * k;
        let m2 = |x: [f64; 2], y: [f64; 2]| [m(x[0], y[0]), m(x[1], y[1])];
        let mut hub = b.hub;
        for s in 0..2 {
            for i in 0..ACHSEN {
                hub[s][i] = m(a.hub[s][i], b.hub[s][i]);
            }
        }
        Stand {
            lage: Iso::new(a.lage.pos.lerp(b.lage.pos, k), game::nlerp(a.lage.rot, b.lage.rot, k)),
            turm: a.turm + game::camera::wrap_angle(b.turm - a.turm) * k,
            rohr: m(a.rohr, b.rohr),
            zurueck: m(a.zurueck, b.zurueck),
            // (a shot between the two: not fired yet up to its tick's moment)
            seit: if b.seit >= a.seit { m(a.seit, b.seit) } else { (b.seit - DT * (1.0 - k)).max(0.0) },
            luke: m(a.luke, b.luke),
            antenne: m2(a.antenne, b.antenne),
            weg: m2(a.weg, b.weg),
            vorn_weg: m2(a.vorn_weg, b.vorn_weg),
            tempo: m2(a.tempo, b.tempo),
            zoom: m(a.zoom, b.zoom),
            liegt: m2(a.liegt, b.liegt),
            turm_ab: match (a.turm_ab, b.turm_ab) {
                (Some(x), Some(y)) => Some(Iso::new(x.pos.lerp(y.pos, k), game::nlerp(x.rot, y.rot, k))),
                (_, y) => y,
            },
            bug: m2(a.bug, b.bug),
            lenk: m(a.lenk, b.lenk),
            lenk_gegen: m(a.lenk_gegen, b.lenk_gegen),
            gelenke: core::array::from_fn(|i| a.gelenke[i] + game::camera::wrap_angle(b.gelenke[i] - a.gelenke[i]) * k),
            rotor: [a.rotor[0] + game::camera::wrap_angle(b.rotor[0] - a.rotor[0]) * k, m(a.rotor[1], b.rotor[1])],
            hub,
            ponton: match (&a.ponton, &b.ponton) {
                (Some(x), Some(y)) => Some(crate::schwimmbruecke::Bild::zwischen(x, y, k)),
                (_, y) => *y,
            },
            ..*b
        }
    }
}

// ---- the track

/// the angle of the normal on which the band runs round circle a (radius ra) and on to circle b, anticlockwise (z to the right, y up)
fn tangente(a: [f64; 2], ra: f64, b: [f64; 2], rb: f64) -> f64 {
    let (dz, dy) = (b[0] - a[0], b[1] - a[1]);
    let d = sqrt(dz * dz + dy * dy);
    let c = clamp((ra - rb) / d, -1.0, 1.0);
    atan2(dy, dz) - atan2(sqrt(1.0 - c * c), c)
}

/// the way of a track's pins for the wheels' heights: points [z, y], along the ground to the front, round the wheel there, back over
/// the return rollers or on the road wheels, round the wheel behind; closed (the last point is the first).  The same steps as in
/// content/fahrzeuge/panzer_kette.jfs.  `s`: how much track lies up to each point: on the sprocket as long as the way is (its
/// teeth hold the links at their pitch), elsewhere the links share what there is (a wheel that rises or drops changes the way by a few
/// centimetres, which the real track has as slack); `trieb`: that length and the angle where the sprocket's arc begins, `lang`: the
/// way's own length; `riss`: the length at which a torn track parts (behind the wheel in front)
pub struct Weg {
    pub p: Vec<[f64; 2]>,
    pub s: Vec<f64>,
    trieb: (f64, f64),
    pub lang: f64,
    riss: f64,
    /// the end of the ground in front: its length, its place
    boden: (f64, f64),
    /// the links, their pitch, the sprocket's circle, the pins' height on the ground
    glieder: usize,
    teilung: f64,
    trieb_r: f64,
    flach: f64,
}

pub fn kettenweg(b: &Bauart, hub: &[f64; ACHSEN]) -> Weg {
    let grad = core::f64::consts::PI / 180.0;
    let n = b.n();
    let rr = b.rolle_r + b.auf_rolle;
    let (rt, rl) = (b.trieb_r(), b.leit_r + b.auf_rolle);
    let y = |i: usize| b.rolle_y + hub[i];
    // the wheel in front, the wheel behind
    let vorn = b.trieb_vorn();
    let (vm, vr, hm, hr) = if vorn { (b.trieb, rt, b.leit, rl) } else { (b.leit, rl, b.trieb, rt) };
    let mut p: Vec<[f64; 2]> = Vec::with_capacity(190);
    let bogen = |p: &mut Vec<[f64; 2]>, c: [f64; 2], r: f64, w0: f64, w1: f64, n: usize| {
        for k in 0..=n {
            let (s, c2) = sincos(w0 + (w1 - w0) * k as f64 / n as f64);
            p.push([c[0] + r * c2, c[1] + r * s]);
        }
    };
    let (v, h) = ([b.achsen[0], y(0)], [b.achsen[n - 1], y(n - 1)]);
    let w0 = tangente(hm, hr, h, rr).min(-90.0 * grad);
    let w1 = tangente(v, rr, vm, vr).max(-90.0 * grad);
    // along the ground: under every wheel
    bogen(&mut p, h, rr, w0, -90.0 * grad, 5);
    for i in (1..n - 1).rev() {
        p.push([b.achsen[i], y(i) - rr]);
    }
    let unten = p.len();
    bogen(&mut p, v, rr, -90.0 * grad, w1, 5);
    // what it lies on on its way back, from the front: the return rollers, without them the road wheels from the third to the last but one
    let mut auf: Vec<[f64; 2]> = Vec::with_capacity(8);
    if b.stuetz.is_empty() {
        auf.extend((2..n - 1).map(|i| [b.achsen[i], y(i) + rr]));
    } else {
        auf.extend(b.stuetz.iter().map(|s| [s[0], s[1] + s[2] + b.auf_rolle]));
    }
    let (a1, a2) = (auf[0], auf[auf.len() - 1]);
    // round the wheel in front, to where it runs down onto the first of them
    let wv = 90.0 * grad + atan2(2.0 * (vm[1] + vr - a1[1]).max(0.0), vm[0] - a1[0]);
    let bv = p.len();
    bogen(&mut p, vm, vr, w1, wv, 36);
    let bv2 = p.len() - 1;
    let a = p[bv2];
    for k in 1..=12 {
        let u = 1.0 - k as f64 / 12.0;
        p.push([a1[0] + (a[0] - a1[0]) * u, a1[1] + (a[1] - a1[1]) * u * u]);
    }
    for k in 1..auf.len() {
        let (q, r) = (auf[k - 1], auf[k]);
        for j in 1..=4 {
            let u = j as f64 / 4.0;
            p.push([q[0] + (r[0] - q[0]) * u, q[1] + (r[1] - q[1]) * u - 4.0 * b.durchhang * u * (1.0 - u)]);
        }
    }
    let wh = 90.0 * grad - atan2(2.0 * (hm[1] + hr - a2[1]).max(0.0), a2[0] - hm[0]);
    let (s, c) = sincos(wh);
    let e = [hm[0] + hr * c, hm[1] + hr * s];
    for k in 1..=10 {
        let u = k as f64 / 10.0;
        p.push([a2[0] + (e[0] - a2[0]) * u, a2[1] + (e[1] - a2[1]) * u * u]);
    }
    let bh = p.len();
    bogen(&mut p, hm, hr, wh, w0 + core::f64::consts::TAU, 36);
    let bh2 = p.len() - 1;
    let erster = p[0];
    p.push(erster);
    let (ab, zu, beginn) = if vorn { (bv, bv2, w1) } else { (bh, bh2, wh) };
    let stueck = |k: usize| {
        let (dz, dy) = (p[k][0] - p[k - 1][0], p[k][1] - p[k - 1][1]);
        sqrt(dz * dz + dy * dy)
    };
    let lang: f64 = (1..p.len()).map(stueck).sum();
    let rund: f64 = (ab + 1..=zu).map(stueck).sum();
    let mal = (b.glieder as f64 * b.teilung - rund) / (lang - rund);
    let mut s = Vec::with_capacity(p.len());
    let mut l = 0.0;
    for k in 0..p.len() {
        if k > 0 {
            l += stueck(k) * if k > ab && k <= zu { 1.0 } else { mal };
        }
        s.push(l);
    }
    let trieb = (s[ab], beginn);
    let (riss, boden) = (s[bv2 + 6], (s[unten], p[unten][0]));
    Weg { p, s, trieb, lang, riss, boden, glieder: b.glieder, teilung: b.teilung, trieb_r: rt, flach: b.bolzen_y }
}

impl Weg {
    fn bei(&self, x: f64) -> [f64; 2] {
        let k = self.s.partition_point(|&s| s <= x).clamp(1, self.s.len() - 1);
        let u = (x - self.s[k - 1]) / (self.s[k] - self.s[k - 1]).max(1e-12);
        [self.p[k - 1][0] + (self.p[k][0] - self.p[k - 1][0]) * u, self.p[k - 1][1] + (self.p[k][1] - self.p[k - 1][1]) * u]
    }

    /// where the pin at length x of a torn track lies: in front of the tear it has fallen forwards and lies flat before the wheels, behind
    /// it the upper run hangs slack and its end is down at the side of the first wheel it lay on
    fn gerissen(&self, x: f64) -> [f64; 2] {
        let (s0, z0) = self.boden;
        if x <= s0 {
            return self.bei(x);
        }
        if x <= self.riss {
            // (it lies in easy waves)
            let d = x - s0;
            let hoch = (physics::math::sin(d * 3.4) * 0.030).max(0.0) * (d / 0.6).min(1.0);
            return [z0 + d * 0.985, self.flach + hoch];
        }
        // the free end: the first 90 cm hang down from where it still lies
        let frei = 0.9;
        let d = x - self.riss;
        if d < frei {
            let a = self.bei(self.riss + frei);
            let h = (frei - d).min(a[1] - self.flach);
            return [a[0] + 0.05 + 0.10 * (frei - d), a[1] - h];
        }
        // (the rest sags the more the nearer it is to that end)
        let a = self.bei(x);
        let u = ((x - self.riss - frei) / 1.6).min(1.0);
        [a[0], a[1] - 0.05 * (1.0 - u) * physics::math::sin((x - self.riss) * 4.0).abs()]
    }

    /// the links of a track that has run `weg` metres: per link its pin [z, y] and the angle of its way there (0: to the front); `liegt`:
    /// how far it has come off (0 .. 1).  -> the sprocket's turn that puts its teeth into them
    pub fn glieder(&self, weg: f64, liegt: f64, out: &mut Vec<[f64; 3]>) -> f64 {
        out.clear();
        let t = self.teilung;
        let n = self.glieder;
        let ganz = n as f64 * t;
        // (a link of number i stays the same piece of the track: the picture's motion is its own)
        let von = |x: f64| {
            let r = x - (x / ganz) as i64 as f64 * ganz;
            if r < 0.0 { r + ganz } else { r }
        };
        let faellt = liegt * liegt * (3.0 - 2.0 * liegt);
        let bei = |x: f64| -> [f64; 2] {
            let a = self.bei(x);
            if liegt <= 0.0 {
                return a;
            }
            let b = self.gerissen(x);
            [a[0] + (b[0] - a[0]) * faellt, a[1] + (b[1] - a[1]) * faellt]
        };
        for i in 0..n {
            let x = von(i as f64 * t - weg);
            let a = bei(x);
            let b = if liegt > 0.0 && x <= self.riss && x + t > self.riss {
                // (the link before the tear goes on as the one before it: there is none behind)
                let c = bei(x - t);
                [2.0 * a[0] - c[0], 2.0 * a[1] - c[1]]
            } else {
                bei(von(x + t))
            };
            out.push([a[0], a[1], atan2(b[1] - a[1], b[0] - a[0])]);
        }
        // the middle of link 0 carried onto the sprocket's circle
        weg / self.trieb_r + (self.trieb.0 - 0.5 * t) / self.trieb_r - self.trieb.1
    }
}

/// a joint's frame in the world for the values of all of them
pub fn gelenk_iso(b: &Bauart, lage: &Iso, turm: f64, rohr: f64, werte: &[f64], k: usize) -> Iso {
    let g = &b.gelenke[k];
    let w = werte.get(k).copied().unwrap_or(g.ruhe);
    if g.lot {
        // (turned about its beginning until it hangs straight down)
        let an = an_iso(b, lage, turm, rohr, werte, g.an);
        let rot = Quat::from_rotation_arc(an.rot.rotate(-g.achse), Vec3::Y).mul(an.rot);
        return Iso::new(an.transform_point(g.ort) + rot.rotate(g.achse * w), rot);
    }
    let eigen = match g.art {
        Bewegung::Schub => Iso::at(g.ort + g.achse * w),
        _ => Iso::new(g.ort, Quat::from_axis_angle(g.achse, w)),
    };
    an_iso(b, lage, turm, rohr, werte, g.an).mul(&eigen)
}

/// the frame of what a joint or a missile hangs on
pub fn an_iso(b: &Bauart, lage: &Iso, turm: f64, rohr: f64, werte: &[f64], an: An) -> Iso {
    match an {
        An::Wanne => *lage,
        An::Turm => turm_iso(b, lage, turm),
        An::Rohr => turm_iso(b, lage, turm).mul(&rohr_iso(b, rohr)),
        // (a joint hangs on one before it in the list: that ends)
        An::Gelenk(k) => gelenk_iso(b, lage, turm, rohr, werte, k),
    }
}

/// the layers of what stands in the way of somebody getting out
pub const IM_WEG: u32 = EBENE_WELT | EBENE_TUER | EBENE_AUTO | EBENE_LEUTE | EBENE_PANZER | crate::welt::EBENE_DECK | crate::welt::EBENE_HALS | crate::welt::EBENE_LADUNG;

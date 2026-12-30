// spiel -- game 2's state and its tick: a pure function of the state and the tick's input at a fixed rate (S5: the same
// bits on every target, so a server could run it later)
//
//   Eingabe     what the player does in one tick: walk (forward, side), run, turn the camera, zoom, use, the dialog's
//               answer or "go on", the car's handbrake
//   Spiel       the Simulation (the static world the window or the tests put in; the door's two leaves as kinematic
//               boxes; the car: a chassis with a lib/physics vehicle; the people as fixed capsules), the figure (lib/physics'
//               character controller), the camera (kamera.rs: over the shoulder, behind the car), what can be used
//               (lib/game's Usable in a World: the door, the people, the car, the workshop's things), the story (lib/game:
//               money, items, quests, flags), the dialog that runs, the message of the moment, the hint under the gaze
//
// A tick: (1) a dialog that runs takes the input (go on, an answer) and nothing moves; (2) the camera turns and zooms;
// (3) on foot the controller moves the figure along the camera's ground direction, the figure turns towards where it
// goes; in the car the input is throttle, brake and steering with an automatic gearbox; (4) the door's leaves swing
// towards open or shut; (4b, wave 5) the town's life (leben.rs), when it is on; (5) the Simulation steps (the car and the leaves); (6) on foot: the hint under the gaze
// (lib/game's pick from the camera, reach from the figure's head) and a press of "use" (the door, a person: a dialog,
// the car: in, a thing of the workshop: the rules of benutzen.txt); in the car "use" gets out; (7) the story's quests
// (Story::update) and its events as messages; (8) the camera follows (kamera.rs: the pivot, the spring arm).

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::camera::{wrap_angle, Follow, View};
use game::interact::{pick, Gaze, Usable};
use game::story::{format_money, DialogRunner, DialogStep, QuestState, Story, StoryEvent};
use game::{Entity, Pose, Transform, World};
use physics::math::{atan2, clamp, sincos, sqrt};
use physics::{BodyId, CharacterController, CharacterInput, CharacterParams, CharacterState, Filter, Iso, MassProps, Mat3, Quat, RigidBody, Shape, Simulation, Vec3, VehicleId,
              VehicleInput, VehicleParams, WheelParams};

use crate::inhalt::Inhalt;
use crate::kamera;
use crate::leben::{Hand, Leben};
use crate::orte::Orte;
use crate::bauart::{Art, Bauart};
use crate::gefecht::{Gefecht, Standplatz};
use crate::panzer::{self, Befehl, Panzer, Platz};
use crate::panzer_ki::Strassen;
use crate::reparatur::{Laden, Werkbank};
use crate::uhren::{messe, Uhr};
use crate::umfeld::{Art as Hinderart, Dauerlaut, Hindernis, Laut, LautArt, Umfeld};
use crate::welt::{Nutzding, EBENE_AUTO, EBENE_LEUTE, EBENE_PANZER, EBENE_TUER, EBENE_WELT};

/// ticks per second
pub const TAKTE: u32 = 60;
/// one tick (s)
pub const DT: f64 = 1.0 / TAKTE as f64;

/// the figure's capsule and speeds: a man of 1,80 m who walks 1,5 m/s and runs 4,5; steps up to 32 cm (the shop's steps
/// are 12,5 cm, a kerb 15).  (military wave 2) Crouched (only the training area's soldier) he kneels: 1.35 m, 1 m/s
pub fn figur_params() -> CharacterParams {
    CharacterParams {
        radius: 0.28,
        height: 1.8,
        crouch_height: 1.35,
        walk_speed: 1.5,
        run_speed: 4.5,
        crouch_speed: 1.0,
        accel: 10.0,
        friction: 8.0,
        stop_speed: 1.0,
        air_control: 0.1,
        gravity: 9.81,
        // (2026-12-15: onto a low wall, a crate, the fountain's step; two thirds of a second in the air)
        jump_height: 0.55,
        step_height: 0.32,
        max_slope_deg: 40.0,
        skin: 0.005,
        max_speed: 10.0,
        max_fall_speed: 30.0,
    }
}

/// the head above the feet (the camera's target, the reach of "use")
pub const KOPF: f64 = 1.62;
/// how far the figure reaches with "use" from its head
pub const REICHWEITE: f64 = 2.2;
/// how fast the figure turns towards where it goes (rad/s)
pub const DREHEN: f64 = 9.0;
/// the door opens or shuts in this many seconds; its leaves open 88 degrees
pub const TUER_ZEIT: f64 = 0.9;
pub const TUER_WINKEL: f64 = 88.0 * core::f64::consts::PI / 180.0;
/// a message stays this many ticks
pub const MELDUNG_TAKTE: u64 = 5 * TAKTE as u64;
/// (S18) how fast the steering wheel follows the steering (its whole turn per second): the keys steer at once, the
/// driver's hands take a fifth of a second from straight to full lock
pub const LENKRAD_TEMPO: f64 = 5.0;

/// the car (the test car of lib/physics' docs with the style sample's wheels: radius 0.43, axles at ±1.45 m, track 1.38)
pub const AUTO_HALB: Vec3 = Vec3::new(0.8, 0.45, 2.1);
/// the chassis' centre above the ground at rest (the model's origin is on the ground between the axles)
pub const AUTO_HOCH: f64 = 0.97;
pub const RAD_RADIUS: f64 = 0.43;
pub const RAD_SPUR: f64 = 0.69;
pub const RAD_ACHSE: f64 = 1.45;
/// the hub at the bump stop.  (2026-12-15, the user: the car tips over) 25 cm of travel on softer springs instead of 15 cm,
/// the car as high as before at rest: at a kerb of 15 cm the old springs had 8 cm left, hit their stop and threw a side up
pub const RAD_NABE: f64 = -0.388;
pub const RAD_WEG: f64 = 0.25;
pub const FEDER: f64 = 30_000.0;
/// the centre of mass below the chassis' middle: 52 cm above the ground (77 before: it lay over after a kerb at 30 km/h), the
/// inertia about the length (kg m²: the body over axles 1.38 m apart)
pub const AUTO_SCHWERPUNKT: f64 = -0.45;
pub const AUTO_ROLLEN: f64 = 600.0;
/// the tyres' grip on cobbles, and what is left of it sliding (solid rubber on stone gives way before the car tips)
pub const REIFEN: [f64; 2] = [0.8, 0.85];
/// the steering at speed: no more lock than a turn at this many m/s² takes, and the tyres' own slip on top (rad).  At full lock
/// at 50 km/h the front wheels stood across and ploughed: the car lost 22 of 58 km/h in a turn it did not make tighter
pub const KURVE: f64 = 4.2;
pub const KURVE_SCHLUPF: f64 = 0.07;
/// how fast the keys turn the front wheels in and back (full locks per second)
pub const EINLENKEN: f64 = 2.8;
pub const ZURUECKLENKEN: f64 = 4.5;

/// the share of full lock the car takes at a speed (m/s): all of it at walking pace, less the faster it goes (KURVE)
pub fn einschlag(tempo: f64) -> f64 {
    let voll = VehicleParams::default().max_steer;
    let v2 = tempo * tempo;
    ((atan2(2.0 * RAD_ACHSE * KURVE, v2) + KURVE_SCHLUPF) / voll).min(1.0)
}

/// what the player does in one tick
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Eingabe {
    /// -1 back .. 1 forward (on foot: walk; in the car: throttle, brake and reverse)
    pub vor: f64,
    /// -1 left .. 1 right (on foot: sideways; in the car: steering)
    pub seite: f64,
    pub laufen: bool,
    /// the camera's turn this tick (radians; right and down positive, as lib/game's look)
    pub blick_x: f64,
    pub blick_y: f64,
    /// the player holds the view (the right mouse button, the pad's right stick): in the car it does not swing back
    pub umsehen: bool,
    /// zoom notches (the wheel; (military wave 2) on foot in the military part the next weapon, at the eye the next sight)
    pub zoom: f64,
    /// "use" pressed this tick
    pub benutzen: bool,
    /// a dialog's answer chosen this tick (0: the first)
    pub antwort: Option<u8>,
    /// a dialog's line read: go on
    pub weiter: bool,
    /// the car's handbrake
    pub bremse: bool,
    /// jump (on foot; a press, not the key held)
    pub springen: bool,
    /// (wave 5, klang) the car's bulb horn pressed this tick
    pub hupe: bool,
    /// (wave 5, klang) what the player does at the bench
    pub bank: crate::reparatur::Bankeingabe,
    /// (Munster) the Tiger: its gun (a press), the machine gun (held), another seat (0 the driver, 1 the gunner, 2 the commander).
    /// (military wave 2) On foot: the trigger pressed, the weapon to the eye, first person (0) or over the shoulder (2)
    pub feuer: bool,
    pub mg: bool,
    pub platz: Option<u8>,
    /// a fight begins; all tanks whole on the market again ((military wave 2) on foot with a weapon in the hands: reload)
    pub gefecht: bool,
    pub zuruecksetzen: bool,
    /// into the next vehicle (1) or the one before (-1), wherever it stands
    pub wechsel: i8,
    /// the trigger held, another weapon (0 the first), doors, ramp and hatches open or shut ((military wave 2) on foot: the trigger held,
    /// the slot: 0 the main weapon, 1 the second, 2 the empty hands)
    pub halten: bool,
    pub waffe: Option<u8>,
    pub auf: bool,
    /// a helicopter: down (up is `bremse`)
    pub sinken: bool,
    /// smoke; the other way of working (a howitzer's map, a crane, a winch; (military wave 2) on foot the next way to fire)
    pub nebel: bool,
    pub arbeit: bool,
    pub kuppeln: bool,
    /// (military round 3) the same key held: an engineers' tank's clearing line (raeumschnur.rs)
    pub schnur: bool,
    /// (military wave 2) reload, and nothing else (the pad's X on foot; R reloads too while a weapon is in the hands)
    pub nachladen: bool,
    /// (military wave 2, on foot on the training area only: haltung.rs) crouch while held (Ctrl); lie down or get up (Z, a press)
    pub ducken: bool,
    pub hinlegen: bool,
    /// (schwimmen.rs: in a vehicle that swims `hinlegen` makes it ready for the water, or puts all that away again)
    /// (military wave 3: fernglas.rs) the field glasses to the eyes, or down again (N, a press)
    pub fernglas: bool,
    /// (military round 3: kran.rs) a crane: its boom out (1) or in (-1), what hangs on its hook turned to the left (1) or right
    pub kran: [f64; 2],
}

/// on foot or in the car
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modus {
    ZuFuss,
    ImAuto,
    /// (Munster) in the Tiger's hatch
    ImPanzer,
}

/// what a running dialog shows
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Anzeige {
    /// a line: the speaker's name, the text (German keys)
    Zeile { sprecher: String, text: String },
    /// the answers offered
    Wahl(Vec<String>),
}

/// a dialog that runs
#[derive(Clone, Debug)]
pub struct Gespraech {
    /// the dialog's index in Inhalt::dialoge
    pub dialog: usize,
    pub laeufer: DialogRunner,
    pub anzeige: Anzeige,
}

/// a text for the HUD: the German key and the values of its "{}" (filled by the window after translating)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Meldung {
    pub text: String,
    pub werte: Vec<String>,
    /// shown until this tick
    pub bis: u64,
}

/// what the window can hear or show of a tick (apps/game2/src/klang)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ereignis {
    /// (wave 5, klang) the key turns in the shop door's lock (TuerAuf comes in the same tick)
    Aufgeschlossen,
    TuerAuf,
    TuerZu,
    Eingestiegen,
    Ausgestiegen,
    Geld,
    /// (wave 5, klang) the bulb horn; a quest begins, is done; a drawer of the parts, the ledger; the bench
    Hupe,
    AuftragNeu,
    AuftragFertig,
    Schublade,
    Buch,
    Bank(crate::reparatur::Banklaut),
}

/// the hint under the gaze
#[derive(Clone, Debug, PartialEq)]
pub struct Hinweis {
    pub text: String,
    pub anker: Vec3,
}

/// the shop door
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuer {
    pub offen: bool,
    /// 0 shut .. 1 open
    pub auf: f64,
    pub aufgeschlossen: bool,
    pub koerper: [BodyId; 2],
}

/// the car
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wagen {
    pub koerper: BodyId,
    pub fahrzeug: VehicleId,
    pub gang: i32,
    /// the camera's own turn away from behind the car decays after this many ticks without one
    pub frei: u32,
    /// (S18) the steering wheel's turn as the driver's hands move it: -1 full right .. 1 full left, following the
    /// vehicle's steering at LENKRAD_TEMPO (what the window shows; nothing in the simulation reads it)
    pub lenkrad: f64,
}

/// a person standing on the market
#[derive(Clone, Debug, PartialEq)]
pub struct Leute {
    pub name: String,
    pub ort: Vec3,
    pub gier: f64,
    pub koerper: BodyId,
}

/// the game
pub struct Spiel {
    pub takt: u64,
    pub orte: Arc<Orte>,
    pub inhalt: Arc<Inhalt>,
    pub sim: Simulation,
    pub ctl: CharacterController,
    pub figur: CharacterState,
    /// (military wave 2) the soldier's stance on the training area and the controller of lying (haltung.rs); in the town it stands
    pub haltung: crate::haltung::Stand,
    /// (waten.rs) the figure in the water; what the player was told about the water in his vehicle (0 nothing, 1 it runs in, 2 the motor)
    pub schwimmer: crate::waten::Schwimmer,
    pub(crate) wasser_gesagt: u8,
    pub(crate) ctl_liegen: CharacterController,
    /// (military wave 2) the weapon in the soldier's hands (an index of soldat::WAFFEN) and whether he aims: the picture's pose and
    /// soldat::waffe_iso (the inventory and the trigger set them)
    pub soldat_waffe: Option<usize>,
    /// (military wave 3) his field glasses (fernglas.rs)
    pub glas: crate::fernglas::Fernglas,
    pub soldat_zielt: bool,
    /// ticks the figure has been in the air (0 on the ground; the picture's, the sound's)
    pub luft: u32,
    /// the figure's yaw (where its body faces)
    pub gier: f64,
    /// yaw, pitch, the arm's wanted length (the wheel), the pivot as target (kamera.rs)
    pub kamera: Follow,
    /// the arm's length after the spring arm (the window draws from there)
    pub kamera_abstand: f64,
    /// the shoulder (the pivot right of the head) after the spring arm
    pub kamera_seite: f64,
    /// the feet's height as the pivot follows it (a spring over steps)
    pub kamera_hoehe: f64,
    /// ticks since the arm and the shoulder were last pulled in (they ease out after kamera::HALTEN)
    pub kamera_halten: u32,
    pub kamera_halten_seite: u32,
    /// the eye is so near the figure that the window hides it
    pub kamera_nah: bool,
    pub modus: Modus,
    pub tuer: Tuer,
    pub wagen: Wagen,
    pub leute: Vec<Leute>,
    /// the things that can be used (lib/game's World of Usable)
    pub dinge: World,
    e_tuer: Entity,
    pub(crate) e_auto: Entity,
    pub story: Story,
    pub gespraech: Option<Gespraech>,
    pub meldung: Option<Meldung>,
    pub hinweis: Option<Hinweis>,
    pub ereignisse: Vec<Ereignis>,
    /// (wave 5) the town's life (None: as before wave 5; beleben turns it on), the obstacles it sees (gathered anew each
    /// tick), the sounds of this tick that happen once
    pub leben: Option<Leben>,
    hindernisse: Vec<Hindernis>,
    pub laute: Vec<Laut>,
    /// (wave 5, klang) the workshop's bench and its customers (reparatur.rs; None: the bench acts by benutzen.txt as before;
    /// einrichten turns it on)
    pub werkbank: Option<Werkbank>,
    /// (wave 5, part 2) the errands and the taxi rides (fahrten.rs; None: there are none; fahrten_an turns them on)
    pub fahrten: Option<crate::fahrten::Fahrten>,
    /// (Munster) the tanks (None: there are none; panzer_dazu puts one up)
    pub gefecht: Option<Gefecht>,
    sieg_gemeldet: bool,
    /// (Munster) something hangs on the hook of the player's vehicle: the camera stands farther back
    zieht: bool,
    /// (Munster) the training area instead of the town
    pub karte: Option<crate::munster::Karte>,
    /// (the region) the cars that were left behind and touched since; those one drives, the weather they drive in
    pub autos: crate::autos::Autos,
    pub gefahren: crate::gefahren::Gefahren,
    /// (Munster) the pilot on his way down under his parachute; the tick the key for the seat was pressed first
    pub schirm: Option<crate::schleudersitz::Schirm>,
    pub(crate) notaus: u64,
    /// (Munster) the drones in their boxes: what he carries, what is set up (drohnenkiste.rs)
    pub drohnen: crate::drohnenkiste::Drohnen,
    /// (wave 5, the story) the chapters (kapitel.rs; None: the game plays without them, erzaehlen turns them on)
    pub kapitel: Option<crate::kapitel::Kapitel>,
    /// (wave 5 part 2) castle Hohenkalm (schloss.rs; None: the world has none; schloss_dazu puts it up)
    pub schloss: Option<crate::schloss::Schloss>,
    /// (military wave 2) the player's weapons on foot (None: in the town, and before Spiel::bewaffnen)
    pub schuetze: Option<crate::schuetze::Schuetze>,
}

/// the leaves' boxes (half size) and their centres closed, in the house's frame
fn fluegel_kasten(o: &Orte, k: usize) -> (Vec3, Vec3) {
    let t = &o.werkstatt.tuer;
    let f = &t.fluegel[k];
    let (a, b) = if f.angel[0] < f.frei { (f.angel[0], f.frei) } else { (f.frei, f.angel[0]) };
    let h = t.licht[1];
    let half = Vec3::new(0.5 * (b - a), 0.5 * h, 0.025);
    let mitte = Vec3::new(0.5 * (a + b), t.schwelle + 0.5 * h, -0.07);
    (half, mitte)
}

/// a leaf's placement in the market at an opening of `auf` (0 .. 1)
pub fn fluegel_iso(o: &Orte, k: usize, auf: f64) -> Iso {
    let w = &o.werkstatt;
    let f = &w.tuer.fluegel[k];
    let (_, mitte) = fluegel_kasten(o, k);
    let angel = Vec3::new(f.angel[0], 0.0, f.angel[1]);
    let q = Quat::from_axis_angle(Vec3::Y, f.auf * TUER_WINKEL * auf);
    let c = angel + q.rotate(Vec3::new(mitte.x - angel.x, mitte.y, mitte.z - angel.z));
    Iso::new(w.welt(c), w.drehung().mul(q))
}

/// the turn of a leaf about its hinge at an opening (radians, in the house's frame) and its hinge in the market
pub fn fluegel_drehung(o: &Orte, k: usize, auf: f64) -> (Vec3, Quat) {
    let w = &o.werkstatt;
    let f = &w.tuer.fluegel[k];
    (w.welt(Vec3::new(f.angel[0], 0.0, f.angel[1])), Quat::from_axis_angle(Vec3::Y, f.auf * TUER_WINKEL * auf))
}

/// the chassis' placement for a parking place: the ground point between the axles, the yaw
pub fn auto_iso(ort: Vec3, gier: f64) -> Iso {
    Iso::new(ort + Vec3::new(0.0, AUTO_HOCH, 0.0), Quat::from_axis_angle(Vec3::Y, gier))
}

/// ... for the car on the town's ground, which rises and falls: all four wheels on it; `flach` over the flat plan (-0.15 on a roadway)
pub fn auto_auf(g: &crate::gelaende::Gelaende, x: f64, z: f64, gier: f64, flach: f64) -> Iso {
    let i = g.aufgesetzt([x, z], gier, [RAD_ACHSE, RAD_ACHSE, RAD_SPUR], flach);
    Iso::new(i.transform_point(Vec3::new(0.0, AUTO_HOCH, 0.0)), i.rot)
}

/// the car's vehicle: the library's test car (engine, gears) with the model's wheels
pub fn auto_params() -> VehicleParams {
    let mut wheels = Vec::new();
    for (x, z, vorn) in [(-RAD_SPUR, -RAD_ACHSE, true), (RAD_SPUR, -RAD_ACHSE, true), (-RAD_SPUR, RAD_ACHSE, false), (RAD_SPUR, RAD_ACHSE, false)] {
        let mut w = WheelParams::at(Vec3::new(x, RAD_NABE, z));
        w.radius = RAD_RADIUS;
        w.travel = RAD_WEG;
        w.stiffness = FEDER;
        w.tyre.friction = REIFEN[0];
        w.tyre.slide = REIFEN[1];
        if vorn {
            w.steer = 1.0;
        } else {
            w.driven = true;
            w.brake = 700.0;
            w.handbrake = 600.0;
        }
        wheels.push(w);
    }
    VehicleParams { wheels, mask: EBENE_WELT | EBENE_TUER | EBENE_AUTO | EBENE_PANZER, ..VehicleParams::default() }
}

fn chassis(iso: Iso) -> RigidBody {
    RigidBody::dynamic(Shape::cuboid(AUTO_HALB), iso)
        .with_mass(MassProps::new(1200.0, Vec3::new(0.0, AUTO_SCHWERPUNKT, 0.0), Mat3::diagonal(Vec3::new(1845.0, 2020.0, AUTO_ROLLEN))))
        .with_layers(EBENE_AUTO, EBENE_WELT | EBENE_TUER | EBENE_LEUTE | EBENE_AUTO | EBENE_PANZER)
}

/// the yaw of a placement's forward (-Z)
pub fn gier_von_iso(iso: &Iso) -> f64 {
    let f = iso.rot.rotate(Vec3::new(0.0, 0.0, -1.0));
    atan2(-f.x, -f.z)
}

/// the text of a counter shown as money ("12,50")
pub fn geld(v: i64) -> String {
    format_money(v, ',')
}

impl Spiel {
    /// a new game: the door, the car, the people and the story as the content starts them, the figure at the start;
    /// `dinge` the workshop's things (nutzdinge_nachbau for the replica, the baked model's parts in the window).  The
    /// static world goes into `sim` from outside (welt.rs) before the first tick
    pub fn neu(orte: Arc<Orte>, inhalt: Arc<Inhalt>, nutz: &[Nutzding]) -> Spiel {
        let mut sim = Simulation::new();
        // the door's leaves: kinematic boxes, shut
        let blatt = |sim: &mut Simulation, k: usize| {
            let (half, _) = fluegel_kasten(&orte, k);
            sim.add(RigidBody::kinematic(Shape::cuboid(half), fluegel_iso(&orte, k, 0.0)).with_layers(EBENE_TUER, u32::MAX)).expect("ein Flügel der Tür")
        };
        let koerper = [blatt(&mut sim, 0), blatt(&mut sim, 1)];
        // the car at its place
        let a = orte.auto;
        let kw = sim.add(chassis(auto_iso(a.ort, a.gier))).expect("das Fahrgestell");
        let fahrzeug = sim.add_vehicle(kw, auto_params()).expect("das Fahrzeug");
        // (parked: the handbrake on)
        sim.set_vehicle_input(fahrzeug, VehicleInput { throttle: 0.0, brake: 1.0, steer: 0.0, gear: 0, handbrake: 1.0 });
        // the people: fixed capsules where they stand
        let mut leute = Vec::new();
        let mut dinge = World::new();
        for p in &orte.leute {
            let k = sim.add(RigidBody::fixed(Shape::capsule(0.62, 0.28), Iso::at(p.ort.ort + Vec3::new(0.0, 0.9, 0.0))).with_layers(EBENE_LEUTE, u32::MAX)).expect("eine Person");
            leute.push(Leute { name: p.name.clone(), ort: p.ort.ort, gier: p.ort.gier, koerper: k });
            let prompt = match p.name.as_str() {
                "hagedorn" => "Mit Herrn Hagedorn sprechen",
                "lindner" => "Mit Kutscher Lindner sprechen",
                _ => "Ansprechen",
            };
            dinge.spawn_with((Pose::at(p.ort.ort), Usable::sphere(Vec3::new(0.0, 1.45, 0.0), 0.45, prompt, &format!("rede:{}", p.name)).with_reach(REICHWEITE).with_body(k)));
        }
        // the door: one box over both leaves, in the house's frame
        let w = &orte.werkstatt;
        let b = &w.tuer.benutzen;
        let mitte = w.welt(Vec3::new(0.5 * (b[0] + b[3]), 0.5 * (b[1] + b[4]), 0.5 * (b[2] + b[5])));
        let half = Vec3::new(0.5 * (b[3] - b[0]), 0.5 * (b[4] - b[1]), 0.5 * (b[5] - b[2]));
        let e_tuer = dinge.spawn_with((Pose::new(Transform::new(mitte, w.drehung())), Usable::boxed(Vec3::ZERO, half, "Werkstatt aufschließen", "tuer").with_reach(REICHWEITE)));
        // the car: a box around it (its pose follows the chassis)
        let e_auto = dinge.spawn_with((Pose::new(Transform::new(auto_iso(a.ort, a.gier).pos, Quat::from_axis_angle(Vec3::Y, a.gier))), Usable::boxed(Vec3::ZERO, Vec3::new(1.0, 0.95, 2.2), "Einsteigen", "auto").with_reach(REICHWEITE).with_body(kw)));
        // the workshop's things
        for n in nutz {
            let k = &n.kasten;
            let mitte = w.welt(Vec3::new(0.5 * (k[0] + k[3]), 0.5 * (k[1] + k[4]), 0.5 * (k[2] + k[5])));
            let half = Vec3::new(0.5 * (k[3] - k[0]), 0.5 * (k[4] - k[1]), 0.5 * (k[5] - k[2]));
            dinge.spawn_with((Pose::new(Transform::new(mitte, w.drehung())), Usable::boxed(Vec3::ZERO, half, n.hinweis, n.aktion).with_reach(REICHWEITE)));
        }
        let story = inhalt.anfang();
        let s = orte.start;
        let mut kamera = Follow::new(s.ort, kamera::ARM);
        kamera.yaw = s.gier;
        kamera.pitch = kamera::NICK;
        kamera.min_distance = kamera::ARM_MIN;
        kamera.max_distance = kamera::ARM_MAX;
        kamera.pitch_min = kamera::NICK_MIN;
        kamera.pitch_max = kamera::NICK_MAX;
        let mut spiel = Spiel {
            takt: 0,
            sim,
            ctl: CharacterController::new(figur_params()),
            figur: CharacterState::new(s.ort),
            haltung: crate::haltung::Stand::default(),
            schwimmer: crate::waten::Schwimmer::default(),
            wasser_gesagt: 0,
            soldat_waffe: None,
            glas: Default::default(),
            soldat_zielt: false,
            ctl_liegen: CharacterController::new(crate::haltung::liege_params()),
            luft: 0,
            gier: s.gier,
            kamera,
            kamera_abstand: kamera::ARM,
            kamera_seite: kamera::SEITE,
            kamera_hoehe: s.ort.y,
            kamera_halten: 0,
            kamera_halten_seite: 0,
            kamera_nah: false,
            modus: Modus::ZuFuss,
            tuer: Tuer { offen: false, auf: 0.0, aufgeschlossen: false, koerper },
            wagen: Wagen { koerper: kw, fahrzeug, gang: 1, frei: 0, lenkrad: 0.0 },
            leute,
            dinge,
            e_tuer,
            e_auto,
            story,
            gespraech: None,
            meldung: None,
            hinweis: None,
            ereignisse: Vec::new(),
            leben: None,
            hindernisse: Vec::new(),
            laute: Vec::new(),
            werkbank: None,
            fahrten: None,
            gefecht: None,
            zieht: false,
            sieg_gemeldet: false,
            karte: None,
            autos: Default::default(),
            gefahren: Default::default(),
            schirm: None,
            notaus: 0,
            drohnen: crate::drohnenkiste::Drohnen::default(),
            kapitel: None,
            schloss: None,
            schuetze: None,
            orte,
            inhalt,
        };
        spiel.kamera_setzen();
        spiel
    }

    /// (wave 5) the town's life from now on: the traffic, the tram, the people
    pub fn beleben(&mut self) {
        self.beleben_mit(crate::leben::Zahlen::default());
    }

    /// (g2fix) ... with so many people and vehicles
    pub fn beleben_mit(&mut self, z: crate::leben::Zahlen) {
        if self.leben.is_none() {
            let orte = self.orte.clone();
            self.leben = Some(Leben::mit(&orte, &mut Hand { sim: &mut self.sim, dinge: &mut self.dinge, laute: &mut self.laute }, z));
        }
    }

    /// (wave 5 part 2) castle Hohenkalm's doors and its clock from now on
    pub fn schloss_dazu(&mut self, d: Arc<crate::schloss::Daten>) {
        if self.schloss.is_none() {
            self.schloss = Some(crate::schloss::Schloss::neu(d, &mut self.sim));
        }
    }

    // ---- (Munster) the tanks

    /// the places of a game on the training area: the figure in the vehicle park, the rest of the town's play far away
    pub fn munster_orte(o: &Orte) -> Orte {
        let weg = Vec3::new(30_000.0, -40.0, 0.0);
        let mut n = o.clone();
        n.start = crate::orte::Ort { ort: Vec3::new(-8.0, crate::munster::LAGER_Y + 0.01, 742.0), gier: core::f64::consts::PI };
        n.werkstatt.ursprung = weg;
        n.auto.ort = weg + Vec3::new(60.0, 0.0, 0.0);
        n.leute.clear();
        let h = crate::munster::HALB;
        n.grenze = [-h, -h, h, h];
        n
    }

    /// the same game on the training area in the heath: no town, no story, its ground and what stands on it
    pub fn munster(orte: &Orte, inhalt: Arc<Inhalt>, gelaende: Arc<crate::munster::Gelaende>) -> Result<Spiel, String> {
        let mut s = Spiel::neu(Arc::new(Spiel::munster_orte(orte)), inhalt, &[]);
        // (the uncle's car waits far away on a plate of its own)
        let a = s.orte.auto.ort;
        crate::welt::kiste(&mut s.sim, a - Vec3::new(8.0, 1.0, 8.0), a + Vec3::new(8.0, 0.0, 8.0));
        s.karte = Some(crate::munster::Karte::neu(&mut s.sim, gelaende)?);
        s.schiessbahn_einrichten();
        // (twenty thousand trunks, put there one by one)
        s.sim.settle();
        Ok(s)
    }

    /// the map's own tick: trees under the vehicles, near a blast and in a shell's way, the craters, the targets
    fn karte_tick(&mut self, g: &mut Gefecht, vorher: u32) {
        let Some(k) = self.karte.as_mut() else { return };
        // ---- blades and buckets in the earth
        for p in g.panzer.iter_mut().filter(|p| !p.bau.werkzeuge.is_empty() && !p.zerstoert() && p.drehzahl > 100.0) {
            let l = p.lage(&self.sim);
            let vorn = l.rot.rotate(panzer::VORN);
            let hin = panzer::einheit(Vec3::new(vorn.x, 0.0, vorn.z), panzer::VORN);
            let v = self.sim.velocity(p.koerper).map_or(Vec3::ZERO, |v| v.0);
            for &(gelenk, ort, breite, schild) in &p.bau.clone().werkzeuge {
                let i = panzer::gelenk_iso(&p.bau, &l, p.turm, p.rohr, &p.gelenke, gelenk);
                let mut e = i.transform_point(ort);
                let q = i.rot.rotate(Vec3::X);
                let boden = k.hoehe(e.x, e.z);
                // (a mine plough that is down rides on its skids: it keeps its depth when the hull rises on starting or over a bump, and it
                // holds the vehicle at a walking pace; down means low on the vehicle, however far its nose is up just now)
                let unten = (e - l.pos).dot(l.rot.rotate(Vec3::Y)) < crate::munster::GLEITER && e.y < boden + 1.2;
                if schild && p.raeumt() && unten {
                    e.y = e.y.min(k.gelaende.hoehe(e.x, e.z) - 0.75 * crate::munster::FURCHE);
                    let zu_viel = clamp((v.dot(hin) - crate::munster::PFLUGTEMPO) / 0.8, 0.0, 2.0);
                    if let (true, Some((v, w))) = (zu_viel > 0.0, self.sim.velocity(p.koerper)) {
                        let b = 1.0 - 0.03 * zu_viel;
                        self.sim.set_velocity(p.koerper, Vec3::new(v.x * b, v.y, v.z * b), w);
                    }
                }
                if schild {
                    // (it works while the vehicle pushes it forwards; held up as for driving it digs nothing when the bow dips: a recovery tank
                    // at full speed heaped up 1.1 m of earth before itself and sat on it)
                    let j = &p.bau.gelenke[gelenk];
                    let oben = p.gelenke.get(gelenk).is_some_and(|w| (w - j.ruhe).abs() < 0.03 * (j.bis - j.von).abs());
                    if !oben && e.y < boden + 0.05 && v.dot(hin) > 0.15 {
                        // (the mines before it go to the side; a mine plough leaves a furrow with a bank on both sides)
                        g.raeumen.schieben(e, [q.x, q.z], 0.5 * breite, [hin.x, hin.z], v.dot(hin));
                        let m = if p.raeumt() { k.pfluegen(e, [q.x, q.z], 0.5 * breite, [hin.x, hin.z]) } else { k.graben(e, [q.x, q.z], 0.5 * breite, [hin.x, hin.z], None) };
                        if m > 0.0 {
                            if p.raeumt() {
                                // (those at the side lie on the bank, not under it)
                                g.raeumen.boden_neu(e, 7.0);
                            }
                            let b = (1.0 - 900.0 * m / p.bau.w.masse * 60.0).clamp(0.90, 1.0);
                            if let Some((v, w)) = self.sim.velocity(p.koerper) {
                                self.sim.set_velocity(p.koerper, Vec3::new(v.x * b, v.y, v.z * b), w);
                            }
                        }
                    }
                } else if e.y < boden - 0.05 && p.erde < crate::munster::LOEFFEL {
                    let r = i.rot.rotate(panzer::VORN);
                    let r = panzer::einheit(Vec3::new(r.x, 0.0, r.z), panzer::VORN);
                    p.erde += k.graben(e, [q.x, q.z], 0.5 * breite, [r.x, r.z], Some(p.erde));
                    p.grub = e;
                } else if p.erde > 0.0 && e.y > boden + 0.7 && (e.x - p.grub.x) * (e.x - p.grub.x) + (e.z - p.grub.z) * (e.z - p.grub.z) > 9.0 {
                    // (carried away from the hole it falls out)
                    let m = p.erde.min(0.9 * DT);
                    p.erde -= m;
                    k.schuetten(e.x, e.z, m);
                }
            }
        }
        // ---- a jet between the crowns of the trees
        for p in g.panzer.iter_mut().filter(|p| p.jet().is_some() && !p.zerstoert() && p.flug.as_ref().is_some_and(|f| f.luft && f.ueber < 20.0)) {
            let l = p.lage(&self.sim);
            let Some((v, _)) = self.sim.velocity(p.koerper) else { continue };
            if let Some((ort, seite)) = k.krone(&mut self.sim, &l, v) {
                self.laute.push(Laut { art: LautArt::Aufschlag, ort });
                match seite {
                    Some(s) => p.fluegel_schaden(s, 0.55),
                    None => p.schaden.struktur = 0.0,
                }
            }
        }
        for i in 0..g.panzer.len() {
            let p = &g.panzer[i];
            let l = p.lage(&self.sim);
            let Some((v, w)) = self.sim.velocity(p.koerper) else { continue };
            let fliegt = p.flug.as_ref().is_some_and(|f| f.luft && f.ueber > 3.0);
            let tempo = sqrt(v.x * v.x + v.z * v.z);
            // (a load under its canopies: neither the pond nor the trees far below it reach it)
            let hoch = l.pos.y - k.hoehe(l.pos.x, l.pos.z) > 3.0;
            // (what a lifter carries before itself reaches a tree before its hull does)
            if let Some((m, r, halb)) = g.rahmen_umriss(&self.sim, p.nr).filter(|_| tempo > 0.05) {
                if k.unter(&mut self.sim, m, r, halb, [v.x, v.z], p.bau.w.masse).zahl() > 0 {
                    self.laute.push(Laut { art: LautArt::Aufschlag, ort: m });
                }
            }
            if fliegt || hoch {
                continue;
            }
            let vorn = l.rot.rotate(panzer::VORN);
            let m = l.transform_point(Vec3::new(0.0, 0.0, p.bau.mitte.z));
            // (the region) on into a building: what is armoured goes through its walls, a car through boards and doors
            if let Some(b) = k.land_boden.as_mut().filter(|_| tempo > 0.05 || p.fahrt.abs() > 0.3) {
                let w = &p.bau.w;
                // (held by a wall it still pushes, as fast as its tracks want to go)
                let druck = if tempo < 0.5 * p.fahrt.abs() { vorn * p.fahrt } else { v };
                let schwer = w.masse >= 12_000.0 && p.bau.haut >= 8.0;
                if p.bau.antrieb != crate::bauart::Antrieb::Luft {
                    b.bauch(&Iso::new(l.transform_point(p.bau.mitte), l.rot), p.bau.halb, &|z| crate::fahrwerk::unten(&p.bau, z), !schwer);
                }
                // (its tracks and wheels break what is under its hull too)
                let (mut mitte, mut halb) = (p.bau.mitte, p.bau.halb);
                if schwer {
                    let (u, o) = (0.12f64.min(mitte.y - halb.y), mitte.y + halb.y);
                    (mitte.y, halb.y) = (0.5 * (u + o), 0.5 * (o - u));
                }
                // (a floor under a tank's hull it drives on; a light one breaks none it meets with its lower half)
                let unter = if schwer { p.bau.mitte.y - p.bau.halb.y - mitte.y } else { 0.0 };
                let e = b.rammen(&mut self.sim, &Iso::new(l.transform_point(mitte), l.rot), halb, unter, druck, w.masse, schwer);
                if e > 0.0 {
                    let rest = sqrt((1.0 - 2.0 * e / (w.masse * tempo * tempo)).max(0.10));
                    if let Some((v, w)) = self.sim.velocity(p.koerper) {
                        self.sim.set_velocity(p.koerper, Vec3::new(v.x * rest, v.y, v.z * rest), w);
                    }
                    self.laute.push(Laut { art: LautArt::Aufschlag, ort: m });
                    let p = &mut g.panzer[i];
                    p.fahrt *= rest;
                    crate::autos::anstossen(p, clamp(tempo * (1.0 - rest) / 2.5, 0.05, 1.0));
                }
            }
            let p = &g.panzer[i];
            // (the region) a guard rail holds what is light, or throws it back
            if let Some(zu) = k.land_boden.as_ref().filter(|_| tempo > 0.02).and_then(|b| b.planke_haelt(m, [vorn.x, vorn.z], [p.bau.halb.x, p.bau.halb.z], [v.x, v.z], p.bau.w.masse)) {
                let hinein = -(v.x * zu[0] + v.z * zu[1]);
                if hinein > 0.0 {
                    // (what scrapes along it loses a little too)
                    let ab = 1.25 * hinein;
                    let reibt = 1.0 - (0.25 * hinein / tempo).min(0.25);
                    self.sim.set_velocity(p.koerper, Vec3::new((v.x + zu[0] * ab) * reibt, v.y, (v.z + zu[1] * ab) * reibt), w);
                    if hinein > 1.5 {
                        self.laute.push(Laut { art: LautArt::Blech, ort: m });
                        let p = &mut g.panzer[i];
                        if let Some(w) = p.zivil.as_ref().and_then(|f| self.autos.wagen.get_mut(&f.nr)) {
                            // (along the whole side that scraped)
                            let s = if vorn.x * zu[1] - vorn.z * zu[0] > 0.0 { 1.0 } else { -1.0 };
                            for z in [0.6, -0.4] {
                                w.streift(l.transform_point(Vec3::new(s * p.bau.halb.x, 0.6, z * p.bau.halb.z)), Vec3::new(zu[0], 0.0, zu[1]), 0.03 * hinein);
                            }
                        }
                        p.fahrt *= 0.4;
                        crate::autos::anstossen(p, clamp(hinein / 6.0, 0.15, 1.0));
                    }
                }
                continue;
            }
            // (the region) nose on the one bank of a brook, tail on the other, a tank lay there for good.  In truth its tracks run round nose and tail and draw it up: as long
            // as it hardly moves its hull does not rub
            if k.land_boden.is_some() && p.bau.antrieb == crate::bauart::Antrieb::Kette && tempo < 1.6 && (l.pos.x - crate::flugplatz::platz(l.pos.x)).abs().max(l.pos.z.abs()) > crate::munster::HALB {
                let liegt = tempo < 1.0 && l.rot.rotate(Vec3::Y).y > 0.75;
                self.sim.set_material(p.koerper, if liegt { 0.02 } else { panzer::WANNE_REIBT }, 0.0, 0.0);
                g.panzer[i].umlauf = liegt;
            }
            let p = &g.panzer[i];
            // (a heavy one that stands with its nose at a young tree, a fence, and gives gas pushes it over, as fast as its tracks want to go)
            let druck = if p.bau.w.masse >= 12_000.0 && p.fahrt.abs() > 0.8 && tempo < 0.5 * p.fahrt.abs() { vorn * p.fahrt } else { v };
            if druck.x * druck.x + druck.z * druck.z < 0.8 * 0.8 {
                continue;
            }
            let n = k.unter(&mut self.sim, m, [vorn.x, vorn.z], [p.bau.halb.x + 0.15, p.bau.halb.z + 0.25], [druck.x, druck.z], p.bau.w.masse);
            if n.zahl() > 0 {
                // (a wall, a fence, a lamp takes its share of the motion)
                let rest = sqrt((1.0 - 2.0 * n.energie / (p.bau.w.masse * tempo * tempo).max(1.0)).max(0.10));
                let b = (1.0 - 1400.0 * n.baeume as f64 / p.bau.w.masse).max(0.7) * rest;
                self.sim.set_velocity(p.koerper, Vec3::new(v.x * b, v.y, v.z * b), w);
                self.laute.push(Laut { art: LautArt::Aufschlag, ort: m });
                if n.energie > 0.0 {
                    // (nor does the motor make up for it at once)
                    let p = &mut g.panzer[i];
                    p.fahrt *= rest;
                    if let Some(w) = p.zivil.as_ref().and_then(|f| self.autos.wagen.get_mut(&f.nr)) {
                        // (a fence scratches it, a wall it goes through presses its nose in)
                        let vor = if v.dot(vorn) < 0.0 { -1.0 } else { 1.0 };
                        let q = 0.7 * p.bau.halb.x * if self.takt & 1 == 0 { 1.0 } else { -1.0 };
                        w.streift(l.transform_point(Vec3::new(q, 0.6, p.bau.mitte.z + vor * p.bau.halb.z)), vorn * -vor, 0.030 * tempo * (1.0 - rest) + 0.012);
                    }
                    crate::autos::anstossen(p, clamp(tempo * (1.0 - rest) / 2.5, 0.1, 1.0));
                }
            }
        }
        for v in g.vorfaelle.iter().filter(|v| v.nr > vorher) {
            // (water over the ground takes a blast: no crater)
            let trocken = v.panzer.is_none() && k.wasser(v.ort.x, v.ort.z) < 0.4;
            // (the region) the cars: a blast by its charge, a shell or a tank that goes up
            let auto = match v.was {
                crate::gefecht::Was::Sprengung => Some((clamp(5.5 * crate::autos::dritte_wurzel(v.ladung.max(0.05)), 2.0, 45.0).min(v.mass.max(2.0)), clamp(crate::autos::dritte_wurzel(v.ladung.max(0.05)), 0.3, 1.5))),
                crate::gefecht::Was::Raeumung => Some((9.0, 1.0)),
                crate::gefecht::Was::Explosion => Some((9.0, 1.2)),
                crate::gefecht::Was::Einschlag => Some((0.0, v.mass)),
                _ => None,
            };
            if let Some((r, mass)) = auto {
                self.autos.beschuss(&mut self.sim, k.land_boden.as_mut(), v.ort, v.richtung, r, mass, &mut self.laute);
            }
            match v.was {
                // (a blast fells the trees round it by its charge and digs a crater where it meets the ground; (military wave 2) the player's
                // grenade only its small one)
                crate::gefecht::Was::Sprengung if v.zu_fuss && v.ladung < crate::munster::LADUNG_MIN => {
                    k.granate(v.ort, v.nr, trocken);
                }
                crate::gefecht::Was::Sprengung => {
                    k.einschlag(&mut self.sim, v.ort, v.ladung, v.nr, trocken);
                    g.raeumen.boden_neu(v.ort, 5.0);
                }
                crate::gefecht::Was::Raeumung => {
                    k.raeumen(&mut self.sim, v.ort, v.nr);
                    g.raeumen.boden_neu(v.ort, 6.0);
                }
                crate::gefecht::Was::Explosion => {
                    k.umwerfen(&mut self.sim, v.ort.x, v.ort.z, 0.35 * v.mass.max(6.0));
                }
                // (a gun's shell through a trunk fells the tree: Vorfall::mass is its calibre over 88 mm)
                crate::gefecht::Was::Einschlag if v.mass * 88.0 >= crate::munster::KALIBER_BAUM => {
                    k.stamm(&mut self.sim, v.ort, v.richtung);
                }
                _ => {}
            }
            // (the region) its buildings, walls, streets.  (A shell without a charge has made its holes already: Gefecht::fliegen)
            if let Some(b) = k.land_boden.as_mut() {
                match v.was {
                    crate::gefecht::Was::Sprengung | crate::gefecht::Was::Raeumung => b.treffer(&mut self.sim, v.ort, v.richtung, v.ladung, v.nr, trocken),
                    // (what was left of its shells)
                    crate::gefecht::Was::Explosion => b.treffer(&mut self.sim, v.ort, v.richtung, 6.0, v.nr, false),
                    crate::gefecht::Was::Einschlag if v.mass * 88.0 < crate::zerstoerung::KANONE => b.einschlag(v.ort, v.mass * 88.0),
                    _ => {}
                }
            }
        }
        if let Some(b) = k.land_boden.as_mut() {
            crate::land_spiel::schutt_faellt(&mut self.sim, b, g, &mut self.autos, &mut self.laute);
        }
        g.raeumen.aufsetzen(k);
        // ---- the range ((military wave 2) what the player fires on foot counts as his, from where he stands)
        let mein = g.mein;
        let figur = self.figur.position;
        let von = |i: usize| if i == crate::gefecht::ZU_FUSS { figur } else { g.panzer.get(i).map_or(Vec3::ZERO, |p| p.lage(&self.sim).pos) };
        let spieler = if self.modus == Modus::ZuFuss { crate::gefecht::ZU_FUSS } else { mein };
        let mut blaetter: Vec<(Vec3, f64)> = Vec::new();
        for x in &g.geschosse {
            let a = x.ort - x.v * DT;
            if let Some(p) = k.treffen(a, x.ort, 0.0, von(x.von), x.von == mein || x.von == crate::gefecht::ZU_FUSS, self.takt) {
                blaetter.push((p, x.waffe.kaliber));
            }
        }
        for v in g.vorfaelle.iter().filter(|v| v.nr > vorher && matches!(v.was, crate::gefecht::Was::Sprengung | crate::gefecht::Was::Einschlag)) {
            // (a burst in front of it, a shell that met the ground behind it in the tick it went through it: a tick of the fastest of them
            // is 29 m)
            let d = v.richtung * 30.0;
            k.treffen(v.ort - d, v.ort, if v.was == crate::gefecht::Was::Sprengung { v.mass } else { 0.0 }, von(spieler), true, self.takt);
        }
        for (i, p) in g.panzer.iter().enumerate() {
            for b in p.kugeln.iter().flatten().filter(|_| !p.kugeln.is_empty()) {
                if b.nr > p.gesehen {
                    if let Some((ort, _)) = b.treffer.filter(|_| !b.stahl) {
                        self.autos.kugel(&mut self.sim, k.land_boden.as_mut(), ort, b.richtung, &mut self.laute);
                        if let Some(l) = k.land_boden.as_mut() {
                            l.einschlag(ort, 7.62);
                        }
                    }
                    k.treffen(b.von, b.von + b.richtung * b.weit.min(420.0), 0.0, b.von, i == mein, self.takt);
                }
            }
        }
        for p in g.panzer.iter_mut() {
            p.gesehen = p.kugeln.iter().flatten().map(|b| b.nr).max().unwrap_or(0);
        }
        for (p, _) in blaetter {
            self.laute.push(Laut { art: LautArt::Abpraller, ort: p });
        }
        // ---- the infantry's range
        let neu: Vec<_> = g.vorfaelle.iter().filter(|v| v.nr > vorher).copied().collect();
        for ort in k.schiessbahn.verfolgen(&g.geschosse, &neu, self.takt) {
            self.laute.push(Laut { art: LautArt::Abpraller, ort });
        }
    }

    /// a Tiger on the ground at a place, its front where `gier` says
    pub fn panzer_aufstellen(&mut self, ort: Vec3, gier: f64) {
        if self.gefecht.is_none() {
            self.panzer_dazu(Art::Tiger, (ort, gier), (ort, gier));
        }
    }

    /// another tank: where it stands at first, where it goes when a fight begins
    pub fn panzer_dazu(&mut self, art: Art, steht: Standplatz, kaempft: Standplatz) {
        if self.gefecht.is_none() {
            self.gefecht_anlegen();
        }
        if let Some(g) = self.gefecht.as_mut() {
            g.dazu(&mut self.sim, &mut self.dinge, art, steht, kaempft);
        }
    }

    /// the fight without a vehicle yet: the kinds, the roads of the map, its air (the first vehicle, the player's first shot on foot)
    pub(crate) fn gefecht_anlegen(&mut self) {
        let wege = self.karte.as_ref().map(|k| crate::munster::wege(&k.gelaende, 40.0));
        let ueber_den_fluss = self.karte.as_ref().zip(wege.clone()).map(|(k, w)| Arc::new(Strassen::offen(crate::schwimmen::netz(w, &|a, b| crate::munster::trocken(&k.gelaende, a, b)))));
        let netz = wege.map(Strassen::offen).unwrap_or_default();
        let Ok(bau) = Bauart::mit_zivilen() else { return };
        let mut g = Gefecht::neu(bau, Arc::new(netz));
        g.luftraum = self.karte.is_some().then_some(crate::flugplatz::Luftraum::ueber(self.karte.as_ref().and_then(|k| k.gelaende.land)));
        g.wasser = self.karte.as_ref().map(|k| k.gelaende.clone());
        g.wasserwege = ueber_den_fluss;
        if self.karte.is_some() {
            g.raeumen = crate::raeumschnur::Raeumen::neu(crate::raeumbahn::minen());
        }
        self.gefecht = Some(g);
    }

    /// the tank the player is in, or was in last
    pub fn panzer(&self) -> Option<&Panzer> {
        self.gefecht.as_ref().and_then(|g| g.mein())
    }

    /// what the camera turns about while it drives
    pub fn panzer_drehpunkt(&self) -> Vec3 {
        let (p, h) = self.panzer().map_or((self.figur.position, kamera::PANZER_DREHPUNKT), |p| (p.lage(&self.sim).pos, if p.flug.is_some() { kamera::LUFT_DREHPUNKT } else { kamera::PANZER_DREHPUNKT }));
        let h = self.wagen_drehpunkt().unwrap_or(h);
        let laden = self.gefecht.as_ref().and_then(|g| g.blick_im_laderaum(&self.sim));
        p + Vec3::new(0.0, laden.unwrap_or(h), 0.0)
    }

    /// the player's seat in it (None: not in it)
    pub fn platz(&self) -> Option<Platz> {
        self.panzer().filter(|_| self.modus == Modus::ImPanzer).map(|p| p.platz)
    }

    /// where the streamed pieces are wanted: the gunner's sight shows what is far ahead as if it were near
    pub fn fernblick(&self) -> Vec3 {
        let f = self.fokus();
        match self.panzer() {
            Some(p) if self.platz() == Some(Platz::Richtschuetze) => {
                let (_, r) = p.bohrung(&self.sim);
                // (at most so far that what stands around the tank stays)
                f + Vec3::new(r.x, 0.0, r.z).normalize_or_zero() * (28.0 * (p.zoom - 1.0)).min(68.0)
            }
            _ => f,
        }
    }

    /// (4c) their tick before the physics: what the player does in his seat, the crews, the shells.  `vorfall`: the last thing that had
    /// happened before this tick began (what the drones let off in it is new to the map's tick, karte_tick)
    fn panzer_tick(&mut self, e: &Eingabe, vorfall: u32) {
        let mut eingabe = *e;
        if self.modus == Modus::ImPanzer && e.kuppeln {
            if let Some(i) = self.gefecht.as_ref().and_then(|g| g.ladewechsel(&self.sim)) {
                self.benutzen(&format!("panzer:{i}"));
                eingabe = Eingabe { bremse: true, ..Eingabe::default() };
            }
        }
        let e = &eingabe;
        if e.wechsel != 0 {
            self.panzer_wechseln(e.wechsel.signum());
        }
        if e.gefecht {
            self.gefahren_alle_ab();
        }
        self.gefahren_tick();
        let auge = (self.modus == Modus::ImPanzer).then(|| self.ansicht_raum());
        if let Some(k) = self.karte.as_mut() {
            let _zeit = messe(Uhr::Karte);
            k.tick(&mut self.sim, DT);
        }
        let Some(mut g) = self.gefecht.take() else { return };
        if e.zuruecksetzen {
            self.gefecht = Some(g);
            self.panzer_zuruecksetzen();
            return;
        }
        if e.gefecht && (!g.an || g.sieger.is_some()) {
            g.beginnen(&mut self.sim, &mut self.dinge, self.modus == Modus::ImPanzer);
            let her = if g.seite == 0 { "Das Gefecht beginnt: Die anderen kommen von Norden." } else { "Das Gefecht beginnt: Die anderen kommen von Süden." };
            self.melde(if self.modus == Modus::ImPanzer { her } else { "Das Gefecht beginnt. Steigen Sie in einen Panzer, oder sehen Sie zu." }, Vec::new());
        }
        let drin = self.modus == Modus::ImPanzer;
        let kurs = g.mein().filter(|p| drin && p.flug.is_some()).map(|p| p.kurs(&self.sim));
        let alt = g.mein().map_or(Platz::Kommandant, |p| p.platz);
        let sicht = g.mein().filter(|_| drin).and_then(|p| p.ansicht(&self.sim));
        let neu = e.platz.and_then(|n| Platz::ALLE.get(n as usize).copied());
        let jet = drin && g.mein().is_some_and(|p| p.jet().is_some());
        let innen = neu.unwrap_or(alt) != Platz::Kommandant && alt != Platz::Kommandant || jet;
        let mut b = Befehl {
            vor: clamp(e.vor, -1.0, 1.0),
            seite: clamp(e.seite, -1.0, 1.0),
            bremse: e.bremse,
            feuer: e.feuer,
            mg: e.mg,
            blick: if innen { [e.blick_x, e.blick_y] } else { [0.0; 2] },
            zoom: e.zoom,
            platz: neu,
            halten: e.halten,
            waffe: e.waffe,
            sinken: e.sinken,
            auge,
            nebel: e.nebel,
            arbeit: e.arbeit,
            kuppeln: e.kuppeln,
            auf: e.auf,
            schnur: e.schnur,
            kran: e.kran,
            waerme: e.fernglas,
            quer: e.laufen,
        };
        if let Some(j) = g.panzer.get_mut(g.mein).filter(|_| jet).and_then(|p| p.flug.as_mut()).and_then(|f| f.jet.as_mut()) {
            j.abstand = self.kamera.distance;
        }
        let belegt = drin && g.mein().is_some() && (g.rampe_belegt(&self.sim, g.mein) || g.ladung_belegt(&self.sim, g.mein).is_some());
        if belegt {
            if e.auf || e.vor > 0.0 { g.ansage = Some(g.ladung_belegt(&self.sim, g.mein).unwrap_or("Laderampe freihalten und Fahrzeuge vollständig einparken.")); }
            b.auf = false;
            b.vor = -1.0;
            b.bremse = true;
        }
        if drin && g.im_laderaum(&self.sim) {
            b.feuer = false;
            b.halten = false;
            b.mg = false;
            if let Some(p) = g.mein() {
                b.vor = clamp(b.vor, -3.2 / p.bau.w.zurueck.max(3.2), 3.2 / p.bau.w.vor.max(3.2));
            }
        }
        // (tieflader.rs) a low-loader behind the tractor: its ramps; the chains for whoever stands on it or pulls it
        let tief = if drin { g.mein_tieflader(&self.sim) } else { None };
        let rampen = tief.filter(|&k| drin && e.auf && (k == g.mein || g.auflieger(g.mein) == Some(k)));
        if let Some(k) = rampen {
            g.ansage = g.rampen(&self.sim, k).or(g.ansage.take());
        }
        if let Some(k) = tief.filter(|&k| e.arbeit && (k == g.mein || g.auflieger(g.mein) == Some(k) || g.zurrbar(&self.sim, k))) {
            g.ansage = g.festzurren(&mut self.sim, k).or(g.ansage.take());
            b.arbeit = false;
        }
        // (abschleppen.rs) a recovery lorry: its lift arm, its beacons; its crane only while the arm is folded up
        let hubarm = drin && g.mein().is_some_and(|p| p.hubarm.is_some());
        if hubarm {
            if e.auf && !belegt {
                g.ansage = g.hubarm_taste(&self.sim, g.mein).or(g.ansage.take());
            }
            g.hubarm_tasten(&mut b);
        }
        if let Some(p) = g.panzer.get_mut(g.mein).filter(|p| drin && e.auf && rampen.is_none() && !belegt && !hubarm && p.am_pult().is_none() && !p.ponton.as_ref().is_some_and(|q| q.schwimmt)) {
            // (a gun on a trailer goes into its place or out of it)
            g.ansage = if p.bau.lastanhaenger() || p.bau.lkwbett.is_some() { g.bordwaende(&self.sim, g.mein) } else if p.bau.sanitaet.is_some() { g.sani_tueren(&self.sim, g.mein) } else if p.zug.is_some() { p.stellung_wechseln() } else { p.offen = !p.offen; None }.or(g.ansage.take());
        }
        // (Z on foot lies down)
        if let Some(p) = g.panzer.get_mut(g.mein).filter(|_| drin && e.hinlegen) {
            g.ansage = p.schwimmbereit_machen().or(g.ansage.take());
        }
        if let Some(k) = g.an_der_tuer(&self.sim, self.figur.position).filter(|_| !drin && e.auf && self.modus == Modus::ZuFuss) {
            g.panzer[k].offen = !g.panzer[k].offen;
        }
        if !drin && e.auf && self.modus == Modus::ZuFuss {
            if let Some(k) = g.am_heck(&self.sim, self.figur.position) {
                g.panzer[k].offen = true;
            } else if let Some(k) = g.neben_dem_tieflader(&self.sim, self.figur.position).or_else(|| g.am_anhaenger(&self.sim, self.figur.position)) {
                g.ansage = g.bordwaende(&self.sim, k).or(g.ansage.take());
            } else if let Some(k) = g.am_sanitaetswagen(&self.sim, self.figur.position) {
                g.ansage = g.sani_tueren(&self.sim, k).or(g.ansage.take());
            }
        }
        if !drin && e.kuppeln && self.modus == Modus::ZuFuss && !g.winde_zu_fuss(&self.sim, self.figur.position) {
            g.kuppeln_anhaenger(&mut self.sim, None, Some(self.figur.position));
        }
        if !drin && e.arbeit && self.modus == Modus::ZuFuss && self.schuetze.as_ref().is_none_or(|s| s.gezogen == 0.0) {
            if let Some(k) = g.neben_dem_tieflader(&self.sim, self.figur.position) {
                g.ansage = g.festzurren(&mut self.sim, k).or(g.ansage.take());
            }
        }
        // (the howitzer's map: a digit lays the gun on a find of the Pegasus)
        if drin && b.waffe.is_some_and(|n| g.auf_fund_richten(n, self.karte.as_ref().map(|k| &*k.gelaende))) {
            b.waffe = None;
        }
        let zeit = messe(Uhr::Boden);
        if let Some(k) = &self.karte {
            g.panzer.iter_mut().filter(|p| p.bau.antrieb == crate::bauart::Antrieb::Rad).for_each(|p| {
                let l = p.lage(&self.sim).pos;
                // (rubble is no bridge: what lies under it counts)
                let schutt = k.land_boden.as_ref().map_or(0.0, |b| b.zerstoerung.auflage.an(l.x, l.z).max(0.0));
                crate::fahrwerk::am_boden(p, &k.gelaende, l - Vec3::new(0.0, schutt, 0.0));
            });
            for p in g.panzer.iter_mut().rev().take_while(|p| p.zivil.is_some()) {
                p.zivil_boden(k.gelaende.land, self.gefahren.nass, self.takt);
            }
        }
        // (waten.rs) what the water does to each of them
        if let Some(k) = &self.karte {
            for p in g.panzer.iter_mut() {
                crate::waten::tick(p, &mut self.sim, k);
                if g.an {
                    crate::waten::voraus(p, &self.sim, k);
                    crate::schwimmen::voraus(p, &p.lage(&self.sim), k);
                }
            }
            crate::schwimmen::wellengang(&mut g);
            crate::waten::lose(&mut g, &mut self.sim, k);
        }
        drop(zeit);
        g.aufsaetze.figur = (self.modus == Modus::ZuFuss).then_some(self.figur.position);
        g.sanitaet(&self.sim, (!drin && self.modus == Modus::ZuFuss).then_some(self.figur.position));
        self.autos.vorher(&mut self.sim, &mut g.panzer, self.karte.as_mut().and_then(|k| k.land_boden.as_mut()));
        // (the region) the shells' way goes through its buildings: its damage is the fight's for as long as they fly
        if let Some(b) = self.karte.as_mut().and_then(|k| k.land_boden.as_mut()) {
            g.reste = Some(b.zerstoerung.reste());
            g.truemmer = Some(core::mem::take(&mut b.zerstoerung));
        }
        g.vor_schritt(&mut self.sim, drin.then_some(&b), &self.hindernisse, &mut self.laute);
        if let (Some(b), Some(z)) = (self.karte.as_mut().and_then(|k| k.land_boden.as_mut()), g.truemmer.take()) {
            b.zerstoerung = z;
        }
        self.autos.druecken(&mut self.sim, &mut g.panzer, &mut self.laute);
        for (n, p) in g.panzer.iter_mut().enumerate().rev().take_while(|(_, p)| p.zivil.is_some()) {
            let (griff, frei) = (p.griff_boden, drin && n == g.mein);
            if let Some((a, tritt)) = p.zivil.as_mut().and_then(|f| f.auflieger.as_mut().map(|a| (a, [f.tritt, if !frei { 0.0 } else if f.gang < 0 { -f.gas } else { f.gas }]))) {
                a.tick(&mut self.sim, tritt, griff, !frei);
            }
        }
        let am_pult = drin && g.mein().is_some_and(|p| p.am_pult().is_some());
        let zeit = messe(Uhr::Aufklaerung);
        if let Some(w) = g.aufklaeren(&self.sim, self.karte.as_ref().map(|k| &*k.gelaende), am_pult.then_some(&b)) {
            g.ansage = Some(w.text());
        }
        drop(zeit);
        let zeit = messe(Uhr::Treffer);
        // (what is left of its buildings changes now: nobody else holds it meanwhile, or all of it would be copied)
        g.reste = None;
        self.karte_tick(&mut g, vorfall);
        g.reste = self.karte.as_ref().and_then(|k| k.land_boden.as_ref()).map(|b| b.zerstoerung.reste());
        drop(zeit);
        // (the camera behind a helicopter turns with it)
        if let (Some(a), Some(p)) = (kurs, g.mein().filter(|p| p.flug.is_some())) {
            let dreht = self.sim.velocity(p.koerper).map_or(0.0, |v| v.1.y) * DT;
            self.kamera.yaw = game::camera::wrap_angle(self.kamera.yaw + if a.is_finite() { dreht } else { 0.0 });
        }
        let zieht = drin && g.mein().is_some_and(|p| p.last > 0.0);
        if zieht != self.zieht && drin {
            // (a tractor with a low-loader is 24 m long)
            let lang = zieht && g.auflieger(g.mein).is_some();
            self.kamera.max_distance = if lang { 48.0 } else if zieht { 34.0 } else { 22.0 };
            self.kamera.distance = if lang { kamera::ABSTAND_SATTELZUG } else if zieht { kamera::ABSTAND_GESPANN } else { kamera::ABSTAND_PANZER };
        }
        self.zieht = zieht;
        // (beside a crane on its pads one goes back as far as its boom reaches)
        if let Some(p) = g.mein().filter(|p| drin && p.bau.kran.is_some()) {
            let weit = if p.kran_haelt() { 60.0 } else if zieht { 34.0 } else { 22.0 };
            self.kamera.max_distance = weit;
            self.kamera.distance = self.kamera.distance.min(weit.max(self.kamera.distance - 12.0 * DT));
        }
        let jetzt = g.mein().map_or(Platz::Kommandant, |p| p.platz);
        let sieger = g.sieger;
        let ansage = g.ansage.take();
        self.gefecht = Some(g);
        if let Some(a) = ansage {
            self.melde(a, Vec::new());
        }
        self.feuer_melden();
        self.im_wasser();
        // (nobody is in a jet that breaks up)
        if jet && self.panzer().is_some_and(|p| p.zerstoert()) {
            self.schleudern();
            return;
        }
        // (up into the hatch, or out of a wreck: the camera looks where the seat below did)
        if drin && !jet && jetzt == Platz::Kommandant && alt != Platz::Kommandant {
            if let Some(v) = sicht {
                self.kamera.yaw = atan2(-v.forward.x, -v.forward.z);
            }
            self.kamera.pitch = kamera::NICK_PANZER;
            self.kamera_setzen();
        }
        if let Some(s) = sieger.filter(|_| !self.sieg_gemeldet) {
            self.sieg_gemeldet = true;
            self.melde(if s == 0 { "Das Gefecht ist vorbei: Blau hat gewonnen. R stellt alle wieder auf." } else { "Das Gefecht ist vorbei: Rot hat gewonnen. R stellt alle wieder auf." }, Vec::new());
        }
        if sieger.is_none() {
            self.sieg_gemeldet = false;
        }
    }

    /// all tanks whole on the market again; the player beside his
    pub fn panzer_zuruecksetzen(&mut self) {
        self.gefahren_alle_ab();
        let drin = self.modus == Modus::ImPanzer;
        if let Some(k) = self.karte.as_mut() {
            k.bahn_neu();
        }
        if let Some(g) = self.gefecht.as_mut() {
            g.zuruecksetzen(&mut self.sim, &mut self.dinge);
        }
        self.drohnen_neu();
        if drin {
            // (still in it, where it stands now)
            self.panzer_einsteigen();
        }
        self.melde("Alle Fahrzeuge stehen wieder auf dem Platz.", Vec::new());
    }

    pub(crate) fn panzer_einsteigen(&mut self) {
        // (from any stance: in a seat one sits)
        self.haltung_zuruecksetzen();
        self.kiste_abstellen(true);
        self.modus = Modus::ImPanzer;
        self.zieht = false;
        self.kamera.min_distance = 5.5;
        self.kamera.max_distance = 22.0;
        self.kamera.distance = kamera::ABSTAND_PANZER;
        self.kamera.pitch = kamera::NICK_PANZER;
        self.kamera.pitch_min = -0.9;
        self.kamera.pitch_max = 0.45;
        if self.panzer().is_some_and(|p| p.flug.is_some()) {
            (self.kamera.min_distance, self.kamera.max_distance, self.kamera.distance) = (11.0, 48.0, kamera::ABSTAND_LUFT);
            (self.kamera.pitch_min, self.kamera.pitch_max) = (-1.35, 0.75);
        }
        if let Some(j) = self.panzer().and_then(|p| p.bau.luft.as_ref()?.jet.as_ref()) {
            let span = j.spitze.x;
            (self.kamera.min_distance, self.kamera.max_distance, self.kamera.distance) = (14.0f64.max(1.7 * span), 70.0f64.max(5.0 * span), kamera::ABSTAND_JET.max(2.6 * span));
        }
        if let Some(g) = self.gefecht.as_mut() {
            let voll = !g.an;
            let n = g.mein;
            let seite = g.seite;
            if let Some(p) = g.panzer.get_mut(n) {
                let (_, r) = p.bohrung(&self.sim);
                self.kamera.yaw = atan2(-r.x, -r.z);
                p.platz = Platz::Kommandant;
                // (the Pegasus flies for whoever sits in it)
                if p.pegasus().is_some() {
                    p.seite = seite;
                }
                // (in a fight what was fired is gone)
                if voll {
                    p.auffuellen();
                }
            }
        }
        self.kamera_setzen();
        self.figur.velocity = Vec3::ZERO;
        self.ereignisse.push(Ereignis::Eingestiegen);
    }

    /// straight into the next vehicle that is whole, in a fight the next one of one's own side (its crew takes the other one over)
    pub fn panzer_wechseln(&mut self, vor: i8) {
        let drin = self.modus == Modus::ImPanzer;
        if !drin && self.modus != Modus::ZuFuss || self.schirm.is_some() {
            return;
        }
        let Some(g) = self.gefecht.as_ref().filter(|g| !g.panzer.is_empty()) else { return };
        let (n, hier) = (g.panzer.len() as i64, g.mein as i64);
        // (the Pegasus' crew flies on without him)
        let bleibt = g.mein().is_some_and(|p| p.pegasus().is_some() && p.hoch_genug());
        if drin && !g.an && !bleibt && g.mein().is_some_and(|p| p.flug.as_ref().is_some_and(|f| f.luft) && !p.zerstoert()) {
            self.melde("Erst landen.", Vec::new());
            return;
        }
        // (who took the red side stays on it, before a fight too; on the blue side every vehicle is there until one begins)
        let seite = if g.seite != 0 { g.seite } else { g.mein().map_or(0, |p| p.seite) };
        // (from the ground: the one he was in last, or the first)
        let von = if drin { i64::from(vor) } else { 0 };
        let neu = (0..n).map(|k| ((hier + von + k * i64::from(vor)) % n + n) % n).find(|&k| {
            let p = &g.panzer[k as usize];
            !p.zerstoert() && (!g.an && g.seite == 0 || p.seite == seite || p.pegasus().is_some()) && g.zugang(&self.sim, k as usize) && !p.bau.nachlaeufer() && p.zivil.is_none()
        });
        let Some(k) = neu.filter(|&k| !drin || k != hier) else { return };
        if let Some(g) = self.gefecht.as_mut() {
            if let Some(p) = g.panzer.get_mut(hier as usize) {
                (p.arbeitet, p.platz) = (false, Platz::Kommandant);
                p.fliegt_weiter(&self.sim);
            }
            g.mein = k as usize;
        }
        self.panzer_einsteigen();
        let name = self.panzer().map_or("", |p| p.bau.art.name());
        self.melde(name, Vec::new());
    }

    /// down from the tank on the side where there is room; not while it moves
    pub fn panzer_aussteigen(&mut self) -> bool {
        if self.notausstieg() {
            return false;
        }
        if let Some(raus) = self.wagen_aussteigen(false) {
            return raus;
        }
        let Some((l, tempo)) = self.panzer().map(|p| (p.lage(&self.sim), p.tempo(&self.sim))) else { return false };
        if tempo.abs() > 1.0 || self.panzer().is_some_and(|p| p.flug.as_ref().is_some_and(|f| f.luft)) {
            self.melde(if self.panzer().is_some_and(|p| p.flug.is_some()) { "Erst landen." } else { "Erst anhalten." }, Vec::new());
            return false;
        }
        // (out of a seat of the Pegasus one stands in its cabin)
        if self.aufstehen() {
            self.zu_fuss();
            return true;
        }
        // A transport is wider than all the usual stepping-off points. Get out beside a side door, clear of the gear.
        let tueren = self.panzer().filter(|p| p.jet().is_some()).and_then(|p| p.bau.gelenke.iter().find(|g| g.name.starts_with("tuer ")))
            .map(|g| [g.ort.x.abs() + 0.92, -g.ort.x.abs() - 0.92].map(|x| (x, g.ort.z - 1.36)));
        let plaetze = [(2.45, 0.6), (-2.45, 0.6), (2.45, -1.6), (-2.45, -1.6), (0.0, -3.9), (0.0, 4.0)];
        let im_deck = self.gefecht.as_ref().is_some_and(|g| g.im_laderaum(&self.sim));
        let ende = self.panzer().map_or(0.0, |p| p.bau.halb.z + 0.85);
        let hinter = im_deck.then_some([(0.0, -ende), (0.0, ende)]);
        for (x, z) in tueren.into_iter().flatten().chain(hinter.into_iter().flatten()).chain(plaetze) {
            let p = l.transform_point(Vec3::new(x, 1.0, z));
            let boden = self.sim.world().ray_cast(p + Vec3::new(0.0, 1.5, 0.0), Vec3::new(0.0, -1.0, 0.0), 5.0, &Filter::mask(EBENE_WELT | crate::welt::EBENE_DECK)).map(|(_, h)| h.point);
            // (into water too deep to stand in: at its surface, waten.rs)
            let nass = self.schwimmhoehe(p.x, p.z).filter(|_| self.karte.as_ref().is_some_and(|k| k.gelaende.spiegel_an(p).is_some())).map(|y| Vec3::new(p.x, y, p.z)).filter(|n| boden.is_none_or(|b| b.y < n.y));
            let Some(point) = nass.or(boden) else { continue };
            let st = CharacterState::new(point + Vec3::new(0.0, 0.01, 0.0));
            let mut im = Vec::new();
            self.sim.world().overlap(&self.ctl.capsule(false), &self.ctl.capsule_iso(&st), &Filter::mask(panzer::IM_WEG), &mut im);
            if im.is_empty() {
                // (at a transport's door towards the door, not towards its middle far away)
                let d = if tueren.is_some_and(|t| t.contains(&(x, z))) { l.transform_point(Vec3::new(0.0, 0.0, z)) } else { l.pos } - point;
                self.figur = st;
                self.gier = atan2(-d.x, -d.z);
                self.zu_fuss();
                return true;
            }
        }
        self.melde("Hier kann man nicht aussteigen.", Vec::new());
        false
    }

    /// on foot again where the figure stands now, the camera behind it
    pub(crate) fn zu_fuss(&mut self) {
        self.modus = Modus::ZuFuss;
        self.kamera.min_distance = kamera::ARM_MIN;
        self.kamera.max_distance = kamera::ARM_MAX;
        self.kamera.distance = kamera::ARM;
        self.kamera.pitch = kamera::NICK;
        self.kamera.pitch_min = kamera::NICK_MIN;
        self.kamera.pitch_max = kamera::NICK_MAX;
        self.kamera.yaw = self.gier;
        self.kamera_setzen();
        self.ereignisse.push(Ereignis::Ausgestiegen);
    }

    // ---- (wave 5, klang) the bench

    /// the workshop's bench from now on: repairs by hand, customers with their devices
    pub fn einrichten(&mut self, daten: Arc<crate::geraete::Daten>) {
        if self.werkbank.is_some() {
            return;
        }
        let mut b = Werkbank::neu(daten);
        // the letter on the counter (there when a customer left one)
        let w = &self.orte.werkstatt;
        let mitte = w.welt(Vec3::new(2.1, 1.4, -2.48));
        let mut u = Usable::boxed(Vec3::ZERO, Vec3::new(0.36, 0.3, 0.3), "Den Zettel lesen", "theke").with_reach(REICHWEITE);
        u.enabled = false;
        b.e_theke = Some(self.dinge.spawn_with((Pose::new(Transform::new(mitte, w.drehung())), u)));
        self.werkbank = Some(b);
    }

    /// the player sits at the bench
    pub fn am_werk(&self) -> bool {
        self.werkbank.as_ref().is_some_and(|b| b.an)
    }

    /// (3b) the bench's tick: the hands, the customers; its messages come after the game's own (7b)
    fn werkbank_tick(&mut self, e: &Eingabe) {
        let Some(mut b) = self.werkbank.take() else { return };
        b.tick(&e.bank, &mut self.story, &mut self.ereignisse);
        // (customers come while nobody talks; the shop's bell is heard in the workshop and in front of its door)
        if self.gespraech.is_none() {
            let h = self.orte.werkstatt.haus(self.figur.position);
            let r = &self.orte.werkstatt.raum;
            let nah = self.modus == Modus::ZuFuss && h.x > r[0] - 4.0 && h.x < r[3] + 4.0 && h.z > r[2] && h.z < 6.0;
            b.laden_tick(self.takt, nah, &mut self.story, &mut self.ereignisse);
        }
        if let Some(mut u) = b.e_theke.and_then(|e| self.dinge.get_mut::<Usable>(e)) {
            u.enabled = b.laden == Laden::Theke;
        }
        self.werkbank = Some(b);
    }

    /// the camera's field of view (radians) when the window's own is `feld`: the bench has another
    pub fn blickfeld(&self, feld: f64) -> f64 {
        // (a drone's camera)
        if let Some(g) = self.gesteuerte() {
            return feld / g.zoom;
        }
        // ((military wave 3) through the field glasses; where they are up there is no other sight)
        let feld = feld / self.glas.vergroesserung();
        if let Some(p) = self.panzer().filter(|_| self.modus == Modus::ImPanzer) {
            return p.blickfeld(feld);
        }
        // (wave 5, the story) a cutscene's own
        if let Some(f) = self.film_feld() {
            return f;
        }
        // ((military wave 2) through a weapon's sight)
        if self.bewaffnet() {
            return self.blickfeld_zielen(feld);
        }
        self.werkbank.as_ref().map_or(feld, |b| b.ansicht(&self.orte, self.ansicht_raum(), feld).1)
    }

    /// (wave 5) what sounds as long as it is there
    pub fn dauerlaute(&self, out: &mut Vec<Dauerlaut>) {
        if let Some(l) = &self.leben {
            l.dauerlaute(out);
        }
        if let Some(k) = &self.kapitel {
            k.dauerlaute(out);
        }
        // (Munster) the small drones: electric ones hum high and low, the larger ones have a small engine
        for g in self.drohnen.geraete.iter().filter(|g| g.dreht > 0.05) {
            let last = 0.45 + 0.55 * clamp(g.schnell() / g.art().tempo[2], 0.0, 1.0);
            out.push(Dauerlaut { id: 12 << 32 | u64::from(g.nr), art: crate::umfeld::DauerArt::Drohne { dreht: g.dreht, last, gross: clamp(g.art().laut / 450.0, 0.2, 2.0) }, ort: g.ort, tempo: g.v });
        }
        for p in self.gefecht.iter().flat_map(|g| &g.panzer).filter(|p| p.drehzahl > 100.0) {
            if let (Some(f), Some(b)) = (&p.flug, &p.bau.luft) {
                let v = self.sim.velocity(p.koerper).map_or(Vec3::ZERO, |v| v.0);
                if let Some(j) = &f.jet {
                    let ort = p.lage(&self.sim).transform_point(Vec3::new(0.0, 2.0, -6.0));
                    let schub = 0.5 * (j.gas[0] + j.gas[1]);
                    out.push(Dauerlaut { id: 9 << 32 | p.nr as u64, art: crate::umfeld::DauerArt::Strahl { dreht: f.dreht, schub, nb: 0.5 * (j.nb[0] + j.nb[1]) }, ort, tempo: v });
                    continue;
                }
                let ort = p.lage(&self.sim).transform_point(b.rotor);
                out.push(Dauerlaut { id: 9 << 32 | p.nr as u64, art: crate::umfeld::DauerArt::Rotor { dreht: f.dreht, last: p.gas, doppelt: b.rotor_2.is_some() }, ort, tempo: v });
                continue;
            }
            let tempo = p.ketten[0].tempo.abs().max(p.ketten[1].tempo.abs());
            let v = self.sim.velocity(p.koerper).map_or(Vec3::ZERO, |v| v.0);
            if let Some(a) = p.bau.art.wagen().filter(|_| crate::gefahren::rollt(p)) {
                let m = a.mass();
                let ort = p.lage(&self.sim).transform_point(Vec3::new(0.0, 0.7, m.halb[2] * (0.5 * (m.motor[1] + m.motor[2]))));
                out.push(Dauerlaut { id: 9 << 32 | p.nr as u64, art: crate::umfeld::DauerArt::Auto { drehzahl: p.drehzahl, gas: p.gas, tempo, schwer: clamp((m.masse - 900.0) / 9_000.0, 0.0, 1.0) }, ort, tempo: v });
                continue;
            }
            out.push(Dauerlaut { id: 9 << 32 | p.nr as u64, art: crate::umfeld::DauerArt::Panzer { drehzahl: p.drehzahl, gas: p.gas, tempo }, ort: p.lage(&self.sim).transform_point(Vec3::new(0.0, 1.2, -2.0)), tempo: v });
        }
    }

    /// (4b) the town's life: it sees the figure, the uncle's car and its own parts as the last tick left them
    fn leben_tick(&mut self) {
        let Some(mut l) = self.leben.take() else { return };
        let (fokus, lage) = (self.fokus(), self.auto_lage());
        let figur = (self.modus == Modus::ZuFuss).then_some(self.figur.position);
        let mut hs = core::mem::take(&mut self.hindernisse);
        hs.clear();
        if let Some(p) = figur {
            hs.push(Hindernis { art: Hinderart::Figur, nr: 0, ort: p, gier: self.gier, halb: [0.28, 0.28], tempo: self.figur.velocity });
        }
        let tempo = self.sim.velocity(self.wagen.koerper).map_or(Vec3::ZERO, |v| v.0);
        let boden = Vec3::new(lage.pos.x, lage.pos.y - AUTO_HOCH, lage.pos.z);
        // (the parked one to the millimetre: after a load it settles anew, some thousandths of a millimetre beside where it stood, and
        // whoever walks round it would go another way than without the save)
        let steht = tempo.length() < 0.05;
        let grob = |v: f64| if steht { (v * 1024.0) as i64 as f64 / 1024.0 } else { v };
        let ort = Vec3::new(grob(boden.x), grob(boden.y), grob(boden.z));
        hs.push(Hindernis { art: Hinderart::Wagen, nr: 0, ort, gier: grob(gier_von_iso(&lage)), halb: [AUTO_HALB.x, AUTO_HALB.z], tempo: if steht { Vec3::ZERO } else { tempo } });
        // (Munster) the tanks: people and traffic keep off them as off the car
        for p in self.gefecht.iter().flat_map(|g| &g.panzer) {
            let l = p.lage(&self.sim);
            let v = self.sim.velocity(p.koerper).map_or(Vec3::ZERO, |v| v.0);
            let v = if v.length() < 0.05 { Vec3::ZERO } else { v };
            hs.push(Hindernis { art: Hinderart::Wagen, nr: 1 + p.nr as u32, ort: l.pos, gier: gier_von_iso(&l) + core::f64::consts::PI, halb: [p.bau.halb.x + 0.1, p.bau.halb.z + 0.2], tempo: v });
        }
        self.kapitel_hindernisse(&mut hs);
        if let Some(f) = &self.fahrten {
            f.hindernisse(&mut hs);
        }
        hs.extend_from_slice(&l.sammlung.hindernisse);
        let absichten = core::mem::take(&mut l.sammlung.absichten);
        let u = Umfeld { takt: self.takt, fokus, figur, hindernisse: &hs, absichten: &absichten };
        l.tick(&u, &mut Hand { sim: &mut self.sim, dinge: &mut self.dinge, laute: &mut self.laute });
        self.hindernisse = hs;
        self.leben = Some(l);
    }

    /// (wave 5) a save's parts of the town's life laid over it (speicher.rs)
    pub(crate) fn leben_uebernehmen(&mut self, g: crate::leben::Gelesen) {
        if let Some(l) = self.leben.as_mut() {
            l.uebernehmen(g, &mut Hand { sim: &mut self.sim, dinge: &mut self.dinge, laute: &mut self.laute });
        }
        self.laute.clear();
    }

    /// the figure's feet
    pub fn ort(&self) -> Vec3 {
        self.figur.position
    }

    /// the figure's horizontal speed
    pub fn tempo(&self) -> f64 {
        let v = self.figur.velocity;
        sqrt(v.x * v.x + v.z * v.z)
    }

    /// the chassis' placement
    pub fn auto_lage(&self) -> Iso {
        self.sim.iso(self.wagen.koerper).unwrap_or(Iso::IDENTITY)
    }

    /// the car's speed along its forward (m/s)
    pub fn auto_tempo(&self) -> f64 {
        self.sim.vehicle(self.wagen.fahrzeug).map_or(0.0, |v| v.speed())
    }

    /// where the camera looks from (after the pull in front of walls; at the bench, or on the way there, from over it)
    pub fn ansicht(&self) -> View {
        // (wave 5, the story) a cutscene's camera
        if let Some(v) = self.film_ansicht() {
            return v;
        }
        let raum = self.ansicht_raum();
        self.werkbank.as_ref().map_or(raum, |b| b.ansicht(&self.orte, raum, 1.0).0)
    }

    fn ansicht_raum(&self) -> View {
        // (the model list) what a drone's camera sees (drohnenflug.rs)
        if let Some(v) = self.drohnen_ansicht() {
            return v;
        }
        // (Munster) the eye of the tank's driver or gunner
        if let Some(v) = self.panzer().filter(|_| self.modus == Modus::ImPanzer).and_then(|p| p.ansicht(&self.sim)) {
            return self.fernglas_blick(v);
        }
        // ((military wave 2) the weapon in the hands throws the view up with each shot, and through the sight it sways)
        let v = self.blick_versatz();
        let (forward, _, up) = game::camera::basis(self.kamera.yaw - v[0], self.kamera.pitch + v[1]);
        self.fernglas_blick(View { eye: self.kamera.target - forward * self.kamera_abstand, forward, up })
    }

    /// where the game's focus is (the cells load around it): the figure, or the car while driving
    pub fn fokus(&self) -> Vec3 {
        if let Some(g) = self.gesteuerte() {
            return g.ort;
        }
        match self.modus {
            Modus::ZuFuss => self.figur.position,
            Modus::ImAuto => self.auto_lage().pos,
            Modus::ImPanzer => self.panzer().map_or(self.figur.position, |p| p.lage(&self.sim).pos),
        }
    }

    /// a message for the HUD
    pub fn melde(&mut self, text: &str, werte: Vec<String>) {
        self.meldung = Some(Meldung { text: String::from(text), werte, bis: self.takt + MELDUNG_TAKTE });
    }

    /// one tick
    pub fn tick(&mut self, e: &Eingabe) {
        let _ganz = messe(Uhr::Schritt);
        let zeit = messe(Uhr::Davor);
        self.ereignisse.clear();
        self.laute.clear();
        if self.meldung.as_ref().is_some_and(|m| m.bis <= self.takt) {
            self.meldung = None;
        }
        // (what has happened up to here: what the drones let off in this tick is new to the map's tick, karte_tick, as the shells are)
        let vorfall = self.gefecht.as_ref().and_then(|g| g.vorfaelle.last()).map_or(0, |v| v.nr);
        // (0, the region) the ground under all that moves
        self.umkehren();
        self.land_tick();
        // (1) a dialog
        if self.gespraech.is_some() {
            self.gespraech_tick(e);
        }
        // (1b, military wave 3) the field glasses take the keys that are theirs
        let drohne = self.drohnen_tick(e);
        let kiste = self.kisten_tick(&drohne);
        let glas = self.fernglas_tick(&kiste);
        let e = &glas;
        // (3b, wave 5) the bench: its hands, the customers; the figure stands while the player sits there
        self.werkbank_tick(e);
        // (1b, wave 5, the story) a cutscene has the figure and the camera
        let film = self.film_tick(e.bremse);
        let reden = film || self.gespraech.is_some() || self.werkbank.as_ref().is_some_and(|b| b.an || b.blende > 0.0);
        // (2) the camera (not in the Tiger's seats inside: there the mouse is theirs)
        if !reden && !self.platz().is_some_and(|p| p != Platz::Kommandant) {
            self.kamera.look(e.blick_x, e.blick_y);
            // ((military wave 2) on foot the wheel goes through the weapons)
            if e.zoom != 0.0 && !(self.modus == Modus::ZuFuss && self.schuetze.is_some()) {
                self.kamera.zoom(e.zoom);
            }
        }
        // (3) the figure or the car
        let leer = Eingabe::default();
        let e = if reden { &leer } else { e };
        match self.modus {
            _ if film => {}
            Modus::ZuFuss => self.gehen(e),
            Modus::ImAuto => self.fahren(e),
            Modus::ImPanzer => {}
        }
        // (3c, military wave 2) the weapons on foot; R with a weapon in the hands reloads it and puts nothing back
        self.schuetze_tick(e);
        let laedt = Eingabe { zuruecksetzen: false, ..*e };
        let e = if self.bewaffnet() { &laedt } else { e };
        // (4) the door
        let ziel = if self.tuer.offen { 1.0 } else { 0.0 };
        let schritt = DT / TUER_ZEIT;
        let auf = if self.tuer.auf < ziel { (self.tuer.auf + schritt).min(ziel) } else { (self.tuer.auf - schritt).max(ziel) };
        self.tuer.auf = auf;
        for k in 0..2 {
            let iso = fluegel_iso(&self.orte, k, auf);
            self.sim.move_kinematic(self.tuer.koerper[k], iso, DT);
        }
        // (4a, wave 5 part 2) the errands, the rides (fahrten.rs)
        self.fahrten_tick();
        // (wave 5 part 2) the castle's doors and its clock
        if let Some(h) = self.schloss.as_mut() {
            let flags = &self.story.state.flags;
            if h.tick(&mut self.sim, &|n| flags.contains(n)).tuer.is_some() {
                self.ereignisse.push(Ereignis::TuerAuf);
            }
        }
        // (4b) the town's life (before it, wave 5, the story: its people, its train)
        self.kapitel_tick();
        self.leben_tick();
        self.schicht_folgen();
        // (4c)
        drop(zeit);
        self.panzer_tick(e, vorfall);
        let zeit = messe(Uhr::Danach);
        self.fernglas_schauen();
        self.mast_schauen();
        self.drohnen_danach();
        self.kiste_zeigen();
        self.schiessbahn_tick();
        // (5) the physics; the steering wheel follows the vehicle's steering
        drop(zeit);
        let zeit = messe(Uhr::Physik);
        self.sim.step(DT);
        self.autos.nachher(&mut self.sim, self.gefecht.as_mut().map_or(&mut [], |g| &mut g.panzer[..]), &mut self.laute);
        drop(zeit);
        let zeit = messe(Uhr::Nachher);
        let lenkung = self.sim.vehicle(self.wagen.fahrzeug).map_or(0.0, |v| v.input().steer);
        let dreh = LENKRAD_TEMPO * DT;
        self.wagen.lenkrad += clamp(lenkung - self.wagen.lenkrad, -dreh, dreh);
        if let Some(g) = self.gefecht.as_mut() {
            let an = self.modus == Modus::ImPanzer;
            g.nach_schritt(&mut self.sim, &mut self.dinge, an);
            if let Some(p) = g.mein().filter(|_| an) {
                // (a save while it drives puts the figure beside it)
                let l = p.lage(&self.sim);
                self.figur.position = l.transform_point(Vec3::new(2.6, 0.1, 0.6));
                self.figur.velocity = Vec3::ZERO;
                self.gier = p.richtung(&self.sim);
            }
        }
        self.gefahren_nach();
        drop(zeit);
        let _zeit = messe(Uhr::Danach);
        self.kisten_folgen();
        // the car's usable follows it
        let lage = self.auto_lage();
        if let Some(mut p) = self.dinge.get_mut::<Pose>(self.e_auto) {
            p.now = Transform::new(lage.pos, lage.rot);
            p.prev = p.now;
        }
        // (6) use
        self.hinweis = None;
        self.kabine_hinweis();
        let prompt = if !self.tuer.aufgeschlossen { "Werkstatt aufschließen" } else if self.tuer.offen { "Tür schließen" } else { "Tür öffnen" };
        if let Some(mut u) = self.dinge.get_mut::<Usable>(self.e_tuer) {
            if u.prompt != prompt {
                u.prompt = String::from(prompt);
            }
        }
        if let Some(mut u) = self.dinge.get_mut::<Usable>(self.e_auto) {
            u.enabled = self.modus == Modus::ZuFuss;
        }
        if !reden {
            match self.modus {
                Modus::ZuFuss if self.in_schicht() => self.hinweis = self.schicht_hinweis(),
                // (a drone's camera is before his eyes)
                Modus::ZuFuss if self.drohnen.steuert.is_some() => {}
                Modus::ZuFuss if self.traegt() || self.drohnen.arbeit.is_some() => self.hinweis = self.kisten_hinweis().map(|(t, anker)| Hinweis { text: String::from(t), anker }),
                Modus::ZuFuss => {
                    let kopf = self.figur.position + Vec3::new(0.0, self.kopf(), 0.0);
                    let gaze = Gaze::third_person(self.ansicht(), kopf);
                    let ziel = pick(&self.dinge, &gaze, Some((self.sim.world(), &Filter::mask(EBENE_WELT | EBENE_TUER | EBENE_LEUTE | EBENE_AUTO | EBENE_PANZER))))
                        .map(|t| (String::from(t.prompt()), t.anchor, t.usable.action.clone()));
                    if let Some((text, anker, aktion)) = ziel {
                        if e.benutzen {
                            self.benutzen(&aktion);
                        } else {
                            self.hinweis = Some(Hinweis { text, anker });
                        }
                    } else {
                        if let Some(g) = self.gefecht.as_mut() {
                            // (a container's doors, a rack's straps)
                            self.hinweis = g.aufsatz_von_hand(&mut self.sim, self.figur.position, e.benutzen).map(|(text, anker)| Hinweis { text: String::from(text), anker });
                        }
                        // (the region) the doors of its buildings
                        if self.hinweis.is_none() {
                            self.hinweis = self.haustuer(e.benutzen);
                        }
                    }
                }
                Modus::ImPanzer => {
                    if e.hupe {
                        self.wagen_hupen();
                    }
                    if e.benutzen {
                        self.panzer_aussteigen();
                    }
                }
                Modus::ImAuto => {
                    if e.hupe {
                        self.ereignisse.push(Ereignis::Hupe);
                    }
                    if e.benutzen {
                        self.aussteigen();
                    } else {
                        self.hinweis = Some(Hinweis { text: String::from("Aussteigen"), anker: self.auto_lage().pos });
                    }
                }
            }
        }
        // (6b, the region) the barracks
        self.kasernen_tick();
        self.bahn_tick();
        // (7) the story
        self.story.update();
        self.geschichte();
        if let Some((t, w)) = self.werkbank.as_mut().and_then(|b| b.meldung.take()) {
            self.melde(&t, w);
        }
        // (8) the camera's pivot and its spring arm
        self.kamera_folgen(!reden && (e.umsehen || e.blick_x != 0.0 || e.blick_y != 0.0));
        self.takt += 1;
    }

    fn gehen(&mut self, e: &Eingabe) {
        if self.schirm.is_some() {
            return self.schirm_tick(e);
        }
        // (wave 5, part 2) at the tram's controls (schicht.rs)
        if self.in_schicht() {
            return self.schicht_fahren(e);
        }
        // (military wave 2) the training area's soldier crouches, lies and crawls (haltung.rs); the town walks as it did
        if self.karte.is_some() {
            return self.soldat_gehen(e);
        }
        let wish = game::camera::walk_dir(self.kamera.yaw, clamp(e.vor, -1.0, 1.0), clamp(e.seite, -1.0, 1.0));
        let input = CharacterInput { wish, run: e.laufen && !self.haende_voll(), jump: e.springen && self.luft == 0 && !self.haende_voll(), crouch: false };
        let filter = Filter::mask(panzer::IM_WEG);
        let (st, ev) = self.ctl.step(&self.figur, self.sim.world(), &filter, &input, DT);
        self.figur = st;
        self.luft = if st.grounded { 0 } else { self.luft + 1 };
        // (wave 5) what carried the figure turned it: the tram in a curve; its view turns with it
        if ev.turned != 0.0 {
            self.gier = wrap_angle(self.gier + ev.turned);
            self.kamera.yaw = wrap_angle(self.kamera.yaw + ev.turned);
        }
        // the body turns towards where it walks (not when it barely moves)
        let v = self.figur.velocity;
        if v.x * v.x + v.z * v.z > 0.04 {
            let ziel = atan2(-v.x, -v.z);
            let d = wrap_angle(ziel - self.gier);
            let max = DREHEN * DT;
            self.gier = wrap_angle(self.gier + clamp(d, -max, max));
        }
    }

    fn fahren(&mut self, e: &Eingabe) {
        let speed = self.auto_tempo();
        let rpm = self.sim.vehicle(self.wagen.fahrzeug).map_or(0.0, |v| v.rpm());
        // the front wheels follow the keys at a driver's pace, back faster than in, and no farther than the speed allows
        let ziel = clamp(-e.seite, -1.0, 1.0) * einschlag(speed);
        let jetzt = self.sim.vehicle(self.wagen.fahrzeug).map_or(0.0, |v| v.input().steer);
        let tempo = if ziel * jetzt < 0.0 || ziel.abs() < jetzt.abs() { ZURUECKLENKEN } else { EINLENKEN };
        let steer = jetzt + clamp(ziel - jetzt, -tempo * DT, tempo * DT);
        // (nobody drives off while somebody gets in or out)
        let steht = self.fahrten.as_ref().is_some_and(|f| !f.taxi.tuer_frei());
        let e = if steht { &Eingabe { bremse: true, ..Eingabe::default() } } else { e };
        let mut ein = VehicleInput { throttle: 0.0, brake: 0.0, steer, gear: self.wagen.gang, handbrake: if e.bremse { 1.0 } else { 0.0 } };
        if e.vor > 0.0 {
            if self.wagen.gang < 1 {
                if speed > -0.5 { self.wagen.gang = 1 } else { ein.brake = e.vor }
            }
            if self.wagen.gang >= 1 {
                ein.throttle = e.vor.min(1.0);
            }
        } else if e.vor < 0.0 {
            if self.wagen.gang >= 1 && speed > 0.5 {
                ein.brake = (-e.vor).min(1.0);
            } else {
                self.wagen.gang = -1;
                ein.throttle = (-e.vor).min(1.0);
            }
        } else if speed.abs() < 0.3 {
            // ((terrain wave) his foot is on the brake: a car that stands on a slope does not roll off by itself)
            ein.brake = 1.0;
        }
        // the automatic gearbox: up above 1700 rpm, down below 800
        if self.wagen.gang >= 1 {
            if rpm > 1700.0 && self.wagen.gang < 3 {
                self.wagen.gang += 1;
            } else if rpm < 800.0 && self.wagen.gang > 1 {
                self.wagen.gang -= 1;
            }
        }
        ein.gear = self.wagen.gang;
        self.sim.set_vehicle_input(self.wagen.fahrzeug, ein);
    }

    /// a press of "use" on an action
    pub fn benutzen(&mut self, aktion: &str) {
        if aktion == "tuer" {
            self.tuer_benutzen();
        } else if aktion == "auto" {
            self.einsteigen();
        } else if let Some(n) = aktion.strip_prefix("panzer:").and_then(|n| n.parse::<usize>().ok()) {
            // (a rear car has no seat for the player: he gets into the front one)
            let n = self.gefecht.as_ref().map_or(n, |g| g.vorderer(n));
            let sitz = self.sitz_in_der_kabine(n);
            if let Some(g) = self.gefecht.as_mut().filter(|g| n < g.panzer.len() && g.zugang(&self.sim, n)) {
                g.mein = n;
                self.panzer_einsteigen();
                if let Some(k) = sitz {
                    self.hinsetzen(k);
                }
            }
        } else if self.wagen_benutzen(aktion) {
        } else if let Some(name) = aktion.strip_prefix("rede:") {
            self.reden(name);
        } else if let Some(nr) = aktion.strip_prefix("drohne:").and_then(|n| n.parse::<u32>().ok()) {
            self.drohne_benutzen(nr);
        } else if aktion.starts_with("kiste") {
            self.kisten_benutzen(aktion);
        } else if let Some(was) = aktion.strip_prefix("schiessbahn:") {
            self.schiessbahn_benutzen(was);
        } else if let Some(was) = aktion.strip_prefix("fahrten:") {
            self.fahrten_benutzen(was);
        } else if let Some(m) = self.leben.as_mut().and_then(|l| l.benutzen(aktion, &mut self.story)) {
            if let Some(t) = m {
                self.melde(&t, Vec::new());
            }
        } else {
            self.regel(aktion);
        }
    }

    fn tuer_benutzen(&mut self) {
        if !self.tuer.aufgeschlossen {
            if self.story.state.inventory.count("schluessel") > 0 {
                self.tuer.aufgeschlossen = true;
                self.tuer.offen = true;
                self.ereignisse.push(Ereignis::Aufgeschlossen);
                self.ereignisse.push(Ereignis::TuerAuf);
                self.melde("Sie schließen die Werkstatt auf.", Vec::new());
            } else {
                self.melde("Abgeschlossen.", Vec::new());
            }
            return;
        }
        if self.tuer.offen {
            // not on someone standing in the leaves' way
            let h = self.orte.werkstatt.haus(self.figur.position);
            let f = &self.orte.werkstatt.flur;
            if h.x > f[0] - 0.3 && h.x < f[3] + 0.3 && h.z > -1.25 && h.z < 0.2 {
                self.melde("Die Tür lässt sich nicht schließen, solange jemand in ihr steht.", Vec::new());
                return;
            }
            self.tuer.offen = false;
            self.ereignisse.push(Ereignis::TuerZu);
        } else {
            self.tuer.offen = true;
            self.ereignisse.push(Ereignis::TuerAuf);
        }
    }

    fn einsteigen(&mut self) {
        self.modus = Modus::ImAuto;
        self.wagen.gang = 1;
        self.wagen.frei = 0;
        self.kamera.min_distance = 3.0;
        self.kamera.max_distance = 14.0;
        self.kamera.distance = kamera::ABSTAND_AUTO;
        self.kamera.pitch = kamera::NICK_AUTO;
        self.kamera.pitch_min = -1.1;
        self.kamera.pitch_max = 0.4;
        self.kamera_setzen();
        self.figur.velocity = Vec3::ZERO;
        self.ereignisse.push(Ereignis::Eingestiegen);
    }

    /// out of the car on the driver's side (right), else the other; not while it moves
    pub fn aussteigen(&mut self) -> bool {
        if self.auto_tempo().abs() > 1.0 {
            self.melde("Erst anhalten.", Vec::new());
            return false;
        }
        let l = self.auto_lage();
        let shape = self.ctl.capsule(false);
        for x in [1.35, -1.35] {
            let p = l.transform_point(Vec3::new(x, 0.0, -0.2));
            // the ground under that point
            let von = Vec3::new(p.x, p.y + 1.5, p.z);
            let Some((_, hit)) = self.sim.world().ray_cast(von, Vec3::new(0.0, -1.0, 0.0), 4.0, &Filter::mask(EBENE_WELT)) else { continue };
            let fuss = hit.point + Vec3::new(0.0, 0.01, 0.0);
            let st = CharacterState::new(fuss);
            let iso = self.ctl.capsule_iso(&st);
            let mut im = Vec::new();
            self.sim.world().overlap(&shape, &iso, &Filter::ALL, &mut im);
            if im.is_empty() {
                self.figur = st;
                self.gier = gier_von_iso(&l);
                self.modus = Modus::ZuFuss;
                self.sim.set_vehicle_input(self.wagen.fahrzeug, VehicleInput { throttle: 0.0, brake: 1.0, steer: 0.0, gear: 0, handbrake: 1.0 });
                self.kamera.min_distance = kamera::ARM_MIN;
                self.kamera.max_distance = kamera::ARM_MAX;
                self.kamera.distance = kamera::ARM;
                self.kamera.pitch = kamera::NICK;
                self.kamera.pitch_min = kamera::NICK_MIN;
                self.kamera.pitch_max = kamera::NICK_MAX;
                self.kamera.yaw = self.gier;
                self.kamera_setzen();
                self.ereignisse.push(Ereignis::Ausgestiegen);
                return true;
            }
        }
        self.melde("Hier kann man nicht aussteigen.", Vec::new());
        false
    }

    pub(crate) fn reden(&mut self, name: &str) {
        // (wave 5, the story) who says something else while the chapters run, and where he stands
        let k = self.kapitel_rede(name);
        let (gespraech, dort) = k.as_ref().map_or((name, None), |(d, o)| (d.as_str(), *o));
        let Some((i, _)) = self.inhalt.dialog(gespraech) else { return };
        self.gespraech = Some(Gespraech { dialog: i, laeufer: DialogRunner::new(), anzeige: Anzeige::Wahl(Vec::new()) });
        self.gespraech_weiter();
        // the figure stands, faces the one it talks to
        self.figur.velocity = Vec3::ZERO;
        if let Some(p) = self.leute.iter().find(|p| p.name == name) {
            let d = p.ort - self.figur.position;
            self.gier = atan2(-d.x, -d.z);
        } else if let Some(p) = dort {
            let d = p - self.figur.position;
            self.gier = atan2(-d.x, -d.z);
        }
    }

    /// (wave 5, the story) the obstacles the last tick gathered
    pub(crate) fn hindernisse_jetzt(&self) -> &[Hindernis] {
        &self.hindernisse
    }

    /// the runner to the next line or choice; the dialog ends at its end
    fn gespraech_weiter(&mut self) {
        let inhalt = self.inhalt.clone();
        let Some(g) = self.gespraech.as_mut() else { return };
        let d = &inhalt.dialoge[g.dialog].1;
        match g.laeufer.next(d, &mut self.story) {
            DialogStep::Line { speaker, name, text } => {
                g.anzeige = Anzeige::Zeile { sprecher: name.map_or_else(|| String::from(speaker), |n| n.text.clone()), text: text.text.clone() };
            }
            DialogStep::Choose(a) => {
                g.anzeige = Anzeige::Wahl(a.iter().map(|t| t.text.clone()).collect());
            }
            DialogStep::End | DialogStep::Stuck => {
                self.gespraech = None;
            }
        }
    }

    fn gespraech_tick(&mut self, e: &Eingabe) {
        let Some(g) = self.gespraech.as_ref() else { return };
        match &g.anzeige {
            Anzeige::Zeile { .. } => {
                if e.weiter || e.benutzen {
                    self.gespraech_weiter();
                }
            }
            Anzeige::Wahl(a) => {
                if let Some(n) = e.antwort {
                    if (n as usize) < a.len() {
                        let inhalt = self.inhalt.clone();
                        let g = self.gespraech.as_mut().unwrap_or_else(|| unreachable!());
                        let d = &inhalt.dialoge[g.dialog].1;
                        if g.laeufer.choose(d, &mut self.story, n as usize).is_ok() {
                            self.gespraech_weiter();
                        } else {
                            self.melde("Das geht nicht.", Vec::new());
                        }
                    }
                }
            }
        }
    }

    /// the first rule of benutzen.txt for this thing whose condition holds
    fn regel(&mut self, ding: &str) {
        // (wave 5) the new bench takes the old one's place: one sits down at it, the spare parts come with it
        if let Some(b) = self.werkbank.as_mut() {
            match ding {
                "werkbank" if self.fahrten.as_ref().is_some_and(|f| f.in_haenden().is_some()) => {
                    self.melde("Sie haben die Hände voll.", Vec::new());
                    return;
                }
                "werkbank" => {
                    self.figur.velocity = Vec3::ZERO;
                    if let Some(t) = b.hinsetzen(&self.story) {
                        self.melde(t, Vec::new());
                    }
                    return;
                }
                "theke" => {
                    self.ereignisse.push(Ereignis::Buch);
                    self.reden("theke");
                    return;
                }
                "schubladen" => {
                    self.ereignisse.push(Ereignis::Schublade);
                    self.melde("Schrauben, Federn, Räder und Zeiger, alles fein sortiert.", Vec::new());
                    return;
                }
                _ => {}
            }
        }
        match ding {
            "schubladen" => self.ereignisse.push(Ereignis::Schublade),
            "kassenbuch" => self.ereignisse.push(Ereignis::Buch),
            _ => {}
        }
        // (wave 5, the story) the cash book is there to leaf through
        if ding == "kassenbuch" && self.story.state.flags.contains("kapitel.an") && self.kapitel.is_some() {
            self.reden("kassenbuch");
            return;
        }
        let inhalt = self.inhalt.clone();
        for r in inhalt.regeln.iter().filter(|r| r.ding == ding) {
            if r.wenn.as_ref().is_some_and(|c| !c.eval(&self.story)) {
                continue;
            }
            if let Some(fx) = &r.tue {
                if self.story.apply(fx).is_err() {
                    self.melde("Das geht nicht.", Vec::new());
                    return;
                }
            }
            if let Some(t) = &r.sage {
                // {geld:ZÄHLER}: a counter as money
                let mut werte = Vec::new();
                let mut text = String::new();
                let mut rest = t.as_str();
                while let Some(a) = rest.find("{geld:") {
                    text.push_str(&rest[..a]);
                    let Some(b) = rest[a..].find('}') else { break };
                    let name = &rest[a + 6..a + b];
                    werte.push(format!("{} M", geld(self.story.state.counters.get(name).copied().unwrap_or(0))));
                    text.push_str("{}");
                    rest = &rest[a + b + 1..];
                }
                text.push_str(rest);
                self.melde(&text, werte);
            }
            return;
        }
    }

    /// the story's events as messages
    fn geschichte(&mut self) {
        let ev = self.story.take_events();
        for e in ev {
            // (wave 5, the story) a chapter's title instead of a message, a cutscene, the train
            if self.kapitel_ereignis(&e) {
                continue;
            }
            match e {
                StoryEvent::QuestStarted(q) => {
                    self.ereignisse.push(Ereignis::AuftragNeu);
                    let t = self.inhalt.auftraege.get(&q).map(|d| d.title.text.clone()).unwrap_or(q);
                    self.melde("Neuer Auftrag: {}", alloc::vec![t]);
                }
                StoryEvent::QuestDone(q) => {
                    self.ereignisse.push(Ereignis::AuftragFertig);
                    let t = self.inhalt.auftraege.get(&q).map(|d| d.title.text.clone()).unwrap_or(q);
                    self.melde("Auftrag erledigt: {}", alloc::vec![t]);
                }
                StoryEvent::Money { from, to } => {
                    self.ereignisse.push(Ereignis::Geld);
                    if to > from {
                        self.melde("Sie erhalten {}.", alloc::vec![format!("{} M", geld(to - from))]);
                    } else {
                        self.melde("Sie zahlen {}.", alloc::vec![format!("{} M", geld(from - to))]);
                    }
                }
                StoryEvent::Event(name) => self.fahrten_ereignis(&name),
                StoryEvent::Items { item, from, to } if to > from && self.meldung.is_none() => {
                    let t = self.inhalt.dinge.get(&item).map(|d| d.name.text.clone()).unwrap_or(item);
                    self.melde("Erhalten: {}", alloc::vec![t]);
                }
                _ => {}
            }
        }
    }

    /// the line of the quest that runs: its title and the text of its step (German keys)
    pub fn auftrag(&self) -> Option<(String, String)> {
        let j = self.story.journal();
        let e = j.iter().rev().find(|e| matches!(e.state, QuestState::Active(_)))?;
        Some((e.title.text.clone(), e.current.map_or_else(String::new, |s| s.text.clone())))
    }

    /// the money in the wallet
    pub fn geld(&self) -> i64 {
        self.story.state.wallet.balance
    }

    /// the items held: name (German key) and count
    pub fn inventar(&self) -> Vec<(String, u32)> {
        let mut out: Vec<(String, u32)> = Vec::new();
        for s in self.story.state.inventory.stacks() {
            let name = self.inhalt.dinge.get(&s.item).map(|d| d.name.text.clone()).unwrap_or_else(|| s.item.clone());
            match out.iter_mut().find(|(n, _)| *n == name) {
                Some(e) => e.1 += s.count,
                None => out.push((name, s.count)),
            }
        }
        out
    }

    /// the yaw of the car's camera target (for the window: the eye)
    pub fn sincos_gier(&self) -> (f64, f64) {
        sincos(self.gier)
    }
}

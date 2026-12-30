// app -- game 2's window: a ui.gpu_view over the whole window (szene.rs) with the HUD, the dialog and the menus over it
//
//   start menu    a new game, the saved game, quit; the controls in a line.  ((2026-12-15) nothing of the town is loaded here)
//   loading       after a click on either: the town around the figure is read and put on the GPU behind a screen with a bar;
//                 the game begins when all of it is there
//   playing       the game ticks at 60 Hz from the clock (game2_core); W A S D walk along the camera's ground direction, Shift
//                 runs, the mouse or the arrow keys turn the camera over the shoulder (game2_core's kamera.rs; S36: the
//                 pointer is the game's while it plays (ui.pointer_lock) and free in every menu, in a dialog, at the bench;
//                 Esc and the window losing the focus let it go and pause the game; a script's run only plays the lock, the
//                 system's pointer is never touched; where the platform cannot lock it the right button held turns the
//                 view), the wheel zooms, E uses (the hint
//                 at the bottom says what), Esc pauses; in the car W throttle, S brake and reverse, A D steer, Space the
//                 handbrake, H the bulb horn, E out.  A pad (ui.gamepads, the first one): the left stick walks or steers, the right stick
//                 turns the camera, A uses or goes on in a dialog, B the handbrake, the right trigger throttle and the
//                 left brake in the car, Y the horn, Start pauses
//   HUD           the money ("12,00 M"), what is in the pockets, the quest of the moment and its step, the hint, a message;
//                 in the car the speed and the gear
//   the bench     (wave 5) E at the workbench sits down at it when a device waits (game2_core's reparatur.rs): the pointer on
//                 a part chooses it, a click acts; A D or the arrows choose the next thing, E acts, 1 to 5 the tools, Q the
//                 drawers with the spare parts, F winds it up, W S and the right mouse button turn the device, Esc gets up; a pad: left and
//                 right (the cross or the left stick) choose, A acts, the shoulder buttons the tools, X the drawers, Y winds, the
//                 right stick turns, B gets up.  The tools and the drawers are buttons at the bottom too; a line at the chosen part
//                 says what it is and what one does with it
//   dialog        the line at the bottom with the speaker's name (E, Enter or Space goes on), the answers as buttons (the
//                 keys 1 to 9 as well)
//   pause         go on, save, load, the volumes (wave 5: all, the town around, the noises; kept in config://klang.ini), the
//                 start menu, quit
//   military      (military wave 1) the start menu's "Militär": the military home screen (militaer.rs: weapons, map, place), Starten
//                 loads the training area; there M (a pad: Back) opens the player's map (spielerkarte.rs), the pause menu goes back to
//                 the home screen
//
// The world: the baked one (welt.rs; python apps/game2/tools/welt.py) streamed around the figure or the car (the cells'
// collision into the game's Simulation as they come, the door's cell without its leaves); without it the replica of
// game2_core (boxes) with a note, so the window and its tests run anywhere.  Until the cells around the focus are in, the
// game does not tick ("Die Stadt wird geladen").  Saved games: data://spielstand.sav, a script's run mem:// (the person's
// own are never touched).  (Wave 5) The town's life (traffic, tram, people) runs where the whole town is baked; the sound is
// klang.rs's, silent in a script's run.
//
// Scripted commands (tests/*.uis: `cmd N`, only in a run with --script): 10 in front of the coachman, 11 in front of the
// workshop's door, 12 beside the car, 13 in the workshop at the bench (the door open), 14 morning / evening, 15
// (wave 5) the coachman's job taken on: his watch in the pocket.

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use game::cells::CellEvent;
use game2_core::gang::Gangwerk;
use game2_core::inhalt::Inhalt;
use game2_core::orte::Orte;
use game2_core::reparatur::{Anweisung, Bankeingabe, Wahl};
use game2_core::geraete::{self, Schaden, WERKZEUGE};
use game2_core::spiel::{Anzeige, Eingabe, Modus, Spiel, DT};
use game2_core::bauart::Art;
use game2_core::welt::{self, Zellkoerper};
use game2_core::{speicher, NAME};
use physics::Vec3;
use ui::*;

use crate::klang::{Gehoert, Klang, Rahmen};
use crate::szene::{Bild, LebenBild, Moment, Szene, Tageszeit, Wetter};
use crate::takt::Takt;
use crate::texte::{geld, meldung, t};
use crate::welt::Welt;

/// the pause menu's free camera (a module of this one: it works with the window's state)
#[path = "spectator.rs"]
pub(crate) mod spectator;

const ID_VIEW: u32 = 100;
const ID_NEU: u32 = 110;
const ID_LADEN: u32 = 111;
const ID_MUNSTER: u32 = 109;
/// (engine wave 1) the training area's time of day and weather
const ID_TAGESZEIT: u32 = 107;
/// (wave 5, the story) a new game without the arrival
const ID_MARKT: u32 = 106;
const ID_WETTER: u32 = 108;
const ID_ENDE: u32 = 112;
const ID_WEITER: u32 = 113;
const ID_SPEICHERN: u32 = 114;
const ID_LADEN2: u32 = 115;
const ID_MENU: u32 = 116;
const ID_ENDE2: u32 = 117;
const ID_BALKEN: u32 = 118;
// (wave 5, klang) the volumes' sliders
const ID_LAUT: u32 = 120;
const ID_MAUS: u32 = 124;
// (wave 5, klang) the bench: the tools, the drawers, getting up
const ID_BANK: u32 = 160;
const ID_ANTWORT: u32 = 130;
const ID_PANEL: u32 = 150;
const ID_ROLL: u32 = 151;
pub const TIMER_FRAME: u32 = 1;
pub const CMD_QUIT: u32 = 1;
pub const CMD_LINDNER: u32 = 10;
pub const CMD_TUER: u32 = 11;
pub const CMD_AUTO: u32 = 12;
pub const CMD_WERKBANK: u32 = 13;
pub const CMD_ZEIT: u32 = 14;
pub const CMD_AUFTRAG: u32 = 15;
/// (Munster) beside the first vehicle of that number (its place in arten.rs), 100 more: beside the last of that kind
pub const CMD_PANZER: u32 = 16;
/// (the story) before the person or thing of that number (zwischen::platz); a state of the story to look at (zwischen::zustand)
pub const CMD_KAPITEL: u32 = 17;
pub const CMD_GESCHICHTE: u32 = 18;
/// (wave 5, part 2) before the errands' board (0), before whoever has the goods (1) or gets them (2), before the tramway's man (3)
pub const CMD_FAHRT: u32 = 19;
/// (Munster) the jet, the player in it, as t_jet_bilder::stellen puts it
pub const CMD_JET: u32 = 20;
/// (Munster) the Pegasus (from 20 on the E-3A) and the player, as t_pegasus_bilder::stellen puts them
pub const CMD_PEGASUS: u32 = 71;
/// (military wave 2) on foot on the range's firing line before its target of that number (munster.rs scheiben; 5 m beside it: the lane's sign
/// stands before it), the eye on it; the main weapon is the one of that number (handwaffen.rs DATEIEN), full, in no hand yet
pub const CMD_BAHN: u32 = 24;
pub const CMD_WAFFE: u32 = 25;
/// (military wave 2) the helicopter of that number (its place in arten.rs) flies a line across the range and back (Spiel::zielflug), 300 m down
/// it, 50 m high, 450 m to each side, at 10 m/s: slowly, so that the eye, put on where it will be in 2.5 s, holds it in the Stinger's seeker long
/// enough without a mouse; the vehicle of that number 100 m before the player down the range, its side to him, the eye on its turret
pub const CMD_ZIELFLUG: u32 = 26;
pub const CMD_ZIEL: u32 = 27;
/// (loads by parachute) t_abwurf_bilder::stellen: a transport in the air with vehicles in it, the player in the one that came down
pub const CMD_ABWURF: u32 = 28;
/// (Munster) the vehicle the player sits in, with what its forks carry, so many metres behind the C-5's ramp, looking into its hold
pub const CMD_HECK: u32 = 32;
/// (Munster) the vehicle the player sits in whole, hurt, hit, on fire, lost: what the display shows of it, as t_hud::stellen puts it
pub const CMD_ANZEIGE: u32 = 33;
/// (Munster) the scout car Fennek and the player, as t_mast_bilder::stellen puts them
pub const CMD_FENNEK: u32 = 34;
/// (Munster) the player at the containers' yard, as t_containerplatz::stellen puts him
pub const CMD_CONTAINER: u32 = 37;
/// (Munster) on foot at an ambulance or the two-axle lorry, as sanplatz::stellen puts the player (0 to 3: beside it, 10 more: at its rear)
pub const CMD_SANITAET: u32 = 36;
/// (military round 3) on foot at that lane of the infantry's range (8: the launchers'), looking down it; the eye put on its nearest target up at
/// that distance (Spiel::ziel_auf); the time of day of that number (Tageszeit::ALLE); the exercise at that lane begun or ended
pub const CMD_SCHIESSBAHN: u32 = 95;
pub const CMD_SCHEIBE: u32 = 96;
pub const CMD_TAGESZEIT: u32 = 97;
/// (Munster) for a drone's box: before the shelf, on the yard, behind a lorry (t_drohnen_bilder.rs)
pub const CMD_KISTE: u32 = 140;
pub const CMD_UEBUNG: u32 = 98;
/// (military round 3) t_raeumen_bilder::stellen: a tank that clears mines on its lane, the player in it
pub const CMD_RAEUMEN: u32 = 90;
/// (water) t_schwimmbruecke_bilder::stellen: the player at the ramp, beside another link, before the bridge, on the ferry
pub const CMD_SCHWIMMBRUECKE: u32 = 89;
/// (Munster, water) t_schwimmen_bilder::stellen: a vehicle that swims at the river, the player in it
pub const CMD_SCHWIMMEN: u32 = 92;
/// (Munster, water) t_fluss_bilder::stellen: a tank at the ford or at a ramp into the river, the player at its bank
pub const CMD_FLUSS: u32 = 62;
/// (the region) the player at a town's barracks (t_land_boden.rs `stellen`)
pub const CMD_KASERNE: u32 = 110;

static CMDS: [Command; 1] = [Command::new(CMD_QUIT, "&Beenden", 0, MOD_CTRL, b'Q' as u32, 0)];

const DESC: AppDesc = AppDesc { title: NAME, flags: AF_RESIZABLE | AF_GPU_3D | AF_DARK, w: 1280, h: 720, min_w: 640, min_h: 400, cmds: &CMDS, ..AppDesc::NONE };

/// the camera's turn with the arrow keys (rad/s) and the mouse (rad per pixel)
const DREH_TASTEN: f64 = 1.8;
const DREH_MAUS: f64 = 0.005;
/// (S36) the caught mouse: rad per count of its own (800 counts an inch: 100 degrees), times the player's setting in percent
pub(crate) const DREH_ZAEHLER: f64 = 0.0022;
/// the pad: the right stick's turn at full deflection (rad/s; the deflection squared, so small moves aim finely), the
/// sticks' dead zone
const DREH_PAD: f64 = 2.8;
const PAD_TOT: f64 = 0.18;

/// a stick's axis without its dead zone, scaled back to -1 ..= 1
fn stick(v: f32) -> f64 {
    let v = v as f64;
    if v.abs() <= PAD_TOT {
        0.0
    } else {
        v.signum() * ((v.abs() - PAD_TOT) / (1.0 - PAD_TOT)).min(1.0)
    }
}

/// what the first pad does this frame: its sticks (dead zone off) and triggers, the buttons held and pressed
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct PadEingabe {
    links: (f64, f64),
    rechts: (f64, f64),
    gas: f64,
    bremse: f64,
    handbremse: bool,
    benutzen: bool,
    springen: bool,
    pause: bool,
    hupe: bool,
    /// (military wave 1) the cross (right - left, down - up), Back
    kreuz: (i8, i8),
    zurueck: bool,
    /// (Munster) the Tiger's gun, its machine gun held, the sight
    feuer: bool,
    mg: bool,
    zoom: i8,
    /// (a transport's loads) the right shoulder held
    haelt: bool,
    /// (the bench) the next thing or the one before, the next tool or the one before, the drawers, getting up
    weiter: i8,
    werkzeug: i8,
    schublade: bool,
    auf: bool,
    aufziehen: bool,
    /// ((military wave 2, the soldier on foot) the right stick pressed: kneel or stand up); (Munster) in a vehicle it is X, smoke or flares;
    /// the left one pressed is T: the gear, the doors, the ramp
    knien: bool,
    tuer: bool,
    /// Y held: an engineers' tank's clearing line
    schnur: bool,
    /// the cross held to the left (1) or the right: a crane's load turns
    quer: i8,
}

impl PadEingabe {
    /// something on it is pressed or pushed
    fn beruehrt(&self) -> bool {
        *self != PadEingabe::default()
    }
}

fn pad_lesen(pads: &[ui::Gamepad]) -> PadEingabe {
    let Some(p) = pads.iter().find(|p| p.connected && p.mapped) else { return PadEingabe::default() };
    let held = |b: usize| p.pressed & (1 << b) != 0;
    let down = |b: usize| p.down & (1 << b) != 0;
    PadEingabe {
        links: (stick(p.axes[plat::PAD_LX]), stick(p.axes[plat::PAD_LY])),
        rechts: (stick(p.axes[plat::PAD_RX]), stick(p.axes[plat::PAD_RY])),
        gas: p.buttons[plat::PAD_RT] as f64,
        bremse: p.buttons[plat::PAD_LT] as f64,
        handbremse: held(plat::PAD_B),
        benutzen: down(plat::PAD_A),
        springen: down(plat::PAD_B),
        pause: down(plat::PAD_START),
        hupe: down(plat::PAD_Y),
        kreuz: (down(plat::PAD_RIGHT) as i8 - down(plat::PAD_LEFT) as i8, down(plat::PAD_DOWN) as i8 - down(plat::PAD_UP) as i8),
        zurueck: down(plat::PAD_BACK),
        feuer: down(plat::PAD_RB),
        haelt: held(plat::PAD_RB),
        mg: held(plat::PAD_LB),
        zoom: down(plat::PAD_UP) as i8 - down(plat::PAD_DOWN) as i8,
        weiter: down(plat::PAD_RIGHT) as i8 + down(plat::PAD_DOWN) as i8 - down(plat::PAD_LEFT) as i8 - down(plat::PAD_UP) as i8,
        werkzeug: down(plat::PAD_RB) as i8 - down(plat::PAD_LB) as i8,
        schublade: down(plat::PAD_X),
        auf: down(plat::PAD_B),
        aufziehen: down(plat::PAD_Y),
        knien: down(plat::PAD_RS),
        tuer: down(plat::PAD_LS),
        schnur: held(plat::PAD_Y),
        quer: held(plat::PAD_LEFT) as i8 - held(plat::PAD_RIGHT) as i8,
    }
}

/// what Shift and Ctrl held do on foot -> (run, crouch): in the town Shift runs; on the training area (`heide`) it runs too and Ctrl
/// crouches (both: he crouches, haltung.rs)
pub(crate) fn lauf_tasten(heide: bool, umschalt: bool, strg: bool) -> (bool, bool) {
    (umschalt, heide && strg)
}

/// whether a key is the one to lie down with, the key that says Z: where it sits (`code`, plat::KC_*) and the character the keyboard's
/// layout gives it (`ch`, 0 where the platform does not tell). The game's keys go by their place; a German keyboard has its Z at the
/// US layout's Y and the Y at its Z, there the two change places. Every other layout stays with the place: a French one has its Z on
/// the key to walk forward
pub(crate) fn liege_taste(code: u32, ch: u32) -> bool {
    let zeichen = char::from_u32(ch).map_or('\0', |c| c.to_ascii_lowercase());
    code == plat::KC_Y && zeichen == 'z' || code == plat::KC_Z && zeichen != 'y'
}

/// (Munster) the pad's left stick pressed: the field glasses -> false: T, on foot at a door, a ramp or side boards, in every seat but the observer's
pub(crate) fn pad_glas(s: &Spiel) -> bool {
    let ort = s.figur.position;
    let tuer = || s.gefecht.as_ref().is_some_and(|g| g.an_der_tuer(&s.sim, ort).or_else(|| g.am_heck(&s.sim, ort)).or_else(|| g.neben_dem_tieflader(&s.sim, ort)).or_else(|| g.am_anhaenger(&s.sim, ort)).or_else(|| g.am_sanitaetswagen(&s.sim, ort)).is_some());
    s.platz() == Some(game2_core::panzer::Platz::Beobachter) || s.modus == Modus::ZuFuss && !tuer()
}

/// (military wave 2) the pad's stances on foot: the right stick pressed (`stick`), the cross down pressed (`runter`), whether he lies and
/// whether the pad kneels now -> (the pad kneels, Z's press: lie down or get up).  The stick kneels and stands up; lying it gets him up onto
/// the knee; the cross lies down and gets up, standing
pub(crate) fn pad_stand(stick: bool, runter: bool, liegt: bool, knien: bool) -> (bool, bool) {
    let mut out = (knien, false);
    if stick {
        out = (liegt || !knien, liegt);
    }
    if runter {
        out = (false, true);
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Zustand {
    Start,
    /// (military wave 1) the military home screen
    Militaer,
    Laden,
    Spielen,
    Pause,
    /// the free camera (spectator.rs): the game stands
    Zuschauen,
}

/// what the loading screen begins once it is on the screen
enum Beginn {
    Neu,
    /// (wave 5, the story) the same, begun at the market's stop: who has seen the arrival
    Markt,
    /// (Munster) the training area in the heath
    Munster,
    /// a saved game's bytes
    Stand(Vec<u8>),
}

/// the training area's ground, its rows worked out on every core
pub fn munster_gelaende() -> Arc<game2_core::munster::Gelaende> {
    // (`--landstrich [SEED]`: with the region round it)
    let land = crate::flag("--landstrich").then(|| landstrich(crate::arg("--landstrich").and_then(|s| s.parse().ok()).unwrap_or(SAMEN)));
    munster_gelaende_in(land)
}

/// the region's seed unless another is asked for
pub const SAMEN: u64 = 1912;

/// (the region, `--landstrich SEED`) made once, kept as long as the program runs
pub fn landstrich(seed: u64) -> game2_core::flugplatz::Land {
    landstrich_mit(seed, &|_, _| {})
}

static LAND: rt::sync::SpinLock<Option<(u64, game2_core::flugplatz::Land)>> = rt::sync::SpinLock::new(None);

/// the region of that seed where it is made already
fn landstrich_da(seed: u64) -> Option<game2_core::flugplatz::Land> {
    (*LAND.lock()).filter(|l| l.0 == seed).map(|l| l.1)
}

/// all cores for work on the region
/// so much longer than other messages the one stays that a battle for a town begins with (ticks)
const HINWEIS: u64 = 10 * game2_core::spiel::TAKTE as u64;

pub fn mit_werk<R>(melde: &dyn Fn(f32, &str), f: impl FnOnce(&landstrich::Werk) -> R) -> R {
    f(&landstrich::Werk { uhr: &|| plat::time_us() as u64, melde, viele: &|n, f| { let _ = plat::parallel_for(n, &|i, _| f(i)); }, kisten: &|k| { let k: Vec<rt::sync::SpinLock<Option<Box<dyn FnOnce() + Send + '_>>>> = k.into_iter().map(|f| rt::sync::SpinLock::new(Some(f))).collect(); let _ = plat::parallel_for(k.len(), &|i, _| { let f = k[i].lock().take(); if let Some(f) = f { f() } }); } })
}

/// `melde`: how far it is (0 .. 1), what it does
fn landstrich_mit(seed: u64, melde: &dyn Fn(f32, &str)) -> game2_core::flugplatz::Land {
    if let Some(l) = landstrich_da(seed) {
        return l;
    }
    // (made before: from the disk.  Only what a player loads is kept there, no test's)
    let lager = LANDLAGER.load(core::sync::atomic::Ordering::Relaxed);
    let zone = landstrich::Zone::Mitteleuropa;
    let da = if lager { mit_werk(melde, |werk| crate::land_lager::holen(seed, zone, werk)) } else { None };
    let neu = da.is_none();
    let datei = crate::arg("--landdatei");
    let l = da.unwrap_or_else(|| mit_werk(melde, |werk| match &datei {
        Some(p) => crate::land_lager::datei_oder(p, seed, zone, werk),
        None => landstrich::Landstrich::neu(seed, zone, werk),
    }));
    let mut t = String::from("  Landstrich: ");
    for (was, us) in &l.zeiten {
        t.push_str(&format!("{was} {:.1} s, ", *us as f64 / 1e6));
    }
    crate::out(&format!("{t}Samen {seed}\n"));
    let mut l = Box::new(l);
    let uhr = plat::time_us();
    mit_werk(&|_, _| {}, |werk| game2_core::land_boden::lagen(&mut l, werk));
    crate::out(&format!("  wie die Häuser stehen: {:.2} s\n", (plat::time_us() - uhr) as f64 / 1e6));
    let l = game2_core::flugplatz::Land(Box::leak(l));
    *LAND.lock() = Some((seed, l));
    if lager && neu {
        // (while the game goes on)
        let _ = plat::thread_spawn(2 << 20, Box::new(move || mit_werk(&|_, _| {}, |werk| crate::land_lager::ablegen(l.0, werk))));
    }
    l
}

/// are regions kept on the disk (land_lager.rs): in a game somebody plays, not in a script's, a test's
static LANDLAGER: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// (the region) M shows the land instead of the training area: where the player is outside its square or flies high
fn landkarte_soll(s: &Spiel) -> bool {
    let Some(k) = s.karte.as_ref().filter(|k| k.gelaende.land.is_some()) else { return false };
    let o = s.fokus();
    o.x.abs().max(o.z.abs()) > game2_core::munster::HALB || o.y - k.gelaende.hoehe(o.x, o.z) > 150.0
}

/// a region that is being made in the background: how far (in thousandths), what is being made, the land and its map once they are there
#[derive(Clone)]
struct Landbau {
    seed: u64,
    weit: Arc<core::sync::atomic::AtomicU32>,
    was: Arc<rt::sync::SpinLock<String>>,
    fertig: Arc<rt::sync::SpinLock<Option<(game2_core::flugplatz::Land, crate::landkarte::Blatt)>>>,
}

/// what the war did to a region before the game: worked out once, kept on the disk beside the region a player loads
fn vorher(l: game2_core::flugplatz::Land, korb: &Arc<game2_core::land_boden::Korb>) -> Arc<game2_core::land_boden::Vorher> {
    static DA: rt::sync::SpinLock<Option<(game2_core::flugplatz::Land, Arc<game2_core::land_boden::Vorher>)>> = rt::sync::SpinLock::new(None);
    if let Some(v) = (*DA.lock()).as_ref().filter(|v| v.0 == l).map(|v| v.1.clone()) {
        return v;
    }
    let uhr = plat::time_us();
    let lager = LANDLAGER.load(core::sync::atomic::Ordering::Relaxed);
    let v = if let Some(z) = lager.then(|| crate::land_lager::vorher_holen(l.0.seed)).flatten() {
        Arc::new(game2_core::land_boden::Vorher::aus(l, korb, z))
    } else {
        let v = Arc::new(mit_werk(&|_, _| {}, |werk| game2_core::land_boden::Vorher::neu(l, korb, werk)));
        if lager {
            let z = v.zerstoerung.clone();
            let _ = plat::thread_spawn(2 << 20, Box::new(move || crate::land_lager::vorher_ablegen(l.0.seed, z)));
        }
        v
    };
    crate::out(&format!("  was der Krieg traf: {} Häuser, {:.2} s\n", v.zerstoerung.haeuser().count(), (plat::time_us() - uhr) as f64 / 1e6));
    *DA.lock() = Some((l, v.clone()));
    v
}

pub fn munster_gelaende_in(land: Option<game2_core::flugplatz::Land>) -> Arc<game2_core::munster::Gelaende> {
    use game2_core::munster::{Gelaende, Vorarbeit, N};
    let fertig = |mut g: Gelaende| {
        g.mit_land(land);
        g.vorher = land.zip(g.land_korb.as_ref()).map(|(l, k)| vorher(l, k));
        Arc::new(g)
    };
    let v = Vorarbeit::mit(land.is_some());
    let da = rt::sync::SpinLock::new(Vec::with_capacity(N));
    let ganz = plat::parallel_for(N, &|k, _| {
        let r = v.reihe(k);
        da.lock().push((k, r));
    });
    let mut reihen = core::mem::take(&mut *da.lock());
    if ganz.is_ok() && reihen.len() == N {
        reihen.sort_unstable_by_key(|x| x.0);
        fertig(Gelaende::aus(v, reihen.into_iter().map(|x| x.1).collect()))
    } else {
        fertig(Gelaende::neu())
    }
}

/// what stands in the two rows on the park's concrete: what drives by itself
fn auf_dem_hof(a: Art) -> bool {
    !a.gezogen() && !matches!(a, Art::Stapler | Art::Fennek) && a.jet().is_none() && !a.fliegt() && !crate::raeumplatz::nur_dort(a) && !crate::schwimmplatz::nur_dort(a) && !crate::kranplatz::nur_dort(a) && !a.brueckenglied() && !crate::containerplatz::nur_dort(a) && !crate::bergeplatz::nur_dort(a) && !crate::sanplatz::nur_dort(a) && !a.slt() && !a.zivil()
}

/// the k-th of n places on the park: two rows, always as wide as they were for ten vehicles forty metres apart. More vehicles stand closer
/// together, the park does not grow (the user, 2026-12-22)
pub fn stellplatz(k: usize, n: usize) -> [f64; 2] {
    use game2_core::munster::HOF;
    let je = n.div_ceil(2).max(2);
    let (x0, x1) = (HOF[0] + 30.0, HOF[2] - 30.0);
    [x0 + (x1 - x0) * (k % je) as f64 / (je - 1) as f64, 766.0 + 50.0 * (k / je) as f64]
}

pub fn munster_hinstellen(s: &mut Spiel, hat: impl Fn(Art) -> bool) {
    use game2_core::munster::{HOF, LAGER_Y, PADS};
    if s.gefecht.is_some() {
        return;
    }
    use crate::militaer::ROT;
    let y = LAGER_Y + 0.02;
    let (mut am_boden, mut luft, mut blau, mut rot) = (0usize, 0usize, 0usize, 0usize);
    let frei = |s: &Spiel, x: f64, z: f64| s.karte.as_ref().map_or([x, z], |m| m.gelaende.freier_platz(x, z));
    let hoch = |s: &Spiel, x: f64, z: f64| s.karte.as_ref().map_or(y, |m| m.gelaende.hoehe(x, z) + 0.05);
    let mut mehr: Vec<(Art, usize)> = Vec::new();
    let boden = Art::ALLE.into_iter().filter(|a| hat(*a) && auf_dem_hof(*a)).count();
    let nord = |n: usize, fliegt: bool| (-470.0 + 64.0 * n as f64, if fliegt { -1060.0 } else { -960.0 }, core::f64::consts::PI);
    for art in Art::ALLE.into_iter().filter(|a| hat(*a) && !a.aus_der_liste() && !a.slt() && !matches!(a, Art::Feldhaubitze | Art::Versorgungsanhaenger | Art::C160 | Art::Pegasus | Art::E3A | Art::Fennek)) {
        // Each aircraft waits in front of its hangar, also while the others fight.
        if art.jet().is_some() {
            // (the largest has an apron of its own)
            let [x, z, gier] = if art == Art::C5 { game2_core::flugplatz::SCHWER_STAND } else { game2_core::flugplatz::STAND };
            // Leave room behind the tail for the chase camera.
            let z = if art == Art::A400M { game2_core::flugplatz::HANGARS[1][1] + 36.0 } else { z };
            let o = (Vec3::new(x, y, z), gier);
            s.panzer_dazu(art, o, o);
            // A second Wolf on the apron, next in the vehicle list and facing the open ramp.
            if art == Art::A400M && hat(Art::Jeep) {
                let stand = (Vec3::new(x + 21.0, y, z), gier);
                s.panzer_dazu(Art::Jeep, stand, stand);
            }
            // (two behind the C-5, one behind the other and each on the side it takes in the hold, room for the forklift between them and the ramp)
            if art == Art::C5 && hat(Art::Jeep) {
                for (dx, dz) in [(-1.45, 54.0), (1.45, 60.5)] {
                    let stand = (Vec3::new(x + dx, y, z + dz), gier);
                    s.panzer_dazu(Art::Jeep, stand, stand);
                }
            }
            continue;
        }
        let fliegt = art.fliegt();
        let steht = if art == Art::Stapler {
            // (the forklift waits where there is something for it to lift)
            let [x, z, gier] = game2_core::flugplatz::STAPLER_STAND;
            (Vec3::new(x, y, z), gier)
        } else if fliegt {
            let p = PADS[luft % PADS.len()];
            luft += 1;
            (Vec3::new(p[0], y, p[1]), 0.0)
        } else {
            let o = stellplatz(am_boden, boden);
            am_boden += 1;
            (Vec3::new(o[0], y, o[1]), 0.0)
        };
        let gegner = ROT.iter().find(|r| r.0 == art.datei());
        let (x, z, gier) = match gegner {
            Some(&(_, n)) => {
                mehr.push((art, n - 1));
                rot += 1;
                nord(rot - 1, fliegt)
            }
            None => {
                blau += 1;
                (-420.0 + 52.0 * (blau - 1) as f64, if fliegt { 640.0 } else { 560.0 }, 0.0)
            }
        };
        // (on the heath's ground there: gefecht.rs looks for the street only 14 m above and 26 m below, from 40 m they fell out of the sky)
        let kaempft = if art.dienst() { steht } else { let [x, z] = frei(s, x, z); (Vec3::new(x, hoch(s, x, z), z), gier) };
        s.panzer_dazu(art, steht, kaempft);
        if let Some(g) = s.gefecht.as_mut() {
            g.partei(u8::from(gegner.is_some()));
        }
    }
    // ---- the rest of the red side
    for (art, n) in mehr {
        for _ in 0..n {
            let (x, z, gier) = nord(rot, art.fliegt());
            rot += 1;
            let [x, z] = frei(s, x, z);
            let o = (Vec3::new(x, hoch(s, x, z), z), gier);
            s.panzer_dazu(art, o, o);
            if let Some(g) = s.gefecht.as_mut() {
                g.partei(1);
            }
        }
    }
    if hat(Art::Stapler) {
        ladung_hinstellen(s);
    }
    if hat(Art::Versorgungsanhaenger) {
        versorgung_hinstellen(s, hat(Art::LkwHx));
    }
    // (the drones' boxes last of the loads: what is numbered before them keeps its number)
    if hat(Art::Stapler) {
        // (and they fly: drohnenflug.rs)
        if let Err(x) = s.kisten_einrichten().and_then(|_| s.drohnen_einrichten()) {
            crate::out(&format!("game2: {x}\n"));
        }
    }
    // ---- the guns a lorry pulls: one on the park, its eye three and a half metres behind the lorry's hook (back to it, V), one ready in the
    // heath south of the driving ground
    if hat(Art::Feldhaubitze) {
        let [x, z] = frei(s, -150.0, 430.0);
        let h = s.karte.as_ref().map_or(y, |m| m.gelaende.hoehe(x, z) + 0.05);
        let lkw = s.gefecht.as_ref().and_then(|g| g.aufstellung.iter().find(|a| g.bau[a.0.nr()].haken.is_some())).map_or(Vec3::new(HOF[0] + 14.0, y, 816.0), |a| a.1 .0);
        for (o, gier, bereit) in [(lkw + Vec3::new(0.0, 0.0, 4.23 + 3.5 + 6.9), core::f64::consts::PI, false), (Vec3::new(x, h, z), 0.0, true)] {
            s.panzer_dazu(Art::Feldhaubitze, (o, gier), (o, gier));
            if let Some(p) = s.gefecht.as_mut().and_then(|g| g.panzer.last_mut()) {
                p.hinstellen(bereit);
            }
        }
    }
    // ---- the second transport between the jet and the A400M, an HMMWV behind its ramp (last, so that the numbers of the others stay)
    if hat(Art::C160) {
        let [x, z, gier] = game2_core::flugplatz::STAND;
        let o = (Vec3::new(x, y, z + 55.0), gier);
        s.panzer_dazu(Art::C160, o, o);
        if hat(Art::Hmmwv) {
            let stand = (Vec3::new(x + 21.0, y, z + 55.0), gier);
            s.panzer_dazu(Art::Hmmwv, stand, stand);
        }
    }
    // the reconnaissance plane, last: so the others keep their numbers (a fight without it is the same as before)
    if hat(Art::Pegasus) {
        let [x, _, gier] = game2_core::flugplatz::STAND;
        let o = (Vec3::new(x, y, game2_core::pegasus::STAND_Z), gier);
        s.panzer_dazu(Art::Pegasus, o, o);
    }
    // ---- the model list (2026-12-22), after all the others for the same reason: they stay where they stand, also in the fight
    let mut linie = game2_core::flugplatz::LINIE[3] - 4.0;
    let mut stellung = 0.0;
    let mut halle = 0usize;
    for art in Art::ALLE.into_iter().filter(|a| hat(*a) && a.aus_der_liste() && !a.nachlaeufer() && !crate::schwimmplatz::nur_dort(*a) && !crate::raeumplatz::nur_dort(*a) && !crate::kranplatz::nur_dort(*a) && !a.brueckenglied() && !crate::containerplatz::nur_dort(*a) && !crate::bergeplatz::nur_dort(*a) && !crate::sanplatz::nur_dort(*a)) {
        // (a jet on the flight line, beside the one before it)
        if art.jet().is_some() {
            let halb = s.gefecht.as_ref().and_then(|g| g.bau[art.nr()].luft.as_ref().and_then(|f| f.jet.as_ref()).map(|j| j.spitze.x.abs())).unwrap_or(6.0);
            let o = (Vec3::new(game2_core::flugplatz::LINIE_X, y, linie - halb), game2_core::flugplatz::STAND[2]);
            linie -= 2.0 * halb + game2_core::flugplatz::LINIE_LUECKE;
            s.panzer_dazu(art, o, o);
            if let Some(g) = s.gefecht.as_mut() {
                g.partei(0);
            }
            continue;
        }
        // (what stands on the ground, ready to fire: in a line behind the first row, on the park's concrete)
        if art.gezogen() {
            // (a gun on wheels needs room for its arms and for the lorry before its eye)
            let breit = if s.gefecht.as_ref().is_some_and(|g| g.bau[art.nr()].gezogen.as_ref().is_some_and(|z| z.tragbar())) { 9.0 } else { 18.0 };
            let o = (Vec3::new(30.0 + stellung + 0.5 * (breit - 9.0), y, HOF[1] + 11.0), 0.0);
            stellung += breit;
            s.panzer_dazu(art, o, o);
            if let Some(p) = s.gefecht.as_mut().and_then(|g| g.panzer.last_mut()) {
                p.hinstellen(true);
            }
            continue;
        }
        let o = if art.fliegt() {
            let p = PADS[luft % PADS.len()];
            luft += 1;
            [p[0], p[1]]
        } else if art.zivil() {
            [0.0; 2]
        } else {
            am_boden += 1;
            stellplatz(am_boden - 1, boden)
        };
        // (the civilian cars in the barracks' west shelter, their fronts to the street)
        let r = game2_core::kaserne::REIHEN[1];
        let o = if art.zivil() {
            halle += 1;
            (Vec3::new(r.ort[0] + r.schritt * (halle - 1) as f64, y + 0.03, r.ort[1]), (r.grad - 180.0).to_radians())
        } else {
            (Vec3::new(o[0], y, o[1]), 0.0)
        };
        s.panzer_dazu(art, o, o);
        if let Some(g) = s.gefecht.as_mut() {
            // (all that stands on the park is blue, militaer.rs `seite`)
            g.partei(0);
        }
    }
    crate::raeumplatz::hinstellen(s, &hat);
    // the flying radar at the northern end of the flight line, last of all for the same reason
    if hat(Art::E3A) {
        let o = (Vec3::new(game2_core::flugplatz::LINIE_X, y, game2_core::awacs::STAND_Z), game2_core::flugplatz::STAND[2]);
        s.panzer_dazu(Art::E3A, o, o);
    }
    // (then the crane with what one can try it on)
    crate::kranplatz::hinstellen(s, &hat);
    crate::schwertransport::hinstellen(s, &hat);
    // the scout car left of the guns' line, where the park has room; in the fight in the line of the blue ones, and it looks for the others
    if hat(Art::Fennek) {
        let steht = (Vec3::new(-30.0, y, HOF[1] + 11.0), 0.0);
        let [x, z] = frei(s, -420.0 + 52.0 * blau as f64, 560.0);
        let kaempft = (Vec3::new(x, hoch(s, x, z), z), 0.0);
        s.panzer_dazu(Art::Fennek, steht, kaempft);
        if let Some(g) = s.gefecht.as_mut() {
            g.partei(0);
        }
    }
    // (the hook lorries and the container lifter with their containers and racks)
    crate::containerplatz::hinstellen(s, &hat);
    crate::bergeplatz::hinstellen(s, &hat);
    // (the ambulances and the two-axle lorry, before the medical building)
    crate::sanplatz::hinstellen(s, &hat);
    // (at the river, after all that stands on land; the bridges last)
    crate::schwimmplatz::hinstellen(s, &hat);
    schwimmbruecken_hinstellen(s, &hat);
    // the ribbon bridges: each bay on its lorry, each boat afloat
    game2_core::faltbruecke::hinstellen(s, &hat);
    if s.karte.as_ref().is_some_and(|k| k.gelaende.land.is_some()) {
        ostplatz_hinstellen(s, &hat);
    }
}

/// (Munster, water) the floating bridges' vehicles on the river's bank, as many of a kind as reach over it, and one for the player; the
/// first beside the ramp they use.  Last of all: the others keep their numbers
fn schwimmbruecken_hinstellen(s: &mut Spiel, hat: &impl Fn(Art) -> bool) {
    for (art, plaetze) in game2_core::brueckenbau::STEHEN {
        for &k in if hat(art) { plaetze } else { &[] } {
            let (o, gier) = game2_core::brueckenbau::platz(k);
            let o = (o + Vec3::new(0.0, 0.05, 0.0), gier);
            s.panzer_dazu(art, o, o);
            if let Some(g) = s.gefecht.as_mut() {
                g.partei(0);
            }
        }
    }
}

/// (the region) what stands at its other airfield: a few of the red side's vehicles on the park and beside it, the large transports and a jet on the
/// aprons.  They wait: no crew takes them (Panzer::ruht).  Last of all, so that the others keep their numbers
fn ostplatz_hinstellen(s: &mut Spiel, hat: &impl Fn(Art) -> bool) {
    use game2_core::flugplatz::{HANGARS, LINIE, LINIE_X, OST, SCHWER_STAND, STAND};
    use game2_core::munster::{LAGER_Y, PADS};
    let y = LAGER_Y + 0.02;
    let [sx, sz, sg] = STAND;
    // (in one row before whoever begins there)
    let hof = |k: usize| (-56.0 + 16.0 * (k + k / 3) as f64, 778.0, 0.0);
    // (what one crosses the land with: into the air, over a river, over a broken bridge)
    let stehen: [(Art, (f64, f64, f64)); 12] = [
        (Art::C5, (SCHWER_STAND[0], SCHWER_STAND[1], SCHWER_STAND[2])),
        (Art::A400M, (sx, HANGARS[1][1] + 36.0, sg)),
        (Art::C160, (sx, sz + 55.0, sg)),
        (Art::F35A, (LINIE_X, LINIE[3] - 12.0, sg)),
        (Art::T90M, hof(0)),
        (Art::Bmp3, hof(1)),
        (Art::TigrM, hof(2)),
        (Art::Kamaz5350, hof(3)),
        (Art::Mtu90, hof(4)),
        (Art::Brem1M, hof(5)),
        (Art::Jeep, (sx + 21.0, sz + 55.0, sg)),
        (Art::Mi28N, (PADS[0][0], PADS[0][1], 0.0)),
    ];
    for (art, (x, z, gier)) in stehen.into_iter().filter(|q| hat(q.0)) {
        let o = (Vec3::new(OST + x, y, z), gier);
        s.panzer_dazu(art, o, o);
        if let Some(g) = s.gefecht.as_mut() {
            g.partei(1);
            if let Some(p) = g.panzer.last_mut() {
                p.ruht = true;
            }
        }
    }
}

/// a lorry of its own on the heavy apron, behind it the supply trailer, loaded, its eye half a metre behind the hook: V, and it goes
fn versorgung_hinstellen(s: &mut Spiel, lkw: bool) {
    let [x, z, gier] = game2_core::flugplatz::VERSORGUNG_STAND;
    let y = game2_core::flugplatz::PLATZ_Y + 0.02;
    if lkw {
        let stand = (Vec3::new(x, y, z), gier);
        s.panzer_dazu(Art::LkwHx, stand, stand);
    }
    let stand = (Vec3::new(x, y, z + 4.23 + 0.6 + 6.05), gier + core::f64::consts::PI);
    s.panzer_dazu(Art::Versorgungsanhaenger, stand, stand);
    let Some(g) = s.gefecht.as_mut() else { return };
    let Some(p) = g.panzer.last_mut() else { return };
    p.hinstellen(false);
    let (l, bett) = (p.lage(&s.sim), p.bau.pritsche);
    for (sorte, ort, dreh) in bett.map(game2_core::ladung::auf_pritsche).unwrap_or_default() {
        g.ladung.dazu(&mut s.sim, sorte, l.transform_point(ort), stand.1 + core::f64::consts::PI + dreh);
    }
}

/// what the forklift lifts, beside the heavy apron
fn ladung_hinstellen(s: &mut Spiel) {
    let Some(g) = s.gefecht.as_mut() else { return };
    for (sorte, ort, gier) in game2_core::ladung::aufstellung() {
        g.ladung.dazu(&mut s.sim, sorte, ort, gier);
    }
}

/// (S35) a new game's loading screen stays at least this long (microseconds)
const LADEN_MINDESTENS: u64 = 400_000;

/// the game's window
pub struct App2 {
    szene: Rc<RefCell<Szene>>,
    ver: u32,
    welt: Option<Arc<Welt>>,
    orte: Arc<Orte>,
    /// (Munster) the training area's ground once it was made; the scene is the one of it
    gelaende: Option<Arc<game2_core::munster::Gelaende>>,
    /// (the region) the one the scene shows, its making, its map
    szene_land: Option<game2_core::flugplatz::Land>,
    landbau: Option<(plat::Job, Landbau)>,
    /// (the region) the weeks of fire on the battle's town, worked out while the loading screen shows
    vorkampf: Option<(plat::Job, Arc<rt::sync::SpinLock<Option<game2_core::feuerauftrag::Vorkampf>>>)>,
    landkarte: crate::landkarte::Landkarte,
    heide: bool,
    inhalt: Arc<Inhalt>,
    spiel: Option<Spiel>,
    zk: Zellkoerper,
    /// the workshop's furniture: its triangles in the market and the things to use (taken from the scene once)
    innen: Option<(Vec<[f32; 3]>, Vec<u32>)>,
    innen_nutz: Vec<game2_core::welt::Nutzding>,
    zustand: Zustand,
    /// (spectator.rs) the free camera while it flies; when it ended (us)
    zuschauer: Option<spectator::Zuschauer>,
    zuschau_aus: u64,
    /// keys held (plat's codes)
    tasten: Vec<u32>,
    /// presses since the last tick ((military wave 2) hinlegen: Z on the training area)
    benutzen: bool,
    hinlegen: bool,
    /// (military wave 3) N: the field glasses, for the next tick
    fernglas: bool,
    /// (military wave 2) the pad kneels until its right stick is pressed again (a stick pressed is not held while it aims); a pad is there
    /// (the hint names its keys too)
    pad_knien: bool,
    pad_da: bool,
    springen: bool,
    weiter: bool,
    hupe: bool,
    /// (wave 5, klang) the bench: what was pressed since the last tick; the pointer's last place; the stick was pushed
    bank: Bankeingabe,
    bank_zeiger: (i32, i32),
    /// the bar of the bench's buttons in the last frame (px): a click there is the button's, not the picture's
    bank_leiste: [i32; 4],
    links: bool,
    knueppel: bool,
    /// (Munster) the Tiger's gun: pressed since the last tick, the left button down already (a click that closed a menu fires nothing),
    /// the left button held over the game
    feuer: bool,
    abzug: bool,
    gedrueckt: bool,
    /// (military wave 2) the pad's X on foot: reload
    nachladen: bool,
    /// (military wave 2) the picture of a scope
    /// its machine gun held, the seat asked for, the frames of its sight and its visor
    mg: bool,
    platz: Option<u8>,
    /// a fight wanted; all tanks on the market again
    gefecht: bool,
    wechsel: i8,
    neu_aufstellen: bool,
    /// doors, ramp, hatches; another weapon
    auf: bool,
    waffe: Option<u8>,
    /// smoke; the howitzer's map, a crane
    nebel: bool,
    arbeit: bool,
    /// the rope, the bridge
    kuppeln: bool,
    ecken: crate::ecken::Ecken,
    /// the pad was used last (the display names its buttons), not the keys or the mouse
    pad_zuletzt: bool,
    fernglasbild: crate::fernglas_hud::Bild,
    antwort: Option<u8>,
    blick: (f64, f64),
    zoom: f64,
    /// the right button's last pointer place while it is held
    maus: Option<(i32, i32)>,
    /// (S36) the game holds the pointer (it asked for it and did not let it go); the platform has no such thing; the mouse's
    /// speed in percent and where it is kept
    gefangen: bool,
    ohne_fang: bool,
    /// (2026-12-23, mitschnitt.rs) the game plays by itself and its pictures are kept
    regie: Option<crate::mitschnitt::Regie>,
    /// what else turned the view in the last tick (yaw, pitch)
    kam_rest: [f64; 2],
    maus_tempo: i32,
    mausdatei: &'static str,
    /// the pointer over the view (the last place the view reported; a script's line asks the cursor shown there)
    zeiger: (i32, i32),
    /// the first pad this frame
    pad: PadEingabe,
    akku: f64,
    last_us: u64,
    /// (2026-12-16) which refresh of the display each picture is for (takt.rs), the moment the last one is seen at (us), when to ask
    /// for the display's clock again
    uhr: Takt,
    gesehen: u64,
    anzeige: u64,
    vorher: Option<Moment>,
    jetzt: Option<Moment>,
    /// (wave 5) the town's life after the last two ticks; the sounds since the last frame and who plays them
    leben: [LebenBild; 2],
    gehoert: Gehoert,
    klang: Klang,
    gang: Gangwerk,
    leute_gang: Vec<Gangwerk>,
    /// (military wave 2) the soldier's limbs beside the gait
    soldat: game2_core::soldat::Soldatwerk,
    zeit: Tageszeit,
    /// (engine wave 1) the training area's own time of day and weather, chosen in its pause menu (`--zeit`, `--wetter`)
    heide_zeit: (Tageszeit, Wetter),
    /// (the region) its own, as the home screen says where one begins; then the pause menu's
    land_zeit: (Tageszeit, Wetter),
    scripted: bool,
    /// (scripts) Ctrl+Q ended the game (a script goes on after ui.quit)
    beendet: bool,
    datei: &'static str,
    /// (wave 5, klang) where the volumes are kept
    klangdatei: &'static str,
    hinweis_menu: String,
    shown: Zustand,
    /// (2026-12-15) the loading screen: what it begins, the frames it has been up, since when (us)
    beginn: Option<Beginn>,
    lade_bilder: u32,
    /// (the region) the battle for a town begins: the loading screen stays until the town stands as the shells left it (pictures nothing came for)
    lade_stadt: Option<u32>,
    lade_seit: u64,
    /// (S35) it goes no earlier than this
    lade_frei: u64,
    /// the frame in which a key Esc toggled the pause (the same Esc may come again as UIC_ESCAPE)
    esc: u32,
    /// the frames drawn a second (measured twice a second)
    rate: (u64, u64, f64),
    /// (before wave 5, S33) `--beobachten`: when to look at the world on the disk next (us), the line about the last new bake
    /// and until when it is shown
    schau: Option<u64>,
    zeile: (String, u64),
    /// (military wave 1) the military home screen, the player's map on the training area
    heim: crate::militaer::Heim,
    spielerkarte: crate::spielerkarte::Spielerkarte,
    /// (wave 5, the story) what lies over the picture of it: the cutscenes, the cash book, the notebook
    zwischen: crate::zwischen::Zwischen,
    /// (wave 5, part 2) the town's plan (M), what the errands' HUD remembers
    stadtplan: crate::stadtplan::Stadtplan,
    fahrten_merk: crate::fahrten_hud::Merk,
}

/// (S33) how often `--beobachten` looks at the disk, how long its line stays (us)
const SCHAU_US: u64 = 500_000;
const ZEILE_US: u64 = 10_000_000;

impl App2 {
    pub fn new() -> App2 {
        let scripted = plat::args().iter().any(|a| a == "--script");
        LANDLAGER.store(!scripted || crate::flag("--landlager"), core::sync::atomic::Ordering::Relaxed);
        let orte = Arc::new(Orte::eingebaut().unwrap_or_else(|e| panic!("orte.jfs: {e}")));
        let inhalt = Arc::new(Inhalt::eingebaut().unwrap_or_else(|e| panic!("{e}")));
        let welt = crate::welt::ordner().and_then(|d| Welt::laden(&d).ok()).map(Arc::new);
        let nachbau = if welt.is_none() {
            let mut s = physics::Simulation::new();
            welt::nachbau(&mut s, &orte);
            Some(s)
        } else {
            None
        };
        let szene = Szene::neu(welt.clone(), orte.clone(), nachbau.as_ref()).unwrap_or_else(|e| panic!("{e}"));
        let zeit = if plat::args().iter().any(|a| a == "--abend") { Tageszeit::Abend } else { Tageszeit::Morgen };
        let zeit_arg = crate::arg("--zeit").and_then(|s| Tageszeit::aus(&s)).unwrap_or(zeit);
        let wetter_arg = crate::arg("--wetter").and_then(|s| Wetter::aus(&s)).unwrap_or(Wetter::Klar);
        let n = orte.leute.len();
        let hinweis_menu = if welt.is_none() { t("Ohne gebackene Welt: der Nachbau aus Kisten (python apps/game2/tools/welt.py)") } else { String::new() };
        let a = App2 {
            szene: Rc::new(RefCell::new(szene)),
            ver: 0,
            welt,
            orte,
            gelaende: None,
            szene_land: None,
            landbau: None,
            vorkampf: None,
            landkarte: crate::landkarte::Landkarte::neu(),
            heide: false,
            inhalt,
            spiel: None,
            zk: Zellkoerper::neu(),
            innen: None,
            innen_nutz: Vec::new(),
            zustand: Zustand::Start,
            zuschauer: None,
            zuschau_aus: 0,
            tasten: Vec::new(),
            benutzen: false,
            hinlegen: false,
            fernglas: false,
            pad_knien: false,
            pad_da: false,
            springen: false,
            weiter: false,
            hupe: false,
            bank: Bankeingabe::default(),
            bank_zeiger: (-1, -1),
            bank_leiste: [0; 4],
            links: false,
            knueppel: false,
            feuer: false,
            abzug: false,
            gedrueckt: false,
            nachladen: false,
            mg: false,
            platz: None,
            gefecht: false,
            wechsel: 0,
            neu_aufstellen: false,
            auf: false,
            waffe: None,
            nebel: false,
            arbeit: false,
            kuppeln: false,
            ecken: crate::ecken::Ecken::default(),
            pad_zuletzt: false,
            fernglasbild: crate::fernglas_hud::Bild::default(),
            antwort: None,
            blick: (0.0, 0.0),
            zoom: 0.0,
            maus: None,
            gefangen: false,
            ohne_fang: false,
            regie: crate::mitschnitt::Regie::neu(),
            kam_rest: [0.0; 2],
            maus_tempo: 100,
            mausdatei: if scripted { "mem://game2/maus.ini" } else { "config://maus_tiger.ini" },
            zeiger: (0, 0),
            pad: PadEingabe::default(),
            akku: 0.0,
            last_us: 0,
            uhr: {
                let mut t = Takt::default();
                t.grenze(crate::arg("--rate").and_then(|v| v.parse().ok()).unwrap_or(crate::takt::GENUG));
                t
            },
            gesehen: 0,
            anzeige: 0,
            vorher: None,
            jetzt: None,
            leben: [LebenBild::default(), LebenBild::default()],
            gehoert: Gehoert::default(),
            // (a script's run and --stumm: no device is ever opened)
            klang: Klang::neu(scripted || crate::flag("--stumm")),
            gang: Gangwerk::default(),
            leute_gang: alloc::vec![Gangwerk::default(); n],
            soldat: game2_core::soldat::Soldatwerk::default(),
            zeit,
            heide_zeit: (zeit_arg, wetter_arg),
            land_zeit: (zeit_arg, crate::luft::wetter_arg()),
            scripted,
            beendet: false,
            datei: if scripted { "mem://game2/spielstand.sav" } else { "data://spielstand_tiger.sav" },
            klangdatei: if scripted { "mem://game2/klang.ini" } else { "config://klang_tiger.ini" },
            hinweis_menu,
            shown: Zustand::Spielen,
            beginn: None,
            lade_bilder: 0,
            lade_stadt: None,
            lade_seit: 0,
            lade_frei: 0,
            esc: u32::MAX,
            rate: (0, 0, 0.0),
            schau: None,
            zeile: (String::new(), 0),
            heim: crate::militaer::Heim::neu(if scripted { "mem://game2/militaer.ini" } else { "config://militaer.ini" }),
            spielerkarte: crate::spielerkarte::Spielerkarte::default(),
            zwischen: crate::zwischen::Zwischen::default(),
            stadtplan: crate::stadtplan::Stadtplan::default(),
            fahrten_merk: crate::fahrten_hud::Merk::default(),
        };
        let mut a = a;
        if crate::flag("--beobachten") {
            match a.szene.borrow_mut().beobachten() {
                Ok(()) => a.schau = Some(0),
                Err(e) => a.zeile = (format!("--beobachten: {e}"), u64::MAX),
            }
        }
        a.szene.borrow_mut().bild.zeit = zeit;
        if let Some(n) = plat::read_file(a.mausdatei).and_then(|b| String::from_utf8_lossy(&b).trim().strip_prefix("tempo=").and_then(|n| n.parse::<i32>().ok())) {
            a.maus_tempo = n.clamp(10, 400);
        }
        if let Some(b) = plat::read_file(a.klangdatei) {
            a.klang.einstellen(&String::from_utf8_lossy(&b));
        }
        a
    }

    /// the scene of one map or the other (None: the town): made anew when it changes
    fn karte(&mut self, g: Option<Arc<game2_core::munster::Gelaende>>) {
        // (another uniform on the training area: its figure is loaded with the scene)
        let uniform = if g.is_some() { self.heim.wahl.uniform() } else { String::new() };
        let land = g.as_ref().and_then(|g| g.land);
        if g.is_some() == self.heide && (g.is_none() || uniform == self.szene.borrow().uniform && land == self.szene_land) {
            return;
        }
        self.heide = g.is_some();
        self.szene_land = land;
        let sz = match (g, &self.welt) {
            (Some(g), Some(w)) => Szene::munster(w.clone(), Arc::new(Spiel::munster_orte(&self.orte)), g),
            _ => Szene::neu(self.welt.clone(), self.orte.clone(), None),
        };
        let mut sz = sz.unwrap_or_else(|e| panic!("{e}"));
        sz.uniform = uniform;
        (sz.bild.zeit, sz.bild.wetter) = self.himmel();
        self.szene = Rc::new(RefCell::new(sz));
        // (the gaits of the people there are)
        self.leute_gang = alloc::vec![Gangwerk::default(); if self.heide { 0 } else { self.orte.leute.len() }];
    }

    /// (engine wave 1) the time of day and the weather of the map one is on
    fn himmel(&self) -> (Tageszeit, Wetter) {
        if self.heide && self.szene_land.is_some() {
            self.land_zeit
        } else if self.heide {
            self.heide_zeit
        } else {
            (self.zeit, Wetter::Klar)
        }
    }

    /// how wet the ground is under it, whether one drives with lamps on
    fn strasse(&self) -> (f64, bool) {
        let (zeit, wetter) = self.himmel();
        (if wetter == Wetter::Gewitter { 1.0 } else { 0.0 }, matches!(zeit, Tageszeit::Nacht | Tageszeit::Daemmerung) || matches!(wetter, Wetter::Nebel | Wetter::Gewitter))
    }

    /// (the region) the sky the home screen says (`--zeit` and `--wetter` say more than it)
    fn himmel_beginnen(&mut self) {
        if !crate::flag("--zeit") && !crate::flag("--wetter") {
            let h = self.heim.wahl.himmel();
            self.land_zeit = (h.2, h.3);
        }
    }

    /// (military wave 1) the military home screen: the vehicles there are for its choice
    fn militaer_oeffnen(&mut self) {
        let w = self.welt.clone();
        self.heim.fahrzeuge(crate::militaer::fahrzeuge(|a| w.as_ref().is_some_and(|w| w.hat_munster(a.datei()))));
        self.runde_merken();
        self.heim.landbild = self.landkarte.ganzes();
        self.zustand = Zustand::Militaer;
        self.hinweis_menu.clear();
    }

    /// (military wave 1) the home screen's frame: its map's picture once the ground is made (in its second frame: the first shows the screen)
    fn militaer_bild(&mut self, ui: &mut Ui, w: i32, h: i32) {
        if self.heim.braucht_vorschau() && self.shown == Zustand::Militaer {
            let g = self.gelaende.get_or_insert_with(|| munster_gelaende_in(None)).clone();
            let grund = self.spielerkarte.grund(&g);
            self.heim.vorschau(&g, &grund);
        }
        let p = self.pad;
        let pad = crate::militaer::Pad { hoch: p.kreuz.1, quer: p.kreuz.0, a: p.benutzen, b: p.springen, start: p.pause };
        match self.heim.zeichnen(ui, w, h, pad) {
            crate::militaer::Aktion::Nichts => {}
            crate::militaer::Aktion::Klick => self.klang.klick(),
            crate::militaer::Aktion::Starten => {
                self.klang.klick();
                self.lade(Beginn::Munster);
            }
            crate::militaer::Aktion::Zurueck => {
                self.klang.klick();
                self.zustand = Zustand::Start;
            }
        }
    }

    /// (Munster) a game on the training area
    /// where the best results on the infantry's range are kept (a script's run: nowhere that lasts)
    fn bestwerte(&self) -> &'static str {
        if self.scripted { "mem://game2/schiessbahn.ini" } else { "config://schiessbahn.ini" }
    }

    /// (the region) the seed of the land one plays in (None: the training area alone)
    fn land_soll(&self) -> Option<u64> {
        if crate::flag("--landstrich") {
            return Some(crate::arg("--landstrich").and_then(|s| s.parse().ok()).unwrap_or(SAMEN));
        }
        self.heim.wahl.land().then_some(self.heim.wahl.samen)
    }

    /// (the region) made in the background while the loading screen shows how far it is -> it is there
    fn land_bereit(&mut self) -> bool {
        use core::sync::atomic::Ordering::Relaxed;
        let Some(seed) = self.land_soll() else { return true };
        if let Some((job, b)) = &self.landbau {
            // (a script's clock does not wait for it: it is waited for)
            if self.scripted {
                let _ = job.wait();
            } else if !job.done() {
                return false;
            }
            let fertig = b.fertig.lock().take();
            if let Some((land, blatt)) = fertig {
                self.landkarte.ganz(land, blatt);
            }
            let gleich = b.seed == seed;
            self.landbau = None;
            if gleich {
                return true;
            }
        }
        if landstrich_da(seed).is_some() {
            return true;
        }
        let b = Landbau { seed, weit: Arc::default(), was: Arc::new(rt::sync::SpinLock::new(String::new())), fertig: Arc::new(rt::sync::SpinLock::new(None)) };
        let mut job = plat::Job::new();
        let c = b.clone();
        job.set(1, move |_, _| {
            let land = landstrich_mit(c.seed, &|v, was| {
                c.weit.store((v * 970.0) as u32, Relaxed);
                *c.was.lock() = String::from(was);
            });
            *c.was.lock() = String::from("Landkarte");
            *c.fertig.lock() = Some((land, crate::landkarte::malen(land, crate::landkarte::GANZ, 2000)));
        });
        job.start();
        self.landbau = Some((job, b));
        false
    }

    /// (the region) the home screen's battle for a town that was fought over for days already: worked out in the background -> it is there
    fn vorkampf_bereit(&mut self) -> bool {
        let (soll, land) = (self.heim.wahl.einschlaege(), self.land_soll().and_then(landstrich_da));
        let (Some(land), true) = (land, soll > 0) else {
            self.vorkampf = None;
            return true;
        };
        let Some((job, da)) = &self.vorkampf else {
            let Some(ort) = game2_core::feuerauftrag::gefechtsstadt(land) else { return true };
            let da = Arc::new(rt::sync::SpinLock::new(None));
            let mut job = plat::Job::new();
            let d = da.clone();
            job.set(1, move |_, _| {
                let v = mit_werk(&|_, _| {}, |w| game2_core::feuerauftrag::vorkampf(land, w, ort, soll));
                *d.lock() = Some(v);
            });
            job.start();
            self.vorkampf = Some((job, da));
            return false;
        };
        if self.scripted {
            let _ = job.wait();
        }
        let fertig = da.lock().is_some();
        fertig || job.done()
    }

    /// (the region) the home screen's battle for a town: its guns, its town as the weeks before left it, the player beside his side's battery
    fn stadtgefecht(&mut self, s: &mut Spiel, land: game2_core::flugplatz::Land) {
        if let Some(v) = self.vorkampf.take().and_then(|v| v.1.lock().take()) {
            s.umkaempft(v);
        }
        let w = self.welt.clone();
        let ort = game2_core::feuerauftrag::gefechtsstadt(land).unwrap_or(0);
        let (platz, himmel) = (self.heim.wahl.start().3, self.land_zeit);
        let sonne = crate::luft::sonnenseite(himmel.0, himmel.1);
        match mit_werk(&|_, _| {}, |werk| s.stadtgefecht(ort, platz, sonne, werk, &|a| w.as_ref().is_some_and(|w| w.hat_munster(a.datei())))) {
            Ok((von, blick)) => {
                crate::militaer::hinstellen(s, von, blick);
                self.lade_stadt = Some(0);
                s.melde("Das Gefecht um {} beginnt.\nMit M öffnen Sie die Karte und fordern dort selbst Feuer an.", alloc::vec![land.0.orte[ort].name.clone()]);
                // (long enough to be read by one who looks at the town first)
                if let Some(m) = s.meldung.as_mut() {
                    m.bis += HINWEIS;
                }
            }
            Err(e) => s.melde(e, Vec::new()),
        }
    }

    /// (the region) who holds which barracks when a game is left: the next one in the same land goes on with that
    fn runde_merken(&mut self) {
        if let Some(r) = self.spiel.as_ref().filter(|_| !self.heim.runde_neu).and_then(crate::militaer::Runde::von) {
            self.heim.runde = Some(r);
        }
    }

    fn munster_spiel(&mut self) {
        let land = self.land_soll().map(landstrich);
        if self.gelaende.as_ref().is_none_or(|g| g.land != land) {
            self.gelaende = None;
        }
        self.landkarte.offen = false;
        self.himmel_beginnen();
        let g = self.gelaende.get_or_insert_with(|| munster_gelaende_in(land)).clone();
        self.karte(Some(g.clone()));
        let mut s = Spiel::munster(&self.orte, self.inhalt.clone(), g).unwrap_or_else(|e| panic!("{e}"));
        let w = self.welt.clone();
        munster_hinstellen(&mut s, |a| w.as_ref().is_some_and(|w| w.hat_munster(a.datei())));
        // (the region: the round goes on)
        self.heim.runde_neu = false;
        if let (Some(k), Some(r)) = (s.karte.as_mut().and_then(|k| k.kasernen.as_mut()), self.heim.runde.as_ref().filter(|r| land.is_some_and(|l| l.0.seed == r.samen))) {
            k.setzen(&r.kasernen.iter().map(|k| k.seite).collect::<Vec<_>>());
        }
        // ((military wave 1) the player where the home screen says, on the side it says)
        crate::militaer::aufstellen(&mut s, &self.heim.wahl);
        if let Some(l) = land.filter(|_| self.heim.wahl.gefecht()) {
            self.stadtgefecht(&mut s, l);
        }
        // ((military wave 2) with the weapons chosen there)
        s.bewaffnen(&self.heim.wahl.haupt, &self.heim.wahl.zweit).unwrap_or_else(|e| panic!("{e}"));
        // ((military round 3) the best results on the infantry's range)
        if let (Some(k), Some(b)) = (s.karte.as_mut(), plat::read_file(self.bestwerte())) {
            k.schiessbahn.bestwerte = crate::schiessbahn_hud::lesen(&String::from_utf8_lossy(&b));
        }
        self.spielerkarte.neues_spiel();
        self.ecken.neues_spiel();
        self.stadtplan.offen = false;
        self.fahrten_merk = crate::fahrten_hud::Merk::default();
        self.zk = Zellkoerper::neu();
        self.vorher = Some(Moment::von(&s));
        self.jetzt = self.vorher;
        self.leben = [LebenBild::von(&s), LebenBild::von(&s)];
        self.spiel = Some(s);
        self.akku = 0.0;
    }

    /// a new game: the content's start, the static world (the workshop's furniture and the bounds; the cells come as they
    /// are streamed in, the replica at once)
    fn neues_spiel(&mut self) {
        self.karte(None);
        let mut sz = self.szene.borrow_mut();
        let nutz = match sz.innen() {
            Some(i) => {
                let n = i.nutz.clone();
                // (the furniture's collision once: taken from the scene, kept for a second game)
                self.innen = Some((i.pos, i.idx));
                n
            }
            None => self.innen_nutz.clone(),
        };
        drop(sz);
        self.innen_nutz = nutz.clone();
        let mut s = Spiel::neu(self.orte.clone(), self.inhalt.clone(), &nutz[..]);
        if self.welt.is_some() {
            if let Some((p, i)) = &self.innen {
                welt::statisch(&mut s.sim, p, i);
            }
            // (the whole town's valley as far as one can go, else the quarter's bounds)
            match &self.welt {
                Some(w) => w.raender(&mut s.sim, &self.orte),
                None => welt::grenzen(&mut s.sim, &self.orte),
            }
        } else {
            let n = welt::nutzdinge_nachbau();
            s = Spiel::neu(self.orte.clone(), self.inhalt.clone(), &n);
            welt::nachbau(&mut s.sim, &self.orte);
        }
        // (wave 5) the workshop's bench with its customers
        match geraete::Daten::eingebaut() {
            Ok(d) => s.einrichten(Arc::new(d)),
            Err(e) => panic!("{e}"),
        }
        // (wave 5 part 2) castle Hohenkalm where the world has it
        if self.welt.as_ref().is_some_and(|w| w.hat_modell("schloss_teile")) {
            s.schloss_dazu(Arc::new(game2_core::schloss::Daten::eingebaut().expect("schloss_orte.jfs")));
        }
        // (wave 5) the town's life where the whole town is, with its models (a world baked before them would have a tram nobody sees)
        if self.welt.as_ref().is_some_and(|w| w.ganze_stadt(&self.orte) && w.hat_modell("bahn")) && !crate::flag("--ohne-leben") {
            s.beleben_mit(crate::bild_leute::zahlen());
            // (what the people are about and how much drives: by the light of the window)
            if let Some(l) = s.leben.as_mut() {
                l.verkehr.tageszeit(self.zeit == Tageszeit::Abend);
                l.passanten.phase = if self.zeit == Tageszeit::Abend { game2_core::passanten::Phase::Abend } else { game2_core::passanten::Phase::Morgen };
            }
            // (part 2) the errands, the taxi rides
            if let Some(n) = s.leben.as_ref().map(|l| l.verkehr.netz.clone()) {
                match game2_core::fahrten::Daten::eingebaut(&self.orte.gelaende) {
                    Ok(d) => s.fahrten_an(Arc::new(d), n),
                    Err(e) => panic!("{e}"),
                }
            }
            // (wave 5, the story) its chapters, in the town that has all its places
            s.erzaehlen(Arc::new(game2_core::erzaehlung::Erzaehlung::eingebaut(&self.orte.gelaende).unwrap_or_else(|e| panic!("{e}"))));
        }
        // the cells already in (a second game): their collision again
        self.zk = Zellkoerper::neu();
        beginnen(&self.szene.borrow(), &mut self.zk, &mut s.sim);
        self.vorher = Some(Moment::von(&s));
        self.jetzt = self.vorher;
        self.leben = [LebenBild::von(&s), LebenBild::von(&s)];
        self.spiel = Some(s);
        self.akku = 0.0;
    }

    /// (wave 5, the story) a new game's beginning: with the train, or at the market's stop (nothing where the story is not told)
    fn anfangen(&mut self, zug: bool) {
        let Some(s) = self.spiel.as_mut() else { return };
        // (--kapitel N: a chapter further on, to try it out; it begins on the market)
        let kapitel = crate::arg("--kapitel").and_then(|x| x.parse().ok()).unwrap_or(1u32);
        if zug && s.kapitel.is_some() && kapitel < 2 { s.ankommen() } else { s.am_markt() }
        crate::zwischen::vorspulen(s, kapitel);
        self.vorher = Some(Moment::von(s));
        self.jetzt = self.vorher;
        self.leben = [LebenBild::von(s), LebenBild::von(s)];
        self.zwischen.notizbuch = false;
    }

    /// (2026-12-15) the loading screen goes up; what it begins starts with its second frame (the first shows it)
    fn lade(&mut self, was: Beginn) {
        self.beginn = Some(was);
        self.lade_bilder = 0;
        self.lade_stadt = None;
        self.zustand = Zustand::Laden;
        self.hinweis_menu.clear();
    }

    /// (2026-12-15) a frame of the loading screen: the game begun, then the town around it until all of it is there
    fn laden_bild(&mut self, now: u64) {
        self.lade_bilder += 1;
        if self.lade_bilder < 2 {
            return;
        }
        if matches!(self.beginn, Some(Beginn::Munster)) && !(self.land_bereit() && self.vorkampf_bereit()) {
            return;
        }
        if let Some(was) = self.beginn.take() {
            self.lade_seit = now;
            // ((S35) a new game not before the screen could be read: one that only flashes up looks like a fault; a saved game goes on
            // at once where all of it is there)
            self.lade_frei = if matches!(was, Beginn::Neu | Beginn::Markt | Beginn::Munster) { now + LADEN_MINDESTENS } else { now };
            match was {
                Beginn::Neu => {
                    self.neues_spiel();
                    self.anfangen(true);
                }
                Beginn::Markt => {
                    self.neues_spiel();
                    self.anfangen(false);
                }
                Beginn::Munster => self.munster_spiel(),
                Beginn::Stand(b) => {
                    let gab = self.spiel.is_some() && !self.heide;
                    if !gab {
                        self.neues_spiel();
                    }
                    if !self.stand_nehmen(&b) {
                        // (a save that cannot be read: back to where the player was)
                        if !gab {
                            self.spiel = None;
                        }
                        self.zustand = if gab { Zustand::Pause } else { Zustand::Start };
                        return;
                    }
                }
            }
        }
        self.szene.borrow_mut().schnell(true);
        self.streamen();
        let Some(fokus) = self.spiel.as_ref().map(|s| s.fokus()) else { return };
        let fertig = {
            let sz = self.szene.borrow();
            // (whole houses that fall in one after the other are no first view of a town after weeks; a script's run draws only for its shots)
            let steht = self.lade_stadt.as_mut().is_none_or(|n| sz.stadt_steht(n)) || sz.sofort();
            // (a picture that does not come, no GPU or a fault of its own: the ground is enough after a while)
            now >= self.lade_frei && sz.geladen(fokus) && steht || sz.bereit() && (sz.fehler.is_some() || now > self.lade_seit + 60_000_000)
        };
        if fertig {
            self.szene.borrow_mut().schnell(false);
            // (what the pictures cost while everything came in says nothing about those to come)
            self.uhr.neu_messen();
            self.tasten.clear();
            (self.benutzen, self.springen, self.weiter, self.blick, self.akku) = (false, false, false, (0.0, 0.0), 0.0);
            self.hupe = false;
            self.bank = Bankeingabe::default();
            self.gehoert = Gehoert::default();
            self.zustand = Zustand::Spielen;
        }
    }

    /// (2026-12-15) the loading screen: the name, what is happening, how far it is
    fn lade_schirm(&mut self, ui: &mut Ui, w: i32, h: i32) {
        let fokus = self.spiel.as_ref().map_or(self.orte.start.ort, |s| s.fokus());
        let p = if self.lade_bilder < 2 { 0.0 } else { self.szene.borrow().fortschritt(fokus) };
        let heide = self.heide || matches!(self.beginn, Some(Beginn::Munster));
        if heide {
            // ((military wave 1) the military part's own look)
            crate::militaer::hintergrund(ui, w, h);
            let (pw, ph) = (ui.dp(440).min(w - ui.dp(64)), ui.dp(150).min(h - ui.dp(64)));
            crate::militaer::tafel(ui, [(w - pw) / 2 - ui.dp(16), (h - ph) / 2 - ui.dp(16), pw + ui.dp(32), ph + ui.dp(32)]);
            ui.next_rect_px((w - pw) / 2, (h - ph) / 2, pw, ph);
            ui.box_begin(ID_PANEL, BOX_V, 8);
            ui.heading(1, TS_TITLE, &t("Militär"));
        } else {
            App2::hintergrund(ui, w, h);
            App2::panel(ui, w, h, 440, 170);
            ui.heading(1, TS_TITLE, &t(NAME));
        }
        // ((the region) while it is being made: what of it, how far)
        let land = self.landbau.as_ref().map(|(_, b)| (b.weit.load(core::sync::atomic::Ordering::Relaxed) as f64 / 1000.0, b.was.lock().clone()));
        let p = land.as_ref().map_or(p, |l| l.0 as _);
        match &land {
            Some((_, was)) => ui.text(TS_BODY | TX_WRAP, &format!("{} {} …", t("Das Land entsteht:"), t(was))),
            None if self.vorkampf.is_some() => ui.text(TS_BODY | TX_WRAP, &t("Um die Stadt wurde schon gekämpft: Ihr Zustand wird berechnet …")),
            None if self.lade_stadt.is_some() => ui.text(TS_BODY | TX_WRAP, &t("Die Stadt wird geladen …")),
            None => ui.text(TS_BODY | TX_WRAP, &t(if heide { "Der Übungsplatz wird geladen …" } else { "Gerbersheim wird geladen …" })),
        };
        ui.spacer(10);
        ui.next_size(-1, 0);
        ui.progress(ID_BALKEN, (p * 100.0) as i32, 100);
        if heide {
            ui.box_end();
        } else {
            App2::panel_end(ui);
        }
    }

    /// (2026-12-15) behind the start menu and the loading screen: an evening sky down to a dark ground
    fn hintergrund(ui: &mut Ui, w: i32, h: i32) {
        const OBEN: [f64; 3] = [30.0, 38.0, 62.0];
        const UNTEN: [f64; 3] = [196.0, 128.0, 84.0];
        let n = 48;
        for k in 0..n {
            let u = k as f64 / (n - 1) as f64;
            let c = [0, 1, 2].map(|i| (OBEN[i] + (UNTEN[i] - OBEN[i]) * u * u) as u32);
            ui.draw_color(0xFF00_0000 | c[0] << 16 | c[1] << 8 | c[2]);
            let (a, b) = (h * k / n, h * (k + 1) / n);
            ui.draw_rect(0, a, w, b - a);
        }
    }

    fn speichern(&mut self) {
        if let Some(s) = &self.spiel {
            let ok = plat::write_file(self.datei, &speicher::speichern(s));
            self.hinweis_menu = t(if ok { "Gespeichert." } else { "Das geht nicht." });
        }
    }

    fn laden(&mut self) {
        match plat::read_file(self.datei) {
            Some(b) => self.lade(Beginn::Stand(b)),
            None => self.hinweis_menu = t("Kein Spielstand."),
        }
    }

    /// a saved game's bytes laid over the running game -> whether they could be read
    fn stand_nehmen(&mut self, b: &[u8]) -> bool {
        let Some(s) = self.spiel.as_mut() else { return false };
        match speicher::laden(s, b) {
            Ok(()) => {
                self.vorher = Some(Moment::von(s));
                self.jetzt = self.vorher;
                self.leben = [LebenBild::von(s), LebenBild::von(s)];
                self.hinweis_menu = t("Geladen.");
                true
            }
            Err(_) => {
                self.hinweis_menu = t("Der Spielstand lässt sich nicht lesen.");
                false
            }
        }
    }

    fn pause_umschalten(&mut self) {
        self.zustand = match self.zustand {
            Zustand::Spielen => Zustand::Pause,
            Zustand::Pause => Zustand::Spielen,
            _ => return,
        };
        self.hinweis_menu.clear();
    }

    fn halt(&self, k: u32) -> bool {
        self.tasten.contains(&k)
    }

    /// the input of the next tick from the keys held and the presses since the last
    fn eingabe(&mut self, dt: f64) -> Eingabe {
        // (wave 5) at the bench the same keys work with the hands
        if self.spiel.as_ref().is_some_and(|s| s.am_werk()) {
            return self.bankeingabe(dt);
        }
        self.bank = Bankeingabe::default();
        let ax = |a: bool, b: bool| (a as i32 - b as i32) as f64;
        let p = self.pad;
        let im_auto = self.spiel.as_ref().is_some_and(|s| matches!(s.modus, Modus::ImAuto | Modus::ImPanzer));
        // (Munster: the Tiger's gunner does not drive, the triggers are nothing to him)
        // (nor to a crane's operator, in its cab or beside it on its pads: they telescope the boom)
        let am_kran = self.spiel.as_ref().is_some_and(|s| s.modus == Modus::ImPanzer && s.panzer().is_some_and(|p| p.am_kranhebel()));
        let richtet = am_kran || self.spiel.as_ref().is_some_and(|s| s.platz() == Some(game2_core::panzer::Platz::Richtschuetze));
        // the keys and the pad's left stick (forward is the stick up: its axis is down positive); in the car the triggers
        let mut vor = ax(self.halt(plat::KC_W), self.halt(plat::KC_S));
        let pad_vor = if im_auto && !richtet { p.gas - p.bremse - p.links.1.max(0.0) } else { -p.links.1 };
        if pad_vor.abs() > vor.abs() {
            vor = pad_vor.clamp(-1.0, 1.0);
        }
        let mut seite = ax(self.halt(plat::KC_D), self.halt(plat::KC_A));
        if p.links.0.abs() > seite.abs() {
            seite = p.links.0;
        }
        let rx = p.rechts.0 * p.rechts.0.abs();
        let ry = p.rechts.1 * p.rechts.1.abs();
        let dx = ax(self.halt(plat::KC_RIGHT), self.halt(plat::KC_LEFT)) * DREH_TASTEN * dt + rx * DREH_PAD * dt + self.blick.0;
        let dy = ax(self.halt(plat::KC_DOWN), self.halt(plat::KC_UP)) * DREH_TASTEN * dt + ry * DREH_PAD * dt + self.blick.1;
        let umschalt = self.halt(plat::KC_SHIFT_LEFT) || self.halt(plat::KC_SHIFT_RIGHT);
        let strg = self.halt(plat::KC_CONTROL_LEFT) || self.halt(plat::KC_CONTROL_RIGHT);
        let (rennt, duckt) = lauf_tasten(self.heide, umschalt, strg);
        let laufen = rennt || (!im_auto && (p.links.0 * p.links.0 + p.links.1 * p.links.1) > 0.9);
        // the view held: the right mouse button, the arrows, the right stick (in the car the camera does not swing back)
        let umsehen = self.maus.is_some() || p.rechts != (0.0, 0.0) || [plat::KC_LEFT, plat::KC_RIGHT, plat::KC_UP, plat::KC_DOWN].iter().any(|&k| self.halt(k));
        let bremse = self.halt(plat::KC_SPACE) || p.handbremse;
        // ((military wave 2) on foot the pad's right trigger fires, its left one aims)
        let transporter = self.spiel.as_ref().and_then(|s| s.panzer()).is_some_and(|p| p.laderaum().is_some());
        let halten = (self.gedrueckt || !im_auto && p.gas > 0.5 || transporter && p.haelt) && self.zustand == Zustand::Spielen;
        let mg = self.mg || !im_auto && p.bremse > 0.5 && self.zustand == Zustand::Spielen;
        // ((military round 3) a crane: the left button out, the right one in; 1 and 2 turn what hangs on it)
        let kran = if am_kran && self.zustand == Zustand::Spielen {
            let dreht = ax(self.halt(plat::KC_1), self.halt(plat::KC_1 + 1));
            [ax(self.gedrueckt || p.gas > 0.3, self.mg && !p.mg || p.bremse > 0.3), if dreht != 0.0 { dreht } else { f64::from(p.quer) }]
        } else {
            [0.0; 2]
        };
        let e = Eingabe { vor, seite, laufen, blick_x: dx, blick_y: dy, umsehen, zoom: self.zoom, benutzen: self.benutzen, antwort: self.antwort, weiter: self.weiter, bremse, springen: self.springen && !im_auto, hupe: self.hupe, feuer: self.feuer, mg, platz: self.platz, gefecht: self.gefecht, wechsel: self.wechsel, zuruecksetzen: self.neu_aufstellen, halten, waffe: self.waffe, auf: self.auf, sinken: self.halt(plat::KC_SHIFT_LEFT) || self.halt(plat::KC_C) || p.mg, nebel: self.nebel, arbeit: self.arbeit, kuppeln: self.kuppeln, schnur: im_auto && (self.halt(plat::KC_A + 21) || p.schnur), nachladen: self.nachladen, bank: Bankeingabe::default(), ducken: duckt || self.heide && self.pad_knien, hinlegen: self.heide && self.hinlegen, fernglas: self.heide && self.fernglas, kran };
        self.fernglas = false;
        self.blick = (0.0, 0.0);
        self.zoom = 0.0;
        self.benutzen = false;
        self.springen = false;
        self.weiter = false;
        self.hupe = false;
        self.feuer = false;
        self.platz = None;
        (self.gefecht, self.neu_aufstellen, self.auf, self.waffe, self.wechsel) = (false, false, false, None, 0);
        (self.nebel, self.arbeit, self.kuppeln, self.nachladen, self.hinlegen) = (false, false, false, false, false);
        self.antwort = None;
        e
    }

    /// (military wave 2) the pad's stances on foot on the training area: the right stick pressed kneels and stands up again (from lying:
    /// up onto the knee), the cross down lies down and gets up (as Z; B gets up too, as Space); in the town, in a vehicle, with the map open
    /// nothing, and the kneeling ends
    fn pad_haltung(&mut self, karte_offen: bool) {
        let Some(s) = self.spiel.as_ref().filter(|s| self.heide && s.modus == Modus::ZuFuss && self.zustand == Zustand::Spielen) else {
            self.pad_knien = false;
            return;
        };
        if karte_offen {
            return;
        }
        let liegt = s.haltung() == game2_core::haltung::Haltung::Liegen;
        let (knien, hinlegen) = pad_stand(self.pad.knien, self.pad.kreuz.1 > 0, liegt, self.pad_knien);
        self.pad_knien = knien;
        self.hinlegen |= hinlegen;
    }

    /// (wave 5, klang) the input of the next tick at the bench
    fn bankeingabe(&mut self, dt: f64) -> Eingabe {
        let mut b = core::mem::take(&mut self.bank);
        let ax = |a: bool, b: bool| (a as i32 - b as i32) as f64;
        // W and S, the right stick, the right mouse button turn the device
        let tempo = 1.3 * dt;
        let x = ax(self.halt(plat::KC_RIGHT) && self.halt(plat::KC_SHIFT_LEFT), self.halt(plat::KC_LEFT) && self.halt(plat::KC_SHIFT_LEFT)) + self.pad.rechts.0;
        let y = ax(self.halt(plat::KC_S), self.halt(plat::KC_W)) + self.pad.rechts.1;
        b.drehen = [x * tempo + self.blick.0, y * tempo + self.blick.1];
        self.blick = (0.0, 0.0);
        self.zoom = 0.0;
        (self.benutzen, self.weiter, self.hupe, self.antwort) = (false, false, false, None);
        Eingabe { bank: b, ..Eingabe::default() }
    }

    /// (wave 5, klang) a key pressed at the bench -> it was one of the bench's
    fn banktaste(&mut self, code: u32) -> bool {
        match code {
            plat::KC_E | plat::KC_ENTER | plat::KC_SPACE => self.bank.tun = true,
            plat::KC_D | plat::KC_RIGHT | plat::KC_DOWN => self.bank.weiter = 1,
            plat::KC_A | plat::KC_LEFT | plat::KC_UP => self.bank.weiter = -1,
            plat::KC_Q => self.bank.schublade = true,
            plat::KC_F => self.bank.aufziehen = true,
            c if (plat::KC_1..plat::KC_1 + 5).contains(&c) => self.bank.werkzeug = Some((c - plat::KC_1) as u8),
            _ => return false,
        }
        true
    }

    /// (wave 5, klang) the pointer and the pad at the bench, once a frame
    fn bank_bild(&mut self, inp: &UiInput, h: i32, w: i32) {
        let links = inp.btn & (1 << BTN_LEFT) != 0;
        let neu = links && !self.links;
        self.links = links;
        let Some(s) = self.spiel.as_ref().filter(|s| s.am_werk()) else { return };
        // the pointer over the picture: where it points as tangents (the vertical half is the view's)
        let moved = (inp.x, inp.y) != self.bank_zeiger;
        self.bank_zeiger = (inp.x, inp.y);
        let l = self.bank_leiste;
        let leiste = inp.x >= l[0] && inp.y >= l[1] && inp.x < l[0] + l[2] && inp.y < l[1] + l[3];
        let drin = inp.x >= 0 && inp.y >= 0 && inp.x < w && inp.y < h && !leiste;
        if drin && (neu || moved && self.maus.is_none() && !links) {
            let t = physics::math::sin(0.5 * game2_core::reparatur::BLICKFELD) / physics::math::cos(0.5 * game2_core::reparatur::BLICKFELD);
            let k = 2.0 * t / h.max(1) as f64;
            self.bank.zeiger = Some([(inp.x as f64 - 0.5 * w as f64) * k, (0.5 * h as f64 - inp.y as f64) * k]);
            self.bank.tun |= neu;
        }
        // the pad: the cross or the left stick pushed once
        let p = self.pad;
        let jetzt = s.werkbank.as_ref().map_or(0, |b| b.werkzeug);
        if p.weiter != 0 {
            self.bank.weiter = p.weiter.signum();
        }
        let gedrueckt = p.links.0.abs() > 0.5;
        if gedrueckt && !self.knueppel {
            self.bank.weiter = if p.links.0 > 0.0 { 1 } else { -1 };
        }
        self.knueppel = gedrueckt;
        if p.werkzeug != 0 {
            let n = WERKZEUGE.len() as i32;
            self.bank.werkzeug = Some((jetzt as i32 + p.werkzeug as i32).rem_euclid(n) as u8);
        }
        self.bank.schublade |= p.schublade;
        self.bank.verlassen |= p.auf;
        self.bank.aufziehen |= p.aufziehen;
        self.bank.tun |= p.benutzen;
    }

    /// (before wave 5, S33) a look at the world on the disk (`--beobachten`): a new bake is taken over, its line shown and
    /// written to the console
    fn schauen(&mut self, now: u64) {
        if self.schau.is_none_or(|t| now < t) {
            return;
        }
        self.schau = Some(now + SCHAU_US);
        let mut sz = self.szene.borrow_mut();
        if sz.nachsehen() {
            let alt = self.welt.as_ref().map(|w| w.ausdehnung());
            self.welt = sz.welt.clone();
            if self.welt.as_ref().map(|w| w.ausdehnung()) != alt {
                // (the walls around the world and the floor in its gaps are put up with the game)
                crate::out("die Welt reicht jetzt anders weit: ihr Rand gilt ab dem nächsten neuen Spiel\n");
            }
        }
        for z in sz.zeilen() {
            crate::out(&format!("{z}\n"));
            self.zeile = (z, now + ZEILE_US);
        }
    }

    /// the cells' events into the game's collision
    fn streamen(&mut self) {
        let Some(s) = self.spiel.as_mut() else { return };
        let fokus = self.zuschauer.as_ref().and_then(|z| z.fokus()).unwrap_or_else(|| s.fernblick());
        let ev = self.szene.borrow_mut().streamen(fokus);
        if ev.is_empty() {
            return;
        }
        ereignisse(&ev, &self.szene.borrow(), &mut self.zk, &mut s.sim);
    }

    /// the frame's picture from the last two ticks
    fn bild(&mut self, dt: f64) {
        let Some(s) = &self.spiel else { return };
        let (Some(a), Some(b)) = (self.vorher, self.jetzt) else { return };
        let k = (self.akku / DT).clamp(0.0, 1.0);
        {
            let sz = self.szene.borrow();
            self.gang.step(sz.gang_takt(), if s.modus == Modus::ZuFuss { s.tempo() } else { 0.0 }, dt);
            // (not for the few ticks over a step's edge)
            self.gang.fliegt(s.modus == Modus::ZuFuss && s.luft > 2, dt);
            for g in self.leute_gang.iter_mut() {
                g.step(sz.gang_takt(), 0.0, dt);
            }
            if s.karte.is_some() {
                self.soldat.step(sz.soldat_schritt(), &crate::szene::soldatbild(s), dt);
            }
        }
        let himmel = self.himmel();
        let mut sz = self.szene.borrow_mut();
        let bild: &mut Bild = &mut sz.bild;
        bild.setzen(s, &a, &b, k, self.gang, &self.leute_gang);
        bild.soldat_setzen(s, self.soldat);
        (bild.zeit, bild.wetter) = himmel;
        zwischenbild(bild, s, (&a, &b, k), &self.leben, self.kam_rest, self.blick);
    }

    /// (the region) its map is open and the pointer is the map's
    fn landkarte_zeiger(&self) -> bool {
        self.landkarte.offen && self.heide && self.zustand == Zustand::Spielen && self.spiel.as_ref().is_some_and(crate::feuerkarte::zeiger)
    }

    /// (S36) the pointer is the game's while it plays, so that the view follows the mouse: caught when the game runs in the
    /// window in front, free in every menu, in a dialog, at the bench.  The platform lets it go by itself with Esc and with the
    /// window losing the focus: then the game pauses.  A script's run plays the lock (lib/ui, headless) and never touches the
    /// system's pointer; one with a real window catches nothing.  `neu`: the first pass of a frame, only there it is asked for (a
    /// change of the lock lays the window out again); the mouse's way is taken in every pass, it is given once
    fn fangen(&mut self, ui: &mut Ui, aktiv: bool, neu: bool) {
        let frei = self.ohne_fang || self.scripted && !ui.headless();
        let spielt = self.zustand == Zustand::Spielen && !self.spielerkarte.offen && !self.landkarte_zeiger() && !self.zwischen.notizbuch && self.spiel.as_ref().is_some_and(|s| s.gespraech.is_none() && s.werkbank.as_ref().is_none_or(|w| !w.an));
        let will = !frei && aktiv && (spielt || self.zustand == Zustand::Zuschauen);
        if !will {
            // (a window that goes away from the front may lose the lock first, and the free camera ends with it as with Esc: the game waits then too)
            if self.gefangen || !frei && self.last_us < self.zuschau_aus + 400_000 {
                self.gefangen = false;
                ui.pointer_lock(false);
                // (the window is no longer in front: the game waits)
                if !aktiv && self.zustand == Zustand::Spielen {
                    self.zustand = Zustand::Pause;
                }
            }
            return;
        }
        if !self.gefangen {
            if !neu {
                return;
            }
            match ui.pointer_lock(true) {
                PointerLock::Unsupported | PointerLock::Refused => self.ohne_fang = true,
                _ => self.gefangen = true,
            }
            return;
        }
        match ui.pointer_lock_state() {
            PointerLock::Locked => {
                let (dx, dy) = ui.pointer_motion();
                let k = DREH_ZAEHLER * self.maus_tempo as f64 / 100.0;
                self.blick.0 += dx * k;
                self.blick.1 += dy * k;
            }
            PointerLock::Pending => {}
            // (Esc, or the window went away from the front)
            _ => {
                self.gefangen = false;
                self.esc = self.ver;
                if self.zustand == Zustand::Zuschauen {
                    self.zuschau_ende();
                    return;
                }
                self.zustand = Zustand::Pause;
                self.hinweis_menu.clear();
            }
        }
    }

    /// (scripts) the figure at a place, the camera at a point
    fn stelle(&mut self, ort: Vec3, ziel: Vec3) {
        let Some(s) = self.spiel.as_mut() else { return };
        if s.modus == Modus::ImAuto {
            s.aussteigen();
        }
        s.figur = physics::CharacterState::new(ort);
        s.kamera_setzen();
        let (gier, nick) = s.blick_auf(ziel);
        s.kamera.yaw = gier;
        s.kamera.pitch = nick;
        s.gier = gier;
        s.kamera_setzen();
        s.gespraech = None;
        self.vorher = Some(Moment::von(s));
        self.jetzt = self.vorher;
    }

    fn panel(ui: &mut Ui, w: i32, h: i32, pw: i32, ph: i32) {
        let edge = ui.dp(16);
        let (pw, ph) = (ui.dp(pw).min(w - 2 * edge).max(1), ui.dp(ph).min(h - 2 * edge).max(1));
        let (x, y) = ((w - pw) / 2, (h - ph) / 2);
        ui.draw_color(0xE61C_2230);
        ui.draw_rrect(x - edge, y - edge, pw + 2 * edge, ph + 2 * edge, ui.dp(14));
        ui.next_rect_px(x, y, pw, ph);
        ui.scroll_begin(ID_ROLL, SC_V | BOX_V);
        ui.next_size(-1, 0);
        ui.box_begin(ID_PANEL, BOX_V, 8);
    }

    fn panel_end(ui: &mut Ui) {
        ui.box_end();
        ui.scroll_end();
    }

    pub(crate) fn knopf(ui: &mut Ui, id: u32, label: &str) -> bool {
        ui.next_size(-1, 0);
        ui.button(id, label) & EV_ACT != 0
    }

    /// (wave 5, klang) a button of a menu, heard when it is pressed
    fn menueknopf(&mut self, ui: &mut Ui, id: u32, label: &str) -> bool {
        let j = App2::knopf(ui, id, label);
        if j {
            self.klang.klick();
        }
        j
    }

    /// (S36) how fast the view follows the mouse, kept when it changes
    fn maustempo(&mut self, ui: &mut Ui) {
        ui.text(TS_CAPTION, &format!("{}: {} %", t("Maus"), self.maus_tempo));
        ui.next_size(-1, 0);
        let mut v = self.maus_tempo;
        ui.slider(ID_MAUS, &mut v, &Range::new(10, 400, 10, 0));
        if v != self.maus_tempo {
            self.maus_tempo = v;
            plat::write_file(self.mausdatei, format!("tempo={v}\n").as_bytes());
        }
    }

    /// (wave 5, klang) the volumes: all, the town around, the noises; heard at once, kept when let go
    fn lautstaerken(&mut self, ui: &mut Ui) {
        let mut v = self.klang.vol;
        let mut fest = false;
        for (k, (name, x)) in [("Lautstärke", &mut v.gesamt), ("Umgebung", &mut v.umgebung), ("Geräusche", &mut v.geraeusche)].into_iter().enumerate() {
            let wert = if *x == 0 { t("stumm") } else { format!("{} %", *x) };
            ui.text(TS_CAPTION, &format!("{}: {}", t(name), wert));
            ui.next_size(-1, 0);
            fest |= ui.slider(ID_LAUT + k as u32, x, &Range::new(0, 100, 5, 0)) & EV_COMMIT != 0;
        }
        if v != self.klang.vol {
            self.klang.vol = v;
            fest = true;
        }
        if fest {
            self.klang.klick();
            plat::write_file(self.klangdatei, self.klang.einstellungen().as_bytes());
        }
    }

    /// (wave 5, the story) the story is told in this world: the whole town, with its life
    fn erzaehlt(&self) -> bool {
        self.welt.as_ref().is_some_and(|w| w.ganze_stadt(&self.orte) && w.hat_modell("bahn")) && !crate::flag("--ohne-leben")
    }

    fn menu_start(&mut self, ui: &mut Ui, w: i32, h: i32) {
        App2::panel(ui, w, h, 440, 500);
        ui.heading(1, TS_TITLE, &t(NAME));
        ui.text(TS_BODY | TX_WRAP, &t("Eine Kleinstadt im Sommer 1912"));
        ui.spacer(8);
        if self.menueknopf(ui, ID_NEU, &t("Neues Spiel")) {
            self.lade(Beginn::Neu);
        }
        // (wave 5, the story) where it is told: the same without the train
        if self.erzaehlt() && self.menueknopf(ui, ID_MARKT, &t("Neues Spiel ohne die Ankunft")) {
            self.lade(Beginn::Markt);
        }
        if self.welt.as_ref().is_some_and(|w| w.munster.is_some()) && self.menueknopf(ui, ID_MUNSTER, &t("Militär")) {
            self.militaer_oeffnen();
        }
        if self.menueknopf(ui, ID_LADEN, &t("Spiel laden")) {
            self.laden();
        }
        if self.menueknopf(ui, ID_ENDE, &t("Beenden")) {
            ui.quit();
        }
        ui.spacer(6);
        ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, &t("W A S D gehen, Umschalt laufen, Leertaste springen, Maus oder Pfeile: umsehen, E benutzen, Esc Pause"));
        ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, &t("Im Wagen: W Gas, S Bremse und rückwärts, A D lenken, Leertaste Handbremse, H Hupe, E aussteigen"));
        if !self.hinweis_menu.is_empty() {
            ui.text(TS_CAPTION | TX_WRAP, &self.hinweis_menu.clone());
        }
        App2::panel_end(ui);
    }

    fn menu_pause(&mut self, ui: &mut Ui, w: i32, h: i32) {
        App2::panel(ui, w, h, 360, if self.heide { 704 } else { 624 });
        ui.heading(1, TS_TITLE, &t("Pause"));
        ui.spacer(6);
        if self.menueknopf(ui, ID_WEITER, &t("Weiterspielen")) {
            self.zustand = Zustand::Spielen;
            ui.focus(ID_VIEW);
        }
        if self.menueknopf(ui, spectator::ID_KNOPF, &t("Spectator Cam")) {
            self.zuschauen(ui);
        }
        if !self.heide && self.menueknopf(ui, ID_SPEICHERN, &t("Speichern")) {
            self.speichern();
        }
        if self.menueknopf(ui, ID_LADEN2, &t("Laden")) {
            self.laden();
        }
        // (engine wave 1) the training area's time of day and weather: each press the next one, seen at once behind the menu
        if self.heide {
            // ((the region) with a night, heaped clouds, a grey sky and storms)
            let land = self.szene_land.is_some();
            let (z, w) = self.himmel();
            let nach = |ist: usize, n: usize| (ist + 1) % n;
            if self.menueknopf(ui, ID_TAGESZEIT, &format!("{}: {}", t("Tageszeit"), t(z.name()))) {
                if land {
                    self.land_zeit.0 = Tageszeit::LAND[nach(z as usize, Tageszeit::LAND.len())];
                } else {
                    self.heide_zeit.0 = Tageszeit::ALLE[nach(z as usize, Tageszeit::ALLE.len())];
                }
            }
            if self.menueknopf(ui, ID_WETTER, &format!("{}: {}", t("Wetter"), t(w.name()))) {
                if land {
                    self.land_zeit.1 = Wetter::LAND[nach(Wetter::LAND.iter().position(|x| *x == w).unwrap_or(0), Wetter::LAND.len())];
                } else {
                    self.heide_zeit.1 = Wetter::ALLE[nach(w as usize, Wetter::ALLE.len())];
                }
            }
        }
        ui.spacer(4);
        self.maustempo(ui);
        self.lautstaerken(ui);
        ui.spacer(4);
        if self.menueknopf(ui, ID_MENU, &t(if self.heide { "Militär-Menü" } else { "Hauptmenü" })) {
            self.runde_merken();
            self.spiel = None;
            if self.heide { self.militaer_oeffnen() } else { self.zustand = Zustand::Start }
        }
        if self.menueknopf(ui, ID_ENDE2, &t("Beenden")) {
            ui.quit();
        }
        if !self.hinweis_menu.is_empty() {
            ui.text(TS_CAPTION | TX_WRAP, &self.hinweis_menu.clone());
        }
        App2::panel_end(ui);
    }

    /// a block of lines on a dark plate at (x, y) (anchored by ax: 0 left, 1 centre, 2 right), as text widgets (the
    /// scripts' `expect text:` sees them); the first line strong
    pub(crate) fn block(ui: &mut Ui, x: i32, y: i32, ax: u8, zeilen: &[String], stark: bool) {
        if zeilen.is_empty() {
            return;
        }
        let lh = ui.dp(22);
        let pad = ui.dp(10);
        let bw = zeilen.iter().enumerate().map(|(i, z)| crate::zwischen::breite(ui, z, ui.dp(15), if i == 0 && stark { ui::FONT_SEMI } else { ui::FONT_REG })).max().unwrap_or(0) + 2 * pad + ui.dp(4);
        let bh = zeilen.len() as i32 * lh + 2 * pad - ui.dp(4);
        let x0 = match ax {
            0 => x,
            1 => x - bw / 2,
            _ => x - bw,
        };
        ui.draw_color(0xB01A_1E28);
        ui.draw_rrect(x0, y, bw, bh, ui.dp(8));
        for (i, z) in zeilen.iter().enumerate() {
            ui.next_rect_px(x0 + pad, y + pad + i as i32 * lh, bw - 2 * pad, lh);
            ui.text(if i == 0 && stark { TS_BODY_STRONG } else { TS_BODY }, z);
        }
    }

    fn hud(&mut self, ui: &mut Ui, w: i32, h: i32) {
        let Some(s) = &self.spiel else { return };
        let m = ui.dp(16);
        // (wave 5, the story) a cutscene has the picture to itself
        if self.zwischen.zeichnen(ui, w, h, s) {
            return;
        }
        // (at the bench its own: bank_hud)
        if s.am_werk() {
            return;
        }
        // (Munster) the training area has its own display (ecken.rs)
        if s.karte.is_some() {
            self.munster_hud(ui, w, h);
            return;
        }
        let mut unter_auftrag = m;
        if !self.zwischen.liest(s) {
        // the money and the pockets
        let mut links = alloc::vec![geld(s.geld())];
        for (name, n) in s.inventar() {
            links.push(if n > 1 { format!("{} × {}", n, t(&name)) } else { t(&name) });
        }
        App2::block(ui, m, m, 0, &links, true);
        // the quest (beside the street's name in the middle)
        if let Some((titel, schritt)) = s.auftrag() {
            let mut z = alloc::vec![t(&titel)];
            z.extend(crate::zwischen::umbruch(ui, &t(&schritt), ui.dp(15), ui::FONT_REG, w / 2 - m - ui.dp(130)));
            if s.kapitel.is_some() {
                z.push(format!("[N]  {}", t("Notizbuch")));
            }
            unter_auftrag += z.len() as i32 * ui.dp(22) + ui.dp(24);
            App2::block(ui, w - m, m, 2, &z, true);
        }
        }
        // (wave 5, part 2) the errands, the passenger, the way
        let plan = self.stadtplan.plan();
        crate::fahrten_hud::zeichnen(ui, w, h, s, &plan, &mut self.fahrten_merk, unter_auftrag);
        // the car's speed and gear
        let unten = h - m - ui.dp(44);
        if s.modus == Modus::ImAuto {
            let kmh = (s.auto_tempo().abs() * 3.6 + 0.5) as i64;
            let gang = match s.wagen.gang {
                -1 => t("rückwärts"),
                0 => t("Leerlauf"),
                g => crate::texte::fuell(&t("Gang {}"), &[format!("{g}")]),
            };
            App2::block(ui, m, unten, 0, &[format!("{}  ·  {}", crate::texte::fuell(&t("{} km/h"), &[format!("{kmh}")]), gang)], true);
        }
        // the message and the hint
        if let Some(me) = &s.meldung {
            // (above the hint; while a dialog's box covers the bottom, at the top)
            let y = if s.gespraech.is_some() { m } else { unten - ui.dp(56) };
            App2::block(ui, w / 2, y, 1, &meldung(&me.text, &me.werte).split('\n').map(String::from).collect::<Vec<_>>(), false);
        }
        if s.gespraech.is_none() {
            if let Some(hw) = &s.hinweis {
                App2::block(ui, w / 2, unten, 1, &[format!("[E]  {}", t(&hw.text))], true);
            }
        }
        if !self.szene.borrow().bereit() {
            App2::block(ui, w / 2, h / 2, 1, &[t("Die Stadt wird geladen …")], true);
        }
        // (a script's run only: where the camera looks and whether the pointer is hidden there, for tests/kamera.uis; not a
        // text of the game, not translated)
        if self.scripted {
            let zeiger = if ui.cursor_at(self.zeiger.0, self.zeiger.1) == CUR_NONE || self.gefangen { "Zeiger: verborgen" } else { "Zeiger: sichtbar" };
            App2::block(ui, w - m, unten, 2, &[String::from(kamera_lage(s)), String::from(zeiger)], false);
        }
    }

    /// (Munster) the training area's display; under the open map and in the pause nothing of it
    fn munster_hud(&mut self, ui: &mut Ui, w: i32, h: i32) {
        let Some(s) = &self.spiel else { return };
        if self.scripted {
            // (told to the scripts without a word in the picture)
            let zeiger = if ui.cursor_at(self.zeiger.0, self.zeiger.1) == CUR_NONE || self.gefangen { "Zeiger: verborgen" } else { "Zeiger: sichtbar" };
            for z in [String::from(kamera_lage(s)), String::from(zeiger)].into_iter().chain(crate::pegasus_hud::skript(s)) {
                ui.sem_rect(K_TEXT, 0, [0, 0, w, h], Some(&z), 0);
            }
        }
        if self.spielerkarte.offen || self.zustand != Zustand::Spielen {
            return;
        }
        let sz = self.szene.borrow();
        if !sz.bereit() {
            App2::block(ui, w / 2, h / 2, 1, &[t("Das Gelände wird geladen …")], true);
        }
        let u = crate::ecken::Umfeld {
            s,
            welt: self.welt.as_deref(),
            karte: &mut self.spielerkarte,
            sicht: &sz.bild.ansicht,
            fov: sz.bild.fov,
            stand: sz.bild.leben.gefecht.meiner(),
            hand: &sz.bild.leben.waffe,
            meldung: s.meldung.as_ref().map(|me| meldung(&me.text, &me.werte)),
            pad: self.pad_zuletzt,
            tab: self.tasten.contains(&plat::KC_TAB),
            warten: self.scripted,
        };
        // ((military wave 3) through the field glasses, on foot and at an observer's place: under everything else)
        crate::fernglas_hud::zeichnen(ui, &mut self.fernglasbild, w, h, s, &sz.bild.leben.waffe.glas, &sz.bild.ansicht, sz.bild.fov);
        self.ecken.zeichnen(ui, w, h, u);
        crate::land_hud::fahrt(ui, w, h, s);
        crate::land_hud::zeichnen(ui, w, h, s);
    }

    /// (wave 5, klang) the bench: the tools and the drawers at the bottom, what is wanted, a line at the chosen part, the spare
    /// parts' notes at their fields
    fn bank_hud(&mut self, ui: &mut Ui, w: i32, h: i32) {
        let Some(s) = self.spiel.as_ref() else { return };
        let Some(b) = s.werkbank.as_ref().filter(|b| b.an) else { return };
        let (Some(a), Some(g)) = (&b.arbeit, b.geraet()) else { return };
        let sicht = self.szene.borrow();
        let bank = game2_core::reparatur::bank_iso(&s.orte);
        // a point of the bench in the picture (px)
        let (v, fov) = (sicht.bild.ansicht, sicht.bild.fov);
        let punkt = |p: Vec3| -> Option<(i32, i32)> {
            let d = bank.transform_point(p) - v.eye;
            let z = d.dot(v.forward);
            let (sn, cs) = physics::math::sincos(0.5 * fov);
            let k = 0.5 * h as f64 * cs / sn / z;
            (z > 0.05).then(|| ((0.5 * w as f64 + d.dot(v.right()) * k) as i32, (0.5 * h as f64 - d.dot(v.up) * k) as i32))
        };
        let m = ui.dp(16);
        let komma = |x: f64| {
            let n = (x * 10.0 + 0.5) as i64;
            if n % 10 == 0 { format!("{}", n / 10) } else { format!("{}{}{}", n / 10, if ui::i18n::language_code() == "de" { "," } else { "." }, n % 10) }
        };
        // what is wanted
        if let Some(f) = b.gesucht().map(|f| &g.fehler[f as usize]) {
            let z = f.zettel[0];
            let gesucht = crate::texte::fuell(&t("Gesucht: {}"), &[t(&f.ersatz)]);
            App2::block(ui, m, m, 0, &[gesucht, crate::texte::fuell(&t(&f.form), &[komma(z[0]), komma(z[1])])], true);
        } else {
            let offen: Vec<String> = a.fehler.iter().enumerate().filter(|(k, f)| a.gefunden & (1 << k) != 0 && g.fehler[**f as usize].art == Schaden::Schmutz && a.teile[g.fehler[**f as usize].teil as usize].schmutz > 0).map(|(_, f)| t(&g.fehler[*f as usize].befund)).collect();
            App2::block(ui, m, m, 0, &[&[t(&g.name)][..], &offen[..]].concat(), true);
        }
        // the notes at the fields of the spare parts
        if let Some(f) = a.faecher {
            let x = &g.fehler[f.fehler as usize];
            for k in 0..geraete::FAECHER {
                let z = x.zettel[f.lage[k] as usize];
                // (right of the part that lies there)
                let r = (g.teile[x.teil as usize].r * g.mass).max(0.026);
                if let Some((px, py)) = punkt(game2_core::reparatur::fach(k as u8) + Vec3::new(r + 0.005, 0.0, 0.0)) {
                    App2::block(ui, px, py - ui.dp(19), 0, &[format!("{} · {}", komma(z[0]), komma(z[1]))], b.wahl == Wahl::Fach(k as u8));
                }
            }
        }
        // the chosen thing: its name, what one does with it, the tool
        let teil = |i: u8| t(&g.teile[i as usize].name);
        let mit = |i: u8| format!("[E]  {}", t(["mit der Hand", "mit dem Schraubenzieher", "mit der Pinzette", "mit der Zange", "mit dem Pinsel"][g.teile[i as usize].werkzeug as usize % 5]));
        let zeilen: Vec<String> = match b.anweisung() {
            Anweisung::Nichts => Vec::new(),
            Anweisung::Heraus(i) => vec![format!("{}: {}", teil(i), t("herausnehmen")), mit(i)],
            Anweisung::Hinein(i) => vec![format!("{}: {}", teil(i), t("einsetzen")), mit(i)],
            Anweisung::Buersten(i) => vec![format!("{}: {}", teil(i), t("abbürsten")), format!("[E]  {}", t("mit dem Pinsel"))],
            Anweisung::Verdeckt(k) => vec![crate::texte::fuell(&t("Darüber liegt noch: {}"), &[teil(k)])],
            Anweisung::Fehlt(k) => vec![crate::texte::fuell(&t("Erst gehört an seinen Platz: {}"), &[teil(k)])],
            Anweisung::Ersatz(i) => vec![teil(i), format!("[Q]  {}", t("Neues Teil aus den Schubladen"))],
            Anweisung::Nehmen(_) => vec![format!("[E]  {}", t("Dieses Teil nehmen"))],
            Anweisung::Aufziehen => vec![format!("[E]  {}", t("Aufziehen"))],
        };
        if !zeilen.is_empty() && b.tut.is_none() {
            let wo = match b.wahl {
                Wahl::Teil(i) => b.teil_lage(i).map(|l| l.ort),
                Wahl::Fach(k) => Some(game2_core::reparatur::fach(k) + Vec3::new(0.02, 0.0, 0.0)),
                _ => None,
            };
            match wo.and_then(punkt) {
                // (beside it, towards the middle of the picture's width, never outside)
                Some((x, y)) => App2::block(ui, (x + ui.dp(34)).clamp(m, w - ui.dp(330)), (y - ui.dp(26)).clamp(ui.dp(90), h - ui.dp(190)), 0, &zeilen, true),
                None => App2::block(ui, w / 2, h - ui.dp(150), 1, &zeilen, true),
            }
        }
        // the message over the buttons
        let unten = h - m - ui.dp(40);
        if let Some(me) = &s.meldung {
            App2::block(ui, w / 2, unten - ui.dp(56), 1, &meldung(&me.text, &me.werte).split('\n').map(String::from).collect::<Vec<_>>(), false);
        }
        let hand = b.werkzeug;
        drop(sicht);
        // the tools, the drawers, getting up
        let namen: Vec<String> = WERKZEUGE.iter().enumerate().map(|(i, n)| format!("{} {}", i + 1, t(n))).chain([format!("Q {}", t("Schubladen")), format!("F {}", t("Aufziehen")), format!("Esc {}", t("Aufstehen"))]).collect();
        let breit: Vec<i32> = namen.iter().map(|n| text_w(n, ui.dp(15)) + ui.dp(30)).collect();
        let ganz = breit.iter().sum::<i32>() + ui.dp(6) * (breit.len() as i32 - 1);
        let mut x = ((w - ganz) / 2).max(ui.dp(4));
        ui.draw_color(0xC01A_1E28);
        self.bank_leiste = [x - ui.dp(8), unten - ui.dp(6), ganz + ui.dp(16), ui.dp(44)];
        ui.draw_rrect(x - ui.dp(8), unten - ui.dp(6), ganz + ui.dp(16), ui.dp(44), ui.dp(8));
        for (i, n) in namen.iter().enumerate() {
            ui.next_rect_px(x, unten, breit[i], ui.dp(32));
            if i == hand as usize {
                // (the one in the hand)
                ui.draw_color(0xFF4C_C2FF);
                ui.draw_rrect(x, unten + ui.dp(34), breit[i], ui.dp(3), ui.dp(1));
            }
            if ui.button(ID_BANK + i as u32, n) & EV_ACT != 0 {
                match i {
                    0..=4 => self.bank.werkzeug = Some(i as u8),
                    5 => self.bank.schublade = true,
                    6 => self.bank.aufziehen = true,
                    _ => self.bank.verlassen = true,
                }
                ui.focus(ID_VIEW);
            }
            x += breit[i] + ui.dp(6);
        }
        // (a script's run only: the bench's state, for tests/werkbank.uis; not a text of the game, not translated)
        if self.scripted {
            if let Some(b) = self.spiel.as_ref().and_then(|s| s.werkbank.as_ref()) {
                let drin = b.arbeit.as_ref().map_or(0, |a| a.teile.iter().filter(|t| t.wo == game2_core::reparatur::Wo::Drin).count());
                App2::block(ui, w - m, m, 2, &[format!("Werkbank: {} Teile drin, {}", drin, if b.lauf.is_some() { "läuft" } else if b.tut.is_some() { "beschäftigt" } else { "bereit" })], false);
            }
        }
    }

    /// the dialog: the line or the answers in a box at the bottom
    fn gespraech(&mut self, ui: &mut Ui, w: i32, h: i32) {
        let Some(g) = self.spiel.as_ref().and_then(|s| s.gespraech.as_ref()) else { return };
        let anzeige = g.anzeige.clone();
        let edge = ui.dp(16);
        let pw = (w - 4 * edge).min(ui.dp(760));
        // (as high as its rows: the name, the line and "Weiter", or the answers)
        let zeilen = match &anzeige {
            Anzeige::Zeile { .. } => 3,
            Anzeige::Wahl(a) => a.len().max(1) as i32,
        };
        let ph = (ui.dp(16) + zeilen * ui.dp(38)).min(h / 2);
        let (x, y) = ((w - pw) / 2, h - ph - 2 * edge);
        ui.draw_color(0xEE1A_1E28);
        ui.draw_rrect(x - edge, y - edge, pw + 2 * edge, ph + 2 * edge, ui.dp(12));
        ui.next_rect_px(x, y, pw, ph);
        ui.box_begin(ID_PANEL + 1, BOX_V, 6);
        match anzeige {
            Anzeige::Zeile { sprecher, text } => {
                ui.text(TS_BODY_STRONG, &t(&sprecher));
                // (the quotation marks of the language: „…“ in German, “…” in English)
                let (auf, zu) = if ui::i18n::language_code() == "de" { ("„", "“") } else { ("“", "”") };
                // (what a thing shows is told, not said)
                let (auf, zu) = if crate::zwischen::erzaehlt(&sprecher) { ("", "") } else { (auf, zu) };
                ui.text(TS_BODY | TX_WRAP, &format!("{auf}{}{zu}", t(&text)));
                ui.spacer(4);
                if App2::knopf(ui, ID_ANTWORT, &format!("{}  [E]", t("Weiter"))) {
                    self.weiter = true;
                    ui.focus(ID_VIEW);
                }
            }
            Anzeige::Wahl(a) => {
                for (i, txt) in a.iter().enumerate() {
                    if App2::knopf(ui, ID_ANTWORT + 1 + i as u32, &format!("{}. {}", i + 1, t(txt))) {
                        self.antwort = Some(i as u8);
                        ui.focus(ID_VIEW);
                    }
                }
            }
        }
        ui.box_end();
    }
}

/// (scripts) the soldier's stance and how fast he goes
fn soldat_lage(s: &Spiel) -> &'static str {
    use game2_core::haltung::Haltung;
    let v = s.figur.velocity;
    let tempo = Vec3::new(v.x, 0.0, v.z).length();
    match s.haltung() {
        _ if s.modus != Modus::ZuFuss => "Soldat: sitzt",
        Haltung::Stehen if tempo > 3.0 => "Soldat: rennt",
        Haltung::Stehen if tempo > 0.5 => "Soldat: geht",
        Haltung::Stehen => "Soldat: steht",
        Haltung::Hocken if tempo > 0.5 => "Soldat: geht geduckt",
        Haltung::Hocken => "Soldat: kniet",
        Haltung::Liegen => "Soldat: liegt",
    }
}

/// (scripts) where the camera looks: on foot behind the figure (within 15 degrees of its facing), turned to its right or
/// left, or so near that the figure is hidden; in the car behind it or turned away
fn kamera_lage(s: &Spiel) -> &'static str {
    match s.modus {
        Modus::ZuFuss if s.kamera_nah => "Kamera: nah",
        Modus::ZuFuss => {
            let d = game::camera::wrap_angle(s.kamera.yaw - s.gier);
            if d.abs() < 0.26 {
                "Kamera: hinter der Figur"
            } else if d < 0.0 {
                "Kamera: rechts"
            } else {
                "Kamera: links"
            }
        }
        Modus::ImAuto => {
            let d = game::camera::wrap_angle(s.kamera.yaw - game2_core::spiel::gier_von_iso(&s.auto_lage()));
            if d.abs() < 0.05 { "Kamera: hinter dem Wagen" } else { "Kamera: frei" }
        }
        Modus::ImPanzer => "Kamera: Panzer",
    }
}

/// the collision's events into the game, in their order (a swapped block is a Hide and a Show: between two ticks)
pub fn ereignisse(ev: &[CellEvent], sz: &Szene, zk: &mut Zellkoerper, sim: &mut physics::Simulation) {
    let Some(st) = sz.strom.as_ref() else { return };
    for e in ev {
        match e {
            CellEvent::Show(id) => {
                if let Some(c) = st.koll.cell(*id) {
                    zk.zeigen(*id, &c.bodies, sim);
                }
            }
            CellEvent::Hide(id) => {
                zk.verbergen(*id, sim);
            }
            CellEvent::Failed(..) => {}
        }
    }
}

/// a game begins with the blocks that are in already (a game before it loaded them): their collision into it
pub fn beginnen(sz: &Szene, zk: &mut Zellkoerper, sim: &mut physics::Simulation) {
    let Some(st) = sz.strom.as_ref() else { return };
    for id in st.koll.live() {
        if let Some(c) = st.koll.cell(id) {
            zk.zeigen(id, &c.bodies, sim);
        }
    }
}

/// a key's place (plat::KC_*): its code, or where the platform or a script gives none, from its virtual key (letters,
/// digits, Esc, Enter, Space, the arrows, Shift)
fn taste(k: &KeyEvent) -> u32 {
    if k.code != 0 {
        return k.code;
    }
    match k.vk {
        v @ 0x41..=0x5A => plat::KC_A + (v - 0x41),
        v @ 0x31..=0x39 => plat::KC_1 + (v - 0x31),
        VK_ESCAPE => plat::KC_ESCAPE,
        VK_RETURN => plat::KC_ENTER,
        VK_SPACE => plat::KC_SPACE,
        VK_TAB => plat::KC_TAB,
        VK_LEFT => plat::KC_LEFT,
        VK_RIGHT => plat::KC_RIGHT,
        VK_UP => plat::KC_UP,
        VK_DOWN => plat::KC_DOWN,
        VK_SHIFT => plat::KC_SHIFT_LEFT,
        VK_CONTROL => plat::KC_CONTROL_LEFT,
        VK_PRIOR => plat::KC_PAGE_UP,
        VK_NEXT => plat::KC_PAGE_DOWN,
        v if (VK_F1..VK_F1 + 4).contains(&v) => plat::KC_F1 + (v - VK_F1),
        _ => 0,
    }
}

pub fn text(ui: &mut Ui, x: i32, y: i32, s: &str, px: i32, bold: bool, color: u32) {
    // (a shadow under the text keeps it readable on every background)
    ui.draw_color(0xA000_0000);
    ui.draw_text(x + 1, y + 1, s, ((px as u32) << 16) | if bold { FONT_BOLD } else { FONT_REG });
    ui.draw_color(color);
    ui.draw_text(x, y, s, ((px as u32) << 16) | if bold { FONT_BOLD } else { FONT_REG });
}

/// an estimate of a text's width (to centre and align it right)
pub fn text_w(s: &str, px: i32) -> i32 {
    (s.chars().count() as f64 * px as f64 * 0.55) as i32
}

/// (2026-12-16) how often the display's clock is asked for (us)
const ANZEIGE_US: u64 = 500_000;

/// the picture between two ticks (a, b, k: 0 the first, 1 the second), after Bild::setzen: the life, the view with what the mouse turned and no
/// tick has taken yet (`blick`), less what the last tick turned by itself (`rest`), a shot's kick.  (bewegung.rs draws the same offscreen)
pub(crate) fn zwischenbild(bild: &mut Bild, s: &Spiel, (a, b, k): (&Moment, &Moment, f64), leben: &[LebenBild; 2], rest: [f64; 2], blick: (f64, f64)) {
    bild.leben = LebenBild::zwischen(&leben[0], &leben[1], k);
    // (wave 5, the story) a cutscene: who is not in it is not in the picture
    if s.kapitel.as_ref().is_some_and(|k| !k.held_sichtbar()) {
        bild.figur = None;
    }
    // ((S36) the view turns with the mouse at once, not a tick later: what the next tick will take is in this frame's picture
    // already; not at the bench and on the way there, its camera is its own)
    let jet = s.modus == Modus::ImPanzer && s.panzer().is_some_and(|p| p.jet().is_some());
    // (a drone's camera turns with its head, in its own time: drohnenflug.rs)
    let innen = s.platz().is_some_and(|p| p != game2_core::panzer::Platz::Kommandant) || jet || s.drohnen.steuert.is_some();
    if s.werkbank.as_ref().is_none_or(|w| !w.an && w.blende <= 0.0) && s.gespraech.is_none() && !innen && !s.im_film() {
        let mut kam = s.kamera;
        kam.yaw -= rest[0] * (1.0 - k);
        kam.pitch -= rest[1] * (1.0 - k);
        kam.look(blick.0, blick.1);
        // ((military wave 2) with the weapon in the hands: its recoil, through the sight its sway)
        bild.ansicht = Moment::blick(a, b, k, kam.yaw, kam.pitch).0;
    }
    // (Munster) a heavy gun's shot pushes the picture once, a blow on the armour and an explosion near by too.  ((2026-12-23, the user: with
    // every shot the whole picture wobbles) It swung to and fro for up to a second, at 9 to 11 times a second and by up to forty pixels,
    // and the eye jumped 22 cm back at once: now one push that rises and dies away, small, the same between two ticks as at them)
    let vor = DT * (1.0 - k);
    let mut stoss = 0.0f64;
    if let Some(g) = &s.gefecht {
        for (p, i) in g.panzer.iter().zip(0..) {
            if let Some(u) = p.schaden.ende.filter(|u| u.knall && u.seit > 0.6 && u.seit < 1.5) {
                let d = (p.lage(&s.sim).pos - bild.ansicht.eye).length();
                stoss = stoss.max(ruck(u.seit - 0.6 - vor) * (14.0 / d.max(6.0)).min(1.6));
            }
            if let Some(m) = g.meldung.as_ref().filter(|m| m.auf_mich && i == g.mein && s.modus == Modus::ImPanzer) {
                stoss = stoss.max(1.1 * ruck(g.uhr.saturating_sub(m.takt) as f64 * DT - vor));
            }
        }
    }
    if stoss > 0.0 {
        let v = bild.ansicht;
        let k = 0.006 * stoss / if innen { 2.0 } else { 1.0 };
        bild.ansicht.forward = (v.forward + v.up * k).normalize_or_zero();
    }
    // (the region) it runs against a car, a wall, a fence: the view nods once
    if let Some((seit, stark)) = s.panzer().filter(|_| s.modus == Modus::ImPanzer).and_then(|p| p.anstoss) {
        let v = bild.ansicht;
        let a = stark * ruck((seit - vor) * 0.75);
        bild.ansicht.forward = (v.forward - v.up * (0.011 * a / if innen { 2.0 } else { 1.0 })).normalize_or_zero();
        bild.ansicht.eye = v.eye + v.forward * (0.05 * a);
    }
    // (an automatic cannon's shots follow each other faster than a push dies away: the picture stands still, the barrel shows them)
    let schwer = |p: &game2_core::panzer::Stand| p.schuss.is_some_and(|x| x.kaliber >= 60.0 && x.flug == game2_core::waffen::Flug::Geschoss);
    if let Some(p) = bild.leben.gefecht.meiner().copied().filter(|p| s.modus == Modus::ImPanzer && schwer(p)) {
        let a = ruck(p.seit) / if innen { p.zoom.max(1.0) } else { 1.0 };
        let v = bild.ansicht;
        bild.ansicht.forward = (v.forward + v.up * (0.004 * a)).normalize_or_zero();
        bild.ansicht.eye = v.eye - v.forward * (0.06 * a);
    }
}

/// a push `t` seconds after a blow: 0 at the blow, 1 after 0.07 s, a tenth after 0.4 s, never below 0
pub(crate) fn ruck(t: f64) -> f64 {
    let x = t.max(0.0) / 0.07;
    let q = 2.0 * x / (1.0 + x * x);
    q * q
}

impl App2 {
    /// (2026-12-23, mitschnitt.rs) game2 --mitschnitt: the game begun and played by itself
    fn mitschneiden(&mut self, ui: &mut Ui, dt: f64) {
        let Some(r) = self.regie.as_mut() else { return };
        self.ohne_fang = true;
        if !r.begonnen {
            if self.zustand == Zustand::Start {
                r.begonnen = true;
                self.lade(if crate::flag("--stadt") { Beginn::Neu } else { Beginn::Munster });
            }
            return;
        }
        if self.zustand != Zustand::Spielen || !self.szene.borrow().bereit() {
            return;
        }
        let vorher = r.uhr;
        r.uhr += dt;
        let neu = vorher < 0.0 && r.uhr >= 0.0;
        if vorher <= -4.0 {
            if let Some(s) = self.spiel.as_mut() {
                crate::mitschnitt::hinstellen(s);
                (self.vorher, self.jetzt) = (Some(Moment::von(s)), Some(Moment::von(s)));
            }
        }
        let Some(p) = r.jetzt() else { return };
        let mut sz = self.szene.borrow_mut();
        let Some(m) = sz.mitschnitt.as_mut() else { return };
        m.phase = (r.uhr >= p.ab).then_some(r.phase);
        if neu {
            self.waffe = Some(if p.waffe { 0 } else { 2 });
        }
        if r.uhr >= p.dauer && m.fertig(r.phase) {
            (r.phase, r.uhr, m.phase) = (r.phase + 1, 0.0, None);
            match r.jetzt() {
                Some(p) => self.waffe = Some(if p.waffe { 0 } else { 2 }),
                None => {
                    m.schreiben();
                    ui.quit();
                }
            }
            return;
        }
        drop(sz);
        self.tasten.clear();
        for (an, k) in [(p.vor > 0.0, plat::KC_W), (p.seite > 0.0, plat::KC_D), (p.laufen, plat::KC_SHIFT_LEFT)] {
            if an {
                self.tasten.push(k);
            }
        }
        self.blick.0 += p.grad.to_radians() * dt;
    }

    /// (2026-12-16) the seconds from the last picture to this one (0: no picture is due now, or another pass of the same frame): a
    /// picture shows the moment its refresh of the display is seen at, and the game goes from one such moment to the next
    /// (takt.rs).  A script's run has no display: its own clock, a picture a frame, as ever
    fn takten(&mut self, ui: &Ui, now_us: u64) -> f64 {
        let t = if ui.headless() {
            now_us
        } else {
            if now_us >= self.anzeige {
                self.anzeige = now_us + ANZEIGE_US;
                plat::precise_wait(true);
                let (periode, moment) = display();
                self.uhr.anzeige(periode, moment);
            }
            {
                let mut sz = self.szene.borrow_mut();
                let kosten = core::mem::take(&mut sz.kosten);
                for k in &kosten {
                    self.uhr.gebraucht_mit(k.cpu, k.gpu, k.spiel, k.takte);
                    if let Some(m) = sz.mitschnitt.as_mut() {
                        m.takt(now_us, k, &self.uhr);
                    }
                }
            }
            let Some(t) = self.uhr.faellig(now_us) else { return 0.0 };
            let mut sz = self.szene.borrow_mut();
            (sz.begonnen, sz.spielzeit) = (plat::time_us(), (0.0, 0));
            crate::stoppuhr::beginn();
            crate::stoppuhr::probe();
            t
        };
        let dt = if self.gesehen == 0 { 0.0 } else { (t.saturating_sub(self.gesehen) as f64 * 1e-6).min(0.25) };
        self.gesehen = t;
        dt
    }
}

/// (2026-12-16) the display the window is on: a refresh in us, the moment of one (0: not known).  The compositor's clock where it is
/// this display's, else what the system says about the monitor
pub fn display() -> (f64, f64) {
    let r = plat::win_get_rect(0).unwrap_or([0; 4]);
    let hz = plat::screen::monitor_at(r[0] + r[2] / 2, r[1] + r[3] / 2).map_or(0.0, |m| m.refresh_mhz as f64 / 1000.0);
    let von_hz = if hz > 1.0 { 1e6 / hz } else { 1e6 / 60.0 };
    match plat::refresh_clock() {
        Some(c) if hz <= 1.0 || (c.period_us - von_hz).abs() < 0.02 * von_hz => (c.period_us, c.at_us as f64),
        _ => (von_hz, 0.0),
    }
}

impl App for App2 {
    fn frame(&mut self, ui: &mut Ui) {
        let (w, h) = (ui.fb().w, ui.fb().h);
        let now_us = plat::task::now_us();
        // (the first pass of a frame, not the further ones of its layout)
        let neu = now_us != self.last_us;
        self.last_us = now_us;
        let dt = self.takten(ui, now_us);
        // (what wakes the window between two pictures, the mouse for one, draws none)
        let faellig = dt > 0.0 || ui.headless();
        if faellig {
            self.ver = self.ver.wrapping_add(1);
        }
        let drawn = self.szene.borrow().stats.frames;
        if now_us >= self.rate.0 + 500_000 {
            self.rate = (now_us, drawn, drawn.saturating_sub(self.rate.1) as f64 * 1e6 / now_us.saturating_sub(self.rate.0).max(1) as f64);
        }
        ui.next_rect_px(0, 0, w, h);
        ui.next_flags(HB_KEYS);
        ui.canvas_label("Spiel");
        // (S20) the right button held turns the view: the pointer is hidden, as this window's own cursor over the game
        // (the view's hit box shows CUR_NONE; outside the window and over other windows the system's cursor is theirs), only
        // while the game plays and the window is the active one; on release (and when the window loses the focus, which
        // releases the buttons) it shows again.  Never captured, clipped or locked
        let aktiv = ui.headless() || plat::window_state() & plat::WST_ACTIVE != 0;
        if (self.maus.is_some() || self.gefangen) && aktiv && matches!(self.zustand, Zustand::Spielen | Zustand::Zuschauen) {
            ui.cursor_next(CUR_NONE);
        }
        // ((2026-12-15) the start menu shows no town: nothing of it is loaded before a game begins)
        self.mitschneiden(ui, if faellig { dt } else { 0.0 });
        let menue = matches!(self.zustand, Zustand::Start | Zustand::Militaer);
        let inp = if menue { UiInput::default() } else { ui.gpu_view(ID_VIEW, &self.szene, self.ver).clone() };
        if self.zustand == Zustand::Start {
            App2::hintergrund(ui, w, h);
        }
        // ((military wave 1) the player's map: only on the training area, only while it plays)
        let karte_offen = self.spielerkarte.offen && self.heide && self.zustand == Zustand::Spielen || self.landkarte_zeiger();
        self.zeiger = (inp.x, inp.y);
        // the keys while the view has the focus
        if inp.ev & EV_FOCUS != 0 {
            while let Some(k) = ui.key_event_take() {
                let code = taste(&k);
                if k.down {
                    self.pad_zuletzt = false;
                    if !self.tasten.contains(&code) {
                        self.tasten.push(code);
                    }
                    if self.zustand == Zustand::Zuschauen {
                        if !k.repeat {
                            self.zuschau_taste(code);
                        }
                        continue;
                    }
                    // (wave 5) at the bench: its keys, Esc gets up
                    if self.zustand == Zustand::Spielen && self.spiel.as_ref().is_some_and(|s| s.am_werk()) {
                        if code == plat::KC_ESCAPE && !k.repeat {
                            self.bank.verlassen = true;
                            self.esc = self.ver;
                        } else {
                            self.banktaste(code);
                        }
                        continue;
                    }
                    // ((military wave 1) M opens and closes the map, Esc closes it; while it is open + - and 1 to 4 are its own)
                    if self.heide && self.zustand == Zustand::Spielen && !k.repeat {
                        // ((the region) away from the area in the west, or high over it, M is the land's map)
                        if (code == plat::KC_M || code == plat::KC_ESCAPE) && self.landkarte.offen {
                            self.landkarte.offen = false;
                            self.esc = self.ver;
                            continue;
                        }
                        if self.landkarte.offen {
                            if let Some(s) = self.spiel.as_mut() {
                                let ihre = self.landkarte.taste(code, k.ch, s);
                                // (at a loading ramp: the train goes)
                                if self.landkarte.ab.take().is_some_and(|z| s.bahn_fahren(z)) {
                                    self.landkarte.offen = false;
                                }
                                if ihre {
                                    continue;
                                }
                            }
                        }
                        if code == plat::KC_M && !self.spielerkarte.offen {
                            if let Some(s) = self.spiel.as_ref().filter(|s| landkarte_soll(s)) {
                                self.landkarte.oeffnen(s);
                                self.esc = self.ver;
                                continue;
                            }
                        }
                        if code == plat::KC_M || code == plat::KC_ESCAPE && self.spielerkarte.offen {
                            if self.spielerkarte.offen {
                                self.spielerkarte.offen = false;
                                // ((the region) M once more: the whole land)
                                if let Some(s) = self.spiel.as_ref().filter(|s| code == plat::KC_M && s.karte.as_ref().is_some_and(|k| k.gelaende.land.is_some())) {
                                    self.landkarte.oeffnen(s);
                                }
                            } else if let Some(s) = &self.spiel {
                                self.spielerkarte.oeffnen(s);
                            }
                            self.esc = self.ver;
                            continue;
                        }
                        if self.spielerkarte.offen && self.spielerkarte.taste(code, k.ch) {
                            continue;
                        }
                    }
                    // (wave 5, the story) the notebook: N, while it is open every key is its own
                    if self.zustand == Zustand::Spielen && !self.heide && !k.repeat && self.zwischen.taste(code, self.spiel.as_ref()) {
                        // (one paper at a time)
                        self.stadtplan.offen &= !self.zwischen.notizbuch;
                        self.esc = self.ver;
                        continue;
                    }
                    // ((wave 5, part 2) in the town M unfolds the plan, M or Esc folds it)
                    if !self.heide && self.zustand == Zustand::Spielen && !k.repeat && (code == plat::KC_M || code == plat::KC_ESCAPE && self.stadtplan.offen) {
                        self.stadtplan.offen = !self.stadtplan.offen;
                        self.esc = self.ver;
                        continue;
                    }
                    if !k.repeat {
                        match code {
                            plat::KC_ESCAPE => {
                                self.pause_umschalten();
                                self.esc = self.ver;
                            }
                            plat::KC_E => {
                                let zeile = self.spiel.as_ref().and_then(|s| s.gespraech.as_ref()).is_some_and(|g| matches!(g.anzeige, Anzeige::Zeile { .. }));
                                if zeile { self.weiter = true } else { self.benutzen = true }
                            }
                            // (Space: on foot the jump, in the car the handbrake, a dialog's line read)
                            plat::KC_SPACE => {
                                self.weiter = true;
                                self.springen = true;
                            }
                            plat::KC_ENTER => self.weiter = true,
                            plat::KC_H => self.hupe = true,
                            plat::KC_F => self.feuer = true,
                            plat::KC_F1 => self.platz = Some(0),
                            plat::KC_F2 => self.platz = Some(1),
                            plat::KC_F3 => self.platz = Some(2),
                            plat::KC_F4 => self.platz = Some(3),
                            plat::KC_G => self.gefecht = true,
                            plat::KC_PAGE_DOWN => self.wechsel = 1,
                            plat::KC_PAGE_UP => self.wechsel = -1,
                            plat::KC_R => self.neu_aufstellen = true,
                            plat::KC_T => self.auf = true,
                            c if c == plat::KC_A + 23 => self.nebel = true,
                            c if c == plat::KC_A + 1 => self.arbeit = true,
                            c if c == plat::KC_A + 21 => self.kuppeln = true,
                            c if self.heide && liege_taste(c, k.ch) => self.hinlegen = true,
                            // ((military wave 3) N: the field glasses)
                            c if c == plat::KC_A + 13 => self.fernglas = self.heide,
                            c if (plat::KC_1..plat::KC_1 + 9).contains(&c) => {
                                self.antwort = Some((c - plat::KC_1) as u8);
                                self.waffe = self.antwort;
                            }
                            _ => {}
                        }
                    }
                } else {
                    // (Windows tells nothing of the first of two Shifts let go: with the second both are up)
                    let shift = [plat::KC_SHIFT_LEFT, plat::KC_SHIFT_RIGHT];
                    self.tasten.retain(|c| *c != code && !(shift.contains(&code) && shift.contains(c)));
                }
            }
        } else if self.regie.is_none() {
            self.tasten.clear();
        }
        // the mouse: caught, it turns the view (S36); where the platform cannot catch it and at the bench the right button held
        // turns it; the wheel zooms
        self.fangen(ui, aktiv, neu);
        // (Munster: in the Tiger the right button is the machine gun)
        let im_panzer = self.zustand != Zustand::Zuschauen && self.spiel.as_ref().is_some_and(|s| s.modus == Modus::ImPanzer);
        if inp.btn & (1 << BTN_RIGHT) != 0 && !self.gefangen && !im_panzer && !karte_offen {
            if let Some((x0, y0)) = self.maus {
                self.blick.0 += (inp.x - x0) as f64 * DREH_MAUS;
                self.blick.1 += (inp.y - y0) as f64 * DREH_MAUS;
            }
            self.maus = Some((inp.x, inp.y));
        } else {
            self.maus = None;
        }
        // (macOS turns the wheel sideways while Shift is held, up is left there: who runs changes his weapon with it all the same)
        let seitwaerts = inp.wheel_y == 0 && (self.halt(plat::KC_SHIFT_LEFT) || self.halt(plat::KC_SHIFT_RIGHT));
        let rad = if seitwaerts { -inp.wheel_x } else { inp.wheel_y };
        if rad != 0 && !karte_offen {
            self.zoom += rad as f64 / 120.0;
        }
        // the first pad (synthetic in a script's run: `pad ...`): A uses or goes on, Start pauses, the rest in eingabe()
        self.pad = pad_lesen(ui.gamepads());
        self.pad_zuletzt = (self.pad_zuletzt || self.pad.beruehrt()) && inp.btn == 0 && self.blick == (0.0, 0.0);
        self.pad_da = ui.gamepads().iter().any(|p| p.connected && p.mapped);
        if self.zustand == Zustand::Zuschauen {
            self.zuschau_pad();
        }
        // ((military wave 1) Back opens and closes the map; while it is open the pad moves it, B closes it, A sets a marker, X the next kind)
        if self.heide && self.zustand == Zustand::Spielen && (self.pad.zurueck || karte_offen && self.pad.auf) {
            if self.spielerkarte.offen || self.landkarte.offen {
                (self.spielerkarte.offen, self.landkarte.offen) = (false, false);
            } else if let Some(s) = &self.spiel {
                self.spielerkarte.oeffnen(s);
            }
            self.pad.auf = false;
            self.pad.springen = false;
        }
        if !self.heide && self.zustand == Zustand::Spielen && self.pad.zurueck {
            if self.zwischen.notizbuch {
                self.zwischen.notizbuch = false;
            } else {
                self.stadtplan.offen = !self.stadtplan.offen;
            }
        }
        // (wave 5, the story) the cross's upper end: the notebook
        if !self.heide && self.zustand == Zustand::Spielen && self.pad.kreuz.1 < 0 {
            self.zwischen.umschalten(self.spiel.as_ref());
            self.stadtplan.offen &= !self.zwischen.notizbuch;
        }
        if self.landkarte_zeiger() {
            self.landkarte.feuer.eingabe(&inp);
        }
        if karte_offen && self.spielerkarte.offen {
            let p = self.pad;
            self.spielerkarte.eingabe(&inp, p.rechts, p.zoom, p.benutzen, p.schublade, dt, ui.dp(100) as f64 / 100.0);
            // (the Pegasus: the autopilot's way laid on the map)
            if let (Some((o, form)), Some(s)) = (self.spielerkarte.bahn.take(), self.spiel.as_mut()) {
                s.bahn_legen(o, form);
            }
            (self.pad.benutzen, self.pad.schublade, self.pad.zoom, self.pad.feuer, self.pad.mg, self.pad.rechts) = (false, false, 0, false, false, (0.0, 0.0));
        }
        if self.zustand == Zustand::Spielen && self.pad.benutzen {
            let zeile = self.spiel.as_ref().and_then(|s| s.gespraech.as_ref()).is_some_and(|g| matches!(g.anzeige, Anzeige::Zeile { .. }));
            if zeile { self.weiter = true } else { self.benutzen = true }
        }
        self.hupe |= self.pad.hupe && self.zustand == Zustand::Spielen;
        // (Munster: a vehicle there has no horn: Y is V, the hook, the ramp, the autopilot; the cross to the sides the next weapon or joint, the
        // sticks pressed X and T)
        if self.heide && self.zustand == Zustand::Spielen && !karte_offen {
            // (the left stick pressed: T, or the field glasses where they are at hand and nothing there has a door, a ramp or side boards)
            if let Some(s) = self.spiel.as_ref().filter(|_| self.pad.tuer) {
                let glas = pad_glas(s);
                self.fernglas |= glas;
                self.auf |= !glas;
            }
            if let Some(p) = self.spiel.as_ref().filter(|s| s.modus == Modus::ImPanzer).and_then(|s| s.panzer()) {
                // (Y in one that swims: ready for the water, unless there is something at its hook)
                if self.spiel.as_ref().is_some_and(crate::tasten::schwimmknopf) {
                    self.hinlegen |= self.pad.hupe;
                } else {
                    self.kuppeln |= self.pad.hupe;
                }
                self.nebel |= self.pad.knien;
                let (n, jetzt) = if p.arbeitet { (p.arme().len(), p.griff) } else { (p.waffen.len(), p.wahl) };
                // (a scout car has one weapon: the cross to the sides sends its mast up and down)
                self.arbeit |= self.pad.kreuz.0 != 0 && p.mast.is_some();
                if self.pad.kreuz.0 != 0 && n > 1 {
                    self.waffe = Some((jetzt as i32 + i32::from(self.pad.kreuz.0)).rem_euclid(n as i32) as u8);
                }
            }
        }
        // ((military wave 2) on foot on the training area the pad's Y is the next weapon, as the wheel)
        if self.pad.hupe && self.zustand == Zustand::Spielen && self.spiel.as_ref().is_some_and(|s| s.modus == Modus::ZuFuss && s.schuetze.is_some()) {
            self.zoom -= 1.0;
        }
        // (Munster) the left button fires, a press a shot; not the one that closed a menu
        let gedrueckt = inp.btn & (1 << BTN_LEFT) != 0 && !karte_offen;
        self.feuer |= self.zustand == Zustand::Spielen && (self.pad.feuer || gedrueckt && !self.abzug);
        // ((military wave 2) held only while it was pressed over the game, not the press that closed a menu)
        self.gedrueckt = gedrueckt && (self.gedrueckt || !self.abzug);
        self.gedrueckt |= self.zustand == Zustand::Spielen && self.regie.as_ref().and_then(|r| r.jetzt()).is_some_and(|p| p.feuer);
        self.abzug = gedrueckt || self.zustand != Zustand::Spielen || karte_offen;
        if self.zustand == Zustand::Spielen && !karte_offen && self.pad.schublade && self.spiel.as_ref().is_some_and(|s| s.modus == Modus::ZuFuss) {
            self.nachladen = true;
        }
        // the right one is the machine gun, held; the pad: the left shoulder, X the next seat, up and down the sight
        self.mg = self.zustand == Zustand::Spielen && (inp.btn & (1 << BTN_RIGHT) != 0 && !karte_offen || self.pad.mg);
        if let Some(p) = self.spiel.as_ref().and_then(|s| s.platz()) {
            if self.pad.schublade {
                let n = 3 + u8::from(self.spiel.as_ref().and_then(|s| s.panzer()).is_some_and(|q| q.hat_platz(game2_core::panzer::Platz::Beobachter)));
                self.platz = Some((p.nr() as u8 + 1) % n);
            }
            self.zoom += self.pad.zoom as f64;
        }
        if self.zustand == Zustand::Spielen {
            self.bank_bild(&inp, h, w);
        }
        if self.pad.pause && matches!(self.zustand, Zustand::Spielen | Zustand::Pause) {
            self.pause_umschalten();
        }
        self.springen |= self.zustand == Zustand::Spielen && self.pad.springen;
        self.pad_haltung(karte_offen);
        self.schauen(now_us);
        if self.zustand == Zustand::Laden && dt > 0.0 {
            self.laden_bild(now_us);
        }
        // the game: cells around it, then its ticks from the clock (none while the cells around it are not in)
        if self.zustand == Zustand::Laden {
            self.bild(0.0);
        } else if self.spiel.is_some() && self.zustand != Zustand::Start && faellig {
            crate::stoppuhr::runde("a.eingang");
            self.streamen();
            crate::stoppuhr::runde("a.streamen");
            let bereit = self.szene.borrow().bereit();
            if self.zustand == Zustand::Spielen && bereit && !self.zwischen.notizbuch {
                self.akku += dt;
                let ab = plat::time_us();
                let mut n = 0;
                let (nass, dunkel) = self.strasse();
                while self.akku >= DT && n < 8 {
                    let maus = self.blick;
                    let e = self.eingabe(DT);
                    if let Some(s) = self.spiel.as_mut() {
                        // ((S36) what turns the view besides the mouse (the keys, the pad, the swing back behind the car, the tram in
                        // a curve) comes with the tick: the picture takes it between two ticks like every movement)
                        let mut soll = s.kamera;
                        // (what the road and the drivers of the region's cars know of the sky)
                        (s.gefahren.nass, s.gefahren.dunkel) = (nass, dunkel);
                        crate::stoppuhr::weiter();
                        s.tick(&e);
                        crate::stoppuhr::runde("SPIELSCHRITT");
                        soll.look(maus.0, maus.1);
                        self.kam_rest = [game::camera::wrap_angle(s.kamera.yaw - soll.yaw), s.kamera.pitch - soll.pitch];
                        self.vorher = self.jetzt;
                        self.jetzt = Some(Moment::von(s));
                        self.leben.swap(0, 1);
                        self.leben[1] = LebenBild::von(s);
                        // (wave 5, the story) the camera jumped: no picture between here and there
                        if s.kapitel.as_ref().is_some_and(|k| k.schnitt) {
                            self.vorher = self.jetzt;
                            self.leben[0] = self.leben[1].clone();
                        }
                        crate::stoppuhr::runde("a.leben_von");
                        self.gehoert.nimm(s);
                    }
                    self.akku -= DT;
                    n += 1;
                }
                // (takt.rs: a picture sooner has fewer of them to play)
                self.szene.borrow_mut().spielzeit = (plat::time_us().saturating_sub(ab) as f64, n);
                if n == 8 {
                    self.akku = 0.0;
                }
                // ((military round 3) a new best result on the infantry's range)
                let datei = self.bestwerte();
                if let Some(b) = self.spiel.as_mut().and_then(|s| s.karte.as_mut()).map(|k| &mut k.schiessbahn).filter(|b| b.merken) {
                    b.merken = false;
                    plat::write_file(datei, crate::schiessbahn_hud::schreiben(b).as_bytes());
                }
            }
            if self.zustand == Zustand::Zuschauen {
                self.bild(0.0);
                self.zuschau_bild(dt);
            } else {
                crate::stoppuhr::runde("a.gehoert");
                self.bild(dt);
            }
            crate::stoppuhr::runde("a.zwischenbild");
        }
        // (wave 5) what there is to hear, from where the picture is seen
        let ohr = self.szene.borrow().bild.ansicht;
        let r = Rahmen { laeuft: self.zustand == Zustand::Spielen && aktiv, abend: self.himmel().0.abends(), ohr, gang: (self.gang.phase, self.gang.tempo) };
        self.klang.bild(self.spiel.as_ref(), &r, dt, &mut self.gehoert);
        crate::stoppuhr::runde("a.klang");
        ui.timer(TIMER_FRAME, if ui.headless() { 1 } else { self.uhr.warten(now_us) });
        // ((S33) what --beobachten says; not a text of the game, not translated)
        if !self.zeile.0.is_empty() && now_us < self.zeile.1 {
            App2::block(ui, w / 2, ui.dp(16), 1, &[self.zeile.0.clone()], false);
        }
        match self.zustand {
            Zustand::Start => self.menu_start(ui, w, h),
            Zustand::Militaer => self.militaer_bild(ui, w, h),
            Zustand::Laden => self.lade_schirm(ui, w, h),
            Zustand::Spielen => {
                self.hud(ui, w, h);
                self.bank_hud(ui, w, h);
                self.gespraech(ui, w, h);
                if let Some(s) = &self.spiel {
                    self.zwischen.buch(ui, w, h, s);
                }
                if self.landkarte.offen && self.heide {
                    // (fire asked for on it: what came of that stands there in the next frame)
                    if let (Some((o, m)), Some(s)) = (self.landkarte.feuer.los.take(), self.spiel.as_mut()) {
                        let r = s.feuer_anfordern(o, m);
                        self.landkarte.feuer.antwort(r);
                    }
                    if let Some(s) = self.spiel.as_ref() {
                        self.landkarte.zeichnen(ui, w, h, s);
                    }
                }
                if self.spielerkarte.offen && self.heide {
                    if let (Some(s), Some(g)) = (self.spiel.as_ref(), self.gelaende.clone()) {
                        if self.spielerkarte.zeichnen(ui, &mut self.ecken.lager, self.pad_zuletzt, w, h, s, &g, self.scripted) {
                            self.spielerkarte.offen = false;
                            ui.focus(ID_VIEW);
                        }
                    }
                }
                if let Some(s) = self.spiel.as_ref().filter(|s| self.stadtplan.offen && s.karte.is_none()) {
                    self.stadtplan.zeichnen(ui, w, h, s, crate::fahrten_hud::ziel(s));
                }
            }
            Zustand::Pause => {
                self.hud(ui, w, h);
                self.menu_pause(ui, w, h);
            }
            Zustand::Zuschauen => self.zuschau_hud(ui, w, h),
        }
        crate::stoppuhr::runde("a.hud");
        if self.scripted {
            if let Some(s) = &self.spiel {
                for z in spectator::lage(s, self.zuschauer.as_ref()) {
                    ui.sem_rect(K_TEXT, 0, [0, 0, w, h], Some(&z), 0);
                }
            }
        }
        // (a script's run only, tests/munster/tasten.uis: the soldier's stance and pace, the weapon in his hand, whether Ctrl+Q ended the
        // game; told without a word in the picture)
        if self.scripted && self.heide {
            if let Some(s) = &self.spiel {
                let hand = s.schuetze.as_ref().and_then(|x| x.waffe()).map_or("leer", |w| w.datei);
                ui.sem_rect(K_TEXT, 0, [0, 0, w, h], Some(soldat_lage(s)), 0);
                ui.sem_rect(K_TEXT, 0, [0, 0, w, h], Some(&format!("Hand: {hand}")), 0);
                ui.sem_rect(K_TEXT, 0, [0, 0, w, h], Some(if s.glas.am_auge() { "Fernglas: am Auge" } else { "Fernglas: weg" }), 0);
                if let Some((p, m)) = s.panzer().filter(|_| s.modus == Modus::ImPanzer).and_then(|p| Some((p, p.mast.as_ref()?))) {
                    let stand = if p.mast_aus() > 0.99 { "Mast: draußen" } else if p.mast_aus() < 0.01 { "Mast: drin" } else { "Mast: unterwegs" };
                    ui.sem_rect(K_TEXT, 0, [0, 0, w, h], Some(stand), 0);
                    ui.sem_rect(K_TEXT, 0, [0, 0, w, h], Some(if m.waerme { "Mastkopf: Wärmebild" } else { "Mastkopf: Tagbild" }), 0);
                }
                ui.sem_rect(K_TEXT, 0, [0, 0, w, h], Some(if self.beendet { "Spiel: beendet" } else { "Spiel: läuft" }), 0);
            }
        }
        // a menu that opens takes the focus (Tab and Enter work), back in the game the view
        if self.zustand != self.shown {
            self.shown = self.zustand;
            match self.zustand {
                Zustand::Start => ui.focus_quiet(ID_NEU),
                Zustand::Militaer => ui.focus_quiet(crate::militaer::ID_STARTEN),
                Zustand::Laden => {}
                Zustand::Pause => ui.focus_quiet(ID_WEITER),
                Zustand::Spielen | Zustand::Zuschauen => ui.focus_quiet(ID_VIEW),
            }
        }
        if let Some(f) = self.szene.borrow().fehler.clone() {
            text(ui, 12, h - 30, &f, 14, false, 0xFFFF_8080);
        }
    }

    fn command(&mut self, ui: &mut Ui, id: u32, arg: u32) -> bool {
        match id {
            // (Ctrl crouches, and Q is beside W: while it plays Ctrl+Q ends nothing, wherever the focus is; in the menus it does)
            CMD_QUIT if matches!(self.zustand, Zustand::Spielen | Zustand::Zuschauen) => {}
            CMD_QUIT => {
                self.beendet = true;
                ui.quit();
            }
            // (another window has the keyboard and gets the key's release: nothing stays held; with the map open the game goes on meanwhile)
            UIC_ACTIVE if arg == 0 => self.tasten.clear(),
            CMD_LINDNER | CMD_TUER | CMD_AUTO | CMD_WERKBANK | CMD_PANZER if self.scripted => {
                if self.spiel.is_none() {
                    self.neues_spiel();
                }
                self.beginn = None;
                let o = self.orte.clone();
                let w = &o.werkstatt;
                match id {
                    CMD_LINDNER => {
                        let p = o.leute.iter().find(|p| p.name == "lindner").map_or(Vec3::ZERO, |p| p.ort.ort);
                        let von = p + (o.start.ort - p).normalize_or_zero() * 1.3;
                        self.stelle(Vec3::new(von.x, p.y, von.z), p + Vec3::new(0.0, 1.45, 0.0));
                    }
                    CMD_TUER => self.stelle(w.welt(Vec3::new(4.15, 0.0, 1.6)), w.welt(Vec3::new(4.15, 1.4, 0.0))),
                    CMD_PANZER => {
                        let steht = self.spiel.as_ref().and_then(|s| s.gefecht.as_ref()).and_then(|g| {
                            let mut alle = g.panzer.iter().filter(|p| p.bau.art.nr() == arg as usize % 1000);
                            let p = if arg < 1000 { alle.next() } else { alle.next_back() }?;
                            Some((g.aufstellung[p.nr].1, p.bau.halb.x + if p.bau.art == Art::C5 { 2.1 } else { 1.6 }))
                        });
                        if let Some(((o, g), weit)) = steht {
                            let (s, c) = physics::math::sincos(g);
                            self.stelle(o + Vec3::new(c, 0.0, -s) * weit, o + Vec3::new(0.0, 1.4, 0.0));
                        }
                    }
                    CMD_AUTO => {
                        let a = o.auto;
                        let (s, c) = physics::math::sincos(a.gier);
                        let p = a.ort + Vec3::new(c, 0.0, -s) * 1.3 - Vec3::new(-s, 0.0, -c) * 1.0;
                        self.stelle(p, a.ort + Vec3::new(0.0, 0.9, 0.0));
                    }
                    _ => {
                        if let Some(s) = self.spiel.as_mut() {
                            s.tuer.aufgeschlossen = true;
                            s.tuer.offen = true;
                        }
                        self.stelle(w.welt(Vec3::new(6.2, 0.28, -3.95)), w.welt(Vec3::new(7.0, 1.35, -3.95)));
                    }
                }
                self.zustand = Zustand::Spielen;
                ui.focus(ID_VIEW);
            }
            CMD_KAPITEL if self.scripted => {
                if let Some((p, blick)) = self.spiel.as_ref().and_then(|s| crate::zwischen::platz(s, arg as usize)) {
                    self.stelle(p, blick);
                }
                ui.focus(ID_VIEW);
            }
            CMD_GESCHICHTE if self.scripted => {
                if let Some(s) = self.spiel.as_mut() {
                    crate::zwischen::zustand(s, arg);
                }
                ui.focus(ID_VIEW);
            }
            CMD_FAHRT if self.scripted => {
                if let Some((p, ziel)) = self.spiel.as_mut().and_then(|s| s.fahrten_vor(arg)) {
                    self.stelle(p, ziel);
                }
                ui.focus(ID_VIEW);
            }
            CMD_BAHN if self.scripted => {
                let ziel = self.spiel.as_ref().and_then(|s| s.karte.as_ref()).and_then(|k| k.scheiben.get(arg as usize).map(|z| (z.ort, k.gelaende.ort(z.ort.x + 5.0, game2_core::munster::BAHN_Z))));
                if let Some((z, von)) = ziel {
                    let mitte = z + Vec3::new(0.0, 1.2, 0.0);
                    self.stelle(von + Vec3::new(0.0, 0.05, 0.0), mitte);
                    if let Some(s) = self.spiel.as_mut() {
                        (s.kamera.yaw, s.kamera.pitch) = s.ziel_auf(mitte);
                        s.gier = s.kamera.yaw;
                        self.vorher = Some(Moment::von(s));
                        self.jetzt = self.vorher;
                    }
                }
                self.zustand = Zustand::Spielen;
                ui.focus(ID_VIEW);
            }
            CMD_SCHIESSBAHN if self.scripted => {
                let x = game2_core::schiessbahn::mitte(arg as usize);
                let z = game2_core::schiessbahn::LINIE - 1.0;
                self.stelle(Vec3::new(x, 12.15, z), Vec3::new(x, 13.5, z + 40.0));
                self.zustand = Zustand::Spielen;
                ui.focus(ID_VIEW);
            }
            CMD_SCHEIBE if self.scripted => {
                let ziel = self.spiel.as_ref().and_then(|s| s.karte.as_ref()).and_then(|k| k.schiessbahn.visierpunkt(arg as f64));
                if let (Some(s), Some(z)) = (self.spiel.as_mut(), ziel) {
                    // (against the weapon's sway now, as one does who looks through the sight)
                    let schwankt = s.schuetze.as_ref().map_or([0.0; 2], |x| x.schwanken(s.takt as f64, s.ruhe(), 0.0));
                    let (yaw, pitch) = s.ziel_auf(z);
                    (s.kamera.yaw, s.kamera.pitch) = (yaw + schwankt[0], pitch - schwankt[1]);
                    s.gier = s.kamera.yaw;
                    self.vorher = Some(Moment::von(s));
                    self.jetzt = self.vorher;
                }
            }
            CMD_WAFFE if self.scripted => {
                if let (Some(s), Some(&(name, _))) = (self.spiel.as_mut(), game2_core::handwaffen::DATEIEN.get(arg as usize)) {
                    let zweit = s.schuetze.as_ref().and_then(|x| x.im_fach(1)).map_or("", |w| w.datei);
                    s.bewaffnen(name, zweit).unwrap_or_else(|e| panic!("{e}"));
                }
            }
            CMD_ZIELFLUG | CMD_ZIEL if self.scripted => {
                if let (Some(s), Some(&art)) = (self.spiel.as_mut(), Art::ALLE.get(arg as usize)) {
                    let i = if id == CMD_ZIEL { s.auf_die_bahn(art, 100.0) } else { s.zielflug(art, 300.0, 50.0, 450.0, 10.0, false) };
                    let Some(i) = i.filter(|_| id == CMD_ZIEL || art.jet().is_none()) else { panic!("cmd {id} {arg}: {} geht nicht", art.name()) };
                    let ziel = s.gefecht.as_ref().map(|g| {
                        let z = g.panzer[i].als_ziel(&s.sim);
                        if id == CMD_ZIEL { z.turm_mitte() } else { z.wanne_mitte() + z.tempo * 2.5 }
                    });
                    if let Some(p) = ziel {
                        (s.kamera.yaw, s.kamera.pitch) = s.ziel_auf(p);
                        s.gier = s.kamera.yaw;
                    }
                    self.vorher = Some(Moment::von(s));
                    self.jetzt = self.vorher;
                }
            }
            CMD_HECK if self.scripted => {
                if let Some(s) = self.spiel.as_mut() {
                    let [x, z, gier] = game2_core::flugplatz::SCHWER_STAND;
                    let o = Vec3::new(x, game2_core::flugplatz::PLATZ_Y + 0.05, z - game2_core::fracht::C5.von_bis()[0] + arg as f64);
                    if let Some(g) = s.gefecht.as_mut() {
                        g.umsetzen(&mut s.sim, g.mein, o, gier);
                    }
                    s.kamera.yaw = gier;
                    self.vorher = Some(Moment::von(s));
                    self.jetzt = self.vorher;
                }
            }
            CMD_JET if self.scripted => {
                if let Some(s) = self.spiel.as_mut() {
                    crate::t_jet_bilder::stellen(s, arg as usize);
                    self.vorher = Some(Moment::von(s));
                    self.jetzt = self.vorher;
                }
                ui.focus(ID_VIEW);
            }
            CMD_ABWURF if self.scripted => {
                if let Some(s) = self.spiel.as_mut() {
                    if let Err(e) = crate::t_abwurf_bilder::stellen(s, arg as usize) {
                        panic!("cmd {id} {arg}: {e}");
                    }
                    self.vorher = Some(Moment::von(s));
                    self.jetzt = self.vorher;
                }
                ui.focus(ID_VIEW);
            }
            CMD_SANITAET if self.scripted => {
                let hin = self.spiel.as_ref().and_then(|s| crate::sanplatz::stellen(s, arg as usize));
                let Some((o, ziel)) = hin else { panic!("cmd {id} {arg}: geht nicht") };
                self.beginn = None;
                self.stelle(o, ziel);
                ui.focus(ID_VIEW);
            }
            CMD_FENNEK if self.scripted => {
                if let Some(s) = self.spiel.as_mut() {
                    if !crate::t_mast_bilder::stellen(s, arg as usize) {
                        panic!("cmd {id} {arg}: geht nicht");
                    }
                    self.vorher = Some(Moment::von(s));
                    self.jetzt = self.vorher;
                }
                ui.focus(ID_VIEW);
            }
            CMD_CONTAINER if self.scripted => {
                let wohin = self.spiel.as_mut().map(|s| crate::t_containerplatz::stellen(s, arg as usize));
                match wohin {
                    Some(Ok(Some((o, z)))) => self.stelle(o, z),
                    Some(Ok(None)) => {
                        if let Some(s) = self.spiel.as_ref() {
                            self.vorher = Some(Moment::von(s));
                            self.jetzt = self.vorher.clone();
                        }
                    }
                    Some(Err(e)) => panic!("cmd {id} {arg}: {e}"),
                    None => {}
                }
                self.zustand = Zustand::Spielen;
                ui.focus(ID_VIEW);
            }
            CMD_KISTE if self.scripted => {
                if let Some(s) = self.spiel.as_mut() {
                    if let Err(e) = crate::t_drohnen_bilder::stellen(s, arg as usize) {
                        panic!("cmd {id} {arg}: {e}");
                    }
                    self.vorher = Some(Moment::von(s));
                    self.jetzt = self.vorher;
                }
                ui.focus(ID_VIEW);
            }
            CMD_ANZEIGE if self.scripted => {
                if let Some(s) = self.spiel.as_mut() {
                    crate::t_hud::stellen(s, arg as usize);
                }
            }
            CMD_SCHWIMMBRUECKE if self.scripted => {
                if let Some(s) = self.spiel.as_mut() {
                    if let Err(e) = crate::t_schwimmbruecke_bilder::stellen(s, arg as usize) {
                        panic!("cmd {id} {arg}: {e}");
                    }
                    self.vorher = Some(Moment::von(s));
                    self.jetzt = self.vorher;
                }
                ui.focus(ID_VIEW);
            }
            CMD_FLUSS if self.scripted => {
                if let Some(s) = self.spiel.as_mut() {
                    if let Err(e) = crate::t_fluss_bilder::stellen(s, arg as usize) {
                        panic!("cmd {id} {arg}: {e}");
                    }
                    self.vorher = Some(Moment::von(s));
                    self.jetzt = self.vorher;
                }
                ui.focus(ID_VIEW);
            }
            CMD_SCHWIMMEN if self.scripted => {
                if let Some(s) = self.spiel.as_mut() {
                    if let Err(e) = crate::t_schwimmen_bilder::stellen(s, arg as usize) {
                        panic!("cmd {id} {arg}: {e}");
                    }
                    self.vorher = Some(Moment::von(s));
                    self.jetzt = self.vorher;
                }
                ui.focus(ID_VIEW);
            }
            CMD_KASERNE if self.scripted => {
                if let Some(s) = self.spiel.as_mut() {
                    if let Err(e) = crate::t_land_boden::stellen(s, arg as usize) {
                        panic!("cmd {id} {arg}: {e}");
                    }
                    self.vorher = Some(Moment::von(s));
                    self.jetzt = self.vorher;
                }
                ui.focus(ID_VIEW);
            }
            CMD_RAEUMEN if self.scripted => {
                if let Some(s) = self.spiel.as_mut() {
                    if let Err(e) = crate::t_raeumen_bilder::stellen(s, arg as usize) {
                        panic!("cmd {id} {arg}: {e}");
                    }
                    self.vorher = Some(Moment::von(s));
                    self.jetzt = self.vorher;
                }
                ui.focus(ID_VIEW);
            }
            CMD_PEGASUS if self.scripted => {
                if let Some(s) = self.spiel.as_mut() {
                    crate::t_pegasus_bilder::stellen(s, arg as usize);
                    self.vorher = Some(Moment::von(s));
                    self.jetzt = self.vorher;
                }
                ui.focus(ID_VIEW);
            }
            CMD_AUFTRAG if self.scripted => {
                if let Some(s) = self.spiel.as_mut() {
                    if let Ok(fx) = game::story::Effects::parse("start taschenuhr; give taschenuhr") {
                        let _ = s.story.apply(&fx);
                    }
                }
            }
            CMD_UEBUNG if self.scripted => {
                if let Some(s) = self.spiel.as_mut() {
                    s.uebung_beginnen(arg as usize);
                }
            }
            CMD_TAGESZEIT if self.scripted => {
                self.heide_zeit.0 = Tageszeit::ALLE.get(arg as usize).copied().unwrap_or(self.heide_zeit.0);
                self.land_zeit.0 = Tageszeit::LAND.get(arg as usize).copied().unwrap_or(self.land_zeit.0);
            }
            CMD_ZEIT if self.scripted => {
                self.zeit = if self.zeit == Tageszeit::Morgen { Tageszeit::Abend } else { Tageszeit::Morgen };
            }
            UIC_ESCAPE => {
                // (Esc: the pause, and back; not twice for one press; on the military home screen back to the start menu)
                if self.esc != self.ver {
                    if self.zustand == Zustand::Militaer {
                        self.zustand = Zustand::Start;
                    } else if self.zustand == Zustand::Spielen && self.spiel.as_ref().is_some_and(|s| s.am_werk()) {
                        self.bank.verlassen = true;
                    } else if self.zustand == Zustand::Zuschauen {
                        self.zuschau_ende();
                    } else {
                        self.pause_umschalten();
                    }
                    self.esc = self.ver;
                }
            }
            UIC_TIMER if arg == TIMER_FRAME => ui.invalidate(),
            _ => return false,
        }
        true
    }
}

pub fn launch() -> i32 {
    ui::launch(&DESC, App2::new(), &style::STYLE)
}


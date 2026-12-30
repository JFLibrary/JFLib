// klang/regie -- (wave 5) who decides what is heard: from the game's frame (Hoerbild) to the desk's Post
//
//   Hoerbild     what a frame gives: the ear (the camera), the figure's gait, the car, the shop door, the events and sounds
//                of its ticks, what lasts (Spiel::dauerlaute), the bench
//   Regie        bild(..) once a frame:
//                  the player   steps where the gait puts a foot down, by the ground there (karte.rs); the door and its bell;
//                               the car from the crank to its last cough; money, messages, the bench
//                  the town     the river, fountains, the mill, wind by the castle's hill, the market's murmur, birds in the
//                               trees, swifts, crickets in the evening, the smith far off, a train now and then, the church
//                               bells for a full hour now and then (in the evening the small bell rings)
//                  the others   the motors, trams, carriages and crowds of umfeld.rs where they are, their bells and horns
//                  the walls    between the workshop and the street a gain and a low pass, by how far the door is open
//   angaben(Ton) how loud each sound is, how far it carries, which voices crowd each other out
//
// Voices by importance: a class has a limit, the desk has one; a full class gives the place of the voice that has least left
// to say (its gain times the loudest sample still to come) or leaves the new one out.  What is quieter than UNHOERBAR is not
// started.  No sound repeats exactly: another variant than the last time, its pitch and level a little different.
//
// Its chance comes from a seeded generator and its time from the frames' dt: the same frames give the same Post.

use alloc::sync::Arc;
use alloc::vec::Vec;

use base::rng::Pcg32;
use game::audio::{gains, Attenuation, Rolloff};
use game::View;
use game2_core::orte::Werkstatt;
use game2_core::reparatur::Banklaut;
use game2_core::spiel::Ereignis;
use game2_core::umfeld::{DauerArt, Dauerlaut, Laut, LautArt};
use physics::math::sincos;
use physics::Vec3;

use super::karte::Karte;
use super::misch::{Post, QuellStand, Schiene, Start, Ziel, STIMMEN_MAX};
use super::quellen::{Art, Wasser};
use super::synth::{Bank, Grund, Ton, RATE};

/// a sound whose gain at the ear is below this is not started (-54 dB)
const UNHOERBAR: f64 = 0.002;
/// the sources at once at most: the loudest
pub const QUELLEN_MAX: usize = 22;
/// the levels of the whole: at full volume the market at noon is about -31 dB, the car about -27 (the mean; the loudest samples
/// stay below the ceiling in the group klang's busiest scene)
const PEGEL: f64 = 1.45;
/// the voices of the world at most (the desk has room for some more: the player's own)
pub const WELT_MAX: usize = STIMMEN_MAX - 8;

/// the voices that crowd each other out
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Klasse {
    /// what the player does: never left out
    Eigen,
    Vogel,
    Glocke,
    Verkehr,
    Leute,
    Fern,
}

impl Klasse {
    pub fn max(self) -> usize {
        match self {
            Klasse::Eigen => 14,
            Klasse::Vogel => 7,
            Klasse::Glocke => 6,
            Klasse::Verkehr => 8,
            Klasse::Leute => 4,
            Klasse::Fern => 6,
        }
    }
}

/// how loud a sound is at its near distance, how far it carries, its class
pub struct Angaben {
    pub pegel: f64,
    pub weit: Attenuation,
    pub klasse: Klasse,
    pub schiene: Schiene,
}

const fn inv(near: f64, far: f64) -> Attenuation {
    Attenuation { near, far, rolloff: Rolloff::Inverse(1.0) }
}

pub fn angaben(t: Ton) -> Angaben {
    use Klasse as K;
    use Schiene::{Geraeusche as G, Umgebung as U};
    let lin = Attenuation::linear;
    let (pegel, weit, klasse, schiene) = match t {
        Ton::Schritt(Grund::Pflaster) => (0.21, inv(2.5, 30.0), K::Eigen, G),
        Ton::Schritt(Grund::Platten) => (0.22, inv(2.5, 30.0), K::Eigen, G),
        Ton::Schritt(Grund::Kies) => (0.2, inv(2.5, 30.0), K::Eigen, G),
        Ton::Schritt(Grund::Gras) => (0.15, inv(2.5, 30.0), K::Eigen, G),
        Ton::Schritt(Grund::Holz) => (0.24, inv(2.5, 30.0), K::Eigen, G),
        Ton::Schloss => (0.2, inv(2.5, 30.0), K::Eigen, G),
        Ton::TuerAuf => (0.2, inv(3.0, 40.0), K::Eigen, G),
        Ton::TuerZu => (0.34, inv(3.0, 60.0), K::Eigen, G),
        Ton::Ladenglocke => (0.17, inv(3.0, 45.0), K::Eigen, G),
        Ton::Anlasser => (0.3, inv(5.0, 80.0), K::Eigen, G),
        Ton::MotorAus => (0.26, inv(5.0, 80.0), K::Eigen, G),
        Ton::Gang => (0.16, inv(6.0, 40.0), K::Eigen, G),
        Ton::Bremse => (0.1, inv(6.0, 70.0), K::Verkehr, G),
        Ton::Hupe => (0.28, inv(7.0, 200.0), K::Verkehr, G),
        Ton::Wagentuer => (0.26, inv(4.0, 50.0), K::Eigen, G),
        Ton::Muenzen => (0.17, lin(3.0, 12.0), K::Eigen, G),
        Ton::Papier => (0.08, lin(3.0, 12.0), K::Eigen, G),
        Ton::AuftragNeu | Ton::AuftragFertig | Ton::Klick => (0.16, lin(3.0, 12.0), K::Eigen, G),
        Ton::Schublade => (0.24, lin(2.5, 14.0), K::Eigen, G),
        Ton::GlockeGross => (0.48, inv(45.0, 2000.0), K::Glocke, U),
        Ton::GlockeKlein => (0.25, inv(45.0, 2000.0), K::Glocke, U),
        Ton::Amsel => (0.17, inv(8.0, 160.0), K::Vogel, U),
        Ton::Spatz => (0.1, inv(6.0, 60.0), K::Vogel, U),
        Ton::Buchfink => (0.14, inv(8.0, 150.0), K::Vogel, U),
        Ton::Meise => (0.1, inv(7.0, 120.0), K::Vogel, U),
        Ton::Taube => (0.16, inv(7.0, 90.0), K::Vogel, U),
        Ton::Segler => (0.12, inv(14.0, 160.0), K::Vogel, U),
        Ton::Grille => (0.045, inv(5.0, 60.0), K::Vogel, U),
        Ton::Hahn => (0.5, inv(18.0, 700.0), K::Fern, U),
        Ton::Hund => (0.5, inv(14.0, 500.0), K::Fern, U),
        Ton::Ente => (0.18, inv(8.0, 120.0), K::Vogel, U),
        Ton::Amboss => (0.6, inv(10.0, 420.0), K::Fern, U),
        Ton::Lokpfiff => (0.75, inv(60.0, 4000.0), K::Fern, U),
        Ton::Bahnklingel => (0.3, inv(8.0, 260.0), K::Verkehr, U),
        Ton::Bahntuer => (0.28, inv(5.0, 60.0), K::Verkehr, U),
        Ton::Bahnbremse => (0.2, inv(8.0, 120.0), K::Verkehr, U),
        Ton::Peitsche => (0.3, inv(7.0, 180.0), K::Verkehr, U),
        Ton::Wiehern => (0.3, inv(8.0, 200.0), K::Verkehr, U),
        Ton::Gruss => (0.16, inv(2.5, 20.0), K::Leute, U),
        Ton::Huf => (0.2, inv(5.0, 60.0), K::Verkehr, U),
        Ton::TickKlein => (0.2, lin(1.2, 4.0), K::Eigen, G),
        Ton::TickMittel => (0.2, lin(1.5, 8.0), K::Eigen, G),
        Ton::TickGross => (0.2, lin(1.5, 10.0), K::Eigen, G),
        Ton::Uhrschlag => (0.26, inv(2.0, 30.0), K::Eigen, G),
        Ton::Kuckuck => (0.3, inv(2.0, 40.0), K::Eigen, G),
        Ton::Zunge => (0.25, lin(2.0, 12.0), K::Eigen, G),
        Ton::Schraube => (0.17, lin(2.0, 10.0), K::Eigen, G),
        Ton::Pinzette => (0.14, lin(2.0, 10.0), K::Eigen, G),
        Ton::Einsetzen | Ton::Deckel => (0.24, lin(2.0, 10.0), K::Eigen, G),
        Ton::Falsch | Ton::Aufziehen => (0.2, lin(2.0, 10.0), K::Eigen, G),
        Ton::Pinsel => (0.13, lin(2.0, 10.0), K::Eigen, G),
        Ton::Absprung => (0.13, inv(2.5, 30.0), K::Eigen, G),
        Ton::Landung(Grund::Gras) => (0.24, inv(2.5, 30.0), K::Eigen, G),
        Ton::Landung(_) => (0.3, inv(2.5, 30.0), K::Eigen, G),
        // (Munster)
        Ton::Kanone => (0.95, inv(22.0, 2500.0), K::Eigen, G),
        Ton::Einschlag => (0.8, inv(14.0, 1200.0), K::Eigen, G),
        Ton::Mg => (0.42, inv(14.0, 1500.0), K::Eigen, G),
        Ton::Gurt => (0.3, inv(4.0, 60.0), K::Eigen, G),
        Ton::Abpraller => (0.75, inv(16.0, 1400.0), K::Eigen, G),
        Ton::Panzertreffer => (0.85, inv(18.0, 1500.0), K::Eigen, G),
        Ton::KetteRiss => (0.6, inv(12.0, 600.0), K::Eigen, G),
        Ton::Stichflamme => (0.8, inv(14.0, 900.0), K::Eigen, G),
        Ton::Explosion => (1.0, inv(32.0, 4000.0), K::Eigen, G),
        Ton::Aufschlag => (0.85, inv(14.0, 900.0), K::Eigen, G),
        Ton::Blech => (0.62, inv(9.0, 450.0), K::Eigen, G),
        Ton::Glas => (0.46, inv(8.0, 260.0), K::Eigen, G),
        Ton::Autohupe(n) => (0.42, inv(if n == 3 { 14.0 } else { 9.0 }, if n == 3 { 900.0 } else { 420.0 }), K::Eigen, G),
        Ton::Maschinenkanone => (0.62, inv(18.0, 2000.0), K::Eigen, G),
        Ton::Raketenstart => (0.75, inv(18.0, 1500.0), K::Eigen, G),
    };
    Angaben { pegel, weit, klasse, schiene }
}

/// the uncle's car as it sounds
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wagenklang {
    pub ort: Vec3,
    pub tempo: f64,
    pub drehzahl: f64,
    pub gas: f64,
    pub bremse: f64,
    pub gang: i32,
}

/// what a frame gives to hear
#[derive(Clone, Debug)]
pub struct Hoerbild<'a> {
    pub ohr: View,
    pub abend: bool,
    /// the game runs (no pause, the window has the focus)
    pub laeuft: bool,
    /// the figure on foot: its feet, the phase of its gait (0 the left foot lands, 1/2 the right), its speed
    pub figur: Option<(Vec3, f64, f64)>,
    /// it is off the ground: how fast it rises (m/s; None: it stands or walks)
    pub luft: Option<f64>,
    /// the car while it is driven
    pub wagen: Option<Wagenklang>,
    pub werkstatt: &'a Werkstatt,
    /// the shop door: 0 shut .. 1 open
    pub tuer: f64,
    pub ereignisse: &'a [Ereignis],
    pub laute: &'a [Laut],
    pub dauer: &'a [Dauerlaut],
    /// a message came up
    pub meldung: bool,
    /// the device on the bench, if it runs: what it sounds like
    pub bank: Option<Art>,
    /// where the device lies (the bench's sounds come from there)
    pub bankort: Vec3,
    /// (Munster) the training area in the heath: no town around
    pub heide: bool,
}

/// the volumes of the settings, percent
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lautstaerken {
    pub gesamt: i32,
    pub umgebung: i32,
    pub geraeusche: i32,
}

impl Default for Lautstaerken {
    fn default() -> Self {
        Lautstaerken { gesamt: 90, umgebung: 100, geraeusche: 100 }
    }
}

impl Lautstaerken {
    /// percent as a gain: its square (half the slider sounds about half as loud); 0 is silent
    pub fn gain(v: i32) -> f32 {
        let x = v.clamp(0, 100) as f32 * 0.01;
        x * x
    }
}

/// a voice that runs, as the director follows it
struct Lebend {
    id: u64,
    ton: Ton,
    variante: u32,
    hoehe: f64,
    ort: Vec3,
    tempo: Vec3,
    /// inside the workshop
    innen: bool,
    g: f64,
    /// seconds since its start (negative: it waits)
    alter: f64,
    dauer: f64,
    klasse: Klasse,
    laut: f64,
}

/// a sound to begin: where, how it moves, inside the workshop or not, its level (1: as its Angaben say), its pitch, when
#[derive(Clone, Copy)]
struct Wurf {
    ton: Ton,
    ort: Vec3,
    tempo: Vec3,
    innen: bool,
    g: f64,
    hoehe: f64,
    verzug: f64,
}

impl Wurf {
    fn neu(ton: Ton, ort: Vec3) -> Wurf {
        Wurf { ton, ort, tempo: Vec3::ZERO, innen: false, g: 1.0, hoehe: 1.0, verzug: 0.0 }
    }
    fn innen(mut self, j: bool) -> Wurf {
        self.innen = j;
        self
    }
    fn g(mut self, g: f64) -> Wurf {
        self.g = g;
        self
    }
    fn hoehe(mut self, k: f64) -> Wurf {
        self.hoehe = k;
        self
    }
    fn nach(mut self, s: f64) -> Wurf {
        self.verzug = s;
        self
    }
}

/// the train between its visits
#[derive(Clone, Copy, Debug, PartialEq)]
enum Zug {
    Fort,
    /// seconds into its visit
    Da(f64),
}

/// the workshop's clocks: where (the house's frame), how large, the seconds of a beat, how loud
pub const UHREN: [([f64; 3], u8, f64, f64); 10] = [
    ([0.95, 1.95, -7.1], 2, 1.0, 0.2),
    ([0.5, 2.4, -4.0], 2, 0.857, 0.15),
    ([3.2, 1.35, -7.05], 1, 0.5, 0.085),
    ([3.8, 1.35, -7.05], 1, 0.448, 0.07),
    ([4.45, 1.75, -7.05], 1, 0.469, 0.085),
    ([5.0, 0.95, -7.05], 1, 0.4, 0.06),
    ([3.3, 2.1, -7.05], 1, 0.421, 0.065),
    ([0.5, 2.2, -4.6], 1, 0.6, 0.09),
    ([0.5, 2.3, -3.37], 1, 0.375, 0.06),
    ([6.3, 2.1, -1.05], 1, 0.545, 0.09),
];

/// ids of the town's own lasting sources: this bit (the others' ids go through below it)
const AB: u64 = 1 << 62;
/// a car's wheels beside its motor
const RAEDER: u64 = 1 << 61;

/// what the director did so far and does now (the tests)
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Zahlen {
    pub begonnen: u64,
    pub ausgelassen: u64,
    pub verdraengt: u64,
    pub stimmen: usize,
    pub quellen: usize,
    pub schritte: u64,
    pub spruenge: u64,
    pub landungen: u64,
}

/// the figure in the air: since when (seconds), the highest point of its feet
#[derive(Clone, Copy, Debug)]
struct Flug {
    t: f64,
    oben: f64,
}

/// it rises faster than this: a jump, not a step up (m/s)
const SPRUNG: f64 = 1.0;
/// a fall lower than this is a step (m), shorter than this too (s)
const FALL: (f64, f64) = (0.16, 0.12);

const F_VOGEL: usize = 0;
const F_SEGLER: usize = 1;
const F_GRILLE: usize = 2;
const F_ENTE: usize = 3;
const F_HUND: usize = 4;
const F_HAHN: usize = 5;
const F_SCHMIED: usize = 6;
const F_GLOCKE: usize = 7;
const F_ZUG: usize = 8;

pub struct Regie {
    pub karte: Karte,
    bank: Option<Arc<Bank>>,
    rng: Pcg32,
    naechste: u64,
    lebend: Vec<Lebend>,
    /// voices that gave way: they fade out
    weg: Vec<u64>,
    zuletzt: [u32; Ton::ALLE.len()],
    /// the gait's phase at the last frame
    phase: Option<f64>,
    flug: Option<Flug>,
    /// how far the ear is inside the workshop (eased)
    drin: f64,
    /// the motor: seconds since it caught (None: it stands), the gear it was in, the pause between two squeals
    motor: Option<f64>,
    gang: i32,
    quietscht: f64,
    /// seconds until the next of each (F_..)
    frist: [f64; 9],
    /// seconds since the last long phrase of each bird
    vogel: [f64; 4],
    schmied: i32,
    /// strokes left of the bells (the hour, the evening's ringing), the hour the next one counts
    schlaege: (u32, u32),
    stunde: u32,
    gelaeutet: bool,
    zug: Zug,
    pfiffe: u8,
    /// the trees near the ear, gathered now and then
    baeume: Vec<Vec3>,
    baum_frist: f64,
    pub zahl: Zahlen,
}

impl Regie {
    /// `same`: the seed of its chance
    pub fn neu(karte: Karte, same: u64) -> Regie {
        Regie {
            karte,
            bank: None,
            rng: Pcg32::new(same, 5),
            naechste: 1,
            lebend: Vec::new(),
            weg: Vec::new(),
            zuletzt: [u32::MAX; Ton::ALLE.len()],
            phase: None,
            flug: None,
            drin: 0.0,
            motor: None,
            gang: 1,
            quietscht: 0.0,
            frist: [1.5, 9.0, 2.0, 14.0, 45.0, 30.0, 12.0, 210.0, 130.0],
            vogel: [100.0; 4],
            schmied: 0,
            schlaege: (0, 0),
            stunde: 9,
            gelaeutet: false,
            zug: Zug::Fort,
            pfiffe: 0,
            baeume: Vec::new(),
            baum_frist: 0.0,
            zahl: Zahlen::default(),
        }
    }

    /// the computed sounds are there (their lengths and loudness)
    pub fn bank(&mut self, b: Arc<Bank>) {
        self.bank = Some(b);
    }

    /// everything of the world ends (the start menu, another game)
    pub fn leeren(&mut self) {
        self.lebend.clear();
        self.motor = None;
        self.phase = None;
    }

    /// seconds until the bells' full hour and the train (a scene of `game2 --klang` brings one forward)
    pub fn vorziehen(&mut self, glocke: Option<f64>, zug: Option<f64>) {
        if let Some(g) = glocke {
            self.frist[F_GLOCKE] = g;
            // (the hour, not the evening's ringing)
            self.gelaeutet = true;
        }
        if let Some(z) = zug {
            self.frist[F_ZUG] = z;
        }
    }

    /// the evening's ringing in so many seconds (a scene)
    pub fn abendlaeuten(&mut self, in_s: f64) {
        self.frist[F_GLOCKE] = in_s;
        self.gelaeutet = false;
    }

    fn zw(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.rng.f64()
    }

    /// a variant that is not the last one's
    fn andere(&mut self, t: Ton) -> u32 {
        let n = t.varianten();
        let p = t.platz();
        let mut v = self.rng.below(n);
        if n > 1 && v == self.zuletzt[p] {
            v = (v + 1 + self.rng.below(n - 1)) % n;
        }
        self.zuletzt[p] = v;
        v
    }

    /// how a place is heard: distance and direction (lib/game), the air's and the walls' low pass, the reverb
    fn ziel(&self, h: &Hoerbild<'_>, ort: Vec3, g: f64, weit: &Attenuation, innen: bool) -> Ziel {
        let x = gains(&h.ohr, ort, 1.0, weit);
        // (the wall between the workshop and the street: all of it when only one of the two is inside)
        let s = if innen { 1.0 - self.drin } else { self.drin };
        let auf = h.tuer;
        let wand = 1.0 - s * (1.0 - (0.13 + 0.5 * auf));
        let luft = 16_000.0 / (1.0 + x.distance / 90.0);
        let durch = 550.0 + 5200.0 * auf * auf;
        let grenz = luft + (durch.min(luft) - luft) * s;
        let k = PEGEL * g * wand;
        // (near sounds are dry, far ones come with the houses' answer)
        let hall = if innen { 0.16 } else { 0.1 + 0.28 * (x.distance / (x.distance + 40.0)) };
        Ziel { links: (x.left as f64 * k) as f32, rechts: (x.right as f64 * k) as f32, grenz: grenz as f32, hall: hall as f32 }
    }

    /// a sound begins (or not: too quiet, or its class is full of louder ones)
    fn wirf(&mut self, h: &Hoerbild<'_>, post: &mut Post, w: Wurf) {
        let a = angaben(w.ton);
        let g = w.g * a.pegel;
        let z = self.ziel(h, w.ort, g, &a.weit, w.innen);
        let laut = z.laut() as f64;
        if !w.ort.is_finite() || laut < UNHOERBAR {
            self.zahl.ausgelassen += 1;
            return;
        }
        let voll = self.lebend.iter().filter(|l| l.klasse == a.klasse).count() >= a.klasse.max();
        if voll || self.lebend.len() >= WELT_MAX {
            let least = self
                .lebend
                .iter()
                .enumerate()
                .filter(|(_, l)| if voll { l.klasse == a.klasse } else { l.klasse != Klasse::Eigen })
                .map(|(k, l)| (k, l.laut * self.rest(l)))
                .min_by(|x, y| x.1.total_cmp(&y.1));
            match least {
                Some((k, rest)) if rest < laut => {
                    // (it fades over the desk's glide and ends there)
                    let l = self.lebend.swap_remove(k);
                    self.weg.push(l.id);
                    self.zahl.verdraengt += 1;
                }
                _ => {
                    self.zahl.ausgelassen += 1;
                    return;
                }
            }
        }
        let variante = self.andere(w.ton);
        let id = self.naechste;
        self.naechste += 1;
        let n = self.bank.as_ref().map_or(w.ton.angaben().2 as f64 * 0.001, |b| b.klang(w.ton, variante).len() as f64 / RATE as f64);
        let verzug = w.verzug.max(0.0);
        post.starts.push(Start { id, ton: w.ton, variante, hoehe: w.hoehe as f32, schiene: a.schiene, welt: true, ziel: z, verzug: (verzug * RATE as f64) as u32 });
        self.lebend.push(Lebend { id, ton: w.ton, variante, hoehe: w.hoehe, ort: w.ort, tempo: w.tempo, innen: w.innen, g, alter: -verzug, dauer: n / w.hoehe, klasse: a.klasse, laut });
        self.zahl.begonnen += 1;
    }

    /// the same with a little change of pitch and level (each time another)
    fn spiel(&mut self, h: &Hoerbild<'_>, post: &mut Post, mut w: Wurf) {
        w.hoehe *= self.zw(0.97, 1.03);
        w.g *= self.zw(0.88, 1.06);
        self.wirf(h, post, w);
    }

    /// the loudest sample a voice still has
    fn rest(&self, l: &Lebend) -> f64 {
        match &self.bank {
            Some(b) if l.alter > 0.0 => b.rest(l.ton.platz(), l.variante, (l.alter * l.hoehe * RATE as f64) as usize) as f64,
            _ => 1.0,
        }
    }

    /// a click of the menu: at the ear, whether the world runs or not
    pub fn klick(&mut self, post: &mut Post) {
        let v = self.andere(Ton::Klick);
        let id = self.naechste;
        self.naechste += 1;
        post.starts.push(Start { id, ton: Ton::Klick, variante: v, hoehe: 1.0, schiene: Schiene::Geraeusche, welt: false, ziel: Ziel::mitte((PEGEL * angaben(Ton::Klick).pegel) as f32), verzug: 0 });
    }

    /// a frame: what begins now and how everything that runs is heard
    pub fn bild(&mut self, h: &Hoerbild<'_>, vol: &Lautstaerken, dt: f64, post: &mut Post) {
        let mut st = post.stand.take().or_else(|| post.leer.take()).unwrap_or_default();
        st.gesamt = Lautstaerken::gain(vol.gesamt);
        st.umgebung = Lautstaerken::gain(vol.umgebung);
        st.geraeusche = Lautstaerken::gain(vol.geraeusche);
        st.welt = h.laeuft;
        st.raum = 0.42 - 0.24 * self.drin as f32;
        st.ziele.clear();
        st.quellen.clear();
        if h.laeuft {
            let k = (dt * 5.0).min(1.0);
            self.drin += (if h.werkstatt.im_raum(h.ohr.eye) { 1.0 } else { 0.0 } - self.drin) * k;
            for l in self.lebend.iter_mut() {
                l.alter += dt;
                l.ort += l.tempo * dt;
            }
            self.lebend.retain(|l| l.alter < l.dauer + 0.06);
            self.spieler(h, post, dt);
            self.andere_laute(h, post);
            self.stadt(h, post, dt);
            // where each voice is heard now
            for i in 0..self.lebend.len() {
                let l = &self.lebend[i];
                let z = self.ziel(h, l.ort, l.g, &angaben(l.ton).weit, l.innen);
                st.ziele.push((l.id, z));
                self.lebend[i].laut = z.laut() as f64;
            }
            for id in self.weg.drain(..) {
                st.ziele.push((id, Ziel { links: 0.0, rechts: 0.0, grenz: 16_000.0, hall: 0.0 }));
            }
        }
        // (while the world stands its sources stay named: they go on afterwards)
        self.quellen(h, &mut st.quellen);
        post.stand = Some(st);
        self.zahl.stimmen = self.lebend.len();
    }

    /// the player: steps, the door, the car, money, messages, the bench
    fn spieler(&mut self, h: &Hoerbild<'_>, post: &mut Post, dt: f64) {
        let w = h.werkstatt;
        self.sprung(h, post, dt);
        // steps: the gait's phase passes 0 (the left foot lands) or a half (the right)
        if let Some((ort, phase, tempo)) = h.figur {
            if let Some(alt) = self.phase {
                let links = phase < alt;
                let rechts = if links { alt < 0.5 || phase >= 0.5 } else { alt < 0.5 && phase >= 0.5 };
                if tempo > 0.45 && (links || rechts) && self.flug.is_none_or(|f| f.t < FALL.1) {
                    self.schritt(h, post, ort, tempo, links);
                }
            }
            self.phase = Some(phase);
        } else {
            self.phase = None;
        }
        let tuer = w.welt(Vec3::new(0.5 * (w.flur[0] + w.flur[3]), 1.6, -0.1));
        let glocke = tuer + Vec3::new(0.0, 0.7, 0.0);
        let ohr = h.ohr.eye + h.ohr.forward * 1.5;
        let innen = self.drin > 0.5;
        let wagen = h.wagen.map_or_else(|| h.figur.map_or(h.ohr.eye, |f| f.0), |w| w.ort);
        let mut gemeldet = false;
        for e in h.ereignisse {
            match *e {
                Ereignis::Aufgeschlossen => self.spiel(h, post, Wurf::neu(Ton::Schloss, tuer)),
                Ereignis::TuerAuf => {
                    let erst = if h.ereignisse.contains(&Ereignis::Aufgeschlossen) { 0.55 } else { 0.0 };
                    self.spiel(h, post, Wurf::neu(Ton::TuerAuf, tuer).nach(erst));
                    self.spiel(h, post, Wurf::neu(Ton::Ladenglocke, glocke).innen(true).nach(erst + 0.16));
                }
                Ereignis::TuerZu => {
                    // (its leaves take 0.9 s: the blow comes as they meet)
                    self.spiel(h, post, Wurf::neu(Ton::TuerZu, tuer).nach(0.32));
                    self.spiel(h, post, Wurf::neu(Ton::Ladenglocke, glocke).innen(true).g(0.6).nach(0.12));
                }
                Ereignis::Eingestiegen => {
                    self.spiel(h, post, Wurf::neu(Ton::Wagentuer, wagen));
                    self.spiel(h, post, Wurf::neu(Ton::Anlasser, wagen).nach(0.3));
                    self.motor = Some(-1.55);
                }
                Ereignis::Ausgestiegen => {
                    self.spiel(h, post, Wurf::neu(Ton::MotorAus, wagen));
                    self.spiel(h, post, Wurf::neu(Ton::Wagentuer, wagen).nach(0.45));
                    self.motor = None;
                }
                Ereignis::Hupe => self.spiel(h, post, Wurf::neu(Ton::Hupe, wagen)),
                Ereignis::Geld => {
                    self.spiel(h, post, Wurf::neu(Ton::Muenzen, ohr).innen(innen));
                    gemeldet = true;
                }
                Ereignis::AuftragNeu => {
                    self.wirf(h, post, Wurf::neu(Ton::AuftragNeu, ohr).innen(innen));
                    gemeldet = true;
                }
                Ereignis::AuftragFertig => {
                    self.wirf(h, post, Wurf::neu(Ton::AuftragFertig, ohr).innen(innen).nach(0.35));
                    gemeldet = true;
                }
                Ereignis::Schublade => {
                    self.spiel(h, post, Wurf::neu(Ton::Schublade, ohr).innen(innen));
                    gemeldet = true;
                }
                Ereignis::Buch => {
                    self.spiel(h, post, Wurf::neu(Ton::Papier, ohr).innen(innen).g(1.6));
                    gemeldet = true;
                }
                Ereignis::Bank(b) => {
                    self.bank_laut(h, post, b, glocke);
                    gemeldet = true;
                }
            }
        }
        if h.meldung && !gemeldet {
            self.spiel(h, post, Wurf::neu(Ton::Papier, ohr).innen(innen));
        }
        // the car: its gears, its brakes
        self.quietscht = (self.quietscht - dt).max(0.0);
        match h.wagen {
            Some(wg) => {
                let m = self.motor.map_or(1.0, |m| m + dt);
                self.motor = Some(m);
                if wg.gang != self.gang && m > 0.0 {
                    self.spiel(h, post, Wurf::neu(Ton::Gang, wg.ort));
                }
                self.gang = wg.gang;
                if wg.bremse > 0.5 && wg.tempo.abs() > 2.0 && wg.tempo.abs() < 5.0 && self.quietscht <= 0.0 {
                    self.quietscht = 6.0;
                    self.spiel(h, post, Wurf::neu(Ton::Bremse, wg.ort));
                }
            }
            None => {
                self.motor = None;
                self.gang = 1;
            }
        }
    }

    /// the figure jumps, falls, lands: by the ground there and the height it fell from
    fn sprung(&mut self, h: &Hoerbild<'_>, post: &mut Post, dt: f64) {
        let Some((ort, _, _)) = h.figur else {
            self.flug = None;
            return;
        };
        let innen = h.werkstatt.im_raum(ort);
        match (self.flug, h.luft) {
            (None, Some(steigt)) => {
                self.flug = Some(Flug { t: 0.0, oben: ort.y });
                if steigt > SPRUNG {
                    let k = self.zw(0.95, 1.05);
                    self.wirf(h, post, Wurf::neu(Ton::Absprung, ort).innen(innen).hoehe(k));
                    self.zahl.spruenge += 1;
                }
            }
            (Some(f), Some(_)) => self.flug = Some(Flug { t: f.t + dt, oben: f.oben.max(ort.y) }),
            (Some(f), None) => {
                self.flug = None;
                let tief = f.oben - ort.y;
                if f.t >= FALL.1 && tief >= FALL.0 {
                    // (the speed it lands with goes by the root of the height; from high up deeper, and a step after it)
                    let wucht = physics::math::sqrt(tief).min(2.2);
                    let g = (0.35 + 0.75 * wucht) * self.zw(0.9, 1.05);
                    let k = self.zw(0.97, 1.04) * (1.06 - 0.07 * wucht);
                    let grund = self.grund(h, ort);
                    self.wirf(h, post, Wurf::neu(Ton::Landung(grund), ort).innen(innen).g(g).hoehe(k));
                    if tief > 1.4 {
                        self.wirf(h, post, Wurf::neu(Ton::Schritt(grund), ort).innen(innen).g(0.8).nach(0.26));
                    }
                    self.zahl.landungen += 1;
                }
            }
            (None, None) => {}
        }
    }

    /// what is under the feet at a place
    fn grund(&self, h: &Hoerbild<'_>, ort: Vec3) -> Grund {
        if h.heide {
            return Grund::Gras;
        }
        let w = h.werkstatt;
        let hp = w.haus(ort);
        let f = &w.flur;
        if w.im_raum(ort) {
            Grund::Holz
        } else if hp.x > f[0] - 0.1 && hp.x < f[3] + 0.1 && hp.z > f[2] && hp.z < 0.6 {
            // (the shop's corridor and steps)
            Grund::Platten
        } else {
            self.karte.grund(ort.x, ort.z)
        }
    }

    /// a foot lands
    fn schritt(&mut self, h: &Hoerbild<'_>, post: &mut Post, ort: Vec3, tempo: f64, links: bool) {
        let innen = h.werkstatt.im_raum(ort);
        let grund = self.grund(h, ort);
        // (a run lands harder and a little higher)
        let lauf = ((tempo - 1.5) / 3.0).clamp(0.0, 1.0);
        let g = (0.62 + 0.2 * (tempo / 1.5).min(1.0) + 0.55 * lauf) * self.zw(0.8, 1.05);
        let k = self.zw(0.95, 1.05) * (1.0 + 0.05 * lauf) * if links { 1.0 } else { 0.96 };
        let seite = h.ohr.right() * if links { -0.14 } else { 0.14 };
        self.wirf(h, post, Wurf::neu(Ton::Schritt(grund), ort + seite).innen(innen).g(g).hoehe(k));
        self.zahl.schritte += 1;
    }

    /// what the hands do at the bench, what its device says, the shop door's bell when a customer comes
    fn bank_laut(&mut self, h: &Hoerbild<'_>, post: &mut Post, b: Banklaut, glocke: Vec3) {
        let t = match b {
            Banklaut::Schraube => Ton::Schraube,
            Banklaut::Deckel => Ton::Deckel,
            Banklaut::Fassen => Ton::Pinzette,
            Banklaut::Sitzt => Ton::Einsetzen,
            Banklaut::Falsch => Ton::Falsch,
            Banklaut::Aufziehen => Ton::Aufziehen,
            Banklaut::Pinsel => Ton::Pinsel,
            Banklaut::Schublade => Ton::Schublade,
            Banklaut::Schlag => Ton::Uhrschlag,
            Banklaut::Kuckuck => Ton::Kuckuck,
            Banklaut::Papier => Ton::Papier,
            Banklaut::Glocke => Ton::Ladenglocke,
        };
        let w = Wurf::neu(t, if b == Banklaut::Glocke { glocke } else { h.bankort }).innen(true);
        if matches!(b, Banklaut::Schlag | Banklaut::Kuckuck) {
            self.wirf(h, post, w);
        } else {
            self.spiel(h, post, w);
        }
    }

    /// the sounds of the town's life that happen once
    fn andere_laute(&mut self, h: &Hoerbild<'_>, post: &mut Post) {
        for l in h.laute {
            let t = match l.art {
                LautArt::Bahnklingel => Ton::Bahnklingel,
                LautArt::Bahntuer => Ton::Bahntuer,
                LautArt::Bremse => {
                    // (a tram's when one is right there)
                    let bahn = h.dauer.iter().any(|d| matches!(d.art, DauerArt::Bahn { .. }) && (d.ort - l.ort).length() < 8.0);
                    if bahn { Ton::Bahnbremse } else { Ton::Bremse }
                }
                LautArt::Hupe => Ton::Hupe,
                LautArt::Peitsche => Ton::Peitsche,
                LautArt::Wiehern => Ton::Wiehern,
                LautArt::Gruss => Ton::Gruss,
                // (Munster)
                LautArt::Kanone => Ton::Kanone,
                LautArt::Einschlag => Ton::Einschlag,
                LautArt::Mg => Ton::Mg,
                LautArt::Gedaempft => {
                    self.spiel(h, post, Wurf::neu(Ton::Mg, l.ort + Vec3::new(0.0, 1.2, 0.0)).g(0.16).hoehe(0.7));
                    continue;
                }
                LautArt::Gurt => Ton::Gurt,
                LautArt::Abpraller => Ton::Abpraller,
                LautArt::Treffer => Ton::Panzertreffer,
                LautArt::KetteRiss => Ton::KetteRiss,
                LautArt::Stichflamme => Ton::Stichflamme,
                LautArt::Explosion => Ton::Explosion,
                LautArt::Aufschlag => Ton::Aufschlag,
                LautArt::Maschinenkanone => Ton::Maschinenkanone,
                LautArt::Raketenstart => Ton::Raketenstart,
                LautArt::Sprengung => Ton::Einschlag,
                // (the story) the arrival's train
                LautArt::Lokpfiff => Ton::Lokpfiff,
                LautArt::Blech => Ton::Blech,
                LautArt::Glas => Ton::Glas,
                LautArt::Autohupe(n) => Ton::Autohupe(n.min(3)),
                LautArt::Haustuer { auf, tor } => {
                    // (as the workshop's: the blow comes when the leaf meets its frame; a gate is heavier and takes longer)
                    let w = Wurf::neu(if auf { Ton::TuerAuf } else { Ton::TuerZu }, l.ort);
                    let w = if tor { w.g(1.6).hoehe(0.62) } else { w };
                    self.spiel(h, post, if auf { w } else { w.nach(if tor { 1.5 } else { 0.32 }) });
                    continue;
                }
            };
            self.spiel(h, post, Wurf::neu(t, l.ort + Vec3::new(0.0, 1.2, 0.0)));
        }
    }

    /// the town around: birds, the smith, the bells, the train, a dog far off
    fn stadt(&mut self, h: &Hoerbild<'_>, post: &mut Post, dt: f64) {
        let ohr = h.ohr.eye;
        for f in self.frist.iter_mut() {
            *f -= dt;
        }
        for v in self.vogel.iter_mut() {
            *v += dt;
        }
        if h.heide {
            // (a bird now and then out of a pine or a birch, crickets in the grass)
            if self.frist[F_VOGEL] <= 0.0 {
                self.frist[F_VOGEL] = self.zw(3.5, 9.0);
                let wurf = self.rng.f64();
                let (t, k) = if wurf < 0.30 { (Ton::Buchfink, 1) } else if wurf < 0.75 { (Ton::Meise, 3) } else { (Ton::Amsel, 0) };
                if self.vogel[k] > if k == 3 { 0.0 } else { 18.0 } {
                    self.vogel[k] = 0.0;
                    let p = self.ringsum(ohr, 14.0, 45.0, ohr.y + 4.0);
                    let w = Wurf::neu(t, p).g(self.zw(0.5, 0.9)).hoehe(self.zw(0.95, 1.06));
                    self.wirf(h, post, w);
                }
            }
            if self.frist[F_GRILLE] <= 0.0 {
                self.frist[F_GRILLE] = self.zw(1.0, 2.6);
                let p = self.ringsum(ohr, 4.0, 18.0, ohr.y - 1.4);
                self.spiel(h, post, Wurf::neu(Ton::Grille, p).g(0.7));
            }
            return;
        }
        // the trees within 75 m, gathered anew twice a second
        self.baum_frist -= dt;
        if self.baum_frist <= 0.0 {
            self.baum_frist = 0.5;
            self.baeume.clear();
            for b in &self.karte.baeume {
                let d = *b - ohr;
                if d.x * d.x + d.z * d.z < 75.0 * 75.0 && self.baeume.len() < 64 {
                    self.baeume.push(*b);
                }
            }
        }
        let stadtnah = (ohr - self.karte.markt).length() < 520.0;
        if self.frist[F_VOGEL] <= 0.0 {
            let viele = self.baeume.len().min(14) as f64;
            self.frist[F_VOGEL] = self.zw(0.7, 1.4) * (8.5 - 0.42 * viele) * if h.abend { 1.2 } else { 1.0 };
            self.singen(h, post, stadtnah);
        }
        // swifts: two or three pass over the roofs, calling
        if self.frist[F_SEGLER] <= 0.0 {
            self.frist[F_SEGLER] = if h.abend { self.zw(13.0, 30.0) } else { self.zw(22.0, 55.0) };
            if stadtnah {
                let (s, c) = sincos(self.zw(0.0, core::f64::consts::TAU));
                let quer = self.zw(-18.0, 18.0);
                let hoch = ohr.y + self.zw(17.0, 28.0);
                let v = Vec3::new(s, 0.0, c) * 15.0;
                let von = Vec3::new(ohr.x - s * 34.0 + c * quer, hoch, ohr.z - c * 34.0 - s * quer);
                let mut t = 0.0;
                for _ in 0..3 + self.rng.below(4) {
                    let mut w = Wurf::neu(Ton::Segler, von).g(self.zw(0.5, 1.0)).hoehe(self.zw(0.94, 1.07)).nach(t);
                    // (it flies while it waits too)
                    w.tempo = v;
                    self.wirf(h, post, w);
                    t += self.zw(0.35, 0.9);
                }
            }
        }
        if self.frist[F_GRILLE] <= 0.0 {
            self.frist[F_GRILLE] = self.zw(1.3, 3.4);
            if h.abend && self.karte.grund(ohr.x, ohr.z) == Grund::Gras {
                let p = self.ringsum(ohr, 4.0, 16.0, 0.2);
                self.spiel(h, post, Wurf::neu(Ton::Grille, p));
            }
        }
        if self.frist[F_ENTE] <= 0.0 {
            self.frist[F_ENTE] = self.zw(22.0, 60.0);
            let (p, d) = self.karte.fluss_bei(ohr);
            if d < 70.0 {
                let dz = self.zw(-25.0, 25.0);
                self.spiel(h, post, Wurf::neu(Ton::Ente, p + Vec3::new(0.0, -2.0, dz)));
            }
        }
        if self.frist[F_HUND] <= 0.0 {
            self.frist[F_HUND] = self.zw(70.0, 190.0);
            let p = self.ringsum(ohr, 90.0, 170.0, 1.0);
            self.spiel(h, post, Wurf::neu(Ton::Hund, p));
        }
        if self.frist[F_HAHN] <= 0.0 {
            self.frist[F_HAHN] = self.zw(110.0, 260.0);
            if !h.abend {
                let p = self.ringsum(ohr, 150.0, 260.0, 2.0);
                self.spiel(h, post, Wurf::neu(Ton::Hahn, p));
            }
        }
        // the smith: some blows, then the iron goes back into the fire; he rests in the evening
        if self.frist[F_SCHMIED] <= 0.0 {
            if h.abend {
                self.frist[F_SCHMIED] = 60.0;
            } else if self.schmied == 0 {
                self.schmied = 5 + self.rng.below(7) as i32;
            } else {
                self.schmied -= 1;
                let g = if self.schmied % 4 == 3 { 0.5 } else { 1.0 };
                let p = self.karte.schmiede + Vec3::new(0.0, 1.0, 0.0);
                self.spiel(h, post, Wurf::neu(Ton::Amboss, p).g(g));
                self.frist[F_SCHMIED] = if self.schmied == 0 { self.zw(28.0, 70.0) } else { self.zw(0.58, 0.68) };
            }
        }
        self.glocken(h, post);
        self.zug(h, post, dt);
    }

    /// a place around the ear, some metres off
    fn ringsum(&mut self, ohr: Vec3, nah: f64, weit: f64, y: f64) -> Vec3 {
        let (a, r) = (self.zw(0.0, core::f64::consts::TAU), self.zw(nah, weit));
        let (s, c) = sincos(a);
        Vec3::new(ohr.x + s * r, y, ohr.z + c * r)
    }

    /// a bird: in one of the trees near by, or on a roof
    fn singen(&mut self, h: &Hoerbild<'_>, post: &mut Post, stadtnah: bool) {
        let ohr = h.ohr.eye;
        let wurf = self.rng.f64();
        let baum = !self.baeume.is_empty() && (!stadtnah || self.rng.f64() < 0.35 + 0.05 * self.baeume.len() as f64);
        let (p, t) = if baum {
            let b = self.baeume[self.rng.below(self.baeume.len() as u32) as usize];
            let y = self.zw(4.0, 9.0);
            let t = match (h.abend, wurf) {
                (true, x) if x < 0.62 => Ton::Amsel,
                (true, x) if x < 0.8 => Ton::Meise,
                (false, x) if x < 0.24 => Ton::Amsel,
                (false, x) if x < 0.48 => Ton::Buchfink,
                (false, x) if x < 0.74 => Ton::Meise,
                _ => Ton::Spatz,
            };
            (Vec3::new(b.x, y, b.z), t)
        } else if stadtnah {
            let y = self.zw(7.0, 12.0);
            let t = match (h.abend, wurf) {
                (true, x) if x < 0.12 => Ton::Taube,
                (true, x) if x < 0.5 => Ton::Amsel,
                (false, x) if x < 0.3 => Ton::Taube,
                _ => Ton::Spatz,
            };
            (self.ringsum(ohr, 11.0, 34.0, y), t)
        } else {
            return;
        };
        // (the long phrases not too often: nothing that nags)
        let (k, pause) = match t {
            Ton::Amsel => (0, if h.abend { 9.0 } else { 16.0 }),
            Ton::Buchfink => (1, 21.0),
            Ton::Taube => (2, 24.0),
            _ => (3, 0.0),
        };
        if self.vogel[k] < pause {
            return;
        }
        self.vogel[k] = 0.0;
        let w = Wurf::neu(t, p).g(self.zw(0.7, 1.1)).hoehe(self.zw(0.95, 1.06));
        self.wirf(h, post, w);
        if t == Ton::Spatz {
            // (sparrows never chirp once)
            let mut z = 0.0;
            for _ in 0..1 + self.rng.below(4) {
                z += self.zw(0.16, 0.5);
                let q = self.zw(-1.5, 1.5);
                let w = Wurf::neu(Ton::Spatz, p + Vec3::new(q, 0.0, -q)).g(self.zw(0.4, 1.0)).hoehe(self.zw(0.9, 1.1)).nach(z);
                self.wirf(h, post, w);
            }
        }
    }

    /// the church: a full hour now and then; in the evening the small bell rings once
    fn glocken(&mut self, h: &Hoerbild<'_>, post: &mut Post) {
        if self.frist[F_GLOCKE] > 0.0 {
            return;
        }
        let p = self.karte.kirche + Vec3::new(0.0, 34.0, 0.0);
        if self.schlaege.1 > 0 {
            self.schlaege.1 -= 1;
            let n = self.schlaege.1;
            // (the bell swings out: the last strokes get quieter; back and forth do not sound alike)
            let g = if n % 2 == 0 { 1.0 } else { 0.8 } * self.zw(0.9, 1.0) * (0.45 + 0.08 * n.min(7) as f64);
            self.wirf(h, post, Wurf::neu(Ton::GlockeKlein, p).g(g));
            self.frist[F_GLOCKE] = if n == 0 { 560.0 } else { self.zw(0.98, 1.06) };
        } else if self.schlaege.0 > 0 {
            self.schlaege.0 -= 1;
            let g = self.zw(0.93, 1.0);
            self.wirf(h, post, Wurf::neu(Ton::GlockeGross, p).g(g));
            self.frist[F_GLOCKE] = if self.schlaege.0 == 0 { 840.0 } else { 2.35 };
        } else if h.abend && !self.gelaeutet {
            self.gelaeutet = true;
            self.schlaege.1 = 24;
        } else {
            // (the morning counts from nine, the evening from seven)
            self.schlaege.0 = if h.abend { 7 + (self.stunde + 3) % 4 } else { self.stunde };
            self.stunde = if self.stunde >= 11 { 9 } else { self.stunde + 1 };
        }
    }

    /// a train: it comes from the north, stands at the station, goes on south (its motion and its steam: zug_lage)
    fn zug(&mut self, h: &Hoerbild<'_>, post: &mut Post, dt: f64) {
        match self.zug {
            Zug::Fort => {
                if self.frist[F_ZUG] <= 0.0 {
                    self.zug = Zug::Da(0.0);
                    self.pfiffe = 0;
                }
            }
            Zug::Da(t) => {
                let t = t + dt;
                let p = self.karte.auf_gleis(zug_lage(t).0) + Vec3::new(0.0, 3.0, 0.0);
                // (a whistle before the station, one before it leaves)
                for (i, wann) in [(0u8, 9.0), (1, 74.0)] {
                    if t >= wann && self.pfiffe == i {
                        self.pfiffe += 1;
                        self.wirf(h, post, Wurf::neu(Ton::Lokpfiff, p).hoehe(if i == 0 { 1.0 } else { 0.97 }));
                    }
                }
                if t > 130.0 {
                    self.zug = Zug::Fort;
                    self.frist[F_ZUG] = self.zw(320.0, 560.0);
                } else {
                    self.zug = Zug::Da(t);
                }
            }
        }
    }

    /// every source as it is heard now, the loudest of them
    fn quellen(&mut self, h: &Hoerbild<'_>, out: &mut Vec<QuellStand>) {
        use Schiene::{Geraeusche as G, Umgebung as U};
        let mut v: Vec<QuellStand> = Vec::new();
        let ohr = h.ohr.eye;
        let me = &*self;
        let mut dazu = |id: u64, art: Art, ort: Vec3, pegel: f64, weit: Attenuation, innen: bool, schiene: Schiene, dumpf: f32| {
            let mut ziel = me.ziel(h, ort, pegel, &weit, innen);
            ziel.grenz = ziel.grenz.min(dumpf);
            v.push(QuellStand { id, art, schiene, ziel });
        };
        const OFFEN: f32 = 16_000.0;
        // the player's car
        if let (Some(w), Some(m)) = (h.wagen, me.motor) {
            if m > -0.35 {
                let an = ((m + 0.35) / 0.35).clamp(0.0, 1.0);
                // (idling, a little faster at first)
                let leer = 560.0 + 160.0 * (1.0 - (m / 2.5).clamp(0.0, 1.0));
                dazu(AB + 1, Art::Motor { drehzahl: w.drehzahl.max(leer), gas: w.gas.max(0.05) }, w.ort, (0.18 + 0.07 * w.gas) * an, inv(6.5, 120.0), false, G, OFFEN);
            }
            if w.tempo.abs() > 0.25 {
                dazu(AB + 2, Art::Rollen { tempo: w.tempo, grund: me.karte.grund(w.ort.x, w.ort.z) }, w.ort, 0.17, inv(6.0, 70.0), false, G, OFFEN);
            }
        }
        // the device on the bench
        if let Some(a) = h.bank {
            let laut = match a {
                Art::Uhr { groesse: 0, .. } => 0.2,
                Art::Uhr { .. } => 0.3,
                Art::Spieluhr { .. } => 0.8,
                _ => 0.4,
            };
            dazu(AB + 3, a, h.bankort, laut, Attenuation::linear(1.2, 9.0), true, G, OFFEN);
        }
        // the others
        let mut menge = false;
        for d in h.dauer {
            let ort = d.ort + Vec3::new(0.0, 0.8, 0.0);
            let id = d.id & (RAEDER - 1);
            match d.art {
                DauerArt::Motor { drehzahl, gas } => {
                    dazu(id, Art::Motor { drehzahl, gas }, ort, 0.13 + 0.05 * gas.clamp(0.0, 1.0), inv(6.0, 130.0), false, U, OFFEN);
                    let tempo = d.tempo.length();
                    if tempo > 0.25 {
                        dazu(id | RAEDER, Art::Rollen { tempo, grund: me.karte.grund(ort.x, ort.z) }, ort, 0.13, inv(5.0, 70.0), false, U, OFFEN);
                    }
                }
                DauerArt::Auto { drehzahl, gas, tempo, schwer } => dazu(id, Art::Auto { drehzahl, gas, tempo, schwer }, ort, 0.24 + 0.12 * gas + 0.08 * schwer, inv(6.0 + 3.0 * schwer, 260.0), false, G, OFFEN),
                DauerArt::Bahn { tempo, last } => dazu(id, Art::Bahn { tempo, last }, ort, 0.32, inv(7.0, 220.0), false, U, OFFEN),
                // (Munster) the Tiger: a big motor, and 57 t on steel tracks: the tram's rumble and wheels on stone
                DauerArt::Panzer { drehzahl, gas, tempo } => {
                    dazu(id, Art::Motor { drehzahl: 0.62 * drehzahl, gas: gas.max(0.15) }, ort, 0.42 + 0.22 * gas, inv(9.0, 220.0), false, G, OFFEN);
                    if tempo > 0.2 {
                        dazu(id | RAEDER, Art::Bahn { tempo: 1.3 * tempo, last: 0.0 }, ort, 0.5, inv(8.0, 180.0), false, G, OFFEN);
                    }
                }
                DauerArt::Rotor { dreht, last, doppelt } => dazu(id, Art::Rotor { schlaege: dreht * if doppelt { 25.0 } else { 18.5 }, last }, ort, (0.34 + 0.26 * last) * dreht, inv(16.0, 1400.0), false, G, OFFEN),
                // (a small drone: the larger the deeper, and from farther)
                DauerArt::Drohne { dreht, last, gross } => {
                    let ton = 620.0 / (1.0 + 2.2 * gross) * (0.55 + 0.45 * last) * dreht;
                    dazu(id, Art::Drohne { ton, last }, ort, (0.09 + 0.10 * gross.min(1.5)) * dreht, inv(2.5 + 5.0 * gross, 110.0 + 520.0 * gross), false, G, OFFEN)
                }
                // (a jet is heard from very far)
                DauerArt::Strahl { dreht, schub, nb } => dazu(id, Art::Strahl { dreht, schub, nb }, ort, (0.16 + 0.52 * schub + 0.34 * nb) * dreht.max(0.1), inv(26.0, 5200.0), false, G, OFFEN),
                // (the story) the arrival's train: near enough to hear its steam
                DauerArt::Lok { tempo, dampf } => dazu(id, Art::Lok { tempo, dampf }, ort + Vec3::new(0.0, 1.0, 0.0), 0.5, inv(12.0, 900.0), false, U, OFFEN),
                DauerArt::Gespann { tempo } => dazu(id, Art::Gespann { tempo }, ort, 0.4, inv(5.0, 120.0), false, U, OFFEN),
                DauerArt::Gemurmel { leute } => {
                    menge = true;
                    dazu(id, Art::Gemurmel { leute }, ort + Vec3::new(0.0, 0.7, 0.0), 0.2 + 0.02 * leute.min(10) as f64, inv(4.0, 60.0), false, U, OFFEN);
                }
            }
        }
        if h.heide {
            // (the wind over the open land: more of it the higher one is)
            let hoehe = ((ohr.y - 14.0) / 160.0).clamp(0.0, 1.0);
            let mut z = Ziel::mitte((PEGEL * (0.07 + 0.12 * hoehe)) as f32);
            z.grenz = 9000.0;
            v.push(QuellStand { id: AB + 80, art: Art::Wind { staerke: 0.45 + 0.45 * hoehe }, schiene: U, ziel: z });
            v.retain(|q| q.ziel.laut() > 0.0006);
            v.sort_by(|a, b| b.ziel.laut().total_cmp(&a.ziel.laut()));
            v.truncate(QUELLEN_MAX);
            v.sort_by_key(|q| q.id);
            self.zahl.quellen = v.len();
            out.append(&mut v);
            return;
        }
        // the market: by day a murmur over the square (less when the town's people are heard themselves), in the evening the
        // inns behind their windows
        if !h.abend {
            let da = if menge { 0.4 } else { 1.0 };
            for (i, (dx, dz, n, l)) in [(12.0, -4.0, 9u32, 0.3), (-20.0, 2.0, 5, 0.22), (-9.0, -17.0, 3, 0.18)].into_iter().enumerate() {
                dazu(AB + 10 + i as u64, Art::Gemurmel { leute: n }, me.karte.markt + Vec3::new(dx, 1.5, dz), l * da, inv(9.0, 110.0), false, U, OFFEN);
            }
        }
        for (i, q) in me.karte.gasthaus.iter().enumerate() {
            dazu(AB + 16 + i as u64, Art::Gemurmel { leute: 8 }, *q + Vec3::new(0.0, 1.8, 0.0), if h.abend { 0.3 } else { 0.09 }, inv(8.0, 70.0), false, U, 1000.0);
        }
        // water
        let (p, _) = me.karte.fluss_bei(ohr);
        dazu(AB + 30, Art::Wasser(Wasser::Fluss), p, 0.5, Attenuation::linear(10.0, 130.0), false, U, OFFEN);
        dazu(AB + 31, Art::Wasser(Wasser::Wehr), me.karte.wehr, 0.42, inv(9.0, 160.0), false, U, OFFEN);
        dazu(AB + 32, Art::Wasser(Wasser::Wehr), me.karte.bruecke + Vec3::new(0.0, -3.5, 0.0), 0.16, inv(10.0, 110.0), false, U, OFFEN);
        dazu(AB + 33, Art::Muehlrad, me.karte.muehle, 0.6, inv(8.0, 150.0), false, U, OFFEN);
        for (i, b) in me.karte.brunnen.iter().enumerate() {
            dazu(AB + 34 + i as u64, Art::Wasser(Wasser::Brunnen), *b + Vec3::new(0.0, 0.9, 0.0), 0.5, inv(5.0, 80.0), false, U, OFFEN);
        }
        // the clocks of the workshop
        for (i, (p, gr, periode, l)) in UHREN.iter().enumerate() {
            let p = h.werkstatt.welt(Vec3::new(p[0], p[1], p[2]));
            dazu(AB + 50 + i as u64, Art::Uhr { groesse: *gr, periode: *periode }, p, *l, Attenuation::linear(1.6, 13.0), true, U, OFFEN);
        }
        // the train
        if let Zug::Da(t) = me.zug {
            let (s, tempo, dampf) = zug_lage(t);
            dazu(AB + 70, Art::Lok { tempo, dampf }, me.karte.auf_gleis(s) + Vec3::new(0.0, 2.5, 0.0), 0.62, inv(26.0, 2500.0), false, U, OFFEN);
        }
        // the wind: everywhere a little, on the castle's hill a good deal
        let d = (ohr - me.karte.schloss).length();
        let hoehe = (1.0 - d / 330.0).clamp(0.0, 1.0);
        let l = PEGEL * (0.035 + 0.2 * hoehe) * (1.0 - 0.9 * me.drin);
        let mut z = Ziel::mitte(l as f32);
        z.grenz = 9000.0 - 8300.0 * me.drin as f32;
        v.push(QuellStand { id: AB + 80, art: Art::Wind { staerke: 0.32 + 0.6 * hoehe }, schiene: U, ziel: z });
        // (the loudest, then in the order of their ids: a stable order, whatever is heard how loud)
        v.retain(|q| q.ziel.laut() > 0.0006);
        v.sort_by(|a, b| b.ziel.laut().total_cmp(&a.ziel.laut()));
        v.truncate(QUELLEN_MAX);
        v.sort_by_key(|q| q.id);
        self.zahl.quellen = v.len();
        out.append(&mut v);
    }
}

/// the train t seconds into its visit: its place along the rails (m, 0 the station), its speed, its steam
pub fn zug_lage(t: f64) -> (f64, f64, f64) {
    // it rolls in at 13 m/s and brakes over its last 130 m (20 s), stands from 45 s to 78 s, then pulls away
    const V: f64 = 13.0;
    if t < 25.0 {
        (-130.0 - V * (25.0 - t), V, 0.3)
    } else if t < 45.0 {
        let u = (t - 25.0) / 20.0;
        (-130.0 * (1.0 - u) * (1.0 - u), V * (1.0 - u), 0.15 + 0.4 * u)
    } else if t < 78.0 {
        (0.0, 0.0, 0.55 - 0.35 * ((t - 45.0) / 33.0))
    } else {
        let u = t - 78.0;
        (0.5 * 0.42 * u * u, (0.42 * u).min(18.0), 1.0 - 0.6 * (u / 50.0).min(1.0))
    }
}

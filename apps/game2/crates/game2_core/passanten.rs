// passanten -- (wave 5) the people of the town: where they live, where they go, how they keep out of the way
//
//   Wer        what stays of a person: what it is (Art: a workman, a lady, a child ...), its looks (a number the window makes
//              colours and parts of), its speed, the side it keeps to, its home.  All of it follows from its number
//   Passant    what it does now (Tun), where it is, its way (wege.rs: the ways one after the other) and how far along
//   Passanten  everybody.  A tick: the traffic and the player are looked at, everybody near the focus decides (every fourth
//              tick, in turns), moves, makes room; everybody else goes along its way at its own pace without looking at anybody
//              (every tick: nobody is slower far away; it chooses where to go next every eighth tick).  Who arrives does
//              what one does there (goes in, looks into a window, talks, sits, waits), then chooses where to go next: by the
//              phase of the day (phase, set from outside: the window's morning or evening, later the story), what it is, and
//              how near it is; the market draws most
//
// The traffic and the tram show where they are about to go (umfeld.rs, Absicht).  Whoever comes to that strip of ground crosses it
// when it is out of it again a second before the vehicle's front, else it waits at its edge, from a pavement before the kerb; whoever
// is in it goes on across, back or aside, whichever is sooner done (vor_der_fahrt), and those who wait make room for him.  The vehicle
// brakes for who is in it all the same.  So a cart that stands before a crossing full of people gets on as soon as those who are on
// it are over, and the next ones go behind it.  Round what stands in the way on wheels they walk (umweg).
//
// Nobody is ever in a wall: a person stays in the discs of free ground along its way (Netz::naechste: the room there) and on
// the straight free line between a way and a place beside it; that holds whatever pushes it.  Nobody steps on a roadway but
// at a crossing, nobody begins one while something comes (kommt_etwas), whoever stands before a moving car steps aside
// (ausweichen), and everybody makes room for the player (platz_machen), who meets them as capsules (EBENE_LEUTE) near by;
// someone who cannot give way (a corner, a doorway) lets the player through: its capsule goes until they are apart.
//
// Deterministic: + - * / and lib/physics' math, each person's own generator in the state, everything in the order of the
// numbers.  Saved: all of it (section PASS), but what follows from a person's number.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::interact::Usable;
use game::save::{Reader, SaveError, Writer};
use game::story::Story;
use game::{Entity, Pose, Transform};
use physics::math::{atan2, sincos, sqrt};
use physics::{BodyId, Iso, RigidBody, Shape, Vec3};

/// (wave 5, part 2) the tram the player drives
#[path = "fahrgaeste.rs"]
pub mod fahrgaeste;

use crate::ablauf::Summe;
use crate::leben::{Hand, Teil};
use crate::orte::Orte;
use crate::spiel::DT;
use crate::umfeld::{self, Absicht, Dauerlaut, DauerArt, Hindernis, Laut, LautArt, Umfeld, VOLL};
use crate::wege::{ENG, Netz, Schritt, Suche, Zielart, AUF_FAHRBAHN, AUF_FAHRWEG, LEIB};
use crate::welt::EBENE_LEUTE;

/// how many live in the town (unless the window says otherwise: Passanten::mit_zahl).  (g2fix, 18 Dec) 450 instead of 900: the user
/// found the town too full
pub const ZAHL: usize = 450;
/// two people's middles are at least this far apart (closer only for a moment in a crush: GEDRAENGE)
pub const ABSTAND: f64 = 0.52;
pub const GEDRAENGE: f64 = 0.42;
pub const QUETSCHE: f64 = 0.34;
/// a person near the focus decides every so many ticks; one far away goes on every tick, but chooses where to go next only every so
/// many (fern)
const DENKEN: u64 = 4;
const FERN: u64 = 8;
/// the way out of a door and into it (ticks)
pub const TUER_TAKTE: u64 = 45;
/// capsules within this distance of the focus
const KAPSEL: f64 = 22.0;
/// the strip a vehicle is about to drive over (umfeld::Absicht): its half width, half a person and this much air; nobody is in
/// it later than so many seconds before the vehicle's front
const STREIFEN: f64 = 0.4;
const VORSPRUNG: f64 = 1.0;
/// who is on a strip minds what is there within so many seconds
const BALD: f64 = 5.5;
/// (over the flat plan: Gelaende::ueber) a pavement is higher than this, a roadway and the squares lower
pub const AUF_DEM_GEHWEG: f64 = -0.08;
/// someone this near can be spoken to
const ANSPRECHBAR: f64 = 5.0;

/// the phase of the day: what people are about
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Morgen,
    Mittag,
    Nachmittag,
    Abend,
}

const PHASEN: [Phase; 4] = [Phase::Morgen, Phase::Mittag, Phase::Nachmittag, Phase::Abend];

/// what a person is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    /// a man in work clothes
    Arbeiter,
    /// a man in a suit with a hat
    Buerger,
    /// a woman in a long skirt and a blouse, with a hat
    Dame,
    /// a woman with an apron and a shawl
    Magd,
    /// an old man with a stick
    Alter,
    /// an old woman
    Alte,
    Junge,
    Maedchen,
}

pub const ARTEN: [Art; 8] = [Art::Arbeiter, Art::Buerger, Art::Dame, Art::Magd, Art::Alter, Art::Alte, Art::Junge, Art::Maedchen];
/// of a hundred people so many are each of ARTEN
const ANTEILE: [u64; 8] = [22, 15, 19, 18, 6, 5, 8, 7];

impl Art {
    pub fn nummer(self) -> usize {
        ARTEN.iter().position(|a| *a == self).unwrap_or(0)
    }
    pub fn kind(self) -> bool {
        matches!(self, Art::Junge | Art::Maedchen)
    }
    pub fn alt(self) -> bool {
        matches!(self, Art::Alter | Art::Alte)
    }
    pub fn frau(self) -> bool {
        matches!(self, Art::Dame | Art::Magd | Art::Alte | Art::Maedchen)
    }
}

/// what stays of a person (all of it from its number)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wer {
    pub art: Art,
    /// the window makes the colours, the hat, the height of it
    pub aussehen: u32,
    /// how fast it walks (m/s)
    pub tempo: f64,
    /// the side it keeps to on a way: 0 a little right of the middle .. 1 far right; on a square anywhere
    pub seite: f64,
    /// its door
    pub heim: u16,
}

/// how one stands somewhere
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Haltung {
    Steht,
    /// in a group
    Redet,
    /// at a window, the notices
    Schaut,
    Sitzt,
    /// at a stop
    Wartet,
    /// sweeps before a door
    Fegt,
}

const HALTUNGEN: [Haltung; 6] = [Haltung::Steht, Haltung::Redet, Haltung::Schaut, Haltung::Sitzt, Haltung::Wartet, Haltung::Fegt];

/// what a person does
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tun {
    /// in a house
    Drin { bis: u64 },
    /// out of the door, since that tick
    Heraus { seit: u64 },
    /// into the door
    Hinein { seit: u64 },
    /// done there: it needs a new place and a way to it
    Los,
    /// from the place (Passant::her) back to its way
    Ab,
    /// along the ways
    Geht,
    /// from the way to the place
    An,
    /// from its place at a stop to the tram that stands there
    Ein,
    /// out of the tram to a place at the stop
    Aus,
    Steht { haltung: Haltung, bis: u64 },
}

/// a person
#[derive(Clone, Debug, PartialEq)]
pub struct Passant {
    pub wer: Wer,
    pub tun: Tun,
    pub ort: Vec3,
    /// how high it stands over the flat plan (a pavement 0, a roadway -0.15; eased over a kerb)
    pub hoch: f64,
    pub gier: f64,
    /// on the ground (x, z)
    pub v: [f64; 2],
    /// how far it has walked (the window's gait follows it)
    pub weg: f64,
    /// where it goes, and its place there (a group's)
    pub ziel: u16,
    pub platz: u8,
    /// the place it comes from
    pub her: u16,
    /// the ways to walk, the one it is on, how far along that one (from its node a)
    pub route: Vec<Schritt>,
    pub k: u16,
    pub s: f64,
    /// greets the player until this tick
    pub gruss: u64,
    /// since when it stands where it stands
    pub seit: u64,
    /// near the focus: it looks, makes room, has a body
    pub nah: bool,
    /// what it decided last
    soll: [f64; 2],
    /// the segment of its way (Netz::naechste searches from there)
    punkt: u32,
    /// ticks without getting on
    pub fest: u16,
    /// ticks it waits for the traffic
    pub wartet: u16,
    /// in the tram (in no house while Drin)
    faehrt: bool,
    /// the player goes through it
    durch: bool,
    /// the player pushes and it cannot give way
    bedraengt: u8,
    zufall: u64,
}

/// a number out of a generator (xorshift64*)
fn wuerfel(z: &mut u64) -> u64 {
    let mut x = *z;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *z = x;
    x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11
}

/// 0 .. 1 (not 1)
fn bruch(z: &mut u64) -> f64 {
    wuerfel(z) as f64 / (1u64 << 53) as f64
}

fn zwischen(z: &mut u64, a: f64, b: f64) -> f64 {
    a + (b - a) * bruch(z)
}

/// the start of a person's generator (splitmix64 of its number: never 0)
fn samen(nr: u64) -> u64 {
    let mut x = nr.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (x ^ (x >> 31)) | 1
}

fn takte(s: f64) -> u64 {
    (s * 60.0) as u64
}

fn wickeln(a: f64) -> f64 {
    game::camera::wrap_angle(a)
}

/// everybody (see the module header)
#[derive(Clone, Debug, Default)]
pub struct Passanten {
    pub netz: Arc<Netz>,
    pub leute: Vec<Passant>,
    pub phase: Phase,
    /// the middle of the market
    markt: Vec3,
    /// how many are there or on their way there (counted at the start of each tick)
    am_markt: u32,
    /// the places by their kind
    nach_art: Vec<Vec<u16>>,
    /// per place who holds it: a bit per place in a group
    belegt: Vec<u8>,
    suche: Suche,
    koerper: Vec<(u32, BodyId)>,
    dinge: Vec<(u32, Entity)>,
    /// the near ones by x (made anew each tick)
    reihe: Vec<(f64, u32)>,
    /// per way the least room beside its middle (a far one keeps to its side by it: am_weg)
    enge: Vec<f64>,
    /// how many live in the town (the market draws by it)
    zahl: usize,
    laute: Vec<Laut>,
    /// the tick (what benutzen needs)
    takt: u64,
    figur: Option<Vec3>,
    /// the gates of the tram the player drives (fahrgaeste.rs; None: there is no such)
    pub tore: Option<fahrgaeste::Tore>,
}

/// so many who stand where a crossing ends: nobody more goes over
const VOLL_DRUEBEN: usize = 4;
/// how far ahead a person looks for what comes (voraus_punkte): the points and the metres between them
const VORAUS_N: usize = 22;
const SCHRITT: f64 = 0.45;

/// what a person does because of what is about to drive there (vor_der_fahrt)
#[derive(Clone, Copy, Debug)]
enum Fahrt {
    /// it waits where it is
    Halt,
    /// it waits, and makes room with this velocity for one who comes out
    Platz([f64; 2]),
    /// out of the strip with this velocity
    Raus([f64; 2]),
}

/// how many a group has room for, how far from its middle they stand
const GRUPPE: u8 = 4;
const GRUPPE_R: f64 = 0.64;

/// what draws a person in a phase: per Zielart (wege::ZIELARTEN's order) a weight
fn lust(art: Art, phase: Phase) -> [f64; 19] {
    use Phase::*;
    let abend = phase == Abend;
    // Haustür Laden Werkstatt Gasthaus Schaufenster Kirche Rathaus Bahnhof Schule Haltestelle Bank Brunnen Denkmal Säule Treff Aussicht Mühle Post Schloß
    match art {
        Art::Arbeiter if abend => [7.0, 0.5, 0.5, 5.0, 0.5, 0.3, 0.0, 0.3, 0.0, 1.6, 0.6, 0.5, 0.2, 0.5, 1.8, 1.0, 0.0, 0.0, 0.0],
        Art::Arbeiter => [1.5, 1.5, 4.0, if phase == Mittag { 2.0 } else { 0.3 }, 0.4, 0.2, 0.2, 0.8, 0.0, 1.6, 0.3, 0.6, 0.2, 0.8, 1.2, 0.4, 0.8, 0.0, 0.0],
        Art::Buerger if abend => [7.0, 1.0, 0.0, 4.0, 1.5, 0.4, 0.0, 0.5, 0.0, 1.9, 0.8, 0.3, 0.8, 0.8, 1.8, 2.0, 0.0, 0.0, 0.0],
        Art::Buerger => [1.2, 2.5, 0.2, if phase == Mittag { 1.5 } else { 0.2 }, 2.0, 0.4, 1.5, 1.5, 0.0, 2.4, 0.6, 0.3, 0.8, 1.2, 1.5, 0.8, 0.0, 0.0, 0.0],
        Art::Dame if abend => [7.0, 1.0, 0.0, 0.8, 1.5, 1.0, 0.0, 0.5, 0.0, 1.6, 0.8, 0.4, 0.8, 0.4, 1.8, 2.5, 0.0, 0.0, 0.0],
        Art::Dame => [1.0, 5.0, 0.0, 0.0, 3.5, 0.8, 0.2, 0.6, 0.0, 1.6, 0.6, 0.6, 0.6, 0.6, 1.7, 1.0, 0.0, 0.0, 0.0],
        Art::Magd if abend => [9.0, 1.0, 0.0, 0.5, 0.6, 1.0, 0.0, 0.2, 0.0, 0.8, 0.5, 1.5, 0.2, 0.2, 1.6, 1.0, 0.0, 0.0, 0.0],
        Art::Magd => [2.5, 5.0, 0.2, 0.0, 1.0, 0.5, 0.1, 0.2, 0.0, 0.8, 0.2, 2.5, 0.2, 0.2, 1.5, 0.3, 0.3, 0.0, 0.0],
        Art::Alter | Art::Alte => [1.5, 1.2, 0.0, if art == Art::Alter { 1.0 } else { 0.0 }, 1.0, 1.5, 0.2, 0.0, 0.0, 0.8, 4.0, 1.5, 0.8, 0.8, 1.7, 1.5, 0.0, 0.0, 0.0],
        Art::Junge | Art::Maedchen => [1.5, 1.0, 0.2, 0.0, 2.0, 0.2, 0.0, 0.5, 0.0, 0.5, 0.3, 2.5, 2.0, 0.8, 1.7, 1.5, 0.5, 0.0, 0.0],
    }
}

/// what a passer-by says to a greeting: when (bits of PHASEN), who (bits of ARTEN), the text (German: the key of the window's
/// catalogue)
pub const SPRUECHE: [(u8, u8, &str); 34] = [
    (0b0001, 0b1111_1111, "„Guten Morgen!“"),
    (0b0001, 0b0000_0001, "„Morgen! Ich muss weiter, die Werkstatt wartet nicht.“"),
    (0b0001, 0b0000_0010, "„Guten Morgen, der Herr. Ein schöner Tag heute.“"),
    (0b0001, 0b0000_1100, "„Guten Morgen! Beim Kranz gibt es noch warme Wecken.“"),
    (0b0001, 0b0000_1000, "„Morgen! Die Eier sind schon wieder teurer geworden.“"),
    (0b0001, 0b0011_0000, "„Guten Morgen. Früher war es um diese Zeit schon heißer.“"),
    (0b0001, 0b1100_0000, "„Guten Morgen! Wissen Sie, ob heute die Straßenbahn fährt?“"),
    (0b0001, 0b0000_0101, "„Guten Morgen. Auf dem Markt ist heute ein Gedränge!“"),
    (0b0111, 0b1111_1111, "„Guten Tag!“"),
    (0b0111, 0b0000_0010, "„Guten Tag. Haben Sie schon die Zeitung gelesen? Der Zeppelin ist wieder unterwegs.“"),
    (0b0111, 0b0000_0011, "„Guten Tag. Sie sind der Erbe vom alten Haberland, nicht wahr?“"),
    (0b0111, 0b0000_1100, "„Grüß Gott! Sie wohnen jetzt in der Uhrmacherei, sagt man.“"),
    (0b0111, 0b0011_0000, "„Guten Tag. Ihr Großonkel hat mir die Standuhr gerichtet. Die geht heute noch.“"),
    (0b0111, 0b1100_0000, "„Guten Tag! Ist das Ihr Automobil in der Hafnergasse?“"),
    (0b0111, 0b0000_0001, "„Tag! Keine Zeit, der Meister schaut auf die Uhr.“"),
    (0b0111, 0b0000_0010, "„Meine Uhr geht nach. Ich komme einmal bei Ihnen vorbei.“"),
    (0b0111, 0b0000_0100, "„Guten Tag. Bei der Tuchhandlung Brandt sind neue Stoffe da.“"),
    (0b0111, 0b1100_0000, "„Ich habe den Zeppelin gesehen! Ganz bestimmt!“"),
    (0b0111, 0b0011_0000, "„Guten Tag. Passen Sie auf die Straßenbahn auf, die hält für keinen.“"),
    (0b0111, 0b0000_1000, "„Guten Tag! Das Wasser am Brunnen ist heute schön kalt.“"),
    (0b0011, 0b0000_0011, "„Guten Tag. Der Haberland fehlt der Stadt. Jede Uhr geht anders.“"),
    (0b1000, 0b1111_1111, "„Guten Abend!“"),
    (0b1000, 0b0000_0001, "„'n Abend! Jetzt geht es in den Hirsch.“"),
    (0b1000, 0b0000_0010, "„Guten Abend, der Herr. Eine milde Luft heute.“"),
    (0b1000, 0b0000_0100, "„Guten Abend. Am Fluss ist es jetzt am schönsten.“"),
    (0b1000, 0b0000_1000, "„Guten Abend! Nur noch die Wäsche, dann ist Feierabend.“"),
    (0b1000, 0b0011_0000, "„Guten Abend. Die Schwalben fliegen tief, morgen regnet es.“"),
    (0b1000, 0b1100_0000, "„Guten Abend! Wir dürfen noch bis zum Läuten draußen bleiben.“"),
    (0b1000, 0b0000_0011, "„Guten Abend. Im Goldenen Hirsch spielt heute einer Akkordeon.“"),
    (0b1000, 0b0011_0000, "„Guten Abend. In der Uhrmacherei brannte lange kein Licht mehr.“"),
    (0b1000, 0b0000_1100, "„Guten Abend. Kommen Sie gut nach Hause.“"),
    (0b1111, 0b0000_0010, "„Habe die Ehre.“"),
    (0b1111, 0b0000_1100, "„Grüß Gott!“"),
    (0b1111, 0b1100_0000, "„Haben Sie eine Uhr, die Kuckuck ruft?“"),
];

/// the hint over a person
pub const HINWEIS: &str = "Grüßen";

/// something that moves on wheels, as the people see it
struct Gefahr<'a> {
    h: &'a Hindernis,
    tempo: f64,
    /// it shows where it goes (vor_der_fahrt); the player's car does not: from its velocity (kommt_etwas, ausweichen)
    zeigt: bool,
    /// the sine and cosine of its yaw, the circle around it (everybody asks every tick how far it is)
    dreh: (f64, f64),
    radius: f64,
}

impl Gefahr<'_> {
    /// (Hindernis::lokal and abstand)
    fn lokal(&self, p: Vec3) -> [f64; 2] {
        let (s, c) = self.dreh;
        let d = p - self.h.ort;
        [d.x * c - d.z * s, -d.x * s - d.z * c]
    }

    fn abstand(&self, p: Vec3) -> f64 {
        let [x, y] = self.lokal(p);
        let (dx, dy) = ((x.abs() - self.h.halb[0]).max(0.0), (y.abs() - self.h.halb[1]).max(0.0));
        sqrt(dx * dx + dy * dy)
    }

    /// may p be nearer than `weit`
    fn nahe(&self, p: Vec3, weit: f64) -> bool {
        let (dx, dz) = (p.x - self.h.ort.x, p.z - self.h.ort.z);
        dx * dx + dz * dz < (self.radius + weit) * (self.radius + weit)
    }
}

/// the traffic near a tick's focus
fn gefahren<'a>(u: &Umfeld<'a>) -> Vec<Gefahr<'a>> {
    u.hindernisse
        .iter()
        .filter(|h| matches!(h.art, umfeld::Art::Wagen | umfeld::Art::Verkehr | umfeld::Art::Bahn))
        .map(|h| Gefahr { h, tempo: sqrt(h.tempo.x * h.tempo.x + h.tempo.z * h.tempo.z), zeigt: u.absichten.iter().any(|a| a.art == h.art && a.nr == h.nr), dreh: sincos(h.gier), radius: sqrt(h.halb[0] * h.halb[0] + h.halb[1] * h.halb[1]) + 1e-6 })
        .collect()
}

/// where a person's middle may be (a disc of the free ground), the nearest of them to a point
#[derive(Clone, Copy)]
struct Raum {
    mitte: Vec3,
    r: f64,
    /// how much room is left there (negative: outside)
    luft: f64,
}

/// how near two middles come: the longer one gets nowhere the nearer (after four seconds sideways past each other)
fn abstand_von(fest: u16) -> f64 {
    match fest {
        0..=150 => ABSTAND,
        151..=240 => GEDRAENGE,
        _ => QUETSCHE,
    }
}

impl Passanten {
    /// what a person is, from its number
    fn wer(&self, nr: usize) -> Wer {
        let mut z = samen(nr as u64 ^ 0x1912);
        let w = wuerfel(&mut z) % 100;
        let mut art = Art::Arbeiter;
        let mut summe = 0;
        for (a, n) in ARTEN.iter().zip(ANTEILE) {
            summe += n;
            if w < summe {
                art = *a;
                break;
            }
        }
        let tempo = match art {
            a if a.alt() => zwischen(&mut z, 0.7, 0.9),
            a if a.kind() => zwischen(&mut z, 1.15, 1.6),
            a if a.frau() => zwischen(&mut z, 1.05, 1.3),
            _ => zwischen(&mut z, 1.15, 1.45),
        };
        let haeuser = &self.nach_art[Zielart::Haustuer.nummer() as usize];
        let heim = if haeuser.is_empty() { 0 } else { haeuser[(wuerfel(&mut z) % haeuser.len() as u64) as usize] };
        Wer { art, aussehen: (wuerfel(&mut z) >> 16) as u32, tempo, seite: bruch(&mut z), heim }
    }

    /// the town's people over these ways (the tests give their own number)
    pub fn mit_netz(netz: Arc<Netz>, zahl: usize, start: Vec3, phase: Phase) -> Passanten {
        // (the places one can walk to from the start: not those of the hamlet, whose ways do not hang together with the town's)
        let mut erreicht = alloc::vec![false; netz.knoten.len()];
        let anfang = netz.knoten.iter().enumerate().fold((f64::INFINITY, 0), |m, (i, k)| { let d = (k.ort - start).length_sq(); if d < m.0 { (d, i) } else { m } }).1;
        let mut stapel = alloc::vec![anfang as u16];
        while let Some(k) = stapel.pop() {
            if let Some(e) = erreicht.get_mut(k as usize).filter(|e| !**e) {
                *e = true;
                stapel.extend(netz.von(k).iter().map(|v| v.1));
            }
        }
        let mut nach_art: Vec<Vec<u16>> = (0..crate::wege::ZIELARTEN.len()).map(|_| Vec::new()).collect();
        for (i, z) in netz.ziele.iter().enumerate() {
            if erreicht[netz.kanten[z.kante as usize].a as usize] {
                nach_art[z.art.nummer() as usize].push(i as u16);
            }
        }
        let b = &nach_art[Zielart::Brunnen.nummer() as usize];
        // (the market: where the fountain nearest to the start stands, the square around it)
        let markt = b
            .iter()
            .map(|&i| netz.ziele[i as usize].tuer)
            .fold(None, |m: Option<Vec3>, p| if m.is_none_or(|q| (p - start).length_sq() < (q - start).length_sq()) { Some(p) } else { m })
            .map_or(start, |p| Vec3::new(0.5 * (p.x + start.x), 0.0, 0.5 * (p.z + start.z)));
        let belegt = alloc::vec![0; netz.ziele.len()];
        let enge = netz.kanten.iter().map(|k| netz.punkte[k.von as usize..k.bis as usize].iter().fold(f64::INFINITY, |a, q| a.min(q.frei))).collect();
        let mut p = Passanten { nach_art, belegt, netz, phase, markt, enge, zahl, ..Passanten::default() };
        if p.netz.ziele.is_empty() {
            return p;
        }
        for nr in 0..zahl {
            let wer = p.wer(nr);
            let mut z = samen(nr as u64);
            let heim = p.netz.ziele[wer.heim as usize];
            let mut m = Passant {
                wer,
                tun: Tun::Drin { bis: 0 },
                ort: heim.ort,
                hoch: heim.hoch,
                gier: heim.gier,
                v: [0.0; 2],
                weg: 0.0,
                ziel: wer.heim,
                platz: 0,
                her: wer.heim,
                route: Vec::new(),
                k: 0,
                s: heim.s,
                gruss: 0,
                seit: 0,
                nah: false,
                soll: [0.0; 2],
                punkt: 0,
                fest: 0,
                wartet: 0,
                faehrt: false,
                durch: false,
                bedraengt: 0,
                zufall: 0,
            };
            // the town in the middle of its day: some at home, some where they go, most on their way
            let los = bruch(&mut z);
            if los < 0.22 {
                m.tun = Tun::Drin { bis: takte(zwischen(&mut z, 2.0, 420.0)) };
            } else {
                m.zufall = z;
                p.aufsuchen(&mut m, None);
                z = m.zufall;
                let q = p.netz.ziele[m.ziel as usize];
                let (ort, gier) = p.am_platz(&m);
                (m.ort, m.hoch, m.gier, m.s) = (ort, q.hoch, gier, q.s);
                if los < 0.55 && !q.art.tuer() {
                    m.tun = p.verweilen(&mut m, 0);
                    z = m.zufall;
                } else if los < 0.55 {
                    m.tun = Tun::Drin { bis: takte(zwischen(&mut z, 2.0, 150.0)) };
                } else {
                    // (on its way from there to somewhere else, anywhere along it: the way is found in the first ticks, geht_los)
                    m.tun = Tun::Los;
                    m.fest = 1 + (wuerfel(&mut z) % 1000) as u16;
                    // (who begins where the window draws people: at once, or many would stand at one door for a moment and then be
                    // somewhere along their way)
                    if (m.ort - start).length_sq() < (VOLL + 70.0) * (VOLL + 70.0) {
                        m.zufall = z;
                        p.geht_los(&mut m);
                        z = m.zufall;
                    }
                }
            }
            m.zufall = z;
            p.am_markt += p.zum_markt(&m) as u32;
            p.leute.push(m);
        }
        p
    }

    /// (g2fix) so many people of the town over its ways, beginning around the start (Teil::neu: ZAHL)
    pub fn mit_zahl(orte: &Orte, zahl: usize) -> Passanten {
        // (the file is built in and checked by the group passanten: ways that could not be read would be a town without people)
        let netz = Netz::eingebaut(&orte.gelaende).unwrap_or_default();
        Passanten::mit_netz(Arc::new(netz), zahl, orte.start.ort, Phase::Morgen)
    }

    /// the places people stand at that lie where something drives: nobody goes there any more (Leben::neu)
    pub fn meiden(&mut self, faehrt: impl Fn(Vec3) -> bool) {
        let netz = self.netz.clone();
        for v in &mut self.nach_art {
            v.retain(|&i| {
                let z = &netz.ziele[i as usize];
                z.art.tuer() || z.art == Zielart::Haltestelle || !faehrt(z.ort)
            });
        }
    }

    /// is m on the market's places or on its way there
    fn zum_markt(&self, m: &Passant) -> bool {
        !matches!(m.tun, Tun::Drin { .. }) && (self.netz.ziele[m.ziel as usize].ort - self.markt).length_sq() < MARKT_WEIT * MARKT_WEIT
    }

    /// where one stands at one's place, and where one looks
    fn am_platz(&self, m: &Passant) -> (Vec3, f64) {
        let z = &self.netz.ziele[m.ziel as usize];
        if z.art == Zielart::Treff {
            let (s, c) = sincos(core::f64::consts::TAU * (m.platz as f64 / GRUPPE as f64 + m.ziel as f64 * 0.137));
            return (self.netz.auf(z.ort.x + s * GRUPPE_R, z.ort.z + c * GRUPPE_R, z.hoch), atan2(s, c));
        }
        // (on a bench one looks away from it, sweeping along the street)
        let dreh = if z.art == Zielart::Bank { core::f64::consts::PI } else if matches!(m.tun, Tun::Steht { haltung: Haltung::Fegt, .. }) { if m.wer.seite < 0.5 { 2.0 } else { -2.0 } } else { 0.0 };
        (z.ort, wickeln(z.gier + dreh))
    }

    /// is a place free for one more: its number there
    fn frei_bei(&self, ziel: u16) -> Option<u8> {
        let z = &self.netz.ziele[ziel as usize];
        let b = self.belegt[ziel as usize];
        if z.art.tuer() {
            return Some(0);
        }
        let n = if z.art == Zielart::Treff { GRUPPE } else { 1 };
        (0..n).find(|k| b & (1 << k) == 0)
    }

    /// a place to go to, taken for m (`von`: where it is; None: anywhere)
    fn aufsuchen(&mut self, m: &mut Passant, von: Option<Vec3>) {
        let g = lust(m.wer.art, self.phase);
        // (the market fills to what the phase asks for: the fuller, the less it draws)
        // (for 900 people: the market's share stays when there are more or fewer)
        let soll = match self.phase { Phase::Morgen => 105.0, Phase::Mittag => 70.0, Phase::Nachmittag => 90.0, Phase::Abend => 60.0 } * (self.zahl.max(1) as f64 / 900.0);
        let voll = (1.5 - self.am_markt as f64 / soll).clamp(0.06, 1.0);
        let summe: f64 = g.iter().zip(&self.nach_art).filter(|(_, v)| !v.is_empty()).map(|(g, _)| g).sum();
        let mut best: Option<(f64, u16, u8)> = None;
        for _ in 0..10 {
            let mut w = bruch(&mut m.zufall) * summe;
            let mut art = 0;
            for (k, (g, v)) in g.iter().zip(&self.nach_art).enumerate() {
                if v.is_empty() || *g <= 0.0 {
                    continue;
                }
                art = k;
                if w < *g {
                    break;
                }
                w -= g;
            }
            let v = &self.nach_art[art];
            if v.is_empty() {
                continue;
            }
            // (one's own door more often than another's)
            let n = if art == Zielart::Haustuer.nummer() as usize && bruch(&mut m.zufall) < 0.6 { m.wer.heim } else { v[(wuerfel(&mut m.zufall) % v.len() as u64) as usize] };
            let Some(platz) = self.frei_bei(n) else { continue };
            if n == m.ziel && von.is_some() {
                continue;
            }
            let z = &self.netz.ziele[n as usize];
            let d = von.map_or(0.0, |p| (z.ort - p).length());
            let vom_markt = (z.ort - self.markt).length();
            // near by is better, the market draws, company draws more
            let mut gut = 1.0 / (60.0 + d) + if vom_markt < MARKT_WEIT { MARKT_ZUG } else { 0.0 } * (if self.phase == Phase::Abend { 0.45 } else { 1.0 });
            if z.art == Zielart::Treff && self.belegt[n as usize] != 0 {
                gut *= 5.0;
            }
            if vom_markt < MARKT_WEIT {
                gut *= voll;
            }
            // (the old and the children do not go across the whole town)
            if m.wer.art.alt() || m.wer.art.kind() {
                gut *= 120.0 / (120.0 + d);
            }
            gut *= zwischen(&mut m.zufall, 0.3, 1.0);
            if best.is_none_or(|b| gut > b.0) {
                best = Some((gut, n, platz));
            }
        }
        let (n, platz) = best.map_or((m.wer.heim, 0), |b| (b.1, b.2));
        self.verlassen(m);
        (m.ziel, m.platz) = (n, platz);
        if !self.netz.ziele[n as usize].art.tuer() {
            self.belegt[n as usize] |= 1 << platz;
        }
    }

    /// its place is free again
    fn verlassen(&mut self, m: &Passant) {
        if !self.netz.ziele[m.ziel as usize].art.tuer() {
            self.belegt[m.ziel as usize] &= !(1 << m.platz);
        }
    }

    /// what one does where one has arrived
    fn verweilen(&self, m: &mut Passant, takt: u64) -> Tun {
        let z = &mut m.zufall;
        let (haltung, a, b) = match self.netz.ziele[m.ziel as usize].art {
            Zielart::Schaufenster => (Haltung::Schaut, 7.0, 24.0),
            Zielart::Haltestelle => (Haltung::Wartet, 40.0, 110.0),
            Zielart::Bank => (Haltung::Sitzt, 60.0, 200.0),
            Zielart::Brunnen => (Haltung::Redet, 20.0, 80.0),
            Zielart::Denkmal => (Haltung::Schaut, 8.0, 25.0),
            Zielart::Saeule => (Haltung::Schaut, 10.0, 30.0),
            Zielart::Treff => (Haltung::Redet, 30.0, 130.0),
            Zielart::Aussicht => (Haltung::Steht, 12.0, 50.0),
            _ => (Haltung::Steht, 5.0, 15.0),
        };
        Tun::Steht { haltung, bis: takt + takte(zwischen(z, a, b)) }
    }

    /// the way from where m is (beside the way of the place it leaves) to its new place; false: there is none (it stays)
    fn weg_suchen(&mut self, m: &mut Passant, von: (u16, f64)) -> bool {
        let z = &self.netz.ziele[m.ziel as usize];
        match self.netz.weg(von, (z.kante, z.s), &mut self.suche) {
            Some(r) if r.len() < 4000 => {
                m.route = r;
                m.k = 0;
                m.s = von.1;
                m.punkt = self.netz.lage_flach(von.0, von.1).punkt;
                true
            }
            _ => false,
        }
    }

    /// the free ground nearest to p for someone who does what m does
    fn raum(&self, m: &Passant, p: Vec3) -> Raum {
        let mut best = Raum { mitte: p, r: 0.0, luft: f64::NEG_INFINITY };
        let mut nimm = |mitte: Vec3, r: f64| {
            let (dx, dz) = (p.x - mitte.x, p.z - mitte.z);
            let luft = r - sqrt(dx * dx + dz * dz);
            if luft > best.luft {
                best = Raum { mitte, r, luft };
            }
        };
        let weg = |kante: u16, punkt: u32, weit: u32| -> (Vec3, f64) {
            let (s, _, r, i) = self.netz.naechste(kante, p, punkt, weit);
            let (a, b) = (&self.netz.punkte[i as usize], &self.netz.punkte[i as usize + 1]);
            let l = self.netz.strecke[i as usize + 1] - self.netz.strecke[i as usize];
            let t = if l > 0.0 { (s - self.netz.strecke[i as usize]) / l } else { 0.0 };
            (a.ort + (b.ort - a.ort) * t, r)
        };
        let platz = |nimm: &mut dyn FnMut(Vec3, f64), ziel: u16| {
            let z = &self.netz.ziele[ziel as usize];
            nimm(z.ort, z.frei);
            let l = self.netz.lage_flach(z.kante, z.s);
            let (c, r) = weg(z.kante, l.punkt, 2);
            nimm(c, r);
            // the straight line between the two
            let d = l.ort - z.ort;
            let q = d.x * d.x + d.z * d.z;
            let t = if q > 1e-9 { (((p.x - z.ort.x) * d.x + (p.z - z.ort.z) * d.z) / q).clamp(0.0, 1.0) } else { 0.0 };
            nimm(z.ort + d * t, 0.02);
        };
        if m.tun == Tun::Ab {
            platz(&mut nimm, m.her);
        }
        match m.tun {
            Tun::Geht | Tun::Ab => {
                let k = m.k as usize;
                if let Some(st) = m.route.get(k) {
                    let (c, r) = weg(st.kante, m.punkt, 2);
                    nimm(c, r);
                }
                // (around a node the ways before and after)
                for q in [k.wrapping_sub(1), k + 1] {
                    if let Some(st) = m.route.get(q) {
                        let e = &self.netz.kanten[st.kante as usize];
                        let ende = if (q > k) == st.vor { e.von } else { e.bis - 2 };
                        let (c, r) = weg(st.kante, ende, 2);
                        nimm(c, r);
                    }
                }
            }
            Tun::Ein | Tun::Aus => {
                // (over the roadway between the stop and the rails, straight)
                let z = &self.netz.ziele[m.ziel as usize];
                nimm(z.ort, z.frei.max(0.1));
                if let Some((c, r)) = self.vor_dem_wagen(m.ziel, p) {
                    nimm(c, r);
                }
                let d = z.tuer - z.ort;
                let q = d.x * d.x + d.z * d.z;
                let t = if q > 1e-9 { (((p.x - z.ort.x) * d.x + (p.z - z.ort.z) * d.z) / q).clamp(0.0, 1.0) } else { 0.0 };
                nimm(Vec3::new(z.ort.x + d.x * t, z.ort.y, z.ort.z + d.z * t), 0.35);
            }
            _ => platz(&mut nimm, m.ziel),
        }
        best
    }

    /// how far m's middle is inside the ground it may be on (less than 0: outside, in a wall or on a roadway; for the tests):
    /// the discs of all points around, not only of the nearest one
    pub fn luft(&self, m: &Passant) -> f64 {
        let n = &self.netz;
        let mut best = self.raum(m, m.ort).luft;
        let mut weg = |kante: u16, punkt: u32| {
            let e = &n.kanten[kante as usize];
            for i in punkt.saturating_sub(4).max(e.von)..(punkt + 5).min(e.bis - 1) {
                let (a, b) = (&n.punkte[i as usize], &n.punkte[i as usize + 1]);
                for k in 0..9 {
                    let t = k as f64 / 8.0;
                    let c = a.ort + (b.ort - a.ort) * t;
                    let (dx, dz) = (m.ort.x - c.x, m.ort.z - c.z);
                    best = best.max(a.frei + (b.frei - a.frei) * t - sqrt(dx * dx + dz * dz));
                }
            }
        };
        if matches!(m.tun, Tun::Geht | Tun::Ab) {
            let k = m.k as usize;
            for q in [k.wrapping_sub(1), k, k + 1] {
                if let Some(st) = m.route.get(q) {
                    let e = &n.kanten[st.kante as usize];
                    weg(st.kante, if q == k { m.punkt } else if (q > k) == st.vor { e.von } else { e.bis - 2 });
                }
            }
        } else {
            let z = &n.ziele[m.ziel as usize];
            weg(z.kante, n.lage_flach(z.kante, z.s).punkt);
        }
        best
    }

    /// p, or the nearest point of the free ground
    fn hinein(&self, m: &Passant, p: Vec3) -> Vec3 {
        let r = self.raum(m, p);
        if r.luft >= 0.0 {
            return p;
        }
        let (dx, dz) = (p.x - r.mitte.x, p.z - r.mitte.z);
        let d = sqrt(dx * dx + dz * dz).max(1e-9);
        Vec3::new(r.mitte.x + dx / d * r.r, p.y, r.mitte.z + dz / d * r.r)
    }

    /// m waits on a pavement, and p is down on the roadway
    fn vom_gehweg(&self, m: &Passant, p: Vec3) -> bool {
        if m.wartet == 0 || m.hoch < AUF_DEM_GEHWEG {
            return false;
        }
        let Some(st) = m.route.get(m.k as usize) else { return false };
        let (_, _, _, i) = self.netz.naechste(st.kante, p, m.punkt, 2);
        self.netz.punkte[i as usize].marken & AUF_FAHRBAHN != 0
    }

    /// the same for a push from `von` to p: never much farther than the push (the free ground shrinks quickly at some places)
    fn schub(&self, m: &Passant, von: Vec3, p: Vec3) -> Vec3 {
        let q = self.hinein(m, p);
        let (dx, dz) = (q.x - von.x, q.z - von.z);
        let d = sqrt(dx * dx + dz * dz);
        let (ex, ez) = (p.x - von.x, p.z - von.z);
        let max = sqrt(ex * ex + ez * ez) + 0.04;
        if d <= max { q } else { Vec3::new(von.x + dx / d * max, q.y, von.z + dz / d * max) }
    }

    /// the point some metres ahead on m's way, beside its middle where m keeps
    fn voraus(&self, m: &Passant) -> Vec3 {
        self.voraus_auf(m).0
    }

    /// ... and which of m's ways it lies on
    fn voraus_auf(&self, m: &Passant) -> (Vec3, usize) {
        self.voraus_bis(m, 4.5, false)
    }

    /// ... over a square at most `weit` ahead; `mitte`: there and on every other way so far, on the way's middle
    fn voraus_bis(&self, m: &Passant, weit: f64, mitte: bool) -> (Vec3, usize) {
        let Some(st) = m.route.get(m.k as usize) else { return (m.ort, 0) };
        let n = &self.netz;
        let platz = n.kanten[st.kante as usize].art == crate::wege::Wegart::Platz;
        let mut rest = if platz || mitte { weit } else { 1.2 + 0.9 * m.wer.tempo };
        let (mut k, mut s, mut st) = (m.k as usize, m.s, *st);
        let mut am_ende = false;
        loop {
            let l = n.kanten[st.kante as usize].laenge;
            // (the last way ends at the place's own)
            let ende = if k + 1 == m.route.len() { n.ziele[m.ziel as usize].s } else if st.vor { l } else { 0.0 };
            let bis = if st.vor { ende - s } else { s - ende };
            if rest <= bis || k + 1 >= m.route.len() {
                if rest > bis {
                    am_ende = true;
                }
                let d = rest.min(bis.max(0.0));
                s = if st.vor { s + d } else { s - d };
                break;
            }
            rest -= bis.max(0.0);
            k += 1;
            st = m.route[k];
            s = if st.vor { 0.0 } else { n.kanten[st.kante as usize].laenge };
        }
        let l = n.lage_flach(st.kante, s);
        // to the right of where it goes (z grows to the south: right of (dx, dz) is (-dz, dx))
        let vz = if st.vor { 1.0 } else { -1.0 };
        let (rx, rz) = (-l.dz * vz, l.dx * vz);
        let quer = if am_ende || mitte {
            0.0
        } else if platz {
            (m.wer.seite * 2.0 - 1.0) * (l.frei * 0.8).min(3.0)
        } else {
            (0.15 + m.wer.seite * 0.9).min(l.frei * 0.85)
        };
        (l.ort + Vec3::new(rx * quer, 0.0, rz * quer), k)
    }

    /// where one goes who does not get on: a corner of the free ground may lie between it and the point far ahead (a passage between
    /// two stalls that begins beside a square: one stands at the square's edge and leans against the stall).  Then a nearer point it
    /// can go to straight; after half a second at that edge along the way's middle, until it gets on again
    fn um_die_ecke(&self, m: &Passant) -> Vec3 {
        let weit = self.voraus(m);
        let Some(st) = m.route.get(m.k as usize).filter(|_| m.fest > 0) else { return weit };
        let frei = |z: &Vec3| {
            let (dx, dz) = (z.x - m.ort.x, z.z - m.ort.z);
            let d = sqrt(dx * dx + dz * dz);
            // (one it stands at already leads nowhere)
            let l = d.max(0.5);
            d > 0.2 && [0.15, 0.3, 0.5].iter().all(|d| self.raum(m, Vec3::new(m.ort.x + dx * d / l, m.ort.y, m.ort.z + dz * d / l)).luft > -0.02)
        };
        let am_rand = m.fest > 30 && self.raum(m, m.ort).luft < 0.3;
        if !am_rand && frei(&weit) {
            return weit;
        }
        let naeher = [(1.6, false), (0.7, false), (0.7, true), (0.3, true)];
        naeher[if am_rand { 2 } else { 0 }..].iter().map(|w| self.voraus_bis(m, w.0, w.1).0).find(frei).unwrap_or_else(|| self.netz.lage_flach(st.kante, m.s).ort)
    }

    /// does a narrow piece of pavement begin just ahead with somebody in it who comes toward m (or about to enter it from the
    /// other end before m)
    fn engstelle(&self, m: &Passant, i: u32, leute: &[Passant]) -> bool {
        let Some(st) = m.route.get(m.k as usize) else { return false };
        let n = &self.netz;
        let l = n.kanten[st.kante as usize].laenge;
        let vz = if st.vor { 1.0 } else { -1.0 };
        let frei = |s: f64| n.lage_flach(st.kante, s).frei;
        let mut a = m.s + vz * 1.3;
        if a <= 0.0 || a >= l || frei(m.s) < ENG {
            return false;
        }
        if frei(a) >= ENG {
            a -= vz * 0.6;
            if frei(a) >= ENG {
                return false;
            }
        }
        let mut b = a;
        while b > 0.0 && b < l && frei(b) < ENG {
            b += vz * 0.4;
        }
        let x = m.ort.x;
        let von = self.reihe.partition_point(|r| r.0 < x - 16.0);
        self.reihe[von..].iter().take_while(|r| r.0 < x + 16.0).any(|&(_, j)| {
            let o = &leute[j as usize];
            let Some(os) = o.route.get(o.k as usize).filter(|_| j != i && o.tun == Tun::Geht) else { return false };
            if os.kante != st.kante || os.vor == st.vor {
                return false;
            }
            // (how far it is behind the narrow piece's far end, seen from m)
            let hinter = (o.s - b) * vz;
            let davor = (o.s - a) * vz;
            davor > -0.2 && (hinter < 0.0 || hinter < 1.5 && j < i)
        })
    }

    /// the point to walk to when something on wheels stands between m and `ziel`: round the corner of it that is the shorter way
    fn umweg(&self, m: &Passant, ziel: Vec3, g: &[Gefahr<'_>]) -> Vec3 {
        let mut best: Option<(f64, Vec3)> = None;
        for x in g.iter().filter(|x| x.tempo < 0.3 && x.nahe(m.ort, 3.0)) {
            let (p, q) = (x.lokal(m.ort), x.lokal(ziel));
            let (ha, hb) = (x.h.halb[0] + LEIB + 0.12, x.h.halb[1] + LEIB + 0.12);
            // does the straight line from a to b lead over it
            let durch = |a: [f64; 2], b: [f64; 2]| {
                let (mut t0, mut t1) = (0.0f64, 1.0f64);
                for (u, v, h) in [(a[0], b[0], ha), (a[1], b[1], hb)] {
                    let d = v - u;
                    if d.abs() < 1e-9 {
                        if u.abs() >= h {
                            return false;
                        }
                        continue;
                    }
                    let (s, e) = ((-h - u) / d, (h - u) / d);
                    (t0, t1) = (t0.max(s.min(e)), t1.min(s.max(e)));
                }
                t0 + 0.02 < t1
            };
            if !durch(p, q) {
                continue;
            }
            for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                let e = [a * (ha + 0.2), b * (hb + 0.2)];
                if durch(p, e) {
                    continue;
                }
                let weit = |u: [f64; 2], v: [f64; 2]| sqrt((u[0] - v[0]) * (u[0] - v[0]) + (u[1] - v[1]) * (u[1] - v[1]));
                let (s, c) = x.dreh;
                let ort = Vec3::new(x.h.ort.x + e[0] * c - e[1] * s, ziel.y, x.h.ort.z - e[0] * s - e[1] * c);
                // (behind it rather than before its nose, and on round the corner it goes to already)
                let dran = (ort.x - m.ort.x) * m.v[0] + (ort.z - m.ort.z) * m.v[1] > 0.0;
                let k = weit(p, e) + weit(e, q) + if b > 0.0 && x.zeigt { 1.5 } else { 0.0 } - if dran { 1.0 } else { 0.0 } - 4.0 * self.raum(m, ort).luft.min(0.0);
                if best.is_none_or(|b| k < b.0) {
                    best = Some((k, ort));
                }
            }
        }
        best.map_or(ziel, |b| b.1)
    }

    /// is m on a crossing
    fn auf_der_strasse(&self, m: &Passant) -> bool {
        m.route.get(m.k as usize).is_some_and(|st| self.netz.punkte[self.netz.lage_flach(st.kante, m.s).punkt as usize].marken & AUF_FAHRBAHN != 0)
    }

    /// m stands at a kerb, and over there they stand so close that it would have to wait on the roadway
    fn drueben_voll(&self, m: &Passant, i: u32, leute: &[Passant]) -> bool {
        let n = &self.netz;
        let Some(st) = m.route.get(m.k as usize) else { return false };
        // (a crossing just ahead on this way or at the beginning of the next)
        let vorn = |s: f64| if s < 0.0 || s > n.kanten[st.kante as usize].laenge { None } else { Some(n.punkte[n.lage_flach(st.kante, s).punkt as usize].marken & AUF_FAHRBAHN != 0) };
        let vz = if st.vor { 1.0 } else { -1.0 };
        if vorn(m.s) == Some(true) || vorn(m.s + vz * 0.9) == Some(false) {
            return false;
        }
        let (p, zahl, strasse) = self.voraus_punkte(m, false);
        if strasse & 0b110 == 0 {
            return false;
        }
        let Some(k) = (2..zahl).find(|k| strasse >> k & 1 == 0 && strasse >> (k - 1) & 1 != 0) else { return false };
        let ziel = p[k];
        let von = self.reihe.partition_point(|r| r.0 < ziel.x - 1.5);
        let dort = self.reihe[von..].iter().take_while(|r| r.0 < ziel.x + 1.5).filter(|r| {
            let o = &leute[r.1 as usize];
            r.1 != i && (o.ort.z - ziel.z).abs() < 1.5 && o.v[0] * o.v[0] + o.v[1] * o.v[1] < 0.2
        });
        dort.count() >= VOLL_DRUEBEN
    }

    /// where m is in the next seconds if nothing holds it: every SCHRITT metres, itself first (`zurueck`: the way it came) -> the
    /// points, how many, a bit for each that lies on a roadway
    fn voraus_punkte(&self, m: &Passant, zurueck: bool) -> ([Vec3; VORAUS_N], usize, u32) {
        let mut aus = [m.ort; VORAUS_N];
        let mut strasse = 0u32;
        let n = &self.netz;
        let gerade = |ziel: Vec3, aus: &mut [Vec3; VORAUS_N]| {
            let (dx, dz) = (ziel.x - m.ort.x, ziel.z - m.ort.z);
            let l = sqrt(dx * dx + dz * dz);
            let mut k = 1;
            while k < VORAUS_N && l > 0.05 {
                let d = (k as f64 * SCHRITT).min(l);
                aus[k] = Vec3::new(m.ort.x + dx / l * d, m.ort.y, m.ort.z + dz / l * d);
                k += 1;
                if d >= l {
                    break;
                }
            }
            k
        };
        let zahl = match m.tun {
            Tun::Geht => {
                let Some(st) = m.route.get(m.k as usize).copied() else { return (aus, 1, 0) };
                let (mut k, mut st, mut s) = (m.k as usize, st, m.s);
                // (beside the middle where it is now)
                let l = n.lage_flach(st.kante, s);
                strasse |= (n.punkte[l.punkt as usize].marken & AUF_FAHRBAHN != 0) as u32;
                let rechts = (m.ort.x - l.ort.x) * -l.dz + (m.ort.z - l.ort.z) * l.dx;
                let rechts = if st.vor { rechts } else { -rechts };
                let mut zahl = 1;
                'weg: while zahl < VORAUS_N {
                    s += if st.vor != zurueck { SCHRITT } else { -SCHRITT };
                    loop {
                        let l = n.kanten[st.kante as usize].laenge;
                        let rest = if s < 0.0 { -s } else if s > l { s - l } else { break };
                        k = if zurueck { k.wrapping_sub(1) } else { k + 1 };
                        let Some(x) = m.route.get(k) else { break 'weg };
                        st = *x;
                        s = if st.vor != zurueck { rest } else { n.kanten[st.kante as usize].laenge - rest };
                    }
                    let l = n.lage_flach(st.kante, s);
                    let q = if st.vor { rechts } else { -rechts }.clamp(-l.frei, l.frei);
                    aus[zahl] = Vec3::new(l.ort.x - l.dz * q, m.ort.y, l.ort.z + l.dx * q);
                    strasse |= ((n.punkte[l.punkt as usize].marken & AUF_FAHRBAHN != 0) as u32) << zahl;
                    zahl += 1;
                }
                zahl
            }
            _ if zurueck => 1,
            Tun::Ab => {
                let z = &n.ziele[m.her as usize];
                gerade(n.lage(z.kante, z.s).ort, &mut aus)
            }
            Tun::An | Tun::Aus | Tun::Steht { .. } => gerade(self.am_platz(m).0, &mut aus),
            Tun::Ein => gerade(n.ziele[m.ziel as usize].tuer, &mut aus),
            _ => 1,
        };
        (aus, zahl, strasse)
    }

    /// a vehicle is about to go where m is or where it wants to go (None: on as it likes)
    fn vor_der_fahrt(&self, m: &Passant, i: u32, leute: &[Passant], ab: &[Absicht], g: &[Gefahr<'_>]) -> Option<Fahrt> {
        // the strips around: each with its half width and where m is beside it
        let mut nah: [Option<(&Absicht, f64, umfeld::Streifen)>; 6] = [None; 6];
        let mut zahl = 0;
        for a in ab {
            // (who is up on a pavement is safe behind its kerb: there only what the vehicle's side would touch is the strip)
            let breit = a.halb + LEIB + if m.hoch > AUF_DEM_GEHWEG { 0.1 } else { STREIFEN };
            if zahl < nah.len() && a.nahe(m.ort, breit + SCHRITT * VORAUS_N as f64) {
                if let Some(q) = a.naechste(m.ort) {
                    nah[zahl] = Some((a, breit, q));
                    zahl += 1;
                }
            }
        }
        if zahl == 0 {
            return None;
        }
        let nah = || nah[..zahl].iter().flatten();
        // (behind its rear the strip is over; what comes only in many seconds does not matter yet)
        let drin = |a: &Absicht, breit: f64, q: &umfeld::Streifen| q.abstand < breit - 0.03 && q.zeit > -0.95 * a.dauer && q.zeit < BALD;
        let tempo = m.wer.tempo.max(0.5);
        let (pfad, n, strasse) = self.voraus_punkte(m, false);
        if !nah().any(|(a, b, q)| drin(a, *b, q)) {
            // outside: does its way lead through a strip while the vehicle is there
            for (a, breit, hier) in nah() {
                for k in 1..n {
                    let Some(q) = a.naechste(pfad[k]).filter(|q| q.abstand < *breit) else { continue };
                    let t = k as f64 * SCHRITT / tempo;
                    if t > q.zeit - VORSPRUNG && t < q.zeit + a.dauer {
                        // (up to its edge it goes on; but from the pavement it steps onto a roadway only when it gets across all of
                        // it: between the lanes and the rails there is no place to wait)
                        let mut rein = (1..=k).rev().find(|&j| j == 1 || a.naechste(pfad[j - 1]).is_none_or(|q| q.abstand >= *breit)).unwrap_or(1);
                        while strasse & 1 == 0 && rein > 1 && strasse >> (rein - 1) & 1 != 0 {
                            rein -= 1;
                        }
                        if rein > 2 {
                            break;
                        }
                        // (somebody is still on it right before m, or one who waits before m steps back: m makes room, else the one
                        // between the vehicle and those who wait for it gets out nowhere, and the vehicle waits for him)
                        for o in self.neben(m, i, leute) {
                            let (dx, dz) = (m.ort.x - o.ort.x, m.ort.z - o.ort.z);
                            if o.v[0] * o.v[0] + o.v[1] * o.v[1] < 0.5 && a.naechste(o.ort).is_some_and(|q| drin(a, *breit, &q)) {
                                let r = if hier.rechts > 0.0 { 1.0 } else { -1.0 };
                                return Some(Fahrt::Platz([-hier.dz * r * 0.7, hier.dx * r * 0.7]));
                            }
                            if o.wartet == 0 && (dx * o.soll[0] + dz * o.soll[1]) > 0.5 * sqrt(dx * dx + dz * dz) * sqrt(o.soll[0] * o.soll[0] + o.soll[1] * o.soll[1]).max(0.1) {
                                let l = sqrt(o.soll[0] * o.soll[0] + o.soll[1] * o.soll[1]).max(1e-6);
                                return Some(Fahrt::Platz([o.soll[0] / l * 0.7, o.soll[1] / l * 0.7]));
                            }
                        }
                        return Some(Fahrt::Halt);
                    }
                }
            }
            return None;
        }
        // in one, or in several (a lane, the rails, the other lane): on over all of them or back, whichever is done sooner and in
        // time.  A vehicle that stands waits for it: from that one it need not run, but it must not stay either
        let eilig = tempo * 1.3;
        let hinaus = |pfad: &[Vec3]| -> Option<f64> {
            for (k, p) in pfad.iter().enumerate().skip(1) {
                let t = k as f64 * SCHRITT / eilig;
                let mut frei = true;
                for (a, breit, hier) in nah() {
                    let Some(q) = a.naechste(*p).filter(|q| q.abstand < *breit && q.zeit > -0.95 * a.dauer && q.zeit < BALD) else { continue };
                    frei = false;
                    // (beside its body: never towards it)
                    if hier.abstand < *breit && hier.zeit < 0.4 && hier.zeit > -a.dauer && q.zeit < 0.8 && q.abstand < hier.abstand - 0.03 {
                        return None;
                    }
                    // (one that stands waits for those before it; nobody else goes there)
                    if (a.tempo > 0.3 || !drin(a, *breit, hier)) && t > q.zeit - if drin(a, *breit, hier) { 0.2 } else { 0.8 } && t < q.zeit + a.dauer {
                        return None;
                    }
                }
                if frei {
                    return Some(t);
                }
            }
            None
        };
        let (zurueck, z, _) = self.voraus_punkte(m, true);
        // the ways out: on, back, aside; what each costs (s), and what it already does costs less (else it would turn round and round)
        let dran = |x: f64, z: f64| if x * m.soll[0] + z * m.soll[1] > 0.3 { 1.5 } else { 0.0 };
        // (where others stand it is no way out, or a slow one)
        let voll = |x: f64, z: f64| {
            let p = [m.ort.x + x * 0.6, m.ort.z + z * 0.6];
            self.neben(m, i, leute).any(|o| (o.ort.x - p[0]) * (o.ort.x - p[0]) + (o.ort.z - p[1]) * (o.ort.z - p[1]) < 0.45 * 0.45 && o.v[0] * o.v[0] + o.v[1] * o.v[1] < 0.1) || g.iter().any(|b| b.nahe(m.ort, 1.0) && b.abstand(Vec3::new(p[0], m.ort.y, p[1])) < LEIB + 0.1)
        };
        let mut best: (f64, [f64; 2]) = (f64::INFINITY, [0.0; 2]);
        for (pfad, preis) in [(&pfad[..n], 0.0), (&zurueck[..z], 1.2)] {
            let Some(t) = hinaus(pfad) else { continue };
            let p = pfad[2.min(pfad.len() - 1)];
            let (dx, dz) = (p.x - m.ort.x, p.z - m.ort.z);
            let l = sqrt(dx * dx + dz * dz);
            if l < 0.1 {
                continue;
            }
            let (x, z) = (dx / l, dz / l);
            let k = t + preis - dran(x, z) + if voll(x, z) { 3.0 } else { 0.0 };
            if k < best.0 {
                best = (k, [x * eilig, z * eilig]);
            }
        }
        // (aside, out of the one that is here first, one that moves before one that stands; to the nearer side where there is room)
        let (_, breit, hier) = nah().filter(|(a, b, q)| drin(a, *b, q)).min_by(|x, y| (x.0.tempo < 0.3, x.2.zeit).partial_cmp(&(y.0.tempo < 0.3, y.2.zeit)).unwrap_or(core::cmp::Ordering::Equal))?;
        let (rx, rz) = (-hier.dz, hier.dx);
        let hin = if hier.rechts > 0.02 || hier.rechts > -0.02 && m.wer.seite < 0.5 { 1.0 } else { -1.0 };
        for (seite, preis) in [(hin, 0.8), (-hin, 1.2)] {
            // (beside its body there is no other side)
            if seite != hin && hier.zeit < 0.4 {
                continue;
            }
            let noetig = breit + 0.05 - hier.rechts * seite;
            for (laengs, mehr) in [(0.0, 0.0), (0.7, 0.3), (-0.7, 0.4)] {
                let (x, z) = (rx * seite + hier.dx * laengs, rz * seite + hier.dz * laengs);
                let l = sqrt(x * x + z * z);
                let p = Vec3::new(m.ort.x + x * noetig, m.ort.y, m.ort.z + z * noetig);
                let luft = self.raum(m, p).luft;
                let (x, z) = (x / l, z / l);
                let k = noetig * l / eilig + preis + mehr - dran(x, z) + if luft < 0.0 { 1.0 - luft * 5.0 } else { 0.0 } + if voll(x, z) { 3.0 } else { 0.0 };
                if k < best.0 {
                    let v = if hier.zeit < 0.0 { (noetig * l / 0.6).clamp(0.8, 2.6) } else { (noetig * l / (hier.zeit - 0.5).max(0.3)).clamp(1.0, 3.6) };
                    best = (k, [x * v, z * v]);
                }
            }
        }
        Some(Fahrt::Raus(best.1))
    }

    /// the others within a step of m (self.reihe: the near ones along x)
    fn neben<'a>(&'a self, m: &'a Passant, i: u32, leute: &'a [Passant]) -> impl Iterator<Item = &'a Passant> + 'a {
        let von = self.reihe.partition_point(|r| r.0 < m.ort.x - 0.9);
        self.reihe[von..].iter().take_while(move |r| r.0 < m.ort.x + 0.9).filter(move |r| r.1 != i).map(move |r| &leute[r.1 as usize]).filter(move |o| (o.ort.z - m.ort.z).abs() < 0.9 && (o.ort.y - m.ort.y).abs() < 1.0)
    }

    /// (for the tests' reports) what person i waits for, as far as it can be told from outside a tick
    pub fn steht_weil(&self, i: usize, ab: &[Absicht]) -> String {
        let m = &self.leute[i];
        let mut aus = format!("{i} {:?} bei ({:.2}, {:.2}), soll {:.2} {:.2}, v {:.2} {:.2}, wartet {}, fest {}, {:?}", m.tun, m.ort.x, m.ort.z, m.soll[0], m.soll[1], m.v[0], m.v[1], m.wartet, m.fest, self.vor_der_fahrt(m, i as u32, &self.leute, ab, &[]));
        for a in ab.iter().filter(|a| a.nahe(m.ort, 8.0)) {
            if let Some(q) = a.naechste(m.ort) {
                aus += &format!("; {:?} {}: {:.2} m von {:.2}, in {:.1} s (dauert {:.1}), v {:.1}, ab ({:.1}, {:.1})", a.art, a.nr, q.abstand, a.halb + LEIB + STREIFEN, q.zeit, a.dauer, a.tempo, a.punkte[Absicht::KOERPER][0], a.punkte[Absicht::KOERPER][1]);
            }
        }
        let (p, n, _) = self.voraus_punkte(m, false);
        aus += &format!("; weiter zu ({:.1}, {:.1}), ({:.1}, {:.1}), ({:.1}, {:.1})", p[2.min(n - 1)].x, p[2.min(n - 1)].z, p[6.min(n - 1)].x, p[6.min(n - 1)].z, p[n - 1].x, p[n - 1].z);
        for (j, o) in self.leute.iter().enumerate() {
            let d = o.ort - m.ort;
            if j != i && o.nah && d.x * d.x + d.z * d.z < 1.2 {
                aus += &format!("; daneben {j} {:?} ({:.2}, {:.2})", o.tun, o.ort.x, o.ort.z);
            }
        }
        aus
    }

    /// does something come across the next stretch of roadway on m's way, so that it must wait at its edge
    fn kommt_etwas(&self, m: &Passant, g: &[Gefahr<'_>]) -> bool {
        if g.iter().all(|g| g.tempo < 0.3 || g.zeigt) {
            return false;
        }
        let Some(st) = m.route.get(m.k as usize) else { return false };
        let n = &self.netz;
        // from the kerb ahead (within 1.3 m) to the far side: up to 14 m of the way
        let (mut k, mut st, mut s) = (m.k as usize, *st, m.s);
        let mut gegangen = 0.0;
        let mut drauf = false;
        let mut stellen: [(Vec3, f64); 16] = [(Vec3::ZERO, 0.0); 16];
        let mut zahl = 0;
        while gegangen < 14.0 && zahl < 16 {
            let l = n.lage_flach(st.kante, s);
            let marke = n.punkte[l.punkt as usize].marken & (AUF_FAHRBAHN | AUF_FAHRWEG) != 0;
            if marke {
                if !drauf && gegangen < 0.35 {
                    // (already on it: on across)
                    return false;
                }
                if !drauf && gegangen > 1.3 {
                    return false;
                }
                drauf = true;
                stellen[zahl] = (l.ort, gegangen / m.wer.tempo.max(0.5));
                zahl += 1;
            } else if drauf {
                break;
            } else if gegangen > 1.3 {
                return false;
            }
            let schritt = if drauf { 0.8 } else { 0.35 };
            gegangen += schritt;
            s += if st.vor { schritt } else { -schritt };
            let l = n.kanten[st.kante as usize].laenge;
            if s < 0.0 || s > l {
                k += 1;
                let Some(x) = m.route.get(k) else { break };
                let rest = if s < 0.0 { -s } else { s - l };
                st = *x;
                let l = n.kanten[st.kante as usize].laenge;
                s = if st.vor { rest.min(l) } else { (l - rest).max(0.0) };
            }
        }
        for x in g.iter().filter(|x| x.tempo >= 0.3 && !x.zeigt) {
            // (too far to be here before the person is over)
            if x.h.abstand(m.ort) > 8.0 + x.tempo * 9.0 {
                continue;
            }
            // (the longer it waits the smaller a gap does)
            let rand = if m.wartet > 900 { 0.7 } else { 1.2 };
            for &(p, t) in &stellen[..zahl] {
                for dt in [-1.0, -0.4, 0.2, 0.8, 1.4, 2.0] {
                    let t = t + dt;
                    if t < 0.0 {
                        continue;
                    }
                    let h = Hindernis { ort: x.h.ort + x.h.tempo * t, ..*x.h };
                    if h.abstand(p) < rand {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// a car or the tram comes at m: where to, and how fast (None: nothing does)
    fn ausweichen(&self, m: &Passant, g: &[Gefahr<'_>]) -> Option<[f64; 2]> {
        let mut best: Option<(f64, [f64; 2])> = None;
        // (the lanes that matter now: to their right, how far m is to the right of the middle, half their width, when they are here)
        let mut spuren: [(f64, f64, f64, f64, f64); 4] = [(0.0, 0.0, 0.0, 0.0, 0.0); 4];
        let mut zahl = 0;
        for x in g {
            if x.tempo < 0.4 || x.zeigt {
                continue;
            }
            let d = m.ort - x.h.ort;
            if d.x * d.x + d.z * d.z > 45.0 * 45.0 {
                continue;
            }
            // in the frame of where it goes: along its velocity, and to the right of it
            let (ex, ez) = (x.h.tempo.x / x.tempo, x.h.tempo.z / x.tempo);
            let (rx, rz) = (-ez, ex);
            let (vor, quer) = (d.x * ex + d.z * ez, d.x * rx + d.z * rz);
            // (its box around that frame: a car that slides sideways is wide)
            let (s, c) = sincos(x.h.gier);
            let (fx, fz) = (-s, -c);
            let lauf = (fx * ex + fz * ez).abs();
            let schief = (fx * rx + fz * rz).abs();
            let halb_l = x.h.halb[1] * lauf + x.h.halb[0] * schief;
            let halb_b = x.h.halb[0] * lauf + x.h.halb[1] * schief;
            let t = (vor - halb_l) / x.tempo;
            let zeit = 1.3 + halb_b;
            if vor < -halb_l - 0.5 || t > zeit {
                continue;
            }
            // (it may steer: the farther away, the wider its lane)
            let breit = halb_b + 0.6 + 0.05 * vor.max(0.0).min(8.0);
            if quer.abs() < breit + 2.5 && zahl < 4 {
                spuren[zahl] = (rx, rz, quer, halb_b, t);
                zahl += 1;
            }
            if quer.abs() >= breit {
                continue;
            }
            let noetig = breit - quer.abs();
            let hin = if quer.abs() < 0.04 { if m.wer.seite < 0.5 { 1.0 } else { -1.0 } } else if quer > 0.0 { 1.0 } else { -1.0 };
            // is there room on this side, else on the other while there is time
            let platz = |vz: f64, weit: f64| self.raum(m, Vec3::new(m.ort.x + rx * vz * weit, m.ort.y, m.ort.z + rz * vz * weit)).luft;
            let drueben = breit + quer.abs();
            let vz = if platz(hin, noetig) < -0.1 && platz(-hin, drueben) > platz(hin, noetig) && drueben / 3.6 < t { -hin } else { hin };
            // (aside, and a little away with it)
            let (mut dx, mut dz) = (rx * vz + ex * 0.25, rz * vz + ez * 0.25);
            if best.is_some_and(|b| t >= b.0) {
                continue;
            }
            // no room to either side (before a shop window, in a doorway): toward the free ground around that is farthest from its
            // lane, a step away from its path at least
            if platz(vz, noetig) < -0.1 {
                let mut weiteste = 0.0;
                for (a, b) in [(1.0, 0.0), (0.7, 0.7), (0.0, 1.0), (-0.7, 0.7), (-1.0, 0.0), (-0.7, -0.7), (0.0, -1.0), (0.7, -0.7)] {
                    for weit in [0.8, 2.2] {
                        let p = self.hinein(m, Vec3::new(m.ort.x + (ex * a + rx * b) * weit, m.ort.y, m.ort.z + (ez * a + rz * b) * weit));
                        let (px, pz) = (p.x - m.ort.x, p.z - m.ort.z);
                        let neu = quer + px * rx + pz * rz;
                        // (over to the far side only while there is time)
                        if neu * quer < 0.0 && drueben / 3.6 >= t {
                            continue;
                        }
                        let gewinn = neu.abs().min(breit) - quer.abs() - 0.05 * sqrt(px * px + pz * pz);
                        if gewinn > weiteste + 1e-6 {
                            (weiteste, dx, dz) = (gewinn, px, pz);
                        }
                    }
                }
            }
            let l = sqrt(dx * dx + dz * dz).max(1e-6);
            let eile = if t < 1.0 { 3.8 } else { 2.6 };
            best = Some((t, [dx / l * eile, dz / l * eile]));
        }
        let (t, v) = best?;
        if zahl < 2 {
            return Some(v);
        }
        // between two of them (a car beside the tram): where the nearer one is farthest, standing still if that is here
        let mut wahl = (f64::NEG_INFINITY, [0.0; 2]);
        for (a, b) in [(0.0, 0.0), (1.0, 0.0), (0.7, 0.7), (0.0, 1.0), (-0.7, 0.7), (-1.0, 0.0), (-0.7, -0.7), (0.0, -1.0), (0.7, -0.7)] {
            for weit in [0.35, 0.9, 2.2] {
                let p = self.hinein(m, Vec3::new(m.ort.x + a * weit, m.ort.y, m.ort.z + b * weit));
                let (px, pz) = (p.x - m.ort.x, p.z - m.ort.z);
                let l = sqrt(px * px + pz * pz);
                let mut luft = 0.5f64;
                for &(rx, rz, quer, halb_b, t) in &spuren[..zahl] {
                    let neu = quer + px * rx + pz * rz;
                    luft = luft.min(if neu * quer < 0.0 && l / 3.4 >= t { -1.0 } else { neu.abs() - halb_b - LEIB });
                }
                let gut = luft - 0.03 * l;
                if gut > wahl.0 + 1e-6 {
                    wahl = (gut, if l > 0.02 { let f = (if t < 1.0 { 3.8 } else { 2.6f64 }).min(l * 8.0); [px / l * f, pz / l * f] } else { [0.0; 2] });
                }
            }
        }
        Some(wahl.1)
    }

    /// the velocity m takes to get on without running into anybody: of some turned and slowed ones the best
    fn waehlen(&self, m: &Passant, i: u32, wunsch: [f64; 2], leute: &[Passant], figur: Option<(Vec3, Vec3)>, g: &[Gefahr<'_>]) -> [f64; 2] {
        let w = sqrt(wunsch[0] * wunsch[0] + wunsch[1] * wunsch[1]);
        if w < 0.02 {
            return [0.0; 2];
        }
        // who is near: place, velocity, the distance kept, whether it looks too
        let mut nahe: [(f64, f64, f64, f64, f64, bool); 14] = [(0.0, 0.0, 0.0, 0.0, 0.0, false); 14];
        let mut n = 0;
        let x = m.ort.x;
        let von = self.reihe.partition_point(|r| r.0 < x - 3.2);
        for &(rx, j) in &self.reihe[von..] {
            if rx > x + 3.2 || n == 13 {
                break;
            }
            if j == i {
                continue;
            }
            let o = &leute[j as usize];
            let (dx, dz) = (o.ort.x - m.ort.x, o.ort.z - m.ort.z);
            if dx * dx + dz * dz > 3.2 * 3.2 {
                continue;
            }
            let r = match abstand_von(m.fest) { a if a < ABSTAND => a + 0.02, a => a + 0.06 };
            nahe[n] = (dx, dz, o.v[0], o.v[1], r, matches!(o.tun, Tun::Geht | Tun::An | Tun::Ab | Tun::Ein | Tun::Aus) && o.v[0] * o.v[0] + o.v[1] * o.v[1] > 0.02);
            n += 1;
        }
        if let Some((p, v)) = figur {
            let (dx, dz) = (p.x - m.ort.x, p.z - m.ort.z);
            if dx * dx + dz * dz < 5.0 * 5.0 {
                nahe[n] = (dx, dz, v.x, v.z, 0.75, false);
                n += 1;
            }
        }
        let wagen: Vec<&Gefahr<'_>> = g.iter().filter(|x| x.nahe(m.ort, 4.0) && x.abstand(m.ort) < 4.0).collect();
        if n == 0 && wagen.is_empty() {
            return wunsch;
        }
        let (ux, uz) = (wunsch[0] / w, wunsch[1] / w);
        let mut best = (f64::INFINITY, [0.0; 2]);
        // (cosine and sine of 0, 17, 35, 57, 86 degrees, to the right first)
        const DREH: [(f64, f64); 9] = [(1.0, 0.0), (0.956, 0.292), (0.956, -0.292), (0.819, 0.574), (0.819, -0.574), (0.545, 0.839), (0.545, -0.839), (0.07, 0.998), (0.07, -0.998)];
        for (ti, f) in [1.0, 0.62, 0.3, 0.0].into_iter().enumerate() {
            for (di, (c, s)) in DREH.into_iter().enumerate() {
                if f == 0.0 && di > 0 {
                    break;
                }
                // (right: the direction turned toward (-uz, ux))
                let v = [(ux * c - uz * s) * w * f, (uz * c + ux * s) * w * f];
                let mut k = (1.0 - c) * 1.1 + (1.0 - f) * 0.9 + if s < 0.0 { 0.06 } else { 0.0 };
                let _ = ti;
                // (on from what it did)
                let (ax, az) = (v[0] - m.v[0], v[1] - m.v[1]);
                k += 0.18 * sqrt(ax * ax + az * az);
                for q in &nahe[..n] {
                    // (two that look share the turn: each does half)
                    let (rx, rz) = if q.5 { (2.0 * v[0] - m.v[0] - q.2, 2.0 * v[1] - m.v[1] - q.3) } else { (v[0] - q.2, v[1] - q.3) };
                    let a = rx * rx + rz * rz;
                    let b = q.0 * rx + q.1 * rz;
                    let c2 = q.0 * q.0 + q.1 * q.1 - q.4 * q.4;
                    if c2 < 0.0 {
                        // (too near already: away from it is right, toward it is not)
                        if b > 0.0 {
                            k += 3.0 + b;
                        }
                        continue;
                    }
                    let det = b * b - a * c2;
                    if b <= 0.0 || det <= 0.0 || a < 1e-9 {
                        continue;
                    }
                    let t = (b - sqrt(det)) / a;
                    if t < 2.6 {
                        k += 0.9 * (1.0 / (t + 0.25) - 1.0 / 2.85);
                    }
                }
                // (dearer already than the best: the rest only adds to it)
                if f > 0.0 && k < best.0 {
                    // room half a second on
                    let luft = self.raum(m, Vec3::new(m.ort.x + v[0] * 0.5, m.ort.y, m.ort.z + v[1] * 0.5)).luft;
                    if luft < 0.0 {
                        k -= luft * 4.0;
                    }
                    for x in &wagen {
                        let p = Vec3::new(m.ort.x + (v[0] - x.h.tempo.x) * 0.5, 0.0, m.ort.z + (v[1] - x.h.tempo.z) * 0.5);
                        let d = x.abstand(p);
                        if d < 0.45 {
                            k += 4.0 * (0.45 - d) + 1.0;
                        }
                    }
                }
                if k < best.0 {
                    best = (k, v);
                }
            }
        }
        best.1
    }

    /// on along the way after a move: the place along it, the next way at its end; true: at the place's own spot of the way
    fn weiter(&self, m: &mut Passant) -> bool {
        for _ in 0..4 {
            let Some(st) = m.route.get(m.k as usize).copied() else { return true };
            let (s, d, _, i) = self.netz.naechste(st.kante, m.ort, m.punkt, 2);
            let e = self.netz.kanten[st.kante as usize];
            (m.s, m.punkt) = (s, i);
            if m.k as usize + 1 >= m.route.len() {
                let z = self.netz.ziele[m.ziel as usize].s;
                return if st.vor { s >= z - 0.4 } else { s <= z + 0.4 };
            }
            let ende = if st.vor { e.laenge - s } else { s };
            let n = m.route[m.k as usize + 1];
            let en = self.netz.kanten[n.kante as usize];
            let (s2, d2, _, i2) = self.netz.naechste(n.kante, m.ort, if n.vor { en.von } else { en.bis - 2 }, 2);
            // (beside a wide square's node the point it goes to may lie nearer to this way than to the next: there it is as well)
            let da = || {
                let (p, k) = self.voraus_auf(m);
                let (x, z) = (p.x - m.ort.x, p.z - m.ort.z);
                k > m.k as usize && x * x + z * z < 0.7 * 0.7
            };
            if ende > 0.3 && d2 >= d - 0.03 && !(ende < 5.0 && da()) {
                return false;
            }
            // (never off the ground of the way before: short ways around a wide place's node)
            let alt = (m.k, m.s, m.punkt);
            m.k += 1;
            (m.s, m.punkt) = (s2, i2);
            if self.luft(m) < NEBEN {
                (m.k, m.s, m.punkt) = alt;
                return false;
            }
        }
        false
    }

    /// the height under m over the flat plan
    fn hoehe(&self, m: &Passant) -> f64 {
        match m.tun {
            Tun::Geht | Tun::Ab => {
                let Some(st) = m.route.get(m.k as usize) else { return m.hoch };
                let l = self.netz.lage_flach(st.kante, m.s);
                let (dx, dz) = (m.ort.x - l.ort.x, m.ort.z - l.ort.z);
                self.netz.flach(st.kante, m.s, -dx * l.dz + dz * l.dx)
            }
            // (between a stop on the pavement and the rails: the kerb about a person's width before its place)
            Tun::Ein | Tun::Aus => {
                let z = &self.netz.ziele[m.ziel as usize];
                let (dx, dz) = (m.ort.x - z.ort.x, m.ort.z - z.ort.z);
                if z.hoch > -0.1 && dx * dx + dz * dz > (z.frei + 0.5) * (z.frei + 0.5) { z.hoch - 0.15 } else { z.hoch }
            }
            _ => self.netz.ziele[m.ziel as usize].hoch,
        }
    }

    /// one near the focus moves by what it decided
    fn bewegen(&self, m: &mut Passant, eile: bool) {
        let max = if eile { 16.0 } else { 5.0 } * DT;
        let (dx, dz) = (m.soll[0] - m.v[0], m.soll[1] - m.v[1]);
        let d = sqrt(dx * dx + dz * dz);
        let f = if d > max { max / d } else { 1.0 };
        m.v = [m.v[0] + dx * f, m.v[1] + dz * f];
        let p = Vec3::new(m.ort.x + m.v[0] * DT, m.ort.y, m.ort.z + m.v[1] * DT);
        let q = self.hinein(m, p);
        // (the free ground shrinks quickly at some places: onto it at a run, not at once)
        let (qx, qz) = (q.x - m.ort.x, q.z - m.ort.z);
        let weit = sqrt(qx * qx + qz * qz);
        let q = if weit > 0.08 { Vec3::new(m.ort.x + qx / weit * 0.08, q.y, m.ort.z + qz / weit * 0.08) } else { q };
        // (at the edge of the free ground it goes along it, not against it)
        if q != p {
            m.v = [(q.x - m.ort.x) / DT, (q.z - m.ort.z) / DT];
            let l = sqrt(m.v[0] * m.v[0] + m.v[1] * m.v[1]);
            if l > 4.2 {
                m.v = [m.v[0] / l * 4.2, m.v[1] / l * 4.2];
            }
        }
        m.ort = q;
    }

    /// m goes `weit` metres along its ways (m.k, m.s); true: it is at the end of the last, its place's own spot of the way
    fn entlang(&self, m: &mut Passant, weit: f64) -> bool {
        let mut rest = weit;
        loop {
            let Some(st) = m.route.get(m.k as usize).copied() else { return true };
            let letzter = m.k as usize + 1 == m.route.len();
            let l = self.netz.kanten[st.kante as usize].laenge;
            let ende = if letzter { self.netz.ziele[m.ziel as usize].s } else if st.vor { l } else { 0.0 };
            let bis = if st.vor { ende - m.s } else { m.s - ende };
            if rest < bis {
                m.s += if st.vor { rest } else { -rest };
                return false;
            }
            if letzter {
                m.s = ende;
                return true;
            }
            rest -= bis.max(0.0);
            m.k += 1;
            let n = m.route[m.k as usize];
            let e = &self.netz.kanten[n.kante as usize];
            (m.s, m.punkt) = if n.vor { (0.0, e.von) } else { (e.laenge, e.bis - 2) };
        }
    }

    /// how far from the middle of a way a far one keeps: on its side as a near one does on a pavement (voraus_auf), but as far
    /// along the whole way as its narrowest place allows (the room beside a way changes from point to point, and one who looks at
    /// nobody would go to and fro with it)
    fn seite_fern(&self, m: &Passant, kante: u16) -> f64 {
        (0.15 + m.wer.seite * 0.9).min(self.enge.get(kante as usize).copied().unwrap_or(0.0).max(0.0) * 0.85)
    }

    /// where m walks at m.s on its way (seite_fern), the way's direction there
    fn am_weg(&self, m: &mut Passant) -> (Vec3, f64, f64) {
        let Some(st) = m.route.get(m.k as usize).copied() else { return (m.ort, 0.0, 0.0) };
        let l = self.netz.lage_flach(st.kante, m.s);
        m.punkt = l.punkt;
        let vz = if st.vor { 1.0 } else { -1.0 };
        let quer = self.seite_fern(m, st.kante);
        (self.netz.auf(l.ort.x - l.dz * vz * quer, l.ort.z + l.dx * vz * quer, l.hoch), l.dx * vz, l.dz * vz)
    }

    /// the point `weit` metres ahead of m.s on its ways where a far one walks (at the end of the last: the place's own spot of the
    /// way).  It goes toward it at its pace, as a near one goes toward voraus: round a corner in a curve, never back
    fn voraus_fern(&self, m: &Passant, weit: f64) -> (Vec3, bool) {
        let n = &self.netz;
        let (mut k, mut s, mut rest) = (m.k as usize, m.s, weit);
        loop {
            let Some(st) = m.route.get(k).copied() else { return (m.ort, true) };
            let letzter = k + 1 == m.route.len();
            let l = n.kanten[st.kante as usize].laenge;
            let ende = if letzter { n.ziele[m.ziel as usize].s } else if st.vor { l } else { 0.0 };
            let bis = if st.vor { ende - s } else { s - ende };
            if rest < bis || letzter {
                let am_ende = rest >= bis;
                s = if am_ende { ende } else if st.vor { s + rest } else { s - rest };
                let p = n.lage_flach(st.kante, s);
                let vz = if st.vor { 1.0 } else { -1.0 };
                let quer = if am_ende { 0.0 } else { self.seite_fern(m, st.kante) };
                return (self.netz.auf(p.ort.x - p.dz * vz * quer, p.ort.z + p.dx * vz * quer, p.hoch), am_ende);
            }
            rest -= bis.max(0.0);
            k += 1;
            s = if m.route[k].vor { 0.0 } else { n.kanten[m.route[k].kante as usize].laenge };
        }
    }

    /// a far one goes a step toward a point, at most `max` metres; its velocity, its way gone (the window's gait) and where it
    /// looks follow from the step -> how far it still is from the point
    fn schritt_zu(&self, m: &mut Passant, ziel: Vec3, max: f64) -> f64 {
        let (dx, dz) = (ziel.x - m.ort.x, ziel.z - m.ort.z);
        let d = sqrt(dx * dx + dz * dz);
        let w = d.min(max);
        let f = if d > 1e-9 { w / d } else { 0.0 };
        let (sx, sz) = (dx * f, dz * f);
        m.ort.x += sx;
        m.ort.z += sz;
        m.hoch += (ziel.y - self.netz.boden(ziel.x, ziel.z) - m.hoch).clamp(-1.5 * DT, 1.5 * DT);
        m.ort.y = self.netz.boden(m.ort.x, m.ort.z) + m.hoch;
        m.v = [sx / DT, sz / DT];
        m.weg += w;
        if w > 0.2 * DT {
            let q = wickeln(atan2(-sx, -sz) - m.gier);
            m.gier = wickeln(m.gier + q.clamp(-6.0 * DT, 6.0 * DT));
        }
        d - w
    }

    /// one far from the focus, every tick: it goes along its way at its own pace, to its place and back to the way, as a near one
    /// does, but without looking at anybody (the others, the traffic); what it does next is chosen only every FERN ticks (`jetzt`).
    /// So nobody is slower or jumps far away: the saving is in the looking and choosing, not in the walking
    fn fern(&mut self, m: &mut Passant, takt: u64, jetzt: bool) {
        let tempo = m.wer.tempo;
        match m.tun {
            Tun::Geht => {
                // (m.s goes on at its pace; m goes at its pace toward a point a few steps ahead of it, as a near one does)
                let mut an = self.entlang(m, tempo * DT);
                let (ziel, ende) = self.voraus_fern(m, 1.2 + 0.9 * tempo);
                // (at the end of its way before m.s is: on to its place at once)
                an |= self.schritt_zu(m, ziel, tempo * DT) < tempo * DT && ende;
                if an {
                    m.tun = Tun::An;
                }
            }
            // (from the place it leaves to the way)
            Tun::Ab => {
                let z = &self.netz.ziele[m.her as usize];
                let p = self.netz.lage(z.kante, z.s).ort;
                if self.schritt_zu(m, p, tempo * DT) < 0.05 {
                    m.tun = Tun::Geht;
                }
            }
            Tun::An | Tun::Aus => {
                let (p, _) = self.am_platz(m);
                let (dx, dz) = (p.x - m.ort.x, p.z - m.ort.z);
                let d = sqrt(dx * dx + dz * dz);
                if self.schritt_zu(m, p, tempo.min(0.35 + 1.6 * d) * DT) < 0.02 {
                    if m.tun == Tun::Aus {
                        m.tun = Tun::Los;
                    } else {
                        self.angekommen(m, takt);
                    }
                }
            }
            // (it was about to get into a tram: back to its place at the stop)
            Tun::Ein => m.tun = Tun::An,
            Tun::Steht { .. } => {
                // (at its place, turned as it stands there: a near one pushed aside when it went far comes back at a walk)
                let (p, g) = self.am_platz(m);
                self.schritt_zu(m, p, 0.6 * DT);
                let q = wickeln(g - m.gier);
                m.gier = wickeln(m.gier + q.clamp(-3.0 * DT, 3.0 * DT));
            }
            Tun::Los if jetzt => self.geht_los(m),
            // (in a house, in its door: the tick's own clock; a way is searched for a few each tick)
            Tun::Los | Tun::Heraus { .. } | Tun::Hinein { .. } | Tun::Drin { .. } => {}
        }
    }

    /// does a tram stand at a stop's place: how far from the place, toward the rails, one gets to it
    fn bahn_da(&self, ziel: u16, g: &[Gefahr<'_>]) -> Option<f64> {
        let z = &self.netz.ziele[ziel as usize];
        if z.art != Zielart::Haltestelle {
            return None;
        }
        if let Some(t) = &self.tore {
            return self.tor_da(t, ziel).then_some(0.0);
        }
        let x = g.iter().find(|x| x.h.art == umfeld::Art::Bahn && x.tempo < 0.1 && x.abstand(z.tuer) < 0.6)?;
        // (along the line to the rails until an arm's length is left to its side)
        let d = z.tuer - z.ort;
        let l = sqrt(d.x * d.x + d.z * d.z);
        (1..200).map(|k| k as f64 * 0.05).find(|&s| s >= l || x.abstand(z.ort + d * (s / l)) <= LEIB + 0.14)
    }

    /// the point that far from a stop's place toward the rails
    fn am_gleis(&self, ziel: u16, weit: f64) -> Vec3 {
        if let Some(t) = &self.tore {
            return self.tor_bei(t, ziel);
        }
        let z = &self.netz.ziele[ziel as usize];
        let d = z.tuer - z.ort;
        let l = sqrt(d.x * d.x + d.z * d.z).max(1e-6);
        self.netz.auf(z.ort.x + d.x / l * weit, z.ort.z + d.z / l * weit, z.hoch)
    }

    /// somebody who rides gets out where a tram stands, at another stop than the one near it; false: none does now
    fn aussteigen(&mut self, m: &mut Passant, takt: u64, g: &[Gefahr<'_>]) -> bool {
        let n = self.nach_art[Zielart::Haltestelle.nummer() as usize].len();
        if n == 0 {
            return false;
        }
        let ab = wuerfel(&mut m.zufall) as usize % n;
        for k in 0..n {
            let z = self.nach_art[Zielart::Haltestelle.nummer() as usize][(ab + k) % n];
            let ort = self.netz.ziele[z as usize].ort;
            let Some(platz) = self.frei_bei(z).filter(|_| (ort - m.ort).length_sq() >= 80.0 * 80.0) else { continue };
            let Some(weit) = self.bahn_da(z, g) else { continue };
            if !self.durchs_tor(z, takt) {
                return false;
            }
            (m.ziel, m.platz, m.faehrt, m.fest) = (z, platz, false, 0);
            self.belegt[z as usize] |= 1 << platz;
            (m.ort, m.hoch) = (self.am_gleis(z, weit), self.netz.ziele[z as usize].hoch);
            m.gier = wickeln(self.netz.ziele[z as usize].gier + core::f64::consts::PI);
            m.s = self.netz.ziele[z as usize].s;
            m.tun = Tun::Heraus { seit: takt };
            return true;
        }
        false
    }

    /// in the house: how long
    fn drin(&mut self, m: &mut Passant, takt: u64) {
        // (into the tram: a ride of some minutes, then out where one stands, else home)
        if self.netz.ziele[m.ziel as usize].art == Zielart::Haltestelle {
            self.verlassen(m);
            (m.ziel, m.platz, m.faehrt, m.fest) = (m.wer.heim, 0, true, 0);
            m.tun = Tun::Drin { bis: takt + takte(zwischen(&mut m.zufall, 40.0, 150.0)) };
            m.v = [0.0; 2];
            return;
        }
        let (a, b) = match self.netz.ziele[m.ziel as usize].art {
            Zielart::Haustuer if m.ziel == m.wer.heim => (60.0, if self.phase == Phase::Abend { 900.0 } else { 300.0 }),
            Zielart::Gasthaus => (120.0, 400.0),
            Zielart::Kirche => (90.0, 300.0),
            _ => (25.0, 160.0),
        };
        m.tun = Tun::Drin { bis: takt + takte(zwischen(&mut m.zufall, a, b)) };
        m.v = [0.0; 2];
    }

    /// at the place: into the door, or what one does there
    fn angekommen(&self, m: &mut Passant, takt: u64) {
        m.seit = takt;
        m.fest = 0;
        // (now and then somebody takes a broom first)
        let z = self.netz.ziele[m.ziel as usize].art;
        if matches!(m.wer.art, Art::Magd | Art::Arbeiter) && matches!(z, Zielart::Haustuer | Zielart::Ladentuer | Zielart::Werkstatt) && self.phase != Phase::Abend && bruch(&mut m.zufall) < 0.07 {
            m.tun = Tun::Steht { haltung: Haltung::Fegt, bis: takt + takte(zwischen(&mut m.zufall, 25.0, 80.0)) };
            return;
        }
        m.tun = if self.netz.ziele[m.ziel as usize].art.tuer() { Tun::Hinein { seit: takt } } else { self.verweilen(m, takt) };
        m.fest = 0;
    }

    /// the place done with: a new one, the way there.  (A person the town begins with, `fest` from 1 on: somewhere along it)
    fn geht_los(&mut self, m: &mut Passant) {
        let alt = self.netz.ziele[m.ziel as usize];
        m.her = m.ziel;
        self.aufsuchen(m, Some(alt.ort));
        if !self.weg_suchen(m, (alt.kante, alt.s)) {
            // (no way there: home, or wait a little)
            self.verlassen(m);
            (m.ziel, m.platz) = (m.wer.heim, 0);
            if !self.weg_suchen(m, (alt.kante, alt.s)) {
                m.tun = Tun::Drin { bis: self.takt + 600 };
                return;
            }
        }
        m.tun = if m.fest == 0 { Tun::Ab } else { Tun::Geht };
        if m.fest > 0 {
            let l: f64 = m.route.iter().map(|s| self.netz.kanten[s.kante as usize].laenge).sum();
            let f = m.fest as f64 / 1000.0;
            if self.entlang(m, l * f) {
                m.tun = Tun::An;
            }
            let (p, dx, dz) = self.am_weg(m);
            m.ort = p;
            if dx * dx + dz * dz > 0.25 {
                m.gier = atan2(-dx, -dz);
            }
            m.v = [dx * m.wer.tempo, dz * m.wer.tempo];
        }
        m.fest = 0;
    }

    /// everybody makes room for the player (and for each other, for what stands in the way)
    fn platz_machen(&self, leute: &mut [Passant], figur: Option<(Vec3, Vec3)>, g: &[Gefahr<'_>]) {
        // each other: pairs in the order of x, each gives half (who stands gives less)
        for _ in 0..3 {
            for a in 0..self.reihe.len() {
                let (x, i) = self.reihe[a];
                for &(x2, j) in &self.reihe[a + 1..] {
                    if x2 > x + ABSTAND + 0.3 {
                        break;
                    }
                    let (p, q) = (leute[i as usize].ort, leute[j as usize].ort);
                    let (dx, dz) = (q.x - p.x, q.z - p.z);
                    let d2 = dx * dx + dz * dz;
                    let soll = abstand_von(leute[i as usize].fest.max(leute[j as usize].fest));
                    if d2 >= soll * soll {
                        continue;
                    }
                    let d = sqrt(d2);
                    let (ux, uz) = if d > 1e-6 { (dx / d, dz / d) } else { (1.0, 0.0) };
                    let fehlt = soll - d;
                    let gewicht = |m: &Passant| if matches!(m.tun, Tun::Steht { .. }) { 0.15 } else { 1.0 };
                    let (wi, wj) = (gewicht(&leute[i as usize]), gewicht(&leute[j as usize]));
                    let (ai, aj) = (fehlt * wi / (wi + wj), fehlt * wj / (wi + wj));
                    // (who waits at the kerb is not pushed down onto the roadway)
                    let pi = self.schub(&leute[i as usize], p, Vec3::new(p.x - ux * ai, p.y, p.z - uz * ai));
                    if !self.vom_gehweg(&leute[i as usize], pi) {
                        leute[i as usize].ort = pi;
                    }
                    let pj = self.schub(&leute[j as usize], q, Vec3::new(q.x + ux * aj, q.y, q.z + uz * aj));
                    if !self.vom_gehweg(&leute[j as usize], pj) {
                        leute[j as usize].ort = pj;
                    }
                }
            }
        }
        for &(_, i) in &self.reihe {
            let m = &leute[i as usize];
            let mut p = m.ort;
            let mut geschoben = false;
            // what stands or moves on wheels: out of its box
            for x in g {
                if !x.nahe(p, LEIB + 0.08) {
                    continue;
                }
                let d = x.abstand(p);
                if d < LEIB + 0.08 {
                    let [a, b] = x.lokal(p);
                    let (s, c) = x.dreh;
                    let (ueber_a, ueber_b) = (x.h.halb[0] + LEIB + 0.1 - a.abs(), x.h.halb[1] + LEIB + 0.1 - b.abs());
                    // (out by the nearer side: right is (c, -s), front (-s, -c))
                    let (dx, dz) = if ueber_a < ueber_b { let v = if a >= 0.0 { ueber_a } else { -ueber_a }; (c * v, -s * v) } else { let v = if b >= 0.0 { ueber_b } else { -ueber_b }; (-s * v, -c * v) };
                    // (not farther in a tick than one jumps)
                    let l = sqrt(dx * dx + dz * dz);
                    let k = if l > 0.09 { 0.09 / l } else { 1.0 };
                    p = self.schub(m, p, Vec3::new(p.x + dx * k, p.y, p.z + dz * k));
                    geschoben = true;
                }
            }
            // the player: nobody pushes back
            let mut bedraengt = 0u8;
            let mut durch = m.durch;
            if let Some((f, v)) = figur {
                let (dx, dz) = (p.x - f.x, p.z - f.z);
                let d = sqrt(dx * dx + dz * dz);
                let tempo = sqrt(v.x * v.x + v.z * v.z);
                let soll = 0.28 + LEIB + if tempo > 0.3 { 0.11 } else { 0.04 };
                if d < soll {
                    // aside of where the player goes rather than along with it
                    let (ux, uz) = if d > 1e-6 { (dx / d, dz / d) } else { (1.0, 0.0) };
                    let (mut qx, mut qz) = (ux, uz);
                    if tempo > 0.3 {
                        let (ex, ez) = (v.x / tempo, v.z / tempo);
                        let vor = ux * ex + uz * ez;
                        if vor > 0.3 {
                            let (sx, sz) = (ux - ex * vor, uz - ez * vor);
                            let l = sqrt(sx * sx + sz * sz);
                            let (sx, sz) = if l > 0.05 { (sx / l, sz / l) } else if m.wer.seite < 0.5 { (-ez, ex) } else { (ez, -ex) };
                            (qx, qz) = (sx * 0.85 + ux * 0.52, sz * 0.85 + uz * 0.52);
                        }
                    }
                    let fehlt = soll - d + if tempo > 0.3 { 0.03 } else { 0.0 };
                    let versuch = |x: f64, z: f64| self.schub(m, p, Vec3::new(p.x + x * fehlt, p.y, p.z + z * fehlt));
                    let weit = |q: Vec3| { let (a, b) = (q.x - f.x, q.z - f.z); sqrt(a * a + b * b) };
                    // the first side that gives room, else the one that gives the most
                    let mut best = versuch(qx, qz);
                    for (x, z) in [(ux, uz), (-uz, ux), (uz, -ux)] {
                        if weit(best) >= soll - 0.02 {
                            break;
                        }
                        let q = versuch(x, z);
                        if weit(q) > weit(best) + 1e-6 {
                            best = q;
                        }
                    }
                    if weit(best) < soll - 0.05 {
                        bedraengt = m.bedraengt.saturating_add(1);
                    }
                    p = best;
                    geschoben = true;
                }
                // whom the player would be shut in by lets it through
                if bedraengt > 20 {
                    durch = true;
                } else if d > 0.8 {
                    durch = false;
                }
            }
            let m = &mut leute[i as usize];
            (m.bedraengt, m.durch) = (bedraengt, durch);
            if geschoben {
                m.ort = p;
            }
        }
    }

    /// the middle of m's capsule
    fn kapsel(m: &Passant) -> Iso {
        Iso::at(m.ort + Vec3::new(0.0, if m.wer.art.kind() { 0.65 } else { 0.9 }, 0.0))
    }

    fn koerper_dazu(&mut self, i: u32, h: &mut Hand<'_>) {
        let m = &self.leute[i as usize];
        let halb = if m.wer.art.kind() { 0.4 } else { 0.62 };
        if let Ok(k) = h.sim.add(RigidBody::fixed(Shape::capsule(halb, LEIB), Passanten::kapsel(m)).with_layers(EBENE_LEUTE, u32::MAX)) {
            self.koerper.push((i, k));
        }
    }

    fn ding_dazu(&mut self, i: u32, k: BodyId, h: &mut Hand<'_>) {
        let m = &self.leute[i as usize];
        let hoch = if m.wer.art.kind() { 1.05 } else { 1.42 };
        let e = h.dinge.spawn_with((Pose::at(m.ort), Usable::sphere(Vec3::new(0.0, hoch, 0.0), 0.35, HINWEIS, &format!("{}{i}", Passanten::PREFIX)).with_reach(crate::spiel::REICHWEITE).with_priority(-1).with_body(k)));
        self.dinge.push((i, e));
    }

    /// the capsules and the things to use near the player
    fn koerper_setzen(&mut self, u: &Umfeld<'_>, h: &mut Hand<'_>) {
        let da = |m: &Passant| m.nah && !matches!(m.tun, Tun::Drin { .. } | Tun::Heraus { .. } | Tun::Hinein { .. }) && !m.durch && (m.ort - u.fokus).length_sq() < KAPSEL * KAPSEL;
        let leute = &self.leute;
        self.koerper.retain(|&(i, k)| {
            let m = &leute[i as usize];
            if da(m) {
                h.sim.set_iso(k, Passanten::kapsel(m));
                true
            } else {
                h.sim.remove(k);
                false
            }
        });
        let neu: Vec<u32> = self.reihe.iter().map(|r| r.1).filter(|&i| da(&self.leute[i as usize]) && !self.koerper.iter().any(|k| k.0 == i)).collect();
        for i in neu {
            self.koerper_dazu(i, h);
        }
        // to speak to: who is within a few steps of the figure on foot
        let nah = |m: &Passant| u.figur.is_some_and(|f| (m.ort - f).length_sq() < ANSPRECHBAR * ANSPRECHBAR) && da(m);
        let leute = &self.leute;
        self.dinge.retain(|&(i, e)| {
            let m = &leute[i as usize];
            let bleibt = nah(m);
            if bleibt {
                if let Some(mut p) = h.dinge.get_mut::<Pose>(e) {
                    p.now = Transform::at(m.ort);
                    p.prev = p.now;
                }
            } else {
                h.dinge.despawn(e);
            }
            bleibt
        });
        let neu: Vec<(u32, BodyId)> = self.koerper.iter().copied().filter(|&(i, _)| nah(&self.leute[i as usize]) && !self.dinge.iter().any(|d| d.0 == i)).collect();
        for (i, k) in neu {
            self.ding_dazu(i, k, h);
        }
    }

    /// where m is in the door: 0 in the house .. 1 outside (the window fades it there)
    pub fn sichtbar(&self, m: &Passant, takt: f64) -> f64 {
        match m.tun {
            Tun::Drin { .. } => 0.0,
            Tun::Heraus { seit } => ((takt - seit as f64) / self.tuer_takte(m) as f64).clamp(0.0, 1.0),
            Tun::Hinein { seit } => 1.0 - ((takt - seit as f64) / self.tuer_takte(m) as f64).clamp(0.0, 1.0),
            _ => 1.0,
        }
    }
}

/// how far outside the next way's ground one may be when changing to it (a step in: a person's quarter of a metre to the wall
/// stays more than half)
const NEBEN: f64 = -0.1;

/// the farthest anybody gets in a tick (m)
const SPRUNG: f64 = 0.14;

/// what the market adds to a place's worth when one chooses where to go (beside 1 / (60 + metres))
const MARKT_ZUG: f64 = 0.0004;
/// how far from the fountain the market's places reach
const MARKT_WEIT: f64 = 85.0;

impl Teil for Passanten {
    const PREFIX: &'static str = "passant:";
    const TAG: [u8; 4] = *b"PASS";
    /// (2: the terrain wave: the places have their height, and how high over the plan one stands)
    const VERSION: u16 = 2;
    type Stand = Stand;

    fn neu(orte: &Orte, _h: &mut Hand<'_>) -> Passanten {
        Passanten::mit_zahl(orte, ZAHL)
    }

    fn tick(&mut self, u: &Umfeld<'_>, h: &mut Hand<'_>) {
        self.takt = u.takt;
        self.figur = u.figur;
        let mut leute = core::mem::take(&mut self.leute);
        self.am_markt = leute.iter().filter(|m| self.zum_markt(m)).count() as u32;
        let g = gefahren(u);
        let figur = u.hindernisse.iter().find(|x| x.art == umfeld::Art::Figur && x.nr == 0).map(|x| (x.ort, x.tempo));
        // (wave 5, part 2) the figures somebody keeps clear of: the player's, those of the errands and rides; each sees the nearest
        let figuren: Vec<(Vec3, Vec3)> = u.hindernisse.iter().filter(|x| x.art == umfeld::Art::Figur).map(|x| (x.ort, x.tempo)).collect();
        let bei = |p: Vec3| figuren.iter().copied().min_by(|a, b| (a.0 - p).length_sq().total_cmp(&(b.0 - p).length_sq()));
        // ---- nobody comes out of a door somebody stands at (the near ones as the last tick left them)
        let mut zu: Vec<usize> = Vec::new();
        for (i, m) in leute.iter().enumerate() {
            if matches!(m.tun, Tun::Drin { bis } if m.nah && u.takt >= bis) {
                let z = self.netz.ziele[m.ziel as usize].ort;
                let da = |p: Vec3| (p.x - z.x) * (p.x - z.x) + (p.z - z.z) * (p.z - z.z) < 0.8;
                let draussen = |o: &Passant| o.nah && !matches!(o.tun, Tun::Drin { .. } | Tun::Heraus { .. } | Tun::Hinein { .. });
                let einer = |o: &Passant| o.ziel == m.ziel && matches!(o.tun, Tun::Heraus { .. } | Tun::Hinein { .. });
                if !m.faehrt && (leute.iter().any(|o| draussen(o) && da(o.ort)) || leute[..i].iter().any(einer)) {
                    zu.push(i);
                }
            }
        }
        for i in zu {
            leute[i].tun = Tun::Drin { bis: u.takt + 40 };
        }
        // ---- near or far; who stands, rests or is in a house until a tick
        let mut gesucht = 0;
        self.reihe.clear();
        for (i, m) in leute.iter_mut().enumerate() {
            let (dx, dz) = (m.ort.x - u.fokus.x, m.ort.z - u.fokus.z);
            let weit = VOLL + if m.nah { 14.0 } else { 6.0 };
            let mut nah = dx * dx + dz * dz < weit * weit;
            // (a far one goes its way without looking: where a vehicle drives just now it becomes a near one when that is past)
            if nah && !m.nah {
                let im = |a: &Absicht| a.nahe(m.ort, 2.0) && a.naechste(m.ort).is_some_and(|q| q.abstand < a.halb + LEIB + 0.15 && q.zeit < 2.0 && q.zeit > -a.dauer);
                nah = !u.absichten.iter().any(im) && !g.iter().any(|x| x.zeigt && x.nahe(m.ort, 0.3) && x.abstand(m.ort) < 0.3);
            }
            if m.nah != nah {
                // (on at the pace it had: who comes near decides within DENKEN ticks, until then it goes on; its way's nearest point
                // is searched from where it is along it)
                (m.nah, m.soll, m.durch, m.bedraengt, m.wartet) = (nah, m.v, false, 0, 0);
                if let Some(st) = m.route.get(m.k as usize).filter(|_| nah) {
                    m.punkt = self.netz.lage_flach(st.kante, m.s).punkt;
                }
            }
            match m.tun {
                Tun::Drin { bis } if m.faehrt && (u.takt >= bis || (u.takt + i as u64) % 30 == 0 && self.tore.is_some_and(|t| t.offen && t.alle_heraus)) => {
                    if !self.aussteigen(m, u.takt, &g) {
                        m.tun = Tun::Drin { bis: bis.max(u.takt + 30) };
                        m.fest += u16::from(self.tore.is_none());
                        // (no tram for three minutes: it got home some other way)
                        if m.fest > 360 {
                            (m.faehrt, m.fest) = (false, 0);
                            (m.ort, m.hoch) = (self.netz.ziele[m.ziel as usize].ort, self.netz.ziele[m.ziel as usize].hoch);
                        }
                    }
                }
                Tun::Drin { bis } if u.takt >= bis => m.tun = Tun::Heraus { seit: u.takt },
                Tun::Heraus { seit } if u.takt >= seit + self.tuer_takte(m) => m.tun = if self.netz.ziele[m.ziel as usize].art == Zielart::Haltestelle { Tun::Aus } else { Tun::Los },
                // (a tram stands at the stop: one after the other gets in)
                Tun::Steht { haltung: Haltung::Wartet, .. } if nah && !g.is_empty() && (u.takt + i as u64) % 8 == 0 && self.tore.is_none_or(|t| t.herein) && self.bahn_da(m.ziel, &g).is_some() => {
                    let faehrt_etwas = g.iter().any(|x| x.tempo > 0.5 && x.abstand(m.ort) < 14.0);
                    if !faehrt_etwas && bruch(&mut m.zufall) < 0.12 {
                        m.tun = Tun::Ein;
                        m.seit = u.takt;
                    }
                }
                Tun::Hinein { seit } if u.takt >= seit + self.tuer_takte(m) => self.drin(m, u.takt),
                Tun::Steht { haltung, bis } if u.takt >= bis && u.takt >= m.gruss => {
                    let _ = haltung;
                    m.tun = Tun::Los;
                }
                // (alone in a group's place: not for long)
                Tun::Steht { haltung: Haltung::Redet, bis } if self.netz.ziele[m.ziel as usize].art == Zielart::Treff && bis > u.takt + 1500 && u.takt % 60 == i as u64 % 60 => {
                    if self.belegt[m.ziel as usize].count_ones() < 2 {
                        m.tun = Tun::Steht { haltung: Haltung::Redet, bis: u.takt + 1200 };
                    }
                }
                _ => {}
            }
            // (a way is searched for a few each tick)
            if m.tun == Tun::Los && gesucht < 3 {
                gesucht += 1;
                self.geht_los(m);
            }
            if nah && !matches!(m.tun, Tun::Drin { .. } | Tun::Heraus { .. } | Tun::Hinein { .. }) {
                self.reihe.push((m.ort.x, i as u32));
            }
            if !nah {
                self.fern(m, u.takt, (u.takt + i as u64) % FERN == 0);
            }
        }
        self.reihe.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        // ---- the near ones decide, a quarter of them each tick; at once when something comes at them
        for r in 0..self.reihe.len() {
            let i = self.reihe[r].1;
            let flucht = if g.is_empty() { None } else { self.ausweichen(&leute[i as usize], &g) };
            if flucht.is_none() && (u.takt + i as u64) % DENKEN != 0 {
                continue;
            }
            let m = &leute[i as usize];
            let mut wartet = 0;
            let fahrt = if flucht.is_none() { self.vor_der_fahrt(m, i, &leute, u.absichten, &g) } else { None };
            let soll = if let Some(v) = flucht {
                v
            } else if let Some(f) = fahrt {
                match f {
                    Fahrt::Halt => {
                        wartet = m.wartet.saturating_add(DENKEN as u16);
                        [0.0; 2]
                    }
                    Fahrt::Platz(v) => self.waehlen(m, i, v, &leute, bei(m.ort), &g),
                    Fahrt::Raus(v) => {
                        let w = self.waehlen(m, i, v, &leute, bei(m.ort), &g);
                        if w[0] * w[0] + w[1] * w[1] > 0.35 * 0.35 {
                            w
                        } else {
                            // (no way between those who wait at the edge: through them, they give way)
                            let l = sqrt(v[0] * v[0] + v[1] * v[1]).max(1.0);
                            [v[0] / l, v[1] / l]
                        }
                    }
                }
            } else if m.gruss > u.takt {
                [0.0; 2]
            } else {
                let ziel = match m.tun {
                    Tun::Geht => self.umweg(m, self.um_die_ecke(m), &g),
                    Tun::Ab => {
                        // (round what stands in the way there: the player's car at the kerb)
                        let z = &self.netz.ziele[m.her as usize];
                        self.umweg(m, self.netz.lage(z.kante, z.s).ort, &g)
                    }
                    // (the tram left without it: back to its place)
                    Tun::Ein => self.bahn_da(m.ziel, &g).map_or(self.netz.ziele[m.ziel as usize].ort, |w| self.am_gleis(m.ziel, w)),
                    _ => self.am_platz(m).0,
                };
                let (dx, dz) = (ziel.x - m.ort.x, ziel.z - m.ort.z);
                let d = sqrt(dx * dx + dz * dz);
                if m.tun == Tun::Geht && self.kommt_etwas(m, &g) {
                    wartet = m.wartet.saturating_add(DENKEN as u16);
                    [0.0; 2]
                } else if m.tun == Tun::Geht && (self.engstelle(m, i, &leute) && !self.auf_der_strasse(m) || self.drueben_voll(m, i, &leute)) && {
                    // (one after the other past the steps on a narrow pavement; nobody waits for that on the roadway, nor for ever)
                    wartet = m.wartet.saturating_add(DENKEN as u16).min(1200);
                    wartet < 1200
                } {
                    [0.0; 2]
                } else if m.tun == Tun::An && self.tuer_besetzt(m, i, &leute) {
                    // (somebody is at that door: one after the other)
                    [0.0; 2]
                } else if d < 0.06 || (matches!(m.tun, Tun::Steht { .. }) && d < 0.12) {
                    [0.0; 2]
                } else {
                    let v = if m.tun == Tun::Geht { m.wer.tempo } else { m.wer.tempo.min(0.35 + 1.6 * d) };
                    self.waehlen(m, i, [dx / d * v, dz / d * v], &leute, bei(m.ort), if matches!(m.tun, Tun::Ein | Tun::Aus) { &[] } else { &g })
                }
            };
            let m = &mut leute[i as usize];
            (m.soll, m.wartet) = (soll, wartet);
        }
        // ---- they move, make room
        let vorher: Vec<Vec3> = self.reihe.iter().map(|r| leute[r.1 as usize].ort).collect();
        for r in 0..self.reihe.len() {
            let m = &mut leute[self.reihe[r].1 as usize];
            let eile = m.soll[0] * m.soll[0] + m.soll[1] * m.soll[1] > 4.0;
            self.bewegen(m, eile);
        }
        self.platz_machen(&mut leute, figur, &g);
        for (r, alt) in vorher.iter().enumerate() {
            let i = self.reihe[r].1;
            let m = &mut leute[i as usize];
            let (dx, dz) = (m.ort.x - alt.x, m.ort.z - alt.z);
            let mut d = sqrt(dx * dx + dz * dz);
            // (pushed from several sides at once: not farther in a tick than a leap)
            if d > SPRUNG {
                (m.ort.x, m.ort.z) = (alt.x + dx / d * SPRUNG, alt.z + dz / d * SPRUNG);
                d = SPRUNG;
            }
            m.weg += d;
            // where it looks: where it goes; standing, what it stands for; to the player it greets
            let stand = matches!(m.tun, Tun::Steht { .. });
            let blick = if m.gruss > u.takt {
                figur.map(|f| atan2(m.ort.x - f.0.x, m.ort.z - f.0.z))
            } else if stand && m.v[0] * m.v[0] + m.v[1] * m.v[1] < 0.3 {
                Some(self.am_platz(m).1)
            } else if m.v[0] * m.v[0] + m.v[1] * m.v[1] > 0.04 {
                Some(atan2(-m.v[0], -m.v[1]))
            } else {
                None
            };
            if let Some(b) = blick {
                let q = wickeln(b - m.gier);
                let max = if stand { 3.0 } else { 6.0 } * DT;
                m.gier = wickeln(m.gier + q.clamp(-max, max));
            }
            // on along the way, at the place
            match m.tun {
                Tun::Geht => {
                    if self.weiter(m) {
                        // (at the place's own ground, not still on that of the way before the last)
                        m.tun = Tun::An;
                        if self.luft(m) < NEBEN {
                            m.tun = Tun::Geht;
                        } else {
                            m.fest = 0;
                        }
                    }
                }
                Tun::Ab => {
                    // (on the way's own free ground: along it)
                    m.tun = Tun::Geht;
                    if self.raum(m, m.ort).luft < 0.0 {
                        m.tun = Tun::Ab;
                    } else {
                        self.weiter(m);
                    }
                }
                Tun::Ein => match self.bahn_da(m.ziel, &g) {
                    Some(w) => {
                        let p = self.am_gleis(m.ziel, w);
                        let (ax, az) = (p.x - m.ort.x, p.z - m.ort.z);
                        if ax * ax + az * az < (if self.tore.is_some() { 0.45 * 0.45 } else { 0.3 * 0.3 }) && self.durchs_tor(m.ziel, u.takt) {
                            m.tun = Tun::Hinein { seit: u.takt };
                        }
                    }
                    None => {
                        let (p, _) = self.am_platz(m);
                        if (p - m.ort).length_sq() < 0.2 * 0.2 {
                            m.tun = self.verweilen(m, u.takt);
                        }
                    }
                },
                Tun::Aus => {
                    let (p, _) = self.am_platz(m);
                    if (p.x - m.ort.x) * (p.x - m.ort.x) + (p.z - m.ort.z) * (p.z - m.ort.z) < 0.2 * 0.2 {
                        m.tun = Tun::Los;
                    }
                }
                Tun::An => {
                    let (p, _) = self.am_platz(m);
                    let (ax, az) = (p.x - m.ort.x, p.z - m.ort.z);
                    if ax * ax + az * az < 0.15 * 0.15 {
                        self.angekommen(m, u.takt);
                    }
                }
                _ => {}
            }
            // getting nowhere: closer past each other, after a while somewhere else
            if matches!(m.tun, Tun::Geht | Tun::An | Tun::Ab | Tun::Aus) && m.gruss <= u.takt {
                if d < 0.25 * m.wer.tempo * DT && m.wartet == 0 {
                    m.fest = m.fest.saturating_add(1);
                } else {
                    m.fest = m.fest.saturating_sub(2);
                }
                if m.fest > 420 + (m.wer.aussehen % 240) as u16 {
                    self.umkehren(m);
                }
            }
            let y = self.hoehe(m);
            let max = 1.5 * DT;
            m.hoch += (y - m.hoch).clamp(-max, max);
            m.ort.y = self.netz.boden(m.ort.x, m.ort.z) + m.hoch;
        }
        self.leute = leute;
        self.koerper_setzen(u, h);
        h.laute.append(&mut self.laute);
    }

    fn hindernisse(&self, out: &mut Vec<Hindernis>) {
        for &(_, i) in &self.reihe {
            let m = &self.leute[i as usize];
            out.push(Hindernis { art: umfeld::Art::Passant, nr: i, ort: m.ort, gier: m.gier, halb: [LEIB, LEIB], tempo: Vec3::new(m.v[0], 0.0, m.v[1]) });
        }
    }

    fn dauerlaute(&self, out: &mut Vec<Dauerlaut>) {
        // the groups that talk: one sound each, where they stand
        let mut gruppen: Vec<(u16, u32)> = Vec::new();
        for &(_, i) in &self.reihe {
            let m = &self.leute[i as usize];
            if let Tun::Steht { haltung: Haltung::Redet, .. } = m.tun {
                match gruppen.iter_mut().find(|g| self.netz.ziele[g.0 as usize].tuer == self.netz.ziele[m.ziel as usize].tuer) {
                    Some(g) => g.1 += 1,
                    None => gruppen.push((m.ziel, 1)),
                }
            }
        }
        for (z, leute) in gruppen {
            if leute > 1 {
                out.push(Dauerlaut { id: 0x5041_5353_0000_0000 | z as u64, art: DauerArt::Gemurmel { leute }, ort: self.netz.ziele[z as usize].tuer + Vec3::new(0.0, 1.5, 0.0), tempo: Vec3::ZERO });
            }
        }
    }

    fn benutzen(&mut self, aktion: &str, _story: &mut Story) -> Option<String> {
        let i: usize = aktion.parse().ok()?;
        let (takt, phase) = (self.takt, self.phase);
        let m = self.leute.get_mut(i)?;
        // it stops, turns and says good day: one of the lines for its kind and the time of day
        m.gruss = takt + 150;
        m.soll = [0.0; 2];
        let (p, a) = (1u8 << PHASEN.iter().position(|q| *q == phase).unwrap_or(0), 1u8 << m.wer.art.nummer());
        let passend = || SPRUECHE.iter().filter(|s| s.0 & p != 0 && s.1 & a != 0);
        let n = passend().count() as u64;
        let w = wuerfel(&mut m.zufall) % n.max(1);
        let ort = m.ort + Vec3::new(0.0, 1.5, 0.0);
        let text = passend().nth(w as usize).map(|s| String::from(s.2));
        self.laute.push(Laut { art: LautArt::Gruss, ort });
        text
    }

    fn schreiben(&self, w: &mut Writer) {
        w.u8(PHASEN.iter().position(|p| *p == self.phase).unwrap_or(0) as u8);
        // (the ways' file: a save of other ways starts the people anew)
        w.u32(self.netz.kanten.len() as u32);
        w.u32(self.netz.ziele.len() as u32);
        w.u32(self.leute.len() as u32);
        for m in &self.leute {
            let (t, a, b) = match m.tun {
                Tun::Drin { bis } => (0, bis, 0),
                Tun::Heraus { seit } => (1, seit, 0),
                Tun::Hinein { seit } => (2, seit, 0),
                Tun::Los => (3, 0, 0),
                Tun::Ab => (7, 0, 0),
                Tun::Ein => (8, 0, 0),
                Tun::Aus => (9, 0, 0),
                Tun::Geht => (4, 0, 0),
                Tun::An => (5, 0, 0),
                Tun::Steht { haltung, bis } => (6, bis, HALTUNGEN.iter().position(|h| *h == haltung).unwrap_or(0) as u8),
            };
            w.u8(t);
            w.u64(a);
            w.u8(b);
            w.vec3(m.ort);
            for v in [m.gier, m.v[0], m.v[1], m.weg, m.s, m.soll[0], m.soll[1], m.hoch] {
                w.f64(v);
            }
            w.u16(m.ziel);
            w.u16(m.her);
            w.u8(m.platz);
            w.u16(m.k);
            w.u32(m.punkt);
            w.u64(m.gruss);
            w.u64(m.seit);
            w.u64(m.zufall);
            w.u16(m.fest);
            w.u16(m.wartet);
            w.u8(m.nah as u8 | (m.durch as u8) << 1 | (m.faehrt as u8) << 2);
            w.u8(m.bedraengt);
            w.u32(m.route.len() as u32);
            for s in &m.route {
                w.u16(s.kante);
                w.bool(s.vor);
            }
        }
        // (who has a capsule and who can be spoken to, in their order: the first tick after a load finds them)
        w.u32(self.koerper.len() as u32);
        for k in &self.koerper {
            w.u16(k.0 as u16);
        }
        w.u32(self.dinge.len() as u32);
        for k in &self.dinge {
            w.u16(k.0 as u16);
        }
    }

    fn lesen(r: &mut Reader<'_>, version: u16) -> Result<Stand, SaveError> {
        let phase = *PHASEN.get(r.u8()? as usize).ok_or_else(|| r.malformed("die Phase des Tages"))?;
        let (kanten, ziele) = (r.u32()?, r.u32()?);
        let n = r.count(60)?;
        let mut leute = Vec::with_capacity(n);
        for _ in 0..n {
            let (t, a, b) = (r.u8()?, r.u64()?, r.u8()?);
            let tun = match t {
                0 => Tun::Drin { bis: a },
                1 => Tun::Heraus { seit: a },
                2 => Tun::Hinein { seit: a },
                3 => Tun::Los,
                7 => Tun::Ab,
                8 => Tun::Ein,
                9 => Tun::Aus,
                4 => Tun::Geht,
                5 => Tun::An,
                6 => Tun::Steht { haltung: *HALTUNGEN.get(b as usize).ok_or_else(|| r.malformed("die Haltung"))?, bis: a },
                _ => return Err(r.malformed("was jemand tut")),
            };
            let ort = r.vec3()?;
            let mut f = [0.0; 7];
            for v in f.iter_mut() {
                *v = r.finite()?;
            }
            // (before the terrain everybody stood on the flat plan: uebernehmen lifts them)
            let hoch = if version < 2 { None } else { Some(r.finite()?) };
            let (ziel, her, platz, k, punkt) = (r.u16()?, r.u16()?, r.u8()?, r.u16()?, r.u32()?);
            let (gruss, seit, zufall) = (r.u64()?, r.u64()?, r.u64()?);
            let (fest, wartet) = (r.u16()?, r.u16()?);
            let (bits, bedraengt) = (r.u8()?, r.u8()?);
            let l = r.count(3)?;
            let mut route = Vec::with_capacity(l);
            for _ in 0..l {
                let s = Schritt { kante: r.u16()?, vor: r.bool()? };
                if s.kante as u32 >= kanten {
                    return Err(r.malformed("ein Weg, den es nicht gibt"));
                }
                route.push(s);
            }
            if ziel as u32 >= ziele || her as u32 >= ziele || platz >= GRUPPE || bits > 7 || zufall == 0 || (matches!(tun, Tun::Geht | Tun::Ab) && k as usize >= l) {
                return Err(r.malformed("ein Mensch der Stadt"));
            }
            leute.push(Gelesen { tun, ort, hoch, f, ziel, her, platz, k, punkt, gruss, seit, zufall, fest, wartet, bits, bedraengt, route });
        }
        let mut listen = [Vec::new(), Vec::new()];
        for l in listen.iter_mut() {
            for _ in 0..r.count(2)? {
                let i = r.u16()?;
                if i as usize >= n || l.contains(&i) {
                    return Err(r.malformed("wer in der Nähe ist"));
                }
                l.push(i);
            }
        }
        let [koerper, dinge] = listen;
        Ok(Stand { phase, kanten, ziele, leute, koerper, dinge })
    }

    fn uebernehmen(&mut self, st: Stand, h: &mut Hand<'_>) {
        // (the ways have changed since: the people start anew where this game has them)
        if st.kanten as usize != self.netz.kanten.len() || st.ziele as usize != self.netz.ziele.len() || self.netz.ziele.is_empty() {
            return;
        }
        for (_, k) in self.koerper.drain(..) {
            h.sim.remove(k);
        }
        for (_, e) in self.dinge.drain(..) {
            h.dinge.despawn(e);
        }
        self.phase = st.phase;
        self.belegt.iter_mut().for_each(|b| *b = 0);
        self.reihe.clear();
        let mut leute = Vec::with_capacity(st.leute.len());
        for (nr, g) in st.leute.into_iter().enumerate() {
            let [gier, vx, vz, weg, s, sx, sz] = g.f;
            let mut m = Passant {
                wer: self.wer(nr),
                tun: g.tun,
                ort: if g.hoch.is_some() { g.ort } else { self.netz.auf(g.ort.x, g.ort.z, g.ort.y) },
                hoch: g.hoch.unwrap_or(g.ort.y),
                gier,
                v: [vx, vz],
                weg,
                ziel: g.ziel,
                platz: g.platz,
                her: g.her,
                route: g.route,
                k: g.k,
                s,
                gruss: g.gruss,
                seit: g.seit,
                nah: g.bits & 1 != 0,
                soll: [sx, sz],
                punkt: g.punkt,
                fest: g.fest,
                wartet: g.wartet,
                durch: g.bits & 2 != 0,
                faehrt: g.bits & 4 != 0,
                bedraengt: g.bedraengt,
                zufall: g.zufall,
            };
            if let Some(st) = m.route.get(m.k as usize) {
                let e = &self.netz.kanten[st.kante as usize];
                m.s = m.s.clamp(0.0, e.laenge);
                // (kept as it was: where a way bends it may be the piece before or after)
                if m.punkt < e.von || m.punkt >= e.bis - 1 {
                    m.punkt = self.netz.lage_flach(st.kante, m.s).punkt;
                }
            } else {
                m.punkt = 0;
            }
            if !self.netz.ziele[m.ziel as usize].art.tuer() {
                self.belegt[m.ziel as usize] |= 1 << m.platz;
            }
            if m.nah && !matches!(m.tun, Tun::Drin { .. } | Tun::Heraus { .. } | Tun::Hinein { .. }) {
                self.reihe.push((m.ort.x, nr as u32));
            }
            leute.push(m);
        }
        self.reihe.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        // (a save keeps its people, as many as there were)
        self.zahl = leute.len();
        self.leute = leute;
        for i in st.koerper {
            self.koerper_dazu(i as u32, h);
        }
        for i in st.dinge {
            if let Some(&(i, k)) = self.koerper.iter().find(|k| k.0 == i as u32) {
                self.ding_dazu(i, k, h);
            }
        }
    }

    fn summe(&self, s: &mut Summe) {
        s.u(PHASEN.iter().position(|p| *p == self.phase).unwrap_or(0) as u64);
        for m in &self.leute {
            s.v(m.ort);
            s.f(m.gier);
            s.f(m.weg);
            s.u(m.ziel as u64 | (m.k as u64) << 16 | (m.platz as u64) << 32 | (m.nah as u64) << 40);
            s.u(m.zufall);
            s.u(match m.tun {
                Tun::Drin { bis } => bis,
                Tun::Heraus { seit } => 1 << 40 | seit,
                Tun::Hinein { seit } => 2 << 40 | seit,
                Tun::Los => 3 << 40,
                Tun::Ab => 7 << 40,
                Tun::Ein => 8 << 40,
                Tun::Aus => 9 << 40,
                Tun::Geht => 4 << 40,
                Tun::An => 5 << 40,
                Tun::Steht { bis, .. } => 6 << 40 | bis,
            });
        }
    }
}

impl Passanten {
    /// is somebody else at m's door, or on the line from the way to it, nearer to it than m
    fn tuer_besetzt(&self, m: &Passant, i: u32, leute: &[Passant]) -> bool {
        let z = &self.netz.ziele[m.ziel as usize];
        if !z.art.tuer() {
            return false;
        }
        let fern = |p: Vec3| (p.x - z.ort.x) * (p.x - z.ort.x) + (p.z - z.ort.z) * (p.z - z.ort.z);
        let d = fern(m.ort);
        d > 0.6 * 0.6 && self.reihe.iter().any(|r| r.1 != i && (r.0 - z.ort.x).abs() < 1.3 && { let o = &leute[r.1 as usize]; let e = fern(o.ort); e < d && e < 1.2 * 1.2 && (o.ziel == m.ziel || o.her == m.ziel) && !matches!(o.tun, Tun::Geht) })
    }

    /// stuck for long: somewhere else, from where it is now (the way back the way it came is as good as any)
    fn umkehren(&mut self, m: &mut Passant) {
        let von = match m.tun {
            // (from the way whose ground it stands on: at a node that may be the one before or after)
            Tun::Geht | Tun::Ab => {
                let k = m.k as usize;
                let mut best: Option<(f64, (u16, f64))> = None;
                for q in [k, k.wrapping_sub(1), k + 1] {
                    let Some(st) = m.route.get(q) else { continue };
                    let e = &self.netz.kanten[st.kante as usize];
                    let (s, d, r, _) = self.netz.naechste(st.kante, m.ort, if q == k { m.punkt } else if (q > k) == st.vor { e.von } else { e.bis - 2 }, 2);
                    if best.is_none_or(|b| b.0 < 0.0 && r - d > b.0) {
                        best = Some((r - d, (st.kante, s)));
                    }
                }
                best.map(|b| b.1)
            }
            _ => Some((self.netz.ziele[m.ziel as usize].kante, self.netz.ziele[m.ziel as usize].s)),
        };
        let Some(von) = von else { return };
        if m.tun == Tun::An {
            (m.her, m.tun) = (m.ziel, Tun::Ab);
        }
        self.aufsuchen(m, Some(m.ort));
        if !self.weg_suchen(m, von) {
            // (it stays where it is and tries again)
            m.route = alloc::vec![Schritt { kante: von.0, vor: true }];
            (m.k, m.s, m.punkt) = (0, von.1, self.netz.lage_flach(von.0, von.1).punkt);
        }
        m.fest = 0;
    }
}

/// a person as a save holds it
#[derive(Clone, Debug)]
pub struct Gelesen {
    tun: Tun,
    ort: Vec3,
    hoch: Option<f64>,
    f: [f64; 7],
    ziel: u16,
    her: u16,
    platz: u8,
    k: u16,
    punkt: u32,
    gruss: u64,
    seit: u64,
    zufall: u64,
    fest: u16,
    wartet: u16,
    bits: u8,
    bedraengt: u8,
    route: Vec<Schritt>,
}

/// the section PASS as read
#[derive(Clone, Debug)]
pub struct Stand {
    phase: Phase,
    kanten: u32,
    ziele: u32,
    leute: Vec<Gelesen>,
    koerper: Vec<u16>,
    dinge: Vec<u16>,
}

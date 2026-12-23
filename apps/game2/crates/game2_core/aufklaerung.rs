// aufklaerung -- (Munster) what the Pegasus finds: a game rule, plain on purpose, without a picture
//
// Whoever talks can be found.  The vehicles of the other side send a message now and then: their radio (often while they drive, more often while
// they fight, a command car more than a tank), those with a radar their radar.  Who stands still and is quiet sends seldom, a wreck and a parked
// vehicle never.  While a Pegasus flies with its crew aboard it hears what is in reach (higher: farther; woods and hills between take a little).
//
//   Peilung   once a second of a message: a direction with an error, no distance.  How loud it is only says roughly how far.  Directions from
//             different places cross: a course round the area pins a sender down, a course straight at it does not
//   Fund      what is known of one sender: where it probably is (an ellipse, larger with its age, larger while it drives), how sure its kind is:
//             "Signal", then its class, then the very vehicle.  Three minutes after it was heard last it is forgotten
//   Aufnahme  what was heard is worked through at the desks: the four operators do it slowly and side by side, the player on the signal he
//             holds the left mouse button for several times as fast.  He may also name it by its sound picture: right, and it is sure at once
//   Suche     a band (radio, radar) or a quarter of the area: heard better there, worse elsewhere, worked through first
//   Übung     without a fight the other side's vehicles that stand out on the area send now and then, some drive a small round (none there: the
//             parked ones send), only while a Pegasus listens
//
// The flying radar E-3A (awacs.rs) listens by the same rule, each plane with its own ears (Gehoer); with both in the air their directions cross.
// What its radar sees in the air is a find too, with a height and a course (Fund::spur).
//
// Everything is worked out in the fixed tick with physics::math and Pcg32 streams of its own: the same on every system, and without a Pegasus in
// the air nothing here runs and nothing else changes.  What it finds belongs to the player's side (Gefecht::seite).

use alloc::vec::Vec;

use base::rng::Pcg32;
use physics::math::{atan2, clamp, sincos, sqrt};
use physics::{Simulation, Vec3};

use crate::awacs::{gehoer, Gehoer, Spur, VERLOREN};
use crate::bauart::{Antrieb, Art, Teil};
use crate::gefecht::{weite, Gefecht};
use crate::munster::{wald, Gelaende, HALB};
use crate::panzer::{im_rumpf, Auftrag, Befehl, Panzer};
use crate::spiel::DT;

const GRAD: f64 = core::f64::consts::PI / 180.0;

// ---- the numbers of the rule

/// how far a loud sender is heard from high up (m): radio, radar
pub const REICHWEITE: [f64; 2] = [5200.0, 7500.0];
/// a direction's error near by (radians, one standard deviation)
const PEILFEHLER: f64 = 2.6 * GRAD;
/// forgotten so long after it was heard last (s)
pub const VERGISST: f64 = 180.0;
/// what a second of a recording is worth; what an operator works through in a second, the player at his desk; how much more it is worth to him
const JE: f64 = 0.052;
const OPERATOR: f64 = 0.22;
const SPIELER: [f64; 2] = [2.2, 1.6];
/// recordings kept of one sender (s)
const BAND_LANG: f64 = 14.0;
/// from here on its class is known, the player may name it, the vehicle is known
pub const KLASSE_AB: f64 = 0.25;
pub const NENNEN_AB: f64 = 0.34;
pub const ART_AB: f64 = 0.68;
/// how exactly a place is known that somebody sees (its variance, m²)
const GESEHEN: f64 = 60.0;
/// the operators put a find on the map by themselves after so long (s)
const MELDEN_NACH: f64 = 14.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    Funk,
    Radar,
    /// nothing it sent: the E-3A's own radar saw it in the air
    Luft,
}

/// what kind of vehicle it sounds like
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Klasse {
    Kette,
    Rad,
    Hubschrauber,
    Flugzeug,
}

impl Klasse {
    pub fn von(a: Art) -> Klasse {
        if a.jet().is_some() {
            Klasse::Flugzeug
        } else if a.fliegt() {
            Klasse::Hubschrauber
        } else if a.texte()[0].contains("let ANTRIEB = \"rad\"") {
            Klasse::Rad
        } else {
            Klasse::Kette
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Klasse::Kette => "Kettenfahrzeug",
            Klasse::Rad => "Radfahrzeug",
            Klasse::Hubschrauber => "Hubschrauber",
            Klasse::Flugzeug => "Flugzeug",
        }
    }
}

/// how much is known of a find's kind
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kenntnis {
    Signal,
    Klasse(Klasse),
    Art(Art),
}

impl Kenntnis {
    pub fn name(self) -> &'static str {
        match self {
            Kenntnis::Signal => "Unbekanntes Signal",
            Kenntnis::Klasse(k) => k.name(),
            Kenntnis::Art(a) => a.name(),
        }
    }
}

/// one sender, as far as it is known
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fund {
    /// its number on the map
    pub nr: u32,
    /// whose vehicle it is: for the rules, never for a picture
    pub(crate) panzer: usize,
    art: Art,
    /// where it probably is (x, z), its variances (xx, xz, zz; m²)
    pub ort: [f64; 2],
    pub(crate) streu: [f64; 3],
    /// how sure its kind is (0 .. 1); the player named it right
    pub wissen: f64,
    pub benannt: bool,
    pub band: Band,
    /// it drove when it was heard last
    pub faehrt: bool,
    /// seconds since it was heard last, since it was heard first; directions taken
    pub alter: f64,
    pub seit: f64,
    pub peilungen: u32,
    /// it is on the map
    pub gemeldet: bool,
    /// recordings not worked through yet (s)
    pub aufnahme: f64,
    /// which of the three names were wrong (bits)
    pub falsch: u8,
    /// (the E-3A's radar) it flies: its height, its speed
    pub spur: Option<Spur>,
    /// a head on a mast has seen it (mast.rs)
    pub mast: bool,
}

impl Fund {
    fn neu(nr: u32, panzer: usize, art: Art, band: Band, ort: [f64; 2], streu: [f64; 3]) -> Fund {
        Fund { nr, panzer, art, ort, streu, wissen: 0.0, benannt: false, band, faehrt: false, alter: 0.0, seit: 0.0, peilungen: 0, gemeldet: false, aufnahme: 0.0, falsch: 0, spur: None, mast: false }
    }

    /// the beam met it: the echo is worked through like a message
    pub(crate) fn gesehen(&mut self, tempo: f64) {
        self.peilungen += 1;
        (self.alter, self.faehrt, self.band) = (0.0, tempo > 0.8, Band::Luft);
        self.aufnahme = (self.aufnahme + 1.8).min(BAND_LANG);
    }

    pub fn kenntnis(&self) -> Kenntnis {
        if self.benannt || self.wissen >= ART_AB {
            Kenntnis::Art(self.art)
        } else if self.wissen >= KLASSE_AB {
            Kenntnis::Klasse(Klasse::von(self.art))
        } else {
            Kenntnis::Signal
        }
    }

    /// the very vehicle is known: named by the player or worked out by the operators
    pub fn erkannt(&self) -> bool {
        matches!(self.kenntnis(), Kenntnis::Art(_))
    }

    /// the ellipse it is probably in (nine times out of ten): its half axes (m), the direction of the long one (radians from +x to +z)
    pub fn ellipse(&self) -> ([f64; 2], f64) {
        let [a, b, c] = self.streu;
        let (m, d) = (0.5 * (a + c), sqrt(0.25 * (a - c) * (a - c) + b * b));
        ([2.15 * sqrt((m + d).max(1.0)), 2.15 * sqrt((m - d).max(1.0))], 0.5 * atan2(2.0 * b, a - c))
    }

    /// a place lies in its ellipse
    pub fn drin(&self, x: f64, z: f64) -> bool {
        let [a, b, c] = self.streu;
        let det = (a * c - b * b).max(1.0);
        let (dx, dz) = (x - self.ort[0], z - self.ort[1]);
        (c * dx * dx - 2.0 * b * dx * dz + a * dz * dz) / det < 2.15 * 2.15
    }

    /// whose vehicle it is (its number in the fight): for the rules and their tests, never for a picture
    pub fn wessen(&self) -> usize {
        self.panzer
    }

    /// near enough to drive there or to fire at it
    pub fn genau(&self) -> bool {
        self.ellipse().0[0] < 260.0
    }

    /// the three names the player chooses from: its own and two of its class, always the same ones for a find
    pub fn namen(&self) -> [Art; 3] {
        let k = Klasse::von(self.art);
        let mut w = Pcg32::derive(0x6E61_6D65, u64::from(self.nr));
        let mut andere: Vec<Art> = Art::ALLE.into_iter().filter(|a| *a != self.art && !a.gezogen() && Klasse::von(*a) == k).collect();
        let mut n = [self.art; 3];
        let am = (w.f64() * 3.0) as usize % 3;
        for (i, x) in n.iter_mut().enumerate().filter(|(i, _)| *i != am) {
            if !andere.is_empty() {
                let j = (w.f64() * andere.len() as f64) as usize % andere.len();
                *x = andere.swap_remove(j);
            } else {
                // (a class of fewer than three)
                *x = Art::ALLE[(self.art.nr() + i + 1) % Art::ALLE.len()];
            }
        }
        n
    }

    /// what is heard of its sound picture: noise at first, its own later
    pub fn klang(&self, uhr: u64) -> [f64; TOENE] {
        let klar = if self.benannt { 1.0 } else { clamp(1.35 * self.wissen + 0.12, 0.0, 1.0) };
        let mut w = Pcg32::derive(0x7261_7573 + u64::from(self.nr), uhr / 12);
        klangbild(self.art).map(|x| clamp(x * klar + (1.0 - klar) * w.f64() + 0.06 * (w.f64() - 0.5), 0.0, 1.0))
    }

    /// a direction taken from `von`: onto the line across it, nothing along it (a step of a Kalman filter); `grob`: how loud it is says roughly
    /// how far, so it is never behind the plane or beyond all measure
    fn peilen(&mut self, von: [f64; 2], winkel: f64, fehler: f64, grob: f64) {
        let (s, c) = sincos(winkel);
        // (across the line of sight)
        let n = [c, s];
        let d = [self.ort[0] - von[0], self.ort[1] - von[1]];
        let weit = sqrt(d[0] * d[0] + d[1] * d[1]).max(150.0);
        let r = fehler * weit * fehler * weit;
        let [a, b, e] = self.streu;
        let pn = [a * n[0] + b * n[1], b * n[0] + e * n[1]];
        let k = 1.0 / (n[0] * pn[0] + n[1] * pn[1] + r);
        let um = -(n[0] * d[0] + n[1] * d[1]) * k;
        self.ort = [self.ort[0] + pn[0] * um, self.ort[1] + pn[1] * um];
        self.streu = [a - k * pn[0] * pn[0], b - k * pn[0] * pn[1], e - k * pn[1] * pn[1]];
        let fern = (self.ort[0] - von[0]) * s - (self.ort[1] - von[1]) * c;
        let um = clamp(fern, 0.55 * grob, 1.6 * grob) - fern;
        self.ort = [self.ort[0] + um * s, self.ort[1] - um * c];
    }

    fn verwischen(&mut self, um: f64) {
        self.streu[0] += um;
        self.streu[2] += um;
    }

    /// so many seconds of its recording worked through
    fn auswerten(&mut self, s: f64, wert: f64) -> f64 {
        let n = s.min(self.aufnahme);
        self.aufnahme -= n;
        self.wissen = (self.wissen + n * JE * wert).min(1.0);
        n
    }
}

/// the tones of a sound picture
pub const TOENE: usize = 12;

/// how a vehicle sounds: its own picture of tones, by its file's name (so it stays when others come into the list)
pub fn klangbild(a: Art) -> [f64; TOENE] {
    let h = a.datei().bytes().fold(0x811C_9DC5u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0193) & 0xFFFF_FFFF);
    let mut w = Pcg32::derive(0x6B6C_616E, h);
    let mut t = [0.0; TOENE];
    // (three or four strong tones, the rest low)
    for x in &mut t {
        *x = 0.08 + 0.16 * w.f64();
    }
    for _ in 0..4 {
        let i = (w.f64() * TOENE as f64) as usize % TOENE;
        t[i] = 0.55 + 0.45 * w.f64();
    }
    t
}

/// a direction just taken, for the map and the desks
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Peilung {
    pub von: [f64; 2],
    /// 0 north, clockwise (radians)
    pub winkel: f64,
    pub fund: u32,
    pub seit: f64,
}

/// a message on the moving band: when it began and ended (ticks), where on the band (0 .. 1), how loud, whose find
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Signal {
    pub von: u64,
    pub bis: u64,
    pub ton: f64,
    pub staerke: f64,
    pub band: Band,
    pub fund: u32,
}

/// a vehicle's radio: how much it has to say (at 1 it talks), until which tick it talks, its messages so far
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Sender {
    drang: f64,
    schwelle: f64,
    bis: u64,
    nr: u32,
    /// (practice) its round: the next corner, how long it has been stuck, it gave up
    ecke: usize,
    klemmt: f64,
    fest: bool,
    /// (practice) a helicopter that took off for the E-3A's radar
    oben: bool,
}

/// the desks' orders
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Suche {
    pub band: Option<Band>,
    /// a quarter of the area: 0 north-west, 1 north-east, 2 south-east, 3 south-west
    pub viertel: Option<u8>,
}

impl Suche {
    /// how it changes what is heard of a sender: better where one looks for it, worse elsewhere
    pub(crate) fn passt(&self, band: Band, x: f64, z: f64) -> Option<bool> {
        if self.band.is_none() && self.viertel.is_none() {
            return None;
        }
        Some(self.band.is_none_or(|b| b == band) && self.viertel.is_none_or(|v| v == viertel_von(x, z)))
    }
}

pub fn viertel_von(x: f64, z: f64) -> u8 {
    match (x < 0.0, z < 0.0) {
        (true, true) => 0,
        (false, true) => 1,
        (false, false) => 2,
        (true, false) => 3,
    }
}

pub const VIERTEL: [&str; 4] = ["Nordwest", "Nordost", "Südost", "Südwest"];

/// what the crew of the Pegasus tells the player
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wort {
    Neu,
    /// the same from the E-3A; an aircraft on its radar
    NeuE3A,
    Luft,
    Richtig,
    Falsch,
    Gemeldet,
    NichtsGewaehlt,
}

impl Wort {
    pub fn text(self) -> &'static str {
        match self {
            Wort::Neu => "Pegasus: neuer Fund auf der Karte (M).",
            Wort::NeuE3A => "E-3A: neuer Fund auf der Karte (M).",
            Wort::Luft => "E-3A: Luftziel auf dem Radar, es steht auf der Karte (M).",
            Wort::Richtig => "Richtig erkannt. Der Fund steht mit Namen auf der Karte.",
            Wort::Falsch => "Das passt nicht zur Aufnahme.",
            Wort::Gemeldet => "Der Fund steht auf der Karte.",
            Wort::NichtsGewaehlt => "Noch kein Signal gewählt.",
        }
    }
}

/// all of it (the Pegasus' and the E-3A's together)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Aufklaerung {
    pub funde: Vec<Fund>,
    pub peilungen: Vec<Peilung>,
    pub signale: Vec<Signal>,
    pub suche: Suche,
    /// the find the player's desk has chosen (its number); he listens to it now
    pub gewaehlt: Option<u32>,
    pub hoert: bool,
    /// a Pegasus listens in this tick; it is the practice
    pub an: bool,
    pub uebung: bool,
    /// an E-3A's radar looks in this tick; where its beam points (0 north, clockwise; radians)
    pub radar: bool,
    pub strahl: f64,
    sender: Vec<Sender>,
    zaehler: u32,
    /// a key held repeats after this (s); the last word on a new find (s ago)
    taste: f64,
    gesagt: f64,
}

/// what the crews on the ground know of it: (whose vehicle, where it probably is; its height only when a radar follows it in the air, else 0)
pub type Hinweise = Vec<(usize, Vec3)>;

impl Aufklaerung {
    /// a vehicle's find, a new one with this place where there is none
    pub(crate) fn fund_von(&mut self, i: usize, art: Art, band: Band, ort: [f64; 2], streu: [f64; 3]) -> usize {
        if let Some(k) = self.funde.iter().position(|f| f.panzer == i) {
            return k;
        }
        self.zaehler += 1;
        self.funde.push(Fund::neu(self.zaehler, i, art, band, ort, streu));
        self.funde.len() - 1
    }

    /// the finds on the map, the surest first
    pub fn gemeldet(&self) -> impl Iterator<Item = &Fund> {
        self.funde.iter().filter(|f| f.gemeldet)
    }

    /// those of them that stand or drive on the ground: what a howitzer can fire at
    pub fn am_boden(&self) -> impl Iterator<Item = &Fund> {
        self.gemeldet().filter(|f| f.spur.is_none())
    }

    pub fn wahl(&self) -> Option<&Fund> {
        self.funde.iter().find(|f| Some(f.nr) == self.gewaehlt)
    }

    /// the find on the map nearest to a place, within so many metres
    pub fn bei(&self, x: f64, z: f64, weit: f64) -> Option<&Fund> {
        let d = |f: &Fund| (f.ort[0] - x) * (f.ort[0] - x) + (f.ort[1] - z) * (f.ort[1] - z);
        self.gemeldet().filter(|f| d(f) < weit * weit).min_by(|a, b| d(a).total_cmp(&d(b)))
    }

    /// (military wave 3, fernglas.rs) somebody saw it with his own eyes: where it is and what it is are known -> it was not, until now
    pub(crate) fn gesehen(&mut self, panzer: usize, art: Art, ort: [f64; 2], faehrt: bool) -> bool {
        let k = match self.funde.iter().position(|f| f.panzer == panzer) {
            Some(k) => k,
            None => {
                self.zaehler += 1;
                self.funde.push(Fund { faehrt, ..Fund::neu(self.zaehler, panzer, art, Band::Funk, ort, [GESEHEN, 0.0, GESEHEN]) });
                self.funde.len() - 1
            }
        };
        let f = &mut self.funde[k];
        let neu = !(f.gemeldet && f.erkannt() && f.genau());
        (f.ort, f.streu, f.wissen, f.gemeldet, f.faehrt, f.alter) = (ort, [GESEHEN, 0.0, GESEHEN], 1.0, true, faehrt, 0.0);
        neu
    }

    /// (mast.rs) the same from a scout car's head on its mast: its crew passes it on, the others of its side know it too (hinweise)
    pub(crate) fn vom_mast(&mut self, panzer: usize, art: Art, ort: [f64; 2], faehrt: bool) -> bool {
        let neu = self.gesehen(panzer, art, ort, faehrt);
        if let Some(f) = self.funde.iter_mut().find(|f| f.panzer == panzer) {
            f.mast = true;
        }
        neu
    }

    /// what the player does at his desk -> what he is told
    fn pult(&mut self, b: &Befehl) -> Option<Wort> {
        // ---- W S the list, A D the quarter, held they go on
        self.taste -= DT;
        let (vor, seite) = (b.vor.abs() > 0.5, b.seite.abs() > 0.5);
        if !vor && !seite {
            self.taste = 0.0;
        } else if self.taste <= 0.0 {
            self.taste = 0.28;
            if vor && !self.funde.is_empty() {
                let n = self.funde.len();
                let am = self.funde.iter().position(|f| Some(f.nr) == self.gewaehlt);
                let neu = match am {
                    Some(i) => (i + if b.vor > 0.0 { n - 1 } else { 1 }) % n,
                    None => 0,
                };
                self.gewaehlt = Some(self.funde[neu].nr);
            } else if seite {
                let v = self.suche.viertel.map_or(0, |v| v + 1);
                let v = (v + if b.seite > 0.0 { 1 } else { 4 }) % 5;
                self.suche.viertel = v.checked_sub(1);
            }
        }
        if b.auf {
            self.suche.band = match self.suche.band {
                None => Some(Band::Funk),
                Some(Band::Funk) => Some(Band::Radar),
                Some(Band::Radar) if self.radar => Some(Band::Luft),
                Some(Band::Radar | Band::Luft) => None,
            };
        }
        self.hoert = b.feuer || b.halten;
        let wahl = self.gewaehlt;
        let f = self.funde.iter_mut().find(|f| Some(f.nr) == wahl);
        if b.waffe.is_none() && !b.arbeit {
            return None;
        }
        let Some(f) = f else { return Some(Wort::NichtsGewaehlt) };
        if let Some(n) = b.waffe.filter(|n| *n < 3 && f.wissen >= NENNEN_AB && !f.erkannt() && f.falsch >> *n & 1 == 0) {
            return Some(if f.namen()[n as usize] == f.art {
                (f.benannt, f.wissen, f.gemeldet) = (true, f.wissen.max(0.95), true);
                Wort::Richtig
            } else {
                f.falsch |= 1 << n;
                f.wissen = (f.wissen - 0.12).max(KLASSE_AB);
                Wort::Falsch
            });
        }
        if b.arbeit && !f.gemeldet {
            f.gemeldet = true;
            return Some(Wort::Gemeldet);
        }
        None
    }
}

/// how freely a sender is heard from the plane: woods round it and hills between take up to two thirds
pub(crate) fn freie_bahn(g: Option<&Gelaende>, q: Vec3, ohr: Vec3) -> f64 {
    let Some(g) = g else { return 1.0 };
    let d = ohr - q;
    let weit = sqrt(d.x * d.x + d.z * d.z).max(1.0);
    let steigt = d.y / weit;
    let (mut berg, mut baum) = (0.0f64, 0.0f64);
    for k in 1..=24 {
        let w = 25.0 * k as f64;
        if w > weit {
            break;
        }
        let (x, z) = (q.x + d.x / weit * w, q.z + d.z / weit * w);
        let ueber = q.y + 2.5 + steigt * w - g.hoehe(x, z);
        berg = berg.max(clamp(-ueber / 8.0, 0.0, 1.0));
        if ueber < 14.0 && wald(x, z) > 0.3 {
            baum += 0.12;
        }
    }
    (1.0 - 0.6 * berg) * (1.0 - baum.min(0.45))
}

/// how often a vehicle talks: seconds between two messages, on average
fn ruhe(p: &Panzer, tempo: f64, kampf: bool) -> (Band, f64) {
    let feuert = p.seit < 8.0;
    let faehrt = tempo > 0.8;
    let luft = p.flug.as_ref().is_some_and(|f| f.luft);
    if p.bau.w.radar || p.bau.art.fliegt() && luft {
        return (Band::Radar, if feuert { 5.0 } else { 8.0 });
    }
    let fuehrt = matches!(p.bau.art, Art::Jeep | Art::Hmmwv);
    let t = match (kampf, feuert, faehrt) {
        (true, true, _) => 9.0,
        (true, _, true) => 20.0,
        (true, ..) => 80.0,
        (false, _, true) => 16.0,
        (false, ..) => 26.0,
    };
    (Band::Funk, if fuehrt { 0.55 * t } else { t })
}

impl Gefecht {
    /// who takes part in the practice: the other side's vehicles out on the area, or, where there are none, those that are parked
    fn uebt(&self, i: usize) -> bool {
        let gegner = |k: usize| {
            let p = &self.panzer[k];
            p.seite != self.seite && !p.zerstoert() && p.zug.is_none() && !p.bau.art.wartet() && k != self.mein
        };
        let draussen = |k: usize| self.aufstellung.get(k).is_some_and(|a| a.1 .0.z < 300.0);
        gegner(i) && (draussen(i) || !(0..self.panzer.len()).any(|k| gegner(k) && draussen(k)))
    }

    /// (practice) a slow round beside its place, every other one of those out there
    pub(crate) fn uebungsfahrt(&mut self, sim: &Simulation, i: usize) -> Option<Auftrag> {
        // ---- (an E-3A looks) the helicopters that stand out there fly; when it is gone they land where they are
        if self.panzer[i].bau.art.fliegt() && self.panzer[i].jet().is_none() && i < self.aufklaerung.sender.len() {
            let such = self.aufklaerung.uebung && self.aufklaerung.radar;
            let dort = such && self.uebt(i) && self.aufstellung[i].1 .0.z < 300.0;
            let p = &self.panzer[i];
            let x = &mut self.aufklaerung.sender[i];
            x.oben = !p.zerstoert() && (dort || x.oben && p.flug.as_ref().is_some_and(|f| f.luft));
            if x.oben {
                return Some(if dort { crate::awacs::uebung(p, &p.lage(sim), self.aufstellung[i].1 .0 + Vec3::new(0.0, 0.0, 420.0)) } else { Auftrag { hoch: -1, ..Auftrag::default() } });
            }
        }
        if !self.aufklaerung.uebung || !i.is_multiple_of(2) || !self.uebt(i) {
            return None;
        }
        let (o, gier) = self.aufstellung[i].1;
        let p = &self.panzer[i];
        if o.z >= 300.0 || p.bau.art.fliegt() || p.bau.w.haubitze || p.bau.art.dienst() {
            return None;
        }
        let l = p.lage(sim);
        let v = p.tempo(sim);
        let mut a = Auftrag { richten: Some([0.0, 0.02]), ..Auftrag::default() };
        let voraus = |k: usize| {
            let d = self.panzer[k].lage(sim).pos - l.pos;
            let w = im_rumpf(&l, d)[0];
            k != i && weite(self.panzer[k].lage(sim).pos, l.pos) < 16.0 && w.abs() < 0.9
        };
        let frei = !(0..self.panzer.len()).any(voraus);
        let x = &mut self.aufklaerung.sender[i];
        if x.fest || !frei {
            a.bremse = true;
            return Some(a);
        }
        const RUNDE: [[f64; 2]; 6] = [[0.0, 55.0], [13.0, 74.0], [26.0, 55.0], [26.0, 5.0], [13.0, -14.0], [0.0, 5.0]];
        let (s, c) = sincos(gier);
        // (ahead of it is -z at 0)
        let q = |e: [f64; 2]| Vec3::new(o.x - s * e[1] + c * e[0], l.pos.y, o.z - c * e[1] - s * e[0]);
        if weite(q(RUNDE[x.ecke]), l.pos) < 7.0 {
            x.ecke = (x.ecke + 1) % RUNDE.len();
        }
        let w = im_rumpf(&l, q(RUNDE[x.ecke]) - l.pos)[0];
        a.seite = -clamp(1.9 * w, -1.0, 1.0);
        let steht = p.bau.antrieb == Antrieb::Kette && p.bau.w.kreis == 0.0;
        a.vor = if w.abs() > 0.95 && steht || v > 4.2 { 0.0 } else { 3.2 / p.bau.w.vor };
        // (what does not get on stays where it is and only talks)
        x.klemmt = if v.abs() < 0.3 { x.klemmt + DT } else { 0.0 };
        x.fest = x.klemmt > 9.0;
        Some(a)
    }

    /// what the crews of the player's side have from it
    pub(crate) fn hinweise(&self) -> Hinweise {
        // (without the plane only what a scout car's mast has reported: mast.rs)
        let an = self.aufklaerung.an;
        self.aufklaerung.gemeldet().filter(|f| (an || f.mast) && f.genau() && f.alter < 60.0 && !self.panzer[f.panzer].zerstoert() && self.panzer[f.panzer].bau.sanitaet.is_none()).map(|f| (f.panzer, Vec3::new(f.ort[0], f.spur.as_ref().map_or(0.0, |s| s.hoehe.max(1.0)), f.ort[1]))).collect()
    }

    /// a tick of it, after the vehicles' own; `pult`: the player's keys while he sits at a desk
    pub(crate) fn aufklaeren(&mut self, sim: &Simulation, g: Option<&Gelaende>, pult: Option<&Befehl>) -> Option<Wort> {
        // (each plane with its crew aboard: where it is, how high, its ears)
        let ohren: Vec<(Vec3, f64, &'static Gehoer)> = self
            .panzer
            .iter()
            .filter(|p| p.seite == self.seite && !p.zerstoert() && p.hoch_genug() && p.pegasus().is_some_and(|k| k.1.besetzt))
            .map(|p| (p.lage(sim).pos, p.flug.as_ref().map_or(0.0, |f| f.ueber), gehoer(p.bau.art)))
            .collect();
        // (the one whose radar is whole: its aerial is what the optics are to a tank)
        let schaut = self.panzer.iter().find(|p| p.seite == self.seite && !p.zerstoert() && p.hoch_genug() && p.pegasus().is_some_and(|k| k.1.besetzt) && gehoer(p.bau.art).radar && p.teil(|t| t == Teil::Optik) > 0.0).map(|p| p.lage(sim).pos);
        let mut a = core::mem::take(&mut self.aufklaerung);
        a.an = !ohren.is_empty();
        a.radar = schaut.is_some();
        if !a.radar && a.suche.band == Some(Band::Luft) {
            a.suche.band = None;
        }
        a.uebung = a.an && !self.an;
        if a.sender.len() != self.panzer.len() {
            a.sender.resize(self.panzer.len(), Sender::default());
        }
        self.aufklaerung = a;
        let uebt: Vec<bool> = (0..self.panzer.len()).map(|i| self.aufklaerung.uebung && self.uebt(i)).collect();
        let a = &mut self.aufklaerung;
        a.hoert = false;
        let mut wort = pult.filter(|_| a.an).and_then(|b| a.pult(b));
        a.gesagt += DT;
        for p in &mut a.peilungen {
            p.seit += DT;
        }
        a.peilungen.retain(|p| p.seit < 9.0);
        let uhr = self.uhr;
        a.signale.retain(|s| uhr - s.bis < 60 * 40);
        // ---- what is known grows old
        for f in &mut a.funde {
            f.alter += DT;
            f.seit += DT;
            match f.spur.as_mut().map(Spur::weiter) {
                // (on its course until the beam comes round again)
                Some(um) => {
                    f.ort = [f.ort[0] + um[0], f.ort[1] + um[1]];
                    f.verwischen(420.0 * DT);
                }
                None => f.verwischen(if f.faehrt { 240.0 } else { 5.0 } * DT),
            }
        }
        a.funde.retain(|f| f.alter < if f.spur.is_some() { VERLOREN } else { VERGISST });
        // (it landed, but still talks: a sender on the ground like the others, somewhere about there)
        for f in a.funde.iter_mut().filter(|f| f.spur.as_ref().is_some_and(|s| s.seit > VERLOREN)) {
            f.spur = None;
            f.verwischen(120.0 * 120.0);
        }
        // ---- who talks, and what of it is heard
        if a.an {
            for (i, p) in self.panzer.iter().enumerate() {
                let kampf = self.an && p.seite != self.seite && !p.bau.art.wartet() && p.zug.is_none();
                if p.zerstoert() || !(kampf || uebt[i]) {
                    continue;
                }
                let tempo = if p.flug.is_some() { sim.velocity(p.koerper).map_or(0.0, |v| v.0.length()) } else { p.tempo(sim).abs() };
                let (band, pause) = ruhe(p, tempo, self.an);
                let x = &mut a.sender[i];
                if uhr >= x.bis {
                    if x.schwelle == 0.0 {
                        // (not all at once at the beginning)
                        x.schwelle = 0.15 + 0.85 * Pcg32::derive(0x6675_6E6B, i as u64).f64();
                    }
                    x.drang += DT / pause;
                    if x.drang < x.schwelle {
                        continue;
                    }
                    x.nr += 1;
                    let mut w = Pcg32::derive(0x6675_6E6B + i as u64, u64::from(x.nr));
                    x.bis = uhr + 120 + (w.f64() * 120.0) as u64;
                    (x.drang, x.schwelle) = (0.0, 0.6 + 0.8 * w.f64());
                }
                // ---- once a second a direction, from each plane that hears it
                for &(ohr, ueber, hoert) in &ohren {
                    if !(uhr + 7 * i as u64 + hoert.versatz).is_multiple_of(60) {
                        continue;
                    }
                    let am = usize::from(band == Band::Radar);
                    let q = p.lage(sim).pos;
                    let d = [q.x - ohr.x, q.z - ohr.z];
                    let weit = (q - ohr).length();
                    let passt = a.suche.passt(band, q.x, q.z);
                    let (besser, fein) = match passt {
                        Some(true) => (1.2, 0.72),
                        Some(false) => (0.8, 1.3),
                        None => (1.0, 1.0),
                    };
                    let reicht = hoert.reichweite[am] * clamp(0.30 + ueber / 850.0, 0.30, 1.0) * besser;
                    let frei = freie_bahn(g, q, ohr);
                    let staerke = clamp(1.25 * (1.0 - weit / reicht), 0.0, 1.0) * frei;
                    if staerke < 0.05 {
                        continue;
                    }
                    let mut w = Pcg32::derive(hoert.strom + i as u64, uhr);
                    let fehler = PEILFEHLER * hoert.fehler[am] * (0.7 + 0.25 * weit / 1000.0) * fein * (1.35 - 0.35 * frei);
                    let winkel = atan2(d[0], -d[1]) + fehler * 2.0 * (w.f64() + w.f64() + w.f64() - 1.5);
                    let von = [ohr.x, ohr.z];
                    let k = match a.funde.iter().position(|f| f.panzer == i) {
                        Some(k) => k,
                        None => {
                            // (how loud it is says roughly how far it is)
                            let l = sqrt(d[0] * d[0] + d[1] * d[1]).max(200.0) * (0.68 + 0.74 * w.f64());
                            let (s, c) = sincos(winkel);
                            let (lang, quer) = (0.42 * l, 1.4 * fehler * l);
                            let (l2, q2) = (lang * lang, quer * quer);
                            // (on the map; with a region round it anywhere)
                            let ort = if g.is_some_and(|g| g.land.is_some()) { [ohr.x + s * l, ohr.z - c * l] } else { [clamp(ohr.x + s * l, -HALB, HALB), clamp(ohr.z - c * l, -HALB, HALB)] };
                            a.fund_von(i, p.bau.art, band, ort, [l2 * s * s + q2 * c * c, (q2 - l2) * s * c, l2 * c * c + q2 * s * s])
                        }
                    };
                    let f = &mut a.funde[k];
                    // (one on the radar is where the radar has it: its radio only says who it is)
                    if f.peilungen > 0 && f.spur.is_none() {
                        f.peilen(von, winkel, fehler, sqrt(d[0] * d[0] + d[1] * d[1]));
                    }
                    // (so much a second: two planes that hear it in the same second do not blur it twice)
                    f.verwischen(if f.peilungen == 0 || f.alter > 0.9 { 40.0 } else { 40.0 * f.alter });
                    f.peilungen += 1;
                    (f.alter, f.faehrt, f.band) = (0.0, tempo > 0.8, band);
                    f.aufnahme = (f.aufnahme + 0.4 + 0.6 * staerke).min(BAND_LANG);
                    let nr = f.nr;
                    a.peilungen.push(Peilung { von, winkel, fund: nr, seit: 0.0 });
                    match a.signale.iter_mut().rev().find(|s| s.fund == nr && s.bis + 90 > uhr) {
                        Some(s) => (s.bis, s.staerke) = (uhr + 60, s.staerke.max(staerke)),
                        None => {
                            let ton = Pcg32::derive(0x746F_6E00 + u64::from(nr), 1).f64();
                            a.signale.push(Signal { von: uhr, bis: uhr + 60, ton: if band == Band::Radar { 0.72 + 0.24 * ton } else { 0.04 + 0.60 * ton }, staerke, band, fund: nr });
                        }
                    }
                }
            }
            // ---- the beam of the E-3A
            if let Some(ohr) = schaut {
                if crate::awacs::abtasten(a, &self.panzer, sim, g, ohr, self.seite, uhr) && a.gesagt > 25.0 && wort.is_none() {
                    (a.gesagt, wort) = (0.0, Some(Wort::Luft));
                }
            }
            // ---- the desks work through the recordings: the player on his signal, the operators where most lies (what is looked for first)
            let (gewaehlt, hoert, suche) = (a.gewaehlt, a.hoert, a.suche);
            if let Some(f) = a.funde.iter_mut().find(|f| hoert && Some(f.nr) == gewaehlt) {
                f.auswerten(SPIELER[0] * DT, SPIELER[1]);
            }
            let mut folge: Vec<usize> = (0..a.funde.len()).filter(|&k| a.funde[k].aufnahme > 0.0 && a.funde[k].wissen < 1.0).collect();
            let rang = |f: &Fund| f.aufnahme + if suche.passt(f.band, f.ort[0], f.ort[1]) == Some(true) { 100.0 } else { 0.0 };
            folge.sort_by(|&x, &y| rang(&a.funde[y]).total_cmp(&rang(&a.funde[x])).then(x.cmp(&y)));
            for k in folge.into_iter().take(ohren.iter().map(|o| o.2.bediener).sum()) {
                a.funde[k].auswerten(OPERATOR * DT, 1.0);
            }
            // ---- onto the map
            for f in a.funde.iter_mut().filter(|f| !f.gemeldet && f.seit > MELDEN_NACH && f.peilungen > 2) {
                f.gemeldet = true;
                if a.gesagt > 25.0 && wort.is_none() {
                    (a.gesagt, wort) = (0.0, Some(if ohren[0].2.radar { Wort::NeuE3A } else { Wort::Neu }));
                }
            }
        }
        if a.gewaehlt.is_some() && a.wahl().is_none() {
            a.gewaehlt = None;
        }
        if a.gewaehlt.is_none() && a.an {
            a.gewaehlt = a.funde.first().map(|f| f.nr);
        }
        wort
    }
}

// reparatur -- (wave 5) repairs at the workshop's bench, and the customers who bring them
//
//   Werkbank     the bench's state: the device on it (Arbeit), whether the player sits at it (an) and how far the camera has
//                come over it (blende), the tool, what is chosen, what the hands do just now (Tut), the device's turn; the
//                shop: who comes next, the letter on the counter, the piece on the shelf, what is still owed (Laden)
//   Arbeit       a device being repaired: its faults, each part's place (in the device, in the tray, not there at all) and
//                whether it is whole, the dirt, the spare parts laid out, the one in the hand, how far it is wound
//   Bankeingabe  what the player does at the bench in one tick: the pointer (a direction through the picture), the next thing
//                or the one before (keys, the pad), a tool, act, the drawers, turning the device, leaving
//   Bankbild     what the window draws: where every part is, the tool, the wheels' turn; between two ticks blended by the
//                window (src/bild_bank.rs)
//
// How a repair goes.  Each part has the parts over it and the tool it wants (geraete.jfs).  What is uncovered can be taken
// out and lies in the tray; a part goes back when everything under it is in and nothing is over it.  A fault is named as soon
// as its part is uncovered.  A broken part wants a new one: the drawers lay out four that look alike with their notes, one of
// which fits; a wrong one costs a second or two, never the job.  Dirt wants the brush.  With everything in place the device is
// wound (three turns), runs and is heard; a clock turns its dial to the player.  Leaving keeps everything as it is.
//
// The shop.  The coachman's watch comes first (his dialog).  Then customers come while nobody is in the shop: the door's
// bell, a letter and the device on the counter; taken on, it lies on the bench; repaired, it stands on the shelf until it is
// fetched and paid, by some later, by some in kind.  After the last named customer the passing trade goes on, with a device
// and faults the seed picks.
//
// Part of the tick like the rest: a pure function of state and input, its chance from a generator of its own kept in the
// state and the save (section "BANK").  Without Spiel::einrichten there is no bench of this kind: the workshop's things act
// by the rules of benutzen.txt as in wave 4a (the standard play, `game2 --sums`).

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::camera::View;
use game::save::{Reader, SaveError, Writer};
use game::story::{Effects, QuestState, Story};
use physics::math::{clamp, sin, sincos, sqrt};
use physics::{Iso, Quat, Vec3};

use crate::ablauf::Summe;
use crate::geraete::{Daten, Geraet, Klangart, Schaden, Zahlt, FAECHER, HAND, PINSEL, WERKZEUGE};
use crate::orte::Orte;
use crate::spiel::{geld, Ereignis, DT, TAKTE};

/// what can be heard at the bench
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Banklaut {
    /// the screwdriver turns a screw
    Schraube,
    /// a lid or a case opens or snaps shut
    Deckel,
    /// the tweezers take a part
    Fassen,
    /// a part sits
    Sitzt,
    /// it does not fit
    Falsch,
    /// the spring is wound
    Aufziehen,
    /// the brush
    Pinsel,
    /// a drawer of the parts
    Schublade,
    /// the device strikes, calls
    Schlag,
    Kuckuck,
    /// a letter, a note
    Papier,
    /// the shop door's bell: a customer
    Glocke,
}

/// where the device lies on the bench, in the town (the free end of the bench beyond its felt, left of the stool)
pub fn ort_der_werkbank(o: &Orte) -> Vec3 {
    o.werkstatt.welt(ORT)
}

/// the same in the house's frame: the bench's top is at 1.23
const ORT: Vec3 = Vec3::new(7.0, 1.23, -4.66);
/// the counter's free end and the shelf's free place (the house's frame): a device stands there for the room to see
const THEKE: Vec3 = Vec3::new(2.13, 1.23, -2.5);
const REGAL: Vec3 = Vec3::new(3.88, 1.625, -7.2);

/// the bench's frame in the town: x to the player's right, z towards them
pub fn bank_iso(o: &Orte) -> Iso {
    Iso::new(ort_der_werkbank(o), o.werkstatt.drehung().mul(Quat::from_axis_angle(Vec3::Y, -core::f64::consts::FRAC_PI_2)))
}

/// the vertical field of view at the bench (radians); the window's own is blended into it
pub const BLICKFELD: f64 = 40.0 * core::f64::consts::PI / 180.0;
/// the camera's way to the bench and back (ticks)
const KOMMEN: f64 = 48.0;
/// the device's turn under the player's hand: at most (radians)
const DREH_MAX: [f64; 2] = [0.7, 0.32];
/// turns of the key until it runs
const AUFZIEHEN: f64 = 1.0 / 3.0;
/// the felt's thickness with its tray's bottom
const FILZ: f64 = 0.003;

/// what the player does at the bench in one tick
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bankeingabe {
    /// the pointer moved: right and up of the picture's middle as tangents (the edge of the picture: tan of half the view)
    pub zeiger: Option<[f64; 2]>,
    /// the next thing (1), the one before (-1)
    pub weiter: i8,
    /// take this tool
    pub werkzeug: Option<u8>,
    /// act on what is chosen
    pub tun: bool,
    /// lay out the spare parts, put them away
    pub schublade: bool,
    /// wind it up (whatever is chosen)
    pub aufziehen: bool,
    /// turn the device (radians this tick: about the upright, towards the player)
    pub drehen: [f64; 2],
    pub verlassen: bool,
}

/// where a part is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wo {
    Drin,
    /// in the tray or beside it, at this place
    Schale(u8),
    /// not there (a missing screw; an old part that a new one replaced)
    Fort,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Teilstand {
    pub wo: Wo,
    pub heil: bool,
    /// strokes of the brush it still needs
    pub schmutz: u8,
}

/// spare parts laid out
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Faecher {
    /// the fault they are for (its number in the device's faults)
    pub fehler: u8,
    /// which note lies in which field (0: the one that fits); the one in the hand is out of its field
    pub lage: [u8; FAECHER],
}

/// a device being repaired
#[derive(Clone, Debug, PartialEq)]
pub struct Arbeit {
    /// the customer (kunden.jfs)
    pub kunde: u8,
    pub geraet: u8,
    pub fehler: Vec<u8>,
    /// the faults seen (a bit each, by their place in `fehler`)
    pub gefunden: u32,
    pub teile: Vec<Teilstand>,
    pub faecher: Option<Faecher>,
    /// the field whose part is in the hand
    pub hand: Option<u8>,
    /// 0 .. 1
    pub aufgezogen: f64,
    /// it ran: the job is done
    pub fertig: bool,
}

/// what is chosen
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wahl {
    Nichts,
    Teil(u8),
    /// a spare part's field
    Fach(u8),
    /// the key or the crown
    Aufzug,
}

/// what the hands do
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tat {
    Heraus(u8),
    Hinein(u8),
    /// a spare part that does not fit goes to its place and back into its field
    Falsch(u8),
    Buersten(u8),
    Nehmen(u8),
    Aufziehen,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tut {
    pub tat: Tat,
    /// ticks since it began, ticks it takes
    pub t: u32,
    pub dauer: u32,
    /// the place in the tray a part goes to or comes from
    pub platz: u8,
}

/// the shop between two repairs
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Laden {
    /// the coachman's watch: his quest decides
    Bote,
    /// the next customer comes at this tick
    Wartet(u64),
    /// a letter and the device lie on the counter
    Theke,
    /// on the bench
    Bank,
    /// on the shelf until this tick
    Regal(u64),
    /// fetched: the money at this tick
    Zahlt(u64),
}

/// what one can do with what is chosen (the window's line)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anweisung {
    Nichts,
    /// take the part out, put it in (a spare part in the hand: that one), with this tool
    Heraus(u8),
    Hinein(u8),
    Buersten(u8),
    /// a part lies over it (its number), one under it is not in yet
    Verdeckt(u8),
    Fehlt(u8),
    /// broken, and no new one in the hand
    Ersatz(u8),
    Nehmen(u8),
    Aufziehen,
}

pub struct Werkbank {
    pub daten: Arc<Daten>,
    pub arbeit: Option<Arbeit>,
    /// the player sits at it
    pub an: bool,
    /// 0 the room's view .. 1 the bench's
    pub blende: f64,
    /// 0 the view at work .. 1 the view of the running device
    pub zeige: f64,
    pub wahl: Wahl,
    pub werkzeug: u8,
    pub dreh: [f64; 2],
    pub tut: Option<Tut>,
    /// seconds it runs (None: it stands)
    pub lauf: Option<f64>,
    pub laden: Laden,
    /// the customer of the shop's state (kunden.jfs)
    pub kunde: u8,
    /// the device on the counter, then on the shelf
    pub stueck: u8,
    /// Pfennig somebody still owes, and who
    pub schuldet: Option<(u8, i64)>,
    /// how many were served (the passing trade's seed)
    pub bedient: u32,
    /// its own chance
    zufall: u64,
    /// the entity of the counter's letter
    pub(crate) e_theke: Option<game::Entity>,
    /// messages for the game (key, values) after its own
    pub(crate) meldung: Option<(String, Vec<String>)>,
    /// (wave 5, the story) the customers fetch their devices themselves (kapitel.rs): the shelf waits for the flag kunde.holt
    pub(crate) persoenlich: bool,
}

/// the device without faults and dirt, everything in its place
fn heil(g: &Geraet) -> Vec<Teilstand> {
    g.teile.iter().map(|_| Teilstand { wo: Wo::Drin, heil: true, schmutz: 0 }).collect()
}

/// a part's place: its middle on the bench and its turn
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lage {
    pub ort: Vec3,
    pub rot: Quat,
}

impl Lage {
    /// a point of the model (in bench metres, from the part's middle) there
    pub fn punkt(&self, p: Vec3) -> Vec3 {
        self.ort + self.rot.rotate(p)
    }

    fn zwischen(&self, b: &Lage, k: f64) -> Lage {
        Lage { ort: self.ort.lerp(b.ort, k), rot: game::nlerp(self.rot, b.rot, k) }
    }
}

/// 0 at 0, 1 at 1, flat at both
fn sanft(x: f64) -> f64 {
    let x = clamp(x, 0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// the place k of the tray: eight compartments, then the ground left of the device for what is too large for them
fn schale(k: u8) -> Vec3 {
    if k < 8 {
        Vec3::new(0.137 + 0.06 * (k % 2) as f64, FILZ + 0.004, -0.0725 + 0.051 * (k / 2) as f64)
    } else {
        // (behind one another to the left, the last one in front)
        let i = (k - 8) as f64;
        Vec3::new(-0.2 - 0.004 * i, FILZ + 0.004 + 0.012 * i, -0.19 + 0.018 * i)
    }
}

/// the field k of the spare parts, left of the device
pub fn fach(k: u8) -> Vec3 {
    Vec3::new(-0.176, FILZ + 0.0008, -0.076 + 0.054 * k as f64)
}

/// a part as the window draws it
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Teilbild {
    pub lage: Lage,
    pub da: bool,
    pub heil: bool,
    pub schmutz: bool,
}

/// the bench as the window draws it
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bankbild {
    /// the device on the bench: its number, its parts; the rest of it stands at `rest`
    pub geraet: Option<u8>,
    pub teile: Vec<Teilbild>,
    pub rest: Option<Lage>,
    /// its size: 1 as on the bench, less for a pocket watch seen from the room
    pub gross: f64,
    /// seconds it runs (0: it stands)
    pub lauf: f64,
    /// the tool at work: which, its tip and its turn (its handle along y)
    pub werkzeug: Option<(u8, Lage)>,
    /// the spare parts: the part they replace, each field's place (None: empty), and its size against the right one
    pub faecher: Option<(u8, [Option<(Lage, f64)>; FAECHER])>,
    /// what is chosen, for the highlight
    pub wahl: Option<Wahl>,
    /// a device on the counter (with a letter) or on the shelf: its number, the place in the town
    pub theke: Option<(u8, Iso)>,
    pub regal: Option<(u8, Iso)>,
}

impl Werkbank {
    pub fn neu(daten: Arc<Daten>) -> Werkbank {
        Werkbank {
            daten,
            arbeit: None,
            an: false,
            blende: 0.0,
            zeige: 0.0,
            wahl: Wahl::Nichts,
            werkzeug: HAND,
            dreh: [0.0; 2],
            tut: None,
            lauf: None,
            laden: Laden::Bote,
            kunde: 0,
            stueck: 0,
            schuldet: None,
            bedient: 0,
            zufall: 0x1912_0717_5EED_0001,
            e_theke: None,
            meldung: None,
            persoenlich: false,
        }
    }

    /// splitmix64: the next number of the bench's own chance
    fn wurf(&mut self) -> u64 {
        self.zufall = self.zufall.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.zufall;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// the seed of the chance (the tests give devices of their own choice)
    pub fn same(&mut self, s: u64) {
        self.zufall = s;
    }

    /// a device comes onto the bench with these faults (none: the seed picks one or two)
    pub fn auflegen(&mut self, kunde: u8, geraet: u8, fehler: &[u8]) {
        let d = self.daten.clone();
        let g = &d.geraete[geraet as usize % d.geraete.len()];
        let mut f: Vec<u8> = fehler.to_vec();
        if f.is_empty() {
            let n = g.fehler.len() as u64;
            f.push((self.wurf() % n) as u8);
            if self.wurf() % 3 == 0 {
                let zwei = (self.wurf() % n) as u8;
                // (two faults of two parts)
                if g.fehler[zwei as usize].teil != g.fehler[f[0] as usize].teil {
                    f.push(zwei);
                }
            }
        }
        let mut teile = heil(g);
        for k in &f {
            let x = &g.fehler[*k as usize];
            let t = &mut teile[x.teil as usize];
            match x.art {
                Schaden::Kaputt => t.heil = false,
                Schaden::Fehlt => *t = Teilstand { wo: Wo::Fort, heil: false, schmutz: 0 },
                Schaden::Schmutz => t.schmutz = 3,
            }
        }
        self.arbeit = Some(Arbeit { kunde, geraet, fehler: f, gefunden: 0, teile, faecher: None, hand: None, aufgezogen: 0.0, fertig: false });
        self.lauf = None;
        self.tut = None;
        self.wahl = Wahl::Nichts;
        self.werkzeug = HAND;
        self.dreh = [0.0; 2];
        self.zeige = 0.0;
    }

    /// the entity of the counter's letter (the pictures put another bench into the same game)
    pub fn letter(&self) -> Option<game::Entity> {
        self.e_theke
    }

    pub fn set_letter(&mut self, e: Option<game::Entity>) {
        self.e_theke = e;
    }

    pub fn geraet(&self) -> Option<&Geraet> {
        self.arbeit.as_ref().map(|a| &self.daten.geraete[a.geraet as usize])
    }

    /// the parts in their places (a bit each)
    fn drin(&self) -> u32 {
        self.arbeit.as_ref().map_or(0, |a| a.teile.iter().enumerate().filter(|(_, t)| t.wo == Wo::Drin).fold(0, |m, (k, _)| m | 1 << k))
    }

    /// what one can do with part i
    pub fn anweisung_teil(&self, i: u8) -> Anweisung {
        let (Some(a), Some(g)) = (&self.arbeit, self.geraet()) else { return Anweisung::Nichts };
        let (Some(t), Some(s)) = (g.teile.get(i as usize), a.teile.get(i as usize)) else { return Anweisung::Nichts };
        let drin = self.drin();
        if let Some(m) = t.mit {
            // (it sits on a part that is out: it waits there with it)
            if drin & (1 << m) == 0 {
                return Anweisung::Fehlt(m);
            }
        }
        let ueber = t.ueber & drin;
        if ueber != 0 {
            return Anweisung::Verdeckt(ueber.trailing_zeros() as u8);
        }
        if s.wo == Wo::Drin {
            return if s.schmutz > 0 && (self.werkzeug == PINSEL) { Anweisung::Buersten(i) } else { Anweisung::Heraus(i) };
        }
        let fehlt = g.darunter(i) & !drin;
        // (what sits on this part came out with it, it does not lie under it)
        let fehlt = g.teile.iter().enumerate().filter(|(_, x)| x.mit == Some(i)).fold(fehlt, |m, (k, _)| m & !(1 << k));
        if fehlt != 0 {
            return Anweisung::Fehlt(fehlt.trailing_zeros() as u8);
        }
        if !s.heil && a.hand.is_none() {
            return Anweisung::Ersatz(i);
        }
        Anweisung::Hinein(i)
    }

    pub fn anweisung(&self) -> Anweisung {
        match self.wahl {
            Wahl::Nichts => Anweisung::Nichts,
            Wahl::Teil(i) => self.anweisung_teil(i),
            Wahl::Fach(k) => Anweisung::Nehmen(k),
            Wahl::Aufzug => Anweisung::Aufziehen,
        }
    }

    /// the tool for what is chosen (None: any)
    pub fn noetig(&self) -> Option<u8> {
        let g = self.geraet()?;
        match self.anweisung() {
            Anweisung::Heraus(i) | Anweisung::Hinein(i) => Some(g.teile[i as usize].werkzeug),
            Anweisung::Buersten(_) => Some(PINSEL),
            _ => None,
        }
    }

    /// every part is in and whole and clean
    pub fn bereit(&self) -> bool {
        self.arbeit.as_ref().is_some_and(|a| a.teile.iter().all(|t| t.wo == Wo::Drin && t.heil && t.schmutz == 0))
    }

    /// the fault (its number in the device's) the bench wants a spare part for now: found and not yet mended, one whose part
    /// can go in right away before one that has to wait
    pub fn gesucht(&self) -> Option<u8> {
        let (a, g) = (self.arbeit.as_ref()?, self.geraet()?);
        let offen = |k: usize, f: u8| {
            let x = &g.fehler[f as usize];
            a.gefunden & (1 << k) != 0 && x.art != Schaden::Schmutz && !a.teile[x.teil as usize].heil
        };
        let mut v = a.fehler.iter().enumerate().filter(|(k, f)| offen(*k, **f)).map(|(_, f)| *f);
        let jetzt = v.clone().find(|f| matches!(self.anweisung_teil(g.fehler[*f as usize].teil), Anweisung::Ersatz(_) | Anweisung::Hinein(_)));
        jetzt.or_else(|| v.next())
    }

    /// what can be chosen with keys, in order: the parts that can be taken or put now, the spare parts, the key
    pub fn ziele(&self) -> Vec<Wahl> {
        let mut v = Vec::new();
        let Some(a) = &self.arbeit else { return v };
        if self.lauf.is_none() {
            for i in 0..a.teile.len() as u8 {
                if matches!(self.anweisung_teil(i), Anweisung::Heraus(_) | Anweisung::Hinein(_) | Anweisung::Buersten(_) | Anweisung::Ersatz(_)) {
                    v.push(Wahl::Teil(i));
                }
            }
            if a.faecher.is_some() {
                for k in 0..FAECHER as u8 {
                    if a.hand != Some(k) {
                        v.push(Wahl::Fach(k));
                    }
                }
            }
        }
        v.push(Wahl::Aufzug);
        v
    }

    // ---- where things are

    /// the device's place in the bench's frame: its turn, and the point it turns about (bench metres)
    fn drehpunkt(&self, g: &Geraet) -> (Quat, Vec3, Vec3) {
        let z = sanft(self.zeige);
        let gier = self.dreh[0] * (1.0 - z) + g.zeigt.to_radians() * z;
        let nick = self.dreh[1] * (1.0 - z);
        let kipp = if g.kippt { core::f64::consts::PI * z } else { 0.0 };
        let rot = Quat::from_axis_angle(Vec3::X, nick).mul(Quat::from_axis_angle(Vec3::Y, gier)).mul(Quat::from_axis_angle(Vec3::Z, kipp));
        let c = Vec3::new(g.werk.x * (1.0 - z), g.werk.y, g.werk.z * (1.0 - z)) * g.mass;
        // (tilted it would dip into the felt: lifted by as much)
        let hoch = FILZ + sin(nick.abs()) * 0.1 + sin(kipp) * 0.27 * g.mass;
        (rot, c, c + Vec3::new(0.0, hoch, 0.0))
    }

    /// part i in the device
    fn im_geraet(&self, g: &Geraet, ort: Vec3) -> Lage {
        let (rot, c, hin) = self.drehpunkt(g);
        Lage { ort: hin + rot.rotate(ort * g.mass - c), rot }
    }

    /// part i in the tray: what pointed out of the device lies upwards
    fn in_schale(&self, g: &Geraet, i: u8, platz: u8) -> Lage {
        let t = &g.teile[i as usize];
        // (the side it came out of: the larger of up and towards the player)
        let aus = if t.weg.y >= t.weg.z { Vec3::Y } else { Vec3::Z };
        Lage { ort: schale(platz) + Vec3::new(0.0, 0.006, 0.0), rot: Quat::from_rotation_arc(aus, Vec3::Y) }
    }

    /// a part on its way: out along its way, over to the tray and down
    fn unterwegs(von: &Lage, nach: &Lage, weg: Vec3, u: f64) -> Lage {
        let u = sanft(u);
        let (a, d) = (von.ort, nach.ort);
        let b = a + weg;
        let c = d + Vec3::new(0.0, 0.07, 0.0);
        let (p, q, r) = (a.lerp(b, u), b.lerp(c, u), c.lerp(d, u));
        let ort = p.lerp(q, u).lerp(q.lerp(r, u), u);
        Lage { ort, rot: von.zwischen(nach, sanft(u * 1.5 - 0.35)).rot }
    }

    fn weg(&self, g: &Geraet, i: u8) -> Vec3 {
        self.drehpunkt(g).0.rotate(g.teile[i as usize].weg) * (0.55 * g.mass / 0.4)
    }

    /// how far the hands are: 0 .. 1
    fn fort(&self) -> f64 {
        self.tut.map_or(0.0, |t| t.t as f64 / t.dauer.max(1) as f64)
    }

    /// where part i is now
    pub fn teil_lage(&self, i: u8) -> Option<Lage> {
        let (a, g) = (self.arbeit.as_ref()?, self.geraet()?);
        let t = g.teile.get(i as usize)?;
        let dort = self.im_geraet(g, t.ort);
        if a.teile[i as usize].wo == Wo::Fort && !matches!(self.tut, Some(Tut { tat: Tat::Hinein(k), .. }) if k == i) {
            return None;
        }
        if let Some(m) = t.mit {
            // (it sits on another part: wherever that is, by its distance to it)
            let x = &g.teile[m as usize];
            if a.teile[m as usize].wo != Wo::Drin || matches!(self.tut, Some(Tut { tat: Tat::Heraus(k) | Tat::Hinein(k), .. }) if k == m) {
                let l = self.teil_lage(m)?;
                return Some(Lage { ort: l.punkt((t.ort - x.ort) * g.mass), rot: l.rot });
            }
        }
        if let Some(tut) = self.tut {
            let u = self.fort();
            // (the tool first, then the part: a screw turns for a third of the time)
            let ab = if t.werkzeug == 1 { 0.45 } else { 0.18 };
            match tut.tat {
                Tat::Heraus(k) if k == i => return Some(Werkbank::unterwegs(&dort, &self.in_schale(g, i, tut.platz), self.weg(g, i), (u - ab) / (1.0 - ab))),
                Tat::Hinein(k) if k == i => {
                    let von = match (a.hand, a.teile[i as usize].heil) {
                        (Some(f), false) => Lage { ort: fach(f), ..self.in_schale(g, i, 0) },
                        _ => self.in_schale(g, i, tut.platz),
                    };
                    return Some(Werkbank::unterwegs(&dort, &von, self.weg(g, i), 1.0 - u / (1.0 - ab)));
                }
                _ => {}
            }
        }
        match a.teile[i as usize].wo {
            Wo::Drin => Some(dort),
            Wo::Schale(p) => Some(self.in_schale(g, i, p)),
            Wo::Fort => None,
        }
    }

    /// the camera over the bench, in its frame: eye, forward (z towards the player)
    fn kamera(&self, g: &Geraet) -> (Vec3, Vec3) {
        let z = sanft(self.zeige);
        let m = |a: f64, b: f64| a + (b - a) * z;
        // (at work a little to the right: the tray belongs to the picture)
        let ziel = (g.werk * g.mass + Vec3::new(0.016, FILZ, 0.004)).lerp(Vec3::new(0.0, g.mitte.y * g.mass + FILZ, 0.0), z);
        let (s, c) = sincos(m(g.werkhoch, g.hoch).to_radians());
        let d = m(g.nah * 1.1, g.abstand);
        (ziel + Vec3::new(0.0, s, c) * d, Vec3::new(0.0, -s, -c))
    }

    /// the view between the room's and the bench's, and the field of view that goes with it
    pub fn ansicht(&self, o: &Orte, raum: View, feld: f64) -> (View, f64) {
        if self.blende <= 0.0 {
            return (raum, feld);
        }
        let Some(g) = self.geraet() else { return (raum, feld) };
        let b = bank_iso(o);
        let (eye, fwd) = self.kamera(g);
        let (eye, fwd) = (b.transform_point(eye), b.rot.rotate(fwd));
        let k = sanft(self.blende);
        let forward = raum.forward.lerp(fwd, k).normalize_or_zero();
        let rechts = forward.cross(Vec3::Y).normalize_or_zero();
        (View { eye: raum.eye.lerp(eye, k), forward, up: rechts.cross(forward) }, feld + (BLICKFELD - feld) * k)
    }

    /// what the pointer is on: the thing whose ball its ray passes nearest to the middle of (what can be handled now before
    /// what is covered)
    fn unter_zeiger(&self, z: [f64; 2]) -> Wahl {
        let Some(g) = self.geraet() else { return Wahl::Nichts };
        let (eye, fwd) = self.kamera(g);
        let rechts = Vec3::X;
        let hoch = rechts.cross(fwd);
        let dir = (fwd + rechts * z[0] + hoch * z[1]).normalize_or_zero();
        // (how near the ray passes a point, as a share of r: below 1 it hits)
        let daneben = |p: Vec3, r: f64| {
            let v = p - eye;
            let t = v.dot(dir);
            if t <= 0.0 {
                return f64::INFINITY;
            }
            let q = v - dir * t;
            sqrt(q.dot(q)) / r
        };
        let mut best = (1.0, Wahl::Nichts);
        let mut nimm = |d: f64, w: Wahl| {
            if d < best.0 {
                best = (d, w);
            }
        };
        let a = self.arbeit.as_ref();
        for (i, t) in g.teile.iter().enumerate() {
            let i = i as u8;
            let r = (t.r * g.mass).max(0.0085);
            let frei = !matches!(self.anweisung_teil(i), Anweisung::Verdeckt(_) | Anweisung::Fehlt(_));
            // (its place in the device, and where it lies now)
            let d = daneben(self.im_geraet(g, t.ort).ort, r);
            // (a small part over a large one wins by its size: the screw on the bridge)
            let gross = r * 2.0;
            nimm(if d < 1.0 { gross * (0.4 + 0.6 * d) + if frei { 0.0 } else { 0.4 } } else { d }, Wahl::Teil(i));
            if let Some(Wo::Schale(p)) = a.map(|a| a.teile[i as usize].wo) {
                let d = daneben(schale(p), 0.026);
                nimm(if d < 1.0 { 0.05 + 0.1 * d } else { d }, Wahl::Teil(i));
            }
        }
        if a.is_some_and(|a| a.faecher.is_some()) {
            for k in 0..FAECHER as u8 {
                let d = daneben(fach(k), 0.029);
                nimm(if d < 1.0 { 0.05 + 0.1 * d } else { d }, Wahl::Fach(k));
            }
        }
        best.1
    }

    /// where the pointer has to be to be on something (the scripted hands of the tests; None: not in the picture)
    pub fn zeiger_auf(&self, w: Wahl) -> Option<[f64; 2]> {
        let (a, g) = (self.arbeit.as_ref()?, self.geraet()?);
        let p = match w {
            Wahl::Teil(i) => match a.teile[i as usize].wo {
                Wo::Schale(p) => schale(p),
                _ => self.im_geraet(g, g.teile[i as usize].ort).ort,
            },
            Wahl::Fach(k) => fach(k),
            _ => return None,
        };
        let (eye, fwd) = self.kamera(g);
        let v = p - eye;
        let z = v.dot(fwd);
        (z > 0.02).then(|| [v.x / z, v.dot(Vec3::X.cross(fwd)) / z])
    }

    // ---- the tick

    /// a tick at the bench: `e` what the player does (nothing while they do not sit at it)
    pub fn tick(&mut self, e: &Bankeingabe, story: &mut Story, ereignisse: &mut Vec<Ereignis>) {
        let schritt = 1.0 / KOMMEN;
        self.blende = if self.an { (self.blende + schritt).min(1.0) } else { (self.blende - schritt).max(0.0) };
        let z = if self.lauf.is_some() && self.an { 1.0 } else { 0.0 };
        self.zeige = if self.zeige < z { (self.zeige + 1.0 / 60.0).min(z) } else { (self.zeige - 1.0 / 30.0).max(z) };
        let laut = |ereignisse: &mut Vec<Ereignis>, b: Banklaut| ereignisse.push(Ereignis::Bank(b));
        // it runs: the clock strikes, the cuckoo calls
        if let (Some(l), Some(g)) = (self.lauf, self.geraet()) {
            if self.an {
                let n = l + DT;
                let schlag = match g.id.as_str() {
                    "kaminuhr" => Some(Banklaut::Schlag),
                    "kuckucksuhr" => Some(Banklaut::Kuckuck),
                    _ => None,
                };
                if let Some(s) = schlag {
                    for t in RUFE {
                        if l < t && n >= t {
                            laut(ereignisse, s);
                        }
                    }
                }
                self.lauf = Some(n);
            }
        }
        if !self.an {
            return;
        }
        if e.verlassen {
            self.aufstehen();
            return;
        }
        self.dreh[0] = clamp(self.dreh[0] + e.drehen[0], -DREH_MAX[0], DREH_MAX[0]);
        self.dreh[1] = clamp(self.dreh[1] + e.drehen[1], -DREH_MAX[1], DREH_MAX[1]);
        if let Some(w) = e.werkzeug {
            if (w as usize) < WERKZEUGE.len() && w != self.werkzeug {
                self.werkzeug = w;
                laut(ereignisse, Banklaut::Fassen);
            }
        }
        // what the hands do goes on; nothing new until it is done
        if let Some(mut t) = self.tut {
            t.t += 1;
            self.tut = Some(t);
            if t.t >= t.dauer {
                self.tut = None;
                self.getan(t, story, ereignisse);
            }
        } else if self.blende >= 1.0 {
            if let Some(z) = e.zeiger {
                self.wahl = self.unter_zeiger(z);
            }
            if e.weiter != 0 {
                self.naechstes(e.weiter);
            }
            if e.schublade {
                self.schubladen(story, ereignisse);
            }
            if e.aufziehen {
                self.wahl = Wahl::Aufzug;
            }
            if e.tun || e.aufziehen {
                self.tun(ereignisse);
            }
        }
        self.sehen(story);
    }

    /// the player gets up: what the hands held goes back, everything else stays
    pub fn aufstehen(&mut self) {
        self.an = false;
        self.tut = None;
        self.wahl = Wahl::Nichts;
        if let Some(a) = self.arbeit.as_mut() {
            a.hand = None;
        }
        if self.arbeit.as_ref().is_some_and(|a| !a.fertig) {
            self.lauf = None;
        }
    }

    /// the next or the last thing one can choose
    fn naechstes(&mut self, d: i8) {
        let v = self.ziele();
        if v.is_empty() {
            return;
        }
        let n = v.len() as i32;
        let k = match v.iter().position(|w| *w == self.wahl) {
            Some(k) => (k as i32 + d as i32).rem_euclid(n),
            None if d > 0 => 0,
            None => n - 1,
        };
        self.wahl = v[k as usize];
    }

    fn melde(&mut self, text: &str, werte: Vec<String>) {
        self.meldung = Some((String::from(text), werte));
    }

    /// the spare parts out of their drawers, or back
    fn schubladen(&mut self, story: &mut Story, ereignisse: &mut Vec<Ereignis>) {
        let gesucht = self.gesucht();
        let Some(a) = self.arbeit.as_mut() else { return };
        if a.faecher.take().is_some() {
            a.hand = None;
            ereignisse.push(Ereignis::Bank(Banklaut::Schublade));
            return;
        }
        let Some(f) = gesucht else {
            self.melde("Es fehlt kein neues Teil.", Vec::new());
            return;
        };
        // (shuffled: the one that fits lies anywhere)
        let mut lage = [0u8, 1, 2, 3];
        for i in (1..FAECHER).rev() {
            let k = (self.wurf() % (i as u64 + 1)) as usize;
            lage.swap(i, k);
        }
        let d = self.daten.clone();
        if let Some(a) = self.arbeit.as_mut() {
            a.faecher = Some(Faecher { fehler: f, lage });
            let w = &d.kunden[a.kunde as usize].genommen;
            wirke(w, story);
        }
        ereignisse.push(Ereignis::Bank(Banklaut::Schublade));
        if matches!(self.wahl, Wahl::Nichts | Wahl::Aufzug) {
            self.wahl = Wahl::Fach(0);
        }
    }

    /// act on what is chosen
    fn tun(&mut self, ereignisse: &mut Vec<Ereignis>) {
        let d = self.daten.clone();
        let Some(a) = self.arbeit.as_ref() else { return };
        let g = &d.geraete[a.geraet as usize];
        let name = |i: u8| alloc::vec![g.teile[i as usize].name.clone()];
        let was = self.anweisung();
        let mut laut = |b: Banklaut| ereignisse.push(Ereignis::Bank(b));
        // the right tool
        if let Some(w) = self.noetig() {
            if w != self.werkzeug {
                self.melde("Dafür braucht es: {}", alloc::vec![String::from(WERKZEUGE[w as usize])]);
                laut(Banklaut::Falsch);
                return;
            }
        }
        let klang = |i: u8| match g.teile[i as usize].werkzeug {
            1 => Banklaut::Schraube,
            0 => Banklaut::Deckel,
            _ => Banklaut::Fassen,
        };
        // (a screw turns, a lid is lifted: each takes its time)
        let dauer = |i: u8| if g.teile[i as usize].werkzeug == 1 { 62 } else { 46 };
        if self.lauf.is_some() && !matches!(was, Anweisung::Aufziehen) {
            return;
        }
        match was {
            Anweisung::Nichts => {}
            Anweisung::Verdeckt(k) => self.melde("Darüber liegt noch: {}", name(k)),
            Anweisung::Fehlt(k) => self.melde("Erst gehört an seinen Platz: {}", name(k)),
            Anweisung::Ersatz(_) => self.melde("Hier gehört ein neues Teil hin. Es liegt in den Schubladen.", Vec::new()),
            Anweisung::Heraus(i) => {
                let gross = g.teile[i as usize].r * g.mass > 0.034;
                let belegt: Vec<u8> = a.teile.iter().filter_map(|t| if let Wo::Schale(p) = t.wo { Some(p) } else { None }).collect();
                let platz = (if gross { 8u8 } else { 0 }..40).find(|p| !belegt.contains(p)).unwrap_or(39);
                self.tut = Some(Tut { tat: Tat::Heraus(i), t: 0, dauer: dauer(i), platz });
                laut(klang(i));
            }
            Anweisung::Hinein(i) => {
                let s = a.teile[i as usize];
                let platz = if let Wo::Schale(p) = s.wo { p } else { 0 };
                if !s.heil {
                    // (the spare part in the hand: does it fit here?)
                    let passt = a.faecher.is_some_and(|f| g.fehler[f.fehler as usize].teil == i && a.hand.is_some_and(|h| f.lage[h as usize] == 0));
                    if !passt {
                        self.tut = Some(Tut { tat: Tat::Falsch(i), t: 0, dauer: 84, platz: 0 });
                        laut(Banklaut::Fassen);
                        return;
                    }
                }
                self.tut = Some(Tut { tat: Tat::Hinein(i), t: 0, dauer: dauer(i), platz });
                laut(if g.teile[i as usize].werkzeug == 1 { Banklaut::Schraube } else { Banklaut::Fassen });
            }
            Anweisung::Buersten(i) => {
                self.tut = Some(Tut { tat: Tat::Buersten(i), t: 0, dauer: 34, platz: 0 });
                laut(Banklaut::Pinsel);
            }
            Anweisung::Nehmen(k) => {
                self.tut = Some(Tut { tat: Tat::Nehmen(k), t: 0, dauer: 30, platz: 0 });
                laut(Banklaut::Fassen);
            }
            Anweisung::Aufziehen => {
                if self.lauf.is_some() {
                    // (once more from the start)
                    self.lauf = Some(0.0);
                    laut(Banklaut::Aufziehen);
                } else if self.bereit() {
                    self.tut = Some(Tut { tat: Tat::Aufziehen, t: 0, dauer: 36, platz: 0 });
                    laut(Banklaut::Aufziehen);
                } else {
                    self.melde("So läuft es nicht an: Es ist noch nicht alles heil und an seinem Platz.", Vec::new());
                    laut(Banklaut::Falsch);
                }
            }
        }
    }

    /// the hands are done
    fn getan(&mut self, t: Tut, story: &mut Story, ereignisse: &mut Vec<Ereignis>) {
        let d = self.daten.clone();
        let Some(a) = self.arbeit.as_mut() else { return };
        let g = &d.geraete[a.geraet as usize];
        let mut laut = |b: Banklaut| ereignisse.push(Ereignis::Bank(b));
        match t.tat {
            Tat::Heraus(i) => {
                a.teile[i as usize].wo = Wo::Schale(t.platz);
            }
            Tat::Hinein(i) => {
                let s = &mut a.teile[i as usize];
                if !s.heil {
                    // (the new part; the old one and the others go back into the drawer)
                    s.heil = true;
                    s.schmutz = 0;
                    a.hand = None;
                    a.faecher = None;
                }
                s.wo = Wo::Drin;
                laut(if g.teile[i as usize].werkzeug == 0 { Banklaut::Deckel } else { Banklaut::Sitzt });
                if self.bereit() {
                    self.wahl = Wahl::Aufzug;
                    self.melde("Alles ist heil und an seinem Platz. Jetzt aufziehen!", Vec::new());
                }
            }
            Tat::Falsch(_) => {
                a.hand = None;
                laut(Banklaut::Falsch);
                self.melde("Dieses Teil passt nicht. Die Maße stehen auf den Zetteln.", Vec::new());
            }
            Tat::Buersten(i) => {
                let s = &mut a.teile[i as usize];
                s.schmutz = s.schmutz.saturating_sub(1);
                if s.schmutz == 0 {
                    self.melde("Sauber: {}", alloc::vec![g.teile[i as usize].name.clone()]);
                    if self.bereit() {
                        self.wahl = Wahl::Aufzug;
                    }
                }
            }
            Tat::Nehmen(k) => {
                a.hand = Some(k);
                // (its place is the next thing to choose)
                if let Some(f) = a.faecher {
                    self.wahl = Wahl::Teil(g.fehler[f.fehler as usize].teil);
                }
            }
            Tat::Aufziehen => {
                a.aufgezogen = (a.aufgezogen + AUFZIEHEN).min(1.0);
                if a.aufgezogen >= 0.999 {
                    a.aufgezogen = 1.0;
                    self.lauf = Some(0.0);
                    if !a.fertig {
                        a.fertig = true;
                        let w = d.kunden[a.kunde as usize].heil.clone();
                        wirke(&w, story);
                        self.melde("Es läuft wieder!", Vec::new());
                    }
                }
            }
        }
        // (what was chosen may be out of reach now)
        if !matches!(self.wahl, Wahl::Aufzug | Wahl::Nichts) && !self.ziele().contains(&self.wahl) {
            self.wahl = Wahl::Nichts;
        }
    }

    /// faults that lie open are named
    fn sehen(&mut self, story: &mut Story) {
        if self.tut.is_some() {
            return;
        }
        let d = self.daten.clone();
        let Some(a) = self.arbeit.as_ref() else { return };
        let g = &d.geraete[a.geraet as usize];
        let drin = self.drin();
        let neu = a.fehler.iter().enumerate().find(|(k, f)| a.gefunden & (1 << k) == 0 && g.teile[g.fehler[**f as usize].teil as usize].ueber & drin == 0).map(|(k, f)| (k, *f));
        let Some((k, f)) = neu else { return };
        let erst = a.gefunden == 0;
        let offen = d.kunden[a.kunde as usize].offen.clone();
        if let Some(a) = self.arbeit.as_mut() {
            a.gefunden |= 1 << k;
        }
        if erst {
            wirke(&offen, story);
        }
        self.melde(&g.fehler[f as usize].befund, Vec::new());
    }

    // ---- the shop

    /// the place in the bench's data of the watch the coachman gave, if it waits to be repaired
    fn bote_wartet(&self, story: &Story) -> bool {
        self.laden == Laden::Bote && matches!(story.quest_state("taschenuhr"), QuestState::Active(_)) && !story.state.flags.contains("uhr.repariert") && story.state.inventory.count("taschenuhr") > 0
    }

    /// "use" on the bench -> sits down, or a message (the German key)
    pub fn hinsetzen(&mut self, story: &Story) -> Option<&'static str> {
        if self.arbeit.is_none() && self.bote_wartet(story) {
            let d = self.daten.clone();
            let k = &d.kunden[0];
            self.auflegen(0, k.geraet, &k.fehler);
        }
        if self.arbeit.is_none() {
            return Some("An der Werkbank gibt es gerade nichts zu tun.");
        }
        self.an = true;
        self.wahl = Wahl::Nichts;
        None
    }

    /// the shop's tick: customers come, fetch, pay; `nah` the player is in the workshop or at its door
    pub fn laden_tick(&mut self, takt: u64, nah: bool, story: &mut Story, ereignisse: &mut Vec<Ereignis>) {
        let d = self.daten.clone();
        let letzter = d.kunden.len() - 1;
        let sek = |s: f64| (s * TAKTE as f64) as u64;
        // the repaired device leaves the bench when the player gets up and the camera is back
        if !self.an && self.blende <= 0.0 && self.arbeit.as_ref().is_some_and(|a| a.fertig) {
            let (k, g) = self.arbeit.take().map_or((0, 0), |a| (a.kunde, a.geraet));
            self.stueck = g;
            self.lauf = None;
            self.zeige = 0.0;
            if !d.kunden[k as usize].bote {
                self.laden = Laden::Regal(takt + sek(d.kunden[k as usize].holt));
                self.melde("Das Stück steht im Regal, bis es geholt wird.", Vec::new());
            }
        }
        match self.laden {
            Laden::Bote => {
                if story.quest_state("taschenuhr") == QuestState::Done {
                    self.laden = Laden::Wartet(takt + sek(d.kunden[0].dann));
                    self.kunde = 1.min(letzter) as u8;
                    self.bedient += 1;
                }
            }
            Laden::Wartet(bis) => {
                // (nobody rings while the player sits at the bench or talks)
                if takt >= bis && !self.an {
                    if let Some((wer, pf)) = self.schuldet.take() {
                        // (an old bill first, the next customer a little later)
                        wirke(&format!("earn {pf}"), story);
                        story.take_events();
                        ereignisse.push(Ereignis::Geld);
                        self.melde("{} zahlt die alte Rechnung: {}.", alloc::vec![d.kunden[wer as usize].wer.clone(), format!("{} M", geld(pf))]);
                        self.laden = Laden::Wartet(takt + sek(12.0));
                        return;
                    }
                    self.laden = Laden::Theke;
                    // (the passing trade brings another device each time)
                    let letzter_kunde = self.kunde as usize == letzter;
                    self.stueck = if letzter_kunde { (self.wurf() % d.geraete.len() as u64) as u8 } else { d.kunden[self.kunde as usize].geraet };
                    let nr = self.kunde as i64;
                    wirke(&format!("counter theke.kunde = {nr}"), story);
                    story.take_events();
                    if nah {
                        ereignisse.push(Ereignis::Bank(Banklaut::Glocke));
                    }
                    self.melde("Ein Kunde war da: Auf der Ladentheke liegt ein Zettel.", Vec::new());
                }
            }
            Laden::Theke => {
                if story.state.flags.contains("theke.ja") {
                    wirke("clear theke.ja", story);
                    self.auflegen(self.kunde, self.stueck, &d.kunden[self.kunde as usize].fehler);
                    self.laden = Laden::Bank;
                    ereignisse.push(Ereignis::Bank(Banklaut::Papier));
                }
            }
            Laden::Bank => {}
            Laden::Regal(bis) => {
                let holt = !self.persoenlich || self.kunde as usize == letzter || story.state.flags.contains("kunde.holt");
                if takt >= bis && !self.an && holt {
                    let k = &d.kunden[self.kunde as usize];
                    if (self.kunde as usize) < letzter {
                        // (the quest is done with it; the money two seconds later, so both can be read)
                        wirke(&format!("set {}.geholt", k.id), story);
                    }
                    if nah {
                        ereignisse.push(Ereignis::Bank(Banklaut::Glocke));
                    }
                    self.laden = Laden::Zahlt(takt + sek(3.0));
                }
            }
            Laden::Zahlt(wann) => {
                if takt >= wann {
                    let k = &d.kunden[self.kunde as usize];
                    let wer = k.wer.clone();
                    let pf = format!("{} M", geld(k.lohn));
                    match k.zahlt {
                        Zahlt::Spaeter => {
                            self.schuldet = Some((self.kunde, k.lohn));
                            self.melde("{} hat das Stück geholt und zahlt beim nächsten Mal {}.", alloc::vec![wer, pf]);
                        }
                        z => {
                            let mut w = format!("earn {}", k.lohn);
                            if z == Zahlt::Ware && !k.ware.is_empty() {
                                w.push_str(&format!("; give {}", k.ware));
                            }
                            wirke(&w, story);
                            story.take_events();
                            ereignisse.push(Ereignis::Geld);
                            self.melde("{} hat das Stück geholt und zahlt {}.", alloc::vec![wer, pf]);
                        }
                    }
                    self.bedient += 1;
                    self.laden = Laden::Wartet(takt + sek(k.dann));
                    self.kunde = (self.kunde as usize + 1).min(letzter) as u8;
                }
            }
        }
    }

    // ---- the picture

    /// the bench as it is now
    pub fn bild(&self, o: &Orte) -> Bankbild {
        let mut b = Bankbild::default();
        let w = &o.werkstatt;
        // (on the counter it faces the door, on the shelf the room)
        let stellen = |ort: Vec3, g: &Geraet| Iso::new(w.welt(ort), w.drehung().mul(Quat::from_axis_angle(Vec3::Y, g.zeigt.to_radians())));
        match self.laden {
            Laden::Theke => b.theke = Some((self.stueck, stellen(THEKE, &self.daten.geraete[self.stueck as usize]))),
            Laden::Regal(_) => b.regal = Some((self.stueck, stellen(REGAL, &self.daten.geraete[self.stueck as usize]))),
            _ => {}
        }
        let (Some(a), Some(g)) = (&self.arbeit, self.geraet()) else { return b };
        b.geraet = Some(a.geraet);
        b.gross = g.echt + (1.0 - g.echt) * sanft(self.blende);
        b.lauf = self.lauf.unwrap_or(0.0);
        b.rest = Some(self.im_geraet(g, Vec3::ZERO));
        for (i, t) in a.teile.iter().enumerate() {
            let l = self.teil_lage(i as u8);
            // (a new part on its way in is whole already)
            let kommt = matches!(self.tut, Some(Tut { tat: Tat::Hinein(k), .. }) if k as usize == i);
            b.teile.push(Teilbild { lage: l.unwrap_or(Lage { ort: Vec3::ZERO, rot: Quat::IDENTITY }), da: l.is_some(), heil: t.heil || kommt && a.hand.is_some(), schmutz: t.schmutz > 0 });
        }
        if let Some(f) = a.faecher {
            let x = &g.fehler[f.fehler as usize];
            let i = x.teil;
            let mut felder = [None; FAECHER];
            for (k, o) in felder.iter_mut().enumerate() {
                let z = x.zettel[f.lage[k] as usize];
                // (its size by the second number of its note)
                let gross = clamp(z[1] / x.zettel[0][1].max(1e-9), 0.8, 1.2);
                let dort = Lage { ort: fach(k as u8) + Vec3::new(0.0, 0.004, 0.0), ..self.in_schale(g, i, 0) };
                let platz = self.im_geraet(g, g.teile[i as usize].ort);
                let ueber = Lage { ort: platz.ort + self.weg(g, i) * 0.7, rot: platz.rot };
                // (on its way between its field and over its place: up in an arc)
                let bogen = |u: f64| {
                    let mut l = dort.zwischen(&ueber, sanft(u));
                    l.ort.y += 0.05 * 4.0 * u * (1.0 - u);
                    l
                };
                let nehmen = if let Some(Tut { tat: Tat::Nehmen(n), .. }) = self.tut { Some(n) } else { None };
                if a.hand != Some(k as u8) {
                    *o = Some((if nehmen == Some(k as u8) { bogen(self.fort()) } else { dort }, gross));
                    continue;
                }
                if nehmen.is_some() {
                    // (another one is taken: this one goes back)
                    *o = Some((bogen(1.0 - self.fort()), gross));
                    continue;
                }
                // in the hand: over its place, or on its way there and back
                *o = match self.tut {
                    Some(Tut { tat: Tat::Hinein(_), .. }) => None,
                    Some(Tut { tat: Tat::Falsch(_), .. }) => {
                        let u = self.fort();
                        // (down, a moment, up and back to its field)
                        Some((if u < 0.3 { ueber.zwischen(&platz, sanft(u / 0.3) * 0.86) } else if u < 0.5 { ueber.zwischen(&platz, 0.86) } else { ueber.zwischen(&platz, 0.86).zwischen(&dort, sanft((u - 0.5) / 0.5)) }, gross))
                    }
                    _ => Some((ueber, gross)),
                };
            }
            b.faecher = Some((i, felder));
        }
        b.wahl = (self.an && self.wahl != Wahl::Nichts).then_some(self.wahl);
        b.werkzeug = self.werkzeug_lage(g);
        b
    }

    /// the tool at work: its tip, its turn
    fn werkzeug_lage(&self, g: &Geraet) -> Option<(u8, Lage)> {
        let t = self.tut?;
        let u = self.fort();
        let (i, w) = match t.tat {
            Tat::Heraus(i) | Tat::Hinein(i) | Tat::Falsch(i) => (i, g.teile[i as usize].werkzeug),
            Tat::Buersten(i) => (i, PINSEL),
            _ => return None,
        };
        if w == HAND {
            return None;
        }
        let teil = &g.teile[i as usize];
        let platz = self.im_geraet(g, teil.ort);
        let aus = if teil.weg.y >= teil.weg.z { Vec3::Y } else { Vec3::Z };
        let achse = self.drehpunkt(g).0.rotate(aus);
        // the part it holds, or the place it works at
        let spitze = match t.tat {
            Tat::Falsch(_) => {
                let k = sanft(if u < 0.3 { u / 0.3 } else if u < 0.5 { 1.0 } else { 1.0 - (u - 0.5) / 0.5 });
                platz.ort + self.weg(g, i) * (0.7 * (1.0 - 0.86 * k))
            }
            Tat::Buersten(_) => {
                let (s, c) = sincos(u * 9.0);
                let r = teil.r * g.mass * 0.6;
                platz.ort + self.drehpunkt(g).0.rotate(if aus == Vec3::Y { Vec3::new(s * r, 0.002, c * r) } else { Vec3::new(s * r, c * r, 0.002) })
            }
            _ => self.teil_lage(i).map_or(platz.ort, |l| l.ort),
        };
        // (the handle leans to the right and to the player, as a hand holds it; a screwdriver stands on its screw and turns)
        let lehnt = if w == 1 { achse } else { (achse * 1.0 + Vec3::new(0.45, 0.35, 0.3)).normalize_or_zero() };
        let mut rot = Quat::from_rotation_arc(Vec3::Y, lehnt);
        if w == 1 {
            let dreh = if matches!(t.tat, Tat::Hinein(_)) { sanft((u - 0.5) / 0.5) } else { -sanft(u / 0.45) };
            rot = rot.mul(Quat::from_axis_angle(Vec3::Y, dreh * 14.0));
        }
        Some((w, Lage { ort: spitze + achse * 0.001, rot }))
    }

    /// what the running device sounds like: its kind, the seconds a beat, how fast it goes
    pub fn klang(&self) -> Option<(Klangart, f64, f64)> {
        let (l, g) = (self.lauf?, self.geraet()?);
        (self.an || self.blende > 0.0).then_some((g.klang, g.takt, clamp(l / 0.5, 0.0, 1.0)))
    }

    // ---- saving

    pub fn schreiben(&self, w: &mut Writer) {
        w.u64(self.zufall);
        w.u8(self.kunde);
        w.u32(self.bedient);
        w.u8(self.stueck);
        let (art, t) = match self.laden {
            Laden::Bote => (0u8, 0u64),
            Laden::Wartet(t) => (1, t),
            Laden::Theke => (2, 0),
            Laden::Bank => (3, 0),
            Laden::Regal(t) => (4, t),
            Laden::Zahlt(t) => (5, t),
        };
        w.u8(art);
        w.u64(t);
        match self.schuldet {
            Some((k, pf)) => {
                w.bool(true);
                w.u8(k);
                w.i64(pf);
            }
            None => w.bool(false),
        }
        let Some(a) = &self.arbeit else {
            w.bool(false);
            return;
        };
        w.bool(true);
        w.u8(a.kunde);
        w.u8(a.geraet);
        w.u32(a.fehler.len() as u32);
        for f in &a.fehler {
            w.u8(*f);
        }
        w.u32(a.gefunden);
        w.u32(a.teile.len() as u32);
        for t in &a.teile {
            w.u8(match t.wo {
                Wo::Drin => 255,
                Wo::Fort => 254,
                Wo::Schale(p) => p,
            });
            w.bool(t.heil);
            w.u8(t.schmutz);
        }
        match a.faecher {
            Some(f) => {
                w.bool(true);
                w.u8(f.fehler);
                for k in f.lage {
                    w.u8(k);
                }
            }
            None => w.bool(false),
        }
        w.f64(a.aufgezogen);
        w.bool(a.fertig);
    }

    /// a save's section, checked against the devices the game has; nothing of the bench changes yet
    pub fn lesen(r: &mut Reader<'_>, d: &Daten) -> Result<Bankstand, SaveError> {
        let zufall = r.u64()?;
        let kunde = r.u8()?;
        let bedient = r.u32()?;
        let stueck = r.u8()?;
        if kunde as usize >= d.kunden.len() || stueck as usize >= d.geraete.len() {
            return Err(r.malformed("kunde"));
        }
        let art = r.u8()?;
        let t = r.u64()?;
        let laden = match art {
            0 => Laden::Bote,
            1 => Laden::Wartet(t),
            2 => Laden::Theke,
            3 => Laden::Bank,
            4 => Laden::Regal(t),
            5 => Laden::Zahlt(t),
            _ => return Err(r.malformed("laden")),
        };
        let schuldet = if r.bool()? {
            let k = r.u8()?;
            let pf = r.i64()?;
            if k as usize >= d.kunden.len() || !(0..=1_000_000).contains(&pf) {
                return Err(r.malformed("schuldet"));
            }
            Some((k, pf))
        } else {
            None
        };
        let arbeit = if r.bool()? {
            let kunde = r.u8()?;
            let geraet = r.u8()?;
            let Some(g) = d.geraete.get(geraet as usize).filter(|_| (kunde as usize) < d.kunden.len()) else { return Err(r.malformed("geraet")) };
            let n = r.count(1)?;
            let mut fehler = Vec::new();
            for _ in 0..n {
                let f = r.u8()?;
                if f as usize >= g.fehler.len() || fehler.len() >= 2 {
                    return Err(r.malformed("fehler"));
                }
                fehler.push(f);
            }
            let gefunden = r.u32()?;
            let n = r.count(3)?;
            // (a device whose parts changed since: the save is of another game)
            if n != g.teile.len() || fehler.is_empty() {
                return Err(r.malformed("teile"));
            }
            let mut teile = Vec::new();
            for _ in 0..n {
                let wo = match r.u8()? {
                    255 => Wo::Drin,
                    254 => Wo::Fort,
                    p if p < 40 => Wo::Schale(p),
                    _ => return Err(r.malformed("wo")),
                };
                teile.push(Teilstand { wo, heil: r.bool()?, schmutz: r.u8()?.min(3) });
            }
            let faecher = if r.bool()? {
                let f = r.u8()?;
                let mut lage = [0u8; FAECHER];
                for k in lage.iter_mut() {
                    *k = r.u8()?;
                }
                let mut s = lage;
                s.sort_unstable();
                if s != [0, 1, 2, 3] || g.fehler.get(f as usize).is_none_or(|x| x.zettel.len() != FAECHER) {
                    return Err(r.malformed("faecher"));
                }
                Some(Faecher { fehler: f, lage })
            } else {
                None
            };
            let aufgezogen = r.finite()?;
            let fertig = r.bool()?;
            Some(Arbeit { kunde, geraet, fehler, gefunden, teile, faecher, hand: None, aufgezogen: clamp(aufgezogen, 0.0, 1.0), fertig })
        } else {
            None
        };
        Ok(Bankstand { zufall, kunde, bedient, stueck, laden, schuldet, arbeit })
    }

    /// a save's state laid over the bench: the player stands beside it (None: a save from before it)
    pub fn uebernehmen(&mut self, st: Option<Bankstand>, takt: u64, story: &Story) {
        let d = self.daten.clone();
        let (e, p) = (self.e_theke, self.persoenlich);
        *self = Werkbank::neu(d);
        (self.e_theke, self.persoenlich) = (e, p);
        match st {
            Some(s) => {
                self.zufall = s.zufall;
                self.kunde = s.kunde;
                self.bedient = s.bedient;
                self.stueck = s.stueck;
                self.laden = s.laden;
                self.schuldet = s.schuldet;
                self.arbeit = s.arbeit;
            }
            None => {
                // (the watch was mended by the old bench's rules)
                if story.quest_state("taschenuhr") == QuestState::Done {
                    self.laden = Laden::Wartet(takt + 35 * TAKTE as u64);
                    self.kunde = 1;
                }
            }
        }
    }

    pub fn summe(&self, s: &mut Summe) {
        let mut w = Writer::new();
        self.schreiben(&mut w);
        s.bytes(&w.buf);
        s.u(self.an as u64 | (self.lauf.is_some() as u64) << 1 | (self.werkzeug as u64) << 8);
        s.f(self.blende);
        s.f(self.zeige);
        s.f(self.dreh[0]);
        s.f(self.dreh[1]);
        s.f(self.lauf.unwrap_or(-1.0));
        s.u(match self.wahl {
            Wahl::Nichts => 0,
            Wahl::Teil(i) => 1000 + i as u64,
            Wahl::Fach(i) => 2000 + i as u64,
            Wahl::Aufzug => 3000,
        });
        if let Some(t) = self.tut {
            s.u(t.t as u64);
        }
        for i in 0..self.geraet().map_or(0, |g| g.teile.len()) {
            if let Some(l) = self.teil_lage(i as u8) {
                s.v(l.ort);
            }
        }
    }
}

/// when a clock strikes or calls, seconds after it began to run
pub const RUFE: [f64; 3] = [1.6, 3.0, 4.4];

/// the cuckoo t seconds after its clock began to run: how far its door is open, how far it is out, how deep it bows
pub fn kuckuck(t: f64) -> (f64, f64, f64) {
    let auf = sanft((t - 0.9) / 0.3) * (1.0 - sanft((t - 5.6) / 0.35));
    let raus = sanft((t - 1.1) / 0.4) * (1.0 - sanft((t - 5.2) / 0.4));
    let mut nick = 0.0;
    for r in RUFE {
        for d in [0.04, 0.43] {
            let u = (t - r - d) / 0.3;
            if (0.0..1.0).contains(&u) {
                nick += 4.0 * u * (1.0 - u);
            }
        }
    }
    (auf, raus, nick)
}

/// how far the wheels are after `t` seconds (in beats, or seconds when they run on): a beat's step takes a third of it
pub fn schritt(g: &Geraet, t: f64) -> f64 {
    if g.stetig {
        // (it gets going within half a second)
        let u = clamp(t / 0.6, 0.0, 1.0);
        return t - 0.3 * u * (2.0 - u);
    }
    let x = t / g.takt;
    let n = x as i64 as f64;
    n + sanft((x - n) / 0.34)
}

/// where a swinging part is: -1 .. 1 (it passes its middle with the beat)
pub fn schwung(g: &Geraet, t: f64) -> f64 {
    if t <= 0.0 {
        return 0.0;
    }
    sin(core::f64::consts::PI * t / g.takt) * clamp(t / 1.2, 0.0, 1.0)
}

/// what a save holds of the bench
pub struct Bankstand {
    zufall: u64,
    kunde: u8,
    bedient: u32,
    stueck: u8,
    laden: Laden,
    schuldet: Option<(u8, i64)>,
    arbeit: Option<Arbeit>,
}

/// effects of the content on the story (an empty text: none)
fn wirke(text: &str, story: &mut Story) {
    if text.is_empty() {
        return;
    }
    if let Ok(fx) = Effects::parse(text) {
        let _ = story.apply(&fx);
    }
}

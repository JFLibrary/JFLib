// leben -- (wave 5) the town's life: the traffic on the roads (verkehr.rs), the tram (bahn.rs), the people (passanten.rs),
// ticked together before the physics of a tick (Spiel::tick, step 4b)
//
//   Teil     what every part does: one tick (its own state, its bodies in the Simulation, its things to use in the World, its
//            sounds), its obstacles and lasting sounds, a press of "use" on one of its things, its section of a saved game,
//            its share of the checksum.  All of it a pure function of the state and the surroundings (S5), the same bits on
//            every target
//   Leben    the three parts and the obstacles of the last tick.  Spiel::beleben turns it on (the window in the whole town,
//            the parts' own tests); without it a game is as it was before wave 5, bit for bit
//
// A part's things to use carry an action that begins with its PREFIX ("bahn:", "verkehr:", "passant:"): Spiel hands a press
// on them to it.  A part whose section a save lacks stays as it runs (saves from before wave 5).

use alloc::string::String;
use alloc::vec::Vec;

use game::save::{Reader, SaveBuilder, SaveError, SaveFile, Writer};
use game::story::Story;
use game::World;
use physics::Simulation;

use crate::ablauf::Summe;
use crate::bahn::Bahn;
use crate::orte::Orte;
use crate::passanten::Passanten;
use crate::umfeld::{Absicht, Dauerlaut, Hindernis, Laut, Sammlung, Umfeld};
use crate::verkehr::Verkehr;

/// what a part may change in a tick besides itself
pub struct Hand<'a> {
    pub sim: &'a mut Simulation,
    /// the things to use (lib/game's Usable)
    pub dinge: &'a mut World,
    /// the sounds of this tick
    pub laute: &'a mut Vec<Laut>,
}

/// one part of the town's life
pub trait Teil: Sized {
    /// what the actions of its things to use begin with
    const PREFIX: &'static str;
    /// its section in a saved game and that section's version
    const TAG: [u8; 4];
    const VERSION: u16;
    /// what its section holds, read before anything changes
    type Stand;

    fn neu(orte: &Orte, h: &mut Hand<'_>) -> Self;
    fn tick(&mut self, u: &Umfeld<'_>, h: &mut Hand<'_>);
    /// what is in the way of the others
    fn hindernisse(&self, out: &mut Vec<Hindernis>);
    /// where its vehicles are about to go
    fn absichten(&self, _out: &mut Vec<Absicht>) {}
    fn dauerlaute(&self, out: &mut Vec<Dauerlaut>);
    /// "use" on one of its things (the action without its prefix) -> the message to show (a German key)
    fn benutzen(&mut self, aktion: &str, story: &mut Story) -> Option<String>;
    fn schreiben(&self, w: &mut Writer);
    fn lesen(r: &mut Reader<'_>, version: u16) -> Result<Self::Stand, SaveError>;
    fn uebernehmen(&mut self, st: Self::Stand, h: &mut Hand<'_>);
    fn summe(&self, s: &mut Summe);
}

/// (g2fix) how many people live in the town and how many vehicles drive on its roads at once by day and in the evening: the
/// window's `--leute N`, `--autos N` and the benches take them; a save keeps its own people
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Zahlen {
    pub leute: usize,
    pub morgens: usize,
    pub abends: usize,
}

impl Default for Zahlen {
    fn default() -> Zahlen {
        Zahlen { leute: crate::passanten::ZAHL, morgens: crate::verkehr::MORGENS, abends: crate::verkehr::ABENDS }
    }
}

/// the sections of a save as read
pub struct Gelesen {
    verkehr: Option<<Verkehr as Teil>::Stand>,
    bahn: Option<<Bahn as Teil>::Stand>,
    passanten: Option<<Passanten as Teil>::Stand>,
}

/// the town's life
pub struct Leben {
    pub verkehr: Verkehr,
    pub bahn: Bahn,
    pub passanten: Passanten,
    /// the obstacles as of the end of the last tick, without the figure and the uncle's car
    pub sammlung: Sammlung,
}

impl Leben {
    pub fn neu(orte: &Orte, h: &mut Hand<'_>) -> Leben {
        Leben::mit(orte, h, Zahlen::default())
    }

    /// (g2fix) with so many people and vehicles
    pub fn mit(orte: &Orte, h: &mut Hand<'_>, z: Zahlen) -> Leben {
        let verkehr = Verkehr::mit_zahl(orte, z.morgens, z.abends);
        let bahn = Bahn::neu(orte, h);
        let mut l = Leben { verkehr, bahn, passanten: Passanten::mit_zahl(orte, z.leute), sammlung: Sammlung::default() };
        // (what one part must know of another's ground once and for all: where the people cross the lanes, where the lanes lie)
        l.verkehr.uebergaenge_setzen(&l.passanten.netz);
        let (v, b) = (&l.verkehr, &l.bahn);
        l.passanten.meiden(|p| v.auf_der_fahrt(p) || b.auf_der_fahrt(p));
        l.sammeln();
        l
    }

    /// the parts' obstacles anew
    fn sammeln(&mut self) {
        let mut v = core::mem::take(&mut self.sammlung.hindernisse);
        v.clear();
        self.verkehr.hindernisse(&mut v);
        self.bahn.hindernisse(&mut v);
        self.passanten.hindernisse(&mut v);
        self.sammlung.hindernisse = v;
        let mut a = core::mem::take(&mut self.sammlung.absichten);
        a.clear();
        self.verkehr.absichten(&mut a);
        self.bahn.absichten(&mut a);
        self.sammlung.absichten = a;
    }

    pub fn tick(&mut self, u: &Umfeld<'_>, h: &mut Hand<'_>) {
        self.verkehr.tick(u, h);
        self.bahn.tick(u, h);
        self.passanten.tick(u, h);
        self.sammeln();
    }

    pub fn dauerlaute(&self, out: &mut Vec<Dauerlaut>) {
        self.verkehr.dauerlaute(out);
        self.bahn.dauerlaute(out);
        self.passanten.dauerlaute(out);
    }

    /// None: not one of the parts' actions; else the message to show, if any
    pub fn benutzen(&mut self, aktion: &str, story: &mut Story) -> Option<Option<String>> {
        if let Some(a) = aktion.strip_prefix(Verkehr::PREFIX) {
            return Some(self.verkehr.benutzen(a, story));
        }
        if let Some(a) = aktion.strip_prefix(Bahn::PREFIX) {
            return Some(self.bahn.benutzen(a, story));
        }
        aktion.strip_prefix(Passanten::PREFIX).map(|a| self.passanten.benutzen(a, story))
    }

    pub fn schreiben(&self, b: &mut SaveBuilder) {
        b.section(Verkehr::TAG, Verkehr::VERSION, |w| self.verkehr.schreiben(w));
        b.section(Bahn::TAG, Bahn::VERSION, |w| self.bahn.schreiben(w));
        b.section(Passanten::TAG, Passanten::VERSION, |w| self.passanten.schreiben(w));
    }

    /// the parts' sections of a save (nothing changes yet)
    pub fn lesen(f: &SaveFile) -> Result<Gelesen, String> {
        fn teil<T: Teil>(f: &SaveFile) -> Result<Option<T::Stand>, String> {
            let Some(s) = f.section(T::TAG) else { return Ok(None) };
            if s.version > T::VERSION {
                return Err(alloc::format!("ein Spielstand einer neueren Version (Abschnitt {})", s.version));
            }
            let mut r = s.reader();
            let st = T::lesen(&mut r, s.version).map_err(|e| alloc::format!("{e}"))?;
            r.end().map_err(|e| alloc::format!("{e}"))?;
            Ok(Some(st))
        }
        Ok(Gelesen { verkehr: teil::<Verkehr>(f)?, bahn: teil::<Bahn>(f)?, passanten: teil::<Passanten>(f)? })
    }

    pub fn uebernehmen(&mut self, g: Gelesen, h: &mut Hand<'_>) {
        if let Some(st) = g.verkehr {
            self.verkehr.uebernehmen(st, h);
        }
        if let Some(st) = g.bahn {
            self.bahn.uebernehmen(st, h);
        }
        if let Some(st) = g.passanten {
            self.passanten.uebernehmen(st, h);
        }
        self.sammeln();
    }

    pub fn summe(&self, s: &mut Summe) {
        self.verkehr.summe(s);
        self.bahn.summe(s);
        self.passanten.summe(s);
    }
}

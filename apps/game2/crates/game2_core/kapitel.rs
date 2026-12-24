// kapitel -- (wave 5, the story) the six chapters on top of the town: which one the game is in, the cutscenes, the people of the
// story at their places, the customers who come in person, the great-uncle's marks, the train of the arrival
//
//   Kapitel        the state; it is there when the game tells the story (Spiel::erzaehlen: the window in the whole town, the
//                  tests of the group "kapitel").  A game without it plays as before, bit by bit
//   Spiel::ankommen     a new game with the arrival by train; am_markt: the same story, begun at the market's stop without it
//
// What opens what stands in the content (kapitel.txt: a quest per chapter, each step a condition over flags, so the player may do
// things in any order); this file only sets the flags the world gives (werkstatt.offen, markt.da, zeichen.*, kapitel.an).
//
// A tick (called from Spiel::tick):
//   film_tick       before the figure moves.  A cutscene (lib/game's TimelinePlayer) moves the player's figure and its other figures
//                   along the timeline, their feet on the ground under them, and holds the camera; the town's life goes on around
//                   it.  The handbrake's key held skips it: every effect of the timeline runs, everybody stands where it ends
//   kapitel_tick    before the town's life: circles on the ground, the marks at the bench, the people (one changes his place only
//                   while nobody looks), the customer in person, the train, the tram that waits for the new arrival
//   kapitel_ereignis   the story's events: a chapter begins (its title instead of a message), a timeline to play, the train's
//                   signals, the debt paid off
//
// A customer in person: with the story on, a mended device stays on the shelf until its owner has come in, stood at the counter and
// talked (k_kunden.txt sets kunde.holt; reparatur.rs waits for it).  He comes only while the player is in or before the workshop,
// waits as long as it takes, and goes again; he is there and gone only where the player does not see it.
//
// The story's bodies: fixed capsules for who stands, a kinematic one for the customer, kinematic boxes for the train.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::camera::{wrap_angle, View};
use game::cutscene::TimelinePlayer;
use game::interact::Usable;
use game::save::{Reader, SaveError, Writer};
use game::story::{Effects, QuestState, StoryEvent};
use game::{Entity, Pose};
use physics::math::{atan2, clamp, sincos, sqrt};
use physics::{BodyId, CharacterState, Filter, Iso, Quat, RigidBody, Shape, Vec3};

use crate::ablauf::Summe;
use crate::bahn;
use crate::erzaehlung::{Erzaehlung, KAPITEL};
use crate::kamera;
use crate::orte::Ort;
use crate::passanten::{Art, Haltung};
use crate::reparatur::{Banklaut, Laden, Wo};
use crate::spiel::{Ereignis, Modus, Spiel, DT, REICHWEITE, TAKTE};
use crate::umfeld::{Art as Hinderart, Dauerlaut, DauerArt, Hindernis, Laut, LautArt};
use crate::welt::{EBENE_LEUTE, EBENE_TUER, EBENE_WELT};
use crate::zug::{Phase as Zugphase, Zug};

/// the key held so long skips a cutscene (ticks); black after it, clearing after it
pub const HALTEN: u32 = 48;
const SCHWARZ_NACH: u32 = 24;
const HELL_NACH: u32 = 42;
/// a chapter's title, a mark under the loupe stay so long (ticks)
pub const TITEL_TAKTE: u64 = 6 * TAKTE as u64;
pub const LUPE_TAKTE: u64 = 9 * TAKTE as u64;
/// the numbers of the story's people in the picture and in the obstacles: the people, the customer, a cutscene's figures
pub const NR_LEUTE: u32 = 1_000_000;
pub const NR_GAST: u32 = 1_500_000;
pub const NR_FILM: u32 = 2_000_000;
/// how fast they turn (rad/s)
const DREHEN: f64 = 4.0;
/// the most points a customer takes round somebody; how long he waits before he does; when he says that he would like to pass
const UM: usize = 4;
const UM_NACH: u32 = 40;
const VORBEI_NACH: u32 = 330;
/// what was paid back with one instalment (Pfennig), the debt of the beginning
const RATE: i64 = 2000;
const SCHULDEN: i64 = 120_000;

/// a figure of a cutscene, where it is now
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filmfigur {
    pub ort: Vec3,
    pub gier: f64,
    pub tempo: f64,
    /// the way it has gone (its gait's phase)
    pub weg: f64,
    /// it has been placed once
    pub da: bool,
}

/// a cutscene that runs
#[derive(Clone, Debug, PartialEq)]
pub struct Film {
    pub nr: usize,
    pub lauf: TimelinePlayer,
    /// the tick shown
    pub takt: u32,
    /// the key held so long
    pub halten: u32,
    /// it is over: black for so many ticks more
    pub aus: Option<u32>,
    /// the timeline's figures but the player's, in the order of its darsteller
    pub figuren: Vec<Filmfigur>,
    pub kamera: Option<View>,
    pub feld: f64,
    /// its first tick has run
    begonnen: bool,
}

/// a person of the story in the world
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mensch {
    pub stelle: Option<u8>,
    pub ort: Vec3,
    pub gier: f64,
    /// where the place looks to
    pub grund: f64,
    koerper: Option<BodyId>,
    ding: Option<Entity>,
}

/// what the customer in person is at
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gastphase {
    Kommt,
    Steht,
    /// he has what he came for: a moment more at the counter
    Nimmt(u32),
    Geht,
}

/// a customer in person
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gast {
    pub kunde: u8,
    pub weg: u8,
    /// the way's point he goes to
    pub i: u8,
    pub phase: Gastphase,
    pub ort: Vec3,
    pub gier: f64,
    pub tempo: f64,
    pub strecke: f64,
    /// ticks somebody stands in his way
    pub wartet: u32,
    /// the points round whoever stands there, the next one last
    pub um: [Vec3; UM],
    pub um_n: u8,
    koerper: Option<BodyId>,
    ding: Option<Entity>,
}

/// somebody for the window to draw
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gestalt {
    pub nr: u32,
    pub art: Art,
    pub aussehen: u32,
    pub haltung: Haltung,
    pub ort: Vec3,
    pub gier: f64,
    pub tempo: f64,
    pub weg: f64,
    pub redet: bool,
}

/// the story's state
#[derive(Clone, Debug)]
pub struct Kapitel {
    pub daten: Arc<Erzaehlung>,
    pub film: Option<Film>,
    pub zug: Option<Zug>,
    pub leute: Vec<Mensch>,
    dinge: Vec<Option<Entity>>,
    pub gast: Option<Gast>,
    /// a chapter's title is shown (its index) until
    pub titel: Option<(u8, u64)>,
    /// a mark under the loupe (its index) until
    pub lupe: Option<(u8, u64)>,
    /// after a cutscene: how black it still is (1 .. 0)
    pub blende: f64,
    /// the camera jumped in this tick (the window shows no way between)
    pub schnitt: bool,
    /// the person the player talks to (index in leute)
    redet: Option<u8>,
}

/// a capsule for a person of the story
fn leib() -> Shape {
    Shape::capsule(0.62, 0.28)
}

fn eben(a: Vec3, b: Vec3) -> f64 {
    let (x, z) = (a.x - b.x, a.z - b.z);
    sqrt(x * x + z * z)
}

impl Kapitel {
    fn neu(daten: Arc<Erzaehlung>) -> Kapitel {
        let leute = daten.leute.iter().map(|_| Mensch { stelle: None, ort: Vec3::ZERO, gier: 0.0, grund: 0.0, koerper: None, ding: None }).collect();
        let dinge = daten.dinge.iter().map(|_| None).collect();
        Kapitel { daten, film: None, zug: None, leute, dinge, gast: None, titel: None, lupe: None, blende: 0.0, schnitt: false, redet: None }
    }

    /// how black the picture is now: 0 clear, 1 black
    pub fn schwarz(&self) -> f64 {
        let Some(f) = &self.film else { return self.blende };
        if f.aus.is_some() || !f.begonnen {
            return 1.0;
        }
        let t = f.takt as f64;
        let mut s = 0.0f64;
        for &[von, bis, vor, nach] in &self.daten.filme[f.nr].schwarz {
            let (von, bis) = (von as f64, bis as f64);
            let x = if t < von { 1.0 - (von - t) / (vor as f64).max(1.0) } else if t > bis { 1.0 - (t - bis) / (nach as f64).max(1.0) } else { 1.0 };
            s = s.max(x);
        }
        // (the key held: it darkens while one holds it)
        s.max(f.halten as f64 / HALTEN as f64 * 0.6).clamp(0.0, 1.0)
    }

    /// where the door is the new arrival gets out of
    fn tuer_ort(&self) -> Vec3 {
        self.zug.as_ref().map_or(Vec3::ZERO, |z| self.daten.gleis.lage(z.s, crate::zug::TUER.0).transform_point(Vec3::new(1.4, 1.8, 0.0)))
    }

    /// the arrival's train as long as it is there: its engine, the carriages' wheels
    pub fn dauerlaute(&self, out: &mut Vec<Dauerlaut>) {
        let Some(z) = &self.zug else { return };
        let g = &self.daten.gleis;
        // (it works when it gains speed, it blows off a little when it stands)
        let dampf = if z.a > 0.05 { 0.9 } else if z.v < 0.1 { 0.45 } else { 0.2 };
        let (l, w) = (g.lage(z.s, 0), g.lage(z.s, 1));
        let tempo = l.rot.rotate(Vec3::new(0.0, 0.0, z.v));
        out.push(Dauerlaut { id: 11 << 32, art: DauerArt::Lok { tempo: z.v, dampf }, ort: l.pos, tempo });
        if z.v > 0.2 {
            out.push(Dauerlaut { id: 11 << 32 | 1, art: DauerArt::Bahn { tempo: z.v, last: 0.0 }, ort: w.pos, tempo });
        }
    }

    /// the letterbox bars: 0 none, 1 full
    pub fn balken(&self) -> f64 {
        self.film.as_ref().map_or(0.0, |f| self.daten.filme[f.nr].tl.bars_at(f.takt))
    }

    /// is the player's figure seen
    pub fn held_sichtbar(&self) -> bool {
        self.film.as_ref().is_none_or(|f| f.takt >= self.daten.filme[f.nr].held_ab)
    }

    /// a named figure or person of the story plays in the cutscene that runs
    fn spielt_mit(&self, name: &str) -> bool {
        self.film.as_ref().is_some_and(|f| self.daten.filme[f.nr].darsteller.iter().any(|d| d.figur == name))
    }

    /// everybody the window draws
    pub fn gestalten(&self, out: &mut Vec<Gestalt>) {
        for (i, (m, d)) in self.leute.iter().zip(&self.daten.leute).enumerate() {
            if m.stelle.is_some() && !self.spielt_mit(&d.name) {
                out.push(Gestalt { nr: NR_LEUTE + i as u32, art: d.art, aussehen: d.aussehen, haltung: d.haltung, ort: m.ort, gier: m.gier, tempo: 0.0, weg: 0.0, redet: self.redet == Some(i as u8) });
            }
        }
        if let Some(g) = &self.gast {
            let (art, aussehen) = self.gast_art(g.kunde);
            out.push(Gestalt { nr: NR_GAST, art, aussehen, haltung: Haltung::Steht, ort: g.ort, gier: g.gier, tempo: g.tempo, weg: g.strecke, redet: g.phase == Gastphase::Steht && self.redet == Some(u8::MAX) });
        }
        if let Some(f) = &self.film {
            for (i, (x, d)) in f.figuren.iter().zip(&self.daten.filme[f.nr].darsteller).enumerate() {
                if x.da {
                    out.push(Gestalt { nr: NR_FILM + i as u32, art: d.art, aussehen: d.aussehen, haltung: Haltung::Steht, ort: x.ort, gier: x.gier, tempo: x.tempo, weg: x.weg, redet: false });
                }
            }
        }
    }

    fn gast_art(&self, kunde: u8) -> (Art, u32) {
        self.daten.besuch.leute.get((kunde as usize).saturating_sub(1)).map_or((Art::Buerger, 0), |l| (l.1, l.2))
    }

    /// the parts of the checksum
    pub fn summe(&self, m: &mut Summe) {
        m.u(self.film.as_ref().map_or(0, |f| 1 + f.nr as u64 + ((f.takt as u64) << 8)));
        if let Some(z) = &self.zug {
            z.summe(m);
        }
        for p in &self.leute {
            m.u(p.stelle.map_or(0, |s| 1 + s as u64));
            m.f(p.gier);
        }
        if let Some(g) = &self.gast {
            m.u(g.kunde as u64 | (g.i as u64) << 8);
            m.v(g.ort);
            m.f(g.gier);
        }
    }

    // ---- the save's section

    pub fn schreiben(&self, w: &mut Writer) {
        match &self.film {
            Some(f) => {
                w.bool(true);
                w.str(&self.daten.filme[f.nr].name);
                f.lauf.write(w);
                w.u32(f.takt);
                w.u32(f.aus.unwrap_or(u32::MAX));
                w.u32(f.figuren.len() as u32);
                for x in &f.figuren {
                    w.vec3(x.ort);
                    w.f64(x.gier);
                    w.f64(x.weg);
                    w.bool(x.da);
                }
            }
            None => w.bool(false),
        }
        match &self.zug {
            Some(z) => {
                w.bool(true);
                z.schreiben(w);
            }
            None => w.bool(false),
        }
        // (by name: the list may grow)
        w.u32(self.leute.len() as u32);
        for (m, d) in self.leute.iter().zip(&self.daten.leute) {
            w.str(&d.name);
            w.u8(m.stelle.unwrap_or(u8::MAX));
            w.f64(m.gier);
        }
        match &self.gast {
            Some(g) => {
                w.bool(true);
                w.u8(g.kunde);
                w.u8(g.weg);
                w.u8(g.i);
                let (p, t) = match g.phase {
                    Gastphase::Kommt => (0, 0),
                    Gastphase::Steht => (1, 0),
                    Gastphase::Nimmt(t) => (2, t),
                    Gastphase::Geht => (3, 0),
                };
                w.u8(p);
                w.u32(t);
                w.vec3(g.ort);
                w.f64(g.gier);
                w.f64(g.tempo);
                w.f64(g.strecke);
                w.u32(g.wartet);
                w.u8(g.um_n);
                for p in &g.um[..g.um_n as usize] {
                    w.vec3(*p);
                }
            }
            None => w.bool(false),
        }
        w.u8(self.titel.map_or(u8::MAX, |t| t.0));
        w.u64(self.titel.map_or(0, |t| t.1));
        w.u8(self.lupe.map_or(u8::MAX, |t| t.0));
        w.u64(self.lupe.map_or(0, |t| t.1));
        w.f64(self.blende);
        w.u8(self.redet.unwrap_or(254));
    }

    /// (a save from before the hills) the figures of a cutscene and a customer from the flat plan onto the ground
    pub fn heben(&mut self, gelaende: &crate::gelaende::Gelaende) {
        for f in self.film.iter_mut().flat_map(|f| f.figuren.iter_mut()) {
            f.ort = gelaende.welt(f.ort);
        }
        if let Some(g) = self.gast.as_mut() {
            g.ort = gelaende.welt(g.ort);
        }
    }

    pub fn lesen(r: &mut Reader<'_>, daten: &Arc<Erzaehlung>, version: u16) -> Result<Kapitel, SaveError> {
        let _ = version;
        let mut k = Kapitel::neu(daten.clone());
        if r.bool()? {
            let name = r.string()?;
            let Some(nr) = daten.film(&name) else { return Err(r.malformed("film")) };
            let lauf = TimelinePlayer::read(r)?;
            let takt = r.u32()?.min(daten.filme[nr].tl.length);
            let aus = r.u32()?;
            let n = r.count(33)?;
            let mut figuren = Vec::new();
            for _ in 0..n {
                figuren.push(Filmfigur { ort: r.vec3()?, gier: r.finite()?, tempo: 0.0, weg: r.finite()?, da: r.bool()? });
            }
            figuren.resize(daten.filme[nr].darsteller.len(), Filmfigur { ort: Vec3::ZERO, gier: 0.0, tempo: 0.0, weg: 0.0, da: false });
            k.film = Some(Film { nr, lauf, takt, halten: 0, aus: (aus != u32::MAX).then_some(aus.min(600)), figuren, kamera: None, feld: 0.0, begonnen: true });
        }
        if r.bool()? {
            k.zug = Some(Zug::lesen(r, &daten.gleis)?);
        }
        let n = r.count(13)?;
        for _ in 0..n {
            let (name, stelle, gier) = (r.string()?, r.u8()?, r.finite()?);
            if let Some(i) = daten.leute.iter().position(|d| d.name == name) {
                k.leute[i].stelle = Some(stelle).filter(|s| (*s as usize) < daten.leute[i].stellen.len());
                k.leute[i].gier = gier;
                if let Some(o) = k.leute[i].stelle.and_then(|s| daten.stelle(&daten.leute[i].stellen[s as usize])) {
                    (k.leute[i].ort, k.leute[i].grund) = (o.ort, o.gier);
                }
            }
        }
        if r.bool()? {
            let (kunde, weg, i, p, t) = (r.u8()?, r.u8()?, r.u8()?, r.u8()?, r.u32()?);
            let phase = match p {
                0 => Gastphase::Kommt,
                1 => Gastphase::Steht,
                2 => Gastphase::Nimmt(t),
                3 => Gastphase::Geht,
                _ => return Err(r.malformed("gast")),
            };
            let mut g = Gast { kunde, weg, i, phase, ort: r.vec3()?, gier: r.finite()?, tempo: r.finite()?, strecke: r.finite()?, wartet: r.u32()?, um: [Vec3::ZERO; UM], um_n: r.u8()?, koerper: None, ding: None };
            if g.um_n as usize > UM {
                return Err(r.malformed("gast"));
            }
            for p in &mut g.um[..g.um_n as usize] {
                *p = r.vec3()?;
            }
            if daten.besuch.wege.get(weg as usize).is_none_or(|w| i as usize >= w.len()) {
                return Err(r.malformed("gast"));
            }
            k.gast = Some(g);
        }
        let (t, tb) = (r.u8()?, r.u64()?);
        k.titel = (t as usize).lt(&KAPITEL.len()).then_some((t, tb));
        let (l, lb) = (r.u8()?, r.u64()?);
        k.lupe = (l as usize).lt(&daten.zeichen.len()).then_some((l, lb));
        k.blende = r.finite()?.clamp(0.0, 1.0);
        let re = r.u8()?;
        k.redet = Some(re).filter(|x| *x == u8::MAX || (*x as usize) < daten.leute.len());
        Ok(k)
    }
}

impl Spiel {
    /// the game tells the story from now on (the window in the whole town; a test): the people of the story stand at their places
    pub fn erzaehlen(&mut self, daten: Arc<Erzaehlung>) {
        if self.kapitel.is_none() {
            self.kapitel = Some(Kapitel::neu(daten));
            if let Some(b) = self.werkbank.as_mut() {
                b.persoenlich = true;
            }
        }
    }

    /// effects from the program itself (they are right: probleme() reads them with the content)
    fn wirke_text(&mut self, t: &str) {
        if let Ok(fx) = Effects::parse(t) {
            self.story.apply_or_report(&fx);
        }
    }

    fn marke(&self, f: &str) -> bool {
        self.story.state.flags.contains(f)
    }

    fn zaehler(&self, c: &str) -> i64 {
        self.story.state.counters.get(c).copied().unwrap_or(0)
    }

    /// a new game of the story: the key is Hagedorn's to give; the arrival by train
    pub fn ankommen(&mut self) {
        self.am_markt();
        self.story.state.flags.remove("markt.da");
        // the tram stands at the station until the new arrival gets in
        if let Some(l) = self.leben.as_mut() {
            let b = &mut l.bahn;
            b.s = b.linie.halte.first().map_or(b.s, |h| h.s);
            (b.s_vor, b.v, b.a, b.richtung, b.ziel, b.phase) = (b.s, 0.0, 0.0, 1, 0, bahn::Phase::Halt(60));
            (b.gitter, b.platz, b.stange) = ([0.0, 1.0], 1.0, 0.0);
            b.fuehrung = bahn::Fuehrung { bremse: 1.0, tueren: true, ..b.fuehrung };
        }
        self.film_beginnen("ankunft");
    }

    /// the same new game, begun at the market's stop: for who has seen the arrival, and for tests
    pub fn am_markt(&mut self) {
        if self.kapitel.is_none() {
            return;
        }
        let n = self.story.state.inventory.count("schluessel");
        if n > 0 && !self.tuer.aufgeschlossen {
            self.wirke_text(&format!("take schluessel {n}"));
        }
        self.wirke_text("set kapitel.an; set markt.da");
        self.story.take_events();
    }

    /// a saved game from before the story (or from a town without it), laid over a game that tells it: the chapters go on from what
    /// the player has done
    pub(crate) fn kapitel_nachholen(&mut self) {
        let Some(daten) = self.kapitel.as_ref().map(|k| k.daten.clone()) else { return };
        if self.marke("kapitel.an") {
            return;
        }
        let mut t = String::from("set kapitel.an; set markt.da");
        if self.tuer.aufgeschlossen {
            t.push_str("; set werkstatt.offen");
        }
        // (the key was in the pocket from the beginning; who has it knows the way)
        if self.story.state.inventory.count("schluessel") > 0 {
            t.push_str("; set hagedorn.kennt");
        }
        // whoever has his device back was here already: his mark was seen, what he knows was said
        for z in &daten.zeichen {
            if self.story.quest_state(&z.kunde) == QuestState::Done {
                t.push_str(&format!("; set zeichen.{}; counter zeichen += 1", z.kunde));
                if let Some(h) = hinweis_von(&z.kunde) {
                    t.push_str(&format!("; set hinweis.{h}; counter hinweise += 1"));
                }
            }
        }
        let raten = (SCHULDEN - self.zaehler("schulden")) / RATE;
        t.push_str(&format!("; counter raten = {}", raten.max(0)));
        self.wirke_text(&t);
        self.story.take_events();
    }

    // ---- the cutscenes

    /// a cutscene begins (one whose place is not built yet runs through at once: its effects, nothing to see)
    pub fn film_beginnen(&mut self, name: &str) {
        let Some(mut k) = self.kapitel.take() else { return };
        if let Some(nr) = k.daten.film(name) {
            let d = k.daten.clone();
            let f = &d.filme[nr];
            if self.modus != Modus::ZuFuss || f.bezug.as_ref().is_some_and(|b| d.ort(b).is_none()) {
                TimelinePlayer::new().skip(&f.tl, &mut self.story);
            } else {
                let leer = Filmfigur { ort: Vec3::ZERO, gier: 0.0, tempo: 0.0, weg: 0.0, da: false };
                k.film = Some(Film { nr, lauf: TimelinePlayer::new(), takt: 0, halten: 0, aus: None, figuren: alloc::vec![leer; f.darsteller.len()], kamera: None, feld: 0.0, begonnen: false });
                k.blende = 0.0;
                // (the world loads around the figure: it is where the cutscene begins from the first tick on)
                if let Some(x) = f.tl.sample(0).figures.iter().find(|x| x.figure == "held") {
                    let b = f.bezug.as_ref().and_then(|b| d.ort(b)).unwrap_or(Ort { ort: Vec3::ZERO, gier: 0.0 });
                    let p = b.ort + Quat::from_axis_angle(Vec3::Y, b.gier).rotate(x.pos);
                    self.figur = CharacterState::new(if f.bezug.is_none() { self.orte.gelaende.welt(p) } else { p });
                }
            }
        }
        self.kapitel = Some(k);
    }

    /// a cutscene runs
    pub fn im_film(&self) -> bool {
        self.kapitel.as_ref().is_some_and(|k| k.film.is_some())
    }

    /// the cutscene's camera
    pub(crate) fn film_ansicht(&self) -> Option<View> {
        self.kapitel.as_ref().and_then(|k| k.film.as_ref()).and_then(|f| f.kamera)
    }

    /// ... and its vertical field of view (radians)
    pub(crate) fn film_feld(&self) -> Option<f64> {
        self.kapitel.as_ref().and_then(|k| k.film.as_ref()).filter(|f| f.kamera.is_some()).map(|f| f.feld)
    }

    /// (1b) the cutscene's tick; true: it has the figure and the camera
    pub(crate) fn film_tick(&mut self, halten: bool) -> bool {
        let Some(mut k) = self.kapitel.take() else { return false };
        k.schnitt = false;
        if k.film.is_none() {
            k.blende = (k.blende - 1.0 / HELL_NACH as f64).max(0.0);
        }
        let an = self.gespraech.is_none() && k.film.is_some();
        if an {
            self.film_schritt(&mut k, halten);
        }
        self.kapitel = Some(k);
        an
    }

    fn film_schritt(&mut self, k: &mut Kapitel, halten: bool) {
        let d = k.daten.clone();
        let Some(f) = k.film.as_mut() else { return };
        let film = &d.filme[f.nr];
        if let Some(n) = f.aus {
            // over: black for a moment, the camera behind the figure
            self.figur.velocity = Vec3::ZERO;
            if n > 0 {
                f.aus = Some(n - 1);
                return;
            }
            k.film = None;
            // (a chapter that began with it: its title now)
            if let Some(t) = k.titel.as_mut() {
                t.1 = self.takt + HELL_NACH as u64 / 2 + TITEL_TAKTE;
            }
            k.blende = 1.0;
            k.schnitt = true;
            self.kamera.yaw = self.gier;
            self.kamera.pitch = kamera::NICK;
            self.kamera.distance = kamera::ARM;
            self.kamera_setzen();
            return;
        }
        f.halten = if halten { f.halten + 1 } else { f.halten.saturating_sub(4) };
        let ueber = f.halten >= HALTEN;
        let takt = if ueber { Some(f.lauf.skip(&film.tl, &mut self.story)) } else { f.lauf.tick(&film.tl, &mut self.story) };
        let Some(takt) = takt else {
            f.aus = Some(SCHWARZ_NACH);
            return;
        };
        let bezug = film.bezug.as_ref().and_then(|b| d.ort(b)).unwrap_or(Ort { ort: Vec3::ZERO, gier: 0.0 });
        let dreh = Iso::new(bezug.ort, Quat::from_axis_angle(Vec3::Y, bezug.gier));
        // (one in the town's own coordinates counts its heights over the flat plan)
        let gelaende = film.bezug.is_none().then(|| self.orte.gelaende.clone());
        let welt = |p: Vec3| gelaende.as_ref().map_or_else(|| dreh.transform_point(p), |g| g.welt(p));
        let bild = film.tl.sample(takt);
        // ---- the figures, their feet on what is under them
        for x in &bild.figures {
            let soll = welt(x.pos);
            let gier = wrap_angle(x.heading + bezug.gier);
            let held = x.figure == "held";
            let erster = !f.begonnen || ueber;
            let alt = if held { Some((self.figur.position, self.gier)) } else { film.darsteller.iter().position(|q| q.figur == x.figure).and_then(|i| f.figuren.get(i)).filter(|q| q.da).map(|q| (q.ort, q.gier)) };
            let sprung = erster || alt.is_none_or(|a| eben(a.0, soll) > 0.6);
            let filter = Filter::mask(EBENE_WELT | EBENE_TUER);
            let boden = self.sim.world().ray_cast(soll + Vec3::new(0.0, 0.45, 0.0), Vec3::new(0.0, -1.0, 0.0), 0.85, &filter).map_or(soll.y, |(_, h)| h.point.y);
            let (y, g) = match alt.filter(|_| !sprung) {
                Some((p, g)) => (p.y + clamp(boden - p.y, -2.2 * DT, 2.2 * DT), wrap_angle(g + clamp(wrap_angle(gier - g), -DREHEN * DT, DREHEN * DT))),
                None => (boden, gier),
            };
            let ort = Vec3::new(soll.x, y, soll.z);
            if held {
                let mut st = CharacterState::new(ort);
                let (s, c) = sincos(gier);
                st.velocity = if sprung { Vec3::ZERO } else { Vec3::new(-s * x.speed, 0.0, -c * x.speed) };
                st.grounded = true;
                self.figur = st;
                self.gier = g;
                self.luft = 0;
            } else if let Some(q) = film.darsteller.iter().position(|q| q.figur == x.figure).and_then(|i| f.figuren.get_mut(i)) {
                q.weg += x.speed * DT;
                (q.ort, q.gier, q.tempo, q.da) = (ort, g, x.speed, true);
            }
        }
        // ---- the camera
        let alt = f.kamera;
        if let Some(c) = bild.camera {
            let e = welt(c.eye);
            let z = welt(c.target);
            let v = z - e;
            let l = v.length();
            if l > 1e-6 {
                let fw = v * (1.0 / l);
                let (_, _, up) = game::camera::basis(atan2(-fw.x, -fw.z), atan2(fw.y, sqrt(fw.x * fw.x + fw.z * fw.z)));
                f.kamera = Some(View { eye: e, forward: fw, up });
                f.feld = c.fov * core::f64::consts::PI / 180.0;
                k.schnitt = alt.is_none_or(|a| (a.eye - e).length() > 1.2 || a.forward.dot(fw) < 0.96);
            }
        }
        f.takt = takt;
        f.begonnen = true;
        if ueber {
            f.aus = Some(SCHWARZ_NACH);
            // (the train of a skipped arrival stands at the platform and leaves soon)
            if let Some(z) = k.zug.as_mut() {
                let g = &d.gleis;
                (z.s, z.s_vor, z.v, z.phase) = (g.marke, g.marke, 0.0, Zugphase::Steht(crate::zug::STEHT - 8 * TAKTE));
            }
        }
    }

    // ---- the story's tick

    /// can the player see a point (a person's chest there) now
    fn gesehen(&self, v: &View, p: Vec3) -> bool {
        let q = p + Vec3::new(0.0, 1.2, 0.0);
        let d = q - v.eye;
        let l = d.length();
        if eben(p, self.fokus()) < 5.0 {
            return true;
        }
        if l > 90.0 || d.dot(v.forward) < 0.42 * l {
            return false;
        }
        let r = d * (1.0 / l);
        !self.sim.world().ray_cast(v.eye, r, l - 0.4, &Filter::mask(EBENE_WELT)).is_some_and(|(_, h)| h.t < l - 0.4)
    }

    /// (4b') the chapters' own world: called before the town's life
    pub(crate) fn kapitel_tick(&mut self) {
        if self.kapitel.is_none() {
            return;
        }
        let auge = self.ansicht();
        let Some(mut k) = self.kapitel.take() else { return };
        let d = k.daten.clone();
        let takt = self.takt;
        if k.film.is_none() && k.titel.is_some_and(|t| t.1 <= takt) {
            k.titel = None;
        }
        if k.lupe.is_some_and(|t| t.1 <= takt) {
            k.lupe = None;
        }
        // ---- what the world says to the story
        if self.tuer.aufgeschlossen && self.marke("kapitel.an") && !self.marke("werkstatt.offen") {
            self.wirke_text("set werkstatt.offen");
        }
        let wo = self.fokus();
        for a in &d.ausloeser {
            let Some(o) = d.ort(&a.ort) else { continue };
            if eben(wo, o.ort) < a.radius && a.wenn.eval(&self.story) {
                self.story.apply_or_report(&a.tut);
            }
        }
        self.zeichen_tick(&mut k);
        self.leute_stellen(&mut k, &auge);
        self.gast_tick(&mut k, &auge);
        // ---- the train
        if let Some(z) = k.zug.as_mut() {
            if z.tick(&d.gleis, self.hindernisse_jetzt()) {
                z.koerper_setzen(&d.gleis, &mut self.sim);
            } else {
                z.weg(&mut self.sim);
                k.zug = None;
            }
        }
        // ---- the tram waits at the station until the new arrival is in it, or has gone another way
        if self.marke("kapitel.an") && !self.marke("bahn.frei") {
            let figur = self.figur.position;
            let im_film = k.film.is_some();
            let da = self.marke("markt.da");
            if let Some(b) = self.leben.as_mut().map(|l| &mut l.bahn) {
                let halt = b.linie.halte.first().map_or(0.0, |h| h.s);
                let (p, _) = b.linie.weg.bei(halt);
                let weit = eben(figur, Vec3::new(p[0], 0.0, p[1])) > 170.0;
                let am = b.ziel == 0 && (b.s - halt).abs() < 0.5;
                if da || !am || !im_film && (b.an_bord(figur) || weit) {
                    self.wirke_text("set bahn.frei");
                } else if let bahn::Phase::Halt(t) = &mut b.phase {
                    // (it leaves two seconds after he is in)
                    *t = (*t).min(bahn::HALT - 2 * TAKTE);
                }
            }
        }
        self.kapitel = Some(k);
    }

    /// a part with one of the great-uncle's marks is out of its device: the mark is seen, once
    fn zeichen_tick(&mut self, k: &mut Kapitel) {
        let Some(b) = self.werkbank.as_ref().filter(|b| b.an) else { return };
        let (Some(a), Some(g)) = (&b.arbeit, b.geraet()) else { return };
        let kunde = &b.daten.kunden[a.kunde as usize].id;
        let Some(i) = k.daten.zeichen.iter().position(|z| z.kunde == *kunde) else { return };
        let z = &k.daten.zeichen[i];
        let Some(t) = g.teile.iter().position(|t| t.id == z.teil) else { return };
        let raus = !matches!(a.teile[t].wo, Wo::Drin);
        let marke = format!("zeichen.{}", z.kunde);
        if raus && self.marke("kapitel.an") && !self.marke(&marke) {
            self.wirke_text(&format!("set {marke}; counter zeichen += 1"));
            k.lupe = Some((i as u8, self.takt + LUPE_TAKTE));
            self.melde("Etwas ist hineingeritzt.", Vec::new());
        }
    }

    /// the people of the story at the places their conditions say; one goes from one to another only while nobody sees it
    fn leute_stellen(&mut self, k: &mut Kapitel, auge: &View) {
        let d = k.daten.clone();
        let film = k.film.is_some();
        for (i, m) in d.leute.iter().enumerate() {
            let soll = m.stellen.iter().position(|s| s.wenn.as_ref().is_none_or(|c| c.eval(&self.story)) && d.stelle(s).is_some()).map(|s| s as u8);
            let p = k.leute[i];
            let fehlt = p.stelle.is_some() && p.koerper.is_none();
            if (soll != p.stelle || fehlt) && k.redet != Some(i as u8) {
                let neu = soll.and_then(|s| d.stelle(&m.stellen[s as usize]));
                let frei = fehlt || film || self.takt == 0 || !(p.stelle.is_some() && self.gesehen(auge, p.ort) || neu.is_some_and(|n| self.gesehen(auge, n.ort)));
                if frei {
                    if let Some(b) = k.leute[i].koerper.take() {
                        self.sim.remove(b);
                    }
                    if let Some(e) = k.leute[i].ding.take() {
                        self.dinge.despawn(e);
                    }
                    // (a save knows the place, not the bodies)
                    let stelle = if fehlt { p.stelle } else { soll };
                    let ort = stelle.and_then(|s| d.stelle(&m.stellen[s as usize]));
                    k.leute[i].stelle = ort.is_some().then_some(stelle).flatten();
                    if let Some(o) = ort {
                        let b = self.sim.add(RigidBody::fixed(leib(), Iso::at(o.ort + Vec3::new(0.0, 0.9, 0.0))).with_layers(EBENE_LEUTE, u32::MAX)).ok();
                        let mut u = Usable::sphere(Vec3::new(0.0, 1.45, 0.0), 0.45, &m.hinweis, &format!("rede:{}", m.name)).with_reach(REICHWEITE);
                        if let Some(b) = b {
                            u = u.with_body(b);
                        }
                        let e = self.dinge.spawn_with((Pose::at(o.ort), u));
                        let gier = if fehlt { p.gier } else { o.gier };
                        k.leute[i] = Mensch { stelle: k.leute[i].stelle, ort: o.ort, gier, grund: o.gier, koerper: b, ding: Some(e) };
                    }
                }
            }
            // (towards who talks to him, back afterwards)
            let p = &mut k.leute[i];
            if p.stelle.is_some() {
                let soll = if k.redet == Some(i as u8) {
                    let v = self.figur.position - p.ort;
                    atan2(-v.x, -v.z)
                } else {
                    p.grund
                };
                p.gier = wrap_angle(p.gier + clamp(wrap_angle(soll - p.gier), -DREHEN * DT, DREHEN * DT));
            }
        }
        if self.gespraech.is_none() {
            k.redet = None;
        }
        // ---- the things at named places
        for (i, x) in d.dinge.iter().enumerate() {
            let da = x.wenn.as_ref().is_none_or(|c| c.eval(&self.story));
            match (d.ort(&x.ort), k.dinge[i]) {
                (Some(o), None) if da => {
                    let u = Usable::sphere(Vec3::new(0.0, 1.3, 0.0), 0.5, &x.hinweis, &format!("rede:{}", x.name)).with_reach(REICHWEITE);
                    k.dinge[i] = Some(self.dinge.spawn_with((Pose::at(o.ort), u)));
                }
                (_, Some(e)) if !da => {
                    self.dinge.despawn(e);
                    k.dinge[i] = None;
                }
                _ => {}
            }
        }
    }

    /// the customer in person
    fn gast_tick(&mut self, k: &mut Kapitel, auge: &View) {
        let d = k.daten.clone();
        let w = self.orte.werkstatt.clone();
        let punkt = |weg: usize, i: usize| {
            let p = d.besuch.wege[weg][i];
            w.welt(Vec3::new(p[0], w.boden(), p[1]))
        };
        let Some(b) = self.werkbank.as_mut() else { return };
        b.persoenlich = true;
        let wartet = matches!(b.laden, Laden::Regal(bis) if self.takt >= bis) && (b.kunde as usize) < b.daten.kunden.len() - 1;
        let (kunde, sitzt) = (b.kunde, b.an);
        if k.gast.is_none() {
            // he comes while the player is in the workshop or right before it, from where nobody sees him
            let h = w.haus(self.figur.position);
            let nah = self.modus == Modus::ZuFuss && h.x > -3.0 && h.x < 11.0 && h.z > w.raum[2] && h.z < 5.0;
            if !wartet || !nah || !self.tuer.aufgeschlossen || self.marke("kunde.holt") || k.film.is_some() {
                return;
            }
            let Some(weg) = (0..d.besuch.wege.len()).find(|&n| !self.gesehen(auge, punkt(n, 0))) else { return };
            let (p, q) = (punkt(weg, 0), punkt(weg, 1));
            let ort = self.boden_unter_punkt(p).unwrap_or(p);
            let v = q - p;
            let koerper = self.sim.add(RigidBody::kinematic(leib(), Iso::at(ort + Vec3::new(0.0, 0.9, 0.0))).with_layers(EBENE_LEUTE, u32::MAX)).ok();
            k.gast = Some(Gast { kunde, weg: weg as u8, i: 1, phase: Gastphase::Kommt, ort, gier: atan2(-v.x, -v.z), tempo: 0.0, strecke: 0.0, wartet: 0, um: [Vec3::ZERO; UM], um_n: 0, koerper, ding: None });
        }
        let Some(mut g) = k.gast else { return };
        let g_weg = g.weg as usize;
        let letzter = d.besuch.wege[g_weg].len() - 1;
        if g.koerper.is_none() {
            // (after a load)
            g.koerper = self.sim.add(RigidBody::kinematic(leib(), Iso::at(g.ort + Vec3::new(0.0, 0.9, 0.0))).with_layers(EBENE_LEUTE, u32::MAX)).ok();
        }
        // ---- the door: he opens it when it is shut
        let h = w.haus(g.ort);
        if !self.tuer.offen && g.phase != Gastphase::Steht && h.x > w.flur[0] - 0.4 && h.x < w.flur[3] + 0.4 && h.z > -2.4 && h.z < 1.5 {
            self.tuer.offen = true;
            self.ereignisse.push(Ereignis::TuerAuf);
        }
        // ---- his way: straight to the next point, never into somebody
        let ziel = match g.phase {
            Gastphase::Kommt | Gastphase::Geht if g.um_n > 0 => Some(g.um[g.um_n as usize - 1]),
            Gastphase::Kommt | Gastphase::Geht => Some(punkt(g.weg as usize, g.i as usize)),
            _ => None,
        };
        let (art, _) = k.gast_art(g.kunde);
        let schritt: f64 = if art.alt() { 0.9 } else if art.kind() { 1.35 } else { 1.2 };
        let mut soll_gier = g.gier;
        let mut tempo = 0.0;
        if let Some(z) = ziel {
            let v = Vec3::new(z.x - g.ort.x, 0.0, z.z - g.ort.z);
            let l = v.length();
            if g.um_n > 0 && l < 0.03 {
                g.um_n -= 1;
            } else if g.um_n == 0 && (l < 0.12 || l < 0.35 && g.i as usize != letzter && g.i != 0) {
                match (g.phase, g.i) {
                    (Gastphase::Kommt, i) if i as usize == letzter => {
                        g.phase = Gastphase::Steht;
                        let wer = self.werkbank.as_ref().map_or(String::new(), |b| b.daten.kunden[g.kunde as usize].wer.clone());
                        self.melde("{} steht an der Theke.", alloc::vec![wer]);
                    }
                    (Gastphase::Kommt, i) => {
                        g.i = i + 1;
                        // (the bell over the door)
                        if w.haus(g.ort).z < 0.6 && w.haus(punkt(g.weg as usize, i as usize + 1)).z < -0.9 {
                            self.ereignisse.push(Ereignis::Bank(Banklaut::Glocke));
                        }
                    }
                    (_, 0) => {}
                    (_, i) => g.i = i - 1,
                }
            } else {
                let r = v * (1.0 / l);
                soll_gier = atan2(-r.x, -r.z);
                let dreht = wrap_angle(soll_gier - g.gier).abs();
                let mut halt = false;
                for o in self.hindernisse_jetzt() {
                    if o.nr == NR_GAST {
                        continue;
                    }
                    let q = o.ort - g.ort;
                    let vor = q.x * r.x + q.z * r.z;
                    let quer = (q.x * r.z - q.z * r.x).abs();
                    let breit = o.halb[0].min(o.halb[1]) + 0.36;
                    if vor > 0.0 && vor < 0.75 + o.halb[0].max(o.halb[1]) && quer < breit && (q.y).abs() < 1.6 {
                        halt = true;
                    }
                }
                // (close by somebody who stands is no reason to stop when the next steps go past him)
                halt = halt && !self.strecke_frei(g.ort, g.ort + r * l.min(0.9), 0.24);
                g.wartet = if halt { g.wartet + 1 } else { 0 };
                // (somebody stays there: round him, when there is room; when not, he says so)
                if g.wartet > 0 && g.wartet.is_multiple_of(UM_NACH) {
                    self.vorbei(&mut g, |i| punkt(g_weg, i), letzter);
                }
                if g.wartet == VORBEI_NACH {
                    let wer = self.werkbank.as_ref().map_or(String::new(), |b| b.daten.kunden[g.kunde as usize].wer.clone());
                    self.melde("{} möchte gern vorbei.", alloc::vec![wer]);
                }
                tempo = if halt { 0.0 } else if dreht > 1.0 { 0.35 } else { schritt.min(0.5 + 1.6 * l) };
            }
        } else if let Gastphase::Nimmt(t) = g.phase {
            // (he has it: the shop has taken it off the shelf by then)
            let da = self.werkbank.as_ref().is_some_and(|b| matches!(b.laden, Laden::Regal(_)));
            g.phase = if t == 0 && !da { Gastphase::Geht } else { Gastphase::Nimmt(t.saturating_sub(1)) };
            if g.phase == Gastphase::Geht {
                g.i = letzter as u8 - 1;
                self.wirke_text("clear kunde.holt");
            }
        }
        if g.phase == Gastphase::Steht || matches!(g.phase, Gastphase::Nimmt(_)) {
            // to the counter; to the player while they talk
            let v = if self.gespraech.is_some() && k.redet == Some(u8::MAX) { self.figur.position - g.ort } else { w.drehung().rotate(Vec3::new(0.0, 0.0, -1.0)) };
            soll_gier = atan2(-v.x, -v.z);
            if self.marke("kunde.holt") && g.phase == Gastphase::Steht && self.gespraech.is_none() {
                g.phase = Gastphase::Nimmt(150);
            }
        }
        g.tempo += clamp(tempo - g.tempo, -3.0 * DT, 1.8 * DT);
        g.gier = wrap_angle(g.gier + clamp(wrap_angle(soll_gier - g.gier), -DREHEN * DT, DREHEN * DT));
        if g.tempo > 0.0 {
            if let Some(z) = ziel {
                let v = Vec3::new(z.x - g.ort.x, 0.0, z.z - g.ort.z);
                let l = v.length();
                if l > 1e-6 {
                    let weit = (g.tempo * DT).min(l);
                    g.ort = g.ort + v * (weit / l);
                    g.strecke += weit;
                }
            }
        }
        if let Some(b) = self.boden_unter_punkt(g.ort) {
            g.ort.y += clamp(b.y - g.ort.y, -1.8 * DT, 1.8 * DT);
        }
        if let Some(b) = g.koerper {
            self.sim.move_kinematic(b, Iso::at(g.ort + Vec3::new(0.0, 0.9, 0.0)), DT);
        }
        // ---- one can talk to him as soon as he stands; also on his way in, if one stands there
        let redet = matches!(g.phase, Gastphase::Steht) && !sitzt;
        match g.ding {
            None if redet => {
                let mut u = Usable::sphere(Vec3::new(0.0, 1.35, 0.0), 0.5, "Kundschaft bedienen", "rede:kunde").with_reach(REICHWEITE + 0.9);
                if let Some(b) = g.koerper {
                    u = u.with_body(b);
                }
                g.ding = Some(self.dinge.spawn_with((Pose::at(g.ort), u)));
            }
            Some(e) if !redet => {
                self.dinge.despawn(e);
                g.ding = None;
            }
            _ => {}
        }
        // ---- gone: outside, where nobody sees it
        let draussen = w.haus(g.ort).z > 0.9 && g.phase == Gastphase::Geht;
        if draussen && eben(g.ort, self.fokus()) > 9.0 && !self.gesehen(auge, g.ort) {
            if let Some(b) = g.koerper {
                self.sim.remove(b);
            }
            k.gast = None;
            return;
        }
        k.gast = Some(g);
    }

    /// the ground under a point within a step's height
    fn boden_unter_punkt(&self, p: Vec3) -> Option<Vec3> {
        self.sim.world().ray_cast(p + Vec3::new(0.0, 0.6, 0.0), Vec3::new(0.0, -1.0, 0.0), 1.4, &Filter::mask(EBENE_WELT)).map(|(_, h)| h.point)
    }

    /// whether a person fits at a point: the ground no step off, no wall, nobody (each half a metre broad) nearer than `luft`
    fn platz_da(&self, p: Vec3, hoch: f64, luft: f64) -> bool {
        let Some(b) = self.boden_unter_punkt(Vec3::new(p.x, hoch, p.z)).filter(|b| (b.y - hoch).abs() < 0.35) else { return false };
        let nah = self.hindernisse_jetzt().iter().filter(|o| o.nr != NR_GAST && (o.ort.y - hoch).abs() < 1.6).any(|o| {
            let (s, c) = sincos(o.gier);
            let (dx, dz) = (p.x - o.ort.x, p.z - o.ort.z);
            let (x, z) = ((dx * c - dz * s).abs() - o.halb[0], (dx * s + dz * c).abs() - o.halb[1]);
            let (x, z) = (x.max(0.0), z.max(0.0));
            x * x + z * z < luft * luft
        });
        if nah {
            return false;
        }
        let mut im = Vec::new();
        self.sim.world().overlap(&Shape::capsule(0.56, 0.24), &Iso::at(b + Vec3::new(0.0, 1.05, 0.0)), &Filter::mask(EBENE_WELT), &mut im);
        im.is_empty()
    }

    fn strecke_frei(&self, a: Vec3, b: Vec3, luft: f64) -> bool {
        let v = b - a;
        let n = 1 + (sqrt(v.x * v.x + v.z * v.z) / 0.15) as usize;
        (1..=n).all(|i| {
            let p = a + v * (i as f64 / n as f64);
            self.platz_da(p, p.y, luft)
        })
    }

    /// a customer's way round whoever stands before him: over the fewest points of a ring about that one to the next point of his
    /// own way that is free (two may be left out); nothing changes when there is none
    fn vorbei(&self, g: &mut Gast, punkt: impl Fn(usize) -> Vec3, letzter: usize) {
        const RING: usize = 24;
        const LUFT: f64 = 0.27;
        let Some(o) = self.hindernisse_jetzt().iter().filter(|o| o.nr != NR_GAST).min_by(|a, b| (a.ort - g.ort).length().total_cmp(&(b.ort - g.ort).length())) else { return };
        let mitte = o.ort;
        let r = o.halb[0].max(o.halb[1]) * 1.42 + 0.33;
        let ring: [Vec3; RING] = core::array::from_fn(|k| {
            let (s, c) = sincos(k as f64 * (core::f64::consts::TAU / RING as f64));
            Vec3::new(mitte.x + r * s, g.ort.y, mitte.z + r * c)
        });
        let frei: [bool; RING] = core::array::from_fn(|k| self.platz_da(ring[k], g.ort.y, LUFT));
        let i = g.i as usize;
        let kommt = g.phase == Gastphase::Kommt;
        for ziel in (0..3).filter_map(|n| if kommt { Some(i + n).filter(|i| *i <= letzter) } else { i.checked_sub(n) }) {
            let z = punkt(ziel);
            let z = self.boden_unter_punkt(z).unwrap_or(z);
            if !self.platz_da(z, z.y, LUFT) {
                continue;
            }
            // (breadth first from the customer: the first point that sees the goal ends it)
            let mut her = [u8::MAX; RING];
            let mut tiefe = [0u8; RING];
            let mut reihe: Vec<usize> = Vec::new();
            for k in (0..RING).filter(|&k| frei[k] && self.strecke_frei(g.ort, ring[k], LUFT)) {
                (her[k], tiefe[k]) = (k as u8, 1);
                reihe.push(k);
            }
            let mut n = 0;
            while n < reihe.len() {
                let k = reihe[n];
                n += 1;
                if self.strecke_frei(ring[k], z, LUFT) {
                    let (mut p, mut m) = (k, 0);
                    loop {
                        g.um[m] = ring[p];
                        m += 1;
                        if her[p] as usize == p {
                            break;
                        }
                        p = her[p] as usize;
                    }
                    (g.um_n, g.i) = (m as u8, ziel as u8);
                    return;
                }
                if tiefe[k] as usize == UM {
                    continue;
                }
                for q in (0..RING).filter(|&q| frei[q]) {
                    if her[q] == u8::MAX && self.strecke_frei(ring[k], ring[q], LUFT) {
                        (her[q], tiefe[q]) = (k as u8, tiefe[k] + 1);
                        reihe.push(q);
                    }
                }
            }
        }
    }

    /// what the town's life sees of the story (they stand like a parked thing: people go round them)
    pub(crate) fn kapitel_hindernisse(&self, out: &mut Vec<Hindernis>) {
        let Some(k) = &self.kapitel else { return };
        let mut dazu = |nr: u32, ort: Vec3, gier: f64, tempo: Vec3| out.push(Hindernis { art: Hinderart::Wagen, nr, ort, gier, halb: [0.3, 0.3], tempo });
        for (i, m) in k.leute.iter().enumerate().filter(|(_, m)| m.stelle.is_some()) {
            dazu(NR_LEUTE + i as u32, m.ort, m.gier, Vec3::ZERO);
        }
        if let Some(g) = &k.gast {
            let (s, c) = sincos(g.gier);
            dazu(NR_GAST, g.ort, g.gier, Vec3::new(-s * g.tempo, 0.0, -c * g.tempo));
        }
        if let Some(f) = &k.film {
            for (i, x) in f.figuren.iter().enumerate().filter(|(_, x)| x.da) {
                let (s, c) = sincos(x.gier);
                dazu(NR_FILM + i as u32, x.ort, x.gier, Vec3::new(-s * x.tempo, 0.0, -c * x.tempo));
            }
        }
        if let Some(z) = &k.zug {
            z.hindernisse(&k.daten.gleis, out);
        }
    }

    // ---- talking

    /// the story's dialog for somebody or something (None: not the story's)
    pub(crate) fn kapitel_rede(&mut self, name: &str) -> Option<(String, Option<Vec3>)> {
        self.kapitel.as_ref()?;
        if !self.marke("kapitel.an") {
            return None;
        }
        match name {
            "hagedorn" => return Some((String::from("k_hagedorn"), None)),
            "lindner" => return Some((String::from("k_lindner"), None)),
            "kunde" => {
                let g = self.kapitel.as_ref().and_then(|k| k.gast)?;
                self.wirke_text(&format!("counter besuch.kunde = {}", g.kunde));
                if let Some(k) = self.kapitel.as_mut() {
                    k.redet = Some(u8::MAX);
                }
                return Some((String::from("k_kunden"), Some(g.ort)));
            }
            _ => {}
        }
        let k = self.kapitel.as_mut()?;
        if let Some(i) = k.daten.leute.iter().position(|m| m.name == name) {
            k.redet = Some(i as u8);
            return Some((k.daten.leute[i].dialog.clone(), Some(k.leute[i].ort)));
        }
        let i = k.daten.dinge.iter().position(|x| x.name == name)?;
        let o = k.daten.ort(&k.daten.dinge[i].ort).map(|o| o.ort);
        Some((k.daten.dinge[i].dialog.clone(), o))
    }

    /// (7) an event of the story that is the chapters'; true: it was theirs, nobody else needs it
    pub(crate) fn kapitel_ereignis(&mut self, e: &StoryEvent) -> bool {
        if self.kapitel.is_none() {
            return false;
        }
        match e {
            StoryEvent::QuestStarted(q) => {
                let Some(i) = KAPITEL.iter().position(|k| k == q) else { return false };
                let bis = self.takt + TITEL_TAKTE;
                if let Some(k) = self.kapitel.as_mut() {
                    k.titel = Some((i as u8, bis));
                }
                self.ereignisse.push(Ereignis::AuftragNeu);
                true
            }
            StoryEvent::QuestDone(q) => {
                if !KAPITEL.contains(&q.as_str()) {
                    return false;
                }
                self.ereignisse.push(Ereignis::AuftragFertig);
                true
            }
            StoryEvent::Play(t) => {
                let t = t.clone();
                self.film_beginnen(&t);
                true
            }
            StoryEvent::Event(n) => {
                match n.as_str() {
                    "zug.ein" => {
                        if let Some(k) = self.kapitel.as_mut().filter(|k| k.zug.is_none()) {
                            let z = Zug::neu(&k.daten.gleis);
                            self.laute.push(Laut { art: LautArt::Lokpfiff, ort: k.daten.gleis.lage(z.s, 0).pos });
                            k.zug = Some(z);
                        }
                    }
                    "zug.tuer" => {
                        if let Some(z) = self.kapitel.as_mut().and_then(|k| k.zug.as_mut()) {
                            z.offen = true;
                            self.laute.push(Laut { art: LautArt::Bahntuer, ort: self.kapitel.as_ref().map_or(Vec3::ZERO, |k| k.tuer_ort()) });
                        }
                    }
                    "zug.ab" => {
                        if let Some(z) = self.kapitel.as_mut().and_then(|k| k.zug.as_mut()) {
                            z.abfahren();
                            self.laute.push(Laut { art: LautArt::Bahntuer, ort: self.kapitel.as_ref().map_or(Vec3::ZERO, |k| k.tuer_ort()) });
                        }
                    }
                    "tilgen" => self.tilgen(),
                    // (the errands', the shift's: fahrten.rs)
                    _ => return false,
                }
                true
            }
            _ => false,
        }
    }

    /// the town pays: the rest of the debt to the Kasse, what the player has paid already back to him
    fn tilgen(&mut self) {
        let raten = self.zaehler("raten").max(0);
        self.wirke_text("counter schulden = 0; set schulden.getilgt");
        if raten > 0 {
            self.wirke_text(&format!("earn {}", raten * RATE));
        }
    }

    // ---- what the window asks

    /// the chapter the game is in (0 the first; None: no story, or it has not begun)
    pub fn kapitel_nr(&self) -> Option<usize> {
        self.kapitel.as_ref()?;
        (0..KAPITEL.len()).rev().find(|i| self.story.quest_state(KAPITEL[*i]) != QuestState::NotStarted)
    }

    /// the aim of the chapter in one sentence (German key); None: the story is told, or not on
    pub fn kapitel_ziel(&self) -> Option<String> {
        let n = self.kapitel_nr()?;
        self.story.journal().iter().find(|j| j.quest == KAPITEL[n]).and_then(|j| j.current.map(|t| t.text.clone()))
    }

    /// the new arrival still carries the suitcase
    pub fn mit_koffer(&self) -> bool {
        self.kapitel.is_some() && self.marke("kapitel.an") && !self.marke("werkstatt.offen") && self.modus == Modus::ZuFuss
    }

    /// the page of the cash book that lies open while its dialog runs
    pub fn kassenbuch_seite(&self) -> Option<usize> {
        let k = self.kapitel.as_ref()?;
        let g = self.gespraech.as_ref()?;
        (self.inhalt.dialoge.get(g.dialog)?.0 == "kassenbuch").then(|| (self.zaehler("buch.seite").max(0) as usize).min(k.daten.seiten.len() - 1))
    }

    /// the notebook: (group, line) in the order of the content, both German keys
    pub fn notizen(&self) -> Vec<(String, String)> {
        let Some(k) = &self.kapitel else { return Vec::new() };
        let mut out: Vec<(String, String)> = k.daten.zeichen.iter().filter(|z| self.marke(&format!("zeichen.{}", z.kunde))).map(|z| (String::from("Die Zeichen"), z.notiz.clone())).collect();
        out.extend(k.daten.notizen.iter().filter(|n| n.wenn.eval(&self.story)).map(|n| (n.gruppe.clone(), n.text.clone())));
        out
    }

    /// a save's state of the story laid over the game: the bodies of the running one go first
    pub(crate) fn kapitel_uebernehmen(&mut self, neu: Option<Kapitel>) {
        let Some(mut alt) = self.kapitel.take() else { return };
        for m in alt.leute.iter_mut() {
            if let Some(b) = m.koerper.take() {
                self.sim.remove(b);
            }
            if let Some(e) = m.ding.take() {
                self.dinge.despawn(e);
            }
        }
        for e in alt.dinge.iter_mut().filter_map(|e| e.take()) {
            self.dinge.despawn(e);
        }
        if let Some(g) = alt.gast.take() {
            if let Some(b) = g.koerper {
                self.sim.remove(b);
            }
            if let Some(e) = g.ding {
                self.dinge.despawn(e);
            }
        }
        if let Some(z) = alt.zug.as_mut() {
            z.weg(&mut self.sim);
        }
        let fehlt = neu.is_none();
        self.kapitel = Some(neu.unwrap_or_else(|| Kapitel::neu(alt.daten.clone())));
        if fehlt {
            self.kapitel_nachholen();
        }
    }
}

/// whose hint a customer's talk is (k_kunden.txt)
fn hinweis_von(kunde: &str) -> Option<&'static str> {
    Some(match kunde {
        "kaminuhr" => "wendt",
        "spieluhr" => "sommer",
        "karussell" => "liesel",
        "kuckucksuhr" => "wirt",
        "bahnuhr" => "brandes",
        "ratsuhr" => "pfeiffer",
        _ => return None,
    })
}

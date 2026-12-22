// ablauf -- a scripted play of game 2 for the tests, the checksums and the pictures: steps a player would do (walk to a
// place, look at something, use it, answer in a dialog, drive), turned into each tick's Eingabe by a deterministic little
// driver, and the checksum of what happened
//
//   Schritt       Gehe (to a point of the market, walking or running), Schaue (the camera at a point), Benutze (with the
//                 hint it expects), Weiter / Antworte (a dialog), Fahre (throttle and steering for some ticks), Halte
//                 (brake until the car stands), Warte
//   Spieler       runs a list of steps on a game, one Eingabe per tick; a step that does not reach its goal in its time
//                 is a failure (the text says which and where)
//   Summe         FNV-1a over the state every second and at the end: the checksum of `game2 --sums`
//   Handwerker    (wave 5) the hands at the bench: what a player would do next to mend the device that lies there, with the
//                 keys or with the pointer alone
//   werkstatt()   (wave 5) a play of the bench: the coachman's watch, then the first customer from the letter to the pay
//   geschichte()  the standard play: the coachman's watch from the job to the pay, the door, the workshop's bench,
//                 drawers and ledger, the creditor, the car out and back
//
// The places come from orte.jfs (people, door, car) and the workshop's house frame, so the same play runs in the replica
// and in the baked world.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::camera::wrap_angle;
use game::save::Writer;
use physics::math::{atan2, sqrt};
use physics::Vec3;

use crate::geraete::{Schaden, PINSEL};
use crate::orte::Orte;
use crate::reparatur::{Anweisung, Bankeingabe, Laden, Wahl, Werkbank, Wo};
use crate::spiel::{Anzeige, Eingabe, Modus, Spiel};

/// a step of a scripted play
#[derive(Clone, Debug, PartialEq)]
pub enum Schritt {
    /// walk (or run) until the feet are this near to the point (horizontally)
    Gehe { ziel: Vec3, laufen: bool, nah: f64 },
    /// the camera's view from the head at a point
    Schaue(Vec3),
    /// use what is under the gaze; its hint must be this text
    Benutze(&'static str),
    /// a dialog's line: go on
    Weiter,
    /// a dialog's choice: take this answer (it must be offered)
    Antworte(u8, &'static str),
    /// drive with this input for so many ticks
    Fahre { vor: f64, seite: f64, takte: u32 },
    /// brake until the car stands (against its motion: S forward, W backward, and the handbrake)
    Halte,
    /// nothing for so many ticks
    Warte(u32),
    /// (wave 5) mend the device on the bench by hand until it runs; true: with the pointer alone, else with keys
    Repariere(bool),
    /// (wave 5) get up from the bench
    Aufstehen,
    /// (wave 5) wait until a customer left a letter on the counter, or until the shelf is empty and paid (at most 4 minutes)
    Kundschaft(bool),
    /// a mark for the tests: the state now (a save, a picture)
    Marke(&'static str),
}

/// FNV-1a 64 over the observed values
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summe {
    pub h: u64,
    pub n: u64,
}

impl Default for Summe {
    fn default() -> Self {
        Summe { h: 0xcbf2_9ce4_8422_2325, n: 0 }
    }
}

impl Summe {
    pub fn bytes(&mut self, b: &[u8]) {
        for &x in b {
            self.h ^= x as u64;
            self.h = self.h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        self.n += 1;
    }
    pub fn u(&mut self, v: u64) {
        self.bytes(&v.to_le_bytes());
    }
    pub fn f(&mut self, v: f64) {
        self.u(v.to_bits());
    }
    pub fn v(&mut self, v: Vec3) {
        self.f(v.x);
        self.f(v.y);
        self.f(v.z);
    }
    pub fn s(&mut self, s: &str) {
        self.bytes(s.as_bytes());
    }

    /// the game's state now
    pub fn spiel(&mut self, s: &Spiel) {
        self.u(s.takt);
        self.u(s.modus as u64);
        self.v(s.figur.position);
        self.v(s.figur.velocity);
        self.f(s.gier);
        self.f(s.kamera.yaw);
        self.f(s.kamera.pitch);
        self.f(s.kamera_abstand);
        self.f(s.kamera_seite);
        self.u(s.kamera_nah as u64);
        self.f(s.tuer.auf);
        self.u(s.tuer.offen as u64 | (s.tuer.aufgeschlossen as u64) << 1);
        let l = s.auto_lage();
        self.v(l.pos);
        self.f(l.rot.x);
        self.f(l.rot.y);
        self.f(l.rot.z);
        self.f(l.rot.w);
        self.u(s.wagen.gang as u64);
        let mut w = Writer::new();
        s.story.write_state(&mut w);
        self.bytes(&w.buf);
        if let Some(g) = &s.gespraech {
            match &g.anzeige {
                Anzeige::Zeile { sprecher, text } => {
                    self.s(sprecher);
                    self.s(text);
                }
                Anzeige::Wahl(a) => {
                    for t in a {
                        self.s(t);
                    }
                }
            }
        }
        if let Some(h) = &s.hinweis {
            self.s(&h.text);
        }
        // (wave 5; nothing while the town's life is off)
        if let Some(l) = &s.leben {
            l.summe(self);
        }
        // (and while the bench acts by its old rules)
        if let Some(b) = &s.werkbank {
            b.summe(self);
        }
        // (and while the story is not told)
        if let Some(k) = &s.kapitel {
            k.summe(self);
        }
        // (and before the first errand or ride)
        if let Some(f) = &s.fahrten {
            f.summe(self);
        }
        if let Some(h) = &s.schloss {
            h.summe(self);
        }
    }
}

/// a running scripted play
#[derive(Clone, Debug)]
pub struct Spieler {
    pub schritte: Vec<Schritt>,
    pub i: usize,
    /// ticks in the current step
    pub takte: u32,
    /// the first failure
    pub fehler: Option<String>,
    /// marks reached: (name, tick)
    pub marken: Vec<(&'static str, u64)>,
    gedrueckt: bool,
}

/// the longest a walk may take (ticks): 40 s
const GEHEN_MAX: u32 = 40 * 60;

impl Spieler {
    pub fn neu(schritte: Vec<Schritt>) -> Spieler {
        Spieler { schritte, i: 0, takte: 0, fehler: None, marken: Vec::new(), gedrueckt: false }
    }

    pub fn fertig(&self) -> bool {
        self.i >= self.schritte.len() || self.fehler.is_some()
    }

    fn naechster(&mut self) {
        self.i += 1;
        self.takte = 0;
        self.gedrueckt = false;
    }

    fn falsch(&mut self, s: &Spiel, was: String) {
        if self.fehler.is_none() {
            let p = s.ort();
            self.fehler = Some(format!("Schritt {} ({:?}) bei Takt {}, die Figur bei ({:.2}, {:.2}, {:.2}): {}", self.i, self.schritte[self.i], s.takt, p.x, p.y, p.z, was));
        }
    }

    /// the input of the next tick (the step advances when its goal is reached before it)
    pub fn eingabe(&mut self, s: &Spiel) -> Eingabe {
        let mut e = Eingabe::default();
        while !self.fertig() {
            let st = self.schritte[self.i].clone();
            self.takte += 1;
            match st {
                Schritt::Gehe { ziel, laufen, nah } => {
                    let p = s.ort();
                    let d = Vec3::new(ziel.x - p.x, 0.0, ziel.z - p.z);
                    let l = sqrt(d.x * d.x + d.z * d.z);
                    if l <= nah {
                        self.naechster();
                        continue;
                    }
                    if self.takte > GEHEN_MAX {
                        self.falsch(s, format!("nicht angekommen, noch {l:.2} m"));
                        break;
                    }
                    // the camera along the way (walking is along the camera's ground direction)
                    let soll = atan2(-d.x, -d.z);
                    e.blick_x = -wrap_angle(soll - s.kamera.yaw);
                    e.vor = 1.0;
                    // (near the goal slower, so it stops on it)
                    if l < 0.6 {
                        e.vor = (l / 0.6).max(0.35);
                    }
                    e.laufen = laufen && l > 2.0;
                    return e;
                }
                Schritt::Schaue(ziel) => {
                    // the camera's ray goes through its pivot over the shoulder: aim from there (kamera.rs, blick_auf)
                    let (gier, nick) = s.blick_auf(ziel);
                    e.blick_x = -wrap_angle(gier - s.kamera.yaw);
                    e.blick_y = -(nick - s.kamera.pitch);
                    self.naechster();
                    return e;
                }
                Schritt::Benutze(soll) => {
                    if self.gedrueckt {
                        self.naechster();
                        continue;
                    }
                    // (the hint of the last tick is what the press takes)
                    match &s.hinweis {
                        Some(h) if h.text == soll => {
                            e.benutzen = true;
                            self.gedrueckt = true;
                            return e;
                        }
                        _ if self.takte < 3 => return e,
                        h => {
                            let h = h.as_ref().map_or_else(|| String::from("kein Hinweis"), |h| format!("der Hinweis „{}“", h.text));
                            self.falsch(s, format!("„{soll}“ erwartet, {h}"));
                            break;
                        }
                    }
                }
                Schritt::Weiter => {
                    if self.gedrueckt {
                        self.naechster();
                        continue;
                    }
                    match s.gespraech.as_ref().map(|g| &g.anzeige) {
                        Some(Anzeige::Zeile { .. }) => {
                            e.weiter = true;
                            self.gedrueckt = true;
                            return e;
                        }
                        a => {
                            self.falsch(s, format!("eine Zeile erwartet, {a:?}"));
                            break;
                        }
                    }
                }
                Schritt::Antworte(n, soll) => {
                    if self.gedrueckt {
                        self.naechster();
                        continue;
                    }
                    match s.gespraech.as_ref().map(|g| &g.anzeige) {
                        Some(Anzeige::Wahl(a)) if a.get(n as usize).is_some_and(|t| t == soll) => {
                            e.antwort = Some(n);
                            self.gedrueckt = true;
                            return e;
                        }
                        a => {
                            self.falsch(s, format!("die Antwort {n} „{soll}“ erwartet, {a:?}"));
                            break;
                        }
                    }
                }
                Schritt::Fahre { vor, seite, takte } => {
                    if s.modus != Modus::ImAuto {
                        self.falsch(s, String::from("nicht im Wagen"));
                        break;
                    }
                    if self.takte > takte {
                        self.naechster();
                        continue;
                    }
                    e.vor = vor;
                    e.seite = seite;
                    return e;
                }
                Schritt::Halte => {
                    if s.auto_tempo().abs() < 0.3 {
                        self.naechster();
                        continue;
                    }
                    if self.takte > 20 * 60 {
                        self.falsch(s, String::from("der Wagen hält nicht"));
                        break;
                    }
                    e.vor = if s.auto_tempo() > 0.0 { -1.0 } else { 1.0 };
                    e.bremse = true;
                    return e;
                }
                Schritt::Warte(n) => {
                    if self.takte > n {
                        self.naechster();
                        continue;
                    }
                    return e;
                }
                Schritt::Repariere(zeiger) => {
                    let Some(b) = s.werkbank.as_ref().filter(|b| b.an) else {
                        self.falsch(s, String::from("sitzt nicht an der Werkbank"));
                        break;
                    };
                    if b.lauf.is_some() && b.arbeit.as_ref().is_some_and(|a| a.fertig) {
                        self.naechster();
                        continue;
                    }
                    if self.takte > 4 * 60 * 60 {
                        self.falsch(s, format!("nicht repariert: {:?}", b.arbeit));
                        break;
                    }
                    e.bank = Handwerker { zeiger, erst_falsch: false }.eingabe(b);
                    return e;
                }
                Schritt::Aufstehen => {
                    if self.gedrueckt && s.werkbank.as_ref().is_none_or(|b| !b.an && b.blende <= 0.0) {
                        self.naechster();
                        continue;
                    }
                    e.bank.verlassen = !self.gedrueckt;
                    self.gedrueckt = true;
                    return e;
                }
                Schritt::Kundschaft(kommt) => {
                    let da = s.werkbank.as_ref().is_some_and(|b| if kommt { b.laden == Laden::Theke } else { matches!(b.laden, Laden::Wartet(_)) });
                    if da {
                        self.naechster();
                        continue;
                    }
                    if self.takte > 4 * 60 * 60 {
                        self.falsch(s, String::from("kein Kunde"));
                        break;
                    }
                    return e;
                }
                Schritt::Marke(m) => {
                    self.marken.push((m, s.takt));
                    self.naechster();
                    continue;
                }
            }
        }
        e
    }
}

/// the hands at the bench (see the module header)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handwerker {
    /// with the pointer alone (a click acts where it points), else with the keys
    pub zeiger: bool,
    /// a wrong spare part is tried first
    pub erst_falsch: bool,
}

impl Handwerker {
    /// what to work on next (None: the spare parts must be laid out first)
    pub fn naechstes(&self, b: &Werkbank) -> Option<Wahl> {
        let (a, g) = (b.arbeit.as_ref()?, b.geraet()?);
        if b.bereit() {
            return Some(Wahl::Aufzug);
        }
        let geht = |i: u8| matches!(b.anweisung_teil(i), Anweisung::Heraus(_) | Anweisung::Buersten(_));
        for f in &a.fehler {
            let x = &g.fehler[*f as usize];
            let t = &a.teile[x.teil as usize];
            if t.heil && t.schmutz == 0 {
                continue;
            }
            // what lies over it comes off first, from the outside in
            // (with what holds those: a bridge's screws)
            let mut ueber = g.teile[x.teil as usize].ueber;
            for _ in 0..4 {
                ueber = g.teile.iter().enumerate().filter(|(k, _)| ueber & (1 << k) != 0).fold(ueber, |m, (_, t)| m | t.ueber);
            }
            if let Some(i) = (0..a.teile.len() as u8).find(|i| ueber & (1 << i) != 0 && a.teile[*i as usize].wo == Wo::Drin && geht(*i)) {
                return Some(Wahl::Teil(i));
            }
            match x.art {
                Schaden::Schmutz => return Some(Wahl::Teil(x.teil)),
                _ if t.wo == Wo::Drin => return Some(Wahl::Teil(x.teil)),
                _ => {}
            }
            // (its place is not free yet: what belongs under it goes back first)
            if matches!(b.anweisung_teil(x.teil), Anweisung::Fehlt(_)) {
                continue;
            }
            let f = a.faecher?;
            return Some(match a.hand {
                Some(_) => Wahl::Teil(x.teil),
                None => {
                    let soll = if self.erst_falsch { 1 } else { 0 };
                    Wahl::Fach(f.lage.iter().position(|n| *n == soll).unwrap_or(0) as u8)
                }
            });
        }
        // everything back, from the inside out
        (0..a.teile.len() as u8).rev().find(|i| matches!(b.anweisung_teil(*i), Anweisung::Hinein(_))).map(Wahl::Teil)
    }

    pub fn eingabe(&self, b: &Werkbank) -> Bankeingabe {
        let mut e = Bankeingabe::default();
        if b.tut.is_some() || b.blende < 1.0 {
            return e;
        }
        let Some(w) = self.naechstes(b) else {
            e.schublade = true;
            return e;
        };
        if w == Wahl::Aufzug {
            e.aufziehen = true;
            return e;
        }
        // the tool it wants
        if let (Wahl::Teil(i), Some(a), Some(g)) = (w, &b.arbeit, b.geraet()) {
            let t = if a.teile[i as usize].wo == Wo::Drin && a.teile[i as usize].schmutz > 0 { PINSEL } else { g.teile[i as usize].werkzeug };
            if t != b.werkzeug {
                e.werkzeug = Some(t);
                return e;
            }
        }
        if self.zeiger {
            // (the pointer goes there and clicks; what it hits is the bench's to say)
            e.zeiger = b.zeiger_auf(w);
            e.tun = b.wahl == w;
        } else if b.wahl == w {
            e.tun = true;
        } else {
            e.weiter = 1;
        }
        e
    }
}

/// a point of the workshop's house (its frame) in the market
fn haus(o: &Orte, x: f64, y: f64, z: f64) -> Vec3 {
    o.werkstatt.welt(Vec3::new(x, y, z))
}

/// a point near a person: `d` metres from them towards `von` (on their ground)
fn vor_person(o: &Orte, name: &str, von: Vec3, d: f64) -> (Vec3, Vec3) {
    let p = o.leute.iter().find(|p| p.name == name).map_or(Vec3::ZERO, |p| p.ort.ort);
    let r = Vec3::new(von.x - p.x, 0.0, von.z - p.z);
    let l = sqrt(r.x * r.x + r.z * r.z).max(1e-9);
    (Vec3::new(p.x + r.x / l * d, p.y, p.z + r.z / l * d), p + Vec3::new(0.0, 1.45, 0.0))
}

/// the standard play (see the module header)
pub fn geschichte(o: &Orte) -> Vec<Schritt> {
    use Schritt::*;
    let mut v = Vec::new();
    let start = o.start.ort;
    // the coachman by the fountain gives his watch
    let (bei_lindner, lindner) = vor_person(o, "lindner", start, 1.3);
    v.push(Gehe { ziel: bei_lindner, laufen: false, nah: 0.25 });
    v.push(Schaue(lindner));
    v.push(Benutze("Mit Kutscher Lindner sprechen"));
    v.push(Weiter);
    v.push(Antworte(1, "Was ist es Ihnen wert?"));
    v.push(Weiter);
    v.push(Antworte(0, "Geben Sie her, ich repariere sie."));
    v.push(Weiter);
    v.push(Marke("auftrag"));
    // to the workshop: unlock and open its door, in through the corridor
    let vor_tuer = haus(o, 4.15, 0.0, 1.6);
    v.push(Gehe { ziel: vor_tuer, laufen: true, nah: 0.2 });
    v.push(Schaue(haus(o, 4.15, 1.4, 0.0)));
    v.push(Benutze("Werkstatt aufschließen"));
    v.push(Warte(70));
    v.push(Marke("tuer"));
    v.push(Gehe { ziel: haus(o, 4.15, 0.25, -0.5), laufen: false, nah: 0.2 });
    v.push(Gehe { ziel: haus(o, 4.15, 0.28, -2.3), laufen: false, nah: 0.2 });
    v.push(Marke("drinnen"));
    // the bench: open the watch
    let bank = haus(o, 6.2, 0.28, -3.95);
    let bank_blick = haus(o, 7.0, 1.35, -3.95);
    v.push(Gehe { ziel: bank, laufen: false, nah: 0.15 });
    v.push(Schaue(bank_blick));
    v.push(Benutze("Werkbank benutzen"));
    // the drawers: a mainspring
    v.push(Gehe { ziel: haus(o, 6.35, 0.28, -6.25), laufen: false, nah: 0.15 });
    v.push(Schaue(haus(o, 6.35, 1.1, -7.1)));
    v.push(Benutze("Schubladen durchsuchen"));
    // the bench again: fit it
    v.push(Gehe { ziel: bank, laufen: false, nah: 0.15 });
    v.push(Schaue(bank_blick));
    v.push(Benutze("Werkbank benutzen"));
    v.push(Marke("repariert"));
    // the ledger on the desk
    v.push(Gehe { ziel: haus(o, 1.75, 0.28, -3.1), laufen: false, nah: 0.15 });
    v.push(Schaue(haus(o, 1.0, 1.06, -4.0)));
    v.push(Benutze("Kassenbuch lesen"));
    // out again and back to the coachman: the watch for 3,50 Mark
    v.push(Gehe { ziel: haus(o, 4.15, 0.28, -2.3), laufen: false, nah: 0.2 });
    v.push(Gehe { ziel: haus(o, 4.15, 0.25, -0.5), laufen: false, nah: 0.2 });
    v.push(Gehe { ziel: vor_tuer, laufen: false, nah: 0.25 });
    let (bei_lindner2, _) = vor_person(o, "lindner", vor_tuer, 1.3);
    v.push(Gehe { ziel: bei_lindner2, laufen: true, nah: 0.25 });
    v.push(Schaue(lindner));
    v.push(Benutze("Mit Kutscher Lindner sprechen"));
    v.push(Weiter);
    v.push(Antworte(0, "Hier ist Ihre Uhr. Sie geht wieder."));
    v.push(Weiter);
    v.push(Marke("bezahlt"));
    // the creditor
    let (bei_hagedorn, hagedorn) = vor_person(o, "hagedorn", bei_lindner2, 1.4);
    v.push(Gehe { ziel: bei_hagedorn, laufen: false, nah: 0.25 });
    v.push(Schaue(hagedorn));
    v.push(Benutze("Mit Herrn Hagedorn sprechen"));
    v.push(Weiter);
    v.push(Weiter);
    v.push(Antworte(0, "Wie soll ich das je bezahlen?"));
    v.push(Weiter);
    v.push(Weiter);
    v.push(Antworte(2, "Ich muss weiter."));
    v.push(Marke("schulden"));
    // the car in the lane beside the corner house, its bonnet to the market: along the walk to the lane's mouth in front
    // of it, into the lane on the driver's side (right of the car, its +X turned by the yaw), in, out onto the square,
    // back, out
    let a = o.auto;
    let (s, c) = physics::math::sincos(a.gier);
    let rechts = Vec3::new(c, 0.0, -s);
    let vorn = Vec3::new(-s, 0.0, -c);
    let vor_gasse = a.ort + rechts * 1.3 + vorn * 5.5;
    let an_auto = a.ort + rechts * 1.3 - vorn * 1.0;
    v.push(Gehe { ziel: vor_gasse, laufen: false, nah: 0.3 });
    v.push(Gehe { ziel: an_auto, laufen: false, nah: 0.25 });
    v.push(Schaue(a.ort + Vec3::new(0.0, 0.9, 0.0)));
    v.push(Benutze("Einsteigen"));
    v.push(Marke("auto"));
    // (out of the lane straight onto the square, then a gentle curve to the right into the open square; a little back)
    v.push(Fahre { vor: 1.0, seite: 0.0, takte: 240 });
    v.push(Fahre { vor: 0.5, seite: 0.4, takte: 120 });
    v.push(Halte);
    v.push(Fahre { vor: -1.0, seite: 0.0, takte: 60 });
    v.push(Halte);
    v.push(Warte(30));
    v.push(Marke("gefahren"));
    v.push(Benutze("Aussteigen"));
    v.push(Warte(30));
    v.push(Marke("ende"));
    v
}

/// (wave 5) a play of the bench: the coachman's watch mended by hand with the keys, brought back and paid; the first customer's
/// letter and mantel clock, mended with the pointer, fetched and paid
pub fn werkstatt(o: &Orte) -> Vec<Schritt> {
    use Schritt::*;
    let mut v = Vec::new();
    let start = o.start.ort;
    let (bei, lindner) = vor_person(o, "lindner", start, 1.3);
    v.push(Gehe { ziel: bei, laufen: true, nah: 0.25 });
    v.push(Schaue(lindner));
    v.push(Benutze("Mit Kutscher Lindner sprechen"));
    v.push(Weiter);
    v.push(Antworte(0, "Geben Sie her, ich repariere sie."));
    v.push(Weiter);
    v.push(Marke("auftrag"));
    let vor_tuer = haus(o, 4.15, 0.0, 1.6);
    let flur = haus(o, 4.15, 0.25, -0.5);
    let innen = haus(o, 4.15, 0.28, -2.3);
    let bank = haus(o, 6.2, 0.28, -3.95);
    let bank_blick = haus(o, 7.0, 1.35, -3.95);
    v.push(Gehe { ziel: vor_tuer, laufen: true, nah: 0.2 });
    v.push(Schaue(haus(o, 4.15, 1.4, 0.0)));
    v.push(Benutze("Werkstatt aufschließen"));
    v.push(Warte(70));
    v.push(Gehe { ziel: flur, laufen: false, nah: 0.2 });
    v.push(Gehe { ziel: innen, laufen: false, nah: 0.2 });
    v.push(Gehe { ziel: bank, laufen: false, nah: 0.15 });
    v.push(Schaue(bank_blick));
    v.push(Benutze("Werkbank benutzen"));
    v.push(Repariere(false));
    v.push(Warte(120));
    v.push(Marke("repariert"));
    v.push(Aufstehen);
    v.push(Gehe { ziel: innen, laufen: false, nah: 0.2 });
    v.push(Gehe { ziel: flur, laufen: false, nah: 0.2 });
    v.push(Gehe { ziel: vor_tuer, laufen: false, nah: 0.25 });
    let (bei2, _) = vor_person(o, "lindner", vor_tuer, 1.3);
    v.push(Gehe { ziel: bei2, laufen: true, nah: 0.25 });
    v.push(Schaue(lindner));
    v.push(Benutze("Mit Kutscher Lindner sprechen"));
    v.push(Weiter);
    v.push(Antworte(0, "Hier ist Ihre Uhr. Sie geht wieder."));
    v.push(Weiter);
    v.push(Marke("bezahlt"));
    v.push(Gehe { ziel: vor_tuer, laufen: true, nah: 0.2 });
    v.push(Gehe { ziel: flur, laufen: false, nah: 0.2 });
    v.push(Gehe { ziel: innen, laufen: false, nah: 0.2 });
    // the letter on the counter's free end, read from the side of the room
    v.push(Gehe { ziel: haus(o, 2.45, 0.28, -3.6), laufen: false, nah: 0.15 });
    v.push(Schaue(haus(o, 2.1, 1.4, -2.48)));
    v.push(Kundschaft(true));
    v.push(Warte(4));
    v.push(Marke("brief"));
    v.push(Benutze("Den Zettel lesen"));
    v.push(Weiter);
    v.push(Weiter);
    v.push(Antworte(0, "Den Auftrag annehmen."));
    v.push(Gehe { ziel: innen, laufen: false, nah: 0.3 });
    v.push(Gehe { ziel: bank, laufen: false, nah: 0.15 });
    v.push(Schaue(bank_blick));
    v.push(Benutze("Werkbank benutzen"));
    v.push(Repariere(true));
    v.push(Warte(330));
    v.push(Aufstehen);
    v.push(Warte(4));
    v.push(Marke("regal"));
    v.push(Kundschaft(false));
    v.push(Marke("geholt"));
    v.push(Warte(60));
    v.push(Marke("ende"));
    v
}

/// a play run to its end on a game -> its checksum (every second and at the end) and the player with its failure;
/// `marke` sees the game at each mark of the play, before the tick that follows it
pub fn spielen(s: &mut Spiel, schritte: Vec<Schritt>, max_takte: u64, mut marke: impl FnMut(&'static str, &Spiel)) -> (Summe, Spieler) {
    let mut p = Spieler::neu(schritte);
    let mut sum = Summe::default();
    let mut gesehen = 0usize;
    while !p.fertig() && s.takt < max_takte {
        let e = p.eingabe(s);
        while gesehen < p.marken.len() {
            marke(p.marken[gesehen].0, s);
            gesehen += 1;
        }
        if p.fertig() {
            break;
        }
        s.tick(&e);
        if s.takt % 60 == 0 {
            sum.spiel(s);
        }
    }
    if !p.fertig() && p.fehler.is_none() {
        p.fehler = Some(format!("nach {max_takte} Takten nicht fertig (Schritt {})", p.i));
    }
    sum.spiel(s);
    (sum, p)
}

/// a yaw towards a point
pub fn gier_zu(von: Vec3, nach: Vec3) -> f64 {
    atan2(-(nach.x - von.x), -(nach.z - von.z))
}

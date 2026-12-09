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

use crate::orte::Orte;
use crate::spiel::{schulter, Anzeige, Eingabe, Modus, Spiel};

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
                    // the camera's ray goes through its target over the shoulder: aim from there (twice: the shoulder turns
                    // with the yaw)
                    let mut gier = s.kamera.yaw;
                    let mut nick = s.kamera.pitch;
                    for _ in 0..3 {
                        let von = schulter(s.ort(), gier);
                        let d = ziel - von;
                        let h = sqrt(d.x * d.x + d.z * d.z);
                        gier = atan2(-d.x, -d.z);
                        nick = atan2(d.y, h);
                    }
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

// bahn -- (wave 5) the tram: line 1 from the station over the market to the castle, its one car (the plan has one track and no
// passing place), its eight stops, the driver
//
//   Linie        the rails (content/fahrzeuge/linie.jfs, made from the plan by tools/netz.py): the way, the height, the speeds
//                allowed, the stops
//   Masse        the car's measures (bahn_masse.jfs, the model's too) and its collision: floors, steps, walls, benches, dashes
//                and gates as one mesh, for each state of the gates and place of the driver (a second body beside the figure that
//                moves with the car would push it: lib/physics carries a figure by the one it stands on)
//   Fuehrung     what a hand at the controls does: the controller's notch, the brake, the gates, the foot bell, the change of
//                ends.  Whoever drives (Fahrer::Fahrplan: the timetable's driver below; Fahrer::Spieler: part 2 of the wave) sets
//                it, the car obeys by its physics alone
//   Bahn         the car on the line.  Both axles lie on the rails; the body is a kinematic body of the Simulation within VOLL of the
//                focus, so it carries the figure that stands on it and stops a car; farther away only its place moves
//
// (the terrain wave) The line climbs up to 5.8 % with the ground (gelaende.rs): the car lies on it with all four wheels, a slope pulls
// it back or on with g, the driver gives more notches uphill and brakes against the slope downhill.  A car that stands is held by its
// brake until a notch is given: it never rolls away.
//
// The timetable's driver: he drives as fast as the line allows, brakes in time for a slower piece, a stop and whatever stands on the
// rails (Umfeld::hindernisse; as hard as the car can when it is late), rings for it, stands at a stop for HALT with the gates of the
// right side open, closes them when nobody is in them, rings twice and goes.  At an end of the line he walks through the car to the
// other platform, the trolley pole is swung round, and the car goes back.
//
// The car's frame (bahn_masse.jfs): +z to the castle, +x to the left of that, y = 0 at the rails' top.  Its place in the world is
// lage(s).  Directions along the line: +1 to the castle, -1 to the station.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::save::{Reader, SaveError, Writer};
use game::story::Story;
use physics::math::{clamp, sincos, sqrt};
use physics::{BodyId, Iso, Quat, RigidBody, Shape, TriMesh, Vec3};

use crate::ablauf::Summe;
use crate::daten::Daten;
use crate::gelaende::Gelaende;
use crate::leben::{Hand, Teil};
use crate::orte::Orte;
use crate::spiel::{DT, TAKTE};
use crate::umfeld::{Absicht, Art, DauerArt, Dauerlaut, Hindernis, Laut, LautArt, Umfeld, VOLL, winkt};
use crate::weg::Weg;
use crate::welt::EBENE_AUTO;

/// the data files as built in
pub const LINIE_JFS: &str = include_str!("../../content/fahrzeuge/linie.jfs");
pub const MASSE_JFS: &str = include_str!("../../content/fahrzeuge/bahn_masse.jfs");

/// a stop: its name, the car's middle along the line, the side of the line its sign stands on (1: left on the way to the castle)
#[derive(Clone, Debug, PartialEq)]
pub struct Halt {
    pub name: String,
    pub s: f64,
    pub seite: f64,
}

/// the line
#[derive(Clone, Debug, PartialEq)]
pub struct Linie {
    pub weg: Weg,
    /// [length, height of the rails' top over the flat plan]
    pub hoehe: Vec<[f64; 2]>,
    /// the ground under it
    pub gelaende: Arc<Gelaende>,
    /// [from, speed allowed]
    pub tempo: Vec<[f64; 2]>,
    pub halte: Vec<Halt>,
}

impl Linie {
    pub fn eingebaut(gelaende: &Arc<Gelaende>) -> Result<Linie, String> {
        Linie::lesen(LINIE_JFS, gelaende)
    }

    pub fn lesen(src: &str, gelaende: &Arc<Gelaende>) -> Result<Linie, String> {
        let d = Daten::lesen(src).map_err(|e| format!("linie.jfs: {e}"))?;
        let paare = |n: &str| -> Result<Vec<[f64; 2]>, String> {
            let l = d.get(n).and_then(|v| v.liste()).ok_or_else(|| format!("linie.jfs: {n} fehlt"))?;
            l.iter().map(|v| v.zahlen::<2>().ok_or_else(|| format!("linie.jfs: {n}: [a, b] erwartet"))).collect()
        };
        let weg = Weg::neu(paare("punkte")?).ok_or("linie.jfs: punkte: keine Linie")?;
        let mut halte = Vec::new();
        for h in d.get("halte").and_then(|v| v.liste()).ok_or("linie.jfs: halte fehlt")? {
            let z = |n: &str| h.get(n).and_then(|v| v.zahl()).ok_or_else(|| format!("linie.jfs: halte: {n} fehlt"));
            halte.push(Halt { name: String::from(h.get("name").and_then(|v| v.text()).ok_or("linie.jfs: halte: name fehlt")?), s: z("s")?, seite: z("seite")? });
        }
        let (hoehe, tempo) = (paare("hoehe")?, paare("tempo")?);
        if halte.len() < 2 || hoehe.is_empty() || tempo.is_empty() || halte.windows(2).any(|w| w[0].s >= w[1].s) {
            return Err(String::from("linie.jfs: zwei Haltestellen in ihrer Folge, Höhen und Geschwindigkeiten erwartet"));
        }
        Ok(Linie { weg, hoehe, tempo, halte, gelaende: gelaende.clone() })
    }

    /// the height of the rails' top at a length
    pub fn hoch(&self, s: f64) -> f64 {
        let (p, _) = self.weg.bei(s);
        self.gelaende.hoehe(p[0], p[1]) + self.flach(s)
    }

    /// how the rails rise there to the castle (metres a metre), between two axles
    pub fn steigung(&self, s: f64, radstand: f64) -> f64 {
        let ([x, z], gier) = self.weg.achsen(s, radstand);
        let (si, co) = sincos(gier);
        let h = |v: f64| self.gelaende.hoehe(x - si * v, z - co * v);
        (h(0.5 * radstand) - h(-0.5 * radstand)) / radstand
    }

    /// the height of the rails' top over the flat plan
    pub fn flach(&self, s: f64) -> f64 {
        let h = &self.hoehe;
        for w in h.windows(2) {
            if s < w[1][0] {
                return w[0][1] + (w[1][1] - w[0][1]) * clamp((s - w[0][0]) / (w[1][0] - w[0][0]), 0.0, 1.0);
            }
        }
        h[h.len() - 1][1]
    }

    /// the speed allowed at a length
    pub fn erlaubt(&self, s: f64) -> f64 {
        self.tempo.iter().rev().find(|t| t[0] <= s).unwrap_or(&self.tempo[0])[1]
    }
}

/// the car's measures (see bahn_masse.jfs)
#[derive(Clone, Debug, PartialEq)]
pub struct Masse {
    pub radstand: f64,
    pub rad: f64,
    pub halb: f64,
    pub kasten: f64,
    pub ende: f64,
    pub puffer: f64,
    pub stufe: f64,
    pub perron: f64,
    pub boden: f64,
    pub rand: f64,
    pub einstieg: [f64; 2],
    pub bruestung: f64,
    pub gitter: f64,
    pub bank: [f64; 3],
    pub tuer: [f64; 2],
    pub wand: f64,
    pub decke: f64,
    pub dach: f64,
    /// where the driver stands on the platform towards the castle [x, z]
    pub fahrer: [f64; 2],
    pub schalter: [f64; 5],
    pub bremse: [f64; 5],
    /// the trolley pole's foot over the rails, its length; the wire over the rails
    pub stange: [f64; 2],
    pub draht: f64,
}

/// a box [x0, y0, z0, x1, y1, z1] of the car's frame
type Kiste = [f64; 6];

/// which gates are open, seen on the way to the castle
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offen {
    Keine,
    Links,
    Rechts,
}

impl Masse {
    pub fn eingebaut() -> Result<Masse, String> {
        let d = Daten::lesen(MASSE_JFS).map_err(|e| format!("bahn_masse.jfs: {e}"))?;
        let z = |n: &str| d.get(n).and_then(|v| v.zahl()).ok_or_else(|| format!("bahn_masse.jfs: {n} fehlt"));
        fn l<const N: usize>(d: &Daten, n: &str) -> Result<[f64; N], String> {
            d.get(n).and_then(|v| v.zahlen::<N>()).ok_or_else(|| format!("bahn_masse.jfs: {n} fehlt"))
        }
        Ok(Masse {
            radstand: z("radstand")?,
            rad: z("rad")?,
            halb: z("halb")?,
            kasten: z("kasten")?,
            ende: z("ende")?,
            puffer: z("puffer")?,
            stufe: z("stufe")?,
            perron: z("perron")?,
            boden: z("boden")?,
            rand: z("rand")?,
            einstieg: l(&d, "einstieg")?,
            bruestung: z("bruestung")?,
            gitter: z("gitter")?,
            bank: l(&d, "bank")?,
            tuer: l(&d, "tuer")?,
            wand: z("wand")?,
            decke: z("decke")?,
            dach: z("dach")?,
            fahrer: l(&d, "fahrer")?,
            schalter: l(&d, "schalter")?,
            bremse: l(&d, "bremse")?,
            stange: l(&d, "stange")?,
            draht: z("draht")?,
        })
    }

    /// the boxes one collides with: `offen` the gates, `fahrer` the platform he stands on (1: towards the castle, -1: the station, 0:
    /// he walks through the car)
    pub fn kisten(&self, offen: Offen, fahrer: i8) -> Vec<Kiste> {
        let mut v: Vec<Kiste> = Vec::new();
        let (h, k, e, w) = (self.halb, self.kasten, self.ende, self.wand);
        let (e0, e1) = (self.einstieg[0], self.einstieg[1]);
        // the saloon: its floor (down to the frame, nobody walks under it), the walls with their windows, the ceiling, the benches
        v.push([-h, 0.16, -k, h, self.boden, k]);
        for s in [-1.0, 1.0] {
            let (a, b) = if s > 0.0 { (h - w, h) } else { (-h, w - h) };
            v.push([a, self.boden, -k, b, self.decke, k]);
            let (a, b) = if s > 0.0 { (self.bank[0], h - w) } else { (w - h, -self.bank[0]) };
            v.push([a, self.boden, -self.bank[2], b, self.bank[1], self.bank[2]]);
        }
        v.push([-h, self.decke, -e, h, self.dach, e]);
        for zs in [-1.0, 1.0] {
            // (a box of the end towards the castle, the other end turned by 180 degrees)
            let mut q = |x0: f64, y0: f64, z0: f64, x1: f64, y1: f64, z1: f64| v.push(if zs > 0.0 { [x0, y0, z0, x1, y1, z1] } else { [-x1, y0, -z1, -x0, y1, -z0] });
            // the end wall beside and over its door
            let (tb, to) = (self.tuer[0], self.tuer[1]);
            q(tb, self.boden, k - w, h, self.decke, k);
            q(-h, self.boden, k - w, -tb, self.decke, k);
            q(-tb, to, k - w, tb, self.decke, k);
            // the platform: its floor, between the steps and wide in front of them; the steps
            q(-self.rand, 0.16, k, self.rand, self.perron, e);
            for s in [-1.0, 1.0] {
                let quer = |a: f64, b: f64| if s > 0.0 { (a, b) } else { (-b, -a) };
                let (a, b) = quer(self.rand, h - 0.05);
                q(a, 0.16, e1, b, self.perron, e - 0.35);
                let (a, b) = quer(self.rand, h);
                q(a, 0.10, e0, b, self.stufe, e1);
                // between the saloon and the entrance: the post of the corner
                q(a, 0.16, k, b, self.decke, e0);
                // the dash: along the side, the rounded corner as two boxes
                let (a, b) = quer(h - 0.10, h);
                q(a, self.perron, e1, b, self.bruestung, e - 0.55);
                let (a, b) = quer(h - 0.28, h - 0.03);
                q(a, self.perron, e - 0.60, b, self.bruestung, e - 0.28);
                let (a, b) = quer(0.45, h - 0.22);
                q(a, self.perron, e - 0.30, b, self.bruestung, e - 0.08);
                // the gate, when it is shut: over the platform's edge
                let links = (s > 0.0) == (zs > 0.0);
                if !(offen == Offen::Links && links || offen == Offen::Rechts && !links) {
                    let (a, b) = quer(self.rand - 0.04, self.rand);
                    q(a, self.perron, e0, b, self.gitter, e1);
                }
            }
            q(-0.5, self.perron, e - 0.10, 0.5, self.bruestung, e);
            // the bumper
            q(-0.7, 0.2, e, 0.7, self.perron, self.puffer);
            // the controller and the brake's column
            let c = &self.schalter;
            q(c[0], self.perron, c[1], c[2], c[4], c[3]);
            let c = &self.bremse;
            q(c[0], self.perron, c[1], c[2], c[4], c[3]);
        }
        if fahrer != 0 {
            let s = if fahrer > 0 { 1.0 } else { -1.0 };
            let (x, z) = (self.fahrer[0] * s, self.fahrer[1] * s);
            v.push([x - 0.22, self.perron, z - 0.17, x + 0.22, self.perron + 1.75, z + 0.17]);
        }
        v
    }

    /// the mesh of those boxes
    fn netz(&self, offen: Offen, fahrer: i8) -> Option<Shape> {
        let (mut pos, mut idx): (Vec<[f32; 3]>, Vec<u32>) = (Vec::new(), Vec::new());
        for k in self.kisten(offen, fahrer) {
            let b = pos.len() as u32;
            for i in 0..8 {
                pos.push([if i & 1 == 0 { k[0] } else { k[3] } as f32, if i & 2 == 0 { k[1] } else { k[4] } as f32, if i & 4 == 0 { k[2] } else { k[5] } as f32]);
            }
            // (every face counterclockwise from outside)
            for f in [[0u32, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]] {
                idx.extend_from_slice(&[b + f[0], b + f[1], b + f[2], b + f[0], b + f[2], b + f[3]]);
            }
        }
        TriMesh::new(&pos, &idx).ok().map(Shape::mesh)
    }
}

// ---- the car as a machine: a light two-axle motor car of about 9 t
/// the controller's highest notch
pub const STUFEN: u8 = 6;
/// the hardest it brakes, with sand under the wheels (m/s2)
pub const BREMSE_MAX: f64 = 1.9;
/// the brake the driver likes (m/s2)
const BREMSE_SANFT: f64 = 0.75;
/// its speed changes by at most so much a second per second (m/s3): the notches are taken one after the other
const RUCK: f64 = 1.6;
/// rolling on the rails (m/s2), and the air (per m/s squared)
const ROLLEN: f64 = 0.035;
const LUFT: f64 = 0.0011;
/// what a slope pulls with (m/s2 for a rise of a metre a metre)
const G: f64 = 9.81;
/// half the rails' gauge
const SPUR: f64 = 0.5;

/// the pull of a notch at a speed (m/s2): the series motors pull hardest from rest and fade as they turn faster
pub fn zug(stufe: u8, v: f64) -> f64 {
    if stufe == 0 {
        return 0.0;
    }
    let k = stufe.min(STUFEN) as f64 / STUFEN as f64;
    // (full notch: 0.85 m/s2 up to 3 m/s, then the power's 2.6 W per kg)
    let voll = if v < 3.0 { 0.85 } else { 2.55 / v };
    voll * k
}

/// the notch that pulls on a slope as `stufe` does on the level (`hang`: what the slope takes, Bahn::hang); 0: it rolls by itself
fn am_hang(stufe: u8, v: f64, hang: f64) -> u8 {
    let soll = zug(stufe, v) + hang;
    if soll <= 0.0 {
        // (a notch lets go of the brake)
        return u8::from(v < 0.3);
    }
    (1..STUFEN).find(|&n| zug(n, v) >= soll - 0.1).unwrap_or(STUFEN)
}

/// the notch that pulls no more than that (0: none does)
fn hoechstens(soll: f64, v: f64) -> u8 {
    (1..=STUFEN).rev().find(|&n| zug(n, v) <= soll).unwrap_or(0)
}

/// what a hand at the controls does (the notch 0 .. STUFEN, the brake 0 .. 1, the gates, the bell, the driver to the other end)
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fuehrung {
    pub stufe: u8,
    pub bremse: f64,
    /// the gates of the right side (seen from the driver) open; they obey only while the car stands, and do not shut on a person
    pub tueren: bool,
    /// the foot bell, once per press
    pub klingel: bool,
    /// the driver walks to the other platform (only while the car stands with its gates shut)
    pub wechsel: bool,
}

/// whose hand is on the controller
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fahrer {
    /// the timetable's driver
    Fahrplan,
    /// the player (part 2 of the wave); the timetable's driver stands back
    Spieler,
}

/// what the timetable's driver is at
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// under way to the stop `ziel`
    Fahrt,
    /// at the stop `ziel` for so many ticks
    Halt(u32),
    /// the gates are shut, he rings and goes after so many ticks
    Abfahrt(u32),
}

/// a car at a stop on the way, at an end of the line before and after the change of ends (ticks)
pub const HALT: u32 = 9 * TAKTE;
pub const HALT_ENDE: u32 = 7 * TAKTE;
/// he rings so long before he goes (ticks)
const ABFAHRT: u32 = 70;
/// the gates fold in this time, the driver walks through the car in this time (ticks)
pub const GITTER_TAKTE: u32 = 54;
pub const WECHSEL_TAKTE: u32 = 9 * TAKTE;
/// the player's car brakes by itself when it would need more than this to stand before something (m/s2)
const SCHUTZ: f64 = 1.25;
/// the car keeps so far from what stands on the rails (m)
const ABSTAND: f64 = 1.6;
/// beside the car's side something is in its way within this distance (m)
const SEITLICH: f64 = 0.22;
/// the car's number in its obstacle and its sounds
const NR: u32 = 0;

/// the tram (see the module header)
#[derive(Clone, Debug)]
pub struct Bahn {
    pub linie: Arc<Linie>,
    pub masse: Arc<Masse>,
    formen: Arc<[Option<Shape>; 9]>,
    /// the car's middle along the line, its speed along its direction (never backwards), the change of it
    pub s: f64,
    pub v: f64,
    pub a: f64,
    /// +1 to the castle, -1 to the station
    pub richtung: i8,
    /// s at the start of the last tick: with it the motion the figure was carried by (a save gives it back)
    pub s_vor: f64,
    pub phase: Phase,
    /// the stop it goes to or stands at
    pub ziel: usize,
    /// the gates: shut 0 .. 1 open, [left, right] seen towards the castle
    pub gitter: [f64; 2],
    /// the driver's way through the car: 1 on the platform towards the castle, -1 on the other
    pub platz: f64,
    /// the pole's turn about its foot: 0 trailing towards the station (the car goes to the castle), 1 towards the castle
    pub stange: f64,
    pub fahrer: Fahrer,
    pub fuehrung: Fuehrung,
    /// ticks until he may ring again; ticks he has waited for something on the rails
    klingel_pause: u32,
    pub gewartet: u32,
    /// the way the car has run in all (m), for its wheels
    pub weg: f64,
    koerper: Option<(BodyId, usize)>,
}

/// where the car stands in a new game: before the stop "Markt", on its way to the castle, so that it comes soon
const ANFANG: f64 = 262.0;

impl Bahn {
    /// the car's placement for a place along the line: its frame (+z to the castle) in the world
    pub fn lage(&self, s: f64) -> Iso {
        let (p, gier) = self.linie.weg.achsen(s, self.masse.radstand);
        let l = self.linie.gelaende.aufgesetzt(p, gier, [0.5 * self.masse.radstand, 0.5 * self.masse.radstand, SPUR], self.linie.flach(s));
        Iso::new(l.pos, l.rot.mul(Quat::from_axis_angle(Vec3::Y, core::f64::consts::PI)))
    }

    /// what the slope takes from the car where it stands, in its direction (m/s2; downhill it is negative: it pushes)
    pub fn hang(&self) -> f64 {
        G * self.linie.steigung(self.s, self.masse.radstand) * self.richtung as f64
    }

    /// the yaw of the car's end towards the castle
    pub fn gier(&self, s: f64) -> f64 {
        self.linie.weg.achsen(s, self.masse.radstand).1
    }

    /// is a point (a person's feet) on the car: its platforms, its saloon, its steps
    pub fn an_bord(&self, p: Vec3) -> bool {
        self.bord(&self.lage(self.s_vor), p)
    }

    fn bord(&self, lage: &Iso, p: Vec3) -> bool {
        let q = lage.inverse_transform_point(p);
        let m = &self.masse;
        q.x.abs() < m.halb + 0.05 && q.z.abs() < m.ende && q.y > m.stufe - 0.1 && q.y < m.decke
    }

    /// the stop's place for this direction of travel
    fn halt_s(&self, k: usize) -> f64 {
        self.linie.halte[k].s
    }

    /// the side of the gates the driver opens: the right one as he goes
    fn rechts(&self) -> usize {
        if self.richtung > 0 { 1 } else { 0 }
    }

    /// the state of the collision the car has now
    fn form(&self) -> usize {
        let offen = if self.gitter[0] > 0.0 { 1 } else if self.gitter[1] > 0.0 { 2 } else { 0 };
        // (the player at the controls is no block: he has the figure's body)
        let fahrer = if self.fahrer == Fahrer::Spieler { 0 } else if self.platz >= 1.0 { 1 } else if self.platz <= -1.0 { 2 } else { 0 };
        offen * 3 + fahrer
    }

    /// is a person in the way of the gates of a side (in them, on the step before them)
    fn im_einstieg(&self, seite: usize, lage: &Iso, hs: &[Hindernis]) -> bool {
        let m = &self.masse;
        hs.iter().any(|h| {
            if !matches!(h.art, Art::Figur | Art::Passant) {
                return false;
            }
            let q = lage.inverse_transform_point(h.ort);
            let x = if seite == 0 { q.x } else { -q.x };
            x > m.rand - 0.33 && x < m.halb + 0.30 && q.z.abs() > m.einstieg[0] - 0.30 && q.z.abs() < m.einstieg[1] + 0.30 && q.y < m.decke && q.y > -0.6
        })
    }

    /// is a person where the driver wants to stand on the other platform, or on his way there
    fn im_weg_des_fahrers(&self, nach: f64, lage: &Iso, hs: &[Hindernis]) -> bool {
        let m = &self.masse;
        hs.iter().any(|h| {
            // (the player's figure when he drives himself: it is the one who walks)
            if !matches!(h.art, Art::Figur | Art::Passant) || self.fahrer == Fahrer::Spieler && h.art == Art::Figur && h.nr == 0 {
                return false;
            }
            let q = lage.inverse_transform_point(h.ort);
            q.y > m.stufe && (q.x - m.fahrer[0] * nach).abs() < 0.62 && (q.z - m.fahrer[1] * nach).abs() < 0.62
        })
    }

    /// is a point of the ground where the car drives over or past it
    pub fn auf_der_fahrt(&self, p: Vec3) -> bool {
        self.linie.weg.naechster([p.x, p.z]).abstand < self.masse.halb + 0.65
    }

    /// what stands on the rails ahead: how far the car may go until it, and whether something comes near them -> (gap, close)
    fn voraus(&self, u: &Umfeld<'_>) -> (f64, bool) {
        let hs = u.hindernisse;
        let l = &self.linie;
        let m = &self.masse;
        let r = self.richtung as f64;
        let (mut frei, mut nah) = (f64::INFINITY, false);
        let (hier, _) = l.weg.bei(self.s);
        for h in hs {
            if h.art == Art::Bahn {
                continue;
            }
            let (dx, dz) = (h.ort.x - hier[0], h.ort.z - hier[1]);
            let reich = m.puffer + 62.0 + h.halb[1];
            if dx * dx + dz * dz > reich * reich || l.gelaende.ueber(h.ort) > l.flach(self.s) + m.stufe - 0.05 {
                continue;
            }
            // (now, and where it will be in a second: a person who walks towards the rails)
            for (t, jetzt) in [(0.0, true), (1.0, false)] {
                let q = [h.ort.x + h.tempo.x * t, h.ort.z + h.tempo.z * t];
                let (a, b) = if r > 0.0 { (self.s, self.s + 66.0) } else { (self.s - 66.0, self.s) };
                let n = l.weg.naechster_in(q, a.max(0.0), b.min(l.weg.laenge()));
                let (_, d) = l.weg.bei(n.s);
                // its half sizes along and across the rails there
                let (sg, cg) = sincos(h.gier);
                let laengs = (-sg * d[0] - cg * d[1]).abs();
                let quer = (cg * d[0] - sg * d[1]).abs();
                let (hl, hq) = (laengs * h.halb[1] + quer * h.halb[0], quer * h.halb[1] + laengs * h.halb[0]);
                if n.abstand - hq > m.halb + SEITLICH {
                    continue;
                }
                let weit = (n.s - self.s) * r;
                // (beside or behind the car's front it does not stop it; but what the front has reached, pushed ahead by a car that
                // came too late to stand, still does)
                let davor = if n.abstand - hq < m.halb - 0.03 { 0.0 } else { m.puffer - 0.05 };
                if weit + hl < davor || weit < 0.0 {
                    continue;
                }
                let luecke = (weit - hl - m.puffer).max(0.0);
                if jetzt {
                    frei = frei.min(luecke);
                }
                nah |= luecke < 4.0 + 3.0 * self.v;
            }
        }
        // a vehicle that is on the rails already: it leaves it the ground it still has to drive over (one that crosses them aslant
        // would else find the car's front in its way, and both would stand)
        for a in u.absichten {
            if a.art != Art::Verkehr || !a.nahe(Vec3::new(hier[0], 0.0, hier[1]), m.puffer + 40.0) {
                continue;
            }
            let (von, bis) = if r > 0.0 { (self.s, self.s + 44.0) } else { (self.s - 44.0, self.s) };
            let auf = |p: &[f64; 3]| {
                let n = l.weg.naechster_in([p[0], p[1]], von.max(0.0), bis.min(l.weg.laenge()));
                let weit = (n.s - self.s) * r;
                (n.abstand < m.halb + a.halb + SEITLICH && weit > m.puffer).then_some(weit)
            };
            if a.punkte[..Absicht::KOERPER + 1].iter().any(|p| auf(p).is_some()) {
                for weit in a.punkte[..a.n].iter().filter_map(auf) {
                    frei = frei.min((weit - a.halb - m.puffer).max(0.0));
                }
            }
        }
        (frei, nah)
    }

    /// (for the tests' reports) what the car waits for, as far as it can be told from outside a tick
    pub fn steht_weil(&self, hindernisse: &[Hindernis], absichten: &[Absicht]) -> String {
        let mut aus = format!("Bahn bei {:.1} m, {:.1} m/s, {:?} zu {}, steht {}", self.s, self.v, self.phase, self.linie.halte[self.ziel].name, self.gewartet);
        for h in hindernisse {
            let u = Umfeld { takt: 0, fokus: Vec3::ZERO, figur: None, hindernisse: core::slice::from_ref(h), absichten: &[] };
            let (frei, _) = self.voraus(&u);
            if frei < 4.0 {
                aus += &format!("; {frei:.1} m vor {:?} {} bei ({:.1}, {:.1}) mit {:.1} m/s", h.art, h.nr, h.ort.x, h.ort.z, h.tempo.length());
            }
        }
        // (at a stop: its gates, the driver's way, who stands in either)
        let lage = self.lage(self.s);
        if self.gitter != [0.0; 2] || self.platz.abs() < 1.0 {
            aus += &format!("; Gitter {:?}, der Fahrer bei {:.2}", self.gitter, self.platz);
            for h in hindernisse {
                let hs = core::slice::from_ref(h);
                if self.im_einstieg(0, &lage, hs) || self.im_einstieg(1, &lage, hs) || self.im_weg_des_fahrers(-self.richtung as f64, &lage, hs) {
                    let q = lage.inverse_transform_point(h.ort);
                    aus += &format!(", im Weg {:?} {} bei ({:.2}, {:.2}, {:.2})", h.art, h.nr, q.x, q.y, q.z);
                }
            }
        }
        let u = Umfeld { takt: 0, fokus: Vec3::ZERO, figur: None, hindernisse: &[], absichten };
        aus + &format!("; den Wagen auf den Schienen lässt sie {:.1} m", self.voraus(&u).0)
    }

    /// the timetable's driver: what he does with the controls in this tick
    fn fahrplan(&mut self, u: &Umfeld<'_>) -> Fuehrung {
        let mut f = Fuehrung { tueren: self.fuehrung.tueren, ..Fuehrung::default() };
        let lage = self.lage(self.s);
        let (frei, nah) = self.voraus(u);
        let r = self.richtung as f64;
        let hang = self.hang();
        let letzter = self.linie.halte.len() - 1;
        match self.phase {
            Phase::Fahrt => {
                f.tueren = false;
                let bis = ((self.halt_s(self.ziel) - self.s) * r).max(0.0);
                // (also when somebody made it stand a hand's breadth before: so short a way it does not start again)
                if self.v < 0.02 && bis < 0.35 {
                    self.phase = Phase::Halt(0);
                    f.bremse = 1.0;
                    return f;
                }
                // what is allowed: here, and early enough what is allowed ahead, the stop, what stands on the rails
                let sanft = 2.0 * BREMSE_SANFT;
                let mut soll = self.linie.erlaubt(self.s);
                let mut muss = 0.0f64;
                for t in &self.linie.tempo {
                    // (a slower piece begins at its near end: seen backwards at the next one's start)
                    let d = if r > 0.0 { t[0] - self.s } else { self.s - t[0] };
                    if d > 0.0 && d < 60.0 {
                        let v = if r > 0.0 { t[1] } else { self.linie.erlaubt(t[0] - 0.01) };
                        soll = soll.min(sqrt(v * v + sanft * d));
                        // (the brake that takes it down to that speed just there, once the gentle one would not)
                        let b = (self.v * self.v - v * v) / (2.0 * d.max(0.4));
                        if b > BREMSE_SANFT * 0.9 {
                            muss = muss.max(b.min(1.1));
                        }
                    }
                }
                let luecke = (frei - ABSTAND).max(0.0);
                // the decelerations the stop and the obstacle need from here
                let halt = self.v * self.v / (2.0 * bis.max(0.02));
                let weg = self.v * self.v / (2.0 * luecke.max(0.05));
                muss = muss.max(if halt > BREMSE_SANFT * 0.92 || bis < 0.5 { halt } else { 0.0 });
                let not = if weg > BREMSE_SANFT * 0.92 { weg } else { 0.0 };
                if luecke < 0.4 && self.v < 0.3 {
                    f.bremse = 1.0;
                } else if muss > 0.0 || not > 0.0 {
                    // (against the slope as well: uphill it helps the brake, downhill the brake holds it, too)
                    let b = muss.max(not) - hang;
                    f.bremse = clamp(b / BREMSE_MAX, 0.0, 1.0);
                    // (a steep rise slows it more than he wants before a stop: it would stand short of it)
                    f.stufe = hoechstens(0.05 - b, self.v);
                } else if self.v > soll + 0.15 {
                    f.bremse = clamp((self.v - soll) * 0.9 / BREMSE_MAX, 0.0, 0.55) - (hang / BREMSE_MAX).min(0.0);
                } else if self.v < soll - 0.12 {
                    // one notch after the other with the speed, at the top only what holds it; into the last metres slowly
                    let kurz = sqrt(sanft * 0.6 * bis.min(luecke)).max(0.5);
                    if self.v < kurz {
                        let mehr = ((soll.min(kurz) - self.v) * 4.0) as u8;
                        f.stufe = am_hang((2 + mehr).min(STUFEN).min(2 + (self.v * 2.0) as u8), self.v, hang);
                    }
                }
                // (rolling downhill at the speed he wants: the brake holds it there)
                if f.stufe == 0 && f.bremse == 0.0 && self.v > soll - 0.12 {
                    f.bremse = clamp((-hang - ROLLEN - LUFT * self.v * self.v) / BREMSE_MAX, 0.0, 1.0);
                }
                // he rings for what is in the way: while he comes nearer again and again, standing before it now and then
                if nah && self.v > 0.4 || luecke < 0.6 && self.v < 0.3 {
                    if self.klingel_pause == 0 {
                        f.klingel = true;
                        self.klingel_pause = if self.v > 0.4 { 80 } else { 5 * TAKTE };
                    }
                    self.gewartet = if self.v < 0.3 { self.gewartet.saturating_add(1) } else { 0 };
                } else {
                    self.gewartet = 0;
                }
            }
            Phase::Halt(t) => {
                f.bremse = 1.0;
                self.phase = Phase::Halt(t.saturating_add(1));
                let ende = self.ziel == 0 && self.richtung < 0 || self.ziel == letzter && self.richtung > 0;
                let seite = self.rechts();
                let zu = self.gitter == [0.0, 0.0];
                if t < 24 {
                    f.tueren = false;
                } else if ende {
                    // the end of the line: the people off, the gates shut, to the other end; then it is the first stop of the way back
                    f.tueren = t < HALT_ENDE || self.gitter[seite] > 0.0 && self.im_einstieg(seite, &lage, u.hindernisse);
                    if t >= HALT_ENDE && zu {
                        f.tueren = false;
                        f.wechsel = true;
                    }
                } else {
                    f.tueren = t < HALT || self.im_einstieg(seite, &lage, u.hindernisse);
                    if t >= HALT && !f.tueren && zu {
                        self.phase = Phase::Abfahrt(0);
                    }
                    if t >= HALT && f.tueren && self.klingel_pause == 0 {
                        f.klingel = true;
                        self.klingel_pause = 4 * TAKTE;
                    }
                }
            }
            Phase::Abfahrt(t) => {
                f.tueren = false;
                f.bremse = 1.0;
                f.klingel = t == 0 || t == 22;
                self.phase = Phase::Abfahrt(t + 1);
                if t >= ABFAHRT {
                    // the next stop
                    self.ziel = if self.richtung > 0 { (self.ziel + 1).min(letzter) } else { self.ziel.saturating_sub(1) };
                    self.phase = Phase::Fahrt;
                    self.klingel_pause = TAKTE;
                }
            }
        }
        f
    }

    /// the player's hand at the controls with what keeps the town whole: the car brakes by itself for what stands on the rails when he
    /// does not, does not start against it, does not race through a bend, and stands before the rails' end
    fn schutz(&mut self, u: &Umfeld<'_>) -> Fuehrung {
        let mut f = self.fuehrung;
        let (frei, _) = self.voraus(u);
        let h = 0.5 * self.masse.radstand + 0.3;
        let schiene = if self.richtung > 0 { self.linie.weg.laenge() - h - self.s } else { self.s - h };
        let luecke = (frei - ABSTAND).min(schiene - 0.4).max(0.0);
        let muss = self.v * self.v / (2.0 * luecke.max(0.05));
        let zuviel = self.v - (self.linie.erlaubt(self.s) * 1.25 + 0.4);
        // (downhill the brake has to hold the car as well: earlier, and harder)
        let ab = (-self.hang()).max(0.0);
        if luecke < 0.4 && self.v < 0.3 {
            (f.stufe, f.bremse) = (0, 1.0);
        } else if muss > SCHUTZ * (1.0 - ab / BREMSE_MAX) {
            (f.stufe, f.bremse) = (0, f.bremse.max((muss + ab) / BREMSE_MAX).min(1.0));
        } else if zuviel > 0.0 {
            (f.stufe, f.bremse) = (0, f.bremse.max(((0.25 + zuviel * 0.8).min(0.7) + ab / BREMSE_MAX).min(1.0)));
        }
        // (he stands before something: said, and rung for by his own foot)
        self.gewartet = if frei < ABSTAND + 0.6 && self.v < 0.3 { self.gewartet.saturating_add(1) } else { 0 };
        f
    }

    /// the car obeys its controls for a tick
    fn fahren(&mut self, u: &Umfeld<'_>, laute: &mut Vec<Laut>) {
        let f = self.fuehrung;
        let lage = self.lage(self.s);
        let mitte = lage.pos + Vec3::new(0.0, 1.0, 0.0);
        self.klingel_pause = self.klingel_pause.saturating_sub(1);
        if f.klingel {
            laute.push(Laut { art: LautArt::Bahnklingel, ort: mitte });
        }
        // the gates, only while it stands: the right side of its direction opens, nobody is caught in one that shuts
        let steht = self.v == 0.0;
        let seite = self.rechts();
        let schritt = 1.0 / GITTER_TAKTE as f64;
        for k in 0..2 {
            let auf = steht && k == seite && f.tueren && self.platz.abs() >= 1.0;
            let g = self.gitter[k];
            if auf && g < 1.0 {
                if g == 0.0 {
                    laute.push(Laut { art: LautArt::Bahntuer, ort: mitte });
                }
                self.gitter[k] = (g + schritt).min(1.0);
            } else if !auf && g > 0.0 && !self.im_einstieg(k, &lage, u.hindernisse) {
                if g == 1.0 {
                    laute.push(Laut { art: LautArt::Bahntuer, ort: mitte });
                }
                self.gitter[k] = (g - schritt).max(0.0);
            }
        }
        let offen = self.gitter != [0.0, 0.0];
        // the change of ends: the driver walks through the car, the pole is swung round; then the car's direction is the other one
        let nach = -self.richtung as f64;
        if steht && !offen && (f.wechsel || self.platz.abs() < 1.0) {
            let rest = self.platz * nach + 2.0 / WECHSEL_TAKTE as f64;
            if rest < 1.0 {
                self.platz = rest * nach;
                self.stange = clamp(0.5 - 0.5 * self.platz, 0.0, 1.0);
            } else if !self.im_weg_des_fahrers(nach, &lage, u.hindernisse) {
                self.platz = nach;
                self.stange = if nach > 0.0 { 0.0 } else { 1.0 };
                self.richtung = -self.richtung;
                // (the timetable: the stop again, now as the first of the way back)
                self.phase = Phase::Halt(0);
            }
        }
        // the motion: the pull of the notch, the brake, the rails and the air; the notches and the brake come on over a moment
        // (and the slope; a car that stands without a notch is held by its brake)
        let gehalten = offen || self.platz.abs() < 1.0 || steht && f.stufe == 0;
        let soll = if gehalten { -BREMSE_MAX } else { zug(f.stufe, self.v) - f.bremse.clamp(0.0, 1.0) * BREMSE_MAX - ROLLEN - LUFT * self.v * self.v - self.hang() };
        // (the brake's valve answers faster than the motors)
        let ruck = if soll < self.a { 4.0 * RUCK } else { RUCK } * DT;
        self.a += clamp(soll - self.a, -ruck, ruck);
        let v = self.v + self.a * DT;
        self.s_vor = self.s;
        if v <= 0.0 {
            if self.v > 0.0 && f.bremse > 0.3 {
                laute.push(Laut { art: LautArt::Bremse, ort: mitte });
            }
            self.v = 0.0;
            self.a = 0.0;
        } else {
            let d = 0.5 * (self.v + v) * DT;
            self.v = v;
            // (the ends of the rails hold it)
            let h = 0.5 * self.masse.radstand + 0.3;
            let s = clamp(self.s + d * self.richtung as f64, h, self.linie.weg.laenge() - h);
            if s == self.s {
                self.v = 0.0;
            }
            self.weg += (s - self.s).abs();
            self.s = s;
        }
    }

    /// the car's body in the Simulation: there within VOLL of the focus, moved with the car; another one when its gates or its driver
    /// moved (only while it stands)
    fn koerper_setzen(&mut self, fokus: Vec3, h: &mut Hand<'_>) {
        let (von, nach) = (self.lage(self.s_vor), self.lage(self.s));
        let d = nach.pos - fokus;
        // (a little more to go than to come)
        let r = if self.koerper.is_some() { VOLL + 8.0 } else { VOLL };
        let da = d.x * d.x + d.z * d.z < r * r;
        let form = self.form();
        if let Some((k, f)) = self.koerper {
            if !da || f != form {
                h.sim.remove(k);
                self.koerper = None;
            }
        }
        if !da {
            return;
        }
        if self.koerper.is_none() {
            let Some(shape) = &self.formen[form] else { return };
            let b = RigidBody::kinematic(shape.clone(), von).with_layers(EBENE_AUTO, u32::MAX).with_friction(0.8);
            self.koerper = h.sim.add(b).ok().map(|k| (k, form));
        }
        if let Some((k, _)) = self.koerper {
            h.sim.move_kinematic(k, nach, DT);
        }
    }

    /// the car's body now (None: far from the focus)
    pub fn koerper(&self) -> Option<BodyId> {
        self.koerper.map(|k| k.0)
    }

    /// the name on the board at an end (the terminus it goes to)
    pub fn fahrtziel(&self) -> &str {
        let h = &self.linie.halte;
        if self.richtung > 0 { &h[h.len() - 1].name } else { &h[0].name }
    }

    /// the car stands at a stop with its gates open and the player at the controls of its front platform (schicht.rs)
    pub fn bereitstellen(&mut self, k: usize, sim: &mut physics::Simulation) {
        let k = k.min(self.linie.halte.len() - 1);
        self.richtung = if k == 0 { 1 } else { -1 };
        self.s = self.halt_s(k);
        (self.s_vor, self.v, self.a) = (self.s, 0.0, 0.0);
        (self.phase, self.ziel) = (Phase::Halt(0), k);
        self.platz = self.richtung as f64;
        self.stange = if self.richtung > 0 { 0.0 } else { 1.0 };
        self.gitter = [0.0; 2];
        self.gitter[self.rechts()] = 1.0;
        self.fahrer = Fahrer::Spieler;
        self.fuehrung = Fuehrung { bremse: 0.6, tueren: true, ..Fuehrung::default() };
        (self.klingel_pause, self.gewartet) = (0, 0);
        if let Some((k, _)) = self.koerper.take() {
            sim.remove(k);
        }
    }

    /// whose hand is on the controller from now on
    pub fn setze_fahrer(&mut self, f: Fahrer) {
        self.fahrer = f;
        if f == Fahrer::Fahrplan {
            // (he takes it from where it is: to the next stop in its direction)
            let r = self.richtung as f64;
            let h = &self.linie.halte;
            let weiter = if self.richtung > 0 { h.iter().position(|x| x.s > self.s - 0.1) } else { h.iter().rposition(|x| x.s < self.s + 0.1) };
            self.ziel = weiter.unwrap_or(if r > 0.0 { h.len() - 1 } else { 0 });
            // (a car that stands at its stop is there, however near the player brought it to the sign: from half a metre before it he
            // would start and brake for the sign at once, for ever)
            let da = self.v < 0.02 && (self.halt_s(self.ziel) - self.s).abs() < 4.0;
            self.phase = if da { Phase::Halt(0) } else { Phase::Fahrt };
        }
    }
}

/// what a save holds of the tram
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    s: f64,
    v: f64,
    a: f64,
    richtung: i8,
    s_vor: f64,
    phase: Phase,
    ziel: usize,
    gitter: [f64; 2],
    platz: f64,
    stange: f64,
    fahrer: Fahrer,
    fuehrung: Fuehrung,
    klingel_pause: u32,
    gewartet: u32,
    weg: f64,
}

impl Teil for Bahn {
    const PREFIX: &'static str = "bahn:";
    const TAG: [u8; 4] = *b"BAHN";
    const VERSION: u16 = 1;
    type Stand = Option<Stand>;

    fn neu(orte: &Orte, h: &mut Hand<'_>) -> Bahn {
        // (the figure is carried by what moves from now on: lib/physics reports the bodies' motion to its World)
        h.sim.set_world_motion(true);
        let linie = Arc::new(Linie::eingebaut(&orte.gelaende).unwrap_or_else(|e| panic!("{e}")));
        let masse = Arc::new(Masse::eingebaut().unwrap_or_else(|e| panic!("{e}")));
        let mut formen: [Option<Shape>; 9] = Default::default();
        for (i, o) in [Offen::Keine, Offen::Links, Offen::Rechts].into_iter().enumerate() {
            for (k, f) in [0i8, 1, -1].into_iter().enumerate() {
                formen[i * 3 + k] = masse.netz(o, f);
            }
        }
        let ziel = linie.halte.iter().position(|x| x.s > ANFANG).unwrap_or(0);
        Bahn {
            linie,
            masse,
            formen: Arc::new(formen),
            s: ANFANG,
            v: 0.0,
            a: 0.0,
            richtung: 1,
            s_vor: ANFANG,
            phase: Phase::Fahrt,
            ziel,
            gitter: [0.0; 2],
            platz: 1.0,
            stange: 0.0,
            fahrer: Fahrer::Fahrplan,
            fuehrung: Fuehrung::default(),
            klingel_pause: 0,
            gewartet: 0,
            weg: 0.0,
            koerper: None,
        }
    }

    fn tick(&mut self, u: &Umfeld<'_>, h: &mut Hand<'_>) {
        if self.fahrer == Fahrer::Fahrplan {
            self.fuehrung = self.fahrplan(u);
        }
        let hand = self.fuehrung;
        if self.fahrer == Fahrer::Spieler {
            self.fuehrung = self.schutz(u);
        }
        self.fahren(u, h.laute);
        // (a press of the bell rings once)
        self.fuehrung = Fuehrung { klingel: false, ..hand };
        self.koerper_setzen(u.fokus, h);
    }

    fn hindernisse(&self, out: &mut Vec<Hindernis>) {
        let (p, gier) = self.linie.weg.achsen(self.s, self.masse.radstand);
        let gier = if self.richtung > 0 { gier } else { game::camera::wrap_angle(gier + core::f64::consts::PI) };
        let (s, c) = sincos(gier);
        out.push(Hindernis {
            art: Art::Bahn,
            nr: NR,
            ort: Vec3::new(p[0], self.linie.hoch(self.s), p[1]),
            gier,
            halb: [self.masse.halb, self.masse.puffer],
            tempo: Vec3::new(-s * self.v, 0.0, -c * self.v),
        });
    }

    fn absichten(&self, out: &mut Vec<Absicht>) {
        let l = &self.linie;
        let (r, m) = (self.richtung as f64, &self.masse);
        // (as far as the next stop; at a stop it goes nowhere until he rings; with the player at the controller: on, when it moves)
        let (frei, verzug) = match self.phase {
            _ if self.fahrer == Fahrer::Spieler => (if self.v > 0.05 { f64::INFINITY } else { 0.0 }, 0.0),
            Phase::Fahrt if winkt(self.gewartet) => (0.0, 0.0),
            Phase::Fahrt => (((self.halt_s(self.ziel) - self.s) * r).max(0.0), 0.0),
            Phase::Halt(t) => (0.0, (HALT.saturating_sub(t) + ABFAHRT) as f64 * DT),
            Phase::Abfahrt(t) => (f64::INFINITY, ABFAHRT.saturating_sub(t) as f64 * DT),
        };
        let von = self.s + r * m.puffer;
        out.push(Absicht::neu(Art::Bahn, NR, m.halb, 2.0 * m.puffer, self.v, 0.8, l.erlaubt(self.s).max(3.0), frei, verzug, |d| l.weg.bei((von + r * d).clamp(0.0, l.weg.laenge())).0));
    }

    fn dauerlaute(&self, out: &mut Vec<Dauerlaut>) {
        let l = self.lage(self.s);
        let r = self.richtung as f64;
        let last = if self.fuehrung.stufe > 0 { zug(self.fuehrung.stufe, self.v) / 0.85 } else { 0.0 };
        out.push(Dauerlaut { id: (Art::Bahn as u64) << 32 | NR as u64, art: DauerArt::Bahn { tempo: self.v, last }, ort: l.pos, tempo: l.rot.rotate(Vec3::new(0.0, 0.0, self.v * r)) });
    }

    fn benutzen(&mut self, _aktion: &str, _story: &mut Story) -> Option<String> {
        None
    }

    fn schreiben(&self, w: &mut Writer) {
        w.f64(self.s);
        w.f64(self.v);
        w.f64(self.a);
        w.bool(self.richtung > 0);
        w.f64(self.s_vor);
        let (k, t) = match self.phase {
            Phase::Fahrt => (0, 0),
            Phase::Halt(t) => (1, t),
            Phase::Abfahrt(t) => (2, t),
        };
        w.u8(k);
        w.u32(t);
        w.u32(self.ziel as u32);
        w.f64(self.gitter[0]);
        w.f64(self.gitter[1]);
        w.f64(self.platz);
        w.f64(self.stange);
        w.bool(self.fahrer == Fahrer::Spieler);
        w.u8(self.fuehrung.stufe);
        w.f64(self.fuehrung.bremse);
        w.bool(self.fuehrung.tueren);
        w.bool(self.fuehrung.wechsel);
        w.u32(self.klingel_pause);
        w.u32(self.gewartet);
        w.f64(self.weg);
    }

    fn lesen(r: &mut Reader<'_>, _version: u16) -> Result<Option<Stand>, SaveError> {
        // (a save of the wave's base has an empty section: the car runs on as it is)
        if r.left() == 0 {
            return Ok(None);
        }
        let s = r.finite()?;
        let v = r.finite()?;
        let a = r.finite()?;
        let richtung = if r.bool()? { 1 } else { -1 };
        let s_vor = r.finite()?;
        let (k, t) = (r.u8()?, r.u32()?);
        let phase = match k {
            0 => Phase::Fahrt,
            1 => Phase::Halt(t),
            2 => Phase::Abfahrt(t),
            _ => return Err(r.malformed("phase")),
        };
        let ziel = r.u32()? as usize;
        let gitter = [r.finite()?, r.finite()?];
        let platz = r.finite()?;
        let stange = r.finite()?;
        let fahrer = if r.bool()? { Fahrer::Spieler } else { Fahrer::Fahrplan };
        let fuehrung = Fuehrung { stufe: r.u8()?, bremse: r.finite()?, tueren: r.bool()?, klingel: false, wechsel: r.bool()? };
        let klingel_pause = r.u32()?;
        let gewartet = r.u32()?;
        let weg = r.finite()?;
        let anteil = |x: f64| (0.0..=1.0).contains(&x);
        if !(0.0..20.0).contains(&v) || !anteil(gitter[0]) || !anteil(gitter[1]) || !(-1.0..=1.0).contains(&platz) || !anteil(stange) || (s - s_vor).abs() > 1.0 || !anteil(fuehrung.bremse) {
            return Err(r.malformed("bahn"));
        }
        Ok(Some(Stand { s, v, a, richtung, s_vor, phase, ziel, gitter, platz, stange, fahrer, fuehrung, klingel_pause, gewartet, weg }))
    }

    fn uebernehmen(&mut self, st: Option<Stand>, h: &mut Hand<'_>) {
        let Some(st) = st else { return };
        let lang = self.linie.weg.laenge();
        self.s = clamp(st.s, 0.0, lang);
        self.s_vor = clamp(st.s_vor, 0.0, lang);
        (self.v, self.a, self.richtung, self.phase) = (st.v, st.a, st.richtung, st.phase);
        self.ziel = st.ziel.min(self.linie.halte.len() - 1);
        (self.gitter, self.platz, self.stange) = (st.gitter, st.platz, st.stange);
        (self.fahrer, self.fuehrung) = (st.fahrer, st.fuehrung);
        (self.klingel_pause, self.gewartet, self.weg) = (st.klingel_pause, st.gewartet, st.weg);
        // the body where the save left it, with the motion of its last tick (the figure on it is carried by that in the next)
        if let Some((k, _)) = self.koerper.take() {
            h.sim.remove(k);
        }
        let (von, nach) = (self.lage(self.s_vor), self.lage(self.s));
        let form = self.form();
        if let Some(shape) = &self.formen[form] {
            let b = RigidBody::kinematic(shape.clone(), nach).with_layers(EBENE_AUTO, u32::MAX).with_friction(0.8);
            if let Ok(k) = h.sim.add(b) {
                h.sim.set_moved(k, von, nach);
                self.koerper = Some((k, form));
            }
        }
    }

    fn summe(&self, s: &mut Summe) {
        s.f(self.s);
        s.f(self.v);
        s.f(self.a);
        s.u(self.richtung as i64 as u64);
        let (k, t) = match self.phase {
            Phase::Fahrt => (0u64, 0u32),
            Phase::Halt(t) => (1, t),
            Phase::Abfahrt(t) => (2, t),
        };
        s.u(k << 32 | t as u64);
        s.u(self.ziel as u64);
        s.f(self.gitter[0]);
        s.f(self.gitter[1]);
        s.f(self.platz);
        s.u(self.klingel_pause as u64);
    }
}

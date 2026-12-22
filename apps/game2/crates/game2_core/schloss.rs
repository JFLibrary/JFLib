// schloss -- (wave 5 part 2) castle Hohenkalm in the game: its places and doors (content/spiel/schloss_orte.jfs), what the story's flags
// open there, its tower clock
//
//   Daten     the file: the castle's frame in the town, the named places with their looks, the doors (a part of the model
//             schloss_teile with its hinge, its box, the flag that opens it), the clock's flags, the lamps
//   Schloss   the doors' bodies and how far each is open, the pendulum, how long the clock has been going; tick reads the story's
//             flags and moves them.  Spiel::schloss_dazu puts it up (the window where the world has the castle's model, the tests);
//             without it a game is as it was, bit for bit
//
// Everything here follows from the story's flags, so a saved game holds nothing of it: after loading the doors stand where the flags
// want them.  Deterministic like the rest of the core.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use physics::math::{clamp, sincos};
use physics::{BodyId, Iso, Quat, RigidBody, Shape, Simulation, Vec3};

use crate::ablauf::Summe;
use crate::daten::{Daten as Datei, Wert};
use crate::orte::{gier_von, Ort};
use crate::spiel::DT;
use crate::welt::EBENE_TUER;

pub const SCHLOSS_ORTE: &str = include_str!("../../content/spiel/schloss_orte.jfs");

/// a door: a part of the model that turns about an upright hinge
#[derive(Clone, Debug)]
pub struct Tuer {
    /// the name of its pieces in the model schloss_teile
    pub teil: String,
    pub angel: Vec3,
    /// how far it opens (radians about y)
    pub weit: f64,
    /// what it fills when it is shut: x0, y0, z0, x1, y1, z1
    pub kasten: [f64; 6],
    /// seconds from shut to open
    pub dauer: f64,
    /// the story's flag that opens it
    pub wenn: String,
}

#[derive(Clone, Copy, Debug)]
pub struct Lampe {
    pub ort: Vec3,
    /// how far it reaches (m), how strong (1: as the workshop's)
    pub weit: f64,
    pub stark: f64,
}

/// content/spiel/schloss_orte.jfs
#[derive(Clone, Debug)]
pub struct Daten {
    /// the castle's frame in the town
    pub bezug: Iso,
    pub gier: f64,
    /// the named places, in the castle's frame
    pub orte: Vec<(String, Ort)>,
    pub tueren: Vec<Tuer>,
    /// the hour and minute the dials show while the clock stands
    pub steht: [f64; 2],
    /// the flags: the clock goes; its pendulum was pushed; the cloth is off the figures
    pub gang: String,
    pub stoss: String,
    pub tuch: String,
    pub lampen: Vec<Lampe>,
}

fn punkt(w: &Wert, feld: &str, was: &str) -> Result<Vec3, String> {
    let p = w.get(feld).and_then(|v| v.zahlen::<3>()).ok_or_else(|| format!("schloss_orte.jfs: {was}: {feld} [x, y, z] fehlt"))?;
    Ok(Vec3::new(p[0], p[1], p[2]))
}

fn zahl(w: &Wert, feld: &str, was: &str) -> Result<f64, String> {
    w.get(feld).and_then(|v| v.zahl()).ok_or_else(|| format!("schloss_orte.jfs: {was}: {feld} fehlt"))
}

fn text(w: &Wert, feld: &str, was: &str) -> Result<String, String> {
    w.get(feld).and_then(|v| v.text()).map(String::from).ok_or_else(|| format!("schloss_orte.jfs: {was}: {feld} fehlt"))
}

impl Daten {
    pub fn eingebaut() -> Result<Daten, String> {
        Daten::lesen(SCHLOSS_ORTE)
    }

    pub fn lesen(src: &str) -> Result<Daten, String> {
        let d = Datei::lesen(src).map_err(|e| format!("schloss_orte.jfs: {e}"))?;
        let get = |n: &str| d.get(n).ok_or_else(|| format!("schloss_orte.jfs: {n} fehlt"));
        let b = get("bezug")?;
        let gier = zahl(b, "dreh", "bezug")?.to_radians();
        let bezug = Iso::new(punkt(b, "ort", "bezug")?, Quat::from_axis_angle(Vec3::Y, gier));
        let mut orte = Vec::new();
        for (n, o) in get("orte")?.felder().ok_or("schloss_orte.jfs: orte ist kein Feld")? {
            let l = o.get("blick").and_then(|v| v.zahlen::<2>()).filter(|l| l[0] != 0.0 || l[1] != 0.0).ok_or_else(|| format!("schloss_orte.jfs: {n}: blick [dx, dz] fehlt"))?;
            orte.push((n.clone(), Ort { ort: punkt(o, "ort", n)?, gier: gier_von(l[0], l[1]) }));
        }
        let mut tueren = Vec::new();
        for t in get("tueren")?.liste().ok_or("schloss_orte.jfs: tueren ist keine Liste")? {
            let teil = text(t, "teil", "tueren")?;
            let kasten = t.get("kasten").and_then(|v| v.zahlen::<6>()).filter(|k| k[0] < k[3] && k[1] < k[4] && k[2] < k[5]).ok_or_else(|| format!("schloss_orte.jfs: {teil}: kasten [x0, y0, z0, x1, y1, z1] fehlt"))?;
            let dauer = zahl(t, "dauer", &teil)?;
            if dauer <= 0.0 {
                return Err(format!("schloss_orte.jfs: {teil}: dauer"));
            }
            tueren.push(Tuer { angel: punkt(t, "angel", &teil)?, weit: zahl(t, "grad", &teil)?.to_radians(), kasten, dauer, wenn: text(t, "wenn", &teil)?, teil });
        }
        let u = get("uhr")?;
        let steht = u.get("steht").and_then(|v| v.zahlen::<2>()).ok_or("schloss_orte.jfs: uhr.steht [h, min] fehlt")?;
        let mut lampen = Vec::new();
        for l in get("lampen")?.liste().ok_or("schloss_orte.jfs: lampen ist keine Liste")? {
            lampen.push(Lampe { ort: punkt(l, "ort", "lampen")?, weit: zahl(l, "weit", "lampen")?, stark: zahl(l, "stark", "lampen")? });
        }
        Ok(Daten { bezug, gier, orte, tueren, steht, gang: text(u, "gang", "uhr")?, stoss: text(u, "stoss", "uhr")?, tuch: text(u, "tuch", "uhr")?, lampen })
    }

    /// a named place in the town's frame
    pub fn ort(&self, name: &str) -> Option<Ort> {
        self.orte.iter().find(|(n, _)| n == name).map(|(_, o)| Ort { ort: self.bezug.transform_point(o.ort), gier: o.gier + self.gier })
    }
}

/// how a door stands at an opening of `auf` (0 .. 1), in the castle's frame: the turn about its hinge
pub fn drehung(t: &Tuer, auf: f64) -> Iso {
    // (slowly off, slowly to a stop)
    let s = auf * auf * (3.0 - 2.0 * auf);
    let q = Quat::from_axis_angle(Vec3::Y, t.weit * s);
    Iso::new(t.angel - q.rotate(t.angel), q)
}

/// a swing of the pendulum (s), how far it swings when it goes, how far a push sends it (radians)
pub const PENDEL_ZEIT: f64 = 2.4;
const PENDEL_GANG: f64 = 0.062;
const PENDEL_STOSS: f64 = 0.085;
/// where the wedge holds the anchor in the third swing
const PENDEL_KEIL: f64 = 0.022;

/// the pendulum `s` seconds after a push while the wedge is in: twice to and fro, the third time something holds the anchor
pub fn pendel_stoss(s: f64) -> f64 {
    let welle = |s: f64| PENDEL_STOSS * sincos(core::f64::consts::TAU * s / PENDEL_ZEIT).0;
    // (from the third swing on: up to the wedge, then a short tremble back to rest)
    let dritte = 2.0 * PENDEL_ZEIT;
    if s < dritte {
        return welle(s);
    }
    let an = 0.1;
    let t = s - dritte;
    if t < an {
        return welle(s).min(PENDEL_KEIL);
    }
    let t = t - an;
    let aus = clamp(1.0 - t / 1.4, 0.0, 1.0);
    PENDEL_KEIL * aus * aus * sincos(core::f64::consts::FRAC_PI_2 + 21.0 * t).0
}

#[derive(Clone, Debug)]
pub struct Schloss {
    pub daten: Arc<Daten>,
    koerper: Vec<BodyId>,
    /// how far each door is open (0 .. 1)
    pub auf: Vec<f64>,
    /// ticks since the pendulum was pushed (None: never), ticks the clock has been going since it was set right (or loaded)
    pub gestossen: Option<u64>,
    pub gang: Option<u64>,
    /// the pendulum's angle (radians), the cloth over the figures
    pub pendel: f64,
    pub tuch: bool,
    /// the first tick: everything stands at once where the flags want it (a loaded game)
    neu: bool,
}

/// what a tick did that others may hear or see
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Geschehen {
    /// a door begins to open: its number
    pub tuer: Option<usize>,
}

impl Schloss {
    fn kasten_iso(d: &Daten, k: usize, auf: f64) -> Iso {
        let b = &d.tueren[k].kasten;
        let mitte = Vec3::new(0.5 * (b[0] + b[3]), 0.5 * (b[1] + b[4]), 0.5 * (b[2] + b[5]));
        d.bezug.mul(&drehung(&d.tueren[k], auf)).mul(&Iso::at(mitte))
    }

    pub fn neu(daten: Arc<Daten>, sim: &mut Simulation) -> Schloss {
        let mut koerper = Vec::new();
        for (k, t) in daten.tueren.iter().enumerate() {
            let b = &t.kasten;
            let half = Vec3::new(0.5 * (b[3] - b[0]), 0.5 * (b[4] - b[1]), 0.5 * (b[5] - b[2]));
            koerper.push(sim.add(RigidBody::kinematic(Shape::cuboid(half), Schloss::kasten_iso(&daten, k, 0.0)).with_layers(EBENE_TUER, u32::MAX)).expect("eine Tür des Schlosses"));
        }
        Schloss { auf: alloc::vec![0.0; daten.tueren.len()], koerper, daten, gestossen: None, gang: None, pendel: 0.0, tuch: true, neu: true }
    }

    /// a game was loaded: at the next tick everything stands where its flags want it, and nothing is left of the game before it (its
    /// pendulum may not have been pushed yet)
    pub fn frisch(&mut self) {
        self.gestossen = None;
        self.gang = None;
        self.neu = true;
    }

    /// before the physics of a tick; `flag`: whether the story has a flag
    pub fn tick(&mut self, sim: &mut Simulation, flag: &dyn Fn(&str) -> bool) -> Geschehen {
        let mut was = Geschehen::default();
        let d = self.daten.clone();
        for (k, t) in d.tueren.iter().enumerate() {
            let ziel = if flag(&t.wenn) { 1.0 } else { 0.0 };
            let a = self.auf[k];
            if a == 0.0 && ziel > 0.0 && !self.neu && was.tuer.is_none() {
                was.tuer = Some(k);
            }
            let schritt = DT / t.dauer;
            let n = if self.neu { ziel } else if a < ziel { (a + schritt).min(ziel) } else { (a - schritt).max(ziel) };
            self.auf[k] = n;
            let iso = Schloss::kasten_iso(&d, k, n);
            if self.neu {
                sim.set_iso(self.koerper[k], iso);
            } else {
                sim.move_kinematic(self.koerper[k], iso, DT);
            }
        }
        // the clock: it goes, or its pendulum was pushed with the wedge still in
        if flag(&d.gang) {
            let g = self.gang.map_or(0, |g| g + 1);
            self.gang = Some(g);
            let s = g as f64 * DT;
            self.pendel = PENDEL_GANG * clamp(s / 5.0, 0.0, 1.0) * sincos(core::f64::consts::TAU * s / PENDEL_ZEIT).0;
        } else {
            self.gang = None;
            self.gestossen = match self.gestossen {
                Some(n) => Some(n + 1),
                None if flag(&d.stoss) => Some(if self.neu { u64::MAX / 2 } else { 0 }),
                None => None,
            };
            self.pendel = self.gestossen.map_or(0.0, |n| pendel_stoss((n as f64 * DT).min(60.0)));
        }
        self.tuch = !flag(&d.tuch);
        self.neu = false;
        was
    }

    pub fn summe(&self, s: &mut Summe) {
        for a in &self.auf {
            s.f(*a);
        }
        s.f(self.pendel);
        s.u(self.gang.map_or(0, |g| g + 1));
        s.u(self.tuch as u64);
    }
}

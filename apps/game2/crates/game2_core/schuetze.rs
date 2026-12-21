// schuetze -- (Munster, military wave 2) the player's weapons on foot: the two chosen on the military home screen and the empty hands, the
// one in the hands, aiming, the trigger, the shots, the recoil, reloading (content/waffen/WAFFE.md: what the files say)
//
//   Schuetze   what the player carries (Fach: a weapon with its rounds and its way to fire) and what he does with it: drawing and putting
//              away (`gezogen` 0 .. 1), aiming (`zielen` 0 from the hip .. 1 through the sight), reloading (Laden), the recoil that throws
//              the view up and settles (`rueck`), the sway, the heat of a burst
//   Ruhe       how steady he holds it: factors of the spread and the sway.  THE PLACE FOR THE STANCE: Spiel::ruhe (standing now)
//   gelenke    where each moving part of the weapon in the hands stands now (the bolt with each shot, the trigger, the safety, the
//              magazine and the charging handle, the MG5's cover and belt while reloading); the picture moves the model's groups so
//
// The keys on foot in the military part (Eingabe, filled by the window as in a vehicle): 1 the main weapon, 2 the second, 3 the empty hands,
// the wheel the next one (while aiming: the next sight), the left button fires (`feuer` the press, `halten` held), the right button aims
// (`mg`), B the next way to fire (`arbeit`), R reloads while a weapon is in the hands (`zuruecksetzen`; with empty hands R puts everything
// back as ever), F1 first person, F3 over the shoulder (`platz`).
//
// A shot: a way to fire that is not "sicher", the weapon all up and not reloading, a round in the chamber (the MG5 fires from an open bolt:
// one in the belt), the time of the rate past.  "einzel" fires once a press, "dauer" while held; a press with nothing in it clicks.  The
// bullet leaves the eye along the line of the view (first person) or the head towards what the camera's middle looks at (over the
// shoulder), lifted by the angle the sight is zeroed at, scattered by the weapon, the hip or the sight, walking and the burst; it flies
// with the fight's shells (Gefecht::abfeuern), so it meets the ground, the trees, the armour and the range's targets as they do.  The
// launchers (HK69A1, Panzerfaust 3, Stinger) are carried, drawn and aimed; they do not fire yet: `patrone` has no cartridge for them, and
// that is where their firing plugs in (docs/GAME2.md, "Militär-Welle 2: die Waffen des Spielers").

use alloc::sync::Arc;
use alloc::vec::Vec;

use base::rng::Pcg32;
use physics::math::{atan2, clamp, sin, sincos, sqrt};
use physics::{Filter, Vec3};

use crate::handwaffen::Handwaffe;
use crate::spiel::{Eingabe, Modus, Spiel, DT};
use crate::waffen::{Waffe, PATRONE_46, PATRONE_556, PATRONE_762};
use crate::welt::{EBENE_AUTO, EBENE_PANZER, EBENE_WELT};

/// the eye over the feet, standing (the head is at spiel::KOPF), and ahead of the body's axis
pub const AUGE: f64 = 1.66;
pub const AUGE_VOR: f64 = 0.10;
/// the slots: the main weapon, the second, the empty hands
pub const FAECHER: u8 = 3;
/// the spread of a man (rad): from the hip, through the sight standing; walking at a run adds this much; a shot of a burst adds this (it
/// cools in HITZE_ZEIT seconds), at most HITZE_MAX
pub const HUEFTE: f64 = 0.022;
pub const VISIER: f64 = 0.0008;
pub const LAUFEN: f64 = 0.012;
const HITZE: f64 = 0.0011;
const HITZE_ZEIT: f64 = 0.35;
const HITZE_MAX: f64 = 0.008;
/// the sway (rad): through the sight standing, from the hip so many times as much, walking at a run so many times more
pub const SCHWANKEN: f64 = 0.0011;
const SCHWANKEN_HUEFTE: f64 = 2.5;
const SCHWANKEN_LAUFEN: f64 = 2.0;
/// the recoil: rad of the view for each m/s the weapon is thrown back; of a kick so much stays in the view (the rest settles back), the
/// settling's speed (rad/s: critically damped, the view is back after about a quarter of a second) and what is left of it after a tick,
/// e^(-RUECK_OMEGA DT) (a tick is taken whole: a step of Euler's damped it to half)
const RUECK: f64 = 0.0060;
const RUECK_BLEIBT: f64 = 0.28;
const RUECK_OMEGA: f64 = 16.0;
const RUECK_TAKT: f64 = 0.765_928_338_364_648_7;
/// a cartridge's gas pushes back as much again as the bullet's momentum times this
const GAS: f64 = 1.7;
/// drawing or putting away takes this plus this per kg; up to the eye this plus this per kg (s)
const ZIEHEN: [f64; 2] = [0.35, 0.05];
const ANLEGEN: [f64; 2] = [0.15, 0.02];
/// the bolt goes back and forth in so many seconds at most (faster where the rate is higher)
const VERSCHLUSS: f64 = 0.075;
/// a part that is taken off goes so far along its axis (m) and is out of sight beyond it
pub const WEG: f64 = 0.45;
/// how far the camera's middle is followed over the shoulder (m)
const ZIELWEITE: f64 = 1500.0;

/// a weapon's cartridge: the bullet, the bullet's mass (kg), the distance its sights are zeroed at (m).  None: a launcher, which fires with
/// the next wave (its grenade, warhead or missile plugs in here, with its own `Waffe` of waffen.rs)
pub fn patrone(w: &Handwaffe) -> Option<(Waffe, f64, f64)> {
    match w.kaliber.as_str() {
        "5,56 × 45 mm" => Some((PATRONE_556, 0.0040, 300.0)),
        "4,6 × 30 mm" => Some((PATRONE_46, 0.0020, 100.0)),
        "7,62 × 51 mm" => Some((PATRONE_762, 0.0095, 300.0)),
        _ => None,
    }
}

/// how steady the player holds his weapon: factors of the spread and of the sway (1: standing)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ruhe {
    pub streuung: f64,
    pub schwanken: f64,
}

impl Ruhe {
    pub const STEHEN: Ruhe = Ruhe { streuung: 1.0, schwanken: 1.0 };
}

/// (military wave 2) the spread's and the sway's factors per stance (haltung.rs: standing, kneeling, lying): the knee and the elbows
/// carry the weapon, lying the ground carries the body
pub const RUHE_STREUUNG: [f64; 3] = [1.0, 0.7, 0.45];
pub const RUHE_SCHWANKEN: [f64; 3] = [1.0, 0.6, 0.35];
/// lying, the eyes are this far before the body's place along its yaw (m; the pelvis is over the place, haltung.rs LEIB_VORN)
pub const AUGE_LIEGEND: f64 = 0.7;

/// a weapon carried
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fach {
    /// its number in Schuetze::waffen (Handwaffe::alle)
    pub waffe: usize,
    /// rounds in the magazine (the belt, the tube), one in the chamber (closed bolts), rounds carried besides
    pub magazin: u32,
    pub lauf: bool,
    pub vorrat: u32,
    /// the way to fire: its number in Handwaffe::feuer (0 is "sicher")
    pub art: usize,
}

impl Fach {
    /// what it can fire before it is reloaded
    pub fn geladen(&self) -> u32 {
        self.magazin + u32::from(self.lauf)
    }
}

/// a reload under way: since, how long it takes, the weapon was empty (the charging handle goes too)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laden {
    pub seit: f64,
    pub dauer: f64,
    pub leer: bool,
}

/// a shot of this tick: the bullet, where it leaves and how fast, a tracer
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Schuss {
    pub waffe: Waffe,
    pub ort: Vec3,
    pub v: Vec3,
    pub leucht: bool,
}

#[derive(Clone, Debug)]
pub struct Schuetze {
    pub waffen: Arc<Vec<Handwaffe>>,
    pub faecher: [Option<Fach>; 2],
    /// the slot in the hands (None: empty), the slot wanted (it comes up once the other is put away)
    pub hand: Option<u8>,
    pub soll: Option<u8>,
    /// how far the weapon in the hands is up (0 put away .. 1 ready); how far it is at the eye (0 .. 1); the sight looked through
    pub gezogen: f64,
    pub zielen: f64,
    pub visier: usize,
    pub laden: Option<Laden>,
    /// first person while a weapon is in the hands (F1; F3: over the shoulder)
    pub ich: bool,
    /// the trigger held in the tick before (einzel: one a press); seconds until the next shot may leave, since the last one
    abzug: bool,
    bereit: f64,
    pub seit: f64,
    /// the view thrown by the last shots [right, up] (rad) and its speed (it settles back); the heat of a burst (rad more spread)
    pub rueck: [f64; 2],
    rueck_v: [f64; 2],
    pub hitze: f64,
    /// shots fired in all (the dice of their spread), empty clicks, the last one was a tracer
    pub schuesse: u32,
    pub klicks: u32,
    pub leucht: bool,
}

impl Schuetze {
    /// the weapons chosen (their files' names; one that is not there leaves its slot empty), each full with all it carries; the hands empty
    pub fn neu(waffen: Arc<Vec<Handwaffe>>, wahl: [&str; 2]) -> Schuetze {
        let fach = |name: &str| {
            let k = waffen.iter().position(|w| w.datei == name)?;
            let w = &waffen[k];
            // (a closed bolt has one in the chamber and a full magazine under it; the MG5 fires from an open bolt, a launcher from its tube)
            let zu = patrone(w).is_some() && !w.gurt;
            Some(Fach { waffe: k, magazin: if zu { w.magazin - 1 } else { w.magazin }, lauf: zu, vorrat: w.vorrat * w.magazin, art: 1.min(w.feuer.len() - 1) })
        };
        let faecher = [fach(wahl[0]), fach(wahl[1])];
        Schuetze { waffen, faecher, hand: None, soll: None, gezogen: 0.0, zielen: 0.0, visier: 0, laden: None, ich: true, abzug: false, bereit: 0.0, seit: 1.0, rueck: [0.0; 2], rueck_v: [0.0; 2], hitze: 0.0, schuesse: 0, klicks: 0, leucht: false }
    }

    /// the slot in the hands with its weapon
    pub fn fach(&self) -> Option<&Fach> {
        self.hand.and_then(|k| self.faecher.get(k as usize)).and_then(|f| f.as_ref())
    }

    pub fn waffe(&self) -> Option<&Handwaffe> {
        self.fach().map(|f| &self.waffen[f.waffe])
    }

    /// the weapon of a slot
    pub fn im_fach(&self, k: u8) -> Option<&Handwaffe> {
        self.faecher.get(k as usize).and_then(|f| f.as_ref()).map(|f| &self.waffen[f.waffe])
    }

    /// up, not reloading: it can fire and be aimed
    pub fn bereit(&self) -> bool {
        self.fach().is_some() && self.gezogen >= 1.0 && self.laden.is_none()
    }

    /// the slots one goes through with the wheel: the weapons there are, then the empty hands
    fn reihe(&self) -> Vec<Option<u8>> {
        (0..2u8).filter(|&k| self.faecher[k as usize].is_some()).map(Some).chain([None]).collect()
    }

    /// how far the view is turned by the weapon [right, up] (rad): the recoil, and through the sight its sway
    pub fn versatz(&self, schwanken: [f64; 2]) -> [f64; 2] {
        [self.rueck[0] + self.zielen * schwanken[0], self.rueck[1] + self.zielen * schwanken[1]]
    }

    /// the sway at a tick [right, up] (rad): two slow waves and the breath, the larger the less steady
    pub fn schwanken(&self, takt: f64, ruhe: Ruhe, tempo: f64) -> [f64; 2] {
        let Some(w) = self.waffe() else { return [0.0; 2] };
        let t = takt * DT;
        // (a heavy weapon swings slower and a little wider)
        let schwer = clamp(sqrt(w.masse / 4.0), 0.7, 1.6);
        let a = SCHWANKEN * ruhe.schwanken * schwer * (1.0 + (1.0 - self.zielen) * (SCHWANKEN_HUEFTE - 1.0)) * (1.0 + SCHWANKEN_LAUFEN * clamp(tempo / 4.5, 0.0, 1.0));
        let f = 1.0 / schwer;
        [a * (sin(1.13 * f * t) + 0.45 * sin(2.71 * f * t + 1.3)), a * (0.8 * sin(0.87 * f * t + 0.4) + 0.5 * sin(1.57 * t))]
    }

    /// the spread now (the half angle of the cone, rad)
    pub fn streuung(&self, ruhe: Ruhe, tempo: f64) -> f64 {
        let Some(w) = self.waffe() else { return HUEFTE };
        w.streuung + (HUEFTE + (VISIER - HUEFTE) * self.zielen) * ruhe.streuung + LAUFEN * clamp(tempo / 4.5, 0.0, 1.0) + self.hitze
    }

    /// the kick of a shot of this weapon (rad of the view): the momentum of the bullet and its gas over the weapon's mass
    pub fn rueckstoss(w: &Handwaffe) -> f64 {
        patrone(w).map_or(0.0, |(_, m, _)| RUECK * m * w.v0 * GAS / w.masse)
    }

    /// a tick: the slots, drawing and putting away, the sight, the way to fire, reloading, the trigger -> the shot's number if one leaves
    /// now.  `zu_fuss`: on foot (else everything is put away at once)
    pub fn tick(&mut self, e: &Eingabe, zu_fuss: bool) -> Option<u32> {
        self.bereit = (self.bereit - DT).max(-DT);
        self.seit += DT;
        // ---- the recoil settles (x(t) = (x0 + (v0 + w x0) t) e^(-w t)), the heat goes
        for k in 0..2 {
            let (x, v) = (self.rueck[k], self.rueck_v[k]);
            let q = v + RUECK_OMEGA * x;
            self.rueck[k] = (x + q * DT) * RUECK_TAKT;
            self.rueck_v[k] = (v - q * RUECK_OMEGA * DT) * RUECK_TAKT;
        }
        self.hitze *= 1.0 - DT / HITZE_ZEIT;
        if !zu_fuss {
            (self.hand, self.soll, self.gezogen, self.zielen, self.laden, self.abzug) = (None, None, 0.0, 0.0, None, false);
            return None;
        }
        // ---- which slot
        let reihe = self.reihe();
        match e.waffe {
            Some(k) if k < 2 && self.faecher[k as usize].is_some() => self.soll = Some(k),
            Some(2) => self.soll = None,
            _ => {}
        }
        let rad = clamp(e.zoom, -1.0, 1.0) as i32;
        if rad != 0 && self.zielen > 0.5 {
            // (at the eye the wheel goes through the sights)
            if let Some(n) = self.waffe().map(|w| w.visiere.len() as i32) {
                self.visier = (self.visier as i32 - rad).rem_euclid(n) as usize;
            }
        } else if rad != 0 {
            // (the wheel up: the slot before)
            let n = reihe.len() as i32;
            let k = reihe.iter().position(|s| *s == self.soll).unwrap_or(0) as i32;
            self.soll = reihe[(k - rad).rem_euclid(n) as usize];
        }
        if let Some(p) = e.platz {
            self.ich = p != 2;
        }
        // ---- drawing and putting away
        let zeit = |s: &Schuetze| s.waffe().map_or(ZIEHEN[0], |w| ZIEHEN[0] + ZIEHEN[1] * w.masse);
        if self.soll != self.hand {
            self.gezogen -= DT / zeit(self);
            self.zielen = (self.zielen - 2.0 * DT / zeit(self)).max(0.0);
            if self.hand.is_none() || self.gezogen <= 0.0 {
                (self.hand, self.gezogen, self.zielen, self.visier, self.laden) = (self.soll, 0.0, 0.0, 0, None);
            }
        } else if self.hand.is_some() {
            self.gezogen = (self.gezogen + DT / zeit(self)).min(1.0);
        }
        let waffen = self.waffen.clone();
        let Some(w) = self.fach().map(|f| &waffen[f.waffe]) else {
            self.abzug = false;
            return None;
        };
        // ---- to the eye (not while reloading)
        let anlegen = ANLEGEN[0] + ANLEGEN[1] * w.masse;
        let will = e.mg && self.gezogen >= 1.0 && self.laden.is_none();
        self.zielen = clamp(self.zielen + if will { DT } else { -DT } / anlegen, 0.0, 1.0);
        // ---- the way to fire, reloading
        let k = self.hand.unwrap_or(0) as usize;
        if e.arbeit && self.gezogen >= 1.0 {
            if let Some(f) = self.faecher[k].as_mut() {
                f.art = (f.art + 1) % w.feuer.len();
            }
        }
        let kugel = patrone(w);
        if let Some(f) = self.faecher[k].filter(|_| self.bereit() && (e.zuruecksetzen || e.nachladen) && kugel.is_some()) {
            if f.vorrat > 0 && f.magazin < w.magazin {
                let leer = !f.lauf && !w.gurt;
                self.laden = Some(Laden { seit: 0.0, dauer: w.nachladen[usize::from(leer)], leer });
            }
        }
        if let Some(l) = self.laden.as_mut() {
            l.seit += DT;
            if l.seit >= l.dauer {
                let leer = l.leer;
                self.laden = None;
                if let Some(f) = self.faecher[k].as_mut() {
                    // (what was left in the old magazine goes back into the pouch, a full one comes out of it)
                    let alle = f.vorrat + f.magazin;
                    f.magazin = w.magazin.min(alle);
                    f.vorrat = alle - f.magazin;
                    if leer && f.magazin > 0 {
                        (f.magazin, f.lauf) = (f.magazin - 1, true);
                    }
                }
            }
        }
        // ---- the trigger
        let druck = e.feuer || e.halten && !self.abzug;
        let halten = e.halten || e.feuer;
        self.abzug = e.halten;
        let Some(f) = self.faecher[k].filter(|f| f.art > 0 && self.bereit() && kugel.is_some()) else { return None };
        let dauer = w.feuer[f.art] == "dauer";
        if !(if dauer { halten } else { druck }) {
            return None;
        }
        let hat = if w.gurt { f.magazin > 0 } else { f.lauf };
        if !hat {
            if druck {
                self.klicks += 1;
            }
            return None;
        }
        if self.bereit > 0.0 {
            return None;
        }
        // ---- a shot
        let fach = self.faecher[k].as_mut()?;
        if w.gurt {
            fach.magazin -= 1;
        } else if fach.magazin > 0 {
            fach.magazin -= 1;
        } else {
            fach.lauf = false;
        }
        self.bereit += if w.kadenz > 0.0 { 60.0 / w.kadenz } else { 1.0 };
        self.seit = 0.0;
        self.schuesse += 1;
        // (the MG5's belt has every fifth a tracer, an assault rifle's magazine its last three)
        self.leucht = if w.gurt { self.schuesse.is_multiple_of(5) } else { w.kaliber.starts_with("5,56") && fach.geladen() < 3 };
        self.hitze = (self.hitze + HITZE).min(HITZE_MAX);
        Some(self.schuesse)
    }

    /// the kick of the shot just fired: the view goes up and a little aside (its dice: the shot's number) -> what stays in the view [right, up]
    pub fn stoss(&mut self, w: &Handwaffe, nr: u32) -> [f64; 2] {
        let k = Schuetze::rueckstoss(w);
        let seite = (Pcg32::derive(0x7275_6563_6B, nr as u64).f64() - 0.5) * 0.8;
        // (a critically damped spring thrown with this speed comes as far as the kick at its highest: v / (omega e))
        let v = RUECK_OMEGA * core::f64::consts::E * (1.0 - RUECK_BLEIBT);
        self.rueck_v[0] += k * seite * v;
        self.rueck_v[1] += k * v;
        [k * seite * RUECK_BLEIBT, k * RUECK_BLEIBT]
    }

    /// where each joint of the weapon in the hands stands now (its file's order, degrees or metres; beyond `bis` + WEG: out of sight)
    pub fn gelenke(&self) -> Vec<f64> {
        let (Some(w), Some(f)) = (self.waffe(), self.fach()) else { return Vec::new() };
        let zyklus = if w.kadenz > 0.0 { (60.0 / w.kadenz).min(VERSCHLUSS) } else { VERSCHLUSS };
        // (0 .. 1 .. 0 over a cycle after the shot)
        let hin_her = if self.seit < zyklus { sin(core::f64::consts::PI * self.seit / zyklus) } else { 0.0 };
        let phase = self.laden.map(|l| l.seit / l.dauer);
        // (a value between two points of a reload: 0 before a, 1 after b)
        let rampe = |a: f64, b: f64| phase.map_or(0.0, |p| clamp((p - a) / (b - a), 0.0, 1.0));
        let offen = !w.gurt && !f.lauf && f.magazin == 0 && patrone(w).is_some();
        w.gelenke
            .iter()
            .map(|g| match g.name.as_str() {
                // (empty, a closed bolt stays back on its catch until the charging handle lets it go)
                "verschluss" if offen || self.laden.is_some_and(|l| l.leer) => g.bis * (1.0 - rampe(0.82, 0.9)),
                "verschluss" => g.bis * hin_her,
                "fang" if offen => g.bis,
                "abzug" => if self.abzug && self.bereit() { g.bis } else { 0.0 },
                "sicherung" => w.sicherung.get(f.art).copied().unwrap_or(0.0),
                "ladehebel" if self.laden.is_some_and(|l| l.leer || w.gurt) => g.bis * (rampe(0.72, 0.8) - rampe(0.82, 0.88)),
                // (out of its well, away below, a full one from below up into it)
                "magazin" if phase.is_some() => {
                    let raus = rampe(0.05, 0.3);
                    let rein = rampe(0.45, 0.68);
                    if raus < 1.0 { (g.bis + WEG) * raus * raus } else if rein > 0.0 { (g.bis + WEG) * (1.0 - rein) * (1.0 - rein) } else { g.bis + 2.0 * WEG }
                }
                "deckel" => g.bis * (rampe(0.0, 0.15) - rampe(0.7, 0.82)),
                // (the belt: one pitch on with each shot; the old one out and the new one in while the cover is up)
                "gurt" => {
                    let weg = match phase {
                        Some(p) => p < 0.62 && (p > 0.18 || f.magazin == 0),
                        None => f.magazin == 0,
                    };
                    if weg { g.bis + 2.0 * WEG } else { g.bis * hin_her }
                }
                // (the HK69A1's leaf sight comes up to the eye)
                "visier" if w.datei == "hk69a1" => g.bis * self.zielen,
                _ => 0.0,
            })
            .collect()
    }
}

impl Spiel {
    /// (military wave 2) the player carries the weapons chosen on the military home screen (their files' names, "" for none)
    pub fn bewaffnen(&mut self, haupt: &str, zweit: &str) -> Result<(), alloc::string::String> {
        self.schuetze = Some(Schuetze::neu(Arc::new(Handwaffe::alle()?), [haupt, zweit]));
        Ok(())
    }

    /// how steady the player holds his weapon.  THE PLACE FOR THE STANCE (claude/mil2-soldat: Shift crouches, Z goes prone): there it
    /// returns less for crouching and lying (the spread and the sway, say 0.75 and 0.6 crouching, 0.5 and 0.35 prone); standing is 1
    pub fn ruhe(&self) -> Ruhe {
        // (eased through a change of stance as the head is)
        Ruhe { streuung: self.haltung.zwischen(&RUHE_STREUUNG), schwanken: self.haltung.zwischen(&RUHE_SCHWANKEN) }
    }

    /// the eye over the feet (the stance lowers it: the same place as `ruhe`)
    pub fn augenhoehe(&self) -> f64 {
        AUGE + (self.haltung.kopf() - crate::spiel::KOPF)
    }

    /// a weapon is in the player's hands (or comes up, or goes away)
    pub fn bewaffnet(&self) -> bool {
        self.modus == Modus::ZuFuss && self.schuetze.as_ref().is_some_and(|s| s.hand.is_some())
    }

    /// the camera is the eye: a weapon in the hands, unless the player chose the view over the shoulder (F3) and does not aim
    pub fn ich_sicht(&self) -> bool {
        self.bewaffnet() && self.schirm.is_none() && self.schuetze.as_ref().is_some_and(|s| s.ich || s.zielen > 0.0)
    }

    /// the eye in first person
    pub fn auge(&self) -> Vec3 {
        let (s, c) = sincos(self.kamera.yaw);
        let auge = self.figur.position + Vec3::new(-s * AUGE_VOR, self.augenhoehe(), -c * AUGE_VOR);
        // (lying, the head is before the place where the body lies, along the body)
        let liegt = self.haltung.zwischen(&[0.0, 0.0, 1.0]);
        if liegt > 0.0 {
            let (s, c) = sincos(self.gier);
            return auge + Vec3::new(-s, 0.0, -c) * (AUGE_LIEGEND * liegt);
        }
        auge
    }

    /// how far the weapon turns the view now [right, up] (rad)
    pub fn blick_versatz(&self) -> [f64; 2] {
        self.schuetze.as_ref().filter(|_| self.modus == Modus::ZuFuss).map_or([0.0; 2], |s| s.versatz(s.schwanken(self.takt as f64, self.ruhe(), self.tempo())))
    }

    /// the field of view through the sight (radians; `feld` the game's): narrower as the weapon comes up to the eye
    pub fn blickfeld_zielen(&self, feld: f64) -> f64 {
        let Some(s) = self.schuetze.as_ref().filter(|_| self.bewaffnet()) else { return feld };
        let mal = s.waffe().and_then(|w| w.visiere.get(s.visier)).map_or(1.0, |v| v.vergroesserung);
        feld / (1.0 + (mal - 1.0) * s.zielen * s.zielen)
    }

    /// (3c) the weapons' tick: the slots, the sight, reloading, the trigger; a shot flies with the fight's shells
    pub(crate) fn schuetze_tick(&mut self, e: &Eingabe) {
        let Some(mut sch) = self.schuetze.take() else { return };
        let zu_fuss = self.modus == Modus::ZuFuss && self.schirm.is_none();
        let vorher = sch.hand.is_some();
        let lud = sch.laden.is_some();
        let nr = sch.tick(e, zu_fuss);
        // (a new magazine, a new belt: heard as the vehicles' new belt)
        if sch.laden.is_some() && !lud {
            self.laute.push(crate::umfeld::Laut { art: crate::umfeld::LautArt::Gurt, ort: self.auge() });
        }
        // (the body faces the view while it holds a weapon (lying it turns to it as fast as haltung.rs lets it); the view's limits
        // widen as the eye is its own)
        if sch.hand.is_some() && zu_fuss && self.haltung.haltung != crate::haltung::Haltung::Liegen && !self.haltung.legt_sich() {
            self.gier = self.kamera.yaw;
        }
        if vorher != sch.hand.is_some() {
            (self.kamera.pitch_min, self.kamera.pitch_max) = if sch.hand.is_some() { (-1.35, 1.2) } else { (crate::kamera::NICK_MIN, crate::kamera::NICK_MAX) };
            self.kamera.pitch = clamp(self.kamera.pitch, self.kamera.pitch_min, self.kamera.pitch_max);
        }
        if let (Some(nr), Some(w)) = (nr, sch.waffe().cloned()) {
            let ruhe = self.ruhe();
            let tempo = self.tempo();
            let schw = sch.schwanken(self.takt as f64, ruhe, tempo);
            // (the line: the view with the recoil and the whole sway; from the hip the weapon sways beside the view)
            let v = [sch.rueck[0] + schw[0], sch.rueck[1] + schw[1]];
            let (fwd, rechts, _) = game::camera::basis(self.kamera.yaw - v[0], self.kamera.pitch + v[1]);
            let (ort, mut d) = if self.ich_sicht_mit(&sch) {
                let o = self.auge();
                (o + fwd * 0.3, fwd)
            } else {
                // (over the shoulder: from the head to what the camera's middle looks at)
                let kopf = self.figur.position + Vec3::new(0.0, crate::spiel::KOPF, 0.0);
                let auge = self.kamera.target - game::camera::basis(self.kamera.yaw, self.kamera.pitch).0 * self.kamera_abstand;
                let filter = Filter::mask(EBENE_WELT | EBENE_AUTO | EBENE_PANZER);
                let weit = self.sim.world().ray_cast(auge, fwd, ZIELWEITE, &filter).map_or(ZIELWEITE, |(_, h)| h.t);
                let p = auge + fwd * weit;
                let d = (p - kopf).normalize_or_zero();
                (kopf + d * 0.4, d)
            };
            let (kugel, _, anschuss) = patrone(&w).unwrap_or((PATRONE_556, 0.0, 300.0));
            // (lifted by the angle at which the bullet falls back onto the sight's line at the zero)
            let hoch = (Vec3::Y - d * d.y).normalize_or_zero();
            d = (d + hoch * (9.81 * anschuss / (2.0 * w.v0 * w.v0))).normalize_or_zero();
            // (scattered within its cone: the dice of the shot's number)
            let kegel = sch.streuung(ruhe, tempo);
            let mut wurf = Pcg32::derive(0x7363_6875_7373, nr as u64);
            let (r, a) = (kegel * sqrt(wurf.f64()), core::f64::consts::TAU * wurf.f64());
            let (sa, ca) = sincos(a);
            let quer = d.cross(Vec3::Y).normalize_or_zero();
            let quer = if quer == Vec3::ZERO { rechts } else { quer };
            let auf = quer.cross(d);
            d = (d + quer * (r * ca) + auf * (r * sa)).normalize_or_zero();
            let leucht = sch.leucht;
            let bleibt = sch.stoss(&w, nr);
            self.kamera.yaw = game::camera::wrap_angle(self.kamera.yaw - bleibt[0]);
            self.kamera.pitch = clamp(self.kamera.pitch + bleibt[1], self.kamera.pitch_min, self.kamera.pitch_max);
            if self.gefecht.is_none() {
                self.gefecht_anlegen();
            }
            if let Some(g) = self.gefecht.as_mut() {
                g.abfeuern(Waffe { v0: w.v0, ..kugel }, ort, d * w.v0, leucht);
            }
            self.laute.push(crate::umfeld::Laut { art: crate::umfeld::LautArt::Mg, ort });
        }
        // (the soldier's picture: the weapon in his hands (soldat::WAFFEN) and whether it is at the eye)
        self.soldat_waffe = sch.hand.and(sch.waffe()).filter(|_| zu_fuss).and_then(|w| crate::soldat::waffe_nr(w.datei));
        self.soldat_zielt = zu_fuss && sch.zielen > 0.5;
        self.schuetze = Some(sch);
    }

    /// ich_sicht while the weapons are taken out of the game for their tick
    fn ich_sicht_mit(&self, s: &Schuetze) -> bool {
        self.modus == Modus::ZuFuss && self.schirm.is_none() && s.hand.is_some() && (s.ich || s.zielen > 0.0)
    }

    /// the yaw and pitch of the line from the eye to a point (scripts and tests: aiming at something)
    pub fn ziel_auf(&self, p: Vec3) -> (f64, f64) {
        let d = p - self.auge();
        (atan2(-d.x, -d.z), atan2(d.y, sqrt(d.x * d.x + d.z * d.z)))
    }
}

// tieflader -- (Munster) the heavy transporter: a tractor and a low-loader for what does not drive to the range on its own tracks
// (content/fahrzeuge/FAHRZEUG.md, "Der Tieflader"; t_tieflader.rs).  Nothing here knows a certain vehicle: whose file has a TIEFBETT carries,
// whose file has WINDEN pulls.  How the two hang together, how the trailer rolls: anhaenger.rs
//
//   Tiefbett      what its file says of it: the deck, the ramps, the eyes for the chains, the neck
//   Nein          why a vehicle does not go on it: the hint for its driver
//   Lader         a low-loader's state (Panzer::tief): its bodies, its ramps, whether it is held, who is tied down on it
//   Unterlage     what a vehicle stands on that drives itself: its wheels roll on that and push it back
//   Winde         a rope from the tractor over the neck to something that does not drive by itself
//   impl Gefecht  the keys (rampen, festzurren, winde_taste) and the ticks: before the physics' step, after it, the pull of the winches
//
// The deck, both ramps with their feet and the neck are bodies of their own that go along with the trailer: they carry wheels and tracks (which feel
// their way with rays) and stop hulls.  While the ramps are not up, trailer and tractor are held where they stand: nothing creeps away while
// somebody drives up.
//
// Loose on the deck a vehicle stands there by its weight alone: in a full brake or a tight bend it slides.  Tied down it is a part of the trailer:
// the trailer has its mass (Simulation::set_mass), leans and brakes with it, and what bumps into it bumps the trailer.

use alloc::string::String;
use alloc::vec::Vec;
use alloc::format;

use physics::math::{atan2, clamp, sincos, sqrt};
use physics::{BodyId, Filter, Iso, MassProps, RigidBody, Shape, Simulation, Vec3};

use crate::bauart::{Bauart, Gelenk, Gruppe, ACHSEN};
use crate::daten::Daten;
use crate::gefecht::Gefecht;
use crate::panzer::{dreh, gelenk_iso, hin, Befehl, Panzer, VORN};
use crate::spiel::DT;
use crate::umfeld::{Laut, LautArt};
use crate::welt::{EBENE_AUTO, EBENE_DECK, EBENE_HALS, EBENE_LADUNG, EBENE_PANZER, EBENE_TUER, EBENE_WELT};

const PI: f64 = core::f64::consts::PI;

/// a low-loader's deck, ramps and eyes in the model's frame (it is pulled towards -z, one drives up from +z)
#[derive(Clone, Debug)]
pub struct Tiefbett {
    /// the deck: how high, from z to z, half its width, what it carries (kg); so much lower it lies as a wreck
    pub hoehe: f64,
    pub von: f64,
    pub bis: f64,
    pub halb: f64,
    pub traegt: f64,
    pub sinkt: f64,
    /// a ramp up to its knee, its foot, from x to x (to each side), how thick
    pub lang: f64,
    pub fuss: f64,
    pub rampe: [f64; 2],
    pub dick: f64,
    /// their joints: both ramps, both feet
    pub gelenke: [usize; 4],
    /// the eyes at the deck's edge: how far out, how high, at which z; the rollers the winches' ropes run over
    pub zurr: [f64; 2],
    pub zurr_z: Vec<f64>,
    pub rollen: Vec<Vec3>,
    /// the neck: its top, from z to z, half its width, its underside
    pub hals: [f64; 5],
}

/// why a vehicle does not go on it: what it has, what is allowed (kg, m)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Nein {
    Schwer(f64, f64),
    /// it would go alone, but not with what stands there already: what it weighs, what is left
    Voll(f64, f64),
    Breit(f64, f64),
    Lang(f64, f64),
    /// an aircraft
    Fliegt,
    /// two cars with a joint (glied.rs)
    Gelenk,
}

/// a low-loader's state
#[derive(Clone, Debug, Default)]
pub struct Lader {
    /// the deck, both ramps, both feet, the neck
    koerper: Vec<BodyId>,
    /// the ramps are to lie on the ground; how far each turns for that (radians)
    pub unten: bool,
    winkel: [f64; 2],
    /// held where it stands: its ramps are not up; at rest (anhaenger.rs: `rollen`)
    pub fest: bool,
    pub(crate) haelt: bool,
    /// what stands on it without chains (kg)
    pub lose: f64,
    /// how far its axles steer (radians; each its share, Bauart::lenken)
    pub(crate) lenk: f64,
    /// its mass without a load; who is tied down, how each moved before the step
    eigen: Option<MassProps>,
    pub geladen: Vec<usize>,
    vorher: Vec<(Vec3, Vec3)>,
    /// their chains in its frame: from the load to the eye
    pub ketten: Vec<[Vec3; 2]>,
    /// where what stands loose on it had come to rest (in its frame); how long the train has stood (ticks)
    anker: Vec<(usize, Vec3)>,
    steht: u32,
    /// told not to drive off with the ramps down, with something loose on it
    gemahnt: u64,
    gewarnt: bool,
}

/// what a vehicle stands on that drives itself
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unterlage {
    pub deck: BodyId,
    pub traeger: BodyId,
    /// the share of a push that moves the vehicle rather than what it stands on
    pub mit: f64,
    /// how it is drawn back to where it stood: rubber on wood holds until it slides (m/s, the world's)
    pub zieht: Vec3,
}

/// a rope from the tractor's winches over the neck to a vehicle
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Winde {
    pub zug: usize,
    pub auf: usize,
    pub last: usize,
    /// which of its ends the rope holds: 1 its front, -1 its back
    pub ende: f64,
    /// they turn: 1 they pull it up, -1 they let it down again, 0 they stand
    pub laeuft: f64,
    /// how long it has not come on (s); it has been seen before the ramps
    klemmt: f64,
    davor: bool,
}

/// what the keys do now at a low-loader (the hints: slt_hud.rs)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bereit {
    pub auf: usize,
    /// the ramps: lying, on their way
    pub liegen: bool,
    pub bewegt: bool,
    /// how many stand on it, how many of them are tied down; all of it together (kg)
    pub drauf: usize,
    pub fest: usize,
    pub kg: f64,
    /// there is something to tie down now
    pub zurrt: bool,
}

/// how far from the deck's height a vehicle's ground is that stands on it, how far over the edges its middle may be (m)
const NAHE: f64 = 0.45;
/// rubber and steel on a wooden deck: what holds a loose vehicle there while the deck moves (a share of its weight)
pub const LOSE_HAELT: f64 = 0.30;
/// from this bend on the driver takes his wheel back, by so much at most (radians)
const ENG: [f64; 2] = [0.38, 0.75];
const ENGER: f64 = 0.55;
/// so far what stands loose gives before it slides (m)
const HAFTET: f64 = 0.03;
/// from this speed on nothing is tied down, let go, no ramp comes down (m/s)
const STEHT: f64 = 0.35;
/// the outer edge of a track may stand so far over the deck's
const UEBERSTAND: f64 = 0.15;
/// room before and behind a load on the deck, between two
const LUFT: f64 = 0.12;
const DAZWISCHEN: f64 = 0.30;
/// up and down the ramps nobody drives faster (m/s)
const RAMPENTEMPO: f64 = 2.2;
/// the winches: how fast (m/s), how hard (N), how far the rope goes (m)
const SEIL_TEMPO: f64 = 0.55;
const SEIL_KRAFT: f64 = 4.0e5;
const SEIL_LANG: f64 = 34.0;
/// where a load stands best: a little ahead of the axles' middle, some of it on the saddle (z)
pub const MITTE: f64 = -0.40;
/// how far askew and beside the axis something may come before the ramps (radians, m)
const SCHRAEG: f64 = 0.105;
const DANEBEN: f64 = 0.26;
/// the ramps' angle (radians): from a rise behind it to a hollow
const WINKEL: [f64; 2] = [1.62, 2.02];
/// a saddle lets the trailer lean this much against the tractor (radians)
pub(crate) const SATTEL_DREHT: f64 = 0.23;
/// so near the pin has to be to the saddle: over the ground, in height (m)
pub(crate) const SATTEL_REICHT: [f64; 2] = [0.80, 0.70];

fn flach(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}

impl Tiefbett {
    pub fn lesen(d: &Daten, gelenke: &[Gelenk]) -> Result<Option<Tiefbett>, String> {
        let Some(t) = d.get("TIEFBETT") else { return Ok(None) };
        let feld = |n: &str, k: &str| d.get(n).and_then(|f| f.get(k)).and_then(|v| v.zahl()).ok_or_else(|| format!("{n}: {k} fehlt"));
        let mut g = [0; 4];
        for (k, n) in g.iter_mut().zip(["rampe l", "rampe r", "fuss l", "fuss r"]) {
            *k = gelenke.iter().position(|g| g.name == n).ok_or_else(|| format!("TIEFBETT: das Gelenk {n} fehlt"))?;
        }
        let zurr_z: Vec<f64> = d.get("ZURR_Z").and_then(|v| v.liste()).unwrap_or(&[]).iter().filter_map(|v| v.zahl()).collect();
        if zurr_z.len() < 2 {
            return Err(String::from("ZURR_Z: wenigstens zwei Ösen je Seite"));
        }
        let rollen = d.get("ROLLEN_SEIL").and_then(|v| v.liste()).unwrap_or(&[]).iter().filter_map(|v| v.zahlen::<3>()).map(|a| Vec3::new(a[0], a[1], a[2])).collect();
        let z = |k: &str| t.get(k).and_then(|v| v.zahl()).ok_or_else(|| format!("TIEFBETT: {k} fehlt"));
        Ok(Some(Tiefbett {
            hoehe: z("hoehe")?,
            von: z("von")?,
            bis: z("bis")?,
            halb: z("halb")?,
            traegt: z("traegt")?,
            sinkt: z("sinkt")?,
            lang: feld("RAMPEN", "lang")?,
            fuss: feld("RAMPEN", "fuss")?,
            rampe: [feld("RAMPEN", "von")?, feld("RAMPEN", "bis")?],
            dick: feld("RAMPEN", "dick")?,
            gelenke: g,
            zurr: [feld("ZURR", "x")?, feld("ZURR", "y")?],
            zurr_z,
            rollen,
            hals: [feld("HALS", "hoehe")?, feld("HALS", "von")?, feld("HALS", "bis")?, feld("HALS", "halb")?, feld("HALS", "unten")?],
        }))
    }

    /// how long a vehicle may be
    pub fn laenge(&self) -> f64 {
        self.bis - self.von - LUFT
    }

    /// what keeps a vehicle of this weight off it, `drauf` kg being on it (None: it goes)
    pub fn grund(&self, b: &Bauart, kg: f64, drauf: f64) -> Option<Nein> {
        let aussen = b.spur_je.iter().fold(0.0, |m: f64, x| m.max(x.abs())) + 0.5 * b.breite;
        let darf = self.halb + UEBERSTAND;
        if b.luft.is_some() {
            Some(Nein::Fliegt)
        } else if b.glied.is_some() || b.nachlaeufer() {
            Some(Nein::Gelenk)
        } else if kg > self.traegt {
            Some(Nein::Schwer(kg, self.traegt))
        } else if aussen > darf || b.halb.x > darf + 0.35 {
            Some(Nein::Breit(2.0 * aussen.max(b.halb.x), 2.0 * if aussen > darf { darf } else { darf + 0.35 }))
        } else if 2.0 * b.halb.z > self.laenge() {
            Some(Nein::Lang(2.0 * b.halb.z, self.laenge()))
        } else if drauf + kg > self.traegt {
            Some(Nein::Voll(kg, self.traegt - drauf))
        } else {
            None
        }
    }
}

/// two and more masses in the same frame as one
fn zusammen(teile: &[MassProps]) -> Option<MassProps> {
    let m: f64 = teile.iter().map(|t| t.mass).sum();
    let c = teile.iter().fold(Vec3::ZERO, |s, t| s + t.center * t.mass) * (1.0 / m);
    let i = teile.iter().map(|t| t.inertia_about(c)).reduce(|a, b| a.add(&b))?;
    Some(MassProps::new(m, c, i))
}

/// where a rope or a chain holds a hull: low at its front or back, on the armour itself (its box is longer than what is low on it)
fn oese_am_rumpf(b: &Bauart, x: f64, ende: f64) -> Vec3 {
    let y = (b.mitte.y - b.halb.y + 0.30).max(0.70);
    let von = Vec3::new(x, y, b.mitte.z + ende * (b.halb.z + 0.5));
    let r = Vec3::new(0.0, 0.0, -ende);
    let t = b.koerper.iter().filter(|k| k.gruppe == Gruppe::Wanne).filter_map(|k| k.strahl(von, r)).map(|d| d.ein).fold(f64::INFINITY, f64::min);
    von + r * if t < 0.5 * b.halb.z { t } else { 0.55 }
}

/// how a saddle's load goes on the axles that carry it: the springs of the two beside the pin are so much stiffer (1: nothing on it)
pub(crate) fn unter_dem_sattel(b: &Bauart, last: f64) -> [f64; ACHSEN] {
    let mut f = [1.0; ACHSEN];
    let (Some(h), true) = (b.haken, last > 0.0 && b.n() > 1) else { return f };
    let n = b.n();
    // (the pin lies between the last two or behind them)
    let (v, z) = (n - 2, h.z);
    let u = clamp((b.achsen[v] - z) / (b.achsen[v] - b.achsen[n - 1]), 0.0, 1.0);
    let je = b.w.masse * 9.81 / n as f64;
    f[v] = 1.0 + last * (1.0 - u) / (je * b.feder_je[v]);
    f[n - 1] = 1.0 + last * u / (je * b.feder_je[n - 1]);
    f
}

impl Panzer {
    pub(crate) fn lader_neu(b: &Bauart) -> Option<alloc::boxed::Box<Lader>> {
        b.tiefbett.as_ref().map(|_| Default::default())
    }

    /// a low-loader's own bodies out of the world
    pub(crate) fn lader_weg(&self, sim: &mut Simulation) {
        for &id in self.tief.iter().flat_map(|t| &t.koerper) {
            sim.remove(id);
        }
    }

    /// its ramps all the way up
    pub fn rampen_oben(&self) -> bool {
        self.bau.tiefbett.as_ref().is_none_or(|t| t.gelenke.iter().all(|&k| self.gelenke[k] == 0.0))
    }

    /// its ramps on the ground
    pub fn rampen_liegen(&self) -> bool {
        let (Some(b), Some(t)) = (&self.bau.tiefbett, &self.tief) else { return false };
        t.unten && (0..2).all(|s| self.gelenke[b.gelenke[s]] == t.winkel[s] && self.gelenke[b.gelenke[2 + s]] == PI)
    }

    /// how fast what it stands on moves there, where that drives itself
    pub(crate) fn boden_tempo(&self, sim: &Simulation, wer: Option<BodyId>, p: Vec3) -> Vec3 {
        self.unterlage.filter(|u| wer.is_none_or(|w| w == u.deck)).and_then(|u| sim.velocity_at(u.traeger, p)).unwrap_or(Vec3::ZERO)
    }

    /// tied down on a low-loader: who sits in it looks round and changes his seat, it does not drive
    pub(crate) fn mitfahren(&mut self, b: Option<&Befehl>) {
        self.laute.clear();
        self.sagt = None;
        self.setzen(b);
        self.arbeitet = false;
        self.kuppelt = false;
        let b = b.map(|_| Befehl { bremse: true, ..Befehl::default() });
        self.fahrt = 0.0;
        self.lenken(b.as_ref(), 0.0);
        self.fahrt = 0.0;
        for k in self.ketten.iter_mut() {
            k.tempo = 0.0;
        }
        self.luke_tick(b.is_some());
    }

    /// before the step: its ramps on their way; where each has to lie for that
    fn rampen_tick(&mut self, sim: &Simulation, l: &Iso) {
        let b = self.bau.clone();
        let (Some(bett), Some(t)) = (&b.tiefbett, self.tief.as_mut()) else { return };
        for s in 0..2 {
            let (k, f) = (bett.gelenke[s], bett.gelenke[2 + s]);
            if t.unten && self.gelenke[k] == 0.0 {
                t.winkel[s] = rampenwinkel(sim, &b, bett, l, k);
            }
            let (w, u) = if t.unten { (t.winkel[s], PI) } else { (0.0, 0.0) };
            // (the foot is out before the ramp lies, and folds back once it is off the ground)
            self.gelenke[k] = hin(self.gelenke[k], w, b.gelenke[k].tempo * DT);
            self.gelenke[f] = hin(self.gelenke[f], u, b.gelenke[f].tempo * DT);
        }
    }

    /// after the step: its deck, ramps and neck where the trailer is now, as fast as that
    fn deck_folgen(&mut self, sim: &mut Simulation) {
        let b = self.bau.clone();
        let Some(bett) = &b.tiefbett else { return };
        let (l, aus) = (self.lage(sim), self.zerstoert());
        let (liegt, oben) = (if aus { bett.hoehe - bett.sinkt } else { bett.hoehe }, self.rampen_oben());
        let Some(t) = self.tief.as_mut() else { return };
        // (as a wreck it lies low: its underside stays above where the trailer's own wheels feel for the ground from)
        const DICK: f64 = 0.05;
        let r = 0.5 * (bett.rampe[1] - bett.rampe[0]);
        // (a ramp's roadway is its -z side, its foot's the +z side: they lie flat behind each other when it is down)
        let bahn = bett.dick + 0.0055;
        let mut teile = alloc::vec![
            (Iso::at(Vec3::new(0.0, liegt - DICK, 0.5 * (bett.von + bett.bis))), Vec3::new(bett.halb, DICK, 0.5 * (bett.bis - bett.von)), EBENE_DECK),
        ];
        let ebene = if oben { EBENE_HALS } else { EBENE_DECK };
        for s in 0..2 {
            let i = gelenk_iso(&b, &Iso::IDENTITY, 0.0, 0.0, &self.gelenke, bett.gelenke[s]);
            teile.push((i.mul(&Iso::at(Vec3::new(0.0, 0.5 * bett.lang, 0.5 * bett.dick - bahn))), Vec3::new(r, 0.5 * bett.lang, 0.5 * bett.dick), ebene));
        }
        for s in 0..2 {
            let i = gelenk_iso(&b, &Iso::IDENTITY, 0.0, 0.0, &self.gelenke, bett.gelenke[2 + s]);
            teile.push((i.mul(&Iso::at(Vec3::new(0.0, -0.5 * bett.fuss, 0.196 - 0.5 * bett.dick))), Vec3::new(r, 0.5 * bett.fuss, 0.5 * bett.dick), ebene));
        }
        let [hoch, von, bis, halb, unten] = bett.hals;
        teile.push((Iso::at(Vec3::new(0.0, 0.5 * (hoch + unten), 0.5 * (von + bis))), Vec3::new(halb, 0.5 * (hoch - unten), 0.5 * (bis - von)), EBENE_HALS));
        let (v, w) = if t.haelt { (Vec3::ZERO, Vec3::ZERO) } else { sim.velocity(self.koerper).unwrap_or((Vec3::ZERO, Vec3::ZERO)) };
        let mitte = sim.state(self.koerper).map_or(l.pos, |s| s.center);
        for (n, (rel, halb, ebene)) in teile.into_iter().enumerate() {
            let at = l.mul(&rel);
            let Some(&id) = t.koerper.get(n) else {
                let k = RigidBody::kinematic(Shape::cuboid(halb), at).with_layers(ebene, EBENE_PANZER | EBENE_LADUNG);
                t.koerper.extend(sim.add(k));
                continue;
            };
            // (what stands on it sleeps on while nothing moves)
            if sim.iso(id).is_none_or(|a| (a.pos - at.pos).length() > 1e-5 || a.rot.dot(at.rot).abs() < 1.0 - 1e-12) {
                sim.set_iso(id, at);
            }
            if sim.world().body(id).is_some_and(|b| b.layers != ebene) {
                sim.set_layers(id, ebene, EBENE_PANZER | EBENE_LADUNG);
            }
            let v = v + w.cross(at.pos - mitte);
            if sim.velocity(id).is_some_and(|a| (a.0 - v).length() > 1e-6 || (a.1 - w).length() > 1e-7) {
                sim.set_velocity(id, v, w);
            }
        }
    }
}

/// how far a ramp has to turn until the end of its foot's roadway lies on the ground
fn rampenwinkel(sim: &Simulation, b: &Bauart, bett: &Tiefbett, l: &Iso, k: usize) -> f64 {
    let g = &b.gelenke[k];
    let (lang, dick) = (bett.lang + bett.fuss, bett.dick + 0.0055);
    let mut w = g.bis;
    for _ in 0..5 {
        let (s, c) = sincos(w);
        // (the end of the roadway in the model's frame, a finger's breadth over the ground)
        let q = g.ort + Vec3::new(0.0, lang * c + dick * s, lang * s - dick * c);
        let o = l.transform_point(q);
        let Some((_, h)) = sim.world().ray_cast(o + Vec3::Y * 2.0, -Vec3::Y, 6.0, &Filter::mask(EBENE_WELT)) else { break };
        let luft = o.y - h.point.y - 0.02;
        w = clamp(w + luft / lang, WINKEL[0], WINKEL[1]);
    }
    w
}

impl Gefecht {
    /// the low-loader on a tractor's saddle; the tractor of a low-loader
    pub fn auflieger(&self, i: usize) -> Option<usize> {
        self.am_haken(i).filter(|&k| self.panzer[k].tief.is_some() && self.panzer[k].zug.as_ref().is_some_and(|z| z.haengt()))
    }

    fn zugmaschine(&self, k: usize) -> Option<usize> {
        self.panzer[k].zug.as_ref().filter(|z| z.haengt()).and_then(|z| z.an).filter(|&i| !self.panzer[i].bau.winden.is_empty())
    }

    /// where a vehicle stands on a low-loader's deck: its frame in the trailer's (None: not there)
    pub fn auf_dem_deck(&self, sim: &Simulation, i: usize, k: usize) -> Option<Iso> {
        let (p, t) = (self.panzer.get(i)?, self.panzer.get(k)?);
        let b = t.bau.tiefbett.as_ref().filter(|_| i != k && p.bau.tiefbett.is_none() && self.gespann(k) != Some(i))?;
        let (a, l) = (p.lage(sim), t.lage(sim));
        if (a.pos - l.pos).length() > 12.0 {
            return None;
        }
        let rel = l.inv_mul(&a);
        let m = rel.transform_point(Vec3::new(p.bau.mitte.x, 0.0, p.bau.mitte.z));
        let hoch = if t.zerstoert() { b.hoehe - b.sinkt } else { b.hoehe };
        (m.x.abs() < b.halb && m.z > b.von - 0.4 && m.z < b.bis + 0.3 && (m.y - hoch).abs() < NAHE && rel.rot.rotate(Vec3::Y).y > 0.88).then_some(rel)
    }

    /// the low-loader a vehicle stands on or is tied down to
    pub fn traegt_mich(&self, sim: &Simulation, i: usize) -> Option<usize> {
        let p = self.panzer.get(i)?;
        if let Some((k, _)) = p.fracht {
            return self.panzer[k].tief.is_some().then_some(k);
        }
        (0..self.panzer.len()).find(|&k| self.panzer[k].tief.is_some() && self.auf_dem_deck(sim, i, k).is_some())
    }

    /// somebody's low-loader for the keys: the one behind his tractor, the one he has chosen, the one he stands on
    pub fn mein_tieflader(&self, sim: &Simulation) -> Option<usize> {
        let i = self.mein;
        let p = self.panzer.get(i)?;
        if p.tief.is_some() { Some(i) } else { self.auflieger(i).or_else(|| self.traegt_mich(sim, i)) }
    }

    /// ... the one beside whoever is on foot (or on its deck)
    pub fn neben_dem_tieflader(&self, sim: &Simulation, ort: Vec3) -> Option<usize> {
        self.panzer.iter().position(|p| {
            let Some(b) = &p.bau.tiefbett else { return false };
            let a = p.lage(sim).inverse_transform_point(ort);
            !p.zerstoert() && a.x.abs() < b.halb + 2.2 && a.z > b.hals[1] && a.z < b.bis + b.lang + b.fuss + 1.5 && a.y > -1.5 && a.y < 3.5
        })
    }

    fn langsam(&self, sim: &Simulation, k: usize) -> bool {
        sim.velocity(self.panzer[k].koerper).is_none_or(|v| v.0.length() < STEHT)
    }

    /// whether the wheels or tracks of one all stand on the deck and its hull goes between the neck and the ramps
    fn ganz_drauf(&self, b: &Tiefbett, i: usize, rel: &Iso) -> bool {
        let p = &self.panzer[i].bau;
        let raeder = [p.achsen[0], p.achsen[p.n() - 1]].into_iter().zip([p.spur_je[0], p.spur_je[p.n() - 1]]).flat_map(|(z, x)| [Vec3::new(x, 0.0, z), Vec3::new(-x, 0.0, z)]);
        let ecken = [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)].map(|(x, z)| rel.transform_point(p.mitte + Vec3::new(0.9 * x * p.halb.x, -p.halb.y, z * p.halb.z)));
        raeder.map(|q| rel.transform_point(q)).all(|q| q.x.abs() <= b.halb + 0.02 && q.z >= b.von && q.z <= b.bis) && ecken.iter().all(|q| q.z > b.hals[2] && q.z < b.bis - 0.02)
    }

    /// who stands on it: each with its frame in the trailer's, whether it is tied down
    pub fn auf_deck(&self, sim: &Simulation, k: usize) -> Vec<(usize, Iso, bool)> {
        (0..self.panzer.len()).filter_map(|i| match self.panzer[i].fracht {
            Some((w, rel)) => (w == k).then(|| (i, rel.mul(&Iso::at(-self.panzer[i].bau.mitte)), true)),
            None => self.auf_dem_deck(sim, i, k).map(|r| (i, r, false)),
        }).collect()
    }

    /// the key for the ramps -> what the player is told
    pub fn rampen(&mut self, sim: &Simulation, k: usize) -> Option<&'static str> {
        let b = self.panzer.get(k)?.bau.clone();
        let bett = b.tiefbett.as_ref()?;
        if self.panzer[k].zerstoert() {
            return None;
        }
        if self.winde.is_some_and(|w| w.auf == k) {
            return Some(self.seil_ab());
        }
        let l = self.panzer[k].lage(sim);
        let unten = self.panzer[k].tief.as_ref()?.unten;
        // (whoever stands where they go: over the deck's end or behind it)
        let ende = bett.bis + bett.lang + bett.fuss + 0.3;
        let im_weg = |ab: f64| self.panzer.iter().enumerate().any(|(i, p)| {
            if i == k || p.fracht.is_some_and(|f| f.0 != k) || p.flug.as_ref().is_some_and(|f| f.luft) {
                return false;
            }
            let rel = l.inv_mul(&p.lage(sim));
            let (m, h) = (rel.transform_point(p.bau.mitte), p.bau.halb);
            let d = rel.rot.rotate(VORN);
            let (x, z) = (d.x.abs() * h.z + d.z.abs() * h.x, d.z.abs() * h.z + d.x.abs() * h.x);
            m.x.abs() < bett.rampe[1] + x && m.z + z > ab && m.z - z < ende && m.y.abs() < 6.0
        });
        if unten {
            let kg: f64 = self.auf_deck(sim, k).iter().map(|x| self.panzer[x.0].gewicht()).sum();
            if im_weg(bett.bis + 0.02) {
                return Some("Auf den Rampen steht noch etwas: ganz auf das Deck fahren oder herunter.");
            }
            if kg > bett.traegt {
                return Some("Überladen: Der Tieflader trägt höchstens 70 Tonnen.");
            }
        } else {
            if !self.langsam(sim, k) {
                return Some("Die Rampen erst im Stand herunterklappen.");
            }
            let mauer = [bett.rampe[0], -bett.rampe[0], bett.rampe[1], -bett.rampe[1]].iter().any(|&x| {
                let (von, bis) = (l.transform_point(Vec3::new(x, 1.0, bett.bis + 0.2)), l.transform_point(Vec3::new(x, 1.0, ende)));
                sim.world().ray_cast(von, (bis - von).normalize_or_zero(), (bis - von).length(), &Filter::mask(EBENE_WELT | EBENE_TUER)).is_some()
            });
            if im_weg(bett.bis + 0.25) || mauer {
                return Some("Hinter dem Tieflader ist kein Platz für die Rampen.");
            }
        }
        let p = &mut self.panzer[k];
        p.laute.push(Laut { art: LautArt::Gurt, ort: l.transform_point(Vec3::new(0.0, 1.2, bett.bis)) });
        let t = p.tief.as_mut()?;
        t.unten = !t.unten;
        Some(if t.unten { "Die Rampen klappen herunter." } else { "Die Rampen klappen hoch." })
    }

    /// something stands on it that could be tied down now, or is and could be let go
    pub fn zurrbar(&self, sim: &Simulation, k: usize) -> bool {
        self.panzer[k].bau.tiefbett.is_some() && !self.panzer[k].zerstoert() && self.langsam(sim, k) && !self.auf_deck(sim, k).is_empty()
    }

    /// the key for the chains: whatever stands on it is tied down; is everything, it is let go -> what the player is told
    pub fn festzurren(&mut self, sim: &mut Simulation, k: usize) -> Option<&'static str> {
        let b = self.panzer.get(k)?.bau.clone();
        let bett = b.tiefbett.as_ref()?;
        if !self.langsam(sim, k) {
            return Some("Zum Verzurren erst anhalten.");
        }
        let drauf = self.auf_deck(sim, k);
        if drauf.is_empty() {
            return Some("Auf dem Tieflader steht nichts.");
        }
        let l = self.panzer[k].lage(sim);
        let ort = l.transform_point(Vec3::new(0.0, bett.hoehe, 0.0));
        if drauf.iter().all(|x| x.2) {
            for &(i, _, _) in &drauf {
                self.losmachen(sim, i);
            }
            self.panzer[k].laute.push(Laut { art: LautArt::Gurt, ort });
            return Some("Ketten gelöst.");
        }
        // (one after the other, the heaviest first: what is too much stays loose)
        let mut kg: f64 = drauf.iter().filter(|x| x.2).map(|x| self.panzer[x.0].gewicht()).sum();
        let mut lose: Vec<(usize, Iso)> = drauf.iter().filter(|x| !x.2).map(|x| (x.0, x.1)).collect();
        lose.sort_by(|a, b| self.panzer[b.0].gewicht().total_cmp(&self.panzer[a.0].gewicht()).then(a.0.cmp(&b.0)));
        let (mut zahl, mut warum) = (0, None);
        for (i, rel) in lose {
            let p = &self.panzer[i];
            let m = p.gewicht();
            let v = sim.velocity(p.koerper).unwrap_or((Vec3::ZERO, Vec3::ZERO));
            let nein = match bett.grund(&p.bau, m, kg) {
                Some(Nein::Schwer(..)) => Some("Nicht verzurrt: zu schwer für den Tieflader."),
                Some(Nein::Voll(..)) => Some("Nicht verzurrt: zusammen zu schwer, der Tieflader trägt 70 Tonnen."),
                Some(Nein::Breit(..)) => Some("Nicht verzurrt: zu breit für den Tieflader."),
                Some(Nein::Lang(..)) => Some("Nicht verzurrt: zu lang für den Tieflader."),
                Some(Nein::Gelenk) => Some("Zwei Wagen mit Gelenk lassen sich hier nicht verzurren."),
                Some(Nein::Fliegt) => Some("Nicht verzurrt: Luftfahrzeuge gehören nicht auf den Tieflader."),
                // (kran.rs: it stands only when its slings are off)
                None if p.am_haken => Some("Nicht verzurrt: Es hängt noch am Haken des Krans."),
                None if p.am_hubarm || p.hubarm.as_ref().is_some_and(|h| h.phase != crate::abschleppen::Phase::Ein) => Some("Nicht verzurrt: Der Hubarm ist noch im Einsatz."),
                None if v.0.length() > 2.0 * STEHT || v.1.length() > 0.25 => Some("Zum Verzurren muss das Fahrzeug stehen."),
                None if !self.ganz_drauf(bett, i, &rel) => Some("Nicht verzurrt: Es steht nicht ganz auf dem Deck."),
                None => None,
            };
            if nein.is_some() {
                warum = warum.or(nein);
                continue;
            }
            kg += m;
            zahl += 1;
            self.festmachen(sim, i, k);
        }
        if zahl > 0 {
            self.panzer[k].laute.push(Laut { art: LautArt::Gurt, ort });
        }
        warum.or(Some("Verzurrt: Die Ladung ist fest."))
    }

    /// chains on: from now on it is a part of the trailer
    fn festmachen(&mut self, sim: &mut Simulation, i: usize, k: usize) {
        let l = self.panzer[k].lage(sim);
        let Some(o) = sim.iso(self.panzer[i].koerper) else { return };
        if self.winde.is_some_and(|w| w.last == i) {
            self.winde = None;
        }
        let p = &mut self.panzer[i];
        p.fracht = Some((k, l.inv_mul(&o)));
        (p.fahrt, p.wende, p.ruhig, p.unterlage) = (0.0, 0.0, 0, None);
        sim.set_gravity_scale(p.koerper, 0.0);
        // (not with the trailer's own bodies; with everything else as before)
        sim.set_layers(p.koerper, EBENE_PANZER, EBENE_WELT | EBENE_TUER | EBENE_AUTO | EBENE_PANZER | EBENE_LADUNG);
    }

    /// chains off
    pub(crate) fn losmachen(&mut self, sim: &mut Simulation, i: usize) {
        let p = &mut self.panzer[i];
        (p.fracht, p.ruhig) = (None, 0);
        sim.set_layers(p.koerper, EBENE_PANZER, crate::fracht::maske(&p.bau));
        sim.set_gravity_scale(p.koerper, 1.0);
    }

    /// their chains: from each corner of a load to the eye that lies outside it
    fn ketten_legen(&mut self, k: usize) {
        let b = self.panzer[k].bau.clone();
        let Some(bett) = &b.tiefbett else { return };
        let mut ketten = Vec::new();
        for p in self.panzer.iter() {
            let Some((_, rel)) = p.fracht.filter(|f| f.0 == k) else { continue };
            let rel = rel.mul(&Iso::at(-p.bau.mitte));
            for ende in [1.0, -1.0] {
                for seite in [1.0, -1.0] {
                    let q = rel.transform_point(oese_am_rumpf(&p.bau, seite * (0.62 * p.bau.halb.x).min(1.05), ende));
                    // (outside: towards which end of the deck; a hand's breadth beyond the hull at least, else straight down beside it)
                    let nach = if rel.rot.rotate(VORN).z * ende > 0.0 { 1.0 } else { -1.0 };
                    let weit = |z: f64| { let d = (z - q.z) * nach; if d < 0.10 { 3.0 - d } else { (d - 0.65).abs() } };
                    let Some(&z) = bett.zurr_z.iter().min_by(|a, b| weit(**a).total_cmp(&weit(**b))) else { continue };
                    ketten.push([q, Vec3::new(bett.zurr[0] * if q.x < 0.0 { -1.0 } else { 1.0 }, bett.zurr[1], z)]);
                }
            }
        }
        if let Some(t) = self.panzer[k].tief.as_mut() {
            t.ketten = ketten;
        }
    }

    /// before the physics' step, after the pairs: what stands on every low-loader, its ramps, its weight, its steering, who is held
    pub(crate) fn tieflader_vor(&mut self, sim: &mut Simulation, spieler: Option<&Befehl>) {
        for p in self.panzer.iter_mut() {
            (p.unterlage, p.steht_an, p.schritt, p.lenkt_bis) = (None, false, f64::INFINITY, [-1.0, 1.0]);
        }
        if let Some(b) = spieler {
            let m = self.schritt(sim, b.vor);
            self.panzer[self.mein].schritt = m;
        }
        for k in 0..self.panzer.len() {
            if self.panzer[k].tief.is_none() {
                continue;
            }
            let l = self.panzer[k].lage(sim);
            let aus = self.panzer[k].zerstoert();
            if aus {
                for i in 0..self.panzer.len() {
                    if self.panzer[i].fracht.is_some_and(|f| f.0 == k) {
                        self.losmachen(sim, i);
                    }
                }
                // (its wreck has them up)
                let p = &mut self.panzer[k];
                if let (Some(b), Some(t)) = (&p.bau.tiefbett, p.tief.as_mut()) {
                    b.gelenke.iter().for_each(|&g| p.gelenke[g] = 0.0);
                    t.unten = false;
                }
            }
            // ---- what stands on it
            let drauf = self.auf_deck(sim, k);
            let kg = |fest: bool| drauf.iter().filter(|x| x.2 == fest).map(|x| self.panzer[x.0].gewicht()).sum::<f64>();
            let (fest_kg, lose_kg) = (kg(true) + self.aufsaetze.auf_fahrzeug(k).map_or(0.0, |n| self.als_was(sim, n).masse), kg(false));
            let geladen: Vec<usize> = drauf.iter().filter(|x| x.2).map(|x| x.0).collect();
            if self.panzer[k].tief.as_ref().is_some_and(|t| t.geladen != geladen) {
                self.umladen(sim, k, &geladen);
                self.ketten_legen(k);
            }
            let i = self.panzer[k].zug.as_ref().and_then(|z| z.an);
            let p = &mut self.panzer[k];
            p.rampen_tick(sim, &l);
            let offen = !p.rampen_oben() || p.tief.as_ref().is_some_and(|t| t.unten);
            if (p.beladen - fest_kg - lose_kg).abs() > 0.5 {
                (p.beladen, p.ruhig) = (fest_kg + lose_kg, 0);
            }
            // ---- its axles follow the pull: about one that does not steer
            let zug = i.and_then(|i| self.panzer.get(i)).map(|z| l.rot.inverse_rotate(z.lage(sim).rot.rotate(VORN)));
            let p = &mut self.panzer[k];
            let (ganz, tempo) = (p.bau.einschlag / p.bau.lenken.iter().fold(1.0, |m: f64, x| m.max(x.abs())), sim.velocity(p.koerper).map_or(0.0, |v| v.0.length()));
            let gas = spieler.is_some_and(|b| i == Some(self.mein) && b.vor != 0.0);
            let zieht = i.and_then(|i| self.panzer.get(i)).and_then(|z| sim.velocity(z.koerper)).map_or(0.0, |v| v.0.length());
            let p = &mut self.panzer[k];
            let Some(t) = p.tief.as_mut() else { continue };
            // (a train that has come to rest is held, on a slope too, until somebody steps on the gas or something hits it; alone on its legs the
            // trailer is as well)
            let haengt = p.zug.as_ref().is_some_and(|z| z.haengt());
            t.steht = if haengt == i.is_some() && !p.geschleppt && !gas && tempo < 0.15 && zieht < 0.15 { t.steht + 1 } else { 0 };
            let fest = offen || t.steht > if haengt { 40 } else { 150 };
            (t.fest, t.lose) = (fest, lose_kg);
            if let Some(d) = zug {
                let (s, c) = sincos(clamp(atan2(-d.x, -d.z), -1.3, 1.3));
                t.lenk = hin(t.lenk, clamp(-s / c, -ganz, ganz), (0.10 + 0.25 * tempo).min(0.8) * DT);
            }
            // ---- its deck drives on: what stands loose on it goes along by its grip alone
            let (haelt, deck, traeger, leer) = (t.haelt || fest, t.koerper.first().copied(), p.koerper, p.bau.w.masse + fest_kg);
            if let Some(deck) = deck.filter(|_| !haelt) {
                let alt = core::mem::take(&mut t.anker);
                let mut anker = Vec::new();
                for &(i, r, _) in drauf.iter().filter(|x| !x.2) {
                    let q = &mut self.panzer[i];
                    let mut zieht = Vec3::ZERO;
                    if q.fahrt.abs() < 0.05 && q.wende == 0.0 {
                        let a = alt.iter().find(|a| a.0 == i).map_or(r.pos, |a| a.1);
                        let d = r.pos - a;
                        let d = if d.length() > HAFTET { d.normalize_or_zero() * HAFTET } else { d };
                        anker.push((i, r.pos - d));
                        zieht = l.rot.rotate(d) * 8.0;
                    }
                    (q.unterlage, q.ruhig) = (Some(Unterlage { deck, traeger, mit: leer / (leer + q.bau.w.masse), zieht }), 0);
                }
                if let Some(t) = self.panzer[k].tief.as_mut() {
                    t.anker = anker;
                }
            }
            // ---- the tractor
            let Some(i) = i.filter(|&i| i < self.panzer.len()) else { continue };
            let z = &mut self.panzer[i];
            z.steht_an = fest;
            // (driving on nobody turns so tightly that it would be dragged round across its wheels: the more the two are bent, the less)
            if let Some(d) = zug.filter(|_| z.fahrt > -0.1) {
                let g = atan2(-d.x, -d.z);
                let n = 1.0 - ENGER * clamp((g.abs() - ENG[0]) / (ENG[1] - ENG[0]), 0.0, 1.0);
                z.lenkt_bis = if g > 0.0 { [-n, 1.0] } else { [-1.0, n] };
            }
            let uhr = self.uhr;
            let Some(t) = self.panzer[k].tief.as_mut() else { continue };
            if offen && gas && uhr >= t.gemahnt {
                (t.gemahnt, self.ansage) = (uhr + 240, Some("Erst die Rampen hochklappen: T."));
            }
            t.gewarnt &= lose_kg > 0.0 && tempo > 0.2;
            if lose_kg > 0.0 && tempo > 1.2 && !t.gewarnt && self.mein == i && spieler.is_some() {
                (t.gewarnt, self.ansage) = (true, Some("Die Ladung ist nicht verzurrt: Sie kann herunterrutschen."));
            }
        }
        // ---- what the trailers' necks lay on their tractors
        for i in 0..self.panzer.len() {
            if !self.panzer[i].bau.sattel || self.panzer[i].tief.is_some() {
                continue;
            }
            let soll = self.auflieger(i).map_or(0.0, |k| self.sattellast(sim, k));
            let p = &mut self.panzer[i];
            p.auflast = if p.steht_an { soll } else { hin(p.auflast, soll, 2.0e5 * DT) };
        }
    }

    /// what a low-loader lays on the saddle now (N): its axles carry the rest about their middle
    pub fn sattellast(&self, sim: &Simulation, k: usize) -> f64 {
        let p = &self.panzer[k];
        let (Some(g), Some(m)) = (&p.bau.gezogen, sim.mass(p.koerper)) else { return 0.0 };
        let achse = p.bau.achsen.iter().sum::<f64>() / p.bau.n() as f64;
        let lose = self.auf_deck(sim, k).into_iter().filter(|x| !x.2).map(|(i, r, _)| self.panzer[i].gewicht() * (r.transform_point(Vec3::new(0.0, 0.0, self.panzer[i].bau.mitte.z)).z - achse)).sum::<f64>();
        let eigen = m.mass * (m.center.z + p.bau.mitte.z - achse);
        (9.81 * (eigen + lose) / (g.oese.z - achse)).max(0.0)
    }

    /// its mass with everything that is tied down on it now
    pub(crate) fn umladen(&mut self, sim: &mut Simulation, k: usize, geladen: &[usize]) {
        let koerper = self.panzer[k].koerper;
        let mitte = self.panzer[k].bau.mitte;
        let Some(eigen) = self.panzer[k].tief.as_ref().and_then(|t| t.eigen).or_else(|| sim.mass(koerper)) else { return };
        let mut teile = alloc::vec![eigen];
        for &i in geladen {
            let (Some((_, rel)), Some(m)) = (self.panzer[i].fracht, sim.mass(self.panzer[i].koerper)) else { continue };
            teile.push(m.transformed(&Iso::at(-mitte).mul(&rel)));
        }
        // (a container locked onto its deck: aufsatz_kran.rs, containerheber.rs)
        if let (Some(n), Some([y, z])) = (self.aufsaetze.auf_fahrzeug(k), self.panzer[k].bau.auflage) {
            let a = &self.aufsaetze.alle[n];
            teile.push(a.als_last(self.als_was(sim, n).masse - a.masse(), a.art().boden + 0.9).transformed(&Iso::at(Vec3::new(0.0, y, z) - mitte)));
        }
        if let Some(m) = zusammen(&teile) {
            sim.set_mass(koerper, m);
        }
        if let Some(t) = self.panzer[k].tief.as_mut() {
            (t.eigen, t.geladen) = (Some(eigen), geladen.to_vec());
        }
    }

    /// what the loads of a low-loader were bumped with since their speeds were set goes to it
    fn stoesse_weiter(&self, sim: &mut Simulation, k: usize) {
        let Some(t) = &self.panzer[k].tief else { return };
        let koerper = self.panzer[k].koerper;
        for (&i, &(v, w)) in t.geladen.iter().zip(&t.vorher) {
            let id = self.panzer[i].koerper;
            let (Some(s), Some(m)) = (sim.state(id), sim.mass(id)) else { continue };
            let (dv, dw) = (s.linear_velocity - v, s.angular_velocity - w);
            if dv.length() > 1e-5 || dw.length() > 1e-5 {
                let (j, grenze) = (dv * m.mass, 4.0 * m.mass);
                let j = if j.length() > grenze { j.normalize_or_zero() * grenze } else { j };
                sim.apply_impulse(koerper, j, s.center);
                sim.apply_angular_impulse(koerper, m.inertia.rotated(s.iso.rot).mul_vec(dw));
            }
        }
    }

    /// right before the step: what is tied down moves as the trailer does
    pub(crate) fn tieflader_lasten(&mut self, sim: &mut Simulation) {
        for k in 0..self.panzer.len() {
            let Some(t) = self.panzer[k].tief.as_ref().filter(|t| !t.geladen.is_empty()) else { continue };
            self.stoesse_weiter(sim, k);
            let koerper = self.panzer[k].koerper;
            let w = sim.velocity(koerper).map_or(Vec3::ZERO, |v| v.1);
            let vorher: Vec<(Vec3, Vec3)> = t.geladen.iter().map(|&i| {
                let id = self.panzer[i].koerper;
                let v = sim.state(id).and_then(|s| sim.velocity_at(koerper, s.center)).unwrap_or(Vec3::ZERO);
                sim.set_velocity(id, v, w);
                (v, w)
            }).collect();
            if let Some(t) = self.panzer[k].tief.as_mut() {
                t.vorher = vorher;
            }
        }
    }

    /// after the physics' step: what a load was bumped with goes to its trailer; loads, decks and ramps to where the trailers are
    pub(crate) fn tieflader_nach(&mut self, sim: &mut Simulation) {
        for k in 0..self.panzer.len() {
            let Some(t) = &self.panzer[k].tief else { continue };
            let koerper = self.panzer[k].koerper;
            self.stoesse_weiter(sim, k);
            let l = self.panzer[k].lage(sim);
            let w = sim.velocity(koerper).map_or(Vec3::ZERO, |v| v.1);
            let vorher = t.geladen.iter().map(|&i| {
                let id = self.panzer[i].koerper;
                if let Some((_, rel)) = self.panzer[i].fracht {
                    sim.set_iso(id, l.mul(&rel));
                }
                let v = sim.state(id).and_then(|s| sim.velocity_at(koerper, s.center)).unwrap_or(Vec3::ZERO);
                sim.set_velocity(id, v, w);
                (v, w)
            }).collect();
            if let Some(t) = self.panzer[k].tief.as_mut() {
                t.vorher = vorher;
            }
            self.panzer[k].deck_folgen(sim);
        }
    }

    // ---- the winches

    /// where the rope holds a vehicle: at its end towards a place
    fn seil_oese(&self, sim: &Simulation, i: usize, ende: f64) -> Vec3 {
        let p = &self.panzer[i];
        p.lage(sim).transform_point(oese_am_rumpf(&p.bau, 0.0, ende))
    }

    /// the ropes: from the winches over the rollers to the load
    pub fn windenseile(&self, sim: &Simulation) -> Vec<(Vec3, Vec3)> {
        let Some(w) = self.winde else { return Vec::new() };
        let (Some(z), Some(t), Some(p)) = (self.panzer.get(w.zug), self.panzer.get(w.auf), self.panzer.get(w.last)) else { return Vec::new() };
        let Some(b) = &t.bau.tiefbett else { return Vec::new() };
        let (a, l, o) = (z.lage(sim), t.lage(sim), p.lage(sim));
        z.bau.winden.iter().zip(&b.rollen).flat_map(|(von, rolle)| {
            // (left stays left, whichever end of the load it is)
            let x = 0.5 * rolle.x * if l.rot.rotate(Vec3::X).dot(o.rot.rotate(Vec3::X)) < 0.0 { -1.0 } else { 1.0 };
            let r = l.transform_point(*rolle);
            [(a.transform_point(*von), r), (r, o.transform_point(oese_am_rumpf(&p.bau, x, w.ende)))]
        }).collect()
    }

    /// somebody on foot at one end of a vehicle a low-loader's rope could reach: which one, which end, which low-loader (None: not in reach, or
    /// `Err`: why not)
    pub fn seil_moeglich(&self, sim: &Simulation, ort: Vec3) -> Option<Result<Winde, &'static str>> {
        let n = self.panzer.len();
        let mut best: Option<(f64, usize, f64)> = None;
        for i in (0..n).filter(|&i| { let p = &self.panzer[i]; p.tief.is_none() && p.bau.winden.is_empty() && p.fracht.is_none() && !p.flug.as_ref().is_some_and(|f| f.luft) }) {
            if (self.panzer[i].lage(sim).pos - ort).length() > 12.0 {
                continue;
            }
            for ende in [1.0, -1.0] {
                let d = flach(self.seil_oese(sim, i, ende) - ort).length();
                if d < 3.2 && best.is_none_or(|b| d < b.0) {
                    best = Some((d, i, ende));
                }
            }
        }
        let (_, i, ende) = best?;
        let q = self.seil_oese(sim, i, ende);
        // ---- the nearest low-loader with a tractor that has winches
        let nah = (0..n).filter(|&k| self.panzer[k].tief.is_some() && !self.panzer[k].zerstoert())
            .map(|k| (k, self.panzer[k].lage(sim).inverse_transform_point(q)))
            .min_by(|a, b| a.1.length().total_cmp(&b.1.length())).filter(|x| x.1.length() < 60.0)?;
        let (k, a) = nah;
        let b = self.panzer[k].bau.clone();
        let bett = b.tiefbett.as_ref()?;
        let p = &self.panzer[i];
        let Some(zug) = self.zugmaschine(k) else { return Some(Err("Die Winden sitzen auf der Zugmaschine: erst ankuppeln.")) };
        let heck = a.z - bett.bis;
        let vorn = self.panzer[k].lage(sim).rot.inverse_rotate(p.lage(sim).rot.rotate(VORN)) * ende;
        let schraeg = atan2(vorn.x.abs(), -vorn.z);
        Some(if bett.grund(&p.bau, p.gewicht(), 0.0).is_some() {
            Err("Dafür ist der Tieflader nicht gebaut.")
        } else if self.auf_dem_deck(sim, i, k).is_none() && heck < 0.5 {
            Err("Das Seil läuft nach hinten: den Tieflader davor stellen.")
        } else if heck > SEIL_LANG {
            Err("Das Seil ist zu kurz: den Tieflader näher heranfahren.")
        } else if a.x.abs() > 1.2 + 0.32 * heck.max(0.0) || schraeg > 0.7 {
            Err("Zu schräg für die Winden: den Tieflader gerade davor stellen.")
        } else {
            Ok(Winde { zug, auf: k, last: i, ende, laeuft: 0.0, klemmt: 0.0, davor: false })
        })
    }

    /// near enough to what the rope hangs on, to the trailer or its tractor to work the winches
    pub fn am_seil(&self, sim: &Simulation, ort: Vec3) -> bool {
        let Some(w) = self.winde else { return false };
        [w.last, w.auf, w.zug].iter().any(|&i| self.panzer.get(i).is_some_and(|p| {
            let a = p.lage(sim).inverse_transform_point(ort) - p.bau.mitte;
            a.x.abs() < p.bau.halb.x + 6.0 && a.z.abs() < p.bau.halb.z + 6.0
        }))
    }

    /// the key for the hook on foot: the rope on, the winches on and off -> whether it was meant for them
    pub fn winde_zu_fuss(&mut self, sim: &Simulation, ort: Vec3) -> bool {
        if self.winde.is_some() {
            let nah = self.am_seil(sim, ort);
            if nah {
                self.winde_taste(sim);
            }
            return nah;
        }
        match self.seil_moeglich(sim, ort) {
            None => false,
            Some(Err(w)) => {
                self.ansage = Some(w);
                true
            }
            Some(Ok(w)) => {
                self.winde = Some(w);
                self.panzer[w.last].laute.push(Laut { art: LautArt::Gurt, ort });
                self.ansage = Some("Seil eingehängt. V: die Winden ziehen.");
                true
            }
        }
    }

    /// the winches on or off
    pub fn winde_taste(&mut self, sim: &Simulation) {
        let Some(mut w) = self.winde else { return };
        let (Some(bett), true) = (self.panzer[w.auf].bau.tiefbett.clone(), self.panzer[w.auf].rampen_liegen()) else {
            self.ansage = Some("Erst die Rampen herunterklappen: am Tieflader oder in der Zugmaschine T.");
            return;
        };
        if w.laeuft != 0.0 {
            w.laeuft = 0.0;
            self.ansage = Some("Die Winden halten.");
        } else {
            // (up there already: down again)
            let oben = self.auf_dem_deck(sim, w.last, w.auf).is_some_and(|r| r.transform_point(Vec3::new(0.0, 0.0, self.panzer[w.last].bau.mitte.z)).z < self.winde_ziel(sim, &w, &bett) + 0.25);
            (w.laeuft, w.klemmt, w.davor) = (if oben { -1.0 } else { 1.0 }, 0.0, false);
            self.ansage = Some(if oben { "Die Winden lassen es herunter." } else { "Die Winden ziehen es hinauf." });
        }
        self.winde = Some(w);
    }

    fn seil_ab(&mut self) -> &'static str {
        self.winde = None;
        "Seil ausgehängt."
    }

    /// how far forward the winches pull it: its middle over the axles, or as near as the neck and what stands there already let it
    fn winde_ziel(&self, sim: &Simulation, w: &Winde, bett: &Tiefbett) -> f64 {
        let halb = self.panzer[w.last].bau.halb.z;
        let vorn = self.auf_deck(sim, w.auf).iter().filter(|x| x.0 != w.last).map(|(i, r, _)| {
            let q = &self.panzer[*i].bau;
            r.transform_point(Vec3::new(0.0, 0.0, q.mitte.z)).z + q.halb.z + DAZWISCHEN
        }).fold(bett.von + LUFT, f64::max);
        (vorn + halb).max(MITTE)
    }

    /// the winches' pull (after `ziehen`: that has let go of everybody): its own way as a car that follows the deck's axis; two ropes steer it
    pub(crate) fn winden_ziehen(&mut self, sim: &mut Simulation) {
        for p in self.panzer.iter_mut() {
            p.gleitet = 1.0;
        }
        let Some(mut w) = self.winde else { return };
        let n = self.panzer.len();
        let da = w.zug < n && w.auf < n && w.last < n && !self.panzer[w.zug].zerstoert() && !self.panzer[w.auf].zerstoert() && self.auflieger(w.zug) == Some(w.auf) && self.panzer[w.last].fracht.is_none();
        let Some(bett) = self.panzer[w.auf].bau.tiefbett.clone().filter(|_| da) else {
            self.winde = None;
            return;
        };
        let l = self.panzer[w.auf].lage(sim);
        let q = self.seil_oese(sim, w.last, w.ende);
        if (q - l.transform_point(Vec3::new(0.0, 0.0, bett.bis))).length() > SEIL_LANG + 6.0 {
            self.winde = None;
            self.ansage = Some("Das Seil ist ausgehängt.");
            return;
        }
        if w.laeuft == 0.0 {
            return;
        }
        let ziel = self.winde_ziel(sim, &w, &bett);
        let p = &self.panzer[w.last];
        let (o, b, id, m) = (p.lage(sim), p.bau.clone(), p.koerper, p.gewicht());
        let rel = l.inv_mul(&o);
        let mitte = o.transform_point(Vec3::new(0.0, b.mitte.y, b.mitte.z));
        let c = rel.transform_point(Vec3::new(0.0, 0.0, b.mitte.z));
        // ---- the way it goes, the way it should: towards the deck's axis some metres on
        let (vor, hoch) = (o.rot.rotate(VORN) * (w.ende * w.laeuft), o.rot.rotate(Vec3::Y));
        let h = rel.rot.rotate(VORN) * (w.ende * w.laeuft);
        const VORAUS: f64 = 4.2;
        let d = Vec3::new(-c.x, 0.0, -w.laeuft * VORAUS);
        let schief = game::camera::wrap_angle(atan2(d.x, d.z) - atan2(h.x, h.z));
        let (v, dreht) = (sim.velocity_at(id, mitte).unwrap_or(Vec3::ZERO), sim.velocity(id).map_or(Vec3::ZERO, |v| v.1));
        let tempo = v.dot(vor);
        let rest = if w.laeuft > 0.0 { c.z - ziel } else { bett.bis + bett.lang + bett.fuss + 0.6 + b.halb.z - c.z };
        // ---- it stands askew before the ramps: it would go beside them
        let vorderkante = c.z - b.halb.z;
        let fuss = bett.bis + bett.lang + bett.fuss;
        if w.laeuft > 0.0 && !w.davor && vorderkante < fuss + 0.5 {
            w.davor = true;
            let bei = c.x + h.x / h.z.abs().max(0.2) * b.halb.z;
            if vorderkante > bett.bis + 0.5 && (bei.abs() > DANEBEN || c.x.abs() > 1.6 * DANEBEN || atan2(h.x.abs(), -h.z) > SCHRAEG) {
                w.laeuft = 0.0;
                self.winde = Some(w);
                self.ansage = Some("Es kommt zu schräg an die Rampen: den Tieflader gerade davor stellen.");
                return;
            }
        }
        if rest <= 0.0 {
            if w.laeuft > 0.0 {
                w.laeuft = 0.0;
                self.winde = Some(w);
                self.ansage = Some("Es steht oben. B: verzurren.");
            } else {
                self.winde = None;
                self.ansage = Some("Es steht unten, das Seil ist ausgehängt.");
            }
            return;
        }
        let soll = SEIL_TEMPO.min(sqrt(2.0 * 0.25 * rest) + 0.04);
        w.klemmt = if tempo < 0.06 { w.klemmt + DT } else { 0.0 };
        if w.klemmt > 5.0 {
            w.laeuft = 0.0;
            self.winde = Some(w);
            self.ansage = Some("Die Winden schaffen es nicht: Etwas hält es fest.");
            return;
        }
        self.winde = Some(w);
        let p = &mut self.panzer[w.last];
        (p.geschleppt, p.gleitet, p.ruhig) = (true, 0.35, 0);
        // (up they pull; down they hold it back and a push starts it on the flat)
        let kraft = m * (9.81 * vor.y + 0.25 + 9.0 * (soll - tempo));
        let kraft = if w.laeuft > 0.0 { clamp(kraft, 0.0, SEIL_KRAFT) } else { clamp(kraft, -SEIL_KRAFT, 0.12 * m * 9.81) };
        sim.apply_impulse(id, vor * (kraft * DT), mitte - hoch * (b.mitte.y - 0.6));
        let traege = sim.mass(id).map_or(m, |k| k.inertia.at(1, 1));
        let (s, _) = sincos(schief);
        let will = tempo.max(0.0) * 2.0 * s / VORAUS;
        let grenze = 0.9 * m * 9.81 * DT;
        sim.apply_angular_impulse(id, hoch * clamp((will - dreht.dot(hoch)) * traege * 0.5, -grenze, grenze));
    }

    // ---- for the picture and the hints

    /// the chains in the world
    pub fn zurrketten(&self, sim: &Simulation) -> Vec<(Vec3, Vec3)> {
        self.panzer.iter().filter(|p| !p.zerstoert()).filter_map(|p| p.tief.as_ref().map(|t| (p, t))).flat_map(|(p, t)| {
            let l = p.lage(sim);
            t.ketten.iter().map(move |k| (l.transform_point(k[0]), l.transform_point(k[1])))
        }).collect()
    }

    /// how it stands with a low-loader: for the hints
    pub fn tieflader_stand(&self, sim: &Simulation, k: usize) -> Option<Bereit> {
        let p = self.panzer.get(k).filter(|p| !p.zerstoert())?;
        let t = p.tief.as_ref()?;
        let drauf = self.auf_deck(sim, k);
        let kg = drauf.iter().map(|x| self.panzer[x.0].gewicht()).sum::<f64>() + self.aufsaetze.auf_fahrzeug(k).map_or(0.0, |n| self.als_was(sim, n).masse);
        Some(Bereit { auf: k, liegen: p.rampen_liegen(), bewegt: !p.rampen_liegen() && (t.unten || !p.rampen_oben()), drauf: drauf.len(), fest: drauf.iter().filter(|x| x.2).count(), kg, zurrt: self.zurrbar(sim, k) })
    }

    /// the player drives towards the ramps, up or along the deck: which low-loader, how far his vehicle's middle is from its best place (m, on
    /// ahead) and beside the axis (to the driver's left), why it does not go
    pub fn faehrt_auf(&self, sim: &Simulation) -> Option<(usize, f64, f64, Option<Nein>)> {
        let i = self.mein;
        let p = self.panzer.get(i).filter(|p| p.fracht.is_none() && p.zug.is_none() && p.bau.winden.is_empty() && !p.zerstoert())?;
        let a = p.lage(sim);
        (0..self.panzer.len()).filter(|&k| self.panzer[k].rampen_liegen()).find_map(|k| {
            let bett = self.panzer[k].bau.tiefbett.as_ref()?;
            let rel = self.panzer[k].lage(sim).inv_mul(&a);
            let c = rel.transform_point(Vec3::new(0.0, 0.0, p.bau.mitte.z));
            let d = rel.rot.rotate(VORN);
            if c.x.abs() > 3.2 || c.y.abs() > 4.0 || c.z < bett.von - 1.0 || c.z > bett.bis + bett.lang + bett.fuss + p.bau.halb.z + 10.0 || d.z.abs() < 0.8 {
                return None;
            }
            let w = Winde { zug: 0, auf: k, last: i, ende: 1.0, laeuft: 0.0, klemmt: 0.0, davor: false };
            let vor = if d.z < 0.0 { 1.0 } else { -1.0 };
            let drauf: f64 = self.auf_deck(sim, k).iter().filter(|x| x.0 != i).map(|x| self.panzer[x.0].gewicht()).sum();
            Some((k, (c.z - self.winde_ziel(sim, &w, bett)) * vor, -c.x * vor, bett.grund(&p.bau, p.gewicht(), drauf)))
        })
    }
}

impl Gefecht {
    /// how fast the player's vehicle goes near a low-loader's ramps: at a walk up, down and along the deck, slower still at its best place
    fn schritt(&self, sim: &Simulation, vor: f64) -> f64 {
        let Some((k, rest, _, _)) = self.faehrt_auf(sim).filter(|x| x.3.is_none()) else { return f64::INFINITY };
        let (p, b) = (&self.panzer[self.mein], &self.panzer[k].bau);
        let Some(bett) = &b.tiefbett else { return f64::INFINITY };
        let a = self.panzer[k].lage(sim).inv_mul(&p.lage(sim));
        let vorn = a.rot.rotate(VORN).z < 0.0;
        let bis_rampe = a.transform_point(Vec3::new(0.0, 0.0, p.bau.mitte.z)).z - p.bau.halb.z - (bett.bis + bett.lang + bett.fuss);
        let hinauf = (vor > 0.0) == vorn;
        let rest = if vorn { rest } else { -rest };
        if bis_rampe > 0.0 {
            if hinauf { sqrt(RAMPENTEMPO * RAMPENTEMPO + 3.0 * bis_rampe) } else { f64::INFINITY }
        } else if hinauf {
            RAMPENTEMPO.min(0.40 + 0.7 * rest.max(0.0))
        } else {
            RAMPENTEMPO
        }
    }
}

/// the wheel's direction with its share of the steering
pub(crate) fn radrichtung(l: &Iso, lenk: f64) -> Vec3 {
    if lenk == 0.0 { l.rot.rotate(VORN) } else { l.rot.rotate(dreh([lenk, 0.0]).rotate(VORN)) }
}

/// put on the saddle without a crew's hands: a train that stands there from the beginning
impl Gefecht {
    pub fn aufsatteln(&mut self, sim: &mut Simulation, zug: usize, auf: usize) {
        self.paare.retain(|p| p.1 != auf && p.0 != zug);
        self.paare.push((zug, auf));
        self.paar_anhaengen(sim, zug, auf);
    }

    /// the pairs that stand together from the beginning: after everybody is back at its place
    pub(crate) fn paare_anhaengen(&mut self, sim: &mut Simulation) {
        for (i, k) in self.paare.clone() {
            if self.gespann(i).is_none() && self.gespann(k).is_none() {
                self.paar_anhaengen(sim, i, k);
            }
        }
    }

    fn paar_anhaengen(&mut self, sim: &mut Simulation, i: usize, k: usize) {
        let ansage = self.ansage;
        self.anhaengen(sim, i, k);
        self.ansage = ansage;
        // (they stand so: nobody has to lift anything over first)
        self.einhaengen(sim, i, k, Vec3::ZERO, 0.0);
        // (its legs are up)
        let p = &mut self.panzer[k];
        for (g, w) in p.bau.gelenke.iter().zip(p.gelenke.iter_mut()).filter(|(g, _)| g.nutzen == crate::bauart::Nutzen::Stuetzrad) {
            *w = g.ruhe;
        }
    }
}

/// how the trailer's frame stands to the tractor's when the pin is on the saddle and both are in line: for putting them up
pub fn hinter(zug: &Bauart, auf: &Bauart) -> Option<Vec3> {
    let (h, o) = (zug.haken?, auf.gezogen.as_ref()?.oese);
    // (the trailer looks the other way)
    Some(Vec3::new(0.0, h.y - o.y, h.z + o.z))
}

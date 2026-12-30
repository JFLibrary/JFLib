// fallschirm -- (Munster) loads out of a transport plane in the air: the ramp level, one after another over its edge, under parachutes to the ground
//
//   Ladung        what falls: a body, its mass, its half size.  Nothing here asks whether that is a vehicle or a pallet
//   Verzurrt      a load that stands tied down in a hold: whose it is (Wer), where in the plane's frame
//   Abwurf        one on its way (Phase): over the ramp, falling, its platform giving way, on the ground
//   Fallschirme   all of them (Gefecht::schirme), and where the next one would come down (Vorschau)
//   heck_tick     the tail in the air: the pilot's key, too fast, too low; the key that releases
//   fallen        a tick of the way down
//
// How it goes.  In the air the ramp comes down until it is level with the floor.  A small canopy pulls the rearmost load aft; as its weight
// passes the ramp's edge it tips over it and is free.  From there on it has one law for every weight: the small canopy, then the main ones, whose
// number grows with the mass and whose cloth together is always as large as the load needs.  So what leaves a second later comes down as far behind,
// whatever it weighs, and the place can be worked out beforehand (`vorschau`: the same law, without the bodies).
//
// The body is moved by its speed alone (no weight of its own): what it meets on the way, a tree or a roof, still holds it up.
//
// Three places ask the owner of a load, all at the end of this file: `verzurrt` (what stands in a plane's hold), `losbinden` (it is no longer the
// hold's), `aufgesetzt` (it came down this hard).  Whoever brings another kind of load adds an arm of `Wer` to each of the three, and leaves the
// body alone while `Fallschirme::haelt` says so: no forces, no set_iso, no set_velocity.  After the landing it is given back with its layers, its
// weight and no speed.
use alloc::vec::Vec;

use physics::math::{clamp, sin, sincos, sqrt};
use physics::{BodyId, Filter, Iso, Quat, Simulation, Vec3};

use crate::bauart::Gelenk;
use crate::flugplatz;
use crate::fracht::Laderaum;
use crate::gefecht::Gefecht;
use crate::jet::Jet;
use crate::ladung::SORTEN;
use crate::munster::stufe;
use crate::panzer::{einheit, hin, Befehl, Panzer};
use crate::spiel::DT;
use crate::umfeld::{Laut, LautArt};
use crate::welt::{EBENE_AUTO, EBENE_DECK, EBENE_PANZER, EBENE_TUER, EBENE_WELT};

const G: f64 = 9.81;

/// the ramp opens in the air no faster than this share of the speed of the approach, no lower than this (m); it shuts by itself a little
/// faster, much lower
const SCHNELL: f64 = 1.4;
pub const TIEF: f64 = 40.0;
const ZU_SCHNELL: f64 = 1.12;
const ZU_TIEF: f64 = 14.0;
/// from this height on the canopies have the time they need
pub const SICHER: f64 = 100.0;
/// what the open tail costs (Jetwerte::cw)
pub const WIDERSTAND: f64 = 0.007;
/// the key held: a load every so many seconds
const ABSTAND: f64 = 1.0;
/// it leaves only while the plane flies nearly level: how much of its up is up
const GERADE: f64 = 0.90;

/// the small canopy: it is out after (s), then it pulls the load aft (m/s²); what it holds in the air (1/m)
const ANRISS: f64 = 0.7;
const ZUG: f64 = 4.6;
const KLEIN: f64 = 0.001_45;
/// the plane has given a load's weight away so long after that passed the edge (s)
const ENTLASTET: f64 = 0.6;
/// the main canopies: so long after it is free the first begins, within this time the last, each fills in (s)
const HAUPT: f64 = 1.2;
const REIHE: f64 = 1.4;
const FUELLT: f64 = 1.9;
/// no harder than this (m/s²)
const RUCK: f64 = 27.0;
/// a canopy carries (kg); the most there are
const JE_SCHIRM: f64 = 5_000.0;
pub const SCHIRME: usize = 10;
/// free of the plane it meets nothing for so long (s)
const LUFTIG: f64 = 1.0;
/// what is under the load gives way over this height (m)
pub const POLSTER: f64 = 0.5;
/// slower than this it comes down unharmed (m/s)
const HART: f64 = 8.5;
/// met harder than this the platform does nothing more (m/s)
const BRICHT: f64 = 12.0;
/// canopies and platform lie so long, sink into the ground in (s)
pub const LIEGT: f64 = 50.0;
pub const VERGEHT: f64 = 4.0;

/// what falls (m, kg)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ladung {
    pub koerper: BodyId,
    pub masse: f64,
    /// half its size (across, up, along), the body's origin in the middle
    pub halb: Vec3,
    /// how high the body's origin is over what the load stands on (a vehicle: over its wheels' foot; a box: halb.y)
    pub hoch: f64,
    /// how high over the body's origin the slings run up its sides before they lean inwards (a stack: narrower things may stand above that)
    pub schulter: f64,
    /// it stands on a drop platform (what has wheels or tracks); a pallet is its own
    pub plattform: bool,
    /// the layers and the mask the body has on the ground
    pub ebenen: (u32, u32),
}

/// whose a load is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wer {
    /// Gefecht::panzer
    Fahrzeug(usize),
    /// a piece of loose cargo, by its number
    Stueck(u32),
}

/// a load tied down in a hold
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Verzurrt {
    pub wer: Wer,
    pub ladung: Ladung,
    /// the body in the plane's model frame
    pub rel: Iso,
}

/// where one is on its way
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// in the plane's frame: aft over the ramp, over its edge
    Rollt,
    Faellt,
    /// its platform gives way under it
    SetztAuf,
    /// on the ground, its owner's again; the canopies sink beside it
    Liegt,
}

/// aft over the floor and the edge of the level ramp, in the plane's frame (never faster than Laderaum::rollt)
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rollen {
    rel: Iso,
    /// the floor's height, the edge (z), half the load's length as it stands there
    boden: f64,
    kante: f64,
    rollt: f64,
    halb: f64,
    hoch: f64,
    /// the radius of its turn squared
    traeg: f64,
    seit: f64,
    /// how far its middle is past the edge, how fast; how far it has tipped, how fast
    weg: f64,
    tempo: f64,
    kippt: f64,
    kippt_v: f64,
    x: f64,
    dreht: Quat,
}

impl Rollen {
    fn neu(v: &Verzurrt, raum: &Laderaum) -> Rollen {
        let (boden, kante) = (raum.boden, raum.im_flug().1);
        let l = &v.ladung;
        let (x, z) = (v.rel.rot.rotate(Vec3::X).z.abs(), v.rel.rot.rotate(Vec3::new(0.0, 0.0, 1.0)).z.abs());
        Rollen {
            rel: v.rel,
            boden,
            kante,
            rollt: raum.rollt,
            halb: z * l.halb.z + x * l.halb.x,
            hoch: l.hoch,
            traeg: (l.halb.z * l.halb.z + l.halb.y * l.halb.y) / 3.0,
            seit: 0.0,
            weg: kante - v.rel.pos.z,
            tempo: 0.0,
            kippt: 0.0,
            kippt_v: 0.0,
            x: v.rel.pos.x,
            dreht: v.rel.rot,
        }
    }

    /// a tick -> it is free
    fn tick(&mut self) -> bool {
        self.seit += DT;
        if self.seit > ANRISS {
            self.tempo += ZUG * (1.0 - self.tempo * self.tempo / (self.rollt * self.rollt)).max(0.0) * DT;
        }
        self.weg += self.tempo * DT;
        if self.weg > 0.0 {
            // (its weight behind the edge turns it over that)
            self.kippt_v += G * self.weg / (self.traeg + self.weg * self.weg) * DT;
            self.kippt += self.kippt_v * DT;
        }
        // (its tail down: about -x)
        let q = Quat::from_axis_angle(Vec3::X, -self.kippt);
        self.rel = Iso::new(Vec3::new(self.x, self.boden, self.kante) + q.rotate(Vec3::new(0.0, self.hoch, -self.weg)), q.mul(self.dreht));
        self.weg >= self.halb
    }
}

/// one on its way
#[derive(Clone, Debug, PartialEq)]
pub struct Abwurf {
    pub nr: u32,
    pub wer: Wer,
    pub ladung: Ladung,
    /// out of which vehicle it comes
    pub aus: usize,
    pub phase: Phase,
    /// seconds in this phase; since it was free of the plane
    pub zeit: f64,
    pub frei: f64,
    /// its body and its speed after the last step
    pub lage: Iso,
    pub v: Vec3,
    /// what is under it: 0 folded or flat .. 1 full
    pub polster: f64,
    /// how fast it met the ground
    pub tempo: f64,
    /// where its canopies come to lie; the platform as it lies
    pub liegen: Vec<Vec3>,
    pub platte: Iso,
    rollen: Rollen,
    /// the share of its weight the plane still carries
    traegt: f64,
    /// what the ground does under it: its height, its up; the brake of the platform (m/s²)
    grund: (f64, Vec3),
    bremst: f64,
    /// ticks it has not come down although nothing is under it
    haengt: u32,
}

/// how many main canopies a load has
pub fn schirme(masse: f64) -> usize {
    clamp(masse / JE_SCHIRM + 0.999, 1.0, SCHIRME as f64) as usize
}

/// how fast it comes down under them (m/s)
pub fn sinkt(masse: f64) -> f64 {
    6.4 + 1.2 * clamp(masse / 40_000.0, 0.0, 1.0)
}

/// how far canopy `i` of `n` is open (0 .. 1), `frei` seconds after the load left the plane
pub fn oeffnung(n: usize, i: usize, frei: f64) -> f64 {
    clamp((frei - HAUPT - REIHE * (i as f64 + 0.5) / n as f64) / FUELLT, 0.0, 1.0)
}

/// what the air does to a load (m/s²)
fn luftkraft(v: Vec3, frei: f64, masse: f64) -> Vec3 {
    let t = v.length();
    if t < 1e-6 {
        return Vec3::ZERO;
    }
    let n = schirme(masse);
    let offen = if frei >= HAUPT + REIHE + FUELLT { 1.0 } else { (0..n).map(|i| { let u = stufe(0.0, 1.0, oeffnung(n, i, frei)); u * u }).sum::<f64>() / n as f64 };
    let vt = sinkt(masse);
    let a = KLEIN * t * t * (1.0 - offen) + G * offen * (t * t) / (vt * vt);
    v * (-a.min(RUCK) / t)
}

/// its way in the air from `p` with `v` down to the height `grund` -> where, how fast there
fn fallweg(mut p: Vec3, mut v: Vec3, masse: f64, grund: f64) -> (Vec3, f64) {
    let vt = sinkt(masse);
    let mut frei = 0.0;
    loop {
        frei += DT;
        v = v + (luftkraft(v, frei, masse) - Vec3::new(0.0, G, 0.0)) * DT;
        p = p + v * DT;
        if p.y <= grund {
            return (p, v.length());
        }
        // (from here on only straight down)
        if frei > HAUPT + REIHE + FUELLT && v.x * v.x + v.z * v.z < 0.01 && (v.y + vt).abs() < 0.1 || frei > 60.0 {
            return (Vec3::new(p.x, grund, p.z), vt);
        }
    }
}

/// what is under a place: its height, its up (the load itself left out)
fn darunter(sim: &Simulation, von: Vec3, weit: f64, ohne: BodyId) -> Option<(f64, Vec3)> {
    let filter = Filter::mask(EBENE_WELT | EBENE_TUER | EBENE_AUTO | EBENE_PANZER | EBENE_DECK).excluding(ohne);
    sim.world().ray_cast(von, -Vec3::Y, weit, &filter).map(|(_, h)| (h.point.y, h.normal))
}

/// where a load released now would come down
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vorschau {
    pub ort: Vec3,
    /// how fast it would meet the ground: its canopies do not fill in time if that is more than `sinkt`
    pub tempo: f64,
    /// it comes down on the map
    pub drin: bool,
}

impl Vorschau {
    pub fn sicher(&self) -> bool {
        self.tempo < HART
    }
}

#[derive(Clone, Debug, Default)]
pub struct Fallschirme {
    pub abwuerfe: Vec<Abwurf>,
    /// for the player's plane while its tail is open and something is in it
    pub vorschau: Option<Vorschau>,
    nr: u32,
    pause: f64,
}

impl Fallschirme {
    /// a body that is on its way: nobody else moves it
    pub fn haelt(&self, koerper: BodyId) -> bool {
        self.abwuerfe.iter().any(|a| a.phase != Phase::Liegt && a.ladung.koerper == koerper)
    }
}

// ---- the tail in the air

/// the ramp lies level at this share of its way: where a joint of the tail goes; the nose and the side doors stay shut
pub(crate) fn gelenk(g: &Gelenk, eben: f64) -> f64 {
    match g.name.as_str() {
        "rampe" | "heckrampe" => g.bis * eben,
        n if n.starts_with("heck") => g.bis,
        _ => g.ruhe,
    }
}

/// how fast it may fly with its tail open (m/s: whole tens of km/h)
pub fn hoechstens(j: &Jet) -> f64 {
    (SCHNELL * j.w.anflug * 0.36) as i64 as f64 / 0.36
}

impl Panzer {
    /// it as a load
    fn als_ladung(&self) -> Ladung {
        let b = &self.bau;
        Ladung { koerper: self.koerper, masse: self.gewicht(), halb: b.halb, hoch: b.mitte.y, schulter: b.halb.y, plattform: true, ebenen: (EBENE_PANZER, crate::fracht::maske(b)) }
    }

    /// its tail in the air (None: it has no hold): 0 shut .. 1 the ramp level and everything else of it out of the way
    pub fn heck_offen(&self) -> Option<f64> {
        let (eben, _) = self.laderaum()?.im_flug();
        let mut auf = 1.0f64;
        for (g, w) in self.bau.gelenke.iter().zip(&self.gelenke) {
            let ziel = gelenk(g, eben);
            if g.nutzen == crate::bauart::Nutzen::Auf && ziel != g.ruhe {
                auf = auf.min(clamp((*w - g.ruhe) / (ziel - g.ruhe), 0.0, 1.0));
            }
        }
        Some(auf)
    }

    fn fliegt_hoch(&self) -> Option<(f64, &Jet)> {
        let f = self.flug.as_ref().filter(|f| f.luft)?;
        Some((f.ueber, f.jet.as_deref()?)).filter(|_| !self.zerstoert())
    }

    fn heck(&mut self, auf: bool) {
        if let Some(j) = self.flug.as_mut().and_then(|f| f.jet.as_mut()) {
            j.heck = auf;
        }
    }
}

impl Gefecht {
    /// before the physics' step: the tails, the keys, everything in the air
    pub(crate) fn abwerfen(&mut self, sim: &mut Simulation, spieler: Option<&Befehl>, laute: &mut Vec<Laut>) {
        self.schirme.pause = (self.schirme.pause - DT).max(0.0);
        self.schirme.vorschau = None;
        for k in 0..self.panzer.len() {
            if self.panzer[k].laderaum().is_some() {
                self.heck_tick(sim, k, spieler.filter(|_| k == self.mein), laute);
            }
        }
        let mut unten = Vec::new();
        let wasser = self.wasser.clone();
        for a in self.schirme.abwuerfe.iter_mut() {
            a.zeit += DT;
            if matches!(a.phase, Phase::Faellt | Phase::SetztAuf) && a.fallen(sim, wasser.as_deref()) {
                laute.push(Laut { art: LautArt::Aufschlag, ort: a.lage.pos });
                unten.push((a.wer, a.tempo));
                if a.aus == self.mein && spieler.is_some() {
                    self.ansage = Some(if a.tempo < HART { "Die Last ist gelandet." } else { "Die Last ist hart aufgeschlagen: zu tief abgeworfen." });
                }
            }
        }
        for (wer, tempo) in unten {
            self.aufgesetzt(sim, wer, tempo);
        }
        self.schirme.abwuerfe.retain(|a| a.phase != Phase::Liegt || a.zeit < LIEGT + VERGEHT);
    }

    fn heck_tick(&mut self, sim: &mut Simulation, k: usize, b: Option<&Befehl>, laute: &mut Vec<Laut>) {
        let p = &self.panzer[k];
        let auf = p.jet().is_some_and(|j| j.heck);
        let Some((ueber, j)) = p.fliegt_hoch() else {
            if auf {
                self.panzer[k].heck(false);
            }
            return;
        };
        let (tempo, darf) = (j.tempo, hoechstens(j));
        let rollt = self.schirme.abwuerfe.iter().any(|a| a.aus == k && a.phase == Phase::Rollt);
        if auf && !rollt && (tempo > ZU_SCHNELL * darf || ueber < ZU_TIEF || j.leer) {
            self.panzer[k].heck(false);
            if b.is_some() {
                self.ansage = Some(if ueber < ZU_TIEF { "Zu tief: Die Rampe schließt." } else { "Zu schnell: Die Rampe schließt." });
            }
            return;
        }
        let Some(b) = b else { return };
        if b.kuppeln && !rollt {
            if auf {
                self.panzer[k].heck(false);
            } else if tempo > darf {
                self.ansage = Some("Zu schnell für die Rampe: erst langsamer fliegen.");
            } else if ueber < TIEF {
                self.ansage = Some("Zu tief für die Rampe: erst höher steigen.");
            } else {
                self.panzer[k].heck(true);
            }
        }
        let hinten = self.ladeliste(k).into_iter().next();
        if auf {
            self.schirme.vorschau = hinten.as_ref().and_then(|v| self.vorschau(sim, k, v));
        }
        if !b.feuer && !(b.halten && self.schirme.pause == 0.0) {
            return;
        }
        let nein = self.nein(sim, k, hinten.as_ref(), darf);
        match (hinten, nein) {
            (Some(v), None) if self.schirme.pause == 0.0 => {
                laute.push(Laut { art: LautArt::Bremse, ort: sim.iso(v.ladung.koerper).map_or(Vec3::ZERO, |i| i.pos) });
                self.los(sim, k, &v);
            }
            (_, Some(x)) if b.feuer => self.ansage = Some(x),
            _ => {}
        }
    }

    /// why nothing leaves now
    fn nein(&self, sim: &Simulation, k: usize, was: Option<&Verzurrt>, darf: f64) -> Option<&'static str> {
        let p = &self.panzer[k];
        if was.is_none() {
            return Some("Der Laderaum ist leer.");
        }
        if !p.jet().is_some_and(|j| j.heck) {
            return Some("Zum Abwerfen erst die Rampe öffnen: Taste V.");
        }
        if p.heck_offen().is_none_or(|a| a < 0.999) {
            return Some("Die Rampe ist noch nicht unten.");
        }
        if p.jet().is_none_or(|j| j.tempo > darf) {
            return Some("Zu schnell zum Abwerfen: erst langsamer fliegen.");
        }
        if p.lage(sim).rot.rotate(Vec3::Y).y < GERADE {
            return Some("Zum Abwerfen gerade fliegen.");
        }
        if let (Some(Wer::Fahrzeug(i)), Some(raum)) = (was.map(|v| v.wer), p.laderaum())
            && !raum.faellt_frei(&self.panzer[i].bau)
        {
            return Some("Zu groß zum Abwerfen: Es streift das Heck. Landen und ausladen.");
        }
        if self.schirme.vorschau.is_some_and(|v| !v.drin) {
            return Some("Hier nicht: Die Last käme außerhalb des Übungsplatzes herunter.");
        }
        None
    }

    /// what is in plane `k`, in the order it leaves
    pub fn ladeliste(&self, k: usize) -> Vec<Verzurrt> {
        let mut v = self.verzurrt(k);
        v.sort_by(|a, b| a.hinten().total_cmp(&b.hinten()));
        v
    }

    /// this one goes
    fn los(&mut self, sim: &mut Simulation, k: usize, v: &Verzurrt) {
        let Some(raum) = self.panzer[k].laderaum() else { return };
        self.schirme.nr += 1;
        self.schirme.pause = ABSTAND;
        self.losbinden(sim, v.wer);
        self.schirme.abwuerfe.push(Abwurf {
            nr: self.schirme.nr,
            wer: v.wer,
            ladung: v.ladung,
            aus: k,
            phase: Phase::Rollt,
            zeit: 0.0,
            frei: 0.0,
            lage: Iso::IDENTITY,
            v: Vec3::ZERO,
            polster: 0.0,
            tempo: 0.0,
            liegen: Vec::new(),
            platte: Iso::IDENTITY,
            rollen: Rollen::neu(v, raum),
            traegt: 1.0,
            grund: (0.0, Vec3::Y),
            bremst: 0.0,
            haengt: 0,
        });
    }

    /// after the physics' step: what rolls goes with its plane, what falls is where the step brought it
    pub(crate) fn abwurf_folgen(&mut self, sim: &mut Simulation) {
        let mut leichter = Vec::new();
        for a in self.schirme.abwuerfe.iter_mut() {
            let t = &self.panzer[a.aus];
            if a.phase == Phase::Rollt {
                let l = t.lage(sim);
                let alt = a.rollen.rel;
                let frei = a.rollen.tick();
                let neu = l.mul(&a.rollen.rel);
                // (the plane's own speed there, its own way in the plane)
                let (v, om) = sim.velocity(t.koerper).unwrap_or((Vec3::ZERO, Vec3::ZERO));
                let mitte = sim.iso(t.koerper).map_or(l.pos, |i| i.pos);
                a.v = v + om.cross(neu.pos - mitte) + l.rot.rotate((a.rollen.rel.pos - alt.pos) * (1.0 / DT));
                a.lage = neu;
                let k = a.ladung.koerper;
                sim.set_iso(k, neu);
                sim.set_gravity_scale(k, 0.0);
                sim.set_layers(k, a.ladung.ebenen.0, 0);
                sim.set_velocity(k, Vec3::ZERO, Vec3::ZERO);
                if frei || t.zerstoert() {
                    sim.set_velocity(k, a.v, om + l.rot.rotate(Vec3::new(-a.rollen.kippt_v, 0.0, 0.0)));
                    (a.phase, a.zeit) = (Phase::Faellt, 0.0);
                }
            } else if a.phase != Phase::Liegt {
                a.lage = sim.iso(a.ladung.koerper).unwrap_or(a.lage);
                a.v = sim.velocity(a.ladung.koerper).map_or(a.v, |v| v.0);
            }
            if a.traegt > 0.0 && (a.phase != Phase::Rollt || a.rollen.weg > 0.0) {
                a.traegt = (a.traegt - DT / ENTLASTET).max(0.0);
                if !leichter.contains(&a.aus) {
                    leichter.push(a.aus);
                }
            }
        }
        for k in leichter {
            let drin: f64 = self.verzurrt(k).iter().map(|v| v.ladung.masse).sum();
            self.panzer[k].zuladung = drin + self.schirme.abwuerfe.iter().filter(|a| a.aus == k).map(|a| a.traegt * a.ladung.masse).sum::<f64>();
        }
    }

    /// where this load would come down if it left now, the plane going on as it does
    fn vorschau(&self, sim: &Simulation, k: usize, v: &Verzurrt) -> Option<Vorschau> {
        let t = &self.panzer[k];
        let raum = t.laderaum()?;
        let (l, (vf, _)) = (t.lage(sim), sim.velocity(t.koerper)?);
        let mut r = Rollen::neu(v, raum);
        let mut alt = r.rel;
        while !r.tick() {
            alt = r.rel;
        }
        let von = l.transform_point(r.rel.pos) + vf * r.seit;
        let mit = vf + l.rot.rotate((r.rel.pos - alt.pos) * (1.0 / DT));
        let unter = |x: f64, z: f64| {
            if let Some(r) = self.luftraum.filter(|_| flugplatz::draussen(x, z)) {
                return r.land.map_or_else(|| crate::munster::fern(None, x, z), |l| crate::land_boden::oberstes(l, self.truemmer.as_ref(), [x, z]));
            }
            let filter = Filter::mask(EBENE_WELT);
            sim.world().ray_cast(Vec3::new(x, von.y, z), -Vec3::Y, 9000.0, &filter).map_or(0.0, |(_, h)| h.point.y)
        };
        // (first to the ground below the plane, then to that of the place found)
        let hoch = v.ladung.hoch + POLSTER;
        let (p, _) = fallweg(von, mit, v.ladung.masse, unter(von.x, von.z) + hoch);
        let grund = unter(p.x, p.z);
        let (p, tempo) = fallweg(von, mit, v.ladung.masse, grund + hoch);
        let rand = crate::munster::HALB - 30.0;
        Some(Vorschau { ort: Vec3::new(p.x, grund, p.z), tempo, drin: self.luftraum.is_none_or(|r| r.land.is_some_and(|_| crate::land_boden::im_land(p.x, p.z, 60.0))) || (p.x - flugplatz::platz(p.x)).abs().max(p.z.abs()) < rand })
    }
}

impl Verzurrt {
    /// its aft end in the plane's frame
    fn hinten(&self) -> f64 {
        let h = &self.ladung.halb;
        self.rel.pos.z - self.rel.rot.rotate(Vec3::new(0.0, 0.0, 1.0)).z.abs() * h.z - self.rel.rot.rotate(Vec3::X).z.abs() * h.x
    }
}

impl Abwurf {
    /// between two ticks (k: 0 the first, 1 the second)
    pub fn zwischen(a: &Abwurf, b: &Abwurf, k: f64) -> Abwurf {
        let mut z = b.clone();
        if a.phase == b.phase && (a.lage.pos - b.lage.pos).length() < 14.0 {
            z.lage = Iso::new(a.lage.pos.lerp(b.lage.pos, k), game::nlerp(a.lage.rot, b.lage.rot, k));
            z.v = a.v.lerp(b.v, k);
            z.polster = a.polster + (b.polster - a.polster) * k;
        }
        z.zeit = (b.zeit - DT * (1.0 - k)).max(0.0);
        z.frei = (b.frei - if b.phase == Phase::Faellt { DT * (1.0 - k) } else { 0.0 }).max(0.0);
        z
    }

    /// where its side is that looks to the plane's tail, in its own frame: as far from its middle as its box goes there (it may have been backed
    /// in, a pallet stands as the forks brought it)
    pub fn achtern(&self) -> Vec3 {
        let (d, h) = (self.rollen.dreht.inverse_rotate(-Vec3::Z), self.ladung.halb);
        let weit = |d: f64, h: f64| if d.abs() > 1e-6 { h / d.abs() } else { f64::MAX };
        Vec3::new(d.x, 0.0, d.z) * weit(d.x, h.x).min(weit(d.z, h.z))
    }

    /// what holds it now: the ends of its canopies' lines (the body's upper face)
    pub fn oben(&self) -> Vec3 {
        self.lage.transform_point(Vec3::new(0.0, self.ladung.halb.y, 0.0))
    }

    /// a tick in the air or on the platform that gives way -> it is down now
    fn fallen(&mut self, sim: &mut Simulation, wasser: Option<&crate::munster::Gelaende>) -> bool {
        let l = self.ladung;
        let k = l.koerper;
        let (Some(iso), Some((v, om))) = (sim.iso(k), sim.velocity(k)) else {
            self.phase = Phase::Liegt;
            return false;
        };
        let up = iso.rot.rotate(Vec3::Y);
        if self.phase == Phase::SetztAuf {
            return self.setzt_auf(sim, &iso, v, om, up);
        }
        self.frei += DT;
        sim.set_layers(k, l.ebenen.0, if self.frei > LUFTIG { l.ebenen.1 } else { 0 });
        self.polster = hin(self.polster, if self.frei > 2.0 { 1.0 } else { 0.0 }, DT / 1.5);
        let luft = luftkraft(v, self.frei, l.masse);
        let v = v + (luft - Vec3::new(0.0, G, 0.0)) * DT;
        // ---- how it hangs: under the pull of its canopies, swinging a little; it keeps its heading
        let zieht = Vec3::new(luft.x, 0.0, luft.z) * (0.5 / G);
        let zieht = zieht * (0.62 / zieht.length().max(0.62));
        let u = self.frei + 1.7 * self.nr as f64;
        let soll = einheit(Vec3::Y + zieht + Vec3::new(0.045 * sin(1.15 * u), 0.0, 0.040 * sin(0.93 * u + 1.0)), Vec3::Y);
        let om = om + (up.cross(soll) * 2.0 - om * 1.0) * DT;
        sim.set_velocity(k, v, om);
        sim.set_gravity_scale(k, 0.0);
        // ---- is it there?
        let dick = l.hoch + POLSTER * self.polster;
        // (into the water: it lets go of its canopies there and is the water's, waten.rs)
        if wasser.and_then(|w| w.spiegel(iso.pos.x, iso.pos.z).filter(|_| w.wasser(iso.pos.x, iso.pos.z) > 0.6)).is_some_and(|s| iso.pos.y - l.hoch < s) {
            self.tempo = v.length();
            self.polster = 0.0;
            self.hergeben(sim, v * 0.6, om);
            return true;
        }
        let Some((h, n)) = darunter(sim, iso.pos, dick + 14.0, k) else {
            // (nothing under it, and yet it does not come down: it hangs in something)
            self.haengt = if self.frei > 6.0 && v.length() < 1.0 { self.haengt + 1 } else { 0 };
            if self.haengt > 30 {
                self.tempo = 0.0;
                self.hergeben(sim, v, om);
                return true;
            }
            return false;
        };
        let mut unter = [(h, n); 4];
        let mut frei = iso.pos.y - h;
        for (i, u) in unter.iter_mut().enumerate() {
            let e = iso.transform_point(Vec3::new(if i & 1 == 0 { l.halb.x } else { -l.halb.x }, 0.0, if i & 2 == 0 { l.halb.z } else { -l.halb.z }));
            if let Some(x) = darunter(sim, Vec3::new(e.x, iso.pos.y + l.halb.y, e.z), dick + l.halb.y + 14.0, k) {
                *u = x;
            }
            // (each corner by its own height over what is under it)
            frei = frei.min(e.y - u.0);
        }
        if frei > dick - v.y * DT {
            return false;
        }
        self.tempo = v.length();
        if self.tempo > BRICHT {
            // (too fast for it: what is left of its speed the ground takes)
            self.polster = 0.0;
            self.hergeben(sim, Vec3::new(0.35 * v.x, -1.0, 0.35 * v.z), om);
            return true;
        }
        // ---- the ground there: the four corners' plane
        let p = |i: usize| {
            let e = iso.transform_point(Vec3::new(if i & 1 == 0 { l.halb.x } else { -l.halb.x }, 0.0, if i & 2 == 0 { l.halb.z } else { -l.halb.z }));
            Vec3::new(e.x, unter[i].0, e.z)
        };
        let quer = (p(0) - p(3)).cross(p(1) - p(2));
        let n = einheit(if quer.y < 0.0 { -quer } else { quer }, Vec3::Y);
        let hoch = 0.25 * unter.iter().map(|u| u.0).sum::<f64>();
        self.grund = (hoch, if n.y > 0.8 { n } else { Vec3::Y });
        let rest = (iso.pos.y - l.hoch - hoch).max(0.1);
        self.bremst = v.y * v.y / (2.0 * rest);
        (self.phase, self.zeit) = (Phase::SetztAuf, 0.0);
        false
    }

    /// the cushions under it give way: it comes to rest on them, upright on the ground as that lies
    fn setzt_auf(&mut self, sim: &mut Simulation, iso: &Iso, v: Vec3, om: Vec3, up: Vec3) -> bool {
        let l = self.ladung;
        let rest = iso.pos.y - l.hoch - self.grund.0;
        self.polster = clamp(rest / POLSTER, 0.0, self.polster);
        if rest < 0.02 || self.zeit > 0.8 {
            self.hergeben(sim, Vec3::ZERO, Vec3::ZERO);
            return true;
        }
        let ab = sqrt(2.0 * self.bremst * rest).clamp(0.25, 0.9 * rest / DT);
        let halt = 1.0 - (7.0 * DT).min(1.0);
        sim.set_velocity(l.koerper, Vec3::new(v.x * halt, -ab, v.z * halt), om * 0.6 + up.cross(self.grund.1) * 4.0);
        false
    }

    /// it is its owner's again, its canopies come down beside it
    fn hergeben(&mut self, sim: &mut Simulation, v: Vec3, om: Vec3) {
        let l = self.ladung;
        sim.set_layers(l.koerper, l.ebenen.0, l.ebenen.1);
        sim.set_gravity_scale(l.koerper, 1.0);
        sim.set_velocity(l.koerper, v, om);
        self.lage = sim.iso(l.koerper).unwrap_or(self.lage);
        let unten = self.lage.transform_point(Vec3::new(0.0, -l.hoch, 0.0));
        self.platte = Iso::new(unten, self.lage.rot);
        // (a fan to one side, as they swung last)
        let n = schirme(l.masse);
        let r = schirm_r(l.masse);
        let mitte = 2.4 * self.nr as f64;
        self.liegen = (0..n).map(|i| {
            let w = mitte + (i as f64 - 0.5 * (n as f64 - 1.0)) * 0.42;
            let (s, c) = sincos(w);
            let weit = l.halb.z + r * if i % 2 == 0 { 1.05 } else { 1.95 };
            let o = unten + Vec3::new(s, 0.0, c) * weit;
            Vec3::new(o.x, darunter(sim, o + Vec3::new(0.0, 12.0, 0.0), 60.0, l.koerper).map_or(unten.y, |h| h.0), o.z)
        }).collect();
        (self.phase, self.zeit) = (Phase::Liegt, 0.0);
    }
}

/// a main canopy's radius when it is full (m)
pub fn schirm_r(masse: f64) -> f64 {
    let je = masse / schirme(masse) as f64;
    10.5 * sqrt(clamp(je / JE_SCHIRM, 0.35, 1.6))
}

// ---- the owners of the loads

impl Gefecht {
    /// what stands tied down in the hold of plane `k`
    pub fn verzurrt(&self, k: usize) -> Vec<Verzurrt> {
        let boden = self.panzer[k].laderaum().map_or(0.0, |r| r.boden);
        self.panzer.iter().filter_map(|p| {
            let (_, rel) = p.fracht.filter(|f| f.0 == k)?;
            let auf: f64 = self.auf_fahrzeug(k, p.nr).iter().map(|x| SORTEN[self.ladung.stuecke[x.0].sorte].masse).sum();
            let l = p.als_ladung();
            Some(Verzurrt { wer: Wer::Fahrzeug(p.nr), ladung: Ladung { masse: l.masse + auf, ..l }, rel })
        }).chain(self.ladung.verzurrt(k, boden)).collect()
    }

    /// what stands on a drop platform in a plane that flies, half its size
    pub fn palettiert(&self) -> Vec<(Wer, Vec3)> {
        let fliegt = |k: &usize| self.panzer[*k].laderaum().is_some() && self.panzer[*k].fliegt_hoch().is_some();
        (0..self.panzer.len()).filter(fliegt).flat_map(|k| self.verzurrt(k)).filter(|v| v.ladung.plattform).map(|v| (v.wer, v.ladung.halb)).collect()
    }

    /// vehicle `i` stands tied down in plane `k` at once, its middle `z` along the hold (for what begins in the air: tests, pictures)
    pub fn verzurren(&mut self, sim: &mut Simulation, i: usize, k: usize, z: f64) {
        let Some(raum) = self.panzer[k].laderaum() else { return };
        let p = &mut self.panzer[i];
        p.fracht = Some((k, Iso::new(Vec3::new(0.0, raum.boden + p.bau.mitte.y, z), Quat::IDENTITY)));
        sim.set_gravity_scale(p.koerper, 0.0);
        self.panzer[k].zuladung += self.panzer[i].bau.w.masse;
    }

    /// it is no longer the hold's (its weight the plane loses as it leaves, not here)
    pub fn losbinden(&mut self, sim: &mut Simulation, wer: Wer) {
        match wer {
            Wer::Fahrzeug(i) => {
                // (a lorry and its trailer leave one after the other)
                if let Some(k) = self.gespann(i) {
                    self.loesen(sim, if self.panzer[k].zug.is_some() { k } else { i });
                }
                self.mitnehmen(i);
                self.panzer[i].fracht = None;
            }
            Wer::Stueck(n) => self.ladung.los(n as usize),
        }
    }

    /// it is down, `tempo` m/s fast as its platform met the ground (6 to 8 under open canopies)
    pub fn aufgesetzt(&mut self, sim: &mut Simulation, wer: Wer, tempo: f64) {
        match wer {
            Wer::Fahrzeug(i) => {
                self.panzer[i].hart_gelandet(tempo);
                self.abladen(sim, i, tempo < HART);
            }
            Wer::Stueck(n) => self.ladung.gelandet(sim, n as usize, tempo < HART),
        }
    }
}

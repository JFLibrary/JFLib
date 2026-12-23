// raeumschnur -- (Munster, military round 3) the clearing line of the engineers' tanks: a small rocket pulls it over the field in front of the
// vehicle, it lies down, and a few seconds later it goes off from one end to the other and leaves a lane one can drive through
//
//   Werfer     what a vehicle's file says of one of its launchers (RAEUMSCHNUR in NAME_masse.jfs): its joints in the order in which they open,
//              the rocket on its rail, the folded line, where the line comes out
//   Geraet     a vehicle's launchers as they stand: which line is gone, which launcher is out, the player's key
//   Leine      a line on its way: the rocket, the line's points, what it is doing (Phase)
//   Raeumen    the lines and the mines (minen.rs) of a fight
//
// The key (V, as for everything an engineer's vehicle does) is held: the lids open, the launcher rises, the rocket leaves; let go before that and
// it all folds up again.  The vehicle stands meanwhile.  The rocket flies a fixed arc, WEIT metres far whatever the ground does, so that the lane
// falls where the picture showed it.  The line is a row of points a metre apart: behind the rocket they follow the way it flew and hang through
// between it and the vehicle; when it is down each of them falls and lies where it meets the ground or a vehicle.  Nothing of this is the real thing's measure: it is made to be seen.

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use physics::math::{clamp, sin, sqrt};
use physics::{Filter, Iso, Quat, Simulation, Vec3};

use crate::bauart::Gelenk;
use crate::daten::Daten;
use crate::gefecht::{Gefecht, Was};
use crate::minen::Mine;
use crate::munster::stufe;
use crate::panzer::{gelenk_iso, Panzer};
use crate::spiel::DT;
use crate::umfeld::{Laut, LautArt};
use crate::waffen::{Munition, Waffe, GRANATE_40};
use crate::welt::{EBENE_PANZER, EBENE_WELT};

/// the points of a line lie this far apart (m); from the rocket back: a bare rope, the charge, the rope that holds it to the vehicle
pub const GLIED: f64 = 1.0;
pub const VORLAUF: usize = 2;
pub const LADUNG: usize = 54;
pub const HALTESEIL: usize = 17;
pub const PUNKTE: usize = VORLAUF + LADUNG + HALTESEIL + 1;
/// how far the rocket flies over the ground (a little less than the line is long: it comes down slack), in how many seconds
pub const WEIT: f64 = 69.0;
pub const FLUGZEIT: f64 = 3.3;
/// how deep the line hangs through under the way the rocket flew (m), what the air leaves of its fall in a tick, how long it swings to the sides (s)
const HANG: f64 = 8.0;
const LUFT: f64 = 0.985;
const WELLT: f64 = 0.8;
/// this part of its way it needs to come before the vehicle's middle from its launcher at the side
const SCHWENK: f64 = 0.22;
/// how fast it is at the end of its rail (m/s), how hard it is pushed on it (m/s²)
const RAMPE: f64 = 120.0;
/// from lying to going off (s), how fast that runs along the line (m/s), every how many points something is heard and seen of it
pub const WARNUNG: f64 = 6.0;
pub const LAUF: f64 = 60.0;
const JE: usize = 2;
/// half the width of the lane it clears
pub const GASSE: f64 = 2.7;
/// seconds beside a lorry until a new line is in
pub const NACHLADEN: u8 = 8;
/// what one piece of it does to who stands too near: thin steel, tyres, a track that lies on it
pub const RAEUMSCHNUR: Waffe = Waffe { name: "Räumschnur", munition: Munition::Spreng, kaliber: 100.0, durchschlag: 10.0, wirkung: 0.35, spreng: 4.5, ladung: 0.3, scharf: 0.0, ..GRANATE_40 };

/// one launcher of a vehicle
#[derive(Clone, Debug, PartialEq)]
pub struct Werfer {
    /// the joints that open, one after the other (they shut the other way round)
    pub folge: Vec<usize>,
    /// the rocket's way on its rail; what is gone with it, the folded line, its rope (their joints only say so)
    pub rakete: usize,
    pub leine: Vec<usize>,
    /// where the line is tied to the rocket (in the rocket's frame), where it comes out of its box (in the hull's)
    pub heck: Vec3,
    pub austritt: Vec3,
}

impl Werfer {
    pub fn lesen(d: &Daten, gelenke: &[Gelenk]) -> Result<Vec<Werfer>, String> {
        let mut out = Vec::new();
        for w in d.get("RAEUMSCHNUR").and_then(|v| v.liste()).unwrap_or(&[]) {
            let nr = |n: &str| gelenke.iter().position(|g| g.name == n).ok_or_else(|| alloc::format!("RAEUMSCHNUR: das Gelenk {n} gibt es nicht"));
            let wort = |n: &str| w.get(n).and_then(|v| v.text()).ok_or_else(|| alloc::format!("RAEUMSCHNUR: {n} fehlt")).and_then(nr);
            let ort = |n: &str| w.get(n).and_then(|v| v.zahlen::<3>()).map(|a| Vec3::new(a[0], a[1], a[2])).ok_or_else(|| alloc::format!("RAEUMSCHNUR: {n} fehlt"));
            let folge: Vec<usize> = w.get("folge").and_then(|v| v.liste()).ok_or("RAEUMSCHNUR: folge fehlt")?.iter().map(|v| nr(v.text().unwrap_or(""))).collect::<Result<_, _>>()?;
            let leine: Vec<usize> = match w.get("leine") {
                Some(v) if v.liste().is_some() => v.liste().unwrap_or(&[]).iter().map(|v| nr(v.text().unwrap_or(""))).collect::<Result<_, _>>()?,
                _ => alloc::vec![wort("leine")?],
            };
            out.push(Werfer { folge, rakete: wort("rakete")?, leine, heck: ort("heck")?, austritt: ort("austritt")? });
        }
        Ok(out)
    }
}

impl crate::bauart::Bauart {
    /// this joint is a rocket or a line, and with this value it is not there any more
    pub fn schnur_fort(&self, k: usize, wert: f64) -> bool {
        self.schnur.iter().any(|w| w.rakete == k || w.leine.contains(&k)) && wert == self.gelenke[k].bis
    }
}

/// a vehicle's launchers as they stand
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Geraet {
    /// these lines are gone
    pub weg: [bool; 2],
    /// the launcher that is out or on its way
    pub an: Option<usize>,
    /// the key, held; it was let go since the last shot
    pub haelt: bool,
    frei: bool,
    /// the rocket's speed on the rail; it burns: nothing stops it any more
    tempo: f64,
    zuendet: bool,
    /// it left in this tick
    pub(crate) los: Option<usize>,
    /// its line is still in the air: the launcher stays up
    pub(crate) fliegt: bool,
    /// seconds a lorry has been at it
    laedt: u8,
}

impl Geraet {
    /// how many lines are there
    pub fn da(&self, b: &crate::bauart::Bauart) -> usize {
        (0..b.schnur.len()).filter(|&s| !self.weg[s]).count()
    }

    /// a second beside a lorry -> whether one was missing
    pub(crate) fn nachladen(&mut self, b: &crate::bauart::Bauart, gelenke: &mut [f64]) -> bool {
        let Some(s) = (0..b.schnur.len()).find(|&s| self.weg[s]).filter(|_| self.an.is_none()) else { return false };
        self.laedt += 1;
        if self.laedt >= NACHLADEN {
            (self.laedt, self.weg[s]) = (0, false);
            for &k in b.schnur[s].leine.iter().chain([&b.schnur[s].rakete]) {
                gelenke[k] = b.gelenke[k].ruhe;
            }
        }
        true
    }
}

fn hin(a: f64, b: f64, je: f64) -> f64 {
    if a < b { (a + je).min(b) } else { (a - je).max(b) }
}

/// the turn that takes one direction into another by the shortest way
fn drehung(a: Vec3, b: Vec3) -> Quat {
    let k = a.cross(b);
    Quat::new(k.x, k.y, k.z, 1.0 + a.dot(b)).normalize()
}

impl Panzer {
    /// it carries clearing lines
    pub fn raeumt(&self) -> bool {
        !self.bau.schnur.is_empty()
    }

    /// the launchers' joints, a tick: out while the key is held and the vehicle stands, then the rocket leaves; else home again
    pub(crate) fn schnur_tick(&mut self) {
        self.raeumt.los = None;
        if !self.raeumt() {
            return;
        }
        let b = self.bau.clone();
        if !self.raeumt.haelt {
            self.raeumt.frei = true;
        }
        let steht = self.fahrt.abs() < 0.3 && !self.zerstoert() && !self.arbeitet;
        let will = self.raeumt.haelt && self.raeumt.frei && steht;
        if self.raeumt.an.is_none() && will {
            self.raeumt.an = (0..b.schnur.len()).find(|&s| !self.raeumt.weg[s]);
            self.raeumt.zuendet = false;
        }
        let Some(s) = self.raeumt.an else { return };
        let w = &b.schnur[s];
        if self.raeumt.zuendet && !self.raeumt.weg[s] {
            // ---- on its rail
            let g = &b.gelenke[w.rakete];
            self.raeumt.tempo += RAMPE * DT;
            let x = &mut self.gelenke[w.rakete];
            *x = hin(*x, g.bis, self.raeumt.tempo * DT);
            if *x == g.bis {
                for &k in &w.leine {
                    self.gelenke[k] = b.gelenke[k].bis;
                }
                self.raeumt.weg[s] = true;
                (self.raeumt.los, self.raeumt.fliegt, self.raeumt.frei) = (Some(s), true, false);
            }
        } else if self.raeumt.fliegt || will && !self.raeumt.weg[s] {
            // ---- the lids, then the launcher
            match w.folge.iter().find(|&&k| self.gelenke[k] != b.gelenke[k].bis) {
                Some(&k) => self.gelenke[k] = hin(self.gelenke[k], b.gelenke[k].bis, b.gelenke[k].tempo * DT),
                None if !self.raeumt.fliegt => (self.raeumt.zuendet, self.raeumt.tempo) = (true, 0.0),
                None => {}
            }
        } else {
            match w.folge.iter().rev().find(|&&k| self.gelenke[k] != b.gelenke[k].ruhe) {
                Some(&k) => self.gelenke[k] = hin(self.gelenke[k], b.gelenke[k].ruhe, b.gelenke[k].tempo * DT),
                None => self.raeumt.an = None,
            }
        }
    }

    /// how far a launcher is out: 0 shut .. 1 the rocket may leave
    pub fn schnur_bereit(&self) -> f64 {
        let Some(w) = self.raeumt.an.map(|s| &self.bau.schnur[s]) else { return 0.0 };
        let je: Vec<(f64, f64)> = w.folge.iter().map(|&k| { let g = &self.bau.gelenke[k]; ((g.bis - g.ruhe).abs() / g.tempo.max(1e-6), (self.gelenke[k] - g.ruhe).abs() / (g.bis - g.ruhe).abs().max(1e-9)) }).collect();
        let ganz: f64 = je.iter().map(|x| x.0).sum();
        je.iter().map(|x| x.0 * x.1).sum::<f64>() / ganz.max(1e-9)
    }
}

/// what a line is doing
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// the rocket flies and pulls it, then it falls
    Flug,
    /// it lies: the seconds until it goes off
    Liegt(f64),
    /// it goes off, so far from its near end (m)
    Zuendung(f64),
}

/// a line on its way
#[derive(Clone, Debug, PartialEq)]
pub struct Leine {
    pub nr: u32,
    /// whose it is, which of its launchers
    pub von: usize,
    pub werfer: usize,
    pub phase: Phase,
    /// seconds since the rocket left
    pub seit: f64,
    /// the rocket's frame; it lies on the ground
    pub rakete: Iso,
    pub unten: bool,
    /// from the rocket back, those that are out (their number), where each was a tick ago
    pub punkte: Vec<Vec3>,
    alt: Vec<Vec3>,
    /// where the arc begins, which way over the ground, its rise there; how far it is on it (0 .. 1)
    ab: Vec3,
    pub richtung: Vec3,
    /// from its launcher to before the vehicle's middle
    quer: Vec3,
    steigt: f64,
    ziel_y: f64,
    u: f64,
    /// seconds since the rocket came down
    faellt: f64,
    /// the vehicle drove away from under it: its rope slipped out of the box
    los: bool,
    /// the rocket's frame as it left, where the line is tied to it
    rot: Quat,
    d0: Vec3,
    heck: Vec3,
    /// how many mines it took away
    pub geraeumt: u32,
}

/// the ground (or a vehicle's roof) under a place, from a little above it
fn unter(sim: &Simulation, p: Vec3, hoch: f64, tief: f64) -> Option<f64> {
    sim.world().ray_cast(p + Vec3::new(0.0, hoch, 0.0), -Vec3::Y, hoch + tief, &Filter::mask(EBENE_WELT | EBENE_PANZER)).map(|(_, h)| h.point.y)
}

/// a vehicle's way forward on the level
fn voraus(l: &Iso) -> Vec3 {
    let v = l.rot.rotate(crate::panzer::VORN);
    crate::panzer::einheit(Vec3::new(v.x, 0.0, v.z), crate::panzer::VORN)
}

/// from a place to the line straight ahead of a vehicle's middle: its launchers stand left and right of that, the lane is to lie before it
fn zur_mitte(l: &Iso, voraus: Vec3, von: Vec3) -> Vec3 {
    let d = Vec3::new(l.pos.x - von.x, 0.0, l.pos.z - von.z);
    d - voraus * d.dot(voraus)
}

/// where a line of this vehicle would lie: from the near end of its charge to the far one on the level, the way over the ground
pub fn vorschau(p: &Panzer, sim: &Simulation) -> Option<[Vec3; 2]> {
    let s = p.raeumt.an.or_else(|| (0..p.bau.schnur.len()).find(|&s| !p.raeumt.weg[s]))?;
    let w = &p.bau.schnur[s];
    let l = p.lage(sim);
    let v = voraus(&l);
    let a = l.transform_point(w.austritt);
    let a = a + zur_mitte(&l, v, a);
    let ort = |weit: f64| {
        let q = a + v * weit;
        Vec3::new(q.x, unter(sim, Vec3::new(q.x, a.y, q.z), 12.0, 60.0).unwrap_or(a.y), q.z)
    };
    Some([ort(NAH), ort(FERN)])
}

/// the two ends of the charge over the ground from where the line comes out: the rope and the way up take some of
/// its length (measured on the level, both vehicles within 0.3 m; --test raeumen compares each shot with it)
pub const NAH: f64 = 14.25;
pub const FERN: f64 = 66.5;

impl Leine {
    fn neu(nr: u32, p: &Panzer, werfer: usize, sim: &Simulation) -> Leine {
        let w = &p.bau.schnur[werfer];
        let l = p.lage(sim);
        let rakete = gelenk_iso(&p.bau, &l, p.turm, p.rohr, &p.gelenke, w.rakete);
        let d0 = crate::panzer::einheit(rakete.rot.rotate(p.bau.gelenke[w.rakete].achse), Vec3::Y);
        let flach = voraus(&l);
        let ab = rakete.transform_point(w.heck);
        let quer = zur_mitte(&l, flach, ab);
        let ziel = l.transform_point(w.austritt) + quer + flach * WEIT;
        let ziel_y = unter(sim, Vec3::new(ziel.x, ab.y, ziel.z), 30.0, 90.0).unwrap_or(ab.y - 2.0);
        let steigt = clamp(d0.y / sqrt(d0.x * d0.x + d0.z * d0.z).max(0.2), 0.45, 1.0);
        Leine { nr, von: p.nr, werfer, phase: Phase::Flug, seit: 0.0, rakete, unten: false, punkte: alloc::vec![ab, ab], alt: alloc::vec![ab, ab], ab, richtung: flach, quer, steigt, ziel_y, u: 0.0, faellt: 0.0, los: false, rot: rakete.rot, d0, heck: w.heck, geraeumt: 0 }
    }

    /// the arc: where the rocket's tail is, where it points
    fn bahn(&self, u: f64) -> (Vec3, Vec3) {
        let x = WEIT * u;
        let y = self.steigt * x * (1.0 - u) + (self.ziel_y - self.ab.y) * u;
        let dy = self.steigt * (1.0 - 2.0 * u) + (self.ziel_y - self.ab.y) / WEIT;
        // (on its first metres it swings before the vehicle's middle)
        let t = (u / SCHWENK).min(1.0);
        let (s, ds) = (t * t * (3.0 - 2.0 * t), 6.0 * t * (1.0 - t) / (SCHWENK * WEIT));
        (self.ab + self.richtung * x + self.quer * s + Vec3::new(0.0, y, 0.0), crate::panzer::einheit(self.richtung + self.quer * ds + Vec3::new(0.0, dy, 0.0), Vec3::Y))
    }

    /// the charge's points: their numbers from its near end to its far one
    pub fn ladung() -> impl Iterator<Item = usize> {
        (VORLAUF..=VORLAUF + LADUNG).rev()
    }

    /// a tick for those of its points from `ab` on that lie or fall, the last one tied to the vehicle until that drives away
    fn fallen(&mut self, sim: &Simulation, austritt: Vec3, ab: usize) {
        let n = self.punkte.len();
        self.los |= (austritt - self.punkte[n - 2]).length() > 3.0 * GLIED;
        if !self.los {
            (self.punkte[n - 1], self.alt[n - 1]) = (austritt, austritt);
        }
        for i in ab..n - usize::from(!self.los) {
            let (p, a) = (self.punkte[i], self.alt[i]);
            let v = (p.y - a.y) * LUFT - 9.81 * DT * DT;
            // (falling it goes a little to both sides: it is longer than the way it lies)
            let k = i as f64;
            let seite = if self.faellt < WELLT { (0.20 * sin(0.83 * k + self.nr as f64) + 0.09 * sin(1.9 * k)) * DT / WELLT } else { 0.0 };
            let mut q = p + Vec3::new(-self.richtung.z * seite, v, self.richtung.x * seite);
            self.alt[i] = p;
            if let Some(y) = unter(sim, Vec3::new(q.x, p.y, q.z), 0.6, 0.06 - v.min(0.0)).map(|y| y + 0.05).filter(|&y| y > q.y) {
                // (it lies)
                q = Vec3::new(p.x, y, p.z);
                self.alt[i] = q;
            }
            self.punkte[i] = q;
        }
    }

    /// a tick in the air: behind the rocket the line follows the way it flew and hangs through; when the rocket is down every point falls
    fn fliegen(&mut self, sim: &Simulation, austritt: Vec3) {
        self.seit += DT;
        if self.unten {
            self.fallen(sim, austritt, 1);
            self.faellt += DT;
            return;
        }
        // ---- the rocket: its motor still pushes it for a moment after the rail, at the end of the line it is held back
        let v = (0.6 + self.seit).min(1.0) * (1.0 - 0.55 * stufe(0.85, 1.0, self.u));
        self.u = (self.u + v * DT / FLUGZEIT).min(1.0);
        let (mut q, d) = self.bahn(self.u);
        let boden = unter(sim, q, 3.0, 3.0).filter(|&y| self.u > 0.15 && y > q.y - 0.05);
        if let Some(y) = boden {
            q.y = y + 0.05;
        }
        self.unten = boden.is_some() || self.u >= 1.0;
        let rot = drehung(self.d0, if self.unten { self.richtung } else { d }).mul(self.rot);
        self.rakete = Iso::new(q - rot.rotate(self.heck), rot);
        // ---- the way it flew, from it back: how long it is up to each of its samples
        const M: usize = 48;
        let mut weg = [(q, 0.0f64); M + 1];
        for k in 1..=M {
            let p = self.bahn(self.u * (M - k) as f64 / M as f64).0;
            weg[k] = (p, weg[k - 1].1 + (p - weg[k - 1].0).length());
        }
        let lang = weg[M].1.clamp(0.01, (PUNKTE - 1) as f64 * GLIED);
        let n = (lang / GLIED) as usize + 2;
        let n = n.min(PUNKTE);
        let (durch, zum_kasten) = (HANG * stufe(0.0, 0.5, self.u), austritt - self.ab);
        self.punkte.clear();
        let mut j = 0;
        for i in 0..n {
            // (0 at the rocket, 1 where it comes out of its box)
            let s = if i == n - 1 { 1.0 } else { (i as f64 * GLIED / lang).min(1.0) };
            let hier = s * weg[M].1;
            while j < M - 1 && weg[j + 1].1 < hier {
                j += 1;
            }
            let (a, b) = (weg[j], weg[j + 1]);
            let p = a.0.lerp(b.0, ((hier - a.1) / (b.1 - a.1).max(1e-9)).min(1.0)) + zum_kasten * (s * s * s) - Vec3::new(0.0, durch * 4.0 * s * (1.0 - s), 0.0);
            // (over the ground, over the vehicle's own roof)
            self.punkte.push(if i == 0 || i == n - 1 { p } else { unter(sim, p, 6.0, 0.05).map_or(p, |y| Vec3::new(p.x, p.y.max(y + 0.05), p.z)) });
        }
        self.alt.clone_from(&self.punkte);
    }

    /// all of its charge lies
    fn liegt(&self, sim: &Simulation) -> bool {
        self.unten && self.punkte.len() == PUNKTE && Self::ladung().all(|i| self.alt[i] == self.punkte[i] && unter(sim, self.punkte[i], 0.4, 0.2).is_some())
    }
}

/// the lines and the mines
#[derive(Clone, Debug, Default)]
pub struct Raeumen {
    pub leinen: Vec<Leine>,
    nr: u32,
    /// the mines there are, as they were laid; every change of one is counted
    pub minen: Arc<Vec<Mine>>,
    pub(crate) anfang: Arc<Vec<Mine>>,
    pub stand: u32,
    /// the box round them all [x0, z0, x1, z1]
    pub(crate) feld: [f64; 4],
    /// mines that went off under a vehicle since they were laid
    pub ausgeloest: u32,
}

impl Gefecht {
    /// the lines of a tick: a rocket that left, those in the air, those that lie, those that go off
    pub(crate) fn schnur_tick(&mut self, sim: &mut Simulation, laute: &mut Vec<Laut>) {
        for i in 0..self.panzer.len() {
            let Some(s) = self.panzer[i].raeumt.los.take() else { continue };
            self.raeumen.nr += 1;
            let l = Leine::neu(self.raeumen.nr, &self.panzer[i], s, sim);
            laute.push(Laut { art: LautArt::Raketenstart, ort: l.ab });
            self.raeumen.leinen.push(l);
            if i == self.mein {
                self.ansage = Some("Die Rakete zieht die Räumschnur über das Feld.");
            }
        }
        let mut leinen = core::mem::take(&mut self.raeumen.leinen);
        leinen.retain_mut(|l| self.leine_tick(sim, l, laute));
        self.raeumen.leinen = leinen;
        for (i, p) in self.panzer.iter_mut().enumerate().filter(|(_, p)| p.raeumt()) {
            p.raeumt.fliegt = self.raeumen.leinen.iter().any(|l| l.von == i && l.phase == Phase::Flug);
        }
    }

    /// -> it is still there
    fn leine_tick(&mut self, sim: &mut Simulation, l: &mut Leine, laute: &mut Vec<Laut>) -> bool {
        let p = &self.panzer[l.von];
        let austritt = p.lage(sim).transform_point(p.bau.schnur[l.werfer].austritt);
        if l.phase != Phase::Flug {
            // (the rope: over the vehicle's roof as long as that stands there, then on the ground)
            l.fallen(sim, austritt, VORLAUF + LADUNG + 1);
        }
        match l.phase {
            Phase::Flug => {
                l.fliegen(sim, austritt);
                // (what hangs somewhere for good goes off there)
                if l.liegt(sim) || l.seit > FLUGZEIT + 5.0 {
                    l.phase = Phase::Liegt(WARNUNG);
                    if l.von == self.mein {
                        self.ansage = Some("Die Räumschnur liegt und zündet gleich. Abstand halten!");
                    }
                }
            }
            Phase::Liegt(rest) if rest > DT => l.phase = Phase::Liegt(rest - DT),
            Phase::Liegt(_) => l.phase = Phase::Zuendung(0.0),
            Phase::Zuendung(weit) => {
                let bis = weit + LAUF * DT;
                l.phase = Phase::Zuendung(bis);
                for (k, i) in Leine::ladung().enumerate().filter(|(k, _)| k % JE == 0) {
                    let hier = k as f64 * GLIED;
                    if hier < weit || hier >= bis {
                        continue;
                    }
                    let ort = l.punkte[i];
                    let mut still = Vec::new();
                    // (a blast on a place for practice wakes no crew)
                    let (an, vorher) = (self.an, self.vorfall_nr());
                    self.sprengen(sim, ort, &RAEUMSCHNUR, l.von, None, l.nr * 64 + k as u32, &mut still);
                    self.an = an;
                    if let Some(v) = self.vorfaelle.iter_mut().find(|v| v.nr == vorher + 1) {
                        (v.was, v.richtung) = (Was::Raeumung, l.richtung);
                    }
                    laute.extend(still.into_iter().filter(|x| x.art != LautArt::Sprengung || k % (4 * JE) == 0));
                    l.geraeumt += self.raeumen.wegraeumen(ort, l.richtung, 0.5 * JE as f64 * GLIED + 0.6, GASSE);
                }
                if bis > LADUNG as f64 * GLIED {
                    if l.von == self.mein {
                        self.ansage = Some(if l.geraeumt > 0 { "Die Gasse ist geräumt." } else { "Die Räumschnur ist gezündet. Hier lagen keine Minen." });
                    }
                    return false;
                }
            }
        }
        true
    }
}

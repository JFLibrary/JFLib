// schwimmen -- (Munster, water) the vehicles whose hull carries them: from the bank through the river and out again.  How a hull floats is
// wasser.rs, how deep anything wades and when it is lost waten.rs; nothing here knows a certain vehicle, its measures say everything
// (WASSER in *_masse.jfs, content/fahrzeuge/FAHRZEUG.md)
//
//   ready        one key brings it into shape for the water: the vane at the bow comes up, lids open, pipes rise (the joints for "schwimmen"),
//                the bilge pumps run, the driver puts his head out of his hatch where the vane stands before his periscope.  In deep water
//                without all that it floats too, but fills slowly, and its screws or jets do nothing yet
//   antreiben    the drive in the water: screws, jets or the tracks push at their places as far as those are under water, so hard that the
//                hull just reaches its speed (`voll`); it steers with rudders or screws that swing, else with one side more than the other
//   zulauf       what runs in and what the pumps throw out: the holes under the water line, the bow wave over an open hull
//   Wellig       the river is never quite still: small waves, and those that others make, rock what floats in them
//   crews        make ready before the bank, wait until it is, swim across, put everything away on the other side; netz(): their ways over
//                the river, which only they know

use alloc::vec::Vec;

use physics::math::{atan2, clamp, max, min, sin, sincos, sqrt};
use physics::{Iso, Simulation, Vec3};

use crate::bauart::{Bauart, Bewegung, Nutzen};
use crate::gefecht::Gefecht;
use crate::panzer::{hin, Auftrag, Befehl, Panzer, Platz, VORN};
use crate::sicht::Fahrersicht;
use crate::spiel::DT;
use crate::wasser::{Gewaesser, Nass, Schub, DICHTE, WELLEN, WIDERSTAND};

/// a hole a shell made: where (the vehicle's frame), how much runs through it with a metre of water over it (m³/s)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loch {
    pub ort: Vec3,
    pub weit: f64,
}

/// what a vehicle that swims has besides its hull
#[derive(Clone, Debug, PartialEq)]
pub struct Schwimmwerk {
    /// its crew wants it ready for the water; how far that is (0 .. 1: everything stands where it belongs)
    pub bereit: bool,
    pub stand: f64,
    /// how hard its left and its right drive push (-1 astern .. 1), where the rudders stand (-1 left .. 1 right)
    pub schub: [f64; 2],
    pub ruder: f64,
    /// how much the pumps throw out just now (0 .. 1)
    pub pumpt: f64,
    pub loecher: Vec<Loch>,
    /// the waves of others that reach it (m)
    pub wellen: f64,
    /// how long it has been in the water (s: where the waves are), how long out of it (a crew of the computer's)
    uhr: f64,
    trocken: f64,
    /// water it cannot wade through close before it
    vor_wasser: bool,
    /// the throttle, how hard it pushes at full throttle ahead and astern (N)
    gas: f64,
    voll: [f64; 2],
    /// how far ahead of its weight its hull carries it (m)
    trimm: f64,
}

/// so long the lids, pipes and pumps of one without joints for the water take (s)
const FERTIG: f64 = 2.5;
/// not ready: so much of its room runs in each second (standing; the bow wave of 2 m/s as much again)
const UNDICHT: f64 = 0.0024;
/// its deck awash: through every hatch
const UEBERSPUELT: [f64; 2] = [0.985, 0.05];
/// the pumps (m³/s): with every hull, and for each m³ of its room; what always gets in through the seals (of its room each second)
const PUMPE: [f64; 2] = [0.008, 0.0009];
const SICKERT: f64 = 0.0004;
/// a hole as wide as the shell, torn open: m³/s for its width in m squared, a metre under the level
const LOCH: f64 = 6.2;
/// more than so many one does not count
const LOECHER: usize = 24;
/// what an unready drive still does: tracks in the water, wheels that only paddle
const UNFERTIG: [f64; 2] = [0.55, 0.12];
/// where a single screw without a rudder steers with the front wheels: as if it swung so far (rad)
const RAEDER: f64 = 0.42;
/// the driver turns on the spot with so much throttle
const DREHEN: f64 = 0.40;
/// the river's own small waves (m)
const WELLE: f64 = 0.022;

impl Schwimmwerk {
    pub fn neu(bau: &Bauart) -> Schwimmwerk {
        Schwimmwerk { bereit: false, stand: 0.0, schub: [0.0; 2], ruder: 0.0, pumpt: 0.0, loecher: Vec::new(), wellen: 0.0, uhr: 0.0, trocken: 0.0, vor_wasser: false, gas: 0.0, voll: voll(bau), trimm: trimm(bau) }
    }

    /// everything stands where it belongs, the pumps run
    pub fn fertig(&self) -> bool {
        self.bereit && self.stand >= 1.0
    }

    /// holes closed: a recovery vehicle beside it -> whether there was one
    pub(crate) fn flicken(&mut self) -> bool {
        self.loecher.pop().is_some()
    }
}

/// the height (its frame) at which it floats level: there the hull carries what it weighs
fn schwimmlinie(bau: &Bauart) -> f64 {
    let a = &bau.wasser;
    let traegt = |s: f64| a.rumpf.iter().map(|k| DICHTE * k.raum() * taucht(k, s)).sum::<f64>();
    let (mut lo, mut hi) = a.rumpf.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), k| (l.min(k.mitte.y - k.halb.y), h.max(k.mitte.y + k.halb.y)));
    for _ in 0..40 {
        let m = 0.5 * (lo + hi);
        if traegt(m) < bau.w.masse { lo = m } else { hi = m }
    }
    hi
}

/// how much of a box is under water up to that height
fn taucht(k: &crate::wasser::Kasten, s: f64) -> f64 {
    clamp((s - k.mitte.y + k.halb.y) / (2.0 * k.halb.y), 0.0, 1.0)
}

/// how far ahead of its weight the hull carries it when it floats level (m).  The game knows a vehicle's weight only as the middle of its box; the
/// real one is loaded so that it floats level, and so is this one while it does (`antreiben`)
fn trimm(bau: &Bauart) -> f64 {
    if !bau.schwimmer() {
        return 0.0;
    }
    let s = schwimmlinie(bau);
    let (m, z) = bau.wasser.rumpf.iter().map(|k| (k.raum() * taucht(k, s), k.mitte.z)).fold((0.0, 0.0), |(m, z), (v, o)| (m + v, z + v * o));
    z / max(m, 1e-6) - bau.mitte.z
}

/// how hard its drive pushes at full throttle ahead and astern (N): as hard as the water holds the hull back at the speeds its measures say,
/// floating level in still water
fn voll(bau: &Bauart) -> [f64; 2] {
    let a = &bau.wasser;
    if !a.schwimmt() {
        return [0.0; 2];
    }
    let hi = schwimmlinie(bau);
    let flaeche = a.rumpf.iter().map(|k| 4.0 * k.halb.x * k.halb.y * taucht(k, hi)).sum::<f64>();
    a.tempo.map(|v| (0.5 * DICHTE * WIDERSTAND[2] * flaeche * v + WELLEN[2] * bau.w.masse) * v)
}

/// with what it steers in the water
#[derive(Clone, Copy, Debug, PartialEq)]
enum Lenkung {
    /// the push swings to the side, so far at most (rad)
    Schwenkt(f64),
    /// one side pushes more than the other
    Seiten,
}

fn lenkung(bau: &Bauart) -> Lenkung {
    if let Some(g) = bau.gelenke.iter().find(|g| g.nutzen == Nutzen::Ruder) {
        return Lenkung::Schwenkt(g.bis.abs());
    }
    if bau.wasser.schub == Schub::Kette || bau.wasser.punkte.len() > 1 { Lenkung::Seiten } else { Lenkung::Schwenkt(RAEDER) }
}

/// where it pushes, on which side (0 left, 1 right, 2 the middle)
fn punkte(bau: &Bauart) -> Vec<(Vec3, usize)> {
    let a = &bau.wasser;
    if a.punkte.is_empty() {
        // (tracks: the lower run, a little behind the middle)
        return [bau.spur, -bau.spur].map(|x| (Vec3::new(x, 0.30, -0.25 * bau.halb.z), usize::from(x < 0.0))).to_vec();
    }
    // (a single one pushes along the middle wherever it sits: its driver would hold against it all the way)
    if let [p] = a.punkte[..] {
        return alloc::vec![(Vec3::new(0.0, p.y, p.z), 2)];
    }
    a.punkte.iter().map(|p| (*p, if p.x > 0.05 { 0 } else if p.x < -0.05 { 1 } else { 2 })).collect()
}

impl Panzer {
    /// the eye of the driver whose head is out of the hatch because the vane stands before his periscope
    pub fn schaut_heraus(&self) -> Option<Vec3> {
        self.bau.wasser.auge.filter(|_| self.schwimmen.stand > 0.3)
    }

    /// how the driver sees out now
    pub fn fahrersicht(&self) -> Fahrersicht {
        if self.schaut_heraus().is_some() { Fahrersicht::Luke } else { self.bau.fahrersicht() }
    }

    pub fn fahrerauge(&self, gier: f64) -> Vec3 {
        match self.schaut_heraus() {
            Some(o) => {
                let (s, c) = sincos(gier);
                o + Vec3::new(0.09 * s, 0.0, 0.09 * (c - 1.0))
            }
            None => self.bau.fahrerauge(gier),
        }
    }

    /// his hatch stands open
    pub(crate) fn luke_offen(&self, bemannt: bool) -> bool {
        self.schwimmen.bereit && self.bau.wasser.auge.is_some() || bemannt && self.platz == Platz::Fahrer && self.bau.fahrersicht() == Fahrersicht::Luke
    }

    /// it floats (the water carries at least half of it)
    pub fn treibt(&self) -> bool {
        self.wasser.schwimmt(self.bau.w.masse)
    }

    /// the key: ready for the water, or back into shape for the road -> what the crew says
    pub fn schwimmbereit_machen(&mut self) -> Option<&'static str> {
        if !self.bau.schwimmer() || self.bau.nachlaeufer() || self.zerstoert() || self.fracht.is_some() {
            return None;
        }
        let s = &mut self.schwimmen;
        s.bereit = !s.bereit;
        Some(match (s.bereit, self.wasser.tiefe > self.bau.wasser.watet) {
            (true, _) => "Schwimmbereit machen: Schwallbrett hoch, Lenzpumpen an.",
            (false, false) => "Schwallbrett runter, Lenzpumpen aus.",
            (false, true) => "Schwallbrett runter: So läuft Wasser hinein!",
        })
    }

    /// after the physics' step: the joints for the water; -> before that the drive has said how it pushes
    pub(crate) fn schwimmen_tick(&mut self) {
        if !self.bau.schwimmer() || self.zerstoert() {
            return;
        }
        let s = &mut self.schwimmen;
        let mut stand = None;
        for (g, w) in self.bau.gelenke.iter().zip(self.gelenke.iter_mut()) {
            match (g.nutzen, g.art) {
                (Nutzen::Schwimmen, _) => {
                    *w = hin(*w, if s.bereit { g.bis } else { g.ruhe }, g.tempo * DT);
                    let teil = if g.bis == g.ruhe { 1.0 } else { (*w - g.ruhe) / (g.bis - g.ruhe) };
                    stand = Some(min(stand.unwrap_or(1.0), teil));
                }
                (Nutzen::Ruder, _) => {
                    let soll = g.ruhe + if s.ruder >= 0.0 { s.ruder * (g.bis - g.ruhe) } else { -s.ruder * (g.von - g.ruhe) };
                    *w = hin(*w, soll, g.tempo * DT);
                }
                // (its place says to which side it belongs)
                (Nutzen::Propeller, Bewegung::Dauer) => {
                    let je = if g.ort.x > 0.05 { s.schub[0] } else if g.ort.x < -0.05 { s.schub[1] } else { 0.5 * (s.schub[0] + s.schub[1]) };
                    *w = game::camera::wrap_angle(*w + g.tempo * je * DT);
                }
                _ => {}
            }
        }
        s.stand = stand.unwrap_or_else(|| hin(s.stand, f64::from(u8::from(s.bereit)), DT / FERTIG));
    }
}

/// what runs into a hull that floats in this tick (m³/s; less than 0: the pumps win).  `nass`: how it lay in the water in the last one
pub(crate) fn zulauf(p: &mut Panzer, l: &Iso, nass: Option<Nass>) -> f64 {
    let raum = p.wasser.rumpf.raum();
    let motor = p.drehzahl > 100.0 || p.bau.nachlaeufer();
    let mut q = p.wasser.leck + raum * SICKERT;
    if let Some(y) = p.wasser.spiegel {
        q += p.schwimmen.loecher.iter().map(|h| h.weit * sqrt(max(y - l.transform_point(h.ort).y, 0.0))).sum::<f64>();
    }
    let v = nass.map_or(0.0, |n| n.fahrt.dot(l.rot.rotate(VORN)).abs());
    if p.wasser.tiefe > p.bau.wasser.watet - 0.1 {
        q += raum * UNDICHT * (1.0 - p.schwimmen.stand) * (1.0 + 0.5 * v);
    }
    if nass.is_some_and(|n| n.teil > UEBERSPUELT[0]) {
        q += raum * UEBERSPUELT[1];
    }
    let pumpen = if motor && !p.wasser.abgesoffen && !p.zerstoert() { p.schwimmen.stand * (PUMPE[0] + PUMPE[1] * raum) } else { 0.0 };
    // (they throw out what is there, hardly anything while only the seals drip)
    let soll = if pumpen > 0.0 && p.wasser.tiefe > 0.3 { clamp(0.30 + 25.0 * p.wasser.rumpf.voll, 0.0, 1.0) } else { 0.0 };
    p.schwimmen.pumpt = hin(p.schwimmen.pumpt, soll, 0.8 * DT);
    q - pumpen
}

/// a shell went through: below the deck it is a hole the water finds
pub(crate) fn loch(p: &mut Panzer, sim: &Simulation, ort: Vec3, kaliber: f64) {
    if !p.bau.schwimmer() || p.schwimmen.loecher.len() >= LOECHER {
        return;
    }
    let o = p.lage(sim).inverse_transform_point(ort);
    // (what goes through the turret or the roof lets no water in)
    if o.y > p.bau.wasser.rumpf.iter().map(|k| k.mitte.y + k.halb.y).fold(f64::NEG_INFINITY, f64::max) - 0.10 {
        return;
    }
    let d = clamp(0.001 * kaliber, 0.005, 0.2);
    p.schwimmen.loecher.push(Loch { ort: o, weit: LOCH * d * d });
}

/// the drive in the water, before the physics' step.  `b`: what the driver asks (None: nobody drives)
pub(crate) fn antreiben(p: &mut Panzer, sim: &mut Simulation, b: Option<&Befehl>, l: &Iso) {
    if !p.bau.schwimmer() {
        return;
    }
    let bau = p.bau.clone();
    let ahead = l.rot.rotate(VORN);
    let nass = p.wasser.nass.filter(|_| p.wasser.tiefe > 0.3);
    let v = nass.map_or(0.0, |n| n.fahrt.dot(ahead));
    // ---- what the driver wants; the brake pushes against the way it still has
    if !bau.nachlaeufer() {
        let b = b.filter(|_| p.faehrt());
        let (vor, seite) = b.map_or((0.0, 0.0), |b| (if b.bremse { clamp(-1.2 * v, -1.0, 1.0) } else { clamp(b.vor, -1.0, 1.0) }, clamp(b.seite, -1.0, 1.0)));
        p.schwimmen.gas = hin(p.schwimmen.gas, if nass.is_some() { vor } else { 0.0 }, 1.3 * DT);
        p.schwimmen.ruder = hin(p.schwimmen.ruder, seite, 1.8 * DT);
    }
    let s = &mut p.schwimmen;
    let Some(nass) = nass else {
        s.schub = [0.0; 2];
        return;
    };
    // ---- its weight where the hull carries it
    sim.apply_torque(p.koerper, ahead.cross(Vec3::new(0.0, 9.81 * nass.verdraengt, 0.0)) * -s.trimm);
    let art = lenkung(&bau);
    let (gas, ruder) = (s.gas, s.ruder);
    // (its drive ready and running, or only what turns in the water anyhow)
    let wirkt = if s.fertig() { 1.0 } else { UNFERTIG[usize::from(bau.wasser.schub != Schub::Kette)] };
    let (je, winkel) = match art {
        Lenkung::Schwenkt(bis) => {
            // (who only steers gives a little throttle: without it a rudder does nothing)
            let mit = DREHEN * ruder.abs();
            let g = if gas >= 0.0 { gas.max(mit) } else { gas };
            ([g; 2], ruder * bis)
        }
        Lenkung::Seiten => {
            // (back it goes round as a car does)
            let r = 0.9 * if gas < -0.1 { -ruder } else { ruder };
            ([clamp(gas + r, -1.0, 1.0), clamp(gas - r, -1.0, 1.0)], 0.0)
        }
    };
    s.schub = je;
    let voll = s.voll;
    let (sn, cs) = sincos(winkel);
    // (+x is its left: the stern goes left, the bow right)
    let richtung = l.rot.rotate(Vec3::new(sn, 0.0, cs));
    let ps = punkte(&bau);
    let n = ps.len() as f64;
    for (o, seite) in ps {
        let g = match seite {
            0 | 1 => je[seite],
            _ => 0.5 * (je[0] + je[1]),
        };
        if g == 0.0 {
            continue;
        }
        let k = usize::from(g < 0.0);
        // (standing it pushes harder than at its speed, faster than that it soon does nothing)
        let mal = clamp(1.4 - 0.4 * v * g.signum() / max(bau.wasser.tempo[k], 0.1), 0.0, 1.8);
        let ort = l.transform_point(o);
        let taucht = clamp((nass.spiegel - ort.y) / 0.30 + 0.35, 0.0, 1.0);
        sim.apply_force(p.koerper, richtung * (g * voll[k] * mal * taucht * wirkt / n), ort);
    }
}

// ---- waves

/// the water a hull that floats lies in: its level goes up and down a little
pub(crate) struct Wellig<'a> {
    pub w: &'a dyn Gewaesser,
    uhr: f64,
    hoch: f64,
}

impl Gewaesser for Wellig<'_> {
    fn spiegel(&self, x: f64, z: f64) -> Option<f64> {
        // (two trains of waves, six and four metres long, as fast as such waves are)
        let a = sin(0.86 * x + 0.58 * z - 3.2 * self.uhr);
        let b = sin(-0.71 * x + 1.42 * z - 3.95 * self.uhr + 1.3);
        self.w.spiegel(x, z).map(|s| s + self.hoch * (0.6 * a + 0.4 * b))
    }

    // (in a tunnel under a river there is none)
    fn spiegel_an(&self, p: Vec3) -> Option<f64> {
        self.w.spiegel_an(p).and_then(|_| self.spiegel(p.x, p.z))
    }

    fn stroemung(&self, x: f64, z: f64) -> [f64; 2] {
        self.w.stroemung(x, z)
    }

    fn grund(&self, x: f64, z: f64) -> f64 {
        self.w.grund(x, z)
    }
}

/// the waves where this one floats
pub(crate) fn wellig<'a>(p: &mut Panzer, w: &'a dyn Gewaesser) -> Wellig<'a> {
    let s = &mut p.schwimmen;
    if p.bau.schwimmer() {
        s.uhr += DT;
    }
    Wellig { w, uhr: s.uhr, hoch: if p.bau.schwimmer() { WELLE + s.wellen } else { 0.0 } }
}

/// what goes through the water makes waves that reach the others (once a tick, after waten::tick)
pub(crate) fn wellengang(g: &mut Gefecht) {
    let macht: Vec<(usize, Vec3, f64)> = g.panzer.iter().enumerate().filter_map(|(i, p)| p.wasser.nass.filter(|n| p.wasser.tiefe > 0.5 && n.fahrt.length() > 0.6).map(|n| (i, n.mitte, n.fahrt.length() * p.bau.halb.x))).collect();
    for (i, p) in g.panzer.iter_mut().enumerate().filter(|(_, p)| p.bau.schwimmer()) {
        let mut soll = 0.0f64;
        if let Some(n) = p.wasser.nass {
            for (_, o, stark) in macht.iter().filter(|m| m.0 != i) {
                let d = (*o - n.mitte).length();
                let nah = clamp(1.0 - d / 32.0, 0.0, 1.0);
                soll = soll.max(min(0.020 * stark, 0.09) * nah);
            }
        }
        p.schwimmen.wellen = hin(p.schwimmen.wellen, soll, 0.05 * DT);
    }
}

// ---- two cars with a joint (glied.rs)

/// the rear car does as the front one: ready with it, its drive behind it, straight in its wake
pub(crate) fn mit_dem_vorderen(vorn: &Panzer, k: &mut Panzer, dreht: f64, a: &Iso, b: &Iso) {
    if !k.bau.schwimmer() {
        return;
    }
    k.schwimmen.bereit = vorn.schwimmen.bereit;
    let gier = |l: &Iso| { let v = l.rot.rotate(VORN); atan2(v.x, v.z) };
    let ist = game::camera::wrap_angle(gier(a) - gier(b));
    // (as far bent as the circle wants that the front one is on)
    let v = vorn.wasser.nass.map_or(0.0, |n| n.fahrt.dot(a.rot.rotate(VORN)));
    let lang = vorn.bau.haken.map_or(0.0, |h| h.z.abs()) + k.bau.gezogen.as_ref().map_or(0.0, |g| g.oese.z.abs());
    let soll = if v.abs() > 0.3 { clamp(atan2(lang * dreht / v, 1.0), -0.5, 0.5) } else { 0.0 };
    k.schwimmen.gas = 0.7 * vorn.schwimmen.gas;
    k.schwimmen.ruder = clamp(-2.5 * (ist - soll), -1.0, 1.0) * if vorn.schwimmen.gas < -0.1 { -1.0 } else { 1.0 };
}

// ---- the computer's crews

/// so far ahead it looks for water it has to swim through (m), so long it stays ready once it is out of it (s)
const VORAUS: f64 = 13.0;
const TROCKEN: f64 = 5.0;

/// is there water it has to swim through close before it (or where it is)
pub(crate) fn voraus(p: &mut Panzer, l: &Iso, w: &dyn Gewaesser) {
    if !p.bau.schwimmer() {
        return;
    }
    let hin = if p.fahrt < -0.3 { -1.0 } else { 1.0 };
    let nase = p.bau.mitte.z + hin * p.bau.halb.z;
    let grenze = p.bau.wasser.watet - 0.25;
    let da = [0.3, 0.65, 1.0].iter().any(|t| {
        let q = l.transform_point(Vec3::new(0.0, 0.0, nase + hin * t * VORAUS));
        w.tiefe(q.x, q.z) > grenze
    });
    p.schwimmen.vor_wasser = da || p.wasser.tiefe > grenze;
    p.schwimmen.trocken = if p.schwimmen.vor_wasser || p.wasser.tiefe > 0.0 { 0.0 } else { p.schwimmen.trocken + DT };
}

impl Panzer {
    /// it is on its way through the water, or only just out of it: no place to stand and fight
    pub(crate) fn quert(&self) -> bool {
        self.treibt() || self.schwimmen.bereit && (self.wasser.tiefe > 0.25 || self.schwimmen.trocken > 0.0 && self.schwimmen.trocken < 3.0)
    }

    /// its crew waits at the bank until it is ready
    pub(crate) fn wartet_am_ufer(&self) -> bool {
        self.schwimmen.vor_wasser && !self.schwimmen.fertig() && !self.treibt()
    }
}

/// what the crew of a vehicle that swims does at the water: ready before it goes in, full throttle across
pub(crate) fn besatzung(mut a: Auftrag, p: &mut Panzer) -> Auftrag {
    if !p.bau.schwimmer() {
        return a;
    }
    if p.schwimmen.vor_wasser {
        p.schwimmen.bereit = true;
    } else if p.schwimmen.trocken > TROCKEN {
        p.schwimmen.bereit = false;
    }
    if p.wartet_am_ufer() && a.vor > 0.0 {
        (a.vor, a.bremse) = (0.0, true);
    }
    if p.treibt() && a.vor > 0.05 {
        a.vor = 1.0 - 0.5 * a.seite.abs();
    }
    a
}

/// the ways of those that swim: the training area's own, the roads down to the paved place, the ramps and over the river to the other bank.
/// `frei`: one can drive from here to there on dry land
pub fn netz((mut knoten, mut paare): (Vec<[f64; 2]>, Vec<(usize, usize)>), frei: &dyn Fn([f64; 2], [f64; 2]) -> bool) -> (Vec<[f64; 2]>, Vec<(usize, usize)>) {
    use crate::fluss::{RAMPEN, RAMPE_L, STRASSEN, WEGE};
    let land = knoten.len();
    let dazu = |knoten: &mut Vec<[f64; 2]>, p: [f64; 2]| -> usize {
        match knoten[land..].iter().position(|q| (q[0] - p[0]).abs() < 3.0 && (q[1] - p[1]).abs() < 3.0) {
            Some(k) => land + k,
            None => {
                knoten.push(p);
                knoten.len() - 1
            }
        }
    };
    let weit = |a: [f64; 2], b: [f64; 2]| { let (x, z) = (a[0] - b[0], a[1] - b[1]); sqrt(x * x + z * z) };
    // ---- the roads: over the ditch's dam and from the north to the paved place; along the east bank from the bridge
    let mut anschluss = Vec::new();
    for weg in [STRASSEN[0], STRASSEN[1], WEGE[1]] {
        let mut vorher = None;
        for p in weg {
            let k = dazu(&mut knoten, *p);
            if let Some(v) = vorher.filter(|v| *v != k) {
                paare.push((v, k));
            }
            (vorher, _) = (Some(k), anschluss.push(k));
        }
    }
    // ---- the paved place: down its middle, from there straight to each ramp
    let platz: Vec<usize> = [[848.0, 510.0], [848.0, 535.0], [848.0, 610.0], [848.0, 690.0]].map(|p| dazu(&mut knoten, p)).to_vec();
    paare.extend(platz.windows(2).map(|w| (w[0], w[1])));
    for (ende, k) in [(STRASSEN[1][0], platz[0]), (STRASSEN[0][STRASSEN[0].len() - 1], platz[3])] {
        paare.push((dazu(&mut knoten, ende), k));
    }
    let (mut west, mut ost) = (Vec::new(), Vec::new());
    for (o, hin) in RAMPEN {
        let (oben, fuss) = (dazu(&mut knoten, [o[0] - hin * 6.0, o[1]]), dazu(&mut knoten, [o[0] + hin * (RAMPE_L + 6.0), o[1]]));
        paare.push((oben, fuss));
        let ufer: Vec<usize> = if hin > 0.0 { platz.clone() } else { anschluss.clone() };
        if let Some(k) = ufer.into_iter().min_by(|a, b| weit(knoten[*a], knoten[oben]).total_cmp(&weit(knoten[*b], knoten[oben]))).filter(|k| *k != oben) {
            paare.push((k, oben));
        }
        if hin > 0.0 { west.push(fuss) } else { ost.push(fuss) }
    }
    for a in &west {
        paare.extend(ost.iter().map(|b| (*a, *b)));
    }
    // ---- to the training area's own ways, where the land between is open
    for k in anschluss {
        let p = knoten[k];
        if let Some(n) = (0..land).filter(|n| weit(knoten[*n], p) < 62.0 && frei(knoten[*n], p)).min_by(|a, b| weit(knoten[*a], p).total_cmp(&weit(knoten[*b], p))) {
            paare.push((n, k));
        }
    }
    (knoten, paare)
}

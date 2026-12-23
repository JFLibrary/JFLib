// hakenlader -- (Munster) a lorry with a hook on a long arm: it lifts a container or a flat rack onto its back and puts it down, by itself
//
//   Hakenarm     the arm's numbers (HAKENARM in the lorry's masse.jfs): its two joints, its lock, the rollers at the tail
//   Weg          one whole way: from the arm at rest over the hook in the bar to the load locked on the frame, as a function of the time alone
//   Ablauf       where on it a lorry is, which way it goes, why it waits
//   Hakenstand   what the driver has to know (container_hud.rs)
//   form         the shape the lorry collides with, bare and loaded
//
//   impl Gefecht haken_taste (V), haken_tick (before the physics' step), haken_folgen (after it), hakenstand, last_setzen
//
// The way.  Up and down are one way, gone in the one or the other direction; it can stop anywhere and turn round.  At every time it says where
// the arm is, how far the lorry leans on its springs, where the load is: nothing is left to the physics, a hundred times are the same to
// the last bit.  Its parts: the arm swings out, the hook goes in under the bar, takes it; the load is lifted by its front and rolls on its
// back edge over the ground (its pitch: from the ground), then on the lorry's rollers (from these: whichever is the flatter); it lies on the
// frame and is locked.  A lorry that came a little askew pulls it straight in the first third.  Where it is set down it stands level (container.rs).
//
// The lorry does not roll while this goes on: it is held where it is.  Before each step the way ahead is looked at; whatever is there stops it,
// and it goes on by itself once that is gone.  On the lorry the load is a part of its body: its mass, its shape.

use alloc::vec::Vec;

use physics::math::{atan2, clamp, sqrt};
use physics::{BodyId, Filter, Iso, MassProps, Quat, Shape, Simulation, Vec3};

use crate::bauart::{Bauart, Gelenk};
use crate::daten::Wert;
use crate::container::{gier, nase, schief, Aufsaetze, Halt, Stelle, BREIT, BUEGEL, BUEGEL_ORT, LANG, STEIL};
use crate::gefecht::Gefecht;
use crate::panzer::Befehl;
use crate::spiel::DT;
use crate::welt::{EBENE_AUTO, EBENE_LADUNG, EBENE_LEUTE, EBENE_PANZER, EBENE_RUMPF, EBENE_TUER, EBENE_WELT};

/// so far beside the bar's middle the hook still takes it, so far askew the lorry may stand to it (radians), so much it may lean to it
pub const SEITE: f64 = 0.28;
pub const WINKEL: f64 = 0.176;
const NEIGUNG: f64 = 0.140;
/// the hook goes in so far below the bar, from so far before it
const UNTER: f64 = 0.14;
const DAVOR: f64 = 0.20;
/// how fast the arm swings empty and with a load (radians a second)
const LEER: f64 = 0.40;
const VOLL: f64 = 0.165;
/// how far along its boom the hook sets a load down
const ABSETZEN: f64 = -0.10;
/// what is on its way starts and stops within so many seconds
const SANFT: f64 = 0.45;

/// the arm: which joints swing it, slide its boom, lock the load; the rollers at the tail: [y, z, radius]
#[derive(Clone, Debug, PartialEq)]
pub struct Hakenarm {
    pub dreh: usize,
    pub schub: usize,
    pub riegel: Vec<usize>,
    pub walze: [f64; 3],
    /// what it lifts (kg)
    pub traegt: f64,
    /// where it turns [y, z]; the hook from there with the arm at rest: along the boom, across it
    drehpunkt: [f64; 2],
    lang: f64,
    quer: f64,
    /// its stops
    bis: f64,
    schieb: [f64; 2],
}

impl Hakenarm {
    pub fn lesen(w: &Wert, gelenke: &[Gelenk], auflage: Option<[f64; 2]>) -> Result<Hakenarm, alloc::string::String> {
        let k = |n: &str| w.get(n).and_then(|v| v.text()).and_then(|t| gelenke.iter().position(|g| g.name == t));
        let (Some(dreh), Some(schub)) = (k("dreh"), k("schub")) else { return Err("HAKENARM: dreh und schub: das Gelenk gibt es nicht".into()) };
        let riegel = w.get("riegel").and_then(|v| v.liste()).unwrap_or(&[]).iter().filter_map(|v| v.text()).map(|t| gelenke.iter().position(|g| g.name == t).ok_or("HAKENARM: riegel: das Gelenk gibt es nicht")).collect::<Result<Vec<_>, _>>()?;
        let walze = w.get("walze").and_then(|v| v.zahlen::<3>()).ok_or("HAKENARM: walze: [y, z, r] erwartet")?;
        let a = auflage.ok_or("HAKENARM: dazu gehört AUFLAGE")?;
        let (d, s) = (&gelenke[dreh], &gelenke[schub]);
        if (walze[0] + walze[2] - a[0]).abs() > 0.003 {
            return Err("HAKENARM: die Walzen liegen nicht so hoch wie AUFLAGE".into());
        }
        let traegt = w.get("traegt").and_then(|v| v.zahl()).ok_or("HAKENARM: traegt (kg) fehlt")?;
        let p = [d.ort.y, d.ort.z];
        Ok(Hakenarm { dreh, schub, riegel, walze, traegt, drehpunkt: p, lang: a[1] + BUEGEL_ORT.z - p[1], quer: a[0] + BUEGEL[0] - p[0], bis: d.bis, schieb: [s.von, s.bis] })
    }

    /// where the hook is [y, z] in the lorry's frame, the arm swung so far (0: at rest, up and over to the back), its boom slid so far
    pub fn haken(&self, dreh: f64, schub: f64) -> [f64; 2] {
        let (u, v) = (self.lang + schub, self.quer);
        let (r, w) = (sqrt(u * u + v * v), atan2(v, u) + dreh);
        let (s, c) = physics::math::sincos(w);
        [self.drehpunkt[0] + r * s, self.drehpunkt[1] + r * c]
    }

    /// how it has to stand for the hook to be there, whether it can or not
    pub fn stellung(&self, [y, z]: [f64; 2]) -> [f64; 2] {
        let (dy, dz) = (y - self.drehpunkt[0], z - self.drehpunkt[1]);
        let u = sqrt((dy * dy + dz * dz - self.quer * self.quer).max(0.01));
        // (below the pivot behind it: past half a turn)
        let w = atan2(dy, dz);
        let w = if w < -1.0 { w + core::f64::consts::TAU } else { w };
        [w - atan2(self.quer, u), u - self.lang]
    }

    /// within its stops, with the way it needs before the bar
    fn reicht(&self, [dreh, schub]: [f64; 2]) -> bool {
        dreh > 0.6 && dreh < self.bis && schub < self.schieb[1] && schub > self.schieb[0]
    }
}

fn arcsin(x: f64) -> f64 {
    atan2(x, sqrt((1.0 - x * x).max(0.0)))
}

/// one pull (0 .. 1): a sixth of the time to get going, a sixth to stop, steady between
fn zug(p: f64) -> f64 {
    const A: f64 = 0.17;
    let v = 1.0 / (1.0 - A);
    if p < A { 0.5 * v * p * p / A } else if p > 1.0 - A { 1.0 - 0.5 * v * (1.0 - p) * (1.0 - p) / A } else { v * (p - 0.5 * A) }
}

pub(crate) fn sanft(x: f64) -> f64 {
    let x = clamp(x, 0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// a turn of so much of `q`
pub(crate) fn teil(q: Quat, w: f64) -> Quat {
    let a = q.to_scaled_axis() * w;
    let l = a.length();
    if l < 1e-12 { Quat::IDENTITY } else { Quat::from_axis_angle(a * (1.0 / l), l) }
}

/// how far the springs give under `m` kg at `z` -> how far its frame's origin goes down, how far its nose goes up (radians)
pub(crate) fn federn(b: &Bauart, m: f64, z: f64) -> [f64; 2] {
    let (mut k0, mut k1, mut k2) = (0.0, 0.0, 0.0);
    for (i, a) in b.achsen.iter().enumerate() {
        let k = 2.0 * b.feder * b.feder_je[i];
        (k0, k1, k2) = (k0 + k, k1 + k * a, k2 + k * a * a);
    }
    let (f, q) = (m * 9.81, k0 * k2 - k1 * k1);
    [(f * k2 - f * z * k1) / q, -(f * z * k0 - f * k1) / q]
}

pub(crate) fn gefedert([tief, hoch]: [f64; 2]) -> Iso {
    Iso::new(Vec3::new(0.0, -tief, 0.0), nase(hoch))
}

/// one whole way (0 s: the arm at rest, the load on the ground .. its end: locked on the lorry)
#[derive(Clone, Debug, PartialEq)]
pub struct Weg {
    /// the lorry's frame with nothing on it
    leer: Iso,
    /// the load on the ground
    pub ruhe: Iso,
    pub fuesse: [f64; 4],
    /// its weight with all that is on it, how much higher than itself it is with that
    masse: f64,
    dazu: f64,
    sorte: usize,
    auflage: [f64; 2],
    /// the bar on the ground in the lorry's frame [y, z], how far to its side
    buegel: [f64; 2],
    quer: f64,
    /// the arm at the bar, and before it
    dran: [f64; 2],
    davor: [f64; 2],
    /// how the load on the ground is turned against the way it is lifted
    schraeg: Quat,
    /// when each part ends: swung out, under the bar, at it, on the frame, locked
    pub zeit: [f64; 5],
    /// when its weight goes over from the ground to the rollers (share of the lift)
    walze: f64,
}

/// a pose, in it: the feet
type Lage = (Iso, [f64; 4]);

impl Weg {
    pub fn ende(&self) -> f64 {
        self.zeit[4]
    }

    /// the share of the arm's way with the load at this time (0 .. 1).  Two pulls, each starts and stops softly: up until it comes onto the
    /// rollers, over them onto the frame (where it tips from the ground onto them it stands for a moment, or it would jerk)
    fn hub(&self, t: f64) -> f64 {
        let p = clamp((t - self.zeit[2]) / (self.zeit[3] - self.zeit[2]), 0.0, 1.0);
        let q = self.walze;
        if p < q { q * zug(p / q) } else { q + (1.0 - q) * zug((p - q) / (1.0 - q)) }
    }

    /// the arm: swung, slid, the locks
    pub fn arm(&self, h: &Hakenarm, t: f64) -> [f64; 3] {
        let [t1, t2, t3, t4, t5] = self.zeit;
        let [y, z] = self.buegel;
        let [a, s] = if t < t1 {
            let x = t / t1;
            // (the boom slides first: it goes down before the bar, not onto it)
            [self.davor[0] * sanft(x), self.davor[1] * sanft(x / 0.55)]
        } else if t < t2 {
            h.stellung([y - UNTER, z + DAVOR * (1.0 - sanft((t - t1) / (t2 - t1)))])
        } else if t < t3 {
            h.stellung([y - UNTER * (1.0 - sanft((t - t2) / (t3 - t2))), z])
        } else {
            let e = self.hub(t);
            [self.dran[0] * (1.0 - e), self.dran[1] * (1.0 - e)]
        };
        [a, s, sanft((t - t4) / (t5 - t4))]
    }

    /// the lorry's frame: its springs give as the weight comes onto it
    pub fn wagen(&self, b: &Bauart, t: f64) -> Iso {
        let p = self.hub(t);
        if p <= 0.0 {
            return self.leer;
        }
        let Some(h) = &b.hakenarm else { return self.leer };
        let [a, s, _] = self.arm(h, t);
        // (half of it hangs on the hook, the other half rests on the ground, later on the rollers: then all of it is where its middle is)
        let drauf = sanft((p - self.walze) / 0.12);
        let am_haken = sanft(p / 0.06) * (1.0 - drauf);
        let [d1, n1] = federn(b, 0.5 * self.masse * am_haken, h.haken(a, s)[1]);
        let [d2, n2] = federn(b, self.masse * drauf, self.auflage[1] + (1.0 - p) * 0.35 * (h.walze[1] - self.auflage[1]));
        self.leer.mul(&gefedert([d1 + d2, n1 + n2]))
    }

    /// how steep the load is with its bar there: from the ground under its back edge (`boden`: how high that is), from the rollers
    fn steil(h: &Hakenarm, [y, z]: [f64; 2], boden: f64) -> (f64, Option<f64>) {
        let lang = BUEGEL_ORT.z + LANG;
        let d = sqrt(BUEGEL[0] * BUEGEL[0] + lang * lang);
        let am_boden = arcsin(clamp((y - boden) / d, -1.0, 1.0)) - atan2(BUEGEL[0], lang);
        let (dy, dz) = (y - h.walze[0], z - h.walze[1]);
        let (r2, q) = (dy * dy + dz * dz, h.walze[2] + BUEGEL[0]);
        // (only once its front is over them)
        let walze = (r2 > q * q + BUEGEL[1] * BUEGEL[1]).then(|| atan2(dy, dz) - arcsin(clamp(q / sqrt(r2), -1.0, 1.0)));
        (am_boden, walze)
    }

    /// the load's pitch in the lorry's frame while it is lifted, whether it lies on the rollers
    fn neigt(&self, sim: &Simulation, alle: &Aufsaetze, wagen: &Iso, h: &Hakenarm, haken: [f64; 2]) -> (f64, bool) {
        let mut boden = 0.0;
        for i in 0..4 {
            let (a, b) = Weg::steil(h, haken, boden);
            // (the ground is looked for first: it is not where the frame's is; far on the rollers it does not matter)
            match b {
                Some(b) if b < a && (i == 3 || b < a - 0.10) => return (b, true),
                _ if i == 3 => return (a, false),
                _ => {}
            }
            // (where its back edge is then: the ground there)
            let kante = Vec3::new(0.0, haken[0], haken[1]) - nase(a).rotate(Vec3::new(0.0, BUEGEL[0], BUEGEL_ORT.z + LANG));
            let hoch = |x: f64| {
                let p = wagen.transform_point(Vec3::new(x, kante.y, kante.z));
                alle.boden(sim, p + Vec3::new(0.0, 0.8, 0.0), 2.2).map(|y| wagen.inverse_transform_point(Vec3::new(p.x, y, p.z)).y)
            };
            boden = [-BREIT, 0.0, BREIT].into_iter().filter_map(hoch).fold(f64::NEG_INFINITY, f64::max);
            if !boden.is_finite() {
                boden = 0.0;
            }
        }
        (0.0, false)
    }

    /// where the load is
    pub fn aufsatz(&self, sim: &Simulation, alle: &Aufsaetze, b: &Bauart, t: f64) -> Lage {
        if t <= self.zeit[2] {
            return (self.ruhe, self.fuesse);
        }
        let wagen = self.wagen(b, t);
        let Some(h) = b.hakenarm.as_ref().filter(|_| t < self.zeit[3]) else {
            return (wagen.mul(&Iso::at(Vec3::new(0.0, self.auflage[0], self.auflage[1]))), [0.0; 4]);
        };
        let [a, s, _] = self.arm(h, t);
        let haken = h.haken(a, s);
        let w = 1.0 - sanft(self.hub(t) / 0.30);
        let rot = wagen.rot.mul(nase(self.neigt(sim, alle, &wagen, h, haken).0)).mul(teil(self.schraeg, w)).normalize();
        let buegel = wagen.transform_point(Vec3::new(self.quer * w, haken[0], haken[1]));
        (Iso::new(buegel - rot.rotate(BUEGEL_ORT), rot), self.fuesse.map(|f| f * w))
    }

    /// the way between a lorry that stands there empty and a load that rests there
    fn neu(sim: &Simulation, alle: &Aufsaetze, b: &Bauart, leer: Iso, (ruhe, fuesse): Lage, was: Was) -> Result<Weg, Fehlt> {
        let (Some(h), Some(auflage)) = (&b.hakenarm, b.auflage) else { return Err(Fehlt::default()) };
        let q = leer.inverse_transform_point(ruhe.transform_point(BUEGEL_ORT));
        let schraeg = leer.rot.conjugate().mul(ruhe.rot);
        let um = gier(schraeg);
        let buegel = [q.y, q.z];
        let dran = h.stellung(buegel);
        let davor = h.stellung([q.y - UNTER, q.z + DAVOR]);
        // (how much further back, how much too near: along the ground, as the boom would have to reach)
        let zu_weit = dran[1] - (h.schieb[1] - 0.02);
        let zu_nah = h.schieb[0] + 0.02 - davor[1];
        let fehlt = Fehlt { weit: if zu_weit > 0.0 { zu_weit } else { -zu_nah.max(0.0) }, seite: q.x, winkel: um, grund: None };
        if fehlt.weit != 0.0 || q.x.abs() > SEITE || um.abs() > WINKEL {
            return Err(fehlt);
        }
        if schief(schraeg) > NEIGUNG || !h.reicht(dran) || !h.reicht(davor) {
            return Err(Fehlt { grund: Some(STEIL), ..fehlt });
        }
        let t1 = 1.2 + davor[0] / LEER;
        let (t2, t3) = (t1 + 1.3, t1 + 2.1);
        let t4 = t3 + dran[0] / VOLL * 1.05;
        let mut w = Weg { leer, ruhe, fuesse, masse: was.masse, dazu: was.dazu, sorte: was.sorte, auflage, buegel, quer: q.x, dran, davor, schraeg: Quat::IDENTITY, zeit: [t1, t2, t3, t4, t4 + 1.4], walze: 0.5 };
        let anfang = w.neigt(sim, alle, &leer, h, buegel).0;
        w.schraeg = nase(-anfang).mul(schraeg);
        // (when the rollers take it: from the numbers alone, for the springs)
        let auf_walze = |p: f64| {
            let (a, s) = (dran[0] * (1.0 - p), dran[1] * (1.0 - p));
            let (a, b) = Weg::steil(h, h.haken(a, s), 0.0);
            b.is_some_and(|b| b < a)
        };
        w.walze = (1..100).map(|i| i as f64 * 0.01).find(|p| auf_walze(*p)).unwrap_or(0.5);
        Ok(w)
    }

    /// (as it begins) when it comes onto the rollers over the ground that is really there
    fn genau(mut self, sim: &Simulation, alle: &Aufsaetze, b: &Bauart) -> Weg {
        let Some(h) = &b.hakenarm else { return self };
        let (mut a, mut e) = ((self.walze - 0.15).max(0.05), (self.walze + 0.15).min(0.95));
        for _ in 0..9 {
            let p = 0.5 * (a + e);
            // (at this share of the way: the lorry as it leans there)
            self.walze = p;
            let t = self.zeit[2] + p * (self.zeit[3] - self.zeit[2]);
            let [d, s, _] = self.arm(h, t);
            if self.neigt(sim, alle, &self.wagen(b, t), h, h.haken(d, s)).1 { e = p } else { a = p }
        }
        self.walze = e;
        self
    }

    /// what the way to the ground needs before a load is on it: what it weighs in the middle of the frame
    fn unbeladen(b: &Bauart, jetzt: &Iso, masse: f64) -> Iso {
        let z = b.auflage.map_or(0.0, |a| a[1]);
        jetzt.mul(&gefedert(federn(b, masse, z)).inv_mul(&Iso::IDENTITY))
    }
}

/// a load as the way sees it: which kind, its weight with what is on it, how much higher it is with that
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Was {
    pub sorte: usize,
    pub masse: f64,
    pub dazu: f64,
}

/// what is missing before the hook can take it: so much further back (below 0: too near), the bar so far to its left, turned so far (to the
/// left), or something else (German key)
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fehlt {
    pub weit: f64,
    pub seite: f64,
    pub winkel: f64,
    pub grund: Option<&'static str>,
}

/// a lorry on its way
#[derive(Clone, Debug, PartialEq)]
pub struct Ablauf {
    pub k: usize,
    /// which load
    pub n: usize,
    pub weg: Weg,
    pub t: f64,
    /// up (1) or down (-1), whether the driver has it stand still
    pub auf: f64,
    pub haelt: bool,
    /// how fast it goes just now, a share with the direction
    pub tempo: f64,
    /// why it waits
    pub grund: Option<&'static str>,
    /// it lies locked, the lorry is free to drive: the way is kept for the case that it goes down again right there
    pub fertig: bool,
    /// how far the lorry was from where the way has it when it was held again, how much of that is left
    versatz: (Iso, f64),
}

/// what the driver has to know
#[derive(Clone, Debug, PartialEq)]
pub enum Hakenstand {
    /// nothing on it, nothing behind it
    Leer,
    /// one behind it: what is missing; `lose`: pallets on it that are not tied down
    Vor { n: usize, fehlt: Fehlt, geht: bool, lose: bool },
    /// at work: what it does (German key), how far it is (0 .. 1), up or down, why it waits
    Geht { n: usize, was: &'static str, anteil: f64, auf: bool, haelt: bool, grund: Option<&'static str>, stelle: Iso },
    /// one is locked on it (kg): where it would stand, or why not
    Beladen { n: usize, masse: f64, stelle: Stelle, lose: bool },
}

/// the shape a lorry with a place for a load collides with: its frame, on it (`hoch` over the frame) the load, before that the cab; in its body's frame
pub fn form(b: &Bauart, hoch: Option<f64>) -> Option<Shape> {
    let [y, z] = b.auflage?;
    let h = b.halb;
    let mut p = Vec::with_capacity(20);
    let (vorn, hinten) = (b.achsen[0] - b.mitte.z, b.achsen[b.n() - 1] - b.mitte.z);
    let deck = (y - 0.10 - b.mitte.y).min(h.y);
    for x in [h.x, -h.x] {
        for (achse, ende) in [(vorn.min(h.z), h.z), (hinten.max(-h.z), -h.z)] {
            let hebt = (0.42 * (ende - achse).abs()).min(0.8 * (deck + h.y));
            p.extend([Vec3::new(x, deck, ende), Vec3::new(x, hebt - h.y, ende), Vec3::new(x, -h.y, achse)]);
        }
        if let Some(hoch) = hoch {
            p.push(Vec3::new(x, h.y, h.z - 0.35));
            let x = x.signum() * BREIT;
            p.extend([z - LANG, z + LANG].map(|z| Vec3::new(x, y + hoch - b.mitte.y, z - b.mitte.z)));
        }
    }
    Shape::hull_from_points(&p).ok()
}

const TRITT: &str = "Erst anhalten.";
const DRAUF: &str = "Darauf steht noch einer.";
const DRIN: &str = "Da ist noch jemand drin.";
const OFFEN: &str = "Die Türen sind noch offen.";
const SCHWER: &str = "Zu schwer für diesen Wagen.";

impl Gefecht {
    fn haken_nr(&self, k: usize) -> Option<usize> {
        self.aufsaetze.haken.iter().position(|a| a.k == k)
    }

    /// the lorry is held by its hook's work: it does not drive
    pub fn haken_arbeitet(&self, k: usize) -> bool {
        self.aufsaetze.haken.iter().any(|a| a.k == k && !a.fertig)
    }

    /// what one weighs with all on it, how much higher than itself it is with that
    pub fn als_was(&self, sim: &Simulation, n: usize) -> Was {
        let a = &self.aufsaetze.alle[n];
        let (dazu, hoch) = self.ladung.auf_dem_aufsatz(sim, n, &a.lage, a.art());
        Was { sorte: a.sorte, masse: a.masse() + dazu, dazu: (hoch - a.art().hoch).max(0.0) }
    }

    /// pallets on it that are not tied down
    pub fn lose(&self, sim: &Simulation, n: usize) -> bool {
        let a = &self.aufsaetze.alle[n];
        !a.verzurrt && self.ladung.auf_dem_aufsatz(sim, n, &a.lage, a.art()).0 > 0.0
    }

    /// the way from where lorry `k` stands to the load `n` on the ground
    fn weg_hinauf(&self, sim: &Simulation, k: usize, n: usize) -> Result<Weg, Fehlt> {
        let (p, a) = (&self.panzer[k], &self.aufsaetze.alle[n]);
        let was = self.als_was(sim, n);
        let w = Weg::neu(sim, &self.aufsaetze, &p.bau, p.lage(sim), (a.lage, a.fuesse), was)?;
        let nein = |grund| Err(Fehlt { grund: Some(grund), ..Fehlt::default() });
        if self.aufsaetze.drauf(n).is_some() {
            return nein(DRAUF);
        }
        if a.halt != (Halt::Steht { auf: None }) || self.aufsaetze.haken.iter().any(|x| x.n == n && !x.fertig) {
            return nein(crate::container::ETWAS);
        }
        if p.bau.hakenarm.as_ref().is_some_and(|h| was.masse > h.traegt) {
            return nein(SCHWER);
        }
        if self.aufsaetze.jemand_drin(sim, n) {
            return nein(DRIN);
        }
        Ok(w)
    }

    /// where the load on lorry `k` would stand if it were set down now
    pub fn absetzstelle(&self, sim: &Simulation, k: usize, n: usize) -> Stelle {
        let p = &self.panzer[k];
        let was = self.als_was(sim, n);
        let leer = Weg::unbeladen(&p.bau, &p.lage(sim), was.masse);
        let Some(h) = &p.bau.hakenarm else { return Stelle { lage: leer, fuesse: [0.0; 4], grund: Some(crate::container::ETWAS) } };
        // (the hook at the bar's height over the ground its wheels stand on)
        let (dy, r) = (BUEGEL[0] - h.drehpunkt[0], h.lang + ABSETZEN);
        let z = h.drehpunkt[1] - sqrt((r * r + h.quer * h.quer - dy * dy).max(0.0));
        let ort = leer.transform_point(Vec3::new(0.0, 0.0, z - BUEGEL_ORT.z));
        let ohne = self.eigene(sim, k, n);
        let mut s = self.aufsaetze.stelle(sim, was.sorte, ort, gier(leer.rot), &ohne);
        if s.grund.is_none() && Weg::neu(sim, &self.aufsaetze, &p.bau, leer, (s.lage, s.fuesse), was).is_err() {
            s.grund = Some(STEIL);
        }
        s
    }

    /// the bodies that are never in the way of load `n` on lorry `k`: the lorry, what is on the load, its own
    fn eigene(&self, sim: &Simulation, k: usize, n: usize) -> Vec<BodyId> {
        let a = &self.aufsaetze.alle[n];
        let mut v = self.ladung.koerper_auf(sim, n, &a.lage, a.art());
        v.push(self.panzer[k].koerper);
        v.extend_from_slice(self.aufsaetze.koerper(n));
        v
    }

    /// the driver's key: go, stop, go on; false: this is no such lorry
    pub(crate) fn haken_taste(&mut self, sim: &mut Simulation, k: usize) -> bool {
        if self.panzer[k].bau.hakenarm.is_none() {
            return false;
        }
        if let Some(i) = self.haken_nr(k).filter(|i| !self.aufsaetze.haken[*i].fertig) {
            let a = &mut self.aufsaetze.haken[i];
            a.haelt = !a.haelt;
            self.ansage = Some(if a.haelt { "Angehalten." } else { "Weiter." });
            return true;
        }
        if self.panzer[k].fahrt.abs() > 0.15 || self.panzer[k].tempo(sim).abs() > 0.15 {
            self.ansage = Some(TRITT);
            return true;
        }
        if let Some(n) = self.aufsaetze.auf_fahrzeug(k) {
            self.absetzen_beginnen(sim, k, n);
        } else {
            self.aufnehmen_beginnen(sim, k);
        }
        true
    }

    fn aufnehmen_beginnen(&mut self, sim: &mut Simulation, k: usize) {
        let Some((n, _)) = self.hinter(sim, k) else {
            self.ansage = Some("Hinter dem Wagen steht nichts, was der Haken greifen kann.");
            return;
        };
        match self.weg_hinauf(sim, k, n) {
            Ok(weg) => {
                let lose = self.lose(sim, n);
                self.aufsaetze.alle[n].offen = false;
                self.aufsaetze.haken.retain(|a| a.k != k);
                let weg = weg.genau(sim, &self.aufsaetze, &self.panzer[k].bau);
                self.aufsaetze.haken.push(Ablauf { k, n, weg, t: 0.0, auf: 1.0, haelt: false, tempo: 0.0, grund: None, fertig: false, versatz: (Iso::IDENTITY, 0.0) });
                self.ansage = Some(if lose { "Achtung: Die Paletten sind nicht verzurrt. B kehrt um." } else { "Der Haken nimmt auf …" });
            }
            Err(f) => self.ansage = Some(f.grund.unwrap_or("Der Haken kommt nicht an den Bügel.")),
        }
    }

    fn absetzen_beginnen(&mut self, sim: &mut Simulation, k: usize, n: usize) {
        let l = self.panzer[k].lage(sim);
        let was = self.als_was(sim, n);
        // (it did not drive since it took this one up: down the same way, to the same place)
        if let Some(i) = self.haken_nr(k).filter(|i| self.aufsaetze.haken[*i].n == n) {
            let w = &self.aufsaetze.haken[i].weg;
            let ab = w.wagen(&self.panzer[k].bau, w.ende()).inv_mul(&l);
            let gleich = ab.pos.length() < 0.06 && ab.rot.to_scaled_axis().length() < 0.012 && w.masse == was.masse;
            let grund = self.aufsaetze.im_weg(sim, w.sorte, w.dazu, &w.ruhe, 0.0, &self.eigene(sim, k, n));
            if gleich && grund.is_none() {
                let a = &mut self.aufsaetze.haken[i];
                (a.auf, a.haelt, a.tempo, a.grund, a.fertig, a.versatz, a.t) = (-1.0, false, 0.0, None, false, (ab, 1.0), a.weg.ende());
                self.abheben(sim, k, n);
                return;
            }
        }
        let s = self.absetzstelle(sim, k, n);
        if s.grund.is_some() {
            self.ansage = s.grund;
            return;
        }
        let leer = Weg::unbeladen(&self.panzer[k].bau, &l, was.masse);
        match Weg::neu(sim, &self.aufsaetze, &self.panzer[k].bau, leer, (s.lage, s.fuesse), was) {
            Ok(weg) => {
                let weg = weg.genau(sim, &self.aufsaetze, &self.panzer[k].bau);
                let t = weg.ende();
                self.aufsaetze.haken.retain(|a| a.k != k);
                self.aufsaetze.haken.push(Ablauf { k, n, weg, t, auf: -1.0, haelt: false, tempo: 0.0, grund: None, fertig: false, versatz: (Iso::IDENTITY, 0.0) });
                self.abheben(sim, k, n);
            }
            Err(f) => self.ansage = Some(f.grund.unwrap_or(STEIL)),
        }
    }

    /// from the lorry's body to one of its own again
    fn abheben(&mut self, sim: &mut Simulation, k: usize, n: usize) {
        let l = self.panzer[k].lage(sim);
        let [y, z] = self.panzer[k].bau.auflage.unwrap_or_default();
        self.aufsaetze.alle[n].lage = l.mul(&Iso::at(Vec3::new(0.0, y, z)));
        self.aufsaetze.nehmen(sim, n, Halt::Haken { k });
        self.last_setzen(sim, k);
        let lose = !self.aufsaetze.alle[n].verzurrt;
        if lose {
            self.ladung.vom_aufsatz(sim, n);
        }
        self.ansage = Some(if self.lose(sim, n) { "Achtung: Die Paletten sind nicht verzurrt. B kehrt um." } else { "Der Haken setzt ab …" });
    }

    /// (Gefecht::stellen) all back to their places but what stays on a vehicle that stays -> which stay
    pub(crate) fn aufsaetze_hinstellen(&mut self, sim: &mut Simulation, bleibt: &[bool], kampf: bool) -> Vec<bool> {
        let dran = |h: Halt| match h {
            Halt::Fahrzeug { k } | Halt::Haken { k } | Halt::Rahmen { k, .. } | Halt::Flugzeug { k, .. } => bleibt[k],
            // (in the fight they stand where they were put, as the loads do)
            Halt::Steht { .. } | Halt::Frei => kampf,
        };
        let v: Vec<bool> = self.aufsaetze.alle.iter().map(|a| dran(a.halt)).collect();
        self.aufsaetze.haken.retain(|a| bleibt[a.k] && v[a.n]);
        self.aufsaetze.heber_hinstellen(bleibt);
        for i in 0..v.len() {
            if !v[i] {
                self.ladung.vom_aufsatz(sim, i);
            }
        }
        self.aufsaetze.hinstellen(sim, |a| dran(a.halt));
        v
    }

    /// (after the vehicles) those that begin on one's back are locked onto it again
    pub(crate) fn aufsaetze_aufsitzen(&mut self, sim: &mut Simulation) {
        for n in 0..self.aufsaetze.alle.len() {
            let a = &self.aufsaetze.alle[n];
            if let Some(k) = a.start_auf.filter(|_| a.frisch && matches!(a.halt, Halt::Steht { .. })) {
                self.aufsitzen(sim, n, k);
            }
        }
    }

    fn aufsitzen(&mut self, sim: &mut Simulation, n: usize, k: usize) {
        let Some((p, [y, z])) = self.panzer.get(k).and_then(|p| p.bau.auflage.map(|a| (p, a))) else { return };
        if p.zerstoert() || self.aufsaetze.auf_fahrzeug(k).is_some() {
            return;
        }
        self.aufsaetze.alle[n].lage = p.lage(sim).mul(&Iso::at(Vec3::new(0.0, y, z)));
        self.aufsaetze.verriegeln(sim, n, Halt::Fahrzeug { k });
        self.last_setzen(sim, k);
    }

    /// what stands on a rack that was just put there is tied down, before it can slide
    fn frische_verzurren(&mut self, sim: &mut Simulation) {
        for n in 0..self.aufsaetze.alle.len() {
            let a = &mut self.aufsaetze.alle[n];
            if !core::mem::replace(&mut a.frisch, false) || !a.verzurrt {
                continue;
            }
            let (l, s, h) = (a.lage, a.art(), a.halt);
            self.ladung.auf_den_aufsatz(sim, n, &l, s);
            if let Halt::Fahrzeug { k } = h {
                self.last_setzen(sim, k);
            }
        }
    }

    /// the lorry's weight and shape with what is locked on it, or without
    pub(crate) fn last_setzen(&mut self, sim: &mut Simulation, k: usize) {
        let last = self.aufsaetze.auf_fahrzeug(k);
        let was = last.map(|n| self.als_was(sim, n));
        // (a low-loader: its own file reckons its weight; as large as it is with the load on it)
        if let Some(t) = &self.panzer[k].tief {
            let geladen = t.geladen.clone();
            self.umladen(sim, k, &geladen);
            let p = &mut self.panzer[k];
            let h = p.bau.halb;
            let mut v: Vec<Vec3> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().flat_map(|(a, c)| [-h.y, h.y].map(|y| Vec3::new(a * h.x, y, c * h.z))).collect();
            if let (Some([y, z]), Some(w)) = (p.bau.auflage, was) {
                let o = y + crate::container::SORTEN[w.sorte].hoch + w.dazu - p.bau.mitte.y;
                v.extend([(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(a, c)| Vec3::new(a * BREIT, o, z + c * LANG - p.bau.mitte.z)));
            }
            if let Ok(f) = Shape::hull_from_points(&v) {
                sim.set_shape(p.koerper, f);
            }
            (p.hoch_beladen, p.ruhig) = (0.0, 0);
            return;
        }
        let p = &mut self.panzer[k];
        let b = p.bau.clone();
        let Some([y, z]) = b.auflage else { return };
        let Some(leer) = p.leer.or_else(|| sim.mass(p.koerper)) else { return };
        p.leer = Some(leer);
        let mut m = leer;
        (p.beladen, p.hoch_beladen) = (0.0, 0.0);
        if let (Some(n), Some(w)) = (last, was) {
            let a = &self.aufsaetze.alle[n];
            let l = a.als_last(w.masse - a.masse(), a.art().boden + 0.9).transformed(&Iso::at(Vec3::new(0.0, y, z) - b.mitte));
            let ganz = leer.mass + l.mass;
            let mut mitte = (leer.center * leer.mass + l.center * l.mass) * (1.0 / ganz);
            // (so high at most that its tyres slide before it falls over, as with every one of them: fahrwerk.rs)
            mitte.y = mitte.y.min(crate::fahrwerk::schwerpunkt(&b) + 0.16);
            m = MassProps::new(ganz, mitte, leer.inertia_about(mitte).add(&l.inertia_about(mitte)));
            (p.beladen, p.hoch_beladen) = (w.masse, y + a.art().hoch + w.dazu);
        }
        sim.set_mass(p.koerper, m);
        if let Some(f) = form(&b, was.map(|w| crate::container::SORTEN[w.sorte].hoch + w.dazu)) {
            sim.set_shape(p.koerper, f);
        }
        p.ruhig = 0;
    }

    /// one more, locked onto the empty lorry `k` as its hook leaves it (the yard at the start, the tests) -> its number
    pub fn aufsatz_beladen(&mut self, sim: &mut Simulation, k: usize, sorte: usize, inhalt: usize) -> Option<usize> {
        let p = self.panzer.get(k)?;
        let [y, z] = p.bau.auflage?;
        if self.aufsaetze.auf_fahrzeug(k).is_some() || self.haken_arbeitet(k) {
            return None;
        }
        let sitz = p.lage(sim).mul(&Iso::at(Vec3::new(0.0, y, z)));
        // (put down well above it, so that it stands on nothing; then locked)
        let n = self.aufsaetze.dazu(sim, sorte, inhalt, sitz.pos + Vec3::Y * 60.0, crate::container::gier(sitz.rot));
        self.aufsaetze.alle[n].start_auf = Some(k);
        self.aufsitzen(sim, n, k);
        Some(n)
    }

    /// the one behind lorry `k` its hook would take, how far its bar is from the tail
    pub fn hinter(&self, sim: &Simulation, k: usize) -> Option<(usize, f64)> {
        let l = self.panzer[k].lage(sim);
        let heck = self.panzer[k].bau.hakenarm.as_ref()?.walze[1];
        let mut best: Option<(usize, f64)> = None;
        for (n, a) in self.aufsaetze.alle.iter().enumerate().filter(|(_, a)| matches!(a.halt, Halt::Steht { .. })) {
            let q = l.inverse_transform_point(a.buegel());
            let vorn = l.rot.inverse_rotate(a.lage.rot.rotate(Vec3::Z)).z;
            let weit = heck - q.z;
            if weit > -1.5 && weit < 16.0 && q.x.abs() < 1.5 + 0.35 * weit.max(0.0) && vorn > 0.6 && q.y.abs() < 5.0 && best.is_none_or(|b| weit < b.1) {
                best = Some((n, weit));
            }
        }
        best
    }

    /// whether something is in the way of the next bit of the way
    fn haken_frei(&self, sim: &Simulation, a: &Ablauf, t: f64) -> Option<&'static str> {
        let b = &self.panzer[a.k].bau;
        let w = &a.weg;
        let ohne = self.eigene(sim, a.k, a.n);
        let nah = |ort: Vec3, h: Vec3, maske: u32| {
            let mut v = Vec::new();
            sim.world().overlap(&Shape::cuboid(h), &Iso::new(ort, w.leer.rot), &Filter::mask(maske), &mut v);
            v.iter().any(|k| !ohne.contains(k))
        };
        if t <= w.zeit[2] {
            // ---- the bare hook
            let Some(h) = &b.hakenarm else { return None };
            let [d, s, _] = w.arm(h, t);
            let [y, z] = h.haken(d, s);
            let o = w.leer.transform_point(Vec3::new(0.0, y, z));
            let halb = Vec3::new(0.30, 0.30, 0.25);
            if nah(o, halb, EBENE_LEUTE) || self.aufsaetze.figur.is_some_and(|f| (f + Vec3::Y - o).length() < 1.3) {
                return Some(crate::container::JEMAND);
            }
            if nah(o, halb, EBENE_AUTO | EBENE_PANZER | EBENE_RUMPF) {
                return Some(crate::container::FAHRZEUG);
            }
            return nah(o, halb, EBENE_WELT | EBENE_TUER | EBENE_LADUNG).then_some(crate::container::ETWAS);
        }
        let (l, _) = w.aufsatz(sim, &self.aufsaetze, b, t);
        if let Some(g) = self.aufsaetze.im_weg(sim, w.sorte, w.dazu, &l, 0.02, &ohne) {
            return Some(g);
        }
        // ---- where it comes down nobody stands under it
        let unten = if a.auf < 0.0 && t < w.zeit[3] { self.aufsaetze.im_weg(sim, w.sorte, w.dazu, &w.ruhe, 0.10, &ohne) } else { None };
        unten.filter(|g| *g != crate::container::ETWAS)
    }

    /// before the physics' step
    pub(crate) fn haken_tick(&mut self, sim: &mut Simulation, befehl: Option<&Befehl>) {
        for p in self.panzer.iter_mut().filter(|p| p.belegt) {
            p.belegt = false;
        }
        if self.aufsaetze.alle.iter().any(|a| a.frisch) {
            self.frische_verzurren(sim);
        }
        // ---- the driver's other key: turn round; at rest: tie down or loosen what is on a rack
        if let Some(b) = befehl.filter(|_| self.panzer.get(self.mein).is_some_and(|p| p.bau.hakenarm.is_some() && !p.zerstoert())) {
            let k = self.mein;
            let geht = self.haken_nr(k).filter(|i| !self.aufsaetze.haken[*i].fertig);
            match geht {
                Some(i) if b.arbeit => {
                    let a = &mut self.aufsaetze.haken[i];
                    (a.auf, a.haelt) = (-a.auf, false);
                    self.ansage = Some("Umgekehrt.");
                }
                Some(_) if (b.vor.abs() > 0.5 || b.seite.abs() > 0.5) && self.uhr.is_multiple_of(20) => self.ansage = Some("Der Haken arbeitet: V hält an, B kehrt um."),
                None if b.arbeit => {
                    let n = self.aufsaetze.auf_fahrzeug(k).or_else(|| self.hinter(sim, k).filter(|h| h.1 < 6.0).map(|h| h.0));
                    match n.filter(|n| !self.aufsaetze.alle[*n].art().tueren) {
                        Some(n) => self.aufsatz_verzurren(sim, n, None),
                        None => self.ansage = Some("Hier ist keine Ladepritsche zum Verzurren."),
                    }
                }
                _ => {}
            }
        }
        let mut i = 0;
        while i < self.aufsaetze.haken.len() {
            if self.aufsaetze.haken[i].fertig {
                i += 1;
                continue;
            }
            let mut a = self.aufsaetze.haken[i].clone();
            let (k, n) = (a.k, a.n);
            // ---- the lorry is gone: what hung on its hook falls
            if self.panzer[k].zerstoert() || self.panzer[k].fracht.is_some() {
                self.aufsaetze.haken.remove(i);
                if matches!(self.aufsaetze.alle[n].halt, Halt::Haken { .. }) && a.t >= a.weg.zeit[3] {
                    // (it lies on the frame already)
                    self.aufsaetze.verriegeln(sim, n, Halt::Fahrzeug { k });
                    self.last_setzen(sim, k);
                } else if matches!(self.aufsaetze.alle[n].halt, Halt::Haken { .. }) {
                    self.ladung.vom_aufsatz(sim, n);
                    self.aufsaetze.fallen(sim, n, Vec3::ZERO, Vec3::ZERO, 0.0);
                }
                continue;
            }
            let b = self.panzer[k].bau.clone();
            let bemannt = befehl.is_some() && k == self.mein;
            // ---- how fast it goes: softly up to its speed and down to nothing, both ways
            let soll = if a.haelt || !bemannt { 0.0 } else { a.auf };
            let mut tempo = crate::panzer::hin(a.tempo, soll, DT / SANFT);
            let ende = a.weg.ende();
            // (what turns round goes on the old way until it stands: looked at is where it goes)
            let mut t = clamp(a.t + tempo * DT, 0.0, ende);
            a.grund = None;
            if tempo != 0.0 {
                let voraus = clamp(a.t + tempo * DT + 0.10 * tempo.signum(), 0.0, ende);
                let mut frei = self.haken_frei(sim, &Ablauf { auf: tempo.signum(), ..a.clone() }, voraus);
                // (its doors are shut before it is lifted)
                if frei.is_none() && a.t <= a.weg.zeit[2] && t > a.weg.zeit[2] && !self.aufsaetze.alle[n].zu() {
                    frei = Some(OFFEN);
                }
                if frei.is_some() {
                    (a.grund, tempo, t) = (frei, 0.0, a.t);
                }
            } else if !a.haelt && bemannt {
                a.grund = self.haken_frei(sim, &a, clamp(a.t + 0.10 * a.auf, 0.0, ende));
            }
            // (one hears it work; steel on steel as the hook takes the bar, as it comes down, as it locks)
            self.pumpt(k, tempo != 0.0);
            let hebt = a.weg.zeit[2];
            let schlaegt = |x: f64| (a.t - x) * (t - x) < 0.0;
            if [a.weg.zeit[1], hebt, a.weg.zeit[3]].into_iter().any(schlaegt) || t != a.t && (t >= ende || t <= 0.0) {
                self.klackt(k, self.aufsaetze.alle[n].buegel());
            }
            // ---- from the ground, back onto it
            if a.t <= hebt && t > hebt {
                self.aufsaetze.nehmen(sim, n, Halt::Haken { k });
                if self.aufsaetze.alle[n].verzurrt {
                    let (l, s) = (self.aufsaetze.alle[n].lage, self.aufsaetze.alle[n].art());
                    self.ladung.auf_den_aufsatz(sim, n, &l, s);
                } else {
                    let (l, s) = (self.aufsaetze.alle[n].lage, self.aufsaetze.alle[n].art());
                    self.ladung.wecken(sim, &l, s);
                }
            } else if a.t > hebt && t <= hebt {
                self.aufsaetze.absetzen(sim, n, a.weg.ruhe, a.weg.fuesse, None);
                self.ansage = Some("Abgesetzt.");
            }
            (a.t, a.tempo) = (t, tempo);
            a.versatz.1 = (a.versatz.1 - DT / 0.9).max(0.0);
            // ---- everything to its place
            if let Some(h) = &b.hakenarm {
                let [d, s, r] = a.weg.arm(h, t);
                let g = &mut self.panzer[k].gelenke;
                (g[h.dreh], g[h.schub]) = (d, s);
                for &x in &h.riegel {
                    g[x] = r * b.gelenke[x].bis;
                }
                crate::zylinder::stellen(&b, g);
            }
            if t > hebt {
                let (l, f) = if t >= a.weg.zeit[3] {
                    let [y, z] = b.auflage.unwrap_or_default();
                    (a.wagen(&b).mul(&Iso::at(Vec3::new(0.0, y, z))), [0.0; 4])
                } else {
                    a.weg.aufsatz(sim, &self.aufsaetze, &b, t)
                };
                self.aufsaetze.bewegen(sim, n, l, f, DT);
            }
            self.panzer[k].belegt = true;
            if t >= ende && a.auf > 0.0 {
                // ---- locked: a part of the lorry
                (a.fertig, a.tempo) = (true, 0.0);
                let (l, s) = (self.aufsaetze.alle[n].lage, self.aufsaetze.alle[n].art());
                self.ladung.auf_den_aufsatz(sim, n, &l, s);
                self.aufsaetze.verriegeln(sim, n, Halt::Fahrzeug { k });
                self.last_setzen(sim, k);
                self.panzer[k].belegt = false;
                self.ansage = Some("Verriegelt.");
                sim.set_iso(self.panzer[k].koerper, a.wagen(&b).mul(&Iso::at(b.mitte)));
                sim.set_velocity(self.panzer[k].koerper, Vec3::ZERO, Vec3::ZERO);
                self.aufsaetze.haken[i] = a;
                i += 1;
            } else if t <= 0.0 && a.auf < 0.0 {
                self.panzer[k].belegt = false;
                self.aufsaetze.haken.remove(i);
            } else {
                self.aufsaetze.haken[i] = a;
                i += 1;
            }
        }
    }

    /// after the physics' step: the lorry at work stands where it stood; what is locked on one goes with it
    pub(crate) fn haken_folgen(&mut self, sim: &mut Simulation) {
        for a in self.aufsaetze.haken.iter().filter(|a| !a.fertig) {
            let p = &self.panzer[a.k];
            sim.set_iso(p.koerper, a.wagen(&p.bau).mul(&Iso::at(p.bau.mitte)));
            sim.set_velocity(p.koerper, Vec3::ZERO, Vec3::ZERO);
        }
        for a in &mut self.aufsaetze.alle {
            let (k, rel) = match a.halt {
                Halt::Fahrzeug { k } => match self.panzer[k].bau.auflage {
                    Some([y, z]) => (k, Iso::at(Vec3::new(0.0, y, z))),
                    None => continue,
                },
                Halt::Flugzeug { k, rel } => (k, rel),
                _ => continue,
            };
            a.lage = self.panzer[k].lage(sim).mul(&rel);
        }
    }

    /// tie down what stands on a rack, or loosen it (`soll`: the one or the other)
    pub(crate) fn aufsatz_verzurren(&mut self, sim: &mut Simulation, n: usize, soll: Option<bool>) {
        let a = &self.aufsaetze.alle[n];
        let (l, s, fest) = (a.lage, a.art(), soll.unwrap_or(!a.verzurrt));
        self.aufsaetze.alle[n].verzurrt = fest;
        // (on a lorry's back it is held either way until it goes down)
        if fest {
            self.ladung.auf_den_aufsatz(sim, n, &l, s);
        } else if matches!(self.aufsaetze.alle[n].halt, Halt::Steht { .. } | Halt::Haken { .. }) {
            self.ladung.vom_aufsatz(sim, n);
        }
        self.ansage = Some(if fest { "Die Paletten sind verzurrt." } else { "Die Paletten sind losgebunden." });
    }

    /// somebody on foot at one: what he can do there, and he does it (`tut`)
    pub(crate) fn aufsatz_von_hand(&mut self, sim: &mut Simulation, figur: Vec3, tut: bool) -> Option<(&'static str, Vec3)> {
        if self.aufsaetze.alle.is_empty() {
            return None;
        }
        let (n, text, ort) = self.aufsaetze.von_hand(figur, |n| {
            let a = &self.aufsaetze.alle[n];
            self.ladung.auf_dem_aufsatz(sim, n, &a.lage, a.art()).0 > 0.0
        })?;
        if tut {
            if self.aufsaetze.alle[n].art().tueren {
                self.aufsaetze.alle[n].offen = !self.aufsaetze.alle[n].offen;
            } else {
                self.aufsatz_verzurren(sim, n, None);
            }
            return None;
        }
        Some((text, ort))
    }

    /// the motor drives the pumps while something moves
    pub(crate) fn pumpt(&mut self, k: usize, tut: bool) {
        if tut {
            let p = &mut self.panzer[k];
            let w = p.bau.w.drehzahl;
            p.drehzahl = crate::panzer::hin(p.drehzahl, w[0] + 0.45 * (w[1] - w[0]), 5200.0 * DT);
            p.gas = crate::panzer::hin(p.gas, 0.5, 6.0 * DT);
        }
    }

    pub(crate) fn klackt(&mut self, k: usize, ort: Vec3) {
        self.panzer[k].laute.push(crate::umfeld::Laut { art: crate::umfeld::LautArt::Gurt, ort });
    }

    /// what the player's lorry has to say
    pub fn hakenstand(&self, sim: &Simulation) -> Option<Hakenstand> {
        let k = self.mein;
        let p = self.panzer.get(k).filter(|p| p.bau.hakenarm.is_some() && !p.zerstoert())?;
        if let Some(a) = self.aufsaetze.haken.iter().find(|a| a.k == k && !a.fertig) {
            let z = &a.weg.zeit;
            let auf = a.auf > 0.0;
            let was = if a.t < z[1] {
                if auf { "Der Arm fährt aus" } else { "Der Arm fährt ein" }
            } else if a.t <= z[2] {
                if auf { "Der Haken greift" } else { "Der Haken löst sich" }
            } else if a.t < z[3] {
                if auf { "Er zieht auf" } else { "Er lässt ab" }
            } else if auf {
                "Er verriegelt"
            } else {
                "Er entriegelt"
            };
            return Some(Hakenstand::Geht { n: a.n, was, anteil: if auf { a.t / a.weg.ende() } else { 1.0 - a.t / a.weg.ende() }, auf, haelt: a.haelt, grund: a.grund, stelle: a.weg.ruhe });
        }
        if let Some(n) = self.aufsaetze.auf_fahrzeug(k) {
            let w = self.als_was(sim, n);
            let steht = p.fahrt.abs() < 2.5;
            let stelle = if steht { self.absetzstelle(sim, k, n) } else { Stelle { lage: Iso::IDENTITY, fuesse: [0.0; 4], grund: Some(TRITT) } };
            return Some(Hakenstand::Beladen { n, masse: w.masse, stelle, lose: self.lose(sim, n) });
        }
        let Some((n, _)) = self.hinter(sim, k) else { return Some(Hakenstand::Leer) };
        let w = self.weg_hinauf(sim, k, n);
        let fehlt = w.as_ref().err().copied().unwrap_or_default();
        let l = p.lage(sim);
        let a = &self.aufsaetze.alle[n];
        let (seite, winkel) = (l.inverse_transform_point(a.buegel()).x, gier(l.rot.conjugate().mul(a.lage.rot)));
        Some(Hakenstand::Vor { n, fehlt: Fehlt { seite, winkel, ..fehlt }, geht: w.is_ok(), lose: self.lose(sim, n) })
    }
}

impl Ablauf {
    /// where the lorry is held just now
    pub fn wagen(&self, b: &Bauart) -> Iso {
        let w = self.weg.wagen(b, self.t);
        let (v, rest) = (&self.versatz.0, sanft(self.versatz.1));
        if rest == 0.0 { w } else { w.mul(&Iso::new(v.pos * rest, teil(v.rot, rest))) }
    }

    /// it is being lifted or let down just now
    pub fn traegt(&self) -> bool {
        !self.fertig && self.t > self.weg.zeit[2]
    }
}

// ---- in a save (aufsatz_speicher.rs)

impl Ablauf {
    pub(crate) fn schreiben(&self, w: &mut game::save::Writer) {
        use crate::aufsatz_speicher::iso;
        let g = &self.weg;
        w.u32(self.k as u32);
        w.u32(self.n as u32);
        iso(w, &g.leer);
        iso(w, &g.ruhe);
        iso(w, &Iso::new(Vec3::ZERO, g.schraeg));
        w.u8(g.sorte as u8);
        for x in g.fuesse.iter().chain(&g.auflage).chain(&g.buegel).chain(&g.dran).chain(&g.davor).chain(&g.zeit).chain(&[g.masse, g.dazu, g.quer, g.walze, self.t, self.auf, self.tempo, self.versatz.1]) {
            w.f64(*x);
        }
        iso(w, &self.versatz.0);
        w.bool(self.haelt);
        w.bool(self.fertig);
    }

    pub(crate) fn lesen(r: &mut game::save::Reader<'_>) -> Result<Ablauf, game::save::SaveError> {
        use crate::aufsatz_speicher::{lies_iso, zahlen};
        let (k, n) = (r.u32()? as usize, r.u32()? as usize);
        let (leer, ruhe, schraeg, sorte) = (lies_iso(r)?, lies_iso(r)?, lies_iso(r)?.rot, r.u8()? as usize);
        let (fuesse, auflage, buegel, dran, davor, zeit) = (zahlen(r)?, zahlen(r)?, zahlen(r)?, zahlen(r)?, zahlen(r)?, zahlen::<5>(r)?);
        let [masse, dazu, quer, walze, t, auf, tempo, rest] = zahlen(r)?;
        let (versatz, haelt, fertig) = (lies_iso(r)?, r.bool()?, r.bool()?);
        if sorte >= crate::container::SORTEN.len() || zeit.windows(2).any(|z| z[0] >= z[1]) || zeit[0] <= 0.0 || !(0.0..=zeit[4]).contains(&t) || auf.abs() != 1.0 || !(0.0..1.0).contains(&walze) || walze == 0.0 {
            return Err(r.malformed("ein Hakenarm"));
        }
        let weg = Weg { leer, ruhe, fuesse, masse, dazu, sorte, auflage, buegel, quer, dran, davor, schraeg, zeit, walze };
        Ok(Ablauf { k, n, weg, t, auf, haelt, tempo, grund: None, fertig, versatz: (versatz, rest) })
    }
}

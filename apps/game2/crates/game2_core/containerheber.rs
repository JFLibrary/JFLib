// containerheber -- (Munster) a big wheeled lifter with a boom and a frame under it: it takes a container or a flat rack from above at its four
// corners, turns it, sets it down on the ground, on a lorry, on another container
//
//   Greifbau     the numbers of boom and frame (GREIFER in the vehicle's masse.jfs): its joints, its reach
//   Griff        where the frame is in the vehicle's frame: the middle of its underside, how it is turned
//   Strecke      one whole way, from the bare frame over the load at rest to the load carried, as a function of the time alone
//   Heber        one such vehicle's state: its frame, what it does, what it carries
//   Heberstand   what its driver has to know (container_hud.rs)
//
//   impl Gefecht heber_taste (V), heber_tick (before the physics' step), heber_folgen (after it), heberstand
//
// Taking up and putting down are one way (as in hakenlader.rs) gone in the one or the other direction: over the load, down onto it, the four locks
// turn, its weight comes onto the boom, up, over, turned, back to where it is carried.  It can stop anywhere and turn round.  The vehicle is held
// while it goes on, so is a lorry under the load: its springs give as the weight comes onto them.  Carried it is a body of its own, fixed to
// the vehicle: it pushes and is pushed by the physics' rules.  By hand (B) the frame goes up and down, out and in, and turns.

use alloc::string::String;
use alloc::vec::Vec;

use physics::math::{atan2, clamp, cos, sin, sqrt};
use physics::{BodyId, Filter, Iso, Joint, JointId, JointKind, Quat, Shape, Simulation, Vec3};

use crate::bauart::{Bauart, Gelenk};
use crate::container::{drehung, gier, schief, Aufsaetze, Halt, Stelle, BREIT, LANG, STEIL};
use crate::daten::Wert;
use crate::gefecht::Gefecht;
use crate::hakenlader::{federn, gefedert, sanft, teil, Was};
use crate::panzer::{hin, Befehl};
use crate::spiel::DT;
use crate::welt::{EBENE_AUTO, EBENE_LADUNG, EBENE_LEUTE, EBENE_PANZER, EBENE_TUER, EBENE_WELT};

const PI: f64 = core::f64::consts::PI;
const RECHTS: f64 = 0.5 * PI;
/// it takes what leans so much at most (radians)
const NEIGUNG: f64 = 0.105;
/// so high over what it is about to take or has just left
const FREI: f64 = 0.45;
/// so high over the next one as it drives up to it with nothing on its frame
const UEBER: f64 = 0.55;
/// how fast the frame goes bare and with a load (m/s, rad/s)
const LEER: [f64; 2] = [0.75, 0.55];
const VOLL: [f64; 2] = [0.50, 0.32];
/// by hand
const HAND: [f64; 2] = [0.45, 0.30];
/// the locks turn, the weight goes over in so many seconds
const RIEGELN: f64 = 0.9;
const LASTEN: f64 = 1.1;
/// what is on its way starts and stops within so many seconds
const SANFT: f64 = 0.45;
/// a load is turned only with its middle so far before the vehicle's frame's middle
const DREHWEIT: f64 = 7.15;
/// a place on a lorry or on another one counts for so far from where the load hangs (m), so far askew (radians)
const SITZ: [f64; 2] = [3.4, 0.35];
/// with a load it goes at this share of its speed
const LANGSAM: f64 = 0.45;
/// how high the frame's beams stand over its underside
const RAHMEN_HOCH: f64 = 0.42;

/// boom and frame: the joints, their reach
#[derive(Clone, Debug, PartialEq)]
pub struct Greifbau {
    pub ausleger: usize,
    pub teleskop: usize,
    /// the boom's sections go out together: so many times the first one's way
    stufen: f64,
    pub neigung: usize,
    pub wiege: usize,
    pub drehen: usize,
    pub schieben: usize,
    pub quer: usize,
    pub riegel: usize,
    /// the arms that take a rack: they fold down, they close
    pub arm: usize,
    pub klemme: usize,
    /// the boom's pivot [y, z]; from there with it level and drawn in the frame's joint: along it, across it
    lager: [f64; 2],
    lang: f64,
    hoch: f64,
    /// from that joint down to the frame's underside
    pub haengt: f64,
    /// what it lifts (kg), where its front ends (z), where it carries the top of a load [y, z], how high its frame is over a rack's underside
    pub traegt: f64,
    pub vorn: f64,
    pub fahrt: [f64; 2],
    pub pritsche: f64,
    /// each joint's stops, in the order of `Stellung`
    grenzen: [[f64; 2]; 7],
    /// the boom from behind: where each section ends drawn in, how deep its underside is there, in the boom's own frame [z, y]; half its width
    arm_unten: [[f64; 2]; 3],
    arm_breit: f64,
}

/// boom, sections, tilt along, tilt across, turn, shift along the frame, across it
type Stellung = [f64; 7];

impl Greifbau {
    pub fn lesen(w: &Wert, gelenke: &[Gelenk]) -> Result<Greifbau, String> {
        let k = |n: &str| w.get(n).and_then(|v| v.text()).and_then(|t| gelenke.iter().position(|g| g.name == t)).ok_or_else(|| alloc::format!("GREIFER: {n}: das Gelenk gibt es nicht"));
        let z = |n: &str| w.get(n).and_then(|v| v.zahl()).ok_or_else(|| alloc::format!("GREIFER: {n}: eine Zahl erwartet"));
        let fahrt = w.get("fahrt").and_then(|v| v.zahlen::<2>()).ok_or("GREIFER: fahrt: [y, z] erwartet")?;
        let kopf = w.get("kopf").and_then(|v| v.zahlen::<2>()).ok_or("GREIFER: kopf: [y, z] erwartet")?;
        let (ausleger, teleskop) = (k("ausleger")?, k("teleskop")?);
        let l = gelenke[ausleger].ort;
        let j = [ausleger, teleskop, k("neigung")?, k("wiege")?, k("drehen")?, k("schieben")?, k("quer")?];
        let mut grenzen = j.map(|k| [gelenke[k].von.min(gelenke[k].bis), gelenke[k].von.max(gelenke[k].bis)]);
        let stufen = 1.0 + gelenke.iter().filter(|g| g.wie == Some(teleskop)).count() as f64;
        grenzen[1] = grenzen[1].map(|x| x * stufen);
        let [_, _, neigung, wiege, drehen, schieben, quer] = j;
        let mut arm_unten = [[0.0; 2]; 3];
        let v = w.get("arm_unten").and_then(|v| v.liste()).unwrap_or(&[]);
        if v.len() != 3 {
            return Err("GREIFER: arm_unten: drei Schüsse [z, y] erwartet".into());
        }
        for (a, v) in arm_unten.iter_mut().zip(v) {
            *a = v.zahlen::<2>().ok_or("GREIFER: arm_unten: [z, y] erwartet")?;
        }
        Ok(Greifbau {
            ausleger, teleskop, stufen, neigung, wiege, drehen, schieben, quer,
            riegel: k("riegel")?, arm: k("arm")?, klemme: k("klemme")?,
            lager: [l.y, l.z], lang: kopf[1] - l.z, hoch: kopf[0] - l.y,
            haengt: z("haengt")?, traegt: z("traegt")?, vorn: z("vorn")?, fahrt, pritsche: z("pritsche")?, grenzen, arm_unten, arm_breit: z("arm_breit")?,
        })
    }

    /// how the joints have to stand for the frame's underside to be there in the vehicle's frame, turned by `d` (as counted by its joint)
    pub fn stellung(&self, l: &Iso, d: f64) -> Stellung {
        let (u, laengs, quer) = (l.rot.rotate(Vec3::Y), l.rot.rotate(Vec3::Z), l.rot.rotate(Vec3::X));
        let wiege = atan2(-u.x, sqrt(u.y * u.y + u.z * u.z));
        let neigt = atan2(u.z, u.y);
        // ---- what stands beside the boom's plane is made up by the shift: along the frame, or across it, whichever goes that way
        let o = l.pos + u * self.haengt;
        let g = 0.18;
        let n = laengs.x * laengs.x + g * quer.x * quer.x;
        let (s, q) = (o.x * laengs.x / n, o.x * g * quer.x / n);
        let o = o - laengs * s - quer * q;
        let (dy, dz) = (o.y - self.lager[0], o.z - self.lager[1]);
        let r = sqrt((dy * dy + dz * dz - self.hoch * self.hoch).max(0.01));
        let a = atan2(dy, dz) - atan2(self.hoch, r);
        [a, r - self.lang, neigt + a, wiege, d, s, q]
    }

    pub fn geht(&self, s: &Stellung) -> bool {
        s.iter().zip(&self.grenzen).all(|(x, g)| *x >= g[0] - 1e-9 && *x <= g[1] + 1e-9)
    }

    /// whether the boom would lie on its own frame (or on what hangs there): one end of it points back under the boom, and that is too steep
    fn arm_liegt_auf(&self, l: &Iso, s: &Stellung, last: bool) -> bool {
        let (c, n, je) = (cos(s[0]), sin(s[0]), s[1] / self.stufen);
        let drin = |x: f64, y: f64, z: f64| {
            let p = l.transform_point(Vec3::new(x, y, z));
            if p.x.abs() > self.arm_breit {
                return false;
            }
            let (y, z) = (p.y - self.lager[0], p.z - self.lager[1]);
            let (y, z) = (y * c - z * n, y * n + z * c);
            self.arm_unten.iter().enumerate().find(|(i, q)| z < q[0] + *i as f64 * je).is_some_and(|(_, q)| y > q[1] - 0.02)
        };
        (-12..=12).any(|i| {
            let e = i as f64 / 12.0;
            drin(0.70, RAHMEN_HOCH, e * LANG) || drin(-0.70, RAHMEN_HOCH, e * LANG) || drin(e * BREIT, RAHMEN_HOCH, LANG) || drin(e * BREIT, RAHMEN_HOCH, -LANG)
                || last && (drin(BREIT, 0.0, e * LANG) || drin(-BREIT, 0.0, e * LANG))
        })
    }

    fn setzen(&self, gelenke: &mut [f64], s: &Stellung) {
        for (k, x) in [self.ausleger, self.teleskop, self.neigung, self.wiege, self.drehen, self.schieben, self.quer].into_iter().zip(s) {
            if let Some(g) = gelenke.get_mut(k) {
                *g = if k == self.teleskop { x / self.stufen } else { *x };
            }
        }
    }

    /// the frame's turn (as its joint counts) for a load turned so against the vehicle, either way round where `beide`: the one next to `nah`
    fn drehwert(&self, um: f64, nah: f64, beide: bool) -> Option<f64> {
        let [lo, hi] = self.grenzen[4];
        let schritt = if beide { PI } else { 2.0 * PI };
        (-4..=4).map(|i| um + i as f64 * schritt).filter(|d| *d >= lo && *d <= hi).min_by(|a, b| (a - nah).abs().total_cmp(&(b - nah).abs()))
    }

    /// how high the frame's underside is over a load's underside
    pub fn ueber(&self, sorte: usize) -> f64 {
        let s = &crate::container::SORTEN[sorte];
        if s.tueren { s.hoch } else { self.pritsche }
    }
}

/// where the frame is: the middle of its underside before the vehicle's frame's middle [y, z], its turn
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Griff {
    pub hoch: f64,
    pub weit: f64,
    pub dreh: f64,
}

impl Griff {
    pub fn iso(&self) -> Iso {
        Iso::new(Vec3::new(0.0, self.hoch, self.weit), drehung(self.dreh))
    }

    fn fahrt(g: &Greifbau, nah: f64) -> Griff {
        Griff { hoch: g.fahrt[0], weit: g.fahrt[1], dreh: if nah < 0.0 { -RECHTS } else { RECHTS } }
    }

    /// the bare frame as it drives with it: along the vehicle, so that it passes between trees; where something stands ahead that it could take
    /// it is across (`fahrt`)
    fn leer(g: &Greifbau) -> Griff {
        Griff { dreh: 0.0, ..Griff::fahrt(g, 0.0) }
    }
}

/// a place on the way in the world: the middle of the frame's underside, its turn as the joint counts it plus the vehicle's yaw, how it leans
#[derive(Clone, Copy, Debug, PartialEq)]
struct Punkt {
    ort: Vec3,
    um: f64,
    kippt: Quat,
    zeit: f64,
}

impl Punkt {
    fn aus(l: &Iso, um: f64) -> Punkt {
        Punkt { ort: l.pos, um, kippt: l.rot.mul(drehung(-um)).normalize(), zeit: 0.0 }
    }

    fn iso(&self) -> Iso {
        Iso::new(self.ort, self.kippt.mul(drehung(self.um)).normalize())
    }
}

/// one whole way (0 s: the bare frame .. its end: the load carried)
#[derive(Clone, Debug, PartialEq)]
pub struct Strecke {
    /// the vehicle's frame with nothing on it, its yaw
    leer: Iso,
    gier: f64,
    punkte: Vec<Punkt>,
    /// it is over the load; on it; the locks have turned; its weight is on the boom; the end
    zeit: [f64; 5],
    pub was: Was,
    /// the frame's underside over the load's
    ueber: f64,
    /// where the load rests, with its feet, on what
    pub ruhe: Iso,
    pub fuesse: [f64; 4],
    pub worauf: Worauf,
    /// the lorry under it with nothing on it, how far it goes down under the load
    unten: Option<(Iso, [f64; 2])>,
}

/// what a load stands on
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Worauf {
    Boden,
    Wagen(usize),
    Stapel(usize),
}

impl Strecke {
    pub fn ende(&self) -> f64 {
        self.zeit[4]
    }

    /// when the load leaves the ground
    fn hebt(&self) -> f64 {
        self.zeit[2]
    }

    /// how much of the weight is on the boom
    fn getragen(&self, t: f64) -> f64 {
        sanft((t - self.zeit[2]) / (self.zeit[3] - self.zeit[2]))
    }

    fn rahmen(&self, t: f64) -> Punkt {
        let p = &self.punkte;
        let i = p.iter().skip(1).position(|q| t < q.zeit).unwrap_or(p.len() - 2);
        let (a, b) = (&p[i], &p[i + 1]);
        let e = sanft((t - a.zeit) / (b.zeit - a.zeit).max(1e-9));
        if e >= 1.0 {
            return *b;
        }
        Punkt { ort: a.ort + (b.ort - a.ort) * e, um: a.um + (b.um - a.um) * e, kippt: teil(b.kippt.mul(a.kippt.conjugate()), e).mul(a.kippt).normalize(), zeit: t }
    }

    /// the vehicle's frame: it leans to what it carries
    pub fn wagen(&self, b: &Bauart, t: f64) -> Iso {
        let m = self.getragen(t);
        if m <= 0.0 {
            return self.leer;
        }
        let z = self.leer.inverse_transform_point(self.rahmen(t).ort).z;
        self.leer.mul(&gefedert(federn(b, self.was.masse * m, z)))
    }

    /// the lorry under it
    pub fn wagen_unten(&self, t: f64) -> Option<Iso> {
        self.unten.map(|(l, f)| {
            let m = 1.0 - self.getragen(t);
            l.mul(&gefedert(f.map(|x| x * m)))
        })
    }

    /// where the load is
    pub fn aufsatz(&self, t: f64) -> (Iso, [f64; 4]) {
        if t <= self.hebt() {
            return (self.ruhe, self.fuesse);
        }
        // (its feet go in as it goes up)
        let f = 1.0 - sanft((t - self.zeit[3]) / 1.2);
        (self.rahmen(t).iso().mul(&Iso::at(Vec3::new(0.0, -self.ueber, 0.0))), self.fuesse.map(|x| x * f))
    }

    /// the frame in the vehicle's frame, its turn as the joint counts
    fn griff(&self, b: &Bauart, t: f64) -> (Iso, f64) {
        let p = self.rahmen(t);
        (self.wagen(b, t).inv_mul(&p.iso()), p.um - self.gier)
    }

    /// the locks (0 open .. 1), the arms for a rack (0 folded .. 1 down), whether they close (0 .. 1)
    fn schloss(&self, t: f64) -> [f64; 3] {
        let [t0, t1, t2, ..] = self.zeit;
        let zu = sanft((t - t1) / (t2 - t1));
        if crate::container::SORTEN[self.was.sorte].tueren { [zu, 0.0, 0.0] } else { [0.0, sanft(t / t0.max(0.1)), zu] }
    }
}

/// one such vehicle
#[derive(Clone, Debug, PartialEq)]
pub struct Heber {
    pub k: usize,
    pub griff: Griff,
    /// the driver moves the frame by hand; which way his lever goes (0: up and down, 1: out and in)
    pub hand: bool,
    pub hebel: u8,
    /// he wants it on the ground, whatever else there is
    pub boden: bool,
    pub lauf: Option<Lauf>,
    /// what holds the load while it drives
    fest: Option<JointId>,
    /// the last time it was moved by hand: how fast
    tempo: [f64; 2],
    /// how the locks and arms are while nothing goes on
    schloss: [f64; 3],
    /// where it stood as the driver took to the levers: a load that swings does not push it about
    steht: Option<Iso>,
}

/// what it does
#[derive(Clone, Debug, PartialEq)]
pub struct Lauf {
    pub n: usize,
    pub strecke: Strecke,
    pub t: f64,
    pub auf: f64,
    pub haelt: bool,
    pub tempo: f64,
    pub grund: Option<&'static str>,
}

/// what is missing before it can take one, or put it there
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fehlt {
    /// so much further ahead (below 0: back), so far to the left
    pub weit: f64,
    pub seite: f64,
    pub grund: Option<&'static str>,
}

/// what its driver has to know
#[derive(Clone, Debug, PartialEq)]
pub enum Heberstand {
    /// nothing before it it could take
    Leer,
    Vor { n: usize, fehlt: Fehlt, geht: bool, lose: bool, stelle: Iso },
    Geht { n: usize, was: &'static str, anteil: f64, auf: bool, haelt: bool, grund: Option<&'static str>, stelle: Iso },
    Traegt { n: usize, masse: f64, stelle: Stelle, worauf: Worauf, lose: bool },
}

const TRITT: &str = "Erst anhalten.";
const DRAUF: &str = "Darauf steht noch einer.";
const DRIN: &str = "Da ist noch jemand drin.";
const OFFEN: &str = "Die Türen sind noch offen.";
const SCHWER: &str = "Zu schwer für diesen Wagen.";
const REICHT: &str = "So weit reicht der Arm nicht.";
const AUF_IHM: &str = "Der Arm käme auf den Rahmen: weiter weg oder quer davor.";
const NAH: &str = "Zu nah am Wagen: erst weiter hinaus.";
const ARBEITET: &str = "Der Heber arbeitet: V hält an, B kehrt um.";
const STOESST: &str = "Der Rahmen stößt an: erst heben (B).";
const HAKEN: &str = "Der Haken des Wagens arbeitet noch.";

impl Gefecht {
    fn heber_nr(&self, k: usize) -> Option<usize> {
        self.aufsaetze.heber.iter().position(|h| h.k == k)
    }

    pub fn heber(&self, k: usize) -> Option<&Heber> {
        self.aufsaetze.heber.iter().find(|h| h.k == k)
    }

    /// which one its frame holds
    pub fn am_rahmen(&self, k: usize) -> Option<usize> {
        self.aufsaetze.alle.iter().position(|a| matches!(a.halt, Halt::Rahmen { k: m, .. } if m == k))
    }

    /// a seat for a load on a lorry: where it stands with it on, the lorry's frame bare, how far that goes down under it
    fn sitz_wagen(&self, sim: &Simulation, k: usize, masse: f64) -> Option<(Iso, Iso, [f64; 2])> {
        let p = &self.panzer[k];
        let [y, z] = p.bau.auflage?;
        let l = p.lage(sim);
        // (a low-loader lies on its tractor and is held: it does not give)
        let f = if p.tief.is_some() { [0.0; 2] } else { federn(&p.bau, masse, z) };
        let (leer, voll) = if self.aufsaetze.auf_fahrzeug(k).is_some() { (l.mul(&gefedert(f).inv_mul(&Iso::IDENTITY)), l) } else { (l, l.mul(&gefedert(f))) };
        Some((voll.mul(&Iso::at(Vec3::new(0.0, y, z))), leer, f))
    }

    /// the way between the bare frame at `a` and the load carried at `z`, over the load at rest there; where the boom would come down on the frame as
    /// that turns on its way out, it turns further out first
    #[allow(clippy::too_many_arguments)]
    fn strecke(&self, sim: &Simulation, k: usize, was: Was, liegt: (Iso, [f64; 4]), worauf: Worauf, leer: Iso, a: Griff, z: Griff, last: Option<Iso>) -> Result<Strecke, Fehlt> {
        match self.strecke_so(sim, k, was, liegt, worauf, leer, a, z, last, false) {
            Err(Fehlt { grund: Some(AUF_IHM), .. }) => self.strecke_so(sim, k, was, liegt, worauf, leer, a, z, last, true),
            s => s,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn strecke_so(&self, sim: &Simulation, k: usize, was: Was, (ruhe, fuesse): (Iso, [f64; 4]), worauf: Worauf, leer: Iso, a: Griff, z: Griff, last: Option<Iso>, aussen: bool) -> Result<Strecke, Fehlt> {
        let b = &self.panzer[k].bau;
        let Some(g) = &b.greifer else { return Err(Fehlt::default()) };
        let nein = |grund| Fehlt { grund: Some(grund), ..Fehlt::default() };
        let ueber = g.ueber(was.sorte);
        let gi = gier(leer.rot);
        let rel = leer.inv_mul(&ruhe);
        if schief(rel.rot) > NEIGUNG {
            return Err(nein(STEIL));
        }
        // ---- the frame on it
        let dran = ruhe.mul(&Iso::at(Vec3::new(0.0, ueber, 0.0)));
        let d = g.drehwert(gier(rel.rot), if last.is_some() { z.dreh } else { a.dreh }, false).ok_or(nein(REICHT))?;
        let mut auf_ihm = Punkt::aus(&dran, d + gi);
        auf_ihm.kippt = dran.rot.mul(drehung(-(d + gi))).normalize();
        // (a lorry under it comes up as the weight leaves it)
        let unten = match worauf {
            Worauf::Wagen(w) => self.sitz_wagen(sim, w, was.masse).map(|(_, l, f)| (l, f)),
            _ => None,
        };
        let mut leicht = auf_ihm;
        if let (Some((l, _)), Worauf::Wagen(w)) = (unten, worauf) {
            let [y, zz] = self.panzer[w].bau.auflage.unwrap_or_default();
            leicht = Punkt::aus(&l.mul(&Iso::new(Vec3::new(0.0, y, zz), Quat::IDENTITY)).mul(&Iso::at(Vec3::new(0.0, ueber, 0.0))), d + gi);
        }
        let hoch = Vec3::Y * FREI;
        // ---- its reach, before anything else: how much further, how far beside
        let s = g.stellung(&leer.inv_mul(&auf_ihm.iso()), d);
        if !g.geht(&s) {
            let q = rel.pos;
            let weit = if s[1] > g.grenzen[1][1] { s[1] - g.grenzen[1][1] } else if s[1] < g.grenzen[1][0] { s[1] - g.grenzen[1][0] } else { 0.0 };
            let seite = if s[5].abs() > g.grenzen[5][1] || s[6].abs() > g.grenzen[6][1] { q.x } else { 0.0 };
            return Err(Fehlt { weit, seite, grund: (weit == 0.0 && seite == 0.0).then_some(REICHT) });
        }
        // ---- from the one to the next, with stops where it turns another way
        let auf_boden = |h: &Griff| {
            let l = leer.mul(&h.iso());
            Punkt { ort: l.pos, um: h.dreh + gi, kippt: l.rot.mul(drehung(-(h.dreh + gi))).normalize(), zeit: 0.0 }
        };
        let anfang = auf_boden(&a);
        let schluss = match last {
            Some(l) => Punkt::aus(&l.mul(&Iso::at(Vec3::new(0.0, ueber, 0.0))), z.dreh + gi),
            None => {
                let l = leer.mul(&gefedert(federn(b, was.masse, z.weit))).mul(&z.iso());
                Punkt::aus(&l, z.dreh + gi)
            }
        };
        let mut p = alloc::vec![anfang];
        let weiter = |p: &mut Vec<Punkt>, q: Punkt, v: [f64; 2]| {
            let l = p[p.len() - 1];
            let (weg, um) = ((q.ort - l.ort).length(), (q.um - l.um).abs() + schief(q.kippt.mul(l.kippt.conjugate())));
            if weg > 0.002 || um > 0.002 {
                let d = 0.35 + (1.4 * weg / v[0]).max(1.4 * um / v[1]);
                p.push(Punkt { zeit: l.zeit + d, ..q });
            }
        };
        let oben = Punkt { ort: auf_ihm.ort + hoch, kippt: Quat::IDENTITY, ..auf_ihm };
        let y = anfang.ort.y.max(oben.ort.y);
        weiter(&mut p, Punkt { ort: Vec3::new(anfang.ort.x, y, anfang.ort.z), ..anfang }, LEER);
        if aussen {
            let q = leer.inverse_transform_point(oben.ort);
            let w = leer.transform_point(Vec3::new(0.0, q.y, q.z.max(DREHWEIT)));
            let w = Vec3::new(w.x, y, w.z);
            weiter(&mut p, Punkt { ort: w, ..anfang }, LEER);
            weiter(&mut p, Punkt { ort: w, ..oben }, LEER);
        }
        weiter(&mut p, Punkt { ort: Vec3::new(oben.ort.x, y, oben.ort.z), ..oben }, LEER);
        weiter(&mut p, oben, LEER);
        let t0 = p[p.len() - 1].zeit;
        weiter(&mut p, auf_ihm, [0.5 * LEER[0], LEER[1]]);
        let t1 = p[p.len() - 1].zeit;
        p.push(Punkt { zeit: t1 + RIEGELN, ..auf_ihm });
        let t2 = t1 + RIEGELN;
        p.push(Punkt { zeit: t2 + LASTEN, ..leicht });
        let t3 = t2 + LASTEN;
        let oben = Punkt { ort: leicht.ort + hoch, kippt: Quat::IDENTITY, ..leicht };
        weiter(&mut p, oben, [0.6 * VOLL[0], VOLL[1]]);
        let y = oben.ort.y.max(schluss.ort.y);
        weiter(&mut p, Punkt { ort: Vec3::new(oben.ort.x, y, oben.ort.z), ..oben }, VOLL);
        if (schluss.um - oben.um).abs() > 0.09 {
            // (turned well before the vehicle, where nothing of it is near)
            let q = leer.inverse_transform_point(oben.ort);
            let zd = q.z.max(DREHWEIT);
            let w = leer.transform_point(Vec3::new(0.0, q.y, zd));
            let w = Vec3::new(w.x, y, w.z);
            weiter(&mut p, Punkt { ort: w, ..oben }, VOLL);
            weiter(&mut p, Punkt { ort: w, um: schluss.um, ..oben }, VOLL);
        }
        weiter(&mut p, Punkt { ort: Vec3::new(schluss.ort.x, y, schluss.ort.z), kippt: Quat::IDENTITY, ..schluss }, VOLL);
        weiter(&mut p, schluss, VOLL);
        let t4 = p[p.len() - 1].zeit.max(t3 + 0.1);
        if p[p.len() - 1].zeit < t4 {
            p.push(Punkt { zeit: t4, ..schluss });
        }
        let s = Strecke { leer, gier: gi, punkte: p, zeit: [t0, t1, t2, t3, t4], was, ueber, ruhe, fuesse, worauf, unten };
        // ---- the boom has to follow all of it, the load never comes too near
        let ecken = |l: &Iso| [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].iter().map(|(x, z)| l.transform_point(Vec3::new(x * BREIT, -ueber, z * LANG))).filter(|q| q.y < 3.6).map(|q| q.z).fold(f64::INFINITY, f64::min);
        for i in 0..=80 {
            let t = t4 * i as f64 / 80.0;
            let (l, d) = s.griff(b, t);
            let s = g.stellung(&l, d);
            if !g.geht(&s) {
                return Err(nein(REICHT));
            }
            if g.arm_liegt_auf(&l, &s, t > t2) {
                return Err(nein(AUF_IHM));
            }
            if t > t2 && ecken(&l) < g.vorn {
                return Err(nein(NAH));
            }
        }
        Ok(s)
    }

    /// what stands before it that it could take: the nearest to where its frame is
    fn vor_dem_heber(&self, sim: &Simulation, k: usize) -> Option<usize> {
        let l = self.panzer[k].lage(sim);
        let g = self.panzer[k].bau.greifer.as_ref()?;
        let h = self.heber(k).map_or(Griff::leer(g), |h| h.griff);
        let mut best: Option<(f64, usize)> = None;
        for (n, a) in self.aufsaetze.alle.iter().enumerate() {
            if !matches!(a.halt, Halt::Steht { .. } | Halt::Fahrzeug { .. }) || self.aufsaetze.drauf(n).is_some() {
                continue;
            }
            let q = l.inverse_transform_point(a.lage.pos);
            if q.z < 2.5 || q.z > 20.0 || q.x.abs() > 1.6 + 0.25 * q.z || q.y.abs() > 6.0 {
                continue;
            }
            // (the one below its frame first, then the nearest ahead; of a stack the upper one)
            let w = (q.z - h.weit).abs() + 1.5 * q.x.abs() - 0.1 * q.y;
            if best.is_none_or(|b| w < b.0) {
                best = Some((w, n));
            }
        }
        best.map(|b| b.1)
    }

    /// the way to one that stands there
    fn heber_greift(&self, sim: &Simulation, k: usize, n: usize) -> Result<Strecke, Fehlt> {
        let nein = |grund| Err(Fehlt { grund: Some(grund), ..Fehlt::default() });
        let (p, a) = (&self.panzer[k], &self.aufsaetze.alle[n]);
        let (Some(g), Some(h)) = (&p.bau.greifer, self.heber(k)) else { return Err(Fehlt::default()) };
        let was = self.als_was(sim, n);
        let worauf = match a.halt {
            Halt::Steht { auf: None } => Worauf::Boden,
            Halt::Steht { auf: Some(m) } => Worauf::Stapel(m),
            Halt::Fahrzeug { k } => Worauf::Wagen(k),
            _ => return nein(crate::container::ETWAS),
        };
        let l = p.lage(sim);
        let hoch = a.lage.pos.y - l.pos.y;
        let mut z = Griff::fahrt(g, h.griff.dreh);
        // (what it stood on is still there: it stays up until that is out of the way)
        let q = l.inverse_transform_point(a.lage.pos);
        z.hoch = g.fahrt[0] - crate::container::SORTEN[crate::container::CONTAINER].hoch + g.ueber(was.sorte);
        if worauf != Worauf::Boden && q.z - z.weit < 2.0 * BREIT + 1.3 {
            z.hoch = z.hoch.max(hoch + g.ueber(was.sorte) + FREI);
        }
        z.dreh = if gier(l.rot.conjugate().mul(a.lage.rot)) < 0.0 { -RECHTS } else { RECHTS };
        let s = self.strecke(sim, k, was, (a.lage, a.fuesse), worauf, l, h.griff, z, None)?;
        if self.aufsaetze.haken.iter().any(|x| (x.n == n || matches!(worauf, Worauf::Wagen(w) if w == x.k)) && !x.fertig) {
            return nein(HAKEN);
        }
        if was.masse > g.traegt {
            return nein(SCHWER);
        }
        if self.aufsaetze.drauf(n).is_some() {
            return nein(DRAUF);
        }
        if self.aufsaetze.jemand_drin(sim, n) {
            return nein(DRIN);
        }
        if was.dazu + crate::container::SORTEN[was.sorte].hoch > g.ueber(was.sorte) - 0.05 && !crate::container::SORTEN[was.sorte].tueren {
            return nein("Die Ladung ist zu hoch für den Rahmen.");
        }
        if let Worauf::Wagen(w) = worauf {
            if self.panzer[w].fahrt.abs() > 0.1 || self.panzer[w].tempo(sim).abs() > 0.1 {
                return nein("Der Wagen fährt noch.");
            }
        }
        Ok(s)
    }

    /// where what it carries would go down now: onto a lorry, onto another one, or onto the ground right under it
    pub fn heber_stelle(&self, sim: &Simulation, k: usize, n: usize) -> (Stelle, Worauf) {
        let a = &self.aufsaetze.alle[n];
        let was = self.als_was(sim, n);
        let ohne = self.heber_eigene(sim, k, n, None);
        let l = self.panzer[k].lage(sim);
        // ---- a seat that is meant
        if !self.heber(k).is_some_and(|h| h.boden) {
            let mut best: Option<(f64, Stelle, Worauf)> = None;
            let mut schau = |sitz: Iso, worauf: Worauf, ohne: &[BodyId]| {
                let d = a.lage.pos - sitz.pos;
                let weit = sqrt(d.x * d.x + d.z * d.z);
                let um = gier(sitz.rot.conjugate().mul(a.lage.rot)).abs();
                // (either way round: the frame turns it as the lorry needs it)
                let schraeg = um.min(PI - um);
                let q = l.inverse_transform_point(sitz.pos);
                if weit > SITZ[0] || schraeg > SITZ[1] || q.x.abs() > 1.2 || best.as_ref().is_some_and(|b| b.0 <= weit) {
                    return;
                }
                let grund = self.aufsaetze.im_weg(sim, was.sorte, was.dazu, &sitz.mul(&Iso::at(Vec3::new(0.0, 0.05, 0.0))), 0.0, ohne);
                best = Some((weit, Stelle { lage: sitz, fuesse: [0.0; 4], grund }, worauf));
            };
            for w in 0..self.panzer.len() {
                let p = &self.panzer[w];
                if w == k || p.bau.auflage.is_none() || p.zerstoert() || self.aufsaetze.auf_fahrzeug(w).is_some() || self.haken_arbeitet(w) || p.tempo(sim).abs() > 0.1 {
                    continue;
                }
                if (p.lage(sim).pos - l.pos).length() > 24.0 {
                    continue;
                }
                if let Some((sitz, _, _)) = self.sitz_wagen(sim, w, was.masse) {
                    let mut ohne = ohne.clone();
                    ohne.push(p.koerper);
                    schau(sitz, Worauf::Wagen(w), &ohne);
                }
            }
            for m in 0..self.aufsaetze.alle.len() {
                let u = &self.aufsaetze.alle[m];
                // (two high, no more)
                if m == n || !u.art().traegt || u.halt != (Halt::Steht { auf: None }) || self.aufsaetze.drauf(m).is_some() || !crate::container::SORTEN[was.sorte].tueren || schief(u.lage.rot) > 0.03 {
                    continue;
                }
                if (u.lage.pos - l.pos).length() > 24.0 {
                    continue;
                }
                let mut ohne = ohne.clone();
                ohne.extend_from_slice(self.aufsaetze.koerper(m));
                schau(self.aufsaetze.obenauf(m, a.lage.rot), Worauf::Stapel(m), &ohne);
            }
            if let Some((_, s, w)) = best {
                return (s, w);
            }
        }
        // ---- the ground
        let unten = self.boden_unter(sim, &a.lage);
        (self.aufsaetze.stelle(sim, was.sorte, Vec3::new(a.lage.pos.x, unten, a.lage.pos.z), gier(a.lage.rot), &ohne), Worauf::Boden)
    }

    fn boden_unter(&self, sim: &Simulation, l: &Iso) -> f64 {
        self.aufsaetze.boden(sim, l.pos + Vec3::new(0.0, 0.5, 0.0), 12.0).unwrap_or(l.pos.y)
    }

    fn heber_setzt(&self, sim: &Simulation, k: usize, n: usize) -> Result<Strecke, Fehlt> {
        let nein = |grund| Err(Fehlt { grund: Some(grund), ..Fehlt::default() });
        let (p, a) = (&self.panzer[k], &self.aufsaetze.alle[n]);
        let (Some(g), Some(h)) = (&p.bau.greifer, self.heber(k)) else { return Err(Fehlt::default()) };
        let was = self.als_was(sim, n);
        let (s, worauf) = self.heber_stelle(sim, k, n);
        if let Some(grund) = s.grund {
            return nein(grund);
        }
        // (its frame before the weight came onto it)
        let jetzt = p.lage(sim);
        let z = jetzt.inverse_transform_point(a.lage.pos).z;
        let leer = jetzt.mul(&gefedert(federn(&p.bau, was.masse, z)).inv_mul(&Iso::IDENTITY));
        // (afterwards the bare frame hangs where it drives with it, or higher while something is there)
        let q = leer.inverse_transform_point(s.lage.pos);
        let mut b = Griff::fahrt(g, h.griff.dreh);
        if q.z - b.weit < 2.0 * BREIT + 1.3 {
            b.hoch = b.hoch.max(q.y + g.ueber(was.sorte) + FREI);
        }
        self.strecke(sim, k, was, (s.lage, s.fuesse), worauf, leer, b, h.griff, Some(a.lage))
    }

    /// what never is in the way of what it carries
    fn heber_eigene(&self, sim: &Simulation, k: usize, n: usize, unten: Option<Worauf>) -> Vec<BodyId> {
        let a = &self.aufsaetze.alle[n];
        let mut v = self.ladung.koerper_auf(sim, n, &a.lage, a.art());
        v.push(self.panzer[k].koerper);
        v.extend_from_slice(self.aufsaetze.koerper(n));
        match unten {
            Some(Worauf::Wagen(w)) => v.push(self.panzer[w].koerper),
            Some(Worauf::Stapel(m)) => v.extend_from_slice(self.aufsaetze.koerper(m)),
            _ => {}
        }
        v
    }

    /// the driver's key: take, put down, stop, go on; false: this is no such vehicle
    pub(crate) fn heber_taste(&mut self, sim: &mut Simulation, k: usize) -> bool {
        if self.panzer[k].bau.greifer.is_none() {
            return false;
        }
        let Some(i) = self.heber_nr(k) else { return true };
        if let Some(a) = &mut self.aufsaetze.heber[i].lauf {
            a.haelt = !a.haelt;
            self.ansage = Some(if a.haelt { "Angehalten." } else { "Weiter." });
            return true;
        }
        if self.panzer[k].fahrt.abs() > 0.15 || self.panzer[k].tempo(sim).abs() > 0.15 {
            self.ansage = Some(TRITT);
            return true;
        }
        if let Some(n) = self.am_rahmen(k) {
            match self.heber_setzt(sim, k, n) {
                Ok(s) => {
                    self.rahmen_los(sim, i, n);
                    if !self.aufsaetze.alle[n].verzurrt {
                        self.ladung.vom_aufsatz(sim, n);
                    }
                    let t = s.ende();
                    let h = &mut self.aufsaetze.heber[i];
                    (h.lauf, h.hand) = (Some(Lauf { n, strecke: s, t, auf: -1.0, haelt: false, tempo: 0.0, grund: None }), false);
                    self.ansage = Some("Der Heber setzt ab …");
                }
                Err(f) => self.ansage = Some(f.grund.unwrap_or(REICHT)),
            }
            return true;
        }
        let Some(n) = self.vor_dem_heber(sim, k) else {
            self.ansage = Some("Vor dem Heber steht nichts, was er greifen kann.");
            return true;
        };
        match self.heber_greift(sim, k, n) {
            Ok(s) => {
                self.aufsaetze.alle[n].offen = false;
                let h = &mut self.aufsaetze.heber[i];
                (h.lauf, h.hand) = (Some(Lauf { n, strecke: s, t: 0.0, auf: 1.0, haelt: false, tempo: 0.0, grund: None }), false);
                self.ansage = Some(if self.lose(sim, n) { "Achtung: Die Paletten sind nicht verzurrt. B kehrt um." } else { "Der Heber greift …" });
            }
            Err(f) => self.ansage = Some(f.grund.unwrap_or(REICHT)),
        }
        true
    }

    /// from the way to a body of its own, fixed to the vehicle
    fn rahmen_haengt(&mut self, sim: &mut Simulation, i: usize, n: usize) {
        let k = self.aufsaetze.heber[i].k;
        let l = self.aufsaetze.alle[n].lage;
        let rel = self.panzer[k].lage(sim).inv_mul(&l);
        let dazu = if self.aufsaetze.alle[n].verzurrt { self.als_was(sim, n).masse - self.aufsaetze.alle[n].masse() } else { 0.0 };
        self.aufsaetze.fallen(sim, n, Vec3::ZERO, Vec3::ZERO, dazu);
        self.aufsaetze.alle[n].halt = Halt::Rahmen { k, rel };
        self.heber_fest(sim, i, n, &rel);
    }

    /// the joint between them, for the load at this place of the vehicle's frame
    fn heber_fest(&mut self, sim: &mut Simulation, i: usize, n: usize, rel: &Iso) {
        let k = self.aufsaetze.heber[i].k;
        if let Some(j) = self.aufsaetze.heber[i].fest.take() {
            sim.remove_joint(j);
        }
        let Some(koerper) = self.aufsaetze.alle[n].koerper_eins() else { return };
        let p = &self.panzer[k];
        let mitte = self.aufsaetze.alle[n].koerper_mitte();
        let wo = Iso::at(-p.bau.mitte).mul(rel).mul(&mitte);
        self.aufsaetze.heber[i].fest = sim.add_joint_local(Joint { a: p.koerper, b: koerper, frame_a: wo, frame_b: Iso::IDENTITY, kind: JointKind::Fixed, collide_connected: false, user: 0 }).ok();
    }

    fn rahmen_los(&mut self, sim: &mut Simulation, i: usize, n: usize) {
        let k = self.aufsaetze.heber[i].k;
        if let Some(j) = self.aufsaetze.heber[i].fest.take() {
            sim.remove_joint(j);
        }
        // (its one body goes, its walls come)
        self.aufsaetze.alle[n].halt = Halt::Frei;
        self.aufsaetze.nehmen(sim, n, Halt::Haken { k });
    }

    /// whether something is in the way of the next bit
    fn heber_frei(&self, sim: &Simulation, k: usize, a: &Lauf, t: f64) -> Option<&'static str> {
        let s = &a.strecke;
        let (g, b) = (self.panzer[k].bau.greifer.as_ref()?, &self.panzer[k].bau);
        if let Worauf::Wagen(w) = s.worauf {
            if self.panzer[w].zerstoert() && a.auf < 0.0 {
                return Some("Der Wagen darunter ist zerstört.");
            }
        }
        if t <= s.hebt() {
            // ---- the bare frame: nobody under it, nothing before it
            let l = s.wagen(b, t).mul(&s.griff(b, t).0);
            return self.rahmen_frei(sim, g, k, &l, Some(a.n), false);
        }
        let (l, _) = s.aufsatz(t);
        let nah = t < s.zeit[3] + 1.0;
        let ohne = self.heber_eigene(sim, k, a.n, nah.then_some(s.worauf));
        if let Some(g) = self.aufsaetze.im_weg(sim, s.was.sorte, s.was.dazu, &l, 0.02, &ohne) {
            return Some(g);
        }
        // ---- where it comes down nobody stands under it
        if a.auf < 0.0 {
            let ohne = self.heber_eigene(sim, k, a.n, Some(s.worauf));
            let unten = self.aufsaetze.im_weg(sim, s.was.sorte, s.was.dazu, &s.ruhe.mul(&Iso::at(Vec3::new(0.0, 0.03, 0.0))), 0.08, &ohne);
            return unten.filter(|g| *g != crate::container::ETWAS);
        }
        None
    }

    fn rahmen_frei(&self, sim: &Simulation, _g: &Greifbau, k: usize, l: &Iso, n: Option<usize>, faehrt: bool) -> Option<&'static str> {
        let h = Vec3::new(BREIT - 0.05, 0.20, LANG - 0.05);
        let o = l.mul(&Iso::at(Vec3::new(0.0, 0.24, 0.0)));
        // (as it drives trees are no hindrance: they fall, `rahmen_umriss`)
        let baum = |b: BodyId| faehrt && sim.world().body(b).is_some_and(|b| crate::munster::ist_stamm(&b.shape));
        let frage = |maske: u32| {
            let mut v = Vec::new();
            sim.world().overlap(&Shape::cuboid(h), &o, &Filter::mask(maske), &mut v);
            v.iter().any(|b| *b != self.panzer[k].koerper && n.is_none_or(|n| !self.aufsaetze.koerper(n).contains(b)) && !baum(*b))
        };
        let figur = self.aufsaetze.figur.is_some_and(|f| {
            let q = l.inverse_transform_point(f + Vec3::new(0.0, 1.7, 0.0));
            q.x.abs() < BREIT + 0.4 && q.z.abs() < LANG + 0.4 && q.y > -0.35 && q.y < 2.2
        });
        if figur || frage(EBENE_LEUTE) {
            return Some(crate::container::JEMAND);
        }
        if frage(EBENE_AUTO | EBENE_PANZER) {
            return Some(crate::container::FAHRZEUG);
        }
        frage(EBENE_WELT | EBENE_TUER | EBENE_LADUNG).then_some(crate::container::ETWAS)
    }

    /// before the physics' step
    pub(crate) fn heber_tick(&mut self, sim: &mut Simulation, befehl: Option<&Befehl>) {
        // ---- every one of them has its state
        for k in 0..self.panzer.len() {
            if let Some(g) = self.panzer[k].bau.greifer.as_ref().filter(|_| self.heber_nr(k).is_none()) {
                let griff = if self.vor_dem_heber(sim, k).is_some() { Griff::fahrt(g, 1.0) } else { Griff::leer(g) };
                self.aufsaetze.heber.push(Heber { k, griff, hand: false, hebel: 0, boden: false, lauf: None, fest: None, tempo: [0.0; 2], schloss: [0.0; 3], steht: None });
            }
        }
        for i in 0..self.aufsaetze.heber.len() {
            let k = self.aufsaetze.heber[i].k;
            self.panzer[k].grenze = 1.0;
            let bemannt = befehl.filter(|_| k == self.mein);
            if self.panzer[k].zerstoert() || self.panzer[k].fracht.is_some() {
                self.heber_laesst_los(sim, i);
                continue;
            }
            if let Some(b) = bemannt {
                self.heber_hebel(sim, i, b);
            }
            if self.aufsaetze.heber[i].lauf.is_some() {
                self.heber_laeuft(sim, i, bemannt.is_some());
            } else {
                self.heber_von_hand(sim, i, bemannt);
                if self.am_rahmen(k).is_some() {
                    self.panzer[k].grenze = LANGSAM;
                } else if bemannt.is_some() && self.rahmen_stoesst_an(sim, i) {
                    self.panzer[k].grenze = 0.0;
                }
            }
            // ---- the joints
            let h = &self.aufsaetze.heber[i];
            let bau = self.panzer[k].bau.clone();
            let Some(g) = &bau.greifer else { continue };
            let (stellung, schloss) = match &h.lauf {
                Some(a) => {
                    let (l, d) = a.strecke.griff(&bau, a.t);
                    (g.stellung(&l, d), a.strecke.schloss(a.t))
                }
                None => (g.stellung(&h.griff.iso(), h.griff.dreh), h.schloss),
            };
            let w = &mut self.panzer[k].gelenke;
            g.setzen(w, &stellung);
            for (x, s) in [g.riegel, g.arm, g.klemme].into_iter().zip(schloss) {
                w[x] = bau.gelenke[x].von + (bau.gelenke[x].bis - bau.gelenke[x].von) * s;
            }
            for (x, j) in bau.gelenke.iter().enumerate() {
                if let Some(v) = j.wie {
                    w[x] = w[v];
                }
            }
            crate::zylinder::stellen(&bau, w);
        }
    }

    /// the bare frame would run into something as it drives on: it stops before that
    fn rahmen_stoesst_an(&mut self, sim: &Simulation, i: usize) -> bool {
        let h = &self.aufsaetze.heber[i];
        let p = &self.panzer[h.k];
        let (Some(g), v) = (&p.bau.greifer, p.tempo(sim)) else { return false };
        if v < 0.02 && p.fahrt < 0.02 {
            return false;
        }
        let voraus = 0.25 + 0.25 * v.max(0.0) + v * v / 8.0;
        let l = p.lage(sim).mul(&Iso::at(Vec3::new(0.0, 0.0, voraus))).mul(&h.griff.iso());
        let grund = self.rahmen_frei(sim, g, h.k, &l, None, true);
        if grund.is_some() && self.uhr.is_multiple_of(40) {
            self.ansage = Some(STOESST);
        }
        grund.is_some()
    }

    /// what the frame, or the load on it, pushes down as it drives (Karte::unter): its middle on the ground, the way of its long side, half its width
    /// and length
    pub fn rahmen_umriss(&self, sim: &Simulation, k: usize) -> Option<(Vec3, [f64; 2], [f64; 2])> {
        let h = self.heber(k).filter(|h| h.lauf.is_none())?;
        let p = self.panzer[k].lage(sim);
        let l = p.mul(&h.griff.iso());
        let r = l.rot.rotate(Vec3::Z);
        Some((Vec3::new(l.pos.x, p.pos.y, l.pos.z), [r.x, r.z], [BREIT + 0.15, LANG + 0.25]))
    }

    /// (it is a wreck, or on a plane) what it had falls
    fn heber_laesst_los(&mut self, sim: &mut Simulation, i: usize) {
        let k = self.aufsaetze.heber[i].k;
        let lauf = self.aufsaetze.heber[i].lauf.take();
        if let Some(j) = self.aufsaetze.heber[i].fest.take() {
            sim.remove_joint(j);
        }
        if let Some(n) = self.am_rahmen(k).or(lauf.filter(|a| a.t > a.strecke.hebt()).map(|a| a.n)) {
            if matches!(self.aufsaetze.alle[n].halt, Halt::Rahmen { .. } | Halt::Haken { .. }) {
                self.ladung.vom_aufsatz(sim, n);
                self.aufsaetze.fallen(sim, n, Vec3::ZERO, Vec3::ZERO, 0.0);
            }
        }
    }

    /// the driver's keys but V
    fn heber_hebel(&mut self, sim: &mut Simulation, i: usize, b: &Befehl) {
        let k = self.aufsaetze.heber[i].k;
        let traegt = self.am_rahmen(k).is_some();
        let h = &mut self.aufsaetze.heber[i];
        if let Some(a) = &mut h.lauf {
            if b.arbeit {
                (a.auf, a.haelt) = (-a.auf, false);
                self.ansage = Some("Umgekehrt.");
            } else if (b.vor.abs() > 0.5 || b.seite.abs() > 0.5) && self.uhr.is_multiple_of(20) {
                self.ansage = Some(ARBEITET);
            }
            return;
        }
        if b.arbeit {
            if !h.hand && self.panzer[k].tempo(sim).abs() > 0.15 {
                self.ansage = Some(TRITT);
                return;
            }
            h.hand = !h.hand;
            self.ansage = Some(if h.hand { "Rahmen von Hand." } else { "Fahren." });
        }
        match b.waffe {
            Some(w) if h.hand && w < 2 => h.hebel = w,
            Some(w) if !h.hand && traegt && w < 2 => {
                h.boden = w == 0;
                self.ansage = Some(if h.boden { "Absetzen auf den Boden." } else { "Absetzen auf Wagen oder Stapel." });
            }
            _ => {}
        }
    }

    /// on its way
    fn heber_laeuft(&mut self, sim: &mut Simulation, i: usize, bemannt: bool) {
        let k = self.aufsaetze.heber[i].k;
        let Some(mut a) = self.aufsaetze.heber[i].lauf.clone() else { return };
        let n = a.n;
        let bau = self.panzer[k].bau.clone();
        let soll = if a.haelt || !bemannt { 0.0 } else { a.auf };
        let mut tempo = hin(a.tempo, soll, DT / SANFT);
        let (ende, hebt) = (a.strecke.ende(), a.strecke.hebt());
        let mut t = clamp(a.t + tempo * DT, 0.0, ende);
        a.grund = None;
        if tempo != 0.0 {
            let voraus = clamp(a.t + tempo * DT + 0.12 * tempo.signum(), 0.0, ende);
            let mut frei = self.heber_frei(sim, k, &Lauf { auf: tempo.signum(), ..a.clone() }, voraus);
            if frei.is_none() && a.t <= hebt && t > hebt && !self.aufsaetze.alle[n].zu() {
                frei = Some(OFFEN);
            }
            if frei.is_some() {
                (a.grund, tempo, t) = (frei, 0.0, a.t);
            }
        } else if !a.haelt && bemannt {
            a.grund = self.heber_frei(sim, k, &a, clamp(a.t + 0.12 * a.auf, 0.0, ende));
        }
        self.pumpt(k, tempo != 0.0);
        let schlaegt = |x: f64| (a.t - x) * (t - x) < 0.0;
        if [a.strecke.zeit[1], a.strecke.zeit[2], hebt].into_iter().any(schlaegt) {
            self.klackt(k, self.aufsaetze.alle[n].lage.pos + Vec3::Y * 1.5);
        }
        // ---- off what it stands on, onto it
        if a.t <= hebt && t > hebt {
            let (l, s) = (self.aufsaetze.alle[n].lage, self.aufsaetze.alle[n].art());
            if self.aufsaetze.alle[n].verzurrt {
                self.ladung.auf_den_aufsatz(sim, n, &l, s);
            } else {
                self.ladung.vom_aufsatz(sim, n);
                self.ladung.wecken(sim, &l, s);
            }
            self.aufsaetze.nehmen(sim, n, Halt::Haken { k });
            if let Worauf::Wagen(w) = a.strecke.worauf {
                self.aufsaetze.haken.retain(|x| x.k != w);
                self.last_setzen(sim, w);
            }
        } else if a.t > hebt && t <= hebt {
            match a.strecke.worauf {
                Worauf::Wagen(w) => {
                    self.aufsaetze.alle[n].lage = a.strecke.ruhe;
                    let (l, s) = (a.strecke.ruhe, self.aufsaetze.alle[n].art());
                    self.ladung.auf_den_aufsatz(sim, n, &l, s);
                    self.aufsaetze.verriegeln(sim, n, Halt::Fahrzeug { k: w });
                    self.last_setzen(sim, w);
                    self.ansage = Some("Auf dem Wagen verriegelt.");
                }
                w => {
                    let auf = if let Worauf::Stapel(m) = w { Some(m) } else { None };
                    self.aufsaetze.absetzen(sim, n, a.strecke.ruhe, a.strecke.fuesse, auf);
                    self.ansage = Some(if auf.is_some() { "Gestapelt." } else { "Abgesetzt." });
                }
            }
        }
        (a.t, a.tempo) = (t, tempo);
        if t > hebt {
            let (l, f) = a.strecke.aufsatz(t);
            self.aufsaetze.bewegen(sim, n, l, f, DT);
        }
        self.panzer[k].belegt = true;
        if let Worauf::Wagen(w) = a.strecke.worauf {
            self.panzer[w].belegt = true;
        }
        if t >= ende && a.auf > 0.0 {
            // ---- carried from now on
            let (l, d) = a.strecke.griff(&bau, ende);
            let h = &mut self.aufsaetze.heber[i];
            h.griff = Griff { hoch: l.pos.y, weit: l.pos.z, dreh: d };
            h.schloss = a.strecke.schloss(ende);
            h.lauf = None;
            sim.set_iso(self.panzer[k].koerper, a.strecke.wagen(&bau, ende).mul(&Iso::at(bau.mitte)));
            sim.set_velocity(self.panzer[k].koerper, Vec3::ZERO, Vec3::ZERO);
            let (l, s) = (self.aufsaetze.alle[n].lage, self.aufsaetze.alle[n].art());
            if self.aufsaetze.alle[n].verzurrt {
                self.ladung.auf_den_aufsatz(sim, n, &l, s);
            }
            self.rahmen_haengt(sim, i, n);
            self.panzer[k].belegt = false;
            self.ansage = Some("Aufgenommen.");
        } else if t <= 0.0 && a.auf < 0.0 {
            let (l, d) = a.strecke.griff(&bau, 0.0);
            let h = &mut self.aufsaetze.heber[i];
            h.griff = Griff { hoch: l.pos.y, weit: l.pos.z, dreh: d };
            h.schloss = [0.0; 3];
            h.lauf = None;
            self.panzer[k].belegt = false;
        } else {
            self.aufsaetze.heber[i].lauf = Some(a);
        }
    }

    /// the frame by the driver's levers; on its own back to where it is carried once there is room
    fn heber_von_hand(&mut self, sim: &mut Simulation, i: usize, befehl: Option<&Befehl>) {
        let k = self.aufsaetze.heber[i].k;
        let bau = self.panzer[k].bau.clone();
        let Some(g) = &bau.greifer else { return };
        let n = self.am_rahmen(k);
        let h = self.aufsaetze.heber[i].clone();
        let sorte = n.map_or(crate::container::CONTAINER, |n| self.aufsaetze.alle[n].sorte);
        let faehrt = self.panzer[k].tempo(sim).abs() > 0.4;
        let (mut will, mut selbst) = ([0.0; 3], false);
        if let Some(b) = befehl {
            if h.hand {
                self.panzer[k].belegt = true;
                will[usize::from(h.hebel == 1)] = clamp(b.vor, -1.0, 1.0);
                will[2] = -clamp(b.seite, -1.0, 1.0);
            } else if faehrt {
                // (down, in, across: as it is carried)
                let davor = if n.is_none() { self.vor_dem_heber(sim, k) } else { None };
                let mut z = if n.is_some() || davor.is_some() { Griff::fahrt(g, h.griff.dreh) } else { Griff::leer(g) };
                z.hoch = g.fahrt[0] - crate::container::SORTEN[crate::container::CONTAINER].hoch + g.ueber(sorte);
                if n.is_none() {
                    // (bare it rises by itself over what stands ahead that it could take)
                    let l = self.panzer[k].lage(sim);
                    let oben = davor.map(|m| &self.aufsaetze.alle[m]).map_or(0.0, |a| l.inverse_transform_point(a.lage.pos).y + g.ueber(a.sorte));
                    z.hoch = g.fahrt[0].max(oben + UEBER);
                }
                let nah = |x: f64| if x.abs() < 0.01 { 0.0 } else { clamp(3.0 * x, -1.0, 1.0) };
                will = [nah(z.hoch - h.griff.hoch), nah(z.weit - h.griff.weit), nah(z.dreh - h.griff.dreh)];
                selbst = true;
                // (turned first, then in, then down)
                if will[2] != 0.0 {
                    will[1] = nah(DREHWEIT - h.griff.weit).max(0.0);
                }
                if will[1] != 0.0 || will[2] != 0.0 {
                    will[0] = will[0].max(0.0);
                }
            }
        }
        let s = [hin(h.tempo[0], will[0], DT / SANFT), hin(h.tempo[1], will[1], DT / SANFT)];
        // (the turn has its own run-up in the third)
        let um = will[2] * HAND[1] * DT;
        self.aufsaetze.heber[i].tempo = s;
        self.pumpt(k, s != [0.0; 2] || um != 0.0);
        if s == [0.0; 2] && um == 0.0 {
            return;
        }
        let neu = Griff { hoch: h.griff.hoch + s[0] * HAND[0] * DT, weit: h.griff.weit + s[1] * HAND[0] * DT, dreh: h.griff.dreh + um };
        let grund = self.griff_frei(sim, k, g, n, &h.griff, &neu, selbst);
        if let Some(grund) = grund {
            self.aufsaetze.heber[i].tempo = [0.0; 2];
            if !selbst && self.uhr.is_multiple_of(30) {
                self.ansage = Some(grund);
            }
            return;
        }
        self.aufsaetze.heber[i].griff = neu;
        if let Some(n) = n {
            if let Halt::Rahmen { rel, .. } = self.aufsaetze.alle[n].halt {
                let rel = neu.iso().mul(&h.griff.iso().inv_mul(&rel));
                self.aufsaetze.alle[n].halt = Halt::Rahmen { k, rel };
                self.heber_fest(sim, i, n, &rel);
            }
        }
    }

    /// whether the frame can go there with what it carries
    #[allow(clippy::too_many_arguments)]
    fn griff_frei(&self, sim: &Simulation, k: usize, g: &Greifbau, n: Option<usize>, alt: &Griff, neu: &Griff, selbst: bool) -> Option<&'static str> {
        let s = g.stellung(&neu.iso(), neu.dreh);
        if !g.geht(&s) {
            return Some(REICHT);
        }
        if g.arm_liegt_auf(&neu.iso(), &s, n.is_some()) {
            return Some(AUF_IHM);
        }
        let l = self.panzer[k].lage(sim);
        // (a little ahead in the way it goes)
        let voraus = |x: f64, a: f64, weit: f64| x + if x > a { weit } else if x < a { -weit } else { 0.0 };
        let luft = if selbst { 0.45 } else { 0.05 };
        let v = Griff { hoch: voraus(neu.hoch, alt.hoch, luft), weit: voraus(neu.weit, alt.weit, luft), dreh: voraus(neu.dreh, alt.dreh, 0.02) };
        let Some(n) = n else { return self.rahmen_frei(sim, g, k, &l.mul(&v.iso()), None, false) };
        let was = self.als_was(sim, n);
        let last = v.iso().mul(&Iso::at(Vec3::new(0.0, -g.ueber(was.sorte), 0.0)));
        let vorn = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].iter().map(|(x, z)| last.transform_point(Vec3::new(x * BREIT, 0.0, z * LANG))).map(|q| q.z).fold(f64::INFINITY, f64::min);
        if last.pos.y < 3.4 && vorn < g.vorn {
            return Some(NAH);
        }
        self.aufsaetze.im_weg(sim, was.sorte, was.dazu, &l.mul(&last), 0.03, &self.heber_eigene(sim, k, n, None))
    }

    /// after the physics' step: who is at work stands where it stood; what is carried is where its body is
    pub(crate) fn heber_folgen(&mut self, sim: &mut Simulation) {
        for h in &self.aufsaetze.heber {
            let Some(a) = &h.lauf else { continue };
            let p = &self.panzer[h.k];
            sim.set_iso(p.koerper, a.strecke.wagen(&p.bau, a.t).mul(&Iso::at(p.bau.mitte)));
            sim.set_velocity(p.koerper, Vec3::ZERO, Vec3::ZERO);
            if let (Worauf::Wagen(w), Some(l)) = (a.strecke.worauf, a.strecke.wagen_unten(a.t)) {
                let p = &self.panzer[w];
                if !p.zerstoert() {
                    sim.set_iso(p.koerper, l.mul(&Iso::at(p.bau.mitte)));
                    sim.set_velocity(p.koerper, Vec3::ZERO, Vec3::ZERO);
                }
            }
        }
        for h in &mut self.aufsaetze.heber {
            let p = &self.panzer[h.k];
            if !h.hand || h.lauf.is_some() || p.zerstoert() || p.fracht.is_some() {
                h.steht = None;
                continue;
            }
            // (its springs go on working: only where it stands and where it looks are held)
            let l = p.lage(sim);
            let s = *h.steht.get_or_insert(l);
            let um = drehung(gier(s.rot) - gier(l.rot));
            let neu = Iso::new(Vec3::new(s.pos.x, l.pos.y, s.pos.z), um.mul(l.rot).normalize());
            let (v, w) = sim.velocity(p.koerper).unwrap_or((Vec3::ZERO, Vec3::ZERO));
            sim.set_iso(p.koerper, neu.mul(&Iso::at(p.bau.mitte)));
            sim.set_velocity(p.koerper, Vec3::new(0.0, v.y, 0.0), Vec3::new(w.x, 0.0, w.z));
        }
        for a in &mut self.aufsaetze.alle {
            if matches!(a.halt, Halt::Rahmen { .. }) {
                if let Some(i) = a.koerper_eins().and_then(|k| sim.iso(k)) {
                    a.lage = i.mul(&a.koerper_mitte().inv_mul(&Iso::IDENTITY));
                }
            }
        }
    }

    /// what the player's lifter has to say
    pub fn heberstand(&self, sim: &Simulation) -> Option<Heberstand> {
        let k = self.mein;
        self.panzer.get(k).filter(|p| p.bau.greifer.is_some() && !p.zerstoert())?;
        let h = self.heber(k)?;
        if let Some(a) = &h.lauf {
            let z = &a.strecke.zeit;
            let auf = a.auf > 0.0;
            let was = if a.t < z[1] {
                if auf { "Der Rahmen geht darüber" } else { "Der Rahmen geht zurück" }
            } else if a.t < z[3] {
                if auf { "Er verriegelt" } else { "Er entriegelt" }
            } else if auf {
                "Er hebt"
            } else {
                "Er setzt ab"
            };
            let anteil = a.t / a.strecke.ende();
            return Some(Heberstand::Geht { n: a.n, was, anteil: if auf { anteil } else { 1.0 - anteil }, auf, haelt: a.haelt, grund: a.grund, stelle: a.strecke.ruhe });
        }
        if let Some(n) = self.am_rahmen(k) {
            let (mut stelle, worauf) = self.heber_stelle(sim, k, n);
            if stelle.grund.is_none() {
                if let Err(f) = self.heber_setzt(sim, k, n) {
                    stelle.grund = Some(f.grund.unwrap_or(REICHT));
                }
            }
            return Some(Heberstand::Traegt { n, masse: self.als_was(sim, n).masse, stelle, worauf, lose: self.lose(sim, n) });
        }
        let Some(n) = self.vor_dem_heber(sim, k) else { return Some(Heberstand::Leer) };
        let s = self.heber_greift(sim, k, n);
        let q = self.panzer[k].lage(sim).inverse_transform_point(self.aufsaetze.alle[n].lage.pos);
        let fehlt = s.as_ref().err().copied().unwrap_or_default();
        Some(Heberstand::Vor { n, fehlt: Fehlt { seite: q.x, ..fehlt }, geht: s.is_ok(), lose: self.lose(sim, n), stelle: self.aufsaetze.alle[n].lage })
    }
}

// ---- in a save (aufsatz_speicher.rs)

impl Heber {
    pub(crate) fn schreiben(&self, w: &mut game::save::Writer) {
        use crate::aufsatz_speicher::iso;
        w.u32(self.k as u32);
        for x in [self.griff.hoch, self.griff.weit, self.griff.dreh, self.tempo[0], self.tempo[1]].iter().chain(&self.schloss) {
            w.f64(*x);
        }
        w.bool(self.hand);
        w.u8(self.hebel);
        w.bool(self.boden);
        w.bool(self.lauf.is_some());
        let Some(a) = &self.lauf else { return };
        let s = &a.strecke;
        w.u32(a.n as u32);
        iso(w, &s.leer);
        iso(w, &s.ruhe);
        w.u8(s.was.sorte as u8);
        for x in s.zeit.iter().chain(&s.fuesse).chain(&[s.gier, s.was.masse, s.was.dazu, s.ueber, a.t, a.auf, a.tempo]) {
            w.f64(*x);
        }
        w.bool(a.haelt);
        let (art, k) = match s.worauf {
            Worauf::Boden => (0, 0),
            Worauf::Wagen(k) => (1, k),
            Worauf::Stapel(m) => (2, m),
        };
        w.u8(art);
        w.u32(k as u32);
        w.bool(s.unten.is_some());
        let (l, f) = s.unten.unwrap_or((Iso::IDENTITY, [0.0; 2]));
        iso(w, &l);
        w.f64(f[0]);
        w.f64(f[1]);
        w.u32(s.punkte.len() as u32);
        for p in &s.punkte {
            iso(w, &Iso::new(p.ort, p.kippt));
            w.f64(p.um);
            w.f64(p.zeit);
        }
    }

    pub(crate) fn lesen(r: &mut game::save::Reader<'_>) -> Result<Heber, game::save::SaveError> {
        use crate::aufsatz_speicher::{lies_iso, zahlen};
        let k = r.u32()? as usize;
        let [hoch, weit, dreh, t0, t1, s0, s1, s2] = zahlen(r)?;
        let (hand, hebel, boden) = (r.bool()?, r.u8()?.min(1), r.bool()?);
        let mut h = Heber { k, griff: Griff { hoch, weit, dreh }, hand, hebel, boden, lauf: None, fest: None, tempo: [t0, t1], schloss: [s0, s1, s2], steht: None };
        if !r.bool()? {
            return Ok(h);
        }
        let (n, leer, ruhe, sorte) = (r.u32()? as usize, lies_iso(r)?, lies_iso(r)?, r.u8()? as usize);
        let (zeit, fuesse) = (zahlen::<5>(r)?, zahlen(r)?);
        let [gier, masse, dazu, ueber, t, auf, tempo] = zahlen(r)?;
        let (haelt, art, w) = (r.bool()?, r.u8()?, r.u32()? as usize);
        let (da, l, f) = (r.bool()?, lies_iso(r)?, zahlen::<2>(r)?);
        let mut punkte = Vec::new();
        for _ in 0..r.count(72)? {
            let i = lies_iso(r)?;
            punkte.push(Punkt { ort: i.pos, kippt: i.rot, um: r.finite()?, zeit: r.finite()? });
        }
        let worauf = match art {
            0 => Worauf::Boden,
            1 => Worauf::Wagen(w),
            2 => Worauf::Stapel(w),
            _ => return Err(r.malformed("worauf ein Heber absetzt")),
        };
        let gut = sorte < crate::container::SORTEN.len() && punkte.len() > 1 && punkte.windows(2).all(|p| p[0].zeit < p[1].zeit) && zeit.windows(2).all(|z| z[0] <= z[1]) && zeit[2] < zeit[3] && (0.0..=zeit[4]).contains(&t) && auf.abs() == 1.0;
        if !gut {
            return Err(r.malformed("ein Heber"));
        }
        let strecke = Strecke { leer, gier, punkte, zeit, was: Was { sorte, masse, dazu }, ueber, ruhe, fuesse, worauf, unten: da.then_some((l, f)) };
        h.lauf = Some(Lauf { n, strecke, t, auf, haelt, tempo, grund: None });
        Ok(h)
    }

    /// which load it has to do with, which lorry, which one under it
    pub(crate) fn bezug(&self) -> (Option<usize>, Option<usize>, Option<usize>) {
        match &self.lauf {
            Some(a) => (Some(a.n), if let Worauf::Wagen(w) = a.strecke.worauf { Some(w) } else { None }, if let Worauf::Stapel(m) = a.strecke.worauf { Some(m) } else { None }),
            None => (None, None, None),
        }
    }
}

impl Gefecht {
    /// a lifter out of a save: what it carries hangs on it again
    pub(crate) fn heber_wieder_da(&mut self, sim: &mut Simulation, h: Heber) {
        let k = h.k;
        self.aufsaetze.heber.retain(|x| x.k != k);
        self.aufsaetze.heber.push(h);
        let i = self.aufsaetze.heber.len() - 1;
        for n in 0..self.aufsaetze.alle.len() {
            if let Halt::Rahmen { k: m, rel } = self.aufsaetze.alle[n].halt {
                if m == k {
                    self.heber_fest(sim, i, n, &rel);
                }
            }
        }
    }
}

impl Aufsaetze {
    /// all lifters let go of what they had: those stay (Gefecht::stellen)
    pub(crate) fn heber_hinstellen(&mut self, bleibt: &[bool]) {
        self.heber.retain(|h| bleibt.get(h.k) == Some(&true));
    }
}

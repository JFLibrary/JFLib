// aufsatz_kran -- (Munster) a container or a flat rack on a crane's hook (kran.rs): what the crane has to know of one, and where it comes to rest
//
//   am_haken_moeglich   the load as the crane slings it, or why not
//   an_den_kran         from where it stands to a body that hangs
//   vom_kran            the slings are off: locked onto the vehicle it was let down on, on top of another one, level on its feet on the ground; else
//                       it stays as it lies
//   gefuehrt            over such a seat the men at the guide ropes and the seat's own pins bring it to the place, and carry it there
//
// Every vehicle with a place for one (AUFLAGE: the hook lorry, the low-loader) is a seat, so is every container that carries another.

use physics::math::clamp;
use physics::{BodyId, Iso, MassProps, Simulation, Vec3};

use crate::container::{drehung, gier, schief, Aufsatz, Halt, BREIT, LANG};
use crate::gefecht::Gefecht;

const PI: f64 = core::f64::consts::PI;
/// a seat reaches so far to the sides and up (m), for one turned so far (radians)
const FANG: [f64; 2] = [0.75, 0.90];
const FANG_UM: f64 = 0.35;
/// how fast the guide ropes bring it there (rad/s)
const ZIEHT: f64 = 1.5;
/// how close to its seat it has to be as the slings come off
const SITZT: [f64; 2] = [0.14, 0.06];

/// a place it could be let down on
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sitz {
    Wagen(usize),
    Stapel(usize),
}

/// one as the crane takes it: its body, that body's place, half its size, how heavy, how high the slings go
pub(crate) struct Anschlag {
    pub koerper: BodyId,
    pub halb: Vec3,
    pub masse: f64,
    pub hoch: f64,
    /// the middle of its top in the world
    pub mitte: Vec3,
}

fn halb(a: &Aufsatz) -> Vec3 {
    let s = a.art();
    Vec3::new(BREIT, if s.tueren { 0.5 * s.hoch } else { s.boden }, LANG)
}

impl Gefecht {
    /// number `n` for the hook of crane `i`; Err: why not
    pub(crate) fn am_haken_moeglich(&self, sim: &Simulation, n: usize) -> Option<(Anschlag, Option<&'static str>)> {
        let a = self.aufsaetze.alle.get(n)?;
        // (what a hook or a frame has just now is theirs)
        let auf = match a.halt {
            Halt::Steht { .. } => None,
            Halt::Fahrzeug { k } => Some(k),
            _ => return None,
        };
        let koerper = match auf {
            Some(k) => self.panzer[k].koerper,
            None => *self.aufsaetze.koerper(n).first()?,
        };
        let h = halb(a);
        let was = self.als_was(sim, n);
        let grund = if self.aufsaetze.drauf(n).is_some() {
            Some("Darauf steht noch einer.")
        } else if !a.zu() {
            Some("Die Türen sind noch offen.")
        } else if self.aufsaetze.jemand_drin(sim, n) {
            Some("Da ist noch jemand drin.")
        } else if auf.is_some_and(|k| self.haken_arbeitet(k)) {
            Some("Der Haken des Wagens arbeitet noch.")
        } else if auf.is_some_and(|k| self.panzer[k].fahrt.abs() > 0.1) {
            Some("Das Fahrzeug rollt noch.")
        } else if schief(a.lage.rot) > 0.35 {
            Some("Die Last liegt auf der Seite.")
        } else {
            None
        };
        // (over a rack the slings go up past what stands on it)
        let hoch = if a.art().tueren { 1.7 } else { (was.dazu + 1.3).max(2.4) };
        Some((Anschlag { koerper, halb: h, masse: was.masse, hoch, mitte: a.lage.transform_point(Vec3::new(0.0, 2.0 * h.y, 0.0)) }, grund))
    }

    /// it hangs from now on: one body -> which, how hard it is to turn
    pub(crate) fn an_den_kran(&mut self, sim: &mut Simulation, n: usize) -> Option<(BodyId, f64)> {
        let auf = match self.aufsaetze.alle[n].halt {
            Halt::Fahrzeug { k } => Some(k),
            _ => None,
        };
        let dazu = if self.aufsaetze.alle[n].verzurrt { self.als_was(sim, n).masse - self.aufsaetze.alle[n].masse() } else { 0.0 };
        // (what is not tied down on a rack stands on it by its weight)
        if !self.aufsaetze.alle[n].verzurrt {
            self.ladung.vom_aufsatz(sim, n);
        }
        self.aufsaetze.fallen(sim, n, Vec3::ZERO, Vec3::ZERO, dazu);
        self.aufsaetze.alle[n].am_haken = true;
        if let Some(k) = auf {
            self.last_setzen(sim, k);
            self.aufsaetze.haken.retain(|a| a.k != k);
        }
        let k = self.aufsaetze.alle[n].koerper_eins()?;
        let m = sim.mass(k).map_or(1.0, |m: MassProps| m.mass);
        Some((k, m / 3.0 * (BREIT * BREIT + LANG * LANG)))
    }

    /// the seat it hangs over: which, where it would be on it
    fn sitz_darunter(&self, sim: &Simulation, n: usize) -> Option<(Sitz, Iso)> {
        let a = &self.aufsaetze.alle[n];
        let passt = |s: &Iso| {
            let q = s.inv_mul(&a.lage);
            (q.pos.x.abs() < FANG[0] && q.pos.z.abs() < FANG[0] && q.pos.y > -0.30 && q.pos.y < FANG[1] && gier(q.rot).abs() < FANG_UM).then_some(q.pos.length())
        };
        let mut best: Option<(f64, Sitz, Iso)> = None;
        let mut nimm = |s: Sitz, i: Iso| {
            if let Some(w) = passt(&i).filter(|w| best.as_ref().is_none_or(|b| *w < b.0)) {
                best = Some((w, s, i));
            }
        };
        for (k, p) in self.panzer.iter().enumerate() {
            let Some([y, z]) = p.bau.auflage else { continue };
            if p.zerstoert() || p.fahrt.abs() > 0.1 || self.aufsaetze.auf_fahrzeug(k).is_some() || self.haken_arbeitet(k) || !self.auf_deck(sim, k).is_empty() {
                continue;
            }
            let s = p.lage(sim).mul(&Iso::at(Vec3::new(0.0, y, z)));
            nimm(Sitz::Wagen(k), s);
            // (a hook has to get at its bar: one way round only)
            if p.bau.hakenarm.is_none() {
                nimm(Sitz::Wagen(k), s.mul(&Iso::new(Vec3::ZERO, drehung(PI))));
            }
        }
        for (m, u) in self.aufsaetze.alle.iter().enumerate() {
            if m != n && u.art().traegt && matches!(u.halt, Halt::Steht { .. }) && self.aufsaetze.drauf(m).is_none() && u.zu() {
                nimm(Sitz::Stapel(m), self.aufsaetze.obenauf(m, a.lage.rot));
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// (before the physics' step, while it hangs) the pull towards the seat under it; `haelt`: how much of it hangs on the rope (0 .. 1)
    pub(crate) fn gefuehrt(&mut self, sim: &mut Simulation, n: usize, masse: f64, traege: f64) {
        let Some((sitz, s)) = self.sitz_darunter(sim, n) else { return };
        let a = &self.aufsaetze.alle[n];
        let (Some(k), Some(st)) = (self.aufsaetze.alle[n].koerper_eins(), self.aufsaetze.alle[n].koerper_eins().and_then(|k| sim.state(k))) else { return };
        let q = s.inv_mul(&a.lage);
        // (the nearer, the firmer; along the seat's own axes)
        let nah = 1.0 - clamp(q.pos.y / FANG[1], 0.0, 1.0);
        let v = s.rot.inverse_rotate(st.linear_velocity);
        let w2 = ZIEHT * ZIEHT * (1.0 + 5.0 * nah);
        let d = 2.0 * ZIEHT * (1.0 + 2.0 * nah);
        let mut f = Vec3::new(-w2 * q.pos.x - d * v.x, 0.0, -w2 * q.pos.z - d * v.z) * nah.max(0.15);
        // (down on it: it carries, whatever its shape is there)
        let mut traegt = 0.0;
        if q.pos.y < 0.0 {
            traegt = clamp(-900.0 * q.pos.y - 42.0 * v.y, 0.0, 30.0);
            f.y = traegt;
        }
        sim.apply_force(k, s.rot.rotate(f) * masse, st.center);
        let um = gier(q.rot);
        let kipp = q.rot.to_scaled_axis();
        let w = s.rot.inverse_rotate(st.angular_velocity);
        let hart = if traegt > 0.0 { 60.0 } else { 0.0 };
        let t = Vec3::new(-hart * kipp.x - 0.25 * hart * w.x, -(w2 * um + d * w.y) * nah.max(0.15), -hart * kipp.z - 0.25 * hart * w.z);
        sim.apply_torque(k, s.rot.rotate(t) * traege);
        if let (Sitz::Wagen(w), true) = (sitz, traegt > 0.0) {
            let p = &mut self.panzer[w];
            sim.apply_force(p.koerper, -Vec3::Y * (traegt * masse), s.pos);
            p.ruhig = 0;
        }
    }

    /// the slings are off -> what the operator is told
    pub(crate) fn vom_kran(&mut self, sim: &mut Simulation, n: usize) -> Option<&'static str> {
        self.aufsaetze.alle[n].am_haken = false;
        if self.aufsaetze.alle[n].halt != Halt::Frei {
            return None;
        }
        let l = self.aufsaetze.alle[n].lage;
        let nah = |s: &Iso| {
            let q = s.inv_mul(&l);
            q.pos.length() < SITZT[0] && q.rot.to_scaled_axis().length() < SITZT[1]
        };
        match self.sitz_darunter(sim, n).filter(|(_, s)| nah(s)) {
            Some((Sitz::Wagen(k), s)) => {
                self.aufsaetze.alle[n].lage = s;
                self.ladung.auf_den_aufsatz(sim, n, &s, self.aufsaetze.alle[n].art());
                self.aufsaetze.verriegeln(sim, n, Halt::Fahrzeug { k });
                self.last_setzen(sim, k);
                return Some("Auf dem Wagen verriegelt.");
            }
            Some((Sitz::Stapel(m), s)) => {
                self.aufsaetze.absetzen(sim, n, s, [0.0; 4], Some(m));
                return Some("Gestapelt.");
            }
            None => {}
        }
        // ---- on the ground: level, on its feet, where it is but for a few centimetres
        let ohne = {
            let a = &self.aufsaetze.alle[n];
            let mut v = self.ladung.koerper_auf(sim, n, &a.lage, a.art());
            v.extend_from_slice(self.aufsaetze.koerper(n));
            v
        };
        let s = self.aufsaetze.stelle(sim, self.aufsaetze.alle[n].sorte, l.pos, gier(l.rot), &ohne);
        let d = s.lage.inv_mul(&l);
        if s.grund.is_none() && d.pos.length() < 0.12 && schief(d.rot) < 0.05 {
            self.aufsaetze.absetzen(sim, n, s.lage, s.fuesse, None);
            return Some("Abgesetzt.");
        }
        None
    }
}

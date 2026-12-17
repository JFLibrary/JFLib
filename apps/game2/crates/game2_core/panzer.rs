// panzer -- (experiment) the Tiger: a tracked vehicle of 57 t the player can climb into.  Nothing of the story knows it; it is there
// only after Spiel::panzer_aufstellen (the window calls it in the whole town), so every scripted play stays as it was.
//
//   Panzer       its state: the hull's body, two tracks with eight road wheels each, the turret, the gun, the hatch, the aerial
//   vor_schritt  before the physics' step: what the driver wants, the springs, the tracks' grip on the ground, the turret
//   nach_schritt after it: what follows the hull (the aerial swings, a parked tank comes to rest)
//   Stand        what a picture needs, mixed between two ticks (src/bild_panzer.rs)
//   kettenweg, glieder   where the 96 links of a track lie for the wheels' heights of the moment
//
// The frame is the model's (content/fahrzeuge/tiger_*.jfs): front +z, +x left, the ground at y = 0, z = 0 the middle of the track
// on the ground.  The body's origin is MITTE in it.
//
// How it drives.  Each road wheel looks down with six rays (three along its rim, so that it climbs a kerb instead of jumping onto
// it, on two lines across the track's width), its spring pushes the hull up, and what weight it carries is what its piece of track can
// hold: the track's own speed against the ground's gives the push forward, the slide to the side is held back, both together
// at most the grip times the weight.  Steering is the two tracks at different speeds; the hull turns against the tracks'
// scrubbing, so it turns less than the tracks would alone, as the real thing does.

use alloc::vec::Vec;

use game::interact::Usable;
use game::{Entity, Pose, Transform, World};
use physics::math::{atan2, clamp, sincos, sqrt};
use physics::{BodyId, Filter, Iso, MassProps, Mat3, Quat, RigidBody, Shape, Simulation, Vec3};

use crate::spiel::{DT, REICHWEITE};
use crate::welt::{EBENE_AUTO, EBENE_LEUTE, EBENE_TUER, EBENE_WELT};

// ---- the dimensions (tiger_masse.jfs has the same: t_panzer.rs compares them)
pub const ACHSEN: usize = 8;
pub const ABSTAND: f64 = 0.515;
pub const ROLLE_R: f64 = 0.40;
pub const ROLLE_Y: f64 = 0.487;
pub const SPUR: f64 = 1.415;
pub const ARM: f64 = 0.430;
pub const ARM_Y: f64 = 0.700;
pub const GLIEDER: usize = 96;
pub const TEILUNG: f64 = 0.130;
pub const BOLZEN_Y: f64 = 0.052;
pub const AUF_ROLLE: f64 = 0.035;
pub const ZAEHNE: f64 = 20.0;
pub const TRIEB: [f64; 2] = [2.550, 0.760];
pub const LEIT: [f64; 2] = [-2.450, 0.660];
pub const LEIT_R: f64 = 0.300;
pub const DACH: f64 = 1.780;
pub const TURM_Z: f64 = 0.150;
pub const ZAPFEN: [f64; 2] = [0.425, 0.860];
pub const MUENDUNG: f64 = 4.300;
pub const RUECKLAUF: f64 = 0.580;
pub const KUPPEL: [f64; 2] = [0.460, -0.300];
pub const KUPPEL_Y: f64 = 1.100;

/// the sprocket's pitch circle
pub const TRIEB_R: f64 = ZAEHNE * TEILUNG / core::f64::consts::TAU;

/// the hull's box: its middle in the model's frame, half its size (its underside 55 cm over the ground: lower things are climbed)
pub const MITTE: Vec3 = Vec3::new(0.0, 1.18, 0.0);
pub const HALB: Vec3 = Vec3::new(1.80, 0.62, 3.00);
pub const MASSE: f64 = 57_000.0;

/// the springs: their strength, their damping, how far a wheel drops below its rest and rises above it
const FEDER: f64 = 330_000.0;
const DAEMPFER: f64 = 26_000.0;
const AUS: f64 = 0.13;
const EIN: f64 = 0.17;
const ANSCHLAG: f64 = 1_400_000.0;
/// the spring pressed in by the weight at rest
const RUHE: f64 = MASSE * 9.81 / (2.0 * ACHSEN as f64 * FEDER);

/// the grip along the track and across it
const GRIFF: f64 = 0.95;
const GRIFF_QUER: f64 = 0.55;

/// forwards and backwards at most (m/s: 38 and 11 km/h), the push, the brake, rolling out (m/s²)
pub const VOR: f64 = 10.5;
pub const ZURUECK: f64 = 3.2;
const ANZUG: f64 = 1.9;
const BREMSE: f64 = 4.5;
const AUSROLLEN: f64 = 1.3;
/// turning on the spot (rad/s), the sideways pull a bend may have at speed (m/s²), how fast the turn builds up
const WENDEN: f64 = 0.44;
const KURVE: f64 = 2.8;
const WENDEN_AUF: f64 = 1.6;
/// the tracks go this much faster against each other than the hull turns: they scrub
const SCHLUPF: f64 = 1.1;

/// the turret and the gun: how fast they turn at most and gather speed (faster than the real one, which took a minute round)
const TURM_TEMPO: f64 = 0.75;
const TURM_AUF: f64 = 1.8;
const ROHR_TEMPO: f64 = 0.35;
pub const ROHR_UNTEN: f64 = -8.0 * core::f64::consts::PI / 180.0;
pub const ROHR_OBEN: f64 = 17.0 * core::f64::consts::PI / 180.0;

/// a round is loaded in this many seconds; what the shot does to the hull (N s), to what it meets
pub const LADEZEIT: f64 = 4.0;
const RUECKSTOSS: f64 = 26_000.0;
const WUCHT: f64 = 9_000.0;
/// how far a shell is followed
pub const WEIT: f64 = 900.0;

/// the hatch opens or shuts in this time (s)
const LUKE_ZEIT: f64 = 0.7;

/// a road wheel
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rolle {
    /// its axle above (+) or below (-) its rest
    pub hub: f64,
    /// it carries weight
    pub traegt: bool,
}

/// a track
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Kette {
    /// its speed (m/s, forwards +), how far it has run
    pub tempo: f64,
    pub weg: f64,
    pub rollen: [Rolle; ACHSEN],
}

/// what the player wants of it in a tick
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Befehl {
    /// -1 back .. 1 forward, -1 left .. 1 right
    pub vor: f64,
    pub seite: f64,
    pub bremse: bool,
    pub feuer: bool,
    /// the point in the world the gun shall point at
    pub ziel: Option<Vec3>,
}

/// where a shell went
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Schuss {
    /// which one it is (1 the first)
    pub nr: u32,
    pub muendung: Vec3,
    pub richtung: Vec3,
    /// what it met: the place, the surface's direction
    pub treffer: Option<(Vec3, Vec3)>,
}

#[derive(Clone, Debug)]
pub struct Panzer {
    pub koerper: BodyId,
    pub ding: Entity,
    /// left, right
    pub ketten: [Kette; 2],
    /// the speed and the turn the driver has asked for so far
    pub fahrt: f64,
    pub wende: f64,
    /// the turret's turn in the hull (0 ahead, + to the left) and the gun's height, how fast the turret turns
    pub turm: f64,
    turm_tempo: f64,
    pub rohr: f64,
    /// seconds since the last shot (large: never), that shot
    pub seit: f64,
    pub schuss: Option<Schuss>,
    /// the hatch: 0 shut .. 1 open
    pub luke: f64,
    /// the aerial's lean (radians in the hull's frame, to the side and ahead) and how fast it changes
    pub antenne: [f64; 2],
    antenne_tempo: [f64; 2],
    fuss: Vec3,
    /// the motor for the ears
    pub drehzahl: f64,
    pub gas: f64,
    /// ticks it has stood still without a driver (it is held where it stands then), where it was a tick ago
    ruhig: u32,
    ort: Vec3,
}

/// the hull's placement in the model's frame for a parking place: the ground point under its middle, the yaw (-Z at 0, as everywhere)
pub fn lage_von(ort: Vec3, gier: f64) -> Iso {
    Iso::new(ort, Quat::from_axis_angle(Vec3::Y, gier + core::f64::consts::PI))
}

fn drehkoerper(iso: &Iso) -> RigidBody {
    let mut b = *iso;
    b.pos = iso.transform_point(MITTE);
    let (h, l, m) = (2.2, 6.0, 3.4);
    let k = MASSE / 12.0;
    RigidBody::dynamic(Shape::cuboid(HALB), b)
        .with_mass(MassProps::new(MASSE, Vec3::new(0.0, -0.12, 0.0), Mat3::diagonal(Vec3::new(k * (h * h + l * l), k * (m * m + l * l), k * (m * m + h * h)))))
        .with_friction(0.35)
        .with_layers(EBENE_AUTO, EBENE_WELT | EBENE_TUER | EBENE_AUTO)
}

/// towards a value by at most a step
fn hin(jetzt: f64, soll: f64, schritt: f64) -> f64 {
    jetzt + clamp(soll - jetzt, -schritt, schritt)
}

impl Panzer {
    pub fn neu(sim: &mut Simulation, dinge: &mut World, ort: Vec3, gier: f64) -> Panzer {
        let l = lage_von(ort, gier);
        let koerper = sim.add(drehkoerper(&l)).expect("der Panzer");
        let ding = dinge.spawn_with((Pose::new(Transform::new(l.transform_point(MITTE), l.rot)), Usable::boxed(Vec3::new(0.0, 0.25, 0.0), Vec3::new(1.95, 1.25, 3.1), "In den Tiger steigen", "panzer").with_reach(REICHWEITE).with_body(koerper)));
        Panzer {
            koerper,
            ding,
            ketten: [Kette::default(); 2],
            fahrt: 0.0,
            wende: 0.0,
            turm: 0.0,
            turm_tempo: 0.0,
            rohr: 0.03,
            seit: 1.0e6,
            schuss: None,
            luke: 0.0,
            antenne: [0.0; 2],
            antenne_tempo: [0.0; 2],
            fuss: Vec3::ZERO,
            drehzahl: 0.0,
            gas: 0.0,
            ruhig: 0,
            ort,
        }
    }

    /// the model's frame in the world
    pub fn lage(&self, sim: &Simulation) -> Iso {
        let i = sim.iso(self.koerper).unwrap_or(Iso::IDENTITY);
        Iso::new(i.transform_point(-MITTE), i.rot)
    }

    /// its speed ahead (m/s)
    pub fn tempo(&self, sim: &Simulation) -> f64 {
        let i = sim.iso(self.koerper).unwrap_or(Iso::IDENTITY);
        sim.velocity(self.koerper).map_or(0.0, |v| v.0.dot(i.rot.rotate(Vec3::new(0.0, 0.0, 1.0))))
    }

    /// the turret's yaw in the world (as everywhere: -Z at 0)
    pub fn richtung(&self, sim: &Simulation) -> f64 {
        let r = turm_iso(&self.lage(sim), self.turm).rot.rotate(Vec3::new(0.0, 0.0, 1.0));
        atan2(-r.x, -r.z)
    }

    /// the share of the next round that is loaded
    pub fn geladen(&self) -> f64 {
        (self.seit / LADEZEIT).min(1.0)
    }

    /// the filter that does not see it
    fn sicht(&self, maske: u32) -> Filter {
        Filter::mask(maske).excluding(self.koerper)
    }

    /// where the bore points now: the muzzle, the direction
    pub fn bohrung(&self, sim: &Simulation) -> (Vec3, Vec3) {
        let s = turm_iso(&self.lage(sim), self.turm).mul(&rohr_iso(self.rohr));
        (s.transform_point(Vec3::new(0.0, 0.0, MUENDUNG)), s.rot.rotate(Vec3::new(0.0, 0.0, 1.0)))
    }

    /// what a shell from the gun as it points now would meet
    pub fn zielpunkt(&self, sim: &Simulation) -> Vec3 {
        let (m, r) = self.bohrung(sim);
        sim.world().ray_cast(m, r, WEIT, &self.sicht(EBENE_WELT | EBENE_TUER | EBENE_AUTO)).map_or(m + r * WEIT, |(_, h)| h.point)
    }

    /// before the physics' step.  `b`: the driver's wishes (None: nobody is in it)
    pub fn vor_schritt(&mut self, sim: &mut Simulation, b: Option<&Befehl>) {
        let Some(iso) = sim.iso(self.koerper) else { return };
        let Some((v, _)) = sim.velocity(self.koerper) else { return };
        let l = Iso::new(iso.transform_point(-MITTE), iso.rot);
        let ahead = l.rot.rotate(Vec3::new(0.0, 0.0, 1.0));
        let up = l.rot.rotate(Vec3::Y);
        let v_vor = v.dot(ahead);
        self.lenken(b, v_vor);
        self.zielen(&l, b);
        self.seit += DT;
        self.luke = hin(self.luke, if b.is_some() { 1.0 } else { 0.0 }, DT / LUKE_ZEIT);
        if b.is_some_and(|b| b.feuer) && self.seit >= LADEZEIT {
            self.feuern(sim);
        }
        // (a parked tank that has come to rest is held there: its springs and tracks would creep on a slope)
        if self.ruhig > 60 {
            if b.is_none() {
                sim.set_gravity_scale(self.koerper, 0.0);
                sim.set_velocity(self.koerper, Vec3::ZERO, Vec3::ZERO);
                return;
            }
            self.ruhig = 0;
        }
        sim.set_gravity_scale(self.koerper, 1.0);
        // ---- the springs and the tracks on the ground
        let teil = MASSE / (2.0 * ACHSEN as f64);
        let auf = BOLZEN_Y + AUF_ROLLE;
        let filter = self.sicht(EBENE_WELT | EBENE_TUER);
        let mut kraefte: Vec<(Vec3, Vec3)> = Vec::with_capacity(2 * ACHSEN);
        for (s, kette) in self.ketten.iter_mut().enumerate() {
            let x = if s == 0 { SPUR } else { -SPUR };
            for (i, r) in kette.rollen.iter_mut().enumerate() {
                let z = achse_z(i);
                let (mut hoch, mut normal) = (f64::NEG_INFINITY, up);
                for (dz, dx) in [(-0.27, 0.17), (0.0, 0.17), (0.27, 0.17), (-0.27, -0.17), (0.0, -0.17), (0.27, -0.17)] {
                    let von = l.transform_point(Vec3::new(x + dx, ROLLE_Y + 0.45, z + dz));
                    if let Some((_, h)) = sim.world().ray_cast(von, -up, 0.45 + ROLLE_Y + AUS + 0.02, &filter) {
                        let y = ROLLE_Y + 0.45 - h.t + auf + sqrt(ROLLE_R * ROLLE_R - dz * dz) - ROLLE_Y;
                        if y > hoch && h.normal.dot(up) > 0.3 {
                            (hoch, normal) = (y, h.normal);
                        }
                    }
                }
                // (hanging free it drops to its stop)
                let soll = if hoch > -AUS { hoch.min(EIN) } else { -AUS };
                r.hub = hin(r.hub, soll, 1.8 * DT);
                r.traegt = false;
                let druck = hoch + RUHE;
                if druck <= 0.0 {
                    continue;
                }
                let p = l.transform_point(Vec3::new(x, ROLLE_Y + hoch - ROLLE_R - auf, z));
                let vp = sim.velocity_at(self.koerper, p).unwrap_or(Vec3::ZERO);
                let mut kraft = FEDER * druck.min(EIN + RUHE) - DAEMPFER * vp.dot(up);
                if hoch > EIN {
                    kraft += ANSCHLAG * (hoch - EIN);
                }
                if kraft <= 0.0 {
                    continue;
                }
                let kraft = kraft.min(12.0 * teil * 9.81);
                r.traegt = true;
                // the track's grip
                let f = (ahead - normal * ahead.dot(normal)).normalize_or_zero();
                let q = normal.cross(f);
                let grenze = kraft * DT;
                let jl = clamp((kette.tempo - vp.dot(f)) * teil * 0.8, -GRIFF * grenze, GRIFF * grenze);
                let jq = clamp(-vp.dot(q) * teil * 0.8, -GRIFF_QUER * grenze, GRIFF_QUER * grenze);
                kraefte.push((up * grenze + f * jl + q * jq, p));
            }
        }
        for (j, p) in kraefte {
            sim.apply_impulse(self.koerper, j, p);
        }
    }

    /// the tracks' speeds from the driver's wishes
    fn lenken(&mut self, b: Option<&Befehl>, v: f64) {
        let leer = Befehl { bremse: true, ..Befehl::default() };
        let an = b.is_some();
        let b = b.unwrap_or(&leer);
        let soll = if b.bremse { 0.0 } else if b.vor > 0.0 { VOR * b.vor.min(1.0) } else { ZURUECK * b.vor.max(-1.0) };
        // (the motor's pull falls with the speed; against the way it rolls it brakes)
        let gegen = soll * self.fahrt < -1e-9 || b.bremse;
        let rate = if gegen {
            BREMSE
        } else if soll.abs() > self.fahrt.abs() {
            ANZUG.min(12.0 / self.fahrt.abs().max(1.0))
        } else {
            AUSROLLEN
        };
        self.fahrt = hin(self.fahrt, soll, rate * DT);
        // (held up by a wall the tracks slip, but do not race)
        self.fahrt = clamp(self.fahrt, v - 1.4, v + 1.4);
        // steering: back it goes round as a car does
        let seite = if self.fahrt < -0.3 { -b.seite } else { b.seite };
        let grenze = WENDEN.min(KURVE / self.fahrt.abs().max(0.1));
        self.wende = hin(self.wende, -clamp(seite, -1.0, 1.0) * grenze, WENDEN_AUF * DT);
        for (s, k) in self.ketten.iter_mut().enumerate() {
            let x = if s == 0 { SPUR } else { -SPUR };
            k.tempo = self.fahrt - self.wende * x * SCHLUPF;
            k.weg += k.tempo * DT;
        }
        // the motor: four gears, idling when nobody asks
        let t = self.ketten[0].tempo.abs().max(self.ketten[1].tempo.abs());
        let gang = [0.0, 2.2, 4.6, 7.4];
        let i = gang.iter().rposition(|g| t >= *g).unwrap_or(0);
        let oben = if i + 1 < gang.len() { gang[i + 1] } else { 11.5 };
        let dreht = if an { 620.0 + 420.0 * (if i == 0 { t / 2.2 } else { 1.0 }) + 900.0 * (t - gang[i]) / (oben - gang[i]) * if i == 0 { 0.6 } else { 1.0 } } else { 0.0 };
        self.drehzahl = hin(self.drehzahl, dreht, 2600.0 * DT);
        self.gas = hin(self.gas, if an { b.vor.abs().max(b.seite.abs() * 0.8).min(1.0) } else { 0.0 }, 3.0 * DT);
    }

    /// the turret and the gun after the point the player looks at
    fn zielen(&mut self, l: &Iso, b: Option<&Befehl>) {
        let (mut turm, mut rohr) = (self.turm, self.rohr);
        if let Some(p) = b.and_then(|b| b.ziel) {
            let q = l.inverse_transform_point(p) - Vec3::new(0.0, DACH, TURM_Z);
            let weit = sqrt(q.x * q.x + q.z * q.z);
            if weit > 2.5 {
                turm = atan2(q.x, q.z);
                rohr = clamp(atan2(q.y - ZAPFEN[0], weit - ZAPFEN[1]), ROHR_UNTEN, ROHR_OBEN);
            }
        }
        let d = game::camera::wrap_angle(turm - self.turm);
        let soll = if b.is_some() { clamp(d * 5.0, -TURM_TEMPO, TURM_TEMPO) } else { 0.0 };
        self.turm_tempo = hin(self.turm_tempo, soll, TURM_AUF * DT);
        self.turm = game::camera::wrap_angle(self.turm + self.turm_tempo * DT);
        self.rohr = hin(self.rohr, rohr, ROHR_TEMPO * DT);
    }

    fn feuern(&mut self, sim: &mut Simulation) {
        let (m, r) = self.bohrung(sim);
        let t = sim.world().ray_cast(m - r * 1.5, r, WEIT, &self.sicht(EBENE_WELT | EBENE_TUER | EBENE_AUTO));
        if let Some((k, h)) = t {
            // (a car it meets flies; the kinematic ones, the traffic and the tram, stay)
            sim.apply_impulse(k, r * WUCHT + Vec3::new(0.0, 0.25 * WUCHT, 0.0), h.point);
        }
        // the hull rocks back
        sim.apply_impulse(self.koerper, r * -RUECKSTOSS, m - r * MUENDUNG);
        self.ruhig = 0;
        self.seit = 0.0;
        self.schuss = Some(Schuss { nr: self.schuss.map_or(0, |s| s.nr) + 1, muendung: m, richtung: r, treffer: t.map(|(_, h)| (h.point, h.normal)) });
    }

    /// after the physics' step
    pub fn nach_schritt(&mut self, sim: &Simulation, dinge: &mut World, bemannt: bool) {
        let l = self.lage(sim);
        if let Some(mut p) = dinge.get_mut::<Pose>(self.ding) {
            p.now = Transform::new(l.transform_point(MITTE), l.rot);
            p.prev = p.now;
        }
        if let Some(mut u) = dinge.get_mut::<Usable>(self.ding) {
            u.enabled = !bemannt;
        }
        let (v, _) = sim.velocity(self.koerper).unwrap_or((Vec3::ZERO, Vec3::ZERO));
        // (by the way it made, not by its velocity: that has the gravity of the step in it which the springs take back in the next)
        let still = (l.pos - self.ort).length() < 0.04 * DT && !bemannt;
        self.ort = l.pos;
        self.ruhig = if still { (self.ruhig + 1).min(1000) } else { 0 };
        // the aerial: a rod that swings against its foot's acceleration
        let p = sim.velocity_at(self.koerper, l.transform_point(Vec3::new(-1.3, DACH + 1.0, -1.0))).unwrap_or(v);
        let a = l.rot.inverse_rotate((p - self.fuss) * (1.0 / DT));
        self.fuss = p;
        let (om, d) = (core::f64::consts::TAU * 1.5, 0.07);
        for (k, a) in [a.x, a.z].into_iter().enumerate() {
            let soll = clamp(-a * 1.5, -60.0, 60.0);
            self.antenne_tempo[k] += (soll - om * om * self.antenne[k] - 2.0 * d * om * self.antenne_tempo[k]) * DT;
            self.antenne[k] = clamp(self.antenne[k] + self.antenne_tempo[k] * DT, -0.45, 0.45);
        }
    }

    /// what a picture needs
    pub fn stand(&self, sim: &Simulation) -> Stand {
        Stand {
            lage: self.lage(sim),
            turm: self.turm,
            rohr: self.rohr,
            zurueck: ruecklauf(self.seit),
            luke: self.luke,
            antenne: self.antenne,
            weg: [self.ketten[0].weg, self.ketten[1].weg],
            tempo: [self.ketten[0].tempo, self.ketten[1].tempo],
            hub: [self.ketten[0].rollen.map(|r| r.hub), self.ketten[1].rollen.map(|r| r.hub)],
            gas: self.gas,
            laeuft: self.drehzahl > 100.0,
            seit: self.seit,
            schuss: self.schuss,
        }
    }
}

/// how far the barrel has run back `t` seconds after a shot
pub fn ruecklauf(t: f64) -> f64 {
    if t < 0.06 {
        return RUECKLAUF * (t / 0.06);
    }
    let u = ((t - 0.06) / 1.1).min(1.0);
    RUECKLAUF * (1.0 - u * u * (3.0 - 2.0 * u))
}

/// an axle's place along the hull (0: the first)
pub fn achse_z(i: usize) -> f64 {
    ((ACHSEN - 1) as f64 * 0.5 - i as f64) * ABSTAND
}

/// the turret's frame in the world, the gun's in the turret's
pub fn turm_iso(lage: &Iso, turm: f64) -> Iso {
    lage.mul(&Iso::new(Vec3::new(0.0, DACH, TURM_Z), Quat::from_axis_angle(Vec3::Y, turm)))
}

pub fn rohr_iso(rohr: f64) -> Iso {
    Iso::new(Vec3::new(0.0, ZAPFEN[0], ZAPFEN[1]), Quat::from_axis_angle(Vec3::X, -rohr))
}

/// what a picture shows of it
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub lage: Iso,
    pub turm: f64,
    pub rohr: f64,
    pub zurueck: f64,
    pub luke: f64,
    pub antenne: [f64; 2],
    pub weg: [f64; 2],
    pub tempo: [f64; 2],
    pub hub: [[f64; ACHSEN]; 2],
    pub gas: f64,
    pub laeuft: bool,
    pub seit: f64,
    pub schuss: Option<Schuss>,
}

impl Stand {
    /// between two ticks (k: 0 the first, 1 the second)
    pub fn zwischen(a: &Stand, b: &Stand, k: f64) -> Stand {
        if (a.lage.pos - b.lage.pos).length() > 3.0 {
            return *b;
        }
        let m = |x: f64, y: f64| x + (y - x) * k;
        let m2 = |x: [f64; 2], y: [f64; 2]| [m(x[0], y[0]), m(x[1], y[1])];
        let mut hub = b.hub;
        for s in 0..2 {
            for i in 0..ACHSEN {
                hub[s][i] = m(a.hub[s][i], b.hub[s][i]);
            }
        }
        Stand {
            lage: Iso::new(a.lage.pos.lerp(b.lage.pos, k), game::nlerp(a.lage.rot, b.lage.rot, k)),
            turm: a.turm + game::camera::wrap_angle(b.turm - a.turm) * k,
            rohr: m(a.rohr, b.rohr),
            zurueck: m(a.zurueck, b.zurueck),
            luke: m(a.luke, b.luke),
            antenne: m2(a.antenne, b.antenne),
            weg: m2(a.weg, b.weg),
            tempo: m2(a.tempo, b.tempo),
            hub,
            ..*b
        }
    }
}

// ---- the track

/// the angle of the normal on which the band runs round circle a (radius ra) and on to circle b, anticlockwise (z to the right, y up)
fn tangente(a: [f64; 2], ra: f64, b: [f64; 2], rb: f64) -> f64 {
    let (dz, dy) = (b[0] - a[0], b[1] - a[1]);
    let d = sqrt(dz * dz + dy * dy);
    let c = clamp((ra - rb) / d, -1.0, 1.0);
    atan2(dy, dz) - atan2(sqrt(1.0 - c * c), c)
}

/// the way of a track's pins for the wheels' heights: points [z, y], along the ground to the front, over the sprocket, back on the
/// wheels, round the idler; closed (the last point is the first).  `s`: how much track lies up to each point: on the sprocket as long
/// as the way is (its teeth hold the links at their pitch), elsewhere the 96 links share what there is (a wheel that rises or drops
/// changes the way by a few centimetres, which the real track has as slack); `trieb`: that length and the angle where the
/// sprocket's arc begins, `lang`: the way's own length
pub struct Weg {
    pub p: Vec<[f64; 2]>,
    pub s: Vec<f64>,
    trieb: (f64, f64),
    pub lang: f64,
}

pub fn kettenweg(hub: &[f64; ACHSEN]) -> Weg {
    let grad = core::f64::consts::PI / 180.0;
    let (rl, rr) = (LEIT_R + AUF_ROLLE, ROLLE_R + AUF_ROLLE);
    let y = |i: usize| ROLLE_Y + hub[i];
    let mut p: Vec<[f64; 2]> = Vec::with_capacity(160);
    let bogen = |p: &mut Vec<[f64; 2]>, c: [f64; 2], r: f64, w0: f64, w1: f64, n: usize| {
        for k in 0..=n {
            let (s, c2) = sincos(w0 + (w1 - w0) * k as f64 / n as f64);
            p.push([c[0] + r * c2, c[1] + r * s]);
        }
    };
    let letzte = ACHSEN - 1;
    let (v, h) = ([achse_z(0), y(0)], [achse_z(letzte), y(letzte)]);
    let w0 = tangente(LEIT, rl, h, rr);
    let w1 = tangente(v, rr, TRIEB, TRIEB_R);
    // along the ground: under every wheel
    bogen(&mut p, h, rr, w0.min(-90.0 * grad), -90.0 * grad, 5);
    for i in (1..letzte).rev() {
        p.push([achse_z(i), y(i) - rr]);
    }
    bogen(&mut p, v, rr, -90.0 * grad, w1.max(-90.0 * grad), 5);
    // over the sprocket
    let ab = p.len();
    bogen(&mut p, TRIEB, TRIEB_R, w1, 106.0 * grad, 36);
    let auf = p.len() - 1;
    // back: down onto the third wheel, over the wheels, up to the idler; a little slack between them
    let a = p[p.len() - 1];
    let oben = |i: usize| [achse_z(i), y(i) + rr];
    let m = oben(2);
    for k in 1..=12 {
        let u = 1.0 - k as f64 / 12.0;
        p.push([m[0] + (a[0] - m[0]) * u, m[1] + (a[1] - m[1]) * u * u]);
    }
    for i in 3..letzte {
        let (q, r) = (oben(i - 1), oben(i));
        p.push([0.5 * (q[0] + r[0]), 0.5 * (q[1] + r[1]) - 0.010]);
        p.push(r);
    }
    let m = oben(letzte - 1);
    let (s, c) = sincos(84.0 * grad);
    let e = [LEIT[0] + rl * c, LEIT[1] + rl * s];
    for k in 1..=10 {
        let u = k as f64 / 10.0;
        p.push([m[0] + (e[0] - m[0]) * u, m[1] + (e[1] - m[1]) * u * u]);
    }
    bogen(&mut p, LEIT, rl, 84.0 * grad, w0.min(-90.0 * grad) + core::f64::consts::TAU, 26);
    let erster = p[0];
    p.push(erster);
    let stueck = |k: usize| {
        let (dz, dy) = (p[k][0] - p[k - 1][0], p[k][1] - p[k - 1][1]);
        sqrt(dz * dz + dy * dy)
    };
    let lang: f64 = (1..p.len()).map(stueck).sum();
    let bogen: f64 = (ab + 1..=auf).map(stueck).sum();
    let mal = (GLIEDER as f64 * TEILUNG - bogen) / (lang - bogen);
    let mut s = Vec::with_capacity(p.len());
    let mut l = 0.0;
    for k in 0..p.len() {
        if k > 0 {
            l += stueck(k) * if k > ab && k <= auf { 1.0 } else { mal };
        }
        s.push(l);
    }
    let trieb = (s[ab], w1);
    Weg { p, s, trieb, lang }
}

impl Weg {
    /// the links of a track that has run `weg` metres: per link its pin [z, y] and the angle of its way there (0: to the front); the
    /// sprocket's turn that puts its teeth into them
    pub fn glieder(&self, weg: f64, out: &mut Vec<[f64; 3]>) -> f64 {
        out.clear();
        let t = TEILUNG;
        let ganz = GLIEDER as f64 * t;
        // (a link of number i stays the same piece of the track: the picture's motion is its own)
        let von = |x: f64| {
            let r = x - (x / ganz) as i64 as f64 * ganz;
            if r < 0.0 { r + ganz } else { r }
        };
        let bei = |x: f64| -> [f64; 2] {
            let x = von(x);
            let k = self.s.partition_point(|&s| s <= x).clamp(1, self.s.len() - 1);
            let u = (x - self.s[k - 1]) / (self.s[k] - self.s[k - 1]).max(1e-12);
            [self.p[k - 1][0] + (self.p[k][0] - self.p[k - 1][0]) * u, self.p[k - 1][1] + (self.p[k][1] - self.p[k - 1][1]) * u]
        };
        let lauf = weg;
        let pins: Vec<[f64; 2]> = (0..GLIEDER).map(|i| bei(i as f64 * t - lauf)).collect();
        for i in 0..GLIEDER {
            let (a, b) = (pins[i], pins[(i + 1) % GLIEDER]);
            out.push([a[0], a[1], atan2(b[1] - a[1], b[0] - a[0])]);
        }
        // the middle of link 0 carried onto the sprocket's circle
        lauf / TRIEB_R + (self.trieb.0 - 0.5 * t) / TRIEB_R - self.trieb.1
    }
}

/// the layers of what stands in the way of somebody getting out
pub const IM_WEG: u32 = EBENE_WELT | EBENE_TUER | EBENE_AUTO | EBENE_LEUTE;

// auflieger -- (the region) the semi-trailer of a civil articulated lorry somebody drives (gefahren.rs): a body of its own on three axles that hangs on the
// tractor unit's kingpin.  Its wheels carry it on springs, hold it across, brake with the lorry; the pin turns, tips a little, hardly rolls.  Parked, both are one
// thing again (autos.rs) that keeps how they stood to each other.

use physics::math::{clamp, sqrt};
use physics::{BodyId, Filter, Iso, Joint, JointId, JointKind, MassProps, Mat3, Quat, RigidBody, Shape, Simulation, Vec3};

use crate::spiel::DT;
use crate::welt::{EBENE_AUTO, EBENE_DECK, EBENE_LADUNG, EBENE_LEUTE, EBENE_PANZER, EBENE_TUER, EBENE_WELT};

/// its axles, how far its wheels stand from the middle, their radius (m; content/fahrzeuge/ziv_sattelzug.jfs)
pub const ACHSEN: [f64; 3] = [-4.10, -5.42, -6.74];
const SPUR: f64 = 1.03;
const RAD: f64 = 0.51;
/// what it weighs with a light load (kg), how far that presses its springs in, how far they go (m)
const MASSE: f64 = 7_900.0;
const RUHE: f64 = 0.09;
const EIN: f64 = 0.09;
const AUS: f64 = 0.12;
/// where its body's frame and its weight are in the lorry's frame
const MITTE: Vec3 = Vec3::new(0.0, 2.30, -1.38);
const SCHWER: Vec3 = Vec3::new(0.0, 1.10, -5.30);
/// what its brakes take of its motion at the most (m/s²), what its tyres hold
const BREMSE: f64 = 5.0;
const HAELT: f64 = 0.80;
/// uphill: the share of its weight that would lie on the tractor unit's driven axle and let that hold more (it presses on the pin with next to nothing here: what
/// such an axle would pull more is given to the trailer itself)
const TRAEGT: f64 = 0.30;
/// so far it swings about the pin (radians), so far it rolls against the tractor unit
const KNICK: f64 = 1.30;
const ROLLT: f64 = 0.10;

#[derive(Clone, Debug, PartialEq)]
pub struct Auflieger {
    pub koerper: BodyId,
    gelenk: Option<JointId>,
    /// each wheel over its rest (left, right by turns from the front; m), how far they rolled
    pub hub: [f64; 6],
    pub weg: f64,
}

/// its outline from the side, as a hull of half its breadth
fn form() -> Option<Shape> {
    let p = [[-8.12, 0.62], [-8.12, 3.96], [5.36, 3.96], [5.36, 1.26], [1.9, 0.95], [-0.6, 0.62]];
    let v: alloc::vec::Vec<Vec3> = p.iter().flat_map(|q| [1.25, -1.25].map(|x| Vec3::new(x, q[1], q[0]) - MITTE)).collect();
    Shape::hull_from_points(&v).ok()
}

impl Auflieger {
    /// behind a lorry whose frame is `lage`, on the pin `sattel`; `da`: where it stood when that was parked
    pub fn neu(sim: &mut Simulation, zug: BodyId, lage: &Iso, sattel: Vec3, mitte: Vec3, da: Option<Iso>) -> Option<Auflieger> {
        let l = da.unwrap_or(*lage);
        let k = MASSE / 12.0;
        let (b, h, z) = (2.4, 2.6, 12.6);
        let traege = Mat3::diagonal(Vec3::new(k * (h * h + z * z), k * (b * b + z * z), k * (b * b + h * h)));
        let koerper = RigidBody::dynamic(form()?, Iso::new(l.transform_point(MITTE), l.rot))
            .with_mass(MassProps::new(MASSE, SCHWER - MITTE, traege))
            .with_friction(0.35)
            // (its springs push every step: one that slept would be lifted by them)
            .sleepless()
            .with_layers(EBENE_AUTO | EBENE_LADUNG, EBENE_WELT | EBENE_TUER | EBENE_LEUTE | EBENE_AUTO | EBENE_PANZER | EBENE_LADUNG | EBENE_DECK);
        let koerper = sim.add(koerper).ok()?;
        // (the joint's cone goes about the frames' x: turned to point ahead)
        let vor = Quat::from_axis_angle(Vec3::Y, -core::f64::consts::FRAC_PI_2);
        let kind = JointKind::Ball { cone: Some(KNICK), twist: Some((-ROLLT, ROLLT)) };
        let gelenk = sim.add_joint_local(Joint { a: zug, b: koerper, frame_a: Iso::new(sattel - mitte, vor), frame_b: Iso::new(sattel - MITTE, vor), kind, collide_connected: false, user: 0 }).ok();
        Some(Auflieger { koerper, gelenk, hub: [0.0; 6], weg: 0.0 })
    }

    pub fn weg(&self, sim: &mut Simulation) {
        if let Some(j) = self.gelenk {
            sim.remove_joint(j);
        }
        sim.remove(self.koerper);
    }

    /// its frame: the lorry's own, were both in line
    pub fn lage(&self, sim: &Simulation) -> Option<Iso> {
        let i = sim.iso(self.koerper)?;
        Some(Iso::new(i.transform_point(-MITTE), i.rot))
    }

    /// before the step: its six wheels.  `tritt`: the lorry's brake (0 .. 1), `griff` what the ground lets tyres hold; `ruht`: nobody drives, it is held;
    /// `gas`: how far the pedal is down (backwards: < 0)
    pub fn tick(&mut self, sim: &mut Simulation, [tritt, gas]: [f64; 2], griff: f64, ruht: bool) {
        let (Some(l), Some((v, _))) = (self.lage(sim), sim.velocity(self.koerper)) else { return };
        let (hoch, vorn, quer) = (l.rot.rotate(Vec3::Y), l.rot.rotate(Vec3::Z), l.rot.rotate(Vec3::X));
        // (next to nothing of its weight lies on the pin)
        let teil = 0.986 * MASSE / 6.0;
        let feder = teil * 9.81 / RUHE;
        let daempfer = 1.1 * sqrt(feder * teil);
        let filter = Filter::mask(EBENE_WELT | EBENE_TUER | EBENE_DECK).excluding(self.koerper);
        let schub = gas * (9.81 * vorn.y * gas.signum()).clamp(0.0, TRAEGT * HAELT * griff * 9.81) * teil * DT;
        let mut stoesse = [(Vec3::ZERO, Vec3::ZERO); 6];
        for (n, hub) in self.hub.iter_mut().enumerate() {
            let (x, z) = (if n % 2 == 0 { SPUR } else { -SPUR }, ACHSEN[n / 2]);
            let von = l.transform_point(Vec3::new(x, RAD + 0.55, z));
            let lang = RAD + 0.55 + AUS;
            let druck = sim.world().ray_cast(von, -hoch, lang, &filter).map(|(_, h)| RAD + 0.55 - h.t);
            let soll = druck.map_or(-AUS, |d| clamp(d, -AUS, EIN));
            *hub = crate::panzer::hin(*hub, soll, 1.8 * DT);
            let Some(d) = druck.filter(|d| d + RUHE > 0.0) else { continue };
            let p = l.transform_point(Vec3::new(x, d, z));
            let vp = sim.velocity_at(self.koerper, p).unwrap_or(Vec3::ZERO);
            let mut kraft = feder * (d.min(EIN) + RUHE) - daempfer * vp.dot(hoch);
            if d > EIN {
                kraft += 4.0 * feder * (d - EIN);
            }
            let grenze = clamp(kraft, 0.0, 8.0 * teil * 9.81) * DT;
            let haelt = HAELT * griff * grenze;
            let jq = clamp(-(vp.dot(quer) - 9.81 * DT * quer.y) * teil * 0.55, -haelt, haelt);
            let bremst = if ruht { haelt } else { (BREMSE * tritt * teil * DT).min(0.9 * haelt) };
            let roll = 0.10 * teil * DT;
            let jl = clamp(-(vp.dot(vorn) - 9.81 * DT * vorn.y) * teil * 0.7, -(bremst + roll), bremst + roll);
            // (across it pulls nearer to its weight, or it would fall over in every bend: fahrwerk.rs)
            stoesse[n] = (hoch * grenze + vorn * (jl + schub) + quer * jq, p + hoch * 0.45);
        }
        for (j, p) in stoesse {
            sim.apply_impulse(self.koerper, j, p);
        }
        self.weg += v.dot(vorn) * DT;
    }
}

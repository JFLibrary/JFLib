// wasser -- (Munster, water) what water does to a body: buoyancy from the room it takes up, drag, the current.  Whatever floats, wades or
// sinks uses it: vehicles, pontoons, loads.
//
//   Gewaesser   where water can stand, how high, how it flows, the ground under it (munster::Gelaende, munster::Karte, a basin in a test)
//   Rumpf       the hull that takes up room: a few boxes in the body's own frame, how much of each is tight, how far it is flooded
//   wirken      once per tick, before the physics' step: buoyancy, damping, drag and the current as forces on the body -> Nass
//   Angaben     what a vehicle's measures say about water (WASSER in its *_masse.jfs, content/fahrzeuge/FAHRZEUG.md)
//
// The hull is cut into cells of about a metre; each pushes at its own place as far as it is under water, so a load on one end presses that
// end down and a hull heels until weight and buoyancy stand over each other.  Only physics::math: the same on every machine.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use physics::math::{clamp, max};
use physics::{BodyId, Iso, Simulation, Vec3};

use crate::daten::Daten;

/// a cubic metre of water (kg), what pulls it down (m/s²)
pub const DICHTE: f64 = 1000.0;
pub const FALL: f64 = 9.81;
/// a cubic metre of steel (kg): the room a flooded hull still takes up
pub const STAHL: f64 = 7850.0;

/// where water stands and how it flows
pub trait Gewaesser {
    /// the level where water can stand (the ground may lie higher), None: no water there
    fn spiegel(&self, x: f64, z: f64) -> Option<f64>;
    /// the same for something at that place, how high it is included: in a tunnel the brook on the mountain over it is not there
    fn spiegel_an(&self, p: Vec3) -> Option<f64> {
        self.spiegel(p.x, p.z)
    }
    /// how fast it flows (m/s, x and z)
    fn stroemung(&self, x: f64, z: f64) -> [f64; 2];
    /// the ground's height
    fn grund(&self, x: f64, z: f64) -> f64;
    /// how deep it is there
    fn tiefe(&self, x: f64, z: f64) -> f64 {
        self.spiegel(x, z).map_or(0.0, |s| max(s - self.grund(x, z), 0.0))
    }
}

/// a box that takes up room: its middle and half its size in the body's frame, how much of it is tight (0 .. 1)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kasten {
    pub mitte: Vec3,
    pub halb: Vec3,
    pub dicht: f64,
}

impl Kasten {
    /// from two corners
    pub fn ecken(a: Vec3, b: Vec3, dicht: f64) -> Kasten {
        Kasten { mitte: (a + b) * 0.5, halb: ((b - a) * 0.5).abs(), dicht: clamp(dicht, 0.0, 1.0) }
    }

    /// the room it takes up (m³)
    pub fn raum(&self) -> f64 {
        8.0 * self.halb.x * self.halb.y * self.halb.z * self.dicht
    }
}

/// what of a body takes up water's room
#[derive(Clone, Debug, PartialEq)]
pub struct Rumpf {
    pub kaesten: Vec<Kasten>,
    /// how far it is flooded: 0 dry .. 1 full
    pub voll: f64,
    /// of its tight room what is solid and takes up room flooded too (0 .. 1; `aus_stahl` works it out)
    pub fest: f64,
    /// how much harder than a hull with a bow the water holds it back ahead (1; a vehicle that pushes a wall of water before it: 3)
    pub stumpf: f64,
}

impl Rumpf {
    pub fn neu(kaesten: Vec<Kasten>) -> Rumpf {
        Rumpf { kaesten, voll: 0.0, fest: 0.0, stumpf: 1.0 }
    }

    /// the same with so much of it solid as a mass (kg) of steel takes up
    pub fn aus_stahl(mut self, masse: f64) -> Rumpf {
        self.fest = clamp(masse / STAHL / max(self.raum(), 1e-6), 0.0, 1.0);
        self
    }

    /// the room it takes up dry (m³)
    pub fn raum(&self) -> f64 {
        self.kaesten.iter().map(Kasten::raum).sum()
    }

    /// what it can carry as it is now, its own weight with it (kg)
    pub fn traegt(&self) -> f64 {
        DICHTE * self.raum() * self.anteil()
    }

    /// `menge` m³ of water run into it (less than 0: it is pumped out)
    pub fn laeuft_voll(&mut self, menge: f64) {
        self.voll = clamp(self.voll + menge / max(self.raum(), 1e-6), 0.0, 1.0);
    }

    fn anteil(&self) -> f64 {
        1.0 - self.voll * (1.0 - self.fest)
    }
}

/// how a body stands in the water after a tick
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Nass {
    /// how much of its room is under water (0 .. 1), what that water weighs (kg)
    pub teil: f64,
    pub verdraengt: f64,
    /// the level there; the middle of what is under water (world)
    pub spiegel: f64,
    pub mitte: Vec3,
    /// how fast it goes through the water (its middle, world)
    pub fahrt: Vec3,
}

/// the drag of a hull's sides: to the side, up and down, ahead; what its waves take out of its motion (1/s, of the water it pushes away)
pub(crate) const WIDERSTAND: [f64; 3] = [1.1, 1.3, 0.42];
pub(crate) const WELLEN: [f64; 3] = [0.16, 1.5, 0.05];

/// what the water does to a body in this tick.  `rahmen`: where the hull's frame lies in the body's (a vehicle's body has its origin at
/// Bauart::mitte: pass -mitte; a pontoon: zero).  -> None: it touches no water.  Before `Simulation::step`, once per tick of `dt` seconds
pub fn wirken(sim: &mut Simulation, id: BodyId, rahmen: Vec3, rumpf: &Rumpf, w: &dyn Gewaesser, dt: f64) -> Option<Nass> {
    let iso = sim.iso(id)?;
    let l = Iso::new(iso.transform_point(rahmen), iso.rot);
    // ---- nowhere near the water: its corners say so
    let (a, b) = rumpf.kaesten.iter().fold((Vec3::splat(f64::INFINITY), Vec3::splat(f64::NEG_INFINITY)), |(a, b), k| (a.min(k.mitte - k.halb), b.max(k.mitte + k.halb)));
    if !a.is_finite() || !b.is_finite() {
        return None;
    }
    let trocken = |p: Vec3| w.spiegel_an(p).is_none();
    let ecke = |x: f64, y: f64, z: f64| l.transform_point(Vec3::new(x, y, z));
    let m = (a + b) * 0.5;
    if trocken(ecke(m.x, m.y, m.z)) && [(a.x, a.z), (a.x, b.z), (b.x, a.z), (b.x, b.z)].into_iter().all(|(x, z)| trocken(ecke(x, m.y, z))) {
        return None;
    }
    let achsen = [l.transform_vector(Vec3::X), l.transform_vector(Vec3::Y), l.transform_vector(Vec3::Z)];
    // ---- the cells: how far each is under water
    struct Zelle {
        ort: Vec3,
        /// the water it pushes away (kg), how much of it is under water
        kg: f64,
        unter: f64,
        /// its share of the box's three sides (m²)
        flaeche: [f64; 3],
        fluss: [f64; 2],
    }
    let mut zellen: Vec<Zelle> = Vec::new();
    let (mut nass, mut alles) = (0.0, 0.0);
    let mut mitte = Vec3::ZERO;
    let mut spiegel = 0.0;
    for k in &rumpf.kaesten {
        let n = [zahl(k.halb.x, 1.0), zahl(k.halb.y, 0.7), zahl(k.halb.z, 1.0)];
        let h = Vec3::new(k.halb.x / n[0] as f64, k.halb.y / n[1] as f64, k.halb.z / n[2] as f64);
        // (half a cell's height as it lies)
        let hoch = max(achsen[0].y.abs() * h.x + achsen[1].y.abs() * h.y + achsen[2].y.abs() * h.z, 1e-6);
        let raum = 8.0 * h.x * h.y * h.z * k.dicht;
        alles += k.raum();
        for ix in 0..n[0] {
            for iz in 0..n[2] {
                let (x, z) = (k.mitte.x - k.halb.x + h.x * (2 * ix + 1) as f64, k.mitte.z - k.halb.z + h.z * (2 * iz + 1) as f64);
                // (a column has one level: asked once)
                let saeule = l.transform_point(Vec3::new(x, k.mitte.y, z));
                let Some(s) = w.spiegel_an(saeule) else { continue };
                let mut fluss = None;
                for iy in 0..n[1] {
                    let ort = l.transform_point(Vec3::new(x, k.mitte.y - k.halb.y + h.y * (2 * iy + 1) as f64, z));
                    let unter = clamp((s - (ort.y - hoch)) / (2.0 * hoch), 0.0, 1.0);
                    if unter <= 0.0 {
                        continue;
                    }
                    let fluss = *fluss.get_or_insert_with(|| w.stroemung(saeule.x, saeule.z));
                    // (its middle: that of the part under water)
                    let ort = ort - Vec3::new(0.0, hoch * (1.0 - unter), 0.0);
                    let teil = raum * unter;
                    nass += teil;
                    mitte += ort * teil;
                    spiegel += s * teil;
                    let f = |hoch: f64, breit: f64, lang: usize| 4.0 * hoch * breit / lang as f64;
                    zellen.push(Zelle { ort, kg: DICHTE * raum, unter, flaeche: [f(h.y, h.z, n[0]), f(h.x, h.z, n[1]), f(h.x, h.y, n[2])], fluss });
                }
            }
        }
    }
    if zellen.is_empty() || nass <= 0.0 {
        return None;
    }
    let masse = sim.mass(id)?.mass;
    // ---- buoyancy and drag, each cell at its own place.  (No cell takes more out of the body's motion than its share: whatever the speed,
    // the water never throws it back)
    let anteil = rumpf.anteil();
    let hoechstens = 0.7 * masse / zellen.len() as f64;
    let mut kraft: Vec<(Vec3, Vec3)> = Vec::with_capacity(zellen.len());
    for z in &zellen {
        let v = sim.velocity_at(id, z.ort)? - Vec3::new(z.fluss[0], 0.0, z.fluss[1]);
        let mut j = Vec3::new(0.0, z.kg * z.unter * anteil * FALL * dt, 0.0);
        for (i, a) in achsen.iter().enumerate() {
            let q = v.dot(*a);
            let zieht = (0.5 * DICHTE * WIDERSTAND[i] * if i == 2 { rumpf.stumpf } else { 1.0 } * z.flaeche[i] * z.unter * q.abs() + WELLEN[i] * z.kg * z.unter) * dt;
            j += *a * (-q * clamp(zieht, 0.0, hoechstens));
        }
        kraft.push((j, z.ort));
    }
    for (j, ort) in kraft {
        // (as a force: spread over the step's substeps like the weight it carries)
        sim.apply_force(id, j * (1.0 / dt), ort);
    }
    let mitte = mitte * (1.0 / nass);
    let f = w.stroemung(mitte.x, mitte.z);
    let fahrt = sim.velocity_at(id, mitte)? - Vec3::new(f[0], 0.0, f[1]);
    Some(Nass { teil: nass / max(alles, 1e-9), verdraengt: DICHTE * nass * anteil, spiegel: spiegel / nass, mitte, fahrt })
}

/// into how many cells of about `gross` metres half a length goes
fn zahl(halb: f64, gross: f64) -> usize {
    let n = (2.0 * halb / gross + 0.999) as usize;
    n.clamp(1, 16)
}

// ---- what a vehicle's measures say

/// what drives a vehicle that swims
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Schub {
    Schraube,
    Strahl,
    Kette,
}

/// WASSER in a vehicle's *_masse.jfs
#[derive(Clone, Debug, PartialEq)]
pub struct Angaben {
    /// so deep it drives through water (m over the ground it stands on); deeper it floods
    pub watet: f64,
    /// a hull that carries it: its boxes in the model's frame; empty: it does not swim
    pub rumpf: Vec<Kasten>,
    pub schub: Schub,
    /// how fast it swims (m/s) ahead and back
    pub tempo: [f64; 2],
    /// (schwimmen.rs) where it pushes (none: at its tracks), where the bilge pumps' pipes end, the driver's eye when his head is out of the
    /// hatch because the vane stands before his periscope
    pub punkte: Vec<Vec3>,
    pub lenz: Vec<Vec3>,
    pub auge: Option<Vec3>,
    /// what is dry inside, for the picture: from which z on, then at two heights [y, half as wide, up to which z]
    pub innen: Option<[[f64; 3]; 3]>,
}

impl Angaben {
    /// from its file, or what its kind and weight say: a main battle tank 1.2 m, a lighter track 1.0 m, a lorry 0.8 m, a light car 0.6 m
    pub fn lesen(d: &Daten, kette: bool, faehrt: bool, masse: f64) -> Result<Angaben, String> {
        let watet = match (kette, faehrt) {
            (true, _) if masse > 30000.0 => 1.2,
            (true, _) => 1.0,
            (_, true) if masse > 5500.0 => 0.8,
            _ => 0.6,
        };
        let mut a = Angaben { watet, rumpf: Vec::new(), schub: if kette { Schub::Kette } else { Schub::Schraube }, tempo: [2.2, 1.0], punkte: Vec::new(), lenz: Vec::new(), auge: None, innen: None };
        let Some(w) = d.get("WASSER") else { return Ok(a) };
        if let Some(v) = w.get("watet") {
            a.watet = v.zahl().filter(|v| (0.1..12.0).contains(v)).ok_or("WASSER: watet: eine Tiefe in m erwartet")?;
        }
        for q in w.get("rumpf").and_then(|v| v.liste()).unwrap_or(&[]) {
            // ([x0, y0, z0, x1, y1, z1] or with how much of it is tight)
            let (q, dicht) = match (q.zahlen::<6>(), q.zahlen::<7>()) {
                (Some(q), _) => (q, 1.0),
                (_, Some(q)) => ([q[0], q[1], q[2], q[3], q[4], q[5]], q[6]),
                _ => return Err(String::from("WASSER: rumpf: [x0, y0, z0, x1, y1, z1] oder dazu, wie viel davon dicht ist")),
            };
            if !(q[0] < q[3] && q[1] < q[4] && q[2] < q[5] && dicht > 0.0 && dicht <= 1.0) {
                return Err(format!("WASSER: rumpf: {q:?}: die Ecken sind vertauscht"));
            }
            a.rumpf.push(Kasten::ecken(Vec3::new(q[0], q[1], q[2]), Vec3::new(q[3], q[4], q[5]), dicht));
        }
        a.schub = match w.get("antrieb").and_then(|v| v.text()) {
            None => a.schub,
            Some("schraube") => Schub::Schraube,
            Some("strahl") => Schub::Strahl,
            Some("kette") => Schub::Kette,
            Some(x) => return Err(format!("WASSER: antrieb: {x}")),
        };
        if let Some(v) = w.get("tempo") {
            a.tempo = v.zahlen::<2>().or(v.zahl().map(|v| [v, 0.45 * v])).filter(|t| t[0] > 0.0 && t[1] >= 0.0).ok_or("WASSER: tempo: m/s vor, zurück erwartet")?;
        }
        let ort = |v: &crate::daten::Wert| v.zahlen::<3>().map(|q| Vec3::new(q[0], q[1], q[2]));
        for (name, liste) in [("schub", &mut a.punkte), ("lenz", &mut a.lenz)] {
            for q in w.get(name).and_then(|v| v.liste()).unwrap_or(&[]) {
                liste.push(ort(q).ok_or_else(|| format!("WASSER: {name}: Orte [x, y, z] erwartet"))?);
            }
        }
        if let Some(v) = w.get("auge") {
            a.auge = Some(ort(v).ok_or("WASSER: auge: [x, y, z] erwartet")?);
        }
        if let Some(v) = w.get("innen") {
            let q: Vec<[f64; 3]> = v.liste().unwrap_or(&[]).iter().filter_map(|v| v.zahlen::<3>()).collect();
            a.innen = Some(<[[f64; 3]; 3]>::try_from(q).ok().filter(|q| q[1][0] < q[2][0] && q[1][1] > 0.0 && q[1][2] > q[0][0]).ok_or("WASSER: innen: [[von z, 0, 0], [y, halbe Breite, bis z], [y, halbe Breite, bis z]] erwartet")?);
        }
        Ok(a)
    }

    pub fn schwimmt(&self) -> bool {
        !self.rumpf.is_empty()
    }
}

/// the hull of a vehicle: that of its measures, or for one that does not swim its box, so far tight that it gets lighter in deep water
/// but always sinks
pub fn rumpf(a: &Angaben, mitte: Vec3, halb: Vec3, masse: f64) -> Rumpf {
    if a.schwimmt() {
        return Rumpf::neu(a.rumpf.clone()).aus_stahl(masse);
    }
    let raum = 8.0 * halb.x * halb.y * halb.z;
    let dicht = clamp(0.55 * masse / (DICHTE * max(raum, 1e-6)), 0.02, 0.8);
    Rumpf { stumpf: 3.0, ..Rumpf::neu(alloc::vec![Kasten { mitte, halb, dicht }]).aus_stahl(masse) }
}

// bauart -- (Munster) the kinds of vehicles: what the models' files say of them (content/fahrzeuge/NAME_masse.jfs, NAME_panzerung.jfs;
// PANZER.md and FAHRZEUG.md explain both); which there are and what they can do: arten.rs
//
//   Bauart     its dimensions, its armour as convex bodies with a thickness for each face, the parts inside, its values
//   Koerper    a convex prism: strahl says where a ray goes in and out and through which plates
//   Modul      a box with something in it that can break
//
// The frames are the model's: the hull's (front +z, +x left, the ground at y = 0), the turret's on its ring, the gun's on its trunnions.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use physics::math::sqrt;
use physics::Vec3;

use crate::daten::{Daten, Wert};
pub use crate::arten::{Art, Stabil, Werte};

/// the most road wheels a side
pub const ACHSEN: usize = 8;

const GRAD: f64 = core::f64::consts::PI / 180.0;

/// which part of a tank something belongs to: it moves with it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gruppe {
    Wanne,
    Turm,
    Rohr,
}

/// a face of a body: its normal outwards, how far it is from the origin, its plate
#[derive(Clone, Copy, Debug)]
struct Flaeche {
    n: Vec3,
    d: f64,
    platte: usize,
}

/// a convex prism of armour
#[derive(Clone, Debug)]
pub struct Koerper {
    pub gruppe: Gruppe,
    flaechen: Vec<Flaeche>,
    /// the plates: their names, their thickness (mm)
    pub platten: Vec<(String, f64)>,
    /// a box around it
    pub lo: Vec3,
    pub hi: Vec3,
}

/// a ray's way through a body: where it goes in and out, by which plates, the normal where it goes in
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Durchgang {
    pub ein: f64,
    pub aus: f64,
    pub platte: usize,
    pub hinten: usize,
    pub normal: Vec3,
}

impl Koerper {
    /// (a ray that begins inside goes in at 0)
    pub fn strahl(&self, o: Vec3, d: Vec3) -> Option<Durchgang> {
        let (mut ein, mut aus) = (0.0f64, f64::INFINITY);
        let (mut platte, mut hinten) = (0, 0);
        let mut normal = -d;
        for f in &self.flaechen {
            let (nd, no) = (f.n.dot(d), f.d - f.n.dot(o));
            if nd.abs() < 1e-12 {
                if no < 0.0 {
                    return None;
                }
                continue;
            }
            let t = no / nd;
            if nd < 0.0 {
                if t > ein {
                    (ein, platte, normal) = (t, f.platte, f.n);
                }
            } else if t < aus {
                (aus, hinten) = (t, f.platte);
            }
        }
        (ein <= aus).then_some(Durchgang { ein, aus, platte, hinten, normal })
    }

    pub fn drin(&self, p: Vec3) -> bool {
        self.flaechen.iter().all(|f| f.n.dot(p) <= f.d + 1e-9)
    }
}

/// something inside that breaks
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Teil {
    Motor,
    Getriebe,
    Tank,
    /// `true`: behind doors, under a roof that blows off
    Munition(bool),
    Turmkranz,
    Geschuetz,
    Optik,
    /// a helicopter's: the main rotor's head, the tail rotor with its shaft, a seat
    Rotor,
    Heckrotor,
    Cockpit,
    /// an aircraft's: a wing (left or right by its place), the surfaces that steer it
    Fluegel,
    Ruder,
}

impl Teil {
    /// the German key of its name
    pub fn name(self) -> &'static str {
        match self {
            Teil::Motor => "Motor",
            Teil::Getriebe => "Getriebe",
            Teil::Tank => "Kraftstofftank",
            Teil::Munition(_) => "Munition",
            Teil::Turmkranz => "Turmdrehkranz",
            Teil::Geschuetz => "Kanone",
            Teil::Optik => "Zieloptik",
            Teil::Rotor => "Rotorkopf",
            Teil::Heckrotor => "Heckrotor",
            Teil::Cockpit => "Cockpit",
            Teil::Fluegel => "Tragfläche",
            Teil::Ruder => "Ruder",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Modul {
    pub teil: Teil,
    pub gruppe: Gruppe,
    pub lo: Vec3,
    pub hi: Vec3,
}

/// what carries it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Antrieb {
    Kette,
    Rad,
    Luft,
}

/// what a part that moves on a joint hangs on
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum An {
    /// the hull, a helicopter's fuselage
    Wanne,
    Turm,
    Rohr,
    /// another joint (its number in Bauart::gelenke)
    Gelenk(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bewegung {
    Dreh,
    Schub,
    /// it turns without an end (a radar)
    Dauer,
}

/// who moves a joint
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nutzen {
    /// doors, the ramp, a tarpaulin, a side board, hatches, a canopy: open and shut with one key
    Auf,
    /// the working place: shovel, excavator, crane, winch, bridge
    Arm,
    Werfer,
    Radar,
    Fahrwerk,
    Rohrstuetze,
    /// a gun's spade or legs: on the ground while the manned vehicle stands, up as soon as it drives
    Sporn,
    /// a bridge going out (Bauart::legen_reihe)
    Legen,
    /// a trailer (anhaenger.rs): from its way to its place and back, a leg that comes down to the ground, the small wheel it stands on alone
    Spreizen,
    Senken,
    Stuetzrad,
    /// an aircraft's surfaces, its gear with its doors: jet.rs says where they stand
    Jet,
    /// it goes along with another one (Gelenk::wie)
    Mit,
    /// a clearing line's launcher, its rocket, its folded line (raeumschnur.rs)
    Schnur,
    /// a crane's outriggers, its boom's sections, its hook: kran.rs says where they stand
    Kran,
    /// a beacon's mirror: it runs while the beacons are on
    Leuchte,
    /// a low-loader's ramps and their feet (tieflader.rs)
    Auffahrt,
    /// an observation head's mast, the head on it (mast.rs)
    Mast,
    Kopf,
    /// a floating bridge's: floats, ramps, the crane that lays them, bolts, jets (schwimmbruecke.rs)
    Ponton,
    /// (schwimmen.rs) out while the vehicle is made ready to swim: the trim vane, the bilge pumps' pipes; its screws, turned by the drive in the
    /// water; what steers there: rudders, screws in their rings, the flaps behind a jet
    Schwimmen,
    Propeller,
    Ruder,
    /// a hook lorry's arm, a container lifter's frame: hakenlader.rs, containerheber.rs say where they stand
    Haken,
    /// a recovery lorry's lift arm: abschleppen.rs says where it stands
    Hubarm,
}

/// a part that moves on a joint (FAHRZEUG.md)
#[derive(Clone, Debug)]
pub struct Gelenk {
    pub name: String,
    pub an: An,
    pub ort: Vec3,
    pub achse: Vec3,
    pub art: Bewegung,
    /// its stops and how it stands while the vehicle drives (radians or metres), how fast it goes
    pub von: f64,
    pub bis: f64,
    pub ruhe: f64,
    pub tempo: f64,
    pub nutzen: Nutzen,
    /// a crane's hook: it hangs plumb from where it begins, on ropes at these places [x, z]
    pub lot: bool,
    pub hubseil: Vec<[f64; 2]>,
    /// it opens only when everything else is open, and shuts before the rest (a ramp behind a nose door)
    pub folgt: bool,
    /// it stands as this one stands (the inner mast with the forks' carriage)
    pub wie: Option<usize>,
}

/// a forklift's forks in the frame of the joint they hang on, as they lie on the ground: the top of the tines, how thick they are, where they
/// begin and end (z), half their width; the joints that lift and that set them apart; what they lift (kg) with its weight so far ahead of their back
#[derive(Clone, Debug, PartialEq)]
pub struct Gabel {
    pub an: usize,
    pub hub: usize,
    pub zinken: [usize; 2],
    pub oben: f64,
    pub dick: f64,
    pub von: f64,
    pub bis: f64,
    pub halb: f64,
    pub traegt: f64,
    pub weit: f64,
    /// how high the inner mast's head is over its own frame
    pub kopf: f64,
}

impl Gabel {
    fn lesen(g: &Wert, gelenke: &[Gelenk]) -> Result<Gabel, String> {
        let z = |n: &str| g.get(n).and_then(|v| v.zahl()).ok_or_else(|| format!("GABEL: {n} fehlt"));
        let k = |n: &str| gelenke.iter().position(|g| g.name == n).ok_or_else(|| format!("GABEL: das Gelenk {n} gibt es nicht"));
        Ok(Gabel { an: k("seitenschub")?, hub: k("heben")?, zinken: [k("zinken links")?, k("zinken rechts")?], oben: z("oben")?, dick: z("dick")?, von: z("von")?, bis: z("bis")?, halb: z("halb")?, traegt: z("traegt")?, weit: z("weit")?, kopf: z("kopf")? })
    }
}

/// a lorry's bed (LADEFLAECHE): how high, from z to z, half its width; its tarpaulin pushed together to the front: where that ends, how high the
/// rails lie on which it runs (0: it has none, the bed is open)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lkwbett {
    pub bett: [f64; 4],
    pub frei: f64,
    pub schiene: f64,
}

/// what only a helicopter has
#[derive(Clone, Debug)]
pub struct Luftteile {
    /// the main rotor's hub, its radius, the way it turns (1 anticlockwise from above), the mast's lean forward (radians)
    pub rotor: Vec3,
    pub rotor_r: f64,
    pub sinn: f64,
    pub neigung: f64,
    /// the lower one of two that turn against each other
    pub rotor_2: Option<Vec3>,
    pub heckrotor: Option<Vec3>,
    pub heckrotor_r: f64,
    /// how far its axle is tilted (its upper end to the left)
    pub heckrotor_neigung: f64,
    pub pilot: Vec3,
    /// how far the pilot bends forward (m) for the sine of how far the nose is down (flug::pilotenauge)
    pub kopf_vor: f64,
    pub schuetze: Vec3,
    /// the rocket pods: the front of each, how many are in it
    pub behaelter: Vec<(Vec3, u32)>,
    pub triebwerk: Vec<Vec3>,
    pub heck_mitte: Vec3,
    pub heck_halb: Vec3,
    /// the tail that breaks off when it blows up: its box as the burnt wreck's model has it lying (WRACK_HECK; the tail's own without)
    pub wrack_mitte: Vec3,
    pub wrack_halb: Vec3,
    /// the radius of the second kind of wheel
    pub rolle_r_b: f64,
    /// so far it lets itself down on its legs while it is loaded (m)
    pub kniet: f64,
    /// it has wings instead of a rotor (jet.rs)
    pub jet: Option<crate::jet::Jetteile>,
    /// desks in its cabin (pegasus.rs)
    pub zentrale: Option<crate::pegasus::Zentrale>,
}

#[derive(Clone, Debug)]
pub struct Bauart {
    pub art: Art,
    pub w: Werte,
    pub antrieb: Antrieb,
    // ---- the running gear, one side
    pub achsen: Vec<f64>,
    /// how many of them a picture shows (a helicopter's folding gear is made of joints), which wheel is on each axle: 0 "a", 1 "b"
    pub raeder: usize,
    pub rad: Vec<u8>,
    pub rolle_r: f64,
    pub rolle_y: f64,
    pub aus: f64,
    pub ein: f64,
    pub spur: f64,
    pub arm: f64,
    pub arm_x: f64,
    pub arm_y: f64,
    /// per axle: 1 its arm trails, -1 it leads; the right side the other way round
    pub arm_nach: Vec<f64>,
    pub arm_gegen: bool,
    // ---- wheels: per axle how far from the middle, its share of the steering, whether the motor turns it; the full lock (radians)
    pub spur_je: Vec<f64>,
    pub lenken: Vec<f64>,
    /// axles that steer against the front ones do so up to the first speed, from the second on they stand straight (m/s; none: at any speed)
    pub gegen_bis: Option<[f64; 2]>,
    pub getrieben: Vec<bool>,
    pub einschlag: f64,
    // ---- the track
    pub glieder: usize,
    pub teilung: f64,
    pub breite: f64,
    pub bolzen_y: f64,
    pub auf_rolle: f64,
    pub durchhang: f64,
    pub zaehne: f64,
    pub trieb: [f64; 2],
    pub leit: [f64; 2],
    pub leit_r: f64,
    pub stuetz: Vec<[f64; 3]>,
    // ---- the hull, the turret, the gun
    pub dach: f64,
    pub turm_x: f64,
    pub turm_z: f64,
    pub zapfen: [f64; 2],
    pub muendung: f64,
    /// every muzzle in the gun's frame
    pub muendungen: Vec<Vec3>,
    pub ruecklauf: f64,
    pub kuppel: [f64; 2],
    pub kuppel_y: f64,
    /// the commander's hatch is in the hull's roof beside a weapon station and does not turn with it
    pub luke_fest: bool,
    /// the lid: its hinge in the turret, where it points shut (radians about y), how far it opens
    pub luke: (Vec3, f64, f64),
    pub antennen: Vec<Vec3>,
    pub antennen_am_turm: bool,
    pub sehschlitz: Vec3,
    /// (sicht.rs) through what its driver and its gunner look, where the measures say it
    pub sichten: (Option<crate::sicht::Fahrersicht>, Option<crate::sicht::Zielart>),
    /// (sicht.rs) what its own hull leaves its gun free
    pub schussfeld: Vec<[f64; 2]>,
    pub optik: Vec3,
    pub turm_mg: Vec3,
    pub bug_mg: Option<Vec3>,
    /// the boxes it bumps with: the middle, half the size
    pub mitte: Vec3,
    pub halb: Vec3,
    pub turm_mitte: Vec3,
    pub turm_halb: Vec3,
    // ---- what moves besides, the guided missiles and what they hang on, the smoke launchers (place, yaw, height), who one sees sitting
    pub gelenke: Vec<Gelenk>,
    pub raketen: Vec<Vec3>,
    pub raketen_an: An,
    pub nebel: Vec<(Vec3, f64, f64)>,
    /// they sit on the hull and do not turn with the turret (NEBEL_AN: "wanne")
    pub nebel_fest: bool,
    pub insassen: Vec<(Vec3, f64)>,
    /// the eyes of somebody who stands in it and looks round (BEOBACHTER; panzer.rs: Platz::Beobachter)
    pub beobachter: Option<Vec3>,
    /// an observation head on a mast (MAST_AUGE: its eye): the observer looks through it (mast.rs)
    pub mast: Option<crate::mast::Technik>,
    /// where a recovery vehicle's rope comes out
    pub seil: Option<Vec3>,
    /// what moves earth: the joint, the middle of its edge in that joint's frame, how wide it is, a blade (else a bucket)
    pub werkzeuge: Vec<(usize, Vec3, f64, bool)>,
    /// a bridge layer's bridge: half its width, the line of its roadway from the front to the back [z, y] in the frame of a joint, that joint
    pub bruecke: Option<(f64, Vec<[f64; 2]>, usize)>,
    /// the pin a trailer's eye hangs on; what only a trailer has
    pub haken: Option<Vec3>,
    pub gezogen: Option<crate::anhaenger::Gezogen>,
    /// (tieflader.rs) the pin is a saddle, or goes on one: only such two go together; where its winches' ropes leave the tractor; the
    /// low-loader's deck, ramps and eyes
    pub sattel: bool,
    pub winden: Vec<Vec3>,
    pub tiefbett: Option<crate::tieflader::Tiefbett>,
    /// the kind of the rear car that belongs to it (glied.rs)
    pub glied: Option<Art>,
    /// a forklift's forks; a trailer's bed for pallets: how high, from z to z, half its width
    pub gabel: Option<Gabel>,
    /// an engineers' tank's clearing lines: its launchers (raeumschnur.rs)
    pub schnur: Vec<crate::raeumschnur::Werfer>,
    pub pritsche: Option<[f64; 4]>,
    /// a lorry's bed, open to a crane while its sides and its tarpaulin are; a crane's own numbers (kran.rs)
    pub lkwbett: Option<Lkwbett>,
    /// (sanitaet.rs) an ambulance's blue lights, its stretcher
    pub sanitaet: Option<crate::sanitaet::Ausbau>,
    pub kran: Option<crate::kran::Kranbau>,
    /// where a man puts boxes (LADEFLAECHE: drohnenkiste.rs)
    pub ladeflaeche: Option<crate::drohnenkiste::Ladeflaeche>,
    /// (wasser.rs) how deep it wades, what swims of it
    pub wasser: crate::wasser::Angaben,
    /// (schwimmbruecke.rs) a link of a floating bridge
    pub ponton: Option<crate::schwimmbruecke::Angaben>,
    /// it carries a link of a floating bridge (faltbruecke.rs)
    pub ladegestell: Option<crate::faltbruecke::Ladegestell>,
    /// where a container's or a rack's underside lies locked on it: how high, its middle's z (container.rs); the arm that brings one there
    pub auflage: Option<[f64; 2]>,
    pub hakenarm: Option<crate::hakenlader::Hakenarm>,
    /// boom and frame that lift containers (GREIFER: containerheber.rs)
    pub greifer: Option<crate::containerheber::Greifbau>,
    /// rams that follow what they push (zylinder.rs)
    pub zylinder: Vec<crate::zylinder::Zylinder>,
    /// a recovery lorry's lift arm (abschleppen.rs)
    pub hubarm: Option<crate::abschleppen::Hubbau>,
    pub luft: Option<Luftteile>,
    /// (gefahren.rs) a civil car: what the army's files do not tell, how it drives
    pub zivil: Option<crate::gefahren::Zivilbau>,
    // ---- the armour, the parts inside, a box around each track (its group is the hull's; left, right)
    pub koerper: Vec<Koerper>,
    pub module: Vec<Modul>,
    pub ketten: Vec<Koerper>,
    /// how thick its plates are in the middle (mm): what a blast beside it has to get through
    pub haut: f64,
    /// its springs: the strength, the damping, how far the weight presses them in
    pub feder: f64,
    /// what each axle's springs carry of it (a car's heavier end has the stiffer ones: it stands level)
    pub feder_je: [f64; ACHSEN],
    pub daempfer: f64,
    pub ruhe: f64,
}

fn v3(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

/// a prism from its outline; `zy`: the outline in [z, y] from x = von to x = bis, else in [x, z] from y = von to y = bis
fn prisma(gruppe: Gruppe, zy: bool, p: &[[f64; 2]], von: f64, bis: f64, platten: Vec<(String, f64)>, stirn: [usize; 2]) -> Result<Koerper, String> {
    if p.len() < 3 {
        return Err(String::from("ein Umriss braucht drei Punkte"));
    }
    let n = p.len();
    let flaeche: f64 = (0..n).map(|i| p[i][0] * p[(i + 1) % n][1] - p[(i + 1) % n][0] * p[i][1]).sum();
    let rund = if flaeche > 0.0 { 1.0 } else { -1.0 };
    let ort = |a: [f64; 2], q: f64| if zy { Vec3::new(q, a[1], a[0]) } else { Vec3::new(a[0], q, a[1]) };
    let achse = if zy { Vec3::X } else { Vec3::Y };
    let mut f = Vec::with_capacity(n + 2);
    for i in 0..n {
        let (a, b) = (p[i], p[(i + 1) % n]);
        let (d0, d1) = ((b[0] - a[0]) * rund, (b[1] - a[1]) * rund);
        let l = sqrt(d0 * d0 + d1 * d1);
        if l < 1e-6 {
            return Err(format!("zwei gleiche Punkte im Umriss: {a:?}"));
        }
        // (outwards is to the right of the way round)
        let m = ort([d1 / l, -d0 / l], 0.0);
        let d = m.dot(ort(a, 0.0));
        // convex: no point lies outside
        if p.iter().any(|&q| m.dot(ort(q, 0.0)) > d + 2e-3) {
            return Err(format!("der Umriss ist nicht konvex bei {a:?}"));
        }
        f.push(Flaeche { n: m, d, platte: i });
    }
    f.push(Flaeche { n: -achse, d: -von, platte: stirn[0] });
    f.push(Flaeche { n: achse, d: bis, platte: stirn[1] });
    let (mut lo, mut hi) = (ort(p[0], von), ort(p[0], bis));
    for &q in p {
        for e in [ort(q, von), ort(q, bis)] {
            lo = Vec3::new(lo.x.min(e.x), lo.y.min(e.y), lo.z.min(e.z));
            hi = Vec3::new(hi.x.max(e.x), hi.y.max(e.y), hi.z.max(e.z));
        }
    }
    Ok(Koerper { gruppe, flaechen: f, platten, lo, hi })
}

/// an aircraft's own numbers (FAHRZEUG.md: JET)
fn jetteile(j: &Wert) -> Result<crate::jet::Jetteile, String> {
    let z = |n: &str| j.get(n).and_then(|v| v.zahl()).ok_or_else(|| format!("JET: {n} fehlt"));
    let p = |n: &str| j.get(n).and_then(|v| v.zahlen::<3>()).map(v3).ok_or_else(|| format!("JET: {n}: [x, y, z] erwartet"));
    let duesen: Vec<Vec3> = j.get("duesen").and_then(|v| v.liste()).unwrap_or(&[]).iter().filter_map(|v| v.zahlen::<3>()).map(v3).collect();
    let mut lasten = Vec::new();
    for (i, l) in j.get("lasten").and_then(|v| v.liste()).unwrap_or(&[]).iter().enumerate() {
        let fehlt = |n: &str| format!("JET: lasten {i}: {n} fehlt");
        lasten.push(crate::jet::Last {
            waffe: l.get("waffe").and_then(|v| v.zahl()).ok_or_else(|| fehlt("waffe"))? as usize,
            ort: l.get("ort").and_then(|v| v.zahlen::<3>()).map(v3).ok_or_else(|| fehlt("ort"))?,
            gruppe: String::from(l.get("gruppe").and_then(|v| v.text()).ok_or_else(|| fehlt("gruppe"))?),
        });
    }
    if duesen.is_empty() {
        return Err(String::from("JET: duesen fehlt"));
    }
    Ok(crate::jet::Jetteile { duesen, duese_r: z("duese_r")?, blaetter: z("blaetter")? as usize, spitze: p("spitze")?, schirm: p("schirm")?, lasten })
}

impl Bauart {
    /// its hull is so high over the ground that a bridge's parapet does not stop it: its wheels have to (welt.rs, unter_dem_rad)
    pub fn ueber_bruestung(&self) -> bool {
        self.mitte.y - self.halb.y > 1.0
    }

    /// a trailer that carries (a bed with sides that fold down) instead of a gun
    pub fn lastanhaenger(&self) -> bool {
        self.gezogen.as_ref().is_some_and(|g| !g.glied) && self.w.waffen.is_empty() && self.ponton.is_none()
    }

    /// it swims with a drive, pumps and a vane of its own (schwimmen.rs); a floating bridge's link has all that in schwimmbruecke.rs
    pub fn schwimmer(&self) -> bool {
        self.wasser.schwimmt() && self.ponton.is_none()
    }

    /// a link of a floating bridge without an engine: nobody sits in it, a lorry carries it, a boat pushes it
    pub fn antriebslos(&self) -> bool {
        self.gezogen.is_some() && self.ponton.is_some()
    }

    /// the bed loads are held on: a trailer's, a lorry's
    pub fn bett(&self) -> Option<[f64; 4]> {
        self.pritsche.or(self.lkwbett.map(|l| l.bett))
    }

    /// the joints of a bridge in the order they go out (back in the other one): first what puts its pieces together, then what carries
    /// it, each in the list's order; the last one lets it down
    pub fn legen_reihe(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.gelenke.len()).filter(|&k| self.gelenke[k].nutzen == Nutzen::Legen).collect();
        v.sort_by_key(|&k| !self.teil_der_bruecke(k));
        v
    }

    /// whether a joint's group is a piece of the bridge it lays: what hangs on the bridge's frame (its frame itself where that is the bridge)
    pub fn teil_der_bruecke(&self, k: usize) -> bool {
        let Some((_, _, an)) = &self.bruecke else { return false };
        if k == *an {
            return self.gelenke[k].name == "bruecke";
        }
        let mut g = k;
        while let An::Gelenk(n) = self.gelenke[g].an {
            if n == *an {
                return true;
            }
            g = n;
        }
        false
    }

    /// the kind a file of the content describes
    pub fn lesen(art: Art) -> Result<Bauart, String> {
        let [masse, panzerung] = art.texte();
        Bauart::aus(art, masse, panzerung).map_err(|e| format!("{}: {e}", art.datei()))
    }

    /// all of them
    pub fn alle() -> Result<Vec<Arc<Bauart>>, String> {
        Art::ALLE.into_iter().map(|a| Bauart::lesen(a).map(Arc::new)).collect()
    }

    /// ... and after them the civil cars, each at its number (Art::nr); one nobody can drive has another's in its place
    pub fn mit_zivilen() -> Result<Vec<Arc<Bauart>>, String> {
        let mut v = Bauart::alle()?;
        for a in crate::autos::Wagenart::ALLE {
            v.push(if a.texte().is_some() { Arc::new(Bauart::lesen(Art::Zivil(a))?) } else { v[Art::ZAHL - 1].clone() });
        }
        Ok(v)
    }

    pub fn aus(art: Art, masse: &str, panzerung: &str) -> Result<Bauart, String> {
        let d = Daten::lesen(masse).map_err(|e| format!("die Maße: {e}"))?;
        let q = Daten::lesen(panzerung).map_err(|e| format!("die Panzerung: {e}"))?;
        let w = art.werte();
        let z = |n: &str| d.get(n).and_then(|v| v.zahl()).ok_or_else(|| format!("{n} fehlt oder ist keine Zahl"));
        let ja = |n: &str| match d.get(n) {
            Some(Wert::Bool(b)) => Ok(*b),
            _ => Err(format!("{n} fehlt oder ist nicht true/false")),
        };
        let l = |n: &str| d.get(n).and_then(|v| v.liste()).ok_or_else(|| format!("{n} fehlt oder ist keine Liste"));
        let z2 = |n: &str| d.get(n).and_then(|v| v.zahlen::<2>()).ok_or_else(|| format!("{n}: [a, b] erwartet"));
        let z3 = |n: &str| d.get(n).and_then(|v| v.zahlen::<3>()).map(v3).ok_or_else(|| format!("{n}: [x, y, z] erwartet"));
        let zahlen = |n: &str| -> Result<Vec<f64>, String> { l(n)?.iter().map(|v| v.zahl().ok_or_else(|| format!("{n}: nur Zahlen"))).collect() };
        // (a tank's file names no drive: a track)
        // (the rear one of two cars has tracks and an eye: glied.rs)
        let nachlaeufer = d.get("ANTRIEB").and_then(|v| v.text()) == Some("glied");
        let gezogen = nachlaeufer || d.get("ANTRIEB").and_then(|v| v.text()) == Some("gezogen");
        let antrieb = match d.get("ANTRIEB").and_then(|v| v.text()) {
            None | Some("kette" | "glied") => Antrieb::Kette,
            // (a trailer stands on wheels like the others, one axle may do)
            Some("rad" | "gezogen") => Antrieb::Rad,
            Some("luft") => Antrieb::Luft,
            Some(a) => return Err(format!("ANTRIEB: {a}")),
        };
        let kette = antrieb == Antrieb::Kette;
        let sonst = |n: &str, v: f64| d.get(n).and_then(|x| x.zahl()).unwrap_or(v);
        let mut achsen = zahlen("ACHSEN_Z")?;
        let arm_nach = if kette { zahlen("ARM_NACH")? } else { alloc::vec![1.0; achsen.len()] };
        let je = |n: &str, v: f64| -> Result<Vec<f64>, String> {
            if d.get(n).is_none() {
                return Ok(alloc::vec![v; achsen.len()]);
            }
            let l = zahlen(n)?;
            if l.len() == achsen.len() { Ok(l) } else { Err(format!("{n}: so viele wie Achsen")) }
        };
        // (an aircraft's wheels hang on its legs, which are joints)
        let raeder = if d.get("JET").is_some() { 0 } else { achsen.len() };
        // (what stands on two wheels in a row stands on four, each pair a hand and a half apart: it does not fall over)
        let (mut spur_je, mut lenken) = (je("SPUR_JE", sonst("SPUR", 0.0))?, je("LENKEN", 0.0)?);
        if art.wagen().is_some() && !kette {
            spur_je.iter_mut().for_each(|x| *x = x.max(crate::gefahren::SPUR_MIN));
        }
        let mut getrieben: Vec<bool> = je("ANGETRIEBEN", 1.0)?.into_iter().map(|v| v > 0.0).collect();
        let rad: Vec<u8> = l("ROLLEN_ART")?.iter().map(|v| u8::from(v.text() == Some("b"))).collect();
        if achsen.len() < (match antrieb { Antrieb::Kette => 3, Antrieb::Rad => if gezogen { 1 } else { 2 }, Antrieb::Luft => 0 }) || achsen.len() > ACHSEN || arm_nach.len() != achsen.len() || rad.len() != achsen.len() {
            return Err(String::from("ACHSEN_Z, ROLLEN_ART und ARM_NACH: drei bis acht Achsen, gleich viele"));
        }
        let (mut arm_nach, mut rad) = (arm_nach, rad);
        if antrieb == Antrieb::Luft && achsen.len() < 2 {
            // (a gear that folds away is made of joints: it stands on springs under its fuselage)
            let (m, h) = (z3("WANNE_MITTE")?, z3("WANNE_HALB")?);
            achsen = alloc::vec![m.z + 0.55 * h.z, m.z - 0.55 * h.z];
            (spur_je, lenken, getrieben) = (alloc::vec![1.1; 2], alloc::vec![0.0; 2], alloc::vec![false; 2]);
            (arm_nach, rad) = (alloc::vec![1.0; 2], alloc::vec![0; 2]);
        }
        if achsen.windows(2).any(|a| a[1] >= a[0]) {
            return Err(String::from("ACHSEN_Z: von vorn nach hinten"));
        }
        let mut stuetz = Vec::new();
        for s in d.get("STUETZROLLEN").and_then(|v| v.liste()).unwrap_or(&[]) {
            stuetz.push(s.zahlen::<3>().ok_or("STUETZROLLEN: [z, y, r] erwartet")?);
        }
        let mut antennen = Vec::new();
        for s in d.get("ANTENNEN").and_then(|v| v.liste()).unwrap_or(&[]) {
            antennen.push(v3(s.zahlen::<3>().ok_or("ANTENNEN: [x, y, z] erwartet")?));
        }
        let luke = match d.get("LUKE") {
            None | Some(Wert::Nil) => [0.0; 5],
            Some(v) => v.zahlen::<5>().ok_or("LUKE: [x, y, z, Gier, Winkel] erwartet")?,
        };
        let bug_mg = match d.get("BUG_MG") {
            None | Some(Wert::Nil) => None,
            Some(v) => Some(v3(v.zahlen::<3>().ok_or("BUG_MG: [x, y, z] oder nil erwartet")?)),
        };
        // ---- the armour
        let gruppe = |v: &Wert| match v.get("gruppe").and_then(|g| g.text()) {
            Some("wanne") => Ok(Gruppe::Wanne),
            Some("turm") => Ok(Gruppe::Turm),
            Some("rohr") => Ok(Gruppe::Rohr),
            g => Err(format!("gruppe: {g:?}")),
        };
        let mut koerper = Vec::new();
        for (i, k) in q.get("KOERPER").and_then(|v| v.liste()).ok_or("KOERPER fehlt")?.iter().enumerate() {
            let f = |n: &str| k.get(n).and_then(|v| v.zahl());
            let fehlt = |n: &str| format!("KOERPER {i}: {n} fehlt");
            let zy = match k.get("art").and_then(|v| v.text()) {
                Some("zy") => true,
                Some("xz") => false,
                _ => return Err(fehlt("art")),
            };
            let punkte: Vec<[f64; 2]> = k.get("punkte").and_then(|v| v.liste()).ok_or_else(|| fehlt("punkte"))?.iter().filter_map(|v| v.zahlen::<2>()).collect();
            let namen = k.get("platten").and_then(|v| v.liste()).ok_or_else(|| fehlt("platten"))?;
            let dicken = k.get("dicke").and_then(|v| v.liste()).ok_or_else(|| fehlt("dicke"))?;
            if namen.len() != punkte.len() || dicken.len() != punkte.len() {
                return Err(format!("KOERPER {i}: {} Punkte, {} Platten, {} Dicken", punkte.len(), namen.len(), dicken.len()));
            }
            let mut platten: Vec<(String, f64)> = Vec::new();
            for (n, z) in namen.iter().zip(dicken) {
                platten.push((String::from(n.text().unwrap_or("")), z.zahl().ok_or_else(|| fehlt("dicke"))?));
            }
            // (the two ends: one thickness, or one for each)
            let name = String::from(k.get("seitenname").and_then(|v| v.text()).ok_or_else(|| fehlt("seitenname"))?);
            let seite = f("seite");
            let e0 = f("unten").or(seite).ok_or_else(|| fehlt("seite"))?;
            let e1 = f("oben").or(seite).ok_or_else(|| fehlt("seite"))?;
            let m = platten.len();
            platten.push((name.clone(), e0));
            platten.push((name, e1));
            let (von, bis) = (f("von").ok_or_else(|| fehlt("von"))?, f("bis").ok_or_else(|| fehlt("bis"))?);
            koerper.push(prisma(gruppe(k)?, zy, &punkte, von.min(bis), von.max(bis), platten, [m, m + 1]).map_err(|e| format!("KOERPER {i}: {e}"))?);
        }
        let mut module = Vec::new();
        for (i, k) in q.get("MODULE").and_then(|v| v.liste()).ok_or("MODULE fehlt")?.iter().enumerate() {
            let ab = matches!(k.get("abblasen"), Some(Wert::Bool(true)));
            let teil = match k.get("name").and_then(|v| v.text()) {
                Some("motor") => Teil::Motor,
                Some("getriebe") => Teil::Getriebe,
                Some("tank") => Teil::Tank,
                Some("munition") => Teil::Munition(ab),
                Some("turmkranz") => Teil::Turmkranz,
                Some("geschuetz") => Teil::Geschuetz,
                Some("optik") => Teil::Optik,
                Some("rotor") => Teil::Rotor,
                Some("heckrotor") => Teil::Heckrotor,
                Some("cockpit") => Teil::Cockpit,
                Some("fluegel") => Teil::Fluegel,
                Some("ruder") => Teil::Ruder,
                // (others the game has no use for)
                _ => continue,
            };
            let e = |n: &str| k.get(n).and_then(|v| v.zahlen::<3>()).map(v3).ok_or_else(|| format!("MODULE {i}: {n} fehlt"));
            let (lo, hi) = (e("lo")?, e("hi")?);
            if lo.x >= hi.x || lo.y >= hi.y || lo.z >= hi.z {
                return Err(format!("MODULE {i}: lo ist nicht unter hi"));
            }
            module.push(Modul { teil, gruppe: gruppe(k)?, lo, hi });
        }
        // ---- the tracks: an outline around both end wheels; a wheel: a box around its tyre
        let (trieb, leit, leit_r) = if kette { (z2("TRIEB")?, z2("LEIT")?, z("LEIT_R")?) } else { ([0.0; 2], [0.0; 2], 0.0) };
        let (zaehne, teilung) = if kette { (z("ZAEHNE")?, z("TEILUNG")?) } else { (1.0, 0.1) };
        let spur = spur_je.first().copied().unwrap_or(0.0);
        let rolle_r = sonst("ROLLE_R", 0.3);
        let breite = sonst("KETTENBREITE", sonst("REIFEN", 0.3));
        let mut ketten = Vec::new();
        if kette {
            let tr = zaehne * teilung / core::f64::consts::TAU + 0.05;
            let lr = leit_r + 0.08;
            let (v, vr, h, hr) = if trieb[0] > leit[0] { (trieb, tr, leit, lr) } else { (leit, lr, trieb, tr) };
            let umriss = [[achsen[achsen.len() - 1], 0.0], [achsen[0], 0.0], [v[0] + vr, v[1] - 0.1], [v[0] + 0.5 * vr, v[1] + vr], [h[0] - 0.5 * hr, h[1] + hr], [h[0] - hr, h[1] - 0.1]];
            for x in [spur, -spur] {
                let platten = (0..8).map(|_| (String::from("Kette"), 20.0)).collect();
                ketten.push(prisma(Gruppe::Wanne, true, &umriss, x - 0.5 * breite, x + 0.5 * breite, platten, [6, 7]).map_err(|e| format!("die Kette: {e}"))?);
            }
        } else if antrieb == Antrieb::Rad {
            // (left and right by turns, from the front)
            for (a, x) in achsen.iter().zip(&spur_je) {
                for x in [*x, -x] {
                    let r = 0.92 * rolle_r;
                    let umriss = [[a - 0.5 * r, 0.02], [a + 0.5 * r, 0.02], [a + r, rolle_r], [a + 0.5 * r, rolle_r + r], [a - 0.5 * r, rolle_r + r], [a - r, rolle_r]];
                    let platten = (0..8).map(|_| (String::from("Reifen"), 6.0)).collect();
                    ketten.push(prisma(Gruppe::Wanne, true, &umriss, x - 0.5 * breite, x + 0.5 * breite, platten, [6, 7]).map_err(|e| format!("ein Reifen: {e}"))?);
                }
            }
        }
        // ---- the joints
        let mut gelenke: Vec<Gelenk> = Vec::new();
        let folgen: Vec<&str> = d.get("FOLGT").and_then(|v| v.liste()).unwrap_or(&[]).iter().filter_map(|v| v.text()).collect();
        // (the arm's joints stand in the order of their numbers: what one hangs on or goes along with may come after it)
        let namen: Vec<&str> = d.get("GELENKE").and_then(|v| v.liste()).unwrap_or(&[]).iter().map(|g| g.get("name").and_then(|v| v.text()).unwrap_or("")).collect();
        for (i, g) in d.get("GELENKE").and_then(|v| v.liste()).unwrap_or(&[]).iter().enumerate() {
            let fehlt = |n: &str| format!("GELENKE {i}: {n} fehlt");
            let wort = |n: &str| g.get(n).and_then(|v| v.text()).ok_or_else(|| fehlt(n));
            let f = |n: &str| g.get(n).and_then(|v| v.zahl()).ok_or_else(|| fehlt(n));
            let v = |n: &str| g.get(n).and_then(|v| v.zahlen::<3>()).map(v3).ok_or_else(|| fehlt(n));
            let an = match wort("an")? {
                "wanne" | "rumpf" => An::Wanne,
                "turm" => An::Turm,
                "rohr" => An::Rohr,
                n => An::Gelenk(namen.iter().position(|g| *g == n).ok_or_else(|| format!("GELENKE {i}: hängt an {n}, das es nicht gibt"))?),
            };
            let art = match wort("art")? {
                "dreh" => Bewegung::Dreh,
                "schub" => Bewegung::Schub,
                "dauer" => Bewegung::Dauer,
                a => return Err(format!("GELENKE {i}: art {a}")),
            };
            let nutzen = match wort("nutzen")? {
                "tuer" | "rampe" | "plane" | "bordwand" | "haube" | "luke" => Nutzen::Auf,
                "arm" => Nutzen::Arm,
                "werfer" => Nutzen::Werfer,
                "radar" => Nutzen::Radar,
                "fahrwerk" => Nutzen::Fahrwerk,
                "rohrstuetze" => Nutzen::Rohrstuetze,
                "sporn" => Nutzen::Sporn,
                "legen" => Nutzen::Legen,
                "spreizen" => Nutzen::Spreizen,
                "senken" => Nutzen::Senken,
                "stuetzrad" => Nutzen::Stuetzrad,
                "jet" => Nutzen::Jet,
                "mit" => Nutzen::Mit,
                "schnur" => Nutzen::Schnur,
                "kran" => Nutzen::Kran,
                "leuchte" => Nutzen::Leuchte,
                "auffahrt" => Nutzen::Auffahrt,
                "mast" => Nutzen::Mast,
                "kopf" => Nutzen::Kopf,
                "ponton" => Nutzen::Ponton,
                "schwimmen" => Nutzen::Schwimmen,
                "propeller" => Nutzen::Propeller,
                "ruder" => Nutzen::Ruder,
                "haken" => Nutzen::Haken,
                "hubarm" => Nutzen::Hubarm,
                a => return Err(format!("GELENKE {i}: nutzen {a}")),
            };
            let k = if art == Bewegung::Schub { 1.0 } else { GRAD };
            gelenke.push(Gelenk { name: String::from(wort("name")?), an, ort: v("ort")?, achse: v("achse")?, art, von: f("von")? * k, bis: f("bis")? * k, ruhe: f("ruhe")? * k, tempo: f("tempo")? * k, nutzen, lot: matches!(g.get("lot"), Some(Wert::Bool(true))), hubseil: g.get("hubseil").and_then(|v| v.liste()).unwrap_or(&[]).iter().filter_map(|v| v.zahlen::<2>()).collect(), folgt: folgen.contains(&wort("name")?), wie: if nutzen == Nutzen::Mit || nutzen == Nutzen::Kran && g.get("wie").is_some() { Some(namen.iter().position(|g| Ok(*g) == wort("wie")).ok_or_else(|| format!("GELENKE {i}: wie: das Gelenk gibt es nicht"))?) } else { None } });
        }
        for (i, g) in gelenke.iter().enumerate() {
            let (mut an, mut n) = (g.an, 0);
            while let An::Gelenk(k) = an {
                (an, n) = (gelenke[k].an, n + 1);
                if n > gelenke.len() {
                    return Err(format!("GELENKE {i}: hängt an sich selbst"));
                }
            }
        }
        let mut werkzeuge = Vec::new();
        for w in d.get("WERKZEUGE").and_then(|v| v.liste()).unwrap_or(&[]) {
            let n = w.get("gelenk").and_then(|v| v.text()).ok_or("WERKZEUGE: gelenk fehlt")?;
            let k = gelenke.iter().position(|g| g.name == n).ok_or_else(|| format!("WERKZEUGE: {n} gibt es nicht"))?;
            let ort = w.get("kante").and_then(|v| v.zahlen::<3>()).map(v3).ok_or("WERKZEUGE: kante [x, y, z] fehlt")?;
            let breite = w.get("breite").and_then(|v| v.zahl()).ok_or("WERKZEUGE: breite fehlt")?;
            werkzeuge.push((k, ort, breite, w.get("art").and_then(|v| v.text()) == Some("schild")));
        }
        let bruecke_an = {
            let n = d.get("BRUECKE").and_then(|b| b.get("gelenk")).and_then(|v| v.text()).unwrap_or("bruecke");
            gelenke.iter().position(|g| g.name == n).ok_or_else(|| format!("BRUECKE: das Gelenk {n} gibt es nicht"))
        };
        let raketen_an = match d.get("RAKETEN_AN").and_then(|v| v.text()) {
            None | Some("wanne") | Some("rumpf") => An::Wanne,
            Some("turm") => An::Turm,
            Some("rohr") => An::Rohr,
            Some(n) => An::Gelenk(gelenke.iter().position(|g| g.name == n).ok_or_else(|| format!("RAKETEN_AN: {n} gibt es nicht"))?),
        };
        let reihe = |n: &str, zahl: usize| -> Result<Vec<Vec<f64>>, String> {
            let mut out = Vec::new();
            for e in d.get(n).and_then(|v| v.liste()).unwrap_or(&[]) {
                let z: Vec<f64> = e.liste().unwrap_or(&[]).iter().filter_map(|v| v.zahl()).collect();
                if z.len() != zahl {
                    return Err(format!("{n}: je {zahl} Zahlen"));
                }
                out.push(z);
            }
            Ok(out)
        };
        let raketen: Vec<Vec3> = reihe("RAKETEN", 3)?.iter().map(|v| Vec3::new(v[0], v[1], v[2])).collect();
        let nebel = reihe("NEBEL", 5)?.iter().map(|v| (Vec3::new(v[0], v[1], v[2]), v[3] * GRAD, v[4] * GRAD)).collect();
        let insassen = reihe("INSASSEN", 4)?.iter().map(|v| (Vec3::new(v[0], v[1], v[2]), v[3] * GRAD)).collect();
        let muendung = z("MUENDUNG")?;
        let mut muendungen: Vec<Vec3> = reihe("MUENDUNGEN", 3)?.iter().map(|v| Vec3::new(v[0], v[1], v[2])).collect();
        if muendungen.is_empty() {
            muendungen.push(Vec3::new(0.0, 0.0, muendung));
        }
        let nabe = |n: &str| d.get(n).and_then(|v| v.zahlen::<2>()).map(|a| Vec3::new(0.0, a[0], a[1]));
        let jet = d.get("JET").map(jetteile).transpose()?;
        let luft = if antrieb == Antrieb::Luft {
            // (an aircraft has no rotor: its weight hangs at z = 0)
            let starr = jet.is_some();
            let wrack_heck = match reihe("WRACK_HECK", 3)?.as_slice() {
                [] => None,
                [a, b] => Some([Vec3::new(a[0], a[1], a[2]), Vec3::new(b[0], b[1], b[2])]),
                _ => return Err(String::from("WRACK_HECK: [Mitte, halbe Größe] erwartet")),
            };
            Some(Luftteile {
                rotor: nabe("ROTOR").or(starr.then(|| Vec3::new(0.0, 2.0, 0.0))).ok_or("ROTOR: [y, z] erwartet")?,
                rotor_r: if starr { 0.01 } else { z("ROTOR_R")? },
                sinn: if starr { 1.0 } else { z("ROTOR_SINN")? },
                neigung: if starr { 0.0 } else { z("ROTOR_NEIGUNG")? * GRAD },
                jet,
                zentrale: crate::pegasus::Zentrale::lesen(&d)?,
                rotor_2: nabe("ROTOR_2"),
                heckrotor: d.get("HECKROTOR").and_then(|v| v.zahlen::<3>()).map(v3),
                heckrotor_r: sonst("HECKROTOR_R", 1.0),
                heckrotor_neigung: sonst("HECKROTOR_NEIGUNG", 0.0) * GRAD,
                pilot: z3("PILOT")?,
                kopf_vor: sonst("KOPF_VOR", 0.27),
                schuetze: z3("SCHUETZE")?,
                behaelter: reihe("BEHAELTER", 4)?.iter().map(|v| (Vec3::new(v[0], v[1], v[2]), v[3] as u32)).collect(),
                triebwerk: reihe("TRIEBWERK", 3)?.iter().map(|v| Vec3::new(v[0], v[1], v[2])).collect(),
                heck_mitte: z3("HECK_MITTE")?,
                heck_halb: z3("HECK_HALB")?,
                wrack_mitte: wrack_heck.map_or(z3("HECK_MITTE")?, |w| w[0]),
                wrack_halb: wrack_heck.map_or(z3("HECK_HALB")?, |w| w[1]),
                rolle_r_b: sonst("ROLLE_R_B", rolle_r),
                kniet: sonst("KNIET", 0.0),
            })
        } else {
            None
        };
        let n = (achsen.len() as f64).max(if gezogen { 1.0 } else { 2.0 });
        // (all of them sit as deep in their springs as the Tiger and sway as little)
        // (a wheel is softer sprung than a track's, a helicopter's gear has little way)
        let zivil = art.wagen().map(|a| crate::gefahren::Zivilbau::lesen(&d, a)).transpose()?;
        let ruhe = sonst("RUHE", match antrieb { _ if zivil.is_some() => zivil.as_ref().map_or(0.13, |z| z.fahrart.ruhe), Antrieb::Kette => 0.1059, Antrieb::Rad => 0.13, Antrieb::Luft => 0.09 });
        let feder = w.masse * 9.81 / (2.0 * n * ruhe);
        let daempfer = 0.758 * sqrt(feder * w.masse / (2.0 * n));
        let mut feder_je = [1.0; ACHSEN];
        // (a trailer's hook carries what its axles do not)
        if antrieb != Antrieb::Luft && achsen.len() > 1 && (!gezogen || nachlaeufer) {
            let z = &achsen[..n as usize];
            let m = z.iter().sum::<f64>() / n;
            let k = n * (z3("WANNE_MITTE")?.z - m) / z.iter().map(|z| (z - m) * (z - m)).sum::<f64>();
            for (f, z) in feder_je.iter_mut().zip(z) {
                *f = (1.0 + k * (z - m)).clamp(0.4, 1.6);
            }
        }
        // (an aircraft's weight does not lie between its axles: its file may say how stiff each one's springs are, so that it stands level)
        let je = if d.get("FEDER_JE").is_some() { zahlen("FEDER_JE")? } else { Vec::new() };
        for (f, k) in feder_je.iter_mut().zip(je) {
            *f = k;
        }
        let gezogen = if gezogen { Some(crate::anhaenger::Gezogen::lesen(&d, &gelenke)?) } else { None };
        let gabel = d.get("GABEL").map(|g| Gabel::lesen(g, &gelenke)).transpose()?;
        let schnur = crate::raeumschnur::Werfer::lesen(&d, &gelenke)?;
        let auflage = d.get("AUFLAGE").map(|v| v.zahlen::<2>().ok_or("AUFLAGE: [Höhe, z] erwartet")).transpose()?;
        let hakenarm = d.get("HAKENARM").map(|h| crate::hakenlader::Hakenarm::lesen(h, &gelenke, auflage)).transpose()?;
        let greifer = d.get("GREIFER").map(|h| crate::containerheber::Greifbau::lesen(h, &gelenke)).transpose()?;
        let zylinder = crate::zylinder::lesen(d.get("ZYLINDER"), &gelenke)?;
        let wasser = crate::wasser::Angaben::lesen(&d, kette, gezogen.is_none(), w.masse)?;
        let ponton = crate::schwimmbruecke::Angaben::lesen(&d, &gelenke)?;
        // (a floating bridge's link has them in PONTON)
        if ponton.is_none() && wasser.schwimmt() && wasser.schub != crate::wasser::Schub::Kette && wasser.punkte.is_empty() {
            return Err(String::from("WASSER: schub: eine Schraube oder ein Strahl braucht ihren Ort"));
        }
        let ladegestell = crate::faltbruecke::Ladegestell::lesen(&d)?;
        let ladeflaeche = d.get("LADEFLAECHE").map(|w| crate::drohnenkiste::Ladeflaeche::lesen(w, |n| gelenke.iter().position(|g| g.name == n))).transpose()?;
        let kran = crate::kran::Kranbau::lesen(&d, &gelenke)?;
        let sanitaet = crate::sanitaet::Ausbau::lesen(&d, &gelenke)?;
        // (a lorry's four numbers with a tarpaulin that opens; a pickup's or a van's names are the line above alone)
        let hubarm = crate::abschleppen::Hubbau::lesen(&d, &gelenke)?;
        let lkwbett = d.get("LADEFLAECHE").and_then(|v| v.zahlen::<4>()).and_then(|bett| {
            let stueck = |n: &str| gelenke.iter().find(|g| g.name == n).map(|g| g.ort);
            // (an open one: its sides alone, no rails)
            if stueck("plane").is_none() && stueck("bordwand l").is_some() {
                return Some(Lkwbett { bett, frei: bett[2], schiene: 0.0 });
            }
            let (vorn, naechstes) = (stueck("plane")?, stueck("plane 2")?);
            Some(Lkwbett { bett, frei: vorn.z + naechstes.z, schiene: vorn.y })
        });
        let winden = reihe("WINDEN", 3)?.iter().map(|v| Vec3::new(v[0], v[1], v[2])).collect();
        let tiefbett = crate::tieflader::Tiefbett::lesen(&d, &gelenke)?;
        let mut b = Bauart {
            art,
            w,
            antrieb,
            raeder,
            achsen,
            rad,
            rolle_r,
            rolle_y: sonst("ROLLE_Y", rolle_r),
            aus: sonst("AUS", 0.12),
            ein: sonst("EIN", 0.15),
            spur,
            arm: if kette { z("ARM")? } else { 1.0 },
            arm_x: if kette { z("ARM_X")? } else { 0.0 },
            arm_y: if kette { z("ARM_Y")? } else { rolle_r },
            arm_nach,
            arm_gegen: kette && ja("ARM_GEGEN")?,
            spur_je,
            lenken,
            getrieben,
            einschlag: sonst("EINSCHLAG", 30.0) * GRAD,
            gegen_bis: if d.get("GEGEN_BIS").is_some() { zahlen("GEGEN_BIS")?.get(..2).map(|v| [v[0] / 3.6, v[1] / 3.6]) } else { None },
            glieder: if kette { z("GLIEDER")? as usize } else { 0 },
            teilung,
            breite,
            bolzen_y: sonst("BOLZEN_Y", 0.0),
            auf_rolle: sonst("AUF_ROLLE", 0.0),
            durchhang: sonst("DURCHHANG", 0.0),
            zaehne,
            trieb,
            leit,
            leit_r,
            stuetz,
            dach: z("DACH")?,
            turm_x: sonst("TURM_X", 0.0),
            turm_z: z("TURM_Z")?,
            zapfen: z2("ZAPFEN")?,
            muendung,
            muendungen,
            ruecklauf: z("RUECKLAUF")?,
            kuppel: if antrieb == Antrieb::Luft { [0.0; 2] } else { z2("KUPPEL")? },
            kuppel_y: sonst("KUPPEL_Y", 0.0),
            luke_fest: d.get("LUKE_AN").and_then(|v| v.text()) == Some("wanne"),
            luke: (Vec3::new(luke[0], luke[1], luke[2]), luke[3] * GRAD, luke[4] * GRAD),
            antennen,
            antennen_am_turm: ja("ANTENNEN_AM_TURM").unwrap_or(false),
            sehschlitz: if antrieb == Antrieb::Luft { z3("PILOT")? } else { z3("SEHSCHLITZ")? },
            sichten: crate::sicht::lesen(d.get("FAHRERSICHT").and_then(|v| v.text()), d.get("ZIELART").and_then(|v| v.text()))?,
            schussfeld: crate::sicht::schussfeld(art.datei())?,
            optik: z3("OPTIK")?,
            turm_mg: d.get("TURM_MG").and_then(|v| v.zahlen::<3>()).map(v3).unwrap_or(Vec3::new(0.0, 0.0, muendung)),
            bug_mg,
            mitte: z3("WANNE_MITTE")?,
            halb: z3("WANNE_HALB")?,
            turm_mitte: z3("TURM_MITTE")?,
            turm_halb: z3("TURM_HALB")?,
            gelenke,
            raketen,
            raketen_an,
            nebel,
            nebel_fest: matches!(d.get("NEBEL_AN"), Some(Wert::Text(t)) if t == "wanne"),
            insassen,
            beobachter: d.get("BEOBACHTER").and_then(|v| v.zahlen::<3>()).map(v3),
            mast: None,
            werkzeuge,
            haken: d.get("HAKEN").and_then(|v| v.zahlen::<3>()).map(v3),
            gezogen,
            sattel: ja("SATTEL").unwrap_or(false),
            winden,
            tiefbett,
            glied: d.get("GLIED").and_then(|v| v.text()).map(|n| Art::ALLE.into_iter().find(|a| a.datei() == n).ok_or_else(|| format!("GLIED: {n} gibt es nicht"))).transpose()?,
            gabel,
            schnur,
            lkwbett,
            sanitaet,
            kran,
            ladeflaeche,
            auflage,
            hakenarm,
            zylinder,
            greifer,
            hubarm,
            pritsche: d.get("PRITSCHE").map(|v| v.zahlen::<4>().ok_or("PRITSCHE: [Höhe, z, z, halbe Breite] erwartet")).transpose()?,
            seil: d.get("SEIL").and_then(|v| v.zahlen::<3>()).map(v3),
            bruecke: d.get("BRUECKE").map(|b| -> Result<(f64, Vec<[f64; 2]>, usize), String> {
                let p: Vec<[f64; 2]> = b.get("profil").and_then(|v| v.liste()).ok_or("BRUECKE: profil fehlt")?.iter().filter_map(|v| v.zahlen::<2>()).collect();
                let breite = b.get("breite").and_then(|v| v.zahl()).ok_or("BRUECKE: breite fehlt")?;
                if p.len() < 2 || p.windows(2).any(|w| w[1][0] >= w[0][0]) { Err(String::from("BRUECKE: das Profil von vorn nach hinten")) } else { Ok((0.5 * breite, p, bruecke_an?)) }
            }).transpose()?,
            wasser,
            ponton,
            ladegestell,
            luft,
            zivil,
            haut: {
                let mut v: Vec<f64> = koerper.iter().filter(|k| k.gruppe == Gruppe::Wanne).flat_map(|k| k.platten.iter().map(|p| p.1)).collect();
                v.sort_by(f64::total_cmp);
                v.get(v.len() / 2).copied().unwrap_or(5.0)
            },
            koerper,
            module,
            ketten,
            feder,
            feder_je,
            daempfer,
            ruhe,
        };
        if let Some(auge) = d.get("MAST_AUGE").and_then(|v| v.zahlen::<3>()).map(v3) {
            b.mast = Some(crate::mast::Technik::aus(&b, auge)?);
        }
        // (what only floats has its wheels on paper, within its hull)
        let schwebt = b.antriebslos() || b.ponton.as_ref().is_some_and(|a| a.boot);
        crate::zylinder::pruefen(&b)?;
        if !schwebt && (b.rolle_y - b.bolzen_y - b.auf_rolle - b.rolle_r).abs() > 2e-3 {
            return Err(format!("ROLLE_Y ist {}, BOLZEN_Y + AUF_ROLLE + ROLLE_R sind {}", b.rolle_y, b.bolzen_y + b.auf_rolle + b.rolle_r));
        }
        if kette && (b.glieder < 40 || b.glieder > 200) {
            return Err(format!("GLIEDER: {}", b.glieder));
        }
        Ok(b)
    }

    /// how far this axle's wheels are turned (radians, to the left) with the steering at `lenk`; `gegen`: how much the counter-steered ones follow
    pub fn rad_lenkt(&self, i: usize, lenk: f64, gegen: f64) -> f64 {
        lenk * self.lenken[i] * if self.lenken[i] < 0.0 { gegen } else { 1.0 }
    }

    /// from the front axle to the middle of those that do not steer (m)
    pub fn radstand(&self) -> f64 {
        let (mut summe, mut fest) = (0.0, 0);
        for (z, _) in self.achsen.iter().zip(&self.lenken).filter(|(_, l)| **l == 0.0) {
            (summe, fest) = (summe + z, fest + 1);
        }
        let hinten = if fest == 0 { self.achsen[self.achsen.len() - 1] } else { summe / fest as f64 };
        // (steered by its rear axle alone it turns about the front one)
        if self.zivil.is_some() && self.lenken[0] == 0.0 {
            return self.achsen[0] - self.achsen[self.achsen.len() - 1];
        }
        self.achsen[0] - hinten
    }

    /// where the axle that does not steer is, about which it turns (z; between them where all of them do)
    pub fn drehachse(&self) -> f64 {
        if self.zivil.is_some() && self.lenken[0] == 0.0 { self.achsen[0] } else { self.achsen[0] - self.radstand() }
    }

    /// how many road wheels a side
    pub fn n(&self) -> usize {
        self.achsen.len()
    }

    /// the circle on which the track's pins run round the sprocket
    pub fn trieb_r(&self) -> f64 {
        self.zaehne * self.teilung / core::f64::consts::TAU
    }

    /// the sprocket is in front
    pub fn trieb_vorn(&self) -> bool {
        self.trieb[0] > self.leit[0]
    }
}

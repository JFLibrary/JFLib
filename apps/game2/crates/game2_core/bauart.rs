// bauart -- (experiment) the kinds of tanks: what the models' files say of them (content/fahrzeuge/NAME_masse.jfs, NAME_panzerung.jfs;
// PANZER.md explains both) and what they can do (the table WERTE)
//
//   Art        which one; Art::ALLE in the order of everything that counts them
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

/// the most road wheels a side
pub const ACHSEN: usize = 8;

const GRAD: f64 = core::f64::consts::PI / 180.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    Tiger,
    Sherman,
    Leopard,
    Abrams,
}

impl Art {
    pub const ALLE: [Art; 4] = [Art::Tiger, Art::Sherman, Art::Leopard, Art::Abrams];

    pub fn nr(self) -> usize {
        self as usize
    }

    /// the model's name (content/modelle.txt)
    pub fn datei(self) -> &'static str {
        ["tiger", "sherman", "leopard", "abrams"][self.nr()]
    }

    /// the name the player reads
    pub fn name(self) -> &'static str {
        ["Tiger", "Sherman", "Leopard 2", "Abrams"][self.nr()]
    }

    /// on whose side its crew fights
    pub fn seite(self) -> u8 {
        match self {
            Art::Tiger | Art::Leopard => 0,
            Art::Sherman | Art::Abrams => 1,
        }
    }
}

/// what of a gun stays on its target while the hull moves
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stabil {
    Nichts,
    /// only its height
    Hoehe,
    Ganz,
}

/// what a tank can do (by hand, after the real ones)
#[derive(Clone, Copy, Debug)]
pub struct Werte {
    pub masse: f64,
    /// forwards and backwards at most (m/s), the push (m/s²) and where its power ends it (m²/s³), turning on the spot (rad/s)
    pub vor: f64,
    pub zurueck: f64,
    pub anzug: f64,
    pub kraft: f64,
    pub wenden: f64,
    /// the motor's revolutions a minute: idling, at most
    pub drehzahl: [f64; 2],
    /// the turret's and the gun's speed (rad/s) and how fast they gather it (rad/s²), the gun's limits
    pub turm_tempo: f64,
    pub turm_auf: f64,
    pub rohr_tempo: f64,
    pub rohr_auf: f64,
    pub rohr: [f64; 2],
    pub stabil: Stabil,
    /// the sight's magnifications and the share of their speed turret and gun have at each
    pub zoom: [f64; 3],
    pub zoom_tempo: [f64; 3],
    /// it measures the distance and lifts the gun by itself
    pub rechner: bool,
    /// the gun's name, its calibre (mm), whether it fires darts, what it goes through at the muzzle (mm of steel, square on), what it
    /// loses per kilometre, the speed of its shells, the seconds to load one, the shells aboard, the kick (N s)
    pub kanone: &'static str,
    pub kaliber: f64,
    pub pfeil: bool,
    pub durchschlag: f64,
    pub abfall: f64,
    pub v0: f64,
    pub ladezeit: f64,
    pub granaten: u32,
    pub rueckstoss: f64,
    /// how far from its way through a tank a shell breaks things (m), how hard
    pub splitter: f64,
    pub wirkung: f64,
    /// how often its crew can put out a fire
    pub loescher: u8,
    /// the machine guns: shots a second, rounds in a belt, aboard for each
    pub mg_tempo: f64,
    pub gurt: u32,
    pub mg_vorrat: u32,
}

const WERTE: [Werte; 4] = [
    Werte {
        masse: 57_000.0,
        vor: 10.5,
        zurueck: 3.2,
        anzug: 1.9,
        kraft: 12.0,
        wenden: 0.44,
        drehzahl: [620.0, 1940.0],
        turm_tempo: 8.51 * GRAD,
        turm_auf: 0.6,
        rohr_tempo: 5.0 * GRAD,
        rohr_auf: 0.45,
        rohr: [-8.0 * GRAD, 17.0 * GRAD],
        stabil: Stabil::Nichts,
        zoom: [1.5, 2.5, 5.0],
        zoom_tempo: [1.0, 0.62, 0.30],
        rechner: false,
        kanone: "8,8-cm-Kanone",
        kaliber: 88.0,
        pfeil: false,
        durchschlag: 165.0,
        abfall: 27.0,
        v0: 773.0,
        ladezeit: 4.0,
        granaten: 92,
        rueckstoss: 26_000.0,
        splitter: 0.60,
        wirkung: 1.0,
        loescher: 1,
        mg_tempo: 14.0,
        gurt: 150,
        mg_vorrat: 2250,
    },
    Werte {
        masse: 33_600.0,
        vor: 11.6,
        zurueck: 1.9,
        anzug: 2.2,
        kraft: 13.5,
        wenden: 0.42,
        drehzahl: [650.0, 2600.0],
        turm_tempo: 24.0 * GRAD,
        turm_auf: 0.9,
        rohr_tempo: 7.0 * GRAD,
        rohr_auf: 0.6,
        rohr: [-10.0 * GRAD, 25.0 * GRAD],
        stabil: Stabil::Hoehe,
        zoom: [1.5, 3.0, 5.0],
        zoom_tempo: [0.75, 0.36, 0.17],
        rechner: false,
        kanone: "76-mm-Kanone",
        kaliber: 76.0,
        pfeil: false,
        durchschlag: 128.0,
        abfall: 20.0,
        v0: 792.0,
        ladezeit: 4.6,
        granaten: 71,
        rueckstoss: 13_500.0,
        splitter: 0.50,
        wirkung: 0.85,
        loescher: 1,
        mg_tempo: 9.0,
        gurt: 250,
        mg_vorrat: 3000,
    },
    Werte {
        masse: 66_500.0,
        vor: 18.5,
        zurueck: 8.5,
        anzug: 3.1,
        kraft: 20.0,
        wenden: 0.78,
        drehzahl: [700.0, 2600.0],
        turm_tempo: 40.0 * GRAD,
        turm_auf: 2.0,
        rohr_tempo: 14.0 * GRAD,
        rohr_auf: 1.4,
        rohr: [-9.0 * GRAD, 20.0 * GRAD],
        stabil: Stabil::Ganz,
        zoom: [2.0, 4.0, 12.0],
        zoom_tempo: [0.50, 0.20, 0.06],
        rechner: true,
        kanone: "120-mm-Kanone",
        kaliber: 120.0,
        pfeil: true,
        durchschlag: 760.0,
        abfall: 55.0,
        v0: 1720.0,
        ladezeit: 5.6,
        granaten: 42,
        rueckstoss: 30_000.0,
        splitter: 0.38,
        wirkung: 0.9,
        loescher: 2,
        mg_tempo: 20.0,
        gurt: 250,
        mg_vorrat: 4500,
    },
    Werte {
        masse: 63_000.0,
        vor: 18.0,
        zurueck: 9.5,
        anzug: 3.2,
        kraft: 20.5,
        wenden: 0.78,
        drehzahl: [900.0, 3000.0],
        turm_tempo: 40.0 * GRAD,
        turm_auf: 2.0,
        rohr_tempo: 14.0 * GRAD,
        rohr_auf: 1.4,
        rohr: [-10.0 * GRAD, 20.0 * GRAD],
        stabil: Stabil::Ganz,
        zoom: [3.0, 6.0, 13.0],
        zoom_tempo: [0.32, 0.14, 0.055],
        rechner: true,
        kanone: "120-mm-Kanone",
        kaliber: 120.0,
        pfeil: true,
        durchschlag: 700.0,
        abfall: 60.0,
        v0: 1670.0,
        ladezeit: 5.8,
        granaten: 42,
        rueckstoss: 29_000.0,
        splitter: 0.38,
        wirkung: 0.9,
        loescher: 2,
        mg_tempo: 12.5,
        gurt: 200,
        mg_vorrat: 5000,
    },
];

/// the models' files: the dimensions, the armour
const DATEIEN: [[&str; 2]; 4] = [
    [include_str!("../../content/fahrzeuge/tiger_masse.jfs"), include_str!("../../content/fahrzeuge/tiger_panzerung.jfs")],
    [include_str!("../../content/fahrzeuge/sherman_masse.jfs"), include_str!("../../content/fahrzeuge/sherman_panzerung.jfs")],
    [include_str!("../../content/fahrzeuge/leopard_masse.jfs"), include_str!("../../content/fahrzeuge/leopard_panzerung.jfs")],
    [include_str!("../../content/fahrzeuge/abrams_masse.jfs"), include_str!("../../content/fahrzeuge/abrams_panzerung.jfs")],
];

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
    pub pilot: Vec3,
    pub schuetze: Vec3,
    /// the rocket pods: the front of each, how many are in it
    pub behaelter: Vec<(Vec3, u32)>,
    pub triebwerk: Vec<Vec3>,
    pub heck_mitte: Vec3,
    pub heck_halb: Vec3,
    /// the radius of the second kind of wheel
    pub rolle_r_b: f64,
}

#[derive(Clone, Debug)]
pub struct Bauart {
    pub art: Art,
    pub w: Werte,
    pub antrieb: Antrieb,
    // ---- the running gear, one side
    pub achsen: Vec<f64>,
    /// which wheel is on each axle: 0 "a", 1 "b"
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
    /// the lid: its hinge in the turret, where it points shut (radians about y), how far it opens
    pub luke: (Vec3, f64, f64),
    pub antennen: Vec<Vec3>,
    pub antennen_am_turm: bool,
    pub sehschlitz: Vec3,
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
    pub insassen: Vec<(Vec3, f64)>,
    pub luft: Option<Luftteile>,
    // ---- the armour, the parts inside, a box around each track (its group is the hull's; left, right)
    pub koerper: Vec<Koerper>,
    pub module: Vec<Modul>,
    pub ketten: Vec<Koerper>,
    /// its springs: the strength, the damping, how far the weight presses them in
    pub feder: f64,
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

impl Bauart {
    /// the kind a file of the content describes
    pub fn lesen(art: Art) -> Result<Bauart, String> {
        let [masse, panzerung] = DATEIEN[art.nr()];
        Bauart::aus(art, masse, panzerung).map_err(|e| format!("{}: {e}", art.datei()))
    }

    /// all of them
    pub fn alle() -> Result<Vec<Arc<Bauart>>, String> {
        Art::ALLE.into_iter().map(|a| Bauart::lesen(a).map(Arc::new)).collect()
    }

    pub fn aus(art: Art, masse: &str, panzerung: &str) -> Result<Bauart, String> {
        let d = Daten::lesen(masse).map_err(|e| format!("die Maße: {e}"))?;
        let q = Daten::lesen(panzerung).map_err(|e| format!("die Panzerung: {e}"))?;
        let w = WERTE[art.nr()];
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
        let antrieb = match d.get("ANTRIEB").and_then(|v| v.text()) {
            None | Some("kette") => Antrieb::Kette,
            Some("rad") => Antrieb::Rad,
            Some("luft") => Antrieb::Luft,
            Some(a) => return Err(format!("ANTRIEB: {a}")),
        };
        let kette = antrieb == Antrieb::Kette;
        let sonst = |n: &str, v: f64| d.get(n).and_then(|x| x.zahl()).unwrap_or(v);
        let achsen = zahlen("ACHSEN_Z")?;
        let arm_nach = if kette { zahlen("ARM_NACH")? } else { alloc::vec![1.0; achsen.len()] };
        let je = |n: &str, v: f64| -> Result<Vec<f64>, String> {
            if d.get(n).is_none() {
                return Ok(alloc::vec![v; achsen.len()]);
            }
            let l = zahlen(n)?;
            if l.len() == achsen.len() { Ok(l) } else { Err(format!("{n}: so viele wie Achsen")) }
        };
        let (spur_je, lenken) = (je("SPUR_JE", sonst("SPUR", 0.0))?, je("LENKEN", 0.0)?);
        let getrieben = je("ANGETRIEBEN", 1.0)?.into_iter().map(|v| v > 0.0).collect();
        let rad: Vec<u8> = l("ROLLEN_ART")?.iter().map(|v| u8::from(v.text() == Some("b"))).collect();
        if achsen.len() < (match antrieb { Antrieb::Kette => 3, Antrieb::Rad => 2, Antrieb::Luft => 0 }) || achsen.len() > ACHSEN || arm_nach.len() != achsen.len() || rad.len() != achsen.len() {
            return Err(String::from("ACHSEN_Z, ROLLEN_ART und ARM_NACH: drei bis acht Achsen, gleich viele"));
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
        for (i, g) in d.get("GELENKE").and_then(|v| v.liste()).unwrap_or(&[]).iter().enumerate() {
            let fehlt = |n: &str| format!("GELENKE {i}: {n} fehlt");
            let t = |n: &str| g.get(n).and_then(|v| v.text()).ok_or_else(|| fehlt(n));
            let f = |n: &str| g.get(n).and_then(|v| v.zahl()).ok_or_else(|| fehlt(n));
            let v = |n: &str| g.get(n).and_then(|v| v.zahlen::<3>()).map(v3).ok_or_else(|| fehlt(n));
            let an = match t("an")? {
                "wanne" | "rumpf" => An::Wanne,
                "turm" => An::Turm,
                "rohr" => An::Rohr,
                n => An::Gelenk(gelenke.iter().position(|g| g.name == n).ok_or_else(|| format!("GELENKE {i}: hängt an {n}, das vor ihm stehen muss"))?),
            };
            let art = match t("art")? {
                "dreh" => Bewegung::Dreh,
                "schub" => Bewegung::Schub,
                "dauer" => Bewegung::Dauer,
                a => return Err(format!("GELENKE {i}: art {a}")),
            };
            let nutzen = match t("nutzen")? {
                "tuer" | "rampe" | "plane" | "bordwand" | "haube" | "luke" => Nutzen::Auf,
                "arm" => Nutzen::Arm,
                "werfer" => Nutzen::Werfer,
                "radar" => Nutzen::Radar,
                "fahrwerk" => Nutzen::Fahrwerk,
                "rohrstuetze" => Nutzen::Rohrstuetze,
                a => return Err(format!("GELENKE {i}: nutzen {a}")),
            };
            let k = if art == Bewegung::Schub { 1.0 } else { GRAD };
            gelenke.push(Gelenk { name: String::from(t("name")?), an, ort: v("ort")?, achse: v("achse")?, art, von: f("von")? * k, bis: f("bis")? * k, ruhe: f("ruhe")? * k, tempo: f("tempo")? * k, nutzen });
        }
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
        let luft = if antrieb == Antrieb::Luft {
            Some(Luftteile {
                rotor: nabe("ROTOR").ok_or("ROTOR: [y, z] erwartet")?,
                rotor_r: z("ROTOR_R")?,
                sinn: z("ROTOR_SINN")?,
                neigung: z("ROTOR_NEIGUNG")? * GRAD,
                rotor_2: nabe("ROTOR_2"),
                heckrotor: d.get("HECKROTOR").and_then(|v| v.zahlen::<3>()).map(v3),
                heckrotor_r: sonst("HECKROTOR_R", 1.0),
                pilot: z3("PILOT")?,
                schuetze: z3("SCHUETZE")?,
                behaelter: reihe("BEHAELTER", 4)?.iter().map(|v| (Vec3::new(v[0], v[1], v[2]), v[3] as u32)).collect(),
                triebwerk: reihe("TRIEBWERK", 3)?.iter().map(|v| Vec3::new(v[0], v[1], v[2])).collect(),
                heck_mitte: z3("HECK_MITTE")?,
                heck_halb: z3("HECK_HALB")?,
                rolle_r_b: sonst("ROLLE_R_B", rolle_r),
            })
        } else {
            None
        };
        let n = (achsen.len() as f64).max(2.0);
        // (all of them sit as deep in their springs as the Tiger and sway as little)
        // (a wheel is softer sprung than a track's, a helicopter's gear has little way)
        let ruhe = match antrieb { Antrieb::Kette => 0.1059, Antrieb::Rad => 0.13, Antrieb::Luft => 0.09 };
        let feder = w.masse * 9.81 / (2.0 * n * ruhe);
        let daempfer = 0.758 * sqrt(feder * w.masse / (2.0 * n));
        let b = Bauart {
            art,
            w,
            antrieb,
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
            luke: (Vec3::new(luke[0], luke[1], luke[2]), luke[3] * GRAD, luke[4] * GRAD),
            antennen,
            antennen_am_turm: ja("ANTENNEN_AM_TURM").unwrap_or(false),
            sehschlitz: if antrieb == Antrieb::Luft { z3("PILOT")? } else { z3("SEHSCHLITZ")? },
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
            insassen,
            luft,
            koerper,
            module,
            ketten,
            feder,
            daempfer,
            ruhe,
        };
        if (b.rolle_y - b.bolzen_y - b.auf_rolle - b.rolle_r).abs() > 2e-3 {
            return Err(format!("ROLLE_Y ist {}, BOLZEN_Y + AUF_ROLLE + ROLLE_R sind {}", b.rolle_y, b.bolzen_y + b.auf_rolle + b.rolle_r));
        }
        if kette && (b.glieder < 40 || b.glieder > 200) {
            return Err(format!("GLIEDER: {}", b.glieder));
        }
        Ok(b)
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

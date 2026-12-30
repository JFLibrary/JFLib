// gefahren -- (the region) the cars that were left behind, driven: whoever stands beside one gets in and drives off.
//
//   worte        what each kind is called, the hint beside it
//   Fahrart      how it goes: fast, lively, how it brakes, steers, shifts, what soft ground does to it
//   Zivilbau     what its own file tells besides (content/fahrzeuge/ziv_*_masse.jfs): where one gets out, the steering wheel, the gauges, the lamps
//   Fahrt        its state while it is driven: the pedals, the gear, what lies under its wheels, its lamps
//   Haltung      how what moves on it stands, for the picture: also of one that was left again
//   Gefahren     the game's part: which cars the player could get into now, the weather
//
// A driven car is a vehicle as the army's are (panzer.rs, fahrwerk.rs: springs, tyres, steering), the last of their list, and it is still the car it was
// (autos.rs): that one keeps its dents, its paint and its number, goes where the vehicle goes, is met by shells and crushed by tanks.  Left standing, it
// becomes the cheap parked thing again after some seconds, where it stands.
//
// Everything follows from the game's state in ticks: the same on each machine.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::interact::Usable;
use game::{Entity, Pose, Transform};
use physics::math::{atan2, clamp, sincos, sqrt};
use physics::{CharacterState, Filter, Iso, Quat, Simulation, Vec3};

use crate::arten::{Art, Werte, JEEP};
use crate::autos::{self, Delle, Nr, Wagen, Wagenart};
use crate::bauart::{Antrieb, Teil};
use crate::daten::{Daten, Wert};
use crate::flugplatz::Land;
use crate::gefecht::Gefecht;
use crate::kamera;
use crate::panzer::{hin, Befehl, Panzer, Platz, IM_WEG, VORN};
use crate::panzer_ki::Ki;
use crate::spiel::{Modus, Spiel, DT};
use crate::umfeld::{Laut, LautArt};
use crate::welt::{EBENE_AUTO, EBENE_DECK, EBENE_PANZER, EBENE_TUER, EBENE_WELT};

/// no axle's wheels stand nearer to the middle than this (a motorcycle's stand in one line)
pub const SPUR_MIN: f64 = 0.28;

/// the name, the hint beside it
pub fn worte(a: Wagenart) -> [&'static str; 2] {
    use Wagenart::*;
    match a {
        Kleinwagen => ["Kleinwagen", "In den Kleinwagen steigen"],
        Kompakt => ["Kompaktwagen", "In den Kompaktwagen steigen"],
        Limousine => ["Limousine", "In die Limousine steigen"],
        Kombi => ["Kombi", "In den Kombi steigen"],
        Gelaendewagen => ["Geländewagen", "In den Geländewagen steigen"],
        Van => ["Van", "In den Van steigen"],
        Pickup => ["Pickup", "In den Pickup steigen"],
        Lieferwagen => ["Lieferwagen", "In den Lieferwagen steigen"],
        Kastenwagen => ["Kastenwagen", "In den Kastenwagen steigen"],
        Koffer => ["Lastwagen", "In den Lastwagen steigen"],
        Pritsche => ["Pritschenwagen", "In den Pritschenwagen steigen"],
        Stadtbus => ["Stadtbus", "In den Stadtbus steigen"],
        Reisebus => ["Reisebus", "In den Reisebus steigen"],
        Traktor => ["Traktor", "Auf den Traktor steigen"],
        Bagger => ["Kettenbagger", "In den Bagger steigen"],
        Motorrad => ["Motorrad", "Auf das Motorrad steigen"],
        Sportwagen => ["Sportwagen", "In den Sportwagen steigen"],
        Oldtimer => ["Oldtimer", "In den Oldtimer steigen"],
        Taxi => ["Taxi", "In das Taxi steigen"],
        Streifenwagen => ["Streifenwagen", "In den Streifenwagen steigen"],
        Hochdach => ["Hochdachkombi", "In den Hochdachkombi steigen"],
        Gabelstapler => ["Gabelstapler", "Auf den Gabelstapler steigen"],
        Radlader => ["Radlader", "In den Radlader steigen"],
        Raupe => ["Planierraupe", "In die Planierraupe steigen"],
        Walze => ["Straßenwalze", "Auf die Straßenwalze steigen"],
        Radbagger => ["Mobilbagger", "In den Bagger steigen"],
        Kipper => ["Kipper", "In den Kipper steigen"],
        Muellwagen => ["Müllwagen", "In den Müllwagen steigen"],
        Fahrmischer => ["Betonmischer", "In den Betonmischer steigen"],
        Tankwagen => ["Tankwagen", "In den Tankwagen steigen"],
        Kuehlwagen => ["Kühlwagen", "In den Kühlwagen steigen"],
        Feuerwehr => ["Löschfahrzeug", "In das Löschfahrzeug steigen"],
        Rettungswagen => ["Rettungswagen", "In den Rettungswagen steigen"],
        Autokran => ["Autokran", "In den Autokran steigen"],
        Sattelzug => ["Sattelzug", "In den Sattelzug steigen"],
        Wohnmobil => ["Wohnmobil", "In das Wohnmobil steigen"],
        Maehdrescher => ["Mähdrescher", "Auf den Mähdrescher steigen"],
        _ => ["", ""],
    }
}

/// how a kind goes
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fahrart {
    /// ahead, back (m/s), how it starts (m/s²), its motor's pull (m²/s³: at 10 m/s a tenth of it)
    pub vor: f64,
    pub zurueck: f64,
    pub anzug: f64,
    pub kraft: f64,
    /// the brake at the floor (m/s²), the sideways pull its driver asks for (m/s²), what its tyres hold against an ordinary car's
    pub bremse: f64,
    pub zug: f64,
    pub haelt: f64,
    /// each gear's speed at the motor's highest turns (shares of `vor`); one alone: the wheels are driven by oil or by a belt; how long a change takes (s)
    pub gaenge: &'static [f64],
    pub schaltet: f64,
    /// the motor's turns: idling, the most
    pub drehzahl: [f64; 2],
    /// what soft ground costs it and takes of its grip against an ordinary car
    pub weich: f64,
    /// how far its weight presses its springs in (m)
    pub ruhe: f64,
}

const FUENF: &[f64] = &[0.17, 0.32, 0.50, 0.74, 1.06];
const VIER: &[f64] = &[0.24, 0.45, 0.72, 1.06];
const SECHS: &[f64] = &[0.13, 0.23, 0.37, 0.55, 0.78, 1.06];
const ACHT: &[f64] = &[0.09, 0.15, 0.23, 0.33, 0.46, 0.62, 0.82, 1.06];
const EINER: &[f64] = &[1.0];

/// an ordinary car
const WAGEN: Fahrart = Fahrart { vor: 52.0, zurueck: 9.0, anzug: 4.0, kraft: 36.0, bremse: 8.0, zug: 5.0, haelt: 1.0, gaenge: FUENF, schaltet: 0.22, drehzahl: [800.0, 6400.0], weich: 1.0, ruhe: 0.12 };
/// an ordinary lorry
const LASTER: Fahrart = Fahrart { vor: 25.0, zurueck: 4.5, anzug: 1.8, kraft: 12.0, bremse: 5.6, zug: 3.3, haelt: 0.95, gaenge: ACHT, schaltet: 0.42, drehzahl: [550.0, 2300.0], weich: 0.8, ruhe: 0.10 };
/// a machine: driven by oil, hardly any springs
const MASCHINE: Fahrart = Fahrart { vor: 9.0, zurueck: 7.0, anzug: 1.6, kraft: 7.0, bremse: 3.4, zug: 2.9, haelt: 0.95, gaenge: EINER, schaltet: 0.0, drehzahl: [850.0, 2300.0], weich: 0.45, ruhe: 0.045 };

pub fn fahrart(a: Wagenart) -> Fahrart {
    use Wagenart::*;
    match a {
        Kleinwagen => Fahrart { vor: 43.0, anzug: 4.7, kraft: 31.0, zug: 5.3, ..WAGEN },
        Limousine => Fahrart { vor: 60.0, zurueck: 10.0, anzug: 4.4, kraft: 46.0, ..WAGEN },
        Kombi => Fahrart { vor: 58.0, zurueck: 10.0, anzug: 4.2, kraft: 42.0, ..WAGEN },
        Gelaendewagen => Fahrart { vor: 50.0, anzug: 4.2, kraft: 40.0, zug: 4.4, weich: 0.55, ruhe: 0.15, ..WAGEN },
        Van => Fahrart { vor: 48.0, anzug: 3.5, kraft: 32.0, zug: 4.3, ruhe: 0.13, ..WAGEN },
        Pickup => Fahrart { vor: 47.0, anzug: 3.8, kraft: 34.0, bremse: 7.4, zug: 4.2, weich: 0.55, ruhe: 0.15, ..WAGEN },
        Lieferwagen => Fahrart { vor: 44.0, zurueck: 8.5, anzug: 3.3, kraft: 27.0, bremse: 7.4, zug: 4.1, drehzahl: [800.0, 4600.0], ruhe: 0.13, ..WAGEN },
        Kastenwagen | Rettungswagen => Fahrart { vor: 41.0, zurueck: 8.0, anzug: 3.0, kraft: 24.0, bremse: 7.0, zug: 3.9, gaenge: SECHS, drehzahl: [780.0, 4300.0], ruhe: 0.13, ..WAGEN },
        Pritsche => Fahrart { vor: 40.0, zurueck: 8.0, anzug: 3.0, kraft: 24.0, bremse: 7.0, zug: 4.0, gaenge: SECHS, drehzahl: [780.0, 4300.0], ruhe: 0.13, ..WAGEN },
        Wohnmobil => Fahrart { vor: 38.0, zurueck: 7.0, anzug: 2.6, kraft: 19.0, bremse: 6.6, zug: 3.6, gaenge: SECHS, drehzahl: [780.0, 4200.0], ruhe: 0.14, ..WAGEN },
        Sportwagen => Fahrart { vor: 66.0, zurueck: 11.0, anzug: 6.6, kraft: 85.0, bremse: 9.0, zug: 6.0, haelt: 1.12, gaenge: SECHS, schaltet: 0.10, drehzahl: [900.0, 7600.0], weich: 1.15, ruhe: 0.075, ..WAGEN },
        Oldtimer => Fahrart { vor: 34.0, zurueck: 7.0, anzug: 2.6, kraft: 17.0, bremse: 5.8, zug: 3.9, haelt: 0.88, gaenge: VIER, schaltet: 0.36, drehzahl: [750.0, 4600.0], ruhe: 0.14, ..WAGEN },
        Taxi => Fahrart { vor: 56.0, zurueck: 10.0, anzug: 4.0, kraft: 38.0, drehzahl: [750.0, 4800.0], ..WAGEN },
        Streifenwagen => Fahrart { vor: 62.0, zurueck: 10.0, anzug: 4.9, kraft: 56.0, zug: 5.3, haelt: 1.04, ..WAGEN },
        Hochdach => Fahrart { vor: 46.0, anzug: 3.5, kraft: 28.0, zug: 4.5, ..WAGEN },
        Motorrad => Fahrart { vor: 50.0, zurueck: 1.4, anzug: 6.8, kraft: 72.0, bremse: 8.0, zug: 6.2, haelt: 1.06, gaenge: SECHS, schaltet: 0.12, drehzahl: [1100.0, 9500.0], weich: 0.9, ruhe: 0.09 },
        Koffer => LASTER,
        Kuehlwagen => Fahrart { kraft: 11.5, ..LASTER },
        Kipper => Fahrart { kraft: 11.5, anzug: 1.8, weich: 0.62, ..LASTER },
        Tankwagen => Fahrart { vor: 24.5, kraft: 10.5, anzug: 1.6, zug: 3.0, ..LASTER },
        Fahrmischer => Fahrart { vor: 23.5, kraft: 9.5, anzug: 1.5, zug: 2.8, weich: 0.65, ..LASTER },
        Muellwagen => Fahrart { vor: 23.5, kraft: 10.0, anzug: 1.7, zug: 3.1, ..LASTER },
        Feuerwehr => Fahrart { vor: 28.0, kraft: 15.0, anzug: 2.2, bremse: 6.0, zug: 3.5, weich: 0.65, ..LASTER },
        Sattelzug => Fahrart { vor: 25.0, kraft: 9.5, anzug: 1.4, bremse: 5.0, zug: 2.8, ..LASTER },
        Autokran => Fahrart { vor: 22.5, kraft: 8.5, anzug: 1.3, bremse: 4.8, zug: 2.7, ..LASTER },
        Stadtbus => Fahrart { vor: 23.6, zurueck: 4.0, anzug: 1.5, kraft: 9.5, bremse: 5.0, zug: 2.9, gaenge: VIER, schaltet: 0.10, weich: 1.0, ruhe: 0.11, ..LASTER },
        Reisebus => Fahrart { vor: 28.0, zurueck: 4.0, anzug: 1.5, kraft: 11.5, bremse: 5.4, zug: 3.0, weich: 1.0, ruhe: 0.12, ..LASTER },
        Gabelstapler => Fahrart { vor: 6.4, zurueck: 6.2, anzug: 2.1, kraft: 7.5, bremse: 3.6, zug: 2.7, weich: 1.3, ruhe: 0.03, ..MASCHINE },
        Bagger => Fahrart { vor: 1.6, zurueck: 1.6, anzug: 1.2, kraft: 3.0, ..MASCHINE },
        Raupe => Fahrart { vor: 3.0, zurueck: 3.2, anzug: 1.4, kraft: 4.0, weich: 0.2, ..MASCHINE },
        Radbagger => Fahrart { vor: 9.6, zurueck: 7.5, anzug: 1.5, kraft: 6.5, ..MASCHINE },
        Radlader => Fahrart { vor: 11.0, zurueck: 9.5, anzug: 2.0, kraft: 8.5, weich: 0.35, ..MASCHINE },
        Walze => Fahrart { vor: 3.0, zurueck: 3.0, anzug: 1.0, kraft: 3.0, bremse: 2.4, ruhe: 0.02, ..MASCHINE },
        Traktor => Fahrart { vor: 13.8, zurueck: 7.0, anzug: 2.2, kraft: 11.0, bremse: 4.6, zug: 3.0, gaenge: ACHT, schaltet: 0.16, drehzahl: [800.0, 2200.0], weich: 0.25, ruhe: 0.07, ..MASCHINE },
        Maehdrescher => Fahrart { vor: 7.0, zurueck: 4.0, anzug: 1.3, kraft: 5.0, zug: 2.4, weich: 0.3, ruhe: 0.05, ..MASCHINE },
        _ => WAGEN,
    }
}

/// the values the army's vehicles have, for one of these
pub fn werte(a: Wagenart) -> Werte {
    let f = fahrart(a);
    let masse = a.mass().masse;
    // (of the articulated lorry the tractor unit alone: its trailer is a body of its own)
    let masse = if a == Wagenart::Sattelzug { ZUGMASCHINE } else { masse };
    Werte { masse, vor: f.vor, zurueck: f.zurueck, anzug: f.anzug, kraft: f.kraft, drehzahl: f.drehzahl, waffen: &[], gurt: 0, mg_vorrat: 0, wenden: 0.55, gegenlauf: true, kreis: 0.0, loescher: 0, ..JEEP }
}

/// the tractor unit of the articulated lorry (kg)
const ZUGMASCHINE: f64 = 7_600.0;

/// a steering wheel: its middle, how far it leans (radians), its radius, how far it turns for each turn of the wheels
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lenkrad {
    pub ort: Vec3,
    pub neigung: f64,
    pub halbmesser: f64,
    pub uebersetzung: f64,
}

/// the gauges' hands: where they turn, how far the panel leans, from where to where they go (radians), what they show there (km/h, turns a minute)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zeiger {
    pub tacho: Vec3,
    pub dreh: Vec3,
    pub neigung: f64,
    pub von: f64,
    pub bis: f64,
    pub kmh: f64,
    pub umdrehungen: f64,
}

/// where its lamps are on the left (on the right: the same with -x)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lampen {
    pub abblend: Vec<Vec3>,
    pub schluss: Vec<Vec3>,
    pub brems: Vec<Vec3>,
    pub rueckfahr: Vec<Vec3>,
    pub blink: Vec<Vec3>,
}

/// what a civil car's own file tells besides what the army's have
#[derive(Clone, Debug, PartialEq)]
pub struct Zivilbau {
    pub art: Wagenart,
    pub fahrart: Fahrart,
    /// where one stands beside it, looking that way (radians in its frame)
    pub ausstieg: Vec<(Vec3, f64)>,
    pub lenkrad: Lenkrad,
    pub zeiger: Zeiger,
    pub lampen: Lampen,
    /// the box round its windows: the middle, half the size
    pub haus: [Vec3; 2],
    /// how far from the middle its wheels are in the model (the physics' stand no nearer than SPUR_MIN)
    pub spur: Vec<f64>,
    /// the kingpin a semi-trailer turns about
    pub sattel: Option<Vec3>,
    /// joints that nobody moves by hand: what goes with the steering, what turns while the motor runs, the forklift's inner mast (half as far as its forks)
    pub knick: Option<usize>,
    pub dreht: Vec<usize>,
    pub halb_mit: Option<(usize, usize)>,
    /// the upper carriage the cabin sits on
    pub oberwagen: Option<usize>,
    /// the door beside the driver, the tail's
    pub fahrertuer: Option<usize>,
    pub hecktueren: Vec<usize>,
}

impl Zivilbau {
    pub fn lesen(d: &Daten, art: Wagenart) -> Result<Zivilbau, String> {
        let grad = core::f64::consts::PI / 180.0;
        let v3 = |w: Option<&Wert>, n: &str| w.and_then(|v| v.zahlen::<3>()).map(|a| Vec3::new(a[0], a[1], a[2])).ok_or_else(|| format!("{n}: [x, y, z] erwartet"));
        let z = |w: &Wert, n: &str| w.get(n).and_then(|v| v.zahl()).ok_or_else(|| format!("{n} fehlt"));
        let (l, u, li) = (d.get("LENKRAD").ok_or("LENKRAD fehlt")?, d.get("UHREN").ok_or("UHREN fehlt")?, d.get("LICHTER").ok_or("LICHTER fehlt")?);
        let reihe = |n: &str| li.get(n).and_then(|v| v.liste()).unwrap_or(&[]).iter().map(|v| v3(Some(v), n)).collect::<Result<Vec<_>, _>>();
        let ausstieg = d.get("AUSSTIEG").and_then(|v| v.liste()).unwrap_or(&[]).iter().filter_map(|v| v.zahlen::<4>()).map(|a| (Vec3::new(a[0], a[1], a[2]), a[3] * grad)).collect::<Vec<_>>();
        if ausstieg.is_empty() {
            return Err(String::from("AUSSTIEG fehlt"));
        }
        let namen: Vec<&str> = d.get("GELENKE").and_then(|v| v.liste()).unwrap_or(&[]).iter().map(|g| g.get("name").and_then(|v| v.text()).unwrap_or("")).collect();
        let wo = |n: &str| namen.iter().position(|g| *g == n);
        let spur = d.get("SPUR_JE").and_then(|v| v.liste()).unwrap_or(&[]).iter().filter_map(|v| v.zahl()).collect();
        // (the driver sits on the left; in the crane's own lorry too: its rear door is the crane's cab)
        let links = ausstieg[0].0.x > 0.0;
        Ok(Zivilbau {
            art,
            fahrart: fahrart(art),
            lenkrad: Lenkrad { ort: v3(l.get("ort"), "LENKRAD")?, neigung: z(l, "neigung")? * grad, halbmesser: z(l, "halbmesser")?, uebersetzung: z(l, "uebersetzung")? },
            zeiger: Zeiger { tacho: v3(u.get("tacho"), "UHREN")?, dreh: v3(u.get("dreh"), "UHREN")?, neigung: z(u, "neigung")? * grad, von: z(u, "von")? * grad, bis: z(u, "bis")? * grad, kmh: z(u, "kmh")?, umdrehungen: z(u, "umdrehungen")? },
            lampen: Lampen { abblend: reihe("abblend")?, schluss: reihe("schluss")?, brems: reihe("brems")?, rueckfahr: reihe("rueckfahr")?, blink: reihe("blink")? },
            haus: [v3(d.get("HAUS_MITTE"), "HAUS_MITTE")?, v3(d.get("HAUS_HALB"), "HAUS_HALB")?],
            spur,
            sattel: d.get("SATTEL").map(|v| v3(Some(v), "SATTEL")).transpose()?,
            knick: wo("vorderwagen"),
            dreht: ["trommel", "haspel"].iter().filter_map(|n| wo(n)).collect(),
            halb_mit: wo("innenmast").zip(wo("gabel")),
            oberwagen: wo("oberwagen").filter(|_| wo("tuer hl").is_none()),
            fahrertuer: if links { wo("tuer vl").or_else(|| wo("tuer vr")) } else { wo("tuer vr") },
            hecktueren: if matches!(art, Wagenart::Stadtbus | Wagenart::Reisebus) {
                ["tuer vr", "tuer hr"].iter().filter_map(|n| wo(n)).collect()
            } else {
                let v: Vec<usize> = ["klappe", "ladebordwand", "schuettung"].iter().filter_map(|n| wo(n)).collect();
                // (a van's two wings; the back doors of a car are its passengers')
                if v.is_empty() && matches!(art, Wagenart::Lieferwagen | Wagenart::Kastenwagen) { ["tuer hl", "tuer hr"].iter().filter_map(|n| wo(n)).collect() } else { v }
            },
            ausstieg,
        })
    }
}

// ---- what lies under its wheels

/// what a wheel rolls on
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Untergrund {
    #[default]
    Asphalt,
    Pflaster,
    Kopfstein,
    Kies,
    /// a track of earth, a ploughed or sown field, a meadow, a wood's floor
    Erde,
    Acker,
    Wiese,
    Wald,
}

impl Untergrund {
    /// what tyres hold on it dry and wet, what it costs to roll there (m/s²), how rough it is (m, up and down), over how many metres
    pub fn wie(self) -> ([f64; 2], f64, [f64; 2]) {
        match self {
            Untergrund::Asphalt => ([1.0, 0.74], 0.14, [0.0012, 1.7]),
            Untergrund::Pflaster => ([0.93, 0.64], 0.18, [0.0030, 0.55]),
            Untergrund::Kopfstein => ([0.86, 0.52], 0.24, [0.0065, 0.42]),
            Untergrund::Kies => ([0.72, 0.62], 0.42, [0.0085, 0.90]),
            Untergrund::Erde => ([0.74, 0.50], 0.48, [0.0150, 1.30]),
            Untergrund::Acker => ([0.62, 0.42], 1.15, [0.0320, 1.15]),
            Untergrund::Wiese => ([0.68, 0.40], 0.75, [0.0190, 1.60]),
            Untergrund::Wald => ([0.64, 0.46], 0.95, [0.0300, 1.40]),
        }
    }

    pub fn fest(self) -> bool {
        self <= Untergrund::Kopfstein
    }
}

/// what lies at a place of the land
pub fn untergrund(land: Land, x: f64, z: f64) -> Untergrund {
    use landstrich::typen::{Decke, Frucht, Grund};
    use landstrich::wege::{Art as Weg, Streifen};
    let l = land.0;
    let (px, pz) = (x as f32, z as f32);
    if let Some(s) = l.wege.an(px, pz) {
        return match (s.was, s.art) {
            (Streifen::Gruen | Streifen::Mittelgruen | Streifen::Bankett, _) => Untergrund::Wiese,
            (Streifen::Gehweg, _) | (_, Weg::Pflaster | Weg::Platten) => Untergrund::Pflaster,
            (_, Weg::Kopfstein) => Untergrund::Kopfstein,
            (_, Weg::Kies) => Untergrund::Kies,
            (_, Weg::Feldweg | Weg::Waldweg | Weg::Erde) => Untergrund::Erde,
            _ => Untergrund::Asphalt,
        };
    }
    for &n in l.ortskorb.an(px, pz) {
        let o = &l.orte[n as usize];
        let q = (px - o.x, pz - o.z);
        // (later ones lie over earlier ones)
        let Some(f) = o.bestand.flaechen.iter().rev().find(|f| landstrich::siedlung::geo::drin(&f.ecken, q)) else { continue };
        return match f.art {
            Grund::Pflaster | Grund::Hof | Grund::Platten | Grund::Badplatten | Grund::Verbund => Untergrund::Pflaster,
            Grund::Asphalt | Grund::Parkplatz | Grund::Beton | Grund::Startbahn | Grund::Landeplatz | Grund::Vorfeld | Grund::Ladezone | Grund::Tennisplatz | Grund::Exerzierplatz | Grund::Klaerbecken | Grund::Becken => Untergrund::Asphalt,
            Grund::Kies | Grund::Lagerplatz | Grund::Gleisschotter => Untergrund::Kies,
            Grund::Acker | Grund::Nutzgarten => Untergrund::Acker,
            Grund::Abraum | Grund::Brache | Grund::Spielplatz => Untergrund::Erde,
            _ => Untergrund::Wiese,
        };
    }
    match l.fluren.decke(px, pz) {
        Decke::Laubwald | Decke::Nadelwald | Decke::Mischwald | Decke::Kahlschlag => return Untergrund::Wald,
        Decke::Fels => return Untergrund::Kies,
        Decke::Feld => {}
        _ => return Untergrund::Wiese,
    }
    match l.fluren.feld(px, pz).map(|f| f.frucht) {
        None | Some(Frucht::Wiese | Frucht::Weide | Frucht::Heu | Frucht::Klee | Frucht::Brache | Frucht::Obstwiese | Frucht::Heide | Frucht::Moor) => Untergrund::Wiese,
        _ => Untergrund::Acker,
    }
}

/// -1 .. 1, smooth over a grid of ones: the same bits everywhere
fn rauschen(x: f64, z: f64) -> f64 {
    let ganz = |v: f64| { let i = v as i32; if (i as f64) > v { i - 1 } else { i } };
    let (i, k) = (ganz(x), ganz(z));
    let (u, v) = (x - i as f64, z - k as f64);
    let (u, v) = (u * u * (3.0 - 2.0 * u), v * v * (3.0 - 2.0 * v));
    let w = |a: i32, b: i32| (landstrich::noise::hash2(i + a, k + b, 0x5AF7) >> 8) as f64 / 8_388_608.0 - 1.0;
    (w(0, 0) * (1.0 - u) + w(1, 0) * u) * (1.0 - v) + (w(0, 1) * (1.0 - u) + w(1, 1) * u) * v
}

// ---- its state while it is driven

/// the lamps that shine (Haltung::lampen)
pub mod lampe {
    pub const ABBLEND: u16 = 1;
    pub const SCHLUSS: u16 = 2;
    pub const BREMS: u16 = 4;
    pub const RUECKFAHR: u16 = 8;
    pub const LINKS: u16 = 16;
    pub const RECHTS: u16 = 32;
    pub const TACHO: u16 = 64;
    /// a beacon, a bar of blue ones, a taxi's sign
    pub const DACH: u16 = 128;
}

/// how what moves by itself on a car stands
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Haltung {
    /// how far the steering is turned (radians, to the left), how far its wheels rolled (left, right; m), each one's height over its rest
    pub lenk: f64,
    pub weg: [f64; 2],
    pub hub: [[f64; crate::bauart::ACHSEN]; 2],
    /// its joints (Bauart::gelenke)
    pub gelenke: Vec<f64>,
    pub lampen: u16,
    /// what its gauges show (m/s, turns a minute)
    pub tempo: f64,
    pub drehzahl: f64,
    /// a motorcycle leans into its bend (radians, to the left)
    pub neigt: f64,
    /// where a semi-trailer stands (its own frame in the world)
    pub auflieger: Option<Iso>,
    /// so far its headlamps shine before something stands there (m, no more than SCHEIN)
    pub frei: f64,
    /// somebody sits in it; the player with his eyes in it
    pub besetzt: bool,
    pub innen: bool,
}

/// a car somebody drives, or drove a moment ago
#[derive(Clone, Debug, PartialEq)]
pub struct Fahrt {
    /// which car it is (autos.rs)
    pub nr: Nr,
    /// the pedals (0 .. 1)
    pub gas: f64,
    pub tritt: f64,
    /// the gear (-1 back, 0 none, 1 ..), so long the change still takes (s)
    pub gang: i8,
    pub schaltet: f64,
    /// what lies under it, how wet that is (0 .. 1)
    pub boden: Untergrund,
    pub nass: f64,
    /// its lamps are on; the bar on its roof
    pub licht: bool,
    pub dach: bool,
    /// ticks since somebody got in; the indicator: which side (1 left, -1 right), ticks
    pub seit: u32,
    pub blinkt: (i8, u32),
    pub neigt: f64,
    /// the horn sounds so long yet (ticks)
    pub hupt: u32,
    /// its semi-trailer
    pub auflieger: Option<crate::auflieger::Auflieger>,
    /// it burns, or it was crushed: whoever sits in it gets out; a shell went through it
    pub raus: bool,
    pub zuendet: bool,
    /// it stood in something: what is before its wheels meets nothing yet
    eng: bool,
    /// where it stands while its brake holds it
    haelt_bei: Option<Vec3>,
    /// what its headlamps meet: smoothed, and the last three looks (left, middle, right)
    frei: f64,
    blicke: [f64; 3],
    motor_gesagt: bool,
}

impl Fahrt {
    pub fn neu(nr: Nr) -> Fahrt {
        Fahrt { nr, gas: 0.0, tritt: 1.0, gang: 1, schaltet: 0.0, boden: Untergrund::Asphalt, nass: 0.0, licht: false, dach: false, seit: 0, blinkt: (0, 0), neigt: 0.0, hupt: 0, auflieger: None, raus: false, zuendet: false, eng: false, haelt_bei: None, frei: SCHEIN, blicke: [SCHEIN; 3], motor_gesagt: false }
    }

    /// how much the ground's roughness lifts a wheel there (m)
    pub fn rau(&self, x: f64, z: f64) -> f64 {
        let [hoch, weit] = self.boden.wie().2;
        hoch * rauschen(x / weit, z / weit)
    }
}

/// so long its motor takes to start (ticks), so long the driver's door stands open when somebody gets in or out
const ANLASSEN: u32 = 70;
const TUER: u32 = 55;
/// how much more a brake at the floor asks for than the tyres hold: nothing (its wheels do not lock)
const BLOCKIERT_NICHT: f64 = 0.93;
/// what a tyre holds on dry concrete (fahrwerk.rs)
const HAELT: f64 = 0.85;

impl Panzer {
    /// what the tyres hold of the ground they are on (Panzer::griff_boden), how much it holds them back
    pub(crate) fn zivil_boden(&mut self, land: Option<Land>, nass: f64, uhr: u64) {
        let Some(a) = self.bau.zivil.as_ref().map(|z| z.fahrart) else { return };
        let Some((land, f)) = land.zip(self.zivil.as_mut()) else { return };
        // (a few times a second: a wheel's breadth more or less nobody feels)
        if uhr.is_multiple_of(4) {
            f.boden = untergrund(land, self.unter_mir.x, self.unter_mir.z);
        }
        f.nass = nass;
        let g = f.boden.wie().0;
        let griff = (g[0] + (g[1] - g[0]) * nass) * a.haelt;
        // (coarse treads: soft ground gives them more to hold)
        self.griff_boden = if f.boden.fest() { griff } else { griff + (1.0 - griff) * 0.45 * (1.0 - a.weich).max(0.0) };
    }

    /// before the wheels turn: its lamps, its horn, what its steering moves
    pub(crate) fn zivil_tasten(&mut self, b: Option<&Befehl>, v: f64) {
        let bau = self.bau.clone();
        let (Some(z), Some(f)) = (bau.zivil.as_ref(), self.zivil.as_mut()) else { return };
        f.seit = f.seit.saturating_add(1);
        f.hupt = f.hupt.saturating_sub(1);
        let Some(b) = b else {
            (f.licht, f.dach, f.blinkt) = (false, false, (0, 0));
            return;
        };
        if b.nebel {
            f.licht = !f.licht;
        }
        // ---- the indicator: held to one side at a town's pace; off again once the wheels are straight
        let seite = if b.seite > 0.5 { -1 } else if b.seite < -0.5 { 1 } else { 0 };
        f.blinkt = match f.blinkt {
            (0, n) => if seite != 0 && v.abs() < 14.0 { if n > 30 { (seite, 0) } else { (0, n + 1) } } else { (0, 0) },
            (s, n) => if seite == -s || seite == 0 && self.lenk.abs() < 0.03 && n > 90 { (0, 0) } else { (s, n + 1) },
        };
        // ---- what bends goes with the steering
        if let Some(k) = z.knick {
            let g = &bau.gelenke[k];
            self.gelenke[k] = clamp(self.lenk, g.von, g.bis);
        }
        if self.drehzahl > 100.0 {
            for &k in &z.dreht {
                // (a reel turns while its cutter is down or being moved; a mixer's drum by itself, unless its driver turns it: one way it mixes, the other it empties)
                if (bau.gelenke[k].name == "haspel") == self.arbeitet {
                    let d = bau.gelenke[k].tempo * DT;
                    self.gelenke[k] = game::camera::wrap_angle(self.gelenke[k] + d);
                }
            }
        }
        if let Some((innen, gabel)) = z.halb_mit {
            self.gelenke[innen] = 0.5 * self.gelenke[gabel];
        }
    }

    /// the pedals, the gears, the road: how fast its wheels go (what is on tracks is steered as all of them are: Panzer::lenken)
    pub(crate) fn zivil_fahren(&mut self, b: Option<&Befehl>, v: f64) {
        let bau = self.bau.clone();
        let (Some(z), Some(mut f)) = (bau.zivil.as_ref(), self.zivil.take()) else { return };
        let (a, w) = (&z.fahrart, bau.w);
        let motor = self.teil(|t| t == Teil::Motor);
        let an = b.is_some() && motor > 0.0 && f.seit > ANLASSEN && !self.wasser.abgesoffen;
        if b.is_some() && motor <= 0.0 && f.seit > ANLASSEN && !f.motor_gesagt {
            (self.sagt, f.motor_gesagt) = (Some("Der Motor ist hin."), true);
        }
        let leer = Befehl { bremse: true, ..Befehl::default() };
        let b = b.unwrap_or(&leer);
        // ---- the feet: they press sooner than they let go of nothing at all
        let will = clamp(b.vor, -1.0, 1.0);
        let (gas, tritt, hinten) = if b.bremse { (0.0, 1.0, f.gang < 0) } else if will > 0.0 {
            if v > -0.6 { (will, 0.0, false) } else { (0.0, will, true) }
        } else if will < 0.0 {
            if v < 0.6 { (-will, 0.0, true) } else { (0.0, -will, false) }
        } else {
            // (at a standstill the foot stays on the brake: it does not roll off)
            (0.0, if v.abs() < 0.35 { 1.0 } else { 0.0 }, f.gang < 0)
        };
        let (gas, tritt) = if an { (gas, tritt) } else { (0.0, if v.abs() < 0.35 { 1.0 } else { tritt }) };
        f.gas = hin(f.gas, gas, if gas > f.gas { 3.4 } else { 7.0 } * DT);
        f.tritt = hin(f.tritt, tritt, if tritt > f.tritt { 6.0 } else { 9.0 } * DT);
        if hinten != (f.gang < 0) {
            (f.gang, f.schaltet) = (if hinten { -1 } else { 1 }, a.schaltet);
        }
        // ---- the gears
        let t = self.fahrt.abs();
        let voll = |g: i8| if g < 0 { 1.15 * w.zurueck } else { a.gaenge[(g.max(1) as usize - 1).min(a.gaenge.len() - 1)] * w.vor };
        // (uphill it is changed quickly: with its motor off the road for long, a heavy one would stand before the next gear is in)
        let hinauf = (9.81 * self.steigt * if f.gang < 0 { -1.0 } else { 1.0 }).max(0.0);
        let pause = a.schaltet * clamp(1.0 - 0.8 * hinauf, 0.12, 1.0);
        f.schaltet = (f.schaltet - DT).max(0.0);
        if f.gang > 0 && f.schaltet == 0.0 {
            // (with the pedal down the motor turns up, else it is changed early)
            if (f.gang as usize) < a.gaenge.len() && t > voll(f.gang) * (0.46 + 0.46 * f.gas) {
                (f.gang, f.schaltet) = (f.gang + 1, pause);
            } else if f.gang > 1 && t < voll(f.gang - 1) * (0.34 + 0.36 * f.gas) {
                // (braking it goes down as many as it takes)
                f.gang -= 1;
                f.schaltet = if f.tritt > 0.0 { 0.0 } else { 0.7 * pause };
            }
        }
        // ---- what pulls, what holds
        let matt = (0.35 + 0.65 * motor) / (1.0 + 0.30 * self.schaden.reifen.count_ones() as f64);
        let griff = HAELT * 9.81 * self.griff_boden;
        let treibt = bau.getrieben.iter().filter(|g| **g).count() as f64 / bau.n() as f64;
        let zieht = w.masse / (w.masse + self.last);
        // (uphill the lowest gear has more to give than one uses on the level)
        let mut zug = f.gas * matt * zieht * (a.anzug + 0.95 * hinauf).min(w.kraft / t.max(1.0));
        if f.schaltet > 0.0 || !an {
            zug = 0.0;
        }
        // (its wheels spin before they push harder than they hold; the air: at its top speed it takes all the motor has)
        zug = zug.min(griff * (0.35 + 0.65 * treibt));
        zug *= if f.gang < 0 { clamp((w.zurueck - t) / 0.8, 0.0, 1.0) } else if a.gaenge.len() == 1 { clamp((w.vor - t) / 0.6, 0.0, 1.0) } else { clamp((1.04 * w.vor - t) / 1.0, 0.0, 1.0) };
        let zug = if f.gang < 0 { -zug } else { zug };
        let luft = if a.gaenge.len() == 1 { 0.0 } else { w.kraft / (w.vor * w.vor * w.vor) * t * t };
        let boden = if f.boden.fest() { f.boden.wie().1 } else {
            // (it digs itself in nowhere: the heaviest crawls, uphill too, as long as its wheels hold enough to push it up at all)
            let kann = (a.anzug + 0.95 * hinauf).min(griff * (0.35 + 0.65 * treibt)) * zieht - if zug.abs() > hinauf { hinauf } else { 0.0 };
            (f.boden.wie().1 * a.weich * (1.0 + 0.35 * f.nass)).min((0.60 + 0.08 * f.nass) * kann.max(0.0))
        };
        let platt = 0.35 * self.schaden.reifen.count_ones() as f64;
        // (the motor holds it back, the more the lower the gear; what is driven by oil stands soon)
        let haengt = if f.gas > 0.02 || f.schaltet > 0.0 { 0.0 } else if a.gaenge.len() == 1 { 1.9 } else { (0.35 + 0.75 * t / voll(f.gang).max(1.0)).min(1.2) * if a.drehzahl[1] < 3000.0 { 0.6 } else { 0.8 } };
        let bremse = (a.bremse * (0.6 + 0.4 * zieht) * f.tritt).min(BLOCKIERT_NICHT * griff);
        let hang = 9.81 * self.steigt;
        let mut neu = self.fahrt + (zug - hang) * DT;
        let haelt = (boden + luft + platt + haengt + bremse) * DT;
        neu = if neu.abs() <= haelt { 0.0 } else { neu - haelt * neu.signum() };
        self.fahrt = clamp(clamp(neu, -self.schritt, self.schritt), -w.zurueck.max(0.0) * 1.6, w.vor * 1.25);
        let nass = crate::waten::hoechstens(self);
        if self.fahrt.abs() > nass {
            self.fahrt = hin(self.fahrt, clamp(self.fahrt, -nass, nass), 9.0 * DT);
        }
        // (held up by a wall its wheels slip, but do not race)
        self.fahrt = clamp(self.fahrt, v - 1.4, v + 1.4);
        self.fussbremse = f.tritt > 0.02;
        // ---- the steering; a flat front tyre pulls to its side
        let zerrt = if t > 1.0 { 0.10 * (f64::from(self.schaden.reifen & 1 != 0) - f64::from(self.schaden.reifen & 2 != 0)) } else { 0.0 };
        self.einschlagen(clamp(b.seite - zerrt, self.lenkt_bis[0], self.lenkt_bis[1]), v);
        self.wende = 0.0;
        for k in self.ketten.iter_mut() {
            k.tempo = self.fahrt;
            k.weg += self.fahrt * DT;
        }
        if !self.am_hubarm {
            self.vorn_weg = self.vorn_weg.map(|k| k + self.fahrt * DT);
        }
        // ---- the motor for the ears and the gauge
        let [ruhig, hoch] = w.drehzahl;
        let soll = if !an { 0.0 } else if a.gaenge.len() == 1 {
            ruhig + (hoch - ruhig) * (0.80 * f.gas).max(0.55 * t / w.vor).max(if self.arbeitet { 0.45 } else { 0.0 })
        } else if f.schaltet > 0.0 {
            (hoch * t / voll(f.gang)).max(ruhig)
        } else {
            // (starting off the clutch slips)
            (hoch * t / voll(f.gang)).max(ruhig + (hoch - ruhig) * 0.30 * f.gas).max(ruhig)
        };
        self.drehzahl = hin(self.drehzahl, soll, (hoch - ruhig) * if soll > self.drehzahl { 1.9 } else { 1.5 } * DT);
        self.gas = hin(self.gas, if an && f.schaltet == 0.0 { f.gas } else { 0.0 }, 6.0 * DT);
        self.zivil = Some(f);
    }

    /// after the step: whoever stands with the brake on stands (the tyres answer to a speed: down a slope it would creep some centimetres a second)
    pub(crate) fn zivil_halten(&mut self, sim: &mut Simulation) {
        let Some(f) = self.zivil.as_mut() else { return };
        let (Some((v, w)), Some(l)) = (sim.velocity(self.koerper), sim.iso(self.koerper)) else { return };
        let steht = f.tritt > 0.95 && self.fahrt.abs() < 0.05 && v.x * v.x + v.z * v.z < 0.03 && v.y.abs() < 0.2 && w.length() < 0.2 && l.rot.rotate(Vec3::Y).y > 0.9;
        if !steht {
            f.haelt_bei = None;
            return;
        }
        // (where something keeps it off that place, the place comes to it by and by)
        let o = f.haelt_bei.map_or(l.pos, |o| o.lerp(l.pos, 0.003));
        f.haelt_bei = Some(o);
        let d = Vec3::new(o.x - l.pos.x, 0.0, o.z - l.pos.z) * 5.0;
        // (pushed farther than that it stands where it was pushed to)
        if d.length() > 0.5 {
            f.haelt_bei = None;
            return;
        }
        sim.set_velocity(self.koerper, Vec3::new(d.x, v.y, d.z), w);
    }

    /// a motorcycle's rider keeps it up: it neither falls on its side, a foot on the ground, nor over its front wheel
    pub(crate) fn zivil_aufrecht(&self, sim: &mut Simulation, drin: bool) {
        if self.bau.art != Art::Zivil(Wagenart::Motorrad) || self.zerstoert() {
            return;
        }
        let (Some((v, w)), Some(l)) = (sim.velocity(self.koerper), sim.iso(self.koerper)) else { return };
        let (vorn, hoch, links) = (l.rot.rotate(VORN), l.rot.rotate(Vec3::Y), l.rot.rotate(Vec3::X));
        // (to its side, over its front: how far, what turns it back)
        let kippt = atan2(links.y, hoch.y);
        let nickt = atan2(vorn.y, sqrt(1.0 - (vorn.y * vorn.y).min(1.0)));
        // (on a street's camber and on its stand it may lean as the ground does)
        let darf = if drin { 0.10 } else { 0.25 };
        let mut w = w;
        if kippt.abs() > darf {
            w += vorn * ((clamp(-6.0 * (kippt - darf * kippt.signum()), -3.0, 3.0) - w.dot(vorn)) * 0.3);
        }
        if nickt.abs() > 0.45 {
            w += links * ((clamp(5.0 * (nickt - 0.45 * nickt.signum()), -3.0, 3.0) - w.dot(links)) * 0.3);
        }
        if kippt.abs() > darf || nickt.abs() > 0.45 {
            sim.set_velocity(self.koerper, v, w);
        }
    }

    /// after the step: a motorcycle leans, its doors
    pub(crate) fn zivil_nach(&mut self, sim: &Simulation, drin: bool) {
        let bau = self.bau.clone();
        let (Some(z), Some(f)) = (bau.zivil.as_ref(), self.zivil.as_mut()) else { return };
        if z.art == Wagenart::Motorrad {
            let l = sim.iso(self.koerper).unwrap_or(Iso::IDENTITY);
            let (v, d) = sim.velocity(self.koerper).unwrap_or_default();
            let soll = if drin { atan2(v.dot(l.rot.rotate(VORN)) * d.y, 9.81) } else { STAENDER };
            f.neigt += clamp((clamp(soll, -0.85, 0.85) - f.neigt) * 0.08, -2.4 * DT, 2.4 * DT);
        }
        for (k, g) in bau.gelenke.iter().enumerate() {
            if g.nutzen != crate::bauart::Nutzen::Auf {
                continue;
            }
            let auf = z.fahrertuer == Some(k) && f.seit < TUER || self.offen && z.hecktueren.contains(&k);
            // (what swings goes fast, a tail lift slowly; it shuts as it drives off)
            self.gelenke[k] = hin(self.gelenke[k], if auf { g.bis } else { g.ruhe }, g.tempo * if g.name.starts_with("tuer") || g.name == "klappe" { 1.8 } else { 1.0 } * DT);
        }
        self.offen &= self.fahrt.abs() < 2.0;
    }

    /// how far its headlamps shine: one look ahead a tick, left, middle, right in turn (the road rising before it is none)
    pub(crate) fn zivil_schein(&mut self, sim: &Simulation) {
        let l = self.lage(sim);
        let Some((z, f)) = self.bau.zivil.as_ref().zip(self.zivil.as_mut()).filter(|(_, f)| f.licht) else { return };
        let (h, k) = (z.art.mass().halb, (f.seit % 3) as usize);
        let von = l.transform_point(Vec3::new((k as f64 - 1.0) * 0.8 * h[0], 0.8, h[2] + 0.12));
        let hier = self.koerper;
        let steht = |(b, h): (physics::BodyId, physics::RayHit)| (b != hier && h.normal.y < 0.5).then_some(h.t);
        f.blicke[k] = sim.world().ray_cast(von, l.rot.rotate(VORN), SCHEIN, &physics::Filter::mask(u32::MAX)).and_then(steht).unwrap_or(SCHEIN);
        let nah = f.blicke[0].min(f.blicke[1]).min(f.blicke[2]);
        f.frei += (nah - f.frei) * 0.12;
    }

    /// how what moves on it stands now
    pub(crate) fn zivil_haltung(&self, sim: &Simulation, drin: bool) -> Haltung {
        let Some(f) = self.zivil.as_ref() else { return Haltung::default() };
        let an = drin && self.teil(|t| t == Teil::Motor) > 0.0 || drin && f.seit < ANLASSEN;
        let blinkt = f.blinkt.1 % 90 < 45;
        let mut l = 0;
        for (da, bit) in [
            (f.licht, lampe::ABBLEND | lampe::SCHLUSS),
            (an, lampe::TACHO),
            (drin && f.tritt > 0.05, lampe::BREMS),
            (drin && f.gang < 0, lampe::RUECKFAHR),
            (f.blinkt.0 > 0 && blinkt, lampe::LINKS),
            (f.blinkt.0 < 0 && blinkt, lampe::RECHTS),
            (f.dach || f.licht && self.bau.art == Art::Zivil(Wagenart::Taxi), lampe::DACH),
        ] {
            if da {
                l |= bit;
            }
        }
        Haltung {
            lenk: self.lenk,
            weg: [self.ketten[0].weg, self.ketten[1].weg],
            hub: [0, 1].map(|s| self.ketten[s].rollen.map(|r| r.hub)),
            gelenke: self.gelenke.clone(),
            lampen: l,
            tempo: self.fahrt.abs(),
            drehzahl: self.drehzahl,
            neigt: f.neigt,
            auflieger: f.auflieger.as_ref().and_then(|a| a.lage(sim)),
            frei: f.frei,
            besetzt: drin,
            innen: drin && self.platz == Platz::Fahrer,
        }
    }

    /// the frame its cabin stands in: an excavator's goes round with what is on its tracks, a motorcyclist leans with it
    pub(crate) fn zivil_kabine(&self, l: &Iso) -> Iso {
        let Some(z) = self.bau.zivil.as_ref() else { return *l };
        let l = match z.oberwagen {
            Some(k) => { let g = &self.bau.gelenke[k]; let q = Quat::from_axis_angle(g.achse, self.gelenke[k]); l.mul(&Iso::new(g.ort - q.rotate(g.ort), q)) }
            None => *l,
        };
        match self.zivil.as_ref().filter(|f| f.neigt != 0.0) {
            Some(f) => l.mul(&Iso::new(Vec3::ZERO, Quat::from_axis_angle(VORN, -f.neigt))),
            None => l,
        }
    }
}

/// how far down a driver looks at first (radians): his gauges stand in the lower part of what he sees, not under it
pub(crate) fn blick(b: &crate::bauart::Bauart) -> f64 {
    let Some(z) = b.zivil.as_ref() else { return 0.0 };
    let d = z.zeiger.tacho.lerp(z.zeiger.dreh, 0.5) - b.sehschlitz;
    clamp(atan2(d.y, d.z.abs().max(0.2)) + 0.40, if z.art == Wagenart::Motorrad { -0.34 } else { -0.26 }, 0.0)
}

/// a motorcycle on its stand leans to the left (radians)
pub const STAENDER: f64 = 0.104_719_755;
/// ... and its bars are turned to the left (radians)
pub const EINGESCHLAGEN: f64 = 0.349_065_85;

/// it was stopped by `ruck` (m/s) all at once: what its dents do to it
pub(crate) fn aufprall(p: &mut Panzer, delle: &mut Arc<Delle>, ruck: f64) {
    let Some(a) = p.bau.art.wagen() else { return };
    let m = a.mass();
    // ---- a deep one beside a wheel tears its tyre
    let mut platzt = 0u8;
    for s in delle.stoss[..delle.stoesse as usize].iter().filter(|s| s.tief > 0.20) {
        for (n, (x, r)) in [(1.0, 1), (-1.0, 1), (1.0, 0), (-1.0, 0)].into_iter().enumerate() {
            let q = [s.ort[0] as f64 - x * m.halb[0], s.ort[2] as f64 - m.achsen[r]];
            if q[0].abs() < 0.35 && q[1].abs() < m.rad + 0.25 || s.tief > 0.34 && q[0].abs() < 0.6 && q[1].abs() < m.rad + 0.7 {
                platzt |= 1 << n;
            }
        }
    }
    if platzt & !delle.reifen != 0 {
        let d = Arc::make_mut(delle);
        d.reifen |= platzt;
        d.nr += 1;
    }
    zustand_aus(p, delle);
    autos::anstossen(p, clamp(ruck / 7.0, 0.12, 1.0));
}

/// what follows from its dents for its motor and its tyres
pub(crate) fn zustand_aus(p: &mut Panzer, delle: &Delle) {
    let Some(a) = p.bau.art.wagen() else { return };
    let m = a.mass();
    let hinten = p.bau.n() - 1;
    for (bit, neu) in [(1, 1u16), (2, 2), (4, 1 << (2 * hinten)), (8, 2 << (2 * hinten))] {
        if delle.reifen & bit != 0 {
            p.schaden.reifen |= neu;
        }
    }
    // ---- the motor: how deep the dents before it are, how far what is over it was pressed down
    let [_, z0, z1] = m.motor;
    let tief = delle.stoss[..delle.stoesse as usize].iter().filter(|s| {
        let t = s.ort[2] as f64 / m.halb[2];
        t > z0 - 0.12 && t < z1 + 0.12
    }).map(|s| s.tief as f64).fold(0.0, f64::max);
    let mut platt: f64 = 0.0;
    for (k, r) in delle.h.iter().enumerate() {
        let t = m.mitte(0, k)[1] / m.halb[2];
        if t > z0 && t < z1 {
            platt = platt.max(m.oben(t) - r[2].min(r[3]) as f64);
        }
    }
    // (a large one is sturdier)
    let haelt = if m.gross { 1.35 } else { 1.0 };
    let ganz = (1.0 - (tief / haelt - 0.12).max(0.0) / 0.40 - (platt - 0.10).max(0.0) / 0.25).clamp(0.0, 1.0);
    let brennt = delle.feuer > 0.0 || delle.brand > 0.0;
    for (q, h) in p.bau.module.iter().zip(p.schaden.teile.iter_mut()) {
        if q.teil == Teil::Motor {
            *h = if brennt { 0.0 } else { h.min(ganz) };
        }
    }
}

// ---- the game's part

/// which cars one could get into now; the weather
#[derive(Debug, Default)]
pub struct Gefahren {
    /// how wet the ground is (0 dry .. 1), whether it is dark: whoever draws the picture says so
    pub nass: f64,
    pub dunkel: bool,
    /// the hints beside the nearest ones, whose they are
    zettel: Vec<Entity>,
    pub nah: Vec<Nr>,
    /// the army's vehicle he was in before (Gefecht::mein is that one again once the car is a parked one)
    vorher: usize,
    /// ticks the last one has stood empty
    leer: u32,
    /// where the empty one was last found somewhere else, so many ticks ago
    steht: Option<(Vec3, u32)>,
}

/// how many hints there are at most, how near a car is for one (m, from its box)
const ZETTEL: usize = 6;
const NAH: f64 = 2.6;
/// after so many ticks at rest it is a parked one again
const RUHT: u32 = 360;
/// what takes at least so many ticks for five centimetres does not roll, it leans on something
const KRIECHT: u32 = 60;

/// can somebody still get in: not burnt, not pressed flat, on its wheels
pub fn fahrbar(w: &Wagen) -> bool {
    w.art.texte().is_some_and(|_| worte(w.art)[0] != "") && w.delle.brand < 0.15 && w.delle.feuer <= 0.0 && w.delle.hoechste() > 0.78 * w.art.mass().halb[1] && w.lage.rot.rotate(Vec3::Y).y > 0.5
}

/// would a body with this shape stand in the ground, a heap, a wall; in a thing that stands about
fn steckt(sim: &Simulation, form: &physics::Shape, k: physics::BodyId) -> [bool; 2] {
    let mut v = Vec::new();
    if let Some(l) = sim.iso(k) {
        sim.world().overlap(form, &l, &Filter::mask(EBENE_WELT | EBENE_DECK).excluding(k), &mut v);
    }
    let netz = |k: &physics::BodyId| sim.world().body(*k).is_some_and(|b| matches!(b.shape, physics::Shape::Mesh(_)));
    [v.iter().any(netz), v.iter().any(|k| !netz(k))]
}

/// it lies on its side or on its roof, and is light enough for one man with a lever
fn liegt_auf_der_seite(w: &Wagen) -> bool {
    w.art.mass().tief == 0.0 && w.art.mass().masse < 3_000.0 && w.art.texte().is_some() && w.lage.rot.rotate(Vec3::Y).y <= 0.5
}

/// farther than this (m) nothing takes light from its headlamps
const SCHEIN: f64 = 36.0;

/// water as deep as this one still stands in (m)
const WATET: f64 = 2.0;

/// the same places close by its side: between two parked cars one squeezes in and out
fn eng_daneben(v: &[(Vec3, f64)], a: Wagenart) -> Vec<(Vec3, f64)> {
    let x = a.mass().halb[0] + 0.33;
    v.iter().filter(|(p, _)| p.x.abs() > x).map(|(p, g)| (Vec3::new(x * p.x.signum(), p.y, p.z), *g)).collect()
}

/// how far a place is from its box (m)
fn abstand(a: Wagenart, l: &Iso, p: Vec3) -> f64 {
    let (h, q) = (a.mass().halb, l.inverse_transform_point(p));
    let d = [(q.x.abs() - h[0]).max(0.0), (q.y - h[1]).max(-q.y - 1.9).max(0.0), (q.z.abs() - h[2]).max(0.0)];
    sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
}

impl Spiel {
    /// (each tick, before the vehicles) the hints beside the parked cars; those that stand empty become parked ones again
    pub(crate) fn gefahren_tick(&mut self) {
        self.gefahren_abstellen();
        let zu_fuss = self.modus == Modus::ZuFuss && self.karte.as_ref().is_some_and(|k| k.land_boden.is_some() || !self.autos.wagen.is_empty());
        if !zu_fuss {
            for &e in &self.gefahren.zettel {
                if let Some(mut u) = self.dinge.get_mut::<Usable>(e) {
                    u.enabled = false;
                }
            }
            self.gefahren.nah.clear();
            return;
        }
        if !self.takt.is_multiple_of(8) {
            return;
        }
        let p = self.figur.position;
        // ---- those somebody touched, those of the land
        let mut v: Vec<(f64, Nr, Wagenart, Iso, Option<physics::BodyId>, bool)> = Vec::new();
        for (nr, w) in &self.autos.wagen {
            if (w.lage.pos.x - p.x).abs() < 12.0 && (w.lage.pos.z - p.z).abs() < 12.0 && w.gefahren.is_none() {
                let (faehrt, kippt) = (fahrbar(w), liegt_auf_der_seite(w));
                let d = abstand(w.art, &w.lage, p);
                if (faehrt || kippt) && d < NAH {
                    v.push((d, *nr, w.art, w.lage, w.koerper(), kippt));
                }
            }
        }
        if let Some(b) = self.karte.as_ref().and_then(|k| k.land_boden.as_ref()) {
            for (nr, art, _, lage) in b.wagen_nahe(p, 12.0) {
                let d = abstand(art, &lage, p);
                if d < NAH && worte(art)[0] != "" {
                    v.push((d, nr, art, lage, b.wagen_koerper(nr), false));
                }
            }
        }
        v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        v.truncate(ZETTEL);
        while self.gefahren.zettel.len() < v.len() {
            let e = self.dinge.spawn_with((Pose::new(Transform::IDENTITY), Usable::boxed(Vec3::ZERO, Vec3::new(0.1, 0.1, 0.1), "", "")));
            self.gefahren.zettel.push(e);
        }
        self.gefahren.nah = v.iter().map(|w| w.1).collect();
        for (n, &e) in self.gefahren.zettel.iter().enumerate() {
            let da = v.get(n);
            if let Some(mut u) = self.dinge.get_mut::<Usable>(e) {
                u.enabled = da.is_some();
                if let Some(&(_, nr, art, _, k, kippt)) = da {
                    let h = art.mass().halb;
                    // (over a low one one looks: its hint reaches as high as a man's eyes)
                    let hoch: f64 = (0.5 * h[1] + 0.12).max(0.95);
                    *u = Usable::boxed(Vec3::new(0.0, hoch, 0.0), Vec3::new(h[0] + 0.12, hoch, h[2] + 0.12), if kippt { "Auf die Räder stellen" } else { worte(art)[1] }, &format!("{}:{}:{}", if kippt { "aufrichten" } else { "wagen" }, nr.0, nr.1)).with_reach(crate::spiel::REICHWEITE);
                    u.body = k;
                }
            }
            if let (Some(w), Some(mut q)) = (da, self.dinge.get_mut::<Pose>(e)) {
                q.now = Transform::new(w.3.pos, w.3.rot);
                q.prev = q.now;
            }
        }
    }

    /// ("wagen:.." or "aufrichten:..") the key beside a parked car
    pub(crate) fn wagen_benutzen(&mut self, aktion: &str) -> bool {
        let (steigt, rest) = match (aktion.strip_prefix("wagen:"), aktion.strip_prefix("aufrichten:")) {
            (Some(r), _) => (true, r),
            (_, Some(r)) => (false, r),
            _ => return false,
        };
        let nr = rest.split_once(':').and_then(|(a, b)| Some((a.parse::<u16>().ok()?, b.parse::<u32>().ok()?)));
        match nr {
            Some(nr) if steigt => { self.wagen_einsteigen(nr); }
            Some(nr) => if let Some(w) = self.autos.wagen.get_mut(&nr) { w.hochstemmen(&mut self.sim) },
            None => {}
        }
        true
    }

    /// the player gets into the car of this number and it is one that drives, there where it stands
    pub fn wagen_einsteigen(&mut self, nr: Nr) -> bool {
        if self.modus != Modus::ZuFuss {
            return false;
        }
        if self.gefecht.is_none() {
            self.gefecht_anlegen();
        }
        // ---- one of the land's becomes one that was touched
        if !self.autos.wagen.contains_key(&nr) {
            let Some(b) = self.karte.as_mut().and_then(|k| k.land_boden.as_mut()) else { return false };
            let Some((_, art, farbe, lage)) = b.wagen_nahe(self.figur.position, 14.0).into_iter().find(|w| w.0 == nr) else { return false };
            b.wagen_nehmen(&mut self.sim, nr);
            let mut w = Wagen::neu(art, farbe, lage);
            w.liegen(&mut self.sim);
            self.autos.wagen.insert(nr, w);
        }
        let Some((art, lage, eigen)) = self.autos.wagen.get(&nr).filter(|w| w.gefahren.is_none() && fahrbar(w)).map(|w| (w.art, w.lage, w.koerper())) else { return false };
        let kennung = Art::Zivil(art);
        let Some(bau) = self.gefecht.as_ref().and_then(|g| g.bau.get(kennung.nr())).cloned() else { return false };
        // (through a door that opens)
        let Some(z) = bau.zivil.as_ref() else { return false };
        let mut nur: Vec<(Vec3, f64)> = z.ausstieg.iter().copied().chain(z.ausstieg.iter().map(|(p, g)| (Vec3::new(-p.x, p.y, p.z), -g))).collect();
        nur.extend(eng_daneben(&nur, art));
        if self.freier_platz(&lage, &nur, eigen, art.mass().halb[2] - 0.2, WATET).is_none() {
            self.melde("Hier geht keine Tür auf.", Vec::new());
            return false;
        }
        // (the ones he left stand as parked ones from now on)
        for _ in 0..4 {
            if !self.gefahren_loslassen(true) {
                break;
            }
        }
        let Some(g) = self.gefecht.as_mut() else { return false };
        let Some(w) = self.autos.wagen.get_mut(&nr) else { return false };
        w.hergeben(&mut self.sim);
        // ---- the vehicle at the very same place
        let n = g.panzer.len();
        let hin_ = lage.rot.rotate(VORN);
        let gier = atan2(-hin_.x, -hin_.z);
        let mut p = Panzer::neu(&mut self.sim, &mut self.dinge, &bau, n, lage.pos, gier);
        self.sim.set_iso(p.koerper, Iso::new(lage.transform_point(bau.mitte), lage.rot));
        // (where its bucket stands in a heap, its nose under a ledge: without what is before its wheels, till it is out of there)
        let ganz = w.huelle_gefahren(&bau, 0);
        let mut eng = 0;
        if ganz.as_ref().is_some_and(|f| steckt(&self.sim, f, p.koerper)[1]) {
            // (a machine among the pallets of its building site: what it stands in gives way under it)
            if let Some(b) = self.karte.as_mut().and_then(|k| k.land_boden.as_mut()) {
                let h = art.mass().halb;
                b.unter(&mut self.sim, lage.pos, [-sincos(gier).0, -sincos(gier).1], [h[0], h[2]], [0.0; 2], 25_000.0);
            }
        }
        while eng < 2 && w.huelle_gefahren(&bau, eng).is_some_and(|f| steckt(&self.sim, &f, p.koerper)[usize::from(eng > 0)] || eng == 0 && steckt(&self.sim, &f, p.koerper)[1]) {
            eng += 1;
        }
        if let Some(f) = w.huelle_gefahren(&bau, eng) {
            self.sim.set_shape(p.koerper, f);
        }
        // (on the cars' layer: a heavy tank drives over it as over the others)
        let ebene = if art.mass().gross { EBENE_AUTO | crate::welt::EBENE_LADUNG } else { EBENE_AUTO };
        self.sim.set_layers(p.koerper, ebene, crate::fracht::maske(&bau) | EBENE_AUTO | EBENE_PANZER);
        let mut f = Fahrt::neu(nr);
        f.eng = eng > 0;
        f.licht = self.gefahren.dunkel;
        if art == Wagenart::Motorrad {
            (f.neigt, p.lenk) = (STAENDER, EINGESCHLAGEN);
        }
        if let Some(h) = &w.haltung {
            // (its arm, its forks as somebody left them)
            if h.gelenke.len() == p.gelenke.len() {
                p.gelenke.copy_from_slice(&h.gelenke);
            }
            (p.ketten[0].weg, p.ketten[1].weg, p.lenk) = (h.weg[0], h.weg[1], h.lenk);
        }
        if let Some(s) = z.sattel {
            f.auflieger = crate::auflieger::Auflieger::neu(&mut self.sim, p.koerper, &lage, s, bau.mitte, w.haltung.as_ref().and_then(|h| h.auflieger));
        }
        p.zivil = Some(Box::new(f));
        p.unter_mir = lage.pos;
        zustand_aus(&mut p, &w.delle);
        w.gefahren = Some((p.koerper, bau.mitte));
        w.haltung = Some(Arc::new(p.zivil_haltung(&self.sim, true)));
        g.zivil_dazu(p, kennung, (lage.pos, gier));
        // ---- the player in it
        if g.panzer.get(g.mein).is_none_or(|p| p.zivil.is_none()) {
            self.gefahren.vorher = g.mein;
        }
        g.mein = n;
        self.gefahren.leer = 0;
        self.panzer_einsteigen();
        let b = &bau;
        self.kamera.min_distance = b.halb.z + 1.6;
        self.kamera.distance = 1.75 * b.halb.z.max(art.mass().halb[2]) + 2.7 + 0.35 * art.mass().halb[1];
        self.kamera.max_distance = 2.6 * self.kamera.distance;
        self.kamera.pitch = kamera::NICK_PANZER;
        self.kamera_setzen();
        true
    }

    /// how high over its ground point the camera turns about a car (None: the army's)
    pub(crate) fn wagen_drehpunkt(&self) -> Option<f64> {
        let a = self.panzer()?.bau.art.wagen()?;
        Some(0.78 * a.mass().halb[1] + 0.45)
    }

    /// the first of these places beside a car where somebody can stand: solid ground, room, nothing between, seen from inside it (`lang`: so far before and behind its middle), the water no deeper than `tief` (more than
    /// WATET: he swims there) -> it, his yaw
    fn freier_platz(&self, l: &Iso, plaetze: &[(Vec3, f64)], eigen: Option<physics::BodyId>, lang: f64, tief: f64) -> Option<(Vec3, f64)> {
        // (one that leans or lies: the places beside it as seen from above)
        let v = l.rot.rotate(VORN);
        let flach = if l.rot.rotate(Vec3::Y).y > 0.8 { *l } else { Iso::new(l.pos, Quat::from_axis_angle(Vec3::Y, atan2(v.x, v.z))) };
        let filter = |maske: u32| match eigen { Some(k) => Filter::mask(maske).excluding(k), None => Filter::mask(maske) };
        plaetze.iter().find_map(|(q, g)| {
            let p = flach.transform_point(Vec3::new(q.x, q.y + 1.0, q.z));
            let boden = self.sim.world().ray_cast(p + Vec3::new(0.0, 1.2, 0.0), -Vec3::Y, 3.9, &filter(EBENE_WELT | EBENE_DECK)).map(|(_, h)| h.point);
            let nass = self.schwimmhoehe(p.x, p.z).map(|y| Vec3::new(p.x, y, p.z)).filter(|n| boden.is_none_or(|b| b.y < n.y));
            if nass.is_some() && tief <= WATET {
                return None;
            }
            if let (Some(k), Some(b), None) = (self.karte.as_ref(), boden, nass) {
                if k.gelaende.spiegel(p.x, p.z).is_some_and(|s| s - b.y > tief) {
                    return None;
                }
            }
            let punkt = nass.or(boden)?;
            // (on the side of a heap his feet are round: a little higher he does not stand in it, and slides the rest)
            let st = [0.01, 0.25, 0.50].into_iter().map(|h| CharacterState::new(punkt + Vec3::new(0.0, h, 0.0))).find(|st| {
                let mut im = Vec::new();
                self.sim.world().overlap(&self.ctl.capsule(false), &self.ctl.capsule_iso(st), &filter(IM_WEG), &mut im);
                im.is_empty()
            })?;
            // (no wall between the seat and there)
            let von = flach.transform_point(Vec3::new(0.0, 1.15, clamp(q.z, -lang, lang)));
            let weg = Vec3::new(punkt.x, punkt.y.max(flach.pos.y) + 1.0, punkt.z) - von;
            if self.sim.world().ray_cast(von, weg.normalize_or_zero(), weg.length(), &filter(EBENE_WELT | EBENE_TUER)).is_some() {
                return None;
            }
            // (his back to the car)
            let r = flach.rot.rotate(Vec3::new(sincos(*g).0, 0.0, sincos(*g).1));
            Some((st.position, atan2(-r.x, -r.z)))
        })
    }

    /// out of a civil car (`muss`: it burns, it is being crushed) -> he stands beside it; None: the player is in none
    pub fn wagen_aussteigen(&mut self, muss: bool) -> Option<bool> {
        let p = self.panzer().filter(|p| p.zivil.is_some())?;
        let (l, bau, k) = (p.lage(&self.sim), p.bau.clone(), p.koerper);
        let v = self.sim.velocity(k).map_or(0.0, |v| v.0.length());
        if v > 1.2 && !muss {
            self.melde("Erst anhalten.", Vec::new());
            return Some(false);
        }
        let z = bau.zivil.as_ref()?;
        let m = z.art.mass().halb;
        let halbe = core::f64::consts::FRAC_PI_2;
        let (x, lang) = (m[0] + 0.62, m[2] + 0.62);
        let mut v = z.ausstieg.clone();
        v.extend(z.ausstieg.iter().map(|(p, g)| (Vec3::new(-p.x, p.y, p.z), -g)));
        v.extend(eng_daneben(&v, z.art));
        for zz in [0.0, -0.5 * m[2], 0.5 * m[2]] {
            v.extend([(Vec3::new(x, 0.0, zz), halbe), (Vec3::new(-x, 0.0, zz), -halbe)]);
        }
        v.extend([(Vec3::new(0.0, 0.0, -lang), 2.0 * halbe), (Vec3::new(0.0, 0.0, lang), 0.0)]);
        // (one that is wedged in: over its bonnet, its tail, as far as there is room)
        let weiter: Vec<(Vec3, f64)> = (0..24).map(|n| {
            let (s, c) = sincos(n as f64 * halbe / 3.0);
            let r = (n / 12) as f64;
            (Vec3::new(s * (x + 0.7 + 1.4 * r), 0.0, c * (lang + 0.7 + 1.4 * r)), atan2(s, c))
        }).collect();
        // (the driver's door may be blocked: the other one; into the water only where there is nothing else)
        let platz = [(&v, 0.05), (&v, 0.5), (&v, WATET), (&weiter, 0.05), (&weiter, 0.5), (&weiter, WATET), (&v, f64::MAX), (&weiter, f64::MAX)]
            .into_iter().find_map(|(v, t)| self.freier_platz(&l, v, Some(k), m[2] - 0.2, t));
        // (and whoever has to get out stands on its roof)
        let Some((ort, gier)) = platz.or_else(|| muss.then(|| (l.pos + Vec3::new(0.0, 2.0 * m[1] + 0.05, 0.0), 0.0))) else {
            if !muss {
                self.melde("Hier kann man nicht aussteigen.", Vec::new());
            }
            return Some(false);
        };
        self.figur = CharacterState::new(ort);
        self.gier = gier;
        if let Some(p) = self.gefecht.as_mut().and_then(|g| g.panzer.get_mut(g.mein)) {
            (p.arbeitet, p.platz, p.offen) = (false, Platz::Kommandant, false);
            if let Some(f) = p.zivil.as_mut() {
                f.seit = 0;
            }
        }
        self.gefahren.leer = 0;
        self.zu_fuss();
        Some(true)
    }

    /// one that burns or is driven over: its driver is out
    fn gefahren_raus(&mut self) {
        let mein = self.modus == Modus::ImPanzer;
        if mein && self.panzer().is_some_and(|p| p.zivil.as_ref().is_some_and(|f| f.raus)) && self.wagen_aussteigen(true) == Some(true) {
            self.melde("Gerade noch herausgekommen.", Vec::new());
        }
    }

    /// those at the end of the list that stand empty for a while: parked ones again
    fn gefahren_abstellen(&mut self) {
        self.gefahren_raus();
        let drin = self.modus == Modus::ImPanzer;
        let Some(g) = self.gefecht.as_ref() else { return };
        let Some(p) = g.panzer.last().filter(|p| p.zivil.is_some() && !(drin && g.mein + 1 == g.panzer.len())) else { return };
        // (between two steps a tick's weight is on its way down: that is no motion)
        let ruhig = self.sim.velocity(p.koerper).is_none_or(|(v, w)| v.x * v.x + v.z * v.z < 0.01 && v.y.abs() < 0.12 && w.length() < 0.12);
        // (or it stays where it is although something keeps pushing it: five centimetres take it a second at least)
        let ort = p.lage(&self.sim).pos;
        let (von, seit) = self.gefahren.steht.map_or((None, 0), |q| (Some(q.0), q.1 + 1));
        let fort = von.is_none_or(|q| (q - ort).length() >= 0.05);
        let ruhig = ruhig || !fort || seit >= KRIECHT;
        self.gefahren.steht = Some(match von { Some(q) if !fort => (q, seit), _ => (ort, 0) });
        self.gefahren.leer = if ruhig { self.gefahren.leer + 1 } else { 0 };
        let muss = p.zivil.as_ref().is_some_and(|f| f.raus);
        if self.gefahren.leer > RUHT || muss {
            self.gefahren_loslassen(muss);
        }
    }

    /// the last of the vehicles, when it is a civil car nobody sits in and nothing holds, is a parked one again (`sofort`: also one that still rolls)
    pub(crate) fn gefahren_loslassen(&mut self, sofort: bool) -> bool {
        let drin = self.modus == Modus::ImPanzer;
        let Some(g) = self.gefecht.as_mut() else { return false };
        let n = g.panzer.len();
        if n == 0 || g.panzer[n - 1].zivil.is_none() || drin && g.mein == n - 1 || !sofort && g.haelt_jemand(n - 1) {
            return false;
        }
        let Some(p) = g.zivil_weg() else { return false };
        let v = self.sim.velocity(p.koerper);
        let l = p.lage(&self.sim);
        let mut haltung = Haltung { lampen: 0, besetzt: false, innen: false, ..p.zivil_haltung(&self.sim, false) };
        // (left in haste: its door has shut all the same)
        if let Some((k, g)) = p.bau.zivil.as_ref().and_then(|z| z.fahrertuer).and_then(|k| Some((haltung.gelenke.get_mut(k)?, p.bau.gelenke.get(k)?))) {
            *k = g.ruhe;
        }
        if p.bau.art == Art::Zivil(Wagenart::Motorrad) {
            haltung.neigt = STAENDER;
        }
        let haltung = Arc::new(haltung);
        if let Some(f) = p.zivil.as_ref() {
            if let Some(a) = &f.auflieger {
                a.weg(&mut self.sim);
            }
            if let Some(w) = self.autos.wagen.get_mut(&f.nr) {
                (w.gefahren, w.lage, w.haltung) = (None, l, Some(haltung));
            }
        }
        p.weg(&mut self.sim, &mut self.dinge);
        if let Some(w) = p.zivil.as_ref().and_then(|f| self.autos.wagen.get_mut(&f.nr)) {
            w.liegen(&mut self.sim);
            // (one that rolls on, or lies askew, goes on as a body)
            if v.is_some_and(|(v, _)| v.x * v.x + v.z * v.z > 0.02) || l.rot.rotate(Vec3::Y).y < 0.85 {
                w.wecken(&mut self.sim);
                if let (Some(k), Some(v)) = (w.koerper(), v) {
                    self.sim.set_velocity(k, v.0, v.1);
                }
            }
        }
        if g.mein >= g.panzer.len() {
            g.mein = if g.panzer.is_empty() { 0 } else { self.gefahren.vorher.min(g.panzer.len() - 1) };
        }
        self.gefahren.leer = 0;
        true
    }

    /// all of them: before the vehicles are put up anew
    pub(crate) fn gefahren_alle_ab(&mut self) {
        if self.panzer().is_some_and(|p| p.zivil.is_some()) && self.modus == Modus::ImPanzer {
            self.wagen_aussteigen(true);
        }
        while self.gefahren_loslassen(true) {}
    }

    /// after the step: what the picture needs of them, what hangs on them
    pub(crate) fn gefahren_nach(&mut self) {
        let drin = self.modus == Modus::ImPanzer;
        let Some(g) = self.gefecht.as_mut() else { return };
        let mein = g.mein;
        for (n, p) in g.panzer.iter_mut().enumerate().rev().take_while(|(_, p)| p.zivil.is_some()) {
            let ich = drin && n == mein;
            p.zivil_nach(&self.sim, ich);
            p.zivil_schein(&self.sim);
            p.unter_mir = p.lage(&self.sim).pos;
            let h = p.zivil_haltung(&self.sim, ich);
            let Some(w) = p.zivil.as_ref().and_then(|f| self.autos.wagen.get_mut(&f.nr)) else { continue };
            w.haltung = Some(Arc::new(h));
            if p.zivil.as_ref().is_some_and(|f| f.zuendet) && w.delle.feuer == 0.0 && w.delle.brand == 0.0 {
                Arc::make_mut(&mut w.delle).feuer = 38.0;
            }
            if w.delle.nr != 0 {
                zustand_aus(p, &w.delle);
            }
            p.zivil_halten(&mut self.sim);
            p.zivil_aufrecht(&mut self.sim, ich);
            // (out of what it stood in: all of it meets things again)
            if self.takt.is_multiple_of(16) && p.zivil.as_ref().is_some_and(|f| f.eng) {
                if let Some(h) = w.huelle_gefahren(&p.bau, 0).filter(|h| steckt(&self.sim, h, p.koerper) == [false; 2]) {
                    self.sim.set_shape(p.koerper, h);
                    if let Some(f) = p.zivil.as_mut() {
                        f.eng = false;
                    }
                }
            }
            // (what lets nobody stay in it)
            let hin = w.delle.feuer > 0.0 || w.delle.brand > 0.15 || w.delle.hoechste() < 0.66 * w.art.mass().halb[1];
            if let Some(f) = p.zivil.as_mut() {
                f.raus |= hin;
            }
        }
    }

    /// the horn
    pub(crate) fn wagen_hupen(&mut self) {
        let Some(p) = self.gefecht.as_mut().and_then(|g| g.panzer.get_mut(g.mein)).filter(|p| p.zivil.is_some()) else { return };
        let (ort, a) = (p.lage(&self.sim).transform_point(Vec3::new(0.0, 0.8, p.bau.halb.z)), p.bau.art.wagen());
        if let Some(f) = p.zivil.as_mut().filter(|f| f.hupt == 0) {
            f.hupt = 50;
            self.laute.push(Laut { art: LautArt::Autohupe(hupe(a)), ort });
        }
    }
}

/// how deep its horn is: 0 a small car's, a moped's .. 3 a lorry's
fn hupe(a: Option<Wagenart>) -> u8 {
    a.map_or(1, |a| match a.mass().masse {
        m if m < 1_100.0 => 0,
        m if m < 2_600.0 => 1,
        m if m < 6_000.0 => 2,
        _ => 3,
    })
}

impl Gefecht {
    /// a civil car at the end of the list
    fn zivil_dazu(&mut self, mut p: Panzer, art: Art, steht: (Vec3, f64)) {
        let nr = self.panzer.len();
        p.geburt = self.neue_geburt();
        p.land = self.luftraum.and_then(|r| r.land);
        self.panzer.push(p);
        self.zivil_zeile(art, steht, Ki::neu(nr));
    }

    /// ... and off again: nothing names its number any more
    fn zivil_weg(&mut self) -> Option<Panzer> {
        let p = self.panzer.pop()?;
        let n = self.panzer.len();
        self.zeile_weg();
        for q in self.panzer.iter_mut().filter(|q| q.fang.is_some_and(|f| f.0 >= n)) {
            q.fang = None;
        }
        for x in self.geschosse.iter_mut().filter(|x| x.ziel.is_some_and(|z| z >= n)) {
            x.ziel = None;
        }
        self.seil = self.seil.filter(|s| s.0 < n && s.1 < n);
        self.winde = self.winde.filter(|w| w.zug < n && w.auf < n);
        for h in self.panzer.iter_mut().filter_map(|q| q.hubarm.as_mut()).filter(|h| h.an.is_some_and(|k| k >= n)) {
            h.an = None;
        }
        Some(p)
    }

    /// a rope, a chain, a lift arm holds this one
    fn haelt_jemand(&self, n: usize) -> bool {
        let p = &self.panzer[n];
        self.seil.is_some_and(|s| s.0 == n || s.1 == n) || self.winde.is_some_and(|w| w.zug == n || w.auf == n) || p.fracht.is_some() || p.am_haken || p.am_hubarm || p.geschleppt
            || self.panzer.iter().any(|q| q.hubarm.as_ref().is_some_and(|h| h.an == Some(n)))
    }
}

/// is a vehicle one of these on wheels (panzer.rs asks which way its speed is made)
pub(crate) fn rollt(p: &Panzer) -> bool {
    p.zivil.is_some() && p.bau.antrieb == Antrieb::Rad
}

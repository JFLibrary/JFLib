// autos -- (the region) the cars that were left behind: each a body with a mass and a strength.  Nobody ever sits in one: the land was cleared.
//
//   Wagenart   the kinds: how long, broad and high they are, what they weigh, the line of their top
//   Delle      what was done to one: how high its top still is, field by field, how far its metal was pushed along, blows to its sides, the tyres
//              that burst, the panes that broke, how far it burnt.  The picture bends its mesh by this alone (src/bild_autos)
//   Wagen      one that was touched: where it is, its body
//   Autos      all of them: vorher (before the vehicles move), druecken (after they pushed), nachher (after the physics' step)
//
// A car nobody touched is a fixed box of the land's tile (land_boden.rs).  When a vehicle comes near it, it becomes a body of its own that slides, turns and tips.
// What drives on wheels, and what is light, pushes it as one body pushes another.  A heavy vehicle on tracks does not meet its box: it meets its fields.
// Where the underside of its tracks and its hull goes deeper than a field's top, the field gives way: at first like a spring, then for good, the harder
// the flatter it is already.  That force lifts the vehicle's front, tips it and holds it back; its road wheels then stand on what is left.  So the same
// car looks different after each tank: by the side it came from, the way it went, how fast.
//
// Everything here follows from the game's state in ticks: the same on each machine.  What lies still becomes ground again that anybody drives over.

use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec::Vec;

use physics::math::{atan2, clamp, sqrt};
use physics::{BodyId, Iso, MassProps, Mat3, Quat, RigidBody, Shape, Simulation, TriMesh, Vec3};

use crate::bauart::{Antrieb, Bauart};
use crate::panzer::Panzer;
use crate::spiel::DT;
use crate::umfeld::{Laut, LautArt};
use crate::welt::{EBENE_AUTO, EBENE_LADUNG, EBENE_WELT};

/// fields across (from the right side to the left one), along (from the tail to the front)
pub const NX: usize = 6;
pub const NZ: usize = 16;

/// a tracked vehicle as heavy as this drives over cars (kg); lighter ones and those on wheels push them
pub const WALZT: f64 = 18_000.0;
/// so far a field gives way like a spring (m)
const FEDERT: f64 = 0.03;
/// how fast metal gives way under a wheel's weight: Pa for each m/s
const ZAEH: f64 = 45_000.0;
/// how much steeper than this the metal between two fields is not (m from one to the next: over the belt line, below it)
const STEIL: [f64; 2] = [0.30, 0.55];
/// the grip of tracks on metal
pub const GRIFF: f64 = 0.62;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Wagenart {
    Kleinwagen,
    Kompakt,
    Limousine,
    Kombi,
    Gelaendewagen,
    Van,
    Pickup,
    Lieferwagen,
    Kastenwagen,
    Koffer,
    Pritsche,
    Stadtbus,
    Reisebus,
    Traktor,
    Bagger,
    Motorrad,
    Wohnwagen,
    Anhaenger,
    Sportwagen,
    Oldtimer,
    /// a saloon with a sign on its roof; an estate car in broad stripes with a bar of lamps, nobody's in particular
    Taxi,
    Streifenwagen,
    /// a small high one: a baker's, a family's
    Hochdach,
    // ---- what works: in yards, on sites, in the fields
    Gabelstapler,
    Radlader,
    Raupe,
    Walze,
    Radbagger,
    Kipper,
    Muellwagen,
    Fahrmischer,
    Tankwagen,
    Kuehlwagen,
    /// nobody's in particular either: red with white, white with green
    Feuerwehr,
    Rettungswagen,
    Autokran,
    /// a tractor unit with its semi-trailer: the trailer turns about its kingpin (the model's joint "auflieger")
    Sattelzug,
    Wohnmobil,
    Maehdrescher,
    Ladewagen,
    Pflug,
    Egge,
    // ---- boats: y = 0 is the water's level (Mass::tief)
    Ruderboot,
    Motorboot,
    Segelboot,
    Kajuetboot,
    Ausflugsschiff,
    Fischkutter,
    Hausboot,
    Frachtkahn,
    Faehre,
    // ---- what a lorry brings and leaves: a shipping container, a skip full of rubble; a rack with bicycles
    Container,
    Mulde,
    Fahrraeder,
    // ---- on rails: a shunting engine, a covered and an open goods wagon, a tank wagon, a flat one with timber
    Lok,
    Gueterwagen,
    Offenwagen,
    Kesselwagen,
    Flachwagen,
}

/// what one kind is: half its breadth, how high, half its length (m), its mass (kg); the line of its top from its tail (-1) to its front (1) as shares of
/// its height; how much of a heavy tank's motion it costs to drive over it (a share of its energy); how high its engine stays, where that is (z as above)
#[derive(Clone, Copy, Debug)]
pub struct Mass {
    pub name: &'static str,
    pub halb: [f64; 3],
    pub masse: f64,
    pub profil: &'static [[f64; 2]],
    pub kostet: f64,
    pub motor: [f64; 3],
    /// its axles (z, m), a wheel's radius
    pub achsen: [f64; 2],
    pub rad: f64,
    /// too large to be driven over: it is pushed, dented
    pub gross: bool,
    /// a boat: how deep it lies in the water (m; 0: it stands on the ground).  Its heights count from the water's level
    pub tief: f64,
}

const fn m(name: &'static str, halb: [f64; 3], masse: f64, profil: &'static [[f64; 2]], kostet: f64, motor: [f64; 3], achsen: [f64; 2], rad: f64, gross: bool) -> Mass {
    Mass { name, halb, masse, profil, kostet, motor, achsen, rad, gross, tief: 0.0 }
}

/// a boat: half its beam, how high it stands out of the water with what is on its deck, half its length; its mass, its draught
const fn schiff(name: &'static str, halb: [f64; 3], masse: f64, tief: f64, profil: &'static [[f64; 2]]) -> Mass {
    Mass { tief, ..m(name, halb, masse, profil, 0.9, [0.4, -0.9, -0.5], [-0.5 * halb[2], 0.5 * halb[2]], 0.1, true) }
}

/// (in the order of Wagenart)
pub const MASSE: [Mass; Wagenart::ZAHL] = [
    m("zivil_kleinwagen", [0.83, 1.50, 1.82], 980.0, &[[-1.0, 0.55], [-0.90, 0.72], [-0.64, 0.92], [-0.25, 1.0], [0.22, 0.95], [0.54, 0.68], [0.85, 0.60], [1.0, 0.42]], 0.52, [0.40, 0.50, 0.95], [-1.22, 1.19], 0.29, false),
    m("zivil_kompakt", [0.90, 1.47, 2.14], 1340.0, &[[-1.0, 0.60], [-0.92, 0.90], [-0.55, 1.0], [0.0, 0.99], [0.40, 0.66], [0.93, 0.53], [1.0, 0.42]], 0.56, [0.42, 0.45, 0.93], [-1.33, 1.30], 0.32, false),
    m("zivil_limousine", [0.90, 1.44, 2.33], 1560.0, &[[-1.0, 0.64], [-0.62, 0.69], [-0.49, 0.96], [0.0, 1.0], [0.20, 0.97], [0.49, 0.66], [0.93, 0.59], [1.0, 0.50]], 0.58, [0.43, 0.45, 0.92], [-1.36, 1.42], 0.32, false),
    m("zivil_kombi", [0.90, 1.48, 2.37], 1630.0, &[[-1.0, 0.65], [-0.96, 0.70], [-0.87, 0.96], [-0.3, 1.0], [0.21, 0.97], [0.49, 0.64], [0.93, 0.58], [1.0, 0.49]], 0.60, [0.43, 0.45, 0.92], [-1.38, 1.46], 0.32, false),
    m("zivil_gelaende", [0.95, 1.70, 2.28], 1950.0, &[[-1.0, 0.60], [-0.92, 0.94], [-0.5, 1.0], [0.05, 0.99], [0.38, 0.68], [0.93, 0.58], [1.0, 0.45]], 0.64, [0.48, 0.42, 0.92], [-1.36, 1.38], 0.37, false),
    m("zivil_van", [0.96, 1.86, 2.42], 2050.0, &[[-1.0, 0.70], [-0.94, 0.97], [-0.5, 1.0], [0.30, 0.98], [0.64, 0.62], [0.94, 0.50], [1.0, 0.38]], 0.66, [0.46, 0.55, 0.95], [-1.52, 1.55], 0.34, false),
    m("zivil_pickup", [0.96, 1.78, 2.66], 2080.0, &[[-1.0, 0.60], [-0.42, 0.62], [-0.34, 0.97], [0.05, 1.0], [0.34, 0.66], [0.92, 0.58], [1.0, 0.45]], 0.78, [0.50, 0.40, 0.92], [-1.62, 1.58], 0.38, false),
    m("zivil_lieferwagen", [0.99, 2.06, 2.62], 2250.0, &[[-1.0, 0.90], [-0.95, 0.98], [0.30, 1.0], [0.62, 0.62], [0.94, 0.47], [1.0, 0.36]], 0.68, [0.48, 0.55, 0.95], [-1.60, 1.62], 0.34, false),
    m("zivil_kastenwagen", [1.02, 2.62, 2.98], 2900.0, &[[-1.0, 0.94], [-0.97, 0.99], [0.42, 1.0], [0.72, 0.52], [0.95, 0.42], [1.0, 0.32]], 0.74, [0.50, 0.62, 0.95], [-1.78, 1.90], 0.36, false),
    m("zivil_koffer", [1.25, 3.45, 3.95], 7600.0, &[[-1.0, 1.0], [0.42, 1.0], [0.46, 0.82], [0.96, 0.80], [1.0, 0.45]], 0.80, [0.80, 0.55, 0.95], [-1.95, 2.55], 0.46, true),
    m("zivil_pritsche", [1.02, 2.28, 2.98], 2600.0, &[[-1.0, 0.58], [0.10, 0.58], [0.14, 0.98], [0.42, 1.0], [0.72, 0.58], [0.95, 0.48], [1.0, 0.36]], 0.66, [0.50, 0.62, 0.95], [-1.78, 1.90], 0.36, false),
    m("zivil_stadtbus", [1.27, 3.12, 5.98], 11_200.0, &[[-1.0, 0.90], [-0.96, 0.94], [-0.22, 0.94], [-0.20, 1.0], [0.22, 1.0], [0.24, 0.94], [0.94, 0.94], [0.98, 0.82], [1.0, 0.36]], 0.85, [0.90, -0.98, -0.75], [-3.10, 3.28], 0.48, true),
    m("zivil_reisebus", [1.27, 3.62, 6.10], 13_800.0, &[[-1.0, 0.92], [-0.96, 0.95], [-0.60, 1.0], [-0.20, 1.0], [-0.18, 0.95], [0.92, 0.95], [0.97, 0.80], [1.0, 0.40]], 0.85, [0.95, -0.98, -0.72], [-2.95, 3.40], 0.50, true),
    m("zivil_traktor", [1.17, 2.80, 2.22], 5200.0, &[[-1.0, 0.24], [-0.78, 0.58], [-0.55, 0.97], [0.08, 1.0], [0.12, 0.61], [0.82, 0.54], [0.93, 0.44], [1.0, 0.33]], 0.80, [0.95, 0.05, 0.95], [-0.98, 1.44], 0.84, true),
    m("zivil_bagger", [1.27, 3.10, 3.40], 13_800.0, &[[-1.0, 0.07], [-0.64, 0.07], [-0.62, 0.62], [-0.30, 0.68], [-0.26, 0.92], [0.12, 0.94], [0.30, 1.0], [0.70, 0.92], [1.0, 0.40]], 0.90, [1.30, -0.54, -0.10], [-1.30, 1.30], 0.40, true),
    m("zivil_motorrad", [0.40, 1.22, 1.10], 205.0, &[[-1.0, 0.58], [-0.8, 0.72], [-0.1, 0.70], [0.2, 0.80], [0.32, 1.0], [0.48, 0.80], [0.72, 0.60], [1.0, 0.42]], 0.10, [0.30, -0.25, 0.35], [-0.72, 0.74], 0.315, false),
    m("zivil_wohnwagen", [1.12, 2.58, 2.86], 1250.0, &[[-1.0, 0.0], [-0.96, 0.60], [-0.88, 0.96], [0.50, 1.0], [0.64, 0.80], [0.66, 0.40], [0.78, 0.30], [0.86, 0.20], [1.0, 0.18]], 0.40, [0.10, 0.0, 0.0], [-0.56, -0.54], 0.33, false),
    m("zivil_anhaenger", [1.14, 1.70, 2.80], 1700.0, &[[-1.0, 0.95], [-0.70, 1.08], [-0.45, 0.98], [0.56, 0.98], [0.60, 0.40], [1.0, 0.27]], 0.80, [0.20, 0.0, 0.0], [-1.72, 0.86], 0.42, false),
    m("zivil_sportwagen", [0.92, 1.28, 2.20], 1450.0, &[[-1.0, 0.66], [-0.80, 0.74], [-0.40, 0.95], [-0.12, 1.0], [0.08, 0.96], [0.42, 0.68], [0.90, 0.54], [1.0, 0.42]], 0.55, [0.42, 0.42, 0.90], [-1.22, 1.26], 0.33, false),
    m("zivil_oldtimer", [0.79, 1.50, 2.04], 940.0, &[[-1.0, 0.45], [-0.90, 0.58], [-0.62, 0.64], [-0.46, 0.92], [-0.10, 1.0], [0.18, 0.95], [0.38, 0.66], [0.88, 0.58], [1.0, 0.40]], 0.55, [0.42, 0.45, 0.90], [-1.18, 1.22], 0.31, false),
    m("zivil_taxi", [0.90, 1.44, 2.33], 1580.0, &[[-1.0, 0.64], [-0.62, 0.69], [-0.49, 0.96], [0.0, 1.0], [0.20, 0.97], [0.49, 0.66], [0.93, 0.59], [1.0, 0.50]], 0.58, [0.43, 0.45, 0.92], [-1.36, 1.42], 0.32, false),
    m("zivil_streifenwagen", [0.90, 1.48, 2.37], 1720.0, &[[-1.0, 0.65], [-0.96, 0.70], [-0.87, 0.96], [-0.3, 1.0], [0.21, 0.97], [0.49, 0.64], [0.93, 0.58], [1.0, 0.49]], 0.60, [0.43, 0.45, 0.92], [-1.38, 1.46], 0.32, false),
    m("zivil_hochdach", [0.90, 1.82, 2.20], 1490.0, &[[-1.0, 0.70], [-0.95, 0.97], [-0.5, 1.0], [0.15, 0.98], [0.46, 0.62], [0.92, 0.50], [1.0, 0.38]], 0.62, [0.44, 0.48, 0.93], [-1.36, 1.40], 0.31, false),
    m("zivil_stapler", [0.60, 2.16, 1.84], 3900.0, &[[-1.0, 0.50], [-0.86, 0.56], [-0.72, 0.98], [-0.10, 1.0], [0.30, 1.0], [0.46, 0.98], [0.49, 0.10], [1.0, 0.09]], 0.90, [0.95, -0.95, -0.30], [-1.12, 0.42], 0.335, true),
    m("zivil_radlader", [1.24, 3.12, 3.60], 11_500.0, &[[-1.0, 0.0], [-0.90, 0.38], [-0.84, 0.60], [-0.30, 0.66], [-0.26, 0.97], [0.08, 1.0], [0.12, 0.62], [0.60, 0.52], [0.78, 0.38], [1.0, 0.10]], 0.90, [1.30, -0.80, -0.40], [-1.45, 1.45], 0.72, true),
    m("zivil_raupe", [1.52, 3.05, 2.70], 16_500.0, &[[-1.0, 0.45], [-0.52, 0.60], [-0.46, 1.0], [0.0, 1.0], [0.06, 0.62], [0.72, 0.56], [0.78, 0.38], [1.0, 0.36]], 0.95, [1.40, 0.0, 0.70], [-1.30, 1.10], 0.50, true),
    m("zivil_walze", [0.98, 2.92, 2.24], 7800.0, &[[-1.0, 0.36], [-0.42, 0.46], [-0.34, 0.98], [0.34, 1.0], [0.42, 0.46], [1.0, 0.36]], 0.90, [1.10, -0.95, -0.30], [-1.62, 1.62], 0.60, true),
    m("zivil_radbagger", [1.27, 3.16, 3.60], 15_500.0, &[[-1.0, 0.50], [-0.40, 0.62], [-0.34, 0.98], [0.12, 1.0], [0.40, 0.98], [0.80, 0.80], [1.0, 0.60]], 0.90, [1.40, -0.95, -0.35], [-1.70, 0.95], 0.50, true),
    m("zivil_kipper", [1.27, 3.04, 3.95], 9800.0, &[[-1.0, 0.72], [0.36, 0.72], [0.40, 0.96], [0.94, 0.92], [1.0, 0.45]], 0.85, [0.85, 0.50, 0.95], [-1.735, 2.6], 0.50, true),
    m("zivil_muellwagen", [1.25, 3.30, 3.98], 13_500.0, &[[-1.0, 0.50], [-0.94, 0.84], [-0.80, 1.0], [0.36, 0.98], [0.44, 0.88], [0.90, 0.84], [0.95, 0.60], [1.0, 0.36]], 0.85, [1.00, -0.90, -0.40], [-1.515, 2.6], 0.50, true),
    m("zivil_mischer", [1.25, 3.50, 3.98], 13_000.0, &[[-1.0, 0.80], [-0.70, 1.0], [0.10, 0.92], [0.42, 0.78], [0.50, 0.86], [0.96, 0.84], [1.0, 0.45]], 0.85, [1.30, -0.80, 0.10], [-1.635, 2.6], 0.50, true),
    m("zivil_tankwagen", [1.25, 3.00, 3.98], 10_500.0, &[[-1.0, 0.92], [0.36, 0.98], [0.44, 0.96], [0.94, 0.94], [1.0, 0.45]], 0.85, [0.85, 0.50, 0.95], [-1.85, 2.55], 0.50, true),
    m("zivil_kuehlwagen", [1.27, 3.62, 3.98], 8600.0, &[[-1.0, 1.0], [0.42, 1.0], [0.50, 0.86], [0.94, 0.78], [1.0, 0.42]], 0.80, [0.80, 0.55, 0.95], [-1.95, 2.55], 0.47, true),
    m("zivil_feuerwehr", [1.25, 3.10, 3.98], 12_500.0, &[[-1.0, 0.96], [-0.97, 1.0], [0.24, 1.0], [0.26, 0.90], [0.88, 0.88], [0.95, 0.60], [1.0, 0.36]], 0.85, [0.90, 0.50, 0.95], [-1.80, 2.60], 0.50, true),
    m("zivil_rettungswagen", [1.06, 2.86, 2.98], 4200.0, &[[-1.0, 0.94], [-0.97, 1.0], [0.40, 1.0], [0.50, 0.80], [0.72, 0.48], [0.95, 0.38], [1.0, 0.30]], 0.74, [0.50, 0.62, 0.95], [-1.78, 1.90], 0.36, true),
    m("zivil_autokran", [1.30, 3.40, 5.10], 36_000.0, &[[-1.0, 0.40], [-0.82, 0.44], [-0.80, 0.75], [-0.66, 0.75], [-0.60, 0.92], [0.0, 0.92], [0.60, 0.92], [0.92, 0.96], [0.98, 0.72], [1.0, 0.34]], 0.90, [1.30, -0.92, -0.70], [-2.50, 2.32], 0.62, true),
    m("zivil_sattelzug", [1.28, 3.98, 8.20], 15_500.0, &[[-1.0, 1.0], [0.62, 1.0], [0.66, 0.92], [0.94, 0.90], [1.0, 0.50]], 0.85, [1.00, 0.72, 0.96], [-4.90, 6.70], 0.51, true),
    m("zivil_wohnmobil", [1.14, 2.98, 3.24], 3300.0, &[[-1.0, 0.50], [-0.95, 0.96], [0.40, 1.0], [0.46, 0.80], [0.50, 0.62], [0.72, 0.44], [0.90, 0.36], [1.0, 0.24]], 0.60, [0.50, 0.62, 0.95], [-1.78, 1.90], 0.35, true),
    m("zivil_maehdrescher", [2.05, 3.80, 4.30], 11_800.0, &[[-1.0, 0.24], [-0.92, 0.55], [-0.84, 0.82], [-0.42, 0.84], [-0.40, 0.90], [0.12, 0.90], [0.14, 1.0], [0.52, 0.98], [0.56, 0.44], [0.62, 0.31], [0.80, 0.41], [0.96, 0.36], [1.0, 0.10]], 0.85, [1.60, -0.72, -0.40], [-2.34, 1.30], 0.86, true),
    m("zivil_ladewagen", [1.24, 2.94, 3.86], 4600.0, &[[-1.0, 0.98], [-0.98, 1.0], [0.54, 1.0], [0.56, 0.36], [1.0, 0.20]], 0.70, [0.50, 0.10, 0.50], [-1.62, -0.50], 0.52, true),
    m("zivil_pflug", [1.02, 1.54, 1.90], 1150.0, &[[-1.0, 0.86], [-0.90, 1.0], [0.40, 1.0], [0.60, 0.70], [0.80, 0.80], [1.0, 0.45]], 0.60, [0.50, -0.8, 0.8], [-1.46, 1.20], 0.27, false),
    m("zivil_egge", [1.50, 1.24, 1.26], 1300.0, &[[-1.0, 0.28], [-0.62, 0.40], [-0.52, 1.0], [-0.48, 0.52], [0.50, 0.52], [0.62, 1.0], [0.75, 0.90], [1.0, 0.10]], 0.60, [0.45, -0.8, 0.8], [-0.90, 0.60], 0.25, false),
    schiff("zivil_ruderboot", [0.74, 0.46, 2.10], 160.0, 0.16, &[[-1.0, 0.90], [0.0, 0.75], [0.7, 0.86], [1.0, 1.0]]),
    schiff("zivil_motorboot", [1.05, 1.36, 2.85], 950.0, 0.34, &[[-1.0, 0.60], [-0.2, 0.52], [0.0, 1.0], [0.25, 0.70], [1.0, 0.60]]),
    schiff("zivil_segelboot", [1.22, 1.30, 3.70], 2300.0, 0.45, &[[-1.0, 0.60], [-0.35, 0.62], [-0.30, 0.96], [0.35, 0.92], [0.40, 0.62], [1.0, 0.70]]),
    schiff("zivil_kajuetboot", [1.42, 2.45, 4.20], 4800.0, 0.62, &[[-1.0, 0.38], [-0.45, 0.42], [-0.40, 1.0], [0.15, 0.98], [0.25, 0.62], [0.60, 0.52], [1.0, 0.48]]),
    schiff("zivil_ausflugsschiff", [2.70, 4.60, 13.0], 62_000.0, 0.95, &[[-1.0, 0.62], [-0.55, 0.64], [-0.50, 1.0], [0.55, 1.0], [0.70, 0.66], [0.80, 0.34], [1.0, 0.36]]),
    schiff("zivil_fischkutter", [1.95, 4.20, 6.10], 21_000.0, 1.25, &[[-1.0, 0.36], [-0.40, 0.34], [-0.05, 0.98], [0.32, 1.0], [0.38, 0.40], [1.0, 0.52]]),
    schiff("zivil_hausboot", [2.05, 3.30, 6.00], 14_000.0, 0.50, &[[-1.0, 0.34], [-0.72, 0.98], [0.66, 1.0], [0.70, 0.34], [1.0, 0.32]]),
    schiff("zivil_frachtkahn", [2.53, 3.85, 19.2], 145_000.0, 1.10, &[[-1.0, 0.50], [-0.94, 0.98], [-0.72, 1.0], [-0.70, 0.52], [0.82, 0.52], [0.86, 0.40], [1.0, 0.52]]),
    schiff("zivil_faehre", [3.60, 5.20, 9.60], 48_000.0, 0.70, &[[-1.0, 0.30], [-0.2, 0.30], [0.0, 1.0], [0.2, 0.30], [1.0, 0.30]]),
    m("zivil_container", [1.22, 2.59, 3.06], 2700.0, &[[-1.0, 1.0], [1.0, 1.0]], 0.90, [1.90, -1.0, -0.94], [-2.60, 2.60], 0.10, true),
    m("zivil_mulde", [0.96, 1.62, 1.82], 4800.0, &[[-1.0, 0.84], [-0.80, 0.88], [-0.45, 0.98], [0.40, 1.0], [0.80, 0.90], [1.0, 0.84]], 0.90, [1.05, -0.9, 0.9], [-0.90, 0.90], 0.10, true),
    m("zivil_fahrraeder", [1.30, 1.06, 1.26], 95.0, &[[-1.0, 0.55], [-0.75, 0.70], [-0.30, 0.90], [0.0, 0.92], [0.20, 1.0], [0.40, 0.72], [0.68, 0.68], [0.76, 0.22], [1.0, 0.20]], 0.10, [0.10, 0.0, 0.0], [-0.60, 0.50], 0.34, false),
    m("zivil_lok", [1.46, 3.92, 6.90], 62_000.0, &[[-1.0, 0.30], [-0.93, 0.34], [-0.86, 0.73], [0.16, 0.74], [0.18, 1.0], [0.52, 1.0], [0.54, 0.64], [0.86, 0.64], [0.93, 0.34], [1.0, 0.30]], 0.95, [0.60, -0.58, -0.09], [-3.35, 3.35], 0.50, true),
    m("zivil_gueterwagen", [1.40, 3.86, 6.10], 21_000.0, &[[-1.0, 0.30], [-0.92, 0.32], [-0.91, 0.97], [0.91, 0.97], [0.92, 0.32], [1.0, 0.30]], 0.95, [1.90, -0.8, -0.6], [-3.65, 3.65], 0.46, true),
    m("zivil_offenwagen", [1.43, 2.90, 6.10], 48_000.0, &[[-1.0, 0.40], [-0.92, 0.42], [-0.91, 0.97], [0.91, 0.97], [0.92, 0.42], [1.0, 0.40]], 0.95, [1.90, -0.8, -0.6], [-3.65, 3.65], 0.46, true),
    m("zivil_kesselwagen", [1.36, 4.40, 6.10], 52_000.0, &[[-1.0, 0.26], [-0.90, 0.28], [-0.88, 0.62], [-0.82, 0.86], [-0.30, 0.87], [0.30, 0.87], [0.82, 0.86], [0.88, 0.62], [0.90, 0.28], [1.0, 0.26]], 0.95, [1.90, -0.8, -0.6], [-3.65, 3.65], 0.46, true),
    m("zivil_flachwagen", [1.40, 2.52, 6.10], 38_000.0, &[[-1.0, 0.46], [-0.92, 0.62], [-0.84, 0.98], [0.84, 0.98], [0.92, 0.62], [1.0, 0.46]], 0.95, [1.90, -0.8, -0.6], [-3.65, 3.65], 0.46, true),
];

impl Wagenart {
    pub const ZAHL: usize = 59;
    pub const ALLE: [Wagenart; Wagenart::ZAHL] = {
        use Wagenart::*;
        [Kleinwagen, Kompakt, Limousine, Kombi, Gelaendewagen, Van, Pickup, Lieferwagen, Kastenwagen, Koffer, Pritsche, Stadtbus, Reisebus, Traktor, Bagger, Motorrad, Wohnwagen, Anhaenger, Sportwagen, Oldtimer, Taxi, Streifenwagen, Hochdach,
            Gabelstapler, Radlader, Raupe, Walze, Radbagger, Kipper, Muellwagen, Fahrmischer, Tankwagen, Kuehlwagen, Feuerwehr, Rettungswagen, Autokran, Sattelzug, Wohnmobil, Maehdrescher, Ladewagen, Pflug, Egge,
            Ruderboot, Motorboot, Segelboot, Kajuetboot, Ausflugsschiff, Fischkutter, Hausboot, Frachtkahn, Faehre, Container, Mulde, Fahrraeder, Lok, Gueterwagen, Offenwagen, Kesselwagen, Flachwagen]
    };

    pub fn mass(self) -> &'static Mass {
        &MASSE[self as usize]
    }

    /// what is needed to drive it, as the vehicles of the army have it (bauart::Bauart::aus): its measures (axles, joints, seats, the driver's eye, the
    /// steering wheel, gauges, lamps, where one gets out) and its sheet metal; tools/ziv_masse.py writes both from the model's own table.  None: not yet
    pub fn texte(self) -> Option<[&'static str; 2]> {
        macro_rules! t {
            ($n:literal) => {
                Some([include_str!(concat!("../../content/fahrzeuge/ziv_", $n, "_masse.jfs")), include_str!(concat!("../../content/fahrzeuge/ziv_", $n, "_panzerung.jfs"))])
            };
        }
        match self {
            Wagenart::Kleinwagen => t!("kleinwagen"),
            Wagenart::Kompakt => t!("kompakt"),
            Wagenart::Limousine => t!("limousine"),
            Wagenart::Kombi => t!("kombi"),
            Wagenart::Gelaendewagen => t!("gelaende"),
            Wagenart::Van => t!("van"),
            Wagenart::Pickup => t!("pickup"),
            Wagenart::Lieferwagen => t!("lieferwagen"),
            Wagenart::Kastenwagen => t!("kastenwagen"),
            Wagenart::Pritsche => t!("pritsche"),
            Wagenart::Sportwagen => t!("sportwagen"),
            Wagenart::Oldtimer => t!("oldtimer"),
            Wagenart::Taxi => t!("taxi"),
            Wagenart::Streifenwagen => t!("streifenwagen"),
            Wagenart::Hochdach => t!("hochdach"),
            Wagenart::Stadtbus => t!("stadtbus"),
            Wagenart::Reisebus => t!("reisebus"),
            Wagenart::Koffer => t!("koffer"),
            Wagenart::Kuehlwagen => t!("kuehlwagen"),
            Wagenart::Kipper => t!("kipper"),
            Wagenart::Tankwagen => t!("tankwagen"),
            Wagenart::Fahrmischer => t!("mischer"),
            Wagenart::Muellwagen => t!("muellwagen"),
            Wagenart::Feuerwehr => t!("feuerwehr"),
            Wagenart::Sattelzug => t!("sattelzug"),
            Wagenart::Autokran => t!("autokran"),
            Wagenart::Rettungswagen => t!("rettungswagen"),
            Wagenart::Wohnmobil => t!("wohnmobil"),
            Wagenart::Gabelstapler => t!("stapler"),
            Wagenart::Bagger => t!("bagger"),
            Wagenart::Radbagger => t!("radbagger"),
            Wagenart::Radlader => t!("radlader"),
            Wagenart::Raupe => t!("raupe"),
            Wagenart::Walze => t!("walze"),
            Wagenart::Traktor => t!("traktor"),
            Wagenart::Maehdrescher => t!("maehdrescher"),
            Wagenart::Motorrad => t!("motorrad"),
            _ => None,
        }
    }
}

impl Mass {
    /// how high its top is at a place along it (-1 the tail .. 1 the front), whole
    pub fn oben(&self, z: f64) -> f64 {
        let p = self.profil;
        let k = p.partition_point(|q| q[0] <= z).clamp(1, p.len() - 1);
        let (a, b) = (p[k - 1], p[k]);
        self.halb[1] * (a[1] + (b[1] - a[1]) * clamp((z - a[0]) / (b[0] - a[0]), 0.0, 1.0))
    }

    /// a field's size (m)
    pub fn feld(&self) -> [f64; 2] {
        [2.0 * self.halb[0] / NX as f64, 2.0 * self.halb[2] / NZ as f64]
    }

    /// the middle of a field (x, z)
    pub fn mitte(&self, i: usize, k: usize) -> [f64; 2] {
        let f = self.feld();
        [(i as f64 + 0.5) * f[0] - self.halb[0], (k as f64 + 0.5) * f[1] - self.halb[2]]
    }

    /// how high a field stays whatever goes over it: sheet on sheet, the engine, a wheel's rim
    pub fn bleibt(&self, i: usize, k: usize) -> f64 {
        let [x, z] = self.mitte(i, k);
        let t = z / self.halb[2];
        let blech = 0.17 + 0.03 * self.halb[0];
        let motor = if t > self.motor[1] && t < self.motor[2] && x.abs() < 0.62 * self.halb[0] { self.motor[0] } else { 0.0 };
        let rad = if x.abs() > 0.70 * self.halb[0] && self.achsen.iter().any(|a| (z - a).abs() < 0.8 * self.rad) { 1.05 * self.rad } else { 0.0 };
        blech.max(motor).max(rad)
    }

    /// a whole one's fields
    pub fn ganz(&self) -> [[f32; NX]; NZ] {
        let mut h = [[0.0; NX]; NZ];
        for (k, r) in h.iter_mut().enumerate() {
            let z = self.mitte(0, k)[1] / self.halb[2];
            *r = [self.oben(z) as f32; NX];
        }
        h
    }

    /// what lies over what stays (m³)
    pub fn weich(&self) -> f64 {
        let f = self.feld();
        (0..NZ).flat_map(|k| (0..NX).map(move |i| (i, k))).map(|(i, k)| (self.oben(self.mitte(i, k)[1] / self.halb[2]) - self.bleibt(i, k)).max(0.0)).sum::<f64>() * f[0] * f[1]
    }
}

/// a blow to a side: where it met it (its own frame, m), which way it went (a unit), how deep (m)
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stoss {
    pub ort: [f32; 3],
    pub hin: [f32; 3],
    pub tief: f32,
}

pub const STOESSE: usize = 6;

/// what was done to a car
#[derive(Clone, Debug, PartialEq)]
pub struct Delle {
    /// how high its top still is over the ground it stands on (m)
    pub h: [[f32; NX]; NZ],
    /// how far its metal went along with what drove over it (x, z; m)
    pub weg: [[[f32; 2]; NX]; NZ],
    pub stoss: [Stoss; STOESSE],
    pub stoesse: u8,
    /// tyres that burst: front left, front right, rear left, rear right
    pub reifen: u8,
    /// panes that broke: the windscreen, the rear one, the left ones, the right ones
    pub glas: u8,
    /// 0 .. 1 burnt out; how long it still burns (s)
    pub brand: f32,
    pub feuer: f32,
    /// counts its changes
    pub nr: u32,
}

impl Delle {
    pub fn neu(a: Wagenart) -> Delle {
        Delle { h: a.mass().ganz(), weg: [[[0.0; 2]; NX]; NZ], stoss: [Stoss::default(); STOESSE], stoesse: 0, reifen: 0, glas: 0, brand: 0.0, feuer: 0.0, nr: 0 }
    }

    pub fn hoechste(&self) -> f64 {
        self.h.iter().flatten().fold(0.0f32, |a, b| a.max(*b)) as f64
    }

    /// something happened to it
    pub fn heil(&self) -> bool {
        self.nr == 0
    }
}

/// which one: a place's and its number there (land_boden.rs); `FREI`: one that was put there
pub type Nr = (u16, u32);
pub const FREI: u16 = u16::MAX;

/// how many paints there are: fourteen colours of cars, four of machines (a yellow, an orange, a red, a green; src/bild_land/autos/stoffe.rs says which), each
/// well kept (0 ..) and weathered (LACKE ..)
pub const LACKE: u8 = 18;
/// a boat's hull has pictures of its own, this many: white, dark blue, black, green, red, varnished wood, tarred wood, light grey
pub const RUEMPFE: u8 = 8;
pub const FARBEN: u8 = 2 * LACKE;

/// how many of a hundred have each colour: of cars as they are registered (seven in ten are grey, black, white), of vans, of what is kept for its looks
const HAEUFIG: [[u8; 14]; 3] = [
    [10, 14, 14, 9, 8, 8, 10, 6, 6, 5, 4, 3, 2, 1],
    [9, 4, 42, 6, 5, 8, 2, 8, 5, 2, 4, 1, 2, 2],
    [8, 9, 5, 4, 5, 8, 5, 14, 17, 2, 9, 6, 6, 2],
];

/// (paint, how many have it) of what works and swims: machines as their makers paint them, a boat's hull (RUEMPFE)
fn eigene(a: Wagenart) -> Option<&'static [(u8, u32)]> {
    use Wagenart::*;
    Some(match a {
        Bagger | Radlader | Radbagger | Walze => &[(14, 74), (15, 16), (2, 10)],
        Raupe | Autokran => &[(14, 90), (15, 10)],
        Gabelstapler => &[(15, 34), (14, 26), (16, 18), (17, 12), (10, 10)],
        Traktor => &[(17, 38), (16, 34), (10, 22), (15, 6)],
        Maehdrescher => &[(17, 45), (16, 35), (14, 20)],
        Ladewagen | Anhaenger => &[(17, 46), (16, 26), (10, 14), (3, 14)],
        Pflug | Egge => &[(16, 40), (10, 34), (17, 26)],
        Muellwagen => &[(15, 62), (2, 38)],
        Container => &[(10, 26), (16, 20), (15, 16), (17, 14), (3, 14), (2, 10)],
        Lok => &[(16, 30), (10, 24), (14, 18), (15, 14), (12, 14)],
        Gueterwagen => &[(8, 46), (3, 22), (12, 18), (9, 14)],
        Offenwagen => &[(3, 30), (8, 34), (9, 20), (10, 16)],
        Kesselwagen => &[(2, 34), (4, 34), (9, 20), (7, 12)],
        Flachwagen => &[(9, 40), (8, 34), (3, 26)],
        Mulde => &[(15, 34), (17, 22), (10, 20), (14, 14), (3, 10)],
        Feuerwehr => &[(16, 1)],
        Rettungswagen => &[(2, 1)],
        Kipper => &[(15, 26), (14, 14), (16, 14), (2, 18), (10, 12), (17, 8), (3, 8)],
        Fahrmischer => &[(2, 40), (14, 20), (16, 20), (10, 20)],
        Stadtbus => &[(16, 34), (7, 22), (2, 20), (17, 10), (10, 14)],
        Reisebus => &[(2, 38), (0, 18), (10, 16), (8, 14), (5, 14)],
        Ruderboot => &[(5, 46), (6, 26), (3, 12), (0, 16)],
        Motorboot => &[(0, 62), (1, 22), (4, 16)],
        Segelboot => &[(0, 60), (1, 28), (5, 12)],
        Kajuetboot => &[(0, 58), (1, 32), (3, 10)],
        Ausflugsschiff => &[(0, 80), (1, 20)],
        Fischkutter => &[(1, 34), (3, 30), (4, 20), (0, 16)],
        Hausboot => &[(3, 36), (1, 30), (2, 20), (4, 14)],
        Frachtkahn => &[(2, 66), (1, 18), (4, 16)],
        Faehre => &[(1, 60), (7, 40)],
        _ => return None,
    })
}

/// a paint this kind may have: the `n`-th of its own, what works and swims has some; else `n` itself
pub fn farbe_wie(a: Wagenart, n: u8) -> u8 {
    eigene(a).map_or(n % LACKE, |v| v[n as usize % v.len()].0)
}

/// a kind's paint out of two throws: its colour, how old it is
fn anstrich(a: Wagenart, w: u32, alter: u32, dorf: bool) -> u8 {
    use Wagenart::*;
    if let Some(v) = eigene(a) {
        let mut n = w % v.iter().map(|q| q.1).sum::<u32>();
        let farbe = v.iter().find(|q| { let da = n < q.1; if !da { n -= q.1 } da }).map_or(v[0].0, |q| q.0);
        // (what works stands outdoors all its life: half of them look it)
        let alt = a.mass().tief == 0.0 && !matches!(a, Feuerwehr | Rettungswagen | Reisebus) && alter % 10 < match a { Stadtbus => 2, Lok => 4, Gueterwagen | Offenwagen | Kesselwagen | Flachwagen => 9, _ => 5 };
        return farbe + if alt { LACKE } else { 0 };
    }
    let farbe = match a {
        Taxi => 7,
        Streifenwagen => 2,
        _ => {
            let t = &HAEUFIG[match a { Lieferwagen | Kastenwagen | Koffer | Pritsche | Hochdach | Wohnwagen | Kuehlwagen | Tankwagen | Sattelzug | Wohnmobil => 1, Sportwagen | Oldtimer | Motorrad => 2, _ => 0 }];
            let mut n = w % 100;
            t.iter().position(|h| { let da = n < *h as u32; if !da { n -= *h as u32 } da }).unwrap_or(0) as u8
        }
    };
    // (three in ten have seen years outdoors, in the villages four; what somebody cares for has not)
    let alt = !matches!(a, Sportwagen | Taxi | Streifenwagen) && alter % 10 < if dorf { 4 } else { 3 };
    farbe + if alt { LACKE } else { 0 }
}

#[derive(Clone, Debug)]
pub struct Wagen {
    pub art: Wagenart,
    pub farbe: u8,
    /// its frame: the ground under its middle, front +z, left +x
    pub lage: Iso,
    pub delle: Arc<Delle>,
    koerper: Option<BodyId>,
    /// a body that moves (else ground, or a fixed box)
    pub wach: bool,
    still: u16,
    v: Vec3,
    /// its highest field when its body's shape was made, when its last sound was
    form: f32,
    klang: u16,
    /// (gefahren.rs) somebody drives it: the body of that vehicle, that body's middle in this frame.  It has none of its own then
    pub gefahren: Option<(BodyId, Vec3)>,
    /// how what moves by itself on it stands since somebody drove it, for the picture
    pub haltung: Option<Arc<crate::gefahren::Haltung>>,
    /// somebody levers it back onto its wheels
    stemmt: bool,
}

/// what a vehicle finds of the cars round it (Panzer::autos): their fields as they are in this tick
#[derive(Clone, Debug)]
pub struct Unterlage {
    pub nr: Nr,
    lage: Iso,
    art: Wagenart,
    delle: Arc<Delle>,
}

impl Unterlage {
    /// where a ray meets its top: how far -> (t, the normal).  (As if it were level: a few degrees do not matter)
    pub fn strahl(&self, von: Vec3, d: Vec3, weit: f64) -> Option<(f64, Vec3)> {
        let (o, r) = (self.lage.inverse_transform_point(von), self.lage.inverse_transform_vector(d));
        if r.y > -0.3 {
            return None;
        }
        let m = self.art.mass();
        let hoch = |x: f64, z: f64| oben(m, &self.delle, x, z);
        // (straight down and once more from where that is)
        let mut t = 0.0;
        for _ in 0..2 {
            let h = hoch(o.x + r.x * t, o.z + r.z * t)?;
            t = ((h - o.y) / r.y).max(0.0);
        }
        let (x, z) = (o.x + r.x * t, o.z + r.z * t);
        let e = 0.12;
        let q = |a: f64, b: f64| hoch(a, b).unwrap_or(0.0);
        let n = Vec3::new(clamp(q(x - e, z) - q(x + e, z), -0.16, 0.16), 2.0 * e, clamp(q(x, z - e) - q(x, z + e), -0.16, 0.16)).normalize_or_zero();
        (t <= weit).then(|| (t, self.lage.transform_vector(n)))
    }
}

/// how high its top is at a place in its frame, between the fields' middles (None: beside it)
fn oben(m: &Mass, d: &Delle, x: f64, z: f64) -> Option<f64> {
    if x.abs() > m.halb[0] || z.abs() > m.halb[2] {
        return None;
    }
    let f = m.feld();
    let (u, v) = (clamp((x + m.halb[0]) / f[0] - 0.5, 0.0, (NX - 1) as f64), clamp((z + m.halb[2]) / f[1] - 0.5, 0.0, (NZ - 1) as f64));
    let (i, k) = ((u as usize).min(NX - 2), (v as usize).min(NZ - 2));
    let (a, b) = (u - i as f64, v - k as f64);
    let h = |i: usize, k: usize| d.h[k][i] as f64;
    Some((h(i, k) * (1.0 - a) + h(i + 1, k) * a) * (1.0 - b) + (h(i, k + 1) * (1.0 - a) + h(i + 1, k + 1) * a) * b)
}

/// a vehicle ran against something that gave way: one push at a time, not one with every tick
pub fn anstossen(p: &mut Panzer, stark: f64) {
    if p.anstoss.is_none_or(|a| a.0 > 0.55) {
        p.anstoss = Some((0.0, stark));
    }
}

/// does it drive over cars
pub fn walzt(b: &Bauart) -> bool {
    b.antrieb == Antrieb::Kette && b.luft.is_none() && b.w.masse >= WALZT
}

/// where the underside of a tracked vehicle is over a place of its frame, how that leans (z: rising to the front > 0); a track's?
fn unterseite(b: &Bauart, hub: &[[f64; 2]; 2], x: f64, z: f64) -> Option<(f64, f64, bool)> {
    let (zf, zh) = (b.achsen[0], b.achsen[b.n() - 1]);
    let kette = (x.abs() - b.spur).abs() < 0.5 * b.breite + 0.03;
    if kette {
        let h = &hub[usize::from(x < 0.0)];
        // (the wheel or the sprocket before the first road wheel, behind the last one)
        let (vorn, hinten) = if b.trieb[0] > b.leit[0] { ((b.trieb, b.trieb_r()), (b.leit, b.leit_r)) } else { ((b.leit, b.leit_r), (b.trieb, b.trieb_r())) };
        let (s, q, (c, r), h0) = if z > zf { (1.0, z - zf, vorn, h[0]) } else if z < zh { (-1.0, zh - z, hinten, h[1]) } else {
            let t = (z - zh) / (zf - zh);
            return Some((h[1] + (h[0] - h[1]) * t, 0.0, true));
        };
        // (a line to its circle's lower side, then round it)
        let ziel = (c[0] * s) - if s > 0.0 { zf } else { -zh };
        let p = [[0.25 * b.rolle_r, h0], [(ziel + 0.45 * r).max(0.3 * b.rolle_r + 0.1), c[1] - 0.89 * r], [ziel + 0.85 * r, c[1] - 0.53 * r], [ziel + r + 0.05, c[1]]];
        if q <= p[0][0] {
            return Some((h0, 0.0, true));
        }
        return p.windows(2).find(|w| q <= w[1][0]).map(|w| { let steigt = (w[1][1] - w[0][1]) / (w[1][0] - w[0][0]).max(1e-6); (w[0][1] + steigt * (q - w[0][0]), s * steigt, true) });
    }
    if x.abs() > b.halb.x || (z - b.mitte.z).abs() > b.halb.z {
        return None;
    }
    // ---- the hull's floor, its nose
    let (boden, bug) = (b.mitte.y - b.halb.y, b.mitte.z + b.halb.z - 0.95);
    Some(if z > bug { (boden + 0.85 * (z - bug), 0.85, false) } else { (boden, 0.0, false) })
}

/// how hard a field is when it is so high (Pa)
fn haerte(m: &Mass, i: usize, k: usize, h: f64) -> f64 {
    let hb = m.bleibt(i, k);
    let h0 = m.oben(m.mitte(i, k)[1] / m.halb[2]);
    let t = clamp((h0 - h) / (h0 - hb).max(0.05), 0.0, 1.0);
    // (panes and posts first, then the doors, the sills)
    let duenn = if h > 0.92 && h0 > 1.2 { 26_000.0 } else { 62_000.0 };
    duenn + 60_000.0 * t * t * t * t / (1.04 - t)
}

/// how it feels (the tests try others: t_autos.rs --stell)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stell {
    /// how fast a vehicle's front goes up at most when a car lifts it (m/s); of what lifts it, how much holds it back; the most of both (times its weight)
    pub hebt: f64,
    pub haelt: f64,
    pub hoechstens: f64,
    /// what it costs at a walk (J for each m³), at speed (times Mass::kostet)
    pub zaeh: f64,
    pub kostet: f64,
    /// how much of the force that turns it does so
    pub kippt: f64,
    /// how deep a wheel presses the hardest parts below `bleibt` (a share of that)
    pub hart: f64,
    /// how fast a car goes along with what drives over it (a share of its speed)
    pub mit: f64,
}

pub const STELL: Stell = Stell { hebt: 1.5, haelt: 0.35, hoechstens: 1.7, zaeh: 90_000.0, kostet: 4.2, kippt: 0.85, hart: 0.62, mit: 0.35 };

impl Default for Stell {
    fn default() -> Stell {
        STELL
    }
}

#[derive(Clone, Debug, Default)]
pub struct Autos {
    pub wagen: BTreeMap<Nr, Wagen>,
    pub stell: Stell,
    /// how many were put there by hand
    frei: u32,
    uhr: u64,
    /// (while the weeks before a game are worked out: `ausgebrannt`) how hard and which way the blasts pushed each
    schub: Option<BTreeMap<Nr, [f64; 2]>>,
}

impl Autos {
    /// a car at a place (a test's, a picture's)
    pub fn stellen(&mut self, art: Wagenart, farbe: u8, lage: Iso) -> Nr {
        let nr = (FREI, self.frei);
        self.frei += 1;
        self.wagen.insert(nr, Wagen::neu(art, farbe, lage));
        nr
    }

    fn nahe(p: Vec3, r: f64, o: Vec3) -> bool {
        (p.x - o.x).abs() < r && (p.z - o.z).abs() < r
    }

    /// before the vehicles move: those they come near become bodies of their own; each is told what lies about it
    pub fn vorher(&mut self, sim: &mut Simulation, panzer: &mut [Panzer], mut land: Option<&mut crate::land_boden::LandBoden>) {
        self.uhr += 1;
        for p in panzer.iter_mut() {
            p.autos.clear();
            p.anstoss = p.anstoss.map(|a| (a.0 + DT, a.1)).filter(|a| a.0 < 1.5);
            if p.fracht.is_some() || p.flug.as_ref().is_some_and(|f| f.luft && f.ueber > 5.0) {
                // (whoever lets it out of the hold gives it its layers again)
                p.ueber_autos = false;
                continue;
            }
            let Some((v, _)) = sim.velocity(p.koerper) else { continue };
            let tempo = sqrt(v.x * v.x + v.z * v.z);
            let l = p.lage(sim);
            let m = l.transform_point(Vec3::new(0.0, 0.0, p.bau.mitte.z));
            let (hx, hz) = (p.bau.halb.x, p.bau.halb.z);
            let vor = Vec3::new(v.x, 0.0, v.z) * 0.14;
            let weit = hz.max(hx) + 7.0 + 0.2 * tempo;
            let trifft = |lage: &Iso, a: Wagenart, rand: f64| {
                let q = a.mass().halb;
                [Vec3::ZERO, vor].iter().any(|d| kaesten(&Iso::new(m + *d, l.rot), [hx + rand, hz + rand], lage, [q[0], q[2]]))
            };
            // ---- those of the land
            if tempo > 0.25 {
                if let Some(b) = land.as_deref_mut() {
                    for (nr, art, farbe, lage) in b.wagen_nahe(m, weit) {
                        // (a moored boat stays where it is)
                        if art.mass().tief == 0.0 && trifft(&lage, art, 0.45) {
                            b.wagen_nehmen(sim, nr);
                            let mut w = Wagen::neu(art, farbe, lage);
                            w.wecken(sim);
                            self.wagen.insert(nr, w);
                        }
                    }
                }
            }
            let walzt = walzt(&p.bau);
            let mut da = false;
            for (nr, w) in self.wagen.range_mut(..) {
                // (nor does one that is driven meet itself)
                if !Self::nahe(m, weit, w.lage.pos) || w.gefahren.is_some_and(|g| g.0 == p.koerper) {
                    continue;
                }
                let gross = w.art.mass().gross;
                da |= !gross;
                if !w.wach && w.gefahren.is_none() && tempo > 0.25 && (walzt || w.delle.hoechste() > FLACH) && trifft(&w.lage, w.art, 0.45) {
                    w.wecken(sim);
                }
                if walzt && !gross && (w.wach || w.gefahren.is_some()) {
                    p.autos.push(Unterlage { nr: *nr, lage: w.lage, art: w.art, delle: w.delle.clone() });
                }
            }
            // ---- it drives over them: their boxes do not stop it.  (Else it meets what a town's street has: trams, a train)
            if walzt && p.ueber_autos != da {
                p.ueber_autos = da;
                let m = crate::fracht::maske(&p.bau);
                sim.set_layers(p.koerper, crate::welt::EBENE_PANZER, if p.ueber_autos { m & !EBENE_AUTO } else { m });
            }
        }
        // ---- a body only where there is ground under it
        if self.uhr % 8 == 0 {
            for w in self.wagen.values_mut().filter(|w| w.gefahren.is_none()) {
                let da = land.as_deref().is_none_or(|b| b.da(w.lage.pos.x, w.lage.pos.z, w.art.mass().halb[2] + 1.0));
                if !da {
                    if let Some(k) = w.koerper.take() {
                        sim.remove(k);
                        w.wach = false;
                    }
                } else if w.koerper.is_none() {
                    w.liegen(sim);
                }
            }
        }
    }

    /// what the vehicles' undersides do to the fields they reach, and the fields to them; what their road wheels weigh on them
    pub fn druecken(&mut self, sim: &mut Simulation, panzer: &mut [Panzer], laute: &mut Vec<Laut>) {
        for p in panzer.iter_mut().filter(|p| !p.autos.is_empty()) {
            let autos = core::mem::take(&mut p.autos);
            let tritte = core::mem::take(&mut p.tritte);
            for u in &autos {
                if let Some(w) = self.wagen.get_mut(&u.nr) {
                    w.walzen(sim, p, self.stell, tritte.iter().filter(|t| t.0 == u.nr).map(|t| (t.1, t.2)), laute);
                }
            }
            p.autos = autos;
        }
    }

    /// after the step: where they are, what hit them, which of them lie still.  Who pushes one feels it
    pub fn nachher(&mut self, sim: &mut Simulation, panzer: &mut [Panzer], laute: &mut Vec<Laut>) {
        // ---- who touches whom, where; is it a blow from the side
        let mut beruehrt: Vec<(Nr, Option<usize>, Vec3, Vec3, bool)> = Vec::new();
        if self.wagen.values().any(|w| w.wach || w.gefahren.is_some()) {
            let wer: Vec<(BodyId, Nr)> = self.wagen.iter().filter_map(|(n, w)| w.gefahren.map(|g| g.0).or(w.koerper.filter(|_| w.wach)).map(|k| (k, *n))).collect();
            for m in sim.manifolds() {
                for (ich, er, n) in [(m.a, m.b, -m.normal), (m.b, m.a, m.normal)] {
                    let Some(w) = wer.iter().find(|w| w.0 == ich) else { continue };
                    if m.count > 0 {
                        // (what stands under it is no blow, nor who stands on it)
                        let (wessen, stoss) = (panzer.iter().position(|p| p.koerper == er), n.y.abs() < 0.7);
                        if stoss || wessen.is_some() {
                            let ort = m.points[..m.count].iter().fold(Vec3::ZERO, |a, p| a + p.point) * (1.0 / m.count as f64);
                            beruehrt.push((w.1, wessen, ort, n, stoss));
                        }
                    }
                }
            }
        }
        for (nr, w) in self.wagen.iter_mut() {
            w.brennen();
            if !w.wach && w.gefahren.is_none() {
                continue;
            }
            // (a vehicle before a wall behind it)
            let seite = |b: &&(Nr, Option<usize>, Vec3, Vec3, bool)| b.0 == *nr && b.4;
            let bei = beruehrt.iter().find(|b| seite(b) && b.1.is_some()).or_else(|| beruehrt.iter().find(seite));
            // ---- one that is driven: its dents, what they do to what drives it
            if let Some((k, mitte)) = w.gefahren {
                if let (Some(i), Some((v, _))) = (sim.iso(k), sim.velocity(k)) {
                    w.lage = Iso::new(i.transform_point(-mitte), i.rot);
                    let ruck = w.beulen(v, bei.map(|b| (b.2, b.3)), laute);
                    w.v = v;
                    if let Some(p) = panzer.iter_mut().find(|p| ruck > 0.0 && p.koerper == k) {
                        crate::gefahren::aufprall(p, &mut w.delle, ruck);
                    }
                }
                continue;
            }
            if w.stemmt {
                w.aufrichten(sim);
                w.stemmt = w.lage.rot.rotate(Vec3::Y).y < 0.88;
                w.still = 0;
            }
            let ruck = w.folgen(sim, bei.map(|b| (b.2, b.3)), laute);
            // ---- the crumpling costs who pushes it more than the car's own weight does
            let Some(p) = beruehrt.iter().find(|b| b.0 == *nr && b.1.is_some()).and_then(|b| b.1).and_then(|n| panzer.get_mut(n)) else { continue };
            // ---- pinned against a wall it does not get up on end, nor does what is on wheels climb it: what is heavy crushes it
            let faehrt_darueber = walzt(&p.bau) && !w.art.mass().gross;
            if !faehrt_darueber {
                w.aufrichten(sim);
                let n = p.bau.n();
                let traegt = p.ketten.iter().flat_map(|k| &k.rollen[..n]).filter(|r| r.traegt).count();
                if let Some((v, d)) = sim.velocity(p.koerper).filter(|_| 10 * traegt < 13 * n) {
                    w.still = 0;
                    sim.set_velocity(p.koerper, Vec3::new(v.x, v.y.min(-0.15), v.z), Vec3::new(0.80 * d.x, d.y, 0.80 * d.z));
                    // (three times as heavy, or it only stands on it; one that slides along before it is pushed, not pressed)
                    if w.v.length() < 1.2 && p.bau.w.masse > 3.0 * w.art.mass().masse && !w.art.mass().gross {
                        w.quetschen(sim, 1.5 * clamp(p.bau.w.masse / 18_000.0, 0.25, 1.0), laute);
                    }
                }
            }
            let Some((v, d)) = sim.velocity(p.koerper) else { continue };
            let tempo = sqrt(v.x * v.x + v.z * v.z);
            if tempo > 0.4 {
                let j = w.art.mass().masse * (1.6 * ruck + 9.0 * DT);
                let ab = (j / p.bau.w.masse).min(0.35 * tempo);
                let k = 1.0 - ab / tempo;
                sim.set_velocity(p.koerper, Vec3::new(v.x * k, v.y, v.z * k), d);
                p.fahrt *= k;
                if ab > 0.4 {
                    anstossen(p, clamp(ab / 3.0, 0.15, 1.0));
                }
            }
        }
    }

    /// a blast near them, or a shell that met one: `r` how far it throws splinters (0: it does not burst), `mass` how big it is (1: 88 mm)
    pub fn beschuss(&mut self, sim: &mut Simulation, land: Option<&mut crate::land_boden::LandBoden>, ort: Vec3, richtung: Vec3, r: f64, mass: f64, laute: &mut Vec<Laut>) {
        // (how far its box is from there)
        let weg = |a: Wagenart, l: &Iso| {
            let (m, q) = (a.mass(), l.inverse_transform_point(ort));
            (q, Vec3::new((q.x.abs() - m.halb[0]).max(0.0), (q.y - m.halb[1]).max(-q.y).max(0.0), (q.z.abs() - m.halb[2]).max(0.0)).length())
        };
        // ---- those of the land it reaches
        if let Some(b) = land {
            for (nr, art, farbe, lage) in b.wagen_um(ort, r + 7.0, r > 0.0) {
                if weg(art, &lage).1 <= r.max(0.35) {
                    b.wagen_nehmen(sim, nr);
                    let mut w = Wagen::neu(art, farbe, lage);
                    w.liegen(sim);
                    self.wagen.insert(nr, w);
                }
            }
        }
        for (nr, w) in self.wagen.iter_mut() {
            let m = w.art.mass();
            if !Self::nahe(ort, r + 7.0, w.lage.pos) {
                continue;
            }
            let (q, d) = weg(w.art, &w.lage);
            if d > r.max(0.35) {
                continue;
            }
            let nah = if r > 0.0 { 1.0 - d / r } else { 1.0 };
            let delle = Arc::make_mut(&mut w.delle);
            let vorher = delle.glas;
            if nah > 0.25 {
                delle.glas = 15;
            }
            let hin = w.lage.inverse_transform_vector(if r > 0.0 { w.lage.transform_point(Vec3::new(0.0, 0.5 * m.halb[1], 0.0)) - ort } else { richtung }).normalize_or_zero();
            delle.schlag(q, hin, 0.45 * nah * clamp(mass, 0.2, 1.2));
            if d < 0.30 * r.max(1.0) && mass > 0.2 && delle.brand == 0.0 && delle.feuer == 0.0 {
                delle.feuer = 38.0;
            }
            if vorher != delle.glas {
                laute.push(Laut { art: LautArt::Glas, ort: w.lage.pos });
            }
            // (it jumps)
            if let Some(s) = &mut self.schub {
                if r > 0.0 && nah > 0.4 {
                    let (s, v) = (s.entry(*nr).or_default(), w.lage.transform_vector(hin));
                    let l = (nah - 0.3) * clamp(mass, 0.3, 1.5) / sqrt(v.x * v.x + v.z * v.z).max(1e-3);
                    (s[0], s[1]) = (s[0] + v.x * l, s[1] + v.z * l);
                }
            } else if r > 0.0 && nah > 0.4 {
                w.wecken(sim);
                if let Some(k) = w.koerper {
                    let o = w.lage.transform_point(hin * -0.5 + Vec3::new(0.0, 0.3, 0.0));
                    sim.apply_impulse(k, (w.lage.transform_vector(hin) * 0.6 + Vec3::Y) * (m.masse * 2.6 * nah * clamp(mass, 0.3, 1.5)), o);
                }
            }
        }
    }
}

impl Autos {
    /// the weeks before a game begin (Spiel::umkaempft): no steps are made, what a blast throws comes to lie at once (`ausgebrannt`)
    pub(crate) fn wochen(&mut self) {
        self.schub = Some(BTreeMap::new());
    }

    /// what burns has burnt out, whatever jumped lies: weeks went by
    pub(crate) fn ausgebrannt(&mut self, sim: &mut Simulation, b: &crate::land_boden::LandBoden) {
        for w in self.wagen.values_mut().filter(|w| w.gefahren.is_none()) {
            if w.delle.feuer > 0.0 {
                let d = Arc::make_mut(&mut w.delle);
                (d.feuer, d.brand, d.glas, d.reifen, d.nr) = (0.0, 1.0, 15, 15, d.nr + 1);
            }
            if let Some(k) = w.koerper.take() {
                sim.remove(k);
            }
            w.wach = false;
        }
        // ---- pushed aside, turned; never into a building, never into another one
        for (nr, s) in self.schub.take().unwrap_or_default() {
            let Some(w) = self.wagen.get(&nr).filter(|w| w.gefahren.is_none() && w.haltung.is_none()) else { continue };
            let (art, da, m, l) = (w.art, w.lage, w.art.mass(), sqrt(s[0] * s[0] + s[1] * s[1]));
            let schiene = matches!(art, Wagenart::Lok | Wagenart::Gueterwagen | Wagenart::Offenwagen | Wagenart::Kesselwagen | Wagenart::Flachwagen);
            if m.tief > 0.0 || schiene || l < 0.1 {
                continue;
            }
            let wurf = |k: u32| zufall(nr, k);
            if art == Wagenart::Fahrraeder {
                // (a rack of bicycles: a heap of bent ones)
                if let Some(w) = self.wagen.get_mut(&nr) {
                    let d = Arc::make_mut(&mut w.delle);
                    for (n, h) in d.h.iter_mut().flatten().enumerate() {
                        *h = h.min(0.16 + 0.34 * wurf(9 + n as u32 / 3) as f32);
                    }
                    d.nr += 1;
                }
            }
            let leicht = dritte_wurzel(1500.0 / m.masse).min(1.8);
            let hin = da.transform_vector(Vec3::Z);
            for teil in [1.0, 0.6, 0.3] {
                let weit = teil * (0.9 * l * leicht).min(2.4) / l;
                let (x, z) = (da.pos.x + s[0] * weit, da.pos.z + s[1] * weit);
                let (sn, cs) = physics::math::sincos(teil * (0.7 * l * leicht).min(1.1) * (2.0 * wurf(1) - 1.0));
                let n = sqrt(hin.x * hin.x + hin.z * hin.z).max(1e-6);
                let (hx, hz) = (hin.x / n, hin.z / n);
                let neu = lage(art, x, z, [hx * cs + hz * sn, hz * cs - hx * sn], &|x, z| b.hoehe(x, z));
                let halb = [m.halb[0] + 0.15, m.halb[2] + 0.15];
                // (its corners, the middles of its sides)
                let haus = [-1.0, 0.0, 1.0].iter().any(|i| [-1.0, -0.5, 0.0, 0.5, 1.0].iter().any(|k| { let p = neu.transform_point(Vec3::new(i * halb[0], 0.0, k * halb[1])); b.haus_da(p.x, p.z) }));
                let r = m.halb[2] + 9.0;
                let frei = !haus
                    && (neu.pos.y - da.pos.y).abs() < 0.8
                    && self.wagen.iter().all(|(a, v)| *a == nr || !Self::nahe(neu.pos, r, v.lage.pos) || !kaesten(&neu, halb, &v.lage, [v.art.mass().halb[0], v.art.mass().halb[2]]))
                    && b.wagen_nahe(neu.pos, r).iter().all(|v| !kaesten(&neu, halb, &v.3, [v.1.mass().halb[0], v.1.mass().halb[2]]));
                if frei {
                    if let Some(w) = self.wagen.get_mut(&nr) {
                        w.lage = neu;
                    }
                    break;
                }
            }
        }
    }
}

/// 0 .. 1, of a thing's number: the same each time
fn zufall(nr: Nr, k: u32) -> f64 {
    (landstrich::noise::hash2(nr.0 as i32, nr.1 as i32, 0x5C4B ^ k) & 0xFFFF) as f64 / 65535.0
}

/// the cube root of what is not negative (a blast reaches as far as its charge's; the same on every machine)
pub fn dritte_wurzel(x: f64) -> f64 {
    let mut y = 1.0 + x / 3.0;
    for _ in 0..40 {
        y = (2.0 * y + x / (y * y)) / 3.0;
    }
    y
}

impl Autos {
    /// a bullet that met one: a hole's dent, the pane it went through
    pub fn kugel(&mut self, sim: &mut Simulation, land: Option<&mut crate::land_boden::LandBoden>, ort: Vec3, richtung: Vec3, laute: &mut Vec<Laut>) {
        let drin = |a: Wagenart, l: &Iso| {
            let (h, q) = (a.mass().halb, l.inverse_transform_point(ort));
            q.x.abs() < h[0] + 0.12 && q.z.abs() < h[2] + 0.12 && q.y > -0.1 && q.y < 2.0 * h[1] + 0.12
        };
        if let Some(b) = land {
            for (nr, art, farbe, lage) in b.wagen_nahe(ort, 7.0) {
                if drin(art, &lage) {
                    b.wagen_nehmen(sim, nr);
                    let mut w = Wagen::neu(art, farbe, lage);
                    w.liegen(sim);
                    self.wagen.insert(nr, w);
                }
            }
        }
        for w in self.wagen.values_mut().filter(|w| Self::nahe(ort, 7.0, w.lage.pos)) {
            if !drin(w.art, &w.lage) {
                continue;
            }
            let (q, r, m) = (w.lage.inverse_transform_point(ort), w.lage.inverse_transform_vector(richtung), w.art.mass());
            // (above its belt, where its flank or its front is met)
            let scheibe = if q.y < 0.95 { 0 } else if r.z.abs() > r.x.abs() { if r.z < 0.0 { 1 } else { 2 } } else if q.x > 0.0 { 4 } else { 8 };
            let bricht = scheibe & !w.delle.glas != 0;
            let neu = (w.delle.stoesse as usize) < STOESSE && w.delle.stoss[..w.delle.stoesse as usize].iter().all(|s| (s.ort[0] as f64 - q.x).abs() + (s.ort[2] as f64 - q.z).abs() > 0.45);
            if !bricht && !neu {
                continue;
            }
            let d = Arc::make_mut(&mut w.delle);
            if bricht {
                d.glas |= scheibe;
                d.nr += 1;
                laute.push(Laut { art: LautArt::Glas, ort: w.lage.transform_point(Vec3::new(0.0, m.halb[1], 0.0)) });
            }
            if neu {
                d.schlag(q, r, 0.035);
            }
        }
    }
}

/// no higher than this anybody drives over it: it is ground
pub const FLACH: f64 = 0.56;

/// do two boxes on the ground overlap (their frames, half their breadth and length)
fn kaesten(a: &Iso, ha: [f64; 2], b: &Iso, hb: [f64; 2]) -> bool {
    let achsen = |i: &Iso| [Vec3::X, Vec3::Z].map(|v| { let w = i.rot.rotate(v); let l = sqrt(w.x * w.x + w.z * w.z).max(1e-6); [w.x / l, w.z / l] });
    let (u, w) = (achsen(a), achsen(b));
    let d = [b.pos.x - a.pos.x, b.pos.z - a.pos.z];
    let punkt = |p: [f64; 2], q: [f64; 2]| p[0] * q[0] + p[1] * q[1];
    u.iter().chain(&w).all(|&n| punkt(d, n).abs() < ha[0] * punkt(u[0], n).abs() + ha[1] * punkt(u[1], n).abs() + hb[0] * punkt(w[0], n).abs() + hb[1] * punkt(w[1], n).abs())
}

impl Delle {
    /// a blow at a place, this way, so deep (all in its own frame): beside one that is there already it makes that one deeper
    pub fn schlag(&mut self, ort: Vec3, hin: Vec3, tief: f64) {
        if tief < 0.015 {
            return;
        }
        self.nr += 1;
        let (o, h) = ([ort.x as f32, ort.y as f32, ort.z as f32], [hin.x as f32, hin.y as f32, hin.z as f32]);
        let n = self.stoesse as usize;
        let ab = |a: [f32; 3], b: [f32; 3]| (a[0] - b[0]) * (a[0] - b[0]) + (a[2] - b[2]) * (a[2] - b[2]);
        if let Some(s) = self.stoss[..n].iter_mut().find(|s| ab(s.ort, o) < 0.30) {
            s.tief = (s.tief + 0.5 * tief as f32).max(tief as f32).min(0.55);
        } else if n < STOESSE {
            self.stoss[n] = Stoss { ort: o, hin: h, tief: tief.min(0.55) as f32 };
            self.stoesse += 1;
        } else if let Some(s) = self.stoss.iter_mut().min_by(|a, b| a.tief.total_cmp(&b.tief)).filter(|s| (s.tief as f64) < tief) {
            *s = Stoss { ort: o, hin: h, tief: tief.min(0.55) as f32 };
        }
    }

    /// what follows from how high its fields are now: panes, tyres -> (panes that broke just now, tyres)
    fn folgen(&mut self, m: &Mass) -> (u8, u8) {
        let (glas, reifen) = (self.glas, self.reifen);
        let mut ab = [0.0f64; 4];
        for k in 0..NZ {
            for i in 0..NX {
                let [x, z] = m.mitte(i, k);
                let t = z / m.halb[2];
                let h0 = m.oben(t);
                if h0 < 0.70 * m.halb[1] {
                    continue;
                }
                let d = h0 - self.h[k][i] as f64;
                let vorn = m.profil.iter().rev().find(|p| p[1] > 0.95).map_or(0.0, |p| p[0]);
                if t > vorn - 0.12 { ab[0] = ab[0].max(d) }
                if t < vorn - 0.75 { ab[1] = ab[1].max(d) }
                if x > 0.0 { ab[2] = ab[2].max(d) } else { ab[3] = ab[3].max(d) }
            }
        }
        for (b, d) in ab.iter().enumerate() {
            if *d > 0.10 {
                self.glas |= 1 << b;
            }
        }
        for (n, r) in [(1.0, 1), (-1.0, 1), (1.0, 0), (-1.0, 0)].iter().enumerate() {
            let k = clamp((m.achsen[r.1] + m.halb[2]) / m.feld()[1], 0.0, (NZ - 1) as f64) as usize;
            let i = if r.0 > 0.0 { NX - 1 } else { 0 };
            if (self.h[k][i] as f64) < 2.05 * m.rad {
                self.reifen |= 1 << n;
            }
        }
        (self.glas & !glas, self.reifen & !reifen)
    }
}

/// a whole one as a body
pub fn kasten(a: Wagenart) -> Option<Shape> {
    Wagen::neu(a, 0, Iso::IDENTITY).huelle()
}

/// a hull's points; `eng` 2: drawn in, for one that stands in something
fn schmal(mut p: Vec<Vec3>, eng: u8) -> Vec<Vec3> {
    if eng > 1 {
        for q in &mut p {
            (q.x, q.z) = (0.6 * q.x, 0.6 * q.z);
        }
    }
    p
}

impl Wagen {
    pub(crate) fn neu(art: Wagenart, farbe: u8, lage: Iso) -> Wagen {
        Wagen { art, farbe, lage, delle: Arc::new(Delle::neu(art)), koerper: None, wach: false, still: 0, v: Vec3::ZERO, form: 0.0, klang: 0, gefahren: None, haltung: None, stemmt: false }
    }

    pub fn koerper(&self) -> Option<BodyId> {
        self.koerper
    }

    /// its box as it is now: level between its axles, rising before and behind them, as high as its fields
    fn huelle(&self) -> Option<Shape> {
        let m = self.art.mass();
        let [b, _, l] = m.halb;
        if m.tief > 0.0 {
            // (a hull: its bottom, its gunwale; pointed ahead, unless it is a ferry or a houseboat)
            let bug = if matches!(self.art, Wagenart::Faehre | Wagenart::Hausboot) { 0.9 } else { 0.15 };
            let bord = m.halb[1] * m.profil.iter().map(|q| q[1]).fold(1.0, f64::min);
            let p: Vec<Vec3> = [(-1.0, 0.85, 0.7), (-0.6, 1.0, 1.0), (0.35, 1.0, 1.0), (0.75, 0.72, 0.6), (1.0, bug, 0.0)].iter().flat_map(|&(z, x, t): &(f64, f64, f64)| {
                [-1.0, 1.0].into_iter().flat_map(move |s| [Vec3::new(s * x * b, bord, z * l), Vec3::new(0.72 * s * x * b, -m.tief * t, 0.92 * z * l)])
            }).collect();
            return Shape::hull_from_points(&p).ok();
        }
        // (an articulated lorry that was left with its trailer askew)
        if let Some(r) = self.haltung.as_ref().and_then(|h| h.auflieger).map(|a| self.lage.inv_mul(&a)) {
            let zug = [[2.35, 0.3], [2.35, 1.1], [6.0, 3.4], [8.18, 3.2], [8.18, 0.4]];
            let p: Vec<Vec3> = [-1.22, 1.22].iter().flat_map(|&x| {
                zug.iter().map(move |q| Vec3::new(x, q[1], q[0])).chain([[-8.12, 0.45], [-8.12, 3.96], [5.3, 3.96], [-4.0, 0.0]].map(|q| r.transform_point(Vec3::new(x, q[1], q[0]))))
            }).collect();
            return Shape::hull_from_points(&p).ok();
        }
        let mut p = Vec::with_capacity(40);
        let flach = self.delle.hoechste() < 0.75;
        let hebt = if flach { 0.04 } else { 0.20f64.min(0.5 * m.rad) };
        for x in [-b, b] {
            for a in m.achsen {
                p.push(Vec3::new(0.94 * x, 0.0, a));
            }
            p.push(Vec3::new(0.94 * x, hebt, 0.97 * l));
            p.push(Vec3::new(0.94 * x, hebt, -0.97 * l));
        }
        // (what is not flat stops a lorry too, whose floor is higher than that)
        let mindestens = if self.delle.hoechste() > FLACH { 0.98f64.min(m.halb[1]) } else { 0.0 };
        for k in (0..NZ).step_by(3) {
            for (i, x) in [(0, -b), (1, -0.72 * b), (NX - 2, 0.72 * b), (NX - 1, b)] {
                let h = self.delle.h[k][i] as f64;
                // (the roof is narrower than the belt line)
                let h = if x.abs() > 0.9 * b { h.min(0.62 * m.halb[1]) } else { h };
                p.push(Vec3::new(x, h.max(0.10).max(mindestens), m.mitte(0, k)[1]));
            }
        }
        Shape::hull_from_points(&p).ok()
    }

    /// (gefahren.rs) it lies on its side: back onto its wheels
    pub(crate) fn hochstemmen(&mut self, sim: &mut Simulation) {
        self.wecken(sim);
        self.stemmt = self.wach;
    }

    /// ... the hull of whoever drives it: over the wheels as its vehicle's (fahrwerk.rs), above that as it is now, dents and all
    pub(crate) fn huelle_gefahren(&self, b: &Bauart, eng: u8) -> Option<Shape> {
        let m = self.art.mass();
        let z = b.zivil.as_ref()?;
        let mut p = crate::fahrwerk::kanten(b, false);
        // (a machine's arm, a tipper's body, a trailer move by themselves: its cab alone)
        let maschine = matches!(self.art, Wagenart::Gabelstapler | Wagenart::Bagger | Wagenart::Radbagger | Wagenart::Radlader | Wagenart::Raupe | Wagenart::Walze | Wagenart::Maehdrescher | Wagenart::Sattelzug | Wagenart::Motorrad);
        if maschine {
            let (q, h) = (z.haus[0], z.haus[1]);
            // (of the articulated lorry's box what is over the tractor unit)
            let (q, h) = if self.art == Wagenart::Sattelzug { (Vec3::new(0.0, 2.3, 7.1), Vec3::new(1.2, 1.2, 1.0)) } else { (q, h) };
            for k in 0..8 {
                let e = |b: usize, v: f64| if k & b == 0 { v } else { -v };
                p.push(q + Vec3::new(e(1, 0.9 * h.x), e(2, h.y), e(4, 0.9 * h.z)) - b.mitte);
            }
            // (a bucket, a blade, a cutter, forks ahead of its wheels: clear of the ground, or it would plough)
            if eng == 0 && matches!(self.art, Wagenart::Gabelstapler | Wagenart::Radlader | Wagenart::Raupe | Wagenart::Maehdrescher) {
                for x in [-0.9 * m.halb[0], 0.9 * m.halb[0]] {
                    p.extend([[0.45, m.halb[2]], [0.95, m.halb[2]]].map(|q| Vec3::new(x, q[0], q[1]) - b.mitte));
                }
            }
            // (its wheels are its bow and its stern)
            if eng == 0 && self.art == Wagenart::Motorrad {
                for z in [b.achsen[0] + 0.9 * b.rolle_r, b.achsen[b.n() - 1] - 0.9 * b.rolle_r] {
                    p.extend([[-0.08, 0.36], [0.08, 0.36], [-0.08, 0.62], [0.08, 0.62]].map(|q| Vec3::new(q[0], q[1], z) - b.mitte));
                }
            }
            return Shape::hull_from_points(&schmal(p, eng)).ok();
        }
        for k in (0..NZ).step_by(3) {
            for (i, x) in [(0, -m.halb[0]), (1, -0.72 * m.halb[0]), (NX - 2, 0.72 * m.halb[0]), (NX - 1, m.halb[0])] {
                let h = self.delle.h[k][i] as f64;
                let h = if x.abs() > 0.9 * m.halb[0] { h.min(0.62 * m.halb[1]) } else { h };
                p.push(Vec3::new(x, h.max(b.mitte.y), m.mitte(0, k)[1]) - b.mitte);
            }
        }
        Shape::hull_from_points(&schmal(p, eng)).ok()
    }

    /// (gefahren.rs) its own body is gone: whoever drives it brings one
    pub(crate) fn hergeben(&mut self, sim: &mut Simulation) {
        if let Some(k) = self.koerper.take() {
            sim.remove(k);
        }
        (self.wach, self.still, self.v) = (false, 0, Vec3::ZERO);
    }

    /// a body that moves
    pub(crate) fn wecken(&mut self, sim: &mut Simulation) {
        if self.wach {
            self.still = 0;
            return;
        }
        if let Some(k) = self.koerper.take() {
            sim.remove(k);
        }
        let m = self.art.mass();
        if m.tief > 0.0 {
            return;
        }
        let Some(form) = self.huelle() else { return };
        let h = self.delle.hoechste();
        let (b, l) = (2.0 * m.halb[0], 2.0 * m.halb[2]);
        let k = m.masse / 12.0;
        let masse = MassProps::new(m.masse, Vec3::new(0.0, (0.28 * h).min(0.75), 0.05 * m.halb[2]), Mat3::diagonal(Vec3::new(k * (h * h + l * l), k * (b * b + l * l), k * (b * b + h * h))));
        let ebene = if m.gross { EBENE_AUTO | EBENE_LADUNG } else { EBENE_AUTO };
        let r = RigidBody::dynamic(form, self.lage).with_mass(masse).with_friction(0.72).with_damping(0.05, 0.9).with_layers(ebene, u32::MAX);
        self.koerper = sim.add(r).ok();
        self.wach = self.koerper.is_some();
        (self.still, self.v, self.form) = (0, Vec3::ZERO, h as f32);
    }

    /// it lies still: a flat one is ground, a high one a fixed box
    pub(crate) fn liegen(&mut self, sim: &mut Simulation) {
        if let Some(k) = self.koerper.take() {
            sim.remove(k);
        }
        self.wach = false;
        let koerper = if self.delle.hoechste() <= FLACH {
            self.netz().map(|n| RigidBody::fixed(Shape::mesh(n), self.lage).with_friction(0.7).with_layers(EBENE_WELT, u32::MAX))
        } else {
            let ebene = if self.art.mass().gross { EBENE_AUTO | EBENE_LADUNG } else { EBENE_AUTO };
            self.huelle().map(|f| RigidBody::fixed(f, self.lage).with_layers(ebene, u32::MAX))
        };
        self.koerper = koerper.and_then(|r| sim.add(r).ok());
    }

    /// its fields as ground: their tops, a skirt down to the ground round them
    fn netz(&self) -> Option<TriMesh> {
        let m = self.art.mass();
        let (nx, nz) = (NX + 2, NZ + 2);
        let mut p = Vec::with_capacity(nx * nz);
        for k in 0..nz {
            for i in 0..nx {
                let rand = i == 0 || k == 0 || i == nx - 1 || k == nz - 1;
                let c = m.mitte(i.clamp(1, NX) - 1, k.clamp(1, NZ) - 1);
                let x = if i == 0 { -m.halb[0] - 0.12 } else if i == nx - 1 { m.halb[0] + 0.12 } else { c[0] };
                let z = if k == 0 { -m.halb[2] - 0.12 } else if k == nz - 1 { m.halb[2] + 0.12 } else { c[1] };
                p.push([x as f32, if rand { -0.05 } else { self.delle.h[k - 1][i - 1] }, z as f32]);
            }
        }
        let mut ix = Vec::with_capacity(6 * nx * nz);
        for k in 0..nz - 1 {
            for i in 0..nx - 1 {
                let e = [k * nx + i, k * nx + i + 1, (k + 1) * nx + i, (k + 1) * nx + i + 1].map(|q| q as u32);
                ix.extend([e[0], e[3], e[1], e[0], e[2], e[3]]);
            }
        }
        TriMesh::new(&p, &ix).ok()
    }

    /// a heavy vehicle on tracks on it
    fn walzen(&mut self, sim: &mut Simulation, p: &mut Panzer, st: Stell, tritte: impl Iterator<Item = (Vec3, f64)>, laute: &mut Vec<Laut>) {
        let b = p.bau.clone();
        let m = self.art.mass();
        let l = p.lage(sim);
        let Some((v, dreht)) = sim.velocity(p.koerper) else { return };
        let feld = m.feld();
        let flaeche = feld[0] * feld[1];
        let hub = [0, 1].map(|s| [p.ketten[s].rollen[0].hub, p.ketten[s].rollen[b.n() - 1].hub]);
        let delle = Arc::make_mut(&mut self.delle);
        let (mut kraft, mut moment, mut unten, mut ort) = (Vec3::ZERO, Vec3::ZERO, 0.0, Vec3::ZERO);
        let schwer = sim.iso(p.koerper).map_or(l.pos, |i| i.pos);
        let mut raum = 0.0;
        let lokal = self.lage.inverse_transform_vector(Vec3::new(v.x, 0.0, v.z));
        let tempo = sqrt(lokal.x * lokal.x + lokal.z * lokal.z);
        let neu = delle.nr == 0;
        let mut anders = false;
        let mut druecken = |delle: &mut Delle, i: usize, k: usize, neu: f64| {
            let alt = delle.h[k][i] as f64;
            let neu = neu.max(st.hart * m.bleibt(i, k)).min(alt);
            let ab = alt - neu;
            if ab > 1e-4 {
                delle.h[k][i] = neu as f32;
                raum += ab * flaeche;
                anders = true;
                if tempo > 0.05 {
                    for (w, r) in delle.weg[k][i].iter_mut().zip([lokal.x, lokal.z]) {
                        *w = (*w + (0.30 * ab * r / tempo) as f32).clamp(-0.32, 0.32);
                    }
                }
            }
        };
        // ---- the fields its underside goes into
        for k in 0..NZ {
            for i in 0..NX {
                let [x, z] = m.mitte(i, k);
                let h = delle.h[k][i] as f64;
                let w = self.lage.transform_point(Vec3::new(x, h, z));
                let q = l.inverse_transform_point(w);
                let Some((u, steigt, kette)) = unterseite(&b, &hub, q.x, q.z) else { continue };
                let tief = q.y - u;
                if tief <= 0.0 {
                    continue;
                }
                // (between its road wheels a track lies on what they carry it on: they have the force)
                if kette && steigt == 0.0 {
                    if tief > 0.02 {
                        druecken(delle, i, k, h - tief + 0.02);
                    }
                    continue;
                }
                let druck = haerte(m, i, k, h) * (tief / FEDERT).min(1.0);
                if tief > FEDERT {
                    druecken(delle, i, k, h - tief + FEDERT);
                }
                // (away from what leans: up and back; a track that runs down its slope pulls itself up on it)
                // (it lifts it, it does not throw it)
                let auf = (v + dreht.cross(w - schwer)).y;
                let n = Vec3::new(0.0, 1.0, -st.haelt * steigt);
                let f = l.transform_vector(n) * (druck * flaeche * clamp(1.0 - auf / st.hebt, 0.0, 1.0));
                kraft += f;
                moment += (w - schwer).cross(f);
                unten += f.y.max(0.0);
                ort += w * f.y.max(0.0);
            }
        }
        // ---- what its road wheels weigh on it
        for (w, f) in tritte {
            let mut v: [(usize, usize); 16] = [(0, 0); 16];
            let mut n = 0;
            let je = (b.achsen[0] - b.achsen[b.n() - 1]) / (b.n() - 1).max(1) as f64;
            let mitte = l.inverse_transform_point(w);
            for k in 0..NZ {
                for i in 0..NX {
                    let [x, z] = m.mitte(i, k);
                    let q = l.inverse_transform_point(self.lage.transform_point(Vec3::new(x, delle.h[k][i] as f64, z)));
                    if (q.x - mitte.x).abs() < 0.5 * b.breite + 0.10 && (q.z - mitte.z).abs() < 0.5 * je + 0.06 && n < v.len() {
                        v[n] = (i, k);
                        n += 1;
                    }
                }
            }
            for &(i, k) in &v[..n] {
                let druck = f / (n as f64 * flaeche);
                let h = delle.h[k][i] as f64;
                let gibt = clamp((druck - haerte(m, i, k, h)) / ZAEH, 0.0, 5.0);
                druecken(delle, i, k, h - gibt * DT);
            }
            unten += f;
            ort += w * f;
        }
        // ---- sheet metal hangs together: what stands high beside what is flat comes down with it
        if anders {
            for hin in [true, false] {
                for n in 0..NX * NZ {
                    let n = if hin { n } else { NX * NZ - 1 - n };
                    let (i, k) = (n % NX, n / NX);
                    let mut tiefst = f64::MAX;
                    for (a, c) in [(i.wrapping_sub(1), k), (i + 1, k), (i, k.wrapping_sub(1)), (i, k + 1)] {
                        if a < NX && c < NZ {
                            tiefst = tiefst.min(delle.h[c][a] as f64);
                        }
                    }
                    let h = delle.h[k][i] as f64;
                    let steil = if h > 0.95 { STEIL[0] } else { STEIL[1] };
                    let zu = tiefst + steil * if m.halb[1] > 2.0 { 1.5 } else { 1.0 };
                    if h > zu {
                        // (not all at once)
                        delle.h[k][i] = (h - (h - zu).min(3.5 * DT)).max(m.bleibt(i, k)) as f32;
                    }
                }
            }
            delle.nr += 1;
            if neu {
                anstossen(p, clamp(tempo / 11.0, 0.15, 1.0));
            }
        }
        // ---- what lifts it: no blow stops it at once, none throws it up
        let grenze = st.hoechstens * b.w.masse * 9.81;
        let mal = grenze / kraft.length().max(grenze);
        let mut kraft = kraft * mal;
        if kraft.length() > 1.0 {
            sim.apply_impulse(p.koerper, kraft * DT, schwer);
            sim.apply_angular_impulse(p.koerper, moment * (mal * st.kippt * DT));
        }
        // ---- what it costs: a share of its motion for all that is soft in it.  The motor does not make up for it at once: the tracks go as slowly
        if tempo > 0.05 && raum > 0.0 {
            let voll = m.weich().max(0.2);
            let anteil = (st.kostet * m.kostet * sqrt(60_000.0 / b.w.masse) * raum / (0.80 * voll)).min(0.9);
            let e = 0.5 * b.w.masse * tempo * tempo * anteil + st.zaeh * raum;
            let j = (e / tempo).min(0.45 * tempo * b.w.masse);
            let hin = Vec3::new(v.x, 0.0, v.z) * (1.0 / tempo);
            sim.apply_impulse(p.koerper, hin * -j, schwer);
            kraft -= hin * (0.3 * j / DT);
            let vor = l.rot.rotate(crate::panzer::VORN);
            let neu = v.dot(vor) - hin.dot(vor) * j / b.w.masse;
            p.fahrt = if p.fahrt >= 0.0 { p.fahrt.min(neu.max(0.0) + 0.35) } else { p.fahrt.max(neu.min(0.0) - 0.35) };
        }
        // ---- the car: pushed along, held where the weight is on it
        if let Some(k) = self.koerper {
            let mitte = if unten > 1.0 { ort * (1.0 / unten) } else { self.lage.pos };
            let schub = Vec3::new(-kraft.x, 0.0, -kraft.z);
            let halt = 0.6 * unten;
            let uebrig = (schub.length() - halt).max(0.0);
            let (w, d) = sim.velocity(k).unwrap_or_default();
            if uebrig > 0.0 {
                // (never faster than what pushes it)
                let r = schub.normalize_or_zero();
                let darf = (v.dot(r) * st.mit - w.dot(r)).max(0.0) * m.masse;
                sim.apply_impulse(k, r * (uebrig * DT).min(darf), mitte);
            }
            if unten > 1.0 {
                let j = (unten * DT).min(m.masse * 9.81 * 2.4 * DT);
                sim.apply_impulse(k, Vec3::new(0.0, -j, 0.0), mitte);
                let bremst = clamp(1.0 - halt * DT / (m.masse * w.length().max(0.3)), 0.0, 1.0);
                if uebrig <= 0.0 {
                    if let Some((w, _)) = sim.velocity(k) {
                        sim.set_velocity(k, Vec3::new(w.x * bremst, w.y, w.z * bremst), d * (0.5 + 0.5 * bremst));
                    }
                }
            }
            if unten > 1.0 || raum > 0.0 {
                self.still = 0;
            }
        }
        // ---- what breaks, how it sounds
        let (glas, reifen) = delle.folgen(m);
        if glas != 0 {
            laute.push(Laut { art: LautArt::Glas, ort: self.lage.pos });
        }
        if raum > 0.012 && self.klang == 0 || reifen != 0 {
            laute.push(Laut { art: LautArt::Blech, ort: self.lage.pos });
            self.klang = 16;
        }
        if (self.form as f64) - delle.hoechste() > 0.06 {
            self.form = delle.hoechste() as f32;
            if let (Some(k), Some(f)) = (self.koerper, self.huelle()) {
                sim.set_shape(k, f);
            }
        }
    }

    /// after the step (`bei`: where something touches it, which way that pushes) -> how much it was pushed off all at once (m/s)
    fn folgen(&mut self, sim: &mut Simulation, bei: Option<(Vec3, Vec3)>, laute: &mut Vec<Laut>) -> f64 {
        let Some(k) = self.koerper else { return 0.0 };
        let (Some(i), Some((v, w))) = (sim.iso(k), sim.velocity(k)) else { return 0.0 };
        self.lage = i;
        let stoss = self.beulen(v, bei, laute);
        self.v = v;
        // ---- it tips, but it does not roll over like a box
        let auf = i.rot.rotate(Vec3::Y).y;
        if auf < 0.86 && auf > 0.2 {
            sim.set_velocity(k, v, Vec3::new(w.x * 0.90, w.y, w.z * 0.90));
        }
        // ---- it lies still
        self.still = if v.length() < 0.06 && w.length() < 0.06 { self.still + 1 } else { 0 };
        if self.still > 45 {
            self.liegen(sim);
        }
        stoss
    }

    /// (karte_tick) one that is driven broke through something, a fence, a wall, a small tree, scraped along a guard rail: `ort`: where, `hin`: which way that
    /// pushes, `tief`: how deep (in the world's frame, m)
    pub(crate) fn streift(&mut self, ort: Vec3, hin: Vec3, tief: f64) {
        let (m, i) = (self.art.mass(), self.lage);
        let q = i.inverse_transform_point(ort);
        let q = Vec3::new(clamp(q.x, -m.halb[0], m.halb[0]), clamp(q.y, 0.35, 0.9), clamp(q.z, -m.halb[2], m.halb[2]));
        Arc::make_mut(&mut self.delle).schlag(q, i.inverse_transform_vector(Vec3::new(hin.x, 0.0, hin.z)).normalize_or_zero(), tief);
    }

    /// it moves with `v` now; what touched it (where, which way that pushes) in this tick leaves a dent as deep as it was stopped by it -> how much that was (m/s)
    fn beulen(&mut self, v: Vec3, bei: Option<(Vec3, Vec3)>, laute: &mut Vec<Laut>) -> f64 {
        let i = self.lage;
        let d = v - self.v;
        let ruck = sqrt(d.x * d.x + d.z * d.z);
        let m = self.art.mass();
        let mut stoss = 0.0;
        if let Some((ort, hin)) = bei.filter(|_| ruck > 0.45) {
            stoss = ruck;
            let r = i.inverse_transform_vector(Vec3::new(hin.x, 0.0, hin.z)).normalize_or_zero();
            let q = i.inverse_transform_point(ort);
            let q = Vec3::new(clamp(q.x, -m.halb[0], m.halb[0]), clamp(q.y, 0.35, 0.9), clamp(q.z, -m.halb[2], m.halb[2]));
            let delle = Arc::make_mut(&mut self.delle);
            // (one that is driven has crumple zones, a motor that has to last: a bump at a walking pace leaves a hand's breadth at most)
            delle.schlag(q, r, if self.gefahren.is_some() { 0.005 * ruck + 0.0021 * ruck * ruck } else { 0.036 * ruck });
            if ruck > if self.gefahren.is_some() && r.z.abs() > r.x.abs() { 7.0 } else { 4.0 } && delle.glas != 15 {
                delle.glas |= if r.z.abs() > r.x.abs() { if r.z < 0.0 { 1 } else { 2 } } else if r.x < 0.0 { 4 } else { 8 };
                laute.push(Laut { art: LautArt::Glas, ort: i.pos });
            }
            if self.klang == 0 {
                laute.push(Laut { art: LautArt::Blech, ort: i.pos });
                self.klang = 12;
            }
        }
        self.klang = self.klang.saturating_sub(1);
        stoss
    }

    /// somebody pushes it and it leans far: it comes down on its wheels again
    fn aufrichten(&mut self, sim: &mut Simulation) {
        let Some(k) = self.koerper else { return };
        let auf = self.lage.rot.rotate(Vec3::Y);
        if auf.y > 0.88 {
            return;
        }
        if let Some((v, w)) = sim.velocity(k) {
            // (about the way that turns its top up again)
            let r = auf.cross(Vec3::Y).normalize_or_zero();
            let r = if r == Vec3::ZERO { self.lage.rot.rotate(Vec3::Z) } else { r };
            let dreht = w.dot(r).max(clamp(3.0 * (0.88 - auf.y), 0.3, 2.2));
            sim.set_velocity(k, v, Vec3::new(r.x * dreht, 0.8 * w.y, r.z * dreht));
        }
    }

    /// what is heavy stands on it: all of it gives way, evenly, until that has its wheels on the ground
    fn quetschen(&mut self, sim: &mut Simulation, tempo: f64, laute: &mut Vec<Laut>) {
        let m = self.art.mass();
        let d = Arc::make_mut(&mut self.delle);
        for k in 0..NZ {
            for i in 0..NX {
                let h = d.h[k][i] as f64;
                d.h[k][i] = (h - tempo * DT).max((0.55 * m.bleibt(i, k)).min(h)) as f32;
            }
        }
        d.nr += 1;
        if d.folgen(m).0 != 0 {
            laute.push(Laut { art: LautArt::Glas, ort: self.lage.pos });
        }
        if self.klang == 0 {
            laute.push(Laut { art: LautArt::Blech, ort: self.lage.pos });
            self.klang = 20;
        }
        let hoch = d.hoechste();
        // (flat enough: it is ground, wheels go over it)
        if hoch <= FLACH && self.lage.rot.rotate(Vec3::Y).y > 0.8 {
            self.liegen(sim);
            return;
        }
        if self.form as f64 - hoch > 0.06 {
            self.form = hoch as f32;
            if let (Some(k), Some(f)) = (self.koerper, self.huelle()) {
                sim.set_shape(k, f);
            }
        }
    }

    fn brennen(&mut self) {
        if self.delle.feuer > 0.0 {
            let d = Arc::make_mut(&mut self.delle);
            d.feuer = (d.feuer - DT as f32).max(0.0);
            // (black after a quarter of a minute)
            d.brand = (d.brand + DT as f32 / 16.0).min(1.0);
            if d.brand > 0.3 && (d.glas, d.reifen) != (15, 15) {
                (d.glas, d.reifen) = (15, 15);
                d.nr += 1;
            }
        }
    }
}

/// a car's frame on the ground (`hoehe`: how high that is), its front towards `hin`: it leans as the ground does under its wheels
pub fn lage(a: Wagenart, x: f64, z: f64, hin: [f64; 2], hoehe: &dyn Fn(f64, f64) -> f64) -> Iso {
    let m = a.mass();
    if m.tief > 0.0 {
        // (`hoehe` is the water's level there)
        return Iso::new(Vec3::new(x, hoehe(x, z), z), Quat::from_axis_angle(Vec3::Y, atan2(hin[0], hin[1])));
    }
    let (v, h) = (m.achsen[1], m.achsen[0]);
    let b = 0.82 * m.halb[0];
    let ort = |s: f64, l: f64| hoehe(x + hin[0] * l + hin[1] * s, z + hin[1] * l - hin[0] * s);
    let (vl, vr, hl, hr) = (ort(b, v), ort(-b, v), ort(b, h), ort(-b, h));
    let laengs = (0.5 * (vl + vr) - 0.5 * (hl + hr)) / (v - h);
    let quer = (0.5 * (vl + hl) - 0.5 * (vr + hr)) / (2.0 * b);
    let y = 0.25 * (vl + vr + hl + hr) - laengs * 0.5 * (v + h);
    let gier = Quat::from_axis_angle(Vec3::Y, atan2(hin[0], hin[1]));
    // (no steeper than a street: beside a wall or a bank it stands on what is under its middle)
    let hang = |t: f64| clamp(t, -0.30, 0.30);
    let rot = gier.mul(Quat::from_axis_angle(Vec3::X, -atan2(hang(laengs), 1.0))).mul(Quat::from_axis_angle(Vec3::Z, atan2(hang(quer), 1.0)));
    Iso::new(Vec3::new(x, y, z), rot)
}

/// the kinds that share one Dingart, in the order of the numbers whoever puts one there may give (landstrich abgestellt.rs GENAU)
fn genau(d: &landstrich::typen::Ding) -> Option<Wagenart> {
    use landstrich::typen::Dingart;
    use Wagenart::*;
    let v: &[Wagenart] = match d.art {
        Dingart::Lastwagen => &[Koffer, Kuehlwagen, Kipper, Tankwagen, Fahrmischer, Muellwagen, Feuerwehr, Autokran, Sattelzug],
        Dingart::Lieferwagen => &[Lieferwagen, Kastenwagen, Pritsche, Hochdach, Rettungswagen],
        Dingart::Bagger => &[Bagger, Radbagger, Radlader, Raupe, Walze],
        Dingart::Traktor => &[Traktor, Maehdrescher],
        Dingart::Anhaenger => &[Anhaenger, Ladewagen, Pflug, Egge],
        Dingart::Wohnwagen => &[Wohnwagen, Wohnmobil],
        _ => return None,
    };
    if d.wurf & landstrich::abgestellt::GENAU == 0 { None } else { v.get((d.wurf & 15) as usize).copied() }
}

/// which kind a thing of a place is, its colour (None: none of these).  The same for the body and the picture
pub fn von_ding(o: &landstrich::orte::Ort, d: &landstrich::typen::Ding) -> Option<(Wagenart, u8)> {
    use landstrich::orte::OrtArt;
    use landstrich::typen::Dingart;
    use Wagenart::*;
    let wurf = landstrich::noise::hash2((d.x * 10.0) as i32, (d.z * 10.0) as i32, 0xA070 ^ d.wurf as u32);
    let aus = |v: &[(Wagenart, u32)]| {
        let mut n = (wurf & 0x3FF) % v.iter().map(|a| a.1).sum::<u32>();
        v.iter().find(|a| { let da = n < a.1; if !da { n -= a.1 } da }).map_or(v[0].0, |a| a.0)
    };
    let stadt = matches!(o.art, OrtArt::Stadt | OrtArt::Grossstadt);
    let a = match d.art {
        _ if genau(d).is_some() => genau(d)?,
        Dingart::Auto if stadt => aus(&[(Kleinwagen, 19), (Kompakt, 24), (Limousine, 12), (Kombi, 13), (Gelaendewagen, 12), (Van, 7), (Pickup, 2), (Motorrad, 3), (Hochdach, 6), (Sportwagen, 2), (Oldtimer, 1), (Taxi, 2), (Streifenwagen, 1)]),
        Dingart::Auto => aus(&[(Kleinwagen, 15), (Kompakt, 20), (Limousine, 8), (Kombi, 20), (Gelaendewagen, 14), (Van, 6), (Pickup, 7), (Wohnwagen, 2), (Motorrad, 2), (Hochdach, 5), (Sportwagen, 1), (Oldtimer, 2)]),
        Dingart::Lieferwagen => aus(&[(Lieferwagen, 40), (Kastenwagen, 32), (Pritsche, 18), (Hochdach, 10)]),
        Dingart::Lastwagen => aus(&[(Koffer, 30), (Kuehlwagen, 18), (Kipper, 17), (Tankwagen, 9), (Fahrmischer, 9), (Muellwagen, 9)]),
        Dingart::Bus => if d.wurf & 1 == 1 { Stadtbus } else { Reisebus },
        Dingart::Traktor => Traktor,
        Dingart::Bagger => aus(&[(Bagger, 64), (Radbagger, 36)]),
        Dingart::Gabelstapler => Gabelstapler,
        // (whoever puts one there says which: landstrich siedlung/boote.rs)
        Dingart::Boot => [Ruderboot, Motorboot, Segelboot, Kajuetboot, Ausflugsschiff, Fischkutter, Hausboot, Frachtkahn, Faehre][(d.wurf & 15).min(8) as usize],
        Dingart::Wohnwagen => Wohnwagen,
        Dingart::Anhaenger if !stadt && o.art != OrtArt::Stuetzpunkt => aus(&[(Anhaenger, 80), (Pflug, 20)]),
        Dingart::Anhaenger => Anhaenger,
        Dingart::Container => Container,
        Dingart::Schuttmulde => Mulde,
        Dingart::Fahrraeder => Fahrraeder,
        Dingart::Lokomotive => Lok,
        Dingart::Gueterwagen => aus(&[(Gueterwagen, 60), (Offenwagen, 40)]),
        Dingart::Kesselwagen => Kesselwagen,
        Dingart::Flachwagen => Flachwagen,
        _ => return None,
    };
    Some((a, anstrich(a, (wurf >> 11) & 0xFFF, wurf >> 23, !stadt)))
}

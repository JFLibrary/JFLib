// waffenausgabe -- (Munster, the model list) the open shelter at the vehicle park where all that a man carries lies to be looked at: the hand
// weapons across a table with their muzzles to the wall, the long tubes on the wall, the small gear and the ammunition on the table before it,
// the bombs on their trestles beside it.  Where each thing lies, nothing else: the shelter's model is content/munster/waffenausgabe.jfs (the
// same measures there), its collision content/munster/masse.jfs.
//
//   ORT, GIER   where the shelter stands on the park's north side, open to the yard
//   waffen      each hand weapon's place in the shelter's frame, for those that are known here
//   GERAET      the gear: model (munster_NAME), where, turned by

use alloc::vec::Vec;

use physics::{Iso, Quat, Vec3};

use crate::munster::Gelaende;

pub const ORT: [f64; 2] = [-75.0, 708.0];
pub const GIER: f64 = 0.0;

/// the front table: its top, its middle (z), from where to where (x)
const TISCH: [f64; 4] = [0.94, 1.20, -5.35, 5.35];
/// the slots on the wall [x, y]: the arms of their two holders end at this height, 30 cm to both sides
const WAND: [[f64; 2]; 6] = [[-3.9, 2.0], [0.0, 2.0], [3.9, 2.0], [-3.9, 1.45], [0.0, 1.45], [3.9, 1.45]];
const WAND_Z: f64 = -2.50;

/// how far a weapon reaches in its own frame (z its muzzle, y up, x to its left), its joints at rest: [x0, y0, z0, x1, y1, z1]
const UMRISS: &[(&str, [f64; 6])] = &[
    ("g95", [-0.024, -0.200, -0.290, 0.026, 0.142, 0.600]),
    ("g95sd", [-0.024, -0.200, -0.290, 0.026, 0.142, 0.760]),
    ("g36", [-0.028, -0.203, -0.299, 0.026, 0.152, 0.640]),
    ("m4a1", [-0.034, -0.200, -0.287, 0.030, 0.151, 0.550]),
    ("ak_12", [-0.043, -0.189, -0.300, 0.024, 0.139, 0.640]),
    ("g28", [-0.036, -0.175, -0.312, 0.036, 0.179, 0.735]),
    ("mg5", [-0.039, -0.112, -0.419, 0.079, 0.180, 0.770]),
    ("pkp_petscheneg", [-0.064, -0.132, -0.385, 0.054, 0.117, 0.806]),
    ("mp7a2", [-0.023, -0.200, -0.440, 0.023, 0.108, 0.200]),
    ("mp7sd", [-0.023, -0.200, -0.440, 0.023, 0.108, 0.365]),
    ("p8", [-0.016, -0.099, -0.057, 0.016, 0.047, 0.138]),
    ("m870", [-0.025, -0.115, -0.315, 0.040, 0.088, 0.735]),
    ("m1014", [-0.039, -0.113, -0.317, 0.026, 0.090, 0.693]),
    ("hk69a1", [-0.029, -0.104, -0.239, 0.025, 0.100, 0.431]),
];

/// the tubes on the wall: the height of the tube's underside in the weapon's frame
const ROHRE: &[(&str, f64)] = &[("panzerfaust_3", 0.028), ("rgw_90", 0.022), ("9k338_igla_s", 0.054), ("rpg_29", 0.026), ("fim_92_stinger", 0.053)];

/// the shelter in the world
pub fn lage(g: &Gelaende) -> Iso {
    Iso::new(g.ort(ORT[0], ORT[1]), Quat::from_axis_angle(Vec3::Y, GIER))
}

/// where the hand weapons lie, in the shelter's frame (the names of content/waffen)
pub fn waffen() -> Vec<(&'static str, Iso)> {
    let halb = 0.5 * core::f64::consts::PI;
    // (on its right side, the muzzle to the wall)
    let liegt = Quat::from_axis_angle(Vec3::Y, 2.0 * halb).mul(Quat::from_axis_angle(Vec3::Z, halb));
    let quer = Quat::from_axis_angle(Vec3::Y, -halb);
    let je = (TISCH[3] - TISCH[2]) / (UMRISS.len() - 1).max(1) as f64;
    let mut out = Vec::new();
    for (k, &(name, [x0, y0, z0, _, y1, z1])) in UMRISS.iter().enumerate() {
        let x = TISCH[2] + je * k as f64;
        out.push((name, Iso::new(Vec3::new(x - 0.5 * (y0 + y1), TISCH[0] - x0 + 0.002, TISCH[1] + 0.5 * (z0 + z1)), liegt)));
    }
    for (&(name, unten), [x, y]) in ROHRE.iter().zip(WAND) {
        out.push((name, Iso::new(Vec3::new(x + 0.10, y - 0.035 - unten, WAND_Z), quer)));
    }
    out
}

/// the gear in the shelter's frame: the model (munster_NAME), where it stands, turned to the left (degrees)
pub const GERAET: &[(&str, [f64; 3], f64)] = &[
    ("lag_dm51a1", [-5.350, 0.960, -1.950], 25.0),
    ("lag_rgd_5", [-5.180, 0.960, -1.950], 25.0),
    ("lag_nebelhandgranate", [-5.010, 0.960, -1.950], 25.0),
    ("lag_m67", [-4.840, 0.960, -1.950], 25.0),
    ("lag_f_1", [-4.670, 0.960, -1.950], 25.0),
    ("lag_l109a2", [-4.500, 0.960, -1.950], 25.0),
    ("lag_df_37", [-4.330, 0.960, -1.950], 25.0),
    ("lag_patrone_9", [-4.040, 0.960, -1.930], 0.0),
    ("lag_huelse_9", [-3.985, 0.960, -1.930], 0.0),
    ("lag_patrone_46", [-3.890, 0.960, -1.930], 0.0),
    ("lag_huelse_46", [-3.835, 0.960, -1.930], 0.0),
    ("lag_patrone_545", [-3.740, 0.960, -1.930], 0.0),
    ("lag_huelse_545", [-3.685, 0.960, -1.930], 0.0),
    ("lag_patrone_556", [-3.590, 0.960, -1.930], 0.0),
    ("lag_huelse_556", [-3.535, 0.960, -1.930], 0.0),
    ("lag_patrone_762x51", [-3.440, 0.960, -1.930], 0.0),
    ("lag_huelse_762x51", [-3.385, 0.960, -1.930], 0.0),
    ("lag_patrone_762x54", [-3.290, 0.960, -1.930], 0.0),
    ("lag_huelse_762x54", [-3.235, 0.960, -1.930], 0.0),
    ("lag_patrone_12_70", [-3.140, 0.960, -1.930], 0.0),
    ("lag_huelse_12_70", [-3.085, 0.960, -1.930], 0.0),
    ("lag_patrone_127x99", [-2.990, 0.960, -1.930], 0.0),
    ("lag_huelse_127x99", [-2.935, 0.960, -1.930], 0.0),
    ("lag_patrone_127x108", [-2.840, 0.960, -1.930], 0.0),
    ("lag_huelse_127x108", [-2.785, 0.960, -1.930], 0.0),
    ("lag_gurt_762", [-2.640, 0.960, -1.950], 0.0),
    ("lag_patrone_25", [-2.360, 0.960, -2.050], 0.0),
    ("lag_huelse_25", [-2.260, 0.960, -2.050], 0.0),
    ("lag_patrone_30", [-2.110, 0.960, -2.050], 0.0),
    ("lag_huelse_30", [-2.010, 0.960, -2.050], 0.0),
    ("lag_patrone_35", [-1.860, 0.960, -2.050], 0.0),
    ("lag_huelse_35", [-1.760, 0.960, -2.050], 0.0),
    ("lag_boden_120", [-1.560, 0.960, -2.030], 0.0),
    ("lag_boden_125", [-1.300, 0.960, -2.030], 0.0),
    ("lag_huelse_152", [-1.040, 0.960, -2.030], 0.0),
    ("lag_treibladung_155", [-0.780, 0.960, -2.030], 0.0),
    ("lag_granate_40mm", [-0.520, 0.960, -1.900], 0.0),
    ("lag_granate_40mm_geschoss", [-0.440, 0.960, -1.900], 0.0),
    ("lag_granate_40mm_huelse", [-0.360, 0.960, -1.900], 0.0),
    ("lag_moersergranate_120", [-0.170, 0.960, -2.000], 0.0),
    ("lag_tow_rohr", [0.660, 0.960, -2.200], 90.0),
    ("lag_tow", [0.660, 0.960, -1.850], 90.0),
    ("lag_konkurs_rohr", [2.000, 0.960, -2.220], 90.0),
    ("lag_konkurs", [2.000, 0.960, -1.870], 90.0),
    ("lag_bombe_250", [7.700, 0.200, 0.000], 0.0),
    ("lag_bombe_500", [8.550, 0.200, 0.000], 0.0),
    ("lag_bombe_500_ost", [9.450, 0.200, 0.000], 0.0),
    ("lag_aim_9x", [10.350, 0.106, 0.000], 0.0),
    ("lag_aim_120c", [11.200, 0.130, 0.000], 0.0),
    ("lag_rakete_70mm_werfer", [12.150, 0.200, 0.000], 0.0),
    ("lag_rakete_70mm", [12.450, 0.200, 0.000], 0.0),
    ("lag_klappspaten", [2.800, 0.960, -2.000], 0.0),
    ("lag_klappspaten_gefaltet", [3.000, 0.960, -1.850], 0.0),
    ("lag_rotpunkt", [3.170, 0.960, -1.800], 20.0),
    ("lag_rotpunkt_kasten", [3.280, 0.960, -1.800], 20.0),
    ("lag_zielfernrohr", [3.230, 0.960, -2.120], 90.0),
    ("lag_lasermodul", [3.440, 0.960, -1.820], 20.0),
    ("lag_nachtsichtgeraet", [3.610, 0.960, -1.820], 15.0),
    ("lag_nachtsichtgeraet_oben", [3.610, 0.960, -2.100], 15.0),
    ("lag_entfernungsmesser", [3.800, 0.960, -1.840], 15.0),
    ("lag_handfunkgeraet", [3.800, 0.960, -2.120], 10.0),
    ("lag_drohnensteuerung", [4.060, 0.960, -1.840], 10.0),
    ("lag_feldflasche", [4.020, 0.960, -2.140], 10.0),
    ("lag_tourniquet", [4.360, 0.960, -1.760], 0.0),
    ("lag_druckverband", [4.360, 0.960, -1.880], 0.0),
    ("lag_brustverschluss", [4.360, 0.960, -2.080], 0.0),
    ("lag_schiene", [4.550, 0.960, -1.800], 0.0),
    ("lag_schmerzmittel", [4.570, 0.960, -1.980], 0.0),
    ("lag_sprengladung", [4.860, 0.960, -1.800], 0.0),
    ("lag_sprengladung_scharf", [4.860, 0.960, -2.120], 0.0),
    ("lag_landmine", [5.300, 0.960, -1.950], 0.0),
    ("lag_drahtrolle", [6.600, 0.060, 1.900], 0.0),
    ("lag_trage", [6.700, 0.060, -0.200], 0.0),
    ("lag_trage_gefaltet", [6.300, 0.060, -1.200], 0.0),
    ("lag_drahtrolle_ausgelegt", [13.200, 0.060, 0.000], 0.0),
];

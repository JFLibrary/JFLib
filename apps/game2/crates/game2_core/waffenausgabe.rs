// waffenausgabe -- (Munster, the model list) the open shelter at the vehicle park where all that a man carries lies to be looked at: the hand
// weapons across a table with their muzzles to the wall, the long tubes on the wall, the small gear and the ammunition on the table before it,
// the bombs on their trestles beside it; beside that a second shelter with the other hand weapons on two tables (waffenkammer).  Where each thing lies, nothing else: the shelter's model is content/munster/waffenausgabe.jfs (the
// same measures there), its collision content/munster/masse.jfs.
//
//   ORT, GIER   where the shelter stands on the park's north side, open to the yard
//   KAMMER      where the second one stands
//   waffen      each hand weapon's place in the world, for those that are known here
//   GERAET      the gear: model (munster_NAME), where, turned by

use alloc::vec::Vec;

use physics::{Iso, Quat, Vec3};

use crate::munster::Gelaende;

pub const ORT: [f64; 2] = [-75.0, 708.0];
pub const GIER: f64 = 0.0;
pub const KAMMER: [f64; 2] = [-98.0, 708.0];

/// the front table: its top, its middle (z), from where to where (x)
const TISCH: [f64; 4] = [0.94, 1.20, -5.35, 5.35];
/// the second shelter's table at its wall
const TISCH_HINTEN: [f64; 4] = [0.96, -1.65, -5.35, 5.35];
/// the slots on the wall [x, y]: the arms of their two holders end at this height, 30 cm to both sides
const WAND: [[f64; 2]; 6] = [[-3.9, 2.0], [0.0, 2.0], [3.9, 2.0], [-3.9, 1.45], [0.0, 1.45], [3.9, 1.45]];
const WAND_Z: f64 = -2.50;

/// how far a weapon reaches in its own frame (z its muzzle, y up, x to its left), its joints at rest: [x0, y0, z0, x1, y1, z1]
const UMRISS: &[(&str, [f64; 6])] = &[
    ("g95", [-0.026, -0.145, -0.279, 0.025, 0.145, 0.611]),
    ("g95sd", [-0.026, -0.145, -0.279, 0.025, 0.145, 0.775]),
    ("g36", [-0.026, -0.145, -0.314, 0.024, 0.196, 0.691]),
    ("m4a1", [-0.030, -0.147, -0.314, 0.032, 0.145, 0.529]),
    ("ak_12", [-0.034, -0.158, -0.289, 0.024, 0.146, 0.651]),
    ("g28", [-0.035, -0.092, -0.379, 0.034, 0.180, 0.674]),
    ("mg5", [-0.048, -0.130, -0.440, 0.067, 0.190, 0.699]),
    ("pkp_petscheneg", [-0.129, -0.173, -0.338, 0.127, 0.128, 0.816]),
    ("mp7a2", [-0.027, -0.146, -0.368, 0.027, 0.116, 0.270]),
    ("mp7sd", [-0.027, -0.146, -0.368, 0.027, 0.116, 0.460]),
    ("p8", [-0.016, -0.093, -0.057, 0.019, 0.045, 0.140]),
    ("m870", [-0.024, -0.119, -0.300, 0.024, 0.074, 0.734]),
    ("m1014", [-0.034, -0.115, -0.304, 0.024, 0.077, 0.686]),
    ("hk69a1", [-0.028, -0.111, -0.365, 0.028, 0.127, 0.318]),
];

/// the second shelter's: the rifles in front, the machine guns, the shotgun, the pistols and the grenade launchers at the wall
const KAMMER_VORN: &[(&str, [f64; 6])] = &[
    ("hk416_f", [-0.030, -0.147, -0.352, 0.029, 0.130, 0.543]),
    ("hk416_f_sd", [-0.030, -0.147, -0.352, 0.029, 0.130, 0.699]),
    ("m4a1_sd", [-0.029, -0.147, -0.313, 0.029, 0.145, 0.673]),
    ("ak_74m", [-0.034, -0.169, -0.303, 0.026, 0.100, 0.648]),
    ("ak_12_sd", [-0.034, -0.158, -0.289, 0.024, 0.146, 0.794]),
    ("l85a3", [-0.044, -0.154, -0.360, 0.036, 0.174, 0.425]),
    ("l85a3_sd", [-0.044, -0.154, -0.360, 0.036, 0.174, 0.590]),
    ("maljuk_sd", [-0.031, -0.177, -0.353, 0.034, 0.149, 0.438]),
    ("mk_18_cqbr", [-0.029, -0.147, -0.251, 0.029, 0.136, 0.435]),
    ("hk416_f_c", [-0.030, -0.147, -0.297, 0.029, 0.130, 0.454]),
    ("l22a2", [-0.044, -0.154, -0.360, 0.027, 0.174, 0.206]),
    ("aks_74u", [-0.034, -0.169, -0.283, 0.026, 0.109, 0.452]),
    ("pp_2000", [-0.020, -0.131, -0.379, 0.022, 0.104, 0.201]),
    ("m110a1", [-0.033, -0.102, -0.394, 0.029, 0.192, 0.614]),
    ("l129a1", [-0.033, -0.114, -0.351, 0.033, 0.187, 0.635]),
    ("scar_h_pr", [-0.035, -0.105, -0.333, 0.043, 0.192, 0.740]),
    ("uar_10", [-0.035, -0.115, -0.324, 0.031, 0.173, 0.686]),
];
const KAMMER_HINTEN: &[(&str, [f64; 6])] = &[
    ("m240b", [-0.084, -0.096, -0.315, 0.105, 0.214, 0.949]),
    ("l7a2_gpmg", [-0.084, -0.096, -0.315, 0.105, 0.142, 0.919]),
    ("mag_58", [-0.080, -0.096, -0.356, 0.110, 0.139, 0.919]),
    ("pkm", [-0.105, -0.119, -0.341, 0.084, 0.128, 0.853]),
    ("swdm", [-0.033, -0.082, -0.323, 0.029, 0.178, 0.813]),
    ("saiga_12k", [-0.036, -0.178, -0.306, 0.024, 0.109, 0.666]),
    ("m17", [-0.018, -0.095, -0.045, 0.018, 0.045, 0.160]),
    ("glock_17_fr", [-0.018, -0.102, -0.054, 0.018, 0.040, 0.148]),
    ("l131a1", [-0.016, -0.102, -0.054, 0.018, 0.040, 0.148]),
    ("fort_17", [-0.016, -0.092, -0.050, 0.018, 0.040, 0.136]),
    ("mp_443_gratsch", [-0.018, -0.103, -0.052, 0.019, 0.041, 0.150]),
    ("m320_glm", [-0.037, -0.091, -0.361, 0.039, 0.225, 0.215]),
    ("l123a3", [-0.037, -0.091, -0.361, 0.043, 0.155, 0.278]),
    ("hk269_f", [-0.037, -0.083, -0.363, 0.039, 0.225, 0.213]),
    ("gp_34", [-0.034, -0.158, -0.289, 0.033, 0.146, 0.651]),
    ("gp_25", [-0.034, -0.169, -0.303, 0.035, 0.100, 0.648]),
];

/// the tubes on the wall, each on two holders 60 cm apart: what lies on them in the weapon's frame, [the underside's height at the front one, at the
/// one behind, z between them, x of the tube's axis]
const ROHRE: &[(&str, [f64; 4])] = &[
    ("panzerfaust_3", [0.022, 0.022, 0.100, 0.0]),
    ("rgw_90", [0.013, 0.041, -0.045, 0.0]),
    ("9k338_igla_s", [0.040, 0.040, -0.405, 0.0]),
    ("rpg_29", [0.021, 0.016, -0.050, 0.0]),
    ("fim_92_stinger", [0.045, 0.045, -0.405, 0.0]),
];
const ROHRE_KAMMER: &[(&str, [f64; 4])] = &[
    ("at4_cs", [-0.114, -0.114, -0.055, 0.080]),
    ("fgm_148_javelin", [0.126, 0.126, -0.185, 0.046]),
    ("rpg_7w", [0.011, 0.014, 0.005, 0.0]),
    ("nlaw", [0.032, 0.032, -0.015, 0.0]),
    ("piorun", [0.040, 0.040, -0.415, 0.0]),
    ("starstreak_hvm", [0.043, 0.043, 0.185, 0.0]),
];
const HALTER: f64 = 0.60;

/// the shelter in the world
pub fn lage(g: &Gelaende) -> Iso {
    Iso::new(g.ort(ORT[0], ORT[1]), Quat::from_axis_angle(Vec3::Y, GIER))
}

/// where the hand weapons lie in the world (the names of content/waffen)
pub fn waffen(g: &Gelaende) -> Vec<(&'static str, Iso)> {
    let halb = 0.5 * core::f64::consts::PI;
    // (on its right side, the muzzle to the wall)
    let liegt = Quat::from_axis_angle(Vec3::Y, 2.0 * halb).mul(Quat::from_axis_angle(Vec3::Z, halb));
    let quer = Quat::from_axis_angle(Vec3::Y, -halb);
    let kammer = Iso::new(g.ort(KAMMER[0], KAMMER[1]), Quat::from_axis_angle(Vec3::Y, GIER));
    let mut out = Vec::new();
    for (da, tisch, was) in [(lage(g), TISCH, UMRISS), (kammer, TISCH, KAMMER_VORN), (kammer, TISCH_HINTEN, KAMMER_HINTEN)] {
        let je = (tisch[3] - tisch[2]) / (was.len() - 1).max(1) as f64;
        for (k, &(name, [x0, y0, z0, _, y1, z1])) in was.iter().enumerate() {
            let x = tisch[2] + je * k as f64;
            out.push((name, da.mul(&Iso::new(Vec3::new(x - 0.5 * (y0 + y1), tisch[0] - x0 + 0.002, tisch[1] + 0.5 * (z0 + z1)), liegt))));
        }
    }
    for (da, was) in [(lage(g), ROHRE), (kammer, ROHRE_KAMMER)] {
        for (&(name, [vorn, hinten, z, seite]), [x, y]) in was.iter().zip(WAND) {
            // (thicker at one end, it lies askew)
            let liegt = quer.mul(Quat::from_axis_angle(Vec3::X, physics::math::atan2(vorn - hinten, HALTER)));
            let ort = Vec3::new(x, y - 0.035, WAND_Z) - liegt.rotate(Vec3::new(seite, 0.5 * (vorn + hinten), z));
            out.push((name, da.mul(&Iso::new(ort, liegt))));
        }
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

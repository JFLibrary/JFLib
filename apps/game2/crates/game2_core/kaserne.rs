// kaserne -- (Munster) the barracks behind the vehicle park: their streets, their buildings, their fence, the workshop that repairs
//
//   FLAECHEN, ECKEN   the streets, yards and paths as rectangles that touch and never overlap; the hollow corners between them, rounded
//   HAEUSER, KLEIN    what stands there: the buildings with the ground they take, the small things
//   platte, grund     what the map's ground has to know (munster.rs asks): where slabs lie, how high the earth over the magazine is
//   weg, klein        where the crews drive, which of the things are too small to keep anyone away
//   werkstatt         whether a vehicle stands in the workshop (gefecht.rs repairs it there)
//
// x to the east, z to the south, as in munster.rs; everything lies on the level ground of LAGER (LAGER_Y).  The pictures: src/bild_kaserne.rs.

use alloc::vec::Vec;

use physics::math::sqrt;

use crate::munster::{stufe, HOF};

/// what one drives or walks on
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Belag {
    Beton,
    Asphalt,
    Pflaster,
    Platten,
}

use Belag::{Asphalt, Beton, Pflaster, Platten};

/// the back of the barracks: [x0, z0, x1, z1], south of the yard, inside the fence
pub const BEREICH: [f64; 4] = [-272.0, 866.0, 322.0, 1112.0];

/// the streets from the west to the east: A of concrete behind the halls (10 m), B and C (8 m); the ones from the north to the south at x = -220,
/// -100, 100, 220, 300; the yards; the paths (2 m)
pub const FLAECHEN: [([f64; 4], Belag); 51] = [
    // the strip before the four halls, the streets
    ([-190.0, 862.0, 190.0, 875.0], Beton),
    ([-284.0, 897.0, 304.0, 907.0], Beton),
    ([-224.0, 968.0, 304.0, 976.0], Asphalt),
    ([-224.0, 1052.0, 304.0, 1060.0], Asphalt),
    ([-105.0, 875.0, -95.0, 897.0], Beton),
    ([95.0, 875.0, 105.0, 897.0], Beton),
    ([-105.0, 907.0, -95.0, 968.0], Beton),
    ([95.0, 907.0, 105.0, 968.0], Beton),
    ([-104.0, 976.0, -96.0, 1052.0], Asphalt),
    ([96.0, 976.0, 104.0, 1052.0], Asphalt),
    ([-224.0, 907.0, -216.0, 968.0], Asphalt),
    ([-224.0, 976.0, -216.0, 1052.0], Asphalt),
    ([216.0, 907.0, 224.0, 968.0], Asphalt),
    ([216.0, 976.0, 224.0, 1052.0], Asphalt),
    ([296.0, 907.0, 304.0, 968.0], Asphalt),
    ([296.0, 976.0, 304.0, 1052.0], Asphalt),
    // before the second row, the boiler house's drive
    ([-186.0, 907.0, -126.0, 914.0], Beton),
    ([-86.0, 907.0, 30.0, 914.0], Beton),
    ([126.0, 907.0, 186.0, 914.0], Beton),
    ([60.0, 907.0, 72.0, 941.0], Beton),
    // the garages' yard and its way out, where the lorries stand, the loading yard, the yard behind the workshop
    ([-186.0, 938.0, -126.0, 954.0], Beton),
    ([-126.0, 942.0, -105.0, 950.0], Beton),
    ([120.0, 938.0, 200.0, 968.0], Beton),
    ([-86.0, 914.0, -34.0, 940.0], Beton),
    ([-34.0, 944.0, 34.0, 968.0], Beton),
    // the washing place: in and out
    ([242.0, 907.0, 266.0, 914.0], Beton),
    ([242.0, 942.0, 266.0, 968.0], Beton),
    // before the magazine
    ([276.0, 1008.0, 296.0, 1024.0], Beton),
    // the parade ground, its way in
    ([-42.0, 986.0, 42.0, 1024.0], Pflaster),
    ([-6.0, 976.0, 6.0, 986.0], Pflaster),
    // the paths: along the quarters, across their courts, to their doors
    ([-206.0, 978.0, -114.0, 980.0], Platten),
    ([114.0, 978.0, 206.0, 980.0], Platten),
    ([-206.0, 1048.0, -114.0, 1050.0], Platten),
    ([114.0, 1048.0, 206.0, 1050.0], Platten),
    ([-216.0, 1016.0, -104.0, 1018.0], Platten),
    ([104.0, 1016.0, 216.0, 1018.0], Platten),
    ([-169.5, 1006.2, -167.0, 1016.0], Platten),
    ([-153.0, 1006.2, -150.5, 1016.0], Platten),
    ([-169.5, 1018.0, -167.0, 1027.8], Platten),
    ([-153.0, 1018.0, -150.5, 1027.8], Platten),
    ([150.5, 1006.2, 153.0, 1016.0], Platten),
    ([167.0, 1006.2, 169.5, 1016.0], Platten),
    ([150.5, 1018.0, 153.0, 1027.8], Platten),
    ([167.0, 1018.0, 169.5, 1027.8], Platten),
    // before the headquarters, to the canteen, to the medical building
    ([-96.0, 1027.0, -44.0, 1029.0], Platten),
    ([44.0, 1027.0, 96.0, 1029.0], Platten),
    ([-44.0, 1024.0, 44.0, 1030.0], Platten),
    ([-54.0, 1060.0, -50.0, 1067.0], Platten),
    ([60.0, 1060.0, 63.5, 1068.5], Platten),
    // to the hut with the grill
    ([148.5, 1060.0, 151.5, 1079.5], Platten),
    // outside the gate, along the fence to the infantry's range (schiessbahn.rs)
    ([-284.0, 735.0, -275.0, 897.0], Beton),
];

/// the hollow corners of the streets: the corner, which way the green lies from it (x, z), the radius
pub const ECKEN: [[f64; 5]; 67] = [
    [-275.0, 897.0, 1.0, -1.0, 2.5],
    [-224.0, 907.0, -1.0, 1.0, 9.0],
    [-216.0, 907.0, 1.0, 1.0, 9.0],
    [-216.0, 968.0, 1.0, -1.0, 9.0],
    [-216.0, 976.0, 1.0, 1.0, 9.0],
    [-216.0, 1052.0, 1.0, -1.0, 9.0],
    [-190.0, 862.0, -1.0, 1.0, 9.0],
    [-186.0, 907.0, -1.0, 1.0, 7.0],
    [-126.0, 907.0, 1.0, 1.0, 7.0],
    [-126.0, 942.0, 1.0, -1.0, 4.0],
    [-126.0, 950.0, 1.0, 1.0, 4.0],
    [-105.0, 875.0, -1.0, 1.0, 9.0],
    [-105.0, 897.0, -1.0, -1.0, 9.0],
    [-105.0, 907.0, -1.0, 1.0, 9.0],
    [-105.0, 942.0, -1.0, -1.0, 9.0],
    [-105.0, 950.0, -1.0, 1.0, 9.0],
    [-105.0, 968.0, -1.0, -1.0, 9.0],
    [-104.0, 976.0, -1.0, 1.0, 9.0],
    [-104.0, 1052.0, -1.0, -1.0, 9.0],
    [-96.0, 976.0, 1.0, 1.0, 9.0],
    [-96.0, 1052.0, 1.0, -1.0, 9.0],
    [-95.0, 875.0, 1.0, 1.0, 9.0],
    [-95.0, 897.0, 1.0, -1.0, 9.0],
    [-95.0, 907.0, 1.0, 1.0, 7.0],
    [-95.0, 968.0, 1.0, -1.0, 9.0],
    [-86.0, 907.0, -1.0, 1.0, 2.0],
    [-34.0, 914.0, 1.0, 1.0, 5.0],
    [-34.0, 968.0, -1.0, -1.0, 9.0],
    [30.0, 907.0, 1.0, 1.0, 7.0],
    [34.0, 968.0, 1.0, -1.0, 9.0],
    [60.0, 907.0, -1.0, 1.0, 9.0],
    [72.0, 907.0, 1.0, 1.0, 9.0],
    [95.0, 875.0, -1.0, 1.0, 9.0],
    [95.0, 897.0, -1.0, -1.0, 9.0],
    [95.0, 907.0, -1.0, 1.0, 9.0],
    [95.0, 968.0, -1.0, -1.0, 9.0],
    [96.0, 976.0, -1.0, 1.0, 9.0],
    [96.0, 1052.0, -1.0, -1.0, 9.0],
    [104.0, 976.0, 1.0, 1.0, 9.0],
    [104.0, 1052.0, 1.0, -1.0, 9.0],
    [105.0, 875.0, 1.0, 1.0, 9.0],
    [105.0, 897.0, 1.0, -1.0, 9.0],
    [105.0, 907.0, 1.0, 1.0, 9.0],
    [105.0, 968.0, 1.0, -1.0, 8.0],
    [120.0, 968.0, -1.0, -1.0, 7.0],
    [126.0, 907.0, -1.0, 1.0, 7.0],
    [186.0, 907.0, 1.0, 1.0, 7.0],
    [190.0, 862.0, 1.0, 1.0, 9.0],
    [200.0, 968.0, 1.0, -1.0, 7.0],
    [216.0, 907.0, -1.0, 1.0, 9.0],
    [216.0, 968.0, -1.0, -1.0, 9.0],
    [216.0, 976.0, -1.0, 1.0, 9.0],
    [216.0, 1052.0, -1.0, -1.0, 9.0],
    [224.0, 907.0, 1.0, 1.0, 9.0],
    [224.0, 968.0, 1.0, -1.0, 9.0],
    [224.0, 976.0, 1.0, 1.0, 9.0],
    [224.0, 1052.0, 1.0, -1.0, 9.0],
    [242.0, 907.0, -1.0, 1.0, 6.0],
    [242.0, 968.0, -1.0, -1.0, 9.0],
    [266.0, 907.0, 1.0, 1.0, 6.0],
    [266.0, 968.0, 1.0, -1.0, 9.0],
    [296.0, 907.0, -1.0, 1.0, 9.0],
    [296.0, 968.0, -1.0, -1.0, 9.0],
    [296.0, 976.0, -1.0, 1.0, 9.0],
    [296.0, 1008.0, -1.0, -1.0, 9.0],
    [296.0, 1024.0, -1.0, 1.0, 9.0],
    [296.0, 1052.0, -1.0, -1.0, 9.0],
];

/// a building: its model after `munster_`, its middle (x, z), its front (degrees: 180 to the north, 0 to the south, 90 to the east), the ground
/// under it in the model's frame ([x0, z0, x1, z1], its front +z, without steps and ramps); one drives into it (its floor lies on the ground)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Haus {
    pub art: &'static str,
    pub ort: [f64; 2],
    pub grad: f64,
    pub grund: [f64; 4],
    pub offen: bool,
}

const fn haus(art: &'static str, x: f64, z: f64, grad: f64, grund: [f64; 4], offen: bool) -> Haus {
    Haus { art, ort: [x, z], grad, grund, offen }
}

impl Haus {
    /// a rectangle of the model's frame on the map (it stands in quarter turns)
    pub fn auf_karte(&self, g: [f64; 4]) -> [f64; 4] {
        let [x, z] = self.ort;
        match (self.grad / 90.0 + 4.5) as i64 % 4 {
            0 => [x + g[0], z + g[1], x + g[2], z + g[3]],
            1 => [x + g[1], z - g[2], x + g[3], z - g[0]],
            2 => [x - g[2], z - g[3], x - g[0], z - g[1]],
            _ => [x - g[3], z + g[0], x - g[1], z + g[2]],
        }
    }

    /// the ground under it on the map [x0, z0, x1, z1]
    pub fn boden(&self) -> [f64; 4] {
        self.auf_karte(self.grund)
    }
}

/// the workshop's place in HAEUSER
pub const WERKSTATT: usize = 0;
pub const HAEUSER: [Haus; 17] = [
    haus("werkstatt", 0.0, 929.0, 180.0, [-28.0, -15.0, 28.0, 15.0], true),
    haus("unterstand_1", -156.0, 926.0, 180.0, [-24.0, -12.0, 24.0, 12.0], true),
    haus("unterstand_2", 156.0, 926.0, 180.0, [-24.0, -12.0, 24.0, 12.0], true),
    haus("garagen", -156.0, 959.0, 180.0, [-23.0, -5.0, 23.0, 5.0], true),
    haus("waschplatte", 254.0, 928.0, 180.0, [-12.0, -14.0, 12.0, 14.0], true),
    haus("lagerhaus", -64.0, 950.0, 180.0, [-18.0, -10.0, 18.0, 10.0], false),
    haus("heizhaus", 66.0, 947.0, 180.0, [-3.6, -6.0, 9.0, 6.0], false),
    haus("trafo", 40.0, 958.0, 0.0, [-1.8, -1.5, 1.8, 1.5], false),
    haus("stab", 0.0, 1039.05, 180.0, [-22.0, -5.75, 22.0, 6.85], false),
    haus("kaserne_1", -160.0, 998.0, 0.0, [-20.0, -6.0, 20.0, 6.0], false),
    haus("unterkunft_2", -160.0, 1036.0, 180.0, [-20.0, -6.0, 20.0, 6.0], false),
    haus("unterkunft_3", 160.0, 998.0, 0.0, [-20.0, -6.0, 22.6, 6.0], false),
    haus("kaserne_4", 160.0, 1036.0, 180.0, [-27.0, -6.0, 20.0, 6.0], false),
    haus("kantine", -54.1, 1075.45, 180.0, [-17.0, -7.5, 17.0, 8.45], false),
    haus("sanitaet", 58.25, 1078.5, 180.0, [-14.0, -5.5, 14.0, 5.5], false),
    haus("bunker", 276.0, 1016.0, 90.0, [-15.0, -1.1, 15.0, 0.6], false),
    haus("kasernentor", -272.0, 902.0, 90.0, [-10.2, -0.35, 6.0, 0.35], true),
];

/// the workshop's lanes: their middles (x), half the width in which a vehicle counts as in one; from where to where (z)
pub const SPUREN: [f64; 5] = [23.8, 15.4, 7.0, -1.4, -9.8];
const SPUR_HALB: f64 = 2.6;
const SPUR_Z: [f64; 2] = [916.5, 941.5];
/// the pit under one of them, covered with a grating one drives over: [x0, z0, x1, z1], its depth (the picture's ground alone)
pub const GRUBE: [f64; 4] = [6.5, 920.0, 7.5, 936.0];
pub const GRUBE_TIEF: f64 = 1.9;

/// a row of places where vehicles stand: the first one's middle (x, z), the way to the next (m), how many, which way they look (degrees, as a
/// model's front), how wide and how long one is
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reihe {
    pub ort: [f64; 2],
    pub schritt: f64,
    pub zahl: usize,
    pub grad: f64,
    pub breit: f64,
    pub lang: f64,
}

/// (all of them run from the west to the east) the lorries with their trailers beside street B, their fronts to it; the two sheds, two rows in
/// each, the front one to street A
pub const REIHEN: [Reihe; 5] = [
    Reihe { ort: [122.5, 959.0], schritt: 5.0, zahl: 16, grad: 0.0, breit: 5.0, lang: 18.0 },
    Reihe { ort: [-176.0, 920.3], schritt: 8.0, zahl: 6, grad: 180.0, breit: 6.6, lang: 11.0 },
    Reihe { ort: [-176.0, 931.7], schritt: 8.0, zahl: 6, grad: 0.0, breit: 6.6, lang: 11.0 },
    Reihe { ort: [136.0, 920.3], schritt: 8.0, zahl: 6, grad: 180.0, breit: 6.6, lang: 11.0 },
    Reihe { ort: [136.0, 931.7], schritt: 8.0, zahl: 6, grad: 0.0, breit: 6.6, lang: 11.0 },
];

/// the painted lines on the open ground [x0, z0, x1, z1]: between the lorries' places (the sheds have theirs on their floors)
pub fn striche() -> impl Iterator<Item = [f64; 4]> {
    let r = REIHEN[0];
    (0..=r.zahl).map(move |k| {
        let x = r.ort[0] + r.schritt * (k as f64 - 0.5);
        // (the outer ones lie on the slabs too)
        let x = x.max(r.ort[0] - 0.5 * r.schritt + 0.2).min(r.ort[0] + r.schritt * (r.zahl as f64 - 0.5) - 0.2);
        [x - 0.06, r.ort[1] - 0.5 * r.lang + 0.3, x + 0.06, r.ort[1] + 0.5 * r.lang - 1.0]
    })
}

/// the sports ground on the grass: from goal line to goal line, from side line to side line [x0, z0, x1, z1]
pub const SPORT: [f64; 4] = [-200.6, 1068.0, -137.4, 1102.0];

/// its lines, each a rectangle: round it, across the middle, before the goals
pub fn linien() -> impl Iterator<Item = [f64; 4]> {
    const B: f64 = 0.10;
    let [x0, z0, x1, z1] = SPORT;
    let (mx, mz) = (0.5 * (x0 + x1), 0.5 * (z0 + z1));
    [
        [x0, z0, x1, z0 + B], [x0, z1 - B, x1, z1], [x0, z0, x0 + B, z1], [x1 - B, z0, x1, z1], [mx - 0.5 * B, z0, mx + 0.5 * B, z1],
        [x0, mz - 7.0, x0 + 6.0, mz - 7.0 + B], [x0, mz + 7.0 - B, x0 + 6.0, mz + 7.0], [x0 + 6.0 - B, mz - 7.0, x0 + 6.0, mz + 7.0],
        [x1 - 6.0, mz - 7.0, x1, mz - 7.0 + B], [x1 - 6.0, mz + 7.0 - B, x1, mz + 7.0], [x1 - 6.0, mz - 7.0, x1 - 6.0 + B, mz + 7.0],
    ].into_iter()
}

/// the small things: their model after `munster_`, where, which way
pub const KLEIN: [(&str, f64, f64, f64); 147] = [
    ("lampe", -200.0, 895.4, 0.0), ("lampe", -160.0, 895.4, 0.0), ("lampe", -122.0, 895.4, 0.0), ("lampe", -76.0, 895.4, 0.0),
    ("lampe", -36.0, 895.4, 0.0), ("lampe", 4.0, 895.4, 0.0), ("lampe", 44.0, 895.4, 0.0), ("lampe", 84.0, 895.4, 0.0),
    ("lampe", 122.0, 895.4, 0.0), ("lampe", 160.0, 895.4, 0.0), ("lampe", 200.0, 895.4, 0.0), ("lampe", 250.0, 895.4, 0.0),
    ("lampe", 286.0, 895.4, 0.0), ("lampe", -196.0, 966.4, 0.0), ("lampe", -156.0, 966.4, 0.0), ("lampe", -76.0, 966.4, 0.0),
    ("lampe", -48.0, 966.4, 0.0), ("lampe", 48.0, 966.4, 0.0), ("lampe", 82.0, 966.4, 0.0), ("lampe", 236.0, 966.4, 0.0),
    ("lampe", 282.0, 966.4, 0.0), ("lampe", 130.0, 977.2, 180.0), ("lampe", 160.0, 977.2, 180.0), ("lampe", 190.0, 977.2, 180.0),
    ("lampe", -206.0, 1061.5, 180.0), ("lampe", -170.0, 1061.5, 180.0), ("lampe", -130.0, 1061.5, 180.0), ("lampe", -88.0, 1061.5, 180.0),
    ("lampe", -30.0, 1061.5, 180.0), ("lampe", 12.0, 1061.5, 180.0), ("lampe", 88.0, 1061.5, 180.0), ("lampe", 130.0, 1061.5, 180.0),
    ("lampe", 172.0, 1061.5, 180.0), ("lampe", 206.0, 1061.5, 180.0), ("lampe", 250.0, 1061.5, 180.0), ("lampe", 290.0, 1061.5, 180.0),
    ("lampe", -214.5, 937.0, -90.0), ("lampe", -214.5, 1000.0, -90.0), ("lampe", -214.5, 1034.0, -90.0), ("lampe", -106.6, 926.0, 90.0),
    ("lampe", -105.6, 1001.0, 90.0), ("lampe", -105.6, 1034.0, 90.0), ("lampe", 106.6, 932.0, -90.0), ("lampe", 105.6, 1001.0, -90.0),
    ("lampe", 105.6, 1034.0, -90.0), ("lampe", 225.6, 937.0, -90.0), ("lampe", 225.6, 1000.0, -90.0), ("lampe", 225.6, 1034.0, -90.0),
    ("lampe", 305.6, 937.0, -90.0), ("lampe", 305.6, 992.0, -90.0), ("lampe", 305.6, 1040.0, -90.0), ("k_wegelampe", -130.0, 1019.3, 0.0),
    ("k_wegelampe", -160.0, 1019.3, 0.0), ("k_wegelampe", -190.0, 1019.3, 0.0), ("k_wegelampe", -39.0, 1030.8, 0.0),
    ("k_wegelampe", -70.0, 1030.2, 0.0), ("k_bank", -182.0, 1014.7, 0.0), ("k_bank", -140.0, 1014.7, 0.0), ("k_bank", -176.0, 1019.5, 180.0),
    ("k_bank", -15.0, 1031.6, 180.0), ("k_radstand", -160.0, 1013.4, 0.0), ("k_radstand", -160.0, 1020.7, 180.0), ("k_muell", -128.0, 1046.5, 0.0),
    ("k_muell", -128.0, 981.6, 180.0), ("k_hecke", -43.2, 989.0, 90.0), ("k_hecke", -39.5, 984.9, 0.0), ("k_hecke", -43.2, 994.0, 90.0),
    ("k_hecke", -34.5, 984.9, 0.0), ("k_hecke", -43.2, 999.0, 90.0), ("k_hecke", -29.5, 984.9, 0.0), ("k_hecke", -24.5, 984.9, 0.0),
    ("k_hecke", -43.2, 1009.0, 90.0), ("k_hecke", -19.5, 984.9, 0.0), ("k_hecke", -43.2, 1014.0, 90.0), ("k_hecke", -14.5, 984.9, 0.0),
    ("k_hecke", -43.2, 1019.0, 90.0), ("k_hecke", -9.5, 984.9, 0.0), ("k_wegelampe", 130.0, 1019.3, 0.0), ("k_wegelampe", 160.0, 1019.3, 0.0),
    ("k_wegelampe", 190.0, 1019.3, 0.0), ("k_wegelampe", 39.0, 1030.8, 0.0), ("k_wegelampe", 70.0, 1030.2, 0.0), ("k_bank", 182.0, 1014.7, 0.0),
    ("k_bank", 140.0, 1014.7, 0.0), ("k_bank", 176.0, 1019.5, 180.0), ("k_bank", 15.0, 1031.6, 180.0), ("k_radstand", 160.0, 1013.4, 0.0),
    ("k_radstand", 160.0, 1020.7, 180.0), ("k_muell", 128.0, 1046.5, 0.0), ("k_muell", 128.0, 981.6, 180.0), ("k_hecke", 43.2, 989.0, 90.0),
    ("k_hecke", 39.5, 984.9, 0.0), ("k_hecke", 43.2, 994.0, 90.0), ("k_hecke", 34.5, 984.9, 0.0), ("k_hecke", 43.2, 999.0, 90.0),
    ("k_hecke", 29.5, 984.9, 0.0), ("k_hecke", 24.5, 984.9, 0.0), ("k_hecke", 43.2, 1009.0, 90.0), ("k_hecke", 19.5, 984.9, 0.0),
    ("k_hecke", 43.2, 1014.0, 90.0), ("k_hecke", 14.5, 984.9, 0.0), ("k_hecke", 43.2, 1019.0, 90.0), ("k_hecke", 9.5, 984.9, 0.0),
    ("k_wegelampe", -48.6, 1063.5, 0.0), ("k_wegelampe", 64.9, 1064.0, 0.0), ("k_wegelampe", 153.4, 1068.0, 0.0),
    ("k_radstand", -27.6, 1032.4, 180.0), ("k_radstand", -76.0, 1064.6, 180.0), ("k_radstand", 41.2, 1075.0, -90.0), ("k_muell", -46.0, 1085.0, 0.0),
    ("k_muell", -39.4, 942.2, 180.0), ("k_muell", 80.5, 1080.0, 90.0), ("k_mast", 8.5, 1031.4, 180.0), ("k_tafel", -8.6, 1031.4, 180.0),
    ("k_tafel", -146.4, 1014.7, 0.0), ("k_tafel", 146.4, 1019.4, 180.0), ("k_tafel", -238.0, 919.0, -90.0), ("k_wegweiser_1", 108.2, 893.8, 180.0),
    ("k_wegweiser_2", -107.2, 979.2, 180.0), ("k_wegweiser_3", 107.2, 979.2, 180.0), ("k_hydrant", -93.6, 935.0, 0.0),
    ("k_hydrant", 93.6, 935.0, 0.0), ("k_hydrant", -94.6, 1010.0, 0.0), ("k_hydrant", 94.6, 1010.0, 0.0), ("k_hydrant", -214.6, 1012.0, 0.0),
    ("k_hydrant", 226.2, 1012.0, 0.0), ("k_huette", 150.0, 1082.0, 180.0), ("k_tisch", 166.0, 1077.0, 0.0), ("k_tisch", 172.0, 1085.0, 90.0),
    ("k_bank", 137.0, 1074.0, 90.0), ("k_bank", -3.0, 888.5, 0.0), ("k_bank", -231.5, 946.0, -90.0), ("k_bank", -170.0, 1064.6, 0.0),
    ("k_ballkorb", -201.0, 1085.0, 90.0), ("k_ballkorb", -137.0, 1085.0, -90.0), ("k_huerden", -246.0, 928.0, 0.0),
    ("k_eskaladierwand", -246.0, 941.0, 0.0), ("k_balken", -246.0, 953.0, 0.0), ("k_kriechbahn", -246.0, 968.0, 0.0),
    ("k_klettergeruest", -246.0, 982.0, 0.0), ("k_reifenbahn", -246.0, 994.0, 0.0), ("k_huerden", -246.0, 1008.0, 0.0),
    ("k_eskaladierwand", -246.0, 1022.0, 0.0), ("k_huerden", -255.0, 928.0, 0.0), ("k_balken", -255.0, 941.0, 0.0),
    ("k_reifenbahn", -255.0, 953.0, 0.0), ("k_eskaladierwand", -255.0, 963.0, 0.0),
];

/// the trees of the barracks: the kind (munster.rs PFLANZEN), where, how large
pub const BAEUME: [(u8, f64, f64, f64); 169] = [
    (1, -207.0, 992.0, 1.00), (1, -207.0, 1007.0, 1.18), (1, -207.0, 1026.0, 0.91), (1, -207.0, 1042.0, 1.09), (1, -132.0, 988.0, 0.82),
    (1, -118.0, 991.0, 1.09), (1, -121.0, 1008.0, 1.09), (1, -118.0, 1028.0, 1.00), (1, -131.0, 1038.0, 1.00), (1, -115.0, 1042.0, 1.09),
    (1, -193.0, 986.0, 1.09), (1, -192.0, 1036.0, 1.18), (1, 207.0, 990.0, 1.00), (1, 206.0, 1008.0, 1.09), (1, 208.0, 1027.0, 1.00),
    (1, 206.0, 1043.0, 1.00), (1, 133.0, 987.0, 0.91), (1, 119.0, 992.0, 1.18), (1, 122.0, 1007.0, 1.18), (1, 117.0, 1029.0, 0.91),
    (1, 132.0, 1037.0, 1.09), (1, 116.0, 1041.0, 1.18), (1, 194.0, 985.0, 1.18), (1, 196.0, 1008.0, 1.09), (1, -88.0, 985.0, 1.09),
    (1, -73.0, 983.0, 0.82), (1, -58.0, 985.0, 1.00), (1, -86.0, 1001.0, 1.00), (1, -66.0, 1003.0, 1.18), (1, -54.0, 996.0, 1.18),
    (1, -84.0, 1018.0, 0.91), (1, -61.0, 1015.0, 0.82), (1, -86.0, 1041.0, 1.00), (1, -70.0, 1038.0, 1.09), (1, -52.0, 1043.0, 1.00),
    (1, -33.0, 1045.0, 0.82), (1, 87.0, 986.0, 1.00), (1, 74.0, 982.0, 0.91), (1, 59.0, 985.0, 1.09), (1, 85.0, 1002.0, 0.91),
    (1, 67.0, 1000.0, 0.82), (1, 55.0, 997.0, 0.82), (1, 83.0, 1017.0, 0.82), (1, 62.0, 1016.0, 0.91), (1, 87.0, 1040.0, 1.09),
    (1, 69.0, 1039.0, 1.00), (1, 53.0, 1042.0, 1.09), (1, 34.0, 1044.0, 0.91), (1, -206.0, 918.0, 0.91), (1, -200.0, 932.0, 1.00),
    (1, -208.0, 946.0, 1.00), (1, -195.0, 958.0, 0.91), (1, -117.0, 921.0, 0.82), (1, -116.0, 931.0, 0.91), (1, 48.0, 919.0, 0.82),
    (1, 42.0, 932.0, 0.91), (1, 51.0, 938.0, 1.00), (1, 50.0, 961.0, 1.09), (1, 84.0, 920.0, 1.18), (1, 86.0, 936.0, 1.09), (1, 84.0, 955.0, 1.09),
    (1, 114.0, 923.0, 0.82), (1, 112.0, 942.0, 0.82), (1, 208.0, 925.0, 1.09), (1, 207.0, 945.0, 1.18), (1, 233.0, 924.0, 1.00),
    (1, 232.0, 945.0, 1.09), (1, 281.0, 920.0, 1.18), (1, 287.0, 936.0, 1.00), (1, 276.0, 950.0, 1.09), (1, 234.0, 986.0, 1.18),
    (1, 251.0, 985.0, 1.09), (1, 268.0, 986.0, 1.00), (1, 286.0, 988.0, 1.00), (1, 232.0, 1041.0, 0.82), (1, 247.0, 1043.0, 1.00),
    (1, 263.0, 1042.0, 0.82), (1, 285.0, 1044.0, 1.18), (1, -200.0, 885.0, 0.91), (1, -207.0, 876.0, 0.82), (1, 200.0, 885.0, 0.82),
    (1, 209.0, 875.0, 0.91), (1, -84.0, 886.0, 1.09), (1, -12.0, 885.0, 1.09), (1, 11.0, 884.0, 1.18), (1, 86.0, 886.0, 0.91),
    (0, -256.0, 1100.0, 0.91), (0, -237.0, 1104.0, 1.18), (0, -251.0, 1084.0, 0.82), (0, -232.0, 1071.0, 1.09), (0, -266.0, 930.0, 1.18),
    (0, -265.0, 958.0, 0.82), (0, -266.0, 990.0, 1.09), (0, -265.0, 1021.0, 1.18), (0, -262.0, 1047.0, 1.09), (0, -232.0, 1012.0, 0.82),
    (0, -231.0, 931.0, 0.91), (0, -230.0, 976.0, 1.00), (0, -250.0, 1054.0, 1.18), (0, -124.0, 1100.0, 0.82), (0, -96.0, 1098.0, 1.18),
    (0, -60.0, 1099.0, 0.82), (0, -20.0, 1093.0, 1.00), (0, 20.0, 1101.0, 1.18), (0, 60.0, 1103.0, 0.91), (0, 94.0, 1097.0, 1.00),
    (0, 132.0, 1102.0, 1.00), (0, 176.0, 1101.0, 1.09), (0, 212.0, 1082.0, 0.91), (0, 224.0, 1099.0, 0.82), (1, -119.0, 1070.0, 1.18),
    (1, -111.0, 1086.0, 1.09), (1, -84.0, 1082.0, 1.09), (1, -80.0, 1103.0, 0.91), (1, -40.0, 1104.0, 1.09), (1, -14.0, 1074.0, 1.18),
    (1, 5.0, 1081.0, 1.00), (1, 28.0, 1075.0, 1.00), (1, 39.0, 1094.0, 0.82), (1, 90.0, 1078.0, 1.09), (1, 105.0, 1072.0, 0.82),
    (1, 120.0, 1091.0, 1.00), (1, 190.0, 1074.0, 1.18), (1, 197.0, 1093.0, 1.09), (1, 226.0, 1071.0, 1.18), (1, -240.0, 880.0, 0.82),
    (1, -256.0, 871.0, 1.09), (1, 240.0, 881.0, 1.18), (1, 262.0, 875.0, 1.09), (1, 285.0, 885.0, 1.09), (1, 305.0, 877.0, 0.82),
    (0, 313.0, 916.0, 1.09), (0, 314.0, 941.0, 0.91), (0, 312.0, 966.0, 0.91), (0, 314.0, 991.0, 0.82), (0, 312.0, 1016.0, 0.82),
    (0, 314.0, 1043.0, 1.18), (0, 243.0, 1070.0, 1.09), (0, 256.0, 1067.0, 1.09), (0, 269.0, 1073.0, 1.09), (0, 283.0, 1068.0, 1.18),
    (0, 297.0, 1072.0, 0.82), (0, 311.0, 1067.0, 0.91), (0, 248.0, 1084.0, 0.82), (0, 262.0, 1088.0, 0.91), (0, 277.0, 1085.0, 1.09),
    (0, 291.0, 1089.0, 1.18), (0, 305.0, 1083.0, 0.82), (0, 243.0, 1100.0, 0.82), (0, 258.0, 1103.0, 1.00), (0, 272.0, 1099.0, 1.09),
    (0, 287.0, 1104.0, 0.82), (0, 301.0, 1099.0, 0.91), (0, 314.0, 1102.0, 0.91), (2, -25.0, 1037.0, 0.82), (2, 26.0, 1037.0, 1.09),
    (2, -37.0, 1066.0, 0.91), (2, 76.0, 1066.0, 1.00), (2, -183.0, 1000.0, 0.91), (2, 188.0, 1003.0, 1.18), (2, -137.0, 1000.0, 1.18),
    (2, -262.0, 885.0, 0.91), (2, 236.0, 1064.0, 1.00), (2, 250.0, 995.0, 1.09), (2, 249.0, 1036.0, 1.18), (2, -263.0, 913.0, 0.82),
    (2, 37.0, 952.0, 0.91), (2, -44.0, 950.0, 0.82), (2, 54.0, 957.0, 1.00),
];

/// where one gets through the fence on foot and in a light vehicle: the sandy way from the yard to the infantry's range (z)
pub const PFORTE: f64 = 739.0;
/// the western gate's outer posts (z): the fence ends there
const TOR: [f64; 2] = [891.8, 912.2];
/// the fence round the barracks, from corner to corner (closed); open where a street goes through
pub const ZAUN: [[f64; 2]; 5] = [[-272.0, 688.0], [322.0, 688.0], [322.0, 1112.0], [-272.0, 1112.0], [-272.0, 688.0]];

/// the earth over the magazine: the top [x0, z0, x1, z1], its height, how far its sides run out (to the east the front wall holds it)
pub const WALL: [f64; 4] = [252.0, 1010.0, 275.0, 1022.0];
pub const WALL_H: f64 = 5.0;
const WALL_AUS: f64 = 9.0;

fn in_kasten(k: &[f64; 4], x: f64, z: f64, rand: f64) -> bool {
    x > k[0] - rand && x < k[2] + rand && z > k[1] - rand && z < k[3] + rand
}

/// in the rounded corner between two streets
fn in_ecke(e: &[f64; 5], x: f64, z: f64) -> bool {
    let (u, v, r) = ((x - e[0]) * e[2], (z - e[1]) * e[3], e[4]);
    u >= 0.0 && v >= 0.0 && u < r && v < r && (r - u) * (r - u) + (r - v) * (r - v) > r * r
}

/// what lies there (None: the green, a building)
pub fn belag(x: f64, z: f64) -> Option<Belag> {
    if !(z < BEREICH[3] && x > -285.0 && x < BEREICH[2] && (z > 860.0 || x < -272.0 && z > 734.0)) {
        return None;
    }
    FLAECHEN.iter().find(|f| in_kasten(&f.0, x, z, 0.0)).map(|f| f.1).or_else(|| ECKEN.iter().find(|e| in_ecke(e, x, z)).and_then(|e| {
        // (a corner is of what the street from the west to the east beside it is)
        FLAECHEN.iter().find(|f| in_kasten(&f.0, e[0] + 0.5 * e[2], e[1] - 0.5 * e[3], 0.0)).map(|f| f.1)
    }))
}

/// slabs lie there or a building stands there: nothing grows, nobody digs, the picture's ground lies a little lower
pub fn platte(x: f64, z: f64) -> bool {
    // (the gate has no floor: grass under its fence, and the fence goes up to it)
    belag(x, z).is_some() || HAEUSER.iter().any(|h| h.art != "kasernentor" && in_kasten(&h.boden(), x, z, 0.0))
}

/// so much deeper than elsewhere under slabs lies the picture's ground (the pit of the workshop)
pub fn grube(x: f64, z: f64) -> f64 {
    if in_kasten(&GRUBE, x, z, 0.8) { GRUBE_TIEF } else { 0.0 }
}

/// the earth over the magazine: how high
pub fn wall(x: f64, z: f64) -> f64 {
    if x >= WALL[2] + 0.5 || !in_kasten(&WALL, x, z, WALL_AUS + 1.0) || !HAEUSER.iter().any(|h| h.art == "bunker") {
        return 0.0;
    }
    let (a, b) = ((WALL[0] - x).max(0.0), (WALL[1] - z).max(z - WALL[3]).max(0.0));
    WALL_H * stufe(WALL_AUS, 0.0, sqrt(a * a + b * b))
}

/// in the back of the barracks (nobody lands or waits there of himself)
pub fn drin(x: f64, z: f64) -> bool {
    in_kasten(&BEREICH, x, z, 0.0)
}

/// the crews' ways: in the back of the barracks only the streets of concrete (Some(false): no way), elsewhere the map's own rules
pub fn weg(x: f64, z: f64) -> Option<bool> {
    if !in_kasten(&BEREICH, x, z, 24.0) || z < HOF[3] {
        return None;
    }
    // (2 m from their edges; the streets from the north to the south as far as B)
    let a = FLAECHEN[1].0;
    Some((z < 873.0 && x.abs() < 188.0) || in_kasten(&a, x, z, -2.0) || ((x.abs() - 100.0).abs() < 3.0 && z < 966.0))
}

/// too small to keep anyone away from it (munster.rs asks for its things' distances)
pub fn klein(art: &str) -> bool {
    KLEIN.iter().any(|k| k.0 == art)
}

/// the workshop's lane a place lies in
pub fn werkstatt(x: f64, z: f64) -> Option<usize> {
    if z < SPUR_Z[0] || z > SPUR_Z[1] {
        return None;
    }
    SPUREN.iter().position(|s| (x - s).abs() < SPUR_HALB)
}

/// everything that stands there: the model, where, which way
pub fn bauten() -> impl Iterator<Item = (&'static str, f64, f64, f64)> {
    HAEUSER.iter().map(|h| (h.art, h.ort[0], h.ort[1], h.grad)).chain(KLEIN.iter().copied())
}

/// the fence piece by piece: the middle of each (of `lang` metres; they move together by millimetres so that the corners close), its yaw
pub fn zaun(lang: f64) -> Vec<([f64; 2], f64)> {
    let mut out = Vec::new();
    let [nw, no, so, sw, _] = ZAUN;
    for w in [[nw, no], [no, so], [so, sw], [sw, [sw[0], TOR[1]]], [[nw[0], TOR[0]], nw]] {
        let (dx, dz) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
        let l = dx.abs() + dz.abs();
        // (its arm with the barbed wire to the outside)
        let gier = core::f64::consts::FRAC_PI_2 * if dx > 0.0 { 2.0 } else if dx < 0.0 { 0.0 } else if dz > 0.0 { 1.0 } else { 3.0 };
        let n = (l / lang + 0.99) as usize;
        for k in 0..n {
            let t = (k as f64 + 0.5) / n as f64;
            let p = [w[0][0] + dx * t, w[0][1] + dz * t];
            if !(p[0] < BEREICH[0] + 1.0 && (p[1] - PFORTE).abs() < 0.5 * lang + 2.0) {
                out.push((p, gier));
            }
        }
    }
    out
}

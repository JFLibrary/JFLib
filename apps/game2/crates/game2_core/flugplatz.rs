// flugplatz -- (Munster) the airfield at the western edge of the training area, the air a jet may use and the land under it
//
//   the numbers   the runway 18/36 (1 800 x 45 m, due north), its taxiway, the apron with two hangars, where the jet stands; the heavy apron
//                 north of it for the largest plane, with its own way to the runway and a place to turn at each of its ends
//   eben, beton   what the map's ground has to know (munster.rs asks): where it is level, where concrete lies, what stays free of trees
//   Luftraum      how far and how high one may fly; the jet turns back by itself at its edge (jet.rs)
//   land, flur    the land beyond the map: smooth hills, fields, woods, a lake, villages as a mosaic of parcels (a picture draws the same:
//                 src/bild_weite.rs); hindernis: what one would fly into there
//
// x to the east, z to the south, the middle of the training area at (0, 0), as in munster.rs.  Everything is worked out from the numbers here and
// the noise of munster.rs: the same on every machine.

use physics::math::{clamp, sqrt};
use physics::Vec3;

use crate::munster::{rausch, stufe, wurf, HALB, LAGER_Y};

/// the runway: its middle line (x), half its width, its ends (z: the one in the north, the one in the south), its height
pub const BAHN_X: f64 = -1120.0;
pub const BAHN_B: f64 = 22.5;
pub const BAHN_Z: [f64; 2] = [-1000.0, 800.0];
pub const PLATZ_Y: f64 = LAGER_Y;
/// where wheels should touch: so far behind the threshold
pub const AUFSETZEN: f64 = 260.0;
/// the angle of the glide path (radians)
pub const GLEITWEG: f64 = 3.0 * core::f64::consts::PI / 180.0;
/// the taxiway beside it: its middle line, half its width; the ways across from it to the runway (z), half their width
pub const ROLLWEG_X: f64 = -1030.0;
pub const ROLLWEG_B: f64 = 9.0;
pub const QUERWEGE: [f64; 3] = [-988.0, -100.0, 788.0];
pub const QUERWEG_B: f64 = 10.0;
/// the apron [x0, z0, x1, z1]; where the jet stands on it (x, z, yaw: to the west), the hangars behind (x, z)
pub const VORFELD: [f64; 4] = [-1021.0, 330.0, -946.0, 570.0];
pub const STAND: [f64; 3] = [-981.0, 420.0, core::f64::consts::FRAC_PI_2];
/// (the model list) the flight line for more jets, north of the apron: concrete [x0, z0, x1, z1]; they stand in a row from its southern end on,
/// as far apart as their wings need, their noses to the taxiway
pub const LINIE: [f64; 4] = [-1021.0, -350.0, -946.0, 50.0];
pub const LINIE_X: f64 = -981.0;
/// between two wing tips
pub const LINIE_LUECKE: f64 = 7.0;
pub const HANGARS: [[f64; 2]; 2] = [[-932.0, 420.0], [-932.0, 500.0]];
/// the level place with all of it: its middle, its half sides
pub const PLATZ: [f64; 4] = [-1048.0, -100.0, 124.0, 916.0];

/// the heavy apron: the C-5 stands on it (x, z, yaw: to the north), 45 m and more before and behind it to load; its own way to the runway (from the
/// taxiway on along z = `SCHWER_QUER`, half its width `SCHWER_QUER_B`); where one turns beyond the runway's western edge at both its ends
pub const SCHWER: [f64; 4] = [-1021.0, 60.0, -900.0, 330.0];
pub const SCHWER_STAND: [f64; 3] = [-960.0, 190.0, 0.0];
pub const SCHWER_QUER: f64 = 100.0;
pub const SCHWER_QUER_B: f64 = 13.0;
pub const WENDEN: [[f64; 4]; 2] = [[-1170.5, -1000.0, BAHN_X - BAHN_B, -910.0], [-1170.5, 710.0, BAHN_X - BAHN_B, 800.0]];
/// where the pallets and boxes wait [x0, z0, x1, z1]
pub const PARK: [f64; 4] = [-936.0, 240.0, -906.0, 318.0];
/// the forklift beside it (x, z, yaw: its forks towards the pallets)
pub const STAPLER_STAND: [f64; 3] = [-945.0, 285.0, -core::f64::consts::FRAC_PI_2];
/// a lorry with the supply trailer behind it, both looking north, beside the way into the largest plane's tail
pub const VERSORGUNG_STAND: [f64; 3] = [-985.0, 268.0, 0.0];
/// its level place: its middle, its half sides
pub const SCHWER_PLATZ: [f64; 4] = [-960.0, 190.0, 70.0, 140.0];

/// a concrete place: every rectangle [x0, z0, x1, z1] of it
pub fn flaechen() -> [[f64; 4]; 11] {
    let quer = |z: f64| [BAHN_X + BAHN_B, z - QUERWEG_B, ROLLWEG_X - ROLLWEG_B, z + QUERWEG_B];
    [
        [BAHN_X - BAHN_B, BAHN_Z[0], BAHN_X + BAHN_B, BAHN_Z[1]],
        [ROLLWEG_X - ROLLWEG_B, BAHN_Z[0], ROLLWEG_X + ROLLWEG_B, BAHN_Z[1]],
        VORFELD,
        quer(QUERWEGE[0]),
        quer(QUERWEGE[1]),
        quer(QUERWEGE[2]),
        SCHWER,
        [BAHN_X + BAHN_B, SCHWER_QUER - SCHWER_QUER_B, ROLLWEG_X - ROLLWEG_B, SCHWER_QUER + SCHWER_QUER_B],
        WENDEN[0],
        WENDEN[1],
        LINIE,
    ]
}

/// (the region, landstrich) its second airfield is this one again, so much farther east with everything round it
pub const OST: f64 = landstrich::OST as f64;

/// how far east the middle of the airfield lies whose map a place belongs to (nothing else ever comes that far)
pub fn platz(x: f64) -> f64 {
    if x > 0.5 * OST { OST } else { 0.0 }
}

/// a region that is flown over: made once, kept as long as the program runs
#[derive(Clone, Copy)]
pub struct Land(pub &'static landstrich::Landstrich);

impl PartialEq for Land {
    fn eq(&self, o: &Land) -> bool {
        core::ptr::eq(self.0, o.0)
    }
}

impl core::fmt::Debug for Land {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Land({})", self.0.seed)
    }
}

pub fn beton(x: f64, z: f64) -> bool {
    let x = x - platz(x);
    // (far from it first: the whole map asks)
    x < SCHWER[2] && x > WENDEN[0][0] && flaechen().iter().any(|f| x > f[0] && x < f[2] && z > f[1] && z < f[3])
}

/// inside one of the hangars
pub fn halle(x: f64, z: f64) -> bool {
    let x = x - platz(x);
    HANGARS.iter().any(|h| (x - h[0]).abs() < 14.0 && (z - h[1]).abs() < 18.0)
}

/// how far beyond an end of the runway a place is (m), how far beside its line
fn achse(x: f64, z: f64) -> (f64, f64) {
    let x = x - platz(x);
    ((BAHN_Z[0] - z).max(z - BAHN_Z[1]), (x - BAHN_X).abs())
}

/// the ground in line with the runway stays under the way in and out: `h` there, cut down to a gentle slope
pub fn einflug(x: f64, z: f64, h: f64) -> f64 {
    let (vor, quer) = achse(x, z);
    if !(0.0..1200.0).contains(&vor) {
        return h;
    }
    let k = stufe(150.0 + 0.10 * vor, 70.0 + 0.06 * vor, quer);
    h.min(PLATZ_Y + 0.018 * vor) * k + h * (1.0 - k)
}

/// no tree stands there: beside the runway, in line with it, round the apron
pub fn frei(x: f64, z: f64) -> bool {
    let x = x - platz(x);
    let (vor, quer) = achse(x, z);
    if vor > 0.0 {
        // (where the largest wings turn at the runway's end)
        return vor < 620.0 && quer < if vor < 44.0 { 118.0 } else { 58.0 + 0.05 * vor };
    }
    if x > SCHWER[0] && x < SCHWER[2] + 32.0 && z > SCHWER[1] - 40.0 && z < SCHWER[3] + 20.0 {
        return true;
    }
    // (where the largest wings turn)
    let weg = if vor > -140.0 { 118.0 } else { 62.0 };
    x > BAHN_X - weg && x < PLATZ[0] + PLATZ[2] + 12.0
}

// ---- the air

/// where one may fly: round the middle of the training area so far (m) and no higher (m over the sea); at `umkehr` the jet begins to turn back
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Luftraum {
    pub weit: f64,
    pub umkehr: f64,
    pub decke: f64,
    /// over a region its bounds are the edge, not a circle
    pub land: Option<Land>,
}

/// so far before a region's edge a jet begins to turn back, so far it may come at most (m inside).  In the west and the east that is 4 km behind the
/// barracks' fence: green land with nothing in it, room to turn
const LANDRAND: [f64; 2] = [2600.0, 300.0];

impl Luftraum {
    pub fn ueber(land: Option<Land>) -> Luftraum {
        Luftraum { land, ..LUFTRAUM }
    }

    /// how urgently one has to turn back (0: not at all .. 1: at once), and where to (along the ground, not a unit)
    pub fn rand(&self, p: Vec3) -> (f64, Vec3) {
        if self.land.is_none() {
            let d = Vec3::new(p.x, 0.0, p.z);
            let weit = d.length();
            return (if weit > self.umkehr { stufe(self.umkehr, self.weit, weit).max(1e-6) } else { 0.0 }, Vec3::new(-d.x, 0.0, -d.z));
        }
        let (x0, x1, z0, z1) = (landstrich::X0 as f64, landstrich::X1 as f64, landstrich::Z0 as f64, landstrich::Z1 as f64);
        let innen = (p.x - x0).min(x1 - p.x).min(p.z - z0).min(z1 - p.z);
        let k = if innen < LANDRAND[0] { stufe(LANDRAND[0], LANDRAND[1], innen).max(1e-6) } else { 0.0 };
        // (to the nearest place well inside)
        let ziel = |v: f64, a: f64, b: f64| v.clamp(a + 9000.0, b - 9000.0) - v;
        (k, Vec3::new(ziel(p.x, x0, x1), 0.0, ziel(p.z, z0, z1)))
    }
}

pub const LUFTRAUM: Luftraum = Luftraum { weit: 13_500.0, umkehr: 10_500.0, decke: 6_500.0, land: None };

// ---- the land beyond the map

/// what a parcel is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flur {
    /// pines, broad-leaved trees: their crowns stand KRONEN over the ground
    Kiefern,
    Laubwald,
    Stoppel,
    Acker,
    Saat,
    Mais,
    Wiese,
    Heide,
    See,
    Dorf,
}

impl Flur {
    pub const ALLE: [Flur; 10] = [Flur::Kiefern, Flur::Laubwald, Flur::Stoppel, Flur::Acker, Flur::Saat, Flur::Mais, Flur::Wiese, Flur::Heide, Flur::See, Flur::Dorf];

    pub fn wald(self) -> bool {
        matches!(self, Flur::Kiefern | Flur::Laubwald)
    }
}

pub const KRONEN: f64 = 14.0;
/// the parcels begin so far from the middle (as a square; nearer the map's own ground and its trees); up to WALDRAND all of it is wood
pub const FLUR_AB: f64 = 1690.0;
pub const WALDRAND: f64 = 2150.0;
/// the parcels' raster (m): longer than wide, as fields are, and turned a little against north
pub const FLUR_L: f64 = 430.0;
pub const FLUR_B: f64 = 250.0;
const DREH: [f64; 2] = [0.9510565162951535, 0.3090169943749474];

/// the lakes: [x, z, radius], their height; the villages: [x, z, radius]
pub const SEEN: [[f64; 3]; 3] = [[5200.0, 3600.0, 620.0], [-6100.0, 4700.0, 820.0], [2600.0, -7400.0, 540.0]];
pub const DOERFER: [[f64; 3]; 9] = [
    [3300.0, 900.0, 330.0],
    [-3900.0, -1500.0, 360.0],
    [600.0, 4100.0, 420.0],
    [-1800.0, -5200.0, 340.0],
    [7300.0, -2900.0, 460.0],
    [-8200.0, 300.0, 430.0],
    [-3300.0, 8300.0, 400.0],
    [6400.0, 8100.0, 380.0],
    [1900.0, -10200.0, 420.0],
];

fn see_y(s: &[f64; 3]) -> f64 {
    huegel(s[0], s[1]) - 3.0
}

fn huegel(x: f64, z: f64) -> f64 {
    15.0 + 46.0 * (rausch(x, z, 3400.0, 71) - 0.5) + 14.0 * (rausch(x, z, 1150.0, 72) - 0.5)
}

/// the ground far out: long gentle waves, level at the lakes and the villages
pub fn land(x: f64, z: f64) -> f64 {
    let mut h = huegel(x, z);
    for s in &SEEN {
        let d = sqrt((x - s[0]) * (x - s[0]) + (z - s[1]) * (z - s[1]));
        let k = stufe(s[2] + 700.0, s[2] + 180.0, d);
        if k > 0.0 {
            h += (see_y(s) + 1.2 * stufe(s[2] + 40.0, s[2] + 260.0, d) - h) * k;
        }
    }
    h
}

/// the ground beyond the map's edge: where the map's own (`nah`) turns into the land far out
pub fn uebergang(x: f64, z: f64, nah: f64) -> f64 {
    let r = x.abs().max(z.abs());
    if r <= 1500.0 {
        return nah;
    }
    let k = stufe(1500.0, 2600.0, r);
    nah + (land(x, z) - nah) * k
}

/// so much deeper the picture's own ground lies where the parcels cover it
pub fn versenkt(x: f64, z: f64) -> f64 {
    // (far out its squares are large: deeper, or their corners come through)
    let r = x.abs().max(z.abs());
    9.0 * stufe(1740.0, 1900.0, r) + 30.0 * stufe(6000.0, 14_000.0, r)
}

/// a place in the parcels' turned raster and back
fn zum_raster(x: f64, z: f64) -> [f64; 2] {
    [x * DREH[0] + z * DREH[1], z * DREH[0] - x * DREH[1]]
}

fn vom_raster(u: f64, v: f64) -> [f64; 2] {
    [u * DREH[0] - v * DREH[1], u * DREH[1] + v * DREH[0]]
}

/// the middle of a parcel
pub fn stelle(i: i64, k: i64) -> [f64; 2] {
    let (a, b) = (wurf(i, k, 81), wurf(i, k, 82));
    // (the rows stand against each other, as bricks do)
    let schub = if k & 1 == 0 { 0.0 } else { 0.5 };
    vom_raster((i as f64 + schub + 0.24 + 0.52 * a) * FLUR_L, (k as f64 + 0.26 + 0.48 * b) * FLUR_B)
}

/// the raster's square a place lies in
pub fn feld(x: f64, z: f64) -> (i64, i64) {
    let [u, v] = zum_raster(x, z);
    let ganz = |v: f64| { let i = v as i64; if (i as f64) > v { i - 1 } else { i } };
    (ganz(u / FLUR_L), ganz(v / FLUR_B))
}

/// what a parcel is, by its number
pub fn art(i: i64, k: i64) -> Flur {
    let [x, z] = stelle(i, k);
    let nah = |q: &[f64; 3], mehr: f64| (x - q[0]) * (x - q[0]) + (z - q[1]) * (z - q[1]) < (q[2] + mehr) * (q[2] + mehr);
    if x.abs().max(z.abs()) < WALDRAND + 160.0 {
        return Flur::Kiefern;
    }
    if SEEN.iter().any(|s| nah(s, 0.0)) {
        return Flur::See;
    }
    if DOERFER.iter().any(|d| nah(d, 0.0)) {
        return Flur::Dorf;
    }
    let w = wurf(i, k, 83);
    // (round a lake and a village no dark wood)
    if SEEN.iter().any(|s| nah(s, 330.0)) {
        return if w < 0.45 { Flur::Laubwald } else { Flur::Wiese };
    }
    let offen = DOERFER.iter().any(|d| nah(d, 420.0));
    let wald = 0.72 * rausch(x, z, 2300.0, 84) + 0.28 * rausch(x, z, 800.0, 85);
    if !offen && wald + 0.10 * (w - 0.5) > 0.52 {
        return if rausch(x, z, 1500.0, 86) + 0.2 * (wurf(i, k, 87) - 0.5) > 0.62 { Flur::Laubwald } else { Flur::Kiefern };
    }
    if !offen && rausch(x, z, 1700.0, 88) > 0.74 {
        return Flur::Heide;
    }
    match w {
        w if w < 0.27 => Flur::Stoppel,
        w if w < 0.42 => Flur::Acker,
        w if w < 0.58 => Flur::Saat,
        w if w < 0.74 => Flur::Mais,
        _ => Flur::Wiese,
    }
}

/// the parcel a place lies in: the nearest middle (in the raster's own measure, as the picture cuts them)
pub fn flur(x: f64, z: f64) -> (i64, i64) {
    let (i, k) = feld(x, z);
    let mut best = (f64::INFINITY, (i, k));
    for dk in -2..=2 {
        for di in -2..=2 {
            let s = stelle(i + di, k + dk);
            let d = (s[0] - x) * (s[0] - x) + (s[1] - z) * (s[1] - z);
            if d < best.0 {
                best = (d, (i + di, k + dk));
            }
        }
    }
    best.1
}

/// beyond the map: the height one would touch something at (the crowns of a wood, the roofs of a village, the ground)
pub fn hindernis(land: Option<Land>, x: f64, z: f64, boden: f64) -> f64 {
    let u = x - platz(x);
    let r = u.abs().max(z.abs());
    if r < FLUR_AB {
        return boden + if frei(x, z) { 0.0 } else { KRONEN };
    }
    if let Some(l) = land {
        return if r < WALDRAND { boden + if crate::fluss::ufer(u, z, 60.0).is_some_and(|q| q.d < crate::fluss::AUE) { 0.0 } else { KRONEN } } else { l.0.hindernis(x as f32, z as f32) as f64 };
    }
    // (over the river's meadow neither crowns nor maize)
    if crate::fluss::draussen(x, z).is_some_and(|u| u.d + 0.5 * u.breite < crate::fluss::AUE) {
        return boden;
    }
    let (i, k) = flur(x, z);
    boden + match art(i, k) {
        a if a.wald() => KRONEN,
        Flur::Dorf => 9.0,
        Flur::Mais => 2.0,
        _ => 0.0,
    }
}

/// beyond the map's walls: nothing there is a body one could stand on
pub fn draussen(x: f64, z: f64) -> bool {
    (x - platz(x)).abs().max(z.abs()) > HALB - 5.0
}

// ---- the way in

/// the runway seen by somebody who wants to land: its threshold, the way he has to fly (a unit vector along the ground), its number
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anflug {
    pub schwelle: Vec3,
    pub hin: Vec3,
    pub nummer: &'static str,
    /// how long the runway is, half its width; so far behind its threshold wheels should touch
    pub lang: f64,
    pub halb: f64,
    pub auf: f64,
}

/// a runway's number: the way one looks along it, in tens of degrees from north round by the east
fn nummer(hin: Vec3) -> &'static str {
    const N: [&str; 36] = [
        "01", "02", "03", "04", "05", "06", "07", "08", "09", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29", "30", "31", "32", "33", "34", "35", "36",
    ];
    let grad = physics::math::atan2(hin.x, -hin.z) * 180.0 / core::f64::consts::PI;
    N[(((grad + 360.0) / 10.0 + 0.5) as usize + 35) % 36]
}

/// over a region: the runway that lies ahead, of one of the two airfields or of a lesser base
pub fn anflug_im(land: Option<Land>, ort: Vec3, kurs: Vec3) -> Anflug {
    let gross = anflug(ort, kurs);
    let Some(l) = land else { return gross };
    // (near and ahead: what lies behind is as if it were more than twice as far)
    let wert = |m: Vec3| { let d = Vec3::new(m.x - ort.x, 0.0, m.z - ort.z); d.length() * (1.0 - 0.45 * d.normalize_or_zero().dot(kurs)) };
    let mut best = (wert(gross.schwelle + gross.hin * (0.5 * gross.lang)), gross);
    for b in l.0.landebahnen() {
        let e = b.enden.map(|q| Vec3::new(q.0 as f64, b.y as f64, q.1 as f64));
        let w = wert((e[0] + e[1]) * 0.5);
        if w >= best.0 {
            continue;
        }
        let von = |a: Vec3, z: Vec3| { let d = z - a; let lang = d.length(); let hin = d.normalize_or_zero(); Anflug { schwelle: a, hin, nummer: nummer(hin), lang, halb: b.halb as f64, auf: 130.0 } };
        let (a, z) = (von(e[0], e[1]), von(e[1], e[0]));
        let steht = |a: &Anflug| (a.schwelle - ort).dot(a.hin) + 1500.0 * kurs.dot(a.hin);
        best = (w, if steht(&a) >= steht(&z) { a } else { z });
    }
    best.1
}

/// the end of the runway that is nearer to the line he comes in on
pub fn anflug(ort: Vec3, kurs: Vec3) -> Anflug {
    // (over a region the airfield that lies ahead: some 30 km of way make up for looking the other way)
    let ost = {
        let nach = |x: f64| { let d = Vec3::new(x - ort.x, 0.0, -ort.z); d.length() - 30_000.0 * d.normalize_or_zero().dot(kurs) };
        if ort.x > 20_000.0 && ort.x < OST - 20_000.0 { if nach(OST) < nach(0.0) { OST } else { 0.0 } } else { platz(ort.x) }
    };
    let bahn = BAHN_X + ost;
    let nord = Anflug { schwelle: Vec3::new(bahn, PLATZ_Y, BAHN_Z[1]), hin: Vec3::new(0.0, 0.0, -1.0), nummer: "36", lang: BAHN_Z[1] - BAHN_Z[0], halb: BAHN_B, auf: AUFSETZEN };
    let sued = Anflug { schwelle: Vec3::new(bahn, PLATZ_Y, BAHN_Z[0]), hin: Vec3::new(0.0, 0.0, 1.0), nummer: "18", ..nord };
    // (the one he stands before: he is behind its threshold, and looks its way if both are far)
    let wert = |a: &Anflug| (a.schwelle - ort).dot(a.hin) + 1500.0 * kurs.dot(a.hin);
    if wert(&nord) >= wert(&sued) { nord } else { sued }
}

impl Anflug {
    /// where the glide path is `weit` metres before the place to touch down
    pub fn gleitweg(&self, weit: f64) -> Vec3 {
        let (s, c) = physics::math::sincos(GLEITWEG);
        self.schwelle + self.hin * (self.auf - weit) + Vec3::new(0.0, weit.max(0.0) * s / c, 0.0)
    }

    /// a place's way to the touch down point along the ground, how far to the right of the line it is, how far over the glide path
    pub fn ablage(&self, ort: Vec3) -> [f64; 3] {
        let d = ort - self.schwelle;
        let weit = self.auf - d.dot(self.hin);
        let rechts = self.hin.cross(Vec3::Y);
        [weit, d.dot(rechts), ort.y - self.gleitweg(weit).y]
    }
}

/// the lights beside the runway every 60 m: where, which colour (0 white, 1 green: the threshold, 2 red: the end)
pub fn lampen() -> alloc::vec::Vec<(Vec3, u8)> {
    let mut v = alloc::vec::Vec::new();
    let n = ((BAHN_Z[1] - BAHN_Z[0]) / 60.0) as i64;
    for k in 0..=n {
        let z = BAHN_Z[0] + 60.0 * k as f64;
        for x in [-1.0, 1.0] {
            v.push((Vec3::new(BAHN_X + x * (BAHN_B + 1.2), PLATZ_Y, z), 0));
        }
    }
    for (z, aus) in [(BAHN_Z[0], -1.6), (BAHN_Z[1], 1.6)] {
        for i in -5..=5 {
            v.push((Vec3::new(BAHN_X + 4.2 * i as f64, PLATZ_Y, z + aus), if i % 2 == 0 { 1 } else { 2 }));
        }
    }
    v
}

/// the share of the far land's haze at a distance from the middle
pub fn dunst(x: f64, z: f64) -> f64 {
    clamp((sqrt(x * x + z * z) - 8_000.0) / 26_000.0, 0.0, 1.0)
}

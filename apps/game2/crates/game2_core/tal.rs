//! tal -- (the terrain wave) the valley round the town: the ground from the approved heights (gelaende.rs), what grows on it, what stands on it
//!
//!   Werk      what everything is worked out from: the ways, the river, the railway, the plan's fields and woods; a row of the grid each for
//!             itself (the game takes as many threads as there are)
//!   Tal       the ground every 2 m over the valley (the picture and the collision are the same triangles), what lies there, the trees,
//!             hedges and bushes, the river's edge; how it goes on beyond the valley to the horizon
//!   koerper   the collision: the ground, the trunks, the water's edge, the world's border, the tunnels' mouths
//!
//! The approved heights stay what they are: in the town's cells, along every road and way the ground is hoehe() to the last bit.  Elsewhere the
//! same grid is laid smooth through its points (no facets of 8 m), the river's bank and the railway's cutting are drawn sharper than a grid of
//! 8 m can, and fields have a little life (a few centimetres to decimetres).  Only + - * / and square roots: the same valley on every system.
//!
//! Inside the cells the land between the houses is the valley's too (LAND: what the plan has nothing on but meadow and field, made by
//! tools/landschaft.py); what the town built there lies on top, and this ground stays below it.

use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use geom::height::Heightfield;
use physics::math::{clamp, sincos, sqrt};
use physics::{BodyId, Iso, RigidBody, Shape, Simulation, TriMesh, Vec3};

use crate::gelaende::Gelaende;
use crate::munster::{rausch, stufe, wurf};
use crate::welt::EBENE_WELT;
use rt::sync::SpinLock;

type P = [f64; 2];

/// half a side of the valley, the grid's step, its points a side
pub const HALB: f64 = 1536.0;
pub const RASTER: f64 = 2.0;
pub const N: usize = 1537;
/// so far from the middle one can go
pub const GRENZE: f64 = 1500.0;

const LAND_BIN: &[u8] = include_bytes!("../../content/landschaft/land.bin");
/// what lies at a metre of the town's cells (tools/landschaft.py)
pub const GEBAUT: u8 = 0;
pub const LAND: u8 = 1;
pub const FAHRBAHN: u8 = 2;
pub const FLUSS: u8 = 3;
pub const FELD: u8 = 4;
pub const BAHN: u8 = 5;
/// (only to Werk::fein) a park's lawn; a roadway less than half a metre from land; land less than a quarter of a metre from a roadway
/// of the town, under its kerb; the castle with its forecourt, cut into the hill
const RASEN: u8 = 6;
const WEGRAND: u8 = 7;
const SAUM: u8 = 8;
const SCHLOSS: u8 = 9;
/// land less than a quarter of a metre from the river: behind the face of a quay wall
const UFERSAUM: u8 = 10;

/// the ground's layers in the picture
pub const WIESE: usize = 0;
pub const KORN: usize = 1;
pub const ACKER: usize = 2;
pub const WALD: usize = 3;

// ---------------------------------------------------------------- the plan (content/stadt/citymap.jfs: greens, streets, paths)

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flur {
    Wiese,
    Feld,
    Obst,
    Wald,
    /// the castle's park: grass and single old trees
    Park,
}

const GRUEN: &[(Flur, &[P])] = &[
    (Flur::Wiese, &[[-240.0, 430.0], [-30.0, 430.0], [-30.0, 282.0], [-240.0, 282.0]]),
    (Flur::Park, &[[300.0, -240.0], [560.0, -220.0], [600.0, -480.0], [320.0, -520.0]]),
    (Flur::Wald, &[[650.0, 300.0], [1536.0, 300.0], [1536.0, -1536.0], [400.0, -1536.0], [380.0, -700.0], [620.0, -560.0], [650.0, -300.0]]),
    (Flur::Wald, &[[-1536.0, -900.0], [-1100.0, -900.0], [-1000.0, -1536.0], [-1536.0, -1536.0]]),
    (Flur::Wald, &[[-1536.0, 1536.0], [-900.0, 1536.0], [-1000.0, 1100.0], [-1536.0, 900.0]]),
    (Flur::Feld, &[[-1050.0, -450.0], [-960.0, -450.0], [-960.0, -620.0], [-1050.0, -620.0]]),
    (Flur::Feld, &[[-1300.0, -480.0], [-1100.0, -480.0], [-1100.0, -760.0], [-1300.0, -760.0]]),
    (Flur::Wiese, &[[-1000.0, -740.0], [-860.0, -740.0], [-860.0, -860.0], [-1000.0, -860.0]]),
    (Flur::Feld, &[[-1300.0, 600.0], [-860.0, 600.0], [-860.0, 200.0], [-1300.0, 200.0]]),
    (Flur::Feld, &[[-1300.0, 150.0], [-850.0, 150.0], [-850.0, -300.0], [-1300.0, -300.0]]),
    (Flur::Wiese, &[[180.0, 1500.0], [300.0, 1500.0], [230.0, 1100.0], [120.0, 1100.0]]),
    (Flur::Feld, &[[480.0, 1000.0], [800.0, 1000.0], [800.0, 860.0], [480.0, 860.0]]),
    (Flur::Feld, &[[480.0, 700.0], [800.0, 700.0], [800.0, 560.0], [480.0, 560.0]]),
    (Flur::Wiese, &[[140.0, -300.0], [260.0, -330.0], [280.0, -480.0], [160.0, -560.0]]),
    (Flur::Obst, &[[488.0, 753.0], [584.0, 753.0], [584.0, 716.0], [488.0, 716.0]]),
    (Flur::Feld, &[[-560.0, -420.0], [-250.0, -420.0], [-250.0, -780.0], [-560.0, -780.0]]),
    (Flur::Wiese, &[[-5.0, -420.0], [40.0, -420.0], [60.0, -900.0], [10.0, -900.0]]),
    (Flur::Feld, &[[-560.0, -840.0], [-100.0, -840.0], [-100.0, -1250.0], [-560.0, -1250.0]]),
    (Flur::Feld, &[[-560.0, 900.0], [-280.0, 900.0], [-280.0, 500.0], [-560.0, 500.0]]),
    (Flur::Wiese, &[[-260.0, 900.0], [-60.0, 900.0], [-60.0, 480.0], [-260.0, 480.0]]),
    (Flur::Feld, &[[330.0, 560.0], [600.0, 520.0], [560.0, 150.0], [220.0, 120.0]]),
    (Flur::Wiese, &[[820.0, 900.0], [1100.0, 900.0], [1100.0, 620.0], [820.0, 620.0]]),
    (Flur::Wald, &[[900.0, 1536.0], [1536.0, 1536.0], [1536.0, 980.0], [1150.0, 1050.0]]),
    (Flur::Wald, &[[-1480.0, -120.0], [-1340.0, -90.0], [-1320.0, -220.0], [-1460.0, -260.0]]),
    (Flur::Feld, &[[-1300.0, -330.0], [-1100.0, -330.0], [-1100.0, -460.0], [-1300.0, -460.0]]),
];

/// the town's cells and the hamlet's, [x0, z0, x1, z1]; then the yard of Gut Lindenhof within its walls
pub const ZELLEN: [[f64; 4]; 3] = [[-896.0, -512.0, 512.0, 256.0], [384.0, 640.0, 768.0, 896.0], GUT];
const GUT: [f64; 4] = [-900.2, -706.5, -839.8, -638.6];
/// where the road's surface meets the paving of its gate
pub const TOR: P = [-839.0, -670.0];
/// its middle; the road from the station ends at its gate in the east
pub const LINDENHOF: P = [-870.0, -672.5];

/// a way through the valley: a road of gravel between its verges, a track of two ruts
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wegart {
    Strasse,
    Feldweg,
}

#[derive(Clone, Debug)]
pub struct Weg {
    pub name: &'static str,
    pub art: Wegart,
    /// half its width
    pub halb: f64,
    /// its middle, rounded, a point about every 3 m; the parts within the cells too (they are the town's)
    pub punkte: Vec<P>,
    /// the trees beside it: how far apart (0: none)
    pub allee: f64,
}

type Linie = (&'static str, Wegart, f64, f64, &'static [P]);

const WEGE: &[Linie] = &[
    ("Landstraße nach Erlenried", Wegart::Strasse, 3.0, 11.0, &crate::landstrasse::PUNKTE),
    ("Talstraße", Wegart::Strasse, 3.0, 12.0, &[[-104.12, -542.5], [-88.38, -577.5], [-74.75, -612.5], [-63.25, -647.5], [-52.69, -692.5], [-43.06, -747.5], [-34.38, -812.5], [-26.62, -887.5],
        [-17.38, -977.25], [-6.62, -1081.75], [9.06, -1234.5], [40.0, -1536.0]]),
    ("Landstraße nach Lindenhof", Wegart::Strasse, 3.0, 13.0, &[[-778.38, -429.69], [-788.12, -468.12], [-798.88, -506.88], [-808.5, -542.5], [-817.0, -575.0], [-822.0, -608.0], [-819.0, -640.0], [-818.0, -670.0], [-839.0, -670.0]]),
    ("Feldweg am Lindenhof", Wegart::Feldweg, 1.5, 0.0, &[[-900.8, -697.4], [-912.0, -698.0], [-1000.0, -760.0], [-1200.0, -800.0], [-1330.0, -845.0], [-1440.0, -960.0]]),
    ("Waldweg zum Schloßberg", Wegart::Feldweg, 1.5, 0.0, &[[420.0, -280.0], [520.0, -300.0], [700.0, -420.0], [900.0, -520.0], [1080.0, -560.0], [1260.0, -500.0], [1420.0, -540.0]]),
    ("Feldweg nach Erlenried", Wegart::Feldweg, 1.5, 0.0, &[[760.0, 800.0], [900.0, 760.0], [1100.0, 820.0], [1230.0, 930.0], [1330.0, 1090.0]]),
    // (not in the plan: tracks to its fields)
    ("Oberfeldweg", Wegart::Feldweg, 1.5, 0.0, &[[-868.0, 176.0], [-960.0, 172.0], [-1080.0, 178.0], [-1200.0, 170.0], [-1318.0, 176.0], [-1400.0, 230.0]]),
    ("Südweg", Wegart::Feldweg, 1.5, 0.0, &[[-270.0, 262.0], [-272.0, 340.0], [-268.0, 480.0], [-270.0, 700.0], [-272.0, 910.0], [-240.0, 1060.0], [-300.0, 1240.0], [-420.0, 1380.0]]),
    ("Weg am Westfeld", Wegart::Feldweg, 1.5, 0.0, &[[-842.0, 262.0], [-826.0, 420.0], [-830.0, 612.0], [-700.0, 640.0], [-575.0, 640.0], [-420.0, 652.0], [-268.0, 640.0]]),
    ("Weg zum Langen Acker", Wegart::Feldweg, 1.5, 0.0, &[[-575.0, -520.0], [-580.0, -640.0], [-576.0, -810.0], [-420.0, -812.0], [-250.0, -808.0], [-120.0, -790.0], [-38.0, -790.0]]),
    ("Weg am Hang", Wegart::Feldweg, 1.5, 0.0, &[[-576.0, -810.0], [-590.0, -960.0], [-584.0, -1120.0], [-640.0, -1290.0], [-760.0, -1400.0]]),
    ("Hangweg Ost", Wegart::Feldweg, 1.5, 0.0, &[[600.0, 640.0], [612.0, 560.0], [640.0, 440.0], [622.0, 330.0], [600.0, 200.0], [560.0, 100.0], [520.0, 30.0]]),
    ("Weg im Hohenkalmer Wald", Wegart::Feldweg, 1.5, 0.0, &[[900.0, -520.0], [960.0, -640.0], [930.0, -800.0], [1000.0, -960.0], [940.0, -1120.0], [820.0, -1240.0], [640.0, -1290.0], [470.0, -1220.0]]),
];

/// the river's middle and how wide it is there
const KALME: [([f64; 2], f64); 12] = [([150.0, -1536.0], 28.0), ([130.0, -1100.0], 28.0), ([90.0, -700.0], 30.0), ([55.0, -450.0], 32.0), ([40.0, -250.0], 34.0), ([30.0, -100.0], 34.0),
    ([35.0, 50.0], 34.0), ([60.0, 250.0], 36.0), ([110.0, 500.0], 38.0), ([200.0, 900.0], 40.0), ([260.0, 1200.0], 40.0), ([300.0, 1536.0], 40.0)];

/// the middles of the two tracks east of the line, their middle, how high the rails' upper edge lies over the ground (content/welt/gleise.jfs)
pub const GLEISE: [f64; 2] = [3.3, -1.2];
pub const GLEISMITTE: f64 = 1.05;
pub const SCHIENE: f64 = 0.33;
/// half the width of the ballast
pub const SCHOTTER: f64 = 5.0;
/// a road's surface lies so much below the approved height (the town's streets do), the ground under it, under the ballast deeper still
pub const FAHRBAHN_TIEF: f64 = 0.15;
const UNTER_STRASSE: f64 = 0.24;
const UNTER_SCHOTTER: f64 = 0.10;
/// how thick it lies on its bed out in the country
const PLANUM: f64 = 0.35;
/// how wide a road's verge is
const BANKETT: f64 = 3.0;

/// a tunnel's mouth: where its wall stands (z), which way it looks (+1: south); the middle between its tracks, its rails' height
#[derive(Clone, Copy, Debug)]
pub struct Portal {
    pub x: f64,
    pub z: f64,
    pub hin: f64,
    pub y: f64,
}

/// the walls of the two mouths, how high the earth lies over the rails behind them, how deep one looks in
pub const PORTAL_Z: [(f64, f64); 2] = [(-408.0, 1.0), (980.0, -1.0)];
pub const PORTAL_HOCH: f64 = 7.7;
pub const PORTAL_TIEF: f64 = 7.0;
/// the wall is so thick; so far to each side it is at its full height
pub const PORTAL_DICK: f64 = 2.4;
pub const PORTAL_HALB: f64 = 7.0;

// ---------------------------------------------------------------- what is there

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
#[repr(u8)]
pub enum Art {
    Buche,
    Eiche,
    /// (grown up among others: a tall bare trunk, the crown small and high up)
    Hochbuche,
    Hocheiche,
    Hochfichte,
    Fichte,
    Birke,
    Linde,
    Apfel,
    Birne,
    Weide,
    Pappel,
    Busch,
    Schilf,
    /// a piece of wood as one sees it from afar
    Waldstueck,
    /// (what people have set up) a cock of hay, a stook of sheaves, a telegraph pole, a closed barrier across a road
    Heuhaufen,
    Garben,
    Mast,
    Schranke,
    /// the villages beyond the border
    Haus,
    Kirche,
}

impl Art {
    pub const ALLE: [Art; 21] = [Art::Buche, Art::Eiche, Art::Hochbuche, Art::Hocheiche, Art::Hochfichte, Art::Fichte, Art::Birke, Art::Linde, Art::Apfel, Art::Birne, Art::Weide, Art::Pappel, Art::Busch, Art::Schilf, Art::Waldstueck, Art::Heuhaufen, Art::Garben, Art::Mast, Art::Schranke, Art::Haus, Art::Kirche];

    /// half the thickness of its trunk (0: one walks through); a haycock and a stook are in one's way too
    fn stamm(self) -> f64 {
        match self {
            Art::Buche | Art::Eiche | Art::Linde => 0.34,
            Art::Hochbuche | Art::Hocheiche | Art::Hochfichte => 0.29,
            Art::Fichte | Art::Pappel => 0.26,
            Art::Weide => 0.38,
            Art::Birke | Art::Apfel | Art::Birne => 0.17,
            Art::Heuhaufen => 0.95,
            Art::Garben => 0.62,
            Art::Mast => 0.13,
            _ => 0.0,
        }
    }
}

/// something that grows by itself in one place
#[derive(Clone, Copy, Debug)]
pub struct Gewaechs {
    pub art: Art,
    pub ort: Vec3,
    pub gier: f64,
    pub gross: f64,
    /// 0 .. 1: which of its kind's variants, colours
    pub los: f64,
}

/// one place of the ground
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Boden {
    pub h: f32,
    /// the layers' shares; the land's own colour (128: none)
    pub g: [u8; 4],
    pub ton: [u8; 4],
}

/// a row of the grid
#[derive(Default)]
pub struct Reihe {
    b: Vec<Boden>,
    /// how much grows there
    kraut: Vec<u8>,
    baeume: Vec<Gewaechs>,
}

/// the land beyond the valley, worked out once: its steps (m), half the steps it reaches
const FERN: [(i64, i64); 2] = [(16, 352), (64, 288)];
/// the colour (Boden::ton) that makes a wood's floor its crowns as one sees them from afar
const KRONEN: [f64; 4] = [36.0, 87.0, 40.0, 128.0];

struct LandBlock {
    x0: i64,
    z0: i64,
    nx: usize,
    nz: usize,
    art: Vec<u8>,
}

fn land_lesen(b: &[u8]) -> Vec<LandBlock> {
    let zahl = |k: usize| b.get(k..k + 4).map_or(0, |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let mut out = Vec::new();
    let mut p = 4;
    for _ in 0..zahl(0) {
        let (x0, z0, nx, nz) = (zahl(p) as i64, zahl(p + 4) as i64, zahl(p + 8) as usize, zahl(p + 12) as usize);
        p += 16;
        let mut art = Vec::with_capacity(nx * nz);
        while art.len() < nx * nz && p + 1 < b.len() {
            let w = u16::from_le_bytes([b[p], b[p + 1]]);
            p += 2;
            art.resize(art.len() + (w >> 4) as usize, (w & 15) as u8);
        }
        art.resize(nx * nz, GEBAUT);
        out.push(LandBlock { x0, z0, nx, nz, art });
    }
    out
}

fn mische(a: f64, b: f64, k: f64) -> f64 {
    a + (b - a) * k
}

/// how far a point is from a box [x0, z0, x1, z1] (inside: less than 0)
fn vom_kasten(k: &[f64; 4], x: f64, z: f64) -> f64 {
    let (a, b) = ((k[0] - x).max(x - k[2]), (k[1] - z).max(z - k[3]));
    if a > 0.0 && b > 0.0 { sqrt(a * a + b * b) } else { a.max(b) }
}

/// how far from a ring's edge, inside more than 0
fn im_ring(r: &[P], x: f64, z: f64) -> f64 {
    let (mut innen, mut d2) = (false, f64::MAX);
    for k in 0..r.len() {
        let (a, b) = (r[k], r[(k + 1) % r.len()]);
        if (a[1] > z) != (b[1] > z) && x < a[0] + (z - a[1]) * (b[0] - a[0]) / (b[1] - a[1]) {
            innen = !innen;
        }
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let t = clamp(((x - a[0]) * dx + (z - a[1]) * dz) / (dx * dx + dz * dz), 0.0, 1.0);
        let (ex, ez) = (a[0] + dx * t - x, a[1] + dz * t - z);
        d2 = d2.min(ex * ex + ez * ez);
    }
    let d = sqrt(d2);
    if innen { d } else { -d }
}

/// a line with its corners rounded as the town's streets are (a bend begins `bogen` before the corner), a point about every 3 m
fn runden(p: &[P], bogen: f64) -> Vec<P> {
    let hin = |a: P, b: P, l: f64| {
        let g = laenge(a, b);
        [mische(a[0], b[0], l / g), mische(a[1], b[1], l / g)]
    };
    let mut v = vec![p[0]];
    let strecke = |v: &mut Vec<P>, b: P| {
        let a = v[v.len() - 1];
        let l = laenge(a, b);
        if l < 1e-6 {
            return;
        }
        let n = ((l / 3.0) as usize).max(1);
        for k in 1..=n {
            let t = k as f64 / n as f64;
            v.push([mische(a[0], b[0], t), mische(a[1], b[1], t)]);
        }
    };
    for i in 1..p.len() - 1 {
        let e = p[i];
        let (von, nach) = (hin(e, p[i - 1], bogen.min(0.45 * laenge(e, p[i - 1]))), hin(e, p[i + 1], bogen.min(0.45 * laenge(e, p[i + 1]))));
        strecke(&mut v, von);
        for k in 1..=8 {
            let t = k as f64 / 8.0;
            let u = 1.0 - t;
            v.push([0, 1].map(|i| u * u * von[i] + 2.0 * u * t * e[i] + t * t * nach[i]));
        }
    }
    strecke(&mut v, p[p.len() - 1]);
    v
}

fn laenge(a: P, b: P) -> f64 {
    let (x, z) = (b[0] - a[0], b[1] - a[1]);
    sqrt(x * x + z * z)
}

/// a parcel of the open land: its middle, the way its strips run, how wide they are, a number of its own
#[derive(Clone, Copy)]
struct Gewann {
    ort: P,
    laengs: P,
    breit: f64,
    /// where it is halved across
    kopf: f64,
    nr: (i64, i64),
    hoch: f64,
    steil: f64,
}

/// the raster the parcels are cut from
const GEWANN: f64 = 215.0;
const GN: i64 = 48;

/// what grows on a strip: its share of the parcels, the layer, its colour
#[derive(Clone, Copy)]
struct Frucht {
    schicht: usize,
    ton: [f64; 3],
}

const ROGGEN: Frucht = Frucht { schicht: KORN, ton: [1.08, 1.02, 0.92] };
const WEIZEN: Frucht = Frucht { schicht: KORN, ton: [1.16, 1.00, 0.72] };
const GERSTE: Frucht = Frucht { schicht: KORN, ton: [1.20, 1.16, 0.98] };
const HAFER: Frucht = Frucht { schicht: KORN, ton: [0.86, 1.04, 0.80] };
const STOPPEL: Frucht = Frucht { schicht: KORN, ton: [1.02, 0.92, 0.86] };
const KARTOFFEL: Frucht = Frucht { schicht: ACKER, ton: [0.62, 0.98, 0.50] };
const RUEBE: Frucht = Frucht { schicht: ACKER, ton: [0.55, 1.12, 0.46] };
const BRACHE: Frucht = Frucht { schicht: ACKER, ton: [1.05, 1.0, 0.95] };
const KLEE: Frucht = Frucht { schicht: WIESE, ton: [0.80, 0.98, 0.78] };
const HEU: Frucht = Frucht { schicht: WIESE, ton: [1.28, 1.12, 0.90] };

/// what everything is worked out from
pub struct Werk {
    g: Arc<Gelaende>,
    land: Vec<LandBlock>,
    pub wege: Vec<Weg>,
    /// how near a place of the grid is to a road, to a track (99: far)
    strasse: Vec<f32>,
    feldweg: Vec<f32>,
    gewanne: Vec<Gewann>,
    pub portale: Vec<Portal>,
}

fn stelle(k: usize) -> f64 {
    k as f64 * RASTER - HALB
}

impl Werk {
    pub fn neu(g: Arc<Gelaende>) -> Werk {
        let wege: Vec<Weg> = WEGE.iter().map(|w| Weg { name: w.0, art: w.1, halb: w.2, allee: w.3, punkte: runden(w.4, if w.1 == Wegart::Strasse { 14.0 } else { 26.0 }) }).collect();
        let mut strasse = vec![99.0f32; N * N];
        let mut feldweg = vec![99.0f32; N * N];
        for w in &wege {
            let (netz, weit) = if w.art == Wegart::Strasse { (&mut strasse, 22.0) } else { (&mut feldweg, 14.0) };
            let i = |v: f64| (((v + HALB) / RASTER).max(0.0) as usize).min(N - 1);
            for s in w.punkte.windows(2) {
                let (dx, dz) = (s[1][0] - s[0][0], s[1][1] - s[0][1]);
                let l2 = (dx * dx + dz * dz).max(1e-9);
                for k in i(s[0][1].min(s[1][1]) - weit)..=i(s[0][1].max(s[1][1]) + weit) {
                    for j in i(s[0][0].min(s[1][0]) - weit)..=i(s[0][0].max(s[1][0]) + weit) {
                        let (x, z) = (stelle(j), stelle(k));
                        let t = clamp(((x - s[0][0]) * dx + (z - s[0][1]) * dz) / l2, 0.0, 1.0);
                        let d = laenge([s[0][0] + dx * t, s[0][1] + dz * t], [x, z]) - w.halb;
                        let q = &mut netz[k * N + j];
                        *q = q.min(d as f32);
                    }
                }
            }
        }
        let mut w = Werk { land: land_lesen(LAND_BIN), wege, strasse, feldweg, gewanne: Vec::new(), portale: Vec::new(), g };
        w.portale = PORTAL_Z.iter().map(|&(z, hin)| {
            let (x, y) = w.gleis(z);
            Portal { x: x + GLEISMITTE, z, hin, y: y + SCHIENE }
        }).collect();
        w.gewanne = (0..GN * GN).map(|n| w.gewann(n % GN, n / GN)).collect();
        w
    }

    pub fn gelaende(&self) -> &Arc<Gelaende> {
        &self.g
    }

    /// what lies at a place of the cells (None: no cell there): what the plan has, over the tunnel its meadow
    pub fn stadt(&self, x: f64, z: f64) -> Option<u8> {
        self.fein(x, z).map(|a| match a {
            RASEN | SCHLOSS => GEBAUT,
            WEGRAND => FAHRBAHN,
            SAUM | UFERSAUM => LAND,
            a => a,
        })
    }

    /// the same with the park's lawn, the edges of the roadways and the castle (RASEN, WEGRAND, SAUM, SCHLOSS, UFERSAUM)
    fn fein(&self, x: f64, z: f64) -> Option<u8> {
        self.plan(x, z).map(|a| if a == BAHN && !Self::offen(z) { LAND } else { a })
    }

    /// does a sample of the meadow lie right on the line of a quay wall (less than a quarter of a metre from it)
    pub fn an_ufermauer(&self, x: f64, z: f64) -> bool {
        self.fein(x, z) == Some(UFERSAUM)
    }

    /// is a place of the plan's water no river but the pond in the castle's park
    fn teich(x: f64, z: f64) -> bool {
        x > 440.0 && z < -390.0
    }

    /// is there a railway in the plan, but it runs in the tunnel below: the town has nothing there, the ground is the valley's
    pub fn ueber_tunnel(&self, x: f64, z: f64) -> bool {
        !Self::offen(z) && self.plan(x, z) == Some(BAHN)
    }

    /// how far a place lies beside the ballast of the town's railway (content/stadt/boden.jfs: GLEISBETT, where its slopes are 12 cm down;
    /// less than 0: on it), and how high its top is
    pub fn stadtbett(&self, x: f64, z: f64) -> (f64, f64) {
        let (gx, gy) = self.gleis(z);
        ((-3.88 - (x - gx)).max(x - gx - 4.89), gy)
    }

    fn plan(&self, x: f64, z: f64) -> Option<u8> {
        if vom_kasten(&GUT, x, z) <= 0.0 {
            return Some(GEBAUT);
        }
        let (i, k) = (gerundet(x), gerundet(z));
        self.land.iter().find_map(|b| {
            let (i, k) = (i - b.x0, k - b.z0);
            (i >= 0 && k >= 0 && i < b.nx as i64 && k < b.nz as i64).then(|| b.art[k as usize * b.nx + i as usize])
        })
    }

    // ---------------------------------------------------------------- lines

    /// the river beside z: its middle's x, half its width, how it leans (x a metre along z)
    pub fn fluss(&self, z: f64) -> (f64, f64, f64) {
        let n = KALME.len();
        if z < -HALB {
            let s = -HALB - z;
            let x = |s: f64| 150.0 + 0.046 * s + 820.0 * stufe(100.0, 3300.0, s) - 1900.0 * stufe(2700.0, 7000.0, s);
            return (x(s), 14.0, (x(s - 4.0) - x(s + 4.0)) / 8.0);
        }
        if z > HALB {
            let s = z - HALB;
            let x = |s: f64| 300.0 + 0.119 * s * (1.0 - stufe(0.0, 1800.0, s)) - 1250.0 * stufe(150.0, 3500.0, s) + 1700.0 * stufe(3200.0, 7600.0, s);
            return (x(s), 20.0, (x(s + 4.0) - x(s - 4.0)) / 8.0);
        }
        let k = KALME.iter().position(|p| p.0[1] >= z).unwrap_or(n - 1).clamp(1, n - 1);
        let ((a, ba), (b, bb)) = (KALME[k - 1], KALME[k]);
        let t = clamp((z - a[1]) / (b[1] - a[1]), 0.0, 1.0);
        (mische(a[0], b[0], t), 0.5 * mische(ba, bb, t), (b[0] - a[0]) / (b[1] - a[1]))
    }

    /// how far the river's edge is (less than 0: in the water), which side (-1 west); its middle for the grid's sake as the plan has it
    fn ufer(&self, x: f64, z: f64) -> (f64, f64) {
        // (the nearest of the three pieces about z: the bends are gentle)
        let mut best = (f64::MAX, 1.0);
        if (-HALB..=HALB).contains(&z) {
            for w in KALME.windows(2) {
                let ((a, ba), (b, bb)) = (w[0], w[1]);
                if z < a[1] - 160.0 || z > b[1] + 160.0 {
                    continue;
                }
                let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
                let t = clamp(((x - a[0]) * dx + (z - a[1]) * dz) / (dx * dx + dz * dz), 0.0, 1.0);
                let d = laenge([a[0] + dx * t, a[1] + dz * t], [x, z]) - 0.5 * mische(ba, bb, t);
                if d < best.0 {
                    best = (d, if (x - a[0]) * dz - (z - a[1]) * dx < 0.0 { -1.0 } else { 1.0 });
                }
            }
            return best;
        }
        let (m, halb, schraeg) = self.fluss(z);
        ((x - m).abs() / sqrt(1.0 + schraeg * schraeg) - halb, if x < m { -1.0 } else { 1.0 })
    }

    /// how far a place is from the river's edge, from a road's (99: far; within the valley)
    pub fn ufer_ab(&self, x: f64, z: f64) -> f64 {
        self.ufer(x, z).0
    }

    pub fn strasse_ab(&self, x: f64, z: f64) -> f64 {
        let i = |v: f64| (((v + HALB) / RASTER + 0.5).max(0.0) as usize).min(N - 1);
        self.strasse[i(z) * N + i(x)] as f64
    }

    /// the railway beside z: its middle's x, how high its ground lies
    pub fn gleis(&self, z: f64) -> (f64, f64) {
        let b = &self.g.bahn;
        let k = b.partition_point(|p| p[1] < z).clamp(1, b.len().max(2) - 1);
        let (Some(a), Some(c)) = (b.get(k - 1), b.get(k)) else { return (-800.0, 7.0) };
        let t = clamp((z - a[1]) / (c[1] - a[1]), 0.0, 1.0);
        (mische(a[0], c[0], t), mische(a[2], c[2], t))
    }

    fn offen(z: f64) -> bool {
        z > PORTAL_Z[0].0 && z < PORTAL_Z[1].0
    }

    // ---------------------------------------------------------------- heights

    /// the grid's points laid through smoothly (Catmull-Rom over the finest grid there)
    fn glatt(&self, x: f64, z: f64) -> f64 {
        glatt(&self.g.raster_bei(x, z).feld, x, z)
    }

    /// 0 in the town's cells and beside them, 1 out in the valley
    fn draussen(x: f64, z: f64) -> f64 {
        let d = ZELLEN.iter().map(|k| vom_kasten(k, x, z)).fold(f64::MAX, f64::min);
        stufe(3.0, 34.0, d)
    }

    /// a place of the ground within the valley: the approved height, smooth where nothing is built; `ds`, `dw`: from a road's edge, a track's
    fn hoehe_tal(&self, x: f64, z: f64, ds: f64, dw: f64) -> f64 {
        let roh = self.g.hoehe(x, z);
        if let Some(p) = self.portale.iter().find(|p| (x - p.x).abs() < 30.0 && (z - p.z).abs() < 46.0) {
            if let Some(h) = self.am_portal(p, x, z, roh) {
                return h;
            }
            if z == p.z && Self::draussen(x, z) > 0.0 {
                // (in the wall's face the cutting goes on as before it: its slopes, no wedge of earth before the wings)
                return self.hoehe_tal(x, z + 0.01 * p.hin, ds, dw);
            }
        }
        let frei = Self::draussen(x, z);
        if frei <= 0.0 {
            // (the river outside the quay walls: right behind their ends the grid is still at the town's height, across the water)
            let [ua, ub] = self.g.stadtufer;
            if z < ua || z > ub {
                let (d, _) = self.ufer(x, z);
                if d < 5.0 && matches!(self.stadt(x, z), None | Some(FLUSS | LAND | FELD)) {
                    return roh.min(self.g.wasser(z) + (0.8 * d).max(-1.4));
                }
            }
            return roh;
        }
        let weg = frei * stufe(0.8, 12.0, ds) * stufe(0.3, 7.0, dw);
        let mut h = self.glatt(x, z);
        // ---- a little life: swells a field long, and a few hands' breadths of unrest
        let (df, seite) = self.ufer(x, z);
        let (gx, gy) = self.gleis(z);
        let db = (x - gx).abs();
        let ruhe = stufe(3.0, 26.0, df) * if Self::offen(z) { stufe(9.0, 30.0, db) } else { 1.0 };
        let wald = self.wald(x, z, h);
        h += ruhe * ((0.55 + 0.7 * wald) * (rausch(x, z, 58.0, 401) - 0.5) + (0.16 + 0.5 * wald) * (rausch(x, z, 17.0, 402) - 0.5));
        // ---- the river: the land behind the bank goes on level to its edge, then down to the water at 1 : 2, rounded
        if df < 16.0 {
            let (m, _, schraeg) = self.fluss(z);
            let l = sqrt(1.0 + schraeg * schraeg);
            let _ = m;
            let hin = 15.0 - df.max(-2.0);
            let land = self.glatt(x + seite * hin / l, z - seite * hin * schraeg / l);
            let d = df + 2.4 * (rausch(x, z, 21.0, 403) - 0.5) + 0.9 * (rausch(x, z, 6.0, 404) - 0.5);
            let w = self.g.wasser(z);
            // (here and there the bank falls away steeper, elsewhere it is trodden flat by the cattle)
            let steil = 0.34 + 0.5 * rausch(x, z, 44.0, 405);
            let ufer = w + (d * steil).max(-1.4);
            let ufer = weiches_max(ufer, w - 1.4, 0.35);
            let neu = weiches_min(land + ruhe * 0.2, ufer, 0.45);
            h = mische(neu, h, stufe(10.0, 16.0, df));
        }
        // ---- the railway: a level bed a good foot under the ballast, wide enough that the grid draws its shoulders as lines; then the
        // cutting's and the dam's slopes
        if db < 30.0 && Self::offen(z) {
            let s = if x < gx { -1.0 } else { 1.0 };
            let land = mische(self.glatt(gx - 22.0, z), self.glatt(gx + 22.0, z), 0.5 + 0.5 * s * stufe(0.0, 16.0, db));
            let land = mische(land, h, stufe(14.0, 26.0, db));
            let bett = gy - PLANUM * PORTAL_Z.iter().map(|p| stufe(2.0, 14.0, (z - p.0).abs())).fold(1.0, f64::min);
            let m = 0.52 * (db - 8.6).max(0.0);
            let neu = mische(bett, weiches_max(weiches_min(land, bett + m, 0.5), bett - m, 0.5), stufe(7.4, 9.8, db));
            h = mische(neu, h, stufe(18.0, 28.0, db));
        }
        mische(roh, h, weg)
    }

    /// the earth over a tunnel's mouth, the shaft one looks into
    fn am_portal(&self, p: &Portal, x: f64, z: f64, roh: f64) -> Option<f64> {
        // (into the hill: more than 0)
        let tief = (p.z - z) * p.hin;
        let q = (x - p.x).abs();
        if tief < 0.0 {
            return None;
        }
        // (from the wall's face on, there before its pillars too, till behind the dark at its end: no slope of grass in the mouth)
        if tief < PORTAL_TIEF + 2.0 && q < if tief == 0.0 { 7.8 } else { 5.6 } {
            return Some(p.y - SCHIENE - UNTER_SCHOTTER - 0.3);
        }
        if tief == 0.0 {
            return None;
        }
        let kamm = p.y + PORTAL_HOCH - 0.47 * (q - PORTAL_HALB).max(0.0) - 0.20 * (tief - 14.0).max(0.0);
        let n = 0.5 * (rausch(x, z, 9.0, 406) - 0.5) * stufe(8.0, 16.0, tief);
        Some(weiches_max(roh, kamm + n, 0.8).max(roh))
    }

    /// the ground wherever one asks, on to the horizon
    pub fn hoehe(&self, x: f64, z: f64) -> f64 {
        if x.abs() <= HALB && z.abs() <= HALB {
            let (i, k) = (((x + HALB) / RASTER + 0.5) as usize, ((z + HALB) / RASTER + 0.5) as usize);
            let n = k.min(N - 1) * N + i.min(N - 1);
            return self.hoehe_tal(x, z, self.strasse[n] as f64, self.feldweg[n] as f64);
        }
        self.fern(x, z)
    }

    /// beyond the valley's border: its slopes go on into hills, the river winds on between them
    pub fn fern(&self, x: f64, z: f64) -> f64 {
        let (cx, cz) = (clamp(x, -HALB, HALB), clamp(z, -HALB, HALB));
        let s = laenge([cx, cz], [x, z]);
        let (m, halb, schraeg) = self.fluss(z);
        let d = (x - m).abs() / sqrt(1.0 + schraeg * schraeg);
        // (far from the river another valley may come: the hills are what counts there)
        let w = self.g.wasser(clamp(z, -9000.0, 9000.0));
        let berge = 150.0 * (rausch(x, z, 2300.0, 411) - 0.34) + 74.0 * (rausch(x, z, 940.0, 412) - 0.5) + 26.0 * (rausch(x, z, 330.0, 413) - 0.5) + 7.0 * (rausch(x, z, 120.0, 414) - 0.5);
        let land = w + 2.2 + 104.0 * stufe(60.0, 1750.0, d) + berge * stufe(500.0, 2300.0, d) + 60.0 * stufe(1800.0, 5200.0, d);
        let land = if d < halb + 30.0 { weiches_min(land, w + ((d - halb) * 0.4).max(-1.4), 0.5) } else { land };
        if s > 1000.0 {
            return land;
        }
        let hier = self.glatt(cx, cz);
        let (ix, iz) = (clamp(x, -HALB + 24.0, HALB - 24.0), clamp(z, -HALB + 24.0, HALB - 24.0));
        let l = laenge([ix, iz], [cx, cz]).max(1.0);
        let hinaus = clamp((hier - self.glatt(ix, iz)) / l, -0.2, 0.2) * s / (1.0 + s / 420.0);
        let h = mische(hier + hinaus, land, stufe(0.0, 1000.0, s));
        // (the river's bed goes on through the seam)
        if d < halb + 30.0 { weiches_min(h, w + ((d - halb) * 0.45).max(-1.4), 0.5) } else { h }
    }

    // ---------------------------------------------------------------- what grows

    /// 0 .. 1: a wood from 0.5 on; `h` the ground there
    pub fn wald(&self, x: f64, z: f64, h: f64) -> f64 {
        let w = self.g.wasser(clamp(z, -9000.0, 9000.0));
        let hoch = h - w + 34.0 * (rausch(x, z, 420.0, 421) - 0.5) + 15.0 * (rausch(x, z, 130.0, 422) - 0.5);
        let mut f = stufe(46.0, 74.0, hoch) * 0.98;
        // (clearings and high fields on the hills)
        f *= 1.0 - 0.9 * stufe(0.66, 0.74, rausch(x, z, 760.0, 423)) * stufe(140.0, 90.0, hoch);
        if x.abs() > HALB + 260.0 || z.abs() > HALB + 260.0 {
            return f;
        }
        // (the edge of a wood is no line)
        let zitt = 15.0 * (rausch(x, z, 38.0, 424) - 0.5) + 6.0 * (rausch(x, z, 11.0, 425) - 0.5);
        let bucht = 130.0 * (rausch(x, z, 230.0, 426) - 0.42) + 46.0 * (rausch(x, z, 90.0, 427) - 0.5);
        let mut frei = 1.0f64;
        for (art, ring) in GRUEN {
            let k = ring.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |k, p| [k[0].min(p[0]), k[1].min(p[1]), k[2].max(p[0]), k[3].max(p[1])]);
            if vom_kasten(&k, x, z) > if *art == Flur::Wald { 90.0 } else { 30.0 } {
                continue;
            }
            let d = im_ring(ring, x, z);
            if *art == Flur::Wald {
                // (the plan draws its woods with a ruler: they reach out and draw back; a small one keeps its place)
                let d = if k[2] - k[0] > 300.0 { d + bucht } else { d + 0.12 * bucht };
                // (it goes on beyond the plan's edge)
                let d = if x.abs().max(z.abs()) > HALB - 40.0 { d.max(im_ring(ring, clamp(x, -HALB + 40.0, HALB - 40.0), clamp(z, -HALB + 40.0, HALB - 40.0))) } else { d };
                f = f.max(stufe(-10.0, 10.0, d + zitt));
            } else {
                frei = frei.min(stufe(-3.0, -11.0, d + 0.3 * zitt));
            }
        }
        // (none close to the town: gardens, orchards and fields lie before it)
        let d = ZELLEN.iter().map(|k| vom_kasten(k, x, z)).fold(f64::MAX, f64::min);
        f * frei * stufe(24.0, 60.0, d + zitt)
    }

    fn gewann(&self, i: i64, k: i64) -> Gewann {
        let (i, k) = (i - GN / 2, k - GN / 2);
        let ort = [(i as f64 + 0.15 + 0.7 * wurf(i, k, 431)) * GEWANN, (k as f64 + 0.15 + 0.7 * wurf(i, k, 432)) * GEWANN];
        let h = |x: f64, z: f64| if x.abs() < HALB && z.abs() < HALB { self.g.hoehe(x, z) } else { self.fern(x, z) };
        let (gx, gz) = ((h(ort[0] + 70.0, ort[1]) - h(ort[0] - 70.0, ort[1])) / 140.0, (h(ort[0], ort[1] + 70.0) - h(ort[0], ort[1] - 70.0)) / 140.0);
        let steil = sqrt(gx * gx + gz * gz);
        // (they run along the slope; where it is level, up and down the valley or across)
        let quer = wurf(i, k, 433) < 0.4;
        let mut l = if steil > 0.035 { [-gz / steil, gx / steil] } else if quer { [1.0, 0.06] } else { [0.08, 1.0] };
        let (s, c) = sincos(0.24 * (wurf(i, k, 434) - 0.5));
        l = [l[0] * c - l[1] * s, l[0] * s + l[1] * c];
        let n = laenge([0.0; 2], l);
        Gewann { ort, laengs: [l[0] / n, l[1] / n], breit: 13.0 + 15.0 * wurf(i, k, 435), kopf: 50.0 * (wurf(i, k, 436) - 0.5), nr: (i, k), hoch: h(ort[0], ort[1]) - self.g.wasser(clamp(ort[1], -HALB, HALB)), steil }
    }

    /// the parcel a place lies in, how far its border is
    fn im_gewann(&self, x: f64, z: f64) -> (&Gewann, f64) {
        let (i, k) = (floor(x / GEWANN) + GN / 2, floor(z / GEWANN) + GN / 2);
        let (mut a, mut b, mut wer) = (f64::MAX, f64::MAX, 0usize);
        for dk in -1..=1 {
            for di in -1..=1 {
                let (i, k) = ((i + di).clamp(0, GN - 1), (k + dk).clamp(0, GN - 1));
                let n = (k * GN + i) as usize;
                let q = &self.gewanne[n];
                let d = laenge(q.ort, [x, z]);
                if d < a {
                    (b, a, wer) = (a, d, n);
                } else if d < b && n != wer {
                    b = d;
                }
            }
        }
        (&self.gewanne[wer], 0.5 * (b - a))
    }

    /// what the open land is used for at a place
    pub fn flur(&self, x: f64, z: f64) -> Flur {
        for (art, ring) in GRUEN {
            if *art != Flur::Wald && im_ring(ring, x, z) > 0.0 {
                return *art;
            }
        }
        let (g, _) = self.im_gewann(x, z);
        let l = |n: u64| wurf(g.nr.0, g.nr.1, 440 + n);
        let nah = ZELLEN.iter().map(|k| vom_kasten(k, g.ort[0], g.ort[1])).fold(f64::MAX, f64::min);
        if g.hoch < 5.0 + 3.0 * l(0) || g.steil > 0.21 {
            return if g.steil > 0.10 && l(1) < 0.3 { Flur::Obst } else { Flur::Wiese };
        }
        if nah < 330.0 && l(2) < 0.42 || g.steil > 0.12 && l(2) < 0.3 {
            return Flur::Obst;
        }
        if l(3) < 0.62 { Flur::Feld } else { Flur::Wiese }
    }

    /// what stands on the strip of a field; how far its edge is
    fn streifen(&self, x: f64, z: f64) -> (Frucht, f64, (i64, i64)) {
        let (g, rand) = self.im_gewann(x, z);
        let (dx, dz) = (x - g.ort[0], z - g.ort[1]);
        let (u, v) = (dx * -g.laengs[1] + dz * g.laengs[0], dx * g.laengs[0] + dz * g.laengs[1]);
        let halb = v > g.kopf;
        let q = u / g.breit + if halb { 0.37 } else { 0.0 };
        let n = floor(q);
        let nr = (g.nr.0 * 64 + g.nr.1 + if halb { 4096 } else { 0 }, n);
        let l = wurf(nr.0, nr.1, 451);
        // (its neighbours are other fruits: every second strip draws from the other half)
        const A: [(f64, Frucht); 6] = [(0.36, ROGGEN), (0.58, WEIZEN), (0.72, GERSTE), (0.80, STOPPEL), (0.95, KARTOFFEL), (1.01, HEU)];
        const B: [(f64, Frucht); 6] = [(0.26, HAFER), (0.44, KARTOFFEL), (0.62, RUEBE), (0.80, KLEE), (0.88, BRACHE), (1.01, WEIZEN)];
        let t = if n & 1 == 0 { &A } else { &B };
        let f = t.iter().find(|f| l < f.0).map_or(ROGGEN, |f| f.1);
        let a = (q - n as f64).min(1.0 - (q - n as f64)) * g.breit;
        (f, a.min((v - g.kopf).abs()).min(rand), nr)
    }

    /// the layers and the colour of a place; how much grows there
    fn decke(&self, x: f64, z: f64, h: f64, ds: f64, dw: f64) -> ([u8; 4], [u8; 4], u8) {
        let w = self.g.wasser(clamp(z, -9000.0, 9000.0));
        let fein_art = self.fein(x, z);
        let stadt = self.stadt(x, z);
        let (df, _) = if (x - 170.0).abs() < 2400.0 { self.ufer(x, z) } else { (99.0, 1.0) };
        let mut g = [0.0f64; 4];
        let mut ton = [1.0f64; 3];
        let mut kraut = 1.0f64;
        let wald = self.wald(x, z, h);
        let (fein, mittel, grob) = (rausch(x, z, 7.0, 461) - 0.5, rausch(x, z, 31.0, 462) - 0.5, rausch(x, z, 140.0, 463) - 0.5);
        let flur = match stadt {
            Some(FELD) => Flur::Feld,
            Some(LAND) | None => self.flur(x, z),
            Some(_) => Flur::Wiese,
        };
        let mal = |t: &mut [f64; 3], f: [f64; 3], k: f64| {
            for i in 0..3 {
                t[i] *= 1.0 + (f[i] - 1.0) * k;
            }
        };
        match flur {
            Flur::Feld => {
                let (f, rand, nr) = self.streifen(x, z);
                g[f.schicht] = 1.0;
                ton = f.ton;
                if f.ton == BRACHE.ton {
                    kraut *= 0.3;
                } else if f.ton == STOPPEL.ton {
                    kraut = 0.0;
                }
                let l = wurf(nr.0, nr.1, 452) - 0.5;
                mal(&mut ton, [1.0 + 0.16 * l, 1.0 + 0.12 * l, 1.0 + 0.10 * l], 1.0);
                // (thin places, laid corn, the edge of grass between two strips)
                mal(&mut ton, [1.10, 1.04, 0.96], (2.0 * mittel).clamp(-1.0, 1.0));
                let rain = stufe(1.5, 0.4, rand);
                if rain > 0.0 {
                    g = g.map(|v| v * (1.0 - rain));
                    g[WIESE] += rain;
                    for t in ton.iter_mut() {
                        *t = mische(*t, 0.98, rain);
                    }
                }
            }
            Flur::Wiese | Flur::Obst | Flur::Park => {
                g[WIESE] = 1.0;
                let (gw, rand) = self.im_gewann(x, z);
                // (some are mown, some stand high; the damp ones by the river are greener, slopes drier)
                let l = wurf(gw.nr.0, gw.nr.1, 453);
                if flur == Flur::Wiese && matches!(stadt, None | Some(LAND)) && l > 0.62 {
                    let (dx, dz) = (x - gw.ort[0], z - gw.ort[1]);
                    let u = (dx * -gw.laengs[1] + dz * gw.laengs[0]) / 5.2;
                    let schwad = if floor(u) & 1 == 0 { 0.05 } else { -0.05 };
                    let gemaeht = stufe(2.0, 5.0, rand);
                    mal(&mut ton, [HEU.ton[0] + schwad, HEU.ton[1] + schwad, HEU.ton[2]], gemaeht);
                    kraut *= 1.0 - 0.45 * gemaeht;
                }
                let nass = stufe(7.0, 1.5, h - w);
                mal(&mut ton, [0.84, 0.97, 0.80], nass);
                mal(&mut ton, [1.16, 1.06, 0.92], stufe(26.0, 60.0, h - w) * 0.8);
                mal(&mut ton, [1.12, 1.05, 0.90], (1.6 * mittel + 0.8 * grob).clamp(-1.0, 1.0));
            }
            Flur::Wald => {}
        }
        // ---- under the trees: leaves, needles, moss; its edge full of grass
        if wald > 0.40 {
            let k = stufe(0.44, 0.58, wald + 0.10 * fein);
            g = g.map(|v| v * (1.0 - k));
            g[WALD] += k;
            // (from afar one sees the crowns' colour, not the brown between them)
            for (t, c) in ton.iter_mut().zip([1.0 + 0.20 * grob, 1.0 + 0.10 * grob, 1.0]) {
                *t = mische(*t, c, k);
            }
        }
        // ---- the tracks: two ruts of bare earth, grass between them; the verge of a road: thin, dusty
        if stadt.is_none() || stadt == Some(LAND) || stadt == Some(FELD) {
            // (`dw` from the track's edge: its middle is at -1.5)
            let spur = stufe(0.45, 0.1, (dw + 0.62).abs()) * 0.95 + 0.25 * stufe(0.2, -0.3, dw);
            let spur = spur.min(1.0) * (0.85 + 0.5 * fein).clamp(0.0, 1.0);
            if dw < 1.2 {
                g = g.map(|v| v * (1.0 - spur));
                g[ACKER] += spur;
                for (t, c) in ton.iter_mut().zip([1.55, 1.55, 1.45]) {
                    *t = mische(*t, c, spur);
                }
                kraut *= stufe(-0.1, 1.0, dw);
            }
            let staub = stufe(1.6, 0.0, ds + 0.8 * fein) * 0.8;
            if staub > 0.0 {
                let k = 0.55 * staub;
                g = g.map(|v| v * (1.0 - k));
                g[ACKER] += k;
                mal(&mut ton, [1.35, 1.32, 1.25], staub);
                kraut *= stufe(0.1, 1.5, ds);
            }
        }
        // ---- the river's bank and bed: mud and gravel
        if df < 6.0 {
            let k = stufe(0.42, 0.10, h - w + 0.25 * fein);
            g = g.map(|v| v * (1.0 - k));
            g[ACKER] += k;
            for (t, c) in ton.iter_mut().zip([0.86, 0.84, 0.78]) {
                *t = mische(*t, c, k);
            }
            kraut *= stufe(0.05, 0.5, h - w);
        }
        // ---- the railway's cuttings
        let (gx, _) = self.gleis(z);
        let db = (x - gx).abs();
        if db < 26.0 && Self::offen(z) && stadt.is_none() {
            let k = stufe(7.0, 5.6, db);
            g = g.map(|v| v * (1.0 - k));
            g[ACKER] += k;
            kraut *= stufe(5.9, 7.2, db);
            // (its slopes are mown by nobody, dry and full of flowers)
            let hang = stufe(6.2, 7.6, db) * stufe(20.0, 14.0, db);
            for i in 0..4 {
                g[i] = mische(g[i], if i == WIESE { 1.0 } else { 0.0 }, hang);
            }
            for (t, c) in ton.iter_mut().zip([1.14, 1.05, 0.86]) {
                *t = mische(*t, c, hang.max(k));
            }
        }
        if fein_art == Some(RASEN) {
            // (the park: a meadow over the town's lawn; along its paths it is mown, and there it has that one's light green, for a strip of it is
            // seen)
            let gebaut = |d: f64| [(d, 0.0), (-d, 0.0), (0.0, d), (0.0, -d), (d, d), (-d, d), (d, -d), (-d, -d)].iter().any(|q| !matches!(self.fein(x + q.0, z + q.1), None | Some(RASEN | LAND | FELD | UFERSAUM)));
            let k = if gebaut(2.0) { 1.0 } else if gebaut(4.0) { 0.5 } else { 0.0 };
            ton = [mische(0.90, 1.35, k), mische(1.00, 1.80, k), mische(0.85, 1.35, k)];
            kraut *= 0.9 - 0.45 * k;
        }
        mal(&mut ton, [1.0 + 0.10 * fein, 1.0 + 0.08 * fein, 1.0 + 0.06 * fein], 1.0);
        let s: f64 = g.iter().sum::<f64>().max(1e-6);
        let b8 = |v: f64| (clamp(v, 0.0, 1.0) * 255.0 + 0.5) as u8;
        let t8 = |v: f64| (clamp(v, 0.0, 1.99) * 128.0 + 0.5) as u8;
        (g.map(|v| b8(v / s)), [t8(ton[0]), t8(ton[1]), t8(ton[2]), 128], b8(kraut))
    }

    /// how much deeper the ground lies under the roads and the ballast the valley builds itself (not in the cells); `s`: the picture's step
    /// there: the coarser it is, the wider and deeper, for between two of its samples it must not stand out of them
    fn mulde(&self, x: f64, z: f64, ds: f64, s: f64) -> f64 {
        let (rand, mehr) = if s > 1.5 { (0.7 * s, 0.05 * s) } else { (0.3, 0.0) };
        let db = if Self::offen(z) { (x - self.gleis(z).0).abs() - SCHOTTER - 0.3 } else { 99.0 };
        if ds > rand + BANKETT && db > rand + BANKETT || ZELLEN.iter().any(|k| vom_kasten(k, x, z) < 0.0) {
            return 0.0;
        }
        // (beside them it rises again over their verge, a slope as even as the grid can draw it: the gravel ends in it along a line)
        let [strasse, schotter] = [(ds, UNTER_STRASSE), (db, UNTER_SCHOTTER)].map(|(d, tief)| clamp((rand + BANKETT - d) / BANKETT, 0.0, 1.0) * (tief + mehr));
        strasse.max(schotter)
    }

    /// how many rows there are: the grid's, then those of the land beyond (FERN)
    pub const REIHEN: usize = N + 2 * FERN[0].1 as usize + 1 + 2 * FERN[1].1 as usize + 1;

    /// a row of the land beyond
    fn fern_reihe(&self, stufe: usize, k: i64) -> Vec<Boden> {
        let (schritt, halb) = FERN[stufe];
        let z = ((k - halb) * schritt) as f64;
        (0..=2 * halb).map(|i| {
            let x = ((i - halb) * schritt) as f64;
            if x.abs() < HALB && z.abs() < HALB {
                return Boden::default();
            }
            let mut b = self.weit(x, z);
            if stufe > 0 {
                // (a sample here stands for four fields: their mean; a wood for its crowns, no tree stands there any more)
                let mut s = [0u32; 8];
                for (a, c) in [(-15.0, -17.0), (17.0, -15.0), (-17.0, 15.0), (15.0, 17.0)] {
                    let (g, ton, _) = self.decke(x + a, z + c, self.fern(x + a, z + c), 99.0, 99.0);
                    for k in 0..4 {
                        s[k] += g[k] as u32;
                        s[4 + k] += ton[k] as u32;
                    }
                }
                let w = s[3] as f64 / 1020.0;
                for k in 0..4 {
                    b.g[k] = (s[k] / 4) as u8;
                    b.ton[k] = mische(s[4 + k] as f64 / 4.0, KRONEN[k], w) as u8;
                }
            }
            b
        }).collect()
    }

    /// row k of the REIHEN (each for itself: on as many threads as there are)
    pub fn reihe(&self, k: usize) -> Reihe {
        if k >= N {
            let (k, n) = ((k - N) as i64, 2 * FERN[0].1 + 1);
            let b = if k < n { self.fern_reihe(0, k) } else { self.fern_reihe(1, k - n) };
            return Reihe { b, kraut: Vec::new(), baeume: Vec::new() };
        }
        let z = stelle(k);
        let mut r = Reihe { b: Vec::with_capacity(N), kraut: Vec::with_capacity(N), baeume: Vec::new() };
        for j in 0..N {
            let x = stelle(j);
            let (ds, dw) = (self.strasse[k * N + j] as f64, self.feldweg[k * N + j] as f64);
            let h = self.hoehe_tal(x, z, ds, dw);
            let (g, ton, kraut) = self.decke(x, z, h, ds, dw);
            let h = h - self.mulde(x, z, ds, 1.0);
            r.b.push(Boden { h: h as f32, g, ton });
            r.kraut.push(kraut);
        }
        self.pflanzen(k, &mut r.baeume);
        r
    }

    /// a place beyond the grid (and of the grid, a coarser look)
    pub fn weit(&self, x: f64, z: f64) -> Boden {
        let h = self.fern(x, z);
        let (g, ton, _) = self.decke(x, z, h, 99.0, 99.0);
        Boden { h: h as f32, g, ton }
    }

    /// is there room for a tree of a crown `r` wide: no road, no railway, no water, no house
    fn platz(&self, x: f64, z: f64, r: f64) -> bool {
        if x.abs() > HALB || z.abs() > HALB {
            return self.ufer(x, z).0 > 3.0;
        }
        let n = (((z + HALB) / RASTER + 0.5) as usize).min(N - 1) * N + (((x + HALB) / RASTER + 0.5) as usize).min(N - 1);
        if (self.strasse[n] as f64) < 0.35 * r + 1.0 || (self.feldweg[n] as f64) < 0.25 * r + 0.6 || self.ufer(x, z).0 < 1.5 {
            return false;
        }
        let (gx, _) = self.gleis(z);
        if Self::offen(z) && (x - gx).abs() < 9.0 + r {
            return false;
        }
        if self.portale.iter().any(|p| (x - p.x).abs() < 13.0 + r && (z - p.z).abs() < 17.0 + r) {
            return false;
        }
        if self.stadt(x, z).is_none() && laenge(LINDENHOF, [x, z]) > 64.0 {
            return true;
        }
        // (among the cells: land all round it)
        laenge(LINDENHOF, [x, z]) > 64.0 && (0..8).all(|i| {
            let (s, c) = sincos(i as f64 * core::f64::consts::FRAC_PI_4);
            matches!(self.stadt(x + (r + 1.5) * c, z + (r + 1.5) * s), None | Some(LAND))
        })
    }

    /// what grows by itself between row k and the next: of every kind its own raster, thrown about in it
    fn pflanzen(&self, k: usize, aus: &mut Vec<Gewaechs>) {
        let (z0, z1) = (stelle(k), stelle(k) + RASTER);
        if k + 1 >= N {
            return;
        }
        let raster = |weit: f64, samen: u64, f: &mut dyn FnMut(i64, i64, f64, f64)| {
            let (a, b) = (floor(z0 / weit) - 1, floor(z1 / weit) + 1);
            for kk in a..=b {
                // (one row of the raster belongs to the rows of the grid its places fall into)
                let n = (HALB / weit) as i64 + 1;
                for i in -n..=n {
                    let z = (kk as f64 + 0.12 + 0.76 * wurf(i, kk, samen + 1)) * weit;
                    if z < z0 || z >= z1 {
                        continue;
                    }
                    let x = (i as f64 + 0.12 + 0.76 * wurf(i, kk, samen)) * weit;
                    if x.abs() < HALB - 1.0 && z.abs() < HALB - 1.0 {
                        f(i, kk, x, z);
                    }
                }
            }
        };
        let mut setze = |art: Art, x: f64, z: f64, gross: f64, l: f64, m: f64| {
            aus.push(Gewaechs { art, ort: Vec3::new(x, self.hoehe(x, z), z), gier: l * core::f64::consts::TAU, gross, los: m });
        };
        // ---- the woods
        raster(7.4, 501, &mut |i, k, x, z| {
            let h = self.g.hoehe(x, z);
            let f = self.wald(x, z, h);
            if f < 0.5 || !self.platz(x, z, 3.0) {
                return;
            }
            let l = |n: u64| wurf(i, k, 503 + n);
            // (at the edge the smaller ones, inside the high ones; firs in groups of their own)
            let rand = stufe(0.86, 0.52, f);
            let innen = f > 0.80 + 0.12 * l(5);
            let tanne = rausch(x, z, 210.0, 510) + 0.25 * (rausch(x, z, 40.0, 511) - 0.5);
            let art = if tanne > 0.60 && l(0) < 0.92 {
                // (a young one with its branches down to the ground here and there between the high ones)
                if innen && l(6) > 0.10 { Art::Hochfichte } else { Art::Fichte }
            } else if rand > 0.6 && l(0) < 0.30 {
                Art::Birke
            } else if l(0) < 0.30 {
                if innen { Art::Hocheiche } else { Art::Eiche }
            } else if l(0) > 0.95 {
                if innen && l(6) > 0.25 { Art::Hochfichte } else { Art::Fichte }
            } else {
                if innen { Art::Hochbuche } else { Art::Buche }
            };
            let gross = (0.84 + 0.34 * l(1)) * (1.0 - 0.26 * rand);
            setze(art, x, z, gross, l(2), l(3));
        });
        // ---- their edge: bushes
        raster(3.6, 521, &mut |i, k, x, z| {
            let f = self.wald(x, z, self.g.hoehe(x, z));
            let l = |n: u64| wurf(i, k, 523 + n);
            if !(0.36..0.60).contains(&f) || l(0) > 0.55 || !self.platz(x, z, 1.2) {
                return;
            }
            setze(Art::Busch, x, z, 0.8 + 0.9 * l(1), l(2), l(3));
        });
        // ---- orchards: rows along the strips, 9 m apart; single trees in the park and here and there in a meadow
        raster(9.0, 531, &mut |i, k, x, z| {
            let l = |n: u64| wurf(i, k, 533 + n);
            let (fx, fz) = (mische(x, (i as f64 + 0.5) * 9.0, 0.8), mische(z, (k as f64 + 0.5) * 9.0, 0.0));
            let flur = self.flur(fx, fz);
            let stadt = self.stadt(fx, fz);
            if self.wald(fx, fz, self.g.hoehe(fx, fz)) > 0.35 {
                return;
            }
            match flur {
                Flur::Obst if matches!(stadt, None | Some(LAND)) && l(0) < 0.80 && self.platz(fx, fz, 2.4) => {
                    setze(if l(4) < 0.68 { Art::Apfel } else { Art::Birne }, fx, fz, 0.85 + 0.35 * l(1), l(2), l(3));
                }
                Flur::Park if stadt.is_none() && l(0) < 0.16 && self.platz(x, z, 6.0) => {
                    setze(if l(4) < 0.4 { Art::Linde } else if l(4) < 0.8 { Art::Buche } else { Art::Eiche }, x, z, 0.95 + 0.35 * l(1), l(2), l(3));
                }
                Flur::Wiese if l(0) < 0.006 && self.platz(x, z, 6.0) => {
                    setze(if l(4) < 0.5 { Art::Linde } else { Art::Eiche }, x, z, 0.9 + 0.3 * l(1), l(2), l(3));
                }
                Flur::Feld if l(0) < 0.0018 && self.platz(x, z, 3.0) => {
                    setze(Art::Birne, x, z, 1.0 + 0.35 * l(1), l(2), l(3));
                }
                _ => {}
            }
        });
        // ---- by the river: willows and alders on the bank, reeds at the water
        raster(6.5, 541, &mut |i, k, x, z| {
            let (df, _) = self.ufer(x, z);
            let l = |n: u64| wurf(i, k, 543 + n);
            if !(1.8..11.0).contains(&df) || !self.frei_am_ufer(x, z) || self.wald(x, z, self.g.hoehe(x, z)) > 0.4 {
                return;
            }
            let dicht = stufe(0.40, 0.62, rausch(x, z, 85.0, 548));
            if l(0) < 0.10 + 0.55 * dicht && self.platz(x, z, 2.0) {
                setze(if l(4) < 0.62 { Art::Weide } else if l(4) < 0.78 { Art::Pappel } else { Art::Busch }, x, z, 0.8 + 0.45 * l(1), l(2), l(3));
            } else if l(0) > 0.86 && self.platz(x, z, 1.0) {
                setze(Art::Busch, x, z, 0.7 + 0.8 * l(1), l(2), l(3));
            }
        });
        raster(1.7, 551, &mut |i, k, x, z| {
            let (df, _) = self.ufer(x, z);
            if !(-2.6..1.6).contains(&df) || !self.frei_am_ufer(x, z) {
                return;
            }
            let l = |n: u64| wurf(i, k, 553 + n);
            let t = self.hoehe(x, z) - self.g.wasser(z);
            if !(-0.75..0.28).contains(&t) || rausch(x, z, 34.0, 558) + 0.2 * l(0) < 0.52 {
                return;
            }
            setze(Art::Schilf, x, z, 0.75 + 0.5 * l(1), l(2), l(3));
        });
        // ---- hedges and rows of trees on the borders of the parcels
        raster(2.6, 561, &mut |i, k, x, z| {
            let (g, rand) = self.im_gewann(x, z);
            if rand > 1.1 || self.stadt(x, z).is_some() {
                return;
            }
            let l = |n: u64| wurf(i, k, 563 + n);
            // (whole stretches with a hedge, others bare)
            let hecke = rausch(x, z, 170.0, 568) + 0.35 * (wurf(g.nr.0, g.nr.1, 569) - 0.5);
            if hecke < 0.60 || l(0) > 0.90 || self.wald(x, z, self.g.hoehe(x, z)) > 0.35 || !self.platz(x, z, 1.3) {
                return;
            }
            if l(4) < 0.055 {
                setze(if l(1) < 0.4 { Art::Eiche } else if l(1) < 0.7 { Art::Birke } else { Art::Birne }, x, z, 0.75 + 0.35 * l(3), l(2), l(3));
            } else {
                setze(Art::Busch, x, z, 0.75 + 0.75 * l(1), l(2), l(3));
            }
        });
        // ---- the world's border: thicket and thorn, two deep, where one cannot get on
        raster(2.1, 571, &mut |i, k, x, z| {
            let d = GRENZE - x.abs().max(z.abs());
            // (beside the road's barrier none hangs over its post)
            if !(-3.4..0.4).contains(&d) || !self.platz(x, z, 0.6) || self.strasse_ab(x, z) < 1.8 {
                return;
            }
            let l = |n: u64| wurf(i, k, 573 + n);
            setze(Art::Busch, x, z, 1.15 + 0.75 * l(1), l(2), l(3));
        });
    }

    /// along the river outside the quay walls
    fn frei_am_ufer(&self, x: f64, z: f64) -> bool {
        let [a, b] = self.g.stadtufer;
        (z < a - 4.0 || z > b + 6.0) && matches!(self.stadt(x, z), None | Some(LAND | FLUSS | FELD))
    }

    /// the trees beside the roads
    fn alleen(&self, aus: &mut Vec<Gewaechs>) {
        for (nr, w) in self.wege.iter().enumerate().filter(|w| w.1.allee > 0.0) {
            let (mut s, mut naechster) = (0.0, 5.0);
            for p in w.punkte.windows(2) {
                let l = laenge(p[0], p[1]);
                while naechster <= s + l {
                    let t = (naechster - s) / l;
                    let (dx, dz) = ((p[1][0] - p[0][0]) / l, (p[1][1] - p[0][1]) / l);
                    let n = (naechster / w.allee) as i64;
                    for seite in [-1.0, 1.0] {
                        let l = |k: u64| wurf(n * 2 + if seite > 0.0 { 1 } else { 0 }, nr as i64, 581 + k);
                        let d = w.halb + 1.9 + 0.3 * l(0);
                        let (x, z) = (mische(p[0][0], p[1][0], t) - seite * dz * d, mische(p[0][1], p[1][1], t) + seite * dx * d);
                        let da = x.abs().max(z.abs()) < GRENZE - 6.0 && self.stadt(x, z).is_none() && self.ufer(x, z).0 > 3.0 && laenge(LINDENHOF, [x, z]) > 50.0;
                        // (a gap now and then; not over the railway)
                        if da && l(1) > 0.07 && self.wald(x, z, self.g.hoehe(x, z)) < 0.45 && !self.portale.iter().any(|p| laenge([p.x, p.z], [x, z]) < 24.0) {
                            let (art, gross) = if nr == 1 { (Art::Linde, 0.62 + 0.14 * l(2)) } else { (if l(3) < 0.75 { Art::Apfel } else { Art::Birne }, 0.95 + 0.25 * l(2)) };
                            aus.push(Gewaechs { art, ort: Vec3::new(x, self.hoehe(x, z), z), gier: core::f64::consts::TAU * l(4), gross, los: l(5) });
                        }
                    }
                    naechster += w.allee;
                }
                s += l;
            }
        }
    }

    /// what people have set up in the valley: haycocks in rows on the mown meadows, stooks on the stubble, the railway's telegraph poles
    fn gestellt(&self, aus: &mut Vec<Gewaechs>) {
        let mut setze = |art: Art, x: f64, z: f64, gier: f64, gross: f64, los: f64| aus.push(Gewaechs { art, ort: Vec3::new(x, self.hoehe(x, z), z), gier, gross, los });
        let frei = |x: f64, z: f64| x.abs().max(z.abs()) < GRENZE - 8.0 && self.platz(x, z, 2.0) && self.wald(x, z, self.g.hoehe(x, z)) < 0.05;
        for g in &self.gewanne {
            if g.ort[0].abs().max(g.ort[1].abs()) > HALB + GEWANN {
                continue;
            }
            let hin = physics::math::atan2(g.laengs[0], g.laengs[1]);
            let ort = |u: f64, v: f64| [g.ort[0] - g.laengs[1] * u + g.laengs[0] * v, g.ort[1] + g.laengs[0] * u + g.laengs[1] * v];
            // (the meadow is mown: decke draws its swaths 5.2 m apart; on some the hay is in already)
            if wurf(g.nr.0, g.nr.1, 453) > 0.62 && wurf(g.nr.0, g.nr.1, 601) < 0.62 {
                for i in -14i64..14 {
                    for k in -9i64..9 {
                        let l = |n: u64| wurf(i + 64 * g.nr.0, k + 64 * g.nr.1, 602 + n);
                        let [x, z] = ort((i as f64 + 0.5) * 10.4 + 1.6 * (l(0) - 0.5), (k as f64 + 0.5) * 15.0 + 4.0 * (l(1) - 0.5));
                        let (hier, rand) = self.im_gewann(x, z);
                        if hier.nr == g.nr && rand > 5.0 && l(2) < 0.93 && matches!(self.stadt(x, z), None | Some(LAND)) && self.flur(x, z) == Flur::Wiese && frei(x, z) {
                            setze(Art::Heuhaufen, x, z, core::f64::consts::TAU * l(3), 0.80 + 0.35 * l(4), l(5));
                        }
                    }
                }
            }
            for i in -22i64..22 {
                for k in -16i64..16 {
                    let l = |n: u64| wurf(i + 64 * g.nr.0, k + 64 * g.nr.1, 611 + n);
                    let [x, z] = ort((i as f64 + 0.5) * 6.4 + 0.5 * (l(0) - 0.5), (k as f64 + 0.5) * 9.0 + 0.9 * (l(1) - 0.5));
                    let (hier, _) = self.im_gewann(x, z);
                    if hier.nr != g.nr || !matches!(self.stadt(x, z), None | Some(FELD)) || self.stadt(x, z).is_none() && self.flur(x, z) != Flur::Feld {
                        continue;
                    }
                    let (f, rand, _) = self.streifen(x, z);
                    if f.ton == STOPPEL.ton && rand > 2.2 && l(2) < 0.96 && frei(x, z) {
                        setze(Art::Garben, x, z, hin + 0.35 * (l(3) - 0.5), 0.74 + 0.12 * l(4), l(5));
                    }
                }
            }
        }
        // ---- where a road leaves the world: a closed barrier between the thickets of the border
        for w in self.wege.iter().filter(|w| w.art == Wegart::Strasse) {
            let ab = |p: &P| p[0].abs().max(p[1].abs()) - GRENZE - 0.25;
            for p in w.punkte.windows(2) {
                let (a, b) = (ab(&p[0]), ab(&p[1]));
                if (a < 0.0) != (b < 0.0) {
                    let t = a / (a - b);
                    let (x, z) = (mische(p[0][0], p[1][0], t), mische(p[0][1], p[1][1], t));
                    setze(Art::Schranke, x, z, physics::math::atan2(p[1][0] - p[0][0], p[1][1] - p[0][1]), w.halb / 3.0, 0.0);
                }
            }
        }
        // ---- the poles, 48 m apart, on the valley's side of the line
        let mut z = PORTAL_Z[0].0 + 14.0;
        while z < PORTAL_Z[1].0 - 10.0 {
            let (x0, _) = self.gleis(z);
            let (x1, _) = self.gleis(z + 1.0);
            let x = x0 - 8.6;
            if matches!(self.stadt(x, z), None | Some(LAND | FELD)) && self.strasse_ab(x, z) > 2.0 {
                setze(Art::Mast, x, z, physics::math::atan2(x1 - x0, 1.0), 1.0, 0.0);
            }
            z += 48.0;
        }
    }

    /// the villages one sees beyond the border: farms along a street, a church, trees between them
    pub fn doerfer(&self) -> Vec<Gewaechs> {
        let mut aus = Vec::new();
        for (nr, (ort, hoefe, kirche)) in [([-620.0, -2500.0], 17, true), ([760.0, -2150.0], 9, false), ([-420.0, 2420.0], 15, true), ([1000.0, 2700.0], 11, true), ([-2450.0, 260.0], 12, true), ([-2250.0, -1500.0], 7, false), ([2500.0, 900.0], 8, true)].into_iter().enumerate() {
            let nr = nr as i64;
            // (near the place that is meant, where it is level, open and dry)
            let mut best = (f64::MAX, ort);
            for k in -5i64..=5 {
                for i in -5i64..=5 {
                    let p = [ort[0] + 60.0 * i as f64, ort[1] + 60.0 * k as f64];
                    let h = self.fern(p[0], p[1]);
                    let mut schlecht = 0.02 * laenge(p, ort) + 90.0 * stufe(70.0, 20.0, self.ufer(p[0], p[1]).0);
                    for (dx, dz) in [(90.0, 0.0), (-90.0, 0.0), (0.0, 90.0), (0.0, -90.0), (0.0, 0.0), (150.0, 150.0), (-150.0, -150.0), (150.0, -150.0), (-150.0, 150.0)] {
                        let q = [p[0] + dx, p[1] + dz];
                        let hq = self.fern(q[0], q[1]);
                        schlecht += (hq - h).abs() + 40.0 * self.wald(q[0], q[1], hq);
                    }
                    if schlecht < best.0 {
                        best = (schlecht, p);
                    }
                }
            }
            let m = best.1;
            let l = |k: i64, n: u64| wurf(nr, k, 631 + n);
            // (the street, bent a little)
            let w = core::f64::consts::PI * l(-1, 0);
            let (s, c) = sincos(w);
            let ort = |v: f64, q: f64| [m[0] + s * v - c * q + 0.0012 * v * v * c, m[1] + c * v + s * q - 0.0012 * v * v * s];
            let mut setze = |art: Art, p: [f64; 2], gier: f64, gross: f64, los: f64, tief: f64| {
                // (a house stands on its lowest corner)
                let mut y = self.fern(p[0], p[1]);
                if tief > 0.0 {
                    for (dx, dz) in [(6.0, 6.0), (-6.0, 6.0), (6.0, -6.0), (-6.0, -6.0)] {
                        y = y.min(self.fern(p[0] + dx, p[1] + dz) + 0.7);
                    }
                }
                aus.push(Gewaechs { art, ort: Vec3::new(p[0], y, p[1]), gier, gross, los });
            };
            let mitte = hoefe / 2;
            for k in 0..hoefe {
                let seite = if k & 1 == 0 { 1.0 } else { -1.0 };
                let v = (k - mitte) as f64 * 17.0 + 7.0 * (l(k, 0) - 0.5);
                let q = seite * (13.0 + 9.0 * l(k, 1));
                if kirche && (k == mitte || k == mitte + 2) {
                    continue;
                }
                setze(Art::Haus, ort(v, q), w + if l(k, 2) < 0.6 { 0.0 } else { core::f64::consts::FRAC_PI_2 } + if seite < 0.0 { core::f64::consts::PI } else { 0.0 } + 0.2 * (l(k, 3) - 0.5), 0.92 + 0.16 * l(k, 4), l(k, 5), 1.0);
                for b in 0..3 {
                    let n = 100 + 8 * k + b;
                    let q = seite * (30.0 + 34.0 * l(n, 1));
                    setze(if l(n, 2) < 0.62 { Art::Apfel } else if l(n, 2) < 0.8 { Art::Birne } else { Art::Linde }, ort(v + 16.0 * (l(n, 0) - 0.5), q), core::f64::consts::TAU * l(n, 3), 0.9 + 0.5 * l(n, 4), l(n, 5), 0.0);
                }
            }
            if kirche {
                let seite = if mitte & 1 == 0 { 1.0 } else { -1.0 };
                setze(Art::Kirche, ort(6.0, seite * 24.0), w + core::f64::consts::FRAC_PI_2, 1.0, 0.0, 1.0);
                setze(Art::Linde, ort(-9.0, seite * 13.0), 1.0, 1.25, 0.4, 0.0);
            }
        }
        aus
    }

    /// the woods beyond the valley, in pieces: larger ones farther out
    pub fn waldstuecke(&self) -> Vec<Gewaechs> {
        let mut aus = Vec::new();
        for (weit, von, bis, gross) in [(17.0, HALB, 2350.0, 1.0), (27.0, 2350.0, 4200.0, 1.55)] {
            let n = (bis / weit) as i64 + 1;
            for k in -n..=n {
                for i in -n..=n {
                    let l = |n: u64| wurf(i, k, 591 + n);
                    let (x, z) = ((i as f64 + 0.15 + 0.7 * l(0)) * weit, (k as f64 + 0.15 + 0.7 * l(1)) * weit);
                    let r = x.abs().max(z.abs());
                    if r < von || r >= bis {
                        continue;
                    }
                    let h = self.fern(x, z);
                    if self.wald(x, z, h) < 0.5 || self.ufer(x, z).0 < 9.0 {
                        continue;
                    }
                    aus.push(Gewaechs { art: Art::Waldstueck, ort: Vec3::new(x, h, z), gier: core::f64::consts::TAU * l(2), gross: gross * (0.88 + 0.3 * l(3)), los: l(4) });
                }
            }
        }
        aus
    }
}

fn floor(x: f64) -> i64 {
    let i = x as i64;
    if (i as f64) > x { i - 1 } else { i }
}

fn gerundet(x: f64) -> i64 {
    floor(x + 0.5)
}

/// the smaller one, the corner between them rounded over `r`
fn weiches_min(a: f64, b: f64, r: f64) -> f64 {
    let h = clamp(0.5 + 0.5 * (b - a) / r, 0.0, 1.0);
    mische(b, a, h) - r * h * (1.0 - h)
}

fn weiches_max(a: f64, b: f64, r: f64) -> f64 {
    -weiches_min(-a, -b, r)
}

/// a grid's heights as a smooth surface through its points (Catmull-Rom)
fn glatt(f: &Heightfield, x: f64, z: f64) -> f64 {
    let (o, s) = (f.origin(), f.spacing());
    let (u, v) = (clamp((x - o[0]) / s, 0.0, (f.nx() - 1) as f64), clamp((z - o[1]) / s, 0.0, (f.nz() - 1) as f64));
    let (i, k) = (floor(u).min(f.nx() as i64 - 2), floor(v).min(f.nz() as i64 - 2));
    let g = |t: f64| {
        let (t2, t3) = (t * t, t * t * t);
        [0.5 * (-t3 + 2.0 * t2 - t), 0.5 * (3.0 * t3 - 5.0 * t2 + 2.0), 0.5 * (-3.0 * t3 + 4.0 * t2 + t), 0.5 * (t3 - t2)]
    };
    let (a, b) = (g(u - i as f64), g(v - k as f64));
    let mut h = 0.0;
    for (dk, wb) in b.iter().enumerate() {
        let mut r = 0.0;
        for (di, wa) in a.iter().enumerate() {
            r += wa * f.at(i + di as i64 - 1, k + dk as i64 - 1);
        }
        h += wb * r;
    }
    h
}

// ---------------------------------------------------------------- the finished valley

pub struct Tal {
    pub werk: Werk,
    /// the grid, row by row; how much grows at each place
    pub b: Vec<Boden>,
    pub kraut: Vec<u8>,
    pub gewaechse: Vec<Gewaechs>,
    /// coarser looks at the layers and colours: the k-th every 2^(k + 1) m (the first is the grid's)
    grob: Vec<(usize, Vec<[u8; 8]>)>,
    /// the land beyond (FERN)
    fern: [Vec<Boden>; 2],
    /// the ground's collision, made once
    netz: SpinLock<Option<Shape>>,
}

static DAS_TAL: SpinLock<Option<Arc<Tal>>> = SpinLock::new(None);

/// the valley, worked out once: by whom it was done (on all its threads: src/bild_tal.rs) or here
pub fn das_tal(rechnen: impl FnOnce() -> Option<Arc<Tal>>) -> Option<Arc<Tal>> {
    if let Some(t) = DAS_TAL.lock().as_ref() {
        return Some(t.clone());
    }
    let t = rechnen()?;
    Some(DAS_TAL.lock().get_or_insert(t).clone())
}

impl Tal {
    /// alone on this thread
    pub fn neu(g: Arc<Gelaende>) -> Tal {
        let w = Werk::neu(g);
        let r = (0..Werk::REIHEN).map(|k| w.reihe(k)).collect();
        Tal::aus(w, r)
    }

    pub fn aus(werk: Werk, reihen: Vec<Reihe>) -> Tal {
        let mut t = Tal { werk, b: Vec::with_capacity(N * N), kraut: Vec::with_capacity(N * N), gewaechse: Vec::new(), grob: Vec::new(), fern: [Vec::new(), Vec::new()], netz: SpinLock::new(None) };
        for (k, r) in reihen.into_iter().enumerate() {
            if k >= N {
                t.fern[(k - N > 2 * FERN[0].1 as usize) as usize].extend(r.b);
                continue;
            }
            t.b.extend(r.b);
            t.kraut.extend(r.kraut);
            t.gewaechse.extend(r.baeume);
        }
        t.werk.alleen(&mut t.gewaechse);
        t.werk.gestellt(&mut t.gewaechse);
        // ---- halved again and again, each the mean of what it stands for
        let (mut n, mut alt): (usize, Vec<[u8; 8]>) = (N, t.b.iter().map(|b| [b.g[0], b.g[1], b.g[2], b.g[3], b.ton[0], b.ton[1], b.ton[2], b.ton[3]]).collect());
        for _ in 0..6 {
            let m = n / 2 + 1;
            let mut neu = Vec::with_capacity(m * m);
            for k in 0..m {
                for i in 0..m {
                    let mut s = [0u32; 8];
                    for (dk, wk) in [(-1i64, 1u32), (0, 2), (1, 1)] {
                        for (di, wi) in [(-1i64, 1u32), (0, 2), (1, 1)] {
                            let (a, b) = ((2 * i as i64 + di).clamp(0, n as i64 - 1) as usize, (2 * k as i64 + dk).clamp(0, n as i64 - 1) as usize);
                            for (s, v) in s.iter_mut().zip(alt[b * n + a]) {
                                *s += wk * wi * v as u32;
                            }
                        }
                    }
                    neu.push(s.map(|v| ((v + 8) / 16) as u8));
                }
            }
            t.grob.push((m, neu.clone()));
            (n, alt) = (m, neu);
        }
        t
    }

    /// the ground's surface: the grid's triangles, beyond it as it goes on
    pub fn hoehe(&self, x: f64, z: f64) -> f64 {
        let (u, v) = ((x + HALB) / RASTER, (z + HALB) / RASTER);
        let o = (N - 1) as f64;
        if !(u >= 0.0 && v >= 0.0 && u < o && v < o) {
            return self.werk.fern(x, z);
        }
        let (i, k) = (u as usize, v as usize);
        let (a, b) = (u - i as f64, v - k as f64);
        let q = |i: usize, k: usize| self.b[k * N + i].h as f64;
        let (p, d) = (q(i, k), q(i + 1, k + 1));
        if a >= b {
            let r = q(i + 1, k);
            p + (r - p) * a + (d - r) * b
        } else {
            let r = q(i, k + 1);
            p + (r - p) * b + (d - r) * a
        }
    }

    /// how deep in a wood a pair of eyes is: 0 in the open and at its edge, 1 under its crowns
    pub fn waldtiefe(&self, ort: Vec3) -> f64 {
        let da = |x: f64, z: f64| {
            let (i, k) = (gerundet((x + HALB) / RASTER), gerundet((z + HALB) / RASTER));
            if i < 0 || k < 0 || i >= N as i64 || k >= N as i64 { 0.0 } else { self.b[k as usize * N + i as usize].g[WALD] as f64 / 255.0 }
        };
        // (sixteen places round the eyes: it changes evenly with every step)
        let mut s = 0.0;
        for k in 0..16 {
            let (q, c) = sincos(k as f64 * 2.399963);
            let r = 5.0 * sqrt(k as f64 + 0.5);
            s += da(ort.x + r * c, ort.z + r * q) / 16.0;
        }
        if s <= 0.5 { 0.0 } else { stufe(0.5, 1.0, s) * stufe(18.0, 9.0, ort.y - self.hoehe(ort.x, ort.z)) }
    }

    /// what the picture shows at a sample of level `l` (its step 2^l m), (x, z) in metres.  In the cells it stays under what the town built
    pub fn bild(&self, l: u32, x: i64, z: i64) -> Boden {
        let r = HALB as i64;
        if x.abs() > r || z.abs() > r {
            for (k, (s, halb)) in FERN.iter().enumerate().skip((l > 5) as usize) {
                let (i, j) = (x / s + halb, z / s + halb);
                if (x | z) & (s - 1) == 0 && (0..=2 * halb).contains(&i) && (0..=2 * halb).contains(&j) {
                    return self.fern[k][(j * (2 * halb + 1) + i) as usize];
                }
            }
            return self.werk.weit(x as f64, z as f64);
        }
        let mut b = self.b[(((z + r) / 2) as usize).min(N - 1) * N + (((x + r) / 2) as usize).min(N - 1)];
        if l == 0 && (x | z) & 1 != 0 {
            // (between the grid's points: on its triangles)
            b.h = self.hoehe(x as f64, z as f64) as f32;
            let (i, k) = ((x + r) as usize, (z + r) as usize);
            let e = self.b[k.div_ceil(2).min(N - 1) * N + i.div_ceil(2).min(N - 1)];
            for j in 0..4 {
                b.g[j] = ((b.g[j] as u32 + e.g[j] as u32) / 2) as u8;
                b.ton[j] = ((b.ton[j] as u32 + e.ton[j] as u32) / 2) as u8;
            }
        } else if l >= 2 {
            let k = (l as usize - 2).min(self.grob.len() - 1);
            let (n, v) = &self.grob[k];
            let s = 2 + k;
            let q = v[(((z + r) >> s) as usize).min(n - 1) * n + (((x + r) >> s) as usize).min(n - 1)];
            b.g.copy_from_slice(&q[..4]);
            b.ton.copy_from_slice(&q[4..]);
        }
        if ZELLEN.iter().any(|k| vom_kasten(k, x as f64, z as f64) <= 0.0) {
            b.h += self.unter_stadt(1i64 << l, x, z) as f32;
        } else if l >= 1 {
            // (the roads, the ballast and the river lie over the coarser ground too)
            let (w, s, fx, fz) = (&self.werk, (1i64 << l) as f64, x as f64, z as f64);
            let n = (((z + r) / 2) as usize).min(N - 1) * N + (((x + r) / 2) as usize).min(N - 1);
            let ds = w.strasse[n] as f64;
            b.h -= (w.mulde(fx, fz, ds, s) - w.mulde(fx, fz, ds, 1.0)) as f32;
            if l >= 2 && w.ufer(fx, fz).0 < 0.6 * s {
                b.h = b.h.min((w.g.wasser(fz) - 1.0) as f32);
            }
        }
        b
    }

    /// how much lower the ground lies in a cell so that nothing of it stands out of what is built there; `s`: the picture's step there
    fn unter_stadt(&self, s: i64, x: i64, z: i64) -> f64 {
        const KNAPP: f64 = -0.02;
        let w = &self.werk;
        let art = |x: i64, z: i64| w.fein(x as f64, z as f64);
        let [ua, ub] = w.g.stadtufer;
        // (behind the quay walls: deep under the bed, so steep that no slope between two samples stands out before the wall; far off, where
        // that would tilt the light on the banks, less so, and the samples next to the wall go down with it)
        let (bett, p) = match s {
            // (a wall's face stands 5 cm before the plan's line, up to 4.2 m high: a sample of the meadow right on the line, and the slope is
            // 6 m down there)
            1 => (-120.0, 0),
            // (from 120 m on no grass hides how so deep a drop darkens the meadow beside it: the samples right on the line go under water
            // themselves, behind the wall's coping, and the others are far enough from it, 17 cm at least; across, two samples are 2.8 m apart)
            2 => (-56.0, 0),
            4 => (-16.0, 1),
            _ => (-18.0, s / 3),
        };
        // (near, where the picture has every metre, a road has its edge: in the hamlets a verge of earth slopes down to it, 0.6 m wide, in the
        // town a kerb stands on it.  The meadow comes up to both; the ground falls away behind)
        let dorf = z > 600;
        let wiese = |a: Option<u8>| matches!(a, None | Some(LAND | FELD | UFERSAUM));
        let am_land = |x: i64, z: i64| (-1..=1).any(|k| (-1..=1).any(|i| matches!(art(x + i, z + k), None | Some(LAND | FELD | SAUM | UFERSAUM))));
        let tief = |a: Option<u8>, x: i64, z: i64| match a {
            None | Some(LAND | FELD) => 0.0,
            Some(SAUM) => if s == 1 { -0.17 } else { 0.0 },
            Some(UFERSAUM) => if s == 2 { -4.5 } else { 0.0 },
            // (a hand's breadth over the town's lawn)
            Some(RASEN) => 0.05,
            Some(SCHLOSS) => -9.0,
            Some(WEGRAND) if s == 1 => if dorf { -0.12 } else { -0.36 },
            Some(FAHRBAHN) if s == 1 && am_land(x, z) => if dorf { -0.30 } else { -0.60 },
            Some(FLUSS) if Werk::teich(x as f64, z as f64) => -6.0,
            // (from the last row outside the walls' ends on: right at them the grid is at the town's height, halfway to it stood a ridge
            // across the water)
            Some(FLUSS) => if (z as f64) < ua - 1.5 || (z as f64) > ub + 1.5 { 0.0 } else { bett },
            Some(FAHRBAHN | WEGRAND) => -0.21,
            Some(_) => -0.07,
        };
        let hier = art(x, z);
        let eigen = tief(hier, x, z);
        if eigen <= -1.0 {
            return eigen;
        }
        const RUNDUM: [(i64, i64); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
        // (near: a place of the town within a metre of the wall lies under its paving and goes down as well, or the slope stood before the
        // wall as a wedge; not where a meadow lies next to it, that would sink with it)
        let p = if p == 0 && !wiese(hier) && !RUNDUM.iter().any(|d| wiese(art(x + d.0 * s, z + d.1 * s))) { 1 } else { p };
        if p > 0 {
            for (dx, dz) in RUNDUM {
                let t = tief(art(x + dx * p, z + dz * p), x + dx * p, z + dz * p);
                if t <= -1.0 {
                    return t;
                }
            }
        }
        // (the portals' earth is the valley's, but for a road of the town that ends on it)
        if RUNDUM.iter().chain([&(0, 0)]).all(|d| tief(art(x + d.0 * s, z + d.1 * s), x + d.0 * s, z + d.1 * s) > -0.1) && w.portale.iter().any(|p| (x as f64 - p.x).abs() < 20.0 && (z as f64 - p.z) * p.hin <= 0.0 && (z as f64 - p.z).abs() < 44.0) {
            return 0.0;
        }
        let mut m = eigen;
        // (the ballast lies at the line's height, before the tunnel a metre under the ground beside it: down to it, every sample whose
        // slope would reach over it)
        let (fx, fz) = (x as f64, z as f64);
        if (fx + 800.0).abs() < 60.0 && fz < 260.0 && Werk::offen(fz) {
            let (neben, oben) = w.stadtbett(fx, fz);
            if neben < s as f64 {
                m = m.min(oben - 0.12 - w.g.hoehe(fx, fz));
            }
        }
        // (a road's edge lies somewhere between two samples: the one on the meadow goes down too; a pavement's edge is level with it)
        let mut rundum = f64::MAX;
        for (dx, dz) in RUNDUM {
            let t = tief(art(x + dx * s, z + dz * s), x + dx * s, z + dz * s);
            rundum = rundum.min(t);
        }
        if s == 1 && wiese(hier) {
            // (up to the kerb, up to the pavement)
            m = m.min(if rundum < -0.01 { -0.01 } else { 0.0 });
        } else if rundum <= -0.2 {
            m = m.min(-0.19);
        } else if rundum < -0.01 && eigen == 0.0 {
            m = m.min(-0.03);
        }
        // (coarser far away: it must not bend up through a pavement between two samples)
        if s > 1 && (eigen < 0.0 || rundum < 0.0) {
            m -= 0.05 * s as f64;
        }
        m + KNAPP
    }

    /// where the herbs grow, metre by metre from -HALB on, and how many a side: on the land the picture shows and on the park's lawn
    pub fn maske(&self) -> (usize, Vec<[u8; 2]>) {
        let n = 2 * (N - 1) + 1;
        let mut aus = Vec::with_capacity(n * n);
        for k in 0..n {
            let (a, b) = (&self.kraut[(k / 2) * N..(k / 2 + 1) * N], &self.kraut[k.div_ceil(2) * N..(k.div_ceil(2) + 1) * N]);
            for i in 0..n {
                let (l, r) = (i / 2, i.div_ceil(2));
                aus.push([((a[l] as u32 + a[r] as u32 + b[l] as u32 + b[r] as u32 + 2) / 4) as u8, 0]);
            }
        }
        for q in &ZELLEN {
            let von = |v: f64| clamp(v + HALB, 0.0, 2.0 * HALB) as usize;
            for k in von(q[1])..=von(q[3]) {
                for i in von(q[0])..=von(q[2]) {
                    let (x, z) = (i as f64 - HALB, k as f64 - HALB);
                    if matches!(self.werk.fein(x, z), Some(GEBAUT | FAHRBAHN | BAHN | SCHLOSS)) || Werk::teich(x, z) && self.werk.stadt(x, z) == Some(FLUSS) {
                        aus[k * n + i][0] = 0;
                    }
                }
            }
        }
        (n, aus)
    }

    /// the lowest and the highest of its heights
    pub fn tiefste_hoechste(&self) -> [f64; 2] {
        let (a, b) = self.b.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v.h), b.max(v.h)));
        [a as f64, b as f64]
    }

    /// the ground's triangles as a shape; in the cells their own ground counts (the earth over the tunnel's mouth is the valley's)
    fn bodennetz(&self) -> Option<Shape> {
        let w = &self.werk;
        let mut h: Vec<f32> = self.b.iter().map(|b| b.h).collect();
        for k in 0..N {
            for i in 0..N {
                let (x, z) = (stelle(i), stelle(k));
                if ZELLEN.iter().any(|q| vom_kasten(q, x, z) < -0.5) && !w.portale.iter().any(|p| (x - p.x).abs() < 20.0 && (z - p.z) * p.hin < 0.0 && (z - p.z).abs() < 44.0) {
                    // (over the tunnel nothing of the town carries: there it stays where it is, up to the town's own ground beside it)
                    if (x + 800.0).abs() < 60.0 && [-RASTER, 0.0, RASTER].iter().any(|d| w.ueber_tunnel(x + d, z)) {
                        continue;
                    }
                    // (the castle's forecourt lies metres below the hill it is cut into: out of its way, the samples beside it too)
                    let schloss = (x - 410.0).abs() < 60.0 && (z + 345.0).abs() < 50.0 && (-1..=1).any(|a| (-1..=1).any(|b| w.fein(x + a as f64 * RASTER, z + b as f64 * RASTER) == Some(SCHLOSS)));
                    h[k * N + i] -= if schloss { 9.0 } else if Werk::teich(x, z) { 4.0 } else { 0.6 };
                    // (and under the ballast, wherever that lies)
                    let (neben, oben) = w.stadtbett(x, z);
                    if neben < RASTER && z < 260.0 && Werk::offen(z) {
                        h[k * N + i] = h[k * N + i].min((oben - 0.5) as f32);
                    }
                }
            }
        }
        TriMesh::from_heights(N, N, RASTER, h).ok().map(Shape::mesh)
    }

    /// what lies on the ground in bands: the roads, the railway's ballast, the river outside the town.  Each a strip of rows of `breit` points
    pub fn baender(&self) -> Vec<Band> {
        let w = &self.werk;
        let mut aus = Vec::new();
        // ---- the roads: the surface as the town's streets have it, shoulders that run out on the ground.  Into the cells they go on for a
        // few metres under the town's own
        for weg in w.wege.iter().filter(|w| w.art == Wegart::Strasse) {
            let p = &weg.punkte;
            let da = |q: P| ZELLEN.iter().all(|k| vom_kasten(k, q[0], q[1]) > -5.0);
            let mut band = Band { stoff: Bandstoff::Kies, breit: 9, punkte: Vec::new() };
            let mut s = 0.0;
            for i in 0..p.len() {
                if i > 0 {
                    s += laenge(p[i - 1], p[i]);
                }
                if !da(p[i]) {
                    if band.punkte.len() > band.breit {
                        aus.push(core::mem::replace(&mut band, Band { stoff: Bandstoff::Kies, breit: 9, punkte: Vec::new() }));
                    }
                    band.punkte.clear();
                    continue;
                }
                let (a, b) = (p[i.saturating_sub(1)], p[(i + 1).min(p.len() - 1)]);
                let l = laenge(a, b);
                let (dx, dz) = ((b[0] - a[0]) / l, (b[1] - a[1]) / l);
                let b = weg.halb;
                for (k, v) in [-b - 2.2, -b - 0.8, -b, -0.5 * b, 0.0, 0.5 * b, b, b + 0.8, b + 2.2].into_iter().enumerate() {
                    // (its edge is no line)
                    let v = if k.abs_diff(4) >= 3 { v + 0.45 * (rausch(s + 100.0 * k as f64, weg.halb * 40.0, 4.0, 591) - 0.5) } else { v };
                    let (x, z) = (p[i][0] - dz * v, p[i][1] + dx * v);
                    let innen = ZELLEN.iter().any(|k| vom_kasten(k, x, z) < 0.0);
                    // (before the gate of the Gut it comes up to the paving there)
                    let tief = FAHRBAHN_TIEF * clamp((laenge(p[i], TOR) - 0.5) / 7.0, 0.0, 1.0);
                    let fahrbahn = w.g.hoehe(x, z) - tief - if innen { 0.015 } else { 0.0 };
                    let y = match k {
                        0 | 8 => self.hoehe(x, z) - 0.10,
                        1 | 7 => (self.hoehe(x, z) + 0.015).max(fahrbahn),
                        2 | 6 if !innen => fahrbahn.max(self.hoehe(x, z) + 0.01),
                        _ => fahrbahn,
                    };
                    band.punkte.push((Vec3::new(x, if innen { y.min(fahrbahn) } else { y }, z), [v, s]));
                }
            }
            if band.punkte.len() > band.breit {
                aus.push(band);
            }
        }
        // ---- the ballast: from the town's edges into the tunnels
        let [nord, sued] = PORTAL_Z.map(|p| p.0);
        for (von, bis) in [(nord - PORTAL_TIEF - 0.5, -404.0), (ZELLEN[0][3] - 1.0, sued + PORTAL_TIEF + 0.5)] {
            let n = ((bis - von) / 2.0) as usize + 1;
            let mut band = Band { stoff: Bandstoff::Schotter, breit: 9, punkte: Vec::new() };
            for i in 0..=n {
                let z = mische(von, bis, i as f64 / n as f64);
                let innen = z < ZELLEN[0][3] && z > -411.0;
                let tunnel = z < nord || z > sued;
                for (k, v) in [6.2, 5.3, SCHOTTER, 2.5, 0.0, -2.5, -SCHOTTER, -5.3, -6.2].into_iter().enumerate() {
                    let v = if tunnel { v.clamp(-3.4, 5.5) } else if k.abs_diff(4) >= 3 { v + 0.16 * (rausch(z + 60.0 * k as f64, 7.0, 3.0, 592) - 0.5) } else { v };
                    let (gx, gy) = w.gleis(z);
                    let (x, bett) = (gx + v, gy - if innen { 0.015 } else { 0.0 });
                    let y = match k {
                        _ if tunnel || innen => bett,
                        0 | 8 => self.hoehe(x, z) - 0.12,
                        1 | 7 => (bett - 0.07).max(self.hoehe(x, z) + 0.02),
                        _ => bett,
                    };
                    band.punkte.push((Vec3::new(x, y, z), [v, z]));
                }
            }
            aus.push(band);
        }
        // ---- the river: level across, on to where nobody sees it any more
        let [ua, ub] = w.g.stadtufer;
        for (von, bis) in [(-9000.0, 9000.0)] {
            let mut band = Band { stoff: Bandstoff::Fluss, breit: 5, punkte: Vec::new() };
            let mut z = von;
            loop {
                let (x, halb, schraeg) = w.fluss(z);
                let l = sqrt(1.0 + schraeg * schraeg);
                let y = w.g.wasser(z);
                let nah = z.abs() <= HALB;
                // (in the town it lies between the quay walls and in the mill's race: under everything that is not a bed)
                let (links, rechts) = if z > 0.0 && z < 232.0 { ((x + 22.0) / l, halb + 3.5) } else { (halb + if nah { 3.5 } else { 6.0 }, halb + if nah { 3.5 } else { 6.0 }) };
                for v in [rechts, 0.5 * rechts, 0.0, -0.5 * links, -links] {
                    band.punkte.push((Vec3::new(x + v * l, y, z), [v, z]));
                }
                if z >= bis {
                    break;
                }
                // (its corners are the plan's: a row on each of them)
                let schritt = if nah { 16.0 } else { 64.0 };
                let ecke = KALME.iter().map(|p| p.0[1]).chain([-HALB, HALB, ua, ub, 0.0, 0.5, 231.5, 232.0]).filter(|e| *e > z + 1e-6).fold(bis, f64::min);
                z = (z + schritt).min(ecke).min(bis);
            }
            aus.push(band);
        }
        aus
    }

    /// the collision of the valley -> its ground
    pub fn koerper(&self, sim: &mut Simulation) -> Option<BodyId> {
        let w = &self.werk;
        let mut form = self.netz.lock().clone();
        if form.is_none() {
            form = self.bodennetz();
            *self.netz.lock() = form.clone();
        }
        let boden = form.and_then(|f| sim.add(RigidBody::fixed(f, Iso::at(Vec3::new(-HALB, 0.0, -HALB))).with_layers(EBENE_WELT, u32::MAX)).ok());
        // ---- the roads and the ballast on it
        let (mut pos, mut idx) = (Vec::new(), Vec::new());
        for b in self.baender().iter().filter(|b| b.stoff != Bandstoff::Fluss) {
            let (n, o) = (b.breit as u32, pos.len() as u32);
            pos.extend(b.punkte.iter().map(|p| [p.0.x as f32, p.0.y as f32, p.0.z as f32]));
            for i in 0..(b.punkte.len() / b.breit) as u32 - 1 {
                for k in 0..n - 1 {
                    let (a, b, c, d) = (o + i * n + k, o + i * n + k + 1, o + (i + 1) * n + k, o + (i + 1) * n + k + 1);
                    idx.extend([a, b, c, b, d, c]);
                }
            }
        }
        crate::welt::statisch(sim, &pos, &idx);
        // ---- the trunks: one net of square posts
        let (mut pos, mut idx) = (Vec::new(), Vec::new());
        for g in &self.gewaechse {
            let r = g.art.stamm() * g.gross;
            if r > 0.0 {
                pfosten(&mut pos, &mut idx, g.ort, r, match g.art { Art::Heuhaufen => 1.3 * g.gross, Art::Garben => 1.8 * g.gross, _ => 3.0 });
            }
        }
        crate::welt::statisch(sim, &pos, &idx);
        // ---- the river: nobody wades in it
        let (mut pos, mut idx) = (Vec::new(), Vec::new());
        let [ua, ub] = w.g.stadtufer;
        for (von, bis) in [(-HALB, ua), (ub, HALB)] {
            for seite in [-1.0, 1.0] {
                let n = ((bis - von) / 8.0) as usize + 1;
                let mut alt: Option<[Vec3; 2]> = None;
                for i in 0..=n {
                    let z = mische(von, bis, i as f64 / n as f64);
                    let (x, halb, schraeg) = w.fluss(z);
                    let q = x + seite * (halb - 1.3) * sqrt(1.0 + schraeg * schraeg);
                    let y = w.g.wasser(z);
                    let hier = [Vec3::new(q, y - 2.5, z), Vec3::new(q, y + 3.0, z)];
                    if let Some(a) = alt {
                        wand(&mut pos, &mut idx, a, hier);
                    }
                    alt = Some(hier);
                }
            }
        }
        // ---- the world's border in the thicket
        let e = [[-GRENZE, -GRENZE], [GRENZE, -GRENZE], [GRENZE, GRENZE], [-GRENZE, GRENZE]];
        for k in 0..4 {
            let (a, b) = (e[k], e[(k + 1) % 4]);
            for i in 0..50 {
                let p = [i, i + 1].map(|i| [mische(a[0], b[0], i as f64 / 50.0), mische(a[1], b[1], i as f64 / 50.0)]);
                let q = p.map(|p| { let y = self.hoehe(p[0], p[1]); [Vec3::new(p[0], y - 12.0, p[1]), Vec3::new(p[0], y + 14.0, p[1])] });
                wand(&mut pos, &mut idx, q[0], q[1]);
            }
        }
        crate::welt::statisch(sim, &pos, &idx);
        // ---- the tunnels' mouths: the wall with its wings, the lining, the dark
        for p in &w.portale {
            for (lo, hi) in portal_koerper(p) {
                crate::welt::kiste(sim, lo, hi);
            }
        }
        boden
    }
}

/// a strip that lies on the ground
pub struct Band {
    pub stoff: Bandstoff,
    /// points a row; each its place, how far across and along it lies (m)
    pub breit: usize,
    pub punkte: Vec<(Vec3, [f64; 2])>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bandstoff {
    Kies,
    Schotter,
    Fluss,
}

/// a tunnel's mouth as boxes: the wall beside and over the opening, its wings in steps, the dark behind
pub fn portal_koerper(p: &Portal) -> Vec<(Vec3, Vec3)> {
    let mut v = Vec::new();
    // (behind the wall's face: from its thickness to 0)
    let mut kiste = |x0: f64, x1: f64, y0: f64, y1: f64, t0: f64, t1: f64| {
        let (a, b) = (p.z - p.hin * t0, p.z - p.hin * t1);
        v.push((Vec3::new(p.x + x0, p.y + y0, a.min(b)), Vec3::new(p.x + x1, p.y + y1, a.max(b))));
    };
    for s in [-1.0, 1.0] {
        let q = |a: f64, b: f64| if s < 0.0 { (-b, -a) } else { (a, b) };
        let (a, b) = q(4.4, PORTAL_HALB);
        kiste(a, b, -1.0, PORTAL_HOCH + 0.9, 0.0, PORTAL_DICK);
        for i in 0..5 {
            let (a, b) = q(PORTAL_HALB + 1.7 * i as f64, PORTAL_HALB + 1.7 * (i + 1) as f64);
            kiste(a, b, -1.0, PORTAL_HOCH + 0.4 - 0.8 * (i + 1) as f64, 0.0, PORTAL_DICK);
        }
        let (a, b) = q(4.4, 5.4);
        kiste(a, b, -1.0, PORTAL_HOCH - 0.3, PORTAL_DICK, PORTAL_TIEF + 0.4);
    }
    kiste(-4.4, 4.4, 6.2, PORTAL_HOCH + 0.9, 0.0, PORTAL_DICK);
    kiste(-4.4, 4.4, 6.2, PORTAL_HOCH + 0.05, PORTAL_DICK, PORTAL_TIEF + 3.0);
    kiste(-5.4, 5.4, -1.0, PORTAL_HOCH - 0.3, PORTAL_TIEF, PORTAL_TIEF + 0.4);
    v
}

fn pfosten(pos: &mut Vec<[f32; 3]>, idx: &mut Vec<u32>, o: Vec3, r: f64, hoch: f64) {
    let k = pos.len() as u32;
    for y in [-0.4, hoch] {
        for (a, b) in [(-r, -r), (r, -r), (r, r), (-r, r)] {
            pos.push([(o.x + a) as f32, (o.y + y) as f32, (o.z + b) as f32]);
        }
    }
    for i in 0..4 {
        let (a, b) = (k + i, k + (i + 1) % 4);
        idx.extend([a, a + 4, b, b, a + 4, b + 4]);
    }
}

/// an upright face from one place to the next, seen from both sides
fn wand(pos: &mut Vec<[f32; 3]>, idx: &mut Vec<u32>, a: [Vec3; 2], b: [Vec3; 2]) {
    let k = pos.len() as u32;
    pos.extend([a[0], a[1], b[0], b[1]].map(|p| [p.x as f32, p.y as f32, p.z as f32]));
    idx.extend([k, k + 1, k + 2, k + 2, k + 1, k + 3, k, k + 2, k + 1, k + 2, k + 3, k + 1]);
}

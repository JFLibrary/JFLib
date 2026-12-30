// bild_land/haeuser/farben -- the colours of a place: one picture of 2048 small fields (FARBEN), each a colour that is a little uneven along its
// length.  Everything that is not a window takes its colour from there; what a wall or a roof is made of is a finer pattern on top of it (the
// materials' details: stoffe.rs).  So a whole town is a few materials.
//
//   Fach       one of the fields: `an` says where a wall's metres lie in it
//   wand, dach, extra   the fields' numbers and their colours (sRGB)

use game2_core::munster::wurf;
use landstrich::typen::Fassade;

/// the picture's side; a field is SPALTE x 4 texels
pub const N: usize = 1024;
pub const SPALTEN: usize = 8;
pub const REIHEN: usize = 256;
/// metres the whole picture covers: a field is 192 m long and 6 m high (4.5 of them are used)
pub const WEIT: f32 = 1536.0;
/// so high a piece of a wall or a roof may be at most
pub const HOCH: f32 = 4.5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fach(pub u8, pub u8);

impl Fach {
    /// the place of (along, up) in metres (up: 0 .. HOCH) in the picture
    #[inline]
    pub fn an(self, u: f32, v: f32) -> [f32; 2] {
        // (long walls begin anew)
        let u = u - (u / 170.0) as i32 as f32 * 170.0;
        let u = if u < 0.0 { u + 170.0 } else { u };
        [self.0 as f32 / SPALTEN as f32 + (u + 11.0) / WEIT, (self.1 as f32 + 0.875) / REIHEN as f32 - v / WEIT]
    }

    /// its middle, for what is only a colour
    #[inline]
    pub fn mitte(self, u: f32) -> [f32; 2] {
        let u = u - (u / 170.0) as i32 as f32 * 170.0;
        let u = if u < 0.0 { u + 170.0 } else { u };
        [self.0 as f32 / SPALTEN as f32 + (u + 11.0) / WEIT, (self.1 as f32 + 0.5) / REIHEN as f32]
    }
}

pub const fn nr(f: Fassade) -> u8 {
    f as u8
}

/// a wall: `hell` 0 .. 3 lighter and darker neighbours of one colour
pub fn wand(f: Fassade, farbe: u8, hell: u32) -> Fach {
    Fach((hell & 3) as u8, nr(f) * 16 + (farbe & 15))
}

/// the same wall with its windows as one sees it from afar, all in one
pub fn wand_fern(f: Fassade, farbe: u8, fenster: bool) -> Fach {
    Fach(if fenster { 4 } else { 5 }, nr(f) * 16 + (farbe & 15))
}

/// what is left of a wall, near and far: its panes gone, grey with dust or black with soot
pub fn wand_ruine(f: Fassade, farbe: u8, brand: bool) -> Fach {
    Fach(6 + u8::from(brand), nr(f) * 16 + (farbe & 15))
}

/// a place in the picture that is a wall's (`wand`, `wand_fern`) -> the same place on what is left of that wall
pub fn verdreckt([u, v]: [f32; 2], brand: bool) -> Option<[f32; 2]> {
    let (r, s) = ((v * REIHEN as f32) as i32, (u * SPALTEN as f32) as i32);
    ((0..DACH as i32).contains(&r) && (0..6).contains(&s)).then(|| [u + (6 + i32::from(brand) - s) as f32 / SPALTEN as f32, v])
}

const DACH: u8 = 192;
/// (5 rows)
const BAUM: u8 = 248;
const EXTRA: u8 = 208;

pub fn dach(farbe: u8, hell: u32) -> Fach {
    Fach((hell & 7) as u8, DACH + (farbe & 15))
}

/// a roof's field: what such a roof is made of
pub fn dachstoff(f: Fach) -> Option<crate::bild_land::Stoff> {
    (f.1 >= DACH && f.1 < EXTRA).then(|| if f.1 - DACH < 8 { super::stoffe::BIBER } else { super::stoffe::FALZ })
}

macro_rules! extra {
    ($($name:ident = $n:expr, $c:expr;)*) => {
        $(pub const $name: Fach = Fach($n % 8, EXTRA + $n / 8);)*
        const EXTRAS: &[(usize, [f64; 3])] = &[$(($n, $c)),*];
    };
}

extra! {
    WEISS = 0, [0.90, 0.90, 0.88];
    STEIN_HELL = 1, [0.75, 0.73, 0.69];
    STEIN = 2, [0.60, 0.585, 0.555];
    SOCKEL = 3, [0.46, 0.45, 0.43];
    BETON = 4, [0.64, 0.64, 0.62];
    BETON_DUNKEL = 5, [0.42, 0.42, 0.41];
    KIES = 6, [0.52, 0.51, 0.49];
    BITUMEN = 7, [0.27, 0.27, 0.28];
    HOLZ_DUNKEL = 8, [0.24, 0.17, 0.12];
    HOLZ = 9, [0.45, 0.33, 0.22];
    HOLZ_GRAU = 10, [0.47, 0.44, 0.40];
    HOLZ_HELL = 11, [0.66, 0.52, 0.36];
    STAHL = 12, [0.46, 0.49, 0.52];
    STAHL_DUNKEL = 13, [0.18, 0.19, 0.20];
    STAHL_HELL = 14, [0.74, 0.76, 0.78];
    ROST = 15, [0.42, 0.26, 0.18];
    KUPFER = 16, [0.45, 0.56, 0.51];
    GOLD = 17, [0.80, 0.64, 0.30];
    GLAS = 18, [0.15, 0.19, 0.22];
    GLAS_HELL = 19, [0.52, 0.62, 0.62];
    ROT = 20, [0.62, 0.15, 0.12];
    BLAU = 21, [0.17, 0.28, 0.46];
    GRUEN = 22, [0.17, 0.34, 0.22];
    GELB = 23, [0.84, 0.66, 0.18];
    ORANGE = 24, [0.80, 0.42, 0.14];
    SCHWARZ = 25, [0.10, 0.10, 0.11];
    GRAU = 26, [0.55, 0.56, 0.57];
    SILBER = 27, [0.68, 0.69, 0.70];
    BEIGE = 28, [0.74, 0.68, 0.56];
    WEINROT = 29, [0.38, 0.12, 0.13];
    TON = 30, [0.62, 0.465, 0.385];
    SOLAR = 31, [0.09, 0.12, 0.20];
    KAMIN = 32, [0.47, 0.29, 0.23];
    ZINK = 33, [0.58, 0.61, 0.63];
    ERDREICH = 34, [0.43, 0.36, 0.28];
    GRASNARBE = 35, [0.36, 0.38, 0.24];
    STROH = 36, [0.76, 0.66, 0.40];
    REIFEN = 37, [0.12, 0.12, 0.12];
    SCHUTT_HELL = 38, [0.615, 0.585, 0.535];
    MARKISE = 39, [0.64, 0.28, 0.23];
    STOFF_HELL = 40, [0.86, 0.82, 0.72];
    TUER_BRAUN = 41, [0.36, 0.23, 0.15];
    TUER_GRUEN = 42, [0.20, 0.30, 0.24];
    TUER_BLAU = 43, [0.22, 0.30, 0.40];
    TUER_ROT = 45, [0.44, 0.17, 0.14];
    BRONZE = 48, [0.30, 0.32, 0.26];
    FELS = 49, [0.52, 0.50, 0.47];
    SAND_SACK = 50, [0.62, 0.55, 0.40];
    LICHT = 51, [0.96, 0.92, 0.80];
    WASSER = 52, [0.17, 0.26, 0.29];
    RUSS = 54, [0.16, 0.15, 0.14];
    SCHUTT = 55, [0.50, 0.46, 0.41];
    HECKE = 56, [0.25, 0.34, 0.16];
    TARN = 57, [0.33, 0.36, 0.26];
    LEHM = 58, [0.46, 0.405, 0.325];
    SEGELTUCH = 59, [0.70, 0.655, 0.56];
    VERBLICHEN = 60, [0.685, 0.475, 0.315];
    ZIEGEL_STAUB = 61, [0.485, 0.375, 0.330];
    PUTZ_STAUB = 62, [0.655, 0.620, 0.555];
    VERKOHLT = 63, [0.125, 0.115, 0.110];
    SCHERBE = 89, [0.36, 0.42, 0.42];
    DAEMMUNG = 88, [0.565, 0.505, 0.360];
}

/// the colours of rooms (innen.rs), each a field that runs from dark to bright along its length: a face takes its light from its corners
pub mod raum {
    pub const GIPS: u8 = 0;
    pub const CREME: u8 = 1;
    pub const LIND: u8 = 2;
    pub const HIMMEL: u8 = 3;
    pub const OCKER: u8 = 4;
    pub const ROSE: u8 = 5;
    pub const SALBEI: u8 = 6;
    pub const NUSS: u8 = 7;
    pub const KACHEL: u8 = 8;
    pub const LACHS: u8 = 9;
    pub const BALKEN: u8 = 10;
    pub const DIELE: u8 = 11;
    pub const ZIEGEL: u8 = 12;
    pub const MOERTEL: u8 = 13;
    pub const BETON: u8 = 14;
    pub const STAHL: u8 = 15;
    pub const TAUBE: u8 = 16;
    pub const GELB: u8 = 17;
    pub const RUSS: u8 = 18;
    pub const LINO_ROT: u8 = 19;
    // (20: green linoleum, not laid anywhere)
    pub const BUCHE: u8 = 21;
    pub const STOFF_ROT: u8 = 22;
    pub const STOFF_BLAU: u8 = 23;
}

const RAUM_AB: usize = 64;
const RAEUME: [[f64; 3]; 24] = [
    [0.78, 0.77, 0.73], [0.79, 0.74, 0.63], [0.68, 0.70, 0.60], [0.64, 0.69, 0.71], [0.72, 0.62, 0.47], [0.73, 0.63, 0.59], [0.50, 0.54, 0.47], [0.43, 0.35, 0.28],
    [0.78, 0.80, 0.79], [0.73, 0.58, 0.49], [0.36, 0.29, 0.22], [0.52, 0.41, 0.30], [0.50, 0.36, 0.30], [0.59, 0.56, 0.51], [0.57, 0.57, 0.55], [0.42, 0.45, 0.47],
    [0.55, 0.58, 0.61], [0.76, 0.69, 0.50], [0.17, 0.155, 0.14], [0.42, 0.29, 0.24], [0.40, 0.43, 0.38], [0.66, 0.54, 0.40], [0.46, 0.24, 0.21], [0.29, 0.34, 0.43],
];

/// what lies on floors, each in four lights (a pattern needs the whole field): boards, beech, tiles, linoleum, concrete
const BELAG_AB: usize = 96;
const BELAEGE: [u8; 5] = [raum::DIELE, raum::BUCHE, raum::KACHEL, raum::LINO_ROT, raum::BETON];

pub fn belag(k: usize, hell: f32) -> Fach {
    let n = BELAG_AB + (k % BELAEGE.len()) * 4 + ((hell * 3.99) as usize).min(3);
    Fach((n % 8) as u8, EXTRA + (n / 8) as u8)
}

/// a room's colour in a light of 0 .. 1
pub fn innen(k: u8, hell: f32) -> [f32; 2] {
    let n = RAUM_AB + k as usize % RAEUME.len();
    let t = hell.clamp(0.0, 1.0);
    [((n % 8) as f32 + 0.03 + 0.94 * t) / SPALTEN as f32, (EXTRA as f32 + (n / 8) as f32 + 0.5) / REIHEN as f32]
}

/// (the map from above) a flat roof's gravel, its bitumen
pub const DACH_KIES: [f64; 3] = [0.52, 0.51, 0.49];
pub const DACH_BITUMEN: [f64; 3] = [0.27, 0.27, 0.28];

/// how a wall looks: sRGB
pub fn wandfarbe(f: Fassade, farbe: u8) -> [f64; 3] {
    let k = (farbe & 15) as usize;
    const PUTZ: [[f64; 3]; 16] = [
        [0.876, 0.869, 0.832], [0.851, 0.829, 0.770], [0.897, 0.890, 0.875], [0.797, 0.789, 0.760],
        [0.810, 0.750, 0.639], [0.762, 0.644, 0.473], [0.815, 0.696, 0.578], [0.768, 0.650, 0.598],
        [0.654, 0.484, 0.410], [0.662, 0.692, 0.596], [0.662, 0.706, 0.729], [0.562, 0.607, 0.636],
        [0.849, 0.797, 0.634], [0.700, 0.670, 0.619], [0.707, 0.581, 0.544], [0.602, 0.625, 0.565],
    ];
    const BACKSTEIN: [[f64; 3]; 8] = [
        [0.522, 0.314, 0.258], [0.571, 0.363, 0.291], [0.466, 0.282, 0.234], [0.602, 0.402, 0.314],
        [0.439, 0.271, 0.239], [0.556, 0.372, 0.324], [0.674, 0.554, 0.418], [0.508, 0.340, 0.276],
    ];
    const KLINKER: [[f64; 3]; 8] = [
        [0.440, 0.264, 0.230], [0.397, 0.271, 0.246], [0.342, 0.258, 0.250], [0.491, 0.306, 0.256],
        [0.517, 0.366, 0.299], [0.422, 0.321, 0.288], [0.677, 0.610, 0.509], [0.376, 0.309, 0.301],
    ];
    const SANDSTEIN: [[f64; 3]; 4] = [
        [0.718, 0.650, 0.523], [0.664, 0.553, 0.460], [0.654, 0.620, 0.543], [0.612, 0.476, 0.416],
    ];
    const BRUCHSTEIN: [[f64; 3]; 4] = [[0.55, 0.52, 0.46], [0.60, 0.55, 0.45], [0.50, 0.49, 0.47], [0.57, 0.48, 0.41]];
    const HOLZ: [[f64; 3]; 8] = [[0.40, 0.29, 0.19], [0.33, 0.22, 0.15], [0.52, 0.41, 0.28], [0.47, 0.43, 0.38], [0.38, 0.17, 0.13], [0.30, 0.25, 0.20], [0.58, 0.48, 0.35], [0.36, 0.36, 0.32]];
    const PLATTE: [[f64; 3]; 8] = [[0.74, 0.73, 0.70], [0.70, 0.68, 0.62], [0.78, 0.74, 0.64], [0.66, 0.68, 0.69], [0.76, 0.69, 0.58], [0.71, 0.73, 0.67], [0.79, 0.78, 0.75], [0.68, 0.62, 0.56]];
    const BLECH: [[f64; 3]; 8] = [[0.72, 0.74, 0.75], [0.78, 0.78, 0.76], [0.55, 0.59, 0.62], [0.48, 0.55, 0.60], [0.63, 0.66, 0.60], [0.40, 0.45, 0.49], [0.76, 0.73, 0.65], [0.42, 0.50, 0.46]];
    match f {
        Fassade::Putz => PUTZ[k],
        // (between the beams)
        Fassade::Fachwerk => [[0.88, 0.86, 0.80], [0.85, 0.80, 0.69], [0.86, 0.85, 0.83], [0.82, 0.72, 0.54], [0.80, 0.77, 0.71], [0.78, 0.62, 0.50], [0.87, 0.84, 0.74], [0.62, 0.37, 0.28]][k / 2],
        Fassade::Backstein => matt(BACKSTEIN[k / 2], 0.26),
        Fassade::Klinker => matt(KLINKER[k / 2], 0.22),
        Fassade::Sandstein => matt(SANDSTEIN[k / 4], 0.15),
        Fassade::Bruchstein => BRUCHSTEIN[k / 4],
        Fassade::Holz => HOLZ[k / 2],
        Fassade::Schindeln => [[0.44, 0.40, 0.35], [0.36, 0.30, 0.25], [0.29, 0.31, 0.34], [0.52, 0.47, 0.40]][k / 4],
        Fassade::Platte => PLATTE[k / 2],
        Fassade::Beton => [[0.63, 0.63, 0.61], [0.57, 0.57, 0.55], [0.68, 0.67, 0.63], [0.52, 0.53, 0.53]][k / 4],
        Fassade::Glas => [[0.36, 0.44, 0.48], [0.30, 0.39, 0.42], [0.40, 0.46, 0.46], [0.28, 0.33, 0.38]][k / 4],
        Fassade::Blech => BLECH[k / 2],
    }
}

/// a roof (sRGB): 0 .. 7 red to brown tiles, 8 .. 15 slate, grey, sheet
pub fn dachfarbe(k: u8) -> [f64; 3] {
    const D: [[f64; 3]; 16] = [
        [0.527, 0.303, 0.245], [0.567, 0.343, 0.271], [0.491, 0.282, 0.238], [0.558, 0.370, 0.305],
        [0.452, 0.286, 0.243], [0.489, 0.345, 0.294], [0.408, 0.300, 0.264], [0.366, 0.286, 0.258],
        [0.323, 0.330, 0.352], [0.372, 0.372, 0.386], [0.453, 0.453, 0.453], [0.289, 0.289, 0.304],
        [0.509, 0.524, 0.531], [0.420, 0.442, 0.463], [0.341, 0.312, 0.305], [0.452, 0.524, 0.488],
    ];
    if k & 15 < 8 { matt(D[(k & 15) as usize], 0.20) } else { D[(k & 15) as usize] }
}

/// nearer to grey: in the sun the picture's tones make a burnt clay glow like plastic
fn matt(c: [f64; 3], t: f64) -> [f64; 3] {
    let l = 0.30 * c[0] + 0.59 * c[1] + 0.11 * c[2];
    c.map(|c| c + (l - c) * t)
}

/// so much of it in another colour, its windows dark holes
fn ruine(w: [f64; 3], f: Fassade, staub: [f64; 3], teil: f64, hell: f64) -> [f64; 3] {
    let loch = if matches!(f, Fassade::Glas | Fassade::Platte | Fassade::Beton) { 0.30 } else { 0.22 };
    core::array::from_fn(|i| { let c = (w[i] + (staub[i] - w[i]) * teil) * hell; physics::math::sqrt(c * c * (1.0 - loch) + 0.012 * loch) })
}

/// its share of glass as one sees it from afar
fn fern(w: [f64; 3], f: Fassade) -> [f64; 3] {
    let (glas, balken) = match f {
        Fassade::Glas => (0.55, 0.0),
        Fassade::Platte | Fassade::Beton => (0.24, 0.02),
        Fassade::Fachwerk => (0.13, 0.27),
        Fassade::Blech => (0.05, 0.0),
        Fassade::Holz | Fassade::Schindeln => (0.10, 0.02),
        _ => (0.17, 0.0),
    };
    let (g, b) = ([0.22, 0.25, 0.27], [0.27, 0.19, 0.14]);
    // (in the light's own numbers: that is how the eye adds them up)
    core::array::from_fn(|i| physics::math::sqrt(w[i] * w[i] * (1.0 - glas - balken) + g[i] * g[i] * glas + b[i] * b[i] * balken))
}

/// the picture: RGBA, sRGB
pub fn bild() -> alloc::vec::Vec<u8> {
    let mut p = alloc::vec![255u8; N * N * 4];
    let breit = N / SPALTEN;
    let fassaden = [Fassade::Putz, Fassade::Fachwerk, Fassade::Backstein, Fassade::Klinker, Fassade::Sandstein, Fassade::Bruchstein, Fassade::Holz, Fassade::Schindeln, Fassade::Platte, Fassade::Beton, Fassade::Glas, Fassade::Blech];
    for r in 0..REIHEN {
        for s in 0..SPALTEN {
            // (how uneven it is along its length)
            let (c, un) = if r < DACH as usize {
                let (f, k) = (fassaden[r / 16], (r % 16) as u8);
                let w = wandfarbe(f, k);
                match s {
                    0..=3 => (w.map(|c| c * [0.965, 1.0, 1.03, 0.985][s]), 0.045),
                    4 => (fern(w, f), 0.03),
                    6 => (ruine(w, f, [0.505, 0.468, 0.415], 0.42, 0.90), 0.08),
                    7 => (ruine(w, f, [0.190, 0.177, 0.164], 0.56, 0.92), 0.08),
                    _ => (w, 0.03),
                }
            } else if r < EXTRA as usize {
                (dachfarbe((r - DACH as usize) as u8).map(|c| c * [1.0, 0.93, 1.06, 0.97, 1.10, 0.90, 1.03, 0.95][s]), 0.10)
            } else {
                let n = (r - EXTRA as usize) * 8 + s;
                let baum = (r as i32 - BAUM as i32) * 8 + s as i32;
                if let Some(a) = super::baeume::ARTEN.get(baum.max(0) as usize / 2).filter(|_| baum >= 0) { (super::baeume::gestalt(*a).fern.map(|c| c * [1.04, 0.92][s & 1]), 0.05) }
                else if r == super::wand::BALKEN_REIHE as usize && s >= 4 { (super::stoffe::balkenfarbe(2 * (s as u8 - 4)), 0.08) } else { (EXTRAS.iter().find(|e| e.0 == n).map_or([0.5; 3], |e| e.1), 0.03) }
            };
            for x in 0..breit {
                // (a room's: from dark to bright)
                let raum = r >= EXTRA as usize && (RAUM_AB..RAUM_AB + RAEUME.len()).contains(&((r - EXTRA as usize) * 8 + s));
                let c = if raum { let t = ((x as f64 / breit as f64 - 0.03) / 0.94).clamp(0.0, 1.0); RAEUME[(r - EXTRA as usize) * 8 + s - RAUM_AB].map(|c| c * (0.07 + 0.93 * t)) } else { c };
                let belag = if r >= EXTRA as usize { ((r - EXTRA as usize) * 8 + s).checked_sub(BELAG_AB).filter(|b| *b < 4 * BELAEGE.len()) } else { None };
                let c = belag.map_or(c, |b| RAEUME[BELAEGE[b / 4] as usize].map(|c| c * [0.42, 0.62, 0.82, 1.0][b % 4]));
                let un = if raum { 0.0 } else { un };
                let w = |je: usize, k: u64| wurf((x / je) as i64, (r * 8 + s) as i64, k) - 0.5;
                let glatt = |je: usize, k: u64| { let t = (x % je) as f64 / je as f64; let a = wurf((x / je) as i64, (r * 8 + s) as i64, k) - 0.5; let b = wurf((x / je) as i64 + 1, (r * 8 + s) as i64, k) - 0.5; a + (b - a) * t };
                let q = 1.0 + un * (0.9 * glatt(8, 61) + 0.7 * glatt(3, 62) + 0.4 * w(1, 63));
                for y in 0..4 {
                    let i = ((r * 4 + y) * N + s * breit + x) * 4;
                    for k in 0..3 {
                        p[i + k] = ((c[k] * q).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                    }
                }
            }
        }
    }
    p
}

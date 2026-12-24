// bild_land/haeuser/fenster -- windows, doors, gates and shop fronts: how wide they stand, how they are painted.  The same painting makes the
// pictures of whole storeys (for the middle distance) and the large ones of single windows (near by), so that nothing changes when one takes
// the other's place.
//
//   Art        what kind of window a wall has; `masse` its measures as shares of a storey's bay
//   malen      a texel of a window: its colour (sRGB), how rough it is, whether it can be lit in the evening
//   TAFELN     the other pictures of the second atlas: doors, gates, shop fronts, shutters, awnings, a clock

use super::form::Bruch;
use game2_core::munster::wurf;

pub type Texel = ([f64; 3], f64, f64);

/// what kind of windows a storey has
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Art {
    /// small casements with bars: villages, old streets
    Klein,
    /// tall ones with a light at the top: 1870 .. 1914
    Hoch,
    /// broad ones of two wings: 1920 .. 1970
    Zwei,
    /// one large pane and a narrow wing, grey frames
    Modern,
    /// one band from end to end
    Band,
    /// a slab's: between joints
    Platte,
    /// the same with a loggia every other bay
    Loggia,
    /// glass all over
    Glas,
    /// tall windows of many small panes under a flat arch
    Werk,
    /// a high strip of clear sheet
    Blech,
    /// tall, round at the top
    Kirche,
    /// small and high up: stables, barns
    Stall,
    /// a tower's: slits, on top openings for the bells
    Turm,
    Ohne,
}

/// as shares of a bay and a storey: half its breadth, its lower and its upper edge; a bay's breadth (m)
#[derive(Clone, Copy, Debug)]
pub struct Masse {
    pub feld: f32,
    pub halb: f32,
    pub unten: f32,
    pub oben: f32,
}

pub fn masse(a: Art) -> Masse {
    let m = |feld, halb, unten, oben| Masse { feld, halb, unten, oben };
    match a {
        Art::Klein => m(2.2, 0.215, 0.31, 0.71),
        Art::Hoch => m(2.35, 0.235, 0.235, 0.79),
        Art::Zwei => m(2.9, 0.25, 0.33, 0.79),
        Art::Modern => m(3.0, 0.235, 0.30, 0.81),
        Art::Band => m(3.0, 0.485, 0.30, 0.77),
        Art::Platte => m(3.3, 0.27, 0.33, 0.82),
        Art::Loggia => m(3.3, 0.44, 0.05, 0.86),
        Art::Glas => m(3.0, 0.485, 0.25, 0.96),
        Art::Werk => m(4.2, 0.33, 0.24, 0.80),
        Art::Blech => m(6.0, 0.40, 0.72, 0.88),
        Art::Kirche => m(4.4, 0.17, 0.22, 0.82),
        Art::Stall => m(3.0, 0.15, 0.50, 0.70),
        Art::Turm | Art::Ohne => m(3.0, 0.0, 0.5, 0.5),
    }
}

const RAHMEN: [f64; 3] = [0.87, 0.87, 0.84];

fn misch(a: [f64; 3], b: [f64; 3], k: f64) -> [f64; 3] {
    core::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

/// glass at (x, y) of a window: dark, a little of the sky towards its top, behind it maybe a curtain
fn glas(x: f64, y: f64, vorhang: u8) -> Texel {
    let mut c = misch([0.105, 0.125, 0.145], [0.235, 0.285, 0.325], y * y);
    // (a slanting light over it)
    let s = ((x * 0.7 + y * 0.5) * 3.0 + 0.4).br();
    if s > 0.72 {
        c = misch(c, [0.36, 0.42, 0.46], 0.16);
    }
    let falten = 0.5 + 0.5 * physics::math::sin(x * 74.0);
    let stoff = misch([0.50, 0.50, 0.47], [0.62, 0.61, 0.57], falten);
    let k = match vorhang {
        // (to both sides, a valance)
        1 => if (x - 0.5).abs() > 0.27 + 0.05 * y || y > 0.90 { 0.55 } else { 0.0 },
        // (net over the lower half)
        2 => if y < 0.55 { 0.42 } else { 0.0 },
        // (a blind drawn down a third)
        3 => if y > 0.62 { 0.62 } else { 0.0 },
        _ => 0.0,
    };
    (misch(c, stoff, k), 0.10 + 0.25 * k, if vorhang == 1 || vorhang == 3 { 1.0 } else { 0.0 })
}

/// a window's texel: x to the right, y up, both 0 .. 1 over its opening
pub fn malen(a: Art, v: u8, x: f64, y: f64) -> Texel {
    let rand = |bx: f64, by: f64| x < bx || x > 1.0 - bx || y < by || y > 1.0 - by;
    let sprosse = |s: f64, halb: f64| (s).abs() < halb;
    let rahmen = |c: [f64; 3]| (c.map(|q| q * (0.96 + 0.06 * y)), 0.6, 0.0);
    match a {
        Art::Klein => {
            if rand(0.075, 0.06) || sprosse(x - 0.5, 0.045) {
                rahmen(RAHMEN)
            } else if sprosse(y - 0.36, 0.014) || sprosse(y - 0.66, 0.014) {
                rahmen([0.82, 0.82, 0.79])
            } else {
                glas(x, y, v)
            }
        }
        Art::Hoch => {
            if rand(0.065, 0.035) || sprosse(y - 0.70, 0.028) || (y < 0.70 && sprosse(x - 0.5, 0.042)) || (y > 0.70 && sprosse(x - 0.5, 0.018)) { rahmen(RAHMEN) } else { glas(x, y, v) }
        }
        Art::Zwei => {
            if rand(0.05, 0.05) || sprosse(x - 0.5, 0.032) { rahmen(RAHMEN) } else { glas(x, y, v) }
        }
        Art::Modern => {
            if rand(0.042, 0.04) || sprosse(x - 0.66, 0.026) { rahmen(if v & 1 == 0 { [0.40, 0.42, 0.44] } else { RAHMEN }) } else { glas(x, y, v) }
        }
        Art::Band => {
            if rand(0.012, 0.045) || sprosse(x - 0.5, 0.012) || sprosse(x - 0.25, 0.007) || sprosse(x - 0.75, 0.007) { rahmen([0.62, 0.64, 0.65]) } else { glas((x * 2.0).br(), y, if v == 1 { 0 } else { v }) }
        }
        Art::Platte => {
            if rand(0.04, 0.045) || sprosse(x - 0.62, 0.025) { rahmen(RAHMEN) } else { glas(x, y, v) }
        }
        Art::Loggia => {
            // (a deep opening: its parapet, behind it the door and a window)
            if y < 0.36 {
                (misch([0.60, 0.62, 0.62], [0.72, 0.66, 0.52], if v & 1 == 0 { 0.0 } else { 1.0 }), 0.8, 0.0)
            } else if y > 0.93 || rand(0.05, 0.0) {
                ([0.25, 0.25, 0.25], 0.9, 0.0)
            } else if sprosse(x - 0.42, 0.018) || sprosse(x - 0.13, 0.014) || sprosse(x - 0.86, 0.014) || y > 0.88 {
                ([0.55, 0.55, 0.54], 0.7, 0.0)
            } else {
                let g = glas(x, y * 0.7, v);
                (g.0.map(|c| c * 0.80), 0.25, g.2)
            }
        }
        Art::Glas => {
            if rand(0.014, 0.02) || sprosse(x - 0.5, 0.014) { rahmen([0.50, 0.53, 0.55]) } else {
                let g = glas((x * 2.0).br(), y, if v == 2 { 3 } else { 0 });
                (misch(g.0, [0.30, 0.40, 0.44], 0.45), 0.08, if v == 2 { 1.0 } else { 0.0 })
            }
        }
        Art::Werk => {
            let (p, q) = ((x * 5.0).br(), (y * 7.0).br());
            if rand(0.03, 0.02) || !(0.07..=0.93).contains(&p) || !(0.07..=0.93).contains(&q) {
                rahmen([0.42, 0.45, 0.45])
            } else {
                let g = glas(x, y, 0);
                let w = wurf((x * 5.0) as i64, (y * 7.0) as i64, 71 + v as u64);
                (misch(g.0, [0.42, 0.47, 0.46], 0.5 * w), 0.2, 0.0)
            }
        }
        Art::Blech => {
            if sprosse((x * 6.0).br(), 0.05) { rahmen([0.60, 0.62, 0.62]) } else { ([0.50, 0.56, 0.56], 0.35, 0.0) }
        }
        Art::Kirche => {
            let (p, q) = ((x * 6.0 + y * 14.0).br(), (x * 6.0 - y * 14.0 + 20.0).br());
            if rand(0.06, 0.02) || sprosse(x - 0.5, 0.03) || sprosse(y - 0.33, 0.012) || sprosse(y - 0.62, 0.012) {
                rahmen([0.56, 0.53, 0.47])
            } else if p < 0.10 || q < 0.10 {
                ([0.10, 0.10, 0.10], 0.6, 0.0)
            } else {
                let w = wurf((x * 6.0 + y * 14.0) as i64, (x * 6.0 - y * 14.0 + 20.0) as i64, 72);
                (misch([0.20, 0.23, 0.27], [[0.34, 0.24, 0.20], [0.20, 0.30, 0.38], [0.30, 0.33, 0.22], [0.36, 0.33, 0.24]][(w * 4.0) as usize & 3], 0.45), 0.22, 0.0)
            }
        }
        Art::Stall => {
            if rand(0.08, 0.10) || sprosse(x - 0.34, 0.03) || sprosse(x - 0.67, 0.03) || sprosse(y - 0.5, 0.05) { rahmen([0.50, 0.47, 0.42]) } else { ([0.17, 0.19, 0.20], 0.3, 0.0) }
        }
        Art::Turm | Art::Ohne => ([0.3; 3], 0.9, 0.0),
    }
}

/// a picture of the second atlas: column, row, columns wide (each 128 texels)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tafel(pub u8, pub u8, pub u8);

impl Tafel {
    /// (0 .. 1, 0 .. 1 up) of it in the atlas
    #[inline]
    pub fn an(self, x: f32, y: f32) -> [f32; 2] {
        const R: f32 = 0.6 / 128.0;
        let b = self.2 as f32;
        [(self.0 as f32 + (R + x * (1.0 - 2.0 * R / b)) * b) / 8.0, (self.1 as f32 + 1.0 - R - y * (1.0 - 2.0 * R)) / 8.0]
    }
}

pub const T_BRIEFKASTEN: Tafel = Tafel(0, 0, 1);
pub const T_KABEL: Tafel = Tafel(1, 0, 1);
pub const T_KLINGEL: Tafel = Tafel(2, 0, 1);
pub const T_GITTER: Tafel = Tafel(3, 0, 1);
pub const T_AUSHANG: Tafel = Tafel(4, 0, 1);
pub const T_LUFT: Tafel = Tafel(5, 0, 1);
pub const T_ZAEHLER: Tafel = Tafel(6, 0, 1);
pub const T_NUMMER: Tafel = Tafel(7, 0, 1);
pub const T_KIRCHTUER: Tafel = Tafel(6, 1, 1);
pub const T_SCHEUNE: [Tafel; 4] = [Tafel(4, 3, 1), Tafel(5, 3, 1), Tafel(6, 3, 1), Tafel(7, 3, 1)];
pub const T_GARAGE: [Tafel; 4] = [Tafel(0, 4, 1), Tafel(1, 4, 1), Tafel(2, 4, 1), Tafel(3, 4, 1)];
pub const T_ROLLTOR: [Tafel; 4] = [Tafel(4, 4, 1), Tafel(5, 4, 1), Tafel(6, 4, 1), Tafel(7, 4, 1)];
pub const T_MARKISE: [Tafel; 3] = [Tafel(4, 5, 1), Tafel(5, 5, 1), Tafel(6, 5, 1)];
pub const T_ROLLO: [Tafel; 4] = [Tafel(0, 5, 1), Tafel(1, 5, 1), Tafel(2, 5, 1), Tafel(3, 5, 1)];
pub const T_UHR: Tafel = Tafel(7, 5, 1);
pub const T_SOLAR: Tafel = Tafel(0, 6, 1);
pub const T_LUEFTER: Tafel = Tafel(2, 6, 1);
pub const T_GRAB: Tafel = Tafel(4, 6, 1);
pub const T_AUTOGLAS: Tafel = Tafel(0, 7, 1);
pub const T_KISTE: Tafel = Tafel(1, 7, 1);
pub const T_HOLZSTOSS: Tafel = Tafel(2, 7, 1);
pub const T_PLAKAT: Tafel = Tafel(3, 7, 1);
pub const T_WAGGON: Tafel = Tafel(4, 7, 1);
pub const T_STROH: Tafel = Tafel(5, 7, 1);

/// a texel of the second atlas: column, row, its place in the field of 128 (x to the right, y up, 0 .. 1)
pub fn tafel(s: usize, r: usize, x: f64, y: f64) -> Texel {
    let rand = |bx: f64, by: f64| x < bx || x > 1.0 - bx || y < by || y > 1.0 - by;
    let w = |a: f64, b: f64, k: u64| wurf((x * a) as i64, (y * b) as i64, k);
    let matt = |c: [f64; 3], q: f64| (c.map(|v| v * q), 0.75, 0.0);
    match (r, s) {
        // ---- small things on walls: letter boxes, a cable's cabinet, bells, a cellar's grille, a case with notices, a vent, a meter's door, a plate
        (0, 0) => {
            let (p, q) = ((x * 3.0).br(), (y * 2.0).br());
            if rand(0.02, 0.03) { return ([0.42, 0.44, 0.46], 0.4, 0.0); }
            if !(0.04..=0.96).contains(&p) || !(0.04..=0.96).contains(&q) { return matt([0.30, 0.31, 0.32], 1.0); }
            if (0.70..0.82).contains(&q) && (0.12..0.88).contains(&p) { return ([0.30, 0.32, 0.33], 0.4, 0.0); }
            if (0.66..0.70).contains(&q) && (0.12..0.88).contains(&p) { return ([0.12, 0.12, 0.13], 0.6, 0.0); }
            if (0.30..0.44).contains(&q) && (0.25..0.70).contains(&p) { return matt([0.86, 0.85, 0.80], 1.0); }
            ([0.64, 0.66, 0.68], 0.35, 0.0)
        }
        (0, 1) => {
            // (its door, slots at its top and its foot, a lock)
            if rand(0.03, 0.02) || (x - 0.5).abs() < 0.006 { return matt([0.40, 0.42, 0.42], 0.8); }
            if ((0.05..0.15).contains(&y) || (0.85..0.94).contains(&y)) && (0.12..0.88).contains(&x) && ((y * 50.0).br()) < 0.45 { return matt([0.16, 0.17, 0.17], 1.0); }
            if (x - 0.56).abs() < 0.025 && (y - 0.5).abs() < 0.05 { return ([0.20, 0.21, 0.22], 0.4, 0.0); }
            matt([0.60, 0.62, 0.61], 0.94 + 0.10 * w(3.0, 5.0, 60) - 0.20 * (0.25 - y).max(0.0))
        }
        (0, 2) => {
            let (p, q) = ((x * 2.0).br(), (y * 6.0).br());
            if rand(0.05, 0.03) { return ([0.62, 0.55, 0.36], 0.35, 0.0); }
            if y > 0.80 { return if (y * 34.0).br() < 0.4 { ([0.20, 0.18, 0.13], 0.5, 0.0) } else { ([0.66, 0.58, 0.38], 0.35, 0.0) }; }
            if (0.12..0.66).contains(&p) && (0.25..0.75).contains(&q) { return matt([0.88, 0.86, 0.78], 1.0); }
            if (p - 0.82) * (p - 0.82) + (q - 0.5) * (q - 0.5) * 0.12 < 0.006 { return ([0.90, 0.88, 0.80], 0.3, 0.0); }
            ([0.70, 0.62, 0.42], 0.35, 0.0)
        }
        (0, 3) => {
            if rand(0.05, 0.10) { return matt([0.44, 0.43, 0.40], 1.0); }
            if (x * 9.0).br() < 0.22 || (y - 0.5).abs() < 0.05 { return ([0.17, 0.17, 0.17], 0.5, 0.0); }
            ([0.045, 0.05, 0.055], 0.35, 0.0)
        }
        (0, 4) => {
            // (sheets pinned behind glass, lines nobody can read)
            if rand(0.05, 0.05) { return matt([0.33, 0.22, 0.14], 1.0); }
            for (n, k) in [[0.10f64, 0.50, 0.42, 0.92], [0.52, 0.56, 0.90, 0.90], [0.14, 0.10, 0.50, 0.42], [0.58, 0.12, 0.88, 0.48]].into_iter().enumerate() {
                if x > k[0] && x < k[2] && y > k[1] && y < k[3] {
                    let z = ((y - k[1]) * 26.0).br() > 0.55 && x > k[0] + 0.04 && x < k[2] - 0.04 - 0.10 * wurf((y * 26.0) as i64, n as i64, 61);
                    return ([[0.86, 0.85, 0.80], [0.82, 0.76, 0.52], [0.80, 0.84, 0.86], [0.86, 0.85, 0.80]][n].map(|v: f64| if z { 0.55 * v } else { v }), 0.3, 0.0);
                }
            }
            ([0.32, 0.38, 0.32], 0.3, 0.0)
        }
        (0, 5) => if rand(0.08, 0.08) { matt([0.62, 0.62, 0.60], 1.0) } else { matt([0.56, 0.56, 0.54], if (y * 9.0).br() < 0.40 { 0.30 } else { 1.05 - 0.35 * (y * 9.0).br() }) },
        (0, 6) => if rand(0.04, 0.04) { matt([0.50, 0.50, 0.47], 0.8) } else if (x - 0.86).abs() < 0.03 && (y - 0.5).abs() < 0.06 { matt([0.18, 0.18, 0.18], 1.0) } else { matt([0.72, 0.71, 0.66], 0.96 + 0.06 * w(4.0, 6.0, 62)) },
        (0, _) => {
            // (a plate of enamel, a frame)
            if rand(0.06, 0.08) { ([0.86, 0.86, 0.82], 0.25, 0.0) } else { ([0.12, 0.20, 0.38], 0.2, 0.0) }
        }
        // ---- doors
        (1, 0..=5) => {
            let holz = [[0.36, 0.23, 0.15], [0.20, 0.30, 0.24], [0.45, 0.31, 0.19], [0.22, 0.29, 0.38], [0.40, 0.42, 0.44], [0.80, 0.80, 0.77]][s];
            let modern = s >= 4;
            if rand(0.07, 0.0) || y > 0.965 {
                return matt([0.80, 0.78, 0.73], 0.94);
            }
            if modern {
                // (a door and a strip of glass beside it)
                if x > 0.70 { return if (x - 0.72).abs() < 0.02 { matt(holz, 0.8) } else { glas(x, y, 0) }; }
                if (x - 0.16).abs() < 0.012 && (0.35..0.65).contains(&y) { return ([0.7; 3], 0.3, 0.0); }
                return if (0.50..0.86).contains(&y) && (0.40..0.52).contains(&x) { glas(x, y, 0) } else { matt(holz, 1.0) };
            }
            // (two wings with panels, a light over them)
            if y > 0.80 {
                return if y < 0.83 || (x - 0.5).abs() < 0.02 { matt(holz, 0.85) } else { glas(x, y, 0) };
            }
            let q = if x < 0.5 { x * 2.0 } else { 2.0 - x * 2.0 };
            let tafel = |a: f64, b: f64| y > a && y < b && q > 0.30 && q < 0.86;
            if (x - 0.5).abs() < 0.010 { matt(holz, 0.55) }
            else if s & 1 == 0 && tafel(0.46, 0.73) { glas(x, y, 2) }
            else if tafel(0.10, 0.36) || tafel(0.44, 0.74) { matt(holz, if tafel(0.12, 0.345) || tafel(0.46, 0.725) { 1.12 } else { 0.74 }) }
            else { matt(holz, 0.98 + 0.06 * w(60.0, 6.0, 73)) }
        }
        (1, 6) => {
            // (planks with iron bands)
            let b = (x * 8.0).br();
            if (y - 0.22).abs() < 0.022 || (y - 0.66).abs() < 0.022 { ([0.13, 0.12, 0.12], 0.5, 0.0) } else { matt([0.35, 0.23, 0.14], if b < 0.08 || (x - 0.5).abs() < 0.012 { 0.5 } else { 0.92 + 0.16 * wurf((x * 8.0) as i64, 0, 74) }) }
        }
        (1, _) => if rand(0.06, 0.03) || (y - 0.12).abs() < 0.03 && y < 0.12 { ([0.30, 0.31, 0.32], 0.5, 0.0) } else if (x - 0.14).abs() < 0.015 && (0.38..0.62).contains(&y) { ([0.75; 3], 0.3, 0.0) } else { let g = glas(x, y, 0); (misch(g.0, [0.42, 0.36, 0.26], 0.25), 0.12, 0.8) },
        // ---- shop fronts: two fields wide, a low wall, the panes, what lies behind them, a band of light glass on top
        (2, _) | (3, 0..=3) => {
            let k = (s / 2 + if r == 3 { 4 } else { 0 }) as u64;
            let x = 0.5 * ((s % 2) as f64 + x);
            let holz = [[0.20, 0.28, 0.23], [0.34, 0.20, 0.13], [0.16, 0.18, 0.22], [0.62, 0.61, 0.58], [0.40, 0.13, 0.12], [0.30, 0.31, 0.32]][k as usize];
            if y < 0.13 || y > 0.965 || !(0.015..=0.985).contains(&x) || (x - 0.5).abs() < 0.011 || (y > 0.80 && y < 0.825) {
                return matt(holz, 0.95);
            }
            let g = glas(x, y, 0);
            if y > 0.825 {
                return (misch(g.0, [0.60, 0.60, 0.56], 0.35), 0.15, 0.9);
            }
            // (a lit room with shelves at its back; in the window goods on a low step, here and there something tall)
            let warm = [[0.44, 0.36, 0.26], [0.40, 0.37, 0.30], [0.46, 0.41, 0.33]][(k % 3) as usize];
            let ware = |spalte: i64, reihe: i64| [[0.52, 0.34, 0.28], [0.60, 0.54, 0.40], [0.36, 0.42, 0.47], [0.56, 0.54, 0.50], [0.40, 0.46, 0.36], [0.62, 0.57, 0.53], [0.46, 0.38, 0.30]][(wurf(spalte, reihe * 7 + k as i64, 76) * 7.0) as usize % 7];
            let (s, p) = ((x * 17.0) as i64, (x * 17.0).br());
            let hoch = 0.05 + 0.10 * wurf(s, k as i64, 75) + if wurf(s, k as i64, 88) > 0.88 { 0.24 } else { 0.0 };
            if y < 0.19 {
                return (misch([0.62, 0.58, 0.50], g.0, 0.2), 0.3, 0.8);
            }
            // (each a little rounded)
            if y < 0.19 + hoch * (1.0 - 1.6 * (p - 0.5) * (p - 0.5)) && (p - 0.5).abs() < 0.40 {
                return (misch(ware(s, 0), g.0, 0.22), 0.2, 0.7);
            }
            // (at the back of the room)
            for (nr, brett) in [0.42f64, 0.55, 0.68].into_iter().enumerate() {
                if (y - brett).abs() < 0.008 {
                    return (misch([0.34, 0.26, 0.19], g.0, 0.4), 0.2, 0.6);
                }
                if y > brett && y < brett + 0.05 + 0.04 * wurf((x * 41.0) as i64, nr as i64, 89) && ((x * 41.0).br() - 0.5).abs() < 0.38 {
                    return (misch(misch(ware((x * 41.0) as i64, 1 + nr as i64), warm, 0.35), g.0, 0.38), 0.12, 0.8);
                }
            }
            (misch(warm, g.0, 0.45), 0.10, 1.0)
        }
        // ---- a barn's gates: boards, a frame with a diagonal
        (3, _) => {
            let c = [[0.38, 0.27, 0.18], [0.24, 0.33, 0.25], [0.43, 0.20, 0.15], [0.47, 0.44, 0.39]][s - 4];
            let q = if x < 0.5 { x * 2.0 } else { 2.0 - x * 2.0 };
            let d = (y - (0.06 + 0.86 * (1.0 - q))).abs();
            if (x - 0.5).abs() < 0.008 { matt(c, 0.40) }
            else if q < 0.10 || q > 0.90 || !(0.07..=0.93).contains(&y) || (y - 0.5).abs() < 0.035 || d < 0.045 { matt(c, 1.12) }
            else { matt(c, if (x * 14.0).br() < 0.10 { 0.55 } else { 0.86 + 0.14 * wurf((x * 14.0) as i64, 1, 77) }) }
        }
        // ---- garage doors (grooves across), roller doors (ribs), the latter with a row of panes
        (4, 0..=3) => {
            let c = [[0.80, 0.80, 0.77], [0.45, 0.32, 0.21], [0.55, 0.57, 0.58], [0.30, 0.38, 0.32]][s];
            if rand(0.035, 0.0) || y > 0.97 { matt([0.66, 0.65, 0.62], 1.0) } else { matt(c, if (y * 7.0).br() < 0.09 { 0.68 } else { 0.98 + 0.05 * w(40.0, 2.0, 78) }) }
        }
        (4, _) => {
            let c = [[0.62, 0.65, 0.67], [0.24, 0.35, 0.50], [0.52, 0.20, 0.16], [0.72, 0.72, 0.68]][s - 4];
            if rand(0.025, 0.0) || y > 0.975 { return matt([0.42, 0.43, 0.44], 1.0); }
            if (0.40..0.50).contains(&y) && ((x * 5.0).br() - 0.5).abs() < 0.34 { return ([0.24, 0.28, 0.30], 0.2, 0.0); }
            matt(c, if (y * 5.0).br() < 0.05 { 0.62 } else { 0.96 + 0.05 * physics::math::sin(y * 180.0) })
        }
        // ---- roller shutters: slats that hang in each other, a rail at their foot
        (5, 0..=3) => {
            let c = [[0.80, 0.79, 0.75], [0.70, 0.66, 0.57], [0.60, 0.61, 0.61], [0.42, 0.34, 0.27]][s];
            let q = (y * 26.0).br();
            if y < 0.035 { matt(c, 0.80) } else if q < 0.16 { matt(c, 0.50) } else { matt(c, 0.86 + 0.20 * q + 0.03 * w(1.0, 26.0, 88)) }
        }
        (5, 4..=6) => {
            let c = [[0.68, 0.18, 0.15], [0.20, 0.42, 0.30], [0.24, 0.34, 0.52]][s - 4];
            if (x * 6.0) as i64 % 2 == 0 { matt(c, 0.96) } else { matt([0.88, 0.87, 0.82], 0.96) }
        }
        (5, _) => {
            // (a clock: its ring, the hours, two hands at ten past ten)
            let (u, v) = (x - 0.5, y - 0.5);
            let d = physics::math::sqrt(u * u + v * v);
            let winkel = physics::math::atan2(u, v);
            let stunde = ((winkel / core::f64::consts::TAU * 12.0 + 24.5).br() - 0.5).abs();
            let zeiger = |w: f64, lang: f64, dick: f64| { let (s, c) = physics::math::sincos(w); let (l, q) = (u * s + v * c, (u * c - v * s).abs()); l > -0.05 && l < lang && q < dick };
            if d > 0.49 { matt([0.70, 0.60, 0.34], 0.7) }
            else if d > 0.44 { ([0.72, 0.58, 0.28], 0.4, 0.3) }
            else if zeiger(-1.05, 0.24, 0.022) || zeiger(1.15, 0.37, 0.016) || (d > 0.34 && stunde < 0.10) { matt([0.09, 0.09, 0.10], 1.0) }
            else { (([0.88, 0.87, 0.82]), 0.6, 0.8) }
        }
        (6, 0) => {
            let (p, q) = ((x * 6.0).br(), (y * 6.0).br());
            if rand(0.02, 0.02) { ([0.55, 0.57, 0.58], 0.4, 0.0) } else if p < 0.05 || q < 0.05 { ([0.16, 0.19, 0.26], 0.3, 0.0) } else { ([0.075, 0.10, 0.18], 0.12, 0.0) }
        }
        (6, 1) => if (x * 9.0).br() < 0.22 || rand(0.04, 0.06) { ([0.16, 0.17, 0.17], 0.5, 0.0) } else { ([0.08, 0.09, 0.09], 0.6, 0.0) },
        (6, 2) => matt([0.55, 0.57, 0.57], if rand(0.06, 0.06) { 1.0 } else { 0.45 + 0.6 * ((y * 12.0).br()) }),
        (6, 3) => if rand(0.07, 0.07) { ([0.62, 0.63, 0.63], 0.5, 0.0) } else { (misch([0.56, 0.62, 0.63], [0.70, 0.75, 0.76], y), 0.2, 0.3) },
        (6, 4) => {
            // (lines of writing nobody can read)
            let z = (y * 9.0) as i64;
            let da = (2..=6).contains(&z) && (y * 9.0).br() > 0.45 && (x - 0.5).abs() < 0.16 + 0.18 * wurf(z, 5, 79) && w(28.0, 9.0, 80) > 0.25;
            matt([0.52, 0.52, 0.51], if da { 0.55 } else { 0.95 + 0.10 * w(32.0, 32.0, 81) })
        }
        (6, 5) => malen(Art::Loggia, 0, x, y),
        (6, 6) => malen(Art::Loggia, 1, x, y),
        (6, _) => if (x * 6.0).br() < 0.08 || (y * 8.0).br() < 0.08 { ([0.62, 0.63, 0.62], 0.7, 0.0) } else { (misch([0.36, 0.42, 0.43], [0.52, 0.58, 0.58], w(6.0, 8.0, 82)), 0.2, 0.5) },
        (7, 0) => { let g = glas(x, y, 0); (misch(g.0, [0.30, 0.35, 0.38], 0.3), 0.06, 0.0) }
        (7, 1) => matt([0.60, 0.47, 0.31], if rand(0.05, 0.05) || (y * 6.0).br() < 0.08 { 0.68 } else { 0.9 + 0.2 * wurf((y * 6.0) as i64, 3, 83) }),
        (7, 2) => {
            // (the round ends of stacked logs)
            let (p, q) = (x * 7.0 + 0.5 * ((y * 8.0) as i64 % 2) as f64, y * 8.0);
            let (u, v) = (p.br() - 0.5, q.br() - 0.5);
            let d = physics::math::sqrt(u * u + v * v) * 2.0;
            let t = wurf(p as i64, q as i64, 84);
            if d > 0.97 { matt([0.16, 0.12, 0.09], 1.0) } else if d > 0.84 { matt([0.36, 0.27, 0.19], 1.0) } else { matt([0.70, 0.57, 0.40], 0.82 + 0.25 * t - 0.10 * ((d * 5.0).br())) }
        }
        (7, 3) => {
            // (posters, one over the other)
            let (p, q) = ((x * 3.0) as i64, (y * 2.0) as i64);
            let c = [[0.76, 0.70, 0.55], [0.60, 0.24, 0.18], [0.26, 0.40, 0.50], [0.82, 0.80, 0.74], [0.72, 0.56, 0.24], [0.34, 0.44, 0.34]][(wurf(p, q, 85) * 6.0) as usize % 6];
            let (u, v) = ((x * 3.0).br(), (y * 2.0).br());
            if !(0.04..=0.96).contains(&u) || !(0.03..=0.97).contains(&v) { matt([0.55, 0.53, 0.48], 1.0) }
            else if v > 0.66 && (v * 12.0).br() > 0.4 && (u - 0.5).abs() < 0.36 { matt(c, 0.5) }
            else if (u - 0.5) * (u - 0.5) + (v - 0.36) * (v - 0.36) < 0.05 { matt(c, 1.35) } else { matt(c, 1.0) }
        }
        (7, 4) => {
            // (a wagon's side: boards between posts, a door in its middle)
            let c = [0.40, 0.23, 0.17];
            if (x * 8.0).br() < 0.07 || rand(0.012, 0.04) || ((x - 0.5).abs() - 0.14).abs() < 0.012 { matt(c, 0.62) } else { matt(c, if (y * 16.0).br() < 0.12 { 0.75 } else { 0.95 + 0.10 * wurf((y * 16.0) as i64, (x * 8.0) as i64, 86) }) }
        }
        (7, 5) => matt([0.76, 0.66, 0.40], 0.78 + 0.36 * w(90.0, 18.0, 87)),
        _ => matt([0.6; 3], 1.0),
    }
}

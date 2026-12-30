// bild_land/haeuser/rahmen -- the joiner's work: windows, doors, shop fronts, shutters, each a cell of one sheet with its relief: frame, sashes, bars, panels.
// Where there is glass the sheet is open (alpha 0): what lies behind it is render3d's (MaterialDesc::rooms), raeume.rs paints the rooms.
//
//   Zelle       a cell of the sheet: which one a window of a kind and a house's colour has (`fenster`), doors (`tuer`), shutters (`laden`)
//   blatt       the sheet, painted at any size: the material's, and a small one the pictures of whole storeys are made of, so that both show the same

use game2_core::munster::wurf;

use super::fenster::Art;
use super::form::Bruch;
use super::pinsel::{mal, misch, Blatt, F3};

/// cells a side of the sheet
pub const TEILE: usize = 8;

/// a cell: column, row
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Zelle(pub u8, pub u8);

impl Zelle {
    /// a place of it (0 .. 1 to the right and up) in the sheet, without the whole parts that say how large the window is
    #[inline]
    pub fn an(self, x: f32, y: f32) -> [f32; 2] {
        [(self.0 as f32 + 0.004 + 0.992 * x) / TEILE as f32, (self.1 as f32 + 0.996 - 0.992 * y) / TEILE as f32]
    }
}

/// which joiner a house had: one design for all its windows, by its colour (the storeys' pictures have the same: stoffe.rs)
pub fn fenster(a: Art, farbe: u8, fach: bool) -> Zelle {
    let k = farbe & 15;
    match a {
        // (old frames of timbered houses are brown, green, white)
        Art::Klein => Zelle(if fach { [0u8, 2, 1, 5, 3, 0, 2, 6][(k / 2) as usize & 7] } else { [0u8, 1, 6, 4, 0, 2, 5, 3, 1, 7, 0, 6, 5, 4, 2, 1][k as usize] }, 0),
        Art::Hoch => Zelle([0u8, 1, 2, 6, 0, 3, 1, 5, 7, 4, 0, 2, 6, 1, 3, 7][k as usize], 1),
        Art::Zwei => Zelle([0u8, 1, 2, 4, 0, 3, 5, 7, 1, 6, 0, 2, 4, 3, 5, 0][k as usize], 2),
        Art::Modern => Zelle([0u8, 1, 2, 3, 1, 0, 2, 0, 3, 1, 0, 2, 1, 3, 0, 1][k as usize], 3),
        Art::Platte => Zelle(4 + (k / 2 & 1), 3),
        Art::Loggia => Zelle(6 + (k / 2 & 1), 3),
        Art::Band => Zelle(k / 2 & 1, 4),
        Art::Glas => Zelle(2 + (k / 4 & 1), 4),
        Art::Werk => Zelle(4 + (k / 8 & 1), 4),
        Art::Kirche => Zelle(6 + (k / 8 & 1), 4),
        Art::Blech | Art::Stall | Art::Turm | Art::Ohne => Zelle(7, 6),
    }
}

/// shutters: `k` which colour, slats or panels
pub fn laden(k: u8, latten: bool) -> Zelle {
    Zelle((k & 3) + if latten { 0 } else { 4 }, 5)
}

pub const SCHAUFENSTER: [Zelle; 4] = [Zelle(0, 6), Zelle(1, 6), Zelle(2, 6), Zelle(3, 6)];
pub const LADENTUER: [Zelle; 2] = [Zelle(4, 6), Zelle(5, 6)];
pub const BALKONTUER: Zelle = Zelle(6, 6);

/// a house's door: `alt` one of before the war, `reich` a town house's of 1890
pub fn tuer(alt: bool, reich: bool, w: u32) -> Zelle {
    Zelle(if reich { [6u8, 6, 2, 0][w as usize & 3] } else if alt { [0u8, 1, 2, 3][w as usize & 3] } else { [4u8, 5, 7, 4][w as usize & 3] }, 7)
}

/// so large the things are that the cells show (m): their bars are as broad as such bars are
pub fn meter(s: usize, r: usize) -> [f32; 2] {
    match (r, s) {
        (0, _) => [0.95, 1.14],
        (1, _) => [1.10, 1.94],
        (2, _) => [1.45, 1.30],
        (3, 0..=3) => [1.41, 1.43],
        (3, 4..=5) => [1.78, 1.40],
        (3, _) => [2.90, 2.25],
        (4, 0..=1) => [2.90, 1.55],
        (4, 2..=3) => [2.90, 2.50],
        (4, 4..=5) => [2.77, 3.60],
        (4, _) => [1.50, 5.00],
        (5, _) => [0.50, 1.14],
        (6, 0..=3) => [1.60, 2.70],
        (6, 4..=5) => [1.05, 2.45],
        (6, 6) => [1.00, 2.20],
        (6, _) => [0.90, 0.57],
        _ => [1.25, 2.45],
    }
}

/// the brush on one cell, in metres
struct Tischler<'a> {
    b: &'a mut Blatt,
    m: [f32; 2],
    nr: i64,
}

const WEISS: F3 = [0.87, 0.865, 0.83];
const ALT: F3 = [0.77, 0.755, 0.70];
const BRAUN: F3 = [0.36, 0.23, 0.15];
const GRUEN: F3 = [0.17, 0.27, 0.21];
const GRAU: F3 = [0.31, 0.33, 0.35];

impl Tischler<'_> {
    /// paint on wood: a little uneven, darker towards the bottom where the rain stands
    fn holz(&self, c: F3) -> impl Fn(f32, f32) -> F3 + use<> {
        let (nr, m) = (self.nr, self.m);
        move |x: f32, y: f32| {
            let (u, v) = ((x * m[0] * 200.0) as i64, (y * m[1] * 40.0) as i64);
            mal(c, 0.95 + 0.05 * wurf(u, v, 700 + nr as u64) as f32 + 0.03 * y - 0.10 * (1.0 - y * m[1] / 0.12).max(0.0))
        }
    }

    fn k(&self, k: [f32; 4]) -> [f32; 4] {
        [k[0] / self.m[0], k[1] / self.m[1], k[2] / self.m[0], k[3] / self.m[1]]
    }

    /// a board x0, y0 .. x1, y1 (m) that stands `h` high, its edges broken over `fase`
    fn brett(&mut self, k: [f32; 4], h: f32, fase: f32, c: F3) {
        let q = self.k(k);
        let (m, f) = (self.m, self.holz(c));
        let unter = 0.4 * h;
        self.b.relief(q, move |x, y| {
            let d = ((x - q[0]).min(q[2] - x) * m[0]).min((y - q[1]).min(q[3] - y) * m[1]);
            ((q[0] - x).max(x - q[2]).max((q[1] - y).max(y - q[3])), unter + (h - unter) * (d / fase.max(1e-4)).clamp(0.0, 1.0))
        }, f);
    }

    /// a dark gap round a box
    fn fuge(&mut self, k: [f32; 4], d: f32) {
        let q = self.k(k);
        let m = self.m;
        self.b.relief([q[0] - d / m[0], q[1] - d / m[1], q[2] + d / m[0], q[3] + d / m[1]], move |x, y| {
            let a = ((q[0] - x).max(x - q[2]) * m[0]).max((q[1] - y).max(y - q[3]) * m[1]);
            // (outside the box, no farther than d)
            ((-a).max(a - d) / m[0].max(m[1]), 0.0)
        }, |_, _| [0.10, 0.09, 0.08]);
    }

    /// open: glass
    fn glas(&mut self, k: [f32; 4]) {
        let q = self.k(k);
        self.b.loch(q);
    }

    /// a sash: its four rails, its glass, bars across it (shares of its height) and up it (of its breadth)
    fn fluegel(&mut self, k: [f32; 4], c: F3, rahmen: f32, quer: &[f32], hoch: &[f32]) {
        self.fuge(k, 0.004);
        let h = 0.036;
        self.brett(k, h, 0.006, c);
        let g = [k[0] + rahmen, k[1] + rahmen * 1.25, k[2] - rahmen, k[3] - rahmen];
        // (the rails fall towards the glass: a groove round it)
        let q = self.k([g[0] - 0.012, g[1] - 0.012, g[2] + 0.012, g[3] + 0.012]);
        let (m, i, f) = (self.m, self.k(g), self.holz(mal(c, 0.90)));
        self.b.relief(q, move |x, y| {
            let a = ((i[0] - x).max(x - i[2]) * m[0]).max((i[1] - y).max(y - i[3]) * m[1]);
            ((q[0] - x).max(x - q[2]).max((q[1] - y).max(y - q[3])), 0.014 + (h - 0.014) * (a / 0.012).clamp(0.0, 1.0))
        }, f);
        self.glas(g);
        const S: f32 = 0.013;
        for t in quer {
            let y = g[1] + (g[3] - g[1]) * t;
            self.brett([g[0], y - S, g[2], y + S], 0.026, 0.009, c);
        }
        for t in hoch {
            let x = g[0] + (g[2] - g[0]) * t;
            self.brett([x - S, g[1], x + S, g[3]], 0.026, 0.009, c);
        }
    }

    /// the frame that sits in the wall, the whole cell
    fn zarge(&mut self, c: F3) {
        let [w, h] = self.m;
        self.brett([0.0, 0.0, w, h], 0.030, 0.010, c);
    }

    /// a handle
    fn griff(&mut self, x: f32, y: f32, c: F3) {
        self.brett([x - 0.012, y - 0.06, x + 0.012, y + 0.06], 0.055, 0.010, c);
    }

    /// a panel sunk into a door, with a raised field
    fn fuellung(&mut self, k: [f32; 4], c: F3) {
        self.brett(k, 0.012, 0.004, mal(c, 0.80));
        self.brett([k[0] + 0.025, k[1] + 0.025, k[2] - 0.025, k[3] - 0.025], 0.030, 0.025, mal(c, 1.04));
    }
}

/// the sheet, n texels a side
pub fn blatt(n: usize) -> Blatt {
    let mut b = Blatt::neu(n);
    for r in 0..TEILE {
        for s in 0..TEILE {
            b.feld(s, r, TEILE);
            let m = meter(s, r);
            zelle(&mut Tischler { b: &mut b, m, nr: (r * 8 + s) as i64 }, s, r);
            // (a tower of glass has tinted panes, blue or green: with clear ones it is black from afar)
            if r == 4 && (s == 2 || s == 3) {
                b.toenen([[0.36, 0.50, 0.58], [0.34, 0.50, 0.50]][s - 2], 0.46);
            }
        }
    }
    b
}

fn zelle(t: &mut Tischler, s: usize, r: usize) {
    let [w, h] = t.m;
    const Z: f32 = 0.045;
    match r {
        // ---- small casements
        0 => {
            let c = [WEISS, WEISS, BRAUN, GRUEN, WEISS, ALT, ALT, WEISS][s];
            t.zarge(c);
            let quer: &[f32] = match s { 0 | 2 | 3 => &[0.36, 0.68], 1 => &[0.64], 5 => &[0.52], 6 => &[0.26, 0.51, 0.76], _ => &[] };
            match s {
                // (one sash of six panes)
                4 => t.fluegel([Z, Z, w - Z, h - Z], c, 0.050, &[0.34, 0.67], &[0.5]),
                // (an upper light over two sashes)
                5 => {
                    let k = 0.70 * h;
                    t.fluegel([Z, Z, 0.5 * w - 0.004, k - 0.02], c, 0.042, quer, &[]);
                    t.fluegel([0.5 * w + 0.004, Z, w - Z, k - 0.02], c, 0.042, quer, &[]);
                    t.fluegel([Z, k + 0.02, w - Z, h - Z], c, 0.038, &[], &[0.33, 0.67]);
                }
                // (put in lately: a broad wing and a narrow one, no bars)
                7 => {
                    t.fluegel([Z, Z, 0.5 * w - 0.004, h - Z], c, 0.062, &[], &[]);
                    t.fluegel([0.5 * w + 0.004, Z, w - Z, h - Z], c, 0.062, &[], &[]);
                }
                _ => {
                    t.fluegel([Z, Z, 0.5 * w - 0.004, h - Z], c, 0.045, quer, &[]);
                    t.fluegel([0.5 * w + 0.004, Z, w - Z, h - Z], c, 0.045, quer, &[]);
                }
            }
            if s < 6 {
                // (the strip where the two sashes meet)
                if s != 4 {
                    t.brett([0.5 * w - 0.018, Z, 0.5 * w + 0.018, if s == 5 { 0.70 * h - 0.02 } else { h - Z }], 0.050, 0.010, c);
                }
                t.griff(0.5 * w + if s == 4 { 0.36 } else { 0.0 }, 0.45 * h, [0.55, 0.47, 0.30]);
            }
        }
        // ---- tall ones with a light at the top
        1 => {
            let c = [WEISS, ALT, WEISS, BRAUN, [0.44, 0.50, 0.46], WEISS, ALT, WEISS][s];
            t.zarge(c);
            let k = h * if s == 2 { 0.62 } else { 0.70 };
            let quer: &[f32] = match s { 4 => &[0.33, 0.66], 7 => &[0.27, 0.52, 0.76], _ => &[] };
            t.fluegel([Z, Z, 0.5 * w - 0.004, k - 0.035], c, 0.050, quer, &[]);
            t.fluegel([0.5 * w + 0.004, Z, w - Z, k - 0.035], c, 0.050, quer, &[]);
            match s {
                1 | 4 => t.fluegel([Z, k + 0.035, w - Z, h - Z], c, 0.045, &[], &[0.25, 0.5, 0.75]),
                2 | 7 => {
                    t.fluegel([Z, k + 0.035, 0.5 * w - 0.004, h - Z], c, 0.045, if s == 7 { &[0.5] } else { &[] }, &[]);
                    t.fluegel([0.5 * w + 0.004, k + 0.035, w - Z, h - Z], c, 0.045, if s == 7 { &[0.5] } else { &[] }, &[]);
                }
                _ => t.fluegel([Z, k + 0.035, w - Z, h - Z], c, 0.045, &[], &[]),
            }
            // (the transom: a moulding of three steps; the strip between the sashes with a small capital)
            t.brett([0.02, k - 0.035, w - 0.02, k + 0.035], 0.050, 0.012, c);
            t.brett([0.02, k + 0.004, w - 0.02, k + 0.026], 0.075, 0.010, mal(c, 1.03));
            t.brett([0.5 * w - 0.026, Z, 0.5 * w + 0.026, k - 0.035], 0.058, 0.014, c);
            if s != 5 {
                t.brett([0.5 * w - 0.038, k - 0.12, 0.5 * w + 0.038, k - 0.05], 0.070, 0.012, c);
                t.brett([0.5 * w - 0.036, Z, 0.5 * w + 0.036, Z + 0.09], 0.066, 0.012, c);
            }
            t.griff(0.5 * w, 0.40 * h, [0.58, 0.49, 0.28]);
        }
        // ---- broad ones of 1920 .. 1970
        2 => {
            let c = [WEISS, WEISS, WEISS, [0.33, 0.20, 0.12], WEISS, ALT, [0.52, 0.54, 0.54], WEISS][s];
            t.zarge(c);
            match s {
                1 => {
                    for i in 0..3 {
                        let (a, e) = (Z + (w - 2.0 * Z) * i as f32 / 3.0, Z + (w - 2.0 * Z) * (i + 1) as f32 / 3.0);
                        t.fluegel([a + 0.003, Z, e - 0.003, h - Z], c, 0.048, &[], &[]);
                    }
                }
                2 => {
                    t.fluegel([Z, Z, 0.70 * w - 0.004, h - Z], c, 0.055, &[], &[]);
                    t.fluegel([0.70 * w + 0.004, Z, w - Z, h - Z], c, 0.050, &[], &[]);
                }
                4 => {
                    t.fluegel([Z, Z, 0.5 * w - 0.004, 0.72 * h], c, 0.050, &[], &[]);
                    t.fluegel([0.5 * w + 0.004, Z, w - Z, 0.72 * h], c, 0.050, &[], &[]);
                    t.fluegel([Z, 0.72 * h + 0.03, w - Z, h - Z], c, 0.045, &[], &[]);
                }
                5 => t.fluegel([Z, Z, w - Z, h - Z], c, 0.060, &[], &[]),
                7 => {
                    t.fluegel([Z, Z, 0.5 * w - 0.004, h - Z], c, 0.050, &[0.5], &[0.5]);
                    t.fluegel([0.5 * w + 0.004, Z, w - Z, h - Z], c, 0.050, &[0.5], &[0.5]);
                }
                _ => {
                    t.fluegel([Z, Z, 0.5 * w - 0.004, h - Z], c, 0.055, &[], &[]);
                    t.fluegel([0.5 * w + 0.004, Z, w - Z, h - Z], c, 0.055, &[], &[]);
                }
            }
            t.griff(if s == 2 { 0.72 * w } else if s == 5 { 0.08 * w } else { 0.53 * w }, 0.45 * h, [0.72, 0.72, 0.70]);
        }
        // ---- one large pane and a narrow wing; a slab's; a loggia's back
        3 => {
            let c = [GRAU, WEISS, [0.17, 0.18, 0.19], [0.46, 0.33, 0.22], WEISS, [0.60, 0.61, 0.60], WEISS, [0.42, 0.36, 0.30]][s];
            t.zarge(c);
            let grau = [0.70, 0.71, 0.72];
            match s {
                0 | 3 => {
                    t.fluegel([Z, Z, 0.66 * w - 0.004, h - Z], c, 0.050, &[], &[]);
                    t.fluegel([0.66 * w + 0.004, Z, w - Z, h - Z], c, 0.050, &[], &[]);
                    t.griff(0.69 * w, 0.45 * h, grau);
                }
                1 | 2 => {
                    t.fluegel([Z, Z, 0.5 * w - 0.004, h - Z], c, 0.050, &[], &[]);
                    t.fluegel([0.5 * w + 0.004, Z, w - Z, h - Z], c, 0.050, &[], &[]);
                    t.griff(0.53 * w, 0.45 * h, grau);
                }
                4 | 5 => {
                    t.fluegel([Z, Z, 0.62 * w - 0.004, h - Z], c, 0.060, &[], &[]);
                    t.fluegel([0.62 * w + 0.004, Z, w - Z, h - Z], c, 0.060, &[], &[]);
                    t.griff(0.65 * w, 0.45 * h, grau);
                }
                _ => {
                    // (a door, a window over a low wall)
                    t.fluegel([Z, 0.02, 0.36 * w, h - Z], c, 0.075, &[], &[]);
                    t.fluegel([0.36 * w + 0.03, 0.40 * h, w - Z, h - Z], c, 0.060, &[], &[0.5]);
                    t.brett([0.36 * w + 0.03, 0.0, w, 0.40 * h - 0.03], 0.045, 0.004, [0.66, 0.65, 0.61]);
                    t.griff(0.33 * w, 0.46 * h, grau);
                }
            }
        }
        // ---- bands, curtain walls, works, churches
        4 => match s {
            0 | 1 => {
                let c = if s == 0 { [0.60, 0.62, 0.63] } else { [0.80, 0.80, 0.77] };
                t.zarge(c);
                for i in 0..2 {
                    let a = 0.03 + i as f32 * 0.5 * w;
                    if s == 0 {
                        t.fluegel([a, Z, a + 0.5 * w - 0.06, h - Z], c, 0.040, &[], &[0.5]);
                    } else {
                        t.fluegel([a, Z, a + 0.33 * w - 0.03, h - Z], c, 0.045, &[], &[]);
                        t.fluegel([a + 0.33 * w, Z, a + 0.5 * w - 0.06, h - Z], c, 0.045, &[0.7], &[]);
                    }
                }
            }
            2 | 3 => {
                let c = if s == 2 { [0.52, 0.55, 0.57] } else { [0.20, 0.21, 0.22] };
                t.zarge(c);
                for i in 0..2 {
                    let a = i as f32 * 0.5 * w;
                    t.glas([a + 0.03, 0.40, a + 0.5 * w - 0.03, h - 0.04]);
                    // (the lowest field is a panel)
                    t.brett([a + 0.03, 0.03, a + 0.5 * w - 0.03, 0.37], 0.016, 0.004, if s == 2 { [0.38, 0.46, 0.50] } else { [0.30, 0.32, 0.34] });
                    t.brett([a - 0.025, 0.0, a + 0.025, h], 0.080, 0.008, c);
                }
                t.brett([w - 0.025, 0.0, w, h], 0.080, 0.008, c);
            }
            4 | 5 => {
                let c = if s == 4 { [0.36, 0.40, 0.40] } else { [0.30, 0.36, 0.31] };
                t.zarge(c);
                t.glas([0.05, 0.05, w - 0.05, h - 0.05]);
                for i in 1..6 {
                    let x = 0.05 + (w - 0.10) * i as f32 / 6.0;
                    t.brett([x - 0.014, 0.05, x + 0.014, h - 0.05], 0.030, 0.008, c);
                }
                for i in 1..8 {
                    let y = 0.05 + (h - 0.10) * i as f32 / 8.0;
                    t.brett([0.05, y - 0.014, w - 0.05, y + 0.014], 0.030, 0.008, c);
                }
                // (a wing of six panes that opens)
                t.b.rahmen([0.34, 0.505, 0.665, 0.75], 0.012, mal(c, 0.8));
                // (some panes are mended with sheet, some are blind)
                for (i, j) in [(0, 1), (4, 6), (2, 0)] {
                    let q = [0.05 + (w - 0.10) * i as f32 / 6.0 + 0.014, 0.05 + (h - 0.10) * j as f32 / 8.0 + 0.014, 0.05 + (w - 0.10) * (i + 1) as f32 / 6.0 - 0.014, 0.05 + (h - 0.10) * (j + 1) as f32 / 8.0 - 0.014];
                    let q = t.k(q);
                    t.b.ra(q, [0.42, 0.44, 0.42], if i == 4 { 1.0 } else { 0.6 });
                }
            }
            _ => {
                // ---- leaded glass, one light of a church's window: a border of colour, in it lozenges; at the other a row of medallions between them.
                // (Closed: by day one sees only its lead and a glimmer of its colours from outside)
                let farbig = s == 7;
                t.brett([0.0, 0.0, w, h], 0.010, 0.002, [0.12, 0.13, 0.14]);
                let nr = move |a: f32, b: f32, k: u64| wurf(a as i64, b as i64, k) as f32;
                let bunt = |q: f32| -> F3 { [[0.30, 0.07, 0.07], [0.07, 0.13, 0.31], [0.33, 0.25, 0.08], [0.08, 0.21, 0.12], [0.22, 0.10, 0.24], [0.10, 0.22, 0.30]][(q * 6.0) as usize % 6] };
                let hell = |q: f32| -> F3 { mal([0.17, 0.20, 0.19], 0.75 + 0.6 * q) };
                const R: f32 = 0.15;
                // (which pane a place belongs to: its number, how far (m) it is from the pane's lead)
                let scheibe = move |x: f32, y: f32| -> (f32, F3) {
                    let (u, v) = (x * w, y * h);
                    let rand = u.min(w - u);
                    if rand < R {
                        let k = (v / 0.22).br();
                        return (rand.min((R - rand).abs()).min(k.min(1.0 - k) * 0.22), if ((v / 0.22) as i64) & 1 == 0 { bunt(if farbig { 0.0 } else { 0.4 }) } else { bunt(if farbig { 0.2 } else { 0.55 }) });
                    }
                    let m = v / 1.0;
                    let (cx, cy) = (u - 0.5 * w, (m.br() - 0.5) * 1.0);
                    let d = physics::math::sqrt((cx * cx + cy * cy) as f64) as f32;
                    if farbig && d < 0.42 {
                        // (a ring, in it a figure of a few panes)
                        if d > 0.33 { let g = physics::math::atan2(cy as f64, cx as f64) as f32 * 8.0 / 6.283 + 8.0; return ((d - 0.33).min(0.42 - d).min((g.br()).min(1.0 - g.br()) * 0.25), bunt(nr(g, m, 742) * 0.9)); }
                        let (p, q) = ((cx + 0.33) / 0.165, (cy + 0.33) / 0.22);
                        let k = (p.br().min(1.0 - p.br()) * 0.165).min(q.br().min(1.0 - q.br()) * 0.22);
                        return (k.min(0.33 - d), mal(bunt(nr(p + 7.0 * m as i64 as f32, q, 743)), 1.35));
                    }
                    let (p, q) = (u * 5.0 + v * 3.0 + 40.0, u * 5.0 - v * 3.0 + 40.0);
                    let z = nr(p, q, 741);
                    let k = p.br().min(1.0 - p.br()).min(q.br().min(1.0 - q.br())) * 0.10;
                    (if farbig { k.min(d - 0.42) } else { k }, if z > if farbig { 0.72 } else { 0.93 } { bunt(z * 13.0 - (z * 13.0) as i64 as f32) } else { hell(z) })
                };
                let k = t.k([0.0, 0.0, w, h]);
                // (each pane a little askew in its lead: the light plays on them)
                t.b.relief(k, move |x, y| { let (d, _) = scheibe(x, y); (-1.0, if d < 0.006 { 0.012 } else { 0.004 + 0.004 * (d * 20.0).min(1.0) }) }, move |x, y| { let (d, c) = scheibe(x, y); if d < 0.006 { [0.20, 0.21, 0.22] } else { c } });
            }
        },
        // ---- shutters: slats in a frame, or two panels
        5 => {
            let c = [[0.20, 0.34, 0.25], [0.37, 0.25, 0.16], [0.27, 0.36, 0.45], [0.78, 0.77, 0.72]][s & 3];
            t.brett([0.0, 0.0, w, h], 0.034, 0.006, c);
            const R: f32 = 0.060;
            for (a, e) in [(R, 0.5 * h - 0.5 * R), (0.5 * h + 0.5 * R, h - R)] {
                if s < 4 {
                    let zahl = ((e - a) / 0.045) as i32;
                    let k = t.k([R, a, w - R, e]);
                    let f = t.holz(c);
                    let je = (e - a) / zahl as f32;
                    t.b.relief(k, move |x, y| ((k[0] - x).max(x - k[2]).max((k[1] - y).max(y - k[3])), 0.006 + 0.022 * (1.0 - ((y * h - a) / je).br())), move |x, y| { let q = ((y * h - a) / je).br(); mal(f(x, y), if q > 0.86 { 0.45 } else { 1.08 - 0.30 * q }) });
                } else {
                    t.fuellung([R, a, w - R, e], c);
                }
            }
            if s >= 4 {
                // (a lozenge sawn out of the upper panel)
                t.b.flaeche([0.3, 0.68, 0.7, 0.82], |x, y| ((x - 0.5).abs() * w + (y - 0.75).abs() * h * 0.7 - 0.05) / h, |_, _| [0.05, 0.05, 0.05], 1.0);
            }
        }
        6 => match s {
            // ---- a shop's panes: a low wall of wood or stone, the large pane, a light over it
            0..=3 => {
                let c = [[0.17, 0.24, 0.20], [0.33, 0.20, 0.13], [0.19, 0.20, 0.21], [0.66, 0.64, 0.59]][s];
                t.zarge(c);
                let k = h * 0.80;
                let u = if s == 2 { 0.10 } else { 0.38 };
                t.glas([0.045, u, w - 0.045, k - 0.03]);
                if s != 2 {
                    t.glas([0.045, k + 0.03, w - 0.045, h - 0.05]);
                    t.brett([0.0, k - 0.03, w, k + 0.03], 0.055, 0.010, c);
                    t.fuellung([0.06, 0.05, w - 0.06, u - 0.05], c);
                }
                if s == 1 {
                    for i in 1..4 {
                        let x = w * i as f32 / 4.0;
                        t.brett([x - 0.013, k + 0.03, x + 0.013, h - 0.05], 0.040, 0.008, c);
                    }
                }
                t.brett([0.0, u - 0.03, w, u], 0.065, 0.012, mal(c, 1.08));
            }
            4 | 5 => {
                let c = if s == 4 { [0.17, 0.24, 0.20] } else { [0.20, 0.21, 0.22] };
                t.zarge(c);
                t.fluegel([0.05, 0.01, w - 0.05, 0.84 * h], c, 0.095, &[], &[]);
                t.fuellung([0.15, 0.10, w - 0.15, if s == 4 { 0.62 } else { 0.24 }], c);
                t.glas([0.06, 0.87 * h, w - 0.06, h - 0.05]);
                t.brett([w - 0.13, 0.80, w - 0.10, 1.35], 0.080, 0.012, [0.66, 0.60, 0.44]);
            }
            6 => {
                t.zarge(WEISS);
                t.fluegel([Z, 0.02, 0.5 * w - 0.004, h - Z], WEISS, 0.055, &[0.35], &[]);
                t.fluegel([0.5 * w + 0.004, 0.02, w - Z, h - Z], WEISS, 0.055, &[0.35], &[]);
                t.griff(0.53 * w, 0.45 * h, [0.6, 0.55, 0.40]);
            }
            _ => {
                // (a stable's: iron bars)
                let c = [0.42, 0.40, 0.36];
                t.zarge(c);
                t.glas([0.05, 0.05, w - 0.05, h - 0.05]);
                for i in 1..4 {
                    let x = w * i as f32 / 4.0;
                    t.brett([x - 0.015, 0.05, x + 0.015, h - 0.05], 0.03, 0.010, c);
                }
                t.brett([0.05, 0.5 * h - 0.015, w - 0.05, 0.5 * h + 0.015], 0.03, 0.010, c);
            }
        },
        // ---- doors
        _ => tuerblatt(t, s),
    }
}

fn tuerblatt(t: &mut Tischler, s: usize) {
    let [w, h] = t.m;
    let c = [[0.35, 0.22, 0.14], [0.17, 0.29, 0.22], [0.42, 0.28, 0.17], [0.20, 0.28, 0.38], [0.33, 0.35, 0.37], [0.84, 0.84, 0.81], [0.30, 0.18, 0.11], [0.24, 0.25, 0.25]][s];
    let messing = [0.66, 0.54, 0.28];
    t.zarge(mal(c, 0.92));
    match s {
        // ---- two wings with panels, a light over them
        0..=3 | 6 => {
            let k = h * if s == 6 { 0.76 } else { 0.84 };
            for i in 0..2 {
                let (a, e) = if i == 0 { (0.05, 0.5 * w - 0.003) } else { (0.5 * w + 0.003, w - 0.05) };
                t.fuge([a, 0.01, e, k - 0.03], 0.004);
                t.brett([a, 0.01, e, k - 0.03], 0.034, 0.006, c);
                let (p, q) = (a + 0.085, e - 0.085);
                t.fuellung([p, 0.16, q, 0.62], c);
                if s == 1 || s == 3 {
                    t.fuellung([p, 0.74, q, 0.98], c);
                    t.fuellung([p, 1.08, q, k - 0.13], c);
                } else {
                    // (glass over the panels, a grille before it)
                    t.fuellung([p, 0.72, q, 0.88], c);
                    t.brett([p - 0.012, 1.00, q + 0.012, k - 0.13], 0.045, 0.010, c);
                    t.glas([p, 1.01, q, k - 0.14]);
                    for i in 1..3 {
                        let x = p + (q - p) * i as f32 / 3.0;
                        t.brett([x - 0.007, 1.01, x + 0.007, k - 0.14], 0.03, 0.005, [0.10, 0.10, 0.10]);
                    }
                    for y in [0.33f32, 0.66] {
                        let y = 1.01 + (k - 1.15) * y;
                        t.brett([p, y - 0.006, q, y + 0.006], 0.03, 0.005, [0.10, 0.10, 0.10]);
                    }
                }
            }
            t.brett([0.5 * w - 0.024, 0.01, 0.5 * w + 0.024, k - 0.03], 0.060, 0.014, c);
            t.brett([0.0, k - 0.035, w, k + 0.035], 0.070, 0.014, mal(c, 1.05));
            t.glas([0.06, k + 0.045, w - 0.06, h - 0.05]);
            for i in 1..if s == 6 { 6 } else { 4 } {
                let x = w * i as f32 / if s == 6 { 6.0 } else { 4.0 };
                t.brett([x - 0.012, k + 0.045, x + 0.012, h - 0.05], 0.035, 0.008, c);
            }
            t.brett([0.5 * w + 0.035, 0.98, 0.5 * w + 0.075, 1.14], 0.045, 0.006, messing);
            t.b.e((0.5 * w + 0.055) / w, 1.09 / h, 0.022 / w, 0.022 / h, messing);
        }
        // ---- a modern one: a strip of glass beside it
        4 => {
            t.fuge([0.05, 0.01, 0.70 * w, h - 0.05], 0.004);
            t.brett([0.05, 0.01, 0.70 * w, h - 0.05], 0.034, 0.004, c);
            for y in [0.55f32, 1.0, 1.45, 1.9] {
                t.brett([0.09, y - 0.006, 0.70 * w - 0.04, y + 0.006], 0.026, 0.004, mal(c, 0.55));
            }
            t.glas([0.74 * w, 0.06, w - 0.06, h - 0.06]);
            t.brett([0.70 * w - 0.075, 0.70, 0.70 * w - 0.045, 1.60], 0.085, 0.012, [0.74, 0.75, 0.76]);
        }
        5 => {
            t.fuge([0.05, 0.01, w - 0.05, h - 0.30], 0.004);
            t.brett([0.05, 0.01, w - 0.05, h - 0.30], 0.034, 0.005, c);
            t.fuellung([0.20, 0.18, w - 0.20, 0.90], c);
            t.brett([0.18, 1.03, w - 0.18, h - 0.50], 0.045, 0.012, c);
            t.glas([0.22, 1.07, w - 0.22, h - 0.54]);
            t.brett([0.5 * w - 0.012, 1.07, 0.5 * w + 0.012, h - 0.54], 0.035, 0.008, c);
            t.glas([0.07, h - 0.24, w - 0.07, h - 0.06]);
            t.brett([w - 0.17, 0.98, w - 0.09, 1.02], 0.070, 0.010, [0.74, 0.75, 0.76]);
        }
        // ---- iron and rippled glass, 1960
        _ => {
            t.fluegel([0.05, 0.01, w - 0.05, h - 0.05], c, 0.075, &[], &[]);
            for i in 1..5 {
                let y = 0.10 + (h - 0.25) * i as f32 / 5.0;
                t.brett([0.12, y - 0.012, w - 0.12, y + 0.012], 0.040, 0.006, c);
            }
            let k = t.k([0.125, 0.11, w - 0.125, h - 0.13]);
            t.b.flaeche(k, |_, _| -1.0, |x, _| misch([0.30, 0.34, 0.34], [0.42, 0.46, 0.45], (x * 40.0).br()), 0.38);
            t.brett([w - 0.20, 0.85, w - 0.17, 1.40], 0.085, 0.012, [0.70, 0.62, 0.40]);
        }
    }
}

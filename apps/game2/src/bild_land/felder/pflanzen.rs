// bild_land/felder/pflanzen -- the crops as plants near by: each a clump of stalks, a beet, a yard of a vine about its foot, in three steps of fineness.  The
// GPU sows them (render3d's plants in beds: beete.rs says where the fields are): in the field's rows, each on the ground as it is there, up to the
// field's line and no farther; what is rolled over falls.  Farther off fewer stand, each as much broader: from above the field stays closed, and at last
// they sink into the land's map, whose colour they have all the way (karte/malen.rs)
//
//   Pflanze   a crop's measures
//   busch     its mesh
//   arten     the kinds as render3d wants them

use alloc::vec;
use alloc::vec::Vec;

use landstrich::math::{cos, sin};
use landstrich::noise::floor_i;
use landstrich::typen::Frucht;
use render3d::{Material, MaterialDesc, MeshId, PlantKind, PlantLevel, PlantRows, Renderer, Sampling, TextureRef};

use super::halme::*;
use crate::bild_land::baeume::{blatt, Bild};
use crate::bild_land::grund::{W_FRUCHT, W_WEIDE};
use crate::bild_land::haeuser::form::wuerfel;
use crate::bild_land::netz_hin;
use crate::bild_weite::Netz;

/// the crops that stand on the fields as plants
pub const FRUECHTE: [Frucht; 16] = [Frucht::Weizen, Frucht::Gerste, Frucht::Roggen, Frucht::Hafer, Frucht::Mais, Frucht::Raps, Frucht::Rueben, Frucht::Kartoffeln, Frucht::Sonnenblumen, Frucht::Kohl, Frucht::Wein, Frucht::Hopfen, Frucht::Lavendel, Frucht::Spargel, Frucht::Stoppel, Frucht::Heu];

/// as far as any of them is seen (m)
pub const WEIT: f64 = 440.0;

/// how a crop stands: metres from plant to plant along its row, from row to row, how far it stands off its place, whether it runs along the row; how high it
/// is, half as broad as it is; all of them stand up to `voll`, none beyond `weit`; where its first two steps of fineness end
#[derive(Clone, Copy, Debug)]
pub struct Pflanze {
    pub je: f32,
    pub quer: f32,
    pub lose: [f32; 2],
    pub laengs: bool,
    pub hoch: f32,
    pub halb: f32,
    pub voll: f32,
    pub weit: f32,
    pub stufen: [f32; 2],
}

pub fn pflanze(f: Frucht) -> Option<Pflanze> {
    use Frucht as F;
    let p = |je, quer, lose, hoch, halb, voll, weit, stufen| Pflanze { je, quer, lose, laengs: false, hoch, halb, voll, weit, stufen };
    let laengs = |p: Pflanze| Pflanze { laengs: true, ..p };
    Some(match f {
        F::Weizen => p(0.26, 0.26, [0.8, 0.7], 0.86, 0.20, 13.0, 260.0, [8.0, 27.0]),
        F::Gerste => p(0.26, 0.26, [0.8, 0.7], 0.80, 0.20, 13.0, 250.0, [8.0, 27.0]),
        F::Roggen => p(0.28, 0.28, [0.8, 0.7], 1.30, 0.21, 15.0, 310.0, [9.0, 30.0]),
        F::Hafer => p(0.27, 0.27, [0.8, 0.7], 0.98, 0.21, 13.5, 270.0, [8.0, 28.0]),
        F::Raps => p(0.33, 0.33, [0.75, 0.7], 1.30, 0.27, 16.0, 310.0, [9.0, 32.0]),
        F::Mais => p(0.19, 0.75, [0.4, 0.08], 2.30, 0.42, 24.0, 350.0, [13.0, 42.0]),
        F::Sonnenblumen => p(0.30, 0.70, [0.4, 0.10], 1.90, 0.34, 28.0, 360.0, [15.0, 46.0]),
        F::Rueben => p(0.20, 0.50, [0.3, 0.12], 0.48, 0.30, 15.0, 190.0, [9.0, 28.0]),
        F::Kartoffeln => p(0.34, 0.75, [0.5, 0.12], 0.52, 0.38, 30.0, 210.0, [11.0, 38.0]),
        F::Kohl => p(0.50, 0.60, [0.25, 0.10], 0.40, 0.32, 26.0, 200.0, [12.0, 36.0]),
        F::Lavendel => p(0.48, 1.50, [0.4, 0.06], 0.55, 0.42, 46.0, 260.0, [15.0, 50.0]),
        F::Spargel => p(0.40, 1.50, [0.5, 0.06], 1.10, 0.42, 40.0, 280.0, [15.0, 48.0]),
        F::Wein => laengs(p(1.00, 2.00, [0.0, 0.03], 2.00, 0.52, 125.0, 440.0, [22.0, 70.0])),
        F::Hopfen => laengs(p(1.50, 3.00, [0.1, 0.05], 6.60, 0.45, 150.0, 440.0, [32.0, 100.0])),
        F::Stoppel => laengs(p(0.34, 0.25, [0.5, 0.25], 0.16, 0.19, 9.0, 85.0, [6.0, 18.0])),
        F::Heu => laengs(p(1.00, 6.00, [0.1, 0.04], 0.34, 0.52, 90.0, 260.0, [16.0, 50.0])),
        _ => return None,
    })
}

struct Zeichner {
    m: Netz,
    z: core::cell::Cell<u32>,
    salz: u32,
}

type V = [f32; 3];

/// upright leaves are lit as what they are part of: nearly from above
const AUF: V = [0.0, 0.93, 0.36];

impl Zeichner {
    fn w(&self, a: f32, b: f32) -> f32 {
        self.z.set(self.z.get() + 1);
        a + (b - a) * wuerfel(self.salz * 7001 + self.z.get(), 511)
    }

    /// from below on the left round
    fn viereck(&mut self, p: [V; 4], n: V, feld: u8, u: [f32; 2], v: [f32; 2]) {
        let k = self.m.0.len() as u32;
        let e = |x: f32, y: f32| [(feld % 4) as f32 * 0.25 + 0.25 * (0.01 + 0.98 * x), (feld / 4) as f32 * 0.25 + 0.25 * (0.01 + 0.98 * y)];
        self.m.0.extend(p);
        self.m.1.extend([n; 4]);
        self.m.2.extend([e(u[0], v[0]), e(u[1], v[0]), e(u[1], v[1]), e(u[0], v[1])]);
        self.m.3.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
    }

    /// upright from a to b (x, z), its upper edge moved by `d`
    fn wand(&mut self, a: [f32; 2], b: [f32; 2], y: [f32; 2], d: [f32; 2], n: V, feld: u8, u: [f32; 2]) {
        self.viereck([[a[0], y[0], a[1]], [b[0], y[0], b[1]], [b[0] + d[0], y[1], b[1] + d[1]], [a[0] + d[0], y[1], a[1] + d[1]]], n, feld, u, [1.0, 0.0]);
    }

    /// the same through (x, z), turned by `w`, `halb` to each side
    #[allow(clippy::too_many_arguments)]
    fn karte(&mut self, o: [f32; 2], w: f32, halb: f32, y: [f32; 2], d: [f32; 2], feld: u8, u: [f32; 2]) {
        let (c, s) = (cos(w) * halb, sin(w) * halb);
        let n = if self.m.0.len() % 8 < 4 { 0.36 } else { -0.36 };
        self.wand([o[0] - c, o[1] - s], [o[0] + c, o[1] + s], y, d, [-n * sin(w), AUF[1], n * cos(w)], feld, u);
    }

    /// what one sees of it from above: a patch of its upper side, leaning a little (its light is that of the field's upper side: in a low sun each would
    /// else be lit in its own way, and one saw a pavement of them)
    fn hut(&mut self, o: [f32; 2], halb: f32, y: f32, neigt: f32, feld: u8) {
        let (w, r) = (self.w(0.0, 6.2832), self.w(0.0, 6.2832));
        let (c, s) = (cos(w) * halb, sin(w) * halb);
        let (nx, nz) = (cos(r) * neigt, sin(r) * neigt);
        let p = |a: f32, b: f32| { let (x, z) = (a * c - b * s, a * s + b * c); [o[0] + x, y - nx * x - nz * z, o[1] + z] };
        self.viereck([p(-1.0, -1.0), p(1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0)], [0.0, 1.0, 0.0], feld, [0.0, 1.0], [0.0, 1.0]);
    }
}

/// a crop's plant about its foot (what runs along the row: along x)
pub fn busch(f: Frucht, salz: u32, grob: usize) -> Netz {
    use Frucht as F;
    let Some(p) = pflanze(f) else { return Netz::default() };
    let mut z = Zeichner { m: Netz::default(), z: core::cell::Cell::new(0), salz: salz + 31 * f as u32 };
    let (h, b) = (p.hoch, p.halb);
    match f {
        F::Weizen | F::Gerste | F::Roggen | F::Hafer | F::Raps => {
            let (feld, dach) = match f { F::Gerste => (H_GERSTE, H_AEHREN), F::Hafer => (H_HAFER, H_AEHREN), F::Raps => (H_RAPS, H_RAPSDACH), _ => (H_WEIZEN, H_AEHREN) };
            // (cards through each other, of one or two dozen stalks; far off, where it stands for many, as many more on each)
            let (zahl, breit, teil) = [(6, 0.80, 0.26), (4, 1.0, 0.34), (3, 1.0, 0.90)][grob];
            for k in 0..zahl {
                let w = 3.1416 * k as f32 / zahl as f32 + z.w(-0.25, 0.25);
                let o = [z.w(-0.45, 0.45) * b, z.w(-0.45, 0.45) * b];
                let (d, u, hh) = ([z.w(-0.11, 0.11), z.w(-0.11, 0.11)], z.w(0.0, 1.0 - teil), h * z.w(0.86, 1.08));
                z.karte(o, w, breit * b, [-0.05, hh], d, feld, [u, u + teil]);
            }
            // (between their ears and under them: right before the eye one would see that it is a sheet)
            if grob > 0 {
                let (r, y) = [(1.0, 0.7), (1.34, 0.70), (1.42, 0.76)][grob];
                z.hut([0.0, 0.0], r * b, y * h, 0.34, dach);
            }
        }
        F::Mais => {
            // ---- two cards through each other; near by leaves that arch out of the stalk; far off two plants on a card
            let w0 = z.w(0.0, 1.5);
            for k in 0..2 {
                let w = w0 + 1.5708 * k as f32;
                if grob < 2 {
                    z.karte([0.0, 0.0], w, b, [-0.04, h * z.w(0.92, 1.05)], [0.0, 0.0], H_MAIS, [0.0, 1.0]);
                } else {
                    for s in [-0.5f32, 0.5] {
                        z.karte([s * b * cos(w), s * b * sin(w)], w, 0.62 * b, [-0.04, h * z.w(0.90, 1.05)], [0.0, 0.0], H_MAIS, [0.0, 1.0]);
                    }
                }
            }
            if grob == 0 {
                for k in 0..3 {
                    let w = w0 + 0.8 + 2.1 * k as f32;
                    let y0 = h * (0.34 + 0.18 * k as f32 + z.w(0.0, 0.08));
                    let (c, s) = (cos(w), sin(w));
                    let (qx, qz) = (-s * 0.055, c * 0.055);
                    let q = |t: f32, k: f32| [c * 0.62 * t + qx * k, y0 + 0.62 * (0.75 * t - 1.05 * t * t), s * 0.62 * t + qz * k];
                    for (t0, t1) in [(0.0f32, 0.22f32), (0.22, 0.45), (0.45, 0.70), (0.70, 1.0)] {
                        z.viereck([q(t0, -1.0), q(t1, -1.0), q(t1, 1.0), q(t0, 1.0)], [0.25 * c, 0.95, 0.25 * s], H_MAISBLATT, [t0, t1], [0.80, 0.20]);
                    }
                }
            } else {
                z.hut([0.0, 0.0], [0.0, 0.80, 0.95][grob] * b, 0.72 * h, 0.35, H_KRAUT);
            }
        }
        F::Sonnenblumen => {
            let zahl = [1, 1, 2][grob];
            for i in 0..zahl {
                let o = if zahl == 1 { [0.0, 0.0] } else { [(i as f32 - 0.5) * b, z.w(-0.2, 0.2) * b] };
                let (hh, w) = (h * z.w(0.90, 1.06), z.w(0.0, 3.14));
                let halb = [0.85, 0.85, 0.60][grob] * b;
                z.karte(o, w, halb, [-0.04, hh], [0.0, 0.0], H_STIEL, [0.0, 1.0]);
                if grob < 2 {
                    z.karte(o, w + 1.5708, halb, [-0.04, 0.96 * hh], [0.0, 0.0], H_STIEL, [1.0, 0.0]);
                }
                // ---- the head looks up and to one side (each plant is turned any way)
                let (g, neigt) = ([0.17, 0.18, 0.20][grob] * z.w(0.88, 1.12), z.w(0.35, 0.95));
                let m = [o[0] + 0.07, hh * 0.98, o[1]];
                let t = [sin(neigt), cos(neigt)];
                let e = |a: f32, b: f32| [m[0] - g * b * t[0], m[1] + g * b * t[1], m[2] + g * a];
                z.viereck([e(-1.0, -1.0), e(1.0, -1.0), e(1.0, 1.0), e(-1.0, 1.0)], [0.3 * t[1], 0.9, 0.0], H_SONNE, [0.0, 1.0], [1.0, 0.0]);
            }
            if grob > 0 {
                z.hut([0.0, 0.0], [0.0, 0.85, 1.0][grob] * b, 0.70 * h, 0.3, H_KRAUT);
            }
        }
        F::Rueben | F::Kohl => {
            let feld = if f == F::Kohl { H_KOHL } else { H_RUEBE };
            let blaetter = if f == F::Kohl { [8, 5, 4][grob] } else { [6, 4, 3][grob] };
            let (w0, g) = (z.w(0.0, 6.28), z.w(0.92, 1.08));
            for k in 0..blaetter {
                let t = k as f32 / blaetter as f32;
                let w = w0 + k as f32 * 2.4;
                let (c, s) = (cos(w), sin(w));
                let auf = if f == F::Kohl { 0.25 + 0.95 * t } else { 0.72 + 0.35 * sin(w * 3.0) };
                let lb = h * g * if f == F::Kohl { 0.80 - 0.25 * t } else { 1.0 } * [1.0, 1.1, 1.2][grob];
                let br = lb * if f == F::Kohl { 0.46 } else { [0.30, 0.38, 0.48][grob] };
                let (weg, y1) = (lb * cos(auf), lb * sin(auf));
                let (qx, qz) = (-s * br, c * br);
                z.viereck([[-0.3 * qx, 0.0, -0.3 * qz], [0.3 * qx, 0.0, 0.3 * qz], [c * weg + qx, y1, s * weg + qz], [c * weg - qx, y1, s * weg - qz]], [0.35 * c, 0.9, 0.35 * s], feld, [0.0, 1.0], [1.0, 0.0]);
            }
            if grob == 2 && f == F::Rueben {
                z.hut([0.0, 0.0], 0.75 * b, 0.62 * h, 0.25, H_KRAUT);
            }
        }
        F::Kartoffeln | F::Lavendel | F::Spargel => {
            let (feld, zahl) = match f { F::Kartoffeln => (H_KRAUT, [6, 3, 2]), F::Lavendel => (H_BLAU, [7, 5, 3]), _ => (H_BLAU, [6, 4, 2]) };
            for k in 0..zahl[grob] {
                let w = k as f32 * 3.1416 / zahl[grob] as f32 + z.w(-0.3, 0.3);
                let o = [z.w(-0.12, 0.12), z.w(-0.12, 0.12)];
                let (hh, d) = (h * z.w(0.82, 1.08), z.w(-0.12, 0.12));
                z.karte(o, w, 0.95 * b, [-0.02, hh], [d, d], feld, [0.0, 1.0]);
            }
            if f == F::Kartoffeln {
                z.hut([0.0, 0.0], [0.92, 1.12, 1.22][grob] * b, [0.72, 0.76, 0.80][grob] * h, 0.35, H_KRAUT);
            }
        }
        F::Wein => {
            // ---- a yard of leaves on wires, its stake
            let zahl = [5, 3, 1][grob];
            for i in 0..zahl {
                let x = ((i as f32 + 0.5) / zahl as f32 - 0.5) * 2.0 * b;
                let w = if grob == 2 { 0.0 } else { z.w(-0.6, 0.6) };
                let halb = if grob == 2 { b } else { 0.55 * b / zahl as f32 * 1.9 + 0.10 };
                z.karte([x, z.w(-0.10, 0.10)], w, halb, [0.55 + z.w(-0.08, 0.12), h * z.w(0.92, 1.05)], [0.0, 0.0], H_REBE, [0.0, 1.0]);
            }
            if grob > 0 {
                z.hut([0.0, 0.0], 0.8 * b, 0.86 * h, 0.2, H_REBE);
            }
            if grob < 2 {
                pfosten(&mut z, [-0.96 * b, 0.0], 0.03, 0.98 * h);
            }
        }
        F::Hopfen => {
            // ---- a column on its string
            let zahl = [11, 6, 3][grob];
            for i in 0..zahl {
                let t = i as f32 / zahl as f32;
                let hoch = (h - 0.4) / zahl as f32 * 1.35;
                let y0 = 0.4 + t * (h - 0.4) - 0.15;
                let breit = b * (0.75 + 0.45 * t);
                z.karte([z.w(-0.06, 0.06), z.w(-0.06, 0.06)], i as f32 * 1.1 + z.w(-0.3, 0.3), breit, [y0, (y0 + hoch).min(h)], [0.0, 0.0], H_REBE, [0.0, 1.0]);
            }
        }
        F::Stoppel => {
            for i in 0..[2, 1, 1][grob] {
                let (d, u) = (z.w(-0.02, 0.02), z.w(0.0, 0.5));
                let y = if grob == 0 { (i as f32 - 0.5) * 0.12 } else { 0.0 };
                z.wand([-b, y], [b, y], [-0.02, h * z.w(0.85, 1.1)], [d, d], [0.0, 0.95, 0.3], H_STOPPEL, [u * [1.0, 1.0, 0.1][grob], if grob == 2 { 0.98 } else { u + 0.45 }]);
            }
        }
        F::Heu => {
            // ---- a yard of a swath: a rounded ridge of dry grass
            let n = [6, 4, 3][grob];
            let form = |t: f32, x: f32| { let w = 3.1416 * t; [x, h * sin(w) * (0.86 + 0.14 * sin(x * 9.0)), -0.62 * cos(w)] };
            let halbe = [2, 1, 1][grob];
            for a in 0..halbe {
                let (x0, x1) = (2.0 * b * (a as f32 / halbe as f32 - 0.5), 2.0 * b * ((a + 1) as f32 / halbe as f32 - 0.5));
                for i in 0..n {
                    let (t0, t1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
                    let w = 3.1416 * 0.5 * (t0 + t1);
                    // (the middle of the tuft: there it has no holes)
                    z.viereck([form(t0, x0), form(t0, x1), form(t1, x1), form(t1, x0)], [0.0, sin(w).max(0.35), -cos(w)], H_AEHREN, [0.28, 0.72], [0.28 + 0.44 * t0, 0.28 + 0.44 * t1]);
                }
            }
            for _ in 0..[12, 5, 0][grob] {
                let (x, y) = (z.w(-1.0, 1.0) * b, z.w(-0.75, 0.75));
                let w = z.w(0.0, 3.14);
                z.karte([x, y], w, 0.16, [0.0, h * (1.1 - y.abs())], [0.10, 0.05], H_STOPPEL, [0.2, 0.6]);
            }
        }
        _ => {}
    }
    z.m
}

/// a post: four faces
fn pfosten(z: &mut Zeichner, o: [f32; 2], r: f32, hoch: f32) {
    for (a, b, n) in [([-r, -r], [r, -r], [0.0, 0.3, -1.0]), ([r, r], [-r, r], [0.0, 0.3, 1.0]), ([-r, r], [-r, -r], [-1.0, 0.3, 0.0]), ([r, -r], [r, r], [1.0, 0.3, 0.0])] {
        z.wand([a[0] + o[0], a[1] + o[1]], [b[0] + o[0], b[1] + o[1]], [-0.2, hoch], [0.0, 0.0], n, H_STIEL, [0.49, 0.51]);
    }
}

/// the mean colour (linear) of what one sees of a crop from a little above, plant beside plant as they stand; `p`: the picture
/// (the land's map paints the same crop from afar: `arten` makes the two alike)
pub fn gesehen(p: &[u8], f: Frucht) -> [f32; 3] {
    const G: usize = 128;
    // (35 degrees over the horizon, across the rows)
    let (sn, cs) = (0.574f32, 0.819f32);
    let Some(b) = pflanze(f) else { return [0.0; 3] };
    // ---- a piece of the field that goes on beside itself
    let (na, nq) = (((2.4 / b.je) as i32).max(1), ((2.4 / b.quer) as i32).max(1));
    let (lang, breit) = (na as f32 * b.je, nq as f32 * b.quer);
    let hoch = breit * sn;
    let mut m = Netz::default();
    for i in 0..na * nq {
        let g = busch(f, 1 + (i % 3) as u32, 1);
        let w = |k: u32| wuerfel(i as u32, 900 + k);
        let (x, z) = (((i % na) as f32 + 0.5 + (w(0) - 0.5) * b.lose[0]) * b.je, ((i / na) as f32 + 0.5 + (w(1) - 0.5) * b.lose[1]) * b.quer);
        let d = if b.laengs { 0.0 } else { 6.2832 * w(2) };
        let (c, s) = (cos(d), sin(d));
        let k = m.0.len() as u32;
        m.0.extend(g.0.iter().map(|q| [x + q[0] * c - q[2] * s, q[1], z + q[0] * s + q[2] * c]));
        m.2.extend(g.2);
        m.3.extend(g.3.iter().map(|n| n + k));
    }
    let mut tief = vec![f32::MAX; G * G];
    let mut farbe = vec![[0.0f32; 3]; G * G];
    // on the screen: across, up, away
    let ort = |i: usize| { let q = m.0[i]; [q[0], q[1] * cs + q[2] * sn, q[2] * cs - q[1] * sn] };
    let (fx, fy) = (G as f32 / lang, G as f32 / hoch);
    for t in m.3.chunks_exact(3) {
        let i = [t[0] as usize, t[1] as usize, t[2] as usize];
        let (a, c, d) = (ort(i[0]), ort(i[1]), ort(i[2]));
        let gross = (c[0] - a[0]) * (d[1] - a[1]) - (d[0] - a[0]) * (c[1] - a[1]);
        if gross.abs() < 1e-7 {
            continue;
        }
        let rand = |k: usize, z: f32, o: fn(f32, f32) -> f32| floor_i(o(o(a[k], c[k]), d[k]) * z);
        for y in rand(1, fy, f32::min)..=rand(1, fy, f32::max) {
            for x in rand(0, fx, f32::min)..=rand(0, fx, f32::max) {
                let (u, v) = ((x as f32 + 0.5) / fx, (y as f32 + 0.5) / fy);
                let w1 = ((u - a[0]) * (d[1] - a[1]) - (d[0] - a[0]) * (v - a[1])) / gross;
                let w2 = ((c[0] - a[0]) * (v - a[1]) - (u - a[0]) * (c[1] - a[1])) / gross;
                let w0 = 1.0 - w1 - w2;
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }
                // (the next piece behind it goes on the same way)
                let (q, n) = (y.rem_euclid(G as i32), y.div_euclid(G as i32));
                let weg = w0 * a[2] + w1 * c[2] + w2 * d[2] - n as f32 * breit * cs;
                let at = q as usize * G + x.rem_euclid(G as i32) as usize;
                if weg >= tief[at] {
                    continue;
                }
                let uv = [0, 1].map(|k| { let t = w0 * m.2[i[0]][k] + w1 * m.2[i[1]][k] + w2 * m.2[i[2]][k]; ((t - floor_i(t) as f32) * blatt::N as f32) as usize % blatt::N });
                let o = 4 * (uv[1] * blatt::N + uv[0]);
                if p[o + 3] < 128 {
                    continue;
                }
                tief[at] = weg;
                farbe[at] = crate::bild_land::karte::pinsel::lin([p[o], p[o + 1], p[o + 2]].map(|v| v as f64 / 255.0));
            }
        }
    }
    let da = tief.iter().filter(|t| **t < f32::MAX).count();
    let s = farbe.iter().fold([0.0f32; 3], |s, f| core::array::from_fn(|k| s[k] + f[k]));
    s.map(|s| s / da.max(1) as f32)
}

/// how much lighter a crop's plants have to be than its field on the map to look as light as that: they shade each other, light comes through them
/// (measured: game2 --felder --farben)
fn licht(f: Frucht) -> [f32; 3] {
    use Frucht as F;
    match f {
        F::Mais => [1.98, 1.76, 4.00],
        F::Sonnenblumen => [1.10, 1.42, 5.40],
        F::Wein | F::Hopfen => [2.30, 1.85, 4.60],
        F::Weizen => [1.40, 1.50, 2.20],
        F::Gerste => [1.38, 1.44, 2.50],
        F::Roggen => [1.44, 1.52, 2.30],
        F::Hafer => [1.30, 1.32, 2.25],
        F::Raps => [1.46, 1.55, 2.70],
        F::Rueben => [1.52, 1.42, 2.90],
        F::Kartoffeln => [1.50, 1.22, 3.30],
        F::Kohl => [1.22, 1.16, 1.60],
        F::Spargel | F::Lavendel => [1.32, 1.34, 2.00],
        _ => [1.08, 1.14, 1.50],
    }
}

/// the kinds of the fields; where: beete.rs
pub fn arten(r: &mut Renderer) -> gpu::Result<Vec<PlantKind>> {
    let bc7 = r.compressed_textures();
    let texel = bild();
    let atlas = Bild::neu(blatt::N, true, bc7, stufen(&texel), 2);
    let t = TextureRef { texture: atlas.mit(|l| r.add_texture_levels(l))?, sampling: Sampling::LINEAR };
    let mut out = Vec::new();
    for f in FRUECHTE {
        use Frucht as F;
        let Some(p) = pflanze(f) else { continue };
        let mut netze = [MeshId(0); 3];
        for (g, n) in netze.iter_mut().enumerate() {
            *n = netz_hin(r, &busch(f, 1 + g as u32, g))?;
        }
        // ---- as a whole it has the colour its field has on the land's map.  (Where the ground shows between the rows the plants are what the map has on top)
        let ist = gesehen(&texel, f);
        let a = super::aussehen(f as usize);
        let lin = crate::bild_land::karte::pinsel::lin;
        let (mittel, oben) = (lin(super::mittel(f as usize)), lin(if a.2 < 50.0 { a.1 } else { super::mittel(f as usize) }));
        let l = licht(f);
        // (what it is made lighter by in each colour, not too different from the green: else a yellow field has blue stalks)
        let mal: [f32; 3] = core::array::from_fn(|k| l[k] * oben[k] / ist[k].max(0.01));
        let mal = [mal[0].clamp(0.68 * mal[1], 1.45 * mal[1]), mal[1], mal[2].clamp(0.60 * mal[1], 1.30 * mal[1])];
        let gleich: [f32; 3] = core::array::from_fn(|k| mal[k] / mittel[k].max(1e-3));
        if crate::flag("--feldfarben") {
            crate::out(&alloc::format!("  {f:?}: {ist:.3?} auf der Karte {oben:.3?}, mal {gleich:.2?}\n"));
        }
        let mut m = Material::textured(t);
        m.base_color = [gleich[0], gleich[1], gleich[2], 1.0];
        (m.roughness, m.alpha_cutoff) = (0.95, Some(0.5));
        let mut d = MaterialDesc::new(m);
        d.double_sided = true;
        let s = r.add_material_desc(&d)?;
        let mut a = PlantKind::new(vec![PlantLevel::new(&[(netze[0], s)], p.stufen[0]), PlantLevel::new(&[(netze[1], s)], p.stufen[1]), PlantLevel::new(&[(netze[2], s)], 0.0)], p.hoch);
        let mut reihen = PlantRows::new(1 << f as u32, p.quer);
        (reihen.loose, reihen.along) = (p.lose, p.laengs);
        a.rows = Some(reihen);
        (a.spacing, a.density, a.full, a.reach, a.grow, a.broad) = (p.je, 1.0, p.voll, p.weit, 1.0, p.halb);
        (a.layers, a.from, a.to, a.steepest) = ([1.0; 4], 0.0, 0.1, 1.6);
        (a.toned, a.tints, a.ground) = (1.0, [[0.955, 0.96, 0.97], [1.045, 1.04, 1.03]], 0.85);
        // (corn stands close and even; what stands apart is lit leaf by leaf)
        let eng = f as usize <= F::Raps as usize && f != F::Mais || matches!(f, F::Rueben | F::Kartoffeln | F::Stoppel | F::Heu);
        (a.size, a.upright, a.soft, a.foot) = ([0.90, 1.08], 0.85, if eng { 0.72 } else { 0.45 }, 0.42);
        (a.sway, a.through) = match f {
            F::Weizen | F::Gerste | F::Hafer => (0.15, 0.30),
            F::Roggen => (0.24, 0.30),
            F::Raps => (0.12, 0.30),
            F::Mais | F::Sonnenblumen => (0.16, 0.42),
            F::Spargel => (0.14, 0.40),
            F::Wein | F::Hopfen => (0.03, 0.42),
            F::Stoppel | F::Heu => (0.0, 0.15),
            _ => (0.03, 0.30),
        };
        // (stalks fall, leaves near the ground are pressed down, a post breaks: vines and hops fall as a whole)
        (a.falls, a.lies) = match f { F::Rueben | F::Kohl | F::Kartoffeln | F::Heu | F::Stoppel => (0.0, 0.85), F::Lavendel => (0.35, 0.7), _ => (1.0, 0.0) };
        a.near = match f { F::Mais | F::Sonnenblumen => 0.55, F::Hopfen | F::Wein => 0.45, _ if p.hoch > 0.7 => 0.35, _ => 0.0 };
        a.seed = 600 + 7 * f as u32;
        a.on = if f == F::Heu { 1 << W_WEIDE } else { 1 << W_FRUCHT };
        if matches!(f, F::Mais | F::Sonnenblumen | F::Wein | F::Hopfen) {
            a.shadow = Some(2);
        }
        out.push(a);
    }
    // ---- what stands in the corn along a field's edge: poppies, cornflowers
    let korn = 1 << Frucht::Weizen as u32 | 1 << Frucht::Gerste as u32 | 1 << Frucht::Roggen as u32 | 1 << Frucht::Hafer as u32;
    let stoff = |r: &mut Renderer, c: [f32; 3]| -> gpu::Result<render3d::MaterialId> {
        let mut d = MaterialDesc::new(Material { roughness: 0.95, ..Material::color(c[0], c[1], c[2]) });
        d.double_sided = true;
        r.add_material_desc(&d)
    };
    let (weiss, stiele) = (stoff(r, [1.0; 3])?, stoff(r, [0.12, 0.17, 0.05])?);
    for (k, (gross, farben)) in [(0.075, [[0.62, 0.030, 0.012], [0.80, 0.060, 0.020]]), (0.045, [[0.050, 0.085, 0.42], [0.10, 0.14, 0.62]])].into_iter().enumerate() {
        let (kopf, stiel) = crate::kraut::blueten(r, 4, 0.16, 0.86, gross, 5, 631 + k as u64)?;
        let mut a = PlantKind::new(vec![PlantLevel::new(&[(kopf, weiss), (stiel, stiele)], 0.0)], 0.86);
        let mut reihen = PlantRows::new(korn, 0.42);
        reihen.edge = 2.6;
        a.rows = Some(reihen);
        (a.spacing, a.density, a.full, a.reach, a.grow) = (0.42, 0.55, 22.0, 90.0, 1.8);
        (a.layers, a.from, a.to, a.steepest) = ([1.0; 4], 0.0, 0.1, 1.6);
        (a.size, a.sway, a.foot, a.soft, a.falls) = ([0.75, 1.12], 0.14, 0.3, 0.7, 1.0);
        (a.tints, a.through, a.ground, a.seed) = (farben, 0.4, 0.7, 760 + 9 * k as u32);
        (a.patch, a.patches) = (17.0, 0.42);
        a.on = 1 << W_FRUCHT;
        out.push(a);
    }
    // ---- the hops' poles
    let mut z = Zeichner { m: Netz::default(), z: core::cell::Cell::new(0), salz: 5 };
    let hoch = pflanze(Frucht::Hopfen).map_or(6.6, |p| p.hoch) + 0.25;
    pfosten(&mut z, [0.0, 0.0], 0.08, hoch);
    let holz = {
        let mut m = Material::textured(t);
        (m.base_color, m.roughness, m.alpha_cutoff) = ([0.55, 0.42, 0.62, 1.0], 0.95, Some(0.5));
        r.add_material_desc(&MaterialDesc::new(m))?
    };
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(netz_hin(r, &z.m)?, holz)], 0.0)], hoch);
    let mut reihen = PlantRows::new(1 << Frucht::Hopfen as u32, 9.0);
    reihen.loose = [0.0; 2];
    a.rows = Some(reihen);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (9.0, 1.0, 420.0, 440.0, 1.0);
    (a.layers, a.from, a.to, a.steepest, a.size, a.upright, a.sway, a.ground, a.falls, a.seed) = ([1.0; 4], 0.0, 0.1, 1.6, [1.0, 1.0], 1.0, 0.0, 0.2, 1.0, 790);
    a.on = 1 << W_FRUCHT;
    out.push(a);
    Ok(out)
}

// bild_land/haeuser/moebel -- what stands in the rooms (landstrich::aufbau, `Aufbau::moebel`): beds with their bedding, cupboards with doors, stoves with a pipe,
// shelves with boxes, desks, benches, a school's benches, machines, racks, a hall's crane.  Each from a few boxes in the light of its place (innen.rs), nothing of a picture.
//
//   moebel     all of a building that still stand: what lost its floor fell, what is of wood burnt where it burnt; in a building that was hit chairs lie on
//              their sides, tables stand askew
//
// The kinds count as landstrich's table does (`Moebel::art`); one it does not know is a box.

use alloc::vec::Vec;

use landstrich::aufbau::{Fuell, Moebel, Rolle};

use super::farben::raum as f;
use super::form::{mal, plus, wuerfel, Bauplatz, V};
use super::innen::Raumbild;
use super::schnitt::{Blaetter, WEG};

/// a piece's own frame: along its front, up, the way it looks
struct Platz<'a, 'b, 'c> {
    bp: &'a mut Bauplatz,
    r: &'b mut Raumbild<'c>,
    o: V,
    u: V,
    h: V,
    v: V,
    salz: u32,
}

impl Platz<'_, '_, '_> {
    fn w(&self, k: u32) -> f32 {
        wuerfel(self.salz, k)
    }

    /// a box from, to along the three
    fn k(&mut self, c: u8, x: [f32; 2], y: [f32; 2], z: [f32; 2]) {
        let m = [0.5 * (x[0] + x[1]), 0.5 * (y[0] + y[1]), 0.5 * (z[0] + z[1])];
        let o = plus(self.o, plus(mal(self.u, m[0]), plus(mal(self.h, m[1]), mal(self.v, m[2]))));
        self.r.quader(self.bp, c, o, mal(self.u, 0.5 * (x[1] - x[0])), mal(self.h, 0.5 * (y[1] - y[0])), mal(self.v, 0.5 * (z[1] - z[0])));
    }

    /// is there a wall behind a place of its back: one that stands, no window
    fn wand_dahinter(&self, x: f32, y: f32, z: f32) -> bool {
        let q = plus(self.o, plus(mal(self.u, x), plus(mal(self.h, y), mal(self.v, z - 0.02))));
        self.r.bl.v.iter().filter(|b| matches!(b.t.rolle, Rolle::Aussen | Rolle::Innen) && b.e.n[1].abs() < 0.3 && super::form::punkt(b.e.n, self.v).abs() > 0.9).all(|b| {
            let d = super::form::minus(q, b.e.o);
            let (x, y, n) = (super::form::punkt(d, b.e.u), super::form::punkt(d, b.e.v), super::form::punkt(d, b.e.n));
            // (sheets that are not at its back say nothing)
            if n.abs() > 0.55 || x < 0.0 || y < 0.0 || x > b.l[0] || y > b.l[1] {
                return true;
            }
            let (i, j) = b.kern.kachel(x, y);
            let k = b.t.nr(i, j);
            matches!(self.r.bl.w.a.fuell[k], Fuell::Stoff | Fuell::Leer) && self.r.bl.w.stand[k] < WEG
        })
    }

    /// four legs so thick under what is `a` broad, `b` deep (halves)
    fn beine(&mut self, c: u8, a: f32, b: f32, hoch: f32, d: f32) {
        for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let (x, z) = (x * (a - d), z * (b - d));
            self.k(c, [x - 0.5 * d, x + 0.5 * d], [0.0, hoch], [z - 0.5 * d, z + 0.5 * d]);
        }
    }

    /// doors before a body: how many side by side, their knobs
    fn tueren(&mut self, c: u8, zahl: usize, a: f32, y: [f32; 2], vorn: f32) {
        let je = 2.0 * a / zahl as f32;
        for i in 0..zahl {
            let x0 = -a + i as f32 * je;
            self.k(c, [x0 + 0.012, x0 + je - 0.012], [y[0] + 0.012, y[1] - 0.012], [vorn, vorn + 0.018]);
            let k = if i & 1 == 0 && zahl > 1 { x0 + je - 0.06 } else { x0 + 0.06 };
            let m = 0.5 * (y[0] + y[1]);
            self.k(f::STAHL, [k - 0.012, k + 0.012], [m - 0.05, m + 0.05], [vorn + 0.018, vorn + 0.04]);
        }
    }
}

/// does it burn
fn brennt(art: u8) -> bool {
    !matches!(art, 6 | 11 | 13 | 15 | 18 | 19 | 20 | 25 | 26 | 27 | 29 | 30 | 31 | 33)
}

/// is the floor under a place gone
fn faellt(bl: &Blaetter, p: V) -> bool {
    bl.v.iter().filter(|b| b.t.rolle == Rolle::Decke && b.e.n[1].abs() > 0.9).any(|b| {
        let d = super::form::minus(p, b.e.o);
        let (x, y) = (super::form::punkt(d, b.e.u), super::form::punkt(d, b.e.v));
        d[1] > -0.35 && d[1] < 0.55 && x > 0.0 && y > 0.0 && x < b.l[0] && y < b.l[1] && b.kern.weg(x, y)
    })
}

pub fn moebel(bp: &mut Bauplatz, r: &mut Raumbild, getroffen: bool) {
    let bl = r.bl;
    for (n, m) in bl.w.a.moebel.iter().enumerate() {
        let o = plus(bl.null, m.ort);
        if r.brand && brennt(m.art) || faellt(bl, plus(o, [0.0, 0.05, 0.0])) {
            continue;
        }
        // (a crane, its rails: they hang from walls that still stand, from one end to the other)
        if getroffen && matches!(m.art, 30 | 31) && !landstrich::aufbau::moebel::haengt(&bl.w.a, m, &|k| bl.w.stand[k] < WEG) {
            continue;
        }
        let salz = r.salz ^ (n as u32 + 77).wrapping_mul(0x9E37_79B9);
        let w = |k: u32| wuerfel(salz, k);
        // (askew where a shell went off)
        let dreh = if getroffen && !matches!(m.art, 5 | 13 | 15 | 16 | 22 | 23 | 25 | 26 | 27 | 29 | 30 | 31 | 33) { 0.5 * (w(1) - 0.5) * w(2) } else { 0.0 };
        let (s, c) = landstrich::math::sin_cos(dreh);
        let hin = (m.hin.0 * c - m.hin.1 * s, m.hin.0 * s + m.hin.1 * c);
        let (mut u, mut h, v) = ([hin.1, 0.0, -hin.0], [0.0, 1.0, 0.0], [hin.0, 0.0, hin.1]);
        let mut o = o;
        if getroffen && (m.art == 3 && w(3) < 0.45 || m.art == 12 && w(3) < 0.2) {
            // (it lies on its side)
            o = plus(o, mal(h, m.halb[0]));
            (u, h) = (mal(h, -1.0), u);
        }
        stueck(&mut Platz { bp, r, o, u, h, v, salz }, m);
    }
}

fn stueck(p: &mut Platz, m: &Moebel) {
    let [a, halb, b] = m.halb;
    let hoch = 2.0 * halb;
    let holz = [f::NUSS, f::BUCHE, f::DIELE, f::BALKEN][(p.w(10) * 4.0) as usize % 4];
    let stoff = [f::STOFF_ROT, f::STOFF_BLAU, f::SALBEI, f::OCKER, f::TAUBE][(p.w(11) * 5.0) as usize % 5];
    match m.art {
        // ---- a bed: frame, mattress, a pillow, a blanket that hangs over
        0 => {
            p.k(holz, [-a, a], [0.0, 0.30], [-b, b]);
            p.k(holz, [-a, a], [0.0, hoch + 0.35], [-b, -b + 0.05]);
            p.k(holz, [-a, a], [0.0, hoch], [b - 0.05, b]);
            p.k(f::GIPS, [-a + 0.04, a - 0.04], [0.30, 0.44], [-b + 0.05, b - 0.05]);
            let zahl = if a > 0.62 { 2 } else { 1 };
            for i in 0..zahl {
                let x = (i as f32 + 0.5) / zahl as f32 * 2.0 * (a - 0.06) - (a - 0.06);
                p.k(f::CREME, [x - 0.27, x + 0.27], [0.44, 0.55], [-b + 0.10, -b + 0.48]);
            }
            p.k(stoff, [-a - 0.012, a + 0.012], [0.22, 0.50], [-b + 0.62 + 0.3 * p.w(12), b - 0.07]);
        }
        // ---- a cupboard: feet, body, doors, a ledge on top
        1 | 20 => {
            let (c, t) = if m.art == 20 { (f::STAHL, f::TAUBE) } else { (holz, holz) };
            p.k(c, [-a, a], [0.06, hoch - 0.05], [-b, b - 0.02]);
            p.k(c, [-a + 0.04, a - 0.04], [0.0, 0.06], [-b + 0.04, b - 0.06]);
            p.tueren(t, ((2.0 * a / if m.art == 20 { 0.32 } else { 0.55 }) as usize).max(1), a, [0.08, hoch - 0.06], b - 0.02);
            p.k(c, [-a - 0.03, a + 0.03], [hoch - 0.05, hoch], [-b, b + 0.03]);
        }
        // ---- a table, now and then with a cloth, plates, a lamp
        2 => {
            p.k(holz, [-a, a], [hoch - 0.035, hoch], [-b, b]);
            p.k(holz, [-a + 0.06, a - 0.06], [hoch - 0.12, hoch - 0.035], [-b + 0.06, b - 0.06]);
            p.beine(holz, a - 0.03, b - 0.03, hoch - 0.035, 0.06);
            if p.w(13) < 0.4 {
                p.k(f::CREME, [-a - 0.01, a + 0.01], [hoch - 0.20, hoch + 0.006], [-b - 0.01, b + 0.01]);
            }
            for i in 0..3u32 {
                let (x, z) = ((p.w(20 + i) - 0.5) * 1.5 * a, (p.w(30 + i) - 0.5) * 1.3 * b);
                p.k(if i == 0 { f::STOFF_BLAU } else { f::GIPS }, [x - 0.07, x + 0.07], [hoch + 0.006, hoch + if i == 0 { 0.17 } else { 0.03 }], [z - 0.07, z + 0.07]);
            }
        }
        // ---- a chair
        3 => {
            let sitz = 0.45f32.min(0.55 * hoch);
            p.k(holz, [-a, a], [sitz - 0.03, sitz], [-b, b]);
            p.beine(holz, a, b, sitz - 0.03, 0.035);
            for x in [-a + 0.02, a - 0.02] {
                p.k(holz, [x - 0.018, x + 0.018], [sitz, hoch], [-b, -b + 0.035]);
            }
            for y in [0.62f32, 0.88] {
                p.k(holz, [-a, a], [y * hoch, y * hoch + 0.07], [-b + 0.006, -b + 0.028]);
            }
        }
        // ---- a sofa
        4 => {
            p.k(stoff, [-a, a], [0.08, 0.40], [-b, b]);
            p.k(stoff, [-a, a], [0.40, hoch], [-b, -b + 0.24]);
            for x in [-1.0f32, 1.0] {
                p.k(stoff, if x < 0.0 { [-a, -a + 0.18] } else { [a - 0.18, a] }, [0.40, 0.60], [-b + 0.2, b]);
            }
            let zahl = ((2.0 * a - 0.36) / 0.7).max(1.0) as usize;
            for i in 0..zahl {
                let je = (2.0 * a - 0.38) / zahl as f32;
                let x = -a + 0.19 + i as f32 * je;
                p.k(stoff, [x + 0.01, x + je - 0.01], [0.40, 0.50], [-b + 0.24, b - 0.01]);
            }
            p.k(holz, [-a + 0.08, a - 0.08], [0.0, 0.08], [-b + 0.08, b - 0.08]);
        }
        // ---- a kitchen: cupboards, a top, a sink with its tap, a stove's plates, cupboards on the wall
        5 => {
            p.k(f::GIPS, [-a, a], [0.08, hoch - 0.04], [-b, b - 0.04]);
            p.tueren(f::CREME, (2.0 * a / 0.55).max(1.0) as usize, a, [0.10, hoch - 0.05], b - 0.04);
            p.k(f::STAHL, [-a, a], [hoch - 0.04, hoch], [-b, b]);
            let x = (0.5 - p.w(14)) * a;
            p.k(f::KACHEL, [x - 0.26, x + 0.26], [hoch, hoch + 0.012], [-0.6 * b, 0.6 * b]);
            p.k(f::BETON, [x - 0.21, x + 0.21], [hoch + 0.012, hoch + 0.016], [-0.45 * b, 0.45 * b]);
            p.k(f::STAHL, [x - 0.012, x + 0.012], [hoch, hoch + 0.22], [-0.8 * b, -0.8 * b + 0.024]);
            p.k(f::STAHL, [x - 0.012, x + 0.012], [hoch + 0.20, hoch + 0.22], [-0.8 * b, -0.35 * b]);
            p.k(f::RUSS, [-a + 0.05, -a + 0.55], [hoch, hoch + 0.012], [-0.8 * b, 0.8 * b]);
            if p.w(15) < 0.7 {
                // (as many of them side by side as there is wall for: none before a window)
                let zahl = (2.0 * a / 0.55).max(1.0) as usize;
                let je = 2.0 * a / zahl as f32;
                let da: Vec<bool> = (0..zahl).map(|i| { let x = -a + i as f32 * je; [0.02, 0.5 * je, je - 0.02].iter().all(|d| p.wand_dahinter(x + d, 1.45, -b) && p.wand_dahinter(x + d, 2.0, -b)) }).collect();
                let mut i = 0;
                while i < zahl {
                    let von = i;
                    while i < zahl && da[i] {
                        i += 1;
                    }
                    if i > von {
                        let (x0, x1) = (-a + von as f32 * je, -a + i as f32 * je);
                        p.k(f::GIPS, [x0, x1], [1.45, 2.05], [-b, -b + 0.32]);
                        let alt = p.o;
                        p.o = plus(p.o, mal(p.u, 0.5 * (x0 + x1)));
                        p.tueren(f::CREME, i - von, 0.5 * (x1 - x0), [1.46, 2.04], -b + 0.32);
                        p.o = alt;
                    }
                    i = i.max(von + 1);
                }
            }
        }
        // ---- a tiled stove, an iron one, its pipe into the wall
        6 => {
            if p.w(16) < 0.5 {
                let c = [f::SALBEI, f::NUSS, f::KACHEL, f::TAUBE][(p.w(17) * 4.0) as usize % 4];
                p.k(c, [-a, a], [0.10, 0.62 * hoch], [-b, b]);
                p.k(c, [-0.86 * a, 0.86 * a], [0.62 * hoch, hoch - 0.06], [-0.86 * b, 0.86 * b]);
                p.k(c, [-0.95 * a, 0.95 * a], [hoch - 0.06, hoch], [-0.95 * b, 0.95 * b]);
                p.k(c, [-1.04 * a, 1.04 * a], [0.0, 0.10], [-1.04 * b, 1.04 * b]);
                p.k(f::RUSS, [-0.16, 0.16], [0.22, 0.46], [b, b + 0.015]);
            } else {
                p.beine(f::RUSS, 0.8 * a, 0.8 * b, 0.16, 0.05);
                p.k(f::RUSS, [-0.8 * a, 0.8 * a], [0.16, 0.95], [-0.8 * b, 0.8 * b]);
                p.k(f::STAHL, [-0.86 * a, 0.86 * a], [0.95, 0.99], [-0.86 * b, 0.86 * b]);
                p.k(f::STAHL, [-0.15, 0.15], [0.34, 0.60], [0.8 * b, 0.8 * b + 0.015]);
                p.k(f::RUSS, [-0.07, 0.07], [0.99, 2.05], [-0.5 * b - 0.07, -0.5 * b + 0.07]);
                p.k(f::RUSS, [-0.07, 0.07], [1.91, 2.05], [-b, -0.5 * b]);
            }
        }
        // ---- a shelf with what is on it
        7 => {
            for x in [-a, a - 0.03] {
                p.k(holz, [x, x + 0.03], [0.0, hoch], [-b, b]);
            }
            let zahl = (hoch / 0.42).max(2.0) as usize;
            for i in 0..=zahl {
                let y = (hoch - 0.03) * i as f32 / zahl as f32;
                p.k(holz, [-a + 0.03, a - 0.03], [y, y + 0.028], [-b, b]);
                if i == zahl {
                    break;
                }
                let mut x = -a + 0.06;
                for k in 0..7u32 {
                    let w = |p: &Platz, m: u32| p.w(100 + (i as u32 * 7 + k) * 5 + m);
                    let l = 0.07 + 0.32 * w(p, 0) * w(p, 0);
                    if x + l > a - 0.06 {
                        break;
                    }
                    if w(p, 1) < 0.72 {
                        let c = [f::DIELE, f::BUCHE, f::GIPS, f::STOFF_ROT, f::STOFF_BLAU, f::OCKER][(w(p, 2) * 6.0) as usize % 6];
                        p.k(c, [x, x + l], [y + 0.028, y + 0.10 + 0.24 * w(p, 3)], [-0.85 * b, 0.6 * b]);
                    }
                    x += l + 0.03 + 0.10 * w(p, 4);
                }
            }
        }
        // ---- a counter: panels, a top that stands out
        8 => {
            p.k(holz, [-a, a], [0.08, hoch - 0.05], [-b, b - 0.05]);
            p.k(f::RUSS, [-a + 0.02, a - 0.02], [0.0, 0.08], [-b + 0.05, b - 0.10]);
            let zahl = (2.0 * a / 0.7).max(1.0) as usize;
            for i in 0..zahl {
                let je = 2.0 * a / zahl as f32;
                let x = -a + i as f32 * je;
                p.k(holz, [x + 0.05, x + je - 0.05], [0.16, hoch - 0.14], [b - 0.05, b - 0.03]);
            }
            p.k(f::BUCHE, [-a - 0.04, a + 0.04], [hoch - 0.05, hoch], [-b, b + 0.04]);
            let x = (p.w(18) - 0.5) * a;
            p.k(f::STAHL, [x - 0.18, x + 0.18], [hoch, hoch + 0.24], [-0.6 * b, 0.4 * b]);
        }
        // ---- a desk: drawers at one side, papers, a screen or a lamp
        9 => {
            p.k(holz, [-a, a], [hoch - 0.035, hoch], [-b, b]);
            p.k(holz, [-a + 0.03, -a + 0.45], [0.05, hoch - 0.035], [-b + 0.04, b - 0.04]);
            for i in 0..3 {
                let y = 0.10 + 0.19 * i as f32;
                p.k(f::BUCHE, [-a + 0.05, -a + 0.43], [y, y + 0.17], [b - 0.04, b - 0.025]);
            }
            p.k(holz, [a - 0.05, a - 0.01], [0.0, hoch - 0.035], [-b + 0.03, b - 0.03]);
            for i in 0..3u32 {
                let (x, z) = ((p.w(40 + i) - 0.4) * a, (p.w(44 + i) - 0.5) * b);
                p.k(f::GIPS, [x - 0.105, x + 0.105], [hoch, hoch + 0.004 + 0.03 * p.w(48 + i)], [z - 0.15, z + 0.15]);
            }
            if p.w(19) < 0.6 {
                p.k(f::RUSS, [-0.24, 0.24], [hoch + 0.10, hoch + 0.42], [-0.6 * b, -0.6 * b + 0.04]);
                p.k(f::STAHL, [-0.09, 0.09], [hoch, hoch + 0.10], [-0.6 * b - 0.05, -0.6 * b + 0.10]);
            }
        }
        // ---- a workbench: a vice, tools
        10 => {
            p.k(f::DIELE, [-a, a], [hoch - 0.08, hoch], [-b, b]);
            p.beine(f::BALKEN, a - 0.04, b - 0.04, hoch - 0.08, 0.10);
            p.k(f::DIELE, [-a + 0.08, a - 0.08], [0.22, 0.26], [-b + 0.06, b - 0.06]);
            p.k(f::STAHL, [0.6 * a - 0.08, 0.6 * a + 0.08], [hoch, hoch + 0.16], [b - 0.24, b + 0.05]);
            for i in 0..5u32 {
                let (x, z) = ((p.w(50 + i) - 0.65) * 1.3 * a, (p.w(56 + i) - 0.5) * 1.2 * b);
                p.k([f::STAHL, f::RUSS, f::STOFF_ROT][i as usize % 3], [x - 0.03, x + 0.04 + 0.16 * p.w(62 + i)], [hoch, hoch + 0.03 + 0.10 * p.w(68 + i)], [z - 0.03, z + 0.03]);
            }
            p.k(f::DIELE, [-a, a], [hoch + 0.35, hoch + 1.05], [-b, -b + 0.02]);
        }
        // ---- a machine: a bed, a head, a wheel's cover, a panel
        11 => {
            p.k(f::SALBEI, [-a, a], [0.0, 0.45 * hoch], [-0.8 * b, 0.8 * b]);
            p.k(f::STAHL, [-0.95 * a, 0.95 * a], [0.45 * hoch, 0.52 * hoch], [-0.6 * b, 0.6 * b]);
            p.k(f::SALBEI, [-a, -0.45 * a], [0.45 * hoch, hoch], [-0.75 * b, 0.65 * b]);
            p.k(f::SALBEI, [0.55 * a, 0.9 * a], [0.52 * hoch, 0.8 * hoch], [-0.5 * b, 0.5 * b]);
            p.k(f::STAHL, [-0.45 * a, 0.55 * a], [0.62 * hoch, 0.68 * hoch], [-0.06, 0.06]);
            p.k(f::RUSS, [-0.9 * a, -0.55 * a], [0.62 * hoch, 0.9 * hoch], [0.65 * b, 0.65 * b + 0.03]);
            p.k(f::STOFF_ROT, [-0.75 * a, -0.68 * a], [0.70 * hoch, 0.70 * hoch + 0.06], [0.65 * b + 0.03, 0.65 * b + 0.06]);
        }
        // ---- a crate: boards with gaps, ledges
        12 => {
            p.k(f::DIELE, [-a + 0.02, a - 0.02], [0.05, hoch - 0.02], [-b + 0.02, b - 0.02]);
            for y in [0.0f32, 0.42, 0.84] {
                p.k(f::BUCHE, [-a, a], [y * hoch, (y + 0.14) * hoch], [-b, b]);
            }
        }
        // ---- a basin: a rim, water in it
        13 => {
            for (x, z) in [([-a, a], [-b, -b + 0.35]), ([-a, a], [b - 0.35, b]), ([-a, -a + 0.35], [-b + 0.35, b - 0.35]), ([a - 0.35, a], [-b + 0.35, b - 0.35])] {
                p.k(f::KACHEL, x, [0.0, hoch], z);
            }
            p.k(f::HIMMEL, [-a + 0.35, a - 0.35], [0.0, 0.75 * hoch], [-b + 0.35, b - 0.35]);
        }
        // ---- a bench (of a church): seat, back, cheeks
        14 => {
            p.k(holz, [-a, a], [0.42, 0.46], [-b + 0.05, b - 0.04]);
            p.k(holz, [-a, a], [0.55, hoch], [-b, -b + 0.04]);
            for x in [-a, a - 0.05] {
                p.k(holz, [x, x + 0.05], [0.0, hoch], [-b, b]);
            }
        }
        // ---- an altar: a stone table, a cloth, candles
        15 => {
            p.k(f::MOERTEL, [-0.92 * a, 0.92 * a], [0.0, hoch - 0.12], [-0.85 * b, 0.85 * b]);
            p.k(f::MOERTEL, [-a, a], [hoch - 0.12, hoch], [-b, b]);
            p.k(f::GIPS, [-0.5 * a, 0.5 * a], [hoch - 0.35, hoch + 0.01], [-b - 0.01, b + 0.01]);
            for x in [-0.75f32, 0.75] {
                p.k(f::OCKER, [x * a - 0.05, x * a + 0.05], [hoch, hoch + 0.12], [-0.05, 0.05]);
                p.k(f::CREME, [x * a - 0.022, x * a + 0.022], [hoch + 0.12, hoch + 0.42], [-0.022, 0.022]);
            }
        }
        // ---- a stable's box: posts, boards, bars
        16 => {
            for x in [-a, a - 0.10] {
                p.k(f::BALKEN, [x, x + 0.10], [0.0, hoch + 0.15], [-0.05, 0.05]);
            }
            for i in 0..4 {
                let y = 0.10 + 0.23 * i as f32;
                p.k(f::DIELE, [-a + 0.1, a - 0.1], [y, y + 0.20], [-0.02, 0.02]);
            }
            p.k(f::STAHL, [-a, a], [hoch - 0.04, hoch], [-0.02, 0.02]);
        }
        // ---- a bale of hay with its strings
        17 => {
            p.k(f::OCKER, [-a, a], [0.0, hoch], [-b, b]);
            for x in [-0.4f32, 0.4] {
                p.k(f::NUSS, [x * a - 0.008, x * a + 0.008], [0.0, hoch + 0.006], [-b - 0.006, b + 0.006]);
            }
        }
        // ---- a bathtub
        18 => {
            for (x, z) in [([-a, a], [-b, -b + 0.06]), ([-a, a], [b - 0.06, b]), ([-a, -a + 0.08], [-b + 0.06, b - 0.06]), ([a - 0.08, a], [-b + 0.06, b - 0.06])] {
                p.k(f::KACHEL, x, [0.0, hoch], z);
            }
            p.k(f::GIPS, [-a + 0.08, a - 0.08], [0.0, 0.14], [-b + 0.06, b - 0.06]);
            p.k(f::STAHL, [-a + 0.02, -a + 0.05], [hoch, hoch + 0.18], [-0.015, 0.015]);
            p.k(f::STAHL, [-a + 0.02, -a + 0.20], [hoch + 0.16, hoch + 0.18], [-0.015, 0.015]);
        }
        // ---- a washstand, its mirror
        19 => {
            p.k(f::KACHEL, [-0.12, 0.12], [0.0, hoch - 0.16], [-b, -b + 0.2]);
            p.k(f::KACHEL, [-a, a], [hoch - 0.16, hoch], [-b, b]);
            p.k(f::BETON, [-a + 0.05, a - 0.05], [hoch, hoch + 0.004], [-b + 0.10, b - 0.05]);
            p.k(f::STAHL, [-0.012, 0.012], [hoch, hoch + 0.14], [-b + 0.04, -b + 0.16]);
            p.k(f::HIMMEL, [-0.8 * a, 0.8 * a], [1.25, 1.85], [-b, -b + 0.015]);
        }
        // ---- a bunk bed of iron
        21 => {
            for x in [-a, a - 0.04] {
                for z in [-b, b - 0.04] {
                    p.k(f::STAHL, [x, x + 0.04], [0.0, hoch], [z, z + 0.04]);
                }
            }
            for y in [0.35f32, 1.25] {
                p.k(f::STAHL, [-a, a], [y - 0.05, y], [-b, b]);
                p.k(f::GIPS, [-a + 0.03, a - 0.03], [y, y + 0.12], [-b + 0.04, b - 0.04]);
                p.k(f::CREME, [-0.28, 0.28], [y + 0.12, y + 0.20], [-b + 0.08, -b + 0.42]);
                p.k(f::SALBEI, [-a + 0.01, a - 0.01], [y + 0.04, y + 0.15], [-b + 0.55, b - 0.05]);
            }
        }
        // ---- a blackboard, its ledge
        22 => {
            p.k(holz, [-a, a], [0.0, hoch], [-b, 0.0]);
            p.k(f::SALBEI, [-a + 0.05, a - 0.05], [0.05, hoch - 0.05], [0.0, 0.008]);
            p.k(holz, [-a, a], [-0.02, 0.0], [-b, b + 0.06]);
        }
        // ---- a rail: posts, bars, a handrail
        23 => {
            let zahl = (2.0 * a / 0.14).max(1.0) as usize;
            for i in 0..=zahl {
                let x = -a + 2.0 * a * i as f32 / zahl as f32;
                let d = if i == 0 || i == zahl { 0.04 } else { 0.012 };
                p.k(holz, [x - d, x + d], [0.0, hoch - 0.05], [-d, d]);
            }
            p.k(holz, [-a, a], [hoch - 0.05, hoch], [-0.035, 0.035]);
        }
        // ---- a school bench: the seat behind, the sloped desk before it, one frame for both
        24 => {
            for x in [-a, a - 0.04] {
                p.k(holz, [x, x + 0.04], [0.0, 0.07], [-b, b]);
                p.k(holz, [x, x + 0.04], [0.07, 0.44], [-b + 0.06, -b + 0.24]);
                p.k(holz, [x, x + 0.04], [0.07, hoch - 0.12], [b - 0.34, b - 0.10]);
            }
            p.k(holz, [-a, a], [0.43, 0.46], [-b + 0.02, -b + 0.30]);
            p.k(holz, [-a, a], [0.62, 0.80], [-b, -b + 0.03]);
            for x in [-a, a - 0.04] {
                p.k(holz, [x, x + 0.04], [0.46, 0.80], [-b, -b + 0.03]);
            }
            p.k(holz, [-a, a], [hoch - 0.14, hoch - 0.10], [b - 0.46, b - 0.02]);
            p.k(holz, [-a, a], [hoch - 0.04, hoch], [b - 0.12, b]);
            p.k(holz, [-a, a], [hoch - 0.10, hoch - 0.05], [b - 0.30, b - 0.12]);
            for k in 0..2u32 {
                if p.w(80 + k) < 0.45 {
                    let x = (k as f32 - 0.5) * a + 0.1 * (p.w(84 + k) - 0.5);
                    p.k([f::GIPS, f::STOFF_BLAU, f::OCKER][(p.w(82 + k) * 3.0) as usize % 3], [x - 0.10, x + 0.10], [hoch - 0.055, hoch - 0.035], [b - 0.34, b - 0.18]);
                }
            }
        }
        // ---- a lathe: two feet, the bed, the headstock with its chuck, the carriage, the tailstock, a tray
        25 => {
            let c = [f::SALBEI, f::TAUBE][(p.w(80) * 2.0) as usize % 2];
            p.k(c, [-a, -0.52 * a], [0.0, 0.52 * hoch], [-0.7 * b, 0.6 * b]);
            p.k(c, [0.62 * a, a], [0.0, 0.52 * hoch], [-0.7 * b, 0.6 * b]);
            p.k(f::RUSS, [-0.52 * a, 0.62 * a], [0.26 * hoch, 0.31 * hoch], [-0.7 * b, 0.8 * b]);
            p.k(c, [-0.52 * a, a], [0.52 * hoch, 0.64 * hoch], [-0.45 * b, 0.35 * b]);
            p.k(f::STAHL, [-0.52 * a, 0.98 * a], [0.64 * hoch, 0.665 * hoch], [-0.40 * b, 0.30 * b]);
            p.k(c, [-a, -0.52 * a], [0.52 * hoch, 0.98 * hoch], [-0.6 * b, 0.5 * b]);
            p.k(f::STAHL, [-0.52 * a, -0.43 * a], [0.69 * hoch, 0.91 * hoch], [-0.30 * b, 0.20 * b]);
            p.k(f::STAHL, [-0.43 * a, 0.52 * a], [0.78 * hoch, 0.82 * hoch], [-0.09 * b, 0.0]);
            p.k(c, [0.52 * a, 0.72 * a], [0.665 * hoch, 0.90 * hoch], [-0.30 * b, 0.20 * b]);
            p.k(c, [-0.12 * a, 0.10 * a], [0.60 * hoch, 0.74 * hoch], [-0.45 * b, 0.62 * b]);
            p.k(f::STAHL, [-0.05 * a, 0.03 * a], [0.74 * hoch, 0.81 * hoch], [0.02, 0.30 * b]);
            p.k(f::RUSS, [-0.02 * a - 0.01, -0.02 * a + 0.01], [0.60 * hoch, 0.72 * hoch], [0.62 * b, 0.80 * b]);
            p.k(f::STOFF_ROT, [-0.80 * a, -0.76 * a], [0.80 * hoch, 0.80 * hoch + 0.05], [0.5 * b, 0.5 * b + 0.03]);
        }
        // ---- a pillar drill: its foot, the pillar, the table, the head with its spindle, the lever
        26 => {
            let c = [f::SALBEI, f::TAUBE][(p.w(80) * 2.0) as usize % 2];
            p.k(c, [-a, a], [0.0, 0.10], [-b, b]);
            p.k(f::STAHL, [-0.13, 0.13], [0.10, 0.80 * hoch], [-0.75 * b, -0.75 * b + 0.26]);
            p.k(c, [-0.8 * a, 0.8 * a], [0.42 * hoch, 0.47 * hoch], [-0.75 * b, 0.65 * b]);
            p.k(c, [-0.55 * a, 0.55 * a], [0.70 * hoch, hoch], [-b, 0.55 * b]);
            p.k(f::RUSS, [-0.40 * a, 0.40 * a], [0.93 * hoch, hoch + 0.04], [-0.95 * b, 0.45 * b]);
            p.k(f::STAHL, [-0.05, 0.05], [0.58 * hoch, 0.70 * hoch], [0.15 * b, 0.15 * b + 0.10]);
            p.k(f::STAHL, [-0.012, 0.012], [0.50 * hoch, 0.58 * hoch], [0.15 * b + 0.04, 0.15 * b + 0.06]);
            p.k(f::STAHL, [0.55 * a, 0.95 * a], [0.79 * hoch, 0.80 * hoch], [0.05, 0.07]);
            p.k(f::STAHL, [0.70 * a, 0.72 * a], [0.70 * hoch, 0.89 * hoch], [0.05, 0.07]);
        }
        // ---- a press: a bed, two uprights, a head with its wheel, the ram
        27 => {
            let c = [f::SALBEI, f::STOFF_BLAU, f::TAUBE][(p.w(80) * 3.0) as usize % 3];
            p.k(c, [-a, a], [0.0, 0.30 * hoch], [-b, b]);
            for x in [-a, 0.62 * a] {
                p.k(c, [x, x + 0.38 * a], [0.30 * hoch, 0.72 * hoch], [-0.75 * b, 0.75 * b]);
            }
            p.k(c, [-a, a], [0.72 * hoch, 0.95 * hoch], [-0.85 * b, 0.85 * b]);
            p.k(f::STAHL, [-0.45 * a, 0.45 * a], [0.30 * hoch, 0.335 * hoch], [-0.6 * b, 0.6 * b]);
            p.k(f::STAHL, [-0.42 * a, 0.42 * a], [0.48 * hoch, 0.72 * hoch], [-0.45 * b, 0.45 * b]);
            p.k(f::RUSS, [a, a + 0.12], [0.62 * hoch, hoch], [-0.55 * b, 0.55 * b]);
            p.k(f::GELB, [-0.95 * a, -0.68 * a], [0.40 * hoch, 0.52 * hoch], [0.75 * b, 0.75 * b + 0.05]);
            p.k(f::STOFF_ROT, [-0.85 * a, -0.78 * a], [0.45 * hoch, 0.48 * hoch], [0.75 * b + 0.05, 0.75 * b + 0.08]);
        }
        // ---- a pallet, cartons or a sheeted block on it
        28 => {
            for z in [-b, -0.12, b - 0.10] {
                p.k(f::DIELE, [-a, a], [0.0, 0.10], [z, z + if z == -0.12 { 0.24 } else { 0.10 }]);
            }
            p.k(f::DIELE, [-a, a], [0.10, 0.14], [-b, b]);
            let c = [f::DIELE, f::BUCHE, f::OCKER, f::GIPS][(p.w(80) * 4.0) as usize % 4];
            let lagen = 2 + (p.w(81) * 1.99) as usize;
            for y in 0..lagen {
                let (u, o) = (0.14 + (hoch - 0.14) * y as f32 / 3.0, 0.14 + (hoch - 0.14) * (y + 1) as f32 / 3.0);
                for i in 0..2 {
                    if y + 1 == lagen && i == 1 && p.w(82) < 0.5 {
                        continue;
                    }
                    let x = -a + 0.02 + i as f32 * a;
                    p.k(c, [x, x + a - 0.04], [u + 0.004, o - 0.004], [-b + 0.02, b - 0.02]);
                }
            }
        }
        // ---- a rack for pallets: uprights, beams, pallets with cartons on three levels
        29 => {
            let felder = (2.0 * a / 2.7).max(1.0) as usize;
            let je = 2.0 * a / felder as f32;
            for i in 0..=felder {
                let x = -a + i as f32 * je;
                let x = if i == felder { x - 0.08 } else { x };
                for z in [-b, b - 0.08] {
                    p.k(f::STOFF_BLAU, [x, x + 0.08], [0.0, hoch], [z, z + 0.08]);
                }
                for y in [0.35 * hoch, 0.80 * hoch] {
                    p.k(f::STOFF_BLAU, [x + 0.02, x + 0.06], [y, y + 0.05], [-b + 0.08, b - 0.08]);
                }
            }
            for (n, y) in [0.0f32, 0.42 * hoch, 0.80 * hoch].into_iter().enumerate() {
                if n > 0 {
                    for z in [-b, b - 0.05] {
                        p.k(f::STOFF_ROT, [-a, a], [y, y + 0.11], [z, z + 0.05]);
                    }
                }
                for i in 0..2 * felder as u32 {
                    let q = 90 + n as u32 * 40 + i;
                    if p.w(q) < 0.22 {
                        continue;
                    }
                    let (x, u) = (-a + (i as f32 + 0.5) * 0.5 * je, if n > 0 { y + 0.11 } else { 0.0 });
                    let h = if n == 2 { 0.55 } else { 0.40 * hoch - 0.35 } * (0.55 + 0.45 * p.w(q + 200));
                    p.k(f::DIELE, [x - 0.55, x + 0.55], [u, u + 0.12], [-0.42, 0.42]);
                    p.k([f::BUCHE, f::OCKER, f::GIPS, f::DIELE, f::TAUBE][(p.w(q + 400) * 5.0) as usize % 5], [x - 0.50, x + 0.50], [u + 0.12, u + 0.12 + h], [-0.38, 0.38]);
                }
            }
        }
        // ---- a crane: two girders from rail to rail, its trolley, the rope, the hook
        30 => {
            for z in [-0.72 * b, 0.42 * b] {
                p.k(f::GELB, [-a + 0.10, a - 0.10], [0.12, hoch - 0.12], [z, z + 0.30 * b]);
            }
            for x in [-a, a - 0.24] {
                p.k(f::GELB, [x, x + 0.24], [0.0, 0.30], [-b, b]);
                for z in [-0.8 * b, 0.55 * b] {
                    p.k(f::RUSS, [x + 0.04, x + 0.20], [-0.02, 0.06], [z, z + 0.25 * b]);
                }
            }
            let x = (p.w(80) - 0.5) * 1.3 * a;
            p.k(f::RUSS, [x - 0.45, x + 0.45], [hoch - 0.12, hoch + 0.10], [-0.75 * b, 0.75 * b]);
            p.k(f::STAHL, [x - 0.25, x + 0.25], [hoch - 0.40, hoch - 0.12], [-0.35 * b, 0.35 * b]);
            let l = 0.7 + 0.5 * p.w(81);
            for z in [-0.08f32, 0.08] {
                p.k(f::RUSS, [x - 0.008, x + 0.008], [-l, hoch - 0.40], [z - 0.008, z + 0.008]);
            }
            p.k(f::GELB, [x - 0.11, x + 0.11], [-l - 0.26, -l], [-0.13, 0.13]);
            p.k(f::STAHL, [x - 0.025, x + 0.025], [-l - 0.46, -l - 0.26], [-0.025, 0.025]);
            p.k(f::STAHL, [x - 0.025, x + 0.12], [-l - 0.50, -l - 0.44], [-0.025, 0.025]);
        }
        // ---- its rail: a girder on brackets
        31 => {
            p.k(f::TAUBE, [-a, a], [0.0, 0.05], [-b, b]);
            p.k(f::TAUBE, [-a, a], [0.05, hoch - 0.09], [-0.03, 0.03]);
            p.k(f::TAUBE, [-a, a], [hoch - 0.09, hoch - 0.04], [-b, b]);
            p.k(f::STAHL, [-a, a], [hoch - 0.04, hoch], [-0.04, 0.04]);
            let zahl = (2.0 * a / 4.5).max(1.0) as usize;
            for i in 0..=zahl {
                let x = (-a + 2.0 * a * i as f32 / zahl as f32).clamp(-a + 0.1, a - 0.1);
                p.k(f::TAUBE, [x - 0.08, x + 0.08], [-0.45, 0.0], [-b - 0.02, -b + 0.10]);
                p.k(f::TAUBE, [x - 0.05, x + 0.05], [-0.14, 0.0], [-b + 0.10, b]);
            }
        }
        // ---- hooks on a board, coats, a bench under them
        32 => {
            p.k(holz, [-a, a], [hoch - 0.16, hoch], [-b, -b + 0.03]);
            p.k(holz, [-a, a], [0.42, 0.45], [-b, b]);
            for x in [-a + 0.05, a - 0.10] {
                p.k(holz, [x, x + 0.05], [0.0, 0.42], [-b + 0.02, b - 0.03]);
            }
            let zahl = (2.0 * a / 0.26).max(1.0) as usize;
            for i in 0..zahl {
                let x = -a + (i as f32 + 0.5) * 2.0 * a / zahl as f32;
                p.k(f::STAHL, [x - 0.01, x + 0.01], [hoch - 0.10, hoch - 0.08], [-b + 0.03, -b + 0.12]);
                if p.w(90 + i as u32) < 0.4 {
                    let c = [f::STOFF_ROT, f::STOFF_BLAU, f::SALBEI, f::OCKER, f::NUSS][(p.w(120 + i as u32) * 5.0) as usize % 5];
                    p.k(c, [x - 0.10, x + 0.10], [hoch - 0.95 + 0.2 * p.w(150 + i as u32), hoch - 0.09], [-b + 0.04, -b + 0.17]);
                }
            }
        }
        // ---- a loggia from the room: its two sides, the wall with a window and a door of glass, up to the ceiling; between two of them the wall goes on
        33 => {
            let (x, u, o) = (a - 0.06, 0.05 * (hoch + 0.24), 0.86 * (hoch + 0.24));
            for s in [-1.0f32, 1.0] {
                p.k(f::GIPS, if s < 0.0 { [-a, -a + 0.05] } else { [a - 0.05, a] }, [0.0, hoch], [-b, b - 0.10]);
                p.k(f::GIPS, if s < 0.0 { [-a - 0.15, -x + 0.04] } else { [x - 0.04, a + 0.15] }, [0.0, hoch], [b - 0.10, b]);
            }
            p.k(f::GIPS, [-x + 0.04, x - 0.04], [o - 0.04, hoch], [b - 0.10, b]);
            p.k(f::GIPS, [-x + 0.04, x - 0.04], [0.0, u + 0.02], [b - 0.10, b]);
            // (the frames, a door on one side, its handle)
            let t = if p.w(80) < 0.5 { -1.0 } else { 1.0 } * (x - 0.95);
            for q in [-x + 0.07, x - 0.07, t, 0.5 * (t - t.signum() * x)] {
                p.k(f::CREME, [q - 0.035, q + 0.035], [u, o], [b - 0.08, b - 0.02]);
            }
            for y in [u + 0.05, o - 0.07] {
                p.k(f::CREME, [-x + 0.04, x - 0.04], [y - 0.035, y + 0.035], [b - 0.08, b - 0.02]);
            }
            p.k(f::CREME, if t < 0.0 { [t, x - 0.04] } else { [-x + 0.04, t] }, [0.80, 0.86], [b - 0.08, b - 0.02]);
            p.k(f::STAHL, [t + t.signum() * 0.02 - 0.012, t + t.signum() * 0.02 + 0.012], [1.0, 1.12], [b - 0.02, b + 0.02]);
        }
        _ => p.k(holz, [-a, a], [0.0, hoch], [-b, b]),
    }
}

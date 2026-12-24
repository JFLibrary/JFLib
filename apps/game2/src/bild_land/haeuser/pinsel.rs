// bild_land/haeuser/pinsel -- a small brush: shapes painted over each other into a sheet of tiles, their edges smooth, their colours premultiplied and in the
// light's own numbers (what mips and the shader add up is right at every edge); with a height where something has a relief
//
//   Blatt     a sheet of n x n texels; `feld` chooses the piece that is painted on: 0 .. 1 to the right and up in it
//   flaeche   any shape by its distance from the edge (less than 0: inside), in the piece's shares

use alloc::vec;
use alloc::vec::Vec;

use super::form::wurzel;

pub type F3 = [f32; 3];

pub struct Blatt {
    pub n: usize,
    /// red, green, blue times how much it covers, how much it covers
    px: Vec<[f32; 4]>,
    /// how high it stands (m)
    hoch: Vec<f32>,
    /// the piece that is painted on: its first texel, its texels a side
    ort: [usize; 2],
    pub je: usize,
}

/// an sRGB value in the light's numbers (a close polynomial)
pub fn lin(c: f32) -> f32 {
    let c = c.max(0.0);
    c * (c * (c * 0.305_306 + 0.682_171_1) + 0.012_522_878)
}

pub fn mal(c: F3, k: f32) -> F3 {
    c.map(|v| v * k)
}

pub fn misch(a: F3, b: F3, k: f32) -> F3 {
    core::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

impl Blatt {
    pub fn neu(n: usize) -> Blatt {
        Blatt { n, px: vec![[0.0; 4]; n * n], hoch: vec![0.0; n * n], ort: [0, 0], je: n }
    }

    /// the piece (s, r) of `teile` x `teile`, r counted from the top
    pub fn feld(&mut self, s: usize, r: usize, teile: usize) {
        self.je = self.n / teile;
        self.ort = [s * self.je, r * self.je];
    }

    /// a shape: the box it lies in (x0, y0, x1, y1), its distance from the edge, its colour (sRGB) at a place, how much it covers
    pub fn flaeche(&mut self, k: [f32; 4], sdf: impl Fn(f32, f32) -> f32, farbe: impl Fn(f32, f32) -> F3, deckt: f32) {
        self.malen(k, |x, y| (sdf(x, y), 0.0), farbe, deckt, false);
    }

    /// the same with a height (m) that takes the place of what was there
    pub fn relief(&mut self, k: [f32; 4], f: impl Fn(f32, f32) -> (f32, f32), farbe: impl Fn(f32, f32) -> F3) {
        self.malen(k, f, farbe, 1.0, true);
    }

    fn malen(&mut self, k: [f32; 4], f: impl Fn(f32, f32) -> (f32, f32), farbe: impl Fn(f32, f32) -> F3, deckt: f32, hoehe: bool) {
        let je = self.je as f32;
        let g = |v: f32, plus: f32| ((v * je + plus) as i32).clamp(0, self.je as i32) as usize;
        let (x0, x1, y0, y1) = (g(k[0], -1.0), g(k[2], 2.0), g(k[1], -1.0), g(k[3], 2.0));
        for iy in y0..y1 {
            let y = (iy as f32 + 0.5) / je;
            let z = (self.ort[1] + self.je - 1 - iy) * self.n + self.ort[0];
            for ix in x0..x1 {
                let x = (ix as f32 + 0.5) / je;
                let (d, h) = f(x, y);
                let a = (0.5 - d * je).clamp(0.0, 1.0) * deckt;
                if a <= 0.0 {
                    continue;
                }
                let c = farbe(x, y).map(lin);
                let p = &mut self.px[z + ix];
                for i in 0..3 {
                    p[i] = p[i] * (1.0 - a) + c[i] * a;
                }
                p[3] = p[3] * (1.0 - a) + a;
                if hoehe {
                    let q = &mut self.hoch[z + ix];
                    *q = *q * (1.0 - a) + h * a;
                }
            }
        }
    }

    /// tinted glass wherever the piece is open: a colour (sRGB) behind all that is painted, how much of it
    pub fn toenen(&mut self, c: F3, deckt: f32) {
        let c = c.map(lin);
        for y in self.ort[1]..self.ort[1] + self.je {
            for p in &mut self.px[y * self.n + self.ort[0]..y * self.n + self.ort[0] + self.je] {
                let d = deckt * (1.0 - p[3]);
                *p = [p[0] + c[0] * d, p[1] + c[1] * d, p[2] + c[2] * d, p[3] + d];
            }
        }
    }

    /// open again: nothing of the sheet, no height
    pub fn loch(&mut self, [x0, y0, x1, y1]: [f32; 4]) {
        let je = self.je as f32;
        let g = |v: f32, plus: f32| ((v * je + plus) as i32).clamp(0, self.je as i32) as usize;
        for iy in g(y0, -1.0)..g(y1, 2.0) {
            let z = (self.ort[1] + self.je - 1 - iy) * self.n + self.ort[0];
            for ix in g(x0, -1.0)..g(x1, 2.0) {
                let (x, y) = ((ix as f32 + 0.5) / je, (iy as f32 + 0.5) / je);
                let a = (0.5 - (x0 - x).max(x - x1).max((y0 - y).max(y - y1)) * je).clamp(0.0, 1.0);
                self.px[z + ix] = self.px[z + ix].map(|v| v * (1.0 - a));
                self.hoch[z + ix] *= 1.0 - a;
            }
        }
    }

    // ---- common shapes: x0, y0 .. x1, y1 in shares of the piece

    /// an upright box, a little lighter at its top
    pub fn r(&mut self, [x0, y0, x1, y1]: [f32; 4], c: F3) {
        self.ra([x0, y0, x1, y1], c, 1.0);
    }

    pub fn ra(&mut self, [x0, y0, x1, y1]: [f32; 4], c: F3, deckt: f32) {
        self.flaeche([x0, y0, x1, y1], |x, y| (x0 - x).max(x - x1).max((y0 - y).max(y - y1)), |_, y| mal(c, 0.90 + 0.16 * ((y - y0) / (y1 - y0).max(1e-3)).clamp(0.0, 1.0)), deckt);
    }

    /// an ellipse, lit from the upper left
    pub fn e(&mut self, x: f32, y: f32, rx: f32, ry: f32, c: F3) {
        self.flaeche([x - rx, y - ry, x + rx, y + ry], |u, v| { let (a, b) = ((u - x) / rx, (v - y) / ry); (wurzel(a * a + b * b) - 1.0) * rx.min(ry) }, |u, v| mal(c, 0.92 + 0.20 * ((v - y) / ry - 0.6 * (u - x) / rx)), 1.0);
    }

    /// a line from a to b, `d` thick
    pub fn l(&mut self, a: [f32; 2], b: [f32; 2], d: f32, c: F3) {
        let (ex, ey) = (b[0] - a[0], b[1] - a[1]);
        let l2 = (ex * ex + ey * ey).max(1e-9);
        self.flaeche([a[0].min(b[0]) - d, a[1].min(b[1]) - d, a[0].max(b[0]) + d, a[1].max(b[1]) + d], |x, y| { let t = (((x - a[0]) * ex + (y - a[1]) * ey) / l2).clamp(0.0, 1.0); let (u, v) = (x - a[0] - ex * t, y - a[1] - ey * t); wurzel(u * u + v * v) - 0.5 * d }, |_, _| c, 1.0);
    }

    /// a frame of four bars round a box, `d` thick inwards
    pub fn rahmen(&mut self, [x0, y0, x1, y1]: [f32; 4], d: f32, c: F3) {
        self.flaeche([x0, y0, x1, y1], |x, y| { let i = (x - x0).min(x1 - x).min((y - y0).min(y1 - y)); (-i).max(i - d) }, |_, _| c, 1.0);
    }

    /// leaves on a stalk: a round bush of `zahl` leaves about (x, y)
    pub fn busch(&mut self, x: f32, y: f32, r: f32, zahl: u32, c: F3, samen: u32) {
        let w = |k: u32| super::form::wuerfel(samen, k);
        for i in 0..zahl {
            let a = w(3 * i) * core::f32::consts::TAU;
            let d = r * wurzel(w(3 * i + 1));
            let (px, py) = (x + d * landstrich::math::cos(a), y + 0.9 * d * landstrich::math::sin(a));
            let hell = 0.65 + 0.35 * (py - y) / r + 0.35 * w(3 * i + 2);
            self.e(px, py, 0.30 * r, 0.20 * r, mal(c, hell.max(0.3)));
        }
    }

    // ---- the finished sheet

    /// sRGB, premultiplied, its alpha
    pub fn rgba(&self) -> Vec<u8> {
        // (a table is quicker than a root a texel)
        let tafel: Vec<u8> = (0..=4095).map(|i| { let v = i as f32 / 4095.0; let e = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * landstrich::math::powf(v, 1.0 / 2.4) - 0.055 }; (e * 255.0 + 0.5) as u8 }).collect();
        let mut out = vec![0u8; self.n * self.n * 4];
        for (p, o) in self.px.iter().zip(out.chunks_exact_mut(4)) {
            for k in 0..3 {
                o[k] = tafel[(p[k].clamp(0.0, 1.0) * 4095.0 + 0.5) as usize];
            }
            o[3] = (p[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
        out
    }

    /// the normals of its heights: `meter(s, r)` how many metres a piece of `teile` x `teile` is broad and high
    pub fn normalen(&self, teile: usize, meter: &dyn Fn(usize, usize) -> [f32; 2]) -> Vec<u8> {
        let je = self.n / teile;
        let mut out = vec![255u8; self.n * self.n * 4];
        for y in 0..self.n {
            for x in 0..self.n {
                let (s, r) = (x / je, y / je);
                let m = meter(s, r);
                // (each piece by itself: its neighbour's frame is none of its own)
                let h = |a: usize, b: usize| self.hoch[b.clamp(r * je, r * je + je - 1) * self.n + a.clamp(s * je, s * je + je - 1)];
                let nx = (h(x.saturating_sub(1), y) - h(x + 1, y)) * je as f32 / (2.0 * m[0]);
                let ny = (h(x, y + 1) - h(x, y.saturating_sub(1))) * je as f32 / (2.0 * m[1]);
                let l = 1.0 / wurzel(nx * nx + ny * ny + 1.0);
                let i = (y * self.n + x) * 4;
                for (k, v) in [nx * l, ny * l, l].into_iter().enumerate() {
                    out[i + k] = ((v * 0.5 + 0.5) * 255.0 + 0.5) as u8;
                }
            }
        }
        out
    }

    /// a texel's colour (linear, premultiplied) and cover at a place of the piece (s, r), 0 .. 1 to the right and up: the mean of a square about it
    pub fn an(&self, [s, r, teile]: [usize; 3], x: f32, y: f32, halb: [f32; 2]) -> [f32; 4] {
        let je = self.n / teile;
        let q = |v: f32| ((v * je as f32) as i32).clamp(0, je as i32 - 1) as usize;
        let (x0, x1, y0, y1) = (q(x - halb[0]), q(x + halb[0]), q(y - halb[1]), q(y + halb[1]));
        let mut m = [0.0; 4];
        for b in y0..=y1 {
            for a in x0..=x1 {
                let p = self.px[(r * je + je - 1 - b) * self.n + s * je + a];
                for k in 0..4 {
                    m[k] += p[k];
                }
            }
        }
        let z = 1.0 / ((x1 - x0 + 1) * (y1 - y0 + 1)) as f32;
        m.map(|v| v * z)
    }
}

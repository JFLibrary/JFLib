// bild_land/karte/pinsel -- a piece of the land's map while it is painted: its texels, and what fills polygons, strips and discs into them, each edge as
// much as it covers of a texel (so that a field, a road, a line has the same colour whatever the texels' size is)

use alloc::vec;
use alloc::vec::Vec;

use landstrich::noise::{floor_i, grad, hash2, sqrt_fast};
use render3d::GROUND_TILE;

pub type P = (f32, f32);
pub type Farbe = [f32; 3];

/// texels of the neighbours round a tile (what stands there bends the normals at its edge)
pub const RAND: usize = 2;
pub const N: usize = GROUND_TILE + 2 * RAND;

/// no two of these are the same thing: which way a place's rows run, what it is made of, what grows there, how much of it (render3d GroundTexels::what)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Was {
    pub stoff: u8,
    pub kraut: u8,
    pub dicht: u8,
    pub reihe: u8,
}

pub struct Blatt {
    /// the corner of its first texel (with the rim; the region's metres), a texel's side
    pub ecke: [f64; 2],
    pub je: f32,
    pub farbe: Vec<Farbe>,
    /// how high what one sees there lies over the ground (m), how wet it is (1: water)
    pub hoch: Vec<f32>,
    pub nass: Vec<f32>,
    pub was: Vec<Was>,
    /// how much of the map's there is (0: an airfield's own ground)
    pub anteil: Vec<f32>,
}

impl Blatt {
    pub fn neu(ecke: [f64; 2], je: f32) -> Blatt {
        Blatt { ecke, je, farbe: vec![[0.1, 0.13, 0.05]; N * N], hoch: vec![0.0; N * N], nass: vec![0.0; N * N], was: vec![Was::default(); N * N], anteil: vec![1.0; N * N] }
    }

    /// its box in the region's metres, `r` m wider
    pub fn kasten(&self, r: f32) -> [f32; 4] {
        let w = N as f64 * self.je as f64;
        [(self.ecke[0] as f32) - r, (self.ecke[1] as f32) - r, (self.ecke[0] + w) as f32 + r, (self.ecke[1] + w) as f32 + r]
    }

    /// a place of the region as it counts here: metres from the corner
    #[inline]
    pub fn an(&self, x: f32, z: f32) -> P {
        ((x as f64 - self.ecke[0]) as f32, (z as f64 - self.ecke[1]) as f32)
    }

    /// the middle of a texel (from the corner)
    #[inline]
    pub fn mitte(&self, i: usize) -> P {
        (((i % N) as f32 + 0.5) * self.je, ((i / N) as f32 + 0.5) * self.je)
    }

    /// the same in the region
    #[inline]
    pub fn ort(&self, i: usize) -> P {
        ((self.ecke[0] + ((i % N) as f64 + 0.5) * self.je as f64) as f32, (self.ecke[1] + ((i / N) as f64 + 0.5) * self.je as f64) as f32)
    }

    /// does a box (in the tile's own metres) lie in it at all
    pub fn trifft(&self, k: [f32; 4]) -> bool {
        let w = N as f32 * self.je;
        k[0] < w && k[2] > 0.0 && k[1] < w && k[3] > 0.0
    }

    #[inline]
    pub fn mische(&mut self, i: usize, c: Farbe, a: f32) {
        let f = &mut self.farbe[i];
        for k in 0..3 {
            f[k] += (c[k] - f[k]) * a;
        }
    }

    /// a polygon (corners from the corner, any turn, no holes): `f(texel, how much of it is covered)`
    pub fn vieleck(&self, p: &[P], f: &mut dyn FnMut(usize, f32)) {
        const UNTER: usize = 4;
        if p.len() < 3 {
            return;
        }
        let m = 1.0 / self.je;
        let (mut z0, mut z1) = (f32::MAX, f32::MIN);
        let (mut x0, mut x1) = (f32::MAX, f32::MIN);
        for q in p {
            (x0, x1, z0, z1) = (x0.min(q.0 * m), x1.max(q.0 * m), z0.min(q.1 * m), z1.max(q.1 * m));
        }
        if x1 <= 0.0 || z1 <= 0.0 || x0 >= N as f32 || z0 >= N as f32 {
            return;
        }
        let (a, b) = (floor_i(x0).max(0) as usize, (floor_i(x1) + 1).min(N as i32) as usize);
        let mut deckt = [0.0f32; N];
        let mut schnitt: Vec<f32> = Vec::with_capacity(8);
        for y in floor_i(z0).max(0)..(floor_i(z1) + 1).min(N as i32) {
            deckt[a..b].fill(0.0);
            let mut da = false;
            for u in 0..UNTER {
                let zeile = y as f32 + (u as f32 + 0.5) / UNTER as f32;
                schnitt.clear();
                for i in 0..p.len() {
                    let (s, t) = (p[i], p[if i + 1 < p.len() { i + 1 } else { 0 }]);
                    let (s, t) = ((s.0 * m, s.1 * m), (t.0 * m, t.1 * m));
                    if (s.1 <= zeile) != (t.1 <= zeile) {
                        schnitt.push(s.0 + (t.0 - s.0) * (zeile - s.1) / (t.1 - s.1));
                    }
                }
                schnitt.sort_unstable_by(f32::total_cmp);
                for w in schnitt.chunks_exact(2) {
                    let (l, r) = (w[0].max(0.0), w[1].min(N as f32));
                    if r <= l {
                        continue;
                    }
                    da = true;
                    let (i, k) = (l as usize, (r as usize).min(N - 1));
                    if i == k {
                        deckt[i] += (r - l) / UNTER as f32;
                        continue;
                    }
                    deckt[i] += ((i + 1) as f32 - l) / UNTER as f32;
                    for d in &mut deckt[i + 1..k] {
                        *d += 1.0 / UNTER as f32;
                    }
                    deckt[k] += (r - k as f32) / UNTER as f32;
                }
            }
            if da {
                for (x, d) in deckt[a..b].iter().enumerate().filter(|d| *d.1 > 0.004) {
                    f(y as usize * N + a + x, d.min(1.0));
                }
            }
        }
    }

    /// a strip along a piece of a line, `halb` m to each side, its ends round (`rund`) or cut off: `f(texel, covered, metres along it, metres across: > 0
    /// to the right of a to b as one looks with +z down)`
    pub fn streifen(&self, a: P, b: P, halb: f32, rund: bool, f: &mut dyn FnMut(usize, f32, f32, f32)) {
        let r = halb + 0.75 * self.je;
        let m = 1.0 / self.je;
        let (x0, x1) = (floor_i((a.0.min(b.0) - r) * m), floor_i((a.0.max(b.0) + r) * m));
        let (z0, z1) = (floor_i((a.1.min(b.1) - r) * m), floor_i((a.1.max(b.1) + r) * m));
        if x1 < 0 || z1 < 0 || x0 >= N as i32 || z0 >= N as i32 {
            return;
        }
        let (ex, ez) = (b.0 - a.0, b.1 - a.1);
        let l = sqrt_fast(ex * ex + ez * ez);
        let (ex, ez) = if l > 1e-4 { (ex / l, ez / l) } else { (1.0, 0.0) };
        for y in z0.max(0)..=z1.min(N as i32 - 1) {
            let dz = (y as f32 + 0.5) * self.je - a.1;
            // (the part of the row that may be in it)
            let (mut von, mut bis) = (x0.max(0), x1.min(N as i32 - 1));
            if ez.abs() > 0.05 {
                // across = ex dz - ez dx: within r
                let (p, q) = ((ex * dz - r) / ez, (ex * dz + r) / ez);
                let (p, q) = (p.min(q) + a.0, p.max(q) + a.0);
                (von, bis) = (von.max(floor_i(p * m) - 1), bis.min(floor_i(q * m) + 1));
            }
            for x in von..=bis {
                let dx = (x as f32 + 0.5) * self.je - a.0;
                let (s, q) = (dx * ex + dz * ez, dz * ex - dx * ez);
                let mut d = q.abs();
                if s < 0.0 || s > l {
                    let e = if s < 0.0 { -s } else { s - l };
                    if rund {
                        d = sqrt_fast(d * d + e * e);
                    } else if e > 0.5 * self.je {
                        continue;
                    }
                }
                // (how much of a texel's breadth lies in the strip)
                let w = 0.5 * self.je;
                let c = ((halb.min(d + w) - (-halb).max(d - w)) * m).clamp(0.0, 1.0);
                if c > 0.004 {
                    f(y as usize * N + x as usize, c, s.clamp(0.0, l), q);
                }
            }
        }
    }

    /// a disc: `f(texel, covered, its share of the radius from the middle, where from the middle (x, z in radii))`
    pub fn scheibe(&self, o: P, r: f32, f: &mut dyn FnMut(usize, f32, f32, P)) {
        let m = 1.0 / self.je;
        if r < 0.6 * self.je {
            // (smaller than a texel: as much of it as it is)
            let (x, y) = (floor_i(o.0 * m), floor_i(o.1 * m));
            if x >= 0 && y >= 0 && x < N as i32 && y < N as i32 {
                f(y as usize * N + x as usize, (3.1416 * r * r * m * m).min(1.0), 0.4, (0.0, 0.0));
            }
            return;
        }
        let (x0, x1, z0, z1) = (floor_i((o.0 - r) * m), floor_i((o.0 + r) * m), floor_i((o.1 - r) * m), floor_i((o.1 + r) * m));
        if x1 < 0 || z1 < 0 || x0 >= N as i32 || z0 >= N as i32 {
            return;
        }
        let ir = 1.0 / r;
        for y in z0.max(0)..=z1.min(N as i32 - 1) {
            let dz = (y as f32 + 0.5) * self.je - o.1;
            for x in x0.max(0)..=x1.min(N as i32 - 1) {
                let dx = (x as f32 + 0.5) * self.je - o.0;
                let q = dx * dx + dz * dz;
                let e = r + 0.5 * self.je;
                if q >= e * e {
                    continue;
                }
                let d = sqrt_fast(q);
                let c = ((r - d) * m + 0.5).min(1.0);
                if c > 0.02 {
                    f(y as usize * N + x as usize, c, (d * ir).min(1.0), (dx * ir, dz * ir));
                }
            }
        }
    }

    /// waves of `weit` m over the whole sheet (about -1 .. 1): worked out where they are needed and drawn straight between; nothing where a texel is larger
    pub fn wellen(&self, weit: f32, salz: u32) -> Vec<f32> {
        if weit < 2.2 * self.je {
            return vec![0.0; N * N];
        }
        // (every so many texels)
        let je = ((weit / (6.0 * self.je)) as usize).clamp(1, 16);
        let ir = 1.0 / weit;
        let wert = |x: usize, z: usize| {
            let (a, b) = (self.ecke[0] + (x as f64 + 0.5) * self.je as f64, self.ecke[1] + (z as f64 + 0.5) * self.je as f64);
            grad(a as f32 * ir, b as f32 * ir, salz)
        };
        if je == 1 {
            return (0..N * N).map(|i| wert(i % N, i / N)).collect();
        }
        let m = N / je + 2;
        let gitter: Vec<f32> = (0..m * m).map(|i| wert(i % m * je, i / m * je)).collect();
        let mut out = Vec::with_capacity(N * N);
        for z in 0..N {
            let (k, t) = (z / je, (z % je) as f32 / je as f32);
            for x in 0..N {
                let (i, s) = (x / je, (x % je) as f32 / je as f32);
                let q = |a: usize, b: usize| gitter[(k + b) * m + i + a];
                let (o, u) = (q(0, 0) + (q(1, 0) - q(0, 0)) * s, q(0, 1) + (q(1, 1) - q(0, 1)) * s);
                out.push(o + (u - o) * t);
            }
        }
        out
    }

    /// a throw of a texel (0 .. 1), always the same at a place
    #[inline]
    pub fn korn(&self, i: usize, salz: u32) -> f32 {
        let (x, z) = self.ort(i);
        (hash2(floor_i(x / self.je), floor_i(z / self.je), salz) >> 8) as f32 * (1.0 / 16_777_216.0)
    }
}

/// how much of a texel `je` wide at `d` from the middle of a line `breit` wide lies on it
#[inline]
pub fn linie(d: f32, breit: f32, je: f32) -> f32 {
    let (h, w) = (0.5 * breit, 0.5 * je);
    ((h.min(d.abs() + w) - (-h).max(d.abs() - w)) / je).clamp(0.0, 1.0)
}

/// the same for lines that come back every `alle` m (`v`: metres across, the first line's middle at 0)
#[inline]
pub fn linien(v: f32, alle: f32, breit: f32, je: f32) -> f32 {
    if je > 0.7 * alle {
        return breit / alle;
    }
    let t = v / alle;
    linie((t - floor_i(t + 0.5) as f32) * alle, breit, je)
}

/// sRGB (0 .. 1) to linear
pub fn lin(c: [f64; 3]) -> Farbe {
    c.map(|v| {
        let v = v.clamp(0.0, 1.0);
        (if v <= 0.04045 { v / 12.92 } else { landstrich::math::powf(((v + 0.055) / 1.055) as f32, 2.4) as f64 }) as f32
    })
}

#[inline]
pub fn mal(c: Farbe, k: f32) -> Farbe {
    [c[0] * k, c[1] * k, c[2] * k]
}

#[inline]
pub fn misch(a: Farbe, b: Farbe, t: f32) -> Farbe {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

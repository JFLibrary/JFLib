// height -- heightfields (docs/GEOM.md "Höhenfelder", GAME2.md wave 1c): a grid of heights with spacing and origin,
// bilinear height and normal at (x, z), the surface of the triangles a renderer and a collision mesh take, a triangle
// mesh of a region, material weights in layers, a halving with a tent filter (the coarser levels of a clipmap), and a
// deterministic test landscape: a river valley with a hill and gentle fields, from an integer hash.
//
// Sample (i, j) lies at (origin.x + i spacing, origin.z + j spacing); heights are f32 (what a GPU gets, half the memory
// of f64), every computation is f64 with + - * / and correctly rounded square roots only (the crate's rule), so the same
// calls give the same bits on every target.  Outside the grid a heightfield holds its border's values (clamped).
//
// The triangles: every cell (i, j) .. (i + 1, j + 1) is split along the diagonal from (i, j) to (i + 1, j + 1), both
// counter-clockwise seen from above (+y): (i, j), (i + 1, j + 1), (i + 1, j) and (i, j), (i, j + 1), (i + 1, j + 1).
// render3d's terrain splits its grids the same way at every level, so a coarse cell's diagonal runs through the finer
// level's vertices.

use alloc::vec;
use alloc::vec::Vec;

use crate::math::{Vec3, abs, floor, sqrt};
use crate::{Error, Fnv, MAX_TRIANGLES, Mesh};

/// the most material layers a heightfield holds (render3d's terrain blends the first four)
pub const MAX_LAYERS: usize = 8;

/// the most samples a heightfield holds (2^28: 16384 x 16384, a world of 16 km at 1 m)
pub const MAX_SAMPLES: usize = 1 << 28;

/// A grid of heights (f32, metres) with `layers` material weights (0 ..= 255) per sample.
#[derive(Clone, Debug, PartialEq)]
pub struct Heightfield {
    nx: usize,
    nz: usize,
    spacing: f64,
    origin: [f64; 2],
    heights: Vec<f32>,
    layers: usize,
    weights: Vec<u8>,
}

/// a sample's place in a cell: the cell (i, j) and the fractions (t along x, u along z, both 0 ..= 1)
struct Cell {
    i: usize,
    j: usize,
    t: f64,
    u: f64,
}

impl Heightfield {
    /// a flat heightfield (all heights 0, all weights 0) of nx x nz samples (at least 2 x 2), `spacing` metres apart
    /// (finite, above 0), sample (0, 0) at origin (x, z), with 0 ..= MAX_LAYERS layers
    pub fn new(nx: usize, nz: usize, spacing: f64, origin: [f64; 2], layers: usize) -> Result<Heightfield, Error> {
        if nx < 2 || nz < 2 {
            return Err(Error::Param("ein Höhenfeld braucht mindestens 2 x 2 Punkte".into()));
        }
        if nx.checked_mul(nz).is_none_or(|n| n > MAX_SAMPLES) {
            return Err(Error::TooBig(alloc::format!("mehr als {} Punkte", MAX_SAMPLES)));
        }
        if !(spacing.is_finite() && spacing > 0.0) || !(origin[0].is_finite() && origin[1].is_finite()) {
            return Err(Error::Param("Abstand über 0 und ein endlicher Ursprung".into()));
        }
        if layers > MAX_LAYERS {
            return Err(Error::Param(alloc::format!("höchstens {} Schichten", MAX_LAYERS)));
        }
        Ok(Heightfield { nx, nz, spacing, origin, heights: vec![0.0; nx * nz], layers, weights: vec![0; nx * nz * layers] })
    }

    /// samples along x
    pub fn nx(&self) -> usize {
        self.nx
    }

    /// samples along z
    pub fn nz(&self) -> usize {
        self.nz
    }

    /// metres between samples
    pub fn spacing(&self) -> f64 {
        self.spacing
    }

    /// where sample (0, 0) lies (x, z)
    pub fn origin(&self) -> [f64; 2] {
        self.origin
    }

    /// material layers per sample
    pub fn layers(&self) -> usize {
        self.layers
    }

    /// the heights, row by row (z outer, x inner)
    pub fn heights(&self) -> &[f32] {
        &self.heights
    }

    /// the weights, `layers` per sample, samples as the heights
    pub fn weights(&self) -> &[u8] {
        &self.weights
    }

    /// the height of sample (i, j), clamped into the grid
    pub fn at(&self, i: i64, j: i64) -> f64 {
        let (i, j) = self.clamp(i, j);
        self.heights[j * self.nx + i] as f64
    }

    /// the weight of `layer` at sample (i, j), clamped into the grid (0 for a layer it does not have)
    pub fn weight_at(&self, i: i64, j: i64, layer: usize) -> u8 {
        if layer >= self.layers {
            return 0;
        }
        let (i, j) = self.clamp(i, j);
        self.weights[(j * self.nx + i) * self.layers + layer]
    }

    /// set sample (i, j) (inside the grid; rounded to f32)
    pub fn set(&mut self, i: usize, j: usize, h: f64) {
        if i < self.nx && j < self.nz {
            self.heights[j * self.nx + i] = h as f32;
        }
    }

    /// set the weights of sample (i, j) (inside the grid; as many as it has layers, the rest of w ignored, missing ones 0)
    pub fn set_weights(&mut self, i: usize, j: usize, w: &[u8]) {
        if i < self.nx && j < self.nz {
            let at = (j * self.nx + i) * self.layers;
            for k in 0..self.layers {
                self.weights[at + k] = w.get(k).copied().unwrap_or(0);
            }
        }
    }

    fn clamp(&self, i: i64, j: i64) -> (usize, usize) {
        (i.clamp(0, self.nx as i64 - 1) as usize, j.clamp(0, self.nz as i64 - 1) as usize)
    }

    /// the cell of (x, z) and the fractions in it, clamped to the grid (outside: the border's values)
    fn cell(&self, x: f64, z: f64) -> Cell {
        let split = |v: f64, o: f64, n: usize| -> (usize, f64) {
            let f = (v - o) / self.spacing;
            let top = (n - 2) as f64;
            if !(f > 0.0) {
                return (0, 0.0);
            }
            if f >= top + 1.0 {
                return (n - 2, 1.0);
            }
            let c = floor(f).min(top);
            (c as usize, f - c)
        };
        let (i, t) = split(x, self.origin[0], self.nx);
        let (j, u) = split(z, self.origin[1], self.nz);
        Cell { i, j, t, u }
    }

    /// the four heights of a cell: (i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)
    fn corners(&self, c: &Cell) -> [f64; 4] {
        let k = c.j * self.nx + c.i;
        let h = |a: usize| self.heights[a] as f64;
        [h(k), h(k + 1), h(k + self.nx), h(k + self.nx + 1)]
    }

    /// the bilinear height at (x, z)
    pub fn height(&self, x: f64, z: f64) -> f64 {
        let c = self.cell(x, z);
        let [h00, h10, h01, h11] = self.corners(&c);
        let (t, u) = (c.t, c.u);
        (h00 * (1.0 - t) + h10 * t) * (1.0 - u) + (h01 * (1.0 - t) + h11 * t) * u
    }

    /// the normal of the bilinear surface at (x, z) (a unit vector, up); on a border between cells the cell above and
    /// to the right of it
    pub fn normal(&self, x: f64, z: f64) -> Vec3 {
        let c = self.cell(x, z);
        let [h00, h10, h01, h11] = self.corners(&c);
        let (t, u) = (c.t, c.u);
        let gx = ((h10 - h00) * (1.0 - u) + (h11 - h01) * u) / self.spacing;
        let gz = ((h01 - h00) * (1.0 - t) + (h11 - h10) * t) / self.spacing;
        up_normal(gx, gz)
    }

    /// the surface of the triangles at (x, z): the height and the triangle's normal (the diagonal from (i, j) to
    /// (i + 1, j + 1); on the diagonal the triangle towards +x)
    pub fn surface(&self, x: f64, z: f64) -> (f64, Vec3) {
        let c = self.cell(x, z);
        let [h00, h10, h01, h11] = self.corners(&c);
        let (t, u) = (c.t, c.u);
        let (gx, gz) = if t >= u { (h10 - h00, h11 - h10) } else { (h11 - h01, h01 - h00) };
        let h = h00 + t * gx + u * gz;
        (h, up_normal(gx / self.spacing, gz / self.spacing))
    }

    /// the bilinear weights of the layers at (x, z), 0 ..= 1 (255 is 1); layers it does not have are 0
    pub fn layer_weights(&self, x: f64, z: f64) -> [f64; MAX_LAYERS] {
        let c = self.cell(x, z);
        let (t, u) = (c.t, c.u);
        let mut out = [0.0; MAX_LAYERS];
        let n = self.layers;
        let k = c.j * self.nx + c.i;
        for (l, o) in out.iter_mut().enumerate().take(n) {
            let w = |a: usize| self.weights[a * n + l] as f64;
            *o = ((w(k) * (1.0 - t) + w(k + 1) * t) * (1.0 - u) + (w(k + self.nx) * (1.0 - t) + w(k + self.nx + 1) * t) * u) / 255.0;
        }
        out
    }

    /// The triangle mesh of the cells i0 .. i1 x j0 .. j1 (vertices i0 ..= i1, j0 ..= j1), the triangles as in the module's
    /// head (counter-clockwise from above), every vertex a point of the surface, smooth normals from central differences
    /// (one-sided at the grid's border), UV the vertex's (x, z) in metres.  For a collision mesh per cell (lib/physics'
    /// TriMesh takes positions and indices) and a renderer.  Err for an empty or out-of-range region or too many triangles
    pub fn mesh(&self, i0: usize, j0: usize, i1: usize, j1: usize) -> Result<Mesh, Error> {
        if !(i0 < i1 && j0 < j1 && i1 < self.nx && j1 < self.nz) {
            return Err(Error::Param("der Ausschnitt liegt nicht im Höhenfeld oder ist leer".into()));
        }
        let (w, h) = (i1 - i0, j1 - j0);
        if (w * h).saturating_mul(2) > MAX_TRIANGLES {
            return Err(Error::TooBig(alloc::format!("mehr als {} Dreiecke", MAX_TRIANGLES)));
        }
        let row = w + 1;
        let n = row * (h + 1);
        let mut m = Mesh { positions: Vec::with_capacity(n), normals: Vec::with_capacity(n), uvs: Vec::with_capacity(n), points: (0..n as u32).collect(),
                           indices: Vec::with_capacity(w * h * 6) };
        for j in j0..=j1 {
            for i in i0..=i1 {
                let (x, z) = (self.origin[0] + i as f64 * self.spacing, self.origin[1] + j as f64 * self.spacing);
                m.positions.push(Vec3::new(x, self.heights[j * self.nx + i] as f64, z));
                m.normals.push(self.vertex_normal(i, j));
                m.uvs.push([x, z]);
            }
        }
        for j in 0..h {
            for i in 0..w {
                let a = (j * row + i) as u32;
                let (b, c, d) = (a + 1, a + row as u32, a + row as u32 + 1);
                m.indices.extend_from_slice(&[a, d, b, a, c, d]);
            }
        }
        Ok(m)
    }

    /// the vertex normal of sample (i, j): central differences, one-sided at the border
    pub fn vertex_normal(&self, i: usize, j: usize) -> Vec3 {
        let (i, j) = (i as i64, j as i64);
        let d = |a: i64, b: i64, n: usize| -> f64 { ((b.min(n as i64 - 1) - a.max(0)) as f64) * self.spacing };
        let gx = (self.at(i + 1, j) - self.at(i - 1, j)) / d(i - 1, i + 1, self.nx);
        let gz = (self.at(i, j + 1) - self.at(i, j - 1)) / d(j - 1, j + 1, self.nz);
        up_normal(gx, gz)
    }

    /// Half the resolution: (nx - 1) / 2 + 1 by (nz - 1) / 2 + 1 samples (rounded up), twice the spacing, the same
    /// origin; sample (i, j) is the tent filter [1 2 1] / 4 in both directions around sample (2i, 2j) (clamped at the
    /// border), the weights too.  The coarser levels of a clipmap; None when it is 2 samples wide or deep already
    pub fn downsampled(&self) -> Option<Heightfield> {
        if self.nx <= 2 || self.nz <= 2 {
            return None;
        }
        let (mx, mz) = (self.nx.div_ceil(2), self.nz.div_ceil(2));
        let mut out = Heightfield::new(mx, mz, self.spacing * 2.0, self.origin, self.layers).ok()?;
        let tent = |f: &dyn Fn(i64, i64) -> f64, i: i64, j: i64| -> f64 {
            let row = |jj: i64| f(i - 1, jj) + 2.0 * f(i, jj) + f(i + 1, jj);
            (row(j - 1) + 2.0 * row(j) + row(j + 1)) / 16.0
        };
        for j in 0..mz {
            for i in 0..mx {
                let (si, sj) = (2 * i as i64, 2 * j as i64);
                out.heights[j * mx + i] = tent(&|a, b| self.at(a, b), si, sj) as f32;
                for l in 0..self.layers {
                    let v = tent(&|a, b| self.weight_at(a, b, l) as f64, si, sj);
                    out.weights[(j * mx + i) * self.layers + l] = floor(v + 0.5).clamp(0.0, 255.0) as u8;
                }
            }
        }
        Some(out)
    }

    /// the heights as whole steps of `unit` metres, row by row, each as the difference to what the three samples before it say
    /// (left + above - above left; outside the grid 0): small numbers on a smooth ground, for a file
    pub fn to_steps(&self, unit: f64) -> Vec<i64> {
        let step = |i: usize, j: usize| floor(self.heights[j * self.nx + i] as f64 / unit + 0.5) as i64;
        let mut out = Vec::with_capacity(self.nx * self.nz);
        for j in 0..self.nz {
            for i in 0..self.nx {
                let at = |a: usize, b: usize| if i < a || j < b { 0 } else { step(i - a, j - b) };
                out.push(at(0, 0) - at(1, 0) - at(0, 1) + at(1, 1));
            }
        }
        out
    }

    /// the heights from what `to_steps` gave: exactly nx * nz numbers
    pub fn set_steps(&mut self, unit: f64, steps: &[i64]) -> Result<(), Error> {
        if steps.len() != self.nx * self.nz {
            return Err(Error::Param(alloc::format!("{} Stufen für {} x {} Punkte", steps.len(), self.nx, self.nz)));
        }
        if !(unit.is_finite() && unit > 0.0) {
            return Err(Error::Param("eine Stufe ist höher als 0".into()));
        }
        let mut row = vec![0i64; self.nx];
        for (to, from) in self.heights.chunks_mut(self.nx).zip(steps.chunks(self.nx)) {
            let (mut left, mut corner) = (0i64, 0i64);
            for ((h, d), above) in to.iter_mut().zip(from).zip(&mut row) {
                let v = d.wrapping_add(left).wrapping_add(*above).wrapping_sub(corner);
                (corner, left, *above) = (*above, v, v);
                *h = (v as f64 * unit) as f32;
            }
        }
        Ok(())
    }

    /// the samples (i0, j0) ..= (i1, j1) alone (clamped to the grid), each at its place
    pub fn cut(&self, i0: usize, j0: usize, i1: usize, j1: usize) -> Result<Heightfield, Error> {
        let (i1, j1) = (i1.min(self.nx - 1), j1.min(self.nz - 1));
        if i0 >= i1 || j0 >= j1 {
            return Err(Error::Param("ein Ausschnitt braucht mindestens 2 x 2 Punkte".into()));
        }
        let origin = [self.origin[0] + i0 as f64 * self.spacing, self.origin[1] + j0 as f64 * self.spacing];
        let mut f = Heightfield::new(i1 - i0 + 1, j1 - j0 + 1, self.spacing, origin, self.layers)?;
        for j in j0..=j1 {
            let (a, b) = (j * self.nx + i0, (j - j0) * f.nx);
            f.heights[b..b + f.nx].copy_from_slice(&self.heights[a..a + f.nx]);
            let l = self.layers;
            f.weights[b * l..(b + f.nx) * l].copy_from_slice(&self.weights[a * l..(a + f.nx) * l]);
        }
        Ok(f)
    }

    /// FNV-1a over the sizes, the spacing and origin's bits, every height's f32 bits and every weight (the same on
    /// every target for the same calls)
    pub fn checksum(&self) -> u64 {
        let mut f = Fnv::new();
        f.u(self.nx as u64);
        f.u(self.nz as u64);
        f.f(self.spacing);
        f.f(self.origin[0]);
        f.f(self.origin[1]);
        f.u(self.layers as u64);
        for h in &self.heights {
            f.u(h.to_bits() as u64);
        }
        for c in self.weights.chunks(8) {
            let mut w = 0u64;
            for (k, b) in c.iter().enumerate() {
                w |= (*b as u64) << (8 * k);
            }
            f.u(w);
        }
        f.0
    }
}

/// the unit normal (-gx, 1, -gz) of a surface with slopes gx (along x) and gz (along z)
fn up_normal(gx: f64, gz: f64) -> Vec3 {
    let l = sqrt(gx * gx + 1.0 + gz * gz);
    Vec3::new(-gx / l, 1.0 / l, -gz / l)
}

// ---------------------------------------------------------------- the test landscape

/// The test landscape of game 2 (Landscape::generate): a river valley running north to south with a small town on its
/// west bank, a castle hill east of it, country roads, gentle fields, hills at the rim.  Four layers: 0 meadow, 1 path
/// (roads, the river's bed), 2 field, 3 rock (steep slopes).  Everything is placed in fractions of `size`, so a smaller
/// one (tests) is the same landscape in miniature.  Made with `new` and changed field by field (it may grow)
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Landscape {
    /// what the noise and the fields are drawn from
    pub seed: u32,
    /// the side of the square in metres (3072: a world of about 3 x 3 km)
    pub size: f64,
    /// metres between samples (1: 3073 x 3073 samples for 3072 m)
    pub spacing: f64,
    /// where its corner (x, z) lies
    pub origin: [f64; 2],
}

/// the layers of the test landscape
pub const MEADOW: usize = 0;
/// roads and the river's bed
pub const PATH: usize = 1;
/// ploughed or sown fields
pub const FIELD: usize = 2;
/// steep slopes
pub const ROCK: usize = 3;

impl Landscape {
    /// 3072 m at 1 m, corner at (0, 0)
    pub const fn new(seed: u32) -> Landscape {
        Landscape { seed, size: 3072.0, spacing: 1.0, origin: [0.0, 0.0] }
    }

    /// where the river runs at z (its centre line's x, relative to the corner)
    pub fn river_x(&self, z: f64) -> f64 {
        let s = self.size;
        s * (0.42 + 0.07 * noise1(z / s * 3.0, self.seed ^ 0x51) + 0.025 * noise1(z / s * 9.0, self.seed ^ 0x52))
    }

    /// the castle hill's centre (x, z) relative to the corner, its radius and height (a spur east of the river)
    pub fn hill(&self) -> ([f64; 2], f64, f64) {
        let s = self.size;
        ([self.river_x(0.36 * s) + 0.13 * s, 0.36 * s], 0.07 * s, 0.03 * s)
    }

    /// the town's centre relative to the corner and its radius
    pub fn town(&self) -> ([f64; 2], f64) {
        let s = self.size;
        ([self.river_x(0.5 * s) - 0.09 * s, 0.5 * s], 0.11 * s)
    }

    /// the country roads, polylines relative to the corner
    pub fn roads(&self) -> Vec<Vec<[f64; 2]>> {
        let s = self.size;
        let (t, _) = self.town();
        let (h, r, _) = self.hill();
        // along the valley on the west bank, from the town up the hill (in two bends), to a village in the south-east,
        // over the river to the east
        let mut along = Vec::new();
        for k in 0..=16 {
            let z = s * k as f64 / 16.0;
            along.push([self.river_x(z) - 0.06 * s, z]);
        }
        let up = vec![t, [h[0] - 1.4 * r, h[1] + 0.9 * r], [h[0] - 0.3 * r, h[1] + 1.1 * r], [h[0] - 0.9 * r, h[1] + 0.2 * r], [h[0] - 0.15 * r, h[1] - 0.05 * r]];
        let village = vec![t, [t[0] + 0.12 * s, t[1] + 0.12 * s], [0.78 * s, 0.74 * s], [0.9 * s, 0.86 * s]];
        let east = vec![[self.river_x(0.62 * s) - 0.06 * s, 0.62 * s], [self.river_x(0.62 * s) + 0.08 * s, 0.6 * s], [s, 0.55 * s]];
        vec![along, up, village, east]
    }

    /// the height at (x, z) relative to the corner, before rounding to f32
    pub fn height_at(&self, x: f64, z: f64) -> f64 {
        self.height_rx(x, z, self.river_x(z))
    }

    /// height_at with the river's x at z (rx) given
    fn height_rx(&self, x: f64, z: f64, rx: f64) -> f64 {
        let s = self.size;
        let seed = self.seed;
        let d = abs(x - rx);
        // the valley: its floor falls gently downstream (south), its sides rise to hills at the rim (about 0.07 of its
        // size above the river)
        let floor_h = 100.0 - 0.004 * z;
        let side = smooth01(d / (0.3 * s));
        let mut h = floor_h + 0.05 * s * side + 0.02 * s * side * (0.5 + 0.5 * fbm(x / s * 4.0, z / s * 4.0, seed ^ 0x10, 3));
        // gentle fields everywhere, rougher away from the river
        h += (1.0 + 2.0 * side) * (1.2 * fbm(x / 160.0, z / 160.0, seed ^ 0x20, 4) + 0.25 * noise2(x / 13.0, z / 13.0, seed ^ 0x21));
        // the town's terrace: drawn towards one level
        let (t, tr) = self.town();
        let rt = dist(x, z, t) / tr;
        if rt < 1.0 {
            let f = 1.0 - smooth01(rt);
            h = h * (1.0 - f) + (floor_h + 3.5) * f;
        }
        // the castle hill, a little flattened on top
        let (c, r, hh) = self.hill();
        let q = dist(x, z, c) / r;
        if q < 1.0 {
            let b = 1.0 - q * q;
            h += hh * b * b * (1.15 - 0.15 * b * b);
        }
        // the river's bed: 3 m deep, 14 m wide, banks rounded
        let bed = 7.0;
        if d < bed * 2.0 {
            let k = d / (bed * 2.0);
            let k = 1.0 - k * k;
            h -= 3.0 * k * k;
        }
        h
    }

    /// the layers' weights at (x, z) relative to the corner (0 ..= 1 each; meadow is what the others leave), with the
    /// slope there (tan of its angle)
    pub fn weights_at(&self, x: f64, z: f64, slope: f64) -> [f64; 4] {
        self.weights_rx(x, z, slope, self.river_x(z), &self.road_segments())
    }

    /// the roads' segments with their boxes grown by the road's half width and edge (min x, min z, max x, max z)
    fn road_segments(&self) -> Vec<([f64; 2], [f64; 2], [f64; 4])> {
        let mut out = Vec::new();
        for road in self.roads() {
            for w in road.windows(2) {
                let (a, b) = (w[0], w[1]);
                let g = 3.5;
                out.push((a, b, [a[0].min(b[0]) - g, a[1].min(b[1]) - g, a[0].max(b[0]) + g, a[1].max(b[1]) + g]));
            }
        }
        out
    }

    fn weights_rx(&self, x: f64, z: f64, slope: f64, rx: f64, roads: &[([f64; 2], [f64; 2], [f64; 4])]) -> [f64; 4] {
        let s = self.size;
        let seed = self.seed;
        let d = abs(x - rx);
        let mut path = 0.0f64;
        for (a, b, bx) in roads {
            if x >= bx[0] && x <= bx[2] && z >= bx[1] && z <= bx[3] {
                // 4 m wide, a soft edge of 1.5 m
                path = path.max(1.0 - smooth01((seg_dist(x, z, *a, *b) - 2.0) / 1.5));
            }
        }
        // the river's bed (gravel) and its banks
        path = path.max(1.0 - smooth01((d - 6.0) / 2.0));
        // fields: a patchwork of rectangles in the flat land away from the river, the town and the hill
        let (t, tr) = self.town();
        let (c, r, _) = self.hill();
        let mut field = 0.0f64;
        let (cw, ch) = (0.04 * s, 0.026 * s);
        let (fx, fz) = (x / cw, z / ch);
        let (ix, iz) = (floor(fx), floor(fz));
        let pick = unit01(hash(ix as i64, iz as i64, seed ^ 0x30));
        if pick < 0.55 && slope < 0.25 && d > 0.05 * s && dist(x, z, t) > tr * 1.05 && dist(x, z, c) > r * 1.1 {
            // a strip of meadow between fields (2 % of a cell on each side)
            let (ex, ez) = ((fx - ix).min(1.0 - (fx - ix)), (fz - iz).min(1.0 - (fz - iz)));
            field = smooth01((ex.min(ez) - 0.02) / 0.02);
        }
        // rock where it is steep (above 35 degrees all rock, below 25 none)
        let rock = smooth01((slope - 0.47) / (0.7 - 0.47));
        let path = path * (1.0 - rock);
        let field = field * (1.0 - path) * (1.0 - rock);
        let meadow = (1.0 - path - field - rock).max(0.0);
        [meadow, path, field, rock]
    }

    /// the heightfield: size / spacing + 1 samples a side, four layers; Err when that is more than MAX_SAMPLES
    pub fn generate(&self) -> Result<Heightfield, Error> {
        if !(self.size.is_finite() && self.size > 0.0 && self.spacing.is_finite() && self.spacing > 0.0) {
            return Err(Error::Param("Größe und Abstand über 0".into()));
        }
        let n = floor(self.size / self.spacing) as usize + 1;
        let mut hf = Heightfield::new(n, n, self.spacing, self.origin, 4)?;
        let rivers: Vec<f64> = (0..n).map(|j| self.river_x(j as f64 * self.spacing)).collect();
        for (j, &rx) in rivers.iter().enumerate() {
            for i in 0..n {
                let h = self.height_rx(i as f64 * self.spacing, j as f64 * self.spacing, rx);
                hf.heights[j * n + i] = h as f32;
            }
        }
        let roads = self.road_segments();
        for (j, &rx) in rivers.iter().enumerate() {
            for i in 0..n {
                let nrm = hf.vertex_normal(i, j);
                // tan of the slope: the normal's horizontal length over its height
                let slope = sqrt(nrm.x * nrm.x + nrm.z * nrm.z) / nrm.y;
                let w = self.weights_rx(i as f64 * self.spacing, j as f64 * self.spacing, slope, rx, &roads);
                let b = |v: f64| floor(v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                let at = (j * n + i) * 4;
                hf.weights[at..at + 4].copy_from_slice(&[b(w[0]), b(w[1]), b(w[2]), b(w[3])]);
            }
        }
        Ok(hf)
    }
}

// ---------------------------------------------------------------- noise from an integer hash

/// a 32-bit hash of a lattice point and a seed (splitmix64's finaliser)
pub fn hash(x: i64, z: i64, seed: u32) -> u32 {
    let mut h = (x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (z as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f) ^ (seed as u64).wrapping_mul(0x1656_67b1_9e37_79f9);
    h ^= h >> 33;
    h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
    h ^= h >> 33;
    h = h.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    h ^= h >> 33;
    (h >> 32) as u32
}

/// a hash as 0 ..= 1 (exactly: 32 bits over 2^32)
fn unit01(h: u32) -> f64 {
    h as f64 / 4_294_967_296.0
}

/// the quintic fade 6t^5 - 15t^4 + 10t^3 (no transcendental function)
fn fade(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// 3t^2 - 2t^3 of t clamped to 0 ..= 1
fn smooth01(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// value noise on the integer lattice, -1 .. 1, faded between the four corners
pub fn noise2(x: f64, z: f64, seed: u32) -> f64 {
    let (fx, fz) = (floor(x), floor(z));
    let (ix, iz) = (fx as i64, fz as i64);
    let (t, u) = (fade(x - fx), fade(z - fz));
    let v = |a: i64, b: i64| unit01(hash(a, b, seed)) * 2.0 - 1.0;
    let a = v(ix, iz) * (1.0 - t) + v(ix + 1, iz) * t;
    let b = v(ix, iz + 1) * (1.0 - t) + v(ix + 1, iz + 1) * t;
    a * (1.0 - u) + b * u
}

/// the same along a line
fn noise1(x: f64, seed: u32) -> f64 {
    noise2(x, 0.5, seed)
}

/// `octaves` of value noise, each twice the frequency and half the amplitude (about -1 .. 1)
fn fbm(x: f64, z: f64, seed: u32, octaves: u32) -> f64 {
    let (mut sum, mut amp, mut f) = (0.0, 0.5, 1.0);
    for k in 0..octaves {
        sum += amp * noise2(x * f, z * f, seed.wrapping_add(k.wrapping_mul(0x9e37_79b9)));
        amp *= 0.5;
        f *= 2.0;
    }
    sum * (1.0 / 0.9375)
}

fn dist(x: f64, z: f64, p: [f64; 2]) -> f64 {
    let (dx, dz) = (x - p[0], z - p[1]);
    sqrt(dx * dx + dz * dz)
}

/// the distance of (x, z) from the segment a b
fn seg_dist(x: f64, z: f64, a: [f64; 2], b: [f64; 2]) -> f64 {
    let (ex, ez) = (b[0] - a[0], b[1] - a[1]);
    let l2 = ex * ex + ez * ez;
    let t = if l2 > 0.0 { (((x - a[0]) * ex + (z - a[1]) * ez) / l2).clamp(0.0, 1.0) } else { 0.0 };
    dist(x, z, [a[0] + t * ex, a[1] + t * ez])
}

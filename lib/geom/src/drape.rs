// drape -- (GAME2, the terrain wave) a flat model laid on a heightfield: ground plates, kerbs, rails, wires that were built
// on y = 0 follow the ground's surface (docs/GEOM.md "Höhenfelder").
//
//   Heightfield::drape     cut along the grid (its lines and its cells' diagonals), then every vertex raised by the ground's
//                          height at its place: a plate on y = 0 lies exactly on the surface Heightfield::surface gives
//   Heightfield::raise     the same without the cuts: for what is short against a cell of the grid, or hangs
//   Heightfield::slope     the ground's slope at a point, without a step from cell to cell (what shades the ground)
//   Heightfield::level     the one height of a box where the ground is flat
//   Heightfield::range     the lowest and the highest ground of a box
//
// The cuts keep the topology: the two triangles at an edge get the same new points on it, so a closed plate stays closed.  Two
// meshes that share an edge (a street's plate beside the next cell's) get the same points there too: a cut is computed from the
// edge's ends in one order, wherever the edge runs.  Every polygon lies in one triangle of the grid at the end, where the ground is a
// plane, so what was plane stays plane, and vertical faces stay vertical.
//
// Deterministic as the rest of the crate: + - * / and square roots.

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use crate::height::Heightfield;
use crate::math::{Vec3, abs, floor};
use crate::{Error, MAX_TRIANGLES, Mesh};

/// nearer than this to a line of the grid (metres) a vertex lies on it
const ON: f64 = 1e-6;

/// the three families of lines every triangle of the grid lies between: x, z, and the diagonals (x - z)
#[derive(Clone, Copy, PartialEq)]
enum Family {
    X,
    Z,
    Diagonal,
}

struct Cutter<'a> {
    field: &'a Heightfield,
    m: Mesh,
    points: u32,
    /// (family, line, point, point) -> the new point; and of two vertices -> the new vertex
    cut_points: BTreeMap<(u8, i64, u32, u32), u32>,
    cut_vertices: BTreeMap<(u8, i64, u32, u32), u32>,
}

fn before(a: Vec3, b: Vec3) -> bool {
    (a.x, a.z, a.y) < (b.x, b.z, b.y)
}

impl Cutter<'_> {
    /// where a vertex lies among the lines of a family, in cells
    fn along(&self, f: Family, v: u32) -> f64 {
        let p = self.m.positions[v as usize];
        let (s, o) = (self.field.spacing(), self.field.origin());
        match f {
            Family::X => (p.x - o[0]) / s,
            Family::Z => (p.z - o[1]) / s,
            Family::Diagonal => (p.x - o[0]) / s - (p.z - o[1]) / s,
        }
    }

    /// the vertex where the edge a - b crosses line k
    fn cut(&mut self, f: Family, k: i64, a: u32, b: u32) -> u32 {
        let key = (f as u8, k, a.min(b), a.max(b));
        if let Some(&v) = self.cut_vertices.get(&key) {
            return v;
        }
        let (a, b) = if before(self.m.positions[a as usize], self.m.positions[b as usize]) { (a, b) } else { (b, a) };
        let (ca, cb) = (self.along(f, a), self.along(f, b));
        let t = (k as f64 - ca) / (cb - ca);
        let (i, j) = (a as usize, b as usize);
        let mut p = self.m.positions[i] + (self.m.positions[j] - self.m.positions[i]) * t;
        let (s, o) = (self.field.spacing(), self.field.origin());
        match f {
            Family::X => p.x = o[0] + k as f64 * s,
            Family::Z => p.z = o[1] + k as f64 * s,
            Family::Diagonal => {}
        }
        let n = (self.m.normals[i] + (self.m.normals[j] - self.m.normals[i]) * t).normalize_or_zero();
        let (u, w) = (self.m.uvs[i], self.m.uvs[j]);
        let (pa, pb) = (self.m.points[i], self.m.points[j]);
        let next = &mut self.points;
        let point = *self.cut_points.entry((f as u8, k, pa.min(pb), pa.max(pb))).or_insert_with(|| {
            *next += 1;
            *next - 1
        });
        let v = self.m.positions.len() as u32;
        self.m.positions.push(p);
        self.m.normals.push(n);
        self.m.uvs.push([u[0] + (w[0] - u[0]) * t, u[1] + (w[1] - u[1]) * t]);
        self.m.points.push(point);
        self.cut_vertices.insert(key, v);
        v
    }

    /// a convex polygon cut along every line of a family it crosses
    fn split(&mut self, f: Family, poly: Vec<u32>, out: &mut Vec<Vec<u32>>) {
        let on = ON / self.field.spacing();
        let mut c: Vec<f64> = poly.iter().map(|&v| self.along(f, v)).collect();
        let (lo, hi) = c.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &v| (a.min(v), b.max(v)));
        let mut rest = poly;
        let mut k = floor(lo + on) as i64 + 1;
        while (k as f64) < hi - on {
            let line = k as f64;
            let (mut below, mut above, mut above_c) = (Vec::new(), Vec::new(), Vec::new());
            for i in 0..rest.len() {
                let j = (i + 1) % rest.len();
                let (a, b) = (rest[i], rest[j]);
                let side = |v: f64| if abs(v - line) <= on { 0 } else if v < line { -1 } else { 1 };
                let (sa, sb) = (side(c[i]), side(c[j]));
                if sa <= 0 {
                    below.push(a);
                }
                if sa >= 0 {
                    above.push(a);
                    above_c.push(if sa == 0 { line } else { c[i] });
                }
                if sa * sb < 0 {
                    let v = self.cut(f, k, a, b);
                    below.push(v);
                    above.push(v);
                    above_c.push(line);
                }
            }
            if below.len() >= 3 {
                out.push(below);
            }
            (rest, c) = (above, above_c);
            k += 1;
        }
        if rest.len() >= 3 {
            out.push(rest);
        }
    }

    /// the triangles of a convex polygon: the fan whose thinnest triangle is the least thin
    fn fan(&self, poly: &[u32], out: &mut Vec<u32>) {
        let n = poly.len();
        if n == 3 {
            out.extend_from_slice(poly);
            return;
        }
        let p = |i: usize| self.m.positions[poly[i % n] as usize];
        let (mut best, mut at) = (-1.0, 0);
        for s in 0..n {
            let mut worst = f64::INFINITY;
            for i in 1..n - 1 {
                let (a, b, c) = (p(s), p(s + i), p(s + i + 1));
                let long = (b - a).length_sq().max((c - b).length_sq()).max((a - c).length_sq());
                worst = worst.min(if long > 0.0 { (b - a).cross(c - a).length() / long } else { 0.0 });
            }
            if worst > best {
                (best, at) = (worst, s);
            }
        }
        for i in 1..n - 1 {
            out.extend_from_slice(&[poly[at], poly[(at + i) % n], poly[(at + i + 1) % n]]);
        }
    }
}

impl Heightfield {
    /// the samples whose cells a box [x0, z0, x1, z1] touches: i0, j0, i1, j1 (clamped to the grid)
    fn touched(&self, b: [f64; 4]) -> [i64; 4] {
        let (s, o) = (self.spacing(), self.origin());
        let on = ON / s;
        let (nx, nz) = (self.nx() as i64 - 1, self.nz() as i64 - 1);
        let lo = |v: f64, o: f64, n: i64| (floor((v - o) / s + on) as i64).clamp(0, n);
        let hi = |v: f64, o: f64, n: i64| (floor((v - o) / s - on) as i64 + 1).clamp(0, n);
        let (i0, j0) = (lo(b[0], o[0], nx), lo(b[1], o[1], nz));
        [i0, j0, hi(b[2], o[0], nx).max(i0), hi(b[3], o[1], nz).max(j0)]
    }

    /// the lowest and the highest sample of the cells a box [x0, z0, x1, z1] touches
    pub fn range(&self, b: [f64; 4]) -> [f64; 2] {
        let [i0, j0, i1, j1] = self.touched(b);
        let mut r = [f64::INFINITY, f64::NEG_INFINITY];
        for j in j0..=j1 {
            for i in i0..=i1 {
                let h = self.at(i, j);
                r = [r[0].min(h), r[1].max(h)];
            }
        }
        r
    }

    /// the height of the ground in a box [x0, z0, x1, z1] where it is the same everywhere (None: it is not)
    pub fn level(&self, b: [f64; 4]) -> Option<f64> {
        let [lo, hi] = self.range(b);
        (lo == hi).then_some(lo)
    }

    /// the ground's slope at (x, z), (along x, along z), metres a metre: the samples' central differences, bilinear between them, so
    /// it has no step where two triangles meet (what a smooth ground is shaded by; Heightfield::surface has the triangle's own)
    pub fn slope(&self, x: f64, z: f64) -> [f64; 2] {
        let (s, o) = (self.spacing(), self.origin());
        let cell = |v: f64, o: f64, n: usize| -> (i64, f64) {
            let f = ((v - o) / s).max(0.0).min((n - 1) as f64);
            let c = floor(f).min((n - 2) as f64);
            (c as i64, f - c)
        };
        let ((i, t), (j, u)) = (cell(x, o[0], self.nx()), cell(z, o[1], self.nz()));
        let g = |i: i64, j: i64| -> [f64; 2] {
            let (nx, nz) = (self.nx() as i64 - 1, self.nz() as i64 - 1);
            let (a, b) = ((i - 1).max(0), (i + 1).min(nx));
            let (c, d) = ((j - 1).max(0), (j + 1).min(nz));
            [(self.at(b, j) - self.at(a, j)) / ((b - a) as f64 * s), (self.at(i, d) - self.at(i, c)) / ((d - c) as f64 * s)]
        };
        let (a, b, c, d) = (g(i, j), g(i + 1, j), g(i, j + 1), g(i + 1, j + 1));
        let mix = |k: usize| (a[k] * (1.0 - t) + b[k] * t) * (1.0 - u) + (c[k] * (1.0 - t) + d[k] * t) * u;
        [mix(0), mix(1)]
    }

    /// A mesh built over flat ground (y = 0) laid on this ground: cut along the grid's lines and diagonals, every vertex raised by the
    /// height below it (Heightfield::surface), the normals tilted with the ground's slope (Heightfield::slope); UV and which vertices share a
    /// point stay.  Where the ground under the whole mesh is flat nothing is cut (at height 0 the same mesh comes back).  Outside the grid
    /// the border's height counts, as in Heightfield::height.  Err for a mesh that is not valid or too many triangles
    pub fn drape(&self, m: &Mesh) -> Result<Mesh, Error> {
        m.validate()?;
        let Some(b) = m.bounds() else { return Ok(m.clone()) };
        if let Some(h) = self.level([b.min.x, b.min.z, b.max.x, b.max.z]) {
            return Ok(if h == 0.0 { m.clone() } else { m.translated(Vec3::new(0.0, h, 0.0)) });
        }
        let points = m.point_count() as u32;
        let mut c = Cutter { field: self, m: Mesh { indices: Vec::new(), ..m.clone() }, points, cut_points: BTreeMap::new(), cut_vertices: BTreeMap::new() };
        let mut polys: Vec<Vec<u32>> = m.indices.chunks_exact(3).map(|t| t.to_vec()).collect();
        for f in [Family::X, Family::Z, Family::Diagonal] {
            let mut out = Vec::with_capacity(polys.len() * 2);
            for p in polys {
                c.split(f, p, &mut out);
            }
            if out.len() > MAX_TRIANGLES {
                return Err(Error::TooBig(alloc::format!("mehr als {} Dreiecke", MAX_TRIANGLES)));
            }
            polys = out;
        }
        let mut indices = Vec::with_capacity(polys.len() * 4);
        for p in &polys {
            c.fan(p, &mut indices);
        }
        let mut out = c.m;
        out.indices = indices;
        if out.triangle_count() > MAX_TRIANGLES {
            return Err(Error::TooBig(alloc::format!("mehr als {} Dreiecke", MAX_TRIANGLES)));
        }
        drop_unused(&mut out);
        self.raise_in_place(&mut out);
        Ok(out)
    }

    /// Heightfield::drape without the cuts: every vertex raised by the height below it.  For what is short against a cell (a stone, a step),
    /// and for what hangs between its points (a wire)
    pub fn raise(&self, m: &Mesh) -> Mesh {
        let mut out = m.clone();
        self.raise_in_place(&mut out);
        out
    }

    fn raise_in_place(&self, m: &mut Mesh) {
        for (p, n) in m.positions.iter_mut().zip(m.normals.iter_mut()) {
            let h = self.surface(p.x, p.z).0;
            let [gx, gz] = self.slope(p.x, p.z);
            p.y += h;
            if n.y != 0.0 && (gx != 0.0 || gz != 0.0) {
                // (y grows with x and z: a normal turns by the inverse transpose of that shear)
                *n = Vec3::new(n.x - gx * n.y, n.y, n.z - gz * n.y).normalize_or_zero();
            }
        }
    }
}

/// vertices no triangle has any more (the polygons an edge of the grid's line left empty): out, the points numbered without gaps
fn drop_unused(m: &mut Mesh) {
    let mut used = vec![false; m.positions.len()];
    for &i in &m.indices {
        used[i as usize] = true;
    }
    if used.iter().all(|u| *u) {
        return;
    }
    let mut at = vec![0u32; used.len()];
    let mut point_at: BTreeMap<u32, u32> = BTreeMap::new();
    let mut out = Mesh { indices: Vec::new(), ..Mesh::default() };
    for (i, u) in used.iter().enumerate() {
        if *u {
            at[i] = out.positions.len() as u32;
            let n = point_at.len() as u32;
            out.points.push(*point_at.entry(m.points[i]).or_insert(n));
            out.positions.push(m.positions[i]);
            out.normals.push(m.normals[i]);
            out.uvs.push(m.uvs[i]);
        }
    }
    out.indices = m.indices.iter().map(|&i| at[i as usize]).collect();
    *m = out;
}

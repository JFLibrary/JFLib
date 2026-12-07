// subdiv -- (GAME2 wave 2c) subdivision surfaces for shaped forms: a cage of polygons (points, faces of three or
// more corners, a UV per corner, a tag per face, sharpness on edges) refined by Catmull-Clark with sharp and
// semi-sharp creases (DeRose, Kass and Truong 1998, the rules of OpenSubdiv without Chaikin's averaging: an edge
// of sharpness s is sharp for floor(s) levels, a fraction blends the smooth and the sharp rule, its children
// carry s - 1), boundaries as infinitely sharp creases whose corners (points of one face) stay where they are,
// and UV interpolated linearly in every face (seams stay seams).  limit() puts the points of an all-quad cage
// onto the limit surface; to_mesh() / to_mesh_tag() make triangle meshes with normals shared across every edge
// but the infinitely sharp ones (the normals are those of the whole surface, so the parts of two tags meet
// without a seam in the light).
//
// The builders are what a script models with: a box of quads, a sheet, a loft through rings with caps (a pole, a
// polygon, a grid), a lathe; extrude a region of faces along steps (box modelling: arms, legs and fingers out of a
// body), solidify a sheet into a shell with a rim, soft moves and scales of the points near a centre; transform,
// merge, weld, select faces by a box, tag them, crease edges by a box or along the border of a tag.
//
// Deterministic like the rest of the crate: + - * / and the correctly rounded square root, sums in a fixed order,
// sorting with unique keys, no hash maps.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use crate::math::{Aabb, Affine, Vec3, abs, atan2, floor};
use crate::mesh::{Groups, Mesh, edge_uses};
use crate::normals::from_corners;
use crate::{Error, MAX_TRIANGLES};

/// Sharpness at and above this is infinite: the crease never decays and normals split across it (stored as
/// `f64::INFINITY`).
pub const SHARP: f64 = 10.0;

/// The most levels of one [`Cage::subdivide`].
pub const MAX_LEVELS: usize = 6;

/// The most faces a cage may have, a subdivided one included.
pub const MAX_FACES: usize = 1 << 22;

/// A crease: the edge between points `a` < `b` and its sharpness (above 0; infinite at [`SHARP`] and above).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crease {
    pub a: u32,
    pub b: u32,
    pub sharpness: f64,
}

/// How a loft closes an end of rings that are loops.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cap {
    /// left open (a boundary)
    None,
    /// a fan of triangles to a point at the ring's middle, moved outward by the value (metres)
    Pole(f64),
    /// a fan of triangles to this point
    Point(Vec3),
    /// one polygon of all the ring's points
    Ngon,
    /// a grid of quads a x b where the ring has 2 (a + b) points; its inner points lie on the Coons patch of the
    /// ring, moved outward by up to the value in the middle (a dome)
    Grid(usize, f64),
}

/// One step of [`Cage::extrude`]: the new ring is the region's boundary loop, scaled about the loop's middle by
/// `scale` along the world axes, turned by `twist` degrees about the path and by the rotation that carries the
/// region's normal into the path's direction, and moved to the loop's middle plus `offset`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub offset: Vec3,
    pub scale: Vec3,
    pub twist: f64,
}

/// A polygon mesh for subdivision: points, faces (corners of face `f` are `corners[starts[f] .. starts[f + 1]]`,
/// counter-clockwise from outside), a UV per corner, a tag per face (what it becomes: a material, a garment) and
/// creases (sorted by `(a, b)`, one per edge).  Every point is a corner of some face; every edge has one or two
/// faces, two in opposite directions; the faces around a point form one fan.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cage {
    pub points: Vec<Vec3>,
    pub starts: Vec<u32>,
    pub corners: Vec<u32>,
    pub uvs: Vec<[f64; 2]>,
    pub tags: Vec<u32>,
    pub creases: Vec<Crease>,
}

/// the topology of a cage: its edges (sorted by their points), the edge after each corner, the edges and the
/// corners of each point
struct Topo {
    ends: Vec<[u32; 2]>,
    /// the faces of an edge, u32::MAX for none
    faces: Vec<[u32; 2]>,
    /// infinity at a boundary
    sharp: Vec<f64>,
    /// the edge from each corner to the next corner of its face
    edge_of: Vec<u32>,
    face_of: Vec<u32>,
    pe_at: Vec<u32>,
    pe: Vec<u32>,
    pc_at: Vec<u32>,
    pc: Vec<u32>,
}

const NONE: u32 = u32::MAX;

/// the subdivision rule of a point
#[derive(Clone, Copy, Debug, PartialEq)]
enum Rule {
    Smooth,
    /// the other ends of its two sharp edges
    Crease(u32, u32),
    Corner,
}

impl Cage {
    /// A cage of points and faces (lists of point indices, counter-clockwise from outside), UV 0, tag 0, no
    /// creases; Err for a face of fewer than three corners or a repeated point, an index out of range, a point no
    /// face uses, an edge of more than two faces or two faces running the same way along it, a point where two fans
    /// of faces meet.
    pub fn new(points: Vec<Vec3>, faces: &[Vec<u32>]) -> Result<Cage, Error> {
        let mut starts = Vec::with_capacity(faces.len() + 1);
        let mut corners = Vec::new();
        starts.push(0u32);
        for f in faces {
            corners.extend_from_slice(f);
            starts.push(corners.len() as u32);
        }
        let n = corners.len();
        let c = Cage { points, starts, corners, uvs: vec![[0.0; 2]; n], tags: vec![0; faces.len()], creases: Vec::new() };
        c.validate()?;
        Ok(c)
    }

    /// the number of faces
    pub fn face_count(&self) -> usize {
        self.starts.len().saturating_sub(1)
    }

    /// the corners of face `f`
    pub fn face(&self, f: usize) -> &[u32] {
        &self.corners[self.starts[f] as usize..self.starts[f + 1] as usize]
    }

    /// the mean of face `f`'s points
    pub fn face_center(&self, f: usize) -> Vec3 {
        let fc = self.face(f);
        let mut s = Vec3::ZERO;
        for &p in fc {
            s += self.points[p as usize];
        }
        s / fc.len() as f64
    }

    /// the area-weighted normal of face `f` (Newell's sum, half its length is the area of a planar face)
    pub fn face_normal_sum(&self, f: usize) -> Vec3 {
        let fc = self.face(f);
        let o = self.points[fc[0] as usize];
        let mut s = Vec3::ZERO;
        for k in 1..fc.len().saturating_sub(1) {
            let (a, b) = (self.points[fc[k] as usize] - o, self.points[fc[k + 1] as usize] - o);
            s += a.cross(b);
        }
        s
    }

    /// the box around every point, None for no points
    pub fn bounds(&self) -> Option<Aabb> {
        let mut it = self.points.iter();
        let mut b = Aabb::point(*it.next()?);
        for &p in it {
            b.grow(p);
        }
        Some(b)
    }

    /// the sharpness of the edge between points `a` and `b` (0 without a crease)
    pub fn sharpness(&self, a: u32, b: u32) -> f64 {
        let key = (a.min(b), a.max(b));
        match self.creases.binary_search_by(|c| (c.a, c.b).cmp(&key)) {
            Ok(i) => self.creases[i].sharpness,
            Err(_) => 0.0,
        }
    }

    /// whether the arrays fit together and the cage is a manifold (see [`Cage::new`])
    pub fn validate(&self) -> Result<(), Error> {
        self.topo().map(|_| ())
    }

    fn topo(&self) -> Result<Topo, Error> {
        let nf = self.face_count();
        let nc = self.corners.len();
        let np = self.points.len();
        if self.starts.first().copied() != Some(0) || self.starts.last().copied() != Some(nc as u32) {
            return Err(Error::Invalid("die Flächen passen nicht zu den Ecken".into()));
        }
        if self.uvs.len() != nc || self.tags.len() != nf {
            return Err(Error::Invalid("UV und Marken passen nicht zu den Ecken und Flächen".into()));
        }
        if nf > MAX_FACES {
            return Err(Error::TooBig(format!("mehr als {} Flächen", MAX_FACES)));
        }
        if !self.points.iter().all(|p| p.is_finite()) || !self.uvs.iter().all(|u| u[0].is_finite() && u[1].is_finite()) {
            return Err(Error::Invalid("eine Zahl ist nicht endlich".into()));
        }
        let mut face_of = vec![0u32; nc];
        let mut used = vec![false; np];
        for f in 0..nf {
            let (s, e) = (self.starts[f] as usize, self.starts[f + 1] as usize);
            if e < s + 3 {
                return Err(Error::Invalid(format!("Fläche {} hat weniger als drei Ecken", f)));
            }
            for c in s..e {
                face_of[c] = f as u32;
                let p = self.corners[c];
                if p as usize >= np {
                    return Err(Error::Invalid(format!("Fläche {} nennt den Punkt {}, es gibt {}", f, p, np)));
                }
                if self.corners[s..c].contains(&p) {
                    return Err(Error::Invalid(format!("Fläche {} hat den Punkt {} zweimal", f, p)));
                }
                used[p as usize] = true;
            }
        }
        if let Some(p) = used.iter().position(|u| !u) {
            return Err(Error::Invalid(format!("der Punkt {} gehört zu keiner Fläche", p)));
        }
        let next = |c: usize| -> usize {
            let f = face_of[c] as usize;
            if c + 1 == self.starts[f + 1] as usize { self.starts[f] as usize } else { c + 1 }
        };
        // the edges: (low, high, corner) sorted
        let mut keys: Vec<(u32, u32, u32)> = (0..nc)
            .map(|c| {
                let (a, b) = (self.corners[c], self.corners[next(c)]);
                (a.min(b), a.max(b), c as u32)
            })
            .collect();
        keys.sort_unstable();
        let mut ends = Vec::new();
        let mut faces = Vec::new();
        let mut edge_of = vec![0u32; nc];
        let mut i = 0;
        while i < keys.len() {
            let mut j = i + 1;
            while j < keys.len() && keys[j].0 == keys[i].0 && keys[j].1 == keys[i].1 {
                j += 1;
            }
            let at = self.points[keys[i].0 as usize] * 0.5 + self.points[keys[i].1 as usize] * 0.5;
            if j - i > 2 {
                return Err(Error::Invalid(format!("die Kante bei ({}, {}, {}) hat mehr als zwei Flächen", at.x, at.y, at.z)));
            }
            if j - i == 2 {
                let (c0, c1) = (keys[i].2 as usize, keys[i + 1].2 as usize);
                if (self.corners[c0] < self.corners[next(c0)]) == (self.corners[c1] < self.corners[next(c1)]) {
                    return Err(Error::Invalid(format!("die zwei Flächen der Kante bei ({}, {}, {}) laufen gleich herum", at.x, at.y, at.z)));
                }
            }
            let e = ends.len() as u32;
            ends.push([keys[i].0, keys[i].1]);
            let f1 = if j - i == 2 { face_of[keys[i + 1].2 as usize] } else { NONE };
            faces.push([face_of[keys[i].2 as usize], f1]);
            for k in &keys[i..j] {
                edge_of[k.2 as usize] = e;
            }
            i = j;
        }
        let ne = ends.len();
        let mut sharp = vec![0.0f64; ne];
        for (e, s) in sharp.iter_mut().enumerate() {
            if faces[e][1] == NONE {
                *s = f64::INFINITY;
            }
        }
        // creases: sorted, on edges, positive
        let mut last: Option<(u32, u32)> = None;
        for c in &self.creases {
            if c.a >= c.b || last.is_some_and(|l| l >= (c.a, c.b)) {
                return Err(Error::Invalid("die Kanten mit Schärfe sind nicht geordnet".into()));
            }
            last = Some((c.a, c.b));
            if !(c.sharpness > 0.0) {
                return Err(Error::Invalid("eine Schärfe muss größer 0 sein".into()));
            }
            match ends.binary_search(&[c.a, c.b]) {
                Ok(e) => {
                    if sharp[e] != f64::INFINITY {
                        sharp[e] = c.sharpness;
                    }
                }
                Err(_) => return Err(Error::Invalid(format!("zwischen den Punkten {} und {} gibt es keine Kante", c.a, c.b))),
            }
        }
        // the edges and the corners of every point
        let mut pe_at = vec![0u32; np + 1];
        for e in &ends {
            pe_at[e[0] as usize + 1] += 1;
            pe_at[e[1] as usize + 1] += 1;
        }
        for p in 0..np {
            pe_at[p + 1] += pe_at[p];
        }
        let mut fill = pe_at.clone();
        let mut pe = vec![0u32; 2 * ne];
        for (e, ab) in ends.iter().enumerate() {
            for &p in ab {
                pe[fill[p as usize] as usize] = e as u32;
                fill[p as usize] += 1;
            }
        }
        let mut pc_at = vec![0u32; np + 1];
        for &p in &self.corners {
            pc_at[p as usize + 1] += 1;
        }
        for p in 0..np {
            pc_at[p + 1] += pc_at[p];
        }
        let mut fill = pc_at.clone();
        let mut pc = vec![0u32; nc];
        for (c, &p) in self.corners.iter().enumerate() {
            pc[fill[p as usize] as usize] = c as u32;
            fill[p as usize] += 1;
        }
        // one fan around every point: its corners joined across the edges they share
        let mut g = Groups::new(nc);
        for e in 0..ne {
            if faces[e][1] == NONE {
                continue;
            }
            for &p in &ends[e] {
                let (f0, f1) = (faces[e][0], faces[e][1]);
                let at = |f: u32| -> u32 {
                    let (s, t) = (self.starts[f as usize] as usize, self.starts[f as usize + 1] as usize);
                    (s..t).find(|&c| self.corners[c] == p).unwrap_or(s) as u32
                };
                g.unite(at(f0), at(f1));
            }
        }
        for p in 0..np {
            let list = &pc[pc_at[p] as usize..pc_at[p + 1] as usize];
            let r = g.find(list[0]);
            if list.iter().any(|&c| g.find(c) != r) {
                let q = self.points[p];
                return Err(Error::Invalid(format!("am Punkt ({}, {}, {}) treffen sich zwei Fächer von Flächen", q.x, q.y, q.z)));
            }
        }
        Ok(Topo { ends, faces, sharp, edge_of, face_of, pe_at, pe, pc_at, pc })
    }

    /// the corner before corner `c` in its face
    fn prev(&self, t: &Topo, c: usize) -> usize {
        let f = t.face_of[c] as usize;
        if c == self.starts[f] as usize { self.starts[f + 1] as usize - 1 } else { c - 1 }
    }

    fn next(&self, t: &Topo, c: usize) -> usize {
        let f = t.face_of[c] as usize;
        if c + 1 == self.starts[f + 1] as usize { self.starts[f] as usize } else { c + 1 }
    }

    /// the rule of point `p` with edges counting as sharp when their sharpness is above `above`
    fn rule(&self, t: &Topo, p: usize, above: f64) -> Rule {
        let faces = t.pc_at[p + 1] - t.pc_at[p];
        if faces == 1 {
            return Rule::Corner;
        }
        let mut found = [NONE; 3];
        let mut k = 0;
        for &e in &t.pe[t.pe_at[p] as usize..t.pe_at[p + 1] as usize] {
            if t.sharp[e as usize] > above {
                if k < 3 {
                    let [a, b] = t.ends[e as usize];
                    found[k] = if a as usize == p { b } else { a };
                }
                k += 1;
            }
        }
        match k {
            0 | 1 => Rule::Smooth,
            2 => Rule::Crease(found[0], found[1]),
            _ => Rule::Corner,
        }
    }

    /// One level of Catmull-Clark: a quad per corner, points numbered vertex points (as before), edge points (in
    /// the order of the sorted edges), face points.
    fn refine(&self) -> Result<Cage, Error> {
        let t = self.topo()?;
        let (np, ne, nf, nc) = (self.points.len(), t.ends.len(), self.face_count(), self.corners.len());
        if nc > MAX_FACES {
            return Err(Error::TooBig(format!("mehr als {} Flächen", MAX_FACES)));
        }
        let pts = &self.points;
        let fp: Vec<Vec3> = (0..nf).map(|f| self.face_center(f)).collect();
        let mut out = Vec::with_capacity(np + ne + nf);
        // vertex points
        for p in 0..np {
            let v = pts[p];
            let parent = self.rule(&t, p, 0.0);
            let child = self.rule(&t, p, 1.0);
            let apply = |r: Rule| -> Vec3 {
                match r {
                    Rule::Corner => v,
                    Rule::Crease(a, b) => (pts[a as usize] + v * 6.0 + pts[b as usize]) / 8.0,
                    Rule::Smooth => {
                        let edges = &t.pe[t.pe_at[p] as usize..t.pe_at[p + 1] as usize];
                        let cs = &t.pc[t.pc_at[p] as usize..t.pc_at[p + 1] as usize];
                        let n = edges.len() as f64;
                        let mut q = Vec3::ZERO;
                        for &c in cs {
                            q += fp[t.face_of[c as usize] as usize];
                        }
                        q = q / cs.len() as f64;
                        let mut r = Vec3::ZERO;
                        for &e in edges {
                            let [a, b] = t.ends[e as usize];
                            r += (pts[a as usize] + pts[b as usize]) * 0.5;
                        }
                        r = r / n;
                        (q + r * 2.0 + v * (n - 3.0)) / n
                    }
                }
            };
            let pv = apply(parent);
            if parent == child {
                out.push(pv);
            } else {
                // the fractional weight: the mean sharpness of the edges that turn smooth now, at most 1
                let (mut sum, mut cnt) = (0.0, 0u32);
                for &e in &t.pe[t.pe_at[p] as usize..t.pe_at[p + 1] as usize] {
                    let s = t.sharp[e as usize];
                    if s > 0.0 && s <= 1.0 {
                        sum += s;
                        cnt += 1;
                    }
                }
                let w = if cnt == 0 { 0.0 } else { (sum / cnt as f64).min(1.0) };
                out.push(pv * w + apply(child) * (1.0 - w));
            }
        }
        // edge points
        for e in 0..ne {
            let [a, b] = t.ends[e];
            let mid = (pts[a as usize] + pts[b as usize]) * 0.5;
            let s = t.sharp[e];
            if s >= 1.0 {
                out.push(mid);
            } else {
                let [f0, f1] = t.faces[e];
                let smooth = (pts[a as usize] + pts[b as usize] + fp[f0 as usize] + fp[f1 as usize]) * 0.25;
                out.push(if s > 0.0 { smooth * (1.0 - s) + mid * s } else { smooth });
            }
        }
        out.extend_from_slice(&fp);
        // faces: one quad per corner, UV linear
        let mut starts = Vec::with_capacity(nc + 1);
        let mut corners = Vec::with_capacity(4 * nc);
        let mut uvs = Vec::with_capacity(4 * nc);
        let mut tags = Vec::with_capacity(nc);
        starts.push(0u32);
        for f in 0..nf {
            let (s, e) = (self.starts[f] as usize, self.starts[f + 1] as usize);
            let mut cu = [0.0; 2];
            for c in s..e {
                cu[0] += self.uvs[c][0];
                cu[1] += self.uvs[c][1];
            }
            let m = (e - s) as f64;
            cu = [cu[0] / m, cu[1] / m];
            for c in s..e {
                let (cn, cp) = (self.next(&t, c), self.prev(&t, c));
                corners.extend_from_slice(&[self.corners[c], (np as u32) + t.edge_of[c], (np + ne + f) as u32, (np as u32) + t.edge_of[cp]]);
                let (u, un, up) = (self.uvs[c], self.uvs[cn], self.uvs[cp]);
                uvs.push(u);
                uvs.push([(u[0] + un[0]) * 0.5, (u[1] + un[1]) * 0.5]);
                uvs.push(cu);
                uvs.push([(up[0] + u[0]) * 0.5, (up[1] + u[1]) * 0.5]);
                tags.push(self.tags[f]);
                starts.push(corners.len() as u32);
            }
        }
        // creases: each sharp edge's halves with one less
        let mut creases = Vec::new();
        for e in 0..ne {
            let s = t.sharp[e];
            if s > 1.0 && t.faces[e][1] != NONE {
                let [a, b] = t.ends[e];
                let m = (np + e) as u32;
                creases.push(Crease { a: a.min(m), b: a.max(m), sharpness: s - 1.0 });
                creases.push(Crease { a: b.min(m), b: b.max(m), sharpness: s - 1.0 });
            }
        }
        creases.sort_by(|x, y| (x.a, x.b).cmp(&(y.a, y.b)));
        Ok(Cage { points: out, starts, corners, uvs, tags, creases })
    }

    /// `levels` levels of Catmull-Clark (0 ..= [`MAX_LEVELS`]); after the first every face is a quad
    pub fn subdivide(&self, levels: usize) -> Result<Cage, Error> {
        if levels > MAX_LEVELS {
            return Err(Error::Param(format!("höchstens {} Stufen, nicht {}", MAX_LEVELS, levels)));
        }
        let mut c = self.clone();
        c.validate()?;
        for _ in 0..levels {
            c = c.refine()?;
        }
        Ok(c)
    }

    /// The points moved onto the limit surface (the masks of Halstead et al.: (n² v + 4 Σ e + Σ d) / (n (n + 5))
    /// for a smooth point of valence n, (e₁ + 4 v + e₂) / 6 on a crease, corners stay).  Err unless every face is
    /// a quad (subdivide once first).  Edges count as sharp when their sharpness is above 0.
    pub fn limit(&self) -> Result<Cage, Error> {
        let t = self.topo()?;
        if (0..self.face_count()).any(|f| self.face(f).len() != 4) {
            return Err(Error::Invalid("die Grenzfläche braucht Vierecke: erst einmal unterteilen".into()));
        }
        let pts = &self.points;
        let mut out = Vec::with_capacity(pts.len());
        for p in 0..pts.len() {
            let v = pts[p];
            out.push(match self.rule(&t, p, 0.0) {
                Rule::Corner => v,
                Rule::Crease(a, b) => (pts[a as usize] + v * 4.0 + pts[b as usize]) / 6.0,
                Rule::Smooth => {
                    let edges = &t.pe[t.pe_at[p] as usize..t.pe_at[p + 1] as usize];
                    let n = edges.len() as f64;
                    let mut e_sum = Vec3::ZERO;
                    for &e in edges {
                        let [a, b] = t.ends[e as usize];
                        e_sum += pts[if a as usize == p { b } else { a } as usize];
                    }
                    let mut d_sum = Vec3::ZERO;
                    for &c in &t.pc[t.pc_at[p] as usize..t.pc_at[p + 1] as usize] {
                        let opp = self.next(&t, self.next(&t, c as usize));
                        d_sum += pts[self.corners[opp] as usize];
                    }
                    (v * (n * n) + e_sum * 4.0 + d_sum) / (n * (n + 5.0))
                }
            });
        }
        Ok(Cage { points: out, ..self.clone() })
    }

    /// The faces as triangles over the points (a quad along its shorter diagonal, the first on a tie; a polygon as a
    /// fan from its first corner) with each triangle's face
    fn triangles(&self) -> (Vec<u32>, Vec<u32>) {
        let mut idx = Vec::new();
        let mut from = Vec::new();
        for f in 0..self.face_count() {
            let s = self.starts[f] as usize;
            let fc = self.face(f);
            let c = |k: usize| (s + k) as u32;
            if fc.len() == 4 {
                let p = |k: usize| self.points[fc[k] as usize];
                if (p(0) - p(2)).length_sq() <= (p(1) - p(3)).length_sq() {
                    idx.extend_from_slice(&[c(0), c(1), c(2), c(0), c(2), c(3)]);
                } else {
                    idx.extend_from_slice(&[c(0), c(1), c(3), c(1), c(2), c(3)]);
                }
                from.extend_from_slice(&[f as u32, f as u32]);
            } else {
                for k in 1..fc.len() - 1 {
                    idx.extend_from_slice(&[c(0), c(k), c(k + 1)]);
                    from.push(f as u32);
                }
            }
        }
        (idx, from)
    }

    /// the triangle mesh of every face (see [`Cage::to_mesh_where`])
    pub fn to_mesh(&self) -> Result<Mesh, Error> {
        self.to_mesh_where(|_| true)
    }

    /// the triangle mesh of the faces of tag `tag` (None when it has none)
    pub fn to_mesh_tag(&self, tag: u32) -> Result<Option<Mesh>, Error> {
        if !self.tags.contains(&tag) {
            return Ok(None);
        }
        self.to_mesh_where(|t| t == tag).map(Some)
    }

    /// The triangle mesh of the faces whose tag passes `keep`: the points are the topology (a UV seam does not open
    /// it), each corner its face's UV, normals shared across every edge but the infinitely sharp ones and the
    /// boundary, weighted by the triangles' angles and computed over the whole surface (two tags meet without a seam
    /// in the light).
    pub fn to_mesh_where(&self, keep: impl Fn(u32) -> bool) -> Result<Mesh, Error> {
        let t = self.topo()?;
        let (idx, from) = self.triangles();
        if idx.len() / 3 > MAX_TRIANGLES {
            return Err(Error::TooBig(format!("mehr als {} Dreiecke", MAX_TRIANGLES)));
        }
        // the whole surface over its points: corners of the triangles are corners of the cage
        let np = self.points.len();
        let whole = Mesh {
            positions: self.points.clone(),
            normals: vec![Vec3::ZERO; np],
            uvs: vec![[0.0; 2]; np],
            points: (0..np as u32).collect(),
            indices: idx.iter().map(|&c| self.corners[c as usize]).collect(),
        };
        let tris = whole.triangle_count();
        let fnorm: Vec<Option<Vec3>> = (0..tris)
            .map(|k| {
                let [p, q, r] = whole.corners(k);
                (q - p).cross(r - p).try_normalize()
            })
            .collect();
        let hard = |a: u32, b: u32| -> bool {
            match t.ends.binary_search(&[a.min(b), a.max(b)]) {
                Ok(e) => t.sharp[e] == f64::INFINITY,
                Err(_) => false,
            }
        };
        let mut groups = Groups::new(3 * tris);
        let uses = edge_uses(&whole);
        let mut i = 0;
        while i < uses.len() {
            let mut j = i + 1;
            while j < uses.len() && uses[j].lo == uses[i].lo && uses[j].hi == uses[i].hi {
                j += 1;
            }
            if j - i == 2 && uses[i].forward != uses[i + 1].forward && !hard(uses[i].lo, uses[i].hi) {
                let (e, f) = (uses[i], uses[i + 1]);
                let (a, k) = (3 * e.tri, e.corner as u32);
                let (b, l) = (3 * f.tri, f.corner as u32);
                groups.unite(a + k, b + (l + 1) % 3);
                groups.unite(a + (k + 1) % 3, b + l);
            }
            i = j;
        }
        let mut sum = vec![Vec3::ZERO; 3 * tris];
        for k in 0..tris {
            let Some(n) = fnorm[k] else { continue };
            let p = whole.corners(k);
            for c in 0..3 {
                let (a, b) = (p[(c + 1) % 3] - p[c], p[(c + 2) % 3] - p[c]);
                let w = atan2(a.cross(b).length(), a.dot(b));
                let r = groups.find((3 * k + c) as u32) as usize;
                sum[r] += n * w;
            }
        }
        // the kept triangles
        let mut sel = Mesh { positions: whole.positions, normals: whole.normals, uvs: whole.uvs, points: whole.points, indices: Vec::new() };
        let mut normal = Vec::new();
        let mut uv = Vec::new();
        for k in 0..tris {
            if !keep(self.tags[from[k] as usize]) {
                continue;
            }
            for c in 0..3 {
                sel.indices.push(whole.indices[3 * k + c]);
                let r = groups.find((3 * k + c) as u32) as usize;
                normal.push(sum[r].try_normalize().or(fnorm[k]).unwrap_or(Vec3::Y));
                uv.push(self.uvs[idx[3 * k + c] as usize]);
            }
        }
        if sel.indices.is_empty() {
            return Ok(Mesh::new());
        }
        Ok(from_corners(&sel, &normal, &uv))
    }

    // ------------------------------------------------------------ editing

    /// The cage mapped by `a` (a map that mirrors turns every face round, so they stay outward)
    pub fn transformed(&self, a: &Affine) -> Cage {
        let mut c = Cage { points: self.points.iter().map(|&p| a.apply(p)).collect(), ..self.clone() };
        if a.determinant() < 0.0 {
            c.reverse_faces();
        }
        c
    }

    /// every face's corners in the other order (inside out)
    pub fn flipped(&self) -> Cage {
        let mut c = self.clone();
        c.reverse_faces();
        c
    }

    fn reverse_faces(&mut self) {
        for f in 0..self.face_count() {
            let (s, e) = (self.starts[f] as usize, self.starts[f + 1] as usize);
            // keep the first corner first: a b c d -> a d c b
            self.corners[s + 1..e].reverse();
            self.uvs[s + 1..e].reverse();
        }
    }

    /// The cages as one (points, faces and creases of each after those before; parts stay apart until welded).
    pub fn merge(cages: &[&Cage]) -> Result<Cage, Error> {
        let mut out = Cage { starts: vec![0], ..Cage::default() };
        for c in cages {
            let (pb, cb) = (out.points.len() as u32, out.corners.len() as u32);
            out.points.extend_from_slice(&c.points);
            out.corners.extend(c.corners.iter().map(|&p| p + pb));
            out.starts.extend(c.starts[1..].iter().map(|&s| s + cb));
            out.uvs.extend_from_slice(&c.uvs);
            out.tags.extend_from_slice(&c.tags);
            out.creases.extend(c.creases.iter().map(|k| Crease { a: k.a + pb, b: k.b + pb, sharpness: k.sharpness }));
            if out.face_count() > MAX_FACES {
                return Err(Error::TooBig(format!("zusammen mehr als {} Flächen", MAX_FACES)));
            }
        }
        Ok(out)
    }

    /// Points at the same place joined into one (bit-equal for `tolerance` 0, else within `tolerance` on every axis,
    /// through chains): a half and its mirror image welded along the plane between them are one surface.  A face
    /// whose corners fall together loses the repeated ones (and goes with fewer than three); creases of edges that
    /// join keep the larger sharpness.  Err when the result is no manifold.
    pub fn weld(&self, tolerance: f64) -> Result<Cage, Error> {
        let np = self.points.len();
        let mut g = Groups::new(np);
        if tolerance > 0.0 {
            let cell = |v: Vec3| -> [i64; 3] {
                let c = |x: f64| floor(x / tolerance).clamp(-9.0e15, 9.0e15) as i64;
                [c(v.x), c(v.y), c(v.z)]
            };
            let mut cells: BTreeMap<[i64; 3], Vec<u32>> = BTreeMap::new();
            for (i, &p) in self.points.iter().enumerate() {
                cells.entry(cell(p)).or_default().push(i as u32);
            }
            let within = |p: Vec3, q: Vec3| abs(q.x - p.x) <= tolerance && abs(q.y - p.y) <= tolerance && abs(q.z - p.z) <= tolerance;
            for (k, list) in &cells {
                for dx in -1..=1i64 {
                    for dy in -1..=1i64 {
                        for dz in -1..=1i64 {
                            let Some(other) = cells.get(&[k[0] + dx, k[1] + dy, k[2] + dz]) else { continue };
                            for &a in list {
                                for &b in other {
                                    if a < b && within(self.points[a as usize], self.points[b as usize]) {
                                        g.unite(a, b);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        } else {
            let mut order: Vec<u32> = (0..np as u32).collect();
            order.sort_unstable_by(|&a, &b| self.points[a as usize].key().cmp(&self.points[b as usize].key()).then(a.cmp(&b)));
            for w in order.windows(2) {
                if self.points[w[0] as usize].key() == self.points[w[1] as usize].key() {
                    g.unite(w[0], w[1]);
                }
            }
        }
        let root: Vec<u32> = (0..np as u32).map(|p| g.find(p)).collect();
        let mut out = Cage { starts: vec![0], ..Cage::default() };
        let mut corners_old = Vec::new();
        for f in 0..self.face_count() {
            let s = self.starts[f] as usize;
            let mut fc: Vec<(u32, usize)> = Vec::new();
            for (k, &p) in self.face(f).iter().enumerate() {
                let r = root[p as usize];
                if fc.last().map(|x| x.0) != Some(r) {
                    fc.push((r, s + k));
                }
            }
            while fc.len() > 1 && fc[0].0 == fc[fc.len() - 1].0 {
                fc.pop();
            }
            if fc.len() < 3 {
                continue;
            }
            for &(r, c) in &fc {
                out.corners.push(r);
                corners_old.push(c);
            }
            out.starts.push(out.corners.len() as u32);
            out.tags.push(self.tags[f]);
        }
        out.uvs = corners_old.iter().map(|&c| self.uvs[c]).collect();
        // the points that remain, numbered in order
        let mut new_id = vec![NONE; np];
        let mut used = vec![false; np];
        for &r in &out.corners {
            used[r as usize] = true;
        }
        for p in 0..np {
            if used[p] {
                new_id[p] = out.points.len() as u32;
                out.points.push(self.points[p]);
            }
        }
        for c in out.corners.iter_mut() {
            *c = new_id[*c as usize];
        }
        let mut creases: Vec<Crease> = Vec::new();
        for k in &self.creases {
            let (a, b) = (new_id[root[k.a as usize] as usize], new_id[root[k.b as usize] as usize]);
            if a != b && a != NONE && b != NONE {
                creases.push(Crease { a: a.min(b), b: a.max(b), sharpness: k.sharpness });
            }
        }
        creases.sort_by(|x, y| (x.a, x.b).cmp(&(y.a, y.b)).then(y.sharpness.total_cmp(&x.sharpness)));
        creases.dedup_by(|x, y| x.a == y.a && x.b == y.b);
        out.creases = creases;
        out.drop_stray_creases();
        out.validate()?;
        Ok(out)
    }

    /// creases on pairs of points that are no edge (after a weld) go
    fn drop_stray_creases(&mut self) {
        let mut edges: Vec<(u32, u32)> = Vec::with_capacity(self.corners.len());
        for f in 0..self.face_count() {
            let fc = self.face(f);
            for k in 0..fc.len() {
                let (a, b) = (fc[k], fc[(k + 1) % fc.len()]);
                edges.push((a.min(b), a.max(b)));
            }
        }
        edges.sort_unstable();
        self.creases.retain(|c| edges.binary_search(&(c.a, c.b)).is_ok());
    }

    /// the faces whose middle lies in `b` (bounds included), in order
    pub fn faces_in(&self, b: &Aabb) -> Vec<u32> {
        (0..self.face_count())
            .filter(|&f| {
                let c = self.face_center(f);
                c.x >= b.min.x && c.x <= b.max.x && c.y >= b.min.y && c.y <= b.max.y && c.z >= b.min.z && c.z <= b.max.z
            })
            .map(|f| f as u32)
            .collect()
    }

    /// the faces of tag `tag`, in order
    pub fn faces_tagged(&self, tag: u32) -> Vec<u32> {
        (0..self.face_count()).filter(|&f| self.tags[f] == tag).map(|f| f as u32).collect()
    }

    /// the cage with these faces tagged `tag`; Err for a face out of range
    pub fn tagged(&self, faces: &[u32], tag: u32) -> Result<Cage, Error> {
        let mut c = self.clone();
        for &f in faces {
            if f as usize >= c.face_count() {
                return Err(Error::Param(format!("die Fläche {} gibt es nicht (es sind {})", f, c.face_count())));
            }
            c.tags[f as usize] = tag;
        }
        Ok(c)
    }

    /// the cage with the sharpness of every edge `pick(a, b)` chooses set (0 removes a crease, [`SHARP`] and above
    /// is infinite)
    pub fn creased(&self, pick: impl Fn(u32, u32) -> Option<f64>) -> Cage {
        let mut map: BTreeMap<(u32, u32), f64> = self.creases.iter().map(|c| ((c.a, c.b), c.sharpness)).collect();
        for f in 0..self.face_count() {
            let fc = self.face(f);
            for k in 0..fc.len() {
                let (a, b) = (fc[k].min(fc[(k + 1) % fc.len()]), fc[k].max(fc[(k + 1) % fc.len()]));
                if let Some(s) = pick(a, b) {
                    if s > 0.0 {
                        map.insert((a, b), if s >= SHARP { f64::INFINITY } else { s });
                    } else {
                        map.remove(&(a, b));
                    }
                }
            }
        }
        Cage { creases: map.into_iter().map(|((a, b), sharpness)| Crease { a, b, sharpness }).collect(), ..self.clone() }
    }

    /// every edge with both points in `b` creased with `sharpness`
    pub fn crease_in(&self, b: &Aabb, sharpness: f64) -> Cage {
        let inside = |p: Vec3| p.x >= b.min.x && p.x <= b.max.x && p.y >= b.min.y && p.y <= b.max.y && p.z >= b.min.z && p.z <= b.max.z;
        let pts = &self.points;
        self.creased(|a, c| (inside(pts[a as usize]) && inside(pts[c as usize])).then_some(sharpness))
    }

    /// every edge between a face of tag `tag` and a face of another tag creased with `sharpness` (the border of a
    /// garment, a cuff)
    pub fn crease_border(&self, tag: u32, sharpness: f64) -> Result<Cage, Error> {
        let t = self.topo()?;
        let mut pairs: Vec<(u32, u32)> = Vec::new();
        for e in 0..t.ends.len() {
            let [f0, f1] = t.faces[e];
            if f1 != NONE && ((self.tags[f0 as usize] == tag) != (self.tags[f1 as usize] == tag)) {
                pairs.push((t.ends[e][0], t.ends[e][1]));
            }
        }
        Ok(self.creased(|a, b| pairs.binary_search(&(a, b)).is_ok().then_some(sharpness)))
    }

    /// The points near `center` moved by `offset` times a smooth falloff of their distance d: (1 - (d / radius)²)²
    /// inside `radius`, 0 outside (a soft brush: a nose, a cheek, a sag)
    pub fn soft_move(&self, center: Vec3, radius: f64, offset: Vec3) -> Cage {
        Cage { points: soft_move_points(&self.points, center, radius, offset), ..self.clone() }
    }

    /// The points near `center` scaled about it by `scale` (per axis), blended with the same falloff as
    /// [`Cage::soft_move`]
    pub fn soft_scale(&self, center: Vec3, radius: f64, scale: Vec3) -> Cage {
        Cage { points: soft_scale_points(&self.points, center, radius, scale), ..self.clone() }
    }

    /// Extrude a region of faces (one piece without holes, inside the surface): its boundary loop is copied once
    /// per step and the copies joined by quads (tagged `side_tag`, else as the region's first face); the region's
    /// faces move to the last copy, carried with it (their inner points too), or, with `cap` a [`Cap::Grid`], are
    /// replaced by a new grid of quads there (fingers out of a palm).  A step's ring is the loop scaled about the
    /// loop's middle along the world axes, twisted about the path, turned with the path from the region's normal
    /// (rotation-minimising frames) and moved by its offset from the loop's middle.
    pub fn extrude(&self, faces: &[u32], steps: &[Step], side_tag: Option<u32>, cap: Cap) -> Result<Cage, Error> {
        let t = self.topo()?;
        let nf = self.face_count();
        if faces.is_empty() || steps.is_empty() {
            return Err(Error::Param("extrude braucht Flächen und mindestens einen Schritt".into()));
        }
        let mut in_region = vec![false; nf];
        for &f in faces {
            if f as usize >= nf {
                return Err(Error::Param(format!("die Fläche {} gibt es nicht (es sind {})", f, nf)));
            }
            in_region[f as usize] = true;
        }
        for s in steps {
            if !(s.offset.is_finite() && s.scale.is_finite() && s.twist.is_finite()) {
                return Err(Error::Param("ein Schritt ist nicht endlich".into()));
            }
        }
        // the boundary: edges with one face in the region and one outside, in the direction of the region's face
        let mut next_of: BTreeMap<u32, (u32, u32)> = BTreeMap::new(); // start point -> (end point, the region's corner)
        for e in 0..t.ends.len() {
            let [f0, f1] = t.faces[e];
            if f1 == NONE {
                if in_region[f0 as usize] {
                    return Err(Error::Param("der Bereich liegt am Rand des Käfigs; extrude braucht Flächen ringsum".into()));
                }
                continue;
            }
            let (a_in, b_in) = (in_region[f0 as usize], in_region[f1 as usize]);
            if a_in == b_in {
                continue;
            }
            let f = if a_in { f0 } else { f1 } as usize;
            let (s, en) = (self.starts[f] as usize, self.starts[f + 1] as usize);
            let [p, q] = t.ends[e];
            for c in s..en {
                let n = self.next(&t, c);
                if (self.corners[c] == p && self.corners[n] == q) || (self.corners[c] == q && self.corners[n] == p) {
                    if next_of.insert(self.corners[c], (self.corners[n], c as u32)).is_some() {
                        return Err(Error::Param("der Rand des Bereichs berührt sich selbst".into()));
                    }
                }
            }
        }
        let Some((&first, _)) = next_of.iter().next() else {
            return Err(Error::Param("der Bereich hat keinen Rand (die ganze Oberfläche?)".into()));
        };
        let mut lp = vec![first];
        let mut cur = first;
        loop {
            let (n, _) = next_of[&cur];
            if n == first {
                break;
            }
            if lp.len() > next_of.len() || !next_of.contains_key(&n) {
                return Err(Error::Param("der Rand des Bereichs ist kein geschlossener Ring".into()));
            }
            lp.push(n);
            cur = n;
        }
        if lp.len() != next_of.len() {
            return Err(Error::Param("der Bereich muss ein zusammenhängendes Stück ohne Löcher sein".into()));
        }
        let m = lp.len();
        // the middle and the normal of the region
        let mut c0 = Vec3::ZERO;
        for &p in &lp {
            c0 += self.points[p as usize];
        }
        c0 = c0 / m as f64;
        let mut nsum = Vec3::ZERO;
        for &f in faces {
            nsum += self.face_normal_sum(f as usize);
        }
        let Some(n0) = nsum.try_normalize() else {
            return Err(Error::Param("der Bereich hat keine Richtung (keine Fläche)".into()));
        };
        // the path's directions and frames: ring k (1 ..= steps) at c0 + offset
        let k_n = steps.len();
        let at = |k: usize| if k == 0 { c0 } else { c0 + steps[k - 1].offset };
        let mut frames: Vec<Affine> = Vec::with_capacity(k_n + 1);
        let mut rot = Affine::IDENTITY;
        let mut dir_prev = n0;
        frames.push(Affine::IDENTITY);
        for k in 1..=k_n {
            let d = if k < k_n { at(k + 1) - at(k - 1) } else { at(k) - at(k - 1) };
            let dir = d.try_normalize().unwrap_or(dir_prev);
            rot = rotate_onto(dir_prev, dir).then_after(&rot);
            dir_prev = dir;
            let st = steps[k - 1];
            let twist = Affine::rotation_about(dir, st.twist).unwrap_or(Affine::IDENTITY);
            // p -> at(k) + twist(rot(scale(p - c0)))
            let lin = twist.then_after(&rot).then_after(&Affine::scale(st.scale));
            let map = Affine::translation(at(k)).then_after(&lin).then_after(&Affine::translation(-c0));
            frames.push(map);
        }
        // the region's inner points (only its faces use them)
        let np = self.points.len();
        let mut points = self.points.clone();
        let mut on_loop = vec![false; np];
        for &p in &lp {
            on_loop[p as usize] = true;
        }
        let last = frames[k_n];
        let mut inner = Vec::new();
        for p in 0..np {
            if on_loop[p] {
                continue;
            }
            let cs = &t.pc[t.pc_at[p] as usize..t.pc_at[p + 1] as usize];
            let mut any_in = false;
            let mut all_in = true;
            for &c in cs {
                if in_region[t.face_of[c as usize] as usize] { any_in = true } else { all_in = false }
            }
            if any_in && all_in {
                inner.push(p);
            } else if any_in {
                return Err(Error::Param("ein Punkt im Bereich gehört auch zu Flächen außerhalb".into()));
            }
        }
        // ring copies: ring k point i
        let mut ring: Vec<Vec<u32>> = vec![lp.clone()];
        for f in frames.iter().skip(1) {
            let mut r = Vec::with_capacity(m);
            for &p in &lp {
                r.push(points.len() as u32);
                points.push(f.apply(self.points[p as usize]));
            }
            ring.push(r);
        }
        for &p in &inner {
            points[p] = last.apply(self.points[p]);
        }
        let last_ring: BTreeMap<u32, u32> = lp.iter().zip(ring[k_n].iter()).map(|(&a, &b)| (a, b)).collect();
        // faces: the rest, then the sides, then the region (moved) or the new grid
        let side = side_tag.unwrap_or(self.tags[faces[0] as usize]);
        let mut out = Cage { points, starts: vec![0], ..Cage::default() };
        for f in 0..nf {
            if in_region[f] {
                continue;
            }
            let (s, e) = (self.starts[f] as usize, self.starts[f + 1] as usize);
            out.corners.extend_from_slice(&self.corners[s..e]);
            out.uvs.extend_from_slice(&self.uvs[s..e]);
            out.tags.push(self.tags[f]);
            out.starts.push(out.corners.len() as u32);
        }
        // UV of the sides: u along the loop (metres of the first ring), v along the path
        let mut u_at = vec![0.0; m + 1];
        for i in 0..m {
            u_at[i + 1] = u_at[i] + (self.points[lp[(i + 1) % m] as usize] - self.points[lp[i] as usize]).length();
        }
        let mut v_at = vec![0.0; k_n + 1];
        for k in 1..=k_n {
            v_at[k] = v_at[k - 1] + (at(k) - at(k - 1)).length();
        }
        for k in 0..k_n {
            for i in 0..m {
                let j = (i + 1) % m;
                out.corners.extend_from_slice(&[ring[k][i], ring[k][j], ring[k + 1][j], ring[k + 1][i]]);
                out.uvs.extend_from_slice(&[[u_at[i], v_at[k]], [u_at[i + 1], v_at[k]], [u_at[i + 1], v_at[k + 1]], [u_at[i], v_at[k + 1]]]);
                out.tags.push(side);
                out.starts.push(out.corners.len() as u32);
            }
        }
        match cap {
            Cap::Grid(a, bulge) => {
                let pts: Vec<Vec3> = ring[k_n].iter().map(|&p| out.points[p as usize]).collect();
                let dir = (at(k_n) - at(k_n.saturating_sub(1))).try_normalize().unwrap_or(n0);
                let tag = self.tags[faces[0] as usize];
                // the old inner points are no longer used: they stay where they are only if something else uses them
                let grid = grid_cap(&mut out.points, &ring[k_n], &pts, a, dir, dir, bulge)?;
                for q in grid {
                    out.corners.extend_from_slice(&q);
                    let uv: Vec<[f64; 2]> = q.iter().map(|&p| planar_uv(out.points[p as usize], dir)).collect();
                    out.uvs.extend_from_slice(&uv);
                    out.tags.push(tag);
                    out.starts.push(out.corners.len() as u32);
                }
            }
            _ => {
                for &f in faces {
                    let (s, e) = (self.starts[f as usize] as usize, self.starts[f as usize + 1] as usize);
                    for c in s..e {
                        let p = self.corners[c];
                        out.corners.push(*last_ring.get(&p).unwrap_or(&p));
                    }
                    out.uvs.extend_from_slice(&self.uvs[s..e]);
                    out.tags.push(self.tags[f as usize]);
                    out.starts.push(out.corners.len() as u32);
                }
            }
        }
        // creases of the loop's edges stay on the base ring; inner creases of the region move with it
        let mut creases = Vec::new();
        for k in &self.creases {
            let (a, b) = (k.a as usize, k.b as usize);
            if on_loop[a] && on_loop[b] {
                creases.push(*k);
                continue;
            }
            let (na, nb) = (*last_ring.get(&k.a).unwrap_or(&k.a), *last_ring.get(&k.b).unwrap_or(&k.b));
            creases.push(Crease { a: na.min(nb), b: na.max(nb), sharpness: k.sharpness });
        }
        creases.sort_by(|x, y| (x.a, x.b).cmp(&(y.a, y.b)));
        creases.dedup_by(|x, y| x.a == y.a && x.b == y.b);
        out.creases = creases;
        out.drop_stray_creases();
        if matches!(cap, Cap::Grid(..)) {
            // the region's inner points are no longer used
            out = out.without_unused_points();
        }
        out.validate()?;
        Ok(out)
    }

    /// Only the faces `faces` (in their order), the points they use numbered again in order, the creases between them
    /// kept: a piece of a surface to build on (hair from a head, a garment from a body).  Err for a face out of range or
    /// none.
    pub fn subset(&self, faces: &[u32]) -> Result<Cage, Error> {
        if faces.is_empty() {
            return Err(Error::Param("subset braucht mindestens eine Fläche".into()));
        }
        let mut out = Cage { points: self.points.clone(), starts: vec![0], creases: self.creases.clone(), ..Cage::default() };
        for &f in faces {
            if f as usize >= self.face_count() {
                return Err(Error::Param(format!("die Fläche {} gibt es nicht (es sind {})", f, self.face_count())));
            }
            let (s, e) = (self.starts[f as usize] as usize, self.starts[f as usize + 1] as usize);
            out.corners.extend_from_slice(&self.corners[s..e]);
            out.uvs.extend_from_slice(&self.uvs[s..e]);
            out.tags.push(self.tags[f as usize]);
            out.starts.push(out.corners.len() as u32);
        }
        out.drop_stray_creases();
        let out = out.without_unused_points();
        out.validate()?;
        Ok(out)
    }

    /// Every point moved by `distance` along its normal (the sum of its faces' Newell normals): a layer over a surface
    /// (cloth over a body, hair over a head); negative moves inward
    pub fn offset(&self, distance: f64) -> Cage {
        let mut nsum = vec![Vec3::ZERO; self.points.len()];
        for f in 0..self.face_count() {
            let n = self.face_normal_sum(f);
            for &p in self.face(f) {
                nsum[p as usize] += n;
            }
        }
        let points = self.points.iter().zip(&nsum).map(|(&p, n)| (p + n.try_normalize().unwrap_or(Vec3::ZERO) * distance).unsigned_zeros()).collect();
        Cage { points, ..self.clone() }
    }

    /// the cage without the points no face uses (numbered again in order; creases follow)
    fn without_unused_points(&self) -> Cage {
        let np = self.points.len();
        let mut used = vec![false; np];
        for &p in &self.corners {
            used[p as usize] = true;
        }
        let mut id = vec![NONE; np];
        let mut points = Vec::new();
        for p in 0..np {
            if used[p] {
                id[p] = points.len() as u32;
                points.push(self.points[p]);
            }
        }
        let creases = self
            .creases
            .iter()
            .filter(|c| used[c.a as usize] && used[c.b as usize])
            .map(|c| {
                let (a, b) = (id[c.a as usize], id[c.b as usize]);
                Crease { a: a.min(b), b: a.max(b), sharpness: c.sharpness }
            })
            .collect();
        let mut c = Cage { points, corners: self.corners.iter().map(|&p| id[p as usize]).collect(), creases, ..self.clone() };
        c.creases.sort_by(|x, y| (x.a, x.b).cmp(&(y.a, y.b)));
        c
    }

    /// A shell of a sheet: the faces again, `thickness` behind them (along the points' normals, inward), turned
    /// round, and a rim of quads along every boundary edge joining the two; the rim's edges creased with
    /// `rim_sharpness` (0: none) so the edge of a garment or a brim stays crisp.  A closed cage gives two nested
    /// shells.
    pub fn solidify(&self, thickness: f64, rim_sharpness: f64) -> Result<Cage, Error> {
        if !(thickness > 0.0 && thickness.is_finite()) {
            return Err(Error::Param(format!("die Stärke muss größer 0 sein, nicht {}", thickness)));
        }
        let t = self.topo()?;
        let np = self.points.len();
        let nf = self.face_count();
        // the points' normals: the sum of their faces' Newell normals
        let mut nsum = vec![Vec3::ZERO; np];
        for f in 0..nf {
            let n = self.face_normal_sum(f);
            for &p in self.face(f) {
                nsum[p as usize] += n;
            }
        }
        let mut points = self.points.clone();
        for p in 0..np {
            let n = nsum[p].try_normalize().unwrap_or(Vec3::Y);
            points.push(self.points[p] - n * thickness);
        }
        let mut out = Cage { points, starts: vec![0], ..Cage::default() };
        for f in 0..nf {
            let (s, e) = (self.starts[f] as usize, self.starts[f + 1] as usize);
            out.corners.extend_from_slice(&self.corners[s..e]);
            out.uvs.extend_from_slice(&self.uvs[s..e]);
            out.tags.push(self.tags[f]);
            out.starts.push(out.corners.len() as u32);
        }
        for f in 0..nf {
            let (s, e) = (self.starts[f] as usize, self.starts[f + 1] as usize);
            out.corners.push(self.corners[s] + np as u32);
            out.uvs.push(self.uvs[s]);
            for c in (s + 1..e).rev() {
                out.corners.push(self.corners[c] + np as u32);
                out.uvs.push(self.uvs[c]);
            }
            out.tags.push(self.tags[f]);
            out.starts.push(out.corners.len() as u32);
        }
        let mut creases: Vec<Crease> = self.creases.clone();
        creases.extend(self.creases.iter().map(|c| Crease { a: c.a + np as u32, b: c.b + np as u32, sharpness: c.sharpness }));
        for e in 0..t.ends.len() {
            if t.faces[e][1] != NONE {
                continue;
            }
            // the face's corner order a -> b; the rim runs b -> a outside, a' -> b' inside
            let f = t.faces[e][0] as usize;
            let (s, en) = (self.starts[f] as usize, self.starts[f + 1] as usize);
            let [p, q] = t.ends[e];
            let mut ab = (p, q);
            let mut uvs = ([0.0; 2], [0.0; 2]);
            for c in s..en {
                let n = self.next(&t, c);
                if self.corners[c] == p && self.corners[n] == q || self.corners[c] == q && self.corners[n] == p {
                    ab = (self.corners[c], self.corners[n]);
                    uvs = (self.uvs[c], self.uvs[n]);
                }
            }
            let (a, b) = ab;
            let (a2, b2) = (a + np as u32, b + np as u32);
            out.corners.extend_from_slice(&[b, a, a2, b2]);
            out.uvs.extend_from_slice(&[uvs.1, uvs.0, [uvs.0[0], uvs.0[1] - thickness], [uvs.1[0], uvs.1[1] - thickness]]);
            out.tags.push(self.tags[f]);
            out.starts.push(out.corners.len() as u32);
            if rim_sharpness > 0.0 {
                let s = if rim_sharpness >= SHARP { f64::INFINITY } else { rim_sharpness };
                creases.push(Crease { a: a.min(b), b: a.max(b), sharpness: s });
                creases.push(Crease { a: a2.min(b2), b: a2.max(b2), sharpness: s });
            }
        }
        creases.sort_by(|x, y| (x.a, x.b).cmp(&(y.a, y.b)));
        creases.dedup_by(|x, y| x.a == y.a && x.b == y.b);
        out.creases = creases;
        out.validate()?;
        Ok(out)
    }

    // ------------------------------------------------------------ builders

    /// A box w x h x d (x, y, z) of quads, nx x ny x nz across its faces, standing on y = 0, centred over the
    /// origin (as geom's box); UV in metres by face as [`Mesh::uv_box`] projects them.  The grid's coordinates are
    /// symmetric about the middle bit for bit (a half and its mirror image weld).
    pub fn cuboid(w: f64, h: f64, d: f64, nx: usize, ny: usize, nz: usize) -> Result<Cage, Error> {
        for (v, n) in [(w, "w"), (h, "h"), (d, "d")] {
            if !(v > 0.0 && v.is_finite()) {
                return Err(Error::Param(format!("{} muss größer 0 sein, nicht {}", n, v)));
            }
        }
        for (k, n) in [(nx, "nx"), (ny, "ny"), (nz, "nz")] {
            if k == 0 || k > 256 {
                return Err(Error::Param(format!("{} muss zwischen 1 und 256 liegen, nicht {}", n, k)));
            }
        }
        let sym = |n: usize, s: f64| -> Vec<f64> { (0..=n).map(|i| (2 * i as i64 - n as i64) as f64 / (2 * n) as f64 * s + 0.0).collect() };
        let xs = sym(nx, w);
        let zs = sym(nz, d);
        let ys: Vec<f64> = (0..=ny).map(|j| if j == ny { h } else { h * j as f64 / ny as f64 }).collect();
        let mut parts = Vec::new();
        // +x, -x, +y, -y, +z, -z: (u grid, v grid, position, outward, uv)
        let faces: [(&[f64], &[f64], fn(f64, f64, &[f64; 3]) -> Vec3, Vec3, fn(Vec3) -> [f64; 2]); 6] = [
            (&zs, &ys, |a, b, e| Vec3::new(e[0], b, a), Vec3::X, |p| [-p.z, p.y]),
            (&zs, &ys, |a, b, e| Vec3::new(-e[0], b, a), -Vec3::X, |p| [p.z, p.y]),
            (&xs, &zs, |a, b, e| Vec3::new(a, e[1], b), Vec3::Y, |p| [p.x, -p.z]),
            (&xs, &zs, |a, b, _| Vec3::new(a, 0.0, b), -Vec3::Y, |p| [p.x, p.z]),
            (&xs, &ys, |a, b, e| Vec3::new(a, b, e[2]), Vec3::Z, |p| [p.x, p.y]),
            (&xs, &ys, |a, b, e| Vec3::new(a, b, -e[2]), -Vec3::Z, |p| [-p.x, p.y]),
        ];
        let ext = [w * 0.5, h, d * 0.5];
        for (us, vs, pos, out, uvf) in faces {
            parts.push(grid_patch(us, vs, |a, b| pos(a, b, &ext), out, uvf));
        }
        let refs: Vec<&Cage> = parts.iter().collect();
        Cage::merge(&refs)?.weld(0.0)
    }

    /// A sheet w x d on y = 0 facing +Y, nx x nz quads, centred over the origin, UV (x, -z) in metres; open (its
    /// border is a boundary).
    pub fn sheet(w: f64, d: f64, nx: usize, nz: usize) -> Result<Cage, Error> {
        if !(w > 0.0 && d > 0.0 && w.is_finite() && d.is_finite()) || nx == 0 || nz == 0 || nx > 1024 || nz > 1024 {
            return Err(Error::Param("sheet: Maße größer 0 und 1 bis 1024 Felder je Richtung".into()));
        }
        let sym = |n: usize, s: f64| -> Vec<f64> { (0..=n).map(|i| (2 * i as i64 - n as i64) as f64 / (2 * n) as f64 * s + 0.0).collect() };
        Ok(grid_patch(&sym(nx, w), &sym(nz, d), |a, b| Vec3::new(a, 0.0, b), Vec3::Y, |p| [p.x, -p.z]))
    }

    /// A loft through `rings` (each a list of points, all of one length): quads between neighbouring rings; `loops`:
    /// each ring closes on itself (a tube), else the rings are open lines (a strip with a boundary).  The faces
    /// point outward: rings are taken counter-clockwise about the path (the way from the first ring's middle to the
    /// last's), turned round otherwise.  Ends of loops close with `start` and `end`.  UV in metres: u along the
    /// rings (their mean length), v along the path; the caps projected onto their plane.
    pub fn loft(rings: &[Vec<Vec3>], loops: bool, start: Cap, end: Cap) -> Result<Cage, Error> {
        let k_n = rings.len();
        if k_n < 2 && !(k_n == 1 && loops && start != Cap::None && end != Cap::None) {
            return Err(Error::Param("loft braucht mindestens zwei Ringe".into()));
        }
        let m = rings[0].len();
        if m < if loops { 3 } else { 2 } || rings.iter().any(|r| r.len() != m) {
            return Err(Error::Param("die Ringe müssen gleich viele Punkte haben, mindestens 3 (2 bei offenen)".into()));
        }
        if m > 4096 || k_n > 4096 {
            return Err(Error::TooBig("höchstens 4096 Ringe und 4096 Punkte je Ring".into()));
        }
        if !rings.iter().all(|r| r.iter().all(|p| p.is_finite())) {
            return Err(Error::Param("ein Punkt ist nicht endlich".into()));
        }
        let mid = |r: &Vec<Vec3>| -> Vec3 {
            let mut s = Vec3::ZERO;
            for &p in r {
                s += p;
            }
            s / r.len() as f64
        };
        let mids: Vec<Vec3> = rings.iter().map(mid).collect();
        // which way the rings turn about the path
        let path = if k_n > 1 { mids[k_n - 1] - mids[0] } else { Vec3::ZERO };
        let mut newell = Vec3::ZERO;
        for i in 0..m {
            let (a, b) = (rings[0][i] - mids[0], rings[0][(i + 1) % m] - mids[0]);
            newell += a.cross(b);
        }
        let axis = if k_n > 1 && path.length_sq() > 0.0 { path } else { newell };
        let flip = loops && newell.dot(axis) < 0.0;
        let mut points: Vec<Vec3> = Vec::with_capacity(k_n * m + 2);
        for r in rings {
            points.extend_from_slice(r);
        }
        let id = |k: usize, i: usize| (k * m + i) as u32;
        let mut perim = 0.0;
        for r in rings {
            let mut s = 0.0;
            for i in 0..(if loops { m } else { m - 1 }) {
                s += (r[(i + 1) % m] - r[i]).length();
            }
            perim += s;
        }
        perim /= k_n as f64;
        let cols = if loops { m } else { m - 1 };
        let mut v_at = vec![0.0; k_n];
        for k in 1..k_n {
            v_at[k] = v_at[k - 1] + (mids[k] - mids[k - 1]).length();
        }
        let mut out = Cage { points, starts: vec![0], ..Cage::default() };
        fn push(out: &mut Cage, corners: &[u32], uvs: &[[f64; 2]]) {
            out.corners.extend_from_slice(corners);
            out.uvs.extend_from_slice(uvs);
            out.tags.push(0);
            out.starts.push(out.corners.len() as u32);
        }
        let u = |i: usize| perim * i as f64 / cols as f64;
        for k in 0..k_n.saturating_sub(1) {
            for i in 0..cols {
                let j = (i + 1) % m;
                push(&mut out, &[id(k, i), id(k, j), id(k + 1, j), id(k + 1, i)], &[[u(i), v_at[k]], [u(i + 1), v_at[k]], [u(i + 1), v_at[k + 1]], [u(i), v_at[k + 1]]]);
            }
        }
        if loops {
            let dir_out = |first: bool| -> Vec3 {
                let n = newell.try_normalize().unwrap_or(Vec3::Y);
                // the outward normal of a cap: against the path at the start, along it at the end
                let n = if flip { -n } else { n };
                if first { -n } else { n }
            };
            for (k, first, cap) in [(0usize, true, start), (k_n - 1, false, end)] {
                let ring: Vec<u32> = (0..m).map(|i| id(k, i)).collect();
                let n = dir_out(first);
                // (faces are turned round at the end when the rings run the other way: build them for that)
                let face_n = if flip { -n } else { n };
                // corners in the order that faces `n`: the ring's own order faces along the path (+newell): the end cap
                // keeps it, the start cap turns it
                let ordered: Vec<u32> = if first { ring.iter().rev().copied().collect() } else { ring.clone() };
                match cap {
                    Cap::None => {}
                    Cap::Ngon => {
                        let uv: Vec<[f64; 2]> = ordered.iter().map(|&p| planar_uv(out.points[p as usize], n)).collect();
                        push(&mut out, &ordered, &uv);
                    }
                    Cap::Pole(_) | Cap::Point(_) => {
                        let c = match cap {
                            Cap::Point(p) => p,
                            Cap::Pole(b) => mids[k] + n * b,
                            _ => Vec3::ZERO,
                        };
                        let pc = out.points.len() as u32;
                        out.points.push(c);
                        for i in 0..m {
                            let (a, b) = (ordered[i], ordered[(i + 1) % m]);
                            let uv = [planar_uv(out.points[a as usize], n), planar_uv(out.points[b as usize], n), planar_uv(c, n)];
                            push(&mut out, &[a, b, pc], &uv);
                        }
                    }
                    Cap::Grid(a, bulge) => {
                        let opts: Vec<Vec3> = ordered.iter().map(|&p| out.points[p as usize]).collect();
                        let quads = grid_cap(&mut out.points, &ordered, &opts, a, n, face_n, bulge)?;
                        for q in quads {
                            let uv: Vec<[f64; 2]> = q.iter().map(|&p| planar_uv(out.points[p as usize], n)).collect();
                            push(&mut out, &q, &uv);
                        }
                    }
                }
            }
        }
        if flip {
            out.reverse_faces();
        }
        out.validate()?;
        Ok(out)
    }

    /// A lathe: the profile `[[radius, y], ...]` turned about the Y axis in `segments` steps, as rings of a loft; a
    /// first or last point on the axis (radius 0) closes that end with a pole there, otherwise the end stays open.
    pub fn lathe(profile: &[[f64; 2]], segments: usize) -> Result<Cage, Error> {
        if !(3..=1024).contains(&segments) || profile.len() < 2 {
            return Err(Error::Param("lathe: mindestens zwei Punkte und 3 bis 1024 Segmente".into()));
        }
        let on_axis = |p: &[f64; 2]| p[0] == 0.0;
        let (s0, s1) = (on_axis(&profile[0]), on_axis(&profile[profile.len() - 1]));
        let body = &profile[if s0 { 1 } else { 0 }..profile.len() - if s1 { 1 } else { 0 }];
        if body.is_empty() || body.iter().any(|p| !(p[0] > 0.0) || !p[1].is_finite()) {
            return Err(Error::Param("lathe: die Radien außer am ersten und letzten Punkt müssen größer 0 sein".into()));
        }
        let rings: Vec<Vec<Vec3>> = body
            .iter()
            .map(|p| {
                (0..segments)
                    .map(|i| {
                        let (s, c) = crate::math::sin_cos_deg(360.0 * i as f64 / segments as f64);
                        Vec3::new(p[0] * s + 0.0, p[1], p[0] * c + 0.0)
                    })
                    .collect()
            })
            .collect();
        let cap = |on: bool, p: &[f64; 2]| if on { Cap::Point(Vec3::new(0.0, p[1], 0.0)) } else { Cap::None };
        Cage::loft(&rings, true, cap(s0, &profile[0]), cap(s1, &profile[profile.len() - 1]))
    }
}

/// A grid of quads over `us` x `vs` mapped by `pos`, turned so its first quad faces `outward`, UV by `uv` of the
/// positions.
fn grid_patch(us: &[f64], vs: &[f64], pos: impl Fn(f64, f64) -> Vec3, outward: Vec3, uv: impl Fn(Vec3) -> [f64; 2]) -> Cage {
    let (nu, nv) = (us.len(), vs.len());
    let mut points = Vec::with_capacity(nu * nv);
    for &v in vs {
        for &u in us {
            points.push(pos(u, v).unsigned_zeros());
        }
    }
    let id = |i: usize, j: usize| (j * nu + i) as u32;
    let q0 = [points[0], points[1], points[nu + 1]];
    let reverse = (q0[1] - q0[0]).cross(q0[2] - q0[0]).dot(outward) < 0.0;
    let mut c = Cage { starts: vec![0], ..Cage::default() };
    for j in 0..nv - 1 {
        for i in 0..nu - 1 {
            let mut q = [id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1)];
            if reverse {
                q = [q[0], q[3], q[2], q[1]];
            }
            c.corners.extend_from_slice(&q);
            c.uvs.extend(q.iter().map(|&p| uv(points[p as usize])));
            c.tags.push(0);
            c.starts.push(c.corners.len() as u32);
        }
    }
    c.points = points;
    c
}

/// UV of a point projected onto the plane with normal `n` (metres): u along a direction across n, v along n × u
fn planar_uv(p: Vec3, n: Vec3) -> [f64; 2] {
    let n = n.try_normalize().unwrap_or(Vec3::Y);
    let r = if abs(n.y) < 0.9 { Vec3::Y } else { Vec3::Z };
    let u = r.cross(n).try_normalize().unwrap_or(Vec3::X);
    let v = n.cross(u);
    [p.dot(u), p.dot(v)]
}

/// The rotation that turns unit vector `a` into unit vector `b` by the shortest arc (for opposite vectors a half
/// turn about an axis across `a`).
fn rotate_onto(a: Vec3, b: Vec3) -> Affine {
    let c = a.dot(b);
    let k = a.cross(b);
    if c > -1.0 + 1e-12 {
        // R = I + [k]x + [k]x² / (1 + c)
        let f = 1.0 / (1.0 + c);
        let m = [
            [1.0 - (k.y * k.y + k.z * k.z) * f, -k.z + k.x * k.y * f, k.y + k.x * k.z * f],
            [k.z + k.x * k.y * f, 1.0 - (k.x * k.x + k.z * k.z) * f, -k.x + k.y * k.z * f],
            [-k.y + k.x * k.z * f, k.x + k.y * k.z * f, 1.0 - (k.x * k.x + k.y * k.y) * f],
        ];
        Affine { m, t: Vec3::ZERO }
    } else {
        let r = if abs(a.x) < 0.9 { Vec3::X } else { Vec3::Y };
        let axis = a.cross(r);
        Affine::rotation_about(axis, 180.0).unwrap_or(Affine::IDENTITY)
    }
}

/// The quads of a grid a x b inside a ring of 2 (a + b) points (`ring` their ids, `pts` their places): side 0 the
/// first a + 1 points, then b, a, b; inner points on the Coons patch of the ring, moved along `n` by `bulge` times
/// (1 - s²)(1 - t²) for s, t from -1 to 1; the quads turned to face `face_n`.  New points go onto `points`.
#[allow(clippy::too_many_arguments)]
fn grid_cap(points: &mut Vec<Vec3>, ring: &[u32], pts: &[Vec3], a: usize, n: Vec3, face_n: Vec3, bulge: f64) -> Result<Vec<[u32; 4]>, Error> {
    let m = ring.len();
    if a == 0 || m % 2 != 0 || 2 * a >= m {
        return Err(Error::Param(format!("ein Gitter-Deckel a x b braucht einen Ring von 2 (a + b) Punkten mit b ab 1; der Ring hat {}, a ist {}", m, a)));
    }
    let b = m / 2 - a;
    let n = n.try_normalize().unwrap_or(Vec3::Y);
    // the grid (i 0..=a along side 0, j 0..=b up the side 1): boundary from the ring
    let mut g = vec![NONE; (a + 1) * (b + 1)];
    let at = |i: usize, j: usize| j * (a + 1) + i;
    let mut k = 0;
    for i in 0..a {
        g[at(i, 0)] = k as u32;
        k += 1;
    }
    for j in 0..b {
        g[at(a, j)] = k as u32;
        k += 1;
    }
    for i in (1..=a).rev() {
        g[at(i, b)] = k as u32;
        k += 1;
    }
    for j in (1..=b).rev() {
        g[at(0, j)] = k as u32;
        k += 1;
    }
    let p = |g: &Vec<u32>, i: usize, j: usize| pts[g[at(i, j)] as usize];
    let mut ids = vec![NONE; (a + 1) * (b + 1)];
    for j in 0..=b {
        for i in 0..=a {
            if g[at(i, j)] != NONE {
                ids[at(i, j)] = ring[g[at(i, j)] as usize];
            }
        }
    }
    for j in 1..b {
        for i in 1..a {
            let (s, t) = (i as f64 / a as f64, j as f64 / b as f64);
            // Coons: the two ruled surfaces less the bilinear corners
            let ruled_s = p(&g, 0, j) * (1.0 - s) + p(&g, a, j) * s;
            let ruled_t = p(&g, i, 0) * (1.0 - t) + p(&g, i, b) * t;
            let bil = p(&g, 0, 0) * ((1.0 - s) * (1.0 - t)) + p(&g, a, 0) * (s * (1.0 - t)) + p(&g, 0, b) * ((1.0 - s) * t) + p(&g, a, b) * (s * t);
            let (ss, tt) = (2.0 * s - 1.0, 2.0 * t - 1.0);
            let dome = bulge * (1.0 - ss * ss) * (1.0 - tt * tt);
            ids[at(i, j)] = points.len() as u32;
            points.push(ruled_s + ruled_t - bil + n * dome);
        }
    }
    // orientation: the grid's first quad must face n
    let q = |i: usize, j: usize| [ids[at(i, j)], ids[at(i + 1, j)], ids[at(i + 1, j + 1)], ids[at(i, j + 1)]];
    let mut quads = Vec::with_capacity(a * b);
    let mut nsum = Vec3::ZERO;
    for j in 0..b {
        for i in 0..a {
            let c = q(i, j);
            let (p0, p1, p2, p3) = (points[c[0] as usize], points[c[1] as usize], points[c[2] as usize], points[c[3] as usize]);
            nsum += (p2 - p0).cross(p3 - p1);
            quads.push(c);
        }
    }
    if nsum.dot(face_n) < 0.0 {
        for c in quads.iter_mut() {
            *c = [c[0], c[3], c[2], c[1]];
        }
    }
    Ok(quads)
}

/// the falloff of the soft brushes: (1 - (d / r)²)² inside r
fn falloff(d2: f64, r: f64) -> f64 {
    let r2 = r * r;
    if !(r > 0.0) || d2 >= r2 {
        return 0.0;
    }
    let x = 1.0 - d2 / r2;
    x * x
}

/// the points near `center` moved by `offset` with the brushes' falloff
pub(crate) fn soft_move_points(points: &[Vec3], center: Vec3, radius: f64, offset: Vec3) -> Vec<Vec3> {
    points.iter().map(|&p| (p + offset * falloff((p - center).length_sq(), radius)).unsigned_zeros()).collect()
}

/// the points near `center` scaled about it by `scale`, blended with the falloff
pub(crate) fn soft_scale_points(points: &[Vec3], center: Vec3, radius: f64, scale: Vec3) -> Vec<Vec3> {
    points
        .iter()
        .map(|&p| {
            let w = falloff((p - center).length_sq(), radius);
            let d = p - center;
            let s = Vec3::new(d.x * scale.x, d.y * scale.y, d.z * scale.z);
            (p + (s - d) * w).unsigned_zeros()
        })
        .collect()
}

impl Mesh {
    /// The vertices near `center` moved by `offset` times the falloff of [`Cage::soft_move`] (a sagging ridge, a
    /// leaning wall); normals computed again within their smoothing groups
    pub fn soft_move(&self, center: Vec3, radius: f64, offset: Vec3) -> Mesh {
        let mut m = Mesh { positions: soft_move_points(&self.positions, center, radius, offset), ..self.clone() };
        m.renormal();
        m
    }
}

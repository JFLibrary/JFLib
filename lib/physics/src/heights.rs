// heights -- a ground as a grid of heights: the second form of a TriMesh (GAME2, engine wave 1)
//
// Two triangles a cell along the diagonal from (i, j) to (i + 1, j + 1), as render3d's terrain and geom's Heightfield.
// Only the heights are stored; a triangle's corners, its index and its active edges follow from its cell, so a query walks
// over the cells under it instead of through a tree.  Every triangle goes through the same code as a mesh's (mesh.rs,
// Surface), and no result depends on the order of a walk: the field gives the bits the mesh of its triangles gives.
//
// What lets a walk skip land is the lowest and the highest sample of each block of 16 x 16 cells (8 bytes to 256 cells):
// a ray over 1 km of open land looks at some 60 blocks and at the cells of those it comes close to.  A change of heights
// works out the blocks it touches anew.
//
// A walk asks for cells with a little room (`pad`): the corners are rounded to f32, a ray's place at a time is rounded to
// f64.  Too many cells cost a little, one too few would lose a hit.

use alloc::vec;
use alloc::vec::Vec;

use crate::math::{Aabb, Vec3, abs, max, min};
use crate::mesh::{MeshError, Surface, box_gap, edge_bits};

/// the most samples a side of a height field
pub const MAX_GRID: usize = 32_769;

/// the cells a side of a block
const BLOCK: usize = 16;

/// The grid of heights inside a [`crate::TriMesh`] ([`crate::TriMesh::from_heights`]): what it was made from, to read.
#[derive(Clone, Debug, PartialEq)]
pub struct HeightGrid {
    nx: usize,
    nz: usize,
    spacing: f64,
    heights: Vec<f32>,
    /// per block its lowest and its highest sample (its border included)
    blocks: Vec<[f32; 2]>,
    /// blocks along x
    bx: usize,
    cos_flat: f64,
    /// the whole field's lowest and highest
    low: f32,
    high: f32,
    /// how much room a walk gives the cells (m)
    pad: f64,
}

/// a ray over fewer cells than this along x and along z does not walk: it asks all of them
const SHORT: i64 = 3;

/// cells along one axis: [first, last], none when the first is the larger
type Span = (i64, i64);

impl HeightGrid {
    pub(crate) fn new(nx: usize, nz: usize, spacing: f64, heights: Vec<f32>, cos_flat: f64) -> Result<HeightGrid, MeshError> {
        let sides = |n: usize| (2..=MAX_GRID).contains(&n);
        if !sides(nx) || !sides(nz) || heights.len() != nx * nz {
            return Err(MeshError::IndexCount);
        }
        let far = (nx.max(nz) - 1) as f64 * spacing;
        // (a spacing f32 holds, and a far corner it holds)
        if !(spacing >= f32::MIN_POSITIVE as f64 && far <= f32::MAX as f64) {
            return Err(MeshError::IndexCount);
        }
        if heights.iter().any(|h| !h.is_finite()) {
            return Err(MeshError::NotFinite);
        }
        let (bx, bz) = ((nx - 1).div_ceil(BLOCK), (nz - 1).div_ceil(BLOCK));
        let mut g = HeightGrid { nx, nz, spacing, heights, blocks: vec![[0.0; 2]; bx * bz], bx, cos_flat, low: 0.0, high: 0.0, pad: far * 2.4e-7 };
        g.measure(0, 0, bx - 1, bz - 1);
        g.extent();
        Ok(g)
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

    /// the heights, row by row (z outer, x inner)
    pub fn heights(&self) -> &[f32] {
        &self.heights
    }

    /// the surface's height at (x, z) of the mesh's frame (on the triangle there), None outside the field
    pub fn height_at(&self, x: f64, z: f64) -> Option<f64> {
        let (u, v) = (x / self.spacing, z / self.spacing);
        if !(u >= 0.0 && v >= 0.0 && u <= (self.nx - 1) as f64 && v <= (self.nz - 1) as f64) {
            return None;
        }
        let (i, j) = ((u as usize).min(self.nx - 2), (v as usize).min(self.nz - 2));
        let (a, b) = (u - i as f64, v - j as f64);
        let h = |i: usize, j: usize| self.heights[j * self.nx + i] as f64;
        let (p, d) = (h(i, j), h(i + 1, j + 1));
        Some(if a >= b {
            let r = h(i + 1, j);
            p + (r - p) * a + (d - r) * b
        } else {
            let r = h(i, j + 1);
            p + (r - p) * b + (d - r) * a
        })
    }

    pub(crate) fn triangles(&self) -> usize {
        2 * (self.nx - 1) * (self.nz - 1)
    }

    pub(crate) fn memory_bytes(&self) -> usize {
        self.heights.capacity() * 4 + self.blocks.capacity() * 8
    }

    pub(crate) fn aabb(&self) -> Aabb {
        Aabb::new(Vec3::new(0.0, self.low as f64, 0.0), Vec3::new(self.at(self.nx - 1), self.high as f64, self.at(self.nz - 1)))
    }

    /// s samples from a on, of n
    fn fits(a: usize, s: usize, n: usize) -> bool {
        s > 0 && a < n && s <= n - a
    }

    /// can the samples of this rectangle take these heights
    pub(crate) fn takes(&self, at: [usize; 2], size: [usize; 2], heights: &[f32]) -> bool {
        Self::fits(at[0], size[0], self.nx) && Self::fits(at[1], size[1], self.nz) && heights.len() == size[0] * size[1] && heights.iter().all(|h| h.is_finite())
    }

    /// new heights for the samples of a rectangle -> false when it does not take them
    pub(crate) fn set(&mut self, at: [usize; 2], size: [usize; 2], heights: &[f32]) -> bool {
        if !self.takes(at, size, heights) {
            return false;
        }
        for (row, new) in heights.chunks_exact(size[0]).enumerate() {
            let a = (at[1] + row) * self.nx + at[0];
            self.heights[a..a + size[0]].copy_from_slice(new);
        }
        // a sample on a block's border belongs to the block before it too
        let first = |a: usize| a.saturating_sub(1) / BLOCK;
        let last = |a: usize, s: usize, n: usize| (a + s - 1).min(n - 2) / BLOCK;
        let (b0, c0) = (first(at[0]), first(at[1]));
        let (b1, c1) = (last(at[0], size[0], self.nx), last(at[1], size[1], self.nz));
        // the whole field's range: worked out anew only when a block that held an end of it changed
        let mut ends = false;
        for c in c0..=c1 {
            for b in b0..=b1 {
                let [l, h] = self.blocks[c * self.bx + b];
                ends |= l <= self.low || h >= self.high;
            }
        }
        self.measure(b0, c0, b1, c1);
        if ends {
            self.extent();
        } else {
            for c in c0..=c1 {
                for b in b0..=b1 {
                    let [l, h] = self.blocks[c * self.bx + b];
                    self.low = self.low.min(l);
                    self.high = self.high.max(h);
                }
            }
        }
        true
    }

    /// the ranges of the blocks b0 ..= b1, c0 ..= c1
    fn measure(&mut self, b0: usize, c0: usize, b1: usize, c1: usize) {
        for c in c0..=c1 {
            for b in b0..=b1 {
                let (x0, x1) = (b * BLOCK, ((b + 1) * BLOCK).min(self.nx - 1));
                let (mut l, mut h) = (f32::INFINITY, f32::NEG_INFINITY);
                for j in c * BLOCK..=((c + 1) * BLOCK).min(self.nz - 1) {
                    for &v in &self.heights[j * self.nx + x0..=j * self.nx + x1] {
                        l = if v < l { v } else { l };
                        h = if v > h { v } else { h };
                    }
                }
                self.blocks[c * self.bx + b] = [l, h];
            }
        }
    }

    fn extent(&mut self) {
        let (mut l, mut h) = (f32::INFINITY, f32::NEG_INFINITY);
        for b in &self.blocks {
            l = if b[0] < l { b[0] } else { l };
            h = if b[1] > h { b[1] } else { h };
        }
        (self.low, self.high) = (l, h);
    }

    /// the box around the cells that have a sample of this rectangle, None when it does not lie in the field
    pub(crate) fn around(&self, at: [usize; 2], size: [usize; 2]) -> Option<Aabb> {
        if !Self::fits(at[0], size[0], self.nx) || !Self::fits(at[1], size[1], self.nz) {
            return None;
        }
        let (x0, x1) = (at[0].saturating_sub(1), (at[0] + size[0]).min(self.nx - 1));
        let (z0, z1) = (at[1].saturating_sub(1), (at[1] + size[1]).min(self.nz - 1));
        let (mut l, mut h) = (f32::INFINITY, f32::NEG_INFINITY);
        for j in z0..=z1 {
            for &v in &self.heights[j * self.nx + x0..=j * self.nx + x1] {
                l = if v < l { v } else { l };
                h = if v > h { v } else { h };
            }
        }
        Some(Aabb::new(Vec3::new(self.at(x0), l as f64, self.at(z0)), Vec3::new(self.at(x1), h as f64, self.at(z1))))
    }

    /// where sample i lies along its axis: rounded as a mesh's corner is
    #[inline]
    fn at(&self, i: usize) -> f64 {
        (i as f64 * self.spacing) as f32 as f64
    }

    /// sample (i, j) as a corner
    #[inline]
    fn corner(&self, i: usize, j: usize) -> Vec3 {
        Vec3::new(self.at(i), self.heights[j * self.nx + i] as f64, self.at(j))
    }

    // ------------------------------------------------------------ handles: bit 0 which of the cell's two, then its column (15
    // bits) and its row

    /// the handle of the triangle with this index
    #[inline]
    pub(crate) fn handle(&self, t: usize) -> usize {
        let (c, w) = (t / 2, self.nx - 1);
        (c / w) << 16 | (c % w) << 1 | (t & 1)
    }

    /// the three corners of triangle k of cell (i, j)
    #[inline]
    fn face(&self, i: usize, j: usize, k: usize) -> [Vec3; 3] {
        let (a, d) = (self.corner(i, j), self.corner(i + 1, j + 1));
        if k == 0 { [a, d, self.corner(i + 1, j)] } else { [a, self.corner(i, j + 1), d] }
    }

    /// the active-edge bits of edge e of a triangle: against the neighbour that shares it, as a mesh's stored flags are
    /// worked out; an edge of the field's border is open, active on both sides
    fn edge(&self, t: usize, e: usize) -> u8 {
        let (i, j, k) = ((t >> 1) & 0x7fff, t >> 16, t & 1);
        // the neighbour's cell, which of its two, its edge (the diagonal joins the cell's own two)
        let (ni, nj, nk, ne) = match (k, e) {
            (0, 0) => (Some(i), Some(j), 1, 2),
            (1, 2) => (Some(i), Some(j), 0, 0),
            // right, above
            (0, 1) => (Some(i + 1), Some(j), 1, 0),
            (0, _) => (Some(i), j.checked_sub(1), 1, 1),
            // left, below
            (_, 0) => (i.checked_sub(1), Some(j), 0, 1),
            _ => (Some(i), Some(j + 1), 0, 2),
        };
        match (ni, nj) {
            (Some(ni), Some(nj)) if ni < self.nx - 1 && nj < self.nz - 1 => edge_bits(&self.face(i, j, k), e, &self.face(ni, nj, nk), ne, self.cos_flat),
            _ => 1 << e | 8 << e,
        }
    }

    /// all six bits of a triangle
    pub(crate) fn flags(&self, t: usize) -> u8 {
        self.edge(t, 0) | self.edge(t, 1) | self.edge(t, 2)
    }

    // ------------------------------------------------------------ the walks

    /// the cells (or blocks) of size `s` metres that lo .. hi touches, within `all`
    #[inline]
    fn span(lo: f64, hi: f64, s: f64, all: Span) -> Span {
        // (the casts to integers go to the nearest there is: an infinite range is all of them, NaN cell 0)
        let f = |v: f64| {
            let k = v as i64;
            if (k as f64) > v { k.saturating_sub(1) } else { k }
        };
        (f(lo / s).max(all.0), f(hi / s).min(all.1))
    }

    /// the cells of block b along an axis of n samples
    #[inline]
    fn cells_of(b: i64, n: usize) -> Span {
        (b * BLOCK as i64, ((b + 1) * BLOCK as i64 - 1).min(n as i64 - 2))
    }

    /// the lowest and the highest corner of cell (i, j)
    #[inline]
    fn cell_range(&self, i: usize, j: usize) -> (f64, f64) {
        let a = j * self.nx + i;
        let (p, q, r, s) = (self.heights[a], self.heights[a + 1], self.heights[a + self.nx], self.heights[a + self.nx + 1]);
        let lo = |a: f32, b: f32| if b < a { b } else { a };
        let hi = |a: f32, b: f32| if b > a { b } else { a };
        (lo(lo(p, q), lo(r, s)) as f64, hi(hi(p, q), hi(r, s)) as f64)
    }

    /// the two triangles of cell (i, j) as a leaf: the handle of the first
    #[inline]
    fn leaf_of(i: i64, j: i64) -> usize {
        (j as usize) << 16 | (i as usize) << 1
    }

    /// every cell, for the references without a walk
    fn every(&self, mut f: impl FnMut(usize)) {
        for j in 0..self.nz as i64 - 1 {
            for i in 0..self.nx as i64 - 1 {
                f(Self::leaf_of(i, j));
            }
        }
    }

    /// the cells a box (already with its room) touches, through the blocks: `f(i, j)`
    fn boxed(&self, b: &Aabb, mut f: impl FnMut(i64, i64)) {
        let (w, d) = ((self.nx - 2) as i64, (self.nz - 2) as i64);
        let (cx, cz) = (Self::span(b.min.x, b.max.x, self.spacing, (0, w)), Self::span(b.min.z, b.max.z, self.spacing, (0, d)));
        if cx.0 > cx.1 || cz.0 > cz.1 {
            return;
        }
        let n = BLOCK as i64;
        for bz in cz.0 / n..=cz.1 / n {
            for bx in cx.0 / n..=cx.1 / n {
                let [l, h] = self.blocks[bz as usize * self.bx + bx as usize];
                if l as f64 > b.max.y || (h as f64) < b.min.y {
                    continue;
                }
                for j in cz.0.max(bz * n)..=cz.1.min(bz * n + n - 1) {
                    for i in cx.0.max(bx * n)..=cx.1.min(bx * n + n - 1) {
                        let (l, h) = self.cell_range(i as usize, j as usize);
                        if l <= b.max.y && h >= b.min.y {
                            f(i, j);
                        }
                    }
                }
            }
        }
    }
}

/// a ray with the size of what it carries, along the axis it runs farther on and across it
struct Sweep {
    o: [f64; 2],
    d: [f64; 2],
    ext: [f64; 2],
    oy: f64,
    dy: f64,
    ey: f64,
}

impl Sweep {
    /// the times within t0 ..= t1 at which the sweep touches lo ..= hi along its main axis, empty when the first is the larger
    #[inline]
    fn times(&self, lo: f64, hi: f64, t0: f64, t1: f64) -> (f64, f64) {
        let (lo, hi) = (lo - self.ext[0], hi + self.ext[0]);
        if self.d[0] == 0.0 {
            return if self.o[0] >= lo && self.o[0] <= hi { (t0, t1) } else { (0.0, -1.0) };
        }
        let (a, b) = ((lo - self.o[0]) / self.d[0], (hi - self.o[0]) / self.d[0]);
        (max(t0, min(a, b)), min(t1, max(a, b)))
    }

    /// what it covers across, from ta to tb
    #[inline]
    fn across(&self, ta: f64, tb: f64) -> (f64, f64) {
        let (a, b) = (self.o[1] + ta * self.d[1], self.o[1] + tb * self.d[1]);
        (min(a, b) - self.ext[1], max(a, b) + self.ext[1])
    }

    /// how high it is from ta to tb
    #[inline]
    fn high(&self, ta: f64, tb: f64) -> (f64, f64) {
        let (a, b) = (self.oy + ta * self.dy, self.oy + tb * self.dy);
        (min(a, b) - self.ey, max(a, b) + self.ey)
    }
}

impl Surface for HeightGrid {
    #[inline]
    fn tri(&self, t: usize) -> [Vec3; 3] {
        self.face((t >> 1) & 0x7fff, t >> 16, t & 1)
    }

    #[inline]
    fn id(&self, t: usize) -> u32 {
        (2 * ((t >> 16) * (self.nx - 1) + ((t >> 1) & 0x7fff)) + (t & 1)) as u32
    }

    fn active(&self, t: usize, e: usize, front: bool) -> bool {
        self.edge(t, e) & (if front { 1u8 } else { 8u8 }) << e != 0
    }

    /// Along the axis the ray runs farther on, block by block and in each block cell by cell; across it the blocks and
    /// cells the sweep covers meanwhile, those left out whose heights it passes over or under
    fn walk_ray(&self, brute: bool, o: Vec3, d: Vec3, ext: Vec3, mut tmax: f64, mut leaf: impl FnMut(usize, usize, f64) -> f64) {
        if brute {
            self.every(|t| tmax = leaf(t, 2, tmax));
            return;
        }
        let pad = self.pad + 1e-12 * o.abs().max_elem();
        let ext = ext + Vec3::splat(pad);
        // a short one (a wheel, a foot): the few cells under all of it, without the walk
        let end = o + d * tmax;
        if end.is_finite() {
            let (lo, hi) = (o.min(end) - ext, o.max(end) + ext);
            let s = self.spacing;
            let (cx, cz) = (Self::span(lo.x, hi.x, s, (0, self.nx as i64 - 2)), Self::span(lo.z, hi.z, s, (0, self.nz as i64 - 2)));
            if cx.1 - cx.0 < SHORT && cz.1 - cz.0 < SHORT {
                for j in cz.0..=cz.1 {
                    for i in cx.0..=cx.1 {
                        let (l, h) = self.cell_range(i as usize, j as usize);
                        if l <= hi.y && h >= lo.y {
                            tmax = leaf(Self::leaf_of(i, j), 2, tmax);
                        }
                    }
                }
                return;
            }
        }
        // x as the main axis, or z
        let along_x = abs(d.x) >= abs(d.z);
        let (n_a, n_c, sw) = if along_x {
            (self.nx, self.nz, Sweep { o: [o.x, o.z], d: [d.x, d.z], ext: [ext.x, ext.z], oy: o.y, dy: d.y, ey: ext.y })
        } else {
            (self.nz, self.nx, Sweep { o: [o.z, o.x], d: [d.z, d.x], ext: [ext.z, ext.x], oy: o.y, dy: d.y, ey: ext.y })
        };
        let s = self.spacing;
        let block = s * BLOCK as f64;
        let (last_a, last_c) = ((n_a - 2) as i64, (n_c - 2) as i64);
        let up = sw.d[0] >= 0.0;
        // the part of the ray within the field's heights and sides
        let Some((t0, t1)) = self.clip(&sw, n_a, n_c, tmax) else {
            return;
        };
        let (a, b) = (sw.o[0] + t0 * sw.d[0], sw.o[0] + t1 * sw.d[0]);
        let blocks = Self::span(min(a, b) - sw.ext[0], max(a, b) + sw.ext[0], block, (0, last_a / BLOCK as i64));
        let order = |(f, l): Span, k: i64| if up { f + k } else { l - k };
        for k in 0..=blocks.1 - blocks.0 {
            let ba = order(blocks, k);
            let (ta, tb) = sw.times(ba as f64 * block, (ba + 1) as f64 * block, t0, min(t1, tmax));
            if ta > tb {
                // (the sweep comes to the later ones later still)
                if ta > tmax {
                    return;
                }
                continue;
            }
            let (lo, hi) = sw.across(ta, tb);
            let over = Self::span(lo, hi, block, (0, last_c / BLOCK as i64));
            let (y0, y1) = sw.high(ta, tb);
            for bc in over.0..=over.1 {
                let [l, h] = self.blocks[if along_x { bc as usize * self.bx + ba as usize } else { ba as usize * self.bx + bc as usize }];
                if l as f64 > y1 || (h as f64) < y0 {
                    continue;
                }
                // the cells of the block along the ray
                let (ca, cc) = (Self::cells_of(ba, n_a), Self::cells_of(bc, n_c));
                let (a, b) = (sw.o[0] + ta * sw.d[0], sw.o[0] + tb * sw.d[0]);
                let cells = Self::span(min(a, b) - sw.ext[0], max(a, b) + sw.ext[0], s, ca);
                for m in 0..=cells.1 - cells.0 {
                    let ia = order(cells, m);
                    let (ua, ub) = sw.times(ia as f64 * s, (ia + 1) as f64 * s, ta, min(tb, tmax));
                    if ua > ub {
                        if ua > tmax {
                            break;
                        }
                        continue;
                    }
                    let (lo, hi) = sw.across(ua, ub);
                    let (y0, y1) = sw.high(ua, ub);
                    let over = Self::span(lo, hi, s, cc);
                    for ic in over.0..=over.1 {
                        let (i, j) = if along_x { (ia, ic) } else { (ic, ia) };
                        let (l, h) = self.cell_range(i as usize, j as usize);
                        if l <= y1 && h >= y0 {
                            tmax = leaf(Self::leaf_of(i, j), 2, tmax);
                        }
                    }
                }
            }
        }
    }

    fn walk_box(&self, brute: bool, bx: &Aabb, mut leaf: impl FnMut(usize, usize)) {
        if brute {
            self.every(|t| leaf(t, 2));
            return;
        }
        let pad = self.pad + 1e-12 * max(bx.min.abs().max_elem(), bx.max.abs().max_elem());
        self.boxed(&bx.expanded(pad), |i, j| leaf(Self::leaf_of(i, j), 2));
    }

    /// First the block nearest to the box (its best distance makes the rest small), then the cells within reach
    fn walk_near(&self, brute: bool, bx: &Aabb, mut best: f64, mut leaf: impl FnMut(usize, usize, f64) -> f64) {
        if brute {
            self.every(|t| best = leaf(t, 2, best));
            return;
        }
        let pad = self.pad + 1e-12 * max(bx.min.abs().max_elem(), bx.max.abs().max_elem());
        let reach = |r: &Aabb, best: f64, leaf: &mut dyn FnMut(usize, usize, f64) -> f64| {
            let mut best = best;
            self.boxed(r, |i, j| {
                let (l, h) = self.cell_range(i as usize, j as usize);
                let (i, j) = (i as usize, j as usize);
                let c = Aabb::new(Vec3::new(self.at(i), l, self.at(j)), Vec3::new(self.at(i + 1), h, self.at(j + 1)));
                if box_gap(&c, bx) <= best + pad {
                    best = leaf(Self::leaf_of(i as i64, j as i64), 2, best);
                }
            });
            best
        };
        let block = self.spacing * BLOCK as f64;
        let bz = self.blocks.len() / self.bx;
        // the block under the box's middle, or the one at the border nearest to it
        let c = bx.center();
        let near = |v: f64, n: usize| Self::span(v, v, block, (0, n as i64 - 1)).0.min(n as i64 - 1) as f64;
        let (i, k) = (near(c.x, self.bx), near(c.z, bz));
        let first = Aabb::new(Vec3::new(i * block, f64::NEG_INFINITY, k * block), Vec3::new((i + 1.0) * block, f64::INFINITY, (k + 1.0) * block));
        best = reach(&first, best, &mut leaf);
        let all = if best.is_finite() { bx.expanded(best + pad) } else { Aabb::new(Vec3::splat(f64::NEG_INFINITY), Vec3::splat(f64::INFINITY)) };
        reach(&all, best, &mut leaf);
    }
}

impl HeightGrid {
    /// the times at which the sweep is within the field's box (its room included)
    fn clip(&self, sw: &Sweep, n_a: usize, n_c: usize, tmax: f64) -> Option<(f64, f64)> {
        let (mut t0, mut t1) = (0.0f64, tmax);
        for (o, d, e, lo, hi) in [
            (sw.o[0], sw.d[0], sw.ext[0], 0.0, (n_a - 1) as f64 * self.spacing),
            (sw.o[1], sw.d[1], sw.ext[1], 0.0, (n_c - 1) as f64 * self.spacing),
            (sw.oy, sw.dy, sw.ey, self.low as f64, self.high as f64),
        ] {
            let (lo, hi) = (lo - e, hi + e);
            if d == 0.0 {
                if !(o >= lo && o <= hi) {
                    return None;
                }
                continue;
            }
            let (a, b) = ((lo - o) / d, (hi - o) / d);
            // (a time is rounded too: by a little of itself)
            let (a, b) = (min(a, b), max(a, b));
            t0 = max(t0, a - abs(a) * 1e-15);
            t1 = min(t1, b + abs(b) * 1e-15);
        }
        // (an infinite or a NaN ray walks nowhere, as through a tree)
        if t0 <= t1 { Some((t0, t1)) } else { None }
    }
}

// compact -- (GAME2 L3, B8) a mesh's vertices in 16 bytes instead of 32 on the GPU (docs/RENDER3D.md "Ecken in 16 Byte"; vertex.wgsl reads
// them), for meshes whose caller asks for it.  Nothing else changes: the same pools, lists, passes and detail levels, meshes of both
// forms beside each other in one draw.
//
//   CompactGrid::of(positions of everything that belongs together) -> Option<CompactGrid>    the finest grid that holds them all
//   center_uvs(&mut uvs, &[triangles of the mesh, of its levels ..])     for textures that repeat: each connected part near uv 0
//   CompactVertices::new(positions, normals, uvs, grid) -> Option<CompactVertices>           on any thread; None: it stays at 32 bytes
//   Renderer::add_compact_mesh(&vertices, indices) -> Result<MeshId>     a mesh like any other; add_mesh_level, set_lods, remove_mesh ..
//
// The 128 bits: 3 x 21 of the position, 2 x 17 of the uv, 2 x 15 of the normal (octahedral), 1 of the grids' number; its other 3 bits are
// in the mesh's base vertex (bits 28 to 30, 0 for a mesh of 32 bytes), so a vertex shader knows from the index alone what it reads.
//
//   position  whole steps of 2^-17 (up to 8 from the origin), 2^-16 (16), 2^-15 (32) or 2^-14 (64): off by half a step an axis at most,
//             4 to 31 micrometres where the unit is a metre.  The steps are powers of two and begin at the origin, never at a mesh's
//             corner: a place has the same code in every mesh of the same grid, so what shares an edge goes on sharing it.  That is why
//             the grid is the caller's choice, one for all that lies in one frame; what of it stays at 32 bytes goes up with
//             CompactGrid::nearest of its places
//   uv        steps of 2^-16 (up to 1 from 0), 2^-15 (2), 2^-14 (4), 2^-13 (8), the finest that holds the mesh: off by 1/16 of a texel of
//             1024 at most, by 1/128 where a mesh stays within 1
//   normal    off by 0.0075 degrees at most (half a step of 1 / 16383 in the octahedral map, times its stretch, root of 18); the axes exact
//
// A mesh stays at 32 bytes (None) when a coordinate is beyond the grid, a uv beyond 8, or a normal not of length 1.

use alloc::vec::Vec;

use gpu::*;

use crate::{MeshData, MeshId, MeshInfo, PoolOf, Renderer, sphere};

/// where a base vertex says that its mesh is a compact one: bits 28 to 30 (vertex.wgsl); below them the mesh's place in 16-byte words
const CODE_SHIFT: u32 = 28;
const AT_MASK: u32 = (1 << CODE_SHIFT) - 1;
/// the elements of 32 bytes the vertices' pool can have at most (8 GiB); compact meshes lie in its first half
pub(crate) const FULL_MAX: u64 = 1 << CODE_SHIFT;
/// the largest whole numbers of a position, a uv, a normal's octahedral value
const P_MAX: i32 = (1 << 20) - 1;
const UV_MAX: i32 = (1 << 16) - 1;
const N_MAX: i32 = (1 << 14) - 1;
/// the pairs of a position's and a uv's grid there are numbers for, in their order: 2^-17 / 2^-16 / 2^-15 with each of the four of uv,
/// 2^-14 with the two coarser ones (vertex.wgsl vertex_grid)
const GRIDS: [(u8, u8); 14] = [(0, 0), (0, 1), (0, 2), (0, 3), (1, 0), (1, 1), (1, 2), (1, 3), (2, 0), (2, 1), (2, 2), (2, 3), (3, 2), (3, 3)];

/// 2^-e
fn step(e: u8) -> f32 {
    f32::from_bits((127 - e as u32) << 23)
}

/// (GAME2 L3) the steps of compact vertices' positions, 2^-17 to 2^-14: the same for all meshes that lie in one frame and meet there
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CompactGrid(u8);

impl CompactGrid {
    /// the finest grid that holds every coordinate up to `extent` either way (None: beyond 64)
    pub fn holding(extent: f32) -> Option<CompactGrid> {
        (0..4).map(CompactGrid).find(|g| extent <= g.reach())
    }

    /// the finest grid that holds all these positions: of a model, of everything that meets (None: one is beyond 64 or not a number)
    pub fn of<'a>(positions: impl IntoIterator<Item = &'a [f32; 3]>) -> Option<CompactGrid> {
        let mut most = 0.0f32;
        for p in positions {
            for v in p {
                // (a NaN is not below: it is taken and then no grid holds it)
                if !(v.abs() <= most) {
                    most = v.abs();
                    if most.is_nan() {
                        return None;
                    }
                }
            }
        }
        CompactGrid::holding(most)
    }

    /// the distance of two neighbouring values; a coordinate is off by half of it at most
    pub fn step(self) -> f32 {
        step(17 - self.0)
    }

    /// the largest coordinate it holds
    pub fn reach(self) -> f32 {
        P_MAX as f32 * self.step()
    }

    /// the place of the grid nearest to p, where a compact vertex of p is drawn: for the meshes of the same frame that stay at 32 bytes (a
    /// uv too far from 0, say), so that they still meet the compact ones at the very same places.  p as it is beyond the grid
    pub fn nearest(self, p: [f32; 3]) -> [f32; 3] {
        let (step, reach) = (self.step(), self.reach());
        p.map(|v| if v.abs() <= reach { nearest(v / step) as f32 * step } else { v })
    }
}

/// the nearest whole number, halves away from 0 (a mirror image has the mirrored numbers); `v` below 2^24
#[inline]
fn nearest(v: f32) -> i32 {
    let t = v as i32;
    let rest = v - t as f32;
    t + (rest >= 0.5) as i32 - (rest <= -0.5) as i32
}

/// a unit normal's place in the octahedral map, in whole numbers
#[inline]
fn oct(n: [f32; 3]) -> (i32, i32) {
    let k = N_MAX as f32 / (n[0].abs() + n[1].abs() + n[2].abs());
    let (x, y) = (n[0] * k, n[1] * k);
    if n[2] >= 0.0 {
        return (nearest(x), nearest(y));
    }
    let m = N_MAX as f32;
    (nearest(if x >= 0.0 { m - y.abs() } else { y.abs() - m }), nearest(if y >= 0.0 { m - x.abs() } else { x.abs() - m }))
}

/// (GAME2 L3) a mesh's vertices in 16 bytes each, ready for Renderer::add_compact_mesh; made on any thread
#[derive(Clone, Debug)]
pub struct CompactVertices {
    words: Vec<[u32; 4]>,
    /// the number of its pair in GRIDS
    pair: usize,
    center: [f64; 3],
    radius: f64,
}

impl CompactVertices {
    /// a mesh's positions, normals and uv in 16 bytes a vertex.  None when they do not fit within the errors above, and the mesh goes to
    /// Renderer::add_mesh as it is: a coordinate beyond `grid`, a uv beyond 8 either way (center_uvs brings most of them near 0), a normal
    /// not of length 1 (a thousandth), values not one per vertex, none, not finite
    pub fn new(positions: &[[f32; 3]], normals: &[[f32; 3]], uvs: &[[f32; 2]], grid: CompactGrid) -> Option<CompactVertices> {
        let n = positions.len();
        if n == 0 || normals.len() != n || uvs.len() != n {
            return None;
        }
        // (a NaN fails each comparison)
        let reach = grid.reach();
        if !positions.iter().all(|p| p[0].abs() <= reach && p[1].abs() <= reach && p[2].abs() <= reach) {
            return None;
        }
        if !normals.iter().all(|n| (n[0] * n[0] + n[1] * n[1] + n[2] * n[2] - 1.0).abs() <= 2e-3) {
            return None;
        }
        let far = uvs.iter().fold(0.0f32, |m, t| if t[0].abs().max(t[1].abs()) <= m { m } else { t[0].abs().max(t[1].abs()) });
        if !uvs.iter().all(|t| t[0].is_finite() && t[1].is_finite()) {
            return None;
        }
        let pair = GRIDS.iter().position(|&(p, t)| p == grid.0 && far <= UV_MAX as f32 * step(16 - t))?;
        // (powers of two: these products are exact)
        let (kp, kt) = (1.0 / grid.step(), 1.0 / step(16 - GRIDS[pair].1));
        let low = (pair as u32 & 1) << 31;
        let words = positions.iter().zip(normals).zip(uvs).map(|((p, n), t)| {
            let (x, y, z) = (nearest(p[0] * kp) as u32 & 0x1f_ffff, nearest(p[1] * kp) as u32 & 0x1f_ffff, nearest(p[2] * kp) as u32 & 0x1f_ffff);
            let (u, v) = (nearest(t[0] * kt) as u32 & 0x1_ffff, nearest(t[1] * kt) as u32 & 0x1_ffff);
            let (a, b) = oct(*n);
            [x | y << 21, y >> 11 | z << 10 | low, u | (a as u32) << 17, v | (b as u32) << 17]
        }).collect();
        let (center, radius) = sphere(positions.iter());
        Some(CompactVertices { words, pair, center, radius })
    }

    pub fn len(&self) -> usize {
        self.words.len()
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// the grid of its positions
    pub fn grid(&self) -> CompactGrid {
        CompactGrid(GRIDS[self.pair].0)
    }

    /// the distance of two neighbouring values of its uv
    pub fn uv_step(&self) -> f32 {
        step(16 - GRIDS[self.pair].1)
    }

    /// vertex i as the shader sees it: position, normal, uv (vertex.wgsl in f32; the normal's root to its last places)
    pub fn vertex(&self, i: usize) -> ([f32; 3], [f32; 3], [f32; 2]) {
        let w = self.words[i];
        let s = |v: u32, up: u32, down: u32| ((v << up) as i32 >> down) as f32;
        let (kp, kt) = (self.grid().step(), self.uv_step());
        let p = [s(w[0], 11, 11) * kp, s(w[0] >> 21 | w[1] << 11, 11, 11) * kp, s(w[1], 1, 11) * kp];
        let (x, y) = (s(w[2], 0, 17) / N_MAX as f32, s(w[3], 0, 17) / N_MAX as f32);
        let z = 1.0 - x.abs() - y.abs();
        let t = (-z).max(0.0);
        let n = [x + if x >= 0.0 { -t } else { t }, y + if y >= 0.0 { -t } else { t }, z].map(|v| v as f64);
        let l = crate::math::len(n);
        (p, n.map(|v| (v / l) as f32), [s(w[2], 15, 15) * kt, s(w[3], 15, 15) * kt])
    }
}

/// (GAME2 L3) for a mesh whose textures repeat (Wrap::Repeat, no Detail, no Leaves): every connected part of it moved in uv by whole
/// numbers so that it lies around 0.  The picture is the same, the steps of its compact form are finer (a model's uv often count metres
/// from one end to the other).  `triangles`: the indices of the mesh and of all its levels (three a triangle, those out of range are
/// passed over); vertices none of them uses are moved each for itself
pub fn center_uvs(uvs: &mut [[f32; 2]], triangles: &[&[u32]]) {
    let n = uvs.len();
    let mut up: Vec<u32> = (0..n as u32).collect();
    fn root(up: &mut [u32], mut i: u32) -> u32 {
        while up[i as usize] != i {
            let next = up[up[i as usize] as usize];
            up[i as usize] = next;
            i = next;
        }
        i
    }
    for t in triangles.iter().flat_map(|l| l.chunks_exact(3)) {
        if t.iter().any(|&i| i as usize >= n) {
            continue;
        }
        let a = root(&mut up, t[0]);
        let b = root(&mut up, t[1]);
        let c = root(&mut up, t[2]);
        // (the smallest is the root: a part's first vertex comes before the others)
        let m = a.min(b).min(c);
        up[a as usize] = m;
        up[b as usize] = m;
        up[c as usize] = m;
    }
    // per part the box of its uv, at its root
    let mut boxes: Vec<[f32; 4]> = alloc::vec![[f32::MAX, f32::MAX, f32::MIN, f32::MIN]; n];
    for i in 0..n {
        let r = root(&mut up, i as u32);
        up[i] = r;
        let (b, t) = (&mut boxes[r as usize], uvs[i]);
        *b = [b[0].min(t[0]), b[1].min(t[1]), b[2].max(t[0]), b[3].max(t[1])];
    }
    // (a whole number taken from a value of that size is exact in f32; what is too large for one stays)
    let whole = |lo: f32, hi: f32| {
        let m = 0.5 * (lo + hi);
        if m.abs() < 4_194_304.0 { nearest(m) as f32 } else { 0.0 }
    };
    for (t, &r) in uvs.iter_mut().zip(&up) {
        let b = boxes[r as usize];
        *t = [t[0] - whole(b[0], b[2]), t[1] - whole(b[1], b[3])];
    }
}

/// what of the vertices' pool a mesh holds: the first element of 32 bytes and how many (a compact mesh of an odd number of vertices has
/// 16 bytes to spare)
pub(crate) fn pool_range(info: &MeshInfo) -> (u32, u32) {
    if info.base_vertex >> CODE_SHIFT == 0 { (info.base_vertex, info.vertices) } else { ((info.base_vertex & AT_MASK) / 2, info.vertices.div_ceil(2)) }
}

impl Renderer {
    /// (GAME2 L3) a mesh whose vertices take 16 bytes each on the GPU (CompactVertices): drawn, lit, shadowed and removed as any other,
    /// beside meshes of 32 bytes, its detail levels made over its vertices (add_mesh_level with the data the vertices were made of) or
    /// meshes of their own in either form.  MeshInfo::base_vertex then has the form's number in its bits 28 to 30.  Invalid for indices
    /// not in threes, none or out of range.  With set_mesh_stress above 0 a mesh of 32 bytes a vertex, denser as add_mesh makes it
    pub fn add_compact_mesh(&mut self, v: &CompactVertices, indices: &[u32]) -> Result<MeshId> {
        if self.stress > 0 {
            let (mut p, mut n, mut t) = (Vec::with_capacity(v.len()), Vec::with_capacity(v.len()), Vec::with_capacity(v.len()));
            for i in 0..v.len() {
                let (a, b, c) = v.vertex(i);
                p.push(a);
                n.push(b);
                t.push(c);
            }
            return self.add_mesh(&MeshData { positions: &p, normals: &n, uvs: &t, indices });
        }
        if v.is_empty() || indices.is_empty() || indices.len() % 3 != 0 || indices.iter().any(|&i| i as usize >= v.len()) {
            return Err(GpuError::Invalid("add_compact_mesh: indices in threes and in range"));
        }
        let code = (v.pair as u32 / 2 + 1) << CODE_SHIFT;
        self.put_mesh(v.len() as u32, indices, (v.center, v.radius), v.len().div_ceil(2) as u32, |at| code | 2 * at, |r, at| {
            r.dev.queue().write_buffer(&r.pool(PoolOf::Vertices).buf, at as u64 * 32, &v.words)
        })
    }

    /// (GAME2 L3) whether a mesh's vertices take 16 bytes each (add_compact_mesh, and the levels over such a mesh's vertices)
    pub fn is_compact(&self, mesh: MeshId) -> bool {
        self.mesh_info(mesh).is_some_and(|i| i.base_vertex >> CODE_SHIFT != 0)
    }
}

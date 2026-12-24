// mesh -- a static triangle mesh: vertices in f32 (as render3d's meshes), a fixed BVH, the active edges,
// and the queries against it in its own frame; or a grid of heights (heights.rs) behind the same queries (Surface)
//
// Seams: every triangle is tested as the closed triangle it is, so a shape sweeping across a shared edge
// meets the edge of one triangle or the other, there is no gap.  The opposite trouble -- a shape sliding over
// a flat or concave edge between two triangles hits the edge itself with a normal that leans backwards
// (a "ghost" collision) -- is handled by the active edges: an edge is active when the surface bends
// outwards there by more than the threshold angle (or the edge is open or shared by more than two
// triangles).  A contact on an inactive edge (or on a vertex whose two edges of this triangle are inactive)
// gets the triangle's normal, and a cast ignores it unless the shape moves into that face.  As in Jolt's
// "active edges"; the side matters, an edge that is concave from the front is convex from the back.

use crate::bvh::{self, BvhNode, STACK};
use crate::convex::{Core, Placed};
use crate::gjk::{self, Cast, Sep};
use crate::heights::HeightGrid;
use crate::math::{Aabb, Vec3, inverse_dir, max, ray_box};
use crate::ray;
use alloc::vec;
use alloc::vec::Vec;

/// at most this many triangles in one mesh
pub const MAX_TRIANGLES: usize = 1 << 28;

/// cos 5 degrees: two triangles whose normals differ by less than this meet at a flat edge
pub const ACTIVE_EDGE_COS: f64 = 0.996_194_698_091_745_5;

/// sin 5 degrees: a contact normal that leans less than this out of the triangle's plane does not say on which side of it the
/// shape is (a flat edge itself bends by up to 5 degrees, [`ACTIVE_EDGE_COS`])
pub(crate) const SIDE_SIN: f64 = 0.087_155_742_747_658_2;

/// a barycentric weight up to this counts as 0: the point is on the edge or vertex
const BARY_EPS: f64 = 1e-9;

/// a cast counts as moving into a surface when normal . motion < -APPROACH * |motion|
pub(crate) const APPROACH: f64 = 1e-12;

/// why [`TriMesh::new`] refused the data
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshError {
    /// the index count is not a multiple of 3, or there are more than [`MAX_TRIANGLES`] triangles (a height field: its
    /// sides, its spacing or the number of its heights do not fit)
    IndexCount,
    /// an index is not below the vertex count
    IndexRange,
    /// a coordinate is NaN or infinite
    NotFinite,
}

/// how a [`TriMesh`] is built
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshOptions {
    /// an edge between two triangles whose normals have a cosine of at least this is flat (inactive); above
    /// 1 every edge is active (no handling of ghost collisions)
    pub active_edge_cos: f64,
    /// at most so many triangles in a leaf of the tree
    pub max_leaf: usize,
}

impl Default for MeshOptions {
    fn default() -> MeshOptions {
        MeshOptions { active_edge_cos: ACTIVE_EDGE_COS, max_leaf: 4 }
    }
}

/// A static triangle mesh with its tree.  Triangles have two sides.  Triangles without area (all three
/// corners on a line) are left out: they cannot be hit and their edges belong to their neighbours.
///
/// A ground on a regular grid of heights has a form of its own ([`TriMesh::from_heights`]): no tree and no stored
/// triangles, the cells under a query are taken directly, and its heights can be changed in place.
#[derive(Clone, Debug, PartialEq)]
pub struct TriMesh {
    form: Form,
    aabb: Aabb,
    input_triangles: u32,
}

/// what a mesh is inside: triangles in a tree, or a grid of heights (heights.rs)
#[derive(Clone, Debug, PartialEq)]
enum Form {
    Tree(Tree),
    Heights(HeightGrid),
}

#[derive(Clone, Debug, PartialEq)]
struct Tree {
    vertices: Vec<[f32; 3]>,
    /// the triangles in the order of the tree's leaves
    tris: Vec<[u32; 3]>,
    /// per stored triangle its index in the caller's index list (triangle i = indices[3 i .. 3 i + 3])
    ids: Vec<u32>,
    /// per stored triangle: bit e = edge e (v[e] -> v[e + 1]) is active seen from the front (the side of
    /// (b - a) x (c - a)), bit 3 + e = seen from the back
    flags: Vec<u8>,
    nodes: Vec<BvhNode>,
}

/// a hit on a mesh in its own frame
#[derive(Clone, Copy, Debug)]
pub(crate) struct LocalHit {
    pub t: f64,
    pub point: Vec3,
    pub normal: Vec3,
    pub tri: u32,
    pub depth: f64,
}

#[inline]
fn v3(p: &[f32; 3]) -> Vec3 {
    Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64)
}

/// the checked triangle list: the triangles with an area (their corners) and their index in the caller's list, and the
/// caller's count
#[allow(clippy::type_complexity)]
fn kept_triangles(positions: &[[f32; 3]], indices: &[u32]) -> Result<(Vec<[u32; 3]>, Vec<u32>, usize), MeshError> {
    if indices.len() % 3 != 0 || indices.len() / 3 > MAX_TRIANGLES {
        return Err(MeshError::IndexCount);
    }
    if positions.iter().any(|p| !(p[0].is_finite() && p[1].is_finite() && p[2].is_finite())) {
        return Err(MeshError::NotFinite);
    }
    if indices.iter().any(|&i| i as usize >= positions.len()) {
        return Err(MeshError::IndexRange);
    }
    let n_in = indices.len() / 3;
    let mut kept: Vec<[u32; 3]> = Vec::with_capacity(n_in);
    let mut kept_ids: Vec<u32> = Vec::with_capacity(n_in);
    for t in 0..n_in {
        let v = [indices[3 * t], indices[3 * t + 1], indices[3 * t + 2]];
        let (a, b, c) = (v3(&positions[v[0] as usize]), v3(&positions[v[1] as usize]), v3(&positions[v[2] as usize]));
        if (b - a).cross(c - a) == Vec3::ZERO {
            continue;
        }
        kept.push(v);
        kept_ids.push(t as u32);
    }
    Ok((kept, kept_ids, n_in))
}

/// (GAME2 wave 3a) the active-edge bits [`TriMesh::new`] would give each triangle of the caller's list, with the threshold
/// `active_edge_cos` ([`MeshOptions`]); 0 for a triangle without area.  Computed over a whole surface and cut into pieces,
/// they make the pieces meet shapes as the whole does ([`TriMesh::with_edge_flags`]).  The bits of a triangle do not
/// depend on the order of the triangles: an edge's flags come from the two triangles that share it (welded by position)
pub fn active_edge_flags(positions: &[[f32; 3]], indices: &[u32], active_edge_cos: f64) -> Result<Vec<u8>, MeshError> {
    let (kept, kept_ids, n_in) = kept_triangles(positions, indices)?;
    let flags = edge_flags(positions, &kept, active_edge_cos);
    let mut out = vec![0u8; n_in];
    for (k, &i) in kept_ids.iter().enumerate() {
        out[i as usize] = flags[k];
    }
    Ok(out)
}

/// the edge flags of the triangles `tris` (see TriMesh::flags)
fn edge_flags(vertices: &[[f32; 3]], tris: &[[u32; 3]], cos_flat: f64) -> Vec<u8> {
    let nv = vertices.len();
    // weld the vertices by position (-0 = +0): the canonical id is the first index of a position
    let key = |i: u32| {
        let p = vertices[i as usize];
        ((p[0] + 0.0).to_bits(), (p[1] + 0.0).to_bits(), (p[2] + 0.0).to_bits())
    };
    let mut by_pos: Vec<u32> = (0..nv as u32).collect();
    by_pos.sort_unstable_by(|&a, &b| key(a).cmp(&key(b)).then(a.cmp(&b)));
    let mut canon = vec![0u32; nv];
    let mut k = 0;
    while k < by_pos.len() {
        let first = by_pos[k];
        let kk = key(first);
        let mut j = k;
        while j < by_pos.len() && key(by_pos[j]) == kk {
            canon[by_pos[j] as usize] = first;
            j += 1;
        }
        k = j;
    }
    // the edges, each with its triangle and its place in it, sorted by the welded pair
    let mut edges: Vec<(u32, u32, u32, u8)> = Vec::with_capacity(tris.len() * 3);
    for (t, v) in tris.iter().enumerate() {
        for e in 0..3 {
            let (p, q) = (canon[v[e] as usize], canon[v[(e + 1) % 3] as usize]);
            edges.push((p.min(q), p.max(q), t as u32, e as u8));
        }
    }
    edges.sort_unstable();
    let mut flags = vec![0u8; tris.len()];
    let mut i = 0;
    while i < edges.len() {
        let mut j = i + 1;
        while j < edges.len() && edges[j].0 == edges[i].0 && edges[j].1 == edges[i].1 {
            j += 1;
        }
        if j - i == 2 {
            let (t1, e1) = (edges[i].2 as usize, edges[i].3 as usize);
            let (t2, e2) = (edges[i + 1].2 as usize, edges[i + 1].3 as usize);
            let f1 = edge_sides(vertices, tris, t1, e1, t2, e2, &canon, cos_flat);
            let f2 = edge_sides(vertices, tris, t2, e2, t1, e1, &canon, cos_flat);
            flags[t1] |= f1;
            flags[t2] |= f2;
        } else {
            // open or shared by more than two: active on both sides
            for &(_, _, t, e) in &edges[i..j] {
                flags[t as usize] |= (1 << e) | (8 << e);
            }
        }
        i = j;
    }
    flags
}

/// the flag bits of edge e1 of triangle t1 against its neighbour t2 (edge e2)
#[allow(clippy::too_many_arguments)]
fn edge_sides(vertices: &[[f32; 3]], tris: &[[u32; 3]], t1: usize, e1: usize, t2: usize, e2: usize, canon: &[u32], cos_flat: f64) -> u8 {
    let both = (1u8 << e1) | (8u8 << e1);
    if cos_flat > 1.0 {
        return both; // every edge active: no handling of ghost collisions
    }
    let (v1, v2) = (tris[t1], tris[t2]);
    // a consistent winding runs the shared edge the other way round in the neighbour
    if canon[v1[e1] as usize] != canon[v2[(e2 + 1) % 3] as usize] {
        return both;
    }
    let tri = |t: usize| {
        let v = tris[t];
        [v3(&vertices[v[0] as usize]), v3(&vertices[v[1] as usize]), v3(&vertices[v[2] as usize])]
    };
    edge_bits(&tri(t1), e1, &tri(t2), e2, cos_flat)
}

/// the flag bits of edge e1 of triangle t1 against the neighbour t2 that shares it (its edge e2, run the other way
/// round): the one rule for a mesh's stored flags and for a height field's, which are worked out when a contact asks
pub(crate) fn edge_bits(t1: &[Vec3; 3], e1: usize, t2: &[Vec3; 3], e2: usize, cos_flat: f64) -> u8 {
    let both = (1u8 << e1) | (8u8 << e1);
    if cos_flat > 1.0 {
        return both;
    }
    let ([a, b, c], [p, q, r]) = (*t1, *t2);
    let (Some(n1), Some(n2)) = ((b - a).cross(c - a).try_normalize(), (q - p).cross(r - p).try_normalize()) else {
        return both;
    };
    if n1.dot(n2) >= cos_flat {
        return 0; // flat: inactive on both sides
    }
    let h = n1.dot(t2[(e2 + 2) % 3] - t1[e1]);
    if h < 0.0 {
        1u8 << e1 // convex seen from the front
    } else {
        8u8 << e1 // concave from the front: convex from the back
    }
}

/// the distance between two boxes (0 when they touch or overlap)
pub(crate) fn box_gap(a: &Aabb, b: &Aabb) -> f64 {
    let dx = max(0.0, max(a.min.x - b.max.x, b.min.x - a.max.x));
    let dy = max(0.0, max(a.min.y - b.max.y, b.min.y - a.max.y));
    let dz = max(0.0, max(a.min.z - b.max.z, b.min.z - a.max.z));
    crate::math::sqrt(dx * dx + dy * dy + dz * dz)
}

impl TriMesh {
    /// a mesh from positions and a triangle list (three indices per triangle), with [`MeshOptions`]'
    /// defaults
    pub fn new(positions: &[[f32; 3]], indices: &[u32]) -> Result<TriMesh, MeshError> {
        TriMesh::with_options(positions, indices, &MeshOptions::default())
    }

    /// a mesh as [`TriMesh::new`] makes it, with the threshold of the active edges and the leaf size of `opt`
    pub fn with_options(positions: &[[f32; 3]], indices: &[u32], opt: &MeshOptions) -> Result<TriMesh, MeshError> {
        TriMesh::build(positions, indices, opt, None)
    }

    /// (GAME2 wave 3a) a mesh whose active edges the caller gives, one byte per triangle of the caller's list (the bits of
    /// [`TriMesh::edge_flags`]; a triangle left out for having no area ignores its byte); `opt.active_edge_cos` is not
    /// used.  A piece of a larger surface (a cell of a streamed world) built with the flags [`active_edge_flags`]
    /// computed over the whole surface meets a shape at its open border as the whole mesh would: the edge it shares with
    /// the next piece stays flat.  IndexCount also when `flags` does not have one byte per triangle
    pub fn with_edge_flags(positions: &[[f32; 3]], indices: &[u32], flags: &[u8], opt: &MeshOptions) -> Result<TriMesh, MeshError> {
        if flags.len() as u64 * 3 != indices.len() as u64 {
            return Err(MeshError::IndexCount);
        }
        TriMesh::build(positions, indices, opt, Some(flags))
    }

    /// (GAME2 round after wave 4) the tree's order of the triangles: per stored triangle its index in the caller's list.  With
    /// [`TriMesh::nodes`] what [`TriMesh::with_tree`] takes to make the mesh again without building its tree
    pub fn tree_order(&self) -> &[u32] {
        self.tree().map_or(&[], |t| &t.ids)
    }

    /// (GAME2 round after wave 4) the mesh a build made, from its tree instead of building one: the same positions, indices
    /// and flags (empty: its own active edges at `opt.active_edge_cos`, as [`TriMesh::with_options`]; else one byte per
    /// triangle as [`TriMesh::with_edge_flags`]), the tree's order ([`TriMesh::tree_order`]) and nodes ([`TriMesh::nodes`])
    /// of a mesh built from them.  Checked, not trusted (a file may hold them): the order names each triangle with an area
    /// once; the nodes are one tree from node 0 (an inner node's children after it, every node reached once, no deeper than
    /// the traversals' stack), its leaves hold every stored triangle once, every box is the box of what lies in it (equal as
    /// numbers: the sign of a zero is the caller's, as the build left it).  Then the mesh is the built one, bit for bit, in
    /// linear time.  IndexCount for counts that do not fit, IndexRange for an order or a tree that is not one, NotFinite.
    /// `opt.max_leaf` is not used
    pub fn with_tree(positions: &[[f32; 3]], indices: &[u32], flags: &[u8], opt: &MeshOptions, order: &[u32], nodes: &[BvhNode]) -> Result<TriMesh, MeshError> {
        let (kept, kept_ids, n_in) = kept_triangles(positions, indices)?;
        if !flags.is_empty() && flags.len() != n_in {
            return Err(MeshError::IndexCount);
        }
        if order.len() != kept.len() {
            return Err(MeshError::IndexCount);
        }
        // the order: each triangle with an area once
        let mut state = vec![0u8; n_in];
        for &i in &kept_ids {
            state[i as usize] = 1;
        }
        for &o in order {
            match state.get_mut(o as usize) {
                Some(s) if *s == 1 => *s = 2,
                _ => return Err(MeshError::IndexRange),
            }
        }
        let tris: Vec<[u32; 3]> = order.iter().map(|&o| [indices[3 * o as usize], indices[3 * o as usize + 1], indices[3 * o as usize + 2]]).collect();
        // the tree: from node 0, children after their parent, each node once, its leaves over the triangles once
        if tris.is_empty() != nodes.is_empty() {
            return Err(MeshError::IndexRange);
        }
        let n = nodes.len();
        let mut seen = vec![false; n];
        let mut covered = 0usize;
        let mut next_tri = vec![false; tris.len()];
        let mut work: Vec<(usize, usize)> = if n > 0 { vec![(0, 1)] } else { Vec::new() };
        while let Some((i, depth)) = work.pop() {
            if seen[i] || depth + 2 > STACK {
                return Err(MeshError::IndexRange);
            }
            seen[i] = true;
            let nd = &nodes[i];
            if nd.count == 0 {
                let f = nd.first as usize;
                if f <= i || f + 1 >= n {
                    return Err(MeshError::IndexRange);
                }
                work.push((f + 1, depth + 1));
                work.push((f, depth + 1));
            } else {
                let (f, c) = (nd.first as usize, nd.count as usize);
                if f.checked_add(c).is_none_or(|e| e > tris.len()) {
                    return Err(MeshError::IndexRange);
                }
                for t in &mut next_tri[f..f + c] {
                    if *t {
                        return Err(MeshError::IndexRange);
                    }
                    *t = true;
                }
                covered += c;
            }
        }
        if covered != tris.len() || seen.iter().any(|s| !s) {
            return Err(MeshError::IndexRange);
        }
        // every box the box of what lies in it, from the leaves up (children lie after their parent): as the build makes it,
        // each triangle's box from its corners in order, grown in the leaf's order
        let mut boxes: Vec<([f32; 3], [f32; 3])> = vec![([0.0; 3], [0.0; 3]); n];
        for i in (0..n).rev() {
            let nd = &nodes[i];
            let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
            let mut grow = |a: &[f32; 3], b: &[f32; 3]| {
                for k in 0..3 {
                    if a[k] < lo[k] {
                        lo[k] = a[k];
                    }
                    if b[k] > hi[k] {
                        hi[k] = b[k];
                    }
                }
            };
            if nd.count == 0 {
                let f = nd.first as usize;
                grow(&boxes[f].0, &boxes[f].1);
                grow(&boxes[f + 1].0, &boxes[f + 1].1);
            } else {
                for v in &tris[nd.first as usize..(nd.first + nd.count) as usize] {
                    let mut a = positions[v[0] as usize];
                    let mut b = a;
                    for &j in &v[1..] {
                        let p = positions[j as usize];
                        for k in 0..3 {
                            if p[k] < a[k] {
                                a[k] = p[k];
                            }
                            if p[k] > b[k] {
                                b[k] = p[k];
                            }
                        }
                    }
                    grow(&a, &b);
                }
            }
            if lo != nd.min || hi != nd.max {
                return Err(MeshError::IndexRange);
            }
            boxes[i] = (nd.min, nd.max);
        }
        let ids = order.to_vec();
        let flags = if flags.is_empty() { edge_flags(positions, &tris, opt.active_edge_cos) } else { ids.iter().map(|&i| flags[i as usize] & 0x3f).collect() };
        let aabb = match nodes.first() {
            Some(nd) => nd.aabb(),
            None => Aabb::EMPTY,
        };
        Ok(TriMesh { form: Form::Tree(Tree { vertices: positions.to_vec(), tris, ids, flags, nodes: nodes.to_vec() }), aabb, input_triangles: n_in as u32 })
    }

    /// the mesh with the caller's flags, or the flags of its own active edges
    fn build(positions: &[[f32; 3]], indices: &[u32], opt: &MeshOptions, given: Option<&[u8]>) -> Result<TriMesh, MeshError> {
        let (kept, kept_ids, n_in) = kept_triangles(positions, indices)?;
        let boxes: Vec<([f32; 3], [f32; 3])> = kept
            .iter()
            .map(|v| {
                let mut lo = positions[v[0] as usize];
                let mut hi = lo;
                for &i in &v[1..] {
                    let p = positions[i as usize];
                    for k in 0..3 {
                        if p[k] < lo[k] {
                            lo[k] = p[k];
                        }
                        if p[k] > hi[k] {
                            hi[k] = p[k];
                        }
                    }
                }
                (lo, hi)
            })
            .collect();
        let (nodes, order) = bvh::build(&boxes, opt.max_leaf.clamp(1, 16));
        let tris: Vec<[u32; 3]> = order.iter().map(|&k| kept[k as usize]).collect();
        let ids: Vec<u32> = order.iter().map(|&k| kept_ids[k as usize]).collect();
        let aabb = match nodes.first() {
            Some(n) => n.aabb(),
            None => Aabb::EMPTY,
        };
        let flags = match given {
            Some(f) => ids.iter().map(|&i| f[i as usize] & 0x3f).collect(),
            None => edge_flags(positions, &tris, opt.active_edge_cos),
        };
        Ok(TriMesh { form: Form::Tree(Tree { vertices: positions.to_vec(), tris, ids, flags, nodes }), aabb, input_triangles: n_in as u32 })
    }

    /// (GAME2 engine wave 1) A ground as a grid of heights: `nx` samples along x and `nz` along z (2 to [`MAX_GRID`] a
    /// side), `spacing` metres apart, the heights row by row (z outer, x inner) and finite; sample (i, j) lies at
    /// (i `spacing`, height, j `spacing`) of the mesh's frame (rounded to f32 as a mesh's corners are).
    ///
    /// Every cell is two triangles along the diagonal from (i, j) to (i + 1, j + 1), as render3d's terrain and
    /// geom's Heightfield draw it: triangle 2 c of cell c = j (nx - 1) + i is (i, j), (i + 1, j + 1), (i + 1, j),
    /// triangle 2 c + 1 is (i, j), (i, j + 1), (i + 1, j + 1).  Every query gives the bits the [`TriMesh`] of these
    /// triangles gives, its active edges included, with 4 bytes a sample instead of some 110: the cells under a query are
    /// taken directly, there is no tree.  [`TriMesh::set_heights`] changes it in place.
    pub fn from_heights(nx: usize, nz: usize, spacing: f64, heights: Vec<f32>) -> Result<TriMesh, MeshError> {
        TriMesh::from_heights_with(nx, nz, spacing, heights, &MeshOptions::default())
    }

    /// [`TriMesh::from_heights`] with the threshold of the active edges of `opt` (`max_leaf` is not used).  IndexCount
    /// for sides, a spacing or a number of heights that do not fit, NotFinite
    pub fn from_heights_with(nx: usize, nz: usize, spacing: f64, heights: Vec<f32>, opt: &MeshOptions) -> Result<TriMesh, MeshError> {
        let g = HeightGrid::new(nx, nz, spacing, heights, opt.active_edge_cos)?;
        Ok(TriMesh { aabb: g.aabb(), input_triangles: g.triangles() as u32, form: Form::Heights(g) })
    }

    /// the grid of a mesh made by [`TriMesh::from_heights`], None for one of triangles
    pub fn heights(&self) -> Option<&HeightGrid> {
        match &self.form {
            Form::Heights(g) => Some(g),
            Form::Tree(_) => None,
        }
    }

    /// New heights for the samples `at` .. `at` + `size` ([x, z], row by row) of a height field -> false, and nothing
    /// changed, when the mesh is not one, the rectangle does not lie in it or a height is not finite.  The work is the
    /// rectangle's (and that of the blocks of 16 cells it touches).  On a body: [`crate::World::set_heights`],
    /// [`crate::Simulation::set_heights`]
    pub fn set_heights(&mut self, at: [usize; 2], size: [usize; 2], heights: &[f32]) -> bool {
        let Form::Heights(g) = &mut self.form else {
            return false;
        };
        if !g.set(at, size, heights) {
            return false;
        }
        self.aabb = g.aabb();
        true
    }

    /// the number of triangles in the caller's list (with the ones left out for having no area)
    pub fn triangle_count(&self) -> usize {
        self.input_triangles as usize
    }

    /// the number of triangles in the tree (a height field: two a cell)
    pub fn stored_triangle_count(&self) -> usize {
        match &self.form {
            Form::Tree(t) => t.tris.len(),
            Form::Heights(g) => g.triangles(),
        }
    }

    /// the positions as given, in the mesh's frame (none for a height field: [`TriMesh::heights`], [`TriMesh::triangles`])
    pub fn vertices(&self) -> &[[f32; 3]] {
        self.tree().map_or(&[], |t| &t.vertices)
    }

    /// the box around the mesh in its own frame
    pub fn aabb(&self) -> Aabb {
        self.aabb
    }

    /// the tree's nodes (the root first; none for a height field)
    pub fn nodes(&self) -> &[BvhNode] {
        self.tree().map_or(&[], |t| &t.nodes)
    }

    /// the depth of the tree
    pub fn depth(&self) -> u32 {
        bvh::depth(self.nodes())
    }

    fn tree(&self) -> Option<&Tree> {
        match &self.form {
            Form::Tree(t) => Some(t),
            Form::Heights(_) => None,
        }
    }

    /// the stored triangles in tree order (a height field's cell by cell): their caller's index and corners (for
    /// brute-force references)
    pub fn triangles(&self) -> impl Iterator<Item = (u32, [Vec3; 3])> + '_ {
        (0..self.stored_triangle_count()).map(|t| match &self.form {
            Form::Tree(m) => (m.ids[t], m.tri(t)),
            Form::Heights(g) => (t as u32, g.tri(g.handle(t))),
        })
    }

    /// the active-edge bits of the triangle with the caller's index `id` (bit e: edge e from the front,
    /// bit 3 + e: from the back), None when it was left out
    pub fn edge_flags(&self, id: u32) -> Option<u8> {
        match &self.form {
            Form::Tree(m) => m.ids.iter().position(|&i| i == id).map(|t| m.flags[t]),
            Form::Heights(g) => ((id as usize) < g.triangles()).then(|| g.flags(g.handle(id as usize))),
        }
    }

    /// the bytes the mesh holds (vertices, triangles, ids, flags, nodes; a height field's heights and blocks)
    pub fn memory_bytes(&self) -> usize {
        core::mem::size_of::<TriMesh>()
            + match &self.form {
                Form::Tree(m) => {
                    m.vertices.capacity() * 12 + m.tris.capacity() * 12 + m.ids.capacity() * 4 + m.flags.capacity() + m.nodes.capacity() * core::mem::size_of::<BvhNode>()
                }
                Form::Heights(g) => g.memory_bytes(),
            }
    }

    // ------------------------------------------------------------ the queries, each by the mesh's form

    /// the first triangle the ray o + t d hits (t <= tmax; equal t: the lower caller's index)
    pub(crate) fn ray(&self, brute: bool, o: Vec3, d: Vec3, tmax: f64) -> Option<LocalHit> {
        match &self.form {
            Form::Tree(m) => m.ray(brute, o, d, tmax),
            Form::Heights(g) => g.ray(brute, o, d, tmax),
        }
    }

    /// every triangle the ray hits (t <= tmax), in no particular order
    pub(crate) fn ray_all(&self, brute: bool, o: Vec3, d: Vec3, tmax: f64, out: &mut Vec<LocalHit>) {
        match &self.form {
            Form::Tree(m) => m.ray_all(brute, o, d, tmax, out),
            Form::Heights(g) => g.ray_all(brute, o, d, tmax, out),
        }
    }

    /// the first triangle convex `a` (in the mesh's frame) meets when it moves by r
    pub(crate) fn cast(&self, brute: bool, a: &Placed, r: Vec3) -> Option<LocalHit> {
        match &self.form {
            Form::Tree(m) => m.cast(brute, a, r),
            Form::Heights(g) => g.cast(brute, a, r),
        }
    }

    /// every triangle within `margin` of convex `a` (in the mesh's frame)
    pub(crate) fn contacts(&self, brute: bool, a: &Placed, margin: f64, out: &mut Vec<LocalHit>) {
        match &self.form {
            Form::Tree(m) => m.contacts(brute, a, margin, out),
            Form::Heights(g) => g.contacts(brute, a, margin, out),
        }
    }

    /// every triangle within `margin` of convex `a` with what a contact manifold needs ([`Surface::near_triangles`])
    pub(crate) fn near_triangles(&self, a: &Placed, margin: f64, f: impl FnMut(u32, [Vec3; 3], Vec3, Sep)) {
        match &self.form {
            Form::Tree(m) => m.near_triangles(a, margin, f),
            Form::Heights(g) => g.near_triangles(a, margin, f),
        }
    }

    /// does convex `a` touch or overlap a triangle
    pub(crate) fn intersects(&self, brute: bool, a: &Placed) -> bool {
        match &self.form {
            Form::Tree(m) => m.intersects(brute, a),
            Form::Heights(g) => g.intersects(brute, a),
        }
    }

    /// the triangle nearest to convex `a` within `max_dist` (equal distance: the lower caller's index)
    pub(crate) fn separation(&self, brute: bool, a: &Placed, max_dist: f64) -> Option<(Sep, u32)> {
        match &self.form {
            Form::Tree(m) => m.separation(brute, a, max_dist),
            Form::Heights(g) => g.separation(brute, a, max_dist),
        }
    }

    /// the point of the mesh nearest to p within max_dist: (point, distance, caller's triangle index)
    pub(crate) fn closest_point(&self, brute: bool, p: Vec3, max_dist: f64) -> Option<(Vec3, f64, u32)> {
        match &self.form {
            Form::Tree(m) => m.closest_point(brute, p, max_dist),
            Form::Heights(g) => g.closest_point(brute, p, max_dist),
        }
    }
}

/// The queries against triangles in the mesh's frame, over what a form gives: a triangle by its handle (a number below
/// 2^31), its caller's index, its active edges, and the walks that visit every triangle a query can meet.  Results never
/// depend on the order of a walk, so two forms of the same triangles give the same bits.
pub(crate) trait Surface {
    /// the corners of the triangle with this handle
    fn tri(&self, t: usize) -> [Vec3; 3];

    /// the triangle's index in the caller's list
    fn id(&self, t: usize) -> u32;

    /// is edge e of the triangle active seen from its front (from its back)
    fn active(&self, t: usize, e: usize, front: bool) -> bool;

    /// visit the triangles whose box, grown by `ext`, the ray o + t d enters before `tmax`, nearest first as far as it
    /// goes; `leaf(first, count, tmax)` returns the new tmax.  A box entered exactly at tmax is still visited (ties
    /// between hits are broken by the triangle's index).
    fn walk_ray(&self, brute: bool, o: Vec3, d: Vec3, ext: Vec3, tmax: f64, leaf: impl FnMut(usize, usize, f64) -> f64);

    /// visit the triangles whose box touches `bx`
    fn walk_box(&self, brute: bool, bx: &Aabb, leaf: impl FnMut(usize, usize));

    /// visit the triangles nearer than `best` to `bx` (box distance); `leaf` returns the new best distance
    fn walk_near(&self, brute: bool, bx: &Aabb, best: f64, leaf: impl FnMut(usize, usize, f64) -> f64);

    /// the normal of a contact at `p` on triangle t, `n` from the triangle towards the shape, whose centre is at `center`: the
    /// triangle's own normal unless the contact is on an active edge or vertex.  The own normal looks to the side of the
    /// triangle the shape is on: `n` says which, unless it runs along the triangle.  So it does at the edge of the next
    /// triangle of a flat ground, where a box resting a hair deep in the ground arrives with its front: there the sign of
    /// `n` is noise, and the triangle pushed the box down through the ground every other time.  Then the centre says it;
    /// at a corner of the surface (active from the other side) a shape beside the triangle keeps `n`: the lower edge of a
    /// box in a wall is no ledge for what falls along the wall
    fn fix_normal(&self, t: usize, tri: &[Vec3; 3], p: Vec3, n: Vec3, center: Vec3) -> Vec3 {
        let Some(face) = (tri[1] - tri[0]).cross(tri[2] - tri[0]).try_normalize() else {
            return n;
        };
        let lean = face.dot(n);
        let along = lean.abs() < SIDE_SIN;
        let front = if along { face.dot(center - tri[0]) >= 0.0 } else { lean >= 0.0 };
        let bc = gjk::tri_bary(tri[0], tri[1], tri[2], p);
        let zero = [bc[0] <= BARY_EPS, bc[1] <= BARY_EPS, bc[2] <= BARY_EPS];
        let active = |front: bool| match zero.iter().filter(|z| **z).count() {
            0 => false,
            1 => self.active(t, (zero.iter().position(|z| *z).unwrap_or(0) + 1) % 3, front),
            2 => {
                let j = zero.iter().position(|z| !*z).unwrap_or(0);
                self.active(t, j, front) || self.active(t, (j + 2) % 3, front)
            }
            _ => true,
        };
        if active(front) || (along && (center - p).dot(n) > 0.0 && active(!front)) {
            n
        } else if front {
            face
        } else {
            -face
        }
    }

    // ------------------------------------------------------------ queries in the mesh's frame

    /// the first triangle the ray o + t d hits (t <= tmax; equal t: the lower caller's index)
    fn ray(&self, brute: bool, o: Vec3, d: Vec3, tmax: f64) -> Option<LocalHit> {
        let mut best: Option<LocalHit> = None;
        self.walk_ray(brute, o, d, Vec3::ZERO, tmax, |first, count, tmax| {
            let mut tm = tmax;
            for t in first..first + count {
                let [a, b, c] = self.tri(t);
                if let Some((th, _)) = ray::triangle(o, d, a, b, c, tm) {
                    let id = self.id(t);
                    if best.is_none_or(|h| th < h.t || (th == h.t && id < h.tri)) {
                        best = Some(LocalHit { t: th, point: o + d * th, normal: ray::tri_normal_against(a, b, c, d), tri: id, depth: 0.0 });
                        tm = th;
                    }
                }
            }
            tm
        });
        best
    }

    /// every triangle the ray hits (t <= tmax), in no particular order
    fn ray_all(&self, brute: bool, o: Vec3, d: Vec3, tmax: f64, out: &mut Vec<LocalHit>) {
        self.walk_ray(brute, o, d, Vec3::ZERO, tmax, |first, count, tmax| {
            for t in first..first + count {
                let [a, b, c] = self.tri(t);
                if let Some((th, _)) = ray::triangle(o, d, a, b, c, tmax) {
                    out.push(LocalHit { t: th, point: o + d * th, normal: ray::tri_normal_against(a, b, c, d), tri: self.id(t), depth: 0.0 });
                }
            }
            tmax
        });
    }

    /// the cast of convex `a` (in the mesh's frame) by r against one stored triangle -> (lambda, normal,
    /// point on the triangle, depth) when it moves into it
    fn cast_triangle(&self, a: &Placed, r: Vec3, t: usize) -> Option<(f64, Vec3, Vec3, f64)> {
        let tri = self.tri(t);
        let b = Placed::new(Core::Triangle(tri), 0.0, None, Vec3::ZERO);
        let rl = r.length();
        match gjk::cast(a, &b, r) {
            Cast::Miss => None,
            Cast::Start => {
                let s = gjk::separation(a, &b, a.center() - b.center());
                let n = self.fix_normal(t, &tri, s.pb, s.normal, a.center());
                if n.dot(r) < -APPROACH * rl { Some((0.0, n, s.pb, max(0.0, -s.dist))) } else { None }
            }
            Cast::Hit { lambda, normal, pb } => {
                let n = self.fix_normal(t, &tri, pb, normal, a.center() + r * lambda);
                if n.dot(r) < -APPROACH * rl { Some((lambda, n, pb, 0.0)) } else { None }
            }
        }
    }

    /// the first triangle convex `a` (in the mesh's frame) meets when it moves by r
    fn cast(&self, brute: bool, a: &Placed, r: Vec3) -> Option<LocalHit> {
        let bx = a.aabb();
        let c = bx.center();
        let pad = gjk::CAST_SKIN + 1e-9 + 1e-12 * max(c.abs().max_elem(), bx.half_extents().max_elem());
        let ext = bx.half_extents() + Vec3::splat(pad);
        let mut best: Option<LocalHit> = None;
        self.walk_ray(brute, c, r, ext, 1.0, |first, count, tmax| {
            let mut tm = tmax;
            for t in first..first + count {
                if let Some((lambda, n, p, depth)) = self.cast_triangle(a, r, t) {
                    let id = self.id(t);
                    if best.is_none_or(|h| lambda < h.t || (lambda == h.t && id < h.tri)) {
                        best = Some(LocalHit { t: lambda, point: p, normal: n, tri: id, depth });
                        tm = lambda;
                    }
                }
            }
            tm
        });
        best
    }

    /// the contact of convex `a` with one stored triangle if their gap is at most `margin`: (normal from the
    /// triangle, gap along it (negative: depth), point on the triangle)
    fn contact_triangle(&self, a: &Placed, t: usize, margin: f64) -> Option<(Vec3, f64, Vec3)> {
        let tri = self.tri(t);
        let b = Placed::new(Core::Triangle(tri), 0.0, None, Vec3::ZERO);
        let s = gjk::separation(a, &b, a.center() - b.center());
        if s.dist > margin {
            return None;
        }
        // on an inactive edge the triangle's normal, with the true distance (the depth over the plane would
        // count the bend of a slightly convex flat edge as penetration)
        let n = self.fix_normal(t, &tri, s.pb, s.normal, a.center());
        Some((n, s.dist, s.pb))
    }

    /// every triangle within `margin` of convex `a` (in the mesh's frame)
    fn contacts(&self, brute: bool, a: &Placed, margin: f64, out: &mut Vec<LocalHit>) {
        let bx = a.aabb().expanded(max(margin, 0.0));
        self.walk_box(brute, &bx, |first, count| {
            for t in first..first + count {
                if let Some((n, gap, p)) = self.contact_triangle(a, t, margin) {
                    out.push(LocalHit { t: gap, point: p, normal: n, tri: self.id(t), depth: max(0.0, -gap) });
                }
            }
        });
    }

    /// every triangle within `margin` of convex `a` (in the mesh's frame) with what a contact manifold needs:
    /// `f(caller's index, corners, normal from the triangle towards a (the triangle's own on an inactive edge
    /// or vertex), the separation from GJK / EPA)`, in the order of the tree (the caller sorts)
    fn near_triangles(&self, a: &Placed, margin: f64, mut f: impl FnMut(u32, [Vec3; 3], Vec3, Sep)) {
        let bx = a.aabb().expanded(max(margin, 0.0));
        self.walk_box(false, &bx, |first, count| {
            for t in first..first + count {
                let tri = self.tri(t);
                let b = Placed::new(Core::Triangle(tri), 0.0, None, Vec3::ZERO);
                let s = gjk::separation(a, &b, a.center() - b.center());
                if s.dist <= margin {
                    let n = self.fix_normal(t, &tri, s.pb, s.normal, a.center());
                    f(self.id(t), tri, n, s);
                }
            }
        });
    }

    /// does convex `a` touch or overlap a triangle
    fn intersects(&self, brute: bool, a: &Placed) -> bool {
        let bx = a.aabb();
        let mut hit = false;
        self.walk_box(brute, &bx, |first, count| {
            if hit {
                return;
            }
            for t in first..first + count {
                let b = Placed::new(Core::Triangle(self.tri(t)), 0.0, None, Vec3::ZERO);
                let g = gjk::distance(a, &b);
                if g.overlap || g.dist <= a.margin {
                    hit = true;
                    return;
                }
            }
        });
        hit
    }

    /// the triangle nearest to convex `a` within `max_dist` (equal distance: the lower caller's index)
    fn separation(&self, brute: bool, a: &Placed, max_dist: f64) -> Option<(Sep, u32)> {
        let bx = a.aabb();
        // (GJK's distance and the boxes' round differently: without a hair of slack a triangle just as near was left out, and
        // of two equally near ones the tree and a field of heights named different ones)
        let hair = 1e-12 * max(1.0, max(bx.min.abs().max_elem(), bx.max.abs().max_elem()));
        let mut best: Option<(Sep, u32)> = None;
        self.walk_near(brute, &bx, max_dist, |first, count, best_d| {
            let mut bd = best_d;
            for t in first..first + count {
                let tri = self.tri(t);
                let b = Placed::new(Core::Triangle(tri), 0.0, None, Vec3::ZERO);
                let s = gjk::separation(a, &b, a.center() - b.center());
                let id = self.id(t);
                if s.dist <= bd && best.as_ref().is_none_or(|(o, oi)| s.dist < o.dist || (s.dist == o.dist && id < *oi)) {
                    best = Some((s, id));
                    bd = max(s.dist, 0.0) + hair;
                }
            }
            bd
        });
        best
    }

    /// the point of the mesh nearest to p within max_dist: (point, distance, caller's triangle index)
    fn closest_point(&self, brute: bool, p: Vec3, max_dist: f64) -> Option<(Vec3, f64, u32)> {
        let bx = Aabb::new(p, p);
        let mut best: Option<(Vec3, f64, u32)> = None;
        self.walk_near(brute, &bx, max_dist, |first, count, best_d| {
            let mut bd = best_d;
            for t in first..first + count {
                let [a, b, c] = self.tri(t);
                let w = gjk::tri_bary(a, b, c, p);
                let q = a * w[0] + b * w[1] + c * w[2];
                let d = (q - p).length();
                let id = self.id(t);
                if d <= bd && best.is_none_or(|(_, od, oi)| d < od || (d == od && id < oi)) {
                    best = Some((q, d, id));
                    bd = d;
                }
            }
            bd
        });
        best
    }
}

impl Surface for Tree {
    #[inline]
    fn tri(&self, t: usize) -> [Vec3; 3] {
        let v = self.tris[t];
        [v3(&self.vertices[v[0] as usize]), v3(&self.vertices[v[1] as usize]), v3(&self.vertices[v[2] as usize])]
    }

    #[inline]
    fn id(&self, t: usize) -> u32 {
        self.ids[t]
    }

    #[inline]
    fn active(&self, t: usize, e: usize, front: bool) -> bool {
        self.flags[t] & (if front { 1u8 } else { 8u8 }) << e != 0
    }

    fn walk_ray(&self, brute: bool, o: Vec3, d: Vec3, ext: Vec3, mut tmax: f64, mut leaf: impl FnMut(usize, usize, f64) -> f64) {
        if self.nodes.is_empty() {
            return;
        }
        if brute {
            leaf(0, self.tris.len(), tmax);
            return;
        }
        let inv = inverse_dir(d);
        let enter = |n: &BvhNode, tmax: f64| ray_box(o, inv, Vec3::from(n.min) - ext, Vec3::from(n.max) + ext, tmax);
        let Some(t0) = enter(&self.nodes[0], tmax) else {
            return;
        };
        let mut stack = [(0u32, 0.0f64); STACK];
        stack[0] = (0, t0);
        let mut sp = 1;
        while sp > 0 {
            sp -= 1;
            let (ni, te) = stack[sp];
            if te > tmax {
                continue;
            }
            let n = &self.nodes[ni as usize];
            if n.count > 0 {
                tmax = leaf(n.first as usize, n.count as usize, tmax);
                continue;
            }
            let (l, r) = (n.first, n.first + 1);
            let tl = enter(&self.nodes[l as usize], tmax);
            let tr = enter(&self.nodes[r as usize], tmax);
            match (tl, tr) {
                (Some(a), Some(b)) => {
                    // the nearer one on top
                    let ((fi, ft), (ni2, nt)) = if b < a { ((l, a), (r, b)) } else { ((r, b), (l, a)) };
                    stack[sp] = (fi, ft);
                    stack[sp + 1] = (ni2, nt);
                    sp += 2;
                }
                (Some(a), None) => {
                    stack[sp] = (l, a);
                    sp += 1;
                }
                (None, Some(b)) => {
                    stack[sp] = (r, b);
                    sp += 1;
                }
                (None, None) => {}
            }
        }
    }

    fn walk_box(&self, brute: bool, bx: &Aabb, mut leaf: impl FnMut(usize, usize)) {
        if self.nodes.is_empty() {
            return;
        }
        if brute {
            leaf(0, self.tris.len());
            return;
        }
        let mut stack = [0u32; STACK];
        let mut sp = 1;
        while sp > 0 {
            sp -= 1;
            let n = &self.nodes[stack[sp] as usize];
            if !n.aabb().intersects(bx) {
                continue;
            }
            if n.count > 0 {
                leaf(n.first as usize, n.count as usize);
            } else {
                stack[sp] = n.first + 1;
                stack[sp + 1] = n.first;
                sp += 2;
            }
        }
    }

    fn walk_near(&self, brute: bool, bx: &Aabb, mut best: f64, mut leaf: impl FnMut(usize, usize, f64) -> f64) {
        if self.nodes.is_empty() {
            return;
        }
        if brute {
            leaf(0, self.tris.len(), best);
            return;
        }
        let mut stack = [(0u32, 0.0f64); STACK];
        stack[0] = (0, box_gap(&self.nodes[0].aabb(), bx));
        let mut sp = 1;
        while sp > 0 {
            sp -= 1;
            let (ni, gap) = stack[sp];
            if gap > best {
                continue;
            }
            let n = &self.nodes[ni as usize];
            if n.count > 0 {
                best = leaf(n.first as usize, n.count as usize, best);
                continue;
            }
            let (l, r) = (n.first, n.first + 1);
            let gl = box_gap(&self.nodes[l as usize].aabb(), bx);
            let gr = box_gap(&self.nodes[r as usize].aabb(), bx);
            if gr < gl {
                stack[sp] = (l, gl);
                stack[sp + 1] = (r, gr);
            } else {
                stack[sp] = (r, gr);
                stack[sp + 1] = (l, gl);
            }
            sp += 2;
        }
    }
}

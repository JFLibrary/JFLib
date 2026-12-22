// simplify -- (GAME2 wave 4b) fewer triangles for levels of detail: half-edge collapses on the points of a mesh (its
// topology), chosen by the quadric error of Garland and Heckbert (1997), in passes as meshoptimizer's simplifier makes
// them.  A collapse moves a point onto a neighbour; every vertex of the point takes the matching vertex of the
// neighbour, so positions, normals and UV of what stays are the original's (no new values, nothing interpolated).
//
//   Point kinds      by the edges at a point: an edge of one triangle is a border, an edge whose two triangles use other
//                    vertices of its points (a UV seam, a hard edge) a seam, more than two triangles or both in one
//                    direction complex.  A point with no such edge and one vertex is free and may go to any neighbour; a
//                    point on two border edges slides along the border, one on two seam edges with two vertices along the
//                    seam (each of its vertices onto the one on its side); every other point (a corner of seams, a border
//                    meeting a seam, a fan, a cone's tip with a normal per face) stays where it is.  Options lock borders
//                    (meshes that meet another along their border: a material's part next to another's) or seams.
//   Error            each point's quadric: the planes of its triangles weighted by area, borders and seams with a plane
//                    across the edge (so a border or a seam keeps its line); the error of a collapse is the root of the
//                    summed quadric at the target over the summed area, metres; a pass collapses the cheapest first and
//                    stops at the target count or the largest error allowed.
//   Validity         the link condition on points (no edge of the result where none should be: the surface stays a
//                    surface, a closed one closed), no triangle turned by more than about 75 degrees or to nothing.
//   Pieces           connected pieces smaller than a size (the diagonal of their box) may go first, whole: at a distance
//                    a screw is nothing, and no collapse makes a box smaller.
//   Distance         (GAME2 before wave 5, S32) the error above is a mean over the planes around a point, and what a collapse
//                    costs in the plane of a small triangle vanishes in the sum: the twigs of a tree went back along
//                    themselves, up to 20 cm at an estimate of 1 cm (the planes of a pointed twig's sides hold a shorter one
//                    too).  With max_distance every point a collapse took is kept on the triangle nearest to
//                    it and followed through every later collapse: one that would leave a point farther than that from the
//                    triangles that take its place is not made, the next best neighbour is tried instead.
//
// Deterministic: + - * / and the correctly rounded square root in f64, every sort with a unique key, no hashing; the
// same mesh and options give the same bits on every target.  deviation() measures what a simplification changed
// (the largest distance of samples of one surface from the other, through bvh.rs), for tests and for choosing the
// distance at which a level may show.

use alloc::vec;
use alloc::vec::Vec;

use crate::bvh::{Bvh, closest_on_triangle};
use crate::math::{Vec3, sqrt};
use crate::mesh::{Groups, dedupe};
use crate::{Error, Mesh};

/// How a mesh is simplified: [`Options::new`] with the target, then the fields.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Options {
    /// stop when the mesh has this many triangles or fewer
    pub target: usize,
    /// never make a collapse whose error is above this (metres); `f64::INFINITY`: the target alone decides
    pub max_error: f64,
    /// drop connected pieces whose box has a smaller diagonal than this (metres) before anything else; 0 keeps every piece
    pub drop_below: f64,
    /// points on a border never move (true for meshes that meet another along their border); false: they slide along it
    pub lock_border: bool,
    /// points on a seam (UV, hard edge) never move; false: they slide along it
    pub lock_seams: bool,
    /// (GAME2 before wave 5, S32) no point of the surface that a collapse takes away ends up farther than this (metres) from
    /// the surface that stays: what the level may lose, where max_error is only a mean over the triangles around a point.
    /// `f64::INFINITY` (the default): not looked at, the same bits as before.  (Pieces dropped whole are not counted: pieces()
    /// tells them)
    pub max_distance: f64,
    /// (GAME2, the terrain wave) the same for the points of a border (an edge of one triangle): two pieces of ground that meet there, each
    /// simplified on its own, open no wider than this.  `f64::INFINITY` (the default): max_distance holds for them too
    pub border_distance: f64,
}

impl Options {
    /// down to `target` triangles, any error, every piece kept, borders and seams sliding along themselves
    pub const fn new(target: usize) -> Options {
        Options { target, max_error: f64::INFINITY, drop_below: 0.0, lock_border: false, lock_seams: false, max_distance: f64::INFINITY, border_distance: f64::INFINITY }
    }
}

/// What [`simplify`] made.
#[derive(Clone, Debug, PartialEq)]
pub struct Simplified {
    /// the mesh: the vertices that stay, renumbered in the order the triangles first use them; points as they were
    pub mesh: Mesh,
    /// the largest error of a collapse made (metres; 0 when none was made)
    pub error: f64,
    /// pieces dropped for their size, and their triangles
    pub dropped: usize,
    pub dropped_triangles: usize,
    /// collapses made, passes over the mesh
    pub collapses: usize,
    pub passes: usize,
}

/// a symmetric 4 x 4 quadric (a00 a01 a02 a03 a11 a12 a13 a22 a23 a33) and the area it stands for
#[derive(Clone, Copy, Debug, Default)]
struct Quadric {
    a: [f64; 10],
    w: f64,
}

impl Quadric {
    /// `weight` times the squared distance from the plane n.p + d = 0 (n a unit vector); `area` counts toward the error's
    /// mean
    fn plane(n: Vec3, d: f64, weight: f64, area: f64) -> Quadric {
        let (x, y, z) = (n.x, n.y, n.z);
        Quadric {
            a: [x * x * weight, x * y * weight, x * z * weight, x * d * weight, y * y * weight, y * z * weight, y * d * weight, z * z * weight, z * d * weight,
                d * d * weight],
            w: area,
        }
    }

    fn add(&mut self, o: &Quadric) {
        for k in 0..10 {
            self.a[k] += o.a[k];
        }
        self.w += o.w;
    }

    /// the weighted squared distance of p
    fn eval(&self, p: Vec3) -> f64 {
        let a = &self.a;
        let (x, y, z) = (p.x, p.y, p.z);
        let r = a[0] * x * x + a[4] * y * y + a[7] * z * z + 2.0 * (a[1] * x * y + a[2] * x * z + a[5] * y * z) + 2.0 * (a[3] * x + a[6] * y + a[8] * z) + a[9];
        if r > 0.0 { r } else { 0.0 }
    }
}

/// the weight of a border's plane across its edge, per square metre of the edge's length
const BORDER_WEIGHT: f64 = 10.0;
/// the same for a seam's plane (each side adds one)
const SEAM_WEIGHT: f64 = 1.0;
/// a collapse may turn a triangle's normal by at most acos of this (about 75 degrees)
const FLIP_COS: f64 = 0.25;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Free,
    Border,
    Seam,
    Locked,
}

/// an undirected edge of points as one triangle uses it: (low point, high point, triangle, corner of its start)
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Use {
    lo: u32,
    hi: u32,
    tri: u32,
    corner: u8,
}

/// the kinds of an undirected edge
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum EdgeKind {
    Inner,
    Border,
    Seam,
    Complex,
}

/// `m` with fewer triangles (see the module header).  Err for a mesh whose arrays do not fit together.
pub fn simplify(m: &Mesh, o: &Options) -> Result<Simplified, Error> {
    simplify_fixed(m, o, &[])
}

/// [`simplify`] with points that never move: `fixed` per point of the mesh, one more or less than it has counts as false (a piece of
/// ground cut at the border of its block, whose neighbour is simplified on its own: both keep the points of the cut).  An empty
/// `fixed` gives the same bits as [`simplify`]
pub fn simplify_fixed(m: &Mesh, o: &Options, fixed: &[bool]) -> Result<Simplified, Error> {
    m.validate()?;
    let nt = m.triangle_count();
    let np = m.point_count();
    // positions relative to the centre of the box: quadrics in small numbers
    let centre = m.bounds().map_or(Vec3::ZERO, |b| b.center());
    let point_of: Vec<u32> = m.points.clone();
    let mut ppos = vec![Vec3::ZERO; np];
    let mut seen = vec![false; np];
    for (v, &p) in point_of.iter().enumerate() {
        if !seen[p as usize] {
            seen[p as usize] = true;
            ppos[p as usize] = m.positions[v] - centre;
        }
    }
    let mut tri: Vec<[u32; 3]> = (0..nt).map(|t| m.triangle(t)).collect();
    let pt = |tri: &[[u32; 3]], t: usize| -> [u32; 3] { [point_of[tri[t][0] as usize], point_of[tri[t][1] as usize], point_of[tri[t][2] as usize]] };
    // triangles on fewer than three points have no area and no edge: gone first
    let mut live: Vec<bool> = (0..nt).map(|t| {
        let p = pt(&tri, t);
        p[0] != p[1] && p[1] != p[2] && p[0] != p[2]
    }).collect();
    let mut count = live.iter().filter(|&&l| l).count();
    // ---- small pieces dropped whole
    let (mut dropped, mut dropped_triangles) = (0usize, 0usize);
    if o.drop_below > 0.0 && count > 0 {
        let mut g = Groups::new(np);
        for t in 0..nt {
            if live[t] {
                let p = pt(&tri, t);
                g.unite(p[0], p[1]);
                g.unite(p[0], p[2]);
            }
        }
        let root: Vec<u32> = (0..np as u32).map(|p| g.find(p)).collect();
        let mut lo = vec![Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY); np];
        let mut hi = vec![Vec3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY); np];
        let mut tris_of = vec![0usize; np];
        for t in 0..nt {
            if live[t] {
                let r = root[pt(&tri, t)[0] as usize] as usize;
                tris_of[r] += 1;
                for &v in &tri[t] {
                    let p = m.positions[v as usize];
                    lo[r] = lo[r].min(p);
                    hi[r] = hi[r].max(p);
                }
            }
        }
        let small: Vec<bool> = (0..np).map(|r| tris_of[r] > 0 && (hi[r] - lo[r]).length() < o.drop_below).collect();
        dropped = small.iter().filter(|&&s| s).count();
        for t in 0..nt {
            if live[t] && small[root[pt(&tri, t)[0] as usize] as usize] {
                live[t] = false;
                dropped_triangles += 1;
                count -= 1;
            }
        }
    }
    // ---- the quadrics of the original surface: planes of the triangles, planes across borders and seams
    let mut q = vec![Quadric::default(); np];
    let corner = |tri: &[[u32; 3]], t: usize, k: usize| ppos[point_of[tri[t][k] as usize] as usize];
    for t in 0..nt {
        if !live[t] {
            continue;
        }
        let (a, b, c) = (corner(&tri, t, 0), corner(&tri, t, 1), corner(&tri, t, 2));
        let n = (b - a).cross(c - a);
        let len = n.length();
        if len > 0.0 {
            let u = n / len;
            let area = 0.5 * len;
            let qt = Quadric::plane(u, -u.dot(a), area, area);
            for p in pt(&tri, t) {
                q[p as usize].add(&qt);
            }
        }
    }
    {
        let (uses, kinds) = edges(&tri, &live, &point_of);
        let mut i = 0;
        let mut e = 0;
        while i < uses.len() {
            let mut j = i;
            while j < uses.len() && uses[j].lo == uses[i].lo && uses[j].hi == uses[i].hi {
                j += 1;
            }
            let k = kinds[e];
            e += 1;
            if k == EdgeKind::Border || k == EdgeKind::Seam {
                let weight = if k == EdgeKind::Border { BORDER_WEIGHT } else { SEAM_WEIGHT };
                for u in &uses[i..j] {
                    let t = u.tri as usize;
                    let (a, b, c) = (corner(&tri, t, 0), corner(&tri, t, 1), corner(&tri, t, 2));
                    let n = (b - a).cross(c - a);
                    let (p0, p1) = (corner(&tri, t, u.corner as usize), corner(&tri, t, (u.corner as usize + 1) % 3));
                    let edge = p1 - p0;
                    let across = edge.cross(n);
                    let len = across.length();
                    if len > 0.0 {
                        let nn = across / len;
                        let qe = Quadric::plane(nn, -nn.dot(p0), weight * edge.length_sq(), 0.0);
                        q[ppos_index(&point_of, tri[t][u.corner as usize])].add(&qe);
                        q[ppos_index(&point_of, tri[t][(u.corner as usize + 1) % 3])].add(&qe);
                    }
                }
            }
            i = j;
        }
    }
    // ---- passes of collapses
    // ((S32) with a largest distance: per triangle the points collapses took away that lie nearest to it)
    let keep_near = o.max_distance < f64::INFINITY || o.border_distance < f64::INFINITY;
    let far = o.max_distance * o.max_distance;
    let near = far.min(o.border_distance * o.border_distance);
    // (the points taken away that lay on a border)
    let mut am_rand = vec![false; np];
    let mut carried: Vec<Vec<u32>> = if keep_near { vec![Vec::new(); nt] } else { Vec::new() };
    let mut homes: Vec<(u32, u32)> = Vec::new();
    let mut removed = vec![false; np];
    let (mut error, mut collapses, mut passes) = (0.0f64, 0usize, 0usize);
    while count > o.target {
        passes += 1;
        // the triangles at each point (CSR over the live triangles)
        let mut first = vec![0u32; np + 1];
        for t in 0..nt {
            if live[t] {
                for p in pt(&tri, t) {
                    first[p as usize + 1] += 1;
                }
            }
        }
        for p in 0..np {
            first[p + 1] += first[p];
        }
        let mut at = first.clone();
        let mut ring = vec![0u32; first[np] as usize];
        for t in 0..nt {
            if live[t] {
                for p in pt(&tri, t) {
                    ring[at[p as usize] as usize] = t as u32;
                    at[p as usize] += 1;
                }
            }
        }
        let tris_at = |p: u32| &ring[first[p as usize] as usize..first[p as usize + 1] as usize];
        // the edges and the kinds of the points
        let (uses, ekinds) = edges(&tri, &live, &point_of);
        let mut edge_kind_list: Vec<(u32, u32, EdgeKind)> = Vec::with_capacity(ekinds.len());
        {
            let mut i = 0;
            let mut e = 0;
            while i < uses.len() {
                let mut j = i;
                while j < uses.len() && uses[j].lo == uses[i].lo && uses[j].hi == uses[i].hi {
                    j += 1;
                }
                edge_kind_list.push((uses[i].lo, uses[i].hi, ekinds[e]));
                e += 1;
                i = j;
            }
        }
        let mut nb = vec![0u8; np];
        let mut ns = vec![0u8; np];
        let mut nx = vec![0u8; np];
        for &(a, b, k) in &edge_kind_list {
            let c = match k {
                EdgeKind::Border => &mut nb,
                EdgeKind::Seam => &mut ns,
                EdgeKind::Complex => &mut nx,
                EdgeKind::Inner => continue,
            };
            c[a as usize] = c[a as usize].saturating_add(1);
            c[b as usize] = c[b as usize].saturating_add(1);
        }
        let kind: Vec<Kind> = (0..np).map(|p| {
            if removed[p] || first[p] == first[p + 1] || fixed.get(p).copied().unwrap_or(false) {
                return Kind::Locked;
            }
            // the vertices of the point in its triangles
            let mut vs: Vec<u32> = Vec::new();
            for &t in tris_at(p as u32) {
                for &v in &tri[t as usize] {
                    if point_of[v as usize] == p as u32 && !vs.contains(&v) {
                        vs.push(v);
                    }
                }
            }
            match (nb[p], ns[p], nx[p], vs.len()) {
                (0, 0, 0, 1) => Kind::Free,
                (2, 0, 0, 1) if !o.lock_border => Kind::Border,
                (0, 2, 0, 2) if !o.lock_seams => Kind::Seam,
                _ => Kind::Locked,
            }
        }).collect();
        // each point's cheapest allowed collapse: (error, point, target)
        let mut cand: Vec<(f64, u32, u32)> = Vec::new();
        for &(a, b, k) in &edge_kind_list {
            for (u, v) in [(a, b), (b, a)] {
                let ok = match kind[u as usize] {
                    Kind::Free => true,
                    Kind::Border => k == EdgeKind::Border,
                    Kind::Seam => k == EdgeKind::Seam,
                    Kind::Locked => false,
                };
                if !ok {
                    continue;
                }
                let mut s = q[u as usize];
                s.add(&q[v as usize]);
                let e = if s.w > 0.0 { sqrt(s.eval(ppos[v as usize]) / s.w) } else { sqrt(s.eval(ppos[v as usize])) };
                cand.push((e, u, v));
            }
        }
        if keep_near {
            // ((S32) every neighbour of a point: where the cheapest would lose too much the next one may do)
            cand.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
        } else {
            cand.sort_by(|x, y| x.1.cmp(&y.1).then(x.0.total_cmp(&y.0)).then(x.2.cmp(&y.2)));
            cand.dedup_by(|x, y| x.1 == y.1);
            cand.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
        }
        let mut touched = vec![false; np];
        let mut made = 0usize;
        for &(e, u, v) in &cand {
            if count <= o.target || e > o.max_error {
                break;
            }
            if touched[u as usize] || touched[v as usize] {
                continue;
            }
            // the link condition: the points next to both are those across the edge's triangles
            let mut nu: Vec<u32> = Vec::new();
            let mut shared: Vec<u32> = Vec::new();
            for &t in tris_at(u) {
                let p = pt(&tri, t as usize);
                if p.contains(&v) {
                    shared.push(t);
                }
                for x in p {
                    if x != u && !nu.contains(&x) {
                        nu.push(x);
                    }
                }
            }
            if shared.is_empty() {
                continue;
            }
            let mut opposite: Vec<u32> = Vec::new();
            for &t in &shared {
                for x in pt(&tri, t as usize) {
                    if x != u && x != v && !opposite.contains(&x) {
                        opposite.push(x);
                    }
                }
            }
            let mut link_ok = true;
            for &t in tris_at(v) {
                for x in pt(&tri, t as usize) {
                    if x != v && x != u && nu.contains(&x) && !opposite.contains(&x) {
                        link_ok = false;
                    }
                }
            }
            if !link_ok {
                continue;
            }
            // the vertices of u onto those of v on the same side (from the triangles of the edge)
            let mut map: Vec<(u32, u32)> = Vec::new();
            for &t in &shared {
                let tv = tri[t as usize];
                let (mut vu, mut vv) = (u32::MAX, u32::MAX);
                for &x in &tv {
                    if point_of[x as usize] == u {
                        vu = x;
                    } else if point_of[x as usize] == v {
                        vv = x;
                    }
                }
                match map.iter().find(|m| m.0 == vu) {
                    Some(m) if m.1 != vv => {
                        link_ok = false;
                    }
                    Some(_) => {}
                    None => map.push((vu, vv)),
                }
            }
            if !link_ok {
                continue;
            }
            // every vertex of u has its partner, and no triangle turns over or to nothing
            let pv = ppos[v as usize];
            let mut valid = true;
            for &t in tris_at(u) {
                let p = pt(&tri, t as usize);
                if p.contains(&v) {
                    continue;
                }
                for &x in &tri[t as usize] {
                    if point_of[x as usize] == u && !map.iter().any(|m| m.0 == x) {
                        valid = false;
                    }
                }
                let c = [ppos[p[0] as usize], ppos[p[1] as usize], ppos[p[2] as usize]];
                let moved = [if p[0] == u { pv } else { c[0] }, if p[1] == u { pv } else { c[1] }, if p[2] == u { pv } else { c[2] }];
                let n0 = (c[1] - c[0]).cross(c[2] - c[0]);
                let n1 = (moved[1] - moved[0]).cross(moved[2] - moved[0]);
                let d = n0.dot(n1);
                let (l0, l1) = (n0.length_sq(), n1.length_sq());
                if !(d > 0.0) || d * d < FLIP_COS * FLIP_COS * l0 * l1 || l1 <= l0 * 1e-12 {
                    valid = false;
                }
                if !valid {
                    break;
                }
            }
            if !valid {
                continue;
            }
            // ((S32) the point and those its triangles carry: each within max_distance of the triangles that stay around v)
            if keep_near {
                am_rand[u as usize] = kind[u as usize] == Kind::Border;
                homes.clear();
                let moved = |t: u32| -> [Vec3; 3] {
                    let p = pt(&tri, t as usize);
                    let at = |x: u32| if x == u { pv } else { ppos[x as usize] };
                    [at(p[0]), at(p[1]), at(p[2])]
                };
                let around: Vec<(u32, [Vec3; 3])> = tris_at(u).iter().chain(tris_at(v)).filter(|t| !shared.contains(t)).map(|&t| (t, moved(t))).collect();
                let own = [u];
                for &x in own.iter().chain(tris_at(u).iter().flat_map(|&t| carried[t as usize].iter())) {
                    let p = ppos[x as usize];
                    let mut best = (f64::INFINITY, u32::MAX);
                    for (t, c) in &around {
                        let (_, d2) = closest_on_triangle(p, c);
                        if d2 < best.0 {
                            best = (d2, *t);
                            if d2 == 0.0 {
                                break;
                            }
                        }
                    }
                    if !(best.0 <= if am_rand[x as usize] { near } else { far }) {
                        valid = false;
                        break;
                    }
                    homes.push((x, best.1));
                }
                if !valid {
                    continue;
                }
                for &t in tris_at(u) {
                    carried[t as usize].clear();
                }
                for &(x, t) in &homes {
                    carried[t as usize].push(x);
                }
            }
            // collapse: the edge's triangles go, the others take v's vertices
            for &t in tris_at(u) {
                let t = t as usize;
                if !live[t] {
                    continue;
                }
                if shared.contains(&(t as u32)) {
                    live[t] = false;
                    count -= 1;
                    continue;
                }
                for x in tri[t].iter_mut() {
                    if let Some(m) = map.iter().find(|m| m.0 == *x) {
                        *x = m.1;
                    }
                }
            }
            let qu = q[u as usize];
            q[v as usize].add(&qu);
            removed[u as usize] = true;
            touched[u as usize] = true;
            touched[v as usize] = true;
            for &x in &nu {
                touched[x as usize] = true;
            }
            if e > error {
                error = e;
            }
            made += 1;
        }
        collapses += made;
        if made == 0 {
            break;
        }
    }
    // ---- the result: the vertices that stay, in the order the triangles first use them
    let mut new_of = vec![u32::MAX; m.vertex_count()];
    let mut keep: Vec<u32> = Vec::new();
    let mut indices: Vec<u32> = Vec::with_capacity(3 * count);
    for t in 0..nt {
        if live[t] {
            for &v in &tri[t] {
                if new_of[v as usize] == u32::MAX {
                    new_of[v as usize] = keep.len() as u32;
                    keep.push(v);
                }
                indices.push(new_of[v as usize]);
            }
        }
    }
    let old_points: Vec<u32> = keep.iter().map(|&v| point_of[v as usize]).collect();
    let (points, _) = dedupe(&old_points);
    let mesh = Mesh {
        positions: keep.iter().map(|&v| m.positions[v as usize]).collect(),
        normals: keep.iter().map(|&v| m.normals[v as usize]).collect(),
        uvs: keep.iter().map(|&v| m.uvs[v as usize]).collect(),
        points,
        indices,
    };
    Ok(Simplified { mesh, error, dropped, dropped_triangles, collapses, passes })
}

fn ppos_index(point_of: &[u32], v: u32) -> usize {
    point_of[v as usize] as usize
}

/// the edges of the live triangles: their uses sorted by (low point, high point, triangle, corner) and, per undirected
/// edge in that order, its kind
fn edges(tri: &[[u32; 3]], live: &[bool], point_of: &[u32]) -> (Vec<Use>, Vec<EdgeKind>) {
    let mut uses: Vec<Use> = Vec::new();
    for (t, tv) in tri.iter().enumerate() {
        if !live[t] {
            continue;
        }
        for k in 0..3 {
            let (a, b) = (point_of[tv[k] as usize], point_of[tv[(k + 1) % 3] as usize]);
            uses.push(Use { lo: a.min(b), hi: a.max(b), tri: t as u32, corner: k as u8 });
        }
    }
    uses.sort_unstable();
    let mut kinds = Vec::new();
    let mut i = 0;
    while i < uses.len() {
        let mut j = i;
        while j < uses.len() && uses[j].lo == uses[i].lo && uses[j].hi == uses[i].hi {
            j += 1;
        }
        let k = match j - i {
            1 => EdgeKind::Border,
            2 => {
                let (x, y) = (uses[i], uses[i + 1]);
                let (xa, xb) = (tri[x.tri as usize][x.corner as usize], tri[x.tri as usize][(x.corner as usize + 1) % 3]);
                let (ya, yb) = (tri[y.tri as usize][y.corner as usize], tri[y.tri as usize][(y.corner as usize + 1) % 3]);
                if point_of[xa as usize] == point_of[ya as usize] {
                    // both run the same way: the surface turns over here
                    EdgeKind::Complex
                } else if xa == yb && xb == ya {
                    EdgeKind::Inner
                } else {
                    EdgeKind::Seam
                }
            }
            _ => EdgeKind::Complex,
        };
        kinds.push(k);
        i = j;
    }
    (uses, kinds)
}

/// (GAME2 before wave 5, S32) a connected piece of a mesh: [`pieces`]
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Piece {
    /// its triangles, rising
    pub triangles: Vec<u32>,
    /// its box
    pub min: Vec3,
    pub max: Vec3,
}

impl Piece {
    /// the diagonal of its box (metres): what [`Options::drop_below`] is compared with
    pub fn size(&self) -> f64 {
        (self.max - self.min).length()
    }
}

/// (GAME2 before wave 5, S32) the pieces of a mesh connected through its points, as [`simplify`] drops them (the triangles on
/// fewer than three points belong to none), in the order of their first triangle: for a caller that takes the small ones
/// away itself and measures the rest against what a simplification made of it
pub fn pieces(m: &Mesh) -> Vec<Piece> {
    let nt = m.triangle_count();
    let pt = |t: usize| m.triangle(t).map(|v| m.points[v as usize]);
    let whole = |p: [u32; 3]| p[0] != p[1] && p[1] != p[2] && p[0] != p[2];
    let mut g = Groups::new(m.points.iter().map(|&p| p as usize + 1).max().unwrap_or(0));
    for t in 0..nt {
        let p = pt(t);
        if whole(p) {
            g.unite(p[0], p[1]);
            g.unite(p[0], p[2]);
        }
    }
    let mut of: Vec<u32> = vec![u32::MAX; m.points.iter().map(|&p| p as usize + 1).max().unwrap_or(0)];
    let mut out: Vec<Piece> = Vec::new();
    for t in 0..nt {
        let p = pt(t);
        if !whole(p) {
            continue;
        }
        let r = g.find(p[0]) as usize;
        if of[r] == u32::MAX {
            of[r] = out.len() as u32;
            let c = m.corners(t)[0];
            out.push(Piece { triangles: Vec::new(), min: c, max: c });
        }
        let x = &mut out[of[r] as usize];
        x.triangles.push(t as u32);
        for c in m.corners(t) {
            x.min = x.min.min(c);
            x.max = x.max.max(c);
        }
    }
    out
}

/// The largest distance (metres) from samples of `a`'s surface (its vertices, the middles of its edges and triangles) to
/// `b`'s surface; `deviation(a, b).max(deviation(b, a))` is the two-sided distance a simplification moved the surface
/// (sampled).  0 for an empty `a`, infinity for an empty `b`.
pub fn deviation(a: &Mesh, b: &Mesh) -> f64 {
    if a.triangle_count() == 0 {
        return 0.0;
    }
    if b.triangle_count() == 0 {
        return f64::INFINITY;
    }
    let tris: Vec<[Vec3; 3]> = (0..b.triangle_count()).map(|t| b.corners(t)).collect();
    let tree = Bvh::new(tris);
    let mut worst = 0.0f64;
    let mut probe = |p: Vec3| {
        if let Some((_, _, d2)) = tree.closest(p) {
            if d2 > worst {
                worst = d2;
            }
        }
    };
    for t in 0..a.triangle_count() {
        let [p0, p1, p2] = a.corners(t);
        for p in [p0, p1, p2, (p0 + p1) * 0.5, (p1 + p2) * 0.5, (p2 + p0) * 0.5, (p0 + p1 + p2) / 3.0] {
            probe(p);
        }
    }
    sqrt(worst)
}

/// A chain of levels of detail of `m`: for each ratio in `ratios` (falling, each in (0, 1]: the share of `m`'s triangles a
/// level keeps) a simplification of the level before, with the options' other fields (`target` is set per level, the
/// errors add up: each level's error is the sum of the errors so far).  A level that could not get below the one before
/// ends the chain.
pub fn lod_chain(m: &Mesh, ratios: &[f64], o: &Options) -> Result<Vec<Simplified>, Error> {
    let total = m.triangle_count();
    let mut out: Vec<Simplified> = Vec::new();
    let mut prev = m.clone();
    let mut sum = 0.0;
    for &r in ratios {
        let target = ((total as f64) * r) as usize;
        let s = simplify(&prev, &Options { target, ..*o })?;
        if s.mesh.triangle_count() >= prev.triangle_count() {
            break;
        }
        sum += s.error;
        prev = s.mesh.clone();
        out.push(Simplified { error: sum, ..s });
    }
    Ok(out)
}

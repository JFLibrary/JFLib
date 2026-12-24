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
//                    (Munster) That is one way only: a triangle drawn across a slot loses no point of the surface and still
//                    covers what was open.  With two_sided the triangles a collapse moves are looked at too: places all
//                    over them, no farther than max_distance from the original's surface.
//
//   Across seams     (Munster) simplify_across_seams: a model painted on an atlas of hundreds of small charts has a seam at every
//                    hard edge and a corner of seams at every corner: nothing of it may move.  There the shape alone is
//                    simplified, and every triangle that stays takes the chart it lies on, each corner the UV and the normal
//                    of that chart's nearest place: the picture stays where it was to about the distance the surface moved.
//                    Bodies that touch along an edge (four triangles there) are cut apart first: each keeps its own surface.
//
// Deterministic: + - * / and the correctly rounded square root in f64, every sort with a unique key, no hashing; the
// same mesh and options give the same bits on every target.  deviation() measures what a simplification changed
// (the largest distance of samples of one surface from the other, through bvh.rs), for tests and for choosing the
// distance at which a level may show.

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use crate::bvh::{Bvh, closest_on_triangle};
use crate::math::{Aabb, Vec3, atan2, floor, sqrt};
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
    /// (Munster) with `max_distance`: no triangle that a collapse moves ends up farther than that from the original's surface
    /// either (seen at places all over it, at most 12 steps along its longest side), so slots and holes stay open; false (the
    /// default): only what is lost counts, the same bits as before
    pub two_sided: bool,
    /// (GAME2, the terrain wave) the same for the points of a border (an edge of one triangle): two pieces of ground that meet there, each
    /// simplified on its own, open no wider than this.  `f64::INFINITY` (the default): max_distance holds for them too
    pub border_distance: f64,
}

impl Options {
    /// down to `target` triangles, any error, every piece kept, borders and seams sliding along themselves
    pub const fn new(target: usize) -> Options {
        Options { target, max_error: f64::INFINITY, drop_below: 0.0, lock_border: false, lock_seams: false, max_distance: f64::INFINITY, two_sided: false, border_distance: f64::INFINITY }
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
    // (two_sided: the original's surface, dropped pieces too: where they were the level may lie)
    let original = (keep_near && o.two_sided).then(|| Bvh::new((0..nt).map(|t| [0, 1, 2].map(|k| corner(&tri, t, k))).collect()));
    let mut removed = vec![false; np];
    // (a collapse refused once is refused again until something changes at one of its two points: the pass of the refusal, the pass of a point's
    // last change.  Points carried onto a triangle next to them only make it harder)
    let mut refused: BTreeMap<(u32, u32), usize> = BTreeMap::new();
    let mut changed = vec![0usize; np];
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
            if keep_near {
                if refused.get(&(u, v)).is_some_and(|&k| changed[u as usize] < k && changed[v as usize] < k) {
                    continue;
                }
                // (one that is made changes its points: this says nothing then)
                refused.insert((u, v), passes);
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
                if let Some(tree) = original.as_ref().filter(|_| valid) {
                    valid = tris_at(u).iter().filter(|t| !shared.contains(t)).all(|&t| lies_on(tree, &moved(t), o.max_distance));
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
                changed[x as usize] = passes;
            }
            changed[u as usize] = passes;
            changed[v as usize] = passes;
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

/// (Munster) whether a triangle lies within `within` of the surface in `tree`: its places on a grid, about four times `within` apart, 2 to 12
/// steps along its longest side, the middles first (what spans a hole shows there soonest)
fn lies_on(tree: &Bvh, c: &[Vec3; 3], within: f64) -> bool {
    let far = within * within;
    let near = |p: Vec3| tree.any_near(p, far);
    if ![(c[0] + c[1] + c[2]) / 3.0, (c[0] + c[1]) * 0.5, (c[1] + c[2]) * 0.5, (c[2] + c[0]) * 0.5].into_iter().all(near) {
        return false;
    }
    let long = (c[1] - c[0]).length().max((c[2] - c[1]).length()).max((c[0] - c[2]).length());
    let steps = if within > 0.0 { (long / (4.0 * within)).clamp(2.0, 12.0) as usize } else { 12 };
    let f = 1.0 / steps as f64;
    (0..=steps).all(|i| (0..=steps - i).all(|k| near(c[0] + (c[1] - c[0]) * (i as f64 * f) + (c[2] - c[0]) * (k as f64 * f))))
}

/// (Munster) the points of a mesh with bodies that touch cut apart: for every corner (three a triangle) its point there, and for each such point
/// the mesh's own.  Triangles on the two sides of an edge belong together; of more than two at one edge those do that have a body between
/// them (outwards is where they face), found by going round the edge.
fn cut_apart(m: &Mesh) -> (Vec<u32>, Vec<u32>) {
    let nt = m.triangle_count();
    let mut uses: Vec<Use> = Vec::with_capacity(3 * nt);
    let point = |c: usize| m.points[m.indices[c] as usize];
    for t in 0..nt {
        for k in 0..3 {
            let (a, b) = (point(3 * t + k), point(3 * t + (k + 1) % 3));
            if a != b {
                uses.push(Use { lo: a.min(b), hi: a.max(b), tri: t as u32, corner: k as u8 });
            }
        }
    }
    uses.sort_unstable();
    let mut g = Groups::new(3 * nt);
    // the edge's corners in a triangle: at its low point and at its high one; whether the triangle runs from the low to the high
    let ends = |u: &Use| {
        let (a, b) = (3 * u.tri + u.corner as u32, 3 * u.tri + (u.corner as u32 + 1) % 3);
        if point(a as usize) == u.lo { (a, b, true) } else { (b, a, false) }
    };
    let mut join = |x: &Use, y: &Use| {
        let (x, y) = (ends(x), ends(y));
        g.unite(x.0, y.0);
        g.unite(x.1, y.1);
    };
    let mut i = 0;
    while i < uses.len() {
        let mut j = i;
        while j < uses.len() && uses[j].lo == uses[i].lo && uses[j].hi == uses[i].hi {
            j += 1;
        }
        let here = &uses[i..j];
        i = j;
        if here.len() == 2 {
            if ends(&here[0]).2 != ends(&here[1]).2 {
                join(&here[0], &here[1]);
            }
            continue;
        }
        if here.len() < 2 {
            continue;
        }
        // round the edge by angle: a body begins at a triangle that runs down the edge and ends at the next that runs up it (at the same angle, two
        // bodies face to face, the one ends before the other begins)
        let (lo, hi, _) = ends(&here[0]);
        let at = |c: u32| m.positions[m.indices[c as usize] as usize];
        let u = (at(hi) - at(lo)).normalize_or_zero();
        let across = |x: &Use| {
            let d = at(3 * x.tri + (x.corner as u32 + 2) % 3) - at(lo);
            d - u * u.dot(d)
        };
        // (angles from the first triangle on, in millionths of a turn: what lies on each other is at one angle)
        let e1 = across(&here[0]);
        let e2 = u.cross(e1);
        const TURN: i64 = 1_000_000;
        let mut round: Vec<(i64, bool, usize)> = here
            .iter()
            .enumerate()
            .map(|(k, x)| {
                let d = across(x);
                (floor(atan2(d.dot(e2), d.dot(e1)) / core::f64::consts::TAU * TURN as f64 + 0.5) as i64, !ends(x).2, k)
            })
            .map(|(w, down, k)| (w.rem_euclid(TURN), down, k))
            .collect();
        round.sort_unstable();
        for k in 0..round.len() {
            let (a, b) = (round[k], round[(k + 1) % round.len()]);
            if a.1 && !b.1 {
                join(&here[a.2], &here[b.2]);
            }
        }
    }
    let mut of = vec![0u32; 3 * nt];
    let mut number = vec![u32::MAX; 3 * nt];
    let mut own = Vec::new();
    for c in 0..3 * nt {
        let r = g.find(c as u32) as usize;
        if number[r] == u32::MAX {
            number[r] = own.len() as u32;
            own.push(point(c));
        }
        of[c] = number[r];
    }
    (of, own)
}

/// (Munster) the picture on a mesh, for [`simplify_across_seams`]: which places of it look alike
pub struct Picture<'a> {
    /// texels a side
    pub n: usize,
    /// 4 bytes a texel, the first three its colour, rows from v = 0
    pub rgba: &'a [u8],
    /// two places look alike whose mean colours (3 x 3 texels) differ by at most this in every channel (0 ..= 255)
    pub alike: f64,
}

impl Picture<'_> {
    fn mean(&self, uv: [f64; 2]) -> [f64; 3] {
        let at = |x: f64| (floor(x * self.n as f64).max(0.0) as usize).min(self.n.saturating_sub(1));
        let (x, y) = (at(uv[0]), at(uv[1]));
        let (mut sum, mut k) = ([0.0; 3], 0.0);
        for j in y.saturating_sub(1)..(y + 2).min(self.n) {
            for i in x.saturating_sub(1)..(x + 2).min(self.n) {
                if let Some(p) = self.rgba.get(4 * (j * self.n + i)..4 * (j * self.n + i) + 3) {
                    for c in 0..3 {
                        sum[c] += p[c] as f64;
                    }
                    k += 1.0;
                }
            }
        }
        sum.map(|s| s / f64::max(k, 1.0))
    }

    fn unlike(&self, a: [f64; 2], b: [f64; 2]) -> bool {
        let (p, q) = (self.mean(a), self.mean(b));
        (0..3).any(|c| crate::math::abs(p[c] - q[c]) > self.alike)
    }
}

/// (Munster) [`simplify`] for a mesh whose UV falls into many small charts (a baked atlas: vertices joined by triangles are one chart).  Seams and
/// hard edges hold nothing at first, the shape alone decides which points go; then every triangle takes the chart of the original's surface it lies
/// on, and its corners that chart's UV and normal nearest to them.  Where that would put a chart's edge more than `shift` from its place (a triangle
/// over several charts shows one of them, drawn out), the seams under it are kept and slide along themselves, and the shape is simplified again.
/// So neither the surface nor the picture on it moves farther than asked ([`Options::max_distance`], `shift`): for levels seen from where that is
/// less than a pixel.  A chart smaller than twice `shift` may go.  With the `picture` only seams between places that do not look alike count: two
/// charts of the same black metal are one, and a triangle that would still show something else than what lies under it shows one place of the
/// right colour instead (its three corners at the same UV).  The light too: where a corner's normal belongs to a bevel or a groove that is gone,
/// the triangle takes the normals of what is left of the original under it.  A corner on a vertex of its chart is that vertex, with the original's position,
/// normal and UV; others are new.
pub fn simplify_across_seams(m: &Mesh, o: &Options, shift: f64, picture: Option<&Picture>) -> Result<Simplified, Error> {
    m.validate()?;
    let nt = m.triangle_count();
    let (of, own) = cut_apart(m);
    let mut pos = vec![Vec3::ZERO; m.point_count()];
    for (v, &p) in m.points.iter().enumerate().rev() {
        pos[p as usize] = m.positions[v];
    }
    // ---- the original's charts, their edges, and a search tree over its triangles
    let mut g = Groups::new(m.vertex_count());
    for t in 0..nt {
        let [a, b, c] = m.triangle(t);
        g.unite(a, b);
        g.unite(a, c);
    }
    let chart: Vec<u32> = (0..nt).map(|t| g.find(m.triangle(t)[0])).collect();
    let flat = |c: &[Vec3; 3]| (c[1] - c[0]).cross(c[2] - c[0]).normalize_or_zero();
    let facing: Vec<Vec3> = (0..nt).map(|t| flat(&m.corners(t))).collect();
    let tree = Bvh::new((0..nt).map(|t| m.corners(t)).collect());
    let mut span: BTreeMap<u32, Aabb> = BTreeMap::new();
    for t in 0..nt {
        for p in m.corners(t) {
            span.entry(chart[t]).or_insert(Aabb::point(p)).grow(p);
        }
    }
    // (every edge with a triangle on either side: the corners there, and whether two charts meet)
    struct Joint {
        a: [u32; 2],
        b: [u32; 2],
        kept: bool,
    }
    let mut joints: Vec<Joint> = Vec::new();
    let mut seams: Vec<usize> = Vec::new();
    {
        let mut uses: Vec<Use> = Vec::with_capacity(3 * nt);
        for t in 0..nt {
            for k in 0..3 {
                let (a, b) = (of[3 * t + k], of[3 * t + (k + 1) % 3]);
                if a != b {
                    uses.push(Use { lo: a.min(b), hi: a.max(b), tri: t as u32, corner: k as u8 });
                }
            }
        }
        uses.sort_unstable();
        let ends = |u: &Use| {
            let (a, b) = (3 * u.tri + u.corner as u32, 3 * u.tri + (u.corner as u32 + 1) % 3);
            if of[a as usize] == u.lo { [a, b] } else { [b, a] }
        };
        for w in uses.windows(2) {
            if w[0].lo == w[1].lo && w[0].hi == w[1].hi {
                if chart[w[0].tri as usize] != chart[w[1].tri as usize] {
                    seams.push(joints.len());
                }
                joints.push(Joint { a: ends(&w[0]), b: ends(&w[1]), kept: false });
            }
        }
    }
    let mut seamed = vec![false; own.len()];
    let uv_at = |(k, w, _): (u32, [f64; 3], f64)| {
        let v = m.triangle(k as usize).map(|v| m.uvs[v as usize]);
        [0, 1].map(|c| w[0] * v[0][c] + w[1] * v[1][c] + w[2] * v[2][c])
    };
    let normal_at = |(k, w, _): (u32, [f64; 3], f64)| {
        let v = m.triangle(k as usize).map(|v| m.normals[v as usize]);
        (v[0] * w[0] + v[1] * w[1] + v[2] * w[2]).normalize_or_zero()
    };
    if let Some(p) = picture {
        // (a little inside the two triangles: the picture's texels at a chart's edge are half the next one's)
        let side = |c: [u32; 2]| {
            let t = c[0] / 3;
            uv_at((t, [0, 1, 2].map(|k| if c.contains(&(3 * t + k)) { 0.4 } else { 0.2 }), 0.0))
        };
        seams.retain(|&j| p.unlike(side(joints[j].a), side(joints[j].b)));
    }
    // what a triangle with these corners on the original shows wrong, of seven places in it; and what is really there
    const PLACES: [[f64; 3]; 7] = [[1.0 / 3.0; 3], [0.8, 0.1, 0.1], [0.1, 0.8, 0.1], [0.1, 0.1, 0.8], [0.45, 0.45, 0.1], [0.45, 0.1, 0.45], [0.1, 0.45, 0.45]];
    let there = |c: &[Vec3; 3], n: Vec3| {
        PLACES.map(|w| {
            let q = c[0] * w[0] + c[1] * w[1] + c[2] * w[2];
            tree.closest_of(q, f64::INFINITY, |k| facing[k as usize].dot(n) > 0.5).or_else(|| tree.closest(q)).map(uv_at)
        })
    };
    let mixed = |u: &[[f64; 2]; 3], w: [f64; 3]| [0, 1].map(|c| w[0] * u[0][c] + w[1] * u[1][c] + w[2] * u[2][c]);
    let wrong = |p: &Picture, u: &[[f64; 2]; 3], real: &[Option<[f64; 2]>; 7]| PLACES.iter().zip(real).filter(|(w, r)| r.is_some_and(|r| p.unlike(mixed(u, **w), r))).count();
    const ROUNDS: usize = 12;
    let mut round = 0;
    let (s, on) = loop {
        round += 1;
        // ---- the shape with the seams kept so far: one vertex a point, one more for each side of a seam; its UV carries the point's number
        let mut g = Groups::new(3 * nt);
        let mut one = vec![u32::MAX; own.len()];
        for c in 0..3 * nt as u32 {
            let p = of[c as usize] as usize;
            if !seamed[p] {
                if one[p] == u32::MAX {
                    one[p] = c;
                }
                g.unite(one[p], c);
            }
        }
        for j in joints.iter().filter(|j| !j.kept) {
            g.unite(j.a[0], j.b[0]);
            g.unite(j.a[1], j.b[1]);
        }
        let mut number = vec![u32::MAX; 3 * nt];
        let mut bare = Mesh { positions: Vec::new(), normals: Vec::new(), uvs: Vec::new(), points: Vec::new(), indices: Vec::with_capacity(3 * nt) };
        for c in 0..3 * nt {
            let r = g.find(c as u32) as usize;
            if number[r] == u32::MAX {
                number[r] = bare.points.len() as u32;
                let p = own[of[c] as usize];
                bare.positions.push(pos[p as usize]);
                bare.normals.push(Vec3::ZERO);
                bare.uvs.push([p as f64, 0.0]);
                bare.points.push(of[c]);
            }
            bare.indices.push(number[r]);
        }
        let s = simplify(&bare, o)?;
        let ns = s.mesh.triangle_count();
        if ns == 0 {
            return Ok(s);
        }
        // ---- every triangle onto the chart that lies best under it: the nearest triangle there of each corner
        type On = Option<(u32, [(u32, [f64; 3], f64); 3], bool)>;
        let mut on: Vec<On> = Vec::with_capacity(ns);
        let turned: Vec<Vec3> = (0..ns).map(|t| flat(&s.mesh.corners(t))).collect();
        for t in 0..ns {
            let c = s.mesh.corners(t);
            let n = turned[t];
            let mid = (c[0] + c[1] + c[2]) / 3.0;
            let mut best: Option<(usize, f64, u32, [(u32, [f64; 3], f64); 3])> = None;
            let real = picture.map(|p| (p, there(&c, n)));
            let mut asked: Vec<u32> = Vec::new();
            for p in [mid, mid + (c[0] - mid) * 0.6, mid + (c[1] - mid) * 0.6, mid + (c[2] - mid) * 0.6] {
                // (the side that faces the same way: a thin sheet has another chart close behind)
                let Some((under, _, _)) = tree.closest_of(p, f64::INFINITY, |k| facing[k as usize].dot(n) > 0.5).or_else(|| tree.closest(p)) else { continue };
                let ch = chart[under as usize];
                if asked.contains(&ch) {
                    continue;
                }
                asked.push(ch);
                let at = |q: Vec3| {
                    tree.closest_of(q, f64::INFINITY, |k| chart[k as usize] == ch && facing[k as usize].dot(n) > 0.0).or_else(|| tree.closest_of(q, f64::INFINITY, |k| chart[k as usize] == ch))
                };
                let (Some(a), Some(b), Some(d)) = (at(c[0]), at(c[1]), at(c[2])) else { continue };
                let off = a.2 + b.2 + d.2;
                let not = real.as_ref().map_or(0, |(p, r)| wrong(p, &[a, b, d].map(uv_at), r));
                if best.as_ref().is_none_or(|x| (not, off) < (x.0, x.1)) {
                    best = Some((not, off, ch, [a, b, d]));
                }
            }
            on.push(best.map(|(not, _, ch, at)| (ch, at, not > 1)));
        }
        if round == ROUNDS || seams.iter().all(|&j| joints[j].kept) {
            break (s, on);
        }
        // ---- the triangles that show a chart where it is not: a corner off it, or a place whose own chart is not close by
        let far = shift * shift;
        // (what a triangle of the shape shows at a place in it)
        let shown = |k: usize, w: [f64; 3]| on[k].as_ref().map(|x| mixed(&x.1.map(uv_at), w));
        let mut bad: Vec<bool> = on.iter().map(|x| x.as_ref().is_none_or(|x| if picture.is_some() { x.2 } else { x.1.iter().any(|c| c.2 > far) })).collect();
        let shape = Bvh::new((0..ns).map(|t| s.mesh.corners(t)).collect());
        let near = |p: Vec3, n: Vec3| shape.closest_of(p, f64::INFINITY, |k| turned[k as usize].dot(n) > 0.5).or_else(|| shape.closest(p));
        // (what was dropped whole, or lies deeper than the shape may move, is not under it)
        let gone = if o.max_distance < f64::INFINITY { 4.0 * o.max_distance * o.max_distance } else { f64::INFINITY };
        for t in 0..nt {
            let (ch, n) = (chart[t], facing[t]);
            if span.get(&ch).is_none_or(|b| (b.max - b.min).length() < 2.0 * shift) {
                continue;
            }
            let c = m.corners(t);
            let mid = (c[0] + c[1] + c[2]) / 3.0;
            let Some((over, w, d2)) = near(mid, n) else { continue };
            let shows = |k: u32| on[k as usize].as_ref().is_some_and(|x| x.0 == ch);
            if d2 > gone || shows(over) {
                continue;
            }
            if let (Some(p), Some(u)) = (picture, shown(over as usize, w)) {
                if !p.unlike(u, uv_at((t as u32, [1.0 / 3.0; 3], 0.0))) {
                    continue;
                }
            }
            if shape.closest_of(mid, d2.max(far), shows).is_none() {
                bad[over as usize] = true;
            }
        }
        // ---- the seams under them are kept
        let below = if picture.is_some() { far.min(o.max_distance * o.max_distance) } else { far };
        let mut more = false;
        for &j in &seams {
            if joints[j].kept {
                continue;
            }
            let (a, b) = (joints[j].a, joints[j].b);
            let (p, q) = (pos[own[of[a[0] as usize] as usize] as usize], pos[own[of[a[1] as usize] as usize] as usize]);
            let n = [facing[a[0] as usize / 3], facing[b[0] as usize / 3]];
            let under = |k: u32| bad[k as usize] && n.iter().any(|n| turned[k as usize].dot(*n) > 0.0);
            if [(p + q) * 0.5, p, q].iter().any(|&x| shape.closest_of(x, below, under).is_some()) {
                joints[j].kept = true;
                for c in a {
                    seamed[of[c as usize] as usize] = true;
                }
                more = true;
            }
        }
        if !more {
            break (s, on);
        }
    };
    let mut out = Mesh { positions: Vec::new(), normals: Vec::new(), uvs: Vec::new(), points: Vec::new(), indices: Vec::with_capacity(s.mesh.indices.len()) };
    let mut have: BTreeMap<(u32, [u64; 5]), u32> = BTreeMap::new();
    let mut old_points: Vec<u32> = Vec::new();
    for (t, x) in on.into_iter().enumerate() {
        let Some((_, at, not)) = x else { continue };
        let n = flat(&s.mesh.corners(t));
        // (still a picture that does not belong there: one place of the right colour for the whole triangle)
        let one = picture.filter(|_| not).and_then(|p| {
            let real = there(&s.mesh.corners(t), n);
            let c = real.map(|u| u.map(|u| p.mean(u)));
            let k = c.iter().flatten().count().max(1) as f64;
            let mean = [0, 1, 2].map(|i| c.iter().flatten().map(|c| c[i]).sum::<f64>() / k);
            let off = |c: &[f64; 3]| (0..3).map(|i| (c[i] - mean[i]) * (c[i] - mean[i])).sum::<f64>();
            real.iter().zip(&c).filter_map(|(u, c)| Some((off(c.as_ref()?), (*u)?))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
        });
        // (light: a corner on a narrow bevel or in a groove that is gone here has a normal that would shade the whole triangle; then the original's
        // normals a little inside it, or their mean, whichever comes closest to what the original shows all over the triangle)
        let light = {
            let c = s.mesh.corners(t);
            let own = at.map(|x| normal_at(x)).map(|x| if x.dot(n) > 0.0 { x } else { n });
            let real = PLACES.map(|w| {
                let q = c[0] * w[0] + c[1] * w[1] + c[2] * w[2];
                tree.closest_of(q, f64::INFINITY, |k| facing[k as usize].dot(n) > 0.5).map(normal_at).filter(|x| x.dot(n) > 0.0).unwrap_or(n)
            });
            let off = |v: &[Vec3; 3]| PLACES.iter().zip(&real).map(|(w, r)| 1.0 - (v[0] * w[0] + v[1] * w[1] + v[2] * w[2]).normalize_or_zero().dot(*r)).sum::<f64>();
            let mean = real.iter().fold(Vec3::ZERO, |a, x| a + *x).normalize_or_zero();
            let (inside, whole) = ([real[1], real[2], real[3]], [mean; 3]);
            let (a, b, d) = (off(&own), off(&inside), off(&whole));
            // (up to about 10 degrees off on the mean its own normals stay: a round surface keeps its smooth light)
            if a <= 0.015 * PLACES.len() as f64 || (a <= b && a <= d) { None } else if b <= d { Some(inside) } else { Some(whole) }
        };
        for (k, (tri, w, _)) in at.into_iter().enumerate() {
            let sv = s.mesh.triangle(t)[k] as usize;
            let point = s.mesh.uvs[sv][0] as u32;
            let vs = m.triangle(tri as usize);
            let on = (0..3).find(|&i| w[i] >= 1.0 - 1e-9 && m.points[vs[i] as usize] == point);
            let (p, nn, uv) = match on {
                Some(i) => (m.positions[vs[i] as usize], m.normals[vs[i] as usize], m.uvs[vs[i] as usize]),
                None => {
                    let mix = |f: &dyn Fn(usize) -> f64| w[0] * f(vs[0] as usize) + w[1] * f(vs[1] as usize) + w[2] * f(vs[2] as usize);
                    let nn = (m.normals[vs[0] as usize] * w[0] + m.normals[vs[1] as usize] * w[1] + m.normals[vs[2] as usize] * w[2]).normalize_or_zero();
                    (s.mesh.positions[sv], if nn.dot(n) > 0.0 { nn } else { n }, [mix(&|v| m.uvs[v][0]), mix(&|v| m.uvs[v][1])])
                }
            };
            let uv = one.unwrap_or(uv);
            let nn = light.map_or(nn, |l| l[k]);
            let key = (point, [nn.x.to_bits(), nn.y.to_bits(), nn.z.to_bits(), uv[0].to_bits(), uv[1].to_bits()]);
            let v = *have.entry(key).or_insert_with(|| {
                out.positions.push(p);
                out.normals.push(nn);
                out.uvs.push(uv);
                old_points.push(point);
                old_points.len() as u32 - 1
            });
            out.indices.push(v);
        }
    }
    out.points = dedupe(&old_points).0;
    Ok(Simplified { mesh: out, ..s })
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

// skin -- (GAME2 wave 2c) skin weights from a skeleton: per vertex up to four joints whose weights sum to 1,
// smooth across the surface.  The method is the bone heat of Baran and Popović ("Automatic Rigging and Animation of
// 3D Characters", 2007), as Blender's automatic weights use it: each bone is a heat source for the points it is the
// nearest visible bone of (the segment from the point to the bone crosses no triangle), with a strength c / d² for
// the distance d, and the heat spreads over the surface: (K + M H) w_b = M H p_b with the cotangent stiffness K
// (weights clamped to a small positive floor, an M-matrix), the lumped areas M, the strengths H and p_b = 1 where b
// is the nearest bone (shared on exact ties).  Every w_b lies in [0, 1] and they sum to 1 at every point (K has the
// constant in its kernel), joints blend over a width that follows the thickness of the limb, and parts of the
// surface that touch a bone only through another part (the inner thigh and the other leg) do not take its weight.
// Solved per bone by conjugate gradients with a Jacobi preconditioner, a fixed order of every sum: the same bits on
// every target.  Then per point the largest four (ties: the lower bone), normalised.
//
// Rules override it in a region of space (a box, a sphere): `only` keeps the heat and the weights to a list of bones
// (the jaw's region, a hand), `fixed` binds the points to one bone (an eyeball, a button).  transfer() carries the
// weights of one mesh to another by the closest point (a cap from the head, a waistcoat from the body: both then
// move as one); deform() applies matrices (linear blend skinning) for pictures and checks.  geom depends on rt only:
// the skeleton here is segments with parents; lib/anim drives the same bones by name.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::bvh::Bvh;
use crate::math::{Aabb, Affine, Vec3};
use crate::mesh::Mesh;
use crate::Error;

/// The most joints a vertex keeps (glTF's JOINTS_0 / WEIGHTS_0).
pub const MAX_INFLUENCES: usize = 4;

/// The most bones of a skeleton.
pub const MAX_BONES: usize = 1024;

/// A bone: a segment from `head` to `tail` (metres, in the pose the mesh was modelled in), its parent's index
/// (before it) and whether it takes weights (a root that only places the figure does not).
#[derive(Clone, Debug, PartialEq)]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub head: Vec3,
    pub tail: Vec3,
    pub deform: bool,
}

/// Bones in order, every parent before its children, names unique.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skeleton {
    pub bones: Vec<Bone>,
}

impl Skeleton {
    /// Err for a parent after its child, a repeated or empty name, a point that is not finite, more than
    /// [`MAX_BONES`]
    pub fn new(bones: Vec<Bone>) -> Result<Skeleton, Error> {
        if bones.len() > MAX_BONES {
            return Err(Error::TooBig(format!("mehr als {} Knochen", MAX_BONES)));
        }
        for (i, b) in bones.iter().enumerate() {
            if b.name.is_empty() {
                return Err(Error::Param(format!("der Knochen {} hat keinen Namen", i)));
            }
            if bones[..i].iter().any(|o| o.name == b.name) {
                return Err(Error::Param(format!("den Knochen {} gibt es zweimal", b.name)));
            }
            if let Some(p) = b.parent {
                if p >= i {
                    return Err(Error::Param(format!("der Knochen {}: sein Elternknochen muss vor ihm stehen", b.name)));
                }
            }
            if !(b.head.is_finite() && b.tail.is_finite()) {
                return Err(Error::Param(format!("der Knochen {} liegt nicht im Endlichen", b.name)));
            }
        }
        Ok(Skeleton { bones })
    }

    /// the index of the bone named `name`
    pub fn find(&self, name: &str) -> Option<usize> {
        self.bones.iter().position(|b| b.name == name)
    }

    /// the skeleton mapped by `a` (heads and tails)
    pub fn transformed(&self, a: &Affine) -> Skeleton {
        Skeleton { bones: self.bones.iter().map(|b| Bone { head: a.apply(b.head), tail: a.apply(b.tail), ..b.clone() }).collect() }
    }
}

/// Where a rule applies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Region {
    All,
    /// bounds included
    Box(Aabb),
    /// centre and radius
    Sphere(Vec3, f64),
}

impl Region {
    pub fn contains(&self, p: Vec3) -> bool {
        match *self {
            Region::All => true,
            Region::Box(b) => p.x >= b.min.x && p.x <= b.max.x && p.y >= b.min.y && p.y <= b.max.y && p.z >= b.min.z && p.z <= b.max.z,
            Region::Sphere(c, r) => (p - c).length_sq() <= r * r,
        }
    }
}

/// An override of the weights in a region: `only` (not empty) keeps the heat and the weights to these bones;
/// `fixed` binds the points to one bone with weight 1 (the heat around it then blends into it).
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub region: Region,
    pub only: Vec<usize>,
    pub fixed: Option<usize>,
}

/// The options of [`weights`].
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// later rules win where regions overlap
    pub rules: Vec<Rule>,
    /// joints per vertex, 1 ..= [`MAX_INFLUENCES`]
    pub influences: usize,
    /// the heat constant c (Baran and Popović's 1): larger is sharper at the joints
    pub heat: f64,
    /// weights below this go before the largest are normalised
    pub min_weight: f64,
}

impl Default for Options {
    fn default() -> Options {
        Options { rules: Vec::new(), influences: MAX_INFLUENCES, heat: 1.0, min_weight: 0.005 }
    }
}

/// Per vertex the joints (bone indices) and weights, the largest first, unused slots joint 0 weight 0; the weights
/// of a vertex sum to 1.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Weights {
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f64; 4]>,
}

impl Weights {
    /// the weight of bone `b` at vertex `v`
    pub fn of(&self, v: usize, b: usize) -> f64 {
        let mut s = 0.0;
        for k in 0..4 {
            if self.joints[v][k] as usize == b {
                s += self.weights[v][k];
            }
        }
        s
    }

    /// the weights as a whole (FNV-1a over the bits)
    pub fn fingerprint(&self) -> u64 {
        let mut h = crate::Fnv::new();
        h.u(self.joints.len() as u64);
        for (j, w) in self.joints.iter().zip(&self.weights) {
            for k in 0..4 {
                h.u(j[k] as u64);
                h.f(w[k]);
            }
        }
        h.0
    }

    /// the weights of the vertices [from, to) (a part of a merged mesh)
    pub fn range(&self, from: usize, to: usize) -> Weights {
        Weights { joints: self.joints[from..to].to_vec(), weights: self.weights[from..to].to_vec() }
    }
}

/// the distance from p to the segment a-b and the closest point
fn to_segment(p: Vec3, a: Vec3, b: Vec3) -> (f64, Vec3) {
    let d = b - a;
    let l2 = d.length_sq();
    let t = if l2 > 0.0 { ((p - a).dot(d) / l2).clamp(0.0, 1.0) } else { 0.0 };
    let q = a + d * t;
    ((p - q).length(), q)
}

/// a point's sparse weights sorted (largest first, then the lower bone), the largest `k` kept, the small ones
/// dropped, normalised; empty input: bone `fallback` with 1
fn pack(mut list: Vec<(usize, f64)>, k: usize, min_weight: f64, fallback: usize) -> ([u16; 4], [f64; 4]) {
    // the same bone twice (a transfer from three corners): summed
    let mut merged: Vec<(usize, f64)> = Vec::with_capacity(list.len());
    list.sort_by(|a, b| a.0.cmp(&b.0));
    for (b, w) in list {
        match merged.last_mut() {
            Some(m) if m.0 == b => m.1 += w,
            _ => merged.push((b, w)),
        }
    }
    merged.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    list = merged;
    list.retain(|x| x.1 > 0.0 && x.1 >= min_weight);
    list.truncate(k);
    let (mut j, mut w) = ([0u16; 4], [0.0f64; 4]);
    if list.is_empty() {
        j[0] = fallback as u16;
        w[0] = 1.0;
        return (j, w);
    }
    let mut sum = 0.0;
    for x in &list {
        sum += x.1;
    }
    for (i, x) in list.iter().enumerate() {
        j[i] = x.0 as u16;
        w[i] = x.1 / sum;
    }
    (j, w)
}

/// the surface over a mesh's points: a position per point, triangles over points (those with a repeated point left
/// out)
struct Surface {
    pos: Vec<Vec3>,
    tris: Vec<[u32; 3]>,
}

fn surface(m: &Mesh) -> Surface {
    let np = m.point_count();
    let mut pos = vec![Vec3::ZERO; np];
    let mut seen = vec![false; np];
    for (v, &p) in m.points.iter().enumerate() {
        if !seen[p as usize] {
            seen[p as usize] = true;
            pos[p as usize] = m.positions[v];
        }
    }
    let mut tris = Vec::with_capacity(m.triangle_count());
    for t in 0..m.triangle_count() {
        let [a, b, c] = m.triangle(t);
        let q = [m.points[a as usize], m.points[b as usize], m.points[c as usize]];
        if q[0] != q[1] && q[1] != q[2] && q[0] != q[2] {
            tris.push(q);
        }
    }
    Surface { pos, tris }
}

/// the floor of the cotangent weights (relative: a weight of 1 is a right isosceles pair): keeps the matrix an
/// M-matrix and the surface connected across obtuse triangles
const COT_FLOOR: f64 = 0.02;

/// the most iterations of one solve (it ends at a residual of 10^-10 long before on the meshes of a figure)
const MAX_ITERATIONS: usize = 3000;

/// a symmetric sparse matrix: diagonal and, per row, (column, value) sorted by column
struct Sparse {
    diag: Vec<f64>,
    at: Vec<u32>,
    col: Vec<u32>,
    val: Vec<f64>,
}

impl Sparse {
    fn mul(&self, x: &[f64], out: &mut [f64]) {
        for i in 0..self.diag.len() {
            let mut s = self.diag[i] * x[i];
            for k in self.at[i] as usize..self.at[i + 1] as usize {
                s += self.val[k] * x[self.col[k] as usize];
            }
            out[i] = s;
        }
    }
}

/// the cotangent stiffness (off-diagonal -w_ij, diagonal Σ w_ij) and the lumped areas
fn stiffness(s: &Surface) -> (Sparse, Vec<f64>) {
    let np = s.pos.len();
    let mut area = vec![0.0; np];
    let mut entries: Vec<(u32, u32, f64)> = Vec::with_capacity(6 * s.tris.len());
    for t in &s.tris {
        let p = [s.pos[t[0] as usize], s.pos[t[1] as usize], s.pos[t[2] as usize]];
        let cr = (p[1] - p[0]).cross(p[2] - p[0]).length();
        for &q in t {
            area[q as usize] += cr / 6.0;
        }
        if !(cr > 0.0) {
            continue;
        }
        for k in 0..3 {
            // the angle at corner k is opposite the edge (k + 1, k + 2)
            let (a, b) = (p[(k + 1) % 3] - p[k], p[(k + 2) % 3] - p[k]);
            let cot = a.dot(b) / cr;
            let (i, j) = (t[(k + 1) % 3], t[(k + 2) % 3]);
            entries.push((i.min(j), i.max(j), cot * 0.5));
        }
    }
    entries.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    // the weight of an edge: its two halves summed, floored
    let mut edges: Vec<(u32, u32, f64)> = Vec::new();
    for e in entries {
        match edges.last_mut() {
            Some(l) if l.0 == e.0 && l.1 == e.1 => l.2 += e.2,
            _ => edges.push(e),
        }
    }
    let mut rows: Vec<Vec<(u32, f64)>> = vec![Vec::new(); np];
    let mut diag = vec![0.0; np];
    for &(i, j, w) in &edges {
        let w = if w > COT_FLOOR { w } else { COT_FLOOR };
        rows[i as usize].push((j, -w));
        rows[j as usize].push((i, -w));
        diag[i as usize] += w;
        diag[j as usize] += w;
    }
    let mut at = vec![0u32; np + 1];
    let (mut col, mut val) = (Vec::new(), Vec::new());
    for (i, r) in rows.iter_mut().enumerate() {
        r.sort_by(|a, b| a.0.cmp(&b.0));
        for &(c, v) in r.iter() {
            col.push(c);
            val.push(v);
        }
        at[i + 1] = col.len() as u32;
    }
    (Sparse { diag, at, col, val }, area)
}

/// conjugate gradients with a Jacobi preconditioner for (A + diag(h)) x = rhs; x starts at 0; stops at a relative
/// residual of `tol` or after `max_iter`
fn solve(a: &Sparse, h: &[f64], rhs: &[f64], tol: f64, max_iter: usize) -> Vec<f64> {
    let n = rhs.len();
    let mut x = vec![0.0; n];
    let mut r = rhs.to_vec();
    let dinv: Vec<f64> = (0..n).map(|i| {
        let d = a.diag[i] + h[i];
        if d > 0.0 { 1.0 / d } else { 1.0 }
    }).collect();
    let mut z: Vec<f64> = (0..n).map(|i| r[i] * dinv[i]).collect();
    let mut p = z.clone();
    let mut ap = vec![0.0; n];
    let dot = |u: &[f64], v: &[f64]| -> f64 {
        let mut s = 0.0;
        for i in 0..u.len() {
            s += u[i] * v[i];
        }
        s
    };
    let b2 = dot(rhs, rhs);
    if !(b2 > 0.0) {
        return x;
    }
    let mut rz = dot(&r, &z);
    for _ in 0..max_iter {
        a.mul(&p, &mut ap);
        for i in 0..n {
            ap[i] += h[i] * p[i];
        }
        let pap = dot(&p, &ap);
        if !(pap > 0.0) {
            break;
        }
        let alpha = rz / pap;
        for i in 0..n {
            x[i] += alpha * p[i];
            r[i] -= alpha * ap[i];
        }
        if dot(&r, &r) <= tol * tol * b2 {
            break;
        }
        for i in 0..n {
            z[i] = r[i] * dinv[i];
        }
        let rz2 = dot(&r, &z);
        let beta = rz2 / rz;
        rz = rz2;
        for i in 0..n {
            p[i] = z[i] + beta * p[i];
        }
    }
    x
}

/// the rule of a point: (bones it may take, its fixed bone); later rules win
fn rule_at<'a>(opt: &'a Options, p: Vec3) -> (Option<&'a [usize]>, Option<usize>) {
    let (mut only, mut fixed) = (None, None);
    for r in &opt.rules {
        if r.region.contains(p) {
            if !r.only.is_empty() {
                only = Some(r.only.as_slice());
            }
            if r.fixed.is_some() {
                fixed = r.fixed;
            }
        }
    }
    (only, fixed)
}

/// Skin weights of `mesh` for `skel` (see the module comment); one entry per vertex (the vertices of a point get the
/// same).  Err without a deforming bone, for a rule's bone out of range or an influence count out of 1 ..= 4.
pub fn weights(mesh: &Mesh, skel: &Skeleton, opt: &Options) -> Result<Weights, Error> {
    let nb = skel.bones.len();
    let deform: Vec<usize> = (0..nb).filter(|&b| skel.bones[b].deform).collect();
    if deform.is_empty() {
        return Err(Error::Param("das Skelett hat keinen Knochen, der Gewichte nimmt".into()));
    }
    if !(1..=MAX_INFLUENCES).contains(&opt.influences) {
        return Err(Error::Param(format!("1 bis {} Knochen je Ecke, nicht {}", MAX_INFLUENCES, opt.influences)));
    }
    if !(opt.heat > 0.0 && opt.heat.is_finite()) {
        return Err(Error::Param("die Wärme muss größer 0 sein".into()));
    }
    for r in &opt.rules {
        if r.only.iter().chain(r.fixed.iter()).any(|&b| b >= nb) {
            return Err(Error::Param("eine Regel nennt einen Knochen, den es nicht gibt".into()));
        }
    }
    let s = surface(mesh);
    let np = s.pos.len();
    if np == 0 {
        return Ok(Weights::default());
    }
    let bvh = Bvh::new(s.tris.iter().map(|t| [s.pos[t[0] as usize], s.pos[t[1] as usize], s.pos[t[2] as usize]]).collect());
    // the scale of the model: for the tolerance of ties and the strength of fixed points
    let mut lo = s.pos[0];
    let mut hi = s.pos[0];
    for &p in &s.pos {
        lo = lo.min(p);
        hi = hi.max(p);
    }
    let size = (hi - lo).length().max(1e-9);
    // per point: the bones it takes heat from (with their share) and the strength
    let mut nearest: Vec<Vec<(usize, f64)>> = vec![Vec::new(); np];
    let mut strength = vec![0.0; np];
    let (stiff, area) = stiffness(&s);
    for i in 0..np {
        let p = s.pos[i];
        let (only, fixed) = rule_at(opt, p);
        if let Some(b) = fixed {
            nearest[i] = vec![(b, 1.0)];
            let d = size * 1e-4;
            strength[i] = opt.heat / (d * d);
            continue;
        }
        let mut cand: Vec<(f64, usize, Vec3)> = deform
            .iter()
            .filter(|&&b| only.is_none_or(|o| o.contains(&b)))
            .map(|&b| {
                let (d, q) = to_segment(p, skel.bones[b].head, skel.bones[b].tail);
                (d, b, q)
            })
            .collect();
        cand.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let skip = |t: u32| s.tris[t as usize].contains(&(i as u32));
        let mut found: Option<f64> = None;
        for &(d, b, q) in cand.iter().take(8) {
            if let Some(d0) = found {
                // an exact tie (a point on a plane of symmetry) shares the heat
                if d <= d0 * (1.0 + 1e-9) {
                    if !bvh.blocked(p, q, 1e-6, &skip) {
                        nearest[i].push((b, 1.0));
                    }
                    continue;
                }
                break;
            }
            if !bvh.blocked(p, q, 1e-6, &skip) {
                found = Some(d);
                nearest[i].push((b, 1.0));
            }
        }
        if let Some(d) = found {
            let d = d.max(size * 1e-4);
            let k = nearest[i].len() as f64;
            for e in nearest[i].iter_mut() {
                e.1 = 1.0 / k;
            }
            strength[i] = opt.heat / (d * d);
        }
    }
    // a connected part without any heat (every bone hidden) takes it from its nearest bones regardless
    {
        let mut g = crate::mesh::Groups::new(np);
        for t in &s.tris {
            g.unite(t[0], t[1]);
            g.unite(t[1], t[2]);
        }
        let mut heated = vec![false; np];
        for i in 0..np {
            if strength[i] > 0.0 {
                heated[g.find(i as u32) as usize] = true;
            }
        }
        for i in 0..np {
            if heated[g.find(i as u32) as usize] {
                continue;
            }
            let (only, _) = rule_at(opt, s.pos[i]);
            let mut best: Option<(f64, usize)> = None;
            for &b in deform.iter().filter(|&&b| only.is_none_or(|o| o.contains(&b))) {
                let (d, _) = to_segment(s.pos[i], skel.bones[b].head, skel.bones[b].tail);
                if best.is_none_or(|x| d < x.0) {
                    best = Some((d, b));
                }
            }
            if let Some((d, b)) = best {
                nearest[i] = vec![(b, 1.0)];
                let d = d.max(size * 1e-4);
                strength[i] = opt.heat / (d * d);
            }
        }
    }
    // M H on the diagonal; one solve per bone that is somebody's nearest
    let mh: Vec<f64> = (0..np).map(|i| area[i] * strength[i]).collect();
    let mut sources: Vec<usize> = nearest.iter().flat_map(|l| l.iter().map(|x| x.0)).collect();
    sources.sort_unstable();
    sources.dedup();
    let mut per_point: Vec<Vec<(usize, f64)>> = vec![Vec::new(); np];
    for &b in &sources {
        let rhs: Vec<f64> = (0..np).map(|i| nearest[i].iter().filter(|x| x.0 == b).map(|x| x.1).sum::<f64>() * mh[i]).collect();
        let w = solve(&stiff, &mh, &rhs, 1e-10, MAX_ITERATIONS);
        for i in 0..np {
            if w[i] > 1e-12 {
                per_point[i].push((b, w[i]));
            }
        }
    }
    // rules after the solve: fixed points exactly, `only` keeps its bones
    let mut out_p: Vec<([u16; 4], [f64; 4])> = Vec::with_capacity(np);
    for i in 0..np {
        let (only, fixed) = rule_at(opt, s.pos[i]);
        let mut list = core::mem::take(&mut per_point[i]);
        if let Some(b) = fixed {
            list = vec![(b, 1.0)];
        } else if let Some(o) = only {
            list.retain(|x| o.contains(&x.0));
        }
        let fallback = nearest[i].first().map_or(deform[0], |x| x.0);
        out_p.push(pack(list, opt.influences, opt.min_weight, fallback));
    }
    Ok(Weights {
        joints: mesh.points.iter().map(|&p| out_p[p as usize].0).collect(),
        weights: mesh.points.iter().map(|&p| out_p[p as usize].1).collect(),
    })
}

/// The weights of `source` (one entry per vertex) carried to `target` by the closest point of the source's surface
/// (the corners' weights blended by the barycentric weights there, the largest `influences` kept, normalised).
pub fn transfer(target: &Mesh, source: &Mesh, w: &Weights, influences: usize) -> Result<Weights, Error> {
    if w.joints.len() != source.vertex_count() || w.weights.len() != source.vertex_count() {
        return Err(Error::Invalid("die Gewichte passen nicht zu den Ecken der Quelle".into()));
    }
    if !(1..=MAX_INFLUENCES).contains(&influences) {
        return Err(Error::Param(format!("1 bis {} Knochen je Ecke, nicht {}", MAX_INFLUENCES, influences)));
    }
    let tris: Vec<[Vec3; 3]> = (0..source.triangle_count()).map(|t| source.corners(t)).collect();
    if tris.is_empty() {
        return Err(Error::Param("die Quelle hat keine Dreiecke".into()));
    }
    let bvh = Bvh::new(tris);
    let mut joints = Vec::with_capacity(target.vertex_count());
    let mut weights = Vec::with_capacity(target.vertex_count());
    // per point of the target once
    let np = target.point_count();
    let mut done: Vec<Option<([u16; 4], [f64; 4])>> = vec![None; np];
    for (v, &pt) in target.points.iter().enumerate() {
        let r = match done[pt as usize] {
            Some(r) => r,
            None => {
                let Some((t, bary, _)) = bvh.closest(target.positions[v]) else { return Err(Error::Param("die Quelle hat keine Dreiecke".into())) };
                let tri = source.triangle(t as usize);
                let mut list = Vec::with_capacity(12);
                for k in 0..3 {
                    let sv = tri[k] as usize;
                    for i in 0..4 {
                        if w.weights[sv][i] > 0.0 {
                            list.push((w.joints[sv][i] as usize, w.weights[sv][i] * bary[k]));
                        }
                    }
                }
                let r = pack(list, influences, 0.0, w.joints[tri[0] as usize][0] as usize);
                done[pt as usize] = Some(r);
                r
            }
        };
        joints.push(r.0);
        weights.push(r.1);
    }
    Ok(Weights { joints, weights })
}

/// Every vertex bound to bone `bone` alone (a rigid part).
pub fn rigid(mesh: &Mesh, bone: usize) -> Weights {
    let n = mesh.vertex_count();
    Weights { joints: vec![[bone as u16, 0, 0, 0]; n], weights: vec![[1.0, 0.0, 0.0, 0.0]; n] }
}

/// Linear blend skinning: each vertex moved by the weighted sum of its joints' matrices (`mats[b]`: the bone's pose
/// after the inverse of its rest), the normal by their linear parts, normalised.  Err when the counts differ or a
/// joint has no matrix.
pub fn deform(mesh: &Mesh, w: &Weights, mats: &[Affine]) -> Result<Mesh, Error> {
    if w.joints.len() != mesh.vertex_count() {
        return Err(Error::Invalid("die Gewichte passen nicht zu den Ecken".into()));
    }
    let mut out = mesh.clone();
    for v in 0..mesh.vertex_count() {
        let (mut p, mut n) = (Vec3::ZERO, Vec3::ZERO);
        for k in 0..4 {
            let wt = w.weights[v][k];
            if wt == 0.0 {
                continue;
            }
            let Some(m) = mats.get(w.joints[v][k] as usize) else {
                return Err(Error::Invalid(format!("das Gelenk {} hat keine Matrix", w.joints[v][k])));
            };
            p += m.apply(mesh.positions[v]) * wt;
            n += m.apply_vector(mesh.normals[v]) * wt;
        }
        out.positions[v] = p.unsigned_zeros();
        out.normals[v] = n.try_normalize().unwrap_or(mesh.normals[v]).unsigned_zeros();
    }
    Ok(out)
}

/// the distance of a point to a bone's segment (for checks and tools)
pub fn bone_distance(p: Vec3, b: &Bone) -> f64 {
    to_segment(p, b.head, b.tail).0
}

// motion -- (GAME2 quality round 2) the motion check (Bewegungsprüfung): the fit check's sibling for skinned bodies.
// Every figure with a skeleton goes through a set of test poses before anyone looks at pictures; each pose is put on
// the parts exactly as modeltool's pictures and render3d pose them (lib/anim places the bones, geom::skin::deform
// moves the vertices: linear blend skinning with the parts' own weights), and the posed surface is measured against
// the rest pose:
//
//   - verrutscht (drift): a point outside the reach of every turned joint moves away from where the bone it belongs
//     to (its largest weight) carries it: a still region moves although nothing that should move it moves (the torso
//     when the arm rises), with the bones whose weights leak;
//   - folgt nicht (lag): the same for a point of a moved region: it lags behind its bone, the bend lies beside the
//     joint (a finger segment that bends in its middle);
//   - Gewicht fremd (leak, rest): a weight on a bone the point lies far from (farther than the joint reach of that
//     bone: `falloff` times its thickness), or on a bone of another limb;
//   - knickt ein / verdreht (collapse, twist): the cross-section of rings of points around a turned joint, as the area
//     of the polygon of the ring in the plane across the limb (turned halfway, by the ring's weights), against the
//     rest; a twist loses cos²(τ/2) of it at a ring of half weights, linear blend skinning's candy wrapper;
//   - gedehnt (stretch): edges stretched or squashed beyond a ratio; umgeklappt (flip): triangles whose normal turns
//     against where their bones turn it;
//   - durchdringt sich (self): triangles of one skinned surface that cross in the pose and not at rest (the arm into
//     the torso, fingers into each other), with how deep one side goes into the other;
//   - durchdringt (penetrates): the fit check (fit.rs) of the figure's parts in the pose, new or deeper than at rest;
//   - Gelenk daneben (joint, rest): the middle of a joint's blend (where half the weight has gone to the child) lies
//     beside the joint; Knochen daneben (bone, rest): a bone runs outside the limb it moves, or a finger's surface ends
//     far before or after its last bone;
//   - außerhalb des Gelenks (range): a pose of the model or the script turns a hand or finger joint, an elbow or a
//     knee beyond its range (a finger bent backwards).
//
// The test poses (standard_poses): rest; each arm raised forward, sideways and up; the elbow bent 120 degrees; the
// forearm twisted 80; the wrist bent 60; a fist, spread fingers, the thumb across the palm; the head turned and
// nodded; the spine bent forward and twisted; sitting and a stride; and the pose of the model (model.pose, the
// greeting of the style sample).  The script adds its own (model.motion_pose), limits a joint's range
// (model.joint_range: standard poses beyond it are cut to it), lets a region show something up to an amount
// (model.motion_allow) and makes the check a rule of the model (model.expect_motion).  Deterministic: every loop in
// index order, no hashing, no threads, no clock in the result (the time goes to the report's timing).

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use geom::{Affine, Mesh, Vec3};
use script::Position;

use crate::host::{Model, PoseRot, SkelObj};
use crate::motiongeom::{self as mg, DEG, gv, pv};

/// how far a still region may move (metres): the most; thin regions (a finger) a fifth of their thickness
pub const DRIFT: f64 = 0.003;
/// the reach of a turned joint in thicknesses of its limb (the moved bone's): within it everything may move
pub const FALLOFF: f64 = 3.0;
/// the share of a joint's cross-section it may lose
pub const COLLAPSE: f64 = 0.3;
/// how far an edge may stretch (1 + this) or squash (1 / (1 + this))
pub const STRETCH: f64 = 0.5;
/// how deep one side of a surface may go into another in a pose (metres)
pub const SELF_DEPTH: f64 = 0.003;
/// weights below this are not leaks, and a still region that moves by less than this share of what moves the bones
/// it hangs on is no drift (the bone heat leaves about 5 % at 2.3 thicknesses from a joint on a clean limb)
pub const LEAK: f64 = 0.05;
/// a joint's range may be exceeded by this much (degrees)
pub const RANGE_SLACK: f64 = 2.0;

/// the kinds of findings
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Drift,
    Lag,
    Leak,
    Collapse,
    Twist,
    Stretch,
    Flip,
    SelfHit,
    Penetrates,
    Joint,
    Bone,
    Range,
}

pub const KINDS: [Kind; 12] = [Kind::Drift, Kind::Lag, Kind::Leak, Kind::Collapse, Kind::Twist, Kind::Stretch, Kind::Flip, Kind::SelfHit, Kind::Penetrates, Kind::Joint, Kind::Bone, Kind::Range];

/// what a kind's amount is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Metres,
    Share,
    Degrees,
    Count,
}

impl Kind {
    /// the key in the script (model.motion_allow) and in the JSON
    pub fn key(self) -> &'static str {
        match self {
            Kind::Drift => "drift",
            Kind::Lag => "lag",
            Kind::Leak => "leak",
            Kind::Collapse => "collapse",
            Kind::Twist => "twist",
            Kind::Stretch => "stretch",
            Kind::Flip => "flip",
            Kind::SelfHit => "self",
            Kind::Penetrates => "penetrates",
            Kind::Joint => "joint",
            Kind::Bone => "bone",
            Kind::Range => "range",
        }
    }

    /// the German word of the report
    pub fn text(self) -> &'static str {
        match self {
            Kind::Drift => "verrutscht",
            Kind::Lag => "folgt nicht",
            Kind::Leak => "Gewicht fremd",
            Kind::Collapse => "knickt ein",
            Kind::Twist => "verdreht",
            Kind::Stretch => "gedehnt",
            Kind::Flip => "umgeklappt",
            Kind::SelfHit => "durchdringt sich",
            Kind::Penetrates => "durchdringt",
            Kind::Joint => "Gelenk daneben",
            Kind::Bone => "Knochen daneben",
            Kind::Range => "außerhalb des Gelenks",
        }
    }

    pub fn from_key(k: &str) -> Option<Kind> {
        KINDS.iter().copied().find(|x| x.key() == k)
    }

    pub fn bit(self) -> u16 {
        1 << (self as u16)
    }

    pub fn unit(self) -> Unit {
        match self {
            Kind::Drift | Kind::Lag | Kind::SelfHit | Kind::Penetrates | Kind::Joint | Kind::Bone => Unit::Metres,
            Kind::Leak | Kind::Collapse | Kind::Twist | Kind::Stretch => Unit::Share,
            Kind::Range => Unit::Degrees,
            Kind::Flip => Unit::Count,
        }
    }

    /// found at rest (from the weights alone), not in a pose (the sheet asks; the browser's build draws none)
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub fn at_rest(self) -> bool {
        matches!(self, Kind::Leak | Kind::Joint | Kind::Bone)
    }
}

// ---------------------------------------------------------------- what the script states

/// model.expect_motion: the check is a rule of the model, with these tolerances (poses: only these, `*` wildcards)
#[derive(Clone, Debug, PartialEq)]
pub struct Expect {
    pub drift: f64,
    pub falloff: f64,
    pub collapse: f64,
    pub stretch: f64,
    pub poses: Vec<String>,
    pub at: Position,
}

/// model.motion_pose: a test pose of the model's own (model.pose's form)
#[derive(Clone, Debug, PartialEq)]
pub struct OwnPose {
    pub name: String,
    pub skel: usize,
    pub rot: Vec<(usize, PoseRot)>,
    pub root: Vec3,
    pub at: Position,
}

/// model.joint_range: the most these joints bend toward their front, back, sideways and twist (degrees; NaN: as by
/// default)
#[derive(Clone, Debug, PartialEq)]
pub struct RangeRule {
    pub bones: Vec<String>,
    pub bend: f64,
    pub back: f64,
    pub side: f64,
    pub twist: f64,
    pub at: Position,
}

/// model.motion_allow: the regions of these bones may show these kinds (bits) up to `amount` (infinite: any)
#[derive(Clone, Debug, PartialEq)]
pub struct Allow {
    pub bones: Vec<String>,
    pub kinds: u16,
    pub amount: f64,
    pub at: Position,
}

/// what the script says about the motion of its figures
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rules {
    pub expect: Option<Expect>,
    pub poses: Vec<OwnPose>,
    pub ranges: Vec<RangeRule>,
    pub allows: Vec<Allow>,
}

impl Rules {
    /// these and the rules of another script (--regeln) together
    pub fn with(&self, extra: &Rules) -> Rules {
        let mut r = self.clone();
        r.ranges.extend(extra.ranges.iter().cloned());
        r.allows.extend(extra.allows.iter().cloned());
        if r.expect.is_none() {
            r.expect = extra.expect.clone();
        }
        r
    }
}

/// the tolerances of a run
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub drift: f64,
    pub falloff: f64,
    pub collapse: f64,
    pub stretch: f64,
    pub self_depth: f64,
    pub leak: f64,
    /// the poses to run (`*` wildcards; empty: all)
    pub poses: Vec<String>,
}

impl Options {
    /// the script's (model.expect_motion) or the defaults; `filter` (--posen) narrows the poses
    pub fn of(rules: &Rules, filter: &[String]) -> Options {
        let mut o = Options { drift: DRIFT, falloff: FALLOFF, collapse: COLLAPSE, stretch: STRETCH, self_depth: SELF_DEPTH, leak: LEAK, poses: Vec::new() };
        if let Some(e) = &rules.expect {
            o.drift = e.drift;
            o.falloff = e.falloff;
            o.collapse = e.collapse;
            o.stretch = e.stretch;
            o.poses = e.poses.clone();
        }
        if !filter.is_empty() {
            o.poses = filter.to_vec();
        }
        o
    }

    pub fn wants(&self, pose: &str) -> bool {
        pose == "rest" || self.poses.is_empty() || self.poses.iter().any(|p| crate::fit::glob(p, pose))
    }
}

// ---------------------------------------------------------------- the body

/// A skinned body: the parts of one skeleton, their points (welded within each model.surface, as the weights were
/// computed), weights, triangles; the bones in the world and in the figure's frame, each bone's thickness.
pub struct Body {
    pub skel: usize,
    pub obj: SkelObj,
    pub sk: anim::Skeleton,
    pub names: Vec<String>,
    pub parent: Vec<Option<usize>>,
    pub deform: Vec<bool>,
    /// rest, in the world and in the figure's frame
    pub head: Vec<Vec3>,
    /// read only by the sheet, which the web build leaves out
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub tail: Vec<Vec3>,
    pub lhead: Vec<Vec3>,
    pub ltail: Vec<Vec3>,
    /// the median distance of a bone's points to its segment (its parent's when it has none)
    pub radius: Vec<f64>,
    /// the model's parts on this skeleton, in order
    pub parts: Vec<u32>,
    /// per point: where (world, figure's frame), the part, the weights, the bone of the largest weight
    pub pos: Vec<Vec3>,
    pub lpos: Vec<Vec3>,
    pub part_of: Vec<u32>,
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f64; 4]>,
    pub owner: Vec<u32>,
    /// per point: the bones it sees among its nearest (up to four within twice the nearest's distance), nearest first
    pub seen: Vec<Vec<(u32, f64)>>,
    /// per point: its surface, and whether its weights come from the bone heat (not carried from other parts, not
    /// one bone)
    pub surface_of: Vec<u32>,
    pub heat: Vec<bool>,
    pub surfaces: usize,
    /// triangles over the points, their part, their surface (a model.surface or a part alone), their owner (that of
    /// the first corner)
    pub tris: Vec<[u32; 3]>,
    pub tri_part: Vec<u32>,
    pub tri_surface: Vec<u32>,
    /// the edges (ascending point pairs) and their rest lengths
    pub edges: Vec<(u32, u32)>,
    pub edge_len: Vec<f64>,
    /// per point its neighbours over the edges: nbr[nbr_at[v] .. nbr_at[v + 1]]
    pub nbr_at: Vec<u32>,
    pub nbr: Vec<u32>,
    /// per body part (as `parts`): its vertices' points
    pub vpoint: Vec<Vec<u32>>,
    /// the figure's frame from the world
    pub back: Affine,
}

impl Body {
    /// the body of the model's skeleton `k`; None when no part is skinned to it
    pub fn new(model: &Model, k: usize) -> Option<Body> {
        let obj = model.skeletons[k].clone();
        let sk = crate::skinning::anim_skeleton(&obj).ok()?;
        let parts: Vec<u32> = (0..model.parts.len()).filter(|&i| model.parts[i].skin.as_ref().is_some_and(|s| s.skel == k)).map(|i| i as u32).collect();
        if parts.is_empty() {
            return None;
        }
        let world = obj.world();
        let nb = world.bones.len();
        let body_index = |p: usize| parts.iter().position(|&q| q as usize == p);
        // the parts whose weights come from the bone heat
        let mut heat_part = vec![false; model.parts.len()];
        for r in model.skins.iter().filter(|r| r.skel == k && matches!(r.mode, crate::host::SkinMode::Heat(_))) {
            for i in crate::host::parts_named(&model.parts, &r.parts).unwrap_or_default() {
                heat_part[i] = true;
            }
        }
        // the surfaces: each model.surface's parts on this skeleton together, every other part alone; by their first
        // part
        let mut group_of = vec![usize::MAX; parts.len()];
        let mut groups: Vec<Vec<usize>> = Vec::new();
        for names in &model.surfaces {
            let ids: Vec<usize> = (0..parts.len()).filter(|&i| names.contains(&model.parts[parts[i] as usize].name) && group_of[i] == usize::MAX).collect();
            if ids.is_empty() {
                continue;
            }
            for &i in &ids {
                group_of[i] = groups.len();
            }
            groups.push(ids);
        }
        let mut order: Vec<Vec<usize>> = Vec::new();
        let mut done = vec![false; groups.len()];
        for i in 0..parts.len() {
            match group_of[i] {
                usize::MAX => order.push(vec![i]),
                g if !done[g] => {
                    done[g] = true;
                    order.push(groups[g].clone());
                }
                _ => {}
            }
        }
        let mut b = Body {
            skel: k,
            sk,
            names: world.bones.iter().map(|x| x.name.clone()).collect(),
            parent: world.bones.iter().map(|x| x.parent).collect(),
            deform: world.bones.iter().map(|x| x.deform).collect(),
            head: world.bones.iter().map(|x| x.head).collect(),
            tail: world.bones.iter().map(|x| x.tail).collect(),
            lhead: obj.local.bones.iter().map(|x| x.head).collect(),
            ltail: obj.local.bones.iter().map(|x| x.tail).collect(),
            radius: vec![0.0; nb],
            parts: parts.clone(),
            pos: Vec::new(),
            lpos: Vec::new(),
            part_of: Vec::new(),
            joints: Vec::new(),
            weights: Vec::new(),
            owner: Vec::new(),
            seen: Vec::new(),
            surface_of: Vec::new(),
            heat: Vec::new(),
            surfaces: order.len(),
            tris: Vec::new(),
            tri_part: Vec::new(),
            tri_surface: Vec::new(),
            edges: Vec::new(),
            edge_len: Vec::new(),
            nbr_at: Vec::new(),
            nbr: Vec::new(),
            vpoint: vec![Vec::new(); parts.len()],
            back: crate::skinning::rigid_inverse(&obj.place),
            obj,
        };
        for (si, group) in order.iter().enumerate() {
            let refs: Vec<&Mesh> = group.iter().map(|&i| &model.parts[parts[i] as usize].mesh).collect();
            let Ok(merged) = Mesh::merge(&refs) else { continue };
            let merged = if group.len() > 1 { merged.weld(0.0) } else { merged };
            let base = b.pos.len() as u32;
            let np = merged.point_count();
            let mut seen = vec![false; np];
            b.pos.resize(base as usize + np, Vec3::ZERO);
            b.part_of.resize(base as usize + np, 0);
            b.joints.resize(base as usize + np, [0; 4]);
            b.weights.resize(base as usize + np, [0.0; 4]);
            b.surface_of.resize(base as usize + np, si as u32);
            b.heat.resize(base as usize + np, false);
            let mut vpart: Vec<u32> = Vec::with_capacity(merged.vertex_count());
            let mut off = 0usize;
            for &i in group {
                let p = parts[i] as usize;
                let part = &model.parts[p];
                let Some(ps) = &part.skin else { continue };
                let n = part.mesh.vertex_count();
                let bi = body_index(p).unwrap_or(0);
                b.vpoint[bi] = Vec::with_capacity(n);
                for v in 0..n {
                    let pt = merged.points[off + v] as usize;
                    if !seen[pt] {
                        seen[pt] = true;
                        b.pos[base as usize + pt] = merged.positions[off + v];
                        b.part_of[base as usize + pt] = p as u32;
                        b.joints[base as usize + pt] = ps.weights.joints[v];
                        b.weights[base as usize + pt] = ps.weights.weights[v];
                        b.heat[base as usize + pt] = heat_part[p];
                    }
                    b.vpoint[bi].push(base + pt as u32);
                    vpart.push(p as u32);
                }
                off += n;
            }
            for t in 0..merged.triangle_count() {
                let c = merged.triangle(t);
                let q = [merged.points[c[0] as usize], merged.points[c[1] as usize], merged.points[c[2] as usize]];
                if q[0] == q[1] || q[1] == q[2] || q[0] == q[2] {
                    continue;
                }
                b.tris.push([base + q[0], base + q[1], base + q[2]]);
                b.tri_part.push(vpart[c[0] as usize]);
                b.tri_surface.push(si as u32);
            }
        }
        b.lpos = b.pos.iter().map(|&p| b.back.apply(p)).collect();
        let (owner, seen) = owners(&b);
        b.owner = owner;
        b.seen = seen;
        // each bone's thickness
        let mut dists: Vec<Vec<f64>> = vec![Vec::new(); nb];
        for v in 0..b.pos.len() {
            let o = b.owner[v] as usize;
            if o < nb {
                dists[o].push(mg::seg_dist(b.lpos[v], b.lhead[o], b.ltail[o]).0);
            }
        }
        for j in 0..nb {
            b.radius[j] = mg::median(&mut dists[j]);
        }
        for j in 0..nb {
            if !(b.radius[j] > 0.0) {
                b.radius[j] = b.parent[j].map_or(0.01, |p| b.radius[p]).max(0.001);
            }
        }
        // the edges
        let mut edges: Vec<(u32, u32)> = Vec::with_capacity(b.tris.len() * 3);
        for t in &b.tris {
            for k in 0..3 {
                let (x, y) = (t[k], t[(k + 1) % 3]);
                edges.push((x.min(y), x.max(y)));
            }
        }
        edges.sort_unstable();
        edges.dedup();
        b.edge_len = edges.iter().map(|&(x, y)| (b.pos[x as usize] - b.pos[y as usize]).length()).collect();
        let mut count = vec![0u32; b.pos.len() + 1];
        for &(x, y) in &edges {
            count[x as usize + 1] += 1;
            count[y as usize + 1] += 1;
        }
        for v in 0..b.pos.len() {
            count[v + 1] += count[v];
        }
        let mut fill = count.clone();
        let mut nbr = vec![0u32; count[b.pos.len()] as usize];
        for &(x, y) in &edges {
            nbr[fill[x as usize] as usize] = y;
            fill[x as usize] += 1;
            nbr[fill[y as usize] as usize] = x;
            fill[y as usize] += 1;
        }
        b.nbr_at = count;
        b.nbr = nbr;
        b.edges = edges;
        Some(b)
    }

    pub fn find(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n == name)
    }

    /// a bone's direction at rest in the figure's frame
    pub fn ldir(&self, b: usize) -> Vec3 {
        (self.ltail[b] - self.lhead[b]).normalize_or_zero()
    }

    /// whether `x` is `b` or below it
    pub fn below(&self, x: usize, b: usize) -> bool {
        let mut c = Some(x);
        while let Some(i) = c {
            if i == b {
                return true;
            }
            c = self.parent[i];
        }
        false
    }

    /// the steps between two bones in the tree
    pub fn steps(&self, a: usize, b: usize) -> usize {
        let chain = |x: usize| {
            let mut v = vec![x];
            let mut c = self.parent[x];
            while let Some(i) = c {
                v.push(i);
                c = self.parent[i];
            }
            v
        };
        let (ca, cb) = (chain(a), chain(b));
        for (i, x) in ca.iter().enumerate() {
            if let Some(j) = cb.iter().position(|y| y == x) {
                return i + j;
            }
        }
        ca.len() + cb.len()
    }

    /// the weight of a point on `b` and the bones below it
    pub fn weight_below(&self, v: usize, b: usize) -> f64 {
        let mut s = 0.0;
        for k in 0..4 {
            let w = self.weights[v][k];
            if w > 0.0 && self.below(self.joints[v][k] as usize, b) {
                s += w;
            }
        }
        s
    }

    /// the side of a bone: +1 at +x of the figure (its left), -1 at -x
    fn side(&self, b: usize) -> f64 {
        if self.lhead[b].x >= 0.0 { 1.0 } else { -1.0 }
    }

    /// the palm's normal of the hand `hand` in the figure's frame (the side its fingers close to): across the hand
    /// from its back to its palm, by where the thumb sits (a hand that hangs with the thumb in front has its palm to
    /// the thigh)
    pub fn palm(&self, hand: usize, thumb: usize) -> Vec3 {
        let u = self.ldir(hand);
        let t = self.lhead[thumb] - self.lhead[hand];
        let tp = t - u * t.dot(u);
        u.cross(tp).normalize_or_zero() * self.side(hand)
    }
}

/// The region of every point, from where it lies, not from the weights under test (in the figure's frame, so it does
/// not depend on how the figure stands in the world): a point bound to one bone (a cap, an eye) belongs to it; any other to the nearest bone it sees (the segment from the point to the closest point of
/// the bone crosses none of the body's triangles), as the bone heat chooses its sources; when it sees none (a button
/// on the waistcoat sees every bone through the body), to its largest weight.
#[allow(clippy::type_complexity)]
fn owners(b: &Body) -> (Vec<u32>, Vec<Vec<(u32, f64)>>) {
    let meshes = surface_meshes(b, &b.lpos);
    // per surface the bones its weights use (a head skinned to head, neck and jaw alone does not take the eyes)
    let nb = b.names.len();
    let mut used = vec![vec![false; nb]; b.surfaces];
    for v in 0..b.pos.len() {
        for k in 0..4 {
            if b.weights[v][k] > 0.0 {
                used[b.surface_of[v] as usize][b.joints[v][k] as usize] = true;
            }
        }
    }
    let deforming: Vec<usize> = (0..nb).filter(|&j| b.deform[j]).collect();
    let mut out = Vec::with_capacity(b.pos.len());
    let mut seen_all: Vec<Vec<(u32, f64)>> = Vec::with_capacity(b.pos.len());
    let mut cand: Vec<(f64, usize, Vec3)> = Vec::with_capacity(deforming.len());
    for v in 0..b.pos.len() {
        // (a part bound to one bone, or one that took its weights from others: its largest weight)
        if b.weights[v][0] >= 0.999 || !b.heat[v] || deforming.is_empty() {
            out.push(b.joints[v][0] as u32);
            seen_all.push(Vec::new());
            continue;
        }
        let p = b.lpos[v];
        cand.clear();
        for &j in deforming.iter().filter(|&&j| used[b.surface_of[v] as usize][j]) {
            let (d, t) = mg::seg_dist(p, b.lhead[j], b.ltail[j]);
            cand.push((d, j, b.lhead[j] + (b.ltail[j] - b.lhead[j]) * t));
        }
        cand.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
        if cand.is_empty() {
            out.push(b.joints[v][0] as u32);
            seen_all.push(Vec::new());
            continue;
        }
        let mesh = &meshes[b.surface_of[v] as usize];
        let near = cand[0].0;
        let mut found = None;
        let mut seen: Vec<(u32, f64)> = Vec::new();
        // the nearest bone it sees, if not much farther than the nearest of all (a bone that lies outside its own
        // limb, as the thumb's of the style sample, is hidden from the limb's points: then its largest weight)
        for &(d, j, q) in cand.iter().take(8) {
            if d > 2.0 * near + 1e-9 || seen.len() >= 4 {
                break;
            }
            // (the first 0.1 mm skipped: the triangles at the point itself)
            if d <= 2e-4 || mesh.ray_hit(p + (q - p) * (1e-4 / d), (q - p) * (1.0 / d), d - 1e-4).is_none() {
                if found.is_none() && d <= 1.6 * near + 1e-9 {
                    found = Some(j as u32);
                }
                seen.push((j as u32, d));
            }
        }
        out.push(found.unwrap_or(b.joints[v][0] as u32));
        seen_all.push(seen);
    }
    (out, seen_all)
}

/// The points in the reach of the joints a pose turns: within `falloff` thicknesses of the turned bone's head, or
/// between its two sides (a bone of the other side seen at most 1.25 times as far as the point's own: the root of
/// a limb, a shoulder blade between arm and torso).  Their place in the pose is the joint's business (collapse,
/// self), not a drift.
pub fn reach(b: &Body, moved: &[usize], falloff: f64) -> Vec<bool> {
    let zones: Vec<(usize, Vec3, f64)> = moved.iter().map(|&m| (m, b.lhead[m], falloff * b.radius[m])).collect();
    (0..b.pos.len())
        .map(|v| {
            let p = b.lpos[v];
            if zones.iter().any(|(_, c, r)| (p - *c).length_sq() < r * r) {
                return true;
            }
            let o = b.owner[v] as usize;
            let Some(own) = b.seen[v].iter().find(|x| x.0 as usize == o).map(|x| x.1) else { return false };
            zones.iter().any(|&(m, _, _)| {
                let side = b.below(o, m);
                b.seen[v].iter().any(|x| b.below(x.0 as usize, m) != side && x.1 <= 1.25 * own)
            })
        })
        .collect()
}

/// the body's surfaces (model.surface's, each other part alone) as trees of their triangles over the points `pts`
pub fn surface_meshes(b: &Body, pts: &[Vec3]) -> Vec<crate::fitgeom::Mesh3> {
    let mut tris: Vec<Vec<crate::fitgeom::Tri>> = vec![Vec::new(); b.surfaces];
    for (t, tri) in b.tris.iter().enumerate() {
        tris[b.tri_surface[t] as usize].push([pts[tri[0] as usize], pts[tri[1] as usize], pts[tri[2] as usize]]);
    }
    tris.into_iter().map(crate::fitgeom::Mesh3::new).collect()
}

// ---------------------------------------------------------------- poses

/// where a test pose comes from
#[derive(Clone, Debug, PartialEq)]
pub enum Origin {
    Standard,
    /// model.pose
    Model,
    /// model.motion_pose
    Own(Position),
}

/// a test pose of one body
#[derive(Clone, Debug)]
pub struct PoseInfo {
    pub name: String,
    pub title: String,
    pub body: usize,
    pub origin: Origin,
    pub pose: anim::Pose,
    /// the bones it turns against their parent (more than 0.05 degrees)
    pub moved: Vec<usize>,
    /// bones whose turn a joint range cut
    pub limited: Vec<usize>,
}

/// a bone's part of a standard pose: a local turn (relative to the parent, about an axis of the figure's frame), or a
/// direction in the figure's frame (whatever its parents do) and a twist about it
#[derive(Clone, Copy, Debug)]
enum Spec {
    Local(anim::Quat),
    Aim(Vec3, f64),
}

/// lib/anim's pose of a standard pose's specification
fn build(body: &Body, spec: &[(usize, Spec)]) -> anim::Pose {
    let mut pose = body.sk.rest_pose();
    let n = body.names.len();
    let mut world = vec![anim::Quat::IDENTITY; n];
    for b in 0..n {
        let parent = body.parent[b].map_or(anim::Quat::IDENTITY, |p| world[p]);
        let local = match spec.iter().find(|s| s.0 == b).map(|s| s.1) {
            Some(Spec::Local(q)) => q,
            Some(Spec::Aim(dir, tw)) => {
                let rest = pv(body.ldir(b));
                let to = pv(dir.normalize_or_zero());
                let arc = anim::Quat::from_rotation_arc(rest, to);
                let twq = anim::Quat::from_axis_angle(to, tw / DEG);
                parent.conjugate().mul(twq.mul(arc))
            }
            None => anim::Quat::IDENTITY,
        };
        pose.local[b].rot = local;
        world[b] = parent.mul(local);
    }
    pose
}

/// the turn of `deg` about `axis` (figure's frame)
fn turn(axis: Vec3, deg: f64) -> Spec {
    Spec::Local(anim::Quat::from_axis_angle(pv(axis.normalize_or_zero()), deg / DEG))
}

/// bone b bent by `deg` toward the direction `toward` (about the axis across both)
fn bend(body: &Body, b: usize, toward: Vec3, deg: f64) -> Spec {
    let u = body.ldir(b);
    let tp = toward - u * toward.dot(u);
    turn(u.cross(tp), deg)
}

/// the standard poses a humanoid figure must pass: (name, title, the specification or the bone it lacks)
#[allow(clippy::type_complexity)]
fn standard(body: &Body) -> Vec<(String, String, Result<Vec<(usize, Spec)>, String>)> {
    let mut out: Vec<(String, String, Result<Vec<(usize, Spec)>, String>)> = Vec::new();
    let up = Vec3::new(0.0, 1.0, 0.0);
    let fwd = Vec3::new(0.0, 0.0, 1.0);
    let x = Vec3::new(1.0, 0.0, 0.0);
    out.push((String::from("rest"), String::from("Ruhe"), Ok(Vec::new())));
    for (sfx, side, word) in [("_l", 1.0, "linker"), ("_r", -1.0, "rechter")] {
        let need = |names: &[&str]| -> Result<Vec<usize>, String> {
            let mut v = Vec::new();
            for n in names {
                let full = format!("{}{}", n, sfx);
                match body.find(&full) {
                    Some(i) => v.push(i),
                    None => return Err(full),
                }
            }
            Ok(v)
        };
        let fem = |w: &str| String::from(match w {
            "linker" => "linkes",
            _ => "rechtes",
        });
        let s = |x: f64, y: f64, z: f64| Vec3::new(side * x, y, z);
        out.push((format!("arm_forward{sfx}"), format!("{word} Arm nach vorn gehoben (90°)"), need(&["upperarm"]).map(|b| vec![(b[0], Spec::Aim(fwd, 0.0))])));
        out.push((format!("arm_side{sfx}"), format!("{word} Arm zur Seite gehoben (90°)"), need(&["upperarm"]).map(|b| vec![(b[0], Spec::Aim(s(1.0, 0.0, 0.0), 0.0))])));
        out.push((format!("arm_up{sfx}"), format!("{word} Arm nach oben, die Schulter 20° gehoben"), need(&["clavicle", "upperarm"]).map(|b| vec![(b[0], bend(body, b[0], up, 20.0)), (b[1], Spec::Aim(s(0.25, 1.0, 0.0), 0.0))])));
        out.push((format!("elbow{sfx}"), format!("{word} Ellbogen 120° gebeugt"), need(&["forearm"]).map(|b| vec![(b[0], bend(body, b[0], fwd, 120.0))])));
        out.push((format!("forearm_twist{sfx}"), format!("{word} Unterarm 80° gedreht"), need(&["forearm"]).map(|b| vec![(b[0], turn(body.ldir(b[0]), side * 80.0))])));
        let hand = need(&["hand", "thumb_01"]);
        let palm = hand.as_ref().map(|h| body.palm(h[0], h[1])).unwrap_or(Vec3::ZERO);
        out.push((format!("wrist{sfx}"), format!("{} Handgelenk 60° zur Handfläche gebeugt", fem(word)), need(&["hand", "thumb_01"]).map(|b| vec![(b[0], bend(body, b[0], palm, 60.0))])));
        let fingers = ["index", "middle", "ring", "pinky"];
        let fist = || -> Result<Vec<(usize, Spec)>, String> {
            need(&["hand", "thumb_01"])?;
            let mut v = Vec::new();
            for f in fingers {
                let b = need(&[&format!("{f}_01"), &format!("{f}_02"), &format!("{f}_03")])?;
                for (k, deg) in [80.0, 90.0, 60.0].iter().enumerate() {
                    v.push((b[k], bend(body, b[k], palm, *deg)));
                }
            }
            let t = need(&["thumb_01", "thumb_02", "thumb_03"])?;
            for (k, deg) in [20.0, 30.0, 25.0].iter().enumerate() {
                v.push((t[k], bend(body, t[k], palm, *deg)));
            }
            Ok(v)
        };
        out.push((format!("fist{sfx}"), format!("{} Faust", if side > 0.0 { "linke" } else { "rechte" }), fist()));
        let spread = || -> Result<Vec<(usize, Spec)>, String> {
            let m = need(&["middle_01", "index_01", "thumb_01"])?;
            let mut v = Vec::new();
            for (f, deg) in [("index", 15.0), ("ring", 12.0), ("pinky", 22.0)] {
                let b = need(&[&format!("{f}_01")])?[0];
                let u = body.ldir(b);
                let lat = body.lhead[b] - body.lhead[m[0]];
                let lat = lat - u * lat.dot(u) - palm * lat.dot(palm);
                v.push((b, bend(body, b, lat, deg)));
            }
            let u = body.ldir(m[2]);
            let lat = body.lhead[m[2]] - body.lhead[m[1]];
            let lat = lat - u * lat.dot(u);
            v.push((m[2], bend(body, m[2], lat, 25.0)));
            Ok(v)
        };
        out.push((format!("spread{sfx}"), format!("{} Finger gespreizt", if side > 0.0 { "linke" } else { "rechte" }), spread()));
        let across = || -> Result<Vec<(usize, Spec)>, String> {
            let t = need(&["thumb_01", "thumb_02", "thumb_03", "pinky_01"])?;
            let target = body.lhead[t[3]] + palm * 0.012 - body.lhead[t[0]];
            Ok(vec![(t[0], Spec::Aim(target, 0.0)), (t[1], bend(body, t[1], palm, 25.0)), (t[2], bend(body, t[2], palm, 20.0))])
        };
        out.push((format!("thumb_across{sfx}"), format!("{word} Daumen über die Handfläche"), across()));
    }
    let need = |names: &[&str]| -> Result<Vec<usize>, String> {
        let mut v = Vec::new();
        for n in names {
            match body.find(n) {
                Some(i) => v.push(i),
                None => return Err(String::from(*n)),
            }
        }
        Ok(v)
    };
    out.push((String::from("head_turn"), String::from("Kopf 60° nach links gedreht"), need(&["neck", "head"]).map(|b| vec![(b[0], turn(up, 20.0)), (b[1], turn(up, 40.0))])));
    out.push((String::from("head_nod"), String::from("Kopf 40° nach vorn genickt"), need(&["neck", "head"]).map(|b| vec![(b[0], turn(x, 15.0)), (b[1], turn(x, 25.0))])));
    out.push((String::from("spine_bend"), String::from("Rumpf 60° vorgebeugt"), need(&["spine_01", "spine_02", "spine_03"]).map(|b| b.iter().map(|&i| (i, turn(x, 20.0))).collect())));
    out.push((String::from("spine_twist"), String::from("Rumpf 45° gedreht"), need(&["spine_01", "spine_02", "spine_03"]).map(|b| b.iter().map(|&i| (i, turn(up, 15.0))).collect())));
    out.push((
        String::from("sit"),
        String::from("Sitzen: Hüfte und Knie 90° gebeugt"),
        need(&["thigh_l", "calf_l", "foot_l", "thigh_r", "calf_r", "foot_r"]).map(|b| {
            let mut v = Vec::new();
            for k in [0, 3] {
                v.push((b[k], Spec::Aim(Vec3::new(0.0, -0.08, 1.0), 0.0)));
                v.push((b[k + 1], Spec::Aim(Vec3::new(0.0, -1.0, 0.0), 0.0)));
                v.push((b[k + 2], Spec::Aim(body.ldir(b[k + 2]), 0.0)));
            }
            v
        }),
    ));
    out.push((
        String::from("stride"),
        String::from("Schritt: das linke Bein 30° vorn, das rechte 15° hinten, Knie 45° gebeugt"),
        need(&["thigh_l", "calf_l", "thigh_r", "calf_r", "foot_r", "toe_r"]).map(|b| {
            vec![
                (b[0], Spec::Aim(Vec3::new(0.0, -0.866, 0.5), 0.0)),
                (b[1], Spec::Aim(Vec3::new(0.0, -1.0, 0.08), 0.0)),
                (b[2], Spec::Aim(Vec3::new(0.0, -0.966, -0.259), 0.0)),
                (b[3], Spec::Aim(Vec3::new(0.0, -0.643, -0.766), 0.0)),
                (b[4], bend(body, b[4], Vec3::new(0.0, -1.0, 0.0), 25.0)),
                (b[5], bend(body, b[5], up, 30.0)),
            ]
        }),
    ));
    out
}

/// what a joint bends toward (figure's frame) and its range by default: (front, bend, back, side, twist) in degrees
pub fn default_range(body: &Body, b: usize) -> Option<(Vec3, f64, f64, f64, f64)> {
    let name = body.names[b].as_str();
    let (stem, sfx) = name.rsplit_once('_').filter(|(_, s)| *s == "l" || *s == "r")?;
    let palm = || -> Option<Vec3> {
        let hand = body.find(&format!("hand_{sfx}"))?;
        let thumb = body.find(&format!("thumb_01_{sfx}"))?;
        Some(body.palm(hand, thumb))
    };
    let r = match stem {
        "index_01" | "middle_01" | "ring_01" | "pinky_01" => (palm()?, 100.0, 30.0, 25.0, 15.0),
        "index_02" | "middle_02" | "ring_02" | "pinky_02" => (palm()?, 110.0, 10.0, 10.0, 10.0),
        "index_03" | "middle_03" | "ring_03" | "pinky_03" => (palm()?, 90.0, 20.0, 10.0, 10.0),
        "thumb_01" => (palm()?, 60.0, 45.0, 60.0, 45.0),
        "thumb_02" => (palm()?, 70.0, 20.0, 20.0, 20.0),
        "thumb_03" => (palm()?, 90.0, 30.0, 15.0, 15.0),
        "hand" => (palm()?, 80.0, 70.0, 35.0, 30.0),
        "forearm" => (Vec3::new(0.0, 0.0, 1.0), 150.0, 10.0, 15.0, 90.0),
        "calf" => (Vec3::new(0.0, 0.0, -1.0), 150.0, 10.0, 10.0, 30.0),
        _ => return None,
    };
    Some(r)
}

/// a joint's range: the default with the script's rules over it (the last rule naming the bone wins per value);
/// (front, bend, back, side, twist, the rule)
pub fn range_of(body: &Body, rules: &Rules, b: usize) -> Option<(Option<Vec3>, [f64; 4], Option<Position>)> {
    let def = default_range(body, b);
    let mut lim = def.map_or([f64::INFINITY; 4], |d| [d.1, d.2, d.3, d.4]);
    let mut at = None;
    for r in &rules.ranges {
        if r.bones.iter().any(|p| crate::fit::glob(p, &body.names[b])) {
            for (k, v) in [r.bend, r.back, r.side, r.twist].iter().enumerate() {
                if !v.is_nan() {
                    lim[k] = *v;
                }
            }
            at = Some(r.at.clone());
        }
    }
    if def.is_none() && at.is_none() {
        return None;
    }
    Some((def.map(|d| d.0), lim, at))
}

/// a local turn split into bend toward the front (negative: back), sideways and twist about the bone (degrees)
pub fn split_turn(body: &Body, b: usize, q: anim::Quat, front: Option<Vec3>) -> (f64, f64, f64) {
    let u = body.ldir(b);
    let tw = mg::twist_deg(q, u);
    let up = gv(q.rotate(pv(u)));
    let Some(f) = front else {
        return (mg::swing_deg(q, u), 0.0, tw);
    };
    let fp = (f - u * f.dot(u)).normalize_or_zero();
    let side = u.cross(fp);
    // (the bend in the plane of the bone and its front, the side as the angle out of that plane: both right for a
    // bend beyond 90 degrees)
    let s = up.dot(side).clamp(-1.0, 1.0);
    let bend = geom::math::atan2(up.dot(fp), up.dot(u)) * DEG;
    let sideways = geom::math::atan2(s, geom::math::sqrt(1.0 - s * s)) * DEG;
    (bend, sideways, tw)
}

/// a standard pose cut to the joints' ranges of the script (model.joint_range): the bones it cut
fn limit(body: &Body, rules: &Rules, pose: &mut anim::Pose) -> Vec<usize> {
    let mut cut = Vec::new();
    if rules.ranges.is_empty() {
        return cut;
    }
    for b in 0..body.names.len() {
        if !rules.ranges.iter().any(|r| r.bones.iter().any(|p| crate::fit::glob(p, &body.names[b]))) {
            continue;
        }
        let Some((front, lim, _)) = range_of(body, rules, b) else { continue };
        let q = pose.local[b].rot;
        let u = body.ldir(b);
        let tw = mg::twist_deg(q, u);
        let qt = anim::Quat::from_axis_angle(pv(u), tw / DEG);
        let qs = q.mul(qt.conjugate());
        let sw = mg::quat_deg(qs);
        let (bend, _, _) = split_turn(body, b, qs, front);
        let max_sw = if front.is_some() && bend < 0.0 { lim[1] } else { lim[0] };
        let mut changed = false;
        let qs2 = if sw > max_sw + 1e-9 {
            changed = true;
            anim::slerp(anim::Quat::IDENTITY, qs, (max_sw / sw).max(0.0))
        } else {
            qs
        };
        let qt2 = if geom::math::abs(tw) > lim[3] + 1e-9 {
            changed = true;
            anim::Quat::from_axis_angle(pv(u), tw.signum() * lim[3] / DEG)
        } else {
            qt
        };
        if changed {
            pose.local[b].rot = qs2.mul(qt2).normalize();
            cut.push(b);
        }
    }
    cut
}

/// the bones a pose turns against their parent
fn moved_of(pose: &anim::Pose) -> Vec<usize> {
    (0..pose.local.len()).filter(|&b| mg::quat_deg(pose.local[b].rot) > 0.05).collect()
}

/// the test poses of a body: the standard ones it has the bones for, the model's pose, the script's own; the poses a
/// body lacks bones for go to `skipped` (name, bone)
pub fn poses_for(model: &Model, rules: &Rules, body: &Body, bi: usize, opt: &Options, skipped: &mut Vec<(String, String)>) -> Vec<PoseInfo> {
    let mut out = Vec::new();
    for (name, title, spec) in standard(body) {
        if !opt.wants(&name) {
            continue;
        }
        match spec {
            Ok(s) => {
                let mut pose = build(body, &s);
                let limited = limit(body, rules, &mut pose);
                let moved = moved_of(&pose);
                out.push(PoseInfo { name, title, body: bi, origin: Origin::Standard, pose, moved, limited });
            }
            Err(bone) => skipped.push((name, bone)),
        }
    }
    if model.poses.iter().any(|p| p.skel == body.skel) && opt.wants("modell") {
        let pose = crate::skinning::pose_of(model, body.skel, &body.sk);
        let moved = moved_of(&pose);
        out.push(PoseInfo { name: String::from("modell"), title: String::from("die Pose des Modells (model.pose)"), body: bi, origin: Origin::Model, pose, moved, limited: Vec::new() });
    }
    for p in rules.poses.iter().filter(|p| p.skel == body.skel) {
        if !opt.wants(&p.name) {
            continue;
        }
        let pose = crate::skinning::pose_from(&body.obj.local.bones, &p.rot, p.root, &body.sk);
        let moved = moved_of(&pose);
        // (the script's place without its folders: the title goes into a caption)
        let at = crate::host::place(&p.at);
        let at = at.rsplit(['/', '\\']).next().map_or(at.clone(), String::from);
        out.push(PoseInfo { name: p.name.clone(), title: format!("eigene Pose ({})", at), body: bi, origin: Origin::Own(p.at.clone()), pose, moved, limited: Vec::new() });
    }
    out
}

/// a body in a pose: the skin matrices (world), the bones as lib/anim places them (figure's frame), the points (world
/// and figure's frame) of the parts as geom::skin::deform moves them
pub struct PoseState {
    pub mats: Vec<Affine>,
    pub tf: Vec<anim::Transform>,
    pub pts: Vec<Vec3>,
    pub lpts: Vec<Vec3>,
}

pub fn pose_state(model: &Model, body: &Body, pose: &anim::Pose) -> PoseState {
    let mut tf = Vec::new();
    body.sk.model(pose, &mut tf);
    let mats = crate::skinning::matrices_of(&body.obj, &tf);
    let mut pts = body.pos.clone();
    for (bi, &p) in body.parts.iter().enumerate() {
        let part = &model.parts[p as usize];
        let m = match &part.skin {
            Some(s) => geom::skin::deform(&part.mesh, &s.weights, &mats).unwrap_or_else(|_| part.mesh.clone()),
            None => part.mesh.clone(),
        };
        for (v, &pt) in body.vpoint[bi].iter().enumerate() {
            pts[pt as usize] = m.positions[v];
        }
    }
    let lpts = pts.iter().map(|&p| body.back.apply(p)).collect();
    PoseState { mats, tf, pts, lpts }
}

// ---------------------------------------------------------------- findings and the run

/// a finding
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub kind: Kind,
    /// the body (Outcome::bodies) and the pose it was found in (Outcome::poses; the body's rest for the rest kinds),
    /// the pose its sheet shows beside the rest
    pub body: usize,
    pub pose: usize,
    pub show: usize,
    /// the region: a bone (durchdringt: the part a)
    pub region: u32,
    /// a second region: the other side (durchdringt sich: a bone; durchdringt: the part b)
    pub other: Option<u32>,
    /// the bones responsible and their weights (or shares)
    pub bones: Vec<(u32, f64)>,
    /// metres, a share, degrees or a count (Kind::unit)
    pub amount: f64,
    /// a value to compare with: the tolerance (verrutscht, folgt nicht), the depth at rest (durchdringt), what linear
    /// blend skinning keeps at half weights (knickt ein, verdreht), the distance to the bone (Gewicht fremd), the
    /// limit (außerhalb des Gelenks), the bone's length (Länge), the limb's thickness (Gelenk daneben)
    pub base: f64,
    /// the joint's angle (knickt ein, verdreht), the distance in thicknesses (Gewicht fremd)
    pub angle: f64,
    /// the place at rest and in the pose (world)
    pub at: Vec3,
    pub at_pose: Vec3,
    /// the model's part at the place and the body's point there
    pub part: u32,
    pub point: u32,
    /// how many points, edges, triangles or pairs
    pub count: usize,
    /// the body's points of the region (the sheet draws them orange)
    pub points: Vec<u32>,
    /// a rule (model.motion_allow, joint_range) that allows less than this: its amount and where it is stated
    pub limit: Option<(f64, Position)>,
    /// a variant: Gewicht fremd 1 = another limb; gedehnt 1 = squashed; Knochen daneben 0 = the finger ends before its
    /// bone, 1 = beyond it, 2 = the bone runs outside its limb; Gelenk daneben 1 = before the joint; außerhalb 0 bend, 1 back, 2 sideways, 3 twist; durchdringt sich 1 = a fold
    pub note: u8,
}

/// what a run gives
pub struct Outcome {
    pub bodies: Vec<Body>,
    pub poses: Vec<PoseInfo>,
    /// per pose its posed points (world)
    pub posed: Vec<Vec<Vec3>>,
    pub findings: Vec<Finding>,
    pub options: Options,
    /// poses a body lacks bones for: (pose, bone)
    pub skipped: Vec<(String, String)>,
    /// findings the rules allowed (model.motion_allow)
    pub exempted: usize,
    pub points: usize,
    pub triangles: usize,
    /// microseconds (not part of the result)
    pub us: u64,
    /// microseconds of the phases: bodies, posing, drift, rings, edges and triangles, self, fit, rest and range
    pub phase_us: [u64; 8],
}

/// the rules of model.motion_allow resolved for a body: per bone and kind the amount allowed (negative: none) and the
/// rule
pub struct Allowed {
    amount: Vec<[f64; 12]>,
    rule: Vec<[u32; 12]>,
}

impl Allowed {
    pub fn new(body: &Body, rules: &Rules) -> Allowed {
        let nb = body.names.len();
        let mut a = Allowed { amount: vec![[-1.0; 12]; nb], rule: vec![[u32::MAX; 12]; nb] };
        for (ri, r) in rules.allows.iter().enumerate() {
            for b in 0..nb {
                if !r.bones.iter().any(|p| crate::fit::glob(p, &body.names[b])) {
                    continue;
                }
                for k in KINDS {
                    if r.kinds & k.bit() != 0 && r.amount > a.amount[b][k as usize] {
                        a.amount[b][k as usize] = r.amount;
                        a.rule[b][k as usize] = ri as u32;
                    }
                }
            }
        }
        a
    }

    pub fn get(&self, bone: u32, k: Kind) -> (f64, u32) {
        match self.amount.get(bone as usize) {
            Some(x) => (x[k as usize], self.rule[bone as usize][k as usize]),
            None => (-1.0, u32::MAX),
        }
    }
}

/// Run the check over every skinned body of the model: `fit_rules` are the fit check's (model.allow and --regeln) for
/// the penetrations in the poses, `filter` the poses of --posen.
pub fn check(model: &Model, rules: &Rules, fit_rules: &crate::fit::Rules, filter: &[String]) -> Outcome {
    let t0 = plat::time_us();
    let opt = Options::of(rules, filter);
    let mut o = Outcome { bodies: Vec::new(), poses: Vec::new(), posed: Vec::new(), findings: Vec::new(), options: opt.clone(), skipped: Vec::new(), exempted: 0, points: 0, triangles: 0, us: 0, phase_us: [0; 8] };
    let mut tp = plat::time_us();
    let mut lap = |k: usize, ph: &mut [u64; 8]| {
        let t = plat::time_us();
        ph[k] += t.saturating_sub(tp);
        tp = t;
    };
    let mut ph = [0u64; 8];
    for k in 0..model.skeletons.len() {
        let Some(body) = Body::new(model, k) else { continue };
        let bi = o.bodies.len();
        lap(0, &mut ph);
        let poses = poses_for(model, rules, &body, bi, &opt, &mut o.skipped);
        let allowed = Allowed::new(&body, rules);
        let cx = crate::motionmeasure::Cx { body: &body, body_index: bi, opt: &opt, allowed: &allowed, rules };
        let first = o.poses.len();
        let rest_index = first + poses.iter().position(|p| p.name == "rest").unwrap_or(0);
        // the rest analyses: weights, joints, fingers
        let mut found: Vec<Finding> = Vec::new();
        crate::motionmeasure::leaks(&cx, rest_index, &mut found);
        crate::motionmeasure::joints(&cx, rest_index, &mut found);
        crate::motionmeasure::lengths(&cx, rest_index, &mut found);
        crate::motionmeasure::bones_outside(&cx, rest_index, &mut found);
        let rest_found = found.len();
        // the scores by which a rest finding picks the pose its sheet shows
        let mut show_score = vec![-1.0f64; rest_found];
        lap(7, &mut ph);
        // at rest: the crossing triangles and the fit of the parts
        let rest_pairs = mg::crossing_pairs(&body.tris, &body.tri_surface, &body.lpos, None);
        lap(5, &mut ph);
        let mut fit = crate::motionmeasure::FitState::new(model, &body, fit_rules);
        lap(6, &mut ph);
        for (pi, info) in poses.iter().enumerate() {
            let index = first + pi;
            let st = pose_state(model, &body, &info.pose);
            lap(1, &mut ph);
            if info.name != "rest" {
                let near = reach(&body, &info.moved, opt.falloff);
                crate::motionmeasure::drift(&cx, index, info, &st, &near, &mut found);
                lap(2, &mut ph);
                crate::motionmeasure::rings(&cx, index, info, &st, &mut found);
                lap(3, &mut ph);
                crate::motionmeasure::edges(&cx, index, &st, &near, &mut found);
                crate::motionmeasure::flips(&cx, index, &st, &near, &mut found);
                lap(4, &mut ph);
                crate::motionmeasure::self_hits(&cx, index, info, &st, &rest_pairs, &mut found);
                lap(5, &mut ph);
                crate::motionmeasure::penetrations(&cx, index, &mut fit, &st, &mut found);
                lap(6, &mut ph);
                if info.origin != Origin::Standard {
                    crate::motionmeasure::ranges(&cx, index, info, &st, &mut found);
                }
                for (i, f) in found[..rest_found].iter_mut().enumerate() {
                    let s = crate::motionmeasure::show_score(&cx, f, info, &st);
                    if s > show_score[i] + 1e-12 {
                        show_score[i] = s;
                        f.show = index;
                    }
                }
                lap(7, &mut ph);
            }
            o.posed.push(st.pts);
        }
        o.points += body.pos.len();
        o.triangles += body.tris.len();
        // the script's allowances
        for mut f in found {
            if f.kind == Kind::Penetrates {
                o.findings.push(f);
                continue;
            }
            let (lim, rule) = allowed.get(f.region, f.kind);
            if lim >= f.amount {
                o.exempted += 1;
                continue;
            }
            if lim >= 0.0 {
                f.limit = Some((lim, rules.allows[rule as usize].at.clone()));
            }
            o.findings.push(f);
        }
        o.poses.extend(poses);
        o.bodies.push(body);
    }
    o.findings.sort_by(|x, y| x.kind.cmp(&y.kind).then(x.body.cmp(&y.body)).then(x.region.cmp(&y.region)).then(x.pose.cmp(&y.pose)).then(x.other.cmp(&y.other)).then(x.note.cmp(&y.note)));
    o.options = opt;
    o.phase_us = ph;
    o.us = plat::time_us().saturating_sub(t0);
    o
}

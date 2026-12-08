// motionmeasure -- (GAME2 quality round 2) the measurements of the motion check (motion.rs): per pose the drift of
// still regions and the lag of moved ones, the cross-sections at the turned joints, stretched edges and flipped
// triangles, the surface crossing itself, the fit of the parts, a pose's joints against their ranges; at rest the
// weights on far bones, where a joint's blend lies, the fingers against their bones.  Each gives findings grouped by
// region (the bone a point belongs to: its largest weight) with the worst place.

use alloc::vec;
use alloc::vec::Vec;

use geom::Vec3;
use geom::math::{abs, atan2};

use crate::fitgeom::{Mesh3, Tri};
use crate::host::Model;
use crate::motion::{Allowed, Body, Finding, Kind, Options, PoseInfo, PoseState, Rules};
use crate::motiongeom::{self as mg, DEG, gv, pv};

/// the most points a finding keeps for its sheet
const KEEP: usize = 6000;

/// what every measurement reads
pub struct Cx<'a> {
    pub body: &'a Body,
    pub body_index: usize,
    pub opt: &'a Options,
    pub allowed: &'a Allowed,
    pub rules: &'a Rules,
}

/// a finding with the common fields filled
fn finding(cx: &Cx, kind: Kind, pose: usize, region: u32, amount: f64, v: usize, at_pose: Vec3) -> Finding {
    let b = cx.body;
    Finding {
        kind,
        body: cx.body_index,
        pose,
        show: pose,
        region,
        other: None,
        bones: Vec::new(),
        amount,
        base: 0.0,
        angle: 0.0,
        at: b.pos[v],
        at_pose,
        part: b.part_of[v],
        point: v as u32,
        count: 0,
        points: Vec::new(),
        limit: None,
        note: 0,
    }
}

/// a per-region tally: how many, the worst amount and its point, the points
#[derive(Clone, Default)]
struct Tally {
    count: usize,
    worst: f64,
    at: usize,
    points: Vec<u32>,
}

impl Tally {
    fn add(&mut self, v: usize, amount: f64) {
        self.count += 1;
        if self.count == 1 || amount > self.worst {
            self.worst = amount;
            self.at = v;
        }
        if self.points.len() < KEEP {
            self.points.push(v as u32);
        }
    }
}

/// the bones whose weights move point v away from where its owner carries it, with their weights: those of more than
/// a twentieth of the deviation, the largest first
fn culprits(b: &Body, st: &PoseState, v: usize, owner: usize) -> Vec<(u32, f64)> {
    let p = b.pos[v];
    let e = st.mats[owner].apply(p);
    let dev = (st.pts[v] - e).length();
    let mut list: Vec<(f64, u32, f64)> = Vec::new();
    for k in 0..4 {
        let (j, w) = (b.joints[v][k] as usize, b.weights[v][k]);
        if w <= 0.0 || j == owner {
            continue;
        }
        let c = w * (st.mats[j].apply(p) - e).length();
        if c >= 0.05 * dev {
            list.push((c, j as u32, w));
        }
    }
    list.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    list.iter().take(3).map(|x| (x.1, x.2)).collect()
}

/// Verrutscht and folgt nicht: every point outside the reach of the pose's turned joints (motion::reach) must stay
/// where the bone of its region carries it (rigidly), within the tolerance (a fifth of its region's thickness, at
/// least 1 mm, at most `drift`) and within `leak` of the way the bones it hangs on move it (what the bone heat leaves
/// on a clean limb).  A point of a region the pose does not move is verrutscht, of one it moves folgt nicht.
pub fn drift(cx: &Cx, pose: usize, info: &PoseInfo, st: &PoseState, near: &[bool], out: &mut Vec<Finding>) {
    let b = cx.body;
    let nb = b.names.len();
    let mut in_chain = vec![false; nb];
    for x in 0..nb {
        in_chain[x] = info.moved.contains(&x) || b.parent[x].is_some_and(|p| in_chain[p]);
    }
    let mut tallies: Vec<[Tally; 2]> = vec![[Tally::default(), Tally::default()]; nb];
    for v in 0..b.pos.len() {
        if near[v] {
            continue;
        }
        let p = b.pos[v];
        let o = b.owner[v] as usize;
        let e = st.mats[o].apply(p);
        let dev = (st.pts[v] - e).length();
        let kind = if in_chain[o] { Kind::Lag } else { Kind::Drift };
        // (a region the script lets move so far counts from there)
        let tol = (0.2 * b.radius[o]).max(0.001).min(cx.opt.drift).max(cx.allowed.get(o as u32, kind).0);
        if dev <= tol {
            continue;
        }
        // the share of the way its bones move it that it went astray
        let mut way = 0.0f64;
        for k in 0..4 {
            if b.weights[v][k] > 0.0 {
                way = way.max((st.mats[b.joints[v][k] as usize].apply(p) - e).length());
            }
        }
        if way > 0.0 && dev < cx.opt.leak * way {
            continue;
        }
        tallies[o][in_chain[o] as usize].add(v, dev);
    }
    for (o, pair) in tallies.iter().enumerate() {
        for (moved, t) in pair.iter().enumerate() {
            if t.count == 0 {
                continue;
            }
            let kind = if moved == 1 { Kind::Lag } else { Kind::Drift };
            let mut f = finding(cx, kind, pose, o as u32, t.worst, t.at, st.pts[t.at]);
            f.bones = culprits(b, st, t.at, o);
            f.base = (0.2 * b.radius[o]).max(0.001).min(cx.opt.drift);
            f.count = t.count;
            f.points = t.points.clone();
            out.push(f);
        }
    }
}

/// Knickt ein and verdreht: at each joint the pose turns, rings of points across the limb (slabs a quarter of its
/// thickness wide, from 1.5 thicknesses before the joint to 1.5 after, within two thicknesses of its axis), each the
/// polygon of its points in the order around the axis at rest; in the pose the same points in the plane across the
/// limb turned by the rotation between the parent's and the bone's that the ring's weights give.  The smallest
/// ratio of the areas is the joint's: a share lost over `collapse` is a finding, a twist when the joint turns more
/// about the bone than across it.
pub fn rings(cx: &Cx, pose: usize, info: &PoseInfo, st: &PoseState, out: &mut Vec<Finding>) {
    let b = cx.body;
    for &bj in &info.moved {
        let Some(p) = b.parent[bj] else { continue };
        if !b.deform[p] || !b.deform[bj] {
            continue;
        }
        let r = b.radius[bj];
        let a = b.ldir(bj);
        if !(r > 0.0) || a.length_sq() == 0.0 {
            continue;
        }
        let c = b.lhead[bj];
        let (e1, e2) = mg::frame(a);
        let (qp, qb) = (st.tf[p].rot, st.tf[bj].rot);
        let rel = qp.conjugate().mul(qb);
        let tw = mg::twist_deg(rel, a);
        let sw = mg::swing_deg(rel, a);
        if abs(tw) < 5.0 && sw < 5.0 {
            continue;
        }
        // the points near the joint: of the parent or of the bone and below, by their largest weight
        let h = 0.25 * r;
        let mut cand: Vec<(u32, f64, f64, f64, f64, f64)> = Vec::new();
        for v in 0..b.pos.len() {
            let o = b.owner[v] as usize;
            if o != p && !b.below(o, bj) {
                continue;
            }
            let q = b.lpos[v] - c;
            let s = q.dot(a);
            if abs(s) > 1.5 * r + h {
                continue;
            }
            let rad = q - a * s;
            if rad.length() > 2.0 * r {
                continue;
            }
            let (x, y) = (rad.dot(e1), rad.dot(e2));
            cand.push((v as u32, s, atan2(y, x), x, y, b.weight_below(v, bj)));
        }
        let mut best: Option<(f64, i32, Vec<u32>, Vec3)> = None;
        for k in -3i32..=3 {
            let sk = k as f64 * 0.5 * r;
            let mut ring: Vec<&(u32, f64, f64, f64, f64, f64)> = cand.iter().filter(|x| abs(x.1 - sk) <= h).collect();
            if ring.len() < 8 {
                continue;
            }
            ring.sort_by(|x, y| x.2.total_cmp(&y.2).then(x.0.cmp(&y.0)));
            // around the whole axis: no gap of more than 100 degrees
            let mut gap = ring[0].2 + 2.0 * core::f64::consts::PI - ring[ring.len() - 1].2;
            for w in ring.windows(2) {
                gap = gap.max(w[1].2 - w[0].2);
            }
            if gap * DEG > 100.0 {
                continue;
            }
            let rest: Vec<(f64, f64)> = ring.iter().map(|x| (x.3, x.4)).collect();
            let a0 = mg::area2(&rest);
            if !(a0 > 0.0) {
                continue;
            }
            let wbar = ring.iter().map(|x| x.5).sum::<f64>() / ring.len() as f64;
            let q = anim::slerp(qp, qb, wbar.clamp(0.0, 1.0));
            let (f1, f2) = (gv(q.rotate(pv(e1))), gv(q.rotate(pv(e2))));
            let posed: Vec<(f64, f64)> = ring.iter().map(|x| (st.lpts[x.0 as usize].dot(f1), st.lpts[x.0 as usize].dot(f2))).collect();
            let ratio = mg::area2(&posed) / a0;
            if best.as_ref().is_none_or(|bb| ratio < bb.0) {
                let mut centre = Vec3::ZERO;
                for x in &ring {
                    centre = centre + st.pts[x.0 as usize];
                }
                centre = centre * (1.0 / ring.len() as f64);
                best = Some((ratio, k, ring.iter().map(|x| x.0).collect(), centre));
            }
        }
        let Some((ratio, k, pts, centre)) = best else { continue };
        let loss = 1.0 - ratio;
        if loss <= cx.opt.collapse {
            continue;
        }
        let twist = abs(tw) >= 20.0 && abs(tw) >= sw;
        let kind = if twist { Kind::Twist } else { Kind::Collapse };
        let v0 = pts[0] as usize;
        let mut f = finding(cx, kind, pose, bj as u32, loss, v0, centre);
        f.at = b.obj.place.apply(c + a * (k as f64 * 0.5 * r));
        f.bones = vec![(p as u32, 0.0), (bj as u32, 0.0)];
        // what linear blend skinning keeps of a ring at half weights: cos²(τ/2) for a twist, cos(σ/2) for a bend
        let half = if twist { tw } else { sw } * 0.5 / DEG;
        let ch = geom::math::cos(half);
        f.base = if twist { ch * ch } else { ch };
        f.angle = if twist { tw } else { sw };
        // (no better than linear blend skinning keeps at this angle: no weights help, only more bones or another
        // skinning)
        f.note = (ratio >= f.base - 0.05) as u8;
        f.count = pts.len();
        // (the sheet shows the band of every ring around the joint)
        f.points = cand.iter().map(|x| x.0).collect();
        out.push(f);
    }
}

/// Gedehnt: the edges a pose stretches over 1 + `stretch` times their length or squashes under 1 / (1 + stretch),
/// by region (the first point's); the worst as max(ratio, 1 / ratio) - 1.  Edges in the reach of a turned joint
/// (`near`, both points) are the joint's: its fold is the cross-section's and the self-crossing's business.
pub fn edges(cx: &Cx, pose: usize, st: &PoseState, near: &[bool], out: &mut Vec<Finding>) {
    let b = cx.body;
    let nb = b.names.len();
    let mut tallies: Vec<Tally> = vec![Tally::default(); nb];
    let mut squash = vec![false; nb];
    let lim = 1.0 + cx.opt.stretch;
    for (e, &(x, y)) in b.edges.iter().enumerate() {
        let l0 = b.edge_len[e];
        if l0 < 0.0005 || (near[x as usize] && near[y as usize]) {
            continue;
        }
        let l1 = (st.pts[x as usize] - st.pts[y as usize]).length();
        let ratio = l1 / l0;
        let sev = if ratio >= 1.0 { ratio } else if ratio > 0.0 { 1.0 / ratio } else { f64::INFINITY };
        if sev > lim {
            let o = b.owner[x as usize] as usize;
            let before = tallies[o].worst;
            tallies[o].add(x as usize, sev - 1.0);
            if tallies[o].count == 1 || sev - 1.0 > before {
                squash[o] = ratio < 1.0;
            }
            if tallies[o].points.len() < KEEP {
                tallies[o].points.push(y);
            }
        }
    }
    for (o, t) in tallies.iter().enumerate() {
        if t.count == 0 {
            continue;
        }
        let mut f = finding(cx, Kind::Stretch, pose, o as u32, t.worst, t.at, st.pts[t.at]);
        f.count = t.count;
        f.points = t.points.clone();
        f.note = squash[o] as u8;
        f.base = 1.0 + cx.opt.stretch;
        out.push(f);
    }
}

/// Umgeklappt: triangles whose normal in the pose points against the normal their corners' blended rotations give
/// (more than about 95 degrees away), by region; not in the fold of a turned joint (`near`, every corner)
pub fn flips(cx: &Cx, pose: usize, st: &PoseState, near: &[bool], out: &mut Vec<Finding>) {
    let b = cx.body;
    let nb = b.names.len();
    let mut tallies: Vec<Tally> = vec![Tally::default(); nb];
    for t in &b.tris {
        if t.iter().all(|&c| near[c as usize]) {
            continue;
        }
        let (p0, p1, p2) = (b.pos[t[0] as usize], b.pos[t[1] as usize], b.pos[t[2] as usize]);
        let n0 = (p1 - p0).cross(p2 - p0);
        if n0.length_sq() < 1e-16 {
            continue;
        }
        let (q0, q1, q2) = (st.pts[t[0] as usize], st.pts[t[1] as usize], st.pts[t[2] as usize]);
        let n1 = (q1 - q0).cross(q2 - q0);
        let mut ne = Vec3::ZERO;
        for &c in t {
            for k in 0..4 {
                let w = b.weights[c as usize][k];
                if w > 0.0 {
                    ne = ne + st.mats[b.joints[c as usize][k] as usize].apply_vector(n0) * w;
                }
            }
        }
        let (l1, le) = (n1.length(), ne.length());
        if l1 > 0.0 && le > 0.0 && n1.dot(ne) < -0.1 * l1 * le {
            let o = b.owner[t[0] as usize] as usize;
            let cos = -n1.dot(ne) / (l1 * le);
            tallies[o].add(t[0] as usize, cos);
            for &c in &t[1..] {
                if tallies[o].points.len() < KEEP {
                    tallies[o].points.push(c);
                }
            }
        }
    }
    for (o, t) in tallies.iter().enumerate() {
        if t.count == 0 {
            continue;
        }
        let mut f = finding(cx, Kind::Flip, pose, o as u32, t.count as f64, t.at, st.pts[t.at]);
        f.count = t.count;
        f.points = t.points.clone();
        out.push(f);
    }
}

/// the bones on a's side of the tree when the surface of a meets that of b: below the child of their lowest common
/// bone toward a; when a is that bone itself, everything not on b's side
fn side_of(b: &Body, a: usize, other: usize) -> Vec<bool> {
    let nb = b.names.len();
    let chain = |x: usize| {
        let mut v = vec![x];
        let mut c = b.parent[x];
        while let Some(i) = c {
            v.push(i);
            c = b.parent[i];
        }
        v
    };
    let (ca, cb) = (chain(a), chain(other));
    let lca = ca.iter().copied().find(|x| cb.contains(x));
    let toward = |c: &[usize]| -> Option<usize> {
        let l = lca?;
        let i = c.iter().position(|&x| x == l)?;
        if i == 0 { None } else { Some(c[i - 1]) }
    };
    match toward(&ca) {
        Some(top) => (0..nb).map(|x| b.below(x, top)).collect(),
        None => match toward(&cb) {
            Some(top) => (0..nb).map(|x| !b.below(x, top)).collect(),
            None => (0..nb).map(|x| x == a).collect(),
        },
    }
}

/// the points' normals over a surface in a pose: the sum of the faces around each point (by their areas), unit
fn point_normals(b: &Body, pts: &[Vec3]) -> Vec<Vec3> {
    let mut n = vec![Vec3::ZERO; pts.len()];
    for t in &b.tris {
        let c = [pts[t[0] as usize], pts[t[1] as usize], pts[t[2] as usize]];
        let f = (c[1] - c[0]).cross(c[2] - c[0]);
        for &k in t {
            n[k as usize] = n[k as usize] + f;
        }
    }
    n.into_iter().map(|x| x.normalize_or_zero()).collect()
}

/// q's barycentric coordinates in the triangle (q on it)
fn bary(q: Vec3, t: &Tri) -> [f64; 3] {
    let (e0, e1, e2) = (t[1] - t[0], t[2] - t[0], q - t[0]);
    let (d00, d01, d11, d20, d21) = (e0.dot(e0), e0.dot(e1), e1.dot(e1), e2.dot(e0), e2.dot(e1));
    let den = d00 * d11 - d01 * d01;
    if !(den > 0.0) {
        return [1.0, 0.0, 0.0];
    }
    let v = (d11 * d20 - d01 * d21) / den;
    let w = (d00 * d21 - d01 * d20) / den;
    [1.0 - v - w, v, w]
}

/// How deep points of side `sa` go into the surface of side `sb` near one crossing (in the figure's frame): from the
/// corners of the crossing's triangles of side sa, over the surface's edges to every point of sa that lies behind the
/// surface of sb (its closest point on sb's triangles within `reach` of the crossing's centre, behind it within 60
/// degrees of the normal there, the points' normals blended: right on an edge or a corner too), never farther than
/// `reach` from the centre.  Only points the surface connects to the crossing count: a point behind sb elsewhere (the
/// other side of the arm) is no part of this crossing.  (depth, the deepest point, the points behind)
#[allow(clippy::too_many_arguments)]
fn flood_depth(b: &Body, pts: &[Vec3], normals: &[Vec3], tri_owner: &[u32], sa: &[bool], sb: &[bool], starts: &[u32], centre: Vec3, reach: f64) -> (f64, usize, Vec<u32>) {
    let near = |p: Vec3| (p - centre).length_sq() <= reach * reach;
    let mut tris: Vec<Tri> = Vec::new();
    let mut ids: Vec<usize> = Vec::new();
    for (t, tri) in b.tris.iter().enumerate() {
        if !sb[tri_owner[t] as usize] {
            continue;
        }
        let c = [pts[tri[0] as usize], pts[tri[1] as usize], pts[tri[2] as usize]];
        if c.iter().any(|&p| near(p)) {
            tris.push(c);
            ids.push(t);
        }
    }
    if tris.is_empty() {
        return (0.0, usize::MAX, Vec::new());
    }
    let m = Mesh3::new(tris);
    let behind = |v: usize| -> Option<f64> {
        let p = pts[v];
        let (t, q, d) = m.closest(p, 2.0 * reach, 0.0)?;
        let tri = &m.tris[t as usize];
        let corners = b.tris[ids[t as usize]];
        let l = bary(q, tri);
        let n = normals[corners[0] as usize] * l[0] + normals[corners[1] as usize] * l[1] + normals[corners[2] as usize] * l[2];
        let nl = n.length();
        (nl > 0.0 && d > 0.0 && (p - q).dot(n) < -0.5 * d * nl).then_some(d)
    };
    let mut seen = vec![false; pts.len()];
    let mut queue: Vec<u32> = starts.iter().copied().filter(|&v| sa[b.owner[v as usize] as usize]).collect();
    queue.sort_unstable();
    queue.dedup();
    for &v in &queue {
        seen[v as usize] = true;
    }
    let mut best = (0.0, usize::MAX);
    let mut inside: Vec<u32> = Vec::new();
    let mut k = 0;
    while k < queue.len() {
        let v = queue[k] as usize;
        k += 1;
        if !near(pts[v]) {
            continue;
        }
        let Some(d) = behind(v) else { continue };
        if d > best.0 || (d == best.0 && v < best.1) {
            best = (d, v);
        }
        if inside.len() < KEEP {
            inside.push(v as u32);
        }
        for &w in &b.nbr[b.nbr_at[v] as usize..b.nbr_at[v + 1] as usize] {
            if sa[b.owner[w as usize] as usize] && !seen[w as usize] {
                seen[w as usize] = true;
                queue.push(w);
            }
        }
    }
    (best.0, best.1, inside)
}

/// Durchdringt sich: triangles of one surface that cross in the pose and not at rest, measured in the figure's frame
/// (the same for a figure however it stands in the world), in clusters: crossing triangles that share a point belong
/// to one crossing (an armpit and an elbow are two).  Each with the pair of regions most of its triangles belong to
/// (their first corners' bones): how deep the one side goes into the other (flood_depth, within twice the crossing's
/// size and 1 cm of it), or, for a fold inside one region, how far the crossing reaches (its diameter about its
/// centre).
pub fn self_hits(cx: &Cx, pose: usize, info: &PoseInfo, st: &PoseState, rest_pairs: &[(u32, u32)], out: &mut Vec<Finding>) {
    let b = cx.body;
    let pts = &st.lpts;
    let moved: Vec<bool> = (0..b.pos.len()).map(|v| (pts[v] - b.lpos[v]).length_sq() > 2.5e-9).collect();
    let now = mg::crossing_pairs(&b.tris, &b.tri_surface, pts, Some(&moved));
    let new = mg::new_pairs(&now, rest_pairs);
    if new.is_empty() {
        return;
    }
    let tri_owner: Vec<u32> = b.tris.iter().map(|t| b.owner[t[0] as usize]).collect();
    // the crossings: the triangles of the pairs, joined by their pairs and by the points they share
    let mut tris: Vec<u32> = new.iter().flat_map(|&(t, u)| [t, u]).collect();
    tris.sort_unstable();
    tris.dedup();
    let index = |t: u32| tris.binary_search(&t).unwrap_or(0) as u32;
    let mut g = crate::fitgeom::Groups::new(tris.len());
    for &(t, u) in &new {
        g.unite(index(t), index(u));
    }
    let mut by_point: Vec<(u32, u32)> = tris.iter().enumerate().flat_map(|(k, &t)| b.tris[t as usize].map(|c| (c, k as u32))).collect();
    by_point.sort_unstable();
    for w in by_point.windows(2) {
        if w[0].0 == w[1].0 {
            g.unite(w[0].1, w[1].1);
        }
    }
    // the pairs of each crossing, the crossings in the order of their first triangle
    let mut clusters: Vec<(u32, Vec<(u32, u32)>)> = Vec::new();
    for &(t, u) in &new {
        let root = g.find(index(t));
        match clusters.iter_mut().find(|c| c.0 == root) {
            Some(c) => c.1.push((t, u)),
            None => clusters.push((root, vec![(t, u)])),
        }
    }
    let normals = point_normals(b, pts);
    // each crossing: its regions, corners, centre, size and how deep it goes
    struct Crossing {
        key: (u32, u32),
        pairs: Vec<(u32, u32)>,
        corners: Vec<u32>,
        depth: f64,
        at: usize,
        inside: Vec<u32>,
    }
    let measure = |pairs: Vec<(u32, u32)>| -> Crossing {
        // the regions: the pair most of its pairs have (the lower on a tie)
        let mut counts: Vec<((u32, u32), usize)> = Vec::new();
        for &(t, u) in &pairs {
            let (x, y) = (tri_owner[t as usize], tri_owner[u as usize]);
            let key = (x.min(y), x.max(y));
            match counts.iter_mut().find(|c| c.0 == key) {
                Some(c) => c.1 += 1,
                None => counts.push((key, 1)),
            }
        }
        counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let key = counts[0].0;
        let mut corners: Vec<u32> = pairs.iter().flat_map(|&(t, u)| b.tris[t as usize].into_iter().chain(b.tris[u as usize])).collect();
        corners.sort_unstable();
        corners.dedup();
        let (centre, size) = ball(pts, &corners);
        if key.0 == key.1 {
            return Crossing { key, pairs, corners, depth: 0.0, at: usize::MAX, inside: Vec::new() };
        }
        let sa = side_of(b, key.0 as usize, key.1 as usize);
        let sb: Vec<bool> = sa.iter().map(|x| !x).collect();
        let reach = 2.0 * size + 0.01;
        let d1 = flood_depth(b, pts, &normals, &tri_owner, &sa, &sb, &corners, centre, reach);
        let d2 = flood_depth(b, pts, &normals, &tri_owner, &sb, &sa, &corners, centre, reach);
        let mut inside = d1.2.clone();
        inside.extend_from_slice(&d2.2);
        inside.sort_unstable();
        inside.dedup();
        let d = if d1.0 >= d2.0 { d1 } else { d2 };
        Crossing { key, pairs, corners, depth: d.0, at: d.1, inside }
    };
    let mut crossings: Vec<Crossing> = clusters.into_iter().map(|c| measure(c.1)).collect();
    // two crossings of the same regions that reach the same points inside are one (the two lines where an arm enters
    // the torso, when the ends that join them only touch)
    let n = crossings.len();
    let mut joined = crate::fitgeom::Groups::new(n);
    for x in 0..n {
        for y in x + 1..n {
            let (cx_, cy) = (&crossings[x], &crossings[y]);
            if cx_.key == cy.key && cx_.key.0 != cx_.key.1 && cx_.inside.iter().any(|v| cy.inside.binary_search(v).is_ok()) {
                joined.unite(x as u32, y as u32);
            }
        }
    }
    let mut merged: Vec<(u32, Crossing)> = Vec::new();
    for (x, c) in crossings.drain(..).enumerate() {
        let root = joined.find(x as u32);
        match merged.iter_mut().find(|m| m.0 == root) {
            Some(m) => {
                let into = &mut m.1;
                into.pairs.extend_from_slice(&c.pairs);
                into.corners.extend_from_slice(&c.corners);
                into.corners.sort_unstable();
                into.corners.dedup();
                into.inside.extend_from_slice(&c.inside);
                into.inside.sort_unstable();
                into.inside.dedup();
                if c.depth > into.depth || (c.depth == into.depth && c.at < into.at) {
                    into.depth = c.depth;
                    into.at = c.at;
                }
            }
            None => merged.push((root, c)),
        }
    }
    for (_, c) in merged {
        let (ra, rb) = c.key;
        let (centre, size) = ball(pts, &c.corners);
        let (depth, at, note) = if ra == rb {
            let far = c.corners.iter().copied().max_by(|&x, &y| (pts[x as usize] - centre).length().total_cmp(&(pts[y as usize] - centre).length()).then(y.cmp(&x))).unwrap_or(c.corners[0]);
            (2.0 * size, far as usize, 1u8)
        } else {
            (c.depth, if c.at == usize::MAX { c.corners[0] as usize } else { c.at }, 0u8)
        };
        if depth <= cx.opt.self_depth {
            continue;
        }
        // the inside of a bend: the two regions on either side of a turned joint, near it
        let fold = info.moved.iter().copied().find(|&m| {
            let across = b.below(ra as usize, m) != b.below(rb as usize, m) || (ra == rb && (ra as usize == m || b.parent[m] == Some(ra as usize)));
            across && (gv(st.tf[m].pos) - centre).length() < 1.5 * cx.opt.falloff * b.radius[m]
        });
        let mut f = finding(cx, Kind::SelfHit, pose, ra, depth, at, st.pts[at]);
        f.other = Some(rb);
        f.count = c.pairs.len();
        let mut shown = c.inside;
        shown.extend_from_slice(&c.corners);
        shown.sort_unstable();
        shown.dedup();
        shown.truncate(KEEP);
        f.points = shown;
        f.note = if fold.is_some() { 2 } else { note };
        if let (2, Some(m)) = (f.note, fold) {
            f.bones = vec![(m as u32, 0.0)];
        }
        f.base = 2.0 * size;
        out.push(f);
    }
}

/// the centre of points (their mean) and how far the farthest lies from it
fn ball(pts: &[Vec3], of: &[u32]) -> (Vec3, f64) {
    let mut centre = Vec3::ZERO;
    for &c in of {
        centre = centre + pts[c as usize];
    }
    centre = centre * (1.0 / of.len().max(1) as f64);
    (centre, of.iter().map(|&c| (pts[c as usize] - centre).length()).fold(0.0, f64::max))
}

/// The fit of the figure's parts through the poses, as the fit check (fit.rs) sees it: its pieces are the body's
/// shells (the connected triangles of a surface: a model.surface's parts welded, every other part alone, as fit.rs
/// makes them), each posed from the body's points; the depth model.allow allows between two parts; the shells' trees
/// at rest as far as asked.
pub struct FitState {
    /// per shell: its triangles (the body's), its parts (the body's order) and whether it is closed
    shells: Vec<(Vec<u32>, Vec<u32>, bool)>,
    /// per shell: its points
    shell_points: Vec<Vec<u32>>,
    /// per shell: its tree at rest, once asked
    rest: Vec<Option<Mesh3>>,
    /// per part (the body's order): the bones its points hang on, its points
    part_bones: Vec<Vec<usize>>,
    part_points: Vec<Vec<u32>>,
    /// per pair of parts (n x n): the depth model.allow allows (negative: none)
    allow: Vec<f64>,
    gap: f64,
    tol: f64,
}

impl FitState {
    pub fn new(model: &Model, body: &Body, rules: &crate::fit::Rules) -> FitState {
        let n = body.parts.len();
        let index = |part: u32| body.parts.iter().position(|&q| q == part).unwrap_or(0) as u32;
        // the shells: triangles that share a point, within a surface
        let mut g = crate::fitgeom::Groups::new(body.pos.len());
        for t in &body.tris {
            g.unite(t[0], t[1]);
            g.unite(t[0], t[2]);
        }
        let mut shell_of_root = vec![u32::MAX; body.pos.len()];
        let mut shells: Vec<(Vec<u32>, Vec<u32>, bool)> = Vec::new();
        for (t, tri) in body.tris.iter().enumerate() {
            let r = g.find(tri[0]) as usize;
            if shell_of_root[r] == u32::MAX {
                shell_of_root[r] = shells.len() as u32;
                shells.push((Vec::new(), Vec::new(), true));
            }
            let sh = &mut shells[shell_of_root[r] as usize];
            sh.0.push(t as u32);
            sh.1.push(index(body.tri_part[t]));
        }
        for sh in &mut shells {
            sh.1.sort_unstable();
            sh.1.dedup();
            let mut edges: Vec<(u32, u32)> = Vec::with_capacity(sh.0.len() * 3);
            for &t in &sh.0 {
                let tri = body.tris[t as usize];
                for k in 0..3 {
                    let (x, y) = (tri[k], tri[(k + 1) % 3]);
                    edges.push((x.min(y), x.max(y)));
                }
            }
            edges.sort_unstable();
            let mut k = 0;
            while k < edges.len() {
                let mut e = k;
                while e < edges.len() && edges[e] == edges[k] {
                    e += 1;
                }
                if e - k != 2 {
                    sh.2 = false;
                    break;
                }
                k = e;
            }
        }
        let mut part_bones: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut part_points: Vec<Vec<u32>> = vec![Vec::new(); n];
        for v in 0..body.pos.len() {
            let i = index(body.part_of[v]) as usize;
            part_points[i].push(v as u32);
            for k in 0..4 {
                if body.weights[v][k] > 0.0 {
                    part_bones[i].push(body.joints[v][k] as usize);
                }
            }
        }
        for b in &mut part_bones {
            b.sort_unstable();
            b.dedup();
        }
        let mut allow = vec![-1.0f64; n * n];
        let key = |i: usize| {
            let part = &model.parts[body.parts[i] as usize];
            (part.name.as_str(), model.materials[part.material].name.as_str())
        };
        for r in &rules.allows {
            let hit = |pats: &[alloc::string::String], i: usize| pats.iter().any(|p| crate::fit::matches(p, key(i).0, key(i).1));
            for i in 0..n {
                for j in 0..n {
                    if ((hit(&r.a, i) && hit(&r.b, j)) || (hit(&r.a, j) && hit(&r.b, i))) && r.depth > allow[i * n + j] {
                        allow[i * n + j] = r.depth;
                    }
                }
            }
        }
        let shell_points: Vec<Vec<u32>> = shells
            .iter()
            .map(|sh| {
                let mut v: Vec<u32> = sh.0.iter().flat_map(|&t| body.tris[t as usize]).collect();
                v.sort_unstable();
                v.dedup();
                v
            })
            .collect();
        let o = crate::fit::Options::of(rules);
        let rest = vec![None; shells.len()];
        FitState { shells, shell_points, rest, part_bones, part_points, allow, gap: o.gap, tol: o.depth }
    }

    /// shell k over the points `pts` as a tree of its triangles
    fn tree(&self, b: &Body, k: usize, pts: &[Vec3]) -> Mesh3 {
        Mesh3::new(self.shells[k].0.iter().map(|&t| {
            let c = b.tris[t as usize];
            [pts[c[0] as usize], pts[c[1] as usize], pts[c[2] as usize]]
        }).collect())
    }

    /// the box of shell k over the points `pts`
    fn bounds(&self, b: &Body, k: usize, pts: &[Vec3]) -> (Vec3, Vec3) {
        let first = pts[b.tris[self.shells[k].0[0] as usize][0] as usize];
        let (mut lo, mut hi) = (first, first);
        for &t in &self.shells[k].0 {
            for &c in &b.tris[t as usize] {
                lo = lo.min(pts[c as usize]);
                hi = hi.max(pts[c as usize]);
            }
        }
        (lo, hi)
    }

    /// how deep p lies inside the closed tree m (0 outside)
    fn depth(m: &Mesh3, p: Vec3) -> f64 {
        match m.closest(p, f64::INFINITY, 0.0) {
            Some((t, q, d)) if d > 0.0 && m.inside_near(p, t, q) => d,
            _ => 0.0,
        }
    }

    /// whether the points of shells i and j where their boxes overlap (at rest or in the pose, 1 cm more) all move by
    /// one map, give or take half the fit check's tolerance: then the two pass into each other at most a tolerance
    /// deeper than at rest (a depth changes by no more than the surfaces move)
    fn moves_as_one(&self, b: &Body, st: &PoseState, rest: [(Vec3, Vec3); 2], posed: [(Vec3, Vec3); 2], i: usize, j: usize) -> bool {
        let m = Vec3::new(0.01, 0.01, 0.01);
        let overlap = |a: (Vec3, Vec3), c: (Vec3, Vec3)| -> Option<(Vec3, Vec3)> {
            let (lo, hi) = (a.0.max(c.0) - m, a.1.min(c.1) + m);
            (lo.x <= hi.x && lo.y <= hi.y && lo.z <= hi.z).then_some((lo, hi))
        };
        let boxes = [overlap(rest[0], rest[1]), overlap(posed[0], posed[1])];
        let inside = |p: Vec3, r: &Option<(Vec3, Vec3)>| r.is_some_and(|(lo, hi)| p.x >= lo.x && p.y >= lo.y && p.z >= lo.z && p.x <= hi.x && p.y <= hi.y && p.z <= hi.z);
        let mut map: Option<&geom::Affine> = None;
        for &q in self.shells[i].1.iter().chain(&self.shells[j].1) {
            for &v in &self.part_points[q as usize] {
                let v = v as usize;
                if !inside(b.lpos[v], &boxes[0]) && !inside(st.lpts[v], &boxes[1]) {
                    continue;
                }
                let mm = *map.get_or_insert(&st.mats[b.owner[v] as usize]);
                if (st.pts[v] - mm.apply(b.pos[v])).length() > 0.5 * self.tol {
                    return false;
                }
            }
        }
        true
    }
}

/// whether two maps are the same (within a nanometre)
fn same(a: &geom::Affine, b: &geom::Affine) -> bool {
    (0..3).all(|r| (0..3).all(|c| abs(a.m[r][c] - b.m[r][c]) <= 1e-9)) && (a.t - b.t).length() <= 1e-9
}

/// Durchdringt: the figure's pieces (fit.rs) in the pose, every pair whose boxes come within the fit check's gap and
/// that the pose does not move as one where they meet (two pieces that move alike keep their fit): a point of one
/// inside the other (closed) deeper than model.allow allows and deeper than the same point lay at rest, by more than
/// the fit check's tolerance and a quarter of its depth at rest (each point of the one near the other asked: as fine
/// as the surfaces' points)
pub fn penetrations(cx: &Cx, pose: usize, fs: &mut FitState, st: &PoseState, out: &mut Vec<Finding>) {
    let b = cx.body;
    let n = b.parts.len();
    let count = fs.shells.len();
    // per part: the bone whose map moves all of it, when its bones move alike
    let rigid: Vec<Option<usize>> = fs.part_bones.iter().map(|bones| {
        let first = *bones.first()?;
        bones.iter().all(|&j| same(&st.mats[j], &st.mats[first])).then_some(first)
    }).collect();
    let shell_rigid: Vec<Option<usize>> = fs.shells.iter().map(|sh| {
        let first = rigid[*sh.1.first()? as usize]?;
        sh.1.iter().all(|&q| rigid[q as usize].is_some_and(|x| same(&st.mats[x], &st.mats[first]))).then_some(first)
    }).collect();
    let g = Vec3::new(fs.gap, fs.gap, fs.gap);
    // (in the figure's frame: which pairs and points are asked does not depend on how the figure stands in the world)
    let rest_boxes: Vec<(Vec3, Vec3)> = (0..count).map(|k| fs.bounds(b, k, &b.lpos)).collect();
    let boxes: Vec<(Vec3, Vec3)> = (0..count).map(|k| fs.bounds(b, k, &st.lpts)).collect();
    let tree = crate::fitgeom::Tree::new(&boxes);
    let mut posed: Vec<Option<Mesh3>> = vec![None; count];
    let mut cand: Vec<u32> = Vec::new();
    for i in 0..count {
        tree.query(boxes[i].0 - g, boxes[i].1 + g, &mut cand);
        let list: Vec<u32> = cand.iter().copied().filter(|&j| j as usize > i).collect();
        for j in list {
            let ju = j as usize;
            if let (Some(x), Some(y)) = (shell_rigid[i], shell_rigid[ju]) {
                if same(&st.mats[x], &st.mats[y]) {
                    continue;
                }
            }
            // the most generous rule between any two of their parts
            let mut lim = -1.0f64;
            for &pa in &fs.shells[i].1 {
                for &pb in &fs.shells[ju].1 {
                    lim = lim.max(fs.allow[pa as usize * n + pb as usize]);
                }
            }
            if lim == f64::INFINITY {
                continue;
            }
            // (where the two meet, at rest or in the pose, everything moves as one: they fit as at rest)
            if fs.moves_as_one(b, st, [rest_boxes[i], rest_boxes[ju]], [boxes[i], boxes[ju]], i, ju) {
                continue;
            }
            for k in [i, ju] {
                if posed[k].is_none() {
                    posed[k] = Some(fs.tree(b, k, &st.lpts));
                }
                if fs.rest[k].is_none() {
                    fs.rest[k] = Some(fs.tree(b, k, &b.lpos));
                }
            }
            // every point of one near the other, deeper inside it in the pose than at rest (the same point): the most
            let mut worst: Option<(f64, f64, usize)> = None;
            for (x, y) in [(i, ju), (ju, i)] {
                if !fs.shells[y].2 {
                    continue;
                }
                let (Some(py), Some(ry)) = (&posed[y], &fs.rest[y]) else { continue };
                let (lo, hi) = (boxes[y].0 - g, boxes[y].1 + g);
                for &v in &fs.shell_points[x] {
                    let p = st.lpts[v as usize];
                    if p.x < lo.x || p.y < lo.y || p.z < lo.z || p.x > hi.x || p.y > hi.y || p.z > hi.z {
                        continue;
                    }
                    let dp = FitState::depth(py, p);
                    if dp <= fs.tol {
                        continue;
                    }
                    let dr = FitState::depth(ry, b.lpos[v as usize]);
                    // (a piece set into another at rest, as a boot into the trousers, may go a quarter deeper)
                    if dp - dr > fs.tol.max(0.25 * dr) && dp > lim && worst.is_none_or(|w| dp - dr > w.0 - w.1) {
                        worst = Some((dp, dr, v as usize));
                    }
                }
            }
            let Some((d, d0, wv)) = worst else { continue };
            let at = st.pts[wv];
            // the parts at the place: the nearest point of each shell's parts
            let parts_of = |k: usize| -> Vec<u32> { fs.shells[k].1.iter().map(|&q| b.parts[q as usize]).collect() };
            let (si, sj) = (parts_of(i), parts_of(ju));
            let nearest = |set: &[u32]| -> usize {
                let mut v0 = usize::MAX;
                let mut best = f64::INFINITY;
                for v in 0..b.pos.len() {
                    if set.contains(&b.part_of[v]) {
                        let dd = (st.pts[v] - at).length_sq();
                        if dd < best {
                            best = dd;
                            v0 = v;
                        }
                    }
                }
                v0
            };
            let (vi, vj) = (nearest(&si), nearest(&sj));
            if vi == usize::MAX || vj == usize::MAX {
                continue;
            }
            // (named the smaller piece first, as the fit check does)
            let size = |k: usize| (boxes[k].1 - boxes[k].0).length();
            let (v0, v1) = if size(i) <= size(ju) { (vi, vj) } else { (vj, vi) };
            let pa = b.part_of[v0];
            let parts: Vec<u32> = si.iter().chain(&sj).copied().collect();
            let mut f = finding(cx, Kind::Penetrates, pose, pa, d, v0, at);
            f.other = Some(b.part_of[v1]);
            f.base = d0;
            f.count = 1;
            f.points = (0..b.pos.len() as u32).filter(|&v| parts.contains(&b.part_of[v as usize]) && (st.pts[v as usize] - at).length() < (3.0 * d).max(0.02)).take(KEEP).collect();
            out.push(f);
        }
    }
}

/// Außerhalb des Gelenks: a pose of the model or of the script that turns a joint beyond its range (a finger bent
/// backwards, a wrist twisted further than a wrist turns)
pub fn ranges(cx: &Cx, pose: usize, info: &PoseInfo, st: &PoseState, out: &mut Vec<Finding>) {
    let b = cx.body;
    for &bj in &info.moved {
        let Some((front, lim, at)) = crate::motion::range_of(b, cx.rules, bj) else { continue };
        let q = info.pose.local[bj].rot;
        let (bend, side, tw) = crate::motion::split_turn(b, bj, q, front);
        let checks = [(bend, lim[0], 0u8), (-bend, lim[1], 1), (abs(side), lim[2], 2), (abs(tw), lim[3], 3)];
        let mut worst: Option<(f64, f64, u8)> = None;
        for (angle, l, note) in checks {
            if front.is_none() && note != 0 && note != 3 {
                continue;
            }
            if angle > l + crate::motion::RANGE_SLACK && worst.is_none_or(|w| angle - l > w.0 - w.1) {
                worst = Some((angle, l, note));
            }
        }
        let Some((angle, l, note)) = worst else { continue };
        // the bone's points (the sheet draws them)
        let v0 = (0..b.pos.len()).find(|&v| b.owner[v] as usize == bj).unwrap_or(0);
        let head_pose = b.obj.place.apply(gv(st.tf[bj].pos));
        let mut f = finding(cx, Kind::Range, pose, bj as u32, angle, v0, head_pose);
        f.at = b.head[bj];
        f.base = l;
        f.note = note;
        f.bones = vec![(bj as u32, 0.0)];
        f.count = 1;
        f.points = (0..b.pos.len() as u32).filter(|&v| b.owner[v as usize] as usize == bj).take(KEEP).collect();
        if let Some(at) = at {
            f.limit = Some((l, at));
        }
        out.push(f);
    }
}

/// Gewicht fremd (rest): a weight of at least `leak` on a bone the point lies farther from than that bone's joint
/// reach (`falloff` times its thickness); by the region and the bone; another limb when the two bones are three or more
/// steps apart in the tree
pub fn leaks(cx: &Cx, pose: usize, out: &mut Vec<Finding>) {
    let b = cx.body;
    let nb = b.names.len();
    // (region, bone) -> tally of the weights, the worst's distance
    let mut keys: Vec<((u32, u32), Tally, f64)> = Vec::new();
    for v in 0..b.pos.len() {
        let o = b.owner[v];
        for k in 0..4 {
            let (j, w) = (b.joints[v][k] as usize, b.weights[v][k]);
            if w < cx.opt.leak || j as u32 == o || j >= nb {
                continue;
            }
            let d = mg::seg_dist(b.lpos[v], b.lhead[j], b.ltail[j]).0;
            if d <= cx.opt.falloff * b.radius[j] {
                continue;
            }
            let key = (o, j as u32);
            let i = match keys.iter().position(|x| x.0 == key) {
                Some(i) => i,
                None => {
                    keys.push((key, Tally::default(), 0.0));
                    keys.len() - 1
                }
            };
            let before = keys[i].1.worst;
            keys[i].1.add(v, w);
            if keys[i].1.count == 1 || w > before {
                keys[i].2 = d;
            }
        }
    }
    keys.sort_by(|a, b| a.0.cmp(&b.0));
    for ((o, j), t, d) in keys {
        let mut f = finding(cx, Kind::Leak, pose, o, t.worst, t.at, b.pos[t.at]);
        f.bones = vec![(j, t.worst)];
        f.base = d;
        f.angle = d / b.radius[j as usize];
        f.count = t.count;
        f.points = t.points;
        f.note = (b.steps(o as usize, j as usize) >= 3) as u8;
        out.push(f);
    }
}

/// Gelenk daneben (rest): where the weight of a joint's child reaches half (the points between 35 and 65 % near the
/// axis, their median along it) lies farther from the joint than a third of the limb's thickness (at least 1.5 mm):
/// the limb then bends beside its joint.  Joints whose bones meet at less than 50 degrees (elbow, wrist, knee, the
/// finger joints, the spine), with points of both.
pub fn joints(cx: &Cx, pose: usize, out: &mut Vec<Finding>) {
    let b = cx.body;
    for bj in 0..b.names.len() {
        let Some(p) = b.parent[bj] else { continue };
        if !b.deform[p] || !b.deform[bj] {
            continue;
        }
        let (dp, db) = (b.ldir(p), b.ldir(bj));
        if dp.dot(db) < geom::math::cos(50.0 / DEG) {
            continue;
        }
        let a = (dp + db).normalize_or_zero();
        let c = b.lhead[bj];
        let r = b.radius[bj];
        let mut ss: Vec<f64> = Vec::new();
        let mut pts: Vec<u32> = Vec::new();
        let mut owners = [false, false];
        for v in 0..b.pos.len() {
            let o = b.owner[v] as usize;
            let mine = b.below(o, bj);
            if o != p && !mine {
                continue;
            }
            let q = b.lpos[v] - c;
            let s = q.dot(a);
            if abs(s) > 3.0 * r || (q - a * s).length() > 2.0 * r {
                continue;
            }
            owners[mine as usize] = true;
            let w = b.weight_below(v, bj);
            if (0.35..=0.65).contains(&w) {
                ss.push(s);
                if pts.len() < KEEP {
                    pts.push(v as u32);
                }
            }
        }
        if ss.len() < 4 || !(owners[0] && owners[1]) {
            continue;
        }
        let s50 = mg::median(&mut ss);
        let tol = (r / 3.0).max(0.0015);
        if abs(s50) <= tol {
            continue;
        }
        let v0 = pts[0] as usize;
        let mut f = finding(cx, Kind::Joint, pose, bj as u32, abs(s50), v0, b.pos[v0]);
        f.at = b.obj.place.apply(c + a * s50);
        f.at_pose = f.at;
        f.bones = vec![(p as u32, 0.5), (bj as u32, 0.5)];
        f.base = r;
        f.note = (s50 < 0.0) as u8;
        f.count = ss.len();
        f.points = pts;
        out.push(f);
    }
}

/// Knochen daneben (rest): a bone that runs outside the limb it moves: points at a quarter, half and three quarters
/// of it outside the closed surface where most of its points lie (rays' parity), farther from it than a sixth of
/// the limb's thickness (at least 1 mm); bones whose points are all bound to them alone (an eye) are not asked
pub fn bones_outside(cx: &Cx, pose: usize, out: &mut Vec<Finding>) {
    let b = cx.body;
    let meshes = crate::motion::surface_meshes(b, &b.lpos);
    let closed = surfaces_closed(b);
    for j in 0..b.names.len() {
        if !b.deform[j] {
            continue;
        }
        // the surface of most of its blended points
        let mut count = vec![0usize; b.surfaces];
        let mut pts: Vec<u32> = Vec::new();
        for v in 0..b.pos.len() {
            if b.owner[v] as usize == j && b.heat[v] && b.weights[v][0] < 0.999 {
                count[b.surface_of[v] as usize] += 1;
                if pts.len() < KEEP {
                    pts.push(v as u32);
                }
            }
        }
        let Some((si, &n)) = count.iter().enumerate().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(&a.0))) else { continue };
        if n < 10 {
            continue;
        }
        let m = &meshes[si];
        let tol = (b.radius[j] / 6.0).max(0.001);
        let mut worst: Option<(f64, f64, Vec3)> = None;
        for t in [0.25, 0.5, 0.75] {
            let p = b.lhead[j] + (b.ltail[j] - b.lhead[j]) * t;
            // (inside any closed surface of the body: a neck bone in the torso's surface, though most of its points
            // are the head's)
            if meshes.iter().enumerate().any(|(k, mk)| closed[k] && mk.inside(p)) {
                continue;
            }
            let Some((_, _, d)) = m.closest(p, f64::INFINITY, 0.0) else { continue };
            if d > tol && worst.is_none_or(|w| d > w.0) {
                worst = Some((d, t, p));
            }
        }
        let Some((d, t, p)) = worst else { continue };
        let v0 = pts[0] as usize;
        let p = b.obj.place.apply(p);
        let mut f = finding(cx, Kind::Bone, pose, j as u32, d, v0, p);
        f.at = p;
        f.base = b.radius[j];
        f.angle = t;
        f.note = 2;
        f.bones = vec![(j as u32, 0.0)];
        f.count = 1;
        f.points = pts;
        out.push(f);
    }
}

/// per surface of the body: every edge between exactly two of its triangles
fn surfaces_closed(b: &Body) -> Vec<bool> {
    let mut edges: Vec<Vec<(u32, u32)>> = vec![Vec::new(); b.surfaces];
    for (t, tri) in b.tris.iter().enumerate() {
        for k in 0..3 {
            let (x, y) = (tri[k], tri[(k + 1) % 3]);
            edges[b.tri_surface[t] as usize].push((x.min(y), x.max(y)));
        }
    }
    edges
        .into_iter()
        .map(|mut e| {
            e.sort_unstable();
            let mut k = 0;
            while k < e.len() {
                let mut n = k;
                while n < e.len() && e[n] == e[k] {
                    n += 1;
                }
                if n - k != 2 {
                    return false;
                }
                k = n;
            }
            !e.is_empty()
        })
        .collect()
}

/// Knochen daneben (rest): a finger whose surface ends before three quarters of its last bone or beyond 1.3 times it
pub fn lengths(cx: &Cx, pose: usize, out: &mut Vec<Finding>) {
    let b = cx.body;
    for f in ["thumb", "index", "middle", "ring", "pinky"] {
        for sfx in ["_l", "_r"] {
            let chain: Vec<Option<usize>> = (1..=3).map(|k| b.find(&alloc::format!("{f}_0{k}{sfx}"))).collect();
            let [Some(b1), Some(b2), Some(b3)] = [chain[0], chain[1], chain[2]] else { continue };
            let u = b.ldir(b3);
            let l = (b.ltail[b3] - b.lhead[b3]).length();
            let mut tip = f64::NEG_INFINITY;
            let mut at = usize::MAX;
            let mut pts: Vec<u32> = Vec::new();
            for v in 0..b.pos.len() {
                let o = b.owner[v] as usize;
                if o != b1 && o != b2 && o != b3 {
                    continue;
                }
                let s = (b.lpos[v] - b.lhead[b3]).dot(u);
                if o == b3 && pts.len() < KEEP {
                    pts.push(v as u32);
                }
                if s > tip {
                    tip = s;
                    at = v;
                }
            }
            if at == usize::MAX || !(l > 0.0) {
                continue;
            }
            let (amount, note) = if tip < 0.75 * l {
                (l - tip, 0u8)
            } else if tip > 1.3 * l {
                (tip - l, 1u8)
            } else {
                continue;
            };
            let mut fd = finding(cx, Kind::Bone, pose, b3 as u32, amount, at, b.pos[at]);
            fd.base = l;
            fd.angle = tip;
            fd.note = note;
            fd.bones = vec![(b3 as u32, 0.0)];
            fd.count = 1;
            fd.points = pts;
            out.push(fd);
        }
    }
}

/// how well a pose shows a rest finding: the leaking bone's move at the worst point; for a joint or a finger how far
/// the pose turns the bone and its parent
pub fn show_score(cx: &Cx, f: &Finding, info: &PoseInfo, st: &PoseState) -> f64 {
    let b = cx.body;
    match f.kind {
        Kind::Leak => {
            let o = f.region as usize;
            let j = f.bones[0].0 as usize;
            let p = f.at;
            f.bones[0].1 * (st.mats[j].apply(p) - st.mats[o].apply(p)).length()
        }
        _ => {
            let bj = f.region as usize;
            let mut s = mg::quat_deg(info.pose.local[bj].rot);
            if let Some(p) = b.parent[bj] {
                s += 0.5 * mg::quat_deg(info.pose.local[p].rot);
            }
            s
        }
    }
}

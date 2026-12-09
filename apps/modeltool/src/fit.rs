// fit -- (GAME2 quality round) how the pieces of a model fit together: the check that finds what a person sees as
// "something overlaps, is shifted, or a part is missing" before anyone looks at pictures.  A piece is one connected
// shell of a part's mesh (a part merged from many boxes has many pieces; the parts of one model.surface are welded
// into one first, as the topology checks take them), posed where the model has a pose.  Between every two pieces
// whose boxes come within the contact tolerance the check measures:
//
//   - contact: the surfaces come within `gap` (2 mm) of each other, or cross;
//   - penetration (durchdringt): how far the surface of one lies inside the other, a closed solid: the largest
//     distance to the other's surface of a point of the one's surface inside the other (points on a grid of the
//     part of the surface in the overlap, 2 to 20 mm apart); deeper than `depth` (2 mm) is a finding unless a rule
//     of the script allows it;
//   - hidden (verdeckt): a piece lies completely inside another closed piece (nothing of it can be seen), or two
//     pieces lie on each other (deckungsgleich);
//
// and over all of them:
//
//   - floating (schwebt): a group of pieces that touch each other but nothing that reaches the ground (the lowest
//     point of the model), with the gap to the nearest other piece;
//   - a free end (Ende frei): a straight bar (a closed piece at least five times longer than thick that fills most of
//     its box along its axis) one of whose ends touches nothing, as a muntin that stops in the middle of a pane;
//   - an empty opening (Öffnung leer): a hole through a flat wall (an inner border of a flat face whose middle a ray
//     passes in both directions without meeting the wall) through which a ray at its middle and at four points
//     around it meets nothing within 30 cm of the wall: no glass, no frame, no door.
//
// The script states what is meant (host.rs, model.allow / exempt / expect_fit): pieces of two parts may pass through
// each other (to a depth), a part may float, end free, lie hidden, an opening may stay open.  Parts are named by
// their names with * as a wildcard, or @material.  The result does not depend on the order of anything: pieces in
// the order of their parts, pairs in ascending order, every tree and search in a fixed order, no hashing, no clock
// in the result (the time goes to the report's timing).

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use geom::{Mesh, Vec3};
use script::Position;

use crate::fitgeom::{self, Groups, Mesh3, Tree, Tri};
use crate::host::Model;
use crate::json::J;

/// the contact tolerance: surfaces closer than this touch (metres)
pub const GAP: f64 = 0.002;
/// the penetration tolerance: a surface less deep than this in another counts as touching (a sole pressed 2 mm into the
/// pavement by the pose is no defect anyone sees)
pub const DEPTH: f64 = 0.003;
/// an opening of a wall: at least this wide and high (a window, a door; smaller holes are a pipe's end, a ring)
const OPENING_MIN: f64 = 0.2;
/// an opening is filled when a ray through it meets something within this distance of the wall
const OPENING_REACH: f64 = 0.3;
/// a bar: at least this many times longer than thick
const BAR_RATIO: f64 = 5.0;

/// the kinds of findings
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Penetrates,
    Floats,
    Hidden,
    Coincident,
    FreeEnd,
    Open,
}

pub const KINDS: [Kind; 6] = [Kind::Penetrates, Kind::Floats, Kind::Hidden, Kind::Coincident, Kind::FreeEnd, Kind::Open];

impl Kind {
    /// the key in the script (model.exempt) and in the JSON
    pub fn key(self) -> &'static str {
        match self {
            Kind::Penetrates => "penetrates",
            Kind::Floats => "floats",
            Kind::Hidden => "hidden",
            Kind::Coincident => "coincident",
            Kind::FreeEnd => "free_end",
            Kind::Open => "open",
        }
    }

    /// the word of the report
    pub fn text(self) -> &'static str {
        match self {
            Kind::Penetrates => "durchdringt",
            Kind::Floats => "schwebt",
            Kind::Hidden => "verdeckt",
            Kind::Coincident => "deckungsgleich",
            Kind::FreeEnd => "Ende frei",
            Kind::Open => "Öffnung leer",
        }
    }

    pub fn bit(self) -> u8 {
        1 << (self as u8)
    }

    pub fn from_key(s: &str) -> Option<Kind> {
        KINDS.iter().copied().find(|k| k.key() == s)
    }
}

/// model.allow: pieces of parts matching `a` and `b` may pass through each other up to `depth` metres (infinite: any
/// depth)
#[derive(Clone, Debug, PartialEq)]
pub struct Allow {
    pub a: Vec<String>,
    pub b: Vec<String>,
    pub depth: f64,
    pub at: Position,
}

/// model.exempt: the parts matching `parts` may show these kinds (bits of Kind)
#[derive(Clone, Debug, PartialEq)]
pub struct Exempt {
    pub parts: Vec<String>,
    pub kinds: u8,
    pub at: Position,
}

/// model.expect_fit: the check belongs to the model's own checks, with these tolerances
#[derive(Clone, Debug, PartialEq)]
pub struct Expect {
    pub gap: f64,
    pub depth: f64,
    pub at: Position,
}

/// what the script says about the fit of its parts
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rules {
    pub allows: Vec<Allow>,
    pub exempts: Vec<Exempt>,
    pub expect: Option<Expect>,
}

/// the tolerances of a run
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub gap: f64,
    pub depth: f64,
}

impl Options {
    /// the script's (model.expect_fit) or the defaults
    pub fn of(rules: &Rules) -> Options {
        match &rules.expect {
            Some(e) => Options { gap: e.gap, depth: e.depth },
            None => Options { gap: GAP, depth: DEPTH },
        }
    }
}

/// whether `name` matches `pat` (`*` stands for any characters, also none)
pub fn glob(pat: &str, name: &str) -> bool {
    let (p, n) = (pat.as_bytes(), name.as_bytes());
    let (mut i, mut j) = (0usize, 0usize);
    let (mut star, mut mark) = (usize::MAX, 0usize);
    while j < n.len() {
        if i < p.len() && p[i] != b'*' && p[i] == n[j] {
            i += 1;
            j += 1;
        } else if i < p.len() && p[i] == b'*' {
            star = i;
            mark = j;
            i += 1;
        } else if star != usize::MAX {
            i = star + 1;
            mark += 1;
            j = mark;
        } else {
            return false;
        }
    }
    while i < p.len() && p[i] == b'*' {
        i += 1;
    }
    i == p.len()
}

/// whether a pattern (a part's name, or @material) matches a part with this name and material
pub(crate) fn matches(pat: &str, name: &str, material: &str) -> bool {
    match pat.strip_prefix('@') {
        Some(m) => glob(m, material),
        None => glob(pat, name),
    }
}

/// one piece: a connected shell of a part (or of the welded parts of one model.surface)
#[derive(Clone, Debug, Default)]
pub struct Piece {
    /// the parts it is made of, ascending
    pub parts: Vec<u32>,
    /// the part of each triangle
    pub tri_part: Vec<u32>,
    pub mesh: Mesh3,
    /// every edge between exactly two of its triangles: a solid with an inside
    pub closed: bool,
}

impl Piece {
    pub fn lo(&self) -> Vec3 {
        self.mesh.lo
    }

    pub fn hi(&self) -> Vec3 {
        self.mesh.hi
    }
}

/// The pieces of a model: each part's mesh (`meshes`: the parts posed, in the order of the model's parts) split into
/// its connected shells; the parts of one model.surface welded into one mesh first.
pub fn pieces(model: &Model, meshes: &[Mesh]) -> Vec<Piece> {
    let n = model.parts.len();
    // the groups: a surface's parts together (each part in its first surface), every other part alone; ordered by
    // their first part
    let mut group_of = vec![usize::MAX; n];
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for names in &model.surfaces {
        let ids: Vec<usize> = (0..n).filter(|&i| names.contains(&model.parts[i].name) && group_of[i] == usize::MAX).collect();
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
    for i in 0..n {
        match group_of[i] {
            usize::MAX => order.push(vec![i]),
            g if !done[g] => {
                done[g] = true;
                order.push(groups[g].clone());
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for ids in order {
        let (mesh, tri_part): (Mesh, Vec<u32>) = if ids.len() == 1 {
            (meshes[ids[0]].clone(), vec![ids[0] as u32; meshes[ids[0]].triangle_count()])
        } else {
            let refs: Vec<&Mesh> = ids.iter().map(|&i| &meshes[i]).collect();
            let mut tp = Vec::new();
            for &i in &ids {
                tp.extend(core::iter::repeat_n(i as u32, meshes[i].triangle_count()));
            }
            (Mesh::merge(&refs).unwrap_or_default().weld(0.0), tp)
        };
        split(&mesh, &tri_part, &mut out);
    }
    out
}

/// a mesh's connected shells (triangles sharing a point) as pieces, in the order of their first triangle
fn split(mesh: &Mesh, tri_part: &[u32], out: &mut Vec<Piece>) {
    let tris = mesh.triangle_count();
    if tris == 0 {
        return;
    }
    let mut g = Groups::new(mesh.point_count());
    for t in 0..tris {
        let c = mesh.triangle(t);
        let p = [mesh.points[c[0] as usize], mesh.points[c[1] as usize], mesh.points[c[2] as usize]];
        g.unite(p[0], p[1]);
        g.unite(p[0], p[2]);
    }
    // the shell of each triangle by its root, numbered in the order of first appearance
    let mut shell_of_root = vec![u32::MAX; mesh.point_count()];
    let mut shells: Vec<Vec<u32>> = Vec::new();
    for t in 0..tris {
        let c = mesh.triangle(t);
        let r = g.find(mesh.points[c[0] as usize]) as usize;
        if shell_of_root[r] == u32::MAX {
            shell_of_root[r] = shells.len() as u32;
            shells.push(Vec::new());
        }
        shells[shell_of_root[r] as usize].push(t as u32);
    }
    for list in shells {
        let mut corners: Vec<Tri> = Vec::with_capacity(list.len());
        let mut tp: Vec<u32> = Vec::with_capacity(list.len());
        let mut edges: Vec<(u32, u32)> = Vec::with_capacity(list.len() * 3);
        for &t in &list {
            let t = t as usize;
            corners.push(mesh.corners(t));
            tp.push(tri_part[t]);
            let c = mesh.triangle(t);
            let p = [mesh.points[c[0] as usize], mesh.points[c[1] as usize], mesh.points[c[2] as usize]];
            for k in 0..3 {
                let (a, b) = (p[k], p[(k + 1) % 3]);
                edges.push((a.min(b), a.max(b)));
            }
        }
        edges.sort_unstable();
        let mut closed = true;
        let mut k = 0;
        while k < edges.len() {
            let mut e = k;
            while e < edges.len() && edges[e] == edges[k] {
                e += 1;
            }
            if e - k != 2 {
                closed = false;
                break;
            }
            k = e;
        }
        let mut parts = tp.clone();
        parts.sort_unstable();
        parts.dedup();
        out.push(Piece { parts, tri_part: tp, mesh: Mesh3::new(corners), closed });
    }
}

/// a finding
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub kind: Kind,
    /// the part (index into the model's parts) and its piece
    pub a: u32,
    pub piece_a: u32,
    /// the other part and piece (None: the ground, or nothing)
    pub b: Option<u32>,
    pub piece_b: Option<u32>,
    /// metres: the depth (durchdringt), the gap (schwebt), how deep the shallowest point lies (verdeckt), the bar's
    /// length (Ende frei), the opening's width (Öffnung leer)
    pub amount: f64,
    /// the place (on piece a) and the point it refers to (on piece b, the ground, or the same)
    pub at: Vec3,
    pub to: Vec3,
    /// a rule that allows less than this: its depth and where it is stated
    pub limit: Option<(f64, Position)>,
    /// (schwebt) the pieces of the floating group and the part of each
    pub members: Vec<u32>,
    pub member_parts: Vec<u32>,
}

/// what a run of the check gives
pub struct Outcome {
    pub findings: Vec<Finding>,
    pub pieces: Vec<Piece>,
    pub options: Options,
    /// pairs of pieces whose boxes came within the tolerance, of them in contact, penetrations the rules allow
    pub pairs: usize,
    pub contacts: usize,
    pub allowed: usize,
    /// findings the rules left out (model.exempt)
    pub exempted: usize,
    /// the ground: the lowest point of the model
    pub ground: f64,
    /// microseconds (not part of the result: the report's timing)
    pub us: u64,
    /// triangles checked
    pub triangles: usize,
    /// microseconds of the phases: pieces, distances, depths, hidden pieces, floating groups, free ends, openings
    /// (shown by --stilprobe, which the browser's build does not have)
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub phase_us: [u64; 7],
}

/// the rules resolved for the parts: a class per distinct name and material
struct Table {
    class_of: Vec<u32>,
    classes: usize,
    /// per pair of classes: the depth allowed (negative: no rule), and the rule
    depth: Vec<f64>,
    rule: Vec<u32>,
    /// per class: the kinds exempted
    exempt: Vec<u8>,
}

impl Table {
    fn new(model: &Model, rules: &Rules) -> Table {
        let mut keys: Vec<(&str, &str)> = Vec::new();
        let mut class_of = Vec::with_capacity(model.parts.len());
        for p in &model.parts {
            let key = (p.name.as_str(), model.materials[p.material].name.as_str());
            let c = match keys.iter().position(|k| *k == key) {
                Some(c) => c,
                None => {
                    keys.push(key);
                    keys.len() - 1
                }
            };
            class_of.push(c as u32);
        }
        let nc = keys.len();
        let mut depth = vec![-1.0f64; nc * nc];
        let mut rule = vec![u32::MAX; nc * nc];
        let hit = |pats: &[String], k: (&str, &str)| pats.iter().any(|p| matches(p, k.0, k.1));
        for (ri, r) in rules.allows.iter().enumerate() {
            let ma: Vec<bool> = keys.iter().map(|&k| hit(&r.a, k)).collect();
            let mb: Vec<bool> = keys.iter().map(|&k| hit(&r.b, k)).collect();
            for i in 0..nc {
                for j in 0..nc {
                    if (ma[i] && mb[j]) || (ma[j] && mb[i]) {
                        let at = i * nc + j;
                        // (the most generous rule wins)
                        if r.depth > depth[at] {
                            depth[at] = r.depth;
                            rule[at] = ri as u32;
                        }
                    }
                }
            }
        }
        let mut exempt = vec![0u8; nc];
        for e in &rules.exempts {
            for (c, &k) in keys.iter().enumerate() {
                if hit(&e.parts, k) {
                    exempt[c] |= e.kinds;
                }
            }
        }
        Table { class_of, classes: nc, depth, rule, exempt }
    }

    /// the depth the rules allow between two parts (negative: none) and the rule
    fn allowed(&self, a: u32, b: u32) -> (f64, u32) {
        let at = self.class_of[a as usize] as usize * self.classes + self.class_of[b as usize] as usize;
        (self.depth[at], self.rule[at])
    }

    fn exempt(&self, part: u32, k: Kind) -> bool {
        self.exempt[self.class_of[part as usize] as usize] & k.bit() != 0
    }
}

/// the deepest point of one piece's surface inside another
#[derive(Clone, Copy, Debug)]
struct Deep {
    depth: f64,
    at: Vec3,
    on: Vec3,
    part_a: u32,
    part_b: u32,
    rule: u32,
}

/// the largest extent of a box
fn extent(lo: Vec3, hi: Vec3) -> f64 {
    let s = hi - lo;
    s.x.max(s.y).max(s.z)
}

/// The deepest point of a's surface inside b (closed) deeper than `tol` that no rule allows: the surface in the
/// overlap of the boxes (b's shrunk by `tol`: a point deeper than that lies there) on a coarse grid (a sixth of the
/// overlap, 3 to 30 mm, coarser when that gives more than about 600 points); then on a fine grid (a sixth of that, at
/// least 1 mm, at most about 300 points) around each of the four deepest points that could hide the deepest of all (within three quarters of a
/// coarse step of the deepest: the depth changes by at most the distance moved), and on a finer one (a fifth, at least
/// 0.3 mm, about 200 points) around the deepest found.  Each point's distance to b's surface, and inside or not.  The second value: a
/// rule allowed some point.
fn depth_in(a: &Piece, b: &Piece, tol: f64, table: &Table) -> (Option<Deep>, bool) {
    let lo = a.lo().max(b.lo() + Vec3::new(tol, tol, tol));
    let hi = a.hi().min(b.hi() - Vec3::new(tol, tol, tol));
    if lo.x > hi.x || lo.y > hi.y || lo.z > hi.z {
        return (None, false);
    }
    let mut polys: Vec<(Vec<Vec3>, u32)> = Vec::new();
    for (t, tri) in a.mesh.tris.iter().enumerate() {
        let (tlo, thi) = fitgeom::tri_box(tri);
        if !fitgeom::boxes_meet(tlo, thi, lo, hi) {
            continue;
        }
        let poly = fitgeom::clip_to_box(tri, lo, hi);
        if !poly.is_empty() {
            polys.push((poly, a.tri_part[t]));
        }
    }
    if polys.is_empty() {
        return (None, false);
    }
    let refs: Vec<&[Vec3]> = polys.iter().map(|p| p.0.as_slice()).collect();
    let coarse = fitgeom::spacing_for(&refs, (extent(lo, hi) / 6.0).clamp(0.003, 0.03), 600);
    let mut allowed = false;
    let mut cands: Vec<Deep> = Vec::new();
    let margin = coarse * 0.75;
    let mut best = scan(&polys, coarse, b, tol, table, None, &mut allowed, margin, &mut cands);
    let Some(first) = best else { return (None, allowed) };
    // the seeds of the fine grids: the deepest candidates, a coarse step apart
    cands.retain(|c| c.depth > first.depth - margin);
    cands.sort_by(|x, y| y.depth.total_cmp(&x.depth).then(x.at.key().cmp(&y.at.key())));
    let mut seeds: Vec<Vec3> = Vec::new();
    for c in &cands {
        if seeds.len() >= 4 {
            break;
        }
        if seeds.iter().all(|s| (*s - c.at).length() > coarse) {
            seeds.push(c.at);
        }
    }
    let fine = (coarse / 6.0).max(0.001);
    if fine < coarse {
        for s in seeds {
            best = refine(&polys, s, coarse * 1.5, fine, 300, (lo, hi), b, tol, table, best, &mut allowed);
        }
        if let Some(d) = best {
            let finest = (fine / 5.0).max(0.0003);
            best = refine(&polys, d.at, fine * 1.5, finest, 200, (lo, hi), b, tol, table, best, &mut allowed);
        }
    }
    (best, allowed)
}

/// scan the polygons cut to a box of half size r around `centre` (and the region) on a grid of `spacing` (at most about
/// `cap` points)
#[allow(clippy::too_many_arguments)]
fn refine(polys: &[(Vec<Vec3>, u32)], centre: Vec3, r: f64, spacing: f64, cap: usize, region: (Vec3, Vec3), b: &Piece, tol: f64, table: &Table, best: Option<Deep>, allowed: &mut bool) -> Option<Deep> {
    let rv = Vec3::new(r, r, r);
    let (flo, fhi) = ((centre - rv).max(region.0), (centre + rv).min(region.1));
    let near: Vec<(Vec<Vec3>, u32)> = polys.iter().map(|(p, pa)| (fitgeom::clip_to_box(p, flo, fhi), *pa)).filter(|(p, _)| !p.is_empty()).collect();
    let refs: Vec<&[Vec3]> = near.iter().map(|p| p.0.as_slice()).collect();
    let spacing = fitgeom::spacing_for(&refs, spacing, cap);
    scan(&near, spacing, b, tol, table, best, allowed, 0.0, &mut Vec::new())
}

/// (the checks) the depth of a's surface in b without rules: the deepest point inside b deeper than `tol`
pub fn depth_of(a: &Piece, b: &Piece, tol: f64) -> Option<f64> {
    deepest_of(a, b, tol).map(|d| d.0)
}

/// (GAME2 quality round 2, the motion check) depth_of with the place: (the depth, the point of a's surface)
pub fn deepest_of(a: &Piece, b: &Piece, tol: f64) -> Option<(f64, Vec3)> {
    let n = 1 + a.parts.iter().chain(&b.parts).copied().max().unwrap_or(0) as usize;
    let table = Table { class_of: (0..n as u32).collect(), classes: n, depth: vec![-1.0; n * n], rule: vec![u32::MAX; n * n], exempt: vec![0; n] };
    depth_in(a, b, tol, &table).0.map(|d| (d.depth, d.at))
}

/// The points of the polygons on a grid of `spacing`: the deepest inside b that no rule allows, starting from `best`;
/// with a `margin`, every such point less than that shallower than the deepest so far goes to `cands` too.
#[allow(clippy::too_many_arguments)]
fn scan(polys: &[(Vec<Vec3>, u32)], spacing: f64, b: &Piece, tol: f64, table: &Table, mut best: Option<Deep>, allowed: &mut bool, margin: f64, cands: &mut Vec<Deep>) -> Option<Deep> {
    let mut pts: Vec<Vec3> = Vec::new();
    for (poly, pa) in polys {
        pts.clear();
        fitgeom::sample_polygon(poly, spacing, &mut pts);
        for &p in &pts {
            let Some((t, q, d)) = b.mesh.closest(p, f64::INFINITY, tol) else { continue };
            if d <= tol || best.is_some_and(|x| d <= x.depth - margin) {
                continue;
            }
            let pb = b.tri_part[t as usize];
            let (limit, rule) = table.allowed(*pa, pb);
            if limit >= d {
                if !*allowed && b.mesh.inside_near(p, t, q) {
                    *allowed = true;
                }
                continue;
            }
            if !b.mesh.inside_near(p, t, q) {
                continue;
            }
            let deep = Deep { depth: d, at: p, on: q, part_a: *pa, part_b: pb, rule };
            if margin > 0.0 {
                cands.push(deep);
            }
            if best.is_none_or(|x| d > x.depth) {
                best = Some(deep);
            }
        }
    }
    best
}

/// how a piece lies in a closed one: None when part of it can be seen; else (the smallest depth of its points that
/// lie inside, a point of it, the closest point of b to that point): every point of its surface inside b or on b's
/// surface; a depth of 0: it only lies on b's surface (deckungsgleich)
fn hidden_in(a: &Piece, b: &Piece) -> Option<(f64, Vec3, Vec3)> {
    const ON: f64 = 1e-5;
    let refs: Vec<&[Vec3]> = a.mesh.tris.iter().map(|t| t.as_slice()).collect();
    let spacing = fitgeom::spacing_for(&refs, (extent(a.lo(), a.hi()) / 8.0).clamp(0.002, 0.05), 3000);
    let mut pts: Vec<Vec3> = Vec::new();
    let mut shallow: Option<(f64, Vec3, Vec3)> = None;
    let mut any_inside = false;
    for t in &a.mesh.tris {
        pts.clear();
        fitgeom::sample_polygon(t, spacing, &mut pts);
        for &p in &pts {
            let (t, q, d) = b.mesh.closest(p, f64::INFINITY, 0.0)?;
            if d <= ON {
                continue;
            }
            if !b.mesh.inside_near(p, t, q) {
                return None;
            }
            any_inside = true;
            if shallow.is_none_or(|s| d < s.0) {
                shallow = Some((d, p, q));
            }
        }
    }
    if any_inside {
        shallow
    } else {
        let p = a.mesh.tris[0][0];
        Some((0.0, p, p))
    }
}

/// Run the check over the model's parts as `meshes` gives them (posed): the findings in a fixed order (by kind, then
/// by the first piece).
pub fn check(model: &Model, meshes: &[Mesh], rules: &Rules) -> Outcome {
    let t0 = plat::time_us();
    let opt = Options::of(rules);
    let table = Table::new(model, rules);
    let mut ph = [0u64; 7];
    let mut tp = plat::time_us();
    let mut lap = |k: usize, ph: &mut [u64; 7]| {
        let t = plat::time_us();
        ph[k] += t.saturating_sub(tp);
        tp = t;
    };
    let pieces = pieces(model, meshes);
    lap(0, &mut ph);
    let n = pieces.len();
    let triangles = pieces.iter().map(|p| p.mesh.tris.len()).sum();
    let g = Vec3::new(opt.gap, opt.gap, opt.gap);
    let boxes: Vec<(Vec3, Vec3)> = pieces.iter().map(|p| (p.lo(), p.hi())).collect();
    let tree = Tree::new(&boxes);
    // glass hides nothing: a piece inside a see-through one (a mantle in a lantern's glass) can be seen
    let see_through: Vec<bool> = pieces.iter().map(|p| p.parts.iter().any(|&q| model.materials[model.parts[q as usize].material].alpha < 1.0)).collect();
    let mut groups = Groups::new(n);
    let mut findings: Vec<Finding> = Vec::new();
    let (mut pairs, mut contacts, mut allowed) = (0usize, 0usize, 0usize);
    let mut hidden = vec![false; n];
    // the pieces each piece touches (for the free ends)
    let mut touching: Vec<Vec<u32>> = vec![Vec::new(); n];
    let mut cand: Vec<u32> = Vec::new();
    for i in 0..n {
        tree.query(boxes[i].0 - g, boxes[i].1 + g, &mut cand);
        for &j in cand.iter().filter(|&&j| j as usize > i) {
            let j = j as usize;
            pairs += 1;
            let (a, b) = (&pieces[i], &pieces[j]);
            let touch = fitgeom::distance(&a.mesh, &b.mesh, opt.gap * (1.0 + 1e-9), opt.gap).is_some();
            lap(1, &mut ph);
            let inside_box = |x: &Piece, y: &Piece| {
                let (lo, hi) = (y.lo() - g, y.hi() + g);
                x.lo().x >= lo.x && x.lo().y >= lo.y && x.lo().z >= lo.z && x.hi().x <= hi.x && x.hi().y <= hi.y && x.hi().z <= hi.z
            };
            // a piece in a closed one: completely hidden, or lying on it
            let mut hid = [None, None];
            if b.closed && inside_box(a, b) {
                hid[0] = hidden_in(a, b);
            }
            if a.closed && inside_box(b, a) {
                hid[1] = hidden_in(b, a);
            }
            lap(3, &mut ph);
            if touch || hid[0].is_some() || hid[1].is_some() {
                contacts += 1;
                groups.unite(i as u32, j as u32);
                touching[i].push(j as u32);
                touching[j].push(i as u32);
            }
            let both_hidden = matches!((hid[0], hid[1]), (Some(x), Some(y)) if x.0 == 0.0 && y.0 == 0.0);
            for (k, h) in hid.iter().enumerate() {
                let Some((d, at, to)) = *h else { continue };
                let (x, y) = if k == 0 { (i, j) } else { (j, i) };
                // (in glass it is held, and seen)
                if (k == 1 && both_hidden) || see_through[y] {
                    continue;
                }
                hidden[x] = true;
                let (pa, pb) = (pieces[x].parts[0], pieces[y].parts[0]);
                let (lim, _) = table.allowed(pa, pb);
                if lim == f64::INFINITY {
                    allowed += 1;
                    continue;
                }
                let kind = if d == 0.0 { Kind::Coincident } else { Kind::Hidden };
                findings.push(Finding { kind, a: pa, piece_a: x as u32, b: Some(pb), piece_b: Some(y as u32), amount: d, at, to, limit: None, members: Vec::new(), member_parts: Vec::new() });
            }
            if !touch {
                continue;
            }
            // how deep they pass through each other, both ways (a piece found hidden in the other is not measured
            // again that way)
            let unlimited = a.parts.iter().all(|&pa| b.parts.iter().all(|&pb| table.allowed(pa, pb).0 == f64::INFINITY));
            if unlimited {
                allowed += 1;
                continue;
            }
            let mut deepest: Option<(Deep, usize, usize)> = None;
            for (x, y, skip) in [(i, j, hid[0].is_some()), (j, i, hid[1].is_some())] {
                if skip || !pieces[y].closed {
                    continue;
                }
                let (d, ok) = depth_in(&pieces[x], &pieces[y], opt.depth, &table);
                lap(2, &mut ph);
                if ok && d.is_none() {
                    allowed += 1;
                }
                if let Some(d) = d {
                    if deepest.is_none_or(|e| d.depth > e.0.depth) {
                        deepest = Some((d, x, y));
                    }
                }
            }
            if let Some((d, x, y)) = deepest {
                let limit = (d.rule != u32::MAX).then(|| (rules.allows[d.rule as usize].depth, rules.allows[d.rule as usize].at.clone()));
                // named the smaller piece first: it sticks in the larger one (a frame's post in the plinth), whichever
                // surface lies deeper in the other
                let size = |k: usize| (boxes[k].1 - boxes[k].0).length();
                let (pa, pb, xa, yb) = if size(x) <= size(y) { (d.part_a, d.part_b, x, y) } else { (d.part_b, d.part_a, y, x) };
                findings.push(Finding { kind: Kind::Penetrates, a: pa, piece_a: xa as u32, b: Some(pb), piece_b: Some(yb as u32), amount: d.depth, at: d.at, to: d.on, limit, members: Vec::new(), member_parts: Vec::new() });
            }
        }
    }
    lap(2, &mut ph);
    // floating groups: not connected to a piece at the ground
    let ground = boxes.iter().map(|b| b.0.y).fold(f64::INFINITY, f64::min);
    let mut grounded = vec![false; n];
    for i in 0..n {
        if boxes[i].0.y <= ground + opt.gap {
            let r = groups.find(i as u32) as usize;
            grounded[r] = true;
        }
    }
    let mut members: Vec<Vec<u32>> = vec![Vec::new(); n];
    for i in 0..n {
        let r = groups.find(i as u32) as usize;
        if !grounded[r] {
            members[r].push(i as u32);
        }
    }
    let mut floats = vec![false; n];
    for list in members.iter().filter(|m| !m.is_empty()) {
        for &m in list {
            floats[m as usize] = true;
        }
        findings.push(floating(&pieces, &boxes, &tree, list, ground, &opt));
    }
    lap(4, &mut ph);
    // free ends of bars
    for i in 0..n {
        // (a hidden piece cannot be seen, a floating one is found already)
        if hidden[i] || floats[i] {
            continue;
        }
        if let Some(f) = free_end(&pieces, &tree, i, &touching[i], &opt) {
            findings.push(f);
        }
    }
    lap(5, &mut ph);
    // empty openings
    for i in 0..n {
        for f in openings(&pieces, &tree, i) {
            findings.push(f);
        }
    }
    lap(6, &mut ph);
    // the rules' exemptions
    let before = findings.len();
    findings.retain(|f| {
        let ex = |p: u32| table.exempt(p, f.kind);
        let all_members = !f.members.is_empty() && f.members.iter().all(|&m| pieces[m as usize].parts.iter().all(|&p| ex(p)));
        !(ex(f.a) || all_members || (f.kind == Kind::Open && f.b.is_some_and(ex)))
    });
    let exempted = before - findings.len();
    findings.sort_by(|x, y| x.kind.cmp(&y.kind).then(x.piece_a.cmp(&y.piece_a)).then(x.piece_b.cmp(&y.piece_b)));
    Outcome { findings, pieces, options: opt, pairs, contacts, allowed, exempted, ground, us: plat::time_us().saturating_sub(t0), triangles, phase_us: ph }
}

/// a floating group: its nearest other piece or the ground (whichever is nearer), the gap and the place
fn floating(pieces: &[Piece], boxes: &[(Vec3, Vec3)], tree: &Tree, list: &[u32], ground: f64, opt: &Options) -> Finding {
    let (mut lo, mut hi) = boxes[list[0] as usize];
    for &m in list {
        lo = lo.min(boxes[m as usize].0);
        hi = hi.max(boxes[m as usize].1);
    }
    // the ground first: the lowest point of the group
    let mut low = list[0];
    let mut low_p = Vec3::ZERO;
    let mut low_y = f64::INFINITY;
    for &m in list {
        for t in &pieces[m as usize].mesh.tris {
            for p in t {
                if p.y < low_y {
                    low_y = p.y;
                    low = m;
                    low_p = *p;
                }
            }
        }
    }
    let mut best: (f64, u32, Option<u32>, Vec3, Vec3) = (low_y - ground, low, None, low_p, Vec3::new(low_p.x, ground, low_p.z));
    let diag = (hi - lo).length();
    let mut r = (opt.gap * 4.0).max(0.01);
    let mut cand: Vec<u32> = Vec::new();
    loop {
        let rv = Vec3::new(r, r, r);
        tree.query(lo - rv, hi + rv, &mut cand);
        for &c in &cand {
            if list.binary_search(&c).is_ok() {
                continue;
            }
            for &m in list {
                let (ml, mh) = boxes[m as usize];
                let (cl, ch) = boxes[c as usize];
                if !fitgeom::boxes_meet(ml - rv, mh + rv, cl, ch) {
                    continue;
                }
                if let Some((d, p, q)) = fitgeom::distance(&pieces[m as usize].mesh, &pieces[c as usize].mesh, best.0, 0.0) {
                    if d < best.0 {
                        best = (d, m, Some(c), p, q);
                    }
                }
            }
        }
        if best.0 <= r || r > diag * 4.0 + 100.0 {
            break;
        }
        r *= 2.0;
    }
    let (gap, m, other, p, q) = best;
    let a = pieces[m as usize].parts[0];
    Finding { kind: Kind::Floats, a, piece_a: m, b: other.map(|o| pieces[o as usize].parts[0]), piece_b: other, amount: gap, at: p, to: q, limit: None, members: list.to_vec(), member_parts: list.iter().map(|&m| pieces[m as usize].parts[0]).collect() }
}

/// A free end of a straight bar: a closed piece at least BAR_RATIO times longer than its width along its main axis
/// that fills at least half of its box along the axes; an end (the last width of its length, 1 to 10 cm, at most a
/// quarter of it) touches no other piece within the gap and lies in none, while some piece lies within three widths
/// (at least 3 cm) of it: the bar stops just short of something, or in front of it (a muntin in the middle of a pane, a
/// frame's post half way up).  A bar whose end stands free in the air (a lever, a post, a beam's head) is no finding.
fn free_end(pieces: &[Piece], tree: &Tree, i: usize, touching: &[u32], opt: &Options) -> Option<Finding> {
    let p = &pieces[i];
    if !p.closed || p.mesh.tris.len() < 8 {
        return None;
    }
    let mut pts: Vec<Vec3> = Vec::with_capacity(p.mesh.tris.len() * 3);
    for t in &p.mesh.tris {
        pts.extend_from_slice(t);
    }
    pts.sort_unstable_by(|a, b| a.key().cmp(&b.key()));
    pts.dedup_by(|a, b| a.key() == b.key());
    let axes = fitgeom::principal_axes(&pts);
    let span = |ax: Vec3| {
        let (mut a, mut b) = (f64::INFINITY, f64::NEG_INFINITY);
        for q in &pts {
            let s = q.dot(ax);
            a = a.min(s);
            b = b.max(s);
        }
        (a, b)
    };
    let (l0, l1) = span(axes[0]);
    let (w0, w1) = span(axes[1]);
    let (h0, h1) = span(axes[2]);
    let (len, wid, hei) = (l1 - l0, w1 - w0, h1 - h0);
    if !(wid > 0.0 && len >= BAR_RATIO * wid) {
        return None;
    }
    // straight: the volume fills at least half of the box along the axes
    let mut vol = 0.0;
    for t in &p.mesh.tris {
        vol += t[0].dot(t[1].cross(t[2])) / 6.0;
    }
    if geom::math::abs(vol) < 0.5 * len * wid * hei {
        return None;
    }
    let cap = wid.clamp(0.01, 0.1).min(len * 0.25);
    let near = (3.0 * wid).max(0.03);
    let mut cand: Vec<u32> = Vec::new();
    for (end, sign) in [(l0, 1.0), (l1, -1.0)] {
        // the points of this end
        let ends: Vec<Vec3> = pts.iter().copied().filter(|q| (q.dot(axes[0]) - end) * sign <= cap).collect();
        let held = touching.iter().any(|&o| {
            let other = &pieces[o as usize];
            ends.iter().any(|&q| other.mesh.closest(q, opt.gap, opt.gap).is_some() || (other.closed && other.mesh.inside(q)))
        });
        if held {
            continue;
        }
        // something near the end
        let (mut lo, mut hi) = (ends[0], ends[0]);
        for q in &ends {
            lo = lo.min(*q);
            hi = hi.max(*q);
        }
        let r = Vec3::new(near, near, near);
        tree.query(lo - r, hi + r, &mut cand);
        let mut nearest: Option<(f64, Vec3, u32)> = None;
        for &c in &cand {
            if c as usize == i {
                continue;
            }
            for &q in &ends {
                if let Some((_, at, d)) = pieces[c as usize].mesh.closest(q, nearest.map_or(near, |n| n.0), 0.0) {
                    nearest = Some((d, at, c));
                }
            }
        }
        if let Some((_, at, c)) = nearest {
            let mut m = Vec3::ZERO;
            for q in &ends {
                m += *q;
            }
            m = m / ends.len().max(1) as f64;
            return Some(Finding { kind: Kind::FreeEnd, a: p.parts[0], piece_a: i as u32, b: Some(pieces[c as usize].parts[0]), piece_b: Some(c), amount: len, at: m, to: at, limit: None, members: Vec::new(), member_parts: Vec::new() });
        }
    }
    None
}

/// The empty openings of a piece: holes through a flat face (inner borders of the triangles of one plane) whose middle
/// a ray along the face's normal passes in both directions without meeting the piece; each is empty when a ray at its
/// middle and at four points halfway to its border meets nothing within OPENING_REACH of the wall.
fn openings(pieces: &[Piece], tree: &Tree, i: usize) -> Vec<Finding> {
    let p = &pieces[i];
    let mut out = Vec::new();
    if !p.closed || p.mesh.tris.len() < 16 {
        return out;
    }
    // the triangles by plane: normal and offset rounded to 1e-6
    let key = |t: &Tri| -> Option<[i64; 4]> {
        let n = (t[1] - t[0]).cross(t[2] - t[0]).try_normalize()?;
        let d = n.dot(t[0]);
        let r = |x: f64| geom::math::floor(x * 1e6 + 0.5) as i64;
        Some([r(n.x), r(n.y), r(n.z), r(d)])
    };
    let mut planes: Vec<([i64; 4], u32)> = p.mesh.tris.iter().enumerate().filter_map(|(t, tri)| key(tri).map(|k| (k, t as u32))).collect();
    planes.sort_unstable();
    let mut seen: Vec<Vec3> = Vec::new();
    let mut k = 0;
    while k < planes.len() {
        let mut e = k;
        while e < planes.len() && planes[e].0 == planes[k].0 {
            e += 1;
        }
        let group: Vec<u32> = planes[k..e].iter().map(|x| x.1).collect();
        k = e;
        if group.len() < 4 {
            continue;
        }
        let tri0 = p.mesh.tris[group[0] as usize];
        let Some(n) = (tri0[1] - tri0[0]).cross(tri0[2] - tri0[0]).try_normalize() else { continue };
        for (centre, w, h, u, v) in holes(&p.mesh.tris, &group, n) {
            if w.min(h) < OPENING_MIN {
                continue;
            }
            // a hole through the wall: the piece is not met along the normal either way from its middle
            let reach = extent(p.lo(), p.hi()) + 1.0;
            if p.mesh.ray_hit(centre + n * 1e-6, -n, reach).is_some() || p.mesh.ray_hit(centre - n * 1e-6, n, reach).is_some() {
                continue;
            }
            // (the other face of the wall finds the same hole: once)
            if seen.iter().any(|s| {
                let d = *s - centre;
                (d - n * d.dot(n)).length() < 0.01
            }) {
                continue;
            }
            seen.push(centre);
            // the wall's thickness along the normal at the hole's side: how far its box reaches
            let (lo, hi) = (p.lo(), p.hi());
            let along = |q: Vec3| q.dot(n);
            let (mut a0, mut a1) = (f64::INFINITY, f64::NEG_INFINITY);
            for c in [lo, hi, Vec3::new(lo.x, lo.y, hi.z), Vec3::new(lo.x, hi.y, lo.z), Vec3::new(hi.x, lo.y, lo.z), Vec3::new(hi.x, hi.y, lo.z), Vec3::new(hi.x, lo.y, hi.z), Vec3::new(lo.x, hi.y, hi.z)] {
                a0 = a0.min(along(c));
                a1 = a1.max(along(c));
            }
            let len = (a1 - a0) + 2.0 * OPENING_REACH;
            let probes = [centre, centre + u * (w * 0.25), centre - u * (w * 0.25), centre + v * (h * 0.25), centre - v * (h * 0.25)];
            let mut filled = None;
            let mut cand: Vec<u32> = Vec::new();
            for q in probes {
                // from OPENING_REACH before the wall's front through to as far behind its back
                let start = q + n * (a1 - along(q) + OPENING_REACH);
                let end = start - n * len;
                let (blo, bhi) = (start.min(end), start.max(end));
                tree.query(blo, bhi, &mut cand);
                for &c in &cand {
                    if c as usize == i {
                        continue;
                    }
                    if pieces[c as usize].mesh.ray_hit(start, -n, len).is_some() {
                        filled = Some(c);
                        break;
                    }
                }
                if filled.is_some() {
                    break;
                }
            }
            if filled.is_none() {
                out.push(Finding { kind: Kind::Open, a: p.parts[0], piece_a: i as u32, b: None, piece_b: None, amount: w.min(h), at: centre, to: centre - n * (a1 - a0), limit: None, members: Vec::new(), member_parts: Vec::new() });
            }
        }
    }
    out
}

/// The holes of a flat region: its border edges (used by one triangle of the region) chained into loops, the loops
/// that run the other way round than the region's triangles (inner borders); for each its middle (the mean of its
/// corners, if that lies inside the loop), width and height along its own box axes in the plane, and those axes.
fn holes(tris: &[Tri], group: &[u32], n: Vec3) -> Vec<(Vec3, f64, f64, Vec3, Vec3)> {
    // the corners by position (the region's triangles share corners bit for bit where a generator made them)
    let mut corners: Vec<([u64; 3], Vec3)> = Vec::new();
    for &t in group {
        for p in &tris[t as usize] {
            corners.push((p.key(), *p));
        }
    }
    corners.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    corners.dedup_by(|a, b| a.0 == b.0);
    let id = |p: &Vec3| corners.binary_search_by(|c| c.0.cmp(&p.key())).unwrap_or(0) as u32;
    // directed edges; an edge whose reverse is also there is inside the region
    let mut edges: Vec<(u32, u32)> = Vec::new();
    for &t in group {
        let tri = &tris[t as usize];
        let ids = [id(&tri[0]), id(&tri[1]), id(&tri[2])];
        for k in 0..3 {
            edges.push((ids[k], ids[(k + 1) % 3]));
        }
    }
    edges.sort_unstable();
    let has = |e: (u32, u32), list: &[(u32, u32)]| list.binary_search(&e).is_ok();
    let border: Vec<(u32, u32)> = edges.iter().copied().filter(|&(a, b)| !has((b, a), &edges)).collect();
    if border.len() < 6 {
        return Vec::new();
    }
    // the plane's axes
    let u = if geom::math::abs(n.y) < 0.9 { Vec3::Y.cross(n).normalize_or_zero() } else { Vec3::X.cross(n).normalize_or_zero() };
    let v = n.cross(u);
    let mut used = vec![false; border.len()];
    let mut loops: Vec<Vec<u32>> = Vec::new();
    for s in 0..border.len() {
        if used[s] {
            continue;
        }
        let mut lp = vec![border[s].0];
        used[s] = true;
        let mut at = border[s].1;
        let mut guard = 0;
        while at != lp[0] && guard < border.len() {
            guard += 1;
            lp.push(at);
            // the first unused border edge from here
            let from = border.partition_point(|e| e.0 < at);
            let mut next = None;
            for (k, e) in border.iter().enumerate().skip(from) {
                if e.0 != at {
                    break;
                }
                if !used[k] {
                    next = Some(k);
                    break;
                }
            }
            let Some(k) = next else { break };
            used[k] = true;
            at = border[k].1;
        }
        if at == lp[0] && lp.len() >= 3 {
            loops.push(lp);
        }
    }
    let mut out = Vec::new();
    for lp in &loops {
        let pts: Vec<Vec3> = lp.iter().map(|&c| corners[c as usize].1).collect();
        // signed area about the normal: the outer border runs with the triangles (positive), a hole against them
        let mut area = 0.0;
        for k in 0..pts.len() {
            area += pts[k].cross(pts[(k + 1) % pts.len()]).dot(n) * 0.5;
        }
        if area >= 0.0 {
            continue;
        }
        let (mut u0, mut u1, mut v0, mut v1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
        for q in &pts {
            u0 = u0.min(q.dot(u));
            u1 = u1.max(q.dot(u));
            v0 = v0.min(q.dot(v));
            v1 = v1.max(q.dot(v));
        }
        // the middle of the hole's box in the plane; it must lie inside the loop (2D crossing test along u)
        let (cu, cv) = ((u0 + u1) * 0.5, (v0 + v1) * 0.5);
        let mid = pts[0] + u * (cu - pts[0].dot(u)) + v * (cv - pts[0].dot(v));
        let mut inside = false;
        for k in 0..pts.len() {
            let (a, b) = (pts[k], pts[(k + 1) % pts.len()]);
            let (au, av, bu, bv) = (a.dot(u), a.dot(v), b.dot(u), b.dot(v));
            if (av > cv) != (bv > cv) {
                let x = au + (cv - av) / (bv - av) * (bu - au);
                if x > cu {
                    inside = !inside;
                }
            }
        }
        if !inside {
            continue;
        }
        out.push((mid, u1 - u0, v1 - v0, u, v));
    }
    out
}

// ---------------------------------------------------------------- the report

/// findings of one kind between parts of the same two names: one defect of a construction, repeated (every window of
/// a house); the deepest (the widest gap) shows it
pub struct Group {
    /// the findings, in order; the one that shows the group
    pub members: Vec<usize>,
    pub shown: usize,
}

/// the findings in groups, in the order of their first finding
pub fn groups(model: &Model, o: &Outcome) -> Vec<Group> {
    let name = |p: Option<u32>| p.map_or("", |p| model.parts[p as usize].name.as_str());
    let mut out: Vec<(Kind, &str, &str, Group)> = Vec::new();
    for (k, f) in o.findings.iter().enumerate() {
        // (the two names in either order: which of two pieces is the smaller changes from house to house)
        let (x, y) = (name(Some(f.a)), name(f.b));
        let key = if x <= y { (f.kind, x, y) } else { (f.kind, y, x) };
        match out.iter_mut().find(|g| (g.0, g.1, g.2) == key) {
            Some(g) => {
                g.3.members.push(k);
                if f.amount > o.findings[g.3.shown].amount {
                    g.3.shown = k;
                }
            }
            None => out.push((key.0, key.1, key.2, Group { members: alloc::vec![k], shown: k })),
        }
    }
    out.into_iter().map(|g| g.3).collect()
}

pub fn mm(x: f64) -> String {
    let v = geom::math::floor(x * 1000.0 + 0.5);
    format!("{}", v as i64)
}

fn place(p: Vec3) -> String {
    let r = |x: f64| geom::fnum(geom::math::floor(x * 1000.0 + 0.5) / 1000.0);
    format!("({}, {}, {})", r(p.x), r(p.y), r(p.z))
}

/// "name (Teil N)" of a part
pub fn part_name(model: &Model, p: u32) -> String {
    format!("{} (Teil {})", model.parts[p as usize].name, p + 1)
}

/// a finding as one German line
pub fn line(model: &Model, f: &Finding) -> String {
    let a = part_name(model, f.a);
    let b = f.b.map(|b| part_name(model, b));
    let rule = f.limit.as_ref().map(|(d, at)| format!(" (erlaubt {} mm, {})", mm(*d), crate::host::place(at))).unwrap_or_default();
    match f.kind {
        Kind::Penetrates => format!("durchdringt: {} steckt {} mm tief in {}{} bei {}", a, mm(f.amount), b.unwrap_or_default(), rule, place(f.at)),
        Kind::Floats => {
            let with = if f.members.len() > 1 { format!(" (eine Gruppe aus {} Stücken: {})", f.members.len(), group_names(model, f)) } else { String::new() };
            match b {
                Some(b) => format!("schwebt: {}{} hat {} mm Abstand zu {}, dem nächsten Stück, bei {}", a, with, mm(f.amount), b, place(f.at)),
                None => format!("schwebt: {}{} hat {} mm Abstand zum Boden, bei {}", a, with, mm(f.amount), place(f.at)),
            }
        }
        Kind::Hidden => format!("verdeckt: {} liegt ganz in {}, mindestens {} mm unter dessen Oberfläche, bei {}", a, b.unwrap_or_default(), mm(f.amount), place(f.at)),
        Kind::Coincident => format!("deckungsgleich: {} liegt genau auf {} (doppelt?), bei {}", a, b.unwrap_or_default(), place(f.at)),
        Kind::FreeEnd => format!("Ende frei: {} ({} mm lang) endet kurz vor {}, ohne etwas zu berühren, bei {}", a, mm(f.amount), b.unwrap_or_default(), place(f.at)),
        Kind::Open => format!("Öffnung leer: in {} ist eine Öffnung ({} mm) ohne Glas, Rahmen oder Tür, bei {}", a, mm(f.amount), place(f.at)),
    }
}

/// the parts of a floating group: up to four names with their counts
fn group_names(model: &Model, f: &Finding) -> String {
    let mut names: Vec<(&str, usize)> = Vec::new();
    for &p in &f.member_parts {
        let n = model.parts[p as usize].name.as_str();
        match names.iter_mut().find(|x| x.0 == n) {
            Some(x) => x.1 += 1,
            None => names.push((n, 1)),
        }
    }
    let mut s: Vec<String> = names.iter().take(4).map(|(n, c)| if *c > 1 { format!("{} x {}", c, n) } else { String::from(*n) }).collect();
    if names.len() > 4 {
        s.push(format!("und {} weitere", names.len() - 4));
    }
    s.join(", ")
}

/// the summary line of a run
pub fn summary(o: &Outcome) -> String {
    let mut by: Vec<String> = Vec::new();
    for k in KINDS {
        let c = o.findings.iter().filter(|f| f.kind == k).count();
        if c > 0 {
            by.push(format!("{} {}", c, k.text()));
        }
    }
    format!(
        "Passung: {} Stücke ({} Dreiecke), {} Paare nah, {} berühren sich, {} von Regeln erlaubt{}; {} Befunde{}",
        o.pieces.len(),
        o.triangles,
        o.pairs,
        o.contacts,
        o.allowed,
        if o.exempted > 0 { format!(", {} ausgenommen", o.exempted) } else { String::new() },
        o.findings.len(),
        if by.is_empty() { String::new() } else { format!(" ({})", by.join(", ")) }
    )
}

/// the findings as the report's JSON
pub fn json(model: &Model, o: &Outcome) -> J {
    let gs = groups(model, o);
    let mut group_of = alloc::vec![0usize; o.findings.len()];
    for (g, grp) in gs.iter().enumerate() {
        for &k in &grp.members {
            group_of[k] = g + 1;
        }
    }
    let items: Vec<J> = o
        .findings
        .iter()
        .enumerate()
        .map(|(k, f)| {
            let mut v = vec![
                ("n", J::Int(k as i64 + 1)),
                ("group", J::Int(group_of[k] as i64)),
                ("kind", J::str(f.kind.key())),
                ("a", J::str(&model.parts[f.a as usize].name)),
                ("a_part", J::Int(f.a as i64 + 1)),
            ];
            if let Some(b) = f.b {
                v.push(("b", J::str(&model.parts[b as usize].name)));
                v.push(("b_part", J::Int(b as i64 + 1)));
            }
            v.push(("mm", J::Num(geom::math::floor(f.amount * 10000.0 + 0.5) / 10.0)));
            v.push(("at", J::vec3(round_mm(f.at))));
            v.push(("to", J::vec3(round_mm(f.to))));
            if let Some((d, at)) = &f.limit {
                v.push(("allowed_mm", J::Num(geom::math::floor(d * 10000.0 + 0.5) / 10.0)));
                v.push(("rule", J::Str(crate::host::place(at))));
            }
            if f.members.len() > 1 {
                v.push(("pieces", J::Int(f.members.len() as i64)));
            }
            v.push(("text", J::Str(line(model, f))));
            J::obj(v).compact()
        })
        .collect();
    J::obj(vec![
        ("gap_mm", J::Num(o.options.gap * 1000.0)),
        ("depth_mm", J::Num(o.options.depth * 1000.0)),
        ("pieces", J::Int(o.pieces.len() as i64)),
        ("triangles", J::Int(o.triangles as i64)),
        ("pairs", J::Int(o.pairs as i64)),
        ("contacts", J::Int(o.contacts as i64)),
        ("allowed", J::Int(o.allowed as i64)),
        ("exempted", J::Int(o.exempted as i64)),
        ("groups", J::Int(gs.len() as i64)),
        ("ground", J::Num(o.ground)),
        ("fingerprint", J::Str(format!("{:016x}", fingerprint(o)))),
        ("findings", J::Arr(items)),
    ])
}

fn round_mm(p: Vec3) -> Vec3 {
    let r = |x: f64| geom::math::floor(x * 10000.0 + 0.5) / 10000.0;
    Vec3::new(r(p.x), r(p.y), r(p.z))
}

/// a fingerprint of the findings (kind, parts, pieces, amounts and places to 0.1 mm), for the checksums
pub fn fingerprint(o: &Outcome) -> u64 {
    let mut h = geom::Fnv::new();
    h.u(o.pieces.len() as u64);
    h.u(o.pairs as u64);
    h.u(o.contacts as u64);
    for f in &o.findings {
        h.u(f.kind as u64);
        h.u(f.a as u64);
        h.u(f.piece_a as u64);
        h.u(f.b.map_or(u64::MAX, |b| b as u64));
        h.f(geom::math::floor(f.amount * 10000.0 + 0.5));
        let p = round_mm(f.at);
        h.f(p.x);
        h.f(p.y);
        h.f(p.z);
    }
    h.0
}

/// the text report: the summary, then the groups (number, how many, from .. to mm) with every finding numbered
pub fn text(model: &Model, o: &Outcome) -> String {
    let mut s = summary(o);
    let gs = groups(model, o);
    s.push_str(&format!("; {} Gruppen gleicher Art zwischen Teilen gleicher Namen\n", gs.len()));
    for (g, grp) in gs.iter().enumerate() {
        let (lo, hi) = range_of(o, grp);
        s.push_str(&format!("\nGruppe {} ({} mal, {} bis {} mm): {}\n", g + 1, grp.members.len(), mm(lo), mm(hi), line(model, &o.findings[grp.shown])));
        for &k in &grp.members {
            s.push_str(&format!("  {:>4}  {}\n", k + 1, line(model, &o.findings[k])));
        }
    }
    s
}

/// the smallest and largest amount of a group
pub fn range_of(o: &Outcome, g: &Group) -> (f64, f64) {
    let mut r = (f64::INFINITY, f64::NEG_INFINITY);
    for &k in &g.members {
        r.0 = r.0.min(o.findings[k].amount);
        r.1 = r.1.max(o.findings[k].amount);
    }
    r
}

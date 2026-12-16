// net -- the planar graph of centre lines: cleaning, snapping near misses, noding on region's grid (exact), nodes,
// edges along the lines, arms sorted by exact angles, faces as cycles with exact areas, holes; and the queries
// on the graph (nearest point, components, dead ends)

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use super::util::*;
use super::*;
use crate::Error;
use crate::exact::orient2d;
use crate::region::{Grid, P, Seg, crossing, pixel_entry, snap_until_stable};

// points of a line closer than this (metres, in x and in y) are one
const DUP: f64 = 1e-6;

// a cleaned line
struct Clean {
    line: u32,
    pts: Vec<Pt>,
    // full width per point
    w: Vec<f64>,
    closed: bool,
    radius: f64,
}

impl Clean {
    fn segs(&self) -> usize {
        if self.closed { self.pts.len() } else { self.pts.len().saturating_sub(1) }
    }

    fn seg(&self, k: usize) -> (Pt, Pt) {
        (self.pts[k], self.pts[(k + 1) % self.pts.len()])
    }

    // consecutive points closer than DUP dropped (and a closing repeat), widths with them
    fn dedup(&mut self) {
        let mut pts: Vec<Pt> = Vec::with_capacity(self.pts.len());
        let mut w: Vec<f64> = Vec::with_capacity(self.pts.len());
        let near = |a: Pt, b: Pt| abs(a[0] - b[0]) <= DUP && abs(a[1] - b[1]) <= DUP;
        for (i, &p) in self.pts.iter().enumerate() {
            if pts.last().is_none_or(|&l| !near(l, p)) {
                pts.push(clean(p));
                w.push(self.w[i]);
            }
        }
        if self.closed {
            while pts.len() > 1 && near(pts[0], pts[pts.len() - 1]) {
                pts.pop();
                w.pop();
            }
            if pts.len() < 3 {
                self.closed = false;
            }
        }
        self.pts = pts;
        self.w = w;
    }
}

fn clean_line(i: usize, l: &Line, issues: &mut Vec<Issue>) -> Option<Clean> {
    let line = i as u32;
    let mut bad = |why| {
        issues.push(Issue::BadLine { line, why });
        None
    };
    let ok_w = |w: f64| w.is_finite() && (MIN_WIDTH..=MAX_WIDTH).contains(&w);
    if !ok_w(l.width) {
        return bad(Bad::Width);
    }
    if !l.widths.is_empty() && l.widths.len() != l.points.len() {
        return bad(Bad::Widths);
    }
    if !l.widths.iter().all(|&w| ok_w(w)) {
        return bad(Bad::Width);
    }
    if !(l.radius.is_finite() && l.radius >= 0.0) {
        return bad(Bad::Radius);
    }
    if !l.points.iter().all(|p| p[0].is_finite() && p[1].is_finite()) {
        return bad(Bad::Point);
    }
    let w = if l.widths.is_empty() { vec![l.width; l.points.len()] } else { l.widths.clone() };
    let mut c = Clean { line, pts: l.points.clone(), w, closed: l.closed, radius: crate::math::min(l.radius, 1000.0) };
    c.dedup();
    if c.pts.len() < 2 {
        issues.push(Issue::ZeroLength { line });
        return None;
    }
    Some(c)
}

// where an end was moved: onto a vertex (exact), a segment's foot or a crossing (placed on the grid later)
#[derive(Copy, Clone)]
enum Target {
    Vertex,
    Foot(usize, usize),
    Cross([(usize, usize); 2]),
}

// each open end within `snap` of another line moves onto it, lines in order, the first point before the last
fn snap_ends(cl: &mut [Clean], snap: f64, issues: &mut Vec<Issue>) -> Vec<(usize, usize, Target)> {
    let mut fixes = Vec::new();
    if !(snap > 0.0 && snap.is_finite()) {
        return fixes;
    }
    let mut bx: Vec<[f64; 4]> = cl.iter().map(|c| bbox(c.pts.iter())).collect();
    for ci in 0..cl.len() {
        if cl[ci].closed {
            continue;
        }
        for end in [false, true] {
            let n = cl[ci].pts.len();
            if n < 2 {
                break;
            }
            let pi = if end { n - 1 } else { 0 };
            let own_seg = if end { n - 2 } else { 0 };
            let p = cl[ci].pts[pi];
            let mut near: Vec<(usize, usize)> = Vec::new();
            let mut touching = false;
            for cj in 0..cl.len() {
                if !boxes_meet(&bx[cj], &[p[0], p[1], p[0], p[1]], snap) {
                    continue;
                }
                let c = &cl[cj];
                for k in 0..c.segs() {
                    if cj == ci && k == own_seg {
                        continue;
                    }
                    let (a, b) = c.seg(k);
                    let (d, _) = seg_dist(p, a, b);
                    // on the segment exactly: collinear and inside its box
                    let inside = min(a[0], b[0]) <= p[0] && p[0] <= max(a[0], b[0]) && min(a[1], b[1]) <= p[1] && p[1] <= max(a[1], b[1]);
                    if a == p || b == p || (inside && orient2d(a, b, p) == 0) {
                        touching = true;
                    }
                    if d <= snap {
                        near.push((cj, k));
                    }
                }
            }
            if touching || near.is_empty() {
                continue;
            }
            // (priority, distance, tie-break, point, target): vertices and crossings before feet
            let mut best: Option<(u8, f64, [u32; 4], Pt, Target)> = None;
            let mut offer = |c: (u8, f64, [u32; 4], Pt, Target)| {
                let better = match &best {
                    None => true,
                    Some(b) => (c.0, c.1, c.2).partial_cmp(&(b.0, b.1, b.2)) == Some(core::cmp::Ordering::Less),
                };
                if better {
                    best = Some(c);
                }
            };
            for &(cj, k) in &near {
                let m = cl[cj].pts.len();
                for v in [k, (k + 1) % m] {
                    if cj == ci && (v == pi || v + 1 == pi || v == pi + 1) {
                        continue;
                    }
                    let q = cl[cj].pts[v];
                    let d = dist(p, q);
                    if d <= snap {
                        offer((0, d, [cj as u32, v as u32, 0, 0], q, Target::Vertex));
                    }
                }
            }
            for x in 0..near.len() {
                for y in x + 1..near.len() {
                    let ((c1, k1), (c2, k2)) = (near[x], near[y]);
                    let ((a, b), (c, d)) = (cl[c1].seg(k1), cl[c2].seg(k2));
                    let (o1, o2, o3, o4) = (orient2d(a, b, c), orient2d(a, b, d), orient2d(c, d, a), orient2d(c, d, b));
                    if o1 * o2 >= 0 || o3 * o4 >= 0 {
                        continue;
                    }
                    let r = sub(b, a);
                    let s = sub(d, c);
                    let den = cross(r, s);
                    if den == 0.0 {
                        continue;
                    }
                    let t = cross(sub(c, a), s) / den;
                    let q = clean(add(a, mul(r, t)));
                    let dq = dist(p, q);
                    if dq <= snap {
                        offer((0, dq, [c1 as u32, k1 as u32, c2 as u32, k2 as u32], q, Target::Cross([(c1, k1), (c2, k2)])));
                    }
                }
            }
            for &(cj, k) in &near {
                let (a, b) = cl[cj].seg(k);
                let (d, t) = seg_dist(p, a, b);
                if t > 0.0 && t < 1.0 {
                    offer((1, d, [cj as u32, k as u32, 0, 0], clean(lerp(a, b, t)), Target::Foot(cj, k)));
                }
            }
            let Some((_, _, _, q, target)) = best else { continue };
            cl[ci].pts[pi] = q;
            issues.push(Issue::Snapped { line: cl[ci].line, end, from: p, to: q });
            let before = cl[ci].pts.len();
            cl[ci].dedup();
            bx[ci] = bbox(cl[ci].pts.iter());
            if cl[ci].pts.len() == before {
                fixes.push((ci, pi, target));
            } else if cl[ci].pts.len() < 2 {
                issues.push(Issue::ZeroLength { line: cl[ci].line });
            }
        }
    }
    fixes
}

// the exact half-plane-then-cross order of directions, counter-clockwise from east
fn dir_cmp(a: P, b: P) -> core::cmp::Ordering {
    let upper = |d: P| d[1] > 0 || (d[1] == 0 && d[0] > 0);
    let (ua, ub) = (upper(a), upper(b));
    if ua != ub {
        return ub.cmp(&ua);
    }
    let c = a[0] as i128 * b[1] as i128 - a[1] as i128 * b[0] as i128;
    0.cmp(&c)
}

fn find(uf: &mut [u32], mut x: u32) -> u32 {
    while uf[x as usize] != x {
        let p = uf[x as usize];
        uf[x as usize] = uf[p as usize];
        x = p;
    }
    x
}

fn unite(uf: &mut [u32], a: u32, b: u32) {
    let (ra, rb) = (find(uf, a), find(uf, b));
    if ra != rb {
        let (lo, hi) = if ra < rb { (ra, rb) } else { (rb, ra) };
        uf[hi as usize] = lo;
    }
}

// whether grid point q lies inside the closed grid polygon (non-zero winding; on the boundary counts as inside)
fn inside_grid(poly: &[P], q: P) -> bool {
    let n = poly.len();
    let mut w = 0i32;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let c = (b[0] - a[0]) as i128 * (q[1] - a[1]) as i128 - (b[1] - a[1]) as i128 * (q[0] - a[0]) as i128;
        if c == 0 && a[0].min(b[0]) <= q[0] && q[0] <= a[0].max(b[0]) && a[1].min(b[1]) <= q[1] && q[1] <= a[1].max(b[1]) {
            return true;
        }
        if a[1] <= q[1] {
            if b[1] > q[1] && c > 0 {
                w += 1;
            }
        } else if b[1] <= q[1] && c < 0 {
            w -= 1;
        }
    }
    w != 0
}

impl Network {
    /// The planar graph of `lines`.  Lines that cannot be used are left out with an Issue (and keep their
    /// index); Err only beyond the limits (MAX_POINTS) or for options that are not numbers.
    pub fn build(lines: &[Line], options: &Options) -> Result<Network, Error> {
        if !(options.snap >= 0.0 && options.snap.is_finite()) {
            return Err(Error::Param("Plan: der Fangabstand muss eine Zahl ab 0 sein".into()));
        }
        if !(options.tolerance > 0.0 && options.tolerance.is_finite()) {
            return Err(Error::Param("Plan: die Toleranz der Bögen muss größer als 0 sein".into()));
        }
        if !(options.min_area >= 0.0 && options.min_area.is_finite()) {
            return Err(Error::Param("Plan: die kleinste Blockfläche muss eine Zahl ab 0 sein".into()));
        }
        let total: usize = lines.iter().map(|l| l.points.len()).sum();
        if total > MAX_POINTS {
            return Err(Error::TooBig(alloc::format!("Plan: mehr als {} Punkte", MAX_POINTS)));
        }
        let mut issues = Vec::new();
        let mut cl: Vec<Clean> = lines.iter().enumerate().filter_map(|(i, l)| clean_line(i, l, &mut issues)).collect();
        let fixes = snap_ends(&mut cl, options.snap, &mut issues);
        let empty = |issues| Network {
            nodes: Vec::new(),
            edges: Vec::new(),
            faces: Vec::new(),
            issues,
            options: *options,
            lines: lines.len() as u32,
            half_face: Vec::new(),
            grid: Vec::new(),
        };
        let lo_hi = bbox(cl.iter().filter(|c| c.pts.len() >= 2).flat_map(|c| c.pts.iter()));
        let Some(grid) = Grid::new([lo_hi[0], lo_hi[1]], [lo_hi[2], lo_hi[3]]) else { return Ok(empty(issues)) };
        // the grid points; ends moved onto a segment or a crossing placed where snap rounding joins them
        let mut gp: Vec<Vec<P>> = cl.iter().map(|c| c.pts.iter().map(|&p| grid.to_int(p)).collect()).collect();
        // (repeated until nothing moves: a later fix may move a segment an earlier one leans on by a step)
        for _ in 0..4 {
            let mut moved = false;
            for &(ci, pi, target) in &fixes {
                if cl[ci].pts.len() < 2 {
                    continue;
                }
                let seg_g = |c: usize, k: usize| (gp[c][k], gp[c][(k + 1) % gp[c].len()]);
                let q = match target {
                    Target::Vertex => None,
                    Target::Foot(cj, k) => {
                        if cl[cj].pts.len() < 2 || k >= cl[cj].segs() {
                            None
                        } else {
                            let (ga, gb) = seg_g(cj, k);
                            if pixel_entry(ga, gb, gp[ci][pi]).is_some() {
                                None
                            } else {
                                let (a, b) = cl[cj].seg(k);
                                let (d, t) = seg_dist(cl[ci].pts[pi], a, b);
                                let q0 = grid.to_int(lerp(a, b, t));
                                let order: [[i64; 2]; 9] = [[0, 0], [1, 0], [-1, 0], [0, 1], [0, -1], [1, 1], [-1, -1], [1, -1], [-1, 1]];
                                (d <= options.snap * 1.5)
                                    .then(|| order.iter().map(|o| [q0[0] + o[0], q0[1] + o[1]]).find(|&q| pixel_entry(ga, gb, q).is_some()))
                                    .flatten()
                            }
                        }
                    }
                    Target::Cross([(c1, k1), (c2, k2)]) => {
                        if k1 >= cl[c1].segs() || k2 >= cl[c2].segs() {
                            None
                        } else {
                            let ((a, b), (c, d)) = (seg_g(c1, k1), seg_g(c2, k2));
                            crossing(a, b, c, d)
                        }
                    }
                };
                if let Some(q) = q {
                    if gp[ci][pi] != q {
                        gp[ci][pi] = q;
                        cl[ci].pts[pi] = clean(grid.to_f64(q));
                        moved = true;
                    }
                }
            }
            if !moved {
                break;
            }
        }
        // the input points come back with their own bits, the rest from the grid
        let mut back: BTreeMap<P, Pt> = BTreeMap::new();
        let mut srcs: Vec<(u32, u32)> = Vec::new();
        let mut segs: Vec<Seg> = Vec::new();
        for (ci, c) in cl.iter().enumerate() {
            if c.pts.len() < 2 {
                continue;
            }
            for (i, &p) in c.pts.iter().enumerate() {
                back.entry(gp[ci][i]).or_insert(p);
            }
            for k in 0..c.segs() {
                let (a, b) = (gp[ci][k], gp[ci][(k + 1) % c.pts.len()]);
                if a != b {
                    segs.push(Seg { a, b, src: srcs.len() as u32 });
                }
                srcs.push((ci as u32, k as u32));
            }
        }
        if segs.is_empty() {
            return Ok(empty(issues));
        }
        let segs = snap_until_stable(segs)?;
        let fpt = |q: P| back.get(&q).copied().unwrap_or_else(|| clean(grid.to_f64(q)));
        let line_of = |src: u32| cl[srcs[src as usize].0 as usize].line;
        // equal segments are one, owned by the first source; lines lying on each other are reported
        let mut frags: Vec<(P, P, u32, bool)> =
            segs.iter().map(|s| if s.a < s.b { (s.a, s.b, s.src, true) } else { (s.b, s.a, s.src, false) }).collect();
        frags.sort_unstable();
        let mut es: Vec<(P, P, u32)> = Vec::new();
        let mut overlaps: BTreeMap<(u32, u32), Pt> = BTreeMap::new();
        let mut i = 0;
        while i < frags.len() {
            let (u, v, s0, f0) = frags[i];
            let mut j = i;
            let (mut best, mut fwd) = (s0, f0);
            while j < frags.len() && frags[j].0 == u && frags[j].1 == v {
                if frags[j].2 < best {
                    best = frags[j].2;
                    fwd = frags[j].3;
                }
                j += 1;
            }
            let l0 = line_of(best);
            for f in &frags[i..j] {
                let l = line_of(f.2);
                if l != l0 {
                    let key = (l0.min(l), l0.max(l));
                    overlaps.entry(key).or_insert_with(|| clean(lerp(fpt(u), fpt(v), 0.5)));
                }
            }
            es.push(if fwd { (u, v, best) } else { (v, u, best) });
            i = j;
        }
        for (k, at) in overlaps {
            issues.push(Issue::Overlap { lines: [k.0, k.1], at });
        }
        // vertices and the segments at each
        let mut verts: Vec<P> = es.iter().flat_map(|e| [e.0, e.1]).collect();
        verts.sort_unstable();
        verts.dedup();
        let vix = |p: P| verts.binary_search(&p).unwrap_or(0) as u32;
        let ns = es.len();
        let eu: Vec<u32> = es.iter().map(|e| vix(e.0)).collect();
        let ev: Vec<u32> = es.iter().map(|e| vix(e.1)).collect();
        let nv = verts.len();
        let mut adj: Vec<Vec<u32>> = vec![Vec::new(); nv];
        for s in 0..ns {
            adj[eu[s] as usize].push(s as u32);
            adj[ev[s] as usize].push(s as u32);
        }
        let seg_line = |s: u32| line_of(es[s as usize].2);
        let mut is_node: Vec<bool> =
            (0..nv).map(|v| adj[v].len() != 2 || seg_line(adj[v][0]) != seg_line(adj[v][1])).collect();
        // chains of segments from node to node
        let mut used = vec![false; ns];
        let mut chains: Vec<(Vec<u32>, Vec<u32>)> = Vec::new();
        let walk = |v0: u32, s0: u32, used: &mut Vec<bool>, is_node: &[bool]| -> (Vec<u32>, Vec<u32>) {
            let mut vs = vec![v0];
            let mut ss = Vec::new();
            let (mut v, mut s) = (v0, s0);
            loop {
                used[s as usize] = true;
                ss.push(s);
                let w = if eu[s as usize] == v { ev[s as usize] } else { eu[s as usize] };
                vs.push(w);
                if is_node[w as usize] {
                    break;
                }
                let a = &adj[w as usize];
                let next = if a[0] != s { a[0] } else { a[1] };
                if used[next as usize] {
                    break;
                }
                v = w;
                s = next;
            }
            (vs, ss)
        };
        for v in 0..nv {
            if is_node[v] {
                for k in 0..adj[v].len() {
                    let s = adj[v][k];
                    if !used[s as usize] {
                        chains.push(walk(v as u32, s, &mut used, &is_node));
                    }
                }
            }
        }
        // closed loops without a node: one at their smallest vertex, the walk along the line's direction
        for s in 0..ns {
            if used[s] {
                continue;
            }
            let mut cyc = vec![eu[s]];
            let (mut v, mut c) = (ev[s], s as u32);
            while v != eu[s] && cyc.len() <= ns {
                cyc.push(v);
                let a = &adj[v as usize];
                c = if a[0] != c { a[0] } else { a[1] };
                v = if eu[c as usize] == v { ev[c as usize] } else { eu[c as usize] };
            }
            let m = *cyc.iter().min().unwrap_or(&eu[s]);
            is_node[m as usize] = true;
            let start = adj[m as usize].iter().copied().find(|&x| eu[x as usize] == m).unwrap_or(adj[m as usize][0]);
            chains.push(walk(m, start, &mut used, &is_node));
        }
        // the chains along their lines, as edges
        let cums: Vec<Vec<f64>> = cl
            .iter()
            .map(|c| {
                let mut v = vec![0.0];
                for k in 0..c.segs() {
                    let (x, y) = c.seg(k);
                    let last = v[v.len() - 1];
                    v.push(last + dist(x, y));
                }
                v
            })
            .collect();
        struct Raw {
            line: u32,
            vs: Vec<u32>,
            pts: Vec<Pt>,
            w: Vec<f64>,
            pos: Vec<f64>,
        }
        let mut raws: Vec<Raw> = Vec::with_capacity(chains.len());
        for (mut vs, mut ss) in chains {
            if eu[ss[0] as usize] != vs[0] {
                vs.reverse();
                ss.reverse();
            }
            let line = seg_line(ss[0]);
            let pts: Vec<Pt> = vs.iter().map(|&v| fpt(verts[v as usize])).collect();
            let mut pos = Vec::with_capacity(pts.len());
            let mut w = Vec::with_capacity(pts.len());
            let mut wrap = 0.0;
            for (i, &p) in pts.iter().enumerate() {
                let s = ss[i.min(ss.len() - 1)];
                let (ci, k) = srcs[es[s as usize].2 as usize];
                let c = &cl[ci as usize];
                let (a, b) = c.seg(k as usize);
                let cum = cums[ci as usize][k as usize];
                let sl = dist(a, b);
                let d = dist(a, p);
                let t = if sl > 0.0 { crate::math::min(1.0, d / sl) } else { 0.0 };
                let k1 = (k as usize + 1) % c.pts.len();
                let mut x = cum + d + wrap;
                if let Some(&last) = pos.last() {
                    if x + 1e-9 < last && c.closed {
                        let total = cums[ci as usize][c.segs()];
                        wrap += total;
                        x += total;
                    }
                }
                pos.push(x);
                w.push(c.w[k as usize] + (c.w[k1] - c.w[k as usize]) * t);
            }
            raws.push(Raw { line, vs, pts, w, pos });
        }
        raws.sort_by(|a, b| a.line.cmp(&b.line).then(a.pos[0].total_cmp(&b.pos[0])).then(a.vs.cmp(&b.vs)));
        // nodes in grid order
        let mut node_of = vec![u32::MAX; nv];
        let mut node_v: Vec<u32> = Vec::new();
        for v in 0..nv {
            if is_node[v] {
                node_of[v] = node_v.len() as u32;
                node_v.push(v as u32);
            }
        }
        let radius_of: BTreeMap<u32, f64> = cl.iter().map(|c| (c.line, c.radius)).collect();
        let mut edges: Vec<Edge> = Vec::with_capacity(raws.len());
        let mut gridpts: Vec<Vec<P>> = Vec::with_capacity(raws.len());
        for r in &raws {
            let length = path_length(&r.pts);
            edges.push(Edge {
                line: r.line,
                from: node_of[r.vs[0] as usize],
                to: node_of[r.vs[r.vs.len() - 1] as usize],
                points: r.pts.clone(),
                widths: r.w.clone(),
                start: r.pos[0],
                end: r.pos[r.pos.len() - 1],
                length,
                radius: radius_of.get(&r.line).copied().unwrap_or(0.0),
            });
            gridpts.push(r.vs.iter().map(|&v| verts[v as usize]).collect());
        }
        // arms counter-clockwise by the exact direction of their first segment
        let nn = node_v.len();
        let mut arms: Vec<Vec<Arm>> = vec![Vec::new(); nn];
        for (e, ed) in edges.iter().enumerate() {
            arms[ed.from as usize].push(Arm { edge: e as u32, out: true });
            arms[ed.to as usize].push(Arm { edge: e as u32, out: false });
        }
        let gdir = |a: &Arm| -> P {
            let g = &gridpts[a.edge as usize];
            let n = g.len();
            let (p, q) = if a.out { (g[0], g[1]) } else { (g[n - 1], g[n - 2]) };
            [q[0] - p[0], q[1] - p[1]]
        };
        for list in arms.iter_mut() {
            list.sort_by(|x, y| dir_cmp(gdir(x), gdir(y)).then(x.cmp(y)));
        }
        let mut nodes: Vec<Node> = Vec::with_capacity(nn);
        for (n, &v) in node_v.iter().enumerate() {
            let a = &arms[n];
            let mut count: BTreeMap<u32, u32> = BTreeMap::new();
            for arm in a {
                *count.entry(edges[arm.edge as usize].line).or_insert(0) += 1;
            }
            let passing = count.values().filter(|&&c| c >= 2).count();
            let kind = match a.len() {
                0 | 1 => NodeKind::End,
                2 => NodeKind::Joint,
                _ if passing >= 2 => NodeKind::Crossing,
                _ => NodeKind::Junction,
            };
            nodes.push(Node { point: fpt(verts[v as usize]), kind, arms: a.clone(), lines: count.keys().copied().collect() });
        }
        // faces: half-edge h = 2e along edge e, 2e + 1 against it; next(h) is the first half-edge clockwise from
        // h's twin at h's end
        let ne = edges.len();
        let nh = 2 * ne;
        let origin = |h: usize| if h & 1 == 0 { edges[h >> 1].from } else { edges[h >> 1].to } as usize;
        let mut pos_in = vec![0u32; nh];
        for list in &arms {
            for (k, a) in list.iter().enumerate() {
                pos_in[2 * a.edge as usize + (!a.out) as usize] = k as u32;
            }
        }
        let half = |a: &Arm| 2 * a.edge as usize + (!a.out) as usize;
        let next: Vec<u32> = (0..nh)
            .map(|h| {
                let t = h ^ 1;
                let v = origin(t);
                let d = arms[v].len();
                let k = pos_in[t] as usize;
                half(&arms[v][(k + d - 1) % d]) as u32
            })
            .collect();
        let mut cycle = vec![u32::MAX; nh];
        let mut cycles: Vec<(i128, Vec<u32>)> = Vec::new();
        for h0 in 0..nh {
            if cycle[h0] != u32::MAX {
                continue;
            }
            let c = cycles.len() as u32;
            let mut hs = Vec::new();
            let mut a2: i128 = 0;
            let mut h = h0;
            loop {
                cycle[h] = c;
                hs.push(h as u32);
                let g = &gridpts[h >> 1];
                let m = g.len();
                for k in 0..m - 1 {
                    let (p, q) = if h & 1 == 0 { (g[k], g[k + 1]) } else { (g[m - 1 - k], g[m - 2 - k]) };
                    a2 += p[0] as i128 * q[1] as i128 - q[0] as i128 * p[1] as i128;
                }
                h = next[h] as usize;
                if h == h0 {
                    break;
                }
            }
            cycles.push((a2, hs));
        }
        let ring_pts = |hs: &[u32]| -> Vec<Pt> {
            let mut out = Vec::new();
            for &h in hs {
                let p = &edges[(h >> 1) as usize].points;
                let m = p.len();
                for k in 0..m - 1 {
                    out.push(if h & 1 == 0 { p[k] } else { p[m - 1 - k] });
                }
            }
            out
        };
        let ring_grid = |hs: &[u32]| -> Vec<P> {
            let mut out = Vec::new();
            for &h in hs {
                let g = &gridpts[(h >> 1) as usize];
                let m = g.len();
                for k in 0..m - 1 {
                    out.push(if h & 1 == 0 { g[k] } else { g[m - 1 - k] });
                }
            }
            out
        };
        let as_pairs = |hs: &[u32]| -> Vec<(u32, bool)> { hs.iter().map(|&h| (h >> 1, h & 1 == 0)).collect() };
        let mut face_of_cycle = vec![u32::MAX; cycles.len()];
        let mut faces: Vec<Face> = Vec::new();
        for (c, (a2, hs)) in cycles.iter().enumerate() {
            if *a2 > 0 {
                face_of_cycle[c] = faces.len() as u32;
                faces.push(Face { boundary: as_pairs(hs), area: ring_area(&ring_pts(hs)), holes: Vec::new() });
            }
        }
        let half_face: Vec<u32> = (0..nh).map(|h| face_of_cycle[cycle[h] as usize]).collect();
        // the parts of the network and the face each part lies in (exact point tests on the grid)
        let mut uf: Vec<u32> = (0..nn as u32).collect();
        for ed in &edges {
            unite(&mut uf, ed.from, ed.to);
        }
        let comp: Vec<u32> = (0..nn as u32).map(|n| find(&mut uf, n)).collect();
        let mut outer: BTreeMap<u32, usize> = BTreeMap::new();
        for (c, (a2, hs)) in cycles.iter().enumerate() {
            if *a2 <= 0 {
                let k = comp[origin(hs[0] as usize)];
                outer.entry(k).or_insert(c);
            }
        }
        if !faces.is_empty() && outer.len() > 1 {
            let face_grid: Vec<Vec<P>> = cycles.iter().filter(|c| c.0 > 0).map(|c| ring_grid(&c.1)).collect();
            let face_comp: Vec<u32> = cycles.iter().filter(|c| c.0 > 0).map(|c| comp[origin(c.1[0] as usize)]).collect();
            let face_a2: Vec<i128> = cycles.iter().filter(|c| c.0 > 0).map(|c| c.0).collect();
            for (&k, &oc) in &outer {
                let q = verts[node_v[k as usize] as usize];
                let mut best: Option<(i128, usize)> = None;
                for f in 0..face_grid.len() {
                    if face_comp[f] == k || best.is_some_and(|b| face_a2[f] >= b.0) {
                        continue;
                    }
                    if inside_grid(&face_grid[f], q) {
                        best = Some((face_a2[f], f));
                    }
                }
                if let Some((_, f)) = best {
                    faces[f].holes.push(as_pairs(&cycles[oc].1));
                }
            }
        }
        Ok(Network { nodes, edges, faces, issues, options: *options, lines: lines.len() as u32, half_face, grid: gridpts })
    }

    /// The point of the network nearest to `p` (None for an empty network).
    pub fn nearest(&self, p: Pt) -> Option<Nearest> {
        let mut best: Option<Nearest> = None;
        for (e, ed) in self.edges.iter().enumerate() {
            let mut along = 0.0;
            for w in ed.points.windows(2) {
                let (d, t) = seg_dist(p, w[0], w[1]);
                let l = dist(w[0], w[1]);
                if best.is_none_or(|b| d < b.distance) {
                    best = Some(Nearest {
                        edge: e as u32,
                        line: ed.line,
                        point: clean(lerp(w[0], w[1], t)),
                        distance: d,
                        position: ed.start + along + l * t,
                    });
                }
                along += l;
            }
        }
        best
    }

    /// the distance from `p` to the nearest centre line (infinity for an empty network)
    pub fn distance(&self, p: Pt) -> f64 {
        self.nearest(p).map_or(f64::INFINITY, |n| n.distance)
    }

    /// the connected parts
    pub fn components(&self) -> Components {
        let nn = self.nodes.len();
        let mut uf: Vec<u32> = (0..nn as u32).collect();
        for ed in &self.edges {
            unite(&mut uf, ed.from, ed.to);
        }
        let mut id: BTreeMap<u32, u32> = BTreeMap::new();
        let mut of_node = Vec::with_capacity(nn);
        for n in 0..nn as u32 {
            let r = find(&mut uf, n);
            let k = id.len() as u32;
            of_node.push(*id.entry(r).or_insert(k));
        }
        let of_edge = self.edges.iter().map(|e| of_node[e.from as usize]).collect();
        Components { count: id.len() as u32, of_node, of_edge }
    }

    /// the nodes with one arm (dead ends), rising
    pub fn dead_ends(&self) -> Vec<u32> {
        (0..self.nodes.len() as u32).filter(|&n| self.nodes[n as usize].kind == NodeKind::End).collect()
    }

    /// the length of a line as it is in the network (its edges together; 0 for a line left out)
    pub fn line_length(&self, line: u32) -> f64 {
        self.edges.iter().filter(|e| e.line == line).fold(0.0, |s, e| s + e.length)
    }
}

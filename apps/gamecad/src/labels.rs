// labels -- where the names go, the way maps place them: by priority (squares and special buildings, then streets,
// lanes, paths, rails and rivers, then shops, stops and the names of points, last green and water), each tries a few
// places in turn and takes the first where it overlaps no name placed before it, no symbol of a point (a stop, a
// fountain, the start) and no band of another way or the tram; a name that finds no place is tried smaller, and the
// lower ones are left out when nothing fits (squares and special buildings are always shown); the names of green and
// water keep off buildings and squares too.  The places:
//
//   along a line   the middle of its longest segment, then further along it and on its other segments, turned with
//                  the segment to read from the left; the name must fit on the segment
//   in an area     its centre, then above and below it and to its sides, upright or along the area's longest edge;
//                  the name must lie inside the area
//   around a point above it, below, right, left, then the corners
//
// The names are text in metres, so where they go does not depend on the zoom: one placement serves the editor's view
// at every scale and the pictures alike.  Deterministic: a fixed order of the names (priority, then the plan's order)
// and of the places, plane geometry with + - * / and square roots only.

use alloc::string::String;
use alloc::vec::Vec;

use crate::geo::*;

/// where a name may go
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// inside a ring
    Area(Vec<P>),
    /// along a polyline
    Along(Vec<P>),
    /// around a point with a symbol of this radius
    Around(P, f64),
}

/// a name to place
#[derive(Clone, Debug, PartialEq)]
pub struct Req {
    pub owner: u32,
    /// 1 squares and special buildings, 2 ways, rails and rivers, 3 shops, stops and points, 4 green and water
    pub prio: u8,
    pub text: String,
    pub height: f64,
    pub color: u32,
    pub place: Place,
}

/// a name placed: centred on `at`, turned by `rotation` (radians), at its height
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub owner: u32,
    pub text: String,
    pub at: P,
    pub height: f64,
    pub rotation: f64,
    pub color: u32,
    /// its box in the plan; whether it found no free place (a square's or special building's, shown anyway)
    pub quad: [P; 4],
    pub forced: bool,
}

/// what names keep clear of
#[derive(Clone, Debug, PartialEq)]
pub enum Obstacle {
    /// a point's symbol: its centre and radius, its item
    Disc(P, f64, u32),
    /// a band along a segment: its ends, half width, its item; `tram`: the tram's (a street's name may lie on it)
    Band(P, P, f64, u32, bool),
    /// a building's, a square's or a water's area: the names of green and water keep off it
    Area(Vec<P>, u32),
}

/// the corners of an oriented box: `b` (x0, y0, x1, y1 around the anchor, unturned) turned by (c, s) and moved to `at`
fn quad(b: [f64; 4], at: P, c: f64, s: f64) -> [P; 4] {
    let t = |x: f64, y: f64| [at[0] + c * x - s * y, at[1] + s * x + c * y];
    [t(b[0], b[1]), t(b[2], b[1]), t(b[2], b[3]), t(b[0], b[3])]
}

fn bbox(q: &[P]) -> [f64; 4] {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for p in q {
        b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
    }
    b
}

/// two convex polygons closer than `gap` (separating axes over the edges of both)
fn convex_near(a: &[P], b: &[P], gap: f64) -> bool {
    for poly in [a, b] {
        let n = poly.len();
        for i in 0..n {
            let e = sub(poly[(i + 1) % n], poly[i]);
            let l = len(e);
            if l <= 0.0 {
                continue;
            }
            let ax = [-e[1] / l, e[0] / l];
            let (mut a0, mut a1, mut b0, mut b1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
            for p in a {
                let d = dot(*p, ax);
                a0 = a0.min(d);
                a1 = a1.max(d);
            }
            for p in b {
                let d = dot(*p, ax);
                b0 = b0.min(d);
                b1 = b1.max(d);
            }
            if a1 + gap <= b0 || b1 + gap <= a0 {
                return false;
            }
        }
    }
    true
}

/// (tests) the pairs of names whose boxes overlap, and the names that cover a point's symbol not their own
pub fn clashes(placed: &[Placed], obs: &[Obstacle]) -> (usize, usize) {
    let mut pairs = 0;
    for i in 0..placed.len() {
        for j in i + 1..placed.len() {
            if convex_near(&placed[i].quad, &placed[j].quad, 0.0) {
                pairs += 1;
            }
        }
    }
    let mut discs = 0;
    for p in placed {
        for o in obs {
            if let Obstacle::Disc(c, r, own) = o {
                if *own != p.owner && dist_quad(*c, &p.quad) < *r {
                    discs += 1;
                }
            }
        }
    }
    (pairs, discs)
}

/// the distance from a point to a convex quad (0 inside)
fn dist_quad(p: P, q: &[P; 4]) -> f64 {
    if inside(p, q) {
        return 0.0;
    }
    let mut d = f64::MAX;
    for i in 0..4 {
        d = d.min(dist_seg(p, q[i], q[(i + 1) % 4]));
    }
    d
}

/// a box lies inside a ring: its corners inside, no edge of the ring through it
fn quad_in_ring(q: &[P; 4], ring: &[P]) -> bool {
    if !q.iter().all(|p| inside(*p, ring)) {
        return false;
    }
    for i in 0..4 {
        for (c, d) in segs(ring, true) {
            if seg_cross(q[i], q[(i + 1) % 4], c, d).is_some() {
                return false;
            }
        }
    }
    true
}

/// a box and a ring meet: a corner of one inside the other, or edges crossing
fn quad_hits_ring(q: &[P; 4], ring: &[P]) -> bool {
    if q.iter().any(|p| inside(*p, ring)) || ring.iter().any(|p| inside(*p, q)) {
        return true;
    }
    for i in 0..4 {
        for (c, d) in segs(ring, true) {
            if seg_cross(q[i], q[(i + 1) % 4], c, d).is_some() {
                return true;
            }
        }
    }
    false
}

/// an angle turned to read from the left: within (-90°, 90°]
fn readable(a: f64) -> f64 {
    let pi = core::f64::consts::PI;
    let mut a = a;
    while a > 0.5 * pi + 1e-9 {
        a -= pi;
    }
    while a <= -0.5 * pi + 1e-9 {
        a += pi;
    }
    a
}

fn angle(d: P) -> f64 {
    geom::math::atan2(d[1], d[0])
}

fn cos_sin(a: f64) -> (f64, f64) {
    let (s, c) = render2d::math::sincos(a);
    (c, s)
}

/// the places to try for a name of box `b`: (anchor, rotation)
fn candidates(req: &Req, b: [f64; 4]) -> Vec<(P, f64)> {
    let (w, h) = (b[2] - b[0], b[3] - b[1]);
    let mut out = Vec::new();
    match &req.place {
        Place::Around(p, r) => {
            let gap = 0.35 * h;
            let dy = r + gap + 0.5 * h;
            let dx = r + gap + 0.5 * w;
            for (x, y) in [(0.0, dy), (0.0, -dy), (dx, 0.0), (-dx, 0.0), (dx, dy), (-dx, dy), (dx, -dy), (-dx, -dy)] {
                out.push(([p[0] + x, p[1] + y], 0.0));
            }
        }
        Place::Along(pts) => {
            let mut order: Vec<(f64, usize)> = (0..pts.len().saturating_sub(1)).map(|i| (dist(pts[i], pts[i + 1]), i)).collect();
            order.sort_by(|x, y| y.0.partial_cmp(&x.0).unwrap_or(core::cmp::Ordering::Equal).then(x.1.cmp(&y.1)));
            for (l, i) in order {
                let (a, c) = (pts[i], pts[i + 1]);
                let rot = readable(angle(sub(c, a)));
                for t in [0.5f64, 0.36, 0.64, 0.22, 0.78, 0.1, 0.9] {
                    let room = t.min(1.0 - t) * l;
                    if room >= 0.5 * w + 0.5 {
                        out.push((lerp(a, c, t), rot));
                    }
                }
            }
        }
        Place::Area(ring) => {
            let c = centroid(ring);
            let n = ring.len();
            let mut long = (0.0, 0.0);
            for i in 0..n {
                let e = sub(ring[(i + 1) % n], ring[i]);
                let l = len(e);
                if l > long.0 + 1e-9 {
                    long = (l, readable(angle(e)));
                }
            }
            let mut rots = alloc::vec![0.0];
            if long.1.abs() > 0.17 {
                rots.push(long.1);
            }
            for rot in rots {
                let (co, si) = cos_sin(rot);
                let (u, v) = ([co, si], [-si, co]);
                for (ku, kv) in [(0.0, 0.0), (0.0, 1.0), (0.0, -1.0), (0.0, 2.0), (0.0, -2.0), (1.0, 0.0), (-1.0, 0.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0),
                                 (0.0, 3.0), (0.0, -3.0)] {
                    let at = add(c, add(mul(u, ku * 0.4 * w), mul(v, kv * 1.4 * h)));
                    out.push((at, rot));
                }
            }
        }
    }
    out
}

/// the scales a name is tried at before it is left out
fn scales(prio: u8) -> &'static [f64] {
    match prio {
        1 => &[1.0, 0.8, 0.6],
        2 => &[1.0, 0.8, 0.6],
        3 => &[1.0, 0.75, 0.55],
        _ => &[1.0, 0.7, 0.5],
    }
}

/// place the names: `measure(text, height)` gives a name's box around its anchor (centred, unturned), None when it
/// cannot be laid out
pub fn place(reqs: &[Req], obs: &[Obstacle], measure: &mut dyn FnMut(&str, f64) -> Option<[f64; 4]>) -> Vec<Placed> {
    let mut order: Vec<usize> = (0..reqs.len()).collect();
    order.sort_by_key(|&i| (reqs[i].prio, reqs[i].owner, i));
    let obs_boxes: Vec<[f64; 4]> = obs.iter().map(|o| match o {
        Obstacle::Disc(c, r, _) => [c[0] - r, c[1] - r, c[0] + r, c[1] + r],
        Obstacle::Band(a, b, h, _, _) => [a[0].min(b[0]) - h, a[1].min(b[1]) - h, a[0].max(b[0]) + h, a[1].max(b[1]) + h],
        Obstacle::Area(ring, _) => bbox(ring),
    }).collect();
    let mut done: Vec<([P; 4], [f64; 4])> = Vec::new();
    let mut out = Vec::new();
    for i in order {
        let r = &reqs[i];
        if r.text.is_empty() || !(r.height > 0.0) {
            continue;
        }
        let mut chosen: Option<(P, f64, f64, [P; 4])> = None;
        let mut first: Option<(P, f64, f64, [P; 4])> = None;
        'scales: for &k in scales(r.prio) {
            let h = r.height * k;
            let Some(b) = measure(&r.text, h) else { break };
            let gap = 0.3 * h + 0.3;
            for (at, rot) in candidates(r, b) {
                let (co, si) = cos_sin(rot);
                let q = quad(b, at, co, si);
                if first.is_none() {
                    first = Some((at, rot, h, q));
                }
                if let Place::Area(ring) = &r.place {
                    if !quad_in_ring(&q, ring) {
                        continue;
                    }
                }
                let qb = bbox(&q);
                let grown = [qb[0] - gap, qb[1] - gap, qb[2] + gap, qb[3] + gap];
                let mut free = !done.iter().any(|(dq, db)| boxes_meet(*db, grown, 0.0) && convex_near(dq, &q, gap));
                if free {
                    for (o, ob) in obs.iter().zip(&obs_boxes) {
                        if !boxes_meet(*ob, grown, 0.0) {
                            continue;
                        }
                        let hit = match o {
                            Obstacle::Disc(c, rad, own) => *own != r.owner && dist_quad(*c, &q) < rad + gap,
                            Obstacle::Area(ring, own) => r.prio >= 4 && *own != r.owner && quad_hits_ring(&q, ring),
                            Obstacle::Band(a, bb, hw, own, tram) => {
                                // (a street's name may lie on the tram that runs along it)
                                if *own == r.owner || *tram && matches!(r.place, Place::Along(_)) {
                                    false
                                } else {
                                    let d = sub(*bb, *a);
                                    let l = len(d);
                                    let nrm = if l > 0.0 { [-d[1] / l * hw, d[0] / l * hw] } else { [0.0, *hw] };
                                    let band = [add(*a, nrm), add(*bb, nrm), sub(*bb, nrm), sub(*a, nrm)];
                                    convex_near(&band, &q, gap)
                                }
                            }
                        };
                        if hit {
                            free = false;
                            break;
                        }
                    }
                }
                if free {
                    chosen = Some((at, rot, h, q));
                    break 'scales;
                }
            }
        }
        // squares and special buildings always show their names (at their first place if nothing is free)
        let forced = chosen.is_none() && r.prio == 1;
        if forced {
            chosen = first;
        }
        if let Some((at, rot, h, q)) = chosen {
            let qb = bbox(&q);
            done.push((q, qb));
            out.push(Placed { owner: r.owner, text: r.text.clone(), at, height: h, rotation: rot, color: r.color, quad: q, forced });
        }
    }
    out
}

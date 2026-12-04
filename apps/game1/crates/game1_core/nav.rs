// nav -- the bots' ways over a map (docs/GAME1.md, "Bots"): the way points ("@weg": where a figure's feet stand), the
// links between them with their kind, the high places (way points named "@weg NAME": a platform, a footbridge, a roof, a
// terrace), the shortest way between two points, and how a figure follows a link.  The bake (apps/game1/src/bake.rs)
// finds the links and their kinds once, with lib/physics and the movement itself; the client and the server read them
// from the .g1m and compute the same ways (+ - * /, square roots and comparisons in the points' order: the same on every
// target)
//
//   LINK_*      a link's kind: WALK, STAIRS, RAMP go both ways (the ground along the line is there and never steps more
//               than a stair; STAIRS climbs in steps, RAMP on a slope), DROP goes one way, down from a ledge (a figure
//               that runs straight at the lower point gets there: the bake ran the movement to see it)
//   Nav         the points, the links out of each point, the place of each point, the places (the high ground)
//   Nav::next   the next point on the shortest way from a to b;  Nav::costs: the shortest way's length from a to every point
//   axes        the two axes of NetInput that run a figure looking along `yaw` in a direction on the ground (the bots'
//               way of walking); steer: straight from `feet` at a point
//
// The length of a way: a link costs its length in metres (a drop its length on the ground: falling costs no time).
// Dijkstra's search over arrays, the smaller index first among equals: a few hundred points, asked when a bot reaches a
// point, never all pairs at load (a map loads at once, also the thousand broken copies of a test).

use alloc::string::String;
use alloc::vec::Vec;

use physics::Vec3;

/// a link's kind: level ground (both ways)
pub const LINK_WALK: u8 = 0;
/// stairs: up and down in steps (both ways)
pub const LINK_STAIRS: u8 = 1;
/// a ramp: up and down a slope (both ways)
pub const LINK_RAMP: u8 = 2;
/// down from a ledge (this way only)
pub const LINK_DROP: u8 = 3;
/// the kinds
pub const LINK_KINDS: usize = 4;
/// each kind's name (reports, pictures)
pub const LINK_NAMES: [&str; LINK_KINDS] = ["gehen", "Treppe", "Rampe", "hinunter"];

/// a figure has reached a way point within this distance on the ground (m) and this height
pub const REACH: f64 = 1.2;
pub const REACH_UP: f64 = 1.0;
/// a way point lies on high ground when it stands this much above the map's lowest way point (m)
pub const HIGH: f64 = 1.0;

/// a link out of a point
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    pub to: usize,
    pub kind: u8,
}

/// a high place: its name ("Steg") and its way points
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub name: String,
    pub points: Vec<usize>,
}

/// a map's ways (see the module header)
#[derive(Clone, Debug, Default)]
pub struct Nav {
    /// the way points (feet)
    pub points: Vec<Vec3>,
    /// the links out of each point (a two-way link is in both lists)
    pub links: Vec<Vec<Link>>,
    /// the place each point lies on (an index of `places`)
    pub place_of: Vec<Option<usize>>,
    pub places: Vec<Place>,
}

impl Nav {
    /// the ways of these points: each one's place name ("" none) and the links as (from, to, kind), indices of `points`;
    /// a link of a two-way kind serves both ways, a second link between the same points counts once
    pub fn new(points: Vec<Vec3>, names: &[&str], links: &[(usize, usize, u8)]) -> Nav {
        let n = points.len();
        let mut out: Vec<Vec<Link>> = alloc::vec![Vec::new(); n];
        let mut add = |a: usize, b: usize, kind: u8| {
            if a < n && b < n && a != b && !out[a].iter().any(|l| l.to == b) {
                out[a].push(Link { to: b, kind });
            }
        };
        for &(a, b, kind) in links {
            add(a, b, kind);
            if kind != LINK_DROP {
                add(b, a, kind);
            }
        }
        for l in out.iter_mut() {
            l.sort_unstable_by_key(|x| x.to);
        }
        let mut places: Vec<Place> = Vec::new();
        let mut place_of = alloc::vec![None; n];
        for (k, name) in names.iter().enumerate().take(n) {
            if name.is_empty() {
                continue;
            }
            let at = match places.iter().position(|p| p.name == *name) {
                Some(i) => i,
                None => {
                    places.push(Place { name: String::from(*name), points: Vec::new() });
                    places.len() - 1
                }
            };
            places[at].points.push(k);
            place_of[k] = Some(at);
        }
        Nav { points, links: out, place_of, places }
    }

    /// the link from a to b (None: none)
    pub fn link(&self, a: usize, b: usize) -> Option<Link> {
        self.links.get(a)?.iter().find(|l| l.to == b).copied()
    }

    /// what following a link costs (m)
    pub fn cost(&self, a: usize, l: Link) -> f64 {
        let d = self.points[l.to] - self.points[a];
        if l.kind == LINK_DROP { Vec3::new(d.x, 0.0, d.z).length() } else { d.length() }
    }

    /// the shortest way's length from `a` to every point (INFINITY: no way) and the point before each on it (usize::MAX:
    /// none)
    pub fn costs(&self, a: usize) -> (Vec<f64>, Vec<usize>) {
        let n = self.points.len();
        let mut dist = alloc::vec![f64::INFINITY; n];
        let mut prev = alloc::vec![usize::MAX; n];
        let mut done = alloc::vec![false; n];
        if a >= n {
            return (dist, prev);
        }
        dist[a] = 0.0;
        loop {
            let mut at = usize::MAX;
            for k in 0..n {
                if !done[k] && dist[k].is_finite() && (at == usize::MAX || dist[k] < dist[at]) {
                    at = k;
                }
            }
            if at == usize::MAX {
                break;
            }
            done[at] = true;
            for l in &self.links[at] {
                let d = dist[at] + self.cost(at, *l);
                if d < dist[l.to] {
                    dist[l.to] = d;
                    prev[l.to] = at;
                }
            }
        }
        (dist, prev)
    }

    /// the next point on the shortest way from a to b (None: a == b, or no way)
    pub fn next(&self, a: usize, b: usize) -> Option<usize> {
        if a == b || b >= self.points.len() {
            return None;
        }
        let (_, prev) = self.costs(a);
        let mut k = b;
        let mut steps = 0;
        while prev.get(k).copied()? != a {
            k = prev[k];
            steps += 1;
            if k == usize::MAX || steps > self.points.len() {
                return None;
            }
        }
        Some(k)
    }

    /// the whole shortest way from a to b (a first; empty: no way)
    pub fn way(&self, a: usize, b: usize) -> Vec<usize> {
        let mut v = alloc::vec![a];
        let mut at = a;
        while at != b {
            match self.next(at, b) {
                Some(k) => {
                    v.push(k);
                    at = k;
                }
                None => return Vec::new(),
            }
            if v.len() > self.points.len() {
                return Vec::new();
            }
        }
        v
    }

    /// is point k on a high place
    pub fn high(&self, k: usize) -> bool {
        self.place_of.get(k).is_some_and(|p| p.is_some())
    }

    /// has a figure whose feet are at `feet` reached point k
    pub fn reached(&self, k: usize, feet: Vec3) -> bool {
        let p = self.points[k];
        let (dx, dz) = (p.x - feet.x, p.z - feet.z);
        dx * dx + dz * dz < REACH * REACH && (feet.y - p.y).abs() < REACH_UP
    }
}

/// the axes (move_x, move_z) that run a figure looking along `yaw` along `go` (on the ground: its y is 0; both 0 for a
/// vector of no length)
pub fn axes(yaw: f64, go: Vec3) -> (f64, f64) {
    let l = go.length();
    if l <= 1e-6 {
        return (0.0, 0.0);
    }
    let (sn, cs) = physics::math::sincos(yaw);
    let fwd = Vec3::new(-sn, 0.0, -cs);
    let right = Vec3::new(cs, 0.0, -sn);
    let dir = go * (1.0 / l);
    (dir.dot(right), dir.dot(fwd))
}

/// the axes that run a figure at `feet`, looking along `yaw`, straight at `to` on the ground
pub fn steer(yaw: f64, feet: Vec3, to: Vec3) -> (f64, f64) {
    axes(yaw, Vec3::new(to.x - feet.x, 0.0, to.z - feet.z))
}

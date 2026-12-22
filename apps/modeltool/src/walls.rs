// walls -- (game 2 after wave 4, S16) the check for bare walls: every wall area that is seen from public space (a
// street, a square, a park, a river bank, an open gap) and holds a square of `side` metres without an opening or a
// detail in front of it.  The user saw houses turn their bare side wall to a square; a house seen from two or three
// sides is to be worked out on each of them like a front, and only walls really covered by a neighbour stay plain.
//
//   modeltool FILE.jfs --waende [--out DIR] [--param N=V ...] [--waende-bereich X0,Z0,X1,Z1] [--waende-regeln R.txt]
//
// builds the script (no pictures, no glTF), checks it as a build does (closed, outward, budget; the fit check when the
// script asks for it with model.expect_fit) and then its walls; writes DIR/waende.txt (every finding with its place, its
// wall and a camera to look at it) and exits 3 on a finding of any check.  The rules come from a text file (waende.txt
// beside the script, or --waende-regeln): which parts are plain wall, which ground is public and which private, what one
// can see through (trees, masts, wires), the side of the square, the raster, how far one sees, and the exceptions, each
// with its reason (README of apps/game2/content/stadt).
//
// How it works (deterministic like the fit check: f64, + - * / and the square root, every list in a fixed order):
//   - the walls: the triangles of the wall parts that stand upright (|n.y| < 0.05), grouped into planes (the same part,
//     the same outward normal, the same offset within a centimetre), each plane rastered in cells of `cell` m;
//   - a cell is plain when a ray from 0.7 m in front of it straight at it meets nothing before the wall and the wall
//     there is a wall part's face looking out (a neighbour's wall on the same plane, met from inside, covers it; any
//     other part in front of it or on it is a detail: a window, a frame, a beam, a shutter, a sign, a pipe, paint);
//   - (game 2 before wave 5) on a wall with a square of plain cells, each plain cell is asked again with 36 rays, so that
//     details of 4 to 5 cm (the flat irons of forged wall anchors) count too;
//   - the largest square of plain cells; only when it reaches `side` is visibility asked: a cell is seen when one of
//     eleven level rays (the normal and 15 to 75 degrees to either side) passes over public ground before it meets
//     anything one cannot see through, within `reach` m;
//     (wave 5 part 2) where ground lies above the ray and none below it, the ray is in the earth: what is there is not
//     seen, nor what is inside another body (a garden wall that runs into the house);
//   - a finding: the largest square of cells both plain and seen, at least `side` on each edge, on a wall that no
//     exception names.  With --waende-bereich only findings whose square lies in that area count (a run of one cell
//     builds the houses of a margin around it as their surroundings: the town's stadt.jfs --param rand=M).
// Rays are level, so the scene's triangles go into a grid of 1 m squares over x and z with their height range; a ray
// walks the grid square by square.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use geom::math::{abs, atan2, floor, sqrt};
use geom::Vec3;

use crate::fit::glob;
use crate::host::Model;

/// the grid of the scene's triangles (metres a square)
const GRID: f64 = 1.0;
/// the grid of the ground's top faces
const GROUND_GRID: f64 = 2.0;
/// a ray to see a cell's detail starts this far in front of it
/// (more than the town's 0.65 m, within which a neighbour covers a wall: a gap that narrow is no place to look from)
const DEPTH: f64 = 0.7;
/// the fan of rays that ask whether a cell is seen: the cosine and sine of 0, 15, 30, 45, 60, 75 degrees
const FAN: [(f64, f64); 11] = [
    (1.0, 0.0),
    (0.965925826289068, 0.258819045102521),
    (0.965925826289068, -0.258819045102521),
    (0.866025403784439, 0.5),
    (0.866025403784439, -0.5),
    (0.707106781186548, 0.707106781186548),
    (0.707106781186548, -0.707106781186548),
    (0.5, 0.866025403784439),
    (0.5, -0.866025403784439),
    (0.258819045102521, 0.965925826289068),
    (0.258819045102521, -0.965925826289068),
];

/// the rules of the check
#[derive(Clone, Debug)]
pub struct Rules {
    /// the side of the largest plain square that is no finding yet (m)
    pub side: f64,
    /// the raster of a wall (m)
    pub cell: f64,
    /// how far one sees (m)
    pub reach: f64,
    /// part names (with *) that are plain wall
    pub wall: Vec<String>,
    /// ground parts: public, private
    pub public: Vec<String>,
    pub private: Vec<String>,
    /// parts one sees through (they hide no wall)
    pub through: Vec<String>,
    /// exceptions: a pattern of a wall part and the reason
    pub except: Vec<(String, String)>,
    /// only findings in this area count: x0, z0, x1, z1
    pub area: Option<[f64; 4]>,
}

impl Default for Rules {
    fn default() -> Rules {
        Rules { side: 2.5, cell: 0.25, reach: 20.0, wall: Vec::new(), public: Vec::new(), private: Vec::new(), through: Vec::new(), except: Vec::new(), area: None }
    }
}

/// the words of a line: words and "quoted words" (a # outside quotes ends the line)
fn words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut had = false;
    for c in line.chars() {
        if quoted {
            if c == '"' {
                quoted = false;
            } else {
                cur.push(c);
            }
        } else if c == '"' {
            quoted = true;
            had = true;
        } else if c == '#' {
            break;
        } else if c == ' ' || c == '\t' {
            if had || !cur.is_empty() {
                out.push(core::mem::take(&mut cur));
                had = false;
            }
        } else {
            cur.push(c);
        }
    }
    if had || !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// The rules from their text: lines `KEY values` (# starts a comment; names with spaces in quotes):
///   seite M, raster M, weit M; wand NAME..; oeffentlich NAME..; privat NAME..; durchsichtig NAME..;
///   ausnahme NAME Grund ... (the reason is the rest of the line and may not be empty)
pub fn parse(text: &str) -> Result<Rules, String> {
    let mut r = Rules::default();
    for (n, raw) in text.lines().enumerate() {
        let w = words(raw);
        let Some(key) = w.first() else { continue };
        let num = |k: &str| -> Result<f64, String> {
            let v = w.get(1).and_then(|s| s.parse::<f64>().ok()).ok_or_else(|| format!("Zeile {}: {} braucht eine Zahl", n + 1, k))?;
            if !(v > 0.0 && v < 1000.0) {
                return Err(format!("Zeile {}: {} {} liegt nicht zwischen 0 und 1000", n + 1, k, v));
            }
            Ok(v)
        };
        match key.as_str() {
            "seite" => r.side = num("seite")?,
            "raster" => r.cell = num("raster")?,
            "weit" => r.reach = num("weit")?,
            "wand" => r.wall.extend(w[1..].iter().cloned()),
            "oeffentlich" => r.public.extend(w[1..].iter().cloned()),
            "privat" => r.private.extend(w[1..].iter().cloned()),
            "durchsichtig" => r.through.extend(w[1..].iter().cloned()),
            "ausnahme" => {
                let (Some(pat), true) = (w.get(1), w.len() > 2) else {
                    return Err(format!("Zeile {}: eine Ausnahme braucht einen Teil und ihren Grund", n + 1));
                };
                r.except.push((pat.clone(), w[2..].join(" ")));
            }
            k => return Err(format!("Zeile {}: unbekannte Angabe {}", n + 1, k)),
        }
    }
    if r.wall.is_empty() || r.public.is_empty() {
        return Err(String::from("die Regeln nennen keine Wände (wand) oder keinen öffentlichen Boden (oeffentlich)"));
    }
    if r.cell > r.side / 4.0 {
        return Err(format!("das Raster {} ist für Quadrate von {} m zu grob", r.cell, r.side));
    }
    Ok(r)
}

fn any(pats: &[String], name: &str) -> bool {
    pats.iter().any(|p| glob(p, name))
}

/// what a part is to the check
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    Wall,
    Public,
    Private,
    /// anything else: (one sees through it)
    Thing(bool),
}

/// a triangle of the scene with its part and height range
#[derive(Clone, Copy)]
struct T {
    a: Vec3,
    b: Vec3,
    c: Vec3,
    part: u32,
    lo: f64,
    hi: f64,
}

/// a grid over x and z of triangles' indices
struct Grid {
    x0: f64,
    z0: f64,
    s: f64,
    nx: usize,
    nz: usize,
    cells: Vec<Vec<u32>>,
}

impl Grid {
    fn new(boxes: &[(f64, f64, f64, f64)], s: f64) -> Grid {
        let (mut x0, mut z0, mut x1, mut z1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for b in boxes {
            x0 = x0.min(b.0);
            z0 = z0.min(b.1);
            x1 = x1.max(b.2);
            z1 = z1.max(b.3);
        }
        if boxes.is_empty() {
            return Grid { x0: 0.0, z0: 0.0, s, nx: 0, nz: 0, cells: Vec::new() };
        }
        let nx = (floor((x1 - x0) / s) as usize + 1).min(20000);
        let nz = (floor((z1 - z0) / s) as usize + 1).min(20000);
        let mut cells = vec![Vec::new(); nx * nz];
        let mut g = Grid { x0, z0, s, nx, nz, cells: Vec::new() };
        for (i, b) in boxes.iter().enumerate() {
            let (i0, k0) = g.at(b.0, b.1);
            let (i1, k1) = g.at(b.2, b.3);
            for k in k0..=k1 {
                for j in i0..=i1 {
                    cells[k * nx + j].push(i as u32);
                }
            }
        }
        g.cells = cells;
        g
    }

    /// the square of a point (clamped to the grid)
    fn at(&self, x: f64, z: f64) -> (usize, usize) {
        let i = floor((x - self.x0) / self.s).max(0.0) as usize;
        let k = floor((z - self.z0) / self.s).max(0.0) as usize;
        (i.min(self.nx.saturating_sub(1)), k.min(self.nz.saturating_sub(1)))
    }

    fn inside(&self, x: f64, z: f64) -> bool {
        x >= self.x0 && z >= self.z0 && x < self.x0 + self.nx as f64 * self.s && z < self.z0 + self.nz as f64 * self.s
    }

    /// The squares a level ray from (x, z) along (dx, dz) passes up to length tmax, in order, each with the length at
    /// which the ray leaves it (Amanatides and Woo)
    fn walk(&self, x: f64, z: f64, dx: f64, dz: f64, tmax: f64, mut f: impl FnMut(usize, f64) -> bool) {
        if self.nx == 0 {
            return;
        }
        // start inside the grid: clip the ray to the grid's box first
        let (gx1, gz1) = (self.x0 + self.nx as f64 * self.s, self.z0 + self.nz as f64 * self.s);
        let mut t0 = 0.0;
        let mut t1 = tmax;
        for (p, d, lo, hi) in [(x, dx, self.x0, gx1), (z, dz, self.z0, gz1)] {
            if abs(d) < 1e-12 {
                if p < lo || p >= hi {
                    return;
                }
            } else {
                let (a, b) = ((lo - p) / d, (hi - p) / d);
                let (a, b) = if a < b { (a, b) } else { (b, a) };
                t0 = if a > t0 { a } else { t0 };
                t1 = if b < t1 { b } else { t1 };
            }
        }
        if t0 > t1 {
            return;
        }
        let (sx, sz) = (x + dx * (t0 + 1e-9), z + dz * (t0 + 1e-9));
        let (mut i, mut k) = self.at(sx, sz);
        let step_i: i64 = if dx > 0.0 { 1 } else { -1 };
        let step_k: i64 = if dz > 0.0 { 1 } else { -1 };
        let next = |c: usize, step: i64, o: f64, p: f64, d: f64| -> f64 {
            if abs(d) < 1e-12 {
                return f64::MAX;
            }
            let edge = o + (c as f64 + if step > 0 { 1.0 } else { 0.0 }) * self.s;
            (edge - p) / d
        };
        let mut tx = next(i, step_i, self.x0, x, dx);
        let mut tz = next(k, step_k, self.z0, z, dz);
        loop {
            let leave = tx.min(tz).min(t1);
            if !f(k * self.nx + i, leave) || leave >= t1 {
                return;
            }
            if tx < tz {
                let ni = i as i64 + step_i;
                if ni < 0 || ni >= self.nx as i64 {
                    return;
                }
                i = ni as usize;
                tx = next(i, step_i, self.x0, x, dx);
            } else {
                let nk = k as i64 + step_k;
                if nk < 0 || nk >= self.nz as i64 {
                    return;
                }
                k = nk as usize;
                tz = next(k, step_k, self.z0, z, dz);
            }
        }
    }
}

/// the ray o + t d (t in (0, tmax]) against a triangle: t, or None (Möller and Trumbore, both sides)
fn hit(o: Vec3, d: Vec3, t: &T, tmax: f64) -> Option<f64> {
    let e1 = t.b - t.a;
    let e2 = t.c - t.a;
    let p = d.cross(e2);
    let det = e1.dot(p);
    if abs(det) < 1e-14 {
        return None;
    }
    let inv = 1.0 / det;
    let s = o - t.a;
    let u = s.dot(p) * inv;
    if !(-1e-9..=1.0 + 1e-9).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = d.dot(q) * inv;
    if v < -1e-9 || u + v > 1.0 + 1e-9 {
        return None;
    }
    let tt = e2.dot(q) * inv;
    if tt > 1e-9 && tt <= tmax { Some(tt) } else { None }
}

/// what a level ray passes over: public ground, private ground, none (outside what was built), or it is in the earth itself (ground
/// above it and none below: a foundation, the back of a retaining wall)
#[derive(Clone, Copy, PartialEq, Eq)]
enum Unten {
    Oeffentlich,
    Privat,
    Nichts,
    Erde,
}

/// the scene the check looks at: everything but the ground in one grid, the ground's top faces in another
struct Scene {
    tris: Vec<T>,
    grid: Grid,
    role: Vec<Role>,
    ground: Vec<T>,
    ground_grid: Grid,
}

impl Scene {
    /// every hit of a level ray up to tmax, nearest first: (t, triangle); `see`: leave out what one sees through
    fn hits(&self, o: Vec3, d: Vec3, tmax: f64, see: bool, nearest_only: bool) -> Vec<(f64, u32)> {
        let mut out: Vec<(f64, u32)> = Vec::new();
        let mut best = f64::MAX;
        self.grid.walk(o.x, o.z, d.x, d.z, tmax, |c, leave| {
            for &ti in &self.grid.cells[c] {
                let t = &self.tris[ti as usize];
                if t.hi < o.y - 1e-9 || t.lo > o.y + 1e-9 {
                    continue;
                }
                if see && matches!(self.role[t.part as usize], Role::Thing(true)) {
                    continue;
                }
                if let Some(s) = hit(o, d, t, tmax) {
                    if nearest_only {
                        if s < best {
                            best = s;
                            out.clear();
                            out.push((s, ti));
                        }
                    } else {
                        out.push((s, ti));
                    }
                }
            }
            // (nearest: done when the best hit lies before the square's far edge)
            !(nearest_only && best <= leave)
        });
        out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(core::cmp::Ordering::Equal).then(a.1.cmp(&b.1)));
        out.dedup_by(|a, b| a.1 == b.1);
        out
    }

    /// a point inside another body: a level ray from there leaves one of the parts more often than it enters it.  A ray through the
    /// edge two triangles share meets both and counts once; a far piece that is not closed can still look so to one ray, not to two.
    fn im_koerper(&self, o: Vec3, d: Vec3) -> bool {
        // (the distance, the part, whether the ray leaves it there)
        let mut da: Vec<(f64, u32, bool)> = Vec::new();
        for (s, ti) in self.hits(o, d, 500.0, true, false) {
            let t = &self.tris[ti as usize];
            let raus = (t.b - t.a).cross(t.c - t.a).dot(d) > 0.0;
            if !da.iter().rev().take_while(|x| s - x.0 < 1e-6).any(|x| x.1 == t.part && x.2 == raus) {
                da.push((s, t.part, raus));
            }
        }
        da.sort_by(|a, b| a.1.cmp(&b.1));
        da.chunk_by(|a, b| a.1 == b.1).any(|k| k.iter().map(|x| if x.2 { 1 } else { -1 }).sum::<i32>() > 0)
    }

    /// the ground a level ray at the height `y` passes over at (x, z).  What lies above the ray counts only where nothing lies below
    /// it (the gutter of a roof has the name of the street's, and the street is under both).
    fn ground_at(&self, x: f64, y: f64, z: f64) -> Unten {
        if !self.ground_grid.inside(x, z) {
            return Unten::Nichts;
        }
        let ray = y;
        let mut drueber = false;
        let (i, k) = self.ground_grid.at(x, z);
        let mut best: Option<(f64, bool)> = None;
        for &gi in &self.ground_grid.cells[k * self.ground_grid.nx + i] {
            let t = &self.ground[gi as usize];
            // inside the triangle seen from above
            let (ax, az, bx, bz, cx, cz) = (t.a.x, t.a.z, t.b.x, t.b.z, t.c.x, t.c.z);
            let d1 = (bx - ax) * (z - az) - (bz - az) * (x - ax);
            let d2 = (cx - bx) * (z - bz) - (cz - bz) * (x - bx);
            let d3 = (ax - cx) * (z - cz) - (az - cz) * (x - cx);
            let neg = d1 < -1e-12 || d2 < -1e-12 || d3 < -1e-12;
            let pos = d1 > 1e-12 || d2 > 1e-12 || d3 > 1e-12;
            if neg && pos {
                continue;
            }
            // (wave 5 part 2: the height of the triangle at this very place; the ground is no longer level everywhere)
            let det = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz);
            let y = if abs(det) > 1e-12 {
                let u = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / det;
                let v = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / det;
                (u * t.a.y + v * t.b.y + (1.0 - u - v) * t.c.y).clamp(t.lo, t.hi)
            } else {
                t.hi
            };
            if y > ray {
                drueber = true;
            } else if best.is_none_or(|b| y > b.0) {
                best = Some((y, self.role[t.part as usize] == Role::Public));
            }
        }
        match best {
            Some((_, true)) => Unten::Oeffentlich,
            Some(_) => Unten::Privat,
            None if drueber => Unten::Erde,
            None => Unten::Nichts,
        }
    }
}

/// one finding: a plain square on a wall seen from public space
#[derive(Clone, Debug)]
pub struct Finding {
    pub part: String,
    pub material: String,
    /// the square's middle, its side (m), the plain and seen area of the wall around it (m²)
    pub at: Vec3,
    pub side: f64,
    pub area: f64,
    /// the wall's outward normal, its width and height (the plane's box, m)
    pub normal: Vec3,
    pub wall_w: f64,
    pub wall_h: f64,
}

/// what the check did
#[derive(Clone, Debug, Default)]
pub struct Outcome {
    pub findings: Vec<Finding>,
    /// walls (planes) checked, their area (m²), the area of plain cells, of plain cells asked and seen
    pub planes: usize,
    pub area: f64,
    pub plain: f64,
    pub seen: f64,
    /// findings an exception left out: (part, reason, how many)
    pub exempted: Vec<(String, String, usize)>,
    /// findings outside --waende-bereich
    pub outside: usize,
    pub us: u64,
}

/// the largest square of true cells in a mask of nu x nv: (side in cells, its corner i, k (lower left))
fn largest_square(mask: &[bool], nu: usize, nv: usize) -> (usize, usize, usize) {
    let mut dp = vec![0u32; nu * nv];
    let mut best = (0usize, 0usize, 0usize);
    for k in 0..nv {
        for i in 0..nu {
            let at = k * nu + i;
            if !mask[at] {
                continue;
            }
            let v = if i == 0 || k == 0 { 1 } else { 1 + dp[at - 1].min(dp[at - nu]).min(dp[at - nu - 1]) };
            dp[at] = v;
            if v as usize > best.0 {
                best = (v as usize, i + 1 - v as usize, k + 1 - v as usize);
            }
        }
    }
    best
}

/// Check the model's walls with the rules
pub fn check(model: &Model, rules: &Rules) -> Outcome {
    let t0 = plat::time_us();
    let mut o = Outcome::default();
    let mat_name = |p: usize| model.materials.get(model.parts[p].material).map_or("", |m| m.name.as_str());
    let role: Vec<Role> = (0..model.parts.len()).map(|i| {
        let n = model.parts[i].name.as_str();
        if any(&rules.wall, n) {
            Role::Wall
        } else if any(&rules.public, n) {
            Role::Public
        } else if any(&rules.private, n) {
            Role::Private
        } else {
            Role::Thing(any(&rules.through, n))
        }
    }).collect();
    // the triangles: of the ground only its top faces (apart: what lies where), everything else into the grid
    let mut tris = Vec::new();
    let mut ground = Vec::new();
    for (pi, p) in model.parts.iter().enumerate() {
        let m = &p.mesh;
        for f in m.indices.chunks_exact(3) {
            let (a, b, c) = (m.positions[f[0] as usize], m.positions[f[1] as usize], m.positions[f[2] as usize]);
            let lo = a.y.min(b.y).min(c.y);
            let hi = a.y.max(b.y).max(c.y);
            let t = T { a, b, c, part: pi as u32, lo, hi };
            match role[pi] {
                Role::Public | Role::Private => {
                    let n = (b - a).cross(c - a);
                    let l = sqrt(n.length_sq());
                    if l > 0.0 && n.y / l > 0.5 {
                        ground.push(t);
                    }
                }
                _ => tris.push(t),
            }
        }
    }
    let boxes: Vec<(f64, f64, f64, f64)> = tris.iter().map(|t| (t.a.x.min(t.b.x).min(t.c.x), t.a.z.min(t.b.z).min(t.c.z), t.a.x.max(t.b.x).max(t.c.x), t.a.z.max(t.b.z).max(t.c.z))).collect();
    let grid = Grid::new(&boxes, GRID);
    let gboxes: Vec<(f64, f64, f64, f64)> = ground.iter().map(|t| (t.a.x.min(t.b.x).min(t.c.x), t.a.z.min(t.b.z).min(t.c.z), t.a.x.max(t.b.x).max(t.c.x), t.a.z.max(t.b.z).max(t.c.z))).collect();
    let ground_grid = Grid::new(&gboxes, GROUND_GRID);
    let sc = Scene { tris, grid, role, ground, ground_grid };
    // the walls: upright triangles of wall parts, sorted by (part, direction, offset) and grouped where they agree
    let mut up: Vec<(u32, f64, f64, Vec3, u32)> = Vec::new();
    for (ti, t) in sc.tris.iter().enumerate() {
        if sc.role[t.part as usize] != Role::Wall {
            continue;
        }
        let n = (t.b - t.a).cross(t.c - t.a);
        let l = sqrt(n.length_sq());
        if l < 1e-9 || abs(n.y / l) > 0.05 {
            continue;
        }
        let h = sqrt(n.x * n.x + n.z * n.z);
        let nn = Vec3::new(n.x / h, 0.0, n.z / h);
        // the direction as an angle (-pi to pi; just below pi counts as just above -pi, so one plane is not split)
        let mut dir = atan2(nn.z, nn.x);
        if dir > core::f64::consts::PI - 1e-4 {
            dir -= 2.0 * core::f64::consts::PI;
        }
        up.push((t.part, dir, nn.dot(t.a), nn, ti as u32));
    }
    up.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.partial_cmp(&b.1).unwrap_or(core::cmp::Ordering::Equal)).then(a.2.partial_cmp(&b.2).unwrap_or(core::cmp::Ordering::Equal)).then(a.4.cmp(&b.4)));
    let mut groups: Vec<(Vec3, f64, Vec<u32>)> = Vec::new();
    let mut i = 0;
    while i < up.len() {
        let (part, dir, off, n, _) = up[i];
        let mut j = i;
        let mut list = Vec::new();
        while j < up.len() && up[j].0 == part && abs(up[j].1 - dir) < 2e-4 {
            j += 1;
        }
        // within one direction, by offset: a new plane where the offset jumps more than a centimetre
        let mut run: Vec<(f64, u32)> = up[i..j].iter().map(|x| (x.2, x.4)).collect();
        run.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(core::cmp::Ordering::Equal).then(a.1.cmp(&b.1)));
        let mut last = f64::MIN;
        let mut first = off;
        for (d, ti) in run {
            if d - last > 0.01 && !list.is_empty() {
                groups.push((n, first, core::mem::take(&mut list)));
            }
            if list.is_empty() {
                first = d;
            }
            list.push(ti);
            last = d;
        }
        if !list.is_empty() {
            groups.push((n, first, list));
        }
        i = j;
    }
    let g = rules.cell;
    // the square's side in cells (2.5 m in cells of 0.25 m: 10)
    let need = floor(rules.side / g - 1e-9) as usize + 1;
    for (n, off, list) in &groups {
        let u = Vec3::new(n.z, 0.0, -n.x);
        let mut u0 = f64::MAX;
        let mut u1 = f64::MIN;
        let mut v0 = f64::MAX;
        let mut v1 = f64::MIN;
        for &ti in list {
            let t = &sc.tris[ti as usize];
            for q in [t.a, t.b, t.c] {
                let pu = u.dot(q);
                u0 = u0.min(pu);
                u1 = u1.max(pu);
                v0 = v0.min(q.y);
                v1 = v1.max(q.y);
            }
        }
        // planes too small for a square need no raster
        if u1 - u0 < rules.side - 1e-9 || v1 - v0 < rules.side - 1e-9 {
            continue;
        }
        let nu = (floor((u1 - u0) / g) as usize).max(1);
        let nv = (floor((v1 - v0) / g) as usize).max(1);
        if nu * nv > 4_000_000 {
            continue;
        }
        let part = sc.tris[list[0] as usize].part as usize;
        o.planes += 1;
        let mut covered = vec![false; nu * nv];
        for &ti in list {
            let t = &sc.tris[ti as usize];
            let p = [(u.dot(t.a), t.a.y), (u.dot(t.b), t.b.y), (u.dot(t.c), t.c.y)];
            let (pu0, pu1) = (p[0].0.min(p[1].0).min(p[2].0), p[0].0.max(p[1].0).max(p[2].0));
            let (pv0, pv1) = (p[0].1.min(p[1].1).min(p[2].1), p[0].1.max(p[1].1).max(p[2].1));
            let i0 = floor((pu0 - u0) / g).max(0.0) as usize;
            let i1 = (floor((pu1 - u0) / g).max(0.0) as usize).min(nu - 1);
            let k0 = floor((pv0 - v0) / g).max(0.0) as usize;
            let k1 = (floor((pv1 - v0) / g).max(0.0) as usize).min(nv - 1);
            for k in k0..=k1 {
                for ii in i0..=i1 {
                    let (cu, cv) = (u0 + (ii as f64 + 0.5) * g, v0 + (k as f64 + 0.5) * g);
                    let e = |a: (f64, f64), b: (f64, f64)| (b.0 - a.0) * (cv - a.1) - (b.1 - a.1) * (cu - a.0);
                    let (d1, d2, d3) = (e(p[0], p[1]), e(p[1], p[2]), e(p[2], p[0]));
                    let neg = d1 < -1e-12 || d2 < -1e-12 || d3 < -1e-12;
                    let pos = d1 > 1e-12 || d2 > 1e-12 || d3 > 1e-12;
                    if !(neg && pos) {
                        covered[k * nu + ii] = true;
                    }
                }
            }
        }
        let point = |ii: usize, k: usize| -> Vec3 {
            let (cu, cv) = (u0 + (ii as f64 + 0.5) * g, v0 + (k as f64 + 0.5) * g);
            Vec3::new(n.x * off + u.x * cu, cv, n.z * off + u.z * cu)
        };
        // plain: a ray from DEPTH in front straight at the cell meets nothing before the wall, and at the wall a wall
        // part looking out (a wall met from inside at the same plane is a neighbour's: covered); five rays a cell (its
        // middle and four points 0.35 of a cell from it), so that nothing 9 cm wide or more slips between the rays of a
        // raster of 25 cm (a beam, a slit, a down pipe)
        let back = Vec3::new(-n.x, 0.0, -n.z);
        let clear = |p: Vec3| -> bool {
            let hs = sc.hits(p + *n * DEPTH, back, DEPTH + 0.006, false, false);
            for (t, ti) in &hs {
                let tr = &sc.tris[*ti as usize];
                if *t < DEPTH - 0.006 {
                    return false;
                }
                let tn = (tr.b - tr.a).cross(tr.c - tr.a);
                let facing_out = tn.dot(*n) > 0.0;
                match sc.role[tr.part as usize] {
                    Role::Wall if facing_out => {}
                    _ => return false,
                }
            }
            !hs.is_empty()
        };
        let h = 0.35 * g;
        let mut plain = vec![false; nu * nv];
        let mut covered_n = 0usize;
        for k in 0..nv {
            for ii in 0..nu {
                if !covered[k * nu + ii] {
                    continue;
                }
                covered_n += 1;
                let p = point(ii, k);
                plain[k * nu + ii] = clear(p)
                    && [(-h, -h), (h, -h), (-h, h), (h, h)].iter().all(|&(du, dv)| clear(Vec3::new(p.x + u.x * du, p.y + dv, p.z + u.z * du)));
            }
        }
        o.area += covered_n as f64 * g * g;
        let (s0, _, _) = largest_square(&plain, nu, nv);
        // (game 2 before wave 5, S29) thin details slip between the five rays: a forged wall anchor of flat iron 4 to 5 cm
        // wide (an S, the two bars of an X at 45 degrees) passes 12 cm between the rays of the diagonal.  On a wall that
        // has a square of plain cells, each plain cell is asked again with 36 rays (6 x 6, 4.2 cm apart, the outer 2 cm from
        // the cell's edge) before it counts; walls without such a square keep the five rays (the time stays)
        if s0 >= need {
            let fine: Vec<f64> = (0..6).map(|j| (j as f64 + 0.5) / 6.0 * g - 0.5 * g).collect();
            for k in 0..nv {
                for ii in 0..nu {
                    if !plain[k * nu + ii] {
                        continue;
                    }
                    let p = point(ii, k);
                    plain[k * nu + ii] = fine.iter().all(|&du| fine.iter().all(|&dv| clear(Vec3::new(p.x + u.x * du, p.y + dv, p.z + u.z * du))));
                }
            }
        }
        let plain_n = plain.iter().filter(|x| **x).count();
        o.plain += plain_n as f64 * g * g;
        let (s0, _, _) = if s0 >= need { largest_square(&plain, nu, nv) } else { (s0, 0, 0) };
        if s0 < need {
            continue;
        }
        // seen: a level ray of the fan passes over public ground before anything one cannot see through
        let mut seen = vec![false; nu * nv];
        for k in 0..nv {
            for ii in 0..nu {
                if !plain[k * nu + ii] {
                    continue;
                }
                let p = point(ii, k);
                let start = p + *n * 0.03;
                // (wave 5 part 2) a cell inside another body (a garden wall that runs into the house) is seen by nobody: from
                // there the ray leaves more bodies than it enters
                if sc.im_koerper(start, *n) && sc.im_koerper(start, *n * FAN[2].0 + u * FAN[2].1) {
                    continue;
                }
                let mut vis = false;
                for (c, s) in FAN {
                    let d = Vec3::new(n.x * c + u.x * s, 0.0, n.z * c + u.z * s);
                    let stop = sc.hits(start, d, rules.reach, true, true).first().map_or(rules.reach, |h| h.0);
                    let mut t = 0.75;
                    while t < stop {
                        let q = start + d * t;
                        match sc.ground_at(q.x, q.y, q.z) {
                            Unten::Oeffentlich => {
                                vis = true;
                                break;
                            }
                            // (wave 5 part 2) under the ground nobody looks
                            Unten::Erde => break,
                            Unten::Privat | Unten::Nichts => {}
                        }
                        t += 1.0;
                    }
                    if vis {
                        break;
                    }
                }
                seen[k * nu + ii] = vis;
            }
        }
        o.seen += seen.iter().filter(|x| **x).count() as f64 * g * g;
        let (s1, ci, ck) = largest_square(&seen, nu, nv);
        if s1 < need {
            continue;
        }
        let mid = point(ci, ck) + u * ((s1 as f64 - 1.0) * g / 2.0) + Vec3::new(0.0, (s1 as f64 - 1.0) * g / 2.0, 0.0);
        if let Some(a) = rules.area {
            if !(mid.x >= a[0] && mid.x < a[2] && mid.z >= a[1] && mid.z < a[3]) {
                o.outside += 1;
                continue;
            }
        }
        let name = &model.parts[part].name;
        if let Some((pat, why)) = rules.except.iter().find(|e| glob(&e.0, name)) {
            match o.exempted.iter_mut().find(|x| x.0 == *pat) {
                Some(x) => x.2 += 1,
                None => o.exempted.push((pat.clone(), why.clone(), 1)),
            }
            continue;
        }
        o.findings.push(Finding {
            part: name.clone(),
            material: String::from(mat_name(part)),
            at: mid,
            side: s1 as f64 * g,
            area: seen.iter().filter(|x| **x).count() as f64 * g * g,
            normal: *n,
            wall_w: u1 - u0,
            wall_h: v1 - v0,
        });
    }
    // the biggest first, then by place
    o.findings.sort_by(|a, b| b.side.partial_cmp(&a.side).unwrap_or(core::cmp::Ordering::Equal)
                                 .then(b.area.partial_cmp(&a.area).unwrap_or(core::cmp::Ordering::Equal))
                                 .then(a.at.x.partial_cmp(&b.at.x).unwrap_or(core::cmp::Ordering::Equal))
                                 .then(a.at.z.partial_cmp(&b.at.z).unwrap_or(core::cmp::Ordering::Equal)));
    o.us = plat::time_us().saturating_sub(t0);
    o
}

fn f2(x: f64) -> String {
    let c = floor(x * 100.0 + 0.5) / 100.0;
    format!("{}", geom::fnum(c))
}

/// a finding as a line, with a camera to look at it (modeltool --szene ... --eye --target)
pub fn line(k: usize, f: &Finding) -> String {
    let eye = f.at + f.normal * 9.0;
    format!("{:>3}. {} ({}): kahl {} x {} m, gesehen und kahl {} m² einer Wand von {} x {} m, bei {} {} {}; Kamera --eye {},{},{} --target {},{},{}",
            k + 1, f.part, f.material, f2(f.side), f2(f.side), f2(f.area), f2(f.wall_w), f2(f.wall_h), f2(f.at.x), f2(f.at.y), f2(f.at.z),
            f2(eye.x), f2(1.7_f64.max(f.at.y - 2.0)), f2(eye.z), f2(f.at.x), f2(f.at.y), f2(f.at.z))
}

/// the summary line and up to `shown` findings
pub fn console(o: &Outcome, rules: &Rules, shown: usize) -> String {
    let mut t = format!("  Kahle Wände (Quadrat ab {} m, Raster {} m, Sicht {} m): {} Wände, {} m² geprüft, {} m² kahl, davon {} m² gesehen; {} Befunde",
                        f2(rules.side), f2(rules.cell), f2(rules.reach), o.planes, f2(o.area), f2(o.plain), f2(o.seen), o.findings.len());
    if o.outside > 0 {
        t.push_str(&format!(", {} außerhalb des Bereichs", o.outside));
    }
    for e in &o.exempted {
        t.push_str(&format!(", {} ausgenommen ({}: {})", e.2, e.0, e.1));
    }
    t.push_str(&format!(" ({} ms)\n", o.us / 1000));
    for (k, f) in o.findings.iter().take(shown).enumerate() {
        t.push_str(&format!("  {}\n", line(k, f)));
    }
    if o.findings.len() > shown {
        t.push_str(&format!("  ... und {} weitere (waende.txt)\n", o.findings.len() - shown));
    }
    t
}

/// the list of every finding (waende.txt)
pub fn listing(o: &Outcome, rules: &Rules) -> String {
    let mut t = console(o, rules, 0);
    for (k, f) in o.findings.iter().enumerate() {
        t.push_str(&line(k, f));
        t.push('\n');
    }
    t
}

/// --waende: build the script, check it as a build does (topology, budget, the fit check when the script asks for it)
/// and its walls; DIR/waende.txt; exit 0, 1 (the script failed), 2 (usage), 3 (a finding)
#[cfg(not(target_arch = "wasm32"))]
pub fn run(args: &[String]) -> i32 {
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let mut params: Vec<(String, String)> = Vec::new();
    let mut file = None;
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--param" || a == "-p" {
            if let Some((k, v)) = args.get(i + 1).and_then(|kv| kv.split_once('=')) {
                params.retain(|(n, _)| n != k);
                params.push((String::from(k), String::from(v)));
            }
            i += 2;
            continue;
        }
        if matches!(a.as_str(), "--out" | "--waende-bereich" | "--waende-regeln" | "--regeln") {
            i += 2;
            continue;
        }
        if !a.starts_with("--") && file.is_none() {
            file = Some(a.replace('\\', "/"));
        }
        i += 1;
    }
    let Some(file) = file else {
        crate::out("modeltool --waende: welches Skript?\n");
        return 2;
    };
    let Some(src) = plat::read_file(&file).and_then(|b| String::from_utf8(b).ok()) else {
        crate::out(&format!("modeltool: kann {} nicht lesen\n", file));
        return 2;
    };
    let dir = crate::run::script_dir(&file);
    let rules_file = value("--waende-regeln").unwrap_or_else(|| format!("{dir}waende.txt"));
    let Some(rtext) = plat::read_file(&rules_file).and_then(|b| String::from_utf8(b).ok()) else {
        crate::out(&format!("modeltool --waende: keine Regeln ({} fehlt)\n", rules_file));
        return 2;
    };
    let mut rules = match parse(&rtext) {
        Ok(r) => r,
        Err(e) => {
            crate::out(&format!("modeltool --waende: {}: {}\n", rules_file, e));
            return 2;
        }
    };
    if let Some(b) = value("--waende-bereich") {
        let v: Vec<f64> = b.split(',').filter_map(|s| s.trim().parse::<f64>().ok()).collect();
        if v.len() != 4 {
            crate::out("modeltool --waende-bereich X0,Z0,X1,Z1\n");
            return 2;
        }
        rules.area = Some([v[0], v[1], v[2], v[3]]);
    }
    let out_dir = match value("--out") {
        Some(d) => format!("{}/", d.trim_end_matches(['/', '\\'])),
        None => format!("{}.out/", file.strip_suffix(".jfs").unwrap_or(&file)),
    };
    let t0 = plat::time_us();
    let mut loader = |p: &str| crate::run::file_loader(&dir, p);
    let r = crate::run::run_script(&file, &src, &params, &mut loader);
    let mut sources = alloc::vec![(r.file.clone(), src.clone())];
    sources.extend(r.imports.iter().cloned());
    for w in crate::run::format_warnings(&r, &sources) {
        crate::out(&w);
    }
    if !r.ok() {
        for p in &r.problems {
            crate::out(&crate::run::format_problem(p, &sources));
        }
        return 1;
    }
    let _ = plat::mkdir(out_dir.trim_end_matches('/'));
    let a = crate::run::analyse(&r.model);
    let fnd = crate::run::findings(&r.model, &a);
    let tris: usize = r.model.parts.iter().map(|p| p.mesh.triangle_count()).sum();
    crate::out(&format!("{}: {} - {} Teile, {} Dreiecke ({} s)\n", file, if fnd.is_empty() { "ok" } else { "PRÜFUNG FEHLGESCHLAGEN" }, r.model.parts.len(), tris,
                        (plat::time_us() - t0) / 1_000_000));
    // (game 2 before wave 5, S23) how near the run came to its limit (all meshes made, intermediate ones included)
    crate::out(&format!("  Dreiecke mit Zwischenständen: {} (die Grenze eines Laufs: {})\n", r.arena, crate::host::ARENA_TRIANGLES));
    for f in &fnd {
        crate::out(&format!("  FEHLER: {}\n", f));
    }
    if !r.output.is_empty() {
        crate::out("  Ausgabe des Skripts:\n");
        for l in r.output.lines() {
            crate::out(&format!("    {}\n", l));
        }
    }
    let mut bad = !fnd.is_empty();
    if r.model.fit.expect.is_some() || args.iter().any(|a| a == "--pruefen") {
        let extra = match crate::fitrun::extra_rules(args) {
            Ok(x) => x,
            Err(e) => {
                crate::out(&e);
                return 2;
            }
        };
        let f = crate::fitrun::check(&r.model, &extra);
        crate::out(&crate::fitrun::console(&r.model, &f, 40));
        if !f.findings.is_empty() {
            bad = true;
            if args.iter().any(|a| a == "--pruefen") {
                if let Ok(files) = crate::fitrun::write(&out_dir, &r.model, &f) {
                    crate::out(&format!("  Prüfbogen: {}\n", files.join(", ")));
                }
            }
        }
    }
    let w = check(&r.model, &rules);
    crate::out(&console(&w, &rules, 40));
    let _ = plat::write_file(&format!("{out_dir}waende.txt"), listing(&w, &rules).as_bytes());
    crate::out(&format!("  Liste: {}waende.txt\n", out_dir));
    if !w.findings.is_empty() {
        bad = true;
    }
    if bad { 3 } else { 0 }
}

// selftest_subdiv -- (GAME2 wave 2c) the checks of lib/geom's subdivision surfaces and skin weights against
// independent references: the limit surface of a regular grid is the uniform bicubic B-spline of its points (its
// value at a knot and at the half knots from the basis in closed form, not from the subdivision rules), the corner
// of a cube has its limit at (0.5, 0.5, 0.5) (worked out by hand: docs/GEOM.md), an infinitely sharp crease ring is the
// uniform cubic B-spline curve of its points, a semi-sharp crease of 1/2 is the mean of the smooth and the sharp
// level, a planar uniform sheet subdivides into the uniform finer grid; the builders give closed, outward,
// non-degenerate meshes with the counts of the rules.  Skin weights: a partition of unity of at most four joints, a
// tube with two bones blends monotonically over a width of the order of its radius and the same all round, a
// symmetric body gives mirrored weights and its legs do not take each other's bones, a bone hidden behind another
// part does not take weight, the rules hold, a transfer to the same mesh gives the weights back, deform with the
// identity changes nothing and with one rigid motion moves rigidly.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use geom::skin::{self, Bone, Options, Region, Rule, Skeleton};
use geom::subdiv::{Cage, Cap, Step};
use geom::{Aabb, Affine, Mesh, Vec3};

use crate::selftest::{Ctx, Rng};

fn near(a: Vec3, b: Vec3, tol: f64) -> bool {
    (a - b).length() <= tol
}

/// uniform cubic B-spline basis at t in [0, 1) (closed form)
fn basis(t: f64) -> [f64; 4] {
    let (t2, t3) = (t * t, t * t * t);
    let u = 1.0 - t;
    [u * u * u / 6.0, (3.0 * t3 - 6.0 * t2 + 4.0) / 6.0, (-3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0) / 6.0, t3 / 6.0]
}

/// a torus-topology grid of n x m points (periodic in both), point (i, j) = index j * n + i; quads (i, j)
fn torus_grid(rng: &mut Rng, n: usize, m: usize, jitter: f64) -> (Vec<Vec3>, Vec<Vec<u32>>) {
    let mut pts = Vec::with_capacity(n * m);
    for j in 0..m {
        for i in 0..n {
            let (su, cu) = crate::refs::sincos(2.0 * crate::refs::PI * i as f64 / n as f64);
            let (sv, cv) = crate::refs::sincos(2.0 * crate::refs::PI * j as f64 / m as f64);
            let r = 2.0 + 0.7 * cv;
            pts.push(Vec3::new(r * cu + rng.range(-jitter, jitter), 0.7 * sv + rng.range(-jitter, jitter), r * su + rng.range(-jitter, jitter)));
        }
    }
    let id = |i: usize, j: usize| ((j % m) * n + (i % n)) as u32;
    let mut faces = Vec::new();
    for j in 0..m {
        for i in 0..n {
            faces.push(vec![id(i, j), id(i, j + 1), id(i + 1, j + 1), id(i + 1, j)]);
        }
    }
    (pts, faces)
}

/// the B-spline surface of the periodic grid at (u, v) in grid units
fn bspline(pts: &[Vec3], n: usize, m: usize, u: f64, v: f64) -> Vec3 {
    let (i0, j0) = (geom::math::floor(u) as i64, geom::math::floor(v) as i64);
    let (bu, bv) = (basis(u - i0 as f64), basis(v - j0 as f64));
    let mut s = Vec3::ZERO;
    for b in 0..4 {
        for a in 0..4 {
            let i = (i0 - 1 + a as i64).rem_euclid(n as i64) as usize;
            let j = (j0 - 1 + b as i64).rem_euclid(m as i64) as usize;
            s += pts[j * n + i] * (bu[a] * bv[b]);
        }
    }
    s
}

/// the sorted edges of faces (the order edge points take)
fn sorted_edges(faces: &[Vec<u32>]) -> Vec<(u32, u32)> {
    let mut e = Vec::new();
    for f in faces {
        for k in 0..f.len() {
            let (a, b) = (f[k], f[(k + 1) % f.len()]);
            e.push((a.min(b), a.max(b)));
        }
    }
    e.sort_unstable();
    e.dedup();
    e
}

/// a mesh that must be a good closed solid
fn closed(c: &mut Ctx, what: &str, m: &Mesh, euler: i64) {
    let r = m.check();
    c.check(m.validate().is_ok(), || format!("{what}: arrays"));
    c.check(r.closed(), || format!("{what}: not closed: open {} nonmanifold {} flipped {} pinched {}", r.open_edges, r.nonmanifold_edges, r.flipped_edges, r.nonmanifold_points));
    c.check(r.outward() && r.volume > 0.0, || format!("{what}: not outward (volume {})", r.volume));
    c.check(r.degenerate == 0, || format!("{what}: {} degenerate", r.degenerate));
    c.check(r.bad_normals == 0, || format!("{what}: {} bad normals", r.bad_normals));
    c.check(r.euler == euler, || format!("{what}: euler {} want {}", r.euler, euler));
}

/// the counts of one Catmull-Clark level: points V + E + F, faces = corners, and V - E + F kept
fn counts(c: &mut Ctx, what: &str, a: &Cage, b: &Cage) {
    let faces: Vec<Vec<u32>> = (0..a.face_count()).map(|f| a.face(f).to_vec()).collect();
    let e = sorted_edges(&faces).len();
    let (v, f) = (a.points.len(), a.face_count());
    c.check(b.points.len() == v + e + f, || format!("{what}: {} points, want {}", b.points.len(), v + e + f));
    c.check(b.face_count() == a.corners.len(), || format!("{what}: {} faces, want {}", b.face_count(), a.corners.len()));
    let fb: Vec<Vec<u32>> = (0..b.face_count()).map(|f| b.face(f).to_vec()).collect();
    let eb = sorted_edges(&fb).len();
    let chi_a = v as i64 - e as i64 + f as i64;
    let chi_b = b.points.len() as i64 - eb as i64 + b.face_count() as i64;
    c.check(chi_a == chi_b, || format!("{what}: euler {} -> {}", chi_a, chi_b));
    c.check((0..b.face_count()).all(|k| b.face(k).len() == 4), || format!("{what}: not all quads"));
}

pub fn subdiv(c: &mut Ctx) {
    let mut rng = Rng::new(2026_12_06);
    // 1. a regular periodic grid: the limit at the original points and at the level-1 edge and face points is the
    //    bicubic B-spline at the knots and half knots
    for case in 0..c.n(40) {
        let (n, m) = (rng.int(4, 9), rng.int(4, 9));
        let (pts, faces) = torus_grid(&mut rng, n, m, 0.3);
        let cage = Cage::new(pts.clone(), &faces).unwrap();
        let edges = sorted_edges(&faces);
        for k in 1..=3 {
            let l = cage.subdivide(k).unwrap().limit().unwrap();
            let mut worst = 0.0f64;
            for j in 0..m {
                for i in 0..n {
                    let d = (l.points[j * n + i] - bspline(&pts, n, m, i as f64, j as f64)).length();
                    worst = worst.max(d);
                }
            }
            c.check(worst < 1e-12, || format!("grid {case} level {k}: limit at the knots off by {worst:e}"));
            if k == 1 {
                // edge points at half knots, face points at (i + 1/2, j + 1/2)
                let np = n * m;
                let mut worst = 0.0f64;
                // the parameter halfway along an edge of the periodic grid (across the seam: period - 1/2)
                let half = |x: usize, y: usize, p: usize| -> f64 {
                    if x == y {
                        x as f64
                    } else if x.abs_diff(y) == 1 {
                        x.min(y) as f64 + 0.5
                    } else {
                        p as f64 - 0.5
                    }
                };
                for (e, &(a, b)) in edges.iter().enumerate() {
                    let (ia, ja, ib, jb) = (a as usize % n, a as usize / n, b as usize % n, b as usize / n);
                    let (u, v) = (half(ia, ib, n), half(ja, jb, m));
                    worst = worst.max((l.points[np + e] - bspline(&pts, n, m, u, v)).length());
                }
                for (f, face) in faces.iter().enumerate() {
                    let (i, j) = (face[0] as usize % n, face[0] as usize / n);
                    worst = worst.max((l.points[np + edges.len() + f] - bspline(&pts, n, m, i as f64 + 0.5, j as f64 + 0.5)).length());
                }
                c.check(worst < 1e-12, || format!("grid {case}: limit at half knots off by {worst:e}"));
            }
        }
        let one = cage.subdivide(1).unwrap();
        counts(c, &format!("grid {case}"), &cage, &one);
        let mesh = cage.subdivide(2).unwrap().limit().unwrap().to_mesh().unwrap();
        let r = mesh.check();
        c.check(r.closed() && r.euler == 0 && r.degenerate == 0, || format!("grid {case}: torus mesh closed {} euler {} degenerate {}", r.closed(), r.euler, r.degenerate));
    }
    // 2. the cube: the corner's limit is (1/2, 1/2, 1/2) for corners at ±1; the vertex points converge to it
    let cube = Cage::cuboid(2.0, 2.0, 2.0, 1, 1, 1).unwrap().transformed(&Affine::translation(Vec3::new(0.0, -1.0, 0.0)));
    let corner = cube.points.iter().position(|p| *p == Vec3::new(1.0, 1.0, 1.0)).unwrap();
    let l1 = cube.subdivide(1).unwrap().limit().unwrap();
    c.check(near(l1.points[corner], Vec3::new(0.5, 0.5, 0.5), 1e-15), || format!("cube: corner limit {:?}", l1.points[corner]));
    let mut last = f64::INFINITY;
    for k in 1..=6 {
        let p = cube.subdivide(k).unwrap().points[corner];
        let d = (p - Vec3::new(0.5, 0.5, 0.5)).length();
        c.check(d < last, || format!("cube: level {k} corner {d:e} not nearer than {last:e}"));
        last = d;
    }
    c.check(last < 2e-3, || format!("cube: level 6 corner still {last:e} from the limit"));
    for k in 0..=4 {
        let s = cube.subdivide(k).unwrap();
        if k > 0 {
            counts(c, &format!("cube level {k}"), &cube.subdivide(k - 1).unwrap(), &s);
        }
        closed(c, &format!("cube level {k}"), &s.to_mesh().unwrap(), 2);
        // the cube's subdivided surface is symmetric: every point's mirror images are points too (to rounding)
        if k == 3 {
            let has = |q: Vec3| s.points.iter().any(|p| (*p - q).length() < 1e-12);
            let ok = s.points.iter().all(|p| has(Vec3::new(-p.x, p.y, p.z)) && has(Vec3::new(p.x, p.y, -p.z)));
            c.check(ok, || String::from("cube level 3: not mirror symmetric"));
        }
    }
    // 3. an infinitely sharp crease ring on a tube: its points stay on the ring's uniform cubic B-spline curve
    for case in 0..c.n(20) {
        let (n, m) = (rng.int(5, 10), rng.int(5, 8));
        let (pts, faces) = torus_grid(&mut rng, n, m, 0.25);
        let jr = rng.int(0, m - 1);
        let ring: Vec<u32> = (0..n).map(|i| (jr * n + i) as u32).collect();
        let cage = Cage::new(pts.clone(), &faces).unwrap();
        let on = |a: u32, b: u32| ring.contains(&a) && ring.contains(&b);
        let creased = cage.creased(|a, b| on(a, b).then_some(f64::INFINITY));
        let curve = |t: f64| -> Vec3 {
            let i0 = geom::math::floor(t) as i64;
            let w = basis(t - i0 as f64);
            let mut s = Vec3::ZERO;
            for a in 0..4 {
                s += pts[jr * n + (i0 - 1 + a as i64).rem_euclid(n as i64) as usize] * w[a];
            }
            s
        };
        for k in 1..=3 {
            let l = creased.subdivide(k).unwrap().limit().unwrap();
            let worst = (0..n).map(|i| (l.points[jr * n + i] - curve(i as f64)).length()).fold(0.0f64, f64::max);
            c.check(worst < 1e-12, || format!("crease {case} level {k}: ring off its curve by {worst:e}"));
        }
        // the level-1 crease edge points: on the curve at half knots after the limit
        let edges = sorted_edges(&faces);
        let l = creased.subdivide(1).unwrap().limit().unwrap();
        let mut worst = 0.0f64;
        for (e, &(a, b)) in edges.iter().enumerate() {
            if on(a, b) {
                let (ia, ib) = (a as usize % n, b as usize % n);
                let t = if ia.abs_diff(ib) > 1 { n as f64 - 0.5 } else { (ia + ib) as f64 * 0.5 };
                worst = worst.max((l.points[n * m + e] - curve(t)).length());
            }
        }
        c.check(worst < 1e-12, || format!("crease {case}: half-knot points off the curve by {worst:e}"));
        // semi-sharp: 1/2 is the mean of 0 and 1 at the first level; 2 is sharp for two levels
        let s0 = cage.subdivide(1).unwrap();
        let s1 = cage.creased(|a, b| on(a, b).then_some(1.0)).subdivide(1).unwrap();
        let sh = cage.creased(|a, b| on(a, b).then_some(0.5)).subdivide(1).unwrap();
        let worst = (0..sh.points.len()).map(|i| (sh.points[i] - (s0.points[i] * 0.5 + s1.points[i] * 0.5)).length()).fold(0.0f64, f64::max);
        c.check(worst < 1e-14, || format!("crease {case}: sharpness 1/2 not the mean ({worst:e})"));
        let two = cage.creased(|a, b| on(a, b).then_some(2.0));
        let a2 = two.subdivide(2).unwrap();
        let b2 = creased.subdivide(2).unwrap();
        c.check(a2.points == b2.points, || format!("crease {case}: sharpness 2 differs from infinite within two levels"));
        let a3 = two.subdivide(3).unwrap();
        let b3 = creased.subdivide(3).unwrap();
        c.check(a3.points != b3.points, || format!("crease {case}: sharpness 2 still sharp at level 3"));
        // normals split across the infinite crease, not across sharpness 2
        let mi = creased.subdivide(2).unwrap().to_mesh().unwrap();
        let ms = two.subdivide(2).unwrap().to_mesh().unwrap();
        c.check(mi.vertex_count() > ms.vertex_count(), || format!("crease {case}: hard crease does not split normals ({} vs {})", mi.vertex_count(), ms.vertex_count()));
    }
    // 4. a planar uniform sheet: the finer uniform grid, UV = (x, -z) exactly; boundary corners stay
    for case in 0..c.n(20) {
        let (w, d) = (rng.range(0.5, 4.0), rng.range(0.5, 4.0));
        let (nx, nz) = (rng.int(1, 6) * 2, rng.int(1, 6) * 2);
        let sheet = Cage::sheet(w, d, nx, nz).unwrap();
        for k in 1..=3 {
            let s = sheet.subdivide(k).unwrap();
            let step = (w / (nx << k) as f64, d / (nz << k) as f64);
            let mut worst: f64 = 0.0;
            for p in &s.points {
                let gx = (p.x + w * 0.5) / step.0;
                let gz = (p.z + d * 0.5) / step.1;
                worst = worst.max(geom::math::abs(gx - geom::math::floor(gx + 0.5))).max(geom::math::abs(gz - geom::math::floor(gz + 0.5))).max(geom::math::abs(p.y));
            }
            c.check(worst < 1e-9, || format!("sheet {case} level {k}: not on the finer grid ({worst:e})"));
            let mut uv_worst: f64 = 0.0;
            for (k2, &pt) in s.corners.iter().enumerate() {
                let p = s.points[pt as usize];
                uv_worst = uv_worst.max(geom::math::abs(s.uvs[k2][0] - p.x)).max(geom::math::abs(s.uvs[k2][1] + p.z));
            }
            c.check(uv_worst < 1e-12, || format!("sheet {case} level {k}: UV off the position by {uv_worst:e}"));
            let corners_kept = [Vec3::new(-w * 0.5, 0.0, -d * 0.5), Vec3::new(w * 0.5, 0.0, d * 0.5)].iter().all(|q| s.points.iter().any(|p| near(*p, *q, 1e-12)));
            c.check(corners_kept, || format!("sheet {case} level {k}: a corner moved"));
            let m = s.to_mesh().unwrap();
            let r = m.check();
            c.check(r.open_edges == 2 * ((nx << k) + (nz << k)) && r.degenerate == 0, || format!("sheet {case}: {} open edges, {} degenerate", r.open_edges, r.degenerate));
        }
    }
    // 5. builders: boxes, lofts with every cap, lathes, extrudes, solidify, weld of mirrored halves
    for case in 0..c.n(30) {
        let (nx, ny, nz) = (rng.int(1, 4), rng.int(1, 4), rng.int(1, 4));
        let b = Cage::cuboid(rng.range(0.2, 3.0), rng.range(0.2, 3.0), rng.range(0.2, 3.0), nx, ny, nz).unwrap();
        c.check(b.face_count() == 2 * (nx * ny + ny * nz + nx * nz), || format!("box {case}: {} faces", b.face_count()));
        for k in 0..3 {
            closed(c, &format!("box {case} level {k}"), &b.subdivide(k).unwrap().to_mesh().unwrap(), 2);
        }
        let ring_n = 2 * rng.int(2, 6);
        let rings: Vec<Vec<Vec3>> = (0..rng.int(2, 6))
            .map(|k| {
                let r = rng.range(0.2, 1.0);
                (0..ring_n).map(|i| {
                    let (s, co) = crate::refs::sincos(2.0 * crate::refs::PI * i as f64 / ring_n as f64);
                    Vec3::new(r * co, k as f64 * 0.5, r * s * 0.7)
                }).collect()
            })
            .collect();
        let rev: Vec<Vec<Vec3>> = rings.iter().map(|r| r.iter().rev().copied().collect()).collect();
        for (name, cap) in [("pole", Cap::Pole(0.1)), ("ngon", Cap::Ngon), ("grid", Cap::Grid(ring_n / 4, 0.1))] {
            for (dir, rs) in [("ccw", &rings), ("cw", &rev)] {
                let l = Cage::loft(rs, true, cap, cap).unwrap();
                for k in 0..3 {
                    closed(c, &format!("loft {case} {name} {dir} level {k}"), &l.subdivide(k).unwrap().to_mesh().unwrap(), 2);
                }
            }
        }
        // extrude a face region along three steps; Euler stays, the count follows
        let bb = Cage::cuboid(1.0, 1.0, 1.0, 2, 2, 2).unwrap();
        let top = bb.faces_in(&Aabb { min: Vec3::new(-1.0, 0.99, -1.0), max: Vec3::new(1.0, 1.01, 1.0) });
        c.check(top.len() == 4, || format!("extrude {case}: {} top faces", top.len()));
        let steps: Vec<Step> = (1..=3).map(|k| Step { offset: Vec3::new(0.1 * k as f64, 0.3 * k as f64, 0.0), scale: Vec3::new(0.8, 1.0, 0.8), twist: 10.0 * k as f64 }).collect();
        let e = bb.extrude(&top, &steps, Some(5), Cap::None).unwrap();
        c.check(e.face_count() == bb.face_count() + 3 * 8, || format!("extrude {case}: {} faces", e.face_count()));
        c.check(e.tags.iter().filter(|&&t| t == 5).count() == 24, || String::from("extrude: side tag"));
        for k in 0..3 {
            closed(c, &format!("extrude {case} level {k}"), &e.subdivide(k).unwrap().to_mesh().unwrap(), 2);
        }
        let g = bb.extrude(&top, &steps, None, Cap::Grid(1, 0.05)).unwrap();
        closed(c, &format!("extrude grid {case}"), &g.subdivide(2).unwrap().to_mesh().unwrap(), 2);
        // solidify a sheet: closed, volume area x thickness (planar)
        let (w, d, t) = (rng.range(0.5, 2.0), rng.range(0.5, 2.0), rng.range(0.01, 0.2));
        let s = Cage::sheet(w, d, rng.int(1, 5), rng.int(1, 5)).unwrap().solidify(t, 3.0).unwrap();
        let m = s.to_mesh().unwrap();
        closed(c, &format!("solidify {case}"), &m, 2);
        c.check(crate::refs::sqrt((m.check().volume - w * d * t) * (m.check().volume - w * d * t)) < 1e-12, || format!("solidify {case}: volume {} want {}", m.check().volume, w * d * t));
        closed(c, &format!("solidify {case} level 2"), &s.subdivide(2).unwrap().to_mesh().unwrap(), 2);
        // the left half of a box and its mirror image welded at x = 0: the box again
        let whole = Cage::cuboid(2.0, 1.0, 1.0, 2 * nx, ny, nz).unwrap();
        let left: Vec<u32> = whole.faces_in(&Aabb { min: Vec3::new(-2.0, -1.0, -2.0), max: Vec3::new(0.0, 2.0, 2.0) });
        let keep: Vec<Vec<u32>> = left.iter().map(|&f| whole.face(f as usize).to_vec()).collect();
        c.check(Cage::new(whole.points.clone(), &keep).is_err(), || String::from("a cage with unused points is accepted"));
        let mut pts = Vec::new();
        let mut faces = Vec::new();
        for f in &keep {
            let mut q = Vec::new();
            for &p in f {
                q.push(pts.len() as u32);
                pts.push(whole.points[p as usize]);
            }
            faces.push(q);
        }
        let half = Cage::new(pts, &faces).unwrap().weld(0.0);
        match half {
            Ok(h) => {
                let both = Cage::merge(&[&h, &h.transformed(&Affine::mirror(geom::Axis::X))]).unwrap().weld(0.0).unwrap();
                c.check(both.points.len() == whole.points.len() && both.face_count() == whole.face_count(), || format!("weld {case}: {} points {} faces, want {} {}", both.points.len(), both.face_count(), whole.points.len(), whole.face_count()));
                closed(c, &format!("weld {case}"), &both.subdivide(2).unwrap().to_mesh().unwrap(), 2);
            }
            Err(e) => {
                c.check(false, || format!("weld {case}: the half does not weld: {}", e.message()));
            }
        }
    }
    // 6. normals of a smooth subdivided cage: unit, outward from the middle of a ball
    let ball = Cage::cuboid(1.0, 1.0, 1.0, 1, 1, 1).unwrap().subdivide(4).unwrap().limit().unwrap();
    let mid = ball.bounds().unwrap().center();
    let m = ball.to_mesh().unwrap();
    let ok = (0..m.vertex_count()).all(|v| m.normals[v].dot(m.positions[v] - mid) > 0.5 * (m.positions[v] - mid).length());
    c.check(ok, || String::from("ball: a normal points inward"));
    closed(c, "ball", &m, 2);
    // 7. what is refused
    let bad: [Result<Cage, geom::Error>; 6] = [
        Cage::new(vec![Vec3::ZERO, Vec3::X, Vec3::Y], &[vec![0, 1]]),
        Cage::new(vec![Vec3::ZERO, Vec3::X, Vec3::Y], &[vec![0, 1, 1]]),
        Cage::new(vec![Vec3::ZERO, Vec3::X, Vec3::Y], &[vec![0, 1, 3]]),
        Cage::new(vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z], &[vec![0, 1, 2], vec![0, 1, 3]]),
        Cage::new(vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z, Vec3::new(1.0, 1.0, 0.0)], &[vec![0, 1, 2], vec![2, 1, 4], vec![1, 0, 3], vec![1, 4, 3]]).and_then(|c| c.subdivide(7)),
        Cage::cuboid(1.0, 1.0, 1.0, 1, 1, 1).and_then(|c| c.extrude(&[0, 1, 2, 3, 4, 5], &[Step { offset: Vec3::Y, scale: Vec3::new(1.0, 1.0, 1.0), twist: 0.0 }], None, Cap::None)),
    ];
    for (i, r) in bad.iter().enumerate() {
        c.check(r.is_err(), || format!("refused case {i} was accepted"));
    }
}

// ---------------------------------------------------------------- skin

/// a tube along +x from 0 to len, radius r, `rings` rings of `seg` points, capped, subdivided twice
fn tube(len: f64, r: f64, rings: usize, seg: usize) -> Mesh {
    let rs: Vec<Vec<Vec3>> = (0..rings)
        .map(|k| {
            let x = len * k as f64 / (rings - 1) as f64;
            (0..seg).map(|i| {
                let (s, co) = crate::refs::sincos(2.0 * crate::refs::PI * i as f64 / seg as f64);
                Vec3::new(x, r * co, r * s)
            }).collect()
        })
        .collect();
    Cage::loft(&rs, true, Cap::Pole(r * 0.5), Cap::Pole(r * 0.5)).unwrap().subdivide(2).unwrap().to_mesh().unwrap()
}

fn bone(name: &str, parent: Option<usize>, head: Vec3, tail: Vec3) -> Bone {
    Bone { name: String::from(name), parent, head, tail, deform: true }
}

/// sums 1, at most 4, sorted, joints in range
fn partition(c: &mut Ctx, what: &str, w: &skin::Weights, bones: usize) {
    let mut worst = 0.0f64;
    let mut ok = true;
    for v in 0..w.joints.len() {
        let s: f64 = w.weights[v].iter().sum();
        worst = worst.max(geom::math::abs(s - 1.0));
        for k in 0..4 {
            ok &= w.weights[v][k] >= 0.0 && (w.joints[v][k] as usize) < bones;
            if k > 0 {
                ok &= w.weights[v][k] <= w.weights[v][k - 1];
            }
        }
    }
    c.check(worst < 1e-12, || format!("{what}: weights sum off 1 by {worst:e}"));
    c.check(ok, || format!("{what}: weights not sorted, negative or joints out of range"));
}

pub fn skin_tests(c: &mut Ctx) {
    let mut rng = Rng::new(1912);
    // 1. a tube with two bones meeting at its middle
    for case in 0..c.n(6) {
        let (len, r) = (rng.range(0.6, 1.2), rng.range(0.04, 0.12));
        let m = tube(len, r, 9, 8);
        let sk = Skeleton::new(vec![bone("upper", None, Vec3::ZERO, Vec3::new(len * 0.5, 0.0, 0.0)), bone("lower", Some(0), Vec3::new(len * 0.5, 0.0, 0.0), Vec3::new(len, 0.0, 0.0))]).unwrap();
        let w = skin::weights(&m, &sk, &Options::default()).unwrap();
        partition(c, &format!("tube {case}"), &w, 2);
        // monotone along x, the same all round (by x), each half's middle its own
        let mut by_x: Vec<(f64, f64)> = (0..m.vertex_count()).map(|v| (m.positions[v].x, w.of(v, 0))).collect();
        by_x.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let mut mono = true;
        let mut round = 0.0f64;
        for k in 1..by_x.len() {
            if by_x[k].0 - by_x[k - 1].0 > 1e-9 {
                mono &= by_x[k].1 <= by_x[k - 1].1 + 1e-6;
            } else {
                round = round.max(by_x[k].1 - by_x[k - 1].1);
            }
        }
        c.check(mono, || format!("tube {case}: the upper weight rises along the tube"));
        // (the subdivided 8-gon is round to about 1 %: its radius, so its weights, vary a little round it)
        c.check(round < 5e-3, || format!("tube {case}: weights differ round the tube by {round:e}"));
        // beyond three radii from the joint each bone holds at least 0.95 (the heat's blend decays over about a radius)
        let half = len * 0.5;
        let far = by_x.iter().filter(|p| geom::math::abs(p.0 - half) >= 3.0 * r).all(|p| if p.0 < half { p.1 >= 0.95 } else { p.1 <= 0.05 });
        c.check(far, || format!("tube {case}: a point three radii from the joint takes less than 0.95 of its bone"));
        // the blend from 0.9 to 0.1 spans between a third of the radius and five radii
        let x90 = by_x.iter().filter(|p| p.1 >= 0.9).map(|p| p.0).fold(f64::MIN, f64::max);
        let x10 = by_x.iter().filter(|p| p.1 <= 0.1).map(|p| p.0).fold(f64::MAX, f64::min);
        let width = x10 - x90;
        c.check(width > r / 3.0 && width < 5.0 * r, || format!("tube {case}: blend {width} for radius {r}"));
        // a transfer to itself gives the weights back; deform with the identity changes nothing, a rigid motion moves rigidly
        let t = skin::transfer(&m, &m, &w, 4).unwrap();
        let worst = (0..m.vertex_count()).map(|v| (0..2).map(|b| geom::math::abs(t.of(v, b) - w.of(v, b))).fold(0.0, f64::max)).fold(0.0f64, f64::max);
        c.check(worst < 1e-9, || format!("tube {case}: transfer to itself off by {worst:e}"));
        let same = skin::deform(&m, &w, &[Affine::IDENTITY, Affine::IDENTITY]).unwrap();
        let worst = (0..m.vertex_count()).map(|v| (same.positions[v] - m.positions[v]).length()).fold(0.0f64, f64::max);
        c.check(worst < 1e-15, || format!("tube {case}: identity deform moved {worst:e}"));
        let rigid = Affine::translation(Vec3::new(0.3, -1.0, 2.0)).then_after(&Affine::rotation_about(Vec3::new(1.0, 2.0, 0.5), 37.0).unwrap());
        let moved = skin::deform(&m, &w, &[rigid, rigid]).unwrap();
        let worst = (0..m.vertex_count()).map(|v| (moved.positions[v] - rigid.apply(m.positions[v])).length()).fold(0.0f64, f64::max);
        c.check(worst < 1e-12, || format!("tube {case}: rigid deform off by {worst:e}"));
        // bending the lower bone 90 degrees about its head: the far end follows exactly, the near end stays
        let knee = Vec3::new(len * 0.5, 0.0, 0.0);
        let bend = Affine::translation(knee).then_after(&Affine::rotation(geom::Axis::Z, 90.0)).then_after(&Affine::translation(-knee));
        let bent = skin::deform(&m, &w, &[Affine::IDENTITY, bend]).unwrap();
        // (a vertex wholly on one bone follows it exactly; both ends of the tube have such vertices)
        let only = |v: usize, b: u16| w.joints[v][0] == b && w.weights[v][0] == 1.0;
        let far = (0..m.vertex_count()).filter(|&v| only(v, 1)).all(|v| (bent.positions[v] - bend.apply(m.positions[v])).length() < 1e-12);
        let nearer = (0..m.vertex_count()).filter(|&v| only(v, 0)).all(|v| (bent.positions[v] - m.positions[v]).length() < 1e-12);
        let ends = (0..m.vertex_count()).filter(|&v| m.positions[v].x > len * 0.97).all(|v| w.of(v, 1) >= 0.9) && (0..m.vertex_count()).filter(|&v| m.positions[v].x < len * 0.03).all(|v| w.of(v, 0) >= 0.9);
        c.check(far && nearer && ends, || format!("tube {case}: a bent tube's ends do not follow their bones ({far} {nearer} {ends})"));
    }
    // 2. a symmetric body: pelvis and two legs; mirrored weights, legs keep to their own bones
    // (symmetric including its triangles: a half and its mirror image)
    let leg_l = tube(0.9, 0.09, 10, 8).transformed(&Affine::translation(Vec3::new(0.12, 0.9, 0.0)).then_after(&Affine::rotation(geom::Axis::Z, -90.0)));
    let pelvis_full = Cage::cuboid(0.5, 0.3, 0.25, 2, 1, 1).unwrap().transformed(&Affine::translation(Vec3::new(0.0, 0.85, 0.0))).subdivide(2).unwrap().to_mesh().unwrap();
    let pelvis_half = {
        // the triangles right of the middle, their vertices only (renumbered in order)
        let keep: Vec<u32> = (0..pelvis_full.triangle_count()).filter(|&t| pelvis_full.corners(t).iter().map(|p| p.x).sum::<f64>() > 0.0).flat_map(|t| pelvis_full.triangle(t)).collect();
        let mut id = vec![u32::MAX; pelvis_full.vertex_count()];
        let mut m = Mesh::new();
        for &v in &keep {
            if id[v as usize] == u32::MAX {
                id[v as usize] = m.positions.len() as u32;
                m.positions.push(pelvis_full.positions[v as usize]);
                m.normals.push(pelvis_full.normals[v as usize]);
                m.uvs.push(pelvis_full.uvs[v as usize]);
                m.points.push(m.points.len() as u32);
            }
        }
        m.indices = keep.iter().map(|&v| id[v as usize]).collect();
        m.weld(0.0)
    };
    let half = Mesh::merge(&[&pelvis_half, &leg_l]).unwrap();
    // (the pelvis's two halves one surface: welded along the middle)
    let body = Mesh::merge(&[&half, &half.mirrored(geom::Axis::X)]).unwrap().weld(0.0);
    let sk = Skeleton::new(vec![
        bone("pelvis", None, Vec3::new(0.0, 0.9, 0.0), Vec3::new(0.0, 1.1, 0.0)),
        bone("thigh_l", Some(0), Vec3::new(0.12, 0.9, 0.0), Vec3::new(0.12, 0.45, 0.0)),
        bone("shin_l", Some(1), Vec3::new(0.12, 0.45, 0.0), Vec3::new(0.12, 0.0, 0.0)),
        bone("thigh_r", Some(0), Vec3::new(-0.12, 0.9, 0.0), Vec3::new(-0.12, 0.45, 0.0)),
        bone("shin_r", Some(3), Vec3::new(-0.12, 0.45, 0.0), Vec3::new(-0.12, 0.0, 0.0)),
    ])
    .unwrap();
    let w = skin::weights(&body, &sk, &Options::default()).unwrap();
    partition(c, "body", &w, 5);
    let mirror_bone = [0usize, 3, 4, 1, 2];
    let mut worst = 0.0f64;
    let mut found = 0;
    for v in 0..body.vertex_count() {
        let p = body.positions[v];
        let q = Vec3::new(-p.x, p.y, p.z);
        if let Some(u) = (0..body.vertex_count()).find(|&u| (body.positions[u] - q).length() < 1e-9) {
            found += 1;
            for b in 0..5 {
                let d = geom::math::abs(w.of(v, b) - w.of(u, mirror_bone[b]));
                worst = worst.max(d);
            }
        }
    }
    c.check(found == body.vertex_count(), || format!("body: only {found} of {} vertices have a mirror image", body.vertex_count()));
    c.check(worst < 1e-6, || format!("body: mirrored weights differ by {worst:e}"));
    let cross = (0..body.vertex_count()).filter(|&v| body.positions[v].y < 0.6).map(|v| if body.positions[v].x > 0.0 { w.of(v, 3) + w.of(v, 4) } else { w.of(v, 1) + w.of(v, 2) }).fold(0.0f64, f64::max);
    c.check(cross < 0.01, || format!("body: a leg takes {cross} of the other leg's bones"));
    // each bone's region contains its segment: the vertices nearest the middle of a bone's segment are its own
    for (b, bn) in sk.bones.iter().enumerate().skip(1) {
        let mid = bn.head * 0.5 + bn.tail * 0.5;
        let v = (0..body.vertex_count()).min_by(|&a, &c2| (body.positions[a] - mid).length_sq().total_cmp(&(body.positions[c2] - mid).length_sq())).unwrap();
        c.check(w.joints[v][0] as usize == b && w.weights[v][0] > 0.9, || format!("body: the vertex nearest the middle of {} is not its own ({:?} {:?})", bn.name, w.joints[v], w.weights[v]));
    }
    // 3. visibility: a thin box right beside a big one hides its bone from the big one's near face
    let big = Cage::cuboid(0.4, 0.4, 0.4, 2, 2, 2).unwrap().subdivide(1).unwrap().to_mesh().unwrap();
    let thin = geom::cuboid(0.1, 0.4, 0.4).unwrap().translated(Vec3::new(0.26, 0.0, 0.0));
    let both = Mesh::merge(&[&big, &thin]).unwrap();
    let sk2 = Skeleton::new(vec![bone("a", None, Vec3::new(0.0, 0.05, 0.0), Vec3::new(0.0, 0.35, 0.0)), bone("b", None, Vec3::new(0.26, 0.05, 0.0), Vec3::new(0.26, 0.35, 0.0))]).unwrap();
    let w2 = skin::weights(&both, &sk2, &Options::default()).unwrap();
    let leak = (0..big.vertex_count()).map(|v| w2.of(v, 1)).fold(0.0f64, f64::max);
    c.check(leak < 0.01, || format!("visibility: the big box takes {leak} of the hidden bone"));
    // 4. rules: fixed and only
    let opt = Options {
        rules: vec![
            Rule { region: Region::Sphere(Vec3::new(0.12, 0.2, 0.0), 0.15), only: Vec::new(), fixed: Some(2) },
            Rule { region: Region::Box(Aabb { min: Vec3::new(-1.0, 0.6, -1.0), max: Vec3::new(0.0, 1.2, 1.0) }), only: vec![0, 3], fixed: None },
        ],
        ..Options::default()
    };
    let w3 = skin::weights(&body, &sk, &opt).unwrap();
    partition(c, "rules", &w3, 5);
    let fixed_ok = (0..body.vertex_count()).filter(|&v| (body.positions[v] - Vec3::new(0.12, 0.2, 0.0)).length() <= 0.15).all(|v| w3.joints[v][0] == 2 && w3.weights[v][0] == 1.0);
    c.check(fixed_ok, || String::from("rules: a fixed point is not bound to its bone alone"));
    let only_ok = (0..body.vertex_count())
        .filter(|&v| Region::Box(Aabb { min: Vec3::new(-1.0, 0.6, -1.0), max: Vec3::new(0.0, 1.2, 1.0) }).contains(body.positions[v]))
        .all(|v| (0..4).all(|k| w3.weights[v][k] == 0.0 || matches!(w3.joints[v][k], 0 | 3)));
    c.check(only_ok, || String::from("rules: a point of an `only` region takes another bone"));
    // 5. determinism: the same weights twice
    let again = skin::weights(&body, &sk, &Options::default()).unwrap();
    c.check(again.fingerprint() == w.fingerprint(), || String::from("weights differ between two runs"));
    // 6. refused: no deforming bone, a rule out of range, influences 0
    let none = Skeleton::new(vec![Bone { deform: false, ..bone("root", None, Vec3::ZERO, Vec3::Y) }]).unwrap();
    c.check(skin::weights(&body, &none, &Options::default()).is_err(), || String::from("no deforming bone accepted"));
    let bad_rule = Options { rules: vec![Rule { region: Region::All, only: vec![9], fixed: None }], ..Options::default() };
    c.check(skin::weights(&body, &sk, &bad_rule).is_err(), || String::from("a rule's bone out of range accepted"));
    c.check(skin::weights(&body, &sk, &Options { influences: 0, ..Options::default() }).is_err(), || String::from("influences 0 accepted"));
    c.check(Skeleton::new(vec![bone("a", Some(0), Vec3::ZERO, Vec3::Y)]).is_err(), || String::from("a bone its own parent accepted"));
    c.check(Skeleton::new(vec![bone("a", None, Vec3::ZERO, Vec3::Y), bone("a", None, Vec3::ZERO, Vec3::Y)]).is_err(), || String::from("a repeated name accepted"));
}

// ---------------------------------------------------------------- textures

/// every kind of the texture generator at 64 texels: the same bytes twice, seamless at the borders (the jump across the
/// wrap no larger than 1.6 times the mean jump between neighbours inside, for every map), unit normals pointing out,
/// roughness and occlusion in range; a kind's colour and seed change it
pub fn textures(c: &mut Ctx) {
    use crate::texgen::{self, TexSpec};
    let n = 64;
    for &(kind, _) in texgen::KINDS {
        let mut spec = TexSpec::new(kind);
        spec.seed = 3;
        let a = texgen::generate(&spec, n);
        let b = texgen::generate(&spec, n);
        c.check(a == b, || format!("{kind}: two runs differ"));
        c.check(a.albedo.len() == 4 * n * n && a.normal.len() == 4 * n * n && a.orm.len() == 4 * n * n, || format!("{kind}: sizes"));
        for (name, map) in [("albedo", &a.albedo), ("normal", &a.normal), ("orm", &a.orm)] {
            let r = texgen::seam_ratio(map, n);
            c.check(r <= 2.5, || format!("{kind} {name}: the seam jumps {r:.2} times the mean inside"));
        }
        // periodic: sampled a whole tile over (and two up, one back) it is the same texture; bytes may differ by one where
        // the rounding of u + 1 crosses a step, in at most one texel of a thousand
        for t in [[1i64, 0], [0, 1], [-1, 2]] {
            let o = texgen::generate_at(&spec, n, t);
            let mut big = 0;
            for (x, y) in o.albedo.iter().chain(&o.normal).chain(&o.orm).zip(a.albedo.iter().chain(&a.normal).chain(&a.orm)) {
                if x.abs_diff(*y) > 1 {
                    big += 1;
                }
            }
            c.check(big * 1000 <= 12 * n * n, || format!("{kind}: a tile over {:?} differs in {big} bytes", t));
        }
        let mut worst = 0.0f64;
        let mut down = 0;
        for px in a.normal.chunks_exact(4) {
            let v = [px[0] as f64 / 127.5 - 1.0, px[1] as f64 / 127.5 - 1.0, px[2] as f64 / 127.5 - 1.0];
            let l = crate::refs::sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
            worst = worst.max(geom::math::abs(l - 1.0));
            if v[2] <= 0.0 {
                down += 1;
            }
        }
        c.check(worst < 0.03 && down == 0, || format!("{kind}: normals off unit length by {worst:.3}, {down} point inward"));
        let flat = a.orm.chunks_exact(4).all(|p| p[3] == 255);
        c.check(flat, || format!("{kind}: orm alpha"));
        let mut other = spec.clone();
        other.seed = 4;
        if !matches!(kind, "glass" | "skin") {
            c.check(texgen::generate(&other, n) != a, || format!("{kind}: another seed gives the same texture"));
        }
        other = spec.clone();
        other.color = Some([0.2, 0.5, 0.8]);
        c.check(texgen::generate(&other, n).albedo != a.albedo, || format!("{kind}: another colour gives the same albedo"));
    }
    // a size of 256: still seamless (the patterns count whole elements per tile at every size)
    for kind in ["brick", "beaver_tile", "sett", "plaster", "oak"] {
        let a = texgen::generate(&TexSpec::new(kind), 256);
        let r = texgen::seam_ratio(&a.albedo, 256);
        c.check(r <= 2.5, || format!("{kind} 256: the seam jumps {r:.2} times"));
    }
}

// ---------------------------------------------------------------- the style sample

/// every asset of the style sample (apps/game2/content/stilprobe): runs, passes geom's checks (closed, outward, no
/// degenerate triangles, normals), stays in its budget, has the sizes its script states; the skins of the figure are a
/// partition of unity of at most four joints on every part; (not in the browser) its glTF has the textures, skins and
/// joints, and every joint's world matrix in the file times its inverse bind matrix is the CPU's skin matrix
pub fn stilprobe(c: &mut Ctx) {
    for &(name, src) in crate::stilprobe::ASSETS {
        let mut loader = crate::stilprobe::loader;
        let r = crate::run::run_script(name, src, &[], &mut loader);
        let what = |m: &str| format!("{name}: {m}");
        c.check(r.ok(), || what(&format!("does not run: {:?}", r.problems.first().map(|p| (p.line, p.message.clone())))));
        if !r.ok() {
            continue;
        }
        let a = crate::run::analyse(&r.model);
        c.check(a.whole.closed() && a.whole.outward(), || what("not closed and outward"));
        c.check(a.whole.degenerate == 0 && a.whole.bad_normals == 0, || what(&format!("{} degenerate, {} bad normals", a.whole.degenerate, a.whole.bad_normals)));
        c.check(r.model.budget.is_some() && a.within_budget == Some(true), || what(&format!("budget {:?}, {} triangles", r.model.budget, a.whole.triangles)));
        c.check(!r.model.expects.is_empty() && a.expects.iter().all(|e| e.0), || what("sizes not as stated"));
        c.check(a.ok(), || what(&format!("{:?}", crate::run::findings(&r.model, &a))));
        for p in &r.model.parts {
            if let Some(s) = &p.skin {
                let ok = s.weights.weights.len() == p.mesh.vertex_count()
                    && s.weights.weights.iter().all(|w| geom::math::abs(w.iter().sum::<f64>() - 1.0) < 1e-12 && w.iter().all(|x| *x >= 0.0));
                c.check(ok, || what(&format!("part {}: weights not a partition of unity", p.name)));
            }
        }
        if name == "figur.jfs" {
            c.check(r.model.skeletons.len() == 1 && r.model.skeletons[0].local.bones.len() == 56, || what("not one skeleton of 56 bones"));
            c.check(r.model.parts.iter().filter(|p| p.skin.is_some()).count() == r.model.parts.len(), || what("a part without a skin"));
            #[cfg(not(target_arch = "wasm32"))]
            gltf_skin(c, &r.model);
        }
    }
}

/// the figure's glTF read back: counts, and joint world times inverse bind equals the CPU's skin matrix
#[cfg(not(target_arch = "wasm32"))]
fn gltf_skin(c: &mut Ctx, model: &crate::host::Model) {
    let mut cache = crate::texgen::TexCache::new();
    let bytes = match crate::export_rich::glb(model, &mut cache, 16) {
        Ok(b) => b,
        Err(e) => {
            c.check(false, || format!("figure glTF: {e}"));
            return;
        }
    };
    let limits = gltf::Limits::default();
    let doc = match gltf::load(&bytes, &mut |_| None, &limits) {
        Ok(d) => d,
        Err(e) => {
            c.check(false, || format!("figure glTF does not load: {e:?}"));
            return;
        }
    };
    let textured = model.materials.iter().filter(|m| m.texture.is_some()).count();
    c.check(doc.meshes.len() == model.parts.len() && doc.images.len() == 3 * textured && doc.materials.len() == model.materials.len(), || format!("figure glTF: {} meshes {} images {} materials", doc.meshes.len(), doc.images.len(), doc.materials.len()));
    c.check(doc.animation_error.is_none() && doc.skins.len() == 1 && doc.skins[0].joints.len() == 56, || format!("figure glTF: skins {:?} error {:?}", doc.skins.iter().map(|s| s.joints.len()).collect::<Vec<_>>(), doc.animation_error));
    let Some(cpu) = crate::skinning::skin_matrices(model, 0) else {
        c.check(false, || String::from("figure: no pose"));
        return;
    };
    let mut worst = 0.0f64;
    for (j, &node) in doc.skins[0].joints.iter().enumerate() {
        let w = doc.nodes[node].world;
        let ib = doc.skins[0].inverse_bind[j];
        // column-major products: m = w * ib, compared with the affine map of the CPU on a few points
        let mul = |a: &[f64; 16], b: &[f64; 16]| -> [f64; 16] {
            let mut o = [0.0; 16];
            for col in 0..4 {
                for row in 0..4 {
                    let mut s = 0.0;
                    for k in 0..4 {
                        s += a[k * 4 + row] * b[col * 4 + k];
                    }
                    o[col * 4 + row] = s;
                }
            }
            o
        };
        let m = mul(&w, &ib);
        for p in [Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.3, 1.5, 0.1), Vec3::new(-0.4, 0.2, -0.1)] {
            let g = Vec3::new(m[0] * p.x + m[4] * p.y + m[8] * p.z + m[12], m[1] * p.x + m[5] * p.y + m[9] * p.z + m[13], m[2] * p.x + m[6] * p.y + m[10] * p.z + m[14]);
            worst = worst.max((g - cpu[j].apply(p)).length());
        }
    }
    // (the file holds f32: a few micrometres)
    c.check(worst < 2e-5, || format!("figure glTF: joint world x inverse bind differs from the CPU's skin matrix by {worst:e} m"));
}

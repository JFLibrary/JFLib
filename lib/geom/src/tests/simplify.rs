// (GAME2 wave 4b) simplify: references by hand and by brute force.  A flat grid goes to two triangles without moving
// its outline (error 0, the same area); a sphere keeps a closed, outward surface whose sampled distance from the
// original stays near the estimated error, with every vertex one of the original's (no new values) and its UV seam
// whole; a cylinder keeps its hard edges on its caps; small pieces go whole; borders locked meet their neighbour
// without a crack; deviation() against every triangle by brute force; the same bits twice.  (GAME2 before wave 5, S32) With
// max_distance no vertex of the original ends up farther than that from the result, where without it a twig loses its end;
// the pieces of a mesh; (Munster) two_sided keeps the slots of a plate open.

use alloc::vec;
use alloc::vec::Vec;

use crate::math::Vec3;
use crate::simplify::*;
use crate::{Mesh, cuboid, cylinder, sphere};

/// a grid of n x n quads in the plane y = 0 from (0, 0) to (size, size), UV in metres, normals up
fn grid(n: usize, size: f64, x0: f64) -> Mesh {
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    for j in 0..=n {
        for i in 0..=n {
            positions.push(Vec3::new(x0 + size * i as f64 / n as f64, 0.0, size * j as f64 / n as f64));
        }
    }
    let at = |i: usize, j: usize| (j * (n + 1) + i) as u32;
    for j in 0..n {
        for i in 0..n {
            // counter-clockwise from above (+y): (i, j), (i, j + 1), (i + 1, j + 1)
            indices.extend_from_slice(&[at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i, j), at(i + 1, j + 1), at(i + 1, j)]);
        }
    }
    let mut m = Mesh::from_triangles(positions, indices).unwrap();
    m.normals = vec![Vec3::Y; m.vertex_count()];
    m.uvs = m.positions.iter().map(|p| [p.x, p.z]).collect();
    m
}

/// whether every vertex of `b` (position, normal, UV) is a vertex of `a`
fn subset(a: &Mesh, b: &Mesh) -> bool {
    (0..b.vertex_count()).all(|v| (0..a.vertex_count()).any(|w| a.positions[w] == b.positions[v] && a.normals[w] == b.normals[v] && a.uvs[w] == b.uvs[v]))
}

/// the distance of p from the closest triangle of m, every triangle tried (the reference of deviation())
fn brute(m: &Mesh, p: Vec3) -> f64 {
    let mut best = f64::INFINITY;
    for t in 0..m.triangle_count() {
        let c = m.corners(t);
        let (_, d2) = crate::bvh::closest_on_triangle(p, &c);
        best = best.min(crate::math::sqrt(d2));
    }
    best
}

#[test]
fn flat_grid_to_two_triangles() {
    let g = grid(12, 3.0, 0.0);
    let s = simplify(&g, &Options::new(2)).unwrap();
    assert_eq!(s.mesh.triangle_count(), 2, "a flat square needs two triangles");
    assert_eq!(s.error, 0.0, "a plane moves nothing");
    assert!((s.mesh.area() - 9.0).abs() < 1e-12, "area {}", s.mesh.area());
    let b = s.mesh.bounds().unwrap();
    assert_eq!((b.min, b.max), (Vec3::ZERO, Vec3::new(3.0, 0.0, 3.0)), "the outline stays");
    assert!(subset(&g, &s.mesh));
    // the four corners are the only points left
    assert_eq!(s.mesh.point_count(), 4);
}

#[test]
fn sphere_stays_closed_and_close() {
    let m = sphere(1.0, 48, 24).unwrap();
    let n = m.triangle_count();
    for share in [0.5, 0.25, 0.1] {
        let target = (n as f64 * share) as usize;
        let s = simplify(&m, &Options::new(target)).unwrap();
        let r = s.mesh.check();
        assert!(s.mesh.triangle_count() <= target, "{share}: {} triangles for {target}", s.mesh.triangle_count());
        assert!(r.closed() && r.outward() && r.degenerate == 0, "{share}: {:?}", r);
        assert_eq!(r.components, 1);
        assert!(subset(&m, &s.mesh), "no new vertex values");
        let d = deviation(&m, &s.mesh).max(deviation(&s.mesh, &m));
        // the sampled distance is of the order of the estimate (a sphere's chords: never far beyond it)
        assert!(d <= 4.0 * s.error + 1e-12 && d > 0.0, "{share}: distance {d}, estimate {}", s.error);
        // a tenth of the triangles still holds the volume within 10 % (the inscribed polyhedra of a sphere are smaller)
        let v = s.mesh.volume();
        assert!(v > 0.9 * m.volume() && v < 1.0001 * 4.18879020479, "{share}: volume {v}");
    }
}

#[test]
fn uv_seam_and_poles_kept() {
    // a sphere from the lathe has a UV seam along one meridian (two vertices per point there) and poles
    let m = sphere(1.0, 32, 16).unwrap();
    let seam = |m: &Mesh| {
        let mut per = vec![0usize; m.point_count()];
        for &p in &m.points {
            per[p as usize] += 1;
        }
        per.iter().filter(|&&k| k == 2).count()
    };
    assert!(seam(&m) > 0, "the reference sphere has a seam");
    let s = simplify(&m, &Options::new(m.triangle_count() / 4)).unwrap();
    // the seam is still a seam: its points keep two vertices, the UV on its two sides stay apart
    assert!(seam(&s.mesh) >= 2, "seam points left: {}", seam(&s.mesh));
    for v in 0..s.mesh.vertex_count() {
        for w in v + 1..s.mesh.vertex_count() {
            if s.mesh.points[v] == s.mesh.points[w] {
                assert_ne!(s.mesh.uvs[v], s.mesh.uvs[w], "two vertices of a point with one UV");
            }
        }
    }
    // locked seams: no point of the seam moves, the seam keeps all its points
    let l = simplify(&m, &Options { lock_seams: true, ..Options::new(m.triangle_count() / 4) }).unwrap();
    assert_eq!(seam(&l.mesh), seam(&m));
}

#[test]
fn hard_edges_of_a_cylinder() {
    let m = cylinder(0.5, 2.0, 64).unwrap();
    let s = simplify(&m, &Options::new(m.triangle_count() / 3)).unwrap();
    let r = s.mesh.check();
    assert!(r.closed() && r.outward(), "{r:?}");
    let b = s.mesh.bounds().unwrap();
    assert!((b.min.y - 0.0).abs() < 1e-12 && (b.max.y - 2.0).abs() < 1e-12, "the caps stay at their heights");
    // every vertex with a cap's normal lies on its cap
    for v in 0..s.mesh.vertex_count() {
        let n = s.mesh.normals[v];
        if n.y > 0.999 {
            assert!((s.mesh.positions[v].y - 2.0).abs() < 1e-12);
        }
        if n.y < -0.999 {
            assert!(s.mesh.positions[v].y.abs() < 1e-12);
        }
    }
}

#[test]
fn small_pieces_go_whole() {
    let big = cuboid(2.0, 2.0, 2.0).unwrap();
    let screw = cuboid(0.01, 0.01, 0.01).unwrap().translated(Vec3::new(1.2, 1.0, 0.0));
    let nut = cuboid(0.02, 0.02, 0.02).unwrap().translated(Vec3::new(-1.2, 1.0, 0.0));
    let m = Mesh::merge(&[&big, &screw, &nut]).unwrap();
    // (the diagonals: the screw's 17.3 mm, the nut's 34.6 mm)
    let s = simplify(&m, &Options { drop_below: 0.04, ..Options::new(0) }).unwrap();
    assert_eq!((s.dropped, s.dropped_triangles), (2, 24));
    // the box keeps its 12 triangles: every corner is a corner of three hard edges
    assert_eq!(s.mesh.triangle_count(), 12);
    let s2 = simplify(&m, &Options { drop_below: 0.02, ..Options::new(0) }).unwrap();
    assert_eq!(s2.dropped, 1, "only the screw is below 2 cm");
}

#[test]
fn locked_borders_meet_without_a_crack() {
    // two grids side by side, one border shared; each simplified alone with its border locked
    let a = grid(10, 2.0, 0.0);
    let b = grid(7, 2.0, 2.0);
    let o = Options { lock_border: true, ..Options::new(2) };
    let (sa, sb) = (simplify(&a, &o).unwrap(), simplify(&b, &o).unwrap());
    assert!(sa.mesh.triangle_count() < a.triangle_count() && sb.mesh.triangle_count() < b.triangle_count());
    // the points on x = 2 are the same as before on both sides
    let on = |m: &Mesh| {
        let mut v: Vec<[u64; 3]> = m.positions.iter().filter(|p| p.x == 2.0).map(|p| p.key()).collect();
        v.sort_unstable();
        v.dedup();
        v
    };
    assert_eq!(on(&sa.mesh), on(&a));
    assert_eq!(on(&sb.mesh), on(&b));
    // unlocked, the border slides: the outline is kept, its points not
    let free = simplify(&a, &Options::new(2)).unwrap();
    assert_eq!(free.mesh.triangle_count(), 2);
}

#[test]
fn deviation_against_brute_force() {
    let m = sphere(1.0, 24, 12).unwrap();
    let s = simplify(&m, &Options::new(m.triangle_count() / 5)).unwrap();
    let mut worst = 0.0f64;
    for t in 0..m.triangle_count() {
        let [p0, p1, p2] = m.corners(t);
        for p in [p0, p1, p2, (p0 + p1) * 0.5, (p1 + p2) * 0.5, (p2 + p0) * 0.5, (p0 + p1 + p2) / 3.0] {
            worst = worst.max(brute(&s.mesh, p));
        }
    }
    let d = deviation(&m, &s.mesh);
    assert!((d - worst).abs() <= 1e-12, "deviation {d}, brute force {worst}");
    assert_eq!(deviation(&Mesh::new(), &m), 0.0);
    assert_eq!(deviation(&m, &Mesh::new()), f64::INFINITY);
}

#[test]
fn error_limit_and_chain() {
    let m = sphere(1.0, 48, 24).unwrap();
    let s = simplify(&m, &Options { max_error: 0.002, ..Options::new(0) }).unwrap();
    assert!(s.error <= 0.002 && s.mesh.triangle_count() < m.triangle_count() && s.mesh.triangle_count() > 64, "{} triangles, error {}", s.mesh.triangle_count(), s.error);
    let chain = lod_chain(&m, &[0.5, 0.25, 0.125], &Options::new(0)).unwrap();
    assert_eq!(chain.len(), 3);
    for w in chain.windows(2) {
        assert!(w[1].mesh.triangle_count() < w[0].mesh.triangle_count() && w[1].error >= w[0].error);
    }
}

#[test]
fn the_same_bits_twice() {
    let m = sphere(0.7, 40, 20).unwrap().translated(Vec3::new(1e5, 3.0, -2e4));
    let a = simplify(&m, &Options::new(300)).unwrap();
    let b = simplify(&m, &Options::new(300)).unwrap();
    assert_eq!(a.mesh.fingerprint(), b.mesh.fingerprint());
    assert_eq!(a.error.to_bits(), b.error.to_bits());
    // far from the origin as near it: a closed surface of the same size (the quadrics are taken about the box's centre;
    // the positions round differently there, so the choices may differ in detail)
    let near = simplify(&sphere(0.7, 40, 20).unwrap(), &Options::new(300)).unwrap();
    assert!(a.mesh.check().closed() && near.mesh.check().closed());
    assert!((a.error - near.error).abs() < 0.2 * near.error, "{} {}", a.error, near.error);
}

/// (follow-up of wave 4b) Mesh::closest_points: on a box the closest point to one outside a face is its foot on the face,
/// the normal the face's outward one, the distance right; inside, the nearest face; none for a mesh without triangles
#[test]
fn closest_points_on_a_box() {
    let m = cuboid(2.0, 2.0, 2.0).unwrap();
    let r = m.closest_points(&[Vec3::new(3.0, 1.0, 0.25), Vec3::new(0.2, 1.0, -0.9), Vec3::new(0.0, 5.0, 0.0)]);
    assert_eq!(r.len(), 3);
    let near = |a: Vec3, b: Vec3| (a - b).length() < 1e-12;
    assert!(near(r[0].0, Vec3::new(1.0, 1.0, 0.25)) && near(r[0].1, Vec3::new(1.0, 0.0, 0.0)) && (r[0].2 - 2.0).abs() < 1e-12, "{:?}", r[0]);
    assert!(near(r[1].0, Vec3::new(0.2, 1.0, -1.0)) && near(r[1].1, Vec3::new(0.0, 0.0, -1.0)) && (r[1].2 - 0.1).abs() < 1e-12, "{:?}", r[1]);
    assert!(near(r[2].0, Vec3::new(0.0, 2.0, 0.0)) && near(r[2].1, Vec3::new(0.0, 1.0, 0.0)) && (r[2].2 - 3.0).abs() < 1e-12, "{:?}", r[2]);
    assert!(Mesh::new().closest_points(&[Vec3::ZERO]).is_empty());
}

/// a twig: a tube of 8 sides along +x from radius r0 to a point at the length l, a ring every 10 cm, closed at its thick end
fn twig(l: f64, r0: f64) -> Mesh {
    let n = (l / 0.1) as usize;
    let mut p = vec![Vec3::ZERO];
    for i in 0..n {
        for k in 0..8 {
            let (s, c) = crate::math::sin_cos_deg(45.0 * k as f64);
            let r = r0 * (1.0 - i as f64 / n as f64);
            p.push(Vec3::new(l * i as f64 / n as f64, r * c, r * s));
        }
    }
    p.push(Vec3::new(l, 0.0, 0.0));
    let at = |i: usize, k: usize| (1 + i * 8 + k % 8) as u32;
    let mut ix = Vec::new();
    for k in 0..8 {
        ix.extend_from_slice(&[0, at(0, k + 1), at(0, k)]);
        for i in 0..n - 1 {
            ix.extend_from_slice(&[at(i, k), at(i + 1, k + 1), at(i + 1, k), at(i, k), at(i, k + 1), at(i + 1, k + 1)]);
        }
        ix.extend_from_slice(&[at(n - 1, k), at(n - 1, k + 1), (1 + n * 8) as u32]);
    }
    let mut m = Mesh::from_triangles(p, ix).unwrap();
    m.normals = m.positions.iter().map(|q| Vec3::new(0.0, q.y, q.z).try_normalize().unwrap_or(Vec3::X)).collect();
    m
}

#[test]
fn no_point_farther_than_max_distance() {
    // (the estimate is a mean over planes: along the twig nothing of it holds the end)
    let m = twig(3.0, 0.2);
    assert!(m.check().closed() && m.check().outward(), "{:?}", m.check());
    let loss = |s: &Mesh| (0..m.vertex_count()).map(|v| brute(s, m.positions[v])).fold(0.0, f64::max);
    let o = Options { max_error: 0.01, ..Options::new(0) };
    let without = simplify(&m, &o).unwrap();
    let with = simplify(&m, &Options { max_distance: 0.03, ..o }).unwrap();
    assert!(loss(&without.mesh) > 0.09 && without.error < 0.006, "without a limit the twig keeps its end: {} lost, estimate {}", loss(&without.mesh), without.error);
    assert!(loss(&with.mesh) <= 0.03 + 1e-12, "{} lost", loss(&with.mesh));
    assert!(with.mesh.triangle_count() * 2 < m.triangle_count() && with.mesh.check().closed() && with.mesh.check().outward(), "{} of {} triangles", with.mesh.triangle_count(), m.triangle_count());
    assert!(subset(&m, &with.mesh));
    // a sphere too, followed through every pass
    let b = sphere(1.0, 48, 24).unwrap();
    for limit in [0.01, 0.05, 0.2] {
        let s = simplify(&b, &Options { max_distance: limit, ..Options::new(0) }).unwrap();
        let d = deviation(&b, &s.mesh);
        let corners = (0..b.vertex_count()).map(|v| brute(&s.mesh, b.positions[v])).fold(0.0, f64::max);
        // (the middles of the old triangles may lie a little farther than their corners)
        assert!(corners <= limit + 1e-12 && d <= 1.5 * limit && s.mesh.triangle_count() < b.triangle_count() / 2, "{limit}: {corners}, {d}, {} triangles", s.mesh.triangle_count());
    }
    // infinity is the default: the same bits
    let a = simplify(&b, &Options::new(300)).unwrap();
    let c = simplify(&b, &Options { max_distance: f64::INFINITY, ..Options::new(300) }).unwrap();
    assert_eq!(a.mesh.fingerprint(), c.mesh.fingerprint());
}

#[test]
fn holes_stay_open_two_sided() {
    // a plate with six slots, each round at its ends: one way nothing keeps a triangle from lying across a slot
    let end = cylinder(0.008, 0.1, 16).unwrap();
    let mut cut = Vec::new();
    for i in 0..6 {
        let x = -0.15 + 0.06 * i as f64;
        cut.extend([cuboid(0.03, 0.1, 0.016).unwrap().translated(Vec3::new(x, 0.0, 0.0)), end.translated(Vec3::new(x - 0.015, 0.0, 0.0)), end.translated(Vec3::new(x + 0.015, 0.0, 0.0))]);
    }
    let m = crate::csg::difference(&cuboid(0.4, 0.04, 0.06).unwrap(), &cut.iter().collect::<Vec<_>>()).unwrap();
    // (one vertex a point: the shape alone, as simplify_across_seams asks)
    let m = Mesh::from_triangles(m.positions.clone(), m.indices.clone()).unwrap();
    let limit = 0.002;
    let o = Options { max_distance: limit, ..Options::new(0) };
    let one = simplify(&m, &o).unwrap();
    let two = simplify(&m, &Options { two_sided: true, ..o }).unwrap();
    assert!(deviation(&one.mesh, &m) > 2.0 * limit, "one way: {} off", deviation(&one.mesh, &m));
    assert!(deviation(&two.mesh, &m) <= limit + 1e-12, "two ways: {} off", deviation(&two.mesh, &m));
    assert!(deviation(&m, &two.mesh) <= 1.5 * limit);
    assert!(two.mesh.triangle_count() * 2 < m.triangle_count(), "{} of {} triangles", two.mesh.triangle_count(), m.triangle_count());
    assert_eq!(two.mesh.check().closed(), m.check().closed(), "{:?} -> {:?}", m.check(), two.mesh.check());
}

#[test]
fn pieces_of_a_mesh() {
    let big = cuboid(2.0, 2.0, 2.0).unwrap();
    let screw = cuboid(0.01, 0.01, 0.01).unwrap().translated(Vec3::new(1.2, 1.0, 0.0));
    let m = Mesh::merge(&[&screw, &big]).unwrap();
    let p = pieces(&m);
    assert_eq!(p.len(), 2);
    assert_eq!((p[0].triangles.clone(), p[1].triangles.clone()), ((0..12).collect::<Vec<u32>>(), (12..24).collect::<Vec<u32>>()));
    assert!((p[0].size() - 0.01 * crate::math::sqrt(3.0)).abs() < 1e-12 && (p[1].size() - crate::math::sqrt(12.0)).abs() < 1e-12, "{} {}", p[0].size(), p[1].size());
    // what drop_below drops is what pieces() calls smaller
    let s = simplify(&m, &Options { drop_below: 0.02, ..Options::new(0) }).unwrap();
    assert_eq!(s.dropped, p.iter().filter(|x| x.size() < 0.02).count());
    assert!(pieces(&Mesh::new()).is_empty());
}

/// (Munster) `m` with a chart for each eighth of space (by the triangles' middles): no vertex shared between two, UV = the position's x and y,
/// ten further right for each chart
fn in_charts(m: &Mesh) -> Mesh {
    let mut out = Mesh::new();
    let mut have = alloc::collections::BTreeMap::new();
    for t in 0..m.triangle_count() {
        let c = m.corners(t);
        let mid = (c[0] + c[1] + c[2]) / 3.0;
        let ch = u32::from(mid.x > 0.0) + 2 * u32::from(mid.y > 0.0) + 4 * u32::from(mid.z > 0.0);
        for v in m.triangle(t) {
            let i = *have.entry((ch, v)).or_insert_with(|| {
                let p = m.positions[v as usize];
                out.positions.push(p);
                out.normals.push(m.normals[v as usize]);
                out.uvs.push([p.x + 10.0 * ch as f64, p.y]);
                out.points.push(m.points[v as usize]);
                out.positions.len() as u32 - 1
            });
            out.indices.push(i);
        }
    }
    out.validate().unwrap();
    out
}

#[test]
fn across_the_seams_of_an_atlas() {
    let ball = sphere(1.0, 48, 24).unwrap();
    let middle = ball.bounds().unwrap().center();
    let b = in_charts(&ball.translated(-middle));
    for limit in [0.02, 0.05] {
        let o = Options { max_distance: limit, ..Options::new(0) };
        let held = simplify(&b, &o).unwrap();
        let s = simplify_across_seams(&b, &o, 1.0, None).unwrap();
        // the same surface, closed, with fewer triangles than where the seams hold
        let r = s.mesh.check();
        assert!(r.closed() && r.outward(), "{limit}: {r:?}");
        assert!(s.mesh.triangle_count() < held.mesh.triangle_count(), "{limit}: {} and {}", s.mesh.triangle_count(), held.mesh.triangle_count());
        assert!(deviation(&b, &s.mesh) <= 1.5 * limit, "{limit}: {}", deviation(&b, &s.mesh));
        // each triangle in one chart, its corners inside it, and most of them where they were
        let (mut near, mut all) = (0, 0);
        for t in 0..s.mesh.triangle_count() {
            let v = s.mesh.triangle(t).map(|v| v as usize);
            let ch = v.map(|v| crate::math::floor((s.mesh.uvs[v][0] + 5.0) / 10.0));
            assert!(ch[0] == ch[1] && ch[1] == ch[2] && (0.0..8.0).contains(&ch[0]), "{limit}: {ch:?}");
            for v in v {
                let (p, u) = (s.mesh.positions[v], s.mesh.uvs[v]);
                let off = crate::math::abs(u[0] - 10.0 * ch[0] - p.x).max(crate::math::abs(u[1] - p.y));
                assert!(off < 0.6, "{limit}: {off}");
                let n = s.mesh.normals[v];
                assert!((n.length() - 1.0).abs() < 1e-9 && n.dot(p) > 0.7, "{limit}: {} {}", n.length(), n.dot(p));
                near += u32::from(off <= 1e-9);
                all += 1;
            }
        }
        assert!(near * 10 >= all * 6, "{limit}: {near} of {all}");
        assert_eq!(s.mesh.fingerprint(), simplify_across_seams(&b, &o, 1.0, None).unwrap().mesh.fingerprint());
    }
    // the picture held too: no chart's edge farther from its place than asked, corners and the triangles' middles
    let o = Options { max_distance: 0.05, ..Options::new(0) };
    for shift in [0.2, 0.1, 0.05] {
        let s = simplify_across_seams(&b, &o, shift, None).unwrap();
        assert!(s.mesh.check().closed() && deviation(&b, &s.mesh) <= 0.075 && s.mesh.triangle_count() < b.triangle_count() / 2);
        let mut far = 0.0f64;
        for t in 0..s.mesh.triangle_count() {
            let v = s.mesh.triangle(t).map(|v| v as usize);
            let ch = 10.0 * crate::math::floor((s.mesh.uvs[v[0]][0] + 5.0) / 10.0);
            for w in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0 / 3.0; 3]] {
                let mix = |f: &dyn Fn(usize) -> f64| w[0] * f(v[0]) + w[1] * f(v[1]) + w[2] * f(v[2]);
                far = far.max(crate::math::abs(mix(&|v| s.mesh.uvs[v][0]) - ch - mix(&|v| s.mesh.positions[v].x))).max(crate::math::abs(mix(&|v| s.mesh.uvs[v][1]) - mix(&|v| s.mesh.positions[v].y)));
            }
        }
        assert!(far <= shift + 1e-9, "{shift}: {far}");
    }
    // all charts of one colour: no seam counts; one of another colour: its own edges alone
    let none = simplify_across_seams(&b, &o, 1.0, None).unwrap();
    let tight = simplify_across_seams(&b, &o, 0.05, None).unwrap();
    let mut c = b.clone();
    for u in &mut c.uvs {
        *u = [(u[0] + 2.0) / 80.0, (u[1] + 2.0) / 80.0];
    }
    let mut rgba = vec![90u8; 4 * 256 * 256];
    let one = simplify_across_seams(&c, &o, 0.05, Some(&Picture { n: 256, rgba: &rgba, alike: 20.0 })).unwrap();
    assert_eq!(one.mesh.indices.len(), none.mesh.indices.len());
    for x in 32 * 7 - 6..256 {
        for y in 0..256 {
            rgba[4 * (y * 256 + x)] = 200;
        }
    }
    let two = simplify_across_seams(&c, &o, 0.05, Some(&Picture { n: 256, rgba: &rgba, alike: 20.0 })).unwrap();
    assert!(two.mesh.triangle_count() <= tight.mesh.triangle_count(), "{} and {}", two.mesh.triangle_count(), tight.mesh.triangle_count());
    for t in 0..two.mesh.triangle_count() {
        let v = two.mesh.triangle(t).map(|v| v as usize);
        let mid = (two.mesh.positions[v[0]] + two.mesh.positions[v[1]] + two.mesh.positions[v[2]]) / 3.0;
        let red = two.mesh.uvs[v[0]][0] * 256.0 > (32 * 7 - 6) as f64;
        let inside = mid.x.min(mid.y).min(mid.z);
        assert!(if red { inside > -0.1 } else { inside < 0.1 }, "{red} {mid:?}");
    }
    // one chart, no seam: the original's own vertices, as simplify leaves them
    let g = grid(8, 2.0, 0.0);
    let s = simplify_across_seams(&g, &Options::new(2), 1.0, None).unwrap();
    assert!(s.mesh.triangle_count() == 2 && subset(&g, &s.mesh));
    assert_eq!(simplify_across_seams(&Mesh::new(), &Options::new(0), 1.0, None).unwrap().mesh.triangle_count(), 0);
}

#[test]
fn light_of_what_is_left() {
    // the top of a slab with a bevel of 4 mm on either side, one chart: from where 1 cm is nothing it is flat, its corners those of the bevels, where the
    // normals lean outwards; and it is lit as flat
    let line = [(-0.5, -0.004, -1.0), (-0.496, 0.0, 0.0), (-0.2, 0.0, 0.0), (0.2, 0.0, 0.0), (0.496, 0.0, 0.0), (0.5, -0.004, 1.0)];
    let (mut p, mut n, mut ix) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..21u32 {
        for (k, &(x, y, lean)) in line.iter().enumerate() {
            p.push(Vec3::new(x, y, 0.05 * i as f64));
            n.push(Vec3::new(lean, 1.0, 0.0).try_normalize().unwrap());
            if i > 0 && k > 0 {
                let d = 6 * i + k as u32;
                ix.extend([d - 7, d - 1, d, d - 7, d, d - 6]);
            }
        }
    }
    let mut m = Mesh::from_triangles(p, ix).unwrap();
    m.normals = n;
    // (one colour all over: no seam holds anything)
    let grey = Picture { n: 1, rgba: &[128, 128, 128, 255], alike: 8.0 };
    let s = simplify_across_seams(&m, &Options { max_distance: 0.01, two_sided: true, ..Options::new(0) }, 0.02, Some(&grey)).unwrap().mesh;
    assert!(s.triangle_count() * 4 < m.triangle_count(), "{} of {} triangles", s.triangle_count(), m.triangle_count());
    for t in 0..s.triangle_count() {
        let c = s.corners(t);
        let flat = (c[1] - c[0]).cross(c[2] - c[0]).try_normalize().unwrap();
        // (the light in the middle of a triangle: near its own plane's)
        let light = s.triangle(t).iter().fold(Vec3::ZERO, |a, &v| a + s.normals[v as usize]).try_normalize().unwrap();
        assert!(light.dot(flat) > 0.97, "triangle {t}: {light:?} on {flat:?}");
    }
}

#[test]
fn bodies_that_touch_are_cut_apart() {
    // two cylinders side by side share the points of one edge: four triangles there, nothing of it could move
    let one = cylinder(0.5, 2.0, 64).unwrap();
    let two = Mesh::merge(&[&one, &one.translated(Vec3::new(1.0, 0.0, 0.0))]).unwrap().weld(1e-9);
    assert_eq!(two.point_count(), 2 * one.point_count() - 2, "they share an edge");
    let o = Options { max_distance: 0.02, ..Options::new(0) };
    let (a, b) = (simplify_across_seams(&one, &o, 1.0, None).unwrap(), simplify_across_seams(&two, &o, 1.0, None).unwrap());
    assert!(a.mesh.check().closed() && a.mesh.triangle_count() < one.triangle_count() / 2, "{}", a.mesh.triangle_count());
    assert!(b.mesh.triangle_count() <= 2 * a.mesh.triangle_count() + 4, "{} and {}", a.mesh.triangle_count(), b.mesh.triangle_count());
    assert!(deviation(&two, &b.mesh) <= 0.03 && deviation(&b.mesh, &two) <= 0.03);
    assert!((b.mesh.volume() - 2.0 * a.mesh.volume()).abs() < 0.03 * a.mesh.volume(), "{} {}", a.mesh.volume(), b.mesh.volume());
}

/// (GAME2, the terrain wave) a round plate of ground, its rim a border: with border_distance no point of the rim ends up farther than
/// that from what stays, without it some do; and points called fixed stay, the others go
#[test]
fn borders_open_no_wider_and_fixed_points_stay() {
    let n = 96u32;
    let mut p = vec![Vec3::ZERO];
    let mut ix = Vec::new();
    for k in 0..n {
        let a = core::f64::consts::TAU * k as f64 / n as f64;
        p.push(Vec3::new(5.0 * crate::math::cos(a), 0.0, 5.0 * crate::math::sin(a)));
        ix.extend([0, 1 + (k + 1) % n, 1 + k]);
    }
    let m = Mesh::from_triangles(p, ix).unwrap();
    let loss = |s: &Mesh| (0..m.vertex_count()).map(|v| brute(s, m.positions[v])).fold(0.0, f64::max);
    let o = Options { max_error: 0.05, max_distance: 0.05, ..Options::new(0) };
    let wide = simplify(&m, &o).unwrap();
    let near = simplify(&m, &Options { border_distance: 0.012, ..o }).unwrap();
    assert!(loss(&wide.mesh) > 0.02, "without a limit the rim moves: {}", loss(&wide.mesh));
    assert!(loss(&near.mesh) <= 0.012 + 1e-12, "{}", loss(&near.mesh));
    assert!(near.mesh.triangle_count() < m.triangle_count(), "{} triangles", near.mesh.triangle_count());
    let mut fixed = vec![false; m.point_count()];
    for (v, q) in m.positions.iter().enumerate() {
        fixed[m.points[v] as usize] |= q.x > 4.0;
    }
    let s = simplify_fixed(&m, &o, &fixed).unwrap();
    assert!(m.positions.iter().filter(|q| q.x > 4.0).all(|q| s.mesh.positions.contains(q)));
    assert!(s.mesh.triangle_count() < m.triangle_count());
    assert_eq!(simplify_fixed(&m, &o, &[]).unwrap(), wide);
}

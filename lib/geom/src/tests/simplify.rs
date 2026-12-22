// (GAME2 wave 4b) simplify: references by hand and by brute force.  A flat grid goes to two triangles without moving
// its outline (error 0, the same area); a sphere keeps a closed, outward surface whose sampled distance from the
// original stays near the estimated error, with every vertex one of the original's (no new values) and its UV seam
// whole; a cylinder keeps its hard edges on its caps; small pieces go whole; borders locked meet their neighbour
// without a crack; deviation() against every triangle by brute force; the same bits twice.  (GAME2 before wave 5, S32) With
// max_distance no vertex of the original ends up farther than that from the result, where without it a twig loses its end;
// the pieces of a mesh.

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

// (GAME2, the terrain wave) a flat model laid on a heightfield
use super::super::*;
use crate::height::noise2;
use alloc::vec::Vec;

/// a hilly ground of 4 m cells, a flat square of `flat` metres at its middle
fn ground(flat: f64) -> Heightfield {
    let mut h = Heightfield::new(41, 37, 4.0, [-80.0, -72.0], 0).unwrap();
    for j in 0..37 {
        for i in 0..41 {
            let (x, z) = (-80.0 + 4.0 * i as f64, -72.0 + 4.0 * j as f64);
            let out = (x.abs().max(z.abs()) - flat).max(0.0);
            h.set(i, j, (6.0 * noise2(x / 40.0, z / 40.0, 5) + 0.05 * x - 1.0) * (out / 20.0).min(1.0));
        }
    }
    h
}

/// a plate from a ring [[x, z], ..], its top at y, d thick
fn plate(ring: &[[f64; 2]], y: f64, d: f64) -> Mesh {
    prism(&ring.iter().map(|p| [p[0], p[1]]).collect::<Vec<_>>(), d).unwrap().translated(Vec3::new(0.0, y - d, 0.0))
}

const RING: [[f64; 2]; 7] = [[-61.3, -40.0], [-12.0, -51.7], [33.4, -30.2], [58.9, 11.1], [20.0, 44.0], [4.0, 12.0], [-47.7, 36.5]];

#[test]
fn a_plate_lies_on_the_ground_and_stays_closed() {
    let g = ground(0.0);
    let flat = plate(&RING, 0.15, 0.3);
    let m = g.drape(&flat).unwrap();
    m.validate().unwrap();
    let (a, b) = (flat.check(), m.check());
    assert!(a.closed() && b.closed() && b.outward(), "open {} flipped {} pinched {}", b.open_edges, b.flipped_edges, b.nonmanifold_points);
    assert_eq!(b.degenerate, 0);
    // (every upright column keeps its length)
    assert!((flat.volume() - m.volume()).abs() < 1e-6 * flat.volume(), "{} against {}", m.volume(), flat.volume());
    let (mut tops, mut worst) = (0, 0.0f64);
    for t in 0..m.triangle_count() {
        let c = m.corners(t);
        let n = (c[1] - c[0]).cross(c[2] - c[0]).normalize_or_zero();
        if n.y < 0.5 {
            continue;
        }
        tops += 1;
        for k in 0..64 {
            let (u, v) = ((k % 8) as f64 / 7.0, (k / 8) as f64 / 7.0);
            let (u, v) = if u + v > 1.0 { (1.0 - u, 1.0 - v) } else { (u, v) };
            let p = c[0] + (c[1] - c[0]) * u + (c[2] - c[0]) * v;
            worst = worst.max((p.y - 0.15 - g.surface(p.x, p.z).0).abs());
        }
    }
    assert!(tops > 500 && worst < 1e-9, "{tops} triangles on top, {worst} off the ground");
    // (raised without the cuts the plate leaves the ground)
    let r = g.raise(&flat);
    assert_eq!(r.triangle_count(), flat.triangle_count());
    assert!(r.positions.iter().zip(&flat.positions).all(|(p, q)| (p.y - q.y - g.surface(q.x, q.z).0).abs() < 1e-12));
}

#[test]
fn flat_ground_changes_nothing() {
    let g = ground(30.0);
    let ring = [[-20.0, -20.0], [22.0, -18.0], [25.0, 27.0], [-11.0, 13.0]];
    let m = plate(&ring, 0.0, 0.2);
    assert_eq!(g.drape(&m).unwrap(), m);
    assert_eq!(g.level([-20.0, -20.0, 25.0, 27.0]), Some(0.0));
    assert_eq!(g.level([-60.0, -20.0, 25.0, 27.0]), None);
    assert_eq!(g.slope(3.0, 4.0), [0.0, 0.0]);
    let up = Heightfield::new(5, 5, 8.0, [-16.0, -16.0], 0).map(|mut h| {
        (0..25).for_each(|k| h.set(k % 5, k / 5, 2.5));
        h
    });
    assert_eq!(up.unwrap().drape(&m).unwrap(), m.translated(Vec3::new(0.0, 2.5, 0.0)));
}

#[test]
fn neighbours_meet() {
    // two plates share an edge that runs once each way: its points are the same on top and below, bit for bit (between them the side's own
    // diagonal has points, and it runs one way here, the other there)
    let g = ground(0.0);
    let (a, b) = ([-33.3, -41.7], [27.1, 38.9]);
    let l = g.drape(&plate(&[a, b, [-60.0, 40.0]], 0.0, 0.25)).unwrap();
    let r = g.drape(&plate(&[b, a, [60.0, -40.0]], 0.0, 0.25)).unwrap();
    let on = |m: &Mesh| {
        let edge = |p: &&Vec3| ((p.x - a[0]) * (b[1] - a[1]) - (p.z - a[1]) * (b[0] - a[0])).abs() < 1e-6;
        let rim = |p: &&Vec3| {
            let y = p.y - g.surface(p.x, p.z).0;
            y.abs() < 1e-9 || (y + 0.25).abs() < 1e-9
        };
        let mut v: Vec<[u64; 3]> = m.positions.iter().filter(edge).filter(rim).map(|p| p.key()).collect();
        v.sort_unstable();
        v.dedup();
        v
    };
    let (l, r) = (on(&l), on(&r));
    assert!(l.len() > 60 && l == r, "{} and {} points", l.len(), r.len());
}

#[test]
fn the_normals_follow_the_slope() {
    let mut g = Heightfield::new(9, 9, 4.0, [-16.0, -16.0], 0).unwrap();
    for j in 0..9 {
        for i in 0..9 {
            g.set(i, j, 0.125 * (4.0 * i as f64 - 16.0) - 0.0625 * (4.0 * j as f64 - 16.0));
        }
    }
    let m = g.drape(&plate(&[[-9.0, -9.0], [9.0, -9.0], [9.0, 9.0], [-9.0, 9.0]], 0.0, 0.5).flat()).unwrap();
    let up = g.surface(0.3, 0.7).1;
    let (mut top, mut side) = (0, 0);
    for t in 0..m.triangle_count() {
        let c = m.corners(t);
        let n = (c[1] - c[0]).cross(c[2] - c[0]).normalize_or_zero();
        for i in m.triangle(t) {
            assert!((m.normals[i as usize] - n).length() < 1e-9);
        }
        if (n - up).length() < 1e-9 { top += 1 } else if n.y.abs() < 1e-9 { side += 1 }
    }
    assert!(top > 20 && side > 20);
}

/// a field written in whole steps reads back bit for bit, a part of it lies where it lay
#[test]
fn steps_and_parts() {
    let mut f = Heightfield::new(9, 7, 4.0, [-16.0, 8.0], 0).unwrap();
    for j in 0..7 {
        for i in 0..9 {
            f.set(i, j, ((i * i * 37 + j * 911) % 4001) as f64 * 0.001 - 1.5);
        }
    }
    let steps = f.to_steps(0.001);
    let mut g = Heightfield::new(9, 7, 4.0, [-16.0, 8.0], 0).unwrap();
    g.set_steps(0.001, &steps).unwrap();
    for (a, b) in f.heights().iter().zip(g.heights()) {
        assert!((a - b).abs() < 1e-6, "{a} {b}");
    }
    assert_eq!(g.to_steps(0.001), steps);
    let p = g.cut(2, 1, 6, 5).unwrap();
    assert_eq!((p.nx(), p.nz(), p.origin()), (5, 5, [-8.0, 12.0]));
    assert_eq!(p.surface(-3.0, 21.5).0, g.surface(-3.0, 21.5).0);
    assert!(g.set_steps(0.001, &steps[1..]).is_err() && g.cut(8, 0, 20, 3).is_err());
}

// tests of plan (docs/GAMECAD.md, GC3) with references computed by hand or by another way: a cross, a T (exact,
// a near miss, an overshoot), a Y at 30 degrees, a grid of 3 x 3 blocks, a ring road, a curved street, dead ends,
// a river with two bridges, nested rings (holes), bad input (zero length, duplicates, overlaps, ends on lines,
// far and huge coordinates, tiny widths, not numbers), invariants on random networks (areas add up, nothing
// overlaps, parcels inside their blocks, widths in range) and determinism (equal outputs, a checksum)

extern crate std;

use alloc::vec;
use alloc::vec::Vec;

use crate::plan::*;
use crate::region::{self, FillRule, Operand};

const PI: f64 = core::f64::consts::PI;

fn opts() -> Options {
    Options::default()
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn sq(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Pt> {
    vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
}

// the chords of an arc of radius r turning by `sweep` with chord tolerance tol (as plan draws it)
fn chords(r: f64, sweep: f64, tol: f64) -> usize {
    let x = (1.0 - tol / r).max(-1.0);
    let step = 2.0 * (1.0 - x * x).max(0.0).sqrt().atan2(x);
    ((sweep.abs() / step) as usize + 1).clamp(1, 256)
}

// the area of a sector of radius r drawn with chords (tolerance 0.05)
fn sector_area(r: f64, sweep: f64) -> f64 {
    let n = chords(r, sweep, 0.05) as f64;
    n * r * r * 0.5 * (sweep / n).sin()
}

// the area of a corner fillet of radius r between two edges meeting at angle theta: the kite minus the sector
// (drawn with chords)
fn fillet_area(r: f64, theta: f64) -> f64 {
    r * r / (theta * 0.5).tan() - sector_area(r, PI - theta)
}

// the area of the union of contour sets (each set filled non-zero)
fn union_area(sets: &[Vec<Vec<Pt>>]) -> f64 {
    let all: Vec<Vec<Pt>> = sets.iter().flatten().cloned().collect();
    region::area(&region::union(&[Operand::closed(all)], FillRule::NonZero).unwrap())
}

fn inter_area(a: &[Vec<Pt>], b: &[Vec<Pt>]) -> f64 {
    overlap_area(a, b).unwrap()
}

// the pieces do not overlap: the union's area is the sum of theirs
fn pieces_disjoint(s: &Streets) -> bool {
    let sets: Vec<Vec<Vec<Pt>>> = s.pieces.iter().map(|p| p.contours.clone()).collect();
    let sum: f64 = s.pieces.iter().map(|p| p.area).sum();
    close(union_area(&sets), sum, 1e-6 * (1.0 + sum))
}

// an independent street area: per edge the quads of its segments and a disc at each inner vertex (64 sides),
// all united; no junction logic (equals the street area with radius 0 and flat ends)
fn reference_area(net: &Network) -> f64 {
    let mut all: Vec<Vec<Pt>> = Vec::new();
    for e in &net.edges {
        let p = &e.points;
        for k in 0..p.len() - 1 {
            let (a, b) = (p[k], p[k + 1]);
            let l = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
            let n = [-(b[1] - a[1]) / l, (b[0] - a[0]) / l];
            let (ha, hb) = (e.widths[k] * 0.5, e.widths[k + 1] * 0.5);
            all.push(vec![
                [a[0] - n[0] * ha, a[1] - n[1] * ha],
                [b[0] - n[0] * hb, b[1] - n[1] * hb],
                [b[0] + n[0] * hb, b[1] + n[1] * hb],
                [a[0] + n[0] * ha, a[1] + n[1] * ha],
            ]);
            if k > 0 {
                let h = e.widths[k] * 0.5;
                all.push((0..256).map(|i| {
                    let t = 2.0 * PI * i as f64 / 256.0;
                    [a[0] + h * t.cos(), a[1] + h * t.sin()]
                }).collect());
            }
        }
    }
    // joints between two edges: a disc at the node
    for n in &net.nodes {
        if n.arms.len() == 2 {
            let e = &net.edges[n.arms[0].edge as usize];
            let h = if n.arms[0].out { e.widths[0] } else { e.widths[e.widths.len() - 1] } * 0.5;
            let a = n.point;
            all.push((0..256).map(|i| {
                let t = 2.0 * PI * i as f64 / 256.0;
                [a[0] + h * t.cos(), a[1] + h * t.sin()]
            }).collect());
        }
    }
    region::area(&region::union(&[Operand::closed(all)], FillRule::NonZero).unwrap())
}

fn build(lines: &[Line], o: &Options) -> (Network, Streets) {
    let net = Network::build(lines, o).unwrap();
    let st = net.streets().unwrap();
    (net, st)
}

// ---------------------------------------------------------------- a cross

#[test]
fn cross_of_two_streets() {
    let lines = [Line::new(vec![[-50.0, 0.0], [50.0, 0.0]], 8.0), Line::new(vec![[0.0, -50.0], [0.0, 50.0]], 8.0)];
    let (net, st) = build(&lines, &opts());
    assert_eq!(net.nodes.len(), 5);
    assert_eq!(net.edges.len(), 4);
    let c = net.nodes.iter().position(|n| n.point == [0.0, 0.0]).unwrap();
    assert_eq!(net.nodes[c].kind, NodeKind::Crossing);
    assert_eq!(net.nodes[c].arms.len(), 4);
    assert_eq!(net.nodes[c].lines, vec![0, 1]);
    // the arms counter-clockwise from east
    let dirs: Vec<Pt> = net.nodes[c]
        .arms
        .iter()
        .map(|a| {
            let e = &net.edges[a.edge as usize];
            if a.out { e.points[1] } else { e.points[e.points.len() - 2] }
        })
        .collect();
    assert_eq!(dirs, vec![[50.0, 0.0], [0.0, 50.0], [-50.0, 0.0], [0.0, -50.0]]);
    assert_eq!(net.dead_ends().len(), 4);
    assert!(net.faces.is_empty());
    // positions along the lines
    let e0 = &net.edges[0];
    assert_eq!((e0.line, e0.start, e0.end, e0.length), (0, 0.0, 50.0, 50.0));
    // radius 0: two strips 100 x 8 less their overlap
    assert!(close(st.area(), 1600.0 - 64.0, 1e-9), "{}", st.area());
    assert!(pieces_disjoint(&st));
    let j = st.piece_of(Owner::Node(c as u32)).unwrap();
    assert!(close(st.pieces[j].area, 64.0, 1e-9), "{}", st.pieces[j].area);
    // radius 4: four fillets of 90 degrees; the junction reaches h + r = 8 along each arm
    let lines4: Vec<Line> = lines.iter().map(|l| l.clone().with_radius(4.0)).collect();
    let (net4, st4) = build(&lines4, &opts());
    let fil = fillet_area(4.0, PI / 2.0);
    assert!(close(st4.area(), 1536.0 + 4.0 * fil, 1e-6), "{} {}", st4.area(), 1536.0 + 4.0 * fil);
    assert!(pieces_disjoint(&st4));
    let j = st4.piece_of(Owner::Node(c as u32)).unwrap();
    assert!(close(st4.pieces[j].area, 16.0 * 8.0 * 2.0 - 64.0 + 4.0 * fil, 1e-6), "{}", st4.pieces[j].area);
    for e in 0..4 {
        let p = st4.piece_of(Owner::Edge(e)).unwrap();
        assert!(close(st4.pieces[p].area, 42.0 * 8.0, 1e-6), "{}", st4.pieces[p].area);
    }
    // what the junction's edges face: four mouths and four fillets (of five chords each); the mouths lie at the
    // tangent points, so no straight side is left between them
    let f = &st4.pieces[j].facing;
    assert_eq!(f.len(), 1);
    let mouths = f[0].iter().filter(|x| matches!(x, Facing::Seam(Owner::Edge(_)))).count();
    let corners = f[0].iter().filter(|x| matches!(x, Facing::Corner { node, .. } if *node == c as u32)).count();
    assert_eq!(mouths, 4);
    assert_eq!(corners, 4 * chords(4.0, PI / 2.0, 0.05));
    assert_eq!(f[0].len(), mouths + corners);
    // blocks in a square region: four corners of land, each 46 x 46 less a fillet
    let region = vec![sq(-50.0, -50.0, 50.0, 50.0)];
    let b = st4.blocks(&net4, Some(&region)).unwrap();
    assert_eq!(b.blocks.len(), 4);
    for bl in &b.blocks {
        assert!(bl.outline && bl.face.is_none());
        assert!(close(bl.area, 46.0 * 46.0 - fil, 1e-6), "{}", bl.area);
    }
    // without a region there is no bounded face and so no block
    assert!(st4.blocks(&net4, None).unwrap().blocks.is_empty());
    // where a point is
    assert_eq!(st4.locate([0.0, 0.0]), Some(j));
    assert_eq!(st4.pieces[st4.locate([30.0, 1.0]).unwrap()].owner, Owner::Edge(1));
    assert_eq!(st4.locate([30.0, 10.0]), None);
}

// ---------------------------------------------------------------- a T: exact, a near miss, an overshoot

#[test]
fn t_junction_exact_near_and_over() {
    let main = Line::new(vec![[-50.0, 0.0], [50.0, 0.0]], 8.0);
    let mut areas = Vec::new();
    for (y, snapped) in [(0.0, false), (0.3, true), (-0.3, true)] {
        let branch = Line::new(vec![[0.0, y], [0.0, 50.0]], 6.0);
        let (net, st) = build(&[main.clone(), branch], &opts());
        assert_eq!(net.nodes.len(), 4, "{y}");
        assert_eq!(net.edges.len(), 3);
        let j = net.nodes.iter().position(|n| n.arms.len() == 3).unwrap();
        assert_eq!(net.nodes[j].kind, NodeKind::Junction);
        assert_eq!(net.nodes[j].point, [0.0, 0.0]);
        assert_eq!(net.issues.iter().any(|i| matches!(i, Issue::Snapped { line: 1, end: false, .. })), snapped);
        assert!(pieces_disjoint(&st));
        areas.push(st.area());
    }
    // 100 x 8 and 46 x 6 above it
    for a in &areas {
        assert!(close(*a, 800.0 + 46.0 * 6.0, 1e-6), "{a}");
    }
    // beyond the snap distance it stays apart: a dead end 0.8 m from the street
    let branch = Line::new(vec![[0.0, 4.8], [0.0, 50.0]], 6.0);
    let (net, _) = build(&[main.clone(), branch], &opts());
    assert_eq!(net.components().count, 2);
    // the T with radius: two fillets of 90 degrees, the junction reaching 3 + r along the main street
    let (net, st) = build(&[main.clone().with_radius(3.0), Line::new(vec![[0.0, 0.0], [0.0, 50.0]], 6.0).with_radius(3.0)], &opts());
    let fil = fillet_area(3.0, PI / 2.0);
    assert!(close(st.area(), 800.0 + 276.0 + 2.0 * fil, 1e-6), "{}", st.area());
    let j = net.nodes.iter().position(|n| n.arms.len() == 3).unwrap();
    let jp = &st.pieces[st.piece_of(Owner::Node(j as u32)).unwrap()];
    // the junction: 12 x 8 along the main street (tangents at 3 + 3), the branch from 4 to 4 + 3 = 7 (6 wide), two
    // fillets
    assert!(close(jp.area, 12.0 * 8.0 + 3.0 * 6.0 + 2.0 * fil, 1e-6), "{}", jp.area);
}

// ---------------------------------------------------------------- a Y at 30 degrees

#[test]
fn y_at_30_degrees() {
    let d = |deg: f64| [60.0 * (deg * PI / 180.0).cos(), 60.0 * (deg * PI / 180.0).sin()];
    let lines = [
        Line::new(vec![[0.0, -60.0], [0.0, 0.0]], 8.0).with_radius(3.0),
        Line::new(vec![[0.0, 0.0], d(75.0)], 8.0).with_radius(3.0),
        Line::new(vec![[0.0, 0.0], d(105.0)], 8.0).with_radius(3.0),
    ];
    let (net, st) = build(&lines, &opts());
    let j = net.nodes.iter().position(|n| n.arms.len() == 3).unwrap();
    assert_eq!(net.nodes[j].kind, NodeKind::Junction);
    assert!(pieces_disjoint(&st));
    // radius 0: the union of the strips, and the needle between the branches cut where the land is MIN_LAND_TIP
    // wide (a triangle with that base, its height MIN_LAND_TIP / 2 / tan 15); with the radius three fillets: 30,
    // 165 and 165 degrees
    let lines0: Vec<Line> = lines.iter().map(|l| l.clone().with_radius(0.0)).collect();
    let (net0, st0) = build(&lines0, &opts());
    let reference = reference_area(&net0);
    let tip = 0.5 * MIN_LAND_TIP * (0.5 * MIN_LAND_TIP / (PI / 12.0).tan());
    assert!(close(st0.area(), reference + tip, 1e-6), "{} {}", st0.area(), reference + tip);
    let fil = fillet_area(3.0, PI / 6.0) + 2.0 * fillet_area(3.0, 165.0 * PI / 180.0);
    assert!(close(st.area(), reference + fil, 1e-6), "{} {}", st.area(), reference + fil);
    assert!(!net.issues.iter().any(|i| matches!(i, Issue::RadiusReduced { .. })));
    // the acute fillet's tangent points: 7 / tan 15 + ... along both branches; the junction reaches them
    let jp = &st.pieces[st.piece_of(Owner::Node(j as u32)).unwrap()];
    let far = jp.contours[0].iter().map(|p| (p[0] * p[0] + p[1] * p[1]).sqrt()).fold(0.0, f64::max);
    let t = (7.0 + 7.0 * (PI / 6.0).cos()) / (PI / 6.0).sin();
    assert!(far > t && far < t + 5.0, "{far} {t}");
}

// ---------------------------------------------------------------- a grid of 3 x 3 blocks

fn grid_lines(r: f64) -> Vec<Line> {
    let mut lines = Vec::new();
    for i in 0..4 {
        let c = 50.0 * i as f64;
        lines.push(Line::new(vec![[-20.0, c], [170.0, c]], 8.0).with_radius(r));
        lines.push(Line::new(vec![[c, -20.0], [c, 170.0]], 8.0).with_radius(r));
    }
    lines
}

#[test]
fn grid_of_three_by_three_blocks() {
    let (net, st) = build(&grid_lines(3.0), &opts());
    assert_eq!(net.nodes.iter().filter(|n| n.kind == NodeKind::Crossing).count(), 16);
    assert_eq!(net.faces.len(), 9);
    assert!(net.faces.iter().all(|f| close(f.area, 2500.0, 1e-9) && f.holes.is_empty()));
    assert!(pieces_disjoint(&st));
    let fil = fillet_area(3.0, PI / 2.0);
    let b = st.blocks(&net, None).unwrap();
    assert_eq!(b.blocks.len(), 9);
    let mut faces: Vec<u32> = b.blocks.iter().map(|x| x.face.unwrap()).collect();
    faces.sort();
    assert_eq!(faces, (0..9).collect::<Vec<u32>>());
    for bl in &b.blocks {
        assert!(!bl.outline);
        assert_eq!(bl.contours.len(), 1);
        assert!(close(bl.area, 42.0 * 42.0 - 4.0 * fil, 1e-6), "{}", bl.area);
        // every boundary edge faces a street side or a corner
        assert!(bl.facing[0].iter().all(|f| matches!(f, Facing::Side { .. } | Facing::Corner { .. })));
        let po = ParcelOptions::default();
        let pr = parcels(bl, &po).unwrap();
        check_parcels(bl, &pr, &po);
        assert_eq!(pr.parcels.iter().filter(|p| p.corner).count(), 4);
        assert!(pr.parcels.iter().all(|p| !p.out_of_range));
        assert!(pr.rest.is_empty());
        // a corner parcel fronts two streets
        for p in pr.parcels.iter().filter(|p| p.corner) {
            let lines: Vec<u32> = p.fronts.iter().filter_map(|f| f.facing.line()).collect();
            assert!(lines.len() >= 2 && lines.iter().any(|&l| l != lines[0]), "{lines:?}");
        }
    }
    // the region of the lines: land outside the outer streets too, and the areas add up
    let region = vec![sq(-20.0, -20.0, 170.0, 170.0)];
    let b = st.blocks(&net, Some(&region)).unwrap();
    let street = inter_area(&st.outline().unwrap(), &region);
    let land: f64 = b.blocks.iter().map(|x| x.area).sum();
    assert!(close(street + land, 190.0 * 190.0, 1e-3), "{} {}", street + land, 190.0 * 190.0);
    assert_eq!(b.blocks.iter().filter(|x| x.outline).count(), 16);
}

// every parcel in its block, none overlapping another, the block covered, front widths in range, and no parcel a
// spike, a needle or a strip: at least min(3 m, min_width / 2) between facing edges, convex angles of at least
// PARCEL_MIN_ANGLE (20 degrees), at least min_width² / 4 in area (plan/parcels.rs, limits and defect)
fn check_parcels(block: &Block, pr: &Parcels, po: &ParcelOptions) {
    let lim = crate::plan::parcels::limits(po);
    let sum: f64 = pr.parcels.iter().map(|p| p.area).sum::<f64>() + pr.rest.iter().map(|r| area(r)).sum::<f64>();
    assert!(close(sum, block.area, 1e-6 * (1.0 + block.area)), "{} {}", sum, block.area);
    let mut sets: Vec<Vec<Vec<Pt>>> = pr.parcels.iter().map(|p| p.contours.clone()).collect();
    sets.extend(pr.rest.iter().cloned());
    assert!(close(union_area(&sets), sum, 1e-6 * (1.0 + sum)));
    for p in &pr.parcels {
        assert!(p.area > 0.0);
        assert_eq!(crate::plan::parcels::defect(&p.contours, &lim), None, "{:?}", p.contours);
        assert_eq!(p.contours.iter().filter(|c| crate::plan::util::ring_area(c) > 0.0).count(), 1);
        assert!(close(inter_area(&p.contours, &block.contours), p.area, 1e-6 * (1.0 + p.area)));
        assert!(!p.fronts.is_empty());
        // its fronts lie on its own boundary (no stretch a neighbour took), on front edges of the block
        let bb = crate::plan::util::bbox_of(&block.contours);
        let tol = 1e-5 * (1.0 + (bb[2] - bb[0]).max(bb[3] - bb[1]));
        let near = |q: Pt, cs: &[Vec<Pt>]| {
            cs.iter().flat_map(|c| (0..c.len()).map(move |i| crate::plan::util::seg_dist(q, c[i], c[(i + 1) % c.len()]).0)).fold(f64::MAX, f64::min)
        };
        for f in &p.fronts {
            assert!(f.facing.is_front());
            for w in f.points.windows(2) {
                let m = [(w[0][0] + w[1][0]) * 0.5, (w[0][1] + w[1][1]) * 0.5];
                assert!(near(m, &p.contours) <= tol && near(m, &block.contours) <= tol, "a front off its parcel: {m:?}");
            }
        }
        if !p.corner && !p.out_of_range {
            let w = p.front_length();
            assert!(w >= po.min_width - 1e-6 && w <= po.max_width + 1e-6, "{w}");
        }
    }
}

// ---------------------------------------------------------------- a ring road

#[test]
fn ring_road() {
    let ring: Vec<Pt> = (0..64)
        .map(|i| {
            let t = 2.0 * PI * i as f64 / 64.0;
            [100.0 * t.cos(), 100.0 * t.sin()]
        })
        .collect();
    let (net, st) = build(&[Line::new(ring, 10.0).ring()], &opts());
    assert_eq!(net.nodes.len(), 1);
    assert_eq!(net.nodes[0].kind, NodeKind::Joint);
    assert_eq!(net.edges.len(), 1);
    assert_eq!(net.faces.len(), 1);
    assert!(pieces_disjoint(&st));
    // the polygon's area between offsets: 64 quads plus the round joins outside (one chord each, the reference
    // with 256-gons: 64 x 12.5 (phi - sin phi) apart)
    let phi = 2.0 * PI / 64.0;
    let joins = 64.0 * (12.5 * phi - sector_area(5.0, phi));
    assert!(close(st.area(), reference_area(&net) - joins, 0.01), "{} {}", st.area(), reference_area(&net) - joins);
    let region = vec![sq(-150.0, -150.0, 150.0, 150.0)];
    let b = st.blocks(&net, Some(&region)).unwrap();
    assert_eq!(b.blocks.len(), 2);
    let inner = b.blocks.iter().find(|x| !x.outline).unwrap();
    assert_eq!(inner.face, Some(0));
    // the inner polygon: its apothem shrinks by 5
    let apothem = 100.0 * (PI / 64.0).cos() - 5.0;
    let expect = 64.0 * apothem * apothem * (PI / 64.0).tan();
    // (its corners are crossings of the quads' sides, on region's grid: within a step, 5e-7 m, each)
    assert!(close(inner.area, expect, 1e-3), "{} {}", inner.area, expect);
    let outer = b.blocks.iter().find(|x| x.outline).unwrap();
    assert_eq!(outer.contours.len(), 2);
    assert!(close(inner.area + outer.area + st.area(), 300.0 * 300.0, 1e-3));
    // the inner block's parcels: one cyclic front, widths all in range
    let po = ParcelOptions::default();
    let pr = parcels(inner, &po).unwrap();
    check_parcels(inner, &pr, &po);
    assert!(pr.parcels.iter().all(|p| !p.corner && !p.out_of_range));
    let perimeter = 64.0 * 2.0 * apothem * (PI / 64.0).tan();
    let total: f64 = pr.parcels.iter().map(|p| p.front_length()).sum();
    assert!(close(total, perimeter, 1e-6), "{total} {perimeter}");
    // the outer block's hole is the ring: its parcels face inward from outside the ring
    let pr = parcels(outer, &po).unwrap();
    check_parcels(outer, &pr, &po);
}

// ---------------------------------------------------------------- a curved street

#[test]
fn curved_street_crossed() {
    let arc: Vec<Pt> = (0..=24)
        .map(|i| {
            let t = PI / 2.0 * i as f64 / 24.0;
            [80.0 * t.cos(), 80.0 * t.sin()]
        })
        .collect();
    let diag = vec![[0.0, 0.0], [100.0, 100.0]];
    // radius 0: the same as the union of quads and discs
    let (net0, st0) = build(&[Line::new(arc.clone(), 8.0), Line::new(diag.clone(), 6.0)], &opts());
    assert!(pieces_disjoint(&st0));
    let c = net0.nodes.iter().position(|n| n.kind == NodeKind::Crossing).unwrap();
    assert!(close(net0.nodes[c].point[0], net0.nodes[c].point[1], 1e-6));
    let reference = reference_area(&net0);
    assert!(close(st0.area(), reference, 0.05), "{} {}", st0.area(), reference);
    // radius 3: four fillets of about 90 degrees, on arms of several segments
    let (net, st) = build(&[Line::new(arc, 8.0).with_radius(3.0), Line::new(diag, 6.0).with_radius(3.0)], &opts());
    assert!(pieces_disjoint(&st));
    let fil = 4.0 * fillet_area(3.0, PI / 2.0);
    assert!(close(st.area(), reference + fil, 1.0), "{} {}", st.area(), reference + fil);
    assert!(!net.issues.iter().any(|i| matches!(i, Issue::RadiusReduced { .. })), "{:?}", net.issues);
    // the blocks either side of the curve in a region
    let region = vec![sq(-10.0, -10.0, 110.0, 110.0)];
    let b = st.blocks(&net, Some(&region)).unwrap();
    let land: f64 = b.blocks.iter().map(|x| x.area).sum();
    assert!(close(land + inter_area(&st.outline().unwrap(), &region), 120.0 * 120.0, 1e-3));
    let po = ParcelOptions::default();
    for bl in &b.blocks {
        let pr = parcels(bl, &po).unwrap();
        check_parcels(bl, &pr, &po);
    }
}

// ---------------------------------------------------------------- dead ends

#[test]
fn dead_ends_square_and_round() {
    let lines = [Line::new(vec![[0.0, 0.0], [100.0, 0.0]], 8.0), Line::new(vec![[50.0, 0.0], [50.0, 40.0]], 6.0)];
    let (net, st) = build(&lines, &opts());
    let ends = net.dead_ends();
    assert_eq!(ends.len(), 3);
    assert!(ends.iter().any(|&n| net.nodes[n as usize].point == [50.0, 40.0]));
    let mut o = opts();
    o.round_ends = true;
    let (_, sr) = build(&lines, &o);
    let caps = 2.0 * sector_area(4.0, PI) + sector_area(3.0, PI);
    assert!(close(sr.area() - st.area(), caps, 1e-6), "{} {}", sr.area() - st.area(), caps);
    assert!(pieces_disjoint(&sr));
    let end = sr.pieces.iter().flat_map(|p| p.facing.iter().flatten()).filter(|f| matches!(f, Facing::End { .. })).count();
    assert!(end > 3);
}

// ---------------------------------------------------------------- a river with two bridges

#[test]
fn river_with_two_bridges() {
    let river = Network::build(&[Line::new(vec![[-150.0, 0.0], [0.0, 10.0], [150.0, 0.0]], 20.0)], &opts()).unwrap();
    let water = river.streets().unwrap().outline().unwrap();
    let water_body = vec![water.clone()];
    let a60 = 60.0 * PI / 180.0;
    let lines = [
        Line::new(vec![[-60.0, -80.0], [-60.0, 80.0]], 8.0),
        Line::new(vec![[60.0 - 80.0 * a60.cos(), -80.0 * a60.sin()], [60.0 + 80.0 * a60.cos(), 80.0 * a60.sin()]], 6.0),
    ];
    let (net, st) = build(&lines, &opts());
    let br = bridges(&net, &st, &water_body).unwrap();
    assert_eq!(br.len(), 2);
    // vertical through a river of slope 1/15: 20 sqrt(1 + 1/225)
    assert_eq!(br[0].line, 0);
    let s0 = 20.0 * (1.0 + 1.0 / 225.0f64).sqrt();
    assert!(close(br[0].span, s0, 1e-6), "{} {}", br[0].span, s0);
    assert!(close(br[0].width, 8.0, 1e-12));
    // oblique: 20 over the sine of the angle between street and river
    let rd = [15.0 / 226.0f64.sqrt(), -1.0 / 226.0f64.sqrt()];
    let s1 = 20.0 / (rd[0] * a60.sin() - rd[1] * a60.cos()).abs();
    assert_eq!(br[1].line, 1);
    assert!(close(br[1].span, s1, 1e-6), "{} {}", br[1].span, s1);
    // the deck: the street over the water, about span x width
    for b in &br {
        assert!(close(area(&b.deck), b.span * b.width, 0.05 * b.span * b.width), "{} {}", area(&b.deck), b.span * b.width);
        assert!(close(b.end - b.start, b.span, 1e-9));
    }
    // blocks in the land (the region without the water): none in the river, the banks are outline
    let reg = sq(-150.0, -80.0, 150.0, 80.0);
    let land: Vec<Vec<Pt>> = region::difference(&[Operand::closed(vec![reg]), Operand::closed(water.clone())], FillRule::NonZero)
        .unwrap()
        .into_iter()
        .map(|c| c.points)
        .collect();
    let b = st.blocks(&net, Some(&land)).unwrap();
    // the river parts the region, the vertical street each half (the oblique one ends short of the outline)
    assert_eq!(b.blocks.len(), 4);
    let po = ParcelOptions::default();
    for bl in &b.blocks {
        assert!(bl.outline);
        // (crossing points on region's grid, a few 1e-7 m off along the 300 m banks)
        assert!(inter_area(&bl.contours, &water) < 1e-3, "{}", inter_area(&bl.contours, &water));
        let pr = parcels(bl, &po).unwrap();
        check_parcels(bl, &pr, &po);
        for p in &pr.parcels {
            assert!(inter_area(&p.contours, &water) < 1e-3);
        }
    }
}

// ---------------------------------------------------------------- nested rings: faces with holes

#[test]
fn nested_rings_and_holes() {
    let outer = Line::new(sq(0.0, 0.0, 200.0, 200.0), 8.0).ring();
    let inner = Line::new(sq(60.0, 60.0, 140.0, 140.0), 6.0).ring();
    let (net, st) = build(&[outer, inner], &opts());
    assert_eq!(net.components().count, 2);
    assert_eq!(net.faces.len(), 2);
    let big = net.faces.iter().position(|f| f.area > 30000.0).unwrap();
    assert_eq!(net.faces[big].holes.len(), 1);
    let b = st.blocks(&net, None).unwrap();
    assert_eq!(b.blocks.len(), 2);
    let ring = b.blocks.iter().find(|x| x.contours.len() == 2).unwrap();
    assert_eq!(ring.face, Some(big as u32));
    // 192^2 less the inner ring's outside: 80^2, four sides 80 x 3, four round corners of radius 3
    let expect = 192.0 * 192.0 - (6400.0 + 4.0 * 240.0 + 4.0 * sector_area(3.0, PI / 2.0));
    assert!(close(ring.area, expect, 1e-6), "{} {}", ring.area, expect);
    let po = ParcelOptions::default();
    let pr = parcels(ring, &po).unwrap();
    check_parcels(ring, &pr, &po);
    // parcels on the outer and on the inner street
    let lines: Vec<u32> = pr.parcels.iter().flat_map(|p| p.fronts.iter().filter_map(|f| f.facing.line())).collect();
    assert!(lines.contains(&0) && lines.contains(&1));
}

// ---------------------------------------------------------------- tiny and covered faces, deep plots

// three streets round a triangle of side `a` (equilateral), each 30 m longer at both ends
fn triangle(a: f64) -> Vec<Line> {
    let p = [[0.0, 0.0], [a, 0.0], [a * 0.5, a * 0.75f64.sqrt()]];
    (0..3)
        .map(|i| {
            let (u, v) = (p[i], p[(i + 1) % 3]);
            let d = [(v[0] - u[0]) / a, (v[1] - u[1]) / a];
            Line::new(vec![[u[0] - 30.0 * d[0], u[1] - 30.0 * d[1]], [v[0] + 30.0 * d[0], v[1] + 30.0 * d[1]]], 8.0)
        })
        .collect()
}

#[test]
fn tiny_and_covered_faces() {
    // side 10: the inradius (2.9 m) is less than the half-width, the streets cover the face
    let (net, st) = build(&triangle(10.0), &opts());
    assert_eq!(net.faces.len(), 1);
    let b = st.blocks(&net, None).unwrap();
    assert!(b.blocks.is_empty());
    assert_eq!(b.issues, vec![Issue::CoveredFace { face: 0 }]);
    // side 20: a triangle of land with inradius 20 / (2 sqrt 3) - 4 = 1.77 m, about 16 m², under min_area 20
    let o = Options { min_area: 20.0, ..opts() };
    let (net, st) = build(&triangle(20.0), &o);
    let b = st.blocks(&net, None).unwrap();
    assert!(b.blocks.is_empty());
    let r = 20.0 / (2.0 * 3.0f64.sqrt()) - 4.0;
    let expect = 3.0 * 3.0f64.sqrt() * r * r;
    assert!(matches!(b.issues[..], [Issue::TinyBlock { area, .. }] if close(area, expect, 1e-6)), "{:?} {}", b.issues, expect);
    // with the default min_area of 1 m² it is a block, and its face is not covered
    let (net, st) = build(&triangle(20.0), &opts());
    let b = st.blocks(&net, None).unwrap();
    assert_eq!(b.blocks.len(), 1);
    assert!(b.issues.is_empty());
    assert_eq!(b.blocks[0].face, Some(0));
}

#[test]
fn deep_plots_and_yard_land() {
    // a block 200 x 100 between two long streets and two short ones
    let lines = vec![
        Line::new(vec![[-20.0, 0.0], [220.0, 0.0]], 8.0),
        Line::new(vec![[-20.0, 108.0], [220.0, 108.0]], 8.0),
        Line::new(vec![[0.0, -20.0], [0.0, 128.0]], 8.0),
        Line::new(vec![[200.0, -20.0], [200.0, 128.0]], 8.0),
    ];
    let (net, st) = build(&lines, &opts());
    let b = st.blocks(&net, None).unwrap();
    assert_eq!(b.blocks.len(), 1);
    let bl = &b.blocks[0];
    assert!(close(bl.area, 192.0 * 100.0, 1e-6));
    // to the middle: the long sides' parcels 50 m deep, no yard
    let deep = ParcelOptions { max_depth: f64::INFINITY, ..ParcelOptions::default() };
    let pr = parcels(bl, &deep).unwrap();
    check_parcels(bl, &pr, &deep);
    assert!(pr.rest.is_empty());
    let mid = pr.parcels.iter().filter(|p| !p.corner && p.fronts.iter().all(|f| f.facing.line() == Some(0))).collect::<Vec<_>>();
    assert!(mid.len() >= 8);
    for p in &mid {
        let top = p.contours[0].iter().map(|q| q[1]).fold(f64::NEG_INFINITY, f64::max);
        assert!(close(top, 54.0, 1e-6), "{top}");
    }
    // at most 30 m deep: the middle stays yard land, 40 m across less what the short sides' parcels take
    let shallow = ParcelOptions { max_depth: 30.0, ..ParcelOptions::default() };
    let pr = parcels(bl, &shallow).unwrap();
    check_parcels(bl, &pr, &shallow);
    let yard: f64 = pr.rest.iter().map(|r| area(r)).sum();
    assert!(yard > 40.0 * 100.0 && yard < 40.0 * 192.0, "{yard}");
    // the same seed, the same parcels; another seed, other widths
    assert_eq!(parcels(bl, &shallow).unwrap(), pr);
    let other = parcels(bl, &ParcelOptions { seed: 2, ..shallow }).unwrap();
    assert_ne!(other, pr);
}

// ---------------------------------------------------------------- bad input

#[test]
fn bad_input_left_out_or_repaired() {
    let good = Line::new(vec![[0.0, 0.0], [100.0, 0.0]], 8.0);
    let lines = [
        good.clone(),
        Line::new(vec![[5.0, 5.0], [5.0, 5.0], [5.0, 5.0]], 8.0),
        Line::new(vec![[0.0, 50.0], [f64::NAN, 50.0]], 8.0),
        Line::new(vec![[0.0, 60.0], [10.0, 60.0]], 0.001),
        Line::new(vec![[0.0, 70.0], [10.0, 70.0]], 8.0).with_widths(vec![1.0]),
        Line::new(vec![[0.0, 80.0], [10.0, 80.0]], 8.0).with_radius(-1.0),
        Line::new(vec![[0.0, 90.0], [10.0, 90.0]], f64::INFINITY),
    ];
    let net = Network::build(&lines, &opts()).unwrap();
    assert_eq!(net.edges.len(), 1);
    assert_eq!(net.edges[0].line, 0);
    assert!(net.issues.contains(&Issue::ZeroLength { line: 1 }));
    assert!(net.issues.contains(&Issue::BadLine { line: 2, why: Bad::Point }));
    assert!(net.issues.contains(&Issue::BadLine { line: 3, why: Bad::Width }));
    assert!(net.issues.contains(&Issue::BadLine { line: 4, why: Bad::Widths }));
    assert!(net.issues.contains(&Issue::BadLine { line: 5, why: Bad::Radius }));
    assert!(net.issues.contains(&Issue::BadLine { line: 6, why: Bad::Width }));
    assert!(net.issues.iter().all(|i| !i.message().is_empty()));
    // empty input
    let e = Network::build(&[], &opts()).unwrap();
    assert!(e.nodes.is_empty() && e.streets().unwrap().pieces.is_empty());
    assert!(e.streets().unwrap().blocks(&e, None).unwrap().blocks.is_empty());
    assert_eq!(e.distance([0.0, 0.0]), f64::INFINITY);
    // options that are not numbers
    let mut o = opts();
    o.tolerance = 0.0;
    assert!(Network::build(&[good.clone()], &o).is_err());
    // duplicate points and a line going back on itself
    let dup = Line::new(vec![[0.0, 0.0], [0.0, 0.0], [50.0, 0.0], [50.0, 0.0], [100.0, 0.0]], 8.0);
    let (net, st) = build(&[dup], &opts());
    assert_eq!(net.edges.len(), 1);
    assert_eq!(net.edges[0].points, vec![[0.0, 0.0], [50.0, 0.0], [100.0, 0.0]]);
    assert!(close(st.area(), 800.0, 1e-9));
    // the way back lies on the way there: one edge
    let back = Line::new(vec![[0.0, 0.0], [100.0, 0.0], [40.0, 0.0]], 8.0);
    let (net, st) = build(&[back], &opts());
    assert!(close(st.area(), 800.0, 1e-6), "{}", st.area());
    assert_eq!(net.edges.len(), 1);
    assert_eq!(net.edges[0].points, vec![[0.0, 0.0], [40.0, 0.0], [100.0, 0.0]]);
}

#[test]
fn overlapping_lines_and_ends_on_lines() {
    // two lines lying on each other from 40 to 60
    let a = Line::new(vec![[0.0, 0.0], [60.0, 0.0]], 8.0);
    let b = Line::new(vec![[40.0, 0.0], [100.0, 0.0]], 8.0);
    let (net, st) = build(&[a, b], &opts());
    assert!(net.issues.iter().any(|i| matches!(i, Issue::Overlap { lines: [0, 1], .. })));
    let len: f64 = net.edges.iter().map(|e| e.length).sum();
    assert!(close(len, 100.0, 1e-9));
    assert!(close(st.area(), 800.0, 1e-6), "{}", st.area());
    assert!(pieces_disjoint(&st));
    // a line ending exactly on another's vertex, one ending exactly in the middle of a segment, one ending
    // exactly on a slanted segment (a point the foot's arithmetic does not reach exactly)
    let lines = [
        Line::new(vec![[0.0, 0.0], [30.0, 0.0], [100.0, 0.0]], 8.0),
        Line::new(vec![[30.0, 0.0], [30.0, 40.0]], 6.0),
        Line::new(vec![[70.0, -40.0], [70.0, 0.0]], 6.0),
    ];
    let slant = [Line::new(vec![[0.0, 0.0], [90.0, 30.0]], 8.0), Line::new(vec![[30.0, 10.0], [20.0, 60.0]], 6.0)];
    let net = Network::build(&slant, &opts()).unwrap();
    assert!(net.issues.is_empty(), "{:?}", net.issues);
    assert_eq!(net.nodes.iter().filter(|n| n.kind == NodeKind::Junction).count(), 1);
    let (net, st) = build(&lines, &opts());
    assert_eq!(net.nodes.iter().filter(|n| n.kind == NodeKind::Junction).count(), 2);
    assert!(net.issues.iter().all(|i| !matches!(i, Issue::Snapped { .. })));
    assert!(close(st.area(), 800.0 + 2.0 * 36.0 * 6.0, 1e-6), "{}", st.area());
    // three lines through one point
    let star: Vec<Line> = (0..3)
        .map(|i| {
            let t = PI * i as f64 / 3.0;
            Line::new(vec![[-50.0 * t.cos(), -50.0 * t.sin()], [50.0 * t.cos(), 50.0 * t.sin()]], 6.0).with_radius(2.0)
        })
        .collect();
    let (net, st) = build(&star, &opts());
    assert_eq!(net.nodes.iter().filter(|n| n.arms.len() == 6).count(), 1);
    assert!(pieces_disjoint(&st));
}

#[test]
fn far_huge_and_tiny() {
    let base = grid_lines(3.0);
    let (_, st) = build(&base, &opts());
    let a0 = st.area();
    // a few kilometres from the origin, and far away: the same areas
    for off in [[3000.0, -4000.0], [250_000.0, 5_000_000.0]] {
        let moved: Vec<Line> = base
            .iter()
            .map(|l| Line { points: l.points.iter().map(|p| [p[0] + off[0], p[1] + off[1]]).collect(), ..l.clone() })
            .collect();
        let (net, st) = build(&moved, &opts());
        assert_eq!(net.faces.len(), 9);
        assert!(close(st.area(), a0, 1e-4 * a0), "{off:?}: {} {}", st.area(), a0);
        let b = st.blocks(&net, None).unwrap();
        assert_eq!(b.blocks.len(), 9);
    }
    // a big plan: 3 km across
    let big: Vec<Line> = base
        .iter()
        .map(|l| Line { points: l.points.iter().map(|p| [p[0] * 15.0, p[1] * 15.0]).collect(), ..l.clone() })
        .collect();
    let (net, st) = build(&big, &opts());
    assert_eq!(st.blocks(&net, None).unwrap().blocks.len(), 9);
    // tiny widths: a 2 cm path
    let (net, st) = build(&[Line::new(vec![[0.0, 0.0], [10.0, 0.0]], 0.02), Line::new(vec![[5.0, -5.0], [5.0, 5.0]], 0.02)], &opts());
    assert_eq!(net.nodes.len(), 5);
    assert!(close(st.area(), 0.02 * 20.0 - 0.0004, 1e-9), "{}", st.area());
}

// ---------------------------------------------------------------- queries

#[test]
fn queries() {
    let lines = [Line::new(vec![[0.0, 0.0], [100.0, 0.0]], 8.0), Line::new(vec![[0.0, 50.0], [100.0, 50.0]], 8.0)];
    let (net, st) = build(&lines, &opts());
    let c = net.components();
    assert_eq!(c.count, 2);
    assert_eq!(c.of_edge, vec![0, 1]);
    let n = net.nearest([30.0, 20.0]).unwrap();
    assert_eq!((n.edge, n.line, n.point, n.distance, n.position), (0, 0, [30.0, 0.0], 20.0, 30.0));
    assert_eq!(net.distance([30.0, 40.0]), 10.0);
    assert_eq!(net.line_length(1), 100.0);
    let a = sq(0.0, 0.0, 10.0, 10.0);
    assert_eq!(locate(core::slice::from_ref(&a), [5.0, 5.0]), Location::Inside);
    assert_eq!(locate(core::slice::from_ref(&a), [10.0, 5.0]), Location::Boundary);
    assert_eq!(locate(core::slice::from_ref(&a), [10.0 + 1e-15, 5.0]), Location::Outside);
    // a square with a hole
    let ring = vec![sq(0.0, 0.0, 10.0, 10.0), vec![[3.0, 3.0], [3.0, 7.0], [7.0, 7.0], [7.0, 3.0]]];
    assert_eq!(locate(&ring, [5.0, 5.0]), Location::Outside);
    assert_eq!(locate(&ring, [1.0, 5.0]), Location::Inside);
    let b = vec![sq(13.0, 14.0, 20.0, 20.0)];
    assert_eq!(polygon_distance(core::slice::from_ref(&a), &b), 5.0);
    assert!(touches(core::slice::from_ref(&a), &[sq(10.0, 0.0, 20.0, 10.0)], 1e-9));
    assert!(close(overlap_area(core::slice::from_ref(&a), &[sq(5.0, 5.0, 20.0, 20.0)]).unwrap(), 25.0, 1e-12));
    // a parcel 4 m from the first street touches it, one 6 m away does not (tolerance 1 cm)
    let near = vec![sq(10.0, 4.0, 20.0, 14.0)];
    let far = vec![sq(10.0, 10.0, 20.0, 20.0)];
    let t = st.touching(&near, 0.01);
    assert_eq!(t.len(), 1);
    assert_eq!(st.pieces[t[0]].owner, Owner::Edge(0));
    assert!(st.touching(&far, 0.01).is_empty());
    assert_eq!(area(&ring), 100.0 - 16.0);
}

// ---------------------------------------------------------------- random networks

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * ((self.next() >> 11) as f64 / (1u64 << 53) as f64)
    }

    // lines across a 200 m square: straight, bent or curved; some ending near another
    fn network(&mut self) -> Vec<Line> {
        let n = 4 + (self.next() % 7) as usize;
        let mut lines = Vec::new();
        for _ in 0..n {
            let k = 2 + (self.next() % 4) as usize;
            let mut pts = Vec::new();
            let (mut x, mut y) = (self.range(0.0, 200.0), self.range(0.0, 200.0));
            let mut dir = self.range(0.0, 2.0 * PI);
            for _ in 0..k {
                pts.push([x, y]);
                let l = self.range(20.0, 90.0);
                x += l * dir.cos();
                y += l * dir.sin();
                dir += self.range(-0.6, 0.6);
            }
            pts.push([x, y]);
            let w = self.range(3.0, 10.0);
            let mut line = Line::new(pts, w).with_radius(self.range(0.0, 5.0));
            if self.next() % 4 == 0 {
                let m = line.points.len();
                line.widths = (0..m).map(|_| self.range(3.0, 10.0)).collect();
            }
            lines.push(line);
        }
        lines
    }
}

#[test]
fn random_networks_invariants() {
    let mut r = Rng(0x5EED_1912);
    let region = vec![sq(-20.0, -20.0, 220.0, 220.0)];
    let po = ParcelOptions::default();
    let (mut parcels_checked, mut out_of_range, mut mended) = (0usize, 0usize, 0usize);
    let lim = crate::plan::parcels::limits(&po);
    for round in 0..30 {
        let lines = r.network();
        let (net, st) = build(&lines, &opts());
        assert!(pieces_disjoint(&st), "round {round}");
        let b = st.blocks(&net, Some(&region)).unwrap();
        let street = inter_area(&st.outline().unwrap(), &region);
        let land: f64 = b.blocks.iter().map(|x| x.area).sum();
        let tiny: f64 = b.issues.iter().map(|i| if let Issue::TinyBlock { area, .. } = i { *area } else { 0.0 }).sum();
        assert!(close(street + land + tiny, 240.0 * 240.0, 0.05), "round {round}: {}", street + land + tiny - 57600.0);
        // blocks do not overlap streets
        let mut sets: Vec<Vec<Vec<Pt>>> = b.blocks.iter().map(|x| x.contours.clone()).collect();
        sets.push(st.outline().unwrap());
        let whole = union_area(&sets);
        let sa = union_area(&[st.outline().unwrap()]);
        assert!(close(whole, sa + land, 0.05), "round {round}: {} {}", whole, sa + land);
        for bl in &b.blocks {
            let pr = parcels(bl, &po).unwrap();
            check_parcels(bl, &pr, &po);
            parcels_checked += pr.parcels.len();
            out_of_range += pr.parcels.iter().filter(|p| p.out_of_range).count();
            // what the last cleanup mended
            let raw = crate::plan::parcels::parcels_with(bl, &po, false).unwrap();
            mended += raw.parcels.iter().filter(|p| crate::plan::parcels::defect(&p.contours, &lim).is_some()).count();
        }
        // the same input, the same output
        let (net2, st2) = build(&lines, &opts());
        assert!(net == net2 && st == st2, "round {round}");
    }
    std::println!("random networks: {parcels_checked} parcels, {out_of_range} out of range, {mended} mended by the cleanup");
    assert!(parcels_checked > 500, "{parcels_checked}");
    assert!(out_of_range * 10 < parcels_checked, "{out_of_range} of {parcels_checked}");
}

// ---------------------------------------------------------------- determinism

fn fnv(h: &mut u64, x: u64) {
    for b in x.to_le_bytes() {
        *h ^= b as u64;
        *h = h.wrapping_mul(0x0000_0100_0000_01B3);
    }
}

fn hash_contours(h: &mut u64, cs: &[Vec<Pt>]) {
    for c in cs {
        fnv(h, c.len() as u64);
        for p in c {
            fnv(h, p[0].to_bits());
            fnv(h, p[1].to_bits());
        }
    }
}

// a checksum over the network, street pieces, blocks and parcels of the grid, the ring and the river (the ring's
// points from geom's portable sin and cos, so that the input is the same on every target too)
pub(crate) fn checksum() -> u64 {
    let mut h = 0xCBF2_9CE4_8422_2325u64;
    let ring: Vec<Pt> = (0..48).map(|i| {
        let t = 2.0 * PI * i as f64 / 48.0;
        [75.0 + 120.0 * crate::math::cos(t), 75.0 + 120.0 * crate::math::sin(t)]
    }).collect();
    let mut lines = grid_lines(3.0);
    lines.push(Line::new(ring, 9.0).ring().with_radius(4.0));
    lines.push(Line::new(vec![[-100.0, 75.0], [25.0, 120.0], [260.0, 30.0]], 5.0).with_widths(vec![4.0, 6.0, 5.0]).with_radius(2.0));
    let (net, st) = build(&lines, &opts());
    for n in &net.nodes {
        fnv(&mut h, n.point[0].to_bits());
        fnv(&mut h, n.arms.len() as u64);
    }
    for e in &net.edges {
        hash_contours(&mut h, core::slice::from_ref(&e.points));
        fnv(&mut h, e.start.to_bits());
    }
    for p in &st.pieces {
        hash_contours(&mut h, &p.contours);
    }
    let b = st.blocks(&net, Some(&[sq(-150.0, -150.0, 300.0, 300.0)])).unwrap();
    for (i, bl) in b.blocks.iter().enumerate() {
        hash_contours(&mut h, &bl.contours);
        let po = ParcelOptions { seed: i as u64, ..ParcelOptions::default() };
        for p in parcels(bl, &po).unwrap().parcels {
            hash_contours(&mut h, &p.contours);
        }
    }
    h
}

// The checksum of the scene in checksum(): the same on every target (+ - * / and correctly rounded roots, the
// portable sin / cos / atan2, the topology on integers); checked on Windows x86-64 and on wasm32 (the scene built
// as a cdylib and run in Node, 2026-12-08).  It changes with any change to plan's results: then check
// the pictures and put the new value here (and in docs/GAMECAD.md, "Stand GC3").
const CHECKSUM: u64 = 0x5f18_1b97_80cb_36d6;

#[test]
fn deterministic() {
    let a = checksum();
    assert_eq!(a, checksum());
    assert_eq!(a, CHECKSUM, "plan checksum {a:#018x}");
}

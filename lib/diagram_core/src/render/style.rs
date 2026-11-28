// style -- the tables behind lines and fills (JD4): Visio's 24 colours, line patterns, fill
// patterns, and line ends drawn by JFDiagrammer itself
//
//   PALETTE[i]                      the colours of index 0 .. 23 (the document's Colors table
//                                   comes first)
//   dash(pattern) -> &[f64]         LinePattern 2 .. 23 in multiples of the line's weight
//   fill_pattern(p) -> FillKind     FillPattern 2 .. 24 as Visio draws them (hatches, dot
//                                   patterns as a tint), 25 .. 40 as the old two-colour gradients
//   arrow(kind, size, weight)       BeginArrow / EndArrow 1 .. 45 with the size 0 (very small)
//                                   .. 6 (colossal): JFDiagrammer's own line ends, pointing to
//                                   +x with the tip at the origin, and how far the line stops
//                                   short of the tip
//
// The tables are JFDiagrammer's own approximations of what the numbers mean (FEATURES.md
// FM-01 .. FM-03); no artwork is taken from Visio.  The line ends are drawn after a sheet of
// all 45 that a real Visio 16 drew (JD27 Visio check, 1 pt lines, size 4): each end is a few
// parts (barbs, triangles, circles, bars, crow's feet) measured in thirds and quarters of
// `arrow_length`; hollow parts keep the line out of them.

use alloc::vec::Vec;

use crate::geometry::{arc_cubics, atan2, sqrt, Path, Seg, Sub};

/// Visio's default colours 0 .. 23
pub const PALETTE: [u32; 24] = [
    0x000000, 0xFFFFFF, 0xFF0000, 0x00FF00, 0x0000FF, 0xFFFF00, 0xFF00FF, 0x00FFFF, 0x800000, 0x008000, 0x000080, 0x808000, 0x800080, 0x008080, 0xC0C0C0,
    0xE6E6E6, 0xCDCDCD, 0xB3B3B3, 0x9A9A9A, 0x808080, 0x666666, 0x4D4D4D, 0x333333, 0x1A1A1A,
];

/// a line pattern as lengths on and off in multiples of the line's weight (at least 1 pt);
/// None: solid (1, unknown numbers, the patterns of masters above 23)
pub fn dash(pattern: u32) -> Option<&'static [f64]> {
    Some(match pattern {
        2 => &[6.0, 3.0],
        3 => &[1.0, 2.0],
        4 => &[6.0, 3.0, 1.0, 3.0],
        5 => &[6.0, 3.0, 1.0, 3.0, 1.0, 3.0],
        6 => &[6.0, 3.0, 6.0, 3.0, 1.0, 3.0],
        7 => &[14.0, 3.0, 6.0, 3.0],
        8 => &[14.0, 3.0, 6.0, 3.0, 6.0, 3.0],
        9 => &[14.0, 6.0],
        10 => &[3.0, 1.5],
        11 => &[1.0, 1.0],
        12 => &[3.0, 1.5, 1.0, 1.5],
        13 => &[3.0, 1.5, 1.0, 1.5, 1.0, 1.5],
        14 => &[3.0, 1.5, 3.0, 1.5, 1.0, 1.5],
        15 => &[7.0, 1.5, 3.0, 1.5],
        16 => &[7.0, 1.5, 3.0, 1.5, 3.0, 1.5],
        17 => &[12.0, 6.0],
        18 => &[2.0, 6.0],
        19 => &[12.0, 6.0, 2.0, 6.0],
        20 => &[12.0, 6.0, 2.0, 6.0, 2.0, 6.0],
        21 => &[12.0, 6.0, 12.0, 6.0, 2.0, 6.0],
        22 => &[28.0, 6.0, 12.0, 6.0],
        23 => &[28.0, 6.0, 12.0, 6.0, 12.0, 6.0],
        _ => return None,
    })
}

/// what a FillPattern number draws
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FillKind {
    None,
    Solid,
    /// lines in the foreground colour over the background colour: up to two families (angle in
    /// degrees, spacing in inches)
    Hatch(&'static [(f64, f64)]),
    /// a dot pattern too fine to draw: the foreground's share (0 .. 1) mixed over the background
    Tint(f64),
    /// the old gradients from the foreground to the background colour
    Legacy(Legacy),
}

/// the old two-colour gradients (FillPattern 25 .. 40)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Legacy {
    /// along an angle (degrees, 0: left to right, 90: bottom to top), mirrored: background at
    /// both ends
    Linear(f64, bool),
    /// from a point of the box (fractions, 0..1) outwards
    Radial(f64, f64),
}

/// FillPattern 2 .. 24 as Visio draws them (JD26 Visio check: its SVG export holds each as an
/// 8 x 8 bitmap tiled every 6 pt, a pixel 1/96 inch): the line patterns as hatches with Visio's
/// directions and spacings (hatch lines are a pixel wide), the dot patterns as their share of the
/// foreground over the background; 25 .. 40 the old gradients (36 .. 39 from the corners)
pub fn fill_pattern(p: u32) -> FillKind {
    // spacings in inches: along the axes every 8, 4 or 2 pixels, across the diagonals the same
    // divided by the square root of 2
    const P8: f64 = 8.0 / 96.0;
    const P4: f64 = 4.0 / 96.0;
    const P2: f64 = 2.0 / 96.0;
    const D8: f64 = P8 * core::f64::consts::FRAC_1_SQRT_2;
    const D4: f64 = P4 * core::f64::consts::FRAC_1_SQRT_2;
    // two diagonal families covering half the area: 1 - (1 - w/s)^2 = 0.5
    const HALF: f64 = 1.0 / 96.0 / (1.0 - core::f64::consts::FRAC_1_SQRT_2);
    match p {
        0 => FillKind::None,
        1 => FillKind::Solid,
        2 => FillKind::Hatch(&[(45.0, D8)]),
        3 => FillKind::Hatch(&[(0.0, P8), (90.0, P8)]),
        4 => FillKind::Hatch(&[(45.0, D8), (135.0, D8)]),
        5 => FillKind::Hatch(&[(135.0, D8)]),
        6 => FillKind::Hatch(&[(0.0, P8)]),
        7 => FillKind::Hatch(&[(90.0, P8)]),
        8 => FillKind::Tint(0.75),
        9 => FillKind::Tint(0.5),
        10 => FillKind::Tint(0.25),
        11 => FillKind::Tint(0.125),
        12 => FillKind::Tint(0.0625),
        13 => FillKind::Hatch(&[(0.0, P2)]),
        14 => FillKind::Hatch(&[(90.0, P2)]),
        15 => FillKind::Hatch(&[(135.0, P2)]),
        16 => FillKind::Hatch(&[(45.0, P2)]),
        17 => FillKind::Hatch(&[(45.0, HALF), (135.0, HALF)]),
        18 => FillKind::Hatch(&[(45.0, P2), (135.0, P2)]),
        19 => FillKind::Hatch(&[(0.0, P4)]),
        20 => FillKind::Hatch(&[(90.0, P4)]),
        21 => FillKind::Hatch(&[(135.0, D4)]),
        22 => FillKind::Hatch(&[(45.0, D4)]),
        23 => FillKind::Hatch(&[(0.0, P4), (90.0, P4)]),
        24 => FillKind::Hatch(&[(45.0, D4), (135.0, D4)]),
        25 => FillKind::Legacy(Legacy::Linear(0.0, false)),
        26 => FillKind::Legacy(Legacy::Linear(0.0, true)),
        27 => FillKind::Legacy(Legacy::Linear(180.0, false)),
        28 => FillKind::Legacy(Legacy::Linear(270.0, false)),
        29 => FillKind::Legacy(Legacy::Linear(90.0, true)),
        30 => FillKind::Legacy(Legacy::Linear(90.0, false)),
        31 | 36 => FillKind::Legacy(Legacy::Radial(0.0, 1.0)),
        32 | 37 => FillKind::Legacy(Legacy::Radial(1.0, 1.0)),
        33 | 38 => FillKind::Legacy(Legacy::Radial(0.0, 0.0)),
        34 | 39 => FillKind::Legacy(Legacy::Radial(1.0, 0.0)),
        35 | 40 => FillKind::Legacy(Legacy::Radial(0.5, 0.5)),
        _ => FillKind::Solid,
    }
}

/// a line end in its own space: the tip at the origin, the line coming in from -x
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Arrow {
    /// filled in the line's colour
    pub fill: Path,
    /// stroked with the line's style
    pub stroke: Path,
    /// how far the line stops short of the tip
    pub setback: f64,
}

/// a third and a quarter of a line end's length (`arrow_length`): Visio's ends are built on them
const T: f64 = 1.0 / 3.0;
const Q: f64 = 0.25;
/// two thirds: the middle length of barbs and triangles
const T2: f64 = 2.0 * T;
/// the square root of 5: the corners of a triangle two thirds long and a third wide lie that
/// many thirds from its tip
const SQRT5: f64 = 2.236_067_977_499_79;
/// where a back bent in crosses the line, in lengths before the tip
const NOTCH: f64 = (4.0 - SQRT5) * T;
/// half the width (in lengths) of the triangle drawn for numbers above 45: half angle 22 degrees
const TAN22: f64 = 0.404_026_225_835_156_8;

/// the back of a triangle
#[derive(Clone, Copy, PartialEq, Debug)]
enum Back {
    Straight,
    /// bent in: an arc through the corners about the tip mirrored in the back
    Concave,
    /// bent out: an arc through the corners about the tip
    Convex,
}

/// a part of a line end; places and sizes in lengths of the end, a place is the x of the part
/// (0 the end of the line, negative towards the line)
#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    /// two straight barbs a third out from the line: the tip's x, the length
    Open(f64, f64),
    /// two barbs two thirds long and a third out, bent so that they touch the line at the tip
    Curved,
    /// a triangle: the tip's x, the length, half the width, filled, the back
    Tri(f64, f64, f64, bool, Back),
    /// the bent barbs closed by a back bent in, filled
    Dart(bool),
    /// a slash two thirds wide and high with its middle at x, rising ("/") or falling ("\")
    Slash(f64, bool),
    /// a circle half a length wide with its middle at x, filled
    Circle(f64, bool),
    /// a filled circle a little larger (0.27 of the length round) with its middle at x: Visio's
    /// dot behind bars
    Dot(f64),
    /// a square half a length wide round the end, filled
    Square(bool),
    /// a hollow diamond a length and a half long and three quarters wide, its tip at x
    Diamond(f64),
    /// a bar half a length long across the line at x
    Bar(f64),
    /// a crow's foot: the toes half a length apart on the end, the heel half a length before it
    Crow,
    /// the line itself from x to the end (where a hollow part before it keeps the line away)
    Stem(f64),
}

/// a line end: its parts and how far the line stops short of the tip (in lengths)
struct End {
    parts: &'static [Part],
    setback: f64,
}

fn end(parts: &'static [Part], setback: f64) -> End {
    End { parts, setback }
}

/// what BeginArrow / EndArrow `kind` draws (as a real Visio 16 drew them, JD27); None: no end
fn family(kind: u32) -> Option<End> {
    use Back::*;
    use Part::*;
    Some(match kind {
        0 => return None,
        // barbs and triangles a third out from the line, a third, two or three thirds long
        1 => end(&[Open(0.0, T)], 0.0),
        2 => end(&[Tri(0.0, T, T, true, Straight)], T),
        3 => end(&[Open(0.0, T2)], 0.0),
        4 => end(&[Tri(0.0, T2, T, true, Straight)], T2),
        5 => end(&[Tri(0.0, T2, T, true, Concave)], NOTCH),
        6 => end(&[Tri(0.0, T2, T, true, Convex)], T2),
        7 => end(&[Curved], 0.0),
        8 => end(&[Dart(true)], NOTCH),
        9 => end(&[Slash(0.0, true)], 0.0),
        10 => end(&[Circle(0.0, true)], Q),
        11 => end(&[Square(true)], Q),
        12 => end(&[Open(0.0, 1.0)], 0.0),
        13 => end(&[Tri(0.0, 1.0, T, true, Straight)], 1.0),
        14 => end(&[Tri(0.0, 1.0, T, false, Straight)], 1.0),
        15 => end(&[Tri(0.0, T, T, false, Straight)], T),
        16 => end(&[Tri(0.0, T2, T, false, Straight)], T2),
        17 => end(&[Tri(0.0, T2, T, false, Concave)], NOTCH),
        18 => end(&[Tri(0.0, T2, T, false, Convex)], SQRT5 * T),
        19 => end(&[Dart(false)], NOTCH),
        20 => end(&[Circle(0.0, false)], Q),
        21 => end(&[Square(false)], Q),
        22 => end(&[Diamond(0.0)], 1.5),
        23 => end(&[Slash(-T2, false)], 0.0),
        // the ends of entity relationship diagrams on quarters: bars a quarter apart, crow's
        // feet, circles; the line runs on to the end unless a hollow part is in the way
        24 => end(&[Bar(-2.0 * Q)], 0.0),
        25 => end(&[Bar(-3.0 * Q), Bar(-2.0 * Q)], 0.0),
        26 => end(&[Bar(-4.0 * Q), Bar(-3.0 * Q), Bar(-2.0 * Q)], 0.0),
        27 => end(&[Crow], 0.0),
        28 => end(&[Bar(-3.0 * Q), Crow], 0.0),
        29 => end(&[Circle(-3.0 * Q, false), Crow, Stem(-2.0 * Q)], 1.0),
        30 => end(&[Circle(-3.0 * Q, false), Stem(-2.0 * Q), Bar(-Q)], 1.0),
        31 => end(&[Bar(-3.0 * Q), Circle(-Q, false)], 2.0 * Q),
        32 => end(&[Bar(-4.0 * Q), Bar(-3.0 * Q), Circle(-Q, false)], 2.0 * Q),
        33 => end(&[Bar(-5.0 * Q), Bar(-4.0 * Q), Bar(-3.0 * Q), Circle(-Q, false)], 2.0 * Q),
        34 => end(&[Diamond(-2.0 * Q), Circle(-Q, false)], 2.0),
        35 => end(&[Bar(-3.0 * Q), Dot(-Q)], 2.0 * Q),
        36 => end(&[Bar(-4.0 * Q), Bar(-3.0 * Q), Dot(-Q)], 2.0 * Q),
        37 => end(&[Bar(-5.0 * Q), Bar(-4.0 * Q), Bar(-3.0 * Q), Dot(-Q)], 2.0 * Q),
        38 => end(&[Diamond(-2.0 * Q), Circle(-Q, true)], 2.0),
        // two heads one behind the other, bars before barbs
        39 => end(&[Tri(-T2, T2, T, true, Straight), Tri(0.0, T2, T, true, Straight)], 2.0 * T2),
        40 => end(&[Tri(-T2, T2, T, false, Straight), Tri(0.0, T2, T, false, Straight)], 2.0 * T2),
        41 => end(&[Circle(-Q, false)], 2.0 * Q),
        42 => end(&[Circle(-Q, true)], 2.0 * Q),
        43 => end(&[Open(-T2, T2), Open(0.0, T2)], 0.0),
        44 => end(&[Bar(-1.0), Open(0.0, T2)], 0.0),
        45 => end(&[Bar(-5.0 * T), Open(-T2, T2), Open(0.0, T2)], 0.0),
        // a master's own ends: a filled triangle
        _ => end(&[Tri(0.0, 1.0, TAN22, true, Straight)], 1.0),
    })
}

/// how long a line end of `size` (0 .. 6) is on a line of `weight` inches
pub fn arrow_length(size: u32, weight: f64) -> f64 {
    const K: [f64; 7] = [0.45, 0.7, 1.0, 1.35, 1.8, 2.6, 4.0];
    K[(size as usize).min(6)] * (0.075 + 3.0 * weight.max(0.0))
}

/// the line end `kind` (1 .. 45) of `size` on a line of `weight` inches
pub fn arrow(kind: u32, size: u32, weight: f64) -> Option<Arrow> {
    let e = family(kind)?;
    let l = arrow_length(size, weight);
    let mut a = Arrow { setback: e.setback * l, ..Arrow::default() };
    for p in e.parts {
        part(&mut a, *p, l);
    }
    Some(a)
}

/// one part of a line end `l` long
fn part(a: &mut Arrow, p: Part, l: f64) {
    let (t, q) = (l * T, l * Q);
    match p {
        Part::Open(at, len) => {
            let (x, b) = (at * l, (at - len) * l);
            a.stroke.subs.push(poly(&[[b, t], [x, 0.0], [b, -t]], false));
        }
        Part::Curved => {
            // arcs through the barbs' ends that touch the line at the tip: their middles lie
            // 2.5 thirds off the line
            for s in [1.0, -1.0] {
                let mut sub = from([-2.0 * t, s * t]);
                arc_to(&mut sub, [0.0, s * 2.5 * t], [0.0, 0.0]);
                a.stroke.subs.push(sub);
            }
        }
        Part::Tri(at, len, half, filled, back) => {
            let (x, b, w) = (at * l, (at - len) * l, half * l);
            let mut sub = from([x, 0.0]);
            sub.segs.push(Seg::Line([b, w]));
            match back {
                Back::Straight => sub.segs.push(Seg::Line([b, -w])),
                Back::Concave => arc_to(&mut sub, [2.0 * b - x, 0.0], [b, -w]),
                Back::Convex => arc_to(&mut sub, [x, 0.0], [b, -w]),
            }
            sub.segs.push(Seg::Line([x, 0.0]));
            sub.closed = true;
            put(a, sub, filled);
        }
        Part::Dart(filled) => {
            let mut sub = from([0.0, 0.0]);
            arc_to(&mut sub, [0.0, 2.5 * t], [-2.0 * t, t]);
            arc_to(&mut sub, [-4.0 * t, 0.0], [-2.0 * t, -t]);
            arc_to(&mut sub, [0.0, -2.5 * t], [0.0, 0.0]);
            sub.closed = true;
            put(a, sub, filled);
        }
        Part::Slash(at, rising) => {
            let (x, s) = (at * l, if rising { t } else { -t });
            a.stroke.subs.push(poly(&[[x - t, -s], [x + t, s]], false));
        }
        Part::Circle(at, filled) => put(a, circle([at * l, 0.0], q), filled),
        Part::Dot(at) => a.fill.subs.push(circle([at * l, 0.0], 0.27 * l)),
        Part::Square(filled) => put(a, poly(&[[q, q], [-q, q], [-q, -q], [q, -q]], true), filled),
        Part::Diamond(at) => {
            let (x, w) = (at * l, 1.5 * q);
            a.stroke.subs.push(poly(&[[x, 0.0], [x - 0.75 * l, w], [x - 1.5 * l, 0.0], [x - 0.75 * l, -w]], true));
        }
        Part::Bar(at) => a.stroke.subs.push(poly(&[[at * l, q], [at * l, -q]], false)),
        Part::Crow => a.stroke.subs.push(poly(&[[0.0, q], [-2.0 * q, 0.0], [0.0, -q]], false)),
        Part::Stem(at) => a.stroke.subs.push(poly(&[[at * l, 0.0], [0.0, 0.0]], false)),
    }
}

fn put(a: &mut Arrow, sub: Sub, filled: bool) {
    if filled {
        a.fill.subs.push(sub);
    } else {
        a.stroke.subs.push(sub);
    }
}

fn from(p: [f64; 2]) -> Sub {
    Sub { start: p, segs: Vec::new(), closed: false }
}

/// the arc about `c` from the sub-path's end to `to` (as far from `c`), the short way round
fn arc_to(sub: &mut Sub, c: [f64; 2], to: [f64; 2]) {
    use core::f64::consts::{PI, TAU};
    let p = sub.end();
    let (dx, dy) = (p[0] - c[0], p[1] - c[1]);
    let a0 = atan2(dy, dx);
    let mut sweep = atan2(to[1] - c[1], to[0] - c[0]) - a0;
    if sweep > PI {
        sweep -= TAU;
    } else if sweep < -PI {
        sweep += TAU;
    }
    arc_cubics(c, sqrt(dx * dx + dy * dy), a0, sweep, &mut sub.segs);
    // end on the point itself, not on its rounded copy (arc_cubics adds at least one curve)
    if let Some(Seg::Cubic(_, _, e)) = sub.segs.last_mut() {
        *e = to;
    }
}

fn poly(pts: &[[f64; 2]], closed: bool) -> Sub {
    let mut segs: Vec<Seg> = pts[1..].iter().map(|p| Seg::Line(*p)).collect();
    if closed {
        segs.push(Seg::Line(pts[0]));
    }
    Sub { start: pts[0], segs, closed }
}

fn circle(c: [f64; 2], r: f64) -> Sub {
    let mut segs = Vec::new();
    arc_cubics(c, r, 0.0, core::f64::consts::TAU, &mut segs);
    Sub { start: [c[0] + r, c[1]], segs, closed: true }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_arrow_has_a_shape() {
        for k in 1..=45 {
            let a = arrow(k, 2, 0.01).unwrap();
            assert!(!(a.fill.is_empty() && a.stroke.is_empty()), "{k}");
            assert!(a.setback >= 0.0 && a.setback < 1.0, "{k}");
        }
        assert!(arrow(0, 2, 0.01).is_none());
        assert!(arrow_length(6, 0.01) > arrow_length(0, 0.01) * 5.0);
    }

    #[test]
    fn line_ends_as_visio_draws_them() {
        // (JD27 Visio check) a few ends of the sheet Visio 16 drew, 1 pt lines of size 4
        let w = 1.0 / 72.0;
        let l = arrow_length(4, w);
        let (t, q) = (l / 3.0, l / 4.0);
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        let box_is = |p: &Path, b: [f64; 4]| p.hull().is_some_and(|h| (0..4).all(|i| near(h[i], b[i])));
        let get = |k| arrow(k, 4, w).unwrap();
        // 22: a hollow diamond a length and a half long with its tip on the end, no line in it
        let a = get(22);
        assert!(a.fill.is_empty() && a.stroke.subs.len() == 1 && a.stroke.subs[0].closed);
        assert!(box_is(&a.stroke, [-1.5 * l, -0.375 * l, 0.0, 0.375 * l]) && near(a.setback, 1.5 * l));
        // 9: a slash "/" through the end, the line runs on to it
        let a = get(9);
        assert!(a.fill.is_empty() && near(a.setback, 0.0) && a.stroke.subs.len() == 1);
        let s = &a.stroke.subs[0];
        assert!(!s.closed && near(s.start[0], -t) && near(s.start[1], -t) && near(s.end()[0], t) && near(s.end()[1], t));
        // 23: a backslash two thirds before the end
        let s = &get(23).stroke.subs[0];
        assert!(near(s.start[0], -l) && s.start[1] > 0.0 && near(s.end()[0], -t) && s.end()[1] < 0.0);
        // 25: two bars a quarter apart, the last half a length before the end
        let a = get(25);
        let xs: Vec<f64> = a.stroke.subs.iter().map(|s| s.start[0]).collect();
        assert!(a.fill.is_empty() && near(a.setback, 0.0) && xs.len() == 2 && near(xs[0], -3.0 * q) && near(xs[1], -2.0 * q));
        assert!(box_is(&a.stroke, [-3.0 * q, -q, -2.0 * q, q]));
        // 20: a hollow circle round the end, the line stops at it; 10 the same filled
        let a = get(20);
        assert!(a.fill.is_empty() && a.stroke.subs.len() == 1 && box_is(&a.stroke, [-q, -q, q, q]) && near(a.setback, q));
        let a = get(10);
        assert!(a.stroke.is_empty() && box_is(&a.fill, [-q, -q, q, q]));
        // 41, 42: the circle touches the end
        assert!(box_is(&get(41).stroke, [-2.0 * q, -q, 0.0, q]) && box_is(&get(42).fill, [-2.0 * q, -q, 0.0, q]));
        // triangles and barbs a third out from the line, a third, two or three thirds long
        assert!(box_is(&get(2).fill, [-t, -t, 0.0, t]) && box_is(&get(4).fill, [-2.0 * t, -t, 0.0, t]) && box_is(&get(13).fill, [-l, -t, 0.0, t]));
        assert!(box_is(&get(15).stroke, [-t, -t, 0.0, t]) && near(get(15).setback, t) && near(get(1).setback, 0.0));
        assert!(box_is(&get(12).stroke, [-l, -t, 0.0, t]) && get(12).fill.is_empty());
        // 5 and 17: the back bent in, the line stops where it crosses; 6 and 18 bent out
        let notch = (4.0 - sqrt(5.0)) * t;
        assert!(near(get(5).setback, notch) && near(get(17).setback, notch) && near(get(18).setback, sqrt(5.0) * t));
        assert!(box_is(&get(5).fill, [-2.0 * t, -t, 0.0, t]));
        let b = get(18).stroke.hull().unwrap();
        assert!(b[0] < -2.0 * t - 1e-3 && near(b[2], 0.0));
        // 29: a hollow circle three quarters before the end, the crow's foot and the line in it
        let a = get(29);
        assert!(near(a.setback, l) && a.stroke.subs.len() == 3 && box_is(&a.stroke, [-l, -q, 0.0, q]));
        // 39: two filled triangles, 43 two open heads one behind the other
        assert!(get(39).fill.subs.len() == 2 && box_is(&get(39).fill, [-4.0 * t, -t, 0.0, t]) && near(get(39).setback, 4.0 * t));
        assert!(get(43).stroke.subs.len() == 2 && near(get(43).setback, 0.0));
        // above 45: the filled triangle of before
        let a = get(46);
        assert!(a.stroke.is_empty() && near(a.setback, l) && box_is(&a.fill, [-l, -l * TAN22, 0.0, l * TAN22]));
    }

    #[test]
    fn patterns() {
        assert!(dash(1).is_none() && dash(2).is_some() && dash(24).is_none());
        assert_eq!(fill_pattern(0), FillKind::None);
        assert!(matches!(fill_pattern(29), FillKind::Legacy(Legacy::Linear(_, true))));
        // Visio's bitmaps (JD26 Visio check): 6 horizontal, 7 vertical lines every 8 pixels, 4 the
        // diagonal cross, 10 a quarter of the pixels, 36 dark from the top left corner
        assert_eq!(fill_pattern(6), FillKind::Hatch(&[(0.0, 8.0 / 96.0)]));
        assert_eq!(fill_pattern(7), FillKind::Hatch(&[(90.0, 8.0 / 96.0)]));
        assert!(matches!(fill_pattern(4), FillKind::Hatch(f) if f.len() == 2 && f[0].0 == 45.0 && f[1].0 == 135.0));
        assert_eq!(fill_pattern(10), FillKind::Tint(0.25));
        assert_eq!(fill_pattern(36), FillKind::Legacy(Legacy::Radial(0.0, 1.0)));
        for p in 2..=24 {
            assert!(matches!(fill_pattern(p), FillKind::Hatch(_) | FillKind::Tint(_)), "{p}");
        }
    }
}

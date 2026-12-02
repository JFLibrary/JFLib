// style -- the tables behind lines and fills (JD4): Visio's 24 colours, line patterns, fill
// patterns, and line ends drawn by JFDiagrammer itself
//
//   PALETTE[i]                      the colours of index 0 .. 23 (the document's Colors table
//                                   comes first)
//   dash(pattern) -> &[f64]         LinePattern 2 .. 23 in multiples of the line's weight
//   fill_pattern(p) -> FillKind     FillPattern 2 .. 24 as Visio draws them (hatches, dot
//                                   patterns as a tint), 25 .. 40 as the old two-colour gradients
//   arrow(kind, size, weight)       BeginArrow / EndArrow 1 .. 45 with the size 0 (very small)
//                                   .. 6 (colossal), pointing to +x with the tip at the origin,
//                                   and how far the line stops short of the tip
//   arrow_unit / arrow_length       (JD29) the size of a line end
//
// Line patterns are JFDiagrammer's own approximations of what the numbers mean (FEATURES.md
// FM-01 .. FM-03).  Fill patterns (JD26) and line ends (JD29) follow what Visio's SVG export
// showed of each number (the geometry of a number is its meaning: bars and crow's feet of the
// database notations, UML's hollow triangle and diamond); no artwork is taken from Visio.

use alloc::vec::Vec;

use crate::geometry::{arc_cubics, Path, Seg, Sub};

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

// (JD29) Visio's line ends, measured: its SVG export of every BeginArrow / EndArrow 1 .. 45
// (Visio 16) defines each as a path in units of the end's size, the tip at 0 and the line coming
// in along +x; the marker scales it by u = A[size] + weight (points) and the line stops `setback`
// units short of the tip.  Here in the renderer's space (the line from -x): x negated.  The
// geometry is the meaning of the numbers (open, filled and hollow triangles, bars, crow's feet,
// circles, diamonds); 35 .. 38 are 31 .. 34 with the circle filled.  Where the export and
// Visio's own picture part (JD27's sheet of all 45, drawn again on merging) the picture wins:
// the export leaves 8 out, the picture shows 19 filled; it writes 42 as 10's circle round the
// end, the picture shows 41's touching it, filled.
const UNIT_PT: [f64; 7] = [1.44, 1.8, 2.52, 3.24, 3.96, 9.0, 18.0];

// a part of a line end in Visio's units (x along the line from the tip)
enum Part {
    /// a polyline, closed or not
    Poly(&'static [[f64; 2]], bool),
    /// a circle around (x, 0) with radius r
    Circle(f64, f64),
    /// a bar across the line at x, half length 0.75
    Bar(f64),
    /// a start point, then cubic pieces (c1, c2, end) and lines (one point), closed or not
    Curve([f64; 2], &'static [&'static [[f64; 2]]], bool),
}

const NOTCH: Part = Part::Curve([2.0, 1.0], &[&[[0.0, 0.0]], &[[1.98117, -0.993387]], &[[1.67173, -0.364515], [1.67301, 0.372641], [1.98465, 1.00043]]], true);
const ROUND: Part = Part::Curve([2.0, 1.0], &[&[[0.0, 0.0]], &[[2.01237, -1.00641]], &[[2.32921, -0.372876], [2.32921, 0.372869], [2.01238, 1.0064]]], true);
const CROW: Part = Part::Poly(&[[0.0, -0.75], [1.5, 0.0], [0.0, 0.75]], false);
const STEM: Part = Part::Poly(&[[1.5, 0.0], [0.0, 0.0]], false);
const DIAMOND: Part = Part::Poly(&[[1.5, 0.0], [3.75, -1.15], [6.0, 0.0], [3.75, 1.15]], true);
const SQUARE: Part = Part::Poly(&[[0.75, -0.75], [0.75, 0.75], [-0.75, 0.75], [-0.75, -0.75]], true);
const TWO_TRI: [Part; 2] = [Part::Poly(&[[0.0, 0.0], [2.0, -1.0], [2.0, 1.0]], true), Part::Poly(&[[2.0, 0.0], [4.0, -1.0], [4.0, 1.0]], true)];
const OPEN2: Part = Part::Poly(&[[2.0, -1.0], [0.0, 0.0], [2.0, 1.0]], false);
const OPEN2_BACK: Part = Part::Poly(&[[4.0, -1.0], [2.0, 0.0], [4.0, 1.0]], false);
const BARB7: Part = Part::Curve(
    [1.84309, -0.959456],
    &[&[[1.43792, -0.380801], [0.784503, -0.0260255], [0.078527, -0.00137091]], &[[0.0785229, 0.00137043]], &[[0.784499, 0.0260231], [1.43791, 0.380798], [1.84309, 0.959452]]],
    false,
);
const BARB19_START: [f64; 2] = [1.95144, 1.125];
const BARB19_PIECES: &[&[[f64; 2]]] = &[
    &[[1.55653, 0.440984], [1.54919, -0.400016], [1.93211, -1.09082]],
    &[[1.92863, -1.09117]],
    &[[1.52903, -0.426131], [0.815005, -0.0138845], [0.0392708, -0.000343084]],
    &[[0.0392666, 0.000342369]],
    &[[0.815001, 0.0138824], [1.52903, 0.426127], [1.92863, 1.09116]],
];
const BARB19: Part = Part::Curve(BARB19_START, BARB19_PIECES, false);
// 8: the bent barbs of 19 closed and filled
const DART: Part = Part::Curve(BARB19_START, BARB19_PIECES, true);

// (parts, filled, setback in units)
fn shape(kind: u32) -> Option<(&'static [Part], bool, f64)> {
    use Part::*;
    Some(match kind {
        1 => (&[Poly(&[[1.0, -1.0], [0.0, 0.0], [1.0, 1.0]], false)], false, 0.0),
        2 => (&[Poly(&[[1.0, 1.0], [0.0, 0.0], [1.0, -1.0]], true)], true, 1.0),
        3 => (&[Poly(&[[2.0, 1.0], [0.0, 0.0], [2.0, -1.0]], false)], false, 0.0),
        4 => (&[Poly(&[[2.0, 1.0], [0.0, 0.0], [2.0, -1.0]], true)], true, 2.0),
        5 => (&[NOTCH], true, 1.75),
        6 => (&[ROUND], true, 2.25),
        7 => (&[BARB7], false, 0.0),
        8 => (&[DART], true, 1.65),
        9 => (&[Poly(&[[1.0, -1.0], [-1.0, 1.0]], false)], false, 0.0),
        10 => (&[Circle(0.0, 0.75)], true, 0.75),
        11 => (&[SQUARE], true, 0.75),
        12 => (&[Poly(&[[3.0, 1.0], [0.0, 0.0], [3.0, -1.0]], false)], false, 0.0),
        13 => (&[Poly(&[[3.0, 1.0], [0.0, 0.0], [3.0, -1.0]], true)], true, 3.0),
        14 => (&[Poly(&[[3.0, -1.0], [0.0, 0.0], [3.0, 1.0]], true)], false, 3.0),
        15 => (&[Poly(&[[1.0, -1.0], [0.0, 0.0], [1.0, 1.0]], true)], false, 1.0),
        16 => (&[Poly(&[[0.0, 0.0], [2.0, -1.0], [2.0, 1.0]], true)], false, 2.0),
        17 => (&[NOTCH], false, 1.75),
        18 => (&[ROUND], false, 2.25),
        19 => (&[BARB19], false, 1.65),
        20 => (&[Circle(0.0, 0.75)], false, 0.75),
        21 => (&[SQUARE], false, 0.75),
        22 => (&[Poly(&[[0.0, 0.0], [2.25, -1.125], [4.5, 0.0], [2.25, 1.125]], true)], false, 4.5),
        23 => (&[Poly(&[[2.5, 1.0], [1.5, -1.0]], false)], false, 0.0),
        24 => (&[Bar(1.5)], false, 0.0),
        25 => (&[Bar(1.5), Bar(2.25)], false, 0.0),
        26 => (&[Bar(1.5), Bar(2.25), Bar(3.0)], false, 0.0),
        27 => (&[CROW], false, 0.0),
        28 => (&[CROW, Bar(2.0)], false, 0.0),
        29 => (&[Circle(2.25, 0.75), CROW, STEM], false, 3.0),
        30 => (&[Circle(2.25, 0.75), Bar(0.75), STEM], false, 3.0),
        31 => (&[Circle(0.75, 0.75), Bar(2.25)], false, 1.5),
        32 => (&[Circle(0.75, 0.75), Bar(2.25), Bar(3.0)], false, 1.5),
        33 => (&[Circle(0.75, 0.75), Bar(2.25), Bar(3.0), Bar(3.75)], false, 1.5),
        34 => (&[Circle(0.75, 0.75), DIAMOND], false, 6.0),
        35 => (&[Circle(0.75, 0.75), Bar(2.25)], true, 1.5),
        36 => (&[Circle(0.75, 0.75), Bar(2.25), Bar(3.0)], true, 1.5),
        37 => (&[Circle(0.75, 0.75), Bar(2.25), Bar(3.0), Bar(3.75)], true, 1.5),
        38 => (&[Circle(0.75, 0.75), DIAMOND], true, 6.0),
        39 => (&TWO_TRI, true, 4.0),
        40 => (&TWO_TRI, false, 4.0),
        41 => (&[Circle(0.75, 0.75)], false, 1.5),
        42 => (&[Circle(0.75, 0.75)], true, 1.5),
        43 => (&[OPEN2, OPEN2_BACK], false, 0.0),
        44 => (&[OPEN2, Bar(3.0)], false, 0.0),
        45 => (&[OPEN2, OPEN2_BACK, Bar(5.0)], false, 0.0),
        _ => return None,
    })
}

/// the unit of a line end of `size` (0 .. 6) on a line of `weight` inches, in inches: Visio's
/// marker scale (its standard filled triangle, 4, is two units long and two wide)
pub fn arrow_unit(size: u32, weight: f64) -> f64 {
    (UNIT_PT[(size as usize).min(6)] + weight.max(0.0) * 72.0) / 72.0
}

/// how long a line end of `size` (0 .. 6) is on a line of `weight` inches: Visio's standard
/// filled triangle (4), two units
pub fn arrow_length(size: u32, weight: f64) -> f64 {
    2.0 * arrow_unit(size, weight)
}

/// the line end `kind` (1 .. 45, Visio's numbers) of `size` on a line of `weight` inches; an
/// unknown number draws Visio's standard filled triangle
pub fn arrow(kind: u32, size: u32, weight: f64) -> Option<Arrow> {
    if kind == 0 {
        return None;
    }
    let (parts, filled, setback) = shape(kind).or_else(|| shape(4))?;
    let u = arrow_unit(size, weight);
    // Visio's x runs into the line: negate it
    let at = |p: [f64; 2]| [-p[0] * u, p[1] * u];
    let mut a = Arrow { setback: setback * u, ..Arrow::default() };
    for part in parts {
        // what a filled end fills: its closed outlines and circles (35 .. 38: only the circle;
        // bars and open lines stay lines)
        let (sub, fill) = match part {
            Part::Poly(pts, closed) => {
                let v: Vec<[f64; 2]> = pts.iter().map(|&p| at(p)).collect();
                (poly(&v, *closed), filled && *closed && !(35..=38).contains(&kind))
            }
            Part::Circle(x, r) => (circle(at([*x, 0.0]), r * u), filled),
            Part::Bar(x) => (poly(&[at([*x, -0.75]), at([*x, 0.75])], false), false),
            Part::Curve(start, pieces, closed) => {
                let mut segs: Vec<Seg> = pieces
                    .iter()
                    .map(|c| match c.len() {
                        3 => Seg::Cubic(at(c[0]), at(c[1]), at(c[2])),
                        _ => Seg::Line(at(c[0])),
                    })
                    .collect();
                if *closed {
                    segs.push(Seg::Line(at(*start)));
                }
                (Sub { start: at(*start), segs, closed: *closed }, filled && *closed)
            }
        };
        if fill {
            a.fill.subs.push(sub);
        } else {
            a.stroke.subs.push(sub);
        }
    }
    Some(a)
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

    // (JD29) Visio's own sizes and meanings (its SVG export, Visio 16)
    #[test]
    fn arrows_as_visio_draws_them() {
        let pt = 1.0 / 72.0;
        // size 4 on 1 pt: unit 4.96 pt; on 3 pt: 6.96 pt; size 6 on 1 pt: 19 pt
        assert!((arrow_unit(4, pt) - 4.96 * pt).abs() < 1e-9);
        assert!((arrow_unit(4, 3.0 * pt) - 6.96 * pt).abs() < 1e-9);
        assert!((arrow_unit(6, pt) - 19.0 * pt).abs() < 1e-9);
        let u = arrow_unit(2, pt);
        // 4 a filled triangle two units long; 14 (UML generalisation) hollow, three units
        let a = arrow(4, 2, pt).unwrap();
        assert!(a.stroke.is_empty() && (a.setback - 2.0 * u).abs() < 1e-9);
        let a = arrow(14, 2, pt).unwrap();
        assert!(a.fill.is_empty() && (a.setback - 3.0 * u).abs() < 1e-9);
        // 22 (UML aggregation) a hollow diamond 4.5 units long; 12 an open head, the line to the tip
        let a = arrow(22, 2, pt).unwrap();
        let b = a.stroke.hull().unwrap();
        assert!((b[0] + 4.5 * u).abs() < 1e-9 && b[2].abs() < 1e-9 && a.fill.is_empty());
        assert_eq!(arrow(12, 2, pt).unwrap().setback, 0.0);
        // crow's feet: 25 two bars (exactly one), 27 the foot (many) spreading at the tip,
        // 28 foot and bar, 29 foot and circle, 30 bar and circle
        assert_eq!(arrow(25, 2, pt).unwrap().stroke.subs.len(), 2);
        let foot = &arrow(27, 2, pt).unwrap().stroke.subs[0];
        assert!((foot.start[0]).abs() < 1e-9 && (foot.start[1] + 0.75 * u).abs() < 1e-9);
        assert_eq!(arrow(28, 2, pt).unwrap().stroke.subs.len(), 2);
        assert_eq!(arrow(29, 2, pt).unwrap().stroke.subs.len(), 3);
        assert_eq!(arrow(30, 2, pt).unwrap().setback, 3.0 * u);
        // 42 (IDEF1X) a filled dot on the tip; 37 its circle filled, its bars lines
        let a = arrow(42, 2, pt).unwrap();
        assert!(a.stroke.is_empty() && a.fill.subs.len() == 1);
        let a = arrow(37, 2, pt).unwrap();
        assert!(a.fill.subs.len() == 1 && a.stroke.subs.len() == 3);
        // an unknown number: the filled triangle
        assert_eq!(arrow(99, 2, pt), arrow(4, 2, pt));
    }

    // (JD27 + JD29) the cases of JD27's sheet of all 45 ends as Visio 16 drew them (size 4, 1 pt),
    // in its terms: l the length of the long ends (12 .. 14, three units here), t a third, q a
    // quarter of it.  Where the two measurements part (6, 23, 28, the dot of 35 .. 37, numbers
    // above 45) this table keeps the paths of Visio's SVG export
    #[test]
    fn jd27_sheet_cases() {
        use crate::geometry::sqrt;
        let w = 1.0 / 72.0;
        let l = 3.0 * arrow_unit(4, w);
        let (t, q) = (l / 3.0, l / 4.0);
        let close = |a: f64, b: f64, e: f64| (a - b).abs() < e;
        let near = |a: f64, b: f64| close(a, b, 1e-9);
        let box_in = |p: &Path, b: [f64; 4], e: f64| p.hull().is_some_and(|h| (0..4).all(|i| close(h[i], b[i], e)));
        let box_is = |p: &Path, b: [f64; 4]| box_in(p, b, 1e-9);
        let get = |k| arrow(k, 4, w).unwrap();
        // 22: a hollow diamond a length and a half long with its tip on the end, no line in it
        let a = get(22);
        assert!(a.fill.is_empty() && a.stroke.subs.len() == 1 && a.stroke.subs[0].closed);
        assert!(box_is(&a.stroke, [-1.5 * l, -0.375 * l, 0.0, 0.375 * l]) && near(a.setback, 1.5 * l));
        // 9: a slash "/" through the end, the line runs on to it
        let a = get(9);
        let s = &a.stroke.subs[0];
        assert!(a.fill.is_empty() && near(a.setback, 0.0) && !s.closed);
        assert!(near(s.start[0], -t) && near(s.start[1], -t) && near(s.end()[0], t) && near(s.end()[1], t));
        // 25: two bars a quarter apart, the last half a length before the end
        let a = get(25);
        let mut xs: Vec<f64> = a.stroke.subs.iter().map(|s| s.start[0]).collect();
        xs.sort_by(f64::total_cmp);
        assert!(a.fill.is_empty() && near(a.setback, 0.0) && xs.len() == 2 && near(xs[0], -3.0 * q) && near(xs[1], -2.0 * q));
        assert!(box_is(&a.stroke, [-3.0 * q, -q, -2.0 * q, q]));
        // 20: a hollow circle round the end, the line stops at it; 10 the same filled
        let a = get(20);
        assert!(a.fill.is_empty() && box_is(&a.stroke, [-q, -q, q, q]) && near(a.setback, q));
        let a = get(10);
        assert!(a.stroke.is_empty() && box_is(&a.fill, [-q, -q, q, q]));
        // 41, 42: the circle touches the end
        assert!(box_is(&get(41).stroke, [-2.0 * q, -q, 0.0, q]) && box_is(&get(42).fill, [-2.0 * q, -q, 0.0, q]));
        // 8: 19's bent barbs closed and filled
        assert!(get(8).stroke.is_empty() && get(8).fill.subs.len() == 1 && get(19).fill.is_empty());
        // triangles and barbs a third out from the line, a third, two or three thirds long
        assert!(box_is(&get(2).fill, [-t, -t, 0.0, t]) && box_is(&get(4).fill, [-2.0 * t, -t, 0.0, t]) && box_is(&get(13).fill, [-l, -t, 0.0, t]));
        assert!(box_is(&get(15).stroke, [-t, -t, 0.0, t]) && near(get(15).setback, t) && near(get(1).setback, 0.0));
        assert!(box_is(&get(12).stroke, [-l, -t, 0.0, t]) && get(12).fill.is_empty());
        // 5 and 17: the back bent in, the line stops where it crosses (JD27 (4 - sqrt 5) / 3 of a
        // length, here 1.75 units); 18 bent out (sqrt 5 / 3, here 2.25 units)
        let notch = (4.0 - sqrt(5.0)) * t;
        assert!(close(get(5).setback, notch, 0.02 * t) && close(get(17).setback, notch, 0.02 * t) && close(get(18).setback, sqrt(5.0) * t, 0.02 * t));
        assert!(box_in(&get(5).fill, [-2.0 * t, -t, 0.0, t], 0.01 * t));
        // 29: a hollow circle three quarters before the end, the crow's foot and the line in it
        let a = get(29);
        assert!(near(a.setback, l) && a.stroke.subs.len() == 3 && box_is(&a.stroke, [-l, -q, 0.0, q]));
        // 39: two filled triangles, 43 two open heads one behind the other
        assert!(get(39).fill.subs.len() == 2 && box_is(&get(39).fill, [-4.0 * t, -t, 0.0, t]) && near(get(39).setback, 4.0 * t));
        assert!(get(43).stroke.subs.len() == 2 && near(get(43).setback, 0.0));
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

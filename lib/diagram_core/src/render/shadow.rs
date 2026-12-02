// shadow -- (JD22, FM-04) where a shape's shadow lies and how soft it is
//
//   Shadow { kind, offset, scale, angle, blur }   a shadow as the cells give it: simple (1),
//                                   oblique (2), inner (3, drawn as a simple one); the offset
//                                   and the blur in paper inches, the angle in radians
//   PageShadow::default()            the page's default shadow (Page Properties: ShdwOffsetX/Y,
//                                   ShdwType, ShdwObliqueAngle, ShdwScaleFactor) when the page
//                                   names none: simple, 1/8 inch right and down
//   shadow.place(pin, hull) -> Xform  the shape's drawing (paper inches) to its shadow's place
//
// Visio's cells (Fill Format section; Page Properties for the page's default):
//   ShapeShdwType       0 the page's default (ShdwType of the page: 1 simple, 2 oblique,
//                       3 inner), 1 simple, 2 oblique.  With 0 the page's offset, scale and
//                       angle count, the shape's own are passed over (the cells' remarks:
//                       "the shadow type described in this cell is used whenever
//                       ShapeShdwType is set to Page Default")
//   ShapeShdwOffsetX/Y  the offset (page units: paper inches)
//   ShapeShdwScaleFactor  the magnification: of a simple shadow around the shadowed pin (the
//                       shape's pin plus the offset); of an oblique one along the oblique
//                       direction
//   ShapeShdwObliqueAngle the oblique direction: 0 straight up, clockwise
//   ShapeShdwBlur       the blur's size in points (0 .. 100 pt; the value is in inches); the
//                       page's default shadow (type 0) has a hard edge in Visio 16 whatever it says.
//                       Drawn as a Gaussian blur whose standard deviation is half the size
//                       (as CSS takes a blur radius; assumed, Visio's own falloff is to be
//                       compared in the Visio check)
//
// An oblique shadow (assumed, to be compared in the Visio check): the shape cast onto a plane
// standing upright behind it from its lowest point: a point h above the shape's lowest point
// goes to h * scale along the oblique direction from there, then the offset.  The inner
// shadow of the page's ShdwType 3 has no shape cell; it is drawn as a simple shadow (Note::
// SimpleShadow).

use crate::geometry::{sincos, Xform};

/// a shadow's geometry and softness
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Shadow {
    /// 1 simple, 2 oblique, 3 inner (drawn as simple)
    pub kind: u32,
    /// paper inches, y up
    pub offset: [f64; 2],
    /// the magnification (1: as large as the shape)
    pub scale: f64,
    /// the oblique direction (radians, 0 straight up, clockwise)
    pub angle: f64,
    /// the blur's size (paper inches; 0: a hard edge)
    pub blur: f64,
}

/// the page's default shadow
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct PageShadow {
    pub offset: [f64; 2],
    /// ShdwType: 1 simple, 2 oblique, 3 inner (0 and others: simple)
    pub kind: u32,
    pub scale: f64,
    pub angle: f64,
}

impl Default for PageShadow {
    fn default() -> PageShadow {
        PageShadow { offset: [0.125, -0.125], kind: 1, scale: 1.0, angle: 0.0 }
    }
}

impl Shadow {
    /// the shape's drawing (paper inches) to its shadow: `pin` the shape's pin on the paper,
    /// `hull` the box of what casts the shadow
    pub fn place(&self, pin: [f64; 2], hull: [f64; 4]) -> Xform {
        let k = if self.scale.is_finite() && self.scale > 0.0 { self.scale } else { 1.0 };
        let off = self.offset.map(|v| if v.is_finite() { v } else { 0.0 });
        if self.kind == 2 {
            // h above the lowest point -> h * k along (sin a, cos a) from it
            let (s, c) = sincos(if self.angle.is_finite() { self.angle } else { 0.0 });
            let (s, c) = (s * k, c * k);
            let base = hull[1];
            return Xform { a: 1.0, b: 0.0, c: s, d: c, e: -s * base + off[0], f: base * (1.0 - c) + off[1] };
        }
        Xform::translate(-pin[0], -pin[1]).then(&Xform::scale(k, k)).then(&Xform::translate(pin[0] + off[0], pin[1] + off[1]))
    }

    /// how far the blur reaches past the shadow's edge (three standard deviations)
    pub fn reach(&self) -> f64 {
        if self.blur.is_finite() && self.blur > 0.0 { self.blur * 1.5 } else { 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f64; 2], b: [f64; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9
    }

    #[test]
    fn simple_shadow_scales_around_the_shadowed_pin() {
        let s = Shadow { kind: 1, offset: [0.1, -0.2], scale: 1.5, angle: 0.0, blur: 0.0 };
        let m = s.place([2.0, 3.0], [1.0, 2.0, 3.0, 4.0]);
        // the pin goes by the offset only
        assert!(close(m.apply([2.0, 3.0]), [2.1, 2.8]));
        // a corner 1 inch away goes 1.5 inches away from the shadowed pin
        assert!(close(m.apply([3.0, 4.0]), [2.1 + 1.5, 2.8 + 1.5]));
        // scale 1: a plain move
        let s = Shadow { scale: 1.0, ..s };
        assert!(close(s.place([2.0, 3.0], [0.0; 4]).apply([5.0, 7.0]), [5.1, 6.8]));
    }

    #[test]
    fn oblique_shadow_leans_from_the_lowest_point() {
        let a = core::f64::consts::FRAC_PI_4;
        let s = Shadow { kind: 2, offset: [0.0, 0.0], scale: 0.5, angle: a, blur: 0.0 };
        let hull = [1.0, 2.0, 3.0, 4.0];
        let m = s.place([2.0, 3.0], hull);
        // the bottom edge stays
        assert!(close(m.apply([1.0, 2.0]), [1.0, 2.0]));
        assert!(close(m.apply([3.0, 2.0]), [3.0, 2.0]));
        // the top (2 above) goes 1 along 45 degrees clockwise from up: right and up
        let h = 2.0 * 0.5;
        let (sn, cs) = sincos(a);
        assert!(close(m.apply([1.0, 4.0]), [1.0 + h * sn, 2.0 + h * cs]));
        // straight up with scale 1 and an offset: a plain move
        let s = Shadow { kind: 2, offset: [0.25, -0.25], scale: 1.0, angle: 0.0, blur: 0.0 };
        assert!(close(s.place([0.0; 2], hull).apply([3.0, 4.0]), [3.25, 3.75]));
        // pointing down (180 degrees): the shadow falls below the shape
        let s = Shadow { kind: 2, offset: [0.0, 0.0], scale: 1.0, angle: core::f64::consts::PI, blur: 0.0 };
        assert!(close(s.place([0.0; 2], hull).apply([1.0, 4.0]), [1.0, 0.0]));
    }

    #[test]
    fn bad_values_fall_back() {
        let s = Shadow { kind: 1, offset: [f64::NAN, 0.5], scale: 0.0, angle: f64::NAN, blur: -1.0 };
        assert!(close(s.place([1.0, 1.0], [0.0; 4]).apply([2.0, 2.0]), [2.0, 2.5]));
        assert_eq!(s.reach(), 0.0);
        let s = Shadow { blur: 0.1, ..s };
        assert!((s.reach() - 0.15).abs() < 1e-12);
    }
}

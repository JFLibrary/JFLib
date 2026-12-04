// shadow -- (JD22, FM-04) what casts a shape's shadow, where it lies and how soft it is
//
//   cast(items, rgb, t, all) -> [(kind, bbox)]   what the items cast, in the shadow's colour
//   fade(kind, a)                    every alpha of an item times a / 255
//   extent(items, margin) -> box     the box an oblique shadow stands on
//   Shadow { kind, offset, scale, angle, blur }   a shadow as the cells give it: simple (1),
//                                   oblique (2), inner (3); the offset
//                                   and the blur in paper inches, the angle in radians
//   PageShadow::default()            the page's default shadow (Page Properties: ShdwOffsetX/Y,
//                                   ShdwType, ShdwObliqueAngle, ShdwScaleFactor) when the page
//                                   names none: simple, 1/8 inch right and down
//   shadow.place(pin, hull) -> Xform  the shape's drawing (paper inches) to its shadow's place
//
// Visio's cells (Fill Format section; Page Properties for the page's default):
//   ShapeShdwType       0 the page's default (ShdwType of the page: 1 simple, 2 oblique,
//                       3 inner), 1 simple, 2 oblique, 3 inner.  With 0 the page's offset, scale and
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
//                       Drawn as a Gaussian blur whose standard deviation is a third of the size
//                       (measured in Visio 16 at 2, 3, 4 and 6 pt)
// A magnification of 0 or below (ShapeShdwScaleFactor, for type 0 the page's) is no shadow: what
// THEMEVAL gives in a design without a shadow (checked in Visio 16, 2026-12-03).
//
// What casts it (Visio 16's PNGs, 2026-12-03; its SVG export leaves out the transparencies and
// ShapeShdwShow): all the shape draws -- fill, line, line ends, dashes, picture -- in the
// shadow's colour, each with its own transparency (a hatch on a transparent ground casts its
// lines, a picture its alpha).  ShdwPattern only says that there is one.  The text (with its
// ground and underlines) casts only where FillPattern is 0: not on an unfilled geometry
// (NoFill) or a fill 100 % transparent; and only with a geometry (a hidden one will do).  The
// shadow's own transparency applies to all of it at once, overlaps do not darken it.  (Not taken
// over: a line of exactly 100 % transparency casts an opaque line.)
//   ShapeShdwShow       a group, 0: casts its own geometry and text only; 1, 2: all it draws,
//                       its members with their texts and their shadows.  A member of a group
//                       (also a group), 1: casts none of its own.  Nothing else.  (Groups within
//                       groups past MAX_WHOLE: without the members' shadows.)
//
// An oblique shadow: the shape cast onto a plane standing upright behind it from its lowest
// point (half the line's width below the geometry; a text only where nothing else casts): a
// point h above it goes to h * scale along the oblique direction from there, then the offset.
// Lines keep one width (the square root of what the map does to areas; Visio maps them too).
// An inner shadow (3; ShapeShdwType 0 on a page with ShdwType 3) lies over all the shape draws,
// its text too: what casts it, where it is not covered by itself moved against the offset; the
// blur softens that edge only.  Magnification and oblique angle do not count (Visio 16,
// 2026-12-03).

use alloc::boxed::Box;
use alloc::vec::Vec;

use super::{bbox_of, union, Item, ItemKind, Paint, Role, SoftItem};
use crate::geometry::{sincos, Xform};

/// a shadow's geometry and softness
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Shadow {
    /// 1 simple, 2 oblique, 3 inner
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
        if self.blur.is_finite() && self.blur > 0.0 { self.blur } else { 0.0 }
    }
}

/// what the items (`all`: the shadows among them too) cast, in the colour `rgb` (their own alphas
/// kept), mapped by `t`, with boxes
pub(super) fn cast(items: &[Item], rgb: u32, t: &Xform, all: bool) -> Vec<(ItemKind, [f64; 4])> {
    let mut out = Vec::with_capacity(items.len());
    for it in items.iter().filter(|it| all || it.role != Role::Shadow) {
        let b = it.bbox;
        let bb = bbox_of(&[[b[0], b[1]], [b[2], b[1]], [b[2], b[3]], [b[0], b[3]]].map(|p| t.apply(p)));
        cast_kind(&it.kind, rgb, t, bb, &mut out);
    }
    out
}

fn cast_kind(k: &ItemKind, rgb: u32, t: &Xform, bb: [f64; 4], out: &mut Vec<(ItemKind, [f64; 4])>) {
    let tint = |c: u32| (c & 0xFF00_0000) | rgb;
    let made = match k {
        ItemKind::Fill { path, paint } => {
            let path = path.map(t);
            let paint = match paint {
                Paint::Solid(c) if c >> 24 == 0 => return,
                Paint::Solid(c) => Paint::Solid(tint(*c)),
                // on an opaque ground in the same colour the lines do not show
                Paint::Hatch { .. } if matches!(out.last(), Some((ItemKind::Fill { path: p, paint: Paint::Solid(c) }, _)) if c >> 24 == 255 && *p == path) => return,
                Paint::Hatch { color, lines } => Paint::Hatch { color: tint(*color), lines: lines.clone() },
                Paint::Pattern { fore, back, .. } if fore >> 24 == back >> 24 => Paint::Solid(tint(*fore)),
                Paint::Pattern { fore, back, lines } => Paint::Pattern { fore: tint(*fore), back: tint(*back), lines: lines.clone() },
                Paint::Gradient(g) if g.stops.iter().all(|s| s.1 >> 24 == 255) => Paint::Solid(0xFF00_0000 | rgb),
                Paint::Gradient(g) => {
                    let mut g = g.clone();
                    (g.from, g.to) = (t.apply(g.from), t.apply(g.to));
                    g.stops.iter_mut().for_each(|s| s.1 = tint(s.1));
                    Paint::Gradient(g)
                }
            };
            ItemKind::Fill { path, paint }
        }
        ItemKind::Stroke { path, stroke } => {
            if stroke.color >> 24 == 0 {
                return;
            }
            let k = t.scale_factor();
            let mut st = stroke.clone();
            st.color = tint(st.color);
            st.width *= k;
            st.dash.iter_mut().for_each(|d| *d *= k);
            ItemKind::Stroke { path: path.map(t), stroke: st }
        }
        ItemKind::Text(x) => {
            let mut x = x.clone();
            x.xform = x.xform.then(t);
            x.runs.retain(|r| r.color >> 24 != 0);
            x.runs.iter_mut().for_each(|r| r.color = tint(r.color));
            ItemKind::Text(x)
        }
        ItemKind::Image(i) => {
            let mut i = i.clone();
            i.xform = i.xform.then(t);
            i.clip = i.clip.map(|p| t.apply(p));
            ItemKind::Image(i)
        }
        // a member's shadow within its group's
        ItemKind::Soft(s) => {
            let mut parts = Vec::with_capacity(s.parts.len());
            for p in &s.parts {
                cast_kind(p, rgb, t, bb, &mut parts);
            }
            let inner = s.inner.map(|d| t.apply_vec(d));
            ItemKind::Soft(Box::new(SoftItem { parts: parts.into_iter().map(|p| p.0).collect(), color: tint(s.color), blur: s.blur * t.scale_factor(), inner }))
        }
    };
    out.push((made, bb));
}

/// every alpha of an item (not a picture's) times a / 255
pub(super) fn fade(k: &mut ItemKind, a: u32) {
    if a >= 255 {
        return;
    }
    let f = |c: &mut u32| *c = (((*c >> 24) * a + 127) / 255) << 24 | (*c & 0xFF_FFFF);
    match k {
        ItemKind::Fill { paint: Paint::Solid(c), .. } | ItemKind::Fill { paint: Paint::Hatch { color: c, .. }, .. } => f(c),
        ItemKind::Fill { paint: Paint::Pattern { fore, back, .. }, .. } => {
            f(fore);
            f(back);
        }
        ItemKind::Fill { paint: Paint::Gradient(g), .. } => g.stops.iter_mut().for_each(|s| f(&mut s.1)),
        ItemKind::Stroke { stroke, .. } => f(&mut stroke.color),
        ItemKind::Text(x) => x.runs.iter_mut().for_each(|r| f(&mut r.color)),
        ItemKind::Image(_) => {}
        ItemKind::Soft(s) => f(&mut s.color),
    }
}

/// the box of what the items draw, texts only where nothing else is: then down to the bottom
/// `margin` of the text block
pub(super) fn extent(items: &[Item], margin: f64) -> Option<[f64; 4]> {
    fn one(k: &ItemKind) -> Option<[f64; 4]> {
        match k {
            ItemKind::Fill { path, .. } => path.hull(),
            ItemKind::Stroke { path, stroke } => path.hull().map(|b| {
                let g = stroke.width * 0.5;
                [b[0] - g, b[1] - g, b[2] + g, b[3] + g]
            }),
            ItemKind::Image(i) => Some(bbox_of(&i.clip)),
            ItemKind::Soft(s) => s.parts.iter().filter_map(one).reduce(union),
            ItemKind::Text(_) => None,
        }
    }
    let text = |it: &Item| {
        let ItemKind::Text(x) = &it.kind else { return None };
        let b = x.runs.iter().map(|r| [r.at[0], r.at[1] - 0.25 * r.size - margin, r.at[0] + r.width, r.at[1] + 0.9 * r.size]).reduce(union)?;
        Some(bbox_of(&[[b[0], b[1]], [b[2], b[1]], [b[2], b[3]], [b[0], b[3]]].map(|p| x.xform.apply(p))))
    };
    items.iter().filter_map(|it| one(&it.kind)).reduce(union).or_else(|| items.iter().filter_map(text).reduce(union))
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
        assert!((s.reach() - 0.1).abs() < 1e-12);
    }
}

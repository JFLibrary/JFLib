// soft -- (JD22, FM-04) shadows drawn as one coverage (render::SoftItem) as coverage masks, for
// the screen and the PNG / JPEG export (direct.rs) and as a picture in the PDF export
//
//   Mask::make(ras, ink, soft, map, area) -> Option<Mask>   the item's blurred coverage over
//                                    `area` (x0, y0, x1, y1 in target pixels), `map` taking
//                                    paper inches to target pixels
//   Ink { fonts, cache, set, picture }   where the texts' glyphs and the pictures come from
//   mask.grid() / sample_at / px     the coverage: a mask of whole target pixels as it is
//                                    (direct.rs copies it), a coarser one bilinear
//   mask.rect() -> [f64; 4]          the target pixels the mask covers
//
// A view keeps each shadow's whole mask, made with the map's linear part and the fractions of its
// translation (view.rs): panning by whole pixels only moves it, the pixels stay those of a mask
// made in place; a new zoom makes it anew.
//
// The parts are drawn one over the other into a mask with lib/gfx's rasterizer, only their alphas
// counting: fills even-odd, lines as gfx::dash strokes them (joins, caps, dashes), texts by
// their glyphs' outlines (laid out by render2d as the scene lays them out), pictures by their
// pixels' alpha (one that cannot be shown: its box), hatches by their lines.  Then the mask is
// blurred by three box blurs, which come within a few per cent of a Gaussian of standard
// deviation SoftItem::sigma.  Up to a sigma of 6 target pixels the mask has
// whole target pixels (drawn as it is); a wider blur is made on a coarser mask (sigma / 6 target
// pixels a mask pixel), then sampled bilinearly: the work stays bounded at any zoom; the mask is
// cut to the area plus three sigma (what lies further away adds nothing).

use alloc::sync::Arc;
use alloc::vec::Vec;

use diagram_core::geometry::{Path, Seg, Xform};
use diagram_core::render::{blend, Cap, Face, ImageSource, ItemKind, Join, Paint, SoftItem, Stroke, TextRun};
use gfx::dash::{dash_stroke, DStyle, DASH_MAXPAT, LCAP_FLAT, LCAP_ROUND, LCAP_SQUARE};
use gfx::raster::Raster;
use gfx::{JOIN_BEVEL, JOIN_MITER, JOIN_ROUND, RULE_EVENODD, RULE_NONZERO};
use render2d::msdf;
use render2d::{Fonts, Text, TextStyle, TextStyleId};

use crate::direct;
use crate::fonts::FontSet;
use crate::image::Decoded;
use crate::measure::{FontCache, Measurer};

/// the most mask pixels (a coarser mask past it)
const MAX_PIXELS: f64 = 4_000_000.0;

/// what a mask takes glyphs and pictures from
pub(crate) struct Ink<'a> {
    pub fonts: &'a mut Fonts,
    pub cache: &'a mut FontCache,
    /// None: only the faces the cache knows (those of the drawing's texts)
    pub set: Option<&'a FontSet>,
    pub picture: &'a dyn Fn(&ImageSource) -> Option<Arc<Decoded>>,
}

impl Ink<'_> {
    /// the outline of a run of a text (filled non-zero) under `m` (frame to pixels)
    fn run(&mut self, ras: &mut Raster, run: &TextRun, m: &Xform) {
        let r = match (self.cache.known(&run.family, run.bold, run.italic), self.set) {
            (Some(r), _) => r,
            (None, Some(set)) => Measurer { fonts: self.fonts, set, cache: self.cache }.resolve(&Face { family: &run.family, bold: run.bold, italic: run.italic }),
            (None, None) => None,
        };
        let Some(r) = r else { return };
        let Some(fm) = self.fonts.metrics(r.font) else { return };
        let mut x = Text::new(&run.text, TextStyleId(0), run.at);
        x.height = Some(run.size * fm.cap_height);
        x.width = Some(run.scale_x * r.width);
        x.oblique = Some(r.oblique);
        let Ok(lay) = render2d::layout_text(self.fonts, &[TextStyle::new(r.font)], &x) else { return };
        for line in &lay.lines {
            for g in lay.glyphs.get(line.glyphs.start as usize..line.glyphs.end as usize).unwrap_or_default() {
                let at = [line.origin[0] + g.pen[0], line.origin[1] + g.pen[1]];
                let Some(shape) = self.fonts.shape(g.font, g.glyph) else { continue };
                let p = |e: msdf::P| m.apply(lay.to_drawing([at[0] + e[0], at[1] + e[1]]));
                for s in shape.contours.iter().flatten() {
                    match *s {
                        msdf::Seg::Line(a, b) => line_to(ras, p(a), p(b)),
                        msdf::Seg::Quad(a, b, c) => {
                            let (a, b, c) = (p(a), p(b), p(c));
                            let k = |u: [f64; 2], v: [f64; 2]| [u[0] + (v[0] - u[0]) * 2.0 / 3.0, u[1] + (v[1] - u[1]) * 2.0 / 3.0];
                            cubic(ras, a, k(a, b), k(c, b), c);
                        }
                        msdf::Seg::Cubic(a, b, c, d) => cubic(ras, p(a), p(b), p(c), p(d)),
                    }
                }
            }
        }
    }
}

fn line_to(ras: &mut Raster, a: [f64; 2], b: [f64; 2]) {
    ras.emit_line(a[0] as f32, a[1] as f32, b[0] as f32, b[1] as f32);
}

fn cubic(ras: &mut Raster, a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) {
    let n = (crate::sqrt((dist(a, b) + dist(b, c) + dist(c, d)) * 2.0) as usize + 1).clamp(1, 64);
    let mut prev = a;
    for i in 1..=n {
        let q = diagram_core::geometry::cubic_at(a, b, c, d, i as f64 / n as f64);
        line_to(ras, prev, q);
        prev = q;
    }
}

/// a blurred coverage mask on a grid of `step` target pixels from (x0, y0)
pub(crate) struct Mask {
    x0: f64,
    y0: f64,
    step: f64,
    w: usize,
    h: usize,
    px: Vec<u8>,
}

impl Mask {
    /// the item's blurred coverage over `area` (target pixels), None: nothing there
    pub(crate) fn make(ras: &mut Raster, ink: &mut Ink, s: &SoftItem, map: &Xform, area: [f64; 4]) -> Option<Mask> {
        let k = map.scale_factor();
        if !(k.is_finite() && k > 0.0) {
            return None;
        }
        let sigma = s.sigma() * k;
        let reach = 3.0 * sigma;
        let hull = s.parts.iter().filter_map(hull_of).reduce(union)?;
        let corners = [[hull[0], hull[1]], [hull[2], hull[1]], [hull[2], hull[3]], [hull[0], hull[3]]].map(|p| map.apply(p));
        let g = reach + 1.0;
        let b = [
            corners.iter().map(|c| c[0]).fold(f64::INFINITY, f64::min) - g,
            corners.iter().map(|c| c[1]).fold(f64::INFINITY, f64::min) - g,
            corners.iter().map(|c| c[0]).fold(f64::NEG_INFINITY, f64::max) + g,
            corners.iter().map(|c| c[1]).fold(f64::NEG_INFINITY, f64::max) + g,
        ];
        let b = [b[0].max(area[0] - reach - 1.0), b[1].max(area[1] - reach - 1.0), b[2].min(area[2] + reach + 1.0), b[3].min(area[3] + reach + 1.0)];
        if !(b[2] > b[0] && b[3] > b[1]) || !b.iter().all(|v| v.is_finite()) {
            return None;
        }
        let (x0, y0) = (crate::floor(b[0]), crate::floor(b[1]));
        let (bw, bh) = (b[2] - x0, b[3] - y0);
        // whole pixels up to a standard deviation of 6 pixels (drawn without sampling), coarser
        // beyond it
        let mut step = if sigma <= 6.0 { 1.0 } else { sigma / 6.0 };
        while (bw / step) * (bh / step) > MAX_PIXELS {
            step *= 1.5;
        }
        let w = (bw / step) as usize + 2;
        let h = (bh / step) as usize + 2;
        let m = map.then(&Xform { a: 1.0 / step, b: 0.0, c: 0.0, d: 1.0 / step, e: -x0 / step, f: -y0 / step });
        let px = coverage(ras, ink, s, &m, w, h)?;
        Some(Mask { x0, y0, step, w, h, px })
    }

    /// the target pixels the mask covers (x0, y0, x1, y1)
    pub(crate) fn rect(&self) -> [f64; 4] {
        [self.x0, self.y0, self.x0 + self.w as f64 * self.step, self.y0 + self.h as f64 * self.step]
    }

    /// how many pixels it holds
    pub(crate) fn len(&self) -> usize {
        self.px.len()
    }

    /// a mask of whole target pixels (step 1): its top left pixel (whole numbers), its width and
    /// its pixels; None: a coarser mask (sampled bilinearly: sample_at, px)
    pub(crate) fn grid(&self) -> Option<(i64, i64, usize, &[u8])> {
        (self.step == 1.0).then_some((self.x0 as i64, self.y0 as i64, self.w, &self.px[..]))
    }

    /// where target coordinate `t` (a pixel's centre, x or y) falls in the mask: the mask pixel
    /// before it and the weight of the next one (0 .. 256); `first` the mask's first target pixel
    pub(crate) fn sample_at(&self, t: f64, first: f64) -> (i64, u32) {
        let u = (t - first) / self.step - 0.5;
        let fu = crate::floor(u);
        (fu as i64, ((u - fu) * 256.0 + 0.5) as u32)
    }

    /// the mask's first target pixel (x0, y0)
    pub(crate) fn first(&self) -> [f64; 2] {
        [self.x0, self.y0]
    }

    /// pixel (i, j), 0 outside
    #[inline]
    pub(crate) fn px(&self, i: i64, j: i64) -> u32 {
        if i < 0 || j < 0 || i >= self.w as i64 || j >= self.h as i64 { 0 } else { self.px[j as usize * self.w + i as usize] as u32 }
    }

    /// the mask's size and its pixels (rows top to bottom)
    pub(crate) fn pixels(&self) -> (usize, usize, &[u8]) {
        (self.w, self.h, &self.px)
    }
}

fn union(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

/// a shadow's blurred coverage, `m` mapping paper inches to the w x h mask's pixels; None:
/// nothing there
fn coverage(ras: &mut Raster, ink: &mut Ink, s: &SoftItem, m: &Xform, w: usize, h: usize) -> Option<Vec<u8>> {
    let mut px = alloc::vec![0u8; w * h];
    for p in &s.parts {
        part(ras, ink, p, m, &mut px, w, h);
    }
    if !px.iter().any(|&v| v != 0) {
        return None;
    }
    if let Some(d) = s.inner {
        // an inner shadow: less what the parts, moved against the offset, cover (blurred)
        let moved = Xform::translate(-d[0], -d[1]).then(m);
        let mut hole = alloc::vec![0u8; w * h];
        for p in &s.parts {
            part(ras, ink, p, &moved, &mut hole, w, h);
        }
        blur(&mut hole, w, h, s.sigma() * m.scale_factor());
        for (v, h) in px.iter_mut().zip(hole) {
            *v = ((*v as u32 * (255 - h as u32) + 127) / 255) as u8;
        }
        return px.iter().any(|&v| v != 0).then_some(px);
    }
    blur(&mut px, w, h, s.sigma() * m.scale_factor());
    Some(px)
}

/// what a part may cover (paper inches; a line with room for its miters)
fn hull_of(k: &ItemKind) -> Option<[f64; 4]> {
    let around = |b: [f64; 4], x: &Xform| {
        let q = [[b[0], b[1]], [b[2], b[1]], [b[2], b[3]], [b[0], b[3]]].map(|p| x.apply(p));
        q.iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |a, p| [a[0].min(p[0]), a[1].min(p[1]), a[2].max(p[0]), a[3].max(p[1])])
    };
    match k {
        ItemKind::Fill { path, .. } => path.hull(),
        ItemKind::Stroke { path, stroke } => path.hull().map(|b| {
            let g = stroke.width.max(1.0 / 96.0) * if stroke.join == Join::Miter { 2.0 } else { 0.75 };
            [b[0] - g, b[1] - g, b[2] + g, b[3] + g]
        }),
        // generous: glyphs may reach out of their advances
        ItemKind::Text(t) => {
            let b = t.runs.iter().map(|r| [r.at[0] - r.size * 0.5, r.at[1] - r.size * 0.5, r.at[0] + r.width + r.size * 0.5, r.at[1] + r.size * 1.2]);
            Some(around(b.reduce(union)?, &t.xform))
        }
        ItemKind::Image(i) => Some(around([0.0, 0.0, 1.0, 1.0], &i.xform)),
        ItemKind::Soft(s) => s.parts.iter().filter_map(hull_of).reduce(union).map(|b| {
            let g = 3.0 * s.sigma();
            [b[0] - g, b[1] - g, b[2] + g, b[3] + g]
        }),
    }
}

/// what a part covers where it lies: the same alpha everywhere, or one by pixel
enum Alpha<'a> {
    All(u32),
    At(&'a mut dyn FnMut(f64, f64) -> u32),
}

/// coverage `a` over a mask pixel
fn over_alpha(d: u8, a: u32) -> u8 {
    (a + (d as u32 * (255 - a) + 127) / 255) as u8
}

/// a part over the mask: `m` maps paper inches to mask pixels
fn part(ras: &mut Raster, ink: &mut Ink, k: &ItemKind, m: &Xform, px: &mut [u8], w: usize, h: usize) {
    let mut over = |ras: &mut Raster, rule: u32, alpha: Alpha| {
        let mut alpha = alpha;
        ras.fill_rows([0, 0, w as i32, h as i32], rule, &mut |y, x, cov| {
            let o = y as usize * w + x as usize;
            let n = cov.len().min(w.saturating_sub(x as usize));
            for (i, (d, &c)) in px[o..o + n].iter_mut().zip(cov).enumerate() {
                if c != 0 {
                    let a = match &mut alpha {
                        Alpha::All(a) => *a,
                        Alpha::At(f) => f((x as usize + i) as f64 + 0.5, y as f64 + 0.5),
                    };
                    *d = over_alpha(*d, (c as u32 * a + 127) / 255);
                }
            }
        });
    };
    ras.lines_begin();
    match k {
        ItemKind::Fill { path, paint } => {
            direct::emit(ras, path, m);
            match paint {
                Paint::Solid(c) => over(ras, RULE_EVENODD, Alpha::All(c >> 24)),
                Paint::Gradient(g) => {
                    let at = direct::ramp(g, m);
                    over(ras, RULE_EVENODD, Alpha::At(&mut |x, y| at(x, y) >> 24));
                }
                Paint::Hatch { color, lines } => {
                    let Some(at) = direct::hatching(lines, m, (crate::export::HATCH_WIDTH * m.scale_factor()).max(1.0)) else { return };
                    over(ras, RULE_EVENODD, Alpha::At(&mut |x, y| (at(x, y) * (color >> 24) as f64 + 0.5) as u32));
                }
                Paint::Pattern { fore, back, lines } => {
                    let Some(at) = direct::hatching(lines, m, (crate::export::HATCH_WIDTH * m.scale_factor()).max(1.0)) else { return };
                    over(ras, RULE_EVENODD, Alpha::At(&mut |x, y| blend(*back, *fore, at(x, y)) >> 24));
                }
            }
        }
        ItemKind::Stroke { path, stroke } => {
            let mut p = outline(path, m);
            let k = m.scale_factor();
            line(&mut p, stroke, (stroke.width * k).max(1.0), k);
            p.fill_lines(ras);
            over(ras, RULE_NONZERO, Alpha::All(stroke.color >> 24));
        }
        ItemKind::Text(t) => {
            let m = t.xform.then(m);
            for r in &t.runs {
                ras.lines_begin();
                ink.run(ras, r, &m);
                over(ras, RULE_NONZERO, Alpha::All(r.color >> 24));
            }
        }
        ItemKind::Image(i) => {
            let Some(inv) = direct::picture_lines(ras, &i.xform, &i.clip, m) else { return };
            match (ink.picture)(&i.source).as_deref() {
                Some(Decoded::Picture(p)) => over(ras, RULE_NONZERO, Alpha::At(&mut |x, y| direct::texel(p, &inv, x, y) >> 24)),
                _ => over(ras, RULE_NONZERO, Alpha::All(255)),
            }
        }
        ItemKind::Soft(s) => {
            let Some(c) = coverage(ras, ink, s, m, w, h) else { return };
            for (d, c) in px.iter_mut().zip(c) {
                *d = over_alpha(*d, (c as u32 * (s.color >> 24) + 127) / 255);
            }
        }
    }
}

/// a path in pixels for gfx's strokes
fn outline(path: &Path, m: &Xform) -> gfx::path::Path {
    let f = |p: [f64; 2]| (p[0] as f32, p[1] as f32);
    let mut out = gfx::path::Path::default();
    for sub in path.subs.iter().filter(|s| !s.segs.is_empty()) {
        let s = f(m.apply(sub.start));
        out.move_f(s.0, s.1);
        for seg in &sub.segs {
            match *seg {
                Seg::Line(p) => {
                    let p = f(m.apply(p));
                    out.line_f(p.0, p.1);
                }
                Seg::Cubic(a, b, p) => out.cubic_f(f(m.apply(a)), f(m.apply(b)), f(m.apply(p))),
            }
        }
        if sub.closed {
            out.close();
        }
    }
    out
}

/// a path replaced by the outline of its line (filled non-zero), `width` pixels wide
fn line(p: &mut gfx::path::Path, st: &Stroke, width: f64, k: f64) {
    let pat: Vec<f64> = st.dash.iter().take(DASH_MAXPAT).map(|d| d * k / width).collect();
    let cap = match st.cap {
        Cap::Round => LCAP_ROUND,
        Cap::Butt => LCAP_FLAT,
        Cap::Square => LCAP_SQUARE,
    };
    let join = match st.join {
        Join::Round => JOIN_ROUND,
        Join::Miter => JOIN_MITER,
        Join::Bevel => JOIN_BEVEL,
    };
    if dash_stroke(p, &DStyle { width, pat: &pat, join, cap0: cap, cap1: cap, dcap: cap, offset: 0.0, miter: 4.0 }) != 0 {
        p.reset();
    }
}

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    crate::sqrt((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1]))
}

/// the widths of three box blurs that come closest to a Gaussian of standard deviation sigma
fn boxes(sigma: f64) -> [usize; 3] {
    let n = 3.0;
    let ideal = crate::sqrt(12.0 * sigma * sigma / n + 1.0);
    let mut wl = crate::floor(ideal) as i64;
    if wl % 2 == 0 {
        wl -= 1;
    }
    let wl = wl.max(1);
    let wu = wl + 2;
    let wlf = wl as f64;
    let m_ideal = (12.0 * sigma * sigma - n * wlf * wlf - 4.0 * n * wlf - 3.0 * n) / (-4.0 * wlf - 4.0);
    let m = crate::floor(m_ideal + 0.5) as i64;
    let mut out = [0usize; 3];
    for (i, o) in out.iter_mut().enumerate() {
        *o = if (i as i64) < m { wl as usize } else { wu as usize };
    }
    out
}

/// blur a mask in place (three box blurs across, three down; zeros outside)
fn blur(px: &mut [u8], w: usize, h: usize, sigma: f64) {
    if !(sigma > 0.35) || w == 0 || h == 0 {
        return;
    }
    let mut tmp: Vec<u8> = alloc::vec![0; px.len()];
    for size in boxes(sigma) {
        let r = size / 2;
        if r == 0 {
            continue;
        }
        box_pass(px, &mut tmp, w, h, r, true);
        box_pass(&tmp, px, w, h, r, false);
    }
}

/// one box blur of radius r along the rows (across) or the columns
fn box_pass(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize, across: bool) {
    let (lines, len, stride, step) = if across { (h, w, w, 1) } else { (w, h, 1, w) };
    let d = (2 * r + 1) as u32;
    for line in 0..lines {
        let base = line * stride;
        let at = |i: usize| src[base + i * step] as u32;
        let mut sum: u32 = (0..=r.min(len - 1)).map(at).sum();
        for i in 0..len {
            dst[base + i * step] = ((sum + d / 2) / d) as u8;
            if i + r + 1 < len {
                sum += at(i + r + 1);
            }
            if i >= r {
                sum -= at(i - r);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_widen_with_sigma() {
        assert_eq!(boxes(1.0), [1, 1, 3]);
        let b = boxes(10.0);
        assert!(b.iter().all(|w| w % 2 == 1));
        // the variance of three boxes is about sigma squared
        let var: f64 = b.iter().map(|&w| ((w * w) as f64 - 1.0) / 12.0).sum();
        assert!((var - 100.0).abs() < 12.0, "{var}");
    }

    #[test]
    fn blur_keeps_the_mass() {
        let (w, h) = (64, 1);
        let mut px = alloc::vec![0u8; w * h];
        for v in px.iter_mut().skip(28).take(8) {
            *v = 255;
        }
        let before: u32 = px.iter().map(|&v| v as u32).sum();
        blur(&mut px, w, h, 3.0);
        let after: u32 = px.iter().map(|&v| v as u32).sum();
        assert!((before as i64 - after as i64).abs() < 40, "{before} {after}");
        assert!(px[32] < 255 && px[20] > 0 && px[0] == 0);
    }
}

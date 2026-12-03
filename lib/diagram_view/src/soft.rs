// soft -- (JD22, FM-04) blurred shadows (render::SoftItem) as coverage masks, for the screen
// and the PNG / JPEG export (direct.rs) and as a picture in the PDF export
//
//   Mask::make(ras, soft, map, area) -> Option<Mask>   the item's blurred coverage over `area`
//                                    (x0, y0, x1, y1 in target pixels), `map` taking paper
//                                    inches to target pixels
//   mask.grid() / sample_at / px     the coverage: a mask of whole target pixels as it is
//                                    (direct.rs copies it), a coarser one bilinear
//   mask.rect() -> [f64; 4]          the target pixels the mask covers
//
// A view keeps each shadow's whole mask, made with the map's linear part and the fractions of its
// translation (view.rs): panning by whole pixels only moves it, the pixels stay those of a mask
// made in place; a new zoom makes it anew.
//
// The path is filled even-odd (or its line stroked: each piece a quad, each vertex a disc --
// round joins and caps, close enough under a blur) into a mask with lib/gfx's rasterizer, then
// blurred by three box blurs, which come within a few per cent of a Gaussian of standard
// deviation sigma = blur / 2 (render::SoftItem).  Up to a sigma of 6 target pixels the mask has
// whole target pixels (drawn as it is); a wider blur is made on a coarser mask (sigma / 6 target
// pixels a mask pixel), then sampled bilinearly: the work stays bounded at any zoom; the mask is
// cut to the area plus three sigma (what lies further away adds nothing).

use alloc::vec::Vec;

use diagram_core::geometry::{Path, Seg, Xform};
use diagram_core::render::SoftItem;
use gfx::raster::Raster;
use gfx::{RULE_EVENODD, RULE_NONZERO};

/// the most mask pixels (a coarser mask past it)
const MAX_PIXELS: f64 = 4_000_000.0;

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
    pub(crate) fn make(ras: &mut Raster, s: &SoftItem, map: &Xform, area: [f64; 4]) -> Option<Mask> {
        let k = map.scale_factor();
        if !(k.is_finite() && k > 0.0) {
            return None;
        }
        let sigma = (s.blur * 0.5 * k).max(0.0);
        let reach = 3.0 * sigma;
        let half = s.stroke.as_ref().map_or(0.0, |st| (st.width * k).max(1.0) * 0.5);
        let hull = s.path.hull()?;
        let corners = [[hull[0], hull[1]], [hull[2], hull[1]], [hull[2], hull[3]], [hull[0], hull[3]]].map(|p| map.apply(p));
        let g = reach + half + 1.0;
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
        let mut px = alloc::vec![0u8; w * h];
        ras.lines_begin();
        let rule = match &s.stroke {
            None => {
                crate::direct::emit(ras, &s.path, &m);
                RULE_EVENODD
            }
            Some(_) => {
                stroke(ras, &s.path, &m, half / step);
                RULE_NONZERO
            }
        };
        if !ras.has_lines() {
            return None;
        }
        ras.fill_rows([0, 0, w as i32, h as i32], rule, &mut |y, x, cov| {
            let o = y as usize * w + x as usize;
            let n = cov.len().min(w.saturating_sub(x as usize));
            px[o..o + n].copy_from_slice(&cov[..n]);
        });
        blur(&mut px, w, h, sigma / step);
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

/// a path's line as quads along its pieces and discs at its points, all turning the same way
/// (filled non-zero: their union)
fn stroke(ras: &mut Raster, path: &Path, m: &Xform, half: f64) {
    let half = half.max(0.5);
    for sub in &path.subs {
        let mut pts = alloc::vec![m.apply(sub.start)];
        let mut prev = sub.start;
        for s in &sub.segs {
            match *s {
                Seg::Line(p) => pts.push(m.apply(p)),
                Seg::Cubic(a, b, p) => {
                    let (pa, pb, pc, pd) = (m.apply(prev), m.apply(a), m.apply(b), m.apply(p));
                    let len = dist(pa, pb) + dist(pb, pc) + dist(pc, pd);
                    let n = (crate::sqrt(len * 2.0) as usize + 1).clamp(1, 256);
                    for i in 1..=n {
                        pts.push(m.apply(diagram_core::geometry::cubic_at(prev, a, b, p, i as f64 / n as f64)));
                    }
                }
            }
            prev = s.end();
        }
        if sub.closed {
            pts.push(pts[0]);
        }
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let l = dist(a, b);
            if l > 1e-9 {
                let n = [-(b[1] - a[1]) / l * half, (b[0] - a[0]) / l * half];
                poly(ras, &[[a[0] + n[0], a[1] + n[1]], [b[0] + n[0], b[1] + n[1]], [b[0] - n[0], b[1] - n[1]], [a[0] - n[0], a[1] - n[1]]]);
            }
        }
        for p in &pts {
            let disc: Vec<[f64; 2]> = CIRCLE.iter().map(|c| [p[0] + c[0] * half, p[1] + c[1] * half]).collect();
            poly(ras, &disc);
        }
    }
}

/// twelve points on the unit circle
const CIRCLE: [[f64; 2]; 12] = [
    [1.0, 0.0],
    [0.866_025_403_784_438_6, 0.5],
    [0.5, 0.866_025_403_784_438_6],
    [0.0, 1.0],
    [-0.5, 0.866_025_403_784_438_6],
    [-0.866_025_403_784_438_6, 0.5],
    [-1.0, 0.0],
    [-0.866_025_403_784_438_6, -0.5],
    [-0.5, -0.866_025_403_784_438_6],
    [0.0, -1.0],
    [0.5, -0.866_025_403_784_438_6],
    [0.866_025_403_784_438_6, -0.5],
];

/// a closed polygon, turned so that its signed area is positive
fn poly(ras: &mut Raster, q: &[[f64; 2]]) {
    let n = q.len();
    let area: f64 = (0..n).map(|i| q[i][0] * q[(i + 1) % n][1] - q[(i + 1) % n][0] * q[i][1]).sum();
    for i in 0..n {
        let (a, b) = if area >= 0.0 { (q[i], q[(i + 1) % n]) } else { (q[(i + 1) % n], q[i]) };
        ras.emit_line(a[0] as f32, a[1] as f32, b[0] as f32, b[1] as f32);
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

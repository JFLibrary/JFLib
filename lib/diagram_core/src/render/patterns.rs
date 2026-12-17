// patterns -- (JD50, MS-11) masters as patterns: line patterns, line ends and fill patterns that a
// shape names with USE("NameU") in LinePattern, BeginArrow / EndArrow or FillPattern, drawn the way
// the master's PatternFlags ask (Visio's Master.PatternFlags, diagram_io::stencil PF_*)
//
//   line pattern (PatternFlags & 1): the mode in bits 0x30 -- 0x00 the tiles bent along the line,
//     0x10 tiles on each straight piece (JD38's way), 0x20 one tile stretched along the whole line,
//     0x30 tiles with the line itself drawn under them; 0x40 the tile at the master's own size,
//     without it squeezed so that its height is the line's weight (measured in JD38: 49 = 0x31)
//   line end (PatternFlags & 2): 0x100 upright (not turned with the line); its size is the master's
//   fill pattern (PatternFlags & 4): 0x0000 tiles over the shape's area from its lower left corner,
//     0x1000 one copy in its middle, 0x2000 one copy stretched over its box; cut to the area (the
//     fills by geom::region's intersection, the lines piece by piece); in the master's own colours
//     and line weight, with no ground under it (Visio 16, measured 2026-12-08: a red FillForegnd, a
//     yellow FillBkgnd and a green line of the shape change nothing in the pattern, the page shows
//     between its tiles)
//
// A fill pattern of more than MAX_TILES tiles is left out (a tiny master over a large shape).

use alloc::vec::Vec;

use geom::region::{self, FillRule, Operand};

use super::{Builder, Outline, Paint, Role, Stroke};
use crate::cell::Formula;
use crate::document::{Owner, ShapeRef, SheetRef};
use crate::geometry::{Path, Seg, Sub, Xform};
use crate::names;
use crate::sheet::CellAddr;

const MAX_TILES: usize = 4000;

/// a pattern master's geometry: one tile from x = 0 along, y across
pub(super) struct Tile {
    pub fill: Path,
    pub line: Path,
    pub w: f64,
    pub h: f64,
    pub flags: u32,
    /// the master's line weight (fill patterns draw their lines with it)
    pub weight: f64,
    /// the master shape's fill and line colour (None: no fill, no line)
    pub fill_color: Option<u32>,
    pub line_color: Option<u32>,
}

// a path's sub-paths as polylines (curves cut into 16)
fn polylines(p: &Path) -> Vec<(Vec<[f64; 2]>, bool)> {
    p.subs
        .iter()
        .map(|s| {
            let mut pts = Vec::new();
            s.flatten(16, &mut pts);
            (pts, s.closed)
        })
        .collect()
}

fn from_points(pts: &[[f64; 2]], closed: bool) -> Option<Sub> {
    let (&first, rest) = pts.split_first()?;
    Some(Sub { start: first, segs: rest.iter().map(|&p| Seg::Line(p)).collect(), closed })
}

// a point of the polyline at length s from its start (clamped), with the unit direction there
fn at_length(pts: &[[f64; 2]], cum: &[f64], s: f64) -> ([f64; 2], [f64; 2]) {
    let n = pts.len();
    if n < 2 {
        return (pts.first().copied().unwrap_or([0.0, 0.0]), [1.0, 0.0]);
    }
    let s = s.clamp(0.0, cum[n - 1]);
    let i = cum.partition_point(|&c| c < s).clamp(1, n - 1);
    let (a, b) = (pts[i - 1], pts[i]);
    let len = cum[i] - cum[i - 1];
    let u = if len > 1e-12 { [(b[0] - a[0]) / len, (b[1] - a[1]) / len] } else { [1.0, 0.0] };
    let t = s - cum[i - 1];
    ([a[0] + u[0] * t, a[1] + u[1] * t], u)
}

// the tile's points bent onto the polyline: x * kx from length s0 along, y * ky across (left of
// the way is +y)
fn bend(tile: &Path, pts: &[[f64; 2]], cum: &[f64], s0: f64, kx: f64, ky: f64) -> Path {
    let mut out = Path::default();
    for (poly, closed) in polylines(tile) {
        // each piece cut into 16, so that it follows the way's corners
        let mut fine: Vec<[f64; 2]> = Vec::with_capacity(poly.len() * 16);
        for w in poly.windows(2) {
            for k in 0..16 {
                let t = k as f64 / 16.0;
                fine.push([w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t]);
            }
        }
        if let Some(&last) = poly.last() {
            fine.push(last);
        }
        let mapped: Vec<[f64; 2]> = fine
            .iter()
            .map(|p| {
                let (q, u) = at_length(pts, cum, s0 + p[0] * kx);
                [q[0] - u[1] * p[1] * ky, q[1] + u[0] * p[1] * ky]
            })
            .collect();
        if let Some(s) = from_points(&mapped, closed) {
            out.subs.push(s);
        }
    }
    out
}

fn cumulative(pts: &[[f64; 2]]) -> Vec<f64> {
    let mut cum = Vec::with_capacity(pts.len());
    let mut acc = 0.0;
    for (i, p) in pts.iter().enumerate() {
        if i > 0 {
            acc += super::dist(pts[i - 1], *p);
        }
        cum.push(acc);
    }
    cum
}

// whether p lies inside the polygons (even-odd)
fn inside(polys: &[Vec<[f64; 2]>], p: [f64; 2]) -> bool {
    let mut odd = false;
    for poly in polys {
        let n = poly.len();
        for i in 0..n {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
                odd = !odd;
            }
        }
    }
    odd
}

// the pieces of polyline `line` inside the polygons
fn clip_line(line: &[[f64; 2]], polys: &[Vec<[f64; 2]>], out: &mut Path) {
    let mut cur: Vec<[f64; 2]> = Vec::new();
    for w in line.windows(2) {
        let (a, b) = (w[0], w[1]);
        let mut ts: Vec<f64> = alloc::vec![0.0, 1.0];
        for poly in polys {
            let n = poly.len();
            for i in 0..n {
                let (c, d) = (poly[i], poly[(i + 1) % n]);
                let r = [b[0] - a[0], b[1] - a[1]];
                let s = [d[0] - c[0], d[1] - c[1]];
                let den = r[0] * s[1] - r[1] * s[0];
                if den.abs() < 1e-15 {
                    continue;
                }
                let q = [c[0] - a[0], c[1] - a[1]];
                let t = (q[0] * s[1] - q[1] * s[0]) / den;
                let u = (q[0] * r[1] - q[1] * r[0]) / den;
                if t > 0.0 && t < 1.0 && (0.0..=1.0).contains(&u) {
                    ts.push(t);
                }
            }
        }
        ts.sort_by(|x, y| x.partial_cmp(y).unwrap_or(core::cmp::Ordering::Equal));
        for k in ts.windows(2) {
            let (t0, t1) = (k[0], k[1]);
            if t1 - t0 < 1e-12 {
                continue;
            }
            let p = |t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            if inside(polys, p((t0 + t1) * 0.5)) {
                if cur.is_empty() {
                    cur.push(p(t0));
                }
                cur.push(p(t1));
            } else if cur.len() > 1 {
                if let Some(s) = from_points(&cur, false) {
                    out.subs.push(s);
                }
                cur.clear();
            } else {
                cur.clear();
            }
        }
    }
    if cur.len() > 1 {
        if let Some(s) = from_points(&cur, false) {
            out.subs.push(s);
        }
    }
}

impl Builder<'_, '_> {
    /// the pattern master that cell `cell` of `sheet` names with USE("NameU"), when its
    /// PatternFlags has `kind` (1 line pattern, 2 line end, 4 fill pattern): its tile with the line
    /// (or the end's pin, a fill pattern's lower left corner) at y = 0, x from 0
    pub(super) fn pattern_tile(&self, sheet: SheetRef, cell: &str, kind: u32) -> Option<Tile> {
        let sym = self.sym(cell)?;
        let r = self.doc.resolve(sheet, &CellAddr::single(sym));
        let name = match r.formula() {
            Formula::Expr(f) if self.doc.str(f).trim_start().get(..4).is_some_and(|h| h.eq_ignore_ascii_case("USE(")) => crate::structure::master_name(self.doc.str(f)),
            _ => return None,
        };
        let m = self.doc.master_by_name_u(&name)?;
        let master = self.doc.master(m)?;
        let flags = self.doc.sym("PatternFlags").and_then(|k| crate::page::attr(&master.header.attrs, k)).and_then(|v| self.doc.str(v).trim().parse::<u32>().ok()).unwrap_or(0);
        // (JD38) a line pattern of older files without the type bit is still one
        if flags & 7 != 0 && flags & kind == 0 {
            return None;
        }
        let slot = master.master_shape()?;
        let ms = SheetRef::Shape(ShapeRef { owner: Owner::Master(m), slot });
        let w = self.num_sym(ms, names::WIDTH).filter(|v| *v > 1e-6)?;
        let h = self.num_sym(ms, names::HEIGHT).unwrap_or(0.0);
        let ly = if kind == 4 { 0.0 } else { self.num(ms, "LocPinY").unwrap_or(h * 0.5) };
        let weight = self.num(ms, "LineWeight").unwrap_or(1.0 / 96.0);
        let fill_color = (self.num(ms, "FillPattern").unwrap_or(1.0) != 0.0).then(|| super::with_alpha(self.color_cell(ms, None, "FillForegnd", 100, 0xFFFFFF), self.num(ms, "FillForegndTrans").unwrap_or(0.0)));
        let line_color = (self.num(ms, "LinePattern").unwrap_or(1.0) != 0.0).then(|| super::with_alpha(self.color_cell(ms, None, "LineColor", 100, 0x000000), self.num(ms, "LineColorTrans").unwrap_or(0.0)));
        let Outline { fill, line, .. } = self.outlines(ms, w, h);
        let at = Xform { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: -ly };
        Some(Tile { fill: fill.map(&at), line: line.map(&at), w, h, flags, weight, fill_color, line_color })
    }

    /// a line pattern's tiles along `line` (see the head of this file): the line under them for
    /// 0x30; false when the mode is JD38's tiles (the caller draws them)
    pub(super) fn line_pattern(&mut self, r: ShapeRef, line: &Path, t: &Tile, st: &Stroke) {
        let mode = t.flags & 0x30;
        if mode == 0x30 {
            self.push_stroke(r, Role::Shape, line.clone(), st.clone());
        }
        // not scaled: the tile's height on the line's weight
        let k = if t.flags & 0x40 == 0 && t.flags & 1 != 0 && t.h > 1e-9 { st.width.max(1.0 / 96.0) / t.h } else { 1.0 };
        let scale = Xform { a: k, b: 0.0, c: 0.0, d: k, e: 0.0, f: 0.0 };
        let (fill, stroke, w) = (t.fill.map(&scale), t.line.map(&scale), t.w * k);
        if mode == 0x10 || mode == 0x30 {
            self.tiles(r, line, &(fill, stroke, w), st);
            return;
        }
        let mut f_out = Path::default();
        let mut s_out = Path::default();
        for sub in &line.subs {
            let mut pts: Vec<[f64; 2]> = Vec::new();
            sub.flatten(16, &mut pts);
            let cum = cumulative(&pts);
            let len = cum.last().copied().unwrap_or(0.0);
            if !(len > 1e-9) {
                continue;
            }
            if mode == 0x20 {
                // one tile stretched along the whole way
                let kx = len / w;
                f_out.subs.extend(bend(&fill, &pts, &cum, 0.0, kx, 1.0).subs);
                s_out.subs.extend(bend(&stroke, &pts, &cum, 0.0, kx, 1.0).subs);
            } else {
                // whole tiles bent along the way, stretched a little to fill it
                let n = ((len / w + 0.5) as usize).max(1);
                let kx = len / (n as f64 * w);
                for i in 0..n {
                    let s0 = i as f64 * w * kx;
                    f_out.subs.extend(bend(&fill, &pts, &cum, s0, kx, 1.0).subs);
                    s_out.subs.extend(bend(&stroke, &pts, &cum, s0, kx, 1.0).subs);
                }
            }
        }
        if !f_out.is_empty() {
            self.push_fill(r, Role::Shape, f_out, Paint::Solid(st.color));
        }
        if !s_out.is_empty() {
            self.push_stroke(r, Role::Shape, s_out, Stroke { dash: Vec::new(), ..st.clone() });
        }
    }

    /// a fill pattern over `area` (page inches) in the master's colours (see the head of this file)
    pub(super) fn fill_pattern(&mut self, r: ShapeRef, area: &Path, t: &Tile) {
        let Some(bb) = area.hull() else { return };
        let (bw, bh) = (bb[2] - bb[0], bb[3] - bb[1]);
        let mode = t.flags & 0x3000;
        let mut places: Vec<Xform> = Vec::new();
        match mode {
            0x1000 => places.push(Xform { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: bb[0] + (bw - t.w) * 0.5, f: bb[1] + (bh - t.h) * 0.5 }),
            0x2000 => {
                let (kx, ky) = (bw / t.w, if t.h > 1e-9 { bh / t.h } else { 1.0 });
                places.push(Xform { a: kx, b: 0.0, c: 0.0, d: ky, e: bb[0], f: bb[1] });
            }
            _ => {
                let th = if t.h > 1e-9 { t.h } else { t.w };
                let (nx, ny) = (crate::formula::math::ceil(bw / t.w) as usize, crate::formula::math::ceil(bh / th) as usize);
                if nx.saturating_mul(ny) > MAX_TILES {
                    return;
                }
                for j in 0..ny {
                    for i in 0..nx {
                        places.push(Xform { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: bb[0] + i as f64 * t.w, f: bb[1] + j as f64 * th });
                    }
                }
            }
        }
        let polys: Vec<Vec<[f64; 2]>> = polylines(area).into_iter().filter(|(p, _)| p.len() > 2).map(|(p, _)| p).collect();
        if polys.is_empty() {
            return;
        }
        // the fills: the tiles' areas cut to the shape's area
        let mut tiles: Vec<Vec<[f64; 2]>> = Vec::new();
        for m in &places {
            for (p, closed) in polylines(&t.fill.map(m)) {
                if closed && p.len() > 2 {
                    tiles.push(p);
                }
            }
        }
        if let (false, Some(fg)) = (tiles.is_empty(), t.fill_color) {
            if let Ok(cut) = region::intersection(&[Operand::closed(tiles), Operand::closed(polys.clone())], FillRule::EvenOdd) {
                let mut f = Path::default();
                for c in cut {
                    if let Some(s) = from_points(&c.points, true) {
                        f.subs.push(s);
                    }
                }
                if !f.is_empty() {
                    self.push_fill(r, Role::Shape, f, Paint::Solid(fg));
                }
            }
        }
        // the lines, piece by piece
        let mut l = Path::default();
        for m in &places {
            for (p, closed) in polylines(&t.line.map(m)) {
                let mut p = p;
                if closed {
                    if let Some(&first) = p.first() {
                        p.push(first);
                    }
                }
                clip_line(&p, &polys, &mut l);
            }
        }
        if let (false, Some(lc)) = (l.is_empty(), t.line_color) {
            let st = Stroke { color: lc, width: t.weight, dash: Vec::new(), cap: super::Cap::Round, join: super::Join::Round };
            self.push_stroke(r, Role::Shape, l, st);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::cell::Value;
    use crate::document::{DocKind, Document};
    use crate::edit::Transaction;
    use crate::render::{self, ItemKind};
    use crate::shape::ShapeKind;
    use crate::units::Unit;

    // a rectangle w x h on `owner` with its geometry
    fn rect(tx: &mut Transaction, owner: Owner, pin: [f64; 2], w: f64, h: f64) -> ShapeRef {
        let s = tx.add_shape(owner, None, ShapeKind::Shape).unwrap();
        let sh = SheetRef::Shape(s);
        for (c, v) in [("PinX", pin[0]), ("PinY", pin[1]), ("Width", w), ("Height", h), ("LocPinX", w / 2.0), ("LocPinY", h / 2.0)] {
            let a = tx.single(c);
            tx.set_constant(sh, &a, Value::Num(v), Some(Unit::Inches)).unwrap();
        }
        let sk = tx.add_section(sh, "Geometry").unwrap();
        for (kind, x, y) in [("MoveTo", 0.0, 0.0), ("LineTo", w, 0.0), ("LineTo", w, h), ("LineTo", 0.0, h), ("LineTo", 0.0, 0.0)] {
            let row = tx.add_row(sh, sk, None, Some(kind)).unwrap();
            for (c, v) in [("X", x), ("Y", y)] {
                let k = tx.intern(c);
                tx.set_constant(sh, &CellAddr::row(sk, row, k), Value::Num(v), Some(Unit::Inches)).unwrap();
            }
        }
        s
    }

    // a page with a 2 x 1 rectangle whose FillPattern names a master of 0.2 x 0.2 with these flags
    fn filled(flags: u32) -> (usize, usize) {
        let mut doc = Document::new(DocKind::Drawing);
        let mut tx = doc.transaction("t");
        let page = tx.add_page("P", "P", false, None).unwrap();
        let m = tx.add_master("Dots", "Dots").unwrap();
        rect(&mut tx, Owner::Master(m), [0.05, 0.05], 0.1, 0.1);
        let mut h = tx.doc().master(m).unwrap().header.clone();
        let (k, v) = (tx.intern("PatternFlags"), tx.intern(&alloc::format!("{flags}")));
        h.attrs.push((k, v));
        tx.set_master_header(m, h).unwrap();
        let s = rect(&mut tx, Owner::Page(page), [2.0, 1.0], 2.0, 1.0);
        let a = tx.single("FillPattern");
        tx.set_formula(SheetRef::Shape(s), &a, "USE(\"Dots\")").unwrap();
        tx.commit();
        let d = render::build(&doc, page, &mut render::ApproxMeasure, &render::Options::default());
        let n = |f: fn(&ItemKind) -> bool| d.items.iter().filter(|i| f(&i.kind)).count();
        (n(|k| matches!(k, ItemKind::Fill { .. })), n(|k| matches!(k, ItemKind::Stroke { .. })))
    }

    #[test]
    fn a_fill_pattern_master_fills_the_area() {
        // the tiles' fills and lines (one item each, no ground) and the shape's line; a centred one too
        assert_eq!(filled(4), (1, 2));
        assert_eq!(filled(4 | 0x1000), (1, 2));
        // a master that is a line pattern is no fill pattern: the plain fill and line
        assert_eq!(filled(1), (1, 1));
    }

    #[test]
    fn a_line_is_cut_to_a_square() {
        let sq = alloc::vec![alloc::vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]];
        let mut out = Path::default();
        clip_line(&[[-1.0, 0.5], [2.0, 0.5]], &sq, &mut out);
        assert_eq!(out.subs.len(), 1);
        let s = &out.subs[0];
        assert!((s.start[0] - 0.0).abs() < 1e-9 && (s.end()[0] - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_tile_bends_along_a_corner() {
        let pts = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]];
        let cum = cumulative(&pts);
        let (p, u) = at_length(&pts, &cum, 1.5);
        assert!((p[0] - 1.0).abs() < 1e-9 && (p[1] - 0.5).abs() < 1e-9 && u == [0.0, 1.0]);
        let tile = Path { subs: alloc::vec![Sub { start: [0.0, 0.1], segs: alloc::vec![Seg::Line([2.0, 0.1])], closed: false }] };
        let b = bend(&tile, &pts, &cum, 0.0, 1.0, 1.0);
        // left of the way: up on the first leg, to the left on the second
        assert!((b.subs[0].start[1] - 0.1).abs() < 1e-9);
        assert!((b.subs[0].end()[0] - 0.9).abs() < 1e-9);
    }
}

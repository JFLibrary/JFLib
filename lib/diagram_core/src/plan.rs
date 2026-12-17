// plan -- (JD31) walls, rooms and the doors, windows and openings in them (SH-213, FEATURES 4.12
// "Andocken und Einrasten: Türen/Fenster in Wände, Wände untereinander")
//
//   axis_section(doc, s) / thickness(doc, s)   a wall's or room's axis (the number of a Geometry
//                                    section, User.JFD_WallAxis) and its thickness
//                                    (User.JFD_WallThickness)
//   opening_kind(doc, s) -> Option<u8>         User.JFD_Opening: 1 door, 2 window, 3 opening
//   dock_kind(doc, s) -> f64          (JD44) User.JFD_DockKind: which walls and openings belong
//                                    together (0 or none: building walls, 1: air ducts; (JD48) 7:
//                                    roads, 8: metro lines of the map stencils)
//   Axis / axes(doc, s)              the straight pieces of a wall's axis on the page
//   Fit / fit(doc, owner, s, reach)  where an opening would sit: the nearest piece of an axis its
//                                    middle lies on (within half the thickness and `reach`), its
//                                    ends there at its present width
//   dock(tx, eng, owner, s, reach)   ... and put it there: a connection point on the axis under each
//                                    end (made, or one there is), both ends glued to them, Height =
//                                    GUARD(Sheet.N!User.JFD_WallThickness); not over a wall: the
//                                    opening lets go of the old one (its Height a constant)
//   join(tx, eng, owner, s, reach)   a wall's free ends that lie on another wall: glued to a point
//                                    there (one it has within `reach`, else a new one on its axis)
//   loosen(tx, eng, &moving)         before a move: openings and walls let go of what does not
//                                    move along (Visio's unglue when a glued 1-D shape is dragged)
//   docked(tx, eng, owner, shapes, reach)   after a drop or a move: dock the openings, join the
//                                    walls (the app's hook, plan_ui.rs)
//   tidy(tx, eng, wall)              the axis points nothing is glued to any more go
//   forget(tx, eng, owner, &deleted) (glue::detach) before walls are deleted: the openings in them
//                                    keep their thickness as a constant
//   wall_edges(doc, shapes, min, tol) (JD51) Plan › In Wände konvertieren: the straight edges of
//                                    the shapes' outlines on the page, shared ones once
//   lay_wall(tx, eng, wall, a, b)    (JD51) a wall's ends free at a and b (join them afterwards)
//
// The masters are stencils/walls (make_walls.py; stencils/README.md "Pläne und Grundrisse"): a
// wall is a 1-D shape on its axis, a room a 2-D shape whose axis is a rectangle; the axis is a
// Geometry section that is not shown, so the app finds it in any shape that names it.  An opening
// is a 1-D shape across the opening, its Height the wall's thickness.
//
// What the file records is Visio's own (glue.rs): the ends of an opening are glued statically to
// connection points of the wall (PAR(PNT(Sheet.N!Connections.Xk,...)), a Connect each), so Visio
// moves and turns the opening with the wall without any code.  A point on the axis keeps its
// distance from the start of its piece: X = Geometry<n>.X<a> + d*(X<b>-X<a>)/|b-a| (Y alike), so a
// door stays where it is when the wall grows at its end, and a room's door moves with its wall
// when the room is resized.  The opening's Height reads the wall's thickness by a formula
// (Sheet.N!User.JFD_WallThickness): a thicker wall takes its openings along, in Visio too.
//
// Glue never runs in a circle: a wall's end does not glue to a wall that is glued to it (directly
// or over others).
//
// (JD44) The air ducts of the building services stencils (stencils/hvac_ducts) are walls of another
// kind (User.JFD_DockKind 1): dampers, silencers and the parts of a control diagram dock into
// them as doors do into walls, but a door never docks into a duct nor a damper into a wall; walls
// join walls of their own kind only, and a duct's end only to a connection point of another duct
// (end to end), never onto its axis (a duct running into the side of another one would draw
// through it: a branch is a fitting).
//
// (JD48) The roads and metro lines of the map stencils (stencils/map_roads, map_transport,
// map_metro) are walls of kinds 7 and 8: a road's end joins the end of another road or its axis (a
// junction, like a wall's T), junction shapes carry an axis and points at their arms, and stations,
// bridges and road breaks dock into them as openings.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::cell::{Formula, Value};
use crate::document::{Document, Owner, ShapeRef, SheetRef};
use crate::edit::{EditError, Transaction};
use crate::formula::Engine;
use crate::geometry::{sqrt, Seg};
use crate::glue::{self, End, Target};
use crate::names;
use crate::ops::text;
use crate::pointglue;
use crate::sheet::CellAddr;
use crate::structure;

/// a straight piece of a wall's axis on the page
#[derive(Copy, Clone, PartialEq, Debug)]
pub struct Axis {
    /// its start and end (page)
    pub a: [f64; 2],
    pub b: [f64; 2],
    /// the Geometry section (1 for Geometry1) and the rows (IX) of its start and end
    pub section: u32,
    pub row_a: u32,
    pub row_b: u32,
}

impl Axis {
    fn len(&self) -> f64 {
        let d = [self.b[0] - self.a[0], self.b[1] - self.a[1]];
        sqrt(d[0] * d[0] + d[1] * d[1])
    }

    fn at(&self, t: f64) -> [f64; 2] {
        let l = self.len().max(1e-12);
        [self.a[0] + (self.b[0] - self.a[0]) * t / l, self.a[1] + (self.b[1] - self.a[1]) * t / l]
    }

    // the distance along it of the foot of p, and how far p is off it
    fn project(&self, p: [f64; 2]) -> (f64, f64) {
        let l = self.len().max(1e-12);
        let u = [(self.b[0] - self.a[0]) / l, (self.b[1] - self.a[1]) / l];
        let v = [p[0] - self.a[0], p[1] - self.a[1]];
        (v[0] * u[0] + v[1] * u[1], (v[0] * u[1] - v[1] * u[0]).abs())
    }
}

/// where an opening sits in a wall
#[derive(Copy, Clone, PartialEq, Debug)]
pub struct Fit {
    pub wall: ShapeRef,
    pub axis: Axis,
    /// the distances along the axis piece of Begin and End
    pub d: [f64; 2],
}

const AXIS_CELL: &str = "JFD_WallAxis";
const THICK_CELL: &str = "JFD_WallThickness";
const OPENING_CELL: &str = "JFD_Opening";
const KIND_CELL: &str = "JFD_DockKind";
/// (JD44) the kind of the air ducts: their ends join end to end only
const KIND_DUCT: f64 = 1.0;

/// (JD44) the kind of a wall or opening (User.JFD_DockKind; 0 without the cell: building walls,
/// doors and windows; 1: air ducts and what sits in them; (JD47) 2 fences and garden walls with
/// their gates, 3 ways and roads with their crossings, 4 hedges, 5 road markings, 6 streams; (JD48)
/// 7 roads of the maps, 8 metro lines): only the same kind docks and joins
pub fn dock_kind(doc: &Document, s: ShapeRef) -> f64 {
    structure::user_num(doc, s, KIND_CELL).unwrap_or(0.0)
}

/// the number of a wall's axis section (Geometry<n>), None: no wall
pub fn axis_section(doc: &Document, s: ShapeRef) -> Option<u32> {
    let n = structure::user_num(doc, s, AXIS_CELL)?;
    (n >= 1.0).then_some(n as u32)
}

/// a wall's thickness (drawing units)
pub fn thickness(doc: &Document, s: ShapeRef) -> Option<f64> {
    structure::user_num(doc, s, THICK_CELL)
}

/// an opening's kind: 1 door, 2 window, 3 opening (None: no opening)
pub fn opening_kind(doc: &Document, s: ShapeRef) -> Option<u8> {
    let k = structure::user_num(doc, s, OPENING_CELL)?;
    (k >= 1.0 && glue::is_one_d(doc, s)).then_some(k as u8)
}

/// the straight pieces of a wall's axis on the page (none for an arc)
pub fn axes(doc: &Document, s: ShapeRef) -> Vec<Axis> {
    let mut out = Vec::new();
    let Some(n) = axis_section(doc, s) else { return out };
    let sheet = SheetRef::Shape(s);
    let num = |c| doc.resolve(sheet, &CellAddr::single(c)).num().unwrap_or(0.0);
    let (w, h) = (num(names::WIDTH), num(names::HEIGHT));
    let m = doc.page_xform(s);
    for (g, tags) in doc.geometry_tagged(sheet, w, h) {
        if g.index + 1 != n {
            continue;
        }
        for (sub, tags) in g.path.subs.iter().zip(&tags) {
            let mut p = sub.start;
            for (seg, &row) in sub.segs.iter().zip(tags) {
                let Seg::Line(q) = *seg else {
                    p = seg.end();
                    continue;
                };
                if row >= 1 {
                    out.push(Axis { a: m.apply(p), b: m.apply(q), section: n, row_a: row - 1, row_b: row });
                }
                p = q;
            }
        }
    }
    out
}

// the shapes of the owner that are walls of `kind` (top level, not deleted), but not `skip`
fn walls(doc: &Document, owner: Owner, skip: ShapeRef, kind: f64) -> Vec<ShapeRef> {
    doc.top_shapes(owner)
        .filter(|&s| s != skip && doc.shape(s).is_some_and(|x| !x.is_deleted()) && axis_section(doc, s).is_some() && dock_kind(doc, s) == kind)
        .collect()
}

/// where opening `s` would sit: the nearest axis piece of a wall that its middle lies on (within
/// half the wall's thickness and `reach`, drawing units), its width kept and the opening kept
/// inside the piece; Begin towards the piece's start when the opening points that way
pub fn fit(doc: &Document, owner: Owner, s: ShapeRef, reach: f64) -> Option<Fit> {
    opening_kind(doc, s)?;
    let (b, e) = glue::ends(doc, s)?;
    let m = [(b[0] + e[0]) * 0.5, (b[1] + e[1]) * 0.5];
    let w = sqrt((e[0] - b[0]) * (e[0] - b[0]) + (e[1] - b[1]) * (e[1] - b[1]));
    let mut best: Option<(f64, Fit)> = None;
    for wall in walls(doc, owner, s, dock_kind(doc, s)) {
        let t = thickness(doc, wall).unwrap_or(0.0).abs();
        for ax in axes(doc, wall) {
            let l = ax.len();
            if l + 1e-9 < w {
                continue;
            }
            let (along, off) = ax.project(m);
            if off > t * 0.5 + reach || along < -reach || along > l + reach {
                continue;
            }
            let c = along.clamp(w * 0.5, l - w * 0.5);
            // the opening's direction along the piece
            let fwd = (e[0] - b[0]) * (ax.b[0] - ax.a[0]) + (e[1] - b[1]) * (ax.b[1] - ax.a[1]) >= 0.0;
            let d = if fwd { [c - w * 0.5, c + w * 0.5] } else { [c + w * 0.5, c - w * 0.5] };
            if best.as_ref().is_none_or(|(o, _)| off < *o) {
                best = Some((off, Fit { wall, axis: ax, d }));
            }
        }
    }
    best.map(|(_, f)| f)
}

fn num(v: f64) -> String {
    text::num(v)
}

// the formulas of a point at distance d (inches) along an axis piece, in the wall's local
// coordinates
fn point_formulas(ax: &Axis, d: f64) -> (String, String) {
    let (n, a, b) = (ax.section, ax.row_a, ax.row_b);
    let dx = format!("(Geometry{n}.X{b}-Geometry{n}.X{a})");
    let dy = format!("(Geometry{n}.Y{b}-Geometry{n}.Y{a})");
    let len = format!("MAX(SQRT({dx}^2+{dy}^2),0.0001 in)");
    (format!("Geometry{n}.X{a}+{} in*{dx}/{len}", num(d)), format!("Geometry{n}.Y{a}+{} in*{dy}/{len}", num(d)))
}

// whether a connection row of `wall` is one of ours on its axis (its X reads the axis section)
fn is_axis_point(doc: &Document, wall: ShapeRef, row: u32, n: u32) -> bool {
    let Some(key) = glue::point_key(doc, wall, row) else { return false };
    let (Some(sec), Some(x)) = (doc.sym("Connection"), doc.sym("X")) else { return false };
    let r = doc.resolve(SheetRef::Shape(wall), &CellAddr::row(crate::sheet::SecKey::one(sec), key, x));
    match r.cell.map(|c| c.formula) {
        Some(Formula::Expr(f)) => doc.str(f).starts_with(&format!("Geometry{n}.X")) && r.source == Some(SheetRef::Shape(wall)),
        _ => false,
    }
}

// a connection point of `wall` at page point p (within a hair), else a new one on the axis
fn point_at(tx: &mut Transaction, eng: &mut Engine, wall: ShapeRef, ax: &Axis, d: f64) -> Result<u32, EditError> {
    let p = ax.at(d);
    let near = 1e-4;
    if let Some(c) = glue::connection_points(tx.doc(), wall).into_iter().find(|c| (c.at[0] - p[0]).abs() < near && (c.at[1] - p[1]).abs() < near && c.kind != 1) {
        return Ok(c.row);
    }
    let (x, y) = point_formulas(ax, d);
    pointglue::add_point_formulas(tx, eng, wall, &x, &y)
}

// the shape an opening's Height formula names (GUARD(Sheet.N!User.JFD_WallThickness))
fn wall_of(doc: &Document, s: ShapeRef) -> Option<ShapeRef> {
    let r = doc.resolve(SheetRef::Shape(s), &CellAddr::single(names::HEIGHT));
    let Formula::Expr(f) = r.cell?.formula else { return None };
    let f = doc.str(f);
    let i = f.find("Sheet.")? + 6;
    let id: u32 = f[i..].chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().ok()?;
    doc.top_shapes(s.owner).find(|&w| doc.shape(w).is_some_and(|x| x.id() == id))
}

/// put opening `s` into the wall it lies on (fit): both ends glued to points on the axis, its
/// Height the wall's thickness by formula; over no wall it lets go of the wall it had (Height a
/// constant).  The wall it left keeps no points nothing is glued to (tidy).
pub fn dock(tx: &mut Transaction, eng: &mut Engine, owner: Owner, s: ShapeRef, reach: f64) -> Result<Option<Fit>, EditError> {
    if opening_kind(tx.doc(), s).is_none() {
        return Ok(None);
    }
    let old = wall_of(tx.doc(), s);
    let fit = fit(tx.doc(), owner, s, reach);
    let sheet = SheetRef::Shape(s);
    let height = CellAddr::single(names::HEIGHT);
    match fit {
        Some(f) => {
            let wid = tx.doc().shape(f.wall).map(|x| x.id()).ok_or(EditError::NoShape)?;
            let rb = point_at(tx, eng, f.wall, &f.axis, f.d[0])?;
            let re = point_at(tx, eng, f.wall, &f.axis, f.d[1])?;
            let (pb, pe) = (f.axis.at(f.d[0]), f.axis.at(f.d[1]));
            glue::glue(tx, eng, s, End::Begin, pb, Target::Point { shape: f.wall, row: rb })?;
            glue::glue(tx, eng, s, End::End, pe, Target::Point { shape: f.wall, row: re })?;
            // the opening's own guarded Height (an earlier wall's) goes first: a guard refuses to be set
            tx.inherit_cell(sheet, &height)?;
            tx.set_formula(sheet, &height, &format!("GUARD(Sheet.{wid}!User.{THICK_CELL})"))?;
            eng.recalc(tx, &[sheet])?;
        }
        None => {
            if old.is_some() {
                let h = tx.doc().resolve(sheet, &height).num().unwrap_or(0.0);
                tx.inherit_cell(sheet, &height)?;
                tx.set_constant(sheet, &height, Value::Num(h), None)?;
                eng.recalc(tx, &[sheet])?;
            }
        }
    }
    if let Some(w) = old.filter(|&w| fit.is_none_or(|f| f.wall != w)) {
        tidy(tx, eng, w)?;
    }
    if let Some(f) = fit {
        tidy(tx, eng, f.wall)?;
    }
    Ok(fit)
}

/// the axis points of `wall` that nothing is glued to any more are taken out (last first, so the
/// numbers of the others hold while it works)
pub fn tidy(tx: &mut Transaction, eng: &mut Engine, wall: ShapeRef) -> Result<(), EditError> {
    let Some(n) = axis_section(tx.doc(), wall) else { return Ok(()) };
    let used = glued_rows(tx.doc(), wall);
    let mut rows: Vec<u32> = glue::connection_points(tx.doc(), wall).into_iter().map(|c| c.row).filter(|&r| !used.contains(&r) && is_axis_point(tx.doc(), wall, r, n)).collect();
    rows.sort_unstable();
    for r in rows.into_iter().rev() {
        pointglue::delete_point(tx, eng, wall, r)?;
    }
    Ok(())
}

// the rows of `wall` some end is glued to
fn glued_rows(doc: &Document, wall: ShapeRef) -> Vec<u32> {
    let mut out = Vec::new();
    for s in doc.all_shapes(wall.owner) {
        if !glue::is_one_d(doc, s) {
            continue;
        }
        for t in glue::glued(doc, s) {
            if let Target::Point { shape, row } = t {
                if shape == wall {
                    out.push(row);
                }
            }
        }
    }
    out
}

// whether `from` is glued to `to`, directly or over other shapes (a wall must not glue to it then)
fn leads_to(doc: &Document, from: ShapeRef, to: ShapeRef) -> bool {
    let mut seen: Vec<ShapeRef> = Vec::new();
    let mut stack = alloc::vec![from];
    while let Some(s) = stack.pop() {
        if s == to {
            return true;
        }
        if seen.contains(&s) || seen.len() > 4096 {
            continue;
        }
        seen.push(s);
        for t in glue::glued(doc, s) {
            match t {
                Target::Point { shape, .. } | Target::Shape(shape) => stack.push(shape),
                Target::None => {}
            }
        }
    }
    false
}

/// the free ends of wall `s` (a 1-D wall) that lie on another wall: glued to a connection point
/// of it within `reach`, else to a new point on its axis -> how many ends it glued
pub fn join(tx: &mut Transaction, eng: &mut Engine, owner: Owner, s: ShapeRef, reach: f64) -> Result<u32, EditError> {
    let doc = tx.doc();
    if axis_section(doc, s).is_none() || !glue::is_one_d(doc, s) {
        return Ok(0);
    }
    let Some((b, e)) = glue::ends(doc, s) else { return Ok(0) };
    let glued = glue::glued(doc, s);
    let kind = dock_kind(doc, s);
    let mut n = 0;
    for (end, p, g) in [(End::Begin, b, glued[0]), (End::End, e, glued[1])] {
        if g != Target::None {
            continue;
        }
        let doc = tx.doc();
        let mut best: Option<(f64, ShapeRef, Option<u32>, Option<(Axis, f64)>)> = None;
        for w in walls(doc, owner, s, kind) {
            if leads_to(doc, w, s) {
                continue;
            }
            // a point of it near the end
            for c in glue::connection_points(doc, w) {
                let (dx, dy) = (c.at[0] - p[0], c.at[1] - p[1]);
                let dd = sqrt(dx * dx + dy * dy);
                if c.kind != 1 && dd <= reach && best.as_ref().is_none_or(|x| dd < x.0) {
                    best = Some((dd, w, Some(c.row), None));
                }
            }
            // its axis under the end (not for ducts: end to end only; (JD48) roads and metro lines join
            // onto an axis like walls: a junction)
            if kind == KIND_DUCT {
                continue;
            }
            let t = thickness(doc, w).unwrap_or(0.0).abs();
            for ax in axes(doc, w) {
                let (along, off) = ax.project(p);
                if along < 0.0 || along > ax.len() || off > t * 0.5 + reach {
                    continue;
                }
                // a point wins over the axis at the same distance
                let dd = off + reach * 0.5;
                if best.as_ref().is_none_or(|x| dd < x.0) {
                    best = Some((dd, w, None, Some((ax, along))));
                }
            }
        }
        let Some((_, w, row, on)) = best else { continue };
        let (row, at) = match (row, on) {
            (Some(r), _) => (r, glue::connection_points(tx.doc(), w).into_iter().find(|c| c.row == r).map_or(p, |c| c.at)),
            (None, Some((ax, along))) => (point_at(tx, eng, w, &ax, along)?, ax.at(along)),
            _ => continue,
        };
        glue::glue(tx, eng, s, end, at, Target::Point { shape: w, row })?;
        n += 1;
    }
    Ok(n)
}

/// before a move of `moving` (all that moves, structure::carried): an opening or 1-D wall among
/// them lets go of what it is glued to that does not move along, as Visio does when a glued 1-D
/// shape is dragged (ends at their places, constants) -> the shapes that let go; docked() puts them
/// in again where the move ends
pub fn loosen(tx: &mut Transaction, eng: &mut Engine, moving: &[ShapeRef]) -> Result<Vec<ShapeRef>, EditError> {
    let mut out = Vec::new();
    for &s in moving {
        let doc = tx.doc();
        let ours = opening_kind(doc, s).is_some() || (axis_section(doc, s).is_some() && glue::is_one_d(doc, s));
        if !ours {
            continue;
        }
        let Some((b, e)) = glue::ends(doc, s) else { continue };
        let g = glue::glued(doc, s);
        let mut let_go = false;
        for (end, p, t) in [(End::Begin, b, g[0]), (End::End, e, g[1])] {
            let target = match t {
                Target::Point { shape, .. } | Target::Shape(shape) => shape,
                Target::None => continue,
            };
            if moving.contains(&target) {
                continue;
            }
            glue::glue(tx, eng, s, end, p, Target::None)?;
            let_go = true;
        }
        if let_go {
            out.push(s);
        }
    }
    Ok(out)
}

/// (glue::detach) before `deleted` go: an opening whose Height reads one of them keeps the
/// thickness as a constant (its ends become constants in glue::detach)
pub fn forget(tx: &mut Transaction, eng: &mut Engine, owner: Owner, deleted: &[ShapeRef]) -> Result<(), EditError> {
    let open: Vec<ShapeRef> = {
        let doc = tx.doc();
        doc.all_shapes(owner).filter(|&s| !deleted.contains(&s) && opening_kind(doc, s).is_some() && wall_of(doc, s).is_some_and(|w| deleted.contains(&w))).collect()
    };
    let height = CellAddr::single(names::HEIGHT);
    for s in open {
        let sheet = SheetRef::Shape(s);
        let h = tx.doc().resolve(sheet, &height).num().unwrap_or(0.0);
        tx.inherit_cell(sheet, &height)?;
        tx.set_constant(sheet, &height, Value::Num(h), None)?;
        eng.recalc(tx, &[sheet])?;
    }
    Ok(())
}

/// after a drop or a move of `shapes`: openings dock into the walls they lie on, walls join the
/// walls their free ends lie on -> the shapes that changed (connectors and glued shapes follow in
/// the app)
pub fn docked(tx: &mut Transaction, eng: &mut Engine, owner: Owner, shapes: &[ShapeRef], reach: f64) -> Result<Vec<ShapeRef>, EditError> {
    let mut changed = Vec::new();
    for &s in shapes {
        if opening_kind(tx.doc(), s).is_some() {
            if dock(tx, eng, owner, s, reach)?.is_some() {
                changed.push(s);
            }
        } else if axis_section(tx.doc(), s).is_some() && glue::is_one_d(tx.doc(), s) && join(tx, eng, owner, s, reach)? > 0 {
            changed.push(s);
        }
    }
    Ok(changed)
}

// ---------------------------------------------------------------- (JD51) Plan › In Wände konvertieren

/// (JD51) the walls the outlines of `shapes` give: the straight edges of their shown geometry on
/// the page (shapeops::straight_edges), each at least `min` long, an edge two shapes share (either
/// way round, within `tol`) once, in the order of the shapes and their edges
pub fn wall_edges(doc: &Document, shapes: &[ShapeRef], min: f64, tol: f64) -> Vec<[[f64; 2]; 2]> {
    let near = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]).abs() <= tol && (p[1] - q[1]).abs() <= tol;
    let mut out: Vec<[[f64; 2]; 2]> = Vec::new();
    for &s in shapes {
        for e in crate::shapeops::straight_edges(doc, s) {
            let (dx, dy) = (e[1][0] - e[0][0], e[1][1] - e[0][1]);
            if sqrt(dx * dx + dy * dy) < min {
                continue;
            }
            if out.iter().any(|o| near(o[0], e[0]) && near(o[1], e[1]) || near(o[0], e[1]) && near(o[1], e[0])) {
                continue;
            }
            out.push(e);
        }
    }
    out
}

/// (JD51) a wall laid on an edge: its ends free at `a` and `b` (page coordinates, the pin follows);
/// join the walls afterwards (docked) so that their corners meet
pub fn lay_wall(tx: &mut Transaction, eng: &mut Engine, wall: ShapeRef, a: [f64; 2], b: [f64; 2]) -> Result<(), EditError> {
    if !glue::is_one_d(tx.doc(), wall) {
        return Err(EditError::Invalid);
    }
    glue::glue(tx, eng, wall, End::Begin, a, Target::None)?;
    glue::glue(tx, eng, wall, End::End, b, Target::None)
}

#[cfg(test)]
#[path = "plan_tests.rs"]
mod tests;

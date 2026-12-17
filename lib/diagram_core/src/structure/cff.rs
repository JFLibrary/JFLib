// structure::cff -- the cross-functional flowchart (ST-05): lanes and phases in a pool
//
//   find(doc, s) -> Option<Cff>        the flowchart a shape belongs to (the pool itself, one of
//                                      its lists, a lane, a phase, a shape in a lane)
//   pools(doc, owner)                  every flowchart of a page
//   layout(tx, eng, &cff)              lanes stacked, phases side by side across every lane,
//                                      the lists and the pool around them -> what moved
//   lanes(doc, &cff) / phases(doc, &cff)
//   create(tx, eng, &src, page, top_left, horizontal, lanes, phases, lang) -> Cff
//                                      (JD13) a new flowchart from the masters of stencil `src`
//                                      (JFDiagrammer's "cff"): pool, both lists, the lanes and
//                                      phases, laid out from `top_left`; create_with takes a
//                                      lane or phase already on the page along (a dropped one)
//   rtl(doc, &cff) / set_direction(tx, eng, &cff, rtl)   (JD52, RK-03) Richtung: left to right
//                                      or right to left (below)
//   reorient(tx, eng, &src, &cff, lang) -> (Cff, moved)  (JD52, RK-03) Ausrichtung of a
//                                      flowchart that is there: rebuilt in the other orientation
//   copy_to(tx, eng, &src, &cff, page, top_left, lang) -> Cff   (JD52, RK-03) Einfügen › Seite:
//                                      the same lanes and phases, empty, on another page
//
// Visio's structure, kept so that Visio recognises it (research in jd10-strukturen.md):
//
//   CFF Container   Container, categories "CFF Container", takes only "CFF List"; its heading
//                   is the title bar
//    ├ Swimlane List  List of the lanes (items: categories "Swimlane"), direction 2 (top to
//    │                bottom) for horizontal lanes, 0 for vertical ones
//    └ Phase List     List of the phases (items: "Phase"), the other direction
//   Swimlane        Container with its heading on the left (horizontal) or on top (vertical)
//   Separator       Container with its heading on top (horizontal) or on the left; it spans
//                   every lane, a shape in it is its member as well as its lane's
//
// Horizontal (lanes one above the other):
//
//   +--------------------------------------------+  title bar (the pool's heading, Ht)
//   |       | phase 1 heading  | phase 2 heading |  phase row (the phases' headings, Hp)
//   | lane1 |                  |                 |
//   +-------+------------------+-----------------+
//   | lane2 |                  |                 |
//   +--------------------------------------------+
//    Wl (the lanes' headings)
//
// The lanes keep their heights and share one width: the lane headings plus the phases (the last
// phase takes what is left), or the widest lane without phases.  The phases keep their widths
// and span the phase row and every lane.  Vertical flowcharts are the same turned: lanes side by
// side, the phases one above the other.  Lanes and phases carry their shapes; a shape in both
// moves by the larger of the two moves on each axis (once, not twice).
//
// (JD52) Right to left (Richtung, for writing that runs so): a horizontal flowchart has the lanes'
// headings on the right and the phases from right to left (the phase list's direction 1), a
// vertical one the lanes from right to left (the lane list's direction 1) and the phases'
// headings on the right.  The list directions are Visio's cells, so Visio's lists keep the order;
// the headings follow User.JFD_HeadingEdge of JFDiagrammer's lanes and phases (layout sets it).

use alloc::vec::Vec;

use super::*;
use crate::document::PageRef;
use crate::sheet::{RowKey, SecKey};
use crate::instance;

/// a cross-functional flowchart
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Cff {
    pub pool: ShapeRef,
    /// the list of the lanes and of the phases
    pub lane_list: Option<ShapeRef>,
    pub phase_list: Option<ShapeRef>,
    /// lanes one above the other (else side by side)
    pub horizontal: bool,
}

/// the categories of the parts
pub const CAT_POOL: &str = "CFF Container";
pub const CAT_LIST: &str = "CFF List";
pub const CAT_LANE: &str = "Swimlane";
pub const CAT_PHASE: &str = "Phase";

/// whether a shape is a flowchart's pool
pub fn is_pool(doc: &Document, s: ShapeRef) -> bool {
    is_container(doc, s) && has_category(doc, s, CAT_POOL)
}

/// the flowchart of a pool
pub fn of_pool(doc: &Document, pool: ShapeRef) -> Option<Cff> {
    if !is_pool(doc, pool) {
        return None;
    }
    let mut lane_list = None;
    let mut phase_list = None;
    for m in members(doc, pool) {
        if kind(doc, m) != Some(Kind::List) {
            continue;
        }
        let req = split_list(&user_text(doc, m, "msvSDListRequiredCategories").unwrap_or_default());
        if req.iter().any(|c| c.eq_ignore_ascii_case(CAT_LANE)) {
            lane_list = Some(m);
        } else if req.iter().any(|c| c.eq_ignore_ascii_case(CAT_PHASE)) {
            phase_list = Some(m);
        }
    }
    let horizontal = lane_list.and_then(|l| list(doc, l)).is_none_or(|i| !i.direction.horizontal());
    Some(Cff { pool, lane_list, phase_list, horizontal })
}

/// the flowchart a shape belongs to: the pool, a list of it, a lane, a phase, a shape inside
pub fn find(doc: &Document, s: ShapeRef) -> Option<Cff> {
    let mut seen = BTreeSet::new();
    let mut stack = alloc::vec![s];
    while let Some(c) = stack.pop() {
        if !seen.insert(c) || seen.len() > 64 {
            continue;
        }
        if let Some(f) = of_pool(doc, c) {
            return Some(f);
        }
        stack.extend(containers_of(doc, c));
    }
    None
}

/// every flowchart on a page or master
pub fn pools(doc: &Document, owner: Owner) -> Vec<Cff> {
    doc.top_shapes(owner).filter_map(|s| of_pool(doc, s)).collect()
}

/// the lanes in order
pub fn lanes(doc: &Document, f: &Cff) -> Vec<ShapeRef> {
    f.lane_list.map(|l| items(doc, l)).unwrap_or_default()
}

/// the phases in order
pub fn phases(doc: &Document, f: &Cff) -> Vec<ShapeRef> {
    f.phase_list.map(|l| items(doc, l)).unwrap_or_default()
}

// a container's heading depth (0 without one)
fn head(doc: &Document, s: ShapeRef) -> f64 {
    container(doc, s).map_or(0.0, |c| if c.heading == Edge::None { 0.0 } else { c.heading_size })
}

/// lay the flowchart out from its pool's top left corner -> the shapes that moved
pub fn layout(tx: &mut Transaction, eng: &mut Engine, f: &Cff) -> Result<Vec<ShapeRef>, EditError> {
    layout_with(tx, eng, f, None)
}

/// layout with the lanes' length given (a pool or lane resized by hand), else the longest
/// lane's or what the phases need
pub fn layout_with(tx: &mut Transaction, eng: &mut Engine, f: &Cff, want: Option<f64>) -> Result<Vec<ShapeRef>, EditError> {
    if !upright(tx.doc(), f.pool) {
        return Ok(Vec::new());
    }
    // (JD52) the headings on the side the direction gives
    let rtl = rtl(tx.doc(), f);
    sync_headings(tx, eng, f, rtl)?;
    let (pool_box, ht, ls, ps) = {
        let doc = tx.doc();
        (shape_box(doc, f.pool), head(doc, f.pool), lanes(doc, f), phases(doc, f))
    };
    let mut moved: Vec<ShapeRef> = Vec::new();
    let (x0, y1) = (pool_box[0], pool_box[3]);
    let doc = tx.doc();
    let lane_boxes: Vec<[f64; 4]> = ls.iter().map(|&s| shape_box(doc, s)).collect();
    let phase_boxes: Vec<[f64; 4]> = ps.iter().map(|&s| shape_box(doc, s)).collect();
    // the heading of the lanes (on the side across their direction) and of the phases
    let lane_head = ls.first().map_or(0.0, |&s| head(doc, s));
    let phase_head = ps.iter().map(|&s| head(doc, s)).fold(0.0f64, f64::max);
    // what each part gets: (shape, from, to)
    let mut plan: Vec<(ShapeRef, [f64; 4], [f64; 4])> = Vec::new();
    let mut lists: Vec<(ShapeRef, [f64; 4])> = Vec::new();
    let pool_to;
    if f.horizontal {
        // lane length: the lane headings and the phases, or the widest lane
        let widest = lane_boxes.iter().map(|b| b[2] - b[0]).fold(0.0f64, f64::max);
        let phases_w: f64 = phase_boxes.iter().map(|b| b[2] - b[0]).sum();
        let last_w = phase_boxes.last().map_or(0.0, |b| b[2] - b[0]);
        let w = match want {
            Some(v) if ps.is_empty() => v.max(lane_head + EPS),
            Some(v) => v.max(lane_head + phases_w - last_w + EPS),
            None if ps.is_empty() => widest.max(EPS),
            None => widest.max(lane_head + phases_w),
        };
        let top = y1 - ht;
        let lanes_top = top - if ps.is_empty() { 0.0 } else { phase_head };
        let mut y = lanes_top;
        for (k, &s) in ls.iter().enumerate() {
            let h = lane_boxes[k][3] - lane_boxes[k][1];
            plan.push((s, lane_boxes[k], [x0, y - h, x0 + w, y]));
            y -= h;
        }
        let bottom = if ls.is_empty() { lanes_top - 1.0 } else { y };
        // the phases between the lanes' headings and the far end: from the left, or (JD52) from
        // the right with the headings there; the last one takes what is left
        let (from, to) = if rtl { (x0, x0 + w - lane_head) } else { (x0 + lane_head, x0 + w) };
        let mut x = if rtl { to } else { from };
        for (k, &s) in ps.iter().enumerate() {
            let last = k + 1 == ps.len();
            let pw = if last { (if rtl { x - from } else { to - x }).max(EPS) } else { phase_boxes[k][2] - phase_boxes[k][0] };
            if rtl {
                plan.push((s, phase_boxes[k], [x - pw, bottom, x, top]));
                x -= pw;
            } else {
                plan.push((s, phase_boxes[k], [x, bottom, x + pw, top]));
                x += pw;
            }
        }
        if let Some(l) = f.lane_list {
            lists.push((l, [x0, bottom, x0 + w, lanes_top]));
        }
        if let Some(l) = f.phase_list {
            lists.push((l, [from, bottom, to, top]));
        }
        pool_to = [x0, bottom, x0 + w, y1];
    } else {
        // lanes side by side, phases one above the other
        let tallest = lane_boxes.iter().map(|b| b[3] - b[1]).fold(0.0f64, f64::max);
        let phases_h: f64 = phase_boxes.iter().map(|b| b[3] - b[1]).sum();
        let top = y1 - ht;
        let last_h = phase_boxes.last().map_or(0.0, |b| b[3] - b[1]);
        let h = match want {
            Some(v) if ps.is_empty() => v.max(lane_head + EPS),
            Some(v) => v.max(lane_head + phases_h - last_h + EPS),
            None if ps.is_empty() => tallest.max(EPS),
            None => tallest.max(lane_head + phases_h),
        };
        // the phases' headings on the left, or (JD52) on the right with the lanes from the right
        let ph_col = if ps.is_empty() { 0.0 } else { phase_head };
        let lanes_w: f64 = if ls.is_empty() { 1.0 } else { lane_boxes.iter().map(|b| b[2] - b[0]).sum() };
        let lanes_left = x0 + if rtl { 0.0 } else { ph_col };
        let mut x = if rtl { lanes_left + lanes_w } else { lanes_left };
        for (k, &s) in ls.iter().enumerate() {
            let lw = lane_boxes[k][2] - lane_boxes[k][0];
            if rtl {
                plan.push((s, lane_boxes[k], [x - lw, top - h, x, top]));
                x -= lw;
            } else {
                plan.push((s, lane_boxes[k], [x, top - h, x + lw, top]));
                x += lw;
            }
        }
        let right = lanes_left + lanes_w + if rtl { ph_col } else { 0.0 };
        let mut y = top - lane_head;
        for (k, &s) in ps.iter().enumerate() {
            let ph = if k + 1 == ps.len() { (y - (top - h)).max(EPS) } else { phase_boxes[k][3] - phase_boxes[k][1] };
            plan.push((s, phase_boxes[k], [x0, y - ph, right, y]));
            y -= ph;
        }
        if let Some(l) = f.lane_list {
            lists.push((l, [lanes_left, top - h, lanes_left + lanes_w, top]));
        }
        if let Some(l) = f.phase_list {
            lists.push((l, [x0, top - h, right, top - lane_head]));
        }
        pool_to = [x0, top - h, right, y1];
    }
    // the shapes in the lanes and phases: how far each moves (its top left corner's move; the
    // larger of a lane's and a phase's on each axis)
    let mut carry: alloc::collections::BTreeMap<ShapeRef, [f64; 2]> = alloc::collections::BTreeMap::new();
    for &(s, from, to) in &plan {
        let d = [to[0] - from[0], to[3] - from[3]];
        if d == [0.0, 0.0] {
            continue;
        }
        let doc = tx.doc();
        for m in members(doc, s).into_iter().flat_map(|m| carried(doc, &[m])) {
            if m == s || plan.iter().any(|p| p.0 == m) {
                continue;
            }
            let e = carry.entry(m).or_insert([0.0, 0.0]);
            for k in 0..2 {
                if d[k].abs() > e[k].abs() {
                    e[k] = d[k];
                }
            }
        }
    }
    for (m, d) in carry {
        ops::move_shapes(tx, eng, &[m], d)?;
        moved.push(m);
    }
    for (s, from, to) in plan {
        if (0..4).all(|i| (to[i] - from[i]).abs() < EPS) {
            continue;
        }
        ops::set_frame(tx, eng, s, &Frame::from_box(to))?;
        moved.push(s);
    }
    for (l, to) in lists {
        let from = shape_box(tx.doc(), l);
        if (0..4).any(|i| (to[i] - from[i]).abs() > EPS) {
            ops::set_frame(tx, eng, l, &Frame::from_box(to))?;
            moved.push(l);
        }
    }
    if (0..4).any(|i| (pool_to[i] - pool_box[i]).abs() > EPS) {
        ops::set_frame(tx, eng, f.pool, &Frame::from_box(pool_to))?;
        moved.push(f.pool);
    }
    moved.sort();
    moved.dedup();
    Ok(moved)
}

/// the hidden masters of a flowchart (NameU, as in JFDiagrammer's stencil "cff")
pub const M_POOL: &str = "CFF Container";
pub const M_LANE_LIST: &str = "Swimlane List";
pub const M_PHASE_LIST: &str = "Phase List";

/// the master of a lane: horizontal (lanes one above the other) or vertical
pub fn lane_master(horizontal: bool) -> &'static str {
    if horizontal { "Swimlane" } else { "Swimlane (vertical)" }
}

/// the master of a phase (a separator)
pub fn phase_master(horizontal: bool) -> &'static str {
    if horizontal { "Separator" } else { "Separator (vertical)" }
}

// an instance of master `name_u` of `src` with its pin at `at` (computed, its subshapes too)
fn put(tx: &mut Transaction, eng: &mut Engine, src: &Document, name_u: &str, page: PageRef, at: [f64; 2], lang: usize) -> Result<ShapeRef, EditError> {
    let m = src
        .masters()
        .find(|&m| src.master(m).and_then(|x| x.header.name_u).is_some_and(|n| src.str(n).eq_ignore_ascii_case(name_u)))
        .ok_or(EditError::NoMaster)?;
    let m = instance::import_master(tx, src, m)?;
    let s = instance::place(tx, page, m, at[0], at[1], lang)?;
    let mut sheets = Vec::new();
    let mut stack = alloc::vec![s];
    while let Some(c) = stack.pop() {
        sheets.push(SheetRef::Shape(c));
        if let Some(sh) = tx.doc().shape(c) {
            stack.extend(sh.children());
        }
    }
    eng.recalc(tx, &sheets)?;
    Ok(s)
}

/// a new flowchart from the masters of stencil `src` on `page`: the pool, the lane list, the
/// phase list, `lanes` lanes (at least one) and `phases` phases, laid out with the pool's top
/// left corner at `top_left`; names and texts in language `lang` (instance::LANGS).  Connectors
/// near it are not rerouted (the caller's glue::update)
pub fn create(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, top_left: [f64; 2], horizontal: bool, lanes: usize, phases: usize, lang: usize) -> Result<Cff, EditError> {
    create_with(tx, eng, src, page, top_left, horizontal, None, None, lanes, phases, lang)
}

/// create with a lane or a phase already on the page (one dropped outside any flowchart) as the
/// first lane or phase; the others are new
#[allow(clippy::too_many_arguments)]
pub fn create_with(
    tx: &mut Transaction,
    eng: &mut Engine,
    src: &Document,
    page: PageRef,
    top_left: [f64; 2],
    horizontal: bool,
    lane: Option<ShapeRef>,
    phase: Option<ShapeRef>,
    lanes: usize,
    phases: usize,
    lang: usize,
) -> Result<Cff, EditError> {
    let at = top_left;
    let pool = put(tx, eng, src, M_POOL, page, at, lang)?;
    let ll = put(tx, eng, src, M_LANE_LIST, page, at, lang)?;
    let pl = put(tx, eng, src, M_PHASE_LIST, page, at, lang)?;
    // the directions of the lists: lanes across the flow, phases along it
    for (l, d) in [(ll, if horizontal { 2.0 } else { 0.0 }), (pl, if horizontal { 0.0 } else { 2.0 })] {
        tx.set_user(SheetRef::Shape(l), "msvSDListDirection", Value::Num(d), None)?;
    }
    let mut ls: Vec<ShapeRef> = lane.into_iter().collect();
    while ls.len() < lanes.max(1) {
        ls.push(put(tx, eng, src, lane_master(horizontal), page, at, lang)?);
    }
    let mut ps: Vec<ShapeRef> = phase.into_iter().collect();
    while ps.len() < phases {
        ps.push(put(tx, eng, src, phase_master(horizontal), page, at, lang)?);
    }
    // the pool's top left corner at `at`
    let pb = shape_box(tx.doc(), pool);
    ops::move_shapes(tx, eng, &[pool], [at[0] - pb[0], at[1] - pb[3]])?;
    // the frame behind everything: pool, lists, phases, lanes
    for &s in ls.iter().chain(ps.iter()).chain([pl, ll, pool].iter()) {
        ops::reorder(tx, &[s], ops::Z::Back)?;
    }
    add_members(tx, eng, pool, &[ll, pl], None)?;
    add_members(tx, eng, ll, &ls, None)?;
    if !ps.is_empty() {
        add_members(tx, eng, pl, &ps, None)?;
    }
    let f = of_pool(tx.doc(), pool).ok_or(EditError::Invalid)?;
    layout(tx, eng, &f)?;
    Ok(f)
}

// ---------------------------------------------------------------- (JD52, RK-03) the register's Anordnen

/// whether the flowchart reads from right to left (the phase list's direction of a horizontal
/// flowchart, the lane list's of a vertical one, is Visio's 1)
pub fn rtl(doc: &Document, f: &Cff) -> bool {
    let l = if f.horizontal { f.phase_list } else { f.lane_list };
    l.and_then(|l| list(doc, l)).is_some_and(|i| i.direction == Direction::RightToLeft)
}

// the headings of JFDiagrammer's lanes (horizontal) or phases (vertical) on the side the
// direction gives; Visio's lanes (a Heading subshape, no JFD_HeadingEdge) stay as they are
fn sync_headings(tx: &mut Transaction, eng: &mut Engine, f: &Cff, rtl: bool) -> Result<(), EditError> {
    let (parts, want) = {
        let doc = tx.doc();
        let parts = if f.horizontal { lanes(doc, f) } else { phases(doc, f) };
        (parts, if rtl { "Right" } else { "Left" })
    };
    for s in parts {
        let now = user_text(tx.doc(), s, "JFD_HeadingEdge");
        if now.as_deref().is_none_or(|e| e.eq_ignore_ascii_case(want) || !(e.eq_ignore_ascii_case("Left") || e.eq_ignore_ascii_case("Right"))) {
            continue;
        }
        let v = tx.intern(want);
        tx.set_user(SheetRef::Shape(s), "JFD_HeadingEdge", Value::Text(v), Some(Unit::Str))?;
        eng.recalc(tx, &[SheetRef::Shape(s)])?;
    }
    Ok(())
}

/// Richtung: left to right or right to left (the list's direction, the headings), laid out
/// again -> the shapes that moved
pub fn set_direction(tx: &mut Transaction, eng: &mut Engine, f: &Cff, rtl: bool) -> Result<Vec<ShapeRef>, EditError> {
    let l = if f.horizontal { f.phase_list } else { f.lane_list };
    if let Some(l) = l {
        tx.set_user(SheetRef::Shape(l), "msvSDListDirection", Value::Num(if rtl { 1.0 } else { 0.0 }), None)?;
        recalc(tx, eng, &[l])?;
    }
    layout(tx, eng, f)
}

// the cells a lane, phase or pool keeps when the flowchart is rebuilt (its look and its switches)
const KEPT: [(Option<&str>, &str); 14] = [
    (Some("JFD_HeadingSize"), "Value"),
    (Some("JFD_LabelUpright"), "Value"),
    (Some("msvSDContainerMargin"), "Value"),
    (Some("JFD_CffStyle"), "Value"),
    (None, "LinePattern"),
    (None, "LineColor"),
    (None, "LineWeight"),
    (None, "FillForegnd"),
    (None, "FillBkgnd"),
    (None, "FillPattern"),
    (None, "FillForegndTrans"),
    (None, "QuickStyleFillColor"),
    (None, "QuickStyleLineColor"),
    (None, "QuickStyleFontColor"),
];

// what a part of a flowchart has: its text and its own kept cells (address, cell)
struct Part {
    text: Option<crate::shape::Text>,
    // (a User row's name: written with set_user, the row made when the new shape lacks it)
    cells: Vec<(Option<&'static str>, CellAddr, crate::cell::Cell)>,
    // a lane's depth across the flow, a phase's length along it
    size: f64,
}

fn part_of(tx: &mut Transaction, s: ShapeRef, size: f64) -> Part {
    let user = SecKey::one(tx.intern("User"));
    let value = tx.intern("Value");
    let addrs: Vec<(Option<&'static str>, CellAddr)> = KEPT
        .iter()
        .map(|&(row, cell)| match row {
            Some(r) => {
                let n = tx.intern(r);
                (Some(r), CellAddr::row(user, RowKey::Named(n), value))
            }
            None => (None, CellAddr::single(tx.intern(cell))),
        })
        .collect();
    let doc = tx.doc();
    let mut cells = Vec::new();
    if let Some(sheet) = doc.sheet(SheetRef::Shape(s)) {
        for (row, a) in addrs {
            if let crate::sheet::Local::Cell(c) = sheet.find(&a) {
                cells.push((row, a, *c));
            }
        }
    }
    Part { text: doc.shape(s).and_then(|x| x.text().cloned()), cells, size }
}

fn put_part(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, p: &Part) -> Result<(), EditError> {
    let sheet = SheetRef::Shape(s);
    for (row, a, c) in &p.cells {
        match (c.formula, row) {
            (crate::cell::Formula::Expr(f), Some(r)) => {
                let f = String::from(tx.doc().str(f));
                tx.set_user_formula(sheet, r, &f)?;
            }
            (crate::cell::Formula::Expr(f), None) => {
                let f = String::from(tx.doc().str(f));
                tx.set_formula(sheet, a, &f)?;
            }
            (_, Some(r)) => tx.set_user(sheet, r, c.value, c.unit)?,
            (_, None) => tx.set_constant(sheet, a, c.value, c.unit)?,
        }
    }
    if let Some(t) = &p.text {
        ops::set_text(tx, eng, s, t.clone())?;
    }
    recalc(tx, eng, &[s])
}

// a lane's depth across the flow, a phase's length along it
fn across(doc: &Document, s: ShapeRef, horizontal: bool) -> f64 {
    let b = shape_box(doc, s);
    if horizontal { b[3] - b[1] } else { b[2] - b[0] }
}

fn along(doc: &Document, s: ShapeRef, horizontal: bool) -> f64 {
    let b = shape_box(doc, s);
    if horizontal { b[2] - b[0] } else { b[3] - b[1] }
}

// a new flowchart of `src`'s masters at `top_left` like the parts given: their texts and kept
// cells, the lanes' depths, the phases' lengths (the last phase takes what is left), the pool's
// cells, the direction
#[allow(clippy::too_many_arguments)]
fn rebuild(
    tx: &mut Transaction,
    eng: &mut Engine,
    src: &Document,
    page: PageRef,
    top_left: [f64; 2],
    horizontal: bool,
    rtl_: bool,
    pool: &Part,
    ls: &[Part],
    ps: &[Part],
    lang: usize,
) -> Result<Cff, EditError> {
    let f = create_with(tx, eng, src, page, top_left, horizontal, None, None, ls.len().max(1), ps.len(), lang)?;
    put_part(tx, eng, f.pool, pool)?;
    let (nl, np) = (lanes(tx.doc(), &f), phases(tx.doc(), &f));
    for (s, p) in nl.iter().zip(ls) {
        put_part(tx, eng, *s, p)?;
        let b = shape_box(tx.doc(), *s);
        let to = if horizontal { [b[0], b[3] - p.size, b[2], b[3]] } else { [b[0], b[1], b[0] + p.size, b[3]] };
        ops::set_frame(tx, eng, *s, &Frame::from_box(to))?;
    }
    for (s, p) in np.iter().zip(ps) {
        put_part(tx, eng, *s, p)?;
        let b = shape_box(tx.doc(), *s);
        let to = if horizontal { [b[0], b[1], b[0] + p.size, b[3]] } else { [b[0], b[3] - p.size, b[2], b[3]] };
        ops::set_frame(tx, eng, *s, &Frame::from_box(to))?;
    }
    if rtl_ {
        set_direction(tx, eng, &f, true)?;
    } else {
        layout(tx, eng, &f)?;
    }
    Ok(f)
}

/// Einfügen › Seite (Visio: „Klicken Sie auf OK, um die Funktionsbänder … auf das neue Blatt zu
/// kopieren“): the flowchart's lanes and phases, empty, as a new flowchart on `page` at
/// `top_left`: their texts, depths and lengths, the look and the switches, the direction
pub fn copy_to(tx: &mut Transaction, eng: &mut Engine, src: &Document, f: &Cff, page: PageRef, top_left: [f64; 2], lang: usize) -> Result<Cff, EditError> {
    let (ls, ps, rtl_) = {
        let doc = tx.doc();
        (lanes(doc, f), phases(doc, f), rtl(doc, f))
    };
    let pool = part_of(tx, f.pool, 0.0);
    let lp: Vec<Part> = ls.iter().map(|&s| { let d = across(tx.doc(), s, f.horizontal); part_of(tx, s, d) }).collect();
    let pp: Vec<Part> = ps.iter().map(|&s| { let d = along(tx.doc(), s, f.horizontal); part_of(tx, s, d) }).collect();
    rebuild(tx, eng, src, page, top_left, f.horizontal, rtl_, &pool, &lp, &pp, lang)
}

/// Ausrichtung of a flowchart that is there: rebuilt in the other orientation from its top left
/// corner with its lanes' texts, depths and look, its phases' texts and lengths, its switches and
/// direction; the shapes in it keep their place in their lane and phase (the offset across the
/// lane and along the phase, from where the flow begins) and join the new ones -> the new
/// flowchart and the shapes that moved (connectors glued to them are the caller's)
pub fn reorient(tx: &mut Transaction, eng: &mut Engine, src: &Document, f: &Cff, lang: usize) -> Result<(Cff, Vec<ShapeRef>), EditError> {
    let h = f.horizontal;
    let (ls, ps, rtl_, pool_box) = {
        let doc = tx.doc();
        (lanes(doc, f), phases(doc, f), rtl(doc, f), shape_box(doc, f.pool))
    };
    let parts: BTreeSet<ShapeRef> = ls.iter().chain(ps.iter()).copied().chain([f.pool]).chain(f.lane_list).chain(f.phase_list).collect();
    // the shapes in it: their lane and phase, the offsets of their middle across the lane (from
    // its start: the top of a horizontal lane, the flow's first side of a vertical one) and along
    // the phase (from where the flow enters it)
    let mut content: Vec<(ShapeRef, Option<usize>, Option<usize>, f64, f64)> = Vec::new();
    {
        let doc = tx.doc();
        let mut seen: BTreeSet<ShapeRef> = BTreeSet::new();
        for (k, &l) in ls.iter().enumerate() {
            for m in members(doc, l) {
                if parts.contains(&m) || !seen.insert(m) {
                    continue;
                }
                content.push((m, Some(k), None, 0.0, 0.0));
            }
        }
        for (k, &p) in ps.iter().enumerate() {
            for m in members(doc, p) {
                if parts.contains(&m) {
                    continue;
                }
                match content.iter_mut().find(|c| c.0 == m) {
                    Some(c) => c.2 = Some(k),
                    None if seen.insert(m) => content.push((m, None, Some(k), 0.0, 0.0)),
                    None => {}
                }
            }
        }
        for c in content.iter_mut() {
            let b = shape_box(doc, c.0);
            let mid = [(b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5];
            if let Some(l) = c.1 {
                let lb = shape_box(doc, ls[l]);
                // across a horizontal lane from its top; a vertical one from the side the lanes start
                c.3 = if h { lb[3] - mid[1] } else if rtl_ { lb[2] - mid[0] } else { mid[0] - lb[0] };
            }
            let pb = c.2.map(|p| shape_box(doc, ps[p])).unwrap_or(pool_box);
            // along the flow from where it enters the phase (or the pool)
            c.4 = if h { if rtl_ { pb[2] - mid[0] } else { mid[0] - pb[0] } } else { pb[3] - mid[1] };
        }
    }
    let pool = part_of(tx, f.pool, 0.0);
    let lp: Vec<Part> = ls.iter().map(|&s| { let d = across(tx.doc(), s, h); part_of(tx, s, d) }).collect();
    let pp: Vec<Part> = ps.iter().map(|&s| { let d = along(tx.doc(), s, h); part_of(tx, s, d) }).collect();
    // the old frame goes, its shapes stay (they leave it)
    let owner = f.pool.owner;
    let Owner::Page(page) = owner else { return Err(EditError::Invalid) };
    for s in ls.iter().chain(ps.iter()).copied().chain(f.lane_list).chain(f.phase_list).chain([f.pool]) {
        if tx.doc().shape(s).is_some() {
            disband(tx, eng, s)?;
        }
    }
    let nf = rebuild(tx, eng, src, page, [pool_box[0], pool_box[3]], !h, rtl_, &pool, &lp, &pp, lang)?;
    let (nl, np) = (lanes(tx.doc(), &nf), phases(tx.doc(), &nf));
    let nh = nf.horizontal;
    // the inner box of the new lanes and phases, where the flow starts
    let mut moved = Vec::new();
    for (s, lane, phase, a, b) in content {
        if tx.doc().shape(s).is_none() {
            continue;
        }
        let sb = shape_box(tx.doc(), s);
        let mid = [(sb[0] + sb[2]) * 0.5, (sb[1] + sb[3]) * 0.5];
        let mut want = mid;
        if let Some(l) = lane.and_then(|l| nl.get(l)) {
            let lb = shape_box(tx.doc(), *l);
            if nh { want[1] = lb[3] - a } else if rtl_ { want[0] = lb[2] - a } else { want[0] = lb[0] + a }
        }
        let pb = phase.and_then(|p| np.get(p)).map(|p| shape_box(tx.doc(), *p)).unwrap_or_else(|| shape_box(tx.doc(), nf.pool));
        if nh { want[0] = if rtl_ { pb[2] - b } else { pb[0] + b } } else { want[1] = pb[3] - b }
        ops::move_shapes(tx, eng, &[s], [want[0] - mid[0], want[1] - mid[1]])?;
        moved.push(s);
        if let Some(l) = lane.and_then(|l| nl.get(l)) {
            add_members(tx, eng, *l, &[s], None)?;
            // a plain member of the lanes' list as well (Visio's: every enclosing container)
            if let Some(ll) = nf.lane_list {
                add_members(tx, eng, ll, &[s], None)?;
            }
        }
        if let Some(p) = phase.and_then(|p| np.get(p)) {
            add_members(tx, eng, *p, &[s], None)?;
        }
    }
    Ok((nf, moved))
}

// background -- (JD22, PG-09, PG-10) backgrounds and borders with titles on a page's background
// page, as Visio's galleries Design › Backgrounds and Borders & Titles make them
//
//   Kind::{Background, Border}, Kind::category()   what a motif is; its User.msvShapeCategories
//                              ("Background", "Border"; Annahme bis zur Visio-Gegenprobe)
//   shapes(doc, page, kind)    the top-level shapes of that kind on a page
//   target(doc, page)          where a motif for `page` goes: the page itself when it is a
//                              background page, else the background page it has (None: none yet)
//   users(doc, back)           the pages whose background page `back` is
//   apply(tx, eng, page, src, master, kind, names, lang) -> ShapeRef   a motif of stencil `src` for
//                              `page`: onto its background page (a new one named `names` when it
//                              has none, assigned to `page`), replacing the shapes of that kind
//                              there, its pin and size on the master's formulas again (the motif
//                              follows the page), backgrounds under borders under the rest, the
//                              background page as large as the largest page using it
//   remove(tx, eng, page, kind) -> removed   the shapes of that kind off the page's background
//                              page; a gallery's own background page (NameU "VBackground-n")
//                              left empty goes as well
//   base(doc, shape)           the part Hintergrundfarbe colours: the first subshape, else the
//                              shape itself
//   set_color(tx, eng, page, formula) -> coloured   that part of the background, FillForegnd
//   fit(tx, eng, back) / follow(tx, eng, pages)   a background page with a motif takes the size
//                              of the largest page using it ("the background page takes the
//                              size of the largest drawing page using it", Microsoft support,
//                              "Add a page border or title"); follow: for the background pages
//                              of the foreground pages an edit touched
//   reset_scale(tx, shape)     the instance's transform cells back on its masters' formulas
//                              (instance::place adjusts a master far off the page's scale with
//                              constants; a motif follows the page instead)
//
// Visio's rules as far as known: the first background is named "VBackground-1" (Microsoft support,
// "Add a page border or title": "a background page, usually called something like
// VBackground-1"; techcommunity, "Applying a background or border design in Visio 2010"), the
// motif goes to the page shown (a click; the right click offers all pages), borders and
// backgrounds share the background page.  Annahmen: a page with a background page of its own
// (also one made by hand) takes the motif there; an empty gallery page goes with the last motif;
// a background lies under a border.

use alloc::vec::Vec;

use crate::document::{Document, MasterRef, Owner, PageRef, ShapeRef, SheetRef};
use crate::edit::{EditError, Transaction};
use crate::formula::{Engine, Input};
use crate::sheet::CellAddr;
use crate::{instance, structure, Value};

/// what a motif is
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// a background (Hintergründe)
    Background,
    /// a border with title (Rahmen und Titel)
    Border,
}

impl Kind {
    /// its User.msvShapeCategories (Annahme bis zur Visio-Gegenprobe)
    pub fn category(self) -> &'static str {
        match self {
            Kind::Background => "Background",
            Kind::Border => "Border",
        }
    }
}

/// the NameU prefix of the background pages the galleries make
pub const PAGE_PREFIX: &str = "VBackground-";

fn is_background(doc: &Document, p: PageRef) -> bool {
    doc.page(p).is_some_and(|pg| pg.header.background)
}

/// the top-level shapes of that kind on a page
pub fn shapes(doc: &Document, page: PageRef, kind: Kind) -> Vec<ShapeRef> {
    doc.top_shapes(Owner::Page(page)).filter(|&s| structure::has_category(doc, s, kind.category())).collect()
}

/// where a motif for `page` goes (None: a foreground page without a background page)
pub fn target(doc: &Document, page: PageRef) -> Option<PageRef> {
    if is_background(doc, page) {
        return Some(page);
    }
    doc.background_of(page)
}

/// the pages whose background page `back` is
pub fn users(doc: &Document, back: PageRef) -> Vec<PageRef> {
    doc.pages().filter(|&p| p != back && doc.background_of(p) == Some(back)).collect()
}

// a page cell's value and unit
fn page_len(doc: &Document, p: PageRef, name: &str) -> Option<(f64, Option<crate::Unit>)> {
    let c = doc.sym(name)?;
    let r = doc.resolve(SheetRef::Page(p), &CellAddr::single(c));
    let v = r.num().filter(|v| v.is_finite() && *v > 0.0)?;
    Some((v, r.unit()))
}

fn subtree(doc: &Document, shape: ShapeRef) -> Vec<ShapeRef> {
    let mut all = alloc::vec![shape];
    let mut i = 0;
    while i < all.len() {
        if let Some(s) = doc.shape(all[i]) {
            all.extend(s.children());
        }
        i += 1;
    }
    all
}

// the cells instance::place may make an instance's own (its pin, instance::rescale's lengths)
const TRANSFORM: [&str; 12] = ["PinX", "PinY", "Width", "Height", "LocPinX", "LocPinY", "TxtWidth", "TxtHeight", "TxtPinX", "TxtPinY", "TxtLocPinX", "TxtLocPinY"];

/// the instance's transform cells (and those of its subshapes) back on its masters' formulas
pub fn reset_scale(tx: &mut Transaction, shape: ShapeRef) -> Result<(), EditError> {
    for s in subtree(tx.doc(), shape) {
        for c in TRANSFORM {
            let a = tx.single(c);
            let own = tx.doc().sheet(SheetRef::Shape(s)).is_some_and(|sh| matches!(sh.find(&a), crate::sheet::Local::Cell(c) if c.formula != crate::Formula::Inherited));
            if own {
                tx.inherit_cell(SheetRef::Shape(s), &a)?;
            }
        }
    }
    Ok(())
}

/// a background page with a motif takes the size of the largest page using it (by area) ->
/// whether it changed
pub fn fit(tx: &mut Transaction, eng: &mut Engine, back: PageRef) -> Result<bool, EditError> {
    let doc = tx.doc();
    if shapes(doc, back, Kind::Background).is_empty() && shapes(doc, back, Kind::Border).is_empty() {
        return Ok(false);
    }
    let size = |p: PageRef| Some((page_len(doc, p, "PageWidth")?, page_len(doc, p, "PageHeight")?));
    let best = users(doc, back).into_iter().filter_map(size).max_by(|a, b| (a.0 .0 * a.1 .0).total_cmp(&(b.0 .0 * b.1 .0)));
    let (Some(((w, wu), (h, hu))), Some(((bw, _), (bh, _)))) = (best, size(back)) else { return Ok(false) };
    if (w - bw).abs() < 1e-9 && (h - bh).abs() < 1e-9 {
        return Ok(false);
    }
    for (name, v, u) in [("PageWidth", w, wu), ("PageHeight", h, hu)] {
        let a = tx.single(name);
        tx.set_constant(SheetRef::Page(back), &a, Value::Num(v), u)?;
    }
    let mut sheets: Vec<SheetRef> = alloc::vec![SheetRef::Page(back)];
    sheets.extend(tx.doc().all_shapes(Owner::Page(back)).map(SheetRef::Shape));
    eng.recalc(tx, &sheets)?;
    Ok(true)
}

/// the background pages of the foreground pages among `touched` fitted (an edit changed their
/// size, or anything else of their sheets)
pub fn follow(tx: &mut Transaction, eng: &mut Engine, touched: &[SheetRef]) -> Result<(), EditError> {
    let mut backs: Vec<PageRef> = Vec::new();
    for s in touched {
        if let SheetRef::Page(p) = *s {
            if !is_background(tx.doc(), p) {
                if let Some(b) = tx.doc().background_of(p) {
                    if !backs.contains(&b) {
                        backs.push(b);
                    }
                }
            }
        }
    }
    for b in backs {
        fit(tx, eng, b)?;
    }
    Ok(())
}

/// a motif (master `master` of stencil `src`) for `page` -> the new shape (see the file header);
/// `names`: (Name, NameU) of a background page made for it
#[allow(clippy::too_many_arguments)]
pub fn apply(tx: &mut Transaction, eng: &mut Engine, page: PageRef, src: &Document, master: MasterRef, kind: Kind, names: (&str, &str), lang: usize) -> Result<ShapeRef, EditError> {
    let back = match target(tx.doc(), page) {
        Some(b) => b,
        None => {
            let b = tx.add_page_like(page, names.0, names.1, true, None)?;
            tx.set_background(page, Some(b))?;
            eng.recalc(tx, &[SheetRef::Page(b)])?;
            b
        }
    };
    let old = shapes(tx.doc(), back, kind);
    if !old.is_empty() {
        tx.delete_shapes(&old)?;
    }
    let local = instance::import_master(tx, src, master)?;
    let (w, h) = (page_len(tx.doc(), back, "PageWidth").map_or(8.5, |x| x.0), page_len(tx.doc(), back, "PageHeight").map_or(11.0, |x| x.0));
    let s = instance::place(tx, back, local, w * 0.5, h * 0.5, lang)?;
    reset_scale(tx, s)?;
    // backgrounds under borders under everything else
    tx.send_to_back(s)?;
    if kind == Kind::Border {
        for b in shapes(tx.doc(), back, Kind::Background).into_iter().rev() {
            tx.send_to_back(b)?;
        }
    }
    let sheets: Vec<SheetRef> = subtree(tx.doc(), s).into_iter().map(SheetRef::Shape).collect();
    eng.recalc(tx, &sheets)?;
    fit(tx, eng, back)?;
    Ok(s)
}

/// the shapes of that kind off the background page of `page` -> how many went
pub fn remove(tx: &mut Transaction, eng: &mut Engine, page: PageRef, kind: Kind) -> Result<usize, EditError> {
    let Some(back) = target(tx.doc(), page) else { return Ok(0) };
    let old = shapes(tx.doc(), back, kind);
    if old.is_empty() {
        return Ok(0);
    }
    tx.delete_shapes(&old)?;
    // a gallery's own background page left empty goes (its pages lose it)
    let doc = tx.doc();
    let own = doc.page(back).and_then(|p| p.header.name_u).is_some_and(|n| doc.str(n).starts_with(PAGE_PREFIX));
    if own && back != page && doc.top_shapes(Owner::Page(back)).next().is_none() {
        tx.delete_page(back)?;
    } else {
        eng.recalc(tx, &[SheetRef::Page(back)])?;
    }
    Ok(old.len())
}

/// the part Hintergrundfarbe colours: the first subshape, else the shape itself
pub fn base(doc: &Document, shape: ShapeRef) -> ShapeRef {
    doc.shape(shape).and_then(|s| s.children().next()).unwrap_or(shape)
}

/// the background's colour part of the page's background page gets FillForegnd = `formula`
/// (THEMEGUARD(...)) -> whether there was a background
pub fn set_color(tx: &mut Transaction, eng: &mut Engine, page: PageRef, formula: &str) -> Result<bool, EditError> {
    let Some(back) = target(tx.doc(), page) else { return Ok(false) };
    let list = shapes(tx.doc(), back, Kind::Background);
    if list.is_empty() {
        return Ok(false);
    }
    for s in list {
        let b = base(tx.doc(), s);
        let a = tx.single("FillForegnd");
        eng.user_set(tx, SheetRef::Shape(b), &a, Input::Formula(formula))?;
    }
    Ok(true)
}

/// the FillForegnd formula of the background's colour part (None: no background)
pub fn color_formula(doc: &Document, page: PageRef) -> Option<alloc::string::String> {
    let back = target(doc, page)?;
    let s = *shapes(doc, back, Kind::Background).first()?;
    let b = base(doc, s);
    let c = doc.sym("FillForegnd")?;
    let f = doc.resolve(SheetRef::Shape(b), &CellAddr::single(c)).formula().expr()?;
    Some(alloc::string::String::from(doc.str(f)))
}

#[cfg(test)]
mod tests;

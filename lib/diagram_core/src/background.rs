// background -- (JD22, PG-09, PG-10) backgrounds and borders with titles on a page's background
// page, as Visio's galleries Design › Backgrounds and Borders & Titles make them
//
//   Kind::{Background, Border}, Kind::mark()   what a motif is; its User.Background (0, 2)
//   is_motif(doc, shape, kind) whether a shape is one
//   shapes(doc, page, kind)    the top-level shapes of that kind on a page
//   is_gallery_page(doc, page) a background page the galleries made (User.msvVisioCreated)
//   target(doc, page)          the gallery's background page whose motifs `page` shows: `page`
//                              itself when it is one, else the one at the end of its chain of
//                              background pages (None: none yet)
//   users(doc, back)           the pages whose background page `back` is
//   attach(tx, page, back)     gallery page `back` behind `page` (behind the background pages made
//                              by hand it has)
//   free_name(doc, prefix)     "VHintergrund-1": the first number no page has
//   apply(tx, eng, page, src, master, kind, prefix, lang, all) -> ShapeRef   a motif of stencil
//                              `src` for `page`: onto its gallery page (see the rules below),
//                              replacing the shapes of that kind there, its pin and size on the
//                              master's formulas again (the motif follows the page), backgrounds
//                              under borders under the rest, the background page as large as
//                              the largest page using it; all: other pages using the gallery
//                              page get the motif too
//   remove(tx, eng, page, kind, prefix) -> removed   the shapes of that kind off the page's
//                              gallery page, which goes when it is left empty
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
// Visio's rules (Visio 16 itself, its Make Background add-on driven by a script, 2026-12-02):
//   - a motif is marked by User.Background (0 a background, 2 a border with title; 1 and 3 are the
//     masters "None" of the two stencils) and by msvShapeCategories "DoNotContain" (containers do
//     not take it); the shape and the gallery's page get User.msvVisioCreated = 0
//   - the page is named in Visio's language, Name and NameU alike ("VHintergrund-1"); only the page
//     shown gets it
//   - a motif replaces the one of its kind, both kinds share the page, the background lies under
//     the border; a page left empty goes
//   - a page with a background page made by hand keeps it: the gallery's page goes behind that one
//     (also when the page made by hand is the one shown)
//   - a gallery's page other pages use too: the page shown gets a copy of its own with the new
//     motif, "None" only takes the page off it (that a copy stays when it holds a motif of the
//     other kind follows from the copy; not seen)
//   - a design for the page shown reaches its gallery page (design::apply, Scope::Page)

use alloc::vec::Vec;

use crate::document::{Document, MasterRef, Owner, PageRef, ShapeRef, SheetRef};
use crate::edit::{EditError, Transaction};
use crate::formula::{Engine, Input};
use crate::sheet::CellAddr;
use crate::{instance, structure, Value};

/// the User row that marks a motif (Kind::mark) and the one the galleries put on what they make
const MARK: &str = "Background";
const CREATED: &str = "msvVisioCreated";

/// what a motif is
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// a background (Hintergründe)
    Background,
    /// a border with title (Rahmen und Titel)
    Border,
}

impl Kind {
    /// its User.Background
    pub fn mark(self) -> f64 {
        match self {
            Kind::Background => 0.0,
            Kind::Border => 2.0,
        }
    }
}

fn is_background(doc: &Document, p: PageRef) -> bool {
    doc.page(p).is_some_and(|pg| pg.header.background)
}

/// a motif of that kind (its User.Background), on a page or as a master's shape
pub fn is_motif(doc: &Document, shape: ShapeRef, kind: Kind) -> bool {
    structure::user_num(doc, shape, MARK) == Some(kind.mark())
}

/// the top-level shapes of that kind on a page
pub fn shapes(doc: &Document, page: PageRef, kind: Kind) -> Vec<ShapeRef> {
    doc.top_shapes(Owner::Page(page)).filter(|&s| is_motif(doc, s, kind)).collect()
}

/// a background page the galleries made (Visio's or ours)
pub fn is_gallery_page(doc: &Document, page: PageRef) -> bool {
    is_background(doc, page) && doc.user_cells(SheetRef::Page(page)).iter().any(|r| r.name().is_some_and(|n| n.eq_ignore_ascii_case(CREATED)))
}

// the last page of the chain of background pages behind `page` that is none of the galleries',
// and the gallery's page behind it
fn chain(doc: &Document, page: PageRef) -> (PageRef, Option<PageRef>) {
    let mut holder = page;
    // (a file may hold a ring of background pages: as many steps as there are pages)
    for _ in 0..=doc.pages().count() {
        match doc.background_of(holder) {
            Some(b) if is_gallery_page(doc, b) => return (holder, Some(b)),
            Some(b) => holder = b,
            None => return (holder, None),
        }
    }
    (page, None)
}

/// the gallery's background page whose motifs `page` shows (see the file header)
pub fn target(doc: &Document, page: PageRef) -> Option<PageRef> {
    if is_gallery_page(doc, page) {
        return Some(page);
    }
    chain(doc, page).1
}

/// gallery page `back` behind `page` (see the file header)
pub fn attach(tx: &mut Transaction, page: PageRef, back: PageRef) -> Result<(), EditError> {
    let (holder, _) = chain(tx.doc(), page);
    tx.set_background(holder, Some(back))
}

/// `prefix` and the first number from 1 that makes a name no page has
pub fn free_name(doc: &Document, prefix: &str) -> alloc::string::String {
    let used = |s: &str| doc.pages().any(|p| doc.page(p).is_some_and(|pg| [pg.header.name, pg.header.name_u].iter().flatten().any(|n| doc.str(*n).eq_ignore_ascii_case(s))));
    (1u32..).map(|n| alloc::format!("{prefix}{n}")).find(|s| !used(s)).unwrap_or_default()
}

// the page shown gets a page of the gallery's own: a new one, or a copy of the one it shares
fn own_page(tx: &mut Transaction, eng: &mut Engine, page: PageRef, prefix: &str, all: bool) -> Result<PageRef, EditError> {
    if is_gallery_page(tx.doc(), page) {
        return Ok(page);
    }
    let name = free_name(tx.doc(), prefix);
    let named = |tx: &mut Transaction, b: PageRef| {
        let mut h = tx.doc().page(b).ok_or(EditError::NoPage)?.header.clone();
        (h.is_custom_name, h.is_custom_name_u) = (Some(true), Some(true));
        tx.set_page_header(b, h)
    };
    match chain(tx.doc(), page) {
        (holder, Some(b)) if !all && users(tx.doc(), b).iter().any(|&p| p != holder) => {
            let c = tx.duplicate_page(b, &name, &name, None)?;
            named(tx, c)?;
            tx.set_background(holder, Some(c))?;
            Ok(c)
        }
        (_, Some(b)) => Ok(b),
        (holder, None) => {
            let b = tx.add_page_like(holder, &name, &name, true, None)?;
            named(tx, b)?;
            tx.set_user(SheetRef::Page(b), CREATED, Value::Num(0.0), None)?;
            tx.set_background(holder, Some(b))?;
            eng.recalc(tx, &[SheetRef::Page(b)])?;
            Ok(b)
        }
    }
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
                if let Some(b) = target(tx.doc(), p).or_else(|| tx.doc().background_of(p)) {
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
/// `prefix`: the name of a background page made for it without its number
#[allow(clippy::too_many_arguments)]
pub fn apply(tx: &mut Transaction, eng: &mut Engine, page: PageRef, src: &Document, master: MasterRef, kind: Kind, prefix: &str, lang: usize, all: bool) -> Result<ShapeRef, EditError> {
    let back = own_page(tx, eng, page, prefix, all)?;
    let old = shapes(tx.doc(), back, kind);
    if !old.is_empty() {
        tx.delete_shapes(&old)?;
    }
    let local = instance::import_master(tx, src, master)?;
    let (w, h) = (page_len(tx.doc(), back, "PageWidth").map_or(8.5, |x| x.0), page_len(tx.doc(), back, "PageHeight").map_or(11.0, |x| x.0));
    let s = instance::place(tx, back, local, w * 0.5, h * 0.5, lang)?;
    reset_scale(tx, s)?;
    tx.set_user(SheetRef::Shape(s), CREATED, Value::Num(0.0), None)?;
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

/// the shapes of that kind off the gallery's background page of `page` -> how many went
pub fn remove(tx: &mut Transaction, eng: &mut Engine, page: PageRef, kind: Kind, prefix: &str) -> Result<usize, EditError> {
    let Some(back) = target(tx.doc(), page) else { return Ok(0) };
    let old = shapes(tx.doc(), back, kind);
    if old.is_empty() {
        return Ok(0);
    }
    let (holder, _) = chain(tx.doc(), page);
    if back != page && users(tx.doc(), back).iter().any(|&p| p != holder) {
        // others use it too: nothing else on it: the page is taken off it, else a copy goes on
        if tx.doc().top_shapes(Owner::Page(back)).all(|s| old.contains(&s)) {
            tx.set_background(holder, None)?;
            return Ok(old.len());
        }
        let copy = own_page(tx, eng, page, prefix, false)?;
        let old = shapes(tx.doc(), copy, kind);
        tx.delete_shapes(&old)?;
        fit(tx, eng, copy)?;
        return Ok(old.len());
    }
    tx.delete_shapes(&old)?;
    // the gallery's page left empty goes (the page that used it loses it)
    if back != page && tx.doc().top_shapes(Owner::Page(back)).next().is_none() {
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

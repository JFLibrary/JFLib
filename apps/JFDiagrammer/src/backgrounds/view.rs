// view -- (JD22 pages, PG-13) a page's view state as Visio keeps it in the page's attributes
// ViewScale, ViewCenterX and ViewCenterY ([MS-VSDX] Page; the meaning of the drawing window's,
// diagram_io::windows: ViewScale the zoom, 1 = 100 %, -1 the whole page, -2 the page's width;
// ViewCenterX/Y the point in the window's middle, inches from the page's lower left corner; the
// local corpus: Zeichnung2.vsdx has ViewScale='-1' with a centre on its page)
//
//   frame(app, ui)       every pass, once the page shown has settled (no fit to come, the file's
//                        window state applied): a page met the first time in this drawing takes
//                        its attributes' view when ViewScale > 0 (-1, -2 and none: the fit it
//                        already has); unless the file's drawing window names this page with a
//                        zoom of its own (doc_file.rs applies that one).  The view it then has is
//                        its start; a view that differs from the start marks the page changed.
//   before_save(app)     edit_doc::save_to: every page the user zoomed or scrolled gets
//                        ViewScale, ViewCenterX, ViewCenterY of its last view; the other pages keep
//                        their attributes as the file had them, so a file saved without a change
//                        of the view is written as before (PLAN.md "Fallen").  Annahme: Visio
//                        writes the page's own view the same way (the window's is DF-10's).
//
// The attributes are not part of the undo history (Visio does not count a zoom as a change).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::{CellAddr, Document, PageRef, SheetRef};
use ui::*;

use crate::viewer::DIP;
use crate::Diagrammer;

/// a page's view in the canvas: zoom, centre (world DIP)
type Vp = (f32, f64, f64);

struct PageView {
    page: PageRef,
    start: Vp,
    last: Vp,
    changed: bool,
}

/// the pages' views of the drawing open
#[derive(Default)]
pub(crate) struct Views {
    serial: u32,
    pages: Vec<PageView>,
}

const NAMES: [&str; 3] = ["ViewScale", "ViewCenterX", "ViewCenterY"];

// a page attribute as a number
fn attr_num(doc: &Document, page: PageRef, name: &str) -> Option<f64> {
    let s = doc.sym(name)?;
    let v = diagram_core::attr(&doc.page(page)?.header.attrs, s)?;
    doc.str(v).trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

// PageHeight of a page (drawing inches)
fn page_height(doc: &Document, page: PageRef) -> Option<f64> {
    let h = doc.sym("PageHeight")?;
    doc.resolve(SheetRef::Page(page), &CellAddr::single(h)).num()
}

fn same(a: Vp, b: Vp) -> bool {
    ((a.0 / b.0.max(1e-6)) - 1.0).abs() < 1e-4 && (a.1 - b.1).abs() < 0.5 && (a.2 - b.2).abs() < 0.5
}

/// every pass (see the file header)
pub(crate) fn frame(app: &mut Diagrammer, ui: &mut Ui) {
    let Some(page) = crate::design_gallery::page_shown(app) else { return };
    let Some(o) = app.opened.as_ref() else { return };
    let serial = o.serial;
    if app.more.bg.views.serial != serial {
        app.more.bg.views = Views { serial, pages: Vec::new() };
    }
    if app.fit_again || app.canvas.fit_pending() || crate::doc_file::window_pending(app) || app.canvas.vp.rect[2] <= 0 {
        return;
    }
    let vp = app.canvas.vp;
    let now: Vp = (vp.zoom, vp.cx, vp.cy);
    if let Some(v) = app.more.bg.views.pages.iter_mut().find(|v| v.page == page) {
        v.last = now;
        v.changed |= !same(now, v.start);
        return;
    }
    // the page met the first time: its attributes' view, else the fit it has
    let doc = &o.doc;
    let window = diagram_io::windows::drawing_window(doc);
    let id = doc.page(page).map(|p| p.header.id);
    let by_window = window.is_some_and(|w| w.page == id && w.view_scale.is_some_and(|z| z > 0.0));
    let mut start = now;
    if !by_window {
        if let (Some(z), Some(x), Some(y), Some(h)) = (attr_num(doc, page, NAMES[0]), attr_num(doc, page, NAMES[1]), attr_num(doc, page, NAMES[2]), page_height(doc, page)) {
            if z > 0.0 {
                let z = (z as f32).clamp(Viewport::ZOOM_MIN, Viewport::ZOOM_MAX);
                let vp = &mut app.canvas.vp;
                vp.zoom = z;
                vp.cx = x * DIP;
                vp.cy = (h - y) * DIP;
                start = (vp.zoom, vp.cx, vp.cy);
                ui.repass();
            }
        }
    }
    app.more.bg.views.pages.push(PageView { page, start, last: start, changed: false });
}

// a number as Visio writes these attributes (up to 13 significant digits)
fn num_text(v: f64) -> String {
    let digits = 12usize.saturating_sub(int_digits(v.abs()));
    let s = format!("{v:.digits$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').into() } else { s };
    if s == "-0" { String::from("0") } else { s }
}

// the digits before the point less one (0 for 0 .. 9.99)
fn int_digits(v: f64) -> usize {
    let mut n = 0;
    let mut x = v;
    while x >= 10.0 && n < 300 {
        x /= 10.0;
        n += 1;
    }
    n
}

/// edit_doc::save_to, before writing: the changed pages' views into their attributes
pub(crate) fn before_save(app: &mut Diagrammer) {
    // the page shown as it is now
    if let Some(page) = crate::design_gallery::page_shown(app) {
        let vp = app.canvas.vp;
        let now: Vp = (vp.zoom, vp.cx, vp.cy);
        if let Some(v) = app.more.bg.views.pages.iter_mut().find(|v| v.page == page) {
            v.last = now;
            v.changed |= !same(now, v.start);
        }
    }
    let Some(o) = app.opened.as_mut() else { return };
    if app.more.bg.views.serial != o.serial {
        return;
    }
    for v in app.more.bg.views.pages.iter().filter(|v| v.changed) {
        let Some(h) = page_height(&o.doc, v.page) else { continue };
        let vals = [num_text(v.last.0 as f64), num_text(v.last.1 / DIP), num_text(h - v.last.2 / DIP)];
        let syms: Vec<(diagram_core::Sym, diagram_core::Sym)> = NAMES.iter().zip(vals.iter()).map(|(n, x)| (o.doc.intern(n), o.doc.intern(x))).collect();
        let Some(pg) = o.doc.page_mut(v.page) else { continue };
        for (n, x) in syms {
            match pg.header.attrs.iter_mut().find(|a| a.0 == n) {
                Some(a) => a.1 = x,
                None => pg.header.attrs.push((n, x)),
            }
        }
    }
    // written: the next change counts from here
    for v in app.more.bg.views.pages.iter_mut() {
        if v.changed {
            v.start = v.last;
            v.changed = false;
        }
    }
}

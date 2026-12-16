// link_nav -- (JD20) where links lead: relative addresses against the drawing's Hyperlinkbasis
// (HL-02), Visio drawings a link names opened in the app, and the link history Zurück / Vorwärts
// (HL-06)
//
//   LinkNav                      the places to go back and forward to, a place waiting for its
//                                drawing to open
//   base(app) -> String          the drawing's Hyperlinkbasis (docProps/app.xml HyperlinkBase,
//                                Datei › Info)
//   with_base(address, base)     a relative address put behind the base (a folder or a URL: a
//                                separator between them as the base uses them); an absolute
//                                address (a scheme, a drive, a leading slash, www.) stays
//   make_relative(address, root) the address as a path below `root` (None: it is not below it)
//   is_absolute(address)         see with_base
//   remember(app)                before a link jumps: the place now (drawing, page, view) onto the
//                                back list; the forward list empties (as in a browser)
//   back(app, ui) / forward(app, ui)   LINK_BACK (Alt+Left), LINK_FORWARD (Alt+Right): the place
//                                before / after; another drawing opens again from its file (the
//                                question about unsaved changes first, ask_save.rs), then its page
//                                and view come back
//   open_drawing(app, ui, path, sub)   a link to a Visio drawing (.vsdx, .vsdm, .vdx): opened here
//                                (the question first), then the sub-address' page (and shape)
//   frame(app, ui)               every pass: a place or sub-address waiting for its drawing
//   available(app, id)           Zurück / Vorwärts while their list has a place
//
// Visio's rule (Datei › Info › Hyperlinkbasis, Office's "Hyperlink base"): the base goes in front
// of every relative link; without one a relative link is relative to the drawing's folder
// (dlg_link.rs).  Annahme: the base counts as a folder whether it ends in a separator or not.
// A place of a drawing that was never saved can only be gone back to while that drawing is open.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use ui::i18n::t;
use ui::*;

use crate::commands::{LINK_BACK, LINK_FORWARD};
use crate::Diagrammer;

/// at most this many places in each list
const MAX: usize = 50;

/// a place a link left: the drawing (its file, else its serial while it is open), the page, the
/// view
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Place {
    path: Option<String>,
    serial: u32,
    page_id: u32,
    tab: usize,
    zoom: f32,
    cx: f64,
    cy: f64,
}

/// what waits for a drawing to open: a place, or a link's sub-address
#[derive(Clone, Debug)]
enum Pending {
    Place(Place),
    Sub(String),
}

/// the link history
#[derive(Default)]
pub(crate) struct LinkNav {
    back: Vec<Place>,
    fwd: Vec<Place>,
    /// the file, what to show there, passes still to wait after the fit
    pending: Option<(String, Pending, u8)>,
}

/// the drawing's Hyperlinkbasis ("" when it has none)
pub(crate) fn base(app: &Diagrammer) -> String {
    app.opened.as_ref().map_or_else(String::new, |o| String::from(diagram_io::props::read(&o.doc).hyperlink_base.trim()))
}

/// an address that needs no base: a scheme ("https:", "mailto:", "file:"), a drive ("C:"), a
/// leading slash or backslash (also "\\server"), "www."
pub(crate) fn is_absolute(a: &str) -> bool {
    let a = a.trim();
    let scheme = a.split_once(':').is_some_and(|(s, _)| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')));
    scheme || a.starts_with(['/', '\\']) || a.to_ascii_lowercase().starts_with("www.")
}

/// a relative address put behind the base (see the file header)
pub(crate) fn with_base(address: &str, base: &str) -> String {
    let (a, b) = (address.trim(), base.trim());
    if b.is_empty() || a.is_empty() || is_absolute(a) {
        return String::from(a);
    }
    // the base's separator: a URL or a path with slashes takes '/', a Windows path '\'
    let sep = if b.contains("://") || !b.contains('\\') { '/' } else { '\\' };
    let a = a.trim_start_matches(['/', '\\']);
    let a = if sep == '/' { a.replace('\\', "/") } else { a.replace('/', "\\") };
    if b.ends_with(['/', '\\']) { format!("{b}{a}") } else { format!("{b}{sep}{a}") }
}

/// the address as a path below `root` ("C:\Pläne\Netz\a.vsdx" below "C:\Pläne" -> "Netz\a.vsdx");
/// None when it is not below it
pub(crate) fn make_relative(address: &str, root: &str) -> Option<String> {
    let (a, r) = (address.trim(), root.trim().trim_end_matches(['/', '\\']));
    if r.is_empty() || !is_absolute(a) {
        return None;
    }
    let norm = |s: &str| s.replace('\\', "/").to_lowercase();
    let (na, nr) = (norm(a), norm(r));
    let rest = na.strip_prefix(&nr)?;
    if !rest.starts_with('/') || rest.len() < 2 {
        return None;
    }
    // the original spelling of the rest, without the separator
    a.get(a.len() - rest.len() + 1..).map(String::from)
}

/// the root a relative link counts from: the Hyperlinkbasis, else the drawing's folder
pub(crate) fn root(app: &Diagrammer) -> Option<String> {
    let b = base(app);
    if !b.is_empty() {
        return Some(b);
    }
    app.opened.as_ref().and_then(|o| o.ed.path.as_ref()).and_then(|p| p.rsplit_once(['/', '\\']).map(|x| String::from(x.0)))
}

/// a Visio drawing the app opens itself when a link names it
pub(crate) fn is_drawing(path: &str) -> bool {
    let l = path.to_ascii_lowercase();
    [".vsdx", ".vsdm", ".vdx"].iter().any(|e| l.ends_with(e))
}

// the place shown now
fn here(app: &Diagrammer) -> Option<Place> {
    let o = app.opened.as_ref()?;
    let tab = app.page_index();
    let page = o.tabs.get(tab)?.page;
    let page_id = o.doc.page(page)?.header.id;
    let vp = app.canvas.vp;
    Some(Place { path: o.ed.path.clone(), serial: o.serial, page_id, tab, zoom: vp.zoom, cx: vp.cx, cy: vp.cy })
}

fn push(list: &mut Vec<Place>, p: Place) {
    list.push(p);
    if list.len() > MAX {
        list.remove(0);
    }
}

/// before a link jumps: the place now onto the back list, the forward list emptied
pub(crate) fn remember(app: &mut Diagrammer) {
    if let Some(p) = here(app) {
        push(&mut app.links.back, p);
        app.links.fwd.clear();
    }
}

/// Zurück / Vorwärts can run
pub(crate) fn available(app: &Diagrammer, id: u32) -> bool {
    match id {
        LINK_BACK => !app.links.back.is_empty(),
        LINK_FORWARD => !app.links.fwd.is_empty(),
        _ => true,
    }
}

/// Zurück: the place before the last link
pub(crate) fn back(app: &mut Diagrammer, ui: &mut Ui) {
    let Some(p) = app.links.back.pop() else { return };
    if let Some(cur) = here(app) {
        push(&mut app.links.fwd, cur);
    }
    go(app, ui, p);
}

/// Vorwärts: the place Zurück left
pub(crate) fn forward(app: &mut Diagrammer, ui: &mut Ui) {
    let Some(p) = app.links.fwd.pop() else { return };
    if let Some(cur) = here(app) {
        push(&mut app.links.back, cur);
    }
    go(app, ui, p);
}

// the drawing open now is the one of `path` (None: the unsaved one with `serial`)
fn is_open(app: &Diagrammer, path: Option<&str>, serial: u32) -> bool {
    match (app.opened.as_ref(), path) {
        (Some(o), Some(p)) => o.ed.path.as_deref().is_some_and(|q| same_path(q, p)),
        (Some(o), None) => o.serial == serial,
        _ => false,
    }
}

fn same_path(a: &str, b: &str) -> bool {
    a.replace('\\', "/").eq_ignore_ascii_case(&b.replace('\\', "/"))
}

// a place: its drawing opened when it is another one, then page and view
fn go(app: &mut Diagrammer, ui: &mut Ui, p: Place) {
    if is_open(app, p.path.as_deref(), p.serial) {
        restore(app, ui, &p);
        return;
    }
    let Some(path) = p.path.clone() else {
        app.error = Some((String::from(t("Der Link-Verlauf führt zu einer Zeichnung, die nicht mehr geöffnet ist.")), String::from(t("Sie wurde nie gespeichert."))));
        ui.repass();
        return;
    };
    crate::ask_save::open(app, ui, &path, crate::ask_save::Mode::Edit);
    app.links.pending = Some((path, Pending::Place(p), 3));
    ui.repass();
}

// page and view of a place in the drawing open now
fn restore(app: &mut Diagrammer, ui: &mut Ui, p: &Place) {
    if app.text.is_some() {
        crate::edit_text::finish(app, ui);
    }
    let Some(o) = app.opened.as_ref() else { return };
    let n = o.tabs.len();
    if n == 0 {
        return;
    }
    let k = o.tabs.iter().position(|t| o.doc.page(t.page).is_some_and(|pg| pg.header.id == p.page_id)).unwrap_or(p.tab.min(n - 1));
    if app.page_tab != k as i32 {
        app.page_tab = k as i32;
        app.se.select(&[]);
    }
    let vp = &mut app.canvas.vp;
    vp.zoom = p.zoom;
    vp.cx = p.cx;
    vp.cy = p.cy;
    app.fit_again = false;
    app.backstage = None;
    ui.repass();
}

/// a link to a Visio drawing: opened here, then its sub-address (page, page/shape)
pub(crate) fn open_drawing(app: &mut Diagrammer, ui: &mut Ui, path: &str, sub: &str) {
    if is_open(app, Some(path), 0) {
        show_sub(app, ui, sub);
        return;
    }
    crate::ask_save::open(app, ui, path, crate::ask_save::Mode::Edit);
    app.links.pending = Some((String::from(path), Pending::Sub(String::from(sub)), 3));
    ui.repass();
}

// a sub-address in the drawing open now: its page, the shape on it
fn show_sub(app: &mut Diagrammer, ui: &mut Ui, sub: &str) {
    let sub = sub.trim();
    if sub.is_empty() {
        return;
    }
    let Some(o) = app.opened.as_ref() else { return };
    let Some(page) = diagram_view::export::page_by_name(&o.doc, sub) else { return };
    let Some(k) = o.tabs.iter().position(|t| t.page == page) else { return };
    let name = sub.split_once('/').map(|(_, n)| n.split(',').next().unwrap_or("").trim()).unwrap_or("");
    let target = if name.is_empty() { None } else { crate::dlg_link::shape_named(&o.doc, page, name) };
    crate::cmds_text::show_shape(app, ui, k, target);
}

/// every pass: what waits for its drawing (after the file's own page and zoom were applied)
pub(crate) fn frame(app: &mut Diagrammer, ui: &mut Ui) {
    let Some((path, what, n)) = app.links.pending.take() else { return };
    if !is_open(app, Some(&path), 0) {
        // still asking (or saving first): wait; else the drawing did not open
        if app.ask.open.get() != 0 || app.save_dlg.get() != 0 {
            app.links.pending = Some((path, what, n));
        }
        return;
    }
    if app.fit_again || n > 0 {
        app.links.pending = Some((path, what, if app.fit_again { n } else { n - 1 }));
        ui.repass();
        return;
    }
    match what {
        Pending::Place(p) => restore(app, ui, &p),
        Pending::Sub(s) => show_sub(app, ui, &s),
    }
}

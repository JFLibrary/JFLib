// edit_doc -- (JD7) the drawing as a document to edit: every gesture as one transaction with
// the formula engine's recalculation in it, the live preview of a drag, undo and redo through
// ui::History, a new drawing (diagram_io::vsdx::new_document), saving (vsdx::write)
//
//   EditState                    per open drawing: the engine, the history, the preview of the
//                                gesture in progress, the file and its format, what changed
//   edit(o, label, done, f)      run f in a transaction: the preview so far is taken back, f
//                                writes cells (ops, glue: user_set, recalc_cells), the change
//                                is kept as the preview (done = false) or recorded as one undo
//                                step (done = true); a refused edit changes nothing
//   cancel(o)                    take the preview back (Esc during a drag)
//   undo(o) / redo(o)            a step back / forward, then the engine's dependencies again
//   new_drawing(app, ui)         "Zeichnung1", "Zeichnung2" ... (a counter per run, DM-01)
//   save(app, ui, as_new)        Speichern: to the file it came from (in its format), else and
//                                for Speichern unter the file dialog; save_to(app, ui, path)
//   save_in(app, ui, dir, ext)   (JD15) Speichern unter's dialog in a folder (the folders used
//                                last, UI-08) with a file type (Dateityp ändern, UI-11)
//
// (JD15) A drawing opened read-only (DM-09, EditState::read_only) is edited like any other, but
// Speichern asks for another file; its own file is never written.  A new drawing's Speichern
// unter starts in the option Standardspeicherort für Zeichnungen (UI-15).  The history keeps
// the option Anzahl der Rückgängig-Schritte (UI-18; a change applies to the next drawing).  A
// drawing opens on its TopPage and is saved with the page shown as its TopPage (DM-04).  After
// writing, an action that waited for the save goes on (ask_save.rs, UI-12).
//
// The flow of a gesture (jd6-formeln.md): cells through Engine::user_set (GUARD, SETATREF) and
// recalc_cells inside the transaction, so undo takes the results back with the change; after
// undo or redo Engine::refresh records the dependencies of the touched sheets anew.  Nothing is
// computed when a file opens.  While a drag runs, each step takes the last preview back and
// applies the whole gesture from its start (the widget reports totals), so the drawing shows
// the real result -- connectors routed, formulas computed -- at every step (ZF-09).

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::{Change, DocKind, Document, EditError, SheetRef, Transaction};
use diagram_io::vsdx::{self, Format, Measure, WriteOptions};
use ui::i18n::{t, tf};
use ui::*;

use crate::viewer::Opened;
use crate::Diagrammer;

/// one undo step: a committed transaction
pub(crate) struct Step(pub Change);

impl Edit<Document> for Step {
    fn apply(&mut self, d: &mut Document) {
        self.0.redo(d);
    }
    fn revert(&mut self, d: &mut Document) {
        self.0.undo(d);
    }
    fn label(&self) -> &str {
        self.0.label()
    }
    fn merge(&mut self, next: &mut dyn Edit<Document>) -> bool {
        next.value().and_then(|v| v.downcast_ref::<Step>()).is_some_and(|n| self.0.merge(&n.0))
    }
    fn value(&self) -> Option<&dyn core::any::Any> {
        Some(self)
    }
}

/// what an open drawing needs for editing
pub(crate) struct EditState {
    pub eng: Engine,
    pub history: History<Document>,
    /// the change of the gesture in progress (applied, not in the history yet)
    pub preview: Option<Change>,
    /// the file it was read from or saved to (None: a new drawing)
    pub path: Option<String>,
    pub format: Format,
    /// counts every change (the canvas' version)
    pub rev: u32,
    /// sheets changed since the page views were brought up to date
    pub changed: Vec<SheetRef>,
    /// the page views must be built anew (shapes added, removed, reordered; undo)
    pub rebuild: bool,
    /// (JD11) Design auf neue Shapes anwenden: off, shapes an edit adds get no design
    pub theme_new_shapes: bool,
    /// (JD8 rest: pages) pages the last gesture grew or shrank (Automatisch anpassen) and how far
    /// their drawing moved in world units (pages::sync moves the view along)
    pub grown: Vec<(diagram_core::PageRef, [f32; 2])>,
    /// (JD15, DM-09) opened read-only: Speichern goes to Speichern unter, the file stays
    pub read_only: bool,
}

impl EditState {
    pub(crate) fn new(path: Option<String>, format: Format, metrics: Option<Rc<dyn diagram_core::formula::TextMetrics>>) -> EditState {
        EditState {
            eng: match metrics {
                Some(m) => Engine::with_metrics(m),
                None => Engine::new(),
            },
            history: History::new(500),
            preview: None,
            path,
            format,
            rev: 0,
            changed: Vec::new(),
            rebuild: false,
            theme_new_shapes: true,
            grown: Vec::new(),
            read_only: false,
        }
    }

    fn touched(&mut self, c: &Change, structural: bool) {
        self.changed.extend(c.sheets());
        self.rebuild |= structural;
        self.rev = self.rev.wrapping_add(1);
    }
}

/// run `f` as one transaction (see the file header) -> what f returned (Err: nothing changed)
pub(crate) fn edit<T>(o: &mut Opened, label: &str, done: bool, f: impl FnOnce(&mut Transaction, &mut Engine) -> Result<T, EditError>) -> Result<T, EditError> {
    take_back(o);
    let ed = &mut o.ed;
    let before = if ed.theme_new_shapes { Vec::new() } else { crate::design_gallery::shapes_now(&o.doc) };
    // (JD8 rest) pages with active layers: new shapes go onto them (layers.rs)
    let active = crate::layers::active_before(&o.doc);
    let mut tx = o.doc.transaction(label);
    let r = f(&mut tx, &mut ed.eng).and_then(|v| {
        if !ed.theme_new_shapes {
            crate::design_gallery::unthemed_new(&mut tx, &mut ed.eng, &before)?;
        }
        if !active.is_empty() {
            crate::layers::assign_new(&mut tx, &active)?;
        }
        // (JD8 rest: pages) Automatisch anpassen: the pages a finished gesture changed grow or
        // shrink in tiles of their printed sheet, in the same undo step
        if done {
            let grown = crate::page_size::after_gesture(&mut tx, &mut ed.eng)?;
            ed.grown.extend(grown);
        }
        Ok(v)
    });
    match r {
        Ok(v) => {
            if let Some(c) = tx.commit() {
                let structural = changes_structure(&c);
                ed.touched(&c, structural);
                if done {
                    // (S6 wave 2) the scripts hear of it (cell_changed, shape_added, shape_deleted)
                    crate::script_events::app_change(&mut o.script.model, &o.doc, &c);
                    ed.history.record(Box::new(Step(c)));
                } else {
                    ed.preview = Some(c);
                }
            }
            Ok(v)
        }
        Err(e) => {
            tx.rollback();
            // the engine saw cells of the refused edit: it builds its graph again when needed
            ed.eng.reset();
            Err(e)
        }
    }
}

// whether a change adds, removes or reorders shapes (then the views are built anew): its sheets
// include shapes that no longer exist or the page's own sheet (Connect entries, shape order)
fn changes_structure(c: &Change) -> bool {
    c.sheets().iter().any(|s| matches!(s, SheetRef::Page(_) | SheetRef::Master(_) | SheetRef::Style(_) | SheetRef::Document))
}

// take the preview of the gesture back
fn take_back(o: &mut Opened) {
    if let Some(mut c) = o.ed.preview.take() {
        // (a change that no longer fits refuses and leaves the drawing as it is)
        c.undo(&mut o.doc);
        let sheets = c.sheets();
        o.ed.eng.refresh(&o.doc, &sheets);
        o.ed.changed.extend(sheets);
        o.ed.rebuild |= changes_structure(&c);
        o.ed.rev = o.ed.rev.wrapping_add(1);
    }
}

/// take the preview back (Esc during a drag)
pub(crate) fn cancel(o: &mut Opened) {
    take_back(o);
}

/// a step back -> done
pub(crate) fn undo(o: &mut Opened) -> bool {
    take_back(o);
    if !o.ed.history.undo(&mut o.doc) {
        return false;
    }
    let sheets = o.ed.history.redo_value().and_then(|v| v.downcast_ref::<Step>()).map(|s| s.0.sheets()).unwrap_or_default();
    after_history(o, sheets);
    // (S6 wave 2) what the step undid, as the scripts' events
    crate::script_events::after_history(o, true);
    true
}

/// a step forward -> done
pub(crate) fn redo(o: &mut Opened) -> bool {
    take_back(o);
    if !o.ed.history.redo(&mut o.doc) {
        return false;
    }
    let sheets = o.ed.history.undo_value().and_then(|v| v.downcast_ref::<Step>()).map(|s| s.0.sheets()).unwrap_or_default();
    after_history(o, sheets);
    crate::script_events::after_history(o, false);
    true
}

/// (S6 wave 2) a change made outside edit -- a script's run, a drawing's script edited -- as one
/// undo step (steps of one merge key merge)
pub(crate) fn record(o: &mut Opened, c: Change) {
    let structural = changes_structure(&c);
    o.ed.touched(&c, structural);
    o.ed.history.record(Box::new(Step(c)));
}

fn after_history(o: &mut Opened, sheets: Vec<SheetRef>) {
    o.ed.eng.refresh(&o.doc, &sheets);
    o.ed.changed.extend(sheets);
    // shapes may come back or go: the views anew
    o.ed.rebuild = true;
    o.ed.rev = o.ed.rev.wrapping_add(1);
}

// ---------------------------------------------------------------- new, save

static NEW_COUNT: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

/// a new empty drawing (Neu › Leere Zeichnung, and at start): metric unless the options say US
pub(crate) fn new_drawing(app: &mut Diagrammer, ui: &mut Ui, us: bool) {
    let mut doc = vsdx::new_document(DocKind::Drawing, if us { Measure::Us } else { Measure::Metric });
    // the page's shown name in the user's language ("Seite-1"); NameU stays "Page-1"
    let first: Vec<_> = doc.pages().collect();
    for (i, p) in first.into_iter().enumerate() {
        let n = doc.intern(&tf("Seite-{}", &[&format!("{}", i + 1)]));
        if let Some(pg) = doc.page_mut(p) {
            pg.header.name = Some(n);
        }
    }
    let name = next_name();
    let format = Format { kind: DocKind::Drawing, macros: false };
    install(app, ui, doc, name, None, format, None);
}

/// the name of the next new drawing: "Zeichnung1", "Zeichnung2" ... (also from a template, JD13)
pub(crate) fn next_name() -> String {
    let n = NEW_COUNT.fetch_add(1, core::sync::atomic::Ordering::Relaxed) + 1;
    tf("Zeichnung{}", &[&format!("{n}")])
}

/// make `doc` the open drawing (opened from a file, or new)
pub(crate) fn install(app: &mut Diagrammer, ui: &mut Ui, doc: Document, name: String, path: Option<String>, format: Format, notice: Option<(String, String)>) {
    // (JD8 rest: pages) foreground pages first, then the background pages
    let tabs = crate::pages::tabs_of(&doc);
    let serial = app.opened.as_ref().map_or(1, |o| o.serial.wrapping_add(1));
    let metrics = Some(crate::viewer::metrics(app));
    let mut ed = EditState::new(path, format, metrics);
    // (JD15, UI-18) Datei › Optionen › Erweitert › Anzahl der Rückgängig-Schritte
    ed.history = History::new(app.opts.get(&crate::options::UNDO_LEVELS).clamp(1, 99) as usize);
    // (JD15, DM-04) the page the file names as its TopPage first
    let top = doc.settings.top_page.and_then(|id| tabs.iter().position(|t| doc.page(t.page).is_some_and(|p| p.header.id == id))).unwrap_or(0);
    let n = tabs.len();
    app.opened = Some(Opened::new(doc, name, tabs, notice, serial, ed));
    let _ = n;
    app.error = None;
    app.page_tab = top as i32;
    app.backstage = None;
    app.se = SeState::new();
    // (JD10) the drawing's own switch for the Verbindungspfeile
    app.structs.arrows = app.opened.as_ref().is_none_or(|o| crate::structures_cmds::arrows_of(&o.doc));
    app.canvas.request_fit();
    app.fit_again = true;
    ui.repass();
}

/// Speichern (as_new = false) / Speichern unter: to the drawing's file, else ask for one
pub(crate) fn save(app: &mut Diagrammer, ui: &mut Ui, as_new: bool) {
    let Some(o) = app.opened.as_ref() else { return };
    // (JD15, DM-09) a drawing opened read-only goes to another file; (JD16) a file of the XML
    // format of 2003-2010 is never written back: a new name; (JD17) nor a binary one (NO-12)
    match (&o.ed.path, as_new || o.ed.read_only) {
        (Some(p), false) if !crate::doc_file::is_xml(p) && !crate::doc_file::is_binary(p) => {
            let p = p.clone();
            save_to(app, ui, &p);
        }
        _ => save_in(app, ui, None, None),
    }
}

/// (JD15) Speichern unter's dialog in folder `dir` (None: --save-dir, else the folder of the
/// drawing's file; a new drawing: the option Standardspeicherort für Zeichnungen, else --save-dir,
/// else the dialog's own start)
/// with extension `ext` (None: the drawing's format)
pub(crate) fn save_in(app: &mut Diagrammer, ui: &mut Ui, dir: Option<&str>, ext: Option<&str>) {
    let Some(o) = app.opened.as_ref() else { return };
    let stem = o.name.clone();
    let ext = String::from(ext.unwrap_or(o.ed.format.extension()));
    let absolute = |d: String| if d.starts_with('/') || d.get(1..2) == Some(":") || d.contains("://") { d } else { format!("{}/{}", plat::cwd(), d) };
    let drawings = String::from(app.opts.get(&crate::options::DRAWINGS).trim());
    let dir = match (dir, &o.ed.path) {
        (Some(d), _) => Some(String::from(d)),
        // (JD16) --save-dir (a test aid) wins when given: the files a test opens from its own folder
        // stay as they are
        (None, Some(_)) if plat::arg_value("--save-dir").is_some() => plat::arg_value("--save-dir").map(absolute),
        (None, Some(p)) => p.rsplit_once(['/', '\\']).map(|x| String::from(x.0)),
        // (UI-15) the option, else --save-dir (a test aid)
        (None, None) if !drawings.is_empty() => Some(absolute(drawings)),
        (None, None) => plat::arg_value("--save-dir").map(absolute),
    };
    app.save_path = match dir {
        Some(d) => format!("{}/{stem}.{ext}", d.trim_end_matches(['/', '\\'])),
        None => format!("{stem}.{ext}"),
    };
    app.backstage = None;
    app.save_dlg.set(1);
    ui.repass();
}

/// write the drawing to `path` (its format from the extension; unknown: .vsdx appended)
pub(crate) fn save_to(app: &mut Diagrammer, ui: &mut Ui, path: &str) -> bool {
    let ext = path.rsplit_once('.').map(|x| x.1).unwrap_or("");
    let (path, format) = match Format::from_extension(ext) {
        Some(f) => (String::from(path), f),
        None => (format!("{path}.vsdx"), Format { kind: DocKind::Drawing, macros: false }),
    };
    // (JD13) a template keeps the open stencils (EX-11, VL-02)
    let windows = (format.kind == DocKind::Template).then(|| crate::templates::windows_of_panel(app));
    // (JD16, DF-04) a macro project into a format without macros: ask first
    if !format.macros && app.opened.as_ref().is_some_and(|o| o.doc.macros) {
        crate::doc_file::ask_macros(app, ui, &path);
        return false;
    }
    // (JD16, DF-10) an own file keeps its window state
    crate::doc_file::before_save(app, format);
    let shown = app.page_index();
    let Some(o) = app.opened.as_mut() else { return false };
    // (JD15, DM-09) the file opened read-only is never written
    if o.ed.read_only && o.ed.path.as_deref() == Some(path.as_str()) {
        let name = String::from(plat::display_name(&path));
        app.error = Some((tf("„{}“ kann nicht gespeichert werden.", &[&name]), String::from(t("Die Zeichnung ist schreibgeschützt geöffnet. Speichern Sie sie unter einem anderen Namen."))));
        ui.repass();
        return false;
    }
    take_back(o);
    // (S6 wave 2) what the editor of a drawing's script holds goes into the drawing first
    crate::script_ui::flush_doc(o);
    // (JD15, DM-04) the page shown is the file's TopPage, as Visio writes it
    if let Some(id) = o.tabs.get(shown).and_then(|tab| o.doc.page(tab.page)).map(|p| p.header.id) {
        o.doc.settings.top_page = Some(id);
    }
    if let Some(w) = windows {
        diagram_io::template::set_stencil_windows(&mut o.doc, &w);
    }
    let name = String::from(plat::display_name(&path));
    let opts = WriteOptions { format: Some(format), ..WriteOptions::DEFAULT };
    let bytes = match vsdx::write(&o.doc, &opts) {
        Ok(b) => b,
        Err(e) => {
            app.error = Some((tf("„{}“ kann nicht gespeichert werden.", &[&name]), format!("{e}")));
            ui.repass();
            return false;
        }
    };
    if !plat::write_file(&path, &bytes) {
        app.error = Some((tf("„{}“ kann nicht gespeichert werden.", &[&name]), String::from(t("Die Datei lässt sich nicht schreiben."))));
        ui.repass();
        return false;
    }
    let stem = String::from(name.rsplit_once('.').map_or(name.as_str(), |x| x.0));
    o.name = stem;
    o.ed.path = Some(path.clone());
    o.ed.format = format;
    o.ed.history.mark_saved();
    o.ed.read_only = false;
    // (S6 wave 2) the scripts' saved event
    crate::script_ui::saved(o, &path);
    app.error = None;
    ui.recent_add(&path);
    ui.repass();
    // (JD15, UI-12) what waited for the save goes on (closing, a new drawing, opening, quitting)
    crate::ask_save::saved(app, ui);
    true
}

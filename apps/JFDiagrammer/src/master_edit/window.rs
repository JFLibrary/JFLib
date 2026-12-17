// window -- (JD50, RK-10) the master window: a master edited with every drawing tool in place of
// the drawing view, until it is closed
//
//   open(app, ui, src)          the master of the drawing (Src::Drawing) or of a stencil
//                               (Src::Stencil) as the only page of a working copy of its document
//                               (diagram_core::instance::master_document): the drawing waits
//                               behind it (parked), the register Master-Tools › Master bearbeiten
//                               shows, every register, tool and pane works on the copy
//   close(app, ui, update)      back to the drawing; update = None asks when there are changes
//                               ("Master „X“ und die n Shapes, die ihn nutzen, aktualisieren?"),
//                               Some(true) takes them over, Some(false) drops them
//   bar(app, ui)                the bar above the canvas: what is edited, Master schließen,
//                               Verwerfen
//   edited(app) -> Option<MasterRef>   the master in the window (the copy keeps its slot)
//
// Taking the changes over: several top-level shapes become one group (a master has one master
// shape), the page goes back into the copy's master (page_into_master), the master gets a new
// UniqueID (its BaseID stays, MS-02) and, when IconUpdate is on, its icon rendered again; then
// instance::replace_master puts it into the original document -- for the drawing as one undo step
// (edit_doc::edit) with the engine's recalculation of every instance (their own cells stay,
// MS-10), for a stencil into its document (changed, saved with the stencil; the drawing's copies
// of that master stay as they are, as in Visio).
//
// Why in place and not a window of its own: JFDiagrammer shows one drawing (UI-01, several, comes
// with JD25), in the browser and on Android too; as with Gruppe öffnen (groups_view.rs) the panes,
// rulers, zoom and every command stay as they are.  While the master window is open the drawing's
// file commands (Neu, Öffnen, Schließen, Speichern) and the page commands wait (available).

use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::{instance, Document, MasterRef, Owner, PageRef, ShapeRef, SheetRef};
use diagram_io::stencil as own;
use diagram_io::vsdx::Format;
use ui::i18n::{t, tf};
use ui::*;

use crate::stencils;
use crate::viewer::Opened;
use crate::{edit_doc, Diagrammer};

const ID: u32 = 0x7A51_0000;

/// where the edited master comes from
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Src {
    Drawing(MasterRef),
    Stencil(u32, MasterRef),
}

/// the open master window
pub(crate) struct MasterWin {
    src: Src,
    /// the drawing while the master is edited, its page tab
    parked: Option<Opened>,
    page_tab: i32,
    /// the working copy's page
    page: PageRef,
    /// the master's name, the number of shapes that use it (a drawing's master)
    name: String,
    uses: usize,
    /// the close question
    ask: Shared<i32>,
    /// the register shown before
    reg: crate::ribbon::Reg,
}

impl MasterWin {
    /// the parked drawing's document
    pub(crate) fn parked_doc(&self) -> Option<&Document> {
        self.parked.as_ref().map(|o| &o.doc)
    }

    /// the parked drawing's serial and revision
    pub(crate) fn parked_ver(&self) -> (u32, u32) {
        self.parked.as_ref().map_or((0, 0), |o| (o.serial, o.ed.rev))
    }
}

/// the master in the window
pub(crate) fn edited(app: &Diagrammer) -> Option<MasterRef> {
    app.more.masters.win.as_ref().map(|w| match w.src {
        Src::Drawing(m) | Src::Stencil(_, m) => m,
    })
}

/// a copy of the working document with the page as the master again (the master as it would be
/// taken over now: for its icon)
pub(crate) fn current(app: &Diagrammer) -> Option<(Document, MasterRef)> {
    let w = app.more.masters.win.as_ref()?;
    let m = match w.src {
        Src::Drawing(m) | Src::Stencil(_, m) => m,
    };
    let mut d = app.opened.as_ref()?.doc.clone();
    instance::page_into_master(&mut d, w.page, m).then_some((d, m))
}

/// whether the master window is open
pub(crate) fn is_open(app: &Diagrammer) -> bool {
    app.more.masters.win.is_some()
}

/// open the master window on master `src`
pub(crate) fn open(app: &mut Diagrammer, ui: &mut Ui, src: Src) {
    if app.more.masters.win.is_some() {
        return;
    }
    let lang = stencils::lang();
    let (doc, m) = match src {
        Src::Drawing(m) => (app.opened.as_ref().map(|o| &o.doc), m),
        Src::Stencil(key, m) => (app.stencils.get(key).map(|l| &l.doc), m),
    };
    let Some(doc) = doc else { return };
    if doc.master(m).is_none() {
        return;
    }
    let name = String::from(instance::MasterTexts::of(doc, m).name(lang));
    let uses = if matches!(src, Src::Drawing(_)) { instance::instances_of(doc, m).len() } else { 0 };
    let Some((work, page)) = instance::master_document(doc, m) else { return };
    // the text being typed, an open group: done first
    if app.text.is_some() {
        crate::edit_text::finish(app, ui);
    }
    app.groups.view = None;
    let parked = app.opened.take();
    let serial = parked.as_ref().map_or(0x4000_0001, |o| o.serial ^ 0x4000_0000);
    let tabs = crate::pages::tabs_of(&work);
    let mut ed = edit_doc::EditState::new(None, Format { kind: diagram_core::DocKind::Drawing, macros: false }, Some(crate::viewer::metrics(app)));
    ed.history = History::new(app.opts.get(&crate::options::UNDO_LEVELS).clamp(1, 99) as usize);
    let title = tf("{} (Master)", &[&name]);
    app.opened = Some(Opened::new(work, title, tabs, None, serial, ed));
    let reg = app.reg;
    app.more.masters.win = Some(MasterWin { src, parked, page_tab: app.page_tab, page, name, uses, ask: Shared::new(0), reg });
    app.page_tab = 0;
    app.se = SeState::new();
    app.text = None;
    app.reg = crate::ribbon::Reg::Master;
    app.canvas.request_fit();
    app.fit_again = true;
    ui.repass();
}

/// close the master window (see the head of this file)
pub(crate) fn close(app: &mut Diagrammer, ui: &mut Ui, update: Option<bool>) {
    let Some(w) = app.more.masters.win.as_ref() else { return };
    let changed = app.opened.as_ref().is_some_and(|o| o.ed.history.can_undo());
    let update = match update {
        Some(u) => u && changed,
        None if changed => {
            w.ask.set(1);
            ui.repass();
            return;
        }
        None => false,
    };
    if app.text.is_some() {
        crate::edit_text::finish(app, ui);
    }
    let Some(w) = app.more.masters.win.take() else { return };
    let work = app.opened.take();
    app.opened = w.parked;
    app.page_tab = w.page_tab;
    app.se = SeState::new();
    app.text = None;
    app.groups.view = None;
    if app.reg == crate::ribbon::Reg::Master {
        app.reg = if w.reg == crate::ribbon::Reg::Master { crate::ribbon::Reg::Start } else { w.reg };
    }
    app.canvas.request_fit();
    app.fit_again = true;
    if update {
        if let Some(mut o) = work {
            take_over(app, ui, w.src, &mut o.doc, w.page);
        }
    }
    ui.repass();
}

// the working copy's page as the master (see the head of this file), into its document
fn take_over(app: &mut Diagrammer, ui: &mut Ui, src: Src, work: &mut Document, page: PageRef) {
    let m = match src {
        Src::Drawing(m) | Src::Stencil(_, m) => m,
    };
    // one master shape: several top-level shapes become a group
    let tops: Vec<ShapeRef> = work.top_shapes(Owner::Page(page)).collect();
    if tops.len() > 1 {
        let mut eng = Engine::new();
        let mut tx = work.transaction("");
        if diagram_core::ops::group(&mut tx, &mut eng, Owner::Page(page), &tops).is_ok() {
            tx.commit();
        }
    }
    if !instance::page_into_master(work, page, m) {
        return;
    }
    {
        let mut tx = work.transaction("");
        if own::finish_master(&mut tx, m, super::ops::ids()).is_ok() {
            tx.commit();
        }
    }
    super::ops::finish_icon(work, m);
    let work: &Document = work;
    match src {
        Src::Drawing(_) => {
            let Some(o) = app.opened.as_mut() else { return };
            let old: Vec<SheetRef> = o.doc.all_shapes(Owner::Master(m)).map(SheetRef::Shape).collect();
            let label = t("Master bearbeiten");
            let _ = edit_doc::edit(o, label, true, |tx, eng| {
                let insts = instance::replace_master(tx, m, work, m)?;
                let mut sheets = old;
                sheets.extend(tx.doc().all_shapes(Owner::Master(m)).map(SheetRef::Shape));
                for i in insts {
                    subtree(tx.doc(), i, &mut sheets);
                }
                eng.recalc(tx, &sheets)?;
                Ok(())
            });
        }
        Src::Stencil(key, _) => {
            {
                let Some(l) = app.stencils.get_mut(key) else { return };
                let mut tx = l.doc.transaction(t("Master bearbeiten"));
                match instance::replace_master(&mut tx, m, work, m) {
                    Ok(_) => {
                        tx.commit();
                        l.rebuild_entries();
                        l.dirty = true;
                    }
                    Err(_) => tx.rollback(),
                }
            }
            stencils::save_favorites(app, ui, key);
        }
    }
}

// the sheets of a shape and its subshapes
fn subtree(doc: &Document, s: ShapeRef, out: &mut Vec<SheetRef>) {
    out.push(SheetRef::Shape(s));
    if let Some(sh) = doc.shape(s) {
        for c in sh.children() {
            subtree(doc, c, out);
        }
    }
}

/// Master-Shape bearbeiten (the explorer's master) in the window
pub(crate) fn open_target(app: &mut Diagrammer, ui: &mut Ui) {
    match super::ops::target(app) {
        Some(super::ops::Target::Stencil(key, m)) => open(app, ui, Src::Stencil(key, m)),
        Some(super::ops::Target::Drawing(m)) => open(app, ui, Src::Drawing(m)),
        _ => {}
    }
}

/// Master bearbeiten (a shape's menu): the master of the selected shape
pub(crate) fn open_shape_master(app: &mut Diagrammer, ui: &mut Ui) {
    let Some(m) = shape_master(app) else { return };
    open(app, ui, Src::Drawing(m));
}

/// the master of the first selected shape (None: none, or the master window is open)
pub(crate) fn shape_master(app: &Diagrammer) -> Option<MasterRef> {
    if app.more.masters.win.is_some() {
        return None;
    }
    let &s = crate::edit_canvas::selected(app).first()?;
    app.opened.as_ref()?.doc.master_of(s)
}

/// above the canvas while a master is edited: what, Master schließen, Verwerfen; the question
pub(crate) fn bar(app: &mut Diagrammer, ui: &mut Ui) {
    let Some(w) = app.more.masters.win.as_ref() else { return };
    let (src, name, uses) = (w.src, w.name.clone(), w.uses);
    let text = match src {
        Src::Drawing(_) => {
            let drawing = w.parked.as_ref().map(|o| o.name.clone()).unwrap_or_default();
            match uses {
                0 => tf("Sie bearbeiten den Master „{}“ der {}.", &[&name, &drawing]),
                1 => tf("Sie bearbeiten den Master „{}“ der {}. Beim Schließen übernimmt ihn das Shape, das ihn nutzt.", &[&name, &drawing]),
                n => tf("Sie bearbeiten den Master „{}“ der {}. Beim Schließen übernehmen ihn alle {} Shapes, die ihn nutzen.", &[&name, &drawing, &alloc::format!("{n}")]),
            }
        }
        Src::Stencil(key, _) => {
            let st = app.stencils.get(key).map(|l| l.title(stencils::lang())).unwrap_or_default();
            tf("Sie bearbeiten den Master „{}“ der Schablone „{}“.", &[&name, &st])
        }
    };
    ui.next_size(-1, 32);
    ui.box_begin(0, BOX_H | BOX_LAYER, 6);
    ui.next_size(-1, 28);
    ui.text(TS_BODY, &text);
    ui.next_size(0, 28);
    if ui.button(ID + 1, crate::commands::label(crate::commands::MASTER_CLOSE)) & EV_ACT != 0 {
        close(app, ui, None);
    }
    ui.next_size(0, 28);
    if ui.button(ID + 2, t("Verwerfen")) & EV_ACT != 0 {
        close(app, ui, Some(false));
    }
    ui.box_end();
}

/// every pass: the close question
pub(crate) fn dialog(app: &mut Diagrammer, ui: &mut Ui) {
    let Some(w) = app.more.masters.win.as_ref() else { return };
    let open = w.ask.clone();
    let (src, name, uses) = (w.src, w.name.clone(), w.uses);
    if !ui.dialog_begin(ID + 0x10, t("Master schließen"), &open) {
        return;
    }
    let q = match src {
        Src::Drawing(_) if uses == 1 => tf("Master „{}“ und das Shape, das ihn nutzt, aktualisieren?", &[&name]),
        Src::Drawing(_) if uses > 1 => tf("Master „{}“ und die {} Shapes, die ihn nutzen, aktualisieren?", &[&name, &alloc::format!("{uses}")]),
        Src::Drawing(_) => tf("Master „{}“ aktualisieren?", &[&name]),
        Src::Stencil(key, _) => {
            let st = app.stencils.get(key).map(|l| l.title(stencils::lang())).unwrap_or_default();
            tf("Änderungen an „{}“ in „{}“ übernehmen?", &[&name, &st])
        }
    };
    ui.next_size(400, 0);
    ui.text(TS_BODY | TX_WRAP, &q);
    let r = ui.dialog_buttons(Some(crate::tc("Aktualisieren|Master")), Some(t("Nicht aktualisieren")), Some(t("Abbrechen")));
    ui.dialog_end();
    match r {
        DLG_PRIMARY => {
            open.set(0);
            close(app, ui, Some(true));
        }
        DLG_SECONDARY => {
            open.set(0);
            close(app, ui, Some(false));
        }
        DLG_CLOSE => open.set(0),
        _ => {}
    }
    if r != DLG_NONE {
        ui.repass();
    }
}

/// Seite an Shapes anpassen: the master page as large as its shapes, the shapes at its origin
pub(crate) fn fit_page(app: &mut Diagrammer, ui: &mut Ui) {
    let Some(page) = app.more.masters.win.as_ref().map(|w| w.page) else { return };
    let Some(o) = app.opened.as_mut() else { return };
    let tops: Vec<ShapeRef> = o.doc.top_shapes(Owner::Page(page)).collect();
    let Some(b) = diagram_core::ops::bounds(&o.doc, &tops) else { return };
    let _ = edit_doc::edit(o, crate::commands::label(crate::commands::MASTER_FIT), true, |tx, eng| {
        diagram_core::ops::move_shapes(tx, eng, &tops, [-b[0], -b[1]])?;
        for (cell, v) in [("PageWidth", b[2] - b[0]), ("PageHeight", b[3] - b[1])] {
            let a = tx.single(cell);
            // in the unit the page shows (mm in a metric drawing)
            let mm = tx.doc().sheet(SheetRef::Page(page)).and_then(|s| s.cell(a.cell)).and_then(|c| c.unit) == Some(diagram_core::Unit::Millimeters);
            let (v, u) = if mm { (v.max(0.01) * 25.4, diagram_core::Unit::Millimeters) } else { (v.max(0.01), diagram_core::Unit::Inches) };
            tx.set_length(SheetRef::Page(page), &a, v, u)?;
        }
        Ok(())
    });
    app.canvas.request_fit();
    ui.repass();
}

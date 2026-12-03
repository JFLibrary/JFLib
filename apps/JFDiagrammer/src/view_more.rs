// view_more -- (JD22 view) Präsentationsmodus (ZF-17, RA-01, KB-14), the mini toolbar (ZF-11), text zoom
// (ZF-16), the stamp tool (ZF-19), Zeichnung zentrieren (ZF-20), the rulers' zero point (ZF-21) and the
// dialog Lineal und Gitternetz (RA-04)
//
// Its commands are ids 0x22C0 .. 0x22FF in commands.rs; owned_cmds.rs asks this module for them.  Its
// parts:
//   view_more/present.rs   PRESENTATION (F5, Ansicht › Präsentationsmodus, the status bar's button):
//                          the page alone over the whole screen, paging, links, Esc
//   view_more/rulers.rs    the rulers' zero point (Ctrl + drag from the corner or a ruler, a double
//                          click on the corner), the grid and the rulers following the page's Ruler &
//                          Grid cells, RULER_GRID's dialog (the launcher of Ansicht › Anzeigen)
//   view_more/mini.rs      the mini toolbar at a right click on a shape (over the context menu) and at a
//                          text selection while text is edited
//   here                   STAMP_TOOL (Ctrl+Shift+S): every click on the page drops the master marked in
//                          the Shapes panel, Esc or the pointer tool ends it; CENTER_DRAWING (Start ›
//                          Anordnen › Positionieren); text zoom (Datei › Optionen › Erweitert)
//
// Hooks in shared files (each marked "(JD22 view)"): shell::frame (the presentation instead of the
// window), panes::status (the presentation button), edit_canvas (the corner, the rulers' zero point
// and subdivisions, the grid's steps and origin), edit_text::frame (text zoom; the mini toolbar's
// widgets keep the editing), stencils_drop (the stamp keeps the tile armed, Esc ends it), options.rs
// (the two options), ribbon.rs (the launcher of Anzeigen, Zeichnung zentrieren in Positionieren),
// format_menus.rs (the font boxes with widget ids of their own).
//
// Visio's rules taken (Visio 16, help and ShapeSheet reference; Annahme where not checked in Visio):
// * Präsentationsmodus shows the foreground pages one after the other (background pages only under
//   them), each fitted on black; Esc ends it and gives back the page and the view.  A click on a
//   shape with a hyperlink follows it, any other click goes on (Annahme: Visio goes on with a click
//   on the page too).
// * The stamp tool drops the master selected in the Shapes window with its pin at the click
//   (Visio 2016 Step by Step, chapter 2; one undo step per click).
// * Text zoom: Visio's option "Text automatisch zoomen beim Bearbeiten unter: 8 Punkt"; text that
//   shows smaller than that is edited at its size at 100 %, at least at the threshold (Annahme for
//   the size Visio enlarges to); else at the size it shows.

mod mini;
mod present;
mod rulers;

use alloc::string::String;
use alloc::vec::Vec;

use ui::i18n::t;
use ui::*;

use crate::commands::{CENTER_DRAWING, POINTER, PRESENTATION, RULER_GRID, STAMP_TOOL};
use crate::Diagrammer;

pub(crate) use mini::owns_widget as mini_widget;
pub(crate) use present::{present, status_button};
pub(crate) use rulers::{corner, grid, ruler_event, ruler_opts, ruler_zero};

/// widget ids of this module: 0xC900 .. 0xCBFF
pub(crate) const ID: u32 = 0xC900;

/// the module's state (Diagrammer::more)
#[derive(Default)]
pub(crate) struct State {
    /// the presentation while it runs
    pres: present::Pres,
    /// the rulers' zero point being dragged, the dialog Lineal und Gitternetz
    rulers: rulers::Rulers,
    /// the mini toolbar while it shows
    mini: mini::Mini,
    /// the stamp tool was on in the last pass (another tool ends it: the tile goes unarmed)
    stamp_was: bool,
}

/// the command is this module's and works
pub(crate) fn owns(id: u32) -> bool {
    matches!(id, PRESENTATION | STAMP_TOOL | CENTER_DRAWING | RULER_GRID)
}

/// run one of this module's commands -> handled
pub(crate) fn run(app: &mut Diagrammer, ui: &mut Ui, id: u32) -> bool {
    match id {
        PRESENTATION => present::toggle(app, ui),
        STAMP_TOOL => {
            app.tool = if app.tool == STAMP_TOOL { POINTER } else { STAMP_TOOL };
            ui.repass();
        }
        CENTER_DRAWING => center_drawing(app, ui),
        RULER_GRID => rulers::open_dialog(app, ui),
        _ => return false,
    }
    true
}

/// the toggle is on
pub(crate) fn checked(app: &Diagrammer, id: u32) -> bool {
    match id {
        PRESENTATION => present::on(app),
        STAMP_TOOL => app.tool == STAMP_TOOL,
        _ => false,
    }
}

/// the command can run now (true for any other command)
pub(crate) fn available(app: &Diagrammer, id: u32) -> bool {
    // while the page is presented only the presentation's own command works (the shortcuts of the
    // others would change a drawing nobody sees)
    if present::on(app) {
        return id == PRESENTATION;
    }
    let drawing = app.opened.as_ref().is_some_and(|o| !o.tabs.is_empty());
    match id {
        PRESENTATION => present::can_start(app),
        STAMP_TOOL | RULER_GRID => drawing,
        CENTER_DRAWING => drawing && page_has_shapes(app),
        _ => true,
    }
}

/// once a pass: dialogs, overlays
pub(crate) fn frame(app: &mut Diagrammer, ui: &mut Ui) {
    rulers::frame(app, ui);
    mini::frame(app, ui);
    // the stamp tool without a drawing; another tool (Zeigertool ...) ended it: the tile it dropped
    // goes unarmed, so the next click does not drop one more
    if app.tool == STAMP_TOOL && app.opened.is_none() {
        app.tool = POINTER;
    }
    let stamp = app.tool == STAMP_TOOL;
    if app.more.view.stamp_was && !stamp {
        app.stencils.armed = None;
        ui.repass();
    }
    app.more.view.stamp_was = stamp;
}

/// the flyout of ribbon menu `pid`, when this module draws it -> drawn
pub(crate) fn flyout(_app: &mut Diagrammer, _ui: &mut Ui, _pid: u32) -> bool {
    false
}

// ------------------------------------------------------------------ the stamp tool (ZF-19)

/// (stencils_drop::clicked) the stamp tool keeps the tile armed after a drop
pub(crate) fn stamping(app: &Diagrammer) -> bool {
    app.tool == STAMP_TOOL
}

/// (stencils_drop::drop_target, before the tile's own Esc) Esc ends the stamp tool: the pointer
/// again, the tile no longer armed
pub(crate) fn stamp_keys(app: &mut Diagrammer, ui: &mut Ui) {
    if app.tool == STAMP_TOOL && ui.key(VK_ESCAPE) {
        app.tool = POINTER;
        app.stencils.armed = None;
        ui.repass();
    }
}

// ------------------------------------------------------------------ Zeichnung zentrieren (ZF-20)

// the page shown has shapes besides guides
fn page_has_shapes(app: &Diagrammer) -> bool {
    let Some(o) = app.opened.as_ref() else { return false };
    let Some(tab) = o.tabs.get(app.page_index()) else { return false };
    diagram_core::pagesetup::content(&o.doc, tab.page).is_some()
}

// the drawing's box into the middle of the page, one undo step
fn center_drawing(app: &mut Diagrammer, ui: &mut Ui) {
    crate::edit_text::finish(app, ui);
    let k = app.page_index();
    let Some(o) = app.opened.as_mut() else { return };
    let Some(page) = o.tabs.get(k).map(|t| t.page) else { return };
    let r = crate::edit_doc::edit(o, t("Zeichnung zentrieren"), true, |tx, eng| diagram_core::pagesetup::center_drawing(tx, eng, page));
    if let Err(e) = r {
        app.error = Some((String::from(t("Die Zeichnung lässt sich nicht zentrieren.")), alloc::format!("{e:?}")));
    }
    ui.repass();
}

// ------------------------------------------------------------------ text zoom (ZF-16)

/// (edit_text::frame) the text being edited: its size in the editor (tenths of a point) and how
/// much the edit box grows -- the size the text shows at this zoom, or, when that is below the
/// option Text automatisch zoomen beim Bearbeiten unter (0: off), its size at 100 % (at least
/// the threshold)
pub(crate) fn text_zoom(app: &mut Diagrammer) -> (u16, f32) {
    // the shape being edited (its first character format)
    let shape = match (app.text.as_ref(), app.model.page) {
        (Some(te), Some(page)) => Some(crate::edit_canvas::shape_of(page, te.key)),
        _ => None,
    };
    let size = shape.and_then(|s| crate::format_cells::value(app, s, crate::format_cells::F::Char("Size")));
    let pt = match size {
        Some(diagram_core::formula::Val::Num(s)) => s * 72.0,
        _ => 12.0,
    };
    let pt = if pt.is_finite() && pt > 0.0 { pt } else { 12.0 };
    let zoom = (app.canvas.vp.zoom as f64).max(0.01);
    let shown = pt * zoom;
    let min = app.opts.get(&crate::options::TEXT_ZOOM) as f64;
    let size = if min > 0.0 && shown < min { pt.max(min) } else { shown };
    let tenths = (size * 10.0 + 0.5).clamp(10.0, 4000.0) as u16;
    let k = (size / shown.max(0.01)).clamp(1.0, 64.0) as f32;
    (tenths, k)
}

/// the selected shapes' keys (the mini toolbar's and the presentation's memory)
pub(crate) fn selection_keys(app: &Diagrammer) -> Vec<u64> {
    app.se.sel.iter().copied().collect()
}

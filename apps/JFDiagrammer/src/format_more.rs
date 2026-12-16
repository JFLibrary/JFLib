// format_more -- (JD22 format) shadows with their kind, size, angle and blur (FM-04); Format
// wiederholen, F4 (FM-09, KB-18); tab stops of a paragraph (SS-08) and the text ruler while text
// is edited (TX-10)
//
// Its commands are ids 0x2240 .. 0x227F in commands.rs; owned_cmds.rs asks this module for them;
// its widgets have the ids 0xC300 .. 0xC5FF.
//
//   REPEAT_FORMAT (F4)    the last format change (format_cells::set / restyle / inherit: Start,
//                         Shape formatieren, Schnellformatvorlagen, the dialog Text ...) once more
//                         on the selection; when the last thing was a copy (Duplizieren, Ctrl +
//                         Shift + drag, F4 itself) the selection is copied again at the distance
//                         of the last copy from its original, measured now (Visio's: Duplizieren,
//                         move the copy, F4 makes the next copy as far on).  One undo step each.
//   SHAPE_EFFECTS         Start › Formenarten › Effekte: the shadow presets and Schattenoptionen
//                         (the pane's register Effekte), the 3D effects (P3) greyed
//   TEXT_RULER            Textwerkzeuge › Absatz › Textlineal: the ruler over a text being edited
//                         (off at first, as in Visio; it stays on for the session, not saved)
//   TAB_STOPS             the dialog Text on its register Tabstopps
//
//   note_format(app, act) / note_copy(app, from, to)   what F4 repeats (format_cells.rs,
//                         edit_cmds.rs, edit_canvas.rs tell it)
//   shadow::pane(app, ui) the register Effekte › Schatten of Shape formatieren (format_pane.rs)
//   shadow::page_*        Seite einrichten › Schatten: the page's default shadow (print_ui.rs)
//   tabs::*               the ruler (frame) and the dialog's register Tabstopps (dlg_text.rs)
//
// Visio's cells and the formulas written: shadow.rs and tabs.rs.

mod shadow;
mod tabs;

use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::{ops, CellAddr, Owner, ShapeRef, SheetRef};
use ui::i18n::t;
use ui::*;

use crate::commands::{REPEAT_FORMAT, SHAPE_EFFECTS, TAB_STOPS, TEXT_RULER};
use crate::format_cells::{self as fc, F};
use crate::{edit_canvas, edit_doc, Diagrammer};

pub(crate) use shadow::{page_commit as shadow_page_commit, page_load as shadow_page_load, page_tab as shadow_page_tab, pane as shadow_pane};
pub(crate) use tabs::{dialog_apply as tabs_apply, dialog_load as tabs_load, dialog_page as tabs_page};

/// a format change F4 repeats: what format_cells wrote
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum FormatAct {
    /// format_cells::set_on
    Set { label: String, changes: Vec<(F, String)> },
    /// format_cells::restyle
    Restyle { label: String, clear: Vec<F>, changes: Vec<(F, String)> },
    /// format_cells::inherit
    Inherit { label: String, cells: Vec<F> },
}

/// what F4 repeats
#[derive(Clone, Debug, Default, PartialEq)]
enum Last {
    #[default]
    None,
    Format(FormatAct),
    /// copies `to` of the shapes `from`, whose first was at `from_pin` then
    Copy { to: Vec<ShapeRef>, from_pin: [f64; 2] },
}

/// the module's state (Diagrammer::more)
#[derive(Default)]
pub(crate) struct State {
    last: Last,
    /// F4 is running: what it writes is no new "last"
    replaying: bool,
    shadow: shadow::State,
    tabs: tabs::State,
}

/// the command is this module's and works
pub(crate) fn owns(id: u32) -> bool {
    matches!(id, REPEAT_FORMAT | SHAPE_EFFECTS | TEXT_RULER | TAB_STOPS)
}

/// run one of this module's commands -> handled
pub(crate) fn run(app: &mut Diagrammer, ui: &mut Ui, id: u32) -> bool {
    match id {
        REPEAT_FORMAT => repeat(app, ui),
        TEXT_RULER => app.more.fmt.tabs.ruler_on = !app.more.fmt.tabs.ruler_on,
        TAB_STOPS => {
            crate::dlg_text::open(app, ui);
            app.txt.text.tab = tabs::REGISTER;
        }
        // a menu button: the ribbon opens its flyout
        SHAPE_EFFECTS => {}
        _ => return false,
    }
    ui.repass();
    true
}

/// the toggle is on
pub(crate) fn checked(app: &Diagrammer, id: u32) -> bool {
    id == TEXT_RULER && app.more.fmt.tabs.ruler_on
}

/// the command can run now (true for any other command)
pub(crate) fn available(app: &Diagrammer, id: u32) -> bool {
    match id {
        REPEAT_FORMAT => app.more.fmt.last != Last::None && !fc::selection(app).is_empty(),
        SHAPE_EFFECTS | TAB_STOPS => !fc::selection(app).is_empty(),
        _ => true,
    }
}

/// once a pass: the text ruler over a text being edited
pub(crate) fn frame(app: &mut Diagrammer, ui: &mut Ui) {
    tabs::ruler(app, ui);
}

/// the flyout of ribbon menu `pid`, when this module draws it -> drawn
pub(crate) fn flyout(app: &mut Diagrammer, ui: &mut Ui, pid: u32) -> bool {
    if pid != SHAPE_EFFECTS {
        return false;
    }
    shadow::effects_flyout(app, ui, pid);
    true
}

// ---------------------------------------------------------------- F4

/// a format change was written (format_cells): F4 repeats it
pub(crate) fn note_format(app: &mut Diagrammer, act: FormatAct) {
    if !app.more.fmt.replaying {
        app.more.fmt.last = Last::Format(act);
    }
}

/// shapes were copied (Duplizieren, Ctrl + Shift + drag): F4 copies the copies as far on
pub(crate) fn note_copy(app: &mut Diagrammer, from: &[ShapeRef], to: &[ShapeRef]) {
    let Some(from_pin) = from.first().and_then(|&s| pin(app, s)) else { return };
    if to.is_empty() {
        return;
    }
    app.more.fmt.last = Last::Copy { to: to.to_vec(), from_pin };
}

// a shape's pin (PinX, PinY: its parent's coordinates, the page's for top-level shapes)
fn pin(app: &Diagrammer, s: ShapeRef) -> Option<[f64; 2]> {
    let doc = &app.opened.as_ref()?.doc;
    let n = |c: &str| doc.sym(c).and_then(|c| doc.resolve(SheetRef::Shape(s), &CellAddr::single(c)).num()).filter(|v| v.is_finite());
    Some([n("PinX")?, n("PinY")?])
}

/// Format wiederholen (F4): the last format change on the selection, or the next copy
fn repeat(app: &mut Diagrammer, ui: &mut Ui) {
    let sel = fc::selection(app);
    if sel.is_empty() {
        return;
    }
    app.more.fmt.replaying = true;
    match app.more.fmt.last.clone() {
        Last::Format(FormatAct::Set { label, changes }) => {
            fc::set(app, ui, &label, &changes);
        }
        Last::Format(FormatAct::Restyle { label, clear, changes }) => {
            fc::restyle(app, ui, &label, &clear, &changes);
        }
        Last::Format(FormatAct::Inherit { label, cells }) => {
            fc::inherit(app, ui, &label, &cells);
        }
        Last::Copy { to, from_pin } => {
            // the distance of the last copy from its original, as the copy lies now
            let off = to.first().and_then(|&s| pin(app, s)).map_or([0.0, 0.0], |p| [p[0] - from_pin[0], p[1] - from_pin[1]]);
            copy_by(app, ui, &sel, off);
        }
        Last::None => {}
    }
    app.more.fmt.replaying = false;
}

// the shapes copied `off` (page units) on, one undo step; the copies selected and noted
fn copy_by(app: &mut Diagrammer, ui: &mut Ui, shapes: &[ShapeRef], off: [f64; 2]) {
    let Some(page) = app.model.page else { return };
    let owner = Owner::Page(page);
    let Some(o) = app.opened.as_mut() else { return };
    let r = edit_doc::edit(o, t("Duplizieren"), true, |tx, eng| {
        let clip = ops::copy(tx.doc(), &crate::structures::carried(tx.doc(), shapes));
        let new = ops::paste(tx, eng, owner, &clip, off)?;
        crate::structures::pasted(tx, eng, owner, &new)?;
        Ok(new)
    });
    if let Ok(new) = r {
        let keys: Vec<u64> = new.iter().map(|&s| edit_canvas::key_of(s)).collect();
        app.se.select(&keys);
        app.more.fmt.last = Last::Copy { to: new.clone(), from_pin: shapes.first().and_then(|&s| pin(app, s)).unwrap_or([0.0, 0.0]) };
        crate::data_ask::after_drop(app, ui, &new);
    }
    ui.repass();
}

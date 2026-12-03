// dlg_screen_tip -- (JD20, HL-03, RE-11) QuickInfo am Shape: the dialog Shape-QuickInfo
// (Einfügen › Text › QuickInfo, Textwerkzeuge › Einfügen) and the QuickInfo over a shape
//
//   TipDialog                    open, the shapes, the text being typed
//   open(app, ui)                SCREEN_TIP: the selected shapes, the first one's QuickInfo
//   dialog(app, ui)              every pass; OK writes the text into every selected shape's
//                                Comment cell (diagram_core::a11y::set_comment) in one undo step;
//                                an empty text takes the shapes' own QuickInfo away
//   hover_tip(app, s) -> Option<(text, link)>   what the pointer resting on top-level shape `s`
//                                shows: its QuickInfo, then its link's (dlg_link::tip); `link`
//                                says that a Ctrl+click follows a link (the link pointer)
//
// Visio keeps a shape's QuickInfo in the Comment cell (Miscellaneous); masters bring theirs
// (Visio's stencils name the shape there), so an instance shows its master's text until it has
// one of its own.  A shape with QuickInfo and a link shows both, the QuickInfo first (Annahme:
// not compared with Visio).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::{a11y, ShapeRef};
use ui::i18n::t;
use ui::*;

use crate::{edit_canvas, edit_doc, Diagrammer};

const ID: u32 = 0xA540;

/// the dialog's state
pub(crate) struct TipDialog {
    pub open: Shared<i32>,
    shapes: Vec<ShapeRef>,
    text: String,
    was: String,
    focus: u8,
}

impl Default for TipDialog {
    fn default() -> TipDialog {
        TipDialog { open: Shared::new(0), shapes: Vec::new(), text: String::new(), was: String::new(), focus: 0 }
    }
}

/// QuickInfo: the dialog for the selected shapes
pub(crate) fn open(app: &mut Diagrammer, ui: &mut Ui) {
    if app.text.is_some() {
        crate::edit_text::finish(app, ui);
    }
    let shapes = edit_canvas::selected(app);
    let Some(&first) = shapes.first() else { return };
    let Some(o) = app.opened.as_ref() else { return };
    let now = a11y::comment(&o.doc, first);
    let d = &mut app.a11y.tip;
    d.shapes = shapes;
    d.text = now.clone();
    d.was = now;
    d.focus = 2;
    d.open.set(1);
    ui.repass();
}

/// the dialog (every pass)
pub(crate) fn dialog(app: &mut Diagrammer, ui: &mut Ui) {
    let open = app.a11y.tip.open.clone();
    if !ui.dialog_begin(ID, t("Shape-QuickInfo"), &open) {
        return;
    }
    let d = &mut app.a11y.tip;
    ui.next_size(380, 0);
    ui.text(TS_BODY | TX_WRAP | TX_SECONDARY, t("Der Text erscheint, wenn der Mauszeiger auf dem Shape ruht."));
    ui.next_size(380, 0);
    ui.text(TS_BODY, t("QuickInfo-Text"));
    ui.next_size(380, 110);
    ui.textbox(ID + 1, None, &mut d.text, 4096 | TB_MULTI | TB_WRAP);
    if d.focus == 2 {
        ui.focus(ID + 1);
        d.focus = 0;
    }
    let r = ui.dialog_buttons(Some(t("OK")), None, Some(t("Abbrechen")));
    ui.dialog_end();
    if r == DLG_PRIMARY {
        apply(app);
    }
    if r != DLG_NONE {
        app.a11y.tip.open.set(0);
        ui.repass();
    }
}

// the text into every shape of the dialog (one undo step)
fn apply(app: &mut Diagrammer) {
    let d = &app.a11y.tip;
    let text = String::from(d.text.trim_end());
    let shapes = d.shapes.clone();
    let single_unchanged = shapes.len() == 1 && text == d.was;
    let Some(o) = app.opened.as_mut() else { return };
    if single_unchanged {
        return;
    }
    let _ = edit_doc::edit(o, t("QuickInfo"), true, |tx, _| {
        for &s in &shapes {
            if tx.doc().shape(s).is_some() {
                a11y::set_comment(tx, s, &text)?;
            }
        }
        Ok(())
    });
}

/// the QuickInfo over top-level shape `s`: its own text, then its link's; true when a link
/// follows a Ctrl+click
pub(crate) fn hover_tip(app: &Diagrammer, s: ShapeRef) -> Option<(String, bool)> {
    let o = app.opened.as_ref()?;
    let own = a11y::comment(&o.doc, s);
    let own = own.trim();
    let link = crate::dlg_link::tip(app, s);
    match (own.is_empty(), link) {
        (true, None) => None,
        (false, None) => Some((String::from(own), false)),
        (true, Some(l)) => Some((l, true)),
        (false, Some(l)) => Some((format!("{own}\n{l}"), true)),
    }
}

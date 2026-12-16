// dlg_alt_text -- (JD20, RU-03, ZF-18) the dialog Alternativtext: a shape's title and description
// for screen readers (User.visAltText, User.visAltDescription; diagram_core::a11y)
//
//   AltDialog                    open, the shape, the two texts being typed
//   open(app, ui)                ALT_TEXT (the shape's menu: Alternativtext bearbeiten...): the
//                                single selected shape
//   open_for(app, ui, s)         the same for a shape the pane Barrierefreiheit names
//   dialog(app, ui)              every pass; OK writes both rows in one undo step
//
// The texts show what the shape has, also what it inherits from its master; a text left as it
// was changes nothing.  The canvas names a shape by its title for screen readers and scripts
// (edit_canvas::shape_label), the description is the record's description.
// Visio 16 (Microsoft 365) reaches the same rows through the shape's context menu "Alternativtext
// bearbeiten..." (a pane there); older builds through Shape formatieren -- which of the two a
// given Visio 16 shows is not checked here.

use alloc::string::String;

use diagram_core::{a11y, ShapeRef, SheetRef};
use ui::i18n::t;
use ui::*;

use crate::{edit_canvas, edit_doc, Diagrammer};

const ID: u32 = 0xA500;

/// the dialog's state
pub(crate) struct AltDialog {
    pub open: Shared<i32>,
    shape: Option<ShapeRef>,
    title: String,
    desc: String,
    was: a11y::AltText,
    /// 2: the title box takes the keyboard next pass
    focus: u8,
}

impl Default for AltDialog {
    fn default() -> AltDialog {
        AltDialog { open: Shared::new(0), shape: None, title: String::new(), desc: String::new(), was: a11y::AltText::default(), focus: 0 }
    }
}

/// Alternativtext bearbeiten: the dialog for the selected shape
pub(crate) fn open(app: &mut Diagrammer, ui: &mut Ui) {
    if let Some(&s) = edit_canvas::selected(app).first() {
        open_for(app, ui, s);
    }
}

/// the dialog for shape `s`
pub(crate) fn open_for(app: &mut Diagrammer, ui: &mut Ui, s: ShapeRef) {
    let Some(o) = app.opened.as_ref() else { return };
    if o.doc.shape(s).is_none() {
        return;
    }
    let a = a11y::alt_text(&o.doc, SheetRef::Shape(s));
    let d = &mut app.a11y.alt;
    d.shape = Some(s);
    d.title = a.title.clone();
    d.desc = a.description.clone();
    d.was = a;
    d.focus = 2;
    d.open.set(1);
    ui.repass();
}

/// the dialog (every pass)
pub(crate) fn dialog(app: &mut Diagrammer, ui: &mut Ui) {
    let open = app.a11y.alt.open.clone();
    if !ui.dialog_begin(ID, t("Alternativtext"), &open) {
        return;
    }
    let d = &mut app.a11y.alt;
    ui.next_size(380, 0);
    ui.text(TS_BODY | TX_WRAP | TX_SECONDARY, t("Bildschirmleser lesen den Titel und die Beschreibung vor, wenn sie das Shape erreichen."));
    ui.next_size(380, 0);
    ui.text(TS_BODY, t("Titel"));
    ui.next_size(380, 0);
    ui.textbox(ID + 1, None, &mut d.title, 1024);
    if d.focus == 2 {
        ui.focus(ID + 1);
        d.focus = 0;
    }
    ui.next_size(380, 0);
    ui.text(TS_BODY, t("Beschreibung"));
    ui.next_size(380, 110);
    ui.textbox(ID + 2, None, &mut d.desc, 4096 | TB_MULTI | TB_WRAP);
    let r = ui.dialog_buttons(Some(t("OK")), None, Some(t("Abbrechen")));
    ui.dialog_end();
    if r == DLG_PRIMARY {
        apply(app);
    }
    if r != DLG_NONE {
        app.a11y.alt.open.set(0);
        ui.repass();
    }
}

// both texts into the shape (one undo step); unchanged texts change nothing
fn apply(app: &mut Diagrammer) {
    let d = &app.a11y.alt;
    let Some(s) = d.shape else { return };
    let (title, desc) = (String::from(d.title.trim()), String::from(d.desc.trim()));
    if title == d.was.title.trim() && desc == d.was.description.trim() {
        return;
    }
    let Some(o) = app.opened.as_mut() else { return };
    if o.doc.shape(s).is_none() {
        return;
    }
    let _ = edit_doc::edit(o, t("Alternativtext"), true, |tx, _| a11y::set_alt_text(tx, SheetRef::Shape(s), &title, &desc));
}

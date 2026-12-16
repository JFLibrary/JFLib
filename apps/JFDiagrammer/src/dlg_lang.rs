// dlg_lang -- (JD20) the language of text (RU-04, SB-03): Überprüfen › Sprache › Sprache für die
// Korrekturhilfen festlegen, the language in the status bar
//
//   LangDlg                     the dialog's state: what it sets, the list, the choice
//   open(app, ui)               PROOF_LANG, a click on the status bar's language: the text being
//                               edited (its selection, else all of it; the editing ends, as for
//                               Feld), else the selected shapes (all of their text), else the
//                               editing language of the options
//   dialog(app, ui)             every pass: "Markierten Text markieren als:" with the languages
//                               (spell_setup::langs; whether there is a checker for the one
//                               chosen), "Rechtschreibung nicht prüfen" (the shapes' NoProofing);
//                               OK sets LangID (lang::set_lang): on the editor's selection (its
//                               characters get a Character row of their own), on shapes in every
//                               Character row -- one undo step
//   current(app) -> tag         the language at the caret, of the first selected shape's first
//                               run, else the editing language
//   status(app, ui)             the status bar: the language (Visio's place: after the measures);
//                               a click opens the dialog; with --spell-dir (test aid) the words
//                               the editor marks
//
// "Rechtschreibung nicht prüfen" is Visio's NoProofing cell (Miscellaneous section; that Visio's
// dialog writes it is an assumption, see the hand checks of jd20-spell.md).

use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::{lang, ShapeRef};
use ui::i18n::{t, tf};
use ui::*;

use crate::spell_setup::{self, lang_name};
use crate::Diagrammer;

const ID: u32 = 0xA200;
const ID_STATUS: u32 = 0xA2F0;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Target {
    #[default]
    Default,
    Shapes,
}

/// the dialog's state
pub(crate) struct LangDlg {
    pub open: Shared<i32>,
    target: Target,
    shapes: Vec<ShapeRef>,
    /// the shown characters of the editor's selection (None: all of the text)
    range: Option<(usize, usize)>,
    list: Vec<String>,
    sel: i32,
    no_proof: i32,
}

impl Default for LangDlg {
    fn default() -> LangDlg {
        LangDlg { open: Shared::new(0), target: Target::Default, shapes: Vec::new(), range: None, list: Vec::new(), sel: 0, no_proof: 0 }
    }
}

// the shape being edited
fn edited(app: &Diagrammer) -> Option<ShapeRef> {
    Some(crate::edit_canvas::shape_of(app.model.page?, app.text.as_ref()?.key))
}

/// the language at the caret, of the first selected shape, else the editing language
pub(crate) fn current(app: &Diagrammer) -> String {
    if let Some(te) = app.text.as_ref() {
        let l = te.doc.current_fmt().lang;
        if !l.is_empty() {
            return l;
        }
    } else if let (Some(o), Some(&s)) = (app.opened.as_ref(), crate::edit_canvas::selected(app).first()) {
        if let Some(l) = lang::runs(&o.doc, s).into_iter().next().and_then(|r| r.lang) {
            return l;
        }
    }
    spell_setup::editing_lang(app)
}

/// PROOF_LANG (see the module header)
pub(crate) fn open(app: &mut Diagrammer, ui: &mut Ui) {
    let cur = current(app);
    // the editor: its selection as shown characters; the text goes into the shape first
    let mut range = None;
    let shapes: Vec<ShapeRef> = match app.text.as_ref() {
        Some(te) => {
            let sel = te.doc.selection();
            if !sel.is_empty() {
                let t = te.doc.text();
                let (a, b) = (te.doc.flat(sel.start()), te.doc.flat(sel.end()));
                let n = |x: usize| t.get(..x).map_or(0, |p| p.chars().count());
                range = Some((n(a), n(b)));
            }
            let s: Vec<ShapeRef> = edited(app).into_iter().collect();
            crate::edit_text::finish(app, ui);
            s
        }
        None => crate::edit_canvas::selected(app),
    };
    let target = if shapes.is_empty() { Target::Default } else { Target::Shapes };
    let mut list: Vec<String> = if target == Target::Default {
        crate::options::EDIT_LANGS.iter().filter(|t| !t.is_empty()).map(|t| String::from(*t)).collect()
    } else {
        spell_setup::langs(ui)
    };
    if !list.iter().any(|l| l.eq_ignore_ascii_case(&cur)) && target != Target::Default {
        list.push(cur.clone());
    }
    let sel = list.iter().position(|l| l.eq_ignore_ascii_case(&cur)).unwrap_or(0) as i32;
    let no_proof = app.opened.as_ref().zip(shapes.first()).is_some_and(|(o, &s)| lang::no_proofing(&o.doc, s)) as i32;
    let d = &mut app.spell.lang_dlg;
    d.target = target;
    d.shapes = shapes;
    d.range = range;
    d.list = list;
    d.sel = sel;
    d.no_proof = no_proof;
    d.open.set(1);
    ui.repass();
}

/// the dialog (every pass)
pub(crate) fn dialog(app: &mut Diagrammer, ui: &mut Ui) {
    let open = app.spell.lang_dlg.open.clone();
    if !ui.dialog_begin(ID, t("Sprache"), &open) {
        return;
    }
    let names: Vec<String> = app.spell.lang_dlg.list.iter().map(|l| lang_name(l)).collect();
    let d = &mut app.spell.lang_dlg;
    ui.text(TS_BODY, if d.target == Target::Default { t("Bearbeitungssprache:") } else { t("Markierten Text markieren als:") });
    let mut k = d.sel;
    ui.next_size(340, 220);
    let (a, b) = ui.list_begin(ID + 1, &mut k, names.len() as i32, 26);
    for i in a..b {
        ui.list_item(i, &names[i as usize]);
    }
    ui.list_end(&mut k);
    d.sel = k.clamp(0, (names.len() as i32 - 1).max(0));
    let tag = d.list.get(d.sel as usize).cloned().unwrap_or_default();
    let target = d.target;
    let none = !spell_setup::has_checker(app, ui, &tag);
    ui.next_size(340, 0);
    ui.text(TS_CAPTION | TX_WRAP, if none { t("Für diese Sprache ist keine Rechtschreibprüfung vorhanden.") } else { t("Die Rechtschreibung wird mit dem Wörterbuch dieser Sprache geprüft.") });
    let d = &mut app.spell.lang_dlg;
    if target != Target::Default {
        ui.checkbox(ID + 0x10, t("Rechtschreibung nicht prüfen"), &mut d.no_proof);
    }
    let r = ui.dialog_buttons(Some(t("OK")), None, Some(t("Abbrechen")));
    ui.dialog_end();
    if r == DLG_PRIMARY && !tag.is_empty() {
        apply(app, ui, &tag);
    }
    if r != DLG_NONE {
        app.spell.lang_dlg.open.set(0);
    }
}

// OK: the language (and NoProofing) set
fn apply(app: &mut Diagrammer, ui: &mut Ui, tag: &str) {
    let d = &app.spell.lang_dlg;
    let (target, shapes, range, np) = (d.target, d.shapes.clone(), d.range, d.no_proof != 0);
    match target {
        Target::Default => {
            if let Some(i) = crate::options::EDIT_LANGS.iter().position(|l| l.eq_ignore_ascii_case(tag)) {
                app.opts.set(&crate::options::EDIT_LANG, i);
                app.opts.save();
                spell_setup::init(app, ui);
            }
        }
        Target::Shapes => set_cells(app, ui, &shapes, tag, range, np),
    }
    ui.repass();
}

// LangID of the shapes' texts (or of the characters `range`), NoProofing: one undo step
fn set_cells(app: &mut Diagrammer, ui: &mut Ui, shapes: &[ShapeRef], tag: &str, range: Option<(usize, usize)>, np: bool) {
    let Some(o) = app.opened.as_mut() else { return };
    let need = range.is_some()
        || shapes.iter().any(|&s| {
            let runs = lang::runs(&o.doc, s);
            runs.is_empty() || runs.iter().any(|r| r.lang.as_deref() != Some(tag)) || np != lang::no_proofing(&o.doc, s)
        });
    if !need {
        return;
    }
    let _ = crate::edit_doc::edit(o, t("Sprache"), true, |tx, _eng| {
        for &s in shapes {
            lang::set_lang(tx, s, range, tag)?;
            lang::set_no_proofing(tx, s, np)?;
        }
        Ok(())
    });
    ui.repass();
}

/// the status bar's language (SB-03; see the module header)
pub(crate) fn status(app: &mut Diagrammer, ui: &mut Ui) {
    let name = lang_name(&current(app));
    ui.next_flags(ST_SUBTLE);
    if ui.label_button(ID_STATUS, &name, TS_CAPTION, 0) & EV_ACT != 0 {
        open(app, ui);
    }
    ui.tooltip(&tf("Sprache: {}", &[&name]));
    // (test aid) the words the editor marks
    if !app.spell.test_langs.is_empty() && app.text.is_some() {
        let m = crate::spell_text::marks_text(app, ui);
        ui.text(TS_CAPTION, &alloc::format!("Markiert: {m}"));
    }
}

// dlg_spell -- (JD20) the dialog Rechtschreibung (RU-01, F7): every shape's text checked in the
// language of each of its runs (LangID; without one the editing language), the selection first,
// then the page shown, then the other pages, as Visio goes
//
//   SpellDlg                    the dialog's state: the shapes in order, where it is, the word
//                               found, its suggestions, Alle ändern's words, the languages
//                               without a checker
//   open(app, ui)               SPELLING (F7): a text being edited is finished first
//   dialog(app, ui)             every pass: "Nicht im Wörterbuch" (or "Wiederholtes Wort") with
//                               the line it stands in, Ändern in, Vorschläge; Einmal ignorieren,
//                               Alle ignorieren (the session), Zum Wörterbuch hinzufügen (the
//                               language's personal list), Ändern / Löschen (a repeated word),
//                               Alle ändern (this and every later one), AutoKorrektur (the pair
//                               into the language's list, then Ändern), Optionen… (Datei ›
//                               Optionen › Dokumentprüfung); at the end "Die Rechtschreibprüfung
//                               ist abgeschlossen."
//   available(app, id)          SPELLING needs a drawing
//
// The shape being checked is selected and shown (another page too).  A change is one undo step;
// it replaces characters inside one run, fields stay fields (their text is not checked) and a
// word across a format mark is found but not changed.  Shapes with NoProofing are skipped
// (lang.rs).  A language without a checker is named once at the end.  The exceptions of the
// options (spell::Opts) hold here as in the editor.

use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::{field, lang, ShapeRef, SheetRef, Text, TextItem};
use ui::i18n::{t, tf};
use ui::*;

use crate::spell_setup::{self, lang_name};
use crate::Diagrammer;

const ID: u32 = 0xA100;

/// a word found: the page tab, the shape, shown characters start..end, its language
#[derive(Clone, Debug)]
struct Found {
    tab: usize,
    shape: ShapeRef,
    start: usize,
    end: usize,
    word: String,
    lang: String,
    repeated: bool,
    context: String,
}

/// the dialog's state
pub(crate) struct SpellDlg {
    pub open: Shared<i32>,
    order: Vec<(usize, ShapeRef)>,
    at: usize,
    pos: usize,
    found: Option<Found>,
    change: String,
    sug: i32,
    sugs: Vec<String>,
    missing: Vec<String>,
    change_all: Vec<(String, String, String)>,
    done: bool,
    waiting: bool,
    note: String,
}

impl Default for SpellDlg {
    fn default() -> SpellDlg {
        SpellDlg {
            open: Shared::new(0),
            order: Vec::new(),
            at: 0,
            pos: 0,
            found: None,
            change: String::new(),
            sug: 0,
            sugs: Vec::new(),
            missing: Vec::new(),
            change_all: Vec::new(),
            done: false,
            waiting: false,
            note: String::new(),
        }
    }
}

/// SPELLING needs a drawing
pub(crate) fn available(app: &Diagrammer, id: u32) -> bool {
    id != crate::commands::SPELLING || app.opened.is_some()
}

// the shapes in checking order: the selection (with its subshapes), the page shown, the other
// pages from the next one on
fn order(app: &Diagrammer) -> Vec<(usize, ShapeRef)> {
    let Some(o) = app.opened.as_ref() else { return Vec::new() };
    let doc = &o.doc;
    let mut out: Vec<(usize, ShapeRef)> = Vec::new();
    let tree = |tab: usize, tops: Vec<ShapeRef>, out: &mut Vec<(usize, ShapeRef)>| {
        let mut stack: Vec<ShapeRef> = tops.into_iter().rev().collect();
        while let Some(s) = stack.pop() {
            let Some(sh) = doc.shape(s) else { continue };
            if sh.is_deleted() || sh.header().kind == diagram_core::ShapeKind::Guide {
                continue;
            }
            if !out.iter().any(|x| x.1 == s) {
                out.push((tab, s));
            }
            let kids: Vec<ShapeRef> = sh.children().collect();
            stack.extend(kids.into_iter().rev());
        }
    };
    let shown = app.page_index();
    tree(shown, crate::edit_canvas::selected(app), &mut out);
    let n = o.tabs.len();
    for k in 0..n {
        let tab = (shown + k) % n;
        tree(tab, doc.top_shapes(diagram_core::Owner::Page(o.tabs[tab].page)).collect(), &mut out);
    }
    out
}

/// SPELLING (F7)
pub(crate) fn open(app: &mut Diagrammer, ui: &mut Ui) {
    if app.text.is_some() {
        crate::edit_text::finish(app, ui);
    }
    let list = order(app);
    let d = &mut app.spell.dlg;
    *d = SpellDlg { open: d.open.clone(), order: list, ..SpellDlg::default() };
    d.open.set(1);
    step(app, ui);
    ui.repass();
}

// the runs of a shape grouped by language: (start, end, tag) of shown characters; fields left out
fn groups(app: &Diagrammer, s: ShapeRef) -> Vec<(usize, usize, String)> {
    let Some(o) = app.opened.as_ref() else { return Vec::new() };
    let edit = spell_setup::editing_lang(app);
    let mut v: Vec<(usize, usize, String)> = Vec::new();
    for r in lang::runs(&o.doc, s) {
        if r.field {
            continue;
        }
        let tag = r.lang.unwrap_or_else(|| edit.clone());
        match v.last_mut() {
            Some(g) if g.1 == r.start && g.2 == tag => g.1 = r.end,
            _ => v.push((r.start, r.end, tag)),
        }
    }
    v
}

// the line of the shown text around characters a..b, the word in quotes
fn context(text: &[char], a: usize, b: usize) -> String {
    let mut s = a;
    while s > 0 && text[s - 1] != '\n' && a - s < 60 {
        s -= 1;
    }
    let mut e = b;
    while e < text.len() && text[e] != '\n' && e - b < 60 {
        e += 1;
    }
    let mut out = String::new();
    out.extend(&text[s..a]);
    out.push('\u{00BB}');
    out.extend(&text[a..b]);
    out.push('\u{00AB}');
    out.extend(&text[b..e]);
    out
}

// look for the next word from the dialog's place on (Alle ändern's words are changed on the way)
fn step(app: &mut Diagrammer, ui: &mut Ui) {
    app.spell.dlg.found = None;
    app.spell.dlg.waiting = false;
    'shapes: while app.spell.dlg.at < app.spell.dlg.order.len() {
        let (tab, s) = app.spell.dlg.order[app.spell.dlg.at];
        let proofed = app.opened.as_ref().is_some_and(|o| o.doc.shape(s).is_some() && !lang::no_proofing(&o.doc, s));
        if proofed {
            let text: Vec<char> = app.opened.as_ref().map(|o| field::plain(&o.doc, s)).unwrap_or_default().chars().collect();
            for (a, b, tag) in groups(app, s) {
                let (a, b) = (a.min(text.len()), b.min(text.len()));
                if b <= app.spell.dlg.pos || a >= b {
                    continue;
                }
                let part: String = text[a..b].iter().collect();
                let marks = match ui.spell_for(&tag) {
                    Some(sp) => sp.errors(&part),
                    None => {
                        if ui.spell_state_for(&tag) == SPELL_LOADING {
                            app.spell.dlg.waiting = true;
                            return;
                        }
                        if !app.spell.dlg.missing.contains(&tag) {
                            app.spell.dlg.missing.push(tag.clone());
                        }
                        continue;
                    }
                };
                for m in marks {
                    let ca = a + part[..m.start].chars().count();
                    let cb = ca + part[m.start..m.end].chars().count();
                    if ca < app.spell.dlg.pos {
                        continue;
                    }
                    let word = String::from(&part[m.start..m.end]);
                    let auto = app.spell.dlg.change_all.iter().find(|c| c.0 == tag && c.1 == word).map(|c| c.2.clone());
                    if let Some(with) = auto.filter(|_| !m.repeated) {
                        if replace(app, ui, s, ca, cb, &with) {
                            app.spell.dlg.pos = ca + with.chars().count();
                            continue 'shapes;
                        }
                        continue;
                    }
                    let found = Found { tab, shape: s, start: ca, end: cb, word, lang: tag.clone(), repeated: m.repeated, context: context(&text, ca, cb) };
                    show(app, ui, found);
                    return;
                }
            }
        }
        app.spell.dlg.at += 1;
        app.spell.dlg.pos = 0;
    }
    app.spell.dlg.done = true;
    ui.repass();
}

// a word found: selected and shown, its suggestions
fn show(app: &mut Diagrammer, ui: &mut Ui, f: Found) {
    crate::cmds_text::show_shape(app, ui, f.tab, Some(f.shape));
    let sugs = if f.repeated { Vec::new() } else { ui.spell_for(&f.lang).map(|sp| sp.suggest(&f.word, 8)).unwrap_or_default() };
    let d = &mut app.spell.dlg;
    d.change = if f.repeated { String::new() } else { sugs.first().cloned().unwrap_or_else(|| f.word.clone()) };
    d.sugs = sugs;
    d.sug = 0;
    d.note.clear();
    d.found = Some(f);
    ui.repass();
}

// replace shown characters a..b of a shape's text by `with` inside one run (one undo step)
fn replace(app: &mut Diagrammer, ui: &mut Ui, s: ShapeRef, a: usize, b: usize, with: &str) -> bool {
    let Some(o) = app.opened.as_mut() else { return false };
    let Some(text) = o.doc.shape(s).and_then(|x| x.text()).cloned() else { return false };
    let sheet = SheetRef::Shape(s);
    let mut out = text.clone();
    let mut pos = 0usize;
    let mut done = false;
    for it in out.items.iter_mut() {
        let n = lang::item_len(&o.doc, sheet, it);
        if let TextItem::Chars(c) = it {
            if !done && a >= pos && b <= pos + n {
                let cs: Vec<char> = c.chars().collect();
                let mut r: String = cs[..a - pos].iter().collect();
                r.push_str(with);
                r.extend(&cs[b - pos..]);
                *c = r.into_boxed_str();
                done = true;
            }
        }
        pos += n;
    }
    if !done {
        return false;
    }
    let new = Text { items: out.items, extras: text.extras.clone() };
    let r = crate::edit_doc::edit(o, t("Rechtschreibung"), true, |tx, eng| {
        diagram_core::ops::set_text(tx, eng, s, new.clone())?;
        crate::edit_canvas::follow(tx, eng, s.owner, &[s])
    });
    ui.repass();
    r.is_ok()
}

// Ändern: the word found by `with` (a repeated word: it and the blanks before it go)
fn change(app: &mut Diagrammer, ui: &mut Ui, with: &str) {
    let Some(f) = app.spell.dlg.found.clone() else { return };
    let (mut a, b) = (f.start, f.end);
    if f.repeated {
        let text: Vec<char> = app.opened.as_ref().map(|o| field::plain(&o.doc, f.shape)).unwrap_or_default().chars().collect();
        while a > 0 && matches!(text.get(a - 1), Some(' ' | '\t')) {
            a -= 1;
        }
    }
    let w = if f.repeated { "" } else { with };
    if replace(app, ui, f.shape, a, b, w) {
        app.spell.dlg.pos = a + w.chars().count();
        step(app, ui);
    } else {
        app.spell.dlg.note = String::from(t("Das Wort lässt sich hier nicht ändern."));
        app.spell.dlg.pos = b;
        ui.repass();
    }
}

/// the dialog (every pass)
pub(crate) fn dialog(app: &mut Diagrammer, ui: &mut Ui) {
    let open = app.spell.dlg.open.clone();
    if open.get() == 0 {
        return;
    }
    // a checker being loaded: the search goes on when it is there
    if app.spell.dlg.waiting {
        step(app, ui);
    }
    let title = match &app.spell.dlg.found {
        Some(f) => tf("Rechtschreibung: {}", &[&lang_name(&f.lang)]),
        None => String::from(t("Rechtschreibung")),
    };
    if !ui.dialog_begin(ID, &title, &open) {
        return;
    }
    let d = &mut app.spell.dlg;
    let mut act = 0u32;
    if d.done {
        ui.next_size(420, 0);
        ui.text(TS_BODY | TX_WRAP, t("Die Rechtschreibprüfung ist abgeschlossen."));
        if !d.missing.is_empty() {
            let names: Vec<String> = d.missing.iter().map(|l| lang_name(l)).collect();
            ui.next_size(420, 0);
            ui.text(TS_CAPTION | TX_WRAP, &tf("Für diese Sprachen ist keine Rechtschreibprüfung vorhanden: {}", &[&names.join(", ")]));
        }
        if ui.dialog_buttons(Some(t("OK")), None, None) != DLG_NONE {
            d.open.set(0);
        }
        ui.dialog_end();
        return;
    }
    if d.waiting || d.found.is_none() {
        ui.next_size(420, 0);
        ui.text(TS_BODY, t("Das Wörterbuch wird geladen …"));
        if ui.dialog_buttons(None, None, Some(t("Abbrechen"))) != DLG_NONE {
            d.open.set(0);
        }
        ui.dialog_end();
        return;
    }
    let Some(f) = d.found.clone() else {
        ui.dialog_end();
        return;
    };
    ui.box_begin(0, BOX_H, 16);
    ui.next_size(380, 0);
    ui.box_begin(0, BOX_V, 6);
    ui.text(TS_BODY_STRONG, if f.repeated { t("Wiederholtes Wort:") } else { t("Nicht im Wörterbuch:") });
    ui.next_size(380, 0);
    ui.text(TS_BODY | TX_WRAP, &f.context);
    if !f.repeated {
        ui.text(TS_BODY, t("Ändern in:"));
        ui.next_size(380, 0);
        ui.textbox(ID + 1, None, &mut d.change, 256);
        ui.text(TS_BODY, t("Vorschläge:"));
        if d.sugs.is_empty() {
            ui.text(TS_CAPTION, t("(Keine Vorschläge)"));
        } else {
            let mut k = d.sug;
            let old = k;
            ui.next_size(380, 150);
            let (a, b) = ui.list_begin(ID + 2, &mut k, d.sugs.len() as i32, 26);
            for i in a..b {
                ui.list_item(i, &d.sugs[i as usize]);
            }
            ui.list_end(&mut k);
            if k != old {
                if let Some(s) = d.sugs.get(k as usize) {
                    d.change = s.clone();
                }
            }
            d.sug = k;
        }
    }
    ui.text(TS_CAPTION, &tf("Wörterbuchsprache: {}", &[&lang_name(&f.lang)]));
    ui.box_end();
    ui.next_size(200, 0);
    ui.box_begin(0, BOX_V, 6);
    let btn = |ui: &mut Ui, id: u32, label: &str, on: bool| -> bool {
        ui.next_size(200, 0);
        ui.next_flags(if on { 0 } else { ST_DISABLED });
        ui.button(id, label) & EV_ACT != 0
    };
    let has = !d.change.trim().is_empty();
    if btn(ui, ID + 10, t("Einmal ignorieren"), true) {
        act = 10;
    }
    if btn(ui, ID + 11, t("Alle ignorieren"), true) {
        act = 11;
    }
    if btn(ui, ID + 12, t("Zum Wörterbuch hinzufügen"), !f.repeated) {
        act = 12;
    }
    ui.spacer(6);
    if f.repeated {
        if btn(ui, ID + 13, t("Löschen"), true) {
            act = 13;
        }
    } else {
        if btn(ui, ID + 13, crate::tc("Ändern|Rechtschreibung"), has) {
            act = 13;
        }
        if btn(ui, ID + 14, t("Alle ändern"), has) {
            act = 14;
        }
        if btn(ui, ID + 15, t("AutoKorrektur"), has) {
            act = 15;
        }
    }
    ui.spacer(6);
    if btn(ui, ID + 16, t("Optionen…"), true) {
        act = 16;
    }
    ui.box_end();
    ui.box_end();
    if !d.note.is_empty() {
        ui.next_size(600, 0);
        ui.text(TS_CAPTION | TX_WRAP, &d.note.clone());
    }
    if ui.dialog_buttons(None, None, Some(t("Schließen"))) != DLG_NONE {
        d.open.set(0);
    }
    ui.dialog_end();
    let with = String::from(d.change.trim());
    match act {
        10 => {
            app.spell.dlg.pos = f.end;
            step(app, ui);
        }
        11 | 12 => {
            if let Some(sp) = ui.spell_for(&f.lang) {
                if act == 11 {
                    sp.ignore(&f.word);
                } else if !sp.add(&f.word) {
                    app.spell.dlg.note = String::from(t("Das Benutzerwörterbuch ließ sich nicht schreiben."));
                }
            }
            app.spell.dlg.pos = f.end;
            step(app, ui);
        }
        13 => change(app, ui, &with),
        14 => {
            app.spell.dlg.change_all.push((f.lang.clone(), f.word.clone(), with.clone()));
            change(app, ui, &with);
        }
        15 => {
            spell_setup::autocorrect(app, &f.lang).add(&f.word, &with);
            spell_setup::save_autocorrect(app, &f.lang);
            change(app, ui, &with);
        }
        16 => {
            app.spell.dlg.open.set(0);
            app.opt_page = crate::options::PAGE_PROOFING;
            app.open_backstage(ui, crate::backstage::PAGE_OPTIONS);
        }
        _ => {}
    }
}

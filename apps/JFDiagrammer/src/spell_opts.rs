// spell_opts -- (JD20) Datei › Optionen › Dokumentprüfung (UI-14) and its dialogs
//
//   page(app, ui)               AutoKorrektur-Optionen…, the settings of the section proofing
//                               (Rechtschreibung während der Eingabe überprüfen, Wörter in
//                               GROSSBUCHSTABEN / mit Zahlen, Internet- und Dateiadressen
//                               ignorieren, Wiederholte Wörter kennzeichnen), Benutzerwörterbücher…,
//                               and for every language where its checker comes from (System,
//                               Benutzer, App, Testwörterbuch, keiner)
//   OptsDlg                     the dialogs' states
//   dialogs(app, ui)            every pass: AutoKorrektur (a language's list: Ersetzen / Durch,
//                               Hinzufügen, Löschen; the switches of the section autocorrect)
//                               and Benutzerwörterbücher (a language's personal list: the words,
//                               Hinzufügen, Löschen; spell::Speller::personal / add / remove)
//
// A change takes effect at once (spell_setup::init applies the options every pass); the
// AutoCorrect lists live in the settings ([autocorrect]), the personal lists where the library
// keeps them (config://spell, memory in headless runs).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use ui::i18n::{t, tf};
use ui::*;

use crate::spell_setup::{self, lang_name, FIVE};
use crate::Diagrammer;

const ID: u32 = 0xA000;
const ID_AC: u32 = 0xA300;
const ID_DIC: u32 = 0xA380;

/// the dialogs' states
pub(crate) struct OptsDlg {
    ac_open: Shared<i32>,
    ac_lang: i32,
    ac_from: String,
    ac_to: String,
    ac_sel: i32,
    dic_open: Shared<i32>,
    dic_lang: i32,
    dic_word: String,
    dic_sel: i32,
}

impl Default for OptsDlg {
    fn default() -> OptsDlg {
        OptsDlg {
            ac_open: Shared::new(0),
            ac_lang: 0,
            ac_from: String::new(),
            ac_to: String::new(),
            ac_sel: -1,
            dic_open: Shared::new(0),
            dic_lang: 0,
            dic_word: String::new(),
            dic_sel: -1,
        }
    }
}

// the five's index of the editing language (else German)
fn five_of(tag: &str) -> i32 {
    FIVE.iter().position(|l| l.eq_ignore_ascii_case(tag)).or_else(|| FIVE.iter().position(|l| spell_setup::primary(l) == spell_setup::primary(tag))).unwrap_or(0) as i32
}

/// the page Dokumentprüfung
pub(crate) fn page(app: &mut Diagrammer, ui: &mut Ui) {
    ui.next_size(560, 0);
    ui.box_begin(ID, BOX_V, 8);
    ui.text(TS_BODY_STRONG, t("AutoKorrektur-Optionen"));
    ui.next_size(560, 0);
    ui.text(TS_BODY | TX_WRAP | TX_SECONDARY, t("Ändern Sie, wie JFDiagrammer Text während der Eingabe korrigiert."));
    if ui.button(ID + 1, t("AutoKorrektur-Optionen…")) & EV_ACT != 0 {
        let l = five_of(&spell_setup::editing_lang(app));
        let d = &mut app.spell.opts_dlg;
        d.ac_lang = l;
        d.ac_sel = -1;
        d.ac_from.clear();
        d.ac_to.clear();
        d.ac_open.set(1);
        ui.repass();
    }
    ui.spacer(6);
    ui.next_size(560, 0);
    if ui.settings_section(0x7100, &mut app.opts, "proofing") {
        app.opts.save();
        spell_setup::init(app, ui);
    }
    ui.spacer(6);
    ui.text(TS_BODY_STRONG, t("Benutzerwörterbücher"));
    if ui.button(ID + 2, t("Benutzerwörterbücher…")) & EV_ACT != 0 {
        let l = spell_setup::editing_lang(app);
        let langs = spell_setup::langs(ui);
        let d = &mut app.spell.opts_dlg;
        d.dic_lang = langs.iter().position(|x| x.eq_ignore_ascii_case(&l)).unwrap_or(0) as i32;
        d.dic_sel = -1;
        d.dic_word.clear();
        d.dic_open.set(1);
        ui.repass();
    }
    ui.spacer(6);
    ui.text(TS_BODY_STRONG, t("Rechtschreibprüfung je Sprache"));
    ui.next_size(560, 0);
    ui.box_begin(ID + 3, BOX_V | BOX_CARD | pad(12), 2);
    for tag in spell_setup::langs(ui) {
        ui.box_begin(0, BOX_H, 12);
        ui.next_size(260, 0);
        ui.text(TS_BODY, &lang_name(&tag));
        ui.text(TS_BODY | TX_SECONDARY, spell_setup::origin(app, ui, &tag));
        ui.box_end();
    }
    ui.box_end();
    ui.box_end();
}

/// the dialogs (every pass)
pub(crate) fn dialogs(app: &mut Diagrammer, ui: &mut Ui) {
    autocorrect(app, ui);
    dictionaries(app, ui);
}

// AutoKorrektur: a language's list and the switches
fn autocorrect(app: &mut Diagrammer, ui: &mut Ui) {
    let open = app.spell.opts_dlg.ac_open.clone();
    let tag = FIVE[app.spell.opts_dlg.ac_lang.clamp(0, FIVE.len() as i32 - 1) as usize];
    if !ui.dialog_begin(ID_AC, &tf("AutoKorrektur: {}", &[&lang_name(tag)]), &open) {
        return;
    }
    let names: Vec<String> = FIVE.iter().map(|l| lang_name(l)).collect();
    let labels: Vec<&str> = names.iter().map(String::as_str).collect();
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    ui.text(TS_BODY, t("Sprache"));
    ui.next_size(240, 0);
    let mut l = app.spell.opts_dlg.ac_lang;
    if ui.combobox(ID_AC + 1, &mut l, &labels) & EV_ACT != 0 {
        app.spell.opts_dlg.ac_sel = -1;
    }
    app.spell.opts_dlg.ac_lang = l;
    ui.box_end();
    ui.next_size(460, 0);
    if ui.settings_section(ID_AC + 2, &mut app.opts, "autocorrect") {
        app.opts.save();
    }
    let entries: Vec<(String, String)> = spell_setup::autocorrect(app, tag).entries().to_vec();
    let d = &mut app.spell.opts_dlg;
    ui.box_begin(0, BOX_H, 8);
    ui.box_begin(0, BOX_V, 4);
    ui.text(TS_BODY, t("Ersetzen:"));
    ui.next_size(160, 0);
    ui.textbox(ID_AC + 3, None, &mut d.ac_from, 64);
    ui.box_end();
    ui.box_begin(0, BOX_V, 4);
    ui.text(TS_BODY, t("Durch:"));
    ui.next_size(290, 0);
    ui.textbox(ID_AC + 4, None, &mut d.ac_to, 256);
    ui.box_end();
    ui.box_end();
    let rows: Vec<String> = entries.iter().map(|(f, to)| format!("{f}  \u{2192}  {to}")).collect();
    let mut k = d.ac_sel;
    ui.next_size(460, 200);
    let (a, b) = ui.list_begin(ID_AC + 0x10, &mut k, rows.len() as i32, 26);
    for i in a..b {
        ui.list_item(i, &rows[i as usize]);
    }
    let (ev, _) = ui.list_end(&mut k);
    if ev & EV_ACT != 0 {
        if let Some((f, to)) = entries.get(k as usize) {
            d.ac_from = f.clone();
            d.ac_to = to.clone();
        }
    }
    d.ac_sel = k;
    let exists = entries.iter().any(|e| e.0 == d.ac_from.trim());
    ui.box_begin(0, BOX_H, 8);
    ui.next_flags(if d.ac_from.trim().is_empty() || d.ac_to.is_empty() { ST_DISABLED } else { 0 });
    let add = ui.button(ID_AC + 0x20, if exists { t("Ersetzen") } else { t("Hinzufügen") }) & EV_ACT != 0;
    ui.next_flags(if exists { 0 } else { ST_DISABLED });
    let del = ui.button(ID_AC + 0x21, t("Löschen")) & EV_ACT != 0;
    ui.box_end();
    if ui.dialog_buttons(None, None, Some(t("Schließen"))) != DLG_NONE {
        app.spell.opts_dlg.ac_open.set(0);
    }
    ui.dialog_end();
    let (from, to) = (String::from(app.spell.opts_dlg.ac_from.trim()), app.spell.opts_dlg.ac_to.clone());
    if add && spell_setup::autocorrect(app, tag).add(&from, &to) {
        spell_setup::save_autocorrect(app, tag);
        ui.repass();
    }
    if del && spell_setup::autocorrect(app, tag).remove(&from) {
        spell_setup::save_autocorrect(app, tag);
        let d = &mut app.spell.opts_dlg;
        d.ac_from.clear();
        d.ac_to.clear();
        d.ac_sel = -1;
        ui.repass();
    }
}

// Benutzerwörterbücher: a language's personal list
fn dictionaries(app: &mut Diagrammer, ui: &mut Ui) {
    let open = app.spell.opts_dlg.dic_open.clone();
    if !ui.dialog_begin(ID_DIC, t("Benutzerwörterbücher"), &open) {
        return;
    }
    let langs = spell_setup::langs(ui);
    let names: Vec<String> = langs.iter().map(|l| lang_name(l)).collect();
    let labels: Vec<&str> = names.iter().map(String::as_str).collect();
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    ui.text(TS_BODY, t("Sprache"));
    ui.next_size(260, 0);
    let mut l = app.spell.opts_dlg.dic_lang;
    if ui.combobox(ID_DIC + 1, &mut l, &labels) & EV_ACT != 0 {
        app.spell.opts_dlg.dic_sel = -1;
    }
    app.spell.opts_dlg.dic_lang = l.clamp(0, (langs.len() as i32 - 1).max(0));
    ui.box_end();
    let tag = langs.get(app.spell.opts_dlg.dic_lang as usize).cloned().unwrap_or_default();
    ui.text(TS_CAPTION, &tf("Rechtschreibprüfung: {}", &[spell_setup::origin(app, ui, &tag)]));
    let words: Option<Vec<String>> = ui.spell_for(&tag).map(|sp| sp.personal());
    let loading = words.is_none() && ui.spell_state_for(&tag) == SPELL_LOADING;
    let d = &mut app.spell.opts_dlg;
    let (mut add, mut del) = (false, false);
    match &words {
        None => {
            ui.next_size(380, 0);
            ui.text(TS_BODY | TX_WRAP, if loading { t("Das Wörterbuch wird geladen …") } else { t("Für diese Sprache ist keine Rechtschreibprüfung vorhanden.") });
        }
        Some(w) => {
            ui.text(TS_BODY, t("Wörter:"));
            let mut k = d.dic_sel;
            ui.next_size(380, 200);
            let (a, b) = ui.list_begin(ID_DIC + 0x10, &mut k, w.len() as i32, 26);
            for i in a..b {
                ui.list_item(i, &w[i as usize]);
            }
            let (ev, _) = ui.list_end(&mut k);
            if ev & EV_ACT != 0 {
                if let Some(x) = w.get(k as usize) {
                    d.dic_word = x.clone();
                }
            }
            d.dic_sel = k;
            ui.box_begin(0, BOX_H, 8);
            ui.next_size(220, 0);
            ui.textbox(ID_DIC + 0x20, None, &mut d.dic_word, 128);
            let has = !d.dic_word.trim().is_empty();
            let listed = w.iter().any(|x| x == d.dic_word.trim());
            ui.next_flags(if has && !listed { 0 } else { ST_DISABLED });
            add = ui.button(ID_DIC + 0x21, t("Hinzufügen")) & EV_ACT != 0;
            ui.next_flags(if listed { 0 } else { ST_DISABLED });
            del = ui.button(ID_DIC + 0x22, t("Löschen")) & EV_ACT != 0;
            ui.box_end();
        }
    }
    if ui.dialog_buttons(None, None, Some(t("Schließen"))) != DLG_NONE {
        app.spell.opts_dlg.dic_open.set(0);
    }
    ui.dialog_end();
    let word = String::from(app.spell.opts_dlg.dic_word.trim());
    if add || del {
        if let Some(sp) = ui.spell_for(&tag) {
            let ok = if add { sp.add(&word) } else { sp.remove(&word) };
            if !ok {
                ui.warn("spell: the personal word list could not be written");
            }
        }
        if del {
            app.spell.opts_dlg.dic_word.clear();
            app.spell.opts_dlg.dic_sel = -1;
        }
        ui.repass();
    }
}

// spell_setup -- (JD20) proofing in JFDiagrammer: the options applied to the library's checkers,
// the editing language, the languages and their names, where a language's checker comes from,
// the AutoCorrect lists, the test dictionaries
//
//   SpellState                 app.spell: AutoCorrect per language, the dialogs' states, the
//                              editor's word being typed, the --spell-dir test dictionaries
//   init(app, ui)              at start and after a change of the options: spell_enable,
//                              spell_language (the editing language), spell_options (the
//                              exceptions); --spell-dir DIR loads the test dictionaries
//   editing_lang(app) -> tag   Optionen › Sprache › Bearbeitungssprache, else the region's tag
//   lang_name(tag)             "Deutsch (Deutschland)" in the UI language (else the tag)
//   langs(app) -> tags         the languages offered: the five (with en-GB) and every language
//                              there is a checker for
//   origin(app, ui, tag)       where its checker comes from: System, Benutzer, App, Test, keiner
//   autocorrect(app, tag)      the AutoCorrect of a language (its start list, the user's own
//                              list from the settings [autocorrect] once changed, the switches
//                              of the options)
//   save_autocorrect(app, ac)  the list into the settings
//
// The checkers are the library's (ui.spell_for: the system's, config://hunspell, app://hunspell);
// JFDiagrammer ships no dictionaries (licences).  --spell-dir DIR (test aid) gives every
// dictionary NAME.aff/.dic of DIR as the checker of NAME's language ("de_TEST" serves de-DE,
// de-AT ...): tests/spell/ holds small test dictionaries for the five languages, written for
// the tests, never an asset of the app.

use alloc::string::String;
use alloc::vec::Vec;

use spell::{AutoCorrect, Dictionary, Opts, Source, Speller};
use ui::i18n::{self, t};
use ui::*;

use crate::options;
use crate::Diagrammer;

/// the state of proofing
#[derive(Default)]
pub(crate) struct SpellState {
    /// the AutoCorrect of each primary language ("de")
    ac: Vec<AutoCorrect>,
    /// --spell-dir: the test dictionaries' primary languages
    pub test_langs: Vec<String>,
    /// what was applied last (options changed: applied again)
    applied: Option<(bool, String, Opts)>,
    /// the editor: the rows of the text when the editing began, its last state (for AutoCorrect)
    pub edit: crate::spell_text::EditLangs,
    /// the dialogs
    pub dlg: crate::dlg_spell::SpellDlg,
    pub lang_dlg: crate::dlg_lang::LangDlg,
    pub opts_dlg: crate::spell_opts::OptsDlg,
}

// the languages of the options and the dialogs: the tags and their German names
const TAGS: [&str; 17] = ["de-DE", "de-AT", "de-CH", "en-US", "en-GB", "en-AU", "en-CA", "es-ES", "es-MX", "it-IT", "it-CH", "fr-FR", "fr-BE", "fr-CA", "fr-CH", "nl-NL", "pl-PL"];
// i18n
const NAMES: [&str; 17] = [
    "Deutsch (Deutschland)",
    "Deutsch (Österreich)",
    "Deutsch (Schweiz)",
    "Englisch (USA)",
    "Englisch (Großbritannien)",
    "Englisch (Australien)",
    "Englisch (Kanada)",
    "Spanisch (Spanien)",
    "Spanisch (Mexiko)",
    "Italienisch (Italien)",
    "Italienisch (Schweiz)",
    "Französisch (Frankreich)",
    "Französisch (Belgien)",
    "Französisch (Kanada)",
    "Französisch (Schweiz)",
    "Niederländisch (Niederlande)",
    "Polnisch (Polen)",
];

/// the languages offered first (the five UI languages, British English)
pub(crate) const FIVE: [&str; 6] = ["de-DE", "en-US", "en-GB", "es-ES", "it-IT", "fr-FR"];

/// a language's name in the UI language ("Deutsch (Deutschland)"), else the tag
pub(crate) fn lang_name(tag: &str) -> String {
    match TAGS.iter().position(|n| n.eq_ignore_ascii_case(tag)) {
        Some(i) => String::from(t(NAMES[i])),
        None => String::from(tag),
    }
}

/// the primary language of a tag ("de-DE" -> "de")
pub(crate) fn primary(tag: &str) -> String {
    tag.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase()
}

/// Optionen › Sprache › Bearbeitungssprache, else the region's tag
pub(crate) fn editing_lang(app: &Diagrammer) -> String {
    let i = app.opts.get(&options::EDIT_LANG);
    match options::EDIT_LANGS.get(i).copied() {
        Some(t) if !t.is_empty() => String::from(t),
        _ => i18n::locale_tag(),
    }
}

/// the exceptions of the options
pub(crate) fn opts_of(app: &Diagrammer) -> Opts {
    Opts {
        ignore_upper: app.opts.get(&options::PROOF_UPPER),
        ignore_digits: app.opts.get(&options::PROOF_DIGITS),
        ignore_addresses: app.opts.get(&options::PROOF_ADDR),
        repeated: app.opts.get(&options::PROOF_REPEAT),
    }
}

/// the options to the library's checkers (at start, every pass: only a change is applied)
pub(crate) fn init(app: &mut Diagrammer, ui: &mut Ui) {
    if app.spell.applied.is_none() {
        if let Some(dir) = plat::arg_value("--spell-dir") {
            load_dir(app, ui, &dir);
        }
    }
    let now = (app.opts.get(&options::PROOF_TYPING), editing_lang(app), opts_of(app));
    if app.spell.applied.as_ref() == Some(&now) {
        return;
    }
    ui.spell_options(now.2);
    ui.spell_language(&now.1);
    app.spell.applied = Some(now);
}

// --spell-dir DIR: every dictionary of DIR as the checker of its language
fn load_dir(app: &mut Diagrammer, ui: &mut Ui, dir: &str) {
    let mut names: Vec<String> = Vec::new();
    plat::dir_list(dir, &mut |n, is_dir, _| {
        if !is_dir {
            names.push(String::from(n));
        }
    });
    names.sort();
    for n in &names {
        let Some(stem) = n.strip_suffix(".aff") else { continue };
        let sep = if dir.ends_with('/') || dir.ends_with('\\') { "" } else { "/" };
        let (aff, dic) = (alloc::format!("{dir}{sep}{stem}.aff"), alloc::format!("{dir}{sep}{stem}.dic"));
        let Some(d) = Dictionary::load(&aff, &dic) else { continue };
        let lang = primary(stem);
        ui.spell_set_for(&lang, Speller::with_dictionary(d, &stem.replace('_', "-")));
        app.spell.test_langs.push(lang);
    }
}

/// the languages offered: the five (with en-GB), then every language there is a checker for
pub(crate) fn langs(ui: &Ui) -> Vec<String> {
    let mut v: Vec<String> = FIVE.iter().map(|s| String::from(*s)).collect();
    let src = if ui.headless() { spell::SRC_APP } else { spell::SRC_ALL };
    for l in spell::languages(src) {
        if !v.iter().any(|x| x.eq_ignore_ascii_case(&l)) && l.contains('-') {
            v.push(l);
        }
    }
    v
}

/// where the checker of a language comes from: System, Benutzer, App, Test, keiner
pub(crate) fn origin(app: &Diagrammer, ui: &Ui, tag: &str) -> &'static str {
    if app.spell.test_langs.iter().any(|l| *l == primary(tag)) {
        return t("Testwörterbuch");
    }
    let src = if ui.headless() { spell::SRC_APP } else { spell::SRC_ALL };
    match spell::find(tag, src) {
        Some(Source::System(_)) => t("System"),
        Some(Source::Hunspell { src: spell::SRC_SYSTEM, .. }) => t("System"),
        Some(Source::Hunspell { src: spell::SRC_USER, .. }) => t("Benutzer"),
        Some(Source::Hunspell { .. }) => t("App"),
        None => t("keiner"),
    }
}

// the settings key of a language's AutoCorrect list
const AC_SEC: &str = "autocorrect";

/// the AutoCorrect of a language (see the module header)
pub(crate) fn autocorrect<'a>(app: &'a mut Diagrammer, tag: &str) -> &'a mut AutoCorrect {
    let p = primary(tag);
    let i = match app.spell.ac.iter().position(|a| primary(a.language()) == p) {
        Some(i) => i,
        None => {
            let ac = match app.opts.ini().get(AC_SEC, &p) {
                Some(s) => AutoCorrect::from_text(&p, &s.replace('\u{1E}', "\n")),
                None => AutoCorrect::new(&p),
            };
            app.spell.ac.push(ac);
            app.spell.ac.len() - 1
        }
    };
    let (r, s, i2, w) = (app.opts.get(&options::AC_REPLACE), app.opts.get(&options::AC_SENTENCE), app.opts.get(&options::AC_INITIALS), app.opts.get(&options::AC_DAYS));
    let ac = &mut app.spell.ac[i];
    ac.replace = r;
    ac.sentence_caps = s;
    ac.two_initials = i2;
    ac.weekdays = w;
    ac
}

/// keep a language's AutoCorrect list in the settings
pub(crate) fn save_autocorrect(app: &mut Diagrammer, tag: &str) {
    let p = primary(tag);
    let text = autocorrect(app, tag).to_text().replace('\n', "\u{1E}");
    app.opts.ini_mut().set(AC_SEC, &p, &text);
    app.opts.save();
}

/// there is a checker for the language (a test dictionary, the system's, the user's, the app's)
pub(crate) fn has_checker(app: &Diagrammer, ui: &Ui, tag: &str) -> bool {
    let src = if ui.headless() { spell::SRC_APP } else { spell::SRC_ALL };
    app.spell.test_langs.iter().any(|l| *l == primary(tag)) || spell::find(tag, src).is_some()
}

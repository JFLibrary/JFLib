// options -- the settings of JFDiagrammer (File › Optionen, FEATURES.md 3.1 UI-13 .. UI-18,
// P1 part) through the library's typed settings (base::settings), and their pages
//
//   SCHEMA                    the keys, in the sections general, save, language, advanced
//   open(ui) -> Settings      config://settings.ini in a window; in headless runs (scripts,
//                             shots) the settings live in memory unless --config PATH names a
//                             file, so a script never touches the user's settings
//   page(app, ui, section)    one options page: the library's settings_section; a change is
//                             saved at once and takes effect at once (language, region,
//                             theme)
//   keys_page(app, ui)        the shortcuts of the current language (read only; own ones go
//                             into [keys] of the settings file, UI-19 comes later)
//
// What the options do today: the language and the region switch at once (LG-02, LG-07; the
// region also gives the units of a new drawing and of Datei › Neu), the theme follows "Design",
// Livevorschau, Verbindungspfeile and Speicherort für persönliche Vorlagen act; (JD15) QuickInfos ›
// Keine QuickInfos hides every QuickInfo (main.rs, ui.tooltips_set; UI-13), Standardspeicherort
// für Zeichnungen is where a new drawing's Speichern unter starts (edit_doc.rs, UI-15), Anzahl der
// Rückgängig-Schritte limits undo for the drawings opened or made after it (UI-18), Eingabetaste
// beendet die Textbearbeitung (edit_text.rs, TX-01).  The rest is stored and waits for its stage
// (start screen, AutoRecover, live dynamics, units, the rest of Erweitert).
// (JD15) Teilweise umschlossene Shapes auswählen works: the marquee and the lasso take touched
// shapes (ZF-06).
// (JD15) Shape-Suche anzeigen and Shape-Suche: ein Wort genügt act on the Shapes panel (SL-04).
// (JD21 autoconn) Verbinder teilen (a shape dropped, pasted or moved onto a connector splits it,
// CN-08) and Verbinder mit Shapes löschen (a deleted shape's connectors go along, the flow heals,
// CN-09) act (autoconn.rs).
// (JD20 a11y) The page Barrierefreiheit (UI-17, section accessibility, a11y_check::options_page):
// Tastenkombinationen in QuickInfos anzeigen (commands::tip), Barrierefreiheitsprüfung beim
// Arbeiten weiter ausführen (the status bar, a11y_check::status), and the QuickInfo-Format of
// Allgemein shown once more (general.screentips: one setting, two places).
// (JD20 spell) Dokumentprüfung (section proofing, UI-14): Rechtschreibung während der Eingabe
// überprüfen, the exceptions, Wiederholte Wörter kennzeichnen act on the shape text and the
// dialog Rechtschreibung; the page adds AutoKorrektur-Optionen (the switches are the section
// autocorrect), Benutzerwörterbücher and where each language's checker comes from
// (spell_opts.rs); Sprache › Bearbeitungssprache is the language of texts without one of their
// own (UI-16, spell_setup.rs).
// (JD22 view) Minisymbolleiste für die Auswahl anzeigen (Allgemein, ZF-11) and Text automatisch
// zoomen beim Bearbeiten unter (Erweitert, ZF-16; 0 Punkt: off) act (view_more.rs).

use alloc::string::String;
use base::settings::{Key, Schema, Settings};
use ui::i18n::t;
use ui::*;

use crate::{commands, Diagrammer};

// the labels, help texts and choice labels are rows of locales/ui.tsv (the settings page
// translates them; i18n_check does not see them, so they are kept there by hand)
pub(crate) const THEME: Key<usize> = Key::choice("general.theme", 0, &[("system", "Systemeinstellung"), ("light", "Hell"), ("dark", "Dunkel")])
    .label("Erscheinungsbild");
pub(crate) const USER: Key<String> = Key::text("general.user", "", 64)
    .label("Benutzername")
    .help("Steht an Ihren Kommentaren.");
pub(crate) const INITIALS: Key<String> = Key::text("general.initials", "", 8)
    .label("Initialen");
pub(crate) const START: Key<bool> = Key::bool("general.start_screen", true)
    .label("Startbildschirm beim Programmstart anzeigen");
pub(crate) const LIVE: Key<bool> = Key::bool("general.live_preview", true)
    .label("Livevorschau aktivieren");
pub(crate) const TIPS: Key<usize> = Key::choice("general.screentips", 0, &[("full", "Mit Beschreibung"), ("short", "Ohne Beschreibung"), ("none", "Keine QuickInfos")])
    .label("QuickInfos");
pub(crate) const FORMAT: Key<usize> = Key::choice("save.format", 0, &[("vsdx", "Visio-Zeichnung (.vsdx)")])
    .label("Dateien in diesem Format speichern");
pub(crate) const AUTOREC: Key<bool> = Key::bool("save.autorecover", true)
    .label("AutoWiederherstellen-Informationen speichern");
pub(crate) const AUTOREC_MIN: Key<i64> = Key::int("save.autorecover_minutes", 10, 1, 120)
    .label("Intervall (Minuten)");
pub(crate) const DRAWINGS: Key<String> = Key::text("save.drawings", "", 1024)
    .label("Standardspeicherort für Zeichnungen");
pub(crate) const TEMPLATES: Key<String> = Key::text("save.templates", "", 1024)
    .label("Speicherort für persönliche Vorlagen");
pub(crate) const UI_LANG: Key<usize> = Key::choice("language.ui", 0, &[("system", "Wie das System"), ("de", "Deutsch"), ("en", "English"), ("es", "Español"), ("it", "Italiano"), ("fr", "Français")])
    .label("Sprache der Oberfläche")
    .help("Gilt sofort, ohne Neustart.");
pub(crate) const REGION: Key<usize> = Key::choice("language.region", 0, &[("", "Wie die Sprache"), ("de-DE", "Deutschland"), ("en-US", "Vereinigte Staaten"), ("en-GB", "Vereinigtes Königreich"), ("es-ES", "Spanien"), ("it-IT", "Italien"), ("fr-FR", "Frankreich")])
    .label("Region für Einheiten und Formate");
// (JD20 spell) the editing language (UI-16): texts without a language of their own, new texts
pub(crate) const EDIT_LANG: Key<usize> = Key::choice("language.editing", 0, &[("", "Wie die Region"), ("de-DE", "Deutsch (Deutschland)"), ("en-US", "Englisch (USA)"), ("en-GB", "Englisch (Großbritannien)"), ("es-ES", "Spanisch (Spanien)"), ("it-IT", "Italienisch (Italien)"), ("fr-FR", "Französisch (Frankreich)")])
    .label("Bearbeitungssprache")
    .help("Für Texte ohne eigene Sprache: Rechtschreibung und AutoKorrektur.");
/// (JD20 spell) the tags of EDIT_LANG's choices
pub(crate) const EDIT_LANGS: [&str; 7] = ["", "de-DE", "en-US", "en-GB", "es-ES", "it-IT", "fr-FR"];
// (JD20 spell) Dokumentprüfung (UI-14) and the switches of AutoKorrektur-Optionen
pub(crate) const PROOF_TYPING: Key<bool> = Key::bool("proofing.check_typing", true)
    .label("Rechtschreibung während der Eingabe überprüfen");
pub(crate) const PROOF_UPPER: Key<bool> = Key::bool("proofing.ignore_upper", true)
    .label("Wörter in GROSSBUCHSTABEN ignorieren");
pub(crate) const PROOF_DIGITS: Key<bool> = Key::bool("proofing.ignore_digits", true)
    .label("Wörter mit Zahlen ignorieren");
pub(crate) const PROOF_ADDR: Key<bool> = Key::bool("proofing.ignore_addresses", true)
    .label("Internet- und Dateiadressen ignorieren");
pub(crate) const PROOF_REPEAT: Key<bool> = Key::bool("proofing.repeated", true)
    .label("Wiederholte Wörter kennzeichnen");
pub(crate) const AC_REPLACE: Key<bool> = Key::bool("autocorrect.replace", true)
    .label("Während der Eingabe ersetzen");
pub(crate) const AC_SENTENCE: Key<bool> = Key::bool("autocorrect.sentence_caps", true)
    .label("Jeden Satz mit einem Großbuchstaben beginnen");
pub(crate) const AC_INITIALS: Key<bool> = Key::bool("autocorrect.two_initials", true)
    .label("ZWei GRoßbuchstaben am WOrtanfang korrigieren");
pub(crate) const AC_DAYS: Key<bool> = Key::bool("autocorrect.weekdays", true)
    .label("Wochentage immer großschreiben");
pub(crate) const LIVE_DYN: Key<bool> = Key::bool("advanced.live_dynamics", true)
    .label("Livedynamik aktivieren");
pub(crate) const WHEEL_ZOOM: Key<bool> = Key::bool("advanced.wheel_zoom", false)
    .label("Mit dem Rad zoomen");
pub(crate) const CENTER_ZOOM: Key<bool> = Key::bool("advanced.center_zoom", true)
    .label("Auswahl beim Zoomen zentrieren");
pub(crate) const CONNECT_ARROWS: Key<bool> = Key::bool("advanced.connect_arrows", true)
    .label("Verbindungspfeile aktivieren");
pub(crate) const SPLIT_CONN: Key<bool> = Key::bool("advanced.split_connectors", true)
    .label("Verbinder teilen");
pub(crate) const DELETE_CONN: Key<bool> = Key::bool("advanced.delete_connectors", true)
    .label("Verbinder mit Shapes löschen");
pub(crate) const ENTER_ENDS: Key<bool> = Key::bool("advanced.enter_ends_text", false)
    .label("Eingabetaste beendet die Textbearbeitung");
pub(crate) const UNDO_LEVELS: Key<i64> = Key::int("advanced.undo_levels", 20, 1, 99)
    .label("Anzahl der Rückgängig-Schritte");
pub(crate) const UNITS: Key<usize> = Key::choice("advanced.units", 0, &[("auto", "Wie die Region"), ("mm", "Millimeter"), ("cm", "Zentimeter"), ("in", "Zoll"), ("pt", "Punkt")])
    .label("Maßeinheit der Seite");
pub(crate) const DEV: Key<bool> = Key::bool("advanced.developer", false)
    .label("Im Entwicklermodus ausführen");
// (JD15, ZF-06) the marquee also takes the shapes it only touches (edit_canvas.rs: SeState::partial)
pub(crate) const PARTIAL_SELECT: Key<bool> = Key::bool("advanced.partial_select", false)
    .label("Teilweise umschlossene Shapes auswählen");
// (JD15, SL-04) the shape search: shown or not, every word or one of them (Visio's Advanced
// options "Show Shape Search pane", "Search for: All of the words (AND) / Any of the words (OR)")
pub(crate) const SEARCH_SHOW: Key<bool> = Key::bool("advanced.shape_search", true)
    .label("Shape-Suche anzeigen");
pub(crate) const SEARCH_ANY: Key<bool> = Key::bool("advanced.shape_search_any", false)
    .label("Shape-Suche: ein Wort genügt")
    .help("Aus: Ein Shape muss alle Suchwörter enthalten.");
// (JD20 a11y) Optionen › Barrierefreiheit (UI-17)
pub(crate) const SHORTCUT_TIPS: Key<bool> = Key::bool("accessibility.shortcut_tips", true)
    .label("Tastenkombinationen in QuickInfos anzeigen");
pub(crate) const A11Y_KEEP: Key<bool> = Key::bool("accessibility.keep_checking", false)
    .label("Barrierefreiheitsprüfung beim Arbeiten weiter ausführen")
    .help("Die Statusleiste zeigt, ob die Prüfung etwas findet.");
// (JD22 view) the mini toolbar at a shape's right click and a text selection (Visio's Allgemein ›
// Minisymbolleiste für die Auswahl anzeigen); text that shows smaller than this many points is
// edited larger (Visio's Erweitert › Text automatisch zoomen beim Bearbeiten unter, 8 Punkt)
pub(crate) const MINI_TOOLBAR: Key<bool> = Key::bool("general.mini_toolbar", true)
    .label("Minisymbolleiste für die Auswahl anzeigen");
pub(crate) const TEXT_ZOOM: Key<i64> = Key::int("advanced.text_zoom", 8, 0, 72)
    .label("Text automatisch zoomen beim Bearbeiten unter (Punkt)")
    .help("0: nie.");

static SCHEMA: Schema = Schema::new(1, &[
    THEME.d, USER.d, INITIALS.d, START.d, LIVE.d, TIPS.d,
    FORMAT.d, AUTOREC.d, AUTOREC_MIN.d, DRAWINGS.d, TEMPLATES.d,
    UI_LANG.d, REGION.d,
    LIVE_DYN.d, WHEEL_ZOOM.d, CENTER_ZOOM.d, CONNECT_ARROWS.d, SPLIT_CONN.d, DELETE_CONN.d, ENTER_ENDS.d, UNDO_LEVELS.d, UNITS.d, DEV.d,
    PARTIAL_SELECT.d,
    SEARCH_SHOW.d, SEARCH_ANY.d,
    // (JD20 a11y)
    SHORTCUT_TIPS.d, A11Y_KEEP.d,
    // (JD20 spell)
    EDIT_LANG.d, PROOF_TYPING.d, PROOF_UPPER.d, PROOF_DIGITS.d, PROOF_ADDR.d, PROOF_REPEAT.d,
    AC_REPLACE.d, AC_SENTENCE.d, AC_INITIALS.d, AC_DAYS.d,
    // (JD22 view)
    MINI_TOOLBAR.d, TEXT_ZOOM.d,
    // (JD22 pages) the section pages (backgrounds.rs)
    crate::backgrounds::PAGE_SHADOW.d,
])
.sections(SECTIONS);

// the sections' titles: PAGES below
static SECTIONS: &[(&str, &str)] = &[
    ("general", "Allgemein"),
    ("save", "Speichern"),
    ("language", "Sprache"),
    // (JD20 a11y) Barrierefreiheit after Sprache, as in Office
    ("accessibility", "Barrierefreiheit"),
    ("advanced", "Erweitert"),
    // (JD20 spell)
    ("proofing", "Dokumentprüfung"),
    ("autocorrect", "AutoKorrektur"),
    // (JD22 pages)
    ("pages", "Seiten"),
];

/// the options' pages, in the order of the list at their side (the last is the shortcuts)
/// (JD20 spell) Dokumentprüfung after Allgemein, as in Visio; (JD20 a11y) Barrierefreiheit after
/// Sprache, as in Office; (JD22 pages) Seiten after Erweitert
pub(crate) const PAGES: [&str; 8] = ["Allgemein", "Dokumentprüfung", "Speichern", "Sprache", "Barrierefreiheit", "Erweitert", "Seiten", "Tastenkürzel"]; // i18n
const KEYS: [&str; 7] = ["general", "proofing", "save", "language", "accessibility", "advanced", "pages"];
/// (JD20 spell) the pages Dokumentprüfung and Sprache
pub(crate) const PAGE_PROOFING: usize = 1;
pub(crate) const PAGE_LANGUAGE: usize = 3;

/// the schema (Settings::new before the settings are opened in init)
pub(crate) fn schema() -> &'static Schema {
    &SCHEMA
}

/// the settings: the file in a window, memory in headless runs (unless --config PATH)
pub(crate) fn open(ui: &Ui) -> Settings {
    match plat::arg_value("--config") {
        Some(p) if !p.is_empty() => Settings::open(&p, &SCHEMA),
        _ if ui.headless() => Settings::new(&SCHEMA),
        _ => Settings::open("config://settings.ini", &SCHEMA),
    }
}

/// the theme of the option (0 system, 1 light, 2 dark) -> ui.theme_set's mode
pub(crate) fn theme_mode(choice: usize) -> u32 {
    match choice {
        1 => 0,
        2 => 1,
        _ => 2,
    }
}

/// one options page (`page` an index of PAGES)
pub(crate) fn page(app: &mut Diagrammer, ui: &mut Ui, page: usize) {
    if page >= KEYS.len() {
        keys_page(app, ui);
        return;
    }
    // (JD20 a11y) Barrierefreiheit: its own page (the QuickInfo-Format of Allgemein with it)
    if KEYS[page] == "accessibility" {
        crate::a11y_check::options_page(app, ui);
        return;
    }
    let before = (app.opts.get(&UI_LANG), app.opts.get(&REGION), app.opts.get(&THEME));
    // (JD20 spell) Dokumentprüfung with its dialogs (spell_opts.rs)
    if KEYS[page] == "proofing" {
        crate::spell_opts::page(app, ui);
        return;
    }
    ui.next_size(560, 0);
    if ui.settings_section(0x7100, &mut app.opts, KEYS[page]) {
        app.opts.save();
        let now = (app.opts.get(&UI_LANG), app.opts.get(&REGION), app.opts.get(&THEME));
        if now.0 != before.0 || now.1 != before.1 {
            app.apply_language(ui);
        }
        if now.2 != before.2 {
            ui.theme_set(theme_mode(now.2));
        }
    }
}

// the shortcuts of the current language: command and keys, two columns
fn keys_page(_app: &mut Diagrammer, ui: &mut Ui) {
    ui.text(TS_BODY_STRONG, t("Tastenkürzel"));
    ui.next_size(560, 0);
    ui.text(TS_BODY | TX_SECONDARY | TX_WRAP, t("Die Tastenkürzel folgen der Office-Belegung der Oberflächensprache. Eigene Kürzel stehen im Abschnitt [keys] der Einstellungsdatei."));
    ui.spacer(8);
    ui.next_size(560, 0);
    ui.box_begin(0x7200, BOX_V | BOX_CARD | pad(12), 2);
    let cmds: &'static [Command] = ui.desc.cmds;
    let mut seen: alloc::vec::Vec<u32> = alloc::vec::Vec::new();
    for c in cmds.iter().take_while(|c| c.id != 0) {
        if c.key == 0 || seen.contains(&c.id) {
            continue;
        }
        seen.push(c.id);
        let keys: alloc::vec::Vec<String> = cmds.iter().take_while(|k| k.id != 0).filter(|k| k.id == c.id && k.key != 0).map(|k| ui.key_text(k.key as u32, k.mods as u32)).collect();
        ui.box_begin(0, BOX_H, 12);
        ui.next_size(-1, 0);
        ui.text(TS_BODY, commands::label(c.id));
        ui.next_size(200, 0);
        ui.text(TS_BODY | TX_SECONDARY, &keys.join(", "));
        ui.box_end();
    }
    ui.box_end();
}

// orgchart_wizard -- (JD28) the organization chart assistant (AS-01, DA-11, IM-05): an
// organization chart from an Excel workbook or a text file, or a sample table to fill in
// (diagram_core::orgchart::data; the table is read through data_source.rs as the data selector
// reads it)
//
//   WizardState              the assistant's pages and choices
//   open(app, ui)            Organigramm › Importieren (ORG_IMPORT, "Organigramm-Assistent"):
//                            the assistant on its first page
//   dialog(app, ui)          every pass: the assistant while it is open, or its file dialog
//
// The pages (Visio's Organization Chart Wizard, the NetLab look of the data selector):
//   1 Quelle         „Aus einer vorhandenen Datei“ (.xlsx, .xlsm, .csv, .txt) or „Neue Tabelle
//                    anlegen“: Weiter asks where to save a sample table (CSV, ';', UTF-8 with
//                    BOM, CR LF; the headers Name;Titel;Vorgesetzter;Abteilung;Telefon;E-Mail
//                    in the language of the UI, six persons) and then says to fill it in and to
//                    run the assistant again (page 7); „Im Ordner anzeigen“ shows the file in
//                    the file manager, „Mit der Beispieltabelle fortfahren“ goes on with it.
//                    No program is started (FEATURES NO-22: nothing remote-controls Excel or
//                    Notepad; plat opens folders, not documents)
//   2 Datei          the path (typed, or Durchsuchen...); a workbook: a sheet, a named range or
//                    table, an own range; a text file: the delimiter and encoding found; the
//                    header row (data_import's helpers).  A table of one column: the delimiters
//                    are probably missing
//   3 Felder zuordnen   a drop-down per field: ID, Name (required), Vorname, Vorgesetzter,
//                    Titel, Abteilung, Telefon, E-Mail, Positionstyp, Foto (data::Mapping::guess
//                    proposes them, every one but Name may be „(keine)“); the other columns as
//                    check boxes: those checked become shape data (Mapping::extra)
//   4 Bilder         optional: a folder of photos (data::photo_for: the file the Foto column
//                    names, else one named like the person, JPEG, PNG or GIF); how many were
//                    found
//   5 Seiten         „Alles auf einer Seite“ or „Je Leitung ab einer Hierarchiestufe eine
//                    eigene Seite“ with the Stufe 1 to 5 (data::split): how many pages.  Not
//                    „Ebene“: the glossary keeps that word for layers
//   6 Prüfen und fertigstellen   what data::read found, in sentences with the row of the
//                    table (the line of the file, the header counted); errors keep Fertig
//                    stellen disabled, several persons without a superior are a note only
// Fertig stellen: orgchart_wizard_build::finish (one undo step „Organigramm erstellen“).
//
// The file dialogs (open, save, folder) are dialogs of their own: the assistant waits behind
// them (the library has no dialog in a dialog).  Test aid --data-dir DIR: the folder they start
// in, as the data selector's.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use diagram_core::data::ExcelTable;
use diagram_core::orgchart::data::{self, Mapping, Read};
use sheet_io::{csv, xlsx};
use ui::i18n::{t, tf};
use ui::*;

use crate::data_import::{self, Choice};
use crate::data_source::{self, Loaded};
use crate::orgchart_wizard_build as build;
use crate::{tc, Diagrammer};

const ID: u32 = 0x7F38_0000;
/// the field drop-downs ID_MAP + k (k: FIELD_LABELS), the column check boxes ID_EXTRA + c
const ID_MAP: u32 = ID + 0x100;
const ID_EXTRA: u32 = ID + 0x1000;
/// the file dialogs (their name box ID_FILE + 12)
const ID_FILE: u32 = 0x7F3C_0000;
/// the width of the pages' content (DIP)
const W: i32 = 520;
/// the width of a field's label on page 3
const LABEL_W: i32 = 150;

// the pages
const P_SOURCE: u8 = 0;
const P_FILE: u8 = 1;
const P_FIELDS: u8 = 2;
const P_PHOTOS: u8 = 3;
const P_PAGES: u8 = 4;
const P_CHECK: u8 = 5;
const P_SAMPLE: u8 = 6;

// what the file dialog chooses
#[derive(Copy, Clone, PartialEq, Eq)]
enum Pick {
    Table,
    Sample,
    Folder,
}

/// the fields of page 3 in their order: ID, Name, Vorname, Vorgesetzter, Titel, Abteilung,
/// Telefon, E-Mail, Positionstyp, Foto
pub(crate) const FIELD_LABELS: [&str; 10] = [
    "ID|Organigramm",
    "Name|Organigramm",
    "Vorname|Organigramm",
    "Vorgesetzter|Organigramm",
    "Titel|Organigramm",
    "Abteilung|Organigramm",
    "Telefon|Organigramm",
    "E-Mail|Organigramm",
    "Positionstyp|Organigramm",
    "Foto|Organigramm",
];

// the file read on page 2
pub(crate) enum Src {
    Excel { wb: xlsx::Workbook, choices: Vec<Choice> },
    Text { csv: csv::Csv },
}

/// the assistant's state
pub(crate) struct WizardState {
    pub open: Shared<i32>,
    page: u8,
    /// page 1: 0 an existing file, 1 a new table
    source: i32,
    /// page 2: the path typed or chosen, the file read from it
    pub(crate) path: String,
    pub(crate) src: Option<Src>,
    pub(crate) src_path: String,
    choice: i32,
    range: String,
    pub(crate) header: i32,
    /// the table read with the choices of page 2, the workbook's table it came from
    pub(crate) table: Option<Loaded>,
    pub(crate) excel: Option<ExcelTable>,
    /// page 3: per field the column + 1 (0: none); per column whether it becomes shape data
    sel: [i32; 10],
    extra: Vec<i32>,
    /// the persons read with the fields (pages 4 to 6)
    pub(crate) read: Option<Read>,
    /// page 4: photos from a folder, the folder, the photo per person found there (None: not
    /// looked yet or the folder changed)
    pub(crate) photos: i32,
    pub(crate) folder: String,
    pub(crate) found: Option<(String, Vec<Option<String>>)>,
    /// page 5: 0 one page, 1 split; the level - 1
    pub(crate) split: i32,
    pub(crate) level: i32,
    /// page 7: the sample table written
    sample: String,
    /// the file dialog: open, what it is for, its path
    file_dlg: Shared<i32>,
    pick: Pick,
    file_path: String,
    /// the tables' dialog path while the folder dialog is open
    table_start: String,
    pub(crate) error: Option<String>,
}

impl Default for WizardState {
    fn default() -> WizardState {
        WizardState {
            open: Shared::new(0),
            page: P_SOURCE,
            source: 0,
            path: String::new(),
            src: None,
            src_path: String::new(),
            choice: 0,
            range: String::new(),
            header: 1,
            table: None,
            excel: None,
            sel: [0; 10],
            extra: Vec::new(),
            read: None,
            photos: 0,
            folder: String::new(),
            found: None,
            split: 0,
            level: 0,
            sample: String::new(),
            file_dlg: Shared::new(0),
            pick: Pick::Table,
            file_path: String::new(),
            table_start: String::new(),
            error: None,
        }
    }
}

impl WizardState {
    /// the fields chosen on page 3 as the library's mapping (Name: the first column when none
    /// is chosen; page 3 does not go on without one)
    pub(crate) fn mapping(&self) -> Mapping {
        let n = self.table.as_ref().map_or(0, |l| l.headers.len());
        let col = |k: usize| (self.sel[k] > 0 && (self.sel[k] as usize) <= n).then(|| self.sel[k] as usize - 1);
        let used: Vec<usize> = (0..10).filter_map(col).collect();
        Mapping {
            id: col(0),
            name: col(1).unwrap_or(0),
            first_name: col(2),
            superior: col(3),
            fields: [col(4), col(5), col(6), col(7)],
            kind: col(8),
            photo: col(9),
            extra: (0..n).filter(|c| !used.contains(c) && self.extra.get(*c).is_some_and(|&v| v != 0)).collect(),
        }
    }

    /// the level a page split starts at (0: one page)
    pub(crate) fn levels(&self) -> usize {
        if self.split != 0 { self.level.clamp(0, 4) as usize + 1 } else { 0 }
    }
}

// the folder the file dialogs start in: --data-dir (scripts, relative to the working folder)
fn start_dir() -> Option<String> {
    let dir = plat::arg_value("--data-dir")?;
    let dir = if dir.starts_with('/') || dir.get(1..2) == Some(":") { dir } else { format!("{}/{}", plat::cwd(), dir) };
    Some(format!("{}/", dir.trim_end_matches(['/', '\\'])))
}

/// Organigramm › Importieren: the assistant on its first page (what was chosen on page 1 and
/// the folder of the file dialogs stay from the last time)
pub(crate) fn open(app: &mut Diagrammer, ui: &mut Ui) {
    if app.opened.is_none() {
        return;
    }
    let w = &mut app.owiz;
    let source = w.source;
    let file_path = if w.file_path.is_empty() { start_dir().unwrap_or_default() } else { core::mem::take(&mut w.file_path) };
    *w = WizardState { source, file_path, ..WizardState::default() };
    w.open.set(1);
    ui.repass();
}

/// every pass: the assistant while it is open (behind it its file dialog)
pub(crate) fn dialog(app: &mut Diagrammer, ui: &mut Ui) {
    if app.owiz.open.get() == 0 {
        return;
    }
    if app.owiz.file_dlg.get() != 0 {
        file_dialog(app, ui);
        return;
    }
    let open = app.owiz.open.clone();
    if !ui.dialog_begin(ID, t("Organigramm-Assistent"), &open) {
        return;
    }
    let page = app.owiz.page;
    let steps = [tc("Quelle|Organigramm-Assistent"), tc("Datei|Organigramm-Assistent"), t("Felder zuordnen"), tc("Bilder|Organigramm-Assistent"), tc("Seiten|Organigramm-Assistent"), t("Prüfen und fertigstellen")];
    if let Some(s) = steps.get(page as usize) {
        ui.text(TS_CAPTION | TX_SECONDARY, &tf("Schritt {} von {}: {}", &[&format!("{}", page + 1), &format!("{}", steps.len()), s]));
    }
    let empty_page = build::page_empty(app);
    let w = &mut app.owiz;
    match page {
        P_SOURCE => page_source(w, ui),
        P_FILE => page_file(w, ui),
        P_FIELDS => page_fields(w, ui),
        P_PHOTOS => page_photos(w, ui),
        P_PAGES => page_pages(w, ui),
        P_CHECK => page_check(w, ui, empty_page),
        _ => page_sample(w, ui),
    }
    if let Some(e) = &app.owiz.error {
        ui.next_size(W, 0);
        ui.text(TS_CAPTION | TX_WRAP | TX_ACCENT, e);
    }
    let primary = match page {
        P_CHECK => t("Fertig stellen"),
        P_SAMPLE => t("Schließen"),
        _ => t("Weiter >"),
    };
    // errors in the data: Fertig stellen disabled.  next_flags reaches the first button the
    // footer makes: the primary one, unless the style puts it last (macOS); there finish
    // refuses and says why
    let blocked = page == P_CHECK && !app.owiz.read.as_ref().is_some_and(Read::ok);
    if blocked && ui.style.metric(SM_DLG_BTN_ORDER) != 1 {
        ui.next_flags(ST_DISABLED);
    }
    let back = (page > P_SOURCE).then(|| t("< Zurück"));
    let r = ui.dialog_buttons(Some(primary), back, Some(t("Abbrechen")));
    ui.dialog_end();
    let keep = match r {
        DLG_PRIMARY if page == P_CHECK => !(build::finish(app, ui)),
        DLG_PRIMARY if page == P_SAMPLE => false,
        DLG_PRIMARY => {
            next(app, ui);
            true
        }
        DLG_SECONDARY => {
            let w = &mut app.owiz;
            w.error = None;
            w.page = if w.page == P_SAMPLE { P_SOURCE } else { w.page.saturating_sub(1) };
            true
        }
        _ => false,
    };
    if r != DLG_NONE {
        app.owiz.open.set(keep as i32);
        if !keep {
            // nothing of the file stays in memory
            let w = &mut app.owiz;
            w.src = None;
            w.table = None;
            w.read = None;
        }
        ui.repass();
    }
}

// the file dialog: a table chosen is read at once, the sample is written, a folder looked into
fn file_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    let w = &mut app.owiz;
    let dlg = w.file_dlg.clone();
    let (flags, exts): (u32, Vec<&str>) = match w.pick {
        Pick::Table => (FD_OPEN, vec![t("xlsx;xlsm;csv;txt=Datenquellen"), t("xlsx;xlsm=Excel-Arbeitsmappen"), t("csv;txt=Textdateien"), t("=Alle Dateien")]),
        Pick::Sample => (FD_SAVE, vec![t("csv=CSV-Datei")]),
        Pick::Folder => (FD_FOLDER, Vec::new()),
    };
    if ui.filedlg(ID_FILE, flags, &dlg, &mut w.file_path, 4096, &exts) & EV_ACT != 0 {
        let chosen = ui.filedlg_paths().into_iter().next().unwrap_or_else(|| w.file_path.clone());
        match w.pick {
            Pick::Table => {
                w.path = chosen;
                load(w);
            }
            Pick::Sample => match build::write_sample(&chosen) {
                Ok(()) => {
                    w.sample = chosen;
                    w.error = None;
                    w.page = P_SAMPLE;
                }
                Err(e) => w.error = Some(e),
            },
            Pick::Folder => {
                w.folder = chosen;
                w.photos = 1;
                build::look_for_photos(w);
            }
        }
    }
    if dlg.get() == 0 {
        if w.pick == Pick::Folder {
            // the table's dialog starts where it was again
            w.file_path = core::mem::take(&mut w.table_start);
        }
        ui.repass(); // the assistant again
    }
}

// a file dialog for `pick`, starting at `now` (the field's path) when there is one
fn browse(w: &mut WizardState, ui: &mut Ui, pick: Pick, now: &str) {
    if pick == Pick::Folder {
        // the folder dialog borrows the path: the table's start is kept meanwhile
        w.table_start = core::mem::take(&mut w.file_path);
        let at = if now.trim().is_empty() { w.table_start.rsplit_once(['/', '\\']).map_or_else(String::new, |(d, _)| String::from(d)) } else { String::from(now.trim()) };
        w.file_path = format!("{}/", at.trim_end_matches(['/', '\\']));
    } else if !now.trim().is_empty() {
        w.file_path = String::from(now.trim());
    } else if pick == Pick::Sample {
        let dir = w.file_path.rsplit_once(['/', '\\']).map(|(d, _)| format!("{d}/")).or_else(start_dir).unwrap_or_default();
        w.file_path = format!("{dir}{}", t("Organigramm.csv"));
    }
    w.pick = pick;
    w.file_dlg.set(1);
    ui.repass();
}

// ---------------------------------------------------------------- the pages

// 1: where the persons come from
fn page_source(w: &mut WizardState, ui: &mut Ui) {
    ui.next_size(W, 0);
    ui.text(TS_BODY_STRONG | TX_WRAP, t("Woher kommen die Daten des Organigramms?"));
    ui.next_size(W, 0);
    ui.radio(ID + 1, t("Aus einer vorhandenen Datei (Excel-Arbeitsmappe, CSV- oder Textdatei)"), &mut w.source, 0);
    ui.next_size(W, 0);
    ui.radio(ID + 2, t("Neue Tabelle anlegen"), &mut w.source, 1);
    ui.next_size(W, 0);
    let note = if w.source == 0 {
        t("Eine Zeile je Person: ihr Name, der Name (oder die ID) ihres Vorgesetzten und weitere Angaben wie Titel und Abteilung.")
    } else {
        t("Der Assistent legt eine Beispieltabelle (CSV) an. Füllen Sie sie aus und lesen Sie sie dann hier ein.")
    };
    ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, note);
}

// 2: the file and what of it
fn page_file(w: &mut WizardState, ui: &mut Ui) {
    ui.next_size(W, 0);
    ui.text(TS_BODY_STRONG | TX_WRAP, t("Welche Datei enthält die Personen?"));
    ui.text(TS_BODY, tc("Datei|Organigramm-Assistent"));
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    ui.next_size(W - 140, 0);
    ui.textbox(ID + 10, None, &mut w.path, 4096);
    ui.next_size(132, 0);
    if ui.button(ID + 11, t("Durchsuchen...")) & EV_ACT != 0 {
        let now = w.path.clone();
        browse(w, ui, Pick::Table, &now);
    }
    ui.box_end();
    let fresh = w.src.is_some() && w.src_path == w.path.trim();
    match (&w.src, fresh) {
        (Some(Src::Excel { choices, .. }), true) => {
            ui.spacer(4);
            ui.next_size(W, 0);
            ui.text(TS_BODY | TX_WRAP, t("Welches Arbeitsblatt oder welchen Bereich möchten Sie verwenden?"));
            let labels: Vec<&str> = choices.iter().map(|c| c.label.as_str()).collect();
            let before = w.choice;
            ui.next_size(W, 0);
            ui.combobox(ID + 12, &mut w.choice, &labels);
            if w.choice != before {
                w.error = None;
            }
            if choices.get(w.choice.max(0) as usize).is_some_and(|c| c.table.is_none()) {
                ui.text(TS_CAPTION | TX_SECONDARY, t("Bereich, z. B. Tabelle1!A1:C9"));
                ui.next_size(W, 0);
                ui.textbox(ID + 13, None, &mut w.range, 256);
            }
        }
        (Some(Src::Text { csv }), true) => {
            ui.spacer(4);
            let delim = match csv.delimiter {
                b';' => t("Semikolon"),
                b',' => t("Komma"),
                b'\t' => t("Tabstopp"),
                b'|' => t("Senkrechter Strich"),
                _ => "?",
            };
            let enc = match csv.encoding {
                csv::Encoding::Utf8 => "UTF-8",
                csv::Encoding::Utf8Bom => t("UTF-8 mit BOM"),
                csv::Encoding::Utf16Le | csv::Encoding::Utf16Be => "UTF-16",
                csv::Encoding::Windows1252 => "Windows-1252",
            };
            ui.text(TS_BODY, &tf("Trennzeichen: {}", &[delim]));
            ui.text(TS_BODY, &tf("Codierung: {}", &[enc]));
        }
        _ => {}
    }
    ui.spacer(4);
    ui.checkbox(ID + 14, t("Erste Datenzeile enthält Spaltenüberschriften"), &mut w.header);
}

// 3: which column holds what
fn page_fields(w: &mut WizardState, ui: &mut Ui) {
    let Some(l) = &w.table else { return };
    ui.next_size(W, 0);
    ui.text(TS_BODY_STRONG | TX_WRAP, t("Welche Spalte enthält was?"));
    let none = t("(keine)");
    let mut items: Vec<&str> = vec![none];
    items.extend(l.headers.iter().map(String::as_str));
    for (k, label) in FIELD_LABELS.iter().enumerate() {
        ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
        ui.next_size(LABEL_W, 0);
        let shown = if k == 1 { format!("{} *", tc(label)) } else { String::from(tc(label)) };
        ui.text(TS_BODY, &shown);
        ui.next_size(W - LABEL_W - 8, 0);
        if ui.combobox(ID_MAP + k as u32, &mut w.sel[k], &items) & EV_ACT != 0 {
            w.error = None;
            w.read = None;
        }
        ui.box_end();
    }
    ui.next_size(W, 0);
    ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, t("* Pflichtfeld. Der Vorgesetzte ist sein Name oder, mit einer Spalte ID, seine ID; ein Vorname kommt vor den Namen."));
    ui.spacer(4);
    ui.text(TS_BODY, t("Weitere Spalten als Shape-Daten"));
    let m = w.mapping();
    let used: Vec<usize> = [Some(m.name), m.id, m.first_name, m.superior, m.kind, m.photo].into_iter().flatten().chain(m.fields.iter().flatten().copied()).collect();
    let rest: Vec<usize> = (0..l.headers.len()).filter(|c| !used.contains(c)).collect();
    if rest.is_empty() {
        ui.text(TS_CAPTION | TX_SECONDARY, t("Keine weiteren Spalten."));
        return;
    }
    ui.next_size(W, 0);
    ui.box_begin(ID + 0x23, BOX_H | BOX_WRAP, 12);
    for c in rest.into_iter().take(0x4000) {
        if ui.checkbox(ID_EXTRA + c as u32, &l.headers[c], &mut w.extra[c]) & EV_ACT != 0 {
            w.read = None;
        }
    }
    ui.box_end();
}

// 4: photos from a folder
fn page_photos(w: &mut WizardState, ui: &mut Ui) {
    ui.next_size(W, 0);
    ui.text(TS_BODY_STRONG | TX_WRAP, t("Sollen die Karten Fotos zeigen?"));
    ui.next_size(W, 0);
    ui.checkbox(ID + 0x30, t("Fotos aus einem Ordner einfügen"), &mut w.photos);
    let on = w.photos != 0;
    ui.text(TS_BODY, tc("Ordner|Organigramm-Assistent"));
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    ui.next_size(W - 140, 0);
    ui.next_flags(if on { 0 } else { ST_DISABLED });
    ui.textbox(ID + 0x31, None, &mut w.folder, 4096);
    ui.next_size(132, 0);
    ui.next_flags(if on { 0 } else { ST_DISABLED });
    if ui.button(ID + 0x32, t("Durchsuchen...")) & EV_ACT != 0 {
        let now = w.folder.clone();
        browse(w, ui, Pick::Folder, &now);
    }
    ui.box_end();
    ui.next_size(W, 0);
    ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, t("Das Foto einer Person ist die Datei, die die Spalte Foto nennt, sonst eine Datei mit ihrem Namen, z. B. „Anna Berger.jpg“ (JPEG, PNG oder GIF)."));
    if let (true, Some((dir, per)), Some(r)) = (on, &w.found, &w.read) {
        if *dir == w.folder.trim() {
            let n = per.iter().filter(|p| p.is_some()).count();
            ui.text(TS_BODY, &tf("Fotos gefunden: {} von {} Personen", &[&format!("{n}"), &format!("{}", r.persons.len())]));
        }
    }
}

// 5: one page or several
fn page_pages(w: &mut WizardState, ui: &mut Ui) {
    ui.next_size(W, 0);
    ui.text(TS_BODY_STRONG | TX_WRAP, t("Wie soll das Organigramm auf die Seiten verteilt werden?"));
    ui.next_size(W, 0);
    ui.radio(ID + 0x40, t("Alles auf einer Seite"), &mut w.split, 0);
    ui.next_size(W, 0);
    ui.radio(ID + 0x41, t("Je Leitung ab einer Hierarchiestufe eine eigene Seite"), &mut w.split, 1);
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    ui.spacer(24);
    ui.text(TS_BODY, tc("Stufe|Organigramm-Assistent"));
    ui.next_size(80, 0);
    ui.next_flags(if w.split != 0 { 0 } else { ST_DISABLED });
    ui.combobox(ID + 0x42, &mut w.level, &["1", "2", "3", "4", "5"]);
    ui.box_end();
    ui.next_size(W, 0);
    ui.text(
        TS_CAPTION | TX_SECONDARY | TX_WRAP,
        t("Stufe 1 sind die direkt Unterstellten der obersten Person. Wer auf dieser Stufe Mitarbeiter hat, bekommt mit ihnen eine eigene Seite; dort steht oben eine Kopie seiner Karte, und beide Karten sind miteinander verlinkt."),
    );
    if let Some(r) = &w.read {
        let n = data::split(&r.persons, w.levels()).len();
        ui.text(TS_BODY, &tf("Seiten: {}", &[&format!("{n}")]));
    }
}

// 6: what the data holds, what is wrong with it
fn page_check(w: &mut WizardState, ui: &mut Ui, empty_page: bool) {
    let Some(r) = &w.read else { return };
    ui.next_size(W, 0);
    ui.text(TS_BODY_STRONG | TX_WRAP, t("Prüfen und fertigstellen"));
    let lines = r.persons.iter().filter(|p| p.superior.is_some()).count();
    let pages = data::split(&r.persons, w.levels()).len();
    ui.text(TS_BODY, &tf("Personen: {}, Berichtslinien: {}, Seiten: {}", &[&format!("{}", r.persons.len()), &format!("{lines}"), &format!("{pages}")]));
    let offset = usize::from(w.header != 0);
    let by_id = w.mapping().id.is_some();
    if r.problems.is_empty() {
        ui.text(TS_BODY, t("Die Daten sind in Ordnung."));
    } else {
        ui.next_size(W, 160);
        ui.scroll_begin(ID + 0x50, SC_V | BOX_V | pad(4));
        for p in r.problems.iter().take(100) {
            let (error, text) = build::problem_text(p, offset, by_id);
            ui.next_size(W - 24, 0);
            ui.text(if error { TS_BODY | TX_WRAP } else { TS_BODY | TX_SECONDARY | TX_WRAP }, &text);
        }
        if r.problems.len() > 100 {
            ui.text(TS_CAPTION | TX_SECONDARY, t("Weitere Probleme werden nicht aufgeführt."));
        }
        ui.scroll_end();
    }
    ui.next_size(W, 0);
    if !r.ok() {
        ui.text(TS_CAPTION | TX_ACCENT | TX_WRAP, t("Korrigieren Sie die Fehler in der Tabelle und starten Sie den Assistenten erneut."));
    } else if empty_page {
        ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, t("Das Organigramm kommt auf die angezeigte Seite."));
    } else {
        ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, t("Die angezeigte Seite ist nicht leer: das Organigramm kommt auf eine neue Seite."));
    }
}

// 7: the sample table written
fn page_sample(w: &mut WizardState, ui: &mut Ui) {
    let name = String::from(plat::display_name(&w.sample));
    ui.next_size(W, 0);
    ui.text(TS_BODY_STRONG | TX_WRAP, &tf("Die Beispieltabelle „{}“ ist angelegt.", &[&name]));
    ui.next_size(W, 0);
    ui.text(
        TS_BODY | TX_WRAP,
        t("Tragen Sie Ihre Personen ein, eine Zeile je Person und beim Vorgesetzten dessen Namen. Speichern Sie die Datei und starten Sie dann den Organigramm-Assistenten erneut."),
    );
    ui.box_begin(0, BOX_H, 8);
    if ui.button(ID + 0x60, t("Im Ordner anzeigen")) & EV_ACT != 0 {
        let p = w.sample.clone();
        ui.open_folder(&p);
    }
    if ui.button(ID + 0x61, t("Mit der Beispieltabelle fortfahren")) & EV_ACT != 0 {
        w.source = 0;
        w.path = w.sample.clone();
        load(w);
        w.page = P_FILE;
        ui.repass();
    }
    ui.box_end();
}

// ---------------------------------------------------------------- going on

// Weiter >
fn next(app: &mut Diagrammer, ui: &mut Ui) {
    let w = &mut app.owiz;
    w.error = None;
    match w.page {
        P_SOURCE if w.source == 1 => browse(w, ui, Pick::Sample, ""),
        P_SOURCE => w.page = P_FILE,
        P_FILE => {
            // a path typed (or changed) is read first; the page shows what it holds
            if w.src.is_none() || w.src_path != w.path.trim() {
                load(w);
                return;
            }
            if read_table(w) {
                w.page = P_FIELDS;
            }
        }
        P_FIELDS => {
            if w.sel[1] == 0 {
                w.error = Some(String::from(t("Wählen Sie die Spalte mit den Namen.")));
                return;
            }
            build::read_persons(w);
            w.page = P_PHOTOS;
        }
        P_PHOTOS => {
            if w.read.is_none() {
                build::read_persons(w);
            }
            if w.photos != 0 {
                if w.folder.trim().is_empty() {
                    w.error = Some(String::from(t("Wählen Sie einen Ordner mit Fotos aus.")));
                    return;
                }
                if w.found.as_ref().is_none_or(|(d, _)| *d != w.folder.trim()) {
                    // a folder typed: looked into first, the page shows what it found
                    build::look_for_photos(w);
                    return;
                }
            }
            w.page = P_PAGES;
        }
        P_PAGES => {
            if w.read.is_none() {
                build::read_persons(w);
            }
            w.page = P_CHECK;
        }
        _ => {}
    }
}

// the file of the path field read (its sheets and names, or its records): a workbook when it is
// one (a zip file), else a text file
pub(crate) fn load(w: &mut WizardState) {
    w.error = None;
    w.src = None;
    w.table = None;
    w.read = None;
    let path = String::from(w.path.trim());
    w.src_path = path.clone();
    if path.is_empty() {
        w.error = Some(String::from(t("Wählen Sie eine Datei aus.")));
        return;
    }
    let bytes = match data_source::read_bytes(&path) {
        Ok(b) => b,
        Err(e) => {
            w.error = Some(data_import::read_error(e));
            return;
        }
    };
    if bytes.starts_with(b"PK\x03\x04") {
        match data_source::workbook(&bytes) {
            Ok(wb) => {
                let choices = data_import::choices(&wb);
                w.choice = 0;
                w.src = Some(Src::Excel { wb, choices });
            }
            Err(e) => w.error = Some(data_import::read_error(e)),
        }
        return;
    }
    match data_source::text(&bytes) {
        Ok(c) => w.src = Some(Src::Text { csv: c }),
        Err(e) => w.error = Some(data_import::read_error(e)),
    }
}

// the table of the choices on page 2 -> read (else the error is set); the fields proposed
fn read_table(w: &mut WizardState) -> bool {
    let header = w.header != 0;
    let (loaded, excel) = match &w.src {
        Some(Src::Excel { wb, choices }) => {
            let Some(c) = choices.get(w.choice.max(0) as usize) else { return false };
            let table = match &c.table {
                Some(t) => t.clone(),
                None => match data_import::own_range(wb, &w.range) {
                    Some(t) => t,
                    None => {
                        w.error = Some(String::from(t("Tragen Sie einen Bereich mit Blatt ein, z. B. Tabelle1!A1:C9.")));
                        return false;
                    }
                },
            };
            match data_source::excel_table(wb, &table, header) {
                Ok(tb) => (data_source::loaded(tb), Some(table)),
                Err(e) => {
                    w.error = Some(data_import::read_error(e));
                    return false;
                }
            }
        }
        Some(Src::Text { csv }) => match data_source::text_table(csv, header) {
            Ok(tb) => (data_source::loaded(tb), None),
            Err(e) => {
                w.error = Some(data_import::read_error(e));
                return false;
            }
        },
        None => return false,
    };
    if loaded.headers.is_empty() || loaded.rows.is_empty() {
        w.error = Some(String::from(t("Hier stehen keine Daten.")));
        return false;
    }
    if loaded.headers.len() < 2 {
        w.error = Some(String::from(t("Die Tabelle hat nur eine Spalte: fehlen die Trennzeichen (Semikolon oder Komma)?")));
        return false;
    }
    let g = data::Mapping::guess(&loaded.headers);
    let col = |c: Option<usize>| c.map_or(0, |c| c as i32 + 1);
    w.sel = [col(g.id), col(Some(g.name)), col(g.first_name), col(g.superior), col(g.fields[0]), col(g.fields[1]), col(g.fields[2]), col(g.fields[3]), col(g.kind), col(g.photo)];
    w.extra = vec![1; loaded.headers.len()];
    w.table = Some(loaded);
    w.excel = excel;
    w.read = None;
    w.found = None;
    true
}

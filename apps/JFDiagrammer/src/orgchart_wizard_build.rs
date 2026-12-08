// orgchart_wizard_build -- (JD28) the organization chart assistant's work behind its pages
// (orgchart_wizard.rs): the sample table, the persons read, the problems in sentences, the photos
// found, the chart built
//
//   write_sample(path)       „Neue Tabelle anlegen“: a CSV file to fill in (';', UTF-8 with BOM,
//                            CR LF; the headers and six persons in the language of the UI)
//   read_persons(w)          diagram_core::orgchart::data::read over the table with the fields
//                            of page 3 (cells as their text)
//   problem_text(p, offset, by_id) -> (error, sentence)   a problem as the last page says it,
//                            with the row of the table (`offset` 1: the header row counts)
//   look_for_photos(w)       the files of the photo folder, a photo per person (data::photo_for)
//   page_empty(app)          whether the page shown has no shapes: the chart goes onto it
//   finish(app, ui)          Fertig stellen, one undo step „Organigramm erstellen“: the masters
//                            of the built-in stencil „Organigramm“ into the drawing, the chart on
//                            the page shown when it is empty, else on a new page „Organigramm“
//                            („Organigramm-2“ ...) after it; with a split each continued part on
//                            a page named after its head (data::split, part_persons, build,
//                            continued); the photos (orgchart::set_photo); the table as a
//                            recordset with its connection, every card (and copy) linked to its
//                            person's row (data::recordset, link_cards), so that Daten › Alle
//                            aktualisieren updates the cards; each page fitted to its chart
//                            (orgchart::fit_to_page); the first page of the chart shown
//
// The recordset is the data selector's (data_import.rs): the connection Visio writes for the
// workbook or text file, the Command naming the columns taken when some are left out (the kind
// and photo columns, the columns not checked on page 3), so a refresh reads only those.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::data::{self as dset, Connection, DataValue, ExcelTable, Recordset};
use diagram_core::instance;
use diagram_core::orgchart::data::{self, Mapping, Person, Problem};
use diagram_core::orgchart;
use diagram_core::{Document, EditError, Owner, PageRef, ShapeRef, SheetRef};
use sheet_io::{csv, Value};
use ui::i18n::{t, tf};
use ui::*;

use crate::data_source;
use crate::orgchart_wizard::{WizardState, FIELD_LABELS};
use crate::stencils::{Origin, BUILTIN};
use crate::{edit_doc, tc, Diagrammer};

/// the built-in stencil the cards come from (stencils/orgchart)
const STENCIL: &str = "orgchart";
/// where the chart's top left corner goes on its page (inches from the left and the top);
/// fit_to_page moves the chart into the middle afterwards
const MARGIN: f64 = 0.5;

// ---------------------------------------------------------------- the sample table

// six persons: name, title, superior (index), department, telephone
const SAMPLE: [(&str, &str, Option<usize>, &str, &str); 6] = [
    ("Anna Berger", "Geschäftsführerin|Beispiel", None, "Geschäftsleitung|Beispiel", "0711 100"),
    ("Paul Krüger", "Assistenz der Geschäftsführung|Beispiel", Some(0), "Geschäftsleitung|Beispiel", "0711 101"),
    ("Jonas Weber", "Leiter Vertrieb|Beispiel", Some(0), "Vertrieb|Beispiel", "0711 200"),
    ("Lea Schmidt", "Vertrieb Innendienst|Beispiel", Some(2), "Vertrieb|Beispiel", "0711 210"),
    ("Mehmet Yilmaz", "Leiter Entwicklung|Beispiel", Some(0), "Entwicklung|Beispiel", "0711 300"),
    ("Sara Novak", "Softwareentwicklerin|Beispiel", Some(4), "Entwicklung|Beispiel", "0711 310"),
];

// the sample's rows: the headers Name, Titel, Vorgesetzter, Abteilung, Telefon, E-Mail, then the
// persons (an e-mail address made of the name)
fn sample_rows() -> Vec<Vec<Value>> {
    let text = |s: &str| Value::Text(String::from(s));
    let mut rows = Vec::new();
    rows.push([1, 4, 3, 5, 6, 7].iter().map(|&k| text(tc(FIELD_LABELS[k]))).collect());
    for (name, title, sup, dept, tel) in SAMPLE {
        let mail: String = name.to_lowercase().replace(' ', ".").replace('ü', "ue").replace('ö', "oe").replace('ä', "ae");
        let sup = sup.map_or("", |i| SAMPLE[i].0);
        rows.push(alloc::vec![text(name), text(tc(title)), text(sup), text(tc(dept)), text(tel), text(&format!("{mail}@example.com"))]);
    }
    rows
}

/// „Neue Tabelle anlegen“: the sample table into `path` -> done, else what went wrong
pub(crate) fn write_sample(path: &str) -> Result<(), String> {
    let name = String::from(plat::display_name(path));
    let opts = csv::WriteOptions { delimiter: b';', ..csv::WriteOptions::DEFAULT };
    let bytes = csv::write(&sample_rows(), &opts).map_err(|e| tf("„{}“ ließ sich nicht schreiben: {}", &[&name, &e.text()]))?;
    if !plat::write_file(path, &bytes) {
        return Err(tf("„{}“ ließ sich nicht schreiben.", &[&name]));
    }
    Ok(())
}

// ---------------------------------------------------------------- the persons and their problems

/// the persons of the table with the fields of page 3 (the photos looked for again)
pub(crate) fn read_persons(w: &mut WizardState) {
    let Some(l) = &w.table else { return };
    let rows: Vec<Vec<String>> = l.rows.iter().map(|r| r.iter().map(DataValue::text).collect()).collect();
    w.read = Some(data::read(&l.headers, &rows, &w.mapping()));
    if w.found.is_some() {
        look_for_photos(w);
    }
}

/// a problem as the last page says it -> (an error, the sentence); `offset` 1 when the table has
/// a header row (its rows are counted as the file's lines and the sheet's rows), `by_id` when
/// the superiors are named by an ID column
pub(crate) fn problem_text(p: &Problem, offset: usize, by_id: bool) -> (bool, String) {
    let row = |r: usize| format!("{}", r + offset);
    match p {
        Problem::Empty => (true, String::from(t("Die Tabelle enthält keine Personen."))),
        Problem::NoName { row: r } => (true, tf("Zeile {}: die Zeile hat keinen Namen.", &[&row(*r)])),
        Problem::DuplicateId { id, rows } => {
            let list = rows.iter().map(|&r| row(r)).collect::<Vec<_>>().join(", ");
            if by_id {
                (true, tf("Zeilen {}: die ID „{}“ steht mehrfach in der Tabelle.", &[&list, id]))
            } else {
                (true, tf("Zeilen {}: der Name „{}“ steht mehrfach in der Tabelle; als Vorgesetzter ist er nicht eindeutig.", &[&list, id]))
            }
        }
        Problem::UnknownSuperior { row: r, superior } => (true, tf("Zeile {}: der Vorgesetzte „{}“ steht nicht in der Tabelle.", &[&row(*r), superior])),
        Problem::Cycle { names } => {
            let mut chain = names.clone();
            chain.extend(names.first().cloned());
            (true, tf("Zirkelbezug: {} (jede Person berichtet an die nächste).", &[&chain.join(" → ")]))
        }
        Problem::ManyRoots { names } => {
            let mut shown = names.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
            if names.len() > 5 {
                shown.push_str(", …");
            }
            (false, tf("Hinweis: {} Personen haben keinen Vorgesetzten ({}); das Organigramm bekommt mehrere Bäume.", &[&format!("{}", names.len()), &shown]))
        }
    }
}

// ---------------------------------------------------------------- photos

/// the files of the photo folder, a photo per person (the folder as typed is the key: a change
/// of the field looks again)
pub(crate) fn look_for_photos(w: &mut WizardState) {
    w.found = None;
    let key = String::from(w.folder.trim());
    let dir = String::from(key.trim_end_matches(['/', '\\']));
    if dir.is_empty() {
        return;
    }
    if !plat::policy::fs_allowed(&dir, plat::policy::FS_READ) {
        w.error = Some(String::from(t("Dieser Ordner darf nicht gelesen werden: wählen Sie ihn über „Durchsuchen...“ aus.")));
        return;
    }
    let mut files = Vec::new();
    if !plat::dir_list(&dir, &mut |n, is_dir, _| {
        if !is_dir {
            files.push(String::from(n));
        }
    }) {
        w.error = Some(String::from(t("Der Ordner ist nicht vorhanden.")));
        return;
    }
    files.sort();
    let per = w.read.as_ref().map_or_else(Vec::new, |r| r.persons.iter().map(|p| data::photo_for(p, &files).map(|i| format!("{dir}/{}", files[i]))).collect());
    w.found = Some((key, per));
}

// the pictures of the persons (None: no photo, or a file that is no picture)
fn photo_bytes(w: &WizardState, n: usize) -> Vec<Option<Vec<u8>>> {
    let per = match (&w.found, w.photos != 0) {
        (Some((_, per)), true) => per.clone(),
        _ => Vec::new(),
    };
    (0..n).map(|i| per.get(i).cloned().flatten().and_then(|p| data_source::read_bytes(&p).ok()).filter(|b| diagram_core::ops::probe_picture(b).is_some())).collect()
}

// ---------------------------------------------------------------- building

/// whether the page shown has no shapes (the chart goes onto it)
pub(crate) fn page_empty(app: &Diagrammer) -> bool {
    let (Some(o), Some(p)) = (app.opened.as_ref(), crate::pages::shown(app)) else { return false };
    o.doc.top_shapes(Owner::Page(p)).next().is_none()
}

// the recordset of the table and its connection, as the data selector makes them
fn source_link(w: &WizardState, map: &Mapping, persons: &[Person]) -> Option<(Recordset, Connection)> {
    let l = w.table.as_ref()?;
    // the path as Windows writes it there (Visio refreshes through it)
    let path = if cfg!(windows) { w.src_path.replace('/', "\\") } else { w.src_path.clone() };
    let header = w.header != 0;
    let (cs, cmd, name, file_name) = match &w.excel {
        Some(table) => {
            let (cs, cmd) = dset::excel_connection(&path, table, header);
            let name = match table {
                ExcelTable::Sheet(s) => s.clone(),
                ExcelTable::Range(..) => table.ole(),
                ExcelTable::Name(n) => n.clone(),
            };
            (cs, cmd, name, path.clone())
        }
        None => {
            let (cs, cmd) = dset::text_connection(&path, header);
            let name = String::from(path.rsplit(['\\', '/']).next().unwrap_or(&path));
            (cs, cmd, name, String::new())
        }
    };
    let mut rs = data::recordset(&name, &l.headers, &l.rows, map, persons);
    let taken: Vec<String> = rs.columns.iter().map(|c| c.id.clone()).collect();
    let cmd = if taken.len() < l.headers.len() { data_source::command_with_columns(&cmd, &taken) } else { cmd };
    rs.command = Some(cmd.clone());
    rs.time_refreshed = Some(crate::data_cmds::now_text());
    Some((rs, Connection { file_name, connection_string: Some(cs), command: Some(cmd), ..Connection::default() }))
}

// a page name no page has (Name or NameU, any case): `base`, else "base-2", "base-3" ...
fn free_name(doc: &Document, base: &str) -> String {
    let used = |s: &str| {
        let s = s.to_lowercase();
        doc.pages().any(|p| doc.page(p).is_some_and(|pg| [pg.header.name, pg.header.name_u].iter().flatten().any(|n| doc.str(*n).to_lowercase() == s)))
    };
    if !used(base) {
        return String::from(base);
    }
    (2..100_000u32).map(|n| format!("{base}-{n}")).find(|c| !used(c)).unwrap_or_else(|| String::from(base))
}

// a person's name as a page name: a slash would split a link's sub-address ("Seite/Shape")
fn page_title(name: &str) -> String {
    let s: String = name.chars().map(|c| if matches!(c, '/' | '\\') { '-' } else { c }).collect();
    let s = String::from(s.trim());
    if s.is_empty() { String::from(tc("Organigramm|Seitenname")) } else { s }
}

/// Fertig stellen: the chart into the drawing (see the file header) -> done (the dialog closes)
pub(crate) fn finish(app: &mut Diagrammer, ui: &mut Ui) -> bool {
    let empty = page_empty(app);
    let tab = app.page_index();
    let measure = crate::stencils::measure(app);
    let w = &mut app.owiz;
    w.error = None;
    let (Some(read), Some(l)) = (&w.read, &w.table) else { return false };
    if !read.ok() {
        w.error = Some(String::from(t("Die Tabelle hat Fehler: so lässt sich das Organigramm nicht erstellen.")));
        return false;
    }
    let map = w.mapping();
    let headers = l.headers.clone();
    let persons = read.persons.clone();
    let parts = data::split(&persons, w.levels());
    let subs: Vec<Vec<Person>> = parts.iter().map(|p| data::part_persons(&persons, p)).collect();
    let lines: usize = subs.iter().map(|s| s.iter().filter(|p| p.superior.is_some()).count()).sum();
    let pics = photo_bytes(w, persons.len());
    let Some((rs, conn)) = source_link(w, &map, &persons) else { return false };
    let Some(cur) = crate::pages::shown(app) else { return false };
    // the stencil's masters: the panel's copy of the built-in stencil, else read here
    let k = BUILTIN.iter().position(|b| b.file == STENCIL);
    let panel = k.and_then(|k| app.stencils.loaded.iter().find(|l| l.origin == Origin::Builtin(k))).map(|l| &l.doc);
    let own;
    let src: &Document = match panel {
        Some(d) => d,
        None => {
            let b = k.and_then(|k| BUILTIN.get(k));
            let bytes = b.map(|b| if measure == diagram_io::vsdx::Measure::Us { b.us } else { b.metric });
            match bytes.and_then(|by| diagram_io::vsdx::read(by, &diagram_io::vsdx::Limits::VSDX).ok()) {
                Some(l) => {
                    own = l.doc;
                    &own
                }
                None => {
                    app.owiz.error = Some(String::from(t("Die Schablone „Organigramm“ fehlt.")));
                    return false;
                }
            }
        }
    };
    let Some(o) = app.opened.as_mut() else { return false };
    let pos0 = {
        let doc = &o.doc;
        let bg = |p: PageRef| doc.page(p).is_some_and(|pg| pg.header.background);
        if bg(cur) {
            doc.pages().enumerate().filter(|(_, p)| !bg(*p)).map(|(i, _)| i + 1).last().unwrap_or(0)
        } else {
            doc.page_position(cur).map_or(doc.page_count(), |i| i + 1)
        }
    };
    let r = edit_doc::edit(o, t("Organigramm erstellen"), true, |tx, eng| {
        // the cards and the reporting line of the stencil into the drawing
        // (JD49: found by their cells, the styles' NameU carry the style's name)
        let theirs = data::Masters::of(src);
        let wanted: Vec<_> = theirs.cards.values().copied().chain(theirs.line).collect();
        for m in wanted {
            instance::import_master(tx, src, m)?;
        }
        // (JD49) the drawing may hold cards of other styles: the stencil's style
        let design = theirs.cards.values().next().map(|&m| orgchart::master_design(src, m)).unwrap_or_default();
        let masters = data::Masters::of_design(tx.doc(), &design);
        if masters.cards.is_empty() {
            return Err(EditError::NoMaster);
        }
        // the pages: the one shown when it is empty, the others new after it
        let mut pages: Vec<PageRef> = Vec::new();
        let mut names: Vec<String> = Vec::new();
        let mut pos = pos0;
        for (k, part) in parts.iter().enumerate() {
            if k == 0 && empty {
                pages.push(cur);
                names.push(crate::pages::page_name(tx.doc(), cur, tab));
                continue;
            }
            let base = match part.head {
                Some(h) => page_title(&persons[h].name),
                None => String::from(tc("Organigramm|Seitenname")),
            };
            let name = free_name(tx.doc(), &base);
            let p = tx.add_page_like(cur, &name, &name, false, Some(pos))?;
            crate::pages::set_name(tx, p, &name)?;
            eng.recalc(tx, &[SheetRef::Page(p)])?;
            pos += 1;
            pages.push(p);
            names.push(name);
        }
        // the cards of each page
        let mut cards: Vec<Vec<ShapeRef>> = Vec::new();
        for (sub, &page) in subs.iter().zip(&pages) {
            let [_, h] = diagram_core::pagesetup::size(tx.doc(), page);
            cards.push(data::build(tx, eng, page, sub, &masters, [MARGIN, h - MARGIN])?);
        }
        // the photos (a person's copy too)
        for (part, made) in parts.iter().zip(&cards) {
            for (&i, &c) in part.persons.iter().zip(made) {
                if let Some(b) = &pics[i] {
                    orgchart::set_photo(tx, eng, c, b)?;
                }
            }
        }
        // a card continued on another page and the copy heading it there: linked both ways
        let at = |k: usize, person: usize| parts[k].persons.iter().position(|&i| i == person).map(|j| cards[k][j]);
        for (k, part) in parts.iter().enumerate() {
            for &(person, child) in &part.continued {
                let (Some(card), Some(copy)) = (at(k, person), at(child, person)) else { continue };
                let to_copy = tf("Weiter auf Seite „{}“", &[&names[child]]);
                let to_card = tf("Zurück zu Seite „{}“", &[&names[k]]);
                data::continued(tx, card, copy, &names[k], &names[child], &to_copy, &to_card)?;
            }
        }
        // the table as a recordset, every card linked to its person's row
        let id = dset::add_recordset(tx, Some(conn), rs)?;
        let pairs: Vec<(ShapeRef, usize)> = parts.iter().zip(&cards).flat_map(|(p, made)| made.iter().copied().zip(p.persons.iter().copied())).collect();
        data::link_cards(tx, eng, id, &pairs, &headers, &map)?;
        // each page holds its chart
        for &p in &pages {
            orgchart::fit_to_page(tx, eng, p)?;
        }
        Ok((pages[0], pairs.len(), pages.len()))
    });
    match r {
        Ok((first, ncards, npages)) => {
            crate::pages::sync(app);
            if let Some(k) = app.opened.as_ref().and_then(|o| o.tabs.iter().position(|t| t.page == first)) {
                crate::cmds_text::show_shape(app, ui, k, None);
            }
            app.canvas.request_fit();
            app.fit_again = true;
            let said = tf("Organigramm erstellt (Karten: {}, Berichtslinien: {}, Seiten: {})", &[&format!("{ncards}"), &format!("{lines}"), &format!("{npages}")]);
            ui.announce(&said, LIVE_POLITE);
            let w = &mut app.owiz;
            w.table = None;
            w.src = None;
            w.read = None;
            true
        }
        Err(e) => {
            app.owiz.error = Some(tf("Das Organigramm lässt sich nicht erstellen: {}", &[&format!("{e:?}")]));
            false
        }
    }
}

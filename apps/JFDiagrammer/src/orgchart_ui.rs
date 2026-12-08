// orgchart_ui -- (JD28) the register Organigramm (RK-04, UI-36) in the app: when it shows, a card
// dropped on its superior (stencils_drop.rs, autoconn.rs) or moved onto one (edit_canvas.rs), the
// markers Drei Positionen and Mehrere Shapes, a card's typed text back into its shape data
// (edit_text.rs), the dialogs of Bild einfügen, Exportieren and Mehrere Shapes -- on
// diagram_core::orgchart (the commands themselves: orgchart_cmds.rs)
//
//   OrgState                 the page's chart (cached), the dialogs, a drop's marker waiting
//   has_register(app)        the page shown has cards, or the drawing's template brought the
//                            register (User.JFD_Registers "orgchart", templates::has_register)
//   dropped(tx, eng, owner, shape, stencil, org)   the last hook of a drop: a card over a card
//                            reports to it (orgchart::dropped; the reporting line the stencil's
//                            "Reporting line", else the drawing's, else a dynamic connector); a
//                            marker "Three" becomes a manager with three positions under the card
//                            it lies on (or on its own); a marker "Multiple" asks how many of
//                            which kind (the dialog Mehrere Shapes)
//   dropped_many(...)        the same for several tiles dropped at once (autoconn::place_many)
//   moved(tx, eng, owner, shapes, done)   one card moved with the mouse onto another card
//                            reports to it; back onto its own superior the tree is laid out again
//   text_edited(tx, eng, s)  a card typed over: its lines into Name and Title, the fields back
//   photo_open / photos_open / export_open   the file dialogs of Bild einfügen, Mehrere
//                            Bilder (a folder: each card gets the picture named like its Name,
//                            data::photo_for, in one undo step) and Exportieren
//   dialogs(app, ui)         every pass: a card's menu rows, the selection after a marker, the
//                            dialogs
//
// Mehrere Shapes: the marker stays on the page while the dialog asks (1 to 20 cards, the kind);
// OK puts that many cards under the card the marker lies on, else under a new Leitung, in place of
// the marker; Abbrechen takes the marker away.  When nothing happened to the drawing since the
// drop, the drop itself is taken back first, so the cards are the drop's one undo step.
// Exportieren writes orgchart::data::table as a CSV file (';', UTF-8 with BOM, the lines CR LF): a
// text that a spreadsheet would run as a formula gets a leading "'" -- except a telephone
// number such as "+49 30 1234-5" (digits, spaces and ()-/. after the sign).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::orgchart::{self, data, Expand, Kind, LineFrom, Opts};
use diagram_core::{instance, ops, Document, EditError, MasterRef, Owner, ShapeRef, Transaction};
use sheet_io::{csv, Value};
use ui::i18n::{t, tf};
use ui::*;

use crate::commands::{self, *};
use crate::edit_canvas::{self, key_of};
use crate::orgchart_cmds::{self, KINDS};
use crate::stencils::Loaded;
use crate::{edit_doc, Diagrammer};

const ID_MULTI: u32 = 0x7ED0_0000;
const ID_PHOTO: u32 = 0x7ED1_0000;
const ID_EXPORT: u32 = 0x7ED2_0000;

/// the register's state
pub(crate) struct OrgState {
    /// the page's organization chart (orgchart_cmds::chart)
    pub chart: orgchart_cmds::ChartCache,
    // Bild einfügen: the file dialog, its path, the card
    photo_dlg: Shared<i32>,
    photo_path: String,
    photo_card: Option<ShapeRef>,
    // Mehrere Bilder: the cards (not empty: the dialog picks a folder)
    photo_many: Vec<ShapeRef>,
    // Exportieren: the save dialog, its path
    export_dlg: Shared<i32>,
    export_path: String,
    // Mehrere Shapes: the dialog, how many, the kind (an index into KINDS), the marker
    multi: Shared<i32>,
    count: i32,
    kind: i32,
    pending: Option<Pending>,
    // the cards a marker became: selected next pass
    select: Option<Vec<ShapeRef>>,
    /// (JD49) the pictures of Organigramm › Shapes' styles
    pub looks: crate::orgchart_styles::Looks,
}

impl Default for OrgState {
    fn default() -> OrgState {
        OrgState {
            chart: orgchart_cmds::ChartCache::default(),
            photo_dlg: Shared::new(0),
            photo_path: String::new(),
            photo_card: None,
            photo_many: Vec::new(),
            export_dlg: Shared::new(0),
            export_path: String::new(),
            multi: Shared::new(0),
            count: 3,
            kind: 2,
            pending: None,
            select: None,
            looks: crate::orgchart_styles::Looks::default(),
        }
    }
}

// a marker "Multiple" waiting for the dialog
struct Pending {
    marker: ShapeRef,
    /// where it lies, the card under it
    at: [f64; 2],
    over: Option<ShapeRef>,
    /// the stencil it came from (its key in the Shapes panel)
    key: Option<u32>,
    /// dropped alone (its drop may be taken back)
    alone: bool,
    /// the drawing and its version after the drop (seen the first pass after it)
    seen: Option<(u32, u32)>,
}

/// whether the register Organigramm shows
pub(crate) fn has_register(app: &Diagrammer) -> bool {
    orgchart_cmds::chart(app).is_some_and(|c| !c.cards.is_empty()) || crate::templates::has_register(app, "orgchart")
}

// ---------------------------------------------------------------- drops, moves, text

// where new reporting lines come from: the stencil's "Reporting line", else the drawing's, else
// a dynamic connector
fn line_from<'a>(doc: &Document, src: Option<&'a Document>) -> LineFrom<'a> {
    if let Some((d, m)) = src.and_then(|d| orgchart::line_master(d).map(|m| (d, m))) {
        return LineFrom::Stencil(d, m);
    }
    orgchart::line_master(doc).map_or(LineFrom::Plain, LineFrom::Local)
}

// the master of kind `k` in the drawing: the stencil's taken into it, else the drawing's own
fn master_of(tx: &mut Transaction, src: Option<&Document>, k: Kind) -> Result<Option<MasterRef>, EditError> {
    if let Some((d, m)) = src.and_then(|d| data::Masters::of(d).cards.get(&k).map(|&m| (d, m))) {
        return instance::import_master(tx, d, m).map(Some);
    }
    Ok(data::Masters::of(tx.doc()).cards.get(&k).copied())
}

/// (stencils_drop.rs) the last hook of a drop: Ablegen auf Vorgesetzte, the markers
pub(crate) fn dropped(tx: &mut Transaction, eng: &mut Engine, owner: Owner, shape: ShapeRef, src: &Loaded, org: &mut OrgState) -> Result<(), EditError> {
    drop_one(tx, eng, owner, shape, &src.doc, Some(src.key), true, org)
}

/// (autoconn::place_many) the same for each of several shapes dropped together
pub(crate) fn dropped_many(tx: &mut Transaction, eng: &mut Engine, owner: Owner, shapes: &[ShapeRef], srcs: &[(&Document, MasterRef)], org: &mut OrgState) -> Result<(), EditError> {
    for (&s, &(doc, _)) in shapes.iter().zip(srcs) {
        drop_one(tx, eng, owner, s, doc, None, false, org)?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn drop_one(tx: &mut Transaction, eng: &mut Engine, owner: Owner, shape: ShapeRef, src: &Document, key: Option<u32>, alone: bool, org: &mut OrgState) -> Result<(), EditError> {
    let Owner::Page(page) = owner else { return Ok(()) };
    let Some(how) = orgchart::expand_of(tx.doc(), shape) else {
        let line = line_from(tx.doc(), Some(src));
        return orgchart::dropped(tx, eng, owner, shape, line).map(|_| ());
    };
    let at = ops::frame(tx.doc(), shape).centre();
    let over = orgchart::superior_at(tx.doc(), owner, at, &[shape]);
    match how {
        Expand::Three => {
            let (Some(head), Some(member)) = (master_of(tx, Some(src), Kind::Manager)?, master_of(tx, Some(src), Kind::Position)?) else {
                // no cards to make it of: the marker stays as it is
                return Ok(());
            };
            tx.delete_shapes(&[shape])?;
            let line = line_from(tx.doc(), Some(src));
            let made = orgchart::add_team(tx, eng, page, at, over, Some(head), member, 3, line, crate::stencils::lang())?;
            org.select = Some(made);
        }
        Expand::Multiple => {
            org.pending = Some(Pending { marker: shape, at, over, key, alone, seen: None });
        }
    }
    Ok(())
}

/// (edit_canvas.rs, a move) one card released with its middle over another card reports to it;
/// over its own superior its tree is laid out again (a tree of Visio's keeps its places)
pub(crate) fn moved(tx: &mut Transaction, eng: &mut Engine, owner: Owner, shapes: &[ShapeRef], done: bool) -> Result<(), EditError> {
    let (true, [s]) = (done, shapes) else { return Ok(()) };
    let (s, Owner::Page(page)) = (*s, owner) else { return Ok(()) };
    if !orgchart::is_card(tx.doc(), s) {
        return Ok(());
    }
    let at = ops::frame(tx.doc(), s).centre();
    let Some(sup) = orgchart::superior_at(tx.doc(), owner, at, &[s]) else { return Ok(()) };
    let ch = orgchart::chart(tx.doc(), owner);
    if ch.superior.get(&s) == Some(&sup) {
        if orgchart::visio_tree(tx.doc(), &ch, sup) {
            return Ok(());
        }
        let opts = Opts::from_page(tx.doc(), page);
        return orgchart::relayout(tx, eng, owner, &[ch.root_of(sup)], &opts).map(|_| ());
    }
    let line = line_from(tx.doc(), None);
    orgchart::dropped(tx, eng, owner, s, line).map(|_| ())
}

/// (edit_text.rs) the text of a card typed over: its lines into Name and Title, the fields back
pub(crate) fn text_edited(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef) -> Result<(), EditError> {
    orgchart::text_edited(tx, eng, s).map(|_| ())
}

// ---------------------------------------------------------------- the dialogs

/// every pass: a card's menu rows, the cards a marker became, the dialogs
pub(crate) fn dialogs(app: &mut Diagrammer, ui: &mut Ui) {
    orgchart_cmds::menu_rows(app, ui);
    if let Some(made) = app.org.select.take() {
        let keys: Vec<u64> = made.iter().map(|&s| key_of(s)).collect();
        app.se.select(&keys);
        ui.announce(&tf("{} Shapes abgelegt", &[&format!("{}", made.len())]), LIVE_POLITE);
        ui.repass();
    }
    multiple(app, ui);
    photo_dialog(app, ui);
    export_dialog(app, ui);
}

// Mehrere Shapes: how many cards of which kind
fn multiple(app: &mut Diagrammer, ui: &mut Ui) {
    let Some(p) = app.org.pending.as_mut() else { return };
    let Some(o) = app.opened.as_ref() else {
        app.org.pending = None;
        app.org.multi.set(0);
        return;
    };
    match p.seen {
        None => {
            p.seen = Some((o.serial, o.ed.rev));
            app.org.multi.set(1);
            ui.repass();
        }
        // another drawing: the marker is gone with it
        Some((serial, _)) if serial != o.serial => {
            app.org.pending = None;
            app.org.multi.set(0);
            return;
        }
        _ => {}
    }
    let over = p.over.and_then(|s| o.doc.shape(s).map(|_| edit_canvas::shape_label(&o.doc, s)));
    let open = app.org.multi.clone();
    if !ui.dialog_begin(ID_MULTI, t("Mehrere Shapes"), &open) {
        // closed without a button (Esc, the window's close): as Abbrechen
        if open.get() == 0 {
            finish_multiple(app, ui, false);
        }
        return;
    }
    let st = &mut app.org;
    ui.next_size(360, 0);
    ui.box_begin(ID_MULTI + 1, BOX_V, 6);
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    ui.next_size(150, 0);
    ui.text(TS_BODY, t("Anzahl"));
    ui.next_size(90, 0);
    ui.number_box(ID_MULTI + 2, &mut st.count, &Range::new(1, 20, 1, 0));
    ui.box_end();
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    ui.next_size(150, 0);
    ui.text(TS_BODY, t("Positionstyp"));
    let kinds: Vec<&str> = KINDS.iter().map(|k| commands::label(k.1)).collect();
    ui.next_size(180, 0);
    ui.combobox(ID_MULTI + 3, &mut st.kind, &kinds);
    ui.box_end();
    ui.next_size(360, 0);
    let note = match &over {
        Some(name) => tf("Die Shapes werden „{}“ unterstellt.", &[name]),
        None => String::from(t("Die Shapes werden einer neuen Leitung unterstellt.")),
    };
    ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, &note);
    ui.box_end();
    let r = ui.dialog_buttons(Some(t("OK")), None, Some(t("Abbrechen")));
    ui.dialog_end();
    if r == DLG_NONE {
        return;
    }
    finish_multiple(app, ui, r == DLG_PRIMARY);
}

// the dialog Mehrere Shapes closed: OK puts the cards in place of the marker, Abbrechen takes the
// marker away (the drop is taken back when nothing happened since)
fn finish_multiple(app: &mut Diagrammer, ui: &mut Ui, ok: bool) {
    app.org.multi.set(0);
    ui.repass();
    let Some(p) = app.org.pending.take() else { return };
    let Some(page) = app.model.page else { return };
    let n = app.org.count.clamp(1, 20) as usize;
    let k = KINDS.get(app.org.kind.clamp(0, KINDS.len() as i32 - 1) as usize).map_or(Kind::Position, |k| k.0);
    // the masters: the marker's stencil, else the drawing's (master_of), else the built-in ones
    // (JD49: the styles' stencils are read when needed)
    crate::orgchart_styles::load(app, 0);
    let st = &app.stencils;
    let stencil: Option<&Document> = p.key.and_then(|key| st.get(key)).map(|l| &l.doc);
    let fallback: Option<&Document> = orgchart_cmds::builtin(st).map(|l| &l.doc);
    let lang = crate::stencils::lang();
    let Some(o) = app.opened.as_mut() else { return };
    let marker_there = orgchart::expand_of(&o.doc, p.marker) == Some(Expand::Multiple);
    // nothing happened since the drop: take it back, the cards are its one undo step
    let undone = p.alone && marker_there && p.seen.is_some_and(|(_, rev)| rev == o.ed.rev) && edit_doc::undo(o);
    if !ok {
        if marker_there && !undone {
            let _ = edit_doc::edit(o, t("Mehrere Shapes"), true, |tx, _| tx.delete_shapes(&[p.marker]));
        }
        return;
    }
    let over = p.over.filter(|&s| orgchart::is_card(&o.doc, s));
    let r = edit_doc::edit(o, t("Mehrere Shapes"), true, |tx, eng| {
        if !undone && orgchart::expand_of(tx.doc(), p.marker).is_some() {
            tx.delete_shapes(&[p.marker])?;
        }
        let pick = |tx: &mut Transaction, k: Kind| -> Result<Option<MasterRef>, EditError> {
            match master_of(tx, stencil, k)? {
                Some(m) => Ok(Some(m)),
                None => master_of(tx, fallback, k),
            }
        };
        let member = pick(tx, k)?.ok_or(EditError::Invalid)?;
        let head = if over.is_some() { None } else { Some(pick(tx, Kind::Manager)?.ok_or(EditError::Invalid)?) };
        let line = line_from(tx.doc(), stencil.or(fallback));
        orgchart::add_team(tx, eng, page, p.at, over, head, member, n, line, lang)
    });
    match r {
        Ok(made) => {
            let keys: Vec<u64> = made.iter().map(|&s| key_of(s)).collect();
            app.se.select(&keys);
            ui.announce(&tf("{} Shapes abgelegt", &[&format!("{}", made.len())]), LIVE_POLITE);
        }
        Err(e) => app.error = Some((String::from(t("Die Shapes lassen sich nicht ablegen.")), format!("{e:?}"))),
    }
}

/// Bild einfügen: the file dialog for the photo of `card`
pub(crate) fn photo_open(app: &mut Diagrammer, ui: &mut Ui, card: ShapeRef) {
    let st = &mut app.org;
    if st.photo_path.is_empty() {
        // test aid: --picture-dir DIR is where the dialog starts (as Bild aus Datei)
        if let Some(d) = plat::arg_value("--picture-dir") {
            let d = if d.starts_with('/') || d.get(1..2) == Some(":") { d } else { format!("{}/{}", plat::cwd(), d) };
            st.photo_path = format!("{}/", d.trim_end_matches(['/', '\\']));
        }
    }
    st.photo_card = Some(card);
    st.photo_many.clear();
    st.photo_dlg.set(1);
    ui.repass();
}

/// Mehrere Bilder: the folder dialog for `cards` (it starts in the folder of the last picture,
/// in scripts at --picture-dir)
pub(crate) fn photos_open(app: &mut Diagrammer, ui: &mut Ui, cards: Vec<ShapeRef>) {
    if cards.is_empty() {
        return;
    }
    let st = &mut app.org;
    if st.photo_path.is_empty() {
        if let Some(d) = plat::arg_value("--picture-dir") {
            let d = if d.starts_with('/') || d.get(1..2) == Some(":") { d } else { format!("{}/{}", plat::cwd(), d) };
            st.photo_path = format!("{}/", d.trim_end_matches(['/', '\\']));
        }
    }
    // a folder: the picture's folder
    if !st.photo_path.ends_with(['/', '\\']) {
        st.photo_path = st.photo_path.rsplit_once(['/', '\\']).map_or_else(String::new, |(d, _)| format!("{d}/"));
    }
    st.photo_card = None;
    st.photo_many = cards;
    st.photo_dlg.set(1);
    ui.repass();
}

// every pass: the file dialog of Bild einfügen; a chosen picture goes into the card
fn photo_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    let dlg = app.org.photo_dlg.clone();
    if dlg.get() == 0 {
        return;
    }
    // i18n
    let exts = [t("png;jpg;jpeg;gif=Bilder"), t("=Alle Dateien")];
    let many = !app.org.photo_many.is_empty();
    let (flags, exts): (u32, &[&str]) = if many { (FD_FOLDER, &[]) } else { (FD_OPEN, &exts) };
    if ui.filedlg(ID_PHOTO, flags, &dlg, &mut app.org.photo_path, 4096, exts) & EV_ACT == 0 {
        if dlg.get() == 0 {
            app.org.photo_many.clear();
        }
        return;
    }
    let path = ui.filedlg_paths().into_iter().next().unwrap_or_else(|| app.org.photo_path.clone());
    if many {
        let cards = core::mem::take(&mut app.org.photo_many);
        photos_from(app, ui, &path, &cards);
        return;
    }
    let name = String::from(plat::display_name(&path));
    let Some(card) = app.org.photo_card.take() else { return };
    let fail = |app: &mut Diagrammer, why: &str| app.error = Some((tf("„{}“ kann nicht eingefügt werden.", &[&name]), String::from(why)));
    let Some(bytes) = plat::read_file(&path) else {
        fail(app, t("Die Datei lässt sich nicht lesen."));
        return;
    };
    if !ops::probe_picture(&bytes).is_some_and(|i| matches!(i.format, ops::PictureFormat::Png | ops::PictureFormat::Jpeg | ops::PictureFormat::Gif)) {
        fail(app, t("Das Bild hat kein bekanntes Format (PNG, JPEG, GIF)."));
        return;
    }
    let Some(o) = app.opened.as_mut() else { return };
    if !orgchart::is_card(&o.doc, card) {
        return;
    }
    match edit_doc::edit(o, commands::label(ORG_PHOTO_INSERT), true, |tx, eng| orgchart::set_photo(tx, eng, card, &bytes)) {
        Ok(_) => ui.announce(&tf("Bild in „{}“ eingefügt", &[&edit_canvas::shape_label(&o.doc, card)]), LIVE_POLITE),
        Err(e) => fail(app, &format!("{e:?}")),
    }
    ui.repass();
}

// Mehrere Bilder: the pictures of folder `dir` named like the cards (data::photo_for) into them,
// one undo step; how many found is announced, none is a notice
fn photos_from(app: &mut Diagrammer, ui: &mut Ui, dir: &str, cards: &[ShapeRef]) {
    let dir = String::from(dir.trim().trim_end_matches(['/', '\\']));
    let shown = String::from(plat::display_name(&dir));
    let fail = |app: &mut Diagrammer, why: &str| app.error = Some((String::from(t("Die Bilder lassen sich nicht einfügen.")), String::from(why)));
    let mut files = Vec::new();
    let listed = plat::policy::fs_allowed(&dir, plat::policy::FS_READ)
        && plat::dir_list(&dir, &mut |n, is_dir, _| {
            if !is_dir {
                files.push(String::from(n));
            }
        });
    if !listed {
        fail(app, t("Der Ordner ist nicht vorhanden."));
        return;
    }
    files.sort();
    let Some(o) = app.opened.as_mut() else { return };
    // each card's picture, read and known (PNG, JPEG, GIF)
    let mut found: Vec<(ShapeRef, Vec<u8>)> = Vec::new();
    for &c in cards {
        if !orgchart::is_card(&o.doc, c) {
            continue;
        }
        let p = data::Person { name: orgchart::field(&o.doc, c, "Name"), ..Default::default() };
        let Some(i) = data::photo_for(&p, &files) else { continue };
        let Some(bytes) = plat::read_file(&format!("{dir}/{}", files[i])) else { continue };
        if ops::probe_picture(&bytes).is_some_and(|i| matches!(i.format, ops::PictureFormat::Png | ops::PictureFormat::Jpeg | ops::PictureFormat::Gif)) {
            found.push((c, bytes));
        }
    }
    if found.is_empty() {
        fail(app, &tf("In „{}“ ist kein Bild, das wie eine Karte heißt.", &[&shown]));
        ui.repass();
        return;
    }
    let n = found.len();
    match edit_doc::edit(o, commands::label(ORG_PHOTOS), true, |tx, eng| {
        for (c, bytes) in &found {
            orgchart::set_photo(tx, eng, *c, bytes)?;
        }
        Ok(())
    }) {
        Ok(()) => ui.announce(&tf("Bilder in {} von {} Karten eingefügt", &[&format!("{n}"), &format!("{}", cards.len())]), LIVE_POLITE),
        Err(e) => fail(app, &format!("{e:?}")),
    }
    ui.repass();
}

/// Exportieren: the save dialog (the drawing's name and "Organisationsdaten", in the folder of
/// --export-dir in scripts)
pub(crate) fn export_open(app: &mut Diagrammer, ui: &mut Ui) {
    let dir = plat::arg_value("--export-dir").map(|d| format!("{}/", d.trim_end_matches(['/', '\\']))).unwrap_or_default();
    let stem = crate::reports::file_stem(&format!("{} {}", app.drawing_name(), t("Organisationsdaten")));
    app.org.export_path = format!("{dir}{stem}.csv");
    app.org.export_dlg.set(1);
    ui.repass();
}

// every pass: the save dialog of Exportieren; the chosen file is written
fn export_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    let dlg = app.org.export_dlg.clone();
    let was = dlg.get() != 0;
    // i18n
    let exts = [t("csv=CSV-Datei")];
    if ui.filedlg(ID_EXPORT, FD_SAVE, &dlg, &mut app.org.export_path, 4096, &exts) & EV_ACT != 0 {
        let path = ui.filedlg_paths().into_iter().next().unwrap_or_else(|| app.org.export_path.clone());
        let (Some(o), Some(page)) = (app.opened.as_mut(), app.model.page) else { return };
        match write_csv(&o.doc, Owner::Page(page), &path) {
            Ok(msg) => {
                ui.announce(&msg, LIVE_POLITE);
                o.notice = Some((String::from(t("Organisationsdaten exportiert")), msg));
            }
            Err(msg) => app.error = Some((String::from(t("Die Organisationsdaten lassen sich nicht exportieren.")), msg)),
        }
        ui.repass();
    }
    if was && dlg.get() == 0 {
        ui.repass();
    }
}

// a text a spreadsheet would run as a formula, with a leading "'" (a telephone number stays)
fn guarded(s: &str) -> String {
    let phone = |r: &str| !r.is_empty() && r.chars().all(|c| c.is_ascii_digit() || " ()-/.".contains(c));
    let risky = match s.chars().next() {
        Some('=' | '@' | '\t' | '\r') => true,
        Some('+' | '-') => !phone(&s[1..]),
        _ => false,
    };
    if risky { format!("'{s}") } else { String::from(s) }
}

/// the cards of `owner` as a CSV file at `path` (orgchart::data::table) -> the message
pub(crate) fn write_csv(doc: &Document, owner: Owner, path: &str) -> Result<String, String> {
    let name = String::from(plat::display_name(path));
    let (headers, rows) = data::table(doc, owner);
    let mut all: Vec<Vec<Value>> = alloc::vec![headers.into_iter().map(Value::Text).collect()];
    all.extend(rows.iter().map(|r| r.iter().map(|c| Value::Text(guarded(c))).collect()));
    let mut opts = csv::WriteOptions::GERMAN;
    opts.guard_formulas = false;
    let bytes = csv::write(&all, &opts).map_err(|e| tf("„{}“ ließ sich nicht schreiben: {}", &[&name, &e.text()]))?;
    if !plat::write_file(path, &bytes) {
        return Err(tf("„{}“ ließ sich nicht schreiben.", &[&name]));
    }
    Ok(tf("Gespeichert: {} (Zeilen: {})", &[&name, &format!("{}", rows.len())]))
}

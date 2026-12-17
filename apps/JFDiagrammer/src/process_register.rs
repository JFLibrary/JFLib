// process_register -- (JD51, RK-12) the register Verfahrenstechnik (Visio 16 shows it in drawings of
// its P&ID and process flow templates: Komponenten, Einblenden/Ausblenden, Verwalten) on our P&ID
// stencils (JD38, stencils/pid_*) -- own dialogs and panes on diagram_core::tags
//
//   PeState                  the dialogs' fields
//   has_process(app)         the register shows: the drawing's template brought it (User.JFD_
//                            Registers "process"), Visio made the drawing from its P&ID or process
//                            flow template (template::visio_registers), or the page has components
//   owns / available / run / checked / dialogs / dropped   the commands PE_* (commands.rs)
//   P_COMPONENTS, P_CONNECTIONS, components_pane, connections_pane   the two explorers
//
// A component is a shape whose User.msvShapeCategories ends in a kind of KINDS (Vessel, Pump, Heat
// exchanger, Machine, Valve, Fitting, Instrument, Pipe: the categories of the P&ID stencils);
// User.JFD_PEKind names another kind whose format it takes (Kennzeichenformat anwenden, In
// Komponenten umwandeln).  Its tag is the shape data Kennzeichen (Prop.Tag) and its text shows it
// (field::show_data; a pipe's text stays as it is); an instrument with letters and number keeps its two fields and gets the
// number (Prop.Number).  The formats are the document sheet's User.JFD_PETagFormats
// ("Vessel=B ###;Pump=P ###;..."; a kind not named there has its default), the option the
// document sheet's User.JFD_PEAutoTag (1: a dropped component gets the next tag of its kind).
//
// Neu nummerieren: the components of the kinds ticked, in the drawing, on the page or in the
// selection, page by page from the top left (by rows of their pins), get the numbers start, start +
// step ... of their kind.  Kennzeichenformat anwenden / In Komponenten umwandeln: the selected shapes
// take a kind and the next free number of its format.  One undo step each.
//
// Angenommen: tags, formats and the option are our own cells (Visio's P&ID keeps them in its
// add-on); Visio's Shape-Konvertierung from CAD blocks has no counterpart.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::{field, glue, ops, orgchart, structure, tags, CellAddr, Document, EditError, Owner, RowKey, SecKey, ShapeRef, SheetRef, Transaction, Unit, Value};
use ui::i18n::{t, tf};
use ui::*;

use crate::commands::*;
use crate::edit_canvas::{self, key_of};
use crate::{edit_doc, Diagrammer};

const ID_RENUM: u32 = 0x7F20_0000;
const ID_APPLY: u32 = 0x7F21_0000;
const ID_EDIT: u32 = 0x7F22_0000;
const ID_CONV: u32 = 0x7F23_0000;
const ID_OPTS: u32 = 0x7F24_0000;
const ID_PANE_C: u32 = 0x7F25_0000;
const ID_PANE_A: u32 = 0x7F26_0000;

/// the panes Komponenten-Explorer and Anschluss-Explorer (panes.rs lists them, hidden at first)
pub(crate) const P_COMPONENTS: u32 = 44;
pub(crate) const P_CONNECTIONS: u32 = 45;

const FORMATS: &str = "JFD_PETagFormats";
const AUTO: &str = "JFD_PEAutoTag";
const OWN_KIND: &str = "JFD_PEKind";

// the kinds: the last part of the category, the whole category a converted shape gets, the default
// format; their names on the screen below
const KINDS: [(&str, &str, &str); 8] = [
    ("Vessel", "Process;Equipment;Vessel", "B ###"),
    ("Pump", "Process;Equipment;Pump", "P ###"),
    ("Heat exchanger", "Process;Equipment;Heat exchanger", "W ###"),
    ("Machine", "Process;Equipment;Machine", "M ###"),
    ("Valve", "Process;Valve", "V ###"),
    ("Fitting", "Process;Fitting", "A ###"),
    ("Instrument", "Process;Instrument", "###"),
    ("Pipe", "Process;Pipe", "L ###"),
];
// i18n
const KIND_NAMES: [&str; 8] = ["Behälter", "Pumpen", "Wärmeübertrager", "Maschinen", "Ventile", "Armaturen", "Instrumente", "Rohrleitungen"];
// i18n
const SCOPES: [&str; 3] = ["Ganze Zeichnung", "Diese Seite", "Auswahl"];

/// the dialogs' state
#[derive(Default)]
pub(crate) struct PeState {
    // Neu nummerieren
    renum: Shared<i32>,
    r_scope: i32,
    r_kinds: [i32; 8],
    r_start: String,
    r_step: String,
    r_err: String,
    // Kennzeichenformat anwenden
    apply: Shared<i32>,
    a_kind: i32,
    a_shapes: Vec<ShapeRef>,
    a_err: String,
    // Kennzeichenformat bearbeiten
    edit: Shared<i32>,
    e_formats: [String; 8],
    e_err: String,
    // In Komponenten umwandeln
    conv: Shared<i32>,
    c_kind: i32,
    c_shapes: Vec<ShapeRef>,
    c_err: String,
    // Diagrammoptionen
    opts: Shared<i32>,
    o_auto: i32,
}

// ---------------------------------------------------------------- what a component is

fn page_doc(app: &Diagrammer) -> Option<(&Document, Owner)> {
    let page = app.model.page?;
    Some((&app.opened.as_ref()?.doc, Owner::Page(page)))
}

/// the kind of a component (index into KINDS): its own kind, else the last part of its category
fn kind_of(doc: &Document, s: ShapeRef) -> Option<usize> {
    if let Some(k) = structure::user_text(doc, s, OWN_KIND).and_then(|v| KINDS.iter().position(|x| x.0.eq_ignore_ascii_case(v.trim()))) {
        return Some(k);
    }
    let cats = structure::user_text(doc, s, "msvShapeCategories").unwrap_or_default();
    let last = cats.rsplit(';').next().unwrap_or("").trim();
    KINDS.iter().position(|x| x.0.eq_ignore_ascii_case(last)).or_else(|| {
        // a measuring point with letters and number (its master says only "Process")
        (cats.starts_with("Process") && numbered_instrument(doc, s)).then(|| KINDS.iter().position(|x| x.0 == "Instrument")).flatten()
    })
}

/// whether the register Verfahrenstechnik shows
pub(crate) fn has_process(app: &Diagrammer) -> bool {
    crate::templates::has_register(app, "process") || page_doc(app).is_some_and(|(doc, owner)| doc.top_shapes(owner).any(|s| kind_of(doc, s).is_some()))
}

fn doc_user(doc: &Document, name: &str) -> Option<String> {
    doc.user_cells(SheetRef::Document).iter().find(|r| r.name() == Some(name)).and_then(|r| r.text("Value").map(String::from).or_else(|| r.num("Value").map(|n| format!("{n}"))))
}

/// the formats of the drawing: its own where it has them, else the defaults
fn formats(doc: &Document) -> [String; 8] {
    let own = doc_user(doc, FORMATS).unwrap_or_default();
    core::array::from_fn(|k| {
        own.split(';')
            .filter_map(|p| p.split_once('='))
            .find(|(n, _)| n.trim().eq_ignore_ascii_case(KINDS[k].0))
            .map(|(_, f)| String::from(f.trim()))
            .filter(|f| tags::valid(f))
            .unwrap_or_else(|| String::from(KINDS[k].2))
    })
}

fn auto_on(doc: &Document) -> bool {
    doc_user(doc, AUTO).is_some_and(|v| v.trim() == "1")
}

// a shape data value as text
fn prop_text(doc: &Document, s: ShapeRef, name: &str) -> Option<String> {
    let rows = doc.shape_data(SheetRef::Shape(s));
    let r = rows.iter().find(|r| r.name() == Some(name))?;
    r.text("Value").map(String::from).or_else(|| r.num("Value").map(|n| format!("{n}")))
}

fn has_prop(doc: &Document, s: ShapeRef, name: &str) -> bool {
    doc.shape_data(SheetRef::Shape(s)).iter().any(|r| r.name() == Some(name))
}

// an instrument that writes its number into its own field (letters over number)
fn numbered_instrument(doc: &Document, s: ShapeRef) -> bool {
    has_prop(doc, s, "Letters") && has_prop(doc, s, "Number")
}

/// a component's tag as it shows ("" without)
fn tag_of(doc: &Document, s: ShapeRef) -> String {
    if numbered_instrument(doc, s) {
        let l = prop_text(doc, s, "Letters").unwrap_or_default();
        let n = prop_text(doc, s, "Number").unwrap_or_default();
        return if n.is_empty() { String::new() } else { format!("{l} {n}").trim().into() };
    }
    prop_text(doc, s, "Tag").unwrap_or_default()
}

// the number a component has in its format (an instrument: its number field)
fn number_of(doc: &Document, s: ShapeRef, fmt: &str) -> Option<u32> {
    if numbered_instrument(doc, s) {
        return tags::number_of(fmt, &prop_text(doc, s, "Number").unwrap_or_default());
    }
    tags::number_of(fmt, &prop_text(doc, s, "Tag").unwrap_or_default())
}

/// give component `s` the tag of number `n` in format `fmt`: an instrument's number field, else
/// the shape data Kennzeichen shown as its text
fn set_tag(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, fmt: &str, n: u32) -> Result<(), EditError> {
    let tag = tags::format(fmt, n);
    if numbered_instrument(tx.doc(), s) {
        return orgchart::set_field(tx, eng, s, "Number", &tag);
    }
    let sheet = SheetRef::Shape(s);
    let sk = SecKey::one(tx.intern("Property"));
    let rk = RowKey::Named(tx.intern("Tag"));
    if !tx.doc().has_row(sheet, sk, rk) {
        tx.add_row(sheet, sk, Some(rk), None)?;
        let lab = tx.intern(t("Kennzeichen"));
        let lc = tx.intern("Label");
        tx.set_constant(sheet, &CellAddr::row(sk, rk, lc), Value::Text(lab), Some(Unit::Str))?;
    }
    orgchart::set_field(tx, eng, s, "Tag", &tag)?;
    // a pipe keeps its text (a line full of tags would hide the drawing)
    if kind_of(tx.doc(), s).map(|k| KINDS[k].0) != Some("Pipe") {
        field::show_data(tx, eng, s, &["Tag"])?;
    }
    Ok(())
}

// every component of the drawing (all pages) with its kind
fn all_components(doc: &Document) -> Vec<(ShapeRef, usize)> {
    let mut out = Vec::new();
    for p in doc.pages() {
        for s in doc.top_shapes(Owner::Page(p)) {
            if let Some(k) = kind_of(doc, s) {
                out.push((s, k));
            }
        }
    }
    out
}

// the next free number of kind `k`'s format in the drawing (one beyond the highest, from 1)
fn next_free(doc: &Document, k: usize, fmt: &str, skip: &[ShapeRef]) -> u32 {
    all_components(doc).into_iter().filter(|(s, kk)| *kk == k && !skip.contains(s)).filter_map(|(s, _)| number_of(doc, s, fmt)).max().map_or(1, |m| m + 1)
}

// ---------------------------------------------------------------- commands

/// whether `id` is one of the register's commands
pub(crate) fn owns(id: u32) -> bool {
    (PE_RENUMBER..=PE_OPTIONS).contains(&id)
}

fn selected_components(app: &Diagrammer) -> Vec<ShapeRef> {
    let Some((doc, _)) = page_doc(app) else { return Vec::new() };
    edit_canvas::selected(app).into_iter().filter(|&s| kind_of(doc, s).is_some()).collect()
}

/// when a command can run
pub(crate) fn available(app: &Diagrammer, id: u32) -> bool {
    if !owns(id) {
        return true;
    }
    if page_doc(app).is_none() {
        return false;
    }
    match id {
        PE_TAG_APPLY => !selected_components(app).is_empty(),
        PE_CONVERT => !edit_canvas::selected(app).is_empty(),
        _ => true,
    }
}

/// the explorers' check marks
pub(crate) fn components_on(app: &Diagrammer) -> bool {
    app.panes.visible(P_COMPONENTS)
}
pub(crate) fn connections_on(app: &Diagrammer) -> bool {
    app.panes.visible(P_CONNECTIONS)
}

/// run a command of the register
pub(crate) fn run(app: &mut Diagrammer, ui: &mut Ui, id: u32) {
    let Some(doc) = app.opened.as_ref().map(|o| &o.doc) else { return };
    let fmts = formats(doc);
    let auto = auto_on(doc);
    let st = &mut app.pe;
    match id {
        PE_RENUMBER => {
            st.r_scope = 0;
            st.r_kinds = [1; 8];
            st.r_start = String::from("101");
            st.r_step = String::from("1");
            st.r_err.clear();
            st.renum.set(1);
        }
        PE_TAG_APPLY => {
            let sel = selected_components(app);
            let first = app.opened.as_ref().and_then(|o| sel.first().and_then(|&s| kind_of(&o.doc, s))).unwrap_or(0);
            let st = &mut app.pe;
            st.a_kind = first as i32;
            st.a_shapes = sel;
            st.a_err.clear();
            st.apply.set(1);
        }
        PE_TAG_EDIT => {
            st.e_formats = fmts;
            st.e_err.clear();
            st.edit.set(1);
        }
        PE_CONVERT => {
            let sel = edit_canvas::selected(app);
            let st = &mut app.pe;
            st.c_kind = 0;
            st.c_shapes = sel;
            st.c_err.clear();
            st.conv.set(1);
        }
        PE_OPTIONS => {
            st.o_auto = i32::from(auto);
            st.opts.set(1);
        }
        PE_COMPONENTS => app.panes.toggle(P_COMPONENTS),
        PE_CONNECTIONS => app.panes.toggle(P_CONNECTIONS),
        _ => {}
    }
    ui.repass();
}

/// (stencils_drop.rs) the last hook of a drop: with the option on, a component without a tag gets
/// the next tag of its kind
pub(crate) fn dropped(tx: &mut Transaction, eng: &mut Engine, shape: ShapeRef) -> Result<(), EditError> {
    let doc = tx.doc();
    if !auto_on(doc) {
        return Ok(());
    }
    let Some(k) = kind_of(doc, shape) else { return Ok(()) };
    if !tag_of(doc, shape).is_empty() && !numbered_instrument(doc, shape) {
        return Ok(());
    }
    let fmt = formats(doc)[k].clone();
    let n = next_free(doc, k, &fmt, &[shape]);
    set_tag(tx, eng, shape, &fmt, n)
}

// ---------------------------------------------------------------- dialogs

/// every pass: the dialogs
pub(crate) fn dialogs(app: &mut Diagrammer, ui: &mut Ui) {
    renumber_dialog(app, ui);
    apply_dialog(app, ui);
    edit_dialog(app, ui);
    convert_dialog(app, ui);
    options_dialog(app, ui);
}

fn kind_items(fmts: &[String; 8]) -> Vec<String> {
    (0..8).map(|k| format!("{} ({})", t(KIND_NAMES[k]), fmts[k])).collect()
}

fn number(s: &str) -> Option<u32> {
    s.trim().parse::<u32>().ok()
}

// the shapes of a scope, page by page from the top left (rows of their pins, 1 mm on paper apart)
fn scope_shapes(app: &Diagrammer, scope: i32) -> Vec<(ShapeRef, usize)> {
    let Some(o) = app.opened.as_ref() else { return Vec::new() };
    let doc = &o.doc;
    let order = |list: &mut Vec<(ShapeRef, usize)>| {
        list.sort_by(|a, b| {
            let (pa, pb) = (ops::frame(doc, a.0).centre(), ops::frame(doc, b.0).centre());
            let row = |y: f64| -(y * 25.4) as i64;
            (a.0.owner, row(pa[1]), (pa[0] * 1000.0) as i64).cmp(&(b.0.owner, row(pb[1]), (pb[0] * 1000.0) as i64))
        })
    };
    let mut list: Vec<(ShapeRef, usize)> = match scope {
        1 => page_doc(app).map(|(d, owner)| d.top_shapes(owner).filter_map(|s| kind_of(d, s).map(|k| (s, k))).collect()).unwrap_or_default(),
        2 => edit_canvas::selected(app).into_iter().filter_map(|s| kind_of(doc, s).map(|k| (s, k))).collect(),
        _ => all_components(doc),
    };
    // pages in their order, then the rows
    let pages: Vec<diagram_core::PageRef> = doc.pages().collect();
    list.sort_by_key(|(s, _)| match s.owner {
        Owner::Page(p) => pages.iter().position(|&q| q == p).unwrap_or(0),
        Owner::Master(_) => usize::MAX,
    });
    let mut out = Vec::new();
    for p in &pages {
        let mut on: Vec<(ShapeRef, usize)> = list.iter().copied().filter(|(s, _)| s.owner == Owner::Page(*p)).collect();
        order(&mut on);
        out.extend(on);
    }
    out
}

// Neu nummerieren: where, which kinds, from which number in which steps
fn renumber_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    if app.pe.renum.get() == 0 {
        return;
    }
    let open = app.pe.renum.clone();
    if !ui.dialog_begin(ID_RENUM, t("Komponenten neu nummerieren"), &open) {
        return;
    }
    let fmts = app.opened.as_ref().map(|o| formats(&o.doc)).unwrap_or_else(|| core::array::from_fn(|k| String::from(KINDS[k].2)));
    let items = kind_items(&fmts);
    let scopes: Vec<&str> = SCOPES.iter().map(|s| t(s)).collect();
    let st = &mut app.pe;
    ui.next_size(440, 0);
    ui.box_begin(ID_RENUM + 1, BOX_V, 6);
    combo(ui, ID_RENUM + 2, t("Nummerieren in"), &mut st.r_scope, &scopes);
    ui.text(TS_SUBTITLE, t("Komponenten"));
    for k in 0..8 {
        ui.checkbox(ID_RENUM + 10 + k as u32, &items[k], &mut st.r_kinds[k]);
    }
    field_row(ui, ID_RENUM + 3, t("Erste Nummer"), &mut st.r_start);
    field_row(ui, ID_RENUM + 4, t("Schrittweite"), &mut st.r_step);
    error_line(ui, &st.r_err);
    ui.box_end();
    match buttons(ui, &open) {
        Some(true) => {}
        _ => return,
    }
    let (Some(start), Some(step)) = (number(&app.pe.r_start), number(&app.pe.r_step).filter(|&s| s > 0)) else {
        app.pe.renum.set(1);
        app.pe.r_err = String::from(t("Erste Nummer und Schrittweite bitte als ganze Zahlen schreiben, die Schrittweite ab 1."));
        ui.repass();
        return;
    };
    let kinds = app.pe.r_kinds;
    let list: Vec<(ShapeRef, usize)> = scope_shapes(app, app.pe.r_scope).into_iter().filter(|(_, k)| kinds[*k] != 0).collect();
    if list.is_empty() {
        app.pe.renum.set(1);
        app.pe.r_err = String::from(t("Hier gibt es keine Komponenten dieser Arten."));
        ui.repass();
        return;
    }
    let Some(o) = app.opened.as_mut() else { return };
    let r = edit_doc::edit(o, t("Neu nummerieren"), true, |tx, eng| {
        for k in 0..8 {
            let of: Vec<ShapeRef> = list.iter().filter(|(_, kk)| *kk == k).map(|(s, _)| *s).collect();
            for (s, n) in of.iter().zip(tags::numbers(start, step, of.len())) {
                set_tag(tx, eng, *s, &fmts[k], n)?;
            }
        }
        Ok(())
    });
    match r {
        Ok(()) => app.pe.renum.set(0),
        Err(e) => {
            app.pe.renum.set(1);
            app.pe.r_err = tf("Die Komponenten lassen sich nicht nummerieren: {}", &[&format!("{e:?}")]);
        }
    }
    ui.repass();
}

// the selected shapes take kind `k` (own kind when it differs from their category; `convert`: the
// category itself) and the next free numbers of its format
fn take_kind(tx: &mut Transaction, eng: &mut Engine, shapes: &[ShapeRef], k: usize, fmt: &str, convert: bool) -> Result<(), EditError> {
    for &s in shapes {
        let sheet = SheetRef::Shape(s);
        if convert {
            let c = tx.intern(KINDS[k].1);
            tx.set_user(sheet, "msvShapeCategories", Value::Text(c), Some(Unit::Str))?;
        }
        if kind_of(tx.doc(), s) != Some(k) || structure::user_text(tx.doc(), s, OWN_KIND).is_some() {
            let v = tx.intern(KINDS[k].0);
            tx.set_user(sheet, OWN_KIND, Value::Text(v), Some(Unit::Str))?;
        }
        let n = next_free(tx.doc(), k, fmt, &[s]);
        set_tag(tx, eng, s, fmt, n)?;
    }
    Ok(())
}

// Kennzeichenformat anwenden: the selected components take a kind's format and numbers
fn apply_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    if app.pe.apply.get() == 0 {
        return;
    }
    let open = app.pe.apply.clone();
    if !ui.dialog_begin(ID_APPLY, t("Kennzeichenformat anwenden"), &open) {
        return;
    }
    let fmts = app.opened.as_ref().map(|o| formats(&o.doc)).unwrap_or_default();
    let items = kind_items(&fmts);
    let items: Vec<&str> = items.iter().map(String::as_str).collect();
    let st = &mut app.pe;
    ui.next_size(420, 0);
    ui.box_begin(ID_APPLY + 1, BOX_V, 6);
    ui.next_size(420, 0);
    ui.text(TS_BODY | TX_WRAP, t("Die ausgewählten Komponenten bekommen das Format und die nächsten freien Nummern."));
    combo(ui, ID_APPLY + 2, t("Kennzeichenformat"), &mut st.a_kind, &items);
    error_line(ui, &st.a_err);
    ui.box_end();
    match buttons(ui, &open) {
        Some(true) => {}
        _ => return,
    }
    let k = (app.pe.a_kind.max(0) as usize).min(7);
    let shapes = app.pe.a_shapes.clone();
    let fmt = fmts[k].clone();
    let Some(o) = app.opened.as_mut() else { return };
    let r = edit_doc::edit(o, t("Kennzeichenformat anwenden"), true, |tx, eng| take_kind(tx, eng, &shapes, k, &fmt, false));
    match r {
        Ok(()) => app.pe.apply.set(0),
        Err(e) => {
            app.pe.apply.set(1);
            app.pe.a_err = tf("Das Format lässt sich nicht anwenden: {}", &[&format!("{e:?}")]);
        }
    }
    ui.repass();
}

// In Komponenten umwandeln: the selected shapes become components of a kind
fn convert_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    if app.pe.conv.get() == 0 {
        return;
    }
    let open = app.pe.conv.clone();
    if !ui.dialog_begin(ID_CONV, t("In Komponenten umwandeln"), &open) {
        return;
    }
    let fmts = app.opened.as_ref().map(|o| formats(&o.doc)).unwrap_or_default();
    let items = kind_items(&fmts);
    let items: Vec<&str> = items.iter().map(String::as_str).collect();
    let st = &mut app.pe;
    ui.next_size(420, 0);
    ui.box_begin(ID_CONV + 1, BOX_V, 6);
    ui.next_size(420, 0);
    ui.text(TS_BODY | TX_WRAP, t("Die ausgewählten Shapes werden Komponenten dieser Art: sie erscheinen im Komponenten-Explorer und bekommen Kennzeichen."));
    combo(ui, ID_CONV + 2, t("Art"), &mut st.c_kind, &items);
    error_line(ui, &st.c_err);
    ui.box_end();
    match buttons(ui, &open) {
        Some(true) => {}
        _ => return,
    }
    let k = (app.pe.c_kind.max(0) as usize).min(7);
    let shapes = app.pe.c_shapes.clone();
    let fmt = fmts[k].clone();
    let Some(o) = app.opened.as_mut() else { return };
    let r = edit_doc::edit(o, t("In Komponenten umwandeln"), true, |tx, eng| take_kind(tx, eng, &shapes, k, &fmt, true));
    match r {
        Ok(()) => app.pe.conv.set(0),
        Err(e) => {
            app.pe.conv.set(1);
            app.pe.c_err = tf("Die Shapes lassen sich nicht umwandeln: {}", &[&format!("{e:?}")]);
        }
    }
    ui.repass();
}

// Kennzeichenformat bearbeiten: the format of each kind ('#' where the number goes)
fn edit_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    if app.pe.edit.get() == 0 {
        return;
    }
    let open = app.pe.edit.clone();
    if !ui.dialog_begin(ID_EDIT, t("Kennzeichenformat bearbeiten"), &open) {
        return;
    }
    let st = &mut app.pe;
    ui.next_size(440, 0);
    ui.box_begin(ID_EDIT + 1, BOX_V, 6);
    ui.next_size(440, 0);
    ui.text(TS_BODY | TX_WRAP, t("„#“ steht für die Nummer, so viele Zeichen wie Stellen (B ### ergibt B 001). Ohne „#“ folgt die Nummer dem Text."));
    for k in 0..8 {
        field_row(ui, ID_EDIT + 10 + k as u32, t(KIND_NAMES[k]), &mut st.e_formats[k]);
    }
    error_line(ui, &st.e_err);
    ui.box_end();
    match buttons(ui, &open) {
        Some(true) => {}
        _ => return,
    }
    if let Some(k) = (0..8).find(|&k| !tags::valid(&app.pe.e_formats[k])) {
        app.pe.edit.set(1);
        app.pe.e_err = tf("Das Format für {} geht nicht: höchstens eine Folge von #, kein ; = |.", &[t(KIND_NAMES[k])]);
        ui.repass();
        return;
    }
    let text: Vec<String> = (0..8).map(|k| format!("{}={}", KINDS[k].0, app.pe.e_formats[k].trim())).collect();
    let text = text.join(";");
    let Some(o) = app.opened.as_mut() else { return };
    let r = edit_doc::edit(o, t("Kennzeichenformat bearbeiten"), true, |tx, _| {
        let v = tx.intern(&text);
        tx.set_user(SheetRef::Document, FORMATS, Value::Text(v), Some(Unit::Str))
    });
    match r {
        Ok(()) => app.pe.edit.set(0),
        Err(e) => {
            app.pe.edit.set(1);
            app.pe.e_err = tf("Die Formate lassen sich nicht speichern: {}", &[&format!("{e:?}")]);
        }
    }
    ui.repass();
}

// Diagrammoptionen
fn options_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    if app.pe.opts.get() == 0 {
        return;
    }
    let open = app.pe.opts.clone();
    if !ui.dialog_begin(ID_OPTS, t("Diagrammoptionen"), &open) {
        return;
    }
    let st = &mut app.pe;
    ui.next_size(420, 0);
    ui.box_begin(ID_OPTS + 1, BOX_V, 6);
    ui.checkbox(ID_OPTS + 2, t("Abgelegte Komponenten bekommen das nächste Kennzeichen"), &mut st.o_auto);
    ui.next_size(420, 0);
    ui.text(TS_CAPTION | TX_WRAP, t("Armaturen, die auf einer Leitung abgelegt werden, setzen sich in sie ein, wenn die App es beim Ablegen auf Verbindern erlaubt (Optionen)."));
    ui.box_end();
    match buttons(ui, &open) {
        Some(true) => {}
        _ => return,
    }
    let on = app.pe.o_auto != 0;
    let Some(o) = app.opened.as_mut() else { return };
    let _ = edit_doc::edit(o, t("Diagrammoptionen"), true, |tx, _| tx.set_user(SheetRef::Document, AUTO, Value::Num(if on { 1.0 } else { 0.0 }), None));
    app.pe.opts.set(0);
    ui.repass();
}

// ---------------------------------------------------------------- the explorers

fn label(doc: &Document, s: ShapeRef) -> String {
    let tag = tag_of(doc, s);
    let name = doc.master_of(s).and_then(|m| doc.master(m)).and_then(|m| m.header.name.or(m.header.name_u)).map(|n| String::from(doc.str(n))).unwrap_or_else(|| doc.shape(s).map(|x| x.name()).unwrap_or_default());
    if tag.is_empty() {
        name
    } else {
        format!("{tag}  {name}")
    }
}

/// the Komponenten-Explorer's rows on a page: each kind with its components -> (indent, text, shape)
pub(crate) fn component_rows(doc: &Document, owner: Owner) -> Vec<(u8, String, Option<ShapeRef>)> {
    let mut out = Vec::new();
    for (k, name) in KIND_NAMES.iter().enumerate() {
        let mut of: Vec<(String, ShapeRef)> = doc.top_shapes(owner).filter(|&s| kind_of(doc, s) == Some(k)).map(|s| (label(doc, s), s)).collect();
        if of.is_empty() {
            continue;
        }
        of.sort();
        out.push((0, String::from(t(name)), None));
        out.extend(of.into_iter().map(|(l, s)| (1, l, Some(s))));
    }
    out
}

// the shape an end of a pipe is glued to
fn glued_shape(target: &glue::Target) -> Option<ShapeRef> {
    match *target {
        glue::Target::Point { shape, .. } | glue::Target::Shape(shape) => Some(shape),
        glue::Target::None => None,
    }
}

/// the Anschluss-Explorer's rows on a page: each pipe with what its ends are glued to
pub(crate) fn connection_rows(doc: &Document, owner: Owner) -> Vec<(u8, String, Option<ShapeRef>)> {
    let pipe = KINDS.iter().position(|k| k.0 == "Pipe");
    let mut pipes: Vec<(String, ShapeRef)> = doc.top_shapes(owner).filter(|&s| kind_of(doc, s) == pipe && glue::is_one_d(doc, s)).map(|s| (label(doc, s), s)).collect();
    pipes.sort();
    let mut out = Vec::new();
    for (l, p) in pipes {
        out.push((0, l, Some(p)));
        let ends = glue::glued(doc, p);
        for (end, word) in ends.iter().zip([t("von"), t("nach")]) {
            match glued_shape(end) {
                Some(s) => out.push((1, format!("{word}: {}", label(doc, s)), Some(s))),
                None => out.push((1, format!("{word}: {}", t("(offen)")), None)),
            }
        }
    }
    out
}

fn pane_of(app: &mut Diagrammer, ui: &mut Ui, id: u32, rows: fn(&Document, Owner) -> Vec<(u8, String, Option<ShapeRef>)>, empty: (&'static str, &'static str)) {
    ui.next_size(-1, -1);
    ui.box_begin(id, BOX_V | pad(10), 6);
    let Some((doc, owner)) = page_doc(app) else {
        ui.empty_state(crate::icons::JD_PE_COMPONENTS, t("Keine Zeichnung geöffnet"), t("Öffnen Sie ein Fließbild, um seine Komponenten hier zu sehen."));
        ui.box_end();
        return;
    };
    let list = rows(doc, owner);
    if list.is_empty() {
        ui.empty_state(crate::icons::JD_PE_COMPONENTS, t(empty.0), t(empty.1));
        ui.box_end();
        return;
    }
    let one = if app.se.sel.len() == 1 { app.se.sel.iter().next().copied() } else { None };
    let mut sel = one.and_then(|k| list.iter().position(|r| r.2.is_some_and(|s| key_of(s) == k))).map_or(-1, |p| p as i32);
    let before = sel;
    ui.next_size(-1, -1);
    let (first, end) = ui.list_begin(id + 1, &mut sel, list.len() as i32, 26);
    for i in first..end {
        let (indent, text, _) = &list[i as usize];
        let shown = if *indent > 0 { format!("    {text}") } else { text.clone() };
        ui.list_item(i, &shown);
    }
    ui.list_end(&mut sel);
    ui.box_end();
    if sel != before && sel >= 0 {
        if let Some(&(_, _, Some(s))) = list.get(sel as usize) {
            let k = app.page_index();
            crate::cmds_text::show_shape(app, ui, k, Some(s));
        }
    }
}

/// the pane Komponenten-Explorer
pub(crate) fn components_pane(app: &mut Diagrammer, ui: &mut Ui) {
    pane_of(app, ui, ID_PANE_C, component_rows, ("Keine Komponenten", "Behälter, Pumpen, Armaturen, Instrumente und Leitungen der Seite erscheinen hier nach Art, mit ihren Kennzeichen.")); // i18n
}

/// the pane Anschluss-Explorer
pub(crate) fn connections_pane(app: &mut Diagrammer, ui: &mut Ui) {
    pane_of(app, ui, ID_PANE_A, connection_rows, ("Keine Leitungen", "Die Rohrleitungen der Seite erscheinen hier mit den Komponenten an ihren Enden.")); // i18n
}

// ---------------------------------------------------------------- dialog parts

fn combo(ui: &mut Ui, id: u32, label: &str, value: &mut i32, items: &[&str]) {
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    ui.next_size(170, 0);
    ui.text(TS_BODY, label);
    ui.next_size(250, 0);
    ui.combobox(id, value, items);
    ui.box_end();
}

fn field_row(ui: &mut Ui, id: u32, label: &str, value: &mut String) {
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    ui.next_size(170, 0);
    ui.text(TS_BODY, label);
    ui.next_size(250, 0);
    ui.textbox(id, None, value, 60);
    ui.box_end();
}

fn error_line(ui: &mut Ui, e: &str) {
    if !e.is_empty() {
        ui.next_size(420, 0);
        ui.text(TS_BODY | TX_WRAP, e);
    }
}

// the buttons: None while open, Some(true) OK, Some(false) cancelled (closed)
fn buttons(ui: &mut Ui, open: &Shared<i32>) -> Option<bool> {
    let r = ui.dialog_buttons(Some(t("OK")), None, Some(t("Abbrechen")));
    ui.dialog_end();
    if r == DLG_NONE {
        return None;
    }
    if r != DLG_PRIMARY {
        open.set(0);
        ui.repass();
        return Some(false);
    }
    Some(true)
}

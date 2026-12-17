// props -- (JD50, MS-09, MS-11) the dialog Master-Eigenschaften, and Neues Master-Shape
//
//   open(app, ui)              the target's master (ops::target): name, QuickInfo and keywords in
//                              the current language, the universal name (shown), icon size, name
//                              alignment, match by name, icon made from the shape, hidden, and
//                              whether the master is a pattern (type, behaviour, scaled)
//   open_new(app, ui, key)     the same for a new master of stencil `key` (OK makes it: an empty
//                              master as the stencil tool writes them; its shapes come with
//                              Master-Shape bearbeiten)
//   dialog(app, ui)            every pass; OK writes everything as one step (own::set_master_props)
//                              into the stencil, the drawing (one undo step) or the master window's
//                              copy
//
// Pattern types and their behaviours are Visio's PatternFlags (diagram_io::stencil PF_*): a line
// pattern bent along the line, tiled, stretched or tiled with the line itself; a line end along the
// line or upright; a fill pattern tiled, centred or stretched; scaled means drawn at the master's
// own size (without it the pattern follows the line weight).  The patterns of a drawing show at the
// end of the lists of Linie formatieren and Füllung formatieren (format_cells.rs).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::{SheetRef, Unit, Value};
use diagram_io::stencil::{self as own, MasterProps};
use ui::i18n::t;
use ui::*;

use super::ops::{self, Target};
use crate::stencils::{self, Origin};
use crate::{edit_doc, Diagrammer};

const ID: u32 = 0x7A52_0000;

/// the dialog's state
pub(crate) struct Props {
    pub open: Shared<i32>,
    target: Option<Target>,
    /// a new master for this stencil
    new_in: Option<u32>,
    p: MasterProps,
    /// the pattern's type (0 shape, 1 line pattern, 2 line end, 3 fill pattern), its behaviour,
    /// scaled (0) or not (1)
    kind: i32,
    mode: i32,
    unscaled: i32,
    /// 2: the name box takes the keyboard next pass, 1: then its text is selected
    focus: u8,
}

impl Default for Props {
    fn default() -> Props {
        Props { open: Shared::new(0), target: None, new_in: None, p: MasterProps::default(), kind: 0, mode: 0, unscaled: 0, focus: 0 }
    }
}

// the behaviours of each pattern type: (label, flag bits)
// i18n
const LINE_MODES: [(&str, u32); 4] = [("Entlang der Linie biegen", own::PF_LP_DEFORM), ("Kacheln", own::PF_LP_TILE), ("Strecken", own::PF_LP_STRETCH), ("Kacheln mit der Linie", own::PF_LP_ANNOTATE)];
// i18n
const END_MODES: [(&str, u32); 2] = [("An der Linie ausrichten", 0), ("Aufrecht", own::PF_LE_UPRIGHT)];
// i18n
const FILL_MODES: [(&str, u32); 3] = [("Kacheln", 0), ("Zentriert", own::PF_FP_CENTER), ("Gestreckt", own::PF_FP_STRETCH)];

fn modes(kind: i32) -> &'static [(&'static str, u32)] {
    match kind {
        1 => &LINE_MODES,
        2 => &END_MODES,
        3 => &FILL_MODES,
        _ => &[],
    }
}

// PatternFlags -> (type, behaviour, unscaled)
fn split(flags: u32) -> (i32, i32, i32) {
    let (kind, mask, scale) = if flags & own::PF_LINE_PATTERN != 0 {
        (1, 0x30, own::PF_LP_SCALE)
    } else if flags & own::PF_LINE_END != 0 {
        (2, own::PF_LE_UPRIGHT, own::PF_LE_SCALE)
    } else if flags & own::PF_FILL_PATTERN != 0 {
        (3, own::PF_FP_CENTER | own::PF_FP_STRETCH, own::PF_FP_SCALE)
    } else {
        return (0, 0, 0);
    };
    let mode = modes(kind).iter().position(|m| m.1 == flags & mask).unwrap_or(0) as i32;
    (kind, mode, (flags & scale == 0) as i32)
}

// (type, behaviour, unscaled) -> PatternFlags
fn join(kind: i32, mode: i32, unscaled: i32) -> u32 {
    let (bit, scale) = match kind {
        1 => (own::PF_LINE_PATTERN, own::PF_LP_SCALE),
        2 => (own::PF_LINE_END, own::PF_LE_SCALE),
        3 => (own::PF_FILL_PATTERN, own::PF_FP_SCALE),
        _ => return 0,
    };
    let m = modes(kind).get(mode.max(0) as usize).map_or(0, |m| m.1);
    bit | m | if unscaled == 0 { scale } else { 0 }
}

/// Master-Eigenschaften for the commands' master (the master window's, the explorer's)
pub(crate) fn open(app: &mut Diagrammer, ui: &mut Ui) {
    if let Some(t) = ops::target(app) {
        open_for(app, ui, t);
    }
}

/// Master-Eigenschaften for this master
pub(crate) fn open_for(app: &mut Diagrammer, ui: &mut Ui, target: Target) {
    let Some(doc) = ops::doc_of(app, target) else { return };
    let m = match target {
        Target::Stencil(_, m) | Target::Drawing(m) | Target::Window(m) => m,
    };
    if doc.master(m).is_none() {
        return;
    }
    let p = MasterProps::of(doc, m, stencils::lang());
    let (kind, mode, unscaled) = split(p.pattern);
    app.more.masters.props = Props { open: Shared::new(1), target: Some(target), new_in: None, p, kind, mode, unscaled, focus: 2 };
    ui.repass();
}

/// Neues Master-Shape: the dialog for a new master of the stencil the title's commands act on
pub(crate) fn open_new(app: &mut Diagrammer, ui: &mut Ui) {
    let Some(key) = crate::stencils_panel::target_stencil(app) else { return };
    if !app.stencils.get(key).is_some_and(|l| l.editable) {
        return;
    }
    let n = app.stencils.get(key).map_or(0, |l| l.entries.len()) + 1;
    let name = format!("{}.{n}", t("Master"));
    let p = MasterProps { name: name.clone(), name_u: name, icon_size: 1, align: 2, icon_update: true, ..MasterProps::default() };
    app.more.masters.props = Props { open: Shared::new(1), target: None, new_in: Some(key), p, kind: 0, mode: 0, unscaled: 0, focus: 2 };
    ui.repass();
}

/// the dialog (every pass)
pub(crate) fn dialog(app: &mut Diagrammer, ui: &mut Ui) {
    let open = app.more.masters.props.open.clone();
    let title = if app.more.masters.props.new_in.is_some() { crate::commands::label(crate::commands::STENCIL_NEW_MASTER) } else { t("Master-Eigenschaften") };
    if !ui.dialog_begin(ID, title, &open) {
        return;
    }
    let w = 360;
    let d = &mut app.more.masters.props;
    let label = |ui: &mut Ui, s: &str| {
        ui.next_size(w, 0);
        ui.text(TS_BODY, s);
    };
    label(ui, t("Name"));
    ui.next_size(w, 0);
    ui.textbox(ID + 1, None, &mut d.p.name, 256);
    match d.focus {
        2 => {
            ui.focus(ID + 1);
            d.focus = 1;
        }
        1 if ui.focused() == ID + 1 => {
            let n = d.p.name.len();
            ui.textbox_select(ID + 1, &d.p.name, 0, n);
            d.focus = 0;
        }
        _ => {}
    }
    if d.new_in.is_none() {
        ui.next_size(w, 0);
        ui.text(TS_CAPTION | TX_SECONDARY, &format!("{}: {}", t("Universeller Name"), d.p.name_u));
    }
    label(ui, t("QuickInfo"));
    ui.next_size(w, 0);
    ui.textbox(ID + 2, None, &mut d.p.prompt, 1024);
    label(ui, t("Suchbegriffe"));
    ui.next_size(w, 0);
    ui.textbox(ID + 3, None, &mut d.p.keywords, 1024);
    label(ui, t("Symbolgröße"));
    let sizes = [t("Normal (32 × 32)"), t("Hoch (32 × 64)"), t("Breit (64 × 32)"), t("Doppelt (64 × 64)")];
    let mut size = d.p.icon_size.clamp(1, 4) as i32 - 1;
    ui.next_size(w, 0);
    ui.combobox(ID + 4, &mut size, &sizes);
    d.p.icon_size = (size + 1).clamp(1, 4) as u8;
    label(ui, t("Name ausrichten"));
    let mut align = d.p.align.clamp(1, 3) as i32;
    ui.box_begin(0, BOX_H, 12);
    ui.radio(ID + 5, t("Links"), &mut align, 1);
    ui.radio(ID + 6, t("Zentriert"), &mut align, 2);
    ui.radio(ID + 7, t("Rechts"), &mut align, 3);
    ui.box_end();
    d.p.align = align as u8;
    ui.spacer(6);
    ui.next_size(w, 0);
    ui.text(TS_SUBTITLE, t("Verhalten"));
    let mut v = d.p.match_by_name as i32;
    ui.checkbox(ID + 8, t("Beim Ablegen über den Namen abgleichen"), &mut v);
    d.p.match_by_name = v != 0;
    let mut v = d.p.icon_update as i32;
    ui.checkbox(ID + 9, t("Symbol automatisch aus dem Shape erzeugen"), &mut v);
    d.p.icon_update = v != 0;
    let mut v = d.p.hidden as i32;
    ui.checkbox(ID + 10, t("Ausgeblendet (nicht in der Seitenleiste)"), &mut v);
    d.p.hidden = v != 0;
    ui.spacer(6);
    ui.next_size(w, 0);
    ui.text(TS_SUBTITLE, t("Muster"));
    label(ui, t("Typ"));
    let kinds = [t("Shape (kein Muster)"), t("Linienmuster"), t("Linienende"), t("Füllmuster")];
    let before = d.kind;
    ui.next_size(w, 0);
    ui.combobox(ID + 11, &mut d.kind, &kinds);
    if d.kind != before {
        d.mode = 0;
    }
    if d.kind != 0 {
        label(ui, t("Verhalten|Muster"));
        let names: Vec<&str> = modes(d.kind).iter().map(|m| crate::tc(m.0)).collect();
        ui.next_size(w, 0);
        ui.combobox(ID + 12, &mut d.mode, &names);
        ui.box_begin(0, BOX_H, 12);
        ui.radio(ID + 13, t("Skaliert"), &mut d.unscaled, 0);
        ui.radio(ID + 14, t("Nicht skaliert"), &mut d.unscaled, 1);
        ui.box_end();
    }
    d.p.pattern = join(d.kind, d.mode, d.unscaled);
    let empty = d.p.name.trim().is_empty();
    if empty {
        ui.next_size(w, 0);
        ui.text(TS_CAPTION | TX_WRAP, t("Der Master braucht einen Namen."));
    }
    let r = ui.dialog_buttons(Some(t("OK")), None, Some(t("Abbrechen")));
    ui.dialog_end();
    if r == DLG_PRIMARY && !empty {
        apply(app, ui);
    }
    if r != DLG_NONE {
        open.set((r == DLG_PRIMARY && empty) as i32);
        ui.repass();
    }
}

// the properties into the master (or a new master)
fn apply(app: &mut Diagrammer, ui: &mut Ui) {
    let lang = stencils::lang();
    let mut p = app.more.masters.props.p.clone();
    p.name = String::from(p.name.trim());
    if let Some(key) = app.more.masters.props.new_in {
        new_master(app, ui, key, &p, lang);
        return;
    }
    let Some(target) = app.more.masters.props.target else { return };
    match target {
        Target::Stencil(key, m) => {
            {
                let Some(l) = app.stencils.get_mut(key) else { return };
                let mut tx = l.doc.transaction(t("Master-Eigenschaften"));
                if own::set_master_props(&mut tx, m, &p, lang).is_ok() {
                    tx.commit();
                    l.rebuild_entries();
                    l.dirty = true;
                }
            }
            stencils::save_favorites(app, ui, key);
        }
        Target::Drawing(m) | Target::Window(m) => {
            let Some(o) = app.opened.as_mut() else { return };
            let _ = edit_doc::edit(o, t("Master-Eigenschaften"), true, |tx, _| own::set_master_props(tx, m, &p, lang));
        }
    }
    ui.repass();
}

// a new, empty master of stencil `key` (the document stencil: of the drawing)
fn new_master(app: &mut Diagrammer, ui: &mut Ui, key: u32, p: &MasterProps, lang: usize) {
    let document = app.stencils.get(key).is_some_and(|l| l.origin == Origin::Document);
    let metric = stencils::measure(app) == diagram_io::vsdx::Measure::Metric;
    let make = |tx: &mut diagram_core::Transaction| -> Result<(), diagram_core::EditError> {
        // a universal name of its own in the document
        let mut name_u = p.name.clone();
        let mut n = 1;
        while tx.doc().master_by_name_u(&name_u).is_some() {
            n += 1;
            name_u = format!("{}.{n}", p.name);
        }
        let m = tx.add_master(&p.name, &name_u)?;
        // the master page: 1 x 1 inch until shapes come (Master-Shape bearbeiten)
        for cell in ["PageWidth", "PageHeight"] {
            let a = tx.single(cell);
            let (v, u) = if metric { (25.0, Unit::Millimeters) } else { (1.0, Unit::Inches) };
            tx.set_length(SheetRef::Master(m), &a, v, u)?;
        }
        own::finish_master(tx, m, ops::ids())?;
        own::set_master_props(tx, m, p, lang)?;
        // the five languages: the name typed for each (finish wrote the master's first name)
        let five = diagram_core::instance::join_fields(&[p.name.as_str(); 5]);
        let v = tx.intern(&five);
        tx.set_user(SheetRef::Master(m), diagram_core::instance::JFD_NAME, Value::Text(v), Some(Unit::Str))
    };
    if document {
        if super::window::is_open(app) {
            return;
        }
        let Some(o) = app.opened.as_mut() else { return };
        let _ = edit_doc::edit(o, t("Neues Master-Shape"), true, |tx, _| make(tx));
    } else {
        {
            let Some(l) = app.stencils.get_mut(key) else { return };
            let mut tx = l.doc.transaction(t("Neues Master-Shape"));
            if make(&mut tx).is_ok() {
                tx.commit();
                l.rebuild_entries();
                l.dirty = true;
            }
        }
        stencils::save_favorites(app, ui, key);
    }
    ui.repass();
}

/// (MS-11) a row of Shape formatieren: the drawing's pattern masters of kind `bit` (1 line pattern,
/// 2 line end, 4 fill pattern) for cell `cell`, after "(keins)"; a choice writes USE("NameU"), "(keins)"
/// the cell's plain value `plain` again; no row when the drawing has no such master
pub(crate) fn pattern_row(app: &mut Diagrammer, ui: &mut Ui, id: u32, name: &str, cell: &'static str, bit: u32, plain: &str) {
    use crate::format_cells::{self as fc, F};
    let Some(o) = app.opened.as_ref() else { return };
    let doc = &o.doc;
    let list: Vec<(String, String)> = doc
        .masters()
        .filter_map(|m| {
            let p = MasterProps::of(doc, m, stencils::lang());
            (p.pattern & bit != 0).then(|| (p.name_u.clone(), p.name.clone()))
        })
        .collect();
    if list.is_empty() {
        return;
    }
    // the first selected shape's formula: USE("x")
    let cur = fc::selection(app).first().and_then(|&s| {
        let k = doc.sym(cell)?;
        match doc.resolve(SheetRef::Shape(s), &diagram_core::CellAddr::single(k)).formula() {
            diagram_core::Formula::Expr(f) if doc.str(f).trim_start().to_ascii_uppercase().starts_with("USE(") => Some(diagram_core::structure::master_name(doc.str(f))),
            _ => None,
        }
    });
    let mut sel = cur.and_then(|c| list.iter().position(|x| x.0 == c)).map_or(0, |k| k as i32 + 1);
    let before = sel;
    let mut labels: Vec<&str> = alloc::vec![t("(keins)")];
    labels.extend(list.iter().map(|x| x.1.as_str()));
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    ui.next_size(110, 0);
    ui.text(TS_BODY, name);
    ui.next_size(-1, 0);
    ui.combobox(id, &mut sel, &labels);
    ui.box_end();
    if sel != before && sel >= 0 {
        let f = match sel {
            0 => String::from(plain),
            k => format!("USE(\"{}\")", list[k as usize - 1].0.replace('"', "\"\"")),
        };
        fc::set(app, ui, name, &[(F::Cell(cell), f)]);
    }
}

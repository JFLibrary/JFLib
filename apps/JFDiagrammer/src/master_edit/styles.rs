// styles -- (JD50, MS-08) Formatvorlagen: define one, assign one (asking which parts), Format des
// Masters verwenden
//
//   define(app, ui, style)    Formatvorlage definieren: a new style or one of the drawing's
//                             (the Zeichnungsexplorer's row): name, Basiert auf, Enthält (Text,
//                             Linie, Füllung: Visio's EnableTextProps / EnableLineProps /
//                             EnableFillProps), and "Formatierung des gewählten Shapes übernehmen":
//                             the selected shape's own line, fill and text block cells of the
//                             included parts go into the style; Löschen for a style nothing uses
//   assign(app, ui)           Formatvorlage… (Shape › Formatieren): one style for all three parts
//                             or for one of them (the question), "Lokale Formatierung beibehalten":
//                             off, the shapes' own cells of those parts go, so the style shows
//   use_master_format(app, ui)   Format des Masters verwenden: the selected shapes' own format
//                             cells (line, fill, text) and own styles go; an instance shows its
//                             master's again
//
// The paste rule (a style of the same name in the target wins) is the documents' copier's: styles
// are matched by NameU (instance::import_master, ops::paste between documents).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::{CellAddr, Category, Document, ShapeRef, SheetRef, StyleRef, StyleRefs, Value};
use ui::i18n::t;
use ui::*;

use crate::{edit_canvas, edit_doc, Diagrammer};

const ID: u32 = 0x7A54_0000;

/// the dialogs' state
pub(crate) struct Styles {
    def: Shared<i32>,
    /// the style being changed (None: a new one), the name typed, Basiert auf (0: none, else the
    /// index + 1 into the drawing's styles), Enthält, take the selection's formatting
    def_style: Option<StyleRef>,
    def_name: String,
    def_based: i32,
    def_parts: [i32; 3],
    def_take: i32,
    asg: Shared<i32>,
    /// the style (an index into the drawing's styles), the parts (0 all, 1 text, 2 line, 3 fill),
    /// keep the shapes' own formatting
    asg_style: i32,
    asg_parts: i32,
    asg_keep: i32,
}

impl Default for Styles {
    fn default() -> Styles {
        Styles { def: Shared::new(0), def_style: None, def_name: String::new(), def_based: 0, def_parts: [1; 3], def_take: 0, asg: Shared::new(0), asg_style: 0, asg_parts: 0, asg_keep: 1 }
    }
}

// the drawing's styles that can be chosen (No Style left out): (handle, shown name)
fn styles(doc: &Document) -> Vec<(StyleRef, String)> {
    doc.styles()
        .filter_map(|s| {
            let st = doc.style(s)?;
            if st.header.id == 0 {
                return None;
            }
            let n = st.header.name.or(st.header.name_u).map(|x| String::from(doc.str(x))).unwrap_or_else(|| format!("Style.{}", st.header.id));
            Some((s, n))
        })
        .collect()
}

const ENABLE: [&str; 3] = ["EnableTextProps", "EnableLineProps", "EnableFillProps"];
const CATS: [Category; 3] = [Category::Text, Category::Line, Category::Fill];

/// Formatvorlage definieren (style: the one to change; None: a new one)
pub(crate) fn define(app: &mut Diagrammer, ui: &mut Ui, style: Option<StyleRef>) {
    let Some(o) = app.opened.as_ref() else { return };
    let doc = &o.doc;
    let list = styles(doc);
    let s = &mut app.more.masters.styles;
    s.def_style = style;
    s.def_take = 0;
    match style.and_then(|r| doc.style(r).map(|x| (r, x))) {
        Some((_, st)) => {
            s.def_name = st.header.name.or(st.header.name_u).map(|x| String::from(doc.str(x))).unwrap_or_default();
            s.def_based = st.header.based_on.line.and_then(|id| list.iter().position(|(r, _)| doc.style(*r).is_some_and(|x| x.header.id == id))).map_or(0, |i| i as i32 + 1);
            for (k, e) in ENABLE.iter().enumerate() {
                let v = doc.sym(e).and_then(|c| doc.sheet(SheetRef::Style(style.unwrap_or(list[0].0))).and_then(|sh| sh.cell(c))).and_then(|c| match c.value {
                    Value::Num(n) => Some(n),
                    _ => None,
                });
                s.def_parts[k] = v.map_or(1, |n| (n != 0.0) as i32);
            }
        }
        None => {
            let mut n = 1;
            loop {
                let name = format!("{}{n}", t("Formatvorlage"));
                if doc.style_by_name_u(&name).is_none() {
                    s.def_name = name;
                    break;
                }
                n += 1;
            }
            s.def_based = list.iter().position(|(r, _)| doc.style(*r).and_then(|x| x.header.name_u).is_some_and(|u| doc.str(u) == "Normal")).map_or(0, |i| i as i32 + 1);
            s.def_parts = [1; 3];
        }
    }
    s.def.set(1);
    ui.repass();
}

/// Formatvorlage… for the selected shapes
pub(crate) fn assign(app: &mut Diagrammer, ui: &mut Ui) {
    let sel = edit_canvas::selected(app);
    let Some(o) = app.opened.as_ref() else { return };
    let Some(&first) = sel.first() else { return };
    let list = styles(&o.doc);
    let cur = o.doc.shape(first).and_then(|s| s.header().styles.fill);
    let s = &mut app.more.masters.styles;
    s.asg_style = cur.and_then(|id| list.iter().position(|(r, _)| o.doc.style(*r).is_some_and(|x| x.header.id == id))).unwrap_or(0) as i32;
    s.asg_parts = 0;
    s.asg_keep = 1;
    s.asg.set(1);
    ui.repass();
}

// the shape's own cells of category `cat`: single cells, and the rows of Character, Paragraph,
// Tabs for text
fn own_cells(doc: &Document, s: ShapeRef, cat: Category) -> Vec<CellAddr> {
    let mut out = Vec::new();
    let Some(sh) = doc.sheet(SheetRef::Shape(s)) else { return out };
    for c in &sh.cells {
        if Category::of(None, doc.str(c.name)) == Some(cat) {
            out.push(CellAddr::single(c.name));
        }
    }
    for sec in &sh.sections {
        if Category::of_section(doc.str(sec.name)) != Some(cat) {
            continue;
        }
        let sk = diagram_core::SecKey { name: sec.name, index: sec.index };
        for r in &sec.rows {
            for c in &r.cells {
                out.push(CellAddr::row(sk, r.key, c.name));
            }
        }
    }
    out
}

/// Format des Masters verwenden: the selection's own format cells and styles go
pub(crate) fn use_master_format(app: &mut Diagrammer, ui: &mut Ui) {
    let sel = edit_canvas::selected(app);
    let Some(o) = app.opened.as_mut() else { return };
    let _ = edit_doc::edit(o, crate::commands::label(crate::commands::USE_MASTER_FORMAT), true, |tx, eng| {
        let mut sheets = Vec::new();
        for &s in &sel {
            for cat in CATS {
                for a in own_cells(tx.doc(), s, cat) {
                    tx.inherit_cell(SheetRef::Shape(s), &a)?;
                }
            }
            // an instance takes its master shape's styles again
            if tx.doc().master_shape_of(s).is_some() {
                tx.set_shape_styles(s, StyleRefs::default())?;
            }
            sheets.push(SheetRef::Shape(s));
        }
        eng.recalc(tx, &sheets)?;
        Ok(())
    });
    ui.repass();
}

/// once a pass: the two dialogs
pub(crate) fn dialogs(app: &mut Diagrammer, ui: &mut Ui) {
    define_dialog(app, ui);
    assign_dialog(app, ui);
}

fn define_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    let open = app.more.masters.styles.def.clone();
    if !ui.dialog_begin(ID, crate::commands::label(crate::commands::STYLE_DEFINE), &open) {
        return;
    }
    let w = 340;
    let list: Vec<(StyleRef, String)> = app.opened.as_ref().map(|o| styles(&o.doc)).unwrap_or_default();
    let selected = !app.se.sel.is_empty();
    let s = &mut app.more.masters.styles;
    ui.next_size(w, 0);
    ui.text(TS_BODY, t("Name"));
    ui.next_size(w, 0);
    ui.textbox(ID + 1, None, &mut s.def_name, 256);
    ui.next_size(w, 0);
    ui.text(TS_BODY, t("Basiert auf"));
    let mut names: Vec<&str> = alloc::vec![t("Kein Stil")];
    names.extend(list.iter().map(|x| x.1.as_str()));
    ui.next_size(w, 0);
    ui.combobox(ID + 2, &mut s.def_based, &names);
    ui.next_size(w, 0);
    ui.text(TS_SUBTITLE, t("Enthält"));
    ui.box_begin(0, BOX_H, 12);
    ui.checkbox(ID + 3, t("Text"), &mut s.def_parts[0]);
    ui.checkbox(ID + 4, t("Linie|Format"), &mut s.def_parts[1]);
    ui.checkbox(ID + 5, t("Füllung"), &mut s.def_parts[2]);
    ui.box_end();
    if selected {
        ui.checkbox(ID + 6, t("Formatierung des gewählten Shapes übernehmen"), &mut s.def_take);
    }
    let in_use = s.def_style.and_then(|r| app.opened.as_ref().and_then(|o| o.doc.style(r).map(|x| o.doc.style_in_use(x.header.id))));
    let s = &mut app.more.masters.styles;
    if s.def_style.is_some() && in_use == Some(false) && ui.button(ID + 7, t("Löschen")) & EV_ACT != 0 {
        let style = s.def_style;
        open.set(0);
        if let (Some(r), Some(o)) = (style, app.opened.as_mut()) {
            let _ = edit_doc::edit(o, t("Formatvorlage löschen"), true, |tx, _| tx.delete_style(r));
        }
        ui.dialog_end();
        ui.repass();
        return;
    }
    let s = &app.more.masters.styles;
    let name = String::from(s.def_name.trim());
    let clash = app.opened.as_ref().and_then(|o| o.doc.style_by_name_u(&name)).is_some_and(|r| Some(r) != s.def_style);
    let problem = if name.is_empty() {
        Some(t("Die Formatvorlage braucht einen Namen."))
    } else if clash {
        Some(t("Eine andere Formatvorlage hat diesen Namen schon."))
    } else {
        None
    };
    if let Some(p) = problem {
        ui.next_size(w, 0);
        ui.text(TS_CAPTION | TX_WRAP, p);
    }
    let r = ui.dialog_buttons(Some(t("OK")), None, Some(t("Abbrechen")));
    ui.dialog_end();
    if r == DLG_PRIMARY && problem.is_none() {
        define_apply(app, &list, &name);
    }
    if r != DLG_NONE {
        open.set((r == DLG_PRIMARY && problem.is_some()) as i32);
        ui.repass();
    }
}

// the defined style into the drawing (one undo step)
fn define_apply(app: &mut Diagrammer, list: &[(StyleRef, String)], name: &str) {
    let s = &app.more.masters.styles;
    let (style, based, parts, take) = (s.def_style, s.def_based, s.def_parts, s.def_take != 0);
    let from = if take { edit_canvas::selected(app).first().copied() } else { None };
    let Some(o) = app.opened.as_mut() else { return };
    let based_id = (based > 0).then(|| list.get(based as usize - 1)).flatten().and_then(|(r, _)| o.doc.style(*r).map(|x| x.header.id));
    let label = crate::commands::label(crate::commands::STYLE_DEFINE);
    let _ = edit_doc::edit(o, label, true, |tx, eng| {
        let refs = based_id.map_or(StyleRefs::default(), StyleRefs::all);
        let r = match style {
            Some(r) => {
                tx.rename_style(r, name, name)?;
                if tx.doc().style(r).and_then(|x| x.header.based_on.line) != based_id {
                    tx.set_based_on(r, refs)?;
                }
                r
            }
            None => tx.add_style(name, name, refs)?,
        };
        let sheet = SheetRef::Style(r);
        for (k, e) in ENABLE.iter().enumerate() {
            let a = tx.single(e);
            tx.set_constant(sheet, &a, Value::Num(parts[k] as f64), None)?;
        }
        // the selected shape's own single cells of the included parts (as values)
        if let Some(shape) = from {
            for (k, cat) in CATS.iter().enumerate() {
                if parts[k] == 0 {
                    continue;
                }
                for a in own_cells(tx.doc(), shape, *cat).into_iter().filter(|a| a.section.is_none()) {
                    let res = tx.doc().resolve(SheetRef::Shape(shape), &a);
                    let (v, u) = (res.value(), res.unit());
                    let v = match v {
                        Value::Text(sym) => {
                            let text = String::from(tx.doc().str(sym));
                            Value::Text(tx.intern(&text))
                        }
                        v => v,
                    };
                    tx.set_constant(sheet, &a, v, u)?;
                }
            }
        }
        eng.recalc(tx, &[sheet])?;
        Ok(())
    });
}

fn assign_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    let open = app.more.masters.styles.asg.clone();
    if !ui.dialog_begin(ID + 0x10, t("Formatvorlage"), &open) {
        return;
    }
    let w = 320;
    let list: Vec<(StyleRef, String)> = app.opened.as_ref().map(|o| styles(&o.doc)).unwrap_or_default();
    let s = &mut app.more.masters.styles;
    let names: Vec<&str> = list.iter().map(|x| x.1.as_str()).collect();
    ui.next_size(w, 0);
    ui.text(TS_BODY, t("Formatvorlage"));
    ui.next_size(w, 0);
    ui.combobox(ID + 0x11, &mut s.asg_style, &names);
    ui.next_size(w, 0);
    ui.text(TS_BODY, t("Zuweisen für"));
    ui.radio(ID + 0x12, t("Alle Teile (Text, Linie, Füllung)"), &mut s.asg_parts, 0);
    ui.radio(ID + 0x13, t("Nur Text"), &mut s.asg_parts, 1);
    ui.radio(ID + 0x14, t("Nur Linie"), &mut s.asg_parts, 2);
    ui.radio(ID + 0x15, t("Nur Füllung"), &mut s.asg_parts, 3);
    ui.checkbox(ID + 0x16, t("Lokale Formatierung beibehalten"), &mut s.asg_keep);
    let r = ui.dialog_buttons(Some(t("OK")), None, Some(t("Abbrechen")));
    ui.dialog_end();
    if r == DLG_PRIMARY {
        assign_apply(app, &list);
    }
    if r != DLG_NONE {
        open.set(0);
        ui.repass();
    }
}

// the style onto the selection (one undo step)
fn assign_apply(app: &mut Diagrammer, list: &[(StyleRef, String)]) {
    let s = &app.more.masters.styles;
    let (k, parts, keep) = (s.asg_style.max(0) as usize, s.asg_parts, s.asg_keep != 0);
    let sel = edit_canvas::selected(app);
    let Some(o) = app.opened.as_mut() else { return };
    let Some(id) = list.get(k).and_then(|(r, _)| o.doc.style(*r).map(|x| x.header.id)) else { return };
    let cats: Vec<Category> = match parts {
        1 => alloc::vec![Category::Text],
        2 => alloc::vec![Category::Line],
        3 => alloc::vec![Category::Fill],
        _ => CATS.to_vec(),
    };
    let _ = edit_doc::edit(o, t("Formatvorlage zuweisen"), true, |tx, eng| {
        let mut sheets = Vec::new();
        for &s in &sel {
            let Some(mut refs) = tx.doc().shape(s).map(|x| x.header().styles) else { continue };
            for &c in &cats {
                match c {
                    Category::Text => refs.text = Some(id),
                    Category::Line => refs.line = Some(id),
                    Category::Fill => refs.fill = Some(id),
                }
                if !keep {
                    for a in own_cells(tx.doc(), s, c) {
                        tx.inherit_cell(SheetRef::Shape(s), &a)?;
                    }
                }
            }
            tx.set_shape_styles(s, refs)?;
            sheets.push(SheetRef::Shape(s));
        }
        eng.recalc(tx, &sheets)?;
        Ok(())
    });
}

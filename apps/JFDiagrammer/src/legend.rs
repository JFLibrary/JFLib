// legend -- (JD13, SH-151) the legend of a network plan counts the devices of its page
//
//   refresh(tx, eng, owner)          every legend on `owner` (a shape with User.JFD_Legend)
//                                    gets its text anew: its own name as the heading, then per
//                                    kind of device "3 × Router", sorted by name; its height
//                                    follows the lines
//
// A device is a shape with User.visLegendShape (Visio's mark for what its legend counts; the
// network masters have it through stencils/net_common/asset.inc and location.inc), its kind the
// name it was dropped with without Visio's ".ID".  structures.rs calls refresh after a drop, a
// paste and a delete, in the same undo step; moving changes no count.
//
//   lists(tx, eng, owner)            (JD38) every list of the process engineering stencils on
//                                    `owner` (User.JFD_List "Valve", "Instrument", "Equipment",
//                                    "Pipe"; stencils/pid_annotations) gets its text anew: its own
//                                    name as the heading, then a line "tag – name" per shape of that
//                                    kind (a token of User.msvShapeCategories), sorted by tag, the
//                                    shapes without a tag last; its height follows the lines.
//                                    refresh calls it, and structures::changed after a text edit
//                                    (a tag typed)

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::{Engine, Input};
use diagram_core::{dock, CellAddr, Document, EditError, Owner, ShapeRef, SheetRef, Text, Transaction, Unit};

// a User cell's number (None: the shape has no such cell)
fn user_num(doc: &Document, s: ShapeRef, name: &str) -> Option<f64> {
    let row = doc.sym(name)?;
    let sec = doc.sym("User")?;
    let val = doc.sym("Value")?;
    doc.resolve(SheetRef::Shape(s), &CellAddr::row(diagram_core::SecKey::one(sec), diagram_core::RowKey::Named(row), val)).num()
}

// a shape's name without Visio's ".ID" ("Router.12" -> "Router")
fn kind_of(doc: &Document, s: ShapeRef) -> String {
    let name = doc.shape(s).and_then(|x| x.header().name.or(x.header().name_u)).map(|n| String::from(doc.str(n))).unwrap_or_default();
    match name.rsplit_once('.') {
        Some((base, id)) if !base.is_empty() && !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()) => String::from(base),
        _ => name,
    }
}

/// every legend on `owner` lists the devices there anew, and (JD38) every process list
pub(crate) fn refresh(tx: &mut Transaction, eng: &mut Engine, owner: Owner) -> Result<(), EditError> {
    legends(tx, eng, owner)?;
    lists(tx, eng, owner)
}

fn legends(tx: &mut Transaction, eng: &mut Engine, owner: Owner) -> Result<(), EditError> {
    let (legends, counts) = {
        let doc = tx.doc();
        let shapes: Vec<ShapeRef> = doc.all_shapes(owner).collect();
        let legends: Vec<ShapeRef> = shapes.iter().copied().filter(|&s| user_num(doc, s, "JFD_Legend").is_some_and(|v| v != 0.0)).collect();
        if legends.is_empty() {
            return Ok(());
        }
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for &s in &shapes {
            if legends.contains(&s) || user_num(doc, s, "visLegendShape").is_none_or(|v| v == 0.0) {
                continue;
            }
            *counts.entry(kind_of(doc, s)).or_insert(0) += 1;
        }
        (legends, counts)
    };
    for l in legends {
        let mut text = kind_of(tx.doc(), l);
        for (name, n) in &counts {
            text.push_str(&format!("\n{n} × {name}"));
        }
        let now = tx.doc().shape(l).and_then(|x| x.text()).map(|t| t.chars()).unwrap_or_default();
        if now.trim_end_matches('\n') != text {
            tx.set_text(l, Some(Text::plain(&text)))?;
        }
        fit(tx, eng, owner, l, counts.len() + 1);
    }
    Ok(())
}

// the height of a legend or list with `lines` lines of 8 pt text: on paper the margins 2 mm above
// and below, a line 1.2 x 8 pt (the top edge stays)
fn fit(tx: &mut Transaction, eng: &mut Engine, owner: Owner, l: ShapeRef, lines: usize) {
    let line = 8.0 * 1.2 / 72.0 * 25.4;
    let h = dock::reach(tx.doc(), owner, (4.0 + line * lines as f64 + 0.5) / 25.4);
    let num = |tx: &mut Transaction, n: &str| {
        let a = CellAddr::single(tx.intern(n));
        (a, tx.doc().resolve(SheetRef::Shape(l), &a).num().unwrap_or(0.0))
    };
    let (ha, old) = num(tx, "Height");
    let (pa, pin) = num(tx, "PinY");
    if (old - h).abs() > 1e-9 {
        let _ = eng.user_set(tx, SheetRef::Shape(l), &ha, Input::Length(h * 25.4, Unit::Millimeters));
        let _ = eng.user_set(tx, SheetRef::Shape(l), &pa, Input::Length((pin - (h - old) * 0.5) * 25.4, Unit::Millimeters));
    }
}

// a User cell's text (None: the shape has no such cell)
fn user_text(doc: &Document, s: ShapeRef, name: &str) -> Option<String> {
    let row = doc.sym(name)?;
    let sec = doc.sym("User")?;
    let val = doc.sym("Value")?;
    let r = doc.resolve(SheetRef::Shape(s), &CellAddr::row(diagram_core::SecKey::one(sec), diagram_core::RowKey::Named(row), val));
    match r.value() {
        diagram_core::Value::Text(t) => Some(String::from(doc.str(t))),
        _ => None,
    }
}

/// (JD38) every process list on `owner` lists the shapes of its kind anew (see the head)
pub(crate) fn lists(tx: &mut Transaction, eng: &mut Engine, owner: Owner) -> Result<(), EditError> {
    let plan: Vec<(ShapeRef, String, usize)> = {
        let doc = tx.doc();
        let shapes: Vec<ShapeRef> = doc.top_shapes(owner).collect();
        let lists: Vec<(ShapeRef, String)> = shapes.iter().filter_map(|&s| user_text(doc, s, "JFD_List").filter(|k| !k.is_empty()).map(|k| (s, k))).collect();
        if lists.is_empty() {
            return Ok(());
        }
        let mut plan = Vec::new();
        for (l, kind) in lists {
            let mut tagged: Vec<(String, String)> = Vec::new();
            let mut plain: Vec<String> = Vec::new();
            for &s in &shapes {
                if s == l {
                    continue;
                }
                let cats = user_text(doc, s, "msvShapeCategories").unwrap_or_default();
                if !cats.split(';').any(|c| c.trim() == kind) {
                    continue;
                }
                let tag: String = diagram_core::field::plain(doc, s).split(['\n', '\r', '\u{2028}']).map(str::trim).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
                let name = kind_of(doc, s);
                if tag.is_empty() {
                    plain.push(name);
                } else {
                    tagged.push((tag, name));
                }
            }
            tagged.sort();
            plain.sort();
            let mut text = kind_of(doc, l);
            for (tag, name) in &tagged {
                text.push_str(&format!("\n{tag} – {name}"));
            }
            for name in &plain {
                text.push_str(&format!("\n{name}"));
            }
            let n = tagged.len() + plain.len() + 1;
            plan.push((l, text, n));
        }
        plan
    };
    for (l, text, n) in plan {
        let now = tx.doc().shape(l).and_then(|x| x.text()).map(|t| t.chars()).unwrap_or_default();
        if now.trim_end_matches('\n') != text {
            tx.set_text(l, Some(Text::plain(&text)))?;
        }
        fit(tx, eng, owner, l, n);
    }
    Ok(())
}

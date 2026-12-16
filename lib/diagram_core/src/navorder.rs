// navorder -- (JD22) the reading order of a page's shapes: the order a screen reader and the
// Navigation pane go through them (AB-07, ZF-18), kept as Visio keeps it.  The only place that knows
// the order: the Navigation pane, the canvas' Tab key and screen reader records and the
// accessibility check (a11y::check) all ask here
//
//   order(doc, owner) -> Vec<ShapeRef>     the top-level shapes in reading order
//   listed(doc, owner) -> Vec<ShapeRef>    the same shapes in z-order
//   value(doc, shape) -> Option<f64>       the shape's User.visNavOrder (with inheritance)
//   set_value(tx, shape, n)                the row as Visio writes it
//   number(tx, owner) -> usize             (JD20, RU-03) 1000, 2000 ... in the order they have now
//                                          (equal and missing numbers get theirs) -> how many
//                                          shapes changed
//   move_to(tx, owner, shape, to)          the shape to place `to` of the reading order
//   set_order(tx, owner, &shapes)          the whole order at once (each shape that moves gets
//                                          its number the way move_to gives it)
//
// Visio's way (belegt: Visio's own drawings of the local corpus): every top-level shape of a page
// whose order was changed has a User row visNavOrder, a number without unit and formula
// (<Cell N='Value' V='1000'/>), its Prompt empty and "No Formula"
// (<Cell N='Prompt' V='' F='No Formula'/>); subshapes have none.  The numbers are the shapes'
// places in z-order times 1000 (the 11th shape 11000) until a shape is moved: it then gets the
// whole-number middle of its new neighbours (between 625 and 750: 687, before 1000: 500).
// The order is the numbers ascending.
//
// Annahmen (not seen in Visio's files): a shape without the row counts with its place in z-order
// times 1000, so a page without any row reads in z-order and a new shape comes last; a move
// writes the rows of the shapes that lack one first (all shapes then have one, as in Visio's
// files); a shape moved to the end gets the last number plus 1000; when two neighbours leave no
// whole number between them, every shape is numbered anew in steps of 1000; equal numbers keep
// z-order.  Guides are left out (they are no content).  Subshapes have no place of their own: they
// read with their group (ui's SeModel::reading).

use alloc::vec::Vec;

use crate::cell::Value;
use crate::document::{Document, Owner, ShapeRef, SheetRef};
use crate::edit::{EditError, Transaction};
use crate::names;
use crate::shape::ShapeKind;
use crate::sheet::{CellAddr, RowKey, SecKey};

/// the User row Visio keeps the reading order in
pub const ROW: &str = "visNavOrder";
/// the step between two shapes' numbers
const STEP: f64 = 1000.0;

/// a shape's User.visNavOrder (None: it has none, or it is no number)
pub fn value(doc: &Document, shape: ShapeRef) -> Option<f64> {
    let row = doc.sym(ROW)?;
    let a = CellAddr::row(SecKey::one(names::USER), RowKey::Named(row), names::VALUE);
    // (a number kept as a string counts too)
    let n = match doc.resolve(SheetRef::Shape(shape), &a).value() {
        Value::Num(x) => Some(x),
        Value::Text(s) => doc.str(s).trim().parse::<f64>().ok(),
        Value::Absent => None,
    };
    n.filter(|v| v.is_finite())
}

/// the top-level shapes that have a place in the reading order (no guides, none deleted), in z-order
pub fn listed(doc: &Document, owner: Owner) -> Vec<ShapeRef> {
    doc.top_shapes(owner)
        .filter(|&s| doc.shape(s).is_some_and(|x| !x.is_deleted() && !matches!(x.header().kind, ShapeKind::Guide | ShapeKind::Unspecified)))
        .collect()
}

// the shapes with the number they count with (their own, else their place times STEP) and
// whether it is their own, in reading order
fn numbered(doc: &Document, owner: Owner) -> Vec<(ShapeRef, f64, bool)> {
    let mut v: Vec<(usize, ShapeRef, f64, bool)> = listed(doc, owner)
        .into_iter()
        .enumerate()
        .map(|(k, s)| match value(doc, s) {
            Some(n) => (k, s, n, true),
            None => (k, s, (k + 1) as f64 * STEP, false),
        })
        .collect();
    v.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(core::cmp::Ordering::Equal).then(a.0.cmp(&b.0)));
    v.into_iter().map(|(_, s, n, own)| (s, n, own)).collect()
}

/// the top-level shapes of a page (or master) in reading order
pub fn order(doc: &Document, owner: Owner) -> Vec<ShapeRef> {
    numbered(doc, owner).into_iter().map(|x| x.0).collect()
}

/// write a shape's number as Visio does: the row's Value as a plain number, its Prompt empty
pub fn set_value(tx: &mut Transaction, shape: ShapeRef, n: f64) -> Result<(), EditError> {
    let sheet = SheetRef::Shape(shape);
    tx.set_user(sheet, ROW, Value::Num(n), None)?;
    let row = tx.intern(ROW);
    let empty = tx.intern("");
    let prompt = CellAddr::row(SecKey::one(names::USER), RowKey::Named(row), names::PROMPT);
    let now = tx.doc().resolve(sheet, &prompt);
    if now.exists() && now.value() == Value::Text(empty) {
        return Ok(());
    }
    tx.set_no_formula(sheet, &prompt, Value::Text(empty), None)
}

// every shape of `list` that has no number of its own gets the one it counts with
fn fix(tx: &mut Transaction, list: &[(ShapeRef, f64, bool)]) -> Result<(), EditError> {
    for &(s, n, own) in list {
        if !own {
            set_value(tx, s, n)?;
        }
    }
    Ok(())
}

// floor without libm (the numbers are far below 2^52)
fn floor(v: f64) -> f64 {
    let t = v as i64 as f64;
    if t > v { t - 1.0 } else { t }
}

/// move a top-level shape to place `to` (0: first) of the reading order; the rows it writes
/// are part of the caller's transaction (one undo step)
pub fn move_to(tx: &mut Transaction, owner: Owner, shape: ShapeRef, to: usize) -> Result<(), EditError> {
    tx.atomic(|tx| {
        let mut list = numbered(tx.doc(), owner);
        let from = list.iter().position(|x| x.0 == shape).ok_or(EditError::NoShape)?;
        let to = to.min(list.len() - 1);
        if from == to {
            return Ok(());
        }
        fix(tx, &list)?;
        let item = list.remove(from);
        list.insert(to, (item.0, item.1, true));
        let prev = if to > 0 { Some(list[to - 1].1) } else { None };
        let next = list.get(to + 1).map(|x| x.1);
        let n = match (prev, next) {
            (Some(p), None) => floor(p) + STEP,
            (p, Some(q)) => {
                let p = p.unwrap_or(0.0);
                let m = floor((p + q) / 2.0);
                if m > p && m < q {
                    m
                } else {
                    // no whole number left between them: all anew
                    for (k, x) in list.iter().enumerate() {
                        let n = (k + 1) as f64 * STEP;
                        if x.1 != n || x.0 == shape {
                            set_value(tx, x.0, n)?;
                        }
                    }
                    return Ok(());
                }
            }
            (None, None) => STEP,
        };
        set_value(tx, shape, n)
    })
}

/// number the top-level shapes 1000, 2000 ... in their reading order -> how many changed
pub fn number(tx: &mut Transaction, owner: Owner) -> Result<usize, EditError> {
    let list = order(tx.doc(), owner);
    tx.atomic(|tx| {
        let mut n = 0;
        for (k, &s) in list.iter().enumerate() {
            let want = (k + 1) as f64 * STEP;
            if value(tx.doc(), s) != Some(want) {
                set_value(tx, s, want)?;
                n += 1;
            }
        }
        Ok(n)
    })
}

/// give the top-level shapes the reading order `shapes` (shapes of the page not named keep
/// their order after the named ones): the shapes are moved one after another, front to back
pub fn set_order(tx: &mut Transaction, owner: Owner, shapes: &[ShapeRef]) -> Result<(), EditError> {
    tx.atomic(|tx| {
        for (k, &s) in shapes.iter().enumerate() {
            let now = order(tx.doc(), owner);
            match now.iter().position(|&x| x == s) {
                Some(p) if p != k => move_to(tx, owner, s, k)?,
                Some(_) => {}
                None => return Err(EditError::NoShape),
            }
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cell::Formula;
    use crate::document::DocKind;

    // a page with n rectangles
    fn page(n: usize) -> (Document, Owner, Vec<ShapeRef>) {
        let mut doc = Document::new(DocKind::Drawing);
        let mut tx = doc.transaction("Seite");
        let p = tx.add_page("Seite-1", "Page-1", false, None).unwrap();
        let owner = Owner::Page(p);
        let shapes: Vec<ShapeRef> = (0..n).map(|_| tx.add_shape(owner, None, ShapeKind::Shape).unwrap()).collect();
        tx.commit();
        (doc, owner, shapes)
    }

    fn nums(doc: &Document, shapes: &[ShapeRef]) -> Vec<Option<f64>> {
        shapes.iter().map(|&s| value(doc, s)).collect()
    }

    #[test]
    fn z_order_without_rows() {
        let (doc, owner, s) = page(3);
        assert_eq!(order(&doc, owner), s);
        assert_eq!(nums(&doc, &s), [None, None, None]);
    }

    #[test]
    fn move_writes_visio_numbers() {
        let (mut doc, owner, s) = page(4);
        // the third to the front: all get their numbers, it gets half the first's
        let mut tx = doc.transaction("Lesereihenfolge");
        move_to(&mut tx, owner, s[2], 0).unwrap();
        assert!(tx.commit().is_some());
        assert_eq!(nums(&doc, &s), [Some(1000.0), Some(2000.0), Some(500.0), Some(4000.0)]);
        assert_eq!(order(&doc, owner), [s[2], s[0], s[1], s[3]]);
        // between 500 and 1000: 750; then between 750 and 1000: 875 (whole numbers, floor)
        let mut tx = doc.transaction("Lesereihenfolge");
        move_to(&mut tx, owner, s[3], 1).unwrap();
        tx.commit();
        assert_eq!(value(&doc, s[3]), Some(750.0));
        let mut tx = doc.transaction("Lesereihenfolge");
        move_to(&mut tx, owner, s[1], 2).unwrap();
        tx.commit();
        assert_eq!(value(&doc, s[1]), Some(875.0));
        assert_eq!(order(&doc, owner), [s[2], s[3], s[1], s[0]]);
        // between 625 and 750 Visio wrote 687: the floor of the middle
        assert_eq!(floor((625.0 + 750.0) / 2.0), 687.0);
        // to the end: the last number plus 1000
        let mut tx = doc.transaction("Lesereihenfolge");
        move_to(&mut tx, owner, s[2], 3).unwrap();
        tx.commit();
        assert_eq!(value(&doc, s[2]), Some(2000.0));
        assert_eq!(order(&doc, owner), [s[3], s[1], s[0], s[2]]);
    }

    #[test]
    fn cells_as_visio_writes_them() {
        let (mut doc, owner, s) = page(2);
        let mut tx = doc.transaction("Lesereihenfolge");
        move_to(&mut tx, owner, s[1], 0).unwrap();
        tx.commit();
        let sheet = doc.sheet(SheetRef::Shape(s[1])).unwrap();
        let user = sheet.sections.iter().find(|x| x.name == names::USER).unwrap();
        let row = &user.rows[0];
        assert_eq!(row.key, RowKey::Named(doc.sym(ROW).unwrap()));
        let v = row.cells.iter().find(|c| c.name == names::VALUE).unwrap();
        assert_eq!((v.value, v.formula, v.unit), (Value::Num(500.0), Formula::Absent, None));
        let p = row.cells.iter().find(|c| c.name == names::PROMPT).unwrap();
        assert_eq!(p.formula, Formula::NoFormula);
        assert_eq!(p.value.text().map(|t| doc.str(t)), Some(""));
    }

    #[test]
    fn renumbers_without_room_and_undoes() {
        let (mut doc, owner, s) = page(3);
        let mut tx = doc.transaction("a");
        tx.set_user(SheetRef::Shape(s[0]), ROW, Value::Num(1.0), None).unwrap();
        tx.set_user(SheetRef::Shape(s[1]), ROW, Value::Num(2.0), None).unwrap();
        tx.set_user(SheetRef::Shape(s[2]), ROW, Value::Num(3.0), None).unwrap();
        tx.commit();
        let mut tx = doc.transaction("Lesereihenfolge");
        move_to(&mut tx, owner, s[2], 1).unwrap();
        let mut change = tx.commit().unwrap();
        assert_eq!(order(&doc, owner), [s[0], s[2], s[1]]);
        assert_eq!(nums(&doc, &s), [Some(1000.0), Some(3000.0), Some(2000.0)]);
        assert!(change.undo(&mut doc));
        assert_eq!(nums(&doc, &s), [Some(1.0), Some(2.0), Some(3.0)]);
    }

    // what the panes and the accessibility check must agree on: missing and equal numbers
    #[test]
    fn missing_equal_and_text_numbers() {
        let (mut doc, owner, s) = page(4);
        // the last has a number, the others count with their place: 1000, 2000, 3000
        let mut tx = doc.transaction("a");
        set_value(&mut tx, s[3], 1500.0).unwrap();
        tx.commit();
        assert_eq!(order(&doc, owner), [s[0], s[3], s[1], s[2]]);
        // equal numbers keep z-order; a number kept as text counts
        let mut tx = doc.transaction("b");
        set_value(&mut tx, s[0], 2000.0).unwrap();
        tx.set_user(SheetRef::Shape(s[3]), ROW, Value::Absent, None).ok();
        let t = tx.intern(" 500 ");
        tx.set_user(SheetRef::Shape(s[3]), ROW, Value::Text(t), None).unwrap();
        tx.commit();
        assert_eq!(value(&doc, s[3]), Some(500.0));
        assert_eq!(order(&doc, owner), [s[3], s[0], s[1], s[2]]);
        // numbered: the same order, every shape with its own number; a second time nothing to do
        let mut tx = doc.transaction("c");
        assert_eq!(number(&mut tx, owner).unwrap(), 3); // (s[0] has its 2000)
        tx.commit();
        assert_eq!(order(&doc, owner), [s[3], s[0], s[1], s[2]]);
        assert_eq!(nums(&doc, &[s[3], s[0], s[1], s[2]]), [Some(1000.0), Some(2000.0), Some(3000.0), Some(4000.0)]);
        let mut tx = doc.transaction("d");
        assert_eq!(number(&mut tx, owner).unwrap(), 0);
    }

    #[test]
    fn whole_order_and_guides() {
        let (mut doc, owner, s) = page(4);
        let mut tx = doc.transaction("g");
        let g = tx.add_shape(owner, None, ShapeKind::Guide).unwrap();
        tx.commit();
        assert!(!order(&doc, owner).contains(&g));
        let want = [s[3], s[1], s[0], s[2]];
        let mut tx = doc.transaction("Lesereihenfolge");
        set_order(&mut tx, owner, &want).unwrap();
        tx.commit();
        assert_eq!(order(&doc, owner), want);
        assert_eq!(value(&doc, g), None);
    }
}

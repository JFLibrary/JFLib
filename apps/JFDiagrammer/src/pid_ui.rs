// pid_ui -- (JD38) the process engineering shapes in the app (stencils/pid_*, make_pid.py)
//
//   text_edited(tx, eng, s)   (edit_text.rs) an instrument typed over: its text shows Prop.Letters
//                             over Prop.Number in two fields; typed over, the first line goes into
//                             Letters, the other lines into Number, and the fields come back, so
//                             the shape data and the drawing stay the same thing
//
// Valves that sit in pipes are diagram_core::autoconn's (insert_inline, User.JFD_InLine); the lists
// of the page are legend.rs (lists).

use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::{field, ops, orgchart, EditError, SecKey, ShapeRef, SheetRef, TextItem, Transaction};

/// an instrument whose text was typed over: its lines into Letters and Number, the fields back
pub(crate) fn text_edited(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef) -> Result<(), EditError> {
    let (letters, number) = {
        let doc = tx.doc();
        let rows = doc.shape_data(SheetRef::Shape(s));
        let has = |n: &str| rows.iter().any(|r| r.name().is_some_and(|x| x == n));
        // an instrument of the stencils: shape data Letters and Number, two field rows
        let fields = doc.sym("Field").map_or(0, |f| doc.section_rows(SheetRef::Shape(s), SecKey::one(f)).len());
        if !has("Letters") || !has("Number") || fields < 2 {
            return Ok(());
        }
        let Some(text) = doc.shape(s).and_then(|x| x.text().cloned()) else { return Ok(()) };
        if text.items.iter().any(|i| matches!(i, TextItem::Field(_))) {
            return Ok(());
        }
        let plain: String = text.items.iter().filter_map(|i| if let TextItem::Chars(c) = i { Some(&**c) } else { None }).collect();
        let mut lines = plain.split(['\n', '\r', '\u{2028}']).map(str::trim).filter(|l| !l.is_empty());
        let letters = String::from(lines.next().unwrap_or(""));
        let rest: Vec<&str> = lines.collect();
        (letters, rest.join(" "))
    };
    orgchart::set_field(tx, eng, s, "Letters", &letters)?;
    orgchart::set_field(tx, eng, s, "Number", &number)?;
    ops::set_text(tx, eng, s, field::marked("{fld 0}\n{fld 1}"))?;
    Ok(())
}

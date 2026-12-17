// software_ui -- (JD42) the software stencils in the app (stencils/sw_*, make_software.py)
//
//   text_edited(tx, eng, s)   (edit_text.rs) a shape whose text shows shape data as fields
//                             (User.JFD_TextProps names the rows in the order of the fields: the
//                             data flow processes "Number;Name", the bands of a Gane-Sarson process
//                             "Number", a store "Name") typed over: the lines go back into the shape
//                             data -- two rows: the first line the number, the others the name; one
//                             line alone is the name -- and the fields come back, so the shape data
//                             and the drawing stay the same thing.  A part of a group (the band of a
//                             Gane-Sarson process) writes into the group's rows.

use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::{field, ops, orgchart, structure, EditError, ShapeRef, SheetRef, TextItem, Transaction};

/// the user cell that names the shape data a text shows as fields
pub(crate) const TEXT_PROPS: &str = "JFD_TextProps";

/// a shape with User.JFD_TextProps whose text was typed over: its lines into the shape data, the
/// fields back -> whether it did
pub(crate) fn text_edited(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef) -> Result<bool, EditError> {
    let (props, target, plain) = {
        let doc = tx.doc();
        let Some(list) = structure::user_text(doc, s, TEXT_PROPS) else { return Ok(false) };
        let props: Vec<String> = list.split(';').map(str::trim).filter(|p| !p.is_empty()).map(String::from).collect();
        if props.is_empty() || props.len() > 2 {
            return Ok(false);
        }
        // the rows are the shape's own or, for a part, its group's
        let has = |x: ShapeRef| {
            let rows = doc.shape_data(SheetRef::Shape(x));
            props.iter().all(|p| rows.iter().any(|r| r.name().is_some_and(|n| n == p.as_str())))
        };
        let target = if has(s) {
            s
        } else {
            match doc.shape(s).and_then(|x| x.parent()) {
                Some(g) if has(g) => g,
                _ => return Ok(false),
            }
        };
        let Some(text) = doc.shape(s).and_then(|x| x.text().cloned()) else { return Ok(false) };
        if text.items.iter().any(|i| matches!(i, TextItem::Field(_))) {
            return Ok(false);
        }
        let plain: String = text.items.iter().filter_map(|i| if let TextItem::Chars(c) = i { Some(&**c) } else { None }).collect();
        (props, target, plain)
    };
    let lines: Vec<&str> = plain.split(['\n', '\r', '\u{2028}']).map(str::trim).filter(|l| !l.is_empty()).collect();
    if props.len() == 1 {
        orgchart::set_field(tx, eng, target, &props[0], &lines.join(" "))?;
        ops::set_text(tx, eng, s, field::marked("{fld 0}"))?;
    } else {
        if lines.len() >= 2 {
            orgchart::set_field(tx, eng, target, &props[0], lines[0])?;
            orgchart::set_field(tx, eng, target, &props[1], &lines[1..].join(" "))?;
        } else {
            orgchart::set_field(tx, eng, target, &props[1], lines.first().copied().unwrap_or(""))?;
        }
        ops::set_text(tx, eng, s, field::marked("{fld 0}\n{fld 1}"))?;
    }
    Ok(true)
}

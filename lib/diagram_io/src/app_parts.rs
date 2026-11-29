// app_parts -- parts an app keeps in a package of the VSDX family beside the model: the app
// chooses their names, content type and relationship type, the main part names them
//
//   is_app_type(rel_type)               whether a relationship type is an app's own: outside the
//                                       namespaces of Microsoft, OOXML (transitional and strict)
//                                       and OPC, which the formats use
//   of_type(&doc, rel_type) -> Vec<(usize, &Part)>   the parts of that type with their index in
//                                       Document::parts, in its order (the package's as read)
//   set_of_type(&mut tx, rel_type, &[AppPart]) -> Result<bool, EditError>
//                                       the parts of that type become these, in this order, in
//                                       the transaction (Transaction::add_part / remove_part, so
//                                       undo knows the parts' positions); nothing happens when
//                                       they are the same already (false)
//   part_name_ok(name)                  whether a package takes the name for such a part
//
// What the format does with them (vsdx.rs reads, pack.rs writes): every part the model does not
// hold is kept as a diagram_core::Part with the type of the relationship that names it, every
// relationship in Document::rels; writing puts each Part back with its bytes and content type
// and keeps the relationships whose source and target are still written, with their ids.  A
// Part of an app's own relationship type that no relationship names (one an app added) gets one
// from the main part (/visio/document.xml) with the first free rIdN.  So:
//   * read and written unchanged: the part, its content type and its relationship (source, id,
//     type, target) come back as they were, and the bytes of the whole file are the same;
//   * added: named from the main part; removed: its relationship goes with it;
//   * the bytes are never looked at, nothing is run.
// JFLib knows no app's parts (JFDiagrammer's scripts are its own: apps/JFDiagrammer/SCRIPTS.md).
// The model's own parts (/visio/..., the relationships and content types) are not an app's: a
// name below /visio/ is refused, as is a relationship type of the formats' namespaces.

use alloc::vec::Vec;

use diagram_core::{Document, EditError, Part, Transaction};

/// the namespaces of the relationship types the formats use (Visio's, Office's, OOXML's
/// transitional and strict, OPC's): a type under one of them is never an app's own
const FORMAT_NAMESPACES: [&str; 3] = ["http://schemas.microsoft.com/", "http://schemas.openxmlformats.org/", "http://purl.oclc.org/ooxml/"];

/// a part an app puts into the package (set_of_type)
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct AppPart<'a> {
    /// the part name, from the package's root ("/jflib/scripts/main.jfs")
    pub name: &'a str,
    /// its content type ("text/vnd.jflib.jfscript")
    pub content_type: &'a str,
    /// its bytes
    pub data: &'a [u8],
}

/// whether a relationship type is an app's own: not empty and outside the namespaces of the
/// formats (Microsoft's, OOXML's, OPC's); such a part hangs on the main part when it is written
pub fn is_app_type(rel_type: &str) -> bool {
    !rel_type.trim().is_empty() && !FORMAT_NAMESPACES.iter().any(|ns| rel_type.len() >= ns.len() && rel_type[..ns.len()].eq_ignore_ascii_case(ns))
}

/// whether a package takes `name` as the name of an app's part: a valid OPC part name (no '?',
/// '#', ':', '\\', control characters, empty, "." or ".." segments; escapes as OPC allows), not a
/// relationship part or the content types item, not below /visio/ (the model's parts)
pub fn part_name_ok(name: &str) -> bool {
    match crate::pack::key(name.strip_prefix('/').unwrap_or(name)) {
        Some(k) => !k.starts_with("visio/"),
        None => false,
    }
}

/// the parts of relationship type `rel_type` with their index in Document::parts, in its order
/// (for a file read: the order of the package)
pub fn of_type<'d>(doc: &'d Document, rel_type: &str) -> Vec<(usize, &'d Part)> {
    let Some(t) = doc.sym(rel_type) else { return Vec::new() };
    doc.parts.iter().enumerate().filter(|(_, p)| p.rel_type == t).collect()
}

/// the parts of relationship type `rel_type` become `parts`, in this order, inside the
/// transaction -> whether anything changed (false: they were these already, the document is
/// untouched).  Invalid: `rel_type` is no app's own type (is_app_type), a name is no valid part
/// name for it (part_name_ok), two names are the same part (ASCII case ignored, as OPC compares
/// them), a content type is empty; Exists: a part of another type has one of the names.  The
/// checks come first, so a refusal leaves the transaction as it was
pub fn set_of_type(tx: &mut Transaction, rel_type: &str, parts: &[AppPart]) -> Result<bool, EditError> {
    if !is_app_type(rel_type) {
        return Err(EditError::Invalid);
    }
    let mut keys: Vec<alloc::string::String> = Vec::with_capacity(parts.len());
    for p in parts {
        let Some(k) = crate::pack::key(p.name.strip_prefix('/').unwrap_or(p.name)) else { return Err(EditError::Invalid) };
        if !part_name_ok(p.name) || p.content_type.trim().is_empty() || keys.contains(&k) {
            return Err(EditError::Invalid);
        }
        keys.push(k);
    }
    let (old, taken) = {
        let doc = tx.doc();
        let old: Vec<(usize, &Part)> = of_type(doc, rel_type);
        let same = old.len() == parts.len()
            && old.iter().zip(parts).all(|((_, o), n)| {
                doc.str(o.name).strip_prefix('/').unwrap_or(doc.str(o.name)) == n.name.strip_prefix('/').unwrap_or(n.name)
                    && doc.str(o.content_type) == n.content_type
                    && o.data == n.data
            });
        if same {
            return Ok(false);
        }
        // a name a part of another type has
        let t = doc.sym(rel_type);
        let taken = doc.parts.iter().filter(|p| Some(p.rel_type) != t).any(|p| {
            let k = crate::pack::key(doc.str(p.name).strip_prefix('/').unwrap_or(doc.str(p.name)));
            k.is_some_and(|k| keys.contains(&k))
        });
        (old.iter().map(|(i, _)| *i).collect::<Vec<usize>>(), taken)
    };
    if taken {
        return Err(EditError::Exists);
    }
    // (every check came first: the steps below fit the document)
    for &i in old.iter().rev() {
        tx.remove_part(i)?;
    }
    for p in parts {
        let name = if p.name.starts_with('/') { alloc::string::String::from(p.name) } else { alloc::format!("/{}", p.name) };
        tx.add_part(&name, p.content_type, rel_type, p.data.to_vec())?;
    }
    Ok(true)
}

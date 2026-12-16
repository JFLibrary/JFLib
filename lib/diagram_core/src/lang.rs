// lang -- (JD20) the language of a shape's text and whether it is proofed: LangID per run of
// characters (the Character section; Visio writes a culture name, V='de-DE', older binary files
// a Windows language number, 1031), NoProofing (a single cell: the text is not checked)
//
//   runs(doc, shape) -> Vec<Run>          the runs of the text as it shows (field::plain's
//                                         characters: a field counts as the text it shows),
//                                         each with its Character row and that row's language
//   row_lang(doc, sheet, cp) -> Option<String>   LangID of Character row cp as it resolves (the
//                                         shape's row, its master's, its text style's)
//   no_proofing(doc, shape) -> bool       NoProofing
//   set_lang(tx, shape, range, tag)       LangID for the whole text (range None: every
//                                         Character row the shape has, row 0 at least) or for the
//                                         shown characters a..b: they get rows of their own and
//                                         cp marks around them; a field inside stays whole
//   row_with_lang(tx, shape, cp, tag) -> u32   a Character row like cp with LangID tag: one the
//                                         shape has (the same cells), else a new copy of cp
//                                         with every cell, formula and value, as Visio writes a
//                                         row it adds (CHAR_CELLS, the 17 cells of its rows)
//   mark_runs(items, cps, len) -> Vec<TextItem>   text items with cp marks where the row
//                                         changes (cps: one per shown character; len: an item's
//                                         shown length; a field takes the row of its first
//                                         character)
//   own_rows(tx, shape, items) -> Vec<TextItem>   the text's runs on the Character rows 0, 1, 2 ...
//                                         in its order, each row used once (see below)
//   set_no_proofing(tx, shape, on)
//   item_len(doc, sheet, item) -> usize   an item's shown length (a field: the text it shows)
//   lcid_tag(n) -> Option<&str>           a Windows language number as a culture name
//
// Visio keeps LangID in its documents' text styles (every Character row of document.xml's
// styles has one) and in the rows it adds to a shape when a part of a text gets another format
// (seen in Visio 16's own files: such a row has all 17 cells); a shape's row 0 mostly inherits
// it.  JFDiagrammer's own styles have none: a text without LangID is in the app's editing
// language, and nothing is written for it until the user sets a language.
//
// For Visio 16 a Character row is a run: it reads one length per row and lays the rows out in their
// order.  A text whose marks go 0, 1, 0 opens there with its first run as long as its last one (the
// check of 2026-12-02: "Haus house" + end mark became "H" and "aus house").  So a text whose runs
// change gets one row per run (own_rows), and the end mark belongs to the last run.  Such a text
// begins with <cp IX='0'/>, and a row after row 0 has all 17 cells: Visio reads a missing one as 0,
// not from the style (a FontScale of 0 puts the letters on top of each other; both measured in
// JD28).  A cell no style gives gets Visio's default (DEFAULTS).

use alloc::string::String;
use alloc::vec::Vec;

use crate::cell::{Formula, Value};
use crate::document::{Document, ShapeRef, SheetRef};
use crate::edit::{EditError, Transaction};
use crate::field;
use crate::names;
use crate::shape::{Text, TextItem};
use crate::sheet::{CellAddr, RowKey, SecKey};

/// the cells of a Character row as Visio 16 writes a row it adds (LangID last)
pub const CHAR_CELLS: [&str; 17] = [
    "Font",
    "Color",
    "Style",
    "Case",
    "Pos",
    "FontScale",
    "Size",
    "DblUnderline",
    "Overline",
    "Strikethru",
    "DoubleStrikethrough",
    "Letterspace",
    "ColorTrans",
    "AsianFont",
    "ComplexScriptFont",
    "ComplexScriptSize",
    "LangID",
];

/// what a Character row without a value of its own or of a style has in Visio: the cells a style of a
/// foreign or an own file may leave out (the Font always comes from a style); the stencil tool of
/// diagram_io fills the further rows of a master with them
pub const DEFAULTS: [(&str, f64, Option<crate::Unit>); 15] = [
    ("Style", 0.0, None),
    ("Case", 0.0, None),
    ("Pos", 0.0, None),
    ("FontScale", 1.0, None),
    ("Size", 12.0 / 72.0, Some(crate::Unit::Points)),
    ("DblUnderline", 0.0, None),
    ("Overline", 0.0, None),
    ("Strikethru", 0.0, None),
    ("DoubleStrikethrough", 0.0, None),
    ("Letterspace", 0.0, None),
    ("ColorTrans", 0.0, None),
    ("AsianFont", 0.0, None),
    ("ComplexScriptFont", 0.0, None),
    ("ComplexScriptSize", -1.0, None),
    ("Color", 0.0, None),
];

/// a run of a shape's text: shown characters start..end, their Character row and its language
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub start: usize,
    pub end: usize,
    pub cp: u32,
    /// LangID as it resolves (None: the text has none)
    pub lang: Option<String>,
    /// a field (its shown text)
    pub field: bool,
}

/// a Windows language number (LCID) as a culture name: the languages of JFLib's UI and their
/// neighbours
pub fn lcid_tag(n: u32) -> Option<&'static str> {
    Some(match n {
        1031 => "de-DE",
        2055 => "de-CH",
        3079 => "de-AT",
        1033 => "en-US",
        2057 => "en-GB",
        3081 => "en-AU",
        4105 => "en-CA",
        1034 | 3082 => "es-ES",
        2058 => "es-MX",
        1040 => "it-IT",
        2064 => "it-CH",
        1036 => "fr-FR",
        2060 => "fr-BE",
        3084 => "fr-CA",
        4108 => "fr-CH",
        1043 => "nl-NL",
        1045 => "pl-PL",
        _ => return None,
    })
}

fn char_addr(doc: &Document, cp: u32, cell: &str) -> Option<CellAddr> {
    Some(CellAddr::row(SecKey::one(names::CHARACTER), RowKey::Index(cp), doc.sym(cell)?))
}

/// LangID of Character row cp of a sheet as it resolves (a number: its culture name)
pub fn row_lang(doc: &Document, sheet: SheetRef, cp: u32) -> Option<String> {
    let a = char_addr(doc, cp, "LangID")?;
    match doc.resolve(sheet, &a).value() {
        Value::Text(s) => Some(String::from(doc.str(s))).filter(|t| !t.is_empty()),
        Value::Num(x) if x > 0.0 => lcid_tag(x as u32).map(String::from),
        _ => None,
    }
}

/// NoProofing: the shape's text is not checked
pub fn no_proofing(doc: &Document, shape: ShapeRef) -> bool {
    doc.sym("NoProofing").and_then(|c| doc.resolve(SheetRef::Shape(shape), &CellAddr::single(c)).num()).is_some_and(|v| v != 0.0)
}

// the shown length of a text item (a field: the text it shows; marks: 0)
fn shown_len(doc: &Document, sheet: SheetRef, it: &TextItem) -> (usize, bool) {
    match it {
        TextItem::Chars(c) => (c.chars().count(), false),
        TextItem::Field(ix) => (field::shown(doc, sheet, *ix).chars().count(), true),
        TextItem::Other(x) => (field::cached(doc.str(*x)).map_or(0, |t| t.chars().count()), true),
        _ => (0, false),
    }
}

/// the shown length of a text item: its characters, a field's text, 0 for a mark
pub fn item_len(doc: &Document, sheet: SheetRef, it: &TextItem) -> usize {
    shown_len(doc, sheet, it).0
}

/// the runs of a shape's text (see the module header)
pub fn runs(doc: &Document, shape: ShapeRef) -> Vec<Run> {
    let Some(text) = doc.shape(shape).and_then(|s| s.text()) else { return Vec::new() };
    let sheet = SheetRef::Shape(shape);
    let mut out: Vec<Run> = Vec::new();
    let (mut cp, mut pos) = (0u32, 0usize);
    for it in &text.items {
        if let TextItem::Cp(ix) = it {
            cp = *ix;
            continue;
        }
        let (n, fld) = shown_len(doc, sheet, it);
        if n == 0 {
            continue;
        }
        match out.last_mut() {
            Some(r) if !fld && !r.field && r.cp == cp && r.end == pos => r.end += n,
            _ => out.push(Run { start: pos, end: pos + n, cp, lang: None, field: fld }),
        }
        pos += n;
    }
    let mut known: Vec<(u32, Option<String>)> = Vec::new();
    for r in &mut out {
        r.lang = match known.iter().find(|k| k.0 == r.cp) {
            Some(k) => k.1.clone(),
            None => {
                let l = row_lang(doc, sheet, r.cp);
                known.push((r.cp, l.clone()));
                l
            }
        };
    }
    out
}

/// the Character row of every shown character of a shape's text
pub fn cps(doc: &Document, shape: ShapeRef) -> Vec<u32> {
    let mut v = Vec::new();
    for r in runs(doc, shape) {
        v.resize(r.end, r.cp);
    }
    v
}

// the cells of Character row cp as they resolve: (name, formula, value, unit)
fn row_cells(doc: &Document, sheet: SheetRef, cp: u32) -> Vec<(&'static str, Formula, Value, Option<crate::Unit>)> {
    let mut v = Vec::new();
    for name in CHAR_CELLS {
        let Some(a) = char_addr(doc, cp, name) else { continue };
        let r = doc.resolve(sheet, &a);
        if !r.exists() {
            continue;
        }
        v.push((name, r.formula(), r.value(), r.unit()));
    }
    v
}

// the same cells (LangID left out), compared by what they show
fn same_cells(doc: &Document, a: &[(&str, Formula, Value, Option<crate::Unit>)], b: &[(&str, Formula, Value, Option<crate::Unit>)]) -> bool {
    let key = |v: &[(&str, Formula, Value, Option<crate::Unit>)]| -> Vec<(String, Option<String>, String)> {
        v.iter()
            .filter(|c| c.0 != "LangID")
            .map(|c| {
                let f = c.1.expr().map(|s| String::from(doc.str(s)));
                let val = match c.2 {
                    Value::Num(x) => alloc::format!("{x}"),
                    Value::Text(s) => String::from(doc.str(s)),
                    Value::Absent => String::new(),
                };
                (String::from(c.0), f, val)
            })
            .collect()
    };
    key(a) == key(b)
}

// Character row `ix` of the shape (made when missing) with these cells (row_cells)
fn write_row(tx: &mut Transaction, shape: ShapeRef, ix: u32, cells: &[(&'static str, Formula, Value, Option<crate::Unit>)]) -> Result<(), EditError> {
    let sheet = SheetRef::Shape(shape);
    let sk = SecKey::one(names::CHARACTER);
    if !tx.doc().has_section(sheet, sk) {
        tx.add_section(sheet, "Character")?;
    }
    if !tx.doc().has_row(sheet, sk, RowKey::Index(ix)) {
        tx.add_row(sheet, sk, Some(RowKey::Index(ix)), None)?;
    }
    for (name, f, v, unit) in cells {
        let c = tx.intern(name);
        let a = CellAddr::row(sk, RowKey::Index(ix), c);
        match f {
            Formula::Expr(e) => {
                let text = String::from(tx.doc().str(*e));
                tx.force_formula(sheet, &a, &text)?;
                tx.set_result_unit(sheet, &a, *v, None, *unit)?;
            }
            _ if *v != Value::Absent => tx.force_constant(sheet, &a, *v, *unit)?,
            _ => {}
        }
    }
    // a row after row 0: every cell
    if ix > 0 {
        for (name, v, unit) in DEFAULTS {
            let c = tx.intern(name);
            let a = CellAddr::row(sk, RowKey::Index(ix), c);
            if !cells.iter().any(|x| x.0 == name && x.2 != Value::Absent) {
                tx.force_constant(sheet, &a, Value::Num(v), unit)?;
            }
        }
    }
    Ok(())
}

/// text items whose runs use the Character rows 0, 1, 2 ... in the order of the text, each once
/// (see the module header); rows that are missing or in another place are written, the shape's own
/// rows after the last run go
pub fn own_rows(tx: &mut Transaction, shape: ShapeRef, items: Vec<TextItem>) -> Result<Vec<TextItem>, EditError> {
    let sheet = SheetRef::Shape(shape);
    let sk = SecKey::one(names::CHARACTER);
    let last = items.iter().rposition(|i| !matches!(i, TextItem::Cp(_) | TextItem::Pp(_) | TextItem::Tp(_)));
    let mut runs: Vec<u32> = Vec::new();
    let mut out: Vec<TextItem> = Vec::with_capacity(items.len());
    let mut cp = 0u32;
    // a text of one run without a mark stays so; one with several begins with cp 0
    let marked = items.iter().any(|i| matches!(i, TextItem::Cp(_)));
    for (k, it) in items.into_iter().enumerate() {
        match it {
            TextItem::Cp(ix) => cp = ix,
            TextItem::Pp(_) | TextItem::Tp(_) => out.push(it),
            it => {
                // the end mark alone stays in the run before it
                let end = Some(k) == last && !runs.is_empty() && matches!(&it, TextItem::Chars(c) if &**c == "\n");
                if !end && runs.last() != Some(&cp) {
                    if marked {
                        out.push(TextItem::Cp(runs.len() as u32));
                    }
                    runs.push(cp);
                }
                out.push(it);
            }
        }
    }
    if runs.iter().enumerate().all(|(k, &r)| r == k as u32) {
        return Ok(out);
    }
    // all sources first: a row may be written before another run has read it
    let cells: Vec<_> = runs.iter().enumerate().map(|(k, &r)| if r == k as u32 { None } else { Some(row_cells(tx.doc(), sheet, r)) }).collect();
    for (k, c) in cells.iter().enumerate() {
        if let Some(c) = c {
            write_row(tx, shape, k as u32, c)?;
        }
    }
    let n = runs.len() as u32;
    let parent = tx.doc().parent_sheet(sheet, names::Category::of_section("Character"));
    let spare: Vec<u32> = tx
        .doc()
        .rows(sheet, sk)
        .iter()
        .filter_map(|r| match r.key {
            RowKey::Index(i) if i >= n && !parent.is_some_and(|p| tx.doc().has_row(p, sk, r.key)) => Some(i),
            _ => None,
        })
        .collect();
    for i in spare.into_iter().rev() {
        tx.delete_row(sheet, sk, RowKey::Index(i))?;
    }
    Ok(out)
}

/// a Character row like cp with LangID `tag` (see the module header) -> its index
pub fn row_with_lang(tx: &mut Transaction, shape: ShapeRef, cp: u32, tag: &str) -> Result<u32, EditError> {
    let sheet = SheetRef::Shape(shape);
    let sk = SecKey::one(names::CHARACTER);
    if row_lang(tx.doc(), sheet, cp).as_deref() == Some(tag) {
        return Ok(cp);
    }
    let src = row_cells(tx.doc(), sheet, cp);
    let rows: Vec<u32> = tx.doc().rows(sheet, sk).iter().filter_map(|r| if let RowKey::Index(i) = r.key { Some(i) } else { None }).collect();
    for &r in &rows {
        if r != cp && row_lang(tx.doc(), sheet, r).as_deref() == Some(tag) && same_cells(tx.doc(), &src, &row_cells(tx.doc(), sheet, r)) {
            return Ok(r);
        }
    }
    let ix = rows.iter().copied().max().map_or(0, |m| m + 1).max(cp + 1);
    let mut cells = src;
    cells.retain(|c| c.0 != "LangID");
    write_row(tx, shape, ix, &cells)?;
    let lang_sym = tx.intern("LangID");
    let t = tx.intern(tag);
    tx.force_constant(sheet, &CellAddr::row(sk, RowKey::Index(ix), lang_sym), Value::Text(t), None)?;
    Ok(ix)
}

/// text items with cp marks where the Character row changes (see the module header); marks
/// already in `items` are dropped (pp and tp marks stay)
pub fn mark_runs(items: Vec<TextItem>, cps: &[u32], len: &dyn Fn(&TextItem) -> usize) -> Vec<TextItem> {
    let mut out: Vec<TextItem> = Vec::new();
    let mut cur: Option<u32> = None;
    let mut pos = 0usize;
    let at = |p: usize| cps.get(p).or(cps.last()).copied().unwrap_or(0);
    for it in items {
        match it {
            TextItem::Cp(_) => {}
            TextItem::Chars(c) => {
                let mut piece = String::new();
                for ch in c.chars() {
                    let want = at(pos);
                    if cur != Some(want) {
                        if !piece.is_empty() {
                            out.push(TextItem::Chars(core::mem::take(&mut piece).into_boxed_str()));
                        }
                        out.push(TextItem::Cp(want));
                        cur = Some(want);
                    }
                    piece.push(ch);
                    pos += 1;
                }
                if !piece.is_empty() {
                    out.push(TextItem::Chars(piece.into_boxed_str()));
                }
            }
            TextItem::Pp(_) | TextItem::Tp(_) => out.push(it),
            other => {
                let n = len(&other);
                let want = at(pos);
                if cur != Some(want) {
                    out.push(TextItem::Cp(want));
                    cur = Some(want);
                }
                out.push(other);
                pos += n;
            }
        }
    }
    out
}

/// LangID `tag` for a shape's whole text (range None) or its shown characters a..b (see the
/// module header) -> whether anything changed
pub fn set_lang(tx: &mut Transaction, shape: ShapeRef, range: Option<(usize, usize)>, tag: &str) -> Result<bool, EditError> {
    let sheet = SheetRef::Shape(shape);
    let sk = SecKey::one(names::CHARACTER);
    let lang_sym = tx.intern("LangID");
    let t = tx.intern(tag);
    let Some((a, b)) = range else {
        let mut rows: Vec<u32> = tx.doc().rows(sheet, sk).iter().filter_map(|r| if let RowKey::Index(i) = r.key { Some(i) } else { None }).collect();
        if rows.is_empty() {
            rows.push(0);
            if !tx.doc().has_section(sheet, sk) {
                tx.add_section(sheet, "Character")?;
            }
            if !tx.doc().has_row(sheet, sk, RowKey::Index(0)) {
                tx.add_row(sheet, sk, Some(RowKey::Index(0)), None)?;
            }
        }
        let mut changed = false;
        for r in rows {
            if row_lang(tx.doc(), sheet, r).as_deref() != Some(tag) {
                tx.force_constant(sheet, &CellAddr::row(sk, RowKey::Index(r), lang_sym), Value::Text(t), None)?;
                changed = true;
            }
        }
        return Ok(changed);
    };
    let Some(text) = tx.doc().shape(shape).and_then(|s| s.text()).cloned() else { return Ok(false) };
    // the row of every shown character; the characters of the range (a field touched: whole)
    let doc = tx.doc();
    let mut old: Vec<u32> = Vec::new();
    let mut inside: Vec<bool> = Vec::new();
    let mut cp = 0u32;
    for it in &text.items {
        if let TextItem::Cp(ix) = it {
            cp = *ix;
            continue;
        }
        let (n, fld) = shown_len(doc, sheet, it);
        let p0 = old.len();
        let hit = fld && p0 < b && p0 + n > a;
        for k in 0..n {
            old.push(cp);
            inside.push(hit || (p0 + k >= a && p0 + k < b));
        }
    }
    if !inside.iter().any(|&x| x) {
        return Ok(false);
    }
    let mut map: Vec<(u32, u32)> = Vec::new();
    let mut new = old.clone();
    for (k, &c) in old.iter().enumerate() {
        if !inside[k] {
            continue;
        }
        let r = match map.iter().find(|m| m.0 == c) {
            Some(m) => m.1,
            None => {
                let r = row_with_lang(tx, shape, c, tag)?;
                map.push((c, r));
                r
            }
        };
        new[k] = r;
    }
    if new == old {
        return Ok(false);
    }
    let doc = tx.doc();
    let len = |it: &TextItem| shown_len(doc, sheet, it).0;
    let items = mark_runs(text.items.clone(), &new, &len);
    let items = own_rows(tx, shape, items)?;
    tx.set_text(shape, Some(Text { items, extras: text.extras.clone() }))?;
    Ok(true)
}

/// NoProofing of a shape (on: its text is not checked)
pub fn set_no_proofing(tx: &mut Transaction, shape: ShapeRef, on: bool) -> Result<(), EditError> {
    let sheet = SheetRef::Shape(shape);
    let a = tx.single("NoProofing");
    if no_proofing(tx.doc(), shape) == on {
        return Ok(());
    }
    tx.force_constant(sheet, &a, Value::Num(if on { 1.0 } else { 0.0 }), Some(crate::Unit::Bool))
}

#[cfg(test)]
#[path = "lang_tests.rs"]
mod tests;

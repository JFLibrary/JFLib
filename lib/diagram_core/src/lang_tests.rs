// lang_tests -- (JD20) the language of a shape's text: runs with their LangID (inherited from the
// text style, a number as older files have it), LangID set for the whole text and for a part
// (a new Character row as Visio writes one: every cell with formula and value), one row per run in
// the order of the text (what Visio 16 reads), cp marks around fields, undo, NoProofing
//
//   cargo test -p jflib-diagram-core --lib lang

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::*;
use crate::{Cell, Document, DocKind, Owner, Page, PageHeader, Row, Section, ShapeData, ShapeKind, Style, StyleRefs, Unit};

// a drawing with the style "Normal" (its Character row 0: Calibri, 8 pt, LangID `lang`) and one
// shape on a page with `text` in that style; its own row 0 with a Size formula
fn doc_with(text: Text, lang: Option<Value>) -> (Document, ShapeRef) {
    let mut doc = Document::new(DocKind::Drawing);
    let mut st = Style::default();
    st.header.id = 0;
    st.header.name_u = Some(doc.intern("Normal"));
    let mut sec = Section::new(SecKey::one(names::CHARACTER));
    let mut r = Row::new(RowKey::Index(0));
    let (font, calibri) = (doc.intern("Font"), doc.intern("Calibri"));
    r.cells.push(Cell::constant(font, Value::Text(calibri), None));
    if let Some(v) = lang {
        let l = doc.intern("LangID");
        r.cells.push(Cell::constant(l, v, None));
    }
    sec.rows.push(r);
    st.sheet.sections.push(sec);
    doc.insert_style(st).unwrap();
    let ph = PageHeader { id: 0, ..PageHeader::default() };
    let page = doc.insert_page(Page::new(ph)).unwrap();
    let mut sd = ShapeData::new(ShapeKind::Shape);
    sd.header.styles = StyleRefs::all(0);
    let mut sec = Section::new(SecKey::one(names::CHARACTER));
    let mut r = Row::new(RowKey::Index(0));
    let (size, f) = (doc.intern("Size"), doc.intern("8pt"));
    r.cells.push(Cell { name: size, value: Value::Num(8.0 / 72.0), formula: Formula::Expr(f), unit: Some(Unit::Points), error: None, stale: false });
    sec.rows.push(r);
    sd.sheet.sections.push(sec);
    sd.text = Some(Box::new(text));
    let slot = doc.page_mut(page).unwrap().shapes.insert(None, 1, sd).unwrap();
    (doc, ShapeRef { owner: Owner::Page(page), slot })
}

fn langs(doc: &Document, s: ShapeRef) -> Vec<(usize, usize, Option<String>)> {
    runs(doc, s).into_iter().map(|r| (r.start, r.end, r.lang)).collect()
}

fn de() -> Option<String> {
    Some(String::from("de-DE"))
}

fn en() -> Option<String> {
    Some(String::from("en-US"))
}

#[test]
fn lang_runs_inherit_the_style() {
    // no LangID anywhere
    let (mut doc, s) = doc_with(Text::plain("Hallo\n"), None);
    assert_eq!(langs(&doc, s), [(0, 6, None)]);
    // a Windows language number in the style, as older files write it
    let (doc2, s2) = doc_with(Text::plain("Hallo\n"), Some(Value::Num(1031.0)));
    assert_eq!(langs(&doc2, s2), [(0, 6, de())]);
    // the whole text
    let mut tx = doc.transaction("Sprache");
    assert!(set_lang(&mut tx, s, None, "en-US").unwrap());
    assert!(!set_lang(&mut tx, s, None, "en-US").unwrap());
    tx.commit();
    assert_eq!(langs(&doc, s), [(0, 6, en())]);
}

#[test]
fn lang_of_a_part_gets_a_row_of_its_own() {
    let (mut doc, s) = doc_with(Text::plain("Hallo World und Test\n"), Some(Value::Num(1031.0)));
    let mut tx = doc.transaction("Sprache");
    assert!(set_lang(&mut tx, s, Some((6, 11)), "en-US").unwrap());
    tx.commit();
    assert_eq!(langs(&doc, s), [(0, 6, de()), (6, 11, en()), (11, 21, de())]);
    let t = doc.shape(s).unwrap().text().unwrap().items.clone();
    let chars = |x: &str| TextItem::Chars(Box::from(x));
    assert_eq!(t, vec![TextItem::Cp(0), chars("Hallo "), TextItem::Cp(1), chars("World"), TextItem::Cp(2), chars(" und Test\n")]);
    // the new row: a copy of row 0 with every cell, formula and value (Size keeps "8pt")
    let sheet = SheetRef::Shape(s);
    let addr = |doc: &Document, c: &str| CellAddr::row(SecKey::one(names::CHARACTER), RowKey::Index(1), doc.sym(c).unwrap());
    let size = doc.resolve(sheet, &addr(&doc, "Size"));
    assert_eq!(size.formula().expr().map(|f| doc.str(f)), Some("8pt"));
    assert_eq!(size.value(), Value::Num(8.0 / 72.0));
    let font = doc.resolve(sheet, &addr(&doc, "Font"));
    assert_eq!(font.value().text().map(|f| doc.str(f)), Some("Calibri"));
    assert!(font.cell.is_some_and(|c| c.name == doc.sym("Font").unwrap()) && font.source == Some(sheet));
    // every run has a row of its own, the end mark stays with the last run
    let rows = |doc: &Document| doc.rows(sheet, SecKey::one(names::CHARACTER)).len();
    assert_eq!(rows(&doc), 3);
    let mut tx = doc.transaction("Sprache");
    assert!(set_lang(&mut tx, s, Some((16, 20)), "en-US").unwrap());
    tx.commit();
    assert_eq!(langs(&doc, s), [(0, 6, de()), (6, 11, en()), (11, 16, de()), (16, 21, en())]);
    assert_eq!(rows(&doc), 4);
    assert_eq!(cps(&doc, s)[5..17], [0, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 3]);
    // runs that become one: the rows after the last run go
    let mut tx = doc.transaction("Sprache");
    assert!(set_lang(&mut tx, s, Some((0, 16)), "en-US").unwrap());
    tx.commit();
    assert_eq!(doc.shape(s).unwrap().text().unwrap().items.iter().filter(|i| matches!(i, TextItem::Cp(_))).count(), rows(&doc));
    assert!(langs(&doc, s).iter().all(|l| l.2 == en()));
}

#[test]
fn lang_of_the_first_word_swaps_the_rows() {
    // the first run takes row 0, the rest the next one, each with its formats (Visio reads the rows
    // in their order)
    let (mut doc, s) = doc_with(Text::plain("House und Haus\n"), Some(Value::Num(1031.0)));
    let mut tx = doc.transaction("Sprache");
    assert!(set_lang(&mut tx, s, Some((0, 5)), "en-US").unwrap());
    let mut ch = tx.commit().unwrap();
    assert_eq!(langs(&doc, s), [(0, 5, en()), (5, 15, de())]);
    assert_eq!((cps(&doc, s)[0], cps(&doc, s)[5]), (0, 1));
    let sheet = SheetRef::Shape(s);
    for ix in 0..2 {
        let a = CellAddr::row(SecKey::one(names::CHARACTER), RowKey::Index(ix), doc.sym("Size").unwrap());
        assert_eq!(doc.resolve(sheet, &a).value(), Value::Num(8.0 / 72.0));
    }
    assert!(ch.undo(&mut doc));
    assert_eq!(langs(&doc, s), [(0, 15, de())]);
    assert_eq!(doc.rows(sheet, SecKey::one(names::CHARACTER)).len(), 1);
}

// (measured with Visio 16 in JD28) a text of several runs begins with cp 0, a row after row 0 has all
// 17 cells, FontScale 1 and ComplexScriptSize -1 when no style has them
#[test]
fn lang_rows_are_complete() {
    let chars = |x: &str| TextItem::Chars(Box::from(x));
    let (mut doc, s) = doc_with(Text { items: vec![chars("Haus "), TextItem::Cp(0), chars("house\n")], extras: Default::default() }, Some(Value::Num(1031.0)));
    let mut tx = doc.transaction("Sprache");
    let r = row_with_lang(&mut tx, s, 0, "en-US").unwrap();
    let out = own_rows(&mut tx, s, vec![chars("Haus "), TextItem::Cp(r), chars("house"), TextItem::Cp(0), chars("\n")]).unwrap();
    tx.commit();
    assert_eq!(out, vec![TextItem::Cp(0), chars("Haus "), TextItem::Cp(1), chars("house"), chars("\n")]);
    let sheet = SheetRef::Shape(s);
    let cell = |c: &str| doc.sym(c).map(|n| doc.resolve(sheet, &CellAddr::row(SecKey::one(names::CHARACTER), RowKey::Index(1), n)));
    for c in CHAR_CELLS {
        // the test's style has a Font, no Color
        assert!(cell(c).is_some_and(|r| r.exists() && r.source == Some(sheet)), "{c}");
    }
    assert_eq!(cell("FontScale").unwrap().value(), Value::Num(1.0));
    assert_eq!(cell("ComplexScriptSize").unwrap().value(), Value::Num(-1.0));
    // one run without a mark: nothing is written
    let mut tx = doc.transaction("x");
    assert_eq!(own_rows(&mut tx, s, vec![chars("Haus\n")]).unwrap(), vec![chars("Haus\n")]);
}

#[test]
fn lang_undo_restores_text_and_rows() {
    let (mut doc, s) = doc_with(Text::plain("eins zwei\n"), None);
    let before = doc.shape(s).unwrap().text().cloned();
    let mut tx = doc.transaction("Sprache");
    set_lang(&mut tx, s, Some((5, 9)), "fr-FR").unwrap();
    let mut ch = tx.commit().unwrap();
    assert_eq!(langs(&doc, s), [(0, 5, None), (5, 10, Some(String::from("fr-FR")))]);
    assert!(ch.undo(&mut doc));
    assert_eq!(doc.shape(s).unwrap().text().cloned(), before);
    assert_eq!(doc.rows(SheetRef::Shape(s), SecKey::one(names::CHARACTER)).len(), 1);
    assert!(ch.redo(&mut doc));
    assert_eq!(langs(&doc, s)[1].2.as_deref(), Some("fr-FR"));
}

#[test]
fn lang_marks_around_fields() {
    let chars = |x: &str| TextItem::Chars(Box::from(x));
    let items = vec![TextItem::Pp(0), chars("ab"), TextItem::Field(0), TextItem::Cp(4), chars("c")];
    let len = |it: &TextItem| if matches!(it, TextItem::Field(_)) { 3 } else { 0 };
    let out = mark_runs(items, &[0, 0, 1, 1, 1, 0], &len);
    assert_eq!(out, vec![TextItem::Pp(0), TextItem::Cp(0), chars("ab"), TextItem::Cp(1), TextItem::Field(0), TextItem::Cp(0), chars("c")]);
}

#[test]
fn lang_no_proofing() {
    let (mut doc, s) = doc_with(Text::plain("x\n"), None);
    assert!(!no_proofing(&doc, s));
    let mut tx = doc.transaction("Rechtschreibung");
    set_no_proofing(&mut tx, s, true).unwrap();
    tx.commit();
    assert!(no_proofing(&doc, s));
    assert_eq!(lcid_tag(2057), Some("en-GB"));
    assert_eq!(lcid_tag(9999), None);
}

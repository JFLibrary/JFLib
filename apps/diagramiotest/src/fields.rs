// fields -- text fields in the order Visio counts them (diagram_core::field, "The order of the
// rows"): Visio 16 gives the n-th mark of a text the n-th Field row, whatever the mark's IX says
//
//   check(h)          group "fields": a field put in front of others, the first one taken out, one
//                     field twice, the same in instances of a master with two fields, a shape
//                     changed to a master without fields, a field of another shape that reads the
//                     rows; written as .vsdx and read back: counted Visio's way every shape shows
//                     what JFDiagrammer shows; a file whose marks are not in order is read as
//                     Visio shows it and stays so
//   write(dir)        --write-fields DIR: feldreihenfolge.vsdx for the Visio counter-check (each
//                     shape's name is the text it should show)
//
// Everything is built here; nothing comes from Visio.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::field::{self, Kind, Spec};
use diagram_core::formula::Engine;
use diagram_core::ops::{self, Basic};
use diagram_core::{replace, DocKind, Document, EditError, Formula, MasterRef, Owner, PageRef, RowKey, SecKey, ShapeRef, SheetRef, TextItem, Transaction, Unit};
use diagram_io::vsdx::{self, Measure, WriteOptions};

use crate::H;

const MM: f64 = 1.0 / 25.4;
const WIDTH: Spec = Spec { formula: "Width", format: "0 u", unit: Some(Unit::Millimeters), kind: Kind::Number };
const HEIGHT: Spec = Spec { formula: "Height", format: "0 u", unit: Some(Unit::Millimeters), kind: Kind::Number };
const PAGE: Spec = Spec { formula: "PAGENAME()", format: "@", unit: None, kind: Kind::Text };

type Want = Vec<(ShapeRef, &'static str)>;

// the middle of the n-th shape's place: two columns from the top
fn place(n: usize) -> [f64; 2] {
    [if n.is_multiple_of(2) { 50.0 } else { 130.0 } * MM, (190.0 - 20.0 * (n / 2) as f64) * MM]
}

// a rectangle of 60 x 12 mm with the fields Width and Height
fn own(tx: &mut Transaction, eng: &mut Engine, owner: Owner, n: usize) -> Result<ShapeRef, EditError> {
    let [x, y] = place(n);
    let s = ops::new_shape(tx, eng, owner, Basic::Rectangle, [x - 30.0 * MM, y - 6.0 * MM], [x + 30.0 * MM, y + 6.0 * MM])?;
    field::insert(tx, eng, s, None, &WIDTH)?;
    field::insert(tx, eng, s, None, &HEIGHT)?;
    Ok(s)
}

fn master(tx: &mut Transaction, eng: &mut Engine, name: &str, fields: &[Spec]) -> Result<MasterRef, EditError> {
    let m = tx.add_master(name, name)?;
    let s = ops::new_shape(tx, eng, Owner::Master(m), Basic::Rectangle, [0.0, 0.0], [60.0 * MM, 12.0 * MM])?;
    for f in fields {
        field::insert(tx, eng, s, None, f)?;
    }
    Ok(m)
}

fn fill(tx: &mut Transaction, eng: &mut Engine, page: PageRef) -> Result<Want, EditError> {
    let owner = Owner::Page(page);
    tx.rename_page(page, "Plan", "Plan")?;
    let text = |tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, t: &str| ops::set_text(tx, eng, s, field::marked(t));
    let mut want: Want = Vec::new();
    let front = own(tx, eng, owner, 0)?;
    text(tx, eng, front, "davor: {fld 0} x {fld 1}")?;
    field::insert(tx, eng, front, Some(0), &PAGE)?;
    let s = own(tx, eng, owner, 1)?;
    text(tx, eng, s, "erstes weg: {fld 1}")?;
    want.push((s, "erstes weg: 12 mm"));
    let s = own(tx, eng, owner, 2)?;
    text(tx, eng, s, "doppelt: {fld 1} {fld 1} {fld 0}")?;
    want.push((s, "doppelt: 12 mm 12 mm 60 mm"));
    // numbers and texts in the general format
    let s = own(tx, eng, owner, 10)?;
    text(tx, eng, s, "allgemein: ")?;
    field::insert(tx, eng, s, Some(11), &Spec { formula: "PAGENUMBER()", format: "", unit: None, kind: Kind::Number })?;
    field::insert(tx, eng, s, Some(0), &Spec { formula: "PAGENAME()", format: "", unit: None, kind: Kind::Text })?;
    field::insert(tx, eng, s, None, &Spec { format: "", ..WIDTH })?;
    want.push((s, "Planallgemein: 1
60 mm"));
    // a field that reads the third row of the first shape, then one more in front of them there
    let s = own(tx, eng, owner, 3)?;
    text(tx, eng, s, "liest Höhe: ")?;
    let f = format!("Sheet.{}!Fields.Value[3]", tx.doc().shape(front).ok_or(EditError::NoShape)?.id());
    field::insert(tx, eng, s, None, &Spec { formula: &f, ..HEIGHT })?;
    want.push((s, "liest Höhe: \n12 mm"));
    field::insert(tx, eng, front, Some(0), &PAGE)?;
    want.push((front, "PlanPlandavor: 60 mm x 12 mm"));
    // instances of a master with two fields
    let two = master(tx, eng, "Zwei", &[WIDTH, HEIGHT])?;
    let none = master(tx, eng, "Keins", &[])?;
    let mut inst = Vec::new();
    for n in 4..10 {
        let [x, y] = place(n);
        let s = tx.add_instance(owner, two, x, y)?;
        eng.recalc(tx, &[SheetRef::Shape(s)])?;
        inst.push(s);
    }
    want.push((inst[0], "60 mm\n12 mm"));
    field::insert(tx, eng, inst[1], Some(0), &PAGE)?;
    want.push((inst[1], "Plan60 mm\n12 mm"));
    text(tx, eng, inst[2], "ohne erstes: {fld 1}")?;
    want.push((inst[2], "ohne erstes: 12 mm"));
    text(tx, eng, inst[3], "ohne letztes: {fld 0}")?;
    field::insert(tx, eng, inst[3], None, &PAGE)?;
    want.push((inst[3], "ohne letztes: 60 mm\nPlan"));
    text(tx, eng, inst[4], "überschrieben")?;
    want.push((inst[4], "überschrieben"));
    text(tx, eng, inst[5], "geändert: {fld 1} {fld 0}")?;
    let new = replace::replace(tx, eng, &[inst[5]], none, 0)?;
    want.push((*new.first().ok_or(EditError::NoShape)?, "geändert: 12 mm 60 mm"));
    for (s, w) in &want {
        let n = w.replace('\n', " / ");
        tx.set_shape_names(*s, Some(&n), Some(&n))?;
    }
    Ok(want)
}

fn build() -> Result<(Document, Want), EditError> {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let page = doc.pages().next().ok_or(EditError::NoPage)?;
    let mut tx = doc.transaction("Felder");
    let want = fill(&mut tx, &mut Engine::new(), page)?;
    tx.commit();
    Ok((doc, want))
}

// what Visio shows: the n-th mark gets the n-th Field row
fn counted(doc: &Document, s: ShapeRef) -> String {
    let sheet = SheetRef::Shape(s);
    let Some(sec) = doc.sym("Field") else { return String::from("no Field") };
    let rows: Vec<RowKey> = doc.rows(sheet, SecKey::one(sec)).iter().map(|r| r.key).collect();
    let mut out = String::new();
    let mut n = 0;
    for it in doc.shape(s).and_then(|x| x.text()).map_or(&[][..], |t| &t.items) {
        match it {
            TextItem::Chars(c) => out.push_str(c),
            TextItem::Field(_) => {
                match rows.get(n) {
                    Some(RowKey::Index(ix)) => out.push_str(&field::shown(doc, sheet, *ix)),
                    _ => out.push_str("[OBJ]"),
                }
                n += 1;
            }
            _ => {}
        }
    }
    out
}

// every shape of `want` on the page read back: what it shows, what Visio shows, its marks
fn compare(h: &mut H, name: &str, doc: &Document, page: PageRef, want: &Want, ids: &[u32]) {
    let mut bad = Vec::new();
    for ((_, w), id) in want.iter().zip(ids) {
        let s = doc.all_shapes(Owner::Page(page)).find(|&s| doc.shape(s).is_some_and(|x| x.id() == *id));
        let Some(s) = s else {
            bad.push(format!("{w:?}: no shape"));
            continue;
        };
        let (ours, visio) = (field::plain(doc, s), counted(doc, s));
        let marks = doc.shape(s).and_then(|x| x.text()).map(field::marks).unwrap_or_default();
        if ours != *w || visio != *w || marks.iter().enumerate().any(|(n, ix)| n as u32 != *ix) {
            bad.push(format!("{w:?}: ours {ours:?}, Visio {visio:?}, marks {marks:?}"));
        }
    }
    h.check(name, bad.is_empty(), format!("{} shapes; {bad:?}", want.len()));
}

pub(crate) fn check(h: &mut H) {
    let (doc, want) = match build() {
        Ok(b) => b,
        Err(e) => return h.check("fields: built", false, format!("{e:?}")),
    };
    let Some(page) = doc.pages().next() else { return };
    let ids: Vec<u32> = want.iter().map(|(s, _)| doc.shape(*s).map_or(0, |x| x.id())).collect();
    compare(h, "fields: the rows in the order of the marks", &doc, page, &want, &ids);
    // the other shape's formula followed the row
    let f = want.iter().find(|(_, w)| w.starts_with("liest")).map(|(s, _)| {
        let (sec, value) = (doc.sym("Field"), doc.sym("Value"));
        let a = sec.zip(value).map(|(s, v)| diagram_core::CellAddr::row(SecKey::one(s), RowKey::Index(0), v));
        match a.map(|a| doc.resolve(SheetRef::Shape(*s), &a).formula()) {
            Some(Formula::Expr(f)) => String::from(doc.str(f)),
            o => format!("{o:?}"),
        }
    });
    h.check("fields: a formula of another shape follows", f.as_deref().is_some_and(|f| f.ends_with("!Fields.Value[4]")), format!("{f:?}"));
    let read = |doc: &Document| vsdx::write(doc, &WriteOptions::DEFAULT).ok().and_then(|b| vsdx::read(&b, &vsdx::Limits::VSDX).ok().map(|l| (b, l.doc)));
    let Some((bytes, back)) = read(&doc) else { return h.check("fields: written and read", false, String::new()) };
    let Some(p2) = back.pages().next() else { return };
    compare(h, "fields: the same after writing and reading", &back, p2, &want, &ids);
    h.check("fields: written again the same bytes", read(&back).is_some_and(|(b, _)| b == bytes), format!("{} bytes", bytes.len()));
    // a file with other marks: as Visio shows it, and unchanged in what it shows when written again
    // (the first shape has four rows: Plan, Plan, 60 mm, 12 mm)
    let mut odd = back;
    let Some(id) = want.iter().zip(&ids).find(|((_, w), _)| w.starts_with("PlanPlan")).map(|(_, id)| *id) else { return };
    let Some(s) = odd.all_shapes(Owner::Page(p2)).find(|&s| odd.shape(s).is_some_and(|x| x.id() == id)) else { return };
    let mut tx = odd.transaction("Marken");
    let r = tx.set_text(s, Some(field::marked("a {fld 3} b {fld 1} c {fld 0}")));
    tx.commit();
    let shows = |d: &Document| d.pages().next().and_then(|p| d.all_shapes(Owner::Page(p)).find(|&s| d.shape(s).is_some_and(|x| x.id() == id))).map(|s| (field::plain(d, s), counted(d, s)));
    let first = read(&odd).map(|x| x.1);
    let second = first.as_ref().and_then(read).map(|x| x.1);
    let (a, b) = (first.as_ref().and_then(shows), second.as_ref().and_then(shows));
    h.check("fields: marks out of order are read as Visio counts them", r.is_ok() && a.as_ref().is_some_and(|(x, y)| x == y && x == "a Plan b Plan c 60 mm") && a == b, format!("{a:?} {b:?}"));
}

/// --write-fields DIR: feldreihenfolge.vsdx
pub(crate) fn write(dir: &str) -> i32 {
    let bytes = match build().map(|(doc, _)| vsdx::write(&doc, &WriteOptions::DEFAULT)) {
        Ok(Ok(b)) => b,
        e => {
            crate::out(&format!("build: {:?}\n", e.map(|r| r.map(|b| b.len()))));
            return 1;
        }
    };
    let path = format!("{dir}/feldreihenfolge.vsdx");
    if !plat::write_file(&path, &bytes) {
        crate::out(&format!("cannot write {path}\n"));
        return 1;
    }
    crate::out(&format!("wrote {path}\n"));
    0
}

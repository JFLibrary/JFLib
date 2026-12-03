// tests of texts as numbers (textnum.rs, cellkind.rs, the comparisons, AND/OR, MIN/MAX)
//
// The expected values come from Visio 16 (16.0.14334, German), measured on 2026-12-03 with formulas
// set through its automation and the V and U it saved.  Every document is built here.

use alloc::string::String;
use alloc::vec;

use super::cellkind::{heal, kind, Kind};
use super::*;
use crate::names;
use crate::{
    Cell, CellAddr, CellError, DocKind, Document, Formula, Owner, Page, PageHeader, Row, RowKey, SecKey, Section, ShapeData,
    ShapeKind, ShapeRef, SheetRef, Strings, Unit, Value,
};

const MM: f64 = 1.0 / 25.4;
const PT: f64 = 1.0 / 72.0;
const DEG: f64 = core::f64::consts::PI / 180.0;

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-12 * b.abs().max(1.0)
}

#[test]
fn texts_that_are_numbers() {
    let cases: &[(&str, f64, Option<Unit>)] = &[
        // with and without a unit, spaces, case, a dot after the unit
        ("1pt", PT, Some(Unit::Points)), ("1 pt", PT, Some(Unit::Points)), (" 1PT ", PT, Some(Unit::Points)),
        ("1  pt", PT, Some(Unit::Points)), ("1 pt.", PT, Some(Unit::Points)), ("1 points", PT, Some(Unit::Points)),
        ("1", 1.0, None), ("5.", 5.0, None), (".5", 0.5, None), ("1.000", 1.0, None), ("0", 0.0, None),
        // both decimal signs, exponents, signs
        ("1.5pt", 1.5 * PT, Some(Unit::Points)), ("1,5pt", 1.5 * PT, Some(Unit::Points)), ("1,5", 1.5, None),
        ("1e1pt", 10.0 * PT, Some(Unit::Points)), ("1E-1", 0.1, None), ("-1pt", -PT, Some(Unit::Points)),
        ("- 1pt", -PT, Some(Unit::Points)), ("+1", 1.0, None), ("--1", 1.0, None),
        // units
        ("0.5 inches", 0.5, Some(Unit::Inches)), ("0.5in.", 0.5, Some(Unit::Inches)), ("0.5\"", 0.5, Some(Unit::Inches)),
        ("6'", 72.0, Some(Unit::Feet)), ("1yd", 36.0, Some(Unit::Yards)), ("1 mile", 63360.0, Some(Unit::Miles)),
        ("10 mm", 10.0 * MM, Some(Unit::Millimeters)), ("1 cm.", 10.0 * MM, Some(Unit::Centimeters)),
        ("1m", 1000.0 * MM, Some(Unit::Meters)), ("1 kilometer", 1e6 * MM, Some(Unit::Kilometers)),
        ("1p", 1.0 / 6.0, Some(Unit::Picas)), ("1d", 0.375 * MM, Some(Unit::Didots)), ("1c", 4.5 * MM, Some(Unit::Ciceros)),
        ("90deg", 90.0 * DEG, Some(Unit::Degrees)), ("90\u{b0}", 90.0 * DEG, Some(Unit::Degrees)), ("1 rad", 1.0, Some(Unit::Radians)),
        ("50%", 0.5, Some(Unit::Percent)), ("50 %", 0.5, Some(Unit::Percent)), ("1%%", 0.0001, Some(Unit::Percent)),
        ("1eh", 1.0 / 24.0, Some(Unit::Hours)), ("1 ew.", 7.0, Some(Unit::Weeks)), ("1 acre", 6_272_640.0, Some(Unit::Acres)),
        ("1dt", 1.0, Some(Unit::TextLength)), ("1 DL", 1.0, Some(Unit::DrawingLength)),
        // pairs
        ("1ft 6in", 18.0, Some(Unit::FeetInches)), ("6' 6\"", 78.0, Some(Unit::FeetInches)), ("1 ft 6", 18.0, Some(Unit::FeetInches)),
        ("6 ft 6 1/2 in", 78.5, Some(Unit::FeetInches)), ("1p6", 0.25, Some(Unit::PicasPoints)), ("1 p 6 pt", 0.25, Some(Unit::PicasPoints)),
        ("1c2", 14.0 * 0.375 * MM, Some(Unit::CicerosDidots)), ("45\u{b0} 30' 10\"", (45.5 + 10.0 / 3600.0) * DEG, Some(Unit::DegreesMinSec)),
        ("1 deg 30 min", 1.5 * DEG, Some(Unit::DegreesMinSec)), ("30 min", 0.5 * DEG, Some(Unit::DegreesMinSec)),
        // fractions and expressions
        ("1/2", 0.5, None), ("1 1/2", 1.5, None), ("1/2 in", 0.5, Some(Unit::Inches)), ("1 1/2 in", 1.5, Some(Unit::InchesFrac)),
        ("-1/2", -0.5, None), ("1-1/2", 0.5, None), ("2*3", 6.0, None), ("2^3", 8.0, None), ("=1pt", PT, Some(Unit::Points)),
        ("(1pt+1pt)*2", 4.0 * PT, Some(Unit::Points)), ("1pt+1mm", PT + MM, Some(Unit::Points)), ("1pt/1pt", 1.0, None),
        ("6ft 1/2in", 36.5, None), ("1ft -6in", 6.0, Some(Unit::Feet)), ("2020-01-02", 2017.0, None),
        ("TRUE", 1.0, None), ("true", 1.0, None), ("FALSE", 0.0, None),
    ];
    for &(t, want, unit) in cases {
        match text_number(t) {
            Some((x, u)) => {
                assert!(near(x, want), "{t}: {x} is not {want}");
                assert_eq!(u, unit, "{t}");
            }
            None => panic!("{t}: no number"),
        }
    }
}

#[test]
fn texts_that_are_none() {
    let long = "1".repeat(600);
    let deep = alloc::format!("{}1{}", "(".repeat(200), ")".repeat(200));
    let cases = [
        "", " ", "foo", "pt", "1foo", "1 foo", "1ptx", "1 pt x", "x1pt", "1pt2", "1pt 2pt", "1pt 2mm", "1in 2ft", "1pi", "1 p.", "1 DL.",
        "1.000,5", "1,000.5", "1 000", "1.2.3", "10.0.0.1", "1..2", "1. 5pt", "1 .5pt", "1 , 5 pt", "1.5.pt", "1e", "1e400", "inf", "nan",
        "1$", "5 EUR", "1 num", "12:30", "2. Januar 2020", "02.01.2020", "#FF0000", "#REF!", "Themed", "\t1pt", "1pt\n", "\u{a0}1pt",
        "50% 2", "1 1 1/2", "1/0", "(1", "1)", "()", "+", "=", "==1pt", "1;2", "Width", "YES", &long, &deep,
    ];
    for t in cases {
        assert_eq!(text_number(t), None, "{t}");
    }
}

// one shape with a User row: where formulas are tried
fn doc() -> (Document, SheetRef) {
    let mut doc = Document::new(DocKind::Drawing);
    let page = doc.insert_page(Page::new(PageHeader { id: 0, ..PageHeader::default() })).unwrap();
    let mut d = ShapeData::new(ShapeKind::Shape);
    let n = |doc: &mut Document, name: &str, v: Value| Cell::constant(doc.intern(name), v, None);
    d.sheet.cells = vec![
        n(&mut doc, "Width", Value::Num(2.0)), n(&mut doc, "Angle", Value::Num(0.0)), n(&mut doc, "LineWeight", Value::Num(0.25)),
        n(&mut doc, "LinePattern", Value::Num(3.0)), n(&mut doc, "FlipX", Value::Num(0.0)), n(&mut doc, "FillForegndTrans", Value::Num(0.0)),
        n(&mut doc, "FillForegnd", Value::Num(4.0)), n(&mut doc, "DropOnPageScale", Value::Num(1.0)), n(&mut doc, "Comment", Value::Absent),
    ];
    let t = doc.intern("1pt");
    let f = doc.intern("foo");
    let mut user = Section::new(SecKey::one(names::USER));
    for (name, v) in [("T", Value::Text(t)), ("F", Value::Text(f)), ("E", Value::Text(doc.intern(""))), ("V", Value::Num(1.0)), ("N", Value::Absent)] {
        let mut r = Row::new(RowKey::Named(doc.intern(name)));
        r.cells = vec![Cell::constant(names::VALUE, v, None)];
        user.rows.push(r);
    }
    d.sheet.sections.push(user);
    let mut scratch = Section::new(SecKey::one(doc.intern("Scratch")));
    let mut r = Row::new(RowKey::Index(0));
    r.cells = vec![n(&mut doc, "A", Value::Num(0.0)), n(&mut doc, "X", Value::Num(0.0))];
    scratch.rows.push(r);
    d.sheet.sections.push(scratch);
    let slot = doc.page_mut(page).unwrap().shapes.insert(None, 1, d).unwrap();
    (doc, SheetRef::Shape(ShapeRef { owner: Owner::Page(page), slot }))
}

fn user(doc: &Document, name: &str) -> CellAddr {
    CellAddr::row(SecKey::one(names::USER), RowKey::Named(doc.sym(name).unwrap()), names::VALUE)
}

fn at(doc: &Document, cell: &str) -> CellAddr {
    match cell {
        "User.V" => user(doc, "V"),
        "Scratch.A" | "Scratch.X" => {
            CellAddr::row(SecKey::one(doc.sym("Scratch").unwrap()), RowKey::Index(0), doc.sym(&cell[8..]).unwrap())
        }
        _ => CellAddr::single(doc.sym(cell).unwrap()),
    }
}

// the formula in the cell, recalculated -> V (text form), U, E
fn put(doc: &mut Document, s: SheetRef, cell: &str, f: &str) -> (Value, String, Option<Unit>, Option<CellError>) {
    let a = at(doc, cell);
    let mut eng = Engine::new();
    let _ = eng.calculate(doc);
    let mut tx = doc.transaction("f");
    tx.set_formula(s, &a, f).unwrap();
    eng.recalc_cells(&mut tx, &[(s, a)]).unwrap();
    tx.commit();
    let r = doc.resolve(s, &a);
    let text = r.value().text().map_or(String::new(), |t| String::from(doc.str(t)));
    (r.value(), text, r.unit(), r.error().and_then(|e| CellError::parse(doc.str(e))))
}

#[test]
fn a_text_in_a_cell_of_numbers_is_the_number() {
    let cases: &[(&str, &str, f64, Option<Unit>)] = &[
        ("LineWeight", r#""1pt""#, PT, Some(Unit::Points)),
        ("LineWeight", r#"INDEX(1,"1pt;1.5pt;1.5pt")"#, 1.5 * PT, Some(Unit::Points)),
        ("LineWeight", r#"GUARD(INDEX(0,"1,5 mm;2"))"#, 1.5 * MM, Some(Unit::Millimeters)),
        ("LineWeight", r#"IF(TRUE,"1pt","2pt")"#, PT, Some(Unit::Points)),
        ("LineWeight", "User.T", PT, Some(Unit::Points)),
        ("LineWeight", r#""1"&"pt""#, PT, Some(Unit::Points)),
        ("LineWeight", r#""1""#, 1.0, None),
        ("LineWeight", r#""90deg""#, 90.0 * DEG, None),
        ("Scratch.X", r#""1pt""#, PT, Some(Unit::Points)),
        ("Angle", r#""90 deg""#, 90.0 * DEG, Some(Unit::Degrees)),
        ("Angle", r#""1pt""#, PT, None),
        ("LinePattern", r#""2.7""#, 2.0, None),
        ("LinePattern", r#""1pt""#, 0.0, None),
        ("FlipX", r#""1pt""#, 1.0, None),
        ("FillForegndTrans", r#""50%""#, 0.5, None),
        ("DropOnPageScale", r#""50%""#, 0.5, None),
        ("FillForegnd", r#""2""#, 2.0, None),
        ("FillForegnd", r#""foo""#, 0.0, None),
    ];
    for &(cell, f, want, unit) in cases {
        let (mut d, s) = doc();
        let (v, text, u, e) = put(&mut d, s, cell, f);
        assert!(v.num().is_some_and(|x| near(x, want)), "{cell} = {f}: {v:?} {text}");
        assert_eq!((u, e), (unit, None), "{cell} = {f}");
    }
    // the engine's answer for the cell is that number too
    let (mut d, s) = doc();
    put(&mut d, s, "LineWeight", r#"INDEX(0,"1pt;2pt")"#);
    let a = at(&d, "LineWeight");
    assert_eq!(Engine::new().evaluate(&d, s, &a), Outcome::Value(Val::Num(PT)));
}

#[test]
fn a_text_that_is_no_number_leaves_the_value() {
    for (cell, f, old) in [
        ("LineWeight", r#""foo""#, 0.25), ("LineWeight", r#""""#, 0.25), ("LineWeight", r#""1 foo""#, 0.25), ("LineWeight", "User.E", 0.25),
        ("LinePattern", r#""foo""#, 3.0), ("FillForegndTrans", r#""2""#, 0.0), ("Width", r#"INDEX(5,"1pt;2pt")"#, 2.0),
    ] {
        let (mut d, s) = doc();
        let (v, _, _, e) = put(&mut d, s, cell, f);
        assert_eq!((v, e), (Value::Num(old), Some(CellError::Value)), "{cell} = {f}");
    }
}

// what a formula reads from a cell in error: the value the cell kept, without an error
#[test]
fn readers_of_a_cell_in_error_get_its_value() {
    // the cell's formula, the error it leaves, and what ISERR, ISERRNA and ISERRVALUE say
    let sources = [
        (r#""foo""#, CellError::Value, [1.0, 0.0, 1.0]), (r#""""#, CellError::Value, [1.0, 0.0, 1.0]),
        (r#""foo"+1"#, CellError::Value, [1.0, 0.0, 1.0]), ("User.F", CellError::Value, [1.0, 0.0, 1.0]),
        ("1/0", CellError::DivZero, [1.0, 0.0, 0.0]), ("SQRT(-1)", CellError::Num, [1.0, 0.0, 0.0]),
        ("REF()", CellError::Ref, [1.0, 0.0, 0.0]), ("NA()", CellError::NotAvailable, [0.0, 1.0, 0.0]),
    ];
    for (f, err, [is_err, is_na, is_value]) in sources {
        let (mut d, s) = doc();
        let (v, _, _, e) = put(&mut d, s, "Width", f);
        assert_eq!((v, e), (Value::Num(2.0), Some(err)), "{f}");
        let readers = [
            ("Width", 2.0), ("Width+1", 3.0), ("Width*2", 4.0), ("Width=2", 1.0), ("IF(Width,1,2)", 1.0),
            ("MAX(Width,1)", 2.0), ("IFERROR(1/0,Width)", 2.0),
            // the error itself: where the reference arrives as it is
            ("ISERR(Width)", is_err), ("ISERR((Width))", is_err), ("ISERR(+Width)", is_err), ("ISERR(Sheet.1!Width)", is_err),
            ("ISERR(IF(TRUE,Width,0))", is_err), ("ISERROR(Width)", 1.0), ("ISERRNA(Width)", is_na), ("ISERRVALUE(Width)", is_value),
            ("IFERROR(Width,5)", 5.0), ("IFERROR((Width),5)", 5.0), ("ISERR(IFERROR(Width,1/0))", 1.0),
            // not through an operator or a function
            ("ISERR(Width+1)", 0.0), ("ISERROR(Width+1)", 0.0), ("IFERROR(Width+1,5)", 3.0), ("ISERR(MAX(Width,1))", 0.0),
            ("ISERR(INT(Width))", 0.0), ("ISERRVALUE(Width+1)", 0.0), ("ISERRNA(Width+1)", 0.0),
            (r#"ISERR(Width&"x")"#, 0.0), ("ISERR(IF(Width,1,0))", 0.0), ("ISERR(IF(Width=0,1))", 0.0),
        ];
        for (r, want) in readers {
            // from the stored cell, and with the cell computed in the same run
            let (v, _, _, e) = put(&mut d, s, "User.V", r);
            assert_eq!((v, e), (Value::Num(want), None), "{f}: {r}");
            let mut fresh = Engine::new();
            let all = fresh.calculate(&d);
            assert_eq!(all.get(s, &user(&d, "V")), Some(&Outcome::Value(Val::Num(want))), "{f}: {r}, all");
        }
        assert_eq!(Engine::new().evaluate(&d, s, &at(&d, "Width")), Outcome::Value(Val::Num(2.0)), "{f}");
    }
    // a value cell keeps a text, which is no error; a number in it stays as any other value
    let (mut d, s) = doc();
    let (v, _, _, e) = put(&mut d, s, "User.V", "1/0");
    assert_eq!((v, e), (Value::Num(1.0), Some(CellError::DivZero)));
    put(&mut d, s, "Scratch.A", r#"User.V&"x""#);
    assert_eq!(d.resolve(s, &at(&d, "Scratch.A")).value().text().map(|t| d.str(t)), Some("1x"));
}

#[test]
fn cells_of_texts_keep_them() {
    for (cell, f, want, unit) in [
        ("User.V", r#""1pt""#, "1pt", Some(Unit::Str)), ("User.V", "User.T", "1pt", Some(Unit::Str)), ("User.V", r#""1 foo""#, "1 foo", Some(Unit::Str)),
        ("Scratch.A", r#""1pt""#, "1pt", Some(Unit::Str)), ("User.V", r#"LEFT("12pt",2)"#, "12", Some(Unit::Str)), ("Comment", r#""1pt""#, "1pt", None),
    ] {
        let (mut d, s) = doc();
        let (_, text, u, e) = put(&mut d, s, cell, f);
        assert_eq!((text.as_str(), u, e), (want, unit, None), "{cell} = {f}");
    }
    // a number after a text: the STR mark goes
    let (mut d, s) = doc();
    put(&mut d, s, "User.V", r#""1pt""#);
    let (v, _, u, _) = put(&mut d, s, "User.V", r#""1pt"*2"#);
    assert!(v.num().is_some_and(|x| near(x, 2.0 * PT)));
    assert_eq!(u, None);
}

#[test]
fn texts_in_expressions() {
    let (d, s) = doc();
    let mut eng = Engine::new();
    let probe = user(&d, "V");
    let mut ev = |f: &str| match eng.evaluate_text(&d, s, &probe, f) {
        Ok(Outcome::Value(v)) => v,
        o => panic!("{f}: {o:?}"),
    };
    let cases: &[(&str, f64)] = &[
        (r#""1pt"*2"#, 2.0 * PT), (r#""1pt"+1mm"#, PT + MM), (r#""10mm"+"1cm""#, 20.0 * MM), (r#"-"1pt""#, -PT), (r#""1pt"/1pt"#, 1.0),
        (r#""1,5"*2"#, 3.0), (r#""50%"+0"#, 0.5), (r#""TRUE"+1"#, 2.0), (r#"("1"&"2")+1"#, 13.0), ("User.T*2", 2.0 * PT), ("User.N+1", 1.0),
        (r#"INDEX(0,"1pt;2pt")*2"#, 2.0 * PT), (r#"INT("3.7")"#, 3.0), (r#"ABS("-1pt")"#, PT), (r#"SUM("1pt","2pt")"#, 3.0 * PT),
        // comparisons: as numbers, a text that is none is 0
        (r#""1pt"=1pt"#, 1.0), (r#""1pt"="1 pt""#, 1.0), (r#""1.0"="1""#, 1.0), (r#""2"<"10""#, 1.0), (r#""1ft"="12in""#, 1.0),
        (r#""foo"="bar""#, 1.0), (r#""foo"<>"bar""#, 0.0), (r#""foo"=1"#, 0.0), (r#""a"<1"#, 1.0), (r#""-1"<"foo""#, 1.0), (r#"""=0"#, 1.0),
        (r#"User.F="""#, 1.0), ("User.T=User.F", 0.0), (r#"STRSAME("foo","bar")"#, 0.0), (r#"STRSAME("1pt","1 pt")"#, 0.0),
        // AND and OR from the left as far as needed, MIN and MAX pass over what is no number
        (r#"AND(0,"")"#, 0.0), (r#"OR(1,"foo")"#, 1.0), ("AND(0,1/0)", 0.0), (r#"AND("1pt","1")"#, 1.0), (r#"MIN("foo",5)"#, 5.0),
        (r#"MAX("",-1)"#, -1.0), (r#"MIN("foo","bar")"#, 0.0), (r#"MIN("1pt","2pt")"#, PT), (r#"IFERROR("foo"*1,3)"#, 3.0),
        (r#"IF("0",1,2)"#, 2.0), (r#"ISERRVALUE("foo"*1)"#, 1.0),
    ];
    for &(f, want) in cases {
        match ev(f) {
            Val::Num(x) => assert!(near(x, want), "{f}: {x} is not {want}"),
            v => panic!("{f}: {v:?}"),
        }
    }
    for f in [
        r#""foo"*2"#, r#"""+1"#, r#"-"""#, r#""1 foo"+1"#, "User.E+1", r#"IF("",1,2)"#, r#"IF("foo",1,2)"#, r#"AND("",0)"#, r#"OR("",1)"#, r#"NOT("foo")"#,
        r#"SUM("foo",1)"#, r#"ABS("")"#, r#"INDEX("foo","a;b")"#,
    ] {
        assert_eq!(ev(f), Val::Err(CellError::Value), "{f}");
    }
    assert_eq!(ev(r#"(1/0)="foo""#), Val::Err(CellError::DivZero));
}

// what a file of an older version holds: the text of the result where the number belongs
#[test]
fn old_text_results_become_numbers() {
    let mut st = Strings::new();
    let mut cell = |text: &str, unit, formula| Cell { name: names::LINE_WEIGHT, value: Value::Text(st.intern(text)), formula, unit, error: None, stale: false };
    let expr = Formula::Inherited;
    let mut a = cell("1pt", Some(Unit::Points), expr);
    let mut b = cell("1,5 mm", None, expr);
    let mut c = cell("foo", None, expr);
    let mut d = cell("1pt", Some(Unit::Points), Formula::Absent);
    let mut e = cell("Themed", None, expr);
    let mut f = cell("1pt", Some(Unit::Str), expr);
    for x in [&mut a, &mut b, &mut c, &mut d, &mut e] {
        heal(None, "LineWeight", x, &st);
    }
    heal(Some("User"), "Value", &mut f, &st);
    assert_eq!((a.value, a.unit), (Value::Num(PT), Some(Unit::Points)));
    assert!(b.value.num().is_some_and(|x| near(x, 1.5 * MM)));
    assert_eq!(b.unit, Some(Unit::Millimeters));
    for x in [c, d, e, f] {
        assert!(x.value.text().is_some(), "{x:?}");
    }
}

#[test]
fn kinds_of_cells() {
    for (sec, cell, want) in [
        (None, "PinX", Kind::Length), (None, "TxtAngle", Kind::Angle), (None, "LockWidth", Kind::Whole), (None, "NoObjHandles", Kind::Truth),
        (None, "LineColor", Kind::Color), (None, "Comment", Kind::Other), (None, "EventDblClick", Kind::Other), (None, "Nope", Kind::Other),
        (Some("User"), "Value", Kind::Any), (Some("User"), "Prompt", Kind::Other), (Some("Property"), "Type", Kind::Whole),
        (Some("Scratch"), "D", Kind::Any), (Some("Geometry"), "D", Kind::Number), (Some("Geometry"), "E", Kind::Other),
        (Some("Character"), "Size", Kind::Length), (Some("Character"), "Font", Kind::Other), (Some("Layer"), "Name", Kind::Other),
        // a cell's name alone does not decide
        (Some("Layer"), "Color", Kind::Color), (None, "Color", Kind::Other), (Some("Connection"), "Type", Kind::Whole),
    ] {
        assert_eq!(kind(sec, cell), want, "{sec:?} {cell}");
    }
}

// tests of the text fields (cargo test -p jflib-diagram-core --lib field)
//
//   format pictures for numbers (units, groups, decimals, sections, percent), dates and texts in
//   two locales; a new field shows its value at once, in the text the renderer lays out, and
//   follows the cell it reads (a resized shape, undo and redo); page and shape information;
//   the document's properties, the clock and the file (NOW, CREATOR, FILENAME ...); fields
//   count in TEXTHEIGHT; positions inside the text; Visio's fields with their text inside
//
// Every document is built here; nothing comes from a Visio file.

use alloc::string::String;
use alloc::vec::Vec;

use super::*;
use crate::formula::{Input, Outcome, Val};
use crate::render::{build, ApproxMeasure, ItemKind, Options};
use crate::{DocKind, Owner, Page, PageHeader, PageRef, Part};

fn de() -> Env {
    Env {
        decimal: ',',
        group: '.',
        months: ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"],
        days: ["Sonntag", "Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag"],
        date: "dd.MM.yyyy",
        ..Env::default()
    }
}

fn num(x: f64, u: Option<Unit>, pic: &str, env: &Env) -> String {
    format(&Shown::Num(x, u, ), pic, env)
}

#[test]
fn numbers() {
    let en = Env::default();
    let de = de();
    // a length in its cell's unit
    assert_eq!(num(1.0, Some(Unit::Millimeters), "0.00 u", &en), "25.40 mm");
    assert_eq!(num(1.0, Some(Unit::Millimeters), "0.00 u", &de), "25,40 mm");
    assert_eq!(num(1.0, Some(Unit::Millimeters), "0 u", &de), "25 mm");
    assert_eq!(num(1.0, Some(Unit::Millimeters), "0.# U", &en), "25.4 MM");
    assert_eq!(num(1.0, Some(Unit::Millimeters), "0.00", &en), "25.40");
    assert_eq!(num(2.5, Some(Unit::Inches), "0.0u", &en), "2.5in");
    // an angle in degrees
    assert_eq!(num(core::f64::consts::FRAC_PI_2, Some(Unit::Degrees), "0 u", &de), "90 °");
    // groups, optional decimals, leading zeros
    assert_eq!(num(12345.678, None, "#,##0.0", &en), "12,345.7");
    assert_eq!(num(12345.678, None, "#,##0.0", &de), "12.345,7");
    assert_eq!(num(3.5, None, "0.##", &en), "3.5");
    assert_eq!(num(3.0, None, "0.##", &en), "3");
    assert_eq!(num(7.0, None, "000", &en), "007");
    assert_eq!(num(0.25, None, "#.00", &en), ".25");
    // signs and sections
    assert_eq!(num(-2.0, None, "0.0", &en), "-2.0");
    assert_eq!(num(-2.0, None, "0.0;(0.0)", &en), "(2.0)");
    assert_eq!(num(0.0, None, "0.0;(0.0);\"null\"", &en), "null");
    assert_eq!(num(-0.0001, None, "0.0", &en), "0.0");
    // percent, literal text
    assert_eq!(num(0.125, None, "0.0%", &en), "12.5%");
    assert_eq!(num(4.0, None, "\"Nr. \"0", &de), "Nr. 4");
    // the general format
    assert_eq!(num(1.0, Some(Unit::Millimeters), "", &de), "25,4 mm");
    assert_eq!(num(5.0, None, "", &en), "5");
    assert_eq!(num(1.0 / 3.0, None, "", &en), "0.3333");
    assert_eq!(num(1.0, Some(Unit::Bool), "", &en), "TRUE");
}

// (JD31, Visio check) rounded as Visio rounds: at 15 significant digits, halves away from zero; a
// wall 365 mm thick puts its axis 182.5 mm in, and Visio shows a dimension of 3682.5 mm as 3683
#[test]
fn numbers_round_halves_away_from_zero() {
    let en = Env::default();
    assert_eq!(num(3682.5 / 25.4, Some(Unit::Millimeters), "0", &en), "3683");
    assert_eq!(num(3682.5, None, "0", &en), "3683");
    assert_eq!(num(2.5, None, "0", &en), "3");
    assert_eq!(num(-2.5, None, "0", &en), "-3");
    assert_eq!(num(0.5, None, "0", &en), "1");
    assert_eq!(num(0.125, None, "0.00", &en), "0.13");
    // 9.99499999999999957 in binary, 9.995 at 15 digits
    assert_eq!(num(9.995, None, "0.00", &en), "10.00");
    assert_eq!(num(99999.5, None, "#,##0", &en), "100,000");
    assert_eq!(num(0.0004, None, "0.000", &en), "0.000");
    assert_eq!(num(0.0005, None, "0.000", &en), "0.001");
    assert_eq!(num(1e-20, None, "0.00", &en), "0.00");
    assert_eq!(num(1.5e20, None, "0", &en), "150000000000000000000");
    assert_eq!(num(0.0, None, "0.0", &en), "0.0");
}

#[test]
fn dates() {
    let en = Env::default();
    let de = de();
    // Thursday, 19 November 2026, 14:05:09
    let d = ole_days(2026, 11, 19, 14, 5, 9);
    assert_eq!(civil(d), (2026, 11, 19, 14, 5, 9, 4));
    assert_eq!(ole_days(1899, 12, 30, 0, 0, 0), 0.0);
    assert_eq!(ole_days(1970, 1, 1, 0, 0, 0), 25_569.0);
    assert_eq!(format(&Shown::Num(d, Some(Unit::Date)), "{{dd.MM.yyyy}}", &de), "19.11.2026");
    assert_eq!(format(&Shown::Num(d, Some(Unit::Date)), "{{dddd, d. MMMM yyyy}}", &de), "Donnerstag, 19. November 2026");
    assert_eq!(format(&Shown::Num(d, Some(Unit::Date)), "{{ddd, MMM d}}", &en), "Thu, Nov 19");
    assert_eq!(format(&Shown::Num(d, Some(Unit::Date)), "{{HH:mm:ss}}", &de), "14:05:09");
    assert_eq!(format(&Shown::Num(d, Some(Unit::Date)), "{{h:mm tt}}", &en), "2:05 PM");
    assert_eq!(format(&Shown::Num(d, Some(Unit::Date)), "am {{d.M.yy}}", &de), "am 19.11.26");
    assert_eq!(format(&Shown::Num(d, Some(Unit::Date)), "{{yyyy-MM-dd'T'HH}}", &en), "2026-11-19T14");
    // the general format of a date
    assert_eq!(format(&Shown::Num(d, Some(Unit::Date)), "", &en), "11/19/2026");
    assert_eq!(format(&Shown::Num(d, Some(Unit::Date)), "", &de), "19.11.2026");
    // late in a day rounds into the next one
    assert_eq!(civil(ole_days(2026, 12, 31, 23, 59, 59) + 0.9 / 86_400.0).0, 2027);
}

#[test]
fn texts() {
    let en = Env::default();
    assert_eq!(format(&Shown::Text("Ablauf"), "@", &en), "Ablauf");
    assert_eq!(format(&Shown::Text("Ablauf"), "@+", &en), "ABLAUF");
    assert_eq!(format(&Shown::Text("Ablauf"), "@-", &en), "ablauf");
    assert_eq!(format(&Shown::Text("Ablauf"), "", &en), "Ablauf");
    assert_eq!(format(&Shown::Text("Ablauf"), "\"Seite: \"@", &en), "Seite: Ablauf");
    assert_eq!(format(&Shown::Nothing, "0.0", &en), "");
    assert_eq!(cached("<fld IX='0'>12.11.2026 &amp; mehr</fld>").as_deref(), Some("12.11.2026 & mehr"));
    assert_eq!(cached("<fld IX='1'/>").as_deref(), Some(""));
    assert_eq!(cached("<x/>"), None);
}

// ---- documents

struct Fx {
    doc: Document,
    eng: Engine,
    page: PageRef,
    shape: ShapeRef,
}

fn fx(text: Option<&str>) -> Fx {
    let mut doc = Document::new(DocKind::Drawing);
    let mut ph = PageHeader { id: 0, ..PageHeader::default() };
    ph.name_u = Some(doc.intern("Page-1"));
    ph.name = Some(doc.intern("Ablauf"));
    let page = doc.insert_page(Page::new(ph)).unwrap();
    let mut eng = Engine::new();
    let mut tx = doc.transaction("Rechteck");
    let shape = crate::ops::new_shape(&mut tx, &mut eng, Owner::Page(page), crate::ops::Basic::Rectangle, [1.0, 1.0], [3.0, 2.0]).unwrap();
    if let Some(t) = text {
        crate::ops::set_text(&mut tx, &mut eng, shape, Text::plain(t)).unwrap();
    }
    tx.commit();
    Fx { doc, eng, page, shape }
}

impl Fx {
    fn add(&mut self, at: Option<usize>, spec: &Spec) -> (u32, crate::Change) {
        let mut tx = self.doc.transaction("Feld");
        let ix = insert(&mut tx, &mut self.eng, self.shape, at, spec).unwrap();
        (ix, tx.commit().unwrap())
    }

    fn text(&self) -> String {
        plain(&self.doc, self.shape)
    }

    // the text the renderer lays out
    fn drawn(&self) -> String {
        let d = build(&self.doc, self.page, &mut ApproxMeasure, &Options::default());
        let mut s = String::new();
        for it in &d.items {
            if let ItemKind::Text(t) = &it.kind {
                for r in &t.runs {
                    s.push_str(&r.text);
                }
            }
        }
        s
    }
}

const WIDTH_MM: Spec = Spec { formula: "Width", format: "0.0 u", unit: Some(Unit::Millimeters), kind: Kind::Number };

#[test]
fn a_new_field_shows_its_value_and_follows() {
    let mut f = fx(Some("Breite\n"));
    let (ix, mut change) = f.add(None, &WIDTH_MM);
    assert_eq!(ix, 0);
    // on a line of its own, in front of the end mark; the Field row as Visio keeps it
    assert_eq!(f.text(), "Breite\n50.8 mm\n");
    let sheet = SheetRef::Shape(f.shape);
    let v = f.doc.resolve(sheet, &field_addr(0, names::VALUE));
    assert_eq!(v.formula(), crate::Formula::Expr(f.doc.sym("Width").unwrap()));
    assert_eq!(v.unit(), Some(Unit::Millimeters));
    assert_eq!(picture(&f.doc, sheet, 0), "0.0 u");
    assert_eq!(f.doc.resolve(sheet, &field_addr(0, names::TYPE)).num(), Some(2.0));
    assert!(f.drawn().contains("50.8 mm"), "{}", f.drawn());
    // the shape gets wider: the field follows
    let mut tx = f.doc.transaction("Breite");
    let w = tx.single("Width");
    f.eng.user_set(&mut tx, sheet, &w, Input::Length(3.0, Unit::Inches)).unwrap();
    let mut wider = tx.commit().unwrap();
    assert_eq!(f.text(), "Breite\n76.2 mm\n");
    assert!(f.drawn().contains("76.2 mm"));
    // undo and redo
    assert!(wider.undo(&mut f.doc));
    assert_eq!(f.text(), "Breite\n50.8 mm\n");
    assert!(change.undo(&mut f.doc));
    assert_eq!(f.text(), "Breite\n");
    assert!(f.doc.rows(sheet, SecKey::one(names::FIELD)).is_empty());
    assert!(change.redo(&mut f.doc));
    assert_eq!(f.text(), "Breite\n50.8 mm\n");
}

#[test]
fn fields_at_a_position_and_in_an_empty_text() {
    let mut f = fx(Some("Seite  von \n"));
    let page = Spec { formula: "PAGENUMBER()", format: "0", unit: None, kind: Kind::Number };
    let count = Spec { formula: "PAGECOUNT()", format: "0", unit: None, kind: Kind::Number };
    f.add(Some(6), &page);
    assert_eq!(f.text(), "Seite 1 von \n");
    // a position after the first field: it counts with the text it shows
    f.add(Some(12), &count);
    assert_eq!(f.text(), "Seite 1 von 1\n");
    // a position inside a field goes behind it
    let name = Spec { formula: "PAGENAME()", format: "@+", unit: None, kind: Kind::Text };
    f.add(Some(7), &name);
    assert_eq!(f.text(), "Seite 1ABLAUF von 1\n");
    let segs = segments(&f.doc, f.shape);
    assert_eq!(segs.len(), 6, "{segs:?}");
    // an empty text: the field alone
    let mut g = fx(None);
    g.add(None, &Spec { formula: "ID()", format: "\"#\"0", unit: None, kind: Kind::Number });
    assert_eq!(g.text(), alloc::format!("#{}", g.doc.shape(g.shape).unwrap().id()));
}

#[test]
fn shape_and_custom_fields() {
    let mut f = fx(None);
    f.add(None, &Spec { formula: "NAME()", format: "@", unit: None, kind: Kind::Text });
    let name = f.doc.shape(f.shape).unwrap().name();
    assert_eq!(f.text(), name);
    let mut g = fx(None);
    g.add(None, &Spec { formula: "\"Fläche: \"&Width*Height*645.16&\" mm²\"", format: "", unit: None, kind: Kind::Text });
    assert!(g.text().starts_with("Fläche: 1290.3"), "{}", g.text());
    // an angle in degrees
    let mut h = fx(None);
    h.add(None, &Spec { formula: "Angle", format: "0 u", unit: Some(Unit::Degrees), kind: Kind::Number });
    assert_eq!(h.text(), "0 °");
}

// an empty Format shows nothing in Visio 16: the general formats are written by Visio's codes
#[test]
fn the_general_format_has_a_picture() {
    let mut f = fx(None);
    let plain_fmt = |formula: &'static str, unit: Option<Unit>, kind: Kind| Spec { formula, format: "", unit, kind };
    f.doc.fields = Env { now: ole_days(2026, 12, 3, 10, 0, 0), ..de() };
    f.add(None, &plain_fmt("PAGENUMBER()", None, Kind::Number));
    f.add(None, &plain_fmt("25.4 mm", Some(Unit::Millimeters), Kind::Number));
    f.add(None, &plain_fmt("NOW()", Some(Unit::Date), Kind::Date));
    f.add(None, &plain_fmt("PAGENAME()", None, Kind::Text));
    assert_eq!(f.text(), "1
25,4 mm
03.12.2026
Ablauf");
    let pics: Vec<&str> = (0..4).map(|ix| picture(&f.doc, SheetRef::Shape(f.shape), ix)).collect();
    assert_eq!(pics, ["esc(1)", "esc(1)", "{<200>}", "@"]);
}

#[test]
fn clock_file_and_properties() {
    let mut f = fx(None);
    // nothing known yet: the field keeps what it had
    let now = Spec { formula: "NOW()", format: "{{dd.MM.yyyy HH:mm}}", unit: Some(Unit::Date), kind: Kind::Date };
    f.add(None, &now);
    assert_eq!(f.text(), "30.12.1899 00:00");
    // with the app's clock
    let mut g = fx(None);
    g.doc.fields.now = ole_days(2026, 11, 19, 9, 30, 0);
    g.add(None, &now);
    assert_eq!(g.text(), "19.11.2026 09:30");
    // the file
    let mut h = fx(None);
    h.doc.fields.path = String::from("C:\\Pläne\\Netz.vsdx");
    h.add(None, &Spec { formula: "FILENAME()", format: "", unit: None, kind: Kind::Text });
    h.add(Some(0), &Spec { formula: "DIRECTORY()", format: "", unit: None, kind: Kind::Text });
    assert_eq!(h.text(), "C:\\Pläne\\Netz.vsdx");
    // (JD31) a drawing not saved yet: empty, not a kept value
    let mut e = fx(None);
    e.add(None, &Spec { formula: "\"[\"&DIRECTORY()&FILENAME()&\"]\"", format: "", unit: None, kind: Kind::Text });
    assert_eq!(e.text(), "[]");
    // the document's properties (UTC, shown in local time)
    let mut p = fx(None);
    let core = "<?xml version='1.0'?><cp:coreProperties xmlns:cp='x' xmlns:dc='y' xmlns:dcterms='z'><dc:title>Netzplan &amp; Räume</dc:title><dc:creator>J. F.</dc:creator><cp:keywords/><dcterms:created xsi:type='dcterms:W3CDTF'>2026-11-01T08:00:00Z</dcterms:created><dcterms:modified>2026-11-02T10:15:00+01:00</dcterms:modified></cp:coreProperties>";
    let app = "<Properties><Company>JF</Company><Manager>M</Manager></Properties>";
    for (name, ct, data) in [("/docProps/core.xml", "application/vnd.openxmlformats-package.core-properties+xml", core), ("/docProps/app.xml", "application/vnd.openxmlformats-officedocument.extended-properties+xml", app)] {
        let part = Part { name: p.doc.intern(name), content_type: p.doc.intern(ct), rel_type: p.doc.intern(""), data: Vec::from(data.as_bytes()) };
        p.doc.parts.push(part);
    }
    p.doc.fields.utc_offset = 1.0 / 24.0;
    let pr = props(&p.doc);
    assert_eq!((pr.title.as_str(), pr.creator.as_str(), pr.keywords.as_str(), pr.company.as_str()), ("Netzplan & Räume", "J. F.", "", "JF"));
    p.add(None, &Spec { formula: "TITLE()&\" (\"&CREATOR()&\", \"&COMPANY()&\")\"", format: "", unit: None, kind: Kind::Text });
    assert_eq!(p.text(), "Netzplan & Räume (J. F., JF)");
    let mut q = p;
    let created = Spec { formula: "DOCCREATION()", format: "{{dd.MM.yyyy HH:mm}}", unit: Some(Unit::Date), kind: Kind::Date };
    let saved = Spec { formula: "DOCLASTSAVE()", format: "{{HH:mm}}", unit: Some(Unit::Date), kind: Kind::Date };
    q.add(None, &created);
    q.add(None, &saved);
    assert_eq!(q.text(), "Netzplan & Räume (J. F., JF)\n01.11.2026 09:00\n10:15");
}

#[test]
fn fields_count_in_text_sizes() {
    let mut f = fx(None);
    let sheet = SheetRef::Shape(f.shape);
    let probe = |f: &mut Fx| match f.eng.evaluate_text(&f.doc, sheet, &CellAddr::single(names::WIDTH), "TEXTWIDTH(TheText)") {
        Ok(Outcome::Value(Val::Num(w))) => w,
        o => panic!("{o:?}"),
    };
    let empty = probe(&mut f);
    f.add(None, &Spec { formula: "\"eine längere Zeile Text\"", format: "", unit: None, kind: Kind::Text });
    assert!(probe(&mut f) > empty + 0.5, "{} {}", probe(&mut f), empty);
    match f.eng.evaluate_text(&f.doc, sheet, &CellAddr::single(names::WIDTH), "SHAPETEXT(TheText)") {
        Ok(Outcome::Value(Val::Str(s))) => assert_eq!(&*s, "eine längere Zeile Text"),
        o => panic!("{o:?}"),
    }
}

#[test]
fn visio_fields_keep_their_text() {
    let mut f = fx(None);
    let x = f.doc.intern("<fld IX='0'>19.11.2026</fld>");
    let mut tx = f.doc.transaction("Text");
    let t = Text { items: alloc::vec![TextItem::Chars("Stand: ".into()), TextItem::Other(x), TextItem::Chars("\n".into())], ..Text::default() };
    crate::ops::set_text(&mut tx, &mut f.eng, f.shape, t).unwrap();
    tx.commit();
    assert_eq!(f.text(), "Stand: 19.11.2026\n");
    assert!(f.drawn().contains("19.11.2026"));
    // a new field behind it
    f.add(None, &Spec { formula: "PAGENAME()", format: "", unit: None, kind: Kind::Text });
    assert_eq!(f.text(), "Stand: 19.11.2026\nAblauf\n");
}

#[test]
fn field_marks_in_written_text() {
    // (JD15) "{fld N}" is the mark of Field row N; anything else stays characters
    let t = marked("Länge: {fld 0} / {fld 12}");
    assert_eq!(
        t.items,
        alloc::vec![TextItem::Chars("Länge: ".into()), TextItem::Field(0), TextItem::Chars(" / ".into()), TextItem::Field(12)]
    );
    assert_eq!(marks(&t), alloc::vec![0, 12]);
    assert_eq!(marked("{fld 3}").items, alloc::vec![TextItem::Field(3)]);
    for plain in ["", "{fld}", "{fld x}", "{fld 1", "a {b} c", "{fld -1}", "{FLD 1}"] {
        assert_eq!(marked(plain).items, alloc::vec![TextItem::Chars(plain.into())], "{plain}");
        assert!(marks(&marked(plain)).is_empty());
    }
    // a "{" before a mark stays a character
    assert_eq!(marked("{{fld 2}}").items, alloc::vec![TextItem::Chars("{".into()), TextItem::Field(2), TextItem::Chars("}".into())]);
    // (JD28) "{cp N}" starts the run of Character row N; not a field.  The first run is marked too
    // (Visio 16 misplaces the runs otherwise); one that is there already stays alone
    let t = marked("{fld 0}\n{cp 1}{fld 1}");
    assert_eq!(t.items, alloc::vec![TextItem::Cp(0), TextItem::Field(0), TextItem::Chars("\n".into()), TextItem::Cp(1), TextItem::Field(1)]);
    assert_eq!(marks(&t), alloc::vec![0, 1]);
    assert_eq!(marked("{cp 0}a{cp 1}b"), marked("a{cp 1}b"));
    assert_eq!(marked("{cp 1}b").items, alloc::vec![TextItem::Cp(1), TextItem::Chars("b".into())]);
    for plain in ["{cp}", "{cp x}", "{cp 1", "{CP 1}"] {
        assert_eq!(marked(plain).items, alloc::vec![TextItem::Chars(plain.into())], "{plain}");
    }
    // the mark shows its field's value in the shape
    let mut f = fx(None);
    let (ix, _) = f.add(None, &Spec { formula: "PAGENAME()", format: "", unit: None, kind: Kind::Text });
    let mut tx = f.doc.transaction("Text");
    crate::ops::set_text(&mut tx, &mut f.eng, f.shape, marked(&alloc::format!("Seite: {{fld {ix}}}"))).unwrap();
    tx.commit();
    assert_eq!(f.text(), "Seite: Ablauf");
}

// (JD28) {<200>} is Visio's code of the general date (FIELDPICTURE(200)): as with no picture
#[test]
fn date_codes_are_general() {
    let env = Env { date: "dd.MM.yyyy", ..Env::default() };
    let d = ole_days(2026, 12, 2, 0, 0, 0);
    assert_eq!(num(d, Some(Unit::Date), "{<200>}", &env), "02.12.2026");
    for other in ["{<>}", "{<x>}", "{200}"] {
        assert_ne!(num(d, Some(Unit::Date), other, &env), "02.12.2026", "{other}");
    }
}

// (JD19) esc(n) is Visio's code of a general picture (FIELDPICTURE(0), the Format of its callout
// fields): numbers as with no picture, texts unchanged
#[test]
fn esc_pictures_are_general() {
    let env = Env::default();
    assert_eq!(num(1234.5, None, "esc(0)", &env), num(1234.5, None, "", &env));
    assert_eq!(format(&Shown::Text("Kosten: 1.999,50 €"), "esc(0)", &env), "Kosten: 1.999,50 €");
    assert_ne!(num(1234.5, None, "esc(", &env), "");
}

// (JD22 pages) a page number on a background page numbers each page drawn over it; the page name
// likewise, another field stays as it is
#[test]
fn page_fields_on_a_background_show_the_foreground_page() {
    let mut f = fx(None);
    let mut tx = f.doc.transaction("Seiten");
    let second = tx.add_page("Zweite", "Page-2", false, None).unwrap();
    let bg = tx.add_page("Hintergrund-1", "Background-1", true, None).unwrap();
    tx.set_background(f.page, Some(bg)).unwrap();
    tx.set_background(second, Some(bg)).unwrap();
    let s = crate::ops::new_shape(&mut tx, &mut f.eng, Owner::Page(bg), crate::ops::Basic::Rectangle, [1.0, 1.0], [3.0, 2.0]).unwrap();
    crate::ops::set_text(&mut tx, &mut f.eng, s, Text::plain("S \n")).unwrap();
    tx.commit();
    f.shape = s;
    let page = Spec { formula: "PAGENUMBER()", format: "0", unit: None, kind: Kind::Number };
    let name = Spec { formula: "PAGENAME()", format: "", unit: None, kind: Kind::Text };
    f.add(Some(2), &page);
    f.add(None, &name);
    let sheet = SheetRef::Shape(s);
    // on its own page the background is no foreground page: 0, as the engine computes it
    assert_eq!(shown(&f.doc, sheet, 0), "0");
    assert_eq!(shown_under(&f.doc, sheet, 0, second).as_deref(), Some("2"));
    assert_eq!(shown_under(&f.doc, sheet, 1, f.page).as_deref(), Some("Ablauf"));
    let drawn = |doc: &Document, p: PageRef| {
        let d = build(doc, p, &mut ApproxMeasure, &Options::default());
        d.items.iter().filter_map(|it| if let ItemKind::Text(t) = &it.kind { Some(t.runs.iter().map(|r| r.text.as_str()).collect::<String>()) } else { None }).collect::<Vec<_>>().join("|")
    };
    assert!(drawn(&f.doc, f.page).contains("S 1"), "{}", drawn(&f.doc, f.page));
    assert!(drawn(&f.doc, second).contains("S 2"), "{}", drawn(&f.doc, second));
    assert!(drawn(&f.doc, second).contains("Zweite"), "{}", drawn(&f.doc, second));
    // the background page itself shows what the engine computed
    assert!(drawn(&f.doc, bg).contains("S 0"), "{}", drawn(&f.doc, bg));
    // a field of another kind: None, it shows as it is
    let width = Spec { formula: "Width", format: "0.0 u", unit: Some(Unit::Millimeters), kind: Kind::Number };
    let (ix, _) = f.add(None, &width);
    assert_eq!(shown_under(&f.doc, sheet, ix, second), None);
}

// (JD22) the short and the long date (Visio's FIELDPICTURE(20), (21)) and a date's picture without
// braces, as Visio stores it
#[test]
fn short_and_long_dates_and_bare_date_pictures() {
    let x = ole_days(2026, 12, 2, 20, 25, 0);
    let mut env = Env { date: "dd.MM.yyyy", ..Env::default() };
    let d = |p: &str, env: &Env| format(&Shown::Num(x, Some(Unit::Date)), p, env);
    assert_eq!(d("{{ddddd}}", &env), "02.12.2026");
    assert_eq!(d("ddddd", &env), "02.12.2026");
    assert_eq!(d("{{dddddd}}", &env), "Wednesday, 2. December 2026");
    assert_eq!(d("M/d/y", &env), "12/2/26");
    env.date = "M/d/yyyy";
    assert_eq!(d("ddddd", &env), "12/2/2026");
    assert_eq!(d("dddddd", &env), "Wednesday, December 2, 2026");
    // no picture: the general format as before
    assert_eq!(d("", &env), "12/2/2026");
    // a number's picture is still a number's
    assert_eq!(format(&Shown::Num(2.5, None), "0.00", &env), "2.50");
}

// (JD22) dates in V of a cell with U="DATE", there and back
#[test]
fn iso_dates_there_and_back() {
    for t in ["2026-12-02T20:19:56", "1899-12-30T00:00:00", "1601-01-01T23:59:59", "9999-12-31T23:59:59", "0001-01-01T00:00:00", "2024-02-29T12:00:01"] {
        let x = iso_date(t).unwrap_or_else(|| panic!("{t}"));
        assert_eq!(date_iso(x).as_deref(), Some(t));
    }
    assert_eq!(iso_date("1899-12-30T00:00:00"), Some(0.0));
    assert_eq!(iso_date("2026-01-01T12:00:00"), Some(ole_days(2026, 1, 1, 12, 0, 0)));
    for t in ["", "46357.375", "2026-12-02", "2026-12-02T20:19:56Z", "2026-12-02T20:19:5x", "2026-02-30T00:00:00", "2026-13-01T00:00:00", "2026-12-02T24:00:00", "2026-12-02 20:19:56"] {
        assert_eq!(iso_date(t), None, "{t}");
    }
    for x in [f64::NAN, f64::INFINITY, -1.0e9, 1.0e9] {
        assert_eq!(date_iso(x), None);
    }
    // a cell's value: a number for a date, the text as it is for any other unit or spelling
    let mut doc = crate::Document::new(crate::DocKind::Drawing);
    let v = Value::parse("2026-12-02T20:19:56", Some(Unit::Date), doc.strings_mut());
    assert_eq!(v, Value::Num(iso_date("2026-12-02T20:19:56").unwrap()));
    assert!(matches!(Value::parse("2026-12-02T20:19:56.5", Some(Unit::Date), doc.strings_mut()), Value::Text(_)));
    assert!(matches!(Value::parse("2026-12-02T20:19:56", Some(Unit::Str), doc.strings_mut()), Value::Text(_)));
}

// ---- fields in the order Visio counts them

// what Visio 16 shows: the n-th mark of the text gets the n-th Field row the shape really has,
// whatever the mark's IX says; a mark without a row is a box there
fn visio(doc: &Document, shape: ShapeRef) -> String {
    let sheet = SheetRef::Shape(shape);
    let rows = doc.rows(sheet, SecKey::one(names::FIELD));
    let mut n = 0;
    let mut out = String::new();
    for it in doc.shape(shape).and_then(|s| s.text()).map(|t| t.items.clone()).unwrap_or_default() {
        match it {
            TextItem::Chars(c) => out.push_str(&c),
            TextItem::Field(_) => {
                match rows.get(n).map(|r| r.key) {
                    Some(RowKey::Index(ix)) => out.push_str(&shown(doc, sheet, ix)),
                    _ => out.push_str("[OBJ]"),
                }
                n += 1;
            }
            _ => {}
        }
    }
    out
}

fn lit(s: &str) -> Spec<'_> {
    Spec { formula: s, format: "", unit: None, kind: Kind::Text }
}

impl Fx {
    fn put(&mut self, text: Text) -> crate::Change {
        let mut tx = self.doc.transaction("Text");
        crate::ops::set_text(&mut tx, &mut self.eng, self.shape, text).unwrap();
        tx.commit().unwrap()
    }

    fn ixs(&self) -> Vec<u32> {
        marks(self.doc.shape(self.shape).unwrap().text().unwrap())
    }
}

fn expr(doc: &Document, sheet: SheetRef, a: &CellAddr) -> String {
    match doc.resolve(sheet, a).formula() {
        crate::Formula::Expr(f) => String::from(doc.str(f)),
        o => alloc::format!("{o:?}"),
    }
}

fn user(doc: &mut Document, name: &str) -> CellAddr {
    let (s, n) = (doc.intern("User"), doc.intern(name));
    CellAddr::row(SecKey::one(s), RowKey::Named(n), names::VALUE)
}

// the User cell's formula and text value
fn cell(doc: &mut Document, shape: ShapeRef, name: &str) -> (String, String) {
    let a = user(doc, name);
    let sheet = SheetRef::Shape(shape);
    let v = match doc.resolve(sheet, &a).value() {
        Value::Text(t) => String::from(doc.str(t)),
        o => alloc::format!("{o:?}"),
    };
    (expr(doc, sheet, &a), v)
}

#[test]
fn a_field_in_front_of_another() {
    let mut f = fx(Some("a  b \n"));
    assert_eq!(f.add(Some(2), &lit("\"R0\"")).0, 0);
    assert_eq!(f.add(None, &lit("\"R1\"")).0, 1);
    // formulas that read the rows: the shape's own and another shape's
    let id = f.doc.shape(f.shape).unwrap().id();
    let mut tx = f.doc.transaction("Formeln");
    let sheet = SheetRef::Shape(f.shape);
    tx.set_user_formula(sheet, "X", "Fields.Value").unwrap();
    tx.set_user_formula(sheet, "Y", "Fields.Value[2]&\"!\"").unwrap();
    let other = crate::ops::new_shape(&mut tx, &mut f.eng, Owner::Page(f.page), crate::ops::Basic::Rectangle, [4.0, 1.0], [5.0, 2.0]).unwrap();
    tx.set_user_formula(SheetRef::Shape(other), "Z", &alloc::format!("Sheet.{id}!Fields.Value[2]&Fields.Value[2]")).unwrap();
    f.eng.recalc(&mut tx, &[sheet, SheetRef::Shape(other)]).unwrap();
    tx.commit();
    let (shape, before) = (f.shape, f.text());
    assert_eq!(before, "a R0 b \nR1\n");
    let (ix, mut ch) = f.add(Some(0), &lit("\"FRONT\""));
    assert_eq!(ix, 0);
    assert_eq!((f.text().as_str(), f.ixs()), ("FRONTa R0 b \nR1\n", alloc::vec![0, 1, 2]));
    assert_eq!(visio(&f.doc, shape), f.text());
    assert_eq!(cell(&mut f.doc, shape, "X"), ("Fields.Value[2]".into(), "R0".into()));
    assert_eq!(cell(&mut f.doc, shape, "Y"), ("Fields.Value[3]&\"!\"".into(), "R1!".into()));
    // another shape's formula follows as well; its own (missing) rows are not meant
    assert_eq!(cell(&mut f.doc, other, "Z").0, alloc::format!("Sheet.{id}!Fields.Value[3]&Fields.Value[2]"));
    assert!(ch.undo(&mut f.doc));
    assert_eq!((f.text(), f.ixs()), (before, alloc::vec![0, 1]));
    assert_eq!(cell(&mut f.doc, shape, "X").0, "Fields.Value");
    assert_eq!(cell(&mut f.doc, other, "Z").0, alloc::format!("Sheet.{id}!Fields.Value[2]&Fields.Value[2]"));
    assert_eq!(f.doc.rows(sheet, SecKey::one(names::FIELD)).len(), 2);
    assert!(ch.redo(&mut f.doc));
    assert_eq!(visio(&f.doc, shape), "FRONTa R0 b \nR1\n");
}

#[test]
fn the_first_field_taken_out() {
    let sk = SecKey::one(names::FIELD);
    let mut f = fx(None);
    f.add(None, &lit("\"R0\""));
    f.add(None, &lit("\"R1\""));
    let sheet = SheetRef::Shape(f.shape);
    let mut ch = f.put(marked("a {fld 1}"));
    assert_eq!((f.text().as_str(), f.ixs()), ("a R1", alloc::vec![0]));
    assert_eq!(visio(&f.doc, f.shape), "a R1");
    // the row went with its mark
    assert_eq!(f.doc.rows(sheet, sk).len(), 1);
    assert!(ch.undo(&mut f.doc));
    assert_eq!(f.text(), "R0\nR1");
    // a formula reads it: it stays behind the others
    let mut tx = f.doc.transaction("Formel");
    tx.set_user_formula(sheet, "X", "Fields.Value").unwrap();
    f.eng.recalc(&mut tx, &[sheet]).unwrap();
    tx.commit();
    f.put(marked("a {fld 1}"));
    assert_eq!(visio(&f.doc, f.shape), "a R1");
    assert_eq!(f.doc.rows(sheet, sk).len(), 2);
    let shape = f.shape;
    assert_eq!(cell(&mut f.doc, shape, "X"), ("Fields.Value[2]".into(), "R0".into()));
    // a new field goes in front of it
    f.add(None, &lit("\"R2\""));
    assert_eq!(visio(&f.doc, f.shape), "a R1\nR2");
    assert_eq!(cell(&mut f.doc, shape, "X"), ("Fields.Value[3]".into(), "R0".into()));
}

#[test]
fn one_field_twice() {
    let mut f = fx(None);
    f.add(None, &lit("\"R0\""));
    f.add(None, &Spec { formula: "Fields.Value&\"+\"", format: "", unit: None, kind: Kind::Text });
    f.put(marked("{fld 1} {fld 0} {fld 1}"));
    assert_eq!((f.text().as_str(), f.ixs()), ("R0+ R0 R0+", alloc::vec![0, 1, 2]));
    assert_eq!(visio(&f.doc, f.shape), "R0+ R0 R0+");
    // both copies follow the row they read
    for n in [0, 2] {
        assert_eq!(expr(&f.doc, SheetRef::Shape(f.shape), &field_addr(n, names::VALUE)), "Fields.Value[2]&\"+\"");
    }
}

#[test]
fn texts_without_fields_and_marks_without_rows() {
    let sk = SecKey::one(names::FIELD);
    let mut f = fx(None);
    f.add(None, &lit("\"R0\""));
    let sheet = SheetRef::Shape(f.shape);
    // marks that name no row (a box in Visio) go, the text of Visio's stays as characters
    let x = f.doc.intern("<fld IX='7'>alt</fld>");
    f.put(Text { items: alloc::vec![TextItem::Field(5), TextItem::Other(x), TextItem::Field(0)], ..Text::default() });
    assert_eq!((f.text().as_str(), f.ixs()), ("altR0", alloc::vec![0]));
    // typed over: no row left
    f.put(Text::plain("neu"));
    assert_eq!(f.text(), "neu");
    assert!(f.doc.rows(sheet, sk).is_empty());
    // a row no text showed stays
    let mut tx = f.doc.transaction("Zeile");
    tx.add_row(sheet, sk, None, None).unwrap();
    tx.commit();
    f.put(Text::plain("anders"));
    assert_eq!(f.doc.rows(sheet, sk).len(), 1);
    f.add(None, &lit("\"R1\""));
    assert_eq!(visio(&f.doc, f.shape), "anders\nR1");
}

#[test]
fn visio_marks_with_their_text_get_the_new_numbers() {
    let mut f = fx(None);
    f.add(None, &lit("\"R0\""));
    f.add(None, &lit("\"R1\""));
    let (a, b) = (f.doc.intern("<fld IX='0'>R0</fld>"), f.doc.intern("<v:fld IX=\"1\" x='2'>R1</v:fld>"));
    f.put(Text { items: alloc::vec![TextItem::Other(a), TextItem::Chars(" ".into()), TextItem::Other(b)], ..Text::default() });
    assert_eq!(f.doc.rows(SheetRef::Shape(f.shape), SecKey::one(names::FIELD)).len(), 2);
    f.add(Some(0), &lit("\"FRONT\""));
    assert_eq!(f.text(), "FRONTR0 R1");
    let items: Vec<String> = f.doc.shape(f.shape).unwrap().text().unwrap().items.iter().map(|i| match i {
        TextItem::Other(x) => String::from(f.doc.str(*x)),
        o => alloc::format!("{o:?}"),
    }).collect();
    assert_eq!(items, ["Field(0)", "<fld IX='1'>R0</fld>", "Chars(\" \")", "<v:fld IX=\"2\" x='2'>R1</v:fld>"]);
    assert_eq!(fld_ix("<flder IX='1'/>"), None);
    assert_eq!(fld_ix("<fld/>"), Some(None));
    assert_eq!(fld_ix(" <fld IX=''/>"), Some(None));
}

// an instance of a master with two fields, M0 and M1: "a M0 b M1"
fn inst() -> (Fx, ShapeRef) {
    let mut f = fx(None);
    let mut tx = f.doc.transaction("Master");
    let m = tx.add_master("M", "M").unwrap();
    let ms = crate::ops::new_shape(&mut tx, &mut f.eng, Owner::Master(m), crate::ops::Basic::Rectangle, [0.0, 0.0], [2.0, 1.0]).unwrap();
    insert(&mut tx, &mut f.eng, ms, None, &lit("\"M0\"")).unwrap();
    insert(&mut tx, &mut f.eng, ms, None, &lit("\"M1\"")).unwrap();
    crate::ops::set_text(&mut tx, &mut f.eng, ms, marked("a {fld 0} b {fld 1}")).unwrap();
    // what Visio's own masters have besides
    let ui = tx.intern("UICod");
    tx.set_constant(SheetRef::Shape(ms), &field_addr(0, ui), Value::Num(7.0), None).unwrap();
    tx.set_user_formula(SheetRef::Shape(ms), "X", "Fields.Value[2]").unwrap();
    let s = tx.add_instance(Owner::Page(f.page), m, 3.0, 3.0).unwrap();
    f.eng.recalc(&mut tx, &[SheetRef::Shape(ms), SheetRef::Shape(s)]).unwrap();
    tx.commit();
    f.shape = s;
    assert_eq!(f.text(), "a M0 b M1");
    (f, ms)
}

#[test]
fn fields_of_an_instance() {
    let sk = SecKey::one(names::FIELD);
    // in front: its rows become its own, the master stays as it is
    let (mut f, ms) = inst();
    let (shape, sheet) = (f.shape, SheetRef::Shape(f.shape));
    let (_, mut ch) = f.add(Some(0), &lit("\"FRONT\""));
    assert_eq!(f.text(), "FRONTa M0 b M1");
    assert_eq!(visio(&f.doc, shape), f.text());
    assert_eq!(plain(&f.doc, ms), "a M0 b M1");
    assert_eq!(cell(&mut f.doc, shape, "X"), ("Fields.Value[3]".into(), "M1".into()));
    // the new row lies over the master's first one: not its UICod
    let ui = f.doc.sym("UICod").unwrap();
    assert_eq!(f.doc.resolve(sheet, &field_addr(0, ui)).num(), Some(255.0));
    assert_eq!(f.doc.resolve(sheet, &field_addr(1, ui)).num(), Some(7.0));
    assert!(ch.undo(&mut f.doc));
    assert_eq!(f.text(), "a M0 b M1");
    assert!(f.doc.sheet(sheet).unwrap().section(sk).is_none());
    // the last one out: Del="1" at the end, the first row stays the master's
    let (mut f, _) = inst();
    let (shape, sheet) = (f.shape, SheetRef::Shape(f.shape));
    let a = user(&mut f.doc, "X");
    let mut tx = f.doc.transaction("X");
    tx.set_formula(sheet, &a, "1").unwrap();
    tx.commit();
    f.put(marked("a {fld 0} b"));
    assert_eq!(visio(&f.doc, shape), "a M0 b");
    let rows = &f.doc.sheet(sheet).unwrap().section(sk).unwrap().rows;
    assert_eq!(rows.iter().map(|r| (r.key, r.del)).collect::<Vec<_>>(), [(RowKey::Index(1), true)]);
    // a new field behind it: row 1 again, not behind the mark
    f.add(None, &lit("\"R1\""));
    assert_eq!((f.ixs(), visio(&f.doc, shape).as_str()), (alloc::vec![0, 1], "a M0 b\nR1"));
    // the first one out
    let (mut f, _) = inst();
    let shape = f.shape;
    f.put(marked("a {fld 1}"));
    assert_eq!((f.ixs(), visio(&f.doc, shape).as_str()), (alloc::vec![0], "a M1"));
    assert_eq!(cell(&mut f.doc, shape, "X").1, "M1");
    // typed over: the master's rows again, the master's text shows its fields
    let (mut f, _) = inst();
    let (shape, sheet) = (f.shape, SheetRef::Shape(f.shape));
    let a = user(&mut f.doc, "X");
    let mut tx = f.doc.transaction("X");
    tx.set_formula(sheet, &a, "1").unwrap();
    tx.commit();
    f.add(Some(0), &lit("\"FRONT\""));
    f.put(Text::plain("neu"));
    assert_eq!(f.text(), "neu");
    assert!(f.doc.sheet(sheet).unwrap().section(sk).is_none());
    f.put(marked("{fld 0}/{fld 1}"));
    assert_eq!((f.text().as_str(), visio(&f.doc, shape).as_str()), ("M0/M1", "M0/M1"));
}

#[test]
fn marks_of_a_file_count_as_in_visio() {
    // what Visio 16 showed for such files (own rows, inherited ones, gaps, deleted ones)
    let (mut f, _) = inst();
    let (shape, sheet, sk) = (f.shape, SheetRef::Shape(f.shape), SecKey::one(names::FIELD));
    let show = |f: &mut Fx, text: &str| {
        let mut tx = f.doc.transaction("Text");
        tx.set_text(shape, Some(marked(text))).unwrap();
        tx.commit();
        count_marks(&mut f.doc);
        assert_eq!(visio(&f.doc, shape), f.text(), "{text}");
        f.text()
    };
    assert_eq!(show(&mut f, "a {fld 1}"), "a M0");
    assert_eq!(show(&mut f, "a {fld 1} b {fld 0}"), "a M0 b M1");
    let mut tx = f.doc.transaction("Zeilen");
    for (ix, v) in [(5, "R5"), (9, "R9")] {
        tx.add_row(sheet, sk, Some(RowKey::Index(ix)), None).unwrap();
        tx.set_string(sheet, &field_addr(ix, names::VALUE), v).unwrap();
    }
    tx.commit();
    assert_eq!(show(&mut f, "a {fld 0} b {fld 1} c {fld 5} d {fld 9}"), "a M0 b M1 c R5 d R9");
    assert_eq!(f.ixs(), [0, 1, 5, 9]);
    let mut tx = f.doc.transaction("Zeile weg");
    tx.delete_row(sheet, sk, RowKey::Index(0)).unwrap();
    tx.commit();
    assert_eq!(show(&mut f, "a {fld 0} {fld 1}"), "a M1 R5");
    // Visio's marks keep their text where they are in order, else they show their row
    let (a, b) = (f.doc.intern("<fld IX='1'>M1</fld>"), f.doc.intern("<fld IX='9'>R9</fld>"));
    let mut tx = f.doc.transaction("Text");
    tx.set_text(shape, Some(Text { items: alloc::vec![TextItem::Other(a), TextItem::Other(b)], ..Text::default() })).unwrap();
    tx.commit();
    count_marks(&mut f.doc);
    assert_eq!(f.doc.shape(shape).unwrap().text().unwrap().items, [TextItem::Other(a), TextItem::Field(5)]);
}

// (JD51) Shapes beschriften: the text of an instance shows chosen shape data as fields; Visio shows
// the same (the n-th mark the n-th row), rows the shape lacks are left out, none empties the text
#[test]
fn a_text_shows_chosen_shape_data() {
    let (mut f, ms) = inst();
    let shape = f.shape;
    let mut tx = f.doc.transaction("Daten");
    crate::orgchart::set_field(&mut tx, &mut f.eng, shape, "Name", "Anna Berger").unwrap();
    crate::orgchart::set_field(&mut tx, &mut f.eng, shape, "Room", "1.01").unwrap();
    tx.commit().unwrap();
    let mut tx = f.doc.transaction("Beschriften");
    let shown = show_data(&mut tx, &mut f.eng, shape, &["Room", "Missing", "Name"]).unwrap();
    tx.commit().unwrap();
    assert_eq!(shown, ["Room", "Name"]);
    assert_eq!(f.text(), "1.01\nAnna Berger");
    assert_eq!(visio(&f.doc, shape), f.text());
    assert_eq!(plain(&f.doc, ms), "a M0 b M1", "the master stays");
    // the value changes: the text follows
    let mut tx = f.doc.transaction("Name");
    crate::orgchart::set_field(&mut tx, &mut f.eng, shape, "Name", "Bea Kranz").unwrap();
    tx.commit().unwrap();
    assert_eq!(f.text(), "1.01\nBea Kranz");
    // nothing chosen: no text
    let mut tx = f.doc.transaction("Leer");
    assert!(show_data(&mut tx, &mut f.eng, shape, &["Missing"]).unwrap().is_empty());
    tx.commit().unwrap();
    assert_eq!(f.text(), "");
}

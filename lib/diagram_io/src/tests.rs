// the crate's unit tests (cargo test -p jflib-diagram-io --lib).  The modules keep theirs beside
// them (template/tests.rs, the tests in template_src.rs); this module in the crate root is what
// build_rs.py's suite looks for (unit_test_packages), so the suite runs all of them.  Tests of
// the crate as a whole come here.

use crate::vsdx::{self, Measure};
use diagram_core::DocKind;

// a new template reads back as a template, its windows part as Visio needs it
#[test]
fn new_template_round_trip() {
    let doc = vsdx::new_document(DocKind::Template, Measure::Metric);
    let bytes = vsdx::write(&doc, &vsdx::WriteOptions::DEFAULT).expect("write");
    let back = vsdx::read(&bytes, &vsdx::Limits::VSDX).expect("read");
    assert_eq!(back.doc.kind, DocKind::Template);
    assert!(crate::template::stencil_windows(&back.doc).is_empty());
}

// (JD13) a 2-D master whose Height is a formula of its text (a box that fits its text): it
// builds, the master page and the pin take the computed size, and an instance with a long text
// grows; a formula size next to an SVG drawing and a size of 0 are still refused
#[test]
fn stencil_size_from_text() {
    use crate::stencil;
    use diagram_core::formula::Engine;
    use diagram_core::{instance, CellAddr, Owner, ShapeRef, SheetRef, Text};

    const ST: &str = "stencil: Test\nfile: test\nname.de: T\nname.en: T\nname.es: T\nname.it: T\nname.fr: T\ncategory: general\nmasters: auto\n";
    let names = "name.de: A\nname.en: A\nname.es: A\nname.it: A\nname.fr: A\nprompt.de: P\nprompt.en: P\nprompt.es: P\nprompt.it: P\nprompt.fr: P\n";
    let geometry = "[Geometry]\nMoveTo  X = 0; Y = 0\nLineTo  X = Width; Y = 0\nLineTo  X = Width; Y = Height\nLineTo  X = Geometry1.X1; Y = Geometry1.Y1\n";
    let master = |height: &str, extra: &str| alloc::format!("master: Auto\n{names}{extra}\n[Shape]\nWidth = 40 mm\nHeight = {height}\n\n{geometry}");
    let build = |m: &str| {
        let m = alloc::string::String::from(m);
        let files = move |f: &str| match f {
            "stencil.txt" => Some(alloc::string::String::from(ST)),
            "auto.master" => Some(m.clone()),
            "a.svg" => Some(alloc::string::String::from("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><rect width=\"10\" height=\"10\"/></svg>")),
            _ => None,
        };
        stencil::build(&files, Measure::Metric)
    };
    const MM: f64 = 1.0 / 25.4;
    let built = build(&master("GUARD(MAX(10 mm, TEXTHEIGHT(TheText,Width)))", "")).expect("a formula height builds");
    let doc = &built.doc;
    let m = doc.masters().next().expect("the master");
    let page = |n: &str| doc.sym(n).and_then(|s| doc.master(m).and_then(|x| x.sheet.cell(s))).and_then(|c| c.value.num()).unwrap_or(f64::NAN);
    let slot = doc.master(m).and_then(|x| x.master_shape()).expect("the master shape");
    let sheet = SheetRef::Shape(ShapeRef { owner: Owner::Master(m), slot });
    let num = |d: &diagram_core::Document, s: SheetRef, n: &str| d.sym(n).and_then(|c| d.resolve(s, &CellAddr::single(c)).num()).unwrap_or(f64::NAN);
    assert!((page("PageHeight") - 10.0 * MM).abs() < 1e-9 && (page("PageWidth") - 40.0 * MM).abs() < 1e-9);
    assert!((num(doc, sheet, "PinY") - 5.0 * MM).abs() < 1e-9 && (num(doc, sheet, "Height") - 10.0 * MM).abs() < 1e-9);
    // an instance with a long text: the formula comes along and makes it taller
    let mut d = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let pg = d.pages().next().expect("a page");
    let mut tx = d.transaction("drop");
    let local = instance::import_master(&mut tx, doc, m).expect("import");
    let s = instance::place(&mut tx, pg, local, 1.0, 1.0, 0).expect("place");
    tx.set_text(s, Some(Text::plain("a text long enough to need several lines in a box of forty millimetres"))).expect("text");
    Engine::new().recalc(&mut tx, &[SheetRef::Shape(s)]).expect("recalc");
    assert!(num(tx.doc(), SheetRef::Shape(s), "Height") > 12.0 * MM);
    drop(tx);
    // still refused: a formula size with an SVG drawing, a size of 0
    let refused = |m: &str| build(m).err().is_some_and(|e| e.message.contains("oder eine Formel (nicht mit svg:)"));
    assert!(refused(&master("GUARD(MAX(10 mm, TEXTHEIGHT(TheText,Width)))", "svg: a.svg\n")));
    assert!(refused(&master("0 mm", "")));
}

// (JD13) rows of a shape's Geometry and Connection sections carry their type T in the file, as
// Visio writes them: an instance resized from its master overrides inherited rows (F='Inh'
// cells) without a type of its own, and Office's previewer (Explorer's preview pane) hangs on
// rows without T; a Connection row without any type is written T='Connection'
#[test]
fn inherited_rows_written_with_their_type() {
    use crate::stencil;
    use diagram_core::formula::Engine;
    use diagram_core::{instance, SheetRef, Unit, Value};

    const ST: &str = "stencil: Test\nfile: test\nname.de: T\nname.en: T\nname.es: T\nname.it: T\nname.fr: T\ncategory: general\nmasters: box\n";
    const BOX: &str = "master: Box\nname.de: B\nname.en: B\nname.es: B\nname.it: B\nname.fr: B\nprompt.de: P\nprompt.en: P\nprompt.es: P\nprompt.it: P\nprompt.fr: P\n\n[Shape]\nWidth = 40 mm\nHeight = 20 mm\n\n[Geometry]\nMoveTo  X = 0; Y = 0\nLineTo  X = Width; Y = 0\nLineTo  X = Width; Y = Height\nLineTo  X = 0; Y = Height\nLineTo  X = Geometry1.X1; Y = Geometry1.Y1\n\n[Connection]\nRow  X = Width*0.5; Y = 0; DirX = 0; DirY = 1\nRow  X = Width; Y = Height*0.5; DirX = -1; DirY = 0\n";
    let files = |f: &str| match f {
        "stencil.txt" => Some(alloc::string::String::from(ST)),
        "box.master" => Some(alloc::string::String::from(BOX)),
        _ => None,
    };
    let built = stencil::build(&files, Measure::Metric).expect("the stencil builds");
    let m = built.doc.masters().next().expect("the master");
    let mut d = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let pg = d.pages().next().expect("a page");
    {
        let mut tx = d.transaction("drop");
        let local = instance::import_master(&mut tx, &built.doc, m).expect("import");
        let s = instance::place(&mut tx, pg, local, 2.0, 2.0, 0).expect("place");
        let w = tx.single("Width");
        tx.set_constant(SheetRef::Shape(s), &w, Value::Num(3.0), Some(Unit::Millimeters)).expect("width");
        Engine::new().recalc(&mut tx, &[SheetRef::Shape(s)]).expect("recalc");
        tx.commit();
    }
    let bytes = vsdx::write(&d, &vsdx::WriteOptions::DEFAULT).expect("write");
    let entries = archive::read(&bytes, archive::Limits::default()).expect("zip");
    let page = entries.iter().find(|e| e.name == "visio/pages/page1.xml").expect("page part");
    let text = core::str::from_utf8(&page.data).expect("utf-8");
    let geo = text.find("<Section N='Geometry'").expect("the instance overrides geometry rows");
    let rows: alloc::vec::Vec<&str> = text[geo..].split("<Row ").skip(1).collect();
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|r| r.starts_with("T='")), "rows without T: {text}");
    assert!(text.contains("<Row T='LineTo' IX='2'>") && text.contains("<Row T='Connection'"), "{text}");
    // and the file reads back with the types in the model, written the same way again
    let back = vsdx::read(&bytes, &vsdx::Limits::VSDX).expect("read");
    let again = vsdx::write(&back.doc, &vsdx::WriteOptions::DEFAULT).expect("write again");
    assert_eq!(bytes, again);
}

// (JD13) the file names of the own stencils carry the prefix "jfd_" and read back; Visio's own
// stencil names are none of ours
#[test]
fn stencil_file_names() {
    use crate::stencil::{file_name, parse_file_name};
    assert_eq!(file_name("arrows", Measure::Metric), "jfd_arrows_m.vssx");
    assert_eq!(file_name("arrows", Measure::Us), "jfd_arrows_u.vssx");
    assert_eq!(parse_file_name("jfd_arrows_u.vssx"), Some((alloc::string::String::from("arrows"), Measure::Us)));
    assert_eq!(parse_file_name("C:/x/JFD_Flowchart_M.VSSX"), Some((alloc::string::String::from("flowchart"), Measure::Metric)));
    for other in ["ARROWS_M.VSSX", "arrows_m.vssx", "jfd__m.vssx", "jfd_arrows.vssx", "jfd_arrows_m.vsdx"] {
        assert_eq!(parse_file_name(other), None, "{other}");
    }
}

// (JD26) a group master of parts: [Part NAME] with its text in five languages and its own
// sections; Sheet.1 / Sheet.2 name the master shape and the first part and are written as their
// IDs; a drop in English shows the part's English text; parts next to svg: or on a 1-D master,
// a Sheet.N that is not there and a language suffix on a part's cell are refused
#[test]
fn stencil_parts() {
    use crate::stencil;
    use diagram_core::{instance, CellAddr, Owner, ShapeRef, SheetRef};

    const ST: &str = "stencil: Test\nfile: test\nname.de: T\nname.en: T\nname.es: T\nname.it: T\nname.fr: T\ncategory: general\nmasters: grp\n";
    let names = "name.de: A\nname.en: A\nname.es: A\nname.it: A\nname.fr: A\nprompt.de: P\nprompt.en: P\nprompt.es: P\nprompt.it: P\nprompt.fr: P\n";
    let part = "[Part Left]\ntext.de: Links\ntext.en: Left\ntext.es: Izquierda\ntext.it: Sinistra\ntext.fr: Gauche\n\n[Shape]\nWidth = GUARD(Sheet.1!Width*0.5)\nPinX = GUARD(Width*0.5)\nQuickStyleFillColor = 101\n\n[Geometry]\nMoveTo  X = 0; Y = 0\nLineTo  X = Width; Y = 0\nLineTo  X = Width; Y = Height\nLineTo  X = Geometry1.X1; Y = Geometry1.Y1\n";
    let master = |extra: &str, shape: &str, p: &str| alloc::format!("master: Group\n{names}{extra}\n[Shape]\nWidth = 40 mm\nHeight = 20 mm\n{shape}\n{p}");
    let build = |m: &str| {
        let m = alloc::string::String::from(m);
        let files = move |f: &str| match f {
            "stencil.txt" => Some(alloc::string::String::from(ST)),
            "grp.master" => Some(m.clone()),
            "a.svg" => Some(alloc::string::String::from("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><rect width=\"10\" height=\"10\"/></svg>")),
            _ => None,
        };
        stencil::build(&files, Measure::Metric)
    };
    let built = build(&master("", "TxtWidth = Sheet.2!Width", part)).expect("a group of parts builds");
    let doc = &built.doc;
    let m = doc.masters().next().expect("the master");
    let slot = doc.master(m).and_then(|x| x.master_shape()).expect("the master shape");
    let group = ShapeRef { owner: Owner::Master(m), slot };
    let kids: alloc::vec::Vec<ShapeRef> = doc.shape(group).map(|s| s.children().collect()).unwrap_or_default();
    assert_eq!(kids.len(), 1);
    let (gid, pid) = (doc.shape(group).map_or(0, |s| s.id()), doc.shape(kids[0]).map_or(0, |s| s.id()));
    let formula = |s: SheetRef, n: &str| doc.sym(n).and_then(|c| doc.resolve(s, &CellAddr::single(c)).formula().expr()).map(|f| alloc::string::String::from(doc.str(f))).unwrap_or_default();
    assert_eq!(formula(SheetRef::Shape(kids[0]), "Width"), alloc::format!("GUARD(Sheet.{gid}!Width*0.5)"));
    assert_eq!(formula(SheetRef::Shape(group), "TxtWidth"), alloc::format!("Sheet.{pid}!Width"));
    // unset transform cells of a part: the group's size, guarded
    assert_eq!(formula(SheetRef::Shape(kids[0]), "Height"), alloc::format!("GUARD(Sheet.{gid}!Height)"));
    let num = |d: &diagram_core::Document, s: SheetRef, n: &str| d.sym(n).and_then(|c| d.resolve(s, &CellAddr::single(c)).num()).unwrap_or(f64::NAN);
    assert!((num(doc, SheetRef::Shape(kids[0]), "Width") * 25.4 - 20.0).abs() < 1e-9);
    // (JD26 Visio check) part of a text block written: the rest as the shape's box (Visio reads
    // a missing cell of it as 0); none written: none added
    assert_eq!(formula(SheetRef::Shape(group), "TxtPinX"), "Width*0.5");
    assert_eq!(formula(SheetRef::Shape(group), "TxtLocPinY"), "TxtHeight*0.5");
    assert_eq!(formula(SheetRef::Shape(kids[0]), "TxtPinX"), "");
    {
        let b = build(&master("", "", &part.replace("QuickStyleFillColor = 101", "TxtPinY = Height*0.26"))).expect("a part with TxtPinY builds");
        let d = &b.doc;
        let m = d.masters().next().expect("the master");
        let slot = d.master(m).and_then(|x| x.master_shape()).expect("the master shape");
        let g = ShapeRef { owner: Owner::Master(m), slot };
        let k = d.shape(g).and_then(|s| s.children().next()).expect("the part");
        let f = |s: SheetRef, n: &str| d.sym(n).and_then(|c| d.resolve(s, &CellAddr::single(c)).formula().expr()).map(|f| alloc::string::String::from(d.str(f))).unwrap_or_default();
        assert_eq!(f(SheetRef::Shape(k), "TxtPinY"), "Height*0.26");
        assert_eq!(f(SheetRef::Shape(k), "TxtWidth"), "Width*1");
        assert_eq!(f(SheetRef::Shape(k), "TxtLocPinX"), "TxtWidth*0.5");
        assert_eq!(f(SheetRef::Shape(g), "TxtPinX"), "");
    }
    // dropped in English: the part shows its English text
    let mut d = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let pg = d.pages().next().expect("a page");
    let mut tx = d.transaction("drop");
    let local = instance::import_master(&mut tx, doc, m).expect("import");
    let s = instance::place(&mut tx, pg, local, 1.0, 1.0, 1).expect("place");
    let sub = tx.doc().shape(s).and_then(|x| x.children().next()).expect("the part's instance");
    assert_eq!(tx.doc().shape(sub).and_then(|x| x.text()).map(|t| t.chars()).as_deref(), Some("Left"));
    drop(tx);
    // refused
    let refused = |m: &str, what: &str| build(m).err().is_some_and(|e| e.message.contains(what));
    assert!(refused(&master("svg: a.svg\n", "", part), "svg"));
    assert!(refused(&master("", "TxtWidth = Sheet.3!Width", part), "Sheet.3!"));
    assert!(refused(&master("", "", &part.replace("QuickStyleFillColor = 101", "Comment.de = \"x\"")), "Sprachendungen"));
}

// (JD26) the logical sheet numbers of a group master become IDs, strings stay as written
#[test]
fn stencil_sheet_ids() {
    assert_eq!(crate::stencil::sheet_ids_for_test("Sheet.1!Width+Sheet.12!Height", &[5, 6]).err().map(|_| ()), Some(()));
    assert_eq!(crate::stencil::sheet_ids_for_test("Sheet.1!Width*0.5+Sheet.2!X", &[5, 9]).ok().as_deref(), Some("Sheet.5!Width*0.5+Sheet.9!X"));
    assert_eq!(crate::stencil::sheet_ids_for_test("\"Sheet.1!\"&Sheet.2!X", &[5, 9]).ok().as_deref(), Some("\"Sheet.1!\"&Sheet.9!X"));
    assert_eq!(crate::stencil::sheet_ids_for_test("MySheet.1!X+Sheet.10", &[5]).ok().as_deref(), Some("MySheet.1!X+Sheet.10"));
}

// (JD28) a date field (Titel/Datum of the organization chart): `Unit = date` gives Value
// U="DATE", NOW() and DOCCREATION() compute on the build clock (the same bytes twice); an
// instance in a drawing with a clock shows that clock's date in the general format
#[test]
fn stencil_date_field() {
    use crate::stencil;
    use diagram_core::formula::Engine;
    use diagram_core::{field, instance, Owner, ShapeRef, SheetRef, Unit};

    const ST: &str = "stencil: Test\nfile: test\nname.de: T\nname.en: T\nname.es: T\nname.it: T\nname.fr: T\ncategory: general\nmasters: title\n";
    let master = |value: &str| {
        alloc::format!(
            "master: Title\nname.de: T\nname.en: T\nname.es: T\nname.it: T\nname.fr: T\nprompt.de: P\nprompt.en: P\nprompt.es: P\nprompt.it: P\nprompt.fr: P\n\
             text.de: Titel\\n{{fld 0}}\ntext.en: Title\\n{{fld 0}}\ntext.es: {{fld 0}}\ntext.it: {{fld 0}}\ntext.fr: {{fld 0}}\n\n\
             [Shape]\nWidth = 40 mm\nHeight = 10 mm\n\n[Field]\nRow  Value = {value}; Unit = date; Type = 5; Format = \"{{<200>}}\"\n"
        )
    };
    let files = |m: alloc::string::String| {
        move |f: &str| match f {
            "stencil.txt" => Some(alloc::string::String::from(ST)),
            "title.master" => Some(m.clone()),
            _ => None,
        }
    };
    let (built, bytes) = stencil::build_vssx(&files(master("NOW()")), Measure::Metric).expect("a date field builds");
    let (_, again) = stencil::build_vssx(&files(master("NOW()")), Measure::Metric).expect("again");
    assert_eq!(bytes, again, "the same bytes");
    let doc = &built.doc;
    let m = doc.masters().next().expect("the master");
    let slot = doc.master(m).and_then(|x| x.master_shape()).expect("the master shape");
    let ms = ShapeRef { owner: Owner::Master(m), slot };
    let r = doc.resolve(SheetRef::Shape(ms), &diagram_core::CellAddr::row(diagram_core::SecKey::one(doc.sym("Field").unwrap()), diagram_core::RowKey::Index(0), doc.sym("Value").unwrap()));
    assert_eq!((r.num(), r.unit()), (Some(stencil::BUILD_CLOCK), Some(Unit::Date)));
    assert_eq!(field::plain(doc, ms), "Titel\n1/1/2000");
    assert!(stencil::build(&files(master("DOCCREATION()")), Measure::Metric).is_ok(), "the document's dates too");
    assert!(stencil::build(&files(master("NOW()").replace("Unit = date", "Unit = data")), Measure::Metric).is_err(), "no unit");
    // an instance in a drawing whose clock says 24 December 2026
    let mut d = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    d.fields.now = field::ole_days(2026, 12, 24, 10, 0, 0);
    let pg = d.pages().next().expect("a page");
    let s = {
        let mut tx = d.transaction("drop");
        let local = instance::import_master(&mut tx, doc, m).expect("import");
        let s = instance::place(&mut tx, pg, local, 2.0, 2.0, 1).expect("place");
        Engine::new().recalc(&mut tx, &[SheetRef::Shape(s)]).expect("recalc");
        tx.commit();
        s
    };
    assert_eq!(field::plain(&d, s), "Title\n12/24/2026");
}

// (JD28) a master's text in two formats as Visio 16 wants it (checked there): the text starts with
// <cp IX='0'/>, and the second Character row holds every cell -- one it lacks counts as 0 there, not
// as the style's (FontScale 0: the letters on top of each other)
#[test]
fn stencil_second_character_row() {
    use crate::stencil;
    const ST: &str = "stencil: Test\nfile: test\nname.de: T\nname.en: T\nname.es: T\nname.it: T\nname.fr: T\ncategory: general\nmasters: card\n";
    let card = "master: Card\nname.de: T\nname.en: T\nname.es: T\nname.it: T\nname.fr: T\nprompt.de: P\nprompt.en: P\nprompt.es: P\nprompt.it: P\nprompt.fr: P\n\
                text.de: A\\n{cp 1}B\ntext.en: A\\n{cp 1}B\ntext.es: A\\n{cp 1}B\ntext.it: A\\n{cp 1}B\ntext.fr: A\\n{cp 1}B\n\n\
                [Shape]\nWidth = 40 mm\nHeight = 10 mm\n\n[Character]\nRow  Style = 1; Size = 12 pt\nRow  Style = 0; Case = 1\n";
    let files = |f: &str| match f {
        "stencil.txt" => Some(alloc::string::String::from(ST)),
        "card.master" => Some(alloc::string::String::from(card)),
        _ => None,
    };
    let (built, bytes) = stencil::build_vssx(&files, Measure::Metric).expect("builds");
    let read = vsdx::read(&bytes, &vsdx::Limits::VSDX).expect("reads").doc;
    for doc in [&built.doc, &read] {
        let m = doc.masters().next().expect("the master");
        let slot = doc.master(m).and_then(|x| x.master_shape()).expect("the master shape");
        let ms = diagram_core::ShapeRef { owner: diagram_core::Owner::Master(m), slot };
        let items = &doc.shape(ms).unwrap().text().unwrap().items;
        assert!(matches!(items.first(), Some(diagram_core::TextItem::Cp(0))), "{items:?}");
        let cell = |row: u32, n: &str| {
            let a = diagram_core::CellAddr::row(diagram_core::SecKey::one(doc.sym("Character").unwrap()), diagram_core::RowKey::Index(row), doc.sym(n).unwrap());
            doc.resolve(diagram_core::SheetRef::Shape(ms), &a)
        };
        assert_eq!(cell(1, "FontScale").num(), Some(1.0));
        assert_eq!(cell(1, "Case").num(), Some(1.0), "its own cell stays");
        assert_eq!(cell(1, "Size").num(), cell(0, "Size").num(), "as row 0");
        for n in ["Font", "Color", "Style", "Pos", "DblUnderline", "Overline", "Strikethru", "DoubleStrikethrough", "Letterspace", "ColorTrans"] {
            assert!(cell(1, n).exists(), "{n}");
        }
    }
}

// (JD15) text fields in a master: a [Field] row with `Unit` and a "{fld 0}" mark in the text; the
// master shows the computed value, an instance dropped from it keeps the field and follows its
// width, and the file writes the field as <fld IX='0'/> with Value in the unit shown; a mark
// without its row and a `Unit` that is no unit are build errors
#[test]
fn stencil_text_fields() {
    use crate::stencil;
    use diagram_core::formula::Engine;
    use diagram_core::{field, instance, Owner, ShapeRef, SheetRef, TextItem, Unit, Value};

    const ST: &str = "stencil: Test\nfile: test\nname.de: T\nname.en: T\nname.es: T\nname.it: T\nname.fr: T\ncategory: general\nmasters: dim\n";
    let master = |text: &str, unit: &str| {
        alloc::format!(
            "master: Dim\nname.de: D\nname.en: D\nname.es: D\nname.it: D\nname.fr: D\nprompt.de: P\nprompt.en: P\nprompt.es: P\nprompt.it: P\nprompt.fr: P\n\
             text.de: Breite {text}\ntext.en: Width {text}\ntext.es: {text}\ntext.it: {text}\ntext.fr: {text}\n\n\
             [Shape]\nWidth = 40 mm\nHeight = 10 mm\n\n[Field]\nRow  Value = Width*2; Unit = {unit}; Format = \"0 u\"; Type = 2\n\n\
             [Geometry]\nMoveTo  X = 0; Y = 0\nLineTo  X = Width; Y = 0\n"
        )
    };
    let build = |m: alloc::string::String| {
        let files = move |f: &str| match f {
            "stencil.txt" => Some(alloc::string::String::from(ST)),
            "dim.master" => Some(m.clone()),
            _ => None,
        };
        stencil::build(&files, Measure::Metric)
    };
    let built = build(master("{fld 0}", "mm")).expect("a master with a field builds");
    let doc = &built.doc;
    let m = doc.masters().next().expect("the master");
    let slot = doc.master(m).and_then(|x| x.master_shape()).expect("the master shape");
    let ms = ShapeRef { owner: Owner::Master(m), slot };
    assert_eq!(field::plain(doc, ms), "Breite 80 mm");
    let value = doc.sym("Value").and_then(|v| doc.sheet(SheetRef::Shape(ms)).map(|s| s.find(&diagram_core::CellAddr::row(diagram_core::SecKey::one(doc.sym("Field").unwrap()), diagram_core::RowKey::Index(0), v))));
    match value {
        Some(diagram_core::Local::Cell(c)) => assert_eq!(c.unit, Some(Unit::Millimeters)),
        o => panic!("{o:?}"),
    }
    // an instance: the field comes along and follows the width
    let mut d = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let pg = d.pages().next().expect("a page");
    let s = {
        let mut tx = d.transaction("drop");
        let local = instance::import_master(&mut tx, doc, m).expect("import");
        let s = instance::place(&mut tx, pg, local, 2.0, 2.0, 1).expect("place");
        let w = tx.single("Width");
        tx.set_constant(SheetRef::Shape(s), &w, Value::Num(50.0 / 25.4), Some(Unit::Millimeters)).expect("width");
        Engine::new().recalc(&mut tx, &[SheetRef::Shape(s)]).expect("recalc");
        tx.commit();
        s
    };
    assert!(d.shape(s).and_then(|x| x.text()).is_some_and(|t| t.items.contains(&TextItem::Field(0))));
    assert_eq!(field::plain(&d, s), "Width 100 mm");
    let bytes = vsdx::write(&d, &vsdx::WriteOptions::DEFAULT).expect("write");
    let back = vsdx::read(&bytes, &vsdx::Limits::VSDX).expect("read");
    let s2 = back.doc.pages().next().and_then(|p| back.doc.all_shapes(Owner::Page(p)).next()).expect("the shape");
    assert_eq!(field::plain(&back.doc, s2), "Width 100 mm");
    // refused: a mark without its row, a unit that is none
    let e = build(master("{fld 1}", "mm")).expect_err("a mark without its row");
    assert!(e.message.contains("{fld 1}"), "{e}");
    let e = build(master("{fld 0}", "Width")).expect_err("no unit");
    assert!(e.message.contains("Unit"), "{e}");
}

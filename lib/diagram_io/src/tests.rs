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

// (2026-12-03) a formula's text in a cell of numbers: the file holds the number (Visio 16 read V='1pt'
// U='PT' as 1 inch and drew a line that thick), and a file an older version wrote with the text reads
// back as the number and is written so again
#[test]
fn texts_in_number_cells_are_written_as_numbers() {
    use diagram_core::formula::Engine;
    use diagram_core::{Cell, CellAddr, Formula, Owner, ShapeData, ShapeKind, ShapeRef, SheetRef, Value};

    let mut d = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let pg = d.pages().next().expect("a page");
    let weight = d.intern("LineWeight");
    let f = d.intern("INDEX(1,\"1pt;1.5pt;2pt\")");
    let mut data = ShapeData::new(ShapeKind::Shape);
    data.sheet.cells.push(Cell { name: weight, value: Value::Num(0.0), formula: Formula::Expr(f), unit: None, error: None, stale: false });
    let slot = d.page_mut(pg).expect("page").shapes.insert(None, 1, data).expect("shape");
    let s = SheetRef::Shape(ShapeRef { owner: Owner::Page(pg), slot });
    {
        let mut tx = d.transaction("calc");
        Engine::new().recalc(&mut tx, &[s]).expect("recalc");
        tx.commit();
    }
    let page = |bytes: &[u8]| {
        let entries = archive::read(bytes, archive::Limits::default()).expect("zip");
        let e = entries.iter().find(|e| e.name == "visio/pages/page1.xml").expect("page part");
        alloc::string::String::from(core::str::from_utf8(&e.data).expect("utf-8"))
    };
    let good = vsdx::write(&d, &vsdx::WriteOptions::DEFAULT).expect("write");
    let cell = "<Cell N='LineWeight' V='0.020833333333333332' U='PT' F=";
    assert!(page(&good).contains(cell), "{}", page(&good));
    // the same file with the text, as an older version wrote it
    {
        let mut tx = d.transaction("old");
        let t = tx.intern("1.5pt");
        let unit = tx.doc().resolve(s, &CellAddr::single(weight)).unit();
        tx.set_result_unit(s, &CellAddr::single(weight), Value::Text(t), None, unit).expect("old value");
        tx.commit();
    }
    let old = vsdx::write(&d, &vsdx::WriteOptions::DEFAULT).expect("write");
    assert!(page(&old).contains("<Cell N='LineWeight' V='1.5pt' U='PT' F="), "{}", page(&old));
    let back = vsdx::read(&old, &vsdx::Limits::VSDX).expect("read");
    assert_eq!(vsdx::write(&back.doc, &vsdx::WriteOptions::DEFAULT).expect("write again"), good);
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
    // (JD52 Visio check) TxtAngle alone is part of a text block too
    {
        let b = build(&master("", "", &part.replace("QuickStyleFillColor = 101", "TxtAngle = 0 deg"))).expect("a part with TxtAngle builds");
        let d = &b.doc;
        let m = d.masters().next().expect("the master");
        let slot = d.master(m).and_then(|x| x.master_shape()).expect("the master shape");
        let k = d.shape(ShapeRef { owner: Owner::Master(m), slot }).and_then(|s| s.children().next()).expect("the part");
        let f = |n: &str| d.sym(n).and_then(|c| d.resolve(SheetRef::Shape(k), &CellAddr::single(c)).formula().expr()).map(|f| alloc::string::String::from(d.str(f))).unwrap_or_default();
        assert_eq!((f("TxtWidth"), f("TxtPinX")), (alloc::string::String::from("Width*1"), alloc::string::String::from("Width*0.5")));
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
    // (JD52) a part's field marks name rows of its own [Field]: with the row it builds, without it
    // (or with the row on the master shape only) it is refused
    let with_field = part.replace("text.fr: Gauche\n", "text.fr: Gauche {fld 0}\n").replace("\n[Geometry]", "\n[Field]\nRow  Value = Sheet.1!Width; Unit = mm; Format = \"0\"; Type = 2\n\n[Geometry]");
    assert!(build(&master("", "", &with_field)).is_ok(), "a part with a field builds");
    let without = part.replace("text.fr: Gauche\n", "text.fr: Gauche {fld 0}\n");
    assert!(refused(&master("", "", &without), "Feldmarke"));
    assert!(refused(&master("", "\n[Field]\nRow  Value = Width; Type = 2", &without), "Feldmarke"));
}

// (JD52, SH-G02) layers and categories: `layer:` and `shape_categories:` in stencil.txt for every
// master, a master's header overrides (`-`: none), a master's own [User] msvShapeCategories wins;
// the master page's Layer rows and JFD_Layer<n>, every shape on them; a drop brings the layer to
// the page in the language of the drop, a second drop in another language takes the page's
#[test]
fn stencil_layers_and_categories() {
    use crate::stencil;
    use diagram_core::{instance, Owner, ShapeRef, SheetRef};

    let st = |extra: &str| alloc::format!("stencil: Test\nfile: test\nname.de: T\nname.en: T\nname.es: T\nname.it: T\nname.fr: T\ncategory: flowchart\nmasters: a, b, c, d\n{extra}");
    let names = "name.de: A\nname.en: A\nname.es: A\nname.it: A\nname.fr: A\nprompt.de: P\nprompt.en: P\nprompt.es: P\nprompt.it: P\nprompt.fr: P\n";
    let body = "\n[Shape]\nWidth = 20 mm\nHeight = 10 mm\n\n[Geometry]\nMoveTo  X = 0; Y = 0\nLineTo  X = Width; Y = 0\nLineTo  X = Width; Y = Height\nLineTo  X = 0; Y = 0\n";
    let master = |nu: &str, head: &str, tail: &str| alloc::format!("master: {nu}\n{names}{head}{body}{tail}");
    let build = |st_extra: &str, a_head: &str, d_tail: &str| {
        let (s, a) = (st(st_extra), master("Box A", a_head, ""));
        let (b, c, d) = (master("Box B", "layer: Connector\nshape_categories: -\n", ""), master("Box C", "layer: -\n", ""), master("Box D", "", d_tail));
        let files = move |f: &str| match f {
            "stencil.txt" => Some(s.clone()),
            "a.master" => Some(a.clone()),
            "b.master" => Some(b.clone()),
            "c.master" => Some(c.clone()),
            "d.master" => Some(d.clone()),
            _ => None,
        };
        stencil::build(&files, Measure::Metric)
    };
    let built = build("layer: Flowchart\nshape_categories: Flowchart;Process\n", "", "\n[User]\nmsvShapeCategories: Value = \"Own\"\n").expect("builds");
    let doc = &built.doc;
    let ms: alloc::vec::Vec<diagram_core::MasterRef> = doc.masters().collect();
    let shape_of = |d: &diagram_core::Document, m: diagram_core::MasterRef| ShapeRef { owner: Owner::Master(m), slot: d.master(m).and_then(|x| x.master_shape()).expect("master shape") };
    let layer_rows = |m| doc.section_rows(SheetRef::Master(m), diagram_core::SecKey::one(doc.sym("Layer").expect("Layer"))).into_iter().map(|r| (alloc::string::String::from(r.text("Name").unwrap_or("")), alloc::string::String::from(r.text("NameUniv").unwrap_or("")))).collect::<alloc::vec::Vec<_>>();
    let user = |d: &diagram_core::Document, s: SheetRef, n: &str| {
        d.sym(n).and_then(|r| d.resolve(s, &diagram_core::CellAddr::row(diagram_core::SecKey::one(d.sym("User").unwrap()), diagram_core::RowKey::Named(r), d.sym("Value").unwrap())).value().text()).map(|t| alloc::string::String::from(d.str(t)))
    };
    // A: the stencil's layer and categories
    assert_eq!(layer_rows(ms[0]), alloc::vec![(alloc::string::String::from("Flussdiagramm"), alloc::string::String::from("Flowchart"))]);
    assert_eq!(user(doc, SheetRef::Master(ms[0]), "JFD_Layer1").as_deref(), Some("Flussdiagramm|Flowchart|Diagrama de flujo|Diagramma di flusso|Organigramme"));
    assert_eq!(doc.layer_members(shape_of(doc, ms[0])), alloc::vec![0]);
    assert_eq!(user(doc, SheetRef::Shape(shape_of(doc, ms[0])), "msvShapeCategories").as_deref(), Some("Flowchart;Process"));
    // B: its own layer, no categories; C: no layer; D: its own categories
    assert_eq!(layer_rows(ms[1]).first().map(|l| l.1.as_str()), Some("Connector"));
    assert_eq!(user(doc, SheetRef::Shape(shape_of(doc, ms[1])), "msvShapeCategories"), None);
    assert!(layer_rows(ms[2]).is_empty() && doc.layer_members(shape_of(doc, ms[2])).is_empty());
    assert_eq!(user(doc, SheetRef::Shape(shape_of(doc, ms[3])), "msvShapeCategories").as_deref(), Some("Own"));
    // dropped in English, then in German: one page layer "Flowchart", both shapes on it
    let mut d = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let pg = d.pages().next().expect("a page");
    let mut tx = d.transaction("drop");
    let local = instance::import_master(&mut tx, doc, ms[0]).expect("import");
    let s1 = instance::place(&mut tx, pg, local, 1.0, 1.0, 1).expect("place");
    let s2 = instance::place(&mut tx, pg, local, 2.0, 1.0, 0).expect("place");
    let _ = tx.commit();
    let layers = d.layers(pg);
    assert_eq!(layers.len(), 1);
    assert_eq!((layers[0].text("Name"), layers[0].text("NameUniv")), (Some("Flowchart"), Some("Flowchart")));
    assert_eq!((d.layer_members(s1), d.layer_members(s2)), (alloc::vec![0], alloc::vec![0]));
    // a master without layers keeps its UniqueID whatever the stencil's layers
    let plain = build("", "", "").expect("builds");
    let again = build("layer: Flowchart\n", "", "").expect("builds");
    let uid = |b: &stencil::Built, k: usize| b.doc.masters().nth(k).and_then(|m| b.doc.master(m)).and_then(|m| m.header.unique_id).map(|u| alloc::string::String::from(b.doc.str(u)));
    assert_eq!(uid(&plain, 2), uid(&again, 2), "C (layer: -) keeps its UniqueID");
    assert_ne!(uid(&plain, 0), uid(&again, 0), "A on a layer gets a new one");
    // refused: an unknown layer, categories in the header and in [User] together
    let refused = |r: Result<stencil::Built, stencil::SourceError>, what: &str| r.err().is_some_and(|e| e.message.contains(what));
    assert!(refused(build("layer: Kitchen\n", "", ""), "unbekannte Ebene"));
    assert!(refused(build("", "shape_categories: X\n\n[User]\nmsvShapeCategories: Value = \"Y\"\n", ""), "schon selbst"));
    assert!(refused(build("shape_categories: A; B\n", "", ""), "keine Liste"));
}

// (JD52, SH-G02) layers.txt beside stencil.txt: the stencil's layers and categories, sections by
// master stem (`*`), the first that matches counts; a master's own header beats it
#[test]
fn stencil_layers_txt() {
    use crate::stencil;
    use diagram_core::{Owner, ShapeRef, SheetRef};

    let names = "name.de: A\nname.en: A\nname.es: A\nname.it: A\nname.fr: A\nprompt.de: P\nprompt.en: P\nprompt.es: P\nprompt.it: P\nprompt.fr: P\n";
    let body = "\n[Shape]\nWidth = 20 mm\nHeight = 10 mm\n\n[Geometry]\nMoveTo  X = 0; Y = 0\nLineTo  X = Width; Y = 0\nLineTo  X = Width; Y = Height\nLineTo  X = 0; Y = 0\n";
    let master = |nu: &str, head: &str| alloc::format!("master: {nu}\n{names}{head}{body}");
    let build = |st_extra: &str, layers: &str| {
        let s = alloc::format!("stencil: Test\nfile: test\nname.de: T\nname.en: T\nname.es: T\nname.it: T\nname.fr: T\ncategory: flowchart\nmasters: box, own, plain, door_1, door_2\n{st_extra}");
        let l = alloc::string::String::from(layers);
        let ms = [master("Box", ""), master("Own", "layer: Callout\n"), master("Plain", ""), master("Door 1", ""), master("Door 2", "")];
        let files = move |f: &str| match f {
            "stencil.txt" => Some(s.clone()),
            "layers.txt" if !l.is_empty() => Some(l.clone()),
            "box.master" => Some(ms[0].clone()),
            "own.master" => Some(ms[1].clone()),
            "plain.master" => Some(ms[2].clone()),
            "door_1.master" => Some(ms[3].clone()),
            "door_2.master" => Some(ms[4].clone()),
            _ => None,
        };
        stencil::build(&files, Measure::Metric)
    };
    let built = build("", "# comment\nlayer: Flowchart\nshape_categories: Flowchart\n\n[plain]\nlayer: -\n\n[door_*, box]\nlayer: Building Envelope, Door\nshape_categories: -\n").expect("builds");
    let doc = &built.doc;
    let ms: alloc::vec::Vec<diagram_core::MasterRef> = doc.masters().collect();
    let univ = |m| doc.section_rows(SheetRef::Master(m), diagram_core::SecKey::one(doc.sym("Layer").expect("Layer"))).into_iter().map(|r| alloc::string::String::from(r.text("NameUniv").unwrap_or(""))).collect::<alloc::vec::Vec<_>>();
    let cats = |m: diagram_core::MasterRef| {
        let s = SheetRef::Shape(ShapeRef { owner: Owner::Master(m), slot: doc.master(m).and_then(|x| x.master_shape()).expect("master shape") });
        doc.sym("msvShapeCategories").and_then(|r| doc.resolve(s, &diagram_core::CellAddr::row(diagram_core::SecKey::one(doc.sym("User").unwrap()), diagram_core::RowKey::Named(r), doc.sym("Value").unwrap())).value().text()).map(|t| alloc::string::String::from(doc.str(t)))
    };
    // box: the first section naming it; own: its header; plain: no layer, the categories; door_2: door_*
    assert_eq!(univ(ms[0]), ["Building Envelope", "Door"]);
    assert_eq!(cats(ms[0]), None);
    assert_eq!(univ(ms[1]), ["Callout"]);
    assert_eq!(cats(ms[1]).as_deref(), Some("Flowchart"));
    assert!(univ(ms[2]).is_empty());
    assert_eq!(cats(ms[2]).as_deref(), Some("Flowchart"));
    assert_eq!(univ(ms[4]), ["Building Envelope", "Door"]);
    // the same as stencil.txt saying it
    let same = build("layer: Flowchart\nshape_categories: Flowchart\n", "").expect("builds");
    let by_txt = build("", "layer: Flowchart\nshape_categories: Flowchart\n").expect("builds");
    let uid = |b: &stencil::Built, k: usize| b.doc.masters().nth(k).and_then(|m| b.doc.master(m)).and_then(|m| m.header.unique_id).map(|u| alloc::string::String::from(b.doc.str(u)));
    assert_eq!(uid(&same, 0), uid(&by_txt, 0));
    // refused: a section for no master, the key in both files, a layer over a master's own, unknown keys
    let refused = |r: Result<stencil::Built, stencil::SourceError>, what: &str| r.err().is_some_and(|e| e.message.contains(what));
    assert!(refused(build("", "[window_*]\nlayer: Window\n"), "trifft keinen Master"));
    // a section after one that takes all its masters
    assert!(refused(build("", "[door_*]\nlayer: Door\n\n[door_2]\nlayer: Window\n"), "trifft keinen Master"));
    assert!(refused(build("layer: Flowchart\n", "layer: Callout\n"), "steht schon in layers.txt"));
    assert!(refused(build("", "[own]\nlayer: Window\n"), "steht im Master"));
    assert!(refused(build("", "colour: red\n"), "unbekannter Schlüssel"));
    assert!(refused(build("", "[box]\n"), "weder layer"));
    assert!(refused(build("", "layer: Flowchart\nlayer: Callout\n"), "doppelt"));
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
    assert_eq!(field::plain(doc, ms), "Titel\n1/1/2026");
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
    // (JD28) ... and marks that do not count 0, 1, 2 ... in the text (Visio counts them)
    let two = |text: &str| master(text, "mm").replace("\n\n[Geometry]", "\nRow  Value = Height; Unit = mm; Format = \"0 u\"; Type = 2\n\n[Geometry]");
    build(two("{fld 0} x {fld 1}")).expect("marks in order");
    for t in ["{fld 1}", "{fld 1} x {fld 0}", "{fld 0} x {fld 0}"] {
        let e = build(two(t)).expect_err("marks out of order");
        assert!(e.message.contains("an Stelle"), "{t}: {e}");
    }
}

// ---------------------------------------------------------------- (JD22 designs) design parts

// a new drawing (NetLab) with a rectangle: the document, its page, the rectangle
fn themed_drawing() -> (diagram_core::Document, diagram_core::PageRef, diagram_core::ShapeRef) {
    use diagram_core::formula::Engine;
    use diagram_core::ops::{self, Basic};
    use diagram_core::Owner;
    let mut d = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let pg = d.pages().next().expect("a page");
    let mut tx = d.transaction("box");
    let s = ops::new_shape(&mut tx, &mut Engine::new(), Owner::Page(pg), Basic::Rectangle, [1.0, 1.0], [2.0, 1.5]).expect("a box");
    tx.commit();
    (d, pg, s)
}

// a THEMEVAL name's colour on a shape (0xRRGGBB; u32::MAX: none)
fn theme_color(doc: &diagram_core::Document, s: diagram_core::ShapeRef, name: &str) -> u32 {
    use diagram_core::formula::{Color, Engine, Outcome, Val};
    use diagram_core::{CellAddr, SheetRef};
    let a = CellAddr::single(doc.sym("PinX").expect("PinX"));
    match Engine::new().evaluate_text(doc, SheetRef::Shape(s), &a, &alloc::format!("THEMEVAL(\"{name}\")")) {
        Ok(Outcome::Value(v)) => match v.plain() {
            Val::Color(Color::Rgb(r, g, b)) => (*r as u32) << 16 | (*g as u32) << 8 | *b as u32,
            _ => u32::MAX,
        },
        _ => u32::MAX,
    }
}

fn round_trip(doc: &diagram_core::Document) -> diagram_core::Document {
    let bytes = vsdx::write(doc, &vsdx::WriteOptions::DEFAULT).expect("write");
    vsdx::read(&bytes, &vsdx::Limits::VSDX).expect("read").doc
}

// colours of Kontur and effects of Kontrast on a NetLab page: one mixed part with exactly the
// page's numbers (as Visio writes a mix), the colours follow, the file reads back the same; undo
// takes it back; a design applied afterwards sets all five numbers and drops the mixed part
#[test]
fn design_parts_mix_round_trip() {
    use diagram_core::design::apply::{self, Ids, Scope};
    use diagram_core::design::catalog::{self, CONTOUR, CONTRAST, NETLAB};
    use diagram_core::design::parts::{self, Kind};
    use diagram_core::formula::Engine;

    let (mut d, pg, s) = themed_drawing();
    let netlab = catalog::netlab();
    let contour = catalog::contour();
    let contrast = catalog::contrast();
    assert_eq!(theme_color(&d, s, "AccentColor2"), netlab.colors[5]);
    let before = d.themes.clone();
    let mut eng = Engine::new();
    let mut tx = d.transaction("colours");
    parts::apply_part(&mut tx, &mut eng, Kind::Colors, &contour.theme_xml(), Scope::All).expect("colours");
    parts::apply_part(&mut tx, &mut eng, Kind::Effects, &contrast.theme_xml(), Scope::All).expect("effects");
    let mut change = tx.commit().expect("a change");
    let ids = apply::page_ids(&d, pg).expect("a design");
    assert_eq!(ids.ids, [NETLAB, CONTOUR, CONTRAST, NETLAB, NETLAB]);
    assert_eq!(d.themes.len(), 1, "one part with exactly the page's numbers");
    assert!(parts::is_mix(&d.themes[0].data));
    assert_eq!(Ids::of_part(&d.themes[0].data), Some(ids.clone()));
    assert_eq!(parts::component_name(&d.themes[0].data, Kind::Colors), "Contour");
    assert_eq!(theme_color(&d, s, "AccentColor2"), contour.colors[5]);
    // the file
    let back = round_trip(&d);
    let bp = back.pages().next().expect("a page");
    assert_eq!(apply::page_ids(&back, bp), Some(ids.clone()));
    let datas = |x: &diagram_core::Document| x.themes.iter().map(|t| t.data.clone()).collect::<alloc::vec::Vec<_>>();
    assert_eq!(datas(&back), datas(&d));
    // undo
    assert!(change.undo(&mut d));
    assert_eq!(d.themes, before);
    assert_eq!(apply::page_ids(&d, pg).map(|i| i.ids), Some([NETLAB; 5]));
    assert!(change.redo(&mut d));
    // a design afterwards: all five numbers, the mixed part goes
    let mut tx = d.transaction("design");
    apply::apply(&mut tx, &mut eng, CONTOUR, &contour.theme_xml(), Scope::All, 0).expect("design");
    tx.commit();
    assert_eq!(apply::page_ids(&d, pg).map(|i| i.ids), Some([CONTOUR; 5]));
    assert_eq!(d.themes.len(), 1);
    assert!(!parts::is_mix(&d.themes[0].data));
}

// an own colour set: a hidden master with the msvTheme rows, the page's part with a custom
// colour scheme (65535 and the GUID), ColorSchemeIndex = USE("{GUID}") with 65535; the engine
// takes the colours from the master ([MS-VSDX] 2.2.7.4.8), the variants from the part; the
// file reads back with the same set
#[test]
fn design_color_set_round_trip() {
    use diagram_core::design::apply::{self, Scope};
    use diagram_core::design::parts::{self, ColorSet};
    use diagram_core::formula::Engine;
    use diagram_core::{CellAddr, Formula, Owner, SheetRef};

    let (mut d, pg, s) = themed_drawing();
    let set = ColorSet {
        name: alloc::string::String::from("Probe"),
        guid: alloc::string::String::from("{607B9721-4772-4316-8E40-00608CF305B2}"),
        colors: [0x202020, 0xFAFAFA, 0x8A2BE2, 0x2E8B57, 0xD2691E, 0x4682B4, 0xB22222, 0x808000, 0xF0F0F0],
    };
    let mut eng = Engine::new();
    let mut tx = d.transaction("set");
    parts::apply_colors(&mut tx, &mut eng, &set, Scope::All).expect("the set");
    tx.commit();
    let ps = SheetRef::Page(pg);
    let csi = CellAddr::single(d.sym("ColorSchemeIndex").expect("cell"));
    let r = d.resolve(ps, &csi);
    assert_eq!(r.num(), Some(65535.0));
    assert!(matches!(r.formula(), Formula::Expr(f) if d.str(f) == alloc::format!("USE(\"{}\")", set.guid)));
    assert_eq!(parts::page_color_guid(&d, pg).as_deref(), Some(set.guid.as_str()));
    assert_eq!(parts::file_color_sets(&d), alloc::vec![set.clone()]);
    assert_eq!(theme_color(&d, s, "AccentColor"), 0x8A2BE2);
    assert_eq!(theme_color(&d, s, "Dark"), 0x202020);
    assert_eq!(theme_color(&d, s, "BackgroundColor"), 0xF0F0F0);
    assert_eq!(theme_color(&d, s, "VariantColor1"), set.variants()[0][0]);
    let text = core::str::from_utf8(&d.themes[0].data).expect("utf-8");
    assert!(text.contains(&alloc::format!("schemeEnum=\"65535\" schemeGUID=\"{}\"", set.guid)), "{text}");
    // the file
    let mut back = round_trip(&d);
    let bp = back.pages().next().expect("a page");
    let bs = back.all_shapes(Owner::Page(bp)).next().expect("the box");
    assert_eq!(parts::file_color_sets(&back), alloc::vec![set.clone()]);
    assert_eq!(parts::page_color_guid(&back, bp).as_deref(), Some(set.guid.as_str()));
    assert_eq!(theme_color(&back, bs, "AccentColor"), 0x8A2BE2);
    let m = back.masters().next().expect("the master");
    let h = back.master(m).expect("master").header.clone();
    assert!(h.unique_id.is_some_and(|u| back.str(u) == set.guid));
    assert!(h.attrs.iter().any(|(n, v)| back.str(*n) == "Hidden" && back.str(*v) == "1"));
    // the master's colours win over the part's (Visio's rule for a custom scheme)
    let ms = SheetRef::Shape(back.all_shapes(Owner::Master(m)).next().expect("its shape"));
    let mut tx = back.transaction("edit");
    tx.set_user_formula(ms, "msvThemeAccentColor", "RGB(1,2,3)").expect("row");
    Engine::new().recalc(&mut tx, &[ms]).expect("recalc");
    tx.commit();
    assert_eq!(theme_color(&back, bs, "AccentColor"), 0x010203);
    // another design: ColorSchemeIndex a number again, the master stays in the file
    let mut tx = d.transaction("design");
    let netlab = diagram_core::design::catalog::netlab();
    apply::apply(&mut tx, &mut eng, netlab.id, &netlab.theme_xml(), Scope::All, 0).expect("design");
    tx.commit();
    let r = d.resolve(ps, &csi);
    assert_eq!(r.num(), Some(netlab.id as f64));
    assert!(!matches!(r.formula(), Formula::Expr(_)));
    assert_eq!(parts::file_color_sets(&d).len(), 1);
    assert_eq!(d.themes.len(), 1);
}

// an own colour set is a numbered colour scheme in the page's part: no master, the number in
// ColorSchemeIndex; a set of another name with the same number takes the next one
#[test]
fn design_numbered_color_set_round_trip() {
    use diagram_core::design::apply::{self, Scope};
    use diagram_core::design::parts::{self, ColorSet};
    use diagram_core::formula::Engine;
    use diagram_core::Owner;

    let (mut d, pg, s) = themed_drawing();
    let name = |n: &str| alloc::string::String::from(n);
    let colors = [0x202020, 0xFAFAFA, 0x8A2BE2, 0x2E8B57, 0xD2691E, 0x4682B4, 0xB22222, 0x808000, 0xF0F0F0];
    let set = ColorSet { name: name("Probe"), guid: ColorSet::guid_of(62_010), colors };
    let mut eng = Engine::new();
    let mut tx = d.transaction("set");
    parts::apply_colors(&mut tx, &mut eng, &set, Scope::All).expect("the set");
    tx.commit();
    assert_eq!(apply::page_ids(&d, pg).map(|i| i.ids[1]), Some(62_010));
    assert_eq!(d.masters().count(), 0);
    assert_eq!(theme_color(&d, s, "AccentColor"), 0x8A2BE2);
    assert_eq!(theme_color(&d, s, "BackgroundColor"), 0xF0F0F0);
    let back = round_trip(&d);
    let bp = back.pages().next().expect("a page");
    let bs = back.all_shapes(Owner::Page(bp)).next().expect("the box");
    assert_eq!(parts::file_color_sets(&back), alloc::vec![set.clone()]);
    assert_eq!(parts::page_color_guid(&back, bp).as_deref(), Some(set.guid.as_str()));
    assert_eq!(theme_color(&back, bs, "AccentColor"), 0x8A2BE2);
    // edited (the same name): the same number, the new colours
    let edited = ColorSet { colors: [0x202020, 0xFAFAFA, 0x112233, 0x2E8B57, 0xD2691E, 0x4682B4, 0xB22222, 0x808000, 0xF0F0F0], ..set.clone() };
    let mut tx = d.transaction("edit");
    parts::apply_colors(&mut tx, &mut eng, &edited, Scope::All).expect("the set");
    tx.commit();
    assert_eq!((theme_color(&d, s, "AccentColor"), d.themes.len()), (0x112233, 1));
    // another one with that number
    let other = ColorSet { name: name("Andere"), ..set };
    let mut tx = d.transaction("other");
    parts::apply_colors(&mut tx, &mut eng, &other, Scope::All).expect("the set");
    tx.commit();
    assert_eq!(apply::page_ids(&d, pg).map(|i| i.ids[1]), Some(62_011));
    assert_eq!(theme_color(&d, s, "AccentColor"), 0x8A2BE2);
}

// Verzierung: the page's EmbellishmentIndex, 0 the variant's own (NetLab: 2)
#[test]
fn design_embellishment() {
    use diagram_core::design::apply::Scope;
    use diagram_core::design::parts;
    use diagram_core::formula::{Engine, Outcome, Val};
    use diagram_core::{CellAddr, SheetRef};

    let (mut d, pg, s) = themed_drawing();
    let prop = |doc: &diagram_core::Document| {
        let a = CellAddr::single(doc.sym("PinX").expect("PinX"));
        match Engine::new().evaluate_text(doc, SheetRef::Shape(s), &a, "THEMEPROP(\"Embellishment\")") {
            Ok(Outcome::Value(Val::Num(n))) => n,
            _ => f64::NAN,
        }
    };
    assert_eq!(parts::embellishment(&d, pg), 0);
    assert_eq!(prop(&d), 2.0);
    let mut eng = Engine::new();
    let mut tx = d.transaction("high");
    parts::set_embellishment(&mut tx, &mut eng, Scope::All, 3).expect("high");
    tx.commit();
    assert_eq!(parts::embellishment(&d, pg), 3);
    assert_eq!(prop(&d), 3.0);
    let back = round_trip(&d);
    assert_eq!(parts::embellishment(&back, back.pages().next().expect("page")), 3);
    let mut tx = d.transaction("auto");
    parts::set_embellishment(&mut tx, &mut eng, Scope::All, 0).expect("auto");
    tx.commit();
    assert_eq!(prop(&d), 2.0);
}

// the style "Text Only" of a new document sets its text where Visio 16 sets it: top left,
// without margins (blank.rs); the styles beside it keep the centre
#[test]
fn text_only_is_top_left() {
    use diagram_core::{CellAddr, DocKind, RowKey, SecKey, SheetRef};
    let doc = crate::blank::new_document(DocKind::Drawing, crate::blank::Measure::Metric);
    let get = |style: &str| -> [f64; 6] {
        let sheet = SheetRef::Style(doc.style_by_name_u(style).unwrap());
        let n = |a: &CellAddr| doc.resolve(sheet, a).num().unwrap();
        let single = |c: &str| n(&CellAddr::single(doc.sym(c).unwrap()));
        let align = n(&CellAddr::row(SecKey::one(doc.sym("Paragraph").unwrap()), RowKey::Index(0), doc.sym("HorzAlign").unwrap()));
        [align, single("VerticalAlign"), single("LeftMargin"), single("RightMargin"), single("TopMargin"), single("BottomMargin")]
    };
    assert_eq!(get("Text Only"), [0.0; 6]);
    let m = 4.0 / 72.0;
    for other in ["Normal", "None", "Connector"] {
        assert_eq!(get(other), [1.0, 1.0, m, m, m, m], "{other}");
    }
}

// (JD32) a clipPath that clips nothing (an editor's export) is accepted, measured by the curves'
// true extent (not their control points); one that would cut off, one of another shape and a
// reference to nothing are refused; the rest of defs is skipped
#[test]
fn svg_clip_paths() {
    use crate::stencil_svg::import;
    let svg = |clip: &str, body: &str| {
        alloc::format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 48 48\" fill=\"none\"><g clip-path=\"url(#c)\">{body}</g><defs><clipPath id=\"c\">{clip}</clipPath><linearGradient id=\"g\"/></defs></svg>")
    };
    // the arch's control points reach y = -2, the curve itself only 4.5
    let arch = "<path d=\"M4 24C4 -2 44 -2 44 24Z\" fill=\"#123456\"/>";
    let ok = import("a.svg", &svg("<rect x=\"4\" y=\"4\" width=\"40\" height=\"40\"/>", arch)).expect("a clip around everything");
    assert_eq!(ok.layers.len(), 1);
    assert!(import("a.svg", &svg("<rect width=\"48\" height=\"48\" transform=\"translate(2 2)\"/>", arch)).is_ok());
    let refused = |clip: &str, body: &str, what: &str| import("a.svg", &svg(clip, body)).err().is_some_and(|e| e.message.contains(what));
    assert!(refused("<rect width=\"30\" height=\"48\"/>", arch, "schneidet etwas ab"));
    assert!(refused("<rect x=\"4\" y=\"6\" width=\"40\" height=\"40\"/>", arch, "schneidet etwas ab"));
    assert!(refused("<circle cx=\"24\" cy=\"24\" r=\"30\"/>", arch, "nur ein Rechteck"));
    assert!(refused("<rect width=\"48\" height=\"48\" rx=\"4\"/>", arch, "nur ein Rechteck"));
    let missing = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 48 48\"><g clip-path=\"url(#x)\"><rect width=\"4\" height=\"4\"/></g></svg>";
    assert!(import("a.svg", missing).err().is_some_and(|e| e.message.contains("das es nicht gibt")));
}

// (JD34) a link (<a>, the Kubernetes icon cm.svg wraps a path in one) is drawn as a group: its
// children are drawn with its transform and its style; hidden with it; its href does not matter
#[test]
fn svg_link_is_a_group() {
    use crate::stencil_svg::{import, Seg};
    let svg = |link: &str| {
        alloc::format!("<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" viewBox=\"0 0 10 10\"><rect width=\"2\" height=\"2\" fill=\"#326CE5\"/>{link}</svg>")
    };
    let art = import("a.svg", &svg("<a id=\"a1\" xlink:href=\"https://example.org\" transform=\"translate(5 5)\" fill=\"#FFFFFF\"><path d=\"M0 0H2V2H0Z\"/></a>")).expect("a link reads");
    assert_eq!(art.layers.len(), 2, "the link's path in its own format: {:?}", art.layers);
    let white = &art.layers[1];
    assert_eq!(white.fmt.fill.as_deref(), Some("#FFFFFF"));
    // translated by (5, 5) in a 10 x 10 viewBox: x from 0.5 to 0.7, y (up) from 0.3 to 0.5
    let sec = &white.sections[0];
    let near = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]).abs() < 1e-9 && (p[1] - q[1]).abs() < 1e-9;
    assert!(near(sec.start, [0.5, 0.5]), "{:?}", sec.start);
    assert!(sec.segs.iter().any(|s| matches!(s, Seg::Line(p) if near(*p, [0.7, 0.3]))), "{:?}", sec.segs);
    // a hidden link hides what it holds
    let hidden = import("a.svg", &svg("<a display=\"none\"><path d=\"M0 0H2V2H0Z\" fill=\"#FFFFFF\"/></a>")).expect("a hidden link reads");
    assert_eq!(hidden.layers.len(), 1);
}

// (JD32) svg: in a part's header (an SVG of two formats: the part a group of two subshapes as large
// as the part) and notice: in stencil.txt (Built::notice and the document property Kommentare)
#[test]
fn stencil_part_svg_and_notice() {
    use crate::stencil;
    use diagram_core::{CellAddr, Owner, ShapeKind, ShapeRef, SheetRef};

    const ST: &str = "stencil: Test\nfile: test\nname.de: T\nname.en: T\nname.es: T\nname.it: T\nname.fr: T\ncategory: aws\nmasters: frame\nnotice: Icons (c) Someone, CC BY-ND 2.0\n";
    let names = "name.de: A\nname.en: A\nname.es: A\nname.it: A\nname.fr: A\nprompt.de: P\nprompt.en: P\nprompt.es: P\nprompt.it: P\nprompt.fr: P\n";
    let master = alloc::format!("master: Frame\n{names}\n[Shape]\nWidth = 80 mm\nHeight = 40 mm\n\n[Geometry]\nNoFill = TRUE\nMoveTo  X = 0; Y = 0\nLineTo  X = Width; Y = 0\nLineTo  X = Width; Y = Height\nLineTo  X = Geometry1.X1; Y = Geometry1.Y1\n\n[Part Icon]\nsvg: b.svg\n\n[Shape]\nPinX = GUARD(4 mm)\nPinY = GUARD(Sheet.1!Height-4 mm)\nWidth = GUARD(8 mm)\nHeight = GUARD(8 mm)\n");
    let files = move |f: &str| match f {
        "stencil.txt" => Some(alloc::string::String::from(ST)),
        "frame.master" => Some(master.clone()),
        "b.svg" => Some(alloc::string::String::from("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><rect width=\"10\" height=\"10\" fill=\"#ED7100\"/><path d=\"M2 2H8V8H2Z\" fill=\"#FFFFFF\"/></svg>")),
        _ => None,
    };
    let built = stencil::build(&files, Measure::Metric).expect("a frame with an icon part builds");
    assert_eq!(built.category, "aws");
    assert_eq!(built.names[1], "T");
    assert_eq!(built.notice.as_deref(), Some("Icons (c) Someone, CC BY-ND 2.0"));
    let doc = &built.doc;
    assert_eq!(crate::props::read(doc).description, "Icons (c) Someone, CC BY-ND 2.0");
    let m = doc.masters().next().expect("the master");
    let slot = doc.master(m).and_then(|x| x.master_shape()).expect("the master shape");
    let group = ShapeRef { owner: Owner::Master(m), slot };
    let part = doc.shape(group).and_then(|s| s.children().next()).expect("the icon part");
    assert_eq!(doc.shape(part).map(|s| s.header().kind), Some(ShapeKind::Group));
    let leaves: alloc::vec::Vec<ShapeRef> = doc.shape(part).map(|s| s.children().collect()).unwrap_or_default();
    assert_eq!(leaves.len(), 2);
    let pid = doc.shape(part).map_or(0, |s| s.id());
    let formula = |s: ShapeRef, n: &str| doc.sym(n).and_then(|c| doc.resolve(SheetRef::Shape(s), &CellAddr::single(c)).formula().expr()).map(|f| alloc::string::String::from(doc.str(f))).unwrap_or_default();
    assert_eq!(formula(leaves[0], "Width"), alloc::format!("GUARD(Sheet.{pid}!Width)"));
    let num = |s: ShapeRef, n: &str| doc.sym(n).and_then(|c| doc.resolve(SheetRef::Shape(s), &CellAddr::single(c)).num()).unwrap_or(f64::NAN);
    assert!((num(leaves[1], "Width") * 25.4 - 8.0).abs() < 1e-9);
    // the written file keeps the notice
    let (_, bytes) = stencil::build_vssx(&files, Measure::Metric).expect("the .vssx");
    let back = vsdx::read(&bytes, &vsdx::Limits::VSDX).expect("read back");
    assert_eq!(crate::props::read(&back.doc).description, "Icons (c) Someone, CC BY-ND 2.0");
}

// (JD37) [SvgColors]: a colour of the drawing written as a formula, Sheet.1! the master shape; the
// other colours stay; errors: no svg:, a colour twice, a Value that is a number
#[test]
fn stencil_svg_colors() {
    use crate::stencil;
    use diagram_core::{CellAddr, Owner, ShapeRef, SheetRef};

    const ST: &str = "stencil: Test\nfile: test\nname.de: T\nname.en: T\nname.es: T\nname.it: T\nname.fr: T\ncategory: general\nmasters: art\n";
    const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\" stroke=\"#2E343B\">\
<rect width=\"10\" height=\"5\" fill=\"#ACBFD3\"/><rect y=\"5\" width=\"10\" height=\"5\" fill=\"#3C9A5F\"/></svg>";
    let names = "name.de: A\nname.en: A\nname.es: A\nname.it: A\nname.fr: A\nprompt.de: P\nprompt.en: P\nprompt.es: P\nprompt.it: P\nprompt.fr: P\n";
    let master = |svg: &str, colors: &str| alloc::format!("master: Art\n{names}{svg}\n[Shape]\nWidth = 40 mm\nHeight = 20 mm\nFillForegnd = #1F5FA8\n\n[SvgColors]\n{colors}");
    let good = "Row  Color = #ACBFD3; Value = GUARD(TINT(Sheet.1!FillForegnd,40))\n";
    let build = |m: &str| {
        let m = alloc::string::String::from(m);
        let files = move |f: &str| match f {
            "stencil.txt" => Some(alloc::string::String::from(ST)),
            "art.master" => Some(m.clone()),
            "a.svg" => Some(alloc::string::String::from(SVG)),
            _ => None,
        };
        stencil::build(&files, Measure::Metric)
    };
    let built = build(&master("svg: a.svg\n", good)).expect("a master with [SvgColors] builds");
    let doc = &built.doc;
    let m = doc.masters().next().expect("the master");
    let slot = doc.master(m).and_then(|x| x.master_shape()).expect("the master shape");
    let group = ShapeRef { owner: Owner::Master(m), slot };
    let gid = doc.shape(group).map_or(0, |s| s.id());
    let kids: alloc::vec::Vec<ShapeRef> = doc.shape(group).map(|s| s.children().collect()).unwrap_or_default();
    assert_eq!(kids.len(), 2, "two formats, two subshapes");
    let fill = |s: ShapeRef| {
        let r = doc.resolve(SheetRef::Shape(s), &CellAddr::single(doc.sym("FillForegnd").unwrap()));
        let f = match r.formula() {
            diagram_core::Formula::Expr(x) => alloc::string::String::from(doc.str(x)),
            _ => alloc::string::String::new(),
        };
        let v = match r.value() {
            diagram_core::Value::Text(s) => Some(alloc::string::String::from(doc.str(s))),
            _ => None,
        };
        (f, v)
    };
    let (f0, _) = fill(kids[0]);
    assert_eq!(f0, alloc::format!("GUARD(TINT(Sheet.{gid}!FillForegnd,40))"));
    let (f1, v1) = fill(kids[1]);
    assert!(f1.is_empty() && v1.as_deref() == Some("#3C9A5F"), "{f1} {v1:?}");
    // the formula's value is computed at build time: Signalblau 40 lighter
    let (_, v0) = fill(kids[0]);
    assert!(v0.is_some_and(|v| v.starts_with('#') && v != "#1F5FA8" && v != "#ACBFD3"));
    let msg = |m: &str| build(m).err().map(|e| e.message).unwrap_or_default();
    assert!(msg(&master("", good)).contains("ohne svg:"));
    assert!(msg(&master("svg: a.svg\n", &alloc::format!("{good}{good}"))).contains("doppelt"));
    assert!(msg(&master("svg: a.svg\n", "Row  Color = #ACBFD3; Value = 5\n")).contains("Formel oder eine Farbe"));
    assert!(msg(&master("svg: a.svg\n", "Row  Value = GUARD(0)\n")).contains("Color = #RRGGBB"));
}

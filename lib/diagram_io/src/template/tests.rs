// the template build tool and the runtime helpers on small inline sources: a stencil of two
// masters, a template with pages, layers, a style, a rule set and a starter diagram

use super::*;
use crate::stencil::Built;
use crate::vsdx::Limits;

const STENCIL: &str = "stencil: T\nfile: t\nname.de: T\nname.en: T\nname.es: T\nname.it: T\nname.fr: T\ncategory: general\nmasters: box, note\n";

const BOX: &str = "\
master: Box
name.de: Kasten
name.en: Box
name.es: Caja
name.it: Scatola
name.fr: Boîte
prompt.de: p
prompt.en: p
prompt.es: p
prompt.it: p
prompt.fr: p
text.de: Kasten
text.en: Box
text.es: Caja
text.it: Scatola
text.fr: Boîte

[Shape]
Width = 20 mm
Width.us = 1 in
Height = 10 mm
Height.us = 0.5 in

[Geometry]
MoveTo X = 0; Y = 0
LineTo X = Width; Y = 0
LineTo X = Width; Y = Height
LineTo X = 0; Y = Height
LineTo X = 0; Y = 0\n";

const NOTE: &str = "\
master: Note
name.de: Notiz
name.en: Note
name.es: Nota
name.it: Nota
name.fr: Note
prompt.de: p
prompt.en: p
prompt.es: p
prompt.it: p
prompt.fr: p
style: Text Only

[Shape]
Width = 40 mm
Height = 10 mm\n";

fn stencil_doc(m: Measure) -> Built {
    let files = |n: &str| match n {
        "stencil.txt" => Some(String::from(STENCIL)),
        "box.master" => Some(String::from(BOX)),
        "note.master" => Some(String::from(NOTE)),
        _ => None,
    };
    stencil::build(&files, m).expect("the test stencil builds")
}

const TEMPLATE: &str = "\
template: Test Template
file: tt
name.de: Testvorlage
name.en: Test template
name.es: Plantilla de prueba
name.it: Modello di prova
name.fr: Modèle de test
description.de: Beschreibung
description.en: Description
description.es: Descripción
description.it: Descrizione
description.fr: Description
category: flowchart
order: 33
stencils: t
registers: cff
rules: rules.txt
starters: demo
default: demo
design: Contour
variant: 2
page1.de: Erste
page1.en: First
page1.es: Primera
page1.it: Prima
page1.fr: Première

[PageSheet]
PageWidth = 210 mm; PageHeight = 297 mm
PageWidth.us = 8.5 in; PageHeight.us = 11 in

[Style Normal]
Char.Size = 8 pt
LineWeight = 2 pt

[Layer]
Row Name.de = \"Notizen\"; Name.en = \"Notes\"; Name.es = \"Notas\"; Name.it = \"Note\"; Name.fr = \"Notes\"
    Print = FALSE

[Pages]
Page-1: BackPage = \"Background-1\"
Background-1: Background = TRUE
    Name.de = \"Hintergrund\"; Name.en = \"Background\"; Name.es = \"Fondo\"; Name.it = \"Sfondo\"; Name.fr = \"Arrière-plan\"
Page-2: Name.de = \"Zweite\"; Name.en = \"Second\"; Name.es = \"Segunda\"; Name.it = \"Seconda\"; Name.fr = \"Deuxième\"\n";

const RULES: &str = "\
ruleset: Tests
name.de: Prüfung
name.en: Check
name.es: Prueba
name.it: Prova
name.fr: Vérification
description.de: d & <x>
description.en: d
description.es: d
description.it: d
description.fr: d

[Rules]
Glued: Target = 0; Filter = \"ROLE()=1\"; Test = \"AND(AGGCOUNT(GLUEDSHAPES(4))=1,AGGCOUNT(GLUEDSHAPES(5))=1)\"
    Category.de = \"Verbindungen\"; Category.en = \"Connectivity\"; Category.es = \"c\"; Category.it = \"c\"; Category.fr = \"c\"
    Description.de = \"Nicht geklebt\"; Description.en = \"Not glued\"; Description.es = \"d\"; Description.it = \"d\"; Description.fr = \"d\"\n";

const DEMO: &str = "\
starter: demo
name.de: Beispiel
name.en: Sample
name.es: Ejemplo
name.it: Esempio
name.fr: Exemple

[Shapes]
a:   Stencil = \"t\"; Master = \"Box\"; PinX = 50 mm; PinY = 200 mm; PinX.us = 2 in; PinY.us = 8 in
b:   Stencil = \"t\"; Master = \"Box\"; PinX = 50 mm; PinY = 150 mm; PinX.us = 2 in; PinY.us = 6 in
     Width = 30 mm; Width.us = 1.5 in
     Text.de = \"Zwei\"; Text.en = \"Two\"; Text.es = \"Dos\"; Text.it = \"Due\"; Text.fr = \"Deux\"
c:   From = \"a\"; To = \"b\"
     Text.de = \"Ja\"; Text.en = \"Yes\"; Text.es = \"Sí\"; Text.it = \"Sì\"; Text.fr = \"Oui\"
tip: Stencil = \"t\"; Master = \"Note\"; Tip = TRUE; PinX = 150 mm; PinY = 250 mm; PinX.us = 6 in; PinY.us = 10 in
     Text.de = \"Tipp\"; Text.en = \"Tip\"; Text.es = \"Consejo\"; Text.it = \"Suggerimento\"; Text.fr = \"Astuce\"\n";

fn files_of<'a>(table: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
    move |n: &str| table.iter().find(|(f, _)| *f == n).map(|(_, t)| String::from(*t))
}

fn build_test(m: Measure, table: &[(&str, &str)]) -> Result<Vec<BuiltTemplate>, SourceError> {
    let st = stencil_doc(m);
    let stencils = move |stem: &str| (stem == "t").then(|| st.doc.clone());
    build(&files_of(table), m, &stencils)
}

const ALL: &[(&str, &str)] = &[("template.txt", TEMPLATE), ("rules.txt", RULES), ("demo.starter", DEMO)];

fn page_named(doc: &Document, name_u: &str) -> PageRef {
    doc.page_by_name_u(name_u).expect("the page")
}

fn num(doc: &Document, sheet: SheetRef, cell: &str) -> Option<f64> {
    let c = doc.sym(cell)?;
    doc.resolve(sheet, &CellAddr::single(c)).num()
}

fn part_text(doc: &Document, ct: &str) -> Option<String> {
    doc.parts.iter().find(|p| doc.str(p.content_type) == ct).map(|p| String::from_utf8_lossy(&p.data).into_owned())
}

#[test]
fn builds_every_form() {
    let forms = build_test(Measure::Metric, ALL).unwrap();
    assert_eq!(forms.len(), 2);
    assert_eq!((forms[0].file.as_str(), forms[0].starter.as_deref()), ("tt", None));
    assert_eq!((forms[1].file.as_str(), forms[1].starter.as_deref()), ("tt-demo", Some("demo")));
    assert_eq!(forms[1].vstx_name(), "tt-demo_m.vstx");
    assert!(forms.iter().all(|f| f.listed && f.order == 33 && f.category == "flowchart"));
    let doc = &forms[0].doc;
    assert_eq!(doc.kind, DocKind::Template);
    // the catalogue's cells
    let i = info(doc);
    assert_eq!(i.template, "Test Template");
    assert_eq!(i.name.as_ref().map(|n| n[3].as_str()), Some("Modello di prova"));
    assert_eq!(i.order, 33);
    assert!(!i.default, "the starter is the default");
    assert_eq!(i.registers, ["cff"]);
    assert!(i.starter.is_none());
    let j = info(&forms[1].doc);
    assert!(j.default);
    assert_eq!(j.starter.as_ref().map(|n| n[1].as_str()), Some("Sample"));
    // pages: names in the build language, portrait, background, the layer on foreground pages
    let p1 = page_named(doc, "Page-1");
    assert_eq!(doc.page(p1).and_then(|p| p.header.name).map(|n| doc.str(n)), Some("Erste"));
    assert_eq!(num(doc, SheetRef::Page(p1), "PrintPageOrientation"), Some(1.0));
    assert!((num(doc, SheetRef::Page(p1), "PageWidth").unwrap() - 210.0 / 25.4).abs() < 1e-9);
    let bg = page_named(doc, "Background-1");
    assert!(doc.page(bg).unwrap().header.background);
    assert_eq!(doc.page(p1).unwrap().header.back_page, Some(doc.page(bg).unwrap().header.id));
    let p2 = page_named(doc, "Page-2");
    assert_eq!(num(doc, SheetRef::Page(p2), "PrintPageOrientation"), Some(1.0), "a copy of the first page sheet");
    assert_eq!(user_value(doc, SheetRef::Page(p2), &format!("{JFD_LAYER}1")).as_deref(), Some("Notizen|Notes|Notas|Note|Notes"));
    assert!(user_value(doc, SheetRef::Page(bg), &format!("{JFD_LAYER}1")).is_none(), "no layers on background pages");
    // the design Contour, variant 2
    assert_eq!(design::apply::page_design(doc, p1), Some((design::catalog::CONTOUR, 1)));
    // the style
    let normal = doc.style_by_name_u("Normal").unwrap();
    let ch = doc.sym("Character").unwrap();
    let size = doc.sym("Size").unwrap();
    let v = doc.resolve(SheetRef::Style(normal), &CellAddr::row(SecKey::one(ch), RowKey::Index(0), size)).num();
    assert_eq!(v, Some(8.0 / 72.0));
    // stencil windows and the rule set
    assert_eq!(stencil_windows(doc), [StencilWindow { document: String::from("jfd_t_m.vssx"), active: true }]);
    let v = part_text(doc, CT_VALIDATION).expect("the rule set's part");
    assert!(v.contains("NameU='Tests' Name='Prüfung' Description='d &amp; &lt;x&gt;'"), "{v}");
    assert!(v.contains("<RuleFilter>ROLE()=1</RuleFilter>"), "{v}");
    assert!(crate::write::check(&v).is_ok());
}

#[test]
fn starter_shapes() {
    let forms = build_test(Measure::Metric, ALL).unwrap();
    let doc = &forms[1].doc;
    let p1 = page_named(doc, "Page-1");
    let shapes: Vec<ShapeRef> = doc.top_shapes(Owner::Page(p1)).collect();
    assert_eq!(shapes.len(), 4);
    let a = doc.shape(shapes[0]).unwrap();
    assert_eq!((a.name().as_str(), a.name_u().as_str()), ("Kasten", "Box"));
    let b = doc.shape(shapes[1]).unwrap();
    assert_eq!(b.name_u(), format!("Box.{}", b.id()));
    assert_eq!(b.text().map(|t| t.chars()).as_deref(), Some("Zwei"));
    assert_eq!(user_value(doc, SheetRef::Shape(shapes[1]), instance::JFD_TEXT).as_deref(), Some("Zwei|Two|Dos|Due|Deux"));
    assert!((num(doc, SheetRef::Shape(shapes[1]), "Width").unwrap() - 30.0 / 25.4).abs() < 1e-9);
    // the connector glued to both
    let c = shapes[2];
    assert!(glue::is_connector(doc, c));
    assert_eq!(glue::glued(doc, c), [Target::Shape(shapes[0]), Target::Shape(shapes[1])]);
    // the tip
    assert_eq!(user_value(doc, SheetRef::Shape(shapes[3]), JFD_TIP).as_deref(), Some("1"));
    // nothing stale
    let res = Engine::new().calculate(doc);
    let mut d2 = doc.clone();
    let mut tx = d2.transaction("x");
    assert_eq!(res.write(&mut tx).unwrap(), 0, "every value computed before writing");
}

#[test]
fn same_sources_same_bytes_and_round_trip() {
    for m in [Measure::Metric, Measure::Us] {
        let st = stencil_doc(m);
        let stencils = |stem: &str| (stem == "t").then(|| st.doc.clone());
        let a = build_vstx(&files_of(ALL), m, &stencils).unwrap();
        let b = build_vstx(&files_of(ALL), m, &stencils).unwrap();
        for ((fa, ba), (_, bb)) in a.iter().zip(&b) {
            assert_eq!(ba, bb, "{}: the same bytes", fa.vstx_name());
            let l = vsdx::read(ba, &Limits::VSDX).unwrap();
            assert_eq!(l.format.kind, DocKind::Template);
            let again = vsdx::write(&l.doc, &WriteOptions::DEFAULT).unwrap();
            assert_eq!(&again, ba, "{}: read and written again", fa.vstx_name());
            assert_eq!(stencil_windows(&l.doc), stencil_windows(&fa.doc));
        }
        if m == Measure::Us {
            let p1 = page_named(&a[0].0.doc, "Page-1");
            assert_eq!(num(&a[0].0.doc, SheetRef::Page(p1), "PageWidth"), Some(8.5));
            assert_eq!(stencil_windows(&a[0].0.doc)[0].document, "jfd_t_u.vssx");
        }
    }
}

#[test]
fn windows_part_kept_and_replaced() {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    assert!(stencil_windows(&doc).is_empty());
    let list = [
        StencilWindow { document: String::from("a_m.vssx"), active: false },
        StencilWindow { document: String::from("C:\\Shapes\\B & C.vssx"), active: true },
    ];
    set_stencil_windows(&mut doc, &list);
    assert_eq!(stencil_windows(&doc), list);
    let text = part_text(&doc, CT_WINDOWS).unwrap();
    assert!(text.contains("<Window ID='0' WindowType='Drawing'"), "{text}");
    assert!(text.contains("WindowState='67109889' ParentWindow='0' Document='C:\\Shapes\\B &amp; C.vssx'"), "{text}");
    assert_eq!(doc.parts.iter().filter(|p| doc.str(p.content_type) == CT_WINDOWS).count(), 1);
    // a part as Visio writes it: the drawing window and its children stay, the stencil windows
    // come in StencilGroupPos order, new ones replace them
    let visio = "<?xml version='1.0' encoding='utf-8' ?>\r\n<Windows ClientWidth='1920' ClientHeight='1000' xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships' xml:space='preserve'><Window ID='3' WindowType='Drawing' WindowState='1073741824' ContainerType='Page' Page='0'><ShowRulers>1</ShowRulers><SnapSettings>65847</SnapSettings></Window><Window ID='5' WindowType='Stencil' WindowState='1025' ParentWindow='3' Document='X:\\Second.vssx'><StencilGroup>10</StencilGroup><StencilGroupPos>2</StencilGroupPos></Window><Window ID='4' WindowType='Stencil' WindowState='67109889' ParentWindow='3' Document='X:\\First.vssx'><StencilGroup>10</StencilGroup><StencilGroupPos>1</StencilGroupPos></Window></Windows>";
    let i = doc.parts.iter().position(|p| doc.str(p.content_type) == CT_WINDOWS).unwrap();
    doc.parts[i].data = visio.as_bytes().to_vec();
    assert_eq!(
        stencil_windows(&doc),
        [StencilWindow { document: String::from("X:\\First.vssx"), active: true }, StencilWindow { document: String::from("X:\\Second.vssx"), active: false }]
    );
    set_stencil_windows(&mut doc, &list[..1]);
    let text = part_text(&doc, CT_WINDOWS).unwrap();
    assert!(text.contains("<Window ID='3' WindowType='Drawing' WindowState='1073741824' ContainerType='Page' Page='0'><ShowRulers>1</ShowRulers><SnapSettings>65847</SnapSettings></Window>"), "{text}");
    assert!(text.contains("ClientWidth='1920'"));
    assert!(text.contains("<Window ID='6' WindowType='Stencil' WindowState='1025' ParentWindow='3' Document='a_m.vssx'>"), "{text}");
    assert!(!text.contains("First.vssx"));
    assert!(crate::write::check(&text).is_ok());
    // through a file
    let bytes = vsdx::write(&doc, &WriteOptions::DEFAULT).unwrap();
    let back = vsdx::read(&bytes, &Limits::VSDX).unwrap().doc;
    assert_eq!(stencil_windows(&back), list[..1]);
    // a broken part: none, and set_stencil_windows writes a part of its own
    doc.parts[i].data = b"<Windows><Window".to_vec();
    assert!(stencil_windows(&doc).is_empty());
    set_stencil_windows(&mut doc, &list);
    assert_eq!(stencil_windows(&doc), list);
}

#[test]
fn a_new_drawing_from_a_template() {
    let forms = build_test(Measure::Metric, ALL).unwrap();
    let bytes = vsdx::write(&forms[1].doc, &WriteOptions::DEFAULT).unwrap();
    let mut doc = vsdx::read(&bytes, &Limits::VSDX).unwrap().doc;
    let windows = stencil_windows(&doc);
    to_drawing(&mut doc, 1);
    assert_eq!(doc.kind, DocKind::Drawing);
    assert_eq!(stencil_windows(&doc), windows, "the windows part stays");
    let p1 = page_named(&doc, "Page-1");
    assert_eq!(doc.page(p1).and_then(|p| p.header.name).map(|n| doc.str(n)), Some("First"));
    assert!(user_value(&doc, SheetRef::Page(p1), instance::JFD_NAME).is_none());
    let bg = page_named(&doc, "Background-1");
    assert_eq!(doc.page(bg).and_then(|p| p.header.name).map(|n| doc.str(n)), Some("Background"));
    // the layer's name in English
    let (layer, name) = (doc.sym("Layer").unwrap(), doc.sym("Name").unwrap());
    let v = doc.resolve(SheetRef::Page(p1), &CellAddr::row(SecKey::one(layer), RowKey::Index(0), name)).value();
    assert_eq!(v.text().map(|t| doc.str(t)), Some("Notes"));
    assert!(user_value(&doc, SheetRef::Page(p1), &format!("{JFD_LAYER}1")).is_none());
    // shapes: names, texts (own and the master's)
    let shapes: Vec<ShapeRef> = doc.top_shapes(Owner::Page(p1)).collect();
    let a = doc.shape(shapes[0]).unwrap();
    assert_eq!((a.name().as_str(), a.name_u().as_str()), ("Box", "Box"));
    assert_eq!(a.text().map(|t| t.chars()).as_deref(), Some("Box"), "the master's text in English");
    let b = doc.shape(shapes[1]).unwrap();
    assert_eq!(b.name(), format!("Box.{}", b.id()));
    assert_eq!(b.text().map(|t| t.chars()).as_deref(), Some("Two"));
    assert!(user_value(&doc, SheetRef::Shape(shapes[1]), instance::JFD_TEXT).is_none());
    assert_eq!(doc.shape(shapes[2]).unwrap().text().map(|t| t.chars()).as_deref(), Some("Yes"));
    assert_eq!(user_value(&doc, SheetRef::Shape(shapes[3]), JFD_TIP).as_deref(), Some("1"), "JFD_Tip stays");
    // the document sheet: the catalogue's cells go, template, registers and rules stay
    let i = info(&doc);
    assert_eq!(i.template, "Test Template");
    assert_eq!(i.registers, ["cff"]);
    assert!(i.name.is_none() && i.description.is_none() && i.starter.is_none() && !i.default && i.category.is_empty() && i.order == 0);
    assert!(user_value(&doc, SheetRef::Document, &format!("{JFD_RULE}1")).is_some());
    let v = part_text(&doc, CT_VALIDATION).unwrap();
    assert!(v.contains("Name='Check'") && v.contains("Category='Connectivity' Description='Not glued'"), "{v}");
    assert!(v.contains("<RuleTest>AND(AGGCOUNT(GLUEDSHAPES(4))=1,AGGCOUNT(GLUEDSHAPES(5))=1)</RuleTest>"), "{v}");
    // a drawing that is written and read again
    let bytes = vsdx::write(&doc, &WriteOptions::DEFAULT).unwrap();
    let back = vsdx::read(&bytes, &Limits::VSDX).unwrap();
    assert_eq!(back.format.kind, DocKind::Drawing);
    assert_eq!(vsdx::write(&back.doc, &WriteOptions::DEFAULT).unwrap(), bytes);
}

// (JD28) an organization chart starter: cards of a stencil with shape data, a template with the
// register orgchart, a starter laid out by `layout: orgchart`
const CARD: &str = "\
master: Card
name.de: Karte
name.en: Card
name.es: Tarjeta
name.it: Scheda
name.fr: Carte
prompt.de: p
prompt.en: p
prompt.es: p
prompt.it: p
prompt.fr: p

[Shape]
Width = 40 mm
Width.us = 1.5 in
Height = 20 mm
Height.us = 0.75 in

[User]
JFD_OrgKind:  Value = \"Position\"

[Property]
Name:  Type = 0; Label = \"Name\"; Value = \"\"
Title:  Type = 0; Label = \"Title\"; Value = \"\"

[Geometry]
MoveTo X = 0; Y = 0
LineTo X = Width; Y = 0
LineTo X = Width; Y = Height
LineTo X = 0; Y = Height
LineTo X = 0; Y = 0\n";

const ORG_TEMPLATE: &str = "\
template: Org
file: org
name.de: O
name.en: O
name.es: O
name.it: O
name.fr: O
description.de: d
description.en: d
description.es: d
description.it: d
description.fr: d
category: business
stencils: o
registers: orgchart
starters: chart\n";

const ORG_STARTER: &str = "\
starter: chart
layout: orgchart
name.de: Beispiel
name.en: Sample
name.es: Ejemplo
name.it: Esempio
name.fr: Exemple

[Shapes]
boss: Stencil = \"o\"; Master = \"Card\"; PinX = 100 mm; PinY = 150 mm; PinX.us = 4 in; PinY.us = 6 in
      Prop.Name = \"Anna\"; User.JFD_OrgLayout = 1
      Prop.Title.de = \"Leitung\"; Prop.Title.en = \"Head\"; Prop.Title.es = \"Jefa\"; Prop.Title.it = \"Capo\"; Prop.Title.fr = \"Cheffe\"
b:    Stencil = \"o\"; Master = \"Card\"; PinX = 60 mm; PinY = 20 mm; PinX.us = 2 in; PinY.us = 1 in
      Prop.Name = \"Cleo\"
a:    Stencil = \"o\"; Master = \"Card\"; PinX = 20 mm; PinY = 20 mm; PinX.us = 1 in; PinY.us = 1 in
      Prop.Name = \"Ben\"
la:   From = \"boss\"; To = \"a\"
lb:   From = \"boss\"; To = \"b\"\n";

fn org_build(m: Measure, starter: &str, template: &str) -> Result<Vec<BuiltTemplate>, SourceError> {
    let files = |n: &str| match n {
        "stencil.txt" => Some(String::from("stencil: O\nfile: o\nname.de: O\nname.en: O\nname.es: O\nname.it: O\nname.fr: O\ncategory: business\nmasters: card\n")),
        "card.master" => Some(String::from(CARD)),
        _ => None,
    };
    let st = stencil::build(&files, m).expect("the card stencil builds");
    let stencils = move |stem: &str| (stem == "o").then(|| st.doc.clone());
    let table = [("template.txt", template), ("chart.starter", starter)];
    build(&files_of(&table), m, &stencils)
}

fn prop_text(doc: &Document, s: ShapeRef, row: &str) -> Option<String> {
    let (p, r, v) = (doc.sym("Property")?, doc.sym(row)?, doc.sym("Value")?);
    doc.resolve(SheetRef::Shape(s), &CellAddr::row(SecKey::one(p), RowKey::Named(r), v)).value().text().map(|t| String::from(doc.str(t)))
}

#[test]
fn an_organization_chart_starter() {
    for m in [Measure::Metric, Measure::Us] {
        let forms = org_build(m, ORG_STARTER, ORG_TEMPLATE).unwrap();
        assert_eq!(info(&forms[0].doc).registers, ["orgchart"]);
        let doc = &forms[1].doc;
        let p1 = page_named(doc, "Page-1");
        let owner = Owner::Page(p1);
        let shapes: Vec<ShapeRef> = doc.top_shapes(owner).collect();
        let (boss, b, a) = (shapes[0], shapes[1], shapes[2]);
        // the data: the build language's, all five in JFD_Tr1; the User cell
        assert_eq!(prop_text(doc, boss, "Name").as_deref(), Some("Anna"));
        assert_eq!(prop_text(doc, boss, "Title").as_deref(), Some("Leitung"));
        assert_eq!(prop_text(doc, a, "Name").as_deref(), Some("Ben"));
        assert_eq!(user_value(doc, SheetRef::Shape(boss), "JFD_Tr1").as_deref(), Some("Property.Title.Value|Leitung|Head|Jefa|Capo|Cheffe"));
        assert_eq!(user_value(doc, SheetRef::Shape(boss), "JFD_OrgLayout").as_deref(), Some("1"));
        // laid out: the root stays, the two in a row below it in the order of the file's places
        let ch = orgchart::chart(doc, owner);
        assert_eq!(ch.roots, [boss]);
        assert_eq!(ch.subs(boss), [a, b]);
        let c = |s: ShapeRef| diagram_core::ops::frame(doc, s).centre();
        let (u, root) = if m == Measure::Us { (1.0, [4.0, 6.0]) } else { (1.0 / 25.4, [100.0 / 25.4, 150.0 / 25.4]) };
        let _ = u;
        assert!((c(boss)[0] - root[0]).abs() < 1e-9 && (c(boss)[1] - root[1]).abs() < 1e-9, "the root stays");
        assert!(c(a)[1] < c(boss)[1] && (c(a)[1] - c(b)[1]).abs() < 1e-9 && c(a)[0] < c(b)[0]);
        assert!(((c(a)[0] + c(b)[0]) * 0.5 - c(boss)[0]).abs() < 1e-9, "the superior over the middle of the row");
        let opts = orgchart::Opts::from_page(doc, p1);
        assert!(orgchart::plan(doc, owner, &ch.roots, &opts).is_empty(), "nothing left to move");
        // nothing stale
        let res = Engine::new().calculate(doc);
        let mut d2 = doc.clone();
        let mut tx = d2.transaction("x");
        assert_eq!(res.write(&mut tx).unwrap(), 0);
        drop(tx);
        // a new drawing in English: the title in English, JFD_Tr1 gone
        let bytes = vsdx::write(doc, &WriteOptions::DEFAULT).unwrap();
        let mut d = vsdx::read(&bytes, &Limits::VSDX).unwrap().doc;
        to_drawing(&mut d, 1);
        let p = page_named(&d, "Page-1");
        let boss = d.top_shapes(Owner::Page(p)).next().unwrap();
        assert_eq!(prop_text(&d, boss, "Title").as_deref(), Some("Head"));
        assert!(user_value(&d, SheetRef::Shape(boss), "JFD_Tr1").is_none());
        assert_eq!(info(&d).registers, ["orgchart"]);
    }
    // faults: shape data the master lacks, an unknown layout, data on a connector, a User text
    let line_of = |text: &str, needle: &str| text.lines().position(|l| l.contains(needle)).unwrap() as u32 + 1;
    let e = org_build(Measure::Metric, &ORG_STARTER.replacen("Prop.Name = \"Cleo\"", "Prop.Nope = \"Cleo\"", 1), ORG_TEMPLATE).unwrap_err();
    assert!(e.message.contains("Nope") && e.line == line_of(ORG_STARTER, "Cleo"), "{e}");
    let e = org_build(Measure::Metric, &ORG_STARTER.replacen("layout: orgchart", "layout: tree", 1), ORG_TEMPLATE).unwrap_err();
    assert_eq!(e.line, 2, "{e}");
    let e = org_build(Measure::Metric, &ORG_STARTER.replacen("To = \"a\"", "To = \"a\"; Prop.Name = \"x\"", 1), ORG_TEMPLATE).unwrap_err();
    assert!(e.message.contains("Prop.Name"), "{e}");
    let e = org_build(Measure::Metric, &ORG_STARTER.replacen("User.JFD_OrgLayout = 1", "User.JFD_OrgLayout.de = \"x\"", 1), ORG_TEMPLATE).unwrap_err();
    assert!(e.message.contains("User.JFD_OrgLayout"), "{e}");
    let e = org_build(Measure::Metric, &ORG_STARTER.replacen("Prop.Title.fr = \"Cheffe\"", "", 1), ORG_TEMPLATE).unwrap_err();
    assert!(e.message.contains("Prop.Title.fr"), "{e}");
}

#[test]
fn faults_name_file_and_line() {
    let with = |name: &str, text: &str| -> SourceError {
        let mut table: Vec<(&str, &str)> = ALL.iter().copied().filter(|(n, _)| *n != name).collect();
        table.push((name, text));
        let owned: Vec<(String, String)> = table.iter().map(|(a, b)| (String::from(*a), String::from(*b))).collect();
        let refs: Vec<(&str, &str)> = owned.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        build_test(Measure::Metric, &refs).expect_err("a fault")
    };
    let t = |from: &str, to: &str| TEMPLATE.replacen(from, to, 1);
    let line_of = |text: &str, needle: &str| text.lines().position(|l| l.contains(needle)).unwrap() as u32 + 1;
    // template.txt
    let bad = t("order: 33", "order: 33\ncolour: red");
    let e = with("template.txt", &bad);
    assert_eq!((e.file.as_str(), e.line), ("template.txt", line_of(&bad, "colour")), "{e}");
    let e = with("template.txt", &t("name.fr: Modèle de test\n", ""));
    assert!(e.message.contains("name.fr"), "{e}");
    let e = with("template.txt", &t("stencils: t", "stencils: t, nope"));
    assert_eq!(e.line, line_of(TEMPLATE, "stencils:"), "{e}");
    let e = with("template.txt", &t("Char.Size = 8 pt", "Char.Size = 8 pt * 2"));
    assert_eq!(e.line, line_of(TEMPLATE, "Char.Size"), "{e}");
    let e = with("template.txt", &t("Char.Size", "Char.Sise"));
    assert!(e.message.contains("Char.Sise"), "{e}");
    let e = with("template.txt", &t("[Style Normal]", "[Style Fancy]"));
    assert!(e.message.contains("Fancy"), "{e}");
    let e = with("template.txt", &t("default: demo", "default: other"));
    assert_eq!(e.line, line_of(TEMPLATE, "default:"), "{e}");
    let e = with("template.txt", &t("design: Contour", "design: Paisley"));
    assert_eq!(e.line, line_of(TEMPLATE, "design:"), "{e}");
    // (JD40 knows gantt and calendar) a register nobody knows
    let e = with("template.txt", &t("registers: cff", "registers: kanban_board"));
    assert_eq!(e.line, line_of(TEMPLATE, "registers:"), "{e}");
    let e = with("template.txt", &t("Page-1: BackPage = \"Background-1\"", "Page-1: BackPage = \"Page-2\""));
    assert_eq!(e.line, line_of(TEMPLATE, "Page-1: BackPage"), "{e}");
    // the starter
    let e = with("demo.starter", &DEMO.replacen("Master = \"Box\"", "Master = \"Ring\"", 1));
    assert_eq!((e.file.as_str(), e.line), ("demo.starter", line_of(DEMO, "a:")), "{e}");
    let e = with("demo.starter", &DEMO.replacen("To = \"b\"", "To = \"z\"", 1));
    assert_eq!(e.line, line_of(DEMO, "c:"), "{e}");
    let e = with("demo.starter", &DEMO.replacen("Text.fr = \"Deux\"", "", 1));
    assert!(e.message.contains("Text.fr"), "{e}");
    let e = with("demo.starter", &DEMO.replacen("PinX = 50 mm; PinY = 200 mm", "PinX = 50; PinY = 200 mm", 1));
    assert!(e.message.contains("PinX"), "{e}");
    // the rules
    let e = with("rules.txt", &RULES.replacen("Filter = \"ROLE()=1\"", "Filter = \"ROLE(=1\"", 1));
    assert_eq!((e.file.as_str(), e.line), ("rules.txt", line_of(RULES, "Glued:")), "{e}");
    let e = with("rules.txt", &RULES.replacen("Target = 0; ", "", 1));
    assert!(e.message.contains("Target"), "{e}");
    // a file that is not there
    let table: Vec<(&str, &str)> = ALL.iter().copied().filter(|(n, _)| *n != "demo.starter").collect();
    let e = build_test(Measure::Metric, &table).unwrap_err();
    assert_eq!((e.file.as_str(), e.line), ("template.txt", line_of(TEMPLATE, "starters:")), "{e}");
}

// (JD34) a group master whose parts carry shape data (the ports of a patch panel)
const STRIP: &str = "\
master: Strip
name.de: S
name.en: S
name.es: S
name.it: S
name.fr: S
prompt.de: p
prompt.en: p
prompt.es: p
prompt.it: p
prompt.fr: p

[Shape]
Width = 20 mm
Width.us = 1 in
Height = 10 mm
Height.us = 0.5 in

[Part P1]

[Property]
Target: Type = 0; Label = \"Ziel\"; Value = \"\"

[Part P2]

[Property]
Target: Type = 0; Label = \"Ziel\"; Value = \"\"
Watts: Type = 2; Label = \"W\"; Value = 0\n";

const STRIP_STARTER: &str = "\
starter: strip
name.de: Beispiel
name.en: Sample
name.es: Ejemplo
name.it: Esempio
name.fr: Exemple

[Shapes]
s: Stencil = \"o\"; Master = \"Strip\"; PinX = 20 mm; PinY = 20 mm; PinX.us = 1 in; PinY.us = 1 in
   Sub.2.Prop.Target = \"1.01\"; Sub.2.Prop.Watts = 30\n";

fn strip_build(starter: &str) -> Result<Vec<BuiltTemplate>, SourceError> {
    let files = |n: &str| match n {
        "stencil.txt" => Some(String::from("stencil: O\nfile: o\nname.de: O\nname.en: O\nname.es: O\nname.it: O\nname.fr: O\ncategory: network\nmasters: strip\n")),
        "strip.master" => Some(String::from(STRIP)),
        _ => None,
    };
    let st = stencil::build(&files, Measure::Metric).expect("the strip stencil builds");
    let stencils = move |stem: &str| (stem == "o").then(|| st.doc.clone());
    let template = ORG_TEMPLATE.replace("registers: orgchart\n", "").replace("starters: chart", "starters: strip");
    let table = [("template.txt", template.as_str()), ("strip.starter", starter)];
    build(&files_of(&table), Measure::Metric, &stencils)
}

#[test]
fn a_starter_sets_the_shape_data_of_parts() {
    let forms = strip_build(STRIP_STARTER).unwrap();
    let doc = &forms[1].doc;
    let p1 = page_named(doc, "Page-1");
    let s = doc.top_shapes(Owner::Page(p1)).next().unwrap();
    let ch: Vec<ShapeRef> = doc.shape(s).unwrap().children().collect();
    assert_eq!(ch.len(), 2);
    assert_eq!(prop_text(doc, ch[1], "Target").as_deref(), Some("1.01"));
    assert_eq!(prop_text(doc, ch[0], "Target").as_deref(), Some(""));
    let (p, r, v) = (doc.sym("Property").unwrap(), doc.sym("Watts").unwrap(), doc.sym("Value").unwrap());
    assert_eq!(doc.resolve(SheetRef::Shape(ch[1]), &CellAddr::row(SecKey::one(p), RowKey::Named(r), v)).num(), Some(30.0));
    // faults: a part the master lacks, a row the part lacks, languages on a part's data
    let e = strip_build(&STRIP_STARTER.replace("Sub.2.Prop.Watts", "Sub.3.Prop.Watts")).unwrap_err();
    assert!(e.message.contains("Teil 3") && e.line == 10, "{e}");
    let e = strip_build(&STRIP_STARTER.replace("Sub.2.Prop.Watts", "Sub.1.Prop.Watts")).unwrap_err();
    assert!(e.message.contains("Watts"), "{e}");
    assert!(strip_build(&STRIP_STARTER.replace("Sub.2.Prop.Target = ", "Sub.2.Prop.Target.de = ")).is_err());
}

// (JD37) a block whose control point VP glues, and a point shape with one connection point
const VP_BLOCK: &str = "\
master: Block
name.de: B
name.en: B
name.es: B
name.it: B
name.fr: B
prompt.de: p
prompt.en: p
prompt.es: p
prompt.it: p
prompt.fr: p

[Shape]
Width = 20 mm
Width.us = 1 in
Height = 10 mm
Height.us = 0.5 in

[Controls]
VP:  X = Width+30 mm; Y = Height+30 mm
     X.us = Width+1 in
     Y.us = Height+1 in
     XCon = 2; YCon = 2; CanGlue = TRUE

[Geometry]
MoveTo  X = 0; Y = 0
LineTo  X = Width; Y = 0
LineTo  X = Width; Y = Height
LineTo  X = 0; Y = 0\n";

const VP_POINT: &str = "\
master: Point
name.de: P
name.en: P
name.es: P
name.it: P
name.fr: P
prompt.de: p
prompt.en: p
prompt.es: p
prompt.it: p
prompt.fr: p

[Shape]
Width = 10 mm
Width.us = 0.4 in
Height = 10 mm
Height.us = 0.4 in

[Connection]
Row  X = Width*0.5; Y = Height*0.5; DirX = 0; DirY = 0; Type = 0\n";

const VP_STARTER: &str = "\
starter: vp
name.de: Beispiel
name.en: Sample
name.es: Ejemplo
name.it: Esempio
name.fr: Exemple

[Shapes]
vp: Stencil = \"o\"; Master = \"Point\"; PinX = 150 mm; PinY = 150 mm; PinX.us = 6 in; PinY.us = 6 in
b:  Stencil = \"o\"; Master = \"Block\"; PinX = 40 mm; PinY = 40 mm; PinX.us = 2 in; PinY.us = 2 in
    Controls.VP.On = \"vp\"\n";

fn vp_build(starter: &str) -> Result<Vec<BuiltTemplate>, SourceError> {
    let files = |n: &str| match n {
        "stencil.txt" => Some(String::from("stencil: O\nfile: o\nname.de: O\nname.en: O\nname.es: O\nname.it: O\nname.fr: O\ncategory: general\nmasters: block, point\n")),
        "block.master" => Some(String::from(VP_BLOCK)),
        "point.master" => Some(String::from(VP_POINT)),
        _ => None,
    };
    let st = stencil::build(&files, Measure::Metric).expect("the stencil builds");
    let stencils = move |stem: &str| (stem == "o").then(|| st.doc.clone());
    let template = ORG_TEMPLATE.replace("registers: orgchart\n", "").replace("starters: chart", "starters: vp");
    let table = [("template.txt", template.as_str()), ("vp.starter", starter)];
    build(&files_of(&table), Measure::Metric, &stencils)
}

#[test]
fn a_starter_glues_a_control_point() {
    let forms = vp_build(VP_STARTER).unwrap();
    let doc = &forms[1].doc;
    let p1 = page_named(doc, "Page-1");
    let shapes: Vec<ShapeRef> = doc.top_shapes(Owner::Page(p1)).collect();
    let (vp, b) = (shapes[0], shapes[1]);
    let vp_id = doc.shape(vp).unwrap().id();
    // the control point's X: LOC(PNT(Sheet.N!Connections.X1,...)), at the point's centre
    let (c, x, rk) = (doc.sym("Control").unwrap(), doc.sym("X").unwrap(), RowKey::Named(doc.sym("VP").unwrap()));
    let addr = CellAddr::row(SecKey::one(c), rk, x);
    let r = doc.resolve(SheetRef::Shape(b), &addr);
    let f = match r.formula() {
        diagram_core::Formula::Expr(s) => String::from(doc.str(s)),
        _ => String::new(),
    };
    assert!(f.starts_with("LOC(PNT(") && f.contains(&format!("Sheet.{vp_id}!Connections.X1")), "{f}");
    // local X of the point: 150 mm - (40 mm - 10 mm) = 120 mm
    assert!((r.num().unwrap() - 120.0 / 25.4).abs() < 1e-6, "{:?}", r.num());
    // faults: a target that is no earlier row, a control the master lacks, Point without On, Point 0
    let e = vp_build(&VP_STARTER.replace("Controls.VP.On = \"vp\"", "Controls.VP.On = \"x\"")).unwrap_err();
    assert!(e.message.contains("keine Zeile x"), "{e}");
    let e = vp_build(&VP_STARTER.replace("Controls.VP.On", "Controls.VQ.On")).unwrap_err();
    assert!(e.message.contains("keinen Steuerpunkt VQ"), "{e}");
    let e = vp_build(&VP_STARTER.replace("Controls.VP.On = \"vp\"", "Controls.VP.Point = 1")).unwrap_err();
    assert!(e.message.contains("braucht Controls.VP.On"), "{e}");
    let e = vp_build(&VP_STARTER.replace("Controls.VP.On = \"vp\"", "Controls.VP.On = \"vp\"; Controls.VP.Point = 0")).unwrap_err();
    assert!(e.message.contains("ab 1"), "{e}");
}

// (JD51) drawings Visio 16 made from its templates: the add-on of the EventList asks for a register
#[test]
fn visio_drawings_ask_for_registers() {
    use diagram_core::{DocKind, Extra, ExtraItem, Place, Value};
    fn with_events(targets: &[&str]) -> Document {
        let mut doc = Document::new(DocKind::Drawing);
        let items: String = targets.iter().map(|t| format!("<EventItem ID='0' EventCode='1' Action='1' Enabled='1' Target='{t}' TargetArgs=''/>")).collect();
        let ev = doc.intern(&format!("<EventList>{items}</EventList>"));
        doc.extras.push(Extra { place: Place::AfterChild(3), item: ExtraItem::Element(ev) });
        doc
    }
    assert_eq!(visio_registers(&with_events(&["Aec", "Aec"])), ["plan"]);
    assert_eq!(visio_registers(&with_events(&["Aec", "Aec", "FMModel", "FMModel"])), ["space_plan"]);
    assert_eq!(visio_registers(&with_events(&["PESolution"])), ["process"]);
    assert_eq!(visio_registers(&with_events(&["GC"])), ["gantt"]);
    assert_eq!(visio_registers(&with_events(&["ts", "ts"])), ["timeline"]);
    assert!(visio_registers(&with_events(&["OrgC11", "CFF14", "BRAINSTORM"])).is_empty());
    assert!(visio_registers(&Document::new(DocKind::Drawing)).is_empty());
    // the calendar: its document sheet has visCalTimeFormat
    let mut doc = with_events(&["ts"]);
    let mut tx = doc.transaction("t");
    tx.set_user(SheetRef::Document, "visCalTimeFormat", Value::Num(215.0), None).unwrap();
    tx.commit().unwrap();
    assert_eq!(visio_registers(&doc), ["calendar"]);
    // every name is one of ours
    for r in ["plan", "space_plan", "process", "gantt", "timeline", "calendar"] {
        assert!(REGISTERS.contains(&r));
    }
}

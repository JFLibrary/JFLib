// a11y -- (JD20) accessibility cells through the codec: alternative text, reading order,
// QuickInfo, Hyperlinkbasis and a relative link written and read back (group "a11y"), and the
// fixture of JFDiagrammer's accessibility scripts
//
//   run(h)               a11y/roundtrip: User.visAltText / visAltDescription (V='…' U='STR', an
//                        empty Prompt, as Visio's own masters have them), User.visNavOrder (a
//                        number), Comment (V='…'), docProps/app.xml HyperlinkBase and a relative
//                        Hyperlink row survive vsdx::write + read; a11y/xml: the rows as written;
//                        a11y/check: diagram_core::a11y::check on the read drawing finds what the
//                        fixture holds
//   write_fixture(dir)   --write-a11y-fixture DIR: jd20-a11y.vsdx (JFDiagrammer's
//                        tests/a11y_*.uis): page "Seite-1" (a default name) with "Server" (text),
//                        "Kasten" (no text, no alternative text), "Dunkel" (black text on
//                        #1F3864), a shape with the alternative text "WLAN" / "WLAN-Symbol.";
//                        page "Netzplan" with "A" and "B" (visNavOrder 1000 both) and "C" (none)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::a11y::{self, Rule, Severity};
use diagram_core::formula::Engine;
use diagram_core::ops::{self, Basic};
use diagram_core::render::ApproxMeasure;
use diagram_core::{CellAddr, DocKind, Document, Owner, PageRef, ShapeRef, SheetRef, Text, Unit, Value};
use diagram_io::props;
use diagram_io::vsdx::{self, Measure};

use crate::H;

fn write(doc: &Document) -> Vec<u8> {
    vsdx::write(doc, &vsdx::WriteOptions::DEFAULT).unwrap_or_default()
}

fn read(bytes: &[u8]) -> Option<Document> {
    vsdx::read(bytes, &vsdx::Limits::VSDX).ok().map(|l| l.doc)
}

// a rectangle with a text (or none) and a name
fn rect(tx: &mut diagram_core::Transaction, eng: &mut Engine, page: PageRef, x: f64, y: f64, text: Option<&str>, name: Option<&str>) -> Option<ShapeRef> {
    let s = ops::new_shape(tx, eng, Owner::Page(page), Basic::Rectangle, [x, y], [x + 1.4, y + 0.8]).ok()?;
    if let Some(t) = text {
        tx.set_text(s, Some(Text::plain(t))).ok()?;
    }
    if let Some(n) = name {
        tx.set_shape_names(s, Some(n), Some(n)).ok()?;
    }
    Some(s)
}

// a constant colour cell
fn color(tx: &mut diagram_core::Transaction, s: ShapeRef, cell: &str, rgb: &str) {
    let a = CellAddr::single(tx.intern(cell));
    let v = Value::Text(tx.intern(rgb));
    let _ = tx.set_constant(SheetRef::Shape(s), &a, v, Some(Unit::Color));
}

/// the fixture's drawing: (document, the shapes "Kasten", "Dunkel", "WLAN", "A", "B", "C")
fn fixture() -> Option<(Document, [ShapeRef; 6])> {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let mut eng = Engine::new();
    let page = doc.pages().next()?;
    let mut tx = doc.transaction("fixture");
    tx.rename_page(page, "Seite-1", "Page-1").ok()?;
    let page2 = tx.add_page_like(page, "Netzplan", "Netzplan", false, None).ok()?;
    rect(&mut tx, &mut eng, page, 1.0, 6.0, Some("Server"), None)?;
    let kasten = rect(&mut tx, &mut eng, page, 3.0, 6.0, None, Some("Kasten"))?;
    let dunkel = rect(&mut tx, &mut eng, page, 5.0, 6.0, Some("Dunkel"), None)?;
    color(&mut tx, dunkel, "FillForegnd", "#1F3864");
    color(&mut tx, dunkel, "FillBkgnd", "#1F3864");
    let wlan = rect(&mut tx, &mut eng, page, 1.0, 4.0, None, None)?;
    a11y::set_alt_text(&mut tx, SheetRef::Shape(wlan), "WLAN", "WLAN-Symbol.").ok()?;
    let a = rect(&mut tx, &mut eng, page2, 1.0, 6.0, Some("A"), None)?;
    let b = rect(&mut tx, &mut eng, page2, 3.0, 6.0, Some("B"), None)?;
    let c = rect(&mut tx, &mut eng, page2, 5.0, 6.0, Some("C"), None)?;
    diagram_core::navorder::set_value(&mut tx, a, 1000.0).ok()?;
    diagram_core::navorder::set_value(&mut tx, b, 1000.0).ok()?;
    tx.commit();
    Some((doc, [kasten, dunkel, wlan, a, b, c]))
}

// the text of a page part of a written package
fn page_xml(bytes: &[u8], n: usize) -> String {
    archive::opc::Package::read(bytes, archive::Limits::default(), archive::opc::Rules::DEFAULT)
        .ok()
        .and_then(|p| p.part(&format!("visio/pages/page{n}.xml")).map(|b| String::from_utf8_lossy(b).into_owned()))
        .unwrap_or_default()
}

pub(crate) fn run(h: &mut H) {
    if !h.under("a11y") {
        return;
    }
    let Some((mut doc, [kasten, dunkel, wlan, a, _b, c])) = fixture() else {
        h.check("a11y/fixture", false, String::from("built"));
        return;
    };
    // a QuickInfo, a Hyperlinkbasis and a relative link on top
    {
        let mut tx = doc.transaction("more");
        let _ = a11y::set_comment(&mut tx, kasten, "Steht im Keller");
        let _ = tx.set_hyperlink(SheetRef::Shape(wlan), "Row_1", "Netz\\Plan.vsdx", "", "Der Plan");
        tx.commit();
    }
    let mut p = props::read(&doc);
    p.hyperlink_base = String::from("C:\\Pläne");
    props::write(&mut doc, &p);
    let bytes = write(&doc);
    let back = read(&bytes);
    if h.on("a11y/roundtrip") {
        let ok = back.as_ref().is_some_and(|d| {
            let find = |name: &str| d.foreground_pages().flat_map(|pg| d.top_shapes(Owner::Page(pg)).collect::<Vec<_>>()).find(|&s| d.shape(s).is_some_and(|sh| sh.name() == name || diagram_core::field::plain(d, s) == name));
            let w = d.foreground_pages().next().and_then(|pg| d.top_shapes(Owner::Page(pg)).find(|&s| !a11y::alt_text(d, SheetRef::Shape(s)).is_empty()));
            let alt = w.map(|s| a11y::alt_text(d, SheetRef::Shape(s)));
            let link = w.and_then(|s| d.hyperlinks(SheetRef::Shape(s)).first().map(|r| String::from(r.text("Address").unwrap_or(""))));
            alt == Some(a11y::AltText { title: "WLAN".into(), description: "WLAN-Symbol.".into() })
                && find("Kasten").map(|s| a11y::comment(d, s)).as_deref() == Some("Steht im Keller")
                && find("A").and_then(|s| diagram_core::navorder::value(d, s)) == Some(1000.0)
                && find("C").and_then(|s| diagram_core::navorder::value(d, s)).is_none()
                && props::read(d).hyperlink_base == "C:\\Pläne"
                && link.as_deref() == Some("Netz\\Plan.vsdx")
        });
        h.check("a11y/roundtrip", ok, String::from("alternative text, reading order, QuickInfo, Hyperlinkbasis, a relative link written and read back"));
    }
    if h.on("a11y/xml") {
        let x = page_xml(&bytes, 1);
        let x2 = page_xml(&bytes, 2);
        let alt = x.contains("<Row N='visAltText'><Cell N='Value' V='WLAN' U='STR'/><Cell N='Prompt' V=''/></Row><Row N='visAltDescription'><Cell N='Value' V='WLAN-Symbol.' U='STR'/><Cell N='Prompt' V=''/></Row>");
        let comment = x.contains("<Cell N='Comment' V='Steht im Keller'/>");
        let nav = x2.contains("<Row N='visNavOrder'><Cell N='Value' V='1000'/><Cell N='Prompt' V='' F='No Formula'/></Row>");
        h.check("a11y/xml", alt && comment && nav, format!("the rows as Visio writes them (alt {alt}, comment {comment}, nav order {nav})"));
    }
    if h.on("a11y/check") {
        let found: Vec<(Rule, Option<ShapeRef>)> = back.as_ref().map_or_else(Vec::new, |d| a11y::check(d, &mut ApproxMeasure).iter().map(|f| (f.rule, f.shape)).collect());
        let kinds: Vec<&str> = found
            .iter()
            .map(|f| match f.0 {
                Rule::MissingAltText => "alt",
                Rule::LowContrast(_) => "contrast",
                Rule::DefaultPageName => "page",
                Rule::ReadingOrderDuplicate { .. } => "dup",
                Rule::ReadingOrderIncomplete { .. } => "incomplete",
            })
            .collect();
        h.check("a11y/check", kinds == ["alt", "contrast", "page", "incomplete", "dup"], format!("{kinds:?}"));
        // the same shapes as in the drawing before writing (the slots stay)
        let shapes: Vec<Option<ShapeRef>> = found.iter().map(|f| f.1).collect();
        h.check("a11y/check/shapes", shapes.first() == Some(&Some(kasten)) && shapes.get(1) == Some(&Some(dunkel)) && shapes.get(3) == Some(&Some(c)) && shapes.get(4) == Some(&Some(a)), format!("{shapes:?}"));
        let sev: Vec<Severity> = back.as_ref().map_or_else(Vec::new, |d| a11y::check(d, &mut ApproxMeasure).iter().map(|f| f.severity).collect());
        h.check("a11y/check/severity", sev == [Severity::Error, Severity::Warning, Severity::Tip, Severity::Tip, Severity::Tip], format!("{sev:?}"));
    }
}

/// --write-a11y-fixture DIR: jd20-a11y.vsdx
pub(crate) fn write_fixture(dir: &str) -> i32 {
    let Some((doc, _)) = fixture() else {
        crate::out("cannot build the fixture\n");
        return 1;
    };
    let bytes = write(&doc);
    let out = format!("{dir}/jd20-a11y.vsdx");
    if bytes.is_empty() || !plat::write_file(&out, &bytes) {
        crate::out(&format!("cannot write {out}\n"));
        return 1;
    }
    crate::out(&format!("{out}: {} bytes\n", bytes.len()));
    0
}

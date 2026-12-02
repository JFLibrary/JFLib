// theme_tests -- THEMEVAL against values measured in Visio 16.0.14334 (2026-12-02; theme.rs,
// file header): the colours the style lists take and FillColor2
//
//   cargo test -p jflib-diagram-core --lib theme_tests

use alloc::format;
use alloc::string::String;

use super::*;
use crate::design::catalog;
use crate::{Cell, CellAddr, DocKind, Document, Page, PageHeader, RowKey, SecKey, ShapeData, ShapeKind, SheetRef, Value};

/// a page with the design in this theme part (its scheme number) and a shape; (document, shape)
fn themed(xml: String, number: u32) -> (Document, SheetRef) {
    let mut doc = Document::new(DocKind::Drawing);
    let page = doc.insert_page(Page::new(PageHeader { id: 0, ..PageHeader::default() })).unwrap();
    for n in ["ThemeIndex", "ColorSchemeIndex", "EffectSchemeIndex", "ConnectorSchemeIndex", "FontSchemeIndex"] {
        let c = Cell::constant(doc.intern(n), Value::Num(number as f64), None);
        doc.page_mut(page).unwrap().sheet.cells.push(c);
    }
    let part = doc.intern("/visio/theme/theme1.xml");
    doc.themes.push(crate::Theme { part, data: xml.into_bytes() });
    let mut d = ShapeData::new(ShapeKind::Shape);
    for n in ["ThemeIndex", "ColorSchemeIndex", "EffectSchemeIndex", "ConnectorSchemeIndex", "FontSchemeIndex", "VariationColorIndex", "VariationStyleIndex"] {
        d.sheet.cells.push(Cell::constant(doc.intern(n), Value::Num(65534.0), None));
    }
    for n in ["QuickStyleLineColor", "QuickStyleFillColor", "QuickStyleFontColor", "QuickStyleLineMatrix", "QuickStyleFillMatrix", "QuickStyleFontMatrix"] {
        d.sheet.cells.push(Cell::constant(doc.intern(n), Value::Num(100.0), None));
    }
    let slot = doc.page_mut(page).unwrap().shapes.insert(None, 1, d).unwrap();
    (doc, SheetRef::Shape(crate::ShapeRef { owner: crate::Owner::Page(page), slot }))
}

fn netlab() -> String {
    String::from_utf8(catalog::netlab().theme_xml()).unwrap()
}

fn set(doc: &mut Document, sh: SheetRef, cells: &[(&str, u32)]) {
    for &(n, v) in cells {
        let s = doc.intern(n);
        doc.sheet_mut(sh).unwrap().cells.iter_mut().find(|c| c.name == s).unwrap().value = Value::Num(v as f64);
    }
}

fn color(doc: &Document, sh: SheetRef, f: &str) -> String {
    let at = CellAddr::row(SecKey::one(crate::names::USER), RowKey::Named(crate::names::LABEL), crate::names::VALUE);
    match Engine::new().evaluate_text(doc, sh, &at, f) {
        Ok(Outcome::Value(Val::Color(Color::Rgb(r, g, b)))) => format!("#{r:02X}{g:02X}{b:02X}"),
        o => format!("{o:?}"),
    }
}

// the list between <a:TAG> and </a:TAG> of the shapes' format scheme replaced
fn with_list(xml: &str, tag: &str, inner: &str) -> String {
    let i = xml.find(&format!("<a:{tag}>")).unwrap() + tag.len() + 4;
    let j = i + xml[i..].find(&format!("</a:{tag}>")).unwrap();
    format!("{}{inner}{}", &xml[..i], &xml[j..])
}

#[test]
fn theme_tests_fill_color2_is_the_slice_30_percent_lighter() {
    let (mut doc, sh) = themed(netlab(), catalog::NETLAB);
    // QuickStyleFillColor, the colour, what Visio gives for FillBkgnd, with every fill style
    for (q, raw, want) in [
        (0, "#1D2228", "#5D6D81"),
        (1, "#FFFFFF", "#FFFFFF"),
        (2, "#1F5FA8", "#7AACE6"),
        (3, "#C9792B", "#EBC6A2"),
        (4, "#3D8C84", "#92D0C9"),
        (5, "#B0453F", "#E0ABA8"),
        (6, "#7A5C99", "#C7B9D5"),
        (7, "#7F8C3A", "#C6D08F"),
        (106, "#4D5560", "#99A1AD"),
    ] {
        for m in [1, 3, 5, 6, 100, 103] {
            set(&mut doc, sh, &[("QuickStyleFillColor", q), ("QuickStyleFillMatrix", m)]);
            assert_eq!(color(&doc, sh, &format!("THEMEVAL({q})")), raw);
            assert_eq!(color(&doc, sh, "THEMEVAL(\"FillColor2\")"), want, "{q} {m}");
        }
    }
}

// the numbers of Visio's own designs: what it has for them is not in the part
#[test]
fn theme_tests_fill_color2_of_visios_numbers() {
    for (number, want) in [(43u32, "#1F5FA8"), (40, "#5D6D81"), (37, "#1D2228"), (56, "#FFFFFF"), (2, "#7AACE6"), (60, "#7AACE6"), (62001, "#7AACE6")] {
        let xml = netlab().replace("schemeEnum=\"60001\"", &format!("schemeEnum=\"{number}\""));
        let (doc, sh) = themed(xml, number);
        assert_eq!(color(&doc, sh, "THEMEVAL(\"FillColor2\")"), want, "{number}");
    }
}

#[test]
fn theme_tests_colours_of_the_style_lists() {
    let sch = |v: &str, m: &str| format!("<a:schemeClr val=\"{v}\">{m}</a:schemeClr>");
    let half = "<a:lumMod val=\"50000\"/>";
    // (the colour in the list, what Visio draws with the quick style colour #3D8C84 as line and fill)
    let cases = [
        (sch("phClr", ""), "#3D8C84"),
        (sch("dk2", ""), "#3D8C84"),
        (sch("dk2", half), "#1F4642"),
        (sch("lt2", ""), "#3D8C84"),
        (sch("tx1", ""), "#3D8C84"),
        (sch("tx2", ""), "#3D8C84"),
        (sch("bg1", ""), "#3D8C84"),
        (sch("bg2", ""), "#3D8C84"),
        (sch("hlink", ""), "#3D8C84"),
        (sch("folHlink", ""), "#3D8C84"),
        (sch("dk1", ""), "#1D2228"),
        (sch("dk1", "<a:lumMod val=\"50000\"/><a:lumOff val=\"50000\"/>"), "#7F8FA2"),
        (sch("lt1", ""), "#FFFFFF"),
        (sch("accent3", half), "#1F4642"),
        (sch("accent6", ""), "#7F8C3A"),
        (String::from("<a:srgbClr val=\"4D5560\"/>"), "#4D5560"),
        (String::from("<a:srgbClr val=\"FF0000\"/>"), "#FF0000"),
    ];
    for (c, want) in cases {
        let fill = format!("<a:solidFill>{c}</a:solidFill>");
        let xml = with_list(&netlab(), "fillStyleLst", &fill);
        let xml = with_list(&xml, "lnStyleLst", &format!("<a:ln w=\"12700\">{fill}</a:ln>"));
        let i = xml.find("<vt:fontStyles>").unwrap() + 15;
        let j = xml.find("</vt:fontStyles>").unwrap();
        let xml = format!("{}<vt:fontProps style=\"0\"><vt:color>{c}</vt:color></vt:fontProps>{}", &xml[..i], &xml[j..]);
        let (mut doc, sh) = themed(xml, catalog::NETLAB);
        set(&mut doc, sh, &[("QuickStyleLineColor", 101), ("QuickStyleFillColor", 101), ("QuickStyleFontColor", 101), ("QuickStyleLineMatrix", 1), ("QuickStyleFillMatrix", 1), ("QuickStyleFontMatrix", 1)]);
        for n in ["LineColor", "FillColor", "TextColor"] {
            assert_eq!(color(&doc, sh, &format!("THEMEVAL(\"{n}\")")), want, "{n} {c}");
        }
    }
}

// the case of the JD22 check: the shape "Ende" (colour 102, variant style 4) on NetLab
#[test]
fn theme_tests_netlab_variant_style_4() {
    let (mut doc, sh) = themed(netlab(), catalog::NETLAB);
    set(&mut doc, sh, &[("QuickStyleLineColor", 102), ("QuickStyleFillColor", 102), ("QuickStyleLineMatrix", 103), ("QuickStyleFillMatrix", 103)]);
    assert_eq!(color(&doc, sh, "THEMEVAL(\"LineColor\")"), "#C9792B");
    assert_eq!(color(&doc, sh, "THEMEVAL(\"FillColor\")"), "#EDEDED");
    assert_eq!(color(&doc, sh, "THEMEVAL(\"FillColor2\")"), "#EBC6A2");
}

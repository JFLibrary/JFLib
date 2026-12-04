// theme_tests -- THEMEVAL against values measured in Visio 16.0.14334 (2026-12-02; theme.rs,
// file header): the colours the style lists take and FillColor2; the shadow values (2026-12-03)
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

// one colour in the fill list, the shape's quick style colour `q`
fn fill_of(c: &str, q: u32) -> String {
    let (mut doc, sh) = themed(with_list(&netlab(), "fillStyleLst", &format!("<a:solidFill>{c}</a:solidFill>")), catalog::NETLAB);
    set(&mut doc, sh, &[("QuickStyleFillColor", q), ("QuickStyleFillMatrix", 1)]);
    color(&doc, sh, "THEMEVAL(\"FillColor\")")
}

#[test]
fn theme_tests_tint_and_shade_in_linear_srgb() {
    let sch = |v: &str, m: &[(&str, u32)]| {
        let mods: String = m.iter().map(|(n, x)| format!("<a:{n} val=\"{x}\"/>")).collect();
        format!("<a:schemeClr val=\"{v}\">{mods}</a:schemeClr>")
    };
    // (the colour in the list, the quick style colour, what Visio gives)
    for (c, q, want) in [
        (sch("phClr", &[("tint", 50000)]), 100, "#BDC5D9"),
        (sch("phClr", &[("shade", 50000)]), 100, "#14447A"),
        (sch("phClr", &[("tint", 30000), ("satMod", 150_000)]), 100, "#D7DDED"),
        (sch("phClr", &[("tint", 50000)]), 101, "#BFD0CE"),
        (sch("phClr", &[("shade", 50000)]), 101, "#2A655F"),
        (sch("dk1", &[("tint", 50000)]), 100, "#BDBDBD"),
        (sch("accent2", &[("tint", 50000)]), 100, "#E6CBBE"),
        (String::from("<a:schemeClr val=\"phClr\"><a:tint val=\"0\"/></a:schemeClr>"), 100, "#FFFFFF"),
        (sch("phClr", &[("shade", 0)]), 100, "#000000"),
    ] {
        assert_eq!(fill_of(&c, q), want, "{c} {q}");
    }
}

// a gradient in the list: the fill, the line and their transparencies are the plain slice
#[test]
fn theme_tests_gradients_give_the_slice() {
    let grad = "<a:gradFill><a:gsLst><a:gs pos=\"0\"><a:srgbClr val=\"FF0000\"><a:alpha val=\"50000\"/></a:srgbClr></a:gs><a:gs pos=\"100000\"><a:schemeClr val=\"phClr\"><a:lumMod val=\"50000\"/></a:schemeClr></a:gs></a:gsLst></a:gradFill>";
    let xml = with_list(&netlab(), "fillStyleLst", grad);
    let xml = with_list(&xml, "lnStyleLst", &format!("<a:ln w=\"12700\">{grad}</a:ln>"));
    let (mut doc, sh) = themed(xml, catalog::NETLAB);
    set(&mut doc, sh, &[("QuickStyleFillColor", 101), ("QuickStyleLineColor", 101), ("QuickStyleFillMatrix", 1), ("QuickStyleLineMatrix", 1)]);
    for (n, want) in [("FillColor", "#3D8C84"), ("FillColor2", "#92D0C9"), ("LineColor", "#3D8C84"), ("FillStop1Color", "#FF0000"), ("FillStop2Color", "#1F4642")] {
        assert_eq!(color(&doc, sh, &format!("THEMEVAL(\"{n}\")")), want, "{n}");
    }
    for n in ["FillTransparency", "LineTransparency"] {
        assert_eq!(color(&doc, sh, &format!("IF(THEMEVAL(\"{n}\")=0,RGB(1,1,1),RGB(2,2,2))")), "#010101", "{n}");
    }
}

#[test]
fn theme_tests_monotone_variant() {
    // the second variant (Petrol: teal, Signalblau, olive ...) monotone
    let xml = netlab().replace("<vt:variationClrScheme>", "<vt:variationClrScheme monotone=\"1\">");
    let (mut doc, sh) = themed(xml, catalog::NETLAB);
    set(&mut doc, sh, &[("VariationColorIndex", 1), ("QuickStyleFillColor", 102), ("QuickStyleFillMatrix", 5)]);
    for (f, want) in [("THEMEVAL(100)", "#3D8C84"), ("THEMEVAL(101)", "#3D8C84"), ("THEMEVAL(106)", "#3D8C84"), ("THEMEVAL(\"VariantColor1\")", "#3D8C84"), ("THEMEVAL(\"VariantColor2\")", "#1F5FA8"), ("THEMEVAL(\"VariantColor7\")", "#4D5560"), ("THEMEVAL(3)", "#C9792B"), ("THEMEVAL(\"FillColor\")", "#3D8C84")] {
        assert_eq!(color(&doc, sh, f), want, "{f}");
    }
    assert_eq!(color(&doc, sh, "IF(THEMEPROP(\"MultiFormat\"),RGB(1,1,1),RGB(2,2,2))"), "#020202");
}

// a pattern in the list names both colours, whatever the design's number
#[test]
fn theme_tests_pattern_fill_names_both_colours() {
    let patt = "<a:pattFill prst=\"pct5\"><a:fgClr><a:srgbClr val=\"F2F2F2\"/></a:fgClr><a:bgClr><a:schemeClr val=\"phClr\"><a:lumMod val=\"50000\"/></a:schemeClr></a:bgClr></a:pattFill>";
    for number in [60001u32, 43] {
        let xml = with_list(&netlab(), "fillStyleLst", patt).replace("schemeEnum=\"60001\"", &format!("schemeEnum=\"{number}\""));
        let (mut doc, sh) = themed(xml, number);
        set(&mut doc, sh, &[("QuickStyleFillColor", 101), ("QuickStyleFillMatrix", 1)]);
        assert_eq!((color(&doc, sh, "THEMEVAL(\"FillColor\")"), color(&doc, sh, "THEMEVAL(\"FillColor2\")")), (String::from("#F2F2F2"), String::from("#1F4642")));
    }
}

// a part without variants (Visio's older designs): the accents and the styles 1
#[test]
fn theme_tests_design_without_variants() {
    let xml = netlab();
    let cut = |x: &str, name: &str| -> String {
        let i = x.find(&format!("<vt:{name}")).unwrap();
        let end = format!("</vt:{name}>");
        let j = x.find(&end).unwrap() + end.len();
        format!("{}{}", &x[..i], &x[j..])
    };
    let xml = cut(&cut(&xml, "variationClrSchemeLst"), "variationStyleSchemeLst");
    let (mut doc, sh) = themed(xml, catalog::NETLAB);
    set(&mut doc, sh, &[("QuickStyleLineColor", 101)]);
    assert_eq!((color(&doc, sh, "THEMEVAL(100)"), color(&doc, sh, "THEMEVAL(101)")), (String::from("#1F5FA8"), String::from("#C9792B")));
    for (n, m) in [("QuickStyleLineMatrix", "LineColor"), ("QuickStyleFillMatrix", "FillColor"), ("QuickStyleFontMatrix", "TextColor")] {
        set(&mut doc, sh, &[(n, 1)]);
        let one = color(&doc, sh, &format!("THEMEVAL(\"{m}\")"));
        for k in [100, 103] {
            set(&mut doc, sh, &[(n, k)]);
            assert_eq!(color(&doc, sh, &format!("THEMEVAL(\"{m}\")")), one, "{m} {k}");
        }
    }
}

// QuickStyleType: which lists the line, the fill and the text take, when the design's line ends show
#[test]
fn theme_tests_quick_style_type_chooses_the_lists() {
    let solid = |c: &str| format!("<a:solidFill><a:srgbClr val=\"{c}\"/></a:solidFill>");
    let line = |c: &str| format!("<a:ln w=\"12700\">{}</a:ln>", solid(c));
    let font = |c: &str, s: u32| format!("<vt:fontProps style=\"{s}\"><vt:color><a:srgbClr val=\"{c}\"/></vt:color></vt:fontProps>");
    let xml = netlab();
    let xml = with_list(&with_list(&xml, "fillStyleLst", &solid("101000")), "lnStyleLst", &line("201000"));
    let i = xml.find("<vt:fmtConnectorScheme ").unwrap();
    let xml = format!("{}{}", &xml[..i], with_list(&with_list(&xml[i..], "fillStyleLst", &solid("C01000")), "lnStyleLst", &line("D01000")));
    let part = |x: &str, name: &str, inner: &str| -> String {
        let i = x.find(&format!("<vt:{name}>")).unwrap() + name.len() + 5;
        let j = i + x[i..].find(&format!("</vt:{name}>")).unwrap();
        format!("{}{inner}{}", &x[..i], &x[j..])
    };
    let xml = part(&part(&xml, "connectorFontStyles", &font("E01000", 1)), "fontStyles", &font("301000", 2));
    let (shapes, conns) = (["#101000", "#201000", "#301000"], ["#C01000", "#D01000", "#E01000"]);
    // (QuickStyleType, 1-D, ObjType, the connectors' lists, the design's arrow)
    for (t, one, obj, conn, arrow) in [
        (0, false, 0, false, false), (0, false, 2, false, false), (0, true, 0, true, false), (0, true, 2, true, true),
        (1, false, 0, true, false), (1, true, 2, true, false), (2, true, 2, false, false), (2, false, 0, false, false),
        (3, false, 0, true, true), (3, true, 0, true, true),
    ] {
        let (mut doc, sh) = themed(xml.clone(), catalog::NETLAB);
        set(&mut doc, sh, &[("QuickStyleLineMatrix", 1), ("QuickStyleFillMatrix", 1), ("QuickStyleFontMatrix", 1)]);
        let mut extra = alloc::vec![("QuickStyleType", t), ("ObjType", obj)];
        if one {
            extra.extend([("BeginX", 1), ("BeginY", 1), ("EndX", 2), ("EndY", 2)]);
        }
        for (n, v) in extra {
            let c = Cell::constant(doc.intern(n), Value::Num(v as f64), None);
            doc.sheet_mut(sh).unwrap().cells.push(c);
        }
        let want = if conn { conns } else { shapes };
        let got = ["FillColor", "LineColor", "TextColor"].map(|n| color(&doc, sh, &format!("THEMEVAL(\"{n}\")")));
        assert_eq!(got, want.map(String::from), "{t} {one} {obj}");
        let end = color(&doc, sh, "IF(THEMEVAL(\"LineEnd\")=13,RGB(1,1,1),IF(THEMEVAL(\"LineEnd\")=0,RGB(0,0,0),RGB(9,9,9)))");
        assert_eq!(end, if arrow { "#010101" } else { "#000000" }, "{t} {one} {obj}");
        assert_eq!(color(&doc, sh, "IF(THEMEVAL(\"TextStyle\")=1,RGB(1,1,1),RGB(2,2,2))"), if conn { "#010101" } else { "#020202" });
    }
}

// the shadow values: a design without one gives zeros (type 1), the magnification too
#[test]
fn theme_tests_shadow_values() {
    const CELLS: [&str; 8] = ["ShdwPattern", "ShapeShdwType", "ShapeShdwOffsetX", "ShapeShdwOffsetY", "ShapeShdwScaleFactor", "ShapeShdwBlur", "ShapeShdwObliqueAngle", "ShdwForegndTrans"];
    let shdw = |a: &str, alpha: &str| format!("<a:effectStyle><a:effectLst><a:outerShdw blurRad=\"0\" dist=\"76200\" dir=\"2700000\" {a}><a:srgbClr val=\"FF00FF\">{alpha}</a:srgbClr></a:outerShdw></a:effectLst></a:effectStyle>");
    let none = String::from("<a:effectStyle><a:effectLst/></a:effectStyle>");
    let styles = [none, shdw("", ""), shdw("sx=\"150000\" sy=\"150000\"", ""), shdw("sx=\"150000\"", ""), shdw("sy=\"150000\"", ""), shdw("kx=\"1200000\"", "<a:alpha val=\"50000\"/>")];
    let xml = with_list(&netlab(), "effectStyleLst", &styles.concat());
    let (mut doc, sh) = themed(xml, catalog::NETLAB);
    for (n, v) in [("QuickStyleEffectsMatrix", 1), ("QuickStyleShadowColor", 100)] {
        let c = Cell::constant(doc.intern(n), Value::Num(v as f64), None);
        doc.sheet_mut(sh).unwrap().cells.push(c);
    }
    let zero = [0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let (d, f) = (0.05893, 0.5);
    for (m, want) in [
        (1, zero),
        (2, [1.0, 1.0, d, -d, 1.0, 0.0, 0.0, 0.0]),
        (3, [1.0, 1.0, d, -d, 1.5, 0.0, 0.0, 0.0]),
        (4, [1.0, 2.0, d, -d, 1.0, 0.0, 0.0, 0.0]),
        (5, [1.0, 2.0, d, -d, 1.5, 0.0, 0.0, 0.0]),
        (6, [1.0, 2.0, d, -d, 1.05917, 0.0, -0.33584, f]),
        // past the list: as a style without a shadow
        (7, zero),
    ] {
        set(&mut doc, sh, &[("QuickStyleEffectsMatrix", m)]);
        for (n, w) in CELLS.iter().zip(want) {
            let a = CellAddr::single(doc.intern(n));
            let got = match Engine::new().evaluate_text(&doc, sh, &a, "THEMEVAL()") {
                Ok(Outcome::Value(v)) => v.num(crate::formula::Axis::X).ok(),
                _ => None,
            };
            assert!(got.is_some_and(|g| (g - w).abs() < 1e-5), "{m} {n} {got:?} {w}");
        }
        assert_eq!(color(&doc, sh, "THEMEVAL(\"ShadowColor\")"), if want == zero { "#000000" } else { "#FF00FF" }, "{m}");
    }
}

// Visio's own designs without a shadow: the root style's values, some with a magnification of 0
#[test]
fn theme_tests_shadow_values_of_visios_designs() {
    let none = "<a:effectStyle><a:effectLst/></a:effectStyle>".repeat(6);
    for (number, scale) in [(37u32, 1.5), (38, 0.0), (44, 1.5)] {
        let xml = with_list(&netlab(), "effectStyleLst", &none).replace("schemeEnum=\"60001\"", &format!("schemeEnum=\"{number}\""));
        let (mut doc, sh) = themed(xml, number);
        let root = doc.insert_style(crate::Style::default()).unwrap();
        for (n, v) in [("ShapeShdwScaleFactor", 1.5), ("ShapeShdwOffsetX", 0.25)] {
            let c = Cell::constant(doc.intern(n), Value::Num(v), None);
            doc.sheet_mut(SheetRef::Style(root)).unwrap().cells.push(c);
        }
        let c = Cell::constant(doc.intern("QuickStyleEffectsMatrix"), Value::Num(1.0), None);
        doc.sheet_mut(sh).unwrap().cells.push(c);
        for (n, w) in [("ShapeShdwScaleFactor", scale), ("ShapeShdwOffsetX", 0.25), ("ShapeShdwType", 1.0), ("ShdwPattern", 0.0)] {
            let a = CellAddr::single(doc.intern(n));
            let got = match Engine::new().evaluate_text(&doc, sh, &a, "THEMEVAL()") {
                Ok(Outcome::Value(v)) => v.num(crate::formula::Axis::X).ok(),
                _ => None,
            };
            assert_eq!(got, Some(w), "{number} {n}");
        }
    }
}

// without a design: the quick style colours 100 .. 106 and VariantColor1 .. 7
#[test]
fn theme_tests_without_a_design() {
    let (mut doc, sh) = themed(netlab(), 0);
    doc.themes.clear();
    let want = ["#C05046", "#9DBB61", "#AB9AC0", "#4BACC6", "#F59D56", "#FFC000", "#000000"];
    for (k, w) in want.iter().enumerate() {
        assert_eq!(color(&doc, sh, &format!("THEMEVAL({})", 100 + k)), *w);
        assert_eq!(color(&doc, sh, &format!("THEMEVAL(\"VariantColor{}\")", k + 1)), *w);
    }
}

// (JD28 follow-up) the line of the style "Connector" as a dynamic connector shows it on the page: the
// NetLab connector scheme's entry 1 (end 13, medium, 1 pt); unthemed the root style's values
#[test]
fn theme_tests_connector_style_line() {
    let (mut doc, sh) = themed(netlab(), catalog::NETLAB);
    let SheetRef::Shape(s) = sh else { unreachable!() };
    let crate::Owner::Page(p) = s.owner else { unreachable!() };
    let page = SheetRef::Page(p);
    assert_eq!(connector_line(&doc, page, &mut || parse_parts(&doc)), None);
    let mut st = crate::Style::default();
    st.header.id = 7;
    st.header.name_u = Some(doc.intern("Connector"));
    st.sheet.cells.push(Cell::constant(doc.intern("QuickStyleLineMatrix"), Value::Num(1.0), None));
    for n in ["BeginArrow", "BeginArrowSize", "EndArrow", "EndArrowSize", "LineWeight"] {
        let (name, f) = (doc.intern(n), doc.intern("THEMEVAL()"));
        let v = Value::Text(doc.intern("Themed"));
        st.sheet.cells.push(Cell { name, value: v, formula: crate::Formula::Expr(f), unit: None, error: None, stale: false });
    }
    let r = doc.insert_style(st).unwrap();
    let got = connector_line(&doc, page, &mut || parse_parts(&doc)).unwrap();
    assert_eq!(got[..4], [0.0, 2.0, 13.0, 2.0]);
    assert!((got[4] - 1.0 / 72.0).abs() < 1e-9, "{got:?}");
    // a constant of the style counts as it is
    let c = doc.intern("EndArrow");
    doc.sheet_mut(SheetRef::Style(r)).unwrap().cells.iter_mut().find(|x| x.name == c).unwrap().formula = crate::Formula::Absent;
    doc.sheet_mut(SheetRef::Style(r)).unwrap().cells.iter_mut().find(|x| x.name == c).unwrap().value = Value::Num(4.0);
    assert_eq!(connector_line(&doc, page, &mut || parse_parts(&doc)).unwrap()[2], 4.0);
    // unthemed: no root style, the defaults (no ends)
    let ci = doc.intern("ConnectorSchemeIndex");
    doc.page_mut(p).unwrap().sheet.cells.iter_mut().find(|x| x.name == ci).unwrap().value = Value::Num(0.0);
    assert_eq!(connector_line(&doc, page, &mut || parse_parts(&doc)).unwrap(), [0.0, 2.0, 4.0, 2.0, 0.0]);
}

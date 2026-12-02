// designs_parts -- (JD22 designs) parts of designs on a page (diagram_core::design::parts): the
// colours, effects, connectors and fonts of another design, an own colour set (a numbered colour
// scheme; the custom one 65535 + USE("{GUID}") with its master, as Visio's files have it), the
// embellishment level
//
//   check(h)              group "designs" (designs/parts/...): a mix makes one theme part with
//                         exactly the page's numbers (as Visio writes it) and reads back the same;
//                         an own colour set: master, custom scheme, the colours from the master;
//                         a custom scheme as Visio's files carry it (colours stored as values);
//                         the embellishment level and THEMEPROP
//   gegenprobe(dir)       --write-jd22-designs DIR: JD22-Designs.vsdx (pages Gemischt, Eigene
//                         Farben, Verzierung 0 .. 3) and each page as PNG, for the Visio
//                         counter-check (apps/JFDiagrammer/visio_check, jd22-designs.vbs)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::design::apply::{self, Ids, Scope};
use diagram_core::design::catalog;
use diagram_core::design::parts::{self, ColorSet, Kind};
use diagram_core::formula::{Color, Engine, Outcome, Val};
use diagram_core::ops::{self, Basic};
use diagram_core::{glue, CellAddr, DocKind, Document, EditError, Owner, PageRef, ShapeRef, SheetRef, Text, Transaction, Unit, Value};
use diagram_io::vsdx::{self, Measure, WriteOptions};
use diagram_view::PageView;

use crate::out;

fn e(e: EditError) -> String {
    format!("{e:?}")
}

/// the own colour set of the counter-check (violet, sea green, chocolate, steel blue, brick red,
/// olive on light grey)
pub(crate) fn probe_set() -> ColorSet {
    ColorSet {
        name: String::from("JFD Probe"),
        guid: ColorSet::guid_for(&["JFDiagrammer", "JD22", "Probe"]),
        colors: [0x202020, 0xFAFAFA, 0x8A2BE2, 0x2E8B57, 0xD2691E, 0x4682B4, 0xB22222, 0x808000, 0xF0F0F0],
    }
}

// the shapes of a page: a process step (quick style 1), a start (colour 2, style 3), an end, two
// connectors, a title, and a box whose User.JFD_Embellishment shows THEMEPROP("Embellishment")
fn content(tx: &mut Transaction, eng: &mut Engine, page: PageRef, title: &str) -> Result<Vec<ShapeRef>, EditError> {
    let owner = Owner::Page(page);
    let quick = |tx: &mut Transaction, s: ShapeRef, c: f64, m: f64| -> Result<(), EditError> {
        for (n, v) in [
            ("QuickStyleLineColor", c),
            ("QuickStyleFillColor", c),
            ("QuickStyleShadowColor", c),
            ("QuickStyleFontColor", c),
            ("QuickStyleLineMatrix", m),
            ("QuickStyleFillMatrix", m),
            ("QuickStyleEffectsMatrix", m),
            ("QuickStyleFontMatrix", m),
        ] {
            let a = tx.single(n);
            tx.set_constant(SheetRef::Shape(s), &a, Value::Num(v), None)?;
        }
        Ok(())
    };
    let shape = |tx: &mut Transaction, eng: &mut Engine, kind: Basic, a: [f64; 2], b: [f64; 2], text: &str| -> Result<ShapeRef, EditError> {
        let s = ops::new_shape(tx, eng, owner, kind, a, b)?;
        ops::set_text(tx, eng, s, Text::plain(&format!("{text}\n")))?;
        Ok(s)
    };
    let t = shape(tx, eng, Basic::TextBox, [0.6, 7.2], [9.0, 7.8], title)?;
    let start = shape(tx, eng, Basic::Ellipse, [1.0, 4.0], [2.6, 5.0], "Start")?;
    quick(tx, start, 101.0, 102.0)?;
    let step = shape(tx, eng, Basic::Rectangle, [3.6, 3.9], [5.8, 5.1], "Prozess")?;
    quick(tx, step, 100.0, 100.0)?;
    let end = shape(tx, eng, Basic::Ellipse, [6.8, 4.0], [8.4, 5.0], "Ende")?;
    quick(tx, end, 102.0, 103.0)?;
    let note = shape(tx, eng, Basic::Rectangle, [3.6, 1.2], [5.8, 2.4], "Verzierung")?;
    tx.set_user_formula(SheetRef::Shape(note), "JFD_Embellishment", "THEMEPROP(\"Embellishment\")")?;
    let center = |doc: &Document, s: ShapeRef| {
        let n = |c: &str| doc.sym(c).and_then(|c| doc.resolve(SheetRef::Shape(s), &CellAddr::single(c)).num()).unwrap_or(0.0);
        [n("PinX"), n("PinY")]
    };
    let mut made = alloc::vec![t, start, step, end, note];
    for (a, b) in [(start, step), (step, end)] {
        let (pa, pb) = (center(tx.doc(), a), center(tx.doc(), b));
        made.push(glue::new_connector(tx, eng, owner, (pa, glue::Target::Shape(a)), (pb, glue::Target::Shape(b)))?);
    }
    Ok(made)
}

// a THEMEVAL name's colour on a shape
fn theme_color(doc: &Document, s: ShapeRef, name: &str) -> Option<u32> {
    let a = CellAddr::single(doc.sym("PinX")?);
    match Engine::new().evaluate_text(doc, SheetRef::Shape(s), &a, &format!("THEMEVAL(\"{name}\")")) {
        Ok(Outcome::Value(v)) => match v.plain() {
            Val::Color(Color::Rgb(r, g, b)) => Some((*r as u32) << 16 | (*g as u32) << 8 | *b as u32),
            _ => None,
        },
        _ => None,
    }
}

fn read_back(doc: &Document) -> Option<Document> {
    let bytes = vsdx::write(doc, &WriteOptions::DEFAULT).ok()?;
    vsdx::read(&bytes, &vsdx::Limits::VSDX).ok().map(|l| l.doc)
}

fn datas(doc: &Document) -> Vec<Vec<u8>> {
    doc.themes.iter().map(|t| t.data.clone()).collect()
}

// a drawing with one page and its shapes (NetLab)
fn drawing() -> Option<(Document, PageRef, Vec<ShapeRef>)> {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let page = doc.pages().next()?;
    let mut tx = doc.transaction("Zeichnung");
    let made = content(&mut tx, &mut Engine::new(), page, "Probe").ok()?;
    let _ = tx.commit();
    Some((doc, page, made))
}

/// the checks (group "designs")
pub(crate) fn check(h: &mut crate::H) {
    let Some((mut doc, page, made)) = drawing() else {
        h.check("designs/parts/drawing", false, String::from("the drawing builds"));
        return;
    };
    let (netlab, contour, contrast) = (catalog::netlab(), catalog::contour(), catalog::contrast());
    let step = made[2];
    let mut eng = Engine::new();
    // a mix: Kontur's colours, effects and connectors on NetLab; one part with exactly the
    // page's numbers, marked; the step's fill colour from Kontur's variant
    let mut tx = doc.transaction("Mix");
    let mut ok = true;
    for kind in [Kind::Colors, Kind::Effects, Kind::Connectors] {
        ok &= parts::apply_part(&mut tx, &mut eng, kind, &contour.theme_xml(), Scope::All).is_ok();
    }
    let change = tx.commit();
    let ids = apply::page_ids(&doc, page);
    let want = [netlab.id, contour.id, contour.id, contour.id, netlab.id];
    h.check("designs/parts/mix-numbers", ok && ids.as_ref().is_some_and(|i| i.ids == want), format!("{ids:?}"));
    let one = doc.themes.len() == 1 && parts::is_mix(&doc.themes[0].data) && Ids::of_part(&doc.themes[0].data).is_some_and(|i| i.ids == want);
    h.check("designs/parts/mix-one-part", one, format!("{} parts", doc.themes.len()));
    let accent = theme_color(&doc, step, "AccentColor");
    h.check("designs/parts/mix-colours", accent == Some(contour.colors[4]), format!("{accent:?}"));
    let back = read_back(&doc);
    let same = back.as_ref().is_some_and(|b| datas(b) == datas(&doc) && b.pages().next().and_then(|p| apply::page_ids(b, p)) == ids);
    h.check("designs/parts/mix-roundtrip", same, String::from("parts and numbers read back"));
    // undo, then a design: all five numbers again, the mix gone
    let undone = change.is_some_and(|mut c| c.undo(&mut doc));
    h.check("designs/parts/mix-undo", undone && apply::page_ids(&doc, page).is_some_and(|i| i.ids == [netlab.id; 5]), String::from("NetLab again"));
    let mut tx = doc.transaction("Mix 2");
    let _ = parts::apply_part(&mut tx, &mut eng, Kind::Fonts, &contrast.theme_xml(), Scope::All);
    let r = apply::apply(&mut tx, &mut eng, contrast.id, &contrast.theme_xml(), Scope::All, 0);
    let _ = tx.commit();
    let pure = r.is_ok() && apply::page_ids(&doc, page).is_some_and(|i| i.ids == [contrast.id; 5]) && doc.themes.iter().all(|t| !parts::is_mix(&t.data));
    h.check("designs/parts/design-resets-mix", pure, format!("{} parts", doc.themes.len()));
    custom(h);
    visio_custom(h);
    embellishment(h);
}

// an own colour set: its number in ColorSchemeIndex and in one theme part, no master, the
// colours on the page, read back
fn numbered(h: &mut crate::H) {
    let Some((mut doc, page, made)) = drawing() else { return };
    let set = probe_set();
    let masters = doc.masters().count();
    let mut tx = doc.transaction("Satz");
    let r = parts::apply_colors(&mut tx, &mut Engine::new(), &set, Scope::All);
    let _ = tx.commit();
    let n = set.number().unwrap_or(0);
    let ids = apply::page_ids(&doc, page).map(|i| i.ids[1]);
    h.check("designs/parts/set-number", r.is_ok() && ids == Some(n) && doc.masters().count() == masters, format!("{r:?} {ids:?} {n}"));
    let a = theme_color(&doc, made[2], "AccentColor");
    let bg = theme_color(&doc, made[2], "BackgroundColor");
    h.check("designs/parts/set-number-colours", a == Some(set.colors[2]) && bg == Some(set.colors[8]), format!("{a:?} {bg:?}"));
    let back = read_back(&doc);
    let ok = back.as_ref().is_some_and(|b| parts::file_color_sets(b) == alloc::vec![set.clone()] && b.pages().next().and_then(|p| parts::page_color_guid(b, p)).as_deref() == Some(set.guid.as_str()));
    h.check("designs/parts/set-number-roundtrip", ok, String::from("the set reads back"));
}

// a custom colour scheme as Visio has it: the master, 65535, the colours from the master, read back
fn custom(h: &mut crate::H) {
    numbered(h);
    let Some((mut doc, page, made)) = drawing() else { return };
    let set = ColorSet { guid: String::from("{607B9721-4772-4316-8E40-00608CF305B2}"), ..probe_set() };
    let mut tx = doc.transaction("Satz");
    let r = parts::apply_colors(&mut tx, &mut Engine::new(), &set, Scope::All);
    let _ = tx.commit();
    let csi = doc.sym("ColorSchemeIndex").map(|c| doc.resolve(SheetRef::Page(page), &CellAddr::single(c)));
    let use_f = csi.as_ref().is_some_and(|c| c.num() == Some(65535.0) && matches!(c.formula(), diagram_core::Formula::Expr(f) if doc.str(f) == format!("USE(\"{}\")", set.guid)));
    h.check("designs/parts/set-use", r.is_ok() && use_f, format!("{r:?}"));
    let a = theme_color(&doc, made[2], "AccentColor");
    let bg = theme_color(&doc, made[2], "BackgroundColor");
    h.check("designs/parts/set-colours", a == Some(set.colors[2]) && bg == Some(set.colors[8]), format!("{a:?} {bg:?}"));
    let back = read_back(&doc);
    let ok = back.as_ref().is_some_and(|b| parts::file_color_sets(b) == alloc::vec![set.clone()] && b.pages().next().and_then(|p| parts::page_color_guid(b, p)).as_deref() == Some(set.guid.as_str()));
    h.check("designs/parts/set-roundtrip", ok, String::from("the set reads back"));
}

// a custom colour scheme as Visio's files carry it: the master's colours stored as values
// (V='#rrggbb' U='COLOR', no formula), the part's clrScheme with other colours: the master wins
fn visio_custom(h: &mut crate::H) {
    let Some((mut doc, page, made)) = drawing() else { return };
    let guid = "{6C1F2E3D-0A1B-4C2D-8E3F-405162738495}";
    let own = String::from_utf8_lossy(&catalog::netlab().theme_xml()).into_owned();
    // the part: NetLab with its colour scheme made a custom one
    let marker = "schemeEnum=\"60001\" schemeGUID=\"{00000000-0000-0000-0000-000000000000}\"";
    let part = own.replacen(marker, &format!("schemeEnum=\"65535\" schemeGUID=\"{guid}\""), 1);
    let mut tx = doc.transaction("Visio");
    let res: Result<(), EditError> = (|| {
        let m = tx.add_master("Designfarben", "Theme Colors")?;
        let mut hd = tx.doc().master(m).ok_or(EditError::NoMaster)?.header.clone();
        hd.unique_id = Some(tx.intern(guid));
        tx.set_master_header(m, hd)?;
        let s = tx.add_shape(Owner::Master(m), None, diagram_core::ShapeKind::Shape)?;
        for (row, c) in diagram_core::formula::MASTER_ROWS.iter().zip(["#112233", "#FEFEFE", "#AA5500", "#00AA55", "#5500AA", "#AA0055", "#55AA00", "#0055AA", "#EEEEEE"]) {
            let v = tx.intern(c);
            tx.set_user(SheetRef::Shape(s), row, Value::Text(v), Some(Unit::Color))?;
        }
        let mut themes = tx.doc().themes.clone();
        let pn = tx.intern("/visio/theme/theme5.xml");
        themes.push(diagram_core::Theme { part: pn, data: part.clone().into_bytes() });
        tx.set_themes(themes)?;
        apply::set_color_use(&mut tx, SheetRef::Page(page), guid)
    })();
    let _ = tx.commit();
    let a = theme_color(&doc, made[2], "AccentColor");
    let d = theme_color(&doc, made[2], "Dark");
    h.check("designs/parts/visio-custom", res.is_ok() && a == Some(0xAA5500) && d == Some(0x112233), format!("{res:?} {a:?} {d:?}"));
    let sets = parts::file_color_sets(&doc);
    h.check("designs/parts/visio-custom-set", sets.len() == 1 && sets[0].colors[2] == 0xAA5500, format!("{} sets", sets.len()));
}

// Verzierung: the page's EmbellishmentIndex; THEMEPROP gives it, 0 the variant's own
fn embellishment(h: &mut crate::H) {
    let Some((mut doc, page, made)) = drawing() else { return };
    let prop = |doc: &Document| {
        let a = CellAddr::single(doc.sym("PinX")?);
        match Engine::new().evaluate_text(doc, SheetRef::Shape(made[4]), &a, "THEMEPROP(\"Embellishment\")") {
            Ok(Outcome::Value(Val::Num(n))) => Some(n),
            _ => None,
        }
    };
    let before = prop(&doc);
    let mut tx = doc.transaction("Hoch");
    let r = parts::set_embellishment(&mut tx, &mut Engine::new(), Scope::All, 3);
    let _ = tx.commit();
    let after = prop(&doc);
    let back = read_back(&doc).map(|b| b.pages().next().map(|p| parts::embellishment(&b, p)));
    h.check(
        "designs/parts/embellishment",
        r.is_ok() && before == Some(2.0) && after == Some(3.0) && parts::embellishment(&doc, page) == 3 && back == Some(Some(3)),
        format!("{before:?} -> {after:?}, read back {back:?}"),
    );
}

// ---------------------------------------------------------------- the Visio counter-check

/// --write-jd22-designs DIR
pub(crate) fn gegenprobe(dir: &str) -> i32 {
    match build() {
        Ok(doc) => {
            let path = format!("{dir}/JD22-Designs.vsdx");
            match vsdx::write(&doc, &WriteOptions::DEFAULT) {
                Ok(bytes) if plat::write_file(&path, &bytes) => out(&format!("wrote {path}\n")),
                r => {
                    out(&format!("cannot write {path}: {:?}\n", r.err()));
                    return 1;
                }
            }
            let path = format!("{dir}/JD22-Designs-erwartet.txt");
            if !plat::write_file(&path, expected(&doc).as_bytes()) {
                return 1;
            }
            out(&format!("wrote {path}\n"));
            let mut fonts = crate::render::fonts();
            for (k, p) in doc.pages().enumerate() {
                let mut v = PageView::new(&doc, p, &mut fonts, &diagram_core::render::Options::default());
                let d = v.drawing();
                let w = 1100u32;
                let hgt = (w as f64 * d.height / d.width.max(1e-6) + 0.5) as u32;
                let img = v.render(w, hgt);
                let path = format!("{dir}/JD22-Designs-p{:02}.png", k + 1);
                if !plat::write_file(&path, &crate::render::png(&img)) {
                    return 1;
                }
                out(&format!("wrote {path}\n"));
            }
            0
        }
        Err(err) => {
            out(&format!("JD22-Designs: {err}\n"));
            1
        }
    }
}

// what JFDiagrammer computes, in the order of jd22-designs.vbs: per page the index cells, the
// colours of the shapes, THEMEVAL on the shape Prozess
fn expected(doc: &Document) -> String {
    use diagram_core::formula::Outcome;
    let hex = |c: Option<u32>| c.map_or_else(|| String::from("-"), |c| format!("#{c:06X}"));
    let cell_color = |s: ShapeRef, sec: Option<&str>, cell: &str| -> Option<u32> {
        let c = doc.sym(cell)?;
        let a = match sec {
            Some(n) => CellAddr::row(diagram_core::SecKey::one(doc.sym(n)?), diagram_core::RowKey::Index(0), c),
            None => CellAddr::single(c),
        };
        let mut v = match Engine::new().evaluate(doc, SheetRef::Shape(s), &a) {
            Outcome::Value(v) => v,
            _ => return None,
        };
        while let Val::Themed(inner) = v {
            v = (*inner).clone();
        }
        match v {
            Val::Color(Color::Rgb(r, g, b)) => Some((r as u32) << 16 | (g as u32) << 8 | b as u32),
            _ => None,
        }
    };
    let text_of = |s: ShapeRef| doc.shape(s).and_then(|x| x.text().map(|t| String::from(t.chars().trim()))).unwrap_or_default();
    let mut o = String::new();
    for (k, p) in doc.pages().enumerate() {
        let name = doc.page(p).and_then(|pg| pg.header.name).map_or_else(String::new, |n| String::from(doc.str(n)));
        o.push_str(&format!("page {} {name}\n", k + 1));
        for n in ["ThemeIndex", "ColorSchemeIndex", "EffectSchemeIndex", "ConnectorSchemeIndex", "FontSchemeIndex", "VariationColorIndex", "VariationStyleIndex", "EmbellishmentIndex"] {
            let v = doc.sym(n).and_then(|c| doc.resolve(SheetRef::Page(p), &CellAddr::single(c)).num());
            o.push_str(&format!("    {n}: {}\n", v.map_or_else(|| String::from("-"), |v| format!("{v}"))));
        }
        let shapes: Vec<ShapeRef> = doc.all_shapes(Owner::Page(p)).collect();
        for want in ["Prozess", "Start", "Ende", "Verzierung"] {
            let Some(&s) = shapes.iter().find(|&&s| text_of(s) == want) else { continue };
            o.push_str(&format!(
                "    {want}: FillForegnd {}; FillBkgnd {}; LineColor {}; Char.Color {}\n",
                hex(cell_color(s, None, "FillForegnd")),
                hex(cell_color(s, None, "FillBkgnd")),
                hex(cell_color(s, None, "LineColor")),
                hex(cell_color(s, Some("Character"), "Color"))
            ));
            if want == "Prozess" {
                for n in ["Dark", "Light", "AccentColor", "AccentColor2", "AccentColor6", "BackgroundColor", "VariantColor1", "VariantColor7", "FillColor", "FillColor2", "LineColor", "TextColor"] {
                    o.push_str(&format!("      THEMEVAL({n}) = {}\n", hex(theme_color(doc, s, n))));
                }
            }
            if want == "Verzierung" {
                let a = doc.sym("PinX").map(CellAddr::single);
                let v = a.and_then(|a| match Engine::new().evaluate_text(doc, SheetRef::Shape(s), &a, "THEMEPROP(\"Embellishment\")") {
                    Ok(Outcome::Value(Val::Num(n))) => Some(n),
                    _ => None,
                });
                o.push_str(&format!("      THEMEPROP(Embellishment) = {}\n", v.map_or_else(|| String::from("-"), |v| format!("{v}"))));
            }
        }
    }
    o
}

// the pages: Gemischt (NetLab with Kontur's colours, effects and connectors), Eigene Farben (the
// probe set), Verzierung 0 .. 3
fn build() -> Result<Document, String> {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let first = doc.pages().next().ok_or("no page")?;
    let mut eng = Engine::new();
    let (netlab, contour) = (catalog::netlab(), catalog::contour());
    let names = ["Gemischt", "Eigene Farben", "Verzierung 0", "Verzierung 1", "Verzierung 2", "Verzierung 3"];
    let mut tx = doc.transaction("Seiten");
    tx.rename_page(first, names[0], "Mixed").map_err(e)?;
    let mut pages = alloc::vec![first];
    for (k, n) in names.iter().enumerate().skip(1) {
        let uni = ["", "Own colours", "Embellishment 0", "Embellishment 1", "Embellishment 2", "Embellishment 3"][k];
        pages.push(tx.add_page_like(first, n, uni, false, None).map_err(e)?);
    }
    let _ = tx.commit();
    let mut tx = doc.transaction("Inhalt");
    for (k, &p) in pages.iter().enumerate() {
        apply::apply(&mut tx, &mut eng, netlab.id, &netlab.theme_xml(), Scope::Page(p), 0).map_err(e)?;
        content(&mut tx, &mut eng, p, names[k]).map_err(e)?;
    }
    let _ = tx.commit();
    let mut tx = doc.transaction("Teile");
    for kind in [Kind::Colors, Kind::Effects, Kind::Connectors] {
        parts::apply_part(&mut tx, &mut eng, kind, &contour.theme_xml(), Scope::Page(pages[0])).map_err(e)?;
    }
    parts::apply_colors(&mut tx, &mut eng, &probe_set(), Scope::Page(pages[1])).map_err(e)?;
    for lvl in 0..4u32 {
        parts::set_embellishment(&mut tx, &mut eng, Scope::Page(pages[2 + lvl as usize]), lvl).map_err(e)?;
    }
    let _ = tx.commit();
    // everything computed, as the app does before saving
    let res = eng.calculate(&doc);
    let mut tx = doc.transaction("Rechnen");
    res.write(&mut tx).map_err(e)?;
    let _ = tx.commit();
    Ok(doc)
}

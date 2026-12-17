// jd52 -- (JD52) the files of the Visio counter-check of the gaps P1/P2 (RK-02 picture cells,
// SH-030 marketing fields, SH-G02 layers, RK-03 cross-functional flowchart)
//
//   diagramiotest --write-jd52-gegenprobe DIR
//     jd52-bildzellen.vsdx   a grey ramp (256 x 32 px, black to white) on a page of its own for
//                            each value of the picture cells (Brightness, Contrast, Gamma,
//                            Transparency): what Visio draws for them, measured from its PNGs
//     jd52-zuschnitt.vsdx    the ramp whole, cropped to its left half (ops::crop_frame) and that
//                            one compressed (ops::replace_picture: the half alone, 64 px wide)
//     jd52-marketing.vsdx    Marktanteil (40 %), Marktanalyse (Wert 2 = 72.5), Unterteilter
//                            3D-Balken (Anteil 3 = 12) with their text fields; schablonen/ the stencil
//     jd52-ebenen.vsdx       a wall, a door, a window, a flowchart process and a PC dropped in
//                            English: the page's layers Wall, Door, Window, Flowchart, Network;
//                            schablonen/ the three stencils with layers
//     jd52-<folder>-alle.vsdx  every master of the stencils of ALLE dropped on one page (in German):
//                            the page's layers; the stencil in schablonen/, the page as we draw it in
//                            jfd-<folder>-alle.png, soll-ebenen.tsv (folder, master, its layers, its
//                            categories) to compare with what Visio reads
//     jd52-cff.vsdx          a cross-functional flowchart from right to left (page 1), the same
//                            turned vertical with its steps (page 2), the lanes copied onto a page
//                            (page 3), the look Kontur and wide margins (page 4)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::structure::{self, cff};
use diagram_core::{instance, ops, DocKind, Document, Owner, PageRef, ShapeRef, SheetRef, Text, Transaction, Unit, Value};
use diagram_io::stencil;
use diagram_io::vsdx::{self, Measure, WriteOptions};

use crate::stencil_structs::render_page_at;
use crate::templates::files_of;
use crate::{out, stencil_layers};

/// the picture cells' variants: page name, (cell, value, unit)
pub(crate) const VARIANTS: &[(&str, &[(&str, f64, Option<Unit>)])] = &[
    ("normal", &[]),
    ("hell-30", &[("Brightness", 0.3, Some(Unit::Percent))]),
    ("hell-40", &[("Brightness", 0.4, Some(Unit::Percent))]),
    ("hell-60", &[("Brightness", 0.6, Some(Unit::Percent))]),
    ("hell-70", &[("Brightness", 0.7, Some(Unit::Percent))]),
    ("hell-90", &[("Brightness", 0.9, Some(Unit::Percent))]),
    ("kontrast-10", &[("Contrast", 0.1, Some(Unit::Percent))]),
    ("kontrast-30", &[("Contrast", 0.3, Some(Unit::Percent))]),
    ("kontrast-70", &[("Contrast", 0.7, Some(Unit::Percent))]),
    ("kontrast-90", &[("Contrast", 0.9, Some(Unit::Percent))]),
    ("gamma-05", &[("Gamma", 0.5, None)]),
    ("gamma-20", &[("Gamma", 2.0, None)]),
    ("transparenz-50", &[("Transparency", 0.5, Some(Unit::Percent))]),
    ("hell-70-kontrast-70", &[("Brightness", 0.7, Some(Unit::Percent)), ("Contrast", 0.7, Some(Unit::Percent))]),
];

/// the grey ramp: 256 x 32 pixels, column x has grey x
pub(crate) fn ramp_png() -> Option<Vec<u8>> {
    let (w, h) = (256usize, 32usize);
    let mut px = Vec::with_capacity(w * h * 4);
    for _ in 0..h {
        for x in 0..w {
            let g = x as u32;
            px.extend_from_slice(&(0xFF00_0000u32 | g << 16 | g << 8 | g).to_le_bytes());
        }
    }
    let sf = gfx::Surface { px, w: w as i32, h: h as i32, stride: w as i32 * 4, fmt: gfx::FMT_ARGB, ..gfx::Surface::default() };
    diagram_view::export::raster::png(&sf, 96.0)
}

fn bildzellen(path: &str) -> bool {
    let Some(png) = ramp_png() else { return false };
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(first) = doc.pages().next() else { return false };
    let mut eng = Engine::new();
    let mut tx = doc.transaction("Bildzellen");
    let r = (|| {
        let mut page = first;
        for (k, (name, cells)) in VARIANTS.iter().enumerate() {
            if k > 0 {
                page = tx.add_page_like(first, name, name, false, None)?;
            } else {
                tx.rename_page(page, name, name)?;
            }
            let s = ops::new_picture(&mut tx, &mut eng, Owner::Page(page), &png, ops::PictureFormat::Png, [4.0, 4.0], [256.0 / 96.0, 32.0 / 96.0])?;
            for (cell, v, u) in cells.iter() {
                let a = tx.single(cell);
                tx.set_constant(SheetRef::Shape(s), &a, Value::Num(*v), *u)?;
            }
        }
        Ok::<(), diagram_core::EditError>(())
    })();
    if let Err(e) = r {
        out(&format!("error: {path}: {e:?}\n"));
        return false;
    }
    let _ = tx.commit();
    // (for the hand check) how JFDiagrammer draws each page's picture: jfd-<page>.png beside it
    let dir = path.rsplit_once('/').map_or(".", |x| x.0);
    let pages: Vec<PageRef> = doc.pages().collect();
    for (pg, (name, _)) in pages.into_iter().zip(VARIANTS) {
        let Some(s) = doc.top_shapes(Owner::Page(pg)).next() else { continue };
        let b = structure::shape_box(&doc, s);
        let mm = 25.4;
        let _ = crate::stencil_business::render_region(&mut doc, pg, &format!("{dir}/jfd-{name}.png"), 192.0, [b[0] * mm, b[1] * mm, b[2] * mm, b[3] * mm]);
    }
    write(&doc, path)
}

fn write(doc: &Document, path: &str) -> bool {
    match vsdx::write(doc, &WriteOptions::DEFAULT) {
        Ok(b) => {
            let ok = plat::write_file(path, &b);
            out(&format!("{} {path}\n", if ok { "wrote" } else { "error: cannot write" }));
            ok
        }
        Err(e) => {
            out(&format!("error: {path}: {e}\n"));
            false
        }
    }
}

// a stencil built (metric), also written into DIR/schablonen
fn stencil_of(dir: &str, folder: &'static str) -> Option<Document> {
    match stencil::build_vssx(&files_of("stencils", folder), Measure::Metric) {
        Ok((b, bytes)) => {
            let _ = plat::write_file(&format!("{dir}/schablonen/{}", b.vssx_name()), &bytes);
            Some(b.doc)
        }
        Err(e) => {
            out(&format!("error: stencils/{folder}/{e}\n"));
            None
        }
    }
}

// master `nu` of `src` dropped at (x, y) inches in language `lang`, computed
fn drop(tx: &mut Transaction, src: &Document, nu: &str, page: PageRef, x: f64, y: f64, lang: usize) -> Option<ShapeRef> {
    let m = src.masters().find(|&m| src.master(m).and_then(|h| h.header.name_u).is_some_and(|n| src.str(n) == nu))?;
    let local = instance::import_master(tx, src, m).ok()?;
    let s = instance::place(tx, page, local, x, y, lang).ok()?;
    let mut sheets = alloc::vec![SheetRef::Shape(s)];
    let mut stack = alloc::vec![s];
    while let Some(c) = stack.pop() {
        let kids: Vec<ShapeRef> = tx.doc().shape(c).map(|x| x.children().collect()).unwrap_or_default();
        sheets.extend(kids.iter().map(|&k| SheetRef::Shape(k)));
        stack.extend(kids);
    }
    let _ = Engine::new().recalc(tx, &sheets);
    Some(s)
}

fn prop(tx: &mut Transaction, s: ShapeRef, row: &str, v: f64) {
    let a = diagram_core::CellAddr::row(diagram_core::SecKey::one(tx.intern("Property")), diagram_core::RowKey::Named(tx.intern(row)), tx.intern("Value"));
    let _ = Engine::new().user_set(tx, SheetRef::Shape(s), &a, diagram_core::formula::Input::Value(Value::Num(v), None));
}

fn zuschnitt(path: &str) -> bool {
    let Some(png) = ramp_png() else { return false };
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(page) = doc.pages().next() else { return false };
    let mut eng = Engine::new();
    let mut tx = doc.transaction("Zuschnitt");
    let r = (|| {
        let (w, h) = (256.0 / 96.0, 32.0 / 96.0);
        ops::new_picture(&mut tx, &mut eng, Owner::Page(page), &png, ops::PictureFormat::Png, [4.0, 6.0], [w, h])?;
        // cropped to its left half
        let s = ops::new_picture(&mut tx, &mut eng, Owner::Page(page), &png, ops::PictureFormat::Png, [4.0, 5.0], [w, h])?;
        let b = structure::shape_box(tx.doc(), s);
        ops::crop_frame(&mut tx, &mut eng, s, &ops::Frame::from_box([b[0], b[1], b[0] + w * 0.5, b[3]]))?;
        // the same, compressed: the left half alone as the picture
        let t = ops::new_picture(&mut tx, &mut eng, Owner::Page(page), &png, ops::PictureFormat::Png, [4.0, 4.0], [w, h])?;
        let b = structure::shape_box(tx.doc(), t);
        ops::crop_frame(&mut tx, &mut eng, t, &ops::Frame::from_box([b[0], b[1], b[0] + w * 0.5, b[3]]))?;
        let half = {
            let (pw, ph) = (128usize, 32usize);
            let mut px = Vec::with_capacity(pw * ph * 4);
            for _ in 0..ph {
                for x in 0..pw {
                    let g = x as u32;
                    px.extend_from_slice(&(0xFF00_0000u32 | g << 16 | g << 8 | g).to_le_bytes());
                }
            }
            let sf = gfx::Surface { px, w: pw as i32, h: ph as i32, stride: pw as i32 * 4, fmt: gfx::FMT_ARGB, ..gfx::Surface::default() };
            diagram_view::export::raster::png(&sf, 96.0).unwrap_or_default()
        };
        ops::replace_picture(&mut tx, &mut eng, t, &half, ops::PictureFormat::Png, [0.0, 0.0, w * 0.5, h])?;
        Ok::<(), diagram_core::EditError>(())
    })();
    if let Err(e) = r {
        out(&format!("error: {path}: {e:?}\n"));
        return false;
    }
    let _ = tx.commit();
    write(&doc, path)
}

fn marketing(dir: &str, path: &str) -> bool {
    let Some(src) = stencil_of(dir, "marketing") else { return false };
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(page) = doc.pages().next() else { return false };
    let mut tx = doc.transaction("Marketing");
    if let Some(s) = drop(&mut tx, &src, "Market share", page, 2.0, 6.0, 0) {
        prop(&mut tx, s, "Share", 40.0);
    }
    if let Some(s) = drop(&mut tx, &src, "Market analysis", page, 5.5, 6.0, 0) {
        prop(&mut tx, s, "Value2", 72.5);
    }
    if let Some(s) = drop(&mut tx, &src, "Divided 3-D bar", page, 9.0, 5.5, 0) {
        prop(&mut tx, s, "Share3", 12.0);
    }
    let _ = tx.commit();
    write(&doc, path)
}

fn ebenen(dir: &str, path: &str) -> bool {
    let (Some(walls), Some(flow), Some(net)) = (stencil_of(dir, "walls"), stencil_of(dir, "flowchart"), stencil_of(dir, "net_computers")) else { return false };
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(page) = doc.pages().next() else { return false };
    let mut tx = doc.transaction("Ebenen");
    for (src, nu, x, y) in [(&walls, "Wall", 2.0, 6.0), (&walls, "Door", 4.0, 6.0), (&walls, "Window", 6.0, 6.0), (&flow, "Process", 3.0, 3.0), (&net, "PC", 6.0, 3.0)] {
        if let Some(s) = drop(&mut tx, src, nu, page, x, y, 1) {
            let t = tx.intern(nu);
            let _ = tx.set_text(s, Some(Text::plain(tx.doc().str(t))));
        }
    }
    let _ = tx.commit();
    write(&doc, path)
}

/// the stencils whose layers and categories Visio is asked for: connectors, layers by master, copies
/// of another stencil's masters, scaled masters
/// with the page's scale (1:N) and a master's cell on the paper (mm)
const ALLE: [(&str, f64, f64); 9] =
    [("connectors", 1.0, 50.0), ("bpmn", 1.0, 80.0), ("bld_structure", 50.0, 130.0), ("bath_kitchen", 50.0, 60.0), ("site_plants", 100.0, 110.0), ("pid_valves", 1.0, 40.0), ("office_accessories", 50.0, 60.0), ("office_equipment", 50.0, 60.0), ("cabinets", 50.0, 60.0)];

fn ebenen_alle(dir: &str) -> bool {
    let mut soll = String::new();
    let mut ok = true;
    for (folder, scale, cell) in ALLE {
        let Some(st) = stencil_of(dir, folder) else { return false };
        for m in st.masters() {
            let layers: Vec<String> = stencil_layers::layer_rows(&st, m).into_iter().map(|r| r.1).collect();
            let cats = stencil_layers::master_shape(&st, m).and_then(|s| stencil_layers::user_text(&st, SheetRef::Shape(s), "msvShapeCategories")).unwrap_or_default();
            soll.push_str(&format!("{folder}\t{}\t{}\t{cats}\n", stencil_layers::name_u(&st, m), layers.join(",")));
        }
        // the masters as the app drops them, at their size, on a page of their scale
        let names: Vec<String> = st.masters().map(|m| stencil_layers::name_u(&st, m)).collect();
        let (cols, unit) = (7usize, cell * scale / 25.4);
        let rows = names.len().div_ceil(cols);
        let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
        let Some(page) = doc.pages().next() else { return false };
        let mut tx = doc.transaction("Ebenen");
        let sheet = SheetRef::Page(page);
        for (name, v, u) in [
            ("DrawingScale", scale / 25.4, Some(Unit::Millimeters)),
            ("PageScale", 1.0 / 25.4, Some(Unit::Millimeters)),
            ("DrawingScaleType", if scale == 1.0 { 0.0 } else { 4.0 }, None),
            ("PageWidth", cols as f64 * unit, Some(Unit::Millimeters)),
            ("PageHeight", rows as f64 * unit, Some(Unit::Millimeters)),
        ] {
            let a = tx.single(name);
            ok &= tx.set_constant(sheet, &a, Value::Num(v), u).is_ok();
        }
        for (k, nu) in names.iter().enumerate() {
            let (c, r) = (k % cols, k / cols);
            ok &= drop(&mut tx, &st, nu, page, (c as f64 + 0.5) * unit, (rows as f64 - r as f64 - 0.5) * unit, 0).is_some();
        }
        let _ = tx.commit();
        ok &= write(&doc, &format!("{dir}/jd52-{folder}-alle.vsdx"));
        ok &= render_page_at(&mut doc, page, &format!("{dir}/jfd-{folder}-alle.png"), 110.0);
    }
    ok & plat::write_file(&format!("{dir}/soll-ebenen.tsv"), soll.as_bytes())
}

fn cff_file(path: &str) -> bool {
    let Ok(src) = stencil::build(&files_of("stencils", "cff"), Measure::Metric).map(|b| b.doc) else { return false };
    let Ok(rect) = stencil::build(&files_of("stencils", "flowchart"), Measure::Metric).map(|b| b.doc) else { return false };
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(p1) = doc.pages().next() else { return false };
    let mut eng = Engine::new();
    let mut tx = doc.transaction("CFF");
    let r = (|| {
        let names = ["Vertrieb", "Technik"];
        let mk = |tx: &mut Transaction, eng: &mut Engine, page: PageRef| -> Result<cff::Cff, diagram_core::EditError> {
            let f = cff::create(tx, eng, &src, page, [1.0, 7.5], true, 2, 2, 0)?;
            for (l, n) in cff::lanes(tx.doc(), &f).into_iter().zip(names) {
                ops::set_text(tx, eng, l, Text::plain(n))?;
            }
            Ok(f)
        };
        let f1 = mk(&mut tx, &mut eng, p1)?;
        cff::set_direction(&mut tx, &mut eng, &f1, true)?;
        // page 2: the same with two steps, turned vertical
        let p2 = tx.add_page_like(p1, "Senkrecht", "Vertical", false, None)?;
        let f2 = mk(&mut tx, &mut eng, p2)?;
        let ls = cff::lanes(tx.doc(), &f2);
        let ps = cff::phases(tx.doc(), &f2);
        for (k, (lane, phase)) in [(0usize, 0usize), (1, 1)].into_iter().enumerate() {
            let lb = structure::shape_box(tx.doc(), ls[lane]);
            let pb = structure::shape_box(tx.doc(), ps[phase]);
            let at = [(pb[0] + pb[2]) * 0.5, (lb[1] + lb[3]) * 0.5];
            if let Some(s) = drop(&mut tx, &rect, "Process", p2, at[0], at[1], 0) {
                ops::set_text(&mut tx, &mut eng, s, Text::plain(["Angebot", "Bauen"][k]))?;
                structure::add_members(&mut tx, &mut eng, ls[lane], &[s], None)?;
                if let Some(ll) = f2.lane_list {
                    structure::add_members(&mut tx, &mut eng, ll, &[s], None)?;
                }
                structure::add_members(&mut tx, &mut eng, ps[phase], &[s], None)?;
            }
        }
        let (f2v, _) = cff::reorient(&mut tx, &mut eng, &src, &f2, 0)?;
        // page 3: the lanes of page 1 copied
        let p3 = tx.add_page_like(p1, "Kopie", "Copy", false, None)?;
        cff::copy_to(&mut tx, &mut eng, &src, &f1, p3, [1.0, 7.5], 0)?;
        // page 4: wide margins, no fill
        let p4 = tx.add_page_like(p1, "Kontur", "Outline", false, None)?;
        let f4 = mk(&mut tx, &mut eng, p4)?;
        let parts: Vec<ShapeRef> = cff::lanes(tx.doc(), &f4).into_iter().chain(cff::phases(tx.doc(), &f4)).collect();
        let (pat, lc) = (tx.single("FillPattern"), tx.single("LineColor"));
        for &s in &parts {
            tx.set_user(SheetRef::Shape(s), "msvSDContainerMargin", Value::Num(8.0 / 25.4), Some(Unit::Millimeters))?;
            tx.force_constant(SheetRef::Shape(s), &pat, Value::Num(0.0), None)?;
            tx.set_formula(SheetRef::Shape(s), &lc, "RGB(77,85,96)")?;
        }
        structure::recalc(&mut tx, &mut eng, &parts)?;
        let _ = f2v;
        Ok::<(), diagram_core::EditError>(())
    })();
    if let Err(e) = r {
        out(&format!("error: {path}: {e:?}\n"));
        return false;
    }
    let _ = tx.commit();
    write(&doc, path)
}

/// diagramiotest --write-jd52-gegenprobe DIR
pub fn gegenprobe(dir: &str) -> i32 {
    let _ = plat::fs::mkdir_private(dir);
    let _ = plat::fs::mkdir_private(&format!("{dir}/schablonen"));
    let mut ok = true;
    ok &= bildzellen(&format!("{dir}/jd52-bildzellen.vsdx"));
    ok &= zuschnitt(&format!("{dir}/jd52-zuschnitt.vsdx"));
    ok &= marketing(dir, &format!("{dir}/jd52-marketing.vsdx"));
    ok &= ebenen(dir, &format!("{dir}/jd52-ebenen.vsdx"));
    ok &= ebenen_alle(dir);
    ok &= cff_file(&format!("{dir}/jd52-cff.vsdx"));
    if ok { 0 } else { 1 }
}

// stencil_aws -- (JD32) the AWS architecture stencils of apps/JFDiagrammer/stencils/aws_* (SH-095 to
// SH-121, SH-G06): the official AWS Architecture Icons, unchanged (CC BY-ND 2.0), written by
// stencils/make_aws.py; one stencil per AWS category and the group frames (aws_groups)
//
//   stencils/aws/<folder>/<measure>   both measures build; write -> read is the same; names and
//                       QuickInfos in five languages, the category aws, the notice (attribution,
//                       licence) in the document properties; the engine keeps nothing
//   stencils/aws/same/<folder>   every icon as JFDiagrammer draws it against the SVG file drawn by
//                       img_svg (the icon's box at 120 px, a frame's icon at its place): at most
//                       0.5 % of the pixels off by more than 24 after smoothing ("unverändert")
//   stencils/aws/design   the icons of three stencils in the design Kontrast: as in NetLab (the
//                       designs leave them alone); design/names: the name below an icon stays
//                       visible in Kontrast (the connector list's font, not white)
//   stencils/aws/aspect   every icon master keeps its proportions (LockAspect); theme_effects: every
//                       shape of every master locks the design's effects (LockThemeEffects)
//   stencils/aws/drop   every master dropped in German and recalculated: no error values
//   stencils/aws/frames   a frame is a container with its icon at the top left; an icon dropped
//                       into it becomes a member, nested frames too
//   stencils/aws/glue   a dynamic connector between two icons glued at both ends
//
//   diagramiotest --write-jd32-probe DIR   probeblatt-jd32.png and .vsdx: services and resources
//                       of several stencils, the group frames, a small architecture (AWS Cloud,
//                       Region, VPC, subnets) with glued connectors; -kontrast.png
//   diagramiotest --write-jd32-gegenprobe DIR   the files of the Visio counter-check

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::design::apply::{self as design_apply, Scope};
use diagram_core::design::catalog;
use diagram_core::formula::Engine;
use diagram_core::glue::{self, Target};
use diagram_core::instance::{self, MasterTexts, StencilTexts};
use diagram_core::render::Options;
use diagram_core::{ops, structure, Document, Owner, PageRef, ShapeRef, SheetRef};
use diagram_io::stencil;
use diagram_io::vsdx::Measure;
use diagram_view::export::raster;
use diagram_view::PageView;
use gfx::Surface;

use crate::stencil_software::metrics_engine;
use crate::stencil_structs::{none, put, sheet_doc};
use crate::templates::{files_of, SOURCES};
use crate::{out, H};

const MM: f64 = 1.0 / 25.4;
/// the icons are compared at this many pixels across
const PX: i32 = 120;

/// the AWS stencils (folder names), from the sources
pub(crate) fn folders() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = SOURCES.iter().filter(|s| s.0 == "stencils" && s.1.starts_with("aws_") && s.2 == "stencil.txt").map(|s| s.1).collect();
    v.sort_unstable();
    v.dedup();
    v
}

fn built(folder: &'static str) -> Result<Document, String> {
    stencil::build(&files_of("stencils", folder), Measure::Metric).map(|b| b.doc).map_err(|e| format!("stencils/{folder}/{e}"))
}

/// (NameU, SVG file name) of every master of a folder, from its .master files
fn svgs(folder: &str) -> Vec<(String, String)> {
    let mut v = Vec::new();
    for s in SOURCES.iter().filter(|s| s.0 == "stencils" && s.1 == folder && s.2.ends_with(".master")) {
        let field = |key: &str| s.3.lines().find_map(|l| l.strip_prefix(key)).map(|x| String::from(x.trim()));
        if let (Some(nu), Some(svg)) = (field("master: "), field("svg: ")) {
            v.push((nu, svg));
        }
    }
    v
}

fn svg_text(folder: &'static str, file: &str) -> Option<String> {
    files_of("stencils", folder)(file)
}

/// the group "stencils/aws"
pub fn run(h: &mut H) {
    let folders = folders();
    h.check("stencils/aws/folders", folders.len() >= 25, format!("{} stencils: {folders:?}", folders.len()));
    let t0 = plat::time_us();
    let mut docs: Vec<(&'static str, Document)> = Vec::new();
    let mut masters = 0usize;
    let mut bytes_m = 0usize;
    for &folder in &folders {
        for m in [Measure::Metric, Measure::Us] {
            let tag = format!("stencils/aws/{folder}/{}", if m == Measure::Us { "us" } else { "metric" });
            let bytes = match stencil::build_vssx(&files_of("stencils", folder), m) {
                Ok((_, b)) => b,
                Err(e) => {
                    h.check(&tag, false, format!("{e}"));
                    continue;
                }
            };
            if m == Measure::Metric {
                bytes_m += bytes.len();
            }
            let Some(doc) = crate::stencils::read_back(h, &format!("{tag}/roundtrip"), &bytes) else { continue };
            let n = doc.masters().count();
            let five = doc.masters().all(|mr| {
                let t = MasterTexts::of(&doc, mr);
                t.names.iter().chain(t.prompts.iter()).all(|x| !x.is_empty())
            });
            let st = StencilTexts::of(&doc);
            let notice = diagram_io::props::read(&doc).description;
            let ok = n > 0 && five && st.category == "aws" && st.names.iter().all(|x| !x.is_empty()) && notice.contains("CC BY-ND 2.0") && notice.contains("Amazon Web Services");
            h.check(&format!("{tag}/masters"), ok, format!("{n} masters, five languages {five}, category {}, notice {} chars", st.category, notice.len()));
            let (cells, written, bad) = crate::stencil_shapes::engine_state(&doc);
            h.check(&format!("{tag}/engine"), bad.is_empty() && written == 0, format!("{cells} formula cells, {written} changed, kept {bad:?}"));
            if m == Measure::Metric {
                masters += n;
                docs.push((folder, doc));
            }
        }
    }
    let ms = plat::time_us().wrapping_sub(t0) / 1000;
    h.check("stencils/aws/size", masters >= 500, format!("{masters} masters in {} stencils, metric .vssx {} KB together, both measures built in {ms} ms", docs.len(), bytes_m / 1024));
    same(h, &docs);
    design(h, &docs);
    aspect(h, &docs);
    drop_all(h, &docs);
    frames(h, &docs);
    glue_check(h, &docs);
}

// ---------------------------------------------------------------- the icons unchanged

/// premultiplied pixels over white, opaque
fn over_white(s: &mut Surface) {
    for p in s.px.chunks_exact_mut(4) {
        let a = p[3] as u16;
        for c in p.iter_mut().take(3) {
            *c = (*c as u16 + (255 - a)).min(255) as u8;
        }
        p[3] = 255;
    }
}

/// the box of an instance's icon on the page (inches x0, y0, x1, y1): the shape's box, a frame's
/// icon part at its top left
fn icon_box(doc: &Document, s: ShapeRef) -> [f64; 4] {
    let f = ops::frame(doc, s);
    let c = f.centre();
    let (w, hh) = (crate::stencils::cell(doc, SheetRef::Shape(s), None, None, "Width").and_then(|c| c.value.num()).unwrap_or(0.0), crate::stencils::cell(doc, SheetRef::Shape(s), None, None, "Height").and_then(|c| c.value.num()).unwrap_or(0.0));
    let b = [c[0] - w * 0.5, c[1] - hh * 0.5, c[0] + w * 0.5, c[1] + hh * 0.5];
    match structure::user_num(doc, s, "Icon") {
        Some(i) if structure::is_container(doc, s) => [b[0], b[3] - i, b[0] + i, b[3]],
        _ => b,
    }
}

/// an instance of `nu` from `src` on a page of its own (in `design`), its icon drawn at PX pixels
/// across, and the SVG drawn by img_svg at the same size: (ours, the SVG's)
fn pair(src: &Document, nu: &str, svg: &str, design: Option<u32>) -> Result<(Surface, Surface), String> {
    let (mut doc, page) = sheet_doc(200.0, 150.0).ok_or("no page")?;
    if let Some(id) = design {
        let d = catalog::all().into_iter().find(|d| d.id == id).ok_or("no design")?;
        let mut tx = doc.transaction("design");
        let mut eng = Engine::new();
        design_apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), Scope::All, 0).map_err(|e| format!("{e:?}"))?;
        let _ = tx.commit();
    }
    let s = {
        let mut tx = doc.transaction("drop");
        let s = put(&mut tx, src, page, nu, (100.0, 75.0), (0.0, 0.0), None, &none).ok_or("not dropped")?;
        let sheets: Vec<SheetRef> = tx.doc().all_shapes(Owner::Page(page)).map(SheetRef::Shape).collect();
        let _ = Engine::new().recalc(&mut tx, &sheets);
        let _ = tx.commit();
        s
    };
    let b = icon_box(&doc, s);
    let dpi = PX as f64 / (b[2] - b[0]);
    let mut fonts = crate::render::fonts();
    let mut v = PageView::new(&mut doc, page, &mut fonts, &Options::default());
    let ro = raster::RasterOptions { dpi, region: Some(b), background: raster::Background::Color(0xFF_FFFF) };
    let ours = raster::render(&mut v, &ro).ok_or("not drawn")?;
    let parsed = img_svg::Svg::parse(svg.as_bytes()).map_err(|e| format!("img_svg: {e}"))?;
    let mut theirs = parsed.rasterize(ours.w, ours.h, &mut img_svg::Opts::default()).map_err(|e| format!("img_svg: {e}"))?;
    over_white(&mut theirs);
    Ok((ours, theirs))
}

// every icon against its SVG
fn same(h: &mut H, docs: &[(&'static str, Document)]) {
    let dump = plat::getenv("JD32_DUMP");
    for (folder, src) in docs {
        let (mut n, mut worst, mut bad) = (0usize, (0u64, String::new()), Vec::new());
        for (nu, file) in svgs(folder) {
            let Some(svg) = svg_text(folder, &file) else {
                bad.push(format!("{nu}: {file} missing"));
                continue;
            };
            match pair(src, &nu, &svg, None) {
                Ok((ours, theirs)) => {
                    n += 1;
                    let (far, all) = crate::export::diff_smooth(&theirs, &ours, 24, &[]).unwrap_or((u64::MAX, 1));
                    if let Some(d) = &dump {
                        let base = format!("{d}/{folder}-{}", file.trim_end_matches(".svg"));
                        plat::write_file(&format!("{base}-ours.png"), &crate::render::png(&ours));
                        plat::write_file(&format!("{base}-svg.png"), &crate::render::png(&theirs));
                    }
                    let permille = far * 1000 / all.max(1);
                    if permille > worst.0 || worst.1.is_empty() {
                        worst = (permille, nu.clone());
                    }
                    if far > all / 200 {
                        bad.push(format!("{nu} ({far} of {all})"));
                    }
                }
                Err(e) => bad.push(format!("{nu}: {e}")),
            }
        }
        h.check(&format!("stencils/aws/same/{folder}"), n > 0 && bad.is_empty(), format!("{n} icons, worst {} ‰ ({}), off: {bad:?}", worst.0, worst.1));
    }
}

// the icons in the design Kontrast as in NetLab
fn design(h: &mut H, docs: &[(&'static str, Document)]) {
    let mut n = 0;
    let mut bad = Vec::new();
    for (folder, src) in docs.iter().filter(|(f, _)| matches!(*f, "aws_compute" | "aws_general" | "aws_groups")) {
        for (nu, file) in svgs(folder) {
            let Some(svg) = svg_text(folder, &file) else { continue };
            match (pair(src, &nu, &svg, None), pair(src, &nu, &svg, Some(catalog::CONTRAST))) {
                (Ok((a, _)), Ok((b, _))) => {
                    n += 1;
                    let (far, all) = crate::export::diff_smooth(&a, &b, 24, &[]).unwrap_or((u64::MAX, 1));
                    if far > all / 200 {
                        bad.push(format!("{nu} ({far} of {all})"));
                    }
                }
                (Err(e), _) | (_, Err(e)) => bad.push(format!("{nu}: {e}")),
            }
        }
    }
    h.check("stencils/aws/design", n > 0 && bad.is_empty(), format!("{n} icons in Kontrast as in NetLab, off: {bad:?}"));
    // the name below an icon stays visible on the page in Kontrast too (a design that writes white on
    // shapes): dark pixels below the icon in both designs
    let mut seen = Vec::new();
    for (folder, nu) in [("aws_compute", "Amazon EC2"), ("aws_general", "Users"), ("aws_storage", "Amazon Simple Storage Service")] {
        let Some(src) = find(docs, folder) else { continue };
        let ink = |design| label_ink(src, nu, design).unwrap_or(0);
        seen.push((nu, ink(None), ink(Some(catalog::CONTRAST))));
    }
    h.check("stencils/aws/design/names", seen.len() == 3 && seen.iter().all(|&(_, a, b)| a > 500 && b > 500), format!("inked pixels of the name in NetLab, Kontrast: {seen:?}"));
}

/// the inked pixels (a channel below 160: dark or coloured, not white) of the text block below an instance of `nu` in
/// `design`, drawn at 300 dpi
fn label_ink(src: &Document, nu: &str, design: Option<u32>) -> Result<usize, String> {
    let (mut doc, page) = sheet_doc(200.0, 150.0).ok_or("no page")?;
    if let Some(id) = design {
        let d = catalog::all().into_iter().find(|d| d.id == id).ok_or("no design")?;
        let mut tx = doc.transaction("design");
        let mut eng = Engine::new();
        design_apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), Scope::All, 0).map_err(|e| format!("{e:?}"))?;
        let _ = tx.commit();
    }
    let s = {
        let mut tx = doc.transaction("drop");
        let s = put(&mut tx, src, page, nu, (100.0, 75.0), (0.0, 0.0), None, &none).ok_or("not dropped")?;
        let sheets: Vec<SheetRef> = tx.doc().all_shapes(Owner::Page(page)).map(SheetRef::Shape).collect();
        let _ = metrics_engine().recalc(&mut tx, &sheets);
        let _ = tx.commit();
        s
    };
    let b = icon_box(&doc, s);
    let region = [b[0] - 8.0 * MM, b[1] - 9.0 * MM, b[2] + 8.0 * MM, b[1] - 0.5 * MM];
    let mut fonts = crate::render::fonts();
    let mut v = PageView::new(&mut doc, page, &mut fonts, &Options::default());
    let ro = raster::RasterOptions { dpi: 300.0, region: Some(region), background: raster::Background::Color(0xFF_FFFF) };
    let img = raster::render(&mut v, &ro).ok_or("not drawn")?;
    Ok(img.px.chunks_exact(4).filter(|p| p[0].min(p[1]).min(p[2]) < 160).count())
}

// every icon master (not the frames) locks its aspect
fn aspect(h: &mut H, docs: &[(&'static str, Document)]) {
    let mut bad = Vec::new();
    let mut n = 0;
    for (folder, src) in docs.iter().filter(|(f, _)| *f != "aws_groups") {
        for m in src.masters() {
            let Some(slot) = src.master(m).and_then(|x| x.master_shape()) else { continue };
            let s = ShapeRef { owner: Owner::Master(m), slot };
            n += 1;
            if crate::stencils::cell(src, SheetRef::Shape(s), None, None, "LockAspect").and_then(|c| c.value.num()) != Some(1.0) {
                bad.push(format!("{folder}/{}", MasterTexts::of(src, m).name_u));
            }
        }
    }
    h.check("stencils/aws/aspect", n > 0 && bad.is_empty(), format!("{n} icon masters with LockAspect 1, without: {bad:?}"));
    // (Visio gave the icons its design's shadow) every shape of every master, the subshapes of the
    // drawings and the frames' icon parts too, locks the design's effects
    let (mut shapes, mut open) = (0usize, Vec::new());
    for (folder, src) in docs {
        for m in src.masters() {
            let Some(slot) = src.master(m).and_then(|x| x.master_shape()) else { continue };
            let mut stack = alloc::vec![ShapeRef { owner: Owner::Master(m), slot }];
            while let Some(s) = stack.pop() {
                shapes += 1;
                if crate::stencils::cell(src, SheetRef::Shape(s), None, None, "LockThemeEffects").and_then(|c| c.value.num()) != Some(1.0) {
                    open.push(format!("{folder}/{}", MasterTexts::of(src, m).name_u));
                }
                stack.extend(src.shape(s).map(|x| x.children().collect::<Vec<_>>()).unwrap_or_default());
            }
        }
    }
    open.dedup();
    h.check("stencils/aws/theme_effects", shapes > 0 && open.is_empty(), format!("{shapes} shapes lock the design's effects, not: {open:?}"));
}

// every master dropped in German and recalculated
fn drop_all(h: &mut H, docs: &[(&'static str, Document)]) {
    let Some((mut doc, page)) = sheet_doc(1000.0, 1000.0) else { return };
    let mut tx = doc.transaction("drop");
    let mut eng = Engine::new();
    let (mut placed, mut kept, mut fail) = (0usize, 0usize, String::new());
    let mut i = 0usize;
    for (_, src) in docs {
        for m in src.masters() {
            let nu = MasterTexts::of(src, m).name_u;
            let (x, y) = (1.0 + 1.2 * (i % 30) as f64, 1.0 + 1.2 * (i / 30) as f64);
            i += 1;
            match instance::import_master(&mut tx, src, m).and_then(|local| instance::place(&mut tx, page, local, x, y, 0)) {
                Ok(s) => {
                    let mut sheets = alloc::vec![SheetRef::Shape(s)];
                    let mut stack = alloc::vec![s];
                    while let Some(c) = stack.pop() {
                        if let Some(sh) = tx.doc().shape(c) {
                            for k in sh.children() {
                                sheets.push(SheetRef::Shape(k));
                                stack.push(k);
                            }
                        }
                    }
                    kept += eng.recalc(&mut tx, &sheets).map_or(usize::MAX / 2, |r| r.kept.len());
                    placed += 1;
                }
                Err(e) => fail.push_str(&format!(" {nu}: {e:?}")),
            }
        }
    }
    let _ = tx.commit();
    let (_, _, bad) = crate::stencil_shapes::engine_state(&doc);
    let want: usize = docs.iter().map(|(_, d)| d.masters().count()).sum();
    h.check("stencils/aws/drop", fail.is_empty() && placed == want && kept == 0 && bad.is_empty(), format!("{placed} instances of {want}, recalc kept {kept}, errors {bad:?}{fail}"));
}

fn find<'d>(docs: &'d [(&str, Document)], f: &str) -> Option<&'d Document> {
    docs.iter().find(|(n, _)| *n == f).map(|(_, d)| d)
}

// frames: containers, the icon part at the top left, membership by position
fn frames(h: &mut H, docs: &[(&'static str, Document)]) {
    let (Some(grp), Some(comp)) = (find(docs, "aws_groups"), find(docs, "aws_compute")) else {
        h.check("stencils/aws/frames", false, String::from("aws_groups or aws_compute missing"));
        return;
    };
    let Some((mut doc, page)) = sheet_doc(300.0, 200.0) else { return };
    let mut tx = doc.transaction("frames");
    let mut eng = metrics_engine();
    let vpc = put(&mut tx, grp, page, "VPC", (150.0, 100.0), (160.0, 110.0), None, &none);
    let sub = put(&mut tx, grp, page, "Private subnet", (130.0, 90.0), (90.0, 60.0), None, &none);
    let ec2 = put(&mut tx, comp, page, "Amazon EC2", (120.0, 85.0), (0.0, 0.0), None, &none);
    let (Some(vpc), Some(sub), Some(ec2)) = (vpc, sub, ec2) else {
        h.check("stencils/aws/frames", false, String::from("not dropped"));
        return;
    };
    let sheets: Vec<SheetRef> = tx.doc().all_shapes(Owner::Page(page)).map(SheetRef::Shape).collect();
    let _ = eng.recalc(&mut tx, &sheets);
    let settled = settle_all(&mut tx, &mut eng, page);
    let _ = tx.commit();
    let d = &doc;
    let kids = d.shape(vpc).map_or(0, |s| s.children().count());
    let ib = icon_box(d, vpc);
    let fb = structure::shape_box(d, vpc);
    let at_corner = (ib[0] - fb[0]).abs() < 1e-6 && (ib[3] - fb[3]).abs() < 1e-6 && ((ib[2] - ib[0]) / MM - 8.0).abs() < 1e-6;
    let ok = settled.is_ok() && structure::is_container(d, vpc) && kids == 1 && at_corner && structure::containers_of(d, ec2).contains(&sub) && structure::containers_of(d, sub).contains(&vpc);
    h.check(
        "stencils/aws/frames",
        ok,
        format!("container {}, icon parts {kids}, icon box {:.1} mm at the corner {at_corner}, EC2 in {:?}, subnet in {:?}", structure::is_container(d, vpc), (ib[2] - ib[0]) / MM, structure::containers_of(d, ec2), structure::containers_of(d, sub)),
    );
}

// a dynamic connector between two icons: glued at both ends
fn glue_check(h: &mut H, docs: &[(&'static str, Document)]) {
    let (Some(comp), Some(db)) = (find(docs, "aws_compute"), find(docs, "aws_databases")) else { return };
    let Some((mut doc, page)) = sheet_doc(200.0, 100.0) else { return };
    let mut tx = doc.transaction("glue");
    let mut eng = Engine::new();
    let (Some(a), Some(b)) = (put(&mut tx, comp, page, "Amazon EC2", (50.0, 50.0), (0.0, 0.0), None, &none), put(&mut tx, db, page, "Amazon RDS", (150.0, 50.0), (0.0, 0.0), None, &none)) else { return };
    let sheets: Vec<SheetRef> = tx.doc().all_shapes(Owner::Page(page)).map(SheetRef::Shape).collect();
    let _ = eng.recalc(&mut tx, &sheets);
    let c = connect(&mut tx, &mut eng, page, a, b);
    let _ = tx.commit();
    let g = c.map(|c| glue::glued(&doc, c));
    let ok = g.as_ref().is_some_and(|g| matches!(g[0], Target::Shape(s) if s == a) && matches!(g[1], Target::Shape(s) if s == b));
    h.check("stencils/aws/glue", ok, format!("glued {g:?}"));
}

/// membership by position as dropping each shape does: one shape at a time, the smallest first
/// (a frame that moves with the others is no target)
fn settle_all(tx: &mut diagram_core::Transaction, eng: &mut Engine, page: PageRef) -> Result<(), diagram_core::EditError> {
    let mut tops: Vec<(f64, ShapeRef)> = tx
        .doc()
        .top_shapes(Owner::Page(page))
        .map(|s| {
            let b = structure::shape_box(tx.doc(), s);
            ((b[2] - b[0]) * (b[3] - b[1]), s)
        })
        .collect();
    tops.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, s) in tops {
        structure::settle(tx, eng, Owner::Page(page), &[s], true)?;
    }
    Ok(())
}

/// a dynamic connector from a to b, glued to both shapes (Visio's dynamic glue), routed
fn connect(tx: &mut diagram_core::Transaction, eng: &mut Engine, page: PageRef, a: ShapeRef, b: ShapeRef) -> Option<ShapeRef> {
    let (pa, pb) = (ops::frame(tx.doc(), a).centre(), ops::frame(tx.doc(), b).centre());
    let c = glue::new_connector(tx, eng, Owner::Page(page), (pa, Target::Shape(a)), (pb, Target::Shape(b))).ok()?;
    let _ = glue::update(tx, eng, &[c]);
    Some(c)
}

// ---------------------------------------------------------------- the probe sheet

const PW: f64 = 420.0;
const PH: f64 = 297.0;

/// the probe sheet as a drawing
fn probe_doc() -> Option<(Document, PageRef)> {
    let names = ["aws_general", "aws_compute", "aws_containers", "aws_storage", "aws_databases", "aws_networking", "aws_security", "aws_management", "aws_app_integration", "aws_ai", "aws_analytics", "aws_iot", "aws_groups"];
    let mut docs: Vec<(&'static str, Document)> = Vec::new();
    for f in names {
        match built(f) {
            Ok(d) => docs.push((f, d)),
            Err(e) => {
                out(&format!("error: {e}\n"));
                return None;
            }
        }
    }
    let st = crate::stencil_business::built("standard").ok()?;
    let d = |f: &str| find(&docs, f);
    let (mut doc, page) = sheet_doc(PW, PH)?;
    let mut tx = doc.transaction("probe");
    let mut eng = metrics_engine();
    let text = |tx: &mut diagram_core::Transaction, x: f64, y: f64, w: f64, t: &str| {
        put(tx, &st, page, "Text box", (x, y), (w, 6.0), Some(t), &none);
    };
    text(&mut tx, 210.0, PH - 8.0, 400.0, "JD32 Probeblatt: AWS-Architektursymbole – offizielle AWS-Icons (Paket 2026-07-31), unverändert als Shape-Geometrie (CC BY-ND 2.0)");

    // ---- row 1 and 2: services and resources of several stencils, as dropped (their names below)
    text(&mut tx, 210.0, 280.0, 400.0, "Dienste und Ressourcen aus mehreren Schablonen, 15 × 15 mm, Name darunter (beim Ablegen)");
    let row1: [(&str, &str); 12] = [
        ("aws_compute", "Amazon EC2"),
        ("aws_compute", "AWS Lambda"),
        ("aws_containers", "Amazon Elastic Kubernetes Service"),
        ("aws_storage", "Amazon Simple Storage Service"),
        ("aws_databases", "Amazon RDS"),
        ("aws_databases", "Amazon DynamoDB"),
        ("aws_networking", "Amazon CloudFront"),
        ("aws_networking", "Amazon Route 53"),
        ("aws_security", "AWS Identity and Access Management"),
        ("aws_management", "Amazon CloudWatch"),
        ("aws_app_integration", "Amazon Simple Queue Service"),
        ("aws_ai", "Amazon Bedrock"),
    ];
    let row2: [(&str, &str); 12] = [
        ("aws_general", "Users"),
        ("aws_general", "Client"),
        ("aws_general", "Mobile client"),
        ("aws_general", "Internet"),
        ("aws_general", "Office building"),
        ("aws_compute", "Amazon EC2 Instance"),
        ("aws_storage", "Amazon Simple Storage Service Bucket"),
        ("aws_databases", "Amazon DynamoDB Table"),
        ("aws_networking", "Amazon VPC NAT Gateway"),
        ("aws_iot", "AWS IoT Device Gateway"),
        ("aws_analytics", "Analytics (category)"),
        ("aws_storage", "Storage (category)"),
    ];
    for (k, (y, row)) in [(262.0, &row1), (232.0, &row2)].into_iter().enumerate() {
        for (i, (f, nu)) in row.iter().enumerate() {
            let Some(src) = d(f) else { continue };
            let x = 25.0 + 34.0 * i as f64;
            if put(&mut tx, src, page, nu, (x, y), (0.0, 0.0), None, &none).is_none() {
                out(&format!("error: row {}: no master {nu} in {f}\n", k + 1));
            }
        }
    }

    // ---- the group frames, small
    text(&mut tx, 105.0, 203.0, 200.0, "Gruppenrahmen (Container, AWS-Gruppensymbol oben links)");
    let frames_row: [&str; 8] = ["AWS Cloud", "Region", "Availability Zone", "AWS Account", "VPC", "Public subnet", "Private subnet", "Security group"];
    let frames2: [&str; 8] = ["Auto Scaling group", "EC2 instance contents", "Spot Fleet", "Server contents", "Corporate data center", "AWS IoT Greengrass Deployment", "AWS Cloud logo", "Generic group"];
    if let Some(grp) = d("aws_groups") {
        for (j, row) in [frames_row, frames2].iter().enumerate() {
            for (i, nu) in row.iter().enumerate() {
                let col = i % 4;
                let line = i / 4 + 2 * j;
                let (cx, cy) = (27.0 + 50.0 * col as f64, 188.0 - 23.0 * line as f64);
                if put(&mut tx, grp, page, nu, (cx, cy), (46.0, 18.0), None, &none).is_none() {
                    out(&format!("error: no frame {nu}\n"));
                }
            }
        }
    }

    // ---- a small architecture: users -> CloudFront -> load balancer -> EC2 (2 AZ) -> RDS, S3; the frames
    // sized so that their members fit with the margin (5 mm) below the heading (8 mm), the names
    // below the icons inside
    text(&mut tx, 326.0, 203.0, 180.0, "Kleine Architektur: Rahmen verschachtelt, Verbinder an den Symbolen geklebt");
    let grp = d("aws_groups")?;
    let shapes: Vec<Option<ShapeRef>> = alloc::vec![
        put(&mut tx, grp, page, "AWS Cloud", (326.0, 104.0), (178.0, 190.0), None, &none),                                // 0
        put(&mut tx, grp, page, "Region", (339.0, 100.0), (142.0, 172.0), Some("Region eu-central-1"), &none),            // 1
        put(&mut tx, grp, page, "VPC", (327.0, 98.5), (108.0, 149.0), None, &none),                                       // 2
        put(&mut tx, grp, page, "Availability Zone", (302.0, 94.5), (48.0, 131.0), Some("Verfügbarkeitszone A"), &none),  // 3
        put(&mut tx, grp, page, "Availability Zone", (352.0, 94.5), (48.0, 131.0), Some("Verfügbarkeitszone B"), &none),  // 4
        put(&mut tx, grp, page, "Public subnet", (302.0, 127.5), (38.0, 39.0), None, &none),                              // 5
        put(&mut tx, grp, page, "Private subnet", (302.0, 68.5), (38.0, 69.0), None, &none),                              // 6
        put(&mut tx, grp, page, "Public subnet", (352.0, 127.5), (38.0, 39.0), None, &none),                              // 7
        put(&mut tx, grp, page, "Private subnet", (352.0, 68.5), (38.0, 69.0), None, &none),                              // 8
        put(&mut tx, d("aws_general")?, page, "Users", (218.0, 150.0), (0.0, 0.0), None, &none),                          // 9
        put(&mut tx, d("aws_networking")?, page, "Amazon CloudFront", (252.0, 150.0), (0.0, 0.0), None, &none),           // 10
        put(&mut tx, d("aws_networking")?, page, "Elastic Load Balancing", (302.0, 126.0), (0.0, 0.0), Some("Lastverteiler"), &none), // 11
        put(&mut tx, d("aws_compute")?, page, "Amazon EC2", (302.0, 82.0), (0.0, 0.0), Some("Webserver A"), &none),       // 12
        put(&mut tx, d("aws_compute")?, page, "Amazon EC2", (352.0, 82.0), (0.0, 0.0), Some("Webserver B"), &none),       // 13
        put(&mut tx, d("aws_databases")?, page, "Amazon RDS", (302.0, 50.0), (0.0, 0.0), Some("RDS (primär)"), &none),    // 14
        put(&mut tx, d("aws_databases")?, page, "Amazon RDS", (352.0, 50.0), (0.0, 0.0), Some("RDS (Standby)"), &none),   // 15
        put(&mut tx, d("aws_storage")?, page, "Amazon Simple Storage Service", (397.0, 140.0), (0.0, 0.0), Some("Amazon S3"), &none), // 16
        put(&mut tx, d("aws_networking")?, page, "Amazon VPC NAT Gateway", (352.0, 126.0), (0.0, 0.0), Some("NAT-Gateway"), &none), // 17
        put(&mut tx, d("aws_management")?, page, "Amazon CloudWatch", (397.0, 80.0), (0.0, 0.0), None, &none),           // 18
    ];
    if shapes.iter().any(Option::is_none) {
        out("error: a shape of the architecture did not drop\n");
        return None;
    }
    let s: Vec<ShapeRef> = shapes.into_iter().flatten().collect();
    let sheets: Vec<SheetRef> = tx.doc().all_shapes(Owner::Page(page)).map(SheetRef::Shape).collect();
    let _ = eng.recalc(&mut tx, &sheets);
    // membership by position, as dropping in the app does
    if settle_all(&mut tx, &mut eng, page).is_err() {
        out("error: settle\n");
    }
    for (a, b) in [(9, 10), (10, 11), (11, 12), (11, 13), (12, 14), (13, 15), (14, 15), (12, 16)] {
        if connect(&mut tx, &mut eng, page, s[a], s[b]).is_none() {
            out("error: a connector did not glue\n");
        }
    }
    let sheets: Vec<SheetRef> = tx.doc().all_shapes(Owner::Page(page)).map(SheetRef::Shape).collect();
    let _ = eng.recalc(&mut tx, &sheets);
    let _ = tx.commit();
    Some((doc, page))
}

// the page as PNG at `dpi`
fn render_page(doc: &mut Document, page: PageRef, path: &str, dpi: f64) -> bool {
    let mut fonts = crate::render::fonts();
    let mut v = PageView::new(doc, page, &mut fonts, &Options::default());
    let ro = raster::RasterOptions { dpi, ..Default::default() };
    let Some(img) = raster::render(&mut v, &ro) else { return false };
    let ok = plat::write_file(path, &crate::render::png(&img));
    out(&format!("{} {path} ({} x {})\n", if ok { "wrote" } else { "error: cannot write" }, img.w, img.h));
    ok
}

fn render_region(doc: &mut Document, page: PageRef, path: &str, dpi: f64, r: [f64; 4]) -> bool {
    let mut fonts = crate::render::fonts();
    let mut v = PageView::new(doc, page, &mut fonts, &Options::default());
    let ro = raster::RasterOptions { dpi, region: Some(r.map(|x| x * MM)), ..Default::default() };
    let Some(img) = raster::render(&mut v, &ro) else { return false };
    let ok = plat::write_file(path, &crate::render::png(&img));
    out(&format!("{} {path} ({} x {})\n", if ok { "wrote" } else { "error: cannot write" }, img.w, img.h));
    ok
}

/// diagramiotest --write-jd32-probe DIR
pub fn previews(dir: &str) -> i32 {
    let Some((mut doc, page)) = probe_doc() else { return 1 };
    let mut ok = crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd32.vsdx"));
    ok &= render_page(&mut doc, page, &format!("{dir}/probeblatt-jd32.png"), 150.0);
    ok &= render_region(&mut doc, page, &format!("{dir}/probeblatt-jd32-symbole.png"), 300.0, [0.0, 210.0, 420.0, 285.0]);
    ok &= render_region(&mut doc, page, &format!("{dir}/probeblatt-jd32-architektur.png"), 250.0, [215.0, 10.0, 420.0, 205.0]);
    if let Some(d) = catalog::all().into_iter().find(|d| d.id == catalog::CONTRAST) {
        let mut other = doc.clone();
        let mut tx = other.transaction("design");
        let mut eng = metrics_engine();
        if design_apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), Scope::All, 0).is_ok() {
            let _ = tx.commit();
            ok &= render_page(&mut other, page, &format!("{dir}/probeblatt-jd32-kontrast.png"), 150.0);
        }
    }
    if ok { 0 } else { 1 }
}

// ---------------------------------------------------------------- the Visio counter-check

/// diagramiotest --write-jd32-gegenprobe DIR: schablonen/ (every AWS stencil, metric and US),
/// vorlagen/ (the template aws), JD32-Probeblatt.vsdx, JD32-Alle-<folder>.vsdx (every master of a
/// stencil on a page) with PNGs
pub fn gegenprobe(dir: &str) -> i32 {
    let mut ok = true;
    let _ = plat::fs::mkdir_private(&format!("{dir}/schablonen"));
    for folder in folders() {
        for m in [Measure::Metric, Measure::Us] {
            match stencil::build_vssx(&files_of("stencils", folder), m) {
                Ok((b, bytes)) => ok &= plat::write_file(&format!("{dir}/schablonen/{}", b.vssx_name()), &bytes),
                Err(e) => {
                    out(&format!("error: stencils/{folder}/{e}\n"));
                    ok = false;
                }
            }
        }
    }
    let _ = plat::fs::mkdir_private(&format!("{dir}/vorlagen"));
    for m in [Measure::Metric, Measure::Us] {
        let Ok(st) = crate::templates::stencils(m) else {
            out("error: the stencils do not build\n");
            return 1;
        };
        for (folder, r) in crate::templates::build_all(m, &st) {
            if folder != "aws" {
                continue;
            }
            let Ok(forms) = r else {
                out("error: templates/aws\n");
                ok = false;
                continue;
            };
            for (b, bytes) in forms {
                ok &= plat::write_file(&format!("{dir}/vorlagen/{}", b.vstx_name()), &bytes);
                let (Some(starter), Measure::Metric) = (b.starter.as_ref(), m) else { continue };
                let Ok(l) = diagram_io::vsdx::read(&bytes, &diagram_io::vsdx::Limits::VSDX) else {
                    ok = false;
                    continue;
                };
                let mut doc = l.doc;
                diagram_io::template::to_drawing(&mut doc, 0);
                let Some(page) = doc.pages().next() else { continue };
                let name = format!("JD32-{folder}-{starter}");
                ok &= crate::stencil_business::save(&doc, &format!("{dir}/{name}.vsdx"));
                ok &= render_page(&mut doc, page, &format!("{dir}/{name}.png"), 110.0);
            }
        }
    }
    match probe_doc() {
        Some((mut doc, page)) => {
            ok &= crate::stencil_business::save(&doc, &format!("{dir}/JD32-Probeblatt.vsdx"));
            ok &= render_page(&mut doc, page, &format!("{dir}/JD32-Probeblatt.png"), 110.0);
        }
        None => ok = false,
    }
    // every master: one drawing per stencil, 12 to a row
    for folder in folders() {
        let Ok(src) = built(folder) else {
            ok = false;
            continue;
        };
        let n = src.masters().count();
        let rows = n.div_ceil(12).max(1);
        let Some((mut doc, page)) = sheet_doc(420.0, (30.0 * rows as f64 + 20.0).max(100.0)) else { return 1 };
        let ph = (30.0 * rows as f64 + 20.0).max(100.0);
        {
            let mut tx = doc.transaction("Alle Shapes");
            let mut eng = metrics_engine();
            for (i, m) in src.masters().enumerate() {
                let nu = MasterTexts::of(&src, m).name_u;
                let (x, y) = if folder == "aws_groups" { (20.0 + 34.0 * (i % 12) as f64, ph - 20.0 - 30.0 * (i / 12) as f64) } else { (20.0 + 34.0 * (i % 12) as f64, ph - 15.0 - 30.0 * (i / 12) as f64) };
                let size = if folder == "aws_groups" { (30.0, 20.0) } else { (0.0, 0.0) };
                if put(&mut tx, &src, page, &nu, (x, y), size, None, &none).is_none() {
                    ok = false;
                }
            }
            let sheets: Vec<SheetRef> = tx.doc().all_shapes(Owner::Page(page)).map(SheetRef::Shape).collect();
            let _ = eng.recalc(&mut tx, &sheets);
            let _ = tx.commit();
        }
        let name = format!("JD32-Alle-{folder}");
        ok &= crate::stencil_business::save(&doc, &format!("{dir}/{name}.vsdx"));
        ok &= render_page(&mut doc, page, &format!("{dir}/{name}.png"), 110.0);
    }
    if ok { 0 } else { 1 }
}

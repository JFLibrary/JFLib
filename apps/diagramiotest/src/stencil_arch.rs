// stencil_arch -- (JD34) the architecture stencils of apps/JFDiagrammer/stencils: "C4-Modell" (c4,
// SH-E02), written by stencils/make_c4.py from own sources; "Kubernetes" (kubernetes, SH-E01),
// written by stencils/make_kubernetes.py from the official Kubernetes icons (Apache-2.0)
//
//   stencils/architecture/<folder>/<measure>   both measures build; write -> read is the same; names
//                       and QuickInfos in five languages, the category software; the engine keeps
//                       nothing
//   stencils/architecture/drop   every master dropped in French and recalculated: no error values
//   stencils/architecture/levels   the C4 levels darken from component to person; light text on the
//                       dark fills, dark text on the light ones
//   stencils/architecture/unthemed   without a theme (the master in the stencil, its icon) the
//                       elements are NetLab blue and slate, not the colours of "No Theme"
//   stencils/architecture/external/<master>   the menu row "Extern" turns the element grey and back
//   stencils/architecture/boundary   a container dropped into a system boundary joins it, the
//                       boundary grows round it; its name sits at the bottom left
//   stencils/architecture/relationship   a relationship glued to two elements: both ends glued,
//                       dashed, an arrowhead at the end only
//   stencils/architecture/k8s/icons   every Kubernetes icon in the aspect of its drawing (18.035 x
//                       17.500), only evenly scalable, no design changes it (LockThemeEffects, no
//                       shadow), its name under it, four connection points
//   stencils/architecture/k8s/notice   the Kubernetes stencil's attribution in notice: and the
//                       document property Kommentare; none for C4
//   stencils/architecture/k8s/frames   a pod dropped into a namespace frame in a cluster frame joins
//                       the namespace; the name at the top
//
//   diagramiotest --write-jd34a-probe DIR   probeblatt-jd34a.png (and .vsdx): every C4 element, a
//                       small system context and a container diagram; control points as yellow
//                       diamonds, connection points as blue dots; -zeileN.png enlarged, -kontur.png
//                       and -kontrast.png in the other designs; (page 2) probeblatt-jd34a-k8s.png:
//                       every Kubernetes icon and a small cluster
//   diagramiotest --write-jd34a-gegenprobe DIR   the files of the Visio counter-check

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::design::apply::{self as design_apply, Scope};
use diagram_core::design::catalog;
use diagram_core::formula::Engine;
use diagram_core::glue::{self, Target};
use diagram_core::instance::{self, MasterTexts};
use diagram_core::render::Options;
use diagram_core::{field, ops, structure, CellAddr, Document, Owner, PageRef, RowKey, SecKey, ShapeRef, SheetRef, Transaction, Value};
use diagram_io::stencil;
use diagram_io::vsdx::Measure;
use diagram_view::export::raster;
use diagram_view::PageView;

use crate::stencil_business::paint as paint_marker;
use crate::stencil_software::{link, metrics_engine};
use crate::stencil_structs::{none, put};
use crate::templates::files_of;
use crate::{out, H};

const MM: f64 = 1.0 / 25.4;

/// the stencils of JD34a (folder names)
pub(crate) const FOLDERS: [&str; 2] = ["c4", "kubernetes"];

fn built(folder: &'static str) -> Result<Document, String> {
    stencil::build(&files_of("stencils", folder), Measure::Metric).map(|b| b.doc).map_err(|e| format!("stencils/{folder}/{e}"))
}

fn all_built() -> Vec<(&'static str, Document)> {
    let mut v = Vec::new();
    for f in FOLDERS {
        match built(f) {
            Ok(d) => v.push((f, d)),
            Err(e) if e.contains("stencil.txt fehlt") => {}
            Err(e) => out(&format!("error: {e}\n")),
        }
    }
    v
}

fn find<'d>(docs: &'d [(&str, Document)], f: &str) -> Option<&'d Document> {
    docs.iter().find(|(n, _)| *n == f).map(|(_, d)| d)
}

fn kids(doc: &Document, s: ShapeRef) -> Vec<ShapeRef> {
    let mut out = Vec::new();
    let mut stack = alloc::vec![s];
    while let Some(c) = stack.pop() {
        if let Some(sh) = doc.shape(c) {
            for k in sh.children() {
                out.push(k);
                stack.push(k);
            }
        }
    }
    out
}

fn recalc_shape(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef) {
    let sheets: Vec<SheetRef> = core::iter::once(s).chain(kids(tx.doc(), s)).map(SheetRef::Shape).collect();
    let _ = eng.recalc(tx, &sheets);
}

fn num(doc: &Document, s: ShapeRef, n: &str) -> f64 {
    crate::stencils::cell(doc, SheetRef::Shape(s), None, None, n).and_then(|c| c.value.num()).unwrap_or(f64::NAN)
}

// a colour cell of a shape (a single cell, or a cell of row 0 of a section) as r, g, b
fn colour(doc: &Document, s: ShapeRef, sec: Option<&str>, n: &str) -> Option<(u8, u8, u8)> {
    let c = match sec {
        None => crate::stencils::cell(doc, SheetRef::Shape(s), None, None, n)?,
        Some(sec) => crate::stencils::cell(doc, SheetRef::Shape(s), Some((sec, 0)), Some(RowKey::Index(0)), n)?,
    };
    let Value::Text(t) = c.value else { return None };
    let t = doc.str(t);
    let h = t.strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some((p(0)?, p(2)?, p(4)?))
}

fn luma(c: (u8, u8, u8)) -> f64 {
    0.2126 * c.0 as f64 + 0.7152 * c.1 as f64 + 0.0722 * c.2 as f64
}

// a drawing with an instance of folder/nu at (100, 100) mm, computed
fn one(docs: &[(&str, Document)], folder: &str, nu: &str) -> Option<(Document, PageRef, ShapeRef)> {
    let src = find(docs, folder)?;
    let m = src.masters().find(|&m| MasterTexts::of(src, m).name_u == nu)?;
    let (mut doc, page) = crate::stencil_structs::sheet_doc(300.0, 200.0)?;
    let s = {
        let mut tx = doc.transaction("drop");
        let local = instance::import_master(&mut tx, src, m).ok()?;
        let s = instance::place(&mut tx, page, local, 100.0 * MM, 100.0 * MM, 0).ok()?;
        let mut eng = Engine::new();
        recalc_shape(&mut tx, &mut eng, s);
        let _ = tx.commit();
        s
    };
    Some((doc, page, s))
}

fn run_action(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, row: &str) -> bool {
    let a = CellAddr::row(SecKey::one(tx.intern("Actions")), RowKey::Named(tx.intern(row)), tx.intern("Action"));
    let ok = eng.run_action(tx, SheetRef::Shape(s), &a).is_ok();
    recalc_shape(tx, eng, s);
    ok
}

/// the group "stencils/architecture"
pub fn run(h: &mut H) {
    let mut docs: Vec<(&'static str, Document)> = Vec::new();
    for folder in FOLDERS {
        for m in [Measure::Metric, Measure::Us] {
            let tag = format!("stencils/architecture/{folder}/{}", if m == Measure::Us { "us" } else { "metric" });
            let bytes = match stencil::build_vssx(&files_of("stencils", folder), m) {
                Ok((_, b)) => b,
                Err(e) => {
                    h.check(&tag, false, format!("{e}"));
                    continue;
                }
            };
            let Some(doc) = crate::stencils::read_back(h, &format!("{tag}/roundtrip"), &bytes) else { continue };
            let n = doc.masters().count();
            let five = doc.masters().all(|mr| {
                let t = MasterTexts::of(&doc, mr);
                t.names.iter().chain(t.prompts.iter()).all(|x| !x.is_empty())
            });
            let st = diagram_core::instance::StencilTexts::of(&doc);
            h.check(&format!("{tag}/masters"), n > 0 && five && st.category == "software" && st.names.iter().all(|x| !x.is_empty()), format!("{n} masters, five languages {five}, category {}", st.category));
            let (cells, written, bad) = crate::stencil_shapes::engine_state(&doc);
            h.check(&format!("{tag}/engine"), bad.is_empty() && written == 0, format!("{cells} formula cells, {written} changed, kept {bad:?}"));
            if m == Measure::Metric {
                docs.push((folder, doc));
            }
        }
    }
    if docs.len() != FOLDERS.len() {
        return;
    }
    drop_all(h, &docs);
    notices(h);
    levels(h, &docs);
    unthemed(h, &docs);
    external(h, &docs);
    boundary(h, &docs);
    relationship(h, &docs);
    k8s_icons(h, &docs);
    k8s_frames(h, &docs);
}

// (JD32's notice:) the Kubernetes stencil carries its attribution (document property Kommentare,
// Datei › Info), C4 (own drawings) none
fn notices(h: &mut H) {
    let n = |f: &'static str| stencil::build(&files_of("stencils", f), Measure::Metric).ok().map(|b| (b.notice.clone(), diagram_io::props::read(&b.doc).description));
    let (k8s, c4) = (n("kubernetes"), n("c4"));
    let ok = matches!(&k8s, Some((Some(t), d)) if t.contains("The Kubernetes Authors") && t.contains("Apache-2.0") && d == t)
        && matches!(&c4, Some((None, _)));
    h.check("stencils/architecture/k8s/notice", ok, format!("kubernetes {k8s:?}, c4 {c4:?}"));
}

// every Kubernetes icon: the aspect of its drawing, LockAspect and the design locks, the name under
// it, four points
fn k8s_icons(h: &mut H, docs: &[(&str, Document)]) {
    let Some(src) = find(docs, "kubernetes") else { return };
    let (mut n, mut bad) = (0, Vec::new());
    for m in src.masters() {
        let nu = MasterTexts::of(src, m).name_u;
        let Some(s) = src.master(m).and_then(|x| x.master_shape()).map(|slot| ShapeRef { owner: Owner::Master(m), slot }) else { continue };
        if structure::kind(src, s).is_some() {
            continue;
        }
        n += 1;
        let (w, hh) = (num(src, s, "Width"), num(src, s, "Height"));
        let aspect = (w / hh - 18.035334 / 17.500378).abs() < 1e-3;
        // (JD32's mechanism) no design changes the icon, no shadow from a style
        let lock = num(src, s, "LockAspect") == 1.0 && num(src, s, "LockThemeEffects") == 1.0 && num(src, s, "ShdwPattern") == 0.0;
        let below = num(src, s, "TxtPinY") == 0.0 && num(src, s, "TxtLocPinY") > 0.0;
        let points = glue::connection_points(src, s).len() == 4;
        if !(aspect && lock && below && points) {
            bad.push(format!("{nu}: aspect {aspect}, LockAspect, LockThemeEffects and no shadow {lock}, text below {below}, four points {points}"));
        }
    }
    h.check("stencils/architecture/k8s/icons", n >= 40 && bad.is_empty(), format!("{n} icons, {bad:?}"));
}

// a pod dropped into a namespace frame inside a cluster frame joins the namespace and the cluster
// (every container round it whose categories fit, as in Visio, JD10); the namespace's name at the top
fn k8s_frames(h: &mut H, docs: &[(&str, Document)]) {
    let Some(src) = find(docs, "kubernetes") else { return };
    let Some((mut doc, page)) = crate::stencil_structs::sheet_doc(300.0, 200.0) else { return };
    let mut tx = doc.transaction("frames");
    let mut eng = metrics_engine();
    let Some(c) = put(&mut tx, src, page, "Cluster frame", (120.0, 100.0), (200.0, 150.0), None, &none) else { return };
    recalc_shape(&mut tx, &mut eng, c);
    let Some(ns) = put(&mut tx, src, page, "Namespace frame", (110.0, 95.0), (120.0, 90.0), None, &none) else { return };
    recalc_shape(&mut tx, &mut eng, ns);
    let _ = structure::settle(&mut tx, &mut eng, Owner::Page(page), &[ns], true);
    let Some(pod) = put(&mut tx, src, page, "Pod", (110.0, 90.0), (0.0, 0.0), None, &none) else { return };
    recalc_shape(&mut tx, &mut eng, pod);
    let _ = structure::settle(&mut tx, &mut eng, Owner::Page(page), &[pod], true);
    let _ = tx.commit();
    let (in_ns, in_c) = (structure::members(&doc, ns), structure::members(&doc, c));
    let (ty, th, hh) = (num(&doc, ns, "TxtPinY"), num(&doc, ns, "TxtHeight"), num(&doc, ns, "Height"));
    let top = (ty + th * 0.5 - hh).abs() < 1e-6;
    h.check("stencils/architecture/k8s/frames", in_ns == alloc::vec![pod] && in_c.contains(&ns) && in_c.contains(&pod) && top, format!("namespace holds {in_ns:?}, cluster holds {in_c:?}, name at the top {top}"));
}

// every master dropped in French and recalculated: no error values, nothing kept
fn drop_all(h: &mut H, docs: &[(&str, Document)]) {
    let Some((mut doc, page)) = crate::stencil_structs::sheet_doc(600.0, 400.0) else { return };
    let fr = instance::lang_index("fr").unwrap_or(4);
    let mut tx = doc.transaction("drop");
    let mut eng = Engine::new();
    let (mut placed, mut kept, mut fail) = (0usize, 0usize, String::new());
    for (k, (_, src)) in docs.iter().enumerate() {
        for (i, m) in src.masters().enumerate() {
            let nu = MasterTexts::of(src, m).name_u;
            match instance::import_master(&mut tx, src, m).and_then(|local| instance::place(&mut tx, page, local, 1.0 + 2.5 * (i % 8) as f64, 1.0 + 3.5 * (k * 4 + i / 8) as f64, fr)) {
                Ok(s) => {
                    let sheets: Vec<SheetRef> = core::iter::once(s).chain(kids(tx.doc(), s)).map(SheetRef::Shape).collect();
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
    h.check("stencils/architecture/drop", fail.is_empty() && placed == want && kept == 0 && bad.is_empty(), format!("{placed} instances of {want}, recalc kept {kept}, errors {bad:?}{fail}"));
}

// the C4 levels: person darker than software system darker than container darker than component;
// the text light on the first three, dark on the component
fn levels(h: &mut H, docs: &[(&str, Document)]) {
    let mut seen = Vec::new();
    for nu in ["Person", "Software system", "Container", "Component"] {
        let Some((doc, _, s)) = one(docs, "c4", nu) else {
            h.check("stencils/architecture/levels", false, format!("no master {nu}"));
            return;
        };
        let fill = colour(&doc, s, None, "FillForegnd");
        let text = colour(&doc, s, Some("Character"), "Color");
        seen.push((nu, fill, text));
    }
    let l: Vec<f64> = seen.iter().map(|(_, f, _)| f.map_or(f64::NAN, luma)).collect();
    let darker = l.windows(2).all(|w| w[0] < w[1]);
    let text_ok = seen.iter().all(|(nu, f, t)| match (f, t) {
        (Some(f), Some(t)) => {
            let light_fill = *nu == "Component";
            if light_fill { luma(*t) < luma(*f) - 80.0 } else { luma(*t) > luma(*f) + 80.0 }
        }
        _ => false,
    });
    h.check("stencils/architecture/levels", darker && text_ok, format!("{seen:?}"));
}

// without a theme (the master in the stencil, which its icon shows; a page without a design) the
// elements take NetLab's blue and, external, its slate instead of the colours of "No Theme"
fn unthemed(h: &mut H, docs: &[(&str, Document)]) {
    let Some(src) = find(docs, "c4") else { return };
    let mut seen = Vec::new();
    for nu in ["Person", "Software system", "Container", "Component", "External software system"] {
        let Some(m) = src.masters().find(|&m| MasterTexts::of(src, m).name_u == nu) else { continue };
        let Some(s) = src.master(m).and_then(|x| x.master_shape()).map(|slot| ShapeRef { owner: Owner::Master(m), slot }) else { continue };
        seen.push((nu, colour(src, s, None, "FillForegnd")));
    }
    let ok = seen.len() == 5
        && seen.iter().all(|(nu, c)| match c {
            Some((r, g, b)) if nu.starts_with("External") => (*r as i32 - *b as i32).abs() < 30 && (*g as i32 - *b as i32).abs() < 30,
            Some((r, _, b)) => b > r,
            None => false,
        });
    h.check("stencils/architecture/unthemed", ok, format!("{seen:?}"));
}

// "Extern" turns an element grey (variant colour 7) and back
fn external(h: &mut H, docs: &[(&str, Document)]) {
    let Some(src) = find(docs, "c4") else { return };
    let mut n = 0;
    for m in src.masters() {
        let nu = MasterTexts::of(src, m).name_u;
        let Some((mut doc, _, s)) = one(docs, "c4", &nu) else { continue };
        let Some(sec) = doc.sym("Actions") else { continue };
        let Some(r) = doc.sym("External") else { continue };
        if !doc.has_row(SheetRef::Shape(s), SecKey::one(sec), RowKey::Named(r)) {
            continue;
        }
        n += 1;
        let before = colour(&doc, s, None, "FillForegnd");
        let ext0 = num(&doc, s, "QuickStyleFillColor");
        let mut tx = doc.transaction("extern");
        let mut eng = Engine::new();
        let a = run_action(&mut tx, &mut eng, s, "External");
        let _ = tx.commit();
        let mid = colour(&doc, s, None, "FillForegnd");
        let ext1 = num(&doc, s, "QuickStyleFillColor");
        let mut tx = doc.transaction("extern");
        let b = run_action(&mut tx, &mut eng, s, "External");
        let _ = tx.commit();
        let after = colour(&doc, s, None, "FillForegnd");
        let (_, _, bad) = crate::stencil_shapes::engine_state(&doc);
        let ok = a && b && bad.is_empty() && before.is_some() && before != mid && before == after && (ext0 == 100.0) != (ext1 == 100.0) && (ext0 == 106.0 || ext1 == 106.0);
        h.check(&format!("stencils/architecture/external/{nu}"), ok, format!("ran {a} {b}, fill {before:?} -> {mid:?} -> {after:?}, QuickStyleFillColor {ext0} -> {ext1}, errors {bad:?}"));
    }
    h.check("stencils/architecture/external", n >= 8, format!("{n} elements with the menu row"));
}

// a container dropped into a system boundary joins it; moved partly out it stays a member and the
// boundary grows round it (JD10); the name at the bottom
fn boundary(h: &mut H, docs: &[(&str, Document)]) {
    let Some(src) = find(docs, "c4") else { return };
    let Some((mut doc, page)) = crate::stencil_structs::sheet_doc(300.0, 200.0) else { return };
    let mut tx = doc.transaction("boundary");
    let mut eng = metrics_engine();
    let Some(b) = put(&mut tx, src, page, "Software system boundary", (100.0, 100.0), (0.0, 0.0), None, &none) else { return };
    recalc_shape(&mut tx, &mut eng, b);
    let Some(c) = put(&mut tx, src, page, "Container", (100.0, 110.0), (0.0, 0.0), None, &none) else { return };
    recalc_shape(&mut tx, &mut eng, c);
    let _ = structure::settle(&mut tx, &mut eng, Owner::Page(page), &[c], true);
    let joined = structure::members(tx.doc(), b) == alloc::vec![c];
    let before = structure::shape_box(tx.doc(), b);
    // 50 mm to the right: over the right edge
    let _ = ops::move_shapes(&mut tx, &mut eng, &[c], [50.0 * MM, 0.0]);
    let _ = structure::settle(&mut tx, &mut eng, Owner::Page(page), &[c], true);
    recalc_shape(&mut tx, &mut eng, b);
    let _ = tx.commit();
    let members = structure::members(&doc, b);
    let (bb, cb) = (structure::shape_box(&doc, b), structure::shape_box(&doc, c));
    let round = bb[0] < cb[0] && bb[2] > cb[2] && bb[1] < cb[1] && bb[3] > cb[3] && bb[2] > before[2];
    let (ty, th) = (num(&doc, b, "TxtPinY"), num(&doc, b, "TxtHeight"));
    let bottom = (ty - th * 0.5).abs() < 1e-6;
    h.check("stencils/architecture/boundary", joined && members == alloc::vec![c] && round && bottom, format!("joined {joined}, members {members:?}, boundary {before:?} -> {bb:?} round the container {cb:?}: {round}, text at the bottom {bottom}"));
}

// a relationship glued to two elements: both ends glued, dashed, an arrowhead at the end
fn relationship(h: &mut H, docs: &[(&str, Document)]) {
    let Some(src) = find(docs, "c4") else { return };
    let Some((mut doc, page)) = crate::stencil_structs::sheet_doc(300.0, 200.0) else { return };
    let mut tx = doc.transaction("relationship");
    let mut eng = metrics_engine();
    let a = put(&mut tx, src, page, "Person", (50.0, 120.0), (0.0, 0.0), None, &none);
    let b = put(&mut tx, src, page, "Software system", (150.0, 60.0), (0.0, 0.0), None, &none);
    let (Some(a), Some(b)) = (a, b) else { return };
    recalc_shape(&mut tx, &mut eng, a);
    recalc_shape(&mut tx, &mut eng, b);
    let r = link(&mut tx, &mut eng, src, page, "Relationship", a, b, None);
    let _ = tx.commit();
    let Some(r) = r else {
        h.check("stencils/architecture/relationship", false, String::from("no relationship"));
        return;
    };
    let g = glue::glued(&doc, r);
    let both = matches!(g[0], Target::Shape(s) if s == a) && matches!(g[1], Target::Shape(s) if s == b);
    let look = (num(&doc, r, "LinePattern"), num(&doc, r, "BeginArrow"), num(&doc, r, "EndArrow"));
    h.check("stencils/architecture/relationship", both && look == (2.0, 0.0, 13.0), format!("glued {g:?}, pattern and line ends {look:?}"));
}

// ---------------------------------------------------------------- the probe sheet

const PW: f64 = 420.0;
const PH: f64 = 340.0;

// a text with run marks ("Name\n{cp 1}[Type]\nDescription")
fn marked(tx: &mut Transaction, s: ShapeRef, t: &str) {
    let _ = tx.set_text(s, Some(field::marked(t)));
}

/// the probe sheet as a drawing: the page and the shapes to mark
fn probe_doc() -> Option<(Document, PageRef, Vec<ShapeRef>)> {
    let docs = all_built();
    let c4 = find(&docs, "c4")?;
    let st = crate::stencil_business::built("standard").ok()?;
    let (mut doc, page) = crate::stencil_structs::sheet_doc(PW, PH)?;
    let mut marked_shapes: Vec<ShapeRef> = Vec::new();
    let mut tx = doc.transaction("probe");
    let mut eng = metrics_engine();
    let eng = &mut eng;
    let label = |tx: &mut Transaction, x: f64, y: f64, w: f64, t: &str| {
        put(tx, &st, page, "Text box", (x, y), (w, 5.0), Some(t), &crate::stencil_business::centred);
    };
    let title = |tx: &mut Transaction, x: f64, y: f64, t: &str| {
        put(tx, &st, page, "Text box", (x + 100.0, y), (200.0, 6.0), Some(t), &none);
    };
    put(&mut tx, &st, page, "Text box", (210.0, PH - 8.0), (400.0, 8.0), Some("JD34a Probeblatt: C4-Modell im NetLab-Stil (Design NetLab) – gelbe Raute = Steuerpunkt, blauer Punkt = Verbindungspunkt"), &none);
    let mut m = |s: Option<ShapeRef>| -> Option<ShapeRef> {
        marked_shapes.extend(s);
        s
    };

    // ---- every element: (NameU, menu rows, text, caption)
    title(&mut tx, 10.0, PH - 18.0, "C4-Elemente: die Ebenen von dunkel (Person) bis hell (Komponente); extern grau (Kontextmenü „Extern“)");
    let row1: [(&str, &[&str], &str, &str); 7] = [
        ("Person", &[], "", "Person"),
        ("External person", &[], "", "Externe Person"),
        ("Software system", &[], "", "Softwaresystem"),
        ("External software system", &[], "", "Externes Softwaresystem"),
        ("Container", &[], "", "Container"),
        ("Container", &["External"], "", "Container, Extern"),
        ("Component", &[], "", "Komponente"),
    ];
    for (k, (nu, rows, text, cap)) in row1.iter().enumerate() {
        let x = 35.0 + 58.0 * k as f64;
        let Some(s) = m(put(&mut tx, c4, page, nu, (x, 290.0), (0.0, 0.0), None, &none)) else {
            out(&format!("error: no master {nu}\n"));
            continue;
        };
        if !text.is_empty() {
            marked(&mut tx, s, text);
        }
        recalc_shape(&mut tx, eng, s);
        for r in rows.iter() {
            run_action(&mut tx, eng, s, r);
        }
        label(&mut tx, x, 258.0, 56.0, cap);
    }
    let row2: [(&str, &str); 6] = [
        ("Database container", "Container: Datenbank"),
        ("Queue container", "Container: Warteschlange"),
        ("Web browser container", "Container: Webbrowser"),
        ("Mobile app container", "Container: Mobile App"),
        ("Relationship", "Beziehung"),
        ("Diagram title", "Diagrammtitel"),
    ];
    for (k, (nu, cap)) in row2.iter().enumerate() {
        let x = 35.0 + 58.0 * k as f64;
        let s = if *nu == "Relationship" {
            crate::stencil_business::put_1d(&mut tx, c4, page, nu, (x - 22.0, 215.0), (x + 22.0, 235.0))
        } else if *nu == "Diagram title" {
            put(&mut tx, c4, page, nu, (x + 35.0, 225.0), (0.0, 0.0), None, &none)
        } else {
            put(&mut tx, c4, page, nu, (x, 225.0), (0.0, 0.0), None, &none)
        };
        let Some(s) = m(s) else {
            out(&format!("error: no master {nu}\n"));
            continue;
        };
        recalc_shape(&mut tx, eng, s);
        label(&mut tx, x, 192.0, 56.0, cap);
    }

    // ---- a system context diagram (left)
    title(&mut tx, 10.0, 183.0, "Systemkontext: Unternehmensgrenze, Personen, Systeme, Beziehungen (an den Elementen geklebt)");
    let dt = m(put(&mut tx, c4, page, "Diagram title", (70.0, 170.0), (0.0, 0.0), None, &none));
    if let Some(s) = dt {
        marked(&mut tx, s, "[Systemkontext] Onlinebanking\n{cp 1}Wer das Onlinebanking nutzt und womit es spricht");
    }
    let ent = m(put(&mut tx, c4, page, "Enterprise boundary", (139.0, 81.0), (138.0, 148.0), None, &none));
    if let Some(s) = ent {
        marked(&mut tx, s, "Musterbank AG\n{cp 1}[Unternehmen]");
        recalc_shape(&mut tx, eng, s);
    }
    let cust = put(&mut tx, c4, page, "Person", (35.0, 125.0), (0.0, 0.0), None, &none);
    let staff = put(&mut tx, c4, page, "Person", (180.0, 125.0), (0.0, 0.0), None, &none);
    let sys = put(&mut tx, c4, page, "Software system", (110.0, 120.0), (0.0, 0.0), None, &none);
    let core_sys = put(&mut tx, c4, page, "External software system", (175.0, 45.0), (0.0, 0.0), None, &none);
    let mail = put(&mut tx, c4, page, "External software system", (110.0, 45.0), (0.0, 0.0), None, &none);
    for (s, t) in [
        (cust, "Bankkunde\n{cp 1}[Person]\nPrivatkunde mit Girokonto"),
        (staff, "Kundenberater\n{cp 1}[Person]\nBetreut die Kunden"),
        (sys, "Onlinebanking\n{cp 1}[Softwaresystem]\nKonten ansehen, Überweisungen"),
        (core_sys, "Kernbankensystem\n{cp 1}[Softwaresystem]\nKonten, Buchungen"),
        (mail, "E-Mail-System\n{cp 1}[Softwaresystem]\nVersendet Nachrichten"),
    ] {
        if let Some(s) = s {
            marked(&mut tx, s, t);
        }
    }
    for s in [cust, staff, sys, core_sys, mail] {
        let s = m(s);
        if let Some(s) = s {
            recalc_shape(&mut tx, eng, s);
            let _ = structure::settle(&mut tx, eng, Owner::Page(page), &[s], true);
        }
    }
    for (a, b, t) in [
        (cust, sys, "Sieht Konten an, überweist\n{cp 1}[HTTPS]"),
        (staff, sys, "Hilft Kunden\n{cp 1}[HTTPS]"),
        (sys, core_sys, "Liest und bucht\n{cp 1}[REST/JSON]"),
        (sys, mail, "Sendet Nachrichten\n{cp 1}[SMTP]"),
        (mail, cust, "Schickt E-Mails an"),
    ] {
        if let (Some(a), Some(b)) = (a, b) {
            if let Some(r) = m(link(&mut tx, eng, c4, page, "Relationship", a, b, None)) {
                marked(&mut tx, r, t);
                recalc_shape(&mut tx, eng, r);
            }
        }
    }

    // ---- a container diagram (right)
    title(&mut tx, 220.0, 183.0, "Container: Systemgrenze mit Webbrowser, Mobile App, API, Datenbank und Warteschlange");
    let sb = m(put(&mut tx, c4, page, "Software system boundary", (341.5, 88.5), (147.0, 163.0), None, &none));
    if let Some(s) = sb {
        marked(&mut tx, s, "Onlinebanking\n{cp 1}[Softwaresystem]");
        recalc_shape(&mut tx, eng, s);
    }
    let user = put(&mut tx, c4, page, "Person", (235.0, 135.0), (0.0, 0.0), None, &none);
    let web = put(&mut tx, c4, page, "Web browser container", (300.0, 140.0), (0.0, 0.0), None, &none);
    let app = put(&mut tx, c4, page, "Mobile app container", (385.0, 135.0), (0.0, 0.0), None, &none);
    let api = put(&mut tx, c4, page, "Container", (340.0, 90.0), (0.0, 0.0), None, &none);
    let db = put(&mut tx, c4, page, "Database container", (380.0, 40.0), (0.0, 0.0), None, &none);
    let q = put(&mut tx, c4, page, "Queue container", (300.0, 40.0), (0.0, 0.0), None, &none);
    for (s, t) in [
        (user, "Bankkunde\n{cp 1}[Person]"),
        (web, "Web-App\n{cp 1}[Container: TypeScript]\nOberfläche im Browser"),
        (app, "Banking-App\n{cp 1}[Container: Kotlin]\nFür Android"),
        (api, "API-Anwendung\n{cp 1}[Container: Rust]\nJSON über HTTPS"),
        (db, "Datenbank\n{cp 1}[Container: PostgreSQL]\nNutzer, Sitzungen"),
        (q, "Ereignisse\n{cp 1}[Container: Kafka]"),
    ] {
        if let Some(s) = s {
            marked(&mut tx, s, t);
        }
    }
    for s in [user, web, app, api, db, q] {
        if let Some(s) = m(s) {
            recalc_shape(&mut tx, eng, s);
            let _ = structure::settle(&mut tx, eng, Owner::Page(page), &[s], true);
        }
    }
    for (a, b, t) in [
        (user, web, "Nutzt\n{cp 1}[HTTPS]"),
        (web, api, "Ruft auf\n{cp 1}[JSON/HTTPS]"),
        (app, api, "Ruft auf\n{cp 1}[JSON/HTTPS]"),
        (api, db, "Liest, schreibt\n{cp 1}[SQL]"),
        (api, q, "Meldet\n{cp 1}[Kafka]"),
    ] {
        if let (Some(a), Some(b)) = (a, b) {
            if let Some(r) = m(link(&mut tx, eng, c4, page, "Relationship", a, b, None)) {
                marked(&mut tx, r, t);
                recalc_shape(&mut tx, eng, r);
            }
        }
    }

    let tops: Vec<ShapeRef> = tx.doc().top_shapes(Owner::Page(page)).collect();
    for s in tops {
        recalc_shape(&mut tx, eng, s);
    }
    // ---- page 2: Kubernetes
    if let Some(k8s) = find(&docs, "kubernetes") {
        let conn = crate::stencil_business::built("connectors").ok()?;
        if let Ok(p2) = tx.add_page_like(page, "Kubernetes", "Kubernetes", false, None) {
            k8s_page(&mut tx, eng, &st, k8s, &conn, p2, &mut marked_shapes);
            let tops: Vec<ShapeRef> = tx.doc().top_shapes(Owner::Page(p2)).collect();
            for s in tops {
                recalc_shape(&mut tx, eng, s);
            }
        }
    }
    let _ = tx.commit();
    Some((doc, page, marked_shapes))
}

// the second page of the probe sheet: every Kubernetes icon, the frames and a small cluster
fn k8s_page(tx: &mut Transaction, eng: &mut Engine, st: &Document, k8s: &Document, conn: &Document, page: PageRef, marked: &mut Vec<ShapeRef>) {
    put(tx, st, page, "Text box", (210.0, PH - 8.0), (400.0, 8.0), Some("JD34a Probeblatt 2: Kubernetes – offizielle Symbole (Apache-2.0), Rahmen als Container, Helm-Chart als eigene Zeichnung"), &none);
    put(tx, st, page, "Text box", (110.0, PH - 18.0), (200.0, 6.0), Some("Alle Symbole (15 mm breit, nur gleichmäßig skalierbar, Name darunter)"), &none);
    let icons: Vec<String> = k8s.masters().filter(|&m| !MasterTexts::of(k8s, m).name_u.ends_with(" frame")).map(|m| MasterTexts::of(k8s, m).name_u).collect();
    for (i, nu) in icons.iter().enumerate() {
        let (x, y) = (24.0 + 41.0 * (i % 10) as f64, PH - 40.0 - 32.0 * (i / 10) as f64);
        if let Some(s) = put(tx, k8s, page, nu, (x, y), (0.0, 0.0), None, &none) {
            recalc_shape(tx, eng, s);
            if i < 6 {
                marked.push(s);
            }
        }
    }
    // a small cluster: a namespace with the workload, a node with its agents, the control plane
    put(tx, st, page, "Text box", (110.0, 143.0), (200.0, 6.0), Some("Ein kleiner Cluster: Rahmen als Container, Verbinder an den Symbolen geklebt"), &none);
    let frame = |tx: &mut Transaction, eng: &mut Engine, nu: &str, at: (f64, f64), size: (f64, f64), text: &str| -> Option<ShapeRef> {
        let s = put(tx, k8s, page, nu, at, size, Some(text), &none)?;
        recalc_shape(tx, eng, s);
        let _ = structure::settle(tx, eng, Owner::Page(page), &[s], true);
        Some(s)
    };
    let cluster = frame(tx, eng, "Cluster frame", (230.0, 72.0), (370.0, 130.0), "Cluster: produktion");
    let ns = frame(tx, eng, "Namespace frame", (142.0, 66.0), (175.0, 110.0), "Namespace: shop");
    let node = frame(tx, eng, "Node frame", (330.0, 90.0), (150.0, 50.0), "Knoten: worker-1");
    marked.extend([cluster, ns, node].into_iter().flatten());
    let icon = |tx: &mut Transaction, eng: &mut Engine, nu: &str, at: (f64, f64), text: &str| -> Option<ShapeRef> {
        let s = put(tx, k8s, page, nu, at, (0.0, 0.0), if text.is_empty() { None } else { Some(text) }, &none)?;
        recalc_shape(tx, eng, s);
        let _ = structure::settle(tx, eng, Owner::Page(page), &[s], true);
        Some(s)
    };
    let user = icon(tx, eng, "User", (22.0, 100.0), "Kundin");
    let helm = icon(tx, eng, "Helm chart", (22.0, 66.0), "shop-chart");
    let ing = icon(tx, eng, "Ingress", (80.0, 100.0), "shop.example");
    let svc = icon(tx, eng, "Service", (130.0, 100.0), "shop");
    let pod1 = icon(tx, eng, "Pod", (195.0, 100.0), "shop-7d4f-a");
    let pod2 = icon(tx, eng, "Pod", (195.0, 66.0), "shop-7d4f-b");
    let dep = icon(tx, eng, "Deployment", (80.0, 66.0), "shop");
    let rs = icon(tx, eng, "ReplicaSet", (130.0, 66.0), "shop-7d4f");
    let cm = icon(tx, eng, "ConfigMap", (80.0, 32.0), "shop-config");
    let sec = icon(tx, eng, "Secret", (130.0, 32.0), "shop-db");
    let pvc = icon(tx, eng, "PersistentVolumeClaim", (195.0, 32.0), "daten");
    let pv = icon(tx, eng, "PersistentVolume", (260.0, 32.0), "pv-0042");
    let kubelet = icon(tx, eng, "kubelet", (285.0, 88.0), "");
    let proxy = icon(tx, eng, "kube-proxy", (330.0, 88.0), "");
    let nodei = icon(tx, eng, "Node", (375.0, 88.0), "worker-1");
    let api = icon(tx, eng, "kube-apiserver", (300.0, 32.0), "");
    let etcd = icon(tx, eng, "etcd", (345.0, 32.0), "");
    let sched = icon(tx, eng, "kube-scheduler", (390.0, 32.0), "");
    for s in [user, helm, ing, svc, pod1, pod2, dep, rs, cm, sec, pvc, pv, kubelet, proxy, nodei, api, etcd, sched].into_iter().flatten().take(4) {
        marked.push(s);
    }
    for (a, b) in [(user, ing), (ing, svc), (svc, pod1), (helm, dep), (dep, rs), (rs, pod2), (pvc, pv), (api, etcd)] {
        if let (Some(a), Some(b)) = (a, b) {
            if let Some(c) = link(tx, eng, conn, page, "Dynamic connector", a, b, None) {
                recalc_shape(tx, eng, c);
            }
        }
    }
}

// the page as PNG at `dpi`, computed with the fonts' metrics
fn render_page(doc: &mut Document, page: PageRef, path: &str, dpi: f64) -> bool {
    {
        let mut tx = doc.transaction("recalc");
        let sheets: Vec<SheetRef> = tx.doc().all_shapes(Owner::Page(page)).map(SheetRef::Shape).collect();
        let _ = metrics_engine().recalc(&mut tx, &sheets);
        let _ = tx.commit();
    }
    render_region(doc, page, path, dpi, None)
}

fn render_region(doc: &mut Document, page: PageRef, path: &str, dpi: f64, r: Option<[f64; 4]>) -> bool {
    let mut fonts = crate::render::fonts();
    let mut v = PageView::new(doc, page, &mut fonts, &Options::default());
    let ro = raster::RasterOptions { dpi, region: r.map(|r| r.map(|x| x * MM)), ..Default::default() };
    let Some(img) = raster::render(&mut v, &ro) else { return false };
    let ok = plat::write_file(path, &crate::render::png(&img));
    out(&format!("{} {path} ({} x {})\n", if ok { "wrote" } else { "error: cannot write" }, img.w, img.h));
    ok
}

// the parts of the sheet shown enlarged (mm, y up: x0, y0, x1, y1)
const REGIONS: [[f64; 4]; 4] = [[0.0, 252.0, 420.0, 328.0], [0.0, 186.0, 420.0, 256.0], [0.0, 0.0, 215.0, 188.0], [205.0, 0.0, 420.0, 188.0]];

/// diagramiotest --write-jd34a-probe DIR
pub fn previews(dir: &str) -> i32 {
    let Ok(st) = crate::stencil_business::built("standard") else { return 1 };
    let Some((mut doc, page, marked)) = probe_doc() else { return 1 };
    let ok_vsdx = crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd34a.vsdx"));
    let mut plain = doc.clone();
    let mut marks: Vec<([f64; 2], bool)> = Vec::new();
    for &s in &marked {
        marks.extend(ops::controls(&doc, s).into_iter().map(|c| (c.at, true)));
        marks.extend(glue::connection_points(&doc, s).into_iter().map(|p| (p.at, false)));
    }
    let mut tx = doc.transaction("markers");
    for (p, ctl) in marks {
        let (x, y) = (p[0] / MM, p[1] / MM);
        if ctl {
            put(&mut tx, &st, page, "Diamond", (x, y), (2.0, 2.0), None, &|tx, s| paint_marker(tx, s, "#FFD21F", Some("#6B5600")));
        } else {
            put(&mut tx, &st, page, "Ellipse", (x, y), (1.4, 1.4), None, &|tx, s| paint_marker(tx, s, "#2F7FD8", None));
        }
    }
    let _ = tx.commit();
    let mut ok = ok_vsdx && render_page(&mut doc, page, &format!("{dir}/probeblatt-jd34a.png"), 150.0);
    for (k, r) in REGIONS.iter().enumerate() {
        ok &= render_region(&mut doc, page, &format!("{dir}/probeblatt-jd34a-zeile{}.png", k + 1), 250.0, Some(*r));
    }
    ok &= render_page(&mut plain, page, &format!("{dir}/probeblatt-jd34a-ohne-marken.png"), 150.0);
    let p2 = plain.pages().nth(1);
    if let Some(p2) = p2 {
        ok &= render_page(&mut plain, p2, &format!("{dir}/probeblatt-jd34a-k8s.png"), 150.0);
        ok &= render_region(&mut plain, p2, &format!("{dir}/probeblatt-jd34a-k8s-zeile1.png"), 250.0, Some([0.0, 160.0, 420.0, 290.0]));
        ok &= render_region(&mut plain, p2, &format!("{dir}/probeblatt-jd34a-k8s-zeile2.png"), 250.0, Some([0.0, 0.0, 420.0, 170.0]));
    }
    for (id, file) in [(catalog::CONTOUR, "probeblatt-jd34a-kontur"), (catalog::CONTRAST, "probeblatt-jd34a-kontrast")] {
        let Some(d) = catalog::all().into_iter().find(|d| d.id == id) else { continue };
        let mut other = plain.clone();
        let mut tx = other.transaction("design");
        let mut eng = metrics_engine();
        if design_apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), Scope::All, 0).is_ok() {
            let _ = tx.commit();
            ok &= render_page(&mut other, page, &format!("{dir}/{file}.png"), 150.0);
            if let Some(p2) = p2 {
                ok &= render_page(&mut other, p2, &format!("{dir}/{file}-k8s.png"), 150.0);
            }
        }
    }
    if ok { 0 } else { 1 }
}

// ---------------------------------------------------------------- the Visio counter-check

/// diagramiotest --write-jd34a-gegenprobe DIR: schablonen/ (the stencils, metric and US),
/// JD34a-Probeblatt.vsdx and the same in the design Kontrast, each with a PNG
pub fn gegenprobe(dir: &str) -> i32 {
    let mut ok = true;
    let _ = plat::fs::mkdir_private(&format!("{dir}/schablonen"));
    for folder in FOLDERS {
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
    let Some((mut doc, page, _)) = probe_doc() else { return 1 };
    ok &= crate::stencil_business::save(&doc, &format!("{dir}/JD34a-Probeblatt.vsdx"));
    ok &= render_page(&mut doc, page, &format!("{dir}/JD34a-Probeblatt.png"), 110.0);
    let p2 = doc.pages().nth(1);
    if let Some(p2) = p2 {
        ok &= render_page(&mut doc, p2, &format!("{dir}/JD34a-Probeblatt-k8s.png"), 110.0);
    }
    if let Some(d) = catalog::all().into_iter().find(|d| d.id == catalog::CONTRAST) {
        let mut other = doc.clone();
        let mut tx = other.transaction("design");
        let mut eng = metrics_engine();
        if design_apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), Scope::All, 0).is_ok() {
            let _ = tx.commit();
            ok &= crate::stencil_business::save(&other, &format!("{dir}/JD34a-Probeblatt-Kontrast.vsdx"));
            ok &= render_page(&mut other, page, &format!("{dir}/JD34a-Probeblatt-Kontrast.png"), 110.0);
        }
    }
    // the templates of JD34a in both measures, blank and with their starters; a drawing made in
    // German from each starter (template::to_drawing) with a PNG beside it
    let _ = plat::fs::mkdir_private(&format!("{dir}/vorlagen"));
    for m in [Measure::Metric, Measure::Us] {
        let Ok(st) = crate::templates::stencils(m) else {
            out("error: the stencils do not build\n");
            return 1;
        };
        for (folder, r) in crate::templates::build_all(m, &st) {
            if !TEMPLATES.contains(&folder) {
                continue;
            }
            let Ok(forms) = r else {
                out(&format!("error: templates/{folder}\n"));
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
                let name = format!("JD34a-{folder}-{starter}");
                ok &= crate::stencil_business::save(&doc, &format!("{dir}/{name}.vsdx"));
                ok &= render_page(&mut doc, page, &format!("{dir}/{name}.png"), 110.0);
            }
        }
    }
    let docs = all_built();
    for (design, name) in [(None, "JD34a-Alle-Shapes"), (Some(catalog::CONTRAST), "JD34a-Alle-Shapes-Kontrast")] {
        let Some((mut doc, good)) = all_shapes_doc(&docs, design) else { return 1 };
        ok &= good;
        ok &= crate::stencil_business::save(&doc, &format!("{dir}/{name}.vsdx"));
        let pages: Vec<PageRef> = doc.pages().collect();
        for (k, &p) in pages.iter().enumerate() {
            if let Some((f, _)) = docs.get(k) {
                ok &= render_page(&mut doc, p, &format!("{dir}/{name}-{f}.png"), 110.0);
            }
        }
    }
    if ok { 0 } else { 1 }
}

/// the templates of JD34a (folder names)
const TEMPLATES: [&str; 2] = ["c4", "kubernetes"];

// every shown master of the stencils, a page per stencil (420 x 297 mm): C4 seven to a row 58 mm
// apart, Kubernetes ten icons to a row 41 mm apart and the frames below, each with its master text
fn all_shapes_doc(docs: &[(&str, Document)], design: Option<u32>) -> Option<(Document, bool)> {
    let mut ok = true;
    let (mut doc, first) = crate::stencil_structs::sheet_doc(420.0, 297.0)?;
    if let Some(id) = design {
        let d = catalog::all().into_iter().find(|d| d.id == id)?;
        let mut tx = doc.transaction("design");
        let mut eng = Engine::new();
        design_apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), Scope::All, 0).ok()?;
        let _ = tx.commit();
    }
    let mut tx = doc.transaction("Alle Shapes");
    let mut eng = metrics_engine();
    let mut page = first;
    for (k, (folder, src)) in docs.iter().enumerate() {
        let title = String::from(diagram_core::instance::StencilTexts::of(src).name(0));
        if k == 0 {
            let _ = tx.rename_page(page, &title, folder);
        } else {
            match tx.add_page_like(first, &title, folder, false, None) {
                Ok(p) => page = p,
                Err(_) => {
                    ok = false;
                    continue;
                }
            }
        }
        let mut frames = 0;
        for (i, m) in src.masters().enumerate() {
            let nu = MasterTexts::of(src, m).name_u;
            // C4: seven to a row; Kubernetes: ten icons to a row, the frames in a row of their own
            let (x, y) = if *folder != "kubernetes" {
                (35.0 + 58.0 * (i % 7) as f64, 260.0 - 70.0 * (i / 7) as f64)
            } else if nu.ends_with(" frame") {
                frames += 1;
                (75.0 + 135.0 * (frames - 1) as f64, 60.0)
            } else {
                let k = i - frames;
                (24.0 + 41.0 * (k % 10) as f64, 270.0 - 34.0 * (k / 10) as f64)
            };
            let s = if nu == "Relationship" {
                crate::stencil_business::put_1d(&mut tx, src, page, &nu, (x - 22.0, y - 10.0), (x + 22.0, y + 10.0))
            } else {
                put(&mut tx, src, page, &nu, (x, y), (0.0, 0.0), None, &none)
            };
            match s {
                Some(s) => recalc_shape(&mut tx, &mut eng, s),
                None => ok = false,
            }
        }
    }
    let _ = tx.commit();
    Some((doc, ok))
}


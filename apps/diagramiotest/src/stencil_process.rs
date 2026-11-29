// stencil_process -- (JD27) the process notations of apps/JFDiagrammer/stencils: bpmn (SH-015),
// epc (SH-036), departments, workflow_objects and workflow_steps (SH-009, SH-023, SH-025); own
// sources only (stencils/make_process.py, make_workflow.py)
//
//   diagramiotest --write-stencil-previews DIR   also probeblatt-jd27.png: the BPMN events, task
//                       types, activity kinds and gateways with their types set through their
//                       Actions rows (Engine::run_action, as the context menu does), a small
//                       BPMN process and an EPK chain glued together, the workflow symbols;
//                       probeblatt-jd27-zeile1.png .. -zeile7.png each row enlarged,
//                       probeblatt-jd27-kontur.png, -kontrast.png the sheet in two other designs
//   diagramiotest --write-jd27-previews DIR      the same alone, with <folder>-alle.png and
//                       <folder>-alle-kontrast.png of the five stencils
//   diagramiotest --write-jd27-gegenprobe DIR   the files of the Visio counter-check: schablonen/
//                       (the five stencils, both measures), vorlagen/ (bpmn, epc, workflow, blank and
//                       with starter), a drawing from each starter, JD27-Probeblatt, JD27-Alle-Shapes
//                       and JD27-Alle-Shapes-Kontrast (every master, a page per stencil) with PNGs
//
//   stencils/process/<folder>/<measure>   both measures build; write -> read -> write is the
//                       same; names, QuickInfos and keywords in five languages, the category;
//                       the engine keeps nothing
//   stencils/process/drop    every master dropped in French and recalculated: no error values
//   stencils/process/types   every type row of every master's Actions run as the context menu
//                       does: its row checked, the others of its list not; the markers shown
//                       (Ink's visible sections), the line ends of the flows; Disabled as BPMN
//                       2.0 says (start events cannot terminate, end events have no timer ...)
//   stencils/process/lang    a type chosen in German, the drawing read in English: the shape data
//                       shows the English entry (the formula INDEX(k, Format) follows the language)
//   stencils/process/contrast   in the design Kontrast (no shape lines) Ink takes Body's text colour
//                       and draws thick borders further in (User.Bare)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::design::apply::{self as design_apply, Scope};
use diagram_core::design::catalog;
use diagram_core::formula::Engine;
use diagram_core::glue::End;
use diagram_core::instance::{self, MasterTexts, StencilTexts};
use diagram_core::{CellAddr, Document, Owner, PageRef, RowKey, SecKey, ShapeRef, SheetRef, Transaction};
use diagram_io::stencil;
use diagram_io::vsdx::Measure;

use crate::stencil_business::{children, glue_to, put_1d, recalc_all, render_region, save};
use crate::stencil_structs::{none, put, render_page_at, sheet_doc};
use crate::templates::files_of;
use crate::{out, H};

const MM: f64 = 1.0 / 25.4;

// ---------------------------------------------------------------- the checks

/// the group "stencils/process" (with the group "stencils")
pub fn run(h: &mut H) {
    let mut metric: Vec<Document> = Vec::new();
    for folder in FOLDERS {
        for m in [Measure::Metric, Measure::Us] {
            let tag = format!("stencils/process/{folder}/{}", if m == Measure::Us { "us" } else { "metric" });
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
                t.names.iter().chain(t.prompts.iter()).chain(t.keywords.iter()).all(|x| !x.is_empty())
            });
            let st = StencilTexts::of(&doc);
            let cat_ok = st.category == if folder == "epc" { "business" } else { "flowchart" };
            h.check(&format!("{tag}/masters"), n > 0 && five && cat_ok && st.names.iter().all(|x| !x.is_empty()), format!("{n} masters, five languages {five}, category {}", st.category));
            let (cells, written, bad) = crate::stencil_shapes::engine_state(&doc);
            h.check(&format!("{tag}/engine"), bad.is_empty() && written == 0, format!("{cells} formula cells, {written} changed, kept {bad:?}"));
            if m == Measure::Metric {
                metric.push(doc);
            }
        }
    }
    if metric.len() != FOLDERS.len() {
        return;
    }
    drop_all(h, &metric);
    types(h, &metric);
    lang(h, &metric);
    contrast(h, &metric);
}

// every master dropped in French and recalculated: no error values, nothing kept
fn drop_all(h: &mut H, docs: &[Document]) {
    let Some((mut doc, page)) = sheet_doc(400.0, 400.0) else { return };
    let fr = instance::lang_index("fr").unwrap_or(4);
    let mut tx = doc.transaction("drop");
    let mut count = 0usize;
    let mut fail = String::new();
    let mut eng = Engine::new();
    let mut kept = 0usize;
    for (k, src) in docs.iter().enumerate() {
        for (i, m) in src.masters().enumerate() {
            let nu = MasterTexts::of(src, m).name_u;
            match instance::import_master(&mut tx, src, m).and_then(|local| instance::place(&mut tx, page, local, 1.0 + 0.3 * i as f64, 1.0 + 1.5 * k as f64, fr)) {
                Ok(s) => {
                    let sheets: Vec<SheetRef> = core::iter::once(s).chain(children(tx.doc(), s)).map(SheetRef::Shape).collect();
                    kept += eng.recalc(&mut tx, &sheets).map_or(usize::MAX / 2, |r| r.kept.len());
                    count += 1;
                }
                Err(e) => fail.push_str(&format!(" {nu}: {e:?}")),
            }
        }
    }
    let _ = tx.commit();
    let (_, _, bad) = crate::stencil_shapes::engine_state(&doc);
    let want: usize = docs.iter().map(|d| d.masters().count()).sum();
    h.check("stencils/process/drop", fail.is_empty() && count == want && kept == 0 && bad.is_empty(), format!("{count} instances of {want}, recalc kept {kept}, errors {bad:?}{fail}"));
}

// a drawing with an instance of folder/nu dropped in language `lang`
fn one(docs: &[Document], folder: &str, nu: &str, lang: usize) -> Option<(Document, ShapeRef)> {
    let k = FOLDERS.iter().position(|f| *f == folder)?;
    let src = &docs[k];
    let m = src.masters().find(|&m| MasterTexts::of(src, m).name_u == nu)?;
    let (mut doc, page) = sheet_doc(300.0, 200.0)?;
    let s = {
        let mut tx = doc.transaction("drop");
        let local = instance::import_master(&mut tx, src, m).ok()?;
        let s = instance::place(&mut tx, page, local, 100.0 * MM, 100.0 * MM, lang).ok()?;
        let sheets: Vec<SheetRef> = core::iter::once(s).chain(children(tx.doc(), s)).map(SheetRef::Shape).collect();
        let _ = Engine::new().recalc(&mut tx, &sheets);
        let _ = tx.commit();
        s
    };
    Some((doc, s))
}

fn num(doc: &Document, s: SheetRef, sec: Option<(&str, u32)>, row: Option<&str>, n: &str) -> f64 {
    let row = row.and_then(|r| crate::stencils::named(doc, r));
    crate::stencils::cell(doc, s, sec, row, n).and_then(|c| c.value.num()).unwrap_or(f64::NAN)
}

fn text(doc: &Document, s: SheetRef, sec: &str, row: &str, n: &str) -> String {
    let row = crate::stencils::named(doc, row);
    crate::stencils::cell(doc, s, Some((sec, 0)), row, n).and_then(|c| c.value.text()).map(|t| String::from(doc.str(t))).unwrap_or_default()
}

// the Geometry sections of the shape's last part (Ink) that are shown
fn ink_shown(doc: &Document, s: ShapeRef) -> usize {
    let Some(&ink) = children(doc, s).last() else { return 0 };
    let sheet = SheetRef::Shape(ink);
    doc.geometry(sheet).iter().filter(|sk| num(doc, sheet, Some(("Geometry", sk.index)), None, "NoShow") == 0.0).count()
}

// the Actions rows of a shape: (name, FlyoutChild, Checked, Disabled)
fn action_rows(doc: &Document, s: ShapeRef) -> Vec<(String, bool, bool, bool)> {
    let Some(sec) = doc.sym("Actions") else { return Vec::new() };
    let sheet = SheetRef::Shape(s);
    doc.section_rows(sheet, SecKey::one(sec))
        .into_iter()
        .filter_map(|r| match r.key() {
            RowKey::Named(n) => Some((String::from(doc.str(n)), r.flag("FlyoutChild"), r.flag("Checked"), r.flag("Disabled"))),
            RowKey::Index(_) => None,
        })
        .collect()
}

// every type row of every master with Actions, one drop per row
fn types(h: &mut H, docs: &[Document]) {
    // (folder, master, row, Ink sections shown after it, or None: not counted)
    let shown: &[(&str, &str, &str, usize)] = &[
        ("bpmn", "Start event", "Trig0", 0),
        ("bpmn", "Start event", "Trig2", 1),
        ("bpmn", "Start event", "Type1", 1),
        ("bpmn", "Intermediate event", "Trig0", 1),
        ("bpmn", "Intermediate event", "Type3", 1),
        ("bpmn", "End event", "Trig0", 1),
        ("bpmn", "End event", "Trig12", 2),
        ("bpmn", "Task", "Type0", 0),
        ("bpmn", "Task", "Type1", 2),
        ("bpmn", "Task", "Act1", 1),
        ("bpmn", "Task", "Act2", 1),
        ("bpmn", "Task", "Act3", 2),
        ("bpmn", "Task", "Loop2", 3),
        ("bpmn", "Gateway", "Type0", 0),
        ("bpmn", "Gateway", "Type2", 1),
        ("bpmn", "Gateway", "Type4", 1),
        ("bpmn", "Data object", "Kind2", 1),
        ("epc", "XOR connector", "Logic1", 1),
    ];
    let mut rows_run = 0usize;
    let mut bad: Vec<String> = Vec::new();
    for (k, folder) in FOLDERS.iter().enumerate() {
        let src = &docs[k];
        for m in src.masters() {
            let nu = MasterTexts::of(src, m).name_u;
            let Some((doc0, s0)) = one(docs, folder, &nu, 0) else {
                bad.push(format!("{nu}: no drop"));
                continue;
            };
            let rows = action_rows(&doc0, s0);
            // the rows of the lists: (row, the list's parent row)
            let mut parent = String::new();
            for (name, child, _, disabled) in &rows {
                if !child {
                    parent = name.clone();
                    continue;
                }
                if *disabled {
                    continue;
                }
                let mut doc = doc0.clone();
                let mut tx = doc.transaction("type");
                let mut eng = Engine::new();
                let ok = act(&mut tx, &mut eng, s0, name);
                let sheets: Vec<SheetRef> = core::iter::once(s0).chain(children(tx.doc(), s0)).map(SheetRef::Shape).collect();
                let _ = eng.recalc(&mut tx, &sheets);
                let _ = tx.commit();
                rows_run += 1;
                let after = action_rows(&doc, s0);
                // in its list: this row checked, the others not
                let mut list = false;
                let mut right = ok;
                for (n2, c2, checked, _) in &after {
                    if !c2 {
                        list = *n2 == parent;
                        continue;
                    }
                    if list && (*checked != (n2 == name)) {
                        right = false;
                    }
                }
                if !right {
                    bad.push(format!("{nu} {name}"));
                }
                if let Some(&(_, _, _, want)) = shown.iter().find(|x| x.0 == *folder && x.1 == nu && x.2 == name) {
                    let got = ink_shown(&doc, s0);
                    if got != want {
                        bad.push(format!("{nu} {name}: {got} markers shown, not {want}"));
                    }
                }
                // the flows' line ends
                let ends = |d: &Document| (num(d, SheetRef::Shape(s0), None, None, "BeginArrow"), num(d, SheetRef::Shape(s0), None, None, "EndArrow"));
                let want_ends = match (nu.as_str(), name.as_str()) {
                    ("Sequence flow", "Flow0") => Some((0.0, 13.0)),
                    ("Sequence flow", "Flow1") => Some((22.0, 13.0)),
                    ("Sequence flow", "Flow2") => Some((9.0, 13.0)),
                    ("Association", "Dir0") => Some((0.0, 0.0)),
                    ("Association", "Dir1") => Some((0.0, 1.0)),
                    ("Association", "Dir2") => Some((1.0, 1.0)),
                    _ => None,
                };
                if let Some(w) = want_ends {
                    if ends(&doc) != w {
                        bad.push(format!("{nu} {name}: line ends {:?}, not {w:?}", ends(&doc)));
                    }
                }
            }
        }
    }
    h.check("stencils/process/types", bad.is_empty() && rows_run > 60, format!("{rows_run} type rows run {bad:?}"));
    // Disabled as BPMN 2.0 says
    let disabled = |nu: &str, after: &[&str], row: &str| -> Option<bool> {
        let (mut doc, s) = one(docs, "bpmn", nu, 0)?;
        let mut tx = doc.transaction("type");
        let mut eng = Engine::new();
        for a in after {
            act(&mut tx, &mut eng, s, a);
        }
        let _ = tx.commit();
        action_rows(&doc, s).into_iter().find(|r| r.0 == row).map(|r| r.3)
    };
    let cases: [(&str, &[&str], &str, bool); 7] = [
        ("Start event", &[], "Trig12", true),
        ("Start event", &[], "Trig5", true),
        ("Start event", &[], "Trig1", false),
        ("End event", &[], "Trig2", true),
        ("End event", &[], "Trig12", false),
        ("Start event", &["Type5"], "Trig12", false),
        ("Task", &["Act1"], "Type", true),
    ];
    let got: Vec<(String, Option<bool>)> = cases.iter().map(|(nu, a, r, _)| (format!("{nu} {a:?} {r}"), disabled(nu, a, r))).collect();
    let ok = cases.iter().zip(&got).all(|(c, g)| g.1 == Some(c.3));
    h.check("stencils/process/types", ok, format!("Disabled: {got:?}"));
}

// a type chosen in German shows in English after the language changes the drop's texts
fn lang(h: &mut H, docs: &[Document]) {
    let en = instance::lang_index("en").unwrap_or(1);
    let Some((mut doc, s)) = one(docs, "bpmn", "Start event", en) else {
        h.check("stencils/process/lang", false, String::from("no drop"));
        return;
    };
    let mut tx = doc.transaction("type");
    let mut eng = Engine::new();
    act(&mut tx, &mut eng, s, "Trig2");
    let _ = tx.commit();
    let sheet = SheetRef::Shape(s);
    let got = text(&doc, sheet, "Property", "Trigger", "Value");
    let formula = doc.sym("Property").and_then(|p| {
        let a = CellAddr::row(SecKey::one(p), RowKey::Named(doc.sym("Trigger")?), doc.sym("Value")?);
        match doc.resolve(sheet, &a).formula() {
            diagram_core::Formula::Expr(f) => Some(String::from(doc.str(f))),
            _ => None,
        }
    });
    h.check("stencils/process/lang", got == "Timer" && formula.as_deref() == Some("INDEX(2,Prop.Trigger.Format)"), format!("dropped in English, Trig2: {got:?}, formula {formula:?}"));
}

// the design Kontrast: Ink in Body's text colour, thick borders further in
fn contrast(h: &mut H, docs: &[Document]) {
    let Some((mut doc, s)) = one(docs, "bpmn", "End event", 0) else { return };
    let Some(d) = catalog::all().into_iter().find(|d| d.id == catalog::CONTRAST) else { return };
    let mut tx = doc.transaction("design");
    let mut eng = Engine::new();
    let _ = design_apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), Scope::All, 0);
    let all: Vec<SheetRef> = core::iter::once(s).chain(children(tx.doc(), s)).map(SheetRef::Shape).collect();
    let _ = eng.recalc(&mut tx, &all);
    let _ = tx.commit();
    let kids = children(&doc, s);
    let (Some(&body), Some(&ink)) = (kids.first(), kids.last()) else { return };
    let bare = num(&doc, SheetRef::Shape(s), Some(("User", 0)), Some("Bare"), "Value");
    let as_text = |c: Option<diagram_core::Cell>| c.and_then(|c| c.value.text()).map(|t| String::from(doc.str(t))).unwrap_or_default();
    let body_text = as_text(doc.sym("Character").and_then(|ch| {
        let a = CellAddr::row(SecKey::one(ch), RowKey::Index(0), doc.sym("Color")?);
        let r = doc.resolve(SheetRef::Shape(body), &a);
        r.cached.or(r.cell).copied()
    }));
    let ink_line = as_text(crate::stencils::cell(&doc, SheetRef::Shape(ink), None, None, "LineColor"));
    // Kontrast writes white on its solid fills: Body's text colour, so Ink's too
    let white = rgb(&ink_line) == Some([255, 255, 255]);
    h.check("stencils/process/contrast", bare == 1.0 && white, format!("Kontrast: User.Bare {bare}, Ink line {ink_line} (Body text {body_text})"));
}

// "#RRGGBB" or "RGB(r,g,b)" (also with ";") -> the three components
fn rgb(t: &str) -> Option<[u8; 3]> {
    let t = t.trim();
    if let Some(h) = t.strip_prefix('#') {
        let v = u32::from_str_radix(h, 16).ok()?;
        return Some([(v >> 16) as u8, (v >> 8) as u8, v as u8]);
    }
    let inner = t.strip_prefix("RGB(").or_else(|| t.strip_prefix("rgb("))?.strip_suffix(')')?;
    let v: Vec<u8> = inner.split([',', ';']).filter_map(|x| x.trim().parse().ok()).collect();
    (v.len() == 3).then(|| [v[0], v[1], v[2]])
}

// ---------------------------------------------------------------- the probe sheet

/// the stencils of JD27 (folder names)
pub(crate) const FOLDERS: [&str; 5] = ["bpmn", "epc", "departments", "workflow_objects", "workflow_steps"];

/// stencil `folder` built (metric)
pub(crate) fn built(folder: &'static str) -> Result<Document, String> {
    stencil::build(&files_of("stencils", folder), Measure::Metric).map(|b| b.doc).map_err(|e| format!("stencils/{folder}/{e}"))
}

/// run the Actions row `row` of shape s (as a click on it in the context menu does)
pub(crate) fn act(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, row: &str) -> bool {
    let a = CellAddr::row(SecKey::one(tx.intern("Actions")), RowKey::Named(tx.intern(row)), tx.intern("Action"));
    eng.run_action(tx, SheetRef::Shape(s), &a).is_ok()
}

fn recalc_page(tx: &mut Transaction, eng: &mut Engine, page: PageRef) {
    let all: Vec<SheetRef> = tx.doc().all_shapes(Owner::Page(page)).map(SheetRef::Shape).collect();
    let _ = eng.recalc(tx, &all);
}

// the probe sheet's page and rows (mm)
const PW: f64 = 420.0;
const PH: f64 = 432.0;
const ROWS: [f64; 7] = [52.0, 44.0, 44.0, 46.0, 92.0, 84.0, 44.0];

fn row_top(r: usize) -> f64 {
    PH - 12.0 - ROWS[..r].iter().sum::<f64>()
}

fn all_built() -> Option<Vec<Document>> {
    let mut docs: Vec<Document> = Vec::new();
    for f in FOLDERS {
        match built(f) {
            Ok(d) => docs.push(d),
            Err(e) => {
                out(&format!("error: {e}\n"));
                return None;
            }
        }
    }
    Some(docs)
}

/// diagramiotest --write-stencil-previews DIR: probeblatt-jd27.png and its parts
pub fn previews(dir: &str) -> i32 {
    let Some((mut doc, page)) = probe_doc() else { return 1 };
    let mut ok = render_page_at(&mut doc, page, &format!("{dir}/probeblatt-jd27.png"), 150.0);
    // and the overviews of the five stencils (<folder>-alle.png, -alle-kontrast.png)
    for f in FOLDERS {
        ok &= crate::stencil_overview::write(dir, f);
    }
    for r in 0..ROWS.len() {
        let t = row_top(r) + 1.0;
        ok &= render_region(&mut doc, page, &format!("{dir}/probeblatt-jd27-zeile{}.png", r + 1), 250.0, [0.0, t - ROWS[r] - 1.0, PW, t]);
    }
    for (id, file) in [(catalog::CONTOUR, "probeblatt-jd27-kontur.png"), (catalog::CONTRAST, "probeblatt-jd27-kontrast.png")] {
        let Some(d) = catalog::all().into_iter().find(|d| d.id == id) else { continue };
        let mut other = doc.clone();
        let mut tx = other.transaction("design");
        let mut eng = Engine::new();
        if design_apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), Scope::All, 0).is_ok() {
            let _ = tx.commit();
            ok &= render_page_at(&mut other, page, &format!("{dir}/{file}"), 110.0);
        }
    }
    if ok { 0 } else { 1 }
}

/// diagramiotest --write-jd27-gegenprobe DIR: the stencils as .vssx (metric and US) in
/// schablonen/, the probe sheet as JD27-Probeblatt.vsdx and .png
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
    match probe_doc() {
        Some((mut doc, page)) => {
            recalc_all(&mut doc, page);
            ok &= save(&doc, &format!("{dir}/JD27-Probeblatt.vsdx"));
            ok &= render_page_at(&mut doc, page, &format!("{dir}/JD27-Probeblatt.png"), 150.0);
        }
        None => ok = false,
    }
    // the templates (both measures, blank and with their starter) and a drawing made with each
    let _ = plat::fs::mkdir_private(&format!("{dir}/vorlagen"));
    for m in [Measure::Metric, Measure::Us] {
        let Ok(st) = crate::templates::stencils(m) else {
            out("error: the stencils do not build\n");
            return 1;
        };
        for (folder, r) in crate::templates::build_all(m, &st) {
            if !matches!(folder, "bpmn" | "epc" | "workflow") {
                continue;
            }
            let Ok(forms) = r else {
                out(&format!("error: templates/{folder}\n"));
                ok = false;
                continue;
            };
            for (b, bytes) in forms {
                ok &= plat::write_file(&format!("{dir}/vorlagen/{}", b.vstx_name()), &bytes);
                if b.starter.is_none() || m == Measure::Us {
                    continue;
                }
                let Ok(l) = diagram_io::vsdx::read(&bytes, &diagram_io::vsdx::Limits::VSDX) else {
                    ok = false;
                    continue;
                };
                let mut doc = l.doc;
                diagram_io::template::to_drawing(&mut doc, 0);
                let Some(page) = doc.pages().next() else { continue };
                let name = match folder {
                    "bpmn" => "JD27-BPMN-Diagramm",
                    "epc" => "JD27-EPK-Diagramm",
                    _ => "JD27-Arbeitsflussdiagramm",
                };
                ok &= save(&doc, &format!("{dir}/{name}.vsdx"));
                ok &= render_page_at(&mut doc, page, &format!("{dir}/{name}.png"), 110.0);
            }
        }
    }
    // every master, a page per stencil, in NetLab and in Kontrast (no shape lines: Ink in the
    // text colour), for Visio to draw with the file's theme
    let Some(docs) = all_built() else { return 1 };
    for (design, name) in [(None, "JD27-Alle-Shapes"), (Some(catalog::CONTRAST), "JD27-Alle-Shapes-Kontrast")] {
        let Some((mut doc, good)) = crate::stencil_business::all_shapes_doc(&docs, &FOLDERS, design) else { return 1 };
        ok &= good;
        ok &= save(&doc, &format!("{dir}/{name}.vsdx"));
        let pages: Vec<PageRef> = doc.pages().collect();
        for (k, &p) in pages.iter().enumerate() {
            if let Some(f) = FOLDERS.get(k) {
                ok &= render_page_at(&mut doc, p, &format!("{dir}/{name}-{f}.png"), 110.0);
            }
        }
    }
    if ok { 0 } else { 1 }
}

// the probe sheet as a drawing
fn probe_doc() -> Option<(Document, PageRef)> {
    let docs = all_built()?;
    let [bpmn, epc, dep, obj, stp] = [&docs[0], &docs[1], &docs[2], &docs[3], &docs[4]];
    let st = crate::stencil_business::built("standard").ok()?;
    let (mut doc, page) = sheet_doc(PW, PH)?;
    let top = row_top;
    let mut tx = doc.transaction("probe");
    let mut eng = Engine::new();
    let title = |tx: &mut Transaction, r: usize, t: &str| {
        put(tx, &st, page, "Text box", (10.0 + 200.0, top(r) - 2.0), (400.0, 6.0), Some(t), &none);
    };
    put(&mut tx, &st, page, "Text box", (10.0 + 200.0, PH - 5.0), (400.0, 8.0),
        Some("JD27 Probeblatt: Prozessnotationen im NetLab-Stil (Design NetLab) – die Typen sind über die Kontextmenü-Zeilen der Shapes gesetzt"), &none);
    // a shape of master `nu` with its centre at (x, y), its Actions rows run in order, a text
    let shape = |tx: &mut Transaction, eng: &mut Engine, src: &Document, nu: &str, at: (f64, f64), acts: &[&str], text: Option<&str>| -> Option<ShapeRef> {
        let s = put(tx, src, page, nu, at, (0.0, 0.0), text, &none)?;
        let _ = eng.recalc(tx, &[SheetRef::Shape(s)]);
        for a in acts {
            if !act(tx, eng, s, a) {
                out(&format!("probeblatt-jd27: {nu}: action {a} failed\n"));
            }
        }
        Some(s)
    };

    // ---- row 1: events
    title(&mut tx, 0, "BPMN-Grundelemente (bpmn): Ereignisse – Ereignisart und Auslöser über das Kontextmenü");
    let y = top(0) - 20.0;
    for (k, (nu, acts, t)) in [
        ("Start event", &[][..], "Start"),
        ("Start event", &["Trig1"][..], "Nachricht"),
        ("Start event", &["Trig2"][..], "Zeitgeber"),
        ("Start event", &["Type1", "Trig9"][..], "Signal, nicht unterbrechend"),
        ("Intermediate event", &["Trig1"][..], "Nachricht eintretend"),
        ("Intermediate event", &["Type3", "Trig1"][..], "Nachricht auslösend"),
        ("Intermediate event", &["Trig2"][..], "Zeitgeber"),
        ("Intermediate event", &["Type4", "Trig3"][..], "Eskalation, nicht unterbrechend"),
        ("Intermediate event", &["Trig6"][..], "Fehler (am Rand)"),
        ("End event", &[][..], "Ende"),
        ("End event", &["Trig12"][..], "Terminierung"),
        ("End event", &["Trig6"][..], "Fehler"),
        ("End event", &["Trig1"][..], "Nachricht"),
    ]
    .iter()
    .enumerate()
    {
        shape(&mut tx, &mut eng, bpmn, nu, (22.0 + 31.0 * k as f64, y), acts, Some(t));
    }

    // ---- row 2: task types
    title(&mut tx, 1, "BPMN: Aufgabe mit den acht Aufgabentypen (Kontextmenü Aufgabentyp)");
    let y = top(1) - 22.0;
    for (k, (acts, t)) in [
        (&[][..], "Aufgabe"),
        (&["Type1"][..], "Senden"),
        (&["Type2"][..], "Empfangen"),
        (&["Type3"][..], "Benutzer"),
        (&["Type4"][..], "Manuell"),
        (&["Type5"][..], "Geschäftsregel"),
        (&["Type6"][..], "Service"),
        (&["Type7"][..], "Skript"),
    ]
    .iter()
    .enumerate()
    {
        shape(&mut tx, &mut eng, bpmn, "Task", (32.0 + 50.0 * k as f64, y), acts, Some(t));
    }

    // ---- row 3: activity kinds and markers
    title(&mut tx, 2, "BPMN: Aktivitätsart, Schleife, Kompensation, ad hoc; zugeklappter Teilprozess");
    let y = top(2) - 22.0;
    for (k, (nu, acts, t)) in [
        ("Task", &["Loop1"][..], "Schleife"),
        ("Task", &["Loop2"][..], "Mehrfach parallel"),
        ("Task", &["Loop3", "Comp"][..], "Mehrfach sequenziell, Kompensation"),
        ("Collapsed sub-process", &[][..], "Teilprozess"),
        ("Collapsed sub-process", &["AdHoc", "Loop1"][..], "Teilprozess ad hoc, Schleife"),
        ("Task", &["Act2"][..], "Transaktion"),
        ("Task", &["Act3"][..], "Aufrufaktivität"),
    ]
    .iter()
    .enumerate()
    {
        shape(&mut tx, &mut eng, bpmn, nu, (32.0 + 55.0 * k as f64, y), acts, Some(t));
    }

    // ---- row 4: gateways and data objects
    title(&mut tx, 3, "BPMN: Gateway mit den acht Typen (Kontextmenü Gateway-Typ) · Datenobjekt, Eingabe, Ausgabe, Sammlung");
    let y = top(3) - 20.0;
    for (k, (acts, t)) in [
        (&[][..], "Exklusiv"),
        (&["Type1"][..], "Exklusiv (X)"),
        (&["Type2"][..], "Inklusiv"),
        (&["Type3"][..], "Parallel"),
        (&["Type4"][..], "Komplex"),
        (&["Type5"][..], "Ereignisbasiert"),
        (&["Type6"][..], "startend exklusiv"),
        (&["Type7"][..], "startend parallel"),
    ]
    .iter()
    .enumerate()
    {
        shape(&mut tx, &mut eng, bpmn, "Gateway", (22.0 + 33.0 * k as f64, y), acts, Some(t));
    }
    for (k, (acts, t)) in [(&[][..], "Datenobjekt"), (&["Kind1"][..], "Eingabe"), (&["Kind2", "Coll"][..], "Ausgabe, Sammlung")].iter().enumerate() {
        shape(&mut tx, &mut eng, bpmn, "Data object", (300.0 + 38.0 * k as f64, y), acts, Some(t));
    }

    // ---- row 5: a small process, glued
    title(&mut tx, 4, "BPMN: ein kleiner Prozess, mit Sequenzfluss (bedingt, Standard), Nachrichtenfluss und Assoziation geklebt");
    let y = top(4) - 42.0;
    let s0 = shape(&mut tx, &mut eng, bpmn, "Start event", (20.0, y), &["Trig1"], Some("Bestellung eingegangen"));
    let t1 = shape(&mut tx, &mut eng, bpmn, "Task", (70.0, y), &["Type3"], Some("Bestellung prüfen"));
    let g = shape(&mut tx, &mut eng, bpmn, "Gateway", (120.0, y), &["Type1"], Some("Lieferbar?"));
    let t2 = shape(&mut tx, &mut eng, bpmn, "Task", (175.0, y + 12.0), &["Type1"], Some("Ware versenden"));
    let t3 = shape(&mut tx, &mut eng, bpmn, "Task", (175.0, y - 18.0), &["Type1"], Some("Absage senden"));
    let e = shape(&mut tx, &mut eng, bpmn, "End event", (235.0, y + 12.0), &[], Some("Erledigt"));
    let e2 = shape(&mut tx, &mut eng, bpmn, "End event", (235.0, y - 18.0), &["Trig1"], Some("Abgesagt"));
    let d = shape(&mut tx, &mut eng, bpmn, "Data object", (70.0, y - 30.0), &["Kind1"], Some("Bestellung"));
    let c = shape(&mut tx, &mut eng, bpmn, "Intermediate event", (300.0, y + 36.0), &["Trig1"], Some("Ware erhalten"));
    recalc_page(&mut tx, &mut eng, page);
    let mut glued = 0;
    let mut link = |tx: &mut Transaction, eng: &mut Engine, nu: &str, a: Option<ShapeRef>, ra: u32, b: Option<ShapeRef>, rb: u32, acts: &[&str], text: Option<&str>| {
        let (Some(a), Some(b)) = (a, b) else { return };
        let pa = diagram_core::glue::connection_points(tx.doc(), a).into_iter().find(|p| p.row == ra).map(|p| p.at);
        let pb = diagram_core::glue::connection_points(tx.doc(), b).into_iter().find(|p| p.row == rb).map(|p| p.at);
        let (Some(pa), Some(pb)) = (pa, pb) else { return };
        const MM: f64 = 1.0 / 25.4;
        let Some(f) = put_1d(tx, bpmn_or(nu, bpmn, epc), page, nu, (pa[0] / MM, pa[1] / MM), (pb[0] / MM, pb[1] / MM)) else { return };
        if let Some(t) = text {
            let _ = tx.set_text(f, Some(diagram_core::Text::plain(t)));
        }
        let _ = eng.recalc(tx, &[SheetRef::Shape(f)]);
        for x in acts {
            act(tx, eng, f, x);
        }
        if glue_to(tx, eng, f, End::Begin, a, ra) {
            glued += 1;
        }
        if glue_to(tx, eng, f, End::End, b, rb) {
            glued += 1;
        }
    };
    link(&mut tx, &mut eng, "Sequence flow", s0, 1, t1, 3, &[], None);
    link(&mut tx, &mut eng, "Sequence flow", t1, 1, g, 3, &[], None);
    link(&mut tx, &mut eng, "Sequence flow", g, 2, t2, 3, &["Flow1"], Some("ja"));
    link(&mut tx, &mut eng, "Sequence flow", g, 0, t3, 3, &["Flow2"], Some("nein"));
    link(&mut tx, &mut eng, "Sequence flow", t2, 1, e, 3, &[], None);
    link(&mut tx, &mut eng, "Sequence flow", t3, 1, e2, 3, &[], None);
    link(&mut tx, &mut eng, "Association", d, 2, t1, 0, &["Dir1"], None);
    link(&mut tx, &mut eng, "Message flow", t2, 2, c, 3, &[], None);

    // ---- row 6: an EPK chain
    title(&mut tx, 5, "EPK-Elemente (epc): Ereignis, Funktion, Konnektoren (Kontextmenü Verknüpfung), Organisation, Daten, System, Prozesswegweiser");
    let y = top(5) - 40.0;
    let ev1 = shape(&mut tx, &mut eng, epc, "Event", (28.0, y), &[], Some("Auftrag eingegangen"));
    let f1 = shape(&mut tx, &mut eng, epc, "Function", (78.0, y), &[], Some("Auftrag prüfen"));
    let x1 = shape(&mut tx, &mut eng, epc, "XOR connector", (118.0, y), &[], None);
    let ev2 = shape(&mut tx, &mut eng, epc, "Event", (160.0, y + 13.0), &[], Some("Auftrag angenommen"));
    let ev3 = shape(&mut tx, &mut eng, epc, "Event", (160.0, y - 15.0), &[], Some("Auftrag abgelehnt"));
    let pp = shape(&mut tx, &mut eng, epc, "Process path", (210.0, y + 13.0), &[], Some("Versand"));
    let org = shape(&mut tx, &mut eng, epc, "Organizational unit", (78.0, y + 26.0), &[], Some("Vertrieb"));
    let inf = shape(&mut tx, &mut eng, epc, "Information object", (100.0, y - 28.0), &[], Some("Auftragsdaten"));
    let app = shape(&mut tx, &mut eng, epc, "Application system", (55.0, y - 28.0), &[], Some("ERP"));
    shape(&mut tx, &mut eng, epc, "Position", (265.0, y + 13.0), &[], Some("Disposition"));
    shape(&mut tx, &mut eng, epc, "Document", (265.0, y - 15.0), &[], Some("Rechnung"));
    shape(&mut tx, &mut eng, epc, "AND connector", (310.0, y), &[], None);
    shape(&mut tx, &mut eng, epc, "OR connector", (335.0, y), &[], None);
    shape(&mut tx, &mut eng, epc, "XOR connector", (360.0, y), &["Logic1"], None);
    shape(&mut tx, &mut eng, epc, "XOR connector", (385.0, y), &["Logic2"], None);
    recalc_page(&mut tx, &mut eng, page);
    link(&mut tx, &mut eng, "Control flow", ev1, 1, f1, 3, &[], None);
    link(&mut tx, &mut eng, "Control flow", f1, 1, x1, 3, &[], None);
    link(&mut tx, &mut eng, "Control flow", x1, 2, ev2, 3, &[], None);
    link(&mut tx, &mut eng, "Control flow", x1, 0, ev3, 3, &[], None);
    link(&mut tx, &mut eng, "Control flow", ev2, 1, pp, 3, &[], None);
    link(&mut tx, &mut eng, "Assignment", org, 0, f1, 2, &[], None);
    link(&mut tx, &mut eng, "Information flow", inf, 2, f1, 0, &[], None);
    link(&mut tx, &mut eng, "Assignment", app, 2, f1, 3, &[], None);
    out(&format!("probeblatt-jd27: {glued} von 32 Enden geklebt\n"));

    // ---- row 7: workflow symbols
    title(&mut tx, 6, "Abteilungen (departments) · Arbeitsfluss-Objekte (workflow_objects) · Arbeitsfluss-Schritte (workflow_steps): eigene Grafik im Stil des Symbolsatzes");
    let y = top(6) - 18.0;
    let mut x = 22.0;
    for (src, list) in [
        (dep, &["Accounting", "Bank", "Data center", "Shipping"][..]),
        (obj, &["Person", "Document", "Customer", "Team"][..]),
        (stp, &["Start", "Approve", "Meeting", "Phone call", "End"][..]),
    ] {
        for nu in list {
            shape(&mut tx, &mut eng, src, nu, (x, y), &[], None);
            x += 30.0;
        }
        x += 6.0;
    }
    recalc_page(&mut tx, &mut eng, page);
    let _ = tx.commit();
    Some((doc, page))
}

// the stencil of a flow master: EPK flows from epc, the rest from bpmn
fn bpmn_or<'a>(nu: &str, bpmn: &'a Document, epc: &'a Document) -> &'a Document {
    if matches!(nu, "Control flow" | "Information flow" | "Assignment") { epc } else { bpmn }
}

// fuzz -- diagramiotest --check --only fuzz (U25e): fixed-seed fuzzing of diagram_io's readers of the
// VSDX family and of the XML formats of 2003-2010 (VDX), and of what is built from what they read:
// each input read, every page's display list built (render::build with ApproxMeasure), the model
// written as a VSDX again and read back. No call may panic or take SLOW_US, the process may not
// grow past fuzzkit::PEAK_MIB. (The binary stencils have their own cut and mutated files: vss.rs.)
//
//   fuzz/vsdx   the samples of all six formats (samples::file) and JFDiagrammer's test drawings
//               (apps/JFDiagrammer/tests, read when there): one XML part changed as text -- mostly
//               a page, the document, the masters -- with tokens of Visio's schema (cells with
//               boundary values, rows, sections, shapes, connects, text marks) and packed again
//   fuzz/vdx    vdx_sample's drawing, stencil and bitmap changed as text with the same tokens
//
// JFLIB_FUZZ_SCALE=N runs N times the inputs; JFLIB_FUZZ_TRACE=1 names each input before it runs
// (apps/codectest/fuzzkit.rs).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use archive::{Entry, Method};
use diagram_core::render::{build, ApproxMeasure, Options};
use diagram_core::{DocKind, Document};
use diagram_io::{vdx, vsdx};

use crate::fuzzkit::{self, mutate, Rng, Run};
use crate::H;

const SLOW_US: u64 = 2_000_000;

const TOKENS: [&[u8]; 28] = [
    b"<Cell N=\"PinX\" V=\"1e308\"/>", b"<Cell N=\"Width\" V=\"-1\" F=\"Inh\"/>", b"<Cell N=\"Angle\" V=\"NaN\"/>", b"<Cell N=\"LineWeight\" V=\"0\" U=\"PT\"/>",
    b"<Row T=\"LineTo\" IX=\"0\"><Cell N=\"X\" V=\"1\"/></Row>", b"<Row T=\"EllipticalArcTo\" IX=\"99999\"/>", b"<Row T=\"NURBSTo\"><Cell N=\"E\" F=\"NURBS(0,3,0,0,1,1,0,0)\"/></Row>",
    b"<Section N=\"Geometry\" IX=\"-1\">", b"</Section>", b"<Shape ID=\"1\" Type=\"Group\"><Shapes>", b"</Shapes></Shape>", b" Master=\"999\"", b" MasterShape=\"0\"",
    b"<Connect FromSheet=\"1\" FromCell=\"BeginX\" ToSheet=\"1\" ToCell=\"PinX\"/>", b"<Text><cp IX=\"9\"/><fld IX=\"0\"/>x<pp IX=\"-1\"/></Text>",
    b" ID=\"0\"", b" ID=\"4294967296\"", b" V=\"\"", b" F=\"SETF(GetRef(PinX),PinX)\"", b" F=\"1/0\"", b"<", b">", b"\"", b"&amp;", b"&#0;",
    b"<Page ID=\"0\"><Rel r:id=\"rId999\"/></Page>", b" Del=\"1\"", b"<Cell N=\"ShapeRouteStyle\" V=\"16\"/>",
];

fn after(doc: &Document) {
    let mut m = ApproxMeasure;
    let opts = Options::default();
    for p in doc.pages().take(4).collect::<Vec<_>>() {
        let _ = build(doc, p, &mut m, &opts);
    }
    if let Ok(b) = vsdx::write(doc, &vsdx::WriteOptions { level: 0, ..Default::default() }) {
        let _ = vsdx::read(&b, &vsdx::Limits::VSDX);
    }
}

fn vsdx_call(d: &[u8]) -> bool {
    match vsdx::read(d, &vsdx::Limits::VSDX) {
        Ok(l) => {
            after(&l.doc);
            true
        }
        Err(_) => false,
    }
}

fn vdx_call(d: &[u8], kind: DocKind) -> bool {
    match vdx::read(d, kind, &vsdx::Limits::VSDX) {
        Ok(l) => {
            after(&l.doc);
            true
        }
        Err(_) => false,
    }
}

fn report(h: &mut H, run: &Run) {
    h.check(run.name, run.worst_us < SLOW_US, run.line());
}

pub fn run(h: &mut H) {
    let _quiet = fuzzkit::quiet();
    let before = fuzzkit::peak_mib();
    let scale = fuzzkit::scale();
    if h.on("fuzz/vsdx") {
        let mut files: Vec<Vec<u8>> = ["vsdx", "vstx", "vssx", "vsdm", "vstm", "vssm"].iter().map(|e| crate::samples::file(e)).collect();
        if let Some(entries) = plat::fs::read_dir("apps/JFDiagrammer/tests") {
            let mut names: Vec<String> = entries.iter().map(|e| e.name.clone()).filter(|n| n.ends_with(".vsdx")).collect();
            names.sort();
            for n in names.iter().take(6) {
                files.extend(plat::read_file(&format!("apps/JFDiagrammer/tests/{n}")));
            }
        }
        fuzzkit::dump("vsdx", &files);
        let items: Vec<Vec<Entry>> = files.iter().filter_map(|f| archive::read(f, archive::Limits::default()).ok()).filter(|e| !e.is_empty()).collect();
        let controls = files.iter().filter(|f| vsdx_call(f)).count();
        h.check("fuzz/vsdx/controls", controls + 1 >= files.len(), format!("{controls} of {} unchanged files read", files.len()));
        let mut r = Rng::new(0xD1A6);
        let mut run = Run::new("fuzz/vsdx");
        // no package read: a failure, and nothing for the mutations to pick from
        let rounds = if items.is_empty() { 0 } else { 2000 * scale };
        h.check("fuzz/vsdx/seeds", !items.is_empty(), format!("{} of {} files read as packages", items.len(), files.len()));
        for k in 0..rounds {
            let mut e = items[k % items.len()].clone();
            let pages: Vec<usize> = (0..e.len()).filter(|&i| e[i].name.contains("pages/page") || e[i].name.ends_with("document.xml") || e[i].name.contains("masters/master")).collect();
            for _ in 0..1 + r.below(2) {
                let i = if r.chance(3, 4) && !pages.is_empty() { pages[r.below(pages.len())] } else { r.below(e.len()) };
                mutate(&mut r, &mut e[i].data, &TOKENS, 2);
            }
            let z = archive::write_with(&e, archive::Limits::default(), Method::Stored).unwrap_or_default();
            run.call(k, &z, vsdx_call);
        }
        report(h, &run);
    }
    if h.on("fuzz/vdx") {
        let docs: [(String, DocKind); 3] = [(crate::vdx_sample::drawing(), DocKind::Drawing), (crate::vdx_sample::stencil(), DocKind::Stencil), (crate::vdx_sample::bitmap(), DocKind::Drawing)];
        fuzzkit::dump("vdx", &docs.iter().map(|d| d.0.as_bytes().to_vec()).collect::<Vec<_>>());
        let controls = docs.iter().filter(|d| vdx_call(d.0.as_bytes(), d.1)).count();
        h.check("fuzz/vdx/controls", controls == docs.len(), format!("{controls} of {} unchanged files read", docs.len()));
        let mut r = Rng::new(0x7D8);
        let mut run = Run::new("fuzz/vdx");
        for k in 0..3000 * scale {
            let (text, kind) = &docs[k % docs.len()];
            let mut d = text.as_bytes().to_vec();
            mutate(&mut r, &mut d, &TOKENS, 2);
            run.call(k, &d, |d| vdx_call(d, *kind));
        }
        report(h, &run);
    }
    let (ok, what) = fuzzkit::memory_since(before);
    h.check("fuzz/memory", ok, what);
}

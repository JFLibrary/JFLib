// stencil_rules -- (JD52 Visio check) rules of stencils/README.md that only Visio punishes, on every
// shape of every built-in master
//
//   stencils/rules/figures     no filled Geometry section of lines alone holds three figures or more
//                       whose start points span an area: Visio fills the figures of a section as one
//                       polygon and runs from start point to start point (the kitchen sinks showed a
//                       white triangle); with two figures the way out and back cancel out.  A section
//                       per figure: Visio fills a shape's sections together, even-odd
//   stencils/rules/text-block  a shape with one cell of a text block has all six that place it
//                       (Visio reads a missing one as 0: the beam's text stood one letter per line at
//                       its left end)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::{CellAddr, Document, Owner, SecKey, SheetRef};
use diagram_io::stencil;
use diagram_io::vsdx::Measure;

use crate::stencil_layers::name_u;
use crate::stencils::cell;
use crate::templates::{files_of, SOURCES};
use crate::H;

const PLACE: [&str; 6] = ["TxtPinX", "TxtPinY", "TxtWidth", "TxtHeight", "TxtLocPinX", "TxtLocPinY"];

// the figures of section `ix` when Visio would fill it wrongly: filled, lines alone, three start
// points or more that span an area (square inches)
fn wrong_figures(d: &Document, s: SheetRef, ix: u32) -> Option<usize> {
    let flag = |n: &str| cell(d, s, Some(("Geometry", ix)), None, n).and_then(|c| c.value.num()).is_some_and(|v| v != 0.0);
    if flag("NoFill") || flag("NoShow") {
        return None;
    }
    let mut starts: Vec<(f64, f64)> = Vec::new();
    for r in d.section_rows(s, SecKey { name: d.sym("Geometry")?, index: ix }) {
        match r.row.kind.map(|k| d.str(k)) {
            Some("MoveTo" | "RelMoveTo") => starts.push((r.num("X").unwrap_or(0.0), r.num("Y").unwrap_or(0.0))),
            Some("LineTo" | "RelLineTo") => {}
            _ => return None,
        }
    }
    let n = starts.len();
    let area: f64 = (0..n).map(|i| starts[i].0 * starts[(i + 1) % n].1 - starts[(i + 1) % n].0 * starts[i].1).sum::<f64>() * 0.5;
    (n >= 3 && area.abs() > 1e-4).then_some(n)
}

/// the group "stencils/rules"
pub fn run(h: &mut H) {
    let mut folders: Vec<&'static str> = SOURCES.iter().filter(|s| s.0 == "stencils").map(|s| s.1).collect();
    folders.dedup();
    let (mut figures, mut blocks): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    let (mut sections, mut texts) = (0usize, 0usize);
    for f in folders {
        let files = files_of("stencils", f);
        if files("stencil.txt").is_none() {
            continue;
        }
        let Ok(b) = stencil::build(&files, Measure::Metric) else { continue };
        let d = &b.doc;
        for m in d.masters() {
            for shape in d.all_shapes(Owner::Master(m)) {
                let s = SheetRef::Shape(shape);
                let filled = cell(d, s, None, None, "FillPattern").and_then(|c| c.value.num()) != Some(0.0);
                for ix in d.sym("Geometry").map(|g| d.section_indices(s, g)).unwrap_or_default() {
                    sections += 1;
                    if let Some(n) = wrong_figures(d, s, ix).filter(|_| filled) {
                        figures.push(format!("{f}/{} section {ix}: {n} figures", name_u(d, m)));
                    }
                }
                let own = |n: &str| d.sym(n).is_some_and(|c| d.resolve(s, &CellAddr::single(c)).cell.is_some());
                let have = PLACE.iter().filter(|n| own(n)).count();
                texts += usize::from(have > 0);
                if (have > 0 || own("TxtAngle")) && have < PLACE.len() {
                    blocks.push(format!("{f}/{}: {have} of 6", name_u(d, m)));
                }
            }
        }
    }
    h.check("stencils/rules/figures", figures.is_empty() && sections > 0, if figures.is_empty() { format!("{sections} sections") } else { figures.join("; ") });
    h.check("stencils/rules/text-block", blocks.is_empty() && texts > 0, if blocks.is_empty() { format!("{texts} text blocks") } else { blocks.join("; ") });
}

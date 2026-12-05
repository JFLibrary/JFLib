// stencil_electrical2 -- (JD35) the P3 electrical stencils of apps/JFDiagrammer/stencils (logic, ICs,
// switches, connectors, transformers, machines, qualifiers, power stations, assemblies, telecom, RF,
// maintenance, transmission paths), written by stencils/make_electrical.py like JD30's; the general
// checks (both measures, grid, drop, every context menu row) run in stencil_electrical over all of them
//
//   stencils/electrical/grow/gate   a logic gate's inputs 2 -> 4 -> 8: its height 20 -> 30 -> 50 mm,
//                       the inputs on the 5 mm grid from the top, the output in the middle
//   stencils/electrical/grow/strip   a terminal strip of 2 -> 6 terminals: 20 -> 40 mm, terminal 6 at
//                       30 mm below the top on both sides
//   stencils/electrical/line1d   a group of conductors laid between two points: its length, the
//                       marks in its middle, both ends glued to two terminals
//
//   diagramiotest --write-jd35-overview DIR   <folder>-alle.png and -alle-kontrast.png of every
//                       electrical stencil (stencil_overview), to look at while drawing
//   diagramiotest --write-jd35-gegenprobe DIR   the files of the Visio counter-check
//   diagramiotest --write-jd35-probe DIR   probeblatt-jd35.png (and .vsdx): symbols of every P3 group
//                       with their variants; control points as yellow diamonds, connection points as
//                       blue dots; -zeileN.png enlarged, -kontur.png and -kontrast.png; and the three
//                       new forms of VL-40 as drawings from their starters (JD35-<form>.vsdx and .png)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::design::apply::{self as design_apply, Scope};
use diagram_core::design::catalog;
use diagram_core::formula::Engine;
use diagram_core::glue::{self, End, Target};
use diagram_core::{ops, Document, Owner, PageRef, ShapeRef, Transaction};
use diagram_io::vsdx::Measure;

use crate::stencil_business::paint as paint_marker;
use crate::stencil_electrical::{act, find, num, one, recalc_shape, render_page, render_region, run_action};
use crate::stencil_software::metrics_engine;
use crate::stencil_structs::{none, put, sheet_doc};
use crate::{out, H};

const MM: f64 = 1.0 / 25.4;

fn rnd1(x: f64) -> f64 {
    let v = x * 10.0;
    (if v >= 0.0 { (v + 0.5) as i64 } else { (v - 0.5) as i64 }) as f64 / 10.0
}

// connection point `row` (from 0) of s in mm, rounded to 0.1
fn point_mm(doc: &Document, s: ShapeRef, row: u32) -> Option<[f64; 2]> {
    glue::connection_points(doc, s).into_iter().find(|p| p.row == row).map(|p| [rnd1(p.at[0] / MM), rnd1(p.at[1] / MM)])
}

/// the JD35 checks of the group "stencils/electrical" (docs: the built stencils, metric)
pub fn run(h: &mut H, docs: &[(&str, Document)]) {
    // a gate: dropped at (100, 100) mm, 20 x 20; inputs 4 -> 30 mm high, 8 -> 50 mm
    if let Some((mut doc, _, s)) = one(docs, "elec_logic", "Logic gate") {
        let h0 = rnd1(num(&doc, s, "Height") / MM);
        let a = point_mm(&doc, s, 1);
        let ok4 = run_action(&mut doc, s, "Inputs2");
        let h4 = rnd1(num(&doc, s, "Height") / MM);
        // 30 mm high around the pin at 100: top at 115; inputs at 110, 105, 95, 90; output at 100
        let p4: Vec<Option<[f64; 2]>> = (0..4).chain([8]).map(|r| point_mm(&doc, s, r)).collect();
        let ok8 = run_action(&mut doc, s, "Inputs6");
        let h8 = rnd1(num(&doc, s, "Height") / MM);
        let want4 = [Some([90.0, 110.0]), Some([90.0, 105.0]), Some([90.0, 95.0]), Some([90.0, 90.0]), Some([110.0, 100.0])];
        h.check("stencils/electrical/grow/gate", ok4 && ok8 && h0 == 20.0 && a == Some([90.0, 95.0]) && h4 == 30.0 && h8 == 50.0 && p4 == want4,
            format!("height {h0} -> {h4} -> {h8} mm, input 2 at {a:?}, with 4 inputs {p4:?}"));
    } else {
        h.check("stencils/electrical/grow/gate", false, String::from("no logic gate"));
    }
    if let Some((mut doc, _, s)) = one(docs, "elec_connectors", "Terminal strip") {
        let h0 = rnd1(num(&doc, s, "Height") / MM);
        let ok = run_action(&mut doc, s, "Terminals4");
        let h6 = rnd1(num(&doc, s, "Height") / MM);
        // 40 mm high around 100: top at 120; terminal 6 (rows 10 and 11) 30 mm below it
        let (l, r) = (point_mm(&doc, s, 10), point_mm(&doc, s, 11));
        h.check("stencils/electrical/grow/strip", ok && h0 == 20.0 && h6 == 40.0 && l == Some([95.0, 90.0]) && r == Some([105.0, 90.0]),
            format!("height {h0} -> {h6} mm, terminal 6 at {l:?} / {r:?}"));
    } else {
        h.check("stencils/electrical/grow/strip", false, String::from("no terminal strip"));
    }
    line1d(h, docs);
}

// a group of conductors between the terminals of two resistors 40 mm apart
fn line1d(h: &mut H, docs: &[(&str, Document)]) {
    let (Some(paths), Some(basic)) = (find(docs, "elec_paths"), find(docs, "elec_basic")) else {
        h.check("stencils/electrical/line1d", false, String::from("no stencil elec_paths"));
        return;
    };
    let Some((mut doc, page)) = sheet_doc(200.0, 150.0) else { return };
    let mut tx = doc.transaction("line");
    let mut eng = Engine::new();
    let (Some(a), Some(b)) = (put(&mut tx, basic, page, "Resistor", (50.0, 50.0), (0.0, 0.0), None, &none), put(&mut tx, basic, page, "Resistor", (110.0, 50.0), (0.0, 0.0), None, &none)) else { return };
    recalc_shape(&mut tx, &mut eng, a);
    recalc_shape(&mut tx, &mut eng, b);
    let Some(l) = crate::stencil_business::put_1d(&mut tx, paths, page, "Group of conductors", (60.0, 50.0), (100.0, 50.0)) else {
        h.check("stencils/electrical/line1d", false, String::from("no group of conductors"));
        return;
    };
    recalc_shape(&mut tx, &mut eng, l);
    let g1 = crate::stencil_business::glue_to(&mut tx, &mut eng, l, End::Begin, a, 1);
    let g2 = crate::stencil_business::glue_to(&mut tx, &mut eng, l, End::End, b, 0);
    let _ = glue::update(&mut tx, &mut eng, &[l]);
    recalc_shape(&mut tx, &mut eng, l);
    let _ = tx.commit();
    let w = rnd1(num(&doc, l, "Width") / MM);
    let px = rnd1(num(&doc, l, "PinX") / MM);
    let g = glue::glued(&doc, l);
    let both = matches!(g[0], Target::Point { shape, row: 1 } if shape == a) && matches!(g[1], Target::Point { shape, row: 0 } if shape == b);
    h.check("stencils/electrical/line1d", g1 && g2 && both && w == 40.0 && px == 80.0, format!("length {w} mm, middle at {px} mm, glued {g:?}"));
}

/// diagramiotest --write-jd35-overview DIR
pub fn overview(dir: &str) -> i32 {
    let mut ok = true;
    for f in crate::stencil_electrical::present() {
        ok &= crate::stencil_overview::write(dir, f);
    }
    if ok { 0 } else { 1 }
}

/// diagramiotest --write-jd35-gegenprobe DIR: every electrical stencil (metric and US), the four forms
/// of VL-40 with drawings from their starters, JD30's and JD35's probe sheets, every master on a page
/// per stencil (NetLab and Kontrast)
pub fn gegenprobe(dir: &str) -> i32 {
    let mut status = crate::stencil_electrical::gegenprobe_with(dir, "JD35", &["electrical", "electrical_circuits", "electrical_control", "electrical_systems"]);
    match probe_doc() {
        Some((doc, _, _)) => {
            if !crate::stencil_business::save(&doc, &format!("{dir}/JD35-Probeblatt.vsdx")) {
                status = 1;
            }
        }
        None => status = 1,
    }
    status
}

// ---------------------------------------------------------------- the probe sheet

const PW: f64 = 420.0;
const PH: f64 = 297.0;

type Cell<'a> = (&'a str, &'a str, &'a [&'a str], &'a str, &'a str);

fn probe_doc() -> Option<(Document, PageRef, Vec<ShapeRef>)> {
    let docs = crate::stencil_electrical::all_built();
    let st = crate::stencil_business::built("standard").ok()?;
    let (mut doc, page) = sheet_doc(PW, PH)?;
    let mut marked: Vec<ShapeRef> = Vec::new();
    let mut tx = doc.transaction("probe");
    let mut eng = metrics_engine();
    let eng = &mut eng;
    put(&mut tx, &st, page, "Text box", (210.0, PH - 7.0), (400.0, 8.0), Some("JD35 Probeblatt: Elektrotechnik P3 nach IEC 60617 (DIN EN) im NetLab-Stil – gelbe Raute = Steuerpunkt (Beschriftung), blauer Punkt = Verbindungspunkt (Anschluss)"), &none);
    let mut row = |tx: &mut Transaction, eng: &mut Engine, y: f64, dy: f64, title: &str, cells: &[Cell]| {
        put(tx, &st, page, "Text box", (215.0, y + dy), (400.0, 6.0), Some(title), &none);
        for (k, (folder, nu, rows, text, cap)) in cells.iter().enumerate() {
            let x = 25.0 + 37.0 * k as f64;
            let Some(src) = find(&docs, folder) else {
                out(&format!("error: no stencil {folder}\n"));
                continue;
            };
            if *nu == "Group of conductors" || *nu == "Screened conductor" {
                if let Some(s) = crate::stencil_business::put_1d(tx, src, page, nu, (x - 12.0, y), (x + 12.0, y)) {
                    recalc_shape(tx, eng, s);
                    for r in rows.iter() {
                        act(tx, eng, s, r);
                    }
                    if !text.is_empty() {
                        let _ = tx.set_text(s, Some(diagram_core::Text::plain(text)));
                    }
                    recalc_shape(tx, eng, s);
                }
            } else {
                let Some(s) = put(tx, src, page, nu, (x, y), (0.0, 0.0), if text.is_empty() { None } else { Some(text) }, &none) else {
                    out(&format!("error: no master {nu}\n"));
                    continue;
                };
                recalc_shape(tx, eng, s);
                for r in rows.iter() {
                    act(tx, eng, s, r);
                }
                marked.push(s);
            }
            put(tx, &st, page, "Text box", (x, y - dy + 2.0), (35.0, 5.0), Some(cap), &crate::stencil_business::centred);
        }
    };
    row(&mut tx, eng, 252.0, 24.0, "Analoge und digitale Logik (IEC 60617-12/-13): Typ, Eingänge, Flanke im Kontextmenü", &[
        ("elec_logic", "Logic gate", &[], "D1", "UND (&)"),
        ("elec_logic", "Logic gate", &["Type1"], "D2", "ODER (≥1)"),
        ("elec_logic", "Logic gate", &["Type2"], "D3", "Exklusiv-ODER"),
        ("elec_logic", "Logic gate", &["Type3", "Inputs2"], "D4", "NAND, 4 Eingänge"),
        ("elec_logic", "Logic gate", &["Type5"], "D5", "Äquivalenz"),
        ("elec_logic", "Inverter", &[], "D6", "Nicht-Glied"),
        ("elec_logic", "Buffer", &["Driver"], "D7", "Treiber"),
        ("elec_logic", "Flip-flop", &[], "D8", "D-Kippglied"),
        ("elec_logic", "Flip-flop", &["Type2"], "D9", "JK-Kippglied"),
        ("elec_logic", "Operational amplifier", &[], "N1", "OPV (Kasten)"),
        ("elec_logic", "Operational amplifier (triangle)", &[], "N2", "OPV (Dreieck)"),
    ]);
    row(&mut tx, eng, 197.0, 26.0, "Umsetzer, Takt, Zähler (IEC 60617-12/-13); Klemmen und Steckverbinder (IEC 60617-3); Leitungen (1D)", &[
        ("elec_logic", "Converter", &[], "U1", "A/D-Umsetzer"),
        ("elec_logic", "Converter", &["Type1"], "U2", "D/A-Umsetzer"),
        ("elec_logic", "Clock", &[], "G1", "Taktgeber"),
        ("elec_ic", "4-bit counter", &[], "D10", "4-Bit-Zähler"),
        ("elec_connectors", "Terminal", &[], "X1", "Klemme"),
        ("elec_connectors", "Terminal strip", &["Terminals4"], "X2", "Klemmleiste, 6"),
        ("elec_connectors", "Plug and socket", &[], "X3", "Steckverbindung"),
        ("elec_connectors", "Plug and socket", &["Part1"], "X4", "Buchse"),
        ("elec_connectors", "Plug and socket", &["Part2"], "X5", "Stecker"),
        ("elec_paths", "Group of conductors", &[], "", "3 Leiter"),
        ("elec_paths", "Screened conductor", &[], "", "geschirmt"),
    ]);
    row(&mut tx, eng, 140.0, 20.0, "Schalter und Relais (IEC 60617-7): Kontakte senkrecht, Betätigung links; Kontaktart und Verzögerung im Kontextmenü", &[
        ("elec_switches", "Make contact", &[], "K1", "Schließer"),
        ("elec_switches", "Make contact", &["Delay1"], "K2", "anzugverzögert"),
        ("elec_switches", "Make contact", &["Delay2"], "K3", "abfallverzögert"),
        ("elec_switches", "Break contact", &[], "K4", "Öffner"),
        ("elec_switches", "Change-over contact", &[], "K5", "Wechsler"),
        ("elec_switches", "Push-button", &[], "S1", "Taster Schließer"),
        ("elec_switches", "Push-button", &["Contact1"], "S2", "Taster Öffner"),
        ("elec_switches", "Position switch", &[], "B1", "Positionsschalter"),
        ("elec_switches", "Circuit-breaker", &[], "Q1", "Leistungsschalter"),
        ("elec_switches", "Relay coil", &[], "K6", "Relaisspule"),
        ("elec_switches", "Relay coil", &["Type1"], "K7", "abfallverzögert"),
    ]);
    row(&mut tx, eng, 88.0, 20.0, "Transformatoren, Maschinen, Kennzeichen (IEC 60617-6); Baugruppen (IEC 60617-6/-10)", &[
        ("elec_transformers", "Transformer", &[], "T1", "Transformator"),
        ("elec_transformers", "Transformer", &["Core"], "T2", "ohne Kern"),
        ("elec_transformers", "Transformer (circles)", &[], "T3", "Kreisform Dy"),
        ("elec_transformers", "Transformer (circles)", &["Group2"], "T4", "Kreisform Yd"),
        ("elec_rotating", "Machine", &[], "M1", "Motor 3~"),
        ("elec_rotating", "Machine", &["Kind1", "Current0"], "G2", "Generator ="),
        ("elec_qualifying", "Star connection", &[], "", "Stern"),
        ("elec_qualifying", "Delta connection", &[], "", "Dreieck"),
        ("elec_qualifying", "Zigzag connection", &[], "", "Zickzack"),
        ("elec_assemblies", "Amplifier", &[], "A1", "Verstärker"),
        ("elec_assemblies", "Bridge rectifier", &[], "V1", "Brückengleichrichter"),
    ]);
    row(&mut tx, eng, 38.0, 18.0, "Vermittlung (IEC 60617-10), Hochfrequenz (IEC 60617-10), Kraftwerke und Stationen (IEC 60617-11)", &[
        ("elec_telecom", "Filter", &[], "Z1", "Filter"),
        ("elec_telecom", "Filter", &["Type1"], "Z2", "Tiefpass"),
        ("elec_telecom", "Filter", &["Type3"], "Z3", "Bandpass"),
        ("elec_rf", "Circulator", &[], "", "Zirkulator"),
        ("elec_maps", "Generating station", &[], "", "Kraftwerk"),
        ("elec_maps", "Generating station", &["Kind1"], "", "Wasserkraft"),
        ("elec_maps", "Generating station", &["Kind2"], "", "Wärmekraft"),
        ("elec_maps", "Generating station", &["Kind3"], "", "Kernkraft"),
        ("elec_maps", "Generating station", &["Kind4"], "", "Windkraft"),
        ("elec_maps", "Generating station", &["Kind5"], "", "Sonnenkraft"),
        ("elec_maps", "Substation", &[], "", "Umspannwerk"),
    ]);
    let tops: Vec<ShapeRef> = tx.doc().top_shapes(Owner::Page(page)).collect();
    for s in tops {
        recalc_shape(&mut tx, eng, s);
    }
    let _ = tx.commit();
    Some((doc, page, marked))
}

const REGIONS: [[f64; 4]; 5] = [[0.0, 222.0, 420.0, 280.0], [0.0, 167.0, 420.0, 227.0], [0.0, 115.0, 420.0, 165.0], [0.0, 64.0, 420.0, 112.0], [0.0, 15.0, 420.0, 60.0]];

/// diagramiotest --write-jd35-probe DIR
pub fn probe(dir: &str) -> i32 {
    let Ok(st) = crate::stencil_business::built("standard") else { return 1 };
    let Some((mut doc, page, marked)) = probe_doc() else { return 1 };
    let mut ok = crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd35.vsdx"));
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
    ok &= render_page(&mut doc, page, &format!("{dir}/probeblatt-jd35.png"), 150.0);
    for (k, r) in REGIONS.iter().enumerate() {
        ok &= render_region(&mut doc, page, &format!("{dir}/probeblatt-jd35-zeile{}.png", k + 1), 300.0, Some(*r));
    }
    ok &= render_page(&mut plain, page, &format!("{dir}/probeblatt-jd35-ohne-marken.png"), 150.0);
    for (id, file) in [(catalog::CONTOUR, "probeblatt-jd35-kontur.png"), (catalog::CONTRAST, "probeblatt-jd35-kontrast.png")] {
        let Some(d) = catalog::all().into_iter().find(|d| d.id == id) else { continue };
        let mut other = plain.clone();
        let mut tx = other.transaction("design");
        let mut eng = metrics_engine();
        if design_apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), Scope::All, 0).is_ok() {
            let _ = tx.commit();
            ok &= render_page(&mut other, page, &format!("{dir}/{file}"), 150.0);
        }
    }
    ok &= forms(dir, &["electrical_circuits", "electrical_control", "electrical_systems"]);
    if ok { 0 } else { 1 }
}

/// the given templates' starters as drawings (German), JD35-<folder>-<starter>.vsdx and .png
pub(crate) fn forms(dir: &str, folders: &[&str]) -> bool {
    let mut ok = true;
    let Ok(st) = crate::templates::stencils(Measure::Metric) else {
        out("error: the stencils do not build\n");
        return false;
    };
    for (folder, r) in crate::templates::build_all(Measure::Metric, &st) {
        if !folders.contains(&folder) {
            continue;
        }
        let Ok(built) = r else {
            out(&format!("error: templates/{folder}: {}\n", r.err().unwrap_or_default()));
            ok = false;
            continue;
        };
        for (b, bytes) in built {
            let Some(starter) = b.starter.as_ref() else { continue };
            let Ok(l) = diagram_io::vsdx::read(&bytes, &diagram_io::vsdx::Limits::VSDX) else {
                ok = false;
                continue;
            };
            let mut doc = l.doc;
            diagram_io::template::to_drawing(&mut doc, 0);
            let Some(page) = doc.pages().next() else { continue };
            let name = format!("JD35-{folder}-{starter}");
            ok &= crate::stencil_business::save(&doc, &format!("{dir}/{name}.vsdx"));
            ok &= render_page(&mut doc, page, &format!("{dir}/{name}.png"), 150.0);
        }
    }
    ok
}

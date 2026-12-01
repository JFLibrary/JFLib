// pages_probe -- (JD22 pages) the probe sheets of JFDiagrammer's backgrounds and borders (PG-09,
// PG-10): every motif of the hidden stencil stencils/backgrounds on the background page of a small
// A4 landscape drawing, once in the design NetLab and once in a second design (Kontrast, variant
// Ziegel), so that one sees the motifs follow the design's colours
//
//   diagramiotest --write-jd22-pages-probe DIR   probeblatt-1.png (the backgrounds),
//                                                probeblatt-2.png (borders and titles, the last
//                                                one together with a background)
//
// Each drawing is made the way the app will make it: the foreground page with a small flowchart,
// a background page "VHintergrund-1" (NameU "VBackground-1") assigned to it, the motif's master
// imported and placed on that page with its pin back on the master's formulas (the motif follows
// the page), then the design applied to every page and everything computed.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::design::apply::{self as design_apply, Scope};
use diagram_core::design::{catalog, Design};
use diagram_core::formula::Engine;
use diagram_core::instance::{self, MasterTexts};
use diagram_core::ops::Basic;
use diagram_core::{DocKind, Document, MasterRef, Owner, PageRef, SheetRef, Transaction, Unit, Value};
use diagram_io::stencil;
use diagram_io::vsdx::{self, Measure};
use diagram_view::PageView;
use gfx::Surface;

use crate::designs::{connect, diamond, labelled, quick, text_size};
use crate::out;

const MM: f64 = 1.0 / 25.4;
// the width of one page's picture on the sheet (px)
const TILE: u32 = 960;

/// the backgrounds and the borders: (NameU, German name, English name)
const BACKGROUNDS: &[(&str, &str, &str)] = &[
    ("JFD Background - Tint", "Ton", "Tint"),
    ("JFD Background - Header band", "Kopfband", "Header band"),
    ("JFD Background - Side bar", "Seitenleiste", "Side bar"),
    ("JFD Background - Base band", "Sockel", "Base band"),
    ("JFD Background - Wedge", "Keil", "Wedge"),
    ("JFD Background - Grid", "Raster", "Grid"),
    ("JFD Background - Mat", "Passepartout", "Mat"),
];
const BORDERS: &[(&str, &str, &str)] = &[
    ("JFD Border - Plain", "Schlicht", "Plain"),
    ("JFD Border - Title bar", "Kopfleiste", "Title bar"),
    ("JFD Border - Title block", "Schriftfeld", "Title block"),
    ("JFD Border - Corner marks", "Eckmarken", "Corner marks"),
    ("JFD Border - Double rule", "Doppellinie", "Double rule"),
    ("JFD Border - Tab", "Reiter", "Tab"),
    ("JFD Border - Footer", "Fußzeile", "Footer"),
];

fn e<E: core::fmt::Debug>(x: E) -> String {
    format!("{x:?}")
}

fn set_len(tx: &mut Transaction, sheet: SheetRef, name: &str, mm: f64) -> Result<(), String> {
    let a = tx.single(name);
    tx.set_constant(sheet, &a, Value::Num(mm * MM), Some(Unit::Millimeters)).map_err(e)
}

// the master NameU `nu` of the stencil
fn master_of(st: &Document, nu: &str) -> Option<MasterRef> {
    st.masters().find(|&m| MasterTexts::of(st, m).name_u == nu)
}

/// an A4 landscape drawing with a small flowchart, the motifs `motifs` (NameU) on its background
/// page, in `design` and `variant`
fn drawing(st: &Document, motifs: &[&str], design: &Design, variant: u32) -> Result<Document, String> {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    // the date fields: a fixed day in the German picture (the app sets its clock and locale)
    doc.fields.now = diagram_core::field::ole_days(2026, 12, 1, 9, 0, 0);
    doc.fields.date = "dd.MM.yyyy";
    let fg = doc.pages().next().ok_or("no page")?;
    let owner = Owner::Page(fg);
    let mut eng = Engine::new();
    let mut tx = doc.transaction("Zeichnung");
    set_len(&mut tx, SheetRef::Page(fg), "PageWidth", 297.0)?;
    set_len(&mut tx, SheetRef::Page(fg), "PageHeight", 210.0)?;
    // a typical fragment in the middle of the page, clear of title bands and footers
    let start = labelled(&mut tx, &mut eng, owner, Basic::Ellipse, [1.9, 3.9], [3.1, 4.7], "Start").map_err(e)?;
    quick(&mut tx, start, 100.0, 102.0).map_err(e)?;
    let check = labelled(&mut tx, &mut eng, owner, Basic::Rectangle, [3.7, 3.7], [5.5, 4.9], "Auftrag prüfen").map_err(e)?;
    let dec = diamond(&mut tx, &mut eng, owner, [6.1, 3.4], [7.9, 5.2], "Vollständig?").map_err(e)?;
    quick(&mut tx, dec, 101.0, 101.0).map_err(e)?;
    let ship = labelled(&mut tx, &mut eng, owner, Basic::Rectangle, [8.5, 3.7], [10.2, 4.9], "Ausliefern").map_err(e)?;
    let ask = labelled(&mut tx, &mut eng, owner, Basic::Rectangle, [6.15, 1.9], [7.85, 2.8], "Nachfragen").map_err(e)?;
    let note = labelled(&mut tx, &mut eng, owner, Basic::TextBox, [8.4, 1.9], [10.4, 2.6], "Lieferung binnen zwei Werktagen").map_err(e)?;
    text_size(&mut tx, note, 10.0).map_err(e)?;
    for (a, b, l) in [(start, check, ""), (check, dec, ""), (dec, ship, "ja"), (dec, ask, "nein"), (ask, check, "")] {
        connect(&mut tx, &mut eng, owner, a, b, l).map_err(e)?;
    }
    // the background page as the gallery makes it
    if !motifs.is_empty() {
        let bg = tx.add_page_like(fg, "VHintergrund-1", "VBackground-1", true, None).map_err(e)?;
        tx.set_background(fg, Some(bg)).map_err(e)?;
        for nu in motifs {
            let m = master_of(st, nu).ok_or_else(|| format!("no master {nu}"))?;
            let local = instance::import_master(&mut tx, st, m).map_err(e)?;
            let s = instance::place(&mut tx, bg, local, 148.5 * MM, 105.0 * MM, 0).map_err(e)?;
            // the pin and size follow the page again (the master's GUARD formulas)
            for c in ["PinX", "PinY", "Width", "Height"] {
                let a = tx.single(c);
                tx.inherit_cell(SheetRef::Shape(s), &a).map_err(e)?;
            }
        }
    }
    let _ = tx.commit();
    let mut tx = doc.transaction("Design");
    design_apply::apply(&mut tx, &mut eng, design.id, &design.theme_xml(), Scope::All, variant).map_err(e)?;
    let _ = tx.commit();
    let res = eng.calculate(&doc);
    let mut tx = doc.transaction("Rechnen");
    res.write(&mut tx).map_err(e)?;
    let _ = tx.commit();
    Ok(doc)
}

// the foreground page as an image `w` pixels wide
fn render(doc: &Document, page: PageRef, w: u32) -> Option<Surface> {
    let mut fonts = crate::render::fonts();
    let mut v = PageView::new(doc, page, &mut fonts, &diagram_core::render::Options::default());
    let d = v.drawing();
    let h = (w as f64 * d.height / d.width.max(1e-6) + 0.5) as u32;
    Some(v.render(w, h))
}

// a line of text `w` pixels wide (a page `mm` wide and `hmm` high with a text box)
fn label(text: &str, w: u32, mm: f64, hmm: f64, pt: f64) -> Option<Surface> {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let page = doc.pages().next()?;
    let mut eng = Engine::new();
    let mut tx = doc.transaction("label");
    set_len(&mut tx, SheetRef::Page(page), "PageWidth", mm).ok()?;
    set_len(&mut tx, SheetRef::Page(page), "PageHeight", hmm).ok()?;
    let t = labelled(&mut tx, &mut eng, Owner::Page(page), Basic::TextBox, [0.0, 0.0], [mm * MM, hmm * MM], text).ok()?;
    text_size(&mut tx, t, pt).ok()?;
    let _ = tx.commit();
    let res = eng.calculate(&doc);
    let mut tx = doc.transaction("Rechnen");
    res.write(&mut tx).ok()?;
    let _ = tx.commit();
    render(&doc, page, w)
}

// pictures stacked: each tile is a page over its label; `cols` columns on the window grey, a
// title over all -> (XRGB bytes, w, h)
fn sheet(title: &Surface, tiles: &[Vec<Surface>], cols: usize, gap: usize) -> (Vec<u8>, usize, usize) {
    let tw = tiles.iter().flat_map(|t| t.iter().map(|s| s.w as usize)).max().unwrap_or(1);
    let th = tiles.iter().map(|t| t.iter().map(|s| s.h as usize).sum::<usize>()).max().unwrap_or(1);
    let rows = tiles.len().div_ceil(cols);
    let w = cols * tw + (cols + 1) * gap;
    let top = gap + title.h as usize + gap / 2;
    let h = top + rows * th + rows * gap;
    let mut px = Vec::with_capacity(w * h * 4);
    for _ in 0..w * h {
        px.extend_from_slice(&[0xF1, 0xEE, 0xEC, 0xFF]);
    }
    let mut blit = |s: &Surface, x0: usize, y0: usize| {
        let n = (s.w as usize).min(w.saturating_sub(x0)) * 4;
        for y in 0..(s.h as usize).min(h.saturating_sub(y0)) {
            let src = &s.px[y * s.stride as usize..y * s.stride as usize + n];
            let d = ((y0 + y) * w + x0) * 4;
            px[d..d + n].copy_from_slice(src);
        }
    };
    blit(title, gap, gap);
    for (i, t) in tiles.iter().enumerate() {
        let (x0, mut y) = (gap + (i % cols) * (tw + gap), top + (i / cols) * (th + gap));
        for s in t {
            blit(s, x0, y);
            y += s.h as usize;
        }
    }
    (px, w, h)
}

/// --write-jd22-pages-probe DIR
pub fn probe(dir: &str) -> i32 {
    let st = match stencil::build(&crate::templates::files_of("stencils", "backgrounds"), Measure::Metric) {
        Ok(b) => b.doc,
        Err(err) => {
            out(&format!("error: stencils/backgrounds/{err}\n"));
            return 1;
        }
    };
    let designs = catalog::all();
    let (Some(netlab), Some(contrast)) = (designs.iter().find(|d| d.id == catalog::NETLAB), designs.iter().find(|d| d.id == catalog::CONTRAST)) else {
        return 1;
    };
    // the second design: Kontrast, variant 3 "Ziegel" (another hue than NetLab's Signalblau)
    let second: [(&Design, u32, &str); 2] = [(netlab, 0, "NetLab"), (contrast, 2, "Kontrast · Ziegel")];
    let sheets: [(&str, Vec<(Vec<&str>, String)>, &str); 2] = [
        (
            "probeblatt-1.png",
            {
                let mut v: Vec<(Vec<&str>, String)> = BACKGROUNDS.iter().map(|&(nu, de, en)| (alloc::vec![nu], format!("{de} / {en}"))).collect();
                v.push((Vec::new(), String::from("ohne Hintergrund (zum Vergleich)")));
                v
            },
            "JD22 Probeblatt 1 – Hintergründe (Entwurf › Hintergründe): je Motiv links NetLab (Signalblau), rechts Kontrast (Variante Ziegel)",
        ),
        (
            "probeblatt-2.png",
            {
                let mut v: Vec<(Vec<&str>, String)> = BORDERS.iter().map(|&(nu, de, en)| (alloc::vec![nu], format!("{de} / {en}"))).collect();
                v.push((alloc::vec!["JFD Background - Grid", "JFD Border - Title block"], String::from("kombiniert: Raster + Schriftfeld")));
                v
            },
            "JD22 Probeblatt 2 – Rahmen und Titel (Entwurf › Rahmen und Titel): je Motiv links NetLab (Signalblau), rechts Kontrast (Variante Ziegel)",
        ),
    ];
    for (file, motifs, title) in &sheets {
        let mut tiles: Vec<Vec<Surface>> = Vec::new();
        for (list, name) in motifs {
            for &(d, v, dn) in &second {
                let doc = match drawing(&st, list, d, v) {
                    Ok(doc) => doc,
                    Err(err) => {
                        out(&format!("error: {name}: {err}\n"));
                        return 1;
                    }
                };
                let Some(page) = doc.pages().next() else { return 1 };
                let (Some(pic), Some(lab)) = (render(&doc, page, TILE), label(&format!("{name} — {dn}"), TILE, 297.0, 14.0, 22.0)) else { return 1 };
                tiles.push(alloc::vec![pic, lab]);
            }
        }
        let cols = 4;
        let Some(head) = label(title, (cols as u32) * TILE + 3 * 20, 4.0 * 297.0, 22.0, 40.0) else { return 1 };
        let (px, w, h) = sheet(&head, &tiles, cols, 20);
        let path = format!("{dir}/{file}");
        if !plat::write_file(&path, &img_png::encode(&px, w, h, w * 4, false)) {
            out(&format!("error: cannot write {path}\n"));
            return 1;
        }
        out(&format!("wrote {path} ({w} x {h})\n"));
    }
    0
}

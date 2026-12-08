// picture_tools -- (JD52, RK-02) the context register Bildtools › Format while a picture is
// selected: Anpassen (Helligkeit, Kontrast, Bildkorrekturoptionen, Automatischer Ausgleich,
// Bilder komprimieren), Bildformatvorlagen (Linie, Effekte: the Start register's menus),
// Anordnen (In den Vordergrund, In den Hintergrund, Drehen, Zuschneiden)
//
//   selected(app) -> Vec<ShapeRef>   the selected pictures (ops::is_picture)
//   owns(id) / available / checked / run   the register's commands
//   crop                        (edit_canvas) Zuschneiden is on: a grip dragged on a picture
//                               crops it (ops::crop_frame) instead of sizing it
//   dialogs(app, ui)            every pass: Bildkorrektur and Bilder komprimieren
//
// The cells are Visio's (Image Properties): Brightness and Contrast 0 % to 100 % (50 %: as it
// is), Gamma, Transparency, Blur, Sharpen, Denoise; how the picture shows them is
// diagram_core::render::Adjust's.  The presets of Helligkeit and Kontrast are Visio's: +40 % to
// -40 % around 50 %.  Automatischer Ausgleich spreads the picture's tones (from the 1st to the
// 99th percentile of its luminance) over the whole range with Contrast and Brightness.  Bilder
// komprimieren draws the picture anew at the resolution chosen for its size on the paper,
// optionally without the parts cut off (the Img cells then fill the shape), and keeps the result
// when it is smaller: PNG (a JPEG stays JPEG unless the PNG is smaller).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::{ops, ShapeRef, SheetRef, Unit};
use ui::i18n::t;
use ui::*;

use crate::commands::*;
use crate::edit_canvas;
use crate::edit_doc;
use crate::Diagrammer;

const ID: u32 = 0x7855_0000;
const ID_CORR: u32 = ID + 0x100;
const ID_COMP: u32 = ID + 0x200;

/// the presets: (command, value of the cell)
const BRIGHT: [(u32, f64); 9] = [
    (PIC_BRIGHT_1, 0.9),
    (PIC_BRIGHT_2, 0.8),
    (PIC_BRIGHT_3, 0.7),
    (PIC_BRIGHT_4, 0.6),
    (PIC_BRIGHT_5, 0.5),
    (PIC_BRIGHT_6, 0.4),
    (PIC_BRIGHT_7, 0.3),
    (PIC_BRIGHT_8, 0.2),
    (PIC_BRIGHT_9, 0.1),
];
const CONTRAST: [(u32, f64); 9] = [
    (PIC_CONTRAST_1, 0.9),
    (PIC_CONTRAST_2, 0.8),
    (PIC_CONTRAST_3, 0.7),
    (PIC_CONTRAST_4, 0.6),
    (PIC_CONTRAST_5, 0.5),
    (PIC_CONTRAST_6, 0.4),
    (PIC_CONTRAST_7, 0.3),
    (PIC_CONTRAST_8, 0.2),
    (PIC_CONTRAST_9, 0.1),
];
/// the resolutions of Bilder komprimieren (pixels per inch on the paper)
const PPI: [u32; 3] = [220, 150, 96];

/// the register's state: Zuschneiden on, the dialogs
#[derive(Default)]
pub(crate) struct PictureTools {
    pub crop: bool,
    corr: Shared<i32>,
    // Bildkorrektur: the cells in percent (gamma times 100)
    vals: [i32; 7],
    comp: Shared<i32>,
    ppi: i32,
    cut: i32,
    /// the last compression's result (a test aid, the notice under the dialog)
    pub note: String,
}

/// the selected pictures
pub(crate) fn selected(app: &Diagrammer) -> Vec<ShapeRef> {
    let Some(o) = app.opened.as_ref() else { return Vec::new() };
    edit_canvas::selected(app).into_iter().filter(|&s| ops::is_picture(&o.doc, s)).collect()
}

pub(crate) fn owns(id: u32) -> bool {
    matches!(id, PIC_BRIGHTNESS | PIC_CONTRAST | PIC_CORRECTIONS | PIC_AUTO_BALANCE | PIC_COMPRESS | PIC_ROTATE | PIC_CROP)
        || BRIGHT.iter().any(|b| b.0 == id)
        || CONTRAST.iter().any(|b| b.0 == id)
}

pub(crate) fn available(app: &Diagrammer, id: u32) -> bool {
    if !owns(id) {
        return true;
    }
    !selected(app).is_empty()
}

fn cell(app: &Diagrammer, name: &str) -> Option<f64> {
    let o = app.opened.as_ref()?;
    let s = *selected(app).first()?;
    let doc = &o.doc;
    let c = doc.sym(name)?;
    Some(doc.resolve(SheetRef::Shape(s), &diagram_core::CellAddr::single(c)).num().unwrap_or(match name {
        "Gamma" => 1.0,
        "Brightness" | "Contrast" => 0.5,
        _ => 0.0,
    }))
}

pub(crate) fn checked(app: &Diagrammer, id: u32) -> bool {
    if id == PIC_CROP {
        return app.pictools.crop;
    }
    let near = |v: Option<f64>, w: f64| v.is_some_and(|v| (v - w).abs() < 1e-6);
    if let Some(b) = BRIGHT.iter().find(|b| b.0 == id) {
        return near(cell(app, "Brightness").or(Some(0.5)), b.1);
    }
    if let Some(c) = CONTRAST.iter().find(|c| c.0 == id) {
        return near(cell(app, "Contrast").or(Some(0.5)), c.1);
    }
    false
}

pub(crate) fn run(app: &mut Diagrammer, ui: &mut Ui, id: u32) {
    match id {
        PIC_BRIGHTNESS | PIC_CONTRAST | PIC_ROTATE => crate::cmds_shell::open_menu(app, ui, id),
        PIC_CROP => app.pictools.crop = !app.pictools.crop,
        PIC_CORRECTIONS => open_corrections(app),
        PIC_AUTO_BALANCE => auto_balance(app, ui),
        PIC_COMPRESS => {
            let d = &mut app.pictools;
            if d.ppi == 0 {
                d.ppi = 1;
            }
            d.cut = 1;
            d.comp.set(1);
        }
        _ => {
            if let Some(b) = BRIGHT.iter().find(|b| b.0 == id) {
                set(app, t("Helligkeit"), &[("Brightness", b.1, Some(Unit::Percent))]);
            } else if let Some(c) = CONTRAST.iter().find(|c| c.0 == id) {
                set(app, t("Kontrast"), &[("Contrast", c.1, Some(Unit::Percent))]);
            }
        }
    }
    ui.repass();
}

// the cells into every selected picture: one undo step
fn set(app: &mut Diagrammer, label: &str, cells: &[(&str, f64, Option<Unit>)]) {
    let shapes = selected(app);
    let Some(o) = app.opened.as_mut() else { return };
    let _ = edit_doc::edit(o, label, true, |tx, eng| ops::picture_cells(tx, eng, &shapes, cells));
}

// ---------------------------------------------------------------- Bildkorrekturoptionen

/// the cells of Bildkorrektur, in the dialog's order
const CORR: [&str; 7] = ["Brightness", "Contrast", "Gamma", "Transparency", "Blur", "Sharpen", "Denoise"];
// i18n
const CORR_LABELS: [&str; 7] = ["Helligkeit (%)", "Kontrast (%)", "Gamma (× 100)", "Transparenz (%)", "Weichzeichnen (%)", "Schärfen (%)", "Rauschen reduzieren (%)"];

fn open_corrections(app: &mut Diagrammer) {
    let mut vals = [0i32; 7];
    for (k, c) in CORR.iter().enumerate() {
        vals[k] = libm_round(cell(app, c).unwrap_or(0.0) * 100.0);
    }
    let d = &mut app.pictools;
    d.vals = vals;
    d.corr.set(1);
}

fn libm_round(x: f64) -> i32 {
    if x >= 0.0 { (x + 0.5) as i32 } else { (x - 0.5) as i32 }
}

// ---------------------------------------------------------------- the dialogs

/// every pass: Bildkorrektur, Bilder komprimieren
pub(crate) fn dialogs(app: &mut Diagrammer, ui: &mut Ui) {
    corrections(app, ui);
    compress_dialog(app, ui);
}

fn corrections(app: &mut Diagrammer, ui: &mut Ui) {
    let open = app.pictools.corr.clone();
    if !ui.dialog_begin(ID_CORR, t("Bildkorrektur"), &open) {
        return;
    }
    let d = &mut app.pictools;
    for (k, (name, label)) in CORR.iter().zip(CORR_LABELS).enumerate() {
        ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
        ui.next_size(200, 0);
        ui.text(TS_BODY, t(label));
        ui.next_size(90, 0);
        let max = if *name == "Gamma" { 1000 } else { 100 };
        let min = if *name == "Gamma" { 1 } else { 0 };
        ui.number_box(ID_CORR + 1 + k as u32, &mut d.vals[k], &Range::new(min, max, 1, 0));
        ui.box_end();
    }
    let r = ui.dialog_buttons(Some(t("OK")), None, Some(t("Abbrechen")));
    ui.dialog_end();
    if r == DLG_PRIMARY {
        let vals = app.pictools.vals;
        let cells: Vec<(&str, f64, Option<Unit>)> = CORR
            .iter()
            .enumerate()
            .map(|(k, c)| (*c, vals[k] as f64 / 100.0, if *c == "Gamma" { None } else { Some(Unit::Percent) }))
            .collect();
        set(app, t("Bildkorrektur"), &cells);
        ui.repass();
    }
}

// ---------------------------------------------------------------- Automatischer Ausgleich

// the picture's pixels (straight ARGB) and size
fn pixels(app: &Diagrammer, s: ShapeRef) -> Option<(diagram_view::image::Picture, ops::PictureFormat, Vec<u8>)> {
    let o = app.opened.as_ref()?;
    let doc = &o.doc;
    let fd = doc.tree(s.owner).and_then(|t| t.get(s.slot)).and_then(|d| d.foreign.as_deref())?;
    let src = match &fd.payload {
        diagram_core::ForeignPayload::Part(p) => diagram_core::render::ImageSource::Part(*p),
        diagram_core::ForeignPayload::Inline(b) => diagram_core::render::ImageSource::Inline(b.clone()),
        diagram_core::ForeignPayload::None => return None,
    };
    let bytes = diagram_view::image::bytes(doc, &src)?;
    let info = ops::probe_picture(&bytes)?;
    match diagram_view::image::decode(&bytes) {
        diagram_view::image::Decoded::Picture(p) => Some((p, info.format, bytes)),
        _ => None,
    }
}

// the luminance's 1st and 99th percentile (0 to 1)
fn spread(p: &diagram_view::image::Picture) -> (f64, f64) {
    let mut hist = [0u64; 256];
    let mut n = 0u64;
    for &c in &p.px {
        if c >> 24 < 16 {
            continue;
        }
        let (r, g, b) = ((c >> 16) & 255, (c >> 8) & 255, c & 255);
        hist[((r * 299 + g * 587 + b * 114) / 1000) as usize] += 1;
        n += 1;
    }
    if n == 0 {
        return (0.0, 1.0);
    }
    let at = |q: f64| {
        let want = (n as f64 * q) as u64;
        let mut acc = 0;
        for (i, h) in hist.iter().enumerate() {
            acc += h;
            if acc > want {
                return i as f64 / 255.0;
            }
        }
        1.0
    };
    (at(0.01), at(0.99))
}

/// Contrast and Brightness that spread tones from `lo` to `hi` over 0 to 1 (Adjust's formula:
/// k = 1 / (1 - (C - 0.5)), y = (x - 0.5) * k + 0.5 + (B - 0.5))
pub(crate) fn balance(lo: f64, hi: f64) -> (f64, f64) {
    let span = (hi - lo).max(1e-3);
    // k = 1 / span, as much as the cell allows (C at most 1: k 2; less spread: none)
    let k = (1.0 / span).clamp(1.0, 2.0);
    let c = 1.0 - 1.0 / k + 0.5;
    // the middle of the tones to 0.5
    let mid = (lo + hi) * 0.5;
    let b = -(mid - 0.5) * k + 0.5;
    (c.clamp(0.0, 1.0), b.clamp(0.0, 1.0))
}

fn auto_balance(app: &mut Diagrammer, ui: &mut Ui) {
    let shapes = selected(app);
    let mut cells: Vec<(ShapeRef, f64, f64)> = Vec::new();
    for &s in &shapes {
        let Some((p, _, _)) = pixels(app, s) else { continue };
        let (lo, hi) = spread(&p);
        let (c, b) = balance(lo, hi);
        cells.push((s, c, b));
    }
    let Some(o) = app.opened.as_mut() else { return };
    let _ = edit_doc::edit(o, t("Automatischer Ausgleich"), true, |tx, eng| {
        for (s, c, b) in &cells {
            ops::picture_cells(tx, eng, &[*s], &[("Contrast", *c, Some(Unit::Percent)), ("Brightness", *b, Some(Unit::Percent)), ("Gamma", 1.0, None)])?;
        }
        Ok(())
    });
    ui.repass();
}

// ---------------------------------------------------------------- Bilder komprimieren

fn compress_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    let open = app.pictools.comp.clone();
    if !ui.dialog_begin(ID_COMP, t("Bilder komprimieren"), &open) {
        return;
    }
    let d = &mut app.pictools;
    ui.checkbox(ID_COMP + 1, t("Zugeschnittene Bildbereiche löschen"), &mut d.cut);
    ui.text(TS_BODY_STRONG, t("Zielausgabe"));
    // i18n
    let labels = [t("Druck (220 ppi)"), t("Bildschirm (150 ppi)"), t("E-Mail (96 ppi)")];
    for (k, l) in labels.iter().enumerate() {
        ui.radio(ID_COMP + 2 + k as u32, l, &mut d.ppi, k as i32 + 1);
    }
    let r = ui.dialog_buttons(Some(t("OK")), None, Some(t("Abbrechen")));
    ui.dialog_end();
    if r == DLG_PRIMARY {
        let (ppi, cut) = (PPI[(app.pictools.ppi.clamp(1, 3) - 1) as usize], app.pictools.cut != 0);
        compress(app, ppi, cut);
        ui.repass();
    }
}

// the pixels inside the shape's box (local), the picture lying at rect: the part shown, in
// picture pixels (x0, y0, x1, y1; y down)
fn shown_px(p: &diagram_view::image::Picture, rect: [f64; 4], w: f64, h: f64) -> [u32; 4] {
    let sx = p.w as f64 / rect[2].max(1e-9);
    let sy = p.h as f64 / rect[3].max(1e-9);
    // local x from rect[0]; picture rows from the top (local y up)
    // whole pixels around the box (the picture a little larger than the shape, cut at its box)
    let (fl, ce) = (diagram_core::formula::math::floor, diagram_core::formula::math::ceil);
    let x0 = fl((0.0 - rect[0]) * sx).clamp(0.0, p.w as f64) as u32;
    let x1 = ce((w - rect[0]) * sx).clamp(0.0, p.w as f64) as u32;
    let y0 = fl((rect[1] + rect[3] - h) * sy).clamp(0.0, p.h as f64) as u32;
    let y1 = ce((rect[1] + rect[3]) * sy).clamp(0.0, p.h as f64) as u32;
    [x0, y0, x1.max(x0 + 1).min(p.w), y1.max(y0 + 1).min(p.h)]
}

fn compress(app: &mut Diagrammer, ppi: u32, cut: bool) {
    let shapes = selected(app);
    let mut work: Vec<(ShapeRef, Vec<u8>, [f64; 4])> = Vec::new();
    let mut before = 0usize;
    let mut after = 0usize;
    for &s in &shapes {
        let Some((p, format, bytes)) = pixels(app, s) else { continue };
        let Some(o) = app.opened.as_ref() else { return };
        let doc = &o.doc;
        let rect = ops::picture_rect(doc, s);
        let f = ops::frame(doc, s);
        // the region kept: the part shown (cut) or the whole picture
        let reg = if cut { shown_px(&p, rect, f.w, f.h) } else { [0, 0, p.w, p.h] };
        // its size on the paper (inches: drawing units over the page scale)
        // paper inches per drawing unit (the page's scale)
        let scale = app.model.geo.map_or(1.0, |g| g.scale);
        let (rw, rh) = ((reg[2] - reg[0]) as f64 / p.w as f64 * rect[2], (reg[3] - reg[1]) as f64 / p.h as f64 * rect[3]);
        let want_w = (diagram_core::formula::math::ceil(rw * scale * ppi as f64) as u32).clamp(1, reg[2] - reg[0]);
        let want_h = (diagram_core::formula::math::ceil(rh * scale * ppi as f64) as u32).clamp(1, reg[3] - reg[1]);
        // nothing to gain: neither smaller nor cut
        if want_w >= reg[2] - reg[0] && want_h >= reg[3] - reg[1] && reg == [0, 0, p.w, p.h] {
            continue;
        }
        // the region scaled (box filter)
        let mut px = Vec::with_capacity((want_w * want_h * 4) as usize);
        for y in 0..want_h {
            for x in 0..want_w {
                let sx0 = reg[0] as f64 + x as f64 * (reg[2] - reg[0]) as f64 / want_w as f64;
                let sy0 = reg[1] as f64 + y as f64 * (reg[3] - reg[1]) as f64 / want_h as f64;
                let sx1 = (sx0 + (reg[2] - reg[0]) as f64 / want_w as f64).max(sx0 + 1.0);
                let sy1 = (sy0 + (reg[3] - reg[1]) as f64 / want_h as f64).max(sy0 + 1.0);
                let (mut acc, mut n) = ([0u64; 4], 0u64);
                for yy in (sy0 as u32)..(sy1 as u32).min(p.h) {
                    for xx in (sx0 as u32)..(sx1 as u32).min(p.w) {
                        let c = p.px[(yy * p.w + xx) as usize];
                        for (k, sh) in [24, 16, 8, 0].into_iter().enumerate() {
                            acc[k] += ((c >> sh) & 255) as u64;
                        }
                        n += 1;
                    }
                }
                let n = n.max(1);
                let [a, r, g, b] = acc.map(|v| (v / n) as u8);
                px.extend_from_slice(&[b, g, r, a]);
            }
        }
        let sf = gfx::Surface { px, w: want_w as i32, h: want_h as i32, stride: want_w as i32 * 4, fmt: gfx::FMT_ARGB, ..gfx::Surface::default() };
        let Some(png) = diagram_view::export::raster::png(&sf, ppi as f64) else { continue };
        before += bytes.len();
        if png.len() >= bytes.len() && !cut && format != ops::PictureFormat::Png {
            continue;
        }
        let new_rect = if cut { [rect[0] + reg[0] as f64 / p.w as f64 * rect[2], rect[1] + (p.h - reg[3]) as f64 / p.h as f64 * rect[3], rw, rh] } else { rect };
        after += png.len();
        work.push((s, png, new_rect));
    }
    let n = work.len();
    if let Some(o) = app.opened.as_mut() {
        let _ = edit_doc::edit(o, t("Bilder komprimieren"), true, |tx, eng| {
            for (s, png, rect) in &work {
                ops::replace_picture(tx, eng, *s, png, ops::PictureFormat::Png, *rect)?;
            }
            Ok(())
        });
    }
    app.pictools.note = format!("{n} {before} {after}");
}

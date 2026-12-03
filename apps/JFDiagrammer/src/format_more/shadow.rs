// shadow -- (JD22 format, FM-04) the shadow of the selection: Shape formatieren › Effekte ›
// Schatten, Start › Formenarten › Effekte, Seite einrichten › Schatten
//
//   pane(app, ui)              the register's rows: Voreinstellungen (a flyout of pictures: Kein
//                              Schatten, Außen, Perspektive), Farbe, Transparenz, Größe,
//                              Weichzeichnen, Winkel, Abstand (Visio 16's rows), then Art
//                              (Seitenstandard, Einfach, Schräg) and Schrägwinkel for the
//                              oblique kind (Visio's cells, no row of its pane)
//   effects_flyout(app, ui, pid)   the ribbon's Effekte: the same presets, Schattenoptionen (the
//                              pane's register), the 3D effects greyed (P3)
//   page_load / page_tab / page_commit   Seite einrichten › Schatten: the page's default shadow
//                              (ShdwType, ShdwOffsetX/Y, ShdwScaleFactor, ShdwObliqueAngle), the
//                              one shapes with ShapeShdwType 0 cast; one undo step on OK
//
// The cells and formulas (as JD11 writes formats: THEMEGUARD, so that a design applied later
// keeps them; a colour through format_menus::set_color):
//   ShdwPattern           THEMEGUARD(1) on, THEMEGUARD(0) Kein Schatten
//   ShapeShdwType         THEMEGUARD(0 | 1 | 2)   (0 the page's default, 1 simple, 2 oblique)
//   ShapeShdwOffsetX/Y    THEMEGUARD(x PT): Winkel and Abstand are polar, as DrawingML's
//                         outerShdw (dir clockwise from the right on the screen, dist): X =
//                         dist cos(dir), Y = -dist sin(dir) (the theme's THEMEVAL computes
//                         them the same way, formula/theme.rs)
//   ShapeShdwScaleFactor  THEMEGUARD(n%)       ShapeShdwBlur  THEMEGUARD(n PT)
//   ShapeShdwObliqueAngle THEMEGUARD(n DEG)    ShdwForegndTrans  THEMEGUARD(n%)
//   ShapeShdwShow         2 with a preset: a group casts the shadow of all its members (0, what
//                         it inherits, its own geometry's alone: none after Gruppieren)
//   ShdwForegnd           THEMEGUARD(RGB(0,0,0)) when a preset turns a shadow on (a colour the
//                         shape had stays)
// The presets (assumed after Office's: Visio 16 shows the same gallery; the values are
// Office's own presets as far as Visio's cells reach them, to be compared in the Visio check):
// Außen: distance 3 pt, blur 4 pt, 60 % transparent, in eight directions, and Mitte (no
// distance, blur 5 pt, 102 %); Perspektive: the oblique kind, blur 6 pt, half as long leaning
// up left or right, a third long leaning down left or right, a quarter long below (80 / 85 %
// transparent).  Office's inner shadows (ShapeShdwType 3 in Visio) are not drawn yet and not
// offered.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::ops::{self, Basic};
use diagram_core::render::Options;
use diagram_core::{CellAddr, DocKind, Owner, PageRef, SheetRef, Unit, Value};
use diagram_io::vsdx::{self, Measure};
use diagram_view::PageView;
use gfx::Surface;
use ui::i18n::t;
use ui::*;

use crate::commands::FORMAT_SHADOW;
use crate::format_cells::{self as fc, F};
use crate::format_menus::{self as fm, Target};
use crate::{edit_doc, Diagrammer};

const ID: u32 = 0xC300;
const ID_PRESETS: u32 = ID + 0x10;
const ID_POPUP: u32 = ID + 0x11;
const ID_TILES: u32 = ID + 0x40;
const ID_FLY_TILES: u32 = ID + 0x60;
const ID_PAGE: u32 = ID + 0x100;

/// a shadow preset
pub(crate) struct Preset {
    pub name: &'static str,
    /// 1 simple, 2 oblique
    kind: u32,
    /// simple: the offset's direction (degrees clockwise from the right on the screen);
    /// oblique: ShapeShdwObliqueAngle (degrees clockwise from up)
    dir: f64,
    /// the offset's length (pt)
    dist: f64,
    blur: f64,
    /// per cent
    size: f64,
    trans: f64,
}

const fn outer(name: &'static str, dir: f64) -> Preset {
    Preset { name, kind: 1, dir, dist: 3.0, blur: 4.0, size: 100.0, trans: 60.0 }
}

// i18n
pub(crate) static OUTER: [Preset; 9] = [
    outer("Versatz diagonal unten rechts", 45.0),
    outer("Versatz unten", 90.0),
    outer("Versatz diagonal unten links", 135.0),
    outer("Versatz rechts", 0.0),
    Preset { name: "Versatz Mitte", kind: 1, dir: 0.0, dist: 0.0, blur: 5.0, size: 102.0, trans: 60.0 },
    outer("Versatz links", 180.0),
    outer("Versatz diagonal oben rechts", 315.0),
    outer("Versatz oben", 270.0),
    outer("Versatz diagonal oben links", 225.0),
];

// i18n
pub(crate) static PERSPECTIVE: [Preset; 5] = [
    Preset { name: "Perspektive diagonal oben links", kind: 2, dir: -45.0, dist: 0.0, blur: 6.0, size: 50.0, trans: 80.0 },
    Preset { name: "Perspektive diagonal oben rechts", kind: 2, dir: 45.0, dist: 0.0, blur: 6.0, size: 50.0, trans: 80.0 },
    Preset { name: "Perspektive unten", kind: 2, dir: 180.0, dist: 0.0, blur: 12.0, size: 25.0, trans: 85.0 },
    Preset { name: "Perspektive diagonal unten links", kind: 2, dir: -135.0, dist: 0.0, blur: 6.0, size: 35.0, trans: 85.0 },
    Preset { name: "Perspektive diagonal unten rechts", kind: 2, dir: 135.0, dist: 0.0, blur: 6.0, size: 35.0, trans: 85.0 },
];

/// the page's default shadow as Seite einrichten edits it
#[derive(Clone, Default)]
struct PageEdit {
    page: Option<PageRef>,
    /// 0 simple, 1 oblique, 2 inner (ShdwType 1, 2, 3)
    kind: i32,
    /// the offset (mm or in, as the drawing measures)
    off: [f64; 2],
    /// per cent
    size: f64,
    /// degrees
    dir: f64,
    /// what the page had (the same units)
    was: (i32, [f64; 2], f64, f64),
    metric: bool,
}

/// the presets' pictures and Seite einrichten's working values
#[derive(Default)]
pub(crate) struct State {
    /// (preset: 0 none, 1.. outer, 10.. perspective; w, h) -> picture
    tiles: Vec<((usize, i32, i32), Rc<Surface>)>,
    page: PageEdit,
}

/// the preset of a tile number (0: Kein Schatten)
fn preset(k: usize) -> Option<&'static Preset> {
    match k {
        1..=9 => OUTER.get(k - 1),
        10..=14 => PERSPECTIVE.get(k - 10),
        _ => None,
    }
}

/// a number for a formula: at most four decimals
fn num(v: f64) -> String {
    let s = format!("{:.4}", if v.is_finite() { v } else { 0.0 });
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() { String::from("0") } else { String::from(s) }
}

fn guard(v: String) -> String {
    format!("THEMEGUARD({v})")
}

/// sine and cosine of degrees
fn sincos_deg(d: f64) -> (f64, f64) {
    let r = d * core::f64::consts::PI / 180.0;
    (diagram_core::formula::math::sin(r), diagram_core::formula::math::cos(r))
}

/// the offset of a direction (degrees clockwise from the right on the screen) and a distance
/// (pt) as ShapeShdwOffsetX/Y formulas
fn offsets(dir: f64, dist: f64) -> [(F, String); 2] {
    let (s, c) = sincos_deg(dir);
    [(F::Cell("ShapeShdwOffsetX"), guard(format!("{}PT", num(dist * c)))), (F::Cell("ShapeShdwOffsetY"), guard(format!("{}PT", num(-dist * s))))]
}

/// what a preset writes (None: Kein Schatten); `on`: the shape has a shadow already
fn changes(p: Option<&Preset>, on: bool) -> Vec<(F, String)> {
    let Some(p) = p else { return alloc::vec![(F::Cell("ShdwPattern"), guard(String::from("0")))] };
    let mut v = alloc::vec![(F::Cell("ShdwPattern"), guard(String::from("1"))), (F::Cell("ShapeShdwType"), guard(format!("{}", p.kind)))];
    if p.kind == 2 {
        v.extend(offsets(0.0, 0.0));
        v.push((F::Cell("ShapeShdwObliqueAngle"), guard(format!("{}DEG", num(p.dir)))));
    } else {
        v.extend(offsets(p.dir, p.dist));
    }
    v.push((F::Cell("ShapeShdwShow"), String::from("2")));
    v.push((F::Cell("ShapeShdwScaleFactor"), guard(format!("{}%", num(p.size)))));
    v.push((F::Cell("ShapeShdwBlur"), guard(format!("{}PT", num(p.blur)))));
    v.push((F::Cell("ShdwForegndTrans"), guard(format!("{}%", num(p.trans)))));
    if !on {
        v.push((F::Cell("ShdwForegnd"), guard(String::from("RGB(0,0,0)"))));
    }
    v
}

/// the selection's shadow now: (on, kind, direction, distance pt, blur pt, size %, oblique deg)
struct Now {
    on: bool,
    kind: u32,
    dir: f64,
    dist: f64,
    blur: f64,
    size: f64,
    oblique: f64,
}

fn now(app: &mut Diagrammer) -> Now {
    let n = |app: &mut Diagrammer, c: &'static str| fc::num(app, F::Cell(c));
    let on = n(app, "ShdwPattern").unwrap_or(0.0) != 0.0;
    let x = n(app, "ShapeShdwOffsetX").unwrap_or(0.0) * 72.0;
    let y = n(app, "ShapeShdwOffsetY").unwrap_or(0.0) * 72.0;
    let dist = diagram_core::formula::math::sqrt(x * x + y * y);
    let mut dir = if dist > 1e-9 { diagram_core::formula::math::atan2(-y, x) * 180.0 / core::f64::consts::PI } else { 0.0 };
    if dir < 0.0 {
        dir += 360.0;
    }
    Now {
        on,
        kind: n(app, "ShapeShdwType").unwrap_or(0.0).max(0.0) as u32,
        dir,
        dist,
        blur: n(app, "ShapeShdwBlur").unwrap_or(0.0) * 72.0,
        size: n(app, "ShapeShdwScaleFactor").filter(|v| *v > 0.0).unwrap_or(1.0) * 100.0,
        oblique: n(app, "ShapeShdwObliqueAngle").unwrap_or(0.0) * 180.0 / core::f64::consts::PI,
    }
}

/// the tile number of the preset the selection shows (0: none, None: an own shadow)
fn current(n: &Now) -> Option<usize> {
    if !n.on {
        return Some(0);
    }
    let close = |a: f64, b: f64, tol: f64| (a - b).abs() <= tol;
    let angle = |a: f64, b: f64| {
        let d = a - b;
        let d = d - diagram_core::formula::math::floor(d / 360.0) * 360.0;
        !(0.5..=359.5).contains(&d)
    };
    for k in 1..=14 {
        let p = preset(k)?;
        let same = n.kind == p.kind
            && close(n.blur, p.blur, 0.05)
            && close(n.size, p.size, 0.5)
            && if p.kind == 2 { angle(n.oblique, p.dir) && close(n.dist, 0.0, 0.05) } else { close(n.dist, p.dist, 0.05) && (p.dist == 0.0 || angle(n.dir, p.dir)) };
        if same {
            return Some(k);
        }
    }
    None
}

/// a preset on the selection: one undo step
fn apply(app: &mut Diagrammer, ui: &mut Ui, k: usize) {
    let on = fc::num(app, F::Cell("ShdwPattern")).unwrap_or(0.0) != 0.0;
    let ch = changes(preset(k), on);
    fc::set(app, ui, t("Schatten"), &ch);
}

// ---------------------------------------------------------------- pictures

fn set_num(tx: &mut diagram_core::Transaction, sheet: SheetRef, name: &str, v: f64) -> Result<(), diagram_core::EditError> {
    let a = tx.single(name);
    tx.force_constant(sheet, &a, Value::Num(v), None)
}

/// the picture of tile k: a box of the default design casting the preset's shadow (kept)
fn tile(app: &mut Diagrammer, k: usize, w: i32, h: i32) -> Option<Rc<Surface>> {
    let key = (k, w, h);
    if let Some((_, s)) = app.more.fmt.shadow.tiles.iter().find(|(x, _)| *x == key) {
        return Some(s.clone());
    }
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Us);
    let page = doc.pages().next()?;
    let mut eng = Engine::new();
    let mut tx = doc.transaction("");
    let ps = SheetRef::Page(page);
    set_num(&mut tx, ps, "PageWidth", 1.2).ok()?;
    set_num(&mut tx, ps, "PageHeight", 1.1).ok()?;
    let s = ops::new_shape(&mut tx, &mut eng, Owner::Page(page), Basic::Rectangle, [0.3, 0.35], [0.9, 0.85]).ok()?;
    let sc = SheetRef::Shape(s);
    match preset(k) {
        None => set_num(&mut tx, sc, "ShdwPattern", 0.0).ok()?,
        Some(p) => {
            set_num(&mut tx, sc, "ShdwPattern", 1.0).ok()?;
            set_num(&mut tx, sc, "ShapeShdwType", p.kind as f64).ok()?;
            let (sn, cs) = sincos_deg(p.dir);
            // the pictures are small: the offset and blur twice as large to be seen
            let (dx, dy) = if p.kind == 2 { (0.0, 0.0) } else { (p.dist * cs / 36.0, -p.dist * sn / 36.0) };
            set_num(&mut tx, sc, "ShapeShdwOffsetX", dx).ok()?;
            set_num(&mut tx, sc, "ShapeShdwOffsetY", dy).ok()?;
            set_num(&mut tx, sc, "ShapeShdwObliqueAngle", if p.kind == 2 { p.dir * core::f64::consts::PI / 180.0 } else { 0.0 }).ok()?;
            set_num(&mut tx, sc, "ShapeShdwScaleFactor", p.size / 100.0).ok()?;
            set_num(&mut tx, sc, "ShapeShdwBlur", p.blur / 72.0).ok()?;
            set_num(&mut tx, sc, "ShdwForegndTrans", (p.trans - 15.0) / 100.0).ok()?;
            let a = tx.single("ShdwForegnd");
            tx.force_constant(sc, &a, Value::Num(0.0), None).ok()?;
        }
    }
    eng.recalc(&mut tx, &[sc]).ok()?;
    let _ = tx.commit();
    let mut fonts = app.fonts.clone();
    let mut v = PageView::new(&doc, page, &mut fonts, &Options::default());
    let sf = Rc::new(v.render(w.max(8) as u32, h.max(8) as u32));
    app.more.fmt.shadow.tiles.push((key, sf.clone()));
    Some(sf)
}

/// the presets as tiles in rows under their captions -> the tile clicked
fn gallery(app: &mut Diagrammer, ui: &mut Ui, base: u32, cur: Option<usize>) -> Option<usize> {
    let (w, h) = (ui.dp(48), ui.dp(44));
    let mut hit = None;
    let mut row = |app: &mut Diagrammer, ui: &mut Ui, ks: &[usize]| {
        ui.box_begin(0, BOX_H, 2);
        for &k in ks {
            let Some(sf) = tile(app, k, w, h) else { continue };
            let name = preset(k).map_or(t("Kein Schatten"), |p| t(p.name));
            ui.next_size(56, 56);
            ui.next_flags(if cur == Some(k) { ST_CHECKED } else { 0 });
            if ui.ribbon_image_tile(base + k as u32, name, &sf, k as u32) & EV_ACT != 0 {
                hit = Some(k);
            }
        }
        ui.box_end();
    };
    row(app, ui, &[0]);
    ui.text(TS_BODY_STRONG, t("Schatten außen"));
    row(app, ui, &[1, 2, 3]);
    row(app, ui, &[4, 5, 6]);
    row(app, ui, &[7, 8, 9]);
    ui.text(TS_BODY_STRONG, t("Perspektive"));
    row(app, ui, &[10, 11, 12]);
    row(app, ui, &[13, 14]);
    hit
}

/// Start › Formenarten › Effekte
pub(crate) fn effects_flyout(app: &mut Diagrammer, ui: &mut Ui, pid: u32) {
    if ui.flyout_begin(pid, 0) {
        ui.text(TS_BODY_STRONG, t("Schatten"));
        let n = now(app);
        if let Some(k) = gallery(app, ui, ID_FLY_TILES, current(&n)) {
            apply(app, ui, k);
            ui.popup_close();
        }
        ui.menu_sep();
        if ui.menu_item(ID + 0x20, crate::commands::label(FORMAT_SHADOW)) & EV_ACT != 0 {
            ui.popup_close();
            ui.cmd_run(FORMAT_SHADOW, 0);
        }
        // the effects of P3, greyed
        for (k, s) in ["Spiegelung", "Leuchten", "Weiche Kanten", "Abschrägung", "3D-Drehung"].iter().enumerate() {
            ui.next_flags(ST_DISABLED);
            ui.menu_item(ID + 0x21 + k as u32, t(s));
        }
    }
    ui.flyout_end();
}

// ---------------------------------------------------------------- the pane

fn label(ui: &mut Ui, s: &str) {
    ui.next_size(110, 0);
    ui.text(TS_BODY, s);
}

// a number row: the value shown, the formula written on a change
fn number(ui: &mut Ui, id: u32, name: &str, v: f64, rf: &RangeF, unit: &str) -> Option<f64> {
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    label(ui, name);
    let mut x = diagram_core::formula::math::round(v * 100.0) / 100.0;
    let before = x;
    ui.next_size(90, 0);
    let ev = ui.number_box_f(id, &mut x, rf);
    ui.text(TS_BODY, unit);
    ui.box_end();
    ((ev & EV_COMMIT != 0 || (ev & EV_ACT != 0 && ui.focused() != id)) && (x - before).abs() > 1e-9).then_some(x)
}

/// Shape formatieren › Effekte › Schatten
pub(crate) fn pane(app: &mut Diagrammer, ui: &mut Ui) {
    ui.spacer(6);
    ui.text(TS_BODY_STRONG, t("Schatten"));
    ui.spacer(2);
    let n = now(app);
    let cur = current(&n);
    // Voreinstellungen: the presets' flyout; the current one named under it
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    label(ui, t("Voreinstellungen"));
    ui.next_size(-1, 28);
    if ui.dropdown_button(ID_PRESETS, t("Voreinstellungen")) & EV_ACT != 0 {
        ui.popup_open(ID_POPUP);
    }
    ui.box_end();
    if ui.flyout_begin(ID_POPUP, 0) {
        if let Some(k) = gallery(app, ui, ID_TILES, cur) {
            apply(app, ui, k);
            ui.popup_close();
        }
    }
    ui.flyout_end();
    let shown = match cur {
        Some(k) => preset(k).map_or(t("Kein Schatten"), |p| t(p.name)),
        None => t("Benutzerdefiniert"),
    };
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    label(ui, "");
    ui.text(TS_CAPTION | TX_SECONDARY, shown);
    ui.box_end();
    if !n.on {
        return;
    }
    // Farbe: the colour menu (format_menus writes it, JD11)
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    label(ui, t("Farbe"));
    let col = fc::color(app, F::Cell("ShdwForegnd"));
    ui.next_size(44, 22);
    if ui.swatch(ID + 0x12, 0xFF00_0000 | col.unwrap_or(0), false) & EV_ACT != 0 {
        ui.popup_open(ID + 0x13);
    }
    ui.tooltip(&col.map_or(String::new(), |c| format!("#{c:06X}")));
    if ui.flyout_begin(ID + 0x13, 0) {
        if let Some(f) = fc::color_menu(app, ui, ID + 0x200, col) {
            fm::set_color(app, ui, Target::Shadow, f);
            ui.popup_close();
        }
    }
    ui.flyout_end();
    ui.box_end();
    // Transparenz
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    label(ui, t("Transparenz"));
    let mut tr = (fc::num(app, F::Cell("ShdwForegndTrans")).unwrap_or(0.0) * 100.0 + 0.5) as i32;
    ui.next_size(-1, 0);
    if ui.slider(ID + 0x14, &mut tr, &Range::new(0, 100, 1, 0)) & EV_COMMIT != 0 {
        fc::set(app, ui, t("Transparenz des Schattens"), &[(F::Cell("ShdwForegndTrans"), guard(format!("{tr}%")))]);
    }
    ui.next_size(44, 0);
    ui.text(TS_BODY, &format!("{tr} %"));
    ui.box_end();
    // (a lower bound above 0 made the box add it to a typed value: 0 here, 1 % at least below)
    if let Some(v) = number(ui, ID + 0x15, t("Größe"), n.size, &RangeF::new(0.0, 200.0, 1.0, 0, 0), "%") {
        fc::set(app, ui, t("Schatten"), &[(F::Cell("ShapeShdwScaleFactor"), guard(format!("{}%", num(v.max(1.0)))))]);
    }
    if let Some(v) = number(ui, ID + 0x16, t("Weichzeichnen"), n.blur, &RangeF::new(0.0, 100.0, 1.0, 1, 0), "pt") {
        fc::set(app, ui, t("Schatten"), &[(F::Cell("ShapeShdwBlur"), guard(format!("{}PT", num(v))))]);
    }
    if let Some(v) = number(ui, ID + 0x17, t("Winkel"), n.dir, &RangeF::new(0.0, 359.9, 1.0, 0, 0), "°") {
        fc::set(app, ui, t("Schatten"), &offsets(v, n.dist));
    }
    if let Some(v) = number(ui, ID + 0x18, t("Abstand"), n.dist, &RangeF::new(0.0, 200.0, 1.0, 1, 0), "pt") {
        fc::set(app, ui, t("Schatten"), &offsets(n.dir, v));
    }
    // Art: Visio's ShapeShdwType (the pane of Visio 16 has no row for it)
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    label(ui, t("Art"));
    let mut kind = n.kind.min(2) as i32;
    let before = kind;
    ui.next_size(-1, 0);
    ui.combobox(ID + 0x19, &mut kind, &[t("Seitenstandard"), t("Einfach"), t("Schräg")]);
    ui.box_end();
    if kind != before && kind >= 0 {
        fc::set(app, ui, t("Schatten"), &[(F::Cell("ShapeShdwType"), guard(format!("{kind}")))]);
    }
    if n.kind == 2 {
        if let Some(v) = number(ui, ID + 0x1A, t("Schrägwinkel"), n.oblique, &RangeF::new(-180.0, 180.0, 5.0, 0, 0), "°") {
            fc::set(app, ui, t("Schatten"), &[(F::Cell("ShapeShdwObliqueAngle"), guard(format!("{}DEG", num(v))))]);
        }
    }
}

// ---------------------------------------------------------------- Seite einrichten › Schatten

/// the page's values into the register (Seite einrichten opens)
pub(crate) fn page_load(app: &mut Diagrammer, page: PageRef) {
    let metric = crate::edit_canvas::metric(app);
    let Some(o) = app.opened.as_ref() else { return };
    let doc = &o.doc;
    let n = |c: &str| doc.sym(c).and_then(|c| doc.resolve(SheetRef::Page(page), &CellAddr::single(c)).num()).filter(|v| v.is_finite());
    let k = if metric { 25.4 } else { 1.0 };
    let round = |v: f64| diagram_core::formula::math::round(v * 1000.0) / 1000.0;
    let kind = match n("ShdwType").unwrap_or(1.0) as i32 {
        2 => 1,
        3 => 2,
        _ => 0,
    };
    let off = [round(n("ShdwOffsetX").unwrap_or(0.125) * k), round(n("ShdwOffsetY").unwrap_or(-0.125) * k)];
    let size = round(n("ShdwScaleFactor").filter(|v| *v > 0.0).unwrap_or(1.0) * 100.0);
    let dir = round(n("ShdwObliqueAngle").unwrap_or(0.0) * 180.0 / core::f64::consts::PI);
    app.more.fmt.shadow.page = PageEdit { page: Some(page), kind, off, size, dir, was: (kind, off, size, dir), metric };
}

/// the register Schatten of Seite einrichten
pub(crate) fn page_tab(app: &mut Diagrammer, ui: &mut Ui) {
    let e = &mut app.more.fmt.shadow.page;
    let row = |ui: &mut Ui, s: &str| {
        ui.next_size(150, 0);
        ui.text(TS_BODY, s);
    };
    ui.text(TS_BODY | TX_SECONDARY | TX_WRAP, t("Der Standardschatten der Seite: Shapes, deren Schattenart „Seitenstandard“ ist, werfen ihn."));
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    row(ui, t("Art"));
    ui.next_size(200, 0);
    ui.combobox(ID_PAGE, &mut e.kind, &[t("Einfach"), t("Schräg"), t("Innen")]);
    ui.box_end();
    ui.text(TS_BODY_STRONG, t("Größe und Position"));
    let unit = if e.metric { "mm" } else { "in" };
    let rl = RangeF::new(-1000.0, 1000.0, if e.metric { 0.5 } else { 0.02 }, 3, 0);
    for (k, name) in [t("Abstand X"), t("Abstand Y")].iter().enumerate() {
        ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
        row(ui, name);
        ui.next_size(100, 0);
        ui.number_box_f(ID_PAGE + 1 + k as u32, &mut e.off[k], &rl);
        ui.text(TS_BODY, unit);
        ui.box_end();
    }
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    row(ui, t("Vergrößerung"));
    ui.next_size(100, 0);
    ui.number_box_f(ID_PAGE + 3, &mut e.size, &RangeF::new(0.0, 1000.0, 5.0, 1, 0));
    e.size = e.size.max(1.0);
    ui.text(TS_BODY, "%");
    ui.box_end();
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    row(ui, t("Richtung"));
    ui.next_size(100, 0);
    ui.next_flags(if e.kind == 1 { 0 } else { ST_DISABLED });
    ui.number_box_f(ID_PAGE + 4, &mut e.dir, &RangeF::new(-360.0, 360.0, 5.0, 1, 0));
    ui.text(TS_BODY, "°");
    ui.box_end();
}

/// OK of Seite einrichten: what changed into the page, one undo step
pub(crate) fn page_commit(app: &mut Diagrammer, ui: &mut Ui) {
    let e = app.more.fmt.shadow.page.clone();
    let Some(page) = e.page else { return };
    if (e.kind, e.off, e.size, e.dir) == e.was {
        return;
    }
    let k = if e.metric { 25.4 } else { 1.0 };
    let unit = if e.metric { Unit::Millimeters } else { Unit::Inches };
    let s = SheetRef::Page(page);
    let cells: [(&str, f64, Option<Unit>); 5] = [
        ("ShdwType", (e.kind + 1) as f64, None),
        ("ShdwOffsetX", e.off[0] / k, Some(unit)),
        ("ShdwOffsetY", e.off[1] / k, Some(unit)),
        ("ShdwScaleFactor", e.size / 100.0, None),
        ("ShdwObliqueAngle", e.dir * core::f64::consts::PI / 180.0, Some(Unit::Degrees)),
    ];
    let Some(o) = app.opened.as_mut() else { return };
    let _ = edit_doc::edit(o, t("Schatten"), true, |tx, eng| {
        for (c, v, u) in cells {
            let a = tx.single(c);
            tx.set_constant(s, &a, Value::Num(v), u)?;
        }
        eng.recalc(tx, &[s])?;
        Ok(())
    });
    app.more.fmt.shadow.page.page = None;
    ui.repass();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_for_formulas() {
        assert_eq!(num(2.1213203), "2.1213");
        assert_eq!(num(-0.00001), "0");
        assert_eq!(num(3.0), "3");
    }
}

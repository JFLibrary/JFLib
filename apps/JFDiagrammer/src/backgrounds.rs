// backgrounds -- (JD22 pages) Entwurf › Hintergründe and Rahmen und Titel as galleries (PG-09, PG-10,
// RW-07, RW-08): own motifs in the NetLab style on a background page as Visio 16 writes it; Hintergrundfarbe
// and the page shadow (PG-08); a page's size dragged at its edge with Ctrl (PG-14); the page's
// view state ViewScale / ViewCenterX / ViewCenterY (PG-13); the page's own shape data (PG-12)
//
// Its commands are ids 0x2200 .. 0x223F in commands.rs; owned_cmds.rs asks this module for them.
//
//   flyout(app, ui, pid)       Hintergründe / Rahmen und Titel: the motifs of the hidden stencil
//                              (stencils/backgrounds, STENCIL) as tiles in the design of the page
//                              shown, the one on the page checked; a click puts it on the page's
//                              background page (diagram_core::background::apply), a right click
//                              offers Auf aktuelle Seite anwenden / Auf alle Seiten anwenden; then
//                              Kein Hintergrund (Kein Rahmen und Titel) and Hintergrundfarbe ▸ (the
//                              design's colours, Weitere Farben ...)
//   run(app, ui, id)           BG_NONE, BORDER_NONE: the motif off; BG_COLOR: Weitere Farben for
//                              the background (the submenu is the flyout's)
//   available(app, id)         a drawing open; Kein …, Hintergrundfarbe: a motif of that kind on
//                              the page's background page
//   after_edit(tx, eng)        edit_doc::edit after a finished step: a background page with a
//                              motif takes the size of the largest page using it again
//   frame(app, ui)             the dialog Weitere Farben, the page shadow's option, the page's
//                              view state (view.rs)
//   page_shadow(app)           (PG-08) the option Seitenschatten anzeigen (section `pages`)
//   view::*                    (PG-13) a page's ViewScale / ViewCenterX / ViewCenterY read when
//                              it is shown and written when the user changed its view
//   edge::*                    (PG-14) Ctrl + drag at a page's edge: that page's size
//
// What the app does, and why (the library's side and Visio's rules: diagram_core::background):
// * The motif goes onto the background page of the page shown; a page without one gets
//   "VHintergrund-n" (NameU "VBackground-n", Visio's name for the gallery's page; the German
//   Name is Annahme), assigned to that page only.  The page shown stays shown (Visio shows the
//   foreground page; the new background page appears as a tab at the end).
// * Hintergrundfarbe colours the background's first part (the motifs' Base) with the colour
//   menu's formula (THEMEGUARD(THEMEVAL(...)), a shade through MSOTINT, a fixed colour as
//   THEMEGUARD(RGB(...))), so a design keeps it.  Annahme until the Visio check: Visio's
//   Background Color sets the same cell of its background shape.
// * The tiles show each motif on an A4 landscape page in the design and variant of the page
//   shown (its theme part from the drawing), kept per motif, design, variant and size.

mod edge;
mod view;

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::background::{self as bgm, Kind};
use diagram_core::design::apply::{self as design_apply, Scope};
use diagram_core::formula::Engine;
use diagram_core::instance::MasterTexts;
use diagram_core::render::Options;
use diagram_core::{structure, DocKind, Document, EditError, MasterRef, Owner, PageRef, SheetRef, Transaction, Value};
use diagram_io::vsdx::{self, Measure};
use diagram_view::PageView;
use gfx::Surface;
use ui::i18n::{t, tf};
use ui::*;

use crate::commands::*;
use crate::Diagrammer;

pub(crate) use edge::edge_drag;
pub(crate) use view::before_save;

/// the hidden stencil of the motifs (stencils/backgrounds, written by stencils/make_pages.py)
pub(crate) const STENCIL: &str = "backgrounds";

/// (PG-08) Seitenschatten anzeigen (on: the shadow under the page's sheet, as before JD22)
pub(crate) const PAGE_SHADOW: base::settings::Key<bool> = base::settings::Key::bool("pages.page_shadow", true).label("Seitenschatten anzeigen");

const ID_BG_TILES: u32 = 0xC000;
const ID_BT_TILES: u32 = 0xC040;
const ID_TILE_MENU: u32 = 0xC080;
const ID_COLOR_SUB: u32 = 0xC0C0;
const ID_MORE: u32 = 0xC0C2;
const ID_COLORS: u32 = 0xC100;
const ID_MORE_DLG: u32 = 0xC200;

/// the module's state (Diagrammer::more)
#[derive(Default)]
pub(crate) struct State {
    /// the tiles: key, picture
    thumbs: Vec<(u64, Rc<Surface>)>,
    /// the tile a right click chose: kind, master NameU
    menu_for: Option<(Kind, String)>,
    /// Hintergrundfarbe's submenu opens in the next pass
    color_sub: bool,
    /// Weitere Farben: the dialog, its colour
    more: Shared<i32>,
    more_argb: u32,
    /// (PG-08) the option as last seen (a change draws the pages again)
    shadow_seen: Option<bool>,
    /// (PG-13) the pages' views
    pub views: view::Views,
    /// (PG-14) the page edge being dragged
    pub edge: edge::EdgeState,
}

/// the command is this module's and works
pub(crate) fn owns(id: u32) -> bool {
    matches!(id, BACKGROUNDS | BORDERS | BG_COLOR | BG_NONE | BORDER_NONE)
}

/// run one of this module's commands -> handled
pub(crate) fn run(app: &mut Diagrammer, ui: &mut Ui, id: u32) -> bool {
    match id {
        BG_NONE => remove(app, ui, Kind::Background),
        BORDER_NONE => remove(app, ui, Kind::Border),
        BG_COLOR => open_more(app, ui),
        // the galleries are their flyouts
        BACKGROUNDS | BORDERS => {}
        _ => return false,
    }
    true
}

/// the toggle is on
pub(crate) fn checked(_app: &Diagrammer, _id: u32) -> bool {
    false
}

/// the command can run now (true for any other command)
pub(crate) fn available(app: &Diagrammer, id: u32) -> bool {
    if !owns(id) {
        return true;
    }
    let Some(o) = app.opened.as_ref() else { return false };
    let Some(page) = crate::design_gallery::page_shown(app) else { return false };
    let has = |k: Kind| bgm::target(&o.doc, page).is_some_and(|b| !bgm::shapes(&o.doc, b, k).is_empty());
    match id {
        BG_NONE | BG_COLOR => has(Kind::Background),
        BORDER_NONE => has(Kind::Border),
        _ => source(app).is_some(),
    }
}

/// (PG-08) the page shadow is shown
pub(crate) fn page_shadow(app: &Diagrammer) -> bool {
    app.opts.get(&PAGE_SHADOW)
}

/// once a pass: dialogs, overlays
pub(crate) fn frame(app: &mut Diagrammer, ui: &mut Ui) {
    more_dialog(app, ui);
    // (PG-08) the option changed: the pages are drawn again
    let sh = page_shadow(app);
    if app.more.bg.shadow_seen.is_some_and(|s| s != sh) {
        if let Some(o) = app.opened.as_mut() {
            o.ed.rev = o.ed.rev.wrapping_add(1);
        }
        ui.repass();
    }
    app.more.bg.shadow_seen = Some(sh);
    view::frame(app, ui);
}

/// edit_doc::edit after a finished step: the background pages of the pages it touched take the
/// size of the largest page using them (Visio: "the background page takes the size of the
/// largest drawing page using it")
pub(crate) fn after_edit(tx: &mut Transaction, eng: &mut Engine) -> Result<(), EditError> {
    let touched = tx.sheets();
    bgm::follow(tx, eng, &touched)
}

// ---------------------------------------------------------------- the motifs

/// the motifs' stencil (the hidden built-in one)
fn source(app: &Diagrammer) -> Option<&Document> {
    app.stencils
        .loaded
        .iter()
        .find(|l| matches!(l.origin, crate::stencils::Origin::Builtin(k) if crate::stencils::BUILTIN.get(k).is_some_and(|b| b.file == STENCIL)))
        .map(|l| &l.doc)
}

/// the motifs of a kind: master and NameU, in the stencil's order
fn motifs(src: &Document, kind: Kind) -> Vec<(MasterRef, String)> {
    src.masters()
        .filter(|&m| src.master(m).and_then(|x| x.master_shape()).is_some_and(|slot| structure::has_category(src, diagram_core::ShapeRef { owner: Owner::Master(m), slot }, kind.category())))
        .map(|m| (m, MasterTexts::of(src, m).name_u))
        .collect()
}

/// the NameU of the master of the motif of that kind on the page's background page
fn current(app: &Diagrammer, kind: Kind) -> Option<String> {
    let o = app.opened.as_ref()?;
    let page = crate::design_gallery::page_shown(app)?;
    let back = bgm::target(&o.doc, page)?;
    let s = *bgm::shapes(&o.doc, back, kind).first()?;
    let m = o.doc.master_of(s)?;
    Some(MasterTexts::of(&o.doc, m).name_u)
}

/// "VHintergrund-n" in the UI's language and "VBackground-n", n the smallest no page has
fn free_names(doc: &Document) -> (String, String) {
    let used = |s: &str| doc.pages().any(|p| doc.page(p).is_some_and(|pg| [pg.header.name, pg.header.name_u].iter().flatten().any(|n| doc.str(*n).eq_ignore_ascii_case(s))));
    for n in 1..100_000u32 {
        let num = format!("{n}");
        let (local, uni) = (tf("VHintergrund-{}", &[&num]), format!("{}{n}", bgm::PAGE_PREFIX));
        if !used(&local) && !used(&uni) {
            return (local, uni);
        }
    }
    (String::from("?"), String::from("?"))
}

fn label(kind: Kind) -> &'static str {
    match kind {
        Kind::Background => crate::commands::label(BACKGROUNDS),
        Kind::Border => crate::commands::label(BORDERS),
    }
}

// after a step that may have made a background page: the tabs again, the page shown stays
fn keep_page(app: &mut Diagrammer, ui: &mut Ui, page: PageRef) {
    if let Some(o) = app.opened.as_mut() {
        let tabs = crate::pages::tabs_of(&o.doc);
        if let Some(k) = tabs.iter().position(|t| t.page == page) {
            o.set_tabs(tabs);
            app.page_tab = k as i32;
        }
    }
    crate::pages::sync(app);
    ui.repass();
}

/// a motif onto the page shown (all: onto every foreground page; the pages without a background
/// page share one)
fn apply(app: &mut Diagrammer, ui: &mut Ui, kind: Kind, name_u: &str, all: bool) {
    let Some(page) = crate::design_gallery::page_shown(app) else { return };
    let lang = crate::cmds_text::lang_col();
    let Some(src) = app.stencils.loaded.iter().find(|l| matches!(l.origin, crate::stencils::Origin::Builtin(k) if crate::stencils::BUILTIN.get(k).is_some_and(|b| b.file == STENCIL))).map(|l| &l.doc) else { return };
    let Some(m) = motifs(src, kind).into_iter().find(|x| x.1 == name_u).map(|x| x.0) else { return };
    let Some(o) = app.opened.as_mut() else { return };
    let names = free_names(&o.doc);
    let pages: Vec<PageRef> = if all { o.doc.foreground_pages().collect() } else { alloc::vec![page] };
    let _ = crate::edit_doc::edit(o, label(kind), true, |tx, eng| {
        let mut shared: Option<PageRef> = None;
        let mut done: Vec<PageRef> = Vec::new();
        // the page shown first: a new background page is its own
        let mut order = pages.clone();
        if let Some(i) = order.iter().position(|p| *p == page) {
            order.swap(0, i);
        }
        for p in order {
            match bgm::target(tx.doc(), p) {
                Some(b) if done.contains(&b) => continue,
                Some(b) => {
                    bgm::apply(tx, eng, p, src, m, kind, (&names.0, &names.1), lang)?;
                    done.push(b);
                }
                None => match shared {
                    Some(b) => {
                        tx.set_background(p, Some(b))?;
                        bgm::fit(tx, eng, b)?;
                    }
                    None => {
                        bgm::apply(tx, eng, p, src, m, kind, (&names.0, &names.1), lang)?;
                        shared = tx.doc().background_of(p);
                        done.extend(shared);
                    }
                },
            }
        }
        Ok(())
    });
    keep_page(app, ui, page);
}

/// Kein Hintergrund / Kein Rahmen und Titel
fn remove(app: &mut Diagrammer, ui: &mut Ui, kind: Kind) {
    let Some(page) = crate::design_gallery::page_shown(app) else { return };
    let Some(o) = app.opened.as_mut() else { return };
    let id = if kind == Kind::Background { BG_NONE } else { BORDER_NONE };
    let _ = crate::edit_doc::edit(o, crate::commands::label(id), true, |tx, eng| bgm::remove(tx, eng, page, kind));
    keep_page(app, ui, page);
}

/// Hintergrundfarbe: the background's colour part gets `formula`
fn set_color(app: &mut Diagrammer, ui: &mut Ui, formula: &str) {
    let Some(page) = crate::design_gallery::page_shown(app) else { return };
    let Some(o) = app.opened.as_mut() else { return };
    let _ = crate::edit_doc::edit(o, crate::commands::label(BG_COLOR), true, |tx, eng| bgm::set_color(tx, eng, page, formula));
    ui.repass();
}

// ---------------------------------------------------------------- the tiles

fn hash(text: &str, extra: &[u32]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes().chain(extra.iter().flat_map(|v| v.to_le_bytes())) {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// the small drawing of a tile: the motif on an A4 landscape page in a design (number, theme
/// part, variant)
pub(crate) fn sample(src: &Document, m: MasterRef, design: Option<(u32, &[u8], u32)>) -> Option<Document> {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let page = doc.pages().next()?;
    let mut eng = Engine::new();
    let mut tx = doc.transaction("");
    let ps = SheetRef::Page(page);
    for (c, v) in [("PageWidth", 297.0 / 25.4), ("PageHeight", 210.0 / 25.4)] {
        let a = tx.single(c);
        tx.force_constant(ps, &a, Value::Num(v), Some(diagram_core::Unit::Millimeters)).ok()?;
    }
    if let Some((id, part, variant)) = design {
        design_apply::apply(&mut tx, &mut eng, id, part, Scope::All, variant).ok()?;
    }
    let local = diagram_core::instance::import_master(&mut tx, src, m).ok()?;
    let s = diagram_core::instance::place(&mut tx, page, local, 148.5 / 25.4, 105.0 / 25.4, crate::cmds_text::lang_col()).ok()?;
    bgm::reset_scale(&mut tx, s).ok()?;
    let _ = tx.commit();
    let res = eng.calculate(&doc);
    let mut tx = doc.transaction("");
    res.write(&mut tx).ok()?;
    let _ = tx.commit();
    Some(doc)
}

// the tile of motif `nu` (kept)
fn thumb(app: &mut Diagrammer, m: MasterRef, nu: &str, w: i32, h: i32) -> Option<Rc<Surface>> {
    let design: Option<(u32, Vec<u8>, u32)> = (|| {
        let o = app.opened.as_ref()?;
        let page = crate::design_gallery::page_shown(app)?;
        let (id, variant) = design_apply::page_design(&o.doc, page)?;
        let k = design_apply::find_part(&o.doc, id)?;
        Some((id, o.doc.themes.get(k)?.data.clone(), variant))
    })();
    let key = hash(nu, &[design.as_ref().map_or(0, |d| d.0), design.as_ref().map_or(9, |d| d.2), design.as_ref().map_or(0, |d| d.1.len() as u32), w as u32, h as u32]);
    if let Some((_, s)) = app.more.bg.thumbs.iter().find(|(k, _)| *k == key) {
        return Some(s.clone());
    }
    let doc = sample(source(app)?, m, design.as_ref().map(|d| (d.0, d.1.as_slice(), d.2)))?;
    let page = doc.pages().next()?;
    let mut fonts = app.fonts.clone();
    let mut v = PageView::new(&doc, page, &mut fonts, &Options::default());
    let sf = Rc::new(v.render(w.max(8) as u32, h.max(8) as u32));
    if app.more.bg.thumbs.len() > 64 {
        app.more.bg.thumbs.remove(0);
    }
    app.more.bg.thumbs.push((key, sf.clone()));
    Some(sf)
}

// the tiles of a kind, four in a row
fn tiles(app: &mut Diagrammer, ui: &mut Ui, kind: Kind) {
    let Some(src) = source(app) else { return };
    let list = motifs(src, kind);
    let lang = crate::cmds_text::lang_col();
    let names: Vec<String> = list.iter().map(|(m, _)| String::from(MasterTexts::of(src, *m).name(lang))).collect();
    let on = current(app, kind);
    let (w, h) = (ui.dp(84), ui.dp(60));
    let base = if kind == Kind::Background { ID_BG_TILES } else { ID_BT_TILES };
    for (row, chunk) in list.chunks(4).enumerate() {
        ui.box_begin(0, BOX_H, 4);
        for (j, (m, nu)) in chunk.iter().enumerate() {
            let k = row * 4 + j;
            let Some(sf) = thumb(app, *m, nu, w, h) else { continue };
            ui.next_size(96, 92);
            ui.next_flags(if on.as_deref() == Some(nu.as_str()) { ST_CHECKED } else { 0 });
            let ev = ui.ribbon_image_tile(base + k as u32, &names[k], &sf, k as u32);
            if ev & EV_ACT != 0 {
                ui.popup_close();
                apply(app, ui, kind, nu, false);
            }
            if ev & EV_RCLICK != 0 {
                app.more.bg.menu_for = Some((kind, nu.clone()));
                let (mx, my) = ui.mouse();
                ui.popup_open_at(ID_TILE_MENU, mx, my);
            }
        }
        ui.box_end();
    }
}

// a command as a row of the flyout
fn row(app: &mut Diagrammer, ui: &mut Ui, id: u32) {
    ui.next_flags(if crate::commands::usable(app, id) { 0 } else { ST_DISABLED });
    if ui.menu_item(id, crate::commands::label(id)) & EV_ACT != 0 {
        ui.popup_close();
        ui.cmd_run(id, 0);
    }
}

/// the flyout of ribbon menu `pid`, when this module draws it -> drawn
pub(crate) fn flyout(app: &mut Diagrammer, ui: &mut Ui, pid: u32) -> bool {
    let kind = match pid {
        BACKGROUNDS => Kind::Background,
        BORDERS => Kind::Border,
        _ => return false,
    };
    if kind == Kind::Background && core::mem::take(&mut app.more.bg.color_sub) {
        ui.popup_open(ID_COLOR_SUB);
    }
    if ui.flyout_begin(pid, 0) {
        tiles(app, ui, kind);
        ui.menu_sep();
        if kind == Kind::Background {
            row(app, ui, BG_NONE);
            ui.menu_sep();
            ui.next_icon(IC_CHEV_RIGHT);
            ui.next_flags(if crate::commands::usable(app, BG_COLOR) { 0 } else { ST_DISABLED });
            if ui.menu_item(ID_COLOR_SUB + 1, crate::commands::label(BG_COLOR)) & EV_ACT != 0 {
                app.more.bg.color_sub = true;
                ui.repass();
            }
        } else {
            row(app, ui, BORDER_NONE);
        }
    }
    ui.flyout_end();
    // a tile's menu
    if ui.flyout_begin(ID_TILE_MENU, 0) {
        for (k, (all, text)) in [(false, t("Auf aktuelle Seite anwenden")), (true, t("Auf alle Seiten anwenden"))].into_iter().enumerate() {
            if ui.menu_item(ID_TILE_MENU + 1 + k as u32, text) & EV_ACT != 0 {
                ui.popup_close();
                if let Some((kind, nu)) = app.more.bg.menu_for.take() {
                    apply(app, ui, kind, &nu, all);
                }
            }
        }
    }
    ui.flyout_end();
    // Hintergrundfarbe ▸
    if kind == Kind::Background {
        if ui.flyout_begin(ID_COLOR_SUB, 0) {
            let current = color_now(app);
            if let Some(f) = crate::format_cells::color_menu(app, ui, ID_COLORS, current) {
                set_color(app, ui, &f);
                ui.popup_close();
            }
            ui.menu_sep();
            if ui.menu_item(ID_MORE, &format!("{}…", t("Weitere Farben"))) & EV_ACT != 0 {
                ui.popup_close();
                open_more(app, ui);
            }
        }
        ui.flyout_end();
    }
    true
}

// the background's colour now (its base part's fill), for the colour menu's check mark
fn color_now(app: &Diagrammer) -> Option<u32> {
    let o = app.opened.as_ref()?;
    let page = crate::design_gallery::page_shown(app)?;
    let back = bgm::target(&o.doc, page)?;
    let s = *bgm::shapes(&o.doc, back, Kind::Background).first()?;
    let b = bgm::base(&o.doc, s);
    let c = o.doc.sym("FillForegnd")?;
    match o.doc.resolve(SheetRef::Shape(b), &diagram_core::CellAddr::single(c)).value() {
        Value::Num(n) => {
            let n = n as u32;
            Some(n & 0xFF_FFFF)
        }
        Value::Text(s) => {
            let s = o.doc.str(s).trim_start_matches('#');
            u32::from_str_radix(s, 16).ok()
        }
        Value::Absent => None,
    }
}

// ---------------------------------------------------------------- Weitere Farben

fn open_more(app: &mut Diagrammer, ui: &mut Ui) {
    if !available(app, BG_COLOR) {
        return;
    }
    app.more.bg.more_argb = 0xFF00_0000 | color_now(app).unwrap_or(0xDCE8F5);
    app.more.bg.more.set(1);
    ui.repass();
}

fn more_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    let open = app.more.bg.more.clone();
    if !ui.dialog_begin(ID_MORE_DLG, t("Weitere Farben"), &open) {
        return;
    }
    let mut c = app.more.bg.more_argb;
    ui.next_size(320, 260);
    ui.color_picker_ex(ID_MORE_DLG + 1, &mut c, CP_FIELDS);
    app.more.bg.more_argb = c;
    let r = ui.dialog_buttons(Some(t("OK")), None, Some(t("Abbrechen")));
    ui.dialog_end();
    if r == DLG_PRIMARY {
        let rgb = c & 0xFF_FFFF;
        crate::format_cells::used(app, rgb);
        let f = format!("THEMEGUARD(RGB({},{},{}))", (rgb >> 16) & 255, (rgb >> 8) & 255, rgb & 255);
        set_color(app, ui, &f);
    }
    if r != DLG_NONE {
        app.more.bg.more.set(0);
    }
}

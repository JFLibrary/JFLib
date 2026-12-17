// orgchart_styles -- (JD49, RK-04) Organigramm › Shapes: the eleven organization chart styles of
// Geschäft › Organigramm (SH-045 to SH-055, the stencils org_* and SH-049's orgchart) as a gallery
// of pictures; a style chosen swaps the masters of the cards for that style's masters of the same
// kinds (diagram_core::orgchart::set_design), one undo step
//
//   STYLES                   the styles: their key (User.JFD_OrgDesign), stencil, command; Karten first
//   Looks                    the gallery's pictures (kept)
//   gallery(app, ui, h)      the first SHOWN styles in the ribbon and ▾ (every style)
//   available(app, id)       a style can be chosen while the page (or the selection) has cards of ours
//   checked(app, id)         every card the style would act on is in that style
//   run(app, ui, id)         a style's command: apply
//   load(app, key)           the built-in stencil of a style read (they are read when needed,
//                            stencils::ORGSTYLES) -> its key in the Shapes panel
//
// What it acts on, as Visio's gallery does: the selected cards, without cards selected every card of
// the page; Visio's own cards (orgchart::is_own_card) are left alone.  The masters: the drawing's own
// in that style (data::Masters::of_design), the missing kinds taken from the built-in stencil.  The
// cards keep their data, photos, lines, places and sizes (every style has SH-049's size), so the
// layout stays; a card that holds no photo shows the new style's own photo place (a style whose mark
// is the photo's place shows its placeholder).  Karte mit Leiste / mit Band stay SH-049's two forms.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::orgchart::{self, data, Kind};
use diagram_core::render::Options;
use diagram_core::{instance, DocKind, EditError, MasterRef, Owner, ShapeRef, SheetRef, Value};
use diagram_io::vsdx::{self, Measure};
use diagram_view::PageView;
use gfx::Surface;
use ui::i18n::{t, tf};
use ui::*;

use crate::commands::{self, *};
use crate::edit_canvas::{self, key_of};
use crate::stencils::BUILTIN;
use crate::{edit_doc, orgchart_cmds, tc, Diagrammer};

const ID_TILES: u32 = 0x7EB0_0000;
const ID_MORE: u32 = 0x7EB1_0000;
/// the flyout with every style (the gallery's ▾; the gallery's command opens it)
pub(crate) const ID_ALL: u32 = 0x7EB2_0000;
/// the tiles in the ribbon (ribbon.rs gives the gallery their width)
pub(crate) const SHOWN: usize = 3;

/// a style: its key (User.JFD_OrgDesign, "" SH-049's cards), its built-in stencil, its command
pub(crate) struct Style {
    pub key: &'static str,
    pub file: &'static str,
    pub cmd: u32,
}

/// the styles: Karten (SH-049) first, then SH-045 to SH-055 in their order
pub(crate) const STYLES: [Style; 11] = [
    Style { key: "", file: "orgchart", cmd: ORG_DESIGN_CARDS },
    Style { key: "Pips", file: "org_pips", cmd: ORG_DESIGN_PIPS },
    Style { key: "Petals", file: "org_petals", cmd: ORG_DESIGN_PETALS },
    Style { key: "Bound", file: "org_bound", cmd: ORG_DESIGN_BOUND },
    Style { key: "Belt", file: "org_belt", cmd: ORG_DESIGN_BELT },
    Style { key: "Notch", file: "org_notch", cmd: ORG_DESIGN_NOTCH },
    Style { key: "Coin", file: "org_coin", cmd: ORG_DESIGN_COIN },
    Style { key: "Perspective", file: "org_perspective", cmd: ORG_DESIGN_PERSPECTIVE },
    Style { key: "Shape mix", file: "org_shapes", cmd: ORG_DESIGN_SHAPES },
    Style { key: "Stone", file: "org_stone", cmd: ORG_DESIGN_STONE },
    Style { key: "Slate", file: "org_slate", cmd: ORG_DESIGN_SLATE },
];

/// the gallery's pictures: (style, width, height) -> picture
#[derive(Default)]
pub(crate) struct Looks {
    thumbs: Vec<((usize, i32, i32), Rc<Surface>)>,
}

fn index(id: u32) -> Option<usize> {
    STYLES.iter().position(|s| s.cmd == id)
}

/// whether `id` is a style's command or the gallery's
pub(crate) fn owns(id: u32) -> bool {
    id == ORG_DESIGNS || index(id).is_some()
}

/// the built-in stencil of style `k` read (stencils::load_builtin) -> its key in the panel
pub(crate) fn load(app: &mut Diagrammer, k: usize) -> Option<u32> {
    let file = STYLES.get(k)?.file;
    let b = BUILTIN.iter().position(|b| b.file == file)?;
    crate::stencils::load_builtin(app, b)
}

/// the index of the style named `key` (User.JFD_OrgDesign; "" Karten)
pub(crate) fn of_key(key: &str) -> Option<usize> {
    STYLES.iter().position(|s| orgchart::same_design(s.key, key))
}

// the cards a style acts on: the selected cards of ours, else every card of ours on the page
fn targets(app: &Diagrammer) -> Vec<ShapeRef> {
    let (Some(ch), Some(o)) = (orgchart_cmds::chart(app), app.opened.as_ref()) else { return Vec::new() };
    let sel: Vec<ShapeRef> = edit_canvas::selected(app).into_iter().filter(|s| ch.cards.contains(s)).collect();
    let all = if sel.is_empty() { ch.cards.clone() } else { sel };
    all.into_iter().filter(|&s| orgchart::is_own_card(&o.doc, s)).collect()
}

/// whether a command can run now
pub(crate) fn available(app: &Diagrammer, id: u32) -> bool {
    if !owns(id) {
        return true;
    }
    !targets(app).is_empty()
}

/// whether a style's command shows as checked: every card it would act on is in that style
pub(crate) fn checked(app: &Diagrammer, id: u32) -> bool {
    let (Some(k), Some(o)) = (index(id), app.opened.as_ref()) else { return false };
    let cards = targets(app);
    !cards.is_empty() && cards.iter().all(|&s| orgchart::same_design(&orgchart::design(&o.doc, s), STYLES[k].key))
}

/// a command of the gallery: the style; the gallery's own opens its flyout
pub(crate) fn run(app: &mut Diagrammer, ui: &mut Ui, id: u32) {
    if id == ORG_DESIGNS {
        crate::cmds_shell::open_menu(app, ui, id);
        return;
    }
    if let Some(k) = index(id) {
        apply(app, ui, k);
    }
}

/// the cards the style acts on in style `k`: the masters of the drawing in that style, the
/// missing kinds from the built-in stencil (one undo step); the cards selected before stay selected
pub(crate) fn apply(app: &mut Diagrammer, ui: &mut Ui, k: usize) {
    let Some(page) = app.model.page else { return };
    let cards = targets(app);
    if cards.is_empty() {
        return;
    }
    let style = &STYLES[k];
    let name = commands::label(style.cmd);
    let stencil = load(app, k);
    let selected = edit_canvas::selected(app);
    let lang = crate::stencils::lang();
    let Some(o) = app.opened.as_mut() else { return };
    let src = stencil.and_then(|key| app.stencils.get(key)).map(|l| &l.doc);
    let local = data::Masters::of_design(&o.doc, style.key);
    let kinds: Vec<Kind> = {
        let mut v: Vec<Kind> = cards.iter().filter_map(|&c| orgchart::kind(&o.doc, c)).collect();
        v.sort();
        v.dedup();
        v
    };
    let r = edit_doc::edit(o, t("Organigramm-Stil"), true, |tx, eng| {
        let mut masters = local.cards.clone();
        if let Some(src) = src {
            let theirs = data::Masters::of(src);
            for &kind in &kinds {
                if masters.contains_key(&kind) {
                    continue;
                }
                if let Some(&m) = theirs.cards.get(&kind) {
                    let mine: MasterRef = instance::import_master(tx, src, m)?;
                    masters.insert(kind, mine);
                }
            }
        }
        if masters.is_empty() {
            return Err(EditError::NoMaster);
        }
        let new = orgchart::set_design(tx, eng, &cards, &masters, style.key, lang)?;
        edit_canvas::follow(tx, eng, Owner::Page(page), &new)?;
        Ok(new)
    });
    match r {
        Ok(new) => {
            // the selection: the cards that were selected, in their new form
            if !selected.is_empty() {
                let keys: Vec<u64> = match app.opened.as_ref() {
                    Some(o) => selected.iter().filter(|s| o.doc.shape(**s).is_some_and(|x| !x.is_deleted())).chain(new.iter()).map(|&s| key_of(s)).collect(),
                    None => Vec::new(),
                };
                app.se.select(&keys);
            }
            ui.announce(&tf("Karten im Stil „{}“: {}", &[name, &format!("{}", new.len())]), LIVE_POLITE);
        }
        Err(e) => app.error = Some((String::from(t("Der Organigramm-Stil lässt sich nicht ändern.")), format!("{e:?}"))),
    }
    ui.repass();
}

// ---------------------------------------------------------------- pictures

fn set_num(tx: &mut diagram_core::Transaction, sheet: SheetRef, name: &str, v: f64) -> Result<(), EditError> {
    let a = tx.single(name);
    tx.force_constant(sheet, &a, Value::Num(v), None)
}

// a picture of style k's Führung card, w x h pixels (kept)
fn thumb(app: &mut Diagrammer, k: usize, w: i32, h: i32) -> Option<Rc<Surface>> {
    let key = (k, w, h);
    if let Some((_, s)) = app.org.looks.thumbs.iter().find(|(x, _)| *x == key) {
        return Some(s.clone());
    }
    let stencil = load(app, k)?;
    let src = &app.stencils.get(stencil)?.doc;
    let m = data::Masters::of(src).cards.get(&Kind::Executive).copied()?;
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Us);
    let page = doc.pages().next()?;
    let mut eng = Engine::new();
    let mut tx = doc.transaction("");
    let ps = SheetRef::Page(page);
    set_num(&mut tx, ps, "PageWidth", 2.2).ok()?;
    set_num(&mut tx, ps, "PageHeight", 2.2 * f64::from(h) / f64::from(w.max(1))).ok()?;
    let local = instance::import_master(&mut tx, src, m).ok()?;
    let s = instance::place(&mut tx, page, local, 1.1, 1.1 * f64::from(h) / f64::from(w.max(1)), crate::stencils::lang()).ok()?;
    let mut sheets = alloc::vec![SheetRef::Shape(s)];
    if let Some(sh) = tx.doc().shape(s) {
        sheets.extend(sh.children().map(SheetRef::Shape));
    }
    eng.recalc(&mut tx, &sheets).ok()?;
    let _ = tx.commit();
    let mut fonts = app.fonts.clone();
    let mut v = PageView::new(&doc, page, &mut fonts, &Options::default());
    let sf = Rc::new(v.render(w.max(8) as u32, h.max(8) as u32));
    if app.org.looks.thumbs.len() > 64 {
        app.org.looks.thumbs.remove(0);
    }
    app.org.looks.thumbs.push((key, sf.clone()));
    Some(sf)
}

fn tile_size(ui: &Ui) -> (i32, i32) {
    (ui.dp(48), ui.dp(44))
}

// the style the tiles mark: the one every card the gallery acts on is in
fn current(app: &Diagrammer) -> Option<usize> {
    STYLES.iter().position(|s| checked(app, s.cmd))
}

/// Organigramm › Shapes in the ribbon: the first SHOWN styles and ▾ (every style)
pub(crate) fn gallery(app: &mut Diagrammer, ui: &mut Ui, height: i32) {
    let on = !targets(app).is_empty();
    let cur = current(app);
    let (w, h) = tile_size(ui);
    ui.box_begin(0, BOX_H | BOX_FIXED, 2);
    for k in 0..SHOWN {
        let Some(sf) = thumb(app, k, w, h) else { continue };
        ui.next_size(56, height);
        ui.next_flags(if cur == Some(k) { ST_CHECKED } else { 0 } | if on { 0 } else { ST_DISABLED });
        let ev = ui.ribbon_image_tile(ID_TILES + k as u32, commands::label(STYLES[k].cmd), &sf, k as u32);
        ui.tooltip(&commands::tip(ui, STYLES[k].cmd));
        if on && ev & EV_ACT != 0 {
            apply(app, ui, k);
        }
    }
    ui.next_size(16, height);
    ui.next_flags(if on { 0 } else { ST_DISABLED });
    if ui.icon_button(ID_MORE, IC_CHEV_DOWN, t("Alle Organigramm-Stile")) & EV_ACT != 0 {
        ui.popup_open(ID_ALL);
    }
    ui.box_end();
    all_styles(app, ui);
}

// the flyout of ▾: every style, four in a row
fn all_styles(app: &mut Diagrammer, ui: &mut Ui) {
    if ui.flyout_begin(ID_ALL, 0) {
        let cur = current(app);
        let (w, h) = tile_size(ui);
        ui.text(TS_CAPTION | TX_SECONDARY, tc("Stile|Organigramm"));
        let mut hit = None;
        for row in (0..STYLES.len()).collect::<Vec<usize>>().chunks(4) {
            ui.box_begin(0, BOX_H, 2);
            for &k in row {
                let Some(sf) = thumb(app, k, w, h) else { continue };
                ui.next_size(56, 66);
                ui.next_flags(if cur == Some(k) { ST_CHECKED } else { 0 });
                if ui.ribbon_image_tile(ID_ALL + 0x10 + k as u32, commands::label(STYLES[k].cmd), &sf, k as u32) & EV_ACT != 0 {
                    hit = Some(k);
                }
            }
            ui.box_end();
        }
        if let Some(k) = hit {
            ui.popup_close();
            apply(app, ui, k);
        }
    }
    ui.flyout_end();
}

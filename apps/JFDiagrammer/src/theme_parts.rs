// theme_parts -- (JD22 designs) the variants' own menus Farben, Effekte, Verbinder, Schriftarten and
// Verzierung (TH-05, RW-06): a part of another design on the page, own colour sets, the
// embellishment level
//
// Its commands are ids 0x2280 .. 0x22BF in commands.rs; owned_cmds.rs asks this module for them.
// It also runs the menu buttons Farben, Effekte, Verbinder, Schriftarten and Verzierung of the
// group Varianten (their command opens their menu, cmds_shell::open_menu).
//
//   Farben ▸        the colour schemes of every design on offer as colour strips (the seven
//                   colours of the page's variant): own colour sets (Benutzerdefiniert, the
//                   settings' and the file's), the file's designs, JFDiagrammer's (NetLab,
//                   Kontur, Kontrast), the saved ones; then Neue Designfarben erstellen ...
//   Effekte ▸       the format schemes, as the small drawing of the design gallery with them
//   Verbinder ▸     the connector schemes, the same way
//   Schriftarten ▸  the font schemes as rows (name: typeface)
//   Verzierung ▸    Automatisch, Niedrig, Mittel, Hoch (EMB_*; the page's EmbellishmentIndex
//                   0 .. 3, checked at the page's level)
// A click applies to every page (as the design gallery does), a tile's menu (right click) to the
// page shown; an own colour set's menu also edits or deletes it.  Each is one undo step
// (diagram_core::design::parts: apply_part, apply_colors, set_embellishment).  The gallery
// marks what the page shown has.  The dialog Neue Designfarben erstellen is colors.rs.
//
// Ids of widgets: 0xC600 .. 0xC8FF (colours 0xC600, effects 0xC680, connectors 0xC700, fonts
// 0xC780, a tile's menu 0xC800, the dialog 0xC810 ...).

mod colors;

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::design::apply::{self, Scope};
use diagram_core::design::parts::{self, ColorSet, Kind};
use diagram_core::render::{Options, ThemeInfo};
use diagram_view::PageView;
use gfx::{Dc, Surface, FMT_PARGB};
use ui::i18n::t;
use ui::*;

use crate::commands::*;
use crate::design_gallery::{self, Kind as From};
use crate::Diagrammer;

const ID_COLORS: u32 = 0xC600;
const ID_EFFECTS: u32 = 0xC680;
const ID_CONNECTORS: u32 = 0xC700;
const ID_FONTS: u32 = 0xC780;
const ID_TILE_MENU: u32 = 0xC800;
const PER_KIND: usize = 0x7F;

/// the module's state (Diagrammer::more)
#[derive(Default)]
pub(crate) struct State {
    /// the thumbnails made (key, picture)
    thumbs: Vec<(u64, Rc<Surface>)>,
    /// the user's colour sets (settings section [themes]) and whether they were read
    sets: Vec<ColorSet>,
    sets_loaded: bool,
    /// the entry and its kind a tile's menu was opened for
    menu_for: Option<(Kind, Entry)>,
    /// the dialog Neue Designfarben erstellen
    dlg: colors::Dialog,
}

// where an entry comes from (the captions of the galleries)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Group {
    /// own colour sets (the settings' and the file's)
    Custom,
    File,
    Own,
    Saved,
}

// what an entry applies
#[derive(Clone)]
enum Choice {
    /// a component of this theme part, its scheme number
    Part(u32, Rc<Vec<u8>>),
    /// an own colour set; whether the settings keep it
    Set(ColorSet, bool),
}

#[derive(Clone)]
struct Entry {
    name: String,
    group: Group,
    choice: Choice,
}

/// the command is this module's and works
pub(crate) fn owns(id: u32) -> bool {
    matches!(id, VAR_COLORS | VAR_EFFECTS | VAR_CONNECTORS | VAR_FONTS | VAR_EMBELLISHMENT | THEME_COLORS_NEW | EMB_AUTO | EMB_LOW | EMB_MEDIUM | EMB_HIGH)
}

/// run one of this module's commands -> handled
pub(crate) fn run(app: &mut Diagrammer, ui: &mut Ui, id: u32) -> bool {
    match id {
        VAR_COLORS | VAR_EFFECTS | VAR_CONNECTORS | VAR_FONTS | VAR_EMBELLISHMENT => crate::cmds_shell::open_menu(app, ui, id),
        THEME_COLORS_NEW => colors::open_new(app, ui),
        EMB_AUTO | EMB_LOW | EMB_MEDIUM | EMB_HIGH => set_embellishment(app, ui, id - EMB_AUTO),
        _ => return false,
    }
    true
}

/// the toggle is on
pub(crate) fn checked(app: &Diagrammer, id: u32) -> bool {
    match id {
        EMB_AUTO | EMB_LOW | EMB_MEDIUM | EMB_HIGH => {
            let Some(o) = app.opened.as_ref() else { return false };
            let Some(p) = design_gallery::page_shown(app) else { return false };
            apply::page_ids(&o.doc, p).is_some() && parts::embellishment(&o.doc, p) == id - EMB_AUTO
        }
        _ => false,
    }
}

/// the command can run now (true for any other command)
pub(crate) fn available(app: &Diagrammer, id: u32) -> bool {
    if !owns(id) {
        return true;
    }
    // a drawing whose page shown has a design
    let Some(o) = app.opened.as_ref() else { return false };
    let Some(p) = design_gallery::page_shown(app) else { return false };
    apply::page_ids(&o.doc, p).is_some()
}

/// once a pass: dialogs, overlays
pub(crate) fn frame(app: &mut Diagrammer, ui: &mut Ui) {
    colors::dialog(app, ui);
}

/// the flyout of ribbon menu `pid`, when this module draws it -> drawn
pub(crate) fn flyout(app: &mut Diagrammer, ui: &mut Ui, pid: u32) -> bool {
    let (kind, base) = match pid {
        VAR_COLORS => (Kind::Colors, ID_COLORS),
        VAR_EFFECTS => (Kind::Effects, ID_EFFECTS),
        VAR_CONNECTORS => (Kind::Connectors, ID_CONNECTORS),
        VAR_FONTS => (Kind::Fonts, ID_FONTS),
        _ => return false,
    };
    if ui.flyout_begin(pid, 0) {
        gallery(app, ui, kind, base);
        if kind == Kind::Colors {
            ui.menu_sep();
            ui.next_flags(if crate::commands::usable(app, THEME_COLORS_NEW) { 0 } else { ST_DISABLED });
            if ui.menu_item(THEME_COLORS_NEW, crate::commands::label(THEME_COLORS_NEW)) & EV_ACT != 0 {
                ui.popup_close();
                ui.cmd_run(THEME_COLORS_NEW, 0);
            }
        }
    }
    ui.flyout_end();
    // the tile menu once a pass: with the gallery it was opened from
    if app.more.theme.menu_for.as_ref().is_some_and(|(k, _)| *k == kind) {
        tile_menu(app, ui);
    }
    true
}

// ---------------------------------------------------------------- what is on offer

fn group_caption(g: Group) -> &'static str {
    match g {
        Group::Custom => t("Benutzerdefiniert"),
        Group::File => t("In dieser Datei"),
        Group::Own => t("JFDiagrammer"),
        Group::Saved => t("Gespeichert"),
    }
}

// the entries of a gallery, in the order of the groups
fn entries(app: &mut Diagrammer, kind: Kind) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    let seen = |out: &Vec<Entry>, id: u32| out.iter().any(|e| matches!(e.choice, Choice::Part(x, _) if x == id));
    if kind == Kind::Colors {
        colors::load(app);
        for s in &app.more.theme.sets {
            out.push(Entry { name: s.name.clone(), group: Group::Custom, choice: Choice::Set(s.clone(), true) });
        }
        if let Some(o) = app.opened.as_ref() {
            for s in parts::file_color_sets(&o.doc) {
                if !out.iter().any(|e| matches!(&e.choice, Choice::Set(x, _) if diagram_core::formula::same_guid(Some(&x.guid), Some(&s.guid)))) {
                    out.push(Entry { name: s.name.clone(), group: Group::Custom, choice: Choice::Set(s, false) });
                }
            }
        }
    }
    // JFDiagrammer's and the saved designs first (a file part with their number is theirs)
    for e in design_gallery::entries(app).iter().filter(|e| e.kind != From::File) {
        let Some(id) = parts::component_id(&e.part, kind) else { continue };
        if id >= 65534 || seen(&out, id) {
            continue;
        }
        let group = if e.kind == From::Own { Group::Own } else { Group::Saved };
        out.push(Entry { name: e.name.clone(), group, choice: Choice::Part(id, e.part.clone()) });
    }
    // the file's parts: every component number once (mixed parts carry others' components)
    if let Some(o) = app.opened.as_ref() {
        for th in &o.doc.themes {
            let Some(id) = parts::component_id(&th.data, kind) else { continue };
            if id >= 65534 || seen(&out, id) || (kind == Kind::Colors && parts::is_set_number(id)) {
                continue;
            }
            let mut name = parts::component_name(&th.data, kind);
            if name.is_empty() {
                name = ThemeInfo::parse(&th.data).map(|i| i.name).filter(|n| !n.is_empty()).unwrap_or_else(|| format!("{} {id}", t("Design")));
            }
            out.push(Entry { name, group: Group::File, choice: Choice::Part(id, Rc::new(th.data.clone())) });
        }
    }
    out
}

// whether the page shown has this entry's component
fn is_current(app: &Diagrammer, kind: Kind, e: &Entry) -> bool {
    let Some(o) = app.opened.as_ref() else { return false };
    let Some(ids) = design_gallery::page_shown(app).and_then(|p| apply::page_ids(&o.doc, p)) else { return false };
    let have = ids.ids[kind.index()];
    match &e.choice {
        Choice::Part(id, _) => have == *id,
        Choice::Set(s, _) => design_gallery::page_shown(app).and_then(|p| parts::page_color_guid(&o.doc, p)).is_some_and(|g| diagram_core::formula::same_guid(Some(&g), Some(&s.guid))),
    }
}

// ---------------------------------------------------------------- thumbnails

fn hash(bytes: &[u8], extra: &[u32]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes.iter().copied().chain(extra.iter().flat_map(|v| v.to_le_bytes())) {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn remember(app: &mut Diagrammer, key: u64, sf: Surface) -> Rc<Surface> {
    let sf = Rc::new(sf);
    if app.more.theme.thumbs.len() > 96 {
        app.more.theme.thumbs.remove(0);
    }
    app.more.theme.thumbs.push((key, sf.clone()));
    sf
}

fn kept(app: &Diagrammer, key: u64) -> Option<Rc<Surface>> {
    app.more.theme.thumbs.iter().find(|(k, _)| *k == key).map(|(_, s)| s.clone())
}

// the variant the page shown has (0 .. 3)
fn variant(app: &Diagrammer) -> u32 {
    design_gallery::current(app).map_or(0, |(_, v)| v)
}

// the seven colours an entry gives the page's variant
fn strip_colors(e: &Entry, var: usize) -> [u32; 7] {
    match &e.choice {
        Choice::Set(s, _) => s.variants()[var.min(3)],
        Choice::Part(_, part) => {
            let Some(info) = ThemeInfo::parse(part) else { return [0x808080; 7] };
            match info.variations.get(var).or(info.variations.first()) {
                Some(v) => {
                    let mut out = [0u32; 7];
                    for (k, c) in v.iter().enumerate() {
                        out[k] = c.unwrap_or_else(|| info.color(4 + k.min(5)));
                    }
                    out
                }
                None => core::array::from_fn(|k| info.color(if k < 6 { 4 + k } else { 0 })),
            }
        }
    }
}

/// a colour strip as Visio's Farben gallery shows it: the colours side by side, w x h pixels
pub(crate) fn strip(colors: &[u32], w: i32, h: i32) -> Surface {
    let mut sf = Surface::new(w.max(8), h.max(8), FMT_PARGB);
    let (sw, sh) = (sf.w, sf.h);
    let mut dc = Dc::new(sw, sh);
    dc.clear(&mut sf, 0xFFFF_FFFF);
    let n = colors.len().max(1) as i32;
    let (pad, top) = (2, sh / 6);
    let inner = sw - 2 * pad;
    for (k, c) in colors.iter().enumerate() {
        let x0 = pad + inner * k as i32 / n;
        let x1 = pad + inner * (k as i32 + 1) / n;
        dc.set_color(0xFF00_0000 | (c & 0xFF_FFFF));
        dc.fill(&mut sf, x0, top, x1 - x0, sh - 2 * top);
    }
    dc.set_color(0xFFB0_B6BE);
    dc.frame(&mut sf, pad - 1, top - 1, inner + 2, sh - 2 * top + 2);
    sf
}

// the page shown's part with an entry's component (the drawing of a thumbnail or a preview)
fn mixed_part(app: &Diagrammer, kind: Kind, e: &Entry) -> Option<(u32, Vec<u8>)> {
    let o = app.opened.as_ref()?;
    let page = design_gallery::page_shown(app)?;
    let k = apply::page_part(&o.doc, page)?;
    let base = &o.doc.themes.get(k)?.data;
    let id = apply::Ids::of_part(base)?.ids[0];
    let part = match &e.choice {
        Choice::Part(_, p) => parts::splice(base, p, kind)?,
        Choice::Set(s, _) => parts::color_set_part(base, s)?,
    };
    Some((id, part))
}

/// the small drawing of the design gallery with theme part `part` (scheme number `id`) in a
/// variant, w x h pixels (kept)
pub(crate) fn drawing(app: &mut Diagrammer, id: u32, part: &[u8], var: u32, w: i32, h: i32) -> Option<Rc<Surface>> {
    let key = hash(part, &[id, var, w as u32, h as u32, 1]);
    if let Some(s) = kept(app, key) {
        return Some(s);
    }
    let doc = design_gallery::sample(id, part, var)?;
    let page = doc.pages().next()?;
    let mut fonts = app.fonts.clone();
    let mut v = PageView::new(&doc, page, &mut fonts, &Options::default());
    let sf = v.render(w.max(8) as u32, h.max(8) as u32);
    Some(remember(app, key, sf))
}

fn thumb(app: &mut Diagrammer, ui: &Ui, kind: Kind, e: &Entry) -> Option<Rc<Surface>> {
    let (w, h) = (ui.dp(48), ui.dp(44));
    let var = variant(app);
    if kind == Kind::Colors {
        let cols = strip_colors(e, var as usize);
        let key = hash(&[], &[cols[0], cols[1], cols[2], cols[3], cols[4], cols[5], cols[6], w as u32, h as u32, 2]);
        if let Some(s) = kept(app, key) {
            return Some(s);
        }
        return Some(remember(app, key, strip(&cols, w, h)));
    }
    let (id, part) = mixed_part(app, kind, e)?;
    drawing(app, id, &part, var, w, h)
}

// ---------------------------------------------------------------- the galleries

fn gallery(app: &mut Diagrammer, ui: &mut Ui, kind: Kind, base: u32) {
    let list = entries(app, kind);
    let mut k = 0usize;
    for g in [Group::Custom, Group::File, Group::Own, Group::Saved] {
        let of: Vec<&Entry> = list.iter().filter(|e| e.group == g).collect();
        if of.is_empty() {
            continue;
        }
        ui.text(TS_CAPTION | TX_SECONDARY, group_caption(g));
        if kind == Kind::Fonts {
            for e in of {
                let id = base + (k.min(PER_KIND)) as u32;
                k += 1;
                let face = match &e.choice {
                    Choice::Part(_, p) => ThemeInfo::parse(p).map(|i| if i.major_font.is_empty() { i.minor_font } else { i.major_font }).unwrap_or_default(),
                    Choice::Set(..) => String::new(),
                };
                let label = if face.is_empty() { e.name.clone() } else { format!("{}: {face}", e.name) };
                ui.next_flags(if is_current(app, kind, e) { ST_CHECKED } else { 0 });
                let ev = ui.menu_item(id, &label);
                events(app, ui, kind, e, ev);
            }
            continue;
        }
        ui.box_begin(0, BOX_H, 2);
        for e in of {
            let id = base + (k.min(PER_KIND)) as u32;
            k += 1;
            let Some(sf) = thumb(app, ui, kind, e) else { continue };
            ui.next_size(56, 66);
            ui.next_flags(if is_current(app, kind, e) { ST_CHECKED } else { 0 });
            // the picture's version: a new picture is a new surface (a variant, a mix)
            let ver = (Rc::as_ptr(&sf) as usize as u32) ^ k as u32;
            let ev = ui.ribbon_image_tile(id, &e.name, &sf, ver);
            events(app, ui, kind, e, ev);
        }
        ui.box_end();
    }
}

// a click applies to all pages, a right click opens the entry's menu
fn events(app: &mut Diagrammer, ui: &mut Ui, kind: Kind, e: &Entry, ev: u32) {
    if ev & EV_ACT != 0 {
        apply_entry(app, ui, kind, e, true);
        ui.popup_close();
    }
    if ev & EV_RCLICK != 0 {
        app.more.theme.menu_for = Some((kind, e.clone()));
        let (mx, my) = ui.mouse();
        ui.popup_open_at(ID_TILE_MENU, mx, my);
    }
}

// a tile's menu: all pages, the page shown; an own colour set: edit, delete
fn tile_menu(app: &mut Diagrammer, ui: &mut Ui) {
    if ui.flyout_begin(ID_TILE_MENU, 0) {
        if let Some((kind, e)) = app.more.theme.menu_for.clone() {
            if ui.menu_item(ID_TILE_MENU + 1, t("Auf alle Seiten anwenden")) & EV_ACT != 0 {
                apply_entry(app, ui, kind, &e, true);
                ui.popup_close();
            }
            if ui.menu_item(ID_TILE_MENU + 2, t("Auf aktuelle Seite anwenden")) & EV_ACT != 0 {
                apply_entry(app, ui, kind, &e, false);
                ui.popup_close();
            }
            if let Choice::Set(s, true) = &e.choice {
                ui.menu_sep();
                if ui.menu_item(ID_TILE_MENU + 3, crate::tc("Bearbeiten ...|Designfarben")) & EV_ACT != 0 {
                    ui.popup_close();
                    colors::open_edit(app, ui, s);
                }
                if ui.menu_item(ID_TILE_MENU + 4, crate::tc("Löschen|Designfarben")) & EV_ACT != 0 {
                    ui.popup_close();
                    colors::delete(app, &s.guid);
                    ui.repass();
                }
            }
        }
    }
    ui.flyout_end();
}

// ---------------------------------------------------------------- applying

fn undo_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Colors => t("Designfarben anwenden"),
        Kind::Effects => t("Designeffekte anwenden"),
        Kind::Connectors => t("Designverbinder anwenden"),
        Kind::Fonts => t("Designschriftarten anwenden"),
    }
}

fn scope(app: &Diagrammer, all: bool) -> Option<Scope> {
    if all {
        return Some(Scope::All);
    }
    design_gallery::page_shown(app).map(Scope::Page)
}

// an entry on all pages or the page shown -> applied
fn apply_entry(app: &mut Diagrammer, ui: &mut Ui, kind: Kind, e: &Entry, all: bool) -> bool {
    let Some(sc) = scope(app, all) else { return false };
    let Some(o) = app.opened.as_mut() else { return false };
    let r = match &e.choice {
        Choice::Part(_, part) => {
            let part = part.clone();
            crate::edit_doc::edit(o, undo_label(kind), true, |tx, eng| parts::apply_part(tx, eng, kind, &part, sc))
        }
        Choice::Set(s, _) => {
            let s = s.clone();
            crate::edit_doc::edit(o, undo_label(Kind::Colors), true, |tx, eng| parts::apply_colors(tx, eng, &s, sc))
        }
    };
    ui.repass();
    r.is_ok()
}

/// an own colour set on all pages -> applied
pub(crate) fn apply_set(app: &mut Diagrammer, ui: &mut Ui, set: &ColorSet) -> bool {
    let e = Entry { name: set.name.clone(), group: Group::Custom, choice: Choice::Set(set.clone(), true) };
    apply_entry(app, ui, Kind::Colors, &e, true)
}

// Verzierung: the level on every page (one undo step)
fn set_embellishment(app: &mut Diagrammer, ui: &mut Ui, level: u32) {
    let Some(o) = app.opened.as_mut() else { return };
    let _ = crate::edit_doc::edit(o, t("Verzierung"), true, |tx, eng| parts::set_embellishment(tx, eng, Scope::All, level));
    ui.repass();
}

// ribbon -- the registers of GameCAD's ribbon, built as JFDiagrammer builds its own (apps/JFDiagrammer/src/ribbon.rs:
// lib/ui's ribbon_begin / ribbon_group_begin, large buttons, columns of up to three small controls, menu buttons with
// flyouts, check boxes; the style decides the sizes): Start, Zeichnen, Ableiten, Ansicht, Prüfen.
//
//   REGS / tabs(ui)           the register row's description (the File register first)
//   draw(e, ui, reg)          the ribbon of a register
//
// A register is a list of groups; a group a caption and columns: a large button (plain or a menu), a column of small
// controls (buttons, menus, check boxes), the block's parcel settings.  Every control is a command of app.rs (its
// label, icons, shortcut in the QuickInfo, its state from cmd_states); a menu row of a kind is the command with the
// kind as its argument.  Ids: a control 0x0041_0000 + its command, a menu row 0x0042_0000 + command * 256 + row, the
// groups from 0x0040_1000.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use ui::i18n::t;
use ui::*;

use crate::app::*;
use crate::model::*;

// the registers' labels (German, translated where drawn)
// i18n
pub const REG_LABELS: [&str; 6] = ["Datei", "Start", "Zeichnen", "Ableiten", "Ansicht", "Prüfen"];
pub const REG_START: i32 = 1;
pub const REG_DRAW: i32 = 2;
pub const REG_DERIVE: i32 = 3;
pub const REG_VIEW: i32 = 4;
pub const REG_CHECK: i32 = 5;

/// the register row
pub fn tabs() -> Vec<RibbonTab<'static>> {
    REG_LABELS.iter().enumerate().map(|(k, l)| if k == 0 { RibbonTab::file(t(l)) } else { RibbonTab::new(t(l)) }).collect()
}

/// the rows of a menu button
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Rows {
    Parcels,
    Squares,
    Greens,
    Specials,
    Waters,
    Points,
    Walls,
    Layers,
}

// a small control
enum Sm {
    Btn(u32),
    Menu(u32, Rows),
    Check(u32),
}

// a column of a group
enum Col {
    Big(u32),
    BigMenu(u32, Rows),
    Small(&'static [Sm]),
    /// the selected block's parcels (Ableiten)
    Block,
}

// a group: caption, columns
struct Group(&'static str, &'static [Col]);

// i18n
static START: [Group; 5] = [
    Group("Zwischenablage", &[Col::Big(CMD_PASTE), Col::Small(&[Sm::Btn(CMD_CUT), Sm::Btn(CMD_COPY)])]),
    Group("Rückgängig", &[Col::Small(&[Sm::Btn(CMD_UNDO), Sm::Btn(CMD_REDO)])]),
    Group("Auswählen", &[Col::Big(CMD_TOOL), Col::Small(&[Sm::Btn(CMD_SELECT_ALL), Sm::Btn(CMD_DELETE)])]),
    Group("Zeichnen", &[
        Col::Small(&[Sm::Btn(CMD_TOOL + 1), Sm::Btn(CMD_TOOL + 2), Sm::Btn(CMD_TOOL + 3)]),
        Col::Small(&[Sm::Menu(CMD_PARCEL, Rows::Parcels), Sm::Menu(CMD_POINT, Rows::Points), Sm::Btn(CMD_TOOL + 9)]),
    ]),
    Group("Plan", &[Col::Big(CMD_DERIVE), Col::Big(CMD_CHECK)]),
];

// i18n
static DRAW: [Group; 7] = [
    Group("Auswahl", &[Col::Big(CMD_TOOL), Col::Small(&[Sm::Btn(CMD_TOOL + 9), Sm::Btn(CMD_FINISH), Sm::Btn(CMD_BACK)])]),
    Group("Wege", &[
        Col::Big(CMD_TOOL + 1),
        Col::Big(CMD_TOOL + 2),
        Col::Big(CMD_TOOL + 3),
        Col::Small(&[Sm::Btn(CMD_COUNTRY), Sm::Btn(CMD_TRAM), Sm::Btn(CMD_RAILWAY)]),
    ]),
    Group("Flächen", &[Col::BigMenu(CMD_PARCEL, Rows::Parcels), Col::BigMenu(CMD_SQUARE, Rows::Squares), Col::Small(&[Sm::Btn(CMD_BLOCK), Sm::Menu(CMD_GREEN, Rows::Greens)])]),
    Group("Gebäude", &[Col::BigMenu(CMD_SPECIAL, Rows::Specials)]),
    Group("Wasser", &[Col::Big(CMD_TOOL + 4), Col::BigMenu(CMD_WATER, Rows::Waters), Col::Big(CMD_TOOL + 8)]),
    Group("Punkte", &[Col::BigMenu(CMD_POINT, Rows::Points), Col::Small(&[Sm::Menu(CMD_WALL, Rows::Walls)])]),
    Group("Fang", &[
        Col::Small(&[Sm::Check(CMD_SNAP), Sm::Check(CMD_SNAP + 1), Sm::Check(CMD_SNAP + 2)]),
        Col::Small(&[Sm::Check(CMD_SNAP + 3), Sm::Check(CMD_SNAP + 4)]),
    ]),
];

// i18n
static DERIVE: [Group; 3] = [
    Group("Ableiten", &[Col::Big(CMD_DERIVE)]),
    Group("Block", &[Col::Block]),
    Group("Auswahl", &[Col::Big(CMD_LOCK), Col::Big(CMD_UNLOCK)]),
];

// i18n
static VIEW: [Group; 4] = [
    Group("Zoom", &[Col::Big(CMD_FIT), Col::Small(&[Sm::Btn(CMD_ZOOM_IN), Sm::Btn(CMD_ZOOM_OUT)])]),
    Group("Ansichten", &[Col::Big(CMD_WORLD), Col::Big(CMD_TOWN), Col::Big(CMD_OLDTOWN), Col::Big(CMD_MARKET)]),
    Group("Einblenden", &[Col::Small(&[Sm::Check(CMD_GRID), Sm::Check(CMD_LABELS), Sm::Menu(CMD_LAYERS, Rows::Layers)])]),
    Group("Bereiche", &[Col::Small(&[Sm::Check(CMD_PANE_PROPS), Sm::Check(CMD_PANE_LAYERS), Sm::Check(CMD_PANE_FINDINGS)])]),
];

// i18n
static CHECK: [Group; 3] = [
    Group("Prüfen", &[Col::Big(CMD_CHECK)]),
    Group("Befunde", &[Col::Small(&[Sm::Btn(CMD_NEXT), Sm::Btn(CMD_PREV), Sm::Check(CMD_PANE_FINDINGS)])]),
    Group("Prüfbogen", &[Col::Big(CMD_SHEET)]),
];

fn groups(reg: i32) -> &'static [Group] {
    match reg {
        REG_DRAW => &DRAW,
        REG_DERIVE => &DERIVE,
        REG_VIEW => &VIEW,
        REG_CHECK => &CHECK,
        _ => &START,
    }
}

const ID_RIBBON: u32 = 0x0040_0000;
const ID_GROUP: u32 = 0x0040_1000;
pub const ID_CTRL: u32 = 0x0041_0000;
pub const ID_ROW: u32 = 0x0042_0000;
const ID_BLOCK: u32 = 0x0040_0800;
const CONTENT_H: i32 = 66; // the netlab ribbon's control height (three 22 DIP rows), as JFDiagrammer's
const SMALL_H: i32 = 22;
const ICON_W: i32 = 28; // a small button showing its icon only
const BLOCK_W: i32 = 236;
const NUM_W: i32 = 64;

// the flags of a command's control: disabled, checked, from the command table's state (cmd_states)
fn cflags(ui: &Ui, id: u32) -> u32 {
    let f = ui.cmd_flags(id);
    (if f & CF_DISABLED != 0 { ST_DISABLED } else { 0 }) | if f & CF_CHECKED != 0 { ST_CHECKED } else { 0 }
}

impl Col {
    // the column's width in DIP; compact: small buttons show their icons only
    fn width(&self, ui: &mut Ui, compact: bool) -> i32 {
        match self {
            Col::Big(id) => ui.ribbon_button_width(label(*id), large(*id), ST_LARGE).max(44),
            Col::BigMenu(id, _) => ui.ribbon_button_width(label(*id), large(*id), ST_LARGE | ST_MENU).max(44),
            Col::Small(items) if compact && items.iter().all(|s| !matches!(s, Sm::Check(_))) => {
                items.iter().fold(0, |w, s| w.max(if matches!(s, Sm::Menu(..)) { ICON_W + 16 } else { ICON_W }))
            }
            Col::Small(items) => items.iter().fold(0, |w, s| {
                w.max(match s {
                    Sm::Btn(id) => ui.ribbon_button_width(label(*id), icon(*id), 0),
                    Sm::Menu(id, _) => ui.ribbon_button_width(label(*id), icon(*id), ST_MENU),
                    Sm::Check(id) => {
                        ui.ts_font(TS_BODY);
                        let w = ui.text.width(label(*id));
                        ui.px2dip(w) + 30
                    }
                })
            }),
            Col::Block => BLOCK_W,
        }
    }
}

/// the ribbon of register `reg`
pub fn draw(e: &mut Editor, ui: &mut Ui, reg: i32) {
    let groups = groups(reg);
    let rno = reg as u32;
    let widths: Vec<Vec<i32>> = groups.iter().map(|g| g.1.iter().map(|c| c.width(ui, false)).collect()).collect();
    let narrow: Vec<Vec<i32>> = groups.iter().map(|g| g.1.iter().map(|c| c.width(ui, true)).collect()).collect();
    let sum = |w: &Vec<i32>| w.iter().sum::<i32>() + 2 * w.len().saturating_sub(1) as i32;
    let desc: Vec<RibbonGroup> = groups
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let label = t(g.0);
            let min = ui.ribbon_button_width(label, 0, 0);
            RibbonGroup::new(ID_GROUP + rno * 100 + i as u32 * 10, label, sum(&widths[i]).max(min), sum(&narrow[i]).max(min))
        })
        .collect();
    let layout = ui.ribbon_begin(ID_RIBBON, &desc);
    for (i, d) in desc.iter().enumerate() {
        let Some(mode) = ui.ribbon_group_begin(&layout, i, d) else { continue };
        let compact = mode.width() < d.width;
        ui.next_size(-1, CONTENT_H);
        ui.box_begin(0, BOX_H | BOX_FIXED, 2);
        let ws = if compact { &narrow[i] } else { &widths[i] };
        for (col, &width) in groups[i].1.iter().zip(ws) {
            column(e, ui, col, width, compact);
        }
        ui.box_end();
        ui.ribbon_group_end(mode, d.label);
    }
    ui.ribbon_end();
}

fn column(e: &mut Editor, ui: &mut Ui, col: &Col, width: i32, compact: bool) {
    match col {
        Col::Big(id) => {
            ui.next_size(width, CONTENT_H);
            if ui.ribbon_button(ID_CTRL + *id, label(*id), large(*id), ST_LARGE | cflags(ui, *id)) & EV_ACT != 0 {
                ui.cmd_run(*id, 0);
            }
            ui.tooltip(&tip(ui, *id));
        }
        Col::BigMenu(id, rows) => {
            ui.next_size(width, CONTENT_H);
            ui.ribbon_menu_button(ID_CTRL + *id, label(*id), large(*id), ST_LARGE | cflags(ui, *id));
            ui.tooltip(&tip(ui, *id));
            menu(e, ui, *id, *rows);
        }
        Col::Small(items) => {
            ui.next_size(width, CONTENT_H);
            ui.box_begin(0, BOX_V | BOX_FIXED, 0);
            for s in *items {
                small(e, ui, s, compact);
            }
            ui.box_end();
        }
        Col::Block => block(e, ui, width),
    }
}

fn small(e: &mut Editor, ui: &mut Ui, s: &Sm, compact: bool) {
    let only = if compact { ST_ICON_ONLY } else { ST_ALIGN_START };
    match s {
        Sm::Btn(id) => {
            ui.next_size(-1, SMALL_H);
            if ui.ribbon_button(ID_CTRL + *id, label(*id), icon(*id), only | cflags(ui, *id)) & EV_ACT != 0 {
                ui.cmd_run(*id, 0);
            }
            ui.tooltip(&tip(ui, *id));
        }
        Sm::Menu(id, rows) => {
            ui.next_size(-1, SMALL_H);
            ui.ribbon_menu_button(ID_CTRL + *id, label(*id), icon(*id), only | cflags(ui, *id));
            ui.tooltip(&tip(ui, *id));
            menu(e, ui, *id, *rows);
        }
        Sm::Check(id) => {
            let mut v = (ui.cmd_flags(*id) & CF_CHECKED != 0) as i32;
            ui.next_size(-1, SMALL_H);
            ui.next_flags(cflags(ui, *id) & ST_DISABLED);
            if ui.checkbox(ID_CTRL + *id, label(*id), &mut v) & EV_ACT != 0 {
                ui.cmd_run(*id, 0);
            }
            ui.tooltip(&tip(ui, *id));
            ui.keytip(2, label(*id));
        }
    }
}

/// the rows of a menu: (command, argument, label, icon, checked)
pub fn rows_of(e: &Editor, rows: Rows) -> Vec<(u32, u32, String, u32, bool)> {
    let area = |k: Kind| -> Vec<(u32, u32, String, u32, bool)> {
        AREA_KINDS.iter().enumerate().filter(|(_, (kk, _))| *kk == k).map(|(i, (kk, s))| {
            let name = String::from(t(kk.info().subs.get(*s as usize).map_or(kk.info().label, |x| x.label)));
            (CMD_AREA_KIND, i as u32, name, 0, e.tool == T_AREA && e.area_kind == i as i32)
        }).collect()
    };
    match rows {
        Rows::Parcels => area(Kind::Parcel),
        Rows::Squares => area(Kind::Square),
        Rows::Greens => area(Kind::Green),
        Rows::Specials => area(Kind::Special),
        Rows::Waters => area(Kind::Water),
        Rows::Points => POINT_KIND.iter().enumerate().map(|(i, s)| (CMD_POINT_KIND, i as u32, String::from(t(s.label)), 0, e.tool == T_POINT && e.point_kind == i as i32)).collect(),
        Rows::Walls => LINE_KINDS.iter().enumerate().filter(|(_, (k, _))| *k == Kind::Wall).map(|(i, (k, s))| {
            (CMD_LINE_KIND, i as u32, String::from(t(k.info().subs[*s as usize].label)), 0, e.tool == T_LINE && e.line_kind == i as i32)
        }).collect(),
        Rows::Layers => {
            let d = e.view.borrow();
            let hidden = d.d.borrow().hidden.clone();
            KINDS.iter().enumerate().map(|(i, k)| (CMD_LAYER, i as u32, format!("{} ({})", t(k.info().plural), e.plan.count(*k)), 0, !hidden.contains(k))).collect()
        }
    }
}

// a menu button's flyout: its rows
fn menu(e: &mut Editor, ui: &mut Ui, id: u32, rows: Rows) {
    let pid = ID_CTRL + id;
    if ui.flyout_begin(pid, 0) {
        for (k, (cmd, arg, name, ic, on)) in rows_of(e, rows).into_iter().enumerate() {
            if ic != 0 {
                ui.next_icon(ic);
            }
            ui.next_flags(if on { ST_CHECKED } else { 0 });
            if ui.menu_item(ID_ROW + id * 256 + k as u32, &name) & EV_ACT != 0 {
                ui.cmd_run(cmd, arg);
            }
        }
    }
    ui.flyout_end();
}

// (Ableiten) the selected block's parcels: the range of front widths, the depth, the seed (0: the default by its ways)
fn block(e: &mut Editor, ui: &mut Ui, width: i32) {
    let one = match e.sel.as_slice() {
        [id] => e.plan.get(*id).filter(|i| i.kind == Kind::Block).map(|i| i.id),
        _ => None,
    };
    let it = one.and_then(|id| e.plan.get(id)).cloned();
    let dis = if it.is_some() { 0 } else { ST_DISABLED };
    let v = it.as_ref().map_or((0.0, 0.0, 0.0, 0), |i| (i.pwidths[0], i.pwidths[1], i.pdepth, i.seed as i32));
    let r = RangeF::new(0.0, 200.0, 0.5, 2, 0);
    let mut nv = v;
    let row = |ui: &mut Ui, caption: &str| {
        ui.next_size(-1, SMALL_H);
        ui.box_begin(0, BOX_H | BOX_FIXED | BOX_XCENTER, 4);
        ui.next_size(84, 0);
        ui.next_flags(dis);
        ui.text(TS_BODY | if dis != 0 { TX_SECONDARY } else { 0 }, caption);
    };
    ui.next_size(width, CONTENT_H);
    ui.box_begin(ID_BLOCK, BOX_V | BOX_FIXED, 0);
    row(ui, t("Fronten (m)"));
    ui.next_size(NUM_W, SMALL_H);
    ui.next_flags(dis);
    ui.number_box_f(ID_BLOCK + 1, &mut nv.0, &r);
    ui.keytip(2, t("Schmalste Front"));
    ui.tooltip(t("Schmalste Front der Parzellen (m); 0: die Vorgabe nach den Wegen des Blocks"));
    ui.text(TS_BODY, "–");
    ui.next_size(NUM_W, SMALL_H);
    ui.next_flags(dis);
    ui.number_box_f(ID_BLOCK + 2, &mut nv.1, &r);
    ui.keytip(2, t("Breiteste Front"));
    ui.tooltip(t("Breiteste Front der Parzellen (m); 0: die Vorgabe nach den Wegen des Blocks"));
    ui.box_end();
    row(ui, t("Tiefe (m)"));
    ui.next_size(NUM_W, SMALL_H);
    ui.next_flags(dis);
    ui.number_box_f(ID_BLOCK + 3, &mut nv.2, &r);
    ui.keytip(2, t("Tiefe"));
    ui.tooltip(t("Wie tief die Parzellen höchstens reichen (m); 0: die Vorgabe"));
    ui.box_end();
    row(ui, t("Samen"));
    ui.next_size(NUM_W + 40, SMALL_H);
    ui.next_flags(dis);
    ui.number_box(ID_BLOCK + 4, &mut nv.3, &Range::new(0, i32::MAX, 1, 0));
    ui.keytip(2, t("Samen"));
    ui.tooltip(t("Der Samen der Breiten: eine andere Zahl, eine andere Folge von Breiten; 0: aus der Lage des Blocks"));
    ui.box_end();
    ui.box_end();
    if let Some(id) = one {
        if nv != v && nv.0 >= 0.0 && nv.1 >= 0.0 && nv.2 >= 0.0 && nv.3 >= 0 {
            e.edit(&[id], |p| {
                if let Some(it) = p.get_mut(id) {
                    it.pwidths = [q(nv.0), q(nv.1)];
                    it.pdepth = q(nv.2);
                    it.seed = nv.3 as u32;
                }
            });
        }
    }
}

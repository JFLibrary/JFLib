// shell -- the main window in JFDiagrammer's arrangement (apps/JFDiagrammer/src/shell.rs, panes.rs): the app's own
// title bar with the quick access toolbar (Speichern, Rückgängig, Wiederholen; key tips 1, 2, 3), the register row
// (Datei opens the backstage) and the ribbon (ribbon.rs), the dock area (the plan's view in the middle, the panes
// Eigenschaften and Ebenen above Befunde on the right, lib/ui's dock: the user moves, floats, hides them; Ansicht ›
// Bereiche shows them again), the status bar; the File register's backstage (backstage.rs) in place of everything
// below the title bar.
//
//   frame(e, ui)      the whole window, built on every pass
//   panels()          the panes' descriptions (titles in the current language)
//   PANE_*            their ids (DockState: show, hide, focus)
//
// The status bar: the pointer's coordinates in metres, the snap (what the point snapped to, or that snapping is off),
// what the tool wants next or the last message, the number of findings (a click shows them), the selection, the
// zoom (1 px in metres, smaller and larger).

use alloc::format;
use alloc::string::String;

use ui::i18n::{t, tf};
use ui::*;

use crate::app::*;
use crate::icons::*;

pub const PANE_PROPS: u32 = 10;
pub const PANE_LAYERS: u32 = 11;
pub const PANE_FINDINGS: u32 = 12;
pub const ID_DOCK: u32 = 0x0045_0000;
pub const ID_TABS: u32 = 0x0043_0000;
const ID_TAB_ROW: u32 = 0x0043_0100;
const ID_STATUS: u32 = 0x0046_0000;
const ID_PANE_BOX: u32 = 0x0046_1000;
/// the right side's width at first (DIP)
pub const SIDE_W: i32 = 320;

/// the panes
pub fn panels() -> [DockPanel<'static>; 3] {
    [
        DockPanel::new(PANE_PROPS, t("Eigenschaften"), GC_SHAPE_DATA).at(DOCK_RIGHT, 0),
        DockPanel::new(PANE_LAYERS, t("Ebenen"), GC_LAYER_PROPERTIES).at(DOCK_RIGHT, 0),
        DockPanel::new(PANE_FINDINGS, t("Befunde"), GC_ISSUES_WINDOW).at(DOCK_RIGHT, 1),
    ]
}

/// the dock layout at first: the right side SIDE_W wide, Eigenschaften and Ebenen (tabs) above, two thirds of its
/// height, Befunde below
pub fn initial() -> DockState {
    let text = format!("dock 1\nside 1 {SIDE_W} 0\ngroup 1 0 420 {PANE_PROPS} {PANE_PROPS} {PANE_LAYERS}\ngroup 1 1 210 {PANE_FINDINGS} {PANE_FINDINGS}\n");
    DockState::load(&text).unwrap_or_else(|| {
        let mut d = DockState::new();
        d.set_size(DOCK_RIGHT, SIDE_W);
        d
    })
}

/// the main window
pub fn frame(e: &mut Editor, ui: &mut Ui) {
    let title = e.title();
    if ui.title() != title {
        ui.set_title(&title);
    }
    ui.next_size(-1, -1);
    ui.box_begin(0, BOX_V, 0);
    titlebar(e, ui, &title);
    if e.backstage.is_some() {
        crate::backstage::frame(e, ui);
        ui.box_end();
        return;
    }
    let tabs = crate::ribbon::tabs();
    let mut sel = e.reg;
    ui.next_size(-1, 0);
    ui.box_begin(ID_TAB_ROW, BOX_H | BOX_XCENTER, 0);
    ui.next_size(-1, 0);
    let ev = ui.ribbon_tabs(ID_TABS, &mut sel, &tabs);
    ui.box_end();
    e.reg = sel.clamp(1, crate::ribbon::REG_LABELS.len() as i32 - 1);
    if ev & EV_OPEN != 0 {
        e.backstage = Some(crate::backstage::PAGE_OPEN);
        ui.repass();
    }
    crate::ribbon::draw(e, ui, e.reg);
    // the dock area: the plan's view, the panes
    let panels = panels();
    ui.next_size(-1, -1);
    ui.dock_begin(ID_DOCK, &mut e.panes, &panels);
    while let Some(p) = ui.dock_next(&mut e.panes) {
        if p == DOCK_CENTER {
            e.canvas(ui);
        } else {
            ui.next_size(-1, -1);
            ui.box_begin(ID_PANE_BOX + p, BOX_V | PAD_8, 6);
            match p {
                PANE_PROPS => crate::panel::props(e, ui),
                PANE_LAYERS => crate::panel::layers(e, ui),
                _ => crate::panel::findings(e, ui),
            }
            ui.box_end();
        }
    }
    ui.dock_end(&mut e.panes);
    status(e, ui);
    ui.box_end();
}

// the title bar: the quick access toolbar and the plan's name
fn titlebar(_e: &mut Editor, ui: &mut Ui, title: &str) {
    ui.titlebar_begin_opt(None, 0);
    const KEYS: [&str; 3] = ["1", "2", "3"];
    for (k, id) in [CMD_SAVE, CMD_UNDO, CMD_REDO].into_iter().enumerate() {
        ui.next_size(28, 26);
        ui.cmd_button(id, ST_SUBTLE | ST_ICON_ONLY | ST_COMPACT);
        ui.tooltip(&tip(ui, id));
        ui.keytip_keys(1, KEYS[k]);
    }
    ui.spacer(-1);
    ui.text(TS_BODY | TX_ELLIPSIS, title);
    ui.titlebar_end();
}

// a small icon button of the status bar for a command (its own widget id: the ribbon may show the same command)
fn status_cmd(ui: &mut Ui, wid: u32, id: u32) {
    ui.next_size(24, 22);
    ui.next_flags(ST_SUBTLE | ST_ICON_ONLY | ST_COMPACT | if ui.cmd_flags(id) & CF_DISABLED != 0 { ST_DISABLED } else { 0 });
    ui.next_icon(icon(id));
    if ui.button(wid, label(id)) & EV_ACT != 0 {
        ui.cmd_run(id, 0);
    }
    ui.tooltip(&tip(ui, id));
}

/// the status bar
fn status(e: &mut Editor, ui: &mut Ui) {
    ui.statusbar_begin();
    let (cam, over) = {
        let v = e.view.borrow();
        (v.cam, e.pointer.is_some())
    };
    let xy = if over { format!("x {} m   y {} m", fmt_m(e.at[0]), fmt_m(e.at[1])) } else { String::from("x –   y –") };
    ui.next_size(200, 0);
    ui.text(TS_CAPTION, &xy);
    let snap = if e.snaps.iter().all(|&s| s == 0) {
        String::from(t("Fang: aus"))
    } else {
        match e.snapped {
            Some(Some(k)) => tf("Fang: {}", &[snap_name(k)]),
            Some(None) => tf("Fang: {}", &[t("Raster")]),
            None => String::from(t("Fang: an")),
        }
    };
    ui.next_size(130, 0);
    ui.next_flags(ST_SUBTLE);
    if ui.label_button(ID_STATUS + 1, &snap, TS_CAPTION, 0) & EV_ACT != 0 {
        e.reg = crate::ribbon::REG_DRAW;
        ui.repass();
    }
    ui.tooltip(t("Fang: Zeichnen › Fang"));
    // the last message, else what the tool wants next (short; the whole of either as the QuickInfo)
    let (msg, long) = if e.status.is_empty() { (String::from(e.hint_short()), String::from(e.hint())) } else { (e.status.clone(), e.status.clone()) };
    ui.next_size(-1, 0);
    ui.text(TS_CAPTION | TX_ELLIPSIS, &msg);
    ui.tooltip(&long);
    // the findings (a click shows the pane) and the selection
    let f = e.report.as_ref().map_or(0, |r| r.findings.len());
    let found = tf("{} Befunde{}", &[&format!("{f}"), if e.stale { t(" (veraltet)") } else { "" }]);
    ui.next_flags(ST_SUBTLE);
    if ui.label_button(ID_STATUS + 2, &found, TS_CAPTION, 0) & EV_ACT != 0 {
        e.panes.focus(PANE_FINDINGS);
        ui.repass();
    }
    ui.tooltip(t("Befunde zeigen"));
    let n = e.plan.items.len();
    let sel = match e.sel.as_slice() {
        [] => tf("{} Objekte, keine Auswahl", &[&format!("{n}")]),
        [id] => e.plan.get(*id).map_or(String::new(), |it| tf("Auswahl: {}", &[&crate::checks::label(it)])),
        s => tf("{} von {} Objekten ausgewählt", &[&format!("{}", s.len()), &format!("{n}")]),
    };
    ui.next_size(230, 0);
    ui.text(TS_CAPTION | TX_SECONDARY | TX_ELLIPSIS, &sel);
    ui.tooltip(&sel);
    status_cmd(ui, ID_STATUS + 5, CMD_ZOOM_OUT);
    ui.next_size(110, 0);
    ui.text(TS_CAPTION | TX_SECONDARY, &tf("1 px = {} m", &[&fmt_m(cam.scale)]));
    status_cmd(ui, ID_STATUS + 6, CMD_ZOOM_IN);
    status_cmd(ui, ID_STATUS + 7, CMD_FIT);
    ui.statusbar_end();
}

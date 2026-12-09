// backstage -- the File register's pages in lib/ui's backstage frame, as JFDiagrammer has them
// (apps/JFDiagrammer/src/backstage.rs): Neu, Öffnen, Speichern, Speichern unter, Exportieren; at the pane's bottom
// Info and Beenden.
//
//   PAGE_*                the pages, in the pane's order
//   frame(e, ui)          the page shown (e.backstage) and the pane; back or Esc returns to the plan
//
// Neu: an empty plan or one of the drafts built in (an unnamed copy).  Öffnen: Durchsuchen (the file dialog) and the
// plans used last.  Speichern and Speichern unter: where it goes, Durchsuchen.  Exportieren: the JFScript module
// (citymap.jfs) and the view as a picture.  Info: the version and the licence.  A command started here closes the
// backstage first (the file dialog and the questions belong to the plan's window).

use alloc::format;
use alloc::string::String;

use ui::i18n::{t, tf};
use ui::*;

use crate::app::*;
use crate::icons::*;

pub const PAGE_NEW: usize = 0;
pub const PAGE_OPEN: usize = 1;
pub const PAGE_SAVE: usize = 2;
pub const PAGE_SAVE_AS: usize = 3;
pub const PAGE_EXPORT: usize = 4;
pub const PAGE_INFO: usize = 5;
pub const PAGE_QUIT: usize = 6;

const ID: u32 = 0x0044_0000;
const ID_PAGE: u32 = 0x0044_0100;

fn items() -> [BackstageItem<'static>; 7] {
    [
        BackstageItem::new(t("Neu"), GC_NEW),
        BackstageItem::new(t("Öffnen"), GC_OPEN),
        BackstageItem::new(t("Speichern"), GC_SAVE).flags(BS_SEP),
        BackstageItem::new(t("Speichern unter"), 0),
        BackstageItem::new(t("Exportieren"), 0),
        BackstageItem::new(t("Info"), 0).flags(BS_FOOTER),
        BackstageItem::new(t("Beenden"), 0).flags(BS_FOOTER | BS_ACTION),
    ]
}

/// the File register: the pane and the page e.backstage names
pub fn frame(e: &mut Editor, ui: &mut Ui) {
    let Some(mut page) = e.backstage else { return };
    let items = items();
    let mut sel = page as i32;
    let out = ui.backstage_begin(ID, t("Zurück"), &items, &mut sel, 200);
    page = sel.max(0) as usize;
    match out {
        Some(-1) => {
            e.backstage = None;
            ui.repass();
        }
        Some(i) if i as usize == PAGE_QUIT => {
            e.backstage = None;
            ui.cmd_run(CMD_QUIT, 0);
        }
        _ => {}
    }
    if e.backstage.is_some() {
        e.backstage = Some(page);
    }
    match page {
        PAGE_NEW => new_page(e, ui),
        PAGE_OPEN => open_page(e, ui),
        PAGE_SAVE | PAGE_SAVE_AS => save_page(e, ui, page == PAGE_SAVE_AS),
        PAGE_EXPORT => export_page(e, ui),
        _ => info_page(ui),
    }
    ui.backstage_end();
}

fn title(ui: &mut Ui, s: &str) {
    ui.text(TS_TITLE, s);
    ui.spacer(12);
}

// a large button of a page: the command after the backstage closed
fn big(e: &mut Editor, ui: &mut Ui, id: u32, label: &str, icon: u32, cmd: u32, arg: u32, tip: &str) {
    ui.next_size(110, 66);
    if ui.ribbon_button(id, label, icon, ST_LARGE) & EV_ACT != 0 {
        e.backstage = None;
        ui.cmd_run(cmd, arg);
    }
    ui.tooltip(tip);
}

fn new_page(e: &mut Editor, ui: &mut Ui) {
    title(ui, t("Neu"));
    ui.box_begin(ID_PAGE, BOX_H, 16);
    big(e, ui, ID_PAGE + 1, t("Leerer Plan"), GC_NEW_L, CMD_NEW, 0, t("Ein neuer, leerer Plan: die Welt von 3 × 3 km"));
    big(e, ui, ID_PAGE + 2, t("Entwurf 1"), GC_STREET_L, CMD_NEW_FROM, 1, t("Der erste Entwurf der Stadt (ein Raster) als neuer, unbenannter Plan"));
    big(e, ui, ID_PAGE + 3, t("Entwurf 2"), GC_OLDTOWN_L, CMD_NEW_FROM, 2, t("Der zweite Entwurf: die gewachsene Altstadt, als neuer, unbenannter Plan"));
    ui.box_end();
}

fn open_page(e: &mut Editor, ui: &mut Ui) {
    title(ui, t("Öffnen"));
    ui.box_begin(ID_PAGE, BOX_H, 24);
    ui.next_size(140, 0);
    ui.box_begin(ID_PAGE + 3, BOX_V | BOX_XSTART, 8);
    big(e, ui, ID_PAGE + 1, t("Durchsuchen"), GC_OPEN_L, CMD_OPEN, 0, t("Einen Plan (.citymap) öffnen"));
    ui.box_end();
    ui.next_size(460, 0);
    ui.box_begin(0, BOX_V, 6);
    ui.text(TS_BODY_STRONG, t("Zuletzt verwendet"));
    let recent = ui.recent_files();
    if recent.is_empty() {
        ui.next_size(460, 0);
        ui.text(TS_BODY | TX_SECONDARY | TX_WRAP, t("Hier erscheinen die Pläne, die Sie zuletzt geöffnet oder gespeichert haben."));
    }
    let mut chosen: Option<String> = None;
    for (k, path) in recent.iter().filter(|p| p.ends_with(".citymap")).take(12).enumerate() {
        ui.next_size(460, 0);
        ui.next_flags(ST_SUBTLE | ST_ALIGN_START);
        ui.next_icon(GC_OPEN);
        if ui.button(ID_PAGE + 0x10 + k as u32, &plat::display_name(path)) & EV_ACT != 0 {
            chosen = Some(path.clone());
        }
        ui.tooltip(path);
    }
    ui.box_end();
    ui.box_end();
    if let Some(p) = chosen {
        e.backstage = None;
        e.open_recent(ui, &p);
    }
}

fn save_page(e: &mut Editor, ui: &mut Ui, as_new: bool) {
    title(ui, t(if as_new { "Speichern unter" } else { "Speichern" }));
    ui.next_size(520, 0);
    match (&e.path, as_new) {
        (Some(p), false) => ui.text(TS_BODY | TX_SECONDARY | TX_WRAP, &format!("{} {}", t("Speichert in"), p)),
        _ => ui.text(TS_BODY | TX_SECONDARY | TX_WRAP, t("Wählen Sie den Ort; der Plan wird als .citymap gespeichert.")),
    }
    ui.spacer(8);
    ui.box_begin(ID_PAGE, BOX_H | BOX_XCENTER, 16);
    if !as_new && e.path.is_some() {
        big(e, ui, ID_PAGE + 3, t("Speichern"), GC_SAVE_L, CMD_SAVE, 0, &tip(ui, CMD_SAVE));
    }
    big(e, ui, ID_PAGE + 1, t("Durchsuchen"), GC_SAVE_AS_L, CMD_SAVE_AS, 0, &tip(ui, CMD_SAVE_AS));
    ui.box_end();
}

fn export_page(e: &mut Editor, ui: &mut Ui) {
    title(ui, t("Exportieren"));
    ui.next_size(560, 0);
    ui.text(TS_BODY | TX_SECONDARY | TX_WRAP, t("Das JFScript-Modul citymap.jfs ist, was die Module der Stadt von Spiel 2 lesen; das Bild zeigt die Ansicht in doppelter Größe."));
    ui.spacer(8);
    ui.box_begin(ID_PAGE, BOX_H, 16);
    big(e, ui, ID_PAGE + 1, t("JFScript-Modul"), GC_DATA_EXPORT_L, CMD_EXPORT_JFS, 0, &tip(ui, CMD_EXPORT_JFS));
    big(e, ui, ID_PAGE + 2, t("Bild der Ansicht"), GC_PICTURES_L, CMD_EXPORT_PNG, 0, &tip(ui, CMD_EXPORT_PNG));
    big(e, ui, ID_PAGE + 3, t("Prüfbogen"), GC_SHEET_L, CMD_SHEET, 0, &tip(ui, CMD_SHEET));
    ui.box_end();
}

fn info_page(ui: &mut Ui) {
    title(ui, t("Info"));
    ui.text(TS_SUBTITLE, "GameCAD");
    ui.text(TS_BODY, &tf("Version {}", &[crate::APP_VERSION]));
    ui.text(TS_BODY | TX_SECONDARY, &format!("JFLib {}", ui::VERSION));
    ui.spacer(12);
    ui.next_size(560, 0);
    ui.text(TS_BODY | TX_WRAP, t("Ein kleines CAD, um die Stadt von Spiel 2 in 2D zu zeichnen und zu planen: Straßen, Gassen, Plätze, Parzellen, Sonderbauten, Wasser, Grün; abgeleitete Blöcke und Parzellen, Prüfregeln, der Export als JFScript-Modul."));
    ui.spacer(8);
    ui.text(TS_BODY_STRONG, t("Lizenzen"));
    ui.next_size(560, 0);
    ui.text(TS_BODY | TX_WRAP, t("GameCAD und JFLib stehen unter der MIT- oder der Apache-2.0-Lizenz, nach Ihrer Wahl. Alle Namen in den Entwürfen sind erfunden."));
}

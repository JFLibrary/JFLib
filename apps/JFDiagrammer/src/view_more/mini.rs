// mini -- (JD22 view) the mini toolbar (ZF-11): a right click on a shape shows it above the context
// menu, a text selection made with the mouse while text is edited shows it faded at the pointer
// (opaque as the pointer comes near; a selection dragged, not a double click's word); lib/ui's
// minibar draws it.  While text is edited the bar's buttons act on the shape and the editing goes
// on (edit_text keeps it, as for the register Textwerkzeuge)
//
//   frame(app, ui)            once a pass, after the window: whether it comes or goes, its rows
//   mini_toolbar_option(app)  Datei › Optionen › Allgemein › Minisymbolleiste für die Auswahl
//                             anzeigen (options::MINI_TOOLBAR) is on
//
// The rows (FEATURES ZF-11, as far as the commands exist; the controls that open a list below them
// stay in the lower row, so the list does not hang behind the bar): above Zeigertool, Einen
// Verbinder zeichnen, Zeichentools, Textfeld, Gruppieren, Ausrichten, Positionieren, In den
// Vordergrund, In den Hintergrund, Shape ändern, Format übertragen; below Schriftart, Schriftgrad,
// Fett, Kursiv, Unterstrichen, Schriftfarbe, Schnellformatvorlagen, Füllung, Linie and Text
// ausrichten (nine places: VerticalAlign and HorzAlign in one undo step).  The bar stands above the
// click and the context menu below it; a menu that opened upwards puts the bar below (lib/ui's
// minibar keeps clear of open popups).  A button runs its
// command as the ribbon's does (the menu buttons open their menu at the ribbon: cmds_shell) and
// closes the context menu.  The bar of a right click goes with the context menu, unless the pointer
// was on it: then it stays, faded, until the pointer goes far, a press lands elsewhere or the
// selection changes.  The bar of a text selection goes when the selection is empty or the editing
// ends.

use alloc::vec::Vec;

use diagram_core::formula::Val;
use ui::i18n::t;
use ui::*;

use crate::commands::{self, *};
use crate::format_cells::{self as fc, F};
use crate::ribbon::{SEL_CONTAINER, SEL_SHAPE};
use crate::Diagrammer;

const ID_BAR: u32 = super::ID + 0x60;
const ID_BTN: u32 = super::ID + 0x61;
const ID_FONTS: u32 = super::ID + 0xB0;
const ID_ALIGN: u32 = super::ID + 0xA0;

/// the mini toolbar while it shows
#[derive(Default)]
pub(crate) struct Mini {
    /// where it hangs (window px): its lower left corner
    at: Option<[i32; 2]>,
    /// the bar of a text selection
    text: bool,
    /// the pointer was on it: it stays when the context menu goes
    sticky: bool,
    /// the selection it came for
    sel: Vec<u64>,
    /// where the left button went down while text is edited (a text bar comes for a drag)
    press: Option<[i32; 2]>,
}

// i18n
// the places of Text ausrichten: (label, VerticalAlign, HorzAlign)
const PLACES: [(&str, u32, u32); 9] = [
    ("Oben links", 0, 0),
    ("Oben Mitte", 0, 1),
    ("Oben rechts", 0, 2),
    ("Mitte links", 1, 0),
    ("Mitte", 1, 1),
    ("Mitte rechts", 1, 2),
    ("Unten links", 2, 0),
    ("Unten Mitte", 2, 1),
    ("Unten rechts", 2, 2),
];

// the upper and the lower row's buttons
const TOP: [u32; 11] = [POINTER, CONNECTOR_ONCE, DRAW_TOOLS, TEXT_BOX, GROUP, ALIGN, POSITION, BRING_FRONT, SEND_BACK, CHANGE_SHAPE, FORMAT_PAINTER];
const BOTTOM: [u32; 7] = [BOLD, ITALIC, UNDERLINE, FONT_COLOR, QUICK_STYLES, FILL, LINE_FORMAT];

/// Minisymbolleiste für die Auswahl anzeigen
fn mini_toolbar_option(app: &Diagrammer) -> bool {
    app.opts.get(&crate::options::MINI_TOOLBAR)
}

// whether the pointer is over the canvas
fn over_canvas(app: &Diagrammer, ui: &Ui) -> bool {
    let r = app.canvas.vp.rect;
    let (mx, my) = ui.mouse();
    mx >= r[0] && my >= r[1] && mx < r[0] + r[2] && my < r[1] + r[3]
}

// the text being edited has a selection
fn text_selected(app: &Diagrammer) -> bool {
    app.text.as_ref().is_some_and(|te| {
        let s = te.doc.selection();
        s.anchor != s.caret
    })
}

// a right click that opened a shape's menu, a text selection made with the mouse: the bar comes
fn detect(app: &mut Diagrammer, ui: &mut Ui) {
    if !mini_toolbar_option(app) || super::present::on(app) || app.opened.is_none() {
        app.more.view.mini = Mini::default();
        return;
    }
    let (mx, my) = ui.mouse();
    if ui.released() & (1 << BTN_RIGHT) != 0 && ui.popup_count() > 0 && app.text.is_none() && matches!(app.selection_kind(), SEL_SHAPE | SEL_CONTAINER) && over_canvas(app, ui) {
        let sel = super::selection_keys(app);
        app.more.view.mini = Mini { at: Some([mx, my]), sel, ..Mini::default() };
        return;
    }
    // a selection dragged with the mouse (not a double click's word)
    if app.text.is_some() && ui.pressed() & (1 << BTN_LEFT) != 0 && over_canvas(app, ui) {
        app.more.view.mini.press = Some([mx, my]);
    }
    let dragged = app.more.view.mini.press.is_some_and(|p| (p[0] - mx).abs().max((p[1] - my).abs()) > ui.dp(4));
    if ui.released() & (1 << BTN_LEFT) != 0 && core::mem::take(&mut app.more.view.mini.press).is_some() && dragged && text_selected(app) && over_canvas(app, ui) && app.more.view.mini.at.is_none() {
        app.more.view.mini = Mini { at: Some([mx + ui.dp(8), my - ui.dp(8)]), text: true, ..Mini::default() };
    }
}

/// once a pass: the bar when it shows
pub(crate) fn frame(app: &mut Diagrammer, ui: &mut Ui) {
    detect(app, ui);
    let Some(at) = app.more.view.mini.at else { return };
    let menu = ui.popup_count() > 0;
    let m = &app.more.view.mini;
    let keep = if m.text { app.text.is_some() && text_selected(app) } else { m.sel == super::selection_keys(app) && (menu || m.sticky) && app.text.is_none() };
    if !keep {
        app.more.view.mini = Mini::default();
        return;
    }
    let fade = m.text || !menu;
    // (a context menu that opened upwards: the bar goes below the point by itself)
    let ev = ui.minibar_begin(ID_BAR, at, if fade { MB_FADE } else { 0 });
    if ev & MB_SHOWN != 0 {
        rows(app, ui);
    }
    ui.minibar_end();
    let m = &mut app.more.view.mini;
    if ev & MB_HOVER != 0 {
        m.sticky = true;
    }
    let gone = (fade && ev & MB_FAR != 0) || (!m.text && !menu && ui.pressed() & (1 << BTN_LEFT | 1 << BTN_RIGHT) != 0 && ev & MB_HOVER == 0);
    if gone {
        *m = Mini::default();
        ui.repass();
    }
}

/// (edit_text::frame) a widget of the bar has the focus: the text editing goes on
pub(crate) fn owns_widget(id: u32) -> bool {
    (ID_BAR..=ID_FONTS + 1).contains(&id)
}

// a button of the bar for a command
fn button(app: &mut Diagrammer, ui: &mut Ui, wid: u32, id: u32) {
    let icon = commands::def(id).map_or(0, |d| if d.icon != 0 { d.icon } else { d.large });
    ui.next_size(26, 24);
    let state = if commands::usable(app, id) { 0 } else { ST_DISABLED } | if commands::checked(app, id) { ST_CHECKED } else { 0 };
    ui.next_flags(ST_SUBTLE | ST_ICON_ONLY | ST_COMPACT | state);
    ui.next_icon(icon);
    if ui.button(wid, commands::label(id)) & EV_ACT != 0 {
        ui.popup_close();
        ui.cmd_run(id, 0);
    }
    ui.tooltip(&commands::tip(ui, id));
}

// the bar's two rows
fn rows(app: &mut Diagrammer, ui: &mut Ui) {
    ui.box_begin(0, BOX_H, 0);
    for (k, &id) in TOP.iter().enumerate() {
        button(app, ui, ID_BTN + k as u32, id);
    }
    ui.box_end();
    ui.box_begin(0, BOX_H | BOX_XCENTER, 0);
    crate::format_menus::font_boxes_ids(app, ui, [ID_FONTS, ID_FONTS + 1], 120, 48, 24);
    for (k, &id) in BOTTOM.iter().enumerate() {
        button(app, ui, ID_BTN + 0x20 + k as u32, id);
    }
    align_places(app, ui);
    ui.box_end();
}

// Text ausrichten: the nine places of the text in its block, one undo step
fn align_places(app: &mut Diagrammer, ui: &mut Ui) {
    let on = !fc::selection(app).is_empty();
    let label = t("Text ausrichten");
    ui.next_size(34, 24);
    ui.next_flags(ST_SUBTLE | ST_ICON_ONLY | ST_COMPACT | if on { 0 } else { ST_DISABLED });
    ui.next_icon(commands::def(TEXT_CENTER).map_or(0, |d| d.icon));
    ui.dropdown_button(ID_ALIGN, label);
    ui.tooltip(label);
    if ui.flyout_begin(ID_ALIGN, 0) {
        let now = |app: &mut Diagrammer, f: F| match fc::value(app, *fc::selection(app).first()?, f)? {
            Val::Num(x) => Some(x as u32),
            _ => None,
        };
        let cur = (now(app, F::Cell("VerticalAlign")), now(app, F::Para("HorzAlign")));
        for r in 0..3 {
            ui.box_begin(0, BOX_H, 2);
            for c in 0..3 {
                let (name, v, h) = PLACES[r * 3 + c];
                let icon = commands::def([TEXT_LEFT, TEXT_CENTER, TEXT_RIGHT][c]).map_or(0, |d| d.icon);
                ui.next_size(28, 26);
                let checked = cur == (Some(v), Some(h));
                ui.next_flags(ST_SUBTLE | ST_ICON_ONLY | ST_COMPACT | if checked { ST_CHECKED } else { 0 });
                ui.next_icon(icon);
                if ui.button(ID_ALIGN + 1 + (r * 3 + c) as u32, t(name)) & EV_ACT != 0 {
                    fc::set(app, ui, label, &[(F::Cell("VerticalAlign"), alloc::format!("{v}")), (F::Para("HorzAlign"), alloc::format!("{h}"))]);
                    ui.popup_close();
                }
                ui.tooltip(t(name));
            }
            ui.box_end();
        }
    }
    ui.flyout_end();
}

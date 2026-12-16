// present -- (JD22 view) Präsentationsmodus (ZF-17, RA-01, KB-14, SB-04): the foreground pages one
// after the other over the whole screen, nothing of the window around them
//
//   toggle(app, ui)        PRESENTATION (F5, Ansicht › Ansichten, the status bar): start or end it
//   present(app, ui)       (shell::frame, first) while it runs: the page fitted on black instead of
//                          the window -> true (the shell draws nothing else)
//   status_button(app, ui) (panes::status) the button in the status bar, left of the zoom
//
// Start: the text being edited goes into its shape, menus close, the window goes full screen
// (ui.window_fullscreen: Windows a borderless window over its monitor, X11 / Wayland full screen,
// the browser its Fullscreen API -- F5 and the click are the gesture it needs; Android shows the
// whole window anyway), the page shown first is the one the canvas showed (a background page: the
// first foreground page).  Paging: Right, Down, Bild ab, Leertaste, Eingabe and a click on the page
// go on; Left, Up, Bild auf, Rücktaste go back; Pos1 / Ende the first / last page.  A click on a
// shape with a hyperlink follows it (a page of the drawing is shown fitted, an address opens with the
// system, dlg_link::follow); the pointer over it is the link pointer with its QuickInfo.  Esc (or F5
// again) ends it: the window comes back as it was (full screen only when it was so before), the page,
// the canvas' view and the selection too.  When the platform leaves full screen by itself (the
// browser's Esc) the presentation ends with it.  While it runs, every command but PRESENTATION is
// unavailable (view_more::available), so no shortcut changes the drawing behind it.

use alloc::rc::Rc;
use alloc::vec::Vec;

use ui::i18n::t;
use ui::*;

use crate::commands::{self, PRESENTATION};
use crate::viewer::PagePaint;
use crate::Diagrammer;

const ID_CANVAS: u32 = super::ID;
const ID_BOX: u32 = super::ID + 1;
const ID_STATUS: u32 = super::ID + 2;

/// the presentation while it runs
#[derive(Default)]
pub(crate) struct Pres {
    on: bool,
    /// the canvas of the presentation (its own view: the editing view stays as it is)
    canvas: DiagramState,
    /// what comes back at the end: the page tab, the view, the selection, full screen before
    page_tab: i32,
    view: Option<Viewport>,
    sel: Vec<u64>,
    was_fullscreen: bool,
    /// full screen was reported once (the platform leaving it ends the presentation)
    fs_seen: bool,
    /// the page tab shown (another one: fitted again)
    shown: Option<usize>,
    /// a left press on the page while presenting (its release goes on or follows a link)
    pressed: bool,
}

/// the presentation runs
pub(crate) fn on(app: &Diagrammer) -> bool {
    app.more.view.pres.on
}

/// a drawing with a foreground page
pub(crate) fn can_start(app: &Diagrammer) -> bool {
    !foreground(app).is_empty()
}

// the tabs of the foreground pages
fn foreground(app: &Diagrammer) -> Vec<usize> {
    let Some(o) = app.opened.as_ref() else { return Vec::new() };
    o.tabs.iter().enumerate().filter(|(_, t)| o.doc.page(t.page).is_some_and(|p| !p.header.background)).map(|(k, _)| k).collect()
}

/// PRESENTATION: start or end
pub(crate) fn toggle(app: &mut Diagrammer, ui: &mut Ui) {
    if on(app) {
        end(app, ui);
    } else {
        start(app, ui);
    }
}

fn start(app: &mut Diagrammer, ui: &mut Ui) {
    let pages = foreground(app);
    let Some(&first) = pages.first() else { return };
    crate::edit_text::finish(app, ui);
    ui.popup_close();
    let was_fullscreen = ui.window_state(0) & UWS_FULLSCREEN != 0;
    let page_tab = app.page_tab;
    let view = Some(app.canvas.vp);
    let sel = super::selection_keys(app);
    // the page shown, else (a background page) the first foreground page
    let k = app.page_index();
    if !pages.contains(&k) {
        app.page_tab = first as i32;
    }
    let p = &mut app.more.view.pres;
    *p = Pres { on: true, page_tab, view, sel, was_fullscreen, ..Pres::default() };
    p.canvas.grid = 0.0;
    p.canvas.grid_lines = false;
    p.canvas.snap = false;
    // nothing selected meanwhile (the edit layer is not drawn)
    app.se.select(&[]);
    app.more.view.mini = Default::default();
    if !was_fullscreen {
        ui.window_fullscreen(0, true);
    }
    ui.focus(ID_CANVAS);
    ui.announce(t("Präsentationsmodus. Esc beendet ihn."), LIVE_POLITE);
    ui.repass();
}

fn end(app: &mut Diagrammer, ui: &mut Ui) {
    let p = core::mem::take(&mut app.more.view.pres);
    if !p.on {
        return;
    }
    if !p.was_fullscreen {
        ui.window_fullscreen(0, false);
    }
    let n = app.opened.as_ref().map_or(0, |o| o.tabs.len()) as i32;
    app.page_tab = p.page_tab.clamp(0, (n - 1).max(0));
    if let Some(v) = p.view {
        let vp = &mut app.canvas.vp;
        vp.zoom = v.zoom;
        vp.cx = v.cx;
        vp.cy = v.cy;
    }
    app.fit_again = false;
    app.se.select(&p.sel);
    ui.focus(crate::panes::ID_CANVAS);
    ui.repass();
}

// the next (dir 1) or previous (-1) foreground page, the first (2) or the last (-2)
fn step(app: &mut Diagrammer, ui: &mut Ui, dir: i32) {
    let pages = foreground(app);
    if pages.is_empty() {
        return;
    }
    let k = app.page_index();
    let at = pages.iter().position(|&p| p == k);
    let to = match (dir, at) {
        (2, _) => 0,
        (-2, _) => pages.len() - 1,
        (1, Some(i)) => (i + 1).min(pages.len() - 1),
        (-1, Some(i)) => i.saturating_sub(1),
        (1, None) => pages.iter().position(|&p| p > k).unwrap_or(pages.len() - 1),
        _ => pages.iter().rposition(|&p| p < k).unwrap_or(0),
    };
    if pages[to] != k {
        app.page_tab = pages[to] as i32;
        ui.repass();
    }
}

/// (shell::frame) the presentation instead of the window -> true while it runs
pub(crate) fn present(app: &mut Diagrammer, ui: &mut Ui) -> bool {
    if !on(app) {
        return false;
    }
    if app.opened.is_none() || foreground(app).is_empty() {
        end(app, ui);
        return false;
    }
    // the platform (the browser's Esc, the window manager) left full screen: so does the presentation
    let fs = ui.window_state(0) & UWS_FULLSCREEN != 0;
    if fs {
        app.more.view.pres.fs_seen = true;
    } else if app.more.view.pres.fs_seen {
        end(app, ui);
        return false;
    }
    // the keys first (the canvas would take some of them)
    if ui.key(VK_ESCAPE) {
        end(app, ui);
        return false;
    }
    for (vk, dir) in [(VK_RIGHT, 1), (VK_DOWN, 1), (VK_NEXT, 1), (VK_SPACE, 1), (VK_RETURN, 1), (VK_LEFT, -1), (VK_UP, -1), (VK_PRIOR, -1), (VK_BACK, -1), (VK_HOME, 2), (VK_END, -2)] {
        if ui.key(vk) {
            step(app, ui, dir);
        }
    }
    let k = app.page_index();
    if app.more.view.pres.shown != Some(k) {
        app.more.view.pres.shown = Some(k);
        app.more.view.pres.canvas.request_fit();
        // the canvas' name says the page (screen readers, scripts)
        let name = crate::panes::page_names(app).get(k).cloned().unwrap_or_default();
        app.more.view.pres.canvas.name = alloc::format!("{} – {}", t("Präsentationsmodus"), name);
        ui.repass();
    }
    // the page's shapes for the hit test (the edit layer's model of the page shown)
    crate::edit_canvas::model(app);
    let paint = crate::viewer::paint(app, k);
    let nodes: Vec<DNode> = crate::viewer::sheet_node(app, k).map(|mut n| {
        n.flags &= !DN_OUTLINE;
        n
    }).into_iter().collect();
    let ver = app.opened.as_ref().map_or(0, |o| crate::viewer::canvas_ver(o.serial, k, o.ed.rev));
    let size_key = nodes.first().map_or(0, |n| (n.rect[2].to_bits() ^ n.rect[3].to_bits().rotate_left(13)).wrapping_mul(0x9E37_79B9));
    let dm = DModel { nodes: &nodes, ports: &[], edges: &[], wps: &[], ver: app.opened.as_ref().map_or(0, |o| o.serial.wrapping_mul(4096).wrapping_add(k as u32 + 1)) ^ size_key };
    let paint: Option<Rc<dyn DgPaint>> = paint.map(|p| Rc::new(OnBlack(p)) as Rc<dyn DgPaint>);
    ui.next_size(-1, -1);
    ui.box_begin(ID_BOX, BOX_V, 0);
    // a shape with a link under the pointer: the link pointer and its QuickInfo
    let link = link_at(app, ui, k);
    if link.is_some() {
        let cur = crate::dlg_link::cursor(app, ui);
        ui.cursor_next(cur);
    }
    ui.next_size(-1, -1);
    let _ = ui.diagram(ID_CANVAS, &mut app.more.view.pres.canvas, &dm, DG_EDIT, paint, ver);
    match &link {
        Some((key, tip)) => ui.tooltip_part(tip, *key),
        None => ui.tooltip_part("", 0),
    }
    // a click on the page: a link is followed, else the next page
    let r = ui.last_rect();
    let (mx, my) = ui.mouse();
    let inside = mx >= r[0] && my >= r[1] && mx < r[0] + r[2] && my < r[1] + r[3];
    if ui.pressed() & (1 << BTN_LEFT) != 0 && inside && ui.popup_count() == 0 {
        app.more.view.pres.pressed = true;
    }
    if ui.released() & (1 << BTN_LEFT) != 0 && core::mem::take(&mut app.more.view.pres.pressed) {
        if inside {
            match link {
                Some((key, _)) => {
                    let before = app.page_tab;
                    crate::dlg_link::follow_key(app, ui, key);
                    // a page of the drawing: shown fitted (a background page is no stop)
                    if app.page_tab != before && !foreground(app).contains(&app.page_index()) {
                        app.page_tab = before;
                    }
                    app.se.select(&[]);
                }
                None => step(app, ui, 1),
            }
        }
    }
    ui.box_end();
    true
}

// the top-level shape with a link under the pointer and its QuickInfo
fn link_at(app: &Diagrammer, ui: &Ui, k: usize) -> Option<(u64, alloc::string::String)> {
    let vp = app.more.view.pres.canvas.vp;
    let (mx, my) = ui.mouse();
    if ui.popup_count() != 0 || mx < vp.rect[0] || my < vp.rect[1] || mx >= vp.rect[0] + vp.rect[2] || my >= vp.rect[1] + vp.rect[3] {
        return None;
    }
    let (Some(o), Some(geo), Some(page)) = (app.opened.as_ref(), app.model.geo, app.model.page) else { return None };
    let pv = o.paint_of(k)?;
    let view = pv.view();
    let scale = vp.scale() as f32;
    let tol = if scale > 0.0 { ui.dp(3) as f32 / scale } else { 3.0 };
    let key = crate::edit_canvas::hit_at(&o.doc, view.drawing(), &geo, page, vp.to_world(mx as f32 + 0.5, my as f32 + 0.5), tol, 0);
    if key == 0 {
        return None;
    }
    // the QuickInfo without the Ctrl+click hint (a click is enough here)
    let tip = crate::dlg_link::tip(app, crate::edit_canvas::shape_of(page, key))?;
    let tip = tip.lines().next().unwrap_or("").into();
    Some((key, tip))
}

/// (panes::status) Präsentationsmodus in the status bar, left of the zoom (Visio's place)
pub(crate) fn status_button(app: &mut Diagrammer, ui: &mut Ui) {
    ui.next_size(24, 22);
    ui.next_flags(ST_SUBTLE | ST_ICON_ONLY | ST_COMPACT | if commands::usable(app, PRESENTATION) { 0 } else { ST_DISABLED });
    ui.next_icon(commands::def(PRESENTATION).map_or(0, |d| d.icon));
    if ui.button(ID_STATUS, commands::label(PRESENTATION)) & EV_ACT != 0 {
        ui.cmd_run(PRESENTATION, 0);
    }
    ui.tooltip(&commands::tip(ui, PRESENTATION));
}

// the page's paint on black: the screen around the page dark, the paper and its shapes as the
// canvas draws them
struct OnBlack(Rc<PagePaint>);

impl DgPaint for OnBlack {
    fn paint_under(&self, g: &mut Gfx, f: &DgFrame) {
        let k = g.dc.clip;
        g.dc.set_color(0xFF00_0000);
        g.dc.fill(g.sf, k[0], k[1], k[2] - k[0], k[3] - k[1]);
        self.0.paint_under(g, f);
    }

    fn damage(&self, from: u32, to: u32) -> Option<[f32; 4]> {
        self.0.damage(from, to)
    }

    fn paint(&self, g: &mut Gfx, f: &DgFrame) {
        self.0.paint(g, f);
    }
}

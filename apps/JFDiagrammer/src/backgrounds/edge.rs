// edge -- (JD22 pages, PG-14) a page's size dragged at its edge with Ctrl, as in Visio ("To
// resize the page, hold down Ctrl and drag an edge of the page", Visio 2016 Step by Step,
// chapter 3): only the page shown changes; at the left or bottom edge the drawing moves with the
// origin and the rulers' origin with it, so every shape keeps its ruler coordinates
// (diagram_core::pagesetup::resize_edge; Annahme: Visio's handling of the left and bottom edge)
//
//   edge_drag(app, ui) -> taken   edit_canvas.rs before the edit layer: Ctrl over a page edge
//                        shows the resize pointer; a press there starts the drag (the edit
//                        layer sits it out), the new edge shows as a dashed line, the release
//                        resizes the page in one undo step, Esc ends the drag without a change
//   edge_hover(app, ui)  the edge under the pointer while Ctrl is held (None: none)

use diagram_core::pagesetup::{self, Edge};
use diagram_core::PageRef;
use ui::*;

use crate::viewer::DIP;
use crate::Diagrammer;

// the edge drag in progress
struct Drag {
    page: PageRef,
    edge: Edge,
    // where it started and is now (world DIP)
    from: [f32; 2],
    now: [f32; 2],
}

/// the page edge being dragged
#[derive(Default)]
pub(crate) struct EdgeState {
    drag: Option<Drag>,
}

// the page shown and its size on paper (world DIP: x right, y down from the page's top)
fn sheet(app: &Diagrammer) -> Option<(PageRef, f32, f32, f64)> {
    let o = app.opened.as_ref()?;
    let page = crate::design_gallery::page_shown(app)?;
    let [w, h] = pagesetup::size(&o.doc, page);
    let s = pagesetup::scale(&o.doc, page);
    Some((page, (w * s * DIP) as f32, (h * s * DIP) as f32, s))
}

/// the edge under the pointer while Ctrl is held (None: none, or not over the canvas)
pub(crate) fn edge_hover(app: &Diagrammer, ui: &Ui) -> Option<Edge> {
    if ui.mods() & (MOD_CTRL | MOD_SHIFT | MOD_ALT) != MOD_CTRL || app.opened.as_ref().is_some_and(|o| o.ed.read_only) {
        return None;
    }
    let (_, w, h, _) = sheet(app)?;
    let vp = app.canvas.vp;
    let (mx, my) = ui.mouse();
    let r = vp.rect;
    if mx < r[0] || my < r[1] || mx >= r[0] + r[2] || my >= r[1] + r[3] {
        return None;
    }
    let p = vp.to_world(mx as f32, my as f32);
    let tol = (ui.dp(5) as f64 / vp.scale().max(1e-6)) as f32;
    let within_x = p[0] > -tol && p[0] < w + tol;
    let within_y = p[1] > -tol && p[1] < h + tol;
    if within_y && p[0].abs() <= tol {
        Some(Edge::Left)
    } else if within_y && (p[0] - w).abs() <= tol {
        Some(Edge::Right)
    } else if within_x && p[1].abs() <= tol {
        Some(Edge::Top)
    } else if within_x && (p[1] - h).abs() <= tol {
        Some(Edge::Bottom)
    } else {
        None
    }
}

fn cursor(edge: Edge) -> u32 {
    match edge {
        Edge::Left | Edge::Right => CUR_SIZE_WE,
        _ => CUR_SIZE_NS,
    }
}

/// before the edit layer (see the file header) -> the edit layer sits this pass out
pub(crate) fn edge_drag(app: &mut Diagrammer, ui: &mut Ui) -> bool {
    let vp = app.canvas.vp;
    let (mx, my) = ui.mouse();
    let at = vp.to_world(mx as f32, my as f32);
    if let Some(d) = app.more.bg.edge.drag.as_mut() {
        d.now = at;
        let edge = d.edge;
        ui.cursor_next(cursor(edge));
        if ui.key(VK_ESCAPE) {
            app.more.bg.edge.drag = None;
            ui.repass();
            return true;
        }
        if ui.mbtn() & (1 << BTN_LEFT) == 0 {
            let Some(d) = app.more.bg.edge.drag.take() else { return true };
            finish(app, ui, d);
            return true;
        }
        outline(app, ui);
        return true;
    }
    let Some(edge) = edge_hover(app, ui) else { return false };
    ui.cursor_next(cursor(edge));
    if ui.pressed() & (1 << BTN_LEFT) != 0 {
        let Some((page, _, _, _)) = sheet(app) else { return false };
        app.more.bg.edge.drag = Some(Drag { page, edge, from: at, now: at });
        ui.repass();
        return true;
    }
    false
}

// the outward move of the dragged edge (world DIP)
fn moved(d: &Drag) -> f32 {
    match d.edge {
        Edge::Left => d.from[0] - d.now[0],
        Edge::Right => d.now[0] - d.from[0],
        Edge::Top => d.from[1] - d.now[1],
        Edge::Bottom => d.now[1] - d.from[1],
    }
}

// the page's new outline as a dashed rectangle
fn outline(app: &Diagrammer, ui: &mut Ui) {
    let (Some(d), Some((_, w, h, _))) = (app.more.bg.edge.drag.as_ref(), sheet(app)) else { return };
    let m = moved(d);
    // world box of the new page: the dragged side moved out by m
    let (x0, y0, x1, y1) = match d.edge {
        Edge::Left => (-m, 0.0, w, h),
        Edge::Right => (0.0, 0.0, w + m, h),
        Edge::Top => (0.0, -m, w, h),
        Edge::Bottom => (0.0, 0.0, w, h + m),
    };
    let vp = app.canvas.vp;
    let r = vp.rect;
    ui.clip_push(r[0], r[1], r[2], r[3]);
    ui.draw_color(ui.color(T_ACCENT) | 0xFF00_0000);
    let c = [vp.to_screen([x0, y0]), vp.to_screen([x1, y0]), vp.to_screen([x1, y1]), vp.to_screen([x0, y1])];
    for k in 0..4 {
        crate::edit_canvas::dashed(ui, c[k], c[(k + 1) % 4]);
    }
    ui.clip_pop();
}

// the release: the page resized (one undo step)
fn finish(app: &mut Diagrammer, ui: &mut Ui, d: Drag) {
    let Some((_, _, _, s)) = sheet(app) else { return };
    // world DIP on paper -> drawing inches
    let delta = moved(&d) as f64 / DIP / s.max(1e-9);
    let edge = d.edge;
    // the view keeps the drawing in place: the world's origin is the page's top left corner, so a
    // page grown to the left or at the top moves the drawing in the world
    let shift = matches!(edge, Edge::Left | Edge::Top);
    let Some(o) = app.opened.as_mut() else { return };
    let page = d.page;
    let r = crate::edit_doc::edit(o, crate::commands::label(crate::commands::PAGE_SIZE), true, |tx, eng| pagesetup::resize_edge(tx, eng, page, edge, delta));
    if r.is_ok_and(|c| c) && shift {
        let m = moved(&d) as f64;
        match edge {
            Edge::Left => app.canvas.vp.cx += m,
            _ => app.canvas.vp.cy += m,
        }
    }
    crate::pages::sync(app);
    ui.repass();
}

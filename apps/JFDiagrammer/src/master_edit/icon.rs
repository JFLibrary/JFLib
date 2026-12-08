// icon -- (JD50, RK-08, RK-09) Symbol bearbeiten: a plain pixel editor for a master's 32 x 32 icon
//
//   open(app, ui)        the target's master (ops::target): its icon (diagram_io::stencil::icon_of
//                        decoded), else one rendered from the shape
//   dialog(app, ui)      every pass: the pixels (a click or a drag paints with the tool: pen, fill,
//                        eraser), Visio's 16 colours and "transparent", Aus dem Shape neu erzeugen,
//                        the icon at its own size; OK writes it (Visio's kind: 4 bits, 16 colours,
//                        a mask) and turns IconUpdate off, so the next change of the master keeps
//                        it
//
// Keyboard: the pixels are one Tab stop; the arrows move the cursor (a frame), Space or Enter
// paints there; screen readers hear the cursor's row, column and colour.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_io::stencil::{self as own, MasterProps, ICON_SIDE};
use ui::i18n::{t, tf};
use ui::*;

use super::ops::{self, Target};
use crate::stencils;
use crate::{edit_doc, Diagrammer};

const ID: u32 = 0x7A53_0000;
const N: usize = ICON_SIDE;

/// Visio's 16 colours (the classic palette of its icon editor)
const PALETTE: [[u8; 3]; 16] = [
    [0, 0, 0],
    [128, 0, 0],
    [0, 128, 0],
    [128, 128, 0],
    [0, 0, 128],
    [128, 0, 128],
    [0, 128, 128],
    [192, 192, 192],
    [128, 128, 128],
    [255, 0, 0],
    [0, 255, 0],
    [255, 255, 0],
    [0, 0, 255],
    [255, 0, 255],
    [0, 255, 255],
    [255, 255, 255],
];
// i18n
const COLOR_NAMES: [&str; 17] = [
    "Schwarz", "Dunkelrot", "Dunkelgrün", "Oliv", "Dunkelblau", "Violett", "Blaugrün", "Hellgrau", "Grau", "Rot", "Hellgrün", "Gelb", "Blau", "Magenta", "Türkis", "Weiß", "Transparent",
];

/// the editor's state
pub(crate) struct IconEd {
    pub open: Shared<i32>,
    target: Option<Target>,
    px: Vec<Option<[u8; 3]>>,
    /// 0 pen, 1 fill, 2 eraser
    tool: i32,
    /// an index into PALETTE (16: transparent)
    color: i32,
    cursor: usize,
    /// the master's icon rendered from its shape (Aus dem Shape neu erzeugen)
    rendered: Vec<Option<[u8; 3]>>,
}

impl Default for IconEd {
    fn default() -> IconEd {
        IconEd { open: Shared::new(0), target: None, px: Vec::new(), tool: 0, color: 0, cursor: 0, rendered: Vec::new() }
    }
}

/// Symbol bearbeiten for the commands' master (the master window's, the explorer's)
pub(crate) fn open(app: &mut Diagrammer, ui: &mut Ui) {
    if let Some(t) = ops::target(app) {
        open_for(app, ui, t);
    }
}

/// Symbol bearbeiten for this master
pub(crate) fn open_for(app: &mut Diagrammer, ui: &mut Ui, target: Target) {
    let Some(doc) = ops::doc_of(app, target) else { return };
    let m = master(target);
    if doc.master(m).is_none() {
        return;
    }
    let mut copy = match target {
        Target::Window(_) => super::window::current(app).map(|x| x.0).unwrap_or_else(|| doc.clone()),
        _ => doc.clone(),
    };
    let rendered = own::master_icon(&mut copy, m).ok().and_then(|ico| own::icon_decode(&ico)).unwrap_or_else(|| alloc::vec![None; N * N]);
    let px = own::icon_of(doc, m).and_then(|ico| own::icon_decode(&ico)).unwrap_or_else(|| rendered.clone());
    app.more.masters.icon = IconEd { open: Shared::new(1), target: Some(target), px, tool: 0, color: 0, cursor: 0, rendered };
    ui.repass();
}

fn master(t: Target) -> diagram_core::MasterRef {
    match t {
        Target::Stencil(_, m) | Target::Drawing(m) | Target::Window(m) => m,
    }
}

fn argb(c: Option<[u8; 3]>) -> u32 {
    match c {
        Some([r, g, b]) => 0xFF00_0000 | (r as u32) << 16 | (g as u32) << 8 | b as u32,
        None => 0,
    }
}

// paint with the tool at pixel k
fn paint(e: &mut IconEd, k: usize) {
    if k >= e.px.len() {
        return;
    }
    let c = if e.tool == 2 || e.color == 16 { None } else { Some(PALETTE[e.color.clamp(0, 15) as usize]) };
    if e.tool != 1 {
        e.px[k] = c;
        return;
    }
    // fill: the pixels of the same colour around it (4 neighbours)
    let old = e.px[k];
    if old == c {
        return;
    }
    let mut stack = alloc::vec![k];
    while let Some(i) = stack.pop() {
        if e.px[i] != old {
            continue;
        }
        e.px[i] = c;
        let (x, y) = (i % N, i / N);
        if x > 0 {
            stack.push(i - 1);
        }
        if x + 1 < N {
            stack.push(i + 1);
        }
        if y > 0 {
            stack.push(i - N);
        }
        if y + 1 < N {
            stack.push(i + N);
        }
    }
}

// the name of a pixel's colour
fn color_name(c: Option<[u8; 3]>) -> String {
    match c {
        None => String::from(t(COLOR_NAMES[16])),
        Some(rgb) => match PALETTE.iter().position(|p| *p == rgb) {
            Some(i) => String::from(t(COLOR_NAMES[i])),
            None => format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]),
        },
    }
}

/// the editor (every pass)
pub(crate) fn dialog(app: &mut Diagrammer, ui: &mut Ui) {
    let open = app.more.masters.icon.open.clone();
    if !ui.dialog_begin(ID, crate::commands::label(crate::commands::MASTER_ICON), &open) {
        return;
    }
    let e = &mut app.more.masters.icon;
    ui.box_begin(0, BOX_H, 16);
    // the pixels
    let cell = ui.dp(10);
    let side = cell * N as i32;
    let r = ui.place(side, side);
    let ev = ui.behave(ID + 1, HB_FOCUS | HB_MOVES);
    let (mx, my) = ui.mouse();
    if ev & EV_HELD != 0 && mx >= r[0] && my >= r[1] && mx < r[0] + side && my < r[1] + side {
        let k = ((my - r[1]) / cell) as usize * N + ((mx - r[0]) / cell) as usize;
        e.cursor = k;
        if e.tool != 1 || ev & EV_ACT != 0 || ui.pressed() & (1 << BTN_LEFT) != 0 {
            paint(e, k);
        }
    }
    if ev & EV_FOCUS != 0 {
        let (x, y) = (e.cursor % N, e.cursor / N);
        if ui.key(VK_LEFT) && x > 0 {
            e.cursor -= 1;
        }
        if ui.key(VK_RIGHT) && x + 1 < N {
            e.cursor += 1;
        }
        if ui.key(VK_UP) && y > 0 {
            e.cursor -= N;
        }
        if ui.key(VK_DOWN) && y + 1 < N {
            e.cursor += N;
        }
        if ui.key(VK_SPACE) || ui.key(VK_RETURN) {
            let k = e.cursor;
            paint(e, k);
        }
    }
    // draw: a checker under transparent pixels, the grid's lines, the cursor
    for (k, c) in e.px.iter().enumerate() {
        let (x, y) = (r[0] + (k % N) as i32 * cell, r[1] + (k / N) as i32 * cell);
        match c {
            Some(_) => {
                ui.draw_color(argb(*c));
                ui.draw_rect(x, y, cell, cell);
            }
            None => {
                let h = cell / 2;
                for (dx, dy, light) in [(0, 0, true), (h, 0, false), (0, h, false), (h, h, true)] {
                    ui.draw_color(if light { 0xFFF0_F0F0 } else { 0xFFC8_C8C8 });
                    ui.draw_rect(x + dx, y + dy, if dx == 0 { h } else { cell - h }, if dy == 0 { h } else { cell - h });
                }
            }
        }
    }
    let line = ui.color(T_DIVIDER);
    ui.draw_color(line);
    for i in 0..=N as i32 {
        ui.draw_rect(r[0] + i * cell, r[1], 1, side);
        ui.draw_rect(r[0], r[1] + i * cell, side, 1);
    }
    if ev & EV_FOCUS != 0 {
        let (x, y) = (r[0] + (e.cursor % N) as i32 * cell, r[1] + (e.cursor / N) as i32 * cell);
        ui.draw_color(ui.color(T_ACCENT));
        for (a, b, w, h) in [(x, y, cell, 2), (x, y + cell - 2, cell, 2), (x, y, 2, cell), (x + cell - 2, y, 2, cell)] {
            ui.draw_rect(a, b, w, h);
        }
    }
    let here = tf("Symbol, Zeile {}, Spalte {}: {}", &[&format!("{}", e.cursor / N + 1), &format!("{}", e.cursor % N + 1), &color_name(e.px.get(e.cursor).copied().flatten())]);
    ui.sem(K_CANVAS, ID + 1, Some(&here), 0);
    // tools, colours, the rendered icon, the icon at its size
    ui.box_begin(0, BOX_V, 8);
    ui.box_begin(0, BOX_H, 12);
    ui.radio(ID + 2, t("Stift"), &mut e.tool, 0);
    ui.radio(ID + 3, t("Füllen"), &mut e.tool, 1);
    ui.radio(ID + 4, t("Radierer"), &mut e.tool, 2);
    ui.box_end();
    for row in 0..3 {
        ui.box_begin(0, BOX_H, 4);
        for i in row * 6..((row + 1) * 6).min(17) {
            let s = ui.dp(22);
            let rr = ui.place(s, s);
            let ev = ui.behave(ID + 0x10 + i as u32, HB_FOCUS);
            if ev & EV_ACT != 0 {
                e.color = i as i32;
                if e.tool == 2 {
                    e.tool = 0;
                }
            }
            let c = if i < 16 { Some(PALETTE[i]) } else { None };
            ui.draw_color(if i == e.color as usize { ui.color(T_ACCENT) } else { line });
            ui.draw_rect(rr[0], rr[1], rr[2], rr[3]);
            match c {
                Some(_) => {
                    ui.draw_color(argb(c));
                    ui.draw_rect(rr[0] + 2, rr[1] + 2, rr[2] - 4, rr[3] - 4);
                }
                None => {
                    ui.draw_color(0xFFF0_F0F0);
                    ui.draw_rect(rr[0] + 2, rr[1] + 2, rr[2] - 4, rr[3] - 4);
                    ui.draw_color(0xFFD0_3030);
                    ui.draw_rect(rr[0] + 3, rr[1] + rr[3] / 2 - 1, rr[2] - 6, 2);
                }
            }
            ui.sem(K_SWATCH, ID + 0x10 + i as u32, Some(t(COLOR_NAMES[i])), (i as i32 == e.color) as i32);
        }
        ui.box_end();
    }
    ui.next_size(220, 0);
    if ui.button(ID + 5, t("Aus dem Shape neu erzeugen")) & EV_ACT != 0 {
        e.px = e.rendered.clone();
    }
    ui.next_size(220, 0);
    ui.text(TS_CAPTION | TX_SECONDARY, t("In Originalgröße"));
    let rr = ui.place(N as i32, N as i32);
    for (k, c) in e.px.iter().enumerate() {
        if c.is_some() {
            ui.draw_color(argb(*c));
            ui.draw_rect(rr[0] + (k % N) as i32, rr[1] + (k / N) as i32, 1, 1);
        }
    }
    ui.box_end();
    ui.box_end();
    let r = ui.dialog_buttons(Some(t("OK")), None, Some(t("Abbrechen")));
    ui.dialog_end();
    if r == DLG_PRIMARY {
        apply(app, ui);
    }
    if r != DLG_NONE {
        open.set(0);
        ui.repass();
    }
}

// the pixels as the master's icon; IconUpdate off
fn apply(app: &mut Diagrammer, ui: &mut Ui) {
    let e = &app.more.masters.icon;
    let Some(target) = e.target else { return };
    let ico = own::icon_encode(&e.px);
    let m = master(target);
    let lang = stencils::lang();
    let write = |tx: &mut diagram_core::Transaction| -> Result<(), diagram_core::EditError> {
        own::set_icon(tx, m, &ico)?;
        let mut p = MasterProps::of(tx.doc(), m, lang);
        if p.icon_update {
            p.icon_update = false;
            own::set_master_props(tx, m, &p, lang)?;
        }
        Ok(())
    };
    match target {
        Target::Stencil(key, _) => {
            {
                let Some(l) = app.stencils.get_mut(key) else { return };
                let mut tx = l.doc.transaction(t("Symbol bearbeiten"));
                if write(&mut tx).is_ok() {
                    tx.commit();
                    l.rebuild_entries();
                    l.dirty = true;
                }
            }
            stencils::save_favorites(app, ui, key);
        }
        Target::Drawing(_) | Target::Window(_) => {
            let Some(o) = app.opened.as_mut() else { return };
            let _ = edit_doc::edit(o, t("Symbol bearbeiten"), true, |tx, _| write(tx));
        }
    }
}

/// Symbol neu erzeugen: the icon rendered from the master again (IconUpdate on)
pub(crate) fn render(app: &mut Diagrammer, ui: &mut Ui) {
    let Some(target) = ops::target(app) else { return };
    let Some(doc) = ops::doc_of(app, target) else { return };
    let m = master(target);
    let mut copy = match target {
        Target::Window(_) => super::window::current(app).map(|x| x.0).unwrap_or_else(|| doc.clone()),
        _ => doc.clone(),
    };
    let Ok(ico) = own::master_icon(&mut copy, m) else { return };
    let lang = stencils::lang();
    let write = |tx: &mut diagram_core::Transaction| -> Result<(), diagram_core::EditError> {
        own::set_icon(tx, m, &ico)?;
        let mut p = MasterProps::of(tx.doc(), m, lang);
        if !p.icon_update {
            p.icon_update = true;
            own::set_master_props(tx, m, &p, lang)?;
        }
        Ok(())
    };
    match target {
        Target::Stencil(key, _) => {
            {
                let Some(l) = app.stencils.get_mut(key) else { return };
                let mut tx = l.doc.transaction(t("Symbol neu erzeugen"));
                if write(&mut tx).is_ok() {
                    tx.commit();
                    l.rebuild_entries();
                    l.dirty = true;
                }
            }
            stencils::save_favorites(app, ui, key);
        }
        Target::Drawing(_) | Target::Window(_) => {
            let Some(o) = app.opened.as_mut() else { return };
            let _ = edit_doc::edit(o, t("Symbol neu erzeugen"), true, |tx, _| write(tx));
        }
    }
    ui.repass();
}

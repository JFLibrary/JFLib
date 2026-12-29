// paint -- the few things JFCode draws itself in the NetLab look: rows, texts in a rectangle, the selection's colours

use ui::*;

/// text of a style in the middle of r's height from x on, cut at maxw px (0: not)
pub fn text(ui: &mut Ui, ts: u32, x: i32, r: [i32; 4], s: &str, color: u32, maxw: i32) -> i32 {
    let y = r[1] + (r[3] - ui.ts_line(ts)) / 2 + ui.ts_base(ts);
    ui.ts_font(ts);
    let (font, size) = ui.text.get_font();
    ui.cmd_text(x, y, s.as_bytes(), font, size, color, maxw);
    let w = ui.text.width(s);
    if maxw > 0 { w.min(maxw) } else { w }
}

pub fn width(ui: &mut Ui, ts: u32, s: &str) -> i32 {
    ui.ts_font(ts);
    ui.text.width(s)
}

/// an icon of px size (DIP) in the middle of r
pub fn icon(ui: &mut Ui, cp: u32, r: [i32; 4], dip: i32, color: u32) {
    let px = ui.dp(dip);
    ui.draw_color(color);
    ui.draw_icon(cp, r[0] + ((r[2] - px) >> 1), r[1] + ((r[3] - px) >> 1), px << 8);
}

pub fn fill(ui: &mut Ui, r: [i32; 4], c: u32) {
    if c >> 24 != 0 && r[2] > 0 && r[3] > 0 {
        ui.draw_color(c);
        ui.draw_rect(r[0], r[1], r[2], r[3]);
    }
}

/// the ground of a row: chosen (the accent's tint) or under the pointer
pub fn row(ui: &mut Ui, r: [i32; 4], sel: bool, ev: u32) {
    if sel {
        let c = theme::color_mix(ui.color(T_LAYER) | 0xFF00_0000, ui.color(T_ACCENT) | 0xFF00_0000, 48);
        fill(ui, r, c);
    } else if ev & (EV_HOVER | EV_HELD) != 0 {
        let c = ui.color(T_SUBTLE_HOVER);
        fill(ui, r, c);
    }
}

/// a small caption over a part of the side bar
pub fn section(ui: &mut Ui, s: &str) {
    let h = ui.dp(24);
    let r = ui.place(0, h);
    let c = ui.color(T_TEXT2);
    let x = r[0] + ui.dp(12);
    text(ui, TS_CAPTION, x, r, s, c, r[2] - ui.dp(16));
    ui.last_set(r, 0);
    ui.sem(K_TEXT, 0, Some(s), 0);
}

/// a flat button with an icon (24 x 24 DIP) and a tooltip
pub fn tool(ui: &mut Ui, id: u32, icon: u32, tip: &str, on: bool) -> bool {
    ui.next_size(26, 24);
    ui.next_flags(ST_SUBTLE | ST_ICON_ONLY | ST_COMPACT | if on { 0 } else { ST_DISABLED });
    ui.next_icon(icon);
    let ev = ui.button(id, tip);
    ui.tooltip(tip);
    ev & EV_ACT != 0
}

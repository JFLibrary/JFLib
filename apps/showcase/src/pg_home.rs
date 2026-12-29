// pg_home -- the start page: a banner, the look of everything at once, a tile per page

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use crate::art::{Shapes, Tile};
use crate::kit::Kit;
use crate::pages::{icon, GROUPS, P, PAGES};
use crate::{accent_row, Shared2, STYLES};
use ui::*;

const ID_BANNER: u32 = 1000;
const ID_TOUR: u32 = 1001;
const ID_DOCS: u32 = 1002;
const ID_STYLE: u32 = 1010; // .. 1016
const ID_DARK: u32 = 1020;
const ID_ACCENT: u32 = 1030; // .. 1036
const ID_SAMPLE: u32 = 1040;
const ID_TILE: u32 = 1100; // + index of PAGES

const WHITE: u32 = 0xFFFF_FFFF;
const SOFT: u32 = 0xE0FF_FFFF;

pub struct S {
    shapes: Rc<Shapes>,
    ver: u32,
    sample: (i32, i32, i32, String),
}

impl Default for S {
    fn default() -> S {
        S { shapes: Rc::new(Shapes { t: core::cell::Cell::new(0), page: Default::default(), calm: Default::default() }), ver: 0, sample: (1, 1, 60, String::new()) }
    }
}

// a line of text in a colour of its own (ui.text takes the theme's)
fn line(ui: &mut Ui, ts: u32, s: &str, argb: u32) {
    let base = ui.ts_base(ts);
    let (w, h) = (ui.text.width(s), ui.ts_line(ts));
    let r = ui.place(w, h);
    ui.ts_font(ts);
    ui.emit_text(r[0], r[1] + base, s, argb);
    ui.sem(K_TEXT, 0, Some(s), 0);
}

// `s` broken into lines of at most `w` px
fn broken(ui: &mut Ui, ts: u32, s: &str, w: i32) -> Vec<String> {
    let mut cur = String::new();
    ui.ts_font(ts);
    let mut out: Vec<String> = Vec::new();
    for word in s.split(' ') {
        let next = if cur.is_empty() { String::from(word) } else { alloc::format!("{cur} {word}") };
        if ui.text.width(&next) > w && !cur.is_empty() {
            out.push(core::mem::replace(&mut cur, String::from(word)));
        } else {
            cur = next;
        }
    }
    out.push(cur);
    out
}

impl S {
    pub fn tick(&mut self, ms: u32) {
        self.shapes.t.set(self.shapes.t.get().wrapping_add(ms));
        self.ver = self.ver.wrapping_add(1);
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &mut Kit, sh: &mut Shared2) {
        self.banner(ui, kit, sh);
        self.look(ui, kit, sh);
        self.tiles(ui, kit, sh);
    }

    fn banner(&mut self, ui: &mut Ui, kit: &Kit, sh: &mut Shared2) {
        let wide = kit.width >= 620;
        let edge = if wide { 32 } else { 20 };
        let ts = if kit.width >= 800 { TS_TITLE_LARGE } else { TS_TITLE };
        let room = ui.dp(if wide { (kit.width - 330).max(280) } else { kit.width - 40 });
        let title = broken(ui, ts, "Everything here is drawn by one Rust library.", room);
        let lede = broken(ui, TS_BODY, "Widgets, charts, editors and graphics from JFLib. Try them, change how they look, and read the code behind each one.", room);
        // as high as the text needs (it grows with the style's type and the text scale), and the
        // buttons, which stand below each other in a narrow window
        let text = title.len() as i32 * ui.ts_line(ts) + lede.len() as i32 * ui.ts_line(TS_BODY);
        let buttons = if wide { 40 } else { 88 };
        let high = (ui.px2dip(text) + 30 + buttons + 2 * edge).max(248);
        ui.next_size(-1, high);
        ui.box_begin(ID_BANNER, BOX_V | BOX_CLIP, 0);
        let r = ui.box_rect();
        self.shapes.calm.set(!wide || high > 330); // no room beside the text: only the quiet shapes behind it
        let page = (ui.color(T_BG) | 0xFF00_0000, if ui.style_name() == "classic" { 0 } else { ui.dp(8) });
        if self.shapes.page.replace(page) != page {
            self.ver = self.ver.wrapping_add(1);
        }
        let d: DrawRef = self.shapes.clone();
        ui.cmd_custom(r[0], r[1], r[2], r[3], Some(d), 0, self.ver);
        ui.next_size(-1, -1);
        ui.box_begin(0, BOX_V | BOX_CENTER | BOX_XSTART | pad(edge as u32), 0);
        for l in &title {
            line(ui, ts, l, WHITE);
        }
        ui.spacer(10);
        for l in &lede {
            line(ui, TS_BODY, l, SOFT);
        }
        ui.spacer(20);
        ui.box_begin(0, BOX_H | BOX_XCENTER | BOX_WRAP, 8);
        ui.next_icon(IC_FORWARD);
        if ui.button(ID_TOUR, "Start with buttons") & EV_ACT != 0 {
            sh.go = Some(P::Buttons);
        }
        ui.next_icon(IC_OPEN_IN_NEW_WINDOW);
        if ui.button(ID_DOCS, "Read the guide") & EV_ACT != 0 {
            ui.open_url("https://jflib.org/docs/index.html");
        }
        ui.box_end();
        ui.box_end();
        ui.box_end();
    }

    // the look, large: style, light or dark, accent, and a few widgets that show it at once
    fn look(&mut self, ui: &mut Ui, kit: &Kit, sh: &mut Shared2) {
        ui.box_begin(0, BOX_V | BOX_CARD | pad(16), 14);
        ui.box_begin(0, BOX_V, 2);
        ui.heading(2, TS_BODY_STRONG, "One app, seven styles");
        ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, "The whole gallery changes while it runs. The app's code stays the same.");
        ui.box_end();
        ui.box_begin(0, BOX_H | BOX_XCENTER | BOX_WRAP, 16);
        let names = STYLES.map(|s| s.1);
        let mut k = STYLES.iter().position(|s| s.0 == ui.style_name()).unwrap_or(0) as i32;
        if kit.width >= 640 {
            if ui.segmented(ID_STYLE, &mut k, &names) & EV_ACT != 0 {
                ui.set_style(STYLES[k as usize % STYLES.len()].0);
            }
        } else {
            ui.next_size(150, 0);
            crate::style_box(ui, ID_STYLE);
        }
        let mut dark = ui.theme_dark() as i32;
        if ui.switch(ID_DARK, "Dark", &mut dark) & EV_ACT != 0 {
            ui.theme_set(dark as u32);
        }
        accent_row(ui, sh, ID_ACCENT);
        ui.box_end();
        ui.separator();
        let (check, tool, level, name) = &mut self.sample;
        ui.box_begin(0, BOX_H | BOX_XCENTER | BOX_WRAP, 12);
        ui.accent_button(ID_SAMPLE, "Accent");
        ui.button(ID_SAMPLE + 1, "Standard");
        ui.checkbox(ID_SAMPLE + 2, "Check box", check);
        ui.radio(ID_SAMPLE + 3, "One", tool, 1);
        ui.radio(ID_SAMPLE + 4, "Two", tool, 2);
        ui.next_size(150, 0);
        ui.textbox(ID_SAMPLE + 5, Some("Type here"), name, 64);
        ui.next_size(150, 0);
        ui.slider(ID_SAMPLE + 6, level, &Range::new(0, 100, 1, 0));
        ui.next_size(110, 0);
        ui.progress(ID_SAMPLE + 7, *level, 100);
        ui.box_end();
        ui.box_end();
    }

    fn tiles(&mut self, ui: &mut Ui, kit: &Kit, sh: &mut Shared2) {
        let gap = 12;
        let cols = ((kit.width + gap) / (208 + gap)).clamp(1, 5);
        let w = (kit.width - gap * (cols - 1)) / cols;
        let (dark, hc) = (ui.theme_dark(), ui.high_contrast());
        for (g, (name, rgb)) in GROUPS.iter().enumerate() {
            ui.spacer(2);
            ui.heading(2, TS_SUBTITLE, name);
            let own: Vec<usize> = (0..PAGES.len()).filter(|&i| PAGES[i].group == g).collect();
            for part in own.chunks(cols as usize) {
                ui.box_begin(0, BOX_H, gap);
                for &i in part {
                    let p = &PAGES[i];
                    let draw: Option<DrawRef> = if hc { None } else { Some(Rc::new(Tile { rgb: *rgb, k: i as u32, dark })) };
                    let desc = CardDesc { title: p.title, icon: if hc { icon(i) } else { 0 }, text: p.text, picture_h: if hc { 0 } else { 76 }, draw, draw_ver: dark as u32, ..CardDesc::default() };
                    ui.next_size(w, 0);
                    if ui.action_card(ID_TILE + i as u32, p.title, &desc) & EV_ACT != 0 {
                        sh.go = Some(p.p);
                    }
                    if !hc {
                        let r = ui.last_rect();
                        let s = ui.dp(28);
                        ui.draw_color(WHITE);
                        let (x, y) = (r[0] + ui.dp(12), r[1] + (ui.dp(76) - s) / 2);
                        ui.draw_icon(icon(i), x, y, s << 8);
                    }
                }
                ui.box_end();
            }
        }
    }
}

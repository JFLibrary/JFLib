// pg_layout -- boxes and grids, tabs and panes, docking panels, windows inside the window

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::kit::{row, Kit};
use ui::*;

const P_FILES: u32 = 1;
const P_OUTLINE: u32 = 2;
const P_PROPS: u32 = 3;
const P_OUTPUT: u32 = 4;
const P_SEARCH: u32 = 5;
const P_HISTORY: u32 = 6;

const W_CALC: u32 = 1;
const W_NOTES: u32 = 2;
const W_CLOCK: u32 = 3;
const W_SYSTEM: u32 = 4;
const PROGRAMS: [(u32, &str, u32); 4] = [(W_CALC, "Calculator", IC_CALCULATOR), (W_NOTES, "Notes", IC_EDIT), (W_CLOCK, "Stopwatch", IC_HISTORY), (W_SYSTEM, "Monitor", IC_CURVE)];

const STEPS: [&str; 4] = ["Name", "Source", "Schedule", "Summary"];
/// where the windows stand at first (DeskState::save writes such a text): key, x, y, w, h, state
const DESK: &str = "desk 1\nwin 2 28 28 340 190 0\nwin 4 120 250 340 210 0\nwin 1 490 56 248 350 0\nactive 1";
const KEYS: [&str; 20] = ["C", "±", "%", "÷", "7", "8", "9", "×", "4", "5", "6", "−", "1", "2", "3", "+", "0", ".", "Del", "="];

pub struct S {
    gap: i32,
    tags: [i32; 9],
    form: (String, String, i32, i32),
    // panes
    tab: i32,
    open: (i32, i32),
    split: i32,
    step: usize,
    lines: i32,
    // docking
    dock: DockState,
    // desktop
    desk: DeskState,
    wins: Vec<u32>,
    calc: Calc,
    note: String,
    watch: (bool, u32, u32),
}

impl Default for S {
    fn default() -> S {
        let mut desk = DeskState::load(DESK).unwrap_or_default();
        desk.set_reserve([0, 0, 0, 44]);
        S {
            gap: 8,
            tags: [1, 0, 0, 1, 0, 0, 1, 0, 0],
            form: (String::new(), String::new(), 0, 1),
            tab: 0,
            open: (1, 0),
            split: 220,
            step: 1,
            lines: 3,
            dock: DockState::default(),
            desk,
            wins: alloc::vec![W_NOTES, W_SYSTEM, W_CALC],
            calc: Calc::default(),
            note: String::from("Drag my title bar to an edge: the window snaps to that half.\nDouble-click it to fill the desktop."),
            watch: (false, 0, 0),
        }
    }
}

#[derive(Default)]
struct Calc {
    text: String,
    // the exact number behind a shown result; None while the text is being typed
    val: Option<f64>,
    acc: f64,
    op: Option<char>,
    // an operator was pressed and no operand since: the next operator only replaces it
    waits: bool,
}

// 15 significant digits, as many as an f64 always holds; the rest of its digits say nothing
fn number(v: f64) -> String {
    if !v.is_finite() {
        return String::from("Error");
    }
    // + 0.0: no "-0"
    let s = format!("{:.14e}", v + 0.0);
    let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
    let exp: i32 = e.parse().unwrap_or(0);
    let short = |s: &str| String::from(if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { s });
    if (-6..15).contains(&exp) {
        short(&format!("{:.*}", (14 - exp) as usize, v + 0.0))
    } else {
        format!("{}e{exp}", short(m))
    }
}

// the power of ten of v's first digit
fn exp10(v: f64) -> i32 {
    format!("{v:e}").split_once('e').and_then(|(_, e)| e.parse().ok()).unwrap_or(0)
}

// a + b to the 15th digit of the larger one: 100.1 - 100 is 0.1 and 0.1 + 0.2 - 0.3 is 0, what an
// f64 has below that is the rounding of its binary digits
fn sum(a: f64, b: f64) -> f64 {
    let r = a + b;
    if r == 0.0 || !r.is_finite() {
        return r;
    }
    let digits = exp10(r) - exp10(a.abs().max(b.abs())) + 14;
    if digits < 0 { 0.0 } else { format!("{r:.*e}", digits as usize).parse().unwrap_or(r) }
}

impl Calc {
    fn value(&self) -> f64 {
        self.val.unwrap_or_else(|| self.text.parse().unwrap_or(0.0))
    }

    fn show(&mut self, v: f64) {
        self.text = number(v);
        self.val = Some(v);
        self.waits = false;
    }

    fn settle(&mut self) {
        let v = self.value();
        let r = match self.op {
            Some('+') => sum(self.acc, v),
            Some('−') => sum(self.acc, -v),
            Some('×') => self.acc * v,
            Some('÷') => self.acc / v,
            _ => v,
        };
        self.acc = r;
        self.show(r);
    }

    fn key(&mut self, k: &str) {
        match k {
            "C" => *self = Calc::default(),
            // the sign of what is typed, which goes on after it
            "±" if self.val.is_none() => {
                if self.text.starts_with('-') {
                    self.text.remove(0);
                } else if !self.text.is_empty() {
                    self.text.insert(0, '-');
                }
            }
            "±" => self.show(-self.value()),
            "%" => self.show(self.value() / 100.0),
            // only what is typed: a result is no text to shorten ("4.3e109")
            "Del" => {
                if self.val.is_none() {
                    self.text.pop();
                    if self.text == "-" {
                        self.text.clear();
                    }
                }
            }
            "=" => {
                self.settle();
                self.op = None;
            }
            "+" | "−" | "×" | "÷" => {
                if !self.waits {
                    self.settle();
                }
                self.op = k.chars().next();
                self.waits = true;
            }
            _ => {
                if self.val.take().is_some() {
                    self.text.clear();
                }
                self.waits = false;
                if self.text.trim_start_matches('-').len() < 14 && !(k == "." && self.text.contains('.')) {
                    self.text.push_str(k);
                }
            }
        }
    }
}

// a coloured block with a caption: what a box does with its children
fn block(ui: &mut Ui, label: &str) {
    ui.box_begin(0, BOX_V | BOX_LAYER | BOX_CENTER | BOX_XCENTER | pad(8), 0);
    ui.text(TS_CAPTION, label);
    ui.box_end();
}

impl S {
    pub fn boxes(&mut self, ui: &mut Ui, kit: &mut Kit) {
        kit.example(ui, "layout.fill", "Rows and fill weights", "Fixed, natural and filling children in one row. Resize the window to see who gives way.", |ui| {
            // <layout.fill>
            ui.box_begin(0, BOX_H, 8);
            ui.next_size(120, 48);
            block(ui, "120 wide");
            block(ui, "as wide as its text");
            ui.next_size(-1, 48);
            block(ui, "takes one share");
            ui.next_size(-2, 48);
            block(ui, "takes two shares");
            ui.box_end();
            // </layout.fill>
        });

        kit.example(ui, "layout.wrap", "Wrapping rows", "What does not fit starts a new row: tags, legends, palettes.", |ui| {
            // <layout.wrap>
            ui.next_size(240, 0);
            ui.slider(ui.id("gap"), &mut self.gap, &Range::new(2, 24, 1, RG_TIP));
            ui.box_begin(0, BOX_H | BOX_WRAP, self.gap);
            for (i, name) in ["Rust", "Widgets", "Layout", "Accessibility", "WebAssembly", "Wayland", "Typography", "Charts", "Offline"].iter().enumerate() {
                ui.toggle_button(ui.id(name), name, &mut self.tags[i]);
            }
            ui.box_end();
            // </layout.wrap>
        });

        kit.example(ui, "layout.grid", "Grid box", "Columns by content, by share or fixed; cells span rows and columns.", |ui| {
            // <layout.grid>
            let (name, about, public, notify) = &mut self.form;
            ui.next_size(560, 0);
            ui.gridbox_begin(0, &[0, -1, 120], 0, 10);
            ui.text(TS_BODY, "Project");
            ui.textbox(ui.id("name"), Some("Untitled"), name, 64);
            ui.button(ui.id("pick"), "Browse…");
            ui.text(TS_BODY, "Description");
            ui.next_span(2, 1); // the field takes the last two columns
            ui.textbox(ui.id("about"), Some("What it is about"), about, 256);
            ui.next_span(1, 2); // the label stands beside two rows
            ui.next_align(AL_START, AL_START);
            ui.text(TS_BODY, "Options");
            ui.next_span(2, 1);
            ui.checkbox(ui.id("public"), "Everyone may see it", public);
            ui.next_span(2, 1);
            ui.checkbox(ui.id("notify"), "Tell me about changes", notify);
            ui.gridbox_end();
            // </layout.grid>
        });

        kit.example(ui, "layout.align", "Alignment", "Children keep their size and sit at the start, the centre or the end of the cross axis.", |ui| {
            // <layout.align>
            ui.box_begin(0, BOX_H, 12);
            for (name, how) in [("start", BOX_XSTART), ("centre", BOX_XCENTER), ("end", BOX_XEND), ("stretch", 0)] {
                ui.next_size(-1, 0);
                ui.box_begin(0, BOX_V | BOX_LAYER | how | pad(8), 6);
                ui.text(TS_CAPTION | TX_SECONDARY, name);
                ui.button(ui.id(name), "Button");
                ui.box_end();
            }
            ui.box_end();
            // </layout.align>
        });
    }

    pub fn containers(&mut self, ui: &mut Ui, kit: &mut Kit) {
        kit.example(ui, "panes.tabs", "Tabs", "Arrow keys move between them, Home and End jump.", |ui| {
            // <panes.tabs>
            ui.tabs(ui.id("tabs"), &mut self.tab, &["General", "Appearance", "Advanced"]);
            ui.box_begin(0, BOX_V | pad(4), 6);
            match self.tab {
                0 => ui.text(TS_BODY | TX_WRAP, "The first tab: name, language, where to start."),
                1 => ui.text(TS_BODY | TX_WRAP, "The second tab: theme, density, type size."),
                _ => ui.text(TS_BODY | TX_WRAP, "The third tab: what most people never touch."),
            }
            ui.box_end();
            // </panes.tabs>
        });

        kit.example(ui, "panes.expander", "Expanders", "Details that open on request.", |ui| {
            // <panes.expander>
            if ui.expander_begin(ui.id("one"), "Delivery address", &mut self.open.0) != 0 {
                ui.text(TS_BODY, "1 Example Street, 12345 Sampletown");
                ui.text(TS_CAPTION | TX_SECONDARY, "Leave with a neighbour if nobody is home.");
            }
            ui.expander_end();
            if ui.expander_begin(ui.id("two"), "Order details", &mut self.open.1) != 0 {
                ui.key_value("Items", "3", 120);
                ui.key_value("Weight", "1.4 kg", 120);
            }
            ui.expander_end();
            // </panes.expander>
        });

        kit.example(ui, "panes.split", "Splitter and scroll views", "Drag the bar between the panes. Each pane scrolls on its own.", |ui| {
            // <panes.split>
            ui.next_size(-1, 190);
            ui.split_begin(ui.id("split"), self.split, false);
            for (pane, title) in [(0, "Left"), (1, "Right")] {
                ui.next_size(-1, -1);
                ui.scroll_begin(ui.id(title), SC_V | BOX_LAYER);
                ui.box_begin(0, BOX_V | pad(12), 6);
                ui.text(TS_BODY_STRONG, title);
                for i in 1..=14 {
                    ui.text(TS_BODY | TX_SECONDARY, &format!("Line {i}"));
                }
                ui.box_end();
                ui.scroll_end();
                if pane == 0 {
                    ui.split_next();
                }
            }
            ui.split_end(&mut self.split);
            // </panes.split>
        });

        kit.example(ui, "panes.wizard", "Wizard", "Steps beside the content; finished ones can be visited again.", |ui| {
            // <panes.wizard>
            ui.box_begin(0, BOX_H, 24);
            ui.next_size(170, 0);
            ui.box_begin(0, BOX_V, 0);
            if let Some(k) = ui.wizard_steps(ui.id("steps"), &STEPS, self.step, &[]) {
                self.step = k;
            }
            ui.box_end();
            ui.next_size(-1, 0);
            ui.box_begin(0, BOX_V, 12);
            ui.text(TS_SUBTITLE, STEPS[self.step]);
            ui.text(TS_BODY | TX_SECONDARY | TX_WRAP, "The fields of this step would stand here.");
            ui.spacer(-1);
            row(ui, 8, |ui| {
                ui.next_flags(if self.step == 0 { ST_DISABLED } else { 0 });
                if ui.button(ui.id("back"), "Back") & EV_ACT != 0 {
                    self.step -= 1;
                }
                let last = self.step + 1 == STEPS.len();
                if ui.accent_button(ui.id("next"), if last { "Finish" } else { "Next" }) & EV_ACT != 0 {
                    if last {
                        ui.toast(IB_SUCCESS, "Finished", "The wizard starts over.", 2500);
                    }
                    self.step = (self.step + 1) % STEPS.len();
                }
            });
            ui.box_end();
            ui.box_end();
            // </panes.wizard>
        });

        kit.example(ui, "panes.list", "Virtual list", "A thousand rows, and only those in view are built.", |ui| {
            // <panes.list>
            ui.next_size(-1, 180);
            let (first, end) = ui.list_begin(ui.id("list"), &mut self.lines, 1000, 0);
            for i in first..end {
                ui.list_item(i, &format!("Entry {}", i + 1));
            }
            ui.list_end(&mut self.lines);
            ui.text(TS_CAPTION | TX_SECONDARY, &format!("Selected: entry {}", self.lines + 1));
            // </panes.list>
        });
    }

    // ------------------------------------------------------------------ docking

    pub fn docking(&mut self, ui: &mut Ui, kit: &mut Kit) {
        row(ui, 8, |ui| {
            if ui.button(ui.id("reset"), "Reset layout") & EV_ACT != 0 {
                self.dock.reset();
            }
            let mut on = self.dock.visible(P_HISTORY) as i32;
            if ui.toggle_button(ui.id("history"), "History panel", &mut on) & EV_ACT != 0 {
                self.dock.toggle(P_HISTORY);
            }
            kit.code_button(ui, "dock.area");
            if kit.width >= 700 {
                ui.text(TS_CAPTION | TX_SECONDARY, "Hold a tab for a moment, then drag it.");
            }
        });
        kit.code(ui, "dock.area");
        // <dock.area>
        let panels = [
            DockPanel::new(P_FILES, "Files", IC_FOLDER).at(DOCK_LEFT, 0),
            DockPanel::new(P_OUTLINE, "Outline", IC_BULLETED_LIST).at(DOCK_LEFT, 0), // a tab beside Files
            DockPanel::new(P_PROPS, "Properties", IC_SETTINGS).at(DOCK_RIGHT, 0),
            DockPanel::new(P_OUTPUT, "Output", IC_DOCUMENT).at(DOCK_BOTTOM, 0).flags(DP_NOCLOSE),
            DockPanel::new(P_SEARCH, "Search", IC_SEARCH).at(DOCK_BOTTOM, 0),
            DockPanel::new(P_HISTORY, "History", IC_HISTORY).at(DOCK_RIGHT, 1).flags(DP_HIDDEN),
        ];
        ui.next_size(-1, -1);
        ui.dock_begin(ui.id("dock"), &mut self.dock, &panels);
        while let Some(p) = ui.dock_next(&mut self.dock) {
            ui.box_begin(0, BOX_V | pad(12), 6);
            self.panel(ui, p); // the content of one panel
            ui.box_end();
        }
        if ui.dock_end(&mut self.dock) {
            // the user changed the layout: self.dock.save() is a few lines of text to keep
        }
        // </dock.area>
    }

    fn panel(&mut self, ui: &mut Ui, p: u32) {
        match p {
            DOCK_CENTER => {
                ui.text(TS_SUBTITLE, "main.rs");
                ui.text(TS_BODY | TX_SECONDARY | TX_WRAP, "The document stays in the middle. The panels around it dock left, right and below, share tabs, and float.");
                let gs: usize = [DOCK_LEFT, DOCK_RIGHT, DOCK_BOTTOM].iter().map(|s| self.dock.groups(*s).len()).sum();
                ui.text(TS_CAPTION | TX_SECONDARY, &format!("{gs} docked groups, {} floating", self.dock.floats().len()));
            }
            P_FILES => {
                for (icon, name) in [(IC_FOLDER, "src"), (IC_DOCUMENT, "main.rs"), (IC_DOCUMENT, "view.rs"), (IC_FOLDER, "tests"), (IC_DOCUMENT, "Cargo.toml")] {
                    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
                    ui.icon(icon, 16);
                    ui.text(TS_BODY, name);
                    ui.box_end();
                }
            }
            P_OUTLINE => {
                for name in ["struct App", "fn init", "fn frame", "fn command"] {
                    ui.text(TS_BODY, name);
                }
            }
            P_PROPS => {
                for (k, v) in [("Width", "960"), ("Height", "640"), ("Scale", "125 %")] {
                    ui.key_value(k, v, 70);
                }
            }
            P_OUTPUT => {
                ui.text(TS_BODY | TX_ELLIPSIS, "Compiling showcase");
                ui.text(TS_BODY | TX_ELLIPSIS, "Finished, no warnings");
            }
            P_SEARCH => {
                ui.text(TS_BODY | TX_WRAP, "Nothing searched yet.");
            }
            _ => {
                for name in ["Opened main.rs", "Renamed view.rs"] {
                    ui.text(TS_BODY | TX_ELLIPSIS, name);
                }
            }
        }
    }

    // ------------------------------------------------------------------ a small desktop

    pub fn desktop(&mut self, ui: &mut Ui, kit: &mut Kit) {
        row(ui, 8, |ui| {
            for (k, name, icon) in PROGRAMS {
                ui.next_icon(icon);
                if ui.button(ui.id(name), name) & EV_ACT != 0 {
                    if !self.wins.contains(&k) {
                        self.wins.push(k);
                    }
                    self.desk.activate(k);
                }
            }
            kit.code_button(ui, "desk.area");
        });
        kit.code(ui, "desk.area");
        // <desk.area>
        let wins: Vec<DeskWin> = PROGRAMS
            .iter()
            .filter(|p| self.wins.contains(&p.0))
            .map(|&(key, title, icon)| match key {
                W_CALC => DeskWin::new(key, title, icon).size(248, 336).min(220, 300),
                _ => DeskWin::new(key, title, icon).size(340, 200).min(240, 140),
            })
            .collect();
        ui.next_size(-1, -1);
        let id = ui.id("desk");
        ui.desk_begin(id, &mut self.desk, &wins);
        while let Some(key) = ui.desk_next(&mut self.desk) {
            self.program(ui, key); // the content of one window, from the back to the front
        }
        ui.desk_taskbar_begin(id);
        ui.desk_taskbar(id, &mut self.desk, 0);
        ui.desk_taskbar_end();
        for ev in ui.desk_end(&mut self.desk) {
            if let DeskEv::Close(key) = ev {
                self.wins.retain(|&w| w != key);
                self.desk.forget(key);
            }
        }
        // </desk.area>
    }

    fn program(&mut self, ui: &mut Ui, key: u32) {
        ui.id_push(key);
        ui.next_size(-1, -1);
        match key {
            W_CALC => {
                ui.box_begin(0, BOX_V | pad(10), 8);
                let shown = if self.calc.text.is_empty() { "0" } else { self.calc.text.as_str() };
                // a long number in smaller type, on a line of the same height: the keys stay put
                let line = ui.ts_line(TS_TITLE);
                let r = ui.place(0, line);
                let ts = [TS_TITLE, TS_SUBTITLE].into_iter().find(|&ts| {
                    ui.ts_font(ts);
                    ui.text.width(shown) <= r[2]
                });
                ui.next_rect_px(r[0], r[1], r[2], r[3]);
                ui.text(ts.unwrap_or(TS_BODY_STRONG | TX_ELLIPSIS) | TX_RIGHT, shown);
                for (r, keys) in KEYS.chunks(4).enumerate() {
                    ui.next_size(-1, -1);
                    ui.box_begin(0, BOX_H, 6);
                    for (c, k) in keys.iter().enumerate() {
                        ui.next_size(-1, -1);
                        if *k == "=" {
                            ui.next_flags(ST_ACCENT);
                        }
                        if ui.button(ui.id_n((r * 4 + c) as u32), k) & EV_ACT != 0 {
                            self.calc.key(k);
                        }
                    }
                    ui.box_end();
                }
                ui.box_end();
            }
            W_NOTES => {
                ui.box_begin(0, BOX_V | pad(8), 0);
                ui.next_size(-1, -1);
                ui.textbox(ui.id("note"), None, &mut self.note, 4096 | TB_MULTI | TB_WRAP);
                ui.box_end();
            }
            W_CLOCK => {
                let (on, since, sum) = &mut self.watch;
                let now = ui.now();
                let ms = *sum + if *on { now.wrapping_sub(*since) } else { 0 };
                ui.box_begin(0, BOX_V | BOX_CENTER | BOX_XCENTER | pad(12), 12);
                ui.text(TS_TITLE_LARGE, &format!("{:02}:{:02}.{}", ms / 60000, ms / 1000 % 60, ms / 100 % 10));
                row(ui, 8, |ui| {
                    if ui.accent_button(ui.id("go"), if *on { "Stop" } else { "Start" }) & EV_ACT != 0 {
                        if *on {
                            *sum = ms;
                        }
                        *since = now;
                        *on = !*on;
                    }
                    if ui.button(ui.id("zero"), "Reset") & EV_ACT != 0 {
                        (*sum, *since) = (0, now);
                    }
                });
                ui.box_end();
                if *on {
                    ui.timer(TIMER_WATCH, 100);
                }
            }
            _ => {
                ui.box_begin(0, BOX_V | pad(12), 8);
                for (name, v, kind) in [("Processor", 34, BADGE_OK), ("Memory", 71, BADGE_WARN), ("Disk", 48, BADGE_OK)] {
                    ui.text(TS_CAPTION | TX_SECONDARY, &format!("{name}: {v} %"));
                    ui.next_size(-1, 0);
                    ui.meter(ui.id(name), v, 100, kind);
                }
                ui.box_end();
            }
        }
        ui.id_pop();
    }
}

/// redraws the stopwatch while it runs
pub const TIMER_WATCH: u32 = 3;

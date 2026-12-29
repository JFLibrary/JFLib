// kit -- what every page of the gallery is built from: example cards that show the code they run
//
//   kit.example(ui, "buttons.basic", title, note, |ui| { ... })
//
// The code of a card is no copy: it is the lines between `// <buttons.basic>` and
// `// </buttons.basic>` in the page's own source, which the program carries (SOURCES).  So the
// card cannot show something else than it does; tests/pages.uis opens every card's code and
// fails when a marker is missing.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

use ui::*;

// rustfmt-free lines: the snippets show them as they are
static SOURCES: [&str; 8] = [
    include_str!("pg_basic.rs"),
    include_str!("pg_input.rs"),
    include_str!("pg_layout.rs"),
    include_str!("pg_interact.rs"),
    include_str!("pg_data.rs"),
    include_str!("pg_editors.rs"),
    include_str!("pg_graphics.rs"),
    include_str!("pg_look.rs"),
];

/// shown for a name without markers (tests/pages.uis looks for it)
const MISSING: &str = "No code of this name in the sources";

/// the lines between the markers of `key`, without their common indentation
pub fn snippet(key: &str) -> Option<String> {
    let (open, close) = (alloc::format!("// <{key}>"), alloc::format!("// </{key}>"));
    for src in SOURCES {
        let mut lines: Vec<&str> = Vec::new();
        let mut on = false;
        for l in src.lines() {
            let t = l.trim();
            if t == close {
                on = false;
            } else if t == open {
                on = true;
            } else if on && !t.starts_with("// <") {
                lines.push(l);
            }
        }
        if lines.is_empty() {
            continue;
        }
        let cut = lines.iter().filter(|l| !l.trim().is_empty()).map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
        let v: Vec<&str> = lines.iter().map(|l| l.get(cut..).unwrap_or("")).collect();
        return Some(String::from(v.join("\n").trim_end()));
    }
    None
}

pub struct Kit {
    open: BTreeSet<&'static str>,
    docs: BTreeMap<&'static str, CodeDoc>,
    hl: Highlighter,
    /// every card shows its code (the switch in the top bar)
    pub all: i32,
    /// the page's content width (DIP), for layouts that change with it
    pub width: i32,
}

impl Kit {
    pub fn new() -> Kit {
        Kit { open: BTreeSet::new(), docs: BTreeMap::new(), hl: Highlighter::for_name("main.rs"), all: 0, width: 900 }
    }

    /// a card: title, what it shows, the live widgets of `body`, and the code behind them
    pub fn example(&mut self, ui: &mut Ui, key: &'static str, title: &str, note: &str, body: impl FnOnce(&mut Ui)) {
        ui.id_push_str(key);
        ui.box_begin(0, BOX_V | BOX_CARD | pad(16), 14);
        ui.box_begin(0, BOX_H | BOX_XSTART, 12);
        ui.next_size(-1, 0);
        ui.box_begin(0, BOX_V, 2);
        ui.heading(3, TS_BODY_STRONG, title);
        if !note.is_empty() {
            ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, note);
        }
        ui.box_end();
        self.code_button(ui, key);
        ui.box_end();
        body(ui);
        self.code(ui, key);
        ui.box_end();
        ui.id_pop();
    }

    /// the button that shows or hides the code of `key` (example has it; full pages place it)
    pub fn code_button(&mut self, ui: &mut Ui, key: &'static str) {
        let mut on = self.shown(key) as i32;
        ui.next_flags(ST_SUBTLE | ST_COMPACT);
        ui.next_icon(crate::symbols::SY_CODE);
        if ui.toggle_button(ui.id("show-code"), "Code", &mut on) & EV_ACT != 0 {
            if on != 0 {
                self.open.insert(key);
            } else {
                self.open.remove(key);
                self.all = 0;
            }
        }
        ui.tooltip("Show the Rust code of this example");
    }

    pub fn shown(&self, key: &'static str) -> bool {
        self.all != 0 || self.open.contains(key)
    }

    /// the code of `key` when it is shown
    pub fn code(&mut self, ui: &mut Ui, key: &'static str) {
        if !self.shown(key) {
            return;
        }
        let doc = self.docs.entry(key).or_insert_with(|| CodeDoc::from_text(&snippet(key).unwrap_or_default()));
        if doc.text().is_empty() {
            ui.text(TS_BODY, MISSING);
            return;
        }
        let lines = doc.line_count() as i32;
        ui.box_begin(0, BOX_V, 6);
        ui.next_size(-1, (lines * 19 + 14).min(420));
        ui.code_editor(ui.id("code-view"), doc, &self.hl, CE_READONLY | CE_NO_FIND | CE_NO_LINE);
        ui.box_begin(0, BOX_H | BOX_END, 0);
        ui.next_flags(ST_SUBTLE | ST_COMPACT);
        ui.next_icon(IC_COPY);
        if ui.button(ui.id("copy-code"), "Copy code") & EV_ACT != 0 {
            ui.clip_set(CLIP_TEXT, doc.text().as_bytes());
            ui.toast(IB_SUCCESS, "Copied", "The code is in the clipboard.", 2000);
        }
        ui.box_end();
        ui.box_end();
    }
}

/// a row of controls that wraps in a narrow window
pub fn row(ui: &mut Ui, gap: i32, f: impl FnOnce(&mut Ui)) {
    ui.box_begin(0, BOX_H | BOX_XCENTER | BOX_WRAP, gap);
    f(ui);
    ui.box_end();
}

/// a label over a control
pub fn field(ui: &mut Ui, w: i32, label: &str, f: impl FnOnce(&mut Ui)) {
    ui.next_size(w, 0);
    ui.box_begin(0, BOX_V, 4);
    ui.text(TS_CAPTION | TX_SECONDARY, label);
    f(ui);
    ui.box_end();
}

/// the sine of an angle in degrees (ui::deg_sincos gives the cosine first)
pub fn sin(deg: f64) -> f64 {
    deg_sincos(deg).1
}

/// xorshift32: the demo data come out the same in every run and on every platform
pub struct Rng(pub u32);

impl Rng {
    pub fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    /// 0 .. 1
    pub fn unit(&mut self) -> f64 {
        (self.next() >> 8) as f64 / 16_777_216.0
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.unit() * n as f64) as usize % n.max(1)
    }
}

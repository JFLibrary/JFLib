// palette -- the quick pick at the top of the window: files (Strg+P), > commands, : a line, @ a symbol, and the lists
// of the languages, the tasks and the configurations

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use ui::i18n::t;
use ui::*;

use crate::paint;
use crate::util;

pub const ID_PAL: u32 = 0x0020_0000;
const ROWS: usize = 14;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    /// by the first character: files, >, :, @
    #[default]
    Any,
    Lang,
    Task,
    Config,
}

#[derive(Clone, PartialEq, Debug)]
pub enum What {
    File(String),
    Cmd(u32),
    Line(usize),
    Lang(&'static str),
    Task(usize),
    Config(usize),
    None,
}

#[derive(Clone)]
pub struct Item {
    pub icon: u32,
    pub label: String,
    pub detail: String,
    pub right: String,
    pub what: What,
    /// what the typed text is compared with ("": the label)
    pub key: String,
}

impl Item {
    pub fn new(icon: u32, label: &str, detail: &str, what: What) -> Item {
        Item { icon, label: String::from(label), detail: String::from(detail), right: String::new(), what, key: String::new() }
    }
}

#[derive(Default)]
pub struct Palette {
    pub mode: Mode,
    pub text: String,
    pub open: bool,
    fresh: bool,
    sel: usize,
    top: usize,
    /// every item of the mode, those that fit
    all: Vec<Item>,
    fit: Vec<usize>,
    kind: u8,
    last: Option<String>,
}

impl Palette {
    pub fn show(&mut self, ui: &mut Ui, mode: Mode, text: &str) {
        self.mode = mode;
        self.text = String::from(text);
        self.last = None;
        self.kind = 0;
        self.fresh = true;
        self.open = true;
        let (w, _) = ui.client_size();
        let x = (w - ui.dp(620)) / 2;
        ui.popup_open_at(ID_PAL, x.max(0), ui.dp(34));
        ui.focus(ID_PAL + 1);
    }

    fn prefix(&self) -> u8 {
        match (self.mode, self.text.as_bytes().first()) {
            (Mode::Any, Some(b'>')) => b'>',
            (Mode::Any, Some(b':')) => b':',
            (Mode::Any, Some(b'@')) => b'@',
            _ => b' ',
        }
    }

    /// the pick in this pass; make(prefix, mode): the items of a list, asked once when it changes
    pub fn view(&mut self, ui: &mut Ui, mut make: impl FnMut(u8, Mode) -> Vec<Item>) -> Option<What> {
        if self.open && !ui.popup_is_open(ID_PAL) {
            self.open = false;
            self.all.clear();
        }
        let mut out = None;
        if ui.flyout_begin(ID_PAL, FL_OVER) {
            ui.next_size(608, 0);
            ui.box_begin(0, BOX_V | pad(6), 4);
            // (before the text box, which keeps these keys)
            let mut key = |vk| ui.capture_shortcut(vk, 0);
            let (up, down, pu, pd, enter) = (key(VK_UP), key(VK_DOWN), key(VK_PRIOR), key(VK_NEXT), key(VK_RETURN));
            ui.next_size(-1, 0);
            let hint = match self.mode {
                Mode::Any => t("Dateiname; > Befehle, : Zeile, @ Symbol"),
                Mode::Lang => t("Sprache wählen"),
                Mode::Task => t("Aufgabe wählen"),
                Mode::Config => t("Konfiguration wählen"),
            };
            ui.textbox(ID_PAL + 1, Some(hint), &mut self.text, 512);
            if self.fresh {
                self.fresh = false;
                let n = self.text.len();
                let s = self.text.clone();
                ui.textbox_select(ID_PAL + 1, &s, n, n);
            }
            let k = self.prefix();
            if self.kind != k {
                self.kind = k;
                self.all = make(k, self.mode);
                self.last = None;
            }
            if self.last.as_ref() != Some(&self.text) {
                self.last = Some(self.text.clone());
                self.filter();
                ui.repass();
            }
            let n = self.fit.len();
            if n > 0 {
                let page = ROWS - 1;
                if down {
                    self.sel = (self.sel + 1) % n;
                }
                if up {
                    self.sel = (self.sel + n - 1) % n;
                }
                if pd {
                    self.sel = (self.sel + page).min(n - 1);
                }
                if pu {
                    self.sel = self.sel.saturating_sub(page);
                }
            }
            self.top = self.top.min(self.sel).max((self.sel + 1).saturating_sub(ROWS));
            let mut pick = enter.then_some(self.sel);
            for i in self.top..(self.top + ROWS).min(n) {
                let it = &self.all[self.fit[i]];
                let r = ui.place(0, ui.dp(26));
                let id = ID_PAL + 0x10 + (i - self.top) as u32;
                let ev = ui.behave(id, 0);
                paint::row(ui, r, i == self.sel, ev);
                if ev & EV_ACT != 0 {
                    pick = Some(i);
                }
                let (c, c2) = (ui.color(T_TEXT), ui.color(T_TEXT2));
                let mut x = r[0] + ui.dp(8);
                if it.icon != 0 {
                    let p = ui.dp(16);
                    paint::icon(ui, it.icon, [x, r[1], p, r[3]], 16, c2);
                    x += p + ui.dp(8);
                }
                let mut end = r[0] + r[2] - ui.dp(8);
                if !it.right.is_empty() {
                    let w = paint::width(ui, TS_CAPTION, &it.right);
                    paint::text(ui, TS_CAPTION, end - w, r, &it.right, c2, 0);
                    end -= w + ui.dp(12);
                }
                x += paint::text(ui, TS_BODY, x, r, &it.label, c, (end - x).max(1)) + ui.dp(8);
                if !it.detail.is_empty() && end - x > ui.dp(24) {
                    paint::text(ui, TS_CAPTION, x, r, &it.detail, c2, end - x);
                }
                let label = it.label.clone();
                let s = ui.last_state() | if i == self.sel { SS_SELECTED as u32 } else { 0 };
                ui.last_set(r, s);
                ui.sem(K_LISTITEM, id, Some(&label), i as i32);
            }
            if n == 0 && k != b':' {
                ui.text(TS_BODY | TX_SECONDARY, t("Nichts gefunden"));
            }
            if n > ROWS {
                ui.text(TS_CAPTION | TX_SECONDARY, &format!("{} / {}", self.sel + 1, n));
            }
            ui.box_end();
            if let Some(i) = pick {
                out = Some(match k {
                    b':' => self.text[1..].trim().parse::<usize>().map_or(What::None, |l| What::Line(l.saturating_sub(1))),
                    _ => self.fit.get(i).map_or(What::None, |&i| self.all[i].what.clone()),
                });
                ui.popup_close();
                self.open = false;
            }
        }
        ui.flyout_end();
        out
    }

    fn filter(&mut self) {
        let q = if self.kind == b' ' { self.text.trim() } else { self.text[1..].trim() };
        self.fit.clear();
        (self.sel, self.top) = (0, 0);
        if self.kind == b':' {
            return;
        }
        let mut v: Vec<(i32, usize)> =
            self.all.iter().enumerate().filter_map(|(i, x)| util::fuzzy(q, if x.key.is_empty() { &x.label } else { &x.key }).map(|s| (s, i))).collect();
        if !q.is_empty() {
            v.sort_by_key(|(s, i)| (-s, *i));
        }
        self.fit = v.into_iter().take(500).map(|x| x.1).collect();
    }
}

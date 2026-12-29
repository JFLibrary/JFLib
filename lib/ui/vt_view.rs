// vt_view -- ui.vt: a terminal's screen (ui/vt.rs) as a widget: it shows the grid, collects keys,
// text, the input method and the mouse for the program, scrolls, selects, copies and searches
//
//   ui.vt(id, &mut st, TF_NO_FRAME | 0) -> Vec<VtEv>    the screen, filling the place it gets
//                                        (natural 480 x 240 DIP; next_size(-1, -1) fills); ids id
//                                        .. id + 6; after it st.take_input() goes to the program
//   st.selected_text() / st.select_all() / st.find_open() / st.scroll_to_end()
//
// Every key goes to the program while the screen has the focus (HB_KEYS): Tab, Esc, Ctrl + letter,
// the function keys.  The app keeps the ones st.app_key names.  The widget itself takes: Shift+PgUp
// / PgDn, Shift+Home / End, Ctrl+Shift+Up / Down (scroll the scrollback; a program on the second
// screen gets them), Ctrl+C with a selection, Ctrl+Shift+C and Ctrl+Insert (copy), Ctrl+Shift+V and
// Shift+Insert (paste; Ctrl+V on Windows and macOS), Ctrl+F (search, not on the second screen).  On
// macOS Command is the library's Ctrl and the Control key makes the control characters; Option types
// characters there (elsewhere Alt + a character sends ESC and the character).
// Mouse: a drag selects, a double click a word, a triple click a line, Shift+click extends;
// Ctrl+click gives VtEv::Open; a right click VtEv::Menu.  A program that asked for the mouse gets
// it instead (Shift keeps it here); on the second screen the wheel gives it arrow keys.
//
// Every visible row is a K_TEXT record, the screen a K_CANVAS id.  A row is drawn by an object of
// its own that is kept while it shows the same, so only changed rows are painted.  Lines and
// blocks (U+2500..259F) are drawn as rectangles that meet at the cells' edges, whatever the font.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use crate::cmd::{Draw, DrawRef, Gfx};
use crate::consts::*;
use crate::keys::*;
use crate::term::{Finds, Pal, fold, luma};
use crate::theme::color_mix;
use crate::vt::*;
use crate::{FontSel, Ui};

const UIT_VT: u32 = 0x7FFE_0042; // timer: the cursor blinks, a held-back frame is due
const UIT_VT_DRAG: u32 = 0x7FFE_0044; // timer: the selection scrolls on, the pointer is beyond the edge
const UIT_VT_BELL: u32 = 0x7FFE_0043; // timer: the bell flash ends
const BELL_MS: u32 = 150;
/// a synchronized update (2026) is shown at the latest after this time
const SYNC_MS: u32 = 150;

/// what ui.vt reports
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum VtEv {
    /// the character grid changed (also at the first layout): columns, rows; tell the program
    /// (Pty::resize)
    Resize(u16, u16),
    /// Ctrl+click: the target of the link there (OSC 8), and the whole line of text with the
    /// clicked byte in it, for an app that finds file names or addresses in it
    Open { link: Option<String>, text: String, at: usize },
    /// a right click, or the menu key: the app shows its menu
    Menu,
}

type Pos = (u64, u32); // line, cell

/// the part of VtState the widget keeps
#[derive(Default)]
pub(crate) struct View {
    /// the widget's id at its last layout
    id: u32,
    /// the first line shown; None: the newest ones
    top: Option<u64>,
    sel: Option<(Pos, Pos)>,
    drag: bool,
    /// a drag goes on by words or lines from this first one
    unit: Option<(Pos, Pos)>,
    double_at: (u32, Pos),
    find_on: bool,
    /// the search bar opened: its box gets the focus
    find_focus: bool,
    find_text: String,
    find_hits: Vec<(Pos, Pos)>,
    find_idx: usize,
    find_key: Option<(String, u64)>,
    rows: Vec<Option<(Rc<RowDraw>, u32)>>,
    vers: u32,
    focused: bool,
    laid: bool,
    /// the button the program heard go down, the last cell it heard of
    btn: Option<u32>,
    at: (i32, i32),
    pan_rem: i32,
    bell_until: u32,
    blink_t0: u32,
    sync_at: Option<u32>,
}

impl View {
    /// another screen, or the scrollback went
    pub(crate) fn reset(&mut self) {
        self.top = None;
        self.sel = None;
        self.drag = false;
        self.find_key = None;
    }

    /// back to the newest lines
    pub(crate) fn follow(&mut self) {
        self.top = None;
        self.pan_rem = 0;
    }

    pub(crate) fn top_line(&self) -> Option<u64> {
        self.top
    }

    /// the lines wrapped anew
    pub(crate) fn rewrapped(&mut self, top: Option<u64>) {
        self.reset();
        self.top = top;
    }

    fn range(&self) -> Option<(Pos, Pos)> {
        let (a, b) = self.sel?;
        let (a, b) = if a <= b { (a, b) } else { (b, a) };
        (a != b).then_some((a, b))
    }
}

impl VtState {
    /// the selected text, "" without a selection; lines that wrapped are one line
    pub fn selected_text(&self) -> String {
        let Some((a, b)) = self.view.range() else { return String::new() };
        let mut s = String::new();
        for l in a.0..=b.0 {
            let Some(row) = self.line(l) else { continue };
            let c0 = if l == a.0 { a.1 as usize } else { 0 }.min(row.cells.len());
            let c1 = if l == b.0 { b.1 as usize } else { row.cells.len() }.clamp(c0, row.cells.len());
            self.cells_text(&row.cells[c0..c1], &mut s);
            if l != b.0 && !self.wraps(l) {
                s.truncate(s.trim_end_matches(' ').len());
                s.push('\n');
            }
        }
        s.truncate(s.trim_end_matches(' ').len());
        s
    }

    /// select everything, the scrollback too
    pub fn select_all(&mut self) {
        let (a, _, b) = self.span();
        self.view.sel = Some(((a, 0), (b, 0)));
    }

    /// open the search bar (the next ui.vt gives it the focus)
    pub fn find_open(&mut self) {
        (self.view.find_on, self.view.find_focus) = (true, true);
    }

    /// back to the newest lines
    pub fn scroll_to_end(&mut self) {
        self.view.follow();
    }

    // the word at a position: letters, digits and what paths and addresses have
    fn word(&self, p: Pos) -> Option<(Pos, Pos)> {
        let row = self.line(p.0)?;
        let class = |c: &Cell| -> u8 {
            let mut s = String::new();
            self.cell_text(*c, &mut s);
            match s.chars().next() {
                None => 3, // the right half of a wide character
                Some(' ') => 0,
                Some(c) if c.is_alphanumeric() || "_-./:@~+%#?&=".contains(c) => 1,
                _ => 2,
            }
        };
        let k = (p.1 as usize).min(row.cells.len().checked_sub(1)?);
        let own = match class(&row.cells[k]) {
            3 => class(&row.cells[k.saturating_sub(1)]),
            c => c,
        };
        let same = |c: &Cell| matches!(class(c), x if x == own || x == 3);
        let a = row.cells[..k].iter().rposition(|c| !same(c)).map_or(0, |i| i + 1);
        let mut b = row.cells[k..].iter().position(|c| !same(c)).map_or(row.cells.len(), |i| k + i);
        // (the full stop or colon behind a word or a path is not part of it)
        while b > k + 1 && matches!(char::from_u32(row.cells[b - 1].ch), Some(':' | '.' | '?')) {
            b -= 1;
        }
        Some(((p.0, a as u32), (p.0, b as u32)))
    }

    // the text of the whole line at a position, the byte there
    fn text_at(&self, p: Pos) -> (String, usize) {
        let (a, b) = self.whole(p.0);
        let (mut s, mut at) = (String::new(), 0);
        for l in a..=b {
            let Some(row) = self.line(l) else { break };
            let k = (p.1 as usize).min(row.cells.len());
            if l == p.0 {
                self.cells_text(&row.cells[..k], &mut s);
                at = s.len();
                self.cells_text(&row.cells[k..], &mut s);
            } else {
                self.cells_text(&row.cells, &mut s);
            }
        }
        (s, at)
    }
}

impl Finds for VtState {
    fn find_state(&mut self) -> (&mut String, usize, usize) {
        (&mut self.view.find_text, self.view.find_idx, self.view.find_hits.len())
    }

    fn find_close(&mut self) {
        self.view.find_on = false;
        self.view.find_hits.clear();
        self.view.find_key = None;
    }

    // the matches (case-insensitive, also over the end of a wrapped row), redone when the text or the output changed
    fn find_update(&mut self) {
        let key = (self.view.find_text.clone(), self.ver);
        if self.view.find_key.as_ref() == Some(&key) {
            return;
        }
        let fresh = self.view.find_key.as_ref().is_none_or(|k| k.0 != key.0);
        let old = self.view.find_hits.get(self.view.find_idx).copied();
        let needle: Vec<char> = key.0.chars().map(fold).collect();
        self.view.find_key = Some(key);
        let mut hits = Vec::new();
        let (a, _, b) = self.span();
        let mut s = String::new();
        // (the first character of each cell; TAIL has none: the cells' places beside them)
        let mut hay: Vec<(char, Pos)> = Vec::new();
        for l in a..b {
            let Some(row) = self.line(l).filter(|_| !needle.is_empty()) else { break };
            let wraps = self.wraps(l);
            // the gap before a wide character that went to the next row is no blank
            let n = if wraps && row.cells.len() == self.cols && row.cells.last().is_some_and(|c| c.ch == 0) { self.cols - 1 } else { row.cells.len() };
            for (i, c) in row.cells[..n].iter().enumerate().filter(|(_, c)| c.ch != TAIL) {
                s.clear();
                self.cell_text(*c, &mut s);
                hay.push((fold(s.chars().next().unwrap_or(' ')), (l, i as u32)));
            }
            let mut k = 0;
            while k + needle.len() <= hay.len() {
                if hay[k..k + needle.len()].iter().zip(&needle).all(|(h, n)| h.0 == *n) {
                    let e = hay.get(k + needle.len()).map_or((l, row.cells.len() as u32), |h| h.1);
                    hits.push((hay[k].1, e));
                    k += needle.len();
                } else {
                    k += 1;
                }
            }
            // the rest is too short for a match here: it may go on in the next row
            hay.truncate(if wraps { hay.len() } else { 0 });
            hay.drain(..k.min(hay.len()));
        }
        // a new text: the newest match; new output: the same match as before
        let last = hits.len().saturating_sub(1);
        self.view.find_idx = old.filter(|_| !fresh).and_then(|o| hits.iter().position(|h| *h == o)).unwrap_or(last);
        self.view.find_hits = hits;
        if fresh {
            self.find_show();
        }
    }

    fn find_step(&mut self, older: bool) {
        let n = self.view.find_hits.len();
        if n > 0 {
            self.view.find_idx = if older { self.view.find_idx + n - 1 } else { self.view.find_idx + 1 } % n;
            self.find_show();
        }
    }
}

impl VtState {
    // the current match scrolls into view
    fn find_show(&mut self) {
        let Some(&((l, _), _)) = self.view.find_hits.get(self.view.find_idx) else { return };
        let (first, end, _) = self.span();
        let top = self.view.top.unwrap_or(end);
        let rows = self.rows as u64;
        if !(top..top + rows).contains(&l) {
            let t = l.saturating_sub(rows / 3).max(first);
            self.view.top = (t < end).then_some(t);
        }
    }
}

// ------------------------------------------------------------------ drawing

/// cells of one look: the first column, how many, colours (bg 0: none), F_* flags
#[derive(Clone, PartialEq)]
struct Run {
    col: i32,
    n: i32,
    fg: u32,
    bg: u32,
    fl: u16,
    /// one character beyond ASCII (its text is drawn alone, at its cell)
    single: bool,
    text: String,
}

/// the fonts of plain, bold, italic, bold italic text and what to do where there is none: bold is
/// drawn twice
#[derive(Clone, Copy, PartialEq)]
struct Faces {
    font: [u32; 4],
    bold_dx: i32,
    size: i32,
    cw: i32,
    lh: i32,
    base: i32,
    per_cell: bool,
}

#[derive(PartialEq)]
struct RowDraw {
    f: Faces,
    runs: Vec<Run>,
}

impl Draw for RowDraw {
    fn draw(&self, g: &mut Gfx, r: [i32; 4]) {
        let f = &self.f;
        for run in self.runs.iter().filter(|run| run.bg != 0) {
            g.dc.set_color(run.bg);
            g.dc.fill(g.sf, r[0] + run.col * f.cw, r[1], run.n * f.cw, f.lh);
        }
        for run in &self.runs {
            let x = r[0] + run.col * f.cw;
            let (y, w) = (r[1], run.n * f.cw);
            g.dc.set_color(run.fg);
            if run.fl & F_HIDE == 0 {
                let c = if run.single { run.text.chars().next().unwrap_or(' ') } else { ' ' };
                if !(('\u{2500}'..='\u{259f}').contains(&c) && box_draw(g, c, [x, y, w, f.lh], run.fg, if run.bg == 0 { None } else { Some(run.bg) })) {
                    let (bold, it) = ((run.fl & F_BOLD != 0) as usize, (run.fl & F_ITALIC != 0) as usize);
                    let font = f.font[bold + it * 2];
                    g.text.set_font(font, f.size);
                    let twice = bold == 1 && font == f.font[it * 2];
                    for p in 0..=twice as i32 {
                        if run.single || !f.per_cell {
                            g.text.draw(&mut *g.dc, &mut *g.sf, x + p * f.bold_dx, y + f.base, run.text.as_bytes());
                        } else {
                            for (i, b) in run.text.bytes().enumerate().filter(|b| b.1 != b' ') {
                                g.text.draw(&mut *g.dc, &mut *g.sf, x + i as i32 * f.cw + p * f.bold_dx, y + f.base, &[b]);
                            }
                        }
                    }
                }
            }
            let t = ((f.size >> 8) / 14).max(1);
            if run.fl & F_UNDER != 0 {
                g.dc.fill(g.sf, x, (y + f.base + 1 + (f.size >> 8) / 12).min(y + f.lh - t), w, t);
            }
            if run.fl & F_STRIKE != 0 {
                g.dc.fill(g.sf, x, y + f.base - (f.size >> 8) * 3 / 10, w, t);
            }
        }
    }
}

// the arms of U+2500..257F: up | right << 2 | down << 4 | left << 6, each 0 none, 1 light, 2 heavy,
// 3 double (from the characters' names); 0: dashes and diagonals, left to the font
const ARMS: [u8; 128] = [
    0x44, 0x88, 0x11, 0x22, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x14, 0x18, 0x24, 0x28,
    0x50, 0x90, 0x60, 0xA0, 0x05, 0x09, 0x06, 0x0A, 0x41, 0x81, 0x42, 0x82, 0x15, 0x19, 0x16, 0x25,
    0x26, 0x1A, 0x29, 0x2A, 0x51, 0x91, 0x52, 0x61, 0x62, 0x92, 0xA1, 0xA2, 0x54, 0x94, 0x58, 0x98,
    0x64, 0xA4, 0x68, 0xA8, 0x45, 0x85, 0x49, 0x89, 0x46, 0x86, 0x4A, 0x8A, 0x55, 0x95, 0x59, 0x99,
    0x56, 0x65, 0x66, 0x96, 0x5A, 0xA5, 0x69, 0x9A, 0xA9, 0xA6, 0x6A, 0xAA, 0x00, 0x00, 0x00, 0x00,
    0xCC, 0x33, 0x1C, 0x34, 0x3C, 0xD0, 0x70, 0xF0, 0x0D, 0x07, 0x0F, 0xC1, 0x43, 0xC3, 0x1D, 0x37,
    0x3F, 0xD1, 0x73, 0xF3, 0xDC, 0x74, 0xFC, 0xCD, 0x47, 0xCF, 0xDD, 0x77, 0xFF, 0x14, 0x50, 0x41,
    0x05, 0x00, 0x00, 0x00, 0x40, 0x01, 0x04, 0x10, 0x80, 0x02, 0x08, 0x20, 0x48, 0x21, 0x84, 0x12,
];

// a line or block character in its cell, up to the edges -> false: not one of these
fn box_draw(g: &mut Gfx, c: char, [x, y, w, h]: [i32; 4], fg: u32, bg: Option<u32>) -> bool {
    let i = c as usize - 0x2500;
    let mut rect = |x0: i32, y0: i32, x1: i32, y1: i32| {
        if x1 > x0 && y1 > y0 {
            g.dc.fill(g.sf, x0, y0, x1 - x0, y1 - y0);
        }
    };
    if i >= 0x80 {
        let (ey, ex) = (|n: i32| y + (h * n + 4) / 8, |n: i32| x + (w * n + 4) / 8);
        let (r, b) = (x + w, y + h);
        match i as i32 - 0x80 {
            0 => rect(x, y, r, ey(4)),
            n @ 1..=8 => rect(x, ey(8 - n), r, b),
            n @ 9..=15 => rect(x, y, ex(16 - n), b),
            16 => rect(ex(4), y, r, b),
            n @ 17..=19 => {
                let Some(bg) = bg else { return false };
                g.dc.set_color(color_mix(bg, fg, (n - 16) * 64));
                g.dc.fill(g.sf, x, y, w, h);
            }
            20 => rect(x, y, r, ey(1)),
            21 => rect(ex(7), y, r, b),
            n => {
                // quadrants: upper left, upper right, lower left, lower right
                let q = [4, 8, 1, 13, 9, 7, 11, 2, 6, 14][(n - 22) as usize];
                for (k, qx, qy) in [(1, 0, 0), (2, 1, 0), (4, 0, 1), (8, 1, 1)] {
                    if q & k != 0 {
                        rect(ex(qx * 4), ey(qy * 4), ex(qx * 4 + 4), ey(qy * 4 + 4));
                    }
                }
            }
        }
        return true;
    }
    let a = ARMS[i];
    if a == 0 {
        return false;
    }
    let arm = |k: u8| (a >> (k * 2) & 3) as i32; // up right down left
    let light = (h / 16).max(1);
    let (cx, cy) = (x + (w - light) / 2, y + (h - light) / 2); // the light line's own px
    let d = light.max((w + 4) / 8) + light / 2; // a double line's two are this far from the middle
    let (up, right, down, left) = (arm(0), arm(1), arm(2), arm(3));
    // an arm along one axis: from the edge to the middle; along = the other arms: straight on,
    // and the two across it (before, after: as the double line's own two lines lie)
    let mut one = |weight: i32, vertical: bool, first: bool, straight: i32, before: i32, after: i32| {
        // (positions along the axis; across it from the middle)
        let (lo, mid, hi) = if vertical { (y, cy, y + h) } else { (x, cx, x + w) };
        let mut line = |off: i32, thick: i32, end: i32| {
            let (p0, p1) = if first { (lo, mid + end + light) } else { (mid - end, hi) };
            let c = if vertical { cx } else { cy } + off;
            if vertical { rect(c, p0, c + thick, p1) } else { rect(p0, c, p1, c + thick) }
        };
        match weight {
            0 => {}
            3 => {
                for (off, near, far) in [(-d, before, after), (d, after, before)] {
                    // this one of the two lines ends at the double line that leaves to its side,
                    // goes around the corner when that leaves to the other side
                    let end = if near == 3 { -d } else if near == 0 && far == 3 { d } else { 0 };
                    line(off, light, end);
                }
            }
            _ => {
                let end = match (before == 3 || after == 3, straight != 0) {
                    (true, false) if before == 3 && after == 3 => -d,
                    (true, false) => d,
                    _ => 0,
                };
                if weight == 2 { line(-light, light * 3, end + light) } else { line(0, light, end) }
            }
        }
    };
    one(up, true, true, down, left, right);
    one(down, true, false, up, left, right);
    one(left, false, true, right, up, down);
    one(right, false, false, left, up, down);
    true
}

// ------------------------------------------------------------------ the widget

const M3: u32 = MOD_SHIFT | MOD_CTRL | MOD_ALT;
/// the key that makes control characters: the Control key (Command is the library's Ctrl on macOS)
const CONTROL: u32 = if cfg!(target_vendor = "apple") { MOD_SUPER } else { MOD_CTRL };

impl Ui {
    /// the screen of a terminal (ui/vt_view.rs): flags 0 or TF_NO_FRAME; the bytes for the program
    /// wait in st.take_input() afterwards
    #[cfg_attr(jfgui_dev, track_caller)]
    pub fn vt(&mut self, id: u32, st: &mut VtState, flags: u32) -> Vec<VtEv> {
        let _src = self.src_scope();
        let mut evs = Vec::new();
        let find_id = id.wrapping_add(3);
        let r = self.place(self.dp(480), self.dp(240));
        let m = self.term_metrics(st.font, st.size_pt);
        let hair = self.hair();
        let sbw = self.style.scrollbar_thickness(self).max(self.dp(10));
        let frame = flags & super::TF_NO_FRAME == 0;
        let pad = self.dp(if frame { 6 } else { 4 });
        let (tx, ty) = (r[0] + pad, r[1] + pad / 2);
        let tw = (r[2] - pad * 2 - sbw).max(m.cw);
        let th = (r[3] - pad).max(m.lh);
        if st.resize((tw / m.cw) as usize, (th / m.lh) as usize) || !st.view.laid {
            st.view.laid = true;
            evs.push(VtEv::Resize(st.cols as u16, st.rows as u16));
        }
        let (cols, rows) = (st.cols, st.rows);
        let pal = self.term_palette();
        st.pal[..16].copy_from_slice(&pal.c);
        (st.pal[16], st.pal[17]) = (pal.fg, pal.bg);
        st.cell = (m.cw, m.lh);

        // ---- focus and keys
        let active_win = self.uiw_cur == self.m.win.active;
        st.view.id = id;
        if core::mem::take(&mut st.view.find_focus) {
            self.focus(find_id);
        }
        let report = st.modes & M_MOUSE != 0 && self.mods & MOD_SHIFT == 0;
        let ctrl = self.mods & MOD_CTRL != 0 && !report;
        let cursor = if ctrl { CUR_HAND } else if report { CUR_ARROW } else { CUR_IBEAM };
        let moves = if ctrl || report && st.modes & M_MOVE != 0 { HB_MOVES } else { 0 };
        let ev = self.hit_rect(id, r[0], r[1], r[2] - sbw, r[3], HB_FOCUS | HB_KEYS | HB_GRAB_V | moves | cursor << HB_CURSOR_SHIFT);
        let on = active_win && self.wp.ctx.focus == id;
        if on != st.view.focused {
            st.view.focused = on;
            st.view.blink_t0 = self.now_ms;
            if st.modes & M_FOCUS != 0 {
                st.input.extend_from_slice(if on { b"\x1b[I" } else { b"\x1b[O" });
            }
            self.ime_term(id, on);
        }
        let on_find = active_win && self.wp.ctx.focus == find_id;
        if on && self.popup_count() == 0 {
            self.vt_keys(st);
        } else if on_find {
            self.vt_find_keys(id, st);
        }

        // ---- the lines shown
        let (first, end, last) = st.span();
        let mut top = st.view.top.map_or(end, |t| t.clamp(first, end));
        self.vt_mouse(st, &mut evs, ev, report, [tx, ty], (m.cw, m.lh), &mut top);
        // a finger rolls the scrollback
        let lh = m.lh.max(1) as i64;
        let (_, pan) = self.pan_take(id);
        if pan != 0 {
            let p = (top - first) as i64 * lh + st.view.pan_rem as i64 + pan as i64;
            let t = (first as i64 + p.div_euclid(lh)).clamp(first as i64, end as i64) as u64;
            st.view.pan_rem = if t >= end || p < 0 { 0 } else { p.rem_euclid(lh) as i32 };
            top = t;
        }
        let hit = self.wp.ctx.hits[self.wp.ctx.hit_cur].len().saturating_sub(1);
        let (pos, max) = ((top - first) as i64 * lh + st.view.pan_rem as i64, (end - first) as i64 * lh);
        self.pan_view(id, hit, super::touch::AX_V, [0, pos.min(i32::MAX as i64) as i32], [0, max.min(i32::MAX as i64) as i32]);
        st.view.top = (top < end).then_some(top);

        // ---- the frame
        let reverse = st.modes & M_REVERSE != 0;
        let paper = if reverse { pal.fg } else { pal.bg };
        if frame {
            let stroke = self.color(if on || on_find { T_ACCENT } else { T_CTRL_STROKE });
            self.cmd_rrect(r[0], r[1], r[2], r[3], self.dp(4), hair, paper, stroke, stroke);
        } else {
            self.draw_color(paper);
            self.draw_rect(r[0], r[1], r[2], r[3]);
        }
        self.clip_push(r[0] + hair, r[1] + hair, r[2] - hair * 2, r[3] - hair * 2);
        self.ltr_begin(tx, cols as i32 * m.cw);
        self.wp.ctx.last_state = if on { SS_FOCUSED as u32 } else { 0 };
        self.sem(K_CANVAS, id, None, st.cur_line() as i32);

        // ---- the rows
        if st.view.find_on {
            st.find_update();
        }
        // a synchronized update: the rows of before until it is complete
        let hold = st.modes & M_SYNC != 0 && st.view.rows.len() == rows && {
            let t0 = *st.view.sync_at.get_or_insert(self.now_ms);
            let left = SYNC_MS.saturating_sub(self.now_ms.wrapping_sub(t0));
            if left > 0 {
                self.timer(UIT_VT, left);
            }
            left > 0
        };
        if !hold {
            if st.modes & M_SYNC == 0 {
                st.view.sync_at = None;
            }
            self.vt_rows(st, &pal, m, top, on, reverse);
        }
        for i in 0..rows {
            let Some(Some((d, ver))) = st.view.rows.get(i) else { continue };
            let y = ty + i as i32 * m.lh;
            if !d.runs.is_empty() {
                let (d, ver): (DrawRef, u32) = (d.clone(), *ver);
                self.cmd_custom(tx, y, cols as i32 * m.cw, m.lh, Some(d), 0, ver);
            }
            let Some(row) = st.line(top + i as u64).filter(|r| !r.cells.is_empty()) else { continue };
            let mut label = String::new();
            st.cells_text(&row.cells, &mut label);
            label.truncate(label.trim_end().len());
            if !label.is_empty() {
                self.wp.ctx.last_rect = [tx, y, cols as i32 * m.cw, m.lh];
                self.sem(K_TEXT, 0, Some(&label), 0);
            }
        }

        // ---- the cursor as a line, an outline without the focus; the input method there
        let (cc, cr) = st.cursor();
        let line = end + cr as u64;
        if line >= top && line < top + rows as u64 && last > 0 {
            let (x, y) = (tx + cc as i32 * m.cw, ty + (line - top) as i32 * m.lh);
            if st.modes & M_CURSOR != 0 {
                if !on {
                    self.draw_color(color_mix(paper, if reverse { pal.bg } else { pal.fg }, 160));
                    self.draw_frame(x, y, m.cw, m.lh, 0, hair);
                } else if st.shape > 2 && self.vt_blink(st) {
                    let t = self.dp(2).max(1);
                    self.draw_color(if reverse { pal.bg } else { pal.fg });
                    if st.shape < 5 {
                        self.draw_rect(x, y + m.lh - t, m.cw, t);
                    } else {
                        self.draw_rect(x, y, t, m.lh);
                    }
                }
            }
            if on {
                self.ime_pos(x, y, m.lh);
                let pe = self.ed_preedit();
                if !pe.text.is_empty() {
                    self.ed_preedit_draw(&pe, x, y, m.lh, y + m.base, (m.font, m.size), pal.fg, pal.bg);
                }
            }
        }
        self.ltr_end();

        // ---- scroll bar, search bar, bell
        if !st.on_alt {
            let mut pos = (top - first).min(i32::MAX as u64) as i32;
            self.next_rect_px(r[0] + r[2] - sbw - hair, r[1] + hair, sbw, r[3] - hair * 2);
            if self.scrollbar(id.wrapping_add(2), &mut pos, (last - first).min(i32::MAX as u64) as i32, rows as i32, true) & EV_ACT != 0 {
                let t = first + pos.max(0) as u64;
                st.view.top = (t < end).then_some(t);
            }
        }
        if st.view.find_on {
            self.term_find_bar(id, st, r, sbw, id);
        }
        if st.bell {
            st.bell = false;
            st.view.bell_until = self.now_ms.wrapping_add(BELL_MS);
            self.timer(UIT_VT_BELL, BELL_MS + 1);
        }
        if (st.view.bell_until.wrapping_sub(self.now_ms) as i32) > 0 && st.view.bell_until != 0 {
            self.draw_color((self.color(T_ACCENT) & 0x00FF_FFFF) | 0x30 << 24);
            self.draw_rect(r[0], r[1], r[2], r[3]);
        }
        self.clip_pop();
        self.wp.ctx.last_rect = r;
        if !evs.is_empty() {
            self.repass();
        }
        evs
    }

    // the cursor is shown now: it blinks like a text box's caret unless the program chose a
    // steady one
    fn vt_blink(&mut self, st: &VtState) -> bool {
        let blink = self.blink_ms;
        if self.headless || blink == 0 || matches!(st.shape, 2 | 4 | 6) {
            return true;
        }
        let t = self.now_ms.wrapping_sub(st.view.blink_t0);
        self.timer(UIT_VT, blink - t % blink);
        (t / blink) & 1 == 0
    }

    // the rows from line top on as runs; a row that looks as before keeps its drawing object
    fn vt_rows(&mut self, st: &mut VtState, pal: &Pal, m: crate::term::Metrics, top: u64, on: bool, reverse: bool) {
        // bold and italic faces of the system's monospace font (an app's own font has none)
        let mut font = [m.font; 4];
        if st.font.is_none() && self.m.term.mono.is_none() && !m.per_cell {
            for (i, f) in font.iter_mut().enumerate().skip(1) {
                let sel = FontSel { weight: if i & 1 != 0 { 700 } else { 400 }, italic: i & 2 != 0, ..FontSel::new("monospace", st.size_pt as f64) };
                *f = self.font_load(&sel).filter(|f| self.text.valid(*f)).unwrap_or(m.font);
            }
            // a face whose cells are wider would not stay in the grid
            let prev = self.text.get_font();
            let want = m.cw * 2560;
            for f in &mut font[1..] {
                self.text.set_font(*f, m.size);
                if (self.text.measure("0000000000") - want).abs() > want / 50 {
                    *f = m.font;
                }
            }
            self.text.set_font(prev.0, prev.1);
        }
        let f = Faces { font, bold_dx: (m.size >> 8) / 16 + 1, size: m.size, cw: m.cw, lh: m.lh, base: m.base, per_cell: m.per_cell };
        let (cc, cr) = st.cursor();
        let (_, end, _) = st.span();
        let block = (on && st.modes & M_CURSOR != 0 && st.shape < 3 && self.vt_blink(st)).then_some((end + cr as u64, cc as usize));
        let sel = st.view.range();
        let mut hits = &st.view.find_hits[..];
        hits = &hits[hits.partition_point(|h| h.1 <= (top, 0))..];
        let cur_hit = st.view.find_hits.get(st.view.find_idx).copied();
        let mut old = core::mem::take(&mut st.view.rows);
        old.resize(st.rows, None);
        for (i, slot) in old.iter_mut().enumerate() {
            let l = top + i as u64;
            let cells: &[Cell] = st.line(l).map_or(&[], |r| &r.cells);
            let mut runs: Vec<Run> = Vec::new();
            // (the cursor may stand behind the last cell)
            let n = cells.len().max(block.filter(|b| b.0 == l).map_or(0, |b| b.1 + 1));
            while hits.first().is_some_and(|h| h.1 <= (l, 0)) {
                hits = &hits[1..];
            }
            for k in 0..n {
                let c = cells.get(k).copied().unwrap_or_default();
                if c.ch == TAIL {
                    continue;
                }
                let w = 1 + cells.get(k + 1).is_some_and(|x| x.ch == TAIL) as i32;
                let (mut fg, mut bg) = look(st, pal, c.a, reverse);
                if sel.is_some_and(|(a, b)| (l, k as u32) >= a && (l, k as u32) < b) {
                    (fg, bg) = (pal.sel_fg, pal.sel);
                } else if let Some(h) = hits.iter().take_while(|h| h.0 .0 <= l).find(|h| h.0 <= (l, k as u32) && (l, k as u32) < h.1) {
                    (fg, bg) = if Some(*h) == cur_hit { (pal.bg, pal.hit_cur) } else { (pal.fg, pal.hit) };
                }
                if block == Some((l, k)) {
                    // the colour of plain text, unless the cell is painted in just that one
                    let (ink, paper) = if reverse { (pal.bg, pal.fg) } else { (pal.fg, pal.bg) };
                    (fg, bg) = if bg != 0 && luma(bg).abs_diff(luma(ink)) < 40 { (ink, paper) } else { (paper, ink) };
                }
                let mut fl = c.a.fl & !(F_INV | F_DIM);
                if c.a.link != 0 {
                    fl |= F_UNDER;
                }
                let plain = c.ch < 0x7F;
                if plain && bg == 0 && c.ch <= 32 && fl & (F_UNDER | F_STRIKE) == 0 {
                    continue; // nothing to paint
                }
                if let Some(r) = runs.last_mut().filter(|r| plain && !r.single && r.fg == fg && r.bg == bg && r.fl == fl && r.col + r.n == k as i32) {
                    r.n += 1;
                    st.cell_text(c, &mut r.text);
                    continue;
                }
                let mut text = String::new();
                st.cell_text(c, &mut text);
                // (a shade mixes with what is behind it)
                if matches!(text.chars().next(), Some('\u{2591}'..='\u{2593}')) && bg == 0 {
                    bg = if reverse { pal.fg } else { pal.bg };
                }
                runs.push(Run { col: k as i32, n: w, fg, bg, fl, single: !plain, text });
            }
            let d = RowDraw { f, runs };
            if slot.as_ref().is_none_or(|s| *s.0 != d) {
                st.view.vers = st.view.vers.wrapping_add(1);
                *slot = Some((Rc::new(d), st.view.vers));
            }
        }
        st.view.rows = old;
    }

    // ---------------------------------------------------------------- keys

    fn vt_copy(&mut self, st: &mut VtState) {
        let s = st.selected_text();
        if !s.is_empty() {
            self.clip_set(CLIP_TEXT, s.as_bytes());
        }
    }

    fn vt_paste(&mut self, st: &mut VtState) {
        if let Some(b) = self.clip_get(CLIP_TEXT) {
            st.paste(&String::from_utf8_lossy(&b));
        }
    }

    // the keys of the search box, before it sees them
    fn vt_find_keys(&mut self, id: u32, st: &mut VtState) {
        let older = self.capture_shortcut(VK_RETURN, 0) || self.capture_shortcut(VK_F3, 0);
        if older || self.capture_shortcut(VK_RETURN, MOD_SHIFT) || self.capture_shortcut(VK_F3, MOD_SHIFT) {
            st.find_update();
            st.find_step(older);
            self.repass();
        }
        if self.capture_shortcut(VK_ESCAPE, 0) {
            st.find_close();
            self.wp.ctx.focus = id;
            self.wp.ctx.focus_visible = false;
            self.repass();
        }
    }

    // every key of this pass, then its text
    fn vt_keys(&mut self, st: &mut VtState) {
        let before = st.input.len();
        let mut alt_text: Vec<u32> = Vec::new();
        loop {
            // (keys of a script's `keys` have no event of their own: the queue has them)
            let (vk, mods, ch) = match self.key_event_take() {
                Some(e) if !e.down => continue,
                Some(e) => (e.vk, e.mods, char::from_u32(e.ch).filter(|c| *c >= ' ')),
                None => match self.key_take() {
                    0 => break,
                    k => (k & 0xFFFF, k >> 16, None),
                },
            };
            let key = vk | (mods & M3) << 16;
            if st.app_key.is_some_and(|f| f(key, st.on_alt)) && self.accel_run(key) {
                continue;
            }
            if self.vt_own_key(st, vk, mods & M3) {
                self.repass();
                continue;
            }
            let ch = ch.or_else(|| us_char(vk, mods & MOD_SHIFT != 0));
            if key_bytes(st, vk, mods, ch) {
                if mods & MOD_ALT != 0 {
                    alt_text.extend(ch.map(|c| c as u32)); // (some systems send its text too)
                }
            } else if mods & (MOD_CTRL | MOD_ALT) != 0 && mods & MOD_ALTGR == 0 {
                self.accel_run(key); // (a chord no terminal has: the app may)
            }
        }
        for c in self.text_take(usize::MAX) {
            if let Some(i) = alt_text.iter().position(|a| *a == c) {
                alt_text.remove(i);
            } else if let Some(c) = char::from_u32(c).filter(|c| !c.is_control()) {
                st.input.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
            }
        }
        if st.input.len() != before {
            st.view.follow();
            st.view.sel = None;
            st.view.blink_t0 = self.now_ms;
            self.repass();
        }
    }

    // a key of the widget itself
    fn vt_own_key(&mut self, st: &mut VtState, vk: u32, m: u32) -> bool {
        const CS: u32 = MOD_CTRL | MOD_SHIFT;
        let sel = st.view.range().is_some();
        let paste_v = cfg!(any(windows, target_vendor = "apple"));
        match (vk, m) {
            (VK_C, CS) | (VK_INSERT, MOD_CTRL) => self.vt_copy(st),
            (VK_C, MOD_CTRL) if sel => {
                self.vt_copy(st);
                st.view.sel = None;
            }
            (0x56, CS) | (VK_INSERT, MOD_SHIFT) => self.vt_paste(st),
            (0x56, MOD_CTRL) if paste_v => self.vt_paste(st),
            (0x46, MOD_CTRL) if !st.on_alt => st.find_open(),
            (VK_ESCAPE, 0) if sel => st.view.sel = None,
            _ if st.on_alt => return false,
            _ => {
                let page = st.rows.max(2) as i64 - 1;
                let d = match (vk, m) {
                    (VK_PRIOR, MOD_SHIFT) => -page,
                    (VK_NEXT, MOD_SHIFT) => page,
                    (VK_HOME, MOD_SHIFT) => i64::MIN / 2,
                    (VK_END, MOD_SHIFT) => i64::MAX / 2,
                    (VK_UP, CS) => -1,
                    (VK_DOWN, CS) => 1,
                    _ => return false,
                };
                let (first, end, _) = st.span();
                let t = (st.view.top.unwrap_or(end) as i64).saturating_add(d).clamp(first as i64, end as i64) as u64;
                st.view.top = (t < end).then_some(t);
            }
        }
        true
    }

    // ---------------------------------------------------------------- the mouse

    #[allow(clippy::too_many_arguments)]
    fn vt_mouse(&mut self, st: &mut VtState, evs: &mut Vec<VtEv>, ev: u32, report: bool, [tx, ty]: [i32; 2], (cw, lh): (i32, i32), top: &mut u64) {
        let (cols, rows) = (st.cols as i32, st.rows as i32);
        let mx = self.rtl_map(self.wp.ctx.mx, tx, cols * cw);
        let (dx, dy) = (mx - tx, self.wp.ctx.my - ty);
        let cell = (dx.div_euclid(cw).clamp(0, cols - 1), dy.div_euclid(lh).clamp(0, rows - 1));
        let hover = ev & EV_HOVER != 0;
        let (pressed, released) = (self.wp.ctx.pressed, self.wp.ctx.released);
        let (first, end, _) = st.span();
        let mods = (self.mods & MOD_SHIFT != 0) as u32 * 4 + (self.mods & MOD_ALT != 0) as u32 * 8 + (self.mods & MOD_CTRL != 0) as u32 * 16;

        // ---- the program's
        const BUTTONS: [(u32, u32); 3] = [(BTN_LEFT, 0), (BTN_MIDDLE, 1), (BTN_RIGHT, 2)];
        if report && hover {
            for (b, code) in BUTTONS {
                if pressed & (1 << b) != 0 {
                    self.wp.ctx.focus = st.view.id;
                    self.wp.ctx.focus_visible = false;
                    st.view.btn = Some(b);
                    st.view.at = cell;
                    mouse_bytes(st, code + mods, cell, true);
                }
            }
        }
        if let Some(b) = st.view.btn {
            let code = BUTTONS.iter().find(|x| x.0 == b).map_or(0, |x| x.1);
            if released & (1 << b) != 0 || self.wp.ctx.mbtn & (1 << b) == 0 {
                st.view.btn = None;
                if st.modes & M_MOUSE != 0 {
                    mouse_bytes(st, code + mods, cell, false);
                }
            } else if cell != st.view.at && st.modes & (M_DRAG | M_MOVE) != 0 {
                st.view.at = cell;
                mouse_bytes(st, code + mods + 32, cell, true);
            }
            return;
        }
        if report && hover && st.modes & M_MOVE != 0 && cell != st.view.at {
            st.view.at = cell;
            mouse_bytes(st, 3 + mods + 32, cell, true);
        }
        let wy = self.wp.ctx.wheel_y;
        if hover && wy != 0 {
            let per = if self.wheel_lines == plat::WHEEL_PAGE { rows.max(1) } else { self.wheel_lines as i32 };
            let arrows = st.on_alt && st.modes & M_ALTSCROLL != 0;
            if report {
                let n = self.wheel_steps(st.view.id, 1);
                for _ in 0..n.abs().min(20) {
                    mouse_bytes(st, if n > 0 { 64 } else { 65 } + mods, cell, true);
                }
                self.wheel_take_y();
            } else if arrows {
                let n = self.wheel_steps(st.view.id, per);
                for _ in 0..n.abs().min(200) {
                    key_bytes(st, if n > 0 { VK_UP } else { VK_DOWN }, 0, None);
                }
                self.wheel_take_y();
            } else if !st.on_alt && if wy > 0 { *top > first } else { *top < end } {
                let n = self.wheel_steps(st.view.id, per);
                *top = (*top as i64 - n as i64).clamp(first as i64, end as i64) as u64;
                self.wheel_take_y();
            }
        }
        if report {
            return;
        }

        // ---- ours: selecting
        if ev & EV_RCLICK != 0 {
            evs.push(VtEv::Menu);
        }
        // the boundary between cells nearest to the pointer, and the cell under it
        let line = (*top as i64 + dy.div_euclid(lh) as i64).clamp(first as i64, end as i64 + rows as i64 - 1) as u64;
        let near = (line, (dx + cw / 2).div_euclid(cw).clamp(0, cols) as u32);
        let under = (line, cell.0 as u32);
        if pressed & (1 << BTN_LEFT) != 0 && hover && self.mods & MOD_CTRL != 0 {
            let (text, at) = st.text_at(under);
            let link = st.line(line).and_then(|r| r.cells.get(under.1 as usize)).and_then(|c| st.link(c.a)).map(String::from);
            evs.push(VtEv::Open { link, text, at });
        } else if pressed & (1 << BTN_LEFT) != 0 && hover {
            let v = &mut st.view;
            let triple = self.now_ms.wrapping_sub(v.double_at.0) <= self.dbl_ms && v.double_at.1 == under && v.double_at.0 != 0;
            v.drag = true;
            v.unit = None;
            if ev & EV_DOUBLE != 0 {
                v.double_at = (self.now_ms.max(1), under);
                let w = st.word(under);
                (st.view.unit, st.view.sel) = (w, w);
            } else if triple {
                v.double_at.0 = 0;
                let (a, b) = st.whole(line);
                let u = Some(((a, 0), (b, cols as u32)));
                (st.view.unit, st.view.sel) = (u, u);
            } else if self.mods & MOD_SHIFT != 0 && v.sel.is_some() {
                v.sel = v.sel.map(|(a, _)| (a, near));
            } else {
                v.sel = Some((near, near));
            }
            self.repass();
        } else if ev & EV_HELD != 0 && st.view.drag {
            // (beyond the edge it scrolls, a line per frame)
            if dy < 0 && *top > first {
                *top -= 1;
                self.timer(UIT_VT_DRAG, 30);
            } else if dy >= rows * lh && *top < end {
                *top += 1;
                self.timer(UIT_VT_DRAG, 30);
            }
            let to = match st.view.unit {
                None => near,
                Some(u) => {
                    // whole words or lines, whichever way it goes
                    let whole = u.0 .1 == 0 && u.1 .1 == cols as u32;
                    let w = if whole { Some(st.whole(line)).map(|(a, b)| ((a, 0), (b, cols as u32))) } else { st.word(under) }.unwrap_or((near, near));
                    st.view.sel = Some((u.0.min(w.0), u.1.max(w.1)));
                    return;
                }
            };
            st.view.sel = st.view.sel.map(|(a, _)| (a, to));
        } else if st.view.drag && ev & EV_HELD == 0 {
            st.view.drag = false;
            if st.view.range().is_none() {
                st.view.sel = None;
            }
        }
    }
}

impl VtState {
    // the number of the cursor's line (the value of the K_CANVAS record)
    fn cur_line(&self) -> u64 {
        self.span().1 + self.cursor().1 as u64
    }
}

// the colours of a cell: text, background (0: the paper's)
fn look(st: &VtState, pal: &Pal, a: Attr, reverse: bool) -> (u32, u32) {
    let col = |c: u32, def: u32| match c >> 24 {
        1 => st.colour(c & 255),
        2 => c & 0xFF_FFFF | 0xFF00_0000,
        _ => def,
    };
    let (ink, paper) = if reverse { (pal.bg, pal.fg) } else { (pal.fg, pal.bg) };
    let mut fg = col(a.fg, ink);
    let mut bg = col(a.bg, 0);
    if a.fg == 0 && bg != 0 && luma(fg).abs_diff(luma(bg)) < 110 {
        fg = paper; // the default text stays readable on a background of its brightness
    }
    if a.fl & F_INV != 0 {
        (fg, bg) = (if bg == 0 { paper } else { bg }, fg);
    }
    if a.fl & F_DIM != 0 {
        fg = color_mix(fg, if bg == 0 { paper } else { bg }, 110);
    }
    (fg, bg)
}

// ------------------------------------------------------------------ bytes for the program

fn mouse_bytes(st: &mut VtState, b: u32, (x, y): (i32, i32), down: bool) {
    let (x, y) = (x + 1, y + 1);
    if st.modes & M_SGR != 0 {
        st.input.extend_from_slice(alloc::format!("\x1b[<{b};{x};{y}{}", if down { 'M' } else { 'm' }).as_bytes());
    } else if x <= 223 && y <= 223 {
        let b = if down { b } else { b & !3 | 3 };
        st.input.extend_from_slice(&[0x1B, b'[', b'M', (b + 32) as u8, (x + 32) as u8, (y + 32) as u8]);
    }
}

// the character of a key on a US keyboard, for keys without one of their own (scripts)
fn us_char(vk: u32, shift: bool) -> Option<char> {
    let c = match vk {
        VK_SPACE => ' ',
        0x30..=0x39 if shift => b")!@#$%^&*("[(vk - 0x30) as usize] as char,
        0x30..=0x39 => (vk as u8) as char,
        0x41..=0x5A => (vk as u8 + if shift { 0 } else { 32 }) as char,
        _ => {
            let i = [VK_OEM_1, VK_OEM_PLUS, VK_OEM_COMMA, VK_OEM_MINUS, VK_OEM_PERIOD, VK_OEM_2, VK_OEM_3, VK_OEM_4, VK_OEM_5, VK_OEM_6, VK_OEM_7].iter().position(|k| *k == vk)?;
            (if shift { b":+<_>?~{|}\"" } else { b";=,-./`[\\]'" })[i] as char
        }
    };
    Some(c)
}

// a key as xterm sends it -> false: its text follows, or it has no meaning here
fn key_bytes(st: &mut VtState, vk: u32, mods: u32, ch: Option<char>) -> bool {
    let (shift, alt, ctrl) = (mods & MOD_SHIFT != 0, mods & MOD_ALT != 0, mods & CONTROL != 0);
    let altgr = mods & MOD_ALTGR != 0;
    let m = 1 + shift as u32 + alt as u32 * 2 + ctrl as u32 * 4;
    let app = st.modes & M_APPCUR != 0;
    let out = &mut st.input;
    let esc = |out: &mut Vec<u8>| {
        if alt {
            out.push(0x1B);
        }
    };
    // ESC [ 1 ; m X, or ESC [ X / ESC O X without modifiers
    let letter = match vk {
        VK_UP => Some(b'A'),
        VK_DOWN => Some(b'B'),
        VK_RIGHT => Some(b'C'),
        VK_LEFT => Some(b'D'),
        VK_HOME => Some(b'H'),
        VK_END => Some(b'F'),
        0x70..=0x73 => Some(b'P' + (vk - 0x70) as u8),
        _ => None,
    };
    if let Some(l) = letter {
        if m > 1 {
            out.extend_from_slice(alloc::format!("\x1b[1;{m}{}", l as char).as_bytes());
        } else {
            out.extend_from_slice(&[0x1B, if app || vk >= 0x70 { b'O' } else { b'[' }, l]);
        }
        return true;
    }
    let num = match vk {
        VK_INSERT => 2,
        VK_DELETE => 3,
        VK_PRIOR => 5,
        VK_NEXT => 6,
        0x74 => 15,          // F5
        0x75..=0x79 => vk - 0x75 + 17, // F6 .. F10
        0x7A | 0x7B => vk - 0x7A + 23, // F11, F12
        _ => 0,
    };
    if num != 0 {
        let s = if m > 1 { alloc::format!("\x1b[{num};{m}~") } else { alloc::format!("\x1b[{num}~") };
        out.extend_from_slice(s.as_bytes());
        return true;
    }
    match vk {
        VK_RETURN => {
            esc(out);
            out.push(13);
        }
        VK_TAB if shift => out.extend_from_slice(b"\x1b[Z"),
        VK_TAB => {
            esc(out);
            out.push(9);
        }
        VK_BACK => {
            esc(out);
            out.push(if ctrl { 8 } else { 127 });
        }
        VK_ESCAPE => {
            esc(out);
            out.push(27);
        }
        _ if altgr => return false,
        _ if ctrl => {
            // the control characters: by the layout's character, letters by their key
            let c = match (vk, ch) {
                (0x41..=0x5A, _) => vk as u8 - 0x40,
                (_, Some(c @ '['..='_')) => c as u8 - 0x40,
                (_, Some(' ' | '@' | '2')) => 0,
                (_, Some('/' | '-' | '7')) => 0x1F,
                (_, Some('6')) => 0x1E,
                (_, Some('3')) => 0x1B,
                (_, Some('4')) => 0x1C,
                (_, Some('5')) => 0x1D,
                (_, Some('8' | '?')) => 0x7F,
                _ => return false,
            };
            esc(out);
            out.push(c);
        }
        // (macOS: Option types characters, @ [ ] | on a German keyboard, as in Apple's Terminal)
        _ if alt && !cfg!(target_vendor = "apple") => {
            let Some(c) = ch else { return false };
            out.push(0x1B);
            out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
        }
        _ => return false,
    }
    true
}

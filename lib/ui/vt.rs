// vt -- the screen of a terminal: what xterm does with the bytes a program writes (ui/vt_view.rs
// shows it as ui.vt; plat::process::Command::spawn_pty runs the program)
//
//   VtState::new(scrollback) -> st   a screen of 80 x 24 until ui.vt lays it out; scrollback =
//                                    lines kept above it
//   st.write(&[u8])                  output of the program: UTF-8 with the control sequences of
//                                    xterm / VT220 (below); pieces may end anywhere
//   st.take_input() -> Vec<u8>       what goes to the program: keys, pasted text, the mouse (ui.vt
//                                    collects them) and the answers to its questions (write does);
//                                    call it after both
//   st.size() -> (cols, rows)        the character grid; ui.vt reports a new one as VtEv::Resize
//   st.set_size(cols, rows)          the same without the widget
//   st.title() / st.text() / st.screen_text() / st.screen_ansi() / st.alt_screen() / st.cursor()
//   st.clear()                       the scrollback goes, the cursor's line moves to the top
//   st.paste(s)                      text as if pasted (bracketed when the program asked for it)
//
// Understood: C0 (BEL BS HT LF VT FF CR SO SI), ESC 7 8 D E H M N O c = > ( ) * + (ASCII, UK and
// the line drawing set), CSI cursor movement (A-H a d e f ` E F s u I Z), erasing and editing (J K
// L M P @ X S T b), scrolling regions (r), tabs (g), modes (h l: 1 5 6 7 25 47 1000 1002 1003 1004
// 1006 1007 1047 1048 1049 2004 2026, ANSI 4 20), SGR with 256 and RGB colours (; and :), DECSCUSR,
// DSR, DA1, DA2, DECRQM, DECRQSS, XTVERSION, XTWINOPS 14 16 18 22 23, DECSTR; OSC 0 1 2 (title), 8
// (links), 4 10 11 12 (questions).  Not: sixel and other pictures, the clipboard (OSC 52: a
// program on the screen neither reads nor writes it), double-width lines, 132 columns, the kitty
// keyboard.  Wide characters take two cells, combining marks join the cell before.
//
// The screen is the last `rows` of its lines, everything above is the scrollback.  Lines are
// numbered from the first one ever (base: the first one kept), so a selection stays on its text
// while output scrolls.  A line knows whether it goes on in the next one (wrap): a new width wraps
// anew, copying and searching see whole lines.  The second screen (1049) has no scrollback.

use alloc::collections::{BTreeMap, VecDeque};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use text::segment;

pub(crate) const F_BOLD: u16 = 1;
pub(crate) const F_DIM: u16 = 2;
pub(crate) const F_ITALIC: u16 = 4;
pub(crate) const F_UNDER: u16 = 8;
pub(crate) const F_INV: u16 = 16;
pub(crate) const F_HIDE: u16 = 32;
pub(crate) const F_STRIKE: u16 = 64;

/// colours: 0 the default, C_IDX | 0..255 of the palette, C_RGB | RRGGBB
pub(crate) const C_IDX: u32 = 1 << 24;
pub(crate) const C_RGB: u32 = 2 << 24;

/// the colours and flags of a cell; link: index + 1 into VtState::links
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) struct Attr {
    pub(crate) fg: u32,
    pub(crate) bg: u32,
    pub(crate) fl: u16,
    pub(crate) link: u16,
}

/// ch: 0 nothing written, a character, TAIL, or CLUSTER + index into VtState::clusters
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) struct Cell {
    pub(crate) ch: u32,
    pub(crate) a: Attr,
}

/// the right half of a wide character
pub(crate) const TAIL: u32 = u32::MAX;
const CLUSTER: u32 = 0x11_0000;
const CLUSTERS_MAX: usize = 65536;
const CLUSTER_LEN: usize = 32; // bytes of one cell's text
const LINKS_MAX: usize = 16384;
const PARAMS: usize = 32;
/// bytes of an OSC or DCS string that are kept (a longer one is skipped)
const STR_MAX: usize = 16384;
/// columns and rows a screen has at most
const SIDE_MAX: usize = 2000;

/// how a line ends: at a line end, or it goes on in the next one (Pad: its last cell stayed empty
/// because a wide character did not fit)
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum Wrap {
    #[default]
    No,
    Full,
    Pad,
}

/// a line of the grid; cells it does not have are empty
#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Row {
    pub(crate) cells: Vec<Cell>,
    wrap: Wrap,
}

impl Row {
    // the last of its cols cells is the gap before a wide character that went to the next line (a program may have
    // written into it since)
    fn pads(&self, cols: usize) -> bool {
        self.wrap == Wrap::Pad && self.cells.len() == cols && self.cells[cols - 1].ch == 0
    }

    fn is_blank(&self) -> bool {
        self.wrap == Wrap::No && self.cells.iter().all(|c| (c.ch == 0 || c.ch == 32) && c.a == Attr::default())
    }

    // the boundary before column c does not cut a wide character: its two halves go
    fn cut(&mut self, c: usize) {
        if c > 0 && self.cells.get(c).is_some_and(|x| x.ch == TAIL) {
            self.cells[c - 1].ch = 0;
            self.cells[c].ch = 0;
        }
    }

    fn grow(&mut self, n: usize) {
        if self.cells.len() < n {
            self.cells.resize(n, Cell::default());
        }
    }

    // cells a..b become empty with this background
    fn erase(&mut self, a: usize, b: usize, blank: Cell) {
        self.cut(a);
        self.cut(b);
        if blank == Cell::default() && b >= self.cells.len() {
            self.cells.truncate(a);
        } else {
            self.grow(b);
            self.cells[a..b].fill(blank);
        }
    }
}

/// the lines of one screen, oldest first
#[derive(Default)]
struct Grid {
    lines: VecDeque<Row>,
    base: u64,
    cap: usize,
}

impl Grid {
    fn new(rows: usize, cap: usize) -> Grid {
        Grid { lines: (0..rows).map(|_| Row::default()).collect(), base: 0, cap }
    }

    fn trim(&mut self, rows: usize) -> Option<Row> {
        let mut last = None;
        while self.lines.len() > self.cap + rows {
            last = self.lines.pop_front();
            self.base += 1;
        }
        last
    }

    // another size: the lines wrap anew when the width changes (reflow), the cursor (row, column,
    // wrap pending) and an old line index stay on their text
    fn resize(&mut self, old: (usize, usize), new: (usize, usize), reflow: bool, cur: &mut (usize, usize, bool), mark: &mut Option<usize>) {
        let ((oc, or), (nc, nr)) = (old, new);
        let mut at = self.lines.len() - or + cur.0;
        // empty lines below the cursor go first (they come back below)
        while self.lines.len() > at + 1 && self.lines.back().is_some_and(Row::is_blank) {
            self.lines.pop_back();
        }
        if nc != oc && reflow {
            let lines = core::mem::take(&mut self.lines);
            let mut out: VecDeque<Row> = VecDeque::with_capacity(lines.len());
            let n = lines.len();
            let mut acc: Vec<Cell> = Vec::new();
            let mut off: Option<usize> = None; // the cursor's cell in acc
            let (cl, cc) = (at, cur.1 + cur.2 as usize);
            let want = mark.take();
            for (i, mut row) in lines.into_iter().enumerate() {
                if want == Some(i) {
                    *mark = Some(out.len() + acc.len() / nc);
                }
                if i == cl {
                    off = Some(acc.len() + cc);
                }
                let wrap = if i + 1 == n { Wrap::No } else { row.wrap };
                if wrap != Wrap::No {
                    row.grow(oc);
                    row.cells.truncate(if row.pads(oc) { oc - 1 } else { oc });
                    acc.append(&mut row.cells);
                    continue;
                }
                if acc.is_empty() && row.cells.len() <= nc {
                    if let Some(o) = off.take() {
                        (at, cur.1) = (out.len(), o);
                    }
                    row.wrap = Wrap::No;
                    out.push_back(row);
                    continue;
                }
                // cells nobody wrote to do not make a line longer: a painted end (erased in a colour)
                // is cut at the new edge, not wrapped
                let end = row.cells.iter().rposition(|c| c.ch != 0 && (c.ch != 32 || c.a != Attr::default())).map_or(0, |i| i + 1);
                let mut paint = row.cells.split_off(end);
                while paint.last().is_some_and(|c| c.a == Attr::default()) {
                    paint.pop();
                }
                acc.append(&mut row.cells);
                let mut a = 0;
                loop {
                    let mut e = (a + nc).min(acc.len());
                    let mut w = Wrap::No;
                    if e < acc.len() {
                        w = Wrap::Full;
                        if acc[e].ch == TAIL && e > a + 1 {
                            e -= 1;
                            w = Wrap::Pad;
                        }
                    }
                    if off.is_some_and(|o| o < e || w == Wrap::No) {
                        (at, cur.1) = (out.len(), off.take().unwrap_or(0) - a);
                    }
                    let mut cells = acc[a..e].to_vec();
                    if w == Wrap::No {
                        cells.append(&mut paint);
                        cells.truncate(nc);
                    }
                    out.push_back(Row { cells, wrap: w });
                    a = e;
                    if w == Wrap::No {
                        break;
                    }
                }
                acc.clear();
            }
            self.lines = out;
            cur.2 = cur.1 >= nc;
            cur.1 = cur.1.min(nc - 1);
        } else if nc != oc {
            for r in &mut self.lines {
                if nc < r.cells.len() {
                    r.cut(nc);
                    r.cells.truncate(nc);
                }
                r.wrap = Wrap::No;
            }
            cur.2 &= cur.1 < nc;
            cur.1 = cur.1.min(nc - 1);
        }
        while self.lines.len() < nr {
            self.lines.push_back(Row::default());
        }
        // the cursor stays on the screen: what is too far below it goes
        while at + nr < self.lines.len() {
            self.lines.pop_back();
        }
        cur.0 = at + nr - self.lines.len();
        self.trim(nr);
    }
}

#[derive(Clone, Copy, PartialEq, Default, Debug)]
struct Cursor {
    row: usize,
    col: usize,
    /// the last column was written: the next character begins a new line
    wrap: bool,
    a: Attr,
    /// G0, G1: 0 ASCII, b'0' the line drawing set, b'A' UK
    sets: [u8; 2],
    g1: bool,
    origin: bool,
}

pub(crate) const M_APPCUR: u32 = 1;
const M_INSERT: u32 = 2;
const M_NEWLINE: u32 = 4;
const M_WRAP: u32 = 8;
pub(crate) const M_CURSOR: u32 = 16;
pub(crate) const M_PASTE: u32 = 32;
pub(crate) const M_FOCUS: u32 = 64;
/// the mouse: presses, also drags, also moves
pub(crate) const M_PRESS: u32 = 128;
pub(crate) const M_DRAG: u32 = 256;
pub(crate) const M_MOVE: u32 = 512;
pub(crate) const M_MOUSE: u32 = M_PRESS | M_DRAG | M_MOVE;
pub(crate) const M_SGR: u32 = 1024;
/// the wheel gives arrow keys on the second screen
pub(crate) const M_ALTSCROLL: u32 = 2048;
pub(crate) const M_SYNC: u32 = 4096;
pub(crate) const M_REVERSE: u32 = 8192;
const M_BLINK: u32 = 16384;
const M_APPPAD: u32 = 32768;
const MODES0: u32 = M_WRAP | M_CURSOR | M_ALTSCROLL | M_BLINK;

#[derive(Clone, Copy, PartialEq)]
enum St {
    Ground,
    Esc,
    /// ESC and an intermediate byte
    EscInt(u8),
    Csi,
    /// a string: OSC, or DCS / SOS / PM / APC; ESC in it is its end or the end of the string
    Osc,
    OscEsc,
    Dcs,
    DcsEsc,
}

/// The screen of a terminal and its scrollback (see the module header): the app keeps one per
/// terminal, writes the program's output into it and shows it with ui.vt.
pub struct VtState {
    pub(crate) cols: usize,
    pub(crate) rows: usize,
    main: Grid,
    alt: Grid,
    pub(crate) on_alt: bool,
    cur: Cursor,
    saved: [Cursor; 2],
    /// the cursor of the first screen while the second is shown
    main_cur: Cursor,
    top: usize,
    bot: usize,
    tabs: Vec<bool>,
    pub(crate) modes: u32,
    /// DECSCUSR: 0 the app's, 1 2 block, 3 4 underline, 5 6 bar (odd: blinking)
    pub(crate) shape: u8,
    clusters: Vec<String>,
    cluster_ix: BTreeMap<String, u32>,
    links: Vec<String>,
    /// address -> its number, index + 1
    link_ix: BTreeMap<String, u16>,
    /// so many new addresses go without a number before the full table is looked through again
    link_miss: u16,
    title: String,
    titles: Vec<String>,
    last: u32,
    /// row and column of the cell written last
    mark: (usize, usize),
    // the parser
    st: St,
    pre: u8,
    int: u8,
    par: [u32; PARAMS],
    npar: usize,
    /// bit i: parameter i came after a colon
    sub: u32,
    buf: Vec<u8>,
    dcs: bool,
    utf: u32,
    utf_need: u8,
    utf_min: u32,
    /// to the program
    pub(crate) input: Vec<u8>,
    pub(crate) bell: bool,
    /// bumps with every write
    pub(crate) ver: u64,
    /// 16 colours, text, background as 0xAARRGGBB and the cell in px (ui.vt), for questions
    pub(crate) pal: [u32; 18],
    pub(crate) cell: (i32, i32),
    pub(crate) view: super::vt_view::View,
    /// the text size in points (default 10)
    pub size_pt: f32,
    /// the font of this screen (a font id), else the consoles' monospace font
    pub font: Option<u32>,
    /// keys that belong to the app: called with VK | MOD_* << 16 and whether the second screen (a
    /// program that draws the whole screen) is shown; true runs the key's command from the app's
    /// table instead of sending it to the program
    pub app_key: Option<fn(u32, bool) -> bool>,
}

/// the cells a character takes: 0 joins the one before
fn width(c: char) -> usize {
    if (' '..='\u{2ff}').contains(&c) {
        return if c == '\u{ad}' { 1 } else { !('\u{7f}'..'\u{a0}').contains(&c) as usize };
    }
    let p = segment::char_props(c);
    // Grapheme_Cluster_Break: Control (zero width space, format characters), Extend, ZWJ, and the
    // Hangul vowels and finals that join their initial
    if p & (1 << 16) != 0 {
        2
    } else if matches!(p & 15, 3 | 4 | 5 | 10 | 11) {
        0
    } else {
        1
    }
}

// the line drawing set (0x5F..0x7E)
const LINES: [char; 32] = [
    ' ', '◆', '▒', '␉', '␌', '␍', '␊', '°', '±', '␤', '␋', '┘', '┐', '┌', '└', '┼', '⎺', '⎻', '─', '⎼', '⎽', '├', '┤', '┴', '┬', '│', '≤', '≥', 'π', '≠', '£', '·',
];

impl VtState {
    /// a screen that keeps `scrollback` lines above it
    pub fn new(scrollback: usize) -> VtState {
        let (cols, rows) = (80, 24);
        VtState {
            cols,
            rows,
            main: Grid::new(rows, scrollback),
            alt: Grid::new(rows, 0),
            on_alt: false,
            cur: Cursor::default(),
            saved: [Cursor::default(); 2],
            main_cur: Cursor::default(),
            top: 0,
            bot: rows - 1,
            tabs: tabs(cols),
            modes: MODES0,
            shape: 0,
            clusters: Vec::new(),
            cluster_ix: BTreeMap::new(),
            links: Vec::new(),
            link_ix: BTreeMap::new(),
            link_miss: 0,
            title: String::new(),
            titles: Vec::new(),
            last: 0,
            mark: (0, 0),
            st: St::Ground,
            pre: 0,
            int: 0,
            par: [0; PARAMS],
            npar: 0,
            sub: 0,
            buf: Vec::new(),
            dcs: false,
            utf: 0,
            utf_need: 0,
            utf_min: 0,
            input: Vec::new(),
            bell: false,
            ver: 0,
            pal: [0xFF00_0000; 18],
            cell: (8, 16),
            view: Default::default(),
            size_pt: 10.0,
            font: None,
            app_key: None,
        }
    }

    // ---------------------------------------------------------------- what the app asks

    /// the bytes for the program (keys, pasted text, the mouse, answers to its questions) since
    /// the last call; the app writes them to the program's terminal (Pty::write)
    pub fn take_input(&mut self) -> Vec<u8> {
        core::mem::take(&mut self.input)
    }

    /// columns, rows
    pub fn size(&self) -> (u16, u16) {
        (self.cols as u16, self.rows as u16)
    }

    /// the window title the program set, "" for none
    pub fn title(&self) -> &str {
        &self.title
    }

    /// the program draws on the second screen (vim, less, top): no scrollback
    pub fn alt_screen(&self) -> bool {
        self.on_alt
    }

    /// the cursor on the screen: column, row (from 0)
    pub fn cursor(&self) -> (u16, u16) {
        (self.cur.col as u16, self.cur.row as u16)
    }

    /// the scrollback and the screen as text, lines that wrapped joined, blanks at line ends and
    /// empty lines at the end left out
    pub fn text(&self) -> String {
        let g = self.grid();
        self.lines_text(g.base, g.base + g.lines.len() as u64)
    }

    /// the text of the screen alone, a line per row
    pub fn screen_text(&self) -> String {
        let g = self.grid();
        let mut s = String::new();
        for r in g.lines.iter().skip(g.lines.len() - self.rows) {
            let a = s.len();
            self.cells_text(&r.cells, &mut s);
            s.truncate(a + s[a..].trim_end_matches(' ').len());
            s.push('\n');
        }
        s
    }

    /// the screen with its colours and attributes as SGR sequences, a line per row (rows without
    /// their empty end).  Another terminal shows the same when the line ends become "\r\n" and the
    /// last one is left out
    pub fn screen_ansi(&self) -> String {
        let g = self.grid();
        let mut s = String::new();
        for r in g.lines.iter().skip(g.lines.len() - self.rows) {
            let n = r.cells.iter().rposition(|c| c.ch > 32 || c.a.bg != 0 || c.a.fl & (F_INV | F_UNDER | F_STRIKE) != 0).map_or(0, |i| i + 1);
            let mut a = Attr::default();
            for c in &r.cells[..n] {
                let look = Attr { link: 0, ..c.a };
                if look != a && c.ch != TAIL {
                    a = look;
                    s.push_str(&format!("\x1b[{}m", sgr_of(a)));
                }
                self.cell_text(*c, &mut s);
            }
            if a != Attr::default() {
                s.push_str("\x1b[0m");
            }
            s.push('\n');
        }
        s
    }

    fn lines_text(&self, a: u64, b: u64) -> String {
        let mut s = String::new();
        for i in a..b {
            let Some(r) = self.line(i) else { break };
            self.cells_text(&r.cells[..r.cells.len() - self.pads(i) as usize], &mut s);
            if r.wrap == Wrap::No {
                s.truncate(s.trim_end_matches(' ').len());
                s.push('\n');
            }
        }
        s.truncate(s.trim_end_matches('\n').len());
        s
    }

    /// drop the scrollback, the cursor's line becomes the first of the screen (the program does
    /// not hear of it: a shell's prompt stays); nothing on the second screen
    pub fn clear(&mut self) {
        if self.on_alt {
            return;
        }
        let g = &mut self.main;
        let at = g.lines.len() - self.rows + self.cur.row;
        g.lines.truncate(at + 1);
        g.lines.drain(..at);
        g.base += at as u64;
        while g.lines.len() < self.rows {
            g.lines.push_back(Row::default());
        }
        self.cur.row = 0;
        self.view.reset();
        self.ver += 1;
    }

    /// text as if it were pasted: line ends as Enter, between the marks of a bracketed paste when
    /// the program asked for them; control characters but Tab are left out
    pub fn paste(&mut self, s: &str) {
        let bracket = self.modes & M_PASTE != 0;
        let mut b = Vec::with_capacity(s.len() + 12);
        if bracket {
            b.extend_from_slice(b"\x1b[200~");
        }
        let mut cr = false;
        for c in s.chars() {
            match c {
                '\n' if cr => {}
                '\n' | '\r' => b.push(b'\r'),
                '\t' => b.push(b'\t'),
                c if (c as u32) < 32 || ('\u{7f}'..'\u{a0}').contains(&c) => {}
                c => b.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
            }
            cr = c == '\r';
        }
        if bracket {
            b.extend_from_slice(b"\x1b[201~");
        }
        self.input.append(&mut b);
        self.view.follow();
    }

    // ---------------------------------------------------------------- for the view

    fn grid(&self) -> &Grid {
        if self.on_alt { &self.alt } else { &self.main }
    }

    fn grid_mut(&mut self) -> &mut Grid {
        if self.on_alt { &mut self.alt } else { &mut self.main }
    }

    /// the numbers of the first line kept, of the screen's first line, and after the last
    pub(crate) fn span(&self) -> (u64, u64, u64) {
        let g = self.grid();
        let end = g.base + g.lines.len() as u64;
        (g.base, end - self.rows as u64, end)
    }

    pub(crate) fn line(&self, i: u64) -> Option<&Row> {
        let g = self.grid();
        i.checked_sub(g.base).and_then(|k| g.lines.get(k as usize))
    }

    /// line i goes on in the next one
    pub(crate) fn wraps(&self, i: u64) -> bool {
        self.line(i).is_some_and(|r| r.wrap != Wrap::No)
    }

    /// the last cell of line i is the gap before a wide character that went to the next one
    pub(crate) fn pads(&self, i: u64) -> bool {
        self.line(i).is_some_and(|r| r.pads(self.cols))
    }

    /// the first and the last line of the whole line that line i is part of
    pub(crate) fn whole(&self, i: u64) -> (u64, u64) {
        let (mut a, mut b) = (i, i);
        while a > 0 && i - a < 500 && self.wraps(a - 1) {
            a -= 1;
        }
        while b - i < 500 && self.wraps(b) {
            b += 1;
        }
        (a, b)
    }

    pub(crate) fn cell_text(&self, c: Cell, s: &mut String) {
        match c.ch {
            0 => s.push(' '),
            TAIL => {}
            c if c >= CLUSTER => s.push_str(self.clusters.get((c - CLUSTER) as usize).map_or(" ", |x| x)),
            c => s.push(char::from_u32(c).unwrap_or(' ')),
        }
    }

    pub(crate) fn cells_text(&self, cells: &[Cell], s: &mut String) {
        for c in cells {
            self.cell_text(*c, s);
        }
    }

    pub(crate) fn link(&self, a: Attr) -> Option<&str> {
        (a.link as usize).checked_sub(1).and_then(|i| self.links.get(i)).map(|s| s.as_str())
    }

    /// a grid of this size (2 x 1 at least) -> whether it changed: the lines wrap anew, the
    /// scrollback fills a higher screen.  ui.vt does it with every layout; an app that writes to a
    /// screen it does not show calls it itself
    pub fn set_size(&mut self, cols: u16, rows: u16) -> bool {
        self.resize(cols as usize, rows as usize)
    }

    pub(crate) fn resize(&mut self, cols: usize, rows: usize) -> bool {
        let new = (cols.clamp(2, SIDE_MAX), rows.clamp(1, SIDE_MAX));
        let old = (self.cols, self.rows);
        if new == old {
            return false;
        }
        let fit = |g: &mut Grid, c: &mut Cursor, reflow: bool, mark: &mut Option<usize>| {
            let mut p = (c.row, c.col, c.wrap);
            g.resize(old, new, reflow, &mut p, mark);
            (c.row, c.col, c.wrap) = p;
        };
        let base = self.main.base;
        let mut mark = self.view.top_line().filter(|_| !self.on_alt).map(|t| t.saturating_sub(base) as usize);
        if self.on_alt {
            fit(&mut self.main, &mut self.main_cur, true, &mut None);
            fit(&mut self.alt, &mut self.cur, false, &mut None);
        } else {
            fit(&mut self.main, &mut self.cur, true, &mut mark);
            self.alt = Grid::new(new.1, 0);
        }
        for c in &mut self.saved {
            (c.row, c.col) = (c.row.min(new.1 - 1), c.col.min(new.0 - 1));
        }
        self.view.rewrapped(mark.map(|m| base + m as u64));
        (self.cols, self.rows) = new;
        (self.top, self.bot) = (0, new.1 - 1);
        self.tabs = tabs(new.0);
        self.ver += 1;
        true
    }

    // ---------------------------------------------------------------- output

    /// output of the program (see the module header)
    pub fn write(&mut self, mut b: &[u8]) {
        if b.is_empty() {
            return;
        }
        self.ver += 1;
        while let Some(&c) = b.first() {
            if self.st == St::Ground && self.utf_need == 0 && (32..127).contains(&c) {
                // plain ASCII in one go
                let n = b.iter().position(|c| !(32..127).contains(c)).unwrap_or(b.len());
                if self.set() == 0 && self.modes & M_INSERT == 0 {
                    self.put_ascii(&b[..n]);
                } else {
                    for &c in &b[..n] {
                        self.put(c as char);
                    }
                }
                b = &b[n..];
                continue;
            }
            self.feed(c);
            b = &b[1..];
        }
    }

    fn set(&self) -> u8 {
        self.cur.sets[self.cur.g1 as usize]
    }

    fn feed(&mut self, b: u8) {
        match self.st {
            St::Osc | St::Dcs => {
                match b {
                    0x1B => self.st = if self.st == St::Osc { St::OscEsc } else { St::DcsEsc },
                    7 if self.st == St::Osc => self.string_end("\x07"),
                    0x18 | 0x1A => self.st = St::Ground,
                    _ if self.buf.len() <= STR_MAX => self.buf.push(b),
                    _ => {}
                }
                return;
            }
            St::OscEsc | St::DcsEsc => {
                self.string_end("\x1b\\");
                if b != b'\\' {
                    self.st = St::Esc; // (another sequence began: the string ends here)
                    self.feed(b);
                }
                return;
            }
            _ => {}
        }
        if b < 32 || b == 127 {
            match b {
                0x1B => {
                    self.utf_cut();
                    self.st = St::Esc;
                }
                0x18 | 0x1A => self.st = St::Ground,
                _ => {
                    self.utf_cut();
                    self.control(b);
                }
            }
            return;
        }
        match self.st {
            St::Ground => self.ground(b),
            St::Esc => self.esc(b),
            St::EscInt(i) => match b {
                0x20..=0x2F => {}
                _ => {
                    self.st = St::Ground;
                    match i {
                        b'(' | b')' => self.cur.sets[(i == b')') as usize] = if matches!(b, b'0' | b'A') { b } else { 0 },
                        b'#' if b == b'8' => self.align(),
                        _ => {}
                    }
                }
            },
            _ => self.csi_byte(b),
        }
    }

    // UTF-8, byte by byte
    fn ground(&mut self, b: u8) {
        if self.utf_need > 0 {
            if b & 0xC0 == 0x80 {
                self.utf = self.utf << 6 | (b & 0x3F) as u32;
                self.utf_need -= 1;
                if self.utf_need == 0 {
                    let c = if self.utf < self.utf_min { None } else { char::from_u32(self.utf) };
                    self.put(c.unwrap_or('\u{FFFD}'));
                }
                return;
            }
            self.utf_cut();
        }
        match b {
            0..=0x7F => self.put(b as char),
            0xC2..=0xDF => (self.utf, self.utf_need, self.utf_min) = ((b & 0x1F) as u32, 1, 0x80),
            0xE0..=0xEF => (self.utf, self.utf_need, self.utf_min) = ((b & 0x0F) as u32, 2, 0x800),
            0xF0..=0xF4 => (self.utf, self.utf_need, self.utf_min) = ((b & 7) as u32, 3, 0x1_0000),
            _ => self.put('\u{FFFD}'),
        }
    }

    fn utf_cut(&mut self) {
        if self.utf_need > 0 {
            self.utf_need = 0;
            self.put('\u{FFFD}');
        }
    }

    fn control(&mut self, b: u8) {
        match b {
            7 => self.bell = true,
            8 => {
                self.cur.col = self.cur.col.saturating_sub(1);
                self.cur.wrap = false;
            }
            9 => self.tab(1),
            10..=12 => {
                self.linefeed();
                if self.modes & M_NEWLINE != 0 {
                    self.cur.col = 0;
                }
            }
            13 => {
                self.cur.col = 0;
                self.cur.wrap = false;
            }
            14 => self.cur.g1 = true,
            15 => self.cur.g1 = false,
            _ => {}
        }
    }

    fn esc(&mut self, b: u8) {
        self.st = St::Ground;
        match b {
            b'[' => {
                self.st = St::Csi;
                (self.pre, self.int, self.npar, self.sub) = (0, 0, 0, 0);
                self.par = [0; PARAMS];
            }
            b']' => {
                self.st = St::Osc;
                self.buf.clear();
            }
            b'P' | b'X' | b'^' | b'_' => {
                self.st = St::Dcs;
                self.dcs = b == b'P';
                self.buf.clear();
            }
            0x20..=0x2F => self.st = St::EscInt(b),
            b'7' => self.saved[self.on_alt as usize] = self.cur,
            b'8' => self.restore(),
            b'D' => self.linefeed(),
            b'E' => {
                self.linefeed();
                self.cur.col = 0;
            }
            b'H' => self.tabs[self.cur.col] = true,
            b'M' => {
                self.cur.wrap = false;
                if self.cur.row == self.top {
                    self.scroll_down(self.top, 1);
                } else {
                    self.cur.row = self.cur.row.saturating_sub(1);
                }
            }
            b'c' => self.reset(),
            b'=' => self.modes |= M_APPPAD,
            b'>' => self.modes &= !M_APPPAD,
            _ => {}
        }
    }

    // DECALN: the screen full of E
    fn align(&mut self) {
        let e = Cell { ch: 'E' as u32, a: Attr::default() };
        for r in 0..self.rows {
            let n = self.cols;
            let row = self.row(r);
            row.cells.clear();
            row.cells.resize(n, e);
            row.wrap = Wrap::No;
        }
        (self.top, self.bot) = (0, self.rows - 1);
        (self.cur.row, self.cur.col, self.cur.wrap) = (0, 0, false);
    }

    fn reset(&mut self) {
        self.screen(false);
        self.soft_reset();
        self.modes = MODES0;
        self.shape = 0;
        self.title.clear();
        self.titles.clear();
        self.tabs = tabs(self.cols);
        self.saved = [Cursor::default(); 2];
        self.cur = Cursor::default();
        self.erase_rows(0, self.rows);
    }

    fn soft_reset(&mut self) {
        self.modes = self.modes & !(M_INSERT | M_APPCUR | M_APPPAD) | M_CURSOR | M_WRAP;
        (self.top, self.bot) = (0, self.rows - 1);
        (self.cur.a, self.cur.sets, self.cur.g1, self.cur.origin) = (Attr::default(), [0; 2], false, false);
        self.saved[self.on_alt as usize] = Cursor::default();
    }

    fn restore(&mut self) {
        self.cur = self.saved[self.on_alt as usize];
        (self.cur.row, self.cur.col) = (self.cur.row.min(self.rows - 1), self.cur.col.min(self.cols - 1));
    }

    // show the second screen, or the first again
    fn screen(&mut self, alt: bool) {
        if alt == self.on_alt {
            return;
        }
        self.on_alt = alt;
        if alt {
            self.main_cur = self.cur;
        } else {
            // (the cursor stays where it is, as xterm's 47 leaves it; its line still exists)
            self.main_cur = Cursor::default();
        }
        self.view.reset();
    }

    // ---------------------------------------------------------------- the grid

    // row r of the screen
    fn row(&mut self, r: usize) -> &mut Row {
        let rows = self.rows;
        let g = self.grid_mut();
        let i = g.lines.len() - rows + r;
        &mut g.lines[i]
    }

    // an empty cell in the current background colour
    fn blank(&self) -> Cell {
        Cell { ch: 0, a: Attr { bg: self.cur.a.bg, ..Attr::default() } }
    }

    fn put_ascii(&mut self, mut s: &[u8]) {
        self.last = s[s.len() - 1] as u32;
        let a = self.cur.a;
        while !s.is_empty() {
            self.wrap_due();
            let (col, cols) = (self.cur.col, self.cols);
            let n = s.len().min(cols - col);
            let row = self.row(self.cur.row);
            row.cut(col);
            row.cut(col + n);
            row.grow(col);
            let over = n.min(row.cells.len() - col);
            for (c, &b) in row.cells[col..col + over].iter_mut().zip(s) {
                *c = Cell { ch: b as u32, a };
            }
            row.cells.extend(s[over..n].iter().map(|&b| Cell { ch: b as u32, a }));
            s = &s[n..];
            self.advance(n);
            if self.modes & M_WRAP == 0 && !s.is_empty() {
                // no wrapping: the last column takes the last character
                let ch = s[s.len() - 1] as u32;
                self.row(self.cur.row).cells[cols - 1] = Cell { ch, a };
                return;
            }
        }
    }

    // the cursor after n cells were written
    fn advance(&mut self, n: usize) {
        self.mark = (self.cur.row, (self.cur.col + n).min(self.cols) - 1);
        self.cur.col += n;
        if self.cur.col >= self.cols {
            self.cur.col = self.cols - 1;
            self.cur.wrap = self.modes & M_WRAP != 0;
        }
    }

    // the last column is full: the next character begins a line, unless wrapping went off meanwhile
    fn wrap_due(&mut self) {
        if core::mem::take(&mut self.cur.wrap) && self.modes & M_WRAP != 0 {
            self.wrap_line(Wrap::Full);
        }
    }

    fn wrap_line(&mut self, w: Wrap) {
        self.row(self.cur.row).wrap = w;
        self.cur.col = 0;
        self.linefeed();
    }

    fn put(&mut self, c: char) {
        let c = match self.set() {
            b'0' if ('\u{5f}'..'\u{7f}').contains(&c) => LINES[c as usize - 0x5F],
            b'A' if c == '#' => '£',
            _ => c,
        };
        let w = width(c);
        if w == 0 {
            self.join(c);
            return;
        }
        self.last = c as u32;
        self.wrap_due();
        if self.cur.col + w > self.cols {
            if self.modes & M_WRAP == 0 {
                return;
            }
            let (col, cols) = (self.cur.col, self.cols);
            self.row(self.cur.row).erase(col, cols, Cell::default());
            self.wrap_line(Wrap::Pad);
        }
        let (col, a, insert, cols) = (self.cur.col, self.cur.a, self.modes & M_INSERT != 0, self.cols);
        let row = self.row(self.cur.row);
        row.cut(col);
        row.grow(col);
        if insert && col < row.cells.len() {
            row.cells.splice(col..col, (0..w).map(|_| Cell::default()));
            row.cut(cols);
            row.cells.truncate(cols);
        }
        row.cut(col + w);
        row.grow(col + w);
        row.cells[col] = Cell { ch: c as u32, a };
        if w == 2 {
            row.cells[col + 1] = Cell { ch: TAIL, a };
        }
        self.advance(w);
    }

    // a combining mark joins the character before the cursor
    fn join(&mut self, c: char) {
        // (without wrapping the cursor stays on the character it wrote in the last column)
        let edge = self.cur.wrap || self.cur.col + 1 == self.cols && self.mark == (self.cur.row, self.cur.col);
        let mut col = if edge { self.cur.col } else if self.cur.col > 0 { self.cur.col - 1 } else { return };
        if c.is_control() || segment::char_props(c) & 15 == 3 {
            return; // (C1 controls, a zero width space, direction marks: nothing to see)
        }
        let r = self.cur.row;
        if self.row(r).cells.get(col).is_some_and(|x| x.ch == TAIL) {
            col -= 1;
        }
        let Some(&cell) = self.row(r).cells.get(col) else { return };
        let mut s = String::new();
        self.cell_text(cell, &mut s);
        if s.len() >= CLUSTER_LEN {
            return;
        }
        s.push(c);
        let i = match self.cluster_ix.get(&s) {
            Some(&i) => i,
            None if self.clusters.len() < CLUSTERS_MAX => {
                let i = self.clusters.len() as u32;
                self.clusters.push(s.clone());
                self.cluster_ix.insert(s, i);
                i
            }
            None => return,
        };
        self.row(r).cells[col].ch = CLUSTER + i;
    }

    fn linefeed(&mut self) {
        self.cur.wrap = false;
        if self.cur.row == self.bot {
            self.scroll_up(self.top, 1);
        } else if self.cur.row + 1 < self.rows {
            self.cur.row += 1;
        }
    }

    // n rows leave at `top`, empty ones come in at the bottom margin; from the first row of the
    // first screen they go to the scrollback
    fn scroll_up(&mut self, top: usize, n: usize) {
        let (rows, bot, cols) = (self.rows, self.bot, self.cols);
        let n = n.min(bot + 1 - top);
        let blank = self.blank();
        let g = self.grid_mut();
        for _ in 0..n {
            let first = g.lines.len() - rows;
            if top == 0 {
                // (the line that falls out of the scrollback lends its memory)
                let mut r = if g.lines.len() >= g.cap + rows { g.lines.pop_front() } else { None };
                g.base += r.is_some() as u64;
                let row = r.get_or_insert_with(Row::default);
                row.cells.clear();
                row.wrap = Wrap::No;
                if blank != Cell::default() {
                    row.cells.resize(cols, blank);
                }
                let at = g.lines.len() + bot + 1 - rows;
                g.lines.insert(at, r.unwrap_or_default());
            } else {
                let Some(mut row) = g.lines.remove(first + top) else { return };
                row.cells.clear();
                row.wrap = Wrap::No;
                if blank != Cell::default() {
                    row.cells.resize(cols, blank);
                }
                g.lines.insert(first + bot, row);
            }
        }
    }

    // n empty rows come in at `top`, those at the bottom margin go
    fn scroll_down(&mut self, top: usize, n: usize) {
        let (rows, bot, cols) = (self.rows, self.bot, self.cols);
        let blank = self.blank();
        let g = self.grid_mut();
        let first = g.lines.len() - rows;
        for _ in 0..n.min(bot + 1 - top) {
            let Some(mut row) = g.lines.remove(first + bot) else { return };
            row.cells.clear();
            row.wrap = Wrap::No;
            if blank != Cell::default() {
                row.cells.resize(cols, blank);
            }
            g.lines.insert(first + top, row);
        }
    }

    fn erase_rows(&mut self, a: usize, b: usize) {
        let (blank, cols) = (self.blank(), self.cols);
        for r in a..b {
            let row = self.row(r);
            row.erase(0, cols, blank);
            row.wrap = Wrap::No;
        }
    }

    fn tab(&mut self, n: usize) {
        for _ in 0..n.min(self.cols) {
            let c = self.cur.col;
            self.cur.col = (c + 1..self.cols).find(|&i| self.tabs[i]).unwrap_or(self.cols - 1);
        }
    }

    // ---------------------------------------------------------------- CSI

    fn csi_byte(&mut self, b: u8) {
        match b {
            b'0'..=b'9' => {
                self.npar = self.npar.max(1);
                if self.npar <= PARAMS {
                    let p = &mut self.par[self.npar - 1];
                    *p = (*p * 10 + (b - b'0') as u32).min(1 << 24);
                }
            }
            b';' | b':' => {
                self.npar = self.npar.max(1) + 1;
                if b == b':' && self.npar <= PARAMS {
                    self.sub |= 1 << (self.npar - 1);
                }
            }
            0x3C..=0x3F => self.pre = b,
            0x20..=0x2F => self.int = b,
            0x40..=0x7E => {
                self.st = St::Ground;
                self.npar = self.npar.min(PARAMS);
                self.csi(b);
            }
            _ => self.st = St::Ground,
        }
    }

    // parameter i as a count: at least 1
    fn n(&self, i: usize) -> usize {
        (self.par[i] as usize).clamp(1, SIDE_MAX * 2)
    }

    // the cursor to a row and column (from 0; origin mode: of the margins)
    fn goto(&mut self, row: usize, col: usize) {
        let (a, b) = if self.cur.origin { (self.top, self.bot) } else { (0, self.rows - 1) };
        self.cur.row = (a + row).min(b);
        self.cur.col = col.min(self.cols - 1);
        self.cur.wrap = false;
    }

    fn up(&mut self, n: usize) {
        let lim = if self.cur.row >= self.top { self.top } else { 0 };
        self.cur.row = self.cur.row.saturating_sub(n).max(lim);
        self.cur.wrap = false;
    }

    fn down(&mut self, n: usize) {
        let lim = if self.cur.row <= self.bot { self.bot } else { self.rows - 1 };
        self.cur.row = (self.cur.row + n).min(lim);
        self.cur.wrap = false;
    }

    fn csi(&mut self, f: u8) {
        let (n, cols) = (self.n(0), self.cols);
        match (self.pre, self.int, f) {
            (0, 0, b'A') => self.up(n),
            (0, 0, b'B' | b'e') => self.down(n),
            (0, 0, b'C' | b'a') => {
                self.cur.col = (self.cur.col + n).min(cols - 1);
                self.cur.wrap = false;
            }
            (0, 0, b'D') => {
                self.cur.col = self.cur.col.saturating_sub(n);
                self.cur.wrap = false;
            }
            (0, 0, b'E') => {
                self.down(n);
                self.cur.col = 0;
            }
            (0, 0, b'F') => {
                self.up(n);
                self.cur.col = 0;
            }
            (0, 0, b'G' | b'`') => {
                self.cur.col = (n - 1).min(cols - 1);
                self.cur.wrap = false;
            }
            (0, 0, b'H' | b'f') => self.goto(n - 1, self.n(1) - 1),
            (0, 0, b'd') => {
                let c = self.cur.col;
                self.goto(n - 1, c);
            }
            (0, 0, b'I') => self.tab(n),
            (0, 0, b'Z') => {
                for _ in 0..n.min(cols) {
                    self.cur.col = (0..self.cur.col).rev().find(|&i| self.tabs[i]).unwrap_or(0);
                }
                self.cur.wrap = false;
            }
            (0 | b'?', 0, b'J') => self.erase_display(self.par[0]),
            (0 | b'?', 0, b'K') => self.erase_line(self.par[0]),
            (0, 0, b'L' | b'M') if (self.top..=self.bot).contains(&self.cur.row) => {
                if f == b'L' {
                    self.scroll_down(self.cur.row, n);
                } else {
                    // (lines deleted in the first row do not go to the scrollback)
                    let row = self.cur.row;
                    self.delete_rows(row, n);
                }
                self.cur.col = 0;
                self.cur.wrap = false;
            }
            (0, 0, b'P') => {
                let (col, blank) = (self.cur.col, self.blank());
                let row = self.row(self.cur.row);
                row.cut(col);
                row.cut(col + n);
                if blank != Cell::default() {
                    row.grow(cols);
                }
                if col < row.cells.len() {
                    let full = row.cells.len();
                    row.cells.drain(col..(col + n).min(full));
                    if blank != Cell::default() {
                        row.cells.resize(cols, blank);
                    }
                }
                row.wrap = Wrap::No;
                self.cur.wrap = false;
            }
            (0, 0, b'@') => {
                let (col, blank) = (self.cur.col, self.blank());
                let row = self.row(self.cur.row);
                row.cut(col);
                if col < row.cells.len() || blank != Cell::default() {
                    row.grow(col);
                    row.cells.splice(col..col, (0..n.min(cols - col)).map(|_| blank));
                    row.cut(cols);
                    row.cells.truncate(cols);
                }
                row.wrap = Wrap::No;
                self.cur.wrap = false;
            }
            (0, 0, b'X') => {
                let (col, blank) = (self.cur.col, self.blank());
                self.row(self.cur.row).erase(col, (col + n).min(cols), blank);
                self.cur.wrap = false;
            }
            (0, 0, b'S') => self.scroll_up(self.top, n),
            (0, 0, b'T') if self.npar <= 1 => self.scroll_down(self.top, n),
            (0, 0, b'b') => {
                if let Some(c) = char::from_u32(self.last).filter(|c| *c >= ' ') {
                    for _ in 0..n.min(cols * self.rows) {
                        self.put(c);
                    }
                }
            }
            (0, 0, b'g') => match self.par[0] {
                0 => self.tabs[self.cur.col] = false,
                3 => self.tabs.fill(false),
                _ => {}
            },
            (0, 0, b'm') => self.sgr(),
            (0, 0, b'r') => {
                let (a, b) = (n - 1, if self.par[1] == 0 { self.rows } else { self.n(1).min(self.rows) });
                if a + 1 < b {
                    (self.top, self.bot) = (a, b - 1);
                    self.goto(0, 0);
                }
            }
            (0, 0, b's') => self.saved[self.on_alt as usize] = self.cur,
            (0, 0, b'u') => self.restore(),
            (0 | b'?', 0, b'h' | b'l') => {
                for i in 0..self.npar {
                    self.mode(self.pre == b'?', self.par[i], f == b'h');
                }
            }
            (p @ (0 | b'?'), b'$', b'p') => {
                let m = self.par[0];
                let v = match self.mode_bit(p == b'?', m) {
                    Some(on) => 2 - on as u32,
                    None => 0,
                };
                self.answer(&format!("\x1b[{}{m};{v}$y", if p == b'?' { "?" } else { "" }));
            }
            (0, b'!', b'p') => self.soft_reset(),
            (0, b' ', b'q') => self.shape = self.par[0].min(6) as u8,
            (0, 0, b'c') if self.par[0] == 0 => self.answer("\x1b[?62;22c"),
            (b'>', 0, b'c') if self.par[0] == 0 => self.answer("\x1b[>0;276;0c"),
            (b'>', 0, b'q') if self.par[0] == 0 => self.answer(concat!("\x1bP>|JFLib(", env!("CARGO_PKG_VERSION"), ")\x1b\\")),
            (p @ (0 | b'?'), 0, b'n') => match self.par[0] {
                5 if p == 0 => self.answer("\x1b[0n"),
                6 => {
                    let r = self.cur.row - if self.cur.origin { self.top.min(self.cur.row) } else { 0 };
                    self.answer(&format!("\x1b[{}{};{}R", if p == 0 { "" } else { "?" }, r + 1, self.cur.col + 1));
                }
                // dark or light
                996 if p != 0 => self.answer(if self.dark() { "\x1b[?997;1n" } else { "\x1b[?997;2n" }),
                _ => {}
            },
            (0, 0, b't') => match self.par[0] {
                14 => self.answer(&format!("\x1b[4;{};{}t", self.rows as i32 * self.cell.1, cols as i32 * self.cell.0)),
                16 => self.answer(&format!("\x1b[6;{};{}t", self.cell.1, self.cell.0)),
                18 => self.answer(&format!("\x1b[8;{};{}t", self.rows, cols)),
                22 if self.titles.len() < 16 => self.titles.push(self.title.clone()),
                23 => {
                    if let Some(t) = self.titles.pop() {
                        self.title = t;
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn dark(&self) -> bool {
        let c = self.pal[17];
        (c >> 16 & 255) * 3 + (c >> 8 & 255) * 6 + (c & 255) < 1280
    }

    // answers beyond this wait for nobody: a program that asks without reading
    fn answer(&mut self, s: &str) {
        if self.input.len() < 65536 {
            self.input.extend_from_slice(s.as_bytes());
        }
    }

    fn delete_rows(&mut self, row: usize, n: usize) {
        let (rows, bot, cols, blank) = (self.rows, self.bot, self.cols, self.blank());
        let g = self.grid_mut();
        let first = g.lines.len() - rows;
        for _ in 0..n.min(bot + 1 - row) {
            let Some(mut r) = g.lines.remove(first + row) else { return };
            r.cells.clear();
            r.wrap = Wrap::No;
            if blank != Cell::default() {
                r.cells.resize(cols, blank);
            }
            g.lines.insert(first + bot, r);
        }
    }

    fn erase_line(&mut self, how: u32) {
        // (behind a full line there is nothing to the right: its last character stays)
        let (col, cols, blank) = (self.cur.col + self.cur.wrap as usize, self.cols, self.blank());
        let row = self.row(self.cur.row);
        match how {
            0 => row.erase(col, cols, blank),
            1 => row.erase(0, (col + 1).min(cols), blank),
            2 => row.erase(0, cols, blank),
            _ => return,
        }
        if how != 1 {
            row.wrap = Wrap::No;
        }
    }

    fn erase_display(&mut self, how: u32) {
        let (r, rows) = (self.cur.row, self.rows);
        match how {
            0 => {
                self.erase_line(0);
                self.erase_rows(r + 1, rows);
            }
            1 => {
                self.erase_rows(0, r);
                self.erase_line(1);
            }
            2 => {
                self.erase_rows(0, rows);
            }
            3 if !self.on_alt => {
                let g = &mut self.main;
                let n = g.lines.len() - rows;
                g.lines.drain(..n);
                g.base += n as u64;
                self.view.reset();
            }
            _ => {}
        }
    }

    // the flag of a mode (DEC private or ANSI)
    fn mode_flag(dec: bool, m: u32) -> u32 {
        match (dec, m) {
            (false, 4) => M_INSERT,
            (false, 20) => M_NEWLINE,
            (true, 1) => M_APPCUR,
            (true, 5) => M_REVERSE,
            (true, 7) => M_WRAP,
            (true, 12) => M_BLINK,
            (true, 25) => M_CURSOR,
            (true, 66) => M_APPPAD,
            (true, 1000) => M_PRESS,
            (true, 1002) => M_DRAG,
            (true, 1003) => M_MOVE,
            (true, 1004) => M_FOCUS,
            (true, 1006) => M_SGR,
            (true, 1007) => M_ALTSCROLL,
            (true, 2004) => M_PASTE,
            (true, 2026) => M_SYNC,
            _ => 0,
        }
    }

    // a mode's state, None: not known
    fn mode_bit(&self, dec: bool, m: u32) -> Option<bool> {
        match (dec, m) {
            (true, 6) => Some(self.cur.origin),
            (true, 47 | 1047 | 1049) => Some(self.on_alt),
            _ => {
                let f = VtState::mode_flag(dec, m);
                (f != 0).then_some(self.modes & f != 0)
            }
        }
    }

    fn mode(&mut self, dec: bool, m: u32, on: bool) {
        match (dec, m) {
            (true, 6) => {
                self.cur.origin = on;
                self.goto(0, 0);
            }
            (true, 47 | 1047) => {
                if !on && m == 1047 && self.on_alt {
                    self.erase_rows(0, self.rows);
                }
                self.screen(on);
            }
            (true, 1048) if on => self.saved[self.on_alt as usize] = self.cur,
            (true, 1048) => self.restore(),
            (true, 1049) if on && !self.on_alt => {
                self.saved[0] = self.cur;
                self.screen(true);
                self.erase_rows(0, self.rows);
            }
            (true, 1049) if !on && self.on_alt => {
                // (main_cur moved with its text when the size changed meanwhile, saved did not)
                let c = self.main_cur;
                self.screen(false);
                self.restore();
                (self.cur.row, self.cur.col, self.cur.wrap) = (c.row, c.col, c.wrap);
            }
            _ => {
                let f = VtState::mode_flag(dec, m);
                if f & M_MOUSE != 0 {
                    self.modes &= !M_MOUSE; // (one of the three at a time)
                }
                self.modes = if on { self.modes | f } else { self.modes & !f };
            }
        }
    }

    fn sgr(&mut self) {
        let n = self.npar.max(1);
        let mut i = 0;
        while i < n {
            let p = self.par[i];
            // the parameters after colons belong to this one
            let mut e = i + 1;
            while e < n && self.sub & 1 << e != 0 {
                e += 1;
            }
            let a = &mut self.cur.a;
            match p {
                0 => *a = Attr { link: a.link, ..Attr::default() },
                1 => a.fl |= F_BOLD,
                2 => a.fl |= F_DIM,
                3 => a.fl |= F_ITALIC,
                4 if e > i + 1 && self.par[i + 1] == 0 => a.fl &= !F_UNDER,
                4 | 21 => a.fl |= F_UNDER,
                7 => a.fl |= F_INV,
                8 => a.fl |= F_HIDE,
                9 => a.fl |= F_STRIKE,
                22 => a.fl &= !(F_BOLD | F_DIM),
                23 => a.fl &= !F_ITALIC,
                24 => a.fl &= !F_UNDER,
                27 => a.fl &= !F_INV,
                28 => a.fl &= !F_HIDE,
                29 => a.fl &= !F_STRIKE,
                30..=37 => a.fg = C_IDX | (p - 30),
                39 => a.fg = 0,
                40..=47 => a.bg = C_IDX | (p - 40),
                49 => a.bg = 0,
                90..=97 => a.fg = C_IDX | (p - 82),
                100..=107 => a.bg = C_IDX | (p - 92),
                38 | 48 | 58 => {
                    // 38;5;n  38;2;r;g;b  38:5:n  38:2:r:g:b  38:2:space:r:g:b
                    let colon = e > i + 1;
                    let v = &self.par[i + 1..if colon { e } else { n }];
                    let (c, used) = match v {
                        [5, x, ..] => (Some(C_IDX | x & 255), 2),
                        [2, _, r, g, b, ..] if colon => (Some(rgb(*r, *g, *b)), 5),
                        [2, r, g, b, ..] => (Some(rgb(*r, *g, *b)), 4),
                        _ => (None, v.len()),
                    };
                    if !colon {
                        e = i + 1 + used;
                    }
                    match (p, c) {
                        (38, Some(c)) => self.cur.a.fg = c,
                        (48, Some(c)) => self.cur.a.bg = c,
                        _ => {}
                    }
                }
                _ => {}
            }
            i = e;
        }
    }

    // ---------------------------------------------------------------- strings

    // an OSC or DCS string ended (end: how, answers end alike)
    fn string_end(&mut self, end: &str) {
        let osc = matches!(self.st, St::Osc | St::OscEsc);
        self.st = St::Ground;
        let b = core::mem::take(&mut self.buf);
        if b.len() > STR_MAX {
            return;
        }
        if osc {
            self.osc(&String::from_utf8_lossy(&b), end);
        } else if self.dcs {
            // DECRQSS: the attributes, the cursor's shape, the margins; XTGETTCAP: nothing
            match b.as_slice() {
                b"$qm" => {
                    let s = sgr_of(self.cur.a);
                    self.answer(&format!("\x1bP1$r{s}m\x1b\\"));
                }
                b"$q q" => self.answer(&format!("\x1bP1$r{} q\x1b\\", self.shape)),
                b"$qr" => self.answer(&format!("\x1bP1$r{};{}r\x1b\\", self.top + 1, self.bot + 1)),
                x if x.starts_with(b"$q") => self.answer("\x1bP0$r\x1b\\"),
                x if x.starts_with(b"+q") => self.answer("\x1bP0+r\x1b\\"),
                _ => {}
            }
        }
        self.buf = b;
        self.buf.clear();
    }

    // the number of a link's address (0: none is free)
    fn link_no(&mut self, uri: &str) -> u16 {
        if let Some(&i) = self.link_ix.get(uri) {
            return i;
        }
        if self.links.len() >= LINKS_MAX {
            // (all of them are on lines that are kept: the next look is worth it only a while later)
            if self.link_miss > 0 {
                self.link_miss -= 1;
                return 0;
            }
            self.link_sweep();
            if self.links.len() >= LINKS_MAX {
                self.link_miss = 4096;
                return 0;
            }
        }
        self.links.push(String::from(uri));
        let i = self.links.len() as u16;
        self.link_ix.insert(String::from(uri), i);
        i
    }

    // the addresses no cell and no cursor names any more go, the others are numbered anew
    fn link_sweep(&mut self) {
        let mut to = vec![0u16; self.links.len() + 1];
        let mut n = 0;
        let mut each = |f: &mut dyn FnMut(&mut u16)| {
            for r in self.main.lines.iter_mut().chain(&mut self.alt.lines) {
                r.cells.iter_mut().for_each(|c| f(&mut c.a.link));
            }
            for c in [&mut self.cur, &mut self.main_cur].into_iter().chain(&mut self.saved) {
                f(&mut c.a.link);
            }
        };
        each(&mut |l| {
            if *l != 0 {
                if to[*l as usize] == 0 {
                    n += 1;
                    to[*l as usize] = n;
                }
                *l = to[*l as usize];
            }
        });
        let old = core::mem::take(&mut self.links);
        self.links = vec![String::new(); n as usize];
        for (s, &i) in old.into_iter().zip(&to[1..]).filter(|x| *x.1 != 0) {
            self.links[i as usize - 1] = s;
        }
        self.link_ix = self.links.iter().cloned().zip(1..).collect();
    }

    fn osc(&mut self, s: &str, end: &str) {
        let (num, rest) = s.split_once(';').unwrap_or((s, ""));
        match num {
            "0" | "2" => self.title = rest.chars().filter(|c| !c.is_control()).take(256).collect(),
            "8" => {
                // 8 ; parameters ; URI
                let uri = rest.split_once(';').map_or("", |x| x.1);
                self.cur.a.link = if uri.is_empty() { 0 } else { self.link_no(uri) };
            }
            "4" => {
                let mut it = rest.split(';');
                while let (Some(i), Some(q)) = (it.next(), it.next()) {
                    if let (Ok(k), "?") = (i.parse::<u32>(), q) {
                        let c = self.colour(k & 255);
                        self.answer_colour(&format!("4;{}", k & 255), c, end);
                    }
                }
            }
            "10" | "11" | "12" if rest == "?" => {
                let c = self.pal[if num == "11" { 17 } else { 16 }];
                self.answer_colour(num, c, end);
            }
            _ => {}
        }
    }

    fn answer_colour(&mut self, what: &str, c: u32, end: &str) {
        let (r, g, b) = (c >> 16 & 255, c >> 8 & 255, c & 255);
        self.answer(&format!("\x1b]{what};rgb:{r:02x}{r:02x}/{g:02x}{g:02x}/{b:02x}{b:02x}{end}"));
    }

    /// colour i of the 256 as 0xFFRRGGBB: the 16 of the theme, xterm's cube and greys
    pub(crate) fn colour(&self, i: u32) -> u32 {
        match i {
            0..=15 => self.pal[i as usize],
            16..=231 => {
                let v = |x: u32| if x == 0 { 0 } else { 55 + x * 40 };
                let i = i - 16;
                0xFF00_0000 | v(i / 36) << 16 | v(i / 6 % 6) << 8 | v(i % 6)
            }
            _ => 0xFF00_0000 | ((8 + (i.min(255) - 232) * 10) * 0x01_0101),
        }
    }
}

fn rgb(r: u32, g: u32, b: u32) -> u32 {
    C_RGB | r.min(255) << 16 | g.min(255) << 8 | b.min(255)
}

fn tabs(cols: usize) -> Vec<bool> {
    let mut t = vec![false; cols];
    t.iter_mut().skip(8).step_by(8).for_each(|x| *x = true);
    t
}

// the parameters of SGR that give these attributes
fn sgr_of(a: Attr) -> String {
    let mut s = String::from("0");
    for (i, c) in [(F_BOLD, 1), (F_DIM, 2), (F_ITALIC, 3), (F_UNDER, 4), (F_INV, 7), (F_HIDE, 8), (F_STRIKE, 9)] {
        if a.fl & i != 0 {
            s.push_str(&format!(";{c}"));
        }
    }
    for (c, base) in [(a.fg, 30), (a.bg, 40)] {
        let v = c & 0xFF_FFFF;
        if c & C_RGB != 0 {
            s.push_str(&format!(";{}:2::{}:{}:{}", base + 8, v >> 16, v >> 8 & 255, v & 255));
        } else if c & C_IDX != 0 {
            s.push_str(&match v {
                0..=7 => format!(";{}", base + v),
                8..=15 => format!(";{}", base + 52 + v),
                _ => format!(";{}:5:{v}", base + 8),
            });
        }
    }
    s
}

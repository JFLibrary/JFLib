// dlg_symbol -- (JD52, RE-14, RK-11) Einfügen › Symbol and Textwerkzeuge › Einfügen › Symbol: a
// special character into the text, at the caret while the text is being edited (the editing goes
// on behind it, as after Feld), else at the end of the text of every selected shape
//
//   SymbolDlg                 the recently used characters (newest first), the dialog's state
//   flyout(app, ui, pid)      SYMBOL's gallery: twenty characters (the recently used first, then
//                             the common ones Visio offers at first), Weitere Symbole …
//   dialog(app, ui)           every pass: the dialog Symbol (Weitere Symbole): the Unicode block
//                             (Bereich), its characters as a grid, the character code (hex), the
//                             recently used ones; Einfügen puts the chosen one in and the dialog
//                             stays open, as Visio's (the next one goes behind it); Schließen ends
//                             it, and the text edited before goes on with the caret behind them
//   owns_widget(id)           (edit_text) a widget of the gallery: the editing goes on while it is
//                             used (the Text register, and with it the gallery, would go)
//
// Where the character goes is cmds_text::target's (the text being edited ends there and comes
// back with the caret behind the character); the text keeps its fields (field::insert_item); one
// undo step "Symbol einfügen" each.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::field;
use diagram_core::{ops, ShapeRef, SheetRef, Text, TextItem};
use ui::i18n::t;
use ui::*;

use crate::commands::SYMBOL;
use crate::Diagrammer;

const ID: u32 = 0x7853_0000;
const ID_GALLERY: u32 = ID + 0x100;
const ID_MORE: u32 = ID + 0x200;
const ID_BLOCK: u32 = ID + 0x300;
const ID_CODE: u32 = ID + 0x301;
const ID_GRID: u32 = ID + 0x400;
const ID_RECENT: u32 = ID + 0x1400;
const ID_SCROLL: u32 = ID + 0x1500;

/// the characters the gallery shows before any was used (the common ones of Visio's list)
const COMMON: [char; 20] = ['€', '£', '¥', '©', '®', '™', '±', '≠', '≤', '≥', '÷', '×', '∞', 'µ', 'α', 'β', 'π', 'Ω', '∑', '☺'];

// i18n
/// the Unicode blocks of the dialog: (label, first, last)
const BLOCKS: [(&str, u32, u32); 15] = [
    ("Lateinisch-1, Ergänzung", 0x00A1, 0x00FF),
    ("Lateinisch, erweitert-A", 0x0100, 0x017F),
    ("Griechisch", 0x0391, 0x03C9),
    ("Kyrillisch", 0x0410, 0x044F),
    ("Allgemeine Interpunktion", 0x2010, 0x205E),
    ("Währungszeichen", 0x20A0, 0x20C0),
    ("Buchstabenähnliche Symbole", 0x2100, 0x214F),
    ("Zahlzeichen", 0x2150, 0x218B),
    ("Pfeile", 0x2190, 0x21FF),
    ("Mathematische Operatoren", 0x2200, 0x22FF),
    ("Technische Zeichen", 0x2300, 0x23FF),
    ("Rahmen und Blöcke", 0x2500, 0x259F),
    ("Geometrische Formen", 0x25A0, 0x25FF),
    ("Verschiedene Symbole", 0x2600, 0x26FF),
    ("Dingbats", 0x2700, 0x27BF),
];

const COLS: usize = 16;
const RECENT_MAX: usize = 20;

/// the recently used characters and the dialog
pub(crate) struct SymbolDlg {
    pub open: Shared<i32>,
    /// newest first
    pub recent: Vec<char>,
    block: i32,
    chosen: char,
    code: String,
    /// where the dialog's characters go (cmds_text::target when it opened): the shapes, the caret
    /// in the first one's text (moving on behind each), whether its editing comes back at the end
    shapes: Vec<ShapeRef>,
    caret: Option<usize>,
    resume: bool,
    /// the dialog is open (its end is seen when the open flag went to 0)
    active: bool,
}

impl Default for SymbolDlg {
    fn default() -> SymbolDlg {
        SymbolDlg {
            open: Shared::new(0),
            recent: Vec::new(),
            block: 0,
            chosen: '€',
            code: String::from("20AC"),
            shapes: Vec::new(),
            caret: None,
            resume: false,
            active: false,
        }
    }
}

/// (edit_text) a widget of the gallery
pub(crate) fn owns_widget(id: u32) -> bool {
    (ID_GALLERY..=ID_MORE).contains(&id)
}

// the twenty the gallery shows: the recently used, then the common ones
fn gallery(d: &SymbolDlg) -> Vec<char> {
    let mut v: Vec<char> = d.recent.clone();
    for c in COMMON {
        if v.len() >= RECENT_MAX {
            break;
        }
        if !v.contains(&c) {
            v.push(c);
        }
    }
    v.truncate(RECENT_MAX);
    v
}

fn code_of(c: char) -> String {
    format!("{:04X}", c as u32)
}

// a button showing a character, its code as the QuickInfo
fn char_button(ui: &mut Ui, id: u32, c: char, checked: bool) -> bool {
    let mut b = [0u8; 4];
    ui.next_size(28, 28);
    ui.next_flags(ST_SUBTLE | ST_COMPACT | if checked { ST_CHECKED } else { 0 });
    let hit = ui.button(id, c.encode_utf8(&mut b)) & EV_ACT != 0;
    ui.tooltip(&format!("U+{}", code_of(c)));
    hit
}

/// SYMBOL's gallery (the ribbon's flyout `pid`): true when it was this one
pub(crate) fn flyout(app: &mut Diagrammer, ui: &mut Ui, pid: u32) -> bool {
    if pid != SYMBOL {
        return false;
    }
    let mut pick = None;
    let mut more = false;
    if ui.flyout_begin(pid, 0) {
        let chars = gallery(&app.txt.symbol);
        for (r, row) in chars.chunks(5).enumerate() {
            ui.box_begin(0, BOX_H, 2);
            for (k, &c) in row.iter().enumerate() {
                if char_button(ui, ID_GALLERY + (r * 5 + k) as u32, c, false) {
                    pick = Some(c);
                }
            }
            ui.box_end();
        }
        ui.menu_sep();
        if ui.menu_item(ID_MORE, t("Weitere Symbole …")) & EV_ACT != 0 {
            more = true;
        }
    }
    ui.flyout_end();
    if let Some(c) = pick {
        ui.popup_close();
        let tg = crate::cmds_text::target(app, ui);
        if put(app, &tg.shapes, tg.caret, c) {
            if let (true, Some(&first), Some(at)) = (tg.resume, tg.shapes.first(), tg.caret) {
                crate::cmds_text::resume(app, first, at + 1);
            }
        }
        ui.repass();
    }
    if more {
        ui.popup_close();
        // the text being edited ends here; it comes back when the dialog closes
        let tg = crate::cmds_text::target(app, ui);
        let d = &mut app.txt.symbol;
        d.shapes = tg.shapes;
        d.caret = tg.caret;
        d.resume = tg.resume;
        d.active = true;
        d.open.set(1);
        ui.repass();
    }
    true
}

/// the dialog Symbol (every pass)
pub(crate) fn dialog(app: &mut Diagrammer, ui: &mut Ui) {
    let open = app.txt.symbol.open.clone();
    if !ui.dialog_begin(ID, t("Symbol"), &open) {
        // closed (Schließen, Esc, the title bar's button): the text edited before goes on
        let d = &mut app.txt.symbol;
        if core::mem::take(&mut d.active) {
            if let (true, Some(&first), Some(at)) = (d.resume, d.shapes.first(), d.caret) {
                crate::cmds_text::resume(app, first, at);
                ui.repass();
            }
        }
        return;
    }
    let mut pick: Option<char> = None;
    let d = &mut app.txt.symbol;
    ui.box_begin(0, BOX_H, 12);
    ui.box_begin(0, BOX_V, 4);
    ui.text(TS_BODY, t("Bereich"));
    let labels: Vec<&str> = BLOCKS.iter().map(|b| t(b.0)).collect();
    ui.next_size(260, 0);
    let before = d.block;
    ui.combobox(ID_BLOCK, &mut d.block, &labels);
    // another block chosen: its first character
    if d.block != before {
        let first = BLOCKS[d.block.clamp(0, BLOCKS.len() as i32 - 1) as usize].1;
        d.chosen = char::from_u32(first).unwrap_or(' ');
        d.code = code_of(d.chosen);
    }
    ui.box_end();
    ui.box_begin(0, BOX_V, 4);
    ui.text(TS_BODY, t("Zeichencode (hex)"));
    ui.next_size(90, 0);
    let typed = d.code.clone();
    ui.textbox(ID_CODE, None, &mut d.code, 8);
    ui.box_end();
    ui.box_end();
    // a code typed: its character chosen, its block shown
    if d.code != typed {
        if let Some(c) = u32::from_str_radix(d.code.trim().trim_start_matches("U+").trim_start_matches("u+"), 16).ok().and_then(char::from_u32) {
            d.chosen = c;
            if let Some(k) = BLOCKS.iter().position(|b| (b.1..=b.2).contains(&(c as u32))) {
                d.block = k as i32;
            }
        }
    }
    // the block's characters, sixteen to a row
    let (_, a, b) = BLOCKS[d.block.clamp(0, BLOCKS.len() as i32 - 1) as usize];
    let chars: Vec<char> = (a..=b).filter_map(char::from_u32).collect();
    ui.next_size(COLS as i32 * 30 + 18, 8 * 30);
    ui.scroll_begin(ID_SCROLL, SC_V | BOX_V);
    for (r, row) in chars.chunks(COLS).enumerate() {
        ui.box_begin(0, BOX_H, 2);
        for (k, &c) in row.iter().enumerate() {
            if char_button(ui, ID_GRID + (r * COLS + k) as u32, c, c == d.chosen) {
                d.chosen = c;
                d.code = code_of(c);
            }
        }
        ui.box_end();
    }
    ui.scroll_end();
    ui.text(TS_BODY, t("Zuletzt verwendete Symbole"));
    ui.box_begin(0, BOX_H, 2);
    let recent = gallery(d);
    for (k, &c) in recent.iter().enumerate() {
        if char_button(ui, ID_RECENT + k as u32, c, false) {
            d.chosen = c;
            d.code = code_of(c);
        }
    }
    ui.box_end();
    let chosen = d.chosen;
    let r = ui.dialog_buttons(Some(t("Einfügen")), None, Some(t("Schließen")));
    ui.dialog_end();
    // (dialog_buttons clears the open flag on any button) Einfügen keeps the dialog, as Visio's
    if r == DLG_PRIMARY {
        pick = Some(chosen);
        app.txt.symbol.open.set(1);
    }
    if r == DLG_CLOSE {
        app.txt.symbol.open.set(0);
        ui.repass();
    }
    if let Some(c) = pick {
        let (shapes, caret) = (app.txt.symbol.shapes.clone(), app.txt.symbol.caret);
        if put(app, &shapes, caret, c) {
            app.txt.symbol.caret = caret.map(|k| k + 1);
        }
        ui.repass();
    }
}

// `c` into the texts of `shapes`: the first one's at `caret` (None: at the end), the others' at
// their end; one undo step; remembered as recently used -> it went in
fn put(app: &mut Diagrammer, shapes: &[ShapeRef], caret: Option<usize>, c: char) -> bool {
    let d = &mut app.txt.symbol;
    d.recent.retain(|&x| x != c);
    d.recent.insert(0, c);
    d.recent.truncate(RECENT_MAX);
    if shapes.is_empty() {
        return false;
    }
    let mut b = [0u8; 4];
    let s = String::from(&*c.encode_utf8(&mut b));
    let Some(o) = app.opened.as_mut() else { return false };
    let r = crate::edit_doc::edit(o, t("Symbol einfügen"), true, |tx, eng| {
        for (k, &sh) in shapes.iter().enumerate() {
            // its own text, else the one its master gives it
            let doc = tx.doc();
            let own = doc.shape(sh).and_then(|x| x.text()).filter(|t| !t.items.is_empty()).cloned();
            let base: Text = own.or_else(|| doc.master_shape_of(sh).and_then(|m| doc.shape(m)).and_then(|x| x.text()).cloned()).unwrap_or_default();
            let at = if k == 0 { caret } else { None };
            let new = field::insert_item(tx.doc(), SheetRef::Shape(sh), &base, at, TextItem::Chars(s.as_str().into()));
            ops::set_text(tx, eng, sh, new)?;
            crate::edit_canvas::follow(tx, eng, sh.owner, &[sh])?;
        }
        Ok(())
    });
    r.is_ok()
}

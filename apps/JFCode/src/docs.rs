// docs -- an open file: its text (CodeDoc), language, line ends, what is on disk; loading and saving
//
//   Doc::load(uid, path) -> Result<Doc, String>    text (UTF-8, with or without a BOM; other bytes as Windows-1252),
//                                                  a picture (Kind::Image), other bytes (Kind::Hex)
//   doc.save() -> bool                             as it was read: the BOM, LF or CRLF
//   doc.refresh()                                  folds, checks and outline after a change

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use ui::i18n::{t, tf};
use ui::*;

use crate::lang::{self, Lang, Sym};
use crate::util;

pub enum Kind {
    Text,
    Image(Rc<gfx::Surface>, ImageViewState),
    Hex(Vec<u8>, HexState),
}

pub struct Doc {
    pub uid: u32,
    /// "" for a new file
    pub path: String,
    pub name: String,
    pub code: CodeDoc,
    pub lang: &'static Lang,
    pub kind: Kind,
    pub crlf: bool,
    pub bom: bool,
    /// the bytes were no UTF-8: shown, not saved back by accident
    pub foreign: bool,
    /// a text of the app itself (a diff): never dirty, never saved
    pub scratch: bool,
    pub outline: Vec<Sym>,
    /// the app's own findings, those of a language server and of the last build
    pub own: Vec<Diag>,
    pub lsp: Vec<Diag>,
    pub build: Vec<Diag>,
    /// the revision show_diags was called at: the editor's marks have followed the edits since
    shown: u64,
    /// the breakpoints: line (from 0), on, condition; they follow the edits through CodeDoc
    pub bps: Vec<(usize, bool, String)>,
    seen: Option<(u64, usize)>,
    /// a large file is looked at again when typing pauses (ui.now())
    pub due: Option<u32>,
    /// what the disk held when it was read or written: (size, FNV of the bytes)
    pub disk: (usize, u64),
    /// the file changed on disk while the text here has changes too
    pub conflict: bool,
    pub gone: bool,
}

/// files the text editor opens at most
const TEXT_MAX: usize = 48 << 20;
/// lines up to which every keystroke checks the whole file
const LARGE: usize = 1500;

pub fn hash(b: &[u8]) -> u64 {
    b.iter().fold(0xCBF2_9CE4_8422_2325, |h, x| (h ^ *x as u64).wrapping_mul(0x100_0000_01B3))
}

/// Windows-1252 (the bytes 0x80 .. 0x9F; the others are Latin-1)
const W1252: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š',
    '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

impl Doc {
    pub fn new(uid: u32, name: &str, text: &str, lang: &'static Lang) -> Doc {
        let mut d = Doc {
            uid,
            path: String::new(),
            name: String::from(name),
            code: CodeDoc::from_text(text),
            lang,
            kind: Kind::Text,
            crlf: false,
            bom: false,
            foreign: false,
            scratch: false,
            outline: Vec::new(),
            own: Vec::new(),
            lsp: Vec::new(),
            build: Vec::new(),
            shown: 0,
            bps: Vec::new(),
            seen: None,
            due: None,
            disk: (0, 0),
            conflict: false,
            gone: false,
        };
        d.guess_indent();
        d
    }

    pub fn load(uid: u32, path: &str) -> Result<Doc, String> {
        let Some(b) = plat::read_file(path) else {
            return Err(tf("{} lässt sich nicht lesen", &[path]));
        };
        let l = Lang::of_path(path);
        let mut d = Doc::new(uid, util::file_name(path), "", l);
        d.path = String::from(path);
        d.disk = (b.len(), hash(&b));
        if matches!(util::ext(path).as_str(), "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp")
            && let Ok(sf) = img_core::io::decode_ex(&b, None, None)
        {
            d.kind = Kind::Image(Rc::new(sf), ImageViewState::default());
            return Ok(d);
        }
        if b.len() > TEXT_MAX || b[..b.len().min(8192)].contains(&0) {
            d.kind = Kind::Hex(b, HexState::default());
            return Ok(d);
        }
        d.set_bytes(&b);
        Ok(d)
    }

    // the text of the file's bytes, a new document
    fn set_bytes(&mut self, b: &[u8]) {
        let (bom, b) = match b.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
            Some(r) => (true, r),
            None => (false, b),
        };
        self.bom = bom;
        let text = match core::str::from_utf8(b) {
            Ok(s) => {
                self.foreign = false;
                String::from(s)
            }
            Err(_) => {
                self.foreign = true;
                b.iter().map(|&c| if (0x80..0xA0).contains(&c) { W1252[c as usize - 0x80] } else { c as char }).collect()
            }
        };
        self.crlf = text.contains("\r\n");
        self.code = CodeDoc::from_text(&if self.crlf { text.replace("\r\n", "\n") } else { text });
        self.seen = None;
        self.guess_indent();
    }

    // tabs or how many blanks the file indents with
    fn guess_indent(&mut self) {
        let (mut tabs, mut two, mut four) = (0, 0, 0);
        for l in self.code.lines().iter().take(2000) {
            let n = l.len() - l.trim_start_matches(' ').len();
            if l.starts_with('\t') {
                tabs += 1;
            } else if n > 0 && n % 4 == 0 {
                four += 1;
            } else if n > 0 && n % 2 == 0 {
                two += 1;
            }
        }
        self.code.use_tabs = tabs > two + four;
        self.code.tab_width = if two * 3 > four { 2 } else { 4 };
    }

    pub fn is_text(&self) -> bool {
        matches!(self.kind, Kind::Text)
    }

    pub fn dirty(&self) -> bool {
        self.is_text() && !self.scratch && self.code.is_dirty()
    }

    /// the text as the file gets it
    pub fn bytes(&self) -> Vec<u8> {
        let text = self.code.text();
        let mut b = Vec::with_capacity(text.len() + 3);
        if self.bom {
            b.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
        }
        if self.crlf { b.extend_from_slice(text.replace('\n', "\r\n").as_bytes()) } else { b.extend_from_slice(text.as_bytes()) }
        b
    }

    pub fn save(&mut self) -> Result<(), String> {
        if !self.is_text() || self.path.is_empty() {
            return Ok(());
        }
        let b = self.bytes();
        if !plat::write_file(&self.path, &b) {
            return Err(tf("{} lässt sich nicht speichern", &[&self.path]));
        }
        self.disk = (b.len(), hash(&b));
        self.code.mark_saved();
        self.foreign = false;
        self.conflict = false;
        self.gone = false;
        Ok(())
    }

    /// the file changed on disk: read it again when nothing is lost, else mark the conflict -> read again
    pub fn sync_disk(&mut self) -> bool {
        if self.path.is_empty() || self.scratch {
            return false;
        }
        let Some(b) = plat::read_file(&self.path) else {
            self.gone = plat::file_exists(&self.path) == 0;
            return false;
        };
        self.gone = false;
        let now = (b.len(), hash(&b));
        if now == self.disk {
            return false;
        }
        if self.dirty() {
            self.conflict = true;
            return false;
        }
        self.reload_bytes(&b);
        true
    }

    /// the disk's version, one undo step
    pub fn reload_bytes(&mut self, b: &[u8]) {
        if let Kind::Image(sf, _) = &mut self.kind {
            // (half written: the next change tries again)
            let Ok(new) = img_core::io::decode_ex(b, None, None) else { return };
            *sf = Rc::new(new);
        }
        self.disk = (b.len(), hash(b));
        self.conflict = false;
        if !self.is_text() {
            if let Kind::Hex(data, _) = &mut self.kind {
                *data = b.to_vec();
            }
            return;
        }
        let mut fresh = Doc::new(0, "", "", self.lang);
        fresh.set_bytes(b);
        (self.bom, self.crlf, self.foreign) = (fresh.bom, fresh.crlf, fresh.foreign);
        self.code.replace_text(&fresh.code.text(), t("Neu geladen"));
        self.code.mark_saved();
        self.seen = None;
    }

    pub fn set_lang(&mut self, l: &'static Lang) {
        self.lang = l;
        self.seen = None;
        self.lsp.clear();
    }

    /// refresh now, in a large file once typing pauses (the marks and folds follow the edits until then)
    pub fn refresh_soon(&mut self, now: u32) -> bool {
        if self.code.line_count() <= LARGE {
            return self.refresh();
        }
        if self.is_text() && self.seen != Some((self.code.revision(), self.code.line_count())) {
            self.due = Some(now.wrapping_add(350));
            self.seen = Some((self.code.revision(), self.code.line_count()));
        }
        false
    }

    /// the pause is over
    pub fn refresh_due(&mut self, now: u32) -> bool {
        if self.due.is_none_or(|d| (now.wrapping_sub(d) as i32) < 0) {
            return false;
        }
        self.seen = None;
        self.refresh()
    }

    /// folds, the app's own checks and the outline after a change -> something changed
    pub fn refresh(&mut self) -> bool {
        if !self.is_text() {
            return false;
        }
        let key = (self.code.revision(), self.code.line_count());
        if self.seen == Some(key) {
            return false;
        }
        self.seen = Some(key);
        self.due = None;
        self.follow();
        if !self.scratch {
            self.own = lang::check(self.lang, &self.code, &self.path);
        }
        self.outline = lang::outline(self.lang, &self.code);
        let f = lang::folds(self.lang, &self.code);
        self.code.set_fold_ranges(&f);
        self.show_diags();
        true
    }

    /// the findings of a server and of the build take the places their marks have in the editor by now; the ones whose
    /// text is gone go
    fn follow(&mut self) {
        if self.shown == self.code.revision() {
            return;
        }
        self.shown = self.code.revision();
        let now = self.code.diagnostics();
        let mut used = alloc::vec![false; now.len()];
        let mut take = |d: &Diag| {
            let i = (0..now.len()).find(|&i| !used[i] && now[i].severity == d.severity && now[i].msg == d.msg)?;
            used[i] = true;
            Some(now[i].clone())
        };
        self.own.iter().for_each(|d| drop(take(d)));
        let lsp: Vec<Option<Diag>> = self.lsp.iter().map(&mut take).collect();
        // one that show_diags left out for a server's goes with that one
        self.build = self
            .build
            .iter()
            .filter_map(|b| match self.lsp.iter().position(|l| Self::same(l, b)) {
                None => take(b),
                Some(i) => lsp[i].as_ref().map(|n| Diag { line: b.line + n.line - self.lsp[i].line, end_line: b.end_line + n.line - self.lsp[i].line, ..b.clone() }),
            })
            .collect();
        self.lsp = lsp.into_iter().flatten().collect();
    }

    // a server says what the build says as well
    fn same(l: &Diag, b: &Diag) -> bool {
        l.line == b.line && l.severity == b.severity
    }

    /// what the language server found
    pub fn set_lsp(&mut self, l: Vec<Diag>) {
        self.follow();
        self.lsp = l;
        self.show_diags();
    }

    /// the findings of every source into the editor
    pub fn show_diags(&mut self) {
        self.shown = self.code.revision();
        let mut v = self.own.clone();
        v.extend(self.lsp.iter().cloned());
        v.extend(self.build.iter().filter(|b| !self.lsp.iter().any(|l| Self::same(l, b))).cloned());
        self.code.set_diagnostics(&v);
    }

    // ---- breakpoints

    /// the breakpoints followed the edits of the document: take their lines back
    pub fn sync_bps(&mut self) {
        let now = self.code.breakpoints();
        if now.len() == self.bps.len() {
            for (b, n) in self.bps.iter_mut().zip(now) {
                b.0 = n.0;
            }
        } else {
            let old = core::mem::take(&mut self.bps);
            self.bps = now.iter().map(|n| old.iter().find(|o| o.0 == n.0).cloned().unwrap_or((n.0, n.1 != BP_DISABLED, String::new()))).collect();
        }
    }

    pub fn show_bps(&mut self) {
        self.bps.sort_by_key(|b| b.0);
        let v: Vec<(usize, u8)> = self.bps.iter().map(|b| (b.0, if !b.1 { BP_DISABLED } else if b.2.is_empty() { BP_ON } else { BP_COND })).collect();
        self.code.set_breakpoints(&v);
    }

    pub fn toggle_bp(&mut self, line: usize) {
        self.sync_bps();
        match self.bps.iter().position(|b| b.0 == line) {
            Some(i) => {
                self.bps.remove(i);
            }
            None => self.bps.push((line, true, String::new())),
        }
        self.show_bps();
    }

    /// "Zeile 3" of a place for messages
    pub fn place(&self, line: usize) -> String {
        format!("{}:{}", self.name, line + 1)
    }
}

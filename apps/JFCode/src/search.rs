// search -- Suchen and Ersetzen over all files of the folder, in slices on the UI thread (the timer goes on with it)

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use ui::i18n::t;
use ui::*;

use crate::docs::Doc;
use crate::util;

pub struct Hit {
    /// line from 0, bytes of the match in it, the line cut around the match
    pub line: usize,
    pub a: usize,
    pub b: usize,
    pub text: String,
}

pub struct FileHits {
    pub path: String,
    pub hits: Vec<Hit>,
    /// it has more matches than the list takes
    pub cut: bool,
}

#[derive(Default)]
pub struct Search {
    pub query: String,
    pub replace: String,
    pub case: i32,
    pub word: i32,
    /// only files whose path contains one of these (", ")
    pub include: String,
    pub show_replace: bool,
    pub found: Vec<FileHits>,
    pub hits: usize,
    /// there are more matches, or files that were not looked at
    pub cut: bool,
    /// the files still to read, from the end
    todo: Vec<String>,
    pub running: bool,
    pub done_files: usize,
    pub total: usize,
    pub tree: TreeState,
    /// what the results belong to
    pub ran: String,
}

/// matches shown at most
const HITS_MAX: usize = 20_000;
const FILE_MAX: usize = 8 << 20;

impl Search {
    pub fn opts(&self) -> u8 {
        (if self.case != 0 { FIND_CASE } else { 0 }) | (if self.word != 0 { FIND_WORD } else { 0 })
    }

    pub fn start(&mut self, files: &[String], root: &str) {
        self.found.clear();
        self.tree = TreeState::default();
        self.hits = 0;
        self.cut = false;
        self.done_files = 0;
        self.ran = self.query.clone();
        let inc: Vec<String> = self.include.split(',').map(|x| x.trim().trim_start_matches("*").to_lowercase()).filter(|x| !x.is_empty()).collect();
        self.todo = files.iter().rev().filter(|f| inc.is_empty() || inc.iter().any(|i| util::rel(root, f).to_lowercase().contains(i.as_str()))).cloned().collect();
        self.total = self.todo.len();
        self.running = !self.query.is_empty();
        if !self.running {
            self.todo.clear();
        }
    }

    pub fn stop(&mut self) {
        self.running = false;
        self.todo.clear();
    }

    /// a slice; open documents are searched as they stand in the editor
    pub fn step(&mut self, docs: &[Doc], ms: u64) -> bool {
        if !self.running {
            return false;
        }
        let end = plat::time_us() + ms * 1000;
        // (ran: the box may hold a new text already)
        let fast = self.ran.is_ascii();
        let low = self.ran.to_ascii_lowercase();
        let first = self.done_files;
        loop {
            // after every file, also the ones that are skipped
            if self.done_files > first && plat::time_us() >= end {
                return true;
            }
            let Some(p) = self.todo.pop() else { break };
            self.done_files += 1;
            let mut hits = if let Some(d) = docs.iter().find(|d| d.path == p && d.is_text()) {
                find(&d.code, &self.ran, self.opts())
            } else {
                let Some(b) = plat::read_file(&p) else { continue };
                if b.len() > FILE_MAX || b[..b.len().min(4096)].contains(&0) {
                    continue;
                }
                // most files have no match: a plain look at the bytes first
                if fast && !contains(&b, low.as_bytes()) {
                    continue;
                }
                let Ok(s) = String::from_utf8(b) else { continue };
                find(&CodeDoc::from_text(&s.replace("\r\n", "\n")), &self.ran, self.opts())
            };
            let cut = hits.len() > HITS_MAX - self.hits;
            hits.truncate(HITS_MAX - self.hits);
            self.cut |= cut;
            if !hits.is_empty() {
                self.hits += hits.len();
                self.tree.expanded.insert(crate::ws::key(&p));
                self.found.push(FileHits { path: p, hits, cut });
            }
            if self.hits >= HITS_MAX {
                self.cut |= !self.todo.is_empty();
                self.todo.clear();
            }
        }
        self.running = false;
        true
    }

    /// every match of the results replaced (of the text they belong to, ran): open documents get an undo step, the others are written -> (files, places)
    pub fn replace_all(&mut self, docs: &mut [Doc]) -> (usize, usize) {
        let (mut nf, mut nh) = (0, 0);
        let (ran, to, opts) = (&self.ran, &self.replace, self.opts());
        // of a file with more matches than the list shows only those it shows
        let all = |f: &FileHits, c: &mut CodeDoc| -> usize {
            if !f.cut {
                return c.replace_all(ran, to, opts);
            }
            let shown: BTreeSet<(usize, usize)> = f.hits.iter().map(|h| (h.line, h.a)).collect();
            let e: Vec<TextEdit> = c.find_all(ran, opts).into_iter().filter(|(a, _)| shown.contains(&(a.line, a.byte))).map(|(a, b)| TextEdit::new(a, b, to)).collect();
            if c.apply_edits(&e, t("Alle ersetzen")) { e.len() } else { 0 }
        };
        for f in &self.found {
            if let Some(d) = docs.iter_mut().find(|d| d.path == f.path && d.is_text()) {
                let n = all(f, &mut d.code);
                nh += n;
                nf += (n > 0) as usize;
                continue;
            }
            let Ok(mut d) = Doc::load(0, &f.path) else { continue };
            if !d.is_text() || d.foreign {
                continue;
            }
            let n = all(f, &mut d.code);
            if n > 0 && d.save().is_ok() {
                nh += n;
                nf += 1;
            }
        }
        self.found.clear();
        self.hits = 0;
        (nf, nh)
    }

    pub fn status(&self) -> String {
        if self.running {
            return i18n::tf("Sucht … {} von {} Dateien", &[&alloc::format!("{}", self.done_files), &alloc::format!("{}", self.total)]);
        }
        if self.ran.is_empty() {
            return String::new();
        }
        if self.hits == 0 {
            return String::from(t("Keine Ergebnisse"));
        }
        let (n, f) = (alloc::format!("{}", self.hits), alloc::format!("{}", self.found.len()));
        if self.cut { i18n::tf("Die ersten {} Ergebnisse in {} Dateien, es gibt mehr", &[&n, &f]) } else { i18n::tf("{} Ergebnisse in {} Dateien", &[&n, &f]) }
    }
}

// ASCII bytes without regard to case
fn contains(h: &[u8], low: &[u8]) -> bool {
    let Some(&f) = low.first() else { return true };
    let up = f.to_ascii_uppercase();
    h.iter().enumerate().any(|(i, c)| (*c == f || *c == up) && h.len() - i >= low.len() && h[i..i + low.len()].eq_ignore_ascii_case(low))
}

fn find(d: &CodeDoc, q: &str, opts: u8) -> Vec<Hit> {
    d.find_all(q, opts)
        .into_iter()
        .take(HITS_MAX + 1)
        .filter(|(a, b)| a.line == b.line)
        .map(|(a, b)| {
            let l = d.line(a.line);
            // from the start of the line, or shortly before a match far to the right
            let mut from = l.len() - l.trim_start().len();
            if a.byte > from + 60 {
                from = a.byte - 40;
                while !l.is_char_boundary(from) {
                    from -= 1;
                }
            }
            Hit { line: a.line, a: a.byte, b: b.byte, text: util::cut(&l[from.min(a.byte)..], 200) }
        })
        .collect()
}

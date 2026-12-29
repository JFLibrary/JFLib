// lsp -- a client of the Language Server Protocol: rust-analyzer, clangd and the servers of lang::LANGS that are
// installed; one server per language and folder
//
//   Servers::sync(docs, root)      open documents to their servers (started when a file of theirs opens), changes after
//                                  a short pause in typing (the whole text), closed ones
//   poll(docs) -> bool             answers and diagnostics
//   complete / hover / signature   the editor asks in the middle of a pass and takes what is there then: the answer is
//                                  waited for WAIT_MS at most, else the words of the document stand in (assist.rs)
//   definition / rename / format / references   asked, the answer comes later as an Answer
//
// Positions of the protocol count UTF-16 units.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use formats::json::Value;
use ui::i18n::t;
use ui::*;

use crate::docs::Doc;
use crate::lang::{Lang, Server};
use crate::proc::Proc;
use crate::rpc::{self, arr, b, n, obj, s, Frames};
use crate::util;

/// ms a pass of the editor waits for an answer
const WAIT_MS: u64 = 180;
/// ms after the last change before the text goes to the server
const PAUSE_MS: u32 = 250;

/// what the app does with a late answer
pub enum Answer {
    /// places: (path, line from 0, byte or UTF-16 column, its line's text is not known yet)
    Goto(Vec<(String, usize, usize)>),
    /// edits per file: (path, [(line, col16, line, col16, text)]), the open files they are for, and whether they belong
    /// to a file that was being saved
    Edits(&'static str, Vec<(String, Vec<Edit>)>, Revs, bool),
    None(&'static str),
}

pub type Edit = (usize, usize, usize, usize, String);
/// what a question for edits was about
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Revs {
    /// (path, uid, CodeDoc::revision) of every file the server had open
    open: Vec<(String, u32, u64)>,
    /// Servers::clock then: a file that was not open must not have changed since
    at: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ask {
    Init,
    Sync,
    Goto,
    Rename,
    /// (the document, while it is saved)
    Format(u32, bool),
}

struct Sent {
    rev: u64,
    version: usize,
    path: String,
}

pub struct Client {
    pub lang: &'static str,
    pub name: &'static str,
    id: &'static str,
    proc: Proc,
    frames: Frames,
    next: usize,
    asked: BTreeMap<usize, Ask>,
    /// the texts the questions for edits were about
    revs: BTreeMap<usize, Revs>,
    /// Servers::clock
    clock: u64,
    /// what came, until Servers::poll takes it (also while a call waited for its answer)
    diags: Vec<(String, Vec<Value>)>,
    answers: Vec<Answer>,
    ready: bool,
    waiting: Vec<Vec<u8>>,
    docs: BTreeMap<u32, Sent>,
    /// answers of the calls that wait
    got: BTreeMap<usize, Value>,
    /// "rust-analyzer: Indexing 45%"
    pub progress: String,
    pub failed: Option<String>,
    /// what the server offers
    can: Value,
    log: String,
}

#[derive(Default)]
pub struct Servers {
    pub clients: Vec<Client>,
    /// languages whose servers are not installed or ended
    pub absent: Vec<&'static str>,
    changed: BTreeMap<u32, (u64, u32)>,
    pub answers: Vec<Answer>,
    pub on: bool,
    /// counts the changes of files while a server owes edits, and which file changed when
    clock: u64,
    touched: BTreeMap<String, u64>,
}

fn pos(d: &CodeDoc, p: TextPos) -> Value {
    obj([("line", n(p.line)), ("character", n(util::utf16_of_byte(d.line(p.line), p.byte)))])
}

/// a position of the protocol in a document
pub fn text_pos(d: &CodeDoc, line: usize, col16: usize) -> TextPos {
    if line >= d.line_count() {
        return d.end();
    }
    TextPos { line, byte: util::byte_of_utf16(d.line(line), col16) }
}

/// languageId: a server may know several (TypeScript, C)
pub fn language_id<'a>(id: &'a str, path: &str) -> &'a str {
    match (id, util::ext(path).as_str()) {
        ("javascript", "ts") => "typescript",
        ("javascript", "tsx") => "typescriptreact",
        ("javascript", "jsx") => "javascriptreact",
        ("cpp", "c") => "c",
        _ => id,
    }
}

fn range(v: &Value) -> Option<(usize, usize, usize, usize)> {
    let g = |p: &str| rpc::num(v, p).map(|x| x.max(0) as usize);
    Some((g("start.line")?, g("start.character")?, g("end.line")?, g("end.character")?))
}

/// the answer to textDocument/completion as the editor's list
fn items(r: &Value, d: &CodeDoc, p: TextPos) -> Option<CompList> {
    let l = r.as_array().unwrap_or_else(|| rpc::list(r, "items"));
    let line = d.line(p.line);
    let (a, _) = util::word_at(line, p.byte);
    let mut v: Vec<(&str, CompItem)> = l
        .iter()
        .take(2000)
        .map(|i| {
            let label = rpc::text(i, "label");
            let ins = [rpc::text(i, "textEdit.newText"), rpc::text(i, "insertText")].into_iter().find(|x| !x.is_empty()).unwrap_or(label);
            // what it replaces may begin before the word ("font-" in CSS) or in it
            let g = i.get("textEdit").and_then(|e| e.get("range").or_else(|| e.get("insert"))).and_then(range).filter(|g| g.0 == p.line);
            let from = g.map_or(a, |g| util::byte_of_utf16(line, g.1).min(p.byte));
            let ins = format!("{}{ins}", line.get(a..from).unwrap_or(""));
            let after = g.filter(|g| g.2 == p.line).map(|g| util::byte_of_utf16(line, g.3).saturating_sub(p.byte));
            let edits = rpc::list(i, "additionalTextEdits")
                .iter()
                .filter_map(|e| {
                    let g = range(e.get("range")?)?;
                    Some(TextEdit::new(text_pos(d, g.0, g.1), text_pos(d, g.2, g.3), rpc::text(e, "newText")))
                })
                .collect();
            let kind = match rpc::num(i, "kind") {
                Some(2) => CI_METHOD,
                Some(3 | 4) => CI_FUNCTION,
                Some(5 | 10) => CI_FIELD,
                Some(6) => CI_VARIABLE,
                Some(9) => CI_MODULE,
                Some(14) => CI_KEYWORD,
                Some(20 | 21) => CI_CONSTANT,
                Some(7 | 8 | 13 | 22 | 25) => CI_VALUE,
                _ => CI_TEXT,
            };
            let word = [rpc::text(i, "filterText"), label].into_iter().find(|x| !x.is_empty()).unwrap_or("");
            // the list filters by the label: a label with "(..)" behind the name keeps the name
            let short = word.split(['(', ' ', '<']).next().unwrap_or(word);
            let item = CompItem {
                label: String::from(if short.is_empty() { label } else { short }),
                detail: String::from(rpc::text(i, "detail")),
                doc: util::cut(&i.get("documentation").map(plain).unwrap_or_default(), 400),
                kind,
                insert: ins,
                back: a.saturating_sub(from),
                after,
                edits,
            };
            (rpc::text(i, "sortText"), item)
        })
        .collect();
    v.sort_by(|x, y| x.0.cmp(y.0));
    (!v.is_empty()).then(|| CompList { start: TextPos { line: p.line, byte: a }, items: v.into_iter().map(|x| x.1).collect() })
}

impl Client {
    fn start(lang: &'static Lang, sv: &'static Server, root: &str) -> Result<Client, String> {
        let proc = Proc::start(sv.program, sv.args, root, &[])?;
        let mut c = Client {
            lang: lang.id,
            name: sv.program,
            id: sv.id,
            proc,
            frames: Frames::default(),
            next: 0,
            asked: BTreeMap::new(),
            revs: BTreeMap::new(),
            clock: 0,
            diags: Vec::new(),
            answers: Vec::new(),
            ready: false,
            waiting: Vec::new(),
            docs: BTreeMap::new(),
            got: BTreeMap::new(),
            progress: String::from(t("startet …")),
            failed: None,
            can: Value::Null,
            log: String::new(),
        };
        let caps = obj([
            (
                "textDocument",
                obj([
                    ("synchronization", obj([("didSave", b(true))])),
                    ("completion", obj([("completionItem", obj([("snippetSupport", b(false)), ("documentationFormat", arr(alloc::vec![s("plaintext")]))]))])),
                    ("hover", obj([("contentFormat", arr(alloc::vec![s("plaintext")]))])),
                    ("signatureHelp", obj([("signatureInformation", obj([("documentationFormat", arr(alloc::vec![s("plaintext")])), ("activeParameterSupport", b(true))]))])),
                    ("publishDiagnostics", obj([("relatedInformation", b(false))])),
                    ("definition", obj([("linkSupport", b(false))])),
                    ("rename", obj([("prepareSupport", b(false))])),
                    ("formatting", obj([])),
                ]),
            ),
            ("window", obj([("workDoneProgress", b(true))])),
            ("workspace", obj([("workspaceFolders", b(true)), ("configuration", b(true))])),
        ]);
        let params = obj([
            ("processId", Value::Null),
            ("clientInfo", obj([("name", s("JFCode")), ("version", s(crate::APP_VERSION))])),
            ("rootUri", s(&util::uri(root))),
            ("workspaceFolders", arr(alloc::vec![obj([("uri", s(&util::uri(root))), ("name", s(util::file_name(root)))])])),
            ("capabilities", caps),
        ]);
        c.next = 1;
        c.asked.insert(1, Ask::Init);
        c.proc.send(&rpc::frame(&obj([("jsonrpc", s("2.0")), ("id", n(1)), ("method", s("initialize")), ("params", params)])));
        Ok(c)
    }

    fn send(&mut self, v: Value) {
        let f = rpc::frame(&v);
        if self.ready { self.proc.send(&f) } else { self.waiting.push(f) }
    }

    fn notify(&mut self, method: &str, params: Value) {
        self.send(obj([("jsonrpc", s("2.0")), ("method", s(method)), ("params", params)]));
    }

    fn request(&mut self, ask: Ask, method: &str, params: Value) -> usize {
        self.next += 1;
        let id = self.next;
        self.asked.insert(id, ask);
        if matches!(ask, Ask::Rename | Ask::Format(..)) {
            self.revs.insert(id, Revs { open: self.docs.iter().map(|(u, x)| (x.path.clone(), *u, x.rev)).collect(), at: self.clock });
        }
        self.send(obj([("jsonrpc", s("2.0")), ("id", n(id)), ("method", s(method)), ("params", params)]));
        id
    }

    fn sync_doc(&mut self, d: &Doc) {
        let uri = util::uri(&d.path);
        let rev = d.code.revision();
        match self.docs.get_mut(&d.uid) {
            Some(x) if x.path == d.path => {
                if x.rev == rev {
                    return;
                }
                x.rev = rev;
                x.version += 1;
                let v = x.version;
                self.notify(
                    "textDocument/didChange",
                    obj([("textDocument", obj([("uri", s(&uri)), ("version", n(v))])), ("contentChanges", arr(alloc::vec![obj([("text", s(&d.code.text()))])]))]),
                );
            }
            _ => {
                // (Speichern unter: the old name first)
                self.close_doc(d.uid);
                self.docs.insert(d.uid, Sent { rev, version: 1, path: d.path.clone() });
                let id = language_id(self.id, &d.path);
                self.notify("textDocument/didOpen", obj([("textDocument", obj([("uri", s(&uri)), ("languageId", s(id)), ("version", n(1)), ("text", s(&d.code.text()))]))]));
            }
        }
    }

    fn close_doc(&mut self, uid: u32) {
        if let Some(x) = self.docs.remove(&uid) {
            self.notify("textDocument/didClose", obj([("textDocument", obj([("uri", s(&util::uri(&x.path)))]))]));
        }
    }

    fn has(&self, cap: &str) -> bool {
        self.ready && self.can.get(cap).is_some_and(|v| !matches!(v, Value::Null | Value::Bool(false)))
    }

    /// ask and wait a moment for the answer
    fn call(&mut self, method: &str, params: Value) -> Option<Value> {
        let id = self.request(Ask::Sync, method, params);
        let end = plat::time_us() + WAIT_MS * 1000;
        loop {
            self.pump();
            if let Some(v) = self.got.remove(&id) {
                return Some(v);
            }
            if self.failed.is_some() || plat::time_us() > end {
                self.asked.remove(&id);
                self.notify("$/cancelRequest", obj([("id", n(id))]));
                return None;
            }
            plat::sleep_ms(1);
        }
    }

    /// what the server wrote: diagnostics (path, ..) and late answers, kept for Servers::poll
    fn pump(&mut self) -> bool {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let any = self.proc.poll(&mut out, &mut err);
        if !err.is_empty() {
            self.log.push_str(&String::from_utf8_lossy(&err));
            if self.log.len() > 8192 {
                let cut = (self.log.len() - 4096..self.log.len()).find(|i| self.log.is_char_boundary(*i)).unwrap_or(0);
                self.log.drain(..cut);
            }
        }
        for m in self.frames.feed(&out) {
            self.message(m);
        }
        if let Some(c) = self.proc.done()
            && self.failed.is_none()
        {
            let why = self.log.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("");
            self.failed = Some(format!("{} ({}) {}", t("beendet"), c, util::cut(why, 160)));
        }
        any
    }

    fn message(&mut self, m: Value) {
        let method = rpc::text(&m, "method");
        if !method.is_empty() {
            if let Some(id) = m.get("id") {
                // questions of the server: no settings of its own, everything else is fine
                let r = if method == "workspace/configuration" { arr(rpc::list(&m, "params.items").iter().map(|_| Value::Null).collect()) } else { Value::Null };
                let f = rpc::frame(&obj([("jsonrpc", s("2.0")), ("id", id.clone()), ("result", r)]));
                self.proc.send(&f);
                return;
            }
            match method {
                "textDocument/publishDiagnostics" => self.diags.push((util::path_of_uri(rpc::text(&m, "params.uri")), rpc::list(&m, "params.diagnostics").to_vec())),
                "$/progress" => {
                    let v = "params.value";
                    let title = rpc::text(&m, &format!("{v}.title"));
                    let msg = rpc::text(&m, &format!("{v}.message"));
                    self.progress = match rpc::text(&m, &format!("{v}.kind")) {
                        "end" => String::new(),
                        _ => {
                            let pct = rpc::num(&m, &format!("{v}.percentage")).map_or(String::new(), |p| format!(" {p} %"));
                            util::cut(&format!("{}{}{}", if title.is_empty() { msg } else { title }, pct, ""), 48)
                        }
                    };
                }
                _ => {}
            }
            return;
        }
        let Some(id) = rpc::num(&m, "id").map(|i| i as usize) else { return };
        let r = m.get("result").cloned().unwrap_or(Value::Null);
        let revs = self.revs.remove(&id).unwrap_or_default();
        match self.asked.remove(&id) {
            // (it cannot work here: no TypeScript in the folder, for one)
            Some(Ask::Init) if m.get("error").is_some() => self.failed = Some(util::cut(rpc::text(&m, "error.message"), 240)),
            Some(Ask::Init) => {
                self.can = r.get("capabilities").cloned().unwrap_or(Value::Null);
                self.ready = true;
                self.progress.clear();
                let f = rpc::frame(&obj([("jsonrpc", s("2.0")), ("method", s("initialized")), ("params", obj([]))]));
                self.proc.send(&f);
                for w in core::mem::take(&mut self.waiting) {
                    self.proc.send(&w);
                }
            }
            Some(Ask::Sync) => {
                self.got.insert(id, r);
            }
            Some(Ask::Goto) => {
                let one = |l: &Value| {
                    let rg = l.get("range").or_else(|| l.get("targetSelectionRange")).and_then(range)?;
                    let u = if rpc::text(l, "uri").is_empty() { rpc::text(l, "targetUri") } else { rpc::text(l, "uri") };
                    Some((util::path_of_uri(u), rg.0, rg.1))
                };
                let v: Vec<(String, usize, usize)> = match &r {
                    Value::Array(a) => a.iter().filter_map(one).collect(),
                    v => one(v).into_iter().collect(),
                };
                self.answers.push(if v.is_empty() { Answer::None(t("Keine Definition gefunden")) } else { Answer::Goto(v) });
            }
            Some(Ask::Rename) => {
                let e = |l: &[Value]| -> Vec<Edit> { l.iter().filter_map(|x| range(x.get("range")?).map(|r| (r.0, r.1, r.2, r.3, String::from(rpc::text(x, "newText"))))).collect() };
                let mut v: Vec<(String, Vec<Edit>)> = Vec::new();
                for (u, l) in r.get("changes").and_then(Value::as_object).unwrap_or(&[]) {
                    v.push((util::path_of_uri(u), e(l.as_array().unwrap_or(&[]))));
                }
                for c in rpc::list(&r, "documentChanges") {
                    let edits = e(rpc::list(c, "edits"));
                    if !edits.is_empty() {
                        v.push((util::path_of_uri(rpc::text(c, "textDocument.uri")), edits));
                    }
                }
                self.answers.push(if v.is_empty() { Answer::None(t("Hier lässt sich nichts umbenennen")) } else { Answer::Edits(t("Umbenennen"), v, revs, false) });
            }
            Some(Ask::Format(uid, save)) => {
                let edits: Vec<Edit> =
                    r.as_array().unwrap_or(&[]).iter().filter_map(|x| range(x.get("range")?).map(|r| (r.0, r.1, r.2, r.3, String::from(rpc::text(x, "newText"))))).collect();
                if let Some(d) = self.docs.get(&uid)
                    && !edits.is_empty()
                {
                    self.answers.push(Answer::Edits(t("Formatieren"), alloc::vec![(d.path.clone(), edits)], revs, save));
                }
            }
            None => {}
        }
    }
}

fn diag(v: &Value, d: &CodeDoc) -> Option<Diag> {
    let r = range(v.get("range")?)?;
    let col = |l: usize, c: usize| {
        let p = text_pos(d, l, c);
        d.line(p.line)[..p.byte].chars().count() + 1
    };
    let sev = match rpc::num(v, "severity") {
        Some(1) | None => DIAG_ERROR,
        Some(2) => DIAG_WARNING,
        _ => DIAG_INFO,
    };
    let code = match v.get("code") {
        Some(Value::String(c)) => format!(" [{c}]"),
        _ => String::new(),
    };
    Some(Diag::span(r.0 + 1, col(r.0, r.1), r.2 + 1, col(r.2, r.3), sev, &format!("{}{}", rpc::text(v, "message"), code)))
}

fn plain(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(plain).filter(|s| !s.is_empty()).collect::<Vec<String>>().join("\n"),
        Value::Object(_) => String::from(rpc::text(v, "value")),
        _ => String::new(),
    }
}

impl Servers {
    pub fn client(&mut self, lang: &str) -> Option<&mut Client> {
        self.clients.iter_mut().find(|c| c.lang == lang && c.failed.is_none())
    }

    pub fn stop(&mut self) {
        self.clients.clear();
        self.absent.clear();
        self.changed.clear();
    }

    pub fn busy(&self) -> bool {
        self.clients.iter().any(|c| c.failed.is_none() && (!c.ready || !c.asked.is_empty() || !c.progress.is_empty()))
    }

    pub fn sync(&mut self, docs: &[Doc], root: &str, now: u32) {
        if !self.on || root.is_empty() {
            return;
        }
        for d in docs.iter().filter(|d| d.is_text() && !d.scratch && !d.path.is_empty() && !d.lang.servers.is_empty()) {
            if self.absent.contains(&d.lang.id) || !util::below(root, &d.path) {
                continue;
            }
            if !self.clients.iter().any(|c| c.lang == d.lang.id) {
                let r = d.lang.servers.iter().filter(|s| plat::process::find(s.program).is_some()).find_map(|s| Client::start(d.lang, s, root).ok());
                match r {
                    Some(c) => self.clients.push(c),
                    None => {
                        self.absent.push(d.lang.id);
                        continue;
                    }
                }
            }
            // a change waits for a pause in typing
            let rev = d.code.revision();
            let c = self.changed.entry(d.uid).or_insert((rev, now.wrapping_sub(PAUSE_MS)));
            if c.0 != rev {
                *c = (rev, now);
            }
            if now.wrapping_sub(c.1) >= PAUSE_MS
                && let Some(c) = self.client(d.lang.id)
            {
                c.sync_doc(d);
            }
        }
        for c in self.clients.iter_mut().filter(|c| c.failed.is_none()) {
            // closed, in another language now, or saved under a name elsewhere
            let gone: Vec<u32> = c.docs.iter().filter(|(u, x)| !docs.iter().any(|d| d.uid == **u && d.lang.id == c.lang && d.path == x.path)).map(|x| *x.0).collect();
            for u in gone {
                c.close_doc(u);
            }
        }
    }

    /// a file on disk changed (saved here, or by another program)
    pub fn touch(&mut self, path: &str) {
        // (until the edits are in the text: an answer may have come while a hover waited)
        if self.answers.is_empty() && self.clients.iter().all(|c| c.revs.is_empty() && c.answers.is_empty()) {
            self.touched.clear();
            return;
        }
        self.clock += 1;
        self.touched.insert(String::from(path), self.clock);
        for c in &mut self.clients {
            c.clock = self.clock;
        }
    }

    /// the text of file p is not the one the edits of an answer are for
    pub fn stale(&self, docs: &[Doc], revs: &Revs, p: &str) -> bool {
        let d = docs.iter().find(|d| d.path == p);
        // (by the document: Speichern unter gives it another path)
        if let Some(d) = d
            && let Some(r) = revs.open.iter().find(|r| r.1 == d.uid)
        {
            return r.2 != d.code.revision();
        }
        // closed since, or never open: as it was on disk
        revs.open.iter().any(|r| r.0 == p) || d.is_some_and(Doc::dirty) || self.touched.get(p).is_some_and(|t| *t > revs.at)
    }

    pub fn saved(&mut self, d: &Doc) {
        self.touch(&d.path);
        if let Some(c) = self.client(d.lang.id) {
            c.sync_doc(d);
            c.notify("textDocument/didSave", obj([("textDocument", obj([("uri", s(&util::uri(&d.path)))]))]));
        }
    }

    pub fn poll(&mut self, docs: &mut [Doc]) -> bool {
        let mut any = false;
        let mut diags = Vec::new();
        for c in &mut self.clients {
            // (what a server said before it ended still counts)
            if c.failed.is_none() {
                any |= c.pump();
            }
            any |= !c.diags.is_empty() || !c.answers.is_empty();
            diags.append(&mut c.diags);
            self.answers.append(&mut c.answers);
        }
        for (p, l) in diags {
            if let Some(d) = docs.iter_mut().find(|d| d.path == p) {
                let l = l.iter().filter_map(|x| diag(x, &d.code)).collect();
                d.set_lsp(l);
            }
        }
        any
    }

    fn at(d: &Doc, p: TextPos) -> Value {
        obj([("textDocument", obj([("uri", s(&util::uri(&d.path)))])), ("position", pos(&d.code, p))])
    }

    fn at_code(path: &str, d: &CodeDoc, p: TextPos) -> Value {
        obj([("textDocument", obj([("uri", s(&util::uri(path)))])), ("position", pos(d, p))])
    }

    // the text of the editor as it stands, before a question about it
    fn fresh(c: &mut Client, uid: u32, path: &str, d: &CodeDoc) {
        if let Some(x) = c.docs.get_mut(&uid)
            && x.rev != d.revision()
        {
            x.rev = d.revision();
            x.version += 1;
            let v = x.version;
            c.notify("textDocument/didChange", obj([("textDocument", obj([("uri", s(&util::uri(path))), ("version", n(v))])), ("contentChanges", arr(alloc::vec![obj([("text", s(&d.text()))])]))]));
        }
    }

    pub fn complete(&mut self, lang: &str, uid: u32, path: &str, d: &CodeDoc, p: TextPos) -> Option<CompList> {
        let c = self.client(lang)?;
        if !c.has("completionProvider") {
            return None;
        }
        Self::fresh(c, uid, path, d);
        let r = c.call("textDocument/completion", Self::at_code(path, d, p))?;
        items(&r, d, p)
    }

    pub fn hover(&mut self, lang: &str, uid: u32, path: &str, d: &CodeDoc, p: TextPos) -> Option<String> {
        let c = self.client(lang)?;
        if !c.has("hoverProvider") {
            return None;
        }
        Self::fresh(c, uid, path, d);
        let r = c.call("textDocument/hover", Self::at_code(path, d, p))?;
        let text = plain(r.get("contents")?);
        let text: Vec<&str> = text.lines().filter(|l| !l.starts_with("```")).take(24).collect();
        let text = String::from(text.join("\n").trim());
        (!text.is_empty()).then_some(text)
    }

    pub fn signature(&mut self, lang: &str, uid: u32, path: &str, d: &CodeDoc, p: TextPos) -> Option<SigHelp> {
        let c = self.client(lang)?;
        if !c.has("signatureHelpProvider") {
            return None;
        }
        Self::fresh(c, uid, path, d);
        let r = c.call("textDocument/signatureHelp", Self::at_code(path, d, p))?;
        let g = rpc::list(&r, "signatures").get(rpc::num(&r, "activeSignature").unwrap_or(0).max(0) as usize)?;
        let label = String::from(rpc::text(g, "label"));
        let mut params = Vec::new();
        let mut from = 0;
        for x in rpc::list(g, "parameters") {
            match x.get("label") {
                Some(Value::String(l)) => {
                    let a = label[from..].find(l.as_str()).map_or(from, |i| from + i);
                    params.push((a, a + l.len()));
                    from = (a + l.len()).min(label.len());
                }
                Some(Value::Array(v)) if v.len() == 2 => {
                    let u = |i: usize| util::byte_of_utf16(&label, v[i].as_u64().unwrap_or(0) as usize);
                    params.push((u(0), u(1)));
                }
                _ => {}
            }
        }
        let active = rpc::num(g, "activeParameter").or_else(|| rpc::num(&r, "activeParameter")).unwrap_or(0).max(0) as usize;
        Some(SigHelp { label, params, active, doc: util::cut(&g.get("documentation").map(plain).unwrap_or_default(), 300) })
    }

    pub fn definition(&mut self, d: &Doc, p: TextPos) -> bool {
        let Some(c) = self.client(d.lang.id) else { return false };
        c.sync_doc(d);
        c.request(Ask::Goto, "textDocument/definition", Self::at(d, p));
        true
    }

    pub fn rename(&mut self, d: &Doc, p: TextPos, name: &str) -> bool {
        let Some(c) = self.client(d.lang.id) else { return false };
        c.sync_doc(d);
        let mut v = Self::at(d, p);
        v.insert("newName", s(name));
        c.request(Ask::Rename, "textDocument/rename", v);
        true
    }

    /// save: the file is being saved, the answer goes into it too
    pub fn format(&mut self, d: &Doc, save: bool) -> bool {
        let Some(c) = self.client(d.lang.id) else { return false };
        if !c.has("documentFormattingProvider") {
            return false;
        }
        c.sync_doc(d);
        let v = obj([
            ("textDocument", obj([("uri", s(&util::uri(&d.path)))])),
            ("options", obj([("tabSize", n(d.code.tab_width as usize)), ("insertSpaces", b(!d.code.use_tabs))])),
        ]);
        c.request(Ask::Format(d.uid, save), "textDocument/formatting", v);
        true
    }
}

/// the self-checks of a client without a server (t_core.rs): a program that ends at once stands in for it
pub fn check(is: &mut dyn FnMut(bool, &str)) {
    let exe: &'static str = String::leak(plat::current_exe().unwrap_or_default());
    let sv: &'static Server = alloc::boxed::Box::leak(alloc::boxed::Box::new(Server { program: exe, args: &["--version"], id: "rust" }));
    let lang = Lang::by_id("rust");
    let Ok(mut c) = Client::start(lang, sv, "") else { return is(false, "ein Client") };
    let mut d = Doc::new(1, "a.rs", "let x = 1;\n", lang);
    d.path = String::from(if cfg!(windows) { "C:/w/a.rs" } else { "/w/a.rs" });
    c.ready = true;
    c.sync_doc(&d);
    let rev = d.code.revision();
    let id = c.request(Ask::Format(1, true), "textDocument/formatting", Value::Null);
    d.code.insert("neu");
    // both come while a hover waits (call): neither may get lost
    let p = |l: usize, k: usize| obj([("line", n(l)), ("character", n(k))]);
    let r = || obj([("start", p(0, 0)), ("end", p(0, 1))]);
    let diags = obj([("uri", s(&util::uri(&d.path))), ("diagnostics", arr(alloc::vec![obj([("range", r()), ("message", s("ach"))])]))]);
    c.message(obj([("method", s("textDocument/publishDiagnostics")), ("params", diags)]));
    c.message(obj([("id", n(id)), ("result", arr(alloc::vec![obj([("range", r()), ("newText", s("y"))])]))]));
    let _ = c.call("textDocument/hover", Value::Null);
    let mut all = Servers::default();
    all.clients.push(c);
    let any = all.poll(core::slice::from_mut(&mut d));
    is(any && d.lsp.len() == 1, "Diagnosen, die während einer Frage kommen, bleiben");
    let revs = all.answers.iter().find_map(|a| if let Answer::Edits(_, _, r, true) = a { Some(r.clone()) } else { None });
    let revs = revs.unwrap_or_default();
    is(revs.open == [(d.path.clone(), 1, rev)] && rev != d.code.revision(), "eine Formatierung nennt den Text, zu dem sie gehört");
    // whether its places are still right: the document, wherever it is saved by now; else the file on disk
    let mut e = Doc::new(1, "a.rs", "let x = 1;\n", lang);
    let old = d.path.clone();
    e.path = old.clone();
    let revs = Revs { open: alloc::vec![(old.clone(), 1, e.code.revision())], at: all.clock };
    let one = core::slice::from_ref;
    is(!all.stale(one(&e), &revs, &old), "derselbe Text");
    e.path.push_str(".neu");
    is(!all.stale(one(&e), &revs, &e.path) && all.stale(one(&e), &revs, &old), "Speichern unter: das Dokument, nicht sein alter Name");
    e.code.insert("y");
    e.code.mark_saved();
    is(all.stale(one(&e), &revs, &e.path), "danach geändert und gespeichert");
    e.uid = 7;
    is(!all.stale(one(&e), &revs, &e.path), "eine Datei, die bei der Frage nicht offen war");
    all.clients[0].revs.insert(99, Revs::default());
    all.touch(&e.path);
    is(all.stale(one(&e), &revs, &e.path) && all.stale(&[], &revs, &e.path) && !all.stale(&[], &revs, "/w/b.rs"), "auf dem Datenträger geändert, seit gefragt wurde");
    all.clients[0].revs.clear();
    all.clients[0].answers.push(Answer::None(""));
    all.touch("/w/b.rs");
    is(all.stale(&[], &revs, &e.path) && all.stale(&[], &revs, "/w/b.rs"), "bis die Antwort übernommen ist");
    all.clients[0].answers.clear();
    all.answers.clear();
    all.touch(&e.path);
    is(!all.stale(&[], &revs, &e.path), "ohne offene Frage wird nichts gezählt");
    // another name (Speichern unter), another language: the server hears that the old document is closed
    let c = &mut all.clients[0];
    c.ready = false;
    d.path.push_str(".rs");
    c.sync_doc(&d);
    let sent = |c: &Client| c.waiting.iter().map(|f| String::from_utf8_lossy(f).split("didClose").count() - 1).collect::<Vec<usize>>();
    is(sent(c) == [1, 0] && c.docs.len() == 1, "Speichern unter schließt den alten Namen");
    d.lang = Lang::by_id("text");
    (all.on, all.clients[0].failed) = (true, None);
    all.sync(core::slice::from_ref(&d), "/w", 0);
    is(sent(&all.clients[0]) == [1, 0, 1] && all.clients[0].docs.is_empty(), "eine andere Sprache schließt es auch");
    // completion: the item replaces what the server says, and brings its import
    let code = CodeDoc::from_text("a\n  font-f");
    let e = |a: Value, b: Value, t: &str| obj([("range", obj([("start", a), ("end", b)])), ("newText", s(t))]);
    let r = arr(alloc::vec![
        obj([("label", s("font-family")), ("textEdit", e(p(1, 2), p(1, 8), "font-family")), ("additionalTextEdits", arr(alloc::vec![e(p(0, 0), p(0, 0), "use x;\n")]))]),
        obj([("label", s("flex"))]),
    ]);
    let l = items(&r, &code, TextPos { line: 1, byte: 8 });
    let l = l.map_or(Vec::new(), |l| l.items);
    is(l.len() == 2 && l[0].back == 5 && l[0].insert == "font-family" && l[0].after == Some(0) && l[1].back == 0 && l[1].after.is_none(), "ein Vorschlag ersetzt auch, was vor dem Wort steht");
    is(l.first().is_some_and(|i| i.edits == [TextEdit::new(TextPos { line: 0, byte: 0 }, TextPos { line: 0, byte: 0 }, "use x;\n")]), "und bringt seine Änderungen an anderer Stelle mit");
}

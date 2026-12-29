// assist -- what the editor asks while the user types (ui::CodeAssist): the running program's values first, then a
// language server, then the app's own services (JFScript, UIS), then the words of the document

use alloc::string::String;

use ui::*;

use crate::debug::Debug;
use crate::lang::{self, uis, Lang};
use crate::lsp::Servers;
use crate::util;

pub struct Assist<'a> {
    pub lang: &'static Lang,
    pub uid: u32,
    pub path: &'a str,
    pub servers: &'a mut Servers,
    pub dbg: &'a mut Debug,
}

fn item_kind(k: script::ls::ItemKind) -> u8 {
    use script::ls::ItemKind as K;
    match k {
        K::Variable => CI_VARIABLE,
        K::Param => CI_PARAM,
        K::Function => CI_FUNCTION,
        K::Method => CI_METHOD,
        K::Module => CI_MODULE,
        K::Constant => CI_CONSTANT,
        K::Value => CI_VALUE,
        K::Keyword => CI_KEYWORD,
    }
}

impl CodeAssist for Assist<'_> {
    fn complete(&mut self, doc: &CodeDoc, at: TextPos, explicit: bool) -> Option<CompList> {
        match self.lang.id {
            "jfs" => {
                let dir = util::parent(self.path);
                let load = |p: &str| lang::module_text(dir, p);
                let cx = script::ls::Context { api: None, host: &[], load: Some(&load) };
                let c = script::ls::complete(&doc.text(), doc.flat(at) as u32, cx);
                let mut l = CompList {
                    start: doc.unflat(c.start as usize),
                    items: c.items.into_iter().map(|i| CompItem { label: i.label, detail: i.detail, doc: i.doc, kind: item_kind(i.kind), insert: String::new() }).collect(),
                };
                // the snippets where a statement may start
                let line = doc.line(at.line);
                if line[..util::word_at(line, at.byte).0].trim().is_empty()
                    && let Some(w) = lang::words(self.lang, doc, at)
                {
                    l.items.extend(w.items.into_iter().filter(|i| !i.insert.is_empty()));
                }
                return Some(l);
            }
            "uis" => return uis::complete(doc, at),
            _ => {}
        }
        if let Some(l) = self.servers.complete(self.lang.id, self.uid, self.path, doc, at) {
            return Some(l);
        }
        let line = doc.line(at.line);
        let after_dot = line[..util::word_at(line, at.byte).0].ends_with('.');
        if after_dot && !explicit {
            return None;
        }
        lang::words(self.lang, doc, at)
    }

    fn hover(&mut self, doc: &CodeDoc, at: TextPos) -> Option<String> {
        let line = doc.line(at.line);
        let (a, b) = util::word_at(line, at.byte);
        let w = &line[a..b];
        if let Some(v) = self.dbg.value_of(w) {
            return Some(v);
        }
        match self.lang.id {
            "jfs" => {
                let dir = util::parent(self.path);
                let load = |p: &str| lang::module_text(dir, p);
                let cx = script::ls::Context { api: None, host: &[], load: Some(&load) };
                script::ls::hover(&doc.text(), doc.flat(at) as u32, cx).map(|h| h.text())
            }
            "uis" => uis::hover(doc, at),
            _ => lang::keyword_text(self.lang, w).or_else(|| self.servers.hover(self.lang.id, self.uid, self.path, doc, at)),
        }
    }

    fn signature(&mut self, doc: &CodeDoc, at: TextPos) -> Option<SigHelp> {
        if self.lang.id == "jfs" {
            let s = script::ls::signature(&doc.text(), doc.flat(at) as u32, &script::ls::CompleteCx::default())?;
            return Some(SigHelp { label: s.label, params: s.params.iter().map(|&(a, b)| (a as usize, b as usize)).collect(), active: s.active, doc: s.doc });
        }
        self.servers.signature(self.lang.id, self.uid, self.path, doc, at)
    }

    fn triggers(&self) -> &str {
        match self.lang.id {
            "rust" | "c" => ".:",
            "html" | "xml" => "<",
            _ => ".",
        }
    }
}

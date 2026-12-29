// app -- JFCode's state and what every command does (the window: shell.rs, editor.rs, side.rs, panel.rs)
//
// Documents live in `docs`; the two editor groups hold tabs that name them.  Everything that takes time -- the walk over
// the folder, the search, git, tasks, language servers, the debugger -- is polled by one timer (tick), whose
// pace follows what is going on; nothing runs on another thread but the folder's watcher.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use base::Settings;
use ui::i18n::{t, tf};
use ui::*;

use crate::commands as c;
use crate::debug::{self, Bp, Bps, Config, Debug, News, St, Step};
use crate::docs::Doc;
use crate::git::Git;
use crate::icons::{self, Icons};
use crate::lang::{Lang, LANGS};
use crate::lsp::{self, Answer, Servers};
use crate::palette::{Item, Mode, Palette, What};
use crate::search::Search;
use crate::tasks::{self, Group as TaskGroup, Runner, Task};
use crate::term::Term;
use crate::ws::Ws;
use crate::{settings, util};

pub const ID_FILEDLG: u32 = 0x0030_0000;
pub const ID_ASK: u32 = 900;
pub const ID_NAME: u32 = 910;
pub const ID_ABOUT: u32 = 920;
const TICK: u32 = 0x4A43_0001;

/// the editor of a document in a group
pub fn eid(uid: u32, g: usize) -> u32 {
    0x0100_0000 + uid * 64 + g as u32 * 32
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Files,
    Search,
    Git,
    Debug,
    Outline,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pan {
    Problems,
    Output,
    Console,
    Terminal,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Doc(u32),
    Preview(u32),
    Settings,
    Welcome,
    Keys,
}

impl Tab {
    /// the document it shows, as text or as a preview
    pub fn doc(&self) -> Option<u32> {
        match self {
            Tab::Doc(u) | Tab::Preview(u) => Some(*u),
            _ => None,
        }
    }
}

#[derive(Default)]
pub struct Group {
    pub tabs: Vec<Tab>,
    pub active: usize,
    /// the active tab comes into view
    pub show: bool,
    /// the width of the strip it was brought into view for
    pub room: i32,
}

impl Group {
    pub fn tab(&self) -> Option<Tab> {
        self.tabs.get(self.active).copied()
    }
}

/// a question before something is lost
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Close(usize, Vec<Tab>),
    Quit,
    Folder(String),
    Discard(String),
    Delete(String),
    Revert(u32),
}

/// what the box for a name is for
#[derive(Clone, Debug, PartialEq)]
pub enum NameFor {
    File(String),
    Dir(String),
    Path(String),
    Symbol(u32, TextPos),
    Condition(u32, usize),
}

pub struct Preview {
    pub st: MdViewState,
    pub text: String,
    pub rev: Option<(u64, usize)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pick {
    Open,
    Folder,
    SaveAs(u32),
}

pub struct Code {
    pub set: Settings,
    set_rev: Option<u32>,
    pub icons: Option<Icons>,
    pub docs: Vec<Doc>,
    next: u32,
    pub groups: [Group; 2],
    pub split: bool,
    pub split_w: i32,
    pub g: usize,
    pub ws: Ws,
    pub side: Side,
    pub side_on: bool,
    pub side_w: i32,
    pub pan: Pan,
    pub pan_on: bool,
    pub pan_max: bool,
    pub pan_h: i32,
    pub search: Search,
    pub git: Git,
    pub terms: Vec<Term>,
    pub term: usize,
    term_n: usize,
    pub out: TermState,
    pub runner: Runner,
    /// the debugger starts when this build has ended well
    after: Option<(Config, bool)>,
    exe: Option<String>,
    pub servers: Servers,
    pub dbg: Debug,
    pub configs: Vec<Config>,
    pub config: i32,
    /// the configuration the user chose himself; else F5 takes what fits the active file
    pub chosen: Option<String>,
    /// the file `configs` was made for
    /// the document self.configs were made for: (uid, language, path); None: again
    pub config_for: Option<(Option<u32>, &'static str, String)>,
    pub pal: Palette,
    pub previews: BTreeMap<u32, Preview>,
    pub recent: Vec<String>,
    closed: Vec<String>,
    back: Vec<(String, u32, TextPos)>,
    fwd: Vec<(String, u32, TextPos)>,
    pub ask: Option<Ask>,
    /// goes on when the file dialog for a new file's name ends well
    then: Option<Ask>,
    pub ask_open: Shared<i32>,
    pub name_for: Option<NameFor>,
    pub name: String,
    pub name_err: String,
    pub name_open: Shared<i32>,
    pub name_n: u32,
    pub about: Shared<i32>,
    fd: Pick,
    pub fd_open: Shared<i32>,
    pub fd_flags: u32,
    pub fd_path: String,
    /// the widget that gets the keyboard in the next pass
    pub want: Option<u32>,
    /// a dialog is open or closes in this pass: it gives the keyboard back, `want` comes after it
    pub hold: bool,
    pub reveal_tree: bool,
    pub watch_new: String,
    pub menus: [&'static [Mi]; 3],
    pub menu_tab: (usize, usize),
    /// the timer runs out at this ui.now()
    armed: Option<u32>,
    edited: u32,
    seen_rev: u64,
    git_due: Option<u32>,
    tasks: Vec<Task>,
    pub last_task: Option<Task>,
    script_lang: Option<u32>,
    pub status: String,
    start: Vec<String>,
}

impl Code {
    pub fn new(start: Vec<String>) -> Code {
        let mut out = TermState::new(50_000);
        out.set_mode(TM_BUSY);
        Code {
            set: settings::open(plat::arg_value("--script").is_some() || plat::arg_value("--shot").is_some()),
            set_rev: None,
            icons: None,
            docs: Vec::new(),
            next: 1,
            groups: [Group::default(), Group::default()],
            split: false,
            split_w: 480,
            g: 0,
            ws: Ws::default(),
            side: Side::Files,
            side_on: true,
            side_w: 270,
            pan: Pan::Terminal,
            pan_on: false,
            pan_max: false,
            pan_h: 230,
            search: Search::default(),
            git: Git::default(),
            terms: Vec::new(),
            term: 0,
            term_n: 0,
            out,
            runner: Runner::default(),
            after: None,
            exe: None,
            servers: Servers::default(),
            dbg: Debug::default(),
            configs: Vec::new(),
            config: 0,
            chosen: None,
            config_for: None,
            pal: Palette::default(),
            previews: BTreeMap::new(),
            recent: Vec::new(),
            closed: Vec::new(),
            back: Vec::new(),
            fwd: Vec::new(),
            ask: None,
            then: None,
            ask_open: Shared::new(0),
            name_for: None,
            name: String::new(),
            name_err: String::new(),
            name_open: Shared::new(0),
            name_n: 0,
            about: Shared::new(0),
            fd: Pick::Open,
            fd_open: Shared::new(0),
            fd_flags: FD_OPEN,
            fd_path: String::new(),
            want: None,
            hold: false,
            reveal_tree: false,
            watch_new: String::new(),
            menus: c::menus(),
            menu_tab: (0, 0),
            armed: None,
            edited: 0,
            seen_rev: 0,
            git_due: None,
            tasks: Vec::new(),
            last_task: None,
            script_lang: None,
            status: String::new(),
            start,
        }
    }

    /// the widget id gets the keyboard now
    pub fn wants(&mut self, id: u32) -> bool {
        let yes = self.want == Some(id) && !self.hold;
        if yes {
            self.want = None;
        }
        yes
    }

    // ---- documents and tabs

    pub fn doc(&self, uid: u32) -> Option<&Doc> {
        self.docs.iter().find(|d| d.uid == uid)
    }

    pub fn doc_mut(&mut self, uid: u32) -> Option<&mut Doc> {
        self.docs.iter_mut().find(|d| d.uid == uid)
    }

    /// the document of the active tab (a preview's too)
    pub fn active(&self) -> Option<&Doc> {
        match self.groups[self.g].tab()? {
            Tab::Doc(u) | Tab::Preview(u) => self.doc(u),
            _ => None,
        }
    }

    pub fn active_uid(&self) -> Option<u32> {
        self.active().map(|d| d.uid)
    }

    pub fn active_path(&self) -> String {
        self.active().map_or(String::new(), |d| d.path.clone())
    }

    fn uid(&mut self) -> u32 {
        self.next += 1;
        self.next - 1
    }

    pub fn show_tab(&mut self, g: usize, tab: Tab) {
        let gr = &mut self.groups[g];
        gr.active = match gr.tabs.iter().position(|x| *x == tab) {
            Some(i) => i,
            None => {
                let at = if gr.tabs.is_empty() { 0 } else { gr.active + 1 };
                gr.tabs.insert(at.min(gr.tabs.len()), tab);
                at.min(gr.tabs.len() - 1)
            }
        };
        gr.show = true;
        self.g = g;
        if let Tab::Doc(u) = tab {
            self.want = Some(eid(u, g));
        }
    }

    /// open a file in the active group -> its document
    pub fn open(&mut self, ui: &mut Ui, path: &str) -> Option<u32> {
        let path = util::clean(path);
        let uid = match self.docs.iter().find(|d| d.path == path) {
            Some(d) => d.uid,
            None => {
                let uid = self.uid();
                match Doc::load(uid, &path) {
                    Ok(mut d) => {
                        if self.set.get(&settings::TAB) > 0 {
                            d.code.tab_width = self.set.get(&settings::TAB) as _;
                        }
                        d.refresh();
                        self.docs.push(d);
                    }
                    Err(e) => {
                        ui.toast(IB_ERROR, t("Öffnen"), &e, 0);
                        return None;
                    }
                }
                uid
            }
        };
        self.show_tab(self.g, Tab::Doc(uid));
        self.reveal_tree = true;
        Some(uid)
    }

    /// a text of the app itself (a diff) in a tab
    pub fn scratch(&mut self, name: &str, text: &str, lang: &'static Lang) {
        let old = self.docs.iter().find(|d| d.scratch && d.name == name).map(|d| d.uid);
        let uid = match old {
            Some(u) => {
                if let Some(d) = self.doc_mut(u) {
                    d.code = CodeDoc::from_text(text);
                }
                u
            }
            None => {
                let uid = self.uid();
                let mut d = Doc::new(uid, name, text, lang);
                d.scratch = true;
                self.docs.push(d);
                uid
            }
        };
        self.show_tab(self.g, Tab::Doc(uid));
    }

    fn untitled(&mut self) {
        let n = (1..).find(|n| !self.docs.iter().any(|d| d.name == tf("Unbenannt-{}", &[&format!("{n}")]))).unwrap_or(1);
        let uid = self.uid();
        self.docs.push(Doc::new(uid, &tf("Unbenannt-{}", &[&format!("{n}")]), "", &LANGS[0]));
        self.show_tab(self.g, Tab::Doc(uid));
    }

    /// go to a place in a file; focus: the editor gets the keyboard
    pub fn goto(&mut self, ui: &mut Ui, path: &str, line: usize, byte: usize, focus: bool) {
        self.remember();
        let uid = match self.docs.iter().find(|d| !path.is_empty() && d.path == path) {
            Some(d) => Some(d.uid),
            None => self.open(ui, path),
        };
        if let Some(u) = uid {
            self.goto_doc(ui, u, line, byte, focus);
        }
    }

    pub fn goto_doc(&mut self, ui: &mut Ui, uid: u32, line: usize, byte: usize, focus: bool) {
        // where it is open already, else in the active group
        let g = if self.groups[self.g].tabs.contains(&Tab::Doc(uid)) { self.g } else { (0..2).find(|g| self.groups[*g].tabs.contains(&Tab::Doc(uid))).unwrap_or(self.g) };
        self.show_tab(g, Tab::Doc(uid));
        if !focus {
            self.want = None;
        }
        if let Some(d) = self.doc_mut(uid) {
            let p = d.code.clamp(TextPos { line, byte });
            d.code.reveal(p.line);
            if focus {
                d.code.set_selection(TextSel::at(p));
            }
            ui.code_reveal(eid(uid, g), p.line);
        }
        ui.repass();
    }

    // the place of the caret for Zurück
    fn remember(&mut self) {
        if let Some(d) = self.active() {
            let p = (d.path.clone(), d.uid, d.code.selection().caret);
            if self.back.last() != Some(&p) {
                self.back.push(p);
            }
            if self.back.len() > 100 {
                self.back.remove(0);
            }
            self.fwd.clear();
        }
    }

    fn travel(&mut self, ui: &mut Ui, back: bool) {
        let here = self.active().map(|d| (d.path.clone(), d.uid, d.code.selection().caret));
        let to = if back { self.back.pop() } else { self.fwd.pop() };
        let Some((path, uid, p)) = to else { return };
        if let Some(h) = here {
            if back { self.fwd.push(h) } else { self.back.push(h) }
        }
        if self.doc(uid).is_some() {
            self.goto_doc(ui, uid, p.line, p.byte, true);
        } else if !path.is_empty()
            && let Some(u) = self.open(ui, &path)
        {
            self.goto_doc(ui, u, p.line, p.byte, true);
        }
    }

    /// close tabs of a group; asks first when a change would be lost
    pub fn close(&mut self, g: usize, tabs: Vec<Tab>, sure: bool) {
        // (a preview keeps its document, so commands may have changed it there: what counts is the document's last tab)
        let stays = |u: u32| self.groups.iter().enumerate().any(|(i, gr)| gr.tabs.iter().any(|t| t.doc() == Some(u) && !(i == g && tabs.contains(t))));
        let lost = tabs.iter().filter_map(Tab::doc).any(|u| self.doc(u).is_some_and(|d| d.dirty()) && !stays(u));
        if !sure && lost {
            self.ask = Some(Ask::Close(g, tabs));
            self.ask_open.set(1);
            return;
        }
        for t in &tabs {
            let gr = &mut self.groups[g];
            if let Some(i) = gr.tabs.iter().position(|x| x == t) {
                gr.tabs.remove(i);
                if gr.active > i || gr.active >= gr.tabs.len() {
                    gr.active = gr.active.saturating_sub(1);
                }
                gr.show = true;
            }
        }
        // documents without a tab go
        let used = |u: u32| self.groups.iter().any(|g| g.tabs.iter().any(|t| t.doc() == Some(u)));
        let gone: Vec<u32> = self.docs.iter().map(|d| d.uid).filter(|u| !used(*u)).collect();
        for u in gone {
            if let Some(i) = self.docs.iter().position(|d| d.uid == u) {
                let d = self.docs.remove(i);
                self.previews.remove(&u);
                if !d.path.is_empty() {
                    self.closed.push(d.path);
                }
            }
        }
        if self.split && self.groups[1].tabs.is_empty() {
            self.split = false;
            self.g = 0;
        } else if self.split && self.groups[0].tabs.is_empty() {
            self.groups.swap(0, 1);
            self.split = false;
            self.g = 0;
        }
        if let Some(Tab::Doc(u)) = self.groups[self.g].tab() {
            self.want = Some(eid(u, self.g));
        }
    }

    // ---- saving

    /// true: saved (a new file asks for its name first)
    pub fn save(&mut self, ui: &mut Ui, uid: u32) -> bool {
        let (fmt, trim) = (self.set.get(&settings::FORMAT), self.set.get(&settings::TRIM));
        let Some(i) = self.docs.iter().position(|d| d.uid == uid) else { return true };
        if self.docs[i].scratch || !self.docs[i].is_text() {
            return true;
        }
        if self.docs[i].path.is_empty() {
            self.pick(Pick::SaveAs(uid), FD_SAVE, &if self.ws.is_open() { util::join(&self.ws.root, &self.docs[i].name) } else { self.docs[i].name.clone() });
            return false;
        }
        let d = &mut self.docs[i];
        if trim {
            let e: Vec<TextEdit> = (0..d.code.line_count())
                .filter_map(|l| {
                    let s = d.code.line(l);
                    let k = s.trim_end().len();
                    (k < s.len()).then(|| TextEdit::new(TextPos { line: l, byte: k }, TextPos { line: l, byte: s.len() }, ""))
                })
                .collect();
            if !e.is_empty() {
                d.code.apply_edits(&e, t("Leerzeichen entfernen"));
            }
        }
        // (last: a language server answers later, about just this text; answers() saves it once more then)
        if fmt {
            self.format(uid, true);
        }
        match self.docs[i].save() {
            Ok(()) => {
                self.servers.saved(&self.docs[i]);
                self.git_due = Some(ui.now().wrapping_add(200));
                true
            }
            Err(e) => {
                ui.toast(IB_ERROR, t("Speichern"), &e, 0);
                false
            }
        }
    }

    /// every changed file with a name; false: one could not be saved
    pub fn save_all(&mut self, ui: &mut Ui) -> bool {
        let l: Vec<u32> = self.docs.iter().filter(|d| d.dirty() && !d.path.is_empty()).map(|d| d.uid).collect();
        l.into_iter().fold(true, |ok, u| self.save(ui, u) && ok)
    }

    fn pick(&mut self, what: Pick, flags: u32, path: &str) {
        self.then = None; // (what waited for a dialog that was cancelled)
        self.fd = what;
        self.fd_flags = flags;
        self.fd_path = String::from(path);
        self.fd_open.set(1);
    }

    fn picked(&mut self, ui: &mut Ui) {
        let p = util::norm(&self.fd_path.clone());
        match self.fd {
            Pick::Open => {
                for f in ui.filedlg_paths() {
                    self.open(ui, &util::norm(&f));
                }
            }
            Pick::Folder => self.ask_folder(ui, &p),
            Pick::SaveAs(uid) => {
                if let Some(d) = self.doc_mut(uid) {
                    d.path = p.clone();
                    d.name = String::from(util::file_name(&p));
                    d.set_lang(Lang::of_path(&p));
                    d.refresh();
                }
                let then = self.then.take();
                if self.save(ui, uid) {
                    self.ws.refresh();
                    self.reveal_tree = true;
                    if then.is_some() {
                        self.ask = then;
                        self.answered(ui, 1);
                    }
                }
            }
        }
    }

    // ---- the folder

    pub fn ask_folder(&mut self, ui: &mut Ui, root: &str) {
        if self.docs.iter().any(|d| d.dirty()) {
            self.ask = Some(Ask::Folder(String::from(root)));
            self.ask_open.set(1);
        } else {
            self.open_folder(ui, root);
        }
    }

    pub fn open_folder(&mut self, ui: &mut Ui, root: &str) {
        self.dbg.stop();
        self.runner.stop(&mut self.out);
        self.servers.stop();
        self.docs.clear();
        self.previews.clear();
        self.groups = [Group::default(), Group::default()];
        self.split = false;
        self.g = 0;
        self.terms.clear();
        self.term = 0;
        self.search = Search::default();
        self.back.clear();
        self.fwd.clear();
        self.chosen = None;
        self.config_for = None;
        self.ws.open(root, !ui.headless());
        self.git.open(root);
        if !root.is_empty() {
            self.recent.retain(|r| r != root);
            self.recent.insert(0, String::from(root));
            self.recent.truncate(10);
            self.side = Side::Files;
            self.side_on = true;
        } else {
            self.show_tab(0, Tab::Welcome);
        }
        ui.repass();
    }

    // ---- tasks, build, debugger

    /// false: a file could not be saved, the task would take the old one
    pub fn run_task(&mut self, ui: &mut Ui, k: Task) -> bool {
        if !self.save_all(ui) {
            return false;
        }
        self.exe = None;
        self.after = None;
        self.last_task = Some(k.clone());
        for d in &mut self.docs {
            d.build.clear();
            d.show_diags();
        }
        self.pan = Pan::Output;
        self.pan_on = true;
        self.runner.start(k, &mut self.out);
        true
    }

    pub fn detect(&mut self) -> &[Task] {
        self.tasks = if self.ws.is_open() || !self.active_path().is_empty() { tasks::detect(&self.root(), &self.active_path()) } else { Vec::new() };
        &self.tasks
    }

    /// the folder, else that of the active file
    pub fn root(&self) -> String {
        if self.ws.is_open() { self.ws.root.clone() } else { String::from(util::parent(&self.active_path())) }
    }

    fn build_ended(&mut self, ui: &mut Ui, code: i32) {
        for p in &self.runner.problems {
            if let Some(d) = self.docs.iter_mut().find(|d| d.path == p.path) {
                d.build.push(p.diag.clone());
                d.show_diags();
            }
        }
        if let Some((mut cfg, plain)) = self.after.take() {
            if code != 0 {
                ui.toast(IB_ERROR, t("Bauen"), t("Der Bau ist fehlgeschlagen, das Programm startet nicht"), 0);
                if !self.runner.problems.is_empty() {
                    self.pan = Pan::Problems;
                }
                return;
            }
            if cfg.program.is_empty() {
                match self.exe.take() {
                    Some(e) => cfg.program = e,
                    None => {
                        ui.toast(IB_ERROR, t("Debuggen"), t("Der Bau hat kein Programm ergeben (nur eine Bibliothek?)"), 0);
                        return;
                    }
                }
            }
            self.launch(ui, cfg, plain);
        }
    }

    pub fn refresh_configs(&mut self) {
        let (root, file) = (self.root(), self.active_path());
        self.detect();
        self.configs = debug::configs(&root, &file, &self.tasks);
        // a script without a name yet
        if let Some(d) = self.active().filter(|d| d.path.is_empty() && d.lang.id == "jfs") {
            let c = Config { name: format!("{} (JFScript)", d.name), kind: debug::Kind::Jfs, program: d.name.clone(), args: Vec::new(), cwd: String::new(), build: None, unknown: String::new(), stop_on_entry: false };
            self.configs.insert(0, c);
        }
        let own = self.chosen.as_ref().and_then(|o| self.configs.iter().position(|c| c.name == *o));
        let fit = || {
            let d = self.active().filter(|d| d.lang.debug)?;
            let jfs = d.lang.id == "jfs";
            self.configs.iter().position(|c| if jfs { c.kind == debug::Kind::Jfs && (c.program == d.path || c.program == d.name) } else { c.kind == debug::Kind::Native })
        };
        self.config = own.or_else(fit).unwrap_or(0) as i32;
    }

    pub fn debug(&mut self, ui: &mut Ui, plain: bool) {
        if self.dbg.on() {
            return;
        }
        self.refresh_configs();
        let Some(cfg) = self.configs.get(self.config.max(0) as usize).cloned() else {
            self.side = Side::Debug;
            self.side_on = true;
            ui.toast(IB_INFO, t("Debuggen"), t("Hier gibt es nichts zu starten: öffne ein Skript (.jfs) oder eine Datei eines Cargo-Pakets"), 0);
            return;
        };
        self.begin(ui, cfg, plain);
    }

    // save, build when there is something to build, start; a session that runs ends when all is saved
    fn begin(&mut self, ui: &mut Ui, cfg: Config, plain: bool) {
        if !cfg.unknown.is_empty() {
            ui.toast(IB_ERROR, t("Debuggen"), &tf("Die Aufgabe {} gibt es nicht (build in launch.json)", &[&cfg.unknown]), 0);
            return;
        }
        if !self.save_all(ui) {
            return;
        }
        self.dbg.stop();
        match cfg.build.clone() {
            Some(b) => {
                if self.run_task(ui, b) {
                    self.after = Some((cfg, plain));
                }
            }
            None => self.launch(ui, cfg, plain),
        }
    }

    pub fn bps(&mut self) -> Bps {
        let mut m = Bps::new();
        for d in &mut self.docs {
            d.sync_bps();
            let l: Vec<Bp> = d.bps.iter().filter(|b| b.1).map(|b| Bp { line: b.0, cond: b.2.clone() }).collect();
            if !l.is_empty() {
                m.insert(if d.path.is_empty() { d.name.clone() } else { d.path.clone() }, l);
            }
        }
        m
    }

    fn launch(&mut self, ui: &mut Ui, cfg: Config, plain: bool) {
        let bps = self.bps();
        let text = (cfg.kind == debug::Kind::Jfs).then(|| self.docs.iter().find(|d| d.path == cfg.program || (d.path.is_empty() && d.name == cfg.program)).map(|d| d.code.text())).flatten();
        self.pan = Pan::Console;
        self.pan_on = true;
        if !plain {
            self.side = Side::Debug;
            self.side_on = true;
        }
        self.dbg.start(cfg, &bps, text, ui.now(), plain);
    }

    /// the breakpoints of a document changed: tell a running program
    pub fn bps_changed(&mut self, uid: u32) {
        let Some(d) = self.docs.iter_mut().find(|d| d.uid == uid) else { return };
        d.sync_bps();
        let l: Vec<Bp> = d.bps.iter().filter(|b| b.1).map(|b| Bp { line: b.0, cond: b.2.clone() }).collect();
        let p = if d.path.is_empty() { d.name.clone() } else { d.path.clone() };
        self.dbg.set_bps(&p, &l);
    }

    fn news(&mut self, ui: &mut Ui) {
        for n in core::mem::take(&mut self.dbg.v.news) {
            for d in &mut self.docs {
                d.code.set_exec_line(None);
            }
            match n {
                News::At(path, line) => {
                    let uid = self.docs.iter().find(|d| d.path == path || (d.path.is_empty() && d.name == path)).map(|d| d.uid);
                    let uid = uid.or_else(|| (plat::file_exists(&path) == 1).then(|| self.open(ui, &path)).flatten());
                    if let Some(u) = uid {
                        self.goto_doc(ui, u, line, 0, false);
                        if let Some(d) = self.doc_mut(u) {
                            d.code.set_exec_line(Some(line));
                        }
                    }
                }
                News::Ended => {}
                News::Error(path, line, col, msg) => {
                    if let Some(d) = self.docs.iter_mut().find(|d| d.path == path || (d.path.is_empty() && d.name == path)) {
                        d.build = alloc::vec![Diag::new(line, col, col + 1, DIAG_ERROR, &msg)];
                        d.show_diags();
                        let u = d.uid;
                        self.goto_doc(ui, u, line.saturating_sub(1), 0, false);
                    }
                }
            }
        }
        if self.dbg.v.st != St::Paused {
            for d in &mut self.docs {
                d.code.set_exec_line(None);
            }
        }
    }

    // ---- language services on request

    /// quiet: before saving, without a message
    pub fn format(&mut self, uid: u32, quiet: bool) {
        let Some(i) = self.docs.iter().position(|d| d.uid == uid) else { return };
        let d = &mut self.docs[i];
        let src = d.code.text();
        match d.lang.id {
            "jfs" => {
                if let Ok(f) = script::fmt::format_with(&src, &d.code.indent_unit()) {
                    d.code.replace_text(&f, t("Formatieren"));
                } else if !quiet {
                    self.status = String::from(t("Das Skript hat Fehler und wird nicht formatiert"));
                }
            }
            "json" => {
                if let Some(v) = crate::rpc::parse(src.as_bytes()) {
                    let l = formats::json::Limits { bytes: 64 << 20, depth: 200, values: 4_000_000, string_bytes: 16 << 20, members: 4_000_000 };
                    if let Ok(mut f) = formats::json::stringify_pretty(&v, l, d.code.tab_width as usize) {
                        if src.ends_with('\n') && !f.ends_with('\n') {
                            f.push('\n');
                        }
                        d.code.replace_text(&f, t("Formatieren"));
                    }
                } else if !quiet {
                    self.status = String::from(t("Das ist kein gültiges JSON"));
                }
            }
            "rust" if plat::process::find("rustfmt").is_some() => {
                // rustfmt reads the text from its standard input; a short wait, it is fast
                match pipe("rustfmt", &["--edition", "2024", "--emit", "stdout"], util::parent(&d.path), &src) {
                    Ok(f) => {
                        d.code.replace_text(&f, t("Formatieren"));
                    }
                    Err(e) if !quiet => self.status = e,
                    Err(_) => {}
                }
            }
            _ => {
                let d = &self.docs[i];
                if !self.servers.format(d, quiet) && !quiet {
                    self.status = tf("Für {} gibt es hier keinen Formatierer", &[d.lang.name]);
                }
            }
        }
    }

    pub fn definition(&mut self, ui: &mut Ui, uid: u32, p: TextPos) {
        let Some(i) = self.docs.iter().position(|d| d.uid == uid) else { return };
        let d = &self.docs[i];
        if d.lang.id == "jfs" {
            let src = d.code.text();
            let to = script::ls::definition(&src, d.code.flat(p) as u32, &script::ls::CompleteCx::default());
            if let Some(l) = to {
                let at = d.code.unflat(l.span.start as usize);
                self.remember();
                self.goto_doc(ui, uid, at.line, at.byte, true);
                return;
            }
            // import("modul.jfs"): the module itself
            let line = d.code.line(p.line);
            if let Some(m) = line.split(['"', '\'']).find(|s| s.ends_with(".jfs")) {
                let f = util::clean(&util::join(util::parent(&d.path), m));
                if plat::file_exists(&f) == 1 {
                    self.goto(ui, &f, 0, 0, true);
                    return;
                }
            }
            self.status = String::from(t("Keine Definition gefunden"));
            return;
        }
        if self.servers.definition(d, p) {
            return;
        }
        // without a server: the symbol of that name in this file, then in the other open ones
        let line = d.code.line(p.line);
        let (a, b) = util::word_at(line, p.byte);
        let w = String::from(&line[a..b]);
        let hit = core::iter::once(d).chain(self.docs.iter().filter(|x| x.uid != uid && x.lang.id == d.lang.id)).find_map(|x| x.outline.iter().find(|s| s.name == w && s.kind != "impl").map(|s| (x.uid, s.line)));
        match hit {
            Some((u, l)) => {
                self.remember();
                let byte = self.doc(u).map_or(0, |x| x.code.line(l).find(w.as_str()).unwrap_or(0));
                self.goto_doc(ui, u, l, byte, true);
            }
            None => self.status = String::from(t("Keine Definition gefunden")),
        }
    }

    fn rename_symbol(&mut self, uid: u32, p: TextPos, to: &str) -> Result<(), String> {
        if to.trim().is_empty() {
            return Err(String::from(t("Das ist kein Name")));
        }
        let Some(i) = self.docs.iter().position(|d| d.uid == uid) else { return Ok(()) };
        let d = &mut self.docs[i];
        if d.lang.id == "jfs" {
            let e = script::ls::rename(&d.code.text(), d.code.flat(p) as u32, to)?;
            let te: Vec<TextEdit> = e.iter().map(|x| TextEdit::new(d.code.unflat(x.start as usize), d.code.unflat(x.end as usize), &x.text)).collect();
            d.code.apply_edits(&te, t("Umbenennen"));
            return Ok(());
        }
        if self.servers.rename(&self.docs[i], p, to) {
            return Ok(());
        }
        // whole words of this file
        let d = &mut self.docs[i];
        let line = d.code.line(p.line);
        let (a, b) = util::word_at(line, p.byte);
        let w = String::from(&line[a..b]);
        if w.is_empty() || !to.chars().all(util::is_word) || to.starts_with(|c: char| c.is_ascii_digit()) {
            return Err(String::from(t("Das ist kein Name")));
        }
        let n = d.code.replace_all(&w, to, FIND_CASE | FIND_WORD);
        self.status = tf("{} Stellen in dieser Datei umbenannt", &[&format!("{n}")]);
        Ok(())
    }

    fn answers(&mut self, ui: &mut Ui) {
        for a in core::mem::take(&mut self.servers.answers) {
            match a {
                Answer::None(m) => self.status = String::from(m),
                Answer::Goto(l) => {
                    let Some((p, line, col)) = l.into_iter().next() else { continue };
                    self.goto(ui, &p, line, 0, true);
                    if let Some(d) = self.docs.iter_mut().find(|d| d.path == p) {
                        let at = lsp::text_pos(&d.code, line, col);
                        d.code.set_selection(TextSel::at(at));
                    }
                }
                Answer::Edits(label, l, revs, save) => {
                    // the server answered about an older text, or about a document that was closed since: its places are
                    // wrong now, for all files or none
                    let old = |p: &str| match revs.iter().find(|r| r.0 == p) {
                        Some(r) => !self.docs.iter().any(|d| d.uid == r.1 && d.path == p && d.code.revision() == r.2),
                        None => self.docs.iter().any(|d| d.path == p && d.dirty()),
                    };
                    if l.iter().any(|e| old(&e.0)) {
                        self.status = tf("{}: Der Text hat sich inzwischen geändert, nichts wurde übernommen", &[label]);
                        continue;
                    }
                    let mut n = 0;
                    for (p, e) in l {
                        // a file that is not open gets a tab, so the change can be seen and undone
                        if !self.docs.iter().any(|d| d.path == p) {
                            let (g, i) = (self.g, self.groups[self.g].active);
                            self.open(ui, &p);
                            self.groups[g].active = i;
                        }
                        if let Some(d) = self.docs.iter_mut().find(|d| d.path == p) {
                            let te: Vec<TextEdit> = e.iter().map(|x| TextEdit::new(lsp::text_pos(&d.code, x.0, x.1), lsp::text_pos(&d.code, x.2, x.3), &x.4)).collect();
                            n += te.len();
                            let saved = !d.dirty();
                            d.code.apply_edits(&te, label);
                            // formatting while saving: the file gets it too
                            if saved && save {
                                match d.save() {
                                    Ok(()) => self.servers.saved(d),
                                    Err(e) => {
                                        ui.toast(IB_ERROR, t("Speichern"), &e, 0);
                                    }
                                }
                            }
                        }
                    }
                    self.status = tf("{}: {} Stellen", &[label, &format!("{n}")]);
                }
            }
        }
    }

    // ---- the palette

    pub fn items(&mut self, k: u8, mode: Mode) -> Vec<Item> {
        match (mode, k) {
            (Mode::Lang, _) => LANGS
                .iter()
                .map(|l| Item { right: l.exts.iter().take(4).map(|e| format!(".{e}")).collect::<Vec<String>>().join(" "), ..Item::new(icons::file_icon(l), l.name, "", What::Lang(l.id)) })
                .collect(),
            (Mode::Task, _) => {
                self.detect();
                self.tasks.iter().enumerate().map(|(i, k)| Item::new(icons::JC_TASKS, &k.name, &util::cut(&k.line(), 60), What::Task(i))).collect()
            }
            (Mode::Config, _) => {
                self.refresh_configs();
                self.configs.iter().enumerate().map(|(i, c)| Item::new(icons::JC_CONTINUE, &c.name, "", What::Config(i))).collect()
            }
            (_, b'>') => c::CMDS
                .iter()
                .filter(|x| x.id != c::PALETTE)
                .map(|x| {
                    let l = i18n::t(x.label).replace('&', "");
                    Item::new(x.icon, &l, "", What::Cmd(x.id))
                })
                .collect(),
            (_, b'@') => self
                .active()
                .map_or(Vec::new(), |d| d.outline.iter().map(|s| Item { right: format!("{}", s.line + 1), ..Item::new(0, &format!("{}{}", "  ".repeat(s.depth as usize), s.name), s.kind, What::Line(s.line)) }).collect()),
            (_, b':') => Vec::new(),
            _ => {
                let mut v = Vec::new();
                // the open files first
                for d in self.docs.iter().filter(|d| !d.path.is_empty()) {
                    v.push(self.file_item(&d.path, t("offen")));
                }
                for f in &self.ws.files {
                    if !self.docs.iter().any(|d| d.path == *f) {
                        v.push(self.file_item(f, ""));
                    }
                }
                v
            }
        }
    }

    fn file_item(&self, p: &str, right: &str) -> Item {
        let r = self.ws.shown(p);
        Item { right: String::from(right), key: String::from(r), ..Item::new(icons::file_icon(Lang::of_path(p)), util::file_name(p), util::parent(r), What::File(String::from(p))) }
    }

    pub fn picked_item(&mut self, ui: &mut Ui, w: What) {
        match w {
            What::File(p) => {
                self.remember();
                self.open(ui, &p);
            }
            What::Cmd(id) => ui.cmd_run(id, 0),
            What::Line(l) => {
                if let Some(u) = self.active_uid() {
                    self.remember();
                    self.goto_doc(ui, u, l, 0, true);
                }
            }
            What::Lang(id) => {
                if let Some(u) = self.active_uid()
                    && let Some(d) = self.doc_mut(u)
                {
                    d.set_lang(Lang::by_id(id));
                    d.refresh();
                    self.want = Some(eid(u, self.g));
                }
            }
            What::Task(i) => {
                if let Some(k) = self.tasks.get(i).cloned() {
                    self.run_task(ui, k);
                }
            }
            What::Config(i) => {
                self.chosen = self.configs.get(i).map(|c| c.name.clone());
                self.debug(ui, false);
            }
            What::None => {}
        }
    }

    // ---- names

    pub fn ask_name(&mut self, ui: &mut Ui, f: NameFor, text: &str) {
        self.name_for = Some(f);
        self.name = String::from(text);
        self.name_err.clear();
        self.name_n = 0;
        self.name_open.set(1);
        ui.repass();
    }

    fn name_done(&mut self, ui: &mut Ui) {
        let n = String::from(self.name.trim());
        let Some(f) = self.name_for.clone() else { return };
        let bad = n.is_empty() || n.contains(['\0', '\n']) || n.starts_with('/') || n.split('/').any(|p| p == "..");
        let r: Result<(), String> = match &f {
            NameFor::File(_) | NameFor::Dir(_) | NameFor::Path(_) if bad => Err(String::from(t("Das ist kein Dateiname"))),
            NameFor::File(d) => {
                let p = util::join(d, &n);
                self.ws.create(&p, false).map(|()| {
                    self.open(ui, &p);
                })
            }
            NameFor::Dir(d) => {
                let p = util::join(d, &n);
                self.ws.create(&p, true).map(|()| self.ws.reveal(&p))
            }
            NameFor::Path(old) => {
                let to = util::join(util::parent(old), &n);
                if to == *old {
                    Ok(())
                } else {
                    self.ws.rename(old, &to).map(|()| {
                        // open files of it move with it
                        for d in &mut self.docs {
                            if util::below(old, &d.path) {
                                d.path = format!("{to}{}", &d.path[old.len()..]);
                                d.name = String::from(util::file_name(&d.path));
                                d.set_lang(Lang::of_path(&d.path));
                                d.refresh();
                            }
                        }
                        self.ws.reveal(&to);
                    })
                }
            }
            NameFor::Symbol(u, p) => self.rename_symbol(*u, *p, &n),
            NameFor::Condition(u, l) => {
                let jfs = self.doc(*u).is_some_and(|d| d.lang.id == "jfs");
                match if jfs && !n.is_empty() { script::debug::check_expr(&n) } else { Ok(()) } {
                    Err(e) => Err(e),
                    Ok(()) => {
                        if let Some(d) = self.doc_mut(*u) {
                            d.sync_bps();
                            match d.bps.iter_mut().find(|b| b.0 == *l) {
                                Some(b) => b.2 = n.clone(),
                                None => d.bps.push((*l, true, n.clone())),
                            }
                            d.show_bps();
                        }
                        self.bps_changed(*u);
                        Ok(())
                    }
                }
            }
        };
        match r {
            Ok(()) => {
                self.name_open.set(0);
                self.name_for = None;
                if self.want.is_none()
                    && let Some(u) = self.active_uid()
                    && matches!(f, NameFor::Symbol(..) | NameFor::Condition(..))
                {
                    self.want = Some(eid(u, self.g));
                }
            }
            Err(e) => self.name_err = e,
        }
    }

    /// the answer to a question: 1 the first button, 2 the second
    fn answered(&mut self, ui: &mut Ui, k: u32) {
        let Some(a) = self.ask.take() else { return };
        let first = k == 1;
        match a {
            Ask::Close(g, tabs) => {
                let l: Vec<u32> = tabs.iter().filter_map(Tab::doc).collect();
                if !first || self.save_before(ui, Some(&l), Ask::Close(g, tabs.clone())) {
                    self.close(g, tabs, true);
                }
            }
            Ask::Quit => {
                if !first || self.save_before(ui, None, Ask::Quit) {
                    self.leave();
                    ui.quit();
                }
            }
            Ask::Folder(r) => {
                if !first || self.save_before(ui, None, Ask::Folder(r.clone())) {
                    self.open_folder(ui, &r);
                }
            }
            Ask::Discard(p) if first => {
                self.git.discard(&p);
            }
            Ask::Delete(p) if first => {
                if !self.ws.trash(&p) {
                    ui.toast(IB_ERROR, t("Löschen"), &tf("{} ließ sich nicht in den Papierkorb legen", &[util::file_name(&p)]), 0);
                }
            }
            Ask::Revert(u) if first => {
                if let Some(d) = self.doc_mut(u)
                    && let Some(b) = plat::read_file(&d.path)
                {
                    d.reload_bytes(&b);
                }
            }
            _ => {}
        }
    }

    // the changed documents (those of l, else all) saved before something closes them -> true: none is left.  A new
    // file asks for its name first; when it has one, then goes on (picked).  An error ends it: nothing closes
    fn save_before(&mut self, ui: &mut Ui, l: Option<&[u32]>, then: Ask) -> bool {
        let l: Vec<u32> = self.docs.iter().filter(|d| d.dirty() && l.is_none_or(|l| l.contains(&d.uid))).map(|d| d.uid).collect();
        for u in l {
            if self.save(ui, u) {
                continue;
            }
            if self.doc(u).is_some_and(|d| d.path.is_empty()) {
                self.then = Some(then);
            }
            return false;
        }
        true
    }

    fn leave(&mut self) {
        self.dbg.stop();
        self.runner.stop(&mut self.out);
        self.servers.stop();
        self.terms.clear();
    }

    // ---- the session

    const SESSION: &'static str = "config://session.ini";

    fn load_session(&mut self, ui: &mut Ui) {
        let ini = base::Ini::load(Self::SESSION);
        for i in 0..10 {
            let r = ini.get("recent", &format!("{i}")).unwrap_or_default();
            if !r.is_empty() && plat::file_exists(&r) == 2 {
                self.recent.push(String::from(r));
            }
        }
        self.side_w = ini.get_int("layout", "side", 270).clamp(160, 900) as i32;
        self.pan_h = ini.get_int("layout", "panel", 230).clamp(100, 1200) as i32;
        if !self.start.is_empty() || !self.set.get(&settings::SESSION) {
            return;
        }
        let root = ini.get("session", "root").unwrap_or_default();
        if !root.is_empty() && plat::file_exists(&root) == 2 {
            self.open_folder(ui, &root);
        }
        for i in 0..40 {
            let f = ini.get("files", &format!("{i}")).unwrap_or_default();
            if !f.is_empty() && plat::file_exists(&f) == 1 {
                self.open(ui, &f);
            }
        }
        let a = ini.get("session", "active").unwrap_or_default();
        if plat::file_exists(&a) == 1 {
            self.open(ui, &a);
        }
    }

    fn save_session(&mut self) {
        let mut ini = base::Ini::new();
        for (i, r) in self.recent.iter().enumerate() {
            ini.set("recent", &format!("{i}"), r);
        }
        ini.set_int("layout", "side", self.side_w as i64);
        ini.set_int("layout", "panel", self.pan_h as i64);
        ini.set("session", "root", &self.ws.root);
        ini.set("session", "active", &self.active_path());
        let files = self.groups.iter().flat_map(|g| g.tabs.iter()).filter_map(|t| if let Tab::Doc(u) = t { self.doc(*u) } else { None }).filter(|d| !d.path.is_empty());
        for (i, d) in files.enumerate() {
            ini.set("files", &format!("{i}"), &d.path);
        }
        ini.save(Self::SESSION);
        self.set.save();
    }

    // ---- the timer

    fn pace(&self, ui: &Ui) -> u32 {
        let mut p = u32::MAX;
        let mut at = |on: bool, ms: u32| {
            if on {
                p = p.min(ms);
            }
        };
        at(self.ws.walking() || self.search.running, 1);
        at(self.git.busy() || self.runner.running(), 16);
        at(self.git_due.is_some() || self.docs.iter().any(|d| d.due.is_some()), 100);
        at(self.terms.iter().any(|t| t.waits()), 16);
        at(!self.servers.clients.is_empty(), if self.servers.busy() { 40 } else { 150 });
        at(self.dbg.on(), self.dbg.pace());
        at(self.set.get(&settings::AUTOSAVE) && self.docs.iter().any(|d| d.dirty() && !d.path.is_empty()), 300);
        at(self.ws.is_open() && !ui.headless(), 400);
        p
    }

    /// the timer for the next tick, unless an earlier one waits
    pub fn arm(&mut self, ui: &mut Ui) {
        let p = self.pace(ui);
        if p == u32::MAX {
            return;
        }
        let due = ui.now().wrapping_add(p);
        if self.armed.is_none_or(|a| (due.wrapping_sub(a) as i32) < 0) {
            self.armed = Some(due);
            ui.timer(TICK, p);
        }
    }

    fn tick(&mut self, ui: &mut Ui) -> bool {
        let now = ui.now();
        let mut any = self.ws.walk(6);
        // changes on disk: open files, the tree, git
        let mut changed = Vec::new();
        if self.ws.poll(|p| changed.push(String::from(p))) {
            any = true;
            self.git_due.get_or_insert(now.wrapping_add(500));
            self.config_for = None; // (a new launch.json, a Cargo.toml)
            for d in &mut self.docs {
                if changed.is_empty() || changed.contains(&d.path) {
                    d.sync_disk();
                }
            }
        }
        if self.git_due.is_some_and(|g| (now.wrapping_sub(g) as i32) >= 0) {
            self.git_due = None;
            self.git.refresh();
        }
        for d in &mut self.docs {
            any |= d.refresh_due(now);
        }
        any |= self.search.step(&self.docs, 8);
        any |= self.git.poll();
        for (title, text) in core::mem::take(&mut self.git.diffs) {
            self.scratch(&title, &text, Lang::by_id("diff"));
        }
        if let Some(e) = self.git.error.take() {
            ui.toast(IB_ERROR, "Git", &e, 0);
        }
        any |= self.poll_terms();
        if self.runner.running() {
            let json = self.after.is_some();
            let (moved, code) = if json { self.poll_json() } else { self.runner.poll(&mut self.out) };
            any |= moved;
            if let Some(c) = code {
                self.build_ended(ui, c);
            }
        }
        self.servers.on = self.set.get(&settings::SERVERS) && !ui.headless() || plat::env("JFCODE_SERVERS").is_some();
        let root = self.root();
        self.servers.sync(&self.docs, &root, now);
        any |= self.servers.poll(&mut self.docs);
        if !self.servers.answers.is_empty() {
            self.answers(ui);
        }
        any |= self.dbg.poll(now);
        if !self.dbg.v.news.is_empty() {
            self.news(ui);
        }
        // Automatisch speichern
        let rev = self.docs.iter().map(|d| d.code.revision()).sum::<u64>();
        if rev != self.seen_rev {
            self.seen_rev = rev;
            self.edited = now;
        }
        if self.set.get(&settings::AUTOSAVE) && now.wrapping_sub(self.edited) >= 1000 && self.docs.iter().any(|d| d.dirty() && !d.path.is_empty()) {
            self.save_all(ui);
            any = true;
        }
        any
    }

    // a cargo build before the debugger: its JSON lines name the program, they are not shown
    fn poll_json(&mut self) -> (bool, Option<i32>) {
        self.runner.poll_with(&mut self.out, |l| match debug::executable(l) {
            Some(e) => {
                self.exe = Some(e);
                true
            }
            None => l.starts_with("{\"reason\":"),
        })
    }

    // JFScript's messages in the UI language
    fn sync_language(&mut self) {
        let l = i18n::language();
        if self.script_lang != Some(l) {
            self.script_lang = Some(l);
            script::set_language(&i18n::language_code());
        }
    }

    pub fn copy(&self, ui: &mut Ui, s: &str) {
        ui.clip_set(CLIP_TEXT, s.as_bytes());
    }

    fn apply_settings(&mut self, ui: &mut Ui) {
        if self.set_rev == Some(self.set.revision()) {
            return;
        }
        let first = self.set_rev.is_none();
        self.set_rev = Some(self.set.revision());
        // (at the start --theme wins, and a run without a window keeps its own)
        if !(first && (ui.headless() || plat::arg_value("--theme").is_some())) {
            ui.theme_set(match self.set.get(&settings::THEME) {
                1 => 0,
                2 => 1,
                _ => 2,
            });
        }
        ui.code_font_size(self.set.get(&settings::FONT) as f32);
    }

    fn debug_cmd(&mut self, ui: &mut Ui, id: u32) {
        match id {
            c::DEBUG if self.dbg.v.st == St::Paused => self.dbg.cont(),
            c::DEBUG => self.debug(ui, false),
            c::RUN => self.debug(ui, true),
            c::STOP => {
                self.dbg.stop();
                if self.after.take().is_some() {
                    self.runner.stop(&mut self.out);
                }
            }
            c::RESTART => {
                if let Some(cfg) = self.dbg.config.clone() {
                    let plain = self.dbg.plain;
                    // (cargo's build names the program again)
                    let named = cfg.build.as_ref().is_some_and(|b| b.args.iter().any(|a| a.starts_with("--message-format=json")));
                    let program = if named { String::new() } else { cfg.program.clone() };
                    self.begin(ui, Config { program, ..cfg }, plain);
                }
            }
            c::PAUSE => self.dbg.pause(),
            c::OVER => self.dbg.step(Step::Over),
            c::INTO if self.dbg.on() => self.dbg.step(Step::Into),
            c::INTO => {
                // F11 without a program: start it and stop at once
                self.refresh_configs();
                if let Some(cfg) = self.configs.get(self.config.max(0) as usize).cloned() {
                    self.begin(ui, Config { stop_on_entry: true, ..cfg }, false);
                }
            }
            c::OUT => self.dbg.step(Step::Out),
            _ => {}
        }
        self.news(ui);
    }
}

/// a program that turns a text into another (a formatter): its output, or the last line of its errors
fn pipe(program: &str, args: &[&str], cwd: &str, text: &str) -> Result<String, String> {
    let mut p = crate::proc::Proc::start(program, args, cwd, &[])?;
    p.send(text.as_bytes());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let end = plat::time_us() + 4_000_000;
    let mut closed = false;
    loop {
        p.poll(&mut out, &mut err);
        if !closed && p.sent() {
            p.close();
            closed = true;
        }
        if let Some(c) = p.done() {
            return if c == 0 && !out.is_empty() { Ok(String::from_utf8_lossy(&out).into_owned()) } else { Err(tf("{}: {}", &[program, String::from_utf8_lossy(&err).lines().next().unwrap_or("?")])) };
        }
        if plat::time_us() > end {
            p.kill();
            return Err(tf("{} antwortet nicht", &[program]));
        }
        plat::sleep_ms(1);
    }
}

impl App for Code {
    fn init(&mut self, ui: &mut Ui) -> bool {
        use img_core::io::register;
        for (f, c) in [
            (img_core::IMGF_PNG, &img_png::CODEC),
            (img_core::IMGF_JPEG, &img_jpeg::CODEC),
            (img_core::IMGF_GIF, &img_gif::CODEC),
            (img_core::IMGF_BMP, &img_bmp::CODEC),
            (img_core::IMGF_WEBP, &img_webp::CODEC),
        ] {
            register(f, Some(c));
        }
        let f = ui.text.load_mem(include_bytes!("../../../lib/doc_view/assets/DejaVuSansMono.ttf"), 0);
        if f >= 0 {
            ui.mono_font_set(f as u32);
        }
        self.icons = Some(Icons::install(ui));
        self.sync_language();
        self.apply_settings(ui);
        if !ui.headless() {
            self.load_session(ui);
        }
        let start = core::mem::take(&mut self.start);
        for p in &start {
            let p = util::absolute(p);
            match plat::file_exists(&p) {
                2 => self.open_folder(ui, &util::norm(&p)),
                1 => {
                    self.open(ui, &p);
                }
                _ => {
                    // a new file with this name
                    let uid = self.uid();
                    let mut d = Doc::new(uid, util::file_name(&p), "", Lang::of_path(&p));
                    d.path = p;
                    self.docs.push(d);
                    self.show_tab(0, Tab::Doc(uid));
                }
            }
        }
        if self.groups[0].tabs.is_empty() {
            self.show_tab(0, Tab::Welcome);
        }
        true
    }

    fn frame(&mut self, ui: &mut Ui) {
        self.sync_language();
        self.apply_settings(ui);
        if let Some(i) = &self.icons {
            i.update(ui);
        }
        self.window(ui);
        self.arm(ui);
    }

    fn command(&mut self, ui: &mut Ui, id: u32, arg: u32) -> bool {
        let uid = self.active_uid();
        match id {
            UIC_TIMER if arg == TICK => {
                self.armed = None;
                let any = self.tick(ui);
                self.arm(ui);
                return any;
            }
            // a terminal has output, or its shell ended
            UIC_WAKE => return self.poll_terms(),
            UIC_CLOSE => {
                if self.docs.iter().any(|d| d.dirty()) {
                    self.ask = Some(Ask::Quit);
                    self.ask_open.set(1);
                    return true;
                }
                self.leave();
                return false;
            }
            UIC_EXIT => {
                // (an agent's run without a window leaves the user's files, folder and layout alone)
                if !ui.headless() {
                    self.save_session();
                }
                return true;
            }
            UIC_DROP => {
                let l: Vec<String> = ui.drop_list().iter().map(|p| util::norm(p)).collect();
                for p in l {
                    if plat::file_exists(&p) == 2 {
                        self.ask_folder(ui, &p);
                    } else {
                        self.open(ui, &p);
                    }
                }
            }
            c::NEW => self.untitled(),
            c::OPEN => {
                let d = if self.active_path().is_empty() { self.ws.root.clone() } else { String::from(util::parent(&self.active_path())) };
                self.pick(Pick::Open, FD_OPEN | FD_MULTI, &if d.is_empty() { d } else { format!("{d}/") });
            }
            c::OPEN_FOLDER => {
                let r = self.ws.root.clone();
                self.pick(Pick::Folder, FD_FOLDER, &r);
            }
            c::CLOSE_FOLDER => self.ask_folder(ui, ""),
            c::FILE_DONE => self.picked(ui),
            c::SAVE => {
                if let Some(u) = uid {
                    self.save(ui, u);
                }
            }
            c::SAVE_AS => {
                if let Some(d) = self.active().filter(|d| d.is_text()) {
                    let p = if d.path.is_empty() { util::join(&self.ws.root, &d.name) } else { d.path.clone() };
                    self.pick(Pick::SaveAs(d.uid), FD_SAVE, &p);
                }
            }
            c::SAVE_ALL => {
                self.save_all(ui);
            }
            c::REVERT => {
                if let Some((u, dirty)) = self.active().filter(|d| !d.path.is_empty()).map(|d| (d.uid, d.dirty())) {
                    self.ask = Some(Ask::Revert(u));
                    if dirty {
                        self.ask_open.set(1);
                    } else {
                        self.answered(ui, 1);
                    }
                }
            }
            c::CLOSE_TAB => {
                if let Some(x) = self.groups[self.g].tab() {
                    self.close(self.g, alloc::vec![x], false);
                }
            }
            c::REOPEN => {
                if let Some(p) = self.closed.pop() {
                    self.open(ui, &p);
                }
            }
            c::QUIT => {
                if !self.command(ui, UIC_CLOSE, 0) {
                    ui.quit();
                }
            }
            c::UNDO | c::REDO | c::SELECT_ALL | c::COMMENT | c::LINE_UP | c::LINE_DOWN | c::FOLD | c::UNFOLD => {
                if let Some(d) = uid.and_then(|u| self.doc_mut(u)) {
                    match id {
                        c::UNDO => {
                            d.code.undo();
                        }
                        c::REDO => {
                            d.code.redo();
                        }
                        c::SELECT_ALL => {
                            let e = d.code.end();
                            d.code.set_selection(TextSel::new(TextPos { line: 0, byte: 0 }, e));
                        }
                        c::COMMENT => {
                            if !d.lang.comment().is_empty() {
                                d.code.toggle_comment(d.lang.comment());
                            }
                        }
                        c::LINE_UP | c::LINE_DOWN => {
                            d.code.move_lines(if id == c::LINE_UP { -1 } else { 1 });
                        }
                        _ => d.code.fold_all(id == c::FOLD),
                    }
                }
            }
            c::FIND | c::REPLACE => {
                if let Some(d) = self.active().filter(|d| d.is_text()) {
                    let s = d.code.selected_text();
                    let (s, e) = (if s.contains('\n') { String::new() } else { s }, eid(d.uid, self.g));
                    ui.code_find(e, &s, id == c::REPLACE);
                }
            }
            c::FIND_FILES | c::REPLACE_FILES | c::V_SEARCH | c::X_SEARCH => {
                if id != c::V_SEARCH
                    && let Some(s) = self.active().map(|d| d.code.selected_text()).filter(|s| !s.is_empty() && !s.contains('\n'))
                {
                    self.search.query = s;
                }
                if id == c::X_SEARCH {
                    let (p, dir) = self.ws.current();
                    let p = if dir { p } else { String::from(util::parent(&p)) };
                    self.search.include = String::from(self.ws.shown(&p));
                }
                self.search.show_replace |= id == c::REPLACE_FILES;
                (self.side, self.side_on) = (Side::Search, true);
                self.want = Some(crate::side::ID_SEARCH);
            }
            c::FORMAT => {
                if let Some(u) = uid {
                    self.format(u, false);
                }
            }
            c::RENAME | c::DEFINITION => {
                if let Some(d) = self.active().filter(|d| d.is_text()) {
                    let (u, p) = (d.uid, d.code.selection().caret);
                    if id == c::DEFINITION { self.definition(ui, u, p) } else { self.rename_box(ui, u, p) }
                }
            }
            c::PALETTE => self.pal.show(ui, Mode::Any, ">"),
            c::QUICK_OPEN => self.pal.show(ui, Mode::Any, ""),
            c::GOTO_LINE => self.pal.show(ui, Mode::Any, ":"),
            c::GOTO_SYMBOL => self.pal.show(ui, Mode::Any, "@"),
            c::LANGUAGE => self.pal.show(ui, Mode::Lang, ""),
            c::TASK => self.pal.show(ui, Mode::Task, ""),
            c::CONFIG => self.pal.show(ui, Mode::Config, ""),
            c::SIDE => self.side_on = !self.side_on,
            c::PANEL => {
                self.pan_on = !self.pan_on;
                if self.pan_on && self.pan == Pan::Terminal && self.terms.is_empty() {
                    self.new_terminal("");
                }
            }
            c::V_FILES => {
                (self.side, self.side_on) = (Side::Files, true);
                self.want = Some(crate::side::ID_TREE);
            }
            c::V_GIT => {
                (self.side, self.side_on) = (Side::Git, true);
                self.git.refresh();
            }
            c::V_DEBUG => {
                (self.side, self.side_on) = (Side::Debug, true);
                self.refresh_configs();
            }
            c::V_OUTLINE => (self.side, self.side_on) = (Side::Outline, true),
            c::P_PROBLEMS | c::P_OUTPUT | c::P_CONSOLE | c::P_TERMINAL => {
                let p = match id {
                    c::P_PROBLEMS => Pan::Problems,
                    c::P_OUTPUT => Pan::Output,
                    c::P_CONSOLE => Pan::Console,
                    _ => Pan::Terminal,
                };
                // the same key again closes it (a terminal or console only once it has the keyboard)
                let elsewhere = match p {
                    Pan::Terminal => !self.terms.is_empty() && ui.focused() != crate::panel::ID_TERM,
                    Pan::Console => ui.focused() != crate::panel::ID_CONSOLE + 1,
                    _ => false,
                };
                if self.pan_on && self.pan == p && !elsewhere {
                    self.pan_on = false;
                    if let Some(u) = uid {
                        self.want = Some(eid(u, self.g));
                    }
                } else {
                    (self.pan, self.pan_on) = (p, true);
                    if p == Pan::Terminal {
                        if self.terms.is_empty() {
                            self.new_terminal("");
                        }
                        self.want = Some(crate::panel::ID_TERM);
                    } else if p == Pan::Console {
                        self.want = Some(crate::panel::ID_CONSOLE + 1);
                    }
                }
            }
            c::NEW_TERMINAL => self.new_terminal(""),
            c::RUN_SELECTION => {
                // the selection, else the line of the caret
                let s = self.active().filter(|d| d.is_text()).map(|d| if d.code.selection().is_empty() { String::from(d.code.line(d.code.selection().caret.line)) } else { d.code.selected_text() });
                if let Some(s) = s.filter(|s| !s.trim().is_empty()) {
                    if self.terms.is_empty() {
                        self.new_terminal("");
                    }
                    (self.pan, self.pan_on) = (Pan::Terminal, true);
                    if let Some(t) = self.terms.get_mut(self.term).filter(|t| !t.busy()) {
                        t.run(s.trim_end());
                    }
                }
            }
            c::Y_COPY..=c::Y_END => self.term_command(ui, id),
            c::X_TERMINAL => {
                let (p, dir) = self.ws.current();
                self.new_terminal(if dir { &p } else { util::parent(&p) });
            }
            c::SPLIT => {
                if let Some(x) = self.groups[self.g].tab() {
                    self.split = true;
                    self.show_tab(1 - self.g, x);
                }
            }
            c::OTHER_GROUP => {
                if self.split {
                    self.g = 1 - self.g;
                    if let Some(Tab::Doc(u)) = self.groups[self.g].tab() {
                        self.want = Some(eid(u, self.g));
                    }
                }
            }
            c::PREVIEW => {
                if let Some(d) = self.active().filter(|d| matches!(d.lang.id, "markdown" | "html")) {
                    let u = d.uid;
                    if matches!(self.groups[self.g].tab(), Some(Tab::Preview(_))) {
                        self.show_tab(self.g, Tab::Doc(u));
                    } else {
                        self.split = true;
                        let g = self.g;
                        self.show_tab(1 - g, Tab::Preview(u));
                        // the keyboard stays with the text
                        self.g = g;
                        self.want = Some(eid(u, g));
                    }
                }
            }
            c::BIGGER | c::SMALLER | c::NORMAL => {
                let f = self.set.get(&settings::FONT);
                self.set.set(&settings::FONT, if id == c::BIGGER { f + 1 } else if id == c::SMALLER { f - 1 } else { 10 });
            }
            c::THEME => {
                let d = ui.theme_dark();
                self.set.set(&settings::THEME, if d { 1 } else { 2 });
            }
            c::SETTINGS => self.show_tab(self.g, Tab::Settings),
            c::WELCOME => self.show_tab(self.g, Tab::Welcome),
            c::KEYS => self.show_tab(self.g, Tab::Keys),
            c::ABOUT => self.about.set(1),
            c::BACK => self.travel(ui, true),
            c::FORWARD => self.travel(ui, false),
            c::NEXT_TAB | c::PREV_TAB => {
                let g = &self.groups[self.g];
                let n = g.tabs.len();
                if n > 1 {
                    let x = g.tabs[(g.active + if id == c::NEXT_TAB { 1 } else { n - 1 }) % n];
                    self.show_tab(self.g, x);
                }
            }
            c::DEBUG | c::RUN | c::STOP | c::RESTART | c::PAUSE | c::OVER | c::INTO | c::OUT => self.debug_cmd(ui, id),
            c::BREAKPOINT | c::BP_CONDITION => {
                if let Some(d) = uid.and_then(|u| self.doc_mut(u)).filter(|d| d.is_text() && !d.scratch) {
                    let (u, l) = (d.uid, d.code.selection().caret.line);
                    if id == c::BREAKPOINT {
                        d.toggle_bp(l);
                        self.bps_changed(u);
                    } else {
                        d.sync_bps();
                        let old = d.bps.iter().find(|b| b.0 == l).map_or(String::new(), |b| b.2.clone());
                        self.ask_name(ui, NameFor::Condition(u, l), &old);
                    }
                }
            }
            c::NO_BREAKPOINTS => {
                let l: Vec<u32> = self.docs.iter().filter(|d| !d.bps.is_empty()).map(|d| d.uid).collect();
                for u in l {
                    if let Some(d) = self.doc_mut(u) {
                        d.bps.clear();
                        d.show_bps();
                    }
                    self.bps_changed(u);
                }
            }
            c::BUILD => {
                self.detect();
                match self.tasks.iter().find(|t| t.group == TaskGroup::Build).cloned() {
                    Some(k) => {
                        self.run_task(ui, k);
                    }
                    None => self.pal.show(ui, Mode::Task, ""),
                }
            }
            c::TASK_AGAIN => match self.last_task.clone() {
                Some(k) => {
                    self.run_task(ui, k);
                }
                None => self.pal.show(ui, Mode::Task, ""),
            },
            c::TASK_STOP => self.runner.stop(&mut self.out),
            c::NAME_DONE => self.name_done(ui),
            c::ANSWER => self.answered(ui, arg),
            c::OPEN_ROW => {
                let (p, dir) = self.ws.current();
                if !dir {
                    self.open(ui, &p);
                    if arg == 1 {
                        self.want = None;
                    }
                }
            }
            c::X_OPEN => {
                let (p, dir) = self.ws.current();
                if dir {
                    let k = crate::ws::key(&p);
                    if !self.ws.tree.expanded.remove(&k) {
                        self.ws.tree.expanded.insert(k);
                    }
                    self.ws.touch();
                } else {
                    self.open(ui, &p);
                }
            }
            c::X_NEW_FILE | c::X_NEW_DIR => {
                if self.ws.is_open() {
                    let (p, dir) = self.ws.current();
                    let d = if dir { p } else { String::from(util::parent(&p)) };
                    self.ask_name(ui, if id == c::X_NEW_FILE { NameFor::File(d) } else { NameFor::Dir(d) }, "");
                }
            }
            c::X_RENAME => {
                let (p, _) = self.ws.current();
                if p != self.ws.root {
                    let n = String::from(util::file_name(&p));
                    self.ask_name(ui, NameFor::Path(p), &n);
                }
            }
            c::X_DELETE => {
                let (p, _) = self.ws.current();
                if p != self.ws.root {
                    self.ask = Some(Ask::Delete(p));
                    self.ask_open.set(1);
                }
            }
            c::X_COPY_PATH => {
                let p = self.ws.current().0;
                self.copy(ui, &p);
            }
            c::X_COPY_REL => {
                let p = self.ws.current().0;
                self.copy(ui, self.ws.shown(&p));
            }
            c::X_COLLAPSE => self.ws.collapse(),
            c::X_REFRESH => {
                self.ws.refresh();
                self.ws.rescan();
                self.git.refresh();
            }
            c::T_CLOSE | c::T_OTHERS | c::T_RIGHT | c::T_ALL => {
                let (g, i) = self.menu_tab;
                let all = self.groups[g].tabs.clone();
                let l = all.iter().enumerate().filter(|(k, _)| match id {
                    c::T_CLOSE => *k == i,
                    c::T_OTHERS => *k != i,
                    c::T_RIGHT => *k > i,
                    _ => true,
                });
                self.close(g, l.map(|x| *x.1).collect(), false);
            }
            c::T_COPY_PATH | c::T_REVEAL => {
                let (g, i) = self.menu_tab;
                if let Some(Tab::Doc(u)) = self.groups[g].tabs.get(i).copied()
                    && let Some(p) = self.doc(u).map(|d| d.path.clone())
                {
                    if id == c::T_COPY_PATH {
                        self.copy(ui, &p);
                    } else {
                        (self.side, self.side_on) = (Side::Files, true);
                        self.ws.reveal(&p);
                    }
                }
            }
            x if (c::RECENT..c::RECENT + 10).contains(&x) => {
                if let Some(r) = self.recent.get((x - c::RECENT) as usize).cloned() {
                    self.ask_folder(ui, &r);
                }
            }
            _ => return false,
        }
        ui.repass();
        true
    }
}

impl Code {
    pub fn new_terminal(&mut self, dir: &str) {
        let d = if !dir.is_empty() {
            String::from(dir)
        } else if self.ws.is_open() {
            self.ws.root.clone()
        } else {
            util::norm(&plat::cwd())
        };
        self.term_n += 1;
        let shell = self.set.get(&settings::SHELL);
        self.terms.push(Term::new(&d, self.term_n, &shell));
        self.term = self.terms.len() - 1;
        (self.pan, self.pan_on) = (Pan::Terminal, true);
        self.want = Some(crate::panel::ID_TERM);
    }

    // output of the terminals onto their screens; a shell that ended by itself takes its terminal along
    fn poll_terms(&mut self) -> bool {
        let mut any = false;
        for t in &mut self.terms {
            any |= t.poll();
        }
        while let Some(i) = self.terms.iter().position(|t| t.end == Some(0)) {
            self.end_terminal(i);
        }
        any
    }

    pub fn end_terminal(&mut self, i: usize) {
        if i >= self.terms.len() {
            return;
        }
        self.terms.remove(i);
        if self.term > i || self.term >= self.terms.len() {
            self.term = self.term.saturating_sub(1);
        }
        if self.terms.is_empty() && self.pan == Pan::Terminal {
            self.pan_on = false;
            if let Some(u) = self.active_uid() {
                self.want = Some(eid(u, self.g));
            }
        } else if self.pan == Pan::Terminal {
            self.want = Some(crate::panel::ID_TERM);
        }
    }

    fn term_command(&mut self, ui: &mut Ui, id: u32) {
        if id == c::Y_END {
            return self.end_terminal(self.term);
        }
        let Some(t) = self.terms.get_mut(self.term) else { return };
        match id {
            c::Y_COPY => {
                let s = t.st.selected_text();
                if !s.is_empty() {
                    ui.clip_set(CLIP_TEXT, s.as_bytes());
                }
            }
            c::Y_PASTE => {
                if let Some(b) = ui.clip_get(CLIP_TEXT) {
                    t.st.paste(&String::from_utf8_lossy(&b));
                    t.flush();
                }
            }
            c::Y_ALL => t.st.select_all(),
            c::Y_FIND => t.st.find_open(),
            _ => t.st.clear(),
        }
        if id != c::Y_FIND {
            self.want = Some(crate::panel::ID_TERM);
        }
    }

    /// Ctrl+click in a terminal: the address opens in the browser, the file at its line in the editor
    pub fn open_place(&mut self, ui: &mut Ui, link: Option<&str>, text: &str, at: usize) {
        use crate::term::{Place, place_at};
        let cwd = self.terms.get(self.term).map_or(String::new(), |t| t.cwd());
        let web = |s: &str| ["http://", "https://", "mailto:"].iter().any(|p| s.starts_with(p));
        let file;
        let place = match link {
            Some(l) if web(l) => Some(Place::Url(l)),
            Some(l) if l.starts_with("file://") => {
                file = util::path_of_uri(l);
                Some(Place::File(&file, 0, 0))
            }
            Some(_) => None, // (no other kind of address from a program)
            None => place_at(text, at),
        };
        match place {
            Some(Place::Url(u)) => {
                ui.open_url(u);
            }
            Some(Place::File(p, line, col)) => {
                let home = p.strip_prefix("~/").and_then(|r| Some(util::join(&util::norm(&plat::env("HOME")?), r)));
                let p = home.as_deref().unwrap_or(p);
                let found = [cwd.as_str(), self.ws.root.as_str()].into_iter().map(|d| crate::tasks::file_from(d, p)).find(|f| plat::file_exists(f) == 1);
                if let Some(f) = found {
                    // (the column counts characters)
                    let byte = |d: &Doc| if line > 0 { d.code.line(line - 1).char_indices().nth(col.max(1) - 1).map_or(0, |c| c.0) } else { 0 };
                    let b = match self.docs.iter().find(|d| d.path == f) {
                        Some(d) => byte(d),
                        None => self.open(ui, &f).and_then(|u| self.doc(u)).map_or(0, byte),
                    };
                    self.goto(ui, &f, line.saturating_sub(1), b, true);
                }
            }
            None => {}
        }
    }

    pub fn rename_box(&mut self, ui: &mut Ui, uid: u32, p: TextPos) {
        let Some(d) = self.doc(uid) else { return };
        let line = d.code.line(p.line);
        let (a, b) = util::word_at(line, p.byte);
        if a == b {
            return;
        }
        let w = String::from(&line[a..b]);
        self.ask_name(ui, NameFor::Symbol(uid, p), &w);
    }
}

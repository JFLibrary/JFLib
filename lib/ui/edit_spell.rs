// edit_spell -- spell checking in text boxes and rich-text editors (edit.rs includes it as
// `spellbox`)
//
//   TB_SPELL (cap_flags of textbox, TB_MULTI too)   the box checks its words: a red wavy line
//        under misspelled ones; a right click on one (or the menu key / Shift+F10 with the
//        caret in it) opens a menu: up to 5 suggestions (a click replaces the word, one undo
//        step), "Zum Wörterbuch hinzufügen" (the personal word list), "Ignorieren" (this
//        session).  Password, read-only and digit boxes are never checked.  The app's own
//        context_menu() for the box still opens on words that are not marked.
//        Suggestions take a while with large dictionaries (a long German compound up to a
//        few tenths of a second): Hunspell's are made on a worker (plat::Job), the menu opens
//        at once with "Vorschläge werden gesucht …" and fills when they are there (E_WAKE; a
//        menu opened with a key then focuses the first one).  The system's checker answers
//        on the UI thread.
//   RT_SPELL (flags of richtext, JD20)   the same in a rich-text editor, each run of the text
//        checked in its language (Fmt::lang; "" the UI's language below): one checker per
//        language side by side, loaded as the UI's own is; the menu's choice is an undo step of
//        the document
//   spell_enable(on)            the switch for the whole UI (default on; off: no marks)
//   spell_language(tag)         the language, a BCP 47 tag; "" (default) = the user's
//                               languages (i18n::user_languages), the first with a checker
//   spell_sources(SRC_*)        where checkers come from (spell crate; 0 = the default:
//                               everything in window mode, only app:// in headless runs)
//   spell_suggest_async(on)     suggestions on a worker (default: window mode yes, headless
//                               no, so scripts stay synchronous; a script that switches it on
//                               sees the menu waiting, and its `sync` waits for them)
//   spell_set(speller)          the app's own checker (spell::Speller) for the UI's language
//   spell_set_for(tag, speller) (JD20) the app's own checker for a language; a bare language
//                               ("de") serves each of its regions (an app's own dictionaries,
//                               a test's)
//   spell_options(opts)         (JD20) the exceptions of every check (spell::Opts: UPPER
//                               words, words with digits, addresses; repeated words marked,
//                               their menu offers "Wiederholtes Wort löschen")
//   speller() -> Option<&mut Speller>   the checker in use (None while loading, or none);
//                               loads it when no box asked for it yet
//   spell_for(tag) -> Option<&mut Speller>   (JD20) the checker of a language ("": the UI's),
//                               loaded the same way (None while it loads, or when there is none)
//   spell_state() -> SPELL_*    OFF (switched off / not asked yet), LOADING, READY, NONE;
//                               spell_state_for(tag) the same for a language
//   spell_errors(id) -> ranges  the marked byte ranges of box id as last checked (of the
//                               window being built when it has the box; else the first window's,
//                               the main window first, that checked one); of a RT_SPELL
//                               editor: byte ranges into its RichDoc::text()
//
// Checking: a box checks when its text changed (a hash of it) or the checker or its word
// lists did; word results are cached in the Speller, so typing re-checks only new words.  In
// window mode at most BUDGET new words and BUDGET_US of checking per frame (one word at
// least; the rest on the timer UIT_SPELL: a long German compound may take milliseconds),
// headless all at once.  The word being typed (the caret at its end while typing) is marked
// only once the caret leaves it.  The results are kept per window (WinParts::spell): a box of the
// same id in two windows is checked by itself, and its menu opens in its own window.  An
// editor checks a paragraph again when its version or a checker changed.
// Loading: window mode the system's checker on the UI thread,
// Hunspell files on a worker (plat::Job; no marks until it is read), the personal word list
// in config://spell (spell::personal_path); headless runs read app:// dictionaries at once
// and keep the personal list in memory, so scripts never depend on the machine.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use rt::sync::SpinLock;
use spell::{Dictionary, Opts, Source, Speller, Suggester, Token, SRC_ALL, SRC_APP};

use crate::consts::*;
use crate::ed_core::{TextPos, TextSel};
use crate::i18n;
use crate::keys::*;
use crate::rich_doc::RichDoc;
use crate::Ui;

const BUDGET: u32 = 200; // new words checked per frame (window mode)
const BUDGET_US: u64 = 6000; // ... and the time for them
const SUG_SHOWN: usize = 5;
const BOXES_MAX: usize = 64; // boxes whose results are kept (then the ones not drawn lately go)
const MOD3: u32 = MOD_SHIFT | MOD_CTRL | MOD_ALT;
const OWN_MAIN: &str = "*"; // the key of spell_set's checker

/// a mark: byte range, a repeated word (not a misspelled one)
type Bad = (usize, usize, bool);

/// the results of one box
#[derive(Default)]
struct BoxSpell {
    hash: u64,
    generation: u32,
    rev: u32,
    toks: Vec<Token>,
    next: usize, // the next token to check
    bad: Vec<Bad>,
    seen: u32,
}

/// (JD20) the results of a paragraph of a rich-text editor: its version, complete, the marks
/// with the key of their language's checker
#[derive(Default, Clone)]
struct ParaSpell {
    ver: u32,
    done: bool,
    marks: Vec<(usize, usize, bool, String)>,
}

/// (JD20) the results of a rich-text editor
#[derive(Default)]
struct RichSpell {
    generation: u32,
    rev: u32,
    paras: Vec<ParaSpell>,
    // where each paragraph starts in RichDoc::text()
    starts: Vec<usize>,
    seen: u32,
}

/// the open suggestion menu
struct Menu {
    /// the box and its window
    id: u32,
    win: u32,
    pid: u32, // its popup
    start: usize,
    end: usize,
    word: String,
    sugs: Vec<String>,
    wait: u32,                    // the suggestion job it waits for (0: sugs are there)
    add_row: u32,                 // the id of its row "Zum Wörterbuch hinzufügen"
    kbd: bool,                    // opened with a key: anchored below the word
    rect: [i32; 4],               // the word (px)
    caret: Option<(usize, usize)>, // the box's caret and anchor when it had the focus
    /// (JD20) a repeated word; the key of the checker; the paragraph of a rich-text editor
    repeated: bool,
    lang: String,
    line: Option<usize>,
}

enum Act {
    Use(usize),
    Add,
    Ignore,
    DeleteRepeated,
}

/// a dictionary read on a worker: (load number, the dictionary, its language, the personal list)
type Loaded = (u32, Option<Dictionary>, String);

/// suggestions made on a worker: (the job the menu waits for, its result)
type Sugs = (u32, Option<Vec<String>>);

/// the boxes and editors of one window (WinParts::spell): their results by id
#[derive(Default)]
pub(crate) struct W {
    boxes: BTreeMap<u32, BoxSpell>,
    rich: BTreeMap<u32, RichSpell>,
}

/// (JD20) the checker of one language
struct One {
    state: u32,
    speller: Option<Speller>,
    /// the app's (spell_set / spell_set_for): kept when the sources change
    own: bool,
    load: u32,
    job: Option<plat::Job>,
    slot: Arc<SpinLock<Option<Loaded>>>,
}

impl One {
    fn new(state: u32) -> One {
        One { state, speller: None, own: false, load: 0, job: None, slot: Arc::new(SpinLock::new(None)) }
    }
}

pub(crate) struct S {
    off: bool,
    lang: String,
    sources: u32,
    /// the checkers by language key (norm(tag); OWN_MAIN: spell_set's)
    langs: BTreeMap<String, One>,
    /// the key the UI's language resolved to (None: not yet; "": none)
    main: Option<String>,
    generation: u32,
    loads: u32, // loads started (their numbers)
    budget: u32,
    budget_frame: u32,
    budget_until: u64, // plat::time_us() when the frame's checking time is up
    menu: Option<Menu>,
    sug_async: Option<bool>, // spell_suggest_async (None: the default of the mode)
    sug_n: u32,              // number of the suggestion job started last
    sug_jobs: Vec<plat::Job>,
    sug_slot: Arc<SpinLock<Sugs>>,
    opts: Opts,
}

impl Default for S {
    fn default() -> S {
        S {
            off: false,
            lang: String::new(),
            sources: 0,
            langs: BTreeMap::new(),
            main: None,
            generation: 0,
            loads: 0,
            budget: 0,
            budget_frame: 0,
            budget_until: 0,
            menu: None,
            sug_async: None,
            sug_n: 0,
            sug_jobs: Vec::new(),
            sug_slot: Arc::new(SpinLock::new((0, None))),
            opts: Opts::default(),
        }
    }
}

// a language tag as a key: lower case, '-' ("de_DE" -> "de-de")
fn norm(tag: &str) -> String {
    tag.trim().replace('_', "-").to_ascii_lowercase()
}

// the primary language of a key ("de-de" -> "de")
fn primary(key: &str) -> &str {
    key.split('-').next().unwrap_or("")
}

impl S {
    // the checkers are due again (sources); the app's own stay, loads still running are let
    // finish and dropped
    fn reset(&mut self) {
        self.langs.retain(|_, o| o.own);
        self.main = None;
        self.generation = self.generation.wrapping_add(1);
        self.menu = None;
    }

    // the key that serves a tag: the app's own for it or for its language, else the tag's
    fn key_for(&self, tag: &str) -> String {
        let k = norm(tag);
        if self.langs.get(&k).is_some_and(|o| o.own) {
            return k;
        }
        let p = primary(&k);
        if p != k && self.langs.get(p).is_some_and(|o| o.own) {
            return String::from(p);
        }
        k
    }

    // the checker of a key, when it is ready
    fn ready(&mut self, key: &str) -> Option<&mut Speller> {
        self.langs.get_mut(key).and_then(|o| o.speller.as_mut())
    }

    fn state_of(&self, key: &str) -> u32 {
        self.langs.get(key).map_or(SPELL_OFF, |o| o.state)
    }

    // the revisions of every checker (results depend on them)
    fn revs(&self) -> u32 {
        self.langs.values().filter_map(|o| o.speller.as_ref()).fold(0u32, |a, s| a.wrapping_mul(31).wrapping_add(s.revision()))
    }

    // make the suggestions for word on a worker -> the number of the job (plat::wake() when
    // done); a job still busy with an earlier word is let finish, its result dropped
    fn sug_start(&mut self, sg: Suggester, word: &str) -> u32 {
        self.sug_n = self.sug_n.wrapping_add(1).max(1);
        let n = self.sug_n;
        *self.sug_slot.lock() = (n, None);
        let i = match self.sug_jobs.iter().position(|j| j.done()) {
            Some(i) => i,
            None => {
                self.sug_jobs.push(plat::Job::default());
                self.sug_jobs.len() - 1
            }
        };
        let slot = self.sug_slot.clone();
        let w = String::from(word);
        let job = &mut self.sug_jobs[i];
        job.set(1, move |_, _| {
            if slot.lock().0 != n {
                return; // another word was asked for before this one started
            }
            let v = sg.suggest(&w, SUG_SHOWN);
            let mut g = slot.lock();
            if g.0 == n {
                g.1 = Some(v);
            }
        });
        job.start();
        n
    }
}

// FNV-1a of a text (its revision)
fn fnv(b: &[u8]) -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    for &c in b {
        h = (h ^ c as u64).wrapping_mul(0x0000_0100_0000_01B3);
    }
    h
}

impl Ui {
    /// the spell checking switch for every TB_SPELL box and RT_SPELL editor (default on)
    pub fn spell_enable(&mut self, on: bool) {
        let s = &mut self.m.edit.spell;
        if s.off == on {
            s.off = !on;
            s.menu = None;
            self.repass();
        }
    }

    /// the language of the checker: a BCP 47 tag ("de-DE"), "" = the user's languages
    pub fn spell_language(&mut self, tag: &str) {
        let s = &mut self.m.edit.spell;
        if s.lang != tag {
            s.lang = String::from(tag);
            s.langs.remove(OWN_MAIN);
            s.main = None;
            s.generation = s.generation.wrapping_add(1);
            s.menu = None;
            self.repass();
        }
    }

    /// where checkers come from (spell::SRC_*; 0 = the default, see the module header)
    pub fn spell_sources(&mut self, sources: u32) {
        let s = &mut self.m.edit.spell;
        if s.sources != sources {
            s.sources = sources;
            s.reset();
            self.repass();
        }
    }

    /// use the app's own checker for the UI's language
    pub fn spell_set(&mut self, mut sp: Speller) {
        let s = &mut self.m.edit.spell;
        sp.set_options(s.opts);
        let mut o = One::new(SPELL_READY);
        o.speller = Some(sp);
        o.own = true;
        s.langs.insert(String::from(OWN_MAIN), o);
        s.main = Some(String::from(OWN_MAIN));
        s.generation = s.generation.wrapping_add(1);
        s.menu = None;
        self.repass();
    }

    /// (JD20) use the app's own checker for a language tag; a bare language ("de") serves
    /// each of its regions
    pub fn spell_set_for(&mut self, tag: &str, mut sp: Speller) {
        let s = &mut self.m.edit.spell;
        sp.set_options(s.opts);
        let mut o = One::new(SPELL_READY);
        o.speller = Some(sp);
        o.own = true;
        s.langs.insert(norm(tag), o);
        if s.main.as_deref() != Some(OWN_MAIN) {
            s.main = None;
        }
        s.generation = s.generation.wrapping_add(1);
        s.menu = None;
        self.repass();
    }

    /// (JD20) the exceptions of every check (spell::Opts; default Opts::default())
    pub fn spell_options(&mut self, opts: Opts) {
        let s = &mut self.m.edit.spell;
        if s.opts != opts {
            s.opts = opts;
            for o in s.langs.values_mut() {
                if let Some(sp) = o.speller.as_mut() {
                    sp.set_options(opts);
                }
            }
            s.generation = s.generation.wrapping_add(1);
            self.repass();
        }
    }

    /// suggestions on a worker: on / off (default: on in window mode, off in headless runs)
    pub fn spell_suggest_async(&mut self, on: bool) {
        self.m.edit.spell.sug_async = Some(on);
    }

    /// SPELL_OFF / SPELL_LOADING / SPELL_READY / SPELL_NONE
    pub fn spell_state(&self) -> u32 {
        let s = &self.m.edit.spell;
        if s.off {
            return SPELL_OFF;
        }
        match s.main.as_deref() {
            None => SPELL_OFF,
            Some("") => SPELL_NONE,
            Some(k) => s.state_of(k),
        }
    }

    /// (JD20) the state of the checker of a language ("": the UI's); SPELL_OFF while nothing
    /// asked for it
    pub fn spell_state_for(&self, tag: &str) -> u32 {
        let s = &self.m.edit.spell;
        if tag.is_empty() || s.off {
            return self.spell_state();
        }
        s.state_of(&s.key_for(tag))
    }

    /// the checker in use (None while it loads or when there is none)
    pub fn speller(&mut self) -> Option<&mut Speller> {
        self.spell_ensure();
        let s = &mut self.m.edit.spell;
        let k = s.main.clone()?;
        s.ready(&k)
    }

    /// (JD20) the checker of a language ("": the UI's), loaded as the UI's own is (None while
    /// it loads or when there is none)
    pub fn spell_for(&mut self, tag: &str) -> Option<&mut Speller> {
        if tag.is_empty() {
            return self.speller();
        }
        if self.m.edit.spell.off {
            return None;
        }
        let k = self.m.edit.spell.key_for(tag);
        self.spell_one(&k, tag);
        self.m.edit.spell.ready(&k)
    }

    /// the marked byte ranges of text box id, as last checked (none while switched off); of a
    /// RT_SPELL editor: ranges into its RichDoc::text()
    pub fn spell_errors(&self, id: u32) -> Vec<(usize, usize)> {
        let s = &self.m.edit.spell;
        if s.off {
            return Vec::new();
        }
        let g = s.generation;
        let p = self.wp_query(|p| p.spell.boxes.get(&id).is_some_and(|b| b.generation == g) || p.spell.rich.get(&id).is_some_and(|r| r.generation == g));
        let Some(p) = p else { return Vec::new() };
        if let Some(b) = p.spell.boxes.get(&id).filter(|b| b.generation == g) {
            if s.main.as_deref().is_none_or(|k| s.langs.get(k).is_none_or(|o| o.speller.is_none())) {
                return Vec::new();
            }
            return b.bad.iter().map(|m| (m.0, m.1)).collect();
        }
        let Some(r) = p.spell.rich.get(&id).filter(|r| r.generation == g) else { return Vec::new() };
        let mut out = Vec::new();
        for (i, ps) in r.paras.iter().enumerate() {
            let base = r.starts.get(i).copied().unwrap_or(0);
            out.extend(ps.marks.iter().map(|m| (base + m.0, base + m.1)));
        }
        out
    }

    // the personal word list of a checker: config:// in window mode, memory headless
    fn spell_personal(&self, sp: &mut Speller) {
        if !self.headless {
            let p = spell::personal_path(sp.language());
            sp.set_personal_file(Some(&p));
        }
    }

    // finished loads reach their checkers (one started before the last reset is dropped)
    fn spell_poll_loads(&mut self) {
        let keys: Vec<String> = self.m.edit.spell.langs.iter().filter(|(_, o)| o.state == SPELL_LOADING).map(|(k, _)| k.clone()).collect();
        for k in keys {
            let r = match self.m.edit.spell.langs.get(&k) {
                Some(o) => o.slot.lock().take(),
                None => continue,
            };
            let Some((n, dict, lang)) = r else { continue };
            if self.m.edit.spell.langs.get(&k).is_none_or(|o| o.load != n) {
                continue;
            }
            match dict {
                Some(d) => {
                    let mut sp = Speller::with_dictionary(d, &lang);
                    self.spell_personal(&mut sp);
                    self.spell_ready(&k, sp);
                }
                None => {
                    if let Some(o) = self.m.edit.spell.langs.get_mut(&k) {
                        o.state = SPELL_NONE;
                    }
                }
            }
            self.repass();
        }
    }

    // the sources of this run
    fn spell_src(&self) -> u32 {
        let s = &self.m.edit.spell;
        if s.sources != 0 {
            s.sources
        } else if self.headless {
            SRC_APP
        } else {
            SRC_ALL
        }
    }

    // the checker of key (for tag): found and loaded (see the module header)
    fn spell_one(&mut self, key: &str, tag: &str) {
        self.spell_poll_loads();
        if self.m.edit.spell.state_of(key) != SPELL_OFF {
            return; // loading (the job wakes the UI), ready or none
        }
        let found = spell::find(tag, self.spell_src());
        self.spell_load(key, found);
    }

    // load the checker of a source under key
    fn spell_load(&mut self, key: &str, found: Option<Source>) {
        let headless = self.headless;
        match found {
            None => {
                self.m.edit.spell.langs.insert(String::from(key), One::new(SPELL_NONE));
            }
            Some(Source::System(t)) => match Speller::from_source(&Source::System(t)) {
                Some(mut sp) => {
                    self.spell_personal(&mut sp);
                    self.spell_ready(key, sp);
                }
                None => {
                    self.m.edit.spell.langs.insert(String::from(key), One::new(SPELL_NONE));
                }
            },
            Some(Source::Hunspell { aff, dic, lang, .. }) => {
                if headless {
                    match Dictionary::load(&aff, &dic) {
                        Some(d) => {
                            let mut sp = Speller::with_dictionary(d, &lang);
                            self.spell_personal(&mut sp);
                            self.spell_ready(key, sp);
                        }
                        None => {
                            self.m.edit.spell.langs.insert(String::from(key), One::new(SPELL_NONE));
                        }
                    }
                    return;
                }
                // window mode: read the files on a worker, plat::wake() when done
                let s = &mut self.m.edit.spell;
                s.loads = s.loads.wrapping_add(1);
                let mut o = One::new(SPELL_LOADING);
                o.load = s.loads;
                let (n, slot) = (o.load, o.slot.clone());
                let mut job = plat::Job::default();
                job.set(1, move |_, _| {
                    let d = Dictionary::load(&aff, &dic);
                    *slot.lock() = Some((n, d, lang.clone()));
                });
                job.start();
                o.job = Some(job);
                s.langs.insert(String::from(key), o);
            }
        }
    }

    // the UI's checker: its language resolved, found and loaded
    fn spell_ensure(&mut self) {
        if self.m.edit.spell.off {
            return;
        }
        self.spell_poll_loads();
        if self.m.edit.spell.main.is_some() {
            return;
        }
        let s = &self.m.edit.spell;
        let tags: Vec<String> = if s.lang.is_empty() { i18n::user_languages() } else { alloc::vec![s.lang.clone()] };
        let sources = self.spell_src();
        for t in &tags {
            let k = self.m.edit.spell.key_for(t);
            if self.m.edit.spell.langs.get(&k).is_some_and(|o| o.own || o.state != SPELL_NONE) {
                self.m.edit.spell.main = Some(k);
                return;
            }
            if let Some(src) = spell::find(t, sources) {
                self.m.edit.spell.main = Some(k.clone());
                self.spell_load(&k, Some(src));
                return;
            }
        }
        self.m.edit.spell.main = Some(String::new());
    }

    fn spell_ready(&mut self, key: &str, mut sp: Speller) {
        let s = &mut self.m.edit.spell;
        sp.set_options(s.opts);
        let o = s.langs.entry(String::from(key)).or_insert_with(|| One::new(SPELL_READY));
        o.speller = Some(sp);
        o.state = SPELL_READY;
        s.generation = s.generation.wrapping_add(1);
    }

    // the budget of this frame (window mode)
    fn spell_budget(&mut self) {
        let (headless, frame) = (self.headless, self.frame);
        let s = &mut self.m.edit.spell;
        if s.budget_frame != frame {
            s.budget_frame = frame;
            s.budget = if headless { u32::MAX } else { BUDGET };
            s.budget_until = if headless { u64::MAX } else { plat::time_us() + BUDGET_US };
        }
    }

    /// (edit.rs) the text box being built checks its text -> marks can be drawn
    pub(super) fn spell_scan(&mut self, id: u32) -> bool {
        let flags = self.m.edit.tb_flags;
        if flags & TB_SPELL == 0 || flags & (TB_PASSWORD | TB_READONLY | TB_DIGITS) != 0 || self.m.edit.spell.off {
            return false;
        }
        self.spell_ensure();
        self.spell_budget();
        let frame = self.frame;
        let e = &mut self.m.edit;
        let s = &mut e.spell;
        let boxes = &mut self.wp.spell.boxes;
        let Some(key) = s.main.clone() else { return false };
        let generation = s.generation;
        let Some(sp) = s.langs.get_mut(&key).and_then(|o| o.speller.as_mut()) else { return false };
        let Ok(text) = core::str::from_utf8(&e.buf) else { return false };
        let h = fnv(text.as_bytes());
        let b = boxes.entry(id).or_default();
        if b.hash != h || b.generation != generation || b.rev != sp.revision() || b.seen == 0 {
            b.hash = h;
            b.generation = generation;
            b.rev = sp.revision();
            b.toks = sp.tokens(text);
            b.next = 0;
            b.bad.clear();
        }
        let done = b.next >= b.toks.len();
        while b.next < b.toks.len() {
            let t = b.toks[b.next];
            if sp.cached(&text[t.start..t.end]).is_none() {
                if s.budget == 0 || (s.budget < BUDGET && plat::time_us() >= s.budget_until) {
                    break;
                }
                s.budget -= 1;
            }
            b.bad.extend(sp.token_errors(text, &t).into_iter().map(|(a, z)| (a, z, false)));
            b.next += 1;
        }
        // (JD20) the repeated words once every word is checked
        if !done && b.next >= b.toks.len() && sp.options().repeated {
            let marks = sp.errors(text);
            b.bad = marks.into_iter().map(|m| (m.start, m.end, m.repeated)).collect();
        }
        b.seen = frame.max(1);
        let pending = b.next < b.toks.len();
        if boxes.len() > BOXES_MAX {
            boxes.retain(|k, b| *k == id || frame.wrapping_sub(b.seen) < 600);
        }
        if pending {
            self.timer(UIT_SPELL, 16);
        }
        true
    }

    /// (edit.rs) the marks of box id between the text indexes ls..le of a line whose first
    /// character is at x (baseline tb_base, the box's font)
    pub(super) fn spell_draw(&mut self, id: u32, x: i32, ls: usize, le: usize, editing: bool) {
        let Some(b) = self.wp.spell.boxes.get(&id) else { return };
        let spans: Vec<(usize, usize)> = b.bad.iter().filter(|r| r.1 > ls && r.0 < le).map(|r| (r.0, r.1)).collect();
        if spans.is_empty() {
            return;
        }
        // the word being typed stays unmarked
        let e = &self.m.edit;
        let typing = if editing && e.ed_merge && e.ed_caret == e.ed_anchor { Some(e.ed_caret) } else { None };
        let base = e.tb_base;
        let c = self.color(T_CRIT);
        self.draw_color(c);
        for (a, z) in spans {
            if typing == Some(z) {
                continue;
            }
            let (a0, z0) = (a.max(ls), z.min(le));
            let x0 = x.wrapping_add(self.text.caret_x(&self.m.edit.buf[ls..], a0 - ls));
            let x1 = x.wrapping_add(self.text.caret_x(&self.m.edit.buf[ls..], z0 - ls));
            let (x0, x1) = (x0.min(x1), x0.max(x1)); // a right-to-left word: its start on the right
            self.spell_wave(x0, x1, base);
            let (lh, win) = (self.dp(20), self.uiw_cur);
            if let Some(m) = self.m.edit.spell.menu.as_mut() {
                if m.id == id && m.win == win && m.start == a && m.line.is_none() {
                    m.rect = [x0, base - lh * 3 / 4, (x1 - x0).max(1), lh];
                }
            }
        }
    }

    // a wavy line from x0 to x1 below the baseline y (px)
    pub(crate) fn spell_wave(&mut self, x0: i32, x1: i32, y: i32) {
        let hp = self.dp(2).max(2); // half a wave
        let amp = self.dp(2).max(2);
        let y0 = y + self.dp(2);
        let w = self.dp(1).max(1) << 8;
        let mut x = x0;
        let mut up = false;
        while x < x1 {
            let nx = (x + hp).min(x1);
            let (ya, yb) = if up { (y0 + amp, y0) } else { (y0, y0 + amp) };
            self.draw_line(x << 8, (ya << 8) + 128, nx << 8, (yb << 8) + 128, w);
            x = nx;
            up = !up;
        }
    }

    // the popup id of box id's menu (in the id scope of the box)
    fn spell_pid(&mut self, id: u32) -> u32 {
        self.id_push(id);
        let p = self.id("spell-menu");
        self.id_pop();
        p
    }

    // the mark of box id at text index i
    fn spell_at(&self, id: u32, i: usize) -> Option<Bad> {
        self.wp.spell.boxes.get(&id)?.bad.iter().find(|r| r.0 <= i && i <= r.1).copied()
    }

    // open the menu for the word a..z (its suggestions now or from a worker; a repeated word
    // has none): `line` the paragraph of a rich-text editor, `key` the checker's
    #[allow(clippy::too_many_arguments)]
    fn spell_open(&mut self, id: u32, word: String, a: usize, z: usize, kbd: bool, repeated: bool, key: String, line: Option<usize>) {
        let headless = self.headless;
        let s = &mut self.m.edit.spell;
        let sug_async = s.sug_async.unwrap_or(!headless);
        let Some(sp) = s.ready(&key) else { return };
        let (sugs, wait) = if repeated {
            (Vec::new(), 0)
        } else {
            match if sug_async { sp.suggester() } else { None } {
                Some(sg) => (Vec::new(), s.sug_start(sg, &word)),
                None => (sp.suggest(&word, SUG_SHOWN), 0),
            }
        };
        let pid = self.spell_pid(id);
        let e = &self.m.edit;
        let caret = (line.is_none() && self.ed_is(id) && self.wp.ctx.focus == id).then_some((e.ed_caret, e.ed_anchor));
        let (rect, win) = (self.wp.ctx.last_rect, self.uiw_cur);
        self.m.edit.spell.menu = Some(Menu { id, win, pid, start: a, end: z, word, sugs, wait, add_row: 0, kbd, rect, caret, repeated, lang: key, line });
        self.popup_open(pid);
        if kbd {
            self.wp.ctx.focus_visible = true;
            self.pp_flag(pid, crate::popup::PPF_FOCUS);
        }
        self.repass();
    }

    /// (edit.rs) after the box is drawn: a right click at text index `hit` (or the menu key)
    /// opens the menu, the open menu is drawn and its choice applied
    pub(super) fn spell_input(&mut self, id: u32, ev: u32, hit: Option<usize>, editing: bool) {
        let key = self.m.edit.spell.main.clone().unwrap_or_default();
        if ev & EV_RCLICK != 0 {
            if let Some((a, z, rep)) = hit.and_then(|i| self.spell_at(id, i)) {
                self.wp.ctx.released &= !(1 << BTN_RIGHT); // not the app's context menu as well
                let word = String::from_utf8_lossy(&self.m.edit.buf[a..z]).into_owned();
                self.spell_open(id, word, a, z, false, rep, key, None);
            }
        } else if editing && self.m.edit.spell.menu.is_none() {
            let caret = self.m.edit.ed_caret;
            if let Some((a, z, rep)) = self.spell_at(id, caret) {
                if self.spell_menu_key() {
                    let word = String::from_utf8_lossy(&self.m.edit.buf[a..z]).into_owned();
                    self.spell_open(id, word, a, z, true, rep, key, None);
                }
            }
        }
        self.spell_menu(id);
    }

    // the menu key or Shift+F10 was pressed (and is taken)
    fn spell_menu_key(&mut self) -> bool {
        let k = self.key_first();
        if k & 0xFFFF == VK_APPS {
            self.key(VK_APPS)
        } else if k & 0xFFFF == VK_F10 && (k >> 16) & MOD3 == MOD_SHIFT {
            self.key(VK_F10)
        } else {
            false
        }
    }

    /// (win.rs) window index `win` is hidden or destroyed: the suggestion menu of a box in it
    /// goes with it (the menu is one app-wide entry; left behind, it kept the menu key from
    /// opening a menu in any other window until a right click replaced it)
    pub(crate) fn spell_window_gone(&mut self, win: u32) {
        if self.m.edit.spell.menu.as_ref().is_some_and(|m| m.win == win) {
            self.m.edit.spell.menu = None;
        }
    }

    /// (runtime E_WAKE, auto `sync`) the suggestions of a worker reach the menu waiting for
    /// them; a menu opened with a key focuses the first one (unless the focus moved on)
    pub(crate) fn spell_poll(&mut self) {
        let s = &mut self.m.edit.spell;
        let Some(m) = s.menu.as_mut().filter(|m| m.wait != 0) else { return };
        let v = {
            let mut g = s.sug_slot.lock();
            if g.0 != m.wait {
                return;
            }
            match g.1.take() {
                Some(v) => v,
                None => return,
            }
        };
        m.sugs = v;
        m.wait = 0;
        let (kbd, pid, row, win) = (m.kbd, m.pid, m.add_row, m.win);
        // (outside the passes) the menu's window is made live for its focus and popup
        let cur = self.uiw_cur;
        self.uiw_use(win);
        if kbd && row != 0 && self.wp.ctx.focus == row {
            self.pp_flag(pid, crate::popup::PPF_FOCUS);
        }
        self.uiw_use(cur);
        self.repass();
    }

    /// (auto `sync`) a worker of the spell checker is busy (suggestions, a dictionary)
    pub(crate) fn spell_busy(&self) -> bool {
        let s = &self.m.edit.spell;
        s.sug_jobs.iter().any(|j| !j.done()) || s.langs.values().any(|o| o.job.as_ref().is_some_and(|j| !j.done()))
    }

    /// (edit.rs, rich_edit.rs) the menu of box or editor id is open: it leaves the keys to it
    pub(crate) fn spell_menu_open(&self, id: u32) -> bool {
        self.m.edit.spell.menu.as_ref().is_some_and(|m| m.id == id && m.win == self.uiw_cur && self.popup_is_open(m.pid))
    }

    // the menu closed: a box that gets the focus back keeps its caret (instead of starting
    // the edit again with everything selected)
    fn spell_closed(&mut self, id: u32, caret: Option<(usize, usize)>) {
        if self.wp.ctx.focus != id || self.ed_is(id) {
            return;
        }
        let Some((c, a)) = caret else { return };
        let frame = self.frame;
        let w = self.uiw_cur;
        let e = &mut self.m.edit;
        e.ed_id = id;
        e.ed_win = w;
        e.ed_caret = Self::tb_fix_index(&e.buf, c);
        e.ed_anchor = Self::tb_fix_index(&e.buf, a);
        e.ed_seen = frame;
        e.ed_merge = false;
        e.ed_prefx = -1;
        self.tb_blink_reset();
    }

    // the menu of box or editor id when it is open (rich: of an editor) -> its choice, the menu
    fn spell_menu_draw(&mut self, id: u32, rich: bool) -> Option<(Act, Menu)> {
        let m = self.m.edit.spell.menu.as_ref()?;
        if m.id != id || m.win != self.uiw_cur || m.line.is_some() != rich {
            return None; // another box's, or the box of this id in another window
        }
        let (kbd, rect, sugs, pid, wait, repeated) = (m.kbd, m.rect, m.sugs.clone(), m.pid, m.wait != 0, m.repeated);
        if !self.popup_is_open(pid) {
            let caret = m.caret;
            self.m.edit.spell.menu = None;
            if !rich {
                self.spell_closed(id, caret);
            }
            return None;
        }
        // the box stays the last widget for the app's post-modifiers (tooltip, context_menu)
        let (lr, ls) = (self.wp.ctx.last_rect, self.wp.ctx.last_state);
        if kbd {
            self.wp.ctx.last_rect = rect;
        }
        let mut act = None;
        if self.flyout_begin(pid, if kbd { FL_BELOW } else { FL_POINT }) {
            self.id_push(id);
            self.id_push_str("spell");
            if repeated {
                let r = self.id("repeated");
                if let Some(m) = self.m.edit.spell.menu.as_mut() {
                    m.add_row = r;
                }
                if self.menu_item(r, i18n::tr("Wiederholtes Wort löschen")) & EV_ACT != 0 {
                    act = Some(Act::DeleteRepeated);
                }
            } else {
                if wait {
                    self.next_flags(ST_DISABLED);
                    let r = self.id("wait");
                    self.menu_item(r, i18n::tr("Vorschläge werden gesucht …"));
                } else if sugs.is_empty() {
                    self.next_flags(ST_DISABLED);
                    let r = self.id("none");
                    self.menu_item(r, i18n::tr("Keine Vorschläge"));
                }
                for (k, s) in sugs.iter().enumerate() {
                    let r = self.id_n(k as u32);
                    if self.menu_item(r, s) & EV_ACT != 0 {
                        act = Some(Act::Use(k));
                    }
                }
                self.menu_sep();
                let r = self.id("add");
                if let Some(m) = self.m.edit.spell.menu.as_mut() {
                    m.add_row = r;
                }
                if self.menu_item(r, i18n::tr("Zum Wörterbuch hinzufügen")) & EV_ACT != 0 {
                    act = Some(Act::Add);
                }
            }
            let r = self.id("ignore");
            if self.menu_item(r, i18n::tr("Ignorieren")) & EV_ACT != 0 {
                act = Some(Act::Ignore);
            }
            self.id_pop();
            self.id_pop();
        }
        self.flyout_end();
        self.wp.ctx.last_rect = lr;
        self.wp.ctx.last_state = ls;
        let act = act?;
        let m = self.m.edit.spell.menu.take()?;
        Some((act, m))
    }

    // the word lists: add or ignore a menu's word
    fn spell_list(&mut self, act: &Act, m: &Menu) {
        let Some(sp) = self.m.edit.spell.ready(&m.lang) else { return };
        match act {
            Act::Add => {
                if !sp.add(&m.word) {
                    self.warn("spell: the personal word list could not be written");
                }
            }
            Act::Ignore => sp.ignore(&m.word),
            _ => {}
        }
    }

    // the menu of box id when it is open; its choice is applied to the box's text
    fn spell_menu(&mut self, id: u32) {
        let Some((act, m)) = self.spell_menu_draw(id, false) else { return };
        self.spell_closed(id, m.caret);
        match act {
            Act::Use(k) => {
                let with = m.sugs[k].clone();
                self.spell_replace(id, &m, m.start, &with);
            }
            Act::DeleteRepeated => {
                // the word and the blanks before it
                let b = &self.m.edit.buf;
                let mut a = m.start;
                while a > 0 && matches!(b[a - 1], b' ' | b'\t') {
                    a -= 1;
                }
                self.spell_replace(id, &m, a, "");
            }
            _ => self.spell_list(&act, &m),
        }
        self.repass();
    }

    // replace from..m.end of the box by `with` when the word is still there (one undo step
    // when the box is focused)
    fn spell_replace(&mut self, id: u32, m: &Menu, from: usize, with: &str) {
        let e = &self.m.edit;
        if m.end > e.buf.len() || &e.buf[m.start..m.end] != m.word.as_bytes() {
            return; // the text changed meanwhile
        }
        if e.tb_max > 0 && e.buf.len() - (m.end - from) + with.len() > e.tb_max {
            return; // it would not fit
        }
        let focused = self.ed_is(id) && self.wp.ctx.focus == id;
        if focused {
            self.ud_push();
        }
        self.tb_delete(from, m.end);
        let n = self.tb_insert(from, with.as_bytes());
        if focused {
            let e = &mut self.m.edit;
            e.ed_caret = from + n;
            e.ed_anchor = from + n;
            e.ed_merge = false;
        }
        self.m.edit.tb_ev |= EV_ACT;
    }

    // ------------------------------------------------------------------ (JD20) rich text

    /// (rich_edit.rs) RT_SPELL: check the paragraphs of editor id that changed, each run in
    /// its language (Fmt::lang, "" the UI's)
    pub(crate) fn spell_rich_scan(&mut self, id: u32, doc: &RichDoc) {
        if self.m.edit.spell.off {
            self.wp.spell.rich.remove(&id);
            return;
        }
        self.spell_ensure();
        self.spell_budget();
        let frame = self.frame;
        let main = self.m.edit.spell.main.clone().unwrap_or_default();
        let (generation, revs) = (self.m.edit.spell.generation, self.m.edit.spell.revs());
        let mut rs = self.wp.spell.rich.remove(&id).unwrap_or_default();
        if rs.generation != generation || rs.rev != revs {
            rs.paras.clear();
            rs.generation = generation;
            rs.rev = revs;
        }
        rs.paras.resize(doc.para_count(), ParaSpell::default());
        rs.starts.clear();
        let mut pending = false;
        let mut at = 0;
        for (i, p) in doc.paras().iter().enumerate() {
            rs.starts.push(at);
            at += p.len() + 1;
            let ps = &mut rs.paras[i];
            if ps.done && ps.ver == p.version() {
                continue;
            }
            ps.ver = p.version();
            ps.marks.clear();
            ps.done = true;
            // the runs grouped by language
            let mut groups: Vec<(usize, usize, String)> = Vec::new();
            for (a, b, f) in p.spans() {
                match groups.last_mut() {
                    Some(g) if g.2 == f.lang && g.1 == a => g.1 = b,
                    _ => groups.push((a, b, f.lang.clone())),
                }
            }
            let text = p.text();
            for (a, b, lang) in groups {
                let key = if lang.is_empty() { main.clone() } else { self.m.edit.spell.key_for(&lang) };
                if key.is_empty() {
                    continue; // no checker for the UI's language
                }
                if !lang.is_empty() {
                    self.spell_one(&key, &lang);
                }
                let s = &mut self.m.edit.spell;
                match s.state_of(&key) {
                    SPELL_READY => {}
                    SPELL_LOADING => {
                        rs.paras[i].done = false;
                        continue;
                    }
                    _ => continue,
                }
                let (budget, until) = (s.budget, s.budget_until);
                let Some(sp) = s.ready(&key) else { continue };
                let part = &text[a..b];
                let toks = sp.tokens(part);
                // the budget: words not checked yet
                let new = toks.iter().filter(|t| sp.cached(&part[t.start..t.end]).is_none()).count() as u32;
                if new > 0 && budget < BUDGET && (new > budget || plat::time_us() >= until) {
                    rs.paras[i].done = false;
                    pending = true;
                    continue;
                }
                let marks = sp.errors(part);
                s.budget = budget.saturating_sub(new);
                rs.paras[i].marks.extend(marks.into_iter().map(|m| (a + m.start, a + m.end, m.repeated, key.clone())));
            }
            if !rs.paras[i].done {
                pending = true;
            }
        }
        rs.seen = frame.max(1);
        self.wp.spell.rich.insert(id, rs);
        if self.wp.spell.rich.len() > BOXES_MAX {
            self.wp.spell.rich.retain(|k, r| *k == id || frame.wrapping_sub(r.seen) < 600);
        }
        if pending && !self.headless {
            self.timer(UIT_SPELL, 16);
        }
    }

    /// (rich_edit.rs) an editor without RT_SPELL (now) keeps no marks
    pub(crate) fn spell_rich_clear(&mut self, id: u32) {
        self.wp.spell.rich.remove(&id);
    }

    /// (rich_edit.rs) the marks of paragraph `line` of editor id: byte ranges
    pub(crate) fn spell_rich_marks(&self, id: u32, line: usize) -> Vec<(usize, usize)> {
        let g = self.m.edit.spell.generation;
        match self.wp.spell.rich.get(&id).filter(|r| r.generation == g).and_then(|r| r.paras.get(line)) {
            Some(p) => p.marks.iter().map(|m| (m.0, m.1)).collect(),
            None => Vec::new(),
        }
    }

    // the mark of editor id at a position
    fn spell_rich_at(&self, id: u32, p: TextPos) -> Option<(usize, usize, bool, String)> {
        let r = self.wp.spell.rich.get(&id)?;
        r.paras.get(p.line)?.marks.iter().find(|m| m.0 <= p.byte && p.byte <= m.1).cloned()
    }

    /// (rich_edit.rs) the word under the word's rectangle (px, for a menu opened with a key)
    pub(crate) fn spell_rich_rect(&mut self, id: u32, line: usize, a: usize, rect: [i32; 4]) {
        let win = self.uiw_cur;
        if let Some(m) = self.m.edit.spell.menu.as_mut() {
            if m.id == id && m.win == win && m.line == Some(line) && m.start == a {
                m.rect = rect;
            }
        }
    }

    /// (rich_edit.rs) after editor id is drawn: a right click on a mark at `hit` (or the menu
    /// key with the caret in one) opens the menu; the open menu is drawn and its choice applied
    /// to the document (one undo step)
    pub(crate) fn spell_rich_input(&mut self, id: u32, doc: &mut RichDoc, ev: u32, hit: Option<TextPos>, focused: bool) {
        if ev & EV_RCLICK != 0 {
            if let Some(p) = hit {
                if let Some((a, z, rep, key)) = self.spell_rich_at(id, p) {
                    self.wp.ctx.released &= !(1 << BTN_RIGHT);
                    let word = String::from(doc.para(p.line).text().get(a..z).unwrap_or(""));
                    self.spell_open(id, word, a, z, false, rep, key, Some(p.line));
                }
            }
        } else if focused && self.m.edit.spell.menu.is_none() && doc.selection().is_empty() {
            let c = doc.selection().caret;
            if let Some((a, z, rep, key)) = self.spell_rich_at(id, c) {
                if self.spell_menu_key() {
                    let word = String::from(doc.para(c.line).text().get(a..z).unwrap_or(""));
                    self.spell_open(id, word, a, z, true, rep, key, Some(c.line));
                }
            }
        }
        let Some((act, m)) = self.spell_menu_draw(id, true) else { return };
        let line = m.line.unwrap_or(0);
        let still = line < doc.para_count() && doc.para(line).text().get(m.start..m.end) == Some(m.word.as_str());
        match act {
            Act::Use(k) if still => {
                doc.set_selection(TextSel::new(TextPos::new(line, m.start), TextPos::new(line, m.end)));
                doc.insert_text_kind(&m.sugs[k], 0);
            }
            Act::DeleteRepeated if still => {
                let t = doc.para(line).text().as_bytes();
                let mut a = m.start;
                while a > 0 && matches!(t[a - 1], b' ' | b'\t') {
                    a -= 1;
                }
                doc.delete(TextPos::new(line, a), TextPos::new(line, m.end));
            }
            Act::Add | Act::Ignore => self.spell_list(&act, &m),
            _ => {}
        }
        self.ed_focus_quiet(id);
        self.repass();
    }
}

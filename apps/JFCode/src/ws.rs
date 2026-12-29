// ws -- the open folder: its tree in the explorer (folders read when they open), the list of its files for the quick
// pick and the search (walked in slices), the watcher, new / rename / delete
//
//   Ws::open(root)                 "" none
//   ws.rows() -> &[Row]            the visible rows, made again when something changed
//   ws.walk(ms) -> bool            a slice of the walk over all files; true while it goes on
//   ws.files                       paths below the root, sorted once the walk is done

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use ui::i18n::tf;
use ui::*;

use crate::util;

/// folders the walk and the search leave out (the tree shows them)
const SKIP: &[&str] = &[".git", "target", "node_modules", ".hg", ".svn", "__pycache__", ".idea", "bazel-bin", "bazel-out", "bazel-testlogs"];
const FILES_MAX: usize = 200_000;

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub dir: bool,
}

pub struct Row {
    pub key: u64,
    pub path: String,
    pub name: String,
    pub dir: bool,
    pub depth: u16,
}

#[derive(Default)]
pub struct Ws {
    pub root: String,
    pub tree: TreeState,
    listed: BTreeMap<String, Vec<Entry>>,
    rows: Vec<Row>,
    stale: bool,
    pub files: Vec<String>,
    todo: Vec<String>,
    walking: bool,
    /// something changed while it walks: once more after it
    again: bool,
    /// folder names of the root's .gitignore ("build/", "/out")
    ignored: Vec<String>,
    watch: Option<plat::watch::Watcher>,
}

pub fn key(p: &str) -> u64 {
    crate::docs::hash(p.as_bytes()) | 1
}

fn list(dir: &str) -> Vec<Entry> {
    let mut v = Vec::new();
    plat::dir_list(dir, &mut |n, d, _| {
        if n != "." && n != ".." {
            v.push(Entry { name: String::from(n), dir: d });
        }
    });
    v.sort_by_cached_key(|e| (!e.dir, e.name.to_lowercase()));
    v
}

impl Ws {
    pub fn open(&mut self, root: &str, watch: bool) {
        *self = Ws { root: String::from(root), stale: true, ..Ws::default() };
        if root.is_empty() {
            return;
        }
        if let Some(b) = plat::read_file(&util::join(root, ".gitignore")) {
            for l in String::from_utf8_lossy(&b).lines() {
                let l = l.trim();
                if !l.is_empty() && !l.starts_with(['#', '!', '*']) && !l.contains('*') {
                    self.ignored.push(String::from(l.trim_matches('/')));
                }
            }
        }
        if watch {
            self.watch = plat::watch::Watcher::new(&[String::from(root)]).ok();
        }
        self.rescan();
    }

    pub fn is_open(&self) -> bool {
        !self.root.is_empty()
    }

    pub fn name(&self) -> &str {
        util::file_name(&self.root)
    }

    fn skip(&self, dir: &str, name: &str) -> bool {
        SKIP.contains(&name) || self.ignored.iter().any(|i| i == name && !i.contains('/') || i.contains('/') && util::rel(&self.root, &util::join(dir, name)) == i)
    }

    /// walk the files again
    pub fn rescan(&mut self) {
        self.todo = alloc::vec![self.root.clone()];
        self.files.clear();
        self.walking = self.is_open();
        self.again = false;
    }

    pub fn walking(&self) -> bool {
        self.walking
    }

    pub fn walk(&mut self, ms: u64) -> bool {
        if !self.walking {
            return false;
        }
        let end = plat::time_us() + ms * 1000;
        while let Some(d) = self.todo.pop() {
            for e in list(&d) {
                let p = util::join(&d, &e.name);
                if !e.dir {
                    self.files.push(p);
                } else if !self.skip(&d, &e.name) {
                    self.todo.push(p);
                }
            }
            if self.files.len() > FILES_MAX {
                self.todo.clear();
            }
            if plat::time_us() > end && !self.todo.is_empty() {
                return true;
            }
        }
        self.files.sort_unstable();
        self.walking = false;
        if self.again {
            self.rescan();
        }
        true
    }

    /// what changed on disk since the last call: the folders read again; the files are named to f
    pub fn poll(&mut self, mut f: impl FnMut(&str)) -> bool {
        let Some(c) = self.watch.as_ref().map(|w| w.take(0)) else { return false };
        if c.paths.is_empty() && !c.overflow {
            return false;
        }
        let mut news = c.overflow;
        for p in &c.paths {
            let p = util::norm(p);
            if p.split('/').any(|s| SKIP.contains(&s)) {
                continue;
            }
            self.forget(&p);
            f(&p);
            news = true;
        }
        if c.overflow {
            self.refresh();
        }
        if news {
            self.changed();
        }
        news
    }

    /// read every folder of the tree again
    pub fn refresh(&mut self) {
        self.listed.clear();
        self.stale = true;
    }

    pub fn rows(&mut self) -> &[Row] {
        if core::mem::take(&mut self.stale) {
            self.rows.clear();
            if self.is_open() {
                let root = self.root.clone();
                self.add(&root, 0);
            }
        }
        &self.rows
    }

    pub fn touch(&mut self) {
        self.stale = true;
    }

    fn add(&mut self, dir: &str, depth: u16) {
        if !self.listed.contains_key(dir) {
            self.listed.insert(String::from(dir), list(dir));
        }
        for e in self.listed.get(dir).cloned().unwrap_or_default() {
            let path = util::join(dir, &e.name);
            let k = key(&path);
            let open = e.dir && self.tree.expanded.contains(&k);
            if e.name == ".git" && depth == 0 {
                continue;
            }
            self.rows.push(Row { key: k, path: path.clone(), name: e.name, dir: e.dir, depth });
            if open && depth < 60 {
                self.add(&path, depth + 1);
            }
        }
    }

    pub fn row(&self, k: u64) -> Option<&Row> {
        self.rows.iter().find(|r| r.key == k)
    }

    /// the chosen row, else the root: (path, is a folder)
    pub fn current(&self) -> (String, bool) {
        self.tree.cur.and_then(|k| self.row(k)).map_or((self.root.clone(), true), |r| (r.path.clone(), r.dir))
    }

    /// open the folders above a file and choose it
    pub fn reveal(&mut self, p: &str) {
        if !util::below(&self.root, p) {
            return;
        }
        let mut d = util::parent(p);
        while d.len() > self.root.len() {
            self.tree.expanded.insert(key(d));
            d = util::parent(d);
        }
        self.tree.cur = Some(key(p));
        self.stale = true;
    }

    pub fn collapse(&mut self) {
        self.tree.expanded.clear();
        self.stale = true;
    }

    // ---- files

    pub fn create(&mut self, path: &str, dir: bool) -> Result<(), String> {
        if plat::file_exists(path) != 0 {
            return Err(tf("{} gibt es schon", &[util::file_name(path)]));
        }
        let ok = if dir { plat::mkdir(path) } else { plat::mkdir(util::parent(path)) | (plat::file_exists(util::parent(path)) == 2) && plat::write_file(path, b"") };
        self.after(path);
        if ok { Ok(()) } else { Err(tf("{} lässt sich nicht anlegen", &[util::file_name(path)])) }
    }

    pub fn rename(&mut self, from: &str, to: &str) -> Result<(), String> {
        // Foo -> foo: where names ignore case that is the file itself, elsewhere foo may be another one, which the
        // system would replace without a word: then the folder lists it under just this name
        let same = from.to_lowercase() == to.to_lowercase() && {
            // (a folder that cannot be read may hold one: then no)
            let mut listed = false;
            plat::dir_list(util::parent(to), &mut |n, _, _| listed |= n == util::file_name(to)) && !listed
        };
        if plat::file_exists(to) != 0 && !same {
            return Err(tf("{} gibt es schon", &[util::file_name(to)]));
        }
        let ok = plat::rename(from, to);
        self.after(from);
        self.after(to);
        if ok { Ok(()) } else { Err(tf("{} lässt sich nicht umbenennen", &[util::file_name(from)])) }
    }

    /// into the trash; false: it is still there (the app may ask to delete it for good)
    pub fn trash(&mut self, path: &str) -> bool {
        let ok = plat::trash(path);
        self.after(path);
        ok
    }

    fn after(&mut self, path: &str) {
        self.forget(path);
        self.stale = true;
        self.changed();
    }

    // what is known of the folder path lies in, and of path and everything below it (another folder may have its name now)
    fn forget(&mut self, path: &str) {
        let n = self.listed.len();
        self.listed.retain(|d, _| d != util::parent(path) && !util::below(path, d));
        self.stale |= self.listed.len() != n;
    }

    // walk again; a walk that goes on may have passed the change already
    fn changed(&mut self) {
        if self.walking {
            self.again = true;
        } else {
            self.rescan();
        }
    }

    /// the shown path of a file: below the root, else whole
    pub fn shown<'a>(&self, p: &'a str) -> &'a str {
        util::rel(&self.root, p)
    }

    pub fn title(&self) -> String {
        if self.is_open() { format!("{} – ", self.name()) } else { String::new() }
    }
}

// git -- the source control view: the program git, asked and told through its command line
//
//   Git::refresh(root)       git status; poll() takes the answer
//   stage / unstage / discard / commit / diff / init   one after the other (a queue)

use alloc::collections::VecDeque;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use ui::i18n::t;

use crate::proc::Quiet;
use crate::util;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Change {
    /// below the root of the repository
    pub path: String,
    /// the letter git shows: M A D R U (new)
    pub mark: char,
    pub staged: bool,
}

enum Job {
    /// where the repository begins: git names every path from there
    Top,
    Status,
    Do,
    /// a commit with this message
    Commit(String),
    /// the text goes into a tab with this title
    Diff(String),
}

#[derive(Default)]
pub struct Git {
    root: String,
    /// the folder of the repository, the paths of `changes` start there
    pub top: String,
    /// the folder is in a repository
    pub repo: bool,
    pub missing: bool,
    pub branch: String,
    pub ahead: u32,
    pub behind: u32,
    pub changes: Vec<Change>,
    pub message: String,
    queue: VecDeque<(Vec<String>, Job)>,
    run: Option<(Quiet, Job)>,
    /// finished diffs: (title, text)
    pub diffs: Vec<(String, String)>,
    pub error: Option<String>,
}

/// git's arguments: status and diff must not write the index on the side.  They run on their own again and again, and
/// one that ends with JFCode half way leaves .git/index.lock, after which no git command works in the folder
pub fn command(args: &[&str]) -> Vec<String> {
    core::iter::once(&"--no-optional-locks").chain(args).map(|a| String::from(*a)).collect()
}

impl Git {
    pub fn open(&mut self, root: &str) {
        *self = Git { root: String::from(root), ..Git::default() };
        // (a folder of plat's virtual files has none)
        if !root.is_empty() && !root.contains("://") {
            self.push(&["rev-parse", "--show-toplevel"], Job::Top);
            self.refresh();
        }
    }

    pub fn busy(&self) -> bool {
        self.run.is_some() || !self.queue.is_empty()
    }

    fn push(&mut self, args: &[&str], job: Job) {
        self.queue.push_back((command(args), job));
    }

    pub fn refresh(&mut self) {
        if self.root.is_empty() || self.root.contains("://") || self.missing {
            return;
        }
        // (one that waits before a change would show what was there before it)
        if self.queue.iter().rev().take_while(|q| !matches!(q.1, Job::Do | Job::Commit(_))).any(|q| matches!(q.1, Job::Status)) {
            return;
        }
        self.push(&["status", "--porcelain=v1", "-z", "-b", "-uall"], Job::Status);
    }

    pub fn stage(&mut self, path: &str) {
        self.push(&["add", "-A", "--", path], Job::Do);
        self.refresh();
    }

    pub fn unstage(&mut self, path: &str) {
        self.push(&["reset", "-q", "--", path], Job::Do);
        self.refresh();
    }

    /// the changes of a file that are not staged go away (the app asked before)
    pub fn discard(&mut self, path: &str) {
        self.push(&["checkout", "-q", "--", path], Job::Do);
        self.refresh();
    }

    /// the message stays in its box until git took it (a hook may refuse it, git may not know the author)
    pub fn commit(&mut self) {
        let is = |j: &Job| matches!(j, Job::Commit(_));
        if self.queue.iter().any(|q| is(&q.1)) || self.run.as_ref().is_some_and(|r| is(&r.1)) {
            return;
        }
        let m = self.message.clone();
        // nothing staged: every change of files git knows
        if self.changes.iter().any(|c| c.staged) { self.push(&["commit", "-m", &m], Job::Commit(m.clone())) } else { self.push(&["commit", "-a", "-m", &m], Job::Commit(m.clone())) }
        self.refresh();
    }

    pub fn init(&mut self) {
        self.push(&["init"], Job::Do);
        self.push(&["rev-parse", "--show-toplevel"], Job::Top);
        self.refresh();
    }

    pub fn diff(&mut self, c: &Change) {
        let title = format!("{} ({})", util::file_name(&c.path), if c.staged { t("bereitgestellt") } else { t("Änderungen") });
        if c.mark == 'U' {
            self.push(&["diff", "--no-index", "--", "/dev/null", &c.path], Job::Diff(title));
        } else if c.staged {
            self.push(&["diff", "--cached", "--", &c.path], Job::Diff(title));
        } else {
            self.push(&["diff", "--", &c.path], Job::Diff(title));
        }
    }

    pub fn poll(&mut self) -> bool {
        if self.run.is_none() {
            let Some((args, job)) = self.queue.pop_front() else { return false };
            let a: Vec<&str> = args.iter().map(|a| a.as_str()).collect();
            match Quiet::start("git", &a, if self.top.is_empty() { &self.root } else { &self.top }) {
                Ok(q) => self.run = Some((q, job)),
                Err(e) => {
                    // (anything else may pass: the next refresh tries again)
                    self.missing = plat::process::find("git").is_none();
                    self.queue.clear();
                    self.error = Some(e);
                    return true;
                }
            }
        }
        let Some((q, _)) = self.run.as_mut() else { return false };
        let Some(code) = q.poll() else { return false };
        let Some((q, job)) = self.run.take() else { return false };
        let out = String::from_utf8_lossy(&q.out).into_owned();
        match job {
            Job::Top => {
                if code == 0 {
                    self.top = util::norm(out.trim());
                }
            }
            Job::Status => self.status(code, &out),
            Job::Do | Job::Commit(_) if code != 0 => self.failed(&q, &out),
            Job::Do => {}
            Job::Commit(m) => {
                if self.message == m {
                    self.message.clear();
                }
            }
            // (1: there are differences, with --no-index)
            Job::Diff(_) if !matches!(code, 0 | 1) || code == 1 && out.is_empty() => self.failed(&q, &out),
            Job::Diff(title) => self.diffs.push((title, if out.is_empty() { String::from(t("Keine Unterschiede")) } else { out })),
        }
        true
    }

    fn failed(&mut self, q: &Quiet, out: &str) {
        let e = String::from_utf8_lossy(&q.err);
        let e = if e.trim().is_empty() { out.trim() } else { e.trim() };
        self.error = Some(util::cut(e, 400));
    }

    fn status(&mut self, code: i32, out: &str) {
        self.changes.clear();
        self.repo = code == 0;
        self.branch.clear();
        (self.ahead, self.behind) = (0, 0);
        parse_status(out, &mut self.changes, &mut self.branch, &mut self.ahead, &mut self.behind);
    }
}

/// the answer of status -z: fields with a 0 behind each, names as they are; a renamed file has its old name in the next
pub fn parse_status(out: &str, changes: &mut Vec<Change>, branch: &mut String, ahead: &mut u32, behind: &mut u32) {
    let mut it = out.split('\0');
    while let Some(l) = it.next() {
        if let Some(b) = l.strip_prefix("## ") {
            let b = b.strip_prefix("No commits yet on ").unwrap_or(b);
            *branch = String::from(b.split("...").next().unwrap_or(b).split(' ').next().unwrap_or(b));
            let count = |w: &str| b.split(w).nth(1).and_then(|x| x.trim_start().split([',', ']']).next()?.parse().ok()).unwrap_or(0);
            (*ahead, *behind) = (count("ahead "), count("behind "));
            continue;
        }
        if l.len() < 4 || !l.is_char_boundary(3) {
            continue;
        }
        let (x, y) = (l.as_bytes()[0] as char, l.as_bytes()[1] as char);
        let p = &l[3..];
        if matches!(x, 'R' | 'C') || matches!(y, 'R' | 'C') {
            it.next();
        }
        if x == '?' {
            changes.push(Change { path: String::from(p), mark: 'U', staged: false });
            continue;
        }
        if x != ' ' {
            changes.push(Change { path: String::from(p), mark: x, staged: true });
        }
        if y != ' ' {
            changes.push(Change { path: String::from(p), mark: y, staged: false });
        }
    }
    changes.sort_by(|a, b| (!a.staged, &a.path).cmp(&(!b.staged, &b.path)));
}

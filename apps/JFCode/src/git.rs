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
        self.queue.push_back((args.iter().map(|a| String::from(*a)).collect(), job));
    }

    pub fn refresh(&mut self) {
        if self.root.is_empty() || self.root.contains("://") || self.missing || self.queue.iter().any(|q| matches!(q.1, Job::Status)) {
            return;
        }
        self.push(&["-c", "core.quotepath=off", "status", "--porcelain=v1", "-b", "-uall"], Job::Status);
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

    pub fn commit(&mut self) {
        let m = core::mem::take(&mut self.message);
        // nothing staged: every change of files git knows
        if self.changes.iter().any(|c| c.staged) { self.push(&["commit", "-m", &m], Job::Do) } else { self.push(&["commit", "-a", "-m", &m], Job::Do) }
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
                    self.missing = true;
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
            Job::Do if code != 0 => {
                let e = String::from_utf8_lossy(&q.err);
                let e = if e.trim().is_empty() { out.trim() } else { e.trim() };
                self.error = Some(util::cut(e, 400));
            }
            Job::Do => {}
            Job::Diff(title) => self.diffs.push((title, if out.is_empty() { String::from(t("Keine Unterschiede")) } else { out })),
        }
        true
    }

    fn status(&mut self, code: i32, out: &str) {
        self.changes.clear();
        self.repo = code == 0;
        self.branch.clear();
        (self.ahead, self.behind) = (0, 0);
        parse_status(out, &mut self.changes, &mut self.branch, &mut self.ahead, &mut self.behind);
    }
}

pub fn parse_status(out: &str, changes: &mut Vec<Change>, branch: &mut String, ahead: &mut u32, behind: &mut u32) {
    for l in out.lines() {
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
        let p = l[3..].trim_matches('"');
        let p = p.split_once(" -> ").map_or(p, |x| x.1);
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

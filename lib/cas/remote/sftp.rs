// sftp -- SftpStore: a repository in a folder of an SFTP server (OpenSSH's sftp-server, a NAS,
// a hosting account), through netfs::sftp::Sftp
//
//   SftpStore::new(sftp, "backups/office")   relative to the folder the session starts in, or
//                                            absolute ("/srv/backup/office")
//   .with_lock_times(LockTimes)
//   store.sftp()
//
// Objects as Folder lays them out (remote::object_path) below the folder; tmp/ for files on
// their way, locks/ for lock objects.
//
// A put: the file in tmp/ made exclusively (OPEN with CREAT and EXCL, only the owner's), written,
// fsync@openssh.com where the server has it, its size checked, then renamed onto the object's
// name with posix-rename@openssh.com -- rename(2) on the server, which replaces a file
// atomically.  A server without that extension gets the protocol's RENAME, which only takes a
// free name: the object is removed first then (a put that fails leaves the old one or none, as
// the Store rules allow), and for repo.json, the file a repository replaces, a put cut off in
// between leaves its new version whole in tmp/, which get of the config takes when repo.json is
// missing (as DavStore does).  SFTP has no
// fsync of a folder: a rename survives a crash of the server as far as its file system keeps it.
//
// The lock: lock objects under locks/ (remote::lock), each written whole again to renew it.  SFTP
// tells no time of the server's: its clock is the modification time of a small file written to
// tmp/ for each listing of the locks (and removed again), so the times compared are the server's
// file system's on both sides.  Holding the lock, the store removes files of tmp/ older than a day
// unless repo.json is missing.  Listings are READDIR to the end; one that breaks off is an error,
// never a part (gc).  A folder that is not there has no objects, as in Folder.
use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use netfs::sftp::{Sftp, Write};
use plat::sync::Mutex;

use super::lock::{self, LockRoom, LockState, LockTimes};
use super::{io_err, name_at, object_path};
use crate::store::{Kind, Store, StoreLock};
use crate::{CasError, CasResult};

/// files of tmp/ this old are what a crash left
const TMP_STALE_S: i64 = 86_400;

/// a repository in a folder of an SFTP server
pub struct SftpStore {
    inner: Arc<Inner>,
    lock: Arc<LockState>,
    times: LockTimes,
}

struct Inner {
    sftp: Sftp,
    /// "" (the session's folder), "backups/office/" or "/srv/backup/"
    root: String,
    location: String,
    /// folders known to be there (relative to the root, without '/' at the end)
    made: Mutex<BTreeSet<String>>,
}

impl Inner {
    fn err(&self, what: &str, e: netfs::Error) -> CasError {
        io_err(&self.location, what, e)
    }

    fn at(&self, rel: &str) -> String {
        format!("{}{}", self.root, rel)
    }

    // a folder below the root and its parents, made where they are not there
    fn folder(&self, rel: &str) -> CasResult<()> {
        let rel = rel.trim_matches('/');
        if self.made.lock().contains(rel) {
            return Ok(());
        }
        // the root's own folders first ("backups", "backups/office"), then those below it
        let mut at = String::new();
        let full = self.at(rel);
        let full = full.trim_end_matches('/');
        let abs = full.starts_with('/');
        for part in full.split('/').filter(|p| !p.is_empty()) {
            if !at.is_empty() || abs {
                at.push('/');
            }
            at.push_str(part);
            if self.made.lock().contains(&at) {
                continue;
            }
            self.sftp.mkdir(&at).map_err(|e| self.err("cannot make a folder in", e))?;
            self.made.lock().insert(at.clone());
        }
        self.made.lock().insert(String::from(rel));
        Ok(())
    }

    // the entries of a folder below the root; none when it is not there
    fn entries(&self, rel: &str) -> CasResult<Vec<netfs::sftp::proto::Name>> {
        let p = self.at(rel);
        let q = p.trim_end_matches('/');
        let q = if q.is_empty() && p.starts_with('/') { "/" } else { q };
        match self.sftp.list(q) {
            Ok(l) => Ok(l),
            Err(netfs::Error::NotFound) => Ok(Vec::new()),
            Err(e) => Err(self.err("cannot list", e)),
        }
    }

    // the server's clock: the modification time of a file written now
    fn clock(&self) -> CasResult<i64> {
        self.folder("tmp")?;
        let probe = self.at(&format!("tmp/clock.{}", crypto::hex(&plat::random_bytes::<6>())));
        self.sftp.write_file(&probe, b"", Write { exclusive: true, fsync: false }).map_err(|e| self.err("cannot ask the clock of", e))?;
        let t = self.sftp.stat(&probe);
        let _ = self.sftp.remove(&probe);
        match t {
            Ok(Some(a)) => a.mtime().ok_or_else(|| CasError::Io(format!("{}: the server tells no modification times", self.location))),
            Ok(None) => Err(CasError::Io(format!("{}: a file written is not there", self.location))),
            Err(e) => Err(self.err("cannot ask the clock of", e)),
        }
    }
}

/// the lock objects in locks/
struct Objects(Arc<Inner>);

impl LockRoom for Objects {
    fn locks(&self) -> CasResult<(Vec<(String, i64)>, i64)> {
        let i = &self.0;
        let mut out = Vec::new();
        for e in i.entries("locks")?.iter().filter(|e| e.attrs.is_file()) {
            if let Some(n) = e.name.strip_suffix(".lock").filter(|n| lock::lock_name_ok(n)) {
                // (a lock object without its time cannot be aged: taken for 1970 it would look
                // stale and another holder's lock would be passed over)
                let t = e.attrs.mtime().ok_or_else(|| CasError::Io(format!("{}: the lock object {} is listed without its time", i.location, e.name)))?;
                out.push((String::from(n), t));
            }
        }
        Ok((out, i.clock()?))
    }

    fn write(&self, name: &str, body: &[u8]) -> CasResult<()> {
        let i = &self.0;
        i.folder("locks")?;
        i.sftp.write_file(&i.at(&format!("locks/{}.lock", name)), body, Write::default()).map(|_| ()).map_err(|e| i.err("cannot write the lock of", e))
    }

    fn remove(&self, name: &str) -> CasResult<()> {
        let i = &self.0;
        i.sftp.remove(&i.at(&format!("locks/{}.lock", name))).map_err(|e| i.err("cannot remove the lock of", e))
    }
}

impl SftpStore {
    /// the repository in the folder `root` of `sftp` ("" for the session's folder)
    pub fn new(sftp: Sftp, root: &str) -> SftpStore {
        let abs = root.starts_with('/');
        let r = root.trim_matches('/');
        let root = match (r.is_empty(), abs) {
            (true, true) => String::from("/"),
            (true, false) => String::new(),
            (false, true) => format!("/{}/", r),
            (false, false) => format!("{}/", r),
        };
        let location = format!("sftp:{}", if root.is_empty() { "." } else { root.trim_end_matches('/') });
        SftpStore { inner: Arc::new(Inner { sftp, root, location, made: Mutex::new(BTreeSet::new()) }), lock: LockState::new(), times: LockTimes::default() }
    }

    /// the times of the lock (LockTimes::default: 30 minutes)
    pub fn with_lock_times(mut self, t: LockTimes) -> SftpStore {
        self.times = t;
        self
    }

    pub fn sftp(&self) -> &Sftp {
        &self.inner.sftp
    }

    fn key(&self, kind: Kind, name: &str) -> CasResult<String> {
        Ok(self.inner.at(&object_path(kind, name)?))
    }

    fn listed(&self, kind: Kind, dir: &str) -> CasResult<Vec<(String, u64)>> {
        let sub = if dir.is_empty() { String::new() } else { format!("{}/", dir) };
        Ok(self.inner.entries(dir)?.iter().filter(|e| e.attrs.is_file()).filter_map(|e| name_at(kind, &format!("{}{}", sub, e.name)).map(|n| (n, e.attrs.size.unwrap_or(0)))).collect())
    }

    // a replacement of repo.json cut off between its removal and the rename: the newest whole
    // one in tmp/
    fn config_left(&self, leaf: &str) -> CasResult<Option<Vec<u8>>> {
        let i = &self.inner;
        let start = format!("{}.", leaf);
        let all = i.entries("tmp")?;
        let best = all.iter().filter(|e| e.attrs.is_file() && e.name.starts_with(&start)).max_by(|a, b| (a.attrs.mtime(), &a.name).cmp(&(b.attrs.mtime(), &b.name)));
        match best {
            None => Ok(None),
            Some(e) => i.sftp.read_file(&i.at(&format!("tmp/{}", e.name))).map_err(|err| i.err("cannot read", err)),
        }
    }

    fn sweep_tmp(&self) {
        let i = &self.inner;
        if !matches!(i.sftp.stat(&i.at("repo.json")), Ok(Some(a)) if a.is_file()) {
            return;
        }
        let Ok(now) = i.clock() else { return };
        let Ok(all) = i.entries("tmp") else { return };
        for e in all.iter().filter(|e| e.attrs.is_file() && e.attrs.mtime().is_some_and(|t| now.saturating_sub(t) >= TMP_STALE_S)) {
            let _ = i.sftp.remove(&i.at(&format!("tmp/{}", e.name)));
        }
    }
}

// an error of a put after its file in tmp/ is whole: the file goes, unless it holds repo.json
// (which may be gone already)
fn undo_unless_config(kind: Kind, undo: &dyn Fn(CasError) -> CasError, e: CasError) -> CasError {
    if kind == Kind::Config { e } else { undo(e) }
}

impl Store for SftpStore {
    fn location(&self) -> String {
        self.inner.location.clone()
    }

    fn init(&self) -> CasResult<()> {
        let i = &self.inner;
        if !i.entries("")?.is_empty() {
            return Err(CasError::NotEmpty);
        }
        for d in ["data", "index", "snapshots", "locks", "tmp"] {
            i.folder(d)?;
        }
        Ok(())
    }

    fn lock(&self) -> CasResult<StoreLock> {
        let held = lock::acquire(&self.lock, Arc::new(Objects(self.inner.clone())), self.times)?;
        self.sweep_tmp();
        Ok(held)
    }

    fn get(&self, kind: Kind, name: &str) -> CasResult<Option<Vec<u8>>> {
        let i = &self.inner;
        let key = self.key(kind, name)?;
        match i.sftp.read_file(&key).map_err(|e| i.err("cannot read", e))? {
            Some(b) => Ok(Some(b)),
            None if kind == Kind::Config => self.config_left(key.rsplit('/').next().unwrap_or("")),
            None => Ok(None),
        }
    }

    fn get_range(&self, kind: Kind, name: &str, off: u64, len: usize) -> CasResult<Vec<u8>> {
        let i = &self.inner;
        let key = self.key(kind, name)?;
        match i.sftp.read_range(&key, off, len) {
            Ok(b) => Ok(b),
            Err(netfs::Error::NotFound) => Err(CasError::NotFound(format!("{}/{}", i.location, &key[i.root.len()..]))),
            Err(e) => Err(i.err("cannot read", e)),
        }
    }

    fn put(&self, kind: Kind, name: &str, data: &[u8]) -> CasResult<()> {
        let i = &self.inner;
        let rel = object_path(kind, name)?;
        let key = i.at(&rel);
        self.lock.check()?;
        let (dir, leaf) = rel.rsplit_once('/').unwrap_or(("", rel.as_str()));
        i.folder(dir)?;
        i.folder("tmp")?;
        let tmp = i.at(&format!("tmp/{}.{}", leaf, super::tmp_suffix()));
        let undo = |e: CasError| {
            let _ = i.sftp.remove(&tmp);
            e
        };
        i.sftp.write_file(&tmp, data, Write { exclusive: true, fsync: true }).map_err(|e| undo(i.err("cannot write", e)))?;
        self.lock.check().map_err(undo)?;
        let atomic = i.sftp.has(netfs::sftp::proto::EXT_POSIX_RENAME).unwrap_or(false);
        if !atomic {
            // (no atomic replace: the old one goes first -- a put that fails leaves the old
            // object or none; cut off here, repo.json is taken from tmp/ by get)
            i.sftp.remove(&key).map_err(|e| undo_unless_config(kind, &undo, i.err("cannot write", e)))?;
        }
        // a rename is not idempotent, so netfs does not try it again after a broken connection:
        // here it is tried again while its source is there, and one the server carried out (its
        // answer lost) is known by the source gone and the target there with the size
        let retry = i.sftp.retry();
        let mut tries = 0;
        loop {
            tries += 1;
            let Err(e) = i.sftp.rename(&tmp, &key, atomic) else { return Ok(()) };
            let source = i.sftp.stat(&tmp);
            if matches!(source, Ok(None)) && matches!(i.sftp.stat(&key), Ok(Some(a)) if a.is_file() && a.size == Some(data.len() as u64)) {
                return Ok(());
            }
            if matches!(e, netfs::Error::Connection(_)) && tries < retry.attempts && matches!(source, Ok(Some(_))) {
                plat::sleep_ms(retry.wait_ms(tries));
                continue;
            }
            return Err(if kind == Kind::Config { i.err("cannot write", e) } else { undo(i.err("cannot write", e)) });
        }
    }

    fn delete(&self, kind: Kind, name: &str) -> CasResult<()> {
        let i = &self.inner;
        let key = self.key(kind, name)?;
        self.lock.check()?;
        i.sftp.remove(&key).map_err(|e| i.err("cannot delete", e))
    }

    fn list(&self, kind: Kind) -> CasResult<Vec<(String, u64)>> {
        match kind {
            Kind::Config => self.listed(kind, ""),
            Kind::Index => self.listed(kind, "index"),
            Kind::Snapshot => self.listed(kind, "snapshots"),
            Kind::Pack => {
                let mut out = Vec::new();
                for d in self.inner.entries("data")?.iter().filter(|e| e.attrs.is_dir()) {
                    out.extend(self.listed(kind, &format!("data/{}", d.name))?);
                }
                Ok(out)
            }
        }
    }
}

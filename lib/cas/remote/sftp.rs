// sftp -- SftpStore: a repository in a folder of an SFTP server (OpenSSH's sftp-server, a NAS,
// a hosting account), through netfs::sftp::Sftp
//
//   SftpStore::new(sftp, "backups/office")   relative to the folder the session starts in, or
//                                            absolute ("/srv/backup/office")
//   .with_lock_times(LockTimes)
//   .allow_unsynced()                        a server without fsync@openssh.com: puts that are
//                                            not durable (else refused)
//   store.sftp()
//
// Objects as Folder lays them out (remote::object_path) below the folder; tmp/ for files on
// their way, locks/ for lock objects.
//
// A put: the file in tmp/ made exclusively (OPEN with CREAT and EXCL, only the owner's), written,
// synced with fsync@openssh.com, its size checked, then renamed onto the object's name with
// posix-rename@openssh.com -- rename(2) on the server, which replaces a file atomically.  A
// server without fsync@openssh.com cannot make a put durable (the Store rule), so its puts are
// refused unless the caller takes that on (allow_unsynced).  A server without posix-rename gets
// the protocol's RENAME, which only takes a free name: a file that is there (repo.json and a snapshot saved again, the files a repository
// replaces) is then replaced as DavStore replaces those two -- the old version moved aside
// (tmp/<file>.old.<time><random>), the new one renamed onto the free name, the old one removed; a
// failure moves the old one back (only while the lock is held: an attempt -- a rename of the new
// one carried out whose answer was lost and could not be confirmed leaves the new version in
// place while the put fails, which the Store rule allows: the write may have gone through), and
// where it stays, get and list
// read repo.json and snapshots from tmp/ while they are missing and the next holder of the lock
// puts any of them back.  As in DavStore, a reader that finds neither looks at the place again,
// and a delete removes the old versions aside first.  A new version that never got in place is never read.  A
// rename is not idempotent, so netfs does not try it again: the store does, while its source is
// there and the lock still held (asked before every try).  SFTP has no fsync of a folder
// (fsync@openssh.com takes file handles alone): a rename and a REMOVE survive a crash of the
// server as far as its file system keeps them, so after one an object whose put returned may be
// missing and one whose delete returned may be back (a gc's index of a deleted pack among them:
// Repo neither loads nor keeps an index whose pack is gone) -- the durability the Store asks of
// puts and deletes that no SFTP server can be asked for, and so no reason to refuse every server
// (allow_unsynced is for the file's own sync).  Nor can the store settle a request of a session
// that broke: the server may still carry it out later (a RENAME moving aside what a later try
// put in place, say); SFTP has no rename bound to the file it found.
//
// The lock: lock objects under locks/ (remote::lock), each written whole again to renew it.  SFTP
// tells no time of the server's: its clock is the modification time of a small file written to
// tmp/ for each listing of the locks (tmp/clock.<suffix>, removed again), so the times compared are the server's
// file system's on both sides; it is asked before the lock objects are listed (a slow listing
// makes nothing older).  Taking the lock, the store puts back what was moved aside and is
// missing, removes what was moved aside of an object that is there, and removes uploads and
// probes of the clock in tmp/ older than a day (the store knows its files by name alone,
// remote::tmp_name: tmp/ is the store's, and a file of another's there that has one of its
// names -- <object file>.<24 hex digits>, <object file>.old.<24 hex digits>,
// clock.<24 hex digits> -- is taken for its own; any other name is never removed) -- each removal asking the lock first, stopping once it
// is lost (and then no lock is handed out).  As in DavStore, tidying is best effort: a lock
// taken says nothing of a tidy tmp/.  As in DavStore, every removal asks the write's lock before its
// first try, a replacement removes older versions aside first, get_range of repo.json and
// snapshots sees what get sees, and init takes a crashed create's leftovers for no repository
// (anything else in locks/ or tmp/ is somebody's: NotEmpty);
// the upload to tmp/ goes, and is tried again, only under the write's lock, and puts and deletes
// of repo.json and snapshots through one store never interleave.  Deletes are tried again only while the lock is held.  Listings are
// READDIR to the end; one that breaks off is an error, never a part (gc).  A folder that is not
// there has no objects, as in Folder.
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use netfs::sftp::{Sftp, Write};
use plat::sync::Mutex;

use super::lock::{self, LockRoom, LockState, LockTimes, Ticket};
use super::{aside_of, io_err, name_at, object_path, tmp_name, Own, ASIDE, CLOCK};
use crate::store::{Kind, Store, StoreLock};
use crate::{CasError, CasResult};

/// files of tmp/ this old are what a crash left
const TMP_STALE_S: i64 = 86_400;

/// what this store makes in tmp/ besides uploads (remote::tmp_name): old versions of every kind
/// (a put without posix-rename replaces any object that is there that way) and probes of the clock
const OWN: Own = Own { asides: &[Kind::Config, Kind::Pack, Kind::Index, Kind::Snapshot], clock: true };

/// a repository in a folder of an SFTP server
pub struct SftpStore {
    inner: Arc<Inner>,
    lock: Arc<LockState>,
    times: LockTimes,
    /// puts on a server without fsync@openssh.com taken on (not durable)
    unsynced: bool,
}

struct Inner {
    sftp: Sftp,
    /// "" (the session's folder), "backups/office/" or "/srv/backup/"
    root: String,
    location: String,
    /// folders known to be there (relative to the root, without '/' at the end)
    made: Mutex<BTreeSet<String>>,
    /// held by a put or delete of repo.json or a snapshot from its first look to its last step
    replacing: Mutex<()>,
}

impl Inner {
    fn err(&self, what: &str, e: netfs::Error) -> CasError {
        io_err(&self.location, what, e)
    }

    fn at(&self, rel: &str) -> String {
        format!("{}{}", self.root, rel)
    }

    // a folder below the root and its parents, made where they are not there (known by their
    // full paths alone: a root named like one of the store's folders, "tmp", is no "tmp/" below it)
    fn folder(&self, rel: &str) -> CasResult<()> {
        let rel = rel.trim_matches('/');
        let full = self.at(rel);
        let full = full.trim_end_matches('/');
        if self.made.lock().contains(full) {
            return Ok(());
        }
        // the root's own folders first ("backups", "backups/office"), then those below it
        let mut at = String::new();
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
        // (a probe whose connection broke after it was made is left for tidy_tmp: the next try
        // takes a new name, as a put does)
        let retry = self.sftp.retry();
        let mut tries = 0;
        let probe = loop {
            tries += 1;
            let probe = self.at(&format!("tmp/{}.{}", CLOCK, super::tmp_suffix()));
            match self.sftp.write_file(&probe, b"", Write { exclusive: true, fsync: false }) {
                Ok(_) => break probe,
                Err(netfs::Error::Connection(_)) if tries < retry.attempts => plat::sleep_ms(retry.wait_ms(tries)),
                Err(e) => return Err(self.err("cannot ask the clock of", e)),
            }
        };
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
        // (the clock asked before the listing: a listing that takes long must not make the
        // objects it lists older than they were)
        let now = i.clock()?;
        let mut out = Vec::new();
        for e in i.entries("locks")?.iter().filter(|e| e.attrs.is_file()) {
            if let Some(n) = e.name.strip_suffix(".lock").filter(|n| lock::lock_name_ok(n)) {
                // (a lock object without its time cannot be aged: taken for 1970 it would look
                // stale and another holder's lock would be passed over)
                let t = e.attrs.mtime().ok_or_else(|| CasError::Io(format!("{}: the lock object {} is listed without its time", i.location, e.name)))?;
                out.push((String::from(n), t));
            }
        }
        Ok((out, now))
    }

    fn write(&self, name: &str, body: &[u8]) -> CasResult<()> {
        self.write_if(name, body, &|| true)
    }

    fn write_if(&self, name: &str, body: &[u8], go: &dyn Fn() -> bool) -> CasResult<()> {
        let i = &self.0;
        i.folder("locks")?;
        i.sftp.write_file_if(&i.at(&format!("locks/{}.lock", name)), body, Write::default(), go).map(|_| ()).map_err(|e| i.err("cannot write the lock of", e))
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
        SftpStore { inner: Arc::new(Inner { sftp, root, location, made: Mutex::new(BTreeSet::new()), replacing: Mutex::new(()) }), lock: LockState::new(), times: LockTimes::default(), unsynced: false }
    }

    /// Puts on a server without fsync@openssh.com, where none is durable: a crash of the server
    /// may lose an object whose put returned (the Store rule asks otherwise).  Without this such
    /// a server's puts are refused.
    pub fn allow_unsynced(mut self) -> SftpStore {
        self.unsynced = true;
        self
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

    // the files of tmp/ (name, size, time), newest first
    fn tmp_files(&self) -> CasResult<Vec<(String, u64, i64)>> {
        let mut v: Vec<(String, u64, i64)> = self.inner.entries("tmp")?.into_iter().filter(|e| e.attrs.is_file()).map(|e| (e.name.clone(), e.attrs.size.unwrap_or(0), e.attrs.mtime().unwrap_or(0))).collect();
        v.sort_by(|a, b| (b.2, &b.0).cmp(&(a.2, &a.0)));
        Ok(v)
    }

    // the old versions of `leaf` moved aside in tmp/ (their names), newest first
    fn aside(&self, leaf: &str) -> CasResult<Vec<String>> {
        Ok(self.tmp_files()?.into_iter().filter(|(n, _, _)| tmp_name(n, &OWN) == Some((leaf, true))).map(|(n, _, _)| n).collect())
    }

    // rename `from` onto `to` (a file of `size` bytes; `replace`: posix-rename), the lock asked
    // before every try: tried again after a broken connection while `from` is there; one the
    // server carried out with its answer lost is known by `from` gone and `to` there with the size
    fn shift(&self, from: &str, to: &str, size: u64, replace: bool, ticket: Ticket) -> CasResult<()> {
        let i = &self.inner;
        let retry = i.sftp.retry();
        let mut tries = 0;
        loop {
            self.lock.guard(ticket)?;
            tries += 1;
            // (the lock asked again right before it is sent, once its session is there: a new
            // session after a broken connection may take until the lock is gone)
            let Err(e) = i.sftp.rename_if(from, to, replace, &|| self.lock.still(ticket)) else { return Ok(()) };
            let source = i.sftp.stat(from);
            if matches!(source, Ok(None)) && matches!(i.sftp.stat(to), Ok(Some(a)) if a.is_file() && a.size == Some(size)) {
                return Ok(());
            }
            if matches!(e, netfs::Error::Connection(_)) && tries < retry.attempts && matches!(source, Ok(Some(_))) {
                plat::sleep_ms(retry.wait_ms(tries));
                continue;
            }
            return Err(i.err("cannot write", e));
        }
    }

    // Once the lock is held: an old version moved aside whose object is missing goes back in
    // place (the newest), the others of an object that is there go; uploads and probes of the
    // clock go once they are a day old (what a crash left).  Files of tmp/ this store does not
    // make (tmp_name) are left alone.  Best effort: a listing of tmp/ that fails ends it, a
    // removal that fails is passed over -- the lock is handed out all the same (only a lock lost
    // on the way keeps it back).
    fn tidy_tmp(&self) {
        let i = &self.inner;
        let Ok(files) = self.tmp_files() else { return };
        let now = i.clock().ok();
        // (each removal asks the lock first and before its tries again: a holder that lost it
        // stops and leaves the rest to the next one)
        let Ok(ticket) = self.lock.begin() else { return };
        let remove = |path: &str| -> bool { !matches!(self.remove_under(path, ticket), Err(CasError::InUse)) };
        let mut done: BTreeMap<String, bool> = BTreeMap::new();
        for (name, size, t) in &files {
            let path = i.at(&format!("tmp/{}", name));
            let leaf = match tmp_name(name, &OWN) {
                None => continue,
                Some((_, false)) => {
                    if now.is_some_and(|n| *t != 0 && n.saturating_sub(*t) >= TMP_STALE_S) && !remove(&path) {
                        return;
                    }
                    continue;
                }
                Some((leaf, true)) => leaf,
            };
            let Some(key) = aside_of(leaf).and_then(|(kind, n)| self.key(kind, &n).ok()) else { continue };
            let go = match done.get(leaf) {
                Some(g) => *g,
                None => {
                    let g = match i.sftp.stat(&key) {
                        Ok(Some(a)) if a.is_file() => true,
                        Ok(None) if self.shift(&path, &key, *size, false, ticket).is_ok() => {
                            done.insert(String::from(leaf), true);
                            continue;
                        }
                        _ => false,
                    };
                    done.insert(String::from(leaf), g);
                    g
                }
            };
            if go && !remove(&path) {
                return;
            }
        }
    }

    // The objects of a kind a replacement sets aside (repo.json, snapshots): those in place and
    // the old versions aside whose object is missing -- the place listed before and after tmp/,
    // as DavStore does (a replacement under way is aside while tmp/ is listed, or in place again
    // by the second listing).
    fn listed_aside(&self, kind: Kind, dir: &str) -> CasResult<Vec<(String, u64)>> {
        // (under the lock of this store's replacements, as get)
        let _one = self.inner.replacing.lock();
        let mut out = self.listed(kind, dir)?;
        let files = self.tmp_files()?;
        for (n, size) in self.listed(kind, dir)? {
            if !out.iter().any(|(m, _)| *m == n) {
                out.push((n, size));
            }
        }
        for (n, size, _) in files {
            let Some((leaf, true)) = tmp_name(&n, &OWN) else { continue };
            if let Some((k, id)) = aside_of(leaf) {
                if k == kind && !out.iter().any(|(m, _)| *m == id) {
                    out.push((id, size));
                }
            }
        }
        Ok(out)
    }

    // InUse once the write's lock (`ticket`) is lost or given up, else `e`
    fn lost_or(&self, ticket: Ticket, e: CasError) -> CasError {
        if self.lock.lost() || !self.lock.same(ticket) { CasError::InUse } else { e }
    }

    // a removal under the write's lock, asked before its first try and its tries again (InUse,
    // nothing sent, once it is gone)
    fn remove_under(&self, path: &str, ticket: Ticket) -> CasResult<()> {
        let i = &self.inner;
        self.lock.guard(ticket)?;
        i.sftp.remove_if(path, &|| self.lock.still(ticket)).map_err(|e| self.lost_or(ticket, i.err("cannot delete", e)))
    }
}

/// the folders of a repository's place: a place with nothing but these (data/, index/ and
/// snapshots/ empty, lock objects in locks/, the store's own files in tmp/) is one a create that
/// crashed left -- no repository; anything else there is somebody's
const OWN_DIRS: [&str; 5] = ["data", "index", "snapshots", "locks", "tmp"];

impl Store for SftpStore {
    fn location(&self) -> String {
        self.inner.location.clone()
    }

    fn init(&self) -> CasResult<()> {
        let i = &self.inner;
        // (what a create that crashed left -- the folders, lock objects, files on their way -- is
        // no repository: the lock decides about a holder still there)
        for e in i.entries("")? {
            let own = e.attrs.is_dir() && OWN_DIRS.contains(&e.name.as_str());
            if !own {
                return Err(CasError::NotEmpty);
            }
            let ours: fn(&netfs::sftp::proto::Name) -> bool = match e.name.as_str() {
                "locks" => |f| f.attrs.is_file() && f.name.strip_suffix(".lock").is_some_and(lock::lock_name_ok),
                "tmp" => |f| f.attrs.is_file() && tmp_name(&f.name, &OWN).is_some(),
                _ => |_| false,
            };
            if !i.entries(&e.name)?.iter().all(ours) {
                return Err(CasError::NotEmpty);
            }
        }
        for d in ["data", "index", "snapshots", "locks", "tmp"] {
            i.folder(d)?;
        }
        Ok(())
    }

    fn lock(&self) -> CasResult<StoreLock> {
        let held = lock::acquire(&self.lock, Arc::new(Objects(self.inner.clone())), self.times)?;
        self.tidy_tmp();
        // (lost while tidying: no guard that would protect nothing)
        if !self.lock.held() {
            drop(held);
            return Err(CasError::InUse);
        }
        Ok(held)
    }

    fn get(&self, kind: Kind, name: &str) -> CasResult<Option<Vec<u8>>> {
        let i = &self.inner;
        let key = self.key(kind, name)?;
        let read = |path: &str| i.sftp.read_file(path).map_err(|e| i.err("cannot read", e));
        if let Some(b) = read(&key)? {
            return Ok(Some(b));
        }
        if !matches!(kind, Kind::Config | Kind::Snapshot) {
            return Ok(None);
        }
        // a replacement that left its old version in tmp/ -- or one under way, whose new
        // version is in place by the time its old one has gone from tmp/: the place again.
        // (Under the lock of this store's replacements: two of them one after the other could
        // else hide the object from each of the reads in turn.)
        let _one = i.replacing.lock();
        if let Some(b) = read(&key)? {
            return Ok(Some(b));
        }
        if let Some(n) = self.aside(key.rsplit('/').next().unwrap_or(""))?.first() {
            if let Some(b) = read(&i.at(&format!("tmp/{}", n)))? {
                return Ok(Some(b));
            }
        }
        read(&key)
    }

    fn get_range(&self, kind: Kind, name: &str, off: u64, len: usize) -> CasResult<Vec<u8>> {
        let i = &self.inner;
        let key = self.key(kind, name)?;
        match i.sftp.read_range(&key, off, len) {
            Ok(b) => Ok(b),
            // (repo.json and snapshots: what get finds, an old version aside among it)
            Err(netfs::Error::NotFound) if matches!(kind, Kind::Config | Kind::Snapshot) => match self.get(kind, name)? {
                Some(b) => {
                    let s = usize::try_from(off).unwrap_or(usize::MAX).min(b.len());
                    Ok(Vec::from(&b[s..s.saturating_add(len).min(b.len())]))
                }
                None => Err(CasError::NotFound(format!("{}/{}", i.location, &key[i.root.len()..]))),
            },
            Err(netfs::Error::NotFound) => Err(CasError::NotFound(format!("{}/{}", i.location, &key[i.root.len()..]))),
            Err(e) => Err(i.err("cannot read", e)),
        }
    }

    fn put(&self, kind: Kind, name: &str, data: &[u8]) -> CasResult<()> {
        let i = &self.inner;
        let rel = object_path(kind, name)?;
        let key = i.at(&rel);
        // (every step after this under the lock it began with, still held)
        let ticket = self.lock.begin()?;
        // (a replacement of repo.json or a snapshot: one of this store at a time)
        let _one = matches!(kind, Kind::Config | Kind::Snapshot).then(|| i.replacing.lock());
        let (dir, leaf) = rel.rsplit_once('/').unwrap_or(("", rel.as_str()));
        // (durable or refused: a server without fsync@openssh.com cannot sync the file)
        if !self.unsynced && !i.sftp.has(netfs::sftp::proto::EXT_FSYNC).map_err(|e| i.err("cannot write", e))? {
            return Err(CasError::Io(format!("{}: the server has no fsync@openssh.com, so a put would not be durable (SftpStore::allow_unsynced takes that on)", i.location)));
        }
        i.folder(dir)?;
        i.folder("tmp")?;
        // (sent, and tried again, only under the write's lock.  A try whose connection broke after
        // its file was made is not written again -- whose file the name holds then cannot be
        // told -- so the next try takes a new name, and the file of the one before is left for
        // the next holder's tidy_tmp)
        let retry = i.sftp.retry();
        let mut tries = 0;
        let tmp = loop {
            tries += 1;
            let tmp = i.at(&format!("tmp/{}.{}", leaf, super::tmp_suffix()));
            self.lock.guard(ticket)?;
            match i.sftp.write_file_if(&tmp, data, Write { exclusive: true, fsync: true }, &|| self.lock.still(ticket)) {
                Ok(synced) if synced || self.unsynced => break tmp,
                Ok(_) => {
                    let _ = self.remove_under(&tmp, ticket);
                    return Err(CasError::Io(format!("{}: the file was not synced (fsync@openssh.com), so the put would not be durable", i.location)));
                }
                Err(netfs::Error::Connection(_)) if tries < retry.attempts => plat::sleep_ms(retry.wait_ms(tries)),
                Err(e) => {
                    // (the file in tmp/ goes under the write's lock only: else the next holder's
                    // tidy_tmp)
                    let _ = self.remove_under(&tmp, ticket);
                    return Err(self.lost_or(ticket, i.err("cannot write", e)));
                }
            }
        };
        let undo = |e: CasError| {
            let _ = self.remove_under(&tmp, ticket);
            e
        };
        let size = data.len() as u64;
        // (posix-rename replaces atomically)
        let atomic = i.sftp.has(netfs::sftp::proto::EXT_POSIX_RENAME).unwrap_or(false);
        if atomic {
            return self.shift(&tmp, &key, size, true, ticket).map_err(|e| self.lost_or(ticket, undo(e)));
        }
        let old = match i.sftp.stat(&key) {
            Ok(Some(a)) if a.is_file() => Some(a.size.unwrap_or(0)),
            Ok(_) => None,
            Err(e) => return Err(undo(i.err("cannot write", e))),
        };
        let Some(old_size) = old else {
            return self.shift(&tmp, &key, size, false, ticket).map_err(|e| self.lost_or(ticket, undo(e)));
        };
        // older versions still aside go first, while this one is in place; where they cannot
        // go, nothing moves
        for n in self.aside(leaf).map_err(&undo)? {
            self.remove_under(&i.at(&format!("tmp/{}", n)), ticket).map_err(|e| self.lost_or(ticket, undo(e)))?;
        }
        // a replacement without posix-rename (repo.json, a snapshot saved again; any object the
        // caller replaces): the old one aside, the new one onto the free name, the old one gone; a
        // failure puts the old one back (RENAME: never over another), or leaves it in tmp/
        let aside = i.at(&format!("tmp/{}{}{}", leaf, ASIDE, super::tmp_suffix()));
        self.shift(&key, &aside, old_size, false, ticket).map_err(|e| self.lost_or(ticket, undo(e)))?;
        if let Err(e) = self.shift(&tmp, &key, size, false, ticket) {
            // (back only while the lock is held: else it stays in tmp/ for the next holder)
            let _ = self.shift(&aside, &key, old_size, false, ticket);
            return Err(self.lost_or(ticket, undo(e)));
        }
        let _ = self.remove_under(&aside, ticket);
        Ok(())
    }

    fn delete(&self, kind: Kind, name: &str) -> CasResult<()> {
        let i = &self.inner;
        let key = self.key(kind, name)?;
        // (every removal asks the lock it began with, before its first try and its tries again)
        let ticket = self.lock.begin()?;
        let _one = matches!(kind, Kind::Config | Kind::Snapshot).then(|| i.replacing.lock());
        // old versions left aside first, oldest first (they would else come back in its place --
        // tidy_tmp puts back an old version whose object is missing, and a put without
        // posix-rename sets aside any kind): cut off on the way, what was read before is still
        // what is read.  (For a pack or an index that costs a listing of tmp/ per delete.)
        if OWN.asides.contains(&kind) {
            for n in self.aside(key.rsplit('/').next().unwrap_or(""))?.iter().rev() {
                self.remove_under(&i.at(&format!("tmp/{}", n)), ticket)?;
            }
        }
        self.remove_under(&key, ticket)
    }

    fn list(&self, kind: Kind) -> CasResult<Vec<(String, u64)>> {
        match kind {
            Kind::Config => self.listed_aside(kind, ""),
            Kind::Index => self.listed(kind, "index"),
            Kind::Snapshot => self.listed_aside(kind, "snapshots"),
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

// dav -- DavStore: a repository in a folder of a WebDAV server (Nextcloud, Apache mod_dav,
// nginx, rclone serve webdav, a NAS, ...), through netfs::dav::Dav
//
//   DavStore::new(dav, "backups/office")   prefix "" is the base folder itself
//   .with_lock_times(LockTimes) / .with_lock(DavLock::Auto | Objects | Server)
//   store.dav()
//
// Objects as Folder lays them out (remote::object_path) below PREFIX/; tmp/ for files on their
// way, locks/ for lock objects, LOCK for a server's lock.
//
// A put: PUT to tmp/<file>.<time><random>, its size asked back (a server that stored less is an
// error), then MOVE onto the object's name (folders made as needed, data/<xx> on first use).
// Onto a free name MOVE is a rename on the server, atomic; a PUT straight onto the name may
// write in place.  Packs and indexes never replace anything (their names are new).  repo.json
// and a snapshot saved again do, and a MOVE that overwrites removes the target first (RFC 4918
// 9.9.3) -- cut off in between, neither version would be in place.  So the old one is moved aside
// first (tmp/<file>.old.<time><random>, a rename), the new one moved onto the free name, the old
// one removed; a failure on the way moves the old one back -- while the lock is held: a holder
// that lost it leaves the old one aside (the next one may want the free name).  Where it stays,
// the old one lies whole in tmp/: get and list take it from there while the object is missing
// (the newest, for get), and the next holder of the lock puts it back.  A reader that finds
// neither looks at the place again (get: after tmp/; list: the place before and after tmp/), so
// a replacement that finishes between its looks is not taken for a missing object.  A delete
// removes the old versions aside first, oldest first: cut off on the way, what was read before is
// still read.  A new version that never got in place is never read (it was not stored as far as
// anyone was told).  MOVE is not idempotent, so netfs
// does not try it again: the store does, while its source is there and the lock still held
// (asked before every try), and knows one the server carried out with its answer lost by the
// source gone and the target there with the size.  Durable as far as the server makes a finished
// PUT and MOVE durable.
//
// The lock: DavLock::Auto takes the server's own lock where OPTIONS names class 2 -- an
// exclusive write lock on PREFIX/LOCK for stale_s, renewed with its token, Locked while another
// holds it, lost when the server no longer knows the token -- and lock objects under locks/
// otherwise (remote::lock, as S3Store).  A server may grant its lock for less than asked (nginx's
// dav-ext: a minute unless set): the time its answer names is what counts -- shorter than
// lost_ms, the lock is renewed every quarter of it, checked before a write after half and lost
// after three quarters (before the server lets it go); a server that does not name it, or a
// renewal granted for less than that, holds no lock (DavLock::Objects takes lock objects).  Every
// holder of a repository must take it the same way (the server's lock and lock objects do not
// see each other); Auto does on the same server, and mixing them is the operator's to avoid.
// Taking the lock, the store puts back what was moved aside and is missing, removes what was
// moved aside of an object that is there, and removes uploads in tmp/ older than a day (what a
// crash left; a file of tmp/ the store does not make -- tmp_name -- is never removed) -- each
// removal asking the lock first, stopping once it is lost (and then no lock is handed out).
// Tidying is best effort: where tmp/ cannot be listed it ends, a removal that fails for another
// reason than the lock is passed over, and the lock is handed out all the same -- a lock taken
// says nothing of a tidy tmp/ (what is left waits for the next holder; get and list read old
// versions aside meanwhile).  Every removal asks the write's lock before its first try and its
// tries again; one the server only accepted (202) counts once the file is gone.  The upload to tmp/ goes, and is
// tried again, only under the write's lock too; a renewal of the server's lock is tried again
// only within lost_ms.  Two puts or deletes of repo.json or a snapshot through one store never
// interleave (one waits for the other from its first look at the place).  A replacement removes older
// versions still aside before it moves the one in place aside (where they cannot go, it stops);
// get_range of repo.json and snapshots sees what get sees.  init takes a place with nothing but
// the repository's own folders (empty but for lock objects in locks/ and the store's own files
// in tmp/) and LOCK for one a create that crashed left; anything else there is somebody's
// (NotEmpty).  A folder that is there but refuses MKCOL is asked for with its '/'.  Listings: PROPFIND with
// Depth 1, checked by netfs; one that fails is an error, never a part (gc).  A folder that is not
// there has no objects, as in Folder.
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use netfs::dav::Dav;
use plat::sync::Mutex;

use super::lock::{self, LockKeeper, LockRoom, LockState, LockTimes, Ticket};
use super::{io_err, name_at, object_path};
use crate::store::{Kind, Store, StoreLock};
use crate::{CasError, CasResult};

/// how a DavStore locks its repository
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DavLock {
    /// the server's own lock where it has class 2, else lock objects
    Auto,
    /// lock objects under locks/ (remote::lock)
    Objects,
    /// the server's own lock on PREFIX/LOCK
    Server,
}

/// files of tmp/ this old are what a crash left
const TMP_STALE_S: i64 = 86_400;

/// what follows the file's name in tmp/ for an old version moved aside ("repo.json.old.<time>")
const ASIDE: &str = ".old.";

/// A file of tmp/ this store makes, as (the object's file name, whether an old version moved
/// aside): an upload `<leaf>.<suffix>`, `leaf` an object's file name (repo.json, <pack>.pack,
/// <pack>.idx, <id>.snap), or an old version `<leaf>.old.<suffix>` of repo.json or a snapshot,
/// the suffix tmp_suffix's (24 hex digits).
/// Anything else in tmp/ is not this store's: never removed, and a place that holds it is no
/// place for a new repository.
fn tmp_name(name: &str) -> Option<(&str, bool)> {
    let (head, suffix) = name.rsplit_once('.')?;
    if suffix.len() != 24 || !suffix.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return None;
    }
    let (leaf, aside) = match head.strip_suffix(ASIDE.trim_end_matches('.')) {
        Some(l) => (l, true),
        None => (head, false),
    };
    // (old versions are set aside of repo.json and snapshots only: a pack or index aside is
    // nothing this store makes)
    let object = [(Kind::Config, ".json"), (Kind::Pack, ".pack"), (Kind::Index, ".idx"), (Kind::Snapshot, ".snap")]
        .iter()
        .filter(|(k, _)| !aside || matches!(k, Kind::Config | Kind::Snapshot))
        .any(|(k, end)| leaf.strip_suffix(end).is_some_and(|stem| object_path(*k, stem).is_ok_and(|p| p.rsplit('/').next() == Some(leaf))));
    object.then_some((leaf, aside))
}

/// the object (kind, name) whose old version lies in tmp/ as `leaf` + ASIDE + ...
fn aside_of(leaf: &str) -> Option<(Kind, String)> {
    if let Some(n) = name_at(Kind::Config, leaf) {
        return Some((Kind::Config, n));
    }
    name_at(Kind::Snapshot, &format!("snapshots/{}", leaf)).map(|n| (Kind::Snapshot, n))
}

/// a repository in a folder of a WebDAV server
pub struct DavStore {
    inner: Arc<Inner>,
    lock: Arc<LockState>,
    times: LockTimes,
    how: DavLock,
}

struct Inner {
    dav: Dav,
    /// "" or "backups/office/"
    prefix: String,
    location: String,
    /// folders known to be there (relative to the base, without '/' at the end)
    made: Mutex<BTreeSet<String>>,
    /// held by a put or delete of repo.json or a snapshot from its first look at the place to
    /// its last step: two of this store never interleave their moves aside and back
    replacing: Mutex<()>,
}

impl Inner {
    fn err(&self, what: &str, e: netfs::Error) -> CasError {
        io_err(&self.location, what, e)
    }

    fn at(&self, rel: &str) -> String {
        format!("{}{}", self.prefix, rel)
    }

    // the folder (relative to the base) and its parents, made where they are not there
    fn folder(&self, dir: &str) -> CasResult<()> {
        let dir = dir.trim_matches('/');
        if dir.is_empty() || self.made.lock().contains(dir) {
            return Ok(());
        }
        let mut at = String::new();
        for part in dir.split('/') {
            if !at.is_empty() {
                at.push('/');
            }
            at.push_str(part);
            if self.made.lock().contains(&at) {
                continue;
            }
            // (a folder that is there may still refuse MKCOL with 403, 409 or 423 rather than
            // 405 -- a share whose parent the user may not write in: there is what counts, asked
            // with its '/', which a server that redirects a folder without it answers)
            if let Err(e) = self.dav.mkcol(&at) {
                if !matches!(self.dav.stat(&format!("{}/", at)), Ok(Some(d)) if d.dir) {
                    return Err(self.err("cannot make a folder in", e));
                }
            }
            self.made.lock().insert(at.clone());
        }
        Ok(())
    }

    // the files of a folder (relative to the base) as (name, size, modified); none when the
    // folder is not there
    fn files(&self, dir: &str) -> CasResult<(Vec<netfs::dav::Entry>, Option<i64>)> {
        match self.dav.list(dir) {
            Ok(l) => Ok((l.entries, l.server_time)),
            Err(netfs::Error::NotFound) => Ok((Vec::new(), None)),
            Err(e) => Err(self.err("cannot list", e)),
        }
    }

}

/// the lock objects in PREFIX/locks/
struct Objects(Arc<Inner>);

impl LockRoom for Objects {
    fn locks(&self) -> CasResult<(Vec<(String, i64)>, i64)> {
        let (files, t) = self.0.files(&self.0.at("locks"))?;
        let mut out = Vec::new();
        for e in files.iter().filter(|e| !e.dir) {
            if let Some(n) = e.name().strip_suffix(".lock").filter(|n| lock::lock_name_ok(n)) {
                out.push((String::from(n), e.modified));
            }
        }
        // the lock objects' times are the server's: without its clock (Date) they cannot be
        // aged (the local clock against them would take a fresh lock for stale); no lock
        // objects, nothing to age (a locks/ folder not made yet)
        let now = match t {
            Some(t) => t,
            None if out.is_empty() => 0,
            None => return Err(CasError::Io(format!("{}: the listing of the locks came without the server's time (Date)", self.0.location))),
        };
        Ok((out, now))
    }

    fn write(&self, name: &str, body: &[u8]) -> CasResult<()> {
        self.write_if(name, body, &|| true)
    }

    fn write_if(&self, name: &str, body: &[u8], go: &dyn Fn() -> bool) -> CasResult<()> {
        let i = &self.0;
        i.folder(&i.at("locks"))?;
        i.dav.put_if(&i.at(&format!("locks/{}.lock", name)), body, go).map_err(|e| i.err("cannot write the lock of", e))
    }

    fn remove(&self, name: &str) -> CasResult<()> {
        let i = &self.0;
        i.dav.delete(&i.at(&format!("locks/{}.lock", name))).map_err(|e| i.err("cannot remove the lock of", e))
    }
}

/// the server's own lock on PREFIX/LOCK
struct ServerLock {
    inner: Arc<Inner>,
    timeout_s: u32,
    /// the lock's lost_ms: every renewal must be granted for longer
    lost_ms: u32,
}

impl LockKeeper for ServerLock {
    // (one request, tried again only in time: after lost_ms a LOCK that gets through might keep
    // the server's lock for another timeout; the state asks again after it)
    fn renew(&self, token: &str, in_time: &dyn Fn() -> bool) -> CasResult<bool> {
        let i = &self.inner;
        match i.dav.refresh_if(&i.at("LOCK"), token, self.timeout_s, in_time).map_err(|e| i.err("cannot renew the lock of", e))? {
            None => Ok(false),
            // granted for less than the lock counts on (or not said): it could run out before
            // the holder finds it lost -- given up
            Some(l) => Ok(outlasts(l.timeout_s, self.lost_ms)),
        }
    }

    fn release(&self, token: &str) {
        let i = &self.inner;
        let _ = i.dav.unlock(&i.at("LOCK"), token);
    }
}

/// The end of a file name in tmp/: the local time (in nanoseconds, never the same twice in this
/// process) before a random part, so of two left behind in the same second of the server's clock
/// the later one sorts last.
fn tmp_suffix() -> String {
    static LAST: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
    let now = u64::try_from(plat::unix_time_ns()).unwrap_or(0);
    let mut prev = LAST.load(core::sync::atomic::Ordering::SeqCst);
    let t = loop {
        let t = now.max(prev + 1);
        match LAST.compare_exchange(prev, t, core::sync::atomic::Ordering::SeqCst, core::sync::atomic::Ordering::SeqCst) {
            Ok(_) => break t,
            Err(p) => prev = p,
        }
    };
    format!("{:016x}{}", t, crypto::hex(&plat::random_bytes::<4>()))
}

/// whether a server lock granted for `granted_s` outlasts `lost_ms`
fn outlasts(granted_s: Option<u32>, lost_ms: u32) -> bool {
    granted_s.is_some_and(|g| u64::from(g) * 1000 > u64::from(lost_ms))
}

/// The lock's times for a server lock granted for `granted_s` (None: not said): as they are while
/// the grant outlasts lost_ms; else renewed every quarter of it, checked before a write after half
/// of it and lost after three quarters.  None for a grant not said or of 0 s.
fn fit(t: LockTimes, granted_s: Option<u32>) -> Option<LockTimes> {
    let g = granted_s.filter(|g| *g > 0)?;
    if outlasts(Some(g), t.lost_ms) {
        return Some(t);
    }
    let part = |num: u64, den: u64| u32::try_from(u64::from(g) * 1000 * num / den).unwrap_or(u32::MAX).max(1);
    Some(LockTimes { stale_s: t.stale_s, refresh_ms: t.refresh_ms.min(part(1, 4)), check_ms: t.check_ms.min(part(1, 2)), lost_ms: part(3, 4) })
}

impl DavStore {
    /// the repository in the folder `prefix` ("backups/office"; "" for the base) of `dav`
    pub fn new(dav: Dav, prefix: &str) -> DavStore {
        let p = prefix.trim_matches('/');
        let base = dav.location();
        let location = if p.is_empty() { base } else { format!("{}{}", base, p) };
        let prefix = if p.is_empty() { String::new() } else { format!("{}/", p) };
        DavStore { inner: Arc::new(Inner { dav, prefix, location, made: Mutex::new(BTreeSet::new()), replacing: Mutex::new(()) }), lock: LockState::new(), times: LockTimes::default(), how: DavLock::Auto }
    }

    /// the times of the lock (LockTimes::default: 30 minutes)
    pub fn with_lock_times(mut self, t: LockTimes) -> DavStore {
        self.times = t;
        self
    }

    /// how the repository is locked (DavLock::Auto by default)
    pub fn with_lock(mut self, how: DavLock) -> DavStore {
        self.how = how;
        self
    }

    pub fn dav(&self) -> &Dav {
        &self.inner.dav
    }

    // where an object lies, relative to the base
    fn key(&self, kind: Kind, name: &str) -> CasResult<String> {
        Ok(self.inner.at(&object_path(kind, name)?))
    }

    // the objects of a kind in a folder of the repository
    fn listed(&self, kind: Kind, dir: &str) -> CasResult<Vec<(String, u64)>> {
        let i = &self.inner;
        let (files, _) = i.files(&i.at(dir))?;
        let sub = if dir.is_empty() { String::new() } else { format!("{}/", dir) };
        Ok(files.iter().filter(|e| !e.dir).filter_map(|e| name_at(kind, &format!("{}{}", sub, e.name())).map(|n| (n, e.size))).collect())
    }

    // the files of tmp/, newest first
    fn tmp_files(&self) -> CasResult<(Vec<netfs::dav::Entry>, Option<i64>)> {
        let i = &self.inner;
        let (mut files, now) = i.files(&i.at("tmp"))?;
        files.retain(|e| !e.dir);
        files.sort_by(|a, b| (b.modified, b.name()).cmp(&(a.modified, a.name())));
        Ok((files, now))
    }

    // the old versions of `leaf` moved aside in tmp/, newest first
    fn aside(&self, leaf: &str) -> CasResult<Vec<netfs::dav::Entry>> {
        Ok(self.tmp_files()?.0.into_iter().filter(|e| tmp_name(e.name()) == Some((leaf, true))).collect())
    }

    // MOVE `from` onto `to` (a file of `size` bytes), the write's lock (`ticket`) asked before
    // every try: tried again after a transient failure while `from` is there; one the server
    // carried out with its answer lost is known by `from` gone and `to` there with the size
    fn shift(&self, from: &str, to: &str, size: u64, overwrite: bool, ticket: Ticket) -> CasResult<()> {
        let i = &self.inner;
        let retry = i.dav.retry();
        let mut tries = 0;
        loop {
            self.lock.guard(ticket)?;
            tries += 1;
            let Err(e) = i.dav.move_to(from, to, overwrite) else { return Ok(()) };
            let source = i.dav.stat(from);
            if matches!(source, Ok(None)) && matches!(i.dav.stat(to), Ok(Some(t)) if !t.dir && t.size == size) {
                return Ok(());
            }
            let transient = match &e {
                netfs::Error::Http(h) => netfs::Retry::net_transient(h),
                netfs::Error::Server { status, .. } => netfs::Retry::status_transient(*status),
                _ => false,
            };
            if transient && tries < retry.attempts && matches!(source, Ok(Some(_))) {
                plat::sleep_ms(retry.wait_ms(tries));
                continue;
            }
            return Err(i.err("cannot write", e));
        }
    }

    // Once the lock is held: an old version moved aside whose object is missing goes back in
    // place (the newest), the others of an object that is there go; uploads go once they are a
    // day old (what a crash left).  Files of tmp/ this store does not make (tmp_name) are left
    // alone.  Best effort: a listing of tmp/ that fails ends it, a removal that fails is passed
    // over -- the lock is handed out all the same (only a lock lost on the way keeps it back).
    fn tidy_tmp(&self) {
        let i = &self.inner;
        let Ok((files, now)) = self.tmp_files() else { return };
        let Ok(ticket) = self.lock.begin() else { return };
        // (each removal asks the lock first and before its tries again: a holder that lost it
        // stops and leaves the rest to the next one)
        let remove = |path: &str| -> bool { !matches!(self.remove_under(path, ticket), Err(CasError::InUse)) };
        // leaf -> whether its other old versions may go
        let mut done: BTreeMap<String, bool> = BTreeMap::new();
        for e in &files {
            let leaf = match tmp_name(e.name()) {
                None => continue,
                Some((_, false)) => {
                    if now.is_some_and(|n| n.saturating_sub(e.modified) >= TMP_STALE_S) && !remove(&e.path) {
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
                    let g = match i.dav.stat(&key) {
                        Ok(Some(t)) if !t.dir => true,
                        Ok(None) if self.shift(&e.path, &key, e.size, false, ticket).is_ok() => {
                            done.insert(String::from(leaf), true);
                            continue;
                        }
                        _ => false,
                    };
                    done.insert(String::from(leaf), g);
                    g
                }
            };
            if go && !remove(&e.path) {
                return;
            }
        }
    }

    // The objects of a kind a replacement sets aside (repo.json, snapshots): those in place and
    // the old versions aside whose object is missing.  The place is listed before and after
    // tmp/: a replacement under way has its object either aside while tmp/ is listed, or in
    // place again by the second listing (a reader without the lock never misses one that is
    // being replaced; one replaced twice within a listing remains possible).
    fn listed_aside(&self, kind: Kind, dir: &str) -> CasResult<Vec<(String, u64)>> {
        let mut out = self.listed(kind, dir)?;
        let (files, _) = self.tmp_files()?;
        for (n, size) in self.listed(kind, dir)? {
            if !out.iter().any(|(m, _)| *m == n) {
                out.push((n, size));
            }
        }
        for e in files {
            let Some((leaf, true)) = tmp_name(e.name()) else { continue };
            if let Some((k, id)) = aside_of(leaf) {
                if k == kind && !out.iter().any(|(n, _)| *n == id) {
                    out.push((id, e.size));
                }
            }
        }
        Ok(out)
    }

    // InUse once the write's lock (`ticket`) is lost or given up, else `e`
    fn lost_or(&self, ticket: Ticket, e: CasError) -> CasError {
        if self.lock.lost() || !self.lock.same(ticket) { CasError::InUse } else { e }
    }

    // A removal under the write's lock: asked before the first try and before every try again
    // (InUse, nothing sent, once it is gone); a removal the server only accepted is no removal
    // (netfs asks whether it is gone).
    fn remove_under(&self, path: &str, ticket: Ticket) -> CasResult<()> {
        let i = &self.inner;
        self.lock.guard(ticket)?;
        i.dav.delete_if(path, &|| self.lock.still(ticket)).map_err(|e| self.lost_or(ticket, i.err("cannot delete", e)))
    }
}

/// the folders a repository's place holds (Folder's and this store's): a place with nothing but
/// these, empty but for locks/ and tmp/, and the server lock's LOCK file is one a create that
/// crashed left -- no repository
const OWN_DIRS: [&str; 5] = ["data", "index", "snapshots", "locks", "tmp"];

impl Store for DavStore {
    fn location(&self) -> String {
        self.inner.location.clone()
    }

    fn init(&self) -> CasResult<()> {
        let i = &self.inner;
        let root = i.prefix.trim_end_matches('/');
        // (what a create that crashed left -- the folders, lock objects, files on their way, LOCK
        // -- is no repository: the lock decides about a holder still there)
        match i.dav.list(root) {
            Ok(l) => {
                for e in &l.entries {
                    let n = e.name();
                    let own = (e.dir && OWN_DIRS.contains(&n)) || (!e.dir && n == "LOCK");
                    if !own {
                        return Err(CasError::NotEmpty);
                    }
                    // (data/, index/ and snapshots/ empty; in locks/ and tmp/ only what this store
                    // makes there -- anything else is somebody's, and never removed)
                    let ours: Option<fn(&netfs::dav::Entry) -> bool> = match n {
                        "data" | "index" | "snapshots" => Some(|_| false),
                        "locks" => Some(|f| !f.dir && f.name().strip_suffix(".lock").is_some_and(lock::lock_name_ok)),
                        "tmp" => Some(|f| !f.dir && tmp_name(f.name()).is_some()),
                        _ => None,
                    };
                    if let (true, Some(ours)) = (e.dir, ours) {
                        match i.dav.list(&e.path) {
                            Ok(sub) if !sub.entries.iter().all(ours) => return Err(CasError::NotEmpty),
                            Ok(_) | Err(netfs::Error::NotFound) => {}
                            Err(err) => return Err(i.err("cannot list", err)),
                        }
                    }
                }
            }
            Err(netfs::Error::NotFound) => {}
            Err(e) => return Err(i.err("cannot list", e)),
        }
        for d in ["data", "index", "snapshots", "locks", "tmp"] {
            i.folder(&i.at(d))?;
        }
        Ok(())
    }

    fn lock(&self) -> CasResult<StoreLock> {
        let i = &self.inner;
        // (unsafe times are refused before anything is written or locked on the server)
        if !self.times.valid() {
            return Err(CasError::Io(format!("{}: lock times that are not safe: {:?}", i.location, self.times)));
        }
        let server = match self.how {
            DavLock::Objects => false,
            DavLock::Server => true,
            DavLock::Auto => i.dav.options().map_err(|e| i.err("cannot ask", e))?.locks(),
        };
        let held = if server {
            // (LOCK makes the file LOCK, not its folder)
            i.folder(i.prefix.trim_end_matches('/'))?;
            // LOCK as a file first: a LOCK on a name that is not there makes a lock-null
            // resource on some servers (Apache mod_dav_fs), which PROPFIND lists without size or
            // time -- every listing of the repository would fail while it is held.  (Held by
            // another, the PUT is refused and the LOCK says InUse.)
            if !matches!(i.dav.stat(&i.at("LOCK")), Ok(Some(e)) if !e.dir) {
                let _ = i.dav.put(&i.at("LOCK"), b"");
            }
            let timeout_s = u32::try_from(self.times.stale_s).unwrap_or(u32::MAX).max(1);
            let started = self.lock.now();
            let l = match i.dav.lock(&i.at("LOCK"), timeout_s, &lock::owner()) {
                Ok(l) => l,
                Err(netfs::Error::Locked) => return Err(CasError::InUse),
                Err(e) => return Err(i.err("cannot lock", e)),
            };
            let Some(times) = fit(self.times, l.timeout_s) else {
                let _ = i.dav.unlock(&i.at("LOCK"), &l.token);
                return Err(CasError::Io(format!("{}: the server does not say how long it keeps its lock, or grants it for no time (DavLock::Objects takes lock objects instead)", i.location)));
            };
            lock::hold(&self.lock, Arc::new(ServerLock { inner: i.clone(), timeout_s, lost_ms: times.lost_ms }), l.token, started, times)?
        } else {
            lock::acquire(&self.lock, Arc::new(Objects(i.clone())), self.times)?
        };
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
        let read = |path: &str| i.dav.get(path).map_err(|e| i.err("cannot read", e));
        if let Some(b) = read(&key)? {
            return Ok(Some(b));
        }
        if !matches!(kind, Kind::Config | Kind::Snapshot) {
            return Ok(None);
        }
        // a replacement that left its old version in tmp/ -- or one under way, whose new
        // version is in place by the time its old one has gone from tmp/: the place again
        if let Some(e) = self.aside(key.rsplit('/').next().unwrap_or(""))?.first() {
            if let Some(b) = read(&e.path)? {
                return Ok(Some(b));
            }
        }
        read(&key)
    }

    fn get_range(&self, kind: Kind, name: &str, off: u64, len: usize) -> CasResult<Vec<u8>> {
        let i = &self.inner;
        let key = self.key(kind, name)?;
        match i.dav.get_range(&key, off, len) {
            Ok(b) => Ok(b),
            // (repo.json and snapshots: what get finds, an old version aside among it)
            Err(netfs::Error::NotFound) if matches!(kind, Kind::Config | Kind::Snapshot) => match self.get(kind, name)? {
                Some(b) => {
                    let s = usize::try_from(off).unwrap_or(usize::MAX).min(b.len());
                    Ok(Vec::from(&b[s..s.saturating_add(len).min(b.len())]))
                }
                None => Err(CasError::NotFound(format!("{}{}", i.dav.location(), key))),
            },
            Err(netfs::Error::NotFound) => Err(CasError::NotFound(format!("{}{}", i.dav.location(), key))),
            Err(e) => Err(i.err("cannot read", e)),
        }
    }

    fn put(&self, kind: Kind, name: &str, data: &[u8]) -> CasResult<()> {
        let i = &self.inner;
        let key = self.key(kind, name)?;
        // (every step after this under the lock it began with, still held)
        let ticket = self.lock.begin()?;
        // (a replacement of repo.json or a snapshot: one of this store at a time)
        let _one = matches!(kind, Kind::Config | Kind::Snapshot).then(|| i.replacing.lock());
        let (dir, leaf) = key.rsplit_once('/').unwrap_or(("", key.as_str()));
        i.folder(dir)?;
        i.folder(&i.at("tmp"))?;
        let tmp = i.at(&format!("tmp/{}.{}", leaf, tmp_suffix()));
        // (the file in tmp/ goes under the write's lock only: else the next holder's tidy_tmp)
        let undo = |e: CasError| {
            let _ = self.remove_under(&tmp, ticket);
            e
        };
        // (sent, and tried again, only under the write's lock)
        self.lock.guard(ticket)?;
        i.dav.put_if(&tmp, data, &|| self.lock.still(ticket)).map_err(|e| undo(self.lost_or(ticket, i.err("cannot write", e))))?;
        match i.dav.stat(&tmp) {
            Ok(Some(e)) if !e.dir && e.size == data.len() as u64 => {}
            Ok(Some(e)) => return Err(undo(CasError::Io(format!("cannot write {}: the server stored {} of {} bytes", i.location, e.size, data.len())))),
            Ok(None) => return Err(undo(CasError::Io(format!("cannot write {}: the file written is not there", i.location)))),
            Err(e) => return Err(undo(i.err("cannot write", e))),
        }
        let size = data.len() as u64;
        // (packs and indexes: new names, nothing to replace)
        if !matches!(kind, Kind::Config | Kind::Snapshot) {
            return self.shift(&tmp, &key, size, true, ticket).map_err(|e| self.lost_or(ticket, undo(e)));
        }
        let old = match i.dav.stat(&key) {
            Ok(Some(e)) if !e.dir => Some(e.size),
            Ok(_) => None,
            Err(e) => return Err(undo(i.err("cannot write", e))),
        };
        let Some(old_size) = old else {
            return self.shift(&tmp, &key, size, false, ticket).map_err(|e| self.lost_or(ticket, undo(e)));
        };
        // older versions still aside go first, while this one is in place (one left beside the
        // version moved now could be taken for the newest); where they cannot go, nothing moves
        for e in self.aside(leaf).map_err(&undo)? {
            self.remove_under(&e.path, ticket).map_err(|err| self.lost_or(ticket, undo(err)))?;
        }
        // a replacement: the old one aside, the new one onto the free name, the old one gone; a
        // failure puts the old one back (never over another: Overwrite F), or leaves it in tmp/
        let aside = i.at(&format!("tmp/{}{}{}", leaf, ASIDE, tmp_suffix()));
        self.shift(&key, &aside, old_size, false, ticket).map_err(|e| self.lost_or(ticket, undo(e)))?;
        if let Err(e) = self.shift(&tmp, &key, size, false, ticket) {
            // (back only while the lock is held: else it stays in tmp/ for the next holder,
            // whose own writes may want the free name)
            let _ = self.shift(&aside, &key, old_size, false, ticket);
            return Err(self.lost_or(ticket, undo(e)));
        }
        let _ = self.remove_under(&aside, ticket);
        Ok(())
    }

    fn delete(&self, kind: Kind, name: &str) -> CasResult<()> {
        let key = self.key(kind, name)?;
        // (every removal asks the lock it began with, before its first try and its tries
        // again: one lost meanwhile removes nothing more)
        let ticket = self.lock.begin()?;
        let _one = matches!(kind, Kind::Config | Kind::Snapshot).then(|| self.inner.replacing.lock());
        // old versions left aside first, oldest first (they would else come back in its place),
        // each confirmed gone: cut off on the way, what was read before is still what is read
        if matches!(kind, Kind::Config | Kind::Snapshot) {
            for e in self.aside(key.rsplit('/').next().unwrap_or(""))?.iter().rev() {
                self.remove_under(&e.path, ticket)?;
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
                let i = &self.inner;
                let (dirs, _) = i.files(&i.at("data"))?;
                let mut out = Vec::new();
                for d in dirs.iter().filter(|e| e.dir) {
                    out.extend(self.listed(kind, &format!("data/{}", d.name()))?);
                }
                Ok(out)
            }
        }
    }
}

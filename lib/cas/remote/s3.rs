// s3 -- S3Store: a repository below a prefix of an S3 bucket (Amazon S3, MinIO, Ceph RGW,
// Garage, R2, ...), through netfs::s3::Bucket
//
//   S3Store::new(bucket, "backups/office")   prefix "" is the whole bucket
//   .with_lock_times(LockTimes)              the lock's times (tests: seconds)
//   store.bucket()
//
// Objects as Folder lays them out (remote::object_path) below PREFIX/; lock objects as
// PREFIX/locks/<hex>.lock (remote::lock).  What the Store rules ask and how S3 gives it: a put
// is one PUT, atomic on the server, its body's SHA-256 signed (a body cut short is refused);
// durable when the PUT returned.  Reads see every write before them (S3's strong consistency
// since December 2020; a service with weaker consistency can lose the lock's guarantee too).
// A listing found broken is an error, never a part of the objects (gc would take the rest for
// unreferenced) -- as far as netfs can tell: a server whose KeyCount counts less than S3's can
// leave keys out unseen (netfs::s3's header), and gc on such a server is only as safe as its
// listings.  The lock objects are listed page by page, each aged by the Date of its own page.
// Puts and deletes check the lock first (LockState::check) and again before every try after a
// transient failure, under the lock they started with: InUse once it is lost or given up.  init
// finds out whether the prefix holds anything but lock objects (NotEmpty; the lock decides about
// those -- a stale one of a create that crashed is passed over); S3 has no folders to make.
use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use netfs::s3::Bucket;

use super::lock::{self, LockRoom, LockState, LockTimes, Ticket};
use super::{io_err, name_at, object_path};
use crate::store::{Kind, Store, StoreLock};
use crate::{CasError, CasResult};

/// a repository below a prefix of a bucket
pub struct S3Store {
    room: Arc<Room>,
    lock: Arc<LockState>,
    times: LockTimes,
}

/// the bucket and the prefix (with its '/'), shared with the lock's thread
struct Room {
    bucket: Bucket,
    prefix: String,
    location: String,
}

impl Room {
    fn key(&self, kind: Kind, name: &str) -> CasResult<String> {
        Ok(format!("{}{}", self.prefix, object_path(kind, name)?))
    }

    fn err(&self, what: &str, e: netfs::Error) -> CasError {
        io_err(&self.location, what, e)
    }
}

impl LockRoom for Room {
    fn locks(&self) -> CasResult<(Vec<(String, i64)>, i64)> {
        let dir = format!("{}locks/", self.prefix);
        // page by page: each lock object is aged by the Date of its own page (a later page's,
        // answered later, would make it older than it was when it was listed)
        let mut found: Vec<(String, i64, i64)> = Vec::new();
        let mut token: Option<String> = None;
        let mut seen: BTreeSet<String> = BTreeSet::new();
        // (a name on two pages: a listing that is broken -- S3 goes on after the last key, so
        // no key comes twice -- and may have left a fresh lock out in its place)
        let mut names: BTreeSet<String> = BTreeSet::new();
        let last = loop {
            let (page, next) = self.bucket.list_page(&dir, Some("/"), 0, token.as_deref()).map_err(|e| self.err("cannot list the locks of", e))?;
            // the lock objects' times are the server's: without its clock (Date) they cannot be
            // aged (the local clock against them would take a fresh lock for stale)
            let date = page.server_time.ok_or_else(|| CasError::Io(format!("{}: the listing of the locks came without the server's time (Date)", self.location)))?;
            for o in &page.objects {
                let Some(name) = o.key[dir.len()..].strip_suffix(".lock") else { continue };
                if lock::lock_name_ok(name) {
                    if !names.insert(String::from(name)) {
                        return Err(CasError::Io(format!("{}: the listing of the locks names the lock {} twice", self.location, name)));
                    }
                    found.push((String::from(name), o.modified, date));
                }
            }
            let Some(t) = next else { break date };
            if !seen.insert(t.clone()) {
                return Err(CasError::Io(format!("{}: the listing of the locks names the same continuation token twice", self.location)));
            }
            token = Some(t);
        };
        // one clock for all, the last page's: each time moved on by how much later that page was
        Ok((found.into_iter().map(|(n, t, d)| (n, t.saturating_add(last.saturating_sub(d)))).collect(), last))
    }

    fn write(&self, name: &str, body: &[u8]) -> CasResult<()> {
        self.write_if(name, body, &|| true)
    }

    fn write_if(&self, name: &str, body: &[u8], go: &dyn Fn() -> bool) -> CasResult<()> {
        self.bucket.put_if(&format!("{}locks/{}.lock", self.prefix, name), body, go).map_err(|e| self.err("cannot write the lock of", e))
    }

    fn remove(&self, name: &str) -> CasResult<()> {
        self.bucket.delete(&format!("{}locks/{}.lock", self.prefix, name)).map_err(|e| self.err("cannot remove the lock of", e))
    }
}

impl S3Store {
    /// the repository below `prefix` ("backups/office"; "" for the whole bucket) of `bucket`
    pub fn new(bucket: Bucket, prefix: &str) -> S3Store {
        let p = prefix.trim_matches('/');
        let location = if p.is_empty() { bucket.location() } else { format!("{}/{}", bucket.location(), p) };
        let prefix = if p.is_empty() { String::new() } else { format!("{}/", p) };
        S3Store { room: Arc::new(Room { bucket, prefix, location }), lock: LockState::new(), times: LockTimes::default() }
    }

    /// the times of the lock (LockTimes::default: 30 minutes until a lock is stale)
    pub fn with_lock_times(mut self, t: LockTimes) -> S3Store {
        self.times = t;
        self
    }

    pub fn bucket(&self) -> &Bucket {
        &self.room.bucket
    }

    // InUse once the write's lock (`ticket`) is lost or given up (it stopped trying), else `e`
    fn lost_or(&self, ticket: Ticket, e: CasError) -> CasError {
        if self.lock.lost() || !self.lock.same(ticket) { CasError::InUse } else { e }
    }

    // the objects of a kind below `dir` (with or without the folders below it)
    fn listed(&self, kind: Kind, dir: &str, flat: bool) -> CasResult<Vec<(String, u64)>> {
        let r = &self.room;
        let at = format!("{}{}", r.prefix, dir);
        let l = r.bucket.list(&at, if flat { Some("/") } else { None }).map_err(|e| r.err("cannot list", e))?;
        Ok(l.objects.iter().filter_map(|o| name_at(kind, &o.key[r.prefix.len()..]).map(|n| (n, o.size))).collect())
    }
}

impl Store for S3Store {
    fn location(&self) -> String {
        self.room.location.clone()
    }

    fn init(&self) -> CasResult<()> {
        // anything below the prefix but lock objects (the lock decides about those: a fresh one
        // keeps the new repository out, a stale one of a create that crashed is passed over)
        let r = &self.room;
        let locks = format!("{}locks/", r.prefix);
        let mut token: Option<String> = None;
        loop {
            let (l, more) = r.bucket.list_page(&r.prefix, Some("/"), 0, token.as_deref()).map_err(|e| r.err("cannot list", e))?;
            if !l.objects.is_empty() || l.prefixes.iter().any(|p| *p != locks) {
                return Err(CasError::NotEmpty);
            }
            match more {
                Some(t) => token = Some(t),
                None => return Ok(()),
            }
        }
    }

    fn lock(&self) -> CasResult<StoreLock> {
        lock::acquire(&self.lock, self.room.clone(), self.times)
    }

    fn get(&self, kind: Kind, name: &str) -> CasResult<Option<Vec<u8>>> {
        let r = &self.room;
        r.bucket.get(&r.key(kind, name)?).map_err(|e| r.err("cannot read", e))
    }

    fn get_range(&self, kind: Kind, name: &str, off: u64, len: usize) -> CasResult<Vec<u8>> {
        let r = &self.room;
        let key = r.key(kind, name)?;
        match r.bucket.get_range(&key, off, len) {
            Ok(b) => Ok(b),
            Err(netfs::Error::NotFound) => Err(CasError::NotFound(format!("{}/{}", r.location, &key[r.prefix.len()..]))),
            Err(e) => Err(r.err("cannot read", e)),
        }
    }

    fn put(&self, kind: Kind, name: &str, data: &[u8]) -> CasResult<()> {
        let r = &self.room;
        let key = r.key(kind, name)?;
        // (tried again only under the lock it began with, still held)
        let ticket = self.lock.begin()?;
        r.bucket.put_if(&key, data, &|| self.lock.still(ticket)).map_err(|e| self.lost_or(ticket, r.err("cannot write", e)))
    }

    fn delete(&self, kind: Kind, name: &str) -> CasResult<()> {
        let r = &self.room;
        let key = r.key(kind, name)?;
        let ticket = self.lock.begin()?;
        r.bucket.delete_if(&key, &|| self.lock.still(ticket)).map_err(|e| self.lost_or(ticket, r.err("cannot delete", e)))
    }

    fn list(&self, kind: Kind) -> CasResult<Vec<(String, u64)>> {
        match kind {
            Kind::Config => self.listed(kind, "", true),
            Kind::Pack => self.listed(kind, "data/", false),
            Kind::Index => self.listed(kind, "index/", true),
            Kind::Snapshot => self.listed(kind, "snapshots/", true),
        }
    }
}

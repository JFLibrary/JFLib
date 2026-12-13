// remote -- stores for repositories on servers: S3 (and services with its API), WebDAV and SFTP,
// on netfs's clients
//
//   S3Store::new(bucket, prefix)    a repository below a prefix of an S3 bucket
//                                   (netfs::s3::Bucket over the caller's netio client)
//   DavStore::new(dav, prefix)      a repository in a folder of a WebDAV server (netfs::dav)
//   SftpStore::new(sftp, root)      a repository in a folder of an SFTP server (netfs::sftp)
//   lock                            the lock of a repository in such a store: lock objects
//                                   under locks/, written and listed (LockRoom, acquire), or
//                                   a lock the server keeps (LockKeeper, hold); LockState,
//                                   LockTimes
//   object_path(kind, name)         where an object of a repository lies below its place:
//                                   "repo.json", "data/ab/<pack>.pack", "index/<pack>.idx",
//                                   "snapshots/<id>.snap" -- the layout of Folder
//   name_at(kind, path)             the name of the object of a kind at such a path (None for
//                                   anything else)
//   tmp_suffix, ASIDE, aside_of     names in tmp/ (WebDAV, SFTP): the time before a random part;
//                                   an old version moved aside while repo.json or a snapshot is
//                                   replaced ("<file>.old.<suffix>") and whose object it is;
//   tmp_name, Own, CLOCK            what in tmp/ is a store's own (uploads, old versions aside,
//                                   SFTP's clock probes): anything else there is left alone
//
// One layout for all stores: a folder repository copied to a bucket as it is (rclone, aws s3
// sync) opens there, and back.  The lock is the exception: Folder's LOCK file is the file
// system's lock, a remote store's are lock objects under locks/ (lock.rs) or, on a WebDAV server
// with class 2, the server's own lock on LOCK.  What a store sees
// and what it is trusted with: the header of store.rs.
pub mod dav;
pub mod lock;
pub mod s3;
pub mod sftp;

pub use dav::{DavLock, DavStore};
pub use s3::S3Store;
pub use sftp::SftpStore;

use alloc::format;
use alloc::string::String;

use crate::store::{Folder, Kind};
use crate::CasResult;

/// where an object of a repository lies below the repository's place (Folder's layout):
/// "repo.json", "data/ab/<pack>.pack", "index/<pack>.idx", "snapshots/<id>.snap"; an
/// invalid name is an error
pub fn object_path(kind: Kind, name: &str) -> CasResult<String> {
    let (sub, leaf) = Folder::place(kind, name)?;
    Ok(if sub.is_empty() { leaf } else { format!("{}/{}", sub, leaf) })
}

/// the name of the object of `kind` at `path` (below the repository's place), None when
/// nothing of that kind lies there (another suffix, an invalid name, a pack outside the folder
/// of its first two characters, a temporary file)
pub fn name_at(kind: Kind, path: &str) -> Option<String> {
    let leaf = path.rsplit('/').next()?;
    let suffix = match kind {
        Kind::Config => ".json",
        Kind::Pack => ".pack",
        Kind::Index => ".idx",
        Kind::Snapshot => ".snap",
    };
    let stem = leaf.strip_suffix(suffix)?;
    (object_path(kind, stem).ok()?.as_str() == path).then(|| String::from(stem))
}

/// The end of a file name in tmp/: the local time (in nanoseconds, never the same twice in this
/// process) before a random part, so of two left behind in the same second of the server's clock
/// the later one sorts last.
pub(crate) fn tmp_suffix() -> String {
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

/// "s3://bucket/prefix: what" -- an error of a remote store for CasError::Io
pub(crate) fn io_err(location: &str, what: &str, e: netfs::Error) -> crate::CasError {
    crate::CasError::Io(format!("{} {}: {}", what, location, e))
}

/// what follows the file's name in tmp/ for an old version moved aside ("repo.json.old.<time>")
pub(crate) const ASIDE: &str = ".old.";

/// the name of SFTP's probe of the server's clock in tmp/ ("clock.<suffix>")
pub(crate) const CLOCK: &str = "clock";

/// What a store makes in tmp/ besides its uploads (tmp_name): the kinds whose old versions it
/// sets aside (DavStore repo.json and snapshots, SftpStore all), and whether it writes probes of
/// the clock (SftpStore)
pub(crate) struct Own {
    pub asides: &'static [Kind],
    pub clock: bool,
}

/// A file of tmp/ a store makes, as (the object's file name, whether an old version moved
/// aside): an upload `<leaf>.<suffix>`, `leaf` an object's file name (repo.json, <pack>.pack,
/// <pack>.idx, <id>.snap), an old version `<leaf>.old.<suffix>` of an object of a kind in
/// `own.asides`, or, where the store makes them (`own.clock`), a probe of the clock
/// `clock.<suffix>` (leaf CLOCK); the suffix tmp_suffix's (24 hex digits).  These names are
/// reserved: tmp/ is the store's, and a file of another's with such a name is taken for the
/// store's own -- an upload or a probe of the clock is removed once it is a day old, an old
/// version aside whenever the next holder tidies (put back where its object is missing, removed
/// where it is there), whatever its age.  Anything else in tmp/ is not the store's: never
/// removed, and a place that holds it is no place for a new repository.
pub(crate) fn tmp_name<'a>(name: &'a str, own: &Own) -> Option<(&'a str, bool)> {
    let (head, suffix) = name.rsplit_once('.')?;
    if suffix.len() != 24 || !suffix.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return None;
    }
    if head == CLOCK {
        return own.clock.then_some((head, false));
    }
    let asides = own.asides;
    let (leaf, aside) = match head.strip_suffix(ASIDE.trim_end_matches('.')) {
        Some(l) => (l, true),
        None => (head, false),
    };
    let object = [(Kind::Config, ".json"), (Kind::Pack, ".pack"), (Kind::Index, ".idx"), (Kind::Snapshot, ".snap")]
        .iter()
        .filter(|(k, _)| !aside || asides.contains(k))
        .any(|(k, end)| leaf.strip_suffix(end).is_some_and(|stem| object_path(*k, stem).is_ok_and(|p| p.rsplit('/').next() == Some(leaf))));
    object.then_some((leaf, aside))
}

/// the object (kind, name) whose old version lies in tmp/ as `leaf` + ASIDE + ...
pub(crate) fn aside_of(leaf: &str) -> Option<(Kind, String)> {
    let pack = format!("data/{}/{}", leaf.get(..2).unwrap_or(""), leaf);
    [(Kind::Config, String::from(leaf)), (Kind::Snapshot, format!("snapshots/{}", leaf)), (Kind::Index, format!("index/{}", leaf)), (Kind::Pack, pack)].into_iter().find_map(|(kind, path)| name_at(kind, &path).map(|n| (kind, n)))
}

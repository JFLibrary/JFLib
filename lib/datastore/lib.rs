// datastore -- an embedded, crash-safe store for one server process: collections of JSON
// records (id -> value) in a page file on the disk, larger than memory if need be, made durable
// by a write-ahead log, with secondary indexes that are stored too; plus append-only journals
// for logs that grow without bound (audit, session logs)
//
//   Store::open(dir) / open_with(dir, Options) -> Result<Store, StoreError>
//   get(coll, id) / list(coll) / count(coll) / ids(coll) / filter / scan   (copies of the values)
//   write(|view, tx| { view.get(..)?; tx.put(coll, id, v); tx.delete(coll, id); Ok(()) }) -> Result<seq>
//   update(coll, id, |v| ...)                                     read-modify-write in one txn
//   compact() / vacuum() / check()                                checkpoint now / rewrite the
//                                 page file compactly / read the pages of the current trees,
//                                 both meta slots and the free list from the disk (not the
//                                 pages only the checkpoint before still holds)
//   add_index(coll, name, Index::field("owner").unique()) / find / find_one / range
//                                 secondary indexes (index.rs), stored; unique ones refuse a
//                                 transaction that breaks them (StoreError::Conflict) -- an
//                                 Index::by once add_index added it again after an open
//   Store::open_encrypted(dir, opts, &key) / rekey(Some(&key) | None)   encryption at rest
//                                 (seal.rs): pages and log sealed, rekey encrypts, changes the
//                                 key or decrypts
//   Journal::open(dir, durable) / open_encrypted(dir, durable, &key) / append(name, yyyymm,
//        &value) / tail(name, n) / read_month(name, yyyymm) / rekey
//
// Files in `dir`: LOCK, data.jfs (page.rs, btree.rs), wal.log (wal.rs); journal/<name>/<yyyymm>.jl.
//   data.jfs   pages of 4 KiB: two meta slots, then B+ trees -- the catalog (a collection ->
//              its tree and count, an index -> its tree and definition), a tree per collection
//              (id -> the record's JSON) and one per index (index.rs) -- and the free list
//   wal.log    a frame per transaction since the last checkpoint: its records' JSON
// A transaction is one frame, written and fsynced (unless Options::durable is off) before it
// becomes visible; its changes also go into the overlay (per collection: id -> JSON or deleted, the count's change, the indexes'
// entries).  When the log outgrows Options::snapshot_bytes, a checkpoint writes the overlay into
// the trees by copy-on-write -- new pages only, the meta page last, into the other slot -- and
// empties the log.  Opening reads the meta page and replays the frames after its seq.  A frame
// at the very end that is incomplete, or whose magic or checksum is wrong, is cut off: a write a crash tore -- or
// damage to the last confirmed transaction, which looks the same when no intact frame follows it;
// Options::repair is not asked, Recovery::truncated_bytes is the only sign.  Every other damage stops
// the open with StoreError::Corrupt unless Options::repair is set (then the log is cut there): a frame
// with an intact one behind it, and, also at the very end, one no torn write leaves -- a length over
// 64 MiB, or a checksum that holds over a payload that does not authenticate, is no transaction or
// does not follow the frame before.
// A store opened with the wrong key, or one of the other kind, is
// StoreError::Key, never repaired.  A page that does not match the check its pointer keeps is
// damage, found when it is read from the disk (one in the cache is not read again; check() empties
// the cache first): the readers of Store leave it out (Store::scan and the View stop with Corrupt
// instead), Store::damage names it and every later commit of this Store is refused; an open
// with repair saves what can be read, an open without it starts with no damage known until a
// read finds it again (legacy.rs converts the snapshots and logs of a store of 0.2.2 at its first
// open; 0.2.2 cannot read the result, so keep a copy of the folder from before that open to go
// back).
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod btree;
mod index;
mod journal;
mod legacy;
mod page;
mod seal;
mod wal;

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use core::cell::RefCell;
use core::ops::{Bound, RangeBounds};

use formats::json::{self, Limits, Value};
use plat::sync::Mutex;

pub use index::{Index, Key, Order};
pub use journal::Journal;

use btree::{Change, Faults, Walk, MAX_KEY};
use index::{IdxState, Spec};
use page::{Claim, Found, Meta, Pager, Ptr, PAGE, PTR};
use seal::{Keys, WAL_SEALED};
use wal::{Scan, MAX_FRAME, WAL_MAGIC};

const DATA_FILE: &str = "data.jfs";
const NEW_FILE: &str = "data.new";
/// the files of 0.2.2 a conversion's repair could not use, one name a line: kept as <name>.bad
const KEEP_FILE: &str = "legacy.keep";
/// a page file without a valid meta page, kept by an open with repair
const WAL_FILE: &str = "wal.log";
/// the longest name of a collection or an index
const MAX_NAME: usize = 255;
/// the longest id
const MAX_ID: usize = 1000;
/// the longest path of an Index::field or version of an Index::by
const MAX_SPEC: usize = 1000;
/// records taken at once when a tree is built or copied
const CHUNK_RECS: usize = 4096;
/// records a scan reads at once (its callback runs between, without the lock), and their JSON's
/// bytes at most (256 records of some MiB each would be held at once otherwise)
const SCAN_CHUNK: usize = 256;
const SCAN_BYTES: usize = 4 << 20;
const CHUNK_BYTES: usize = 8 << 20;

/// a frame's JSON as the open reads it (legacy::frame_limits): records in a transaction (after
/// the last change of each), values in all
pub(crate) const FRAME_RECS: usize = 400_000;
pub(crate) const FRAME_VALUES: usize = 4_000_000;
/// the index entries one transaction may make (each forward key holds the record's id: a small
/// frame can give far more entry bytes than it holds), checked before its frame is written
const TX_INDEX_BYTES: usize = 64 << 20;

/// the values of a JSON value as the parser counts them (each one, containers too)
fn json_values(v: &Value) -> usize {
    1 + match v {
        Value::Array(a) => a.iter().map(json_values).sum(),
        Value::Object(o) => o.iter().map(|(_, x)| json_values(x)).sum(),
        _ => 0,
    }
}

/// the limits of one stored record
pub fn record_limits() -> Limits {
    Limits { bytes: 16 << 20, depth: 32, values: 1_000_000, string_bytes: 8 << 20, members: 200_000 }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum StoreError {
    /// another process holds the store
    Locked,
    /// reading or writing a file failed
    Io(String),
    /// damage: a log frame with intact data behind it (open with repair to cut the log there),
    /// a page or meta page that does not check out (open with repair to save what can be read)
    Corrupt(String),
    /// a record or transaction over the size limits (a transaction: 64 MiB, 400 000 records,
    /// 4 000 000 JSON values, 64 MiB of index changes), an id over 1000 bytes, a name of a
    /// collection or index over 255, the path or version of an index over 1000, an index key that
    /// makes an entry over 1 KiB
    TooLarge,
    /// a transaction or a new index that would give two records the key of a unique index
    Conflict(String),
    /// the store is encrypted and no key was given, it is not and one was, or it is sealed
    /// with another key
    Key(String),
    /// no index of this name on the collection (Store::add_index)
    NoIndex(String),
}

pub(crate) const ENCRYPTED: &str = "the store is encrypted: open it with its key (Store::open_encrypted)";
pub(crate) const NOT_ENCRYPTED: &str = "the store is not encrypted: open it with Store::open (rekey encrypts it)";
pub(crate) const OTHER_KEY: &str = "the store is sealed with another key";

impl core::fmt::Display for StoreError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            StoreError::Locked => f.write_str("the data directory is in use by another process"),
            StoreError::Io(s) => write!(f, "I/O error: {}", s),
            StoreError::Corrupt(s) => write!(f, "damaged store: {}", s),
            StoreError::TooLarge => f.write_str("record too large"),
            StoreError::Conflict(s) => write!(f, "unique index: {}", s),
            StoreError::Key(s) => f.write_str(s),
            StoreError::NoIndex(s) => write!(f, "no index {}", s),
        }
    }
}

pub type StoreResult<T> = Result<T, StoreError>;

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// write a checkpoint (the changes into the page file) and empty the log when the log grows
    /// beyond this, or the index entries of the changes since the last one (held in memory).  It
    /// is asked after a transaction, so it is no hard bound: one transaction may pass it, and a
    /// checkpoint that fails before its meta page leaves the changes in memory for the next try.  One
    /// that fails later -- the meta page, or the emptying of the log after it -- stops writes until
    /// the store is opened again (writable() says so); the transactions are in the log or in the page
    /// file by then, and the open finishes it
    pub snapshot_bytes: u64,
    /// cut a damaged log at the damage instead of refusing to open, and save what can be read of
    /// a damaged page file (damaged pages and the records on them are lost, a record that is no
    /// JSON too).  A page file with
    /// no valid meta page at all is kept as data.bad (data.bad.2, .3, ... when the name is
    /// taken: nothing is overwritten; two empty slots with nothing behind them hold nothing to
    /// keep) and the store
    /// starts again from the log (so does one whose data.jfs is empty): after a checkpoint that
    /// is the transactions since it only.  The one exception: a file of no more than its two
    /// meta slots, nothing in them that claims more than the first generation and no wal.log in
    /// the folder (a new store cut off while its first meta page was written: wal.log comes
    /// after it) is made anew, without data.bad and also without repair.  A store of 0.2.2 is converted without what 0.2.3 cannot
    /// hold (an id over 1000 bytes, a collection name over 255, a record over 16 MiB of JSON, over
    /// 1 000 000 JSON values or with over 200 000 in one array or object: only its logs can hold
    /// such a record, 0.2.2 wrote no snapshot with one), named in
    /// Recovery::repaired; the files of 0.2.2 it could not use whole (a damaged snapshot, a log cut
    /// and the logs after it; all of them when it left records out, and when a converted store
    /// starts again from the log while they are still there) are kept as <name>.bad.
    /// A repair that has to build the indexes anew (damage, or a catalog in doubt) holds the log's
    /// changes in memory until it wrote the store anew, past snapshot_bytes if the log is larger:
    /// no checkpoint may go into a damaged file (the open reads the log whole anyway).
    /// Keep a copy of the folder before a repair -- and before the first open of a store of 0.2.2
    /// with this version, which converts it: 0.2.2 cannot read the result, so going back needs
    /// that copy
    pub repair: bool,
    /// fsync every transaction and checkpoint (off only for tests and bulk imports)
    pub durable: bool,
    /// the pages kept in memory, in bytes (at least 64 pages, about 256 KiB, also for 0)
    pub cache_bytes: usize,
}

impl Default for Options {
    fn default() -> Self {
        Options { snapshot_bytes: 16 << 20, repair: false, durable: true, cache_bytes: 32 << 20 }
    }
}

/// what open() found
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recovery {
    /// the seq of the checkpoint the open started from
    pub snapshot_seq: u64,
    pub frames_replayed: u64,
    /// bytes cut from the end of the log, with and without Options::repair: a last frame that is
    /// incomplete, or whose magic or checksum is wrong, as a crash tears it -- or as damage later leaves it, when it
    /// may have been a confirmed transaction (nothing follows it that would tell the two apart)
    pub truncated_bytes: u64,
    /// the damage that was cut away with Options::repair (a record or an index as "collection"/"name",
    /// quoted and escaped)
    pub repaired: Option<String>,
    /// the store was one of 0.2.2 (snapshots and logs) and is a page file now
    pub migrated: bool,
}

enum Op {
    Put(String, String, Value),
    Del(String, String),
}

/// the changes of one transaction
pub struct Tx {
    ops: Vec<Op>,
}

impl Tx {
    pub fn put(&mut self, coll: &str, id: &str, v: Value) {
        self.ops.push(Op::Put(String::from(coll), String::from(id), v));
    }

    pub fn delete(&mut self, coll: &str, id: &str) {
        self.ops.push(Op::Del(String::from(coll), String::from(id)));
    }

    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }
}

fn join(dir: &str, name: &str) -> String {
    plat::fs::join(dir, name)
}

fn io(what: &str, path: &str) -> StoreError {
    StoreError::Io(format!("{} {}", what, path))
}

fn corrupt(what: &str) -> StoreError {
    StoreError::Corrupt(String::from(what))
}

fn parse(t: &str) -> StoreResult<Value> {
    json::parse_with_limits(t.as_bytes(), record_limits()).map_err(|_| corrupt("a record that is no JSON"))
}

/// a record or an index in what check() and a repair report: "coll"/"id", both quoted and escaped, so
/// that no other pair reads the same (a name may hold any character)
fn named(coll: &str, id: &str) -> String {
    format!("{:?}/{:?}", coll, id)
}

/// a record whose JSON or id is no UTF-8 (an id that is none by its bytes: "coll"/b"id")
fn no_utf8(coll: &str, id: &[u8]) -> String {
    match core::str::from_utf8(id) {
        Ok(id) => format!("{} is no UTF-8", named(coll, id)),
        Err(_) => format!("{:?}/b\"{}\" is no UTF-8", coll, id.escape_ascii()),
    }
}

fn no_index(coll: &str, name: &str) -> StoreError {
    StoreError::NoIndex(format!("{}.{}", coll, name))
}

fn refused(damage: &str) -> StoreError {
    StoreError::Corrupt(format!("{} (open the store again; Options::repair saves what can be read)", damage))
}

fn coll_key(c: &str) -> Vec<u8> {
    let mut k = alloc::vec![b'c'];
    k.extend_from_slice(c.as_bytes());
    k
}

fn idx_key(c: &str, name: &str) -> Vec<u8> {
    let mut k = alloc::vec![b'i', c.len() as u8];
    k.extend_from_slice(c.as_bytes());
    k.extend_from_slice(name.as_bytes());
    k
}

fn coll_value(root: Option<Ptr>, count: u64) -> Vec<u8> {
    let mut b = Vec::with_capacity(PTR + 8);
    Ptr::put(root, &mut b);
    b.extend_from_slice(&count.to_le_bytes());
    b
}

fn str_ok(lo: &Bound<&str>, hi: &Bound<&str>) -> bool {
    index::bytes_ok(&lo.map(str::as_bytes), &hi.map(str::as_bytes))
}

/// bounds BTreeMap::range takes (it panics on a start after the end, and on an empty range
/// with both ends excluded)
fn bounds_ok(r: &impl RangeBounds<Key>) -> bool {
    use core::ops::Bound::{Excluded, Included};
    match (r.start_bound(), r.end_bound()) {
        (Included(s) | Excluded(s), Included(e) | Excluded(e)) if s > e => false,
        (Excluded(s), Excluded(e)) if s == e => false,
        _ => true,
    }
}

/// a collection: its tree and count at the checkpoint, the changes since, its indexes
struct Coll {
    root: Option<Ptr>,
    count: u64,
    delta: i64,
    /// id -> the record's JSON (None: deleted) since the checkpoint
    over: BTreeMap<String, Option<String>>,
    idx: BTreeMap<String, IdxState>,
}

impl Coll {
    fn new() -> Coll {
        Coll { root: None, count: 0, delta: 0, over: BTreeMap::new(), idx: BTreeMap::new() }
    }

    fn len(&self) -> u64 {
        (self.count as i64).saturating_add(self.delta).max(0) as u64
    }

    fn changed(&self) -> bool {
        !self.over.is_empty() || self.idx.values().any(|i| !i.is_clean())
    }

    fn has(&self, pg: &mut Pager, id: &str) -> StoreResult<bool> {
        match self.over.get(id) {
            Some(t) => Ok(t.is_some()),
            None => btree::contains(pg, self.root, id.as_bytes()),
        }
    }

    fn text(&self, pg: &mut Pager, id: &str) -> StoreResult<Option<String>> {
        match self.over.get(id) {
            Some(t) => Ok(t.clone()),
            None => match btree::get(pg, self.root, id.as_bytes())? {
                Some(b) => String::from_utf8(b).map(Some).map_err(|_| corrupt("a record that is no UTF-8")),
                None => Ok(None),
            },
        }
    }

    /// the records with ids in lo..hi in the walk's order, tree and overlay merged; f(id, json)
    /// (`name`: the collection's, for what is lost)
    fn walk(&self, pg: &mut Pager, name: &str, lo: Bound<&str>, hi: Bound<&str>, w: &mut Walk<'_>, f: &mut dyn FnMut(&str, &str) -> StoreResult<bool>) -> StoreResult<()> {
        if !str_ok(&lo, &hi) {
            return Ok(());
        }
        fn conv<'a>((k, v): (&'a String, &'a Option<String>)) -> (&'a [u8], Option<&'a [u8]>) {
            (k.as_bytes(), v.as_deref().map(str::as_bytes))
        }
        let range = self.over.range::<str, _>((lo, hi));
        let mut it: Box<dyn Iterator<Item = (&[u8], Option<&[u8]>)>> = if w.rev { Box::new(range.rev().map(conv)) } else { Box::new(range.map(conv)) };
        // a long value of the tree that the overlay replaces is not read
        let over = &self.over;
        let replaced = |k: &[u8]| core::str::from_utf8(k).is_ok_and(|id| over.contains_key(id));
        let (tolerant, mut bad) = (w.lost.is_some(), Vec::new());
        let mut inner = Walk { rev: w.rev, values: w.values, lost: w.lost.as_deref_mut(), skip: Some(&replaced) };
        let r = btree::merged(pg, self.root, lo.map(str::as_bytes), hi.map(str::as_bytes), &mut inner, &mut *it, &mut |k: &[u8], v: &[u8]| match (core::str::from_utf8(k), core::str::from_utf8(v)) {
            (Ok(id), Ok(t)) => f(id, t),
            _ if tolerant => {
                bad.push(no_utf8(name, k));
                Ok(true)
            }
            _ => Err(corrupt("a record that is no UTF-8")),
        });
        if let Some(l) = &mut w.lost {
            l.append(&mut bad);
        }
        r
    }
}

/// one record of a transaction: its JSON after it (None: deleted), whether it was there, the
/// keys of each added index before and after
struct Rec {
    coll: String,
    id: String,
    text: Option<String>,
    existed: bool,
    keys: Vec<(String, Vec<u8>, Vec<u8>)>,
}

/// a frame's payload: a JSON array of ["put", coll, id, value] / ["del", coll, id]
fn payload(recs: &[Rec]) -> StoreResult<Vec<u8>> {
    let jstr = |s: &str| json::stringify(&Value::string(s)).map_err(|_| StoreError::TooLarge);
    let mut out = String::from("[");
    for (n, r) in recs.iter().enumerate() {
        if n > 0 {
            out.push(',');
        }
        out.push_str(if r.text.is_some() { "[\"put\"," } else { "[\"del\"," });
        out.push_str(&jstr(&r.coll)?);
        out.push(',');
        out.push_str(&jstr(&r.id)?);
        if let Some(t) = &r.text {
            out.push(',');
            out.push_str(t);
        }
        out.push(']');
        if out.len() > MAX_FRAME {
            return Err(StoreError::TooLarge);
        }
    }
    out.push(']');
    Ok(out.into_bytes())
}

/// the trees a checkpoint or rewrite made for a collection
struct Done {
    name: String,
    root: Option<Ptr>,
    count: u64,
    idx: Vec<(String, Option<Ptr>)>,
    /// indexes that are gone (an Index::by not added while its collection changed)
    gone: Vec<String>,
}

struct State {
    pager: Pager,
    catalog: Option<Ptr>,
    colls: BTreeMap<String, Coll>,
    seq: u64,
    /// the seq of the newest meta page
    meta_seq: u64,
    wal: plat::File,
    wal_path: String,
    wal_len: u64,
    /// dropped indexes: catalog entries to remove and trees to free at the next checkpoint
    drops: Vec<(Vec<u8>, Option<Ptr>)>,
    /// the first damage a read found (commits are refused from then on)
    damage: Option<String>,
    /// a write whose outcome on the disk is unknown (a meta page not synced, the log not emptied
    /// durably, the page file not opened again after a rename): no more writes until an open
    failed: Option<String>,
    durable: bool,
    /// the bytes of the index entries the overlays hold (since the last checkpoint)
    idx_over: usize,
}

impl State {
    /// whether the store takes writes: not after damage or a write that may have half happened
    fn ready(&self) -> StoreResult<()> {
        if let Some(f) = &self.failed {
            return Err(StoreError::Io(format!("{} (open the store again)", f)));
        }
        match &self.damage {
            Some(d) => Err(refused(d)),
            None => Ok(()),
        }
    }

    /// after a transaction of the pager failed: a meta page that may be on the disk anyway
    /// keeps the pages it uses, so nothing may be written before the store is opened again
    fn failed_commit(&mut self, e: &StoreError) {
        if self.pager.broken {
            self.failed.get_or_insert_with(|| format!("a meta page of {} may be written only in part: {}", DATA_FILE, e));
        }
    }

    /// remember damage a read found (an I/O error is returned, not remembered: it may pass)
    fn note<T>(&mut self, r: StoreResult<T>) -> StoreResult<T> {
        if let Err(e @ StoreError::Corrupt(_)) = &r {
            self.damage.get_or_insert_with(|| e.to_string());
        }
        r
    }

    fn get(&mut self, coll: &str, id: &str) -> StoreResult<Option<Value>> {
        let State { pager, colls, .. } = self;
        let r = match colls.get(coll) {
            Some(c) => c.text(pager, id).and_then(|t| t.map(|t| parse(&t)).transpose()),
            None => Ok(None),
        };
        self.note(r)
    }

    fn has(&mut self, coll: &str, id: &str) -> StoreResult<bool> {
        let State { pager, colls, .. } = self;
        let r = match colls.get(coll) {
            Some(c) => c.has(pager, id),
            None => Ok(false),
        };
        self.note(r)
    }

    fn count(&self, coll: &str) -> usize {
        self.colls.get(coll).map_or(0, |c| c.len() as usize)
    }

    /// the next records of a collection from `from` on: at most SCAN_CHUNK of them and about
    /// SCAN_BYTES of JSON (one at least) -> them, and whether more may follow
    fn scan_chunk(&mut self, coll: &str, from: Bound<&str>) -> StoreResult<(Vec<(String, Value)>, bool)> {
        let State { pager, colls, .. } = self;
        let mut out = Vec::new();
        let (mut bytes, mut full) = (0usize, false);
        let r = match colls.get(coll) {
            Some(c) => c.walk(pager, coll, from, Bound::Unbounded, &mut Walk { rev: false, values: true, lost: None, skip: None }, &mut |id, t| {
                out.push((String::from(id), parse(t)?));
                bytes += id.len() + t.len();
                full = out.len() >= SCAN_CHUNK || bytes >= SCAN_BYTES;
                Ok(!full)
            }),
            None => Ok(()),
        };
        self.note(r).map(|_| (out, full))
    }

    fn ids(&mut self, coll: &str) -> StoreResult<Vec<String>> {
        let State { pager, colls, .. } = self;
        let mut out = Vec::new();
        let r = match colls.get(coll) {
            Some(c) => c.walk(pager, coll, Bound::Unbounded, Bound::Unbounded, &mut Walk { rev: false, values: false, lost: None, skip: None }, &mut |id, _| {
                out.push(String::from(id));
                Ok(true)
            }),
            None => Ok(()),
        };
        self.note(r).map(|_| out)
    }

    /// what the readers of Store read: everything that can be read, damage remembered;
    /// f(id, json) -> go on
    fn lenient(&mut self, coll: &str, values: bool, f: &mut dyn FnMut(&str, &str) -> bool) {
        let State { pager, colls, damage, .. } = self;
        let Some(c) = colls.get(coll) else { return };
        let mut lost = Vec::new();
        let r = c.walk(pager, coll, Bound::Unbounded, Bound::Unbounded, &mut Walk { rev: false, values, lost: Some(&mut lost), skip: None }, &mut |id, t| Ok(f(id, t)));
        // (an I/O error ends the walk with what was read before it, and refuses no commit)
        if let Err(e @ StoreError::Corrupt(_)) = r {
            lost.push(e.to_string());
        }
        if let Some(first) = lost.into_iter().next() {
            damage.get_or_insert(first);
        }
    }

    fn index(&self, coll: &str, name: &str) -> StoreResult<(&Coll, &IdxState)> {
        let c = self.colls.get(coll).ok_or_else(|| no_index(coll, name))?;
        let ix = c.idx.get(name).filter(|i| i.def.is_some()).ok_or_else(|| no_index(coll, name))?;
        Ok((c, ix))
    }

    fn range(&mut self, coll: &str, name: &str, keys: (Bound<&Key>, Bound<&Key>), order: Order, limit: usize) -> StoreResult<Vec<(String, Value)>> {
        self.index(coll, name)?;
        if !bounds_ok(&keys) {
            return Ok(Vec::new());
        }
        let State { pager, colls, .. } = self;
        let c = &colls[coll];
        let ix = &c.idx[name];
        let (lo, hi) = index::key_bounds(keys.0, keys.1);
        let mut ids = Vec::new();
        let r = ix
            .entries(pager, lo.as_ref().map(|b| &b[..]), hi.as_ref().map(|b| &b[..]), order == Order::Desc, &mut |k| {
                if ids.len() >= limit {
                    return false;
                }
                if let Some(id) = index::fwd_id(k) {
                    ids.push(String::from(id));
                }
                ids.len() < limit
            })
            .and_then(|_| {
                let mut out = Vec::with_capacity(ids.len());
                for id in ids {
                    if let Some(t) = c.text(pager, &id)? {
                        out.push((id, parse(&t)?));
                    }
                }
                Ok(out)
            });
        self.note(r)
    }

    fn count_key(&mut self, coll: &str, name: &str, key: &Key) -> StoreResult<usize> {
        self.index(coll, name)?;
        let State { pager, colls, .. } = self;
        let mut e = Vec::new();
        index::enc(key, &mut e);
        let mut n = 0;
        let r = colls[coll].idx[name].holders(pager, &e, &mut |_| {
            n += 1;
            true
        });
        self.note(r).map(|_| n)
    }

    /// what a transaction does to each record (the last change of one wins), checked: the
    /// limits and (`unique`) the unique indexes.  `lenient` (the replay of an open with repair):
    /// what a damaged page hides counts as not there, the damage is remembered, and the
    /// tolerant rewrite after the replay counts and indexes the records anew
    fn plan(&mut self, ops: Vec<(String, String, Option<Value>)>, unique: bool, lenient: bool) -> StoreResult<Vec<Rec>> {
        self.plan_with(ops, unique, lenient, true)
    }

    /// plan; `indexes` false: the records' changes only, no index keys (a repair whose tolerant
    /// rewrite builds every index anew from the records: its index changes would be held for
    /// nothing, a delete's markers too)
    fn plan_with(&mut self, ops: Vec<(String, String, Option<Value>)>, unique: bool, lenient: bool, indexes: bool) -> StoreResult<Vec<Rec>> {
        let mut last: BTreeMap<(String, String), Option<Value>> = BTreeMap::new();
        for (c, i, v) in ops {
            last.insert((c, i), v);
        }
        if last.len() > FRAME_RECS {
            return Err(StoreError::TooLarge);
        }
        let State { pager, colls, damage, .. } = self;
        let mut seen = |r: StoreResult<()>| match r {
            // (an I/O error ends the open: an open again replays the same frames)
            Err(e @ StoreError::Corrupt(_)) if lenient => {
                damage.get_or_insert_with(|| e.to_string());
                Ok(())
            }
            r => r,
        };
        let mut recs = Vec::with_capacity(last.len());
        // the values of the frame's JSON: the array, and per record its array and three strings
        let mut values = 1usize;
        let mut entries = 0usize;
        for ((coll, id), v) in last {
            if coll.len() > MAX_NAME || id.len() > MAX_ID {
                return Err(StoreError::TooLarge);
            }
            values += 4 + v.as_ref().map_or(0, json_values);
            if values > FRAME_VALUES {
                return Err(StoreError::TooLarge);
            }
            let text = match &v {
                Some(v) => Some(json::stringify_with_limits(v, record_limits()).map_err(|_| StoreError::TooLarge)?),
                None => None,
            };
            let (mut existed, mut keys) = (false, Vec::new());
            if let Some(c) = colls.get(&coll) {
                match c.has(pager, &id) {
                    Ok(e) => existed = e,
                    Err(e) => seen(Err(e))?,
                }
                // (a lenient plan past its budget, damage noted: no more index keys -- the
                // tolerant rewrite builds the indexes from the records)
                let indexes = indexes && !(lenient && entries > TX_INDEX_BYTES);
                for (name, ix) in c.idx.iter().filter(|_| indexes) {
                    let Some(def) = &ix.def else { continue };
                    let old = match ix.keys_now(pager, &id) {
                        Ok(o) => o,
                        Err(e) => {
                            seen(Err(e))?;
                            Vec::new()
                        }
                    };
                    let mut new = v.as_ref().map_or_else(Vec::new, |v| def.encs(&id, v));
                    if index::split(&new).iter().any(|e| 1 + e.len() + id.len() > MAX_KEY) {
                        if !lenient {
                            return Err(StoreError::TooLarge);
                        }
                        // (a replay over a catalog the frame was not checked against: the
                        // index is built anew from the records, which leaves it out if need be)
                        seen(Err(StoreError::Corrupt(format!("{}.{}: a key over 1 KiB in the log", coll, name))))?;
                        new = Vec::new();
                    }
                    entries += IdxState::change_bytes(&id, &old, &new);
                    if entries > TX_INDEX_BYTES {
                        if !lenient {
                            return Err(StoreError::TooLarge);
                        }
                        // (as above: the tolerant rewrite builds the index from the records; no
                        // pair is kept, or a delete's old keys would become markers all the same)
                        seen(Err(StoreError::Corrupt(format!("{}.{}: a transaction of more than {} MiB of index entries in the log", coll, name, TX_INDEX_BYTES >> 20))))?;
                        continue;
                    }
                    // (keys that stay as they were are not kept: a record with many of them, changed
                    // elsewhere, would hold them twice for nothing -- check_unique still finds it
                    // as their holder in the index)
                    if old != new {
                        keys.push((name.clone(), old, new));
                    }
                }
            }
            recs.push(Rec { coll, id, text, existed, keys });
        }
        if unique {
            check_unique(pager, colls, &recs)?;
        }
        Ok(recs)
    }

    /// take a planned transaction into the overlay (its frame is durable)
    fn apply(&mut self, recs: Vec<Rec>) {
        for r in recs {
            let c = self.colls.entry(r.coll).or_insert_with(Coll::new);
            c.delta += r.text.is_some() as i64 - r.existed as i64;
            for (name, old, new) in r.keys {
                if let Some(ix) = c.idx.get_mut(&name) {
                    self.idx_over += IdxState::change_bytes(&r.id, &old, &new);
                    ix.set(&r.id, &old, new);
                }
            }
            c.over.insert(r.id, r.text);
        }
    }

    /// whether the changes in memory call for a checkpoint: the log past the threshold, or the
    /// index entries of the overlays (a small frame can give many of them)
    fn over_threshold(&self, bytes: u64) -> bool {
        self.wal_len > bytes || self.idx_over as u64 > bytes
    }

    /// whether a checkpoint has something to write (also frames without changes -- marks --
    /// whose seq the meta page does not cover yet)
    fn busy(&self) -> bool {
        self.seq != self.meta_seq || !self.drops.is_empty() || self.colls.values().any(Coll::changed)
    }

    /// a frame of its own, without changes, before a meta page the log does not lead up to
    /// (add_index, drop_index, a checkpoint of drops only): such a meta page gets a seq of its
    /// own.  Torn while it is written, the frame is still in the log and the open falls back
    /// safely; lost later (damaged, the log emptied), the open finds an empty log or a gap
    /// after the meta page before and refuses, instead of bringing back the catalog before
    fn mark(&mut self) -> StoreResult<()> {
        if self.seq != self.meta_seq {
            // frames of transactions lead up to it already
            return Ok(());
        }
        let seq = self.seq + 1;
        let (magic, body) = match &self.pager.keys {
            Some(k) => (WAL_SEALED, k.seal_frame(seq, b"[]")),
            None => (WAL_MAGIC, b"[]".to_vec()),
        };
        self.append(magic, seq, &body)
    }

    /// append a frame to the log: it counts (wal_len, seq) only once it is written and, with
    /// durable, synced.  One that fails is cut off again; where the log's end before it cannot
    /// be made sure -- the cut fails, or a sync failed (the disk may hold the frame or not, and
    /// an open may replay it) -- nothing more is written before an open, which reads what the
    /// log holds
    fn append(&mut self, magic: &[u8; 4], seq: u64, body: &[u8]) -> StoreResult<()> {
        let f = wal::frame(magic, seq, body);
        let off = self.wal_len;
        if self.wal.write_at(off, &f) != Some(f.len()) {
            if !self.wal.set_len(off) {
                self.failed.get_or_insert_with(|| format!("{} could not be cut back after a failed write", self.wal_path));
            }
            return Err(io("cannot write", &self.wal_path));
        }
        if self.durable && !self.wal.sync() {
            self.wal.set_len(off);
            self.failed.get_or_insert_with(|| format!("{} could not be synced: a transaction that failed may be there after the next open", self.wal_path));
            return Err(io("cannot sync", &self.wal_path));
        }
        self.wal_len = off + f.len() as u64;
        self.seq = seq;
        Ok(())
    }

    /// write the overlay into the trees, a meta page, and empty the log
    fn checkpoint(&mut self) -> StoreResult<()> {
        self.write_checkpoint()?;
        self.empty_log()
    }

    /// the overlay into the trees and a meta page, the log left as it is: the next open skips
    /// its frames up to the meta page's seq (the replay of an open writes these when the changes
    /// in memory pass the threshold, with the rest of the log still to come)
    fn write_checkpoint(&mut self) -> StoreResult<()> {
        self.ready()?;
        if self.busy() {
            self.mark()?;
            self.pager.begin();
            match self.checkpoint_write() {
                Ok((catalog, done)) => {
                    self.take(catalog, done);
                    self.meta_seq = self.seq;
                }
                Err(e) => {
                    self.pager.abort();
                    self.failed_commit(&e);
                    if let StoreError::Corrupt(_) = e {
                        self.damage.get_or_insert_with(|| e.to_string());
                    }
                    return Err(e);
                }
            }
        }
        Ok(())
    }

    /// a checkpoint, and a meta page even when nothing changed
    fn settle(&mut self) -> StoreResult<()> {
        if self.busy() {
            return self.checkpoint();
        }
        self.ready()?;
        self.mark()?;
        self.pager.begin();
        if let Err(e) = self.pager.commit(self.seq, self.catalog) {
            self.pager.abort();
            self.failed_commit(&e);
            return Err(e);
        }
        self.meta_seq = self.seq;
        self.empty_log()
    }

    fn checkpoint_write(&mut self) -> StoreResult<(Option<Ptr>, Vec<Done>)> {
        let State { pager, colls, drops, catalog, seq, .. } = self;
        let mut cat: Vec<Change> = Vec::new();
        let mut done = Vec::new();
        for (name, c) in colls.iter() {
            let mut root = c.root;
            if !c.over.is_empty() {
                let ch: Vec<Change> = c.over.iter().map(|(id, t)| (id.as_bytes().to_vec(), t.as_ref().map(|t| t.as_bytes().to_vec()))).collect();
                root = btree::apply(pager, root, &ch)?;
            }
            let count = c.len();
            let (mut idx, mut gone) = (Vec::new(), Vec::new());
            for (iname, ix) in &c.idx {
                if ix.def.is_none() && !c.over.is_empty() {
                    // an Index::by not added since the open missed these changes: it goes, and
                    // add_index builds it anew
                    btree::free_tree(pager, ix.root)?;
                    cat.push((idx_key(name, iname), None));
                    gone.push(iname.clone());
                    continue;
                }
                if ix.is_clean() {
                    continue;
                }
                let r = btree::apply(pager, ix.root, &ix.changes())?;
                cat.push((idx_key(name, iname), Some(ix.cat_value(r))));
                idx.push((iname.clone(), r));
            }
            if !c.over.is_empty() {
                if count == 0 && c.idx.len() == gone.len() {
                    cat.push((coll_key(name), None));
                } else {
                    cat.push((coll_key(name), Some(coll_value(root, count))));
                }
            }
            done.push(Done { name: name.clone(), root, count, idx, gone });
        }
        for (key, root) in drops.iter() {
            btree::free_tree(pager, *root)?;
            cat.push((key.clone(), None));
        }
        // (a stable sort: an index added again after a drop of its name keeps its entry)
        cat.sort_by(|a, b| a.0.cmp(&b.0));
        cat.dedup_by(|a, b| a.0 == b.0);
        let catalog = btree::apply(pager, *catalog, &cat)?;
        pager.commit(*seq, catalog)?;
        Ok((catalog, done))
    }

    /// the trees of a checkpoint or rewrite are the store's now
    fn take(&mut self, catalog: Option<Ptr>, done: Vec<Done>) {
        self.catalog = catalog;
        self.idx_over = 0;
        for d in done {
            let Some(c) = self.colls.get_mut(&d.name) else { continue };
            c.root = d.root;
            c.count = d.count;
            c.delta = 0;
            c.over.clear();
            for (n, r) in d.idx {
                if let Some(ix) = c.idx.get_mut(&n) {
                    ix.root = r;
                    ix.fwd.clear();
                    ix.rev.clear();
                }
            }
            for g in d.gone {
                c.idx.remove(&g);
            }
        }
        self.colls.retain(|_, c| c.len() > 0 || !c.idx.is_empty() || !c.over.is_empty());
        self.drops.clear();
    }

    /// empty the log (after a meta page with its seq): durably, before a frame goes at its start
    fn empty_log(&mut self) -> StoreResult<()> {
        if self.wal_len == 0 {
            return Ok(());
        }
        if !self.wal.set_len(0) {
            // the old frames stay, the meta page covers them: a frame written behind them would
            // follow them without a gap, and with that meta page lost later the open would replay
            // it against the catalog before (a unique index dropped, say) -- so nothing more is
            // written before an open, which empties such a log first
            let e = io("cannot empty", &self.wal_path);
            self.failed.get_or_insert_with(|| e.to_string());
            return Err(e);
        }
        self.wal_len = 0;
        if self.durable && !self.wal.sync() {
            // after a crash the old frames could come back behind the new ones
            let e = io("cannot sync", &self.wal_path);
            self.failed.get_or_insert_with(|| e.to_string());
            return Err(e);
        }
        Ok(())
    }

    /// remove an index from the catalog in a commit of its own, its pages freed: durable before
    /// any transaction that it no longer checks (the log keeps no drops)
    fn drop_index(&mut self, coll: &str, name: &str) -> StoreResult<bool> {
        if !self.colls.get(coll).is_some_and(|c| c.idx.contains_key(name)) {
            return Ok(false);
        }
        self.checkpoint()?;
        // (the checkpoint may have dropped an Index::by that missed changes)
        let Some(root) = self.colls.get(coll).and_then(|c| c.idx.get(name)).map(|ix| ix.root) else { return Ok(true) };
        // a collection without records whose last index this is goes from the catalog with it
        // (else every open would load its entry again); the checkpoint above left no changes
        let empty = self.colls.get(coll).filter(|c| c.len() == 0 && c.idx.len() == 1 && c.over.is_empty()).map(|c| c.root);
        self.mark()?;
        self.pager.begin();
        let r = btree::free_tree(&mut self.pager, root).and_then(|_| {
            // (in key order: "c..." before "i...")
            let mut changes = Vec::new();
            if let Some(records) = empty {
                btree::free_tree(&mut self.pager, records)?;
                changes.push((coll_key(coll), None));
            }
            changes.push((idx_key(coll, name), None));
            changes.sort_by(|a: &Change, b: &Change| a.0.cmp(&b.0));
            let cat = btree::apply(&mut self.pager, self.catalog, &changes)?;
            self.pager.commit(self.seq, cat)?;
            Ok(cat)
        });
        match r {
            Ok(cat) => {
                self.catalog = cat;
                if let Some(c) = self.colls.get_mut(coll) {
                    c.idx.remove(name);
                }
                self.colls.retain(|_, c| c.len() > 0 || !c.idx.is_empty() || !c.over.is_empty());
                self.meta_seq = self.seq;
                // (the mark is covered: a log left with it would let a lost meta page pass)
                self.empty_log()?;
                Ok(true)
            }
            Err(e) => {
                self.pager.abort();
                self.failed_commit(&e);
                Err(e)
            }
        }
    }

    /// a stored Index::by is added again: its keys for the records changed since the checkpoint,
    /// worked out and checked on a copy of its changes; it is taken only when all went well.
    /// Some(def) back: its changes would be more than a transaction may make (build it anew)
    fn attach(&mut self, coll: &str, name: &str, def: Index) -> StoreResult<Option<Index>> {
        let State { pager, colls, drops, idx_over, .. } = self;
        let Some(c) = colls.get_mut(coll) else { return Err(no_index(coll, name)) };
        let Some(ix) = c.idx.get(name) else { return Err(no_index(coll, name)) };
        let mut changes = Vec::new();
        let mut bytes = 0usize;
        for (id, t) in &c.over {
            let old = ix.keys_now(pager, id)?;
            let new = match t {
                Some(t) => def.encs(id, &parse(t)?),
                None => Vec::new(),
            };
            if index::split(&new).iter().any(|e| 1 + e.len() + id.len() > MAX_KEY) {
                return Err(StoreError::TooLarge);
            }
            if old == new {
                // (its entries in the tree stay right, and holders() finds them)
                continue;
            }
            bytes += IdxState::change_bytes(id, &old, &new);
            if bytes > TX_INDEX_BYTES {
                // more entries than a transaction may make: not in memory -- the caller builds
                // the index anew (bounded) after a checkpoint, which drops this one
                return Ok(Some(def));
            }
            changes.push((id.clone(), old, new));
        }
        let mut next = IdxState { def: None, spec: ix.spec.clone(), unique: ix.unique, root: ix.root, fwd: ix.fwd.clone(), rev: ix.rev.clone() };
        let mine: Vec<(String, Vec<u8>)> = changes.iter().map(|(id, _, new)| (id.clone(), new.clone())).collect();
        for (id, old, new) in changes {
            next.set(&id, &old, new);
        }
        if next.unique {
            for (id, new) in &mine {
                for e in index::split(new) {
                    let mut other = None;
                    next.holders(pager, e, &mut |h| {
                        if h != id {
                            other = Some(String::from(h));
                        }
                        other.is_none()
                    })?;
                    if let Some(o) = other {
                        // the stored index does not hold for the records: it goes
                        let why = conflict(coll, name, e, &o, id);
                        if let Some(ix) = c.idx.remove(name) {
                            drops.push((idx_key(coll, name), ix.root));
                        }
                        return Err(why);
                    }
                }
            }
        }
        next.def = Some(def);
        c.idx.insert(String::from(name), next);
        *idx_over += bytes;
        Ok(None)
    }

    /// build an index from the records (the overlay is empty: a checkpoint ran) and store it in
    /// place of one of the name: in one commit, so a build that fails (Conflict) leaves the one
    /// before as it was
    fn build(&mut self, coll: &str, name: &str, def: Index) -> StoreResult<()> {
        self.mark()?;
        self.pager.begin();
        let src = self.colls.get(coll).and_then(|c| c.root);
        let before = self.colls.get(coll).and_then(|c| c.idx.get(name)).map(|ix| ix.root);
        let r = build_tree(&mut self.pager, src, &def, &format!("{}.{}", coll, name)).and_then(|root| {
            if let Some(old) = before {
                btree::free_tree(&mut self.pager, old)?;
            }
            let cat = btree::apply(&mut self.pager, self.catalog, &[(idx_key(coll, name), Some(index::cat_value(&def.spec, def.unique, root)))])?;
            self.pager.commit(self.seq, cat)?;
            Ok((root, cat))
        });
        match r {
            Ok((root, cat)) => {
                self.catalog = cat;
                self.colls.entry(String::from(coll)).or_insert_with(Coll::new).idx.insert(String::from(name), IdxState::new(def, root));
                self.meta_seq = self.seq;
                self.empty_log()
            }
            Err(e) => {
                self.pager.abort();
                self.failed_commit(&e);
                Err(e)
            }
        }
    }

    /// read every page of every tree -> what is wrong (damage, and an I/O error apart)
    fn verify(&mut self, out: &mut Faults) {
        let State { pager, colls, catalog, .. } = self;
        btree::verify(pager, *catalog, out);
        for (name, c) in colls.iter() {
            // (a tree that met damage or an I/O error has an incomplete count)
            let before = (out.lost.len(), out.ios);
            let n = btree::verify(pager, c.root, out);
            let whole = (out.lost.len(), out.ios) == before;
            if whole && n != c.count {
                out.lost.push(format!("{:?}: {} records in the tree, {} in the catalog", name, n, c.count));
            }
            let mut fields = Vec::new();
            for (iname, ix) in c.idx.iter() {
                let before = (out.lost.len(), out.ios);
                btree::verify(pager, ix.root, out);
                // (its entries against the records only where both trees read whole)
                if !whole || (out.lost.len(), out.ios) != before {
                    continue;
                }
                let label = format!("index {}", named(name, iname));
                verify_index(pager, c.root, ix.root, &label, out);
                if let (Spec::Field(_), Some(def), true) = (&ix.spec, &ix.def, (out.lost.len(), out.ios) == before) {
                    fields.push((def, ix.root, label));
                }
            }
            if whole {
                verify_records(pager, name, c.root, fields, out);
            }
        }
        out.lost.dedup();
    }
}

/// the records of a collection's tree: each is JSON, and an Index::field holds the keys it gives,
/// both of the meta page in use -- read once for all `fields` (the definition, the tree, the name).
/// What an Index::by should hold only its function knows: its entries are compared with each
/// other and with the records' ids alone (verify_index)
fn verify_records(pg: &mut Pager, coll: &str, records: Option<Ptr>, mut fields: Vec<(&Index, Option<Ptr>, String)>, out: &mut Faults) {
    let mut after: Option<Vec<u8>> = None;
    loop {
        let part = match chunk(pg, records, after.as_deref()) {
            Ok(p) => p,
            Err(e) => return out.push(e),
        };
        let Some(last) = part.last() else { return };
        after = Some(last.0.clone());
        for (id, t) in part {
            let (Ok(id), Ok(t)) = (core::str::from_utf8(&id), core::str::from_utf8(&t)) else {
                return out.lost.push(no_utf8(coll, &id));
            };
            let Ok(v) = parse(t) else { return out.lost.push(format!("{} is no JSON", named(coll, id))) };
            // (one finding per index is enough: it is built anew as a whole)
            fields.retain(|(def, root, label)| match btree::get(pg, *root, &index::rev_key(id)) {
                Ok(have) if have.as_deref().unwrap_or_default() == def.encs(id, &v) => true,
                Ok(_) => {
                    out.lost.push(format!("{}: the keys of {:?} are not those of its record", label, id));
                    false
                }
                Err(e) => {
                    out.push(e);
                    false
                }
            });
        }
    }
}

/// the entries of an index tree against the records of its collection's tree, both of the meta
/// page in use (the changes in memory are in neither): each forward entry names a record and is
/// in that record's reverse entry, each reverse entry's keys have their forward entries -- an
/// entry left behind for a deleted record, or one a record's keys do not hold, is found here
/// (no reader shows it: find and range pass over an id without a record)
fn verify_index(pg: &mut Pager, records: Option<Ptr>, root: Option<Ptr>, label: &str, out: &mut Faults) {
    // one pass, in key order (the forward entries come first): the forward entries are counted;
    // each reverse entry -- read once per record -- names a record, and each of its keys has its
    // forward entry; the forward entries the reverse ones confirm must be all of them, so one
    // that no record's keys hold (left for a deleted record, say) shows as one too many
    let mut after: Option<Vec<u8>> = None;
    let (mut forward, mut confirmed) = (0u64, 0u64);
    let r = (|| -> StoreResult<Option<String>> {
        loop {
            let part = chunk(pg, root, after.as_deref())?;
            let Some(last) = part.last() else { break };
            after = Some(last.0.clone());
            for (k, v) in part {
                match k.first() {
                    Some(1) => forward += 1,
                    Some(2) => {
                        let Ok(id) = core::str::from_utf8(&k[1..]) else { return Ok(Some(format!("{}: keys of an id that is no UTF-8", label))) };
                        if !btree::contains(pg, records, id.as_bytes())? {
                            return Ok(Some(format!("{}: keys of {:?}, which is no record", label, id)));
                        }
                        // (its keys as encs() writes them: whole and in order, none twice -- one
                        // twice would confirm a forward entry too many)
                        let keys = index::split(&v);
                        if keys.iter().map(|e| e.len()).sum::<usize>() != v.len() || keys.windows(2).any(|w| w[0] >= w[1]) {
                            return Ok(Some(format!("{}: the keys of {:?} are malformed or out of order", label, id)));
                        }
                        for e in keys {
                            if !btree::contains(pg, root, &index::fwd_key(e, id))? {
                                return Ok(Some(format!("{}: a key of {:?} without its entry", label, id)));
                            }
                            confirmed += 1;
                        }
                    }
                    _ => return Ok(Some(format!("{}: an entry of no kind", label))),
                }
            }
        }
        Ok((forward != confirmed).then(|| format!("{}: {} entries, {} of them held by a record's keys", label, forward, confirmed)))
    })();
    match r {
        Ok(None) => {}
        Ok(Some(why)) => out.lost.push(why),
        Err(e) => out.push(e),
    }
}

fn conflict(coll: &str, name: &str, e: &[u8], a: &str, b: &str) -> StoreError {
    let key = match index::dec(e) {
        Some(k) => format!("{:?}", k),
        None => format!("{:?}", e),
    };
    StoreError::Conflict(format!("{}.{}: key {} of {} and {}", coll, name, key, a, b))
}

/// whether a transaction keeps every unique index unique -> the first conflict
fn check_unique(pg: &mut Pager, colls: &BTreeMap<String, Coll>, recs: &[Rec]) -> StoreResult<()> {
    // per index the records whose keys of it the transaction changes (they have them here anew);
    // one whose keys stay is not in it, and stays the holder of its keys
    let mut touched: BTreeMap<(&str, &str), BTreeSet<&str>> = BTreeMap::new();
    for r in recs {
        for (name, _, _) in &r.keys {
            touched.entry((&r.coll, name)).or_default().insert(&r.id);
        }
    }
    let mut claimed: BTreeMap<(&str, &str, &[u8]), &str> = BTreeMap::new();
    for r in recs {
        let Some(c) = colls.get(&r.coll) else { continue };
        for (name, _, new) in &r.keys {
            if !c.idx.get(name).is_some_and(|i| i.unique) {
                continue;
            }
            let mine = &touched[&(r.coll.as_str(), name.as_str())];
            let ix = &c.idx[name];
            for e in index::split(new) {
                // another record of this transaction
                if let Some(other) = claimed.insert((&r.coll, name, e), &r.id) {
                    if other != r.id {
                        return Err(conflict(&r.coll, name, e, other, &r.id));
                    }
                }
                // a record that keeps it (one the transaction changes has its keys here anew)
                let mut holder = None;
                ix.holders(pg, e, &mut |h| {
                    if h != r.id && !mine.contains(h) {
                        holder = Some(String::from(h));
                    }
                    holder.is_none()
                })?;
                if let Some(h) = holder {
                    return Err(conflict(&r.coll, name, e, &h, &r.id));
                }
            }
        }
    }
    Ok(())
}

/// records of a tree from after `after` on, a chunk of them
fn chunk(pg: &mut Pager, root: Option<Ptr>, after: Option<&[u8]>) -> StoreResult<Vec<(Vec<u8>, Vec<u8>)>> {
    let mut out = Vec::new();
    let mut bytes = 0;
    let lo = after.map_or(Bound::Unbounded, Bound::Excluded);
    btree::scan(pg, root, lo, Bound::Unbounded, &mut Walk { rev: false, values: true, lost: None, skip: None }, &mut |k: &[u8], v: &[u8]| {
        bytes += k.len() + v.len();
        out.push((k.to_vec(), v.to_vec()));
        Ok(out.len() < CHUNK_RECS && bytes < CHUNK_BYTES)
    })?;
    Ok(out)
}

/// the entries an index build holds in memory before it writes them into its tree: a chunk of
/// records can give far more entry bytes than it holds (short keys, long ids in every entry)
const BUILD_BYTES: usize = 16 << 20;

/// the tree of an index over the records of the tree at src (in the same page file).  One that
/// fails frees what it built (a repair's rewrite publishes the file without that index, and
/// the pages would be neither in a tree nor free)
fn build_tree(pg: &mut Pager, src: Option<Ptr>, def: &Index, label: &str) -> StoreResult<Option<Ptr>> {
    let mut root = None;
    match build_into(pg, src, def, label, &mut root) {
        Ok(()) => Ok(root),
        Err(e) => {
            // (pages written in this transaction go straight back to the free ones)
            let _ = btree::free_tree(pg, root);
            Err(e)
        }
    }
}

/// write the batch of an index build into its tree once it holds BUILD_BYTES (the unique keys
/// of the batch are found in the tree from then on)
fn flush_at(pg: &mut Pager, root: &mut Option<Ptr>, batch: &mut BTreeMap<Vec<u8>, Option<Vec<u8>>>, claimed: &mut BTreeMap<Vec<u8>, String>, bytes: &mut usize) -> StoreResult<()> {
    if *bytes >= BUILD_BYTES {
        let ch: Vec<Change> = core::mem::take(batch).into_iter().collect();
        *root = btree::apply(pg, *root, &ch)?;
        claimed.clear();
        *bytes = 0;
    }
    Ok(())
}

fn build_into(pg: &mut Pager, src: Option<Ptr>, def: &Index, label: &str, root: &mut Option<Ptr>) -> StoreResult<()> {
    let mut after: Option<Vec<u8>> = None;
    let mut batch: BTreeMap<Vec<u8>, Option<Vec<u8>>> = BTreeMap::new();
    let mut bytes = 0usize;
    // the unique keys of the batch not written yet (those written are found in the tree)
    let mut claimed: BTreeMap<Vec<u8>, String> = BTreeMap::new();
    loop {
        let recs = chunk(pg, src, after.as_deref())?;
        let Some(last) = recs.last() else { break };
        after = Some(last.0.clone());
        for (id, text) in recs {
            let id = String::from_utf8(id).map_err(|_| corrupt("an id that is no UTF-8"))?;
            let v = parse(core::str::from_utf8(&text).map_err(|_| corrupt("a record that is no UTF-8"))?)?;
            let encs = def.encs(&id, &v);
            for e in index::split(&encs) {
                if 1 + e.len() + id.len() > MAX_KEY {
                    return Err(StoreError::TooLarge);
                }
                if def.unique {
                    if let Some(o) = claimed.get(e) {
                        return Err(conflict_at(label, e, o, &id));
                    }
                    // a record of a batch written already
                    let mut other = None;
                    let lo = index::fwd_key(e, "");
                    let mut hi = lo.clone();
                    hi.push(0xFF);
                    btree::scan(pg, *root, Bound::Included(&lo), Bound::Excluded(&hi), &mut Walk { rev: false, values: false, lost: None, skip: None }, &mut |k: &[u8], _: &[u8]| {
                        other = index::fwd_id(k).map(String::from);
                        Ok(false)
                    })?;
                    if let Some(o) = other {
                        return Err(conflict_at(label, e, &o, &id));
                    }
                    claimed.insert(e.to_vec(), id.clone());
                }
                let k = index::fwd_key(e, &id);
                bytes += k.len();
                batch.insert(k, Some(Vec::new()));
                // (within a record too: one record can hold a great many keys)
                flush_at(pg, root, &mut batch, &mut claimed, &mut bytes)?;
            }
            if !encs.is_empty() {
                let k = index::rev_key(&id);
                bytes += k.len() + encs.len();
                batch.insert(k, Some(encs));
                flush_at(pg, root, &mut batch, &mut claimed, &mut bytes)?;
            }
        }
    }
    if !batch.is_empty() {
        let ch: Vec<Change> = batch.into_iter().collect();
        *root = btree::apply(pg, *root, &ch)?;
    }
    Ok(())
}

fn conflict_at(label: &str, e: &[u8], a: &str, b: &str) -> StoreError {
    let (coll, name) = label.split_once('.').unwrap_or((label, ""));
    conflict(coll, name, e, a, b)
}

/// copy the entries of a tree into another page file
fn copy_tree(pg: &mut Pager, root: Option<Ptr>, np: &mut Pager) -> StoreResult<Option<Ptr>> {
    let mut out = None;
    let mut after: Option<Vec<u8>> = None;
    loop {
        let part = chunk(pg, root, after.as_deref())?;
        let Some(last) = part.last() else { break };
        after = Some(last.0.clone());
        let ch: Vec<Change> = part.into_iter().map(|(k, v)| (k, Some(v))).collect();
        out = btree::apply(np, out, &ch)?;
    }
    Ok(out)
}

/// copy the records of a collection (tree and overlay) into another page file -> its tree and
/// count (`lost`: skip and name what cannot be read, a record that is no JSON too -- no reader
/// could read it there either, and no index be built over it)
fn copy_records(pg: &mut Pager, name: &str, c: &Coll, np: &mut Pager, mut lost: Option<&mut Vec<String>>) -> StoreResult<(Option<Ptr>, u64)> {
    let mut root = None;
    let mut count = 0u64;
    let mut after: Option<String> = None;
    loop {
        let mut part: Vec<Change> = Vec::new();
        // where a part that is full ends (None: the collection does)
        let (mut seen, mut bytes, mut next) = (0, 0, None);
        let (tolerant, mut bad) = (lost.is_some(), Vec::new());
        let lo = after.as_deref().map_or(Bound::Unbounded, Bound::Excluded);
        let mut w = Walk { rev: false, values: true, lost: lost.as_deref_mut(), skip: None };
        c.walk(pg, name, lo, Bound::Unbounded, &mut w, &mut |id, t| {
            seen += 1;
            bytes += id.len() + t.len();
            if tolerant && parse(t).is_err() {
                bad.push(format!("{} is no JSON", named(name, id)));
            } else {
                part.push((id.as_bytes().to_vec(), Some(t.as_bytes().to_vec())));
            }
            if seen < CHUNK_RECS && bytes < CHUNK_BYTES {
                return Ok(true);
            }
            next = Some(String::from(id));
            Ok(false)
        })?;
        if let Some(l) = &mut lost {
            l.append(&mut bad);
        }
        if !part.is_empty() {
            count += part.len() as u64;
            root = btree::apply(np, root, &part)?;
        }
        if next.is_none() {
            return Ok((root, count));
        }
        after = next;
    }
}

/// copy every tree into a new page file (`tolerant`: what can be read, the indexes built anew)
fn copy_all(st: &mut State, np: &mut Pager, tolerant: bool, lost: &mut Vec<String>) -> StoreResult<(Option<Ptr>, Vec<Done>)> {
    let State { pager, colls, .. } = st;
    let mut cat: Vec<Change> = Vec::new();
    let mut out = Vec::new();
    for (name, c) in colls.iter() {
        let (root, count) = copy_records(pager, name, c, np, if tolerant { Some(&mut *lost) } else { None })?;
        let (mut idx, mut gone) = (Vec::new(), Vec::new());
        for (iname, ix) in &c.idx {
            let r = match (&ix.def, tolerant) {
                (_, false) => Some(copy_tree(pager, ix.root, np)?),
                (Some(def), true) => match build_tree(np, root, def, &format!("{}.{}", name, iname)) {
                    Ok(r) => Some(r),
                    // (an I/O error drops data.new: no index is lost to a read that may pass)
                    Err(e @ StoreError::Io(_)) => return Err(e),
                    Err(e) => {
                        lost.push(format!("index {}: {}", named(name, iname), e));
                        None
                    }
                },
                (None, true) => None,
            };
            match r {
                Some(r) => {
                    cat.push((idx_key(name, iname), Some(ix.cat_value(r))));
                    idx.push((iname.clone(), r));
                }
                None => gone.push(iname.clone()),
            }
        }
        if count > 0 || !idx.is_empty() {
            cat.push((coll_key(name), Some(coll_value(root, count))));
        }
        out.push(Done { name: name.clone(), root, count, idx, gone });
    }
    cat.sort_by(|a, b| a.0.cmp(&b.0));
    let catalog = btree::apply(np, None, &cat)?;
    Ok((catalog, out))
}

/// write every tree into data.new and put it in place of data.jfs (vacuum, rekey; `tolerant`:
/// the salvage of an open with repair) -> what could not be read
fn rewrite(st: &mut State, dir: &str, opts: &Options, keys: Option<Keys>, tolerant: bool) -> StoreResult<Vec<String>> {
    if !tolerant {
        st.checkpoint()?;
    }
    let (data_path, new_path) = (join(dir, DATA_FILE), join(dir, NEW_FILE));
    let mut np = Pager::create_at(&new_path, keys, opts.cache_bytes, opts.durable)?;
    np.begin();
    let mut lost = Vec::new();
    let r = copy_all(st, &mut np, tolerant, &mut lost).and_then(|(catalog, done)| {
        np.commit(st.seq, catalog)?;
        Ok((catalog, done))
    });
    let (catalog, done) = match r {
        Ok(x) => x,
        Err(e) => {
            drop(np);
            plat::delete(&new_path);
            return Err(e);
        }
    };
    // Windows renames no file that is open
    np.close();
    st.pager.close();
    if !plat::rename(&new_path, &data_path) {
        if plat::fs::stat(&data_path).is_none() {
            // the rename deleted the target first and failed then (Android's documents): data.new
            // is whole and the next open takes it; opening data.jfs again would make an empty one
            st.failed.get_or_insert_with(|| format!("{} is gone and {} could not take its place: open the store again", DATA_FILE, NEW_FILE));
            return Err(io("cannot rename", &new_path));
        }
        if let Err(e) = st.pager.reopen(&data_path) {
            // the page file stays closed: nothing may be written before an open
            st.failed.get_or_insert_with(|| format!("{} cannot be opened again after a failed rename: {}", DATA_FILE, e));
            return Err(e);
        }
        plat::delete(&new_path);
        return Err(io("cannot rename", &new_path));
    }
    // (synced only with Options::durable, as every other write)
    let synced = !opts.durable || plat::fs::sync_dir(dir);
    if let Err(e) = np.reopen(&data_path) {
        // data.jfs is the new file (maybe under a new key), the state here the old one's: a
        // frame written now could not be read with it
        st.failed.get_or_insert_with(|| format!("{} was written anew and cannot be opened again: {}", DATA_FILE, e));
        return Err(e);
    }
    st.pager = np;
    for c in st.colls.values_mut() {
        c.over.clear();
        for ix in c.idx.values_mut() {
            ix.fwd.clear();
            ix.rev.clear();
        }
    }
    st.take(catalog, done);
    st.meta_seq = st.seq;
    if !synced && opts.durable {
        // after a crash the folder may hold the old file again (under the old key): nothing may
        // be written that needs the new one
        st.failed.get_or_insert_with(|| format!("the rename onto {} may not be durable: open the store again", DATA_FILE));
        return Err(io("cannot sync", dir));
    }
    st.empty_log().map_err(|e| StoreError::Io(format!("{} is written anew (under the new key, for rekey), but {} still holds the transactions before it: {}", DATA_FILE, WAL_FILE, e)))?;
    if !tolerant && settle_legacy(dir, opts).is_err() {
        // a snapshot of 0.2.2 that an open could not remove: rekey must not leave it readable
        return Err(io("cannot remove the files of a store of 0.2.2 in", dir));
    }
    lost.dedup();
    Ok(lost)
}

/// the catalog -> the collections and their indexes (`lost`: the entries that can be read, what
/// could not be read goes there)
fn load_catalog(pg: &mut Pager, root: Option<Ptr>, lost: Option<&mut Vec<String>>) -> StoreResult<BTreeMap<String, Coll>> {
    let mut entries = Vec::new();
    btree::scan(pg, root, Bound::Unbounded, Bound::Unbounded, &mut Walk { rev: false, values: true, lost, skip: None }, &mut |k: &[u8], v: &[u8]| {
        entries.push((k.to_vec(), v.to_vec()));
        Ok(true)
    })?;
    let bad = || corrupt("a damaged entry of the catalog");
    let name = |b: &[u8]| core::str::from_utf8(b).map(String::from).map_err(|_| bad());
    let mut colls = BTreeMap::new();
    for (k, v) in entries {
        match k.first() {
            Some(b'c') if v.len() >= PTR + 8 => {
                let c = colls.entry(name(&k[1..])?).or_insert_with(Coll::new);
                c.root = Ptr::get(&v);
                let mut n = [0u8; 8];
                n.copy_from_slice(&v[PTR..PTR + 8]);
                c.count = u64::from_le_bytes(n);
            }
            Some(b'i') if k.len() >= 2 && k.len() >= 2 + k[1] as usize => {
                let l = k[1] as usize;
                let ix = IdxState::from_cat(&v).ok_or_else(bad)?;
                colls.entry(name(&k[2..2 + l])?).or_insert_with(Coll::new).idx.insert(name(&k[2 + l..])?, ix);
            }
            _ => return Err(bad()),
        }
    }
    Ok(colls)
}

/// convert a store of 0.2.2 in dir into the page file -> the seq and catalog of its meta page and
/// what the old open found.  The file has no meta page until the converted trees are durable
/// (Pager::blank): a conversion cut off before is done again at the next open.  The old files
/// stay: the open removes them once it succeeded (settle_legacy), keeping those the repair could
/// not use, which legacy.keep names before the meta page is written
fn migrate(dir: &str, pager: &mut Pager, opts: &Options) -> StoreResult<(u64, Option<Ptr>, Recovery)> {
    let (data, seq, mut rec, unused) = legacy::load(dir, opts, pager.keys.as_ref())?;
    rec.migrated = true;
    // durable before the meta page: a crash after it must not let the next open remove them
    write_keep(dir, &unused, opts)?;
    pager.blank()?;
    pager.begin();
    // what 0.2.3 cannot hold (0.2.2 had no limits on ids and names): TooLarge, or with repair left
    // out and named (of a name that is too long its start)
    let mut left = Vec::new();
    let head = |s: &str| s.chars().take(40).collect::<String>();
    let r = (|| {
        let mut cat = Vec::new();
        for (coll, recs) in data {
            if coll.len() > MAX_NAME {
                if !opts.repair {
                    return Err(StoreError::TooLarge);
                }
                left.push(format!("collection {:?}... ({} records): its name is over {} bytes", head(&coll), recs.len(), MAX_NAME));
                continue;
            }
            let mut ch: Vec<Change> = Vec::with_capacity(recs.len());
            for (id, v) in recs {
                if id.len() > MAX_ID {
                    if !opts.repair {
                        return Err(StoreError::TooLarge);
                    }
                    left.push(format!("{}...: its id is over {} bytes", named(&coll, &head(&id)), MAX_ID));
                    continue;
                }
                let t = match json::stringify_with_limits(&v, record_limits()) {
                    Ok(t) => t,
                    Err(_) if opts.repair => {
                        left.push(format!("{} is over the limits of a record (16 MiB of JSON, 1 000 000 values, 200 000 in one array or object)", named(&coll, &id)));
                        continue;
                    }
                    Err(_) => return Err(StoreError::TooLarge),
                };
                ch.push((id.into_bytes(), Some(t.into_bytes())));
            }
            let count = ch.len() as u64;
            let root = btree::apply(pager, None, &ch)?;
            if count > 0 {
                cat.push((coll_key(&coll), Some(coll_value(root, count))));
            }
        }
        let catalog = btree::apply(pager, None, &cat)?;
        if !left.is_empty() {
            // the old files hold what is left out: named in legacy.keep before the meta page, so
            // they are kept as .bad
            keep_legacy(dir, opts)?;
        }
        pager.commit(seq, catalog)?;
        Ok(catalog)
    })();
    match r {
        Ok(catalog) => {
            if !left.is_empty() {
                let why = format!("converted without what 0.2.3 cannot hold: {}", left.join("; "));
                rec.repaired = Some(match rec.repaired.take() {
                    Some(before) => format!("{}; {}", before, why),
                    None => why,
                });
            }
            Ok((seq, catalog, rec))
        }
        Err(e) => {
            pager.abort();
            Err(e)
        }
    }
}

/// a name for a damaged file kept aside that no file in `names` (a listing of the folder, under
/// the store's lock) holds: <base>.bad, then <base>.bad.2, .3, ... -- nothing is overwritten (a
/// stat that fails would make a name that is taken look free, and a rename replaces its target)
fn bad_name(names: &[String], base: &str) -> String {
    // (without regard to case: on a file system that ignores it, DATA.BAD is data.bad)
    (1..)
        .map(|n: u32| if n == 1 { format!("{}.bad", base) } else { format!("{}.bad.{}", base, n) })
        .find(|b| !names.iter().any(|x| x.eq_ignore_ascii_case(b)))
        .unwrap_or_else(|| format!("{}.bad", base))
}

/// name the files of 0.2.2 the conversion's repair could not use in legacy.keep (none: no list),
/// durably
fn write_keep(dir: &str, unused: &[String], opts: &Options) -> StoreResult<()> {
    let path = join(dir, KEEP_FILE);
    if unused.is_empty() {
        if plat::fs::stat(&path).is_some() && !plat::delete(&path) {
            return Err(io("cannot remove", &path));
        }
    } else {
        let f = plat::File::open(&path, plat::FO_WRITE).ok_or_else(|| io("cannot create", &path))?;
        let text = unused.join("\n");
        if f.write_at(0, text.as_bytes()) != Some(text.len()) || (opts.durable && !f.sync()) {
            return Err(io("cannot write", &path));
        }
    }
    if opts.durable && !plat::fs::sync_dir(dir) {
        return Err(io("cannot sync", dir));
    }
    Ok(())
}

/// name every file of 0.2.2 in the folder in legacy.keep, beside the names there, durably: kept as
/// .bad by the next settle_legacy.  Added at the end of the list, so a crash meanwhile loses no
/// name it held; what cannot be listed or read is an error, never an empty list
fn keep_legacy(dir: &str, opts: &Options) -> StoreResult<()> {
    let names: Vec<String> = plat::fs::read_dir(dir).ok_or_else(|| io("cannot list", dir))?.into_iter().map(|e| e.name).collect();
    let path = join(dir, KEEP_FILE);
    let list = if names.iter().any(|n| n == KEEP_FILE) { plat::read_file(&path).ok_or_else(|| io("cannot read", &path))? } else { Vec::new() };
    let held = String::from_utf8_lossy(&list).into_owned();
    let mut all = list;
    for n in names.iter().filter(|n| legacy::is_legacy(n) && !held.lines().any(|h| h == n.as_str())) {
        all.push(b'\n');
        all.extend_from_slice(n.as_bytes());
    }
    // the whole list, also one that names them all already: an open without durable may have
    // written it, or one whose sync failed -- then it can be read here and not be on the disk, and
    // a sync alone need not write it again
    if !all.is_empty() {
        let f = plat::File::open(&path, plat::FO_RW).ok_or_else(|| io("cannot open", &path))?;
        if f.write_at(0, &all) != Some(all.len()) || (opts.durable && !f.sync()) {
            return Err(io("cannot write", &path));
        }
    }
    if opts.durable && !plat::fs::sync_dir(dir) {
        return Err(io("cannot sync", dir));
    }
    Ok(())
}

/// the files of 0.2.2 once their conversion is durable and the store opened: those legacy.keep
/// names go aside as <name>.bad, the rest are removed, legacy.keep last -- each step after the
/// folder is synced (else a crash could leave neither the old file nor the new).  What fails is
/// done again at the next open -> the names kept, or why it stopped
fn settle_legacy(dir: &str, opts: &Options) -> Result<Vec<String>, String> {
    let synced = |what: &str| if !opts.durable || plat::fs::sync_dir(dir) { Ok(()) } else { Err(format!("the folder {} cannot be synced, so the files of 0.2.2 {} at the next open", dir, what)) };
    synced("are removed")?;
    let path = join(dir, KEEP_FILE);
    let mut kept = Vec::new();
    // what is there, from a listing: a stat that fails says nothing, and a file to keep taken
    // for gone would be removed below
    let names: Vec<String> = plat::fs::read_dir(dir).ok_or_else(|| format!("{} cannot be listed: the files of 0.2.2 stay until the next open", dir))?.into_iter().map(|e| e.name).collect();
    let there = |n: &str| names.iter().any(|x| x == n);
    if there(KEEP_FILE) {
        let list = plat::read_file(&path).ok_or_else(|| format!("{} cannot be read: the files of 0.2.2 stay until the next open", KEEP_FILE))?;
        // (only names of 0.2.2: nothing else in the folder is moved)
        for name in String::from_utf8_lossy(&list).lines().filter(|n| legacy::is_legacy(n)) {
            let from = join(dir, name);
            if !there(name) {
                // kept by an open before
                continue;
            }
            let bad = bad_name(&names, name);
            if !plat::rename(&from, &join(dir, &bad)) {
                return Err(format!("{} could not be renamed to {}: the files of 0.2.2 stay until the next open", name, bad));
            }
            kept.push(bad);
        }
        synced("are kept and removed")?;
    }
    if !legacy::remove(dir, opts.durable) {
        return Err(String::from("some files of 0.2.2 could not be removed: tried again at the next open"));
    }
    if there(KEEP_FILE) && !plat::delete(&path) {
        return Err(format!("{} could not be removed", KEEP_FILE));
    }
    Ok(kept)
}

/// go through a collection in chunks: next(from) reads the records from `from` on (and whether
/// more may follow)
fn scan_with(from: Bound<&str>, mut f: impl FnMut(&str, &Value) -> bool, mut next: impl FnMut(Bound<&str>) -> StoreResult<(Vec<(String, Value)>, bool)>) -> StoreResult<()> {
    let (mut part, mut more) = next(from)?;
    loop {
        for (id, v) in &part {
            if !f(id, v) {
                return Ok(());
            }
        }
        let Some((last, _)) = part.pop() else { return Ok(()) };
        if !more {
            return Ok(());
        }
        // (gone before the next one is read: one part is held at a time)
        drop(part);
        (part, more) = next(Bound::Excluded(&last))?;
    }
}

/// a view of the store inside a transaction (Store::write): the records as they are before it
pub struct View<'a> {
    st: RefCell<&'a mut State>,
}

impl View<'_> {
    pub fn get(&self, coll: &str, id: &str) -> StoreResult<Option<Value>> {
        self.st.borrow_mut().get(coll, id)
    }

    pub fn contains(&self, coll: &str, id: &str) -> StoreResult<bool> {
        self.st.borrow_mut().has(coll, id)
    }

    pub fn count(&self, coll: &str) -> usize {
        self.st.borrow().count(coll)
    }

    /// the ids of a collection, in order
    pub fn ids(&self, coll: &str) -> StoreResult<Vec<String>> {
        self.st.borrow_mut().ids(coll)
    }

    /// every record of a collection, ordered by id
    pub fn list(&self, coll: &str) -> StoreResult<Vec<(String, Value)>> {
        let mut out = Vec::new();
        self.scan(coll, Bound::Unbounded, |id, v| {
            out.push((String::from(id), v.clone()));
            true
        })?;
        Ok(out)
    }

    /// the records of a collection from `from` on, ordered by id; f(id, value) -> go on (it may
    /// read through the view too)
    pub fn scan(&self, coll: &str, from: Bound<&str>, f: impl FnMut(&str, &Value) -> bool) -> StoreResult<()> {
        scan_with(from, f, |from| self.st.borrow_mut().scan_chunk(coll, from))
    }

    pub fn find(&self, coll: &str, index: &str, key: &Key) -> StoreResult<Vec<(String, Value)>> {
        self.st.borrow_mut().range(coll, index, (Bound::Included(key), Bound::Included(key)), Order::Asc, usize::MAX)
    }

    pub fn find_one(&self, coll: &str, index: &str, key: &Key) -> StoreResult<Option<(String, Value)>> {
        Ok(self.st.borrow_mut().range(coll, index, (Bound::Included(key), Bound::Included(key)), Order::Asc, 1)?.pop())
    }

    pub fn range(&self, coll: &str, index: &str, keys: impl RangeBounds<Key>, order: Order, limit: usize) -> StoreResult<Vec<(String, Value)>> {
        self.st.borrow_mut().range(coll, index, (keys.start_bound(), keys.end_bound()), order, limit)
    }

    pub fn count_key(&self, coll: &str, index: &str, key: &Key) -> StoreResult<usize> {
        self.st.borrow_mut().count_key(coll, index, key)
    }
}

/// the store (share it between threads by reference or Arc)
pub struct Store {
    dir: String,
    opts: Options,
    st: Mutex<State>,
    _lock: plat::FileLock,
    recovery: Recovery,
}

impl Store {
    pub fn open(dir: &str) -> StoreResult<Store> {
        Store::open_with(dir, Options::default())
    }

    pub fn open_with(dir: &str, opts: Options) -> StoreResult<Store> {
        Store::open_keyed(dir, opts, None)
    }

    /// open an encrypted store (a new one in an empty or missing folder) with its 32-byte key,
    /// for example one kept in the system's secret store (plat::secret::secret_get).  A store
    /// in the clear, or one sealed with another key, is StoreError::Key
    pub fn open_encrypted(dir: &str, opts: Options, key: &[u8; 32]) -> StoreResult<Store> {
        Store::open_keyed(dir, opts, Some(Keys::derive(key)))
    }

    fn open_keyed(dir: &str, opts: Options, keys: Option<Keys>) -> StoreResult<Store> {
        if !plat::fs::mkdir_private(dir) {
            return Err(io("cannot create", dir));
        }
        let lock = plat::FileLock::acquire(&join(dir, "LOCK")).ok_or(StoreError::Locked)?;
        let names: Vec<String> = plat::fs::read_dir(dir).ok_or_else(|| io("cannot list", dir))?.into_iter().map(|e| e.name).collect();
        let (data_path, wal_path) = (join(dir, DATA_FILE), join(dir, WAL_FILE));
        if names.iter().any(|n| n == NEW_FILE) {
            let new_path = join(dir, NEW_FILE);
            if names.iter().any(|n| n == DATA_FILE) {
                // a vacuum or rekey that did not finish: data.jfs is whole
                plat::delete(&new_path);
            } else {
                // its rename did not finish where a rename deletes the target first (Android's
                // documents): data.new was whole (synced and closed) before data.jfs went
                if !plat::rename(&new_path, &data_path) {
                    return Err(io("cannot rename", &new_path));
                }
                if opts.durable {
                    plat::fs::sync_dir(dir);
                }
            }
        }
        let legacy = names.iter().any(|n| legacy::is_legacy(n));
        let had_wal = names.iter().any(|n| n == WAL_FILE);
        let wal_bytes = if had_wal { plat::read_file(&wal_path).ok_or_else(|| io("cannot read", &wal_path))? } else { Vec::new() };
        let (mut pager, found) = Pager::open(&data_path, keys, opts.cache_bytes, opts.durable)?;
        let mut rec = Recovery::default();
        let mut claim = Claim::None;
        // the newest meta page found (a first open cut off after one slot copies it), and files
        // of 0.2.2 to remove once the converted store opened
        let mut found_meta: Option<Meta> = None;
        let mut clean_legacy = false;
        // a store that starts again from the log has lost what it was converted from: files of 0.2.2
        // still here hold it, and are named in legacy.keep before anything is published, so that
        // this open keeps them as .bad and none after it takes them for converted
        let keep_sources = |clean: &mut bool| -> StoreResult<()> {
            if legacy {
                keep_legacy(dir, &opts)?;
                *clean = true;
            }
            Ok(())
        };
        // the first frame must follow the meta page's seq, unless the store starts again from
        // the log (after a checkpoint that is any seq)
        let mut strict = true;
        let (seq, catalog) = match found {
            Found::Meta(m, c) => {
                claim = c;
                found_meta = Some(m);
                // converted, and a crash took the removal of the old files (removed below, once
                // the store opened)
                clean_legacy = legacy;
                if let Some(why) = pager.load(&m, opts.repair)? {
                    rec.repaired = Some(why);
                }
                (m.seq, m.catalog)
            }
            // a conversion cut off before its meta page: done again.  Not beside wal.log: that
            // comes after the converted store's first open, so old files that could not be
            // removed are not imported again over a newer store
            _ if legacy && !had_wal => {
                let (seq, catalog, r) = migrate(dir, &mut pager, &opts)?;
                rec = r;
                // the old files go once this open succeeded (below)
                clean_legacy = true;
                (seq, catalog)
            }
            // the first meta page torn while a new store was made: no more than the two slots,
            // nothing that claims more than generation 1, and no wal.log yet -- an open makes
            // wal.log only after the first meta page is durable, and it stays (emptied, never
            // removed), so a folder that has one held a store
            Found::Damaged(size, claim) if size <= 2 * PAGE as u64 && !had_wal && claim.is_none_or(|g| g <= 1) => {
                pager.create()?;
                if opts.durable {
                    plat::fs::sync_dir(dir);
                }
                (0, None)
            }
            Found::Damaged(size, claim) => {
                if !opts.repair {
                    return Err(StoreError::Corrupt(format!("{} has no valid meta page (open with repair to start again from the log)", DATA_FILE)));
                }
                // no meta page checks the key: the log must take it before anything changes
                if let Some(why) = wal::key_check(&wal_bytes, pager.keys.as_ref()) {
                    return Err(StoreError::Key(why));
                }
                keep_sources(&mut clean_legacy)?;
                // wal.log first: a repair cut off below leaves a blank page file beside it, which
                // the next open refuses instead of taking it for a new store
                if !had_wal {
                    plat::File::open(&wal_path, plat::FO_RW).ok_or_else(|| io("cannot create", &wal_path))?;
                    if opts.durable {
                        plat::fs::sync_dir(dir);
                    }
                }
                if claim.is_some() || size > 2 * PAGE as u64 {
                    // the old file stays beside, under a name nothing else holds (an earlier
                    // repair's data.bad stays as it is): its pages may hold more than the log
                    // (a listing now: the one at the start of the open holds no file made since)
                    let now: Vec<String> = plat::fs::read_dir(dir).ok_or_else(|| io("cannot list", dir))?.into_iter().map(|e| e.name).collect();
                    let bad = bad_name(&now, "data");
                    pager.close();
                    let moved = plat::rename(&data_path, &join(dir, &bad));
                    pager.reopen(&data_path)?;
                    if !moved {
                        return Err(io("cannot rename", &data_path));
                    }
                    rec.repaired = Some(format!("{} had no valid meta page: it is kept as {}, the store starts again from the log", DATA_FILE, bad));
                } else {
                    // two empty slots and nothing behind them: nothing to keep
                    rec.repaired = Some(format!("{} had no meta page: the store starts again from the log", DATA_FILE));
                }
                // no meta page until the replayed records are durable (settle below): a repair
                // cut off is done again from the same log
                pager.blank()?;
                if opts.durable {
                    plat::fs::sync_dir(dir);
                }
                strict = false;
                (0, None)
            }
            Found::New if had_wal => {
                // the page file is written before wal.log is made: empty beside one, it was lost
                // (after a checkpoint the log is not the whole store)
                if !opts.repair {
                    return Err(StoreError::Corrupt(format!("{} is empty but {} is there (open with repair to start again from the log)", DATA_FILE, WAL_FILE)));
                }
                if let Some(why) = wal::key_check(&wal_bytes, pager.keys.as_ref()) {
                    return Err(StoreError::Key(why));
                }
                keep_sources(&mut clean_legacy)?;
                rec.repaired = Some(format!("{} was empty: the store starts again from the log", DATA_FILE));
                pager.blank()?;
                if opts.durable {
                    plat::fs::sync_dir(dir);
                }
                strict = false;
                (0, None)
            }
            _ => {
                // new, or a crash while it was created (no commit can have followed)
                pager.create()?;
                if opts.durable {
                    plat::fs::sync_dir(dir);
                }
                (0, None)
            }
        };
        // (with repair: the entries that can be read; the tolerant rewrite below keeps those)
        let mut cat_lost = Vec::new();
        let colls = load_catalog(&mut pager, catalog, opts.repair.then_some(&mut cat_lost))?;
        // the frames after the meta page's seq: this pass checks the log and notes their seqs
        // only -- they are replayed from the same bytes below, one at a time, so no copy of the
        // log's payloads is held beside it
        let mut last = seq;
        let (mut first_payload, mut frames_n) = (None::<u64>, 0u64);
        let keys = pager.keys.clone();
        let (checked, first_free) = (found_meta.is_some(), !strict || claim != Claim::None);
        // (after a suspect newer meta page the first frame may start late: looked at below)
        let scan = wal::frames(&wal_bytes, seq, keys.as_ref(), checked, true, first_free, &mut last, &mut |s, _| {
            first_payload.get_or_insert(s);
            frames_n += 1;
        }, &|p| legacy::parse_ops(p).is_some());
        // frames the meta page covers already, at the start of what stays of the log: its
        // emptying after that meta page was cut off (see below)
        let kept = match &scan {
            Scan::Torn(at) | Scan::Damaged(at, _) => *at as usize,
            _ => wal_bytes.len(),
        };
        let first_frame = wal::first_seq(&wal_bytes[..kept.min(wal_bytes.len())]);
        match scan {
            Scan::Clean => {}
            Scan::Key(why) => return Err(StoreError::Key(why)),
            Scan::Torn(at) => {
                wal::cut(&wal_path, at, opts.durable)?;
                rec.truncated_bytes = wal_bytes.len() as u64 - at;
            }
            Scan::Damaged(at, why) if opts.repair => {
                wal::cut(&wal_path, at, opts.durable)?;
                rec.repaired = Some(format!("{} cut at {} ({})", WAL_FILE, at, why));
            }
            Scan::Damaged(_, why) => return Err(StoreError::Corrupt(format!("{}: {}", WAL_FILE, why))),
        }
        // a newer meta page that does not check out: a crash while it was written leaves the log
        // that goes on from the one before; without such a log the newer one held more (an older
        // meta page would be a silent rollback)
        // (without wal.log the first meta page of the store was cut off: nothing was committed)
        // a suspect newer meta page and the log starting after a gap: that meta page was durable
        // (the log was emptied on it) and frames were written on it, checked against its
        // catalog (a dropped unique index, say) -- the one before lacks what it changed, so
        // repair rebuilds the indexes from the records below
        let lost_catalog = claim != Claim::None && first_payload.is_some_and(|s| s > seq + 1);
        if lost_catalog && !opts.repair {
            return Err(StoreError::Corrupt(format!("the newest meta page of {} is damaged and the log was written on it (open with repair to use the one before and build the indexes anew)", DATA_FILE)));
        }
        let suspect = claim != Claim::None;
        // two valid meta pages of one generation that differ: with the same seq no log decides
        // between them, and without wal.log neither may be taken for a first open cut off
        if let Claim::Conflict(tie) = claim {
            if (tie || !had_wal) && !opts.repair {
                return Err(StoreError::Corrupt(format!("the two meta pages of {} are different pages of one generation (open with repair to take one)", DATA_FILE)));
            }
        }
        if suspect && frames_n == 0 && had_wal {
            if !opts.repair {
                return Err(StoreError::Corrupt(format!("the newest meta page of {} is damaged (open with repair to use the one before)", DATA_FILE)));
            }
            rec.repaired = Some(format!("the newest meta page of {} was damaged: the one before is used", DATA_FILE));
        }
        // a first open cut off after one slot (no wal.log yet): the other slot gets the same meta
        // page before anything is written -- only a first meta page (generation 1: a new store's,
        // or a conversion's first commit); a later one beside a damaged slot without wal.log may
        // have a newer one lost there
        if claim == Claim::Newer && !had_wal {
            if let Some(m) = &found_meta {
                if m.generation == 1 {
                    pager.copy_meta(m)?;
                } else if !opts.repair {
                    return Err(StoreError::Corrupt(format!("the newest meta page of {} is damaged and wal.log is gone (open with repair to use the one before)", DATA_FILE)));
                } else {
                    rec.repaired = Some(format!("the newest meta page of {} was damaged and wal.log gone: the one before is used", DATA_FILE));
                }
            }
        }
        let wal = plat::File::open(&wal_path, plat::FO_RW).ok_or_else(|| io("cannot open", &wal_path))?;
        // (a length that cannot be read is no empty log: the next frame would go over it)
        let wal_len = wal.size().ok_or_else(|| io("cannot read the size of", &wal_path))?;
        // the folder synced before anything is written: a rename an earlier run could not make
        // durable (rekey, vacuum) is durable now, or the store takes no writes
        let failed = (opts.durable && !plat::fs::sync_dir(dir)).then(|| format!("the folder {} cannot be synced, so its files may not be durable", dir));
        let mut st = State { pager, catalog, colls, seq, meta_seq: seq, wal, wal_path, wal_len, drops: Vec::new(), damage: None, failed, durable: opts.durable, idx_over: 0 };
        rec.snapshot_seq = seq;
        // (the changes in memory stay under the threshold during the replay too: a log written
        // with a larger one, or frames with many index entries, is written into the page file
        // as it goes)
        // files of 0.2.2 an earlier open converted but did not remove may hold the only good copy of a
        // record whose page is damaged since, or about to be written over: they go at the end of
        // this open only if all of it reads whole (a repair keeps them where it does not)
        let mut settle = clean_legacy || names.iter().any(|n| n == KEEP_FILE);
        if opts.repair || (clean_legacy && !rec.migrated) {
            // what is damaged is known before the replay may write a checkpoint into the file: a
            // free list that holds pages in use, say, would have it write over them
            let mut f = Faults::default();
            st.verify(&mut f);
            st.pager.check_free(&mut f);
            match f.io {
                Some(e) if opts.repair => return Err(e),
                // (an open without repair reads the trees for those files alone)
                io => settle &= io.is_none(),
            }
            if let Some(first) = f.lost.first() {
                st.damage = Some(first.clone());
            }
            cat_lost.extend(f.lost);
        }
        let mut replayed = 0u64;
        let mut failure: Option<StoreError> = None;
        let unsettled_catalog = (lost_catalog || matches!(claim, Claim::Conflict(true))).then_some(());
        let mut last = seq;
        // (the frames the pass above took: the log up to where it was cut, read again)
        let _ = wal::frames(&wal_bytes[..kept.min(wal_bytes.len())], seq, keys.as_ref(), checked, true, first_free, &mut last, &mut |s, p| {
            if failure.is_some() {
                return;
            }
            // (index keys only where they count: in a repair over a catalog in doubt, or with
            // damage known, the tolerant rewrite builds the indexes anew from the records)
            let with_indexes = !opts.repair || (unsettled_catalog.is_none() && st.damage.is_none());
            match st.plan_with(legacy::parse_ops(&p).unwrap_or_default(), false, opts.repair, with_indexes) {
                Ok(recs) => {
                    st.apply(recs);
                    st.seq = s;
                    rec.frames_replayed += 1;
                    replayed += p.len() as u64;
                    // (also in a repair, while no damage is known -- with damage the trees cannot
                    // take a checkpoint, and the changes wait for the tolerant rewrite; and not
                    // over a catalog in doubt -- a tie of two meta pages, or one lost: the log may
                    // have been written against the other one, and its indexes are built anew)
                    if unsettled_catalog.is_none() && st.failed.is_none() && st.damage.is_none() && (replayed > opts.snapshot_bytes || st.idx_over as u64 > opts.snapshot_bytes) {
                        match st.write_checkpoint() {
                            Ok(()) => {}
                            // damage it met (in a repair): noted by write_checkpoint, the changes
                            // stay in memory for the tolerant rewrite
                            Err(StoreError::Corrupt(_)) if opts.repair => {}
                            // one that fails else ends the open (the log is intact: the next one
                            // tries again) instead of letting the changes grow past the threshold
                            Err(e) => failure = Some(e),
                        }
                        replayed = 0;
                    }
                }
                Err(e) => failure = Some(e),
            }
        }, &|p| legacy::parse_ops(p).is_some());
        if let Some(e) = failure {
            return Err(e);
        }
        if opts.repair {
            // the meta slots: a damaged one is written over by the meta page of settle below
            let mut slots = Faults::default();
            st.pager.check_meta(&mut slots);
            let mut faults = Faults::default();
            st.verify(&mut faults);
            if let Some(e) = slots.io.or(faults.io) {
                // a read that failed is no damage to cut away
                return Err(e);
            }
            if !slots.lost.is_empty() && rec.repaired.is_none() {
                rec.repaired = Some(slots.lost.join("; "));
            }
            let mut found = faults.lost;
            // what the catalog and the replay could not read (verify finds most of it again)
            for d in cat_lost.into_iter().chain(st.damage.take()) {
                if !found.contains(&d) {
                    found.push(d);
                }
            }
            if let Claim::Conflict(true) = claim {
                // two meta pages of one generation and seq: the log may have been written against
                // the other one's catalog (one without a unique index, say) -- the indexes are
                // built anew from the records
                found.push(format!("two different meta pages of one generation and seq in {}: the one in the lower slot is used, the indexes are built anew", DATA_FILE));
            }
            if lost_catalog {
                // the tolerant rewrite builds every index anew from the records (a unique one the
                // log does not fit is left out and named)
                found.push(format!("the newest meta page of {} was damaged after the log was written on it: the one before is used, the indexes are built anew", DATA_FILE));
            }
            if !found.is_empty() {
                // the rewrite may leave records out that files of 0.2.2 still here hold (a conversion
                // cut off before it removed them): named in legacy.keep before it publishes
                // anything, so neither this open nor one after a crash removes them
                if clean_legacy {
                    keep_legacy(dir, &opts)?;
                }
                let keys = st.pager.keys.clone();
                let lost = rewrite(&mut st, dir, &opts, keys, true)?;
                let mut why = found.join("; ");
                if !lost.is_empty() {
                    why.push_str(&format!("; left out: {}", lost.join("; ")));
                }
                rec.repaired = Some(why);
            } else if rec.repaired.is_some() && !rec.migrated {
                // what the repair settled on is made durable: a meta page with the seq of the
                // log replayed (a store started again from the log), over a damaged slot (a
                // store just converted has fresh ones)
                st.settle()?;
            }
        }
        // (against the meta page the open ends with: the replay may have written newer ones)
        let stale = first_frame.is_some_and(|f| f <= st.meta_seq);
        if stale && st.wal_len > 0 && st.failed.is_none() {
            // the log still holds frames the meta page covers (its emptying was cut off): a frame
            // written behind them would follow them without a gap, and with the meta page lost
            // later the open would replay it against the catalog before (a unique index dropped,
            // say) -- so the log is emptied first, durably, and a later loss of the meta page
            // shows as a gap.  With frames after them too, a checkpoint takes those first
            let r = st.checkpoint();
            if let Err(e) = r {
                st.failed.get_or_insert_with(|| format!("{} holds frames of the last checkpoint and could not be emptied: {}", WAL_FILE, e));
            }
        }
        if st.failed.is_none() && st.damage.is_none() && st.wal_len > 0 && st.over_threshold(opts.snapshot_bytes) {
            // a log replayed past the threshold (written with a larger one, or its index
            // entries): the changes in memory go into the page file now (tried again by the
            // next commit if it fails)
            let _ = st.checkpoint();
        }
        if settle && st.damage.is_none() {
            // a converted store that opened: the files of 0.2.2 go now (a crash or a failure left
            // them behind, or the conversion was this open's), those its repair could not use
            // are kept as .bad
            let note = match settle_legacy(dir, &opts) {
                Ok(kept) if !kept.is_empty() => Some(format!("files of 0.2.2 whose records the store may not hold whole are kept as {}", kept.join(", "))),
                Ok(_) => None,
                Err(why) => rec.migrated.then_some(why),
            };
            if let Some(n) = note {
                rec.repaired = Some(match rec.repaired.take() {
                    Some(before) => format!("{}; {}", before, n),
                    None => n,
                });
            }
        }
        Ok(Store { dir: String::from(dir), opts, st: Mutex::new(st), _lock: lock, recovery: rec })
    }

    /// whether the store is encrypted
    pub fn encrypted(&self) -> bool {
        self.st.lock().pager.keys.is_some()
    }

    /// what open() found and repaired
    pub fn recovery(&self) -> &Recovery {
        &self.recovery
    }

    /// the damage a read found since this open (None: none); this Store refuses commits from
    /// then on.  It is not stored: an open without repair starts with none known again, and a
    /// commit that reads no damaged page goes through.  An I/O error of a read is no damage:
    /// the readers that return a Result return it, get and contains give None and false, list,
    /// filter and ids what they read before it
    pub fn damage(&self) -> Option<String> {
        self.st.lock().damage.clone()
    }

    /// the sequence number of the last transaction (add_index and drop_index take one too)
    pub fn seq(&self) -> u64 {
        self.st.lock().seq
    }

    /// the page file: its pages (of 4 KiB) and how many of them are free
    pub fn pages(&self) -> (u64, u64) {
        self.st.lock().pager.stats()
    }

    /// one record (None also for one on a damaged page: see damage())
    pub fn get(&self, coll: &str, id: &str) -> Option<Value> {
        self.st.lock().get(coll, id).unwrap_or(None)
    }

    pub fn contains(&self, coll: &str, id: &str) -> bool {
        self.st.lock().has(coll, id).unwrap_or(false)
    }

    /// every record of a collection, ordered by id (in memory at once: scan goes through them)
    pub fn list(&self, coll: &str) -> Vec<(String, Value)> {
        self.filter(coll, |_, _| true)
    }

    /// the records for which `f` holds
    pub fn filter(&self, coll: &str, mut f: impl FnMut(&str, &Value) -> bool) -> Vec<(String, Value)> {
        let mut out = Vec::new();
        let mut bad = None;
        let mut st = self.st.lock();
        st.lenient(coll, true, &mut |id, t| {
            match parse(t) {
                Ok(v) if f(id, &v) => out.push((String::from(id), v)),
                Ok(_) => {}
                Err(e) => {
                    bad.get_or_insert(e.to_string());
                }
            }
            true
        });
        if let Some(b) = bad {
            st.damage.get_or_insert(b);
        }
        out
    }

    pub fn ids(&self, coll: &str) -> Vec<String> {
        let mut out = Vec::new();
        self.st.lock().lenient(coll, false, &mut |id, _| {
            out.push(String::from(id));
            true
        });
        out
    }

    pub fn count(&self, coll: &str) -> usize {
        self.st.lock().count(coll)
    }

    /// the records of a collection from `from` on, ordered by id, without holding them all;
    /// f(id, value) -> go on.  It reads a few hundred at a time and calls f
    /// without the lock in between (f may use the store; a record a commit adds or changes
    /// meanwhile may or may not be seen, each comes at most once).  Unlike list and filter it
    /// does not leave out a damaged page: it stops with Corrupt there; f saw the records of the
    /// chunks before, not those of the chunk that holds the page.  A chunk ends after the record
    /// that passes 4 MiB of JSON (ids and the JSON text): up to 4 MiB and that last record (of up
    /// to 16 MiB) at once -- as text.  In memory the values take more than their JSON (an array of
    /// many nulls, say, takes several times its text)
    pub fn scan(&self, coll: &str, from: Bound<&str>, f: impl FnMut(&str, &Value) -> bool) -> StoreResult<()> {
        scan_with(from, f, |from| self.st.lock().scan_chunk(coll, from))
    }

    /// run a transaction: the changes `f` records become durable (synced, unless
    /// Options::durable is off) and visible together (f sees the records as they are before it;
    /// nothing is written when it returns Err or records nothing)
    pub fn write<E: From<StoreError>>(&self, f: impl FnOnce(&View<'_>, &mut Tx) -> Result<(), E>) -> Result<u64, E> {
        let mut st = self.st.lock();
        let mut tx = Tx { ops: Vec::new() };
        {
            let view = View { st: RefCell::new(&mut *st) };
            f(&view, &mut tx)?;
        }
        if tx.ops.is_empty() {
            return Ok(st.seq);
        }
        self.commit(&mut st, tx).map_err(E::from)
    }

    /// put one record
    pub fn put(&self, coll: &str, id: &str, v: Value) -> StoreResult<u64> {
        self.write(|_, tx| {
            tx.put(coll, id, v);
            Ok::<(), StoreError>(())
        })
    }

    /// delete one record
    pub fn delete(&self, coll: &str, id: &str) -> StoreResult<u64> {
        self.write(|_, tx| {
            tx.delete(coll, id);
            Ok::<(), StoreError>(())
        })
    }

    /// change one record in place (None: it does not exist)
    pub fn update(&self, coll: &str, id: &str, f: impl FnOnce(&mut Value)) -> StoreResult<Option<Value>> {
        let mut out = None;
        self.write(|view, tx| {
            if let Some(mut v) = view.get(coll, id)? {
                f(&mut v);
                out = Some(v.clone());
                tx.put(coll, id, v);
            }
            Ok::<(), StoreError>(())
        })?;
        Ok(out)
    }

    fn commit(&self, st: &mut State, tx: Tx) -> StoreResult<u64> {
        st.ready()?;
        if st.over_threshold(self.opts.snapshot_bytes) {
            // the checkpoint after an earlier commit failed: the changes in memory grow with
            // the log, so it is tried again before the log grows (and refuses this one if it
            // fails again; the ones before stay in the log)
            st.checkpoint()?;
        }
        let ops = tx
            .ops
            .into_iter()
            .map(|o| match o {
                Op::Put(c, i, v) => (c, i, Some(v)),
                Op::Del(c, i) => (c, i, None),
            })
            .collect();
        // the limits and the unique indexes, before anything is written
        let recs = st.plan(ops, true, false);
        let recs = st.note(recs)?;
        let plain = payload(&recs)?;
        let seq = st.seq + 1;
        let (magic, body) = match &st.pager.keys {
            Some(k) => (WAL_SEALED, k.seal_frame(seq, &plain)),
            None => (WAL_MAGIC, plain),
        };
        if body.len() > MAX_FRAME {
            return Err(StoreError::TooLarge);
        }
        st.append(magic, seq, &body)?;
        st.apply(recs);
        if st.over_threshold(self.opts.snapshot_bytes) {
            // the transaction is durable already; a failed checkpoint is tried again next time
            let _ = st.checkpoint();
        }
        Ok(seq)
    }

    /// write a checkpoint now: the changes into the page file, the log emptied
    pub fn compact(&self) -> StoreResult<()> {
        let mut st = self.st.lock();
        st.ready()?;
        st.checkpoint()
    }

    /// write the page file anew without its free pages (data.new, then renamed onto data.jfs:
    /// a crash in between leaves the old one; where a rename deletes the target first --
    /// Android's documents -- only data.new, whole, which the next open takes)
    pub fn vacuum(&self) -> StoreResult<()> {
        let mut st = self.st.lock();
        st.ready()?;
        let keys = st.pager.keys.clone();
        let r = rewrite(&mut st, &self.dir, &self.opts, keys, false).map(|_| ());
        st.note(r)
    }

    /// read the pages of the current trees from the disk (not from the cache) and check them,
    /// both meta slots (the active one holds the meta page the store runs on, the other no newer
    /// one), the stored free list, the order of every tree, the counts, that every record is JSON, and every index entry
    /// against the records (each names a record whose keys hold it; the keys an Index::field holds
    /// are computed again from the records, what an Index::by should hold only its function knows),
    /// and that no page is used twice or free and in use -> Corrupt
    /// with what is wrong (then also damage()); Io when a read failed and nothing was found
    /// damaged.  Pages only the
    /// checkpoint before still holds (for a repair) are not read
    pub fn check(&self) -> StoreResult<()> {
        let mut st = self.st.lock();
        st.pager.drop_cache();
        let mut f = Faults::default();
        st.pager.check_meta(&mut f);
        st.verify(&mut f);
        // (after the trees: it compares the free pages with the ones they use)
        st.pager.check_free(&mut f);
        match (f.lost.first(), f.io) {
            (Some(first), _) => {
                st.damage.get_or_insert_with(|| first.clone());
                Err(StoreError::Corrupt(f.lost.join("; ")))
            }
            // a read that failed says nothing about the pages (and refuses no commit)
            (None, Some(e)) => Err(e),
            (None, None) => Ok(()),
        }
    }

    /// encrypt the store with `key`, change its key, or (None) keep it in the clear again: the
    /// page file written anew under the new key (data.new, renamed onto data.jfs), the log
    /// emptied.  A crash before the rename leaves the store under the old key, one after it under
    /// the new key; where a rename deletes the target first (Android's documents), a crash
    /// between the two leaves data.new, which the next open takes: under the new key.  Keep both
    /// keys until the rename is durable: rekey returned Ok with Options::durable on, or, after a
    /// crash or an error, an open with the new key and durable on gave a Store whose writable() is
    /// Ok (the open syncs the folder; where it cannot it still opens, but takes no writes).  Until
    /// then a power cut can bring the old file back, under the old key; with durable off nothing
    /// syncs the rename, and only the system writing the folder ends that.  Nor can it be synced in a
    /// folder that is none of the operating system (a mount, as Android's content://): there neither
    /// Ok says that the rename is durable, and the old key is to be kept.  Files a repair kept
    /// (data.bad, <name>.bad) are not rewritten: they stay under the key they were written with, or in
    /// the clear, so keep that key as long as they may be needed.  The old file is replaced, not
    /// wiped: on an SSD nothing promises its blocks are gone
    pub fn rekey(&self, key: Option<&[u8; 32]>) -> StoreResult<()> {
        let mut st = self.st.lock();
        st.ready()?;
        let r = rewrite(&mut st, &self.dir, &self.opts, key.map(Keys::derive), false).map(|_| ());
        st.note(r)
    }

    // ------------------------------------------------------------------ indexes

    /// index the records of a collection.  The index is stored and every commit keeps it up to
    /// date; an Index::field is there after every open without add_index (again with the same
    /// definition: nothing to do), an Index::by is taken again by add_index with the same
    /// version -- until then it does nothing (a unique one refuses nothing: add it before the
    /// first write).  Another definition under the name is built before it replaces the old
    /// index (a Conflict keeps the old one -- unless it is an Index::by not added since the open
    /// whose collection changed, which the checkpoint before the build drops).  A unique index
    /// over records that share a key is refused (Conflict), and from then on every transaction
    /// that would make two share one
    pub fn add_index(&self, coll: &str, name: &str, def: Index) -> StoreResult<()> {
        if coll.len() > MAX_NAME || name.len() > MAX_NAME {
            return Err(StoreError::TooLarge);
        }
        let mut guard = self.st.lock();
        let st = &mut *guard;
        st.ready()?;
        if def.spec.text().len() > MAX_SPEC {
            return Err(StoreError::TooLarge);
        }
        let same = st.colls.get_mut(coll).and_then(|c| c.idx.get_mut(name)).map(|ix| (ix.spec == def.spec && ix.unique == def.unique, ix));
        let r = match same {
            Some((true, ix)) if ix.def.is_some() => {
                ix.def = Some(def);
                return Ok(());
            }
            Some((true, _)) => match st.attach(coll, name, def) {
                Ok(None) => {
                    // its changes count towards the threshold like a transaction's
                    if st.over_threshold(self.opts.snapshot_bytes) {
                        let _ = st.checkpoint();
                    }
                    Ok(())
                }
                Ok(Some(def)) => st.checkpoint().and_then(|_| st.build(coll, name, def)),
                Err(e) => Err(e),
            },
            // another definition: built anew in place of this one (which stays when the build
            // fails -- unless it is an Index::by not added since the open whose collection
            // changed: the checkpoint before the build drops it, as any checkpoint would)
            Some((false, _)) | None => st.checkpoint().and_then(|_| st.build(coll, name, def)),
        };
        // (damage the build or the check read stops the commits, as any read's)
        st.note(r)
    }

    /// remove an index -> whether there was one.  It is durable when this returns (a commit of
    /// its own, after a checkpoint; with Options::durable off only once the system wrote it): a
    /// crash cannot bring it back over transactions it would have refused
    pub fn drop_index(&self, coll: &str, name: &str) -> StoreResult<bool> {
        let mut st = self.st.lock();
        st.ready()?;
        let r = st.drop_index(coll, name);
        st.note(r)
    }

    /// whether this Store takes writes: Err after damage a read found or a write whose outcome
    /// on the disk is unknown -- a meta page, a log that could not be synced or cut back (both
    /// until the next open) -- as the next commit would say.  Ok is no proof of durability where
    /// nothing can be synced: with Options::durable off, and for the folder of a mount (content://)
    pub fn writable(&self) -> StoreResult<()> {
        self.st.lock().ready()
    }

    /// the names of a collection's indexes (an Index::by not added since the open is not there)
    pub fn index_names(&self, coll: &str) -> Vec<String> {
        self.st.lock().colls.get(coll).map(|c| c.idx.iter().filter(|(_, i)| i.def.is_some()).map(|(n, _)| n.clone()).collect()).unwrap_or_default()
    }

    /// the records that have `key` in the index, ordered by id
    pub fn find(&self, coll: &str, index: &str, key: &Key) -> StoreResult<Vec<(String, Value)>> {
        self.st.lock().range(coll, index, (Bound::Included(key), Bound::Included(key)), Order::Asc, usize::MAX)
    }

    /// the first record that has `key` (the one of a unique index)
    pub fn find_one(&self, coll: &str, index: &str, key: &Key) -> StoreResult<Option<(String, Value)>> {
        Ok(self.st.lock().range(coll, index, (Bound::Included(key), Bound::Included(key)), Order::Asc, 1)?.pop())
    }

    /// the records whose keys lie in `keys`, by key and then id (Desc: the other way round),
    /// at most `limit` (usize::MAX: all); a record with several keys in the range comes once
    /// for each
    pub fn range(&self, coll: &str, index: &str, keys: impl RangeBounds<Key>, order: Order, limit: usize) -> StoreResult<Vec<(String, Value)>> {
        self.st.lock().range(coll, index, (keys.start_bound(), keys.end_bound()), order, limit)
    }

    /// how many records have `key` in the index
    pub fn count_key(&self, coll: &str, index: &str, key: &Key) -> StoreResult<usize> {
        self.st.lock().count_key(coll, index, key)
    }
}

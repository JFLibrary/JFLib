// index -- secondary indexes of a collection: keys of a record (a field, or a function of the
// record) -> the ids that have them.  Each index is a tree of its own in the page file
// (btree.rs), changed by the checkpoints like the records, so it is there after an open and
// matches the records after every crash -- an Index::by only while add_index takes it again
// after each open before a checkpoint finds its collection changed: such a checkpoint drops it
// (below), and later opens find it gone (add_index after changes but before that checkpoint
// still takes it, with the changes; until then it checks nothing, so a unique one belongs
// before the first write); the changes since the last checkpoint stay in memory
// beside it (fwd, rev).  A unique index refuses a transaction that would give two records one
// key (StoreError::Conflict) before anything is written.
//
//   Key            Bool < Int < Str (by kind, then value); Key::of(&Value): strings, booleans
//                  and integral numbers (i64 and u64), nothing else
//   Index::field("owner.id") / Index::by(|id, v| keys).version("2") / .unique()
//   Store::add_index / drop_index / find / find_one / range (lib.rs)
//
// Entries of an index tree:
//   0x01 | enc(key) | id      -> empty      one per key of a record
//   0x02 | id                 -> enc(key)*  the keys of a record, to take them out again
// enc keeps the order of Key: 0x10 b | 0x20 i128 big-endian with the sign bit flipped |
// 0x30 the string with 0x00 written 0x00 0xFF, then 0x00 0x00.  No enc is the start of
// another, and an id (UTF-8) never holds 0xFF, so key ranges are byte ranges.
//
// An Index::field is described in the catalog (path, unique): the store keeps it up to date
// from the open on, without add_index.  An Index::by is code; the catalog keeps its version.
// add_index with the same version takes the stored tree again; a checkpoint while it is not
// added (its collection changed) drops it, and add_index then builds it anew.  An array at a
// field's path gives one key per element; missing members, null, objects and fractions give
// none (the record is not in the index).

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use core::ops::Bound;

use formats::json::Value;

use crate::btree::{self, Change, Walk};
use crate::page::{Pager, Ptr, PTR};
use crate::StoreResult;

/// a key of an index
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Key {
    Bool(bool),
    /// an integral number (every i64 and u64)
    Int(i128),
    Str(String),
}

impl Key {
    /// a JSON value as a key: a string, a boolean or an integral number; None for the rest
    /// (null, arrays, objects, fractions and numbers beyond i64 and u64)
    pub fn of(v: &Value) -> Option<Key> {
        match v {
            Value::Bool(b) => Some(Key::Bool(*b)),
            Value::String(s) => Some(Key::Str(s.clone())),
            Value::Number(_) => v.as_i64().map(|n| Key::Int(n as i128)).or_else(|| v.as_u64().map(|n| Key::Int(n as i128))),
            _ => None,
        }
    }
}

impl From<&str> for Key {
    fn from(s: &str) -> Key {
        Key::Str(String::from(s))
    }
}

impl From<String> for Key {
    fn from(s: String) -> Key {
        Key::Str(s)
    }
}

impl From<i64> for Key {
    fn from(n: i64) -> Key {
        Key::Int(n as i128)
    }
}

impl From<u64> for Key {
    fn from(n: u64) -> Key {
        Key::Int(n as i128)
    }
}

impl From<bool> for Key {
    fn from(b: bool) -> Key {
        Key::Bool(b)
    }
}

/// a key in the order-keeping form of the index trees
pub(crate) fn enc(k: &Key, out: &mut Vec<u8>) {
    match k {
        Key::Bool(b) => out.extend_from_slice(&[0x10, *b as u8]),
        Key::Int(n) => {
            out.push(0x20);
            out.extend_from_slice(&((*n as u128) ^ (1u128 << 127)).to_be_bytes());
        }
        Key::Str(s) => {
            out.push(0x30);
            for &b in s.as_bytes() {
                out.push(b);
                if b == 0 {
                    out.push(0xFF);
                }
            }
            out.extend_from_slice(&[0, 0]);
        }
    }
}

/// the length of the encoded key at the start of b
pub(crate) fn enc_len(b: &[u8]) -> Option<usize> {
    match *b.first()? {
        0x10 => (b.len() >= 2).then_some(2),
        0x20 => (b.len() >= 17).then_some(17),
        0x30 => {
            let mut i = 1;
            loop {
                match (*b.get(i)?, b.get(i + 1).copied()) {
                    (0, Some(0)) => return Some(i + 2),
                    (0, Some(0xFF)) => i += 2,
                    (0, _) => return None,
                    _ => i += 1,
                }
            }
        }
        _ => None,
    }
}

/// an encoded key back (for messages)
pub(crate) fn dec(b: &[u8]) -> Option<Key> {
    let n = enc_len(b)?;
    match b[0] {
        0x10 => Some(Key::Bool(b[1] != 0)),
        0x20 => {
            let mut x = [0u8; 16];
            x.copy_from_slice(&b[1..17]);
            Some(Key::Int((u128::from_be_bytes(x) ^ (1u128 << 127)) as i128))
        }
        _ => {
            let mut s = Vec::with_capacity(n);
            let mut i = 1;
            while i < n - 2 {
                s.push(b[i]);
                i += if b[i] == 0 { 2 } else { 1 };
            }
            String::from_utf8(s).ok().map(Key::Str)
        }
    }
}

/// the encoded keys one after another -> each
pub(crate) fn split(mut b: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    while let Some(n) = enc_len(b) {
        out.push(&b[..n]);
        b = &b[n..];
    }
    out
}

/// the entry of one key of a record
pub(crate) fn fwd_key(e: &[u8], id: &str) -> Vec<u8> {
    let mut k = Vec::with_capacity(1 + e.len() + id.len());
    k.push(0x01);
    k.extend_from_slice(e);
    k.extend_from_slice(id.as_bytes());
    k
}

/// the entry with the keys of a record
pub(crate) fn rev_key(id: &str) -> Vec<u8> {
    let mut k = Vec::with_capacity(1 + id.len());
    k.push(0x02);
    k.extend_from_slice(id.as_bytes());
    k
}

/// the id of an entry of one key
pub(crate) fn fwd_id(k: &[u8]) -> Option<&str> {
    let n = enc_len(k.get(1..)?)?;
    core::str::from_utf8(&k[1 + n..]).ok()
}

/// the entries of the keys in a range: lo and hi as byte bounds of the index tree
pub(crate) fn key_bounds(lo: Bound<&Key>, hi: Bound<&Key>) -> (Bound<Vec<u8>>, Bound<Vec<u8>>) {
    let prefix = |k: &Key, tail: bool| {
        let mut b = alloc::vec![0x01];
        enc(k, &mut b);
        if tail {
            b.push(0xFF);
        }
        b
    };
    let lo = match lo {
        Bound::Unbounded => Bound::Included(alloc::vec![0x01]),
        Bound::Included(k) => Bound::Included(prefix(k, false)),
        Bound::Excluded(k) => Bound::Included(prefix(k, true)),
    };
    let hi = match hi {
        Bound::Unbounded => Bound::Excluded(alloc::vec![0x02]),
        Bound::Included(k) => Bound::Excluded(prefix(k, true)),
        Bound::Excluded(k) => Bound::Excluded(prefix(k, false)),
    };
    (lo, hi)
}

type KeyFn = Box<dyn Fn(&str, &Value) -> Vec<Key> + Send + Sync>;

/// what an index is, as the catalog keeps it
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Spec {
    /// Index::field: the path
    Field(String),
    /// Index::by: its version
    By(String),
}

impl Spec {
    /// the path or the version
    pub(crate) fn text(&self) -> &str {
        match self {
            Spec::Field(s) | Spec::By(s) => s,
        }
    }
}

/// what an index takes from a record: Index::field or Index::by, maybe unique
pub struct Index {
    keys: KeyFn,
    pub(crate) unique: bool,
    pub(crate) spec: Spec,
}

impl Index {
    /// the value at a path of members, '.' between them ("owner" or "owner.id"); an array
    /// there gives a key for each element that is one (Key::of).  The store keeps the path (at
    /// most 1000 bytes) and keeps the index up to date from every open on
    pub fn field(path: &str) -> Index {
        let parts: Vec<String> = path.split('.').map(String::from).collect();
        Index {
            keys: Box::new(move |_, v| {
                let mut at = v;
                for p in &parts {
                    match at.get(p) {
                        Some(x) => at = x,
                        None => return Vec::new(),
                    }
                }
                match at.as_array() {
                    Some(a) => a.iter().filter_map(Key::of).collect(),
                    None => Key::of(at).into_iter().collect(),
                }
            }),
            unique: false,
            spec: Spec::Field(String::from(path)),
        }
    }

    /// keys computed from a record (its id and value): a member name with a '.', several
    /// fields together (as one Key::Str), a fraction scaled to an integer.  The keys of a
    /// record are kept with it, so they are removed exactly when it changes.  The index is
    /// stored with its version (Index::version): give it a new one when the function changes.
    /// The store cannot keep the function: after an open the index does nothing until add_index
    /// adds it again (find gives NoIndex, a unique one refuses nothing -- add it before the first
    /// write; a key two records came to share meanwhile makes that add_index a Conflict)
    pub fn by(f: impl Fn(&str, &Value) -> Vec<Key> + Send + Sync + 'static) -> Index {
        Index { keys: Box::new(f), unique: false, spec: Spec::By(String::new()) }
    }

    /// the version of an Index::by (at most 1000 bytes): add_index takes a stored index of the
    /// same name again only under the same version (and builds it anew under another).  No
    /// effect on Index::field
    pub fn version(mut self, v: &str) -> Index {
        if let Spec::By(s) = &mut self.spec {
            *s = String::from(v);
        }
        self
    }

    /// no two records may share a key (a record may have a key twice)
    pub fn unique(mut self) -> Index {
        self.unique = true;
        self
    }

    pub fn is_unique(&self) -> bool {
        self.unique
    }

    /// the keys of a record, sorted, each once
    pub(crate) fn keys_of(&self, id: &str, v: &Value) -> Vec<Key> {
        let mut k = (self.keys)(id, v);
        k.sort();
        k.dedup();
        k
    }

    /// the keys of a record, encoded one after another (in order)
    pub(crate) fn encs(&self, id: &str, v: &Value) -> Vec<u8> {
        let mut out = Vec::new();
        for k in self.keys_of(id, v) {
            enc(&k, &mut out);
        }
        out
    }
}

/// the catalog's value of an index: root | unique:u8 | kind:u8 (1 field, 2 by) | len:u16 | the
/// path or version
pub(crate) fn cat_value(spec: &Spec, unique: bool, root: Option<Ptr>) -> Vec<u8> {
    let mut b = Vec::new();
    Ptr::put(root, &mut b);
    b.push(unique as u8);
    let (kind, s) = match spec {
        Spec::Field(p) => (1u8, p),
        Spec::By(v) => (2u8, v),
    };
    b.push(kind);
    b.extend_from_slice(&(s.len() as u16).to_le_bytes());
    b.extend_from_slice(s.as_bytes());
    b
}

/// the keys in `new` and not in `old` (both sorted, as encs gives them)
pub(crate) fn added<'a>(old: &[&[u8]], new: &[&'a [u8]]) -> Vec<&'a [u8]> {
    let mut out = Vec::new();
    let mut i = 0;
    for &e in new {
        while i < old.len() && old[i] < e {
            i += 1;
        }
        if i >= old.len() || old[i] != e {
            out.push(e);
        }
    }
    out
}

/// an index of a collection: its tree, the changes since the checkpoint, its definition when it
/// is added (an Index::field always is)
pub(crate) struct IdxState {
    pub def: Option<Index>,
    pub spec: Spec,
    pub unique: bool,
    pub root: Option<Ptr>,
    /// entries of one key since the checkpoint: there (true) or gone
    pub fwd: BTreeMap<Vec<u8>, bool>,
    /// the keys of records since the checkpoint (empty: none)
    pub rev: BTreeMap<String, Vec<u8>>,
}

impl IdxState {
    pub fn new(def: Index, root: Option<Ptr>) -> IdxState {
        IdxState { spec: def.spec.clone(), unique: def.unique, def: Some(def), root, fwd: BTreeMap::new(), rev: BTreeMap::new() }
    }

    /// the catalog's value of this index with another root
    pub fn cat_value(&self, root: Option<Ptr>) -> Vec<u8> {
        cat_value(&self.spec, self.unique, root)
    }

    pub fn from_cat(b: &[u8]) -> Option<IdxState> {
        let rest = b.get(PTR..)?;
        let (unique, kind) = (*rest.first()? != 0, *rest.get(1)?);
        let len = u16::from_le_bytes([*rest.get(2)?, *rest.get(3)?]) as usize;
        let s = String::from(core::str::from_utf8(rest.get(4..4 + len)?).ok()?);
        let (spec, def) = match kind {
            1 => {
                let mut d = Index::field(&s);
                d.unique = unique;
                (Spec::Field(s), Some(d))
            }
            2 => (Spec::By(s), None),
            _ => return None,
        };
        Some(IdxState { def, spec, unique, root: Ptr::get(b), fwd: BTreeMap::new(), rev: BTreeMap::new() })
    }

    /// the keys a record has now (encoded)
    pub fn keys_now(&self, pg: &mut Pager, id: &str) -> StoreResult<Vec<u8>> {
        match self.rev.get(id) {
            Some(k) => Ok(k.clone()),
            None => Ok(btree::get(pg, self.root, &rev_key(id))?.unwrap_or_default()),
        }
    }

    /// a record has the keys `new` now instead of `old` (encoded)
    /// what set() adds to the overlay for a record: the forward keys that go and come (each
    /// with the id) and its reverse entry -- nothing when its keys stay as they are
    pub fn change_bytes(id: &str, old: &[u8], new: &[u8]) -> usize {
        if old == new {
            return 0;
        }
        let (o, n) = (split(old), split(new));
        let keys: usize = added(&n, &o).iter().chain(added(&o, &n).iter()).map(|e| 1 + e.len() + id.len()).sum();
        keys + 1 + id.len() + new.len()
    }

    pub fn set(&mut self, id: &str, old: &[u8], new: Vec<u8>) {
        if old == &new[..] {
            return;
        }
        let (o, n) = (split(old), split(&new));
        let gone: Vec<Vec<u8>> = added(&n, &o).into_iter().map(|e| fwd_key(e, id)).collect();
        let come: Vec<Vec<u8>> = added(&o, &n).into_iter().map(|e| fwd_key(e, id)).collect();
        for k in gone {
            self.fwd.insert(k, false);
        }
        for k in come {
            self.fwd.insert(k, true);
        }
        self.rev.insert(String::from(id), new);
    }

    /// the changes since the checkpoint, sorted (the entries of one key before the others)
    pub fn changes(&self) -> Vec<Change> {
        let mut ch: Vec<Change> = self.fwd.iter().map(|(k, &there)| (k.clone(), there.then(Vec::new))).collect();
        ch.extend(self.rev.iter().map(|(id, k)| (rev_key(id), (!k.is_empty()).then(|| k.clone()))));
        ch
    }

    pub fn is_clean(&self) -> bool {
        self.fwd.is_empty() && self.rev.is_empty()
    }

    /// visit the ids of the entries in lo..hi (byte bounds of entries of one key), tree and
    /// changes merged; f(entry key) -> go on
    pub fn entries(&self, pg: &mut Pager, lo: Bound<&[u8]>, hi: Bound<&[u8]>, rev: bool, f: &mut dyn FnMut(&[u8]) -> bool) -> StoreResult<()> {
        if !bytes_ok(&lo, &hi) {
            return Ok(());
        }
        let over = self.fwd.range::<[u8], _>((lo, hi));
        let mut it: Box<dyn Iterator<Item = (&[u8], Option<&[u8]>)>> = if rev {
            Box::new(over.rev().map(|(k, &t)| (&k[..], t.then_some(&[][..]))))
        } else {
            Box::new(over.map(|(k, &t)| (&k[..], t.then_some(&[][..]))))
        };
        btree::merged(pg, self.root, lo, hi, &mut Walk { rev, values: false, lost: None, skip: None }, &mut *it, &mut |k: &[u8], _: &[u8]| Ok(f(k)))
    }

    /// visit the ids that have the encoded key e now; f(id) -> go on
    pub fn holders(&self, pg: &mut Pager, e: &[u8], f: &mut dyn FnMut(&str) -> bool) -> StoreResult<()> {
        let lo = fwd_key(e, "");
        let mut hi = lo.clone();
        hi.push(0xFF);
        self.entries(pg, Bound::Included(&lo), Bound::Excluded(&hi), false, &mut |k| fwd_id(k).is_none_or(&mut *f))
    }
}

/// byte bounds BTreeMap::range takes (it panics on a start after the end, and on an empty
/// range with both ends excluded)
pub(crate) fn bytes_ok(lo: &Bound<&[u8]>, hi: &Bound<&[u8]>) -> bool {
    match (lo, hi) {
        (Bound::Included(s) | Bound::Excluded(s), Bound::Included(e) | Bound::Excluded(e)) if s > e => false,
        (Bound::Excluded(s), Bound::Excluded(e)) if s == e => false,
        _ => true,
    }
}

/// the order of Store::range
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// by key, then id
    Asc,
    /// the other way round
    Desc,
}

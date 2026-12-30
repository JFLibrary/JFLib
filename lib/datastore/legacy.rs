// legacy -- reading a store of 0.2.2 (snapshots and logs, everything in memory) once, to convert
// it into the page file (lib.rs: Store::open)
//
//   snap-<seq>.bcs  "BCS1" seq:u64 | colls:u32 | per collection name, records:u32 | per record
//                   id, JSON | BLAKE3 of everything before (32 bytes); encrypted: "BCE1"
//                   (seal.rs)
//   wal-<seq>.log   frames (wal.rs), the first seq in the name
//
// load() is the open of 0.2.2: the newest snapshot that checks out, the frames after it; a torn
// frame at the very end is cut off, other damage is StoreError::Corrupt unless Options::repair
// cuts the log there (or falls back to an older snapshot).  A store opened with the wrong key,
// or one of the other kind, is StoreError::Key, never repaired (a snapshot whose magic or key id
// alone says so is damaged): without a snapshot that checks
// the key, the logs' frames do (under another key every sealed frame looks damaged), and
// without a whole frame nothing does: a repair makes an empty store then, under any key.  What a
// repair could not use -- and, when nothing checked the key, every log -- is named for the
// conversion, which keeps it as <name>.bad.  The frames
// are applied as they are read: no copy of a log is held beside it.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use formats::json::{self, Limits, Value};

use crate::seal::{Keys, Unseal, SNAP_MIN, SNAP_SEALED};
use crate::wal::{self, Scan, MAX_FRAME};
use crate::{record_limits, Options, Recovery, StoreError, StoreResult, ENCRYPTED, NOT_ENCRYPTED, OTHER_KEY};

const SNAP_MAGIC: &[u8; 4] = b"BCS1";
/// what a snapshot in the clear has at least: magic, seq, the number of collections, the digest
const PLAIN_MIN: usize = 4 + 8 + 4 + 32;

/// the records of every collection: collection -> id -> value
pub(crate) type Data = BTreeMap<String, BTreeMap<String, Value>>;

fn join(dir: &str, name: &str) -> String {
    plat::fs::join(dir, name)
}

fn parse_hex_name(name: &str, prefix: &str, suffix: &str) -> Option<u64> {
    let h = name.strip_prefix(prefix)?.strip_suffix(suffix)?;
    u64::from_str_radix(h, 16).ok()
}

fn snap_name(seq: u64) -> String {
    format!("snap-{:016x}.bcs", seq)
}

fn wal_name(seq: u64) -> String {
    format!("wal-{:016x}.log", seq)
}

/// whether a file of the folder belongs to a store of 0.2.2
pub(crate) fn is_legacy(name: &str) -> bool {
    parse_hex_name(name, "snap-", ".bcs").is_some() || parse_hex_name(name, "wal-", ".log").is_some()
}

/// remove the files of 0.2.2 (after they were converted) -> whether all went, with `durable` for
/// good (the folder synced: without that a crash can bring a name back, a store in the clear
/// after a rekey)
pub(crate) fn remove(dir: &str, durable: bool) -> bool {
    // (a folder that cannot be listed may hold them still)
    let Some(entries) = plat::fs::read_dir(dir) else { return false };
    let mut ok = true;
    for e in entries {
        if is_legacy(&e.name) {
            ok &= plat::delete(&join(dir, &e.name));
        }
    }
    ok && (!durable || plat::fs::sync_dir(dir))
}

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Reader<'a> {
    fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.b.get(self.i..self.i.checked_add(n)?)?;
        self.i += n;
        Some(s)
    }
    fn u32(&mut self) -> Option<u32> {
        let b = self.bytes(4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn u64(&mut self) -> Option<u64> {
        let b = self.bytes(8)?;
        Some(u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
    }
    fn str(&mut self) -> Option<&'a str> {
        let n = self.u32()? as usize;
        core::str::from_utf8(self.bytes(n)?).ok()
    }
}

/// a snapshot file -> its data, None when it is damaged; Err(Key) for one of the other kind
/// (sealed without a key, plain with one) or sealed with another key.  The first bytes that say
/// so may be what is damaged: one whose rest is of the right kind is a damaged one, which a
/// repair passes over for the one before -- as is one too short to be whole as what they say
fn load_snapshot(b: &[u8], keys: Option<&Keys>) -> StoreResult<Option<(u64, Data)>> {
    match (b.get(..4), keys) {
        (Some(m), None) if m == SNAP_SEALED && b.len() < SNAP_MIN + PLAIN_MIN => Ok(None),
        (Some(m), Some(_)) if m == SNAP_MAGIC && b.len() < PLAIN_MIN => Ok(None),
        (Some(m), None) if m == SNAP_SEALED => if digest_holds(b) { Ok(None) } else { Err(StoreError::Key(String::from(ENCRYPTED))) },
        (Some(m), Some(k)) if m == SNAP_MAGIC => if k.sealed_snapshot(b) { Ok(None) } else { Err(StoreError::Key(String::from(NOT_ENCRYPTED))) },
        (_, None) => Ok(decode_snapshot(b)),
        (_, Some(k)) => match k.open_snapshot(b) {
            Err(Unseal::OtherKey) if k.sealed_snapshot(b) => Ok(None),
            Err(Unseal::OtherKey) => Err(StoreError::Key(String::from(OTHER_KEY))),
            Err(Unseal::Damaged) => Ok(None),
            // (the seq of the sealed header and of the snapshot inside agree)
            Ok((seq, plain)) => Ok(decode_snapshot(&plain).filter(|(s, _)| *s == seq)),
        },
    }
}

/// whether a snapshot in the clear is whole but for its magic
fn digest_holds(b: &[u8]) -> bool {
    if b.len() < PLAIN_MIN {
        return false;
    }
    let (body, sum) = b.split_at(b.len() - 32);
    let mut h = crypto::blake3::Blake3::new();
    h.update(SNAP_MAGIC);
    h.update(&body[4..]);
    crypto::ct_eq(&h.finalize(), sum)
}

fn decode_snapshot(b: &[u8]) -> Option<(u64, Data)> {
    if b.get(..4)? != SNAP_MAGIC || !digest_holds(b) {
        return None;
    }
    let body = &b[..b.len() - 32];
    let mut r = Reader { b: body, i: 4 };
    let seq = r.u64()?;
    let colls = r.u32()?;
    let mut data = Data::new();
    for _ in 0..colls {
        let name = String::from(r.str()?);
        let n = r.u32()?;
        let mut recs = BTreeMap::new();
        for _ in 0..n {
            let id = String::from(r.str()?);
            let v = json::parse_with_limits(r.str()?.as_bytes(), record_limits()).ok()?;
            recs.insert(id, v);
        }
        data.insert(name, recs);
    }
    Some((seq, data))
}

/// the limits of a transaction's payload
pub(crate) fn frame_limits() -> Limits {
    Limits { bytes: MAX_FRAME, depth: 34, values: crate::FRAME_VALUES, string_bytes: 8 << 20, members: crate::FRAME_RECS }
}

/// a transaction's payload -> its changes (coll, id, Some(value) | None), None when it is not one
pub(crate) fn parse_ops(payload: &[u8]) -> Option<Vec<(String, String, Option<Value>)>> {
    let v = json::parse_with_limits(payload, frame_limits()).ok()?;
    let mut out = Vec::new();
    for op in v.as_array()? {
        let f = op.as_array()?;
        let (kind, coll, id) = (f.first()?.as_str()?, f.get(1)?.as_str()?, f.get(2)?.as_str()?);
        match kind {
            "put" => out.push((String::from(coll), String::from(id), Some(f.get(3)?.clone()))),
            "del" => out.push((String::from(coll), String::from(id), None)),
            _ => return None,
        }
    }
    Some(out)
}

fn apply(data: &mut Data, payload: &[u8]) {
    for (coll, id, v) in parse_ops(payload).unwrap_or_default() {
        match v {
            Some(v) => {
                data.entry(coll).or_default().insert(id, v);
            }
            None => {
                if let Some(c) = data.get_mut(&coll) {
                    c.remove(&id);
                }
            }
        }
    }
}

/// open a store of 0.2.2 in dir -> its data, the seq of its last transaction, what was found and
/// the files it could not use: damaged snapshots, the log cut and the logs after it (with
/// repair), every log with bytes in it when nothing checked the key (the conversion keeps them
/// as <name>.bad)
pub(crate) fn load(dir: &str, opts: &Options, keys: Option<&Keys>) -> StoreResult<(Data, u64, Recovery, Vec<String>)> {
    let entries = plat::fs::read_dir(dir).ok_or_else(|| StoreError::Io(format!("cannot list {}", dir)))?;
    let mut snaps: Vec<u64> = entries.iter().filter_map(|e| parse_hex_name(&e.name, "snap-", ".bcs")).collect();
    let mut wals: Vec<u64> = entries.iter().filter_map(|e| parse_hex_name(&e.name, "wal-", ".log")).collect();
    snaps.sort_unstable();
    wals.sort_unstable();
    // the newest snapshot that checks out
    let mut data = Data::new();
    let mut snap_seq = 0u64;
    let mut skipped = None;
    let mut unused = Vec::new();
    // whether something read checked the key (or that there is none): a snapshot, a frame
    let mut confirmed = false;
    for &s in snaps.iter().rev() {
        // (one that cannot be read is no damaged one: an older snapshot would be a rollback)
        let path = join(dir, &snap_name(s));
        let b = plat::read_file(&path).ok_or_else(|| StoreError::Io(format!("cannot read {}", path)))?;
        let loaded = load_snapshot(&b, keys)?;
        if let Some((seq, d)) = loaded {
            data = d;
            snap_seq = seq;
            confirmed = true;
            break;
        }
        // the logs before a newer snapshot are gone, so an older one is a silent rollback
        if !opts.repair {
            return Err(StoreError::Corrupt(format!("{} is damaged (open with repair to use an older snapshot)", snap_name(s))));
        }
        skipped.get_or_insert(snap_name(s));
        unused.push(snap_name(s));
    }
    let mut rec = Recovery { snapshot_seq: snap_seq, ..Recovery::default() };
    if let Some(s) = skipped {
        rec.repaired = Some(format!("{} damaged, older snapshot used", s));
    }
    // logs that start after seq 1 need the snapshot that precedes them
    if snap_seq == 0 && !opts.repair && wals.first().is_some_and(|&w| w > 1) {
        return Err(StoreError::Corrupt(format!("{} needs a snapshot that is missing (open with repair to use what is left)", wal_name(wals[0]))));
    }
    // without a snapshot that checked the key, each log is asked before its frames count: under
    // another key every sealed frame looks damaged, and a repair would cut them all away
    // (whether each log read held bytes: what the end keeps when nothing checked the key)
    let mut held: BTreeMap<u64, bool> = BTreeMap::new();
    let mut key_of = |w: u64| -> StoreResult<()> {
        let path = join(dir, &wal_name(w));
        let bytes = plat::read_file(&path).ok_or_else(|| StoreError::Io(format!("cannot read {}", path)))?;
        held.insert(w, !bytes.is_empty());
        match wal::key_check(&bytes, keys) {
            Some(why) => Err(StoreError::Key(why)),
            None => Ok(()),
        }
    };
    let mut last = snap_seq;
    let n = wals.len();
    let mut read: BTreeMap<u64, bool> = BTreeMap::new();
    for (k, &w) in wals.iter().enumerate() {
        let path = join(dir, &wal_name(w));
        let bytes = plat::read_file(&path).ok_or_else(|| StoreError::Io(format!("cannot read {}", path)))?;
        read.insert(w, !bytes.is_empty());
        if !confirmed {
            if let Some(why) = wal::key_check(&bytes, keys) {
                return Err(StoreError::Key(why));
            }
        }
        let is_last = k + 1 == n;
        // (each frame applied as soon as it is checked: no copy of the log is held)
        let scan = wal::frames(&bytes, snap_seq, keys, confirmed, false, false, &mut last, &mut |_, p| {
            apply(&mut data, &p);
            rec.frames_replayed += 1;
        }, &|p| parse_ops(p).is_some());
        confirmed |= rec.frames_replayed > 0;
        match scan {
            Scan::Clean => {}
            Scan::Key(why) => return Err(StoreError::Key(why)),
            // (nothing is cut or deleted here: the conversion removes the old files once it is
            // done, and one that fails leaves them as they were for the next try)
            Scan::Torn(at) if is_last => {
                rec.truncated_bytes = bytes.len() as u64 - at;
            }
            Scan::Torn(at) | Scan::Damaged(at, _) if opts.repair => {
                // the logs left out may still say that the key is another (a log without a
                // whole frame says nothing)
                if !confirmed {
                    for &w2 in &wals[k + 1..] {
                        key_of(w2)?;
                    }
                }
                rec.repaired = Some(format!("{} cut at {}", wal_name(w), at));
                // later logs depend on the lost frames: they are left out
                unused.extend(wals[k..].iter().map(|&w| wal_name(w)));
                break;
            }
            Scan::Torn(at) => return Err(StoreError::Corrupt(format!("{}: incomplete frame at {} before later logs", wal_name(w), at))),
            Scan::Damaged(_, why) => return Err(StoreError::Corrupt(format!("{}: {}", wal_name(w), why))),
        }
    }
    // nothing checked the key (no snapshot read, no frame applied): what the logs hold may be
    // readable under another one -- a log whose last frame is torn too -- so the conversion
    // keeps every log with bytes in it
    if !confirmed {
        read.extend(held);
        for &w in &wals {
            let name = wal_name(w);
            // what a read saw; a log not read (left out after a cut) by its size, and one whose
            // size cannot be read is kept too (a failed stat is no empty file)
            let bytes = read.get(&w).copied().unwrap_or_else(|| plat::fs::stat(&join(dir, &name)).is_none_or(|m| m.size > 0));
            if bytes && !unused.contains(&name) {
                unused.push(name);
            }
        }
    }
    Ok((data, last, rec, unused))
}

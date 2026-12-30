// store2 -- lib/datastore's page file (U27): a random model against a BTreeMap with splits,
// joins, overflow pages, small checkpoints and reopens, in the clear and sealed; a store of
// many records and a huge one; the meta slots (frames before a checkpoint skipped, a torn newest
// meta page falling back to the one before); a damaged page (left out by the readers, commits
// refused, saved with repair); old pages under the newest meta page; stores of 0.2.2 converted
// (snapshot and log, sealed, only a log, after an interrupted conversion); vacuum; the limits;
// the view of a transaction

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use agent_core::json::Value;
use datastore::{Index, Key, Options, Order, Store, StoreError};

use crate::store::{holds, opened, opts, raw_frame, rec, rm, secret_rec, tmp};
use crate::T;

pub fn run(t: &mut T) {
    model(t, None);
    model(t, Some([4u8; 32]));
    many(t);
    meta(t);
    damaged(t);
    old_pages(t);
    legacy_plain(t);
    legacy_sealed(t);
    vacuum(t);
    limits(t);
    view(t);
    crate::store3::run(t);
}

struct Rng(u64);

impl Rng {
    fn next(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n.max(1)
    }
}

/// a record: mostly small, some of several hundred bytes, some longer than a page
fn value(r: &mut Rng) -> Value {
    let len = match r.next(10) {
        0 => 1000 + r.next(30_000),
        1 | 2 => 300 + r.next(700),
        _ => r.next(60),
    } as usize;
    let c = (b'a' + r.next(26) as u8) as char;
    let mut s = String::with_capacity(len);
    for i in 0..len {
        s.push(if i % 17 == 0 { '#' } else { c });
    }
    Value::object([("n", Value::u64(r.next(1_000_000))), ("s", Value::string(s))])
}

fn open_with(dir: &str, o: Options, key: &Option<[u8; 32]>) -> Result<Store, StoreError> {
    match key {
        Some(k) => Store::open_encrypted(dir, o, k),
        None => Store::open_with(dir, o),
    }
}

/// random puts, deletes and transactions against a BTreeMap; small checkpoints, a small cache
/// and a reopen every eight rounds
fn model(t: &mut T, key: Option<[u8; 32]>) {
    let what = if key.is_some() { "sealed" } else { "plain" };
    let dir = tmp("store-model");
    let o = Options { snapshot_bytes: 48 << 10, cache_bytes: 0, ..opts() };
    // (a failed open counted, its folder removed unless another process holds it)
    let Some(mut s) = opened(t, &dir, open_with(&dir, o, &key)) else { return };
    let mut m: BTreeMap<String, Value> = BTreeMap::new();
    let mut r = Rng(0x9e37_79b9_7f4a_7c15 ^ key.map_or(0, |k| k[0] as u64));
    let (mut ok, mut reopens, mut first_bad) = (true, 0, String::new());
    let mut fail = |ok: &mut bool, why: String| {
        if *ok {
            first_bad = why;
        }
        *ok = false;
    };
    for round in 0..40 {
        for _ in 0..60 {
            let mut id = format!("k{:04}", r.next(1500));
            if r.next(12) == 0 {
                id.push_str(&"x".repeat(r.next(400) as usize));
            }
            match r.next(5) {
                0 => {
                    if s.delete("m", &id).is_err() {
                        fail(&mut ok, format!("delete {id}"));
                    }
                    m.remove(&id);
                }
                1 => {
                    let (a, b) = (format!("k{:04}", r.next(1500)), format!("k{:04}", r.next(1500)));
                    let (va, del) = (value(&mut r), r.next(2) == 0);
                    let res = s.write(|_, tx| {
                        tx.put("m", &a, va.clone());
                        if del {
                            tx.delete("m", &b);
                        } else {
                            tx.put("m", &b, rec(7));
                        }
                        Ok::<(), StoreError>(())
                    });
                    if res.is_err() {
                        fail(&mut ok, format!("transaction {a} {b}"));
                    }
                    m.insert(a, va);
                    if del {
                        m.remove(&b);
                    } else {
                        m.insert(b, rec(7));
                    }
                }
                _ => {
                    let v = value(&mut r);
                    if s.put("m", &id, v.clone()).is_err() {
                        fail(&mut ok, format!("put {id}"));
                    }
                    m.insert(id, v);
                }
            }
        }
        if s.count("m") != m.len() {
            fail(&mut ok, format!("round {round}: count {} for {}", s.count("m"), m.len()));
        }
        for _ in 0..25 {
            let id = format!("k{:04}", r.next(1500));
            if s.get("m", &id).as_ref() != m.get(&id) {
                fail(&mut ok, format!("round {round}: get {id}"));
            }
        }
        if round % 5 == 4 {
            let list = s.list("m");
            if list.len() != m.len() || list.iter().zip(m.iter()).any(|((a, x), (b, y))| a != b || x != y) {
                fail(&mut ok, format!("round {round}: list"));
            }
        }
        if round % 8 == 7 {
            drop(s);
            match open_with(&dir, o, &key) {
                Ok(again) => s = again,
                Err(e) => {
                    t.check(&format!("pages {what}: reopen ({e})"), false);
                    // (a folder another process holds is not this check's to remove)
                    if e != StoreError::Locked {
                        rm(&dir);
                    }
                    return;
                }
            }
            reopens += 1;
        }
    }
    // (the last round may have ended with a reopen: the records once more, from the page file)
    let list = s.list("m");
    if list.len() != m.len() || list.iter().zip(m.iter()).any(|((a, x), (b, y))| a != b || x != y) {
        fail(&mut ok, String::from("after the last reopen: list"));
    }
    if let Err(e) = s.check() {
        fail(&mut ok, format!("check: {e}"));
    }
    let (pages, free) = s.pages();
    let why = if ok { String::new() } else { format!(", first wrong: {first_bad}") };
    t.check(&format!("pages {what}: 40 rounds against a model ({} records, {reopens} reopens, {pages} pages, {free} free{why})", m.len()), ok);
    drop(s);
    if key.is_some() {
        t.check("pages sealed: nothing in the clear", holds(&dir, b"#aaaa") == Some(false) && holds(&dir, b"k0001") == Some(false));
    }
    rm(&dir);
}

/// many records (a tree of several levels), most deleted again (joins), a record of 3 MiB
fn many(t: &mut T) {
    let dir = tmp("store-many");
    let o = Options { snapshot_bytes: 256 << 10, cache_bytes: 1 << 20, ..opts() };
    let Some(s) = opened(t, &dir, Store::open_with(&dir, o)) else { return };
    let mut ok = true;
    for b in 0..40u64 {
        ok &= s
            .write(|_, tx| {
                for i in 0..500u64 {
                    let n = b * 500 + i;
                    tx.put("r", &format!("r{:06}", n), Value::object([("n", Value::u64(n)), ("pad", Value::string("x".repeat(60)))]));
                }
                Ok::<(), StoreError>(())
            })
            .is_ok();
    }
    t.check("pages: 20000 records", ok && s.count("r") == 20_000 && s.get("r", "r012345").and_then(|v| v.get("n").and_then(Value::as_u64)) == Some(12_345));
    let mut five = Vec::new();
    let r = s.scan("r", core::ops::Bound::Excluded("r010000"), |id, _| {
        five.push(String::from(id));
        five.len() < 5
    });
    t.check("pages: a scan stopped by its callback is Ok", r.is_ok());
    t.eq("pages: a scan from an id", five, (10_001..10_006).map(|n| format!("r{:06}", n)).collect::<Vec<_>>());
    drop(s);
    let Some(s) = opened(t, &dir, Store::open_with(&dir, o)) else { return };
    t.check("pages: reopened at once", s.count("r") == 20_000 && s.recovery().frames_replayed < 40 && s.check().is_ok());
    for b in 0..38u64 {
        let _ = s.write(|_, tx| {
            for i in 0..500u64 {
                tx.delete("r", &format!("r{:06}", b * 500 + i));
            }
            Ok::<(), StoreError>(())
        });
    }
    let _ = s.compact();
    let (pages, free) = s.pages();
    t.check(&format!("pages: most deleted ({pages} pages, {free} free)"), s.count("r") == 1000 && s.ids("r").first().map(String::as_str) == Some("r019000") && free > 0 && s.check().is_ok());
    // a record of 3 MiB: a chain of overflow pages
    let huge = Value::object([("blob", Value::string("0123456789abcdef".repeat(3 << 16)))]);
    t.check("pages: a record of 3 MiB", s.put("big", "one", huge.clone()).is_ok() && s.get("big", "one").as_ref() == Some(&huge) && s.compact().is_ok() && s.get("big", "one").as_ref() == Some(&huge));
    drop(s);
    let Some(s) = opened(t, &dir, Store::open_with(&dir, o)) else { return };
    t.check("pages: ... after a reopen", s.get("big", "one").as_ref() == Some(&huge) && s.delete("big", "one").is_ok() && s.compact().is_ok() && s.count("big") == 0 && s.check().is_ok());
    drop(s);
    rm(&dir);
}

pub(crate) fn data_of(dir: &str) -> String {
    plat::fs::join(dir, "data.jfs")
}

/// frames before a checkpoint left in the log are skipped (and the log emptied); a torn newest
/// meta page falls back to the one before and the log
fn meta(t: &mut T) {
    let dir = tmp("store-meta");
    let wal = plat::fs::join(&dir, "wal.log");
    // (the files are read with the store closed: Windows lets no one read a file it holds open)
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        for i in 0..10 {
            let _ = s.put("c", &format!("{i}"), rec(i));
        }
    }
    let saved = plat::read_file(&wal).unwrap_or_default();
    t.check("meta: the log of ten transactions", saved.windows(4).filter(|w| *w == b"BCW1").count() == 10);
    if let Ok(s) = Store::open_with(&dir, opts()) {
        let _ = s.compact();
    }
    // a crash between the meta page and emptying the log (the old log written back, or there is
    // nothing to skip)
    if !plat::write_file(&wal, &saved) {
        t.check("meta: (the log of before the checkpoint written back)", false);
        rm(&dir);
        return;
    }
    t.check("meta: frames up to the checkpoint are skipped", Store::open_with(&dir, opts()).is_ok_and(|s| s.count("c") == 10 && s.recovery().frames_replayed == 0 && s.recovery().snapshot_seq == 10));
    // ... and the log emptied (a frame written behind them would follow them without a gap)
    t.check("meta: ... and the log emptied by that open", plat::read_file(&wal).is_some_and(|b| b.is_empty()));
    // a crash while the newest meta page was written: the log is still there
    let _ = plat::write_file(&wal, &saved);
    let path = data_of(&dir);
    let mut b = plat::read_file(&path).unwrap_or_default();
    if b.len() > 4096 + 40 {
        b[4096 + 40] ^= 0x10;
    }
    let _ = plat::write_file(&path, &b);
    let s = Store::open_with(&dir, opts());
    t.check("meta: a torn newest meta page, the one before and the log", s.as_ref().is_ok_and(|s| s.count("c") == 10 && s.recovery().snapshot_seq == 0 && s.recovery().frames_replayed == 10));
    if let Ok(s) = s {
        t.check("meta: ... and it goes on", s.put("c", "x", rec(99)).is_ok() && s.compact().is_ok() && s.check().is_ok());
    }
    t.check("meta: ... reopened", Store::open_with(&dir, opts()).is_ok_and(|s| s.count("c") == 11));
    // the newest meta page damaged with no log that goes on from the one before: that one would
    // be a silent rollback, so only repair takes it
    let mut b = plat::read_file(&path).unwrap_or_default();
    let clean = b.clone();
    if b.len() > 4096 + 40 {
        b[4096 + 40] ^= 0x10;
    }
    let _ = plat::write_file(&path, &b);
    t.check("meta: a damaged newest meta page without its log is refused", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    t.check("meta: ... repair takes the one before", Store::open_with(&dir, Options { repair: true, ..opts() }).is_ok_and(|s| s.recovery().repaired.is_some()));
    let _ = plat::write_file(&path, &clean);
    // no valid meta page at all, and a log: refused; repair starts again from the log
    let mut b = plat::read_file(&path).unwrap_or_default();
    for at in [40usize, 4096 + 40] {
        if b.len() > at {
            b[at] ^= 0x10;
        }
    }
    let _ = plat::write_file(&path, &b);
    let _ = plat::write_file(&wal, &saved);
    t.check("meta: no valid meta page is refused", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    t.check("meta: ... repair takes the log", Store::open_with(&dir, Options { repair: true, ..opts() }).is_ok_and(|s| s.count("c") == 10 && s.recovery().repaired.is_some()));
    rm(&dir);
}

/// the offset of the page that holds `needle` in the bytes of a page file in the clear
fn page_in(b: &[u8], needle: &[u8]) -> Option<usize> {
    let at = b.windows(needle.len()).position(|w| w == needle)?;
    Some(at / 4096 * 4096)
}


/// a page that does not match its check: the readers leave it out, commits are refused, repair
/// saves the rest
fn damaged(t: &mut T) {
    let dir = tmp("store-damaged");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.write(|_, tx| {
            for i in 0..300u64 {
                tx.put("m", &format!("r{:03}", i), Value::object([("n", Value::u64(i)), ("pad", Value::string("y".repeat(150)))]));
            }
            Ok::<(), StoreError>(())
        });
        let _ = s.compact();
    }
    let path = data_of(&dir);
    // found and changed in one read of the file, the write checked
    let mut b = plat::read_file(&path).unwrap_or_default();
    // (a leaf, kind 1: the ids on it are the ones the damage takes)
    let page = page_in(&b, b"r150").filter(|&at| b[at] == 1);
    let on_page = |i: u64, b: &[u8]| page.is_some_and(|at| b[at..(at + 4096).min(b.len())].windows(4).any(|w| w == format!("r{i:03}").as_bytes()));
    // what must be left, from the intact file: every record that is not on the page
    let readable: Vec<(String, Value)> = (0..300u64).filter(|&i| !on_page(i, &b)).map(|i| (format!("r{i:03}"), Value::object([("n", Value::u64(i)), ("pad", Value::string("y".repeat(150)))]))).collect();
    let changed = page.is_some_and(|at| b.get_mut(at + 100).map(|x| *x ^= 0x01).is_some()) && plat::write_file(&path, &b);
    if !changed || readable.len() >= 300 {
        t.check("damaged: the page of a record changed", false);
        rm(&dir);
        return;
    }
    {
        let Ok(s) = Store::open_with(&dir, opts()) else {
            t.check("damaged: opens (the page is read later)", false);
            rm(&dir);
            return;
        };
        t.check("damaged: everything beside the page is read", s.list("m") == readable);
        t.check("damaged: check finds it", matches!(s.check(), Err(StoreError::Corrupt(_))) && s.damage().is_some());
        t.check("damaged: the readers leave it out", s.get("m", "r150").is_none() && s.list("m").len() < 300 && s.get("m", "r000").is_some());
        t.check("damaged: commits are refused", matches!(s.put("m", "new", rec(1)), Err(StoreError::Corrupt(_))));
    }
    let s = Store::open_with(&dir, Options { repair: true, ..opts() });
    let n = s.as_ref().map_or(0, |s| s.count("m"));
    t.check(&format!("damaged: repair saves the rest ({n} of 300)"), s.as_ref().is_ok_and(|s| s.recovery().repaired.is_some() && n > 250 && n < 300 && s.check().is_ok() && s.list("m") == readable && s.put("m", "new", rec(1)).is_ok()));
    drop(s);
    let mut saved = readable.clone();
    saved.push((String::from("new"), rec(1)));
    saved.sort_by(|a, b| a.0.cmp(&b.0));
    t.check("damaged: ... and opens as it was saved", Store::open_with(&dir, opts()).is_ok_and(|s| s.list("m") == saved && s.check().is_ok()));
    rm(&dir);
}

/// the pages of an earlier checkpoint under the newest meta page: the checks in the pointers
/// find them
fn old_pages(t: &mut T) {
    let dir = tmp("store-oldpages");
    let path = data_of(&dir);
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.write(|_, tx| {
            for i in 0..500u64 {
                tx.put("m", &format!("r{:03}", i), rec(i));
            }
            Ok::<(), StoreError>(())
        });
        let _ = s.compact();
    }
    let a = plat::read_file(&path).unwrap_or_default();
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        // twice: the second checkpoint writes into the pages the first one left
        for round in 1..=2u64 {
            let _ = s.write(|_, tx| {
                for i in 0..500u64 {
                    tx.put("m", &format!("r{:03}", i), rec(i + 1000 * round));
                }
                Ok::<(), StoreError>(())
            });
            let _ = s.compact();
        }
    }
    let b = plat::read_file(&path).unwrap_or_default();
    let mut mixed = Vec::from(&b[..8192.min(b.len())]);
    mixed.extend_from_slice(a.get(8192..).unwrap_or(&[]));
    if b.len() > mixed.len() {
        mixed.extend_from_slice(&b[mixed.len()..]);
    }
    let differs = mixed != b;
    let _ = plat::write_file(&path, &mixed);
    // (damage either way: an I/O error of check() is no finding)
    let found = differs && match Store::open_with(&dir, opts()) {
        Err(StoreError::Corrupt(_)) => true,
        Ok(s) => matches!(s.check(), Err(StoreError::Corrupt(_))),
        Err(_) => false,
    };
    t.check("old pages under the newest meta page are found", found);
    rm(&dir);
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u32).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

/// a snapshot as a store of 0.2.2 wrote it ("BCS1")
pub(crate) fn old_snapshot(seq: u64, colls: &[(&str, Vec<(String, Value)>)]) -> Vec<u8> {
    let mut out = Vec::from(&b"BCS1"[..]);
    out.extend_from_slice(&seq.to_le_bytes());
    out.extend_from_slice(&(colls.len() as u32).to_le_bytes());
    for (name, recs) in colls {
        put_str(&mut out, name);
        out.extend_from_slice(&(recs.len() as u32).to_le_bytes());
        for (id, v) in recs {
            put_str(&mut out, id);
            put_str(&mut out, &agent_core::json::stringify(v).unwrap_or_default());
        }
    }
    let d = crypto::blake3::hash(&out);
    out.extend_from_slice(&d);
    out
}

/// the same sealed, as 0.2.2 wrote it: "BCE1" | key id | seq | nonce | sealed(the snapshot), the
/// header as AAD
pub(crate) fn old_sealed(key: &[u8; 32], seq: u64, colls: &[(&str, Vec<(String, Value)>)]) -> Vec<u8> {
    let d = |c: &str| crypto::blake3::derive_key(c, key);
    let mut out = Vec::from(&b"BCE1"[..]);
    out.extend_from_slice(&d("jflib datastore 1 key id")[..16]);
    out.extend_from_slice(&seq.to_le_bytes());
    let nonce = [9u8; 24];
    let sealed = crypto::aead::x_seal(&d("jflib datastore 1 snapshot"), &nonce, &out[..28], &old_snapshot(seq, colls));
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&sealed);
    out
}

/// the names in a folder, sorted -- the run stops when it cannot be listed (an empty list would
/// pass every check that a file is gone)
pub(crate) fn files_of(dir: &str) -> Vec<String> {
    let Some(list) = plat::fs::read_dir(dir) else { panic!("coretest: {} cannot be listed", dir) };
    let mut f: Vec<String> = list.into_iter().map(|e| e.name).collect();
    f.sort();
    f
}

/// a store of 0.2.2 (a snapshot and a log after it) is converted at its first open
fn legacy_plain(t: &mut T) {
    let dir = tmp("store-legacy");
    let _ = plat::fs::mkdir_private(&dir);
    let snap = old_snapshot(3, &[("jobs", alloc::vec![(String::from("a"), rec(1)), (String::from("b"), rec(2))]), ("users", alloc::vec![(String::from("u1"), rec(3))])]);
    let _ = plat::write_file(&plat::fs::join(&dir, "snap-0000000000000003.bcs"), &snap);
    let mut log = raw_frame(b"BCW1", 4, br#"[["put","jobs","c",{"n":4}]]"#);
    log.extend(raw_frame(b"BCW1", 5, br#"[["del","jobs","a"]]"#));
    let _ = plat::write_file(&plat::fs::join(&dir, "wal-0000000000000004.log"), &log);
    {
        let s = Store::open_with(&dir, opts());
        // (the log's put by its id and value: {"n":4})
        let c4 = Value::object([("n", Value::u64(4))]);
        t.check("legacy: converted", s.as_ref().is_ok_and(|s| s.recovery().migrated && s.seq() == 5 && s.count("jobs") == 2 && s.get("jobs", "b") == Some(rec(2)) && s.get("jobs", "c") == Some(c4.clone()) && s.get("users", "u1") == Some(rec(3)) && s.get("jobs", "a").is_none()));
        t.eq("legacy: the old files are gone", files_of(&dir), alloc::vec![String::from("LOCK"), String::from("data.jfs"), String::from("wal.log")]);
        if let Ok(s) = s {
            t.check("legacy: and it writes", s.put("jobs", "d", rec(5)).is_ok());
        }
    }
    // the whole converted store after the reopen: every id and value of both collections
    let jobs = alloc::vec![(String::from("b"), rec(2)), (String::from("c"), Value::object([("n", Value::u64(4))])), (String::from("d"), rec(5))];
    t.check("legacy: once", Store::open_with(&dir, opts()).is_ok_and(|s| !s.recovery().migrated && s.seq() == 6 && s.list("jobs") == jobs && s.list("users") == [(String::from("u1"), rec(3))]));
    rm(&dir);
    // only a log, and a page file left half written by a conversion that was cut off
    let dir = tmp("store-legacy-log");
    let _ = plat::fs::mkdir_private(&dir);
    let mut log = Vec::new();
    for i in 1..=3u64 {
        log.extend(raw_frame(b"BCW1", i, format!("[[\"put\",\"c\",\"{i}\",{{\"n\":{i}}}]]").as_bytes()));
    }
    // (both written, or the check would be of a log alone)
    let made = plat::write_file(&plat::fs::join(&dir, "wal-0000000000000001.log"), &log) && plat::write_file(&data_of(&dir), &[0x5au8; 5000]);
    t.check("legacy: only a log, after an interrupted conversion", made && Store::open_with(&dir, opts()).is_ok_and(|s| s.recovery().migrated && s.count("c") == 3 && s.seq() == 3 && s.check().is_ok()));
    rm(&dir);
}

/// a sealed store of 0.2.2: its key converts it (sealed again), another key does not touch it
fn legacy_sealed(t: &mut T) {
    let dir = tmp("store-legacy-sealed");
    let _ = plat::fs::mkdir_private(&dir);
    let key = [6u8; 32];
    let logk = crypto::blake3::derive_key("jflib datastore 1 log", &key);
    let snap = old_sealed(&key, 2, &[("secrets", (0..2).map(|i| (format!("s{i}"), secret_rec(i))).collect())]);
    let _ = plat::write_file(&plat::fs::join(&dir, "snap-0000000000000002.bcs"), &snap);
    let mut aad = Vec::from(&b"BCW2"[..]);
    aad.extend_from_slice(&3u64.to_le_bytes());
    let body = format!("[[\"put\",\"secrets\",\"s2\",{}]]", agent_core::json::stringify(&secret_rec(2)).unwrap_or_default());
    let mut payload = Vec::from(&[8u8; 24][..]);
    payload.extend(crypto::aead::x_seal(&logk, &[8u8; 24], &aad, body.as_bytes()));
    let _ = plat::write_file(&plat::fs::join(&dir, "wal-0000000000000003.log"), &raw_frame(b"BCW2", 3, &payload));
    t.check("legacy sealed: another key converts nothing", matches!(Store::open_encrypted(&dir, opts(), &[7u8; 32]), Err(StoreError::Key(_))) && files_of(&dir).iter().any(|f| f.starts_with("snap-")));
    t.check("legacy sealed: in the clear neither", matches!(Store::open_with(&dir, opts()), Err(StoreError::Key(_))));
    t.check("legacy sealed: its key converts it", Store::open_encrypted(&dir, opts(), &key).is_ok_and(|s| s.recovery().migrated && s.encrypted() && s.count("secrets") == 3 && s.get("secrets", "s2") == Some(secret_rec(2))));
    t.check("legacy sealed: sealed again, nothing in the clear", holds(&dir, b"Geheimnis") == Some(false) && plat::read_file(&data_of(&dir)).is_some_and(|b| b.starts_with(b"JFE1")));
    rm(&dir);
}

/// vacuum writes the page file anew without its free pages; a data.new left by a crash goes
fn vacuum(t: &mut T) {
    let dir = tmp("store-vacuum");
    let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
    let _ = s.write(|_, tx| {
        for i in 0..3000u64 {
            tx.put("m", &format!("r{:04}", i), Value::object([("n", Value::u64(i)), ("pad", Value::string("z".repeat(250)))]));
        }
        Ok::<(), StoreError>(())
    });
    let _ = s.add_index("m", "n", Index::field("n"));
    let _ = s.compact();
    let (full, _) = s.pages();
    let _ = s.write(|_, tx| {
        for i in 100..3000u64 {
            tx.delete("m", &format!("r{:04}", i));
        }
        Ok::<(), StoreError>(())
    });
    let _ = s.compact();
    let (before, free) = s.pages();
    let v = s.vacuum();
    let (after, free2) = s.pages();
    t.check(&format!("vacuum: {full} pages, {before} with {free} free after deletes, {after} after vacuum"), v.is_ok() && free > 0 && free2 == 0 && after * 4 < full && s.count("m") == 100 && s.find("m", "n", &Key::from(50u64)).is_ok_and(|r| r.len() == 1) && s.check().is_ok());
    t.check("vacuum: it writes on", s.put("m", "x", rec(1)).is_ok());
    drop(s);
    t.check("vacuum: (a data.new left behind)", plat::write_file(&plat::fs::join(&dir, "data.new"), b"half a vacuum"));
    t.check("vacuum: a data.new left behind goes", Store::open_with(&dir, opts()).is_ok_and(|s| s.count("m") == 101 && s.check().is_ok()) && !files_of(&dir).contains(&String::from("data.new")));
    rm(&dir);
}

/// ids up to 1000 bytes, names up to 255, index entries up to 1 KiB
fn limits(t: &mut T) {
    let dir = tmp("store-limits");
    let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
    t.check("limits: an id of 1000 bytes", s.put("c", &"i".repeat(1000), rec(1)).is_ok() && s.get("c", &"i".repeat(1000)) == Some(rec(1)));
    t.check("limits: an id of 1001 bytes is too large", matches!(s.put("c", &"i".repeat(1001), rec(1)), Err(StoreError::TooLarge)));
    t.check("limits: a collection name of 256 bytes is too large", matches!(s.put(&"c".repeat(256), "a", rec(1)), Err(StoreError::TooLarge)) && matches!(s.add_index("c", &"n".repeat(256), Index::field("x")), Err(StoreError::TooLarge)));
    let _ = s.add_index("c", "name", Index::field("name"));
    let named = |n: usize| Value::object([("name", Value::string("n".repeat(n)))]);
    // a text of 8 MiB, a value inside 32 arrays or objects
    let nested = |n: usize| (0..n).fold(Value::u64(1), |v, _| Value::Array(alloc::vec![v]));
    t.check("limits: a text of 8 MiB", s.put("big", "s", Value::string("s".repeat(8 << 20))).is_ok() && s.get("big", "s").is_some_and(|v| v.as_str().is_some_and(|x| x.len() == 8 << 20)));
    t.check("limits: one byte more is too large", matches!(s.put("big", "t", Value::string("s".repeat((8 << 20) + 1))), Err(StoreError::TooLarge)));
    t.check("limits: a value inside 32 arrays", s.put("big", "d", nested(32)).is_ok() && s.get("big", "d") == Some(nested(32)));
    t.check("limits: inside 33 it is too large", matches!(s.put("big", "e", nested(33)), Err(StoreError::TooLarge)));
    // (an entry of 1 KiB: its mark, the key's type mark and end, the key, the id of one byte)
    t.check("limits: a text key and its id of 1020 bytes", s.put("c", "a", named(1019)).is_ok() && s.find("c", "name", &Key::from("n".repeat(1019))).is_ok_and(|r| r.len() == 1));
    t.check("limits: a text key and its id of 1021 bytes are too large", matches!(s.put("c", "b", named(1020)), Err(StoreError::TooLarge)) && s.get("c", "b").is_none());
    drop(s);
    rm(&dir);
}

/// a transaction sees the records as they are before it, through its indexes too
fn view(t: &mut T) {
    let dir = tmp("store-view");
    let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
    let _ = s.put("c", "a", rec(1));
    let _ = s.put("c", "b", rec(2));
    let _ = s.add_index("c", "n", Index::field("n").unique());
    let mut seen = Vec::new();
    let r = s.write(|view, tx| {
        // (two more and one less: the count after the commit is another than the view's)
        tx.put("c", "c", rec(3));
        tx.put("c", "d", rec(4));
        tx.delete("c", "a");
        seen.push(view.get("c", "a")? == Some(rec(1)));
        seen.push(view.contains("c", "b")? && !view.contains("c", "c")?);
        seen.push(view.count("c") == 2 && view.ids("c")? == ["a", "b"]);
        seen.push(view.find_one("c", "n", &Key::from(2u64))?.is_some_and(|(id, _)| id == "b"));
        // (both match: the limit of 1 leaves exactly the last)
        seen.push(view.range("c", "n", .., Order::Desc, 1)? == [(String::from("b"), rec(2))]);
        seen.push(view.list("c")? == [(String::from("a"), rec(1)), (String::from("b"), rec(2))]);
        // a scan whose callback reads through the view too; it sees a and b, not c
        let (mut inner, mut visited) = (true, Vec::new());
        view.scan("c", core::ops::Bound::Unbounded, |id, _| {
            inner &= view.get("c", id).is_ok_and(|v| v.is_some());
            visited.push(String::from(id));
            true
        })?;
        seen.push(inner && visited == ["a", "b"]);
        Ok::<(), StoreError>(())
    });
    t.check("view: the records before the transaction", r.is_ok() && seen.iter().all(|&x| x) && s.count("c") == 3 && s.get("c", "a").is_none() && s.get("c", "c") == Some(rec(3)));
    // (a change recorded before the error is not written)
    let seq = s.seq();
    let e = s.write(|view, tx| {
        tx.put("c", "pending", rec(9));
        view.find("c", "nope", &Key::from(1u64))?;
        Ok::<(), StoreError>(())
    });
    t.check("view: its errors end the transaction", matches!(e, Err(StoreError::NoIndex(_))) && s.get("c", "pending").is_none() && s.seq() == seq);
    // Store::scan lets go of the lock between its chunks: its callback may use the store
    let _ = s.write(|_, tx| {
        for i in 0..1000u64 {
            tx.put("many", &format!("m{i:04}"), rec(i));
        }
        Ok::<(), StoreError>(())
    });
    let (mut n, mut fine, mut put, mut seen) = (0, true, false, Vec::new());
    let r = s.scan("many", core::ops::Bound::Unbounded, |id, v| {
        n += 1;
        seen.push(String::from(id));
        fine &= s.get("many", id).as_ref() == Some(v);
        if n == 300 {
            put = s.put("many", "m9999", rec(9)).is_ok();
        }
        true
    });
    t.check("view: a put from a scan's callback", put && s.get("many", "m9999") == Some(rec(9)));
    // (a record written during the scan may or may not be seen)
    // every id once, in order; m9999 at the end or not at all
    let mut want: Vec<String> = (0..1000u64).map(|i| format!("m{i:04}")).collect();
    if seen.len() == 1001 {
        want.push(String::from("m9999"));
    }
    t.check(&format!("view: a scan whose callback uses the store ({n} records)"), r.is_ok() && fine && seen == want);
    drop(s);
    rm(&dir);
}

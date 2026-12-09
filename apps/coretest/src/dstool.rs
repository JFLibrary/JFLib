// dstool -- lib/datastore killed at any moment (tools/ds_crash.py drives it)
//
//   coretest --ds-crash-child DIR SEED [--key] [--snap BYTES]
//       commits deterministic transactions (transaction k is a function of SEED and k; each
//       keeps k in the record c/k, since index changes take seqs of their own) for as long as
//       it lives, with checkpoints, vacuums, an index dropped and built again (and rekeys with
//       --key), and prints "ok <k>" for every one that returned
//   coretest --ds-crash-verify DIR SEED LAST [--key]
//       opens the store: its count is LAST or LAST + 1 (the transaction in flight may have
//       landed), its records and every stored index (entries and definition) equal the model
//       recomputed from SEED -- else it stops before it adds any index again -- it writes on (a
//       checkpoint), and then every page of the current trees and both meta slots check out

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use agent_core::json::Value;
use datastore::{Index, Key, Options, Order, Store, StoreError, View};

const KEY: [u8; 32] = [0x42; 32];

struct Rng(u64);

impl Rng {
    fn next(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n.max(1)
    }
}

/// the changes of transaction k
fn txn(seed: u64, k: u64) -> Vec<(String, Option<Value>)> {
    let mut r = Rng((seed ^ k.wrapping_mul(0x9e37_79b9_7f4a_7c15)) | 1);
    let mut out = Vec::new();
    for _ in 0..1 + r.next(4) {
        let mut id = format!("k{:05}", r.next(4000));
        if r.next(20) == 0 {
            id.push_str(&"-".repeat(r.next(300) as usize));
        }
        if r.next(4) == 0 {
            out.push((id, None));
            continue;
        }
        let len = match r.next(10) {
            0 | 1 => 1000 + r.next(7000),
            2..=4 => 300 + r.next(500),
            _ => r.next(80),
        } as usize;
        let tags: Vec<Value> = (0..r.next(3)).map(|_| Value::string(format!("t{}", r.next(8)))).collect();
        let v = Value::object([("uid", Value::string(id.clone())), ("n", Value::u64(r.next(50))), ("tag", Value::Array(tags)), ("s", Value::string("s".repeat(len)))]);
        out.push((id, Some(v)));
    }
    out
}

fn open(dir: &str, key: bool, snap: u64) -> Result<Store, StoreError> {
    let o = Options { snapshot_bytes: snap, cache_bytes: 256 << 10, ..Options::default() };
    if key {
        Store::open_encrypted(dir, o, &KEY)
    } else {
        Store::open_with(dir, o)
    }
}

/// what failed in a crash child's transaction: the store, or the record c/k
enum Fail {
    Store(StoreError),
    Marker(String),
}

impl From<StoreError> for Fail {
    fn from(e: StoreError) -> Fail {
        Fail::Store(e)
    }
}

/// the transactions the record c/k says the store holds (none before the first), read through
/// a view: a read that fails is an error, not a start at 0; a record that holds no number too
fn marker(view: &View<'_>) -> Result<u64, Fail> {
    match view.get("c", "k")? {
        None => Ok(0),
        Some(v) => v.as_u64().ok_or_else(|| Fail::Marker(format!("the record c/k holds {:?}, not a number of transactions", v))),
    }
}

/// marker() of a store (a transaction without changes writes nothing)
fn count(s: &Store) -> Result<u64, String> {
    let mut n = 0;
    s.write(|view, _| {
        n = marker(view)?;
        Ok::<(), Fail>(())
    })
    .map_err(|e| match e {
        Fail::Store(e) => format!("reading c/k: {e}"),
        Fail::Marker(m) => m,
    })?;
    Ok(n)
}

fn indexes(s: &Store) -> Result<(), StoreError> {
    s.add_index("m", "n", Index::field("n"))?;
    s.add_index("m", "tag", Index::field("tag"))?;
    s.add_index("m", "uid", Index::field("uid").unique())
}

fn say(s: &str) {
    plat::write_stdout(s.as_bytes());
}

fn args_after(flag: &str) -> Vec<String> {
    plat::args().into_iter().skip_while(|a| a != flag).skip(1).collect()
}

pub fn crash_child() -> i32 {
    let a = args_after("--ds-crash-child");
    // (a folder, not a flag: "--x" there is a missing argument)
    let (Some(dir), Some(seed)) = (a.first().filter(|d| !d.starts_with("--")), a.get(1).and_then(|s| s.parse::<u64>().ok())) else { return 2 };
    let key = a.iter().any(|x| x == "--key");
    // --snap: the default only when it is not given (a wrong one is no run of that threshold)
    let snap = match (a.iter().any(|x| x == "--snap"), plat::arg_value("--snap").map(|s| s.parse::<u64>())) {
        (false, _) => 64 << 10,
        (true, Some(Ok(n))) => n,
        (true, _) => {
            say("error: --snap needs a number of bytes\n");
            return 2;
        }
    };
    let s = match open(dir, key, snap) {
        Ok(s) => s,
        Err(e) => {
            say(&format!("error: open: {e}\n"));
            return 1;
        }
    };
    if let Err(e) = indexes(&s) {
        say(&format!("error: indexes: {e}\n"));
        return 1;
    }
    loop {
        // the next transaction from the marker, read in the same transaction that writes it
        let mut k = 0;
        let r = s.write(|view, tx| {
            k = marker(view)? + 1;
            for (id, v) in txn(seed, k) {
                match v {
                    Some(v) => tx.put("m", &id, v),
                    None => tx.delete("m", &id),
                }
            }
            tx.put("c", "k", Value::u64(k));
            Ok::<(), Fail>(())
        });
        match r {
            Ok(_) => say(&format!("ok {k}\n")),
            Err(Fail::Store(e)) => {
                say(&format!("error: transaction {k}: {e}\n"));
                return 1;
            }
            Err(Fail::Marker(m)) => {
                say(&format!("error: {m}\n"));
                return 1;
            }
        }
        let step = match k {
            k if k % 499 == 0 => s.vacuum(),
            k if k % 307 == 0 => s.drop_index("m", "tag").and_then(|_| s.add_index("m", "tag", Index::field("tag"))),
            k if key && k % 701 == 0 => s.rekey(Some(&KEY)),
            k if k % 97 == 0 => s.compact(),
            _ => Ok(()),
        };
        if let Err(e) = step {
            say(&format!("error: after transaction {k}: {e}\n"));
            return 1;
        }
    }
}

fn ids_where(m: &BTreeMap<String, Value>, f: impl Fn(&Value) -> bool) -> Vec<String> {
    m.iter().filter(|(_, v)| f(v)).map(|(k, _)| k.clone()).collect()
}

/// the indexes in `present` against the model (`when` names the moment in what is wrong)
fn compare(s: &Store, m: &BTreeMap<String, Value>, touched: &BTreeSet<String>, present: &[String], when: &str, bad: &mut Vec<String>) {
    let has = |n: &str| present.iter().any(|x| x == n);
    // (an index that fails to read is a failure, never an empty result)
    let mut same = |what: String, r: Result<Vec<(String, Value)>, StoreError>, want: Vec<String>| match r {
        Ok(v) if v.iter().map(|(i, _)| i).eq(want.iter()) => {}
        Ok(_) => bad.push(format!("{when}: {what}")),
        Err(e) => bad.push(format!("{when}: {what}: {e}")),
    };
    let tagged = |v: &Value, tag: &str| v.get("tag").and_then(Value::as_array).is_some_and(|a| a.iter().any(|x| x.as_str() == Some(tag)));
    if has("n") {
        for n in 0..50u64 {
            same(format!("index n, key {n}"), s.find("m", "n", &Key::from(n)), ids_where(m, |v| v.get("n").and_then(Value::as_u64) == Some(n)));
        }
    }
    if has("tag") {
        for t in 0..8 {
            let tag = format!("t{t}");
            same(format!("index tag, key {tag}"), s.find("m", "tag", &Key::from(tag.as_str())), ids_where(m, |v| tagged(v, &tag)));
        }
    }
    // the whole of n and tag, in key order: an entry beside the right ones, also for a key no
    // generated transaction uses, shows as one too many
    if has("n") {
        let mut want: Vec<(u64, &String)> = m.iter().filter_map(|(id, v)| v.get("n").and_then(Value::as_u64).map(|n| (n, id))).collect();
        want.sort();
        same(String::from("index n, all of it"), s.range("m", "n", .., Order::Asc, usize::MAX), want.into_iter().map(|(_, id)| id.clone()).collect());
    }
    if has("tag") {
        let mut want: Vec<(String, &String)> = Vec::new();
        for (id, v) in m {
            let mut tags: Vec<String> = v.get("tag").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            tags.sort();
            tags.dedup();
            want.extend(tags.into_iter().map(|t| (t, id)));
        }
        want.sort();
        same(String::from("index tag, all of it"), s.range("m", "tag", .., Order::Asc, usize::MAX), want.into_iter().map(|(_, id)| id.clone()).collect());
    }
    if has("uid") {
        for id in m.keys() {
            same(format!("index uid, key {id}"), s.find("m", "uid", &Key::from(id.as_str())), alloc::vec![id.clone()]);
        }
        // the whole of uid, in key order (uid is the id): a stale key left beside a record's
        // right one shows as one entry too many
        same(String::from("index uid, all of it"), s.range("m", "uid", .., Order::Asc, usize::MAX), m.keys().cloned().collect());
    }
    // find and range read the records an index names and pass over an id without one: count_key
    // counts the entries themselves, so one left for a deleted record shows there
    let mut count = |what: String, r: Result<usize, StoreError>, want: usize| match r {
        Ok(n) if n == want => {}
        Ok(n) => bad.push(format!("{when}: {what}: {n} entries for {want}")),
        Err(e) => bad.push(format!("{when}: {what}: {e}")),
    };
    if has("n") {
        for n in 0..50u64 {
            count(format!("index n, entries of key {n}"), s.count_key("m", "n", &Key::from(n)), m.values().filter(|v| v.get("n").and_then(Value::as_u64) == Some(n)).count());
        }
    }
    if has("tag") {
        for t in 0..8 {
            let tag = format!("t{t}");
            count(format!("index tag, entries of key {tag}"), s.count_key("m", "tag", &Key::from(tag.as_str())), m.values().filter(|v| tagged(v, &tag)).count());
        }
    }
    if has("uid") {
        for id in touched {
            count(format!("index uid, entries of key {id}"), s.count_key("m", "uid", &Key::from(id.as_str())), m.contains_key(id) as usize);
        }
    }
}

pub fn crash_verify() -> i32 {
    let a = args_after("--ds-crash-verify");
    let (Some(dir), Some(seed), Some(last)) = (a.first().filter(|d| !d.starts_with("--")), a.get(1).and_then(|s| s.parse::<u64>().ok()), a.get(2).and_then(|s| s.parse::<u64>().ok())) else { return 2 };
    match verify_dir(dir, seed, last, a.iter().any(|x| x == "--key")) {
        Ok(line) => {
            say(&format!("{line}\n"));
            0
        }
        Err(line) => {
            say(&format!("FAIL {line}\n"));
            1
        }
    }
}

/// the probes of the stored definitions: ids and values no transaction writes, a value of its
/// own for each field (an index on another field must not find the probe by chance)
const PROBE: &str = "~probe";
const PROBE_UID: &str = "~probe-uid";
const PROBE_TAG: &str = "~probe-tag";
const PROBE_N: u64 = 9999;

/// verify the store in dir against the model of SEED up to LAST -> the line to print (Err: what
/// is wrong); coretest's datastore group runs it on stores made wrong on purpose
pub(crate) fn verify_dir(dir: &str, seed: u64, last: u64, key: bool) -> Result<String, String> {
    let s = open(dir, key, 64 << 10).map_err(|e| format!("open: {e}"))?;
    let seq = count(&s)?;
    if seq < last || seq > last + 1 {
        return Err(format!("transaction {seq}, the child confirmed {last}"));
    }
    let mut m: BTreeMap<String, Value> = BTreeMap::new();
    // every id a transaction touched, the deleted ones too
    let mut touched: BTreeSet<String> = BTreeSet::new();
    for k in 1..=seq {
        for (id, v) in txn(seed, k) {
            touched.insert(id.clone());
            match v {
                Some(v) => m.insert(id, v),
                None => m.remove(&id),
            };
        }
    }
    let mut bad = Vec::new();
    // the child added the indexes before its first transaction and drops only tag, between
    // drop_index and add_index after a transaction k with k % 307 == 0 (vacuum's 499 comes
    // first): they must be there before indexes() could build them anew
    if seq > 0 {
        let names = s.index_names("m");
        let tag_may_miss = seq % 307 == 0 && seq % 499 != 0;
        for n in ["n", "uid", "tag"] {
            if !(n == "tag" && tag_may_miss) && !names.iter().any(|x| x == n) {
                bad.push(format!("index {n} lost"));
            }
        }
    }
    if s.count("m") != m.len() {
        bad.push(format!("count {} for {}", s.count("m"), m.len()));
    }
    let list = s.list("m");
    if list.len() != m.len() || list.iter().zip(m.iter()).any(|((a, x), (b, y))| a != b || x != y) {
        bad.push(String::from("the records differ from the model"));
    }
    // the stored indexes first, as the open found them (an Index::field is kept up to date
    // without add_index): indexes() would build one with another definition anew
    let present = s.index_names("m");
    compare(&s, &m, &touched, &present, "stored", &mut bad);
    if !bad.is_empty() {
        // before the probes write anything: the store stays as it was found (ds_crash.py --keep)
        return Err(format!("seq {seq}: {}", bad.join("; ")));
    }
    // their definitions, which entries alone do not show (an empty collection gives every
    // definition the same nothing): a probe that only the right ones find, a second one with its
    // uid that a unique uid refuses -- both gone again before indexes()
    check_definitions(&s, &present, &mut bad);
    if !bad.is_empty() {
        // before indexes() could build a wrong index anew: the store stays as it was found
        // (ds_crash.py --keep)
        return Err(format!("seq {seq}: {}", bad.join("; ")));
    }
    if let Err(e) = indexes(&s) {
        bad.push(format!("indexes: {e}"));
    }
    // and all three after indexes() (tag built anew when it was gone)
    compare(&s, &m, &touched, &s.index_names("m"), "after add_index", &mut bad);
    // a checkpoint before check(): an open that fell back past a meta page torn while it was
    // written (its log goes on) leaves that slot as it is until the next meta page -- a crash
    // the store survived, which the checkpoint writes over; check() then reads the trees and
    // the free list of the new meta page and both slots
    if let Err(e) = s.compact() {
        bad.push(format!("compact: {e}"));
    }
    if let Err(e) = s.check() {
        bad.push(format!("check: {e}"));
    }
    if bad.is_empty() {
        let r = s.recovery();
        Ok(format!("verified seq {seq} ({} records, {} frames replayed, {} bytes cut)", m.len(), r.frames_replayed, r.truncated_bytes))
    } else {
        Err(format!("seq {seq}: {}", bad.join("; ")))
    }
}

/// the stored definitions of the indexes in `present`, by what they find of a probe record
fn check_definitions(s: &Store, present: &[String], bad: &mut Vec<String>) {
    let has = |n: &str| present.iter().any(|x| x == n);
    let probe = |uid: &str, n: u64, tag: &str| Value::object([("uid", Value::string(uid)), ("n", Value::u64(n)), ("tag", Value::Array(alloc::vec![Value::string(tag)])), ("s", Value::string(""))]);
    if let Err(e) = s.put("m", PROBE, probe(PROBE_UID, PROBE_N, PROBE_TAG)) {
        bad.push(format!("probe: {e}"));
        return;
    }
    let only_probe = |r: Result<Vec<(String, Value)>, StoreError>| r.is_ok_and(|r| r.len() == 1 && r[0].0 == PROBE);
    if has("n") && !only_probe(s.find("m", "n", &Key::from(PROBE_N))) {
        bad.push(String::from("stored: index n does not index the field n"));
    }
    if has("tag") && !only_probe(s.find("m", "tag", &Key::from(PROBE_TAG))) {
        bad.push(String::from("stored: index tag does not index the field tag"));
    }
    if has("uid") && !only_probe(s.find("m", "uid", &Key::from(PROBE_UID))) {
        bad.push(String::from("stored: index uid does not index the field uid"));
    }
    // n and tag take duplicates: a second probe with the same n and tag and another uid
    let same = format!("{PROBE}-same");
    match s.put("m", &same, probe(&format!("{PROBE_UID}-same"), PROBE_N, PROBE_TAG)) {
        Ok(_) => {
            let _ = s.delete("m", &same);
        }
        Err(StoreError::Conflict(why)) => bad.push(format!("stored: index n or tag is unique ({why})")),
        Err(e) => bad.push(format!("probe: {e}")),
    }
    if has("uid") {
        // the same uid, another n and tag: only uniqueness on uid can refuse it
        let twin = format!("{PROBE}-twin");
        match s.put("m", &twin, probe(PROBE_UID, PROBE_N + 1, &format!("{PROBE_TAG}-twin"))) {
            Err(StoreError::Conflict(_)) => {}
            Ok(_) => {
                bad.push(String::from("stored: index uid is not unique"));
                let _ = s.delete("m", &twin);
            }
            Err(e) => bad.push(format!("probe: {e}")),
        }
    }
    if let Err(e) = s.delete("m", PROBE) {
        bad.push(format!("probe: {e}"));
    }
}

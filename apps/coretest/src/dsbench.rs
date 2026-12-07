// dsbench -- lib/datastore with many records (U27):
//
//   coretest --ds-bench DIR --load [--records N]   fill a new DIR with N records (1 000 000) and an
//                                                  index
//   coretest --ds-bench DIR [--records N] [--old-store]
//                                                  open it until the first query can run (an index
//                                                  of 0.2 is built again after every open), random
//                                                  gets, finds and ranges through the index, a
//                                                  filter over all, the size on disk, the memory
//
// A folder of 0.2's files needs --old-store (0.3 converts it at the open; the build of 0.2 needs the
// flag for its own store too).  Run the two in separate processes: the memory of the second is the one of opening and
// querying; it measures the records the store holds (--records, when given, must match).  Only
// API that 0.2 has too, so the same file measures the store before U27: the results are checked
// against what the records must give (count, the hits of find and range and, after the
// measurements, their records, filter and the records it saw), not with Store::check.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use agent_core::json::Value;
use datastore::{Index, Key, Options, Order, Store, StoreError};

fn say(s: &str) {
    plat::write_stdout(s.as_bytes());
}

/// whether a folder that cannot be listed is not there yet: made here, which fails for one that
/// exists (its missing parents are made too)
fn make_new(dir: &str) -> bool {
    let up = plat::fs::parent(dir);
    let name = dir[up.len()..].trim_matches(|c| c == '/' || (cfg!(windows) && c == '\\'));
    let up = if up.is_empty() { "." } else { up };
    // the store takes no folder others may write to: owner-only, or on Windows, where only the store
    // makes one with an ACL of its own, left to it again
    !name.is_empty() && plat::mkdir(up) && plat::fs::Dir::open(up).is_some_and(|d| d.mkdir(name) && if cfg!(windows) { d.remove(name) } else { d.set_mode(name, 0o700) })
}

fn rec(i: u64) -> Value {
    Value::object([
        ("owner", Value::u64(i % 1000)),
        ("name", Value::string(format!("user number {i} with a name"))),
        ("created", Value::u64(1_700_000_000 + i)),
        ("tags", Value::Array(alloc::vec![Value::string("a"), Value::string(if i % 2 == 0 { "even" } else { "odd" })])),
    ])
}

fn ms(t0: u64) -> f64 {
    (plat::time_us() - t0) as f64 / 1000.0
}

/// VmHWM and VmRSS in MB (Linux)
fn memory() -> String {
    let status = plat::read_file("/proc/self/status").unwrap_or_default();
    let text = String::from_utf8_lossy(&status);
    let kb = |k: &str| text.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)).and_then(|n| n.parse::<f64>().ok());
    match (kb("VmHWM:"), kb("VmRSS:")) {
        (Some(h), Some(r)) => format!("peak {:.0} MB, now {:.0} MB", h / 1024.0, r / 1024.0),
        _ => String::from("-"),
    }
}

/// the size of the folder's files in MB, "?" when the folder or one of them cannot be measured
/// (a size left out would pass for a measurement)
fn disk(dir: &str) -> String {
    let Some(list) = plat::fs::read_dir(dir) else { return String::from("?") };
    let mut total = 0u64;
    for e in list {
        match plat::fs::stat(&plat::fs::join(dir, &e.name)) {
            Some(m) => total += m.size,
            None => return String::from("?"),
        }
    }
    format!("{:.0}", total as f64 / 1e6)
}

pub fn bench() -> i32 {
    let a: Vec<String> = plat::args().into_iter().skip_while(|a| a != "--ds-bench").skip(1).collect();
    // the folder first ("--load" there is a missing folder, not one to fill: ./--load names one)
    let Some(dir) = a.first().filter(|d| !d.starts_with("--")) else {
        say("ds-bench: the folder comes first: coretest --ds-bench DIR [--load] [--records N]\n");
        return 2;
    };
    // --records: a number above 0 when given (not the default for a wrong one)
    let given: Option<u64> = match (a.iter().any(|x| x == "--records"), plat::arg_value("--records")) {
        (false, _) => None,
        (true, Some(s)) if s.parse::<u64>().is_ok_and(|n| n > 0) => s.parse().ok(),
        (true, _) => {
            say("ds-bench: --records needs a number above 0\n");
            return 2;
        }
    };
    // a store that fails is no measurement
    let fail = |what: &str, e: StoreError| {
        say(&format!("ds-bench: {what}: {e}\n"));
        1
    };
    let o = Options { durable: false, ..Options::default() };
    if a.iter().any(|x| x == "--load") {
        let n = given.unwrap_or(1_000_000);
        // a new or empty folder only, checked before the open (which would convert a store of
        // 0.2 in it): records of an earlier load would stay, and this empties nothing
        match plat::fs::read_dir(dir) {
            Some(e) if e.is_empty() => {}
            Some(_) => {
                say(&format!("ds-bench: {dir} is not empty: load into a new folder\n"));
                return 2;
            }
            // no listing: not there, or there and not readable -- made here, it is new
            None if make_new(dir) => {}
            None => {
                say(&format!("ds-bench: {dir} cannot be listed or created: load into a new folder\n"));
                return 2;
            }
        }
        let t0 = plat::time_us();
        let s = match Store::open_with(dir, o) {
            Ok(s) => s,
            Err(e) => return fail("open", e),
        };
        // and again under the store's lock, which the check above did not hold: a second load
        // into the same new folder that opens after the first closed finds its records
        if s.count("u") != 0 {
            say(&format!("ds-bench: {dir} holds a store already: load into a new folder\n"));
            return 2;
        }
        for b in 0..n.div_ceil(1000) {
            let r = s.write(|_, tx| {
                for i in b * 1000..((b + 1) * 1000).min(n) {
                    tx.put("u", &format!("u{:08}", i), rec(i));
                }
                Ok::<(), StoreError>(())
            });
            if let Err(e) = r {
                return fail("write", e);
            }
        }
        if let Err(e) = s.add_index("u", "owner", Index::field("owner")).and_then(|_| s.compact()) {
            return fail("index and checkpoint", e);
        }
        say(&format!("ds-bench load: {n} records in {:.0} ms, {} MB on disk, memory {}\n", ms(t0), disk(dir), memory()));
        return 0;
    }
    // a folder with files of 0.2: 0.3 converts it at the open, or removes them after a conversion
    // cut off (and 0.2 cannot read the result), so only with --old-store -- the build of 0.2
    // needs it for its own store too
    let Some(list) = plat::fs::read_dir(dir) else {
        // (no empty folder: the open could list it, and convert what is in it)
        say(&format!("ds-bench: {dir} cannot be listed\n"));
        return 2;
    };
    let names: Vec<String> = list.into_iter().map(|e| e.name).collect();
    let old = names.iter().any(|n| (n.starts_with("snap-") && n.ends_with(".bcs")) || (n.starts_with("wal-") && n.ends_with(".log")));
    // (beside data.jfs too: a conversion cut off before it removed them, which the open finishes)
    if old && !a.iter().any(|x| x == "--old-store") {
        say(&format!("ds-bench: {dir} holds a store of 0.2, which this build would convert: pass --old-store (with a copy, for 0.3)\n"));
        return 2;
    }
    let t0 = plat::time_us();
    let s = match Store::open_with(dir, o) {
        Ok(s) => s,
        Err(e) => return fail("open", e),
    };
    let opened = ms(t0);
    let n = s.count("u") as u64;
    if n == 0 || given.is_some_and(|g| g != n) {
        say(&format!("ds-bench: {dir} holds {n} records, not {}\n", given.unwrap_or(n)));
        return 2;
    }
    if let Err(e) = s.add_index("u", "owner", Index::field("owner")) {
        return fail("add_index", e);
    }
    let ready = ms(t0);
    let mut x = 0x2545_f491_4f6c_dd1du64;
    let mut next = |m: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x % m
    };
    let t1 = plat::time_us();
    let mut hits = 0;
    for _ in 0..10_000 {
        hits += s.get("u", &format!("u{:08}", next(n))).is_some() as u32;
    }
    let get = ms(t1) * 1000.0 / 10_000.0;
    // (every id of the load is there: a miss means the store is not the one loaded)
    if hits != 10_000 {
        say(&format!("ds-bench: {hits} of 10000 gets found their record\n"));
        return 1;
    }
    // what the index must give (owner = i % 1000, a stored index that is wrong or empty is no
    // measurement): the records of an owner, and those of owners from k up
    let of_owner = |k: u64| n / 1000 + (n % 1000 > k) as u64;
    let from_owner = |k: u64| n - k * (n / 1000) - k.min(n % 1000);
    let t2 = plat::time_us();
    let mut found = 0;
    for _ in 0..200 {
        let k = next(1000);
        match s.find("u", "owner", &Key::from(k)) {
            Ok(r) if r.len() as u64 == of_owner(k) => found += r.len(),
            Ok(r) => {
                say(&format!("ds-bench: find of owner {k} gave {} records, the store must hold {}\n", r.len(), of_owner(k)));
                return 1;
            }
            Err(e) => return fail("find", e),
        }
    }
    let find = ms(t2) / 200.0;
    let t3 = plat::time_us();
    for _ in 0..1000 {
        let k = next(1000);
        match s.range("u", "owner", Key::from(k).., Order::Desc, 20) {
            Ok(r) if r.len() as u64 == from_owner(k).min(20) => {}
            Ok(r) => {
                say(&format!("ds-bench: range from owner {k} gave {} records, not {}\n", r.len(), from_owner(k).min(20)));
                return 1;
            }
            Err(e) => return fail("range", e),
        }
    }
    let range = ms(t3) * 1000.0 / 1000.0;
    let t4 = plat::time_us();
    let mut visited = 0u64;
    let matched = s
        .filter("u", |_, v| {
            visited += 1;
            v.get("owner").and_then(Value::as_u64) == Some(7)
        })
        .len();
    let filter = ms(t4);
    let mem = memory();
    // filter leaves a damaged page out (and stops at a read that fails): it must have seen every
    // record, and its result must be what the records give (owner i % 1000), else nothing was
    // measured
    let want = n / 1000 + (n % 1000 > 7) as u64;
    if visited != n || matched as u64 != want {
        say(&format!("ds-bench: filter saw {visited} of {n} records and found {matched}, the store must hold {want}\n"));
        return 1;
    }
    // the records behind the hit counts, after everything was measured: find gives the ids of
    // each owner (two owners' entries swapped give the same counts), range from a key the
    // highest owners first, each with its ids from the last
    let ids = |k: u64| (0..of_owner(k)).map(move |j| format!("u{:08}", j * 1000 + k));
    for k in 0..1000 {
        match s.find("u", "owner", &Key::from(k)) {
            Ok(r) if r.iter().map(|(id, _)| id.clone()).eq(ids(k)) && r.iter().all(|(_, v)| v.get("owner").and_then(Value::as_u64) == Some(k)) => {}
            Ok(_) => {
                say(&format!("ds-bench: find of owner {k} gave other records than the store must hold\n"));
                return 1;
            }
            Err(e) => return fail("find", e),
        }
    }
    for k in (0..1000u64).step_by(37) {
        let want: Vec<String> = (k..1000).rev().flat_map(|o| ids(o).rev()).take(20).collect();
        match s.range("u", "owner", Key::from(k).., Order::Desc, 20) {
            Ok(r) if r.iter().map(|(id, _)| id).eq(want.iter()) => {}
            Ok(_) => {
                say(&format!("ds-bench: range from owner {k} gave other records than the store must hold\n"));
                return 1;
            }
            Err(e) => return fail("range", e),
        }
    }
    say(&format!(
        "ds-bench query: {n} records: open {opened:.0} ms, ready to query {ready:.0} ms; get {get:.1} us ({hits} of 10000); find {find:.2} ms ({} records each); range of 20 {range:.0} us; filter over all {filter:.0} ms ({matched}); {} MB on disk; memory {}\n",
        found / 200,
        disk(dir),
        mem
    ));
    0
}

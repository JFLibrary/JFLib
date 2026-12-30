// store3 -- lib/datastore after the review of U27a: a conversion of 0.2.2 cut off is done again
// (the old files stay); a damaged frame length is damage, not a torn end; a page file without a
// meta page is kept as data.bad and the store starts again from a log that begins after a
// checkpoint; the checkpoint before stays readable after a truncating one; data.new alone is
// renamed; a repair without a meta page refuses another key before it touches a file; the
// replay of a repair goes over a damaged page; a transaction the open could not read again is
// refused; a scan in chunks of bytes; a damaged catalog repaired; a damaged magic or key id of
// the newest meta page is refused; check() reads the disk, not the cache, and the meta slots; a
// stored Index::by is not taken when its check fails; the length of an index definition; a
// data.jfs lost with a log after a checkpoint; a torn meta page of add_index falls back; a
// record of 0.2.2 over 16 MiB; add_index over damage; an emptied or small damaged meta slot; a
// repair cut off in its replay; check() of the free list and the active slot; vacuum and rekey
// write their meta page into both slots; a sealed store of 0.2.2 without a snapshot that checks
// the key (its log checks it, the files a repair could not use are kept as .bad); check() of an
// older meta page in the active slot; a log whose emptying after drop_index was cut off; the
// files of 0.2.2 to keep, named before the conversion's meta page; check() of another meta page of
// the current generation; a frame of the other kind in a store whose kind is known; an empty
// collection gone from the catalog with its last index; the crash verifier (dstool.rs) against
// stored index definitions that are wrong; an open of two different meta pages of one
// generation; the pages of an index build that failed in a repair go back to the free ones; the
// index entries of a transaction and of the overlays are bounded, not by the log's size (also a
// delete's, also an Index::by added again); two different meta pages of one generation with
// the same seq or without wal.log; the replay of a log written with a larger threshold; a
// damaged newest slot without wal.log after the first generation; a tie repaired; a unique key
// kept by a record the transaction changes elsewhere; the replay of a repair bounded too; a kept
// page file's name taken in another case; a log of 0.2.2 whose first frame shows its kind; a
// repair's replay over a damaged overflow chain; check() of index entries against the records;
// files whose checks hold and whose content does not (forge): index entries no record's keys
// hold, keys that are not their record's, a free list with a page in use; a snapshot of 0.2.2 whose
// magic or key id is damaged, or that is cut to four bytes; the files of 0.2.2 kept when a conversion
// leaves records out, the converted records or their free list are damaged or the page file is lost;
// a record that is no JSON, or it or its id no UTF-8, behind checks that hold

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use agent_core::json::Value;
use datastore::{Index, Key, Options, Store, StoreError};

use crate::store::{opened, opts, raw_frame, rec, rm, secret_rec, tmp};
use crate::store2::{data_of, files_of, old_sealed, old_snapshot};
use crate::T;

pub fn run(t: &mut T) {
    migration_cut(t);
    empty_page_file(t);
    torn_frameless(t, None);
    torn_frameless(t, Some([9u8; 32]));
    frame_length(t);
    log_after_checkpoint(t);
    meta_before(t);
    new_file_alone(t);
    repair_other_key(t);
    replay_over_damage(t);
    big_transaction(t);
    scan_bytes(t);
    damaged_catalog(t);
    newest_meta_unreadable(t, None);
    newest_meta_unreadable(t, Some([6u8; 32]));
    check_disk(t);
    attach_checked(t);
    spec_length(t);
    migrate_big_record(t);
    index_over_damage(t);
    meta_emptied(t);
    small_damaged(t);
    repair_cut_off(t);
    check_disk_slots(t);
    emptied_store(t);
    zeroed_slots_kept(t);
    replaced_overflow(t);
    repair_older_slot(t);
    first_checkpoint_zeroed(t);
    migrate_untouched(t);
    legacy_kept_on_damage(t);
    first_slot_only(t);
    lost_drop(t);
    no_second_migration(t);
    done_drop_damaged(t);
    lost_drop_long_key(t);
    generation_flipped(t);
    rewrite_slots(t, false);
    rewrite_slots(t, true);
    legacy_unconfirmed_key(t, false);
    legacy_unconfirmed_key(t, true);
    check_active_slot(t);
    stale_mark(t);
    legacy_keep_after_crash(t);
    legacy_keep_rename_fails(t);
    same_generation_slot(t);
    frame_kind(t);
    empty_collection_dropped(t);
    crash_verify_definitions(t);
    same_generation_open(t);
    failed_build_freed(t);
    index_entry_budget(t);
    conflict_cases(t);
    replay_bound(t);
    no_log_later_generation(t);
    tie_repair_rebuilds(t);
    unique_kept_by_changed(t);
    replay_bound_repair(t);
    bad_name_any_case(t);
    legacy_kind_in_segment(t);
    replay_over_damaged_chain(t);
    index_entries_checked(t);
    legacy_kept_on_lossy_repair(t);
    legacy_snapshot_head(t);
    legacy_kept_on_restart(t);
    forged_record(t);
    forged_id(t);
    forged_names(t);
    legacy_kept_on_bad_free_list(t);
    forged_index(t);
    forged_free(t);
}

fn wal_of(dir: &str) -> String {
    plat::fs::join(dir, "wal.log")
}

/// flip a bit of a file at `at` (the store closed)
fn flip(path: &str, at: usize) -> bool {
    let mut b = plat::read_file(path).unwrap_or_default();
    if b.len() <= at {
        return false;
    }
    b[at] ^= 0x10;
    plat::write_file(path, &b)
}

/// the offset of a leaf page (kind 1) that holds `needle` in a page file in the clear (a key may
/// also be a separator in a branch, whose damage would take all below it)
fn leaf_with(path: &str, needle: &[u8]) -> Option<usize> {
    let b = plat::read_file(path)?;
    let mut from = 0;
    while let Some(k) = b.get(from..)?.windows(needle.len()).position(|w| w == needle) {
        let page = (from + k) / 4096 * 4096;
        if b[page] == 1 {
            return Some(page);
        }
        from += k + 1;
    }
    None
}

fn has(files: &[String], name: &str) -> bool {
    files.iter().any(|f| f == name)
}

/// a conversion that stops half way (an id too long for 0.2.3) leaves no meta page: the next open
/// converts again and the files of 0.2.2 stay until one succeeds
fn migration_cut(t: &mut T) {
    let dir = tmp("store3-migrate-cut");
    let _ = plat::fs::mkdir_private(&dir);
    let mut log = raw_frame(b"BCW1", 1, br#"[["put","c","a",{"n":1}]]"#);
    log.extend(raw_frame(b"BCW1", 2, format!("[[\"put\",\"c\",\"{}\",{{\"n\":2}}]]", "i".repeat(1001)).as_bytes()));
    let old = "wal-0000000000000001.log";
    let _ = plat::write_file(&plat::fs::join(&dir, old), &log);
    t.check("migrate cut: refused", matches!(Store::open_with(&dir, opts()), Err(StoreError::TooLarge)));
    t.check("migrate cut: the files of 0.2.2 stay", has(&files_of(&dir), old));
    t.check("migrate cut: the next open converts again", matches!(Store::open_with(&dir, opts()), Err(StoreError::TooLarge)) && has(&files_of(&dir), old));
    // with repair it converts without the record 0.2.3 cannot hold, and names it
    let s = Store::open_with(&dir, Options { repair: true, ..opts() });
    t.check("migrate cut: repair converts without it", s.as_ref().is_ok_and(|s| s.recovery().migrated && s.count("c") == 1 && s.get("c", "a").is_some() && s.seq() == 2 && s.recovery().repaired.as_ref().is_some_and(|r| r.contains("over 1000 bytes"))));
    drop(s);
    t.check("migrate cut: ... the files of 0.2.2 gone, and it opens", !has(&files_of(&dir), old) && Store::open_with(&dir, opts()).is_ok_and(|s| s.count("c") == 1 && !s.recovery().migrated));
    rm(&dir);
}

/// data.jfs lost (empty) with a log after a checkpoint: refused; repair starts again from the log
fn empty_page_file(t: &mut T) {
    let dir = tmp("store3-empty-data");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        for i in 0..5 {
            let _ = s.put("c", &format!("a{i}"), rec(i));
        }
        let _ = s.compact();
        for i in 0..3 {
            let _ = s.put("c", &format!("b{i}"), rec(10 + i));
        }
    }
    let _ = plat::write_file(&data_of(&dir), b"");
    t.check("empty data.jfs: refused", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    let s = Store::open_with(&dir, Options { repair: true, ..opts() });
    t.check("empty data.jfs: repair takes the log", s.as_ref().is_ok_and(|s| s.count("c") == 3 && s.seq() == 8 && s.recovery().repaired.is_some()));
    drop(s);
    t.check("empty data.jfs: ... and opens as repaired", Store::open_with(&dir, opts()).is_ok_and(|s| s.count("c") == 3 && s.check().is_ok()));
    rm(&dir);
}

/// add_index writes a mark frame (seq 11, after ten transactions) and then its meta page: done
/// and damaged later, with the log emptied, the open is Corrupt (sealed: repair takes the one
/// before); torn while it was written -- the mark still in the log, written back here -- the
/// open falls back to the one before without repair and goes on after the mark
fn torn_frameless(t: &mut T, key: Option<[u8; 32]>) {
    let dir = tmp(if key.is_some() { "store3-torn-index-sealed" } else { "store3-torn-index" });
    let open = |o: Options| match &key {
        Some(k) => Store::open_encrypted(&dir, o, k),
        None => Store::open_with(&dir, o),
    };
    let label = if key.is_some() { "sealed" } else { "plain" };
    {
        let Some(s) = opened(t, &dir, open(opts())) else { return };
        for i in 0..10 {
            let _ = s.put("c", &format!("{i}"), rec(i));
        }
        let _ = s.compact();
        t.check(&format!("torn add_index, {label}: (the index added)"), s.add_index("c", "n", Index::field("n")).is_ok());
    }
    t.check(&format!("torn add_index, {label}: (stored: found after an open)"), open(opts()).is_ok_and(|s| s.find("c", "n", &Key::from(3u64)).is_ok_and(|r| r.len() == 1)));
    // generations 1, 2 (the checkpoint), 3 (the index, with its mark: seq 11): the newest in
    // slot 0, its body damaged behind the header.  Done and then damaged, the log empty: the
    // index might have been in use -- Corrupt; repair takes the one before
    let path = data_of(&dir);
    let clean = plat::read_file(&path).unwrap_or_default();
    t.check(&format!("torn add_index, {label}: (the meta page damaged)"), flip(&path, 64));
    t.check(&format!("torn add_index, {label}: done, then damaged: refused"), matches!(open(opts()), Err(StoreError::Corrupt(_))));
    if key.is_none() {
        // torn while it was written: its mark is still in the log, and the open falls back
        let _ = plat::write_file(&path, &clean);
        let _ = flip(&path, 64);
        let _ = plat::write_file(&wal_of(&dir), &raw_frame(b"BCW1", 11, b"[]"));
        let s = open(opts());
        t.check(&format!("torn add_index, {label}: torn, opens with the one before"), s.as_ref().is_ok_and(|s| s.count("c") == 10 && s.seq() == 11 && !s.index_names("c").iter().any(|n| n == "n")));
        if let Ok(s) = &s {
            // (a transaction now goes after the mark: the next open needs no repair either)
            t.check(&format!("torn add_index, {label}: ... and writes on"), s.put("c", "late", rec(99)).is_ok());
        }
        drop(s);
        t.check(&format!("torn add_index, {label}: ... and opens again"), open(opts()).is_ok_and(|s| s.count("c") == 11 && s.add_index("c", "n", Index::field("n")).is_ok() && s.find("c", "n", &Key::from(3u64)).is_ok_and(|r| r.len() == 1)));
    } else {
        let s = open(Options { repair: true, ..opts() });
        t.check(&format!("torn add_index, {label}: repair takes the one before"), s.as_ref().is_ok_and(|s| s.count("c") == 10 && !s.index_names("c").iter().any(|n| n == "n") && s.check().is_ok()));
        drop(s);
    }
    rm(&dir);
}

/// a frame whose length grew by one points into the next one, the last: that is damage (a whole
/// frame follows), not a torn end to cut
fn frame_length(t: &mut T) {
    let dir = tmp("store3-frame-length");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        for i in 0..2 {
            let _ = s.put("c", &format!("{i}"), rec(i));
        }
    }
    let wal = wal_of(&dir);
    let mut b = plat::read_file(&wal).unwrap_or_default();
    let before = b.len();
    if b.len() > 8 {
        let len = u32::from_le_bytes([b[4], b[5], b[6], b[7]]) + 1;
        b[4..8].copy_from_slice(&len.to_le_bytes());
    }
    let _ = plat::write_file(&wal, &b);
    t.check("frame length: refused as damage", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    t.eq("frame length: ... and the log not cut", plat::read_file(&wal).map_or(0, |b| b.len()), before);
    rm(&dir);
}

/// both meta pages damaged, the log after a checkpoint: repair keeps the page file as data.bad
/// and takes the frames of the log although the first one is not seq 1
fn log_after_checkpoint(t: &mut T) {
    let dir = tmp("store3-log-after");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        for i in 0..5 {
            let _ = s.put("c", &format!("a{i}"), rec(i));
        }
        let _ = s.compact();
        for i in 0..3 {
            let _ = s.put("c", &format!("b{i}"), rec(10 + i));
        }
    }
    let path = data_of(&dir);
    let _ = flip(&path, 40) && flip(&path, 4096 + 40);
    t.check("log after a checkpoint: no meta page is refused", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    let s = Store::open_with(&dir, Options { repair: true, ..opts() });
    t.check("log after a checkpoint: repair takes its frames", s.as_ref().is_ok_and(|s| s.count("c") == 3 && s.get("c", "b2") == Some(rec(12)) && s.seq() == 8 && s.check().is_ok()));
    if let Ok(s) = &s {
        t.check("log after a checkpoint: ... and writes on", s.put("c", "z", rec(1)).is_ok_and(|q| q == 9));
    }
    drop(s);
    t.check("log after a checkpoint: the damaged file is kept as data.bad", has(&files_of(&dir), "data.bad"));
    t.check("log after a checkpoint: ... and opens as repaired", Store::open_with(&dir, opts()).is_ok_and(|s| s.count("c") == 4));
    rm(&dir);
}

/// a checkpoint that deletes everything (the file shrinks) keeps the pages of the one before:
/// a repair takes it when the newest meta page is damaged
fn meta_before(t: &mut T) {
    let dir = tmp("store3-meta-before");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.write(|_, tx| {
            for i in 0..50u64 {
                tx.put("c", &format!("r{i:02}"), Value::object([("n", Value::u64(i)), ("pad", Value::string("p".repeat(200)))]));
            }
            Ok::<(), StoreError>(())
        });
        let _ = s.compact();
        let _ = s.write(|_, tx| {
            for i in 0..50u64 {
                tx.delete("c", &format!("r{i:02}"));
            }
            Ok::<(), StoreError>(())
        });
        let _ = s.compact();
    }
    // generations 1, 2, 3: the newest in slot 0
    let _ = flip(&data_of(&dir), 40);
    t.check("meta before: the damaged newest is refused", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    let s = Store::open_with(&dir, Options { repair: true, ..opts() });
    t.check("meta before: repair opens the one before", s.as_ref().is_ok_and(|s| s.recovery().repaired.is_some() && s.count("c") == 50 && s.get("c", "r49").is_some() && s.check().is_ok()));
    drop(s);
    rm(&dir);
}

/// a rename that deleted data.jfs first and was cut off: data.new is whole and is taken
fn new_file_alone(t: &mut T) {
    let dir = tmp("store3-new-alone");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        for i in 0..20 {
            let _ = s.put("c", &format!("{i}"), rec(i));
        }
        let _ = s.vacuum();
    }
    let new = plat::fs::join(&dir, "data.new");
    t.check("data.new alone: (set up)", plat::rename(&data_of(&dir), &new));
    t.check("data.new alone: renamed and opened", Store::open_with(&dir, opts()).is_ok_and(|s| s.count("c") == 20 && s.check().is_ok()));
    let f = files_of(&dir);
    t.check("data.new alone: ... in place of data.jfs", has(&f, "data.jfs") && !has(&f, "data.new"));
    rm(&dir);
}

/// a sealed store without a valid meta page, opened with repair and another key: nothing that
/// checks the key but the log, which does not authenticate -- Key, and no file touched
fn repair_other_key(t: &mut T) {
    let dir = tmp("store3-repair-key");
    let (k1, k2) = ([1u8; 32], [2u8; 32]);
    {
        let Some(s) = opened(t, &dir, Store::open_encrypted(&dir, opts(), &k1)) else { return };
        for i in 0..5 {
            let _ = s.put("c", &format!("{i}"), rec(i));
        }
    }
    // both meta pages (the store's first, in both slots): their magic damaged
    let path = data_of(&dir);
    let _ = flip(&path, 0) && flip(&path, 4096);
    let (data, wal) = (plat::read_file(&path).unwrap_or_default(), plat::read_file(&wal_of(&dir)).unwrap_or_default());
    t.check("repair, other key: Key", matches!(Store::open_encrypted(&dir, Options { repair: true, ..opts() }, &k2), Err(StoreError::Key(_))));
    t.check("repair, other key: no file touched", plat::read_file(&path).unwrap_or_default() == data && plat::read_file(&wal_of(&dir)).unwrap_or_default() == wal && !has(&files_of(&dir), "data.bad"));
    t.check("repair, other key: in the clear also Key", matches!(Store::open_with(&dir, Options { repair: true, ..opts() }), Err(StoreError::Key(_))));
    t.check("repair, other key: ... still no file touched", plat::read_file(&path).unwrap_or_default() == data && plat::read_file(&wal_of(&dir)).unwrap_or_default() == wal && !has(&files_of(&dir), "data.bad"));
    t.check("repair, other key: its own key repairs", Store::open_encrypted(&dir, Options { repair: true, ..opts() }, &k1).is_ok_and(|s| s.count("c") == 5 && s.recovery().repaired.is_some()));
    rm(&dir);
}

/// the log holds a newer value of a record whose page is damaged: the replay of a repair goes
/// on, and the saved store has the newer value
fn replay_over_damage(t: &mut T) {
    let dir = tmp("store3-replay-damage");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.write(|_, tx| {
            for i in 0..100u64 {
                tx.put("m", &format!("r{i:03}"), Value::object([("n", Value::u64(i)), ("pad", Value::string("q".repeat(150)))]));
            }
            Ok::<(), StoreError>(())
        });
        let _ = s.compact();
        let _ = s.put("m", "r050", rec(5050));
    }
    let path = data_of(&dir);
    let Some(at) = leaf_with(&path, b"r050") else {
        t.check("replay over damage: the page of a record", false);
        rm(&dir);
        return;
    };
    let _ = flip(&path, at + 100);
    t.check("replay over damage: refused without repair", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    let s = Store::open_with(&dir, Options { repair: true, ..opts() });
    t.check("replay over damage: repair keeps the newer value", s.as_ref().is_ok_and(|s| s.get("m", "r050") == Some(rec(5050)) && s.get("m", "r000").is_some() && s.damage().is_none() && s.check().is_ok() && s.count("m") == s.list("m").len()));
    if let Ok(s) = &s {
        t.check("replay over damage: ... and writes on", s.put("m", "x", rec(1)).is_ok());
    }
    drop(s);
    rm(&dir);
}

/// more records than the open reads in one frame: refused before the log, the store opens
fn big_transaction(t: &mut T) {
    let dir = tmp("store3-big-tx");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let r = s.write(|_, tx| {
            for i in 0..400_001u32 {
                tx.put("c", &format!("{i:x}"), Value::Bool(true));
            }
            Ok::<(), StoreError>(())
        });
        t.check("big transaction: 400 001 records are too many", matches!(r, Err(StoreError::TooLarge)) && s.seq() == 0);
    }
    t.check("big transaction: ... nothing went into the log", plat::read_file(&wal_of(&dir)).is_some_and(|b| b.is_empty()));
    t.check("big transaction: the store opens", Store::open_with(&dir, opts()).is_ok_and(|s| s.count("c") == 0));
    rm(&dir);
}

/// records of 1 MiB: a scan reads few at a time and still sees every one
fn scan_bytes(t: &mut T) {
    let dir = tmp("store3-scan-bytes");
    let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
    for i in 0..12u64 {
        let _ = s.put("big", &format!("b{i:02}"), Value::object([("n", Value::u64(i)), ("s", Value::string("z".repeat(1 << 20)))]));
    }
    let _ = s.compact();
    let mut seen = Vec::new();
    let r = s.scan("big", core::ops::Bound::Unbounded, |id, v| {
        seen.push((String::from(id), v.get("n").and_then(Value::as_u64)));
        true
    });
    let want: Vec<(String, Option<u64>)> = (0..12u64).map(|i| (format!("b{i:02}"), Some(i))).collect();
    t.check("scan in bytes: every record once, in order", r.is_ok() && seen == want);
    let mut ids = Vec::new();
    let r = s.write(|view, _| {
        view.scan("big", core::ops::Bound::Excluded("b03"), |id, _| {
            ids.push(String::from(id));
            true
        })
    });
    let want: Vec<String> = (4..12).map(|i| format!("b{i:02}")).collect();
    t.check("scan in bytes: ... through a view too", r.is_ok() && ids == want);
    drop(s);
    rm(&dir);
}

/// a damaged page of the catalog: an open is refused, repair keeps the collections it can read
fn damaged_catalog(t: &mut T) {
    let dir = tmp("store3-catalog");
    let name = |i: u32| format!("a-collection-with-a-long-name-{i:03}");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.write(|_, tx| {
            for i in 0..150 {
                tx.put(&name(i), "x", rec(i as u64));
            }
            Ok::<(), StoreError>(())
        });
        let _ = s.compact();
    }
    let path = data_of(&dir);
    let mut needle = Vec::from(&b"c"[..]);
    needle.extend_from_slice(name(75).as_bytes());
    let Some(at) = leaf_with(&path, &needle) else {
        t.check("damaged catalog: its page", false);
        rm(&dir);
        return;
    };
    // what must be kept, from the intact file: every collection but those whose catalog entries
    // are on the page damaged
    let page = plat::read_file(&path).and_then(|b| b.get(at..at + 4096).map(Vec::from)).unwrap_or_default();
    let on_page = |i: u32| {
        let mut n = Vec::from(&b"c"[..]);
        n.extend_from_slice(name(i).as_bytes());
        page.windows(n.len()).any(|w| w == n.as_slice())
    };
    let want: Vec<u32> = (0..150).filter(|&i| !on_page(i)).collect();
    let _ = flip(&path, at + 60);
    t.check("damaged catalog: refused without repair", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    let s = Store::open_with(&dir, Options { repair: true, ..opts() });
    // the collections kept, and their records
    let kept: Vec<u32> = s.as_ref().map_or(Vec::new(), |s| (0..150).filter(|&i| s.get(&name(i), "x") == Some(rec(i as u64))).collect());
    let left = kept.len();
    t.check(&format!("damaged catalog: repair keeps all the rest ({left} of 150)"), s.as_ref().is_ok_and(|s| s.recovery().repaired.is_some() && s.check().is_ok() && s.put("new", "x", rec(1)).is_ok()) && kept == want && left < 150);
    drop(s);
    t.check("damaged catalog: ... and opens as saved", Store::open_with(&dir, opts()).is_ok_and(|s| (0..150).filter(|&i| s.count(&name(i)) == 1).collect::<Vec<u32>>() == want && want.iter().all(|&i| s.list(&name(i)) == [(String::from("x"), rec(i as u64))]) && s.get("new", "x") == Some(rec(1))));
    rm(&dir);
}

/// the newest meta page with a damaged magic (or, sealed, another key's id): its generation
/// cannot be read, so falling back without a log that goes on would be a silent rollback
fn newest_meta_unreadable(t: &mut T, key: Option<[u8; 32]>) {
    let dir = tmp(if key.is_some() { "store3-meta-magic-sealed" } else { "store3-meta-magic" });
    let open = |o: Options| match &key {
        Some(k) => Store::open_encrypted(&dir, o, k),
        None => Store::open_with(&dir, o),
    };
    let label = if key.is_some() { "sealed" } else { "plain" };
    {
        let Some(s) = opened(t, &dir, open(opts())) else { return };
        let _ = s.put("c", "a", rec(1));
        let _ = s.compact();
        let _ = s.put("c", "b", rec(2));
        let _ = s.compact();
    }
    // generations 1, 2, 3: the newest in slot 0
    let path = data_of(&dir);
    let clean = plat::read_file(&path).unwrap_or_default();
    let _ = flip(&path, 0);
    t.check(&format!("newest meta, {label}: a damaged magic is refused"), matches!(open(opts()), Err(StoreError::Corrupt(_))));
    t.check(&format!("newest meta, {label}: ... repair takes the one before"), open(Options { repair: true, ..opts() }).is_ok_and(|s| s.recovery().repaired.is_some() && s.count("c") == 1));
    if key.is_some() {
        let mut b = clean.clone();
        if b.len() > 8 {
            b[8] ^= 0x01; // the key id
        }
        let _ = plat::write_file(&path, &b);
        t.check(&format!("newest meta, {label}: another key's id is refused"), matches!(open(opts()), Err(StoreError::Corrupt(_))));
    }
    // the older slot damaged: nothing in a slot that does not check out tells it is the older
    // one (a damaged generation proves no order), so with an empty log that is Corrupt too;
    // repair takes the valid one and writes over the damaged one
    let _ = plat::write_file(&path, &clean);
    let _ = flip(&path, 4096 + 40);
    t.check(&format!("newest meta, {label}: a damaged older one is refused too"), matches!(open(opts()), Err(StoreError::Corrupt(_))));
    t.check(&format!("newest meta, {label}: ... repair keeps the newest"), open(Options { repair: true, ..opts() }).is_ok_and(|s| s.count("c") == 2 && s.check().is_ok()));
    rm(&dir);
}

/// check() reads the pages from the disk: a page changed under a store that has it in its cache
/// is found (not on Windows: no other handle may write a file the store holds open)
fn check_disk(t: &mut T) {
    if cfg!(windows) {
        return;
    }
    let dir = tmp("store3-check-disk");
    let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
    let _ = s.write(|_, tx| {
        for i in 0..50u64 {
            tx.put("m", &format!("r{i:02}"), Value::object([("n", Value::u64(i)), ("pad", Value::string("w".repeat(100)))]));
        }
        Ok::<(), StoreError>(())
    });
    let _ = s.compact();
    t.check("check from the disk: all read (in the cache now)", s.list("m").len() == 50 && s.check().is_ok());
    let path = data_of(&dir);
    let changed = leaf_with(&path, b"r25").is_some_and(|at| {
        plat::File::open(&path, plat::FO_RW).is_some_and(|f| {
            let mut b = [0u8; 1];
            f.read_at((at + 100) as u64, &mut b) == Some(1) && {
                b[0] ^= 0x10;
                f.write_at((at + 100) as u64, &b) == Some(1)
            }
        })
    });
    t.check("check from the disk: finds a page changed under the cache", changed && matches!(s.check(), Err(StoreError::Corrupt(_))));
    drop(s);
    rm(&dir);
}

/// a stored unique Index::by added again whose check reads a damaged page: an error, and the
/// index stays out (not reported as there, nothing of it taken)
fn attach_checked(t: &mut T) {
    let dir = tmp("store3-attach");
    let code = || Index::by(|_, v| v.get("code").and_then(Key::of).into_iter().collect()).unique();
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.write(|_, tx| {
            for i in 0..400u64 {
                tx.put("c", &format!("r{i:03}"), Value::object([("code", Value::string(format!("C{i:04}")))]));
            }
            Ok::<(), StoreError>(())
        });
        let _ = s.add_index("c", "code", code());
    }
    // the first leaf of the index: entries of the keys C0000.. only (the keys of each record,
    // which the check reads first, lie in leaves after all of them)
    let path = data_of(&dir);
    let Some(at) = leaf_with(&path, b"\x01\x30C0010") else {
        t.check("attach: the page of an index key", false);
        rm(&dir);
        return;
    };
    let _ = flip(&path, at + 60);
    let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
    if !s.put("c", "new", Value::object([("code", Value::string("C0010"))])).is_ok_and(|_| s.get("c", "new").is_some()) {
        t.check("attach: (a record written before the index is added)", false);
        drop(s);
        rm(&dir);
        return;
    }
    t.check("attach: a check over a damaged page fails", matches!(s.add_index("c", "code", code()), Err(StoreError::Corrupt(_))));
    t.check("attach: ... and the index is not there", !s.index_names("c").iter().any(|n| n == "code") && matches!(s.find("c", "code", &Key::from("C0001")), Err(StoreError::NoIndex(_))));
    drop(s);
    rm(&dir);
}

/// the path of an Index::field and the version of an Index::by: at most 1000 bytes
fn spec_length(t: &mut T) {
    let dir = tmp("store3-spec");
    let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
    let by = |v: &str| Index::by(|_, _| Vec::new()).version(v);
    t.check("index definition: 1000 bytes", s.add_index("c", "f", Index::field(&"p".repeat(1000))).is_ok() && s.add_index("c", "b", by(&"v".repeat(1000))).is_ok());
    t.check("index definition: 1001 bytes are too large", matches!(s.add_index("c", "f2", Index::field(&"p".repeat(1001))), Err(StoreError::TooLarge)) && matches!(s.add_index("c", "b2", by(&"v".repeat(1001))), Err(StoreError::TooLarge)));
    let long = Value::object([("p".repeat(1000).as_str(), Value::string("x"))]);
    t.check("index definition: (a record with a field of that name)", s.put("c", "a", long.clone()).is_ok() && s.put("c", "z", rec(1)).is_ok() && s.compact().is_ok());
    drop(s);
    // (the stored entry of "a" says nothing of the path read from the catalog: "b", put after the
    // reopen, is indexed by that one)
    t.check("index definition: ... kept as given", Store::open_with(&dir, opts()).is_ok_and(|s| s.index_names("c") == ["f"] && s.put("c", "b", long.clone()).is_ok() && s.find("c", "f", &Key::from("x")).is_ok_and(|r| r == [(String::from("a"), long.clone()), (String::from("b"), long.clone())])));
    rm(&dir);
}


/// a record of 0.2.2 over 16 MiB of JSON (0.2.2 took it in a log frame): TooLarge, or with repair
/// converted without it
fn migrate_big_record(t: &mut T) {
    let dir = tmp("store3-migrate-big");
    let _ = plat::fs::mkdir_private(&dir);
    let big = "x".repeat(6 << 20);
    let mut log = raw_frame(b"BCW1", 1, br#"[["put","c","a",{"n":1}]]"#);
    log.extend(raw_frame(b"BCW1", 2, format!("[[\"put\",\"c\",\"big\",[\"{big}\",\"{big}\",\"{big}\"]]]").as_bytes()));
    log.extend(raw_frame(b"BCW1", 3, format!("[[\"put\",\"c\",\"{}\",{{\"n\":2}}]]", "i".repeat(1001)).as_bytes()));
    // (0.2.2 took up to 400 000 in one array, 0.2.3 takes 200 000)
    log.extend(raw_frame(b"BCW1", 4, format!("[[\"put\",\"c\",\"wide\",[0{}]]]", ",0".repeat(200_000)).as_bytes()));
    let old = "wal-0000000000000001.log";
    let _ = plat::write_file(&plat::fs::join(&dir, old), &log);
    t.check("migrate a big record: refused", matches!(Store::open_with(&dir, opts()), Err(StoreError::TooLarge)) && has(&files_of(&dir), old));
    let s = Store::open_with(&dir, Options { repair: true, ..opts() });
    t.check("migrate a big record: repair converts without it", s.as_ref().is_ok_and(|s| s.count("c") == 1 && s.get("c", "a").is_some() && s.get("c", "big").is_none() && s.recovery().repaired.as_ref().is_some_and(|r| r.contains(r#""c"/"big" is over"#) && r.contains(r#""c"/"wide" is over"#) && r.contains("id is over 1000 bytes"))));
    drop(s);
    // the log read whole, and it alone holds what was left out
    let kept = |dir: &str| plat::read_file(&plat::fs::join(dir, &format!("{old}.bad"))).is_some_and(|b| b == log) && !files_of(dir).iter().any(|f| datastore_legacy(f));
    t.check("migrate a big record: ... and keeps the log as .bad", kept(&dir));
    t.check("migrate a big record: ... also at the next open", Store::open_with(&dir, opts()).is_ok_and(|s| s.count("c") == 1) && kept(&dir));
    rm(&dir);
}

/// add_index reads a damaged page of its collection: Corrupt, and the store takes no more
/// commits (as after any read that finds damage)
fn index_over_damage(t: &mut T) {
    let dir = tmp("store3-index-damage");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.write(|_, tx| {
            for i in 0..100u64 {
                tx.put("m", &format!("r{i:03}"), Value::object([("n", Value::u64(i)), ("pad", Value::string("d".repeat(150)))]));
            }
            Ok::<(), StoreError>(())
        });
        let _ = s.compact();
    }
    let path = data_of(&dir);
    t.check("index over damage: (a page damaged)", leaf_with(&path, b"r050").is_some_and(|at| flip(&path, at + 100)));
    let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
    t.check("index over damage: add_index finds it", matches!(s.add_index("m", "n", Index::field("n")), Err(StoreError::Corrupt(_))));
    t.check("index over damage: ... and commits are refused", s.damage().is_some() && matches!(s.put("other", "x", rec(1)), Err(StoreError::Corrupt(_))));
    drop(s);
    rm(&dir);
}

/// the newest meta slot emptied (zeros) after generation 2: as damaged as any, not a new file's
/// unused slot
fn meta_emptied(t: &mut T) {
    let dir = tmp("store3-meta-emptied");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.put("c", "a", rec(1));
        let _ = s.compact();
        let _ = s.put("c", "b", rec(2));
        let _ = s.compact();
    }
    let path = data_of(&dir);
    let mut b = plat::read_file(&path).unwrap_or_default();
    let n = 4096.min(b.len());
    b[..n].fill(0);
    let _ = plat::write_file(&path, &b);
    t.check("meta emptied: refused", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    t.check("meta emptied: repair takes the one before", Store::open_with(&dir, Options { repair: true, ..opts() }).is_ok_and(|s| s.count("c") == 1));
    rm(&dir);
}

/// a page file cut to its two meta slots, both damaged, no log: no new store over it without a
/// word -- Corrupt, and repair keeps it as data.bad
fn small_damaged(t: &mut T) {
    let dir = tmp("store3-small-damaged");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.put("c", "a", rec(1));
        let _ = s.compact();
        let _ = s.put("c", "b", rec(2));
        let _ = s.compact();
    }
    let path = data_of(&dir);
    let mut b = plat::read_file(&path).unwrap_or_default();
    b.truncate(8192);
    if b.len() == 8192 {
        b[40] ^= 0x10;
        b[4096 + 40] ^= 0x10;
    }
    let _ = plat::write_file(&path, &b);
    t.check("small damaged file: refused", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    t.check("small damaged file: repair keeps it as data.bad", Store::open_with(&dir, Options { repair: true, ..opts() }).is_ok_and(|s| s.recovery().repaired.is_some()) && has(&files_of(&dir), "data.bad"));
    rm(&dir);
}

/// a repair from the log that stops in the replay leaves no meta page: the next repair starts
/// from the same log (not cut at 0) and leaves the first data.bad as it was
fn repair_cut_off(t: &mut T) {
    let dir = tmp("store3-repair-cut");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        for i in 0..5 {
            let _ = s.put("c", &format!("a{i}"), rec(i));
        }
        let _ = s.compact();
        let _ = s.put("c", "b", rec(6));
    }
    let path = data_of(&dir);
    let _ = flip(&path, 40) && flip(&path, 4096 + 40);
    // a frame the replay refuses (an id 0.2.3 does not take) stops the repair half way
    let wal = wal_of(&dir);
    let mut log = plat::read_file(&wal).unwrap_or_default();
    log.extend(raw_frame(b"BCW1", 7, format!("[[\"put\",\"c\",\"{}\",{{\"n\":7}}]]", "i".repeat(1001)).as_bytes()));
    let _ = plat::write_file(&wal, &log);
    let o = Options { repair: true, ..opts() };
    t.check("repair cut off: (stops in the replay)", matches!(Store::open_with(&dir, o), Err(StoreError::TooLarge)));
    let bad = plat::read_file(&plat::fs::join(&dir, "data.bad")).unwrap_or_default();
    t.check("repair cut off: again, from the same log", matches!(Store::open_with(&dir, o), Err(StoreError::TooLarge)) && plat::read_file(&wal).unwrap_or_default() == log);
    t.check("repair cut off: ... the first data.bad kept", !bad.is_empty() && plat::read_file(&plat::fs::join(&dir, "data.bad")).unwrap_or_default() == bad);
    rm(&dir);
}

/// check() reads the stored free list and the active meta slot from the disk (not on Windows,
/// as check_disk)
fn check_disk_slots(t: &mut T) {
    if cfg!(windows) {
        return;
    }
    let dir = tmp("store3-check-free");
    let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
    let pad = |i: u64| Value::object([("n", Value::u64(i)), ("pad", Value::string("f".repeat(300)))]);
    let _ = s.write(|_, tx| {
        for i in 0..60u64 {
            tx.put("m", &format!("r{i:02}"), pad(i));
        }
        Ok::<(), StoreError>(())
    });
    let _ = s.compact();
    let _ = s.write(|_, tx| {
        for i in 0..40u64 {
            tx.delete("m", &format!("r{i:02}"));
        }
        Ok::<(), StoreError>(())
    });
    let _ = s.compact();
    t.check("check from the disk: (a free list stored)", s.pages().1 > 0 && s.check().is_ok());
    let path = data_of(&dir);
    let b = plat::read_file(&path).unwrap_or_default();
    let free_page = (2..b.len() / 4096).map(|p| p * 4096).find(|&p| b[p] == 4);
    let changed = free_page.is_some_and(|at| {
        plat::File::open(&path, plat::FO_RW).is_some_and(|f| f.write_at((at + 100) as u64, &[b[at + 100] ^ 0x10]) == Some(1))
    });
    t.check("check from the disk: finds a damaged page of the free list", changed && matches!(s.check(), Err(StoreError::Corrupt(_))));
    drop(s);
    rm(&dir);
    let dir = tmp("store3-check-slot");
    let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
    let _ = s.put("c", "a", rec(1));
    let _ = s.compact();
    let _ = s.put("c", "b", rec(2));
    let _ = s.compact();
    // generation 3, in slot 0: emptied under the store
    let path = data_of(&dir);
    let emptied = plat::File::open(&path, plat::FO_RW).is_some_and(|f| f.write_at(0, &[0u8; 4096]) == Some(4096));
    t.check("check from the disk: finds the active meta slot emptied", emptied && matches!(s.check(), Err(StoreError::Corrupt(_))));
    drop(s);
    rm(&dir);
}


/// a page file of nothing but two empty slots, or empty, beside a wal.log: a store was there
/// (wal.log comes after the first meta page) -- Corrupt; without wal.log a first open was cut
/// off and the store is made anew
fn emptied_store(t: &mut T) {
    let dir = tmp("store3-emptied");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.put("c", "a", rec(1));
        let _ = s.compact();
    }
    let path = data_of(&dir);
    let _ = plat::write_file(&path, &[0u8; 8192]);
    t.check("emptied store: two empty slots beside wal.log are refused", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    let _ = plat::write_file(&path, b"");
    t.check("emptied store: an empty data.jfs beside wal.log too", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    t.check("emptied store: repair opens it empty and says so", Store::open_with(&dir, Options { repair: true, ..opts() }).is_ok_and(|s| s.count("c") == 0 && s.recovery().repaired.is_some()));
    rm(&dir);
    // a first open cut off after the slots were emptied, before its meta page and wal.log
    let dir = tmp("store3-first-cut");
    let _ = plat::fs::mkdir_private(&dir);
    // (the two empty slots there, or it would be a new store)
    let made = plat::write_file(&data_of(&dir), &[0u8; 8192]);
    t.check("emptied store: without wal.log a cut-off first open starts anew", made && Store::open_with(&dir, opts()).is_ok_and(|s| s.recovery().repaired.is_none() && s.put("c", "a", rec(1)).is_ok()));
    rm(&dir);
}


/// both meta slots zeroed while the data pages are still there: a repair keeps the file (as
/// data.bad, or data.bad.2 when an earlier repair's data.bad is there) before it starts again
/// from the log
fn zeroed_slots_kept(t: &mut T) {
    let dir = tmp("store3-zeroed-kept");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.write(|_, tx| {
            for i in 0..40u64 {
                tx.put("c", &format!("a{i:02}"), Value::object([("n", Value::u64(i)), ("pad", Value::string("k".repeat(200)))]));
            }
            Ok::<(), StoreError>(())
        });
        let _ = s.compact();
        let _ = s.put("c", "late", rec(1));
    }
    let path = data_of(&dir);
    let mut b = plat::read_file(&path).unwrap_or_default();
    let size = b.len();
    if size > 8192 {
        b[..8192].fill(0);
    }
    let _ = plat::write_file(&path, &b);
    // an earlier repair's data.bad
    let earlier = plat::fs::join(&dir, "data.bad");
    let _ = plat::write_file(&earlier, b"an earlier repair");
    t.check("zeroed slots: (the data pages are there)", size > 8192);
    t.check("zeroed slots: refused without repair", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    let s = Store::open_with(&dir, Options { repair: true, ..opts() });
    t.check("zeroed slots: repair starts again from the log", s.as_ref().is_ok_and(|s| s.get("c", "late") == Some(rec(1)) && s.recovery().repaired.as_ref().is_some_and(|r| r.contains("data.bad.2"))));
    drop(s);
    t.check("zeroed slots: ... and keeps the file, the earlier data.bad untouched", plat::read_file(&plat::fs::join(&dir, "data.bad.2")).is_some_and(|k| k == b) && plat::read_file(&earlier).is_some_and(|e| e == b"an earlier repair"));
    rm(&dir);
}


/// a long record (overflow pages) replaced by a short one since the checkpoint, its old chain
/// damaged: a scan does not read the value nobody sees any more
fn replaced_overflow(t: &mut T) {
    let dir = tmp("store3-replaced-overflow");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.put("c", "a", rec(1));
        let _ = s.put("c", "big", Value::object([("s", Value::string("o".repeat(9000)))]));
        let _ = s.put("c", "z", rec(3));
        let _ = s.compact();
    }
    let path = data_of(&dir);
    let b = plat::read_file(&path).unwrap_or_default();
    let over = (2..b.len() / 4096).map(|p| p * 4096).find(|&p| b[p] == 3);
    t.check("replaced overflow: (a page of the old chain damaged)", over.is_some_and(|at| flip(&path, at + 200)));
    let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
    t.check("replaced overflow: (replaced by a short value)", s.put("c", "big", rec(2)).is_ok());
    let mut seen = Vec::new();
    let r = s.scan("c", core::ops::Bound::Unbounded, |id, v| {
        seen.push((String::from(id), v.clone()));
        true
    });
    t.check("replaced overflow: a scan sees the new value", r.is_ok() && seen == [(String::from("a"), rec(1)), (String::from("big"), rec(2)), (String::from("z"), rec(3))]);
    let mut n = 0;
    let r = s.write(|view, _| {
        view.scan("c", core::ops::Bound::Unbounded, |_, _| {
            n += 1;
            true
        })
    });
    t.check("replaced overflow: ... a view's scan too, no damage", r.is_ok() && n == 3 && s.damage().is_none());
    drop(s);
    rm(&dir);
}

/// an open with repair also writes over a damaged older meta slot: check() is clean after it
fn repair_older_slot(t: &mut T) {
    let dir = tmp("store3-repair-older");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.put("c", "a", rec(1));
        let _ = s.compact();
        let _ = s.put("c", "b", rec(2));
        let _ = s.compact();
    }
    // generations 1 (both slots), 2 (slot 1), 3 (slot 0): the older one damaged
    let _ = flip(&data_of(&dir), 4096 + 40);
    let s = Store::open_with(&dir, Options { repair: true, ..opts() });
    t.check("repair, older slot: repaired, and check() clean after it", s.as_ref().is_ok_and(|s| s.recovery().repaired.is_some() && s.count("c") == 2 && s.check().is_ok()));
    drop(s);
    rm(&dir);
}

/// the first checkpoint's slot zeroed: the slot beside it holds the new store's empty first
/// meta page, and taking that would lose the checkpoint -- Corrupt
fn first_checkpoint_zeroed(t: &mut T) {
    let dir = tmp("store3-first-zeroed");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.put("c", "a", rec(1));
        let _ = s.compact();
    }
    // generation 2, the first checkpoint, in slot 1
    let path = data_of(&dir);
    let mut b = plat::read_file(&path).unwrap_or_default();
    if b.len() >= 8192 {
        b[4096..8192].fill(0);
    }
    let _ = plat::write_file(&path, &b);
    t.check("first checkpoint zeroed: refused", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    rm(&dir);
}


/// a conversion of 0.2.2 that fails changes none of the old files (the load cut nothing): a torn
/// last frame stays as it was
fn migrate_untouched(t: &mut T) {
    let dir = tmp("store3-migrate-untouched");
    let _ = plat::fs::mkdir_private(&dir);
    let mut log = raw_frame(b"BCW1", 1, br#"[["put","c","a",{"n":1}]]"#);
    log.extend(raw_frame(b"BCW1", 2, format!("[[\"put\",\"c\",\"{}\",{{\"n\":2}}]]", "i".repeat(1001)).as_bytes()));
    let torn = raw_frame(b"BCW1", 3, br#"[["put","c","b",{"n":3}]]"#);
    log.extend_from_slice(&torn[..torn.len() / 2]);
    let path = plat::fs::join(&dir, "wal-0000000000000001.log");
    let _ = plat::write_file(&path, &log);
    t.check("migrate untouched: (the conversion fails)", matches!(Store::open_with(&dir, opts()), Err(StoreError::TooLarge)));
    t.check("migrate untouched: the old log as it was", plat::read_file(&path).is_some_and(|b| b == log));
    rm(&dir);
}

/// files of 0.2.2 left beside a converted store go only once it opened: not when its catalog
/// turns out damaged
fn legacy_kept_on_damage(t: &mut T) {
    let dir = tmp("store3-legacy-kept");
    let _ = plat::fs::mkdir_private(&dir);
    let name = |i: u32| format!("a-collection-with-a-long-name-{i:03}");
    let mut log = Vec::new();
    for i in 0..150u32 {
        log.extend(raw_frame(b"BCW1", i as u64 + 1, format!("[[\"put\",\"{}\",\"x\",{{\"n\":{i}}}]]", name(i)).as_bytes()));
    }
    let old = plat::fs::join(&dir, "wal-0000000000000001.log");
    let _ = plat::write_file(&old, &log);
    t.check("legacy kept: (converted)", Store::open_with(&dir, opts()).is_ok_and(|s| s.recovery().migrated && s.count(&name(7)) == 1));
    // a crash had taken the removal: the old file is back; and the catalog is damaged
    let _ = plat::write_file(&old, &log);
    let path = data_of(&dir);
    let mut needle = Vec::from(&b"c"[..]);
    needle.extend_from_slice(name(75).as_bytes());
    t.check("legacy kept: (a catalog page damaged)", leaf_with(&path, &needle).is_some_and(|at| flip(&path, at + 60)));
    t.check("legacy kept: the open fails", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    t.check("legacy kept: ... and the old file is still there", plat::read_file(&old).is_some_and(|b| b == log));
    rm(&dir);
}

/// a first open cut off after the first of its two meta slots (no wal.log yet): the next open
/// takes the valid one and writes it into the other slot before anything else
fn first_slot_only(t: &mut T) {
    let dir = tmp("store3-first-slot");
    {
        let Some(_s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
    }
    let path = data_of(&dir);
    let mut b = plat::read_file(&path).unwrap_or_default();
    // create writes slot 1 first: slot 0 still empty, as after a cut (the whole state made, or
    // the store as it was would pass)
    let made = b.len() >= 8192 && {
        b[..4096].fill(0);
        plat::write_file(&path, &b) && plat::delete(&wal_of(&dir))
    };
    t.check("first slot only: (slot 0 emptied, wal.log gone)", made);
    let s = Store::open_with(&dir, opts());
    t.check("first slot only: opens, and the other slot written", s.as_ref().is_ok_and(|s| s.check().is_ok() && s.put("c", "a", rec(1)).is_ok()));
    drop(s);
    t.check("first slot only: ... slot 0 holds a meta page now", plat::read_file(&path).is_some_and(|b| b.get(..4096).is_some_and(|p| p.iter().any(|&x| x != 0))));
    t.check("first slot only: ... and opens again", Store::open_with(&dir, opts()).is_ok_and(|s| s.count("c") == 1 && s.check().is_ok()));
    rm(&dir);
}

/// drop_index (a commit that logs no frame), then a transaction it no longer refuses, then the
/// newer meta page damaged: falling back would bring the unique index back over a duplicate --
/// Corrupt; repair builds the indexes anew and leaves that one out
fn lost_drop(t: &mut T) {
    let dir = tmp("store3-lost-drop");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.put("c", "a", Value::object([("k", Value::string("same"))]));
        let _ = s.add_index("c", "k", Index::field("k").unique());
        let _ = s.add_index("c", "n", Index::field("n"));
        let _ = s.compact();
        t.check("lost drop: (dropped, then a duplicate)", s.drop_index("c", "k").is_ok_and(|b| b) && s.put("c", "b", Value::object([("k", Value::string("same")), ("n", Value::u64(1))])).is_ok());
    }
    // the drop's meta page is the newest: damaged behind its header
    let path = data_of(&dir);
    let b = plat::read_file(&path).unwrap_or_default();
    let generation = |slot: usize| b.get(slot * 4096 + 12..slot * 4096 + 20).map_or(0, |g| u64::from_le_bytes([g[0], g[1], g[2], g[3], g[4], g[5], g[6], g[7]]));
    let newest = if generation(0) > generation(1) { 0 } else { 1 };
    t.check("lost drop: (its meta page damaged)", flip(&path, newest * 4096 + 64));
    t.check("lost drop: refused", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    let s = Store::open_with(&dir, Options { repair: true, ..opts() });
    t.check("lost drop: repair keeps both records, not the unique index", s.as_ref().is_ok_and(|s| s.count("c") == 2 && !s.index_names("c").iter().any(|n| n == "k") && s.find("c", "n", &Key::from(1u64)).is_ok_and(|r| r.len() == 1) && s.check().is_ok()));
    drop(s);
    rm(&dir);
}


/// a converted store with old files a crash left beside it, its meta pages lost later: not
/// converted again over the newer store (wal.log is there) -- Corrupt
fn no_second_migration(t: &mut T) {
    let dir = tmp("store3-no-second-migration");
    let _ = plat::fs::mkdir_private(&dir);
    let log = raw_frame(b"BCW1", 1, br#"[["put","c","a",{"n":1}]]"#);
    let old = plat::fs::join(&dir, "wal-0000000000000001.log");
    let _ = plat::write_file(&old, &log);
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.put("c", "b", rec(2));
        let _ = s.compact();
    }
    let _ = plat::write_file(&old, &log);
    let path = data_of(&dir);
    let _ = flip(&path, 40) && flip(&path, 4096 + 40);
    t.check("no second migration: refused, not converted again", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    rm(&dir);
}

/// a drop_index that returned, then its meta page damaged, the log empty: falling back would
/// bring the index back without a word -- Corrupt
fn done_drop_damaged(t: &mut T) {
    let dir = tmp("store3-done-drop");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.put("c", "a", rec(1));
        let _ = s.add_index("c", "n", Index::field("n").unique());
        let _ = s.compact();
        t.check("done drop: (dropped)", s.drop_index("c", "n").is_ok_and(|b| b));
    }
    let path = data_of(&dir);
    let b = plat::read_file(&path).unwrap_or_default();
    let generation = |slot: usize| b.get(slot * 4096 + 12..slot * 4096 + 20).map_or(0, |g| u64::from_le_bytes([g[0], g[1], g[2], g[3], g[4], g[5], g[6], g[7]]));
    let newest = if generation(0) > generation(1) { 0 } else { 1 };
    let _ = flip(&path, newest * 4096 + 64);
    t.check("done drop: refused", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    rm(&dir);
}

/// the repair after a lost drop of a field index replays a record whose key that index could
/// not hold: the record is saved, the index -- which the rewrite cannot build either -- left out
/// and named
fn lost_drop_long_key(t: &mut T) {
    let dir = tmp("store3-lost-drop-key");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.put("c", "a", Value::object([("owner", Value::string("x"))]));
        let _ = s.add_index("c", "owner", Index::field("owner"));
        let _ = s.compact();
        let _ = s.drop_index("c", "owner");
        t.check("lost drop, long key: (a long owner after the drop)", s.put("c", "b", Value::object([("owner", Value::string("o".repeat(2000)))])).is_ok());
    }
    let path = data_of(&dir);
    let b = plat::read_file(&path).unwrap_or_default();
    let lost = slot_generation(&b, 0) != slot_generation(&b, 1) && flip(&path, newest_slot(&b) * 4096 + 64);
    t.check("lost drop, long key: (the newest meta page damaged)", lost);
    if lost {
        let s = Store::open_with(&dir, Options { repair: true, ..opts() });
        t.check("lost drop, long key: repair saves the record", s.as_ref().is_ok_and(|s| s.count("c") == 2 && s.get("c", "b").is_some() && s.check().is_ok()));
        t.check("lost drop, long key: ... and names the index it left out", s.as_ref().is_ok_and(|s| s.index_names("c").is_empty() && s.recovery().repaired.as_ref().is_some_and(|r| r.contains(r#"index "c"/"owner""#))));
        drop(s);
        t.check("lost drop, long key: ... which stays out", Store::open_with(&dir, opts()).is_ok_and(|s| s.count("c") == 2 && s.index_names("c").is_empty() && s.check().is_ok()));
    }
    rm(&dir);
}

/// a bit of the newest slot's generation flipped (3 -> 1): what a slot that does not check out
/// claims proves no order -- Corrupt with an empty log
fn generation_flipped(t: &mut T) {
    let dir = tmp("store3-generation-flipped");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.put("c", "a", rec(1));
        let _ = s.compact();
        let _ = s.put("c", "b", rec(2));
        let _ = s.compact();
    }
    // generation 3 in slot 0: its low byte at 12
    let path = data_of(&dir);
    let mut b = plat::read_file(&path).unwrap_or_default();
    if b.len() > 12 {
        b[12] ^= 0x02;
    }
    let _ = plat::write_file(&path, &b);
    t.check("generation flipped: refused", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    rm(&dir);
}

/// after vacuum (or rekey) both meta slots hold the new file's meta page: either one damaged,
/// repair keeps every record (the new file's empty first meta page stood in the other slot, and
/// repair fell back to it)
fn rewrite_slots(t: &mut T, rekey: bool) {
    let what = if rekey { "rekey" } else { "vacuum" };
    let key = [5u8; 32];
    let dir = tmp("store3-rewrite-slots");
    let seq;
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        for i in 0..40u64 {
            let _ = s.put("c", &format!("r{i:02}"), rec(i));
        }
        let _ = s.compact();
        for i in 40..50u64 {
            let _ = s.put("c", &format!("r{i:02}"), rec(i));
        }
        seq = s.seq();
        let r = if rekey { s.rekey(Some(&key)) } else { s.vacuum() };
        t.check(&format!("{what}, slots: done"), r.is_ok());
    }
    let (data, wal) = (plat::read_file(&data_of(&dir)).unwrap_or_default(), plat::read_file(&wal_of(&dir)).unwrap_or_default());
    // the rewrite's own meta page, twice: of the seq it was written at (a slot of the generation
    // before would pass the repairs below too, with the log it ends at).  In the clear the pages
    // are the same; sealed each has a nonce of its own, and the generation and the seq stand in
    // the header
    let head = |slot: usize| if rekey { data.get(slot * 4096 + 4..slot * 4096 + 36) } else { data.get(slot * 4096..(slot + 1) * 4096) };
    let at = if rekey { 28 } else { 20 };
    t.check(&format!("{what}: one meta page in both slots"), head(0).is_some() && head(0) == head(1) && data.get(at..at + 8).is_some_and(|b| b == seq.to_le_bytes()));
    for slot in 0..2usize {
        let d = tmp("store3-rewrite-slot");
        let _ = plat::fs::mkdir_private(&d);
        let mut b = data.clone();
        if let Some(x) = b.get_mut(slot * 4096 + 100) {
            *x ^= 0x10;
        }
        let _ = plat::write_file(&data_of(&d), &b) && plat::write_file(&wal_of(&d), &wal);
        let o = Options { repair: true, ..opts() };
        let s = if rekey { Store::open_encrypted(&d, o, &key) } else { Store::open_with(&d, o) };
        let all = |s: &Store| s.count("c") == 50 && (0..50u64).all(|i| s.get("c", &format!("r{i:02}")) == Some(rec(i)));
        t.check(&format!("{what}, slot {slot} damaged: repair keeps every record"), s.as_ref().is_ok_and(|s| all(s) && s.check().is_ok()));
        drop(s);
        let s = if rekey { Store::open_encrypted(&d, opts(), &key) } else { Store::open_with(&d, opts()) };
        t.check(&format!("{what}, slot {slot} damaged: ... and opens so"), s.as_ref().is_ok_and(all));
        drop(s);
        rm(&d);
    }
    rm(&dir);
}

/// a sealed store of 0.2.2 whose only snapshot has a damaged header (it cannot check the key):
/// another key with repair is refused by the log's frames before anything changes (every sealed
/// frame looked damaged under it, and the repair cut them all); its own key converts the log,
/// and the snapshot it could not use is kept as .bad.  `torn`: the log holds no whole frame
/// either -- nothing checks the key, and the snapshot is kept all the same
fn legacy_unconfirmed_key(t: &mut T, torn: bool) {
    let what = if torn { "legacy, no key check, log torn" } else { "legacy, no key check" };
    let dir = tmp("store3-legacy-key");
    let _ = plat::fs::mkdir_private(&dir);
    let key = [6u8; 32];
    let logk = crypto::blake3::derive_key("jflib datastore 1 log", &key);
    let mut snap = old_sealed(&key, 2, &[("secrets", (0..2).map(|i| (format!("s{i}"), secret_rec(i))).collect())]);
    // the header damaged: its magic
    snap[1] ^= 0x10;
    let (snap_name, wal_name) = ("snap-0000000000000002.bcs", "wal-0000000000000003.log");
    let _ = plat::write_file(&plat::fs::join(&dir, snap_name), &snap);
    let mut aad = Vec::from(&b"BCW2"[..]);
    aad.extend_from_slice(&3u64.to_le_bytes());
    let body = format!("[[\"put\",\"secrets\",\"s2\",{}]]", agent_core::json::stringify(&secret_rec(2)).unwrap_or_default());
    let mut payload = Vec::from(&[8u8; 24][..]);
    payload.extend(crypto::aead::x_seal(&logk, &[8u8; 24], &aad, body.as_bytes()));
    let mut log = raw_frame(b"BCW2", 3, &payload);
    if torn {
        log.truncate(log.len() - 5);
    }
    let _ = plat::write_file(&plat::fs::join(&dir, wal_name), &log);
    let repair = Options { repair: true, ..opts() };
    let kept = |dir: &str| plat::read_file(&plat::fs::join(dir, &format!("{snap_name}.bad"))).is_some_and(|b| b == snap);
    if !torn {
        t.check(&format!("{what}: another key with repair is Key"), matches!(Store::open_encrypted(&dir, repair, &[7u8; 32]), Err(StoreError::Key(_))));
        t.check(&format!("{what}: ... and touched no file"), plat::read_file(&plat::fs::join(&dir, snap_name)).is_some_and(|b| b == snap) && plat::read_file(&plat::fs::join(&dir, wal_name)).is_some_and(|b| b == log));
        let s = Store::open_encrypted(&dir, repair, &key);
        t.check(&format!("{what}: its key converts the log"), s.as_ref().is_ok_and(|s| s.recovery().migrated && s.recovery().repaired.is_some() && s.count("secrets") == 1 && s.get("secrets", "s2") == Some(secret_rec(2))));
        drop(s);
    } else {
        let s = Store::open_encrypted(&dir, repair, &[7u8; 32]);
        t.check(&format!("{what}: converted to an empty store"), s.as_ref().is_ok_and(|s| s.recovery().migrated && s.count("secrets") == 0));
        drop(s);
    }
    let files = files_of(&dir);
    t.check(&format!("{what}: the snapshot is kept as .bad"), kept(&dir) && !files.iter().any(|f| datastore_legacy(f)));
    if torn {
        // nothing checked the key: the log with its torn frame is kept too (its payload may be
        // readable under the right key)
        t.check(&format!("{what}: the log is kept as .bad"), plat::read_file(&plat::fs::join(&dir, &format!("{wal_name}.bad"))).is_some_and(|b| b == log));
    }
    let log_kept = |dir: &str| !torn || plat::read_file(&plat::fs::join(dir, &format!("{wal_name}.bad"))).is_some_and(|b| b == log);
    t.check(&format!("{what}: ... and stays at the next open"), Store::open_encrypted(&dir, opts(), if torn { &[7u8; 32] } else { &key }).is_ok() && kept(&dir) && log_kept(&dir));
    rm(&dir);
}

/// a file name of a store of 0.2.2
fn datastore_legacy(f: &str) -> bool {
    (f.starts_with("snap-") && f.ends_with(".bcs")) || (f.starts_with("wal-") && f.ends_with(".log"))
}

/// the active meta slot holding an older meta page that checks out (the disk gave back the slot
/// as it was): check() finds it -- with an empty log the next open would fall back to it (not
/// on Windows: no other handle may write a file the store holds open)
fn check_active_slot(t: &mut T) {
    if cfg!(windows) {
        return;
    }
    let dir = tmp("store3-check-active");
    let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
    let _ = s.put("c", "a", rec(1));
    let _ = s.compact();
    let _ = s.put("c", "b", rec(2));
    let _ = s.compact();
    // generation 3 in slot 0, generation 2 in slot 1: slot 1 copied over slot 0
    let path = data_of(&dir);
    let b = plat::read_file(&path).unwrap_or_default();
    let older = b.get(4096..8192).map(Vec::from).unwrap_or_default();
    let copied = older.len() == 4096 && plat::File::open(&path, plat::FO_RW).is_some_and(|f| f.write_at(0, &older) == Some(4096));
    t.check("check from the disk: finds an older meta page in the active slot", copied && matches!(s.check(), Err(StoreError::Corrupt(_))));
    drop(s);
    rm(&dir);
}

/// drop_index's meta page durable, its log not emptied (the mark frame still in it): the next
/// open empties the log before anything is written behind it, so a duplicate the dropped
/// unique index would have refused does not follow the mark without a gap -- with that meta
/// page lost later, the open is Corrupt instead of replaying the duplicate into the old index
fn stale_mark(t: &mut T) {
    let dir = tmp("store3-stale-mark");
    let mark;
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.put("c", "a", Value::object([("k", Value::string("same"))]));
        let _ = s.add_index("c", "k", Index::field("k").unique());
        let _ = s.compact();
        t.check("stale mark: (dropped)", s.drop_index("c", "k").is_ok_and(|b| b));
        mark = s.seq();
    }
    // the emptying of the log cut off: the drop's mark frame is still there
    if !plat::write_file(&wal_of(&dir), &raw_frame(b"BCW1", mark, b"[]")) {
        t.check("stale mark: (the mark written back)", false);
        rm(&dir);
        return;
    }
    // the duplicate written by the very Store whose open found the mark; the log read once it is
    // closed (Windows lets no one read a file it holds open): the new frame alone, at mark + 1
    {
        let s = Store::open_with(&dir, opts());
        t.check("stale mark: (a duplicate, the index dropped)", s.is_ok_and(|s| s.put("c", "b", Value::object([("k", Value::string("same"))])).is_ok()));
    }
    let log = plat::read_file(&wal_of(&dir)).unwrap_or_default();
    let frames = log.windows(4).filter(|w| *w == b"BCW1").count();
    let first = log.get(8..16).map(|b| u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]));
    t.check("stale mark: the open emptied the log before the frame behind it", frames == 1 && first == Some(mark + 1));
    // the drop's meta page is the newest: damaged behind its header
    let path = data_of(&dir);
    let b = plat::read_file(&path).unwrap_or_default();
    let generation = |slot: usize| b.get(slot * 4096 + 12..slot * 4096 + 20).map_or(0, |g| u64::from_le_bytes([g[0], g[1], g[2], g[3], g[4], g[5], g[6], g[7]]));
    let newest = if generation(0) > generation(1) { 0 } else { 1 };
    t.check("stale mark: (its meta page damaged)", flip(&path, newest * 4096 + 64));
    t.check("stale mark: refused, not replayed into the old index", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    let s = Store::open_with(&dir, Options { repair: true, ..opts() });
    t.check("stale mark: repair keeps both records, not the unique index", s.as_ref().is_ok_and(|s| s.count("c") == 2 && !s.index_names("c").iter().any(|n| n == "k") && s.check().is_ok()));
    drop(s);
    rm(&dir);
}

/// a repair conversion cut off after its meta page, before the files of 0.2.2 were kept or
/// removed: legacy.keep names the one the repair could not use, and the next open keeps it as
/// .bad instead of removing it with the rest
fn legacy_keep_after_crash(t: &mut T) {
    let dir = tmp("store3-legacy-keep");
    let _ = plat::fs::mkdir_private(&dir);
    let mut snap = old_snapshot(2, &[("c", alloc::vec![(String::from("a"), rec(1))])]);
    snap[1] ^= 0x10;
    let snap_name = "snap-0000000000000002.bcs";
    let _ = plat::write_file(&plat::fs::join(&dir, snap_name), &snap);
    let _ = plat::write_file(&plat::fs::join(&dir, "wal-0000000000000003.log"), &raw_frame(b"BCW1", 3, br#"[["put","c","b",{"n":2}]]"#));
    let bad = plat::fs::join(&dir, &format!("{snap_name}.bad"));
    t.check("legacy keep: (converted with repair, the snapshot kept)", Store::open_with(&dir, Options { repair: true, ..opts() }).is_ok_and(|s| s.recovery().migrated && s.count("c") == 1) && plat::read_file(&bad).is_some_and(|b| b == snap));
    t.check("legacy keep: the list is gone after it", !has(&files_of(&dir), "legacy.keep"));
    // the state a crash after the meta page leaves: the snapshot under its old name, the list
    if !(plat::rename(&bad, &plat::fs::join(&dir, snap_name)) && plat::write_file(&plat::fs::join(&dir, "legacy.keep"), snap_name.as_bytes())) {
        t.check("legacy keep: (the state a crash leaves made)", false);
        rm(&dir);
        return;
    }
    t.check("legacy keep: the next open opens", Store::open_with(&dir, opts()).is_ok_and(|s| s.count("c") == 1));
    let files = files_of(&dir);
    t.check("legacy keep: ... and keeps the snapshot as .bad", plat::read_file(&bad).is_some_and(|b| b == snap) && !files.iter().any(|f| datastore_legacy(f)) && !has(&files, "legacy.keep"));
    rm(&dir);
}

/// the other meta slot holding another valid meta page of the current generation (here another
/// store's): check() finds it -- the next open would take slot 0 of two equal generations (not
/// on Windows: no other handle may write a file the store holds open)
fn same_generation_slot(t: &mut T) {
    if cfg!(windows) {
        return;
    }
    // (each folder reserved only when it is needed: a failed open leaves no other behind)
    let other = tmp("store3-same-generation-other");
    // both: generation 1 in both slots, then generation 2 in slot 1
    {
        let Some(o) = opened(t, &other, Store::open_with(&other, opts())) else { return };
        let _ = o.put("x", "other", rec(7));
        let _ = o.compact();
    }
    let page = plat::read_file(&data_of(&other)).and_then(|b| b.get(4096..8192).map(Vec::from)).unwrap_or_default();
    rm(&other);
    let dir = tmp("store3-same-generation");
    let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
    let _ = s.put("c", "a", rec(1));
    let _ = s.compact();
    t.check("check from the disk: (both slots fine before)", s.check().is_ok());
    let path = data_of(&dir);
    let copied = page.len() == 4096 && plat::File::open(&path, plat::FO_RW).is_some_and(|f| f.write_at(0, &page) == Some(4096));
    t.check("check from the disk: finds another meta page of the current generation", copied && matches!(s.check(), Err(StoreError::Corrupt(_))));
    drop(s);
    rm(&dir);
}

/// the magic of a frame changed to the other kind's (outside its digest) in a store whose meta
/// page shows its kind: damage, not another key -- repair keeps the frames before it
fn frame_kind(t: &mut T) {
    let dir = tmp("store3-frame-kind");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        for i in 0..3u64 {
            let _ = s.put("c", &format!("r{i}"), rec(i));
        }
    }
    // the second frame's magic: BCW1 -> BCW2
    let wal = plat::read_file(&wal_of(&dir)).unwrap_or_default();
    let second = wal.windows(4).enumerate().filter(|(_, w)| *w == b"BCW1").nth(1).map(|(i, _)| i);
    let changed = second.is_some_and(|at| {
        let mut b = wal.clone();
        b[at + 3] = b'2';
        plat::write_file(&wal_of(&dir), &b)
    });
    t.check("frame of the other kind: (changed)", changed);
    t.check("frame of the other kind: Corrupt, not Key", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    let s = Store::open_with(&dir, Options { repair: true, ..opts() });
    t.check("frame of the other kind: repair keeps the frame before it", s.as_ref().is_ok_and(|s| s.count("c") == 1 && s.get("c", "r0") == Some(rec(0)) && s.recovery().repaired.is_some()));
    drop(s);
    rm(&dir);
}

/// collections that had an index, emptied, their index dropped: their catalog entries go too,
/// so the catalog does not grow with every collection there ever was (pages in use against a
/// store that never had them)
fn empty_collection_dropped(t: &mut T) {
    let dir = tmp("store3-empty-coll");
    let name = |i: u32| format!("a-short-lived-collection-with-a-long-name-{i:03}");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.write(|_, tx| {
            for i in 0..200 {
                tx.put(&name(i), "x", rec(i as u64));
            }
            Ok::<(), StoreError>(())
        });
        for i in 0..200 {
            let _ = s.add_index(&name(i), "n", Index::field("n"));
        }
        let _ = s.write(|_, tx| {
            for i in 0..200 {
                tx.delete(&name(i), "x");
            }
            Ok::<(), StoreError>(())
        });
        let _ = s.compact();
        let dropped = (0..200).all(|i| s.drop_index(&name(i), "n").is_ok_and(|b| b));
        t.check("empty collections: (indexes dropped)", dropped && s.compact().is_ok());
    }
    let used = |dir: &str| Store::open_with(dir, opts()).map(|s| {
        let _ = s.compact();
        let (pages, free) = s.pages();
        pages - free
    });
    // (reserved only now: a failed open above leaves it out)
    let plain = tmp("store3-empty-coll-none");
    let none = {
        let _ = Store::open_with(&plain, opts()).map(|s| s.put("other", "y", rec(1)));
        used(&plain)
    };
    let (had, never) = (used(&dir).unwrap_or(u64::MAX), none.unwrap_or(0));
    t.check(&format!("empty collections: gone from the catalog ({had} pages in use, {never} without them)"), had <= never + 1);
    t.check("empty collections: ... and none counts", Store::open_with(&dir, opts()).is_ok_and(|s| (0..200).all(|i| s.count(&name(i)) == 0 && s.index_names(&name(i)).is_empty()) && s.check().is_ok()));
    rm(&dir);
    rm(&plain);
}

/// the rename of a file to keep fails at run time (and the removal of the others would work):
/// the open succeeds, removes no file of 0.2.2 and keeps legacy.keep, so the next open tries again.
/// Linux only: the store's folder is made so long (PATH_MAX, 4096 with the end) that
/// the snapshot's path fits and its .bad name is 4 bytes too long -- ENAMETOOLONG for the
/// rename, while a delete of the snapshot would go through
fn legacy_keep_rename_fails(t: &mut T) {
    // (not on Android: plat puts the app's cache folder in front of /tmp before the path goes to
    // the system, so the length would not be the one counted here)
    if !cfg!(target_os = "linux") {
        return;
    }
    let root = tmp("store3-legacy-long");
    let snap_name = "snap-0000000000000002.bcs";
    // the folder: as long as the snapshot's path is 4095 bytes
    let want = 4095 - 1 - snap_name.len();
    let mut dir = root.clone();
    while want - dir.len() > 256 {
        dir = plat::fs::join(&dir, &"d".repeat(250));
    }
    dir = plat::fs::join(&dir, &"e".repeat(want - dir.len() - 1));
    if dir.len() != want || !plat::fs::mkdir_private(&dir) {
        t.check("legacy keep, rename fails: (the long folder)", false);
        rm(&root);
        return;
    }
    let mut snap = old_snapshot(2, &[("c", alloc::vec![(String::from("a"), rec(1))])]);
    snap[1] ^= 0x10;
    let old = plat::fs::join(&dir, snap_name);
    // (written in place: plat::write_file goes through a longer temporary name)
    let put = |path: &str, b: &[u8]| plat::File::open(path, plat::FO_WRITE).is_some_and(|f| f.write_at(0, b) == Some(b.len()));
    let made = put(&old, &snap) && put(&plat::fs::join(&dir, "wal-0000000000000003.log"), &raw_frame(b"BCW1", 3, br#"[["put","c","b",{"n":2}]]"#));
    let s = Store::open_with(&dir, Options { repair: true, ..opts() });
    let why = match &s {
        Ok(s) => format!("{:?}", s.recovery().repaired),
        Err(e) => format!("{e}"),
    };
    t.check(&format!("legacy keep, rename fails: the conversion opens (made {made}: {why})"), made && s.as_ref().is_ok_and(|s| s.recovery().migrated && s.count("c") == 1 && s.recovery().repaired.as_deref().is_some_and(|r| r.contains("could not be renamed"))));
    drop(s);
    let files = files_of(&dir);
    t.check("legacy keep, rename fails: ... removes no file of 0.2.2 and keeps the list", plat::read_file(&old).is_some_and(|b| b == snap) && has(&files, "wal-0000000000000003.log") && has(&files, "legacy.keep"));
    t.check("legacy keep, rename fails: ... and the next open there loses nothing", Store::open_with(&dir, opts()).is_ok_and(|s| s.count("c") == 1) && plat::read_file(&old).is_some_and(|b| b == snap) && has(&files_of(&dir), "legacy.keep"));
    // the store moved (closed) to a short path: the next open does the keeping it could not
    let short = tmp("store3-legacy-short");
    if !plat::rename(&dir, &short) {
        t.check("legacy keep, rename fails: (the store moved to a short path)", false);
        rm(&short);
        rm(&root);
        return;
    }
    let opened_ok = Store::open_with(&short, opts()).is_ok_and(|s| s.count("c") == 1);
    let files = files_of(&short);
    t.check("legacy keep, rename fails: ... moved, the next open keeps it as .bad", opened_ok && plat::read_file(&plat::fs::join(&short, &format!("{snap_name}.bad"))).is_some_and(|b| b == snap) && !files.iter().any(|f| datastore_legacy(f)) && !has(&files, "legacy.keep"));
    rm(&short);
    rm(&root);
}

/// the crash verifier of tools/ds_crash.py checks the stored definitions of its indexes before
/// it adds them again (which would build a wrong one anew): with no records every definition
/// finds the same nothing, so a store made wrong on purpose -- n or tag on the field uid, uid not
/// unique -- must fail it, and one made right pass
fn crash_verify_definitions(t: &mut T) {
    let made_all = |n: Index, uid: Index, tag: Index| {
        let dir = tmp("store3-verify-defs");
        let ok = Store::open_with(&dir, opts()).is_ok_and(|s| s.add_index("m", "n", n).is_ok() && s.add_index("m", "uid", uid).is_ok() && s.add_index("m", "tag", tag).is_ok());
        (dir, ok)
    };
    let made = |n: Index, uid: Index| made_all(n, uid, Index::field("tag"));
    let made_tag = |tag: Index| made_all(Index::field("n"), Index::field("uid").unique(), tag);
    let (dir, ok) = made(Index::field("n"), Index::field("uid").unique());
    let r = crate::dstool::verify_dir(&dir, 4, 0, false);
    t.check(&format!("crash verifier: the right definitions pass ({r:?})"), ok && r.is_ok());
    rm(&dir);
    let (dir, ok) = made(Index::field("uid"), Index::field("uid").unique());
    t.check("crash verifier: n on the field uid fails, with no records", ok && crate::dstool::verify_dir(&dir, 4, 0, false).is_err_and(|e| e.contains("index n does not index the field n")));
    rm(&dir);
    let (dir, ok) = made(Index::field("n"), Index::field("uid"));
    t.check("crash verifier: a uid that is not unique fails", ok && crate::dstool::verify_dir(&dir, 4, 0, false).is_err_and(|e| e.contains("index uid is not unique")));
    rm(&dir);
    // tag on the field uid: the probe's uid and tag differ, so it does not find the probe
    let (dir, ok) = made_tag(Index::field("uid"));
    t.check("crash verifier: tag on the field uid fails, with no records", ok && crate::dstool::verify_dir(&dir, 4, 0, false).is_err_and(|e| e.contains("index tag does not index the field tag")));
    rm(&dir);
    // n unique and uid not: the conflict on n must not pass for uniqueness on uid
    let (dir, ok) = made(Index::field("n").unique(), Index::field("uid"));
    t.check("crash verifier: n unique and uid not fails on both", ok && crate::dstool::verify_dir(&dir, 4, 0, false).is_err_and(|e| e.contains("index uid is not unique") && e.contains("index n or tag is unique")));
    rm(&dir);
}

/// both slots hold a valid meta page of the same generation, and they differ (here another
/// store's in slot 0): the open took slot 0 without a word -- now neither proves it is the newer,
/// so with an empty log the open is Corrupt, and repair takes the one with the higher seq
fn same_generation_open(t: &mut T) {
    let other = tmp("store3-same-gen-open-other");
    // an empty store at generation 2 (seq 2) ...
    {
        let Some(o) = opened(t, &other, Store::open_with(&other, opts())) else { return };
        let _ = o.put("x", "a", rec(1));
        let _ = o.delete("x", "a");
        let _ = o.compact();
    }
    let page = plat::read_file(&data_of(&other)).and_then(|b| b.get(4096..8192).map(Vec::from)).unwrap_or_default();
    rm(&other);
    // ... in slot 0 of a store with records at generation 2 (seq 3, in slot 1)
    let dir = tmp("store3-same-gen-open");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        for i in 0..3u64 {
            let _ = s.put("c", &format!("r{i}"), rec(i));
        }
        let _ = s.compact();
    }
    let path = data_of(&dir);
    let mut b = plat::read_file(&path).unwrap_or_default();
    let copied = page.len() == 4096 && b.len() >= 4096 && {
        b[..4096].copy_from_slice(&page);
        plat::write_file(&path, &b)
    };
    t.check("same generation: (another meta page of it in slot 0)", copied);
    t.check("same generation: the open is Corrupt, not slot 0", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    let s = Store::open_with(&dir, Options { repair: true, ..opts() });
    t.check("same generation: repair takes the higher seq", s.as_ref().is_ok_and(|s| s.count("c") == 3 && s.recovery().repaired.is_some() && s.check().is_ok()));
    drop(s);
    t.check("same generation: ... and opens so", Store::open_with(&dir, opts()).is_ok_and(|s| s.count("c") == 3));
    rm(&dir);
}

/// a unique index rebuilt by a repair fails at a duplicate late in the records, after its build
/// wrote a batch of entries (16 MiB) into its tree: the repair leaves the index out, and the
/// pages that batch took go back to the free ones instead of staying in the file, used by
/// nothing (pages in use against the same store after vacuum, which copies what is reachable)
fn failed_build_freed(t: &mut T) {
    let dir = tmp("store3-failed-build");
    let key = |i: u32| format!("{}{i:05}", "k".repeat(900));
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.write(|_, tx| {
            for i in 0..10_000u32 {
                tx.put("c", &format!("r{i:05}"), Value::object([("k", Value::string(key(i)))]));
            }
            Ok::<(), StoreError>(())
        });
        let added = s.add_index("c", "k", Index::field("k").unique()).is_ok() && s.compact().is_ok();
        // the unique index dropped, a duplicate of the first key last in id order
        let dup = s.drop_index("c", "k").is_ok_and(|b| b) && s.put("c", "z-last", Value::object([("k", Value::string(key(0)))])).is_ok();
        t.check("failed build: (indexed, dropped, a duplicate)", added && dup);
    }
    // the drop's meta page is the newest: damaged, so repair builds the indexes anew
    let path = data_of(&dir);
    let b = plat::read_file(&path).unwrap_or_default();
    let generation = |slot: usize| b.get(slot * 4096 + 12..slot * 4096 + 20).map_or(0, |g| u64::from_le_bytes([g[0], g[1], g[2], g[3], g[4], g[5], g[6], g[7]]));
    let newest = if generation(0) > generation(1) { 0 } else { 1 };
    drop(b);
    t.check("failed build: (its meta page damaged)", flip(&path, newest * 4096 + 64));
    let s = Store::open_with(&dir, Options { repair: true, ..opts() });
    let ok = s.as_ref().is_ok_and(|s| s.count("c") == 10_001 && !s.index_names("c").iter().any(|n| n == "k") && s.check().is_ok());
    let used = |s: &Store| {
        let (pages, free) = s.pages();
        pages - free
    };
    let before = s.as_ref().map_or(u64::MAX, used);
    let after = s.as_ref().ok().filter(|s| s.vacuum().is_ok()).map_or(0, used);
    t.check(&format!("failed build: the repair leaves the index out, its pages free ({before} pages in use, {after} after vacuum)"), ok && before <= after + 64);
    drop(s);
    rm(&dir);
}

/// index entries carry the record's id: a small frame can make far more entry bytes than it
/// holds. A transaction of more than 64 MiB of them is TooLarge before its frame is written, and
/// the entries the overlays hold call for a checkpoint like the log does (snapshot_bytes)
fn index_entry_budget(t: &mut T) {
    let dir = tmp("store3-entry-budget");
    let o = Options { snapshot_bytes: 1 << 20, ..opts() };
    let Some(s) = opened(t, &dir, Store::open_with(&dir, o)) else { return };
    let _ = s.add_index("c", "a", Index::field("a"));
    let wide = |i: u32, n: u32| (format!("{}{i:05}", "x".repeat(990)), Value::Array((0..n).map(|k| Value::u64(k as u64)).collect()));
    // 8 records of 10 000 keys with ids of 995 bytes: about 80 MB of entries in a frame of 400 KB
    let before = s.seq();
    let r = s.write(|_, tx| {
        for i in 0..8 {
            let (id, a) = wide(i, 10_000);
            tx.put("c", &id, Value::object([("a", a)]));
        }
        Ok::<(), StoreError>(())
    });
    t.check("index entries: a transaction over 64 MiB of them is TooLarge", matches!(r, Err(StoreError::TooLarge)) && s.seq() == before && s.count("c") == 0);
    // ... with nothing in the log: read right after, the store closed (add_index emptied it)
    drop(s);
    t.check("index entries: ... and nothing went into the log", plat::read_file(&wal_of(&dir)).is_some_and(|b| b.is_empty()));
    let Some(s) = opened(t, &dir, Store::open_with(&dir, o)) else { return };
    // one record of 1 200 keys: about 1.2 MB of entries, the frame 7 KB -- past snapshot_bytes
    // (1 MiB) by its entries alone: a checkpoint empties the log
    let (id, a) = wide(0, 1_200);
    t.check("index entries: (a record of many keys)", s.put("c", &id, Value::object([("a", a)])).is_ok() && s.count("c") == 1);
    drop(s);
    t.check("index entries: ... their bytes in memory call for a checkpoint", plat::read_file(&wal_of(&dir)).is_some_and(|b| b.is_empty()));
    t.check("index entries: ... and the store opens with them", Store::open_with(&dir, o).is_ok_and(|s| s.find("c", "a", &Key::from(1199u64)).is_ok_and(|r| r.len() == 1) && s.check().is_ok()));
    // deleting it: 1 200 forward entries go -- they count too, and call for a checkpoint
    t.check("index entries: (the record deleted)", Store::open_with(&dir, o).is_ok_and(|s| s.delete("c", &id).is_ok()));
    t.check("index entries: ... the entries a delete takes away count too", plat::read_file(&wal_of(&dir)).is_some_and(|b| b.is_empty()) && Store::open_with(&dir, o).is_ok_and(|s| s.count("c") == 0 && s.find("c", "a", &Key::from(1u64)).is_ok_and(|r| r.is_empty())));
    rm(&dir);
    attach_budget(t);
}

/// a stored Index::by added again after records changed: its keys for them, over 64 MiB of
/// entries here, are not worked out in memory -- add_index builds the index anew after a
/// checkpoint (bounded), so the log is empty after it; the index finds every record
fn attach_budget(t: &mut T) {
    let dir = tmp("store3-attach-budget");
    let many = || Index::by(|_, v| v.get("n").and_then(Value::as_u64).map_or(Vec::new(), |n| (0..12_000u64).map(|k| Key::from(n * 100_000 + k)).collect())).version("1");
    let id = |i: u32| format!("{}{i:03}", "y".repeat(500));
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        t.check("attach budget: (an Index::by stored)", s.add_index("c", "many", many()).is_ok() && s.compact().is_ok());
    }
    {
        // after an open, not added: eleven records, about 68 MB of entries for it.  The threshold
        // far above them (128 MiB): only the 64 MiB limit of attach empties the log, not the
        // checkpoint an overlay that large would call for
        let Some(s) = opened(t, &dir, Store::open_with(&dir, Options { snapshot_bytes: 128 << 20, ..opts() })) else { return };
        let mut ok = true;
        for i in 0..11u32 {
            ok &= s.put("c", &id(i), Value::object([("n", Value::u64(i as u64))])).is_ok();
        }
        t.check("attach budget: (records changed while it was not added)", ok);
        t.check("attach budget: add_index takes it", s.add_index("c", "many", many()).is_ok() && s.find("c", "many", &Key::from(10u64 * 100_000 + 11_999)).is_ok_and(|r| r.len() == 1 && r[0].0 == id(10)));
    }
    t.check("attach budget: ... built anew after a checkpoint, not in memory", plat::read_file(&wal_of(&dir)).is_some_and(|b| b.is_empty()));
    rm(&dir);
}

/// the generation of the meta page in a slot of a page file in the clear
fn slot_generation(b: &[u8], slot: usize) -> u64 {
    b.get(slot * 4096 + 12..slot * 4096 + 20).map_or(0, |g| u64::from_le_bytes([g[0], g[1], g[2], g[3], g[4], g[5], g[6], g[7]]))
}

/// a store with one record at generation 2 (seq 1, in slot 1) -> its folder, and the meta page
/// of slot 1 of an empty store at generation 2 with seq `other_seq` (no catalog: the open has
/// no page of it to read, so only the choice between the slots decides what opens)
fn twin_stores(t: &mut T, name: &str, other_seq: u64) -> Option<(String, Vec<u8>)> {
    let other = tmp("store3-conflict-other");
    {
        let o = opened(t, &other, Store::open_with(&other, opts()))?;
        // (deletes of a record that is not there: seqs, and no catalog)
        for _ in 0..other_seq {
            let _ = o.delete("x", "none");
        }
        let _ = o.compact();
    }
    let page = plat::read_file(&data_of(&other)).and_then(|b| b.get(4096..8192).map(Vec::from)).unwrap_or_default();
    rm(&other);
    let dir = tmp(name);
    {
        let s = opened(t, &dir, Store::open_with(&dir, opts()))?;
        let _ = s.put("c", "a", rec(1));
        let _ = s.compact();
    }
    Some((dir, page))
}

/// two different meta pages of one generation: with the same seq a log that goes on proves
/// nothing (both pages claim that seq), and without wal.log neither is a first open cut off
/// whose other slot the open may write over -- Corrupt without repair in both
fn conflict_cases(t: &mut T) {
    // the same seq, and a frame that goes on from it
    let Some((dir, page)) = twin_stores(t, "store3-conflict-tie", 1) else { return };
    let path = data_of(&dir);
    let mut b = plat::read_file(&path).unwrap_or_default();
    let ok = page.len() == 4096 && b.len() >= 8192 && slot_generation(&b, 1) == slot_generation(&page, 0) && {
        b[..4096].copy_from_slice(&page);
        plat::write_file(&path, &b) && plat::write_file(&wal_of(&dir), &raw_frame(b"BCW1", 2, br#"[["put","c","b",{"n":2}]]"#))
    };
    t.check("conflict, tie: (another page of generation 2 and seq 1 in slot 0, frame 2 in the log)", ok);
    t.check("conflict, tie: the open is Corrupt though the log goes on", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    rm(&dir);
    // without wal.log
    // (the other page's seq is the higher one: the open would take it and write it over this one)
    let Some((dir, page)) = twin_stores(t, "store3-conflict-nowal", 2) else { return };
    let path = data_of(&dir);
    let mut b = plat::read_file(&path).unwrap_or_default();
    let ok = page.len() == 4096 && b.len() >= 8192 && {
        b[..4096].copy_from_slice(&page);
        plat::write_file(&path, &b) && plat::delete(&wal_of(&dir))
    };
    t.check("conflict, no log: (another page of the generation in slot 0, wal.log gone)", ok);
    t.check("conflict, no log: the open is Corrupt", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    t.check("conflict, no log: ... and wrote over neither page", plat::read_file(&path).is_some_and(|after| after.get(..8192) == b.get(..8192)));
    rm(&dir);
}

/// a log written with a larger threshold (64 MiB) opened with 1 MiB: the replay writes the
/// changes into the page file as they pass it, not all at its end (generations of meta pages
/// the open wrote)
fn replay_bound(t: &mut T) {
    let dir = tmp("store3-replay-bound");
    let big = Options { snapshot_bytes: 64 << 20, ..opts() };
    let wide = |i: u32| (format!("{}{i:02}", "w".repeat(900)), Value::Array((0..1_500u64).map(Value::u64).collect()));
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, big)) else { return };
        let _ = s.add_index("c", "a", Index::field("a"));
        let mut ok = true;
        // six records of 1 500 keys: about 1.4 MB of entries each, 8 MB in all -- no checkpoint
        for i in 0..6 {
            let (id, a) = wide(i);
            ok &= s.put("c", &id, Value::object([("a", a)])).is_ok();
        }
        t.check("replay bound: (six transactions in the log)", ok);
    }
    let before = plat::read_file(&data_of(&dir)).map_or(0, |b| slot_generation(&b, 0).max(slot_generation(&b, 1)));
    let small = Options { snapshot_bytes: 1 << 20, ..opts() };
    let opened_ok = Store::open_with(&dir, small).is_ok_and(|s| s.count("c") == 6 && s.find("c", "a", &Key::from(1_499u64)).is_ok_and(|r| r.len() == 6) && s.check().is_ok());
    let after = plat::read_file(&data_of(&dir)).map_or(0, |b| slot_generation(&b, 0).max(slot_generation(&b, 1)));
    t.check(&format!("replay bound: the replay writes checkpoints as it goes (generation {before} -> {after})"), opened_ok && after >= before + 3);
    t.check("replay bound: ... and the log is empty after the open", plat::read_file(&wal_of(&dir)).is_some_and(|b| b.is_empty()));
    rm(&dir);
}

/// generation 3 damaged, generation 2 intact, wal.log gone: no first open cut off (that is
/// generation 1 only), so the open refuses instead of copying 2 over 3 and losing what 3 held
fn no_log_later_generation(t: &mut T) {
    let dir = tmp("store3-no-log-later");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.put("c", "a", rec(1));
        let _ = s.compact();
        let _ = s.put("c", "b", rec(2));
        let _ = s.compact();
    }
    let path = data_of(&dir);
    let b = plat::read_file(&path).unwrap_or_default();
    let newest = if slot_generation(&b, 0) > slot_generation(&b, 1) { 0 } else { 1 };
    let ok = slot_generation(&b, newest) == 3 && flip(&path, newest * 4096 + 64) && plat::delete(&wal_of(&dir));
    t.check("no log, generation 3 damaged: (wal.log gone)", ok);
    t.check("no log, generation 3 damaged: the open is Corrupt, not generation 2", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    t.check("no log, generation 3 damaged: ... repair takes generation 2", Store::open_with(&dir, Options { repair: true, ..opts() }).is_ok_and(|s| s.count("c") == 1 && s.recovery().repaired.is_some() && s.check().is_ok()));
    rm(&dir);
}

/// two meta pages of one generation and seq: one with a unique index, one (an empty store's)
/// without, and a frame after them that puts a duplicate -- repair takes the lower slot and
/// builds the indexes anew, leaving out the unique one the records do not fit (it was put in
/// with two holders)
fn tie_repair_rebuilds(t: &mut T) {
    let other = tmp("store3-tie-repair-other");
    {
        // an empty store at generation 3, seq 2
        let Some(o) = opened(t, &other, Store::open_with(&other, opts())) else { return };
        let _ = o.delete("x", "none");
        let _ = o.compact();
        let _ = o.delete("x", "none");
        let _ = o.compact();
    }
    let ob = plat::read_file(&data_of(&other)).unwrap_or_default();
    rm(&other);
    let dir = tmp("store3-tie-repair");
    {
        // generation 2 (add_index, seq 1), generation 3 (seq 2): a unique index over a record
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let _ = s.add_index("c", "k", Index::field("k").unique());
        let _ = s.put("c", "r1", Value::object([("k", Value::string("x"))]));
        let _ = s.compact();
    }
    let path = data_of(&dir);
    let mut b = plat::read_file(&path).unwrap_or_default();
    let (mine, theirs) = (if slot_generation(&b, 0) == 3 { 0 } else { 1 }, if slot_generation(&ob, 0) == 3 { 0 } else { 1 });
    // this store's generation 3 in slot 0, the other's in slot 1: the tie takes slot 0
    let ok = b.len() >= 8192 && ob.len() >= 8192 && slot_generation(&b, mine) == 3 && slot_generation(&ob, theirs) == 3 && {
        let (m, o) = (b[mine * 4096..mine * 4096 + 4096].to_vec(), ob[theirs * 4096..theirs * 4096 + 4096].to_vec());
        b[..4096].copy_from_slice(&m);
        b[4096..8192].copy_from_slice(&o);
        plat::write_file(&path, &b) && plat::write_file(&wal_of(&dir), &raw_frame(b"BCW1", 3, br#"[["put","c","r2",{"k":"x"}]]"#))
    };
    t.check("tie repaired: (a unique index in slot 0, an empty store's page of the same generation and seq in slot 1, a duplicate after them)", ok);
    t.check("tie repaired: refused without repair", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    let s = Store::open_with(&dir, Options { repair: true, ..opts() });
    t.check("tie repaired: repair keeps both records, not the unique index", s.as_ref().is_ok_and(|s| s.count("c") == 2 && !s.index_names("c").iter().any(|n| n == "k") && s.check().is_ok()));
    drop(s);
    rm(&dir);
}

/// a transaction changes a record elsewhere that keeps its unique key, and gives the key to
/// another record too: the first is still its holder -- Conflict (the keys that stay are not
/// held in memory, so the check finds the holder in the index)
fn unique_kept_by_changed(t: &mut T) {
    let dir = tmp("store3-unique-kept");
    let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
    let _ = s.add_index("c", "k", Index::field("k").unique());
    let a = Value::object([("k", Value::string("x")), ("n", Value::u64(1))]);
    let _ = s.put("c", "a", a.clone());
    // (the transaction refused as a whole: a as it was, no b)
    let untouched = |s: &Store| s.get("c", "a") == Some(a.clone()) && s.get("c", "b").is_none();
    let r = s.write(|_, tx| {
        tx.put("c", "a", Value::object([("k", Value::string("x")), ("n", Value::u64(2))]));
        tx.put("c", "b", Value::object([("k", Value::string("x"))]));
        Ok::<(), StoreError>(())
    });
    t.check("unique, kept by a changed record: another record with its key is a Conflict", matches!(r, Err(StoreError::Conflict(_))) && untouched(&s));
    // the same after a checkpoint (the holder in the tree, not the overlay)
    if s.compact().is_err() {
        t.check("unique, kept by a changed record: (a checkpoint)", false);
        drop(s);
        rm(&dir);
        return;
    }
    let r = s.write(|_, tx| {
        tx.put("c", "a", Value::object([("k", Value::string("x")), ("n", Value::u64(3))]));
        tx.put("c", "b", Value::object([("k", Value::string("x"))]));
        Ok::<(), StoreError>(())
    });
    t.check("unique, kept by a changed record: ... also after a checkpoint", matches!(r, Err(StoreError::Conflict(_))) && untouched(&s));
    drop(s);
    rm(&dir);
}

/// the replay of an open with repair writes checkpoints as the changes pass the threshold too
/// (while it knows no damage), as replay_bound does without repair
fn replay_bound_repair(t: &mut T) {
    let dir = tmp("store3-replay-bound-repair");
    let big = Options { snapshot_bytes: 64 << 20, ..opts() };
    let wide = |i: u32| (format!("{}{i:02}", "v".repeat(900)), Value::Array((0..1_500u64).map(Value::u64).collect()));
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, big)) else { return };
        let _ = s.add_index("c", "a", Index::field("a"));
        let mut ok = true;
        for i in 0..6 {
            let (id, a) = wide(i);
            ok &= s.put("c", &id, Value::object([("a", a)])).is_ok();
        }
        t.check("replay bound, repair: (six transactions in the log)", ok);
    }
    let before = plat::read_file(&data_of(&dir)).map_or(0, |b| slot_generation(&b, 0).max(slot_generation(&b, 1)));
    let small = Options { snapshot_bytes: 1 << 20, repair: true, ..opts() };
    let opened_ok = Store::open_with(&dir, small).is_ok_and(|s| s.count("c") == 6 && s.check().is_ok());
    let after = plat::read_file(&data_of(&dir)).map_or(0, |b| slot_generation(&b, 0).max(slot_generation(&b, 1)));
    t.check(&format!("replay bound, repair: checkpoints as it goes (generation {before} -> {after})"), opened_ok && after >= before + 3);
    rm(&dir);
}

/// a page file without a valid meta page is kept aside by a repair: a DATA.BAD already there
/// counts as data.bad (a file system that ignores case would make them one file, and the rename
/// would replace it) -- the name is data.bad.2, and DATA.BAD stays as it was
fn bad_name_any_case(t: &mut T) {
    let dir = tmp("store3-bad-case");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        for i in 0..20u64 {
            let _ = s.put("c", &format!("r{i:02}"), rec(i));
        }
        let _ = s.compact();
        let _ = s.put("c", "late", rec(99));
    }
    let path = data_of(&dir);
    let mut b = plat::read_file(&path).unwrap_or_default();
    let upper = plat::fs::join(&dir, "DATA.BAD");
    let ok = b.len() >= 8192 && {
        b[..8192].fill(0x5a);
        plat::write_file(&path, &b) && plat::write_file(&upper, b"an older file kept aside")
    };
    t.check("bad name, any case: (no valid meta page, a DATA.BAD beside)", ok);
    let s = Store::open_with(&dir, Options { repair: true, ..opts() });
    t.check("bad name, any case: repair starts again from the log", s.as_ref().is_ok_and(|s| s.get("c", "late") == Some(rec(99))));
    drop(s);
    let files = files_of(&dir);
    t.check("bad name, any case: the page file is kept as data.bad.2, DATA.BAD as it was", has(&files, "data.bad.2") && !has(&files, "data.bad") && plat::read_file(&plat::fs::join(&dir, "data.bad.2")).is_some_and(|x| x == b) && plat::read_file(&upper).is_some_and(|x| x == b"an older file kept aside"));
    rm(&dir);
}

/// a log of 0.2.2 without a snapshot: its first frame, read in the clear, shows the store's kind,
/// so a second frame whose magic says sealed (outside its digest) is damage -- Corrupt, and
/// repair converts the first -- not another key that repair cannot touch
fn legacy_kind_in_segment(t: &mut T) {
    let dir = tmp("store3-legacy-kind");
    let _ = plat::fs::mkdir_private(&dir);
    let mut log = raw_frame(b"BCW1", 1, br#"[["put","c","a",{"n":1}]]"#);
    let mut second = raw_frame(b"BCW1", 2, br#"[["put","c","b",{"n":2}]]"#);
    second[3] = b'2';
    log.extend(&second);
    let _ = plat::write_file(&plat::fs::join(&dir, "wal-0000000000000001.log"), &log);
    t.check("legacy, kind in a segment: Corrupt, not Key", matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))));
    t.check("legacy, kind in a segment: repair converts the frame before", Store::open_with(&dir, Options { repair: true, ..opts() }).is_ok_and(|s| s.recovery().migrated && s.count("c") == 1 && s.get("c", "a") == Some(Value::object([("n", Value::u64(1))]))));
    rm(&dir);
}

/// a record of 40 KB (an overflow chain) replaced by a small one in the log, its chain damaged:
/// a repair whose replay writes a checkpoint (the threshold tiny) meets the damage when it frees
/// the chain -- it goes on to the tolerant rewrite and keeps the new value instead of failing
fn replay_over_damaged_chain(t: &mut T) {
    let dir = tmp("store3-damaged-chain");
    let big = Value::object([("s", Value::string("q".repeat(40_000)))]);
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, Options { snapshot_bytes: 64 << 20, ..opts() })) else { return };
        let _ = s.put("c", "other", rec(1));
        let _ = s.put("c", "big", big);
        let _ = s.compact();
        let _ = s.put("c", "big", rec(7));
    }
    // a page of the chain: kind 3, full of q
    let path = data_of(&dir);
    let b = plat::read_file(&path).unwrap_or_default();
    let page = (2..b.len() / 4096).map(|p| p * 4096).find(|&p| b[p] == 3 && b[p + 200..p + 260].iter().all(|&x| x == b'q'));
    t.check("damaged chain: (a page of the old value's chain damaged)", page.is_some_and(|at| flip(&path, at + 300)));
    let s = Store::open_with(&dir, Options { repair: true, snapshot_bytes: 1, ..opts() });
    t.check("damaged chain: repair keeps the new value", s.as_ref().is_ok_and(|s| s.get("c", "big") == Some(rec(7)) && s.get("c", "other") == Some(rec(1)) && s.check().is_ok()));
    drop(s);
    rm(&dir);
}

/// check() reads the entries of each index against the records (no reader shows an entry
/// without its record): a store whose indexes match after deletes, updates and checkpoints
/// passes (the counterparts, made by changing pages: forged_index, forged_free)
fn index_entries_checked(t: &mut T) {
    let dir = tmp("store3-index-entries");
    let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
    // (each change made, or the check would be of another store)
    let mut ok = s.add_index("c", "tags", Index::field("tags")).is_ok() && s.add_index("c", "u", Index::field("u").unique()).is_ok();
    for i in 0..300u64 {
        let tags: Vec<Value> = (0..i % 4).map(|k| Value::string(format!("t{}", (i + k) % 7))).collect();
        ok &= s.put("c", &format!("r{i:03}"), Value::object([("tags", Value::Array(tags)), ("u", Value::u64(i))])).is_ok();
    }
    ok &= s.compact().is_ok();
    for i in (0..300u64).step_by(3) {
        ok &= s.delete("c", &format!("r{i:03}")).is_ok();
    }
    for i in (1..300u64).step_by(5) {
        ok &= s.put("c", &format!("r{i:03}"), Value::object([("tags", Value::Array(alloc::vec![Value::string("new")])), ("u", Value::u64(1000 + i))])).is_ok();
    }
    // (300, a third deleted, 20 of those put again among every fifth)
    t.check("index entries checked: (the changes made)", ok && s.count("c") == 220);
    t.check("index entries checked: a store whose indexes match passes check()", s.compact().is_ok() && s.check().is_ok());
    drop(s);
    rm(&dir);
}

/// a snapshot of 0.2.2 whose first bytes say it is of the other kind, or of another key, while the
/// rest is of the right one: a damaged snapshot, which a repair passes over for the one before --
/// not StoreError::Key, which no repair gets past.  The other kind and another key stay Key
fn legacy_snapshot_head(t: &mut T) {
    let key = [6u8; 32];
    let colls = |n: u64| [("c", (0..n).map(|i| (format!("s{i}"), secret_rec(i))).collect::<Vec<_>>())];
    // what, sealed, the byte damaged and how (BCE1 to BCS1, the key id, BCS1 to BCE1), what is left
    let magic = b'E' ^ b'S';
    // (a sealed one has at least 116 bytes, one in the clear 48)
    let cases = [
        ("sealed, its magic", true, 2usize, magic, None),
        ("sealed, its key id", true, 9, 0x10, None),
        ("in the clear, its magic", false, 2, magic, None),
        ("sealed, cut to another magic", true, 2, magic, Some(4)),
        ("sealed, another magic, cut behind the key id", true, 2, magic, Some(60)),
        ("in the clear, cut to another magic", false, 2, magic, Some(4)),
        ("in the clear, another magic, cut to 115 bytes", false, 2, magic, Some(115)),
    ];
    for (what, sealed, at, x, cut) in cases {
        let dir = tmp("store3-legacy-head");
        let snap = |seq: u64, n: u64| if sealed { old_sealed(&key, seq, &colls(n)) } else { old_snapshot(seq, &colls(n)) };
        let (old, new) = ("snap-0000000000000002.bcs", "snap-0000000000000003.bcs");
        let path = |n: &str| plat::fs::join(&dir, n);
        let mut newest = snap(3, 3);
        newest[at] ^= x;
        let long = newest.len() > 115;
        newest.truncate(cut.unwrap_or(usize::MAX));
        let ok = long && plat::fs::mkdir_private(&dir) && plat::write_file(&path(old), &snap(2, 2)) && plat::write_file(&path(new), &newest);
        let open = |repair: bool, k: Option<&[u8; 32]>| match k {
            Some(k) => Store::open_encrypted(&dir, Options { repair, ..opts() }, k),
            None => Store::open_with(&dir, Options { repair, ..opts() }),
        };
        let (right, other) = if sealed { (Some(&key), Some(&[7u8; 32])) } else { (None, Some(&key)) };
        t.check(&format!("legacy snapshot, {what}: damage without repair"), ok && matches!(open(false, right), Err(StoreError::Corrupt(_))));
        t.check(&format!("legacy snapshot, {what}: another key or kind is Key with repair too"), matches!(open(true, other), Err(StoreError::Key(_))) && (!sealed || matches!(open(true, None), Err(StoreError::Key(_)))));
        let s = open(true, right);
        t.check(&format!("legacy snapshot, {what}: repair takes the one before"), s.as_ref().is_ok_and(|s| s.recovery().migrated && s.recovery().repaired.is_some() && s.count("c") == 2 && s.get("c", "s1") == Some(secret_rec(1))));
        drop(s);
        t.check(&format!("legacy snapshot, {what}: ... and keeps the damaged one"), plat::read_file(&path(&format!("{new}.bad"))).is_some_and(|b| b == newest));
        rm(&dir);
    }
}

/// a conversion of 0.2.2 done, cut off before its old files went; the next open is a repair that
/// leaves records of a damaged page out: the files of 0.2.2 still hold them, so they are kept as
/// .bad instead of removed
fn legacy_kept_on_lossy_repair(t: &mut T) {
    let dir = tmp("store3-legacy-lossy");
    let _ = plat::fs::mkdir_private(&dir);
    let mut log = Vec::new();
    for i in 0..200u64 {
        log.extend(raw_frame(b"BCW1", i + 1, format!("[[\"put\",\"c\",\"r{i:03}\",{{\"n\":{i},\"pad\":\"{}\"}}]]", "p".repeat(100)).as_bytes()));
    }
    let old = plat::fs::join(&dir, "wal-0000000000000001.log");
    let converted = plat::write_file(&old, &log) && Store::open_with(&dir, opts()).is_ok_and(|s| s.recovery().migrated && s.count("c") == 200);
    // the old file back (the crash took its removal), a page of records damaged
    let path = data_of(&dir);
    let at = leaf_with(&path, b"r150");
    // what must be left: the records that are not on the page, from the intact file
    let page = plat::read_file(&path).and_then(|b| b.get(at?..at? + 4096).map(Vec::from)).unwrap_or_default();
    let want: Vec<(String, Value)> = (0..200u64).filter(|i| !page.windows(4).any(|w| w == format!("r{i:03}").as_bytes())).map(|i| (format!("r{i:03}"), Value::object([("n", Value::u64(i)), ("pad", Value::string("p".repeat(100)))]))).collect();
    let damaged = converted && plat::write_file(&old, &log) && at.is_some_and(|at| flip(&path, at + 100)) && want.len() > 100 && want.len() < 200;
    t.check("legacy, lossy repair: (converted, the old log back, a record page damaged)", damaged);
    let s = Store::open_with(&dir, opts());
    t.check("legacy, lossy repair: an open without repair finds the damage and leaves the old log", s.as_ref().is_ok_and(|s| s.damage().is_some() && matches!(s.put("c", "r999", rec(1)), Err(StoreError::Corrupt(_)))) && plat::read_file(&old).is_some_and(|b| b == log));
    drop(s);
    // legacy.keep cannot be written (a folder has its name): nothing is published, so the old
    // log is not left to an open that would remove it
    let (before, block) = (plat::read_file(&path), plat::fs::join(&dir, "legacy.keep"));
    let blocked = plat::fs::mkdir_private(&block);
    t.check("legacy, lossy repair: not before the old log is named in legacy.keep", blocked && matches!(Store::open_with(&dir, Options { repair: true, ..opts() }), Err(StoreError::Io(_))) && before.is_some() && plat::read_file(&path) == before && plat::read_file(&old).is_some_and(|b| b == log));
    plat::delete(&block);
    let s = Store::open_with(&dir, Options { repair: true, ..opts() });
    t.check("legacy, lossy repair: repair leaves out the records of the page only", s.as_ref().is_ok_and(|s| s.list("c") == want && s.recovery().repaired.is_some()));
    drop(s);
    let files = files_of(&dir);
    t.check("legacy, lossy repair: the old log is kept as .bad, not removed", plat::read_file(&plat::fs::join(&dir, "wal-0000000000000001.log.bad")).is_some_and(|b| b == log) && !files.iter().any(|f| datastore_legacy(f)));
    t.check("legacy, lossy repair: ... and stays at the next open", Store::open_with(&dir, opts()).is_ok_and(|s| s.list("c") == want) && plat::read_file(&plat::fs::join(&dir, "wal-0000000000000001.log.bad")).is_some_and(|b| b == log));
    rm(&dir);
}

/// the check of a page in the clear, as lib/datastore/page.rs works it out
fn page_check(page: usize, b: &[u8]) -> [u8; 16] {
    let c = &b[page * 4096..page * 4096 + 4056];
    let mut out = [0u8; 16];
    out[..8].copy_from_slice(&compress::xxh64(c, 0x4a46_5031_0000_0000 | page as u64).to_le_bytes());
    out[8..].copy_from_slice(&compress::xxh64(c, page as u64 ^ 0x9e37_79b9_7f4a_7c15).to_le_bytes());
    out
}

/// a page of a file in the clear was changed on purpose (`old`: its check before): every pointer
/// to it gets its new check, and so on up to the meta pages and their digest -- the file checks
/// out, its content is wrong (what a bug of the store would write)
fn forge(b: &mut [u8], page: usize, old: [u8; 16]) {
    let ptr = |check: [u8; 16]| [&(page as u32).to_le_bytes()[..], &check[..]].concat();
    let (was, now) = (ptr(old), ptr(page_check(page, b)));
    let at: Vec<usize> = b.windows(20).enumerate().filter(|(_, w)| *w == &was[..]).map(|(i, _)| i).collect();
    for i in at {
        let holder = i / 4096;
        let before = page_check(holder, b);
        b[i..i + 20].copy_from_slice(&now);
        if holder < 2 {
            let digest = crypto::blake3::hash(&b[holder * 4096..holder * 4096 + 136]);
            b[holder * 4096 + 136..holder * 4096 + 168].copy_from_slice(&digest);
        } else {
            forge(b, holder, before);
        }
    }
}

/// the slot of the newest meta page
fn newest_slot(b: &[u8]) -> usize {
    (slot_generation(b, 1) > slot_generation(b, 0)) as usize
}

/// index entries that no record's keys hold, in a file whose checks hold: the reverse entry of a
/// record with the keys aa and bb says aa twice, or aa alone, while both forward entries are
/// there -- check() finds both (aa twice confirmed as many entries as there are)
fn forged_index(t: &mut T) {
    let rev = b"\x30aa\x00\x00\x30bb\x00\x00";
    let tagged = |name: &str, tags: &[&str]| Value::object([(name, Value::Array(tags.iter().map(|x| Value::string(*x)).collect()))]);
    for what in ["a key twice", "a key left out", "another key both ways", "a record whose keys are missing"] {
        let dir = tmp("store3-forged-index");
        {
            let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
            // (r2's field has another name: it has no keys)
            let ok = s.add_index("c", "tags", Index::field("tags")).is_ok() && s.put("c", "r1", tagged("tags", &["aa", "bb"])).is_ok() && s.put("c", "r2", tagged("tagz", &["cc"])).is_ok() && s.compact().is_ok() && s.check().is_ok();
            t.check(&format!("forged index, {what}: (a record with two keys, one with none, intact)"), ok);
        }
        let path = data_of(&dir);
        let mut b = plat::read_file(&path).unwrap_or_default();
        let find = |b: &[u8], needle: &[u8]| b.windows(needle.len()).position(|w| w == needle);
        // what is written over what, all in one page
        let changes: Option<Vec<(usize, Vec<u8>)>> = match what {
            "a key twice" => find(&b, rev).map(|at| alloc::vec![(at + 6, Vec::from(&b"aa"[..]))]),
            // (the value's length before it: 5 of its 10 bytes)
            "a key left out" => find(&b, rev).map(|at| alloc::vec![(at - 2, Vec::from(5u16.to_le_bytes()))]),
            // the entry of r1 under bb and its reverse entry both say bc: they agree, r1 does not
            "another key both ways" => find(&b, rev).zip(find(&b, b"\x01\x30bb\x00\x00r1")).map(|(r, f)| alloc::vec![(r + 6, Vec::from(&b"bc"[..])), (f + 2, Vec::from(&b"bc"[..]))]),
            // r2's field becomes one the index reads: no entry of it is there
            _ => find(&b, b"tagz").map(|at| alloc::vec![(at, Vec::from(&b"tags"[..]))]),
        };
        let forged = changes.is_some_and(|ch| {
            let page = ch[0].0 / 4096;
            let old = page_check(page, &b);
            for (at, bytes) in &ch {
                b[*at..*at + bytes.len()].copy_from_slice(bytes);
            }
            forge(&mut b, page, old);
            ch.iter().all(|(at, _)| at / 4096 == page) && plat::write_file(&path, &b)
        });
        // (the open reads it: the checks of the pages and the meta page hold)
        let s = Store::open_with(&dir, opts());
        t.check(&format!("forged index, {what}: opens"), forged && s.as_ref().is_ok_and(|s| s.count("c") == 2));
        t.check(&format!("forged index, {what}: check() finds it"), s.as_ref().is_ok_and(|s| matches!(s.check(), Err(StoreError::Corrupt(e)) if e.contains(r#"index "c"/"tags""#))));
        drop(s);
        let s = Store::open_with(&dir, Options { repair: true, ..opts() });
        let hits = |s: &Store, k: &str| s.find("c", "tags", &Key::from(k)).map(|r| r.into_iter().map(|(id, _)| id).collect::<Vec<_>>()).unwrap_or_default();
        let cc: &[&str] = if what.contains("missing") { &["r2"] } else { &[] };
        t.check(&format!("forged index, {what}: repair builds it anew"), s.as_ref().is_ok_and(|s| s.check().is_ok() && hits(s, "aa") == ["r1"] && hits(s, "bb") == ["r1"] && hits(s, "bc").is_empty() && hits(s, "cc") == cc));
        drop(s);
        rm(&dir);
    }
}

/// a record that is no JSON, or no UTF-8, on a page whose checks hold: check() finds it, also in a
/// collection without an index, and a repair leaves out and names that record alone -- copied as it
/// is, it would stay unreadable, and its collection's indexes could not be built
fn forged_record(t: &mut T) {
    let tag = |x: &str| Value::object([("tags", Value::Array(alloc::vec![Value::string(x)]))]);
    for (what, coll, other, byte) in [("no JSON, indexed", "c", "d", b'['), ("no JSON, no index", "d", "c", b'['), ("no UTF-8, indexed", "c", "d", 0xFF), ("no UTF-8, no index", "d", "c", 0xFF)] {
        let dir = tmp("store3-forged-record");
        {
            let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
            let mut ok = s.add_index("c", "tags", Index::field("tags")).is_ok();
            for c in ["c", "d"] {
                for id in ["r1", "r2", "r3"] {
                    ok &= s.put(c, id, tag(&format!("{c}-{id}"))).is_ok();
                }
            }
            t.check(&format!("forged record, {what}: (two collections, intact)"), ok && s.compact().is_ok() && s.check().is_ok());
        }
        let path = data_of(&dir);
        let mut b = plat::read_file(&path).unwrap_or_default();
        let needle = format!("{{\"tags\":[\"{coll}-r2\"]}}");
        // (its first byte, the brace)
        let forged = b.windows(needle.len()).position(|w| w == needle.as_bytes()).is_some_and(|at| {
            let old = page_check(at / 4096, &b);
            b[at] = byte;
            forge(&mut b, at / 4096, old);
            plat::write_file(&path, &b)
        });
        let s = Store::open_with(&dir, opts());
        t.check(&format!("forged record, {what}: check() finds it"), forged && s.as_ref().is_ok_and(|s| matches!(s.check(), Err(StoreError::Corrupt(_)))));
        drop(s);
        let want = |c: &str, ids: &[&str]| ids.iter().map(|id| (String::from(*id), tag(&format!("{c}-{id}")))).collect::<Vec<_>>();
        let found = |s: &Store, id: &str| s.find("c", "tags", &Key::from(format!("c-{id}"))).is_ok_and(|r| r.len() == 1);
        let good = |s: &Store| s.list(coll) == want(coll, &["r1", "r3"]) && s.count(coll) == 2 && s.list(other) == want(other, &["r1", "r2", "r3"]) && found(s, "r1") && found(s, "r3") && found(s, "r2") == (coll == "d") && s.check().is_ok();
        let s = Store::open_with(&dir, Options { repair: true, ..opts() });
        t.check(&format!("forged record, {what}: repair leaves it alone out"), s.as_ref().is_ok_and(&good));
        t.check(&format!("forged record, {what}: ... and names it once"), s.as_ref().is_ok_and(|s| s.recovery().repaired.as_ref().is_some_and(|r| r.split("left out: ").nth(1).is_some_and(|l| l.matches("r2").count() == 1 && l.contains(&format!("{coll:?}/\"r2\" is no"))))));
        drop(s);
        t.check(&format!("forged record, {what}: ... and opens so"), Store::open_with(&dir, opts()).is_ok_and(|s| good(&s)));
        rm(&dir);
    }
}

/// the same in two collections with ids that are no UTF-8: each is left out and named by its
/// collection and its bytes, so no two of them read alike
fn forged_id(t: &mut T) {
    let dir = tmp("store3-forged-id");
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
        let mut ok = true;
        for c in ["c", "d"] {
            for id in ["id-a", "id-b", "id-c"] {
                ok &= s.put(c, id, rec(7)).is_ok();
            }
        }
        t.check("forged id: (two collections, intact)", ok && s.compact().is_ok() && s.check().is_ok());
    }
    let path = data_of(&dir);
    let mut b = plat::read_file(&path).unwrap_or_default();
    // (the last id of each, so the order holds: its last byte)
    let at: Vec<usize> = b.windows(4).enumerate().filter(|(i, w)| *w == b"id-c" && b[i / 4096 * 4096] == 1).map(|(i, _)| i).collect();
    for (n, at) in at.iter().enumerate() {
        let old = page_check(at / 4096, &b);
        b[at + 3] = 0xF0 + n as u8;
        forge(&mut b, at / 4096, old);
    }
    t.check("forged id: (forged in both)", at.len() == 2 && plat::write_file(&path, &b));
    let s = Store::open_with(&dir, Options { repair: true, ..opts() });
    t.check("forged id: repair leaves them alone out", s.as_ref().is_ok_and(|s| ["c", "d"].iter().all(|c| s.ids(c) == ["id-a", "id-b"] && s.count(c) == 2) && s.check().is_ok()));
    t.check("forged id: ... and names both", s.as_ref().is_ok_and(|s| s.recovery().repaired.as_ref().is_some_and(|r| r.split("left out: ").nth(1).is_some_and(|l| l.matches(r#""c"/b"id-\xf"#).count() == 1 && l.matches(r#""d"/b"id-\xf"#).count() == 1 && l.matches(r#"id-\xf0""#).count() == 1 && l.matches(r#"id-\xf1""#).count() == 1))));
    drop(s);
    rm(&dir);
}

/// two records that are no UTF-8, or no JSON, whose collection and id are the same characters split
/// elsewhere: the repair names both, one after the other in its list, so that they differ
fn forged_names(t: &mut T) {
    for (what, byte) in [("no UTF-8", 0xFFu8), ("no JSON", b'[')] {
        let dir = tmp("store3-forged-names");
        let pairs = [("c", "x: y"), ("c: x", "y"), ("q\"/\"r", "s"), ("q", "r\"/\"s")];
        {
            let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return };
            let ok = pairs.iter().enumerate().all(|(n, (c, id))| s.put(c, id, Value::string(format!("value-{n}"))).is_ok() && s.put(c, "zz", rec(1)).is_ok());
            t.check(&format!("forged names, {what}: (four collections, intact)"), ok && s.compact().is_ok() && s.check().is_ok());
        }
        let path = data_of(&dir);
        let mut b = plat::read_file(&path).unwrap_or_default();
        // (the quote before each value)
        let forged = (0..pairs.len()).all(|n| {
            let needle = format!("\"value-{n}\"");
            b.windows(needle.len()).position(|w| w == needle.as_bytes()).is_some_and(|at| {
                let old = page_check(at / 4096, &b);
                b[at] = byte;
                forge(&mut b, at / 4096, old);
                true
            })
        });
        t.check(&format!("forged names, {what}: (forged in all)"), forged && plat::write_file(&path, &b));
        let s = Store::open_with(&dir, Options { repair: true, ..opts() });
        t.check(&format!("forged names, {what}: repair leaves them alone out"), s.as_ref().is_ok_and(|s| pairs.iter().all(|(c, _)| s.ids(c) == ["zz"]) && s.check().is_ok()));
        let left: Vec<String> = s.as_ref().ok().and_then(|s| s.recovery().repaired.clone()).and_then(|r| r.split("left out: ").nth(1).map(|l| l.split("; ").map(String::from).collect())).unwrap_or_default();
        t.check(&format!("forged names, {what}: ... and names each"), left.len() == pairs.len() && pairs.iter().all(|(c, id)| left.contains(&format!("{c:?}/{id:?} is {what}"))));
        drop(s);
        rm(&dir);
    }
}

/// a converted store whose page file is lost while files of 0.2.2 an earlier open could not remove are
/// still there: the repair starts again from wal.log, which does not hold what was converted, and
/// keeps them all -- also those legacy.keep did not name -- through the opens after it
fn legacy_kept_on_restart(t: &mut T) {
    for (what, emptied, listed) in [("both meta slots damaged", false, false), ("both meta slots damaged, another file listed", false, true), ("data.jfs empty", true, false), ("data.jfs empty, another file listed", true, true)] {
        let dir = tmp("store3-legacy-restart");
        let path = |n: &str| plat::fs::join(&dir, n);
        let mut log = Vec::new();
        for i in 0..3u64 {
            log.extend(raw_frame(b"BCW1", i + 6, format!("[[\"put\",\"c\",\"r{i}\",{{\"n\":{i}}}]]").as_bytes()));
        }
        // (a log after a snapshot that is damaged: the repair of the conversion names it)
        let (old, snap) = ("wal-0000000000000006.log", "snap-0000000000000005.bcs");
        let torn = b"BCS1 no snapshot";
        let made = plat::fs::mkdir_private(&dir) && plat::write_file(&path(old), &log) && plat::write_file(&path(snap), torn);
        let converted = made && Store::open_with(&dir, Options { repair: true, ..opts() }).is_ok_and(|s| s.recovery().migrated && s.count("c") == 3);
        // the files are back, as if the open had stopped before it settled them
        let mut back = plat::write_file(&path(old), &log);
        if listed {
            back &= plat::rename(&path(&format!("{snap}.bad")), &path(snap)) && plat::write_file(&path("legacy.keep"), snap.as_bytes());
        }
        let data = data_of(&dir);
        let lost = if emptied { plat::write_file(&data, &[]) } else { flip(&data, 100) && flip(&data, 4096 + 100) };
        t.check(&format!("legacy, {what}: (converted, the old files back)"), converted && back && lost);
        t.check(&format!("legacy, {what}: refused without repair"), matches!(Store::open_with(&dir, opts()), Err(StoreError::Corrupt(_))) && plat::read_file(&path(old)).is_some_and(|b| b == log));
        let s = Store::open_with(&dir, Options { repair: true, ..opts() });
        t.check(&format!("legacy, {what}: repair starts from the empty log"), s.as_ref().is_ok_and(|s| s.count("c") == 0 && s.recovery().repaired.as_ref().is_some_and(|r| r.contains(&format!("{old}.bad")))));
        drop(s);
        let kept = || plat::read_file(&path(&format!("{old}.bad"))).is_some_and(|b| b == log) && plat::read_file(&path(&format!("{snap}.bad"))).is_some_and(|b| b == torn) && !files_of(&dir).iter().any(|f| datastore_legacy(f));
        t.check(&format!("legacy, {what}: ... and keeps the old files"), kept());
        t.check(&format!("legacy, {what}: ... also at the next open"), Store::open_with(&dir, opts()).is_ok() && kept());
        rm(&dir);
    }
}

/// a store whose free list names a page in use while every check holds, and one transaction in its log
/// -> its folder, its records
fn forged_free_store(t: &mut T) -> Option<(String, Vec<(String, Value)>)> {
    let dir = tmp("store3-forged-free");
    let pad = |i: u64| Value::object([("n", Value::u64(i)), ("pad", Value::string("f".repeat(300)))]);
    let mut want: Vec<(String, Value)> = (40..60u64).map(|i| (format!("r{i:02}"), pad(i))).collect();
    {
        let Some(s) = opened(t, &dir, Store::open_with(&dir, opts())) else { return None };
        let mut ok = true;
        for i in 0..60u64 {
            ok &= s.put("m", &format!("r{i:02}"), pad(i)).is_ok();
        }
        ok &= s.compact().is_ok();
        for i in 0..40u64 {
            ok &= s.delete("m", &format!("r{i:02}")).is_ok();
        }
        ok &= s.compact().is_ok() && s.pages().1 > 0 && s.check().is_ok();
        // (one more in the log, for the replay)
        ok &= s.put("m", "r99", pad(99)).is_ok();
        t.check("forged free list: (one stored, intact, a transaction after it)", ok);
    }
    want.push((String::from("r99"), pad(99)));
    let path = data_of(&dir);
    let mut b = plat::read_file(&path).unwrap_or_default();
    let num = |b: &[u8], at: usize| b.get(at..at + 4).map_or(0, |x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize);
    let meta = newest_slot(&b) * 4096;
    let free = num(&b, meta + 52);
    // its runs (behind kind, count and pointer), and the leaf of r40 that none of them holds: the
    // one in use (r99 goes into another leaf)
    let runs: Vec<(usize, usize)> = (0..b.get(free * 4096 + 1).map_or(0, |&n| n as usize)).map(|i| free * 4096 + 23 + 8 * i).map(|at| (num(&b, at), num(&b, at + 4))).collect();
    let leaf = (2..b.len() / 4096).find(|&p| b[p * 4096] == 1 && b[p * 4096..p * 4096 + 4056].windows(3).any(|w| w == b"r40") && !runs.iter().any(|&(s, l)| p >= s && p < s + l));
    let forged = free > 1 && b.get(free * 4096) == Some(&4) && !runs.is_empty() && leaf.is_some_and(|leaf| {
        let (old, at) = (page_check(free, &b), free * 4096);
        // one run, of that page alone
        b[at + 1..at + 3].copy_from_slice(&1u16.to_le_bytes());
        b[at + 23..at + 27].copy_from_slice(&(leaf as u32).to_le_bytes());
        b[at + 27..at + 31].copy_from_slice(&1u32.to_le_bytes());
        forge(&mut b, free, old);
        plat::write_file(&path, &b)
    });
    t.check("forged free list: (forged)", forged);
    Some((dir, want))
}

/// a free list that holds a page of records, in a file whose checks hold: check() finds it, and
/// a repair does before its replay writes a checkpoint -- which would take that page, the only
/// free one, and the records on it with it
fn forged_free(t: &mut T) {
    let Some((dir, want)) = forged_free_store(t) else { return };
    let s = Store::open_with(&dir, opts());
    t.check("forged free list: opens", s.as_ref().is_ok_and(|s| s.list("m") == want));
    t.check("forged free list: check() finds a free page in use", s.as_ref().is_ok_and(|s| matches!(s.check(), Err(StoreError::Corrupt(_)))));
    drop(s);
    // (the threshold tiny: the replay of r99 alone calls for a checkpoint)
    let s = Store::open_with(&dir, Options { repair: true, snapshot_bytes: 1, ..opts() });
    t.check("forged free list: a repair keeps every record", s.as_ref().is_ok_and(|s| s.list("m") == want && s.recovery().repaired.is_some() && s.check().is_ok()));
    drop(s);
    t.check("forged free list: ... and opens so", Store::open_with(&dir, opts()).is_ok_and(|s| s.list("m") == want && s.check().is_ok()));
    rm(&dir);
}

/// the same store with a file of 0.2.2 beside it that an earlier open could not remove: an open without
/// repair finds the free list before its replay writes a checkpoint over the page, and leaves the
/// old file
fn legacy_kept_on_bad_free_list(t: &mut T) {
    let Some((dir, want)) = forged_free_store(t) else { return };
    let old = plat::fs::join(&dir, "wal-0000000000000001.log");
    let log = raw_frame(b"BCW1", 1, br#"[["put","m","r40",{"n":40}]]"#);
    let before = plat::read_file(&data_of(&dir));
    let ok = before.is_some() && plat::write_file(&old, &log);
    // (the threshold tiny: the replay of r99 alone calls for a checkpoint)
    let s = Store::open_with(&dir, Options { snapshot_bytes: 1, ..opts() });
    t.check("legacy, forged free list: the open finds it and keeps every record", ok && s.as_ref().is_ok_and(|s| s.damage().is_some() && s.list("m") == want));
    drop(s);
    t.check("legacy, forged free list: ... writes nothing over them", plat::read_file(&data_of(&dir)) == before);
    t.check("legacy, forged free list: ... and leaves the old file", plat::read_file(&old).is_some_and(|b| b == log));
    let s = Store::open_with(&dir, Options { repair: true, ..opts() });
    t.check("legacy, forged free list: a repair keeps the records and the old file as .bad", s.as_ref().is_ok_and(|s| s.list("m") == want && s.check().is_ok()) && plat::read_file(&format!("{old}.bad")).is_some_and(|b| b == log) && plat::fs::stat(&old).is_none());
    drop(s);
    rm(&dir);
}

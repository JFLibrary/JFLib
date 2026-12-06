# Changelog of jflib-datastore

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

### Added

- The page file (U27a; lib/datastore/page.rs, btree.rs): the records live in B+ trees of 4 KiB pages in data.jfs instead of in memory, so a store may be larger than memory, and opening reads a meta page and the log since the last checkpoint instead of every record. A checkpoint writes the pages it changes to free places (copy-on-write) and then a meta page into the other of two slots; every pointer keeps the check of its page (xxHash64 twice in the clear, against damage and pages from another time; the tag of a sealed page), so a damaged page and one put back from an earlier state are found when they are read. New: Store::scan(coll, from, f) goes through a collection without holding it, vacuum() writes the page file anew without its free pages, check() reads and checks the pages of the current trees, both meta slots and the stored free list from the disk, writable() says whether commits are still taken (an open syncs the folder first and takes no writes where it cannot), damage() names damage a read found (this Store refuses commits from then on; an open with Options::repair saves what can be read, and keeps a page file without a valid meta page as data.bad), pages() counts the pages and the free ones, Options::cache_bytes (32 MiB) bounds the pages in memory, Recovery::migrated
- Stored indexes: each index is a tree in the page file that the checkpoints change with the records, so it matches them after any crash. An Index::field is kept in the catalog with its path and kept up to date from every open on, without add_index (again with the same definition: nothing to do); an Index::by keeps its version (Index::by(f).version("2")): add_index with the same version takes it again without a new build, another version builds it anew, and one not added while its collection changed is dropped at the next checkpoint; after an open it does nothing until add_index adds it again (a unique one refuses nothing meanwhile). A new index is built in pieces, so its collection need not fit in memory; another definition under a name is built before it replaces the old index (a Conflict leaves the old one, unless it is an Index::by not added since the open whose collection changed: the checkpoint before the build drops it). drop_index is durable when it returns (with Options::durable off, once the system has written it)
- View: the closure of Store::write reads through it -- get, contains, ids, list, scan, find, find_one, range, count_key, each StoreResult for the closure's ?, and count -- and sees the records as they are before the transaction

### Changed

- Store::write's closure gets &View instead of &Data (the whole map in memory); the type Data is gone (breaking)
- The files of a store are data.jfs (the page file) and wal.log. A store of 0.2 (snap-*.bcs, wal-*.log) is converted at its first open, which holds its records in memory once; the old files go only at the end of an open that succeeded, after the converted page file is durable (a conversion cut off is done again, one that fails changes no old file, what could not be removed goes at the next open; with Options::durable off a power cut can lose both); ids over 1000 bytes, collection names over 255 and records over 16 MiB stop it with TooLarge, an open with repair converts without them and names them; a repair also converts what it can read past a damaged snapshot or log and keeps the old files it could not use as <name>.bad (named in legacy.keep before the converted meta page, so an open after a crash keeps them too; when nothing checks the key, every log with bytes in it is kept too), and without a snapshot that checks the key the logs' frames check it first (another key is StoreError::Key, never an empty store). Version 0.2 would open the converted folder as an empty store: go back only with a copy of the folder made before the conversion. compact() writes a checkpoint, Options::snapshot_bytes is the checkpoint threshold, Recovery::snapshot_seq the seq of the checkpoint an open started from; rekey writes the page file anew under the new key (data.new, renamed onto data.jfs; its meta page in both slots, as vacuum's) and empties the log. StoreError::Corrupt also stands for a damaged page or meta page (its text says "damaged store"); a damaged or emptied newest meta page (also one whose generation cannot be read: a damaged magic, another key's id; a new store writes its first meta page into both slots) -- any meta slot that does not check out, the older one too (nothing in it, not its generation, can be trusted) -- counts as a crash while it was written only when the log goes on from the valid one without a gap (a meta page no transaction leads up to, as of add_index or drop_index, gets an empty frame before it, so every meta page has a seq of its own), otherwise the open is Corrupt (an empty log: repair takes the valid one, whose pages stay in the file until the next checkpoint; a gap: repair builds the indexes anew); files of 0.2 beside a wal.log are not converted again; an empty or unreadable data.jfs beside a wal.log is Corrupt too (repair starts again from the log; only a folder without wal.log, where a first open was cut off, starts anew without a word); an I/O error of a read is no damage. A log that cannot be synced or cut back after a failed write stops writes until the next open (writable()); an open that finds frames the meta page covers (the emptying of the log cut off) empties the log before anything is written behind them; check() also finds an older meta page in the active slot and another meta page of the current generation in the other slot; a log that cannot be emptied stops writes too; a frame of the other kind (sealed in a store in the clear, or the other way) is damage when the meta page shows the store's kind (repair cuts it), StoreError::Key only without one; drop_index of the last index of a collection without records removes the collection's catalog entry too; two different meta pages of one generation in the slots are no newer one (the open needs a log that goes on from the one with the higher seq, else Corrupt; repair takes it); an index build holds at most 16 MiB of entries before it writes them, and one that fails frees what it wrote; with Options::durable off no folder is synced either; a transaction may make at most 64 MiB of index entries (each forward key holds the record's id, so a small frame can give far more: TooLarge before its frame is written), and the index entries the changes since the last checkpoint hold in memory call for a checkpoint at Options::snapshot_bytes like the log
- Limits: an id is at most 1000 bytes, the name of a collection or an index 255, the path of an Index::field or the version of an Index::by 1000, an index key with its id 1 KiB, a record 16 MiB of JSON, a transaction 64 MiB, 400 000 records and 4 000 000 JSON values, as the open reads a frame (StoreError::TooLarge); count_key counts the entries of its key

## [0.2.2] - 2026-12-02

### Added

- Secondary indexes (lib/datastore/index.rs): Store::add_index(coll, name, Index) builds one from the records and every commit keeps it up to date; Index::field("owner.id") takes the value at a path of members (an array there gives a key for each element), Index::by(|id, value| keys) computes them, .unique() refuses every transaction that would give two records one key before anything is written, and an index over records that already share one (StoreError::Conflict). Key (Bool < Int < Str; Key::of: strings, booleans and integral numbers, exactly), find, find_one, range (any RangeBounds of keys, Order::Asc or Desc, a limit) and count_key read through them, drop_index and index_names manage them; an index that was not added is StoreError::NoIndex. Indexes are not stored: they are added after each open
- Encryption at rest (lib/datastore/seal.rs): Store::open_encrypted(dir, options, &key) opens or creates a store whose snapshots and log frames are sealed with a 32-byte key (XChaCha20-Poly1305; keys derived with BLAKE3, a key id in every snapshot), Journal::open_encrypted seals each line, bound to its journal and month. A wrong key, an encrypted store opened without one and one in the clear opened with one are StoreError::Key, never cut away by Options::repair; a changed frame is Corrupt, a frame in the clear in an encrypted log is refused. Store::rekey(Some(&key) | None) encrypts a store, changes its key or decrypts it (a snapshot under the new key, a new log, the files under the old key removed; a crash in between leaves what the new key opens), Journal::rekey(dir, from, to) rewrites the journals and is repeated after an interruption; Store::encrypted and Journal::encrypted say which they are
- On Android too: `jflib` takes the crate there now that `plat::fs` has the files (docs/ANDROID.md, AN3); docs.rs builds it for `aarch64-linux-android`

### Changed

- The values are `formats::json::Value` of jflib-formats; the crate no longer depends on jflib-agent-core. `Value` is the same type as `agent_core::json::Value` (that path is a re-export now), so code that names it keeps compiling.

### Fixed

- A torn last log frame whose payload holds the bytes `BCW1` is cut like any torn frame: only a whole valid frame behind a damaged one makes it damaged (a bare magic made the store refuse to open).
- On Windows, a second compact() with no transaction in between failed with Io (cannot open the log): it opened the log that was open already, and Windows opens a file for writing once. The log that is open is kept now
- Store::rekey holds the lock until the files under the old key are removed; it let go before: a commit or compact of another thread in between made a newer snapshot and log, which rekey took for old ones and removed (the commits after them lost; on Windows the open log stayed and rekey failed). After the new snapshot the store seals with the new key also when the new log does not start; start_log switches file, name and length together once the file is empty (a failed truncate left the old length beside the new file)

## [0.2.1] - 2026-11-16

No changes in this crate. It was released with the others because all of JFLib's crates move together.

## [0.2.0] - 2026-11-14

No changes in this crate. It was released with the others because all of JFLib's crates move together.

## [0.1.0] - 2026-11-08

First release on crates.io.

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...HEAD
[0.2.2]: https://github.com/JFLibrary/JFLib/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/JFLibrary/JFLib/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/JFLibrary/JFLib/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/JFLibrary/JFLib/releases/tag/v0.1.0

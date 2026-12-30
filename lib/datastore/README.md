# jflib-datastore

A small embedded database for programs built on [JFLib](https://jflib.org): collections of JSON
records in a page file on the disk, made durable by a write-ahead log, so that a crash or a power
cut never loses a transaction that was confirmed and never leaves half of one behind. The records
may be more than fits in memory, and opening reads the meta page, the catalog of collections and
indexes, the list of free pages and the log since the last checkpoint, not the records. Secondary indexes find records by a field and are stored with them, and the files can be
encrypted. It is meant for one server or service process that keeps its users, jobs or settings in
a folder of its own, without an external database. It is plain Rust, without the standard library
and without a line of `unsafe` code.

## How it is used

A `Store` lives in a folder. Each collection maps an id to a JSON value
(`formats::json::Value` of [`jflib-formats`](https://crates.io/crates/jflib-formats)),
and reads return copies of the values, so nothing is held across a call. Changes run as
transactions: the closure of `write` reads the records through a `View` and records puts and
deletes, which then become durable and visible together, or not at all when it returns an error.

```rust
use jflib::formats::json::Value;
use jflib::datastore::{Store, StoreError};

let store = Store::open("data://db")?;                      // one process at a time
store.put("users", "ada", Value::object([("name", Value::string("Ada")), ("admin", Value::Bool(true))]))?;

store.write(|view, tx| {                                    // both changes or none
    if !view.contains("users", "bob")? {
        tx.put("users", "bob", Value::object([("name", Value::string("Bob"))]));
    }
    tx.delete("sessions", "expired");
    Ok::<(), StoreError>(())
})?;

let admins = store.filter("users", |_, v| v.get("admin").and_then(Value::as_bool) == Some(true));
```

`get`, `list`, `ids`, `count`, `filter` and `scan` read, `update` changes one record in place, and
every transaction gets a sequence number. `scan` goes through a collection from an id on without
holding it all; `list` and `filter` collect what they return. The `View` of a transaction reads
with `get`, `contains`, `ids`, `list`, `scan`, `find`, `find_one`, `range` and `count_key`, which
return `StoreResult` for the closure's `?`, and `count`, which returns the number; it has no
`filter` (`scan` goes through the records). It sees the records as they were before the
transaction. The store can be shared between threads; a lock file keeps a second
process out (`StoreError::Locked`).

## Indexes

`filter` looks at every record of a collection. An index finds them by a key instead: the value
of a field (`Index::field`, a path such as `"owner.id"`; an array there gives a key for each
element) or keys computed from the record (`Index::by`). Keys are strings, booleans and integral
numbers, compared exactly; a record without the field is not in the index. A unique index
refuses every transaction that would give two records the same key, before anything is written
(`StoreError::Conflict`), and so does adding one over records that already share a key.

```rust
use jflib::datastore::{Index, Key, Order};

store.add_index("users", "email", Index::field("email").unique())?;
store.add_index("ops", "started", Index::field("started"))?;

let ada = store.find_one("users", "email", &Key::from("ada@example.org"))?;
let newest = store.range("ops", "started", .., Order::Desc, 50)?;    // the 50 newest
let today = store.range("ops", "started", Key::from(midnight).., Order::Asc, usize::MAX)?;
```

Indexes are stored in the page file beside the records, and every commit keeps them up to date.
An `Index::field` is described by its path, so the store keeps it from every open on: `find` works
right after an open, and `add_index` with the same definition has nothing to do. An `Index::by` is
code: the store keeps its version (`Index::by(f).version("2")`), and `add_index` with the same
version takes the stored index again without building it; give it a new version when the function
changes. Until it is added again after an open, the store does not know the function: the index
answers `StoreError::NoIndex` and a unique one refuses nothing, so add it before the first write.
A stored `Index::by` that is not added while its collection changes is dropped at the next
checkpoint and built anew by the next `add_index`. A new index is built in pieces, so its
collection need not fit in memory, and `add_index` with another definition under a name builds the
new one before it replaces the old one (a `Conflict` leaves the old one in place -- unless it is
an `Index::by` not added since the open whose collection changed, which the checkpoint before the
build drops, as any checkpoint would). `find`,
`find_one`, `range` and `count_key` read through them. `drop_index` is durable when it returns
(with `Options::durable` off, once the system has written it).
An index entry is at most 1 KiB as it is stored: an entry mark, the key with a type mark (a text
also with its end, two bytes, and each NUL in it doubled) and the id, so a text key and the id
together are at most 1020 bytes. The path of an `Index::field` and the version of an `Index::by` are
at most 1000.

## Encryption

`Store::open_encrypted(dir, options, &key)` opens or creates a store whose pages and log frames are
sealed with a 32-byte key (XChaCha20-Poly1305), and `Journal::open_encrypted` does the same for
each line of a journal. The key should come from the system's secret store, which
JFLib's platform layer reaches with `plat::secret::secret_get` and `plat::secret::secret_set`
(an app names `secrets` in its permission manifest for that).

```rust
let key: [u8; 32] = match plat::secret::secret_get("my-app", "db-key") {
    Some(k) if k.len() == 32 => k.try_into().unwrap(),
    _ => {
        let k: [u8; 32] = plat::random_bytes();
        plat::secret::secret_set("my-app", "db-key", &k)?;
        k
    }
};
let store = Store::open_encrypted("data://db", Options::default(), &key)?;
```

A store sealed with another key, an encrypted store opened without one and a store in the clear
opened with one are all `StoreError::Key`, which `Options::repair` never cuts away. (A single
frame of the other kind in a store whose meta page shows its kind is damage, not a key error.) Every change
of a sealed file is found: a frame of the log, a page, also a page put back from an earlier state,
a line moved to another journal or month. What encryption cannot find is someone who can write the
folder putting back an earlier state as a whole: the page file together with its log, or the meta
page of the checkpoint before in place of the newest (with an empty log the store opens at that
checkpoint, as long as its pages were not used again); nor cutting off the end of the log or
removing lines of a journal. Protection against such a rollback is planned (a chain of the meta
pages and frames, anchored outside the folder).

`rekey(Some(&key))` encrypts a store that was in the clear or gives it another key, and
`rekey(None)` decrypts it. It writes the page file anew under the new key (as `data.new`, renamed
onto `data.jfs`; its meta page goes into both slots) and empties the log. A crash before the rename leaves the store under the old key,
one after it under the new key. Where a rename deletes the target first (Android's documents,
`content://`), a crash between the two leaves only `data.new`, which is whole by then: the next
open renames it, and the store is under the new key. Keep both keys until the rename is
durable: until `rekey` returned `Ok` with `Options::durable` on, or, after a crash or an error, until an
open with the new key and `durable` on gave a store whose `writable()` is `Ok` (the open syncs the
folder; where it cannot, the store still opens but takes no writes). Until then a power cut can bring
back the old file, under the old key. With `durable` off nothing syncs the rename, not the open after
it either: only the system writing the folder ends that. In a folder that is none of the operating
system (a mount, as Android's `content://`) nothing can sync the rename: neither `Ok` proves anything
there, so keep the old key. Files a repair kept (`data.bad`, `<name>.bad`) are not rewritten: they stay
under the key they were written with, or in the clear, so keep that key as long as they may be needed.
The old file is replaced, not wiped: on an SSD nothing promises that its blocks are gone. `Journal::rekey(dir, from, to)` rewrites the journals file by file and is run again with
the same keys after an interruption.

For logs that only grow, such as an audit trail or the log of a session, `Journal` appends JSON
lines to one file per name and month, reads a month or the newest entries, and removes old
months on request. A crash during an append costs at most the partial last line, which readers
skip.

## What happens on disk

The folder holds `LOCK`, `data.jfs` and `wal.log`. Each transaction is one frame of the log,
protected by a BLAKE3 checksum and written and synced before it becomes visible (not synced with
`Options::durable` off, for tests and bulk imports); its changes are
also kept in memory. When the log has grown past a size (16 MiB unless `Options` says otherwise),
a checkpoint writes them into the page file and empties the log.

The page file holds B+ trees in pages of 4 KiB: one per collection (an id to the record's JSON),
one per index, and a catalog of them. A checkpoint writes the pages it changes to free places
only, syncs, and then writes a meta page into the other of two slots and syncs again, so the trees
before it stay whole until the new ones are durable (with `Options::durable` off neither sync is
made: after a power cut the page file may hold any mix of what was written, so a checkpoint is
durable only with `durable` on). Every pointer to a page holds the page's
check (in the clear xxHash64, twice, which finds damage and pages from another time but not a
deliberate change; the tag of a sealed page, which finds that too): a damaged page, and one put
back from an earlier state, are found when they are read from the disk (a page in the cache is not
read again; `check()` empties the cache first). Opening reads the newest meta page, the
catalog and the free list and replays the frames after the meta page, so its time grows with the
number of collections and indexes, the length of the free list and the log (which a checkpoint
empties once it passes its threshold; a checkpoint that failed leaves it longer), not with the
records. Two opens do read every tree: one with `Options::repair`, and one that finds files of 0.2.2 an
earlier conversion could not remove (below). A new store writes its first meta page into both slots: an empty slot beside a valid one
is damage, or a first open that was cut off (then there is no `wal.log` yet).

A frame at the very end of the log that is incomplete, or whose magic or checksum is wrong, is cut off,
with and without `Options::repair`: a crash tore it while it was written. Damage to the last frame later can
look the same, as no intact frame follows it, and then a confirmed transaction is lost; either way only
`recovery().truncated_bytes` says that something was cut. Other damage in the log stops the
open with `StoreError::Corrupt`, unless `Options::repair` allows cutting the log at the damage: a
damaged frame with an intact one behind it, and, also at the very end, one that no torn write leaves
(a length over 64 MiB, or a checksum that holds over a payload that does not authenticate, is no
transaction or does not follow the frame before). A
meta slot that does not check out -- the newest or the older one: nothing in it can be trusted,
not even its generation -- is taken for a crash while it was written only when the log goes on
from the valid one without a gap. Every meta page has a seq of its own for that: one no
transaction leads up to (`add_index`, `drop_index`, a checkpoint of drops only) is preceded by an
empty frame in the log, which a crash while it is written leaves there. With an empty log the open
is `Corrupt` (repair takes the valid one, whose pages stay in the file until the next checkpoint);
with a gap after it the lost meta page had transactions logged on it, checked against its catalog,
so the open is `Corrupt` and repair builds the indexes anew from the records. An empty `data.jfs` beside a log is `Corrupt` as well (repair starts
again from the log). A damaged page found
while reading is left out by `get`, `list`, `filter` and `ids` (`scan` stops with `Corrupt`),
`damage()` names it, and this `Store` refuses every later commit; an open with `Options::repair`
saves what can be read, while an open without it knows of no damage until a read finds it again.
An I/O error of a read is no damage and refuses no commit: readers that return a `Result` return
it, the others give what they read before it.
A page file without any valid meta page is kept as `data.bad` by a repair (as `data.bad.2`, `.3`
and so on when that name is taken: an earlier one is not overwritten), and the store starts
again from the log, which after a checkpoint holds only the transactions since: keep a copy of the
folder before repairing. (Only a file of no more than its two slots, with nothing that claims more
than the first generation and no `wal.log` beside it -- a new store cut off while its first meta
page was written, before the open made `wal.log` -- is made anew without a word. An empty
`data.jfs` beside a `wal.log` is `Corrupt` too.) A repair writes no meta page before the records of the
log are in the page file, so one that is cut off starts again from the same log. An open
syncs the folder before anything is written (with `Options::durable`): a rename an earlier run
could not make durable is durable then, and where the folder cannot be synced the store takes no
writes. A log that cannot be synced, cut back after a failed write or emptied after a checkpoint stops writes too (the
transaction that failed may be there after the next open). An open that finds frames the meta
page covers already (a crash cut off the emptying of the log) empties the log before anything
is written behind them. `writable()` says whether the store still takes commits. `check()` reads the pages of
the current trees, both meta slots (the active one must hold the meta page the store runs on, the other no newer one and no other page of the same generation) and the stored free list from the disk (not the pages only
the checkpoint before still holds for a repair); every record must be JSON, every index entry must name a record whose keys
hold it, the keys of an `Index::field` must be those its records give (what an `Index::by` should
hold only its function knows), and no page may be used twice, or free and in use. `vacuum()`
writes the page file anew without its free pages, and `recovery()` reports what was found and
repaired.

A record may be up to 16 MiB of JSON, 1 000 000 JSON values and 200 000 in one array or object, a text
in it, also a member's name, up to 8 MiB (`record_limits()`), and no value may lie inside more than 32 arrays or objects; a
transaction up to 64 MiB, 400 000 records and 4 000 000
JSON values (what an open reads in one frame), an id up to 1000 bytes, the name of a collection or
an index up to 255; a transaction may change at most 64 MiB of index entries (each forward key
holds the record's id, so a small frame can make far more). The pages kept in memory are bounded by
`Options::cache_bytes` (32 MiB). `Options::snapshot_bytes`
(16 MiB) is what calls for a checkpoint: it comes after the transaction with which the log or the
index entries of the changes in memory pass it (the records' JSON is held as text, the index entries
beside it). That is no hard bound on the changes in memory: one transaction may pass it by its own
size, a checkpoint that fails before its meta page leaves them there for the next try, and a repair that
builds the indexes anew holds the log's changes until the store is written anew. A checkpoint that
fails later, at its meta page or at emptying the log after it, stops writes until the store is opened
again; the transactions are in the log or in the page file by then, and the open finishes it.

An encrypted store seals each page and the payload of each frame; a frame's checksum stays outside
the seal, so a torn frame is still found and cut without the key. The meta pages carry the key's id:
it tells a wrong key from damage.

A store of 0.2.2 or older (snapshots `snap-*.bcs` and logs `wal-*.log`) is converted at its first open, which
holds its records in memory once; the old files go only at the end of an open that succeeded,
after the converted page file is durable (a conversion cut off is done again, one that fails
changes no old file, and what could not be removed goes at the next open, once that has read every
tree of the converted store: with damage in them the old files stay, and a repair keeps them as
`<name>.bad`). With
`Options::durable` off nothing is synced: a power cut can then lose the old files and the
converted ones -- convert with `durable` on. Either way, make a copy of the folder before the
first open with 0.2.3: the conversion replaces the store of 0.2.2, which 0.2.2 can read again only from
that copy. Ids over 1000 bytes, collection names over 255 and records over
16 MiB of JSON, over 1 000 000 JSON values or with over 200 000 in one array or object, which 0.2.2
allowed (such a record only in its logs: it wrote no snapshot with one), stop the conversion with
`StoreError::TooLarge`; an open with
`Options::repair` converts without them, names them in `recovery()` and keeps the files of 0.2.2 as
`<name>.bad`. A repair also converts
what it can read past a damaged snapshot or log and keeps the files it could not use as
`<name>.bad` (`snap-….bcs.bad`, `wal-….log.bad`), which no later open removes: `legacy.keep`
names them before the converted meta page is written, so an open after a crash keeps them too.
When nothing checks the key, every log with bytes in it is kept that way too, and so is every file of
0.2.2 still there when a repair has to start a converted store again from `wal.log`. Without a snapshot
that checks the key, the logs' frames check it before a repair cuts anything: another key is
`StoreError::Key`. Without a whole frame in them either, nothing can check the key, and a repair makes an
empty store under whatever key is given; the old files stay as `<name>.bad`. Version 0.2.2 does not read `data.jfs`: it would open the
converted folder as an empty store and write a log of its own there, which the next open of 0.2.3
removes as a leftover. Go back to 0.2.2 only with a copy of the folder made before the conversion.

## Platforms

The store needs the file system of JFLib's platform layer, so it is there on Windows, Linux,
macOS, iOS and Android. In the browser `jflib` leaves it out for now: the files of the platform
layer live in the worker's memory there. Folder names may be paths of
the operating system or the names with a scheme that the platform layer knows, such as `data://`.

## How to get it

Like all of JFLib, the crate comes through the one dependency
[`jflib`](https://crates.io/crates/jflib), as `jflib::datastore`. All of JFLib's crates share one
version and are released together.

## What's new in 0.2.3

**Breaking:** the records live in a file (`data.jfs`) and no longer in memory, so a store may be
larger than memory and opens without reading every record. A store of 0.2.2 is converted at its first
open, and 0.2.2 cannot read the result: copy its folder first. The closure of `Store::write` gets a
`View` whose reads can fail, the type `Data` is gone, `drop_index` returns a `Result`; ids and
records have limits. Indexes are stored with the records. `cargo update` brings this version to an
app that asks for `jflib = "0.2"`; `jflib = "=0.2.2"` stays on the old one. Everything is in the
[changelog](https://docs.rs/crate/jflib-datastore/latest/source/CHANGELOG.md), what an app has to
change in the [upgrade guide](https://github.com/JFLibrary/JFLib/blob/main/docs/UPGRADING.md).

## Documentation

- [The building blocks of network programs](https://docs.rs/jflib/latest/jflib/guide/index.html#17-network-programs),
  in JFLib's guide
- [API reference](https://github.com/JFLibrary/JFLib/blob/main/docs/API.md#datastore): every public
  item of `datastore`, also on [docs.rs](https://docs.rs/jflib-datastore)

## License

MIT or Apache-2.0, at your choice.

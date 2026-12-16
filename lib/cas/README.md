# jflib-cas

A content-addressed, deduplicating and encrypted chunk store for backups, part of
[JFLib](https://jflib.org). Files are cut into chunks by their content, every chunk is stored once
however many files and backups contain it, and the data, its indexes and the snapshots that
describe each backup are encrypted and authenticated. Even the ids and the boundaries of the
chunks depend on the repository's key, so without it they tell nothing about the files inside. It
is plain Rust, without the standard library and without a line of `unsafe` code.

## How it is used

A repository is a folder, or any other place that keeps objects by name (see below).
`Repo::create` sets one up with its options, `Repo::open` opens it with one of its keys. A backup writes the data of its files through a `Writer`, describes what it saved
in a `Snapshot` and saves that; a restore loads a snapshot and reads the chunks back.

```rust
use jflib::cas::{Node, NodeKind, Repo, Snapshot, Unlock};

let repo = Repo::open("D:/Backups/repo", Unlock::Passphrase(passphrase))?;
let mut w = repo.writer();
let (chunks, size) = w.put_stream(&mut |buf: &mut [u8]| read_more(buf), &|| false)?;
let (_stats, unsaved) = w.finish_unsaved()?;               // a gc waits until the snapshot is saved
let file = Node { name: "D:/Docs/report.pdf".into(), kind: NodeKind::File, size, chunks, ..Node::default() };
let snap = Snapshot { id: "2026-11-13-0800".into(), created: now, roots: vec![file], ..Snapshot::default() };
unsaved.save_snapshot(&snap, &signer)?;                    // signed with a crypto::ed25519::Keypair
```

Directories are stored as tree chunks of their entries, so an unchanged folder produces the same
tree chunk and is stored only once. Snapshots are signed: the key given at creation
(`CreateOptions::signer`) and the ones added with `trust_signer` are trusted, `save_snapshot`
refuses any other key with `CasError::UntrustedSigner`, and `load_snapshot` returns a snapshot
only after checking its signature against the trusted keys. The list of trusted keys is
protected by the repository key, so it keeps out other keys and mistakes, not someone who can
open the repository: that can call `trust_signer` too. `read_chunk` and `read_tree` give back the
plain data. Several writers can run at once; one holder (a process, through `Store::lock`) has
a repository at a time.

## Where it is stored

A repository consists of objects of four kinds: its config, packs of sealed chunks, the index of
each pack and the snapshots. The `Store` trait keeps them by kind and name, the way S3, SFTP or
WebDAV keep files: `get`, `get_range`, `put`, `delete`, `list`, `init` for a new repository and
`lock`. `Repo::create(path, ..)` and `Repo::open(path, ..)` use `Folder`, the store in a folder of
the file system (a path of JFLib's file layer, so also `mem://` or another mount);
`Repo::create_in(store, ..)` and `Repo::open_in(store, ..)` take any other.

`cas::remote::S3Store` keeps a repository below a prefix of an S3 bucket (Amazon S3, MinIO, Ceph,
Garage, R2 and the other services with its API), through `jflib-netfs`'s client:

```rust
use jflib::cas::remote::S3Store;
use jflib::cas::{Repo, Unlock};
use jflib::netfs::s3::{Bucket, Config};

let bucket = Bucket::new(Config::aws("eu-central-1", "backups", creds).ok_or("region")?, client);
let repo = Repo::open_in(S3Store::new(bucket, "office"), Unlock::Master(&key))?;
```

The remote stores lay a repository out as `Folder` does, so a folder repository copied to a
bucket as it is opens there, and back. Their lock is made of lock objects (`cas::remote::lock`):
a holder writes one and lists the others twice, so of two that start at once at least one sees
the other; a thread writes it again (every five minutes by default), and a lock object that has
not been written for longer than its holder's lock lives (30 minutes by default; `LockTimes`
through `with_lock_times` sets other times, up to a day) by the server's clock belongs to a
holder that is gone (a listing without the server's time takes no lock). The name of a lock
object carries its holder's time, so a newcomer with shorter times waits as long as the holder's
lock lives. A holder that finds its lock object removed or stale by the server's clock, or could
not refresh it for `lost_ms` (25 minutes by default; counting the time the machine slept, also
with its clock set back, and a refresh that only got through after that), has lost the
repository, and every write of its store fails from then on; a write that failed for the moment
is only tried again while the lock is still held. A lock whose taking took that long is not
handed out. Nothing on S3 or WebDAV can refuse the writes of a holder that froze for longer than
the lock lives, so the lock keeps apart holders that follow it, not one that was stopped in the
middle of a write; nor can it stop a client with a connection pool from sending a write once
more by itself (give the stores a client without a pool). A listing is as whole as the server
makes it: an S3 page without `KeyCount`, or one that counts less in it than S3 does, can leave
keys out unseen, and a WebDAV answer says nothing of how many members a folder has. gc removes
what no listed snapshot refers to, so it is only as safe as the server's listings. Another store that keeps objects by name (SFTP, a database)
implements `Store` and can use the same lock through `LockRoom`, or keep a lock the server holds
itself through `LockKeeper`.

`cas::remote::DavStore` keeps a repository in a folder of a WebDAV server, through
`jflib-netfs`'s `Dav`. Files go to `tmp/` first, their size is asked back and they are moved
into place: onto a free name that is a rename on the server, atomic. `repo.json` and a snapshot
saved again replace a file, and WebDAV removes the target of a move that overwrites first. So
the old version is moved aside into `tmp/` first, the new one onto the free name, and the old one
removed; a failure on the way moves the old one back. Where even that fails, the store reads the
old version from `tmp/` and the next holder of the lock puts it back. A new version that never
got into place is never read; a reader that finds neither looks at the place again (the
replacement may have just finished), reads of `repo.json` and snapshots wait for the store's own
replacements, a delete removes the old versions aside first, and every
removal asks the lock before it is sent. Tidying `tmp/` is best effort: what cannot be listed
or removed waits for the next holder, and the lock is handed out all the same. What the store
does not make in `tmp/` (another name
than an object's with its suffix) it leaves alone, and a place whose `tmp/` or `locks/` holds
such a file is no place for a new repository (`NotEmpty`). Where the
server has locks (class 2) the repository is held by its lock on `LOCK`, renewed like the lock
objects, which the store uses everywhere else (`DavLock::Auto`, the default). The server's lock
and lock objects do not see each other: every holder of a repository must take it the same way,
so a program that forces `DavLock::Objects` on a server with class 2 must do so for all of
them.

`cas::remote::SftpStore` keeps a repository in a folder of an SFTP server, through
`jflib-netfs`'s `Sftp` over an SSH channel (for now one that runs sftp-server as a command:
`netio::ssh` has no `subsystem` request yet). A file is made in `tmp/` exclusively, written,
synced (`fsync@openssh.com`), its size checked, and renamed onto its name with
`posix-rename@openssh.com`, which replaces a file atomically (a server without
`fsync@openssh.com` gets no puts, as none would be durable, unless `allow_unsynced` takes that
on); on a server without posix-rename a file that is there is replaced as on WebDAV, by moving
the old version aside first and back on a failure. SFTP has no sync of a folder (OpenSSH syncs
file handles alone), so the rename that publishes an object, and the removal of a delete, are as
durable as the server's file system makes them: one that journals its folders keeps them within
its commit interval (an index that comes back without its pack is neither loaded nor kept). Its lock
is made of lock objects, their age measured by the server's clock (the time of a file written
for that).

A store keeps four rules. A `put` is atomic and durable: once it returns, the whole object is
there, also after a crash, and a failed one leaves the old object or none, never a part of one.
(A store on a server cannot always tell: a write whose answer was lost on the way may have been
carried out, so after an error the new object may be there whole as well; read it back to know.) A `delete` that
returned stays done, and deleting what is not there is fine. `get` and `list` see every `put`
that returned before them. And `lock` keeps every other holder out, also one in another process
or on another machine, until its guard is dropped. Reads of chunks and the repair of a lost index
ask for ranges, so a store far away sends only what is needed; `get_range` has a default that
reads the whole object.

Nothing that comes back from a store is trusted. Packs, indexes and snapshots are sealed and
`repo.json` carries a MAC, so a store that changes or swaps objects is found out; a rollback to
older objects of the same repository is not. Names and sizes in a listing are checked before
they are used. What a store does see: the names and sizes of the objects and when they come and
go. Pack and index names are random, snapshot names are the ids given to `save_snapshot`.

## What is inside

Chunk boundaries come from content-defined chunking (FastCDC), so an insertion early in a file
moves one boundary and leaves the rest of the file's chunks, and their deduplication, intact. The
average chunk size is a power of two chosen at creation, 1 MiB by default. A chunk's id is a keyed
BLAKE3 hash of its content, and the table that drives the chunker is derived from the repository
key as well, so neither ids nor chunk sizes give anything away without it.

Chunks are compressed with LZ4 or zstd when that saves something, sealed with XChaCha20-Poly1305
and collected in pack files with sealed indexes; a pack repeats its index at the end, so a lost
index file can be rebuilt. A backup commits in order, packs, then indexes, then the snapshot, each
written atomically and durably, so a crash leaves at most packs that nothing references.

Every key comes from one random repository key. The repository's `repo.json` keeps it wrapped
several times: for the server's master key, for each passphrase (Argon2id with 64 MiB) and for a recovery
kit (an X25519 sealed box), so any of them opens the repository and a lost passphrase is not the
end. Snapshots can be made immutable for a number of days, during which `delete_snapshot` refuses
them; the period can be raised but never lowered, and a deletion goes by the period stored (after
a change whose answer was lost it reads it again) and waits for a change under way.

`check` verifies every snapshot, its signature and its references, and with `read_data` also reads,
decrypts and compares every stored chunk. `gc` removes what no snapshot references any more:
empty packs are deleted, packs less than 60 % in use are rewritten with their live chunks. It
stops, with nothing removed, when the snapshots cannot be listed or one of them does not open.

## Platforms

The crate needs JFLib's platform layer for its random numbers, locks and the `Folder` store, and
its network for the remote stores, so it is there on Windows, Linux, macOS, iOS and Android. In
the browser `jflib` leaves it out.

## How to get it

Like all of JFLib, the crate comes through the one dependency
[`jflib`](https://crates.io/crates/jflib), as `jflib::cas`. All of JFLib's crates share one
version and are released together.

## What's new in 0.2.2

The storage is a trait (`cas::Store`), the crate runs on Android, and a lost index file is repaired
from the pack's end alone. Fixes: `gc` deleted every pack when the snapshots folder could not be
read, and a `repo.json` without its MAC no longer opens. `Folder` works through open folders, so
links below the repository lead nowhere else. Everything is in the
[changelog](https://docs.rs/crate/jflib-cas/latest/source/CHANGELOG.md).

## Documentation

- [The building blocks of network programs](https://docs.rs/jflib/latest/jflib/guide/index.html#17-network-programs),
  in JFLib's guide
- [API reference](https://github.com/JFLibrary/JFLib/blob/main/docs/API.md#cas): every public item
  of `cas`, also on [docs.rs](https://docs.rs/jflib-cas)

## License

MIT or Apache-2.0, at your choice.

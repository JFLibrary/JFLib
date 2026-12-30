# Changelog of jflib-cas

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

## [0.2.3] - 2026-12-30

### Added

- `cas::remote::S3Store` (U26a): a repository below a prefix of an S3 bucket (jflib-netfs: `netfs::s3::Bucket`), in the layout of a folder (`remote::object_path`, `remote::name_at`: a folder repository copied object by object opens from the bucket). `remote::lock`: the lock of a store that keeps objects by name, safe on S3's consistency model -- lock objects under locks/, written and listed twice (of two that start at once at least one sees the other; a lock name a listing gives twice, also on two pages, is an error, as it may stand in for a fresh one left out), stale after more than 30 minutes by the server's clock (whole seconds, so never at 30 minutes; never the local one; a listing without the server's time takes no lock) and passed over rather than removed first -- a lock object's name carries its holder's stale_s, and a newcomer with shorter times waits for the holder's --, refreshed by a thread every 5 minutes (a lock whose thread cannot start is not taken; a lock write that failed is removed again, so no object of nobody's is left where the removal goes through); a holder whose lock object is gone or stale itself by the server's clock (a newcomer's object beside it is no sign of a takeover), or that could not refresh for 25 minutes (the machine's sleep counted: the larger of the monotonic and the wall clock's time, `Stamp`; a refresh whose listing or write ends after that counts for nothing), has lost it, and every put and delete of the store is InUse from then on (a write after 10 minutes without a refresh checks first, and a write that failed for the moment is tried again only while the lock is held). The time since a refresh counts the machine's sleep also with its clock set back (`Stamp` with `plat::boot_time_us`); a lock whose taking took lost_ms is not handed out; a late renewal of a lock given up leaves the next one of the same store alone (a generation per lock); the lock objects of an S3Store are aged by the Date of their own page of the listing. A guard that is dropped waits for a renewal on its way; a write waits for a renewal on its way and does not start after one that failed before one succeeds; a write's tries again go only under the lock it started with; a renewal that fails after lost_ms is lost; our own lock object counts stale by the rule newcomers go by; a renewal's rewrite is tried again only in time (`LockRoom::write_if`). What remains: a write already on its way when the lock is lost -- S3, WebDAV and SFTP cannot refuse it (no fencing). S3Store's init passes over lock objects (a stale one of a create that crashed no longer blocks the place). A write takes its ticket with its check (`LockState::begin`, `same`, `Ticket`); a write begun without a lock stops once a lock is taken meanwhile; an earlier lock's ticket never renews a later one; a lock is handed out only once its thread runs; the next renewal is due refresh_ms after the last one began. Documented: a server whose clock jumps ahead by more than the lease lets a newcomer take a lock its holder still keeps. `LockRoom`, `LockState` (`with_clock`), `acquire`, `lease`, `LockTimes` (`valid`: acquire refuses times that are not safe, stale_s at most `MAX_STALE_S`, a day), `Stamp` and `Clock` are public for other stores
- `cas::remote::DavStore` (U26b): a repository in a folder of a WebDAV server, in the layout of a folder. A put goes to tmp/, its size is asked back (a server that stored less is an error), then MOVE onto the free name. repo.json and a snapshot saved again replace a file: the old version is moved aside into tmp/ first (a MOVE that overwrites removes the target before it may fail), the new one onto the free name, the old one removed; a failure moves the old one back, or -- that failing too -- leaves it in tmp/, where get and list read it while the object is missing and the next holder puts it back. A new version that never got in place is never read; a reader that finds neither looks at the place again (a replacement that finished between its looks); the old one is moved back only while the lock is held; a delete removes the old versions aside first; tidying tmp/ asks the lock before each removal. Every removal asks the write's lock before its first try too (a removal of the old version only accepted, 202, is no removal); a replacement removes older versions aside before it moves the one in place aside; a lock lost while tidying is not handed out; unsafe times are refused before the server's lock is asked for; get_range of repo.json and snapshots sees what get sees; init takes the leftovers of a create that crashed for no repository. The upload to tmp/ goes, and is tried again, only under the write's lock; puts and deletes of repo.json and snapshots through one store never interleave; a renewal of the server's lock is tried again only within lost_ms. The lock: the server's own exclusive LOCK on LOCK where it has class 2 (renewed with its token, lost when the server no longer knows it; a server that grants less than lost_ms gets renewals within its time, a grant not said or a renewal granted for less holds no lock), lock objects elsewhere (`DavLock`; not taken from listings without the server's time, Date). Uploads in tmp/ older than a day by the server's clock are removed by the next holder, old versions aside of objects that are there at once; a file of tmp/ the store does not make (not an object's file name with its 24 hex digits, or an old version of anything but repo.json or a snapshot) is left alone, and a place whose tmp/ or locks/ holds one is no place for a new repository (NotEmpty). Tidying is best effort: a tmp/ that cannot be listed or a removal that fails leaves files for the next holder, and the lock is handed out all the same. A MOVE that failed is tried again by the store while its source is there and the lock still held (asked before every try), and one the server carried out whose answer was lost is known by its source gone; deletes are tried again only while the lock is held; folders that are there but refuse MKCOL (403 on a read-only parent) are taken as they are (asked for with their '/', which a server that redirects a folder without it answers); LOCK is written as a file before it is locked (no lock-null resource, which listings refuse); names in tmp/ carry the time, so the later of two old versions aside is read. `remote::lock` gains `LockKeeper` (`renew` asks between its steps whether it is still in time) and `hold` for locks a server keeps itself (unsafe times refused as by acquire), `LockState::now`; `LockState::check` and `refresh` take no argument any more
- `cas::remote::SftpStore` (U26c): a repository in a folder of an SFTP server. A put makes its file in tmp/ exclusively, writes, syncs (fsync@openssh.com) and checks it, then posix-rename onto the name (atomic replace; tried again by the store while its source is there and the lock held, one done whose answer was lost known by its source gone); without that extension a file that is there is replaced as DavStore replaces repo.json -- the old version moved aside into tmp/, the new one renamed onto the free name, the old one removed; a failure moves the old one back, or leaves it in tmp/, where get and list read repo.json and snapshots and the next holder puts it back (names in tmp/ carry the time: the later of two old versions aside is read; a new version that never got in place is never read). Lock objects aged by the server's clock (the time of a file written for it; one listed without its time takes no lock); uploads and probes of the clock (tmp/clock.<suffix>) in tmp/ older than a day removed by the next holder, a file of tmp/ the store does not make left alone (old versions of every kind are its own here, as a put without posix-rename replaces any object) (`remote::tmp_name`, shared with DavStore), and a place whose tmp/ or locks/ holds one is no place for a new repository (NotEmpty); tidying is best effort, as in DavStore; a delete removes old versions aside of every kind (a pack deleted is never put back by tidying); folders are known by their full paths (a root named "tmp" gets its own tmp/); probes of the clock in tmp/ are SftpStore's alone; an upload or a probe of the clock whose connection broke after its file was made is tried again under a new name (the file before is left for tidying); a rename asks the lock once its session is there (`Sftp::rename_if`); a server without fsync@openssh.com gets no puts unless the caller takes on that they are not durable (`SftpStore::allow_unsynced`); the tmp/ names the store makes are reserved (a file of another's with one is taken for its own); reads of repo.json and snapshots (get, list) wait for the store's replacements, as in DavStore, so two of them one after the other cannot hide an object from a reader; removals tried again only while the lock is held. As DavStore: the old version moved back only while the lock is held, a reader that finds neither looks at the place again, a delete removes the old versions aside first, tidying asks the lock before each removal; the server's clock is asked before the lock objects are listed. Every removal asks the write's lock before its first try too, a write's renames and removals go only under the lock it started with, a replacement removes older versions aside before it moves the one in place aside, a lock lost while tidying is not handed out, get_range of repo.json and snapshots sees what get sees, init takes the leftovers of a create that crashed for no repository, a renewal rewrites its lock object again only in time (`Sftp::write_file_if`); writes take their ticket with their check (`LockState::begin`), the upload to tmp/ goes and is tried again only under it, and puts and deletes of repo.json and snapshots through one store never interleave

### Changed

- `Repo::create_in` looks for repo.json again once it holds the lock (NotEmpty): another create that found the place empty at the same moment no longer has its repository overwritten by one of a new key. A change of repo.json (`set_immutable_days`, `add_passphrase`, `trust_signer`, ...) is made to the stored one, read with its MAC checked: a write that reported an error but went through (a store on a server, its answer lost) is no longer undone by the next change, and a snapshot's retention after such an error is read from what is stored before a deletion goes by it; a deletion holds the lock of repo.json from its look at the retention to the delete, so a raise under way (its answer lost or not) comes first and counts, or waits
- An index file whose pack is gone (a gc's delete of the index undone by a crash of a server that cannot sync its folders, SFTP or WebDAV) is no longer loaded when a repository opens -- it served reads and deduplication of chunks that are not there -- and `gc` and `repair_index` remove it. Opening lists the packs for that

### Fixed

- The lock of a repository on a server (`cas::remote::lock`: S3, WebDAV, SFTP) is renewed when a renewal is due, not whenever its thread wakes: Windows' WaitOnAddress returns for no reason on a machine with more threads ready than processors, and each such wake-up sent a renewal nobody needed (a listing and a write of the lock object; where it failed, the next write had to renew first). The lock held all the same

## [0.2.2] - 2026-12-02

### Added

- The storage is a trait: cas::Store (lib/cas/store.rs) keeps a repository's objects by kind (store::Kind: Config, Pack, Index, Snapshot) and name, the way S3, SFTP or WebDAV keep files -- location, init (a new repository; NotEmpty), lock (one holder; InUse, a StoreLock guard), get, get_range (with a default that reads the whole object), put, delete, list with sizes; implemented for Box and Arc of a store. Its rules: a put is atomic and durable, a delete stays done, reads see every put before them, the lock keeps out holders of other processes and machines. cas::Folder is the store in a folder (the layout as before, also on vfs mounts such as mem://); Repo::create_in, Repo::open_in, Repo::store and peek_id_in take any store, Repo::create, Repo::open and peek_id a folder as before. store::name_ok says which names a store is asked for
- On Android too: `jflib` takes the crate there now that `plat::fs` has the files (docs/ANDROID.md, AN3); docs.rs builds it for `aarch64-linux-android`

### Changed

- JSON (pack indexes, snapshots, the repository's config) goes through jflib-formats (`formats::json`); the crate no longer depends on jflib-agent-core. Its API is unchanged.
- Repairing a lost index file (repair_index, and gc before it sweeps) reads the index from the pack's end in two ranges instead of the whole pack. A pack the index names but the store does not have is Corrupt ("pack ... missing"), it was Io; a snapshot id with a NUL is refused like the other invalid ids (NotFound), and snapshot_ids leaves out names that cannot be ids. Repo::open reads repo.json again once it holds the lock, and Repo::create takes the lock before it writes repo.json

### Fixed

- gc deleted every pack when the snapshots folder could not be read (a refused read_dir: the rights, a network share gone): it took the folder for one without snapshots. It now stops with the error, and check fails too (snapshot_ids alone still answers an empty list). gc also keeps a pack whose index file it cannot delete, where it deleted the pack anyway: the index left behind named chunks that were gone, and on the next open it could win over the copies a repack had moved
- `Folder`: a pack name whose first two bytes are not whole letters is refused instead of panicking

### Security

- A repo.json without its MAC no longer opens (`Corrupt`). It was sealed again as genuine, so whoever could write it could change signers, retention and keys; every published version writes the MAC.
- `Folder` lists and removes through open folders (`plat::fs::Dir`): the repository's folder is taken as it is, a folder below it that is a link -- data, a pack folder, index, snapshots -- is refused, also one swapped in after gc listed it. gc followed such a link and removed another repository's packs as orphans of its own (a gc of a repository whose data folder leads to another one now stops with the error). `Repo::set_immutable_days` reads the current value under the lock it writes with: a raise that came in between is never lowered

## [0.2.1] - 2026-11-16

No changes in this crate. It was released with the others because all of JFLib's crates move together.

## [0.2.0] - 2026-11-14

### Added

- `Writer::finish_unsaved() -> (WriteStats, Unsaved)` and `Unsaved::save_snapshot`: finish a
  writer and save its snapshot with gc kept out in between. Dropping the `Unsaved` gives the
  backup up and lets gc run again.

### Changed

- `Repo::save_snapshot` and `Unsaved::save_snapshot` refuse a key the repository does not trust with the new `CasError::UntrustedSigner`. They added the key to the trusted signers by themselves, so `load_snapshot`'s signature check never refused a snapshot saved through the API and `trust_signer` changed nothing. Trusted are `CreateOptions::signer` and the keys given to `trust_signer`; a program that saves with another key calls `trust_signer` first. The list is protected by the repository key: it keeps out other keys and mistakes, not someone who can open the repository

### Fixed

- A backup's chunks are safe between the end of its writer and its snapshot. A gc in another
  thread that waited for the writer ran in exactly that gap, removed the new chunks as
  unreferenced, and the snapshot was stored without its data. Backups where a gc can run beside
  them finish with `finish_unsaved`; `Repo::save_snapshot` waits for a running gc and refuses
  (`CasError::NotFound`) a snapshot whose chunks a gc has removed.
- `gc` rebuilds lost index files from the packs' trailers before it sweeps, as `repair_index`
  does: a pack whose index file was lost went as one nobody uses, together with the chunks of its
  snapshots. It refuses (`CasError::Corrupt`) and removes nothing while a referenced chunk is
  missing and a pack without an index and without a readable trailer is left.

## [0.1.0] - 2026-11-08

First release on crates.io.

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.2.3...HEAD
[0.2.3]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/JFLibrary/JFLib/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/JFLibrary/JFLib/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/JFLibrary/JFLib/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/JFLibrary/JFLib/releases/tag/v0.1.0

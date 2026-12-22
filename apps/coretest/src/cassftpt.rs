// cassftpt -- cas::remote::SftpStore against sftpsrv (part of the group cas): a repository's
// whole life (cast::store) on a server with posix-rename and fsync and on one without either,
// the layout (tmp/ empty, the lock objects gone), the lock by lock objects with the server's
// clock (a probe file's time; a server two hours behind the local clock), no lock from lock
// objects listed without their times, a lock object removed behind the holder's back, a rename
// or a REMOVE cut off while the lock was taken is not tried again; then faults under a
// repository: a backup through connections that close at a READ and a READDIR (new sessions), a
// file stored by half (refused, nothing there, its temporary file gone), on a server without
// posix-rename a replacement of repo.json or a snapshot whose new version does not get in place
// (the old one moved back, or -- that failing too -- read from tmp/ and put back by the next
// holder two days later), two old versions aside in one second (the later one read), a new
// version that never got in place not read, leftovers of tmp/ swept, a listing that keeps
// breaking stops gc with nothing removed.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use cas::remote::lock::LockTimes;
use cas::remote::SftpStore;
use cas::store::{Kind, Store};
use cas::{CasError, Repo, Unlock};
use crypto::ed25519::Keypair;
use netfs::Retry;

use crate::cast::{content, dir_of, file, opts, put, snap, store, Rng};
use crate::netfssftpt::{client, quick};
use crate::sftpsrv::{Fault, SftpSrv};
use crate::T;

// the places whose session could not be made: each is a failure (run checks at the end), and
// its store refuses every call -- never another backend that could pass the checks
static NO_SESSION: plat::sync::Mutex<Vec<String>> = plat::sync::Mutex::new(Vec::new());

fn ss(srv: &SftpSrv, root: &str) -> Box<dyn Store> {
    match client(srv, quick()) {
        Some(c) => Box::new(SftpStore::new(c, root)),
        None => {
            NO_SESSION.lock().push(String::from(root));
            Box::new(crate::cast::Refusing)
        }
    }
}

// (a server without fsync@openssh.com: puts that are not durable taken on)
fn ss_unsynced(srv: &SftpSrv, root: &str) -> Box<dyn Store> {
    match client(srv, quick()) {
        Some(c) => Box::new(SftpStore::new(c, root).allow_unsynced()),
        None => {
            NO_SESSION.lock().push(String::from(root));
            Box::new(crate::cast::Refusing)
        }
    }
}

fn store_of(srv: &SftpSrv, root: &str, retry: Retry, case: &str) -> Option<SftpStore> {
    let s = client(srv, retry).map(|c| SftpStore::new(c, root));
    if s.is_none() {
        NO_SESSION.lock().push(format!("{} ({})", case, root));
    }
    s
}

pub fn run(t: &mut T) {
    let Some(srv) = SftpSrv::start() else {
        t.check("sftp: the test server starts", false);
        return;
    };
    store(t, "sftp", &|| ss(&srv, "repos/one"));
    srv.set_extensions(false, false);
    // (without fsync@openssh.com a put is not durable: refused, unless taken on)
    let refused = ss(&srv, "repos/nosync").put(Kind::Snapshot, "n1", b"1");
    t.check(&format!("sftp: a server without fsync: a put refused ({:?})", refused), matches!(refused, Err(CasError::Io(_))) && srv.file("repos/nosync/snapshots/n1.snap").is_none());
    store(t, "sftp, plain rename, unsynced", &|| ss_unsynced(&srv, "repos/two"));
    srv.set_extensions(true, true);
    layout(t, &srv);
    locks(t, &srv);
    faults(t, &srv);
    let lost = core::mem::take(&mut *NO_SESSION.lock());
    t.check(&format!("sftp: every session made (none for {:?})", lost), lost.is_empty());
}

fn layout(t: &mut T, srv: &SftpSrv) {
    let files = srv.files("repos/one");
    t.check(&format!("sftp layout: the files of a folder ({})", files.len()), files.iter().any(|f| f == "repos/one/repo.json") && files.iter().any(|f| f.starts_with("repos/one/snapshots/")) && files.iter().any(|f| f.starts_with("repos/one/index/")));
    let packs: Vec<&String> = files.iter().filter(|f| f.starts_with("repos/one/data/")).collect();
    t.check(&format!("sftp layout: packs below their first two characters ({})", packs.len()), !packs.is_empty() && packs.iter().all(|f| f.len() > 23 && f[15..17] == f[18..20] && f.ends_with(".pack")));
    t.check("sftp layout: nothing left in tmp/, no lock objects", !files.iter().any(|f| f.starts_with("repos/one/tmp/") || f.starts_with("repos/one/locks/")));
    t.check("sftp layout: fsync used", srv.fsyncs() > 0);
}

fn short() -> LockTimes {
    LockTimes { stale_s: 1800, refresh_ms: 100, check_ms: 1000, lost_ms: 1500 }
}

fn locks(t: &mut T, srv: &SftpSrv) {
    let p = "repos/lock";
    if let Some(a) = store_of(srv, p, quick(), "lock: taken, kept, lost") {
        let a = a.with_lock_times(short());
        let g = a.lock();
        t.check("sftp lock: taken, one lock object", g.is_ok() && srv.files(&format!("{}/locks", p)).len() == 1);
        t.check("sftp lock: a second holder is kept out", matches!(ss(srv, p).lock(), Err(CasError::InUse)));
        t.check("sftp lock: the clock's probe files are gone", srv.files(&format!("{}/tmp", p)).is_empty());
        for k in srv.files(&format!("{}/locks", p)) {
            srv.remove(&k);
        }
        plat::sleep_ms(400);
        t.check("sftp lock: removed behind its back: the next write is InUse", matches!(a.put(Kind::Snapshot, "w1", b"1"), Err(CasError::InUse)) && srv.file(&format!("{}/snapshots/w1.snap", p)).is_none());
        drop(g);
    }
    // the server's clock decides: it runs two hours behind the local one
    srv.set_clock(-7200);
    let other = format!("{}/locks/00aa11bb.lock", p);
    srv.set_file(&other, b"{}");
    t.check("sftp lock: a server two hours behind: its fresh lock keeps out", matches!(ss(srv, p).lock(), Err(CasError::InUse)));
    srv.age(&other, 1900);
    let g = ss(srv, p).lock();
    t.check("sftp lock: ... its stale one is passed over and removed", g.is_ok() && srv.file(&other).is_none());
    drop(g);
    // a listing whose names come without their times: a fresh lock object would look written
    // in 1970 and be passed over -- no lock without the times
    srv.set_file(&other, b"{}");
    srv.sticky(Fault::NoDirTimes);
    let g = ss(srv, p).lock();
    srv.clear();
    t.check(&format!("sftp lock: lock objects listed without their times: no lock ({:?})", g.as_ref().err()), matches!(g, Err(CasError::Io(_))));
    t.check("sftp lock: ... and the other holder's lock object left alone", srv.file(&other).is_some() && srv.files(&format!("{}/locks", p)).len() == 1);
    drop(g);
    srv.remove(&other);
    srv.set_clock(0);
    // a rename or a REMOVE tried again after a broken connection asks the lock first: somebody
    // took it meanwhile (its objects gone), so nothing more is written or removed
    let every = LockTimes { stale_s: 1800, refresh_ms: 600_000, check_ms: 0, lost_ms: 900_000 };
    if let Some(a) = store_of(srv, p, quick(), "lock: a rename or REMOVE after the lock was taken") {
        let a = a.with_lock_times(every);
        let g = a.lock();
        srv.fault(Fault::RenameLost);
        let r = a.put(Kind::Snapshot, "l1", b"1");
        t.check(&format!("sftp lock: a rename cut off while the lock was taken: not tried again, InUse ({:?})", r.as_ref().err()), g.is_ok() && matches!(r, Err(CasError::InUse)) && srv.faults_used() && srv.file(&format!("{}/snapshots/l1.snap", p)).is_none() && srv.files(&format!("{}/tmp", p)).len() == 1);
        for f in srv.files(&format!("{}/tmp", p)) {
            srv.remove(&f);
        }
        drop(g);
    }
    let l2 = format!("{}/snapshots/l2.snap", p);
    srv.set_file(&l2, b"2");
    if let Some(a) = store_of(srv, p, quick(), "lock: a REMOVE cut off while the lock was taken") {
        let a = a.with_lock_times(every);
        let g = a.lock();
        srv.fault(Fault::RemoveLost);
        let r = a.delete(Kind::Snapshot, "l2");
        t.check(&format!("sftp lock: a REMOVE cut off while the lock was taken: not tried again, InUse ({:?})", r.as_ref().err()), g.is_ok() && matches!(r, Err(CasError::InUse)) && srv.faults_used() && srv.file(&l2).is_some());
        drop(g);
    }
    srv.remove(&l2);
    for f in srv.files(&format!("{}/locks", p)) {
        srv.remove(&f);
    }
    // the server's clock asked before the lock objects are listed: a listing that takes an hour
    // (the clock jumps meanwhile) does not make another holder's fresh lock look stale
    let other = format!("{}/locks/00aa11bb.lock", p);
    srv.set_file(&other, b"{}");
    srv.fault(Fault::ClockJumpLocks);
    let g = ss(srv, p).lock();
    srv.set_clock(0);
    t.check(&format!("sftp lock: the clock jumps an hour while the locks are listed: the fresh one still keeps out ({:?})", g.as_ref().err()), matches!(g, Err(CasError::InUse)) && srv.faults_used() && srv.file(&other).is_some());
    drop(g);
    srv.remove(&other);
    // a replacement (no posix-rename) whose lock is lost before its new version goes in place:
    // the old one stays aside, not moved back; the next holder puts it back
    srv.set_extensions(false, true);
    let r1 = format!("{}/snapshots/r1.snap", p);
    let aside_store = store_of(srv, p, quick(), "lock: a replacement whose old one stays aside");
    let prepared = aside_store.is_some();
    if let Some(a) = aside_store {
        let a = a.with_lock_times(every);
        let g = a.lock();
        let first = a.put(Kind::Snapshot, "r1", b"old");
        srv.fault(Fault::RenamePass);
        srv.fault(Fault::RenameLost);
        let r = a.put(Kind::Snapshot, "r1", b"new");
        let left: Vec<String> = srv.files(&format!("{}/tmp", p)).into_iter().filter(|f| f.contains(".old.")).collect();
        t.check(&format!("sftp lock: the lock lost between the two renames of a replacement: InUse, the old one left aside, not moved back ({:?}, {:?})", r.as_ref().err(), left), g.is_ok() && first.is_ok() && matches!(r, Err(CasError::InUse)) && srv.file(&r1).is_none() && left.len() == 1 && srv.file(&left[0]).as_deref() == Some(&b"old"[..]));
        drop(g);
    }
    srv.set_extensions(true, true);
    // (only where the replacement above ran: without its session there is nothing to put back,
    // and the failed session is reported at the end)
    if prepared {
        let g = ss(srv, p).lock();
        t.check("sftp lock: ... the next holder puts it back", g.is_ok() && srv.file(&r1).as_deref() == Some(&b"old"[..]) && !srv.files(&format!("{}/tmp", p)).iter().any(|f| f.contains(".old.")));
        drop(g);
    }
    for f in srv.files(&format!("{}/tmp", p)) {
        srv.remove(&f);
    }
    // the lock lost while the holder tidies tmp/: it stops and leaves the rest
    let uploads: Vec<String> = ["aa", "bb"].iter().map(|n| format!("{}/tmp/{}.pack.0000000000000001aaaaaaaa", p, n.repeat(32))).collect();
    for f in &uploads {
        srv.set_file(f, b"x");
        srv.age(f, 2 * 86_400);
    }
    if let Some(a) = store_of(srv, p, quick(), "lock: tidying stops once the lock is lost") {
        srv.fault(Fault::RemoveLost);
        let g = a.with_lock_times(every).lock();
        let left: Vec<String> = srv.files(&format!("{}/tmp", p)).into_iter().filter(|f| f.ends_with(".pack.0000000000000001aaaaaaaa")).collect();
        t.check(&format!("sftp lock: tidying tmp/ stops once the lock is lost, and the lock is not handed out ({:?}, {:?})", g.as_ref().err(), left), matches!(g, Err(CasError::InUse)) && srv.faults_used() && left.len() == 2);
        drop(g);
    }
    let g = ss(srv, p).lock();
    t.check("sftp lock: ... the next holder tidies them", g.is_ok() && uploads.iter().all(|f| srv.file(f).is_none()));
    drop(g);
    for f in srv.files(&format!("{}/tmp", p)).into_iter().chain(srv.files(&format!("{}/locks", p))) {
        srv.remove(&f);
    }
}

fn faults(t: &mut T, srv: &SftpSrv) {
    let p = "repos/faults";
    let signer = Keypair::from_seed(&[3u8; 32]);
    let master = [1u8; 32];
    srv.set_file(&format!("{}/stray", p), b"x");
    t.check("sftp faults: create where something lies: NotEmpty", matches!(Repo::create_in(ss(srv, p), &opts(master, None, &signer)), Err(CasError::NotEmpty)));
    // the place of a create that crashed after init (empty folders, a stale lock object): no
    // repository, a create goes on; anything in index/ is one
    let pc = "repos/crashedcreate";
    for d in ["data", "index", "snapshots", "tmp"] {
        srv.set_file(&format!("{}/{}/x", pc, d), b"");
        srv.remove(&format!("{}/{}/x", pc, d));
    }
    let stale = format!("{}/locks/{:08x}{}.lock", pc, 1800, "cd".repeat(16));
    srv.set_file(&stale, b"{}");
    srv.age(&stale, 1900);
    let made = Repo::create_in(ss(srv, pc), &opts(master, None, &signer));
    t.check(&format!("sftp faults: create over what a crashed create left ({:?})", made.as_ref().err()), made.is_ok());
    drop(made);
    srv.set_file("repos/notempty/index/x.idx", b"x");
    t.check("sftp faults: ... a place with something in index/: NotEmpty", matches!(Repo::create_in(ss(srv, "repos/notempty"), &opts(master, None, &signer)), Err(CasError::NotEmpty)));
    // a file in tmp/ or locks/ the store does not make there is somebody's: NotEmpty, the file
    // left (the lock's tidying would else take a tmp/ file two days old for a leftover)
    let report = "repos/strangetmp/tmp/report.pdf";
    srv.set_file(report, b"r");
    srv.age(report, 2 * 86_400);
    let r = Repo::create_in(ss(srv, "repos/strangetmp"), &opts(master, None, &signer));
    t.check(&format!("sftp faults: ... a place with a file of its own in tmp/: NotEmpty, the file kept ({:?})", r.as_ref().err()), matches!(r, Err(CasError::NotEmpty)) && srv.file(report).is_some() && srv.file("repos/strangetmp/repo.json").is_none());
    drop(r);
    srv.set_file("repos/strangelocks/locks/notes.txt", b"n");
    t.check("sftp faults: ... a file of its own in locks/: NotEmpty", matches!(Repo::create_in(ss(srv, "repos/strangelocks"), &opts(master, None, &signer)), Err(CasError::NotEmpty)));
    srv.set_file("repos/crashedupload/tmp/repo.json.0000000000000001aaaaaaaa", b"x");
    srv.set_file("repos/crashedupload/tmp/clock.0000000000000001aaaaaaaa", b"");
    // (an old version of a pack too: without posix-rename a put replaces any object that way)
    srv.set_file(&format!("repos/crashedupload/tmp/{}.pack.old.0000000000000002bbbbbbbb", "ab".repeat(32)), b"x");
    let r = Repo::create_in(ss(srv, "repos/crashedupload"), &opts(master, None, &signer));
    t.check(&format!("sftp faults: ... an upload, a probe of the clock and an old version of a pack a crashed create left in tmp/ are no repository ({:?})", r.as_ref().err()), r.is_ok());
    drop(r);
    // a root named like one of the store's folders: its own tmp/ is made below it (the folders
    // made are known by their full paths, "tmp" the root is no "tmp/tmp")
    let r = Repo::create_in(ss(srv, "tmp"), &opts(master, None, &signer));
    let saved = r.as_ref().is_ok_and(|repo| repo.save_snapshot(&snap("t1", alloc::vec![], 0), &signer).is_ok());
    t.check(&format!("sftp faults: a root named \"tmp\": created, a snapshot saved below it ({:?})", r.as_ref().err()), saved && srv.file("tmp/snapshots/t1.snap").is_some() && srv.file("tmp/repo.json").is_some());
    drop(r);
    // a put whose connection breaks after its upload's file was made: tried again under a new
    // name (the file of the try before is left for the next holder's tidying)
    let pw = "repos/cutwrite";
    let st = ss(srv, pw);
    srv.fault(Fault::CutWrite);
    let r = st.put(Kind::Snapshot, "w1", b"w1");
    drop(st);
    let left = srv.files(&format!("{}/tmp", pw));
    t.check(&format!("sftp faults: a put cut off after its upload's OPEN: written under a new name ({:?}, {:?})", r, left), r.is_ok() && srv.file(&format!("{}/snapshots/w1.snap", pw)).as_deref() == Some(&b"w1"[..]) && left.len() == 1);
    // a pack deleted while an old version of it lies aside (a replacement without posix-rename
    // whose removal of it failed): the old version goes with it, so tidying never brings the
    // deleted pack back
    // an upload whose exclusive OPEN was carried out with its answer lost: tried again under a new
    // name (the file of the try before left for tidying)
    let po = "repos/cutopen";
    let st = ss(srv, po);
    srv.fault(Fault::CutOpen);
    let r = st.put(Kind::Snapshot, "o1", b"o1");
    drop(st);
    let left = srv.files(&format!("{}/tmp", po));
    t.check(&format!("sftp faults: a put whose exclusive OPEN lost its answer: written under a new name ({:?}, {:?})", r, left), r.is_ok() && srv.file(&format!("{}/snapshots/o1.snap", po)).as_deref() == Some(&b"o1"[..]) && left.len() == 1);
    let pp = "repos/packaside";
    let pack = "cd".repeat(32);
    let aside = format!("{}/tmp/{}.pack.old.0000000000000001aaaaaaaa", pp, pack);
    let st = ss(srv, pp);
    let put_ok = st.put(Kind::Pack, &pack, b"new").is_ok();
    srv.set_file(&aside, b"old");
    let del = st.delete(Kind::Pack, &pack);
    drop(st);
    let g = ss(srv, pp).lock();
    t.check(&format!("sftp faults: a pack deleted with an old version aside: both gone, not brought back by the next holder ({:?})", del), put_ok && del.is_ok() && g.is_ok() && srv.file(&aside).is_none() && srv.file(&format!("{}/data/cd/{}.pack", pp, pack)).is_none());
    drop(g);
    srv.remove(&format!("{}/stray", p));
    let Ok(repo) = Repo::create_in(ss(srv, p), &opts(master, None, &signer)) else {
        t.check("sftp faults: create", false);
        return;
    };
    let mut r = Rng(51);
    let data = r.bytes(500_000);
    let mut w = repo.writer();
    let ids = put(&mut w, &data);
    let tid = w.put_tree(&cas::Tree { nodes: alloc::vec![file("f.bin", &ids, data.len())] }).unwrap_or([0; 32]);
    let _ = w.finish();
    t.check("sftp faults: a backup", repo.save_snapshot(&snap("f1", alloc::vec![dir_of(tid)], 0), &signer).is_ok());
    srv.fault(Fault::CutRead);
    srv.fault(Fault::CutReaddir);
    t.check("sftp faults: read back through connections that close (new sessions)", content(&repo, &ids) == data && repo.snapshot_ids() == ["f1"] && srv.faults_used());
    // a file stored by half: refused, nothing there, its temporary file gone
    srv.fault(Fault::ShortStore);
    let r2 = repo.save_snapshot(&snap("f2", alloc::vec![dir_of(tid)], 0), &signer);
    t.check(&format!("sftp faults: a file stored by half is refused ({:?})", r2), matches!(r2, Err(CasError::Io(_))) && srv.faults_used() && repo.snapshot_ids() == ["f1"] && srv.files(&format!("{}/tmp", p)).is_empty());
    drop(repo);
    replaced_without_rename(t, srv, p, master, &signer, tid);
    // (the server's extensions back, also where the case ended early)
    srv.set_extensions(true, true);
    // a rename done whose answer was lost: the put is done; one cut off before it was done:
    // tried again by the store (netfs does not, a rename is not idempotent)
    if let Some(a) = store_of(srv, "repos/renames", quick(), "a rename whose answer was lost") {
        srv.fault(Fault::RenameDone);
        let r = a.put(Kind::Snapshot, "r1", b"done");
        t.check(&format!("sftp faults: a rename done whose answer is lost: the put is done ({:?})", r.as_ref().err()), r.is_ok() && srv.file("repos/renames/snapshots/r1.snap").as_deref() == Some(&b"done"[..]) && srv.files("repos/renames/tmp").is_empty());
    }
    // (DropRename cuts the protocol's RENAME: a server without posix-rename, a new session)
    srv.set_extensions(false, true);
    if let Some(b) = store_of(srv, "repos/renames", quick(), "a RENAME cut off (no posix-rename)") {
        srv.fault(Fault::DropRename);
        let r = b.put(Kind::Snapshot, "r2", b"again");
        t.check(&format!("sftp faults: a rename cut off before it was done: tried again by the store ({:?})", r.as_ref().err()), r.is_ok() && srv.faults_used() && srv.file("repos/renames/snapshots/r2.snap").as_deref() == Some(&b"again"[..]) && srv.files("repos/renames/tmp").is_empty());
    }
    srv.set_extensions(true, true);
    // two old versions of repo.json aside within the same second of the server's clock (left by
    // hosts before older ones were removed first): the later one is read, by the time its name
    // carries before the random part
    srv.set_extensions(false, true);
    if let Some(none) = store_of(srv, "repos/leftovers", Retry::NONE, "two old versions of repo.json aside") {
        let config = "repos/leftovers/repo.json";
        srv.remove(config);
        let (earlier, later) = ("repos/leftovers/tmp/repo.json.old.18eea8f600000001aaaaaaaa", "repos/leftovers/tmp/repo.json.old.18eea8f600000002bbbbbbbb");
        srv.set_file(later, b"later");
        srv.set_file(earlier, b"earlier");
        srv.set_mtime(earlier, 1_800_000_000);
        srv.set_mtime(later, 1_800_000_000);
        let text = none.get(Kind::Config, "repo").ok().flatten().map(|b| String::from_utf8_lossy(&b).into_owned());
        t.check(&format!("sftp faults: two old versions of repo.json aside in one second: the later one read ({:?})", text), text.as_deref() == Some("later"));
        srv.remove(earlier);
        srv.remove(later);
        // an older version aside that sorts newest goes before the one in place is moved aside:
        // a replacement that fails then reads the version in place before
        let (w, w_old) = ("repos/leftovers/snapshots/w.snap", "repos/leftovers/tmp/w.snap.old.ffffffffffffffff00000000");
        srv.set_file(w, b"v2");
        srv.set_file(w_old, b"v1");
        srv.set_mtime(w_old, srv.now() + 100);
        srv.fault(Fault::RenamePass);
        srv.fault(Fault::RenameFail);
        srv.fault(Fault::RenameFail);
        let r = none.put(Kind::Snapshot, "w", b"v3");
        t.check(&format!("sftp faults: a replacement that fails after an older version aside was left: the version in place before is read ({:?})", r.as_ref().err()), r.is_err() && none.get(Kind::Snapshot, "w").ok().flatten().as_deref() == Some(&b"v2"[..]) && srv.file(w_old).is_none());
        t.check("sftp faults: ... and read in a range as get reads it", none.get_range(Kind::Snapshot, "w", 1, 5).as_deref() == Ok(&b"2"[..]));
        let _ = none.delete(Kind::Snapshot, "w");
        // a new version that never got in place is never read
        srv.set_file("repos/leftovers/tmp/repo.json.ffffffffffffffff00000000", b"never published");
        t.check("sftp faults: a new version of repo.json that never got in place is not read", none.get(Kind::Config, "repo").is_ok_and(|c| c.is_none()));
        srv.remove("repos/leftovers/tmp/repo.json.ffffffffffffffff00000000");
        // a snapshot whose old version lies aside: listed and read from there, deleted with it
        let z = "repos/leftovers/tmp/z.snap.old.0000000000000001aaaaaaaa";
        srv.set_file(z, b"zz");
        t.check("sftp faults: a snapshot aside: listed and read", none.list(Kind::Snapshot).is_ok_and(|l| l.iter().any(|(n, size)| n == "z" && *size == 2)) && none.get(Kind::Snapshot, "z").ok().flatten().as_deref() == Some(&b"zz"[..]));
        t.check("sftp faults: ... deleted with its old version (it would come back)", none.delete(Kind::Snapshot, "z").is_ok() && srv.file(z).is_none() && none.list(Kind::Snapshot).is_ok_and(|l| !l.iter().any(|(n, _)| n == "z")));
        // a delete cut off on the way leaves what was read before: the old versions aside first
        let (y, y_old) = ("repos/leftovers/snapshots/y.snap", "repos/leftovers/tmp/y.snap.old.0000000000000001aaaaaaaa");
        srv.set_file(y, b"v2");
        srv.set_file(y_old, b"v1");
        srv.sticky(Fault::RemoveFailTmp);
        let r = none.delete(Kind::Snapshot, "y");
        srv.clear();
        t.check(&format!("sftp faults: a delete whose removal of the old version fails: what is read stays the newest ({:?})", r.as_ref().err()), r.is_err() && none.get(Kind::Snapshot, "y").ok().flatten().as_deref() == Some(&b"v2"[..]));
        t.check("sftp faults: ... and goes through when tried again", none.delete(Kind::Snapshot, "y").is_ok() && srv.file(y).is_none() && srv.file(y_old).is_none());
        // a writer that finishes a replacement between a reader's two looks: the place again
        let (x, x_old, x_new) = ("repos/leftovers/snapshots/x.snap", "repos/leftovers/tmp/x.snap.old.0000000000000001aaaaaaaa", "repos/leftovers/tmp/x.snap.0000000000000002bbbbbbbb");
        for (what, read) in [("get", true), ("list", false)] {
            srv.remove(x);
            srv.set_file(x_old, b"old");
            srv.set_file(x_new, b"new");
            srv.on_tmp_list(x_new, x, x_old);
            let found = if read { none.get(Kind::Snapshot, "x").ok().flatten().as_deref() == Some(&b"new"[..]) } else { none.list(Kind::Snapshot).is_ok_and(|l| l.iter().any(|(n, _)| n == "x")) };
            t.check(&format!("sftp faults: a replacement that finishes between the reader's looks: {} still finds it", what), found && srv.file(x).is_some() && srv.file(x_old).is_none());
        }
        srv.remove(x);
    }
    srv.set_extensions(true, true);
    // leftovers older than a day are swept by the next holder, old versions aside of objects
    // that are there at once
    // that are there at once, a probe of the clock a crash left too; files of tmp/ the store does
    // not make are left, however old
    let old = format!("{}/tmp/{}.pack.0000000000000001aaaaaaaa", p, "01".repeat(32));
    let young = format!("{}/tmp/{}.pack.0000000000000002bbbbbbbb", p, "02".repeat(32));
    let probe = format!("{}/tmp/clock.0000000000000001aaaaaaaa", p);
    let stranger = format!("{}/tmp/report.pdf", p);
    let copy = format!("{}/tmp/repo.json.bak", p);
    srv.set_file(&format!("{}/tmp/f1.snap.old.0000000000000001aaaaaaaa", p), b"old");
    for f in [&old, &probe, &stranger, &copy] {
        srv.set_file(f, b"old");
        srv.age(f, 2 * 86_400);
    }
    srv.set_file(&young, b"young");
    let Ok(repo) = Repo::open_in(ss(srv, p), Unlock::Master(&master)) else {
        t.check("sftp faults: reopen", false);
        return;
    };
    let left: Vec<String> = srv.files(&format!("{}/tmp", p));
    t.check(&format!("sftp faults: leftovers in tmp/ older than a day swept (an old probe of the clock too), younger ones kept, old versions of objects in place removed ({:?})", left), left.len() == 3 && left.contains(&young) && repo.immutable_days() == 10);
    t.check("sftp faults: ... files of tmp/ the store does not make left alone, also two days old", left.contains(&stranger) && left.contains(&copy));
    srv.remove(&stranger);
    srv.remove(&copy);
    // garbage, then a gc whose listings keep breaking: it stops, nothing goes
    let mut w = repo.writer();
    let _ = put(&mut w, &r.bytes(200_000));
    let _ = w.finish();
    let before = srv.files(p);
    // (only the listing of the snapshots breaks, every time: the indexes and packs list whole,
    // so gc stops at the snapshots, not before them)
    srv.set_readdir_path(Some(&format!("{}/snapshots", p)));
    srv.sticky(Fault::CutReaddir);
    let g = repo.gc(&mut |_, _| true);
    srv.clear();
    srv.set_readdir_path(None);
    t.check("sftp faults: gc whose listings keep breaking stops and removes nothing", g.is_err() && srv.files(p) == before);
    let g = repo.gc(&mut |_, _| true);
    t.check("sftp faults: with the listings whole: gc takes the garbage only", g.is_ok_and(|g| g.packs_deleted > 0) && content(&repo, &ids) == data);
    t.check("sftp faults: the check", repo.check(true, &mut |_, _| true).is_ok_and(|c| c.ok() && c.snapshots == 1));
}

// A server without posix-rename: repo.json and a snapshot replaced by moving the old one aside,
// then two days later the next holder.  (A case of its own: a session that cannot be made, or a
// repository that does not open, ends this case alone, not the ones after it.)
fn replaced_without_rename(t: &mut T, srv: &SftpSrv, p: &str, master: [u8; 32], signer: &Keypair, tid: [u8; 32]) {
    // a server without posix-rename: repo.json is replaced by moving the old one aside; its new
    // version not getting in place moves the old one back
    srv.set_extensions(false, true);
    let Some(single) = store_of(srv, p, Retry::NONE, "a replacement without posix-rename") else { return };
    let Ok(repo) = Repo::open_in(single, Unlock::Master(&master)) else {
        t.check("sftp faults: reopen", false);
        return;
    };
    let config = format!("{}/repo.json", p);
    let before = srv.file(&config);
    srv.fault(Fault::RenamePass);
    srv.fault(Fault::RenameFail);
    let cut = repo.set_immutable_days(9);
    t.check(&format!("sftp faults: repo.json replaced without posix-rename, its new version not in place: the old one back ({:?})", cut.as_ref().err()), cut.is_err() && before.is_some() && srv.file(&config) == before && srv.files(&format!("{}/tmp", p)).is_empty());
    // ... and the way back failing too: the old one lies aside in tmp/, the new one is gone
    srv.fault(Fault::RenamePass);
    srv.fault(Fault::RenameFail);
    srv.fault(Fault::RenameFail);
    let cut = repo.set_immutable_days(9);
    let left = srv.files(&format!("{}/tmp", p));
    t.check(&format!("sftp faults: ... the way back failing too: repo.json missing, the old one aside ({:?}, {:?})", cut.as_ref().err(), left), cut.is_err() && srv.file(&config).is_none() && left.len() == 1 && left[0].contains("/tmp/repo.json.old.") && srv.file(&left[0]) == before);
    // a snapshot saved again, the same way: still listed and read from tmp/ meanwhile
    let snap_file = format!("{}/snapshots/f1.snap", p);
    let snap_before = srv.file(&snap_file);
    srv.fault(Fault::RenamePass);
    srv.fault(Fault::RenameFail);
    srv.fault(Fault::RenameFail);
    let again = repo.save_snapshot(&snap("f1", alloc::vec![dir_of(tid)], 0), signer);
    t.check(&format!("sftp faults: a snapshot saved again whose new version and way back fail: still listed and read ({:?})", again.as_ref().err()), again.is_err() && srv.file(&snap_file).is_none() && repo.snapshot_ids() == ["f1"] && repo.load_snapshot("f1").is_ok());
    drop(repo);
    srv.set_extensions(true, true);
    // two days later the next holder opens it with the old repo.json and puts both back
    for f in srv.files(&format!("{}/tmp", p)) {
        srv.age(&f, 2 * 86_400);
    }
    let back = Repo::open_in(ss(srv, p), Unlock::Master(&master));
    t.check(&format!("sftp faults: ... two days later the repository opens with the old one ({:?})", back.as_ref().err()), back.as_ref().is_ok_and(|r| r.immutable_days() == 0 && r.load_snapshot("f1").is_ok()));
    t.check("sftp faults: ... and its holder put both back in place (not swept for their age)", srv.file(&config) == before && srv.file(&snap_file) == snap_before && srv.files(&format!("{}/tmp", p)).is_empty());
    t.check("sftp faults: ... a change of the config goes through", back.as_ref().is_ok_and(|r| r.set_immutable_days(10).is_ok()) && srv.file(&config) != before);
    drop(back);
}

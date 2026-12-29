// casdavt -- cas::remote::DavStore against davsrv (part of the group cas): a repository's whole
// life (cast::store) with the server's lock (class 2) and with lock objects (class 1), the
// layout (tmp/ empty afterwards), the server's lock (kept out, renewed beyond its timeout,
// given up, lost when the server forgets it, renewed within a shorter time the server grants,
// lost when a renewal is granted for less, not held when the server does not say), lock objects
// on a class 1 server and not taken without Date, a MOVE or DELETE answered 503 while the lock
// was taken is not tried again; then faults under a repository: a PUT the server stored by half
// is refused and nothing is there, a replacement of repo.json whose new version does not get in
// place leaves the old one (moved back, or -- that failing too -- read from tmp/ and put back by
// the next holder, also two days later), a snapshot saved again the same, leftovers in tmp/
// older than a day are swept by the next holder, a PROPFIND that breaks while gc lists stops gc
// with nothing removed; then what some servers do (servers): lock-null resources, MKCOL refused
// with 403, a MOVE done whose answer is lost or answered 503, two old versions of repo.json
// aside in one second (the later one read), a new version that never got in place never read,
// a snapshot deleted with its old version aside.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};

use cas::remote::lock::LockTimes;
use cas::remote::{DavLock, DavStore};
use cas::store::{Kind, Store};
use cas::{CasError, Repo, Unlock};
use crypto::ed25519::Keypair;
use plat::sync::Mutex;
use netfs::Retry;

use crate::cast::{content, dir_of, file, opts, put, snap, store, Rng};
use crate::davsrv::{DavSrv, Fault, PASSWORD};
use crate::netfsdavt::{dav, quick};
use crate::T;

fn ds(srv: &DavSrv, prefix: &str) -> DavStore {
    DavStore::new(dav(srv, PASSWORD, quick()), prefix)
}

pub fn run(t: &mut T) {
    let Some(srv) = DavSrv::start() else {
        t.check("dav: the test server starts", false);
        return;
    };
    store(t, "dav", &|| Box::new(ds(&srv, "repos/one")));
    srv.set_class2(false);
    store(t, "dav, lock objects", &|| Box::new(ds(&srv, "repos/two")));
    srv.set_class2(true);
    layout(t, &srv);
    locks(t, &srv);
    faults(t, &srv);
    servers(t, &srv);
}

// what some servers do: lock-null resources (Apache mod_dav_fs), MKCOL refused with 403 on a
// folder that is there, a MOVE carried out whose answer is lost or answered 503, two leftovers
// of repo.json in the same second
fn servers(t: &mut T, srv: &DavSrv) {
    // a LOCK on a missing name makes a lock-null resource, which PROPFIND lists without size
    // or time: the store makes LOCK a file first, so its listings go on while it holds the lock
    srv.set_locknull(true);
    let p = "repos/locknull";
    let a = ds(srv, p);
    let g = a.lock();
    let l = a.list(Kind::Config);
    t.check(&format!("dav servers: lock-null resources: listings go on while the lock is held ({:?})", l.as_ref().err()), g.is_ok() && srv.locked(&format!("{}/LOCK", p)) && l.is_ok() && a.list(Kind::Snapshot).is_ok());
    t.check("dav servers: ... and writes too", a.put(Kind::Snapshot, "n1", b"1").is_ok() && a.list(Kind::Snapshot).is_ok_and(|l| l.len() == 1));
    drop(g);
    srv.set_locknull(false);
    // folders that are there but refuse MKCOL with 403 (a share whose parent is read-only)
    let p = "repos/denied/deep/er";
    let _ = ds(srv, p).put(Kind::Snapshot, "d0", b"0");
    srv.set_mkcol_denied(true);
    let r = ds(srv, p).put(Kind::Snapshot, "d1", b"1");
    srv.set_mkcol_denied(false);
    t.check(&format!("dav servers: MKCOL refused with 403 on folders that are there: the put goes on ({:?})", r.as_ref().err()), r.is_ok() && srv.file(&format!("{}/snapshots/d1.snap", p)).is_some());
    // ... on a server that redirects a folder without its '/' too: the folder is asked for with it
    srv.set_mkcol_denied(true);
    srv.set_redirect_dirs(true);
    let r = ds(srv, p).put(Kind::Snapshot, "d2", b"2");
    srv.set_redirect_dirs(false);
    srv.set_mkcol_denied(false);
    t.check(&format!("dav servers: ... also where a folder without its '/' is redirected (asked for with it) ({:?})", r.as_ref().err()), r.is_ok() && srv.file(&format!("{}/snapshots/d2.snap", p)).is_some());
    // a MOVE the server carried out whose answer was lost: the put is done (not tried again into
    // a NotFound); a MOVE answered 503 with its source still there: tried again by the store
    let p = "repos/moves";
    let a = ds(srv, p);
    srv.fault(Fault::MoveDone);
    let r = a.put(Kind::Snapshot, "m1", b"done");
    t.check(&format!("dav servers: a MOVE done whose answer is lost: the put is done ({:?})", r.as_ref().err()), r.is_ok() && srv.file(&format!("{}/snapshots/m1.snap", p)).as_deref() == Some(&b"done"[..]) && srv.files(&format!("{}/tmp", p)).is_empty());
    srv.fault(Fault::MoveBusy);
    let r = a.put(Kind::Snapshot, "m2", b"busy");
    t.check(&format!("dav servers: a MOVE answered 503: tried again by the store ({:?})", r.as_ref().err()), r.is_ok() && srv.faults_used() && srv.file(&format!("{}/snapshots/m2.snap", p)).as_deref() == Some(&b"busy"[..]) && srv.files(&format!("{}/tmp", p)).is_empty());
    // two old versions of repo.json aside in tmp/ within the same second of the server's clock
    // (left by hosts before this rule removed older ones first): the later one is read, by the
    // time its name carries (16 hex digits) before the random part
    let none = DavStore::new(dav(srv, PASSWORD, Retry::NONE), p);
    let config = format!("{}/repo.json", p);
    srv.remove(&config);
    let earlier = format!("{}/tmp/repo.json.old.18eea8f600000001aaaaaaaa", p);
    let later = format!("{}/tmp/repo.json.old.18eea8f600000002bbbbbbbb", p);
    srv.set_file(&later, b"later");
    srv.set_file(&earlier, b"earlier");
    srv.set_mtime(&earlier, 1_800_000_000);
    srv.set_mtime(&later, 1_800_000_000);
    let got = none.get(Kind::Config, "repo");
    let text = got.as_ref().ok().and_then(|b| b.as_ref()).map(|b| String::from_utf8_lossy(b).into_owned());
    t.check(&format!("dav servers: two old versions of repo.json aside in one second: the later one read ({:?})", text), text.as_deref() == Some("later"));
    srv.remove(&earlier);
    srv.remove(&later);
    // a new version that never got in place (a crash before its MOVE) is never read, also with
    // repo.json missing -- it was stored as far as anybody was told
    srv.set_file(&format!("{}/tmp/repo.json.ffffffffffffffff00000000", p), b"never published");
    t.check("dav servers: a new version of repo.json that never got in place is not read", none.get(Kind::Config, "repo").is_ok_and(|c| c.is_none()));
    srv.remove(&format!("{}/tmp/repo.json.ffffffffffffffff00000000", p));
    // a snapshot whose old version lies aside (its object missing): listed and read from there,
    // and deleted with it
    let z = format!("{}/tmp/z.snap.old.0000000000000001aaaaaaaa", p);
    srv.set_file(&z, b"zz");
    t.check("dav servers: a snapshot aside: listed and read", none.list(Kind::Snapshot).is_ok_and(|l| l.iter().any(|(n, size)| n == "z" && *size == 2)) && none.get(Kind::Snapshot, "z").ok().flatten().as_deref() == Some(&b"zz"[..]));
    t.check("dav servers: ... and read in a range as get reads it", none.get_range(Kind::Snapshot, "z", 1, 5).as_deref() == Ok(&b"z"[..]));
    t.check("dav servers: ... deleted with its old version (it would come back)", none.delete(Kind::Snapshot, "z").is_ok() && srv.file(&z).is_none() && none.list(Kind::Snapshot).is_ok_and(|l| !l.iter().any(|(n, _)| n == "z")));
    // a delete cut off on the way leaves what was read before: the old versions aside go first
    let y = format!("{}/snapshots/y.snap", p);
    let y_old = format!("{}/tmp/y.snap.old.0000000000000001aaaaaaaa", p);
    srv.set_file(&y, b"v2");
    srv.set_file(&y_old, b"v1");
    srv.sticky(Fault::DeleteFailTmp);
    let r = none.delete(Kind::Snapshot, "y");
    srv.clear();
    t.check(&format!("dav servers: a delete whose removal of the old version fails: what is read stays the newest ({:?})", r.as_ref().err()), r.is_err() && none.get(Kind::Snapshot, "y").ok().flatten().as_deref() == Some(&b"v2"[..]));
    t.check("dav servers: ... and goes through when tried again", none.delete(Kind::Snapshot, "y").is_ok() && srv.file(&y).is_none() && srv.file(&y_old).is_none());
    // a removal of the old version only accepted (202), the file still there: not taken for done,
    // so the snapshot itself stays
    srv.set_file(&y, b"v2");
    srv.set_file(&y_old, b"v1");
    srv.fault(Fault::DeleteAccepted);
    let r = none.delete(Kind::Snapshot, "y");
    t.check(&format!("dav servers: the old version's removal only accepted (202): the snapshot stays ({:?})", r.as_ref().err()), r.is_err() && srv.file(&y).is_some());
    let _ = none.delete(Kind::Snapshot, "y");
    // older versions aside go before the one in place is moved aside: one of them sorting newest
    // (a host whose clock is behind) is never read after the replacement fails
    let w = format!("{}/snapshots/w.snap", p);
    let w_old = format!("{}/tmp/w.snap.old.ffffffffffffffff00000000", p);
    srv.set_file(&w, b"v2");
    srv.set_file(&w_old, b"v1");
    srv.set_mtime(&w_old, srv.now() + 100);
    srv.fault(Fault::MovePass);
    srv.fault(Fault::MoveFail);
    srv.fault(Fault::MoveFail);
    let r = none.put(Kind::Snapshot, "w", b"v3");
    t.check(&format!("dav servers: a replacement that fails after an older version aside was left: the version in place before is read ({:?})", r.as_ref().err()), r.is_err() && none.get(Kind::Snapshot, "w").ok().flatten().as_deref() == Some(&b"v2"[..]) && srv.file(&w_old).is_none());
    let _ = none.delete(Kind::Snapshot, "w");
    // ... and where the older one cannot go, nothing is moved
    srv.set_file(&w, b"v2");
    srv.set_file(&w_old, b"v1");
    srv.sticky(Fault::DeleteFailTmp);
    let r = none.put(Kind::Snapshot, "w", b"v3");
    srv.clear();
    t.check(&format!("dav servers: ... an older version aside that cannot be removed: the replacement stops before it moves anything ({:?})", r.as_ref().err()), r.is_err() && srv.file(&w).as_deref() == Some(&b"v2"[..]));
    let _ = none.delete(Kind::Snapshot, "w");
    // the place of a create that crashed after init (empty folders, a stale lock object, LOCK):
    // no repository, a create goes on; anything in index/ is one
    let pc = "repos/crashedcreate";
    for d in ["data", "index", "snapshots", "tmp"] {
        srv.set_file(&format!("{}/{}/x", pc, d), b"");
        srv.remove(&format!("{}/{}/x", pc, d));
    }
    srv.set_file(&format!("{}/LOCK", pc), b"");
    let stale = format!("{}/locks/{:08x}{}.lock", pc, 1800, "cd".repeat(16));
    srv.set_file(&stale, b"{}");
    srv.age(&stale, 1900);
    let signer = Keypair::from_seed(&[3u8; 32]);
    let made = Repo::create_in(ds(srv, pc), &opts([1u8; 32], None, &signer));
    t.check(&format!("dav servers: create over what a crashed create left ({:?})", made.as_ref().err()), made.is_ok());
    drop(made);
    let pn = "repos/notempty";
    srv.set_file(&format!("{}/index/x.idx", pn), b"x");
    t.check("dav servers: ... a place with something in index/: NotEmpty", matches!(Repo::create_in(ds(srv, pn), &opts([1u8; 32], None, &signer)), Err(CasError::NotEmpty)));
    // a file in tmp/ or locks/ the store does not make there is somebody's: NotEmpty, the file
    // left (the lock's tidying would else take a tmp/ file two days old for a leftover)
    let pt = "repos/strangetmp";
    let report = format!("{}/tmp/report.pdf", pt);
    srv.set_file(&report, b"r");
    srv.age(&report, 2 * 86_400);
    let r = Repo::create_in(ds(srv, pt), &opts([1u8; 32], None, &signer));
    t.check(&format!("dav servers: ... a place with a file of its own in tmp/: NotEmpty, the file kept ({:?})", r.as_ref().err()), matches!(r, Err(CasError::NotEmpty)) && srv.file(&report).is_some() && srv.file(&format!("{}/repo.json", pt)).is_none());
    drop(r);
    let pl = "repos/strangelocks";
    srv.set_file(&format!("{}/locks/notes.txt", pl), b"n");
    t.check("dav servers: ... a file of its own in locks/: NotEmpty", matches!(Repo::create_in(ds(srv, pl), &opts([1u8; 32], None, &signer)), Err(CasError::NotEmpty)));
    // (a probe of the clock is SftpStore's, not this store's)
    srv.set_file("repos/strangeclock/tmp/clock.0000000000000001aaaaaaaa", b"");
    t.check("dav servers: ... a probe of SFTP's clock in tmp/ (not this store's): NotEmpty", matches!(Repo::create_in(ds(srv, "repos/strangeclock"), &opts([1u8; 32], None, &signer)), Err(CasError::NotEmpty)));
    let pa = "repos/strangeaside";
    srv.set_file(&format!("{}/tmp/{}.pack.old.0000000000000001aaaaaaaa", pa, "ab".repeat(32)), b"x");
    t.check("dav servers: ... an old version of a pack in tmp/ (the store sets none aside): NotEmpty", matches!(Repo::create_in(ds(srv, pa), &opts([1u8; 32], None, &signer)), Err(CasError::NotEmpty)));
    let pu = "repos/crashedupload";
    srv.set_file(&format!("{}/tmp/repo.json.0000000000000001aaaaaaaa", pu), b"x");
    srv.set_file(&format!("{}/tmp/{}.pack.0000000000000002bbbbbbbb", pu, "ab".repeat(32)), b"x");
    let r = Repo::create_in(ds(srv, pu), &opts([1u8; 32], None, &signer));
    t.check(&format!("dav servers: ... uploads a crashed create left in tmp/ (repo.json, a pack) are no repository ({:?})", r.as_ref().err()), r.is_ok());
    drop(r);
    // a writer that finishes a replacement just between a reader's two looks (the place empty,
    // then tmp/ with nothing aside any more): the reader looks at the place again
    let x = format!("{}/snapshots/x.snap", p);
    let x_old = format!("{}/tmp/x.snap.old.0000000000000001aaaaaaaa", p);
    let x_new = format!("{}/tmp/x.snap.0000000000000002bbbbbbbb", p);
    for (what, read) in [("get", true), ("list", false)] {
        srv.remove(&x);
        srv.set_file(&x_old, b"old");
        srv.set_file(&x_new, b"new");
        srv.on_tmp_list(&x_new, &x, &x_old);
        let found = if read { none.get(Kind::Snapshot, "x").ok().flatten().as_deref() == Some(&b"new"[..]) } else { none.list(Kind::Snapshot).is_ok_and(|l| l.iter().any(|(n, _)| n == "x")) };
        t.check(&format!("dav servers: a replacement that finishes between the reader's looks: {} still finds it", what), found && srv.file(&x).is_some() && srv.file(&x_old).is_none());
    }
    srv.remove(&x);
    // a server that redirects a folder without its '/': stat of "dir/" asks with it
    srv.set_redirect_dirs(true);
    let d = dav(srv, PASSWORD, quick());
    let st = d.stat(&format!("{}/snapshots/", p));
    srv.set_redirect_dirs(false);
    t.check(&format!("dav servers: stat of a folder with its '/' on a server that redirects without it ({:?})", st), st.is_ok_and(|e| e.is_some_and(|e| e.dir)));
}

fn layout(t: &mut T, srv: &DavSrv) {
    let files = srv.files("repos/one");
    t.check(&format!("dav layout: the files of a folder ({})", files.len()), files.iter().any(|f| f == "repos/one/repo.json") && files.iter().any(|f| f.starts_with("repos/one/snapshots/")) && files.iter().any(|f| f.starts_with("repos/one/index/")));
    let packs: Vec<&String> = files.iter().filter(|f| f.starts_with("repos/one/data/")).collect();
    t.check(&format!("dav layout: packs below their first two characters ({})", packs.len()), !packs.is_empty() && packs.iter().all(|f| f.len() > 23 && f[15..17] == f[18..20] && f.ends_with(".pack")));
    t.check("dav layout: nothing left in tmp/", !files.iter().any(|f| f.starts_with("repos/one/tmp/")));
    t.check("dav layout: the server's lock on LOCK, given up", files.iter().any(|f| f == "repos/one/LOCK") && !srv.locked("repos/one/LOCK"));
    t.check("dav layout: the class 1 repository has no LOCK, its lock objects are gone", !srv.files("repos/two").iter().any(|f| f.ends_with("/LOCK") || f.contains("/locks/")));
}

fn short() -> LockTimes {
    LockTimes { stale_s: 2, refresh_ms: 100, check_ms: 1000, lost_ms: 1500 }
}

fn locks(t: &mut T, srv: &DavSrv) {
    let p = "repos/lock";
    let a = ds(srv, p).with_lock_times(short());
    let g = a.lock();
    t.check("dav lock: the server's lock taken", g.is_ok() && srv.locked(&format!("{}/LOCK", p)));
    t.check("dav lock: a second holder is kept out", matches!(ds(srv, p).lock(), Err(CasError::InUse)));
    // the server's timeout is 2 s; the thread renews it every 100 ms
    srv.set_clock(0);
    plat::sleep_ms(2500);
    t.check("dav lock: renewed beyond its timeout", srv.locked(&format!("{}/LOCK", p)) && a.put(Kind::Snapshot, "w1", b"1").is_ok());
    drop(g);
    t.check("dav lock: given up", !srv.locked(&format!("{}/LOCK", p)) && ds(srv, p).lock().is_ok());
    // a server that grants 2 s although 30 minutes were asked (nginx's dav-ext keeps its own
    // timeout): the holder renews within the 2 s, not every 5 minutes, and nobody else gets in
    srv.set_grant(Some(2));
    let a = ds(srv, p).with_lock_times(LockTimes::default());
    let g = a.lock();
    plat::sleep_ms(3500);
    let second = ds(srv, p).lock();
    t.check(&format!("dav lock: granted 2 s for 30 minutes asked: renewed within it, a second holder kept out after 3.5 s ({:?})", second.as_ref().err()), g.is_ok() && matches!(second, Err(CasError::InUse)));
    t.check("dav lock: ... and the holder still writes", a.put(Kind::Snapshot, "g1", b"1").is_ok());
    drop(second);
    drop(g);
    // a renewal granted for less than the lock counts on: given up before the server lets it go
    srv.set_grant(None);
    let a = ds(srv, p).with_lock_times(short());
    let g = a.lock();
    srv.set_grant(Some(1));
    plat::sleep_ms(400);
    t.check("dav lock: a renewal granted for less than lost_ms: lost, the next write is InUse", g.is_ok() && matches!(a.put(Kind::Snapshot, "g2", b"2"), Err(CasError::InUse)));
    drop(g);
    srv.set_grant(None);
    // unsafe times are refused for the server's lock too, and the lock taken is given up
    let g = ds(srv, p).with_lock_times(LockTimes { stale_s: 2, refresh_ms: 100, check_ms: 60_000, lost_ms: 1500 }).lock();
    t.check(&format!("dav lock: unsafe times: the server's lock refused and given up ({:?})", g.as_ref().err()), matches!(g, Err(CasError::Io(_))) && !srv.locked(&format!("{}/LOCK", p)));
    drop(g);
    // a server whose LOCK answer does not say for how long: no server lock (it might run out)
    srv.set_discovery(false);
    let g = ds(srv, p).lock();
    srv.set_discovery(true);
    t.check(&format!("dav lock: a LOCK answer that does not say for how long: not held ({:?})", g.as_ref().err()), matches!(g, Err(CasError::Io(_))) && !srv.locked(&format!("{}/LOCK", p)));
    drop(g);
    // the server forgets it (a restart without its lock database): lost, every write InUse
    let a = ds(srv, p).with_lock_times(short());
    let g = a.lock();
    srv.forget_locks();
    plat::sleep_ms(400);
    t.check("dav lock: forgotten by the server: the next write is InUse", g.is_ok() && matches!(a.put(Kind::Snapshot, "w2", b"2"), Err(CasError::InUse)) && srv.file(&format!("{}/snapshots/w2.snap", p)).is_none());
    drop(g);
    // forced lock objects on a server with class 2, and a server with class 1
    let a = ds(srv, p).with_lock(DavLock::Objects);
    let g = a.lock();
    let objs = srv.files(&format!("{}/locks", p));
    t.check(&format!("dav lock: lock objects when asked for ({})", objs.len()), g.is_ok() && objs.len() == 1 && !srv.locked(&format!("{}/LOCK", p)));
    t.check("dav lock: ... keep another holder of them out", matches!(ds(srv, p).with_lock(DavLock::Objects).lock(), Err(CasError::InUse)));
    drop(g);
    t.check("dav lock: ... and go when dropped", srv.files(&format!("{}/locks", p)).is_empty());
    srv.set_class2(false);
    let g = ds(srv, p).lock();
    t.check("dav lock: a class 1 server: lock objects", g.is_ok() && srv.files(&format!("{}/locks", p)).len() == 1 && matches!(ds(srv, p).lock(), Err(CasError::InUse)));
    drop(g);
    srv.set_class2(true);
    // answers without Date: lock objects cannot be aged by the server's clock -- a server two
    // hours behind, whose fresh lock object the local clock would take for stale
    let other = format!("{}/locks/00aa11bb.lock", p);
    srv.set_clock(-7200);
    srv.set_file(&other, b"{}");
    srv.set_date(false);
    let g = ds(srv, p).with_lock(DavLock::Objects).lock();
    srv.set_date(true);
    t.check(&format!("dav lock: answers without the server's time (Date): no lock by objects ({:?})", g.as_ref().err()), matches!(g, Err(CasError::Io(_))));
    t.check("dav lock: ... and the other holder's lock object left alone", srv.file(&other).is_some() && srv.files(&format!("{}/locks", p)).len() == 1);
    drop(g);
    srv.remove(&other);
    srv.set_clock(0);
    t.check("dav lock: with Date again, lock objects are taken", ds(srv, p).with_lock(DavLock::Objects).lock().is_ok());
    // a MOVE or a DELETE tried again after a 503 asks the lock first: somebody took it meanwhile
    // (its objects gone), so nothing more is written or removed
    let every = LockTimes { stale_s: 1800, refresh_ms: 600_000, check_ms: 0, lost_ms: 900_000 };
    let a = ds(srv, p).with_lock(DavLock::Objects).with_lock_times(every);
    let g = a.lock();
    srv.fault(Fault::MoveLost);
    let r = a.put(Kind::Snapshot, "l1", b"1");
    t.check(&format!("dav lock: a MOVE answered 503 while the lock was taken: not tried again, InUse, its file left in tmp/ for the next holder ({:?})", r.as_ref().err()), g.is_ok() && matches!(r, Err(CasError::InUse)) && srv.faults_used() && srv.file(&format!("{}/snapshots/l1.snap", p)).is_none() && srv.files(&format!("{}/tmp", p)).len() == 1);
    for f in srv.files(&format!("{}/tmp", p)) {
        srv.remove(&f);
    }
    drop(g);
    let l2 = format!("{}/snapshots/l2.snap", p);
    srv.set_file(&l2, b"2");
    let a = ds(srv, p).with_lock(DavLock::Objects).with_lock_times(every);
    let g = a.lock();
    srv.fault(Fault::DeleteLost);
    let r = a.delete(Kind::Snapshot, "l2");
    t.check(&format!("dav lock: a DELETE answered 503 while the lock was taken: not tried again, InUse ({:?})", r.as_ref().err()), g.is_ok() && matches!(r, Err(CasError::InUse)) && srv.faults_used() && srv.file(&l2).is_some());
    drop(g);
    srv.remove(&l2);
    for f in srv.files(&format!("{}/locks", p)) {
        srv.remove(&f);
    }
    // a replacement whose lock is lost before its new version goes in place: the old one stays
    // aside (a holder that lost the lock moves nothing back -- the next one may want the free
    // name); the next holder puts it back
    let r1 = format!("{}/snapshots/r1.snap", p);
    let a = ds(srv, p).with_lock(DavLock::Objects).with_lock_times(every);
    let g = a.lock();
    let first = a.put(Kind::Snapshot, "r1", b"old");
    srv.fault(Fault::MovePass);
    srv.fault(Fault::MoveLost);
    let r = a.put(Kind::Snapshot, "r1", b"new");
    let aside: Vec<String> = srv.files(&format!("{}/tmp", p)).into_iter().filter(|f| f.contains(".old.")).collect();
    t.check(&format!("dav lock: the lock lost between the two MOVEs of a replacement: InUse, the old one left aside, not moved back ({:?}, {:?})", r.as_ref().err(), aside), g.is_ok() && first.is_ok() && matches!(r, Err(CasError::InUse)) && srv.file(&r1).is_none() && aside.len() == 1 && srv.file(&aside[0]).as_deref() == Some(&b"old"[..]));
    drop(g);
    let g = ds(srv, p).with_lock(DavLock::Objects).lock();
    t.check("dav lock: ... the next holder puts it back", g.is_ok() && srv.file(&r1).as_deref() == Some(&b"old"[..]) && !srv.files(&format!("{}/tmp", p)).iter().any(|f| f.contains(".old.")));
    drop(g);
    for f in srv.files(&format!("{}/tmp", p)) {
        srv.remove(&f);
    }
    // the lock lost while the holder tidies tmp/ (a DELETE answered 503 while somebody took it):
    // it stops and leaves the rest to the next holder
    for n in ["aa", "bb"] {
        let f = format!("{}/tmp/{}.pack.0000000000000001aaaaaaaa", p, n.repeat(32));
        srv.set_file(&f, b"x");
        srv.age(&f, 2 * 86_400);
    }
    srv.fault(Fault::DeleteLost);
    let g = ds(srv, p).with_lock(DavLock::Objects).with_lock_times(every).lock();
    let left = srv.files(&format!("{}/tmp", p));
    t.check(&format!("dav lock: tidying tmp/ stops once the lock is lost, and the lock is not handed out ({:?}, {:?})", g.as_ref().err(), left), matches!(g, Err(CasError::InUse)) && srv.faults_used() && left.len() == 2);
    drop(g);
    let g = ds(srv, p).with_lock(DavLock::Objects).lock();
    t.check("dav lock: ... the next holder tidies them", g.is_ok() && srv.files(&format!("{}/tmp", p)).is_empty());
    drop(g);
    // a removal asks the lock first, also its first try: lost while tmp/ is listed (somebody took
    // it), a delete removes nothing -- neither the old version aside nor the snapshot
    let v = format!("{}/snapshots/v.snap", p);
    let v_old = format!("{}/tmp/v.snap.old.0000000000000001aaaaaaaa", p);
    let a = ds(srv, p).with_lock(DavLock::Objects).with_lock_times(every);
    let g = a.lock();
    // (set after the lock is taken: the holder's tidying would remove the old one at once)
    srv.set_file(&v, b"v2");
    srv.set_file(&v_old, b"v1");
    srv.lose_on_tmp_list();
    let r = a.delete(Kind::Snapshot, "v");
    t.check(&format!("dav lock: the lock lost while a delete lists tmp/: nothing removed ({:?})", r.as_ref().err()), g.is_ok() && matches!(r, Err(CasError::InUse)) && srv.file(&v).is_some() && srv.file(&v_old).is_some());
    drop(g);
    // the upload to tmp/ goes, and is tried again, only under the write's lock: a PUT answered
    // 503 while somebody took the lock is not sent again
    let a = ds(srv, p).with_lock(DavLock::Objects).with_lock_times(every);
    let g = a.lock();
    srv.fault(Fault::PutLost);
    let r = a.put(Kind::Snapshot, "u1", b"1");
    t.check(&format!("dav lock: the upload to tmp/ answered 503 while the lock was taken: not sent again ({:?})", r.as_ref().err()), g.is_ok() && matches!(r, Err(CasError::InUse)) && srv.faults_used() && srv.files(&format!("{}/tmp", p)).is_empty());
    drop(g);
    for f in srv.files(&format!("{}/locks", p)) {
        srv.remove(&f);
    }
    // two replacements of one snapshot through the same store never interleave: the second waits
    // until the first is done (a MOVE of the first paused: the second does not finish meanwhile)
    let a = Arc::new(ds(srv, p).with_lock(DavLock::Objects));
    let g = a.lock();
    let _ = a.put(Kind::Snapshot, "q", b"v1");
    let second_done = Arc::new(AtomicBool::new(false));
    let (a2, done2) = (a.clone(), second_done.clone());
    let during = Arc::new(AtomicBool::new(false));
    let during2 = during.clone();
    let worker: Arc<Mutex<Option<plat::Thread>>> = Arc::new(Mutex::new(None));
    let w2 = worker.clone();
    srv.set_hook(Box::new(move || {
        let (a3, done3) = (a2.clone(), done2.clone());
        *w2.lock() = plat::thread_spawn(256 * 1024, Box::new(move || {
            let _ = a3.put(Kind::Snapshot, "q", b"v3");
            done3.store(true, Ordering::SeqCst);
        }));
        plat::sleep_ms(400);
        during2.store(done2.load(Ordering::SeqCst), Ordering::SeqCst);
    }));
    srv.fault(Fault::MoveHook);
    let first = a.put(Kind::Snapshot, "q", b"v2");
    if let Some(th) = worker.lock().take() {
        th.join();
    }
    let last = a.get(Kind::Snapshot, "q").ok().flatten();
    t.check(&format!("dav lock: two replacements of one snapshot: the second waits for the first ({:?}, {:?})", first.as_ref().err(), last.as_ref().map(|b| String::from_utf8_lossy(b).into_owned())), g.is_ok() && first.is_ok() && !during.load(Ordering::SeqCst) && second_done.load(Ordering::SeqCst) && last.as_deref() == Some(&b"v3"[..]));
    drop(g);
    // a renewal of the server's lock answered 503 is tried again only within lost_ms: one more
    // LOCK after it might keep the server's lock for another timeout
    let pr = "repos/lockbusy";
    // (the second comes some 1100 ms after the last granted one, the third would come after 2100: between them
    // lies lost_ms, far enough from both for a slow computer)
    let times = LockTimes { stale_s: 4, lost_ms: 1900, ..short() };
    let slow = DavStore::new(dav(srv, PASSWORD, Retry { attempts: 3, first_ms: 1000, max_ms: 1000 }), pr).with_lock(DavLock::Server).with_lock_times(times);
    let g = slow.lock();
    let before = srv.lock_renewals();
    srv.sticky(Fault::LockBusy);
    plat::sleep_ms(3500);
    srv.clear();
    let renewals = srv.lock_renewals() - before;
    t.check(&format!("dav lock: a renewal answered 503 is not tried again after lost_ms ({} renewals asked)", renewals), g.is_ok() && renewals == 2);
    drop(g);
    // unsafe times are refused before the server's lock is asked for or anything is written
    let pb = "repos/badtimes";
    let requests = srv.requests();
    let g = ds(srv, pb).with_lock(DavLock::Server).with_lock_times(LockTimes { stale_s: 86_401, refresh_ms: 1000, check_ms: 1000, lost_ms: 60_000 }).lock();
    t.check(&format!("dav lock: stale_s over a day: refused before LOCK or any request ({:?})", g.as_ref().err()), matches!(g, Err(CasError::Io(_))) && srv.files(pb).is_empty() && !srv.locked(&format!("{}/LOCK", pb)) && srv.requests() == requests);
    drop(g);
    for f in srv.files(&format!("{}/tmp", p)).into_iter().chain(srv.files(&format!("{}/locks", p))).chain([v.clone()]) {
        srv.remove(&f);
    }
}

fn faults(t: &mut T, srv: &DavSrv) {
    let p = "repos/faults";
    let signer = Keypair::from_seed(&[3u8; 32]);
    let master = [1u8; 32];
    srv.set_file(&format!("{}/stray", p), b"x");
    t.check("dav faults: create where something lies: NotEmpty", matches!(Repo::create_in(ds(srv, p), &opts(master, None, &signer)), Err(CasError::NotEmpty)));
    srv.remove(&format!("{}/stray", p));
    let Ok(repo) = Repo::create_in(ds(srv, p), &opts(master, None, &signer)) else {
        t.check("dav faults: create", false);
        return;
    };
    let mut r = Rng(41);
    let data = r.bytes(500_000);
    let mut w = repo.writer();
    let ids = put(&mut w, &data);
    let tid = w.put_tree(&cas::Tree { nodes: alloc::vec![file("f.bin", &ids, data.len())] }).unwrap_or([0; 32]);
    let _ = w.finish();
    t.check("dav faults: a backup", repo.save_snapshot(&snap("f1", alloc::vec![dir_of(tid)], 0), &signer).is_ok() && content(&repo, &ids) == data);
    // a PUT the server stored by half: refused, nothing there, nothing left in tmp/
    srv.fault(Fault::PutShort);
    let r2 = repo.save_snapshot(&snap("f2", alloc::vec![dir_of(tid)], 0), &signer);
    t.check(&format!("dav faults: a PUT stored by half is refused ({:?})", r2), matches!(r2, Err(CasError::Io(_))) && repo.snapshot_ids() == ["f1"]);
    t.check("dav faults: ... and its temporary file removed", srv.files(&format!("{}/tmp", p)).is_empty());
    drop(repo);
    // a replacement of repo.json whose new version does not get in place: the old one is moved
    // back, the put fails, nothing is left in tmp/
    let none = DavStore::new(dav(srv, PASSWORD, Retry::NONE), p);
    let Ok(repo) = Repo::open_in(none, Unlock::Master(&master)) else {
        t.check("dav faults: reopen", false);
        return;
    };
    let config = format!("{}/repo.json", p);
    let before = srv.file(&config);
    srv.fault(Fault::MovePass);
    srv.fault(Fault::MoveFail);
    let cut = repo.set_immutable_days(7);
    t.check(&format!("dav faults: repo.json replaced, its new version not in place: the old one back ({:?})", cut.as_ref().err()), cut.is_err() && before.is_some() && srv.file(&config) == before && srv.files(&format!("{}/tmp", p)).is_empty());
    // ... and the way back failing too: the old one lies aside in tmp/, the new one is gone
    srv.fault(Fault::MovePass);
    srv.fault(Fault::MoveFail);
    srv.fault(Fault::MoveFail);
    let cut = repo.set_immutable_days(7);
    let left = srv.files(&format!("{}/tmp", p));
    t.check(&format!("dav faults: ... the way back failing too: repo.json missing, the old one aside ({:?}, {:?})", cut.as_ref().err(), left), cut.is_err() && srv.file(&config).is_none() && left.len() == 1 && left[0].contains("/tmp/repo.json.old.") && srv.file(&left[0]) == before);
    // a snapshot saved again, the same way: still listed and read from tmp/ meanwhile
    let snap_file = format!("{}/snapshots/f1.snap", p);
    let snap_before = srv.file(&snap_file);
    srv.fault(Fault::MovePass);
    srv.fault(Fault::MoveFail);
    srv.fault(Fault::MoveFail);
    let again = repo.save_snapshot(&snap("f1", alloc::vec![dir_of(tid)], 0), &signer);
    t.check(&format!("dav faults: a snapshot saved again whose new version and way back fail: still listed and read ({:?})", again.as_ref().err()), again.is_err() && srv.file(&snap_file).is_none() && repo.snapshot_ids() == ["f1"] && repo.load_snapshot("f1").is_ok());
    drop(repo);
    // two days later the next holder opens it with the old repo.json and puts both back
    for f in srv.files(&format!("{}/tmp", p)) {
        srv.age(&f, 2 * 86_400);
    }
    let back = Repo::open_in(ds(srv, p), Unlock::Master(&master));
    t.check(&format!("dav faults: ... two days later the repository opens with the old one ({:?})", back.as_ref().err()), back.as_ref().is_ok_and(|r| r.immutable_days() == 0 && r.load_snapshot("f1").is_ok()));
    t.check("dav faults: ... and its holder put both back in place (not swept for their age)", srv.file(&config) == before && srv.file(&snap_file) == snap_before && srv.files(&format!("{}/tmp", p)).is_empty());
    t.check("dav faults: ... a change of the config goes through", back.as_ref().is_ok_and(|r| r.set_immutable_days(8).is_ok()) && srv.file(&config) != before);
    drop(back);
    // leftovers older than a day are swept by the next holder, old versions aside of objects
    // that are there at once
    // that are there at once; a file of tmp/ the store does not make is left, however old
    let old = format!("{}/tmp/{}.pack.0000000000000001aaaaaaaa", p, "01".repeat(32));
    let young = format!("{}/tmp/{}.pack.0000000000000002bbbbbbbb", p, "02".repeat(32));
    let stranger = format!("{}/tmp/report.pdf", p);
    // (an object's file name with another suffix than the store's 24 hex digits: somebody's too)
    let copy = format!("{}/tmp/repo.json.bak", p);
    srv.set_file(&format!("{}/tmp/f1.snap.old.0000000000000001aaaaaaaa", p), b"old");
    srv.set_file(&old, b"old");
    srv.age(&old, 2 * 86_400);
    srv.set_file(&young, b"young");
    srv.set_file(&stranger, b"somebody's");
    srv.age(&stranger, 2 * 86_400);
    srv.set_file(&copy, b"a copy");
    srv.age(&copy, 2 * 86_400);
    let Ok(repo) = Repo::open_in(ds(srv, p), Unlock::Master(&master)) else {
        t.check("dav faults: reopen", false);
        return;
    };
    let left: Vec<String> = srv.files(&format!("{}/tmp", p));
    t.check(&format!("dav faults: leftovers in tmp/ older than a day swept, younger ones kept, old versions of objects in place removed ({:?})", left), left.len() == 3 && left.contains(&young) && repo.immutable_days() == 8);
    t.check("dav faults: ... files of tmp/ the store does not make left alone, also two days old (another name, an object's name with another suffix)", left.contains(&stranger) && left.contains(&copy));
    srv.remove(&stranger);
    srv.remove(&copy);
    // garbage, then a gc whose PROPFIND breaks: it stops, nothing goes
    let mut w = repo.writer();
    let _ = put(&mut w, &r.bytes(200_000));
    let _ = w.finish();
    let before = srv.files(p);
    // (the faults only where gc lists the snapshots: index/ and data/ answer whole)
    srv.set_fault_path(Some(&format!("{}/snapshots", p)));
    for (f, what) in [(Fault::CutXml, "cut short"), (Fault::NoSize, "without sizes"), (Fault::Deep, "too deep"), (Fault::NoSelf, "without the folder itself")] {
        srv.sticky(f);
        let g = repo.gc(&mut |_, _| true);
        srv.clear();
        t.check(&format!("dav faults: gc whose PROPFIND is {} stops and removes nothing", what), g.is_err() && srv.files(p) == before);
    }
    srv.set_fault_path(None);
    let g = repo.gc(&mut |_, _| true);
    t.check("dav faults: with the listings whole: gc takes the garbage only", g.is_ok_and(|g| g.packs_deleted > 0) && content(&repo, &ids) == data);
    t.check("dav faults: the check", repo.check(true, &mut |_, _| true).is_ok_and(|c| c.ok() && c.snapshots == 1));
}

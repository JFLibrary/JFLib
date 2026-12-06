// casdavt -- cas::remote::DavStore against davsrv (part of the group cas): a repository's whole
// life (cast::store) with the server's lock (class 2) and with lock objects (class 1), the
// layout (tmp/ empty afterwards), the server's lock (kept out, renewed beyond its timeout,
// given up, lost when the server forgets it, renewed within a shorter time the server grants,
// lost when a renewal is granted for less, not held when the server does not say), lock objects
// on a class 1 server and not taken without Date; then faults
// under a repository: a PUT the server stored by half is refused and nothing is there, a
// replacement of repo.json cut off inside its MOVE (the old one removed, the new one not yet in
// place) still opens with the new one from tmp/ and is not swept while repo.json is missing,
// leftovers in tmp/ older than a day are swept by the next holder, a PROPFIND that breaks while
// gc lists stops gc with nothing removed; then what some servers do (servers): lock-null
// resources, MKCOL refused with 403, a MOVE done whose answer is lost or answered 503, two
// leftovers of repo.json in one second.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use cas::remote::lock::LockTimes;
use cas::remote::{DavLock, DavStore};
use cas::store::{Kind, Store};
use cas::{CasError, Repo, Unlock};
use crypto::ed25519::Keypair;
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
    // two versions of repo.json left in tmp/ within the same second of the server's clock: the
    // later one is read back, never the older one (their names carry the time, rounds of 6)
    let none = DavStore::new(dav(srv, PASSWORD, Retry::NONE), p);
    let mut right = 0;
    for round in 0..6u8 {
        let _ = none.put(Kind::Config, "repo", b"base");
        srv.fault(Fault::MoveFail);
        let first = none.put(Kind::Config, "repo", &[b'a', round]);
        srv.fault(Fault::MoveCrash);
        let second = none.put(Kind::Config, "repo", &[b'b', round]);
        let got = none.get(Kind::Config, "repo");
        if first.is_err() && second.is_err() && got.ok().flatten().as_deref() == Some(&[b'b', round][..]) {
            right += 1;
        }
        for f in srv.files(&format!("{}/tmp", p)) {
            srv.remove(&f);
        }
    }
    t.check(&format!("dav servers: two leftovers of repo.json in one second: the later one read back ({} of 6 rounds)", right), right == 6);
}

fn layout(t: &mut T, srv: &DavSrv) {
    let files = srv.files("repos/one");
    t.check(&format!("dav layout: the files of a folder ({})", files.len()), files.iter().any(|f| f == "repos/one/repo.json") && files.iter().any(|f| f.starts_with("repos/one/snapshots/")) && files.iter().any(|f| f.starts_with("repos/one/index/")));
    t.check("dav layout: packs below their first two characters", files.iter().filter(|f| f.starts_with("repos/one/data/")).all(|f| f.len() > 23 && f[15..17] == f[18..20] && f.ends_with(".pack")));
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
    // a replacement of repo.json cut off inside its MOVE: the old one removed, the new one in tmp/
    let none = DavStore::new(dav(srv, PASSWORD, Retry::NONE), p);
    let Ok(repo) = Repo::open_in(none, Unlock::Master(&master)) else {
        t.check("dav faults: reopen", false);
        return;
    };
    srv.fault(Fault::MoveCrash);
    let cut = repo.set_immutable_days(7);
    let gone = srv.file(&format!("{}/repo.json", p)).is_none();
    let left = srv.files(&format!("{}/tmp", p));
    t.check(&format!("dav faults: repo.json replaced, cut off inside the MOVE ({:?}, gone {}, {} in tmp/)", cut.as_ref().err(), gone, left.len()), cut.is_err() && gone && left.len() == 1);
    drop(repo);
    let back = Repo::open_in(ds(srv, p), Unlock::Master(&master));
    t.check("dav faults: ... the repository opens with the new one from tmp/", back.as_ref().is_ok_and(|r| r.immutable_days() == 7 && r.load_snapshot("f1").is_ok()));
    t.check("dav faults: ... which the holder does not sweep while repo.json is missing", srv.files(&format!("{}/tmp", p)).len() == 1);
    t.check("dav faults: ... a change of the config writes repo.json again", back.as_ref().is_ok_and(|r| r.set_immutable_days(8).is_ok()) && srv.file(&format!("{}/repo.json", p)).is_some());
    drop(back);
    // leftovers older than a day are swept by the next holder
    for f in srv.files(&format!("{}/tmp", p)) {
        srv.age(&f, 2 * 86_400);
    }
    srv.set_file(&format!("{}/tmp/young.pack.0011", p), b"young");
    let Ok(repo) = Repo::open_in(ds(srv, p), Unlock::Master(&master)) else {
        t.check("dav faults: reopen", false);
        return;
    };
    let left: Vec<String> = srv.files(&format!("{}/tmp", p));
    t.check(&format!("dav faults: leftovers in tmp/ older than a day swept, younger ones kept ({:?})", left), left == [format!("{}/tmp/young.pack.0011", p)] && repo.immutable_days() == 8);
    // garbage, then a gc whose PROPFIND breaks: it stops, nothing goes
    let mut w = repo.writer();
    let _ = put(&mut w, &r.bytes(200_000));
    let _ = w.finish();
    let before = srv.files(p);
    for (f, what) in [(Fault::CutXml, "cut short"), (Fault::NoSize, "without sizes"), (Fault::Deep, "too deep")] {
        srv.sticky(f);
        let g = repo.gc(&mut |_, _| true);
        srv.clear();
        t.check(&format!("dav faults: gc whose PROPFIND is {} stops and removes nothing", what), g.is_err() && srv.files(p) == before);
    }
    let g = repo.gc(&mut |_, _| true);
    t.check("dav faults: with the listings whole: gc takes the garbage only", g.is_ok_and(|g| g.packs_deleted > 0) && content(&repo, &ids) == data);
    t.check("dav faults: the check", repo.check(true, &mut |_, _| true).is_ok_and(|c| c.ok() && c.snapshots == 1));
}

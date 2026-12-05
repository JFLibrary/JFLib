// cassftpt -- cas::remote::SftpStore against sftpsrv (part of the group cas): a repository's
// whole life (cast::store) on a server with posix-rename and fsync and on one without either,
// the layout (tmp/ empty, the lock objects gone), the lock by lock objects with the server's
// clock (a probe file's time; a server two hours behind the local clock), no lock from lock
// objects listed without their times, a lock object removed behind the holder's back; then faults under a repository: a backup through connections that
// close at a READ and a READDIR (new sessions), a file stored by half (refused, nothing there,
// its temporary file gone), a replacement of repo.json on a server without posix-rename cut off
// between the removal of the old one and the rename (the new one read from tmp/), leftovers of
// tmp/ swept, a listing that keeps breaking stops gc with nothing removed.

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

fn ss(srv: &SftpSrv, root: &str) -> Box<dyn Store> {
    match client(srv, quick()) {
        Some(c) => Box::new(SftpStore::new(c, root)),
        None => Box::new(cas::Folder::new("mem://cassftpt-no-session")),
    }
}

fn store_of(srv: &SftpSrv, root: &str, retry: Retry) -> Option<SftpStore> {
    client(srv, retry).map(|c| SftpStore::new(c, root))
}

pub fn run(t: &mut T) {
    let Some(srv) = SftpSrv::start() else {
        t.check("sftp: the test server starts", false);
        return;
    };
    store(t, "sftp", &|| ss(&srv, "repos/one"));
    srv.set_extensions(false, false);
    store(t, "sftp, plain rename", &|| ss(&srv, "repos/two"));
    srv.set_extensions(true, true);
    layout(t, &srv);
    locks(t, &srv);
    faults(t, &srv);
}

fn layout(t: &mut T, srv: &SftpSrv) {
    let files = srv.files("repos/one");
    t.check(&format!("sftp layout: the files of a folder ({})", files.len()), files.iter().any(|f| f == "repos/one/repo.json") && files.iter().any(|f| f.starts_with("repos/one/snapshots/")) && files.iter().any(|f| f.starts_with("repos/one/index/")));
    t.check("sftp layout: packs below their first two characters", files.iter().filter(|f| f.starts_with("repos/one/data/")).all(|f| f.len() > 23 && f[15..17] == f[18..20] && f.ends_with(".pack")));
    t.check("sftp layout: nothing left in tmp/, no lock objects", !files.iter().any(|f| f.starts_with("repos/one/tmp/") || f.starts_with("repos/one/locks/")));
    t.check("sftp layout: fsync used", srv.fsyncs() > 0);
}

fn short() -> LockTimes {
    LockTimes { stale_s: 1800, refresh_ms: 100, check_ms: 60_000, lost_ms: 1500 }
}

fn locks(t: &mut T, srv: &SftpSrv) {
    let p = "repos/lock";
    let Some(a) = store_of(srv, p, quick()) else { return };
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
}

fn faults(t: &mut T, srv: &SftpSrv) {
    let p = "repos/faults";
    let signer = Keypair::from_seed(&[3u8; 32]);
    let master = [1u8; 32];
    srv.set_file(&format!("{}/stray", p), b"x");
    t.check("sftp faults: create where something lies: NotEmpty", matches!(Repo::create_in(ss(srv, p), &opts(master, None, &signer)), Err(CasError::NotEmpty)));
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
    t.check(&format!("sftp faults: a file stored by half is refused ({:?})", r2), matches!(r2, Err(CasError::Io(_))) && repo.snapshot_ids() == ["f1"] && srv.files(&format!("{}/tmp", p)).is_empty());
    drop(repo);
    // a server without posix-rename: repo.json is removed before the rename; cut off in between
    srv.set_extensions(false, false);
    let Some(single) = store_of(srv, p, Retry::NONE) else { return };
    let Ok(repo) = Repo::open_in(single, Unlock::Master(&master)) else {
        t.check("sftp faults: reopen", false);
        return;
    };
    srv.fault(Fault::DropRename);
    let cut = repo.set_immutable_days(9);
    let gone = srv.file(&format!("{}/repo.json", p)).is_none();
    let left = srv.files(&format!("{}/tmp", p));
    t.check(&format!("sftp faults: repo.json replaced without posix-rename, cut off before the rename ({:?}, gone {}, {} in tmp/)", cut.as_ref().err(), gone, left.len()), cut.is_err() && gone && left.len() == 1);
    drop(repo);
    let back = Repo::open_in(ss(srv, p), Unlock::Master(&master));
    t.check("sftp faults: ... it opens with the new one from tmp/", back.as_ref().is_ok_and(|r| r.immutable_days() == 9 && r.load_snapshot("f1").is_ok()));
    t.check("sftp faults: ... a change of the config writes repo.json again", back.as_ref().is_ok_and(|r| r.set_immutable_days(10).is_ok()) && srv.file(&format!("{}/repo.json", p)).is_some());
    drop(back);
    srv.set_extensions(true, true);
    // a rename done whose answer was lost: the put is done; one cut off before it was done:
    // tried again by the store (netfs does not, a rename is not idempotent)
    if let Some(a) = store_of(srv, "repos/renames", quick()) {
        srv.fault(Fault::RenameDone);
        let r = a.put(Kind::Snapshot, "r1", b"done");
        t.check(&format!("sftp faults: a rename done whose answer is lost: the put is done ({:?})", r.as_ref().err()), r.is_ok() && srv.file("repos/renames/snapshots/r1.snap").as_deref() == Some(&b"done"[..]) && srv.files("repos/renames/tmp").is_empty());
    }
    // (DropRename cuts the protocol's RENAME: a server without posix-rename, a new session)
    srv.set_extensions(false, true);
    if let Some(b) = store_of(srv, "repos/renames", quick()) {
        srv.fault(Fault::DropRename);
        let r = b.put(Kind::Snapshot, "r2", b"again");
        t.check(&format!("sftp faults: a rename cut off before it was done: tried again by the store ({:?})", r.as_ref().err()), r.is_ok() && srv.faults_used() && srv.file("repos/renames/snapshots/r2.snap").as_deref() == Some(&b"again"[..]) && srv.files("repos/renames/tmp").is_empty());
    }
    srv.set_extensions(true, true);
    // two versions of repo.json left in tmp/ within the same second of the server's clock (a
    // server without posix-rename, each cut off before its rename): the later one read back
    srv.set_extensions(false, true);
    if let Some(none) = store_of(srv, "repos/leftovers", Retry::NONE) {
        let mut right = 0;
        for round in 0..6u8 {
            let _ = none.put(Kind::Config, "repo", b"base");
            srv.fault(Fault::DropRename);
            let first = none.put(Kind::Config, "repo", &[b'a', round]);
            srv.fault(Fault::DropRename);
            let second = none.put(Kind::Config, "repo", &[b'b', round]);
            let got = none.get(Kind::Config, "repo");
            if first.is_err() && second.is_err() && got.ok().flatten().as_deref() == Some(&[b'b', round][..]) {
                right += 1;
            }
            for f in srv.files("repos/leftovers/tmp") {
                srv.remove(&f);
            }
        }
        t.check(&format!("sftp faults: two leftovers of repo.json in one second: the later one read back ({} of 6 rounds)", right), right == 6);
    }
    srv.set_extensions(true, true);
    // leftovers older than a day are swept by the next holder
    for f in srv.files(&format!("{}/tmp", p)) {
        srv.age(&f, 2 * 86_400);
    }
    srv.set_file(&format!("{}/tmp/young.pack.0011", p), b"young");
    let Ok(repo) = Repo::open_in(ss(srv, p), Unlock::Master(&master)) else {
        t.check("sftp faults: reopen", false);
        return;
    };
    let left: Vec<String> = srv.files(&format!("{}/tmp", p));
    t.check(&format!("sftp faults: leftovers in tmp/ older than a day swept, younger ones kept ({:?})", left), left == [format!("{}/tmp/young.pack.0011", p)] && repo.immutable_days() == 10);
    // garbage, then a gc whose listings keep breaking: it stops, nothing goes
    let mut w = repo.writer();
    let _ = put(&mut w, &r.bytes(200_000));
    let _ = w.finish();
    let before = srv.files(p);
    srv.sticky(Fault::CutReaddir);
    let g = repo.gc(&mut |_, _| true);
    srv.clear();
    t.check("sftp faults: gc whose listings keep breaking stops and removes nothing", g.is_err() && srv.files(p) == before);
    let g = repo.gc(&mut |_, _| true);
    t.check("sftp faults: with the listings whole: gc takes the garbage only", g.is_ok_and(|g| g.packs_deleted > 0) && content(&repo, &ids) == data);
    t.check("sftp faults: the check", repo.check(true, &mut |_, _| true).is_ok_and(|c| c.ok() && c.snapshots == 1));
}

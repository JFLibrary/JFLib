// netfsx -- the program side of tools/netfs_interop.py
//
//   --s3-serve PORT      s3srv on 127.0.0.1:PORT (0: a free one), "port N" on stdout, until
//                        killed: curl --aws-sigv4 signs against it, the server checks each
//                        signature with netfs::sigv4 (bucket "test", key s3srv::ACCESS / SECRET)
//   --netfs-against s3 --endpoint URL --bucket B --access-key A --secret-key S [--region R]
//                  [--prefix P]
//                        netfs::s3::Bucket and cas's S3Store against another server (MinIO,
//                        rclone serve s3, ...), below P/<random>/: objects of any key, ranges,
//                        HEAD, DELETE, listings in pages of 2 and with a delimiter; a
//                        repository's whole life (cast::store); the lock (a second holder kept
//                        out, a lock object removed behind the holder's back: InUse).  What it
//                        wrote is removed at the end.  Exit code 1 when a check fails.
//   --netfs-against dav --url URL --user U --password P [--prefix P]
//                        netfs::dav::Dav and cas's DavStore against another WebDAV server
//                        (rclone serve webdav, Apache mod_dav, ...) below P/<random>/: files of
//                        any name, ranges, PROPFIND, MOVE with and without overwriting, DELETE,
//                        a wrong password refused, locks where the server has class 2; a
//                        repository's whole life in a DavStore (with the server's lock and with
//                        lock objects); a lock object removed behind the holder's back: InUse
//   --netfs-against sftp --host H --port P --user U --key FILE --fingerprint SHA256:...
//                  --command CMD --dir DIR
//                        netfs::sftp and cas's SftpStore against an SSH server (OpenSSH):
//                        netio::ssh logs in with the key (the host key pinned) and starts CMD
//                        (sftp-server) for each session, below DIR/<random>/: extensions, files
//                        in pieces in flight (synced), ranges, stat, listings, rename with and
//                        without replacing, remove; a repository's whole life in an SftpStore;
//                        the lock.  It leaves DIR/interop/from-netfs.bin (300 000 bytes of
//                        Rng(79)) for the tool to read with another client and reads
//                        DIR/interop/from-openssh.bin (200 000 bytes of Rng(80)) where it is
//
// https endpoints are reached with the system's trust (netio::trust::system_connector).  The
// run's place (P/<random>, <random> for an empty P; DIR/<random> for SFTP) must be new and
// empty before anything is written: a place that is there already is left alone, written
// nothing to and removed nothing from.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use cas::remote::{DavLock, DavStore, S3Store, SftpStore};
use cas::store::{Kind, Store};
use cas::CasError;
use netfs::s3::{Bucket, Config};
use netfs::sigv4::Credentials;
use netio::client::Client;
use netio::url::Url;

use crate::s3srv::S3Srv;
use crate::T;

pub fn serve(port: u16) -> i32 {
    let Some(s) = S3Srv::start_on(port) else {
        plat::write_stdout(b"s3srv: cannot listen\n");
        return 1;
    };
    plat::write_stdout(format!("port {}\n", s.port).as_bytes());
    loop {
        plat::sleep_ms(1000);
    }
}

pub fn against(kind: &str) -> i32 {
    match kind {
        "s3" => s3(),
        "dav" => dav(),
        "sftp" => sftp(),
        _ => {
            plat::write_stdout(format!("--netfs-against: unknown kind {:?} (s3, dav, sftp)\n", kind).as_bytes());
            2
        }
    }
}

fn arg(name: &str) -> Option<String> {
    plat::arg_value(name).map(String::from)
}

/// lock times for a server over a network: renewed every half second, lost after 10 s (taking
/// a lock that takes longer than that is refused)
fn net_times() -> cas::remote::lock::LockTimes {
    cas::remote::lock::LockTimes { stale_s: 1800, refresh_ms: 500, check_ms: 2000, lost_ms: 10_000 }
}

/// Remove the lock objects again and again (a renewal on its way may write one back) until the
/// holder finds its lock lost, at most 15 s; whether it did.
fn until_lost(remove: &dyn Fn() -> bool, lost: &dyn Fn() -> bool) -> bool {
    for _ in 0..50 {
        let removed = remove();
        plat::sleep_ms(300);
        if removed && lost() {
            return true;
        }
    }
    false
}

/// a client for `url`: TLS with the system's trust for https
fn client_for(url: &Url) -> Client {
    let mut c = Client::new();
    c.timeout_ms = 30_000;
    if url.scheme.eq_ignore_ascii_case("https") {
        c = c.with_connector(netio::trust::system_connector(Vec::new()));
    }
    c
}

/// the run's place: PREFIX/<random>, or <random> where the prefix is empty ("" or "/")
// The run's own place below --prefix: the time in seconds and 16 random bytes, so two runs do
// not draw the same one (the WebDAV run also reserves it on the server, `claim`)
fn run_place() -> String {
    let prefix = arg("--prefix").unwrap_or_else(|| String::from("netfs-interop"));
    let prefix = prefix.trim_matches('/');
    let id = format!("{}-{}", plat::unix_time_ns().div_euclid(1_000_000_000), crypto::hex(&plat::random_bytes::<16>()));
    if prefix.is_empty() { id } else { format!("{}/{}", prefix, id) }
}

// The run's place reserved on the WebDAV server before anything is written there: a file of
// its own moved without overwriting onto "<run>.claim" -- onto a free name a MOVE is atomic, so
// of two runs with the same place one gets Exists (and the claim there, somebody's, is left as
// it is).  Ok(true): reserved by this run (also by a MOVE whose answer was lost: our source
// gone, the claim there).  Otherwise an unclear MOVE leaves the claim possibly there, whose
// is not known: never removed, only named.
fn claim(d: &netfs::dav::Dav, run: &str) -> Result<bool, String> {
    let mine = format!("{}.claim-{}", run, crypto::hex(&plat::random_bytes::<8>()));
    d.put(&mine, run.as_bytes()).map_err(|e| format!("{} (nothing written, {} may be left)", e, mine))?;
    match d.move_to(&mine, &format!("{}.claim", run), false) {
        Ok(()) => Ok(true),
        Err(netfs::Error::Exists) => match d.delete(&mine) {
            Ok(()) => Ok(false),
            // (the claim there is somebody's and left as it is; our own file may be left too)
            Err(e) => Err(format!("{}.claim is somebody's, and {} may be left ({})", run, mine, e)),
        },
        Err(e) => {
            // (our source gone and the claim there: the MOVE was carried out -- nobody else knows
            // the source's name, and without overwriting it moves only onto a free name -- so the
            // claim is ours; otherwise what happened is not known: the claim is named, never
            // removed)
            let target = format!("{}.claim", run);
            if matches!(d.stat(&mine), Ok(None)) && matches!(d.stat(&target), Ok(Some(_))) {
                return Ok(true);
            }
            let ours = match d.delete(&mine) {
                Ok(()) => String::new(),
                Err(de) => format!(", and {} may be left ({})", mine, de),
            };
            Err(format!("{} ({} may be left, not known whose{})", e, target, ours))
        }
    }
}

fn s3() -> i32 {
    let (Some(endpoint), Some(bucket), Some(ak), Some(sk)) = (arg("--endpoint").and_then(|e| Url::parse(&e)), arg("--bucket"), arg("--access-key"), arg("--secret-key")) else {
        plat::write_stdout(b"--netfs-against s3 needs --endpoint URL --bucket B --access-key A --secret-key S\n");
        return 2;
    };
    let region = arg("--region").unwrap_or_else(|| String::from("us-east-1"));
    let run = run_place();
    let mk = || Bucket::new(Config::path_style(endpoint.clone(), &region, &bucket, Credentials::new(&ak, &sk)), client_for(&endpoint));
    let mut t = T { group: "interop", ok: 0, failed: 0 };
    let b = mk();
    // (a place that holds anything already is somebody's: neither written to nor cleaned up)
    match b.list_page(&format!("{}/", run), None, 1, None) {
        Ok((l, more)) if l.objects.is_empty() && l.prefixes.is_empty() && more.is_none() => {}
        r => {
            plat::write_stdout(format!("interop s3: {}/ is not empty or cannot be listed ({:?}): nothing done\n", run, r.err()).as_bytes());
            return 1;
        }
    }
    let data = crate::cast::Rng(77).bytes(1 << 20);
    let k = |s: &str| format!("{}/{}", run, s);
    t.check("s3: put 1 MiB", b.put(&k("obj.bin"), &data).is_ok());
    t.check("s3: get", b.get(&k("obj.bin")).ok().flatten().as_deref() == Some(&data[..]));
    t.check("s3: a range", b.get_range(&k("obj.bin"), 4096, 1000).ok().as_deref() == Some(&data[4096..5096]));
    t.check("s3: a range past the end", b.get_range(&k("obj.bin"), (1 << 20) - 10, 100).ok().as_deref() == Some(&data[(1 << 20) - 10..]));
    t.check("s3: head", b.head(&k("obj.bin")).is_ok_and(|o| o.is_some_and(|o| o.size == 1 << 20)));
    // (the server checks signatures: else nothing here says the signing is right)
    let wrong = Bucket::new(Config::path_style(endpoint.clone(), &region, &bucket, Credentials::new(&ak, &format!("{}x", sk))), client_for(&endpoint));
    let r = wrong.get(&k("obj.bin"));
    t.check(&format!("s3: a wrong secret is refused ({:?})", r.as_ref().err()), matches!(r, Err(netfs::Error::Denied(_))));
    t.check("s3: get of a key that is not there", b.get(&k("none")) == Ok(None));
    t.check("s3: head of a key that is not there", b.head(&k("none")) == Ok(None));
    let odd = k("b c+d%20€ ü/x.bin");
    t.check("s3: a key of any letter", b.put(&odd, b"odd").is_ok() && b.get(&odd).ok().flatten().as_deref() == Some(&b"odd"[..]));
    t.check("s3: ... listed as it is", b.list(&k("b c"), None).is_ok_and(|l| l.objects.iter().any(|o| o.key == odd)));
    t.check("s3: an empty object", b.put(&k("empty"), b"").is_ok() && b.get(&k("empty")) == Ok(Some(Vec::new())));
    t.check("s3: delete", b.delete(&k("empty")).is_ok() && b.get(&k("empty")) == Ok(None));
    t.check("s3: delete of a key that is not there", b.delete(&k("empty")).is_ok());
    for i in 0..7 {
        let _ = b.put(&k(&format!("l/k{}", i)), b"x");
    }
    for d in ["l/d1/a", "l/d1/b", "l/d2/c"] {
        let _ = b.put(&k(d), b"yy");
    }
    let paged = mk().with_page(2);
    let l = paged.list(&k("l/"), None);
    t.check(&format!("s3: a listing in pages of 2 ({:?})", l.as_ref().map(|l| l.objects.len())), l.as_ref().is_ok_and(|l| l.objects.len() == 10));
    let l = paged.list(&k("l/"), Some("/"));
    t.check(&format!("s3: with a delimiter ({:?})", l.as_ref().map(|l| (l.objects.len(), l.prefixes.clone()))), l.as_ref().is_ok_and(|l| l.objects.len() == 7 && l.prefixes == [k("l/d1/"), k("l/d2/")]));
    t.check("s3: the server's clock", l.as_ref().is_ok_and(|l| l.server_time.is_some_and(|s| (s - plat::unix_time_ns() / 1_000_000_000).abs() < 300)));
    // a repository's whole life in an S3Store on this server
    let repo = k("repo");
    crate::cast::store(&mut t, "s3 store", &|| Box::new(S3Store::new(mk(), &repo)));
    // the lock
    let lp = k("lock");
    let a = S3Store::new(mk(), &lp).with_lock_times(net_times());
    let g = a.lock();
    let locks = b.list(&format!("{}/locks/", lp), None).map(|l| l.objects.into_iter().map(|o| o.key).collect::<Vec<_>>()).unwrap_or_default();
    t.check(&format!("lock: taken, one lock object ({})", locks.len()), g.is_ok() && locks.len() == 1);
    t.check("lock: a second holder is kept out", matches!(S3Store::new(mk(), &lp).lock(), Err(CasError::InUse)));
    let lost = until_lost(&|| locks.iter().all(|k| b.delete(k).is_ok()), &|| matches!(a.put(Kind::Snapshot, "x", b"x"), Err(CasError::InUse)));
    t.check("lock: removed behind the holder's back: InUse", lost);
    drop(g);
    t.check("lock: the next holder takes it", S3Store::new(mk(), &lp).lock().is_ok());
    // what this run wrote goes
    let left = b.list(&format!("{}/", run), None).map(|l| l.objects).unwrap_or_default();
    for o in &left {
        let _ = b.delete(&o.key);
    }
    t.check("clean up", b.list(&format!("{}/", run), None).is_ok_and(|l| l.objects.is_empty()));
    plat::write_stdout(format!("interop s3 {}: {} ok, {} failed\n", endpoint, t.ok, t.failed).as_bytes());
    if t.failed == 0 { 0 } else { 1 }
}

fn dav() -> i32 {
    let (Some(url), Some(user), Some(pw)) = (arg("--url"), arg("--user"), arg("--password")) else {
        plat::write_stdout(b"--netfs-against dav needs --url URL --user U --password P\n");
        return 2;
    };
    let Some(cfg) = netfs::dav::Config::new(&url, &user, &pw) else {
        plat::write_stdout(b"--url: not an http(s) URL\n");
        return 2;
    };
    let run = run_place();
    let with = |c: netfs::dav::Config| {
        let client = client_for(&c.base);
        netfs::dav::Dav::new(c, client)
    };
    let mk = || with(cfg.clone());
    let mut t = T { group: "interop", ok: 0, failed: 0 };
    let d = mk();
    let caps = d.options();
    plat::write_stdout(format!("interop dav {}: DAV {:?}\n", url, caps.as_ref().map(|c| c.classes.clone())).as_bytes());
    let class2 = caps.as_ref().is_ok_and(|c| c.locks());
    t.check("dav: OPTIONS", caps.is_ok());
    // the prefix's folders, one level after the other (MKCOL makes no parents); one that cannot
    // be made ends the run before anything is written
    if let Some((parent, _)) = run.rsplit_once('/') {
        let mut at = String::new();
        for part in parent.split('/') {
            if !at.is_empty() {
                at.push('/');
            }
            at.push_str(part);
            if let Err(e) = d.mkcol(&at) {
                plat::write_stdout(format!("interop dav: cannot make {} ({}): nothing done\n", at, e).as_bytes());
                return 1;
            }
        }
    }
    // (a folder that was there already is somebody's: neither written to nor removed; true is
    // no proof it is new -- rclone 1.76 answers 201 again -- so it must be empty too)
    // (not there before -- asked first, as a 201 to MKCOL is no proof; empty after; and empty
    // again after the second MKCOL, or nothing is written and nothing removed)
    // (a stat that fails says nothing: the run ends before MKCOL, which could make the folder
    // and leave it.  The place is reserved first (claim: of two runs that drew the same one,
    // one gets it), so the emptiness below is a second check, not the only one.)
    let before = d.stat(&format!("{}/", run));
    if before != Ok(None) {
        plat::write_stdout(format!("interop dav: {} is there already or cannot be asked for ({:?}): nothing done\n", run, before.map(|e| e.is_some())).as_bytes());
        return 1;
    }
    match claim(&d, &run) {
        Ok(true) => {}
        Ok(false) => {
            plat::write_stdout(format!("interop dav: {} is reserved by another run ({}.claim): nothing done\n", run, run).as_bytes());
            return 1;
        }
        Err(e) => {
            plat::write_stdout(format!("interop dav: {} cannot be reserved: {}; nothing written\n", run, e).as_bytes());
            return 1;
        }
    }
    let first = d.mkcol(&run);
    let listed = d.list(&run);
    if first != Ok(true) || !listed.as_ref().is_ok_and(|l| l.entries.is_empty()) {
        // (a listing that failed says nothing of what is in it: nothing written, nothing removed
        // -- the folder MKCOL made may be left, and the reservation with it)
        let what = match &listed {
            Ok(l) => format!("{} entries", l.entries.len()),
            Err(e) => format!("the listing failed: {}", e),
        };
        // (the folder may be there unless a listing found none: a MKCOL whose answer was lost, or
        // one answered "there already", says nothing either way)
        let left = if matches!(listed, Err(netfs::Error::NotFound)) { format!("; {}.claim may be left", run) } else { format!("; {} and {}.claim may be left", run, run) };
        plat::write_stdout(format!("interop dav: {} cannot be made or is not empty ({:?}, {}): nothing written{}\n", run, first, what, left).as_bytes());
        return 1;
    }
    // (a second MKCOL: 405 by RFC 4918, false here; rclone 1.76 answers 201 again)
    let second = d.mkcol(&run);
    let again = d.list(&run);
    if !again.as_ref().is_ok_and(|l| l.entries.is_empty()) {
        plat::write_stdout(format!("interop dav: {} is no longer empty or cannot be listed ({:?}): nothing written; {} and {}.claim may be left\n", run, again.map(|l| l.entries.len()), run, run).as_bytes());
        return 1;
    }
    t.check(&format!("dav: a folder, and again ({:?}, {:?})", first, second), second.is_ok());
    let k = |s: &str| format!("{}/{}", run, s);
    let data = crate::cast::Rng(78).bytes(1 << 20);
    t.check("dav: put 1 MiB", d.put(&k("obj.bin"), &data).is_ok());
    t.check("dav: get", d.get(&k("obj.bin")).ok().flatten().as_deref() == Some(&data[..]));
    t.check("dav: a range", d.get_range(&k("obj.bin"), 4096, 1000).ok().as_deref() == Some(&data[4096..5096]));
    t.check("dav: a range past the end", d.get_range(&k("obj.bin"), (1 << 20) - 10, 100).ok().as_deref() == Some(&data[(1 << 20) - 10..]));
    t.check("dav: stat", d.stat(&k("obj.bin")).is_ok_and(|e| e.is_some_and(|e| e.size == 1 << 20 && !e.dir)));
    t.check("dav: get of a file that is not there", d.get(&k("none")) == Ok(None));
    let odd = k("b c+d%20€ ü.bin");
    t.check("dav: a name of any letter", d.put(&odd, b"odd").is_ok() && d.get(&odd).ok().flatten().as_deref() == Some(&b"odd"[..]));
    let l = d.list(&run);
    t.check(&format!("dav: PROPFIND ({:?})", l.as_ref().map(|l| l.entries.iter().map(|e| (e.path.clone(), e.size)).collect::<Vec<_>>())), l.as_ref().is_ok_and(|l| l.entries.len() == 2 && l.entries.iter().any(|e| e.path == odd && e.size == 3)));
    t.check("dav: the server's clock", l.as_ref().is_ok_and(|l| l.server_time.is_some_and(|s| (s - plat::unix_time_ns() / 1_000_000_000).abs() < 300)));
    t.check("dav: move onto a free name", d.move_to(&odd, &k("moved"), false).is_ok() && d.get(&odd) == Ok(None));
    let _ = d.put(&k("other"), b"other");
    t.check("dav: move without overwriting onto a file: Exists", d.move_to(&k("other"), &k("moved"), false) == Err(netfs::Error::Exists));
    t.check("dav: ... with overwriting", d.move_to(&k("other"), &k("moved"), true).is_ok() && d.get(&k("moved")).ok().flatten().as_deref() == Some(&b"other"[..]));
    t.check("dav: delete", d.delete(&k("moved")).is_ok() && d.get(&k("moved")) == Ok(None) && d.delete(&k("moved")).is_ok());
    let mut wrong = cfg.clone();
    wrong.password.push('x');
    let r = with(wrong).get(&k("obj.bin"));
    t.check(&format!("dav: a wrong password is refused ({:?})", r.as_ref().err()), matches!(r, Err(netfs::Error::Denied(_))));
    if class2 {
        let l = d.lock(&k("LOCK"), 60, "interop");
        t.check(&format!("dav: a lock, the time granted said ({:?})", l.as_ref().map(|l| l.timeout_s)), l.as_ref().is_ok_and(|l| l.timeout_s.is_some_and(|s| s > 0)));
        t.check("dav: a second lock is Locked", d.lock(&k("LOCK"), 60, "other") == Err(netfs::Error::Locked));
        let tok = l.map(|l| l.token).unwrap_or_default();
        let r = d.refresh(&k("LOCK"), &tok, 60);
        t.check(&format!("dav: renewed, the time granted said ({:?})", r), r.as_ref().is_ok_and(|l| l.as_ref().is_some_and(|l| l.timeout_s.is_some_and(|s| s > 0))));
        t.check("dav: given up", d.unlock(&k("LOCK"), &tok).is_ok() && d.refresh(&k("LOCK"), &tok, 60) == Ok(None));
    }
    crate::cast::store(&mut t, "dav store", &|| Box::new(DavStore::new(mk(), &k("repo"))));
    if class2 {
        crate::cast::store(&mut t, "dav store, lock objects", &|| Box::new(DavStore::new(mk(), &k("repo2")).with_lock(DavLock::Objects)));
    }
    let lp = k("lock");
    let a = DavStore::new(mk(), &lp).with_lock(DavLock::Objects).with_lock_times(net_times());
    let g = a.lock();
    let locks = d.list(&format!("{}/locks", lp)).map(|l| l.entries).unwrap_or_default();
    t.check(&format!("lock: taken, one lock object ({})", locks.len()), g.is_ok() && locks.len() == 1);
    t.check("lock: a second holder is kept out", matches!(DavStore::new(mk(), &lp).with_lock(DavLock::Objects).lock(), Err(CasError::InUse)));
    let lost = until_lost(&|| locks.iter().all(|e| d.delete(&e.path).is_ok()), &|| matches!(a.put(Kind::Snapshot, "x", b"x"), Err(CasError::InUse)));
    t.check("lock: removed behind the holder's back: InUse", lost);
    drop(g);
    if class2 {
        let s = DavStore::new(mk(), &lp);
        let g = s.lock();
        t.check("lock: the server's lock keeps a second holder out", g.is_ok() && matches!(DavStore::new(mk(), &lp).lock(), Err(CasError::InUse)));
        drop(g);
        t.check("lock: ... and is given up", DavStore::new(mk(), &lp).lock().is_ok());
    }
    t.check("clean up", d.delete_dir(&run).is_ok() && d.list(&run) == Err(netfs::Error::NotFound) && d.delete(&format!("{}.claim", run)).is_ok());
    plat::write_stdout(format!("interop dav {}: {} ok, {} failed\n", url, t.ok, t.failed).as_bytes());
    if t.failed == 0 { 0 } else { 1 }
}

fn sftp() -> i32 {
    let (Some(host), Some(port), Some(user), Some(key), Some(fp), Some(cmd), Some(dir)) =
        (arg("--host"), arg("--port").and_then(|p| p.parse::<u16>().ok()), arg("--user"), arg("--key"), arg("--fingerprint"), arg("--command"), arg("--dir"))
    else {
        plat::write_stdout(b"--netfs-against sftp needs --host --port --user --key --fingerprint --command --dir\n");
        return 2;
    };
    let Some(text) = plat::read_file(&key).and_then(|b| String::from_utf8(b).ok()) else {
        plat::write_stdout(b"--key: cannot read the key file\n");
        return 2;
    };
    let Ok(kp) = netio::ssh::key_file(&text, None) else {
        plat::write_stdout(b"--key: not an OpenSSH key without a passphrase\n");
        return 2;
    };
    let kp = alloc::sync::Arc::new(kp);
    let mk_connector = || {
        let (host, user, fp, cmd, kp) = (host.clone(), user.clone(), fp.clone(), cmd.clone(), kp.clone());
        netfs::sftp::connector(move || {
            let e = |x: &dyn core::fmt::Display| netfs::Error::Connection(format!("{}", x));
            let addrs = netio::dns::resolve(&host, port).map_err(|x| e(&x))?;
            let tcp = plat::net::TcpStream::connect_any(&addrs, 5000).map_err(|x| e(&x))?;
            tcp.set_read_timeout(Some(30_000));
            let mut c = netio::ssh::Client::connect(Box::new(tcp), netio::ssh::HostKeyCheck::Pinned(fp.clone())).map_err(|x| e(&x))?;
            c.auth_with(&user, &kp).map_err(|x| e(&x))?;
            let ch = c.session(None, netio::ssh::Run::Exec(cmd.clone())).map_err(|x| e(&x))?;
            Ok(Box::new(ch) as Box<dyn netio::Stream>)
        })
    };
    let mk = || netfs::sftp::Sftp::connect(mk_connector());
    let mut t = T { group: "interop", ok: 0, failed: 0 };
    let c = match mk() {
        Ok(c) => c,
        Err(e) => {
            plat::write_stdout(format!("interop sftp: no session: {}\n", e).as_bytes());
            return 1;
        }
    };
    let base = dir.trim_end_matches('/');
    let run = format!("{}/{}", base, crypto::hex(&plat::random_bytes::<4>()));
    let ext = c.extensions().unwrap_or_default();
    plat::write_stdout(format!("interop sftp {}:{}: extensions {:?}\n", host, port, ext).as_bytes());
    t.check("sftp: posix-rename and fsync offered", ext.iter().any(|e| e == netfs::sftp::proto::EXT_POSIX_RENAME) && ext.iter().any(|e| e == netfs::sftp::proto::EXT_FSYNC));
    // (a folder that was there already is somebody's: neither written to nor removed)
    let first = c.mkdir(&run);
    if first != Ok(true) {
        plat::write_stdout(format!("interop sftp: {} was there already or cannot be made ({:?}): nothing done\n", run, first).as_bytes());
        return 1;
    }
    t.check("sftp: a folder, and again", c.mkdir(&run) == Ok(false));
    let k = |s: &str| format!("{}/{}", run, s);
    let data = crate::cast::Rng(78).bytes(1 << 20);
    t.check("sftp: 1 MiB in pieces in flight, synced", c.write_file(&k("obj.bin"), &data, netfs::sftp::Write { exclusive: true, fsync: true }) == Ok(true));
    t.check("sftp: read whole", c.read_file(&k("obj.bin")).ok().flatten().as_deref() == Some(&data[..]));
    t.check("sftp: a range", c.read_range(&k("obj.bin"), 100_000, 300_000).ok().as_deref() == Some(&data[100_000..400_000]));
    t.check("sftp: a range past the end", c.read_range(&k("obj.bin"), (1 << 20) - 10, 100).ok().as_deref() == Some(&data[(1 << 20) - 10..]));
    t.check("sftp: made exclusively: refused where a file is", c.write_file(&k("obj.bin"), b"x", netfs::sftp::Write { exclusive: true, fsync: false }).is_err());
    t.check("sftp: stat", c.stat(&k("obj.bin")).is_ok_and(|a| a.is_some_and(|a| a.size == Some(1 << 20) && a.is_file() && a.mtime().is_some_and(|m| (m - plat::unix_time_ns() / 1_000_000_000).abs() < 300))));
    t.check("sftp: nothing there", c.read_file(&k("none")) == Ok(None) && c.stat(&k("none")) == Ok(None));
    let odd = k("b c+d%20€ ü.bin");
    t.check("sftp: a name of any letter", c.write_file(&odd, b"odd", netfs::sftp::Write::default()).is_ok() && c.read_file(&odd).ok().flatten().as_deref() == Some(&b"odd"[..]));
    let l = c.list(&run);
    t.check(&format!("sftp: a listing ({:?})", l.as_ref().map(|l| l.iter().map(|n| n.name.clone()).collect::<Vec<_>>())), l.as_ref().is_ok_and(|l| l.len() == 2 && l.iter().any(|n| n.name == "b c+d%20€ ü.bin" && n.attrs.size == Some(3))));
    let _ = c.write_file(&k("other"), b"other", netfs::sftp::Write::default());
    t.check("sftp: rename without replacing onto a file: refused", c.rename(&k("other"), &odd, false).is_err());
    t.check("sftp: rename replacing (posix-rename)", c.rename(&k("other"), &odd, true).is_ok() && c.read_file(&odd).ok().flatten().as_deref() == Some(&b"other"[..]));
    t.check("sftp: remove, and again", c.remove(&odd).is_ok() && c.stat(&odd) == Ok(None) && c.remove(&odd).is_ok());
    t.check("sftp: realpath", c.realpath(&run).is_ok_and(|p| p.ends_with(run.rsplit('/').next().unwrap_or("?"))));
    // what another client wrote, and what it is to read
    let x = format!("{}/interop", base);
    let _ = c.mkdir(&x);
    t.check("sftp: left for another client", c.write_file(&format!("{}/from-netfs.bin", x), &crate::cast::Rng(79).bytes(300_000), netfs::sftp::Write { exclusive: false, fsync: true }).is_ok());
    match c.read_file(&format!("{}/from-openssh.bin", x)) {
        Ok(Some(b)) => t.check("sftp: what OpenSSH's sftp wrote", b == crate::cast::Rng(80).bytes(200_000)),
        Ok(None) => plat::write_stdout(b"SKIP interop: no from-openssh.bin\n"),
        Err(e) => t.check(&format!("sftp: from-openssh.bin ({})", e), false),
    }
    // a repository's whole life, and the lock
    let repo = k("repo");
    // (a session that cannot be made is counted as a failure: the store's checks then run on a
    // store that refuses every call -- never on another backend, which could pass them)
    let no_session = core::sync::atomic::AtomicU32::new(0);
    crate::cast::store(&mut t, "sftp store", &|| match mk() {
        Ok(s) => Box::new(SftpStore::new(s, &repo)),
        Err(_) => {
            no_session.fetch_add(1, core::sync::atomic::Ordering::SeqCst);
            Box::new(Refusing)
        }
    });
    let lost = no_session.load(core::sync::atomic::Ordering::SeqCst);
    t.check(&format!("sftp store: every session made ({} could not be)", lost), lost == 0);
    let lp = k("lock");
    let (m1, m2) = (mk(), mk());
    t.check(&format!("lock: two sessions for two holders ({:?}, {:?})", m1.as_ref().err(), m2.as_ref().err()), m1.is_ok() && m2.is_ok());
    if let (Ok(s1), Ok(s2)) = (m1, m2) {
        let a = SftpStore::new(s1, &lp).with_lock_times(crate::casremt::short());
        let g = a.lock();
        let locks = c.list(&format!("{}/locks", lp)).unwrap_or_default();
        t.check(&format!("lock: taken, one lock object ({})", locks.len()), g.is_ok() && locks.len() == 1);
        t.check("lock: a second holder is kept out", matches!(SftpStore::new(s2, &lp).lock(), Err(CasError::InUse)));
        for n in &locks {
            let _ = c.remove(&format!("{}/locks/{}", lp, n.name));
        }
        plat::sleep_ms(1000);
        t.check("lock: removed behind the holder's back: InUse", matches!(a.put(Kind::Snapshot, "x", b"x"), Err(CasError::InUse)));
        drop(g);
    }
    t.check("clean up", rm_tree(&c, &run).is_ok() && c.stat(&run) == Ok(None));
    plat::write_stdout(format!("interop sftp {}:{}: {} ok, {} failed\n", host, port, t.ok, t.failed).as_bytes());
    if t.failed == 0 { 0 } else { 1 }
}

// a store whose every call fails (where the store under test could not be made)
struct Refusing;

impl cas::store::Store for Refusing {
    fn location(&self) -> String {
        String::from("sftp: no session")
    }
    fn init(&self) -> cas::CasResult<()> {
        Err(CasError::Io(String::from("no session")))
    }
    fn lock(&self) -> cas::CasResult<cas::store::StoreLock> {
        Err(CasError::Io(String::from("no session")))
    }
    fn get(&self, _: Kind, _: &str) -> cas::CasResult<Option<Vec<u8>>> {
        Err(CasError::Io(String::from("no session")))
    }
    fn put(&self, _: Kind, _: &str, _: &[u8]) -> cas::CasResult<()> {
        Err(CasError::Io(String::from("no session")))
    }
    fn delete(&self, _: Kind, _: &str) -> cas::CasResult<()> {
        Err(CasError::Io(String::from("no session")))
    }
    fn list(&self, _: Kind) -> cas::CasResult<Vec<(String, u64)>> {
        Err(CasError::Io(String::from("no session")))
    }
}

// a folder and everything below it
fn rm_tree(c: &netfs::sftp::Sftp, dir: &str) -> netfs::Result<()> {
    for n in c.list(dir)? {
        let p = format!("{}/{}", dir, n.name);
        if n.attrs.is_dir() { rm_tree(c, &p)? } else { c.remove(&p)? }
    }
    c.rmdir(dir)
}

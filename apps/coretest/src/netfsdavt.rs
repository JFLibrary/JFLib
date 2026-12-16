// netfsdavt -- netfs::dav against davsrv (part of the group netfs): OPTIONS and its classes,
// files with names of any letter, ranges (past the end, after it, empty), folders, PROPFIND with
// Depth 0 and 1 (paths and absolute URLs as hrefs), MOVE onto a free name, without and with
// overwriting, DELETE, a wrong password, Basic authentication over http to another machine
// refused before it is sent, locks (taken, kept out, renewed, given up, forgotten by
// the server) -- and the faults: a body cut short (tried again; without tries an error), an
// answer without length, a PUT left unanswered, 503 twice, a server that stays down, a range
// ignored or wrong, PROPFIND answers cut short, with a file without size or time, with an entry
// outside the folder or below it, with an error status for an entry or a property block, a MOVE
// that fails.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use netfs::dav::{Config, Dav};
use netfs::{Error, Retry};
use netio::client::Client;

use crate::davsrv::{DavSrv, Fault, PASSWORD, USER};
use crate::T;

/// a client of the test server
pub fn dav(srv: &DavSrv, password: &str, retry: Retry) -> Dav {
    let mut c = Client::new();
    c.timeout_ms = 5000;
    let cfg = Config::new(&srv.base(), USER, password).unwrap_or_else(|| Config { base: unreachable_url(), user: String::new(), password: String::new() });
    Dav::new(cfg, c).with_retry(retry)
}

fn unreachable_url() -> netio::url::Url {
    netio::url::Url { scheme: String::from("http"), host: String::from("127.0.0.1"), port: 9, target: String::from("/") }
}

pub fn quick() -> Retry {
    Retry { attempts: 4, first_ms: 10, max_ms: 40 }
}

pub fn run(t: &mut T) {
    let Some(srv) = DavSrv::start() else {
        t.check("dav: the test server starts", false);
        return;
    };
    files(t, &srv);
    locks(t, &srv);
    faults(t, &srv);
}

fn files(t: &mut T, srv: &DavSrv) {
    let d = dav(srv, PASSWORD, quick());
    t.check("dav: OPTIONS names class 2", d.options().is_ok_and(|c| c.locks() && c.methods.iter().any(|m| m == "PROPFIND")));
    srv.set_class2(false);
    t.check("dav: ... and class 1 only", d.options().is_ok_and(|c| !c.locks() && c.classes == ["1"]));
    srv.set_class2(true);
    t.check("dav: a folder", d.mkcol("a") == Ok(true) && d.mkcol("a") == Ok(false));
    t.check("dav: a folder whose parent is not there: an error", matches!(d.mkcol("x/y"), Err(Error::Server { status: 409, .. })));
    let data: Vec<u8> = (0..70_000u32).map(|i| (i * 13 + i / 7) as u8).collect();
    t.check("dav: put", d.put("a/one.bin", &data).is_ok() && srv.file("a/one.bin").as_deref() == Some(&data[..]));
    t.eq("dav: get", d.get("a/one.bin").ok().flatten(), Some(data.clone()));
    t.eq("dav: get of a file that is not there", d.get("a/none"), Ok(None));
    t.eq("dav: a range", d.get_range("a/one.bin", 500, 40).ok(), Some(Vec::from(&data[500..540])));
    t.eq("dav: a range past the end is shorter", d.get_range("a/one.bin", 69_990, 40).ok(), Some(Vec::from(&data[69_990..])));
    t.eq("dav: a range after the end is empty", d.get_range("a/one.bin", 70_000, 10), Ok(Vec::new()));
    t.eq("dav: an empty range", d.get_range("a/one.bin", 3, 0), Ok(Vec::new()));
    t.eq("dav: a range of a file that is not there", d.get_range("a/none", 0, 10), Err(Error::NotFound));
    let odd = "a/b c+d%20€ ü.bin";
    t.check("dav: a name of any letter", d.put(odd, b"odd").is_ok() && srv.file(odd).as_deref() == Some(&b"odd"[..]) && d.get(odd).ok().flatten().as_deref() == Some(&b"odd"[..]));
    let _ = d.mkcol("a/sub");
    let l = d.list("a");
    t.check(&format!("dav: the members of a folder ({:?})", l.as_ref().map(|l| l.entries.iter().map(|e| e.path.clone()).collect::<Vec<_>>())), l.as_ref().is_ok_and(|l| l.entries.len() == 3 && l.entries.iter().any(|e| e.path == odd && e.size == 3 && !e.dir) && l.entries.iter().any(|e| e.path == "a/sub" && e.dir)));
    t.check("dav: ... sizes, times and the server's clock", l.as_ref().is_ok_and(|l| l.entries.iter().filter(|e| !e.dir).all(|e| (e.modified - srv.now()).abs() < 5) && l.server_time.is_some_and(|s| (s - srv.now()).abs() < 5)));
    srv.set_abs_href(true);
    t.check("dav: hrefs as absolute URLs", d.list("a").is_ok_and(|l| l.entries.len() == 3 && l.entries.iter().any(|e| e.path == odd)));
    srv.set_abs_href(false);
    t.check("dav: the base's members", d.list("").is_ok_and(|l| l.entries.iter().any(|e| e.path == "a" && e.dir)));
    t.eq("dav: a folder that is not there", d.list("nothing").map(|l| l.entries.len()), Err(Error::NotFound));
    t.check("dav: stat", d.stat("a/one.bin").is_ok_and(|e| e.is_some_and(|e| e.size == 70_000 && !e.dir && e.name() == "one.bin")));
    t.eq("dav: stat of a file that is not there", d.stat("a/none"), Ok(None));
    t.check("dav: move onto a free name", d.move_to("a/one.bin", "a/two.bin", false).is_ok() && srv.file("a/one.bin").is_none() && srv.file("a/two.bin").as_deref() == Some(&data[..]));
    let _ = d.put("a/three.bin", b"3");
    t.eq("dav: move without overwriting onto a file: Exists", d.move_to("a/three.bin", "a/two.bin", false), Err(Error::Exists));
    t.check("dav: ... with overwriting", d.move_to("a/three.bin", "a/two.bin", true).is_ok() && srv.file("a/two.bin").as_deref() == Some(&b"3"[..]));
    t.eq("dav: move of a file that is not there", d.move_to("a/three.bin", "a/four.bin", true), Err(Error::NotFound));
    t.check("dav: delete", d.delete("a/two.bin").is_ok() && srv.file("a/two.bin").is_none() && d.delete("a/two.bin").is_ok());
    let wrong = dav(srv, "falsch", quick());
    t.check("dav: a wrong password: Denied", matches!(wrong.get(odd), Err(Error::Denied(_))));
    // a password over http to another machine would go in the clear: refused before anything is
    // sent (a connection to 192.0.2.1, a documentation address, would time out instead)
    let mut c = Client::new();
    c.timeout_ms = 2000;
    let far = Config::new("http://192.0.2.1/dav/", USER, PASSWORD).map(|cfg| Dav::new(cfg, c).with_retry(Retry::NONE));
    let r = far.as_ref().map(|d| d.get("x"));
    t.check(&format!("dav: Basic authentication over http to another machine: refused before it is sent ({:?})", r), matches!(r, Some(Err(Error::Http(netio::client::HttpError::Url(_))))));
    // an "HTTPS" set by hand in the public Config: netio opens TLS for "https" alone, so the
    // password would go in the clear -- refused (sent, it would time out at the documentation
    // address)
    let mut c = Client::new();
    c.timeout_ms = 2000;
    let shout = Config::new("https://192.0.2.1/dav/", USER, PASSWORD).map(|mut cfg| {
        cfg.base.scheme = String::from("HTTPS");
        Dav::new(cfg, c).with_retry(Retry::NONE)
    });
    let r = shout.as_ref().map(|d| d.get("x"));
    t.check(&format!("dav: Basic authentication to a base whose scheme is \"HTTPS\" (by hand): refused ({:?})", r), matches!(r, Some(Err(Error::Http(netio::client::HttpError::Url(_))))));
    // a host set by hand as "LOCALHOST": netio would send it through a proxy (its rule is the
    // lower-case name), so it is no host of this machine here either
    let mut cfg = Config::new(&srv.base(), USER, PASSWORD);
    if let Some(c) = cfg.as_mut() {
        c.base.host = String::from("LOCALHOST");
    }
    let r = cfg.map(|c| Dav::new(c, Client::new()).with_retry(Retry::NONE).get("x"));
    t.check(&format!("dav: Basic authentication to \"LOCALHOST\" (not netio's localhost): refused ({:?})", r), matches!(r, Some(Err(Error::Http(netio::client::HttpError::Url(_))))));
}

fn locks(t: &mut T, srv: &DavSrv) {
    let d = dav(srv, PASSWORD, quick());
    let _ = d.mkcol("l");
    let l = d.lock("l/LOCK", 60, "coretest (process 1)");
    t.check(&format!("dav lock: taken ({:?})", l), l.as_ref().is_ok_and(|l| l.token.starts_with("opaquelocktoken:")) && srv.locked("l/LOCK") && srv.file("l/LOCK").is_some());
    t.eq("dav lock: ... for the time asked, as its lockdiscovery says", l.as_ref().ok().and_then(|l| l.timeout_s), Some(60));
    t.eq("dav lock: a second one is Locked", d.lock("l/LOCK", 60, "other"), Err(Error::Locked));
    let tok = l.map(|l| l.token).unwrap_or_default();
    t.check("dav lock: the locked file refuses a write without the token", matches!(d.put("l/LOCK", b"x"), Err(Error::Locked)) && matches!(d.delete("l/LOCK"), Err(Error::Locked)));
    t.eq("dav lock: renewed", d.refresh("l/LOCK", &tok, 60).map(|l| l.map(|l| l.timeout_s)), Ok(Some(Some(60))));
    // a server that grants less than asked (RFC 4918 10.7; nginx's dav-ext keeps its own timeout)
    srv.set_grant(Some(5));
    t.eq("dav lock: a renewal granted for less: the time granted", d.refresh("l/LOCK", &tok, 60).map(|l| l.map(|l| l.timeout_s)), Ok(Some(Some(5))));
    srv.set_discovery(false);
    t.eq("dav lock: a renewal whose answer does not say: not known", d.refresh("l/LOCK", &tok, 60).map(|l| l.map(|l| l.timeout_s)), Ok(Some(None)));
    srv.set_discovery(true);
    t.eq("dav lock: a token the server does not know", d.refresh("l/LOCK", "opaquelocktoken:nothing", 60), Ok(None));
    t.check("dav lock: given up", d.unlock("l/LOCK", &tok).is_ok() && !srv.locked("l/LOCK"));
    t.eq("dav lock: ... and not renewed any more", d.refresh("l/LOCK", &tok, 60), Ok(None));
    let l = d.lock("l/LOCK", 60, "granted");
    t.eq("dav lock: a lock granted for less than asked: the time granted", l.as_ref().ok().and_then(|l| l.timeout_s), Some(5));
    let _ = l.map(|l| d.unlock("l/LOCK", &l.token));
    srv.set_discovery(false);
    let l = d.lock("l/LOCK", 60, "quiet");
    t.check(&format!("dav lock: a LOCK answer that does not say: taken, its time not known ({:?})", l), l.as_ref().is_ok_and(|l| l.timeout_s.is_none()));
    let _ = l.map(|l| d.unlock("l/LOCK", &l.token));
    srv.set_discovery(true);
    srv.set_grant(None);
    let tok = d.lock("l/LOCK", 60, "again").map(|l| l.token).unwrap_or_default();
    srv.forget_locks();
    t.eq("dav lock: forgotten by the server: not renewed", d.refresh("l/LOCK", &tok, 60), Ok(None));
    // a timeout runs out by the server's clock
    let tok = d.lock("l/LOCK", 60, "again").map(|l| l.token).unwrap_or_default();
    srv.set_clock(120);
    t.check("dav lock: run out by the server's clock: taken by the next", d.refresh("l/LOCK", &tok, 60) == Ok(None) && d.lock("l/LOCK", 60, "next").is_ok());
    srv.set_clock(0);
    srv.forget_locks();
    // a LOCK whose lockdiscovery names another token: that is not this lock's time
    srv.fault(Fault::OtherToken);
    let l = d.lock("l/OTHER", 60, "coretest");
    t.check(&format!("dav lock: a lockdiscovery of another token: no time granted for ours ({:?})", l.as_ref().map(|l| l.timeout_s)), l.as_ref().is_ok_and(|l| l.timeout_s.is_none()));
    if let Ok(l) = l {
        let _ = d.unlock("l/OTHER", &l.token);
    }
}

fn faults(t: &mut T, srv: &DavSrv) {
    let d = dav(srv, PASSWORD, quick());
    let none = dav(srv, PASSWORD, Retry::NONE);
    let _ = d.mkcol("f");
    let data: Vec<u8> = (0..30_000u32).map(|i| (i % 251) as u8).collect();
    let _ = d.put("f/obj", &data);
    srv.fault(Fault::CutGet);
    t.eq("dav faults: a body cut short is tried again", d.get("f/obj").ok().flatten(), Some(data.clone()));
    srv.fault(Fault::CutGet);
    t.check("dav faults: ... without tries: an error, not short data", matches!(none.get("f/obj"), Err(Error::Http(_))));
    srv.fault(Fault::NoLength);
    t.check("dav faults: an answer without length is refused", matches!(d.get("f/obj"), Err(Error::Protocol(_))));
    srv.fault(Fault::DropPut);
    t.check("dav faults: a PUT left unanswered is tried again", d.put("f/p1", b"p1").is_ok() && srv.file("f/p1").as_deref() == Some(&b"p1"[..]));
    srv.fault(Fault::Busy);
    srv.fault(Fault::Busy);
    t.check("dav faults: 503 twice, then the answer", d.get("f/obj").ok().flatten().as_deref() == Some(&data[..]) && srv.faults_used());
    srv.sticky(Fault::Down);
    let before = srv.requests();
    let r = d.get("f/obj");
    t.check(&format!("dav faults: a server that stays down: the error after 4 tries ({:?})", r), matches!(r, Err(Error::Server { status: 500, .. })) && srv.requests() - before == 4);
    srv.clear();
    srv.fault(Fault::IgnoreRange);
    t.eq("dav faults: a server that ignores Range: the range cut here", d.get_range("f/obj", 100, 10).ok(), Some(Vec::from(&data[100..110])));
    srv.fault(Fault::WrongRange);
    t.check("dav faults: a range that is not the one asked for is refused", matches!(d.get_range("f/obj", 100, 10), Err(Error::Protocol(_))));
    for (f, what) in [
        (Fault::CutXml, "XML that ends in the middle"),
        (Fault::NoSize, "a file without its size"),
        (Fault::NoTime, "a file without its time"),
        (Fault::Outside, "an entry outside the folder"),
        (Fault::Deep, "an entry below the folder's members"),
        (Fault::BadStatus, "an entry with an error status"),
        (Fault::PropDenied, "a property block with an error status"),
        (Fault::DupEntry, "a member twice (the other left out)"),
    ] {
        srv.fault(f);
        let r = d.list("f");
        t.check(&format!("dav faults: a PROPFIND with {}: an error, not a part of it ({:?})", what, r.as_ref().err()), matches!(r, Err(Error::Protocol(_))));
    }
    t.check("dav faults: the listing whole again", d.list("f").is_ok_and(|l| l.entries.len() == 2));
    // (a fault of a listing waits for one: a stat with Depth 0 before it leaves it alone)
    srv.fault(Fault::DupEntry);
    let st = d.stat("f/");
    let r = d.list("f");
    t.check(&format!("dav faults: a listing's fault after a stat of the folder: the stat answered, the listing faulted ({:?}, {:?})", st.as_ref().map(|e| e.is_some()), r.as_ref().err()), st.is_ok_and(|e| e.is_some_and(|e| e.dir)) && matches!(r, Err(Error::Protocol(_))));
    // (... and with a path for the faults, a listing elsewhere leaves it for one inside)
    let _ = d.mkcol("f2");
    let _ = d.put("f2/a", b"a");
    let _ = d.put("f2/b", b"b");
    srv.set_fault_path(Some("f2"));
    srv.fault(Fault::DupEntry);
    let other = d.list("f");
    let r = d.list("f2");
    srv.set_fault_path(None);
    t.check(&format!("dav faults: a listing's fault for f2: a listing of f leaves it, the one of f2 is faulted ({:?}, {:?})", other.as_ref().map(|l| l.entries.len()), r.as_ref().err()), other.is_ok_and(|l| l.entries.len() == 2) && matches!(r, Err(Error::Protocol(_))));
    let _ = d.delete_dir("f2");
    srv.fault(Fault::MoveFail);
    t.check("dav faults: a MOVE that fails", none.move_to("f/p1", "f/p2", false).is_err() && srv.file("f/p1").is_some() && srv.file("f/p2").is_none());
    // MOVE is not tried again: one the server carried out whose answer was lost would find its
    // source gone (NotFound) or, not overwriting, its target there (Exists)
    srv.fault(Fault::MoveDone);
    let before = srv.requests();
    let r = d.move_to("f/p1", "f/p2", false);
    let sent = srv.requests() - before;
    t.check(&format!("dav faults: a MOVE done whose answer is lost: the connection's error, not NotFound or Exists, sent once ({:?}, {} requests)", r, sent), matches!(r, Err(Error::Http(_))) && sent == 1 && srv.file("f/p1").is_none() && srv.file("f/p2").is_some());
    // a write whose caller says no before the first try (cas: its lock lost meanwhile) is not
    // sent at all
    let before = srv.requests();
    let p = d.put_if("f/stop", b"s", &|| false);
    let x = d.delete_if("f/p2", &|| false);
    t.check(&format!("dav faults: put_if and delete_if whose go says no before the first try: Stopped, nothing sent ({:?}, {:?}, {} requests)", p, x, srv.requests() - before), p == Err(Error::Stopped) && x == Err(Error::Stopped) && srv.requests() == before && srv.file("f/stop").is_none() && srv.file("f/p2").is_some());
    // a DELETE only accepted (202) with the file still there: not taken for done
    let _ = d.put("f/acc", b"a");
    srv.fault(Fault::DeleteAccepted);
    let r = d.delete("f/acc");
    t.check(&format!("dav faults: a DELETE answered 202 with the file still there: an error ({:?})", r), matches!(r, Err(Error::Server { status: 202, .. })) && srv.file("f/acc").is_some());
    // a PROPFIND that leaves the folder itself out says nothing about it: never an empty folder
    srv.fault(Fault::NoSelf);
    let r = d.list("f");
    t.check(&format!("dav faults: a PROPFIND without the folder itself: an error, not an empty listing ({:?})", r.as_ref().err()), matches!(r, Err(Error::Protocol(_))));
    // the folder itself answered without a collection resourcetype (only its href's '/'), a status
    // code that is no number, an entry of another server: errors, never a listing
    for (f, what) in [(Fault::SelfUntyped, "the folder itself not answered as a collection"), (Fault::BadStatusCode, "a status code that is no number"), (Fault::ForeignHref, "an entry of another server")] {
        srv.fault(f);
        let r = d.list("f");
        t.check(&format!("dav faults: a PROPFIND with {}: an error ({:?})", what, r.as_ref().err()), matches!(r, Err(Error::Protocol(_))));
    }
    // a folder's removal only accepted (202) with the folder still there: not taken for done
    let _ = d.mkcol("acc");
    srv.fault(Fault::DeleteAccepted);
    let r = d.delete_dir("acc");
    t.check(&format!("dav faults: a folder's DELETE answered 202 with the folder still there: an error ({:?})", r), matches!(r, Err(Error::Server { status: 202, .. })));
    // a 416 without its length: the file's size decides
    let _ = d.put("f/r.bin", &[7u8; 100]);
    srv.fault(Fault::No416Length);
    t.check("dav faults: a 416 without its length for a range inside the file: an error", matches!(d.get_range("f/r.bin", 10, 10), Err(Error::Protocol(_))));
    srv.fault(Fault::No416Length);
    t.eq("dav faults: ... for a range past its end: nothing", d.get_range("f/r.bin", 200, 10), Ok(Vec::new()));
    srv.fault(Fault::MoveBusy);
    let r = d.move_to("f/p2", "f/p1", false);
    t.check(&format!("dav faults: a MOVE answered 503: not tried again ({:?})", r), matches!(r, Err(Error::Server { status: 503, .. })) && srv.file("f/p2").is_some() && srv.faults_used());
}

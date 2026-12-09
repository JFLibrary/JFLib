// netfssftpt -- netfs::sftp (part of the group netfs): the codec both ways (every request and
// answer through its bytes and back, a framer fed byte by byte, a length over the limit, a NAME
// that claims more entries than it holds, bytes left over, a STATUS without its message as old
// servers send it), then the client against sftpsrv: extensions, folders, files written in
// pieces in flight (fsync where offered), read whole and in ranges, exclusive creation, stat,
// listings in several answers, rename with and without replacing, remove, realpath, names of
// any letter -- and the faults: a connection that closes at a READ or a READDIR (a new session,
// the operation again; without a connector an error and the session ended), READs that answer
// half (asked again), a WRITE that fails (the session goes on) or is stored by half, an answer
// to no request, a packet over the limit, more data than asked, a server without posix-rename
// and fsync; an exclusive write whose connection breaks after its OPEN (written again, its own
// file), a failed WRITE whose connection breaks while the pipeline drains (the session goes), and
// `go` asked before a try that follows new sessions that could not be made.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, Ordering};

use netfs::sftp::proto::{self, codes, open, Attrs, Framer, Name, Reply, Request};
use netfs::sftp::{connector, Sftp, Write};
use netfs::{Error, Retry};

use crate::sftpsrv::{Fault, SftpSrv};
use crate::T;

pub fn quick() -> Retry {
    Retry { attempts: 4, first_ms: 10, max_ms: 40 }
}

/// a client of the test server that makes a new session when a connection breaks
pub fn client(srv: &SftpSrv, retry: Retry) -> Option<Sftp> {
    let port = srv.port;
    let c = connector(move || {
        let s = plat::net::TcpStream::connect(&plat::net::SocketAddr::new(plat::net::IpAddr::LOCALHOST_V4, port), 5000).map_err(|e| Error::Connection(format!("{}", e)))?;
        Ok(alloc::boxed::Box::new(s) as alloc::boxed::Box<dyn netio::Stream>)
    });
    Sftp::connect(c).ok().map(|s| s.with_retry(retry).with_timeout(5000))
}

pub fn run(t: &mut T) {
    codec(t);
    let Some(srv) = SftpSrv::start() else {
        t.check("sftp: the test server starts", false);
        return;
    };
    let Some(c) = client(&srv, quick()) else {
        t.check("sftp: a session", false);
        return;
    };
    files(t, &srv, &c);
    faults(t, &srv, &c);
}

fn codec(t: &mut T) {
    let attrs = Attrs { size: Some(1 << 40), uid_gid: Some((1, 2)), perm: Some(0o100644), times: Some((3, 4)), ext: alloc::vec![(String::from("x@y"), Vec::from(&b"z"[..]))] };
    let reqs = [
        Request::Open { path: String::from("a/b c€"), flags: open::WRITE | open::CREAT | open::EXCL, attrs: attrs.clone() },
        Request::Close { handle: Vec::from(&b"h1"[..]) },
        Request::Read { handle: Vec::from(&b"h"[..]), off: u64::MAX - 5, len: 32768 },
        Request::Write { handle: Vec::from(&b"h"[..]), off: 7, data: Vec::from(&b"data"[..]) },
        Request::Lstat(String::from("l")),
        Request::Fstat(Vec::from(&b"f"[..])),
        Request::Setstat { path: String::from("s"), attrs: Attrs::default() },
        Request::Fsetstat { handle: Vec::from(&b"f"[..]), attrs: attrs.clone() },
        Request::Opendir(String::from(".")),
        Request::Readdir(Vec::from(&b"d"[..])),
        Request::Remove(String::from("r")),
        Request::Mkdir { path: String::from("m"), attrs: Attrs { perm: Some(0o700), ..Attrs::default() } },
        Request::Rmdir(String::from("rd")),
        Request::Realpath(String::from(".")),
        Request::Stat(String::from("st")),
        Request::Rename { from: String::from("a"), to: String::from("b") },
        Request::Extended { name: String::from(proto::EXT_POSIX_RENAME), data: proto::ext_paths("x", "y") },
    ];
    let mut all = true;
    for (i, r) in reqs.iter().enumerate() {
        let p = proto::request(i as u32 + 7, r);
        all &= proto::parse_request(&p[4..]) == Ok((i as u32 + 7, r.clone())) && u32::from_be_bytes([p[0], p[1], p[2], p[3]]) as usize == p.len() - 4;
    }
    t.check("sftp codec: every request through its bytes and back", all);
    let reps = [
        Reply::Status { code: codes::EOF, message: String::from("end") },
        Reply::Handle(Vec::from(&b"h9"[..])),
        Reply::Data(alloc::vec![7u8; 1000]),
        Reply::Name(alloc::vec![Name { name: String::from("a"), long: String::from("-rw a"), attrs: attrs.clone() }, Name::default()]),
        Reply::Attrs(attrs.clone()),
        Reply::Extended(proto::ext_limits((1, 2, 3, 4))),
    ];
    let mut all = true;
    for (i, r) in reps.iter().enumerate() {
        let p = proto::reply(i as u32, r);
        all &= proto::parse_reply(&p[4..]) == Ok((i as u32, r.clone()));
    }
    t.check("sftp codec: every answer through its bytes and back", all);
    t.eq("sftp codec: limits", proto::parse_limits(&proto::ext_limits((1, 2, 3, 4))), Ok((1, 2, 3, 4)));
    let v = proto::version_packet(3, &[(String::from(proto::EXT_FSYNC), Vec::from(&b"1"[..]))]);
    t.eq("sftp codec: VERSION with an extension", proto::parse_version(&v[4..]), Ok((3, alloc::vec![(String::from(proto::EXT_FSYNC), Vec::from(&b"1"[..]))])));
    t.eq("sftp codec: INIT", proto::parse_init(&proto::init(3)[4..]), Ok(3));
    // a framer fed byte by byte
    let mut stream = proto::reply(1, &reps[2]);
    stream.extend(proto::reply(2, &reps[0]));
    let mut f = Framer::new(proto::MAX_PACKET);
    let mut got = Vec::new();
    for b in &stream {
        f.push(core::slice::from_ref(b));
        while let Ok(Some(p)) = f.next() {
            got.push(proto::parse_reply(&p).ok());
        }
    }
    t.check("sftp codec: a framer fed byte by byte", got == [Some((1, reps[2].clone())), Some((2, reps[0].clone()))] && f.pending() == 0);
    let mut f = Framer::new(proto::MAX_PACKET);
    f.push(&((proto::MAX_PACKET + 1) as u32).to_be_bytes());
    t.check("sftp codec: a length over the limit", matches!(f.next(), Err(Error::Protocol(_))));
    // a NAME that claims a million entries in 20 bytes, bytes left over, a packet that ends early
    let mut bad = alloc::vec![proto::NAME, 0, 0, 0, 1];
    bad.extend_from_slice(&1_000_000u32.to_be_bytes());
    bad.extend_from_slice(&[0u8; 12]);
    t.check("sftp codec: a NAME claiming more entries than it holds", matches!(proto::parse_reply(&bad), Err(Error::Protocol(_))));
    // a file name that is not UTF-8: refused, never changed into another name (U+FFFD)
    let mut odd = alloc::vec![proto::NAME, 0, 0, 0, 1, 0, 0, 0, 1];
    for part in [&b"a\xff"[..], &b"x"[..]] {
        odd.extend_from_slice(&(part.len() as u32).to_be_bytes());
        odd.extend_from_slice(part);
    }
    odd.extend_from_slice(&0u32.to_be_bytes());
    t.check("sftp codec: a file name that is not UTF-8 is refused, not changed", matches!(proto::parse_reply(&odd), Err(Error::Protocol(_))));
    // ... and a path of a request too (a server's side), also in posix-rename's paths
    let mut req = alloc::vec![proto::REMOVE, 0, 0, 0, 7];
    req.extend_from_slice(&2u32.to_be_bytes());
    req.extend_from_slice(b"a\xff");
    t.check("sftp codec: a request's path that is not UTF-8 is refused, not changed", matches!(proto::parse_request(&req), Err(Error::Protocol(_))));
    let mut paths = Vec::new();
    for part in [&b"a\xff"[..], &b"b"[..]] {
        paths.extend_from_slice(&(part.len() as u32).to_be_bytes());
        paths.extend_from_slice(part);
    }
    t.check("sftp codec: ... and posix-rename's paths", matches!(proto::parse_ext_paths(&paths), Err(Error::Protocol(_))));
    // a handle is at most 256 bytes; INIT's extensions are whole pairs
    let handle = |n: usize| {
        let mut p = alloc::vec![proto::HANDLE, 0, 0, 0, 9];
        p.extend_from_slice(&(n as u32).to_be_bytes());
        p.extend_from_slice(&alloc::vec![7u8; n]);
        p
    };
    t.check("sftp codec: a handle of 256 bytes taken, one of 257 refused", matches!(proto::parse_reply(&handle(256)), Ok((9, Reply::Handle(_)))) && matches!(proto::parse_reply(&handle(257)), Err(Error::Protocol(_))));
    let init = Vec::from(&proto::init(proto::VERSION)[4..]);
    let mut odd_init = init.clone();
    odd_init.push(1);
    let mut ext_init = init.clone();
    for part in [&b"x@y"[..], &b"1"[..]] {
        ext_init.extend_from_slice(&(part.len() as u32).to_be_bytes());
        ext_init.extend_from_slice(part);
    }
    t.check("sftp codec: an INIT with a stray byte after its version refused, one with a whole extension taken", matches!(proto::parse_init(&odd_init), Err(Error::Protocol(_))) && proto::parse_init(&ext_init) == Ok(proto::VERSION) && proto::parse_init(&init) == Ok(proto::VERSION));
    let mut extra = Vec::from(&proto::reply(3, &reps[1])[4..]);
    extra.push(0);
    t.check("sftp codec: bytes left over", matches!(proto::parse_reply(&extra), Err(Error::Protocol(_))));
    let p = proto::reply(3, &reps[2]);
    t.check("sftp codec: a packet that ends early", matches!(proto::parse_reply(&p[4..p.len() - 1]), Err(Error::Protocol(_))));
    // a STATUS that ends after its code (servers before the draft's message and language)
    let old = [proto::STATUS, 0, 0, 0, 5, 0, 0, 0, 2];
    t.eq("sftp codec: a STATUS without its message", proto::parse_reply(&old), Ok((5, Reply::Status { code: codes::NO_SUCH_FILE, message: String::new() })));
}

fn files(t: &mut T, srv: &SftpSrv, c: &Sftp) {
    t.check("sftp: extensions", c.extensions().is_ok_and(|e| e.iter().any(|n| n == proto::EXT_POSIX_RENAME) && e.iter().any(|n| n == proto::EXT_FSYNC)));
    t.check("sftp: a folder, and again", c.mkdir("a") == Ok(true) && c.mkdir("a") == Ok(false));
    t.check("sftp: a folder whose parent is not there", c.mkdir("x/y").is_err());
    let data: Vec<u8> = (0..100_000u32).map(|i| (i * 11 + i / 13) as u8).collect();
    let syncs = srv.fsyncs();
    t.eq("sftp: a file written in pieces in flight, synced", c.write_file("a/one.bin", &data, Write { exclusive: false, fsync: true }), Ok(true));
    t.check("sftp: ... as sent, one fsync", srv.file("a/one.bin").as_deref() == Some(&data[..]) && srv.fsyncs() == syncs + 1);
    t.eq("sftp: read whole", c.read_file("a/one.bin").ok().flatten(), Some(data.clone()));
    t.eq("sftp: a range across pieces", c.read_range("a/one.bin", 30_000, 40_000).ok(), Some(Vec::from(&data[30_000..70_000])));
    t.eq("sftp: a range past the end is shorter", c.read_range("a/one.bin", 99_990, 100).ok(), Some(Vec::from(&data[99_990..])));
    t.eq("sftp: a range after the end is empty", c.read_range("a/one.bin", 100_000, 10), Ok(Vec::new()));
    t.eq("sftp: a file that is not there", c.read_file("a/none"), Ok(None));
    t.eq("sftp: a range of a file that is not there", c.read_range("a/none", 0, 10), Err(Error::NotFound));
    t.check("sftp: an empty file", c.write_file("a/empty", b"", Write::default()).is_ok() && c.read_file("a/empty") == Ok(Some(Vec::new())));
    t.check("sftp: made exclusively: refused where a file is", c.write_file("a/one.bin", b"x", Write { exclusive: true, fsync: false }).is_err() && srv.file("a/one.bin").as_deref() == Some(&data[..]));
    let st = c.stat("a/one.bin");
    t.check("sftp: stat", st.as_ref().is_ok_and(|a| a.as_ref().is_some_and(|a| a.size == Some(100_000) && a.is_file() && a.mtime().is_some_and(|m| (m - srv.now()).abs() < 5))));
    t.check("sftp: stat of a folder", c.stat("a").is_ok_and(|a| a.is_some_and(|a| a.is_dir())));
    t.eq("sftp: stat of nothing", c.stat("a/none"), Ok(None));
    let odd = "a/b c+d%20€ ü.bin";
    t.check("sftp: a name of any letter", c.write_file(odd, b"odd", Write::default()).is_ok() && c.read_file(odd).ok().flatten().as_deref() == Some(&b"odd"[..]));
    for i in 0..8 {
        let _ = c.write_file(&format!("a/k{}", i), b"k", Write::default());
    }
    let l = c.list("a");
    t.check(&format!("sftp: a listing in several answers ({:?})", l.as_ref().map(|l| l.len())), l.as_ref().is_ok_and(|l| l.len() == 11 && l.iter().any(|n| n.name == "b c+d%20€ ü.bin" && n.attrs.size == Some(3)) && !l.iter().any(|n| n.name == "." || n.name == "..")));
    t.eq("sftp: a folder that is not there", c.list("nothing").map(|l| l.len()), Err(Error::NotFound));
    t.check("sftp: rename onto a free name", c.rename("a/k0", "a/k0b", false).is_ok() && srv.file("a/k0").is_none() && srv.file("a/k0b").is_some());
    t.check("sftp: rename without replacing onto a file: refused", c.rename("a/k1", "a/k0b", false).is_err() && srv.file("a/k1").is_some());
    t.check("sftp: rename replacing (posix-rename)", c.rename("a/k1", "a/k0b", true).is_ok() && srv.file("a/k1").is_none());
    t.eq("sftp: rename of nothing", c.rename("a/none", "a/x", true), Err(Error::NotFound));
    t.check("sftp: remove, and again", c.remove("a/k0b").is_ok() && srv.file("a/k0b").is_none() && c.remove("a/k0b").is_ok());
    t.check("sftp: rmdir", c.mkdir("a/sub") == Ok(true) && c.rmdir("a/sub").is_ok() && c.stat("a/sub") == Ok(None));
    t.check("sftp: realpath", c.realpath("a/./b").is_ok_and(|p| p == "/a/b"));
}

fn faults(t: &mut T, srv: &SftpSrv, c: &Sftp) {
    let data: Vec<u8> = (0..90_000u32).map(|i| (i % 249) as u8).collect();
    let _ = c.mkdir("f");
    let _ = c.write_file("f/obj", &data, Write::default());
    let before = srv.connections();
    srv.fault(Fault::CutRead);
    t.eq("sftp faults: a connection that closes at a READ: a new session, read again", c.read_file("f/obj").ok().flatten(), Some(data.clone()));
    t.check("sftp faults: ... one more connection", srv.connections() == before + 1);
    srv.fault(Fault::CutReaddir);
    t.check("sftp faults: ... at a READDIR too", c.list("f").is_ok_and(|l| l.len() == 1));
    // a folder whose listing names an entry twice (in place of one it leaves out): an error
    let _ = c.write_file("f/obj2", b"2", Write::default());
    srv.fault(Fault::DupEntry);
    let r = c.list("f");
    t.check(&format!("sftp faults: a listing that names an entry twice: an error, not a part of it ({:?})", r.as_ref().err()), matches!(r, Err(Error::Protocol(_))));
    t.check("sftp faults: ... and whole again", c.list("f").is_ok_and(|l| l.len() == 2));
    let _ = c.remove("f/obj2");
    // a write or removal whose caller says no before the first try is not sent
    let p = c.write_file_if("f/stop", b"s", Write::default(), &|| false);
    let x = c.remove_if("f/obj", &|| false);
    t.check(&format!("sftp faults: write_file_if and remove_if whose go says no before the first try: Stopped, nothing done ({:?}, {:?})", p, x), p == Err(Error::Stopped) && x == Err(Error::Stopped) && c.stat("f/stop") == Ok(None) && c.stat("f/obj").is_ok_and(|a| a.is_some()));
    // without a connector: an error, and the session has ended
    if let Ok(s) = srv.stream() {
        if let Ok(single) = Sftp::new(s) {
            srv.fault(Fault::CutRead);
            t.check("sftp faults: without a connector: Connection", matches!(single.read_file("f/obj"), Err(Error::Connection(_))));
            t.check("sftp faults: ... and the session ended", matches!(single.stat("f/obj"), Err(Error::Connection(_))));
        }
    }
    srv.sticky(Fault::ShortRead);
    t.eq("sftp faults: READs that answer half: asked again", c.read_range("f/obj", 1000, 80_000).ok(), Some(Vec::from(&data[1000..81_000])));
    srv.clear();
    srv.fault(Fault::WriteFail);
    t.check("sftp faults: a WRITE that fails", matches!(c.write_file("f/w", &data, Write::default()), Err(Error::Server { status: 4, .. })));
    t.check("sftp faults: ... and the session goes on", c.read_file("f/obj").ok().flatten().as_deref() == Some(&data[..]));
    // an exclusive write whose connection breaks after its OPEN made the file: not written again
    // (with EXCL the file this call made refuses it, and without it the name may by then hold
    // another's file) -- the connection's error, the caller takes a new name; a write that is not
    // exclusive is written again on a new session
    srv.fault(Fault::CutWrite);
    let r = c.write_file("f/excl", &data, Write { exclusive: true, fsync: false });
    t.check(&format!("sftp faults: an exclusive write cut off after its OPEN: not written again, the connection's error ({:?})", r), matches!(r, Err(Error::Connection(_))) && c.stat("f/excl").is_ok_and(|a| a.is_some()));
    t.check("sftp faults: ... and an exclusive write onto a file that is there refused", c.write_file("f/excl", b"x", Write { exclusive: true, fsync: false }).is_err());
    srv.fault(Fault::CutWrite);
    let before = srv.connections();
    let r = c.write_file("f/plain", &data, Write::default());
    t.check(&format!("sftp faults: ... one that is not exclusive: written again on a new session ({:?})", r), r.is_ok() && c.read_file("f/plain").ok().flatten().as_deref() == Some(&data[..]) && srv.connections() == before + 1);
    // a failed WRITE whose connection breaks while the rest of the pipeline is read: the WRITE's
    // error is the answer, and the session is gone -- the next operation runs on a new one
    srv.fault(Fault::WriteFailCut);
    let r = c.write_file("f/wfc", &data, Write::default());
    let before = srv.connections();
    let st = c.stat("f/obj");
    t.check(&format!("sftp faults: a failed WRITE whose connection breaks while the pipeline drains: the WRITE's error, the session dropped ({:?})", r), matches!(r, Err(Error::Server { status: 4, .. })) && st.is_ok_and(|a| a.is_some()) && srv.connections() == before + 1);
    // `go` before every try, also one that follows new sessions that could not be made (they may
    // take long): a removal whose caller says no by then is not sent
    let port = srv.port;
    let calls = Arc::new(AtomicU32::new(0));
    let cc = calls.clone();
    let conn = connector(move || {
        if cc.fetch_add(1, Ordering::SeqCst) == 1 {
            return Err(Error::Connection(String::from("refused once")));
        }
        let s = plat::net::TcpStream::connect(&plat::net::SocketAddr::new(plat::net::IpAddr::LOCALHOST_V4, port), 5000).map_err(|e| Error::Connection(format!("{}", e)))?;
        Ok(alloc::boxed::Box::new(s) as alloc::boxed::Box<dyn netio::Stream>)
    });
    match Sftp::connect(conn).map(|s| s.with_retry(quick()).with_timeout(5000)) {
        Ok(flaky) => {
            let _ = c.write_file("f/victim", b"v", Write::default());
            srv.fault(Fault::RemoveLost);
            // (go says no once the connector was asked a third time: after the session that could
            // not be made, before the one that was -- asked after a session is there, the try is
            // not sent)
            let r = flaky.remove_if("f/victim", &|| calls.load(Ordering::SeqCst) < 3);
            t.check(&format!("sftp faults: go asked before a try after a new session that could not be made: the removal not sent ({:?})", r), matches!(r, Err(Error::Connection(_))) && calls.load(Ordering::SeqCst) == 3 && c.stat("f/victim").is_ok_and(|a| a.is_some()));
            let _ = c.remove("f/victim");
        }
        Err(e) => t.check(&format!("sftp faults: a client with a connector that fails once ({:?})", e), false),
    }
    // go asked once the session is free: a removal that waits for another caller's operation
    // on the session, and whose caller says no meanwhile, is not sent
    if let Some(shared) = client(srv, quick()).map(Arc::new) {
        let _ = c.write_file("f/victim2", b"v", Write::default());
        let allowed = Arc::new(core::sync::atomic::AtomicBool::new(true));
        // (the server holds the READ's answer until it is let go: the session stays busy however
        // the threads are scheduled, and go turns no before it is free)
        srv.hold_slow(true);
        srv.fault(Fault::SlowRead);
        let s1 = shared.clone();
        let reader = plat::thread_spawn(256 * 1024, alloc::boxed::Box::new(move || {
            let _ = s1.read_file("f/obj");
        }));
        let mut busy = false;
        for _ in 0..400 {
            if srv.slow_read_in() {
                busy = true;
                break;
            }
            plat::sleep_ms(5);
        }
        let (s2, a2) = (shared.clone(), allowed.clone());
        let out: Arc<plat::sync::Mutex<Option<netfs::Result<()>>>> = Arc::new(plat::sync::Mutex::new(None));
        let o2 = out.clone();
        let remover = plat::thread_spawn(256 * 1024, alloc::boxed::Box::new(move || {
            *o2.lock() = Some(s2.remove_if("f/victim2", &|| a2.load(Ordering::SeqCst)));
        }));
        // (the remover's time to come to the busy session: only for what a remover that asks go
        // too early would do -- this one cannot go on before the READ is let go)
        plat::sleep_ms(100);
        allowed.store(false, Ordering::SeqCst);
        srv.hold_slow(false);
        let started = busy && reader.is_some() && remover.is_some();
        for th in [reader, remover].into_iter().flatten() {
            th.join();
        }
        let r = out.lock().take();
        t.check(&format!("sftp faults: a removal that waited for a busy session, its go turned no meanwhile: not sent ({:?})", r), started && matches!(r, Some(Err(Error::Stopped))) && c.stat("f/victim2").is_ok_and(|a| a.is_some()));
        let _ = c.remove("f/victim2");
    }
    // a CLOSE whose connection breaks behind another error: the error is the answer, the broken
    // session is dropped (the next operation, a rename not tried again, gets a new one)
    let _ = c.write_file("f/ren-a", b"a", Write::default());
    srv.fault(Fault::WriteFail);
    srv.fault(Fault::CutClose);
    let w = c.write_file("f/wcc", &data, Write::default());
    let before = srv.connections();
    let rn = c.rename("f/ren-a", "f/ren-b", true);
    t.check(&format!("sftp faults: a CLOSE cut off behind a failed WRITE: that error, and the dead session dropped ({:?}, {:?})", w, rn), matches!(w, Err(Error::Server { .. })) && rn.is_ok() && srv.connections() == before + 1);
    let _ = c.remove("f/ren-b");
    // ... and a CLOSE answered with another type than a status: the protocol broken, the session
    // dropped behind the WRITE's error too
    let _ = c.write_file("f/ren-c", b"c", Write::default());
    srv.fault(Fault::WriteFail);
    srv.fault(Fault::CloseWrongType);
    let w = c.write_file("f/wct", &data, Write::default());
    let before = srv.connections();
    let rn = c.rename("f/ren-c", "f/ren-d", true);
    t.check(&format!("sftp faults: a CLOSE answered with ATTRS behind a failed WRITE: that error, the session dropped ({:?}, {:?})", w, rn), matches!(w, Err(Error::Server { .. })) && rn.is_ok() && srv.connections() == before + 1);
    let _ = c.remove("f/ren-d");
    // listings: an empty NAME (no progress), "." twice, a READDIR whose folder is gone after its
    // OPENDIR -- errors, the last one no NotFound (which a caller takes for a missing folder)
    srv.fault(Fault::EmptyName);
    t.check("sftp faults: a READDIR answered with an empty NAME: an error, not a listing that never ends", matches!(c.list("f"), Err(Error::Protocol(_))));
    srv.fault(Fault::DotTwice);
    t.check("sftp faults: a listing naming \".\" twice: an error", matches!(c.list("f"), Err(Error::Protocol(_))));
    srv.fault(Fault::ReaddirGone);
    let r = c.list("f");
    t.check(&format!("sftp faults: a READDIR answered NO_SUCH_FILE after its OPENDIR: an error, not NotFound ({:?})", r.as_ref().err()), matches!(r, Err(Error::Server { status: 2, .. })));
    t.check("sftp faults: ... a folder that is not there is NotFound", matches!(c.list("f/none"), Err(Error::NotFound)));
    // a rename whose caller says no once its session is there: not sent
    let _ = c.write_file("f/rif", b"r", Write::default());
    let r = c.rename_if("f/rif", "f/rif2", true, &|| false);
    t.check(&format!("sftp faults: rename_if whose go says no: Stopped, nothing renamed ({:?})", r), r == Err(Error::Stopped) && c.stat("f/rif").is_ok_and(|a| a.is_some()) && c.stat("f/rif2") == Ok(None));
    let _ = c.remove("f/rif");
    // the server's limits kept, never raised: a write limit of 128 bytes, then a packet limit of
    // 300 bytes (the WRITE's header with its handle counted) -- enforced by the server
    let small: Vec<u8> = (0..1000u32).map(|i| (i % 251) as u8).collect();
    for (lim, what) in [((0u64, 0u64, 128u64), "a write limit of 128 bytes"), ((300, 0, 0), "a packet limit of 300 bytes")] {
        srv.set_limits(lim.0, lim.1, lim.2);
        let lc = client(srv, quick());
        let w = lc.as_ref().map(|l| l.write_file("f/lim", &small, Write::default()));
        let back = lc.as_ref().and_then(|l| l.read_file("f/lim").ok().flatten());
        t.check(&format!("sftp faults: {}: kept, written and read back ({:?})", what, w), matches!(w, Some(Ok(_))) && back.as_deref() == Some(&small[..]));
    }
    srv.set_limits(256 * 1024, 32 * 1024, 32 * 1024);
    let _ = c.remove("f/lim");
    // a failed WRITE whose pipeline drains an answer of another kind (ATTRS for a WRITE): the
    // protocol broken, the session dropped
    srv.fault(Fault::WriteFail);
    srv.fault(Fault::WriteWrongType);
    let w = c.write_file("f/wwt", &data, Write::default());
    let before = srv.connections();
    let st = c.stat("f/obj");
    t.check(&format!("sftp faults: an answer of another kind while a pipeline drains: the WRITE's error, the session dropped ({:?})", w), matches!(w, Err(Error::Server { status: 4, .. })) && st.is_ok_and(|a| a.is_some()) && srv.connections() == before + 1);
    // the size FSTAT names is a hint: a file larger than it is read to its end
    srv.fault(Fault::SmallFstat);
    t.eq("sftp faults: FSTAT naming half the size: the file read to its end", c.read_file("f/obj").ok().flatten(), Some(data.clone()));
    // an exclusive OPEN carried out whose answer was lost: not tried again (with EXCL it would be
    // refused by the file it made) -- the connection's error, the file left
    srv.fault(Fault::CutOpen);
    let r = c.write_file("f/cutopen", b"x", Write { exclusive: true, fsync: false });
    t.check(&format!("sftp faults: an exclusive OPEN whose answer was lost: the connection's error, not a refusal ({:?})", r), matches!(r, Err(Error::Connection(_))) && c.stat("f/cutopen").is_ok_and(|a| a.is_some()));
    let _ = c.remove("f/cutopen");
    // a MKDIR answered with another kind than a status: an error, no STAT taken for an answer
    srv.fault(Fault::MkdirWrongType);
    let r = c.mkdir("f");
    t.check(&format!("sftp faults: a MKDIR answered with ATTRS: a protocol error, not \"there already\" ({:?})", r), matches!(r, Err(Error::Protocol(_))));
    // a server that tells no size of the file written: the write cannot be checked, so it fails
    srv.fault(Fault::NoFstatSize);
    let r = c.write_file("f/nosize", b"abc", Write::default());
    t.check(&format!("sftp faults: FSTAT without the size of the file written: an error ({:?})", r), matches!(r, Err(Error::Server { .. })));
    srv.fault(Fault::ShortStore);
    let r = c.write_file("f/short", b"twelve bytes", Write::default());
    t.check(&format!("sftp faults: a WRITE stored by half is found by its size ({:?})", r), matches!(r, Err(Error::Server { .. })));
    let before = srv.connections();
    srv.fault(Fault::BadId);
    t.check("sftp faults: an answer to no request: a protocol error", matches!(c.stat("f/obj"), Err(Error::Protocol(_))));
    t.check("sftp faults: ... the next operation on a new session", c.stat("f/obj").is_ok_and(|a| a.is_some()) && srv.connections() == before + 1);
    srv.fault(Fault::BigPacket);
    t.check("sftp faults: a packet over the limit", matches!(c.stat("f/obj"), Err(Error::Protocol(_))));
    srv.fault(Fault::LongData);
    t.check("sftp faults: more data than asked", matches!(c.read_range("f/obj", 0, 100), Err(Error::Protocol(_))));
    // a rename is not tried again after a broken connection: one the server carried out whose
    // answer was lost would find its source gone (NotFound)
    let _ = c.write_file("f/r1", b"r", Write::default());
    srv.fault(Fault::RenameDone);
    let r = c.rename("f/r1", "f/r2", true);
    t.check(&format!("sftp faults: a rename done whose answer is lost: the connection's error, not NotFound ({:?})", r), matches!(r, Err(Error::Connection(_))) && srv.file("f/r1").is_none() && srv.file("f/r2").is_some());
    srv.set_extensions(false, false);
    if let Some(plain) = client(srv, quick()) {
        t.check("sftp faults: a server without posix-rename: replacing is refused", matches!(plain.rename("f/obj", "f/w2", true), Err(Error::Server { status: 8, .. })));
        t.eq("sftp faults: ... and without fsync: not synced", plain.write_file("f/w3", b"x", Write { exclusive: false, fsync: true }), Ok(false));
    }
    srv.set_extensions(true, true);
}

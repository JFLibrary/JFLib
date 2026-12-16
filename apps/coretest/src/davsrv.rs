// davsrv -- a small WebDAV server for the checks of netfs::dav and cas::remote::DavStore: a tree
// in memory below /dav/, Basic authentication, OPTIONS (class 1, or 1 and 2), GET with Range,
// HEAD, PUT, MKCOL, DELETE, MOVE (Overwrite: the target removed first, as RFC 4918 9.9.3 says),
// PROPFIND with Depth 0 and 1, LOCK / UNLOCK (exclusive write locks with a timeout, renewed
// with their token; a locked file refuses PUT, DELETE and MOVE without it).  It runs on raw TCP,
// so the faults can break an answer anywhere: a body cut short or without length, a PUT left
// without an answer or stored by half, 503, 500, a range ignored or wrong, a PROPFIND cut short,
// with a file without size or time, an entry outside the folder or below it, an error status,
// a MOVE that fails, answers 503, is cut off after it removed the target or loses its answer
// after it was done (MovePass lets one through, so the next fault hits the MOVE after it), a
// MOVE or DELETE answered 503 while the lock objects go, a DELETE in tmp/ that fails, a PROPFIND
// that leaves the folder itself out, a 416 without its length; a writer that finishes a
// replacement just when tmp/ is listed (on_tmp_list).  Like some servers it can grant locks for less than asked, leave the
// lockdiscovery out of LOCK answers, keep RFC 2518 lock-null resources (Apache mod_dav_fs),
// refuse MKCOL on a folder that is there with 403, answer without Date, redirect a folder asked
// for without its '/'.  Its clock can be put forward, files aged or given a time, locks
// forgotten.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use netio::http::{Headers, Reader};
use netio::Stream;
use plat::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use plat::sync::Mutex;

pub const USER: &str = "anna";
pub const PASSWORD: &str = "dav geheim";
pub const BASE: &str = "/dav/";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// a GET: half the body, then the connection closes
    CutGet,
    /// a GET: no Content-Length, half the body, the connection closes
    NoLength,
    /// a PUT: the connection closes without an answer, nothing is stored
    DropPut,
    /// a PUT: half the body is stored, 201 all the same
    PutShort,
    /// any request: 503
    Busy,
    /// any request: 500
    Down,
    /// a ranged GET: 200 with the whole file
    IgnoreRange,
    /// a ranged GET: 206 for a range one byte later
    WrongRange,
    /// a PROPFIND: the XML ends in the middle
    CutXml,
    /// a PROPFIND: files without getcontentlength (a 404 propstat for it)
    NoSize,
    /// a PROPFIND: files without getlastmodified
    NoTime,
    /// a PROPFIND: an entry outside the folder
    Outside,
    /// a PROPFIND: an entry two levels down
    Deep,
    /// a PROPFIND: an entry with the status 500
    BadStatus,
    /// a PROPFIND: a property block with the status 403
    PropDenied,
    /// a PROPFIND with Depth 1: its last member answered as the one before it (one name twice,
    /// the other left out)
    DupEntry,
    /// a MOVE: 500, nothing moved
    MoveFail,
    /// a MOVE that overwrites: the target removed, then the connection closes
    MoveCrash,
    /// a MOVE: carried out, then the connection closes without an answer
    MoveDone,
    /// a MOVE: 503, nothing moved
    MoveBusy,
    /// a MOVE: carried out as asked (so that the fault after it hits the next MOVE)
    MovePass,
    /// a MOVE: 503, nothing moved, and every lock object removed (somebody took the stale lock)
    MoveLost,
    /// a DELETE of a file that is no lock object: as MoveLost, nothing removed
    DeleteLost,
    /// a PROPFIND with Depth 1: the folder itself left out of the answer
    NoSelf,
    /// a DELETE of a file in tmp/: 500, nothing removed
    DeleteFailTmp,
    /// a ranged GET: 416 without Content-Range, also for a range inside the file
    No416Length,
    /// a DELETE of a file that is no lock object: 202 Accepted, nothing removed
    DeleteAccepted,
    /// a PROPFIND with Depth 1: the folder's own resourcetype in a 404 property block (its href
    /// still ends with '/')
    SelfUntyped,
    /// a PROPFIND: every 200 property block's status written "HTTP/1.1 2xx Broken"
    BadStatusCode,
    /// a PROPFIND: one more entry with an absolute href of another server (its path inside the
    /// base)
    ForeignHref,
    /// a LOCK (new or renewed): the lockdiscovery names another token
    OtherToken,
    /// a renewal of a LOCK: 503, nothing renewed (counted: lock_renewals)
    LockBusy,
    /// a PUT of a file that is no lock object: 503, nothing stored, every lock object removed
    PutLost,
    /// a MOVE: the hook runs first, then the MOVE as asked
    MoveHook,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Op {
    Get,
    Put,
    /// a PROPFIND with Depth 0
    Propfind,
    /// a PROPFIND with Depth 1 (a listing)
    List,
    Move,
    /// a DELETE of anything but a lock object
    Delete,
    /// a PUT of anything but a lock object
    PutNoLock,
    Lock,
    Other,
}

impl Fault {
    fn fits(self, op: Op, ranged: bool) -> bool {
        match self {
            Fault::CutGet | Fault::NoLength => op == Op::Get,
            Fault::DropPut | Fault::PutShort => op == Op::Put || op == Op::PutNoLock,
            Fault::Busy | Fault::Down => true,
            Fault::IgnoreRange | Fault::WrongRange => op == Op::Get && ranged,
            Fault::CutXml | Fault::NoSize | Fault::NoTime | Fault::Outside | Fault::Deep | Fault::BadStatus | Fault::PropDenied => op == Op::Propfind || op == Op::List,
            // (faults of a listing: a PROPFIND with Depth 0 leaves them for the next listing)
            Fault::DupEntry | Fault::NoSelf | Fault::SelfUntyped => op == Op::List,
            Fault::MoveFail | Fault::MoveCrash | Fault::MoveDone | Fault::MoveBusy | Fault::MovePass | Fault::MoveLost => op == Op::Move,
            Fault::DeleteLost | Fault::DeleteFailTmp | Fault::DeleteAccepted => op == Op::Delete,
            Fault::BadStatusCode | Fault::ForeignHref => op == Op::Propfind || op == Op::List,
            Fault::OtherToken | Fault::LockBusy => op == Op::Lock,
            Fault::PutLost => op == Op::PutNoLock,
            Fault::MoveHook => op == Op::Move,
            Fault::No416Length => op == Op::Get && ranged,
        }
    }
}

struct Node {
    dir: bool,
    data: Vec<u8>,
    mtime: i64,
}

struct DavLock {
    token: String,
    until: i64,
}

struct Shared {
    /// paths below BASE without '/' at either end ("" is the base, always there)
    nodes: Mutex<BTreeMap<String, Node>>,
    locks: Mutex<BTreeMap<String, DavLock>>,
    class2: AtomicBool,
    clock: Mutex<i64>,
    once: Mutex<Vec<Fault>>,
    sticky: Mutex<Vec<Fault>>,
    stop: AtomicBool,
    requests: AtomicU32,
    /// renewals of a LOCK asked for (LockBusy ones too)
    lock_renewals: AtomicU32,
    /// what MoveHook runs (once)
    hook: Mutex<Option<Box<dyn Fn() + Send>>>,
    /// hrefs as absolute URLs (else paths)
    abs_href: AtomicBool,
    port: Mutex<u16>,
    /// answers without Date
    no_date: AtomicBool,
    /// a lock is granted for this many seconds at most (nginx's dav-ext keeps its own timeout)
    grant: Mutex<Option<i64>>,
    /// LOCK answers without their lockdiscovery (the time granted not said)
    no_discovery: AtomicBool,
    /// a LOCK on a name that is not there makes an RFC 2518 lock-null resource (Apache
    /// mod_dav_fs): PROPFIND without size or time, gone with its lock, a file once written
    locknull: AtomicBool,
    nulls: Mutex<BTreeSet<String>>,
    /// MKCOL on a folder that is there: 403 (a share whose parent the user may not write in)
    mkcol_denied: AtomicBool,
    /// a folder asked for without its '/' is answered with a redirect (as most servers do)
    redirect_dirs: AtomicBool,
    /// (from, to, gone): when tmp/ of a folder is listed next, `from` is moved to `to` and `gone`
    /// removed first -- a writer that finishes a replacement just then
    on_tmp_list: Mutex<Option<(String, String, String)>>,
    /// the next listing of a tmp/ folder first removes every lock object (somebody took the lock)
    lose_on_tmp_list: AtomicBool,
    /// PROPFIND faults only for paths that start with this
    fault_path: Mutex<Option<String>>,
}

/// the server; stopped when dropped
pub struct DavSrv {
    pub port: u16,
    st: Arc<Shared>,
}

impl DavSrv {
    pub fn start() -> Option<DavSrv> {
        DavSrv::start_on(0)
    }

    pub fn start_on(port: u16) -> Option<DavSrv> {
        let l = TcpListener::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, port)).ok()?;
        let port = l.local_addr().ok()?.port;
        let mut nodes = BTreeMap::new();
        nodes.insert(String::new(), Node { dir: true, data: Vec::new(), mtime: 0 });
        let st = Arc::new(Shared {
            nodes: Mutex::new(nodes),
            locks: Mutex::new(BTreeMap::new()),
            class2: AtomicBool::new(true),
            clock: Mutex::new(0),
            once: Mutex::new(Vec::new()),
            sticky: Mutex::new(Vec::new()),
            stop: AtomicBool::new(false),
            requests: AtomicU32::new(0),
            lock_renewals: AtomicU32::new(0),
            hook: Mutex::new(None),
            abs_href: AtomicBool::new(false),
            port: Mutex::new(port),
            no_date: AtomicBool::new(false),
            grant: Mutex::new(None),
            no_discovery: AtomicBool::new(false),
            locknull: AtomicBool::new(false),
            nulls: Mutex::new(BTreeSet::new()),
            mkcol_denied: AtomicBool::new(false),
            redirect_dirs: AtomicBool::new(false),
            on_tmp_list: Mutex::new(None),
            lose_on_tmp_list: AtomicBool::new(false),
            fault_path: Mutex::new(None),
        });
        let s2 = st.clone();
        plat::thread_spawn(64 * 1024, Box::new(move || {
            while !s2.stop.load(Ordering::SeqCst) {
                let Ok(Some((c, _))) = l.accept_timeout(100) else { continue };
                let s3 = s2.clone();
                let _ = plat::thread_spawn(256 * 1024, Box::new(move || serve(&s3, c)));
            }
        }))?;
        Some(DavSrv { port, st })
    }

    /// "http://127.0.0.1:PORT/dav/"
    pub fn base(&self) -> String {
        format!("http://127.0.0.1:{}{}", self.port, BASE)
    }

    pub fn fault(&self, f: Fault) {
        self.st.once.lock().push(f);
    }

    pub fn sticky(&self, f: Fault) {
        self.st.sticky.lock().push(f);
    }

    pub fn clear(&self) {
        self.st.once.lock().clear();
        self.st.sticky.lock().clear();
    }

    pub fn faults_used(&self) -> bool {
        self.st.once.lock().is_empty()
    }

    /// class 2 (locks) in OPTIONS, or class 1 only
    pub fn set_class2(&self, on: bool) {
        self.st.class2.store(on, Ordering::SeqCst);
    }

    pub fn set_abs_href(&self, on: bool) {
        self.st.abs_href.store(on, Ordering::SeqCst);
    }

    /// answers with or without the Date header
    pub fn set_date(&self, on: bool) {
        self.st.no_date.store(!on, Ordering::SeqCst);
    }

    /// locks granted (and renewed) for this many seconds at most, whatever is asked (None: as asked)
    pub fn set_grant(&self, max_s: Option<i64>) {
        *self.st.grant.lock() = max_s;
    }

    /// LOCK answers with or without their lockdiscovery
    pub fn set_discovery(&self, on: bool) {
        self.st.no_discovery.store(!on, Ordering::SeqCst);
    }

    /// a LOCK on a name that is not there makes a lock-null resource (as Apache mod_dav_fs)
    pub fn set_locknull(&self, on: bool) {
        self.st.locknull.store(on, Ordering::SeqCst);
    }

    /// MKCOL on a folder that is there answers 403 instead of 405
    /// the next listing of a tmp/ folder first moves `from` to `to` and removes `gone` (a writer
    /// finishing a replacement between a reader's two looks)
    pub fn on_tmp_list(&self, from: &str, to: &str, gone: &str) {
        *self.st.on_tmp_list.lock() = Some((String::from(from), String::from(to), String::from(gone)));
    }

    /// the next listing of a tmp/ folder removes every lock object first
    pub fn lose_on_tmp_list(&self) {
        self.st.lose_on_tmp_list.store(true, Ordering::SeqCst);
    }

    /// PROPFIND faults only for paths starting with `p` (None: every PROPFIND)
    pub fn set_fault_path(&self, p: Option<&str>) {
        *self.st.fault_path.lock() = p.map(String::from);
    }

    /// a folder asked for without its '/' answered with 301 to the name with it
    pub fn set_redirect_dirs(&self, on: bool) {
        self.st.redirect_dirs.store(on, Ordering::SeqCst);
    }

    pub fn set_mkcol_denied(&self, on: bool) {
        self.st.mkcol_denied.store(on, Ordering::SeqCst);
    }

    pub fn set_clock(&self, ahead_s: i64) {
        *self.st.clock.lock() = ahead_s;
    }

    pub fn now(&self) -> i64 {
        now(&self.st)
    }

    /// renewals of a LOCK asked for so far
    pub fn lock_renewals(&self) -> u32 {
        self.st.lock_renewals.load(Ordering::SeqCst)
    }

    /// what MoveHook runs (once)
    pub fn set_hook(&self, f: Box<dyn Fn() + Send>) {
        *self.st.hook.lock() = Some(f);
    }

    pub fn requests(&self) -> u32 {
        self.st.requests.load(Ordering::SeqCst)
    }

    /// the files (not folders) below a path
    pub fn files(&self, under: &str) -> Vec<String> {
        let u = under.trim_matches('/');
        self.st.nodes.lock().iter().filter(|(p, n)| !n.dir && (u.is_empty() || p.starts_with(&format!("{}/", u)))).map(|(p, _)| p.clone()).collect()
    }

    pub fn file(&self, path: &str) -> Option<Vec<u8>> {
        self.st.nodes.lock().get(path.trim_matches('/')).filter(|n| !n.dir).map(|n| n.data.clone())
    }

    /// a file behind the client's back (its folders made)
    pub fn set_file(&self, path: &str, data: &[u8]) {
        let p = path.trim_matches('/');
        let t = self.now();
        let mut nodes = self.st.nodes.lock();
        let mut at = String::new();
        for part in p.split('/').collect::<Vec<_>>().split_last().map(|(_, d)| d.to_vec()).unwrap_or_default() {
            if !at.is_empty() {
                at.push('/');
            }
            at.push_str(part);
            nodes.entry(at.clone()).or_insert(Node { dir: true, data: Vec::new(), mtime: t });
        }
        nodes.insert(String::from(p), Node { dir: false, data: Vec::from(data), mtime: t });
    }

    pub fn remove(&self, path: &str) {
        self.st.nodes.lock().remove(path.trim_matches('/'));
    }

    /// a file's time, seconds since 1970 by the server's clock
    pub fn set_mtime(&self, path: &str, t: i64) {
        if let Some(n) = self.st.nodes.lock().get_mut(path.trim_matches('/')) {
            n.mtime = t;
        }
    }

    pub fn age(&self, path: &str, secs: i64) {
        let t = self.now() - secs;
        if let Some(n) = self.st.nodes.lock().get_mut(path.trim_matches('/')) {
            n.mtime = t;
        }
    }

    /// the server forgets every lock (a restart without a lock database)
    pub fn forget_locks(&self) {
        self.st.locks.lock().clear();
    }

    pub fn locked(&self, path: &str) -> bool {
        let t = self.now();
        self.st.locks.lock().get(path.trim_matches('/')).is_some_and(|l| l.until > t)
    }
}

impl Drop for DavSrv {
    fn drop(&mut self) {
        self.st.stop.store(true, Ordering::SeqCst);
    }
}

fn now(st: &Shared) -> i64 {
    plat::unix_time_ns().div_euclid(1_000_000_000) + *st.clock.lock()
}

fn fault_for(st: &Shared, op: Op, ranged: bool) -> Option<Fault> {
    let mut once = st.once.lock();
    if let Some(i) = once.iter().position(|f| f.fits(op, ranged)) {
        return Some(once.remove(i));
    }
    st.sticky.lock().iter().copied().find(|f| f.fits(op, ranged))
}

fn write(s: &TcpStream, st: &Shared, status: u16, headers: &[(&str, String)], body: &[u8], head_only: bool) -> bool {
    let mut out = format!("HTTP/1.1 {} {}\r\n", status, netio::http::reason(status));
    if !st.no_date.load(Ordering::SeqCst) {
        out.push_str(&format!("Date: {}\r\n", netpkt::http::http_date(now(st))));
    }
    out.push_str("Server: coretest-dav\r\n");
    if !headers.iter().any(|(n, _)| n.eq_ignore_ascii_case("content-length")) {
        out.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    for (n, v) in headers {
        out.push_str(&format!("{}: {}\r\n", n, v));
    }
    out.push_str("\r\n");
    let mut all = out.into_bytes();
    if !head_only {
        all.extend_from_slice(body);
    }
    s.write_all(&all).is_ok()
}

fn plain(s: &TcpStream, st: &Shared, status: u16, head_only: bool) -> bool {
    write(s, st, status, &[], b"", head_only)
}

fn serve(st: &Shared, s: TcpStream) {
    s.set_timeouts(Some(30_000), Some(30_000));
    let mut rd = Reader::new(&s);
    loop {
        let Ok((start, h)) = rd.head() else { return };
        let Ok(body) = rd.body(&h, 512 << 20, false) else { return };
        st.requests.fetch_add(1, Ordering::SeqCst);
        let mut parts = start.split(' ');
        let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or("/"));
        if !answer(st, &s, method, target, &h, &body) || h.has_token("connection", "close") {
            return;
        }
    }
}

// the path below BASE of a request target or a Destination URL (None: outside)
fn rel_of(target: &str) -> Option<String> {
    let t = match target.split_once("://") {
        Some((_, rest)) => rest.find('/').map_or("/", |i| &rest[i..]),
        None => target,
    };
    let (path, _) = netio::url::split_target(t);
    let p = netio::url::percent_decode(path, false);
    let rel = p.strip_prefix(BASE).or_else(|| (p == BASE.trim_end_matches('/')).then_some(""))?;
    Some(String::from(rel.trim_matches('/')))
}

fn parent(p: &str) -> &str {
    p.rsplit_once('/').map_or("", |(d, _)| d)
}

// the token of an If header "(<token>)" or a Lock-Token "<token>"
fn token_in(v: Option<&str>) -> Option<String> {
    let v = v?;
    let a = v.find('<')? + 1;
    let b = a + v[a..].find('>')?;
    Some(String::from(&v[a..b]))
}

// whether a write to `p` is kept out by a lock the request does not name
fn kept_out(st: &Shared, p: &str, h: &Headers) -> bool {
    let t = now(st);
    let mut locks = st.locks.lock();
    locks.retain(|_, l| l.until > t);
    locks.get(p).is_some_and(|l| token_in(h.get("if")).as_deref() != Some(l.token.as_str()))
}

fn answer(st: &Shared, s: &TcpStream, method: &str, target: &str, h: &Headers, body: &[u8]) -> bool {
    let head_only = method == "HEAD";
    let want = format!("Basic {}", crypto::b64::encode(format!("{}:{}", USER, PASSWORD).as_bytes()));
    if h.get("authorization") != Some(want.as_str()) {
        return write(s, st, 401, &[("WWW-Authenticate", String::from("Basic realm=\"coretest\""))], b"", head_only);
    }
    let Some(p) = rel_of(target) else { return plain(s, st, 404, head_only) };
    let range = h.get("range");
    // (a PROPFIND outside the fault's path, where one is set, takes none of the PROPFIND faults:
    // they wait for one inside it)
    let outside = st.fault_path.lock().as_deref().is_some_and(|fp| !p.starts_with(fp));
    let op = match method {
        "GET" => Op::Get,
        "PUT" if !p.contains("/locks/") => Op::PutNoLock,
        "PUT" => Op::Put,
        "PROPFIND" if outside => Op::Other,
        "PROPFIND" if h.get("depth").map(str::trim) == Some("1") => Op::List,
        "PROPFIND" => Op::Propfind,
        "MOVE" => Op::Move,
        "LOCK" => Op::Lock,
        "DELETE" if !p.contains("/locks/") => Op::Delete,
        _ => Op::Other,
    };
    let fault = fault_for(st, op, range.is_some());
    match fault {
        Some(Fault::Busy) => return plain(s, st, 503, head_only),
        Some(Fault::Down) => return plain(s, st, 500, head_only),
        Some(Fault::DropPut) => return false,
        Some(Fault::PutLost) => {
            st.nodes.lock().retain(|k, n| n.dir || !k.contains("/locks/"));
            return plain(s, st, 503, false);
        }
        Some(Fault::MoveHook) => {
            let hook = st.hook.lock().take();
            if let Some(h) = hook {
                h();
            }
        }
        Some(Fault::MoveLost) | Some(Fault::DeleteLost) => {
            st.nodes.lock().retain(|k, n| n.dir || !k.contains("/locks/"));
            return plain(s, st, 503, false);
        }
        _ => {}
    }
    // (a folder without its '/': where the server redirects, it does so for any method)
    if st.redirect_dirs.load(Ordering::SeqCst) && !p.is_empty() && !netio::url::split_target(target).0.ends_with('/') && st.nodes.lock().get(&p).is_some_and(|n| n.dir) {
        return write(s, st, 301, &[("Location", format!("{}{}/", BASE, p))], b"", head_only);
    }
    let t = now(st);
    match method {
        "OPTIONS" => {
            let dav = if st.class2.load(Ordering::SeqCst) { "1, 2" } else { "1" };
            write(s, st, 200, &[("DAV", String::from(dav)), ("Allow", String::from("OPTIONS, GET, HEAD, PUT, DELETE, MKCOL, MOVE, PROPFIND, LOCK, UNLOCK"))], b"", false)
        }
        "GET" | "HEAD" => {
            let found = st.nodes.lock().get(&p).map(|n| (n.dir, n.data.clone(), n.mtime));
            let Some((dir, data, mtime)) = found else { return plain(s, st, 404, head_only) };
            if dir {
                return write(s, st, 200, &[("Content-Type", String::from("text/html"))], b"<html></html>", head_only);
            }
            let common = [("Last-Modified", netpkt::http::http_date(mtime)), ("ETag", etag(&data)), ("Accept-Ranges", String::from("bytes"))];
            if let (Some(r), "GET", true) = (range, method, fault != Some(Fault::IgnoreRange)) {
                let Some((a, b)) = r.strip_prefix("bytes=").and_then(|x| x.split_once('-')) else { return plain(s, st, 400, false) };
                let (Ok(a), Ok(b)) = (a.parse::<u64>(), b.parse::<u64>()) else { return plain(s, st, 400, false) };
                if fault == Some(Fault::No416Length) {
                    return write(s, st, 416, &[], b"", false);
                }
                if a >= data.len() as u64 {
                    return write(s, st, 416, &[("Content-Range", format!("bytes */{}", data.len()))], b"", false);
                }
                let shift = if fault == Some(Fault::WrongRange) { 1 } else { 0 };
                let a = (a + shift).min(data.len() as u64 - 1) as usize;
                let b = (b as usize).min(data.len() - 1).max(a);
                let mut hs = Vec::from(common);
                hs.push(("Content-Range", format!("bytes {}-{}/{}", a, b, data.len())));
                if fault == Some(Fault::CutGet) {
                    hs.push(("Content-Length", format!("{}", b + 1 - a)));
                    let _ = write(s, st, 206, &hs, &data[a..a + (b + 1 - a) / 2], false);
                    return false;
                }
                if fault == Some(Fault::NoLength) {
                    let head = format!("HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {}-{}/{}\r\nConnection: close\r\n\r\n", a, b, data.len());
                    let _ = s.write_all(head.as_bytes());
                    let _ = s.write_all(&data[a..a + (b + 1 - a) / 2]);
                    return false;
                }
                return write(s, st, 206, &hs, &data[a..=b], false);
            }
            match fault {
                Some(Fault::CutGet) => {
                    let _ = write(s, st, 200, &[("Content-Length", format!("{}", data.len()))], &data[..data.len() / 2], false);
                    false
                }
                Some(Fault::NoLength) => {
                    let head = format!("HTTP/1.1 200 OK\r\nDate: {}\r\nConnection: close\r\n\r\n", netpkt::http::http_date(t));
                    let _ = s.write_all(head.as_bytes());
                    let _ = s.write_all(&data[..data.len() / 2]);
                    false
                }
                _ => write(s, st, 200, &common, &data, head_only),
            }
        }
        "PUT" => {
            if kept_out(st, &p, h) {
                return plain(s, st, 423, false);
            }
            let mut nodes = st.nodes.lock();
            if !nodes.get(parent(&p)).is_some_and(|n| n.dir) || p.is_empty() {
                return plain(s, st, 409, false);
            }
            if nodes.get(&p).is_some_and(|n| n.dir) {
                return plain(s, st, 405, false);
            }
            let data = if fault == Some(Fault::PutShort) { &body[..body.len() / 2] } else { body };
            st.nulls.lock().remove(&p);
            let had = nodes.insert(p, Node { dir: false, data: Vec::from(data), mtime: t }).is_some();
            drop(nodes);
            plain(s, st, if had { 204 } else { 201 }, false)
        }
        "MKCOL" => {
            let mut nodes = st.nodes.lock();
            if nodes.contains_key(&p) {
                return plain(s, st, if st.mkcol_denied.load(Ordering::SeqCst) { 403 } else { 405 }, false);
            }
            if !nodes.get(parent(&p)).is_some_and(|n| n.dir) {
                return plain(s, st, 409, false);
            }
            nodes.insert(p, Node { dir: true, data: Vec::new(), mtime: t });
            drop(nodes);
            plain(s, st, 201, false)
        }
        "DELETE" => {
            if fault == Some(Fault::DeleteFailTmp) && (p.contains("/tmp/") || p.starts_with("tmp/")) {
                return plain(s, st, 500, false);
            }
            if fault == Some(Fault::DeleteAccepted) {
                return plain(s, st, 202, false);
            }
            if kept_out(st, &p, h) {
                return plain(s, st, 423, false);
            }
            let mut nodes = st.nodes.lock();
            if p.is_empty() || !nodes.contains_key(&p) {
                return plain(s, st, 404, false);
            }
            let sub = format!("{}/", p);
            nodes.retain(|k, _| *k != p && !k.starts_with(&sub));
            drop(nodes);
            plain(s, st, 204, false)
        }
        "MOVE" => {
            if fault == Some(Fault::MoveFail) {
                return plain(s, st, 500, false);
            }
            if fault == Some(Fault::MoveBusy) {
                return plain(s, st, 503, false);
            }
            let Some(dest) = h.get("destination").and_then(rel_of) else { return plain(s, st, 502, false) };
            // (a folder is never moved here: refused, nothing changed -- rather than a MOVE that
            // would leave what is in it behind)
            if st.nodes.lock().get(&p).is_some_and(|n| n.dir) {
                return plain(s, st, 403, false);
            }
            let overwrite = h.get("overwrite").map(|o| o.trim()) != Some("F");
            if kept_out(st, &p, h) || kept_out(st, &dest, h) {
                return plain(s, st, 423, false);
            }
            let mut nodes = st.nodes.lock();
            let Some(node) = nodes.remove(&p) else { return plain(s, st, 404, false) };
            if !nodes.get(parent(&dest)).is_some_and(|n| n.dir) {
                nodes.insert(p, node);
                return plain(s, st, 409, false);
            }
            let existed = nodes.contains_key(&dest);
            if existed && !overwrite {
                nodes.insert(p, node);
                return plain(s, st, 412, false);
            }
            if existed {
                // RFC 4918 9.9.3: the target is removed first
                nodes.remove(&dest);
                if fault == Some(Fault::MoveCrash) {
                    nodes.insert(p, node);
                    return false;
                }
            }
            nodes.insert(dest, node);
            drop(nodes);
            if fault == Some(Fault::MoveDone) {
                return false;
            }
            plain(s, st, if existed { 204 } else { 201 }, false)
        }
        "PROPFIND" => propfind(st, s, &p, h, fault),
        "LOCK" => {
            let timeout = h.get("timeout").and_then(|v| v.trim().strip_prefix("Second-")).and_then(|n| n.parse::<i64>().ok()).unwrap_or(600).min(86_400);
            let timeout = st.grant.lock().map_or(timeout, |g| timeout.min(g));
            // (the answer's lockdiscovery, or none when the server is told to leave it out)
            let quiet = st.no_discovery.load(Ordering::SeqCst);
            let disc = |tok: &str| if quiet { String::new() } else { lockdiscovery(tok, timeout) };
            let mut locks = st.locks.lock();
            locks.retain(|_, l| l.until > t);
            if let Some(tok) = token_in(h.get("if")) {
                // a renewal
                st.lock_renewals.fetch_add(1, Ordering::SeqCst);
                if fault == Some(Fault::LockBusy) {
                    return plain(s, st, 503, false);
                }
                let disc = |t: &str| if fault == Some(Fault::OtherToken) { disc("opaquelocktoken:another") } else { disc(t) };
                return match locks.get_mut(&p) {
                    Some(l) if l.token == tok => {
                        l.until = t + timeout;
                        drop(locks);
                        write(s, st, 200, &[("Content-Type", String::from("application/xml"))], disc(&tok).as_bytes(), false)
                    }
                    _ => plain(s, st, 412, false),
                };
            }
            if locks.contains_key(&p) {
                return plain(s, st, 423, false);
            }
            let created = {
                let mut nodes = st.nodes.lock();
                if !nodes.get(parent(&p)).is_some_and(|n| n.dir) {
                    return plain(s, st, 409, false);
                }
                let had = nodes.contains_key(&p);
                if !had {
                    nodes.insert(p.clone(), Node { dir: false, data: Vec::new(), mtime: t });
                    if st.locknull.load(Ordering::SeqCst) {
                        st.nulls.lock().insert(p.clone());
                    }
                }
                !had
            };
            let tok = format!("opaquelocktoken:{}", crypto::hex(&plat::random_bytes::<16>()));
            locks.insert(p, DavLock { token: tok.clone(), until: t + timeout });
            drop(locks);
            let shown = if fault == Some(Fault::OtherToken) { String::from("opaquelocktoken:another") } else { tok.clone() };
            write(s, st, if created { 201 } else { 200 }, &[("Lock-Token", format!("<{}>", tok)), ("Content-Type", String::from("application/xml"))], disc(&shown).as_bytes(), false)
        }
        "UNLOCK" => {
            let tok = token_in(h.get("lock-token"));
            let mut locks = st.locks.lock();
            match locks.get(&p) {
                Some(l) if Some(&l.token) == tok.as_ref() => {
                    locks.remove(&p);
                    drop(locks);
                    // (a lock-null resource goes with its lock -- under the nodes' lock, as a PUT
                    // writes, so a PUT in between is not removed with it)
                    {
                        let mut nodes = st.nodes.lock();
                        if st.nulls.lock().remove(&p) {
                            nodes.remove(&p);
                        }
                    }
                    plain(s, st, 204, false)
                }
                _ => plain(s, st, 409, false),
            }
        }
        _ => plain(s, st, 405, head_only),
    }
}

fn etag(data: &[u8]) -> String {
    // (cheap: a server's ETag only has to change with the content, and these are not compared)
    let head = &data[..data.len().min(64)];
    format!("\"{:x}-{}\"", data.len(), crypto::hex(&crypto::sha256(head))[..16].to_ascii_lowercase())
}

fn esc(s: &str) -> String {
    formats::xml::escape(s).unwrap_or_default()
}

fn lockdiscovery(tok: &str, timeout: i64) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<D:prop xmlns:D=\"DAV:\"><D:lockdiscovery><D:activelock><D:locktype><D:write/></D:locktype><D:lockscope><D:exclusive/></D:lockscope><D:depth>0</D:depth><D:timeout>Second-{}</D:timeout><D:locktoken><D:href>{}</D:href></D:locktoken></D:activelock></D:lockdiscovery></D:prop>",
        timeout,
        esc(tok)
    )
}

fn propfind(st: &Shared, s: &TcpStream, p: &str, h: &Headers, fault: Option<Fault>) -> bool {
    let depth = h.get("depth").map(|d| d.trim()).unwrap_or("infinity");
    if depth != "0" && depth != "1" {
        return plain(s, st, 403, false);
    }
    // (the listing of tmp/ only, Depth 1 -- not a stat of it)
    if (p == "tmp" || p.ends_with("/tmp")) && depth == "1" {
        if st.lose_on_tmp_list.swap(false, Ordering::SeqCst) {
            st.nodes.lock().retain(|k, n| n.dir || !k.contains("/locks/"));
        }
        if let Some((from, to, gone)) = st.on_tmp_list.lock().take() {
            let mut nodes = st.nodes.lock();
            nodes.remove(&gone);
            if let Some(n) = nodes.remove(&from) {
                nodes.insert(to, n);
            }
        }
    }
    let nulls = st.nulls.lock().clone();
    let nodes = st.nodes.lock();
    let Some(me) = nodes.get(p) else { return plain(s, st, 404, false) };
    let mut list: Vec<(String, bool, u64, i64, String)> = alloc::vec![(String::from(p), me.dir, me.data.len() as u64, me.mtime, etag(&me.data))];
    if fault == Some(Fault::NoSelf) && depth == "1" {
        list.clear();
    }
    if depth == "1" && me.dir {
        let sub = if p.is_empty() { String::new() } else { format!("{}/", p) };
        for (k, n) in nodes.range(sub.clone()..) {
            let Some(rest) = k.strip_prefix(&sub) else { break };
            if rest.is_empty() || rest.contains('/') {
                continue;
            }
            list.push((k.clone(), n.dir, n.data.len() as u64, n.mtime, etag(&n.data)));
        }
    }
    if fault == Some(Fault::DupEntry) && list.len() >= 3 {
        let n = list.len();
        list[n - 1] = list[n - 2].clone();
    }
    drop(nodes);
    let port = *st.port.lock();
    let href = |path: &str, dir: bool| {
        let mut x = format!("{}{}", BASE, netfs::sigv4::uri_encode(path, true));
        if dir && !path.is_empty() {
            x.push('/');
        }
        if st.abs_href.load(Ordering::SeqCst) { format!("http://127.0.0.1:{}{}", port, x) } else { x }
    };
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<D:multistatus xmlns:D=\"DAV:\">\n");
    let ok_status = if fault == Some(Fault::BadStatusCode) { "HTTP/1.1 2xx Broken" } else { "HTTP/1.1 200 OK" };
    let untyped = |path: &str| fault == Some(Fault::SelfUntyped) && path == p;
    let entry = |x: &mut String, path: &str, dir: bool, size: u64, mtime: i64, tag: &str| {
        x.push_str(&format!("  <D:response>\n    <D:href>{}</D:href>\n    <D:propstat>\n      <D:prop>\n", esc(&href(path, dir))));
        if dir && untyped(path) {
            // (its resourcetype in a 404 block below)
        } else if dir {
            x.push_str("        <D:resourcetype><D:collection/></D:resourcetype>\n");
        } else if nulls.contains(path) {
            // a lock-null resource (RFC 2518 7.4, as Apache mod_dav_fs answers): no size, no time
            x.push_str("        <D:resourcetype/>\n");
        } else {
            x.push_str("        <D:resourcetype/>\n");
            if fault != Some(Fault::NoSize) {
                x.push_str(&format!("        <D:getcontentlength>{}</D:getcontentlength>\n", size));
            }
            if fault != Some(Fault::NoTime) {
                x.push_str(&format!("        <D:getlastmodified>{}</D:getlastmodified>\n", netpkt::http::http_date(mtime)));
            }
            x.push_str(&format!("        <D:getetag>{}</D:getetag>\n", esc(tag)));
        }
        x.push_str(&format!("      </D:prop>\n      <D:status>{}</D:status>\n    </D:propstat>\n", ok_status));
        if dir && untyped(path) {
            x.push_str("    <D:propstat><D:prop><D:resourcetype/></D:prop><D:status>HTTP/1.1 404 Not Found</D:status></D:propstat>\n");
        }
        if !dir && nulls.contains(path) {
            x.push_str("    <D:propstat><D:prop><D:getcontentlength/><D:getlastmodified/><D:getetag/></D:prop><D:status>HTTP/1.1 404 Not Found</D:status></D:propstat>\n");
        }
        if !dir && fault == Some(Fault::NoSize) {
            x.push_str("    <D:propstat><D:prop><D:getcontentlength/></D:prop><D:status>HTTP/1.1 404 Not Found</D:status></D:propstat>\n");
        }
        if fault == Some(Fault::PropDenied) {
            x.push_str("    <D:propstat><D:prop><D:getetag/></D:prop><D:status>HTTP/1.1 403 Forbidden</D:status></D:propstat>\n");
        }
        x.push_str("  </D:response>\n");
    };
    for (path, dir, size, mtime, tag) in &list {
        entry(&mut x, path, *dir, *size, *mtime, tag);
    }
    match fault {
        Some(Fault::Outside) => x.push_str("  <D:response><D:href>/elsewhere/x</D:href><D:propstat><D:prop><D:resourcetype/><D:getcontentlength>1</D:getcontentlength><D:getlastmodified>Sat, 05 Dec 2026 10:00:00 GMT</D:getlastmodified></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>\n"),
        Some(Fault::Deep) => {
            let deep = if p.is_empty() { String::from("a/b/c") } else { format!("{}/a/b", p) };
            entry(&mut x, &deep, false, 1, now(st), "\"x\"");
        }
        Some(Fault::ForeignHref) => x.push_str(&format!("  <D:response><D:href>http://other.example:80{}</D:href><D:propstat><D:prop><D:resourcetype/><D:getcontentlength>1</D:getcontentlength><D:getlastmodified>Sat, 05 Dec 2026 10:00:00 GMT</D:getlastmodified></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>\n", esc(&format!("{}{}", BASE, netfs::sigv4::uri_encode(&format!("{}{}zz", p, if p.is_empty() { "" } else { "/" }), true))))),
        Some(Fault::BadStatus) => x.push_str(&format!("  <D:response><D:href>{}</D:href><D:status>HTTP/1.1 500 Internal Server Error</D:status></D:response>\n", esc(&href(&format!("{}{}zz", p, if p.is_empty() { "" } else { "/" }), false)))),
        _ => {}
    }
    x.push_str("</D:multistatus>\n");
    let mut b = x.into_bytes();
    if fault == Some(Fault::CutXml) {
        b.truncate(b.len() / 2);
    }
    write(s, st, 207, &[("Content-Type", String::from("application/xml; charset=\"utf-8\""))], &b, false)
}

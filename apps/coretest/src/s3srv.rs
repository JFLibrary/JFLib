// s3srv -- a small S3 server for the checks of netfs::s3 and cas::remote::S3Store: path-style
// buckets in memory, SigV4 checked on every request (with netfs::sigv4 itself: the independent
// checks are AWS's own examples in netfst.rs, curl and MinIO / rclone in
// tools/netfs_interop.py), the body's SHA-256 against x-amz-content-sha256, x-amz-date against
// its clock (RequestTimeTooSkewed beyond 15 minutes); GET with Range, HEAD, PUT, DELETE,
// ListObjectsV2 with pages, a delimiter, continuation tokens and encoding-type=url (a space as
// '+', as S3 encodes).  It runs on raw TCP, so the
// faults can break an answer anywhere: a body cut short, an answer without length, a PUT left
// without an answer, 503 SlowDown, a range ignored, wrong, short or without length, a 416 for a
// range inside the object, listings cut short (also only after the first page), looping, broken,
// outside their prefix, without length, with a KeyCount that counts a lost entry or without Date
// (also only after the first page), a PUT or DELETE answered 503 while the lock objects go.  Its clock can be put forward and objects can be aged or
// removed behind the client's back (a lock that goes stale or is lost).

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use netio::http::{Headers, Reader};
use netio::url::Url;
use netio::Stream;
use plat::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use plat::sync::Mutex;

/// a fault of the server's next fitting answer (fault) or of all of them (sticky)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// a GET of an object: half its body, then the connection closes
    CutGet,
    /// a GET of an object: no Content-Length, half the body, then the connection closes
    NoLength,
    /// a PUT: the connection closes without an answer, nothing is stored
    DropPut,
    /// any request: 503 SlowDown
    SlowDown,
    /// any request: 500 InternalError
    Down,
    /// a ranged GET: 200 with the whole object
    IgnoreRange,
    /// a ranged GET: 206 for a range one byte later
    WrongRange,
    /// a ranged GET: 206 with the first half of the range only (Content-Range and length say so)
    ShortRange,
    /// a ranged GET: 416 with the object's length, although the range starts inside it
    Bad416,
    /// a ranged GET: 206 with exactly the range asked for (zeros), its length not known ("*"),
    /// whatever the object is -- a range up to u64::MAX without an object that large
    EchoRange,
    /// a listing page: IsTruncated true without NextContinuationToken
    NoToken,
    /// a listing page asked with a continuation token (not the first): as NoToken
    NoTokenLater,
    /// a listing page asked with a continuation token: no Date
    NoDateLater,
    /// a listing: whole, but without Content-Length, the connection closed after it
    ListNoLength,
    /// a listing page asked with a continuation token: its Date an hour ahead (a page that came
    /// late)
    DateAheadLater,
    /// a GET of an object: 503 SlowDown (HEAD is not hit)
    GetBusy,
    /// a listing with a delimiter: one more common prefix two levels down
    DeepPrefix,
    /// a HEAD: Last-Modified that is no date
    BadModified,
    /// a ranged GET: 416 without Content-Range, also for a range inside the object
    No416Length,
    /// a listing page asked with a continuation token: its first key replaced by the token's
    /// (the last of the page before), KeyCount as it was
    DupLater,
    /// a DELETE of an object: 202 Accepted, nothing removed
    DeleteAccepted,
    /// a PUT of an object (not a lock object): 503 SlowDown, nothing stored, and the hook run
    /// (a caller that gives its lock up meanwhile)
    PutBusyHook,
    /// a GET or DELETE of an object: 404 with no body (no error code to read)
    Bare404,
    /// a listing page: its first entry twice, KeyCount counting both
    DupInPage,
    /// a PUT of an object (not a lock object): 503 SlowDown, nothing stored, and every lock
    /// object removed (somebody took the stale lock meanwhile)
    PutLost,
    /// a DELETE of an object (not a lock object): as PutLost, nothing removed
    DeleteLost,
    /// a listing page: the token it was asked with as the next one
    SameToken,
    /// a listing: the XML ends in the middle
    CutXml,
    /// a listing: a key outside the prefix
    Outside,
    /// a listing: no IsTruncated
    NoTruncated,
    /// a listing page: its last entry left out, KeyCount still counting it
    ShortCount,
    /// a listing: an empty last page for another prefix (the one asked for and "other/" after
    /// it; KeyCount 0)
    OtherPrefix,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Op {
    Get,
    Head,
    Put,
    List,
    Delete,
    Other,
}

impl Fault {
    fn fits(self, op: Op, ranged: bool, lock: bool) -> bool {
        match self {
            Fault::CutGet | Fault::NoLength => op == Op::Get,
            Fault::DropPut => op == Op::Put,
            Fault::PutLost => op == Op::Put && !lock,
            Fault::DeleteLost => op == Op::Delete && !lock,
            Fault::NoTokenLater | Fault::NoDateLater | Fault::ListNoLength | Fault::DateAheadLater | Fault::DeepPrefix | Fault::DupLater => op == Op::List,
            Fault::DeleteAccepted => op == Op::Delete && !lock,
            Fault::Bare404 => (op == Op::Get || op == Op::Delete) && !lock,
            Fault::DupInPage => op == Op::List,
            Fault::PutBusyHook => op == Op::Put && !lock,
            Fault::GetBusy => op == Op::Get,
            Fault::BadModified => op == Op::Head,
            Fault::No416Length => op == Op::Get && ranged,
            Fault::SlowDown | Fault::Down => true,
            Fault::IgnoreRange | Fault::WrongRange | Fault::ShortRange | Fault::Bad416 | Fault::EchoRange => op == Op::Get && ranged,
            Fault::NoToken | Fault::SameToken | Fault::CutXml | Fault::Outside | Fault::NoTruncated | Fault::ShortCount | Fault::OtherPrefix => op == Op::List,
        }
    }
}

struct Obj {
    data: Vec<u8>,
    mtime: i64,
}

struct Shared {
    /// "bucket/key"
    objs: Mutex<BTreeMap<String, Obj>>,
    buckets: Vec<String>,
    access: String,
    secret: String,
    /// seconds the server's clock is ahead of the real one
    clock: Mutex<i64>,
    /// keys of a listing page at most
    page: AtomicU32,
    once: Mutex<Vec<Fault>>,
    sticky: Mutex<Vec<Fault>>,
    stop: AtomicBool,
    requests: AtomicU32,
    lists: AtomicU32,
    /// listings answered without Date
    list_no_date: AtomicBool,
    /// listing faults only for listings of a prefix that starts with this
    fault_prefix: Mutex<Option<String>>,
    /// run by PutBusyHook
    hook: Mutex<Option<Box<dyn Fn() + Send>>>,
}

/// the server; stopped when dropped
pub struct S3Srv {
    pub port: u16,
    st: Arc<Shared>,
}

pub const ACCESS: &str = "AKIDCORETEST";
pub const SECRET: &str = "coretest/secret+key";
pub const BUCKET: &str = "test";

impl S3Srv {
    /// a server on 127.0.0.1 with the bucket BUCKET, signed for with ACCESS / SECRET
    pub fn start() -> Option<S3Srv> {
        S3Srv::start_on(0)
    }

    /// the same on a port (0: any free one)
    pub fn start_on(port: u16) -> Option<S3Srv> {
        let l = TcpListener::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, port)).ok()?;
        let port = l.local_addr().ok()?.port;
        let st = Arc::new(Shared {
            objs: Mutex::new(BTreeMap::new()),
            buckets: alloc::vec![String::from(BUCKET)],
            access: String::from(ACCESS),
            secret: String::from(SECRET),
            clock: Mutex::new(0),
            page: AtomicU32::new(1000),
            once: Mutex::new(Vec::new()),
            sticky: Mutex::new(Vec::new()),
            stop: AtomicBool::new(false),
            requests: AtomicU32::new(0),
            lists: AtomicU32::new(0),
            list_no_date: AtomicBool::new(false),
            fault_prefix: Mutex::new(None),
            hook: Mutex::new(None),
        });
        let s2 = st.clone();
        plat::thread_spawn(64 * 1024, Box::new(move || {
            while !s2.stop.load(Ordering::SeqCst) {
                let Ok(Some((c, _))) = l.accept_timeout(100) else { continue };
                let s3 = s2.clone();
                let _ = plat::thread_spawn(256 * 1024, Box::new(move || serve(&s3, c)));
            }
        }))?;
        Some(S3Srv { port, st })
    }

    pub fn endpoint(&self) -> Url {
        Url::parse(&format!("http://127.0.0.1:{}/", self.port)).unwrap_or_else(|| Url { scheme: String::from("http"), host: String::from("127.0.0.1"), port: self.port, target: String::from("/") })
    }

    /// the next answer this fault fits breaks
    pub fn fault(&self, f: Fault) {
        self.st.once.lock().push(f);
    }

    /// every answer this fault fits breaks, until clear
    pub fn sticky(&self, f: Fault) {
        self.st.sticky.lock().push(f);
    }

    pub fn clear(&self) {
        self.st.once.lock().clear();
        self.st.sticky.lock().clear();
    }

    /// whether every one-time fault was used
    pub fn faults_used(&self) -> bool {
        self.st.once.lock().is_empty()
    }

    /// put the clock forward (or back) by this many seconds from the real time
    pub fn set_clock(&self, ahead_s: i64) {
        *self.st.clock.lock() = ahead_s;
    }

    pub fn now(&self) -> i64 {
        now(&self.st)
    }

    /// listings answered without the Date header (the other answers keep it)
    /// listing faults only where the prefix listed starts with `p` (None: every listing)
    pub fn set_fault_prefix(&self, p: Option<&str>) {
        *self.st.fault_prefix.lock() = p.map(String::from);
    }

    /// what PutBusyHook runs (once)
    pub fn set_hook(&self, f: Box<dyn Fn() + Send>) {
        *self.st.hook.lock() = Some(f);
    }

    pub fn set_list_date(&self, on: bool) {
        self.st.list_no_date.store(!on, Ordering::SeqCst);
    }

    pub fn set_page(&self, n: u32) {
        self.st.page.store(n.max(1), Ordering::SeqCst);
    }

    pub fn requests(&self) -> u32 {
        self.st.requests.load(Ordering::SeqCst)
    }

    pub fn lists(&self) -> u32 {
        self.st.lists.load(Ordering::SeqCst)
    }

    /// the keys of the bucket that start with `prefix`
    pub fn keys(&self, prefix: &str) -> Vec<String> {
        let p = format!("{}/{}", BUCKET, prefix);
        self.st.objs.lock().keys().filter(|k| k.starts_with(&p)).map(|k| String::from(&k[BUCKET.len() + 1..])).collect()
    }

    pub fn object(&self, key: &str) -> Option<Vec<u8>> {
        self.st.objs.lock().get(&format!("{}/{}", BUCKET, key)).map(|o| o.data.clone())
    }

    /// store or replace an object behind the client's back
    pub fn set_object(&self, key: &str, data: &[u8]) {
        let t = self.now();
        self.st.objs.lock().insert(format!("{}/{}", BUCKET, key), Obj { data: Vec::from(data), mtime: t });
    }

    pub fn remove(&self, key: &str) {
        self.st.objs.lock().remove(&format!("{}/{}", BUCKET, key));
    }

    /// make an object look written `secs` ago
    pub fn age(&self, key: &str, secs: i64) {
        let t = self.now() - secs;
        if let Some(o) = self.st.objs.lock().get_mut(&format!("{}/{}", BUCKET, key)) {
            o.mtime = t;
        }
    }
}

impl Drop for S3Srv {
    fn drop(&mut self) {
        self.st.stop.store(true, Ordering::SeqCst);
    }
}

fn now(st: &Shared) -> i64 {
    plat::unix_time_ns().div_euclid(1_000_000_000) + *st.clock.lock()
}

// the fault this answer gets, if any (a one-time one is used up)
fn fault_for(st: &Shared, op: Op, ranged: bool, lock: bool) -> Option<Fault> {
    let mut once = st.once.lock();
    if let Some(i) = once.iter().position(|f| f.fits(op, ranged, lock)) {
        return Some(once.remove(i));
    }
    st.sticky.lock().iter().copied().find(|f| f.fits(op, ranged, lock))
}

fn write(s: &TcpStream, st: &Shared, status: u16, headers: &[(&str, String)], body: &[u8], head_only: bool) -> bool {
    write_dated(s, st, status, headers, body, head_only, true)
}

fn write_dated(s: &TcpStream, st: &Shared, status: u16, headers: &[(&str, String)], body: &[u8], head_only: bool, date: bool) -> bool {
    let mut out = format!("HTTP/1.1 {} {}\r\n", status, netio::http::reason(status));
    if date {
        out.push_str(&format!("Date: {}\r\n", netpkt::http::http_date(now(st))));
    }
    out.push_str("Server: coretest-s3\r\n");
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

fn xml_error(code: &str, message: &str) -> Vec<u8> {
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Error><Code>{}</Code><Message>{}</Message></Error>", code, formats::xml::escape(message).unwrap_or_default()).into_bytes()
}

fn error(s: &TcpStream, st: &Shared, status: u16, code: &str, message: &str, head_only: bool) -> bool {
    write(s, st, status, &[("Content-Type", String::from("application/xml"))], &xml_error(code, message), head_only)
}

// "20130524T000000Z" -> seconds since 1970
fn parse_amz_date(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() != 16 || b[8] != b'T' || b[15] != b'Z' {
        return None;
    }
    let n = |r: core::ops::Range<usize>| s.get(r).and_then(|x| x.parse::<u32>().ok());
    let c = datetime::Civil::new(n(0..4)? as i32, n(4..6)? as u8, n(6..8)? as u8, n(9..11)? as u8, n(11..13)? as u8, n(13..15)? as u8);
    c.is_valid().then(|| c.to_unix())
}

// the request's signature, checked -> None, or (status, code, message) of the refusal
fn check_sig(st: &Shared, method: &str, target: &str, h: &Headers, body: &[u8]) -> Option<(u16, &'static str, String)> {
    let Some(auth) = h.get("authorization") else { return Some((403, "AccessDenied", String::from("no Authorization"))) };
    let Some(rest) = auth.strip_prefix("AWS4-HMAC-SHA256 ") else { return Some((400, "InvalidArgument", String::from("not SigV4"))) };
    let mut cred = "";
    let mut signed = "";
    let mut sig = "";
    for part in rest.split(',') {
        let (k, v) = part.trim().split_once('=').unwrap_or(("", ""));
        match k {
            "Credential" => cred = v,
            "SignedHeaders" => signed = v,
            "Signature" => sig = v,
            _ => {}
        }
    }
    let scope: Vec<&str> = cred.split('/').collect();
    if scope.len() != 5 || scope[3] != "s3" || scope[4] != "aws4_request" {
        return Some((400, "AuthorizationHeaderMalformed", String::from(cred)));
    }
    if scope[0] != st.access {
        return Some((403, "InvalidAccessKeyId", String::from(scope[0])));
    }
    let date = h.get("x-amz-date").unwrap_or("");
    let Some(t) = parse_amz_date(date) else { return Some((403, "AccessDenied", String::from("no x-amz-date"))) };
    if (now(st) - t).abs() > 900 {
        return Some((403, "RequestTimeTooSkewed", String::from("The difference between the request time and the server's time is too large.")));
    }
    if date.len() < 8 || scope[1] != &date[..8] {
        return Some((403, "SignatureDoesNotMatch", String::from("scope date")));
    }
    let payload = h.get("x-amz-content-sha256").unwrap_or("");
    if payload != "UNSIGNED-PAYLOAD" && payload != crypto::hex(&crypto::sha256(body)) {
        return Some((400, "XAmzContentSHA256Mismatch", String::from("the body is not the one signed")));
    }
    let names: Vec<&str> = signed.split(';').collect();
    if !names.contains(&"host") || !names.contains(&"x-amz-date") {
        return Some((403, "AccessDenied", String::from("host and x-amz-date must be signed")));
    }
    let mut hs: Vec<(String, String)> = Vec::new();
    for n in &names {
        for (k, v) in &h.0 {
            if k.eq_ignore_ascii_case(n) {
                hs.push((String::from(*n), v.clone()));
            }
        }
    }
    let (path, query) = netio::url::split_target(target);
    let q = netio::url::query_pairs(query);
    let req = netfs::sigv4::Request { method, path, query: &q, headers: &hs, payload_hash: payload };
    let c = netfs::sigv4::Credentials::new(&st.access, &st.secret);
    let want = netfs::sigv4::sign(&c, &req, date, scope[2], "s3");
    let want_sig = want.rsplit("Signature=").next().unwrap_or("");
    if !crypto::ct_eq(want_sig.as_bytes(), sig.as_bytes()) {
        return Some((403, "SignatureDoesNotMatch", String::from("The request signature we calculated does not match the signature you provided.")));
    }
    None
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

// one request -> whether the connection goes on
fn answer(st: &Shared, s: &TcpStream, method: &str, target: &str, h: &Headers, body: &[u8]) -> bool {
    let head_only = method == "HEAD";
    if let Some((status, code, msg)) = check_sig(st, method, target, h, body) {
        return error(s, st, status, code, &msg, head_only);
    }
    let (path, query) = netio::url::split_target(target);
    let q = netio::url::query_pairs(query);
    let path = netio::url::percent_decode(path.strip_prefix('/').unwrap_or(path), false);
    let (bucket, key) = path.split_once('/').unwrap_or((&path, ""));
    let range = h.get("range");
    let op = match (method, key.is_empty()) {
        ("GET", true) => Op::List,
        ("GET", false) => Op::Get,
        ("PUT", false) => Op::Put,
        ("DELETE", false) => Op::Delete,
        ("HEAD", false) => Op::Head,
        _ => Op::Other,
    };
    // (a lock object: a key with the path segment locks)
    let fault = fault_for(st, op, range.is_some(), key.starts_with("locks/") || key.contains("/locks/"));
    match fault {
        Some(Fault::GetBusy) => return error(s, st, 503, "SlowDown", "Please reduce your request rate.", head_only),
        Some(Fault::SlowDown) => return error(s, st, 503, "SlowDown", "Please reduce your request rate.", head_only),
        Some(Fault::Bare404) => return write(s, st, 404, &[], b"", head_only),
        Some(Fault::PutBusyHook) => {
            let hook = st.hook.lock().take();
            if let Some(h) = hook {
                h();
            }
            return error(s, st, 503, "SlowDown", "Please reduce your request rate.", head_only);
        }
        Some(Fault::PutLost) | Some(Fault::DeleteLost) => {
            st.objs.lock().retain(|k, _| !k.contains("/locks/"));
            return error(s, st, 503, "SlowDown", "Please reduce your request rate.", head_only);
        }
        Some(Fault::Down) => return error(s, st, 500, "InternalError", "We encountered an internal error. Please try again.", head_only),
        Some(Fault::DropPut) => return false,
        _ => {}
    }
    if !st.buckets.iter().any(|b| b == bucket) {
        return error(s, st, 404, "NoSuchBucket", "The specified bucket does not exist", head_only);
    }
    let full = format!("{}/{}", bucket, key);
    match (method, op) {
        (_, Op::List) => list(st, s, bucket, &q, fault),
        ("GET", _) | ("HEAD", _) => {
            let found = st.objs.lock().get(&full).map(|o| (o.data.clone(), o.mtime));
            let Some((data, mtime)) = found else { return error(s, st, 404, "NoSuchKey", "The specified key does not exist.", head_only) };
            let modified = if fault == Some(Fault::BadModified) { String::from("nonsense") } else { netpkt::http::http_date(mtime) };
            let common = [("Last-Modified", modified), ("ETag", etag(&data)), ("Accept-Ranges", String::from("bytes"))];
            if let (Some(r), Some(Fault::EchoRange)) = (range, fault) {
                let Some((a, b)) = r.strip_prefix("bytes=").and_then(|x| x.split_once('-')).and_then(|(a, b)| Some((a.parse::<u64>().ok()?, b.parse::<u64>().ok()?))) else { return error(s, st, 400, "InvalidRange", r, false) };
                let n = usize::try_from(b.saturating_sub(a).saturating_add(1)).unwrap_or(0).min(1 << 20);
                return write(s, st, 206, &[("Content-Range", format!("bytes {}-{}/*", a, b))], &alloc::vec![0u8; n], false);
            }
            if let (Some(r), "GET", true) = (range, method, fault != Some(Fault::IgnoreRange)) {
                let Some((a, b)) = r.strip_prefix("bytes=").and_then(|x| x.split_once('-')) else { return error(s, st, 400, "InvalidRange", r, false) };
                let (Ok(a), Ok(b)) = (a.parse::<u64>(), b.parse::<u64>()) else { return error(s, st, 400, "InvalidRange", r, false) };
                if fault == Some(Fault::No416Length) {
                    return write(s, st, 416, &[], &xml_error("InvalidRange", "The requested range is not satisfiable"), false);
                }
                if a >= data.len() as u64 || fault == Some(Fault::Bad416) {
                    return write(s, st, 416, &[("Content-Range", format!("bytes */{}", data.len()))], &xml_error("InvalidRange", "The requested range is not satisfiable"), false);
                }
                let shift = if fault == Some(Fault::WrongRange) { 1 } else { 0 };
                let a = (a + shift).min(data.len() as u64 - 1) as usize;
                let b = (b as usize).min(data.len() - 1).max(a);
                let b = if fault == Some(Fault::ShortRange) { a + (b - a) / 2 } else { b };
                let mut hs = Vec::from(common);
                hs.push(("Content-Range", format!("bytes {}-{}/{}", a, b, data.len())));
                if fault == Some(Fault::CutGet) {
                    hs.push(("Content-Length", format!("{}", b + 1 - a)));
                    let _ = write(s, st, 206, &hs, &data[a..a + (b + 1 - a) / 2], false);
                    return false;
                }
                if fault == Some(Fault::NoLength) {
                    let head = format!("HTTP/1.1 206 Partial Content\r\nDate: {}\r\nContent-Range: bytes {}-{}/{}\r\nConnection: close\r\n\r\n", netpkt::http::http_date(now(st)), a, b, data.len());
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
                    let head = format!("HTTP/1.1 200 OK\r\nDate: {}\r\nConnection: close\r\n\r\n", netpkt::http::http_date(now(st)));
                    let _ = s.write_all(head.as_bytes());
                    let _ = s.write_all(&data[..data.len() / 2]);
                    false
                }
                _ => write(s, st, 200, &common, &data, head_only),
            }
        }
        ("PUT", _) => {
            let t = now(st);
            st.objs.lock().insert(full, Obj { data: Vec::from(body), mtime: t });
            write(s, st, 200, &[("ETag", etag(body))], b"", false)
        }
        ("DELETE", _) if !key.is_empty() => {
            if fault == Some(Fault::DeleteAccepted) {
                return write(s, st, 202, &[], b"", false);
            }
            st.objs.lock().remove(&full);
            write(s, st, 204, &[], b"", false)
        }
        _ => error(s, st, 405, "MethodNotAllowed", method, head_only),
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

/// a key as encoding-type=url gives it: letters, digits and "-_.~/" as they are, a space as '+',
/// every other byte as %XX
fn url_enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn list(st: &Shared, s: &TcpStream, bucket: &str, q: &[(String, String)], fault: Option<Fault>) -> bool {
    st.lists.fetch_add(1, Ordering::SeqCst);
    let arg = |k: &str| q.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    if arg("list-type") != Some("2") {
        return error(s, st, 400, "InvalidArgument", "only ListObjectsV2 here", false);
    }
    let prefix = arg("prefix").unwrap_or("");
    let delim = arg("delimiter").filter(|d| !d.is_empty());
    // encoding-type=url: keys, prefixes and the delimiter encoded as S3 does (a space as '+')
    let url = arg("encoding-type") == Some("url");
    let enc = |v: &str| if url { esc(&url_enc(v)) } else { esc(v) };
    let max = arg("max-keys").and_then(|m| m.parse::<u32>().ok()).unwrap_or(1000).min(st.page.load(Ordering::SeqCst)).max(1) as usize;
    let token = arg("continuation-token").map(String::from);
    let fault = match st.fault_prefix.lock().as_deref() {
        Some(fp) if !prefix.starts_with(fp) => None,
        _ => fault,
    };
    let fault = match fault {
        Some(Fault::NoTokenLater) if token.is_some() => Some(Fault::NoToken),
        Some(Fault::NoTokenLater) => None,
        f => f,
    };
    let after = token.as_deref().and_then(crypto::unhex).and_then(|b| String::from_utf8(b).ok());
    let base = format!("{}/", bucket);
    let objs = st.objs.lock();
    // (key or common prefix, the object when a key)
    let mut entries: Vec<(String, Option<(u64, i64, String)>)> = Vec::new();
    let mut more = false;
    for (full, o) in objs.range(format!("{}{}", base, prefix)..) {
        let Some(key) = full.strip_prefix(&base) else { break };
        if !key.starts_with(prefix) {
            break;
        }
        if let Some(a) = &after {
            // (a common prefix's token skips what lies below it; an object's never does -- also
            // not one whose key is the prefix itself and ends with the delimiter)
            if key <= a.as_str() || (a.len() > prefix.len() && a.ends_with(delim.unwrap_or("\0")) && key.starts_with(a.as_str())) {
                continue;
            }
        }
        let entry = match delim.and_then(|d| key[prefix.len()..].find(d).map(|i| String::from(&key[..prefix.len() + i + d.len()]))) {
            Some(cp) => {
                if entries.last().is_some_and(|(k, _)| *k == cp) {
                    continue;
                }
                (cp, None)
            }
            None => (String::from(key), Some((o.data.len() as u64, o.mtime, etag(&o.data)))),
        };
        if entries.len() == max {
            more = true;
            break;
        }
        entries.push(entry);
    }
    drop(objs);
    // (the next token from the page as it really ends, also where DupLater changes its first key)
    let real_last = entries.last().map(|(k, _)| k.clone());
    if fault == Some(Fault::DupLater) {
        if let (Some(a), Some(first)) = (&after, entries.first_mut()) {
            first.0 = a.clone();
        }
    }
    if fault == Some(Fault::DupInPage) {
        if let Some(first) = entries.first().cloned() {
            entries.insert(0, first);
        }
    }
    if fault == Some(Fault::OtherPrefix) {
        entries.clear();
        more = false;
    }
    // (KeyCount as S3 counts: keys and common prefixes; the extra key of Outside counted too)
    let count = entries.len() + usize::from(fault == Some(Fault::Outside)) + usize::from(fault == Some(Fault::DeepPrefix) && delim.is_some());
    let count = if fault == Some(Fault::ShortCount) {
        entries.pop();
        count.max(1)
    } else {
        count
    };
    let mut x = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<ListBucketResult xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\"><Name>{}</Name><Prefix>{}</Prefix><KeyCount>{}</KeyCount><MaxKeys>{}</MaxKeys>", esc(bucket), enc(&if fault == Some(Fault::OtherPrefix) { format!("{}other/", prefix) } else { String::from(prefix) }), count, max);
    if let Some(d) = delim {
        x.push_str(&format!("<Delimiter>{}</Delimiter>", enc(d)));
    }
    if url {
        x.push_str("<EncodingType>url</EncodingType>");
    }
    if fault != Some(Fault::NoTruncated) {
        x.push_str(&format!("<IsTruncated>{}</IsTruncated>", more || fault == Some(Fault::NoToken)));
    }
    if let Some(t) = &token {
        x.push_str(&format!("<ContinuationToken>{}</ContinuationToken>", esc(t)));
    }
    for (k, o) in &entries {
        match o {
            Some((size, mtime, tag)) => x.push_str(&format!(
                "<Contents><Key>{}</Key><LastModified>{}</LastModified><ETag>{}</ETag><Size>{}</Size><StorageClass>STANDARD</StorageClass></Contents>",
                enc(k),
                datetime::rfc3339(datetime::Timestamp::from_secs(*mtime)),
                esc(tag),
                size
            )),
            None => x.push_str(&format!("<CommonPrefixes><Prefix>{}</Prefix></CommonPrefixes>", enc(k))),
        }
    }
    if let (Some(Fault::DeepPrefix), Some(d)) = (fault, delim) {
        x.push_str(&format!("<CommonPrefixes><Prefix>{}</Prefix></CommonPrefixes>", enc(&format!("{}deep{}er{}", prefix, d, d))));
    }
    if fault == Some(Fault::Outside) {
        x.push_str("<Contents><Key>elsewhere/x</Key><LastModified>2026-01-01T00:00:00.000Z</LastModified><ETag>\"x\"</ETag><Size>1</Size></Contents>");
    }
    let next = match fault {
        Some(Fault::NoToken) => None,
        Some(Fault::SameToken) => token.clone().or_else(|| Some(String::from("00"))),
        _ if more => real_last.as_ref().map(|k| crypto::hex(k.as_bytes())).or_else(|| Some(String::from("00"))),
        _ => None,
    };
    if fault == Some(Fault::SameToken) && !more {
        // (a page that says there is more although there is not: the same token again)
        x = x.replacen("<IsTruncated>false</IsTruncated>", "<IsTruncated>true</IsTruncated>", 1);
    }
    if let Some(n) = next {
        x.push_str(&format!("<NextContinuationToken>{}</NextContinuationToken>", esc(&n)));
    }
    x.push_str("</ListBucketResult>");
    let mut b = x.into_bytes();
    if fault == Some(Fault::CutXml) {
        b.truncate(b.len() / 2);
    }
    let date = !st.list_no_date.load(Ordering::SeqCst) && !(fault == Some(Fault::NoDateLater) && token.is_some());
    if fault == Some(Fault::DateAheadLater) && token.is_some() {
        let ahead = [("Content-Type", String::from("application/xml")), ("Date", netpkt::http::http_date(now(st) + 3600))];
        return write_dated(s, st, 200, &ahead, &b, false, false);
    }
    if fault == Some(Fault::ListNoLength) {
        let head = format!("HTTP/1.1 200 OK\r\nDate: {}\r\nContent-Type: application/xml\r\nConnection: close\r\n\r\n", netpkt::http::http_date(now(st)));
        let _ = s.write_all(head.as_bytes());
        let _ = s.write_all(&b);
        return false;
    }
    write_dated(s, st, 200, &[("Content-Type", String::from("application/xml"))], &b, false, date)
}

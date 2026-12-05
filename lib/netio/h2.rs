// h2 -- HTTP/2 over a Stream (RFC 9113), on netpkt::h2's core: the client's side, a connection
// that many requests share at once (client::Client and its Pool take it when TLS agreed on "h2",
// or for http:// with Client::h2c), and the server's side (netio::server, when TLS agreed on
// "h2" or a plain connection begins with the HTTP/2 preface)
//
//   H2Client::new(stream, timeout_ms)   open(fields, body, deadline) -> stream id;
//                        head(id, deadline) -> (status, headers); body(id, max, deadline, sink);
//                        finish(id); usable()  (the crate's client drives these)
//   serve(stream, peer, id, cfg, handler, stop, first)   a server connection's loop (the crate's)
//   request_fields(method, scheme, authority, target, headers) / headers_of(fields)
//
// The client: one thread at a time reads the socket (the others wait for it, within their
// deadline, and find their stream's data in its buffer); a stream's window opens as its body is
// read, so a server cannot fill memory faster than the program reads.  The server: handlers run
// one after another on the connection's worker thread, while every stream's frames are read
// (multiplexed input and output, but a slow handler holds the streams after it); the request
// bodies of a connection together are at most max_body (413 past it).

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, VecDeque};
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};

use netpkt::h2::{self as core2, Conn, Event};
use netpkt::hpack::Field;
use plat::net::{NetError, NetErrorKind, SocketAddr};
use plat::sync::{Condvar, Mutex};

use crate::client::HttpError;
use crate::http::{Body, Headers, Request, Response};
use crate::server::{Handler, ServerConfig};
use crate::Stream;

/// how long one read of the socket waits before deadlines and stops are looked at again
const SLICE_MS: u32 = 200;
/// a response's data waiting for the peer's windows before the handler's next piece is taken
const SEND_AHEAD: usize = 256 * 1024;

/// fields an HTTP/2 message may not carry (8.2.2), Host (it is :authority)
const DROPPED: [&str; 6] = ["connection", "keep-alive", "proxy-connection", "transfer-encoding", "upgrade", "host"];

fn timed_out() -> HttpError {
    HttpError::Net(NetError::new(NetErrorKind::TimedOut, 0))
}

fn left_ms(deadline: Option<u64>) -> Result<Option<u32>, HttpError> {
    match deadline {
        Some(d) => {
            let now = plat::time_us();
            if now >= d {
                return Err(timed_out());
            }
            Ok(Some(((d - now) / 1000).max(1) as u32))
        }
        None => Ok(None),
    }
}

/// a request's fields: the pseudo-headers, then the headers in lowercase without those HTTP/2
/// does not carry; credentials never indexed (RFC 7541 7.1.3)
pub fn request_fields(method: &str, scheme: &str, authority: &str, target: &str, h: &Headers) -> Vec<Field> {
    let mut f = alloc::vec![
        Field::new(b":method", method.as_bytes()),
        Field::new(b":scheme", scheme.as_bytes()),
        Field::new(b":authority", authority.as_bytes()),
        Field::new(b":path", target.as_bytes()),
    ];
    fields_of(h, &mut f);
    f
}

fn fields_of(h: &Headers, f: &mut Vec<Field>) {
    for (k, v) in &h.0 {
        let k = k.to_ascii_lowercase();
        if DROPPED.contains(&k.as_str()) || (k == "te" && !v.trim().eq_ignore_ascii_case("trailers")) {
            continue;
        }
        let v = v.trim();
        let secret = k == "authorization" || k == "proxy-authorization" || (k == "cookie" && v.len() < 20);
        f.push(if secret { Field::secret(k.as_bytes(), v.as_bytes()) } else { Field::new(k.as_bytes(), v.as_bytes()) });
    }
}

/// the regular fields as Headers (None: a value that is not UTF-8)
pub fn headers_of(fields: &[Field]) -> Option<Headers> {
    let mut h = Headers::new();
    for f in fields.iter().filter(|f| !f.name.starts_with(b":")) {
        h.add(core::str::from_utf8(&f.name).ok()?, core::str::from_utf8(&f.value).ok()?);
    }
    Some(h)
}

fn pseudo<'a>(fields: &'a [Field], name: &[u8]) -> Option<&'a str> {
    fields.iter().find(|f| f.name == name).and_then(|f| core::str::from_utf8(&f.value).ok())
}

// ------------------------------------------------------------------ the client

#[derive(Default)]
struct Rx {
    head: Option<(u16, Headers)>,
    data: VecDeque<u8>,
    end: bool,
    reset: Option<u32>,
}

struct St {
    core: Conn,
    rx: BTreeMap<u32, Rx>,
    err: Option<HttpError>,
    reading: bool,
}

/// an HTTP/2 connection a client's requests share
pub struct H2Client {
    s: Box<dyn Stream>,
    st: Mutex<St>,
    cv: Condvar,
    timeout_ms: u32,
}

impl H2Client {
    /// the connection's preface and SETTINGS go out over s; requests may follow at once
    pub fn new(s: Box<dyn Stream>, timeout_ms: u32) -> Result<Arc<H2Client>, HttpError> {
        let mut cfg = core2::Config::default();
        cfg.auto_window = false;
        let c = Arc::new(H2Client { s, st: Mutex::new(St { core: Conn::client(cfg), rx: BTreeMap::new(), err: None, reading: false }), cv: Condvar::new(), timeout_ms });
        {
            let mut st = c.st.lock();
            c.flush(&mut st);
            if let Some(e) = st.err.clone() {
                return Err(e);
            }
        }
        Ok(c)
    }

    /// another request may go over it now (it lives, the server's limit and GOAWAY let it)
    pub fn usable(&self) -> bool {
        let st = self.st.lock();
        st.err.is_none() && st.core.can_request()
    }

    fn flush(&self, st: &mut St) {
        let out = st.core.take_out();
        if !out.is_empty() && st.err.is_none() {
            self.s.set_timeouts(Some(SLICE_MS), Some(self.timeout_ms));
            if let Err(e) = self.s.write_all(&out) {
                st.err = Some(HttpError::Net(e));
            }
        }
    }

    fn events(st: &mut St) {
        for e in st.core.take_events() {
            match e {
                Event::Headers { stream, fields, end } => {
                    if let Some(r) = st.rx.get_mut(&stream) {
                        let status = pseudo(&fields, b":status").and_then(|s| s.parse().ok()).unwrap_or(0);
                        match headers_of(&fields) {
                            Some(h) => r.head = Some((status, h)),
                            None => r.reset = Some(core2::PROTOCOL_ERROR),
                        }
                        r.end |= end;
                    }
                }
                Event::Data { stream, data, end } => {
                    if let Some(r) = st.rx.get_mut(&stream) {
                        r.data.extend(data);
                        r.end |= end;
                    }
                }
                Event::Trailers { stream, .. } => {
                    if let Some(r) = st.rx.get_mut(&stream) {
                        r.end = true;
                    }
                }
                Event::Reset { stream, code, .. } => {
                    if let Some(r) = st.rx.get_mut(&stream) {
                        r.reset = Some(code);
                    }
                }
                Event::Failed { .. } => {
                    st.err.get_or_insert(HttpError::Bad);
                }
                _ => {}
            }
        }
        if st.core.dead() && st.err.is_none() {
            st.err = Some(HttpError::Net(NetError::new(NetErrorKind::Reset, 0)));
        }
    }

    /// reads the socket (one thread at a time) until done says so, the deadline, or the end
    fn wait(&self, deadline: Option<u64>, done: &mut dyn FnMut(&mut St) -> bool) -> Result<(), HttpError> {
        let mut buf = alloc::vec![0u8; 32 * 1024];
        loop {
            let mut st = self.st.lock();
            let left = loop {
                if done(&mut st) {
                    return Ok(());
                }
                if let Some(e) = &st.err {
                    return Err(e.clone());
                }
                let left = left_ms(deadline)?;
                if !st.reading {
                    break left;
                }
                st = self.cv.wait_timeout(st, Some(left.map_or(SLICE_MS, |l| l.min(SLICE_MS)))).0;
            };
            st.reading = true;
            drop(st);
            self.s.set_timeouts(Some(left.map_or(SLICE_MS, |l| l.min(SLICE_MS))), Some(self.timeout_ms));
            let got = self.s.read(&mut buf);
            let mut st = self.st.lock();
            st.reading = false;
            match got {
                Ok(0) => {
                    st.err.get_or_insert(HttpError::Bad);
                }
                Ok(n) => {
                    st.core.push(&buf[..n]);
                    H2Client::events(&mut st);
                }
                Err(e) if e.kind == NetErrorKind::TimedOut => {}
                Err(e) => {
                    st.err.get_or_insert(HttpError::Net(e));
                }
            }
            self.flush(&mut st);
            drop(st);
            self.cv.notify_all();
        }
    }

    /// a request on a new stream -> its id; Err with true: nothing of it reached the server
    /// (its GOAWAY, the connection gone before): it may go again on a new connection
    pub fn open(&self, fields: &[Field], body: &[u8], deadline: Option<u64>) -> Result<u32, (HttpError, bool)> {
        // the server's limit of streams: wait for one to end
        self.wait(deadline, &mut |st| st.core.can_request() || st.core.dead()).map_err(|e| (e, true))?;
        let mut st = self.st.lock();
        let Some(id) = st.core.request(fields, body.is_empty()) else {
            return Err((HttpError::Bad, true));
        };
        if !body.is_empty() {
            st.core.send(id, body);
            st.core.end(id);
        }
        st.rx.insert(id, Rx::default());
        self.flush(&mut st);
        Ok(id)
    }

    /// the answer's head (1xx skipped); Err with true: the server did not take the stream
    /// (REFUSED_STREAM, its GOAWAY): it may go again
    pub fn head(&self, id: u32, deadline: Option<u64>) -> Result<(u16, Headers), (HttpError, bool)> {
        let r = self.wait(deadline, &mut |st| st.rx.get(&id).is_none_or(|r| r.head.is_some() || r.reset.is_some()));
        let mut st = self.st.lock();
        let Some(rx) = st.rx.get_mut(&id) else { return Err((HttpError::Bad, false)) };
        if let Some(code) = rx.reset {
            return Err((HttpError::Bad, code == core2::REFUSED_STREAM));
        }
        match (r, rx.head.take()) {
            (_, Some(h)) => Ok(h),
            // the connection ended before any answer (a shared one the server closed): as
            // HTTP/1.1's kept connection, the request may go again
            (Err(e), None) => {
                let gone = !matches!(&e, HttpError::Net(n) if n.kind == NetErrorKind::TimedOut);
                Err((e, gone))
            }
            (Ok(()), None) => Err((HttpError::Bad, false)),
        }
    }

    /// the body piece by piece to sink (false from it: stop) -> its length; past max: TooLarge
    pub fn body(&self, id: u32, max: u64, deadline: Option<u64>, sink: &mut dyn FnMut(&[u8]) -> bool) -> Result<u64, HttpError> {
        let mut total = 0u64;
        loop {
            self.wait(deadline, &mut |st| st.rx.get(&id).is_none_or(|r| !r.data.is_empty() || r.end || r.reset.is_some()))?;
            let (piece, end) = {
                let mut st = self.st.lock();
                let Some(rx) = st.rx.get_mut(&id) else { return Err(HttpError::Bad) };
                if rx.data.is_empty() && rx.reset.is_some() && !rx.end {
                    return Err(HttpError::Bad);
                }
                let piece: Vec<u8> = rx.data.drain(..).collect();
                let end = rx.end && rx.data.is_empty();
                // the window opens by what was taken
                st.core.consumed(id, piece.len());
                self.flush(&mut st);
                (piece, end)
            };
            total += piece.len() as u64;
            if total > max {
                return Err(HttpError::TooLarge);
            }
            if !piece.is_empty() && !sink(&piece) {
                return Err(HttpError::Bad);
            }
            if end {
                return Ok(total);
            }
        }
    }

    /// the request is done with: a stream not read to its end is reset (CANCEL)
    pub fn finish(&self, id: u32) {
        let mut st = self.st.lock();
        if let Some(rx) = st.rx.remove(&id) {
            if !rx.end && rx.reset.is_none() {
                st.core.reset(id, core2::CANCEL);
                self.flush(&mut st);
            }
        }
    }
}

impl Drop for H2Client {
    /// the last holder lets go: GOAWAY, then the end of the stream
    fn drop(&mut self) {
        let mut st = self.st.lock();
        if st.err.is_none() {
            st.core.goaway(core2::NO_ERROR);
            self.flush(&mut st);
        }
        self.s.shutdown();
    }
}

// ------------------------------------------------------------------ the server

/// a request in progress
struct Incoming {
    fields: Vec<Field>,
    body: Vec<u8>,
    end: bool,
}

/// the answer's fields: :status, then the headers HTTP/2 carries; content-length when known
pub(crate) fn response_fields(status: u16, h: &Headers, len: Option<u64>) -> Vec<Field> {
    let mut f = alloc::vec![Field::new(b":status", format!("{}", status).as_bytes())];
    let mut h = h.clone();
    if let Some(n) = len {
        h.set("content-length", &format!("{}", n));
    }
    fields_of(&h, &mut f);
    f
}

/// one HTTP/2 connection of the server, its requests in turn through the handler; `first`: bytes
/// already read (a plain connection's preface)
pub fn serve(s: &dyn Stream, peer: SocketAddr, id: Option<String>, cfg: &ServerConfig, handler: &Handler, stop: &AtomicBool, first: &[u8]) {
    let mut core = Conn::server(core2::Config::default());
    core.push(first);
    let mut reqs: BTreeMap<u32, Incoming> = BTreeMap::new();
    let mut ready: VecDeque<u32> = VecDeque::new();
    let mut buffered = 0usize;
    let (mut served, mut stopping) = (0usize, false);
    let mut quiet_since = plat::time_us();
    let mut buf = alloc::vec![0u8; 32 * 1024];
    loop {
        for e in core.take_events() {
            match e {
                Event::Headers { stream, fields, end } => {
                    if fields.iter().any(|f| f.name == b"expect" && f.value.eq_ignore_ascii_case(b"100-continue")) && !end {
                        core.informational(stream, &[Field::new(b":status", b"100")]);
                    }
                    reqs.insert(stream, Incoming { fields, body: Vec::new(), end });
                    if end {
                        ready.push_back(stream);
                    }
                }
                Event::Data { stream, data, end } => {
                    let Some(r) = reqs.get_mut(&stream) else { continue };
                    buffered += data.len();
                    if buffered > cfg.max_body {
                        // the bodies of the connection together past max_body: 413
                        buffered -= r.body.len() + data.len();
                        reqs.remove(&stream);
                        core.respond(stream, &response_fields(413, &Headers::new(), Some(0)), true);
                        core.reset(stream, core2::NO_ERROR);
                        continue;
                    }
                    r.body.extend_from_slice(&data);
                    r.end |= end;
                    if end {
                        ready.push_back(stream);
                    }
                }
                Event::Trailers { stream, .. } => {
                    if let Some(r) = reqs.get_mut(&stream) {
                        r.end = true;
                        ready.push_back(stream);
                    }
                }
                Event::Reset { stream, .. } => {
                    if let Some(r) = reqs.remove(&stream) {
                        buffered -= r.body.len();
                    }
                    ready.retain(|&i| i != stream);
                }
                _ => {}
            }
        }
        while let Some(stream) = ready.pop_front() {
            let Some(r) = reqs.remove(&stream) else { continue };
            buffered -= r.body.len();
            served += 1;
            answer(s, &mut core, stream, r, peer, &id, cfg, handler);
            if core.dead() {
                break;
            }
        }
        if served >= cfg.max_requests && !stopping {
            core.goaway(core2::NO_ERROR);
            stopping = true;
        }
        if stop.load(Ordering::Relaxed) && !stopping {
            core.goaway(core2::NO_ERROR);
            stopping = true;
        }
        let out = core.take_out();
        if !out.is_empty() && s.write_all(&out).is_err() {
            break;
        }
        if core.dead() || (stopping && reqs.is_empty() && core.active() == 0) {
            break;
        }
        s.set_timeouts(Some(250), Some(cfg.write_ms));
        match s.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                core.push(&buf[..n]);
                quiet_since = plat::time_us();
            }
            Err(e) if e.kind == NetErrorKind::TimedOut => {
                let quiet = (plat::time_us() - quiet_since) / 1000;
                // idle: no stream for idle_ms; a request in progress: no byte for read_ms
                let limit = if reqs.is_empty() && core.active() == 0 { cfg.idle_ms } else { cfg.read_ms };
                if quiet >= limit as u64 {
                    core.goaway(core2::NO_ERROR);
                    let _ = s.write_all(&core.take_out());
                    break;
                }
            }
            Err(_) => break,
        }
    }
    s.shutdown();
}

/// a request through the handler, its answer out (a body as the windows take it)
#[allow(clippy::too_many_arguments)]
fn answer(s: &dyn Stream, core: &mut Conn, stream: u32, r: Incoming, peer: SocketAddr, id: &Option<String>, cfg: &ServerConfig, handler: &Handler) {
    let (method, target) = (pseudo(&r.fields, b":method").unwrap_or(""), pseudo(&r.fields, b":path").unwrap_or(""));
    let Some(mut headers) = headers_of(&r.fields) else {
        core.respond(stream, &response_fields(400, &Headers::new(), Some(0)), true);
        return;
    };
    if let Some(a) = pseudo(&r.fields, b":authority") {
        if headers.get("host").is_none() {
            headers.set("host", a);
        }
    }
    if method == "CONNECT" {
        core.respond(stream, &response_fields(405, &Headers::new(), Some(0)), true);
        return;
    }
    let req = Request { method: String::from(method), target: String::from(target), headers, body: r.body, peer: Some(peer), client_id: id.clone() };
    let resp = handler(&req);
    let head = method == "HEAD";
    let Response { status, headers, body } = resp;
    match body {
        Body::Empty => {
            core.respond(stream, &response_fields(status, &headers, (status >= 200 && status != 204 && status != 304).then_some(0)), true);
        }
        Body::Bytes(b) => {
            let none = head || b.is_empty();
            core.respond(stream, &response_fields(status, &headers, Some(b.len() as u64)), none);
            if !none {
                core.send(stream, &b);
                core.end(stream);
                drain(s, core, stream, cfg);
            }
        }
        Body::Stream { len, mut next } => {
            core.respond(stream, &response_fields(status, &headers, len), head);
            if head {
                return;
            }
            let mut piece = Vec::new();
            loop {
                piece.clear();
                let more = next(&mut piece);
                core.send(stream, &piece);
                if !more {
                    core.end(stream);
                    break;
                }
                if core.pending(stream) > SEND_AHEAD && !drain_to(s, core, stream, cfg, SEND_AHEAD) {
                    return;
                }
            }
            drain(s, core, stream, cfg);
        }
        // a protocol switch (101) has no place in HTTP/2 (8.6)
        Body::Upgrade(_) => {
            core.respond(stream, &response_fields(500, &Headers::new(), Some(0)), true);
        }
    }
}

/// what waits on a stream goes out, reading the peer's WINDOW_UPDATEs, until all of it went
fn drain(s: &dyn Stream, core: &mut Conn, stream: u32, cfg: &ServerConfig) {
    let _ = drain_to(s, core, stream, cfg, 0);
}

/// ... until at most `upto` waits -> false: the connection or the stream ended
fn drain_to(s: &dyn Stream, core: &mut Conn, stream: u32, cfg: &ServerConfig, upto: usize) -> bool {
    let mut buf = alloc::vec![0u8; 16 * 1024];
    let since = plat::time_us();
    loop {
        let out = core.take_out();
        if !out.is_empty() && s.write_all(&out).is_err() {
            return false;
        }
        if core.dead() || !core.is_open(stream) {
            return false;
        }
        if core.pending(stream) <= upto {
            return true;
        }
        // the peer's window is closed: its WINDOW_UPDATE (other frames wait in the core)
        s.set_timeouts(Some(250), Some(cfg.write_ms));
        match s.read(&mut buf) {
            Ok(0) => return false,
            Ok(n) => core.push(&buf[..n]),
            Err(e) if e.kind == NetErrorKind::TimedOut => {
                if (plat::time_us() - since) / 1000 >= cfg.write_ms as u64 {
                    core.reset(stream, core2::CANCEL);
                    return false;
                }
            }
            Err(_) => return false,
        }
    }
}

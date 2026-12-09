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
// read, so a server cannot fill memory faster than the program reads, and what a request leaves
// unread gives the connection's window back when it is finished.  Writes queue in order and one
// thread at a time sends them, outside the lock, in pieces of 16 KiB: a request that does not
// write waits within its own deadline.  The writing thread -- a request's own, or a waiting one
// that takes over what another left -- looks at its deadline between pieces only: a piece is
// written with the timeout_ms the connection was made with (not a later caller's) for each wait
// of its socket write (cut short, it would break the connection for every request on it), and a
// write that moves on begins a new wait, so a peer that takes a piece a little at a time can
// keep the writer past its deadline for as long as it keeps taking bytes; one that takes none
// for timeout_ms ends the connection.  A request
// waits at most its client's timeout_ms without a word from the server for its stream (frames
// for it, a 1xx, its body taken by the windows), whatever else comes on the connection; with a
// deadline, at most until then, and nothing that comes after the deadline counts.  usable():
// the connection lives and takes requests (open waits for the server's limit of streams).
//
// The server: handlers run one after another on the connection's worker thread, while every
// stream's frames are read (multiplexed input and output, but a slow handler holds the streams
// after it); the request bodies of a connection together are at most max_body (413 past it), and
// the windows open only as bodies are taken within it.  A slow peer holds the worker as long as
// over HTTP/1.1 (ServerConfig::read_ms): a frame or a header block must be complete within
// read_ms, a request body must bring MIN_BODY_RATE after read_ms, an answer's data must move on
// within write_ms (however busy the rest of the connection), and a connection with nothing in
// progress goes after idle_ms (PINGs do not keep it); the clocks stand still while a handler
// runs.  Too slow for them: GOAWAY, and the connection ends.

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
use plat::sync::{Condvar, Mutex, MutexGuard};

use crate::client::HttpError;
use crate::http::{Body, Headers, Request, Response};
use crate::server::{Handler, ServerConfig, MIN_BODY_RATE};
use crate::Stream;

/// how long one read of the socket waits before deadlines and stops are looked at again
const SLICE_MS: u32 = 200;
/// a response's data waiting for the peer's windows before the handler's next piece is taken
const SEND_AHEAD: usize = 256 * 1024;
/// the client's writes go out in pieces of this size, a deadline looked at between them
const WRITE_PIECE: usize = 16 * 1024;

/// the length of what begins at `at` of the bytes a client's core gave: its preface or a frame
fn unit(out: &VecDeque<u8>, at: usize) -> Option<usize> {
    let (a, b, c) = (*out.get(at)?, *out.get(at + 1)?, *out.get(at + 2)?);
    // (as a length, "PRI" would be a frame of 5 MB: none goes)
    Some(if [a, b, c] == *b"PRI" { core2::PREFACE.len() } else { 9 + ((a as usize) << 16 | (b as usize) << 8 | c as usize) })
}

/// whole frames from the front, up to WRITE_PIECE bytes (one at least): what stays begins with a frame
fn piece(out: &mut VecDeque<u8>) -> Vec<u8> {
    let mut n = 0;
    while let Some(len) = unit(out, n) {
        if n > 0 && n + len > WRITE_PIECE {
            break;
        }
        n += len;
    }
    out.drain(..n.min(out.len())).collect()
}

/// the queue has a frame of the stream's request: its head or its content
fn queued(out: &VecDeque<u8>, stream: u32) -> bool {
    let mut at = 0;
    while let Some(len) = unit(out, at) {
        if matches!(out.get(at + 3), Some(&(core2::DATA | core2::HEADERS | core2::CONTINUATION))) && (0..4).all(|i| out.get(at + 5 + i) == Some(&stream.to_be_bytes()[i])) {
            return true;
        }
        at += len;
    }
    false
}

/// a field line no server takes (RFC 9113 8.2.1: an uppercase name is malformed, a stream error, no request
/// to process), without a change to HPACK's table: a literal "X: 1", not indexed
const NO_REQUEST: [u8; 5] = [0x00, 0x01, b'X', 0x01, b'1'];

/// what of a request given up is still in the queue: its DATA frames leave it -> how many, and their
/// content's bytes.  Its head cannot (the server's HPACK table needs it for the heads after it): it goes as
/// one the server does not act on, never ended and malformed, with the stream's reset behind it -- a
/// request its caller was told has timed out is not carried out later
fn give_up(out: &mut VecDeque<u8>, stream: u32) -> (usize, usize) {
    if !queued(out, stream) {
        return (0, 0);
    }
    let mut at = 0;
    let (mut frames, mut bytes, mut kept) = (0, 0, VecDeque::with_capacity(out.len() + 16));
    while let Some(len) = unit(out, at) {
        let mut f: Vec<u8> = out.range(at..(at + len).min(out.len())).copied().collect();
        at += len;
        let ours = f.len() >= 9 && f[5..9] == stream.to_be_bytes();
        match f.get(3) {
            Some(&core2::DATA) if ours => {
                frames += 1;
                bytes += len - 9;
            }
            Some(&(core2::HEADERS | core2::CONTINUATION)) if ours => {
                if f[3] == core2::HEADERS {
                    f[4] &= !core2::END_STREAM;
                }
                // the block's end: one more line, in this frame where every server takes one of that size, else
                // in one of its own (a server may take few more frames to a block than these)
                let end = f[4] & core2::END_HEADERS != 0;
                let fits = len - 9 + NO_REQUEST.len() <= WRITE_PIECE;
                if end && fits {
                    f.extend(NO_REQUEST);
                    let n = f.len() - 9;
                    f[..3].copy_from_slice(&(n as u32).to_be_bytes()[1..]);
                } else if end {
                    f[4] &= !core2::END_HEADERS;
                }
                kept.extend(f);
                if end && !fits {
                    kept.extend([0, 0, NO_REQUEST.len() as u8, core2::CONTINUATION, core2::END_HEADERS]);
                    kept.extend(stream.to_be_bytes());
                    kept.extend(NO_REQUEST);
                }
            }
            _ => kept.extend(f),
        }
    }
    *out = kept;
    (frames, bytes)
}

/// fields an HTTP/2 message may not carry (8.2.2), Host (it is :authority)
const DROPPED: [&str; 6] = ["connection", "keep-alive", "proxy-connection", "transfer-encoding", "upgrade", "host"];

fn timed_out() -> HttpError {
    HttpError::Net(NetError::new(NetErrorKind::TimedOut, 0))
}

/// a request's fields: the pseudo-headers, then the headers in lowercase without those HTTP/2
/// does not carry; Authorization, Proxy-Authorization and Cookie values under 20 bytes never
/// indexed (RFC 7541 7.1.3) -- a longer cookie or another header that carries a secret may enter
/// the HPACK table (as its compression wants)
/// (a classic CONNECT: :method and :authority alone, the target's authority form when it has one,
/// RFC 9113 8.5)
pub fn request_fields(method: &str, scheme: &str, authority: &str, target: &str, h: &Headers) -> Vec<Field> {
    let mut f = if method == "CONNECT" {
        let to = if !target.is_empty() && !target.starts_with('/') && target != "*" { target } else { authority };
        alloc::vec![Field::new(b":method", method.as_bytes()), Field::new(b":authority", to.as_bytes())]
    } else {
        alloc::vec![
            Field::new(b":method", method.as_bytes()),
            Field::new(b":scheme", scheme.as_bytes()),
            Field::new(b":authority", authority.as_bytes()),
            Field::new(b":path", target.as_bytes()),
        ]
    };
    fields_of(h, &mut f);
    f
}

fn fields_of(h: &Headers, f: &mut Vec<Field>) {
    // the fields Connection names are this connection's too (RFC 9110 7.6.1): they go with it
    let named: Vec<String> = h.0.iter().filter(|(k, _)| k.eq_ignore_ascii_case("connection")).flat_map(|(_, v)| v.split(',').map(|x| x.trim().to_ascii_lowercase())).filter(|x| !x.is_empty()).collect();
    for (k, v) in &h.0 {
        let k = k.to_ascii_lowercase();
        if DROPPED.contains(&k.as_str()) || named.contains(&k) || (k == "te" && !v.trim().eq_ignore_ascii_case("trailers")) {
            continue;
        }
        // TE: the one value HTTP/2 carries, as the token it is (a caller's "Trailers" too)
        let v = if k == "te" { "trailers" } else { v.trim() };
        let secret = k == "authorization" || k == "proxy-authorization" || (k == "cookie" && v.len() < 20);
        f.push(if secret { Field::secret(k.as_bytes(), v.as_bytes()) } else { Field::new(k.as_bytes(), v.as_bytes()) });
    }
}

/// the regular fields as Headers (None: a value that is not UTF-8); the Cookie fields a peer
/// split (HTTP/2 lets it, for compression) joined with "; " into one where the first stood, as
/// RFC 9113 8.2.3 asks before HTTP/1.1's view of them (Set-Cookie stays as many fields)
pub fn headers_of(fields: &[Field]) -> Option<Headers> {
    let mut h = Headers::new();
    let mut cookie: Option<usize> = None;
    for f in fields.iter().filter(|f| !f.name.starts_with(b":")) {
        let (k, v) = (core::str::from_utf8(&f.name).ok()?, core::str::from_utf8(&f.value).ok()?);
        if k == "cookie" {
            if let Some(i) = cookie {
                let c = &mut h.0[i].1;
                c.push_str("; ");
                c.push_str(v);
                continue;
            }
            cookie = Some(h.0.len());
        }
        h.add(k, v);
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
    /// this side found the server's message malformed: no answer, though a head came before
    wrong: bool,
    /// given up: what of it had not gone is out of the queue, or stands there as no request (once)
    given_up: bool,
    /// when the server last said something for it: a frame, or its request body taken further
    /// (it opened then too)
    at: u64,
    /// its request body waiting for the server's windows, when last looked at
    pending: usize,
    /// the request's deadline (finish's writes keep to it too), and its own timeout (the client
    /// that made it: a shared connection serves clients of other timeouts)
    deadline: Option<u64>,
    timeout_ms: u32,
    /// the interim answers (1xx) that came
    interim: usize,
    /// the end of quiet a wait on the stream holds now (each thing that comes moves it on, until
    /// what the wait is for is there: it is judged with that, not with what comes after), and
    /// whether something came past it: the stream was quiet longer than its timeout, though
    /// another thread read what came after
    quiet_until: Option<u64>,
    lapsed: bool,
    /// that wait is for the head (else for a piece of the body)
    for_head: bool,
}

impl Rx {
    /// what a wait for the head, or for a piece of the body, is for: there
    fn met(&self, head: bool) -> bool {
        self.reset.is_some() || if head { self.head.is_some() } else { !self.data.is_empty() || self.end }
    }
}

/// something came for the stream at `now`: past the end of quiet its wait holds, the stream was
/// quiet too long (lapsed); the quiet begins again from it
fn touch(r: &mut Rx, now: u64) {
    let (q, lapsed) = quiet_step(r.quiet_until, now, r.timeout_ms as u64 * 1000);
    r.quiet_until = q;
    r.lapsed |= lapsed;
    r.at = now;
}

/// after something came: what the stream's wait is for is there, its quiet is judged
fn settle(r: &mut Rx) {
    if r.met(r.for_head) {
        r.quiet_until = None;
    }
}

/// a wait's end of quiet (None: no wait) when something comes at `now` -> the next end of quiet
/// (`timeout_us` after it) and whether it came past the one before (the quiet lapsed)
#[doc(hidden)]
pub fn quiet_step(quiet_until: Option<u64>, now: u64, timeout_us: u64) -> (Option<u64>, bool) {
    match quiet_until {
        Some(q) => (Some(now.saturating_add(timeout_us)), now > q),
        None => (None, false),
    }
}

/// a request waiting for a place under the server's limit of streams: its end of quiet, which each
/// place that comes free in time moves on by its timeout, and whether one came past it
struct Place {
    quiet_until: u64,
    timeout_us: u64,
    lapsed: bool,
}

/// what a wait is for
#[derive(Clone, Copy)]
enum Who {
    /// a stream's head, or a piece of its body
    Head(u32),
    Body(u32),
    /// one of St::places
    Place(u64),
}

struct St {
    core: Conn,
    rx: BTreeMap<u32, Rx>,
    err: Option<HttpError>,
    reading: bool,
    /// the bytes for the socket, in order, whole frames (and the preface), and whether a thread is
    /// writing the ones before them now
    out: VecDeque<u8>,
    writing: bool,
    /// the requests waiting for a place, by a number of their own
    places: BTreeMap<u64, Place>,
    next_place: u64,
    /// when the last request was finished (a pool's idle time counts from there)
    idle_from: u64,
    /// callers holding it to open a request (Pool: not idle meanwhile)
    leases: usize,
    /// the socket failed (a read's end or error, a write's error): nothing more is written to
    /// it -- a protocol error leaves it to carry its GOAWAY
    sock_dead: bool,
    /// (tests) the answers that came for this connection's requests (1xx and heads), all told
    answers: u64,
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
        H2Client::new_by(s, timeout_ms, None)
    }

    /// as new, for a request with a deadline (plat::time_us): they go out within it, or the connection
    /// is none (TimedOut); its later writes have timeout_ms each (requests with other deadlines share
    /// it).  The call itself ends by the deadline over a stream that keeps to Stream::set_write_deadline
    /// (TCP, an SSH channel, TLS over them), over another once that one's write_all returns
    pub fn new_by(s: Box<dyn Stream>, timeout_ms: u32, deadline: Option<u64>) -> Result<Arc<H2Client>, HttpError> {
        let mut cfg = core2::Config::default();
        cfg.auto_window = false;
        let st = St { core: Conn::client(cfg), rx: BTreeMap::new(), err: None, reading: false, out: VecDeque::new(), writing: false, places: BTreeMap::new(), next_place: 0, idle_from: plat::time_us(), leases: 0, sock_dead: false, answers: 0 };
        // the write timeout is timeout_ms for good; a reader sets its read timeout each time
        // (the writer never touches it: a reader's shorter slice stays its own)
        // (these first ones within what the deadline leaves)
        let first_ms = match deadline {
            Some(d) => match d.saturating_sub(plat::time_us()).div_ceil(1000) {
                0 => return Err(timed_out()),
                left if timeout_ms == 0 => left.min(u32::MAX as u64) as u32,
                left => left.min(timeout_ms as u64) as u32,
            },
            None => timeout_ms,
        };
        s.set_timeouts(Some(SLICE_MS), Some(first_ms));
        if deadline.is_some() {
            s.set_write_deadline(deadline);
        }
        let c = Arc::new(H2Client { s, st: Mutex::new(st), cv: Condvar::new(), timeout_ms });
        let mut st = c.flush(c.st.lock(), deadline);
        if !st.out.is_empty() || deadline.is_some_and(|d| plat::time_us() >= d) {
            st.err.get_or_insert(timed_out());
        }
        if let Some(e) = st.err.clone() {
            // no connection: its drop ends the stream and writes nothing more (no rest of the
            // preface, no GOAWAY: either would wait past the deadline)
            st.sock_dead = true;
            return Err(e);
        }
        drop(st);
        if deadline.is_some() {
            c.s.set_write_deadline(None);
            c.s.set_timeouts(Some(SLICE_MS), Some(timeout_ms));
        }
        Ok(c)
    }

    /// the connection lives for requests: no error, no GOAWAY, stream ids left (a server at its
    /// limit of streams leaves it usable: open waits for one of them to end)
    pub fn usable(&self) -> bool {
        let st = self.st.lock();
        st.err.is_none() && st.core.takes_requests()
    }

    /// (tests) the answers (1xx and heads) that came for this connection's requests, all told,
    /// gone requests' too
    #[doc(hidden)]
    pub fn test_answers(&self) -> u64 {
        self.st.lock().answers
    }

    /// (tests) a thread that waits for the head of stream `id` (else for a piece of its body) until
    /// `quiet_until` and does not run while another reads `reads`, each at its time -> whether the
    /// stream was quiet too long before what it waits for came
    #[doc(hidden)]
    pub fn test_quiet(&self, id: u32, head: bool, quiet_until: u64, reads: &[(u64, &[u8])]) -> Option<bool> {
        let mut st = self.st.lock();
        let r = st.rx.get_mut(&id)?;
        (r.quiet_until, r.lapsed, r.for_head) = (Some(quiet_until), false, head);
        for (now, b) in reads {
            H2Client::take(&mut st, b, *now);
        }
        st.rx.get(&id).map(|r| r.lapsed)
    }

    /// (tests) a request that waits for a place until `quiet_until` (its timeout `timeout_us`) and does
    /// not run while another thread reads `reads`, each at its time -> whether no place came for too
    /// long before one did, and whether there is one now
    #[doc(hidden)]
    pub fn test_place(&self, quiet_until: u64, timeout_us: u64, reads: &[(u64, &[u8])]) -> (bool, bool) {
        let mut st = self.st.lock();
        st.places.insert(0, Place { quiet_until, timeout_us, lapsed: false });
        for (now, b) in reads {
            H2Client::take(&mut st, b, *now);
        }
        (st.places.remove(&0).is_some_and(|p| p.lapsed), st.core.can_request())
    }

    /// (tests) the requests waiting for a place under the server's limit now
    #[doc(hidden)]
    pub fn test_places(&self) -> usize {
        self.st.lock().places.len()
    }

    /// since when no request is open on it (None: one is, or a caller holds it to open one)
    pub fn idle_since(&self) -> Option<u64> {
        let st = self.st.lock();
        (st.rx.is_empty() && st.leases == 0).then_some(st.idle_from)
    }

    /// a caller took it to open a request: not idle until unlease (the pool does not let it go
    /// meanwhile)
    pub(crate) fn lease(&self) {
        self.st.lock().leases += 1;
    }

    pub(crate) fn unlease(&self) {
        let mut st = self.st.lock();
        st.leases = st.leases.saturating_sub(1);
        if st.leases == 0 && st.rx.is_empty() {
            st.idle_from = plat::time_us();
        }
    }

    /// the core's bytes join the queue; unless another thread is writing, this one sends the
    /// queue a piece at a time outside the lock, until it is empty or the deadline has passed
    /// (the rest waits for the next thread that flushes).  Before each piece the requests whose own
    /// deadline passed are given up: this thread sends nothing of them, whoever's they are
    fn flush<'a>(&'a self, mut st: MutexGuard<'a, St>, deadline: Option<u64>) -> MutexGuard<'a, St> {
        let out = st.core.take_out();
        st.out.extend(out);
        // a socket that failed takes nothing more; a protocol error's GOAWAY still goes
        while !st.writing && !st.sock_dead && !st.out.is_empty() && deadline.is_none_or(|d| plat::time_us() < d) {
            H2Client::lapse(&mut st, plat::time_us());
            if st.out.is_empty() {
                break;
            }
            let piece = piece(&mut st.out);
            st.writing = true;
            drop(st);
            let r = self.s.write_all(&piece);
            st = self.st.lock();
            st.writing = false;
            if let Err(e) = r {
                st.sock_dead = true;
                st.err.get_or_insert(HttpError::Net(e));
            }
            self.cv.notify_all();
        }
        st
    }

    /// requests whose time is over, by their deadline or a server that was quiet too long (what came after that
    /// lets nothing more of them go), and that still have something to send, in the queue or the core (their
    /// threads have not come to say so): as finish gives them up
    fn lapse(st: &mut St, now: u64) {
        let late: Vec<u32> = st.rx.iter().filter(|(id, r)| !r.given_up && (r.lapsed || r.deadline.is_some_and(|d| now >= d)) && (st.core.pending(**id) > 0 || queued(&st.out, **id))).map(|(id, _)| *id).collect();
        for id in late {
            H2Client::give_up(st, id, now);
        }
    }

    /// what of a request still waits does not go as one any more (give_up of the queue), and the server hears that the
    /// stream ended; a stream still open gives its place up
    fn give_up(st: &mut St, id: u32, now: u64) {
        // (once: the head that stands in the queue as no request is not to be made so again)
        if st.rx.get_mut(&id).is_none_or(|r| core::mem::replace(&mut r.given_up, true)) {
            return;
        }
        let out = st.core.take_out();
        st.out.extend(out);
        let (frames, bytes) = give_up(&mut st.out, id);
        // a place under the server's limit comes free only from a stream still open (one the
        // core closed freed its place then): no wait for one is moved on by this alone
        let (was, open) = (H2Client::ready(&st.core), st.core.is_open(id));
        // the stream goes first, with what of its upload the core still holds: the window the frames below
        // give back is the other streams', not its own again
        if open {
            st.core.reset(id, core2::CANCEL);
        }
        if frames > 0 {
            // (a stream the last of them ended here: the server hears of it, unless it reset it itself)
            let by_server = st.rx.get(&id).is_some_and(|r| r.reset.is_some());
            st.core.withdrawn(id, bytes, !open && !by_server);
        }
        if open {
            H2Client::events(st, now);
            if !was && H2Client::ready(&st.core) {
                H2Client::place(st, now);
            }
        }
        let out = st.core.take_out();
        st.out.extend(out);
    }

    /// a place under the server's limit is there since `now` (a stream ended, the limit went up, or
    /// no request goes on this connection any more)
    fn place(st: &mut St, now: u64) {
        for p in st.places.values_mut() {
            let (q, lapsed) = quiet_step(Some(p.quiet_until), now, p.timeout_us);
            p.quiet_until = q.unwrap_or(p.quiet_until);
            p.lapsed |= lapsed;
        }
    }

    /// a request waiting for a place has nothing more to wait for
    fn ready(core: &Conn) -> bool {
        core.can_request() || !core.takes_requests()
    }

    /// bytes read at `now`
    fn take(st: &mut St, bytes: &[u8], now: u64) {
        // (a place there before, not taken yet, came in time whatever comes now)
        let was = H2Client::ready(&st.core);
        st.core.push(bytes);
        H2Client::events(st, now);
        // (a stream's end gives none by itself: the limit may be lower by now, or 0)
        if !was && H2Client::ready(&st.core) {
            H2Client::place(st, now);
        }
    }

    /// what came from the core, at `now`
    fn events(st: &mut St, now: u64) {
        let St { core, rx, err, answers, .. } = st;
        let mut list = core.take_events();
        while !list.is_empty() {
            for e in core::mem::take(&mut list) {
                match e {
                    Event::Headers { stream, fields, end } => {
                        if let Some(r) = rx.get_mut(&stream) {
                            *answers += 1;
                            touch(r, now);
                            let status = pseudo(&fields, b":status").and_then(|s| s.parse().ok()).unwrap_or(0);
                            match headers_of(&fields) {
                                Some(h) => r.head = Some((status, h)),
                                None => {
                                    // a head this side cannot take: the stream goes both here and
                                    // in the core
                                    r.reset = Some(core2::PROTOCOL_ERROR);
                                    core.reset(stream, core2::PROTOCOL_ERROR);
                                }
                            }
                            r.end |= end;
                        }
                    }
                    Event::Data { stream, data, end } => match rx.get_mut(&stream) {
                        Some(r) => {
                            touch(r, now);
                            r.data.extend(data);
                            r.end |= end;
                        }
                        // nobody reads it: its share of the window comes back
                        None => core.consumed(stream, data.len()),
                    },
                    Event::Trailers { stream, .. } => {
                        if let Some(r) = rx.get_mut(&stream) {
                            touch(r, now);
                            r.end = true;
                        }
                    }
                    // a 1xx (103 Early Hints): a word from the server for the stream, no answer yet;
                    // past MAX_INTERIM of them none comes (as over HTTP/1.1): the stream goes, or
                    // 1xx every little while would hold the request without end
                    Event::Informational { stream, .. } => {
                        if let Some(r) = rx.get_mut(&stream) {
                            *answers += 1;
                            r.interim += 1;
                            if r.interim > crate::client::MAX_INTERIM {
                                r.reset = Some(core2::PROTOCOL_ERROR);
                                core.reset(stream, core2::CANCEL);
                            } else {
                                touch(r, now);
                            }
                        }
                    }
                    Event::Reset { stream, code, by_peer } => {
                        if let Some(r) = rx.get_mut(&stream) {
                            touch(r, now);
                            r.reset = Some(code);
                            r.wrong |= !by_peer;
                        }
                    }
                    Event::Failed { .. } => {
                        err.get_or_insert(HttpError::Bad);
                    }
                    _ => {}
                }
            }
            // (a stream reset just now ended)
            list = core.take_events();
        }
        // a request body the server's windows took further: it reads the stream
        for (id, r) in rx.iter_mut() {
            let p = core.pending(*id);
            if p < r.pending {
                touch(r, now);
            }
            r.pending = p;
            settle(r);
        }
        if core.dead() && err.is_none() {
            *err = Some(HttpError::Net(NetError::new(NetErrorKind::Reset, 0)));
        }
    }

    /// a wait ran out of time: its request is given up now (what of it waits: content goes no more, a head as no
    /// request), though its caller comes to finish it only later (another thread may send the queue
    /// before).  A piece another thread has taken from the queue to write goes as it is
    fn late(st: &mut St, who: Who) -> HttpError {
        if let Who::Head(id) | Who::Body(id) = who {
            if st.core.pending(id) > 0 || queued(&st.out, id) {
                H2Client::give_up(st, id, plat::time_us());
            }
        }
        timed_out()
    }

    /// the timeout of stream id's request
    fn timeout_of(&self, id: u32) -> u32 {
        self.st.lock().rx.get(&id).map_or(self.timeout_ms, |r| r.timeout_ms)
    }

    /// reads the socket (one thread at a time) until done says so -> the state, done still true;
    /// TimedOut at the deadline or at the end of quiet: for a stream quiet_ms after both the call
    /// and when the server last said something for it, for a place the one it holds (St::places);
    /// the connection's error
    fn wait<'a>(&'a self, deadline: Option<u64>, quiet_ms: u32, who: Who, done: &mut dyn FnMut(&mut St) -> bool) -> Result<MutexGuard<'a, St>, HttpError> {
        let start = plat::time_us();
        let mut buf = alloc::vec![0u8; 32 * 1024];
        let mut st = self.st.lock();
        // a wait on a stream: its quiet is the stream's to keep while another thread may read
        // (touch) -- a fresh one here
        let on = match who {
            Who::Head(id) | Who::Body(id) => Some(id),
            Who::Place(_) => None,
        };
        if let Some(r) = on.and_then(|id| st.rx.get_mut(&id)) {
            r.quiet_until = None;
            r.lapsed = false;
            r.for_head = matches!(who, Who::Head(_));
        }
        loop {
            // past the deadline nothing counts as done, an answer that came late neither
            if deadline.is_some_and(|d| plat::time_us() >= d) {
                return Err(H2Client::late(&mut st, who));
            }
            // quiet past its time before what came now (the read came back late, or another thread
            // read while this one slept): a timeout, before an answer, a place or a later error
            let lapsed = match who {
                Who::Head(id) | Who::Body(id) => st.rx.get(&id).is_some_and(|r| r.lapsed),
                Who::Place(k) => st.places.get(&k).is_some_and(|p| p.lapsed),
            };
            if lapsed {
                return Err(H2Client::late(&mut st, who));
            }
            if done(&mut st) {
                return Ok(st);
            }
            if let Some(e) = &st.err {
                return Err(e.clone());
            }
            let now = plat::time_us();
            let quiet = match who {
                Who::Head(id) | Who::Body(id) => start.max(st.rx.get(&id).map_or(0, |r| r.at)).saturating_add(quiet_ms as u64 * 1000),
                Who::Place(k) => st.places.get(&k).map_or(now, |p| p.quiet_until),
            };
            let until = deadline.map_or(quiet, |d| d.min(quiet));
            if now >= until {
                return Err(H2Client::late(&mut st, who));
            }
            if let Some(r) = on.and_then(|id| st.rx.get_mut(&id)) {
                r.quiet_until = Some(quiet);
            }
            let slice = (((until - now) / 1000).max(1) as u32).min(SLICE_MS);
            // what another thread left in the queue (its deadline came) goes out
            if !st.out.is_empty() && !st.writing {
                let before = st.out.len();
                st = self.flush(st, deadline);
                if st.out.len() < before {
                    continue;
                }
            }
            if st.reading {
                st = self.cv.wait_timeout(st, Some(slice)).0;
                continue;
            }
            st.reading = true;
            drop(st);
            self.s.set_timeouts(Some(slice), Some(self.timeout_ms));
            let got = self.s.read(&mut buf);
            st = self.st.lock();
            st.reading = false;
            match got {
                Ok(0) => {
                    st.sock_dead = true;
                    st.err.get_or_insert(HttpError::Bad);
                }
                Ok(n) => {
                    H2Client::take(&mut st, &buf[..n], plat::time_us());
                }
                Err(e) if e.kind == NetErrorKind::TimedOut => {}
                Err(e) => {
                    st.sock_dead = true;
                    st.err.get_or_insert(HttpError::Net(e));
                }
            }
            st = self.flush(st, deadline);
            self.cv.notify_all();
        }
    }

    /// a request on a new stream -> its id; Err with true: nothing of it reached the server
    /// (its GOAWAY, the connection gone before): it may go again on a new connection
    pub fn open(&self, fields: &[Field], body: &[u8], deadline: Option<u64>) -> Result<u32, (HttpError, bool)> {
        self.open_timed(fields, body, deadline, self.timeout_ms)
    }

    /// as open, the request's waits within its own timeout_ms (a client that took the shared
    /// connection with another timeout than the one that made it)
    pub fn open_timed(&self, fields: &[Field], body: &[u8], deadline: Option<u64>, timeout_ms: u32) -> Result<u32, (HttpError, bool)> {
        // the server's limit of streams: wait for one to end, timeout_ms at most after the last
        // one did (a limit of 0 that stays, however much else comes); one that ended only past
        // that gives no place any more; a GOAWAY ends the wait (no stream will come on this
        // connection); the lock kept from there on, so no other request takes the place
        // (a wait that timed out: the same may come on a new connection, no hint to go again)
        let place = {
            let mut st = self.st.lock();
            st.next_place += 1;
            let (k, timeout_us) = (st.next_place, timeout_ms as u64 * 1000);
            st.places.insert(k, Place { quiet_until: plat::time_us().saturating_add(timeout_us), timeout_us, lapsed: false });
            k
        };
        let mut st = match self.wait(deadline, timeout_ms, Who::Place(place), &mut |st| H2Client::ready(&st.core)) {
            Ok(st) => st,
            Err(e) => {
                self.st.lock().places.remove(&place);
                let late = matches!(&e, HttpError::Net(n) if n.kind == NetErrorKind::TimedOut);
                return Err((e, !late));
            }
        };
        st.places.remove(&place);
        // a place that came only after the deadline is not taken
        if deadline.is_some_and(|d| plat::time_us() >= d) {
            return Err((timed_out(), false));
        }
        // the connection failed already (another request's read or write): nothing goes
        if let Some(e) = st.err.clone() {
            return Err((e, true));
        }
        let Some(id) = st.core.request(fields, body.is_empty()) else {
            return Err((HttpError::Bad, true));
        };
        if !body.is_empty() {
            st.core.send(id, body);
            st.core.end(id);
        }
        let pending = st.core.pending(id);
        st.rx.insert(id, Rx { at: plat::time_us(), pending, deadline, timeout_ms, ..Rx::default() });
        drop(self.flush(st, deadline));
        Ok(id)
    }

    /// the answer's head (1xx skipped); Err with true: it may go again -- the server refused the
    /// stream (REFUSED_STREAM, its GOAWAY: not processed), or the connection ended before any
    /// answer, a 1xx included (processed or not, nobody knows: only an idempotent request should
    /// go again).  TimedOut: what of the request's content still waits by then does not go any more.  A head
    /// that waits goes later all the same (HPACK needs it), but made malformed and followed by a reset:
    /// no request the server acts on.  A piece that another thread is just writing (frames of 16 KiB
    /// together, or a single one) may go as it is
    pub fn head(&self, id: u32, deadline: Option<u64>) -> Result<(u16, Headers), (HttpError, bool)> {
        let quiet = self.timeout_of(id);
        let (r, mut st) = match self.wait(deadline, quiet, Who::Head(id), &mut |st| st.rx.get(&id).is_none_or(|r| r.met(true))) {
            Ok(st) => (Ok(()), st),
            // the time ran out: that is the answer, a head that came after it no success
            Err(e) if matches!(&e, HttpError::Net(n) if n.kind == NetErrorKind::TimedOut) => return Err((e, false)),
            Err(e) => (Err(e), self.st.lock()),
        };
        let Some(rx) = st.rx.get_mut(&id) else { return Err((HttpError::Bad, false)) };
        // a head that came in time counts, a reset after it too (RST_STREAM NO_ERROR after a whole
        // answer: the server stops a request body, as after its 413); body() then ends with the
        // end of the answer, or fails where the reset cut it short.  Not one whose message this side
        // found malformed after it (a 204 with content: nobody would read on to learn it)
        if rx.wrong {
            return Err((HttpError::Bad, false));
        }
        if let Some(h) = rx.head.take() {
            return Ok(h);
        }
        if let Some(code) = rx.reset {
            return Err((HttpError::Bad, code == core2::REFUSED_STREAM));
        }
        match r {
            // the connection ended before any answer (a shared one the server closed): as
            // HTTP/1.1's kept connection, the request may go again -- not after a 1xx (the
            // request reached the server, as HTTP/1.1's read_head judges it)
            Err(e) => Err((e, rx.interim == 0)),
            Ok(()) => Err((HttpError::Bad, false)),
        }
    }

    /// the body piece by piece to sink (false from it: stop) -> its length; past max: TooLarge
    pub fn body(&self, id: u32, max: u64, deadline: Option<u64>, sink: &mut dyn FnMut(&[u8]) -> bool) -> Result<u64, HttpError> {
        let mut total = 0u64;
        let quiet = self.timeout_of(id);
        loop {
            let (piece, end) = {
                let mut st = self.wait(deadline, quiet, Who::Body(id), &mut |st| st.rx.get(&id).is_none_or(|r| r.met(false)))?;
                let Some(rx) = st.rx.get_mut(&id) else { return Err(HttpError::Bad) };
                if rx.data.is_empty() && rx.reset.is_some() && !rx.end {
                    return Err(HttpError::Bad);
                }
                let piece: Vec<u8> = rx.data.drain(..).collect();
                let end = rx.end && rx.data.is_empty();
                // the window opens by what was taken
                st.core.consumed(id, piece.len());
                drop(self.flush(st, deadline));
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

    /// the request is done with: a stream still open in the core (not read to its end, an
    /// upload the server's early answer left behind, a head this side refused) is reset
    /// (CANCEL); what came and was not read gives the connection's window back, and so does what of
    /// its upload has not gone yet (a deadline passed between two writes): neither that nor a head
    /// that waited behind another thread's write is carried out later (give_up)
    pub fn finish(&self, id: u32) {
        let mut st = self.st.lock();
        if !st.rx.contains_key(&id) {
            return;
        }
        let now = plat::time_us();
        H2Client::give_up(&mut st, id, now);
        let Some(rx) = st.rx.remove(&id) else { return };
        if st.rx.is_empty() {
            st.idle_from = now;
        }
        st.core.consumed(id, rx.data.len());
        drop(self.flush(st, rx.deadline));
    }
}

impl Drop for H2Client {
    /// the last holder lets go: GOAWAY, then the end of the stream.  Bytes still here are those of a
    /// request whose deadline passed while the server took no more: neither they nor a GOAWAY behind
    /// them go now (that could wait for timeout_ms again), and TLS's goodbye does not wait either
    fn drop(&mut self) {
        let mut st = self.st.lock();
        if !st.out.is_empty() {
            drop(st);
            self.s.set_write_deadline(Some(plat::time_us()));
            return self.s.shutdown();
        }
        if st.err.is_none() {
            st.core.goaway(core2::NO_ERROR);
        }
        drop(self.flush(st, None));
        self.s.shutdown();
    }
}

// ------------------------------------------------------------------ the server

/// a request in progress
struct Incoming {
    fields: Vec<Field>,
    body: Vec<u8>,
    end: bool,
    /// when its head came: the body's clock starts there
    since: u64,
}

/// a server connection: the core, the requests coming in, the clocks a slow peer runs against
struct Srv<'a> {
    s: &'a dyn Stream,
    cfg: &'a ServerConfig,
    core: Conn,
    reqs: BTreeMap<u32, Incoming>,
    ready: VecDeque<u32>,
    /// the request bodies held now (at most max_body)
    buffered: usize,
    /// frames_read() when last looked at, and since when the input ends inside a frame (reset
    /// by every frame read whole)
    frames: u64,
    partial_at: Option<u64>,
    /// the header block that waits for its CONTINUATIONs (its identity) and since when
    block_at: Option<((u32, u64), u64)>,
    /// a request's body ended slower than MIN_BODY_RATE: the connection ends (as slow())
    body_late: bool,
    /// the preface came whole (its end is progress for the frame clock, as a frame is)
    preface: bool,
    /// since when nothing is in progress
    idle_at: u64,
    /// the connection ends (broken, or too slow for the clocks: GOAWAY went)
    done: bool,
    buf: Vec<u8>,
}

impl Srv<'_> {
    /// the core's events: requests and their bodies; a body's share of the windows comes back as
    /// it is taken here, within max_body (past it: 413)
    fn events(&mut self) {
        let now = plat::time_us();
        for e in self.core.take_events() {
            match e {
                Event::Headers { stream, fields, end } => {
                    if fields.iter().any(|f| f.name == b"expect" && f.value.eq_ignore_ascii_case(b"100-continue")) && !end {
                        self.core.informational(stream, &[Field::new(b":status", b"100")]);
                    }
                    self.reqs.insert(stream, Incoming { fields, body: Vec::new(), end, since: now });
                    if end {
                        self.ready.push_back(stream);
                    }
                }
                Event::Data { stream, data, end } => {
                    let n = data.len();
                    if let Some(r) = self.reqs.get_mut(&stream) {
                        self.buffered += n;
                        if self.buffered > self.cfg.max_body {
                            // the bodies of the connection together past max_body: 413
                            self.buffered -= r.body.len() + n;
                            self.reqs.remove(&stream);
                            self.core.respond(stream, &response_fields(413, &Headers::new(), Some(0)), true);
                            self.core.reset(stream, core2::NO_ERROR);
                        } else {
                            r.body.extend_from_slice(&data);
                            r.end |= end;
                            if end {
                                // the last piece within MIN_BODY_RATE too, or the handler never
                                // sees the body
                                if Srv::late_body(r, self.cfg, now) {
                                    self.body_late = true;
                                } else {
                                    self.ready.push_back(stream);
                                }
                            }
                        }
                    }
                    self.core.consumed(stream, n);
                }
                Event::Trailers { stream, .. } => {
                    if let Some(r) = self.reqs.get_mut(&stream) {
                        r.end = true;
                        if Srv::late_body(r, self.cfg, now) {
                            self.body_late = true;
                        } else {
                            self.ready.push_back(stream);
                        }
                    }
                }
                Event::Reset { stream, .. } => {
                    if let Some(r) = self.reqs.remove(&stream) {
                        self.buffered -= r.body.len();
                    }
                    self.ready.retain(|&i| i != stream);
                }
                _ => {}
            }
        }
    }

    /// what the core has to send goes out -> false: the connection broke
    fn write(&mut self) -> bool {
        let out = self.core.take_out();
        if !out.is_empty() && self.s.write_all(&out).is_err() {
            self.done = true;
        }
        !self.done
    }

    /// one read of the socket (250 ms at most), its events, then the clocks -> false: the
    /// connection ends
    fn read(&mut self) -> bool {
        self.read_for(250)
    }

    /// as read, waiting at most `ms` (at least 1) for bytes
    fn read_for(&mut self, ms: u32) -> bool {
        self.s.set_timeouts(Some(ms.max(1)), Some(self.cfg.write_ms));
        let mut late = false;
        match self.s.read(&mut self.buf) {
            Ok(0) => self.done = true,
            // the frame or header block begun before past read_ms when the rest comes: too late,
            // judged before push finishes it (a request so finished never reaches the handler)
            Ok(_) if self.late() => late = true,
            Ok(n) => {
                self.core.push(&self.buf[..n]);
                self.events();
            }
            Err(e) if e.kind == NetErrorKind::TimedOut => {}
            Err(_) => self.done = true,
        }
        if !self.done && (late || self.slow()) {
            // as HTTP/1.1 ends a connection too slow for its clocks
            self.core.goaway(core2::NO_ERROR);
            let _ = self.write();
            self.done = true;
        }
        !self.done
    }

    /// the peer too slow for the clocks: a frame unfinished for read_ms (from its first bytes, or
    /// the last frame read whole), a header block not done within read_ms, a request body under
    /// MIN_BODY_RATE after read_ms, nothing in progress for idle_ms
    fn slow(&mut self) -> bool {
        let now = plat::time_us();
        let (read, idle) = (self.cfg.read_ms as u64 * 1000, self.cfg.idle_ms as u64 * 1000);
        if self.core.frames_read() != self.frames || self.core.preface_done() != self.preface {
            self.frames = self.core.frames_read();
            self.preface = self.core.preface_done();
            self.partial_at = None;
        }
        if !self.core.partial() {
            self.partial_at = None;
        } else if now.saturating_sub(*self.partial_at.get_or_insert(now)) >= read {
            return true;
        }
        // each header block its own clock: one that ends and the next that begins in the same
        // read do not share it
        match (self.core.block_id(), self.block_at) {
            (None, _) => self.block_at = None,
            (Some(b), Some((was, t))) if b == was => {
                if now.saturating_sub(t) >= read {
                    return true;
                }
            }
            (Some(b), _) => self.block_at = Some((b, now)),
        }
        let rate = MIN_BODY_RATE.max(1) as u64;
        if self.body_late || self.reqs.values().any(|r| !r.end && now > r.since + read + r.body.len() as u64 * 1_000_000 / rate) {
            return true;
        }
        let busy = !self.reqs.is_empty() || self.core.active() > 0 || self.core.partial() || self.core.in_block();
        if busy {
            self.idle_at = now;
        }
        !busy && now.saturating_sub(self.idle_at) >= idle
    }

    /// a request's body slower than MIN_BODY_RATE after read_ms, judged when its end came
    fn late_body(r: &Incoming, cfg: &ServerConfig, now: u64) -> bool {
        now > r.since + cfg.read_ms as u64 * 1000 + r.body.len() as u64 * 1_000_000 / MIN_BODY_RATE.max(1) as u64
    }

    /// the frame unfinished, or the header block begun, before this read is past read_ms now
    fn late(&self) -> bool {
        let now = plat::time_us();
        let read = self.cfg.read_ms as u64 * 1000;
        self.partial_at.is_some_and(|t| self.core.partial() && now.saturating_sub(t) >= read) || self.block_at.is_some_and(|(b, t)| self.core.block_id() == Some(b) && now.saturating_sub(t) >= read)
    }

    /// the clocks stand still while this side works (a handler, a body's producer)
    fn pause(&mut self, us: u64) {
        self.idle_at += us;
        if let Some(t) = &mut self.partial_at {
            *t += us;
        }
        if let Some((_, t)) = &mut self.block_at {
            *t += us;
        }
        for r in self.reqs.values_mut() {
            r.since += us;
        }
    }
}

/// the answer's fields: :status, then the headers HTTP/2 carries; content-length when known
pub(crate) fn response_fields(status: u16, h: &Headers, len: Option<u64>) -> Vec<Field> {
    let mut f = alloc::vec![Field::new(b":status", format!("{}", status).as_bytes())];
    let mut h = h.clone();
    if let Some(n) = len {
        h.set("content-length", &format!("{}", n));
    }
    fields_of(&h, &mut f);
    // te belongs to requests only (RFC 9113 8.2.2): a handler's goes no further
    f.retain(|x| x.name != b"te");
    f
}

/// one HTTP/2 connection of the server, its requests in turn through the handler; `first`: bytes
/// already read (a plain connection's preface)
pub fn serve(s: &dyn Stream, peer: SocketAddr, id: Option<String>, cfg: &ServerConfig, handler: &Handler, stop: &AtomicBool, first: &[u8]) {
    let mut ccfg = core2::Config::default();
    // the windows open as the bodies are taken (Srv::events), not as frames come
    ccfg.auto_window = false;
    let now = plat::time_us();
    let mut srv = Srv {
        s,
        cfg,
        core: Conn::server(ccfg),
        reqs: BTreeMap::new(),
        ready: VecDeque::new(),
        buffered: 0,
        frames: 0,
        partial_at: None,
        block_at: None,
        body_late: false,
        preface: false,
        idle_at: now,
        done: false,
        buf: alloc::vec![0u8; 32 * 1024],
    };
    srv.core.push(first);
    let (mut served, mut stopping) = (0usize, false);
    loop {
        srv.events();
        while let Some(stream) = srv.ready.pop_front() {
            // a connection error came in the same read (its GOAWAY waits to go): no handler more
            if srv.core.dead() {
                break;
            }
            let Some(r) = srv.reqs.remove(&stream) else { continue };
            srv.buffered -= r.body.len();
            // past max_requests no handler sees a request: REFUSED_STREAM tells the client it was
            // not processed and may go again (RFC 9113 8.7)
            if served >= cfg.max_requests {
                srv.core.reset(stream, core2::REFUSED_STREAM);
                continue;
            }
            served += 1;
            answer(&mut srv, stream, r, peer, &id, handler);
            if srv.done || srv.core.dead() {
                break;
            }
        }
        if srv.done {
            break;
        }
        if (served >= cfg.max_requests || stop.load(Ordering::Relaxed)) && !stopping {
            srv.core.goaway(core2::NO_ERROR);
            stopping = true;
        }
        if !srv.write() || srv.core.dead() || (stopping && srv.reqs.is_empty() && srv.core.active() == 0) {
            break;
        }
        if !srv.read() {
            break;
        }
    }
    s.shutdown();
}

/// an answer's head -> whether it went.  One the core refuses (a 1xx or a status past 599 as the
/// handler's final answer, a malformed field) is a 500 instead, whole: the client gets an answer, and
/// the stream does not stay open
fn head_out(srv: &mut Srv, stream: u32, fields: &[Field], end: bool) -> bool {
    if srv.core.respond(stream, fields, end) {
        return true;
    }
    srv.core.respond(stream, &response_fields(500, &Headers::new(), Some(0)), true);
    false
}

/// a request through the handler, its answer out (a body as the windows take it)
fn answer(srv: &mut Srv, stream: u32, r: Incoming, peer: SocketAddr, id: &Option<String>, handler: &Handler) {
    let (method, target) = (pseudo(&r.fields, b":method").unwrap_or(""), pseudo(&r.fields, b":path").unwrap_or(""));
    let Some(mut headers) = headers_of(&r.fields) else {
        srv.core.respond(stream, &response_fields(400, &Headers::new(), Some(0)), true);
        return;
    };
    if let Some(a) = pseudo(&r.fields, b":authority") {
        if headers.get("host").is_none() {
            headers.set("host", a);
        }
    }
    if method == "CONNECT" {
        srv.core.respond(stream, &response_fields(405, &Headers::new(), Some(0)), true);
        return;
    }
    let req = Request { method: String::from(method), target: String::from(target), headers, body: r.body, peer: Some(peer), client_id: id.clone() };
    let t0 = plat::time_us();
    let resp = handler(&req);
    // the request body goes now: drain_to may read further requests while the answer goes,
    // and srv.buffered no longer counts this one
    drop(req);
    srv.pause(plat::time_us() - t0);
    let head = method == "HEAD";
    let Response { status, mut headers, body } = resp;
    // 204 and 304 carry no content (RFC 9110 15.3.5, 15.4.5), whatever the handler gave, and a
    // 204 no content-length (a 304 the handler's: the length a 200 would have, 8.6)
    if status == 204 || status == 304 {
        if status == 204 {
            headers.remove("content-length");
        }
        head_out(srv, stream, &response_fields(status, &headers, None), true);
        return;
    }
    match body {
        // HEAD: the handler's content-length stays (the length a GET would have, RFC 9110
        // 9.3.2), none without one; else an empty body is 0
        Body::Empty => {
            let len = if head { None } else { (status >= 200 && status != 204 && status != 304).then_some(0) };
            head_out(srv, stream, &response_fields(status, &headers, len), true);
        }
        Body::Bytes(b) => {
            let none = head || b.is_empty();
            if head_out(srv, stream, &response_fields(status, &headers, Some(b.len() as u64)), none) && !none {
                srv.core.send(stream, &b);
                srv.core.end(stream);
                drain(srv, stream);
            }
        }
        Body::Stream { len, mut next } => {
            if !head_out(srv, stream, &response_fields(status, &headers, len), head) || head {
                return;
            }
            let mut piece = Vec::new();
            loop {
                piece.clear();
                let t0 = plat::time_us();
                let more = next(&mut piece);
                srv.pause(plat::time_us() - t0);
                srv.core.send(stream, &piece);
                if !more {
                    srv.core.end(stream);
                    break;
                }
                // what the windows took goes out now (the head with it): a producer that waits
                // for its next piece does not hold back what is ready
                if !srv.write() {
                    return;
                }
                if srv.core.pending(stream) > SEND_AHEAD && !drain_to(srv, stream, SEND_AHEAD) {
                    return;
                }
            }
            drain(srv, stream);
        }
        // a protocol switch (101) has no place in HTTP/2 (8.6)
        Body::Upgrade(_) => {
            srv.core.respond(stream, &response_fields(500, &Headers::new(), Some(0)), true);
        }
    }
}

/// what waits on a stream goes out, reading the peer's frames meanwhile (its WINDOW_UPDATEs,
/// the other streams' requests), until all of it went
fn drain(srv: &mut Srv, stream: u32) {
    let _ = drain_to(srv, stream, 0);
}

/// ... until at most `upto` waits -> false: the connection or the stream ended.  The stream's
/// data not moving on for write_ms resets it (CANCEL), however busy the rest of the connection
/// (write_ms 0: no limit, as over HTTP/1.1)
fn drain_to(srv: &mut Srv, stream: u32, upto: usize) -> bool {
    let write_us = if srv.cfg.write_ms == 0 { u64::MAX } else { srv.cfg.write_ms as u64 * 1000 };
    let mut moved = (srv.core.pending(stream), plat::time_us());
    loop {
        if !srv.write() || srv.core.dead() || !srv.core.is_open(stream) {
            return false;
        }
        let left = srv.core.pending(stream);
        if left <= upto {
            return true;
        }
        let now = plat::time_us();
        if left < moved.0 {
            moved = (left, now);
        } else if now.saturating_sub(moved.1) >= write_us {
            srv.core.reset(stream, core2::CANCEL);
            return false;
        }
        // bytes waited for no longer than write_ms has left: a WINDOW_UPDATE after it is not
        // taken before the deadline is judged (it could let the rest of the answer go)
        let rest_ms = moved.1.saturating_add(write_us).saturating_sub(now) / 1000;
        if !srv.read_for(rest_ms.min(250) as u32) {
            return false;
        }
        // what this read let go (a WINDOW_UPDATE) counts only when it came within write_ms
        let left = srv.core.pending(stream);
        if left < moved.0 {
            let now = plat::time_us();
            if now.saturating_sub(moved.1) >= write_us {
                srv.core.reset(stream, core2::CANCEL);
                return false;
            }
            moved = (left, now);
        }
    }
}

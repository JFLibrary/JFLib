// client -- a blocking HTTP/1.1 and HTTP/2 client
//
//   Client::new().request("GET", &url, &headers, body) -> Result<Response, HttpError>
//   client.fetch(method, &url, &headers, body) -> Fetched { url: the last one, response }
//   client.get_to(&url, &headers, max, on)   a download piece by piece (Part::Head, Part::Data)
//   client.request_on(&stream, method, &url, &headers, body)   one request over a connection the
//                                            caller opened (no proxy, no pool, no redirects)
//   client.with_connector(Arc<dyn Fn(&Url, TcpStream) -> Result<Box<dyn Stream>, HttpError>>)
//   client.with_proxy(Proxy)          HTTP proxies (netio::proxy; Proxy::from_env)
//   client.with_pool(Arc<Pool>)       connections kept open for the next requests
//   client.with_cookies(Arc<Mutex<Jar>>)   netpkt::cookie's jar: Set-Cookie stored, Cookie sent
//   client.with_redirect_check(f)     f(from, to) before each redirect (false: the 3xx answer)
//   client.request_async(method, &url, &headers, body) -> future of the answer (the request on
//   plat::task's blocking pool: ui.spawn / block_on await it without blocking)
//   client.download(&url, &headers, path, &ctl) -> future of the status: the body into the file
//   (plat::AtomicFile: replaced only by a whole 2xx body), progress and cancel in ctl
//
// HTTP/2 (crate::h2) when the connector's TLS agreed on h2 (ALPN), or for http:// with h2c (prior
// knowledge, not through a proxy): with a pool, one connection an origin's requests share from
// any number of threads (the server's stream limit waits); a request the server refused or left
// out by GOAWAY, or one on a shared connection that ended before any answer, goes again on a new
// connection when its method is idempotent.  request_on stays HTTP/1.1.
//
// HTTP/3 (crate::h3, over QUIC) with Client::quic (the TLS settings of a QUIC connection to a URL,
// trust::system_quic for public servers): https:// goes over HTTP/3 when the QUIC handshake is
// done in connect_ms (and before the request's deadline), else over TCP as before; not through a
// proxy.  The fall back is the handshake's alone: once QUIC is up, a server that then does not
// answer the request is a timeout (timeout_ms, the deadline), not TCP -- except a request it
// refused or a connection that ended before any answer, which goes again over TCP when its
// method is idempotent.  A handshake this side's TLS refused (the server's certificate) is an
// error, never TCP under another trust.  An origin silent over QUIC for all of connect_ms goes
// over TCP for QUIC_RETRY_MS before QUIC is tried again (the client and its clones remember it, a
// clone with a longer connect_ms tries again sooner; an error at once is not remembered).  With a
// pool, one connection an origin's requests share, as HTTP/2's.
//
// The fields: connect_ms, timeout_ms (any single read or write), deadline_ms (a whole request,
// its redirects included: see below; 0: none), max_body (the body as it came and after decoding),
// user_agent, redirects (followed at most; 0: a 3xx answer comes back as it is) and decode.
//
// decode (on by default): without an Accept-Encoding or Range header of the caller's, a request
// offers "gzip, br" and a body in gzip, br, zstd (window up to 8 MiB, RFC 9659) or deflate (zlib)
// is decoded as it arrives, through compress's stream decoders; Content-Encoding and
// Content-Length then leave the answer's headers.  A body that does not decode is
// HttpError::Encoding; stacked or unknown codings come back as they are.
//
// Redirects (301, 302, 303, 307, 308 with a Location, RFC 9110 15.4): the Location is resolved
// against the request's URL (Url::join) and handed to the redirect check; one from https to http
// that it lets pass is refused (HttpError::Redirect);
// 303 (not after HEAD) and 301 / 302 after POST go on as GET without the body and its headers;
// to another origin, Authorization, Cookie, Proxy-Authorization and Host stay behind (the jar's
// cookies are those of the new URL).
//
// Answers are read as RFC 9112 6.3 says: a status line "HTTP/1.x NNN" with a code of 100 to 599,
// interim answers (1xx) skipped up to 16 of them, 101 refused (no upgrade was asked for); no body
// after HEAD or with 204 and 304 (whatever Content-Length says), else the body by
// Transfer-Encoding: chunked, else Content-Length, else up to the end of the connection.
// A connection carries another request (the pool, Session) only after a body of known length
// that was read to its end with no byte beyond it, and when neither side said close.
//
// deadline_ms: each address connected to gets connect_ms or the time left, whichever is less;
// every read waits for bytes only until the deadline (a TLS record that arrives in pieces too);
// a request is written in pieces of 16 KiB, each with the time left as its timeout -- a server
// that takes a piece byte by byte can still keep that piece's write going past the deadline; a
// write that runs out of time is TimedOut (over HTTP/2 each wait of a piece's socket write gets
// the connection's timeout_ms, since a piece cut short would break the shared connection for its
// other requests: the writing request stops between pieces at its deadline, a server that keeps
// taking bytes can hold it past that, and a waiting request is never held by another's write --
// but one that takes over the bytes another left in the queue writes them itself, under the same
// rule, and may so pass its own deadline or timeout_ms). Outside
// the deadline: the name lookup (the resolver's
// own timeouts) and the TLS handshake (the connector's: the socket's timeouts are set once, to
// the time left when it begins, and each of its reads and writes may take that long; a handshake
// that ends past the deadline, done or failed, is TimedOut).

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::future::Future;

use compress::stream::{Decode, Status};
use netpkt::cookie::{Asks, Jar, Origin};
use plat::aio::Ctl;
use plat::net::{NetError, NetErrorKind, SocketAddr, TcpStream};
use plat::sync::Mutex;
use plat::task::CancelToken;

use crate::h2::{self, H2Client};
use crate::h3::H3Client;
use netpkt::hpack::Field;
use crate::http::{self, Body, Headers, ReadError, Reader, Response};
use crate::proxy::{Endpoint, Proxy};
use crate::url::Url;
use crate::Stream;

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum HttpError {
    /// not an http(s) URL, or https without a connector
    Url(String),
    Net(NetError),
    /// the TLS layer refused (certificate, handshake)
    Tls(String),
    /// a malformed answer
    Bad,
    /// an answer over the size limit
    TooLarge,
    /// (download) the target file could not be created, written or put in place
    File,
    /// (download) cancelled through the Ctl, or the future was dropped
    Cancelled,
    /// a redirect that is not followed: from https to http, a Location that is not a URL, more
    /// than Client::redirects of them
    Redirect(String),
    /// the proxy refused the tunnel (its status; 407: it wants other credentials)
    Proxy(u16),
    /// the body does not decode as its Content-Encoding says
    Encoding,
}

impl core::fmt::Display for HttpError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            HttpError::Url(s) => write!(f, "invalid address: {}", s),
            HttpError::Net(e) => write!(f, "{}", e),
            HttpError::Tls(s) => write!(f, "TLS: {}", s),
            HttpError::Bad => f.write_str("malformed HTTP answer"),
            HttpError::TooLarge => f.write_str("answer too large"),
            HttpError::File => f.write_str("the file cannot be written"),
            HttpError::Cancelled => f.write_str("cancelled"),
            HttpError::Redirect(s) => write!(f, "redirect: {}", s),
            HttpError::Proxy(407) => f.write_str("the proxy wants credentials (407)"),
            HttpError::Proxy(s) => write!(f, "the proxy refused the connection ({})", s),
            HttpError::Encoding => f.write_str("the body does not decode as its Content-Encoding says"),
        }
    }
}

impl From<NetError> for HttpError {
    fn from(e: NetError) -> Self {
        HttpError::Net(e)
    }
}

/// the TLS layer over a TCP connection to the URL's origin (Client::with_connector): the pool
/// keeps connections per origin and connector, so the layer it makes may depend on the origin
/// alone, not on the rest of the URL.  A stream of one's own passes set_write_deadline on to the
/// connection, or writes may go on past deadline_ms (Stream::set_write_deadline)
pub type Connector = Arc<dyn Fn(&Url, TcpStream) -> Result<Box<dyn Stream>, HttpError> + Send + Sync>;

/// asked before a redirect is followed: (from, to) -> false: the 3xx answer is the result
pub type RedirectCheck = Arc<dyn Fn(&Url, &Url) -> bool + Send + Sync>;

/// a piece of an answer that Client::get_to streams
pub enum Part<'a> {
    /// the status and the headers (first)
    Head(u16, &'a Headers),
    /// the next bytes of the body
    Data(&'a [u8]),
}

/// an answer and the URL it came from (after redirects)
#[derive(Debug)]
pub struct Fetched {
    pub url: Url,
    pub response: Response,
}

/// interim answers (1xx) read before the final one at most (HTTP/2's too)
pub(crate) const MAX_INTERIM: usize = 16;
/// the body of a redirect that is followed: read (so the connection can go on) up to this
const REDIRECT_BODY: u64 = 64 << 10;
/// what a request offers when it decodes
const ACCEPT_ENCODING: &str = "gzip, br";
/// zstd's window in HTTP (RFC 9659 3: a decoder need not take more than 8 MiB)
const ZSTD_WINDOW: usize = 8 << 20;

#[derive(Clone)]
pub struct Client {
    pub connect_ms: u32,
    /// the longest wait for any read or write
    pub timeout_ms: u32,
    /// the longest a whole request may take, from connecting to the last byte of the body,
    /// redirects and retries included; what it bounds and what not: the module header (0: no
    /// limit beyond timeout_ms per read)
    pub deadline_ms: u32,
    pub max_body: usize,
    pub user_agent: String,
    /// redirects followed at most (0: a 3xx answer comes back as it is)
    pub redirects: u8,
    /// offer gzip and br and decode the body (see the module header)
    pub decode: bool,
    /// http:// over HTTP/2 with prior knowledge (RFC 9113 3.3), for servers known to speak it;
    /// https goes over HTTP/2 whenever the connector agrees on h2 (ALPN)
    pub h2c: bool,
    /// https over HTTP/3 (QUIC) first: the TLS settings of a connection to an origin (host,
    /// port: its trust, server name, sessions; the ALPN becomes "h3").  The pool shares one
    /// connection among all of the origin's requests through the same settings callback, so
    /// what it gives depends on the origin alone (a client of other settings makes connections
    /// of its own).  A server that does not answer over QUIC within connect_ms gets the request
    /// over TCP, and so do its next ones for QUIC_RETRY_MS (one that would give it more time than
    /// it had, through a clone with a longer connect_ms, tries QUIC again).  None: TCP only
    pub quic: Option<QuicTls>,
    /// origins that did not answer over QUIC lately, shared by clones
    quic_failed: Arc<Mutex<Vec<QuicFailed>>>,
    /// (tests) the addresses QUIC tries instead of the name's
    #[doc(hidden)]
    pub test_quic_addrs: Option<Vec<SocketAddr>>,
    /// (tests) a wait for QUIC's answer ends this much late
    #[doc(hidden)]
    pub test_quic_late_ms: u32,
    connector: Option<Connector>,
    proxy: Option<Proxy>,
    pool: Option<Arc<Pool>>,
    cookies: Option<Arc<Mutex<Jar>>>,
    redirect_check: Option<RedirectCheck>,
}

impl Default for Client {
    fn default() -> Self {
        Client::new()
    }
}

/// one request as it goes out
struct Hop<'a> {
    method: &'a str,
    url: &'a Url,
    headers: &'a Headers,
    body: &'a [u8],
}

/// the head of the final answer
struct Head {
    /// x of HTTP/1.x
    minor: u8,
    status: u16,
    headers: Headers,
}

/// "HTTP/1.x NNN[ reason]" -> (x, NNN)
fn status_line(start: &str) -> Option<(u8, u16)> {
    let b = start.strip_prefix("HTTP/1.")?.as_bytes();
    if b.len() < 5 || !b[0].is_ascii_digit() || b[1] != b' ' || !b[2..5].iter().all(u8::is_ascii_digit) || (b.len() > 5 && b[5] != b' ') {
        return None;
    }
    let status = (b[2] - b'0') as u16 * 100 + (b[3] - b'0') as u16 * 10 + (b[4] - b'0') as u16;
    (100..=599).contains(&status).then_some((b[0] - b'0', status))
}

/// the final answer's head, after up to MAX_INTERIM interim ones
fn read_head(rd: &mut Reader<'_>) -> Result<Head, ReadError> {
    for i in 0..=MAX_INTERIM {
        // only an end before the first answer is a closed connection (a reused one, to retry)
        let (start, headers) = rd.head().map_err(|e| if i > 0 && e == ReadError::Closed { ReadError::Bad } else { e })?;
        let (minor, status) = status_line(&start).ok_or(ReadError::Bad)?;
        if status == 101 {
            return Err(ReadError::Bad); // no upgrade was asked for
        }
        if status >= 200 {
            return Ok(Head { minor, status, headers });
        }
    }
    Err(ReadError::Bad)
}

fn read_err(e: ReadError) -> HttpError {
    match e {
        ReadError::Net(n) => HttpError::Net(n),
        ReadError::BodyTooLarge | ReadError::HeadTooLarge => HttpError::TooLarge,
        ReadError::Closed | ReadError::Bad => HttpError::Bad,
    }
}

fn reset() -> HttpError {
    HttpError::Net(NetError::new(NetErrorKind::Reset, 0))
}

fn timed_out() -> NetError {
    NetError::new(NetErrorKind::TimedOut, 0)
}

/// `ms`, or less when the deadline comes sooner; None when it has passed
fn left(ms: u32, deadline: Option<u64>) -> Option<u32> {
    let Some(d) = deadline else { return Some(ms) };
    let left = d.saturating_sub(plat::time_us()) / 1000;
    (left > 0).then(|| ms.min(left.min(u32::MAX as u64) as u32))
}

/// left(), TimedOut when the deadline has passed
fn within(ms: u32, deadline: Option<u64>) -> Result<u32, HttpError> {
    left(ms, deadline).ok_or_else(|| HttpError::Net(timed_out()))
}

/// Writes go out in pieces of this size, the deadline checked before each
const WRITE_PIECE: usize = 16 << 10;

/// how long an origin that did not answer over QUIC (Client::quic) goes over TCP before QUIC is
/// tried again
pub const QUIC_RETRY_MS: u64 = 300_000;

/// whether `granted` ms are all of a connect_ms of `connect`, but for a little setup: 50 ms, a quarter of a
/// short one at most (pub for tests)
#[doc(hidden)]
pub fn test_whole_time(granted: u64, connect: u64) -> bool {
    granted + (connect / 4).min(50) >= connect
}

/// an origin ("host:port") silent over QUIC for `us` (a client's whole connect_ms): until `until`, no
/// attempt that gives it no more time than that
struct QuicFailed {
    origin: String,
    us: u64,
    until: u64,
}

/// A stream whose reads and writes keep to a deadline: before each read and each piece of a
/// write, its timeouts become the time left (at most `ms`), and past the deadline they fail with
/// TimedOut; a write in many parts keeps to it as a whole (Stream::set_write_deadline, taken off
/// again at the end: the next request on a kept connection has its own).  Without a deadline it
/// passes everything on as it is
struct Bounded<'a> {
    s: &'a dyn Stream,
    ms: u32,
    deadline: Option<u64>,
    // a write ran out of time (the deadline or a write's own timeout): write_request only says
    // false, which is then TimedOut rather than Reset
    late: core::sync::atomic::AtomicBool,
}

impl<'a> Bounded<'a> {
    fn new(s: &'a dyn Stream, ms: u32, deadline: Option<u64>) -> Self {
        if deadline.is_some() {
            s.set_write_deadline(deadline);
        }
        Bounded { s, ms, deadline, late: core::sync::atomic::AtomicBool::new(false) }
    }

    // the error for a request write_request did not write, and whether a retry may help (not
    // when time ran out: the server is there but does not read)
    fn write_failed(&self) -> (HttpError, bool) {
        if self.late.load(core::sync::atomic::Ordering::Relaxed) {
            (HttpError::Net(timed_out()), false)
        } else {
            (reset(), true)
        }
    }

    fn pieces(&self, buf: &[u8]) -> plat::net::NetResult<()> {
        if self.deadline.is_none() {
            return self.s.write_all(buf);
        }
        for piece in buf.chunks(WRITE_PIECE) {
            self.limit()?;
            self.s.write_all(piece)?;
        }
        Ok(())
    }

    fn limit(&self) -> plat::net::NetResult<()> {
        if self.deadline.is_some() {
            let ms = left(self.ms, self.deadline).ok_or_else(timed_out)?;
            self.s.set_timeouts(Some(ms), Some(ms));
        }
        Ok(())
    }
}

impl Drop for Bounded<'_> {
    fn drop(&mut self) {
        if self.deadline.is_some() {
            self.s.set_write_deadline(None);
        }
    }
}

impl Stream for Bounded<'_> {
    fn read(&self, buf: &mut [u8]) -> plat::net::NetResult<usize> {
        self.limit()?;
        self.s.read(buf)
    }
    fn write_all(&self, buf: &[u8]) -> plat::net::NetResult<()> {
        let r = self.pieces(buf);
        if matches!(r, Err(e) if e.kind == NetErrorKind::TimedOut) {
            self.late.store(true, core::sync::atomic::Ordering::Relaxed);
        }
        r
    }
    fn set_timeouts(&self, read_ms: Option<u32>, write_ms: Option<u32>) {
        self.s.set_timeouts(read_ms, write_ms);
    }
    fn set_write_deadline(&self, by: Option<u64>) {
        self.s.set_write_deadline(by);
    }
    fn write_deadline(&self) -> Option<u64> {
        self.s.write_deadline()
    }
    fn shutdown(&self) {
        self.s.shutdown();
    }
    fn wait_readable(&self, ms: u32) -> bool {
        self.s.wait_readable(ms)
    }
    fn write_now(&self, buf: &[u8]) -> Option<plat::net::NetResult<usize>> {
        self.s.write_now(buf)
    }
    fn write_all_by(&self, buf: &[u8], by: Option<u64>) -> plat::net::NetResult<()> {
        self.s.write_all_by(buf, by)
    }
    fn end_is_clean(&self) -> bool {
        self.s.end_is_clean()
    }
}

fn is_redirect(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

fn idempotent(method: &str) -> bool {
    matches!(method, "GET" | "HEAD" | "PUT" | "DELETE" | "OPTIONS" | "TRACE")
}

/// the decoder of a body's Content-Encoding (None: identity, or one this client does not decode)
/// and whether its format may hold several streams in a row (gzip members, zstd frames)
fn decoder_of(h: &Headers) -> Option<(Box<dyn Decode>, bool)> {
    let mut codings = h
        .0
        .iter()
        .filter(|(k, _)| k.eq_ignore_ascii_case("content-encoding"))
        .flat_map(|(_, v)| v.split(','))
        .map(|t| t.trim())
        .filter(|t| !t.is_empty() && !t.eq_ignore_ascii_case("identity"));
    let c = codings.next()?;
    if codings.next().is_some() {
        return None; // stacked codings: left as they are
    }
    let c = c.to_ascii_lowercase();
    Some(match c.as_str() {
        "gzip" | "x-gzip" => (Box::new(compress::gzip::Decoder::new()), true),
        "br" => (Box::new(compress::brotli::Decoder::new()), false),
        "zstd" => (Box::new(compress::zstd::Decoder::new().with_window_max(ZSTD_WINDOW)), true),
        // "deflate" is zlib (RFC 9110 8.4.1.2)
        "deflate" => (Box::new(compress::zlib::Decoder::new()), false),
        _ => return None,
    })
}

/// a body's bytes through its decoder into `sink` (at most `max` decoded bytes in all)
struct Decoding {
    dec: Box<dyn Decode>,
    multi: bool,
    buf: Vec<u8>,
    total: u64,
    max: u64,
    ended: bool,
    fail: Option<HttpError>,
}

impl Decoding {
    fn feed(&mut self, mut input: &[u8], sink: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), HttpError> {
        loop {
            if self.ended {
                if input.is_empty() {
                    return Ok(());
                }
                if !self.multi {
                    return Err(HttpError::Encoding); // bytes after the stream
                }
                self.ended = false; // the next gzip member or zstd frame
            }
            let s = self.dec.decode(input, &mut self.buf).map_err(|_| HttpError::Encoding)?;
            input = &input[s.read..];
            if s.written > 0 {
                self.total += s.written as u64;
                if self.total > self.max {
                    return Err(HttpError::TooLarge);
                }
                if !sink(&self.buf[..s.written]) {
                    return Err(HttpError::Bad);
                }
            }
            match s.status {
                Status::End if s.read == 0 && s.written == 0 && !input.is_empty() && self.multi => return Err(HttpError::Encoding),
                Status::End => self.ended = true,
                Status::Output => {}
                Status::Input => return Ok(()),
            }
        }
    }
}

/// the body of an answer as a reader of it takes it: framed (chunked, Content-Length, to the
/// end), decoded where the client asked for it, at most `max` bytes either way
/// where a body's bytes come from: an HTTP/1.1 reader (its framing), or an HTTP/2 stream
enum Src<'r, 's> {
    H1 { rd: &'r mut Reader<'s>, until_close: bool },
    H2(&'r mut dyn FnMut(u64, &mut dyn FnMut(&[u8]) -> bool) -> Result<u64, HttpError>),
}

struct Incoming<'r, 's> {
    src: Src<'r, 's>,
    /// the headers as they came (the framing)
    raw: &'r Headers,
    dec: Option<(Box<dyn Decode>, bool)>,
    /// no body at all (HEAD, 204, 304)
    none: bool,
    /// read to its end
    done: bool,
}

impl Incoming<'_, '_> {
    /// the body as it came, piece by piece -> its length
    fn raw_to(&mut self, max: u64, sink: &mut dyn FnMut(&[u8]) -> bool) -> Result<u64, HttpError> {
        match &mut self.src {
            Src::H1 { rd, until_close } => rd.body_to(self.raw, max, *until_close, sink).map_err(read_err),
            Src::H2(f) => f(max, sink),
        }
    }

    /// the body piece by piece to `sink` (false from it: stop, Err(Bad)) -> its length (decoded)
    fn to(&mut self, max: u64, sink: &mut dyn FnMut(&[u8]) -> bool) -> Result<u64, HttpError> {
        if self.none {
            self.done = true;
            return Ok(0);
        }
        let Some((dec, multi)) = self.dec.take() else {
            let n = self.raw_to(max, sink)?;
            self.done = true;
            return Ok(n);
        };
        let mut d = Decoding { dec, multi, buf: vec![0u8; 16 << 10], total: 0, max, ended: false, fail: None };
        let mut raw = 0u64;
        let r = self.raw_to(max, &mut |piece| match {
            raw += piece.len() as u64;
            d.feed(piece, sink)
        } {
            Ok(()) => true,
            Err(e) => {
                d.fail = Some(e);
                false
            }
        });
        if let Some(e) = d.fail.take() {
            return Err(e);
        }
        r?;
        // the body ended: the stream must have ended with it (all its output is written); an
        // empty body is empty, whatever its Content-Encoding says (servers send that for nothing)
        if raw > 0 && !d.ended && d.dec.finish().is_err() {
            return Err(HttpError::Encoding);
        }
        self.done = true;
        Ok(d.total)
    }

    /// the whole body (at most max bytes)
    fn all(&mut self, max: usize) -> Result<Vec<u8>, HttpError> {
        let mut out = Vec::new();
        if self.dec.is_none() && self.raw.get("transfer-encoding").is_none() {
            if let Ok(Some(n)) = self.raw.content_length() {
                out.reserve((n.min(max as u64) as usize).min(1 << 20));
            }
        }
        self.to(max as u64, &mut |b| {
            out.extend_from_slice(b);
            true
        })?;
        Ok(out)
    }
}

type ReadFn<'f> = &'f mut dyn FnMut(u16, &Headers, &mut Incoming<'_, '_>) -> Result<Response, HttpError>;

/// a kept connection: the stream, the proxy it goes through as absolute-form requests, and the
/// TLS layer it was made with (held, so that its address in the key stays its own)
struct Idle {
    key: String,
    conn: Box<dyn Stream>,
    via: Option<Endpoint>,
    _tls: Option<Connector>,
    since_us: u64,
}

/// connections kept open between requests (Client::with_pool): per origin, proxy and TLS
/// layer, at most `per_host` HTTP/1.1 sockets and one HTTP/2 and one HTTP/3 connection (none
/// with per_host 0: nothing is kept), each `idle_ms` long (an HTTP/2 or HTTP/3 connection
/// idle_ms after its last request ended); `max_idle` of every kind together without a request
/// on them -- an HTTP/2 or HTTP/3 connection that carries requests stays and does not count.
/// With max_idle 0 nothing is kept either: requests at the same time share no connection then.
/// No timer runs: what is past idle_ms goes when a request next looks for a connection of its
/// kind (an HTTP/2 one past idle_ms waits for the next HTTP/2 take, HTTP/1.1 sockets for the
/// next HTTP/1.1 take), what is over max_idle at the next take or put of any kind; until then it
/// holds its socket
pub struct Pool {
    /// the three kinds under one lock: a place under max_idle is counted and taken at once
    lists: Mutex<Lists>,
    pub per_host: usize,
    pub max_idle: usize,
    pub idle_ms: u32,
}

#[derive(Default)]
struct Lists {
    idle: Vec<Idle>,
    /// HTTP/2 connections, one an origin's requests share (with the TLS layer they were made
    /// with, as Idle holds it)
    shared: Vec<(String, Arc<H2Client>, Option<Connector>)>,
    /// HTTP/3 connections, likewise
    shared3: Vec<(String, Arc<H3Client>, Option<QuicTls>)>,
}

impl Lists {
    fn len(&self) -> usize {
        self.idle.len() + self.shared.len() + self.shared3.len()
    }
}

impl Pool {
    /// 4 per host, 64 in all, 60 s
    pub fn new() -> Arc<Pool> {
        Pool::with_limits(4, 64, 60_000)
    }

    pub fn with_limits(per_host: usize, max_idle: usize, idle_ms: u32) -> Arc<Pool> {
        Arc::new(Pool { lists: Mutex::new(Lists::default()), per_host, max_idle, idle_ms })
    }

    /// the connections waiting for a request now: HTTP/1.1 sockets, and HTTP/2 and HTTP/3
    /// connections without one
    pub fn idle(&self) -> usize {
        let l = self.lists.lock();
        l.idle.len() + l.shared.iter().filter(|(_, c, _)| c.idle_since().is_some()).count() + l.shared3.iter().filter(|(_, c, _)| c.idle_since().is_some()).count()
    }

    /// the connections it holds now, those that carry requests too
    pub fn connections(&self) -> usize {
        self.lists.lock().len()
    }

    /// lets go of them all: each closes now, but for an HTTP/2 or HTTP/3 one that still carries requests
    /// -- those go on, and it closes with the last of them
    pub fn clear(&self) {
        // the connections go after the lock (an HTTP/2 one writes its GOAWAY as it goes)
        let gone = core::mem::take(&mut *self.lists.lock());
        drop(gone);
    }

    /// an HTTP/2 or HTTP/3 connection that has been without requests for idle_ms goes
    fn stale(&self, idle_since: Option<u64>, now: u64) -> bool {
        idle_since.is_some_and(|t| now.saturating_sub(t) >= self.idle_ms as u64 * 1000)
    }

    /// entries go until there is a place under max_idle for one more without a request:
    /// HTTP/1.1 sockets first, oldest first (each carries one request at a time), then HTTP/2
    /// and HTTP/3 connections without a request, the longest idle first; one that carries
    /// requests stays (its callers hold it anyway, the pool only shares it) and does not count
    /// -> their connections, to be dropped after the lock
    fn make_room(&self, l: &mut Lists) -> Vec<Gone> {
        self.trim(l, true)
    }

    /// entries go until those without a request are under max_idle (`reserve`: with a place for
    /// one more, as a put needs; a take only trims what is over) -> their connections
    fn trim(&self, l: &mut Lists, reserve: bool) -> Vec<Gone> {
        let cap = if reserve { self.max_idle } else { self.max_idle.saturating_add(1) };
        let mut gone = Vec::new();
        let mut since2: Vec<Option<u64>> = l.shared.iter().map(|(_, c, _)| c.idle_since()).collect();
        let mut since3: Vec<Option<u64>> = l.shared3.iter().map(|(_, c, _)| c.idle_since()).collect();
        loop {
            let waiting = l.idle.len() + since2.iter().flatten().count() + since3.iter().flatten().count();
            if waiting == 0 || waiting < cap {
                break;
            }
            if !l.idle.is_empty() {
                gone.push(Gone::H1(l.idle.remove(0)));
                continue;
            }
            let o2 = since2.iter().enumerate().filter_map(|(i, t)| t.map(|t| (t, i))).min();
            let o3 = since3.iter().enumerate().filter_map(|(i, t)| t.map(|t| (t, i))).min();
            match (o2, o3) {
                (Some((t2, i)), o3) if o3.is_none_or(|(t3, _)| t2 <= t3) => {
                    since2.remove(i);
                    gone.push(Gone::H2(l.shared.remove(i).1));
                }
                (_, Some((_, i))) => {
                    since3.remove(i);
                    gone.push(Gone::H3(l.shared3.remove(i).1));
                }
                _ => break,
            }
        }
        gone
    }

    /// the HTTP/3 connection to share for the key, leased (the pool keeps it while the lease
    /// lives); dead ones and those idle for idle_ms go, and what is over max_idle
    fn take_h3(&self, key: &str) -> Option<Leased<H3Client>> {
        let now = plat::time_us();
        let mut gone = Vec::new();
        let found = {
            let mut l = self.lists.lock();
            let (keep, drop_): (Vec<_>, Vec<_>) = core::mem::take(&mut l.shared3).into_iter().partition(|(_, c, _)| c.usable() && !self.stale(c.idle_since(), now));
            l.shared3 = keep;
            gone.extend(drop_.into_iter().map(|e| Gone::H3(e.1)));
            let found = l.shared3.iter().find(|(k, _, _)| k == key).map(|(_, c, _)| Leased::new(c.clone()));
            gone.extend(self.trim(&mut l, false));
            found
        };
        drop(gone);
        found
    }

    fn put_h3(&self, key: String, c: Arc<H3Client>, tls: Option<QuicTls>) {
        if self.per_host == 0 || self.max_idle == 0 {
            return;
        }
        let gone = {
            let mut l = self.lists.lock();
            let (keep, gone): (Vec<_>, Vec<_>) = core::mem::take(&mut l.shared3).into_iter().partition(|(_, c, _)| c.usable());
            l.shared3 = keep;
            let mut gone: Vec<Gone> = gone.into_iter().map(|e| Gone::H3(e.1)).collect();
            // a usable one of the key stays (another request made it at the same time, or this
            // one's retry needs a new one): the new one serves its own request unshared
            if !l.shared3.iter().any(|(k, _, _)| k == &key) {
                l.shared3.push((key, c, tls));
            }
            // leased (its request opens on it): it takes no place for an idle one
            gone.extend(self.trim(&mut l, false));
            gone
        };
        drop(gone);
    }

    /// the HTTP/2 connection to share for the key, if one lives (one at the server's limit of
    /// streams too: its open waits for a stream to end); dead ones, those a GOAWAY closed and
    /// those idle for idle_ms go
    fn take_h2(&self, key: &str) -> Option<Leased<H2Client>> {
        let now = plat::time_us();
        let mut gone = Vec::new();
        let found = {
            let mut l = self.lists.lock();
            let (keep, drop_): (Vec<_>, Vec<_>) = core::mem::take(&mut l.shared).into_iter().partition(|(_, c, _)| c.usable() && !self.stale(c.idle_since(), now));
            l.shared = keep;
            gone.extend(drop_.into_iter().map(|e| Gone::H2(e.1)));
            let found = l.shared.iter().find(|(k, _, _)| k == key).map(|(_, c, _)| Leased::new(c.clone()));
            gone.extend(self.trim(&mut l, false));
            found
        };
        drop(gone);
        found
    }

    fn put_h2(&self, key: String, c: Arc<H2Client>, tls: Option<Connector>) {
        if self.per_host == 0 || self.max_idle == 0 {
            return;
        }
        let gone = {
            let mut l = self.lists.lock();
            let (keep, gone): (Vec<_>, Vec<_>) = core::mem::take(&mut l.shared).into_iter().partition(|(_, c, _)| c.usable());
            l.shared = keep;
            let mut gone: Vec<Gone> = gone.into_iter().map(|e| Gone::H2(e.1)).collect();
            // a usable one of the key stays (another request made it at the same time, or this
            // one's retry needs a new one): the new one serves its own request unshared
            if !l.shared.iter().any(|(k, _, _)| k == &key) {
                l.shared.push((key, c, tls));
            }
            // leased (its request opens on it): it takes no place for an idle one
            gone.extend(self.trim(&mut l, false));
            gone
        };
        drop(gone);
    }

    fn take(&self, key: &str) -> Option<(Box<dyn Stream>, Option<Endpoint>)> {
        let now = plat::time_us();
        let (found, gone) = {
            let mut l = self.lists.lock();
            // (what goes is dropped after the lock, which every kind's requests need: a stream of a program's
            // own connector may take its time to end)
            let (keep, old): (Vec<_>, Vec<_>) = core::mem::take(&mut l.idle).into_iter().partition(|c| now.saturating_sub(c.since_us) < self.idle_ms as u64 * 1000);
            l.idle = keep;
            let mut gone: Vec<Gone> = old.into_iter().map(Gone::H1).collect();
            let mut found = None;
            while let Some(i) = l.idle.iter().rposition(|c| c.key == key) {
                let c = l.idle.remove(i);
                // bytes or an end while idle: the server closed it, or sent what nobody asked for
                if !c.conn.wait_readable(0) {
                    found = Some((c.conn, c.via));
                    break;
                }
                gone.push(Gone::H1(c));
            }
            gone.extend(self.trim(&mut l, false));
            (found, gone)
        };
        drop(gone);
        found
    }

    fn put(&self, key: String, conn: Box<dyn Stream>, via: Option<Endpoint>, tls: Option<Connector>) {
        if self.per_host == 0 || self.max_idle == 0 {
            return;
        }
        let gone = {
            let mut l = self.lists.lock();
            let mut gone = Vec::new();
            if l.idle.iter().filter(|c| c.key == key).count() >= self.per_host {
                if let Some(i) = l.idle.iter().position(|c| c.key == key) {
                    gone.push(Gone::H1(l.idle.remove(i)));
                }
            }
            gone.extend(self.make_room(&mut l));
            l.idle.push(Idle { key, conn, via, _tls: tls, since_us: plat::time_us() });
            gone
        };
        drop(gone);
    }
}

/// a connection the pool let go (dropped after its lock)
#[allow(dead_code)]
enum Gone {
    H1(Idle),
    H2(Arc<H2Client>),
    H3(Arc<H3Client>),
}

/// a multiplexed connection that lends itself out
trait Lease {
    fn lease(&self);
    fn unlease(&self);
}

impl Lease for H2Client {
    fn lease(&self) {
        H2Client::lease(self)
    }
    fn unlease(&self) {
        H2Client::unlease(self)
    }
}

impl Lease for H3Client {
    fn lease(&self) {
        H3Client::lease(self)
    }
    fn unlease(&self) {
        H3Client::unlease(self)
    }
}

/// a connection a caller holds to open a request on: not idle while it lives (the pool, which
/// counts and lets go only connections without a request, keeps it from the take to the open)
struct Leased<C: Lease>(Arc<C>);

impl<C: Lease> Leased<C> {
    fn new(c: Arc<C>) -> Leased<C> {
        c.lease();
        Leased(c)
    }
}

impl<C: Lease> core::ops::Deref for Leased<C> {
    type Target = C;
    fn deref(&self) -> &C {
        &self.0
    }
}

impl<C: Lease> Drop for Leased<C> {
    fn drop(&mut self) {
        self.0.unlease();
    }
}

impl Client {
    pub fn new() -> Client {
        Client {
            connect_ms: 5000,
            timeout_ms: 30_000,
            deadline_ms: 0,
            max_body: 64 << 20,
            user_agent: String::from("JFLib-netio"),
            redirects: 0,
            decode: true,
            h2c: false,
            quic: None,
            quic_failed: Arc::new(Mutex::new(Vec::new())),
            test_quic_addrs: None,
            test_quic_late_ms: 0,
            connector: None,
            proxy: None,
            pool: None,
            cookies: None,
            redirect_check: None,
        }
    }

    /// the TLS layer for https URLs
    pub fn with_connector(mut self, c: Connector) -> Client {
        self.connector = Some(c);
        self
    }

    /// requests go through these proxies (netio::proxy)
    pub fn with_proxy(mut self, p: Proxy) -> Client {
        self.proxy = Some(p);
        self
    }

    /// connections stay open for the next requests (keep-alive); clones of the client share them
    pub fn with_pool(mut self, p: Arc<Pool>) -> Client {
        self.pool = Some(p);
        self
    }

    /// cookies: what answers set is stored in the jar, a request without a Cookie header of the
    /// caller's sends the jar's for its URL (netpkt::cookie, with the public suffix list)
    pub fn with_cookies(mut self, jar: Arc<Mutex<Jar>>) -> Client {
        self.cookies = Some(jar);
        self
    }

    /// redirects: followed up to `n` (0: none)
    pub fn with_redirects(mut self, n: u8) -> Client {
        self.redirects = n;
        self
    }

    /// each redirect first asks f(from, to); false: the 3xx answer is the result
    pub fn with_redirect_check(mut self, f: RedirectCheck) -> Client {
        self.redirect_check = Some(f);
        self
    }

    /// the jar given to with_cookies
    pub fn cookies(&self) -> Option<&Arc<Mutex<Jar>>> {
        self.cookies.as_ref()
    }

    fn deadline(&self) -> Option<u64> {
        (self.deadline_ms > 0).then(|| plat::time_us() + self.deadline_ms as u64 * 1000)
    }

    // A TCP connection, within the deadline: the name lookup has the resolver's own timeouts
    // (the deadline is checked before and after it); each address tried gets connect_ms or the
    // time left, whichever is less
    fn tcp(&self, url: &Url, deadline: Option<u64>) -> Result<TcpStream, HttpError> {
        within(self.connect_ms, deadline)?;
        let addrs = crate::dns::resolve(&url.host, url.port)?;
        let mut last = NetError::new(NetErrorKind::NotFound, 0);
        let mut got = None;
        for a in &addrs {
            match TcpStream::connect(a, within(self.connect_ms, deadline)?) {
                Ok(s) => {
                    got = Some(s);
                    break;
                }
                Err(e) => last = e,
            }
        }
        let tcp = got.ok_or(HttpError::Net(last))?;
        let _ = tcp.set_nodelay(true);
        self.bound(&tcp, deadline)?;
        Ok(tcp)
    }

    // the client's timeout for each read and write on s, or the time left when that is less
    // (a kept connection gets this client's, not those of the one that opened it)
    fn bound(&self, s: &dyn Stream, deadline: Option<u64>) -> Result<(), HttpError> {
        let ms = within(self.timeout_ms, deadline)?;
        s.set_timeouts(Some(ms), Some(ms));
        Ok(())
    }

    fn tls(&self, url: &Url, tcp: TcpStream) -> Result<Box<dyn Stream>, HttpError> {
        let c = self.connector.as_ref().ok_or_else(|| HttpError::Url(String::from("https needs a TLS connector")))?;
        c(url, tcp)
    }

    /// open the connection a request to `url` goes over, directly (no proxy)
    pub fn connect(&self, url: &Url) -> Result<Box<dyn Stream>, HttpError> {
        let tcp = self.tcp(url, None)?;
        if url.is_https() { self.tls(url, tcp) } else { Ok(Box::new(tcp)) }
    }

    // a CONNECT tunnel through the proxy to url's host and port (RFC 9110 9.3.6)
    fn tunnel(&self, tcp: &TcpStream, ep: &Endpoint, url: &Url, deadline: Option<u64>) -> Result<(), HttpError> {
        let mut h = Headers::new();
        h.set("Host", &url.authority());
        h.set("User-Agent", &self.user_agent);
        if let Some(a) = ep.authorization() {
            h.set("Proxy-Authorization", a);
        }
        let s = Bounded::new(tcp, self.timeout_ms, deadline);
        if !http::write_request(&s, "CONNECT", &url.authority(), &h, &[]) {
            return Err(s.write_failed().0);
        }
        let mut rd = Reader::new(&s);
        rd.set_deadline(deadline);
        let head = read_head(&mut rd).map_err(read_err)?;
        if !(200..300).contains(&head.status) {
            return Err(HttpError::Proxy(head.status));
        }
        // the proxy's own bytes past its answer would pass for the server's
        if rd.has_buffered() {
            return Err(HttpError::Bad);
        }
        Ok(())
    }

    // a new connection for url: direct, to the proxy (http), or through its tunnel (https)
    fn open(&self, url: &Url, deadline: Option<u64>) -> Result<(Box<dyn Stream>, Option<Endpoint>), HttpError> {
        let Some(ep) = self.proxy.as_ref().and_then(|p| p.for_url(url)).cloned() else {
            let tcp = self.tcp(url, deadline)?;
            return Ok((if url.is_https() { self.tls_within(url, tcp, deadline)? } else { Box::new(tcp) }, None));
        };
        let tcp = self.tcp(&ep.url(), deadline)?;
        if !url.is_https() {
            return Ok((Box::new(tcp), Some(ep)));
        }
        self.tunnel(&tcp, &ep, url, deadline)?;
        Ok((self.tls_within(url, tcp, deadline)?, None))
    }

    // The TLS layer over tcp within the deadline.  The handshake is the connector's: the
    // socket's timeouts are set once, to the time left when the handshake begins, so each of its
    // reads and writes may take that long; a handshake that ends past the deadline, done or
    // failed, is TimedOut
    fn tls_within(&self, url: &Url, tcp: TcpStream, deadline: Option<u64>) -> Result<Box<dyn Stream>, HttpError> {
        self.bound(&tcp, deadline)?;
        let r = self.tls(url, tcp);
        within(self.timeout_ms, deadline)?;
        r
    }

    // What tells kept connections apart: the origin, the proxy with its credentials (a hash:
    // a tunnel or a proxy connection is not lent to a client with other ones), the TLS layer
    // (its address; the pool holds the connector while its connections wait, so the address
    // cannot pass to another one meanwhile)
    fn pool_key(&self, url: &Url) -> String {
        let via = match self.proxy.as_ref().and_then(|p| p.for_url(url)) {
            Some(e) => {
                let who = e.authorization().map(|a| crypto::sha256(a.as_bytes())).unwrap_or_default();
                format!("{}#{}", e.key(), who.iter().map(|b| format!("{:02x}", b)).collect::<String>())
            }
            None => String::new(),
        };
        let tls = self.connector.as_ref().map_or(0, |c| Arc::as_ptr(c) as *const () as usize);
        // a plain connection of h2c (HTTP/2 from its first byte) is no HTTP/1.1 connection: the
        // two never share an entry of the pool
        let mode = if self.h2c && !url.is_https() { "|h2c" } else { "" };
        format!("{}|{}|{}|{:x}{}", url.scheme, url.authority(), via, tls, mode)
    }

    // the cookies of the jar for a request (None: no jar, the caller's own header, or none)
    fn cookie_header(&self, req: &Hop) -> Option<String> {
        let jar = self.cookies.as_ref()?;
        if req.headers.get("cookie").is_some() {
            return None;
        }
        let now = plat::unix_time_ns().div_euclid(1_000_000_000);
        let safe = matches!(req.method, "GET" | "HEAD");
        let a = Asks { host: &req.url.host, path: req.url.path(), secure: req.url.is_https(), http: true, site: None, top: true, safe };
        Some(jar.lock().header(&a, now)).filter(|h| !h.is_empty())
    }

    fn store_cookies(&self, url: &Url, h: &Headers) {
        let Some(jar) = self.cookies.as_ref() else { return };
        let now = plat::unix_time_ns().div_euclid(1_000_000_000);
        let o = Origin { host: &url.host, path: url.path(), secure: url.is_https(), http: true };
        let mut jar = jar.lock();
        for (_, v) in h.0.iter().filter(|(k, _)| k.eq_ignore_ascii_case("set-cookie")) {
            let _ = jar.store(v, o, now);
        }
    }

    /// One request over `s` and its answer: the head to `read`, which reads the body.  `via`:
    /// the proxy that gets it in absolute form; `keep`: ask for keep-alive.  -> the answer and
    /// whether the connection may carry another request, or the error and whether the
    /// connection ended before any answer (a kept one the server had closed: worth a retry)
    // a request's headers as they go, whether its body is decoded, its target; `keep`: HTTP/1.1's
    // Connection (None: HTTP/2, which has none)
    fn prepare(&self, req: &Hop, via: Option<&Endpoint>, keep: Option<bool>) -> (Headers, bool, String) {
        let mut h = req.headers.clone();
        if h.get("host").is_none() {
            h.set("Host", &req.url.host_header());
        }
        if h.get("user-agent").is_none() {
            h.set("User-Agent", &self.user_agent);
        }
        if let Some(keep) = keep {
            h.set("Connection", if keep { "keep-alive" } else { "close" });
        }
        let decode = self.decode && req.method != "HEAD" && h.get("accept-encoding").is_none() && h.get("range").is_none();
        if decode {
            h.set("Accept-Encoding", ACCEPT_ENCODING);
        }
        if let Some(c) = self.cookie_header(req) {
            h.set("Cookie", &c);
        }
        let target = match via {
            Some(ep) => {
                if let Some(a) = ep.authorization() {
                    h.set("Proxy-Authorization", a);
                }
                format!("{}", req.url) // absolute form (RFC 9112 3.2.2)
            }
            None => {
                // credentials for a proxy are no business of the server's (RFC 9110 11.7.2)
                h.remove("proxy-authorization");
                req.url.target.clone()
            }
        };
        (h, decode, target)
    }

    // One request over an HTTP/2 connection and its answer: the head to `read`, which reads the
    // body.  -> the answer, or the error and whether nothing of it reached the server (the
    // stream refused, the GOAWAY: worth a retry on a new connection)
    fn on_h2(&self, c: &dyn Mux, req: &Hop, deadline: Option<u64>, read: ReadFn) -> Result<Response, (HttpError, bool)> {
        let (mut h, decode, target) = self.prepare(req, None, None);
        // Content-Length as HTTP/1.1's writer sets it: the body's own length (a caller's other
        // value would make the server reset the stream, an empty body's too); a GET without
        // one and without a body goes without it
        if !req.body.is_empty() || matches!(req.method, "POST" | "PUT" | "PATCH") || h.get("content-length").is_some() {
            h.set("content-length", &format!("{}", req.body.len()));
        }
        // (a caller's Host without the blanks around it, which are no part of the field's value:
        // RFC 9110 5.5)
        let authority = String::from(h.get("host").unwrap_or("").trim_matches([' ', '\t']));
        let fields = h2::request_fields(req.method, &req.url.scheme, &authority, &target, &h);
        let id = c.open(&fields, req.body, deadline, self.timeout_ms)?;
        let r = (|| {
            let (status, raw) = c.head(id, deadline)?;
            // a final status from 200 to 599 (the cores check 100-599 and pass 1xx by): another is
            // no answer, as over HTTP/1.1
            if !(200..600).contains(&status) {
                return Err((HttpError::Bad, false));
            }
            self.store_cookies(req.url, &raw);
            let none = req.method == "HEAD" || status == 204 || status == 304;
            let mut shown = raw.clone();
            let dec = if decode && !none { decoder_of(&raw) } else { None };
            if dec.is_some() {
                shown.remove("content-encoding");
                shown.remove("content-length");
            }
            let mut src = |max: u64, sink: &mut dyn FnMut(&[u8]) -> bool| c.body(id, max, deadline, sink);
            let mut body = Incoming { src: Src::H2(&mut src), raw: &raw, dec, none, done: false };
            read(status, &shown, &mut body).map_err(|e| (e, false))
        })();
        c.finish(id);
        r
    }

    fn on_stream(&self, s: &dyn Stream, req: &Hop, via: Option<&Endpoint>, keep: bool, deadline: Option<u64>, read: ReadFn) -> Result<(Response, bool), (HttpError, bool)> {
        let b = Bounded::new(s, self.timeout_ms, deadline);
        let s: &dyn Stream = &b;
        let (h, decode, target) = self.prepare(req, via, Some(keep));
        if !http::write_request(s, req.method, &target, &h, req.body) {
            return Err(b.write_failed());
        }
        let mut rd = Reader::new(s);
        rd.set_deadline(deadline);
        let head = match read_head(&mut rd) {
            Ok(h) => h,
            Err(ReadError::Closed) => return Err((HttpError::Bad, true)),
            Err(e) => return Err((read_err(e), false)),
        };
        self.store_cookies(req.url, &head.headers);
        let none = req.method == "HEAD" || head.status == 204 || head.status == 304;
        let te = head.headers.get("transfer-encoding").is_some();
        let cl = head.headers.get("content-length").is_some();
        let until_close = !none && !te && !cl;
        let mut shown = head.headers.clone();
        let dec = if decode && !none { decoder_of(&head.headers) } else { None };
        if dec.is_some() {
            shown.remove("content-encoding");
            shown.remove("content-length");
        }
        let mut body = Incoming { src: Src::H1 { rd: &mut rd, until_close }, raw: &head.headers, dec, none, done: false };
        let r = read(head.status, &shown, &mut body).map_err(|e| (e, false))?;
        let done = body.done;
        let alive = !head.headers.has_token("connection", "close") && (head.minor >= 1 || head.headers.has_token("connection", "keep-alive"));
        // TE with CL is a smuggling attempt or a broken server: the connection goes (RFC 9112 6.3)
        let again = keep && alive && done && !until_close && !(te && cl) && !rd.has_buffered();
        Ok((r, again))
    }

    // An HTTP/3 connection to the URL's origin: the pool's, or a new one (None: QUIC is not
    // asked for, goes through a proxy, the origin failed over QUIC lately, or the server did
    // not answer over it in connect_ms or before the deadline).  The handshake gets connect_ms
    // for the first two addresses together, no more than the deadline leaves; an origin that
    // had that whole time and did not answer goes over TCP for QUIC_RETRY_MS, except for a
    // request that would give it more (a clone's longer connect_ms)
    fn h3_for(&self, url: &Url, key: &Option<String>, deadline: Option<u64>) -> Result<Option<Leased<H3Client>>, HttpError> {
        let Some(make) = self.quic.as_ref() else { return Ok(None) };
        if !url.is_https() || self.proxy.as_ref().and_then(|p| p.for_url(url)).is_some() {
            return Ok(None);
        }
        // a pooled connection only for the same QUIC trust settings (the key names them): a
        // client of stricter ones never takes one made under looser ones
        let key = key.as_ref().map(|k| format!("{}|quic:{:x}", k, Arc::as_ptr(make) as *const () as usize));
        if let (Some(p), Some(k)) = (&self.pool, &key) {
            if let Some(c) = p.take_h3(k) {
                return Ok(Some(c));
            }
        }
        let origin = format!("{}:{}", url.host, url.port);
        let now = plat::time_us();
        let full = now + self.connect_ms as u64 * 1000;
        let until = deadline.map_or(full, |d| d.min(full));
        {
            let mut failed = self.quic_failed.lock();
            failed.retain(|f| f.until > now);
            if failed.iter().any(|f| f.origin == origin && until.saturating_sub(now) <= f.us) {
                return Ok(None);
            }
        }
        // no lookup for a request whose time is over (as TCP's open)
        if deadline.is_some_and(|d| plat::time_us() >= d) {
            return Err(HttpError::Net(timed_out()));
        }
        // the crate's resolver, as TCP's (plat's alone knows only literals and loopback names
        // on Linux)
        let addrs = match &self.test_quic_addrs {
            Some(a) => a.clone(),
            None => match crate::dns::resolve(&url.host, url.port) {
                Ok(a) => a,
                Err(_) => return Ok(None),
            },
        };
        let mut options = crate::quic::Options::default();
        options.timeout_ms = self.timeout_ms.max(1);
        options.test_late_ms = self.test_quic_late_ms;
        let mut got = None;
        // every attempt silent until its time ran out (not an error at once, not cut short), and
        // the time they had together (the name lookup may have taken some of connect_ms)
        let (mut silent, mut granted) = (true, 0u64);
        let tries: Vec<&SocketAddr> = addrs.iter().take(2).collect();
        // the attempts that ran out, each with the end of the time counted for it.  They go on beside the next
        // one: a server slower than its address's share is not silent
        let mut over: Vec<(Arc<H3Client>, u64)> = Vec::new();
        // whether this side could send nothing to an address
        let mut nowhere = false;
        // this side's TLS refused the server (its certificate, its name): a refusal, not QUIC missing -- no
        // fall back to TCP, whose trust may differ
        let refused = |e: &crate::quic::QuicError| match e {
            crate::quic::QuicError::Closed { app: false, code, by_peer: false, reason } if (0x100..0x200).contains(code) => {
                Some(HttpError::Tls(format!("QUIC handshake refused: {}", reason)))
            }
            _ => None,
        };
        for (i, &a) in tries.iter().enumerate() {
            // the first of two addresses gets half the time left, so a silent one leaves the
            // second its chance before the deadline; each attempt's end is fixed before its TLS
            // settings are made, so the wait keeps to it
            // (one reading of the clock for the time left and the attempt's end: a pause between
            // two would move the end past `until`)
            let t = plat::time_us();
            let left = until.saturating_sub(t) / 1000;
            let share = if i + 1 < tries.len() { left / 2 } else { left };
            if share == 0 {
                break;
            }
            let end = t + share * 1000;
            let tls = make(&url.host, url.port);
            let ms = end.saturating_sub(plat::time_us()) / 1000;
            // this address's share is used up by its settings: the next one has what is left
            if ms == 0 {
                continue;
            }
            options.connect_ms = ms.min(u32::MAX as u64) as u32;
            // the end itself, down to the handshake's wait: setting up the socket and its thread
            // takes from it, not adds to it
            options.connect_by = Some(end);
            let mut told = crate::h3::Attempt::default();
            match H3Client::connect_told(a, tls, options.clone(), &mut told, &|| {}) {
                Ok(c) => {
                    got = Some(c);
                    break;
                }
                // (the time the server had: from the first datagram on, none when this side's
                // setup took it all; to the end of the wait, which may come late)
                Err(crate::quic::QuicError::TimedOut) => {
                    let to = told.silent_to.map_or(end, |t| t.max(end).min(until));
                    granted += told.sent.map_or(0, |s| to.saturating_sub(s) / 1000);
                    over.extend(told.over.take().map(|c| (c, to)));
                }
                // this side could send nothing there: that says nothing of the server
                Err(crate::quic::QuicError::Net(_)) if told.sent.is_none() => nowhere = true,
                Err(e) => match refused(&e) {
                    Some(e) => return Err(e),
                    None => silent = false,
                },
            }
        }
        // The share of an address nothing can be sent to goes to the one that was silent for the other: its
        // handshake waits on (a new one would begin anew).  It has the whole time then and is remembered when it
        // stays silent; without that every request to a name with an address of a family this side lacks would
        // wait for a half again.  Not when a deadline cuts the time: that rest is TCP's
        if let (None, true, true, Some((c, to))) = (&got, nowhere, until == full, over.first()) {
            if plat::time_us() < until {
                if let (Err(crate::quic::QuicError::TimedOut), end) = c.wait_on(until) {
                    granted += end.min(until).saturating_sub(*to) / 1000;
                }
            }
        }
        // what came of the attempts that ran out meanwhile: an answer slower than its share, or a refusal
        let mut slow = None;
        if got.is_none() {
            for (c, _) in &over {
                match c.outcome() {
                    Some(Ok(())) => slow = slow.or(Some(c.clone())),
                    None | Some(Err(crate::quic::QuicError::TimedOut)) => {}
                    Some(Err(e)) => match refused(&e) {
                        Some(e) => return Err(e),
                        None => silent = false,
                    },
                }
            }
        }
        // a handshake done after the request's time for it is no connection to share.  One that was slow is there
        // when it is looked for, at the end of that time (some ms after it where a wait ends late): better than
        // a TCP connection yet to be made, so only the request's own end is looked at
        let past = |by: Option<u64>| by.is_some_and(|by| plat::time_us() >= by);
        if got.is_some() && past(Some(until)) || slow.is_some() && past(deadline) {
            return Ok(None);
        }
        let Some(c) = got.or(slow) else {
            // remembered only when the addresses something was sent to had the whole connect_ms to answer, but
            // for a little setup (50 ms, a quarter of a short one at most: a half that went to an address
            // nothing can be sent to is no setup), and stayed silent (not cut by the deadline or the
            // lookup).  An address this side cannot reach does not keep it from that, in either order: with a
            // silent one beside it every request would wait again
            if granted > 0 && silent && until == full && test_whole_time(granted, self.connect_ms as u64) {
                let us = self.connect_ms as u64 * 1000;
                let mut failed = self.quic_failed.lock();
                // (it covers the ones of less time before it; one of more time stays beside it)
                failed.retain(|f| f.origin != origin || f.us > us);
                failed.push(QuicFailed { origin, us, until: plat::time_us() + QUIC_RETRY_MS * 1000 });
            }
            return Ok(None);
        };
        let c = Leased::new(c);
        if let (Some(p), Some(k)) = (&self.pool, &key) {
            p.put_h3(k.clone(), c.0.clone(), self.quic.clone());
        }
        Ok(Some(c))
    }

    // one request on a kept or a new connection (a kept one that turns out closed: once more)
    fn hop(&self, req: &Hop, deadline: Option<u64>, read: ReadFn) -> Result<Response, HttpError> {
        let key = self.pool.as_ref().map(|_| self.pool_key(req.url));
        // HTTP/3 when asked for and the server answers over QUIC; a request it did not take goes
        // again over TCP
        if let Some(c) = self.h3_for(req.url, &key, deadline)? {
            match self.on_h2(&*c, req, deadline, read) {
                Ok(r) => return Ok(r),
                Err((e, unanswered)) if !(unanswered && idempotent(req.method)) => return Err(e),
                Err(_) => {}
            }
        }
        for attempt in 0..2 {
            // an HTTP/2 connection to the origin that the pool shares
            if let (Some(p), Some(k), 0) = (&self.pool, &key, attempt) {
                if let Some(c) = p.take_h2(k) {
                    match self.on_h2(&*c, req, deadline, read) {
                        Ok(r) => return Ok(r),
                        Err((e, unanswered)) if !(unanswered && idempotent(req.method)) => return Err(e),
                        Err(_) => continue,
                    }
                }
            }
            let kept = match (&self.pool, &key) {
                (Some(p), Some(k)) if attempt == 0 => p.take(k),
                _ => None,
            };
            let reused = kept.is_some();
            let (s, via) = match kept {
                Some(c) => c,
                None => self.open(req.url, deadline)?,
            };
            // HTTP/2: TLS agreed on h2, or h2c for http:// (not through a proxy)
            if via.is_none() && (s.alpn().as_deref() == Some("h2") || (self.h2c && !req.url.is_https())) {
                // leased before the pool shares it: kept there until the request is open
                let c = Leased::new(H2Client::new_by(s, self.timeout_ms, deadline)?);
                if let (Some(p), Some(k)) = (&self.pool, &key) {
                    p.put_h2(k.clone(), c.0.clone(), self.connector.clone());
                }
                match self.on_h2(&*c, req, deadline, read) {
                    Ok(r) => return Ok(r),
                    Err((e, unanswered)) if attempt == 1 || !(unanswered && idempotent(req.method)) => return Err(e),
                    Err(_) => continue,
                }
            }
            self.bound(&*s, deadline)?;
            match self.on_stream(&*s, req, via.as_ref(), key.is_some(), deadline, read) {
                Ok((r, again)) => {
                    match (&self.pool, key) {
                        (Some(p), Some(k)) if again => p.put(k, s, via, self.connector.clone()),
                        _ => s.shutdown(),
                    }
                    return Ok(r);
                }
                Err((e, unanswered)) => {
                    if !(reused && unanswered && idempotent(req.method)) {
                        return Err(e);
                    }
                }
            }
        }
        Err(HttpError::Bad)
    }

    // a request with its redirects -> the last URL and its answer
    fn run(&self, method: &str, url: &Url, headers: &Headers, body: &[u8], read: ReadFn) -> Result<(Url, Response), HttpError> {
        let deadline = self.deadline();
        let (mut m, mut u, mut h, mut b) = (String::from(method), url.clone(), headers.clone(), body);
        let mut hops = 0usize;
        loop {
            let mut next: Option<(Url, u16)> = None;
            let follow = self.redirects > 0;
            let r = {
                let (cur, check, limit) = (&u, &self.redirect_check, self.redirects as usize);
                self.hop(&Hop { method: &m, url: &u, headers: &h, body: b }, deadline, &mut |status, hd, inc| {
                    if follow && is_redirect(status) {
                        if let Some(loc) = hd.get("location") {
                            let to = cur.join(loc.trim()).ok_or_else(|| HttpError::Redirect(String::from("a Location that is not an http(s) URL")))?;
                            if check.as_ref().is_none_or(|f| f(cur, &to)) {
                                if cur.is_https() && !to.is_https() {
                                    return Err(HttpError::Redirect(format!("from https to http ({})", to)));
                                }
                                if hops >= limit {
                                    return Err(HttpError::Redirect(format!("more than {} redirects", limit)));
                                }
                                // its body is read (the connection can go on), up to a limit
                                let _ = inc.to(REDIRECT_BODY, &mut |_| true);
                                next = Some((to, status));
                                return Ok(Response { status, headers: hd.clone(), body: Body::Empty });
                            }
                        }
                    }
                    read(status, hd, inc)
                })?
            };
            let Some((to, status)) = next else { return Ok((u, r)) };
            hops += 1;
            // 303 (but HEAD), and 301 / 302 after a POST, go on as GET without the body
            if (status == 303 && m != "HEAD") || ((status == 301 || status == 302) && m == "POST") {
                m = String::from("GET");
                b = &[];
                for n in ["content-type", "content-length", "content-encoding", "content-language", "content-location", "transfer-encoding"] {
                    h.remove(n);
                }
            }
            // credentials stay with their origin
            if !u.same_origin(&to) {
                for n in ["authorization", "cookie", "proxy-authorization", "host"] {
                    h.remove(n);
                }
            }
            u = to;
        }
    }

    /// send one request and read the whole answer
    pub fn request(&self, method: &str, url: &Url, headers: &Headers, body: &[u8]) -> Result<Response, HttpError> {
        self.fetch(method, url, headers, body).map(|f| f.response)
    }

    /// request(), and the URL the answer came from (after redirects)
    pub fn fetch(&self, method: &str, url: &Url, headers: &Headers, body: &[u8]) -> Result<Fetched, HttpError> {
        let max = self.max_body;
        let (url, response) = self.run(method, url, headers, body, &mut |status, headers, inc| {
            let body = inc.all(max)?;
            Ok(Response { status, headers: headers.clone(), body: Body::Bytes(body) })
        })?;
        Ok(Fetched { url, response })
    }

    /// One request over a connection the caller opened (a socket of its own, a test's stream):
    /// the client's headers, cookies and decoding, no proxy, pool or redirects; the request asks
    /// to close the connection, and the stream stays open (with deadline_ms, its timeouts are
    /// the time left as the request goes).  HTTP/1.1 only: a stream that agreed on h2 (ALPN) is an
    /// error, nothing written
    pub fn request_on(&self, s: &dyn Stream, method: &str, url: &Url, headers: &Headers, body: &[u8]) -> Result<Response, HttpError> {
        if s.alpn().as_deref() == Some("h2") {
            return Err(HttpError::Tls(String::from("the stream agreed on h2 (ALPN); request_on speaks HTTP/1.1 only")));
        }
        let max = self.max_body;
        let req = Hop { method, url, headers, body };
        self.on_stream(s, &req, None, false, self.deadline(), &mut |status, headers, inc| {
            let body = inc.all(max)?;
            Ok(Response { status, headers: headers.clone(), body: Body::Bytes(body) })
        })
        .map(|(r, _)| r)
        .map_err(|(e, _)| e)
    }

    /// a GET whose answer goes piece by piece to `on` (downloads larger than memory): first
    /// Part::Head (false: skip the body), then Part::Data for every piece of the body (false:
    /// stop, Err(HttpError::Bad)).  The body may have up to `max` bytes.  Redirects the client
    /// follows do not reach `on`.  -> the status and the headers
    pub fn get_to(&self, url: &Url, headers: &Headers, max: u64, on: &mut dyn FnMut(Part<'_>) -> bool) -> Result<(u16, Headers), HttpError> {
        self.run("GET", url, headers, &[], &mut |status, headers, inc| {
            if on(Part::Head(status, headers)) {
                inc.to(max, &mut |b| on(Part::Data(b)))?;
            }
            Ok(Response { status, headers: headers.clone(), body: Body::Empty })
        })
        .map(|(_, r)| (r.status, r.headers))
    }

    pub fn get(&self, url: &Url, headers: &Headers) -> Result<Response, HttpError> {
        self.request("GET", url, headers, &[])
    }

    /// request() on the blocking pool (plat::task::spawn_blocking): a future of the answer
    pub fn request_async(&self, method: &str, url: &Url, headers: &Headers, body: Vec<u8>) -> impl Future<Output = Result<Response, HttpError>> + use<> {
        let (c, m, u, h) = (self.clone(), String::from(method), url.clone(), headers.clone());
        plat::task::spawn_blocking(move || c.request(&m, &u, &h, &body))
    }

    /// A GET whose body goes into the file at path, on the blocking pool.  The file is replaced
    /// like plat::write_file (plat::AtomicFile) and only by the whole body of a 2xx answer;
    /// other answers leave it alone.  ctl.progress counts the bytes (the total from
    /// Content-Length); ctl.cancel, or dropping the future, stops between pieces:
    /// Err(Cancelled), the file unchanged.  -> the status
    pub fn download(&self, url: &Url, headers: &Headers, path: &str, ctl: &Ctl) -> impl Future<Output = Result<u16, HttpError>> + use<> {
        let (c, u, h, p, ctl) = (self.clone(), url.clone(), headers.clone(), String::from(path), ctl.clone());
        plat::task::spawn_cancellable(move |gone| c.download_to(&u, &h, &p, &ctl, gone))
    }

    fn download_to(&self, url: &Url, headers: &Headers, path: &str, ctl: &Ctl, gone: &CancelToken) -> Result<u16, HttpError> {
        let stop = || ctl.cancel.is_cancelled() || gone.is_cancelled();
        if stop() {
            return Err(HttpError::Cancelled);
        }
        let mut file: Option<plat::AtomicFile> = None;
        let mut off = 0u64;
        let mut failed = false;
        let r = self.get_to(url, headers, u64::MAX, &mut |part| match part {
            Part::Head(status, h) => {
                if !(200..300).contains(&status) || stop() {
                    return false; // the body is skipped
                }
                if let Some(n) = h.get("content-length").and_then(|v| v.trim().parse::<u64>().ok()) {
                    ctl.progress.set_total(n);
                }
                file = plat::AtomicFile::create(path);
                failed = file.is_none();
                !failed
            }
            Part::Data(b) => {
                let Some(f) = file.as_ref().filter(|_| !stop()) else { return false };
                if f.write_at(off, b) != Some(b.len()) {
                    failed = true;
                    return false;
                }
                off += b.len() as u64;
                ctl.progress.set(off);
                true
            }
        });
        // the AtomicFile is dropped unless committed: its sibling goes, the file stays
        if stop() {
            return Err(HttpError::Cancelled);
        }
        if failed {
            return Err(HttpError::File);
        }
        let (status, _) = r?;
        if let Some(f) = file {
            if !f.commit() {
                return Err(HttpError::File);
            }
        }
        Ok(status)
    }
}

/// requests over one kept-alive connection (reconnected when the server closed it); the
/// client's proxy, cookies and decoding apply, its pool and redirects do not.  HTTP/1.1 only:
/// its client's connector must offer http/1.1 alone (trust::system_connector, not
/// system_connector_h2) -- a connection on which TLS agreed on h2 is refused before anything is
/// written to it
pub struct Session {
    client: Client,
    url: Url,
    conn: Option<(Box<dyn Stream>, Option<Endpoint>)>,
}

impl Session {
    pub fn new(client: Client, url: Url) -> Session {
        Session { client, url, conn: None }
    }

    pub fn url(&self) -> &Url {
        &self.url
    }

    fn once(&mut self, deadline: Option<u64>, method: &str, target: &str, headers: &Headers, body: &[u8], max_body: usize) -> Result<Response, (HttpError, bool)> {
        let reused = self.conn.is_some();
        if self.conn.is_none() {
            self.conn = Some(self.client.open(&self.url, deadline).map_err(|e| (e, false))?);
        }
        let (s, via) = self.conn.as_ref().ok_or((HttpError::Bad, false))?;
        // HTTP/1.1 on a connection that agreed on HTTP/2 would be garbage to the server
        if s.alpn().as_deref() == Some("h2") {
            self.conn = None;
            return Err((HttpError::Tls(String::from("the connection agreed on h2 (ALPN); a Session speaks HTTP/1.1 only")), false));
        }
        self.client.bound(&**s, deadline).map_err(|e| (e, false))?;
        let url = self.url.with_target(target);
        let req = Hop { method, url: &url, headers, body };
        let r = self.client.on_stream(&**s, &req, via.as_ref(), true, deadline, &mut |status, headers, inc| {
            let body = inc.all(max_body)?;
            Ok(Response { status, headers: headers.clone(), body: Body::Bytes(body) })
        });
        match r {
            Ok((r, again)) => {
                if !again {
                    self.conn = None;
                }
                Ok(r)
            }
            Err((e, unanswered)) => {
                self.conn = None;
                Err((e, reused && unanswered))
            }
        }
    }

    /// one request (an answer of at most `max_body` bytes)
    pub fn request(&mut self, method: &str, target: &str, headers: &Headers, body: &[u8], max_body: usize) -> Result<Response, HttpError> {
        // one deadline for both tries
        let deadline = self.client.deadline();
        for attempt in 0..2 {
            match self.once(deadline, method, target, headers, body, max_body) {
                Ok(r) => return Ok(r),
                // a request that may have run already is not sent twice
                Err((e, retry)) => {
                    if !(retry && idempotent(method) && attempt == 0) {
                        return Err(e);
                    }
                }
            }
        }
        Err(HttpError::Bad)
    }
}

/// "Bearer <token>" headers plus JSON content type
pub fn json_headers(token: &str) -> Headers {
    let mut h = Headers::new();
    h.set("Accept", "application/json");
    h.set("Content-Type", "application/json");
    if !token.is_empty() {
        h.set("Authorization", &format!("Bearer {}", token));
    }
    h
}

/// the TLS settings of a QUIC connection to an origin, its host and port (Client::quic): the
/// pool shares a connection among the origin's requests through the same callback
pub type QuicTls = Arc<dyn Fn(&str, u16) -> crate::tls::ClientConfig + Send + Sync>;

/// a connection many requests share at once: HTTP/2's or HTTP/3's
pub(crate) trait Mux {
    /// a request whose waits keep to `timeout_ms` (the client's own on a shared connection)
    fn open(&self, fields: &[Field], body: &[u8], deadline: Option<u64>, timeout_ms: u32) -> Result<u64, (HttpError, bool)>;
    fn head(&self, id: u64, deadline: Option<u64>) -> Result<(u16, Headers), (HttpError, bool)>;
    fn body(&self, id: u64, max: u64, deadline: Option<u64>, sink: &mut dyn FnMut(&[u8]) -> bool) -> Result<u64, HttpError>;
    fn finish(&self, id: u64);
}

impl Mux for H2Client {
    fn open(&self, fields: &[Field], body: &[u8], deadline: Option<u64>, timeout_ms: u32) -> Result<u64, (HttpError, bool)> {
        H2Client::open_timed(self, fields, body, deadline, timeout_ms).map(|id| id as u64)
    }
    fn head(&self, id: u64, deadline: Option<u64>) -> Result<(u16, Headers), (HttpError, bool)> {
        H2Client::head(self, id as u32, deadline)
    }
    fn body(&self, id: u64, max: u64, deadline: Option<u64>, sink: &mut dyn FnMut(&[u8]) -> bool) -> Result<u64, HttpError> {
        H2Client::body(self, id as u32, max, deadline, sink)
    }
    fn finish(&self, id: u64) {
        H2Client::finish(self, id as u32)
    }
}

impl Mux for H3Client {
    fn open(&self, fields: &[Field], body: &[u8], deadline: Option<u64>, timeout_ms: u32) -> Result<u64, (HttpError, bool)> {
        H3Client::open_timed(self, fields, body, deadline, timeout_ms)
    }
    fn head(&self, id: u64, deadline: Option<u64>) -> Result<(u16, Headers), (HttpError, bool)> {
        H3Client::head(self, id, deadline)
    }
    fn body(&self, id: u64, max: u64, deadline: Option<u64>, sink: &mut dyn FnMut(&[u8]) -> bool) -> Result<u64, HttpError> {
        H3Client::body(self, id, max, deadline, sink)
    }
    fn finish(&self, id: u64) {
        H3Client::finish(self, id)
    }
}

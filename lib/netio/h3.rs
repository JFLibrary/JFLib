// h3 -- HTTP/3 over QUIC (RFC 9114; netpkt::h3 driven by netio::quic): a client's connection
// that many requests share at once (client::Client takes it with Client::quic), and a server whose
// requests go through a netio::server Handler
//
//   H3Client::connect(addr, tls, options)   open(fields, body, deadline) -> stream;
//                     head(id, deadline) -> (status, headers); body(id, max, deadline, sink);
//                     finish(id); usable()  (the crate's client drives these)
//   H3Server::start(addr, tls, cfg, handler, options)   local_addr(), stop(); start_with(...,
//                     identify): the identity a client's certificate proves, as TCP's Wrap gives it
//
// The client: its thread reads the socket and keeps each stream's answer; a body is read from
// the stream as the program takes it, so QUIC's windows bound what a server can send ahead.
// connect waits Options::connect_ms for the handshake (0: timeout_ms); each wait of a request
// (a stream, room for its body, the head, the next piece of the body) at most timeout_ms, or
// until its deadline when that comes sooner.  The
// server: a thread per connection takes its requests in turn (a request's body whole, at most
// cfg.max_body; 413 past it), runs the handler and sends the answer as the stream takes it
// (Body::Stream piece by piece); GOAWAY after cfg.max_requests.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, VecDeque};
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};

use netpkt::h3::{self as core3, Event as E3, H3Error};
use netpkt::hpack::Field;
use netpkt::quic::{Conn, Event};
use plat::net::{NetError, NetErrorKind, SocketAddr};
use plat::sync::Mutex;

use crate::client::HttpError;
use crate::http::{Body, Headers, Request, Response};
use crate::quic::{self as q, Core, Inner, Options, Proto, QuicError};
use crate::server::{Handler, ServerConfig, MIN_BODY_RATE};
use crate::tls;

/// an answer as it comes (the client's)
#[derive(Default)]
struct Rx {
    head: Option<(u16, Headers)>,
    /// an answer came (a 1xx or the final head, taken or not): the request reached the server
    answered: bool,
    reset: Option<u64>,
    /// this side found the server's message malformed: no answer, though a head came before
    wrong: bool,
    /// the request's own timeout (a client that took the shared connection with another one)
    timeout_ms: u32,
}

/// HTTP/3 as netio::quic drives it: the core and what the program has not taken yet
pub(crate) struct H3 {
    pub(crate) h: core3::Conn,
    rx: BTreeMap<u64, Rx>,
    /// a server's request heads in the order they came
    requests: VecDeque<(u64, Vec<Field>, bool)>,
    goaway: bool,
    /// when a client's last request was finished (a pool's idle time counts from there)
    idle_from: u64,
    /// callers holding it to open a request (Pool: not idle meanwhile)
    leases: usize,
    /// a client: the answers (1xx and heads) that came for its requests, all told (tests)
    answers: u64,
}

impl H3 {
    fn new(c: Conn) -> H3 {
        H3 { h: core3::Conn::new(c, core3::Config::default()), rx: BTreeMap::new(), requests: VecDeque::new(), goaway: false, idle_from: plat::time_us(), leases: 0, answers: 0 }
    }
}

impl Proto for H3 {
    fn conn(&self) -> &Conn {
        &self.h.q
    }
    fn conn_mut(&mut self) -> &mut Conn {
        &mut self.h.q
    }
    fn recv(&mut self, d: &mut [u8], from: netpkt::quic::Addr, now: u64) {
        self.h.recv(d, from, now)
    }
    fn on_timeout(&mut self, now: u64) {
        self.h.on_timeout(now)
    }
    fn timeout(&self) -> Option<u64> {
        self.h.timeout()
    }
    fn send(&mut self, buf: &mut [u8], now: u64) -> Option<(usize, netpkt::quic::Addr)> {
        self.h.send(buf, now)
    }
    fn events(&mut self) -> Vec<Event> {
        let mut out = Vec::new();
        for e in self.h.take_events() {
            match e {
                E3::Connected => out.push(Event::Connected),
                E3::Closed { app, code, reason, by_peer } => out.push(Event::Closed { app, code, reason, by_peer }),
                E3::Quic(e) => out.push(e),
                E3::Headers { stream, fields, end } => {
                    if self.h.is_server() {
                        self.requests.push_back((stream, fields, end));
                    } else if let Some(rx) = self.rx.get_mut(&stream) {
                        rx.answered = true;
                        self.answers += 1;
                        let status = fields.iter().find(|f| f.name == b":status").and_then(|f| core::str::from_utf8(&f.value).ok()).and_then(|s| s.parse().ok()).unwrap_or(0);
                        match crate::h2::headers_of(&fields) {
                            Some(h) => rx.head = Some((status, h)),
                            None => rx.reset = Some(core3::H3_MESSAGE_ERROR),
                        }
                    }
                }
                E3::Reset { stream, code, by_peer } => {
                    if let Some(rx) = self.rx.get_mut(&stream) {
                        rx.reset = Some(code);
                        rx.wrong |= !by_peer;
                    }
                    self.requests.retain(|r| r.0 != stream);
                }
                E3::GoAway { .. } => self.goaway = true,
                E3::Informational { stream, .. } => {
                    if let Some(rx) = self.rx.get_mut(&stream) {
                        rx.answered = true;
                        self.answers += 1;
                    }
                }
                E3::Data { .. } | E3::Trailers { .. } => {}
            }
        }
        out
    }
}

fn timed_out() -> HttpError {
    HttpError::Net(NetError::new(NetErrorKind::TimedOut, 0))
}

fn http_err(e: QuicError) -> HttpError {
    match e {
        QuicError::Net(n) => HttpError::Net(n),
        QuicError::TimedOut => timed_out(),
        QuicError::Closed { .. } => HttpError::Net(NetError::new(NetErrorKind::Reset, 0)),
        QuicError::Stream(_) => HttpError::Bad,
    }
}

// ------------------------------------------------------------------ the client

/// an HTTP/3 connection a client's requests share
pub struct H3Client {
    inner: Arc<Inner<H3>>,
    driver: Mutex<Option<plat::Thread>>,
}

/// what became of an attempt to connect (H3Client::connect_told)
#[derive(Default)]
pub(crate) struct Attempt {
    /// when the first datagram went (None: none did, the time was over before it, so the server had none to
    /// answer in)
    pub(crate) sent: Option<u64>,
    /// how long its answer was waited for without a handshake done: a system may end a wait late (macOS puts
    /// timers together, tens of ms), and the server had that time as well.  None: no wait, or it came late
    pub(crate) silent_to: Option<u64>,
    /// the connection whose handshake did not come in time.  It goes on while its caller keeps it: a server
    /// slower than one address's share of the time may still answer (outcome, wait_on)
    pub(crate) over: Option<Arc<H3Client>>,
}

impl H3Client {
    /// connects (ALPN "h3"; `tls` names the server, its trust and sessions); returns once the
    /// handshake is complete, or at once when 0-RTT goes (Options::early): safe requests (GET, HEAD,
    /// OPTIONS, TRACE) go in it, the others once the handshake is complete
    pub fn connect(addr: &SocketAddr, tls: tls::ClientConfig, options: Options) -> Result<Arc<H3Client>, QuicError> {
        H3Client::connect_told(addr, tls, options, &mut Attempt::default(), &|| {})
    }

    /// as connect; `told` says what became of it, with an error too; `setup` (tests) runs before the first
    /// datagram
    pub(crate) fn connect_told(addr: &SocketAddr, mut tls: tls::ClientConfig, options: Options, told: &mut Attempt, setup: &dyn Fn()) -> Result<Arc<H3Client>, QuicError> {
        tls.alpn = alloc::vec![String::from(core3::ALPN)];
        let make = |c| {
            setup();
            H3::new(c)
        };
        let (inner, driver, early) = q::connect_with(addr, tls, &options, make, &mut told.sent)?;
        let c = Arc::new(H3Client { inner, driver: Mutex::new(Some(driver)) });
        if !early {
            let r = c.inner.wait_connected(options.connect_ms, options.connect_by);
            if r.is_err() && options.test_late_ms > 0 {
                plat::sleep_ms(options.test_late_ms);
            }
            {
                let st = c.inner.st.lock();
                told.sent = st.first_sent;
                told.silent_to = (!st.connected).then(plat::time_us);
            }
            if let Err(e) = r {
                told.over = (e == QuicError::TimedOut).then_some(c);
                return Err(e);
            }
        }
        Ok(c)
    }

    /// an attempt that ran out (Attempt::over) waits on for its handshake until `by` -> how it went, until when
    /// it was waited for in vain
    pub(crate) fn wait_on(&self, by: u64) -> (Result<(), QuicError>, u64) {
        let ms = by.saturating_sub(plat::time_us()) / 1000 + 1;
        let r = self.inner.wait_connected(ms.min(u32::MAX as u64) as u32, Some(by));
        (r, plat::time_us())
    }

    /// (an attempt that ran out) whether its handshake is done by now, or how it ended; None: neither yet
    pub(crate) fn outcome(&self) -> Option<Result<(), QuicError>> {
        let st = self.inner.st.lock();
        match &st.closed {
            Some(e) => Some(Err(e.clone())),
            None => st.connected.then_some(Ok(())),
        }
    }

    /// (tests) connect_told -> its error and whether a datagram went
    #[doc(hidden)]
    pub fn test_connect(addr: &SocketAddr, tls: tls::ClientConfig, options: Options, setup: &dyn Fn()) -> (Option<QuicError>, bool) {
        let mut told = Attempt::default();
        let r = H3Client::connect_told(addr, tls, options, &mut told, setup);
        (r.err(), told.sent.is_some())
    }

    /// it takes another request (open, no GOAWAY)
    pub fn usable(&self) -> bool {
        let st = self.inner.st.lock();
        st.closed.is_none() && !st.conn.goaway && !st.conn.h.q.is_closing()
    }

    /// a request: its head, then its body as the stream takes it.  Err with true: no answer came
    /// and it may go again -- the server refused it (its GOAWAY, H3_REQUEST_REJECTED: not
    /// processed), or the connection ended before any answer, perhaps during the body (the
    /// server may have processed it: only an idempotent request should go again).  A final
    /// head that came while the body went is the answer (Ok: head reads it), also when the body
    /// stalled after it for timeout_ms -- not past the deadline, which is an error then; when
    /// the connection ends after a 1xx the request reached the server:
    /// Err with false (a refusal is true even after a 1xx: H3_REQUEST_REJECTED means not
    /// processed)
    pub fn open(&self, fields: &[Field], body: &[u8], deadline: Option<u64>) -> Result<u64, (HttpError, bool)> {
        self.open_timed(fields, body, deadline, self.inner.timeout_ms)
    }

    /// as open, the request's waits within its own timeout_ms (a client that took the shared
    /// connection with another timeout than the one that made it)
    pub fn open_timed(&self, fields: &[Field], body: &[u8], deadline: Option<u64>, timeout_ms: u32) -> Result<u64, (HttpError, bool)> {
        // before the handshake's end a request goes in 0-RTT, which whoever sees it can send again: a safe
        // one alone (RFC 8470 4), the others wait for it
        let safe = matches!(pseudo(fields, b":method"), Some("GET" | "HEAD" | "OPTIONS" | "TRACE"));
        let id = self
            .inner
            .wait_until(self.inner.until_ms(deadline, timeout_ms), |st| match if safe || st.connected { st.conn.h.request(fields, body.is_empty()) } else { Err(H3Error::Blocked) } {
                Ok(id) => {
                    st.conn.rx.insert(id, Rx { timeout_ms, ..Rx::default() });
                    Some(Ok(id))
                }
                Err(H3Error::StreamLimit) | Err(H3Error::Blocked) => None,
                Err(H3Error::GoingAway) | Err(H3Error::Closed) => Some(Err(QuicError::Closed { app: false, code: 0, reason: String::from("going away"), by_peer: true })),
                Err(_) => Some(Err(QuicError::Stream(netpkt::quic::StreamError::Unknown))),
            })
            .map_err(|e| {
                let again = matches!(e, QuicError::Closed { .. });
                (http_err(e), again)
            })?;
        let mut off = 0;
        while off < body.len() {
            // each piece the stream takes begins a new wait of timeout_ms (a body taken slowly
            // but steadily is no timeout); the deadline bounds them all
            let sent = self.inner.wait_until(self.inner.until_ms(deadline, timeout_ms), |st| match st.conn.h.send_body(id, &body[off..], true) {
                Ok(0) => None,
                Ok(n) => {
                    off += n;
                    Some(Ok(off == body.len()))
                }
                // the server answered before it took the whole body: its answer is read
                Err(H3Error::Stopped) => Some(Ok(true)),
                Err(_) => Some(Err(st.closed.clone().unwrap_or(QuicError::Stream(netpkt::quic::StreamError::Unknown)))),
            });
            match sent {
                Ok(true) => break,
                Ok(false) => continue,
                Err(e) => {
                    // what came before the end (the connection's is seen as the wait ends,
                    // after the last look of the step above): the stream's state says
                    let st = self.inner.st.lock();
                    let rx = st.conn.rx.get(&id);
                    // its final head: that is the answer, read as when the server stops the
                    // body -- also when the body stalled for timeout_ms after it came, but not
                    // past the deadline (head would not read it then)
                    let past = deadline.is_some_and(|d| plat::time_us() >= d);
                    if !past && rx.is_some_and(|r| r.head.is_some()) {
                        return Ok(id);
                    }
                    // the server refused the request while its body went (as head says it:
                    // H3_REQUEST_REJECTED, not processed even after a 1xx, RFC 9114 4.1.1); the
                    // connection's end while it went: the request may go again only when no
                    // answer (not even a 1xx) came; past the deadline neither (no time is left)
                    let rejected = rx.and_then(|r| r.reset) == Some(core3::H3_REQUEST_REJECTED);
                    let answered = rx.is_some_and(|r| r.answered);
                    drop(st);
                    // the request is given up: its stream and state go (the caller has no id)
                    self.finish(id);
                    let again = !past && !matches!(e, QuicError::TimedOut) && (rejected || (!answered && matches!(e, QuicError::Closed { .. })));
                    return Err((http_err(e), again));
                }
            }
        }
        Ok(id)
    }

    /// the answer's head (1xx skipped); Err with true: it may go again -- the server refused the
    /// request (H3_REQUEST_REJECTED: not processed), or the connection ended before any answer,
    /// a 1xx included (processed or not, nobody knows: only an idempotent request should go
    /// again)
    pub fn head(&self, id: u64, deadline: Option<u64>) -> Result<(u16, Headers), (HttpError, bool)> {
        let quiet = self.timeout_of(id);
        // Ok(Err(code)): the stream's reset, apart from the connection's end (an error)
        let r = self.inner.wait_until(self.inner.until_ms(deadline, quiet), |st| match st.conn.rx.get_mut(&id) {
            None => Some(Err(QuicError::Stream(netpkt::quic::StreamError::Unknown))),
            Some(rx) => {
                // (not a head whose message this side found malformed after it, a 204 with trailers:
                // nobody would read on to learn it)
                if let Some(h) = rx.head.take().filter(|_| !rx.wrong) {
                    return Some(Ok(Ok(h)));
                }
                rx.reset.map(|c| Ok(Err(c)))
            }
        });
        match r {
            Ok(Ok(h)) => Ok(h),
            Ok(Err(code)) => Err((HttpError::Bad, code == core3::H3_REQUEST_REJECTED)),
            Err(e) => {
                let answered = self.inner.st.lock().conn.rx.get(&id).is_some_and(|r| r.answered);
                let gone = !answered && matches!(e, QuicError::Closed { .. });
                Err((http_err(e), gone))
            }
        }
    }

    /// the body to `sink` as it comes (at most `max` bytes) -> its length
    /// the timeout of stream id's request
    fn timeout_of(&self, id: u64) -> u32 {
        self.inner.st.lock().conn.rx.get(&id).map_or(self.inner.timeout_ms, |r| r.timeout_ms)
    }

    pub fn body(&self, id: u64, max: u64, deadline: Option<u64>, sink: &mut dyn FnMut(&[u8]) -> bool) -> Result<u64, HttpError> {
        let quiet = self.timeout_of(id);
        let mut total = 0u64;
        let mut buf = alloc::vec![0u8; 64 * 1024];
        loop {
            let (n, end) = self
                .inner
                .wait_until(self.inner.until_ms(deadline, quiet), |st| {
                    let now = plat::time_us();
                    if st.conn.rx.get(&id).is_some_and(|r| r.reset.is_some()) {
                        return Some(Err(QuicError::Stream(netpkt::quic::StreamError::Reset(0))));
                    }
                    match st.conn.h.read_body(id, &mut buf, now) {
                        Ok((0, false)) => None,
                        Ok(r) => Some(Ok(r)),
                        Err(_) => Some(Err(QuicError::Stream(netpkt::quic::StreamError::Unknown))),
                    }
                })
                .map_err(http_err)?;
            total += n as u64;
            if total > max {
                return Err(HttpError::TooLarge);
            }
            if n > 0 && !sink(&buf[..n]) {
                return Err(HttpError::Bad);
            }
            if end {
                return Ok(total);
            }
        }
    }

    /// (tests) the answers (1xx and heads) that came for this connection's requests, all told,
    /// gone requests' too
    #[doc(hidden)]
    pub fn test_answers(&self) -> u64 {
        self.inner.st.lock().conn.answers
    }

    /// the request is done with: a stream not read to its end is cancelled
    pub fn finish(&self, id: u64) {
        let mut st = self.inner.st.lock();
        if st.conn.rx.remove(&id).is_some() {
            st.conn.h.release(id, core3::H3_REQUEST_CANCELLED);
            // idle from the end of its last request (a second finish of one gone changes nothing)
            if st.conn.rx.is_empty() {
                st.conn.idle_from = plat::time_us();
            }
        }
        self.inner.pump(&mut st);
    }

    /// a caller took it to open a request: not idle until unlease
    pub(crate) fn lease(&self) {
        self.inner.st.lock().conn.leases += 1;
    }

    pub(crate) fn unlease(&self) {
        let mut st = self.inner.st.lock();
        st.conn.leases = st.conn.leases.saturating_sub(1);
        if st.conn.leases == 0 && st.conn.rx.is_empty() {
            st.conn.idle_from = plat::time_us();
        }
    }

    /// since when no request is open on it (None: one is, or a caller holds it to open one)
    pub fn idle_since(&self) -> Option<u64> {
        let st = self.inner.st.lock();
        (st.conn.rx.is_empty() && st.conn.leases == 0).then_some(st.conn.idle_from)
    }
}

impl Drop for H3Client {
    fn drop(&mut self) {
        {
            let mut st = self.inner.st.lock();
            st.conn.h.goaway();
            self.inner.pump(&mut st);
        }
        q::stop_client(&self.inner, &self.driver);
    }
}

// ------------------------------------------------------------------ the server

/// an HTTP/3 server: requests through a Handler
pub struct H3Server {
    core: Arc<Core<H3>>,
    acceptor: Mutex<Option<plat::Thread>>,
    stop: Arc<AtomicBool>,
    /// the connections' threads, each with its end flag (stop joins them, as the TCP server
    /// joins its workers; finished ones are joined as new ones come)
    workers: Arc<Mutex<Vec<(Arc<AtomicBool>, plat::Thread)>>>,
}

/// the identity a client's certificate chain proves (leaf first) -> Request::client_id, as a
/// TCP server's Wrap gives it (tls::ServerConfig::client_auth asks for the certificate)
pub type Identify = Arc<dyn Fn(&[crate::x509::Cert]) -> Option<String> + Send + Sync>;

impl H3Server {
    /// a server on `addr` (UDP; port 0: any) for `tls` (its identity, tickets and 0-RTT; ALPN
    /// becomes "h3"); `cfg`'s max_body, max_requests, read_ms and write_ms hold as over TCP (a
    /// body at MIN_BODY_RATE after read_ms, write_ms without the answer moving on)
    pub fn start(addr: &SocketAddr, tls: tls::ServerConfig, cfg: ServerConfig, handler: Handler, options: Options) -> Result<H3Server, QuicError> {
        H3Server::start_with(addr, tls, cfg, handler, options, None)
    }

    /// as start; `identify` names a client by its certificate (Request::client_id; None: no
    /// identity, as without client_auth)
    pub fn start_with(addr: &SocketAddr, mut tls: tls::ServerConfig, cfg: ServerConfig, handler: Handler, mut options: Options, identify: Option<Identify>) -> Result<H3Server, QuicError> {
        tls.alpn = alloc::vec![String::from(core3::ALPN)];
        // 0-RTT only under the HTTP/3 settings its ticket was made with (after the program's own
        // context): a ticket of another version's settings is no 0-RTT here
        options.quic.app_context.extend(core3::Config::default().early_context());
        // a request head begun and not whole within read_ms (as over TCP): the core's timer resets that
        // stream (H3_REQUEST_INCOMPLETE) whatever the connection's thread does meanwhile (a handler
        // that takes long, not started yet); the connection stays for the others
        let head = (cfg.read_ms > 0).then_some(cfg.read_ms as u64 * 1000);
        let make = Box::new(move |c| {
            let mut h = H3::new(c);
            h.h.set_head_timeout(head);
            h
        });
        // a worker for each connection, as many as connections at most: one whose client went while its
        // handler runs counts until the handler is done, so clients that come and go start no more threads
        let max_workers = options.max_conns;
        let core = Arc::new(Core::bind(addr, tls, options, make)?);
        let stop = Arc::new(AtomicBool::new(false));
        let workers: Arc<Mutex<Vec<(Arc<AtomicBool>, plat::Thread)>>> = Arc::new(Mutex::new(Vec::new()));
        let (c2, s2, w2) = (core.clone(), stop.clone(), workers.clone());
        let acceptor = plat::thread_spawn(
            128 * 1024,
            Box::new(move || {
                while !s2.load(Ordering::SeqCst) {
                    if let Some(inner) = c2.accept(200) {
                        let live = {
                            let mut list = w2.lock();
                            let (gone, live): (Vec<_>, Vec<_>) = core::mem::take(&mut *list).into_iter().partition(|(d, _)| d.load(Ordering::Acquire));
                            *list = live;
                            let n = list.len();
                            drop(list);
                            for (_, t) in gone {
                                t.join();
                            }
                            n
                        };
                        // none free: the connection closes rather than hang unanswered
                        if live >= max_workers {
                            refuse(&inner);
                            continue;
                        }
                        let (cfg, handler, stop, identify) = (cfg.clone(), handler.clone(), s2.clone(), identify.clone());
                        let kept = inner.clone();
                        let done = Arc::new(AtomicBool::new(false));
                        let d2 = done.clone();
                        match plat::thread_spawn(
                            256 * 1024,
                            Box::new(move || {
                                serve_conn(inner, cfg, handler, stop, identify);
                                d2.store(true, Ordering::Release);
                            }),
                        ) {
                            Some(t) => w2.lock().push((done, t)),
                            // no thread for it: as with none free
                            None => refuse(&kept),
                        }
                    }
                }
            }),
        );
        // no acceptor: no server (its socket and thread go)
        let Some(acceptor) = acceptor else {
            core.stop();
            return Err(QuicError::Net(plat::net::NetError::new(plat::net::NetErrorKind::Other, 0)));
        };
        Ok(H3Server { core, acceptor: Mutex::new(Some(acceptor)), stop, workers })
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.core.local_addr()
    }

    /// the connections it has now
    pub fn connections(&self) -> usize {
        self.core.connections()
    }

    /// (tests) the requests that came whole and wait for their connection's thread, and those threads
    /// still running
    #[doc(hidden)]
    pub fn test_waiting(&self) -> (usize, usize) {
        let requests = self.core.conns().iter().map(|c| c.st.lock().conn.requests.len()).sum();
        (requests, self.workers.lock().iter().filter(|(done, _)| !done.load(Ordering::Acquire)).count())
    }

    /// closes every connection and stops, as the TCP server's stop: it waits for the handlers
    /// running to finish (their answers go nowhere) and no handler starts after it -- a request
    /// not yet let through to its handler gets none
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.acceptor.lock().take() {
            t.join();
        }
        self.core.stop();
        let workers = core::mem::take(&mut *self.workers.lock());
        for (_, t) in workers {
            t.join();
        }
    }
}

impl Drop for H3Server {
    fn drop(&mut self) {
        self.stop();
    }
}

/// a connection no worker is there for
fn refuse(inner: &Inner<H3>) {
    let mut st = inner.st.lock();
    st.conn.h.close(core3::H3_INTERNAL_ERROR, b"no worker", plat::time_us());
    inner.pump(&mut st);
}

fn pseudo<'a>(fields: &'a [Field], name: &[u8]) -> Option<&'a str> {
    fields.iter().find(|f| f.name == name).and_then(|f| core::str::from_utf8(&f.value).ok())
}

/// one connection's requests in turn
fn serve_conn(inner: Arc<Inner<H3>>, cfg: ServerConfig, handler: Handler, stop: Arc<AtomicBool>, identify: Option<Identify>) {
    let mut served = 0usize;
    // the client's identity, once its handshake is done (its first request)
    let mut client_id: Option<Option<String>> = None;
    loop {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        let deadline = Some(plat::time_us() + 1_000_000);
        // a connection that ended lets no request it buffered through (a GOAWAY's last ones do
        // run out: the connection lives)
        let next = inner.wait_until(deadline, |st| match &st.closed {
            Some(e) => Some(Err(e.clone())),
            None => st.conn.requests.pop_front().map(Ok),
        });
        let (stream, fields, end) = match next {
            Ok(r) => r,
            Err(QuicError::TimedOut) => continue,
            Err(_) => return,
        };
        // past max_requests no handler sees a request: H3_REQUEST_REJECTED tells the client it
        // was not processed and may go again (RFC 9114 4.1.1)
        if served >= cfg.max_requests {
            let mut st = inner.st.lock();
            st.conn.h.reset(stream, core3::H3_REQUEST_REJECTED);
            inner.pump(&mut st);
            continue;
        }
        if client_id.is_none() {
            let certs: Vec<crate::x509::Cert> = inner.st.lock().conn.h.q.peer_certs().iter().filter_map(|d| crate::x509::Cert::parse(d)).collect();
            client_id = Some(identify.as_ref().and_then(|f| if certs.is_empty() { None } else { f(&certs) }));
        }
        let id = client_id.clone().flatten();
        answer(&inner, stream, fields, end, id, &cfg, &handler, &stop);
        settle(&inner, stream);
        served += 1;
        if served >= cfg.max_requests {
            let mut st = inner.st.lock();
            st.conn.h.goaway();
            inner.pump(&mut st);
        }
    }
}

/// what answer() left of a request stream goes: done both ways it is gone already; with its
/// answer whole only the rest of the request stops (H3_NO_ERROR); any other (a body that did not
/// come in time, an answer that could not be written) is cancelled both ways
fn settle(inner: &Inner<H3>, stream: u64) {
    let mut st = inner.st.lock();
    if st.conn.h.is_open(stream) {
        st.conn.h.release(stream, core3::H3_REQUEST_CANCELLED);
    }
    inner.pump(&mut st);
}

/// writes a whole answer's body piece as the stream takes it -> false: the stream or the
/// connection ended, or write_ms passed
/// write_ms counts from the last piece the stream took (a long answer that keeps moving is not
/// cut, as over TCP where each write has write_ms)
fn send_all(inner: &Inner<H3>, stream: u64, data: &[u8], end: bool, cfg: &ServerConfig) -> bool {
    let mut off = 0;
    loop {
        let r = inner.wait_until(write_by(cfg), |st| match st.conn.h.send_body(stream, &data[off..], end) {
            Ok(0) if off < data.len() => None,
            Ok(n) => {
                off += n;
                Some(Ok(()))
            }
            Err(_) => Some(Err(QuicError::Stream(netpkt::quic::StreamError::Unknown))),
        });
        if r.is_err() {
            return false;
        }
        if off == data.len() {
            return true;
        }
    }
}

/// the end of a write that begins now: write_ms (0: none, as over TCP)
fn write_by(cfg: &ServerConfig) -> Option<u64> {
    (cfg.write_ms > 0).then(|| plat::time_us() + cfg.write_ms as u64 * 1000)
}

/// an answer's head -> whether it went.  One the core refuses (a 1xx or a status past 599 as the
/// handler's final answer, a malformed field) is a 500 instead, whole
fn respond(inner: &Inner<H3>, stream: u64, fields: &[Field], end: bool, cfg: &ServerConfig) -> bool {
    // -> whether it went, whether its fields were refused
    let go = |fields: &[Field], end: bool| {
        let mut refused = false;
        let r = inner.wait_until(write_by(cfg), |st| match st.conn.h.respond(stream, fields, end) {
            Ok(()) => Some(Ok(())),
            Err(H3Error::Blocked) => None,
            Err(e) => {
                refused = matches!(e, H3Error::Fields(_));
                Some(Err(QuicError::Stream(netpkt::quic::StreamError::Unknown)))
            }
        });
        (r.is_ok(), refused)
    };
    let (went, refused) = go(fields, end);
    if refused {
        go(&crate::h2::response_fields(500, &Headers::new(), Some(0)), true);
    }
    went
}

#[allow(clippy::too_many_arguments)]
fn answer(inner: &Inner<H3>, stream: u64, fields: Vec<Field>, end: bool, client_id: Option<String>, cfg: &ServerConfig, handler: &Handler, stop: &AtomicBool) {
    let method = String::from(pseudo(&fields, b":method").unwrap_or(""));
    let target = String::from(pseudo(&fields, b":path").unwrap_or(""));
    let Some(mut headers) = crate::h2::headers_of(&fields) else {
        respond(inner, stream, &crate::h2::response_fields(400, &Headers::new(), Some(0)), true, cfg);
        return;
    };
    if let Some(a) = pseudo(&fields, b":authority") {
        if headers.get("host").is_none() {
            headers.set("host", a);
        }
    }
    if method == "CONNECT" {
        respond(inner, stream, &crate::h2::response_fields(405, &Headers::new(), Some(0)), true, cfg);
        return;
    }
    // the body, whole (100-continue first when asked for)
    let mut body = Vec::new();
    if !end {
        if headers.get("expect").is_some_and(|v| v.eq_ignore_ascii_case("100-continue")) {
            let mut st = inner.st.lock();
            let _ = st.conn.h.informational(stream, &[Field::new(b":status", b"100")]);
            inner.pump(&mut st);
        }
        let mut buf = alloc::vec![0u8; 64 * 1024];
        // as over TCP: the body at MIN_BODY_RATE on average after a first read_ms (its clock
        // moves with what came, not a fixed end for the whole body)
        let start = plat::time_us();
        loop {
            let deadline = Some(start + cfg.read_ms as u64 * 1000 + body.len() as u64 * 1_000_000 / MIN_BODY_RATE.max(1) as u64);
            let r = inner.wait_until(deadline, |st| match st.conn.h.read_body(stream, &mut buf, plat::time_us()) {
                Ok((0, false)) => None,
                Ok(r) => Some(Ok(r)),
                Err(_) => Some(Err(QuicError::Stream(netpkt::quic::StreamError::Unknown))),
            });
            let Ok((n, fin)) = r else { return };
            if body.len() + n > cfg.max_body {
                // the answer whole, then settle() stops the rest of the upload
                respond(inner, stream, &crate::h2::response_fields(413, &Headers::new(), Some(0)), true, cfg);
                return;
            }
            body.extend_from_slice(&buf[..n]);
            if fin {
                break;
            }
        }
    }
    // a request is let through to its handler here, once: after stop() none is (one already
    // through runs out); stop() sets the flag before it closes the connections.  The peer's address
    // is the one now (a migration may have moved it while the body came)
    let peer = {
        let st = inner.st.lock();
        // (nor for a stream the client reset while its body came or its identity was looked up: the
        // answer could go nowhere)
        if stop.load(Ordering::SeqCst) || st.closed.is_some() || !st.conn.h.is_open(stream) {
            return;
        }
        q::from_addr(&st.conn.h.q.peer(), false)
    };
    let req = Request { method: method.clone(), target, headers, body, peer: Some(peer), client_id };
    let Response { status, mut headers, body } = handler(&req);
    let head = method == "HEAD";
    // 204 and 304 carry no content (RFC 9110 15.3.5, 15.4.5), whatever the handler gave, and a
    // 204 no content-length (a 304 the handler's: the length a 200 would have, 8.6)
    if status == 204 || status == 304 {
        if status == 204 {
            headers.remove("content-length");
        }
        respond(inner, stream, &crate::h2::response_fields(status, &headers, None), true, cfg);
        return;
    }
    match body {
        // HEAD: the handler's content-length stays (a GET's length, RFC 9110 9.3.2), none added
        Body::Empty => {
            let len = if head { None } else { (status >= 200 && status != 204 && status != 304).then_some(0) };
            respond(inner, stream, &crate::h2::response_fields(status, &headers, len), true, cfg);
        }
        Body::Bytes(b) => {
            let none = head || b.is_empty();
            if respond(inner, stream, &crate::h2::response_fields(status, &headers, Some(b.len() as u64)), none, cfg) && !none {
                send_all(inner, stream, &b, true, cfg);
            }
        }
        Body::Stream { len, mut next } => {
            if !respond(inner, stream, &crate::h2::response_fields(status, &headers, len), head, cfg) || head {
                return;
            }
            let mut piece = Vec::new();
            loop {
                piece.clear();
                let more = next(&mut piece);
                if !send_all(inner, stream, &piece, !more, cfg) || !more {
                    break;
                }
            }
        }
        // no protocol switch in HTTP/3
        Body::Upgrade(_) => {
            respond(inner, stream, &crate::h2::response_fields(500, &Headers::new(), Some(0)), true, cfg);
        }
    }
}

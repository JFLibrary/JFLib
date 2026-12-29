// quic -- QUIC over UDP (netpkt::quic with netio's TLS): a client's connection with a socket of
// its own and a thread that drives it, a server's socket with the connections it accepts; streams
// read and written in calls that wait
//
//   Connection::connect(addr, tls, options)    a client (tls: ClientConfig with its ALPN names)
//   Server::bind(addr, tls, options)           a server; accept() -> Connection
//   open / write_all / finish / read / read_to_end / accept_stream / reset / stop / close
//   migrate (a client moves to a new local port), key_update, early, resumed, stats
//
// A server's one thread reads the socket, hands each datagram to its connection by the
// Destination Connection ID, and answers the rest as netpkt::quic::endpoint says (Version
// Negotiation, a Retry when Options::retry asks for one, a stateless reset at a limited rate);
// it runs the timers of all its connections.  Calls on a connection send what they can at once;
// what waits (for acknowledgments, for the pacer) goes when the thread is woken by the next
// datagram or timer.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, VecDeque};
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};

use netpkt::quic::endpoint::{self, Action, Policy, Tokens};
use netpkt::quic::{Addr, Config, Conn, Early, Event, Ranges, Stats, StreamError};
use plat::net::{IpAddr, NetError, NetErrorKind, SocketAddr, UdpSocket};
use plat::sync::{Condvar, Mutex};

use crate::tls;

/// the longest a thread sleeps before it looks at its connections again
const MAX_SLEEP_MS: u64 = 25;
/// the largest datagram read
const RECV_BUF: usize = 65_536;

/// why a QUIC call failed
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuicError {
    Net(NetError),
    /// the connection ended: by the application (`app`) or the transport, with its code and
    /// reason, by the peer or by us
    Closed { app: bool, code: u64, reason: String, by_peer: bool },
    TimedOut,
    Stream(StreamError),
}

impl core::fmt::Display for QuicError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            QuicError::Net(e) => write!(f, "{}", e),
            QuicError::Closed { app, code, reason, by_peer } => {
                let who = if *by_peer { "peer" } else { "local" };
                let what = if *app { String::from("application error") } else { String::from(netpkt::quic::error_name(*code)) };
                write!(f, "QUIC connection closed ({}, {} 0x{:x}): {}", who, what, code, reason)
            }
            QuicError::TimedOut => f.write_str("QUIC: timed out"),
            QuicError::Stream(e) => write!(f, "QUIC stream: {:?}", e),
        }
    }
}

impl From<NetError> for QuicError {
    fn from(e: NetError) -> QuicError {
        QuicError::Net(e)
    }
}

/// the settings of a client or a server
#[derive(Clone)]
#[non_exhaustive]
pub struct Options {
    pub quic: Config,
    /// how long a call waits (connecting, a stream that does not move): milliseconds, 0 forever
    pub timeout_ms: u32,
    /// a client: how long connect waits for the handshake (0: timeout_ms)
    pub connect_ms: u32,
    /// a client: when connect gives up at the latest (plat::time_us; None: connect_ms alone) --
    /// an end fixed before the socket and its thread are set up, which their time does not move
    pub connect_by: Option<u64>,
    /// a client: send 0-RTT when a session allows it (connect returns before the handshake ends).  Whoever
    /// sees it can send it again (RFC 8446 8): only what does no harm twice -- H3Client sends safe requests
    /// in it alone, on a quic::Connection that is the program's to keep to
    pub early: bool,
    /// a server: every client without a token of ours gets a Retry first (RFC 9000 8.1.2)
    pub retry: bool,
    /// a server: the connections it keeps at once (more are refused)
    pub max_conns: usize,
    /// a server: NEW_TOKEN tokens to its clients, for their next connections
    pub new_tokens: bool,
    /// (tests) a client waits this long after its thread started, before it looks at connect_by the last time
    #[doc(hidden)]
    pub test_after_start_ms: u32,
    /// (tests) an HTTP/3 client's wait for the handshake that ran out ends this much late, as on a system that
    /// puts timers together
    #[doc(hidden)]
    pub test_late_ms: u32,
}

impl Default for Options {
    fn default() -> Options {
        Options { quic: Config::default(), timeout_ms: 30_000, connect_ms: 0, connect_by: None, early: false, retry: false, max_conns: 1024, new_tokens: true, test_after_start_ms: 0, test_late_ms: 0 }
    }
}

/// an address as QUIC has it, a link-local IPv6 one with its zone (the interface)
pub fn to_addr(a: &SocketAddr) -> Addr {
    match a.ip {
        IpAddr::V4(v) => Addr::v4(v, a.port),
        IpAddr::V6(v) => Addr::v6(v, a.port).zoned(a.scope),
    }
}

/// the address as a socket of this family takes it (an IPv6 socket: IPv4 mapped), a link-local
/// one with its zone
pub fn from_addr(a: &Addr, v6: bool) -> SocketAddr {
    match a.ipv4() {
        Some(v) if !v6 => SocketAddr::new(IpAddr::V4(v), a.port),
        _ => SocketAddr::with_scope(IpAddr::V6(a.ip), a.port, a.zone),
    }
}

/// where a datagram came from, as a connection takes it.  `zone`: None on a server's; the one a
/// client connected by, 0 without any -- the system picks the interface then, and the zone a
/// datagram comes by is no part of the path
#[doc(hidden)]
pub fn heard(from: &SocketAddr, zone: Option<u32>) -> Addr {
    let a = to_addr(from);
    if zone == Some(0) { a.zoned(0) } else { a }
}

fn now() -> u64 {
    plat::time_us()
}

fn seed() -> [u8; 32] {
    plat::random_bytes()
}

/// a protocol over a QUIC connection that this module's threads drive: QUIC's streams as they
/// are (Conn), or HTTP/3 (crate::h3)
pub(crate) trait Proto: Send + 'static {
    fn conn(&self) -> &Conn;
    fn conn_mut(&mut self) -> &mut Conn;
    fn recv(&mut self, d: &mut [u8], from: Addr, now: u64) {
        self.conn_mut().recv(d, from, now)
    }
    fn on_timeout(&mut self, now: u64) {
        self.conn_mut().on_timeout(now)
    }
    /// when on_timeout should run (a protocol may have timers of its own)
    fn timeout(&self) -> Option<u64> {
        self.conn().timeout()
    }
    /// the next datagram to send (a protocol's own step first: HTTP/3 flushes its QPACK
    /// instructions and checks its backlog)
    fn send(&mut self, buf: &mut [u8], now: u64) -> Option<(usize, Addr)> {
        self.conn_mut().send(buf, now)
    }
    /// the transport's events (a protocol keeps its own)
    fn events(&mut self) -> Vec<Event> {
        self.conn_mut().take_events()
    }
}

impl Proto for Conn {
    fn conn(&self) -> &Conn {
        self
    }
    fn conn_mut(&mut self) -> &mut Conn {
        self
    }
}

/// what a connection's program has not taken yet
pub(crate) struct St<P> {
    pub(crate) conn: P,
    pub(crate) opened: VecDeque<u64>,
    pub(crate) closed: Option<QuicError>,
    pub(crate) connected: bool,
    tokens: Vec<Vec<u8>>,
    /// connection IDs that came and went since the server's thread last looked
    cids_new: Vec<Vec<u8>>,
    cids_gone: Vec<Vec<u8>>,
    out: Vec<u8>,
    /// streams of ours whose sending half ended without all of it acknowledged: our reset, the
    /// peer's STOP_SENDING (the latest max_aborted: flush tells them from a whole delivery once
    /// the connection no longer has them -- while it has one, its own state says)
    aborted: VecDeque<(u64, StreamError)>,
    max_aborted: usize,
    /// per kind of stream ID (its two low bits): the stream numbers (ID >> 2) whose abort was
    /// forgotten (past max_aborted) -- one gone among them has no known fate.  At most
    /// MAX_FORGOT ranges: past them the lowest two merge (the streams between count as
    /// forgotten too: flush says Unknown for them, never a delivery it does not know of)
    forgot: [Ranges; 4],
    /// (tests) a client's moves decided so far: validated (Event::Migrated), failed back
    /// (Event::PathFailed)
    moves: (u32, u32),
    /// when the first datagram went (a client's: from then on the server may answer), and the error of
    /// the last send the socket refused
    pub(crate) first_sent: Option<u64>,
    send_err: Option<NetError>,
}

/// the aborted streams a connection remembers for flush
const MAX_ABORTED: usize = 256;
/// the ranges of forgotten aborts kept per kind of stream
const MAX_FORGOT: usize = 64;

fn note_aborted<P>(st: &mut St<P>, id: u64, e: StreamError) {
    if st.aborted.iter().any(|a| a.0 == id) {
        return;
    }
    while st.aborted.len() >= st.max_aborted {
        let Some((gone, _)) = st.aborted.pop_front() else { break };
        let f = &mut st.forgot[(gone & 3) as usize];
        f.insert(gone >> 2, (gone >> 2) + 1);
        if f.list.len() > MAX_FORGOT {
            let end = f.list.remove(1).1;
            f.list[0].1 = end;
        }
    }
    st.aborted.push_back((id, e));
}

pub(crate) struct Inner<P> {
    pub(crate) st: Mutex<St<P>>,
    pub(crate) cv: Condvar,
    /// None once a stopped server let go of its socket (the handles it gave out keep their end,
    /// not the port)
    sock: Mutex<Option<Arc<UdpSocket>>>,
    /// a client's socket before its move (migrate) until the new path is validated: still read,
    /// and the one again if the move fails
    old_sock: Mutex<Option<Arc<UdpSocket>>>,
    v6: bool,
    /// a client: the IPv6 zone it connected by (heard)
    zone: Option<u32>,
    stop: AtomicBool,
    pub(crate) timeout_ms: u32,
}

impl<P: Proto> Inner<P> {
    fn new(conn: P, sock: Arc<UdpSocket>, v6: bool, zone: Option<u32>, timeout_ms: u32) -> Arc<Inner<P>> {
        let st = St { conn, opened: VecDeque::new(), closed: None, connected: false, tokens: Vec::new(), cids_new: Vec::new(), cids_gone: Vec::new(), out: alloc::vec![0u8; 1500], aborted: VecDeque::new(), max_aborted: MAX_ABORTED, forgot: Default::default(), moves: (0, 0), first_sent: None, send_err: None };
        Arc::new(Inner { st: Mutex::new(st), cv: Condvar::new(), sock: Mutex::new(Some(sock)), old_sock: Mutex::new(None), v6, zone, stop: AtomicBool::new(false), timeout_ms })
    }

    /// sends what the connection has, takes its events
    pub(crate) fn pump(&self, st: &mut St<P>) {
        // the events first (a path that failed puts the old socket back before anything goes),
        // then what goes, then what that brought
        let mut any = self.take_events(st);
        let sock = self.sock.lock().clone();
        let t = now();
        let mut out = core::mem::take(&mut st.out);
        while let Some((n, to)) = st.conn.send(&mut out, t) {
            if let Some(s) = &sock {
                match s.send_to(&out[..n], &from_addr(&to, self.v6)) {
                    Ok(_) => {
                        st.first_sent.get_or_insert(t);
                    }
                    Err(e) => st.send_err = Some(e),
                }
            }
        }
        // a move not decided: what came on the socket before it is answered there
        if let Some(old) = self.old_sock.lock().clone() {
            while let Some((n, to)) = st.conn.conn_mut().send_old(&mut out, t) {
                let _ = old.send_to(&out[..n], &from_addr(&to, self.v6));
            }
        }
        st.out = out;
        any |= self.take_events(st);
        if st.conn.conn().is_closed() && st.closed.is_none() {
            st.closed = Some(QuicError::Closed { app: false, code: 0, reason: String::from("closed"), by_peer: false });
        }
        if any || st.conn.conn().is_closing() {
            self.cv.notify_all();
        }
    }

    /// the connection's events into what the program takes -> whether there were any
    fn take_events(&self, st: &mut St<P>) -> bool {
        let mut any = false;
        for e in st.conn.events() {
            any = true;
            match e {
                Event::Connected => st.connected = true,
                Event::Opened(id) => st.opened.push_back(id),
                Event::NewToken(t) => {
                    if st.tokens.len() < 8 {
                        st.tokens.push(t);
                    }
                }
                Event::CidNew(c) => st.cids_new.push(c),
                // a client's move: validated, the old socket goes; failed, it is the one again
                Event::Migrated(_) => {
                    st.moves.0 += 1;
                    drop(self.old_sock.lock().take());
                }
                Event::PathFailed(_) => {
                    st.moves.1 += 1;
                    if let Some(old) = self.old_sock.lock().take() {
                        *self.sock.lock() = Some(old);
                    }
                }
                // the peer stopped a stream of ours before all of it was acknowledged (one the
                // program reset before is noted already)
                Event::Stopped { id, .. } => {
                    if let Some(e @ StreamError::Stopped(_)) = st.conn.conn().stream_aborted(id) {
                        note_aborted(st, id, e);
                    }
                }
                Event::CidRetired(c) => st.cids_gone.push(c),
                Event::Closed { app, code, reason, by_peer } => {
                    if st.closed.is_none() {
                        st.closed = Some(QuicError::Closed { app, code, reason, by_peer });
                    }
                }
                _ => {}
            }
        }
        any
    }

    /// a datagram, read by socket `by` (a client's)
    fn recv(&self, d: &mut [u8], from: &SocketAddr, by: Option<&Arc<UdpSocket>>) {
        let mut st = self.st.lock();
        // (a thread that waited on the socket in use may have it come after a move took another)
        if by.is_some_and(|s| self.old_sock.lock().as_ref().is_some_and(|o| Arc::ptr_eq(o, s))) {
            st.conn.conn_mut().next_on_old_socket();
        }
        st.conn.recv(d, heard(from, self.zone), now());
        self.pump(&mut st);
        // stream data and acknowledgments wake the calls that wait
        self.cv.notify_all();
    }

    fn tick(&self) -> Option<u64> {
        let mut st = self.st.lock();
        let t = now();
        if st.conn.timeout().is_some_and(|x| x <= t) {
            st.conn.on_timeout(t);
            self.pump(&mut st);
            self.cv.notify_all();
        }
        st.conn.timeout()
    }

    /// waits on the connection until `ready` gives a value (or the timeout, or the end)
    pub(crate) fn wait<R>(&self, ready: impl FnMut(&mut St<P>) -> Option<Result<R, QuicError>>) -> Result<R, QuicError> {
        self.wait_until(self.until(None), ready)
    }

    /// a wait's end: timeout_ms from now (0: none), or the deadline when it comes sooner
    pub(crate) fn until(&self, deadline: Option<u64>) -> Option<u64> {
        self.until_ms(deadline, self.timeout_ms)
    }

    /// as until with another timeout (a request's own, on a connection others share)
    pub(crate) fn until_ms(&self, deadline: Option<u64>, ms: u32) -> Option<u64> {
        let t = (ms > 0).then(|| now() + ms as u64 * 1000);
        match (deadline, t) {
            (Some(d), Some(t)) => Some(d.min(t)),
            (d, t) => d.or(t),
        }
    }

    /// a client's wait for its handshake: Options::connect_ms, or timeout_ms, and connect_by at
    /// the latest
    pub(crate) fn wait_connected(&self, connect_ms: u32, by: Option<u64>) -> Result<(), QuicError> {
        let deadline = if connect_ms > 0 { Some(now() + connect_ms as u64 * 1000) } else { self.until(None) };
        let deadline = match (deadline, by) {
            (Some(d), Some(b)) => Some(d.min(b)),
            (d, b) => d.or(b),
        };
        self.wait_until(deadline, |st| st.connected.then_some(Ok(())))
    }

    /// as wait, until `deadline` (microseconds of plat::time_us; None: forever)
    pub(crate) fn wait_until<R>(&self, deadline: Option<u64>, mut ready: impl FnMut(&mut St<P>) -> Option<Result<R, QuicError>>) -> Result<R, QuicError> {
        let mut st = self.st.lock();
        loop {
            // past the deadline nothing more is done -- a request not opened, data not taken --
            // however late the lock came free
            if deadline.is_some_and(|d| now() >= d) {
                // (an end the connection had by then is its answer: a certificate this side refused is no
                // silence of the server's, which a caller may take as one, h3_for's fall back to TCP)
                return Err(st.closed.clone().unwrap_or(QuicError::TimedOut));
            }
            let r = ready(&mut st);
            // what the call gave the connection goes now (a partial write too)
            self.pump(&mut st);
            if let Some(r) = r {
                return r;
            }
            if let Some(e) = st.closed.clone() {
                return Err(e);
            }
            let left = match deadline {
                Some(d) => {
                    let t = now();
                    if t >= d {
                        return Err(QuicError::TimedOut);
                    }
                    Some((((d - t) / 1000) as u32).clamp(1, 1000))
                }
                None => Some(1000),
            };
            st = self.cv.wait_timeout(st, left).0;
        }
    }
}

/// a QUIC connection (a client's, or one a server accepted)
pub struct Connection {
    inner: Arc<Inner<Conn>>,
    /// a client's thread
    driver: Mutex<Option<plat::Thread>>,
    client: bool,
}

fn stream_err<P>(e: StreamError, st: &St<P>) -> QuicError {
    match (e, st.closed.as_ref()) {
        (StreamError::Closed, Some(c)) => c.clone(),
        _ => QuicError::Stream(e),
    }
}

impl Connection {
    /// connects to a server; `tls` names the server and the ALPN protocols (QUIC requires one),
    /// with its sessions for resumption and 0-RTT.  Returns once the handshake is complete, or at
    /// once when 0-RTT goes (Options::early and a session that allows it)
    pub fn connect(addr: &SocketAddr, tls: tls::ClientConfig, options: Options) -> Result<Connection, QuicError> {
        let (inner, driver, early) = connect_with(addr, tls, &options, |c| c, &mut None)?;
        let c = Connection { inner, driver: Mutex::new(Some(driver)), client: true };
        if !early {
            c.inner.wait_connected(options.connect_ms, options.connect_by)?;
        }
        Ok(c)
    }

    /// waits until the handshake is complete
    pub fn wait_connected(&self) -> Result<(), QuicError> {
        self.inner.wait(|st| st.connected.then_some(Ok(())))
    }

    pub fn is_connected(&self) -> bool {
        self.inner.st.lock().connected
    }

    /// the peer's address now
    pub fn peer(&self) -> SocketAddr {
        from_addr(&self.inner.st.lock().conn.peer(), false)
    }

    /// the application protocol agreed on (ALPN)
    pub fn alpn(&self) -> Option<String> {
        self.inner.st.lock().conn.alpn().and_then(|a| String::from_utf8(a).ok())
    }

    pub fn early(&self) -> Early {
        self.inner.st.lock().conn.early()
    }

    pub fn resumed(&self) -> bool {
        self.inner.st.lock().conn.resumed()
    }

    pub fn stats(&self) -> Stats {
        self.inner.st.lock().conn.stats()
    }

    /// (tests) the connection's timers and what waits
    #[doc(hidden)]
    pub fn debug_state(&self) -> String {
        self.inner.st.lock().conn.debug_state()
    }

    /// a client: the NEW_TOKEN tokens of the server so far (Config::token of a later connection)
    pub fn tokens(&self) -> Vec<Vec<u8>> {
        self.inner.st.lock().tokens.clone()
    }

    /// the end of the connection, once it ended
    pub fn closed(&self) -> Option<QuicError> {
        self.inner.st.lock().closed.clone()
    }

    /// opens a stream (waits while the peer's limit holds it back)
    pub fn open(&self, bidi: bool) -> Result<u64, QuicError> {
        self.inner.wait(|st| st.conn.open(bidi).map(Ok))
    }

    /// writes all of `data` (waits while the stream's buffer is full, timeout_ms at most without
    /// the stream taking any of it)
    pub fn write_all(&self, id: u64, data: &[u8]) -> Result<(), QuicError> {
        let mut off = 0;
        loop {
            // each wait ends with the bytes taken: the next has the whole time again
            self.inner.wait(|st| match st.conn.write(id, &data[off..]) {
                Ok(n) => {
                    off += n;
                    (n > 0 || off == data.len()).then_some(Ok(()))
                }
                Err(e) => Some(Err(stream_err(e, st))),
            })?;
            if off == data.len() {
                return Ok(());
            }
        }
    }

    /// writes what the stream takes now -> the bytes taken
    pub fn write(&self, id: u64, data: &[u8]) -> Result<usize, QuicError> {
        let mut st = self.inner.st.lock();
        let r = st.conn.write(id, data).map_err(|e| stream_err(e, &st));
        self.inner.pump(&mut st);
        r
    }

    /// ends a stream of ours (FIN after its data)
    pub fn finish(&self, id: u64) -> Result<(), QuicError> {
        let mut st = self.inner.st.lock();
        let r = st.conn.finish(id).map_err(|e| stream_err(e, &st));
        self.inner.pump(&mut st);
        r
    }

    /// waits until every byte written to a stream of ours was acknowledged; a stream reset before
    /// that (by us, or at the peer's STOP_SENDING) is an error, its RESET_STREAM acknowledged or
    /// not
    pub fn flush(&self, id: u64) -> Result<(), QuicError> {
        self.inner.wait(|st| {
            if let Some((_, e)) = st.aborted.iter().find(|a| a.0 == id) {
                return Some(Err(QuicError::Stream(*e)));
            }
            // never opened (or not one we send on): nothing of it was delivered
            if !st.conn.stream_known(id) {
                return Some(Err(QuicError::Stream(StreamError::Unknown)));
            }
            // a stream the connection still has: its state says whether a reset came before
            // all of it was acknowledged (its note may have been forgotten meanwhile)
            if let Some(e) = st.conn.stream_aborted(id) {
                return Some(Err(QuicError::Stream(e)));
            }
            // a stream the connection no longer has, whose abort was forgotten: its fate is
            // not known -- an error, never a delivery claimed
            if !st.conn.has_stream(id) && st.forgot[(id & 3) as usize].contains(id >> 2) {
                return Some(Err(QuicError::Stream(StreamError::Unknown)));
            }
            st.conn.stream_sent(id).then_some(Ok(()))
        })
    }

    /// reads a stream (waits for data) -> (bytes, the end reached); 0 bytes and false never with
    /// a buffer that has room (an empty one gives (0, false) at once)
    pub fn read(&self, id: u64, buf: &mut [u8]) -> Result<(usize, bool), QuicError> {
        self.inner.wait(|st| match st.conn.read(id, buf) {
            Ok((0, false)) if !buf.is_empty() => None,
            Ok(r) => Some(Ok(r)),
            Err(e) => Some(Err(stream_err(e, st))),
        })
    }

    /// reads a stream to its end (at most `max` bytes: more is an error)
    pub fn read_to_end(&self, id: u64, max: usize) -> Result<Vec<u8>, QuicError> {
        let mut out = Vec::new();
        let mut buf = alloc::vec![0u8; 65536];
        loop {
            let (n, fin) = self.read(id, &mut buf)?;
            if out.len() + n > max {
                let _ = self.stop(id, 0);
                return Err(QuicError::Stream(StreamError::Finished));
            }
            out.extend_from_slice(&buf[..n]);
            if fin {
                return Ok(out);
            }
        }
    }

    /// the next stream the peer opened (waits up to the connection's timeout)
    pub fn accept_stream(&self) -> Result<u64, QuicError> {
        self.inner.wait(|st| st.opened.pop_front().map(Ok))
    }

    /// resets the sending half of a stream
    pub fn reset(&self, id: u64, code: u64) -> Result<(), QuicError> {
        let mut st = self.inner.st.lock();
        let r = st.conn.reset(id, code).map_err(|e| stream_err(e, &st));
        // noted when it came before all of it was acknowledged (delivered, the reset changes
        // nothing for flush; one the peer's STOP_SENDING made is noted already)
        if r.is_ok() {
            if let Some(e @ StreamError::Reset(_)) = st.conn.stream_aborted(id) {
                note_aborted(&mut st, id, e);
            }
        }
        self.inner.pump(&mut st);
        r
    }

    /// (tests) a wait for nothing until `by` -> how it ends
    #[doc(hidden)]
    pub fn test_wait_by(&self, by: u64) -> Result<(), QuicError> {
        self.inner.wait_until(Some(by), |_| None)
    }

    /// (tests) a client's moves decided so far: (validated, failed back to the old path)
    #[doc(hidden)]
    pub fn test_moves(&self) -> (u32, u32) {
        self.inner.st.lock().moves
    }

    /// (tests) how many aborted streams it remembers for flush (MAX_ABORTED; at least 1)
    #[doc(hidden)]
    pub fn test_abort_memory(&self, n: usize) {
        self.inner.st.lock().max_aborted = n.max(1);
    }

    /// asks the peer to stop sending on a stream
    pub fn stop(&self, id: u64, code: u64) -> Result<(), QuicError> {
        let mut st = self.inner.st.lock();
        let r = st.conn.stop(id, code).map_err(|e| stream_err(e, &st));
        self.inner.pump(&mut st);
        r
    }

    /// a key update of our own
    pub fn key_update(&self) {
        let mut st = self.inner.st.lock();
        st.conn.key_update();
        self.inner.pump(&mut st);
    }

    /// a client moves to a new local port (a new socket): the path is validated with a new
    /// connection ID (RFC 9000 9.2).  Not while the last move is undecided (an error): the socket
    /// that worked is kept for its failure, a second move would let it go
    pub fn migrate(&self) -> Result<(), QuicError> {
        if !self.client {
            return Err(QuicError::Stream(StreamError::Unknown));
        }
        let local = SocketAddr::new(if self.inner.v6 { IpAddr::V6([0; 16]) } else { IpAddr::UNSPECIFIED_V4 }, 0);
        let sock = Arc::new(UdpSocket::bind(&local)?);
        let mut st = self.inner.st.lock();
        if self.inner.old_sock.lock().is_some() || !st.conn.migrate(now()) {
            return Err(QuicError::Stream(StreamError::Unknown));
        }
        // the old socket kept until the new path is validated (and taken again if it is not)
        let old = self.inner.sock.lock().replace(sock);
        *self.inner.old_sock.lock() = old;
        self.inner.pump(&mut st);
        Ok(())
    }

    /// a client: moves to the server's preferred address (RFC 9000 9.6) -> false: none.  The
    /// address is probed first from the same socket, all else stays on the path in use; its
    /// answer moves the connection, none leaves it where it is
    pub fn migrate_to_preferred(&self) -> Result<bool, QuicError> {
        let mut st = self.inner.st.lock();
        let Some(p) = st.conn.preferred_address().cloned() else { return Ok(false) };
        // the IPv6 address for an IPv6 socket, else the IPv4 one (an IPv6 client socket is
        // dual-stack on every target: plat's UdpSocket::bind); a link-local one by the zone
        // connected by
        let to = if self.inner.v6 && p.v6.1 != 0 { Addr::v6(p.v6.0, p.v6.1).zoned(self.inner.zone.unwrap_or(0)) } else if p.v4.1 != 0 { Addr::v4(p.v4.0, p.v4.1) } else { return Ok(false) };
        if !st.conn.migrate_to_preferred(to, now()) {
            return Ok(false);
        }
        self.inner.pump(&mut st);
        Ok(true)
    }

    /// ends the connection with the application's code
    pub fn close(&self, code: u64, reason: &str) {
        let mut st = self.inner.st.lock();
        st.conn.close(code, reason.as_bytes(), now());
        self.inner.pump(&mut st);
    }

    /// waits until the connection is over (closed by either side, idle)
    pub fn wait_closed(&self) {
        let mut st = self.inner.st.lock();
        while !st.conn.is_closed() && !self.inner.stop.load(Ordering::Relaxed) {
            st = self.inner.cv.wait_timeout(st, Some(100)).0;
        }
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        if self.client {
            stop_client(&self.inner, &self.driver);
        }
    }
}

/// a send error that trying again does not mend: no route or address, the app's rules, the system's (a
/// firewall's EPERM or EACCES, Windows' WSAEACCES)
fn refused_here(e: &NetError) -> bool {
    matches!(e.kind, NetErrorKind::Unreachable | NetErrorKind::AddrNotAvailable | NetErrorKind::Denied) || matches!(e.code, 1 | 13 | 10013)
}

/// a client: the socket, the connection (made by `make` from QUIC's) and its thread -> whether
/// 0-RTT goes (the handshake not waited for); `sent` becomes when the first datagram went (also with
/// an error; None: none did)
pub(crate) fn connect_with<P: Proto>(addr: &SocketAddr, tls: tls::ClientConfig, options: &Options, make: impl FnOnce(Conn) -> P, sent: &mut Option<u64>) -> Result<(Arc<Inner<P>>, plat::Thread, bool), QuicError> {
    // past connect_by nothing goes, and nothing is a success, with 0-RTT neither
    let late = || options.connect_by.is_some_and(|by| now() >= by);
    if late() {
        return Err(QuicError::TimedOut);
    }
    let v6 = matches!(addr.ip, IpAddr::V6(_));
    let local = SocketAddr::new(if v6 { IpAddr::V6([0; 16]) } else { IpAddr::UNSPECIFIED_V4 }, 0);
    let sock = Arc::new(UdpSocket::bind(&local)?);
    let hs = Box::new(tls::Conn::quic_client(tls, options.early));
    let conn = Conn::client(options.quic.clone(), hs, to_addr(addr), seed(), now());
    let early = conn.early() == Early::Offered;
    let inner = Inner::new(make(conn), sock, v6, Some(addr.scope), options.timeout_ms);
    // (the socket and the handshake took their time)
    if late() {
        return Err(QuicError::TimedOut);
    }
    {
        let mut st = inner.st.lock();
        inner.pump(&mut st);
        *sent = st.first_sent;
        // this side's system lets nothing go there (no route, a rule against it): said at once, not after
        // the wait for an answer to nothing; another error may pass, a PTO tries again
        if let (None, Some(e)) = (st.first_sent, st.send_err) {
            if refused_here(&e) {
                return Err(QuicError::Net(e));
            }
        }
    }
    let i2 = inner.clone();
    let driver = plat::thread_spawn(256 * 1024, Box::new(move || client_loop(i2))).ok_or(QuicError::Net(NetError::new(NetErrorKind::Other, 0)))?;
    if options.test_after_start_ms > 0 {
        plat::sleep_ms(options.test_after_start_ms);
    }
    if late() {
        // An end the thread found is the answer, as in wait_until: a certificate this side refused is no silence
        // of the server's.  The thread stops first, so nothing it records comes after the look; this side's
        // own close comes only after it, so it is not taken for such an end
        inner.stop.store(true, Ordering::Relaxed);
        driver.join();
        let end = inner.st.lock().closed.clone();
        stop_client(&inner, &Mutex::new(None));
        return Err(end.unwrap_or(QuicError::TimedOut));
    }
    Ok((inner, driver, early))
}

/// a client closes (if it has not) and its thread ends
pub(crate) fn stop_client<P: Proto>(inner: &Arc<Inner<P>>, driver: &Mutex<Option<plat::Thread>>) {
    {
        let mut st = inner.st.lock();
        if !st.conn.conn().is_closing() {
            st.conn.conn_mut().close(0, b"", now());
            inner.pump(&mut st);
        }
    }
    inner.stop.store(true, Ordering::Relaxed);
    if let Some(t) = driver.lock().take() {
        t.join();
    }
}

/// the datagrams read from the socket before a move per turn of a client's thread, at most:
/// datagrams that keep coming there leave the current socket, the timers and stop their turn
const OLD_SOCK_BUDGET: usize = 64;

/// datagrams waiting at `sock`, at most `max` of them, each to `f` -> how many (1 ms waits:
/// plat's 0 would wait without end)
#[doc(hidden)]
pub fn recv_some(sock: &UdpSocket, buf: &mut [u8], max: usize, f: &mut dyn FnMut(&mut [u8], &SocketAddr)) -> usize {
    let mut n = 0;
    while n < max {
        match sock.recv_from(buf, 1) {
            Ok((k, from)) => {
                f(&mut buf[..k], &from);
                n += 1;
            }
            Err(_) => break,
        }
    }
    n
}

/// a client connection's thread: the socket's datagrams and the timers
fn client_loop<P: Proto>(inner: Arc<Inner<P>>) {
    let mut buf = alloc::vec![0u8; RECV_BUF];
    loop {
        if inner.stop.load(Ordering::Relaxed) {
            return;
        }
        let next = inner.tick();
        if inner.st.lock().conn.conn().is_closed() {
            inner.cv.notify_all();
            return;
        }
        let t = now();
        let wait_ms = next.map_or(MAX_SLEEP_MS, |n| (n.saturating_sub(t) / 1000).clamp(1, MAX_SLEEP_MS)) as u32;
        // a client's socket is always there (only a server's connections let go of theirs); the
        // one before a move is read too until the move is decided (what was on its way to it)
        let Some(sock) = inner.sock.lock().clone() else { return };
        let old = inner.old_sock.lock().clone();
        if let Some(o) = old {
            recv_some(&o, &mut buf, OLD_SOCK_BUDGET, &mut |d, from| inner.recv(d, from, Some(&o)));
        }
        let wait_ms = if inner.old_sock.lock().is_some() { wait_ms.min(20) } else { wait_ms };
        match sock.recv_from(&mut buf, wait_ms) {
            Ok((n, from)) => inner.recv(&mut buf[..n], &from, Some(&sock)),
            Err(e) if e.kind == NetErrorKind::TimedOut => {}
            Err(_) => plat::sleep_ms(1),
        }
    }
}

// ------------------------------------------------------------------ the server

struct Table<P> {
    by_cid: BTreeMap<Vec<u8>, u64>,
    conns: BTreeMap<u64, Arc<Inner<P>>>,
    next: u64,
}

/// a protocol's connection from QUIC's, before the first datagram reaches it
pub(crate) type Make<P> = Box<dyn Fn(Conn) -> P + Send + Sync>;

struct SrvInner<P> {
    /// None once stopped (the port free again, whoever still holds the server)
    sock: Mutex<Option<Arc<UdpSocket>>>,
    v6: bool,
    tls: tls::ServerConfig,
    options: Options,
    table: Mutex<Table<P>>,
    accepted: Mutex<VecDeque<Arc<Inner<P>>>>,
    accept_cv: Condvar,
    stop: AtomicBool,
    tokens: Tokens,
    reset_key: [u8; 32],
    /// stateless resets: the time of the last and how many in its second
    resets: Mutex<(u64, u32)>,
    make: Make<P>,
}

/// a server's socket, its thread and its connections, of a protocol
pub(crate) struct Core<P: Proto> {
    inner: Arc<SrvInner<P>>,
    thread: Mutex<Option<plat::Thread>>,
    local: SocketAddr,
}

/// a QUIC server: a socket and the connections it accepted
pub struct Server {
    core: Core<Conn>,
}

impl Server {
    /// a server on `addr` (port 0: any); `tls` with its identities and ALPN protocols (and its
    /// tickets and early_data for resumption and 0-RTT).  It has one socket, so a
    /// Config::preferred_address, which needs a second, is refused (AddrNotAvailable): a server that
    /// has one drives netpkt::quic itself
    pub fn bind(addr: &SocketAddr, tls: tls::ServerConfig, options: Options) -> Result<Server, QuicError> {
        Ok(Server { core: Core::bind(addr, tls, options, Box::new(|c| c))? })
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.core.local
    }

    /// the next connection a client opened (its handshake may still run: wait_connected);
    /// `timeout_ms` 0: forever.  None: none within it, or the server stopped
    pub fn accept(&self, timeout_ms: u32) -> Option<Connection> {
        self.core.accept(timeout_ms).map(|i| Connection { inner: i, driver: Mutex::new(None), client: false })
    }

    /// the connections it has now
    pub fn connections(&self) -> usize {
        self.core.connections()
    }

    /// closes every connection and stops
    pub fn stop(&mut self) {
        self.core.stop();
    }
}

impl<P: Proto> Core<P> {
    pub(crate) fn bind(addr: &SocketAddr, tls: tls::ServerConfig, mut options: Options, make: Make<P>) -> Result<Core<P>, QuicError> {
        // one socket: nobody here would answer at a second address (RFC 9000 9.6.2 wants that)
        if options.quic.preferred_address.is_some() {
            return Err(QuicError::Net(NetError::new(NetErrorKind::AddrNotAvailable, 0)));
        }
        let sock = Arc::new(UdpSocket::bind(addr)?);
        let local = sock.local_addr()?;
        let reset_key: [u8; 32] = plat::random_bytes();
        options.quic.reset_key = reset_key;
        let inner = Arc::new(SrvInner {
            sock: Mutex::new(Some(sock)),
            v6: matches!(addr.ip, IpAddr::V6(_)),
            tls,
            options,
            table: Mutex::new(Table { by_cid: BTreeMap::new(), conns: BTreeMap::new(), next: 1 }),
            accepted: Mutex::new(VecDeque::new()),
            accept_cv: Condvar::new(),
            stop: AtomicBool::new(false),
            tokens: Tokens::new(plat::random_bytes()),
            reset_key,
            resets: Mutex::new((0, 0)),
            make,
        });
        let i2 = inner.clone();
        let thread = plat::thread_spawn(512 * 1024, Box::new(move || server_loop(i2)));
        if thread.is_none() {
            return Err(QuicError::Net(NetError::new(NetErrorKind::Other, 0)));
        }
        Ok(Core { inner, thread: Mutex::new(thread), local })
    }

    pub(crate) fn local_addr(&self) -> SocketAddr {
        self.local
    }

    pub(crate) fn accept(&self, timeout_ms: u32) -> Option<Arc<Inner<P>>> {
        let deadline = (timeout_ms > 0).then(|| now() + timeout_ms as u64 * 1000);
        let mut q = self.inner.accepted.lock();
        loop {
            // past the deadline none is taken, one that came since neither (the next call's)
            let left = match deadline {
                Some(d) => {
                    let t = now();
                    if t >= d {
                        return None;
                    }
                    ((d - t) / 1000).clamp(1, 1000) as u32
                }
                None => 1000,
            };
            if let Some(i) = q.pop_front() {
                return Some(i);
            }
            if self.inner.stop.load(Ordering::Relaxed) {
                return None;
            }
            q = self.inner.accept_cv.wait_timeout(q, Some(left)).0;
        }
    }

    pub(crate) fn connections(&self) -> usize {
        self.inner.table.lock().conns.len()
    }

    /// (tests) the connections it has now
    pub(crate) fn conns(&self) -> Vec<Arc<Inner<P>>> {
        self.inner.table.lock().conns.values().cloned().collect()
    }

    pub(crate) fn stop(&self) {
        // the driver first: no connection comes after the table is taken
        self.inner.stop.store(true, Ordering::Relaxed);
        self.inner.accept_cv.notify_all();
        if let Some(t) = self.thread.lock().take() {
            t.join();
        }
        // out of the table, its routes and the queue of those not accepted yet: the server
        // holds none now (connections() 0); handles given out keep theirs and get its end
        let conns: Vec<Arc<Inner<P>>> = {
            let mut t = self.inner.table.lock();
            t.by_cid.clear();
            core::mem::take(&mut t.conns).into_values().collect()
        };
        self.inner.accepted.lock().clear();
        for c in conns {
            let mut st = c.st.lock();
            st.conn.conn_mut().close(0, b"server stopping", now());
            c.pump(&mut st);
            // nobody drives it now: it is over for its handles (wait_closed, reads, writes),
            // which no longer hold the server's socket (a new server may bind its port)
            st.closed.get_or_insert(QuicError::Closed { app: false, code: 0, reason: String::from("server stopped"), by_peer: false });
            c.stop.store(true, Ordering::Relaxed);
            *c.sock.lock() = None;
            drop(st);
            c.cv.notify_all();
        }
        // the server's own hold of the socket goes last, its closes sent: the port is free
        // though the server itself lives on
        *self.inner.sock.lock() = None;
    }
}

impl<P: Proto> Drop for Core<P> {
    fn drop(&mut self) {
        self.stop();
    }
}

impl<P: Proto> SrvInner<P> {
    /// the routes of a connection's IDs as they came and went
    fn routes(&self, id: u64, c: &Arc<Inner<P>>) {
        let (new, gone) = {
            let mut st = c.st.lock();
            (core::mem::take(&mut st.cids_new), core::mem::take(&mut st.cids_gone))
        };
        if new.is_empty() && gone.is_empty() {
            return;
        }
        let mut t = self.table.lock();
        for cid in gone {
            if t.by_cid.get(&cid) == Some(&id) {
                t.by_cid.remove(&cid);
            }
        }
        for cid in new {
            t.by_cid.insert(cid, id);
        }
    }

    /// a stateless reset may go now (100 a second): `take` counts one that goes
    fn reset_budget(&self, take: bool) -> bool {
        let mut r = self.resets.lock();
        let t = now() / 1_000_000;
        if r.0 != t {
            *r = (t, 0);
        }
        if r.1 >= 100 {
            return false;
        }
        if take {
            r.1 += 1;
        }
        true
    }

    /// a datagram to its connection (or a new one, or an answer) -> that connection's next timer
    fn datagram(&self, d: &mut [u8], from: &SocketAddr) -> Option<u64> {
        let found = endpoint::dcid_of(d).and_then(|dcid| {
            let t = self.table.lock();
            t.by_cid.get(dcid).and_then(|id| t.conns.get(id).map(|c| (*id, c.clone())))
        });
        if let Some((id, c)) = found {
            c.recv(d, from, None);
            self.routes(id, &c);
            return c.st.lock().conn.timeout();
        }
        let full = self.table.lock().conns.len() >= self.options.max_conns;
        // the reset budget looked at, counted only when a reset goes (an answer to a short
        // header is one)
        let short = d.first().is_some_and(|b| b & 0x80 == 0);
        let policy = Policy { tokens: &self.tokens, retry: self.options.retry || full, reset_key: &self.reset_key, may_reset: self.reset_budget(false) };
        let peer = to_addr(from);
        match endpoint::unknown(d, &peer, &policy, now() / 1000, plat::random_bytes()) {
            Action::Answer(a) => {
                if short {
                    self.reset_budget(true);
                }
                if let Some(s) = self.sock.lock().clone() {
                    let _ = s.send_to(&a, from);
                }
                None
            }
            Action::Accept(first) => {
                if full {
                    return None;
                }
                let hs = Box::new(tls::Conn::quic_server(self.tls.clone()));
                let mut conn = Conn::server(self.options.quic.clone(), hs, &first, seed(), now());
                if self.options.new_tokens {
                    let mut nonce = [0u8; 12];
                    nonce.copy_from_slice(&plat::random_bytes::<12>());
                    conn.send_token(self.tokens.new_token(&peer, now() / 1000, nonce));
                }
                let Some(sock) = self.sock.lock().clone() else { return None };
                let inner = Inner::new((self.make)(conn), sock, self.v6, None, self.options.timeout_ms);
                let id = {
                    let mut t = self.table.lock();
                    let id = t.next;
                    t.next += 1;
                    t.conns.insert(id, inner.clone());
                    id
                };
                inner.recv(d, from, None);
                self.routes(id, &inner);
                let next = inner.st.lock().conn.timeout();
                self.accepted.lock().push_back(inner);
                self.accept_cv.notify_all();
                next
            }
            Action::Drop => None,
        }
    }

    /// the timers of every connection; closed ones go -> the next timer
    fn timers(&self) -> Option<u64> {
        let conns: Vec<(u64, Arc<Inner<P>>)> = self.table.lock().conns.iter().map(|(k, v)| (*k, v.clone())).collect();
        let mut next: Option<u64> = None;
        let mut gone = Vec::new();
        for (id, c) in conns {
            let t = c.tick();
            self.routes(id, &c);
            if c.st.lock().conn.conn().is_closed() {
                gone.push(id);
                continue;
            }
            if let Some(t) = t {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        if !gone.is_empty() {
            let mut t = self.table.lock();
            let mut over = Vec::new();
            for id in gone {
                over.extend(t.conns.remove(&id));
                t.by_cid.retain(|_, v| *v != id);
            }
            drop(t);
            // a closed one's handle the program keeps holds no socket of the server's
            for c in &over {
                *c.sock.lock() = None;
            }
            // and from the queue of those not accepted yet (else it grows past max_conns)
            self.accepted.lock().retain(|c| !over.iter().any(|o| Arc::ptr_eq(o, c)));
        }
        next
    }
}

fn server_loop<P: Proto>(inner: Arc<SrvInner<P>>) {
    let mut buf = alloc::vec![0u8; RECV_BUF];
    let mut next: Option<u64> = None;
    let mut scanned = 0u64;
    loop {
        if inner.stop.load(Ordering::Relaxed) {
            return;
        }
        let t = now();
        // due, or MAX_SLEEP_MS since the last scan: a program's send sets a sooner timer on its
        // connection (a PTO) that this loop does not hear of while datagrams keep coming
        if next.is_none_or(|n| n <= t) || t.saturating_sub(scanned) >= MAX_SLEEP_MS * 1000 {
            next = inner.timers();
            scanned = t;
        }
        let t = now();
        // no longer than the next timer, nor than the next scan (MAX_SLEEP_MS after the last)
        let to_scan = (scanned + MAX_SLEEP_MS * 1000).saturating_sub(t) / 1000;
        let wait_ms = next.map_or(MAX_SLEEP_MS, |n| n.saturating_sub(t) / 1000).min(to_scan).clamp(1, MAX_SLEEP_MS) as u32;
        let Some(sock) = inner.sock.lock().clone() else { return };
        match sock.recv_from(&mut buf, wait_ms) {
            Ok((n, from)) => {
                // that connection's timer may have come sooner: only it counts, no scan of all
                // the others before their own timers are due
                if let Some(t) = inner.datagram(&mut buf[..n], &from) {
                    next = Some(next.map_or(t, |n| n.min(t)));
                }
            }
            Err(e) if e.kind == NetErrorKind::TimedOut => next = None,
            Err(_) => plat::sleep_ms(1),
        }
    }
}

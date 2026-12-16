// quic -- QUIC version 1 without I/O: packets, their protection, frames, transport parameters,
// loss recovery and congestion control, streams with flow control, and the connection of a client
// or a server on top of them (RFC 9000, 9001, 9002)
//
//   Conn::client(cfg, tls, peer, seed, now) / Conn::server(cfg, tls, first, seed, now)
//   recv(datagram, from, now)          a datagram from the peer
//   send(buf, now) -> (len, to)        the next datagram to send (None: nothing now)
//   timeout() / on_timeout(now)        the next timer (loss detection, ACK delay, idle, closing)
//   open(bidi) / write / read / finish / reset / stop / take_events / close
//   migrate(now) / key_update()        a client's move to a new local address (its socket the
//                                      caller's to change), a key update of our own
//
// The handshake is TLS 1.3 in QUIC's mode: the trait Handshake, which netio's TLS implements
// (handshake messages per encryption level, the secrets of each level, the transport parameters
// as an extension).  Packet protection with AES-128-GCM, AES-256-GCM and ChaCha20-Poly1305 and
// their header protection; Initial keys of version 1; key updates both ways; Retry with its
// integrity tag, Version Negotiation and stateless resets (endpoint.rs has what a server does
// before a connection exists: the first look at a datagram, Retry and NEW_TOKEN tokens, reset
// tokens).  Loss detection and NewReno congestion control as RFC 9002 gives them, with the PTO,
// persistent congestion and pacing; the anti-amplification limit of a server until the client's
// address is validated; path validation and migration (a client's own, a server's peer that
// moved, NAT rebinding), with the old path back when the new one fails; connection IDs issued and
// retired; 0-RTT (the remembered transport parameters, the server's refusal); idle timeout,
// closing and draining.
//
// No I/O, no clock and no randomness of its own: the caller gives the time (microseconds of a
// monotonic clock) and a seed of 32 random bytes per connection, from which every random value
// of the connection comes (ChaCha20).  Every limit is bounded: streams, their buffers (the flow
// control windows), connection IDs, ACK ranges, the frames a packet may carry.

use alloc::vec::Vec;

pub mod crypto;
pub mod endpoint;
pub mod frame;
pub mod packet;
pub mod params;
pub mod recovery;
pub mod stream;
mod conn;

pub use conn::{Config, Conn, Event, First, Stats, StreamError};

/// QUIC version 1 (RFC 9000)
pub const VERSION: u32 = 1;
/// the smallest datagram a client's Initial travels in (RFC 9000 14.1), and the size this
/// implementation sends until a larger one is known to pass
pub const MIN_DATAGRAM: usize = 1200;
/// the connection IDs this implementation issues
pub const CID_LEN: usize = 8;
/// the longest connection ID of version 1 (RFC 9000 17.2)
pub const MAX_CID_LEN: usize = 20;

// transport error codes (RFC 9000 20.1)
pub const NO_ERROR: u64 = 0x0;
pub const INTERNAL_ERROR: u64 = 0x1;
pub const CONNECTION_REFUSED: u64 = 0x2;
pub const FLOW_CONTROL_ERROR: u64 = 0x3;
pub const STREAM_LIMIT_ERROR: u64 = 0x4;
pub const STREAM_STATE_ERROR: u64 = 0x5;
pub const FINAL_SIZE_ERROR: u64 = 0x6;
pub const FRAME_ENCODING_ERROR: u64 = 0x7;
pub const TRANSPORT_PARAMETER_ERROR: u64 = 0x8;
pub const CONNECTION_ID_LIMIT_ERROR: u64 = 0x9;
pub const PROTOCOL_VIOLATION: u64 = 0xa;
pub const INVALID_TOKEN: u64 = 0xb;
pub const APPLICATION_ERROR: u64 = 0xc;
pub const CRYPTO_BUFFER_EXCEEDED: u64 = 0xd;
pub const KEY_UPDATE_ERROR: u64 = 0xe;
pub const AEAD_LIMIT_REACHED: u64 = 0xf;
pub const NO_VIABLE_PATH: u64 = 0x10;
/// CRYPTO_ERROR: 0x100 plus the TLS alert
pub const CRYPTO_ERROR: u64 = 0x100;

/// the name of a transport error code
pub fn error_name(code: u64) -> &'static str {
    match code {
        NO_ERROR => "NO_ERROR",
        INTERNAL_ERROR => "INTERNAL_ERROR",
        CONNECTION_REFUSED => "CONNECTION_REFUSED",
        FLOW_CONTROL_ERROR => "FLOW_CONTROL_ERROR",
        STREAM_LIMIT_ERROR => "STREAM_LIMIT_ERROR",
        STREAM_STATE_ERROR => "STREAM_STATE_ERROR",
        FINAL_SIZE_ERROR => "FINAL_SIZE_ERROR",
        FRAME_ENCODING_ERROR => "FRAME_ENCODING_ERROR",
        TRANSPORT_PARAMETER_ERROR => "TRANSPORT_PARAMETER_ERROR",
        CONNECTION_ID_LIMIT_ERROR => "CONNECTION_ID_LIMIT_ERROR",
        PROTOCOL_VIOLATION => "PROTOCOL_VIOLATION",
        INVALID_TOKEN => "INVALID_TOKEN",
        APPLICATION_ERROR => "APPLICATION_ERROR",
        CRYPTO_BUFFER_EXCEEDED => "CRYPTO_BUFFER_EXCEEDED",
        KEY_UPDATE_ERROR => "KEY_UPDATE_ERROR",
        AEAD_LIMIT_REACHED => "AEAD_LIMIT_REACHED",
        NO_VIABLE_PATH => "NO_VIABLE_PATH",
        0x100..=0x1ff => "CRYPTO_ERROR",
        _ => "unknown",
    }
}

/// the encryption levels of the handshake (RFC 9001 2.1)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Initial,
    /// 0-RTT: a client's early data
    Early,
    Handshake,
    /// 1-RTT
    App,
}

impl Level {
    pub fn index(self) -> usize {
        self as usize
    }
}

/// a secret of the handshake for one level and direction: the packet keys come from it
/// (crypto::Keys::new); wiped when dropped
pub struct Secret {
    pub level: Level,
    /// ours to send with (else to receive)
    pub write: bool,
    /// the TLS cipher suite (TLS_AES_128_GCM_SHA256, ...)
    pub suite: u16,
    pub secret: Vec<u8>,
}

impl Drop for Secret {
    fn drop(&mut self) {
        ::crypto::zeroize(&mut self.secret);
    }
}

/// a client's 0-RTT
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Early {
    /// not attempted (no session that allows it)
    No,
    /// sent, the server has not answered yet
    Offered,
    Accepted,
    Rejected,
}

/// TLS 1.3 as QUIC uses it (RFC 9001 4): handshake messages per level, with the secrets of each
/// level as they come; netio::tls::Conn in its QUIC mode is the one this crate's users have
pub trait Handshake: Send {
    /// begins the handshake with our transport parameters (a client sends its ClientHello
    /// now); `context` is what 0-RTT depends on (a server keeps it in its tickets and takes 0-RTT
    /// only with the same; zeros: none).  Err: it cannot begin (the connection closes at once)
    fn start(&mut self, params: Vec<u8>, context: [u8; 32]) -> Result<(), HandshakeError>;
    /// handshake bytes the peer sent at `level`, in order
    fn read(&mut self, level: Level, data: &[u8]) -> Result<(), HandshakeError>;
    /// the handshake bytes to send at `level` (taken)
    fn write(&mut self, level: Level) -> Vec<u8>;
    /// the next new secret, in the order they came
    fn secret(&mut self) -> Option<Secret>;
    /// the peer's transport parameters, once they came
    fn peer_params(&self) -> Option<Vec<u8>>;
    /// the handshake is complete (a client: the server's Finished checked and its own sent; a
    /// server: the client's Finished checked)
    fn complete(&self) -> bool;
    /// the application protocol agreed on (ALPN)
    fn alpn(&self) -> Option<Vec<u8>>;
    /// a client's 0-RTT and, while it is offered or taken, the server's transport parameters
    /// remembered with the session (RFC 9000 7.4.1)
    fn early(&self) -> (Early, Option<Vec<u8>>);
    /// the handshake took a ticket
    fn resumed(&self) -> bool;
    /// the peer's certificate chain as it came (DER, leaf first; empty: none, as from a client
    /// that was not asked for one)
    fn peer_certs(&self) -> Vec<Vec<u8>> {
        Vec::new()
    }
}

/// a handshake that failed: the TLS alert to send as CRYPTO_ERROR, and why; `transport`: a QUIC
/// transport error to close with instead (a ticket whose early_data is not 0xffffffff is
/// PROTOCOL_VIOLATION, RFC 9001 4.6.1)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandshakeError {
    pub alert: u8,
    pub why: &'static str,
    pub transport: Option<u64>,
}

impl HandshakeError {
    /// the code the connection closes with
    pub fn code(&self) -> u64 {
        self.transport.unwrap_or(CRYPTO_ERROR + self.alert as u64)
    }
}

/// a peer's address: IPv4 as ::ffff:a.b.c.d
///
/// A link-local IPv6 address means another host on every link, so its zone is part of it: a
/// datagram from the same address by another interface came on another path, validated as any
/// before the connection stays there (the zone a packet came by is not the peer's word: whoever
/// sees one may pass a copy on elsewhere)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Addr {
    pub ip: [u8; 16],
    pub port: u16,
    /// the IPv6 zone (the interface's index) of a link-local address, 0: none (zoned)
    pub zone: u32,
}

impl Addr {
    pub fn v4(ip: [u8; 4], port: u16) -> Addr {
        let mut a = [0u8; 16];
        a[10] = 0xff;
        a[11] = 0xff;
        a[12..].copy_from_slice(&ip);
        Addr { ip: a, port, zone: 0 }
    }

    pub fn v6(ip: [u8; 16], port: u16) -> Addr {
        Addr { ip, port, zone: 0 }
    }

    /// the address by zone `zone`: a link-local IPv6 one's (fe80::/10), the others have none
    pub fn zoned(self, zone: u32) -> Addr {
        let link_local = self.ip[0] == 0xfe && self.ip[1] & 0xc0 == 0x80;
        Addr { zone: if link_local { zone } else { 0 }, ..self }
    }

    /// the IPv4 address of a mapped one
    pub fn ipv4(&self) -> Option<[u8; 4]> {
        (self.ip[..10] == [0; 10] && self.ip[10] == 0xff && self.ip[11] == 0xff).then(|| [self.ip[12], self.ip[13], self.ip[14], self.ip[15]])
    }

    /// the same host, perhaps another port (RFC 9000 9.4: a new port alone keeps the congestion
    /// state)
    pub fn same_host(&self, o: &Addr) -> bool {
        self.ip == o.ip && self.zone == o.zone
    }
}

/// the random numbers of a connection: ChaCha20 from the caller's seed
#[derive(Clone)]
pub(crate) struct Drbg {
    key: [u8; 32],
    ctr: u64,
}

impl Drbg {
    pub(crate) fn new(seed: [u8; 32]) -> Drbg {
        Drbg { key: seed, ctr: 0 }
    }

    pub(crate) fn fill(&mut self, out: &mut [u8]) {
        let mut n = [0u8; 12];
        for part in out.chunks_mut(64) {
            n[4..].copy_from_slice(&self.ctr.to_be_bytes());
            let b = ::crypto::chacha::block(&self.key, 0, &n);
            part.copy_from_slice(&b[..part.len()]);
            self.ctr += 1;
        }
    }

    pub(crate) fn u64(&mut self) -> u64 {
        let mut b = [0u8; 8];
        self.fill(&mut b);
        u64::from_be_bytes(b)
    }
}

impl Drop for Drbg {
    fn drop(&mut self) {
        ::crypto::zeroize(&mut self.key);
    }
}

// ------------------------------------------------------------------ variable-length integers

/// the largest variable-length integer (2^62 - 1)
pub const MAX_VARINT: u64 = (1 << 62) - 1;

/// the bytes of v as a variable-length integer (RFC 9000 16)
pub fn varint_len(v: u64) -> usize {
    match v {
        0..=63 => 1,
        64..=16383 => 2,
        16384..=1_073_741_823 => 4,
        _ => 8,
    }
}

/// appends v (at most MAX_VARINT; larger values are cut to it)
pub fn put_varint(out: &mut Vec<u8>, v: u64) {
    let v = v.min(MAX_VARINT);
    match varint_len(v) {
        1 => out.push(v as u8),
        2 => out.extend_from_slice(&(v as u16 | 0x4000).to_be_bytes()),
        4 => out.extend_from_slice(&(v as u32 | 0x8000_0000).to_be_bytes()),
        _ => out.extend_from_slice(&(v | 0xc000_0000_0000_0000).to_be_bytes()),
    }
}

/// a reader of bytes in network order
#[derive(Clone)]
pub struct Rd<'a> {
    pub b: &'a [u8],
}

impl<'a> Rd<'a> {
    pub fn new(b: &'a [u8]) -> Rd<'a> {
        Rd { b }
    }

    pub fn is_empty(&self) -> bool {
        self.b.is_empty()
    }

    pub fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.b.len() < n {
            return None;
        }
        let (a, rest) = self.b.split_at(n);
        self.b = rest;
        Some(a)
    }

    pub fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }

    pub fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|b| u16::from_be_bytes([b[0], b[1]]))
    }

    pub fn u32(&mut self) -> Option<u32> {
        self.take(4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// a variable-length integer
    pub fn varint(&mut self) -> Option<u64> {
        let first = *self.b.first()?;
        let n = 1usize << (first >> 6);
        let b = self.take(n)?;
        let mut v = (b[0] & 0x3f) as u64;
        for x in &b[1..] {
            v = v << 8 | *x as u64;
        }
        Some(v)
    }

    /// a variable-length integer and whether it came in its shortest form (Some also for a longer one: false
    /// then).  RFC 9000 12.4 asks the shortest of frame types: a caller that needs it refuses false
    pub fn varint_min(&mut self) -> Option<(u64, bool)> {
        let n = 1usize << (self.b.first()? >> 6);
        let v = self.varint()?;
        Some((v, varint_len(v) == n))
    }
}

// ------------------------------------------------------------------ ranges

/// a set of u64 ranges [start, end) in order, merged; bounded only by a call of cap(n) (the
/// lowest go past n) -- insert alone keeps every separate range
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ranges {
    pub list: Vec<(u64, u64)>,
}

impl Ranges {
    pub fn new() -> Ranges {
        Ranges { list: Vec::new() }
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// adds [s, e)
    pub fn insert(&mut self, s: u64, e: u64) {
        if s >= e {
            return;
        }
        // the first range that ends at or after s
        let i = self.list.partition_point(|r| r.1 < s);
        let mut j = i;
        let mut ns = s;
        let mut ne = e;
        while j < self.list.len() && self.list[j].0 <= e {
            ns = ns.min(self.list[j].0);
            ne = ne.max(self.list[j].1);
            j += 1;
        }
        self.list.splice(i..j, core::iter::once((ns, ne)));
    }

    /// removes [s, e)
    pub fn remove(&mut self, s: u64, e: u64) {
        if s >= e {
            return;
        }
        let mut out = Vec::with_capacity(self.list.len() + 1);
        for &(a, b) in &self.list {
            if b <= s || a >= e {
                out.push((a, b));
                continue;
            }
            if a < s {
                out.push((a, s));
            }
            if b > e {
                out.push((e, b));
            }
        }
        self.list = out;
    }

    pub fn contains(&self, v: u64) -> bool {
        let i = self.list.partition_point(|r| r.1 <= v);
        i < self.list.len() && self.list[i].0 <= v
    }

    /// the whole of [s, e) is in the set
    pub fn covers(&self, s: u64, e: u64) -> bool {
        if s >= e {
            return true;
        }
        let i = self.list.partition_point(|r| r.1 <= s);
        i < self.list.len() && self.list[i].0 <= s && self.list[i].1 >= e
    }

    pub fn max(&self) -> Option<u64> {
        self.list.last().map(|r| r.1 - 1)
    }

    pub fn min(&self) -> Option<u64> {
        self.list.first().map(|r| r.0)
    }

    /// keeps the `cap` highest ranges
    pub fn cap(&mut self, cap: usize) {
        if self.list.len() > cap {
            let n = self.list.len() - cap;
            self.list.drain(..n);
        }
    }

    /// the first range, removed
    pub fn pop_first(&mut self) -> Option<(u64, u64)> {
        if self.list.is_empty() { None } else { Some(self.list.remove(0)) }
    }
}

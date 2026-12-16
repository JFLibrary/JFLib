// endpoint -- the server's and the client's protocol without I/O (docs/TRANSPORT.md "Handschlag")
//
//   ServerCore::new(ServerConfig, secret)
//     .datagram(from, bytes, now)        a UDP datagram
//     .stream_open(id, addr, now) / .stream_message(id, bytes, now) / .stream_closed(id, code)
//                                        a WebSocket (or any reliable message stream)
//     .tick(now)                         keep-alives, timeouts, streams that never said CONNECT
//     .send(conn, payload, now) -> seq   .disconnect(conn, now); over one payload (up to
//                                        max_unreliable) in pieces, whole or not at all (frag.rs)
//     .congestion(conn)                  UDP: NewReno's window, flight and rate (cc.rs)
//     .introduce(host, guest, now) -> id the rendezvous (rendezvous.rs): two UDP clients get each
//                                        other's addresses and punch; RELAYED packets between them
//                                        are forwarded under relay_bytes_per_s; WHOAMI answered
//     .send_reliable(conn, message, now) the reliable channel: any size up to max_message, in
//                                        order, resent until it arrives (reliable.rs)
//     .take_out() -> Out (what to send where, streams to close)   .poll_event() -> ServerEvent
//     .set_static_key(secret) / .public_key()   a long-lived X25519 key clients may pin
//   ClientCore::new(ClientConfig, random [32], stream)
//     .start(now) / .packet(bytes, now) / .tick(now) / .send(payload, now) / .disconnect(now)
//     .send_reliable(message, now) / .max_unreliable() / .congestion()
//     .whoami(now) / .register(locals, key, now) / .send_control(control, now)   the rendezvous
//     .send_relayed(intro, packet, now)  (rendezvous.rs; ClientEvent::Seen, Introduced, Relayed)
//     .transport_closed(code) / .take_out() -> bytes / .poll_event() -> ClientEvent
//
// Time and randomness are the caller's (microseconds; the server's secret, the client's 32 random
// bytes), so tests run them on a virtual clock over a simulated network (apps/nettest), the same
// on every run.  The UDP handshake: CONNECT (padded) -> CHALLENGE with a stateless cookie,
// HMAC-SHA256 over the client's address, its nonce and the time -> RESPONSE (padded) with the
// cookie and the client's ephemeral X25519 key -> ACCEPT with a random token, the server's
// ephemeral key and `confirm`, the proof that it derived the same keys (seal.rs).  From then on
// every DATA and DISCONNECT is sealed with ChaCha20-Poly1305 under keys of this connection alone:
// who listens reads nothing, a changed, forged or replayed packet is dropped.  With
// ClientConfig::server_key the keys also need the server's static secret, so nobody on the path
// can take the server's place; without it they keep out only those who listen.  Nothing is kept
// for an address before its RESPONSE proves it receives there, the answers before that are
// smaller than the requests, and challenges_per_s bounds the work for all of them (an HMAC for a
// CHALLENGE; for an ACCEPT two or three X25519, which a lost ACCEPT does not repeat).  A WebSocket
// sends CONNECT and gets ACCEPT (token 0, no keys); TCP has proved the address, and wss:// is
// its encryption.

use alloc::collections::{BTreeMap, VecDeque};
use alloc::vec::Vec;

use plat::net::{IpAddr, SocketAddr};

use crypto::x25519;

use crate::cc::Congestion;
use crate::conn::{Bucket, Conn, Event, Settings, Stats};
use crate::frag::{largest, FRAG_HEAD};
use crate::packet::{self, Packet, DATA_HEADER, DISCONNECT_HEADER, FLAG_STATIC_KEY, HANDSHAKE_SIZE, KIND_DATA, KIND_FRAGMENT, KIND_RELAYED, KIND_RELIABLE, MAX_UDP_PAYLOAD, TAG};
use crate::reliable::{self, CHUNK_HEAD};
use crate::rendezvous::{Control, Intro, MAX_LOCALS, RELAY_OVERHEAD};
use crate::seal::{self, Generator, Handshake, Keys};
use crate::{Error, Reason, Transport};

/// how long a cookie of a CHALLENGE stays good (seconds)
const COOKIE_S: u32 = 10;
/// what an unreliable send over a WebSocket leaves free in the queue (at most a quarter of it) for
/// the packets of netchan itself: keep-alives, acks, reliable chunks.  One that cannot be queued ends
/// the connection, so a message that filled the queue to the last byte closed it at the next
/// keep-alive (CodeRabbit on #70)
pub const CONTROL_ROOM: usize = 64 * 1024;

/// the bytes of a WebSocket queue of `max` that unreliable sends may fill (CONTROL_ROOM left free)
pub fn stream_send_budget(max: usize) -> usize {
    max - CONTROL_ROOM.min(max / 4)
}
/// DISCONNECT over UDP goes out this many times (it is not acknowledged)
const BYE_COPIES: usize = 3;
/// the share of challenges_per_s one address prefix (IPv4 /24, IPv6 /48) gets: 1 / PREFIX_SHARE
const PREFIX_SHARE: u32 = 16;
/// the prefixes whose key-work budget is kept (more: only the budget of all counts for the new one)
const PREFIXES_MAX: usize = 4096;

/// a server's limits and timing
#[derive(Clone, Copy, Debug)]
pub struct ServerConfig {
    /// the app's protocol id: clients with another one are refused (another game, another version)
    pub protocol: u32,
    /// connections at once (UDP and WebSocket together)
    pub max_connections: usize,
    /// connections from one IP address
    pub max_per_ip: usize,
    /// the largest payload of a UDP message, both ways (at most MAX_UDP_PAYLOAD)
    pub max_payload: usize,
    /// the largest payload of a message over a WebSocket, both ways
    pub max_stream_payload: usize,
    /// the largest unreliable message in pieces, both ways: send cuts one over a payload into at
    /// most frag::MAX_PIECES pieces (FRAGMENT; max_unreliable(id) is the actual limit), and a
    /// client's larger one in pieces is dropped whole.  A message of one payload goes as DATA
    /// whatever this says, and is not checked against it (0 or at most a payload: no pieces).  Both
    /// sides must agree, there is no negotiation.  Every piece counts against the receiver's
    /// packets_per_s and bytes_per_s, and one dropped there loses the message: with the defaults
    /// (300 packets and 256 KiB a second, bursts of 2 s) a message of 64 KiB is 55 pieces and about
    /// 67 KB, so about four a second is the most; over a WebSocket pieces that come faster than the
    /// receiver's budget has room for (bursts of 2 x bytes_per_s and 2 x packets_per_s, refilled at
    /// those rates; the number of pieces alone does not decide it) end the connection
    /// (RateLimit)
    pub max_unreliable: usize,
    /// nothing received for this long ends a connection
    pub timeout_ms: u32,
    /// an empty DATA packet after this long without sending (carries the acks)
    pub keepalive_ms: u32,
    /// packets a second from one client (UDP: more are dropped; WebSocket: it is disconnected)
    pub packets_per_s: u32,
    /// bytes a second from one client (as packets_per_s)
    pub bytes_per_s: u32,
    /// handshakes a second whose keys the server works out (two or three X25519 each), for all
    /// addresses together; one address prefix (IPv4 /24, IPv6 /48) gets a sixteenth of it.  Counted
    /// after the cookie checked, so a forged sender costs nothing of it; CONNECTs are answered without
    /// it (a HMAC, and less goes back than came: a flood of them throttled new players)
    pub challenges_per_s: u32,
    /// a WebSocket must send its CONNECT within this long
    pub handshake_ms: u32,
    /// the largest message of the reliable channel, both ways (a client's larger one ends its
    /// connection)
    pub max_message: usize,
    /// bytes of reliable messages queued for one client before send_reliable says Backlog
    pub max_reliable_queued: usize,
    /// bytes a second of reliable chunks to one client (below what its bytes_per_s takes)
    pub reliable_bytes_per_s: u32,
    /// UDP: congestion control (NewReno, cc.rs): the reliable channel sends within the window and
    /// its pacing, under reliable_bytes_per_s; false: at reliable_bytes_per_s alone, as before U28b
    pub congestion: bool,
    /// UDP: send refuses a message that would go past the congestion window while something is in
    /// flight (Error::Congested); false (the default): the window only advises (congestion()), send
    /// never refuses.  Only with congestion on: without it there is no window, and send never refuses
    pub congestion_limits_send: bool,
    /// the rendezvous: bytes a second it forwards between two clients it introduced (RELAYED, per
    /// intro, beside the clients' own rate limits); 0: it forwards nothing
    pub relay_bytes_per_s: u32,
    /// the rendezvous: how long an intro cannot be idle after it was made, also when it relays nothing
    /// (ms): the guest may still fall back to it (punch_ms, then a direct handshake that fails within
    /// connect_ms).  It counts from the intro, the guest's window from the INTRO's arrival: keep it
    /// above the guests' punch_ms plus HostConfig::peer's connect_ms and the INTRO's way (the
    /// defaults: 3 s + 5 s against 10 s); past it a new intro may take the slot, and a later fallback
    /// names an intro the rendezvous no longer knows.  Idle is an intro older than this and, if it ever forwarded a packet, quiet for
    /// RELAY_IDLE_US; a client's ninth intro pushes out its oldest idle one, and the intro limit says
    /// Backlog only when none of its eight is idle (introduce is Backlog too when the other client's
    /// eight are not, or a reliable queue has no room now).  An idle intro stays until a new one needs
    /// its place (or a client leaves); 0: one that relays nothing is idle at once, not gone at once
    pub intro_grace_ms: u32,
}

impl Default for ServerConfig {
    fn default() -> Self {
        ServerConfig {
            protocol: 0,
            max_connections: 64,
            max_per_ip: 16,
            max_payload: 1200,
            max_stream_payload: 64 * 1024,
            max_unreliable: crate::conn::MAX_UNRELIABLE,
            timeout_ms: 5000,
            keepalive_ms: 100,
            packets_per_s: 300,
            bytes_per_s: 256 * 1024,
            challenges_per_s: 2000,
            handshake_ms: 5000,
            max_message: 1 << 20,
            max_reliable_queued: 4 << 20,
            reliable_bytes_per_s: 128 * 1024,
            congestion: true,
            congestion_limits_send: false,
            relay_bytes_per_s: 64 * 1024,
            intro_grace_ms: 10_000,
        }
    }
}

/// where a packet goes
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// a UDP datagram to this address
    Udp(SocketAddr),
    /// a message on this stream (WebSocket)
    Stream(u32),
}

/// what a core wants done
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Out {
    /// send these bytes
    Send(Route, Vec<u8>),
    /// close this stream (after what was sent on it)
    Close(u32),
}

/// what happened on the server
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ServerEvent {
    /// a client came (`addr`: its address, if the transport knows it)
    Connected { id: u32, transport: Transport, addr: Option<SocketAddr> },
    /// a message of a client
    Message { id: u32, seq: u16, data: Vec<u8> },
    /// a message of a client's reliable channel, whole and in order
    Reliable { id: u32, data: Vec<u8> },
    /// the server counts a packet it sent delivered: an ack named it (over a WebSocket also: a whole
    /// window went without an answer, which does not mean the client has it yet)
    Delivered { id: u32, seq: u16 },
    /// the server counts a packet it sent lost (UDP): the client's acks passed it by, or a whole
    /// window went without an answer (it may still have arrived)
    Lost { id: u32, seq: u16 },
    /// a client is gone
    Disconnected { id: u32, reason: Reason },
}

/// what the server counted beyond its connections
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ServerStats {
    /// CHALLENGE answers sent
    pub challenges: u64,
    /// connections taken
    pub accepted: u64,
    /// clients refused (full, protocol, address)
    pub denied: u64,
    /// packets that were no packet, a wrong kind, a wrong cookie or token, or a handshake with a
    /// key that gives no shared secret (forged DATA of a connection: its Stats::forged)
    pub bad: u64,
    /// handshakes over challenges_per_s, left without an answer
    pub throttled: u64,
    /// RELAYED packets forwarded between introduced clients
    pub relayed: u64,
    /// RELAYED packets not forwarded: an intro that is not the sender's, over relay_bytes_per_s,
    /// too large for the other's connection
    pub relay_dropped: u64,
    /// intros made (ServerCore::introduce)
    pub intros: u64,
    /// RESPONSEs with another nonce or key from an address whose connection is still alive, left
    /// without an answer (a client that starts again gets in once its old connection was quiet for
    /// a second; someone on the path who saw a CHALLENGE ended the connection before)
    pub kept: u64,
    /// DATA from addresses without a connection
    pub unknown: u64,
    /// WHOAMI that could never be answered: the client takes no payload past a chunk's head, or the
    /// answer is larger than reliable::CONTROL_MAX or max_reliable_queued (a control message:
    /// max_message does not bound it)
    pub unanswered: u64,
}

struct Peer {
    conn: Conn,
    route: Route,
    nonce: u64,
    addr: Option<SocketAddr>,
    // UDP: the client's key and the ACCEPT, sent again when its RESPONSE comes again
    client_key: [u8; 32],
    accept: Vec<u8>,
    // the payload a packet to this peer may have: the server's limit, the client's if smaller (at
    // least a reliable chunk's head and a byte)
    room: usize,
    // the rendezvous: the client's LAN addresses and static public key (REGISTER); an answer to
    // WHOAMI that its reliable queue could not take yet
    locals: Vec<SocketAddr>,
    host_key: Option<[u8; 32]>,
    seen_due: bool,
    // the payload of its DATA and FRAGMENT packets: the server's limit, the client's as it gave it
    send_room: usize,
}

/// two clients the rendezvous introduced, and the bytes a second it forwards between them
struct Pair {
    host: u32,
    guest: u32,
    bucket: Bucket,
    // when it last forwarded a packet (0: never); when it was made
    last: u64,
    made: u64,
}

/// the intros one client may be in at once (the oldest idle one goes)
const INTROS_PER_PEER: usize = 8;
/// an intro that has forwarded a packet is idle once it forwarded nothing for this long, and older
/// than ServerConfig::intro_grace_ms: it may go for a new one (µs).  One that never forwarded is idle
/// once intro_grace_ms has passed
pub const RELAY_IDLE_US: u64 = 5_000_000;

/// the server's static X25519 key; zeroed when dropped
struct StaticKey {
    secret: [u8; 32],
    public: [u8; 32],
}

impl Drop for StaticKey {
    fn drop(&mut self) {
        crypto::zeroize(&mut self.secret);
    }
}

/// the server's protocol (see the top of this file)
pub struct ServerCore {
    cfg: ServerConfig,
    // the key of the cookies and tokens (from the secret, which is not kept: the generator's seed
    // cannot be had from this key, so a later leak does not give the past ephemeral keys)
    mac_key: [u8; 32],
    keygen: Generator,
    static_key: Option<StaticKey>,
    tokens: u64,
    peers: BTreeMap<u32, Peer>,
    by_addr: BTreeMap<SocketAddr, u32>,
    by_stream: BTreeMap<u32, u32>,
    pending: BTreeMap<u32, (u64, Option<SocketAddr>)>,
    next_id: u32,
    events: VecDeque<ServerEvent>,
    out: VecDeque<Out>,
    // the key-work budget: of all addresses, of each prefix
    answers: Bucket,
    prefixes: BTreeMap<[u8; 8], Bucket>,
    stats: ServerStats,
    // the rendezvous: intros by id, the order they were made in, control messages to answer
    pairs: BTreeMap<u64, Pair>,
    intro_order: VecDeque<u64>,
    intro_count: u64,
    controls: VecDeque<(u32, Vec<u8>)>,
}

impl ServerCore {
    /// a server with these limits; `secret` keys the cookies and tokens and seeds the ephemeral
    /// keys of the handshakes (random in a real server, fixed in tests)
    pub fn new(cfg: ServerConfig, secret: [u8; 32], now: u64) -> ServerCore {
        let mut secret = secret;
        let mac_key = crypto::hmac::hmac_sha256(&secret, b"netchan v2 mac");
        let keygen = Generator::new(&secret);
        crypto::zeroize(&mut secret);
        let mut cfg = cfg;
        cfg.max_payload = cfg.max_payload.clamp(1, MAX_UDP_PAYLOAD);
        cfg.max_stream_payload = cfg.max_stream_payload.max(1);
        ServerCore {
            cfg,
            mac_key,
            keygen,
            static_key: None,
            tokens: 0,
            peers: BTreeMap::new(),
            by_addr: BTreeMap::new(),
            by_stream: BTreeMap::new(),
            pending: BTreeMap::new(),
            next_id: 1,
            events: VecDeque::new(),
            out: VecDeque::new(),
            answers: Bucket::new(cfg.challenges_per_s, now),
            prefixes: BTreeMap::new(),
            stats: ServerStats::default(),
            pairs: BTreeMap::new(),
            intro_order: VecDeque::new(),
            intro_count: 0,
            controls: VecDeque::new(),
        }
    }

    /// the limits in force (max_payload clamped)
    pub fn config(&self) -> &ServerConfig {
        &self.cfg
    }

    /// a long-lived X25519 secret: clients that know its public key (ClientConfig::server_key)
    /// include it in their keys, so only this server can answer them.  Kept by the app (32 random
    /// bytes, made once); clients without the key still connect with ephemeral keys only
    pub fn set_static_key(&mut self, secret: [u8; 32]) {
        let public = x25519::public_key(&secret);
        self.static_key = Some(StaticKey { secret, public });
    }

    /// the public key of set_static_key (for the clients' ClientConfig::server_key)
    pub fn public_key(&self) -> Option<[u8; 32]> {
        self.static_key.as_ref().map(|k| k.public)
    }

    fn settings(&self) -> Settings {
        Settings { timeout_ms: self.cfg.timeout_ms, keepalive_ms: self.cfg.keepalive_ms, packets_per_s: self.cfg.packets_per_s, bytes_per_s: self.cfg.bytes_per_s }
    }

    fn limits(&self) -> reliable::Limits {
        reliable::Limits { max_message: self.cfg.max_message, max_queued: self.cfg.max_reliable_queued, bytes_per_s: self.cfg.reliable_bytes_per_s }
    }

    // the payload a packet to a peer on this route may have: the server's limit, the client's if it
    // gave a smaller one (0: none given, a client of before)
    fn room(&self, route: Route, client: u32) -> usize {
        let own = if matches!(route, Route::Udp(_)) { self.cfg.max_payload } else { self.cfg.max_stream_payload };
        if client == 0 { own } else { own.min((client as usize).max(CHUNK_HEAD + 1)) }
    }

    // the payload of the unreliable packets to a peer on this route: the server's limit, the client's
    // exactly as it gave it (a reliable chunk needs more: room)
    fn send_room(&self, route: Route, client: u32) -> usize {
        let own = if matches!(route, Route::Udp(_)) { self.cfg.max_payload } else { self.cfg.max_stream_payload };
        if client == 0 { own } else { own.min(client as usize).max(1) }
    }

    // how long a connection must have been quiet before a new handshake from its address replaces it
    fn quiet_us(&self) -> u64 {
        (self.cfg.keepalive_ms as u64 * 4).max(1000).min(self.cfg.timeout_ms.max(1) as u64) * 1000
    }

    // the key work of one handshake from `ip`: within the budget of all and of its prefix
    fn key_budget(&mut self, ip: &IpAddr, now: u64) -> bool {
        let pre = prefix(ip);
        if !self.prefixes.contains_key(&pre) && self.prefixes.len() >= PREFIXES_MAX {
            // the prefixes whose budget is full again have nothing to remember
            self.prefixes.retain(|_, b| !b.full(now));
        }
        let share = (self.cfg.challenges_per_s / PREFIX_SHARE).max(1);
        let room = self.prefixes.len() < PREFIXES_MAX;
        let ok = match self.prefixes.get_mut(&pre) {
            Some(b) => b.take(1, now),
            None if room => {
                let mut b = Bucket::new(share, now);
                let ok = b.take(1, now);
                self.prefixes.insert(pre, b);
                ok
            }
            None => true,
        };
        ok && self.answers.take(1, now)
    }

    // the RELIABLE packets that are due for a peer
    fn flush(&mut self, id: u32, now: u64) {
        let Some(p) = self.peers.get_mut(&id) else { return };
        let (route, room) = (p.route, p.room);
        loop {
            let mut b = Vec::new();
            if p.conn.write_reliable(now, room, &mut b).is_none() {
                break;
            }
            self.out.push_back(Out::Send(route, b));
        }
    }

    fn cookie(&self, from: &SocketAddr, nonce: u64, time: u32) -> [u8; 16] {
        let mut d = [0u8; 34];
        d[..16].copy_from_slice(&ip16(&from.ip));
        d[16..18].copy_from_slice(&from.port.to_le_bytes());
        d[18..26].copy_from_slice(&nonce.to_le_bytes());
        d[26..30].copy_from_slice(&time.to_le_bytes());
        d[30..34].copy_from_slice(b"ck01");
        let h = crypto::hmac::hmac_sha256(&self.mac_key, &d);
        let mut m = [0u8; 16];
        m.copy_from_slice(&h[..16]);
        m
    }

    fn new_token(&mut self) -> u32 {
        loop {
            self.tokens += 1;
            let mut d = [0u8; 12];
            d[..8].copy_from_slice(&self.tokens.to_le_bytes());
            d[8..].copy_from_slice(b"tk01");
            let h = crypto::hmac::hmac_sha256(&self.mac_key, &d);
            let t = u32::from_le_bytes([h[0], h[1], h[2], h[3]]);
            if t != 0 {
                return t;
            }
        }
    }

    fn send_raw(&mut self, route: Route, p: Packet<'_>) {
        self.out.push_back(Out::Send(route, p.to_vec(false)));
    }

    fn new_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        id
    }

    // take a peer's events into the server's
    fn drain(&mut self, id: u32) {
        let Some(p) = self.peers.get_mut(&id) else { return };
        while let Some(e) = p.conn.take_event() {
            self.events.push_back(match e {
                Event::Message { seq, data } => ServerEvent::Message { id, seq, data },
                Event::Reliable(data) => ServerEvent::Reliable { id, data },
                Event::Delivered(seq) => ServerEvent::Delivered { id, seq },
                Event::Lost(seq) => ServerEvent::Lost { id, seq },
                Event::Control(data) => {
                    self.controls.push_back((id, data));
                    continue;
                }
            });
        }
    }

    // the control messages of the rendezvous that came: WHOAMI answered, REGISTER kept (a client of a
    // later version may send others: ignored)
    fn run_controls(&mut self, now: u64) {
        while let Some((id, m)) = self.controls.pop_front() {
            let Some(p) = self.peers.get_mut(&id) else { continue };
            match Control::decode(&m) {
                Some(Control::WhoAmI) => {
                    // (a full queue: the answer waits for room, tick tries again; CodeRabbit on #74
                    // found it dropped)
                    p.seen_due = true;
                    self.answer_seen(id, now);
                }
                Some(Control::Register { locals, key }) => {
                    p.locals = locals.into_iter().take(MAX_LOCALS).collect();
                    p.host_key = key;
                }
                _ => self.stats.bad += 1,
            }
        }
    }

    // the answer to a client's WHOAMI, when its reliable queue takes it (Size: never, it is dropped)
    fn answer_seen(&mut self, id: u32, now: u64) {
        let cap = crate::reliable::CONTROL_MAX.min(self.cfg.max_reliable_queued);
        let Some(p) = self.peers.get_mut(&id).filter(|p| p.seen_due) else { return };
        let Some(a) = p.addr else {
            p.seen_due = false;
            return;
        };
        let msg = Control::Seen(a).encode();
        // (an answer that can never go is not tried again: a client that takes no payload past a
        // chunk's head (the reliable channel would send it for good), or one larger than the whole
        // queue (Backlog on every tick, also an empty one).  CodeRabbit on #74)
        if p.send_room <= CHUNK_HEAD || msg.len() > cap {
            p.seen_due = false;
            self.stats.unanswered += 1;
            return;
        }
        let chunk = p.room.saturating_sub(CHUNK_HEAD);
        if p.conn.send_control(&msg, chunk) != Err(Error::Backlog) {
            p.seen_due = false;
            self.flush(id, now);
        }
    }

    /// the rendezvous: introduce two UDP clients, `host` to accept the other's connection and
    /// `guest` to make it (rendezvous.rs) -> the intro's id.  Both get an INTRO with the other's
    /// address as this server sees it, its LAN addresses (REGISTER), a fresh punch key and the payload
    /// a relayed connection has room for; the guest also the host's static public key.  RELAYED
    /// packets of the intro are forwarded between them from now on (relay_bytes_per_s).  A client
    /// is in at most 8 intros: a new one makes room by its oldest idle one: older than
    /// intro_grace_ms, and, if it ever forwarded a packet, nothing forwarded for RELAY_IDLE_US (one
    /// that never forwarded anything is idle once intro_grace_ms has passed).  NotConnected: no such client;
    /// Unsupported: one is a WebSocket (it cannot punch), or the payloads (the server's, theirs)
    /// cannot carry a relayed handshake (rendezvous::MIN_RELAY_PAYLOAD) or a chunk of the INTRO, or
    /// the INTRO could never be queued (larger than reliable::CONTROL_MAX or max_reliable_queued; an
    /// INTRO is a control message, max_message does not bound it); Backlog: one of them is in 8
    /// intros none of which is idle, or its reliable queue has no room for the INTRO now (nothing
    /// was sent to either; try again later)
    pub fn introduce(&mut self, host: u32, guest: u32, now: u64) -> Result<u64, Error> {
        let (Some(h), Some(g)) = (self.peers.get(&host), self.peers.get(&guest)) else { return Err(Error::NotConnected) };
        let (Some(ha), Some(ga)) = (h.addr.filter(|_| matches!(h.route, Route::Udp(_))), g.addr.filter(|_| matches!(g.route, Route::Udp(_)))) else {
            return Err(Error::Unsupported);
        };
        if host == guest {
            return Err(Error::Unsupported);
        }
        // (CodeRabbit on #74: with a payload of 5 no chunk of the INTRO could go, and under 104 the
        // relay could not carry the peers' handshake; both were Ok and then silence)
        if h.room.min(g.room) <= CHUNK_HEAD || h.send_room.min(g.send_room).min(self.cfg.max_payload) < crate::rendezvous::MIN_RELAY_PAYLOAD {
            return Err(Error::Unsupported);
        }
        let room = h.send_room.min(g.send_room).min(self.cfg.max_payload).saturating_sub(RELAY_OVERHEAD).min(u16::MAX as usize) as u16;
        let (h_locals, g_locals, h_key) = (h.locals.clone(), g.locals.clone(), h.host_key);
        // (a review of #74: an intro that relays a game is not pushed out by a new one; and both INTROs
        // fit their queues before either goes, so no side gets one the other lacks)
        // (and only once intro_grace_ms has passed: the guest's fallback to the rendezvous may still
        // come; pushed out, it got a relay with an intro the rendezvous no longer knew.  CodeRabbit on
        // #74)
        let grace = self.cfg.intro_grace_ms as u64 * 1000;
        let idle = |p: &Pair| (p.last == 0 || now.saturating_sub(p.last) >= RELAY_IDLE_US) && now.saturating_sub(p.made) >= grace;
        for peer in [host, guest] {
            let mine = |p: &&Pair| p.host == peer || p.guest == peer;
            if self.pairs.values().filter(mine).count() >= INTROS_PER_PEER && !self.pairs.values().filter(mine).any(idle) {
                return Err(Error::Backlog);
            }
        }
        // an id nobody can guess, from the cookies' key and a count
        self.intro_count += 1;
        let mut d = [0u8; 12];
        d[..8].copy_from_slice(&self.intro_count.to_le_bytes());
        d[8..].copy_from_slice(b"in01");
        let hm = crypto::hmac::hmac_sha256(&self.mac_key, &d);
        let id = u64::from_le_bytes([hm[0], hm[1], hm[2], hm[3], hm[4], hm[5], hm[6], hm[7]]);
        let mut key = self.keygen.next_secret();
        let to_host = Control::Intro(Intro { id, host: true, key, room, peer_key: None, public: ga, locals: g_locals }).encode();
        let to_guest = Control::Intro(Intro { id, host: false, key, room, peer_key: h_key, public: ha, locals: h_locals }).encode();
        crypto::zeroize(&mut key);
        // (an INTRO is a control message: within reliable::CONTROL_MAX on both sides, whatever the
        // app's max_message; one over the whole reliable queue (max_reliable_queued) could never go:
        // Unsupported, not Backlog.  CodeRabbit on #74)
        if to_host.len().max(to_guest.len()) > crate::reliable::CONTROL_MAX.min(self.cfg.max_reliable_queued) {
            return Err(Error::Unsupported);
        }
        if [(host, &to_host), (guest, &to_guest)].iter().any(|(peer, m)| !self.peers.get(peer).is_some_and(|p| p.conn.control_fits(m.len()))) {
            return Err(Error::Backlog);
        }
        for (peer, msg) in [(host, to_host), (guest, to_guest)] {
            if let Some(p) = self.peers.get_mut(&peer) {
                let chunk = p.room.saturating_sub(CHUNK_HEAD);
                p.conn.send_control(&msg, chunk)?;
            }
            self.flush(peer, now);
        }
        // a client in too many intros: its oldest idle one goes
        for peer in [host, guest] {
            while self.pairs.values().filter(|p| p.host == peer || p.guest == peer).count() >= INTROS_PER_PEER {
                let Some(old) = self.intro_order.iter().copied().find(|i| self.pairs.get(i).is_some_and(|p| (p.host == peer || p.guest == peer) && idle(p))) else { break };
                self.pairs.remove(&old);
                self.intro_order.retain(|&i| i != old);
            }
        }
        self.pairs.insert(id, Pair { host, guest, bucket: Bucket::new(self.cfg.relay_bytes_per_s, now), last: 0, made: now });
        self.intro_order.push_back(id);
        self.stats.intros += 1;
        Ok(id)
    }

    // a RELAYED packet's payload (intro u64, the packet) from client `from`: to the intro's other
    // client, if the intro is the sender's and its rate allows
    fn relay(&mut self, from: u32, payload: &[u8], now: u64) {
        let fwd = (|| {
            let intro = u64::from_le_bytes(payload.get(..8)?.try_into().ok()?);
            let pair = self.pairs.get_mut(&intro)?;
            let to = if pair.host == from { pair.guest } else if pair.guest == from { pair.host } else { return None };
            Some((to, intro))
        })();
        let Some((to, intro)) = fwd else {
            self.stats.relay_dropped += 1;
            return;
        };
        // (a RELAYED packet is unreliable: the client's payload as it gave it; the pair's budget pays
        // only for one that goes on, CodeRabbit on #74: one too large for the other took it first)
        let fits = self.peers.get(&to).is_some_and(|p| payload.len() <= p.send_room);
        let paid = fits && self.cfg.relay_bytes_per_s > 0 && self.pairs.get_mut(&intro).is_some_and(|pair| pair.bucket.take(payload.len() as u64, now));
        let Some(p) = self.peers.get_mut(&to).filter(|_| paid) else {
            self.stats.relay_dropped += 1;
            return;
        };
        let mut b = Vec::with_capacity(DATA_HEADER + payload.len() + TAG);
        p.conn.write_relayed(payload, now, &mut b);
        let route = p.route;
        self.out.push_back(Out::Send(route, b));
        self.stats.relayed += 1;
        // (only a packet that went on keeps the intro from being pushed out; CodeRabbit on #74)
        if let Some(pair) = self.pairs.get_mut(&intro) {
            pair.last = now;
        }
        self.drain(to);
    }

    // a peer goes: its bye (UDP several times), its stream closed, the event
    fn remove(&mut self, id: u32, bye: Option<u8>, reason: Reason) {
        let Some(mut p) = self.peers.remove(&id) else { return };
        self.pairs.retain(|_, q| q.host != id && q.guest != id);
        // (a review of #74: the ids of its intros stayed here, and the list grew for good)
        let pairs = &self.pairs;
        self.intro_order.retain(|i| pairs.contains_key(i));
        let mut b = Vec::new();
        if let Some(r) = bye {
            p.conn.write_disconnect(r, &mut b);
        }
        match p.route {
            Route::Udp(a) => {
                self.by_addr.remove(&a);
                if bye.is_some() {
                    for _ in 0..BYE_COPIES {
                        self.out.push_back(Out::Send(p.route, b.clone()));
                    }
                }
            }
            Route::Stream(s) => {
                self.by_stream.remove(&s);
                if bye.is_some() {
                    self.out.push_back(Out::Send(p.route, b));
                }
                self.out.push_back(Out::Close(s));
            }
        }
        self.events.push_back(ServerEvent::Disconnected { id, reason });
    }

    fn count_ip(&self, ip: &IpAddr) -> usize {
        self.peers.values().filter(|p| p.addr.is_some_and(|a| a.ip == *ip)).count()
    }

    /// a UDP datagram from `from`
    pub fn datagram(&mut self, from: SocketAddr, data: &[u8], now: u64) {
        let Some(p) = packet::parse(data) else {
            self.stats.bad += 1;
            return;
        };
        match p {
            Packet::Connect { protocol, nonce, .. } => {
                if data.len() < HANDSHAKE_SIZE {
                    self.stats.bad += 1;
                    return;
                }
                if protocol != self.cfg.protocol {
                    self.stats.denied += 1;
                    self.send_raw(Route::Udp(from), Packet::Deny { nonce, reason: packet::DENY_PROTOCOL });
                    return;
                }
                let time = (now / 1_000_000) as u32;
                let mac = self.cookie(&from, nonce, time);
                self.stats.challenges += 1;
                self.send_raw(Route::Udp(from), Packet::Challenge { nonce, time, mac });
            }
            Packet::Response { protocol, nonce, time, mac, flags, key, max_payload: client_max } => {
                if data.len() < HANDSHAKE_SIZE || protocol != self.cfg.protocol || flags & !FLAG_STATIC_KEY != 0 {
                    self.stats.bad += 1;
                    return;
                }
                let old = self.by_addr.get(&from).copied();
                if let Some(id) = old {
                    if let Some(p) = self.peers.get(&id).filter(|p| p.nonce == nonce && p.client_key == key) {
                        // the ACCEPT was lost: the same bytes once more (no new keys)
                        let b = p.accept.clone();
                        self.out.push_back(Out::Send(Route::Udp(from), b));
                        return;
                    }
                }
                // the cookie first: a forged RESPONSE costs a HMAC and nothing of the budget
                let now_s = (now / 1_000_000) as u32;
                if time > now_s || now_s - time > COOKIE_S || !crypto::ct_eq(&mac, &self.cookie(&from, nonce, time)) {
                    self.stats.bad += 1;
                    return;
                }
                // a new handshake from an address with a connection replaces it only when it has been
                // quiet (the client started again); a live one stays
                if let Some(id) = old {
                    let quiet = self.quiet_us();
                    if self.peers.get(&id).is_some_and(|p| p.conn.quiet_for(now) < quiet) {
                        self.stats.kept += 1;
                        return;
                    }
                }
                let stat = flags & FLAG_STATIC_KEY != 0;
                if stat && self.static_key.is_none() {
                    self.stats.denied += 1;
                    self.send_raw(Route::Udp(from), Packet::Deny { nonce, reason: packet::DENY_KEY });
                    return;
                }
                // the limits before the key work (the connection this one replaces does not count)
                let replaced = old.is_some() as usize;
                if self.peers.len() - replaced >= self.cfg.max_connections {
                    self.stats.denied += 1;
                    self.send_raw(Route::Udp(from), Packet::Deny { nonce, reason: packet::DENY_FULL });
                    return;
                }
                if self.count_ip(&from.ip) - replaced >= self.cfg.max_per_ip {
                    self.stats.denied += 1;
                    self.send_raw(Route::Udp(from), Packet::Deny { nonce, reason: packet::DENY_ADDRESS });
                    return;
                }
                if !self.key_budget(&from.ip, now) {
                    self.stats.throttled += 1;
                    return;
                }
                // the keys, before anything changes (a key without a shared secret: nothing happens)
                let mut eph = self.keygen.next_secret();
                let server_pub = x25519::public_key(&eph);
                let dh1 = x25519::shared(&eph, &key);
                crypto::zeroize(&mut eph);
                let dh2 = match &self.static_key {
                    Some(k) if stat => x25519::shared(&k.secret, &key).map(Some),
                    _ => Some(None),
                };
                let (Some(mut dh1), Some(mut dh2)) = (dh1, dh2) else {
                    self.stats.bad += 1;
                    return;
                };
                let static_pub = self.static_key.as_ref().filter(|_| stat).map(|k| k.public);
                let hs = Handshake { protocol, nonce, client: &key, server: &server_pub, stat: static_pub.as_ref() };
                let keys = seal::derive(&hs, &dh1, dh2.as_ref());
                crypto::zeroize(&mut dh1);
                if let Some(d) = dh2.as_mut() {
                    crypto::zeroize(d);
                }
                // the client started again: its old connection goes
                if let Some(old) = old {
                    self.remove(old, Some(packet::BYE_REPLACED), Reason::Replaced);
                }
                let id = self.new_id();
                let token = self.new_token();
                let max = self.cfg.max_payload as u16;
                let mut accept = Packet::Accept { nonce, token, max_payload: max, key: server_pub, confirm: [0; 16] }.to_vec(false);
                let at = accept.len() - 16;
                let confirm = seal::confirm_tag(&keys.confirm, &accept[..at]);
                accept[at..].copy_from_slice(&confirm);
                let room = self.room(Route::Udp(from), client_max);
                let mut conn = Conn::new(token, false, self.settings(), now).with_keys(Keys::new(keys.s2c, keys.c2s)).with_reliable(self.limits()).with_fragments(self.cfg.max_unreliable);
                if self.cfg.congestion {
                    conn = conn.with_congestion(DATA_HEADER + room + TAG);
                }
                let send_room = self.send_room(Route::Udp(from), client_max);
                let (locals, host_key) = (Vec::new(), None);
                self.peers.insert(id, Peer { conn, route: Route::Udp(from), nonce, addr: Some(from), client_key: key, accept: accept.clone(), room, send_room, locals, host_key, seen_due: false });
                self.by_addr.insert(from, id);
                self.stats.accepted += 1;
                self.out.push_back(Out::Send(Route::Udp(from), accept));
                self.events.push_back(ServerEvent::Connected { id, transport: Transport::Udp, addr: Some(from) });
            }
            Packet::Data { token, seq, ack, bits, payload } => self.numbered(from, data, KIND_DATA, token, seq, ack, bits, payload.len(), now),
            Packet::Reliable { token, seq, ack, bits, payload } => self.numbered(from, data, KIND_RELIABLE, token, seq, ack, bits, payload.len(), now),
            Packet::Fragment { token, seq, ack, bits, payload } => self.numbered(from, data, KIND_FRAGMENT, token, seq, ack, bits, payload.len(), now),
            Packet::Relayed { token, seq, ack, bits, payload } => self.numbered(from, data, KIND_RELAYED, token, seq, ack, bits, payload.len(), now),
            Packet::Disconnect { token, seq, reason, .. } => {
                let Some(&id) = self.by_addr.get(&from) else { return };
                let Some(peer) = self.peers.get_mut(&id).filter(|p| p.conn.token() == token) else {
                    self.stats.bad += 1;
                    return;
                };
                if peer.conn.open(data, DISCONNECT_HEADER, seq).is_some() {
                    self.remove(id, None, Reason::Peer(reason));
                }
            }
            _ => self.stats.bad += 1,
        }
    }

    // a DATA, RELIABLE or FRAGMENT datagram (KIND_*) from `from`: its connection, token, size, rate
    // and seal checked, then taken in; a peer that breaks the protocol goes
    #[allow(clippy::too_many_arguments)]
    fn numbered(&mut self, from: SocketAddr, data: &[u8], kind: u8, token: u32, seq: u16, ack: u16, bits: u32, plen: usize, now: u64) {
        let Some(&id) = self.by_addr.get(&from) else {
            self.stats.unknown += 1;
            return;
        };
        let max = self.cfg.max_payload;
        let Some(peer) = self.peers.get_mut(&id) else { return };
        if token != peer.conn.token() {
            self.stats.bad += 1;
            return;
        }
        if plen > max + TAG {
            peer.conn.count_dropped();
            return;
        }
        if !peer.conn.rate_ok(data.len(), now) {
            return;
        }
        let Some(plain) = peer.conn.open(data, DATA_HEADER, seq) else { return };
        let mut relayed = false;
        let ok = match kind {
            KIND_RELIABLE => peer.conn.on_reliable(seq, ack, bits, &plain, now),
            KIND_FRAGMENT => peer.conn.on_fragment(seq, ack, bits, &plain, now),
            KIND_RELAYED => {
                relayed = peer.conn.on_relayed(seq, ack, bits, plain.len(), now);
                true
            }
            _ => {
                peer.conn.on_data(seq, ack, bits, &plain, now);
                true
            }
        };
        if !ok {
            // authentic, and against the protocol
            self.drain(id);
            return self.remove(id, Some(packet::BYE_PROTOCOL), Reason::Protocol);
        }
        if peer.conn.ack_due() {
            let mut b = Vec::with_capacity(DATA_HEADER);
            peer.conn.write_data(&[], now, &mut b);
            self.out.push_back(Out::Send(Route::Udp(from), b));
        }
        // (acks free room in the reliable window)
        self.flush(id, now);
        self.drain(id);
        if relayed {
            self.relay(id, &plain, now);
        }
        self.run_controls(now);
    }

    // a DATA, RELIABLE or FRAGMENT message (KIND_*) on a client's stream of `wire` bytes: too large,
    // too fast or against the protocol ends the connection
    #[allow(clippy::too_many_arguments)]
    fn stream_numbered(&mut self, id: u32, wire: usize, kind: u8, seq: u16, ack: u16, bits: u32, payload: &[u8], now: u64) {
        let max = self.cfg.max_stream_payload;
        let Some(peer) = self.peers.get_mut(&id) else { return };
        if payload.len() > max {
            return self.remove(id, Some(packet::BYE_PROTOCOL), Reason::Protocol);
        }
        if !peer.conn.rate_ok(wire, now) {
            return self.remove(id, Some(packet::BYE_RATE), Reason::RateLimit);
        }
        let ok = match kind {
            KIND_RELIABLE => peer.conn.on_reliable(seq, ack, bits, payload, now),
            KIND_FRAGMENT => peer.conn.on_fragment(seq, ack, bits, payload, now),
            _ => {
                peer.conn.on_data(seq, ack, bits, payload, now);
                true
            }
        };
        if !ok {
            self.drain(id);
            return self.remove(id, Some(packet::BYE_PROTOCOL), Reason::Protocol);
        }
        self.flush(id, now);
        self.drain(id);
        self.run_controls(now);
    }

    /// a stream (WebSocket) opened; it must send CONNECT within handshake_ms
    pub fn stream_open(&mut self, stream: u32, addr: Option<SocketAddr>, now: u64) {
        self.pending.insert(stream, (now, addr));
    }

    /// a message on a stream
    pub fn stream_message(&mut self, stream: u32, data: &[u8], now: u64) {
        if let Some(&id) = self.by_stream.get(&stream) {
            match packet::parse(data) {
                Some(Packet::Data { seq, ack, bits, payload, .. }) => self.stream_numbered(id, data.len(), KIND_DATA, seq, ack, bits, payload, now),
                Some(Packet::Reliable { seq, ack, bits, payload, .. }) => self.stream_numbered(id, data.len(), KIND_RELIABLE, seq, ack, bits, payload, now),
                Some(Packet::Fragment { seq, ack, bits, payload, .. }) => self.stream_numbered(id, data.len(), KIND_FRAGMENT, seq, ack, bits, payload, now),
                Some(Packet::Disconnect { reason, .. }) => self.remove(id, None, Reason::Peer(reason)),
                _ => {
                    self.stats.bad += 1;
                    self.remove(id, Some(packet::BYE_PROTOCOL), Reason::Protocol);
                }
            }
            return;
        }
        let Some((_, addr)) = self.pending.remove(&stream) else { return };
        let Some(Packet::Connect { protocol, nonce, max_payload: client_max }) = packet::parse(data) else {
            self.stats.bad += 1;
            self.out.push_back(Out::Close(stream));
            return;
        };
        let deny = if protocol != self.cfg.protocol {
            Some(packet::DENY_PROTOCOL)
        } else if self.peers.len() >= self.cfg.max_connections {
            Some(packet::DENY_FULL)
        } else if addr.is_some_and(|a| self.count_ip(&a.ip) >= self.cfg.max_per_ip) {
            Some(packet::DENY_ADDRESS)
        } else {
            None
        };
        if let Some(reason) = deny {
            self.stats.denied += 1;
            self.send_raw(Route::Stream(stream), Packet::Deny { nonce, reason });
            self.out.push_back(Out::Close(stream));
            return;
        }
        let id = self.new_id();
        let conn = Conn::new(0, true, self.settings(), now).with_reliable(self.limits()).with_fragments(self.cfg.max_unreliable);
        let room = self.room(Route::Stream(stream), client_max);
        let send_room = self.send_room(Route::Stream(stream), client_max);
        self.peers.insert(id, Peer { conn, route: Route::Stream(stream), nonce, addr, client_key: [0; 32], accept: Vec::new(), room, send_room, locals: Vec::new(), host_key: None, seen_due: false });
        self.by_stream.insert(stream, id);
        self.stats.accepted += 1;
        let max = self.cfg.max_stream_payload.min(u16::MAX as usize) as u16;
        self.send_raw(Route::Stream(stream), Packet::Accept { nonce, token: 0, max_payload: max, key: [0; 32], confirm: [0; 16] });
        self.events.push_back(ServerEvent::Connected { id, transport: Transport::WebSocket, addr });
    }

    /// a stream ended (`code`: its close code, 1006 without one)
    pub fn stream_closed(&mut self, stream: u32, code: u16) {
        self.pending.remove(&stream);
        if let Some(&id) = self.by_stream.get(&stream) {
            self.peers.remove(&id);
            self.by_stream.remove(&stream);
            self.events.push_back(ServerEvent::Disconnected { id, reason: Reason::Closed(code) });
        }
    }

    /// keep-alives, timeouts, streams without a CONNECT
    pub fn tick(&mut self, now: u64) {
        let ids: Vec<u32> = self.peers.keys().copied().collect();
        for id in ids {
            let Some(p) = self.peers.get_mut(&id) else { continue };
            if p.conn.timed_out(now) {
                self.remove(id, Some(packet::BYE_TIMEOUT), Reason::Timeout);
                continue;
            }
            p.conn.tick(now);
            self.answer_seen(id, now);
            // reliable chunks that are due (a RELIABLE packet carries the acks, as a keep-alive)
            self.flush(id, now);
            let Some(p) = self.peers.get_mut(&id) else { continue };
            if p.conn.keepalive_due(now) {
                let mut b = Vec::with_capacity(DATA_HEADER);
                p.conn.write_data(&[], now, &mut b);
                let route = p.route;
                self.out.push_back(Out::Send(route, b));
            }
            self.drain(id);
        }
        let limit = self.cfg.handshake_ms as u64 * 1000;
        let late: Vec<u32> = self.pending.iter().filter(|(_, (t, _))| now.saturating_sub(*t) >= limit).map(|(s, _)| *s).collect();
        for s in late {
            self.pending.remove(&s);
            self.out.push_back(Out::Close(s));
        }
    }

    /// send a message to a client -> its sequence number.  Over the payload of its transport (or
    /// the client's smaller max_payload) in pieces up to max_unreliable(id) (max_unreliable, at
    /// most 255 pieces): the number is the first piece's, Delivered (every piece acknowledged; over
    /// a WebSocket also when a whole window of packets went without an answer) or Lost (this side
    /// counts a piece lost: the acks passed it by, or over UDP a whole window went without an answer;
    /// the client may still have it) name it once for the whole message, the client gets it whole or
    /// not at all; a connection that ends first ends it without either (Disconnected).  Size: empty
    /// or over that; NotConnected: no such client
    pub fn send(&mut self, id: u32, payload: &[u8], now: u64) -> Result<u16, Error> {
        let max_unreliable = self.cfg.max_unreliable;
        let limits = self.cfg.congestion_limits_send;
        let p = self.peers.get_mut(&id).ok_or(Error::NotConnected)?;
        if payload.is_empty() || payload.len() > largest(p.send_room, max_unreliable) {
            return Err(Error::Size);
        }
        if limits && p.conn.window_full(sealed_len(payload.len(), p.send_room)) {
            return Err(Error::Congested);
        }
        if payload.len() > p.send_room {
            let mut pieces = Vec::new();
            let seq = p.conn.write_fragments(payload, p.send_room, now, &mut pieces).ok_or(Error::Size)?;
            let route = p.route;
            self.out.extend(pieces.into_iter().map(|b| Out::Send(route, b)));
            self.drain(id);
            return Ok(seq);
        }
        let mut b = Vec::with_capacity(DATA_HEADER + payload.len());
        let seq = p.conn.write_data(payload, now, &mut b);
        let route = p.route;
        self.out.push_back(Out::Send(route, b));
        self.drain(id);
        Ok(seq)
    }

    /// send a message on a client's reliable channel: any size up to max_message, cut into
    /// chunks of a packet each, in order, over UDP sent again until the client has it; it goes
    /// out at reliable_bytes_per_s, so a large one takes a while (Size: empty or over
    /// max_message; Backlog: more than max_reliable_queued would wait; NotConnected)
    pub fn send_reliable(&mut self, id: u32, payload: &[u8], now: u64) -> Result<(), Error> {
        let p = self.peers.get_mut(&id).ok_or(Error::NotConnected)?;
        let chunk = p.room.saturating_sub(CHUNK_HEAD);
        p.conn.send_reliable(payload, chunk)?;
        self.flush(id, now);
        self.drain(id);
        Ok(())
    }

    /// end a client's connection (DISCONNECT goes out, Disconnected(Local) follows)
    pub fn disconnect(&mut self, id: u32, reason: u8) {
        self.remove(id, Some(reason), Reason::Local);
    }

    /// end every connection (the server stops)
    pub fn disconnect_all(&mut self) {
        let ids: Vec<u32> = self.peers.keys().copied().collect();
        for id in ids {
            self.remove(id, Some(packet::BYE_SHUTDOWN), Reason::Local);
        }
    }

    /// the next thing to send or close
    pub fn take_out(&mut self) -> Option<Out> {
        self.out.pop_front()
    }

    /// the next event
    pub fn poll_event(&mut self) -> Option<ServerEvent> {
        self.events.pop_front()
    }

    /// connections now
    pub fn connections(&self) -> usize {
        self.peers.len()
    }

    /// the ids of the connections
    pub fn ids(&self) -> Vec<u32> {
        self.peers.keys().copied().collect()
    }

    /// the intros this server keeps (each forwards RELAYED between its two clients)
    pub fn intros(&self) -> usize {
        self.intro_order.len()
    }

    /// a connection's counts and round-trip time
    pub fn stats(&self, id: u32) -> Option<Stats> {
        self.peers.get(&id).map(|p| p.conn.stats())
    }

    /// the largest payload of a message the server sends a connection in one packet (its limit, the
    /// client's if smaller)
    pub fn max_payload(&self, id: u32) -> Option<usize> {
        self.peers.get(&id).map(|p| p.send_room)
    }

    /// the largest unreliable message send takes for a connection (one payload, more in pieces up
    /// to max_unreliable)
    pub fn max_unreliable(&self, id: u32) -> Option<usize> {
        self.peers.get(&id).map(|p| largest(p.send_room, self.cfg.max_unreliable))
    }

    /// a UDP connection's congestion control: window, bytes in flight, pacing rate (None: no such
    /// connection, a WebSocket, or ServerConfig::congestion off)
    pub fn congestion(&self, id: u32) -> Option<Congestion> {
        self.peers.get(&id).and_then(|p| p.conn.congestion())
    }

    /// a connection's transport and address
    pub fn peer(&self, id: u32) -> Option<(Transport, Option<SocketAddr>)> {
        self.peers.get(&id).map(|p| (if matches!(p.route, Route::Udp(_)) { Transport::Udp } else { Transport::WebSocket }, p.addr))
    }

    /// where a connection's packets go
    pub fn route(&self, id: u32) -> Option<Route> {
        self.peers.get(&id).map(|p| p.route)
    }

    /// what the server counted beyond its connections
    pub fn server_stats(&self) -> ServerStats {
        self.stats
    }
}

impl Drop for ServerCore {
    fn drop(&mut self) {
        crypto::zeroize(&mut self.mac_key);
    }
}

/// the bytes a message of `len` puts in flight over UDP with payloads of `room`: one DATA packet or
/// its pieces, headers and tags included
fn sealed_len(len: usize, room: usize) -> usize {
    match crate::frag::pieces(len, room) {
        Some(n) => len.saturating_add(n * (DATA_HEADER + FRAG_HEAD + TAG)),
        None => len.saturating_add(DATA_HEADER + TAG),
    }
}
/// an address's prefix: IPv4 /24, IPv6 /48 (what one site has); a relayed guest's address
/// (rendezvous::relay_addr, 100::/64) is a prefix of its own, not one shared by every relayed guest
fn prefix(ip: &IpAddr) -> [u8; 8] {
    match ip {
        IpAddr::V6(a) if a[0] == 1 && a[1..8].iter().all(|&x| x == 0) => [7, a[9], a[10], a[11], a[12], a[13], a[14], a[15]],
        IpAddr::V4(a) => [4, a[0], a[1], a[2], 0, 0, 0, 0],
        IpAddr::V6(a) => [6, a[0], a[1], a[2], a[3], a[4], a[5], 0],
    }
}

/// an address as 16 bytes (IPv4 mapped)
fn ip16(ip: &IpAddr) -> [u8; 16] {
    match ip {
        IpAddr::V4(a) => [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff, a[0], a[1], a[2], a[3]],
        IpAddr::V6(a) => *a,
    }
}

// ------------------------------------------------------------------ the client

/// a client's limits and timing
#[derive(Clone, Copy, Debug)]
pub struct ClientConfig {
    /// the app's protocol id (the server's must be the same)
    pub protocol: u32,
    /// the largest payload this side takes from the server (UDP at most MAX_UDP_PAYLOAD); the
    /// handshake tells the server, which sends no more
    pub max_payload: usize,
    /// the largest unreliable message in pieces, both ways: send cuts one over a payload into at
    /// most frag::MAX_PIECES pieces (FRAGMENT; max_unreliable() is the actual limit), and the
    /// server's larger one in pieces is dropped whole.  A message of one payload goes as DATA
    /// whatever this says, and is not checked against it (0 or at most a payload: no pieces).  Both
    /// sides must agree, there is no negotiation.  Every piece counts against the receiver's rate
    /// limits (ServerConfig::packets_per_s and bytes_per_s at the server), and one dropped there loses
    /// the message
    pub max_unreliable: usize,
    /// nothing received for this long ends the connection
    pub timeout_ms: u32,
    /// an empty DATA packet after this long without sending
    pub keepalive_ms: u32,
    /// the handshake within this long
    pub connect_ms: u32,
    /// UDP: CONNECT / RESPONSE again after this long without an answer
    pub resend_ms: u32,
    /// packets a second from the server, on average (UDP: more are dropped; WebSocket: the client ends
    /// the connection, Reason::RateLimit)
    pub packets_per_s: u32,
    /// bytes a second from the server, on average (as packets_per_s)
    pub bytes_per_s: u32,
    /// UDP: the server's static public key (ServerCore::set_static_key, Server::set_static_key).
    /// Given, the keys need the server's secret, and a server without it is refused
    /// (Reason::ServerKey); None: ephemeral keys only, safe from listeners but not from someone
    /// on the path who answers in the server's place
    pub server_key: Option<[u8; 32]>,
    /// the largest message of the reliable channel, both ways (the server's larger one ends the
    /// connection)
    pub max_message: usize,
    /// bytes of reliable messages queued before send_reliable says Backlog
    pub max_reliable_queued: usize,
    /// bytes a second of reliable chunks to the server (below its bytes_per_s)
    pub reliable_bytes_per_s: u32,
    /// UDP: congestion control (NewReno, cc.rs): the reliable channel sends within the window and
    /// its pacing, under reliable_bytes_per_s; false: at reliable_bytes_per_s alone, as before U28b
    pub congestion: bool,
    /// UDP: send refuses a message that would go past the congestion window while something is in
    /// flight (Error::Congested); false (the default): the window only advises (congestion()), send
    /// never refuses.  Only with congestion on: without it there is no window, and send never refuses
    pub congestion_limits_send: bool,
}

impl Default for ClientConfig {
    fn default() -> Self {
        ClientConfig {
            protocol: 0,
            max_payload: 64 * 1024,
            max_unreliable: crate::conn::MAX_UNRELIABLE,
            timeout_ms: 5000,
            keepalive_ms: 100,
            connect_ms: 5000,
            resend_ms: 100,
            packets_per_s: 4000,
            bytes_per_s: 16 << 20,
            server_key: None,
            max_message: 1 << 20,
            max_reliable_queued: 4 << 20,
            reliable_bytes_per_s: 128 * 1024,
            congestion: true,
            congestion_limits_send: false,
        }
    }
}

/// where a client stands
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// the handshake is on its way
    Connecting,
    /// the server took the connection
    Connected,
    /// ended, and why
    Disconnected(Reason),
}

/// what happened on the client
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ClientEvent {
    /// the server took the connection
    Connected,
    /// a message of the server
    Message { seq: u16, data: Vec<u8> },
    /// a message of the server's reliable channel, whole and in order
    Reliable(Vec<u8>),
    /// this side counts a packet it sent delivered: an ack named it (over a WebSocket also: a whole
    /// window went without an answer, which does not mean the server has it yet)
    Delivered(u16),
    /// this side counts a packet it sent lost (UDP): the server's acks passed it by, or a whole
    /// window went without an answer (it may still have arrived)
    Lost(u16),
    /// the connection ended
    Disconnected(Reason),
    /// the rendezvous: the address the server sees this client at (the answer to whoami)
    Seen(SocketAddr),
    /// the rendezvous introduced a peer (ServerCore::introduce; HostCore punches with it)
    Introduced(Intro),
    /// the rendezvous forwarded a packet of the intro's peer (HostCore takes it)
    Relayed { intro: u64, data: Vec<u8> },
}

enum Phase {
    Idle,
    Connecting { started: u64, last: u64, cookie: Option<(u32, [u8; 16])> },
    Connected { conn: Conn, max_send: usize },
    Done(Reason),
}

/// the client's protocol (see the top of this file)
pub struct ClientCore {
    cfg: ClientConfig,
    nonce: u64,
    // the ephemeral X25519 key of this attempt (UDP; zeroed once the handshake is over)
    eph: [u8; 32],
    eph_pub: [u8; 32],
    stream: bool,
    phase: Phase,
    out: VecDeque<Vec<u8>>,
    events: VecDeque<ClientEvent>,
    // the largest payload this side sends, whatever the server takes (cap_send)
    send_cap: usize,
}

impl ClientCore {
    /// a client; `random`: 32 random bytes of this attempt (its nonce and, over UDP, its
    /// ephemeral key come from them: plat::random_bytes in a real client, fixed in tests);
    /// `stream`: over a WebSocket
    pub fn new(cfg: ClientConfig, random: [u8; 32], stream: bool) -> ClientCore {
        let mut cfg = cfg;
        if !stream {
            cfg.max_payload = cfg.max_payload.clamp(1, MAX_UDP_PAYLOAD);
        }
        let n = crypto::hmac::hmac_sha256(&random, b"netchan v2 nonce");
        let nonce = u64::from_le_bytes([n[0], n[1], n[2], n[3], n[4], n[5], n[6], n[7]]);
        let (eph, eph_pub) = if stream {
            ([0; 32], [0; 32])
        } else {
            let e = crypto::hmac::hmac_sha256(&random, b"netchan v2 ephemeral");
            (e, x25519::public_key(&e))
        };
        ClientCore { cfg, nonce, eph, eph_pub, stream, phase: Phase::Idle, out: VecDeque::new(), events: VecDeque::new(), send_cap: usize::MAX }
    }

    // (rendezvous.rs) send at most `max` bytes of payload a packet, also when the server takes more:
    // a guest relayed through the rendezvous keeps to the intro's room
    pub(crate) fn cap_send(&mut self, max: usize) {
        self.send_cap = max.max(1);
        if let Phase::Connected { max_send, .. } = &mut self.phase {
            *max_send = (*max_send).min(self.send_cap);
        }
    }

    // (rendezvous.rs) the nonce of this attempt's handshake, while it is on its way
    pub(crate) fn handshake_nonce(&self) -> Option<u64> {
        matches!(self.phase, Phase::Idle | Phase::Connecting { .. }).then_some(self.nonce)
    }

    // (rendezvous.rs) the token of the connection's packets (None before Connected)
    pub(crate) fn token(&self) -> Option<u32> {
        match &self.phase {
            Phase::Connected { conn, .. } => Some(conn.token()),
            _ => None,
        }
    }

    fn response(&self, time: u32, mac: [u8; 16]) -> Vec<u8> {
        let flags = if self.cfg.server_key.is_some() { FLAG_STATIC_KEY } else { 0 };
        Packet::Response { protocol: self.cfg.protocol, nonce: self.nonce, time, mac, flags, key: self.eph_pub, max_payload: self.own_max() }.to_vec(true)
    }

    // the keys of an ACCEPT that came: None when its confirm does not check
    fn accept_keys(&self, accept: &[u8], server_pub: &[u8; 32], confirm: &[u8; 16]) -> Option<Keys> {
        let mut dh1 = x25519::shared(&self.eph, server_pub)?;
        let mut dh2 = match &self.cfg.server_key {
            Some(s) => Some(x25519::shared(&self.eph, s)?),
            None => None,
        };
        let hs = Handshake { protocol: self.cfg.protocol, nonce: self.nonce, client: &self.eph_pub, server: server_pub, stat: self.cfg.server_key.as_ref() };
        let keys = seal::derive(&hs, &dh1, dh2.as_ref());
        crypto::zeroize(&mut dh1);
        if let Some(d) = dh2.as_mut() {
            crypto::zeroize(d);
        }
        let want = seal::confirm_tag(&keys.confirm, &accept[..accept.len() - 16]);
        crypto::ct_eq(&want, confirm).then(|| Keys::new(keys.c2s, keys.s2c))
    }

    // the largest payload this side takes, as the handshake tells it
    fn own_max(&self) -> u32 {
        self.cfg.max_payload.min(u32::MAX as usize) as u32
    }

    fn connect_packet(&self) -> Vec<u8> {
        Packet::Connect { protocol: self.cfg.protocol, nonce: self.nonce, max_payload: self.own_max() }.to_vec(!self.stream)
    }

    /// begin the handshake (CONNECT goes out)
    pub fn start(&mut self, now: u64) {
        if matches!(self.phase, Phase::Idle) {
            self.out.push_back(self.connect_packet());
            self.phase = Phase::Connecting { started: now, last: now, cookie: None };
        }
    }

    fn end(&mut self, reason: Reason) {
        crypto::zeroize(&mut self.eph);
        if !matches!(self.phase, Phase::Done(_)) {
            self.phase = Phase::Done(reason.clone());
            self.events.push_back(ClientEvent::Disconnected(reason));
        }
    }

    fn drain(&mut self) {
        let Phase::Connected { conn, .. } = &mut self.phase else { return };
        while let Some(e) = conn.take_event() {
            self.events.push_back(match e {
                Event::Message { seq, data } => ClientEvent::Message { seq, data },
                Event::Reliable(data) => ClientEvent::Reliable(data),
                Event::Delivered(s) => ClientEvent::Delivered(s),
                Event::Lost(s) => ClientEvent::Lost(s),
                // (the rendezvous; a control message this version does not know is ignored)
                Event::Control(m) => match Control::decode(&m) {
                    Some(Control::Seen(a)) => ClientEvent::Seen(a),
                    Some(Control::Intro(i)) => ClientEvent::Introduced(i),
                    _ => continue,
                },
            });
        }
    }

    /// a packet from the server (the caller checked that it came from the server)
    pub fn packet(&mut self, data: &[u8], now: u64) {
        let Some(p) = packet::parse(data) else { return };
        let nonce = self.nonce;
        match (&mut self.phase, p) {
            (Phase::Connecting { last, cookie, .. }, Packet::Challenge { nonce: n, time, mac }) if n == nonce && !self.stream => {
                *cookie = Some((time, mac));
                *last = now;
                let r = self.response(time, mac);
                self.out.push_back(r);
            }
            (Phase::Connecting { .. }, Packet::Accept { nonce: n, token, max_payload, key, confirm }) if n == nonce => {
                let set = Settings { timeout_ms: self.cfg.timeout_ms, keepalive_ms: self.cfg.keepalive_ms, packets_per_s: self.cfg.packets_per_s, bytes_per_s: self.cfg.bytes_per_s };
                let cap = if self.stream { usize::MAX } else { MAX_UDP_PAYLOAD };
                let limits = reliable::Limits { max_message: self.cfg.max_message, max_queued: self.cfg.max_reliable_queued, bytes_per_s: self.cfg.reliable_bytes_per_s };
                let mut conn = Conn::new(token, self.stream, set, now).with_reliable(limits).with_fragments(self.cfg.max_unreliable);
                let max_send = (max_payload as usize).clamp(1, cap).min(self.send_cap);
                if self.cfg.congestion {
                    conn = conn.with_congestion(DATA_HEADER + max_send + TAG);
                }
                if !self.stream {
                    match self.accept_keys(data, &key, &confirm) {
                        Some(k) => conn = conn.with_keys(k),
                        // a pinned key that does not check: the wrong server (or someone in its
                        // place); without one, an ACCEPT that is not the server's
                        None if self.cfg.server_key.is_some() => return self.end(Reason::ServerKey),
                        None => return,
                    }
                    crypto::zeroize(&mut self.eph);
                }
                self.phase = Phase::Connected { conn, max_send };
                self.events.push_back(ClientEvent::Connected);
            }
            (Phase::Connecting { .. }, Packet::Deny { nonce: n, reason }) if n == nonce => {
                self.end(match reason {
                    packet::DENY_PROTOCOL => Reason::Protocol,
                    packet::DENY_KEY => Reason::ServerKey,
                    _ => Reason::Full,
                });
            }
            (Phase::Connected { conn, .. }, Packet::Data { token, seq, ack, bits, payload }) if token == conn.token() => self.numbered(data, KIND_DATA, seq, ack, bits, payload.len(), now),
            (Phase::Connected { conn, .. }, Packet::Reliable { token, seq, ack, bits, payload }) if token == conn.token() => self.numbered(data, KIND_RELIABLE, seq, ack, bits, payload.len(), now),
            (Phase::Connected { conn, .. }, Packet::Fragment { token, seq, ack, bits, payload }) if token == conn.token() => self.numbered(data, KIND_FRAGMENT, seq, ack, bits, payload.len(), now),
            (Phase::Connected { conn, .. }, Packet::Relayed { token, seq, ack, bits, payload }) if token == conn.token() => self.numbered(data, KIND_RELAYED, seq, ack, bits, payload.len(), now),
            (Phase::Connected { conn, .. }, Packet::Disconnect { token, seq, reason, .. }) if token == conn.token() => {
                if conn.open(data, DISCONNECT_HEADER, seq).is_some() {
                    self.end(Reason::Peer(reason));
                }
            }
            _ => {}
        }
    }

    // a DATA, RELIABLE or FRAGMENT packet (KIND_*) of the connection, its token checked: size, rate
    // and seal, then taken in; a server that breaks the protocol ends it
    #[allow(clippy::too_many_arguments)]
    fn numbered(&mut self, data: &[u8], kind: u8, seq: u16, ack: u16, bits: u32, plen: usize, now: u64) {
        let max = self.cfg.max_payload;
        let Phase::Connected { conn, .. } = &mut self.phase else { return };
        let tag = if conn.sealed() { TAG } else { 0 };
        // (a stream loses nothing: a packet dropped here would leave a gap that the server's acks
        // count as delivered; as the server does with a client, the connection ends.  A review of
        // #70 found Delivered for pieces this side had dropped)
        if plen > max + tag {
            if self.stream {
                return self.abort_as(packet::BYE_PROTOCOL, Reason::Protocol);
            }
            conn.count_dropped();
            return;
        }
        if !conn.rate_ok(data.len(), now) {
            if self.stream {
                return self.abort_as(packet::BYE_RATE, Reason::RateLimit);
            }
            return;
        }
        let Some(plain) = conn.open(data, DATA_HEADER, seq) else { return };
        let ok = match kind {
            KIND_RELIABLE => conn.on_reliable(seq, ack, bits, &plain, now),
            KIND_FRAGMENT => conn.on_fragment(seq, ack, bits, &plain, now),
            KIND_RELAYED => {
                if conn.on_relayed(seq, ack, bits, plain.len(), now) && plain.len() > 8 {
                    let intro = u64::from_le_bytes([plain[0], plain[1], plain[2], plain[3], plain[4], plain[5], plain[6], plain[7]]);
                    self.events.push_back(ClientEvent::Relayed { intro, data: plain[8..].to_vec() });
                }
                true
            }
            _ => {
                conn.on_data(seq, ack, bits, &plain, now);
                true
            }
        };
        if !ok {
            // authentic, and against the protocol
            self.drain();
            return self.abort();
        }
        if conn.ack_due() {
            let mut b = Vec::with_capacity(DATA_HEADER);
            conn.write_data(&[], now, &mut b);
            self.out.push_back(b);
        }
        self.flush(now);
        self.drain();
    }

    /// resends of the handshake, keep-alives, timeouts
    pub fn tick(&mut self, now: u64) {
        match &mut self.phase {
            Phase::Connecting { started, last, cookie } => {
                if now.saturating_sub(*started) >= self.cfg.connect_ms as u64 * 1000 {
                    self.end(Reason::ConnectTimeout);
                } else if !self.stream && now.saturating_sub(*last) >= self.cfg.resend_ms as u64 * 1000 {
                    *last = now;
                    let cookie = *cookie;
                    let p = match cookie {
                        Some((time, mac)) => self.response(time, mac),
                        None => self.connect_packet(),
                    };
                    self.out.push_back(p);
                }
            }
            Phase::Connected { conn, .. } => {
                if conn.timed_out(now) {
                    self.end(Reason::Timeout);
                    return;
                }
                conn.tick(now);
                // reliable chunks that are due (a RELIABLE packet carries the acks, as a keep-alive)
                self.flush(now);
                if let Phase::Connected { conn, .. } = &mut self.phase {
                    if conn.keepalive_due(now) {
                        let mut b = Vec::with_capacity(DATA_HEADER);
                        conn.write_data(&[], now, &mut b);
                        self.out.push_back(b);
                    }
                }
                self.drain();
            }
            _ => {}
        }
    }

    /// send a message -> its sequence number.  Over the server's payload in pieces up to
    /// max_unreliable() (max_unreliable, at most 255 pieces): the number is the first piece's,
    /// Delivered (every piece acknowledged; over a WebSocket also when a whole window of packets went
    /// without an answer) or Lost (this side counts a piece lost: the acks passed it by, or over UDP a
    /// whole window went without an answer; the server may still have it) name it once for the whole
    /// message, the server gets it whole or not at all; a connection that ends first ends it without
    /// either (Disconnected).  Size: empty or over that; NotConnected before Connected and after the
    /// end
    pub fn send(&mut self, payload: &[u8], now: u64) -> Result<u16, Error> {
        let max_unreliable = self.cfg.max_unreliable;
        let limits = self.cfg.congestion_limits_send;
        let Phase::Connected { conn, max_send } = &mut self.phase else { return Err(Error::NotConnected) };
        if payload.is_empty() || payload.len() > largest(*max_send, max_unreliable) {
            return Err(Error::Size);
        }
        if limits && conn.window_full(sealed_len(payload.len(), *max_send)) {
            return Err(Error::Congested);
        }
        if payload.len() > *max_send {
            let mut pieces = Vec::new();
            let seq = conn.write_fragments(payload, *max_send, now, &mut pieces).ok_or(Error::Size)?;
            self.out.extend(pieces);
            self.drain();
            return Ok(seq);
        }
        let mut b = Vec::with_capacity(DATA_HEADER + payload.len());
        let seq = conn.write_data(payload, now, &mut b);
        self.out.push_back(b);
        self.drain();
        Ok(seq)
    }

    /// send a message on the reliable channel: any size up to max_message, cut into chunks of
    /// a packet each, in order, over UDP sent again until the server has it; it goes out at
    /// reliable_bytes_per_s (Size: empty or over max_message; Backlog: more than
    /// max_reliable_queued would wait; NotConnected before Connected and after the end)
    pub fn send_reliable(&mut self, payload: &[u8], now: u64) -> Result<(), Error> {
        let Phase::Connected { conn, max_send } = &mut self.phase else { return Err(Error::NotConnected) };
        conn.send_reliable(payload, max_send.saturating_sub(CHUNK_HEAD))?;
        self.flush(now);
        self.drain();
        Ok(())
    }

    /// the rendezvous: a control message to the server (rendezvous.rs), on the reliable channel in
    /// order with the app's messages (NotConnected before Connected; Unsupported: the server takes
    /// no payload past a chunk's head, so no chunk could go)
    pub fn send_control(&mut self, c: &Control, now: u64) -> Result<(), Error> {
        let Phase::Connected { conn, max_send } = &mut self.phase else { return Err(Error::NotConnected) };
        if *max_send <= CHUNK_HEAD {
            return Err(Error::Unsupported);
        }
        conn.send_control(&c.encode(), max_send.saturating_sub(CHUNK_HEAD))?;
        self.flush(now);
        self.drain();
        Ok(())
    }

    /// ask the server which address it sees this client at (ClientEvent::Seen; like STUN)
    pub fn whoami(&mut self, now: u64) -> Result<(), Error> {
        // (Unsupported too when this side takes no payload past a chunk's head: the answer could never
        // come; over a stream as well, the server's room for it follows the same max_payload,
        // CodeRabbit on #74)
        if self.own_max() as usize <= CHUNK_HEAD {
            return Err(Error::Unsupported);
        }
        self.send_control(&Control::WhoAmI, now)
    }

    /// tell the rendezvous this client's LAN addresses (at most rendezvous::MAX_LOCALS) and the static
    /// public key of the server it hosts peers with (the guests it is introduced to pin it)
    pub fn register(&mut self, locals: &[SocketAddr], key: Option<[u8; 32]>, now: u64) -> Result<(), Error> {
        self.send_control(&Control::Register { locals: locals.iter().take(MAX_LOCALS).copied().collect(), key }, now)
    }

    /// a packet for the peer of intro `intro` through the server (RELAYED; Size: it does not fit
    /// a packet to the server with the intro's 8 bytes; NotConnected)
    pub fn send_relayed(&mut self, intro: u64, packet: &[u8], now: u64) -> Result<(), Error> {
        let Phase::Connected { conn, max_send } = &mut self.phase else { return Err(Error::NotConnected) };
        // (RELAYED is UDP's: a server ends a stream that carries one (Protocol); it was numbered and
        // queued, and Ok.  CodeRabbit on #74)
        if self.stream {
            return Err(Error::Unsupported);
        }
        if packet.is_empty() || packet.len() + 8 > *max_send {
            return Err(Error::Size);
        }
        let mut payload = Vec::with_capacity(8 + packet.len());
        payload.extend_from_slice(&intro.to_le_bytes());
        payload.extend_from_slice(packet);
        let mut b = Vec::with_capacity(DATA_HEADER + payload.len() + TAG);
        conn.write_relayed(&payload, now, &mut b);
        self.out.push_back(b);
        self.drain();
        Ok(())
    }

    // the RELIABLE packets that are due
    fn flush(&mut self, now: u64) {
        let Phase::Connected { conn, max_send } = &mut self.phase else { return };
        loop {
            let mut b = Vec::new();
            if conn.write_reliable(now, *max_send, &mut b).is_none() {
                break;
            }
            self.out.push_back(b);
        }
    }

    // the server broke the protocol: a DISCONNECT and the end
    fn abort(&mut self) {
        self.abort_as(packet::BYE_PROTOCOL, Reason::Protocol);
    }

    // end the connection with a DISCONNECT of `bye` (BYE_*) and `reason`
    fn abort_as(&mut self, bye: u8, reason: Reason) {
        if let Phase::Connected { conn, .. } = &mut self.phase {
            let mut b = Vec::new();
            conn.write_disconnect(bye, &mut b);
            for _ in 0..if self.stream { 1 } else { BYE_COPIES } {
                self.out.push_back(b.clone());
            }
        }
        self.end(reason);
    }

    /// end the connection (DISCONNECT goes out; UDP several times)
    pub fn disconnect(&mut self) {
        if let Phase::Connected { conn, .. } = &mut self.phase {
            let mut b = Vec::new();
            conn.write_disconnect(packet::BYE_NORMAL, &mut b);
            for _ in 0..if self.stream { 1 } else { BYE_COPIES } {
                self.out.push_back(b.clone());
            }
        }
        self.end(Reason::Local);
    }

    /// the transport under a stream ended (the WebSocket closed with `code`)
    pub fn transport_closed(&mut self, code: u16) {
        self.end(Reason::Closed(code));
    }

    /// the next packet to send to the server
    pub fn take_out(&mut self) -> Option<Vec<u8>> {
        self.out.pop_front()
    }

    /// the next event
    pub fn poll_event(&mut self) -> Option<ClientEvent> {
        self.events.pop_front()
    }

    /// where it stands
    pub fn state(&self) -> State {
        match &self.phase {
            Phase::Idle | Phase::Connecting { .. } => State::Connecting,
            Phase::Connected { .. } => State::Connected,
            Phase::Done(r) => State::Disconnected(r.clone()),
        }
    }

    /// the largest payload the server takes (0 before Connected)
    pub fn max_payload(&self) -> usize {
        match &self.phase {
            Phase::Connected { max_send, .. } => *max_send,
            _ => 0,
        }
    }

    /// the congestion control over UDP: window, bytes in flight, pacing rate (None before Connected,
    /// over a WebSocket, or with ClientConfig::congestion off)
    pub fn congestion(&self) -> Option<Congestion> {
        match &self.phase {
            Phase::Connected { conn, .. } => conn.congestion(),
            _ => None,
        }
    }

    /// the largest unreliable message send takes (one payload, more in pieces up to
    /// max_unreliable; 0 before Connected)
    pub fn max_unreliable(&self) -> usize {
        match &self.phase {
            Phase::Connected { max_send, .. } => largest(*max_send, self.cfg.max_unreliable),
            _ => 0,
        }
    }

    /// whether the transport is reliable (a WebSocket)
    pub fn reliable(&self) -> bool {
        self.stream
    }

    /// the connection's counts (zeros before Connected)
    pub fn stats(&self) -> Stats {
        match &self.phase {
            Phase::Connected { conn, .. } => conn.stats(),
            _ => Stats::default(),
        }
    }
}

impl Drop for ClientCore {
    fn drop(&mut self) {
        crypto::zeroize(&mut self.eph);
    }
}
